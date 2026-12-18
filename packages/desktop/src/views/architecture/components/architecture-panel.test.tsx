import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import type * as XyflowModule from '@xyflow/react';
import { createElement, type ComponentType } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type {
  ArchiDriftReport,
  ArchiElement,
  ArchiFileEntry,
  ArchiFileTree,
  ArchiGraph,
  ArchiInterfaceAsset,
  ArchiModuleDetail,
  ArchiRelation,
  ArchiRelationDetail,
  ArchiResolvedEntry,
} from '../../../types/generated/bindings';
import * as architectureEntry from '../index';
import { ArchitecturePanel } from './architecture-panel';
import { ArchitectureNode } from './dashboard/architecture-node';

/**
 * `ArchitecturePanel` 单测（AC-4 / AC-18 / D9 / D21）：全或无停摆、正常态两栏
 * 布局、缺省 1-hop 聚焦、聚焦切换零取数、空模型与取数失败两态、`mode` 透传、
 * 改档后刷新的三触发纪律。
 *
 * 左栏缺省视图 = 元素树（文件树 / 契约面板只在切到对应分段时挂载）——「缺省视图」
 * 判据一律以元素树在场 + `archi_file_tree` 调用计数表达；`archi-file-tree` 的否定
 * 断言只出现在另有正锚的行旁（元素树在场 / 契约面板在场 / 空模型早退 / 失败行 /
 * 加载占位），禁区是「只用单一否定断言判缺省」。
 *
 * 渲染面断言分两路：节点 / 边集合、边 style、节点坐标、`ReactFlow` 选项
 * 经**观测垫片**取 `ReactFlow` 的入参（非语义替身：真实 `ReactFlow` 照常渲染，
 * 垫片只在渲染前记录入参）；边另有一条**真实 DOM** 断言（`.react-flow__edge`）——
 * xyflow 只在节点挂 Handle 后才为边求位置，堵「props 有边、DOM 无边」的回归盲区。
 * 节点集合 / 坐标 / 文案一律从 jsdom 真实 DOM 断言。图面用例先经 `openGraph()`
 * 切到右栏「关系图」分段（该分段缺省不挂载，首屏零 ReactFlow）。
 *
 * 进程边界 mock：`@tauri-apps/api/core` 的 `invoke`（按命令名分发 `archi_graph` /
 * `archi_module` / `archi_drift` / `archi_file_tree` / 契约两命令）。
 * xyflow 度量垫片（ResizeObserver / offsetWidth / DOMMatrixReadOnly / getBBox）照抄
 * `change-flow-graph.test.tsx`——环境缺口而非业务 mock。非活动分段面板由 base-ui
 * `Tabs`（`keepMounted = false`）真实卸载——这正是「非活动面板不挂载 ⇒ 首屏零
 * 取数」的判据本体，替身化会让本单测自证。
 */

const { invokeMock, flowProps } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
  flowProps: [] as unknown[],
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

vi.mock('@xyflow/react', async (importOriginal) => {
  const actual = await importOriginal<typeof XyflowModule>();
  // 观测垫片：记录入参后交真实 `ReactFlow` 渲染（forwardRef 对象不可直接调用）
  const ReactFlowProbe = (props: unknown): unknown => {
    flowProps.push(props);
    return createElement(actual.ReactFlow as unknown as ComponentType, props as never);
  };
  return { ...actual, ReactFlow: ReactFlowProbe };
});

/** 观测到的 `ReactFlow` 入参（本组件用到的子集）。 */
interface FlowProps {
  nodes: {
    id: string;
    type: string;
    position: { x: number; y: number };
    parentId?: string;
    extent?: string;
    width?: number;
    height?: number;
    measured?: { width: number; height: number };
    data: { label: string };
  }[];
  edges: {
    id: string;
    source: string;
    target: string;
    type?: string;
    label?: string;
    markerEnd?: { type: string; width: number; height: number };
    style: { stroke: string; strokeDasharray?: string; strokeWidth?: number };
    labelStyle?: { fill: string; fontSize: number };
  }[];
  nodeTypes: Record<string, unknown>;
  nodesDraggable: boolean;
  nodesConnectable: boolean;
  zoomOnScroll: boolean;
  zoomOnDoubleClick: boolean;
  panOnScroll: boolean;
  fitView?: boolean;
  fitViewOptions?: { padding?: number; minZoom?: number; maxZoom?: number };
}

/** 最近一次 `ReactFlow` 入参（每次渲染追加入栈）。 */
function flow(): FlowProps {
  const last = flowProps.at(-1);
  if (last === undefined) throw new Error('ReactFlow 尚未渲染');
  return last as FlowProps;
}

class ResizeObserverStub {
  public static instances: ResizeObserverStub[] = [];
  public elements: Element[] = [];

  constructor(private callback: ResizeObserverCallback) {
    ResizeObserverStub.instances.push(this);
  }

  public observe = (target: Element): void => {
    this.elements.push(target);
  };

  public unobserve = (target: Element): void => {
    this.elements = this.elements.filter((element) => element !== target);
  };

  public disconnect = (): void => {
    this.elements = [];
  };

  /** 重放全部观测目标，触发 xyflow 的节点度量（handleBounds / 尺寸）更新。 */
  public static flush(): void {
    for (const observer of ResizeObserverStub.instances) {
      if (observer.elements.length === 0) continue;
      const entries = observer.elements.map(
        (target) =>
          ({
            target,
            contentRect: {
              width: target.clientWidth,
              height: target.clientHeight,
              x: 0,
              y: 0,
              top: 0,
              left: 0,
              bottom: 0,
              right: 0,
            },
            // react-resizable-panels 经 borderBoxSize[0] 判在测面板尺寸；
            // 缺省形状只有 contentRect 会让其面板回调读到 undefined[0]。
            borderBoxSize: [{ inlineSize: target.clientWidth, blockSize: target.clientHeight }],
          }) as unknown as ResizeObserverEntry,
      );
      observer.callback(entries, observer);
    }
  }
}

const nativeOffsetWidth = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'offsetWidth');
const nativeOffsetHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'offsetHeight');

/**
 * 边样式常量拆两维：颜色来自 `edgeVisual(mark)`（四值状态色），线形来自
 * `granularityDash(relation)`（纯 `types` 边虚线，其余实线）。两条通道互不读取。
 */
const GRANULARITY_DASH = '6 4';
const NEUTRAL = { stroke: 'var(--chart-2)', strokeDasharray: undefined };
const UNFULFILLED = { stroke: 'var(--fail)', strokeDasharray: undefined };
const CROSS_KIND = { stroke: 'var(--warn)', strokeDasharray: undefined };
const EXEMPT = { stroke: 'var(--muted-foreground)', strokeDasharray: undefined };
const TYPES_ONLY = { stroke: 'var(--chart-2)', strokeDasharray: GRANULARITY_DASH };

function element(fqn: string, overrides: Partial<ArchiElement> = {}): ArchiElement {
  return {
    fqn,
    kind: 'module',
    api: 'declared',
    path: [],
    summary: null,
    metadata: {},
    modelFile: '.dev-team/architecture/graph/model/01-core.toml',
    modelLine: 2,
    entry: null,
    doc: null,
    mark: 'none',
    ...overrides,
  };
}

function relation(
  from: string,
  to: string,
  description: string | null,
  mark: ArchiRelation['mark'] = 'none',
  lists: { apis?: string[]; types?: string[] } = {},
): ArchiRelation {
  return {
    from,
    to,
    description,
    mark,
    reason: null,
    apis: lists.apis ?? [],
    types: lists.types ?? [],
  };
}

/** 健康图：四元素 / 三条关系（`App` 为唯一顶层）。 */
function healthyGraph(): ArchiGraph {
  return {
    elements: [
      element('App'),
      element('App.Auth'),
      element('App.Billing'),
      element('App.Billing.Invoice'),
    ],
    relations: [
      relation('App.Auth', 'App.Billing', '认证调用计费'),
      relation('App.Billing.Invoice', 'App.Billing', '发票属于计费'),
      relation('App.Auth', 'App', null),
    ],
    diagnostics: [],
  };
}

/**
 * 邻域图：聚焦 `Svc` 的 1-hop 三面刻意互不重叠（入边 3 / 出边 2 + 悬空 1 /
 * 直接子元素 2），并含四类「不该进邻域」的邻居：孙元素 `Svc.A.Deep`、点前缀
 * 相近的 `SvcX`、只与邻域成员相连的无关边 `Src1 -> Dst1`、以及未声明目标
 * `Ghost`（关系引用不存在的元素）。
 */
function hubGraph(): ArchiGraph {
  return {
    elements: [
      element('Svc', { kind: 'package', mark: 'unfulfilled' }),
      element('Src1'),
      element('Src2'),
      element('Src3'),
      element('Dst1'),
      element('Dst2'),
      element('Svc.A'),
      element('Svc.B'),
      element('Svc.A.Deep'),
      element('SvcX'),
    ],
    relations: [
      relation('Src1', 'Svc', '入边一'),
      relation('Src2', 'Svc', null),
      relation('Src3', 'Svc', '入边三', 'unfulfilled'),
      relation('Svc', 'Dst1', '出边一'),
      relation('Svc', 'Dst2', null, 'crossKind'),
      relation('Svc', 'Ghost', '悬空去向'),
      relation('Src1', 'Dst1', '无关边'),
    ],
    diagnostics: [],
  };
}

/** 八字段接口资产夹具（`path` 可 `null`、`categories` 可 `{}`）；缺省即「不在盘」。 */
function interfaceOf(overrides: Partial<ArchiInterfaceAsset> = {}): ArchiInterfaceAsset {
  return {
    path: '.dev-team/architecture/models/App.schema.json',
    present: false,
    bytes: 0,
    ops: [],
    classes: [],
    types: [],
    reexports: [],
    categories: {},
    abstract: '接口未写（`.schema.json` 不在盘）',
    reexportedAs: [],
    ...overrides,
  };
}

function detailOf(fqn: string, overrides: { asset?: Partial<ArchiInterfaceAsset> } = {}) {
  return {
    element: element(fqn),
    dependsOn: [],
    dependedBy: [],
    children: [],
    // `doc` 单值（模型原文；零判据读者）
    doc: null,
    // 契约状态投影（`ArchiModuleDetail.api` 为必填）：`declared` 才渲契约段与判据列表
    // （`none` 走一行空态）；三路径各自独立出线，取 `null` 即该行不渲
    api: { status: 'declared', contractPath: null, schemaPath: null, generatedPath: null },
    // 入口解析结果（三态之一；本例恒「不可用」成因）
    resolvedEntry: { path: null, absence: 'undeclared' as const, problem: '未声明 `entry`' },
    // 元素声明文件的当前内容哈希（形态即契约）
    fileHash: `sha256:${'b'.repeat(64)}`,
    // 三资产一次给全：拓扑 / 接口 / 文档三段各自 `present`（接口段可覆写成「在盘」形态）
    assets: {
      topology: {
        file: '.dev-team/architecture/graph/model/01-core.toml',
        line: 1,
        out: 0,
        in: 0,
      },
      interface: interfaceOf(overrides.asset),
      doc: {
        path: '.dev-team/architecture/models/App.md',
        present: false,
        bytes: 0,
        lines: 0,
        headings: [],
      },
    },
    // 读法指引（静态常量）
    reading: '理解本模块已足够：拓扑看 file/line 与出入边、接口看 `assets.interface` 的键名。',
  };
}

function callsOf(command: string): Record<string, unknown>[] {
  return invokeMock.mock.calls
    .filter(([name]) => name === command)
    .map(([, params]) => (params ?? {}) as Record<string, unknown>);
}

/** 漂移报告 fixture（声明侧 / 豁免两段与状态可指定；其余字段取稳定默认值）。 */
function driftReport(
  options: {
    declarations?: ArchiDriftReport['warnings'];
    suppressed?: ArchiDriftReport['suppressed'];
    status?: ArchiDriftReport['status'];
  } = {},
): ArchiDriftReport {
  return {
    version: 5,
    timestamp: '2026-10-20T08:31:12Z',
    root: 'C:demoalpha',
    change: null,
    modelHash: 'sha256:00ff',
    model: {
      elements: 2,
      relations: 1,
      structuralErrors: [],
      warnings: [],
    },
    scan: {
      scannedFiles: 2,
      excluded: [],
      unmatchedFiles: [],
      matched: [],
      unresolved: [],
    },
    errors: [],
    warnings: options.declarations ?? [],
    suppressed: options.suppressed ?? [],
    apiFindings: [],
    status: options.status ?? 'clean',
  };
}

/** 文件树条目构造器（七字段全给缺省值）。 */
function fileEntry(path: string, overrides: Partial<ArchiFileEntry> = {}): ArchiFileEntry {
  return {
    path,
    name: path.split('/').at(-1) ?? path,
    kind: 'file',
    mark: 'none',
    owners: [],
    contains: 0,
    exists: true,
    ...overrides,
  };
}

/** 文件树 fixture 的归属 FQN 对（缺省对齐健康图的 `App` / `App.Auth`）。 */
const TREE_OWNERS = { root: 'App', leaf: 'App.Auth' } as const;

/** 文件树 fixture：根元素两行同 owners（多 path 形态）+ 叶元素一行。 */
function fileTree(owners: { root: string; leaf: string } = TREE_OWNERS): ArchiFileTree {
  return {
    entries: [
      fileEntry('crates/core/archi', {
        kind: 'dir',
        mark: 'elementRoot',
        owners: [owners.root],
        contains: 1,
      }),
      fileEntry('crates/core/archi/src', { kind: 'dir', mark: 'member', owners: [owners.root] }),
      fileEntry('crates/core/archi/src/lib.rs', { mark: 'member', owners: [owners.root] }),
      fileEntry('src/auth', { kind: 'dir', mark: 'elementRoot', owners: [owners.leaf] }),
    ],
  };
}

/** 缺省取数实现：`archi_graph` 回传入图、`archi_module` 回传入 fqn 的详情、
 * `archi_drift` 回零标记报告、`archi_file_tree` 回缺省文件树（左栏数据面）。 */
function serveGraph(graph: ArchiGraph): void {
  serveGraphAndDrift(graph, driftReport());
}

/** 图 + 漂移两路取数装置（漂移报告可指定，用于标记上边 / 节点用例）。 */
function serveGraphAndDrift(graph: ArchiGraph, report: ArchiDriftReport | Error): void {
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    if (command === 'archi_graph') return Promise.resolve(graph);
    if (command === 'archi_drift') {
      return report instanceof Error ? Promise.reject(report) : Promise.resolve(report);
    }
    if (command === 'archi_module') {
      const fqn = typeof params?.element === 'string' ? params.element : '';
      return Promise.resolve(detailOf(fqn));
    }
    if (command === 'archi_file_tree') return Promise.resolve(fileTree());
    return Promise.reject(new Error(`未预期命令: ${command}`));
  });
}

/** 切到某左栏分段（分段控件为 base-ui Tabs，钮以 `role="tab"` + 文案寻址）。 */
function switchTo(label: '文件' | '元素' | '契约'): void {
  fireEvent.click(within(screen.getByTestId('archi-tree-mode')).getByRole('tab', { name: label }));
}

/** 等右栏面板就绪并切到「关系图」分段（xyflow 画布仅在该分段挂载）。 */
async function openGraph(): Promise<void> {
  await waitFor(() => expect(screen.getByTestId('archi-drawer')).toBeTruthy());
  fireEvent.click(screen.getByRole('tab', { name: '关系图' }));
}

/** 画布内渲染出的节点 id 清单（jsdom 真实 DOM，`rf__node-<id>`）。 */
function renderedNodeIds(): string[] {
  return screen.queryAllByTestId(/^rf__node-/).map((node) => node.getAttribute('data-id') ?? '');
}

/** 单个节点的坐标（xyflow 节点包裹层的 transform）。 */
function nodeTransform(fqn: string): string {
  return screen.getByTestId(`rf__node-${fqn}`).style.transform;
}

/** 单个节点的文案（短名 / 分区标题；节点状态点已退役）。取节点包裹层文本，
 * 对四类节点视图（卡片 / 圆 / 徽章 / 分区）一致。 */
function nodeText(fqn: string): string {
  return screen.getByTestId(`rf__node-${fqn}`).textContent?.trim() ?? '';
}

beforeEach(() => {
  invokeMock.mockReset();
  flowProps.length = 0;
  serveGraph(healthyGraph());

  vi.stubGlobal('ResizeObserver', ResizeObserverStub);
  // 节点度量垫片：xyflow 用 `offsetWidth/Height` 量节点；有内联定尺（分区 / 卡片 / 徽章 /
  // 子元素圆）按定尺回报，其余沿用 100。全量 100 会让 `extent: 'parent'` 的子节点在
  // 度量回调里被夹到父容器左上角，圆点连线随之退化。
  Object.defineProperty(HTMLElement.prototype, 'offsetWidth', {
    configurable: true,
    get(this: HTMLElement) {
      return Number.parseFloat(this.style.width) || 100;
    },
  });
  Object.defineProperty(HTMLElement.prototype, 'offsetHeight', {
    configurable: true,
    get(this: HTMLElement) {
      return Number.parseFloat(this.style.height) || 100;
    },
  });
  vi.stubGlobal(
    'DOMMatrixReadOnly',
    class {
      public m22 = 1;
    },
  );
  const svgPrototype = globalThis.SVGElement?.prototype as unknown as
    | Record<string, unknown>
    | undefined;
  if (svgPrototype !== undefined && typeof svgPrototype.getBBox !== 'function') {
    svgPrototype.getBBox = () => ({ x: 0, y: 0, width: 0, height: 0 });
  }
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  ResizeObserverStub.instances = [];
  if (nativeOffsetWidth !== undefined) {
    Object.defineProperty(HTMLElement.prototype, 'offsetWidth', nativeOffsetWidth);
  }
  if (nativeOffsetHeight !== undefined) {
    Object.defineProperty(HTMLElement.prototype, 'offsetHeight', nativeOffsetHeight);
  }
});

/** 渲染后重放节点度量（须在 act 内触发 store 更新；handleBounds 就位后边才进 DOM）。 */
async function measureNodes(): Promise<void> {
  await act(async () => {
    ResizeObserverStub.flush();
    await Promise.resolve();
  });
}

describe('停摆态（全或无）', () => {
  it('应在 diagnostics 非空时只渲错误面板（零节点零边、零元素树节点、零 ReactFlow）', async () => {
    serveGraph({
      elements: [],
      relations: [],
      diagnostics: [
        {
          kind: 'cycle',
          message: '依赖成环：App.A -> App.B -> App.A',
          file: '.dev-team/architecture/graph/model/01-core.toml',
          line: 4,
          column: 1,
        },
      ],
    });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-error-panel')).toBeTruthy());
    expect(screen.getByTestId('archi-error-panel').textContent).toContain('cycle');
    expect(screen.getByTestId('archi-canvas')).toBeTruthy();
    expect(screen.queryAllByTestId('archi-tree-node')).toHaveLength(0);
    expect(screen.queryAllByTestId(/^rf__node-/)).toHaveLength(0);
    expect(screen.queryAllByTestId('archi-canvas-node')).toHaveLength(0);
    // 停摆不落图：ReactFlow 一次都不挂
    expect(flowProps).toHaveLength(0);
    expect(screen.queryByTestId('archi-drawer')).toBeNull();
  });
});

describe('正常态：缺省 1-hop 渲染面', () => {
  it('应渲染三段布局并以首个顶层元素为聚焦（左栏缺省为元素树）', async () => {
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    // 正锚：左栏缺省分支是元素树（缺省视图判据 MUST NOT 只由否定断言承担）
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    expect(screen.getAllByTestId('archi-tree-node').length).toBeGreaterThan(0);
    expect(screen.getByTestId('archi-tree-mode')).toBeTruthy();
    expect(screen.getByTestId('archi-canvas')).toBeTruthy();
    expect(screen.getByTestId('archi-drawer')).toBeTruthy();
    // 文件树不参与首屏：既不挂载也不取数
    expect(callsOf('archi_file_tree')).toHaveLength(0);
    expect(screen.queryByTestId('archi-file-tree')).toBeNull();
    expect(screen.queryByTestId('archi-file-tree-loading')).toBeNull();

    // 面板与文档分段各取一次元素详情（右栏两处消费同一 hook）
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(2));
    expect(callsOf('archi_module')[0]).toEqual({ root: 'C:\\demo\\alpha', element: 'App' });
    expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('App');
    expect(callsOf('archi_graph')).toHaveLength(1);
  });

  it('应在点「文件」后恰取数一次（载荷逐字）且切回元素态零新增取数', async () => {
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    const baseline = {
      graph: callsOf('archi_graph').length,
      module: callsOf('archi_module').length,
      drift: callsOf('archi_drift').length,
    };
    expect(callsOf('archi_file_tree')).toHaveLength(0);

    switchTo('文件');
    await waitFor(() => expect(screen.getByTestId('archi-file-tree')).toBeTruthy());
    expect(callsOf('archi_file_tree')).toHaveLength(1);
    expect(callsOf('archi_file_tree')[0]).toEqual({ root: 'C:\\demo\\alpha' });
    expect(screen.getAllByTestId('archi-file-node').length).toBeGreaterThan(0);
    // 两视图不共存：元素树已卸载（正锚 = 文件树在场 + 计数）
    expect(screen.queryByTestId('archi-element-tree')).toBeNull();
    // 切换只换左栏组件：图 / 抽屉 / 漂移计数不变
    expect(callsOf('archi_graph')).toHaveLength(baseline.graph);
    expect(callsOf('archi_module')).toHaveLength(baseline.module);
    expect(callsOf('archi_drift')).toHaveLength(baseline.drift);

    switchTo('元素');
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    expect(callsOf('archi_file_tree')).toHaveLength(1);
  });

  it('应只把聚焦元素的 1-hop 成员画成节点（出边 / 入边 / 直接子元素，孙元素与点前缀兄弟不入图）', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    // 节点集 = 聚焦 + 直接子元素 + 入 / 出两个分区容器及其成员；悬空 Ghost 无元素体⇒跳过
    expect(renderedNodeIds().sort()).toEqual(
      [
        'Dst1',
        'Dst2',
        'Src1',
        'Src2',
        'Src3',
        'Svc',
        'Svc.A',
        'Svc.B',
        'incoming',
        'outgoing',
      ].sort(),
    );
    // 声明序 = 聚焦 → 子元素 → 入边分区（容器先于成员）→ 出边分区（容器先于成员）
    expect(flow().nodes.map((node) => node.id)).toEqual([
      'Svc',
      'Svc.A',
      'Svc.B',
      'incoming',
      'Src1',
      'Src2',
      'Src3',
      'outgoing',
      'Dst1',
      'Dst2',
    ]);
    // 孙元素 / 点前缀相近的兄弟 / 未声明目标 零出现
    for (const excluded of ['Svc.A.Deep', 'SvcX', 'Ghost']) {
      expect(screen.queryByTestId(`rf__node-${excluded}`)).toBeNull();
    }
  });

  it('应按分区布局给出节点坐标（入 / 出边列分居两侧、聚焦卡片与分区垂直居中）', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    const byId = new Map(flow().nodes.map((node) => [node.id, node]));
    const focus = byId.get('Svc')!;
    const incoming = byId.get('incoming')!;
    const outgoing = byId.get('outgoing')!;

    // 三分区横排：入边列最左（0）→ 聚焦卡片（入边宽 220 + 区间 120）→ 出边列（聚焦右缘 + 120）
    expect(incoming.position).toEqual({ x: 0, y: 0 });
    expect(focus.position.x).toBe(220 + 120);
    expect(outgoing.position.x).toBe(focus.position.x + (focus.width ?? 0) + 120);
    // 分区定尺：成员徽章 160×36、行距 40、上下留白 30 → n 行高 76n + 56。
    // 入边 3 个成员（284），出边 2 个成员（悬空 Ghost 无元素体 ⇒ 不入分区，208）。
    expect(incoming).toMatchObject({ width: 220, height: 284 });
    expect(outgoing).toMatchObject({ width: 220, height: 208 });
    // 较矮的分区 / 卡片按最高分区（284）垂直居中
    expect(focus.position.y).toBe((284 - (focus.height ?? 0)) / 2 + 18);
    expect(outgoing.position.y).toBe((284 - 208) / 2);

    // 分区成员以父容器相对坐标自顶向下排（徽章 x = 30，行距 76）；
    // 节点 DOM 的 transform 为绝对坐标（父容器位置 + 相对坐标）
    expect(nodeTransform('incoming')).toBe('translate(0px,0px)');
    expect(nodeTransform('Src1')).toBe('translate(30px,66px)');
    expect(nodeTransform('Src2')).toBe('translate(30px,142px)');
    expect(nodeTransform('Src3')).toBe('translate(30px,218px)');
    expect(nodeTransform('Dst1')).toBe(
      `translate(${outgoing.position.x + 30}px,${outgoing.position.y + 66}px)`,
    );
    expect(nodeTransform('Dst2')).toBe(
      `translate(${outgoing.position.x + 30}px,${outgoing.position.y + 142}px)`,
    );
    expect(nodeTransform('Svc')).toBe(`translate(${focus.position.x}px,${focus.position.y}px)`);
  });

  it('应把直接子元素挂到聚焦卡片下（parentId / extent，圆节点定尺）', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    const byId = new Map(flow().nodes.map((node) => [node.id, node]));
    // 聚焦卡片随子元素包围盒撑开（定尺由力布局包围盒给出，非固定常量）
    expect(byId.get('Svc')?.type).toBe('focus');
    expect(byId.get('Svc')?.parentId).toBeUndefined();
    expect(byId.get('Svc')?.width).toBeGreaterThan(0);
    expect(byId.get('Svc')?.height).toBeGreaterThan(0);
    for (const child of ['Svc.A', 'Svc.B']) {
      expect(byId.get(child)).toMatchObject({
        type: 'child',
        parentId: 'Svc',
        extent: 'parent',
        width: 20,
        height: 20,
      });
    }
    // 子元素圆完整落在卡片内容区内（标题带高 36 之下）
    const card = byId.get('Svc')!;
    for (const childId of ['Svc.A', 'Svc.B']) {
      const child = byId.get(childId)!;
      expect(child.position.x).toBeGreaterThanOrEqual(0);
      expect(child.position.x + 20).toBeLessThanOrEqual(card.width ?? 0);
      expect(child.position.y).toBeGreaterThanOrEqual(36);
      expect(child.position.y + 20).toBeLessThanOrEqual(card.height ?? 0);
    }
    // 邻域成员挂在对应分区下（定尺徽章）；分区容器自身无 parentId
    for (const fqn of ['Src1', 'Src2', 'Src3']) {
      expect(byId.get(fqn)).toMatchObject({
        type: 'sibling',
        parentId: 'incoming',
        extent: 'parent',
        width: 160,
        height: 36,
      });
    }
    for (const fqn of ['Dst1', 'Dst2']) {
      expect(byId.get(fqn)).toMatchObject({
        type: 'sibling',
        parentId: 'outgoing',
        extent: 'parent',
        width: 160,
        height: 36,
      });
    }
    expect(byId.get('incoming')?.type).toBe('zone');
    expect(byId.get('outgoing')?.type).toBe('zone');
  });

  it('应把入边列与出边列各渲成虚线分区节点（分区入节点集、标题固定）', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());
    await waitFor(() => expect(screen.getByTestId('rf__node-incoming')).toBeTruthy());

    const incoming = screen.getByTestId('rf__node-incoming');
    const outgoing = screen.getByTestId('rf__node-outgoing');
    // 分区是节点（入节点集、可被点击），标题逐字
    expect(within(incoming).getByTestId('archi-canvas-node').textContent).toContain(
      '被以下模块引用',
    );
    expect(within(outgoing).getByTestId('archi-canvas-node').textContent).toContain('引用以下模块');
    // 成员挂在分区内（8 个成员节点 + 2 个分区容器）
    expect(renderedNodeIds()).toHaveLength(10);
    // 分区成员不落进聚焦卡片区域：入 / 出边列 x 均在卡片两侧之外
    const byId = new Map(flow().nodes.map((node) => [node.id, node]));
    const card = byId.get('Svc')!;
    const incomingZone = byId.get('incoming')!;
    const outgoingZone = byId.get('outgoing')!;
    for (const fqn of ['Src1', 'Src2', 'Src3']) {
      const member = byId.get(fqn)!;
      expect(incomingZone.position.x + member.position.x).toBeLessThan(card.position.x);
    }
    for (const fqn of ['Dst1', 'Dst2']) {
      const member = byId.get(fqn)!;
      expect(outgoingZone.position.x + member.position.x).toBeGreaterThanOrEqual(
        card.position.x + (card.width ?? 0),
      );
    }
  });

  it('应在无入边时只渲出边分区（有空成员的分区才出现）', async () => {
    serveGraph({
      elements: [element('Solo'), element('Peer')],
      relations: [relation('Solo', 'Peer', null)],
      diagnostics: [],
    });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Solo')).toBeTruthy());
    expect(screen.queryByTestId('rf__node-incoming')).toBeNull();
    expect(screen.getByTestId('rf__node-outgoing')).toBeTruthy();
  });

  it('应把子元素之间的依赖画成直线边（straight），不进入邻域分区', async () => {
    serveGraph({
      elements: [element('Mod'), element('Mod.A'), element('Mod.B')],
      relations: [relation('Mod.A', 'Mod.B', '子模块依赖')],
      diagnostics: [],
    });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Mod')).toBeTruthy());

    // 两端皆为直接子元素 ⇒ straight 边；不产生入 / 出边分区
    expect(flow().nodes.map((node) => `${node.id}:${node.type}`)).toEqual([
      'Mod:focus',
      'Mod.A:child',
      'Mod.B:child',
    ]);
    const inside = flow().edges.find((edge) => edge.id === 'Mod.A->Mod.B');
    expect(inside).toMatchObject({
      type: 'straight',
      source: 'Mod.A',
      target: 'Mod.B',
    });

    await measureNodes();
    await waitFor(() => expect(screen.queryByTestId('rf__edge-Mod.A->Mod.B')).not.toBeNull());
    const path = screen
      .getByTestId('rf__edge-Mod.A->Mod.B')
      .querySelector('.react-flow__edge-path');
    // 自定义直线边：圆心连线路径（M 起点 L 终点）
    expect(path?.getAttribute('d')).toMatch(/^M [\d.eE+-]+,[\d.eE+-]+ L [\d.eE+-]+,[\d.eE+-]+$/);
  });

  it('应把依赖方（from）按依赖深度排在左侧（箭头呈从左向右）', async () => {
    serveGraph({
      elements: [element('Mod'), element('Mod.A'), element('Mod.B'), element('Mod.C')],
      relations: [relation('Mod.A', 'Mod.B', 'A 依赖 B'), relation('Mod.B', 'Mod.C', 'B 依赖 C')],
      diagnostics: [],
    });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Mod')).toBeTruthy());

    const byId = new Map(flow().nodes.map((node) => [node.id, node]));
    const xOf = (id: string) => byId.get(id)?.position.x ?? NaN;
    expect(xOf('Mod.A')).toBeLessThan(xOf('Mod.B'));
    expect(xOf('Mod.B')).toBeLessThan(xOf('Mod.C'));
  });

  it('应把邻域关系画成曲线边（普通贝塞尔路径 + 与直线边同款自绘箭头）', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    // 邻域入 / 出边一律走 curve 类型（自定义曲线边）
    expect(flow().edges.every((edge) => edge.type === 'curve')).toBe(true);

    await measureNodes();
    const edge = screen.getByTestId('rf__edge-Src1->Svc').querySelector('.react-flow__edge-path');
    // 普通曲线：三次贝塞尔（M 起点 C 两控制点 终点）
    expect(edge?.getAttribute('d')).toMatch(/^M[\d.eE+-]+,[\d.eE+-]+ C/);
    // 与直线边同款自绘箭头（同一 marker）
    expect(edge?.getAttribute('marker-end')).toBe('url(#center-arrow-Src1->Svc)');
  });

  it('应按短名渲染节点文案（末段短名，节点不呈标记点）', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    expect(nodeText('Svc')).toBe('Svc');
    expect(nodeText('Src1')).toBe('Src1');
    expect(nodeText('Svc.A')).toBe('A');
    expect(nodeText('Svc.B')).toBe('B');
    expect(nodeText('incoming')).toBe('被以下模块引用');
    expect(nodeText('outgoing')).toBe('引用以下模块');
    // 节点类型：聚焦卡片 / 子元素圆 / 邻域徽章 / 入出边分区
    expect(flow().nodes.map((node) => `${node.id}:${node.type}`)).toEqual([
      'Svc:focus',
      'Svc.A:child',
      'Svc.B:child',
      'incoming:zone',
      'Src1:sibling',
      'Src2:sibling',
      'Src3:sibling',
      'outgoing:zone',
      'Dst1:sibling',
      'Dst2:sibling',
    ]);
    expect(Object.keys(flow().nodeTypes)).toEqual(['focus', 'child', 'sibling', 'zone']);
  });

  it('应只画与聚焦相连的边（id / 端点 / style 逐值），无关边零出现', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    const edges = flow().edges;
    expect(edges.map((edge) => edge.id)).toEqual([
      'Src1->Svc',
      'Src2->Svc',
      'Src3->Svc',
      'Svc->Dst1',
      'Svc->Dst2',
      'Svc->Ghost',
    ]);
    expect(edges.map((edge) => `${edge.source}->${edge.target}`)).toEqual([
      'Src1->Svc',
      'Src2->Svc',
      'Src3->Svc',
      'Svc->Dst1',
      'Svc->Dst2',
      'Svc->Ghost',
    ]);
    // style 由两通道确定性给出：颜色 = 边标记（none 主色 / unfulfilled 失败色 /
    // crossKind 橙），线形 = 声明形态（三条边两张清单皆空 ⇒ 全实线）
    expect(edges.map((edge) => edge.style)).toStrictEqual([
      NEUTRAL,
      NEUTRAL,
      UNFULFILLED,
      NEUTRAL,
      CROSS_KIND,
      NEUTRAL,
    ]);
    // 无关边（Src1 -> Dst1）不入图
    expect(edges.some((edge) => edge.id === 'Src1->Dst1')).toBe(false);
  });

  it('应在真实 DOM 渲染连线（隐形把手就位、悬空关系无节点不入图）', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    // 每节点一对隐形把手：出边右、入边左（xyflow 据此求边坐标）
    const svc = screen.getByTestId('rf__node-Svc');
    expect(svc.querySelectorAll('.react-flow__handle.source')).toHaveLength(1);
    expect(svc.querySelectorAll('.react-flow__handle.target')).toHaveLength(1);

    await measureNodes();
    // 6 条关系里 `Svc -> Ghost` 指向未声明元素（无节点体）⇒ 只渲 5 条
    await waitFor(() => expect(document.querySelectorAll('.react-flow__edge')).toHaveLength(5));
    for (const id of ['Src1->Svc', 'Src2->Svc', 'Src3->Svc', 'Svc->Dst1', 'Svc->Dst2']) {
      expect(screen.queryByTestId(`rf__edge-${id}`)).not.toBeNull();
    }
    expect(screen.queryByTestId('rf__edge-Svc->Ghost')).toBeNull();

    // 样式同 props 面：none 主色 ×3 / unfulfilled 失败色 / crossKind 橙；三条边两张
    // 清单皆空 ⇒ 全实线（`strokeDasharray` 零命中）
    const styles = [...document.querySelectorAll<SVGPathElement>('.react-flow__edge-path')].map(
      (path) => path.getAttribute('style') ?? '',
    );
    expect(styles).toHaveLength(5);
    expect(styles.filter((style) => style.includes('var(--chart-2)'))).toHaveLength(3);
    expect(styles.filter((style) => style.includes('var(--fail)'))).toHaveLength(1);
    expect(styles.filter((style) => style.includes('var(--warn)'))).toHaveLength(1);
    expect(styles.filter((style) => style.includes(GRANULARITY_DASH))).toHaveLength(0);
  });

  it('应以只读交互选项装配 ReactFlow（禁拖 / 禁连 / 禁缩放 / 初视口适配全图）', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    const props = flow();
    expect(props.nodesDraggable).toBe(false);
    expect(props.nodesConnectable).toBe(false);
    expect(props.zoomOnScroll).toBe(false);
    expect(props.zoomOnDoubleClick).toBe(false);
    expect(props.panOnScroll).toBe(true);
    expect(props.fitView).toBe(true);
    expect(props.fitViewOptions).toEqual({ padding: 0.2, minZoom: 0.5, maxZoom: 1 });
    // 节点集含入 / 出边分区两个容器（8 个成员 + 2 个分区）
    expect(props.nodes).toHaveLength(10);
    expect(props.edges).toHaveLength(6);
  });

  it('应只在邻域曲线边中点落标记点（内部直线边无数字，清单经 aria-label 全量可读）', async () => {
    const graph = hubGraph();
    graph.relations[0] = { ...graph.relations[0], apis: ['Token', 'Session'] };
    graph.relations.push({ ...relation('Svc.A', 'Svc.B', '子模块依赖'), apis: ['Cache'] });
    serveGraph(graph);
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());
    await measureNodes();

    // 两条声明了 API 的关系里，只有邻域曲线边落标记；内部直线边（Svc.A → Svc.B）不落数字
    await waitFor(() => expect(screen.getAllByTestId('archi-edge-label')).toHaveLength(1));
    const markers = screen.getAllByTestId('archi-edge-label');
    expect(markers.map((marker) => marker.getAttribute('aria-label'))).toEqual([
      'API（2）：Token、Session',
    ]);
    for (const marker of markers) {
      expect(marker.style.left).not.toBe('');
      expect(marker.style.top).not.toBe('');
    }
  });
});

describe('边两通道（颜色 × 线形正交）', () => {
  /** 两通道混合语料：聚焦 `Svc`，曲线边（入边）与直线边（子元素之间）各两种形态。 */
  function channelGraph(): ArchiGraph {
    return {
      elements: [
        element('Svc', { kind: 'package' }),
        element('Src1'),
        element('Src2'),
        element('Svc.A'),
        element('Svc.B'),
        element('Svc.C'),
      ],
      relations: [
        { ...relation('Src1', 'Svc', '入边一'), types: ['TypeOnCurve'] },
        { ...relation('Src2', 'Svc', '入边二'), apis: ['Token'] },
        { ...relation('Svc.A', 'Svc.B', '子边一'), types: ['TypeOnStraight'] },
        { ...relation('Svc.A', 'Svc.C', '子边二'), apis: ['Name'], types: ['TypeMixed'] },
      ],
      diagnostics: [],
    };
  }

  /** 某条边的样式（缺席即测试自身缺陷）。 */
  function styleOf(id: string): Record<string, unknown> {
    const edge = flow().edges.find((candidate) => candidate.id === id);
    if (edge === undefined) throw new Error(`图里应含边 ${id}`);
    return edge.style;
  }

  it('应让纯 types 边虚线、apis 非空边实线（curve / straight 两分支同批）', async () => {
    serveGraph(channelGraph());
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    // 入边（curve）+ 子边（straight）两分支都同时应用两通道
    expect(flow().edges.map((edge) => edge.id)).toEqual([
      'Src1->Svc',
      'Src2->Svc',
      'Svc.A->Svc.B',
      'Svc.A->Svc.C',
    ]);
    expect(styleOf('Src1->Svc')).toStrictEqual(TYPES_ONLY);
    expect(styleOf('Src2->Svc')).toStrictEqual(NEUTRAL);
    expect(styleOf('Svc.A->Svc.B')).toStrictEqual(TYPES_ONLY);
    expect(styleOf('Svc.A->Svc.C')).toStrictEqual(NEUTRAL);
    expect(flow().edges.map((edge) => edge.type)).toEqual([
      'curve',
      'curve',
      'straight',
      'straight',
    ]);
  });

  it('应在两张清单皆空时给状态色实线（不隐形、不删除）', async () => {
    serveGraph({
      elements: [element('Svc', { kind: 'package' }), element('Src1')],
      relations: [relation('Src1', 'Svc', '入边')],
      diagnostics: [],
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    expect(styleOf('Src1->Svc')).toStrictEqual(NEUTRAL);
    await measureNodes();
    const styles = [...document.querySelectorAll<SVGPathElement>('.react-flow__edge-path')].map(
      (path) => path.getAttribute('style') ?? '',
    );
    expect(styles).toHaveLength(1);
    expect(styles[0]).toContain('var(--chart-2)');
    expect(styles[0]).not.toContain(GRANULARITY_DASH);
  });

  it('应让颜色与线形互不读取（同一 unfulfilled 标记下两形态各取一条通道）', async () => {
    serveGraph({
      elements: [element('Svc', { kind: 'package' }), element('Src1'), element('Src2')],
      relations: [
        { ...relation('Src1', 'Svc', '入边一', 'unfulfilled'), apis: ['Token'] },
        { ...relation('Src2', 'Svc', '入边二', 'unfulfilled'), types: ['TypeA'] },
      ],
      diagnostics: [],
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    // 线形不随状态变、颜色不随清单变
    expect(styleOf('Src1->Svc')).toStrictEqual(UNFULFILLED);
    expect(styleOf('Src2->Svc')).toStrictEqual({
      stroke: 'var(--fail)',
      strokeDasharray: GRANULARITY_DASH,
    });
  });

  it('中点标记列 apis 和 types', async () => {
    serveGraph({
      elements: [element('Svc', { kind: 'package' }), element('Src1'), element('Src2')],
      relations: [
        { ...relation('Src1', 'Svc', '入边一'), apis: ['Token', 'Session'] },
        { ...relation('Src2', 'Svc', '入边二'), types: ['TypeA', 'TypeB'] },
      ],
      diagnostics: [],
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());
    await measureNodes();

    await waitFor(() => expect(screen.getAllByTestId('archi-edge-label')).toHaveLength(2));
    const [apiRelation, typeRelation] = screen.getAllByTestId('archi-edge-label');
    expect(apiRelation.getAttribute('aria-label')).toBe('API（2）：Token、Session');
    expect(typeRelation.getAttribute('aria-label')).toBe('TYPE（2）：TypeA、TypeB');
  });

  it('应在选中边上加粗两分支一致（curve / straight 同判）', async () => {
    serveSelectable({
      elements: [
        element('Svc', { kind: 'package' }),
        element('Src1'),
        element('Svc.A'),
        element('Svc.B'),
      ],
      relations: [relation('Src1', 'Svc', '入边'), relation('Svc.A', 'Svc.B', '子边')],
      diagnostics: [],
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();

    await clickEdge('Src1->Svc');
    await waitFor(() => expect(screen.getByTestId('archi-relation-info')).toBeTruthy());
    expect(styleOf('Src1->Svc')).toMatchObject({ strokeWidth: 2 });
    expect(styleOf('Svc.A->Svc.B').strokeWidth).toBeUndefined();

    await clickEdge('Svc.A->Svc.B');
    await waitFor(() =>
      expect(styleOf('Svc.A->Svc.B')).toMatchObject({ stroke: 'var(--chart-2)', strokeWidth: 2 }),
    );
    expect(styleOf('Src1->Svc').strokeWidth).toBeUndefined();
  });
});

describe('缺省聚焦与 1-hop 边界', () => {
  it('应跳过首个元素不是顶层元素的声明序，聚焦到首个顶层元素', async () => {
    serveGraph({
      elements: [element('A.B'), element('A'), element('A.C')],
      relations: [],
      diagnostics: [],
    });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    // 首个元素 `A.B` 带 `.` ⇒ 不是顶层；`A` 才是缺省聚焦
    // 节点 DOM 在测量回调之后才挂载，候等条件须覆盖节点集（只等抽屉文案会读到空集）
    await waitFor(() => {
      expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('A');
      expect(renderedNodeIds().sort()).toEqual(['A', 'A.B', 'A.C']);
    });
    expect(nodeTransform('A')).toBe('translate(0px,18px)');
    // 直接子元素：圆节点挂聚焦卡片下，落在卡片内容区内（力布局坐标，不逐像素断言）
    const byId = new Map(flow().nodes.map((node) => [node.id, node]));
    expect(byId.get('A.B')).toMatchObject({ type: 'child', parentId: 'A', width: 20, height: 20 });
    expect(byId.get('A.C')).toMatchObject({ type: 'child', parentId: 'A', width: 20, height: 20 });
    const card = byId.get('A')!;
    for (const childId of ['A.B', 'A.C']) {
      const child = byId.get(childId)!;
      expect(child.position.x).toBeGreaterThanOrEqual(0);
      expect(child.position.y).toBeGreaterThanOrEqual(36);
      expect(child.position.x + 20).toBeLessThanOrEqual(card.width ?? 0);
      expect(child.position.y + 20).toBeLessThanOrEqual(card.height ?? 0);
    }
  });

  it('应在无任何顶层元素时以首个元素为聚焦', async () => {
    serveGraph({
      elements: [element('A.B'), element('A.C')],
      relations: [],
      diagnostics: [],
    });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => {
      expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('A.B');
      expect(renderedNodeIds()).toEqual(['A.B']);
    });
  });

  it('应在元素树点击后按新邻域重算且零取数（archi_graph 计数不变）', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    // 缺省即元素树：无需切换即可点击
    await waitFor(() => expect(screen.getAllByTestId('archi-tree-node').length).toBeGreaterThan(0));
    await openGraph();
    const graphCalls = callsOf('archi_graph').length;

    const src1Node = screen
      .getAllByTestId('archi-tree-node')
      .find((node) => node.getAttribute('data-fqn') === 'Src1')!;
    fireEvent.click(src1Node);
    await waitFor(() => expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('Src1'));

    // 聚焦 Src1 的邻域：出边（Svc / Dst1 成出边分区）+ 无入边 + 无子元素
    expect(renderedNodeIds().sort()).toEqual(['Dst1', 'Src1', 'Svc', 'outgoing']);
    expect(flow().edges.map((edge) => edge.id)).toEqual(['Src1->Svc', 'Src1->Dst1']);
    // 聚焦卡片（160×36）与两条徽章的出边分区（220×208）垂直居中：
    // 卡片 (0,86)，分区 (280,0)，徽章相对 (30,66) / (30,142)
    expect(nodeTransform('Src1')).toBe('translate(0px,104px)');
    expect(nodeTransform('outgoing')).toBe('translate(280px,0px)');
    // 成员坐标是绝对坐标（父容器 280,0 + 相对 30,66 / 30,142）
    expect(nodeTransform('Svc')).toBe('translate(310px,66px)');
    expect(nodeTransform('Dst1')).toBe('translate(310px,142px)');

    expect(callsOf('archi_graph')).toHaveLength(graphCalls);
    expect(callsOf('archi_module').at(-1)).toEqual({
      root: 'C:\\demo\\alpha',
      element: 'Src1',
    });
  });

  it('应在画布节点点击时切换聚焦（节点 id 即 FQN，零取数）', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Dst1')).toBeTruthy());
    const graphCalls = callsOf('archi_graph').length;

    fireEvent.click(screen.getByTestId('rf__node-Dst1'));
    await waitFor(() => expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('Dst1'));
    // 聚焦 Dst1：入边 Svc / Src1（无关边）+ 无出边 + 无子元素
    expect(renderedNodeIds().sort()).toEqual(['Dst1', 'Src1', 'Svc', 'incoming']);
    expect(callsOf('archi_graph')).toHaveLength(graphCalls);
  });
});

describe('漂移面接线（AC-19）', () => {
  it('应在有报告时把未兑现声明的边与节点标成 unfulfilled', async () => {
    serveGraphAndDrift(
      healthyGraph(),
      driftReport({
        declarations: [
          {
            kind: 'unfulfilledDeclaration',
            from: 'App.Auth',
            to: 'App.Billing',
            message: '本次扫描面内未见 App.Auth → App.Billing 的 import',
            occurrences: [],
          },
        ],
      }),
    );
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());

    // 节点：不呈标记点，只呈短名（节点标记不呈现）
    expect(screen.queryAllByTestId('archi-node-mark')).toHaveLength(0);

    // 边：命中项转失败色（unfulfilled），线形仍由声明形态给（两张清单皆空 ⇒ 实线）
    await measureNodes();
    const styles = [...document.querySelectorAll<SVGPathElement>('.react-flow__edge-path')].map(
      (path) => path.getAttribute('style') ?? '',
    );
    expect(styles).toHaveLength(1);
    expect(styles.filter((style) => style.includes('var(--fail)'))).toHaveLength(1);
    expect(styles.filter((style) => style.includes(GRANULARITY_DASH))).toHaveLength(0);
    expect(styles.filter((style) => style.includes('var(--chart-2)'))).toHaveLength(0);
  });

  it('应在豁免留痕时把边标成 exempt（灰实线），节点标记零改动', async () => {
    serveGraphAndDrift(
      healthyGraph(),
      driftReport({
        suppressed: [
          {
            kind: 'undeclaredDependency',
            element: null,
            from: 'App.Auth',
            to: 'App.Billing',
            reason: '迁移期允许',
          },
        ],
      }),
    );
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    expect(screen.queryAllByTestId('archi-node-mark')).toHaveLength(0);

    await measureNodes();
    const styles = [...document.querySelectorAll<SVGPathElement>('.react-flow__edge-path')].map(
      (path) => path.getAttribute('style') ?? '',
    );
    // exempt = 灰实线（状态不改线形，两张清单皆空 ⇒ 无 strokeDasharray）
    expect(flow().edges[0]?.style).toStrictEqual(EXEMPT);
    expect(styles).toHaveLength(1);
    expect(
      styles.filter(
        (style) => style.includes('var(--muted-foreground)') && !style.includes(GRANULARITY_DASH),
      ),
    ).toHaveLength(1);
  });

  it('应在漂移取数失败时照常渲染零标记图并呈现行内提示', async () => {
    serveGraphAndDrift(healthyGraph(), new Error('archi_drift 不可用'));
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('archi-drift-error')).toBeTruthy());
    expect(screen.getByTestId('archi-drift-error').textContent).toContain('漂移取数失败');
    expect(screen.queryByTestId('archi-canvas-error')).toBeNull();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    expect(screen.queryAllByTestId('archi-node-mark')).toHaveLength(0);
  });

  it('应在 clean / skipped / noChanges 三态下全图零标记且节点边照常渲染', async () => {
    const edgeStyles = (): string[] =>
      [...document.querySelectorAll<SVGPathElement>('.react-flow__edge-path')].map(
        (path) => path.getAttribute('style') ?? '',
      );

    // 基线：干净报告的节点 / 边数（三态逐值对照「与无漂移时相等」）
    serveGraphAndDrift(healthyGraph(), driftReport({ status: 'clean' }));
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    await measureNodes();
    const baselineNodes = renderedNodeIds().length;
    const baselineEdges = edgeStyles().length;
    expect(baselineNodes).toBeGreaterThan(0);
    expect(baselineEdges).toBeGreaterThan(0);
    cleanup();

    for (const status of ['clean', 'skipped', 'noChanges'] as const) {
      serveGraphAndDrift(healthyGraph(), driftReport({ status }));
      render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
      await openGraph();
      await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
      await measureNodes();

      // 全图零标记：边样式全为正常色（无灰 / 无虚线），节点不呈标记点
      expect(screen.queryAllByTestId('archi-node-mark')).toHaveLength(0);
      const styles = edgeStyles();
      expect(styles.every((style) => style.includes('var(--chart-2)'))).toBe(true);
      expect(styles.some((style) => style.includes('var(--muted-foreground)'))).toBe(false);

      // 节点 / 边照常渲染（与无漂移基线逐值相等——三态不塌图）
      expect(renderedNodeIds().length).toBe(baselineNodes);
      expect(styles.length).toBe(baselineEdges);
      cleanup();
    }
  });

  it('应在 archi_graph 与 archi_drift 双失败时以图错误为优先', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'archi_graph') return Promise.reject(new Error('模型解析失败（root 无效）'));
      if (command === 'archi_drift') return Promise.reject(new Error('archi_drift 不可用'));
      if (command === 'archi_module') return Promise.resolve(detailOf('App'));
      return Promise.resolve(null);
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);

    // 图错误面接管：既有的错误面板在场且载图失败文案
    await waitFor(() => expect(screen.getByTestId('archi-canvas-error')).toBeTruthy());
    expect(screen.getByTestId('archi-canvas-error').textContent).toContain('模型解析失败');
    // 漂移失败提示 MUST NOT 掩盖图错误（两失败不同权）
    expect(screen.queryByTestId('archi-drift-error')).toBeNull();
    expect(screen.queryAllByTestId('archi-canvas-node')).toHaveLength(0);
    expect(screen.queryAllByTestId(/^rf__node-/)).toHaveLength(0);
  });

  it('应在两种挂载形态下都把 root 逐值透传给 archi_drift（判定恒全仓、模式参已撤线）', async () => {
    for (const mode of ['full', 'incremental'] as const) {
      invokeMock.mockClear();
      serveGraphAndDrift(healthyGraph(), driftReport());
      render(<ArchitecturePanel root={'C:demoalpha'} mode={mode} />);
      await waitFor(() => expect(callsOf('archi_drift').length).toBeGreaterThan(0));
      expect(callsOf('archi_drift').at(-1)).toEqual({ root: 'C:demoalpha' });
      cleanup();
    }
  });

  it('应在聚焦切换后保持 archi_drift 调用次数不变（三触发纪律）', async () => {
    serveGraphAndDrift(healthyGraph(), driftReport());
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App.Auth')).toBeTruthy());
    const before = callsOf('archi_drift').length;
    expect(before).toBeGreaterThan(0);

    // 画布节点点击切换聚焦
    fireEvent.click(screen.getByTestId('rf__node-App.Auth'));
    await waitFor(() =>
      expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('App.Auth'),
    );

    // 文件树归属行点击再切一次（第二触发面：切到「文件」后文件树挂载）
    switchTo('文件');
    await waitFor(() => expect(screen.getByTestId('archi-file-tree')).toBeTruthy());
    const fileRow = screen
      .getAllByTestId('archi-file-node')
      .find((node) => node.getAttribute('data-path') === 'crates/core/archi');
    expect(fileRow).toBeTruthy();
    if (fileRow !== undefined) fireEvent.click(fileRow);
    await waitFor(() => expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('App'));

    // 零取数：一个宏任务窗口过后计数不增（聚焦不是取数触发）
    await act(async () => {
      await Promise.resolve();
    });
    expect(callsOf('archi_drift')).toHaveLength(before);
  });
});

describe('空态 / 加载态 / 取数失败 / 无根', () => {
  it('应在空模型（三数组皆空且零诊断）时呈现空态而非停摆面板', async () => {
    serveGraph({ elements: [], relations: [], diagnostics: [] });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-canvas-empty')).toBeTruthy());
    expect(screen.queryByTestId('archi-error-panel')).toBeNull();
    expect(screen.getByTestId('archi-canvas-empty').textContent).toContain('模型为空');
    expect(screen.queryByTestId('archi-canvas-node')).toBeNull();
  });

  it('应在首轮未回时呈现加载态（不提前落无根空态）', async () => {
    let resolveGraph: ((graph: ArchiGraph) => void) | undefined;
    invokeMock.mockImplementation((command: string) => {
      // 进程边界按命令名分发：图取数挂起、漂移与文件树取数立即返回
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_file_tree') return Promise.resolve(fileTree());
      return new Promise<ArchiGraph>((resolve) => {
        resolveGraph = resolve;
      });
    });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-canvas-loading')).toBeTruthy());
    expect(screen.getByTestId('archi-canvas-loading').textContent).toContain('解析中');
    expect(screen.queryByTestId('archi-canvas-empty')).toBeNull();

    await act(async () => {
      resolveGraph?.(healthyGraph());
    });
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    expect(screen.queryByTestId('archi-canvas-loading')).toBeNull();
    expect(callsOf('archi_file_tree')).toHaveLength(0);
  });

  it('应在 root 为 null 时不发 invoke 并呈现无根空态', async () => {
    render(<ArchitecturePanel root={null} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-canvas-empty')).toBeTruthy());
    expect(screen.getByTestId('archi-canvas-empty').textContent).toContain('无工作区根');
    expect(callsOf('archi_graph')).toHaveLength(0);
  });

  it('应在 archi_graph reject 时呈现错误面板（零节点零边）并在 root 变化后恢复', async () => {
    invokeMock.mockImplementationOnce(() => Promise.reject(new Error('root 无效（C:）')));
    const { rerender } = render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-canvas-error')).toBeTruthy());
    expect(screen.getByTestId('archi-canvas-error').textContent).toContain('root 无效');
    expect(screen.queryAllByTestId('archi-tree-node')).toHaveLength(0);
    expect(screen.queryAllByTestId('archi-file-node')).toHaveLength(0);
    expect(screen.queryAllByTestId(/^rf__node-/)).toHaveLength(0);

    rerender(<ArchitecturePanel root={'C:\\demo\\beta'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
  });

  it('应在 root 由 A 换到 B 时重新取数（新根新图）', async () => {
    const { rerender } = render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await waitFor(() => expect(callsOf('archi_graph')).toHaveLength(1));
    rerender(<ArchitecturePanel root={'C:\\demo\\beta'} mode="full" />);
    await waitFor(() => expect(callsOf('archi_graph')).toHaveLength(2));
    expect(callsOf('archi_graph')[1]).toEqual({ root: 'C:\\demo\\beta' });
  });
});

describe('mode 差异', () => {
  it('应在 full 模式下抽屉零 gate 控件', async () => {
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-drawer')).toBeTruthy());
    expect(screen.queryByTestId('archi-gate-readonly')).toBeNull();
    expect(screen.queryByTestId('archi-gate-select')).toBeNull();
  });
});

describe('停摆与文档警告无关', () => {
  it('应不因文档警告停摆（diagnostics 空即正常态，文档缺失不进图面判据）', async () => {
    serveGraph(healthyGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    expect(screen.queryByTestId('archi-error-panel')).toBeNull();
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
  });
});

describe('左栏文件树接线（AC-11 / AC-12 / AC-13）', () => {
  it('应缺省渲元素树且切到文件树时 testid 换面（两视图不共存）', async () => {
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    // 正锚：元素树在场 + 文件树零取数（否定断言只作补充）
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    expect(screen.getAllByTestId('archi-tree-node').length).toBeGreaterThan(0);
    expect(callsOf('archi_file_tree')).toHaveLength(0);

    switchTo('文件');
    await waitFor(() => expect(screen.getByTestId('archi-file-tree')).toBeTruthy());
    expect(screen.getAllByTestId('archi-file-node').length).toBeGreaterThan(0);
    expect(callsOf('archi_file_tree')).toHaveLength(1);
    expect(screen.queryByTestId('archi-element-tree')).toBeNull();

    switchTo('元素');
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    expect(screen.getAllByTestId('archi-tree-node').length).toBeGreaterThan(0);
    expect(screen.queryByTestId('archi-file-tree')).toBeNull();
    expect(callsOf('archi_file_tree')).toHaveLength(1);
  });

  it('应在两视图往返切换后只让文件树随重挂重取（图 / 抽屉 / 漂移零重取）', async () => {
    serveGraph(hubGraph());
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(2));

    const before = {
      graph: callsOf('archi_graph').length,
      module: callsOf('archi_module').length,
      drift: callsOf('archi_drift').length,
      tree: callsOf('archi_file_tree').length,
    };
    // 缺省视图零文件树取数：基准必为 0（切换后才有第 1 次）
    expect(before.tree).toBe(0);

    for (let round = 1; round <= 3; round += 1) {
      switchTo('文件');
      await waitFor(() => expect(screen.getByTestId('archi-file-tree')).toBeTruthy());
      expect(callsOf('archi_file_tree')).toHaveLength(before.tree + round);

      switchTo('元素');
      await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
      // 非活动分段面板整块卸载：元素态下文件树零节点
      expect(screen.queryAllByTestId('archi-file-node')).toHaveLength(0);
    }
    await act(async () => {
      await Promise.resolve();
    });

    expect(callsOf('archi_graph')).toHaveLength(before.graph);
    expect(callsOf('archi_module')).toHaveLength(before.module);
    expect(callsOf('archi_drift')).toHaveLength(before.drift);
    // 每次切回「文件」都重挂 FileTree，其自身取数随之重发 ⇒ 累计 = 基准 + 3
    expect(callsOf('archi_file_tree')).toHaveLength(before.tree + 3);
  });

  it('应在点文件树归属行后圈定范围并让抽屉取该元素（链路：tree → focus → drawer）', async () => {
    serveGraph(hubGraph());
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command === 'archi_graph') return Promise.resolve(hubGraph());
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_file_tree')
        return Promise.resolve(fileTree({ root: 'Svc', leaf: 'Src1' }));
      if (command === 'archi_module') {
        const fqn = typeof params?.element === 'string' ? params.element : '';
        return Promise.resolve(detailOf(fqn));
      }
      return Promise.resolve(null);
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    await openGraph();
    // 文件树是懒取数：切到「文件」分段才挂载
    switchTo('文件');
    await waitFor(() => expect(screen.getByTestId('archi-file-tree')).toBeTruthy());

    const row = screen
      .getAllByTestId('archi-file-node')
      .find((node) => node.getAttribute('data-path') === 'crates/core/archi');
    expect(row).toBeTruthy();
    fireEvent.click(row!);

    await waitFor(() => expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('Svc'));
    expect(callsOf('archi_module').at(-1)).toEqual({ root: 'C:demoalpha', element: 'Svc' });
    // 画布切到该元素的 1-hop 邻域（hub 图：入边 3 + 出边 2 + 子元素 2 + 两个分区容器）
    expect(renderedNodeIds().sort()).toEqual(
      [
        'Dst1',
        'Dst2',
        'Src1',
        'Src2',
        'Src3',
        'Svc',
        'Svc.A',
        'Svc.B',
        'incoming',
        'outgoing',
      ].sort(),
    );
  });

  it('应在画布节点点击后让文件树反查高亮多 path 元素（链路：canvas → focus → tree）', async () => {
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command === 'archi_graph') return Promise.resolve(hubGraph());
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_file_tree') {
        return Promise.resolve(fileTree({ root: 'Svc.A', leaf: 'Src1' }));
      }
      if (command === 'archi_module') {
        const fqn = typeof params?.element === 'string' ? params.element : '';
        return Promise.resolve(detailOf(fqn));
      }
      return Promise.resolve(null);
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());
    // 文件树在场需先切到「文件」分段（缺省分支是元素树）
    switchTo('文件');
    await waitFor(() => expect(screen.getByTestId('archi-file-tree')).toBeTruthy());
    const treeCalls = callsOf('archi_file_tree').length;
    expect(treeCalls).toBeGreaterThan(0);

    fireEvent.click(screen.getByTestId('rf__node-Svc.A'));
    await waitFor(() => expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('Svc.A'));

    // 文件树两行同 owners ⇒ 同时高亮，且反查是纯派生（零重取数）
    const highlighted = screen
      .queryAllByTestId('archi-file-node')
      .filter((row) => row.className.split(/\s+/).includes('bg-muted'));
    expect(highlighted.length).toBeGreaterThanOrEqual(2);
    expect(callsOf('archi_file_tree')).toHaveLength(treeCalls);
  });

  it('应在文件树取数失败时只落左栏行内提示，画布与抽屉照常（两取数面独立失败）', async () => {
    serveGraphAndDrift(healthyGraph(), driftReport());
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command === 'archi_graph') return Promise.resolve(healthyGraph());
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_file_tree') return Promise.reject(new Error('模型结构错（共 1 条）'));
      if (command === 'archi_module') {
        const fqn = typeof params?.element === 'string' ? params.element : '';
        return Promise.resolve(detailOf(fqn));
      }
      return Promise.resolve(null);
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    // 文件树是懒取数：切到「文件」才发起（失败面只发生在切过去之后）
    switchTo('文件');
    await openGraph();

    await waitFor(() => expect(screen.getByTestId('archi-file-tree-error')).toBeTruthy());
    const notice = screen.getByTestId('archi-file-tree-error').textContent ?? '';
    expect(notice).toContain('文件树取数失败');
    expect(notice).toContain('模型结构错');
    expect(notice).toContain('画布照常渲染');
    // 画布 / 抽屉照常
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    expect(screen.getByTestId('archi-drawer')).toBeTruthy();
    expect(flow().nodes.length).toBeGreaterThan(0);
    // 失败态不渲文件树本体
    expect(screen.queryByTestId('archi-file-tree')).toBeNull();

    // 切回「元素」：视图卸载 / 重挂语义不变，失败只留在文件视图
    switchTo('元素');
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    expect(screen.queryByTestId('archi-file-tree-error')).toBeNull();
  });

  it('应在文件树首轮未回时渲「解析中…」占位（树本体不挂载）', async () => {
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command === 'archi_graph') return Promise.resolve(healthyGraph());
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_file_tree') return new Promise<ArchiFileTree>(() => {});
      if (command === 'archi_module') {
        const fqn = typeof params?.element === 'string' ? params.element : '';
        return Promise.resolve(detailOf(fqn));
      }
      return Promise.resolve(null);
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    switchTo('文件');
    await openGraph();

    await waitFor(() => expect(screen.getByTestId('archi-file-tree-loading')).toBeTruthy());
    expect(screen.getByTestId('archi-file-tree-loading').textContent).toBe('解析中…');
    expect(screen.queryByTestId('archi-file-tree')).toBeNull();
    // 画布与抽屉照常（图取数已回）
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    expect(screen.getByTestId('archi-drawer')).toBeTruthy();
  });

  it('应在文件树返回空条目时渲「仓库内无源文件」（与加载态可辨）', async () => {
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command === 'archi_graph') return Promise.resolve(healthyGraph());
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_file_tree') return Promise.resolve({ entries: [] });
      if (command === 'archi_module') {
        const fqn = typeof params?.element === 'string' ? params.element : '';
        return Promise.resolve(detailOf(fqn));
      }
      return Promise.resolve(null);
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    switchTo('文件');
    await openGraph();

    await waitFor(() => expect(screen.getByTestId('archi-file-tree-empty')).toBeTruthy());
    expect(screen.getByTestId('archi-file-tree-empty').textContent).toBe('仓库内无源文件');
    expect(screen.queryByTestId('archi-file-tree-loading')).toBeNull();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
  });

  it('应在树失败后换 root 成功时清掉错误行并给出新根的条目', async () => {
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command === 'archi_graph') return Promise.resolve(healthyGraph());
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_file_tree') {
        return params?.root === 'B'
          ? Promise.resolve({
              entries: [fileEntry('crates/core/b', { kind: 'dir', owners: ['App'] })],
            })
          : Promise.reject(new Error('root 无效（C:）'));
      }
      if (command === 'archi_module') {
        const fqn = typeof params?.element === 'string' ? params.element : '';
        return Promise.resolve(detailOf(fqn));
      }
      return Promise.resolve(null);
    });
    const { rerender } = render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    switchTo('文件');
    await waitFor(() => expect(screen.getByTestId('archi-file-tree-error')).toBeTruthy());

    rerender(<ArchitecturePanel root={'B'} mode="full" />);
    // 换 root 触发图重取：正常态重挂 ⇒ 左栏回落缺省元素树（缺省值单点的又一证据）
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    expect(screen.queryByTestId('archi-file-tree-error')).toBeNull();
    switchTo('文件');
    await waitFor(() => expect(screen.getByTestId('archi-file-tree')).toBeTruthy());
    expect(screen.queryByTestId('archi-file-tree-error')).toBeNull();
    expect(callsOf('archi_file_tree').at(-1)).toEqual({ root: 'B' });
    expect(
      screen.getAllByTestId('archi-file-node').map((node) => node.getAttribute('data-path')),
    ).toContain('crates/core/b');
  });

  it('应在空模型分支下不挂载左栏（文件树与元素树皆缺席）', async () => {
    serveGraph({ elements: [], relations: [], diagnostics: [] });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);

    await waitFor(() => expect(screen.getByTestId('archi-canvas-empty')).toBeTruthy());
    // 正锚：早退分支 ⇒ 左栏整块不挂载，故文件树零取数（否定断言的支撑面）
    expect(callsOf('archi_file_tree')).toHaveLength(0);
    expect(screen.queryByTestId('archi-tree-mode')).toBeNull();
    expect(screen.queryByTestId('archi-element-tree')).toBeNull();
    expect(screen.queryByTestId('archi-file-tree')).toBeNull();
  });

  it('应让左栏三视图共用同一可调宽栏位（宽度不随视图变化）', async () => {
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    const columnOf = (): HTMLElement => screen.getByTestId('archi-tree-mode').parentElement!;
    const panelOf = (): HTMLElement => columnOf().closest('[data-panel]')!;
    const panel = panelOf();
    expect(panel, '左栏由 ResizablePanel 承载').not.toBeNull();
    expect(panel.closest('[data-group]')).not.toBeNull();

    switchTo('文件');
    await waitFor(() => expect(screen.getByTestId('archi-file-tree')).toBeTruthy());
    expect(columnOf(), '文件视图沿用同一栏位').toBe(
      screen.getByTestId('archi-tree-mode').parentElement,
    );
    expect(panelOf(), '面板元素不随视图切换重建').toBe(panel);

    switchTo('元素');
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    expect(panelOf(), '往返切换后仍不重建面板').toBe(panel);
  });
});

// ---------------------------------------------------------------------------
// 本变更：左栏第三视图（contract）+ `apiFindings` 下传 + full 模式权限
// ---------------------------------------------------------------------------

/** `archi_api_check` 的 DTO 夹具（三列缺省空；`enabled` 已随判据启用口径退役）。 */
function apiCheck(overrides: Record<string, unknown> = {}) {
  return {
    meta: { toolVersion: '0.6.40', commonDigest: `sha256:${'a'.repeat(64)}` },
    mismatched: [],
    orphaned: [],
    missing: [],
    ...overrides,
  };
}

/** 在既有装置上补 `archi_api_check` / `archi_api_generate` 分发臂。 */
function serveWithApiCheck(
  graph: ArchiGraph,
  report: ArchiDriftReport,
  check: Record<string, unknown> = apiCheck(),
): void {
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    if (command === 'archi_graph') return Promise.resolve(graph);
    if (command === 'archi_drift') return Promise.resolve(report);
    if (command === 'archi_module') {
      const fqn = typeof params?.element === 'string' ? params.element : '';
      return Promise.resolve(detailOf(fqn));
    }
    if (command === 'archi_file_tree') return Promise.resolve(fileTree());
    if (command === 'archi_api_check') return Promise.resolve(check);
    if (command === 'archi_api_generate') {
      return Promise.resolve({ written: [], unchanged: [] });
    }
    return Promise.reject(new Error(`未预期命令: ${command}`));
  });
}

/** 切到「契约」分段（左栏第三视图）。 */
function switchToContract(): void {
  switchTo('契约');
}

/** 报告夹具：含两条 `apiFindings`（面板 / 抽屉共用同一份报告）。 */
function reportWithFindings(): ArchiDriftReport {
  return {
    ...driftReport(),
    apiFindings: [
      {
        kind: 'apiRelationMismatch',
        category: 'signature',
        element: 'App.Auth',
        target: 'login',
        message: '契约签名与代码签名不一致',
        occurrences: [],
      },
      {
        kind: 'apiMissing',
        category: 'entry',
        element: 'App.Billing',
        target: 'compose',
        message: '实现缺失',
        occurrences: [],
      },
    ],
  };
}

describe('左栏第三视图（契约）', () => {
  it('应在点「契约」后只渲契约面板（两树均不在场）', async () => {
    serveWithApiCheck(healthyGraph(), reportWithFindings());
    render(<ArchitecturePanel root={'/ws'} mode="incremental" />);
    // 正锚先行：缺省分支是元素树（否定断言不得单独承担缺省判据）
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    expect(screen.getByTestId('archi-tree-mode')).toBeTruthy();

    switchToContract();
    await waitFor(() => expect(screen.getByTestId('archi-contract-panel')).toBeTruthy());
    // 已切到第三视图：正锚 = 契约面板在场 + 文件树零取数，两树均不在场
    expect(callsOf('archi_file_tree')).toHaveLength(0);
    expect(screen.queryByTestId('archi-element-tree')).toBeNull();
    expect(screen.queryByTestId('archi-file-tree')).toBeNull();
    // 三段布局齐备：左栏 + 画布 + 抽屉
    expect(screen.getByTestId('archi-canvas')).toBeTruthy();
    expect(screen.getByTestId('archi-drawer')).toBeTruthy();
  });

  it('应在三视图往返切换时零重取图 / 抽屉 / 漂移三条命令', async () => {
    serveWithApiCheck(healthyGraph(), reportWithFindings());
    render(<ArchitecturePanel root={'/ws'} mode="incremental" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    await waitFor(() => expect(callsOf('archi_graph').length).toBeGreaterThan(0));
    const baseline = {
      graph: callsOf('archi_graph').length,
      module: callsOf('archi_module').length,
      drift: callsOf('archi_drift').length,
    };

    for (let round = 0; round < 2; round += 1) {
      switchTo('元素');
      switchToContract();
      switchTo('文件');
      await waitFor(() => expect(screen.getByTestId('archi-file-tree')).toBeTruthy());
    }

    expect(callsOf('archi_graph').length).toBe(baseline.graph);
    expect(callsOf('archi_module').length).toBe(baseline.module);
    expect(callsOf('archi_drift').length).toBe(baseline.drift);
    // `archi_api_check` 每次进契约视图各一次（面板挂载即取数），不连带既有命令
    expect(callsOf('archi_api_check').length).toBe(2);
  });

  it('应把 apiFindings 下传到面板两轴与抽屉契约段', async () => {
    serveWithApiCheck(healthyGraph(), reportWithFindings());
    render(<ArchitecturePanel root={'/ws'} mode="incremental" />);
    await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());
    await openGraph();
    switchToContract();
    await waitFor(() => expect(screen.getByTestId('archi-contract-panel')).toBeTruthy());

    const findingsAxis = screen.getByTestId('archi-contract-axis-findings');
    await waitFor(() => expect(findingsAxis.textContent).toContain('判据（2）'));
    expect(
      within(findingsAxis)
        .queryAllByTestId('archi-contract-chip')
        .map((chip) => chip.getAttribute('data-category')),
    ).toEqual(['entry', 'signature']);

    // 抽屉契约段按 `element === fqn` 过滤：缺省聚焦 `App`（零判据 ⇒「本元素无漂移」）
    await waitFor(() =>
      expect(screen.getByTestId('archi-drawer').textContent).toContain('本元素无漂移'),
    );

    // 聚焦 `App.Auth` 后：只列本元素那一条判据（邻元素的事实不串场）
    fireEvent.click(
      within(findingsAxis)
        .queryAllByTestId('archi-contract-item')
        .find((item) => item.textContent?.includes('App.Auth'))!,
    );
    await waitFor(() =>
      expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('App.Auth'),
    );
    await waitFor(() =>
      expect(screen.getByTestId('archi-drawer').textContent).toContain('契约签名与代码签名不一致'),
    );
    expect(screen.getByTestId('archi-drawer').textContent).not.toContain('实现缺失');
  });

  it('应在判据条目点击时把聚焦传给抽屉（取数载荷随 fqn）', async () => {
    serveWithApiCheck(healthyGraph(), reportWithFindings());
    render(<ArchitecturePanel root={'/ws'} mode="incremental" />);
    await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());
    await openGraph();
    switchToContract();
    const findingsAxis = screen.getByTestId('archi-contract-axis-findings');
    await waitFor(() =>
      expect(within(findingsAxis).queryAllByTestId('archi-contract-item')).toHaveLength(2),
    );

    fireEvent.click(
      within(findingsAxis)
        .queryAllByTestId('archi-contract-item')
        .find((item) => item.textContent?.includes('App.Billing'))!,
    );
    await waitFor(() =>
      expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('App.Billing'),
    );
    expect(callsOf('archi_module').some((payload) => payload.element === 'App.Billing')).toBe(true);
    // 画布节点集合切到该元素的 1-hop 邻域（入边 App.Auth / 子元素 App.Billing.Invoice / 入边分区容器）
    expect(renderedNodeIds().sort()).toEqual([
      'App.Auth',
      'App.Billing',
      'App.Billing.Invoice',
      'incoming',
    ]);
  });

  it('应在 full 模式下零生成入口 + 一行只读提示', async () => {
    serveWithApiCheck(healthyGraph(), reportWithFindings());
    render(<ArchitecturePanel root={'/ws'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());
    switchToContract();
    await waitFor(() => expect(screen.getByTestId('archi-contract-panel')).toBeTruthy());
    await waitFor(() => expect(screen.getByTestId('archi-contract-check')).toBeTruthy());

    expect(screen.queryByTestId('archi-contract-generate')).toBeNull();
    expect(screen.getByTestId('archi-contract-readonly')).toBeTruthy();
    expect(callsOf('archi_api_generate')).toHaveLength(0);
  });

  it('应在 incremental 模式下渲染可用的生成入口', async () => {
    serveWithApiCheck(healthyGraph(), reportWithFindings());
    render(<ArchitecturePanel root={'/ws'} mode="incremental" />);
    await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());
    switchToContract();
    await waitFor(() =>
      expect((screen.getByTestId('archi-contract-generate') as HTMLButtonElement).disabled).toBe(
        false,
      ),
    );
  });

  it('应让契约视图与另两视图共用同一可调宽栏位（宽度不随视图变化）', async () => {
    serveWithApiCheck(healthyGraph(), reportWithFindings());
    render(<ArchitecturePanel root={'/ws'} mode="incremental" />);
    await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());

    const columnOf = (): HTMLElement => screen.getByTestId('archi-tree-mode').parentElement!;
    const panelOf = (): HTMLElement => columnOf().closest('[data-panel]')!;
    const panel = panelOf();
    expect(panel).not.toBeNull();
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
    expect(panelOf(), '元素视图沿用同一栏位').toBe(panel);
    switchTo('文件');
    await waitFor(() => expect(screen.getByTestId('archi-file-tree')).toBeTruthy());
    expect(panelOf(), '文件视图沿用同一栏位').toBe(panel);
    switchToContract();
    await waitFor(() => expect(screen.getByTestId('archi-contract-panel')).toBeTruthy());
    expect(panelOf(), '契约视图沿用同一栏位').toBe(panel);
  });
});

describe('右栏文档分段（api 三路径 → FileViewer → read_file）', () => {
  it('应在文档分段按非空 api 路径出文件页签并逐页签读取（载荷 = root + repo 相对串）', async () => {
    const contractPath = '.dev-team/architecture/models/App.Auth.md';
    const schemaPath = '.dev-team/architecture/models/App.Auth.schema.json';
    const generatedPath = 'src/auth.i.ts';
    invokeMock.mockImplementation((command: string) => {
      if (command === 'archi_graph') return Promise.resolve(healthyGraph());
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_module') {
        return Promise.resolve({
          ...detailOf('App'),
          api: { status: 'declared', contractPath, schemaPath, generatedPath },
        });
      }
      if (command === 'archi_file_tree') return Promise.resolve(fileTree());
      if (command === 'archi_api_check') return Promise.resolve(apiCheck());
      if (command === 'read_file') {
        const content = '# 契约\n';
        return Promise.resolve({
          content,
          stat: { size: content.length, modifiedMs: null, isFile: true, isDir: false },
          offset: 0,
          nextOffset: content.length,
          truncated: false,
          encoding: 'utf8',
        });
      }
      return Promise.reject(new Error(`未预期命令: ${command}`));
    });

    render(<ArchitecturePanel root={'/ws'} mode="incremental" />);
    await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());

    // 缺省分段即「文档」：首个路径页签挂载即取正文（零点击）
    await waitFor(() => expect(callsOf('read_file')).toHaveLength(1));
    expect(callsOf('read_file')[0]).toEqual({
      path: `/ws/${contractPath}`,
      offset: null,
      limit: null,
    });
    // 三条非空路径各自成页签（路径为 null 才不出页签）
    expect(docTabs()).toEqual(['文档', '接口契约', '接口代码']);
    fireEvent.click(screen.getByRole('tab', { name: '接口契约' }));
    await waitFor(() => expect(callsOf('read_file')).toHaveLength(2));
    expect(callsOf('read_file')[1]).toEqual({
      path: `/ws/${schemaPath}`,
      offset: null,
      limit: null,
    });
    // 链路只经既有读面：不触发生成命令
    expect(callsOf('archi_api_generate')).toHaveLength(0);
  });
});

/**
 * 用给定 `api` 三路径跑一次右栏「文档」分段（每条用例各自起一棵临时树，断言互不串门）。
 */
async function renderDocSection(api: {
  status: 'declared' | 'none';
  contractPath: string | null;
  schemaPath: string | null;
  generatedPath: string | null;
}): Promise<void> {
  invokeMock.mockImplementation((command: string) => {
    if (command === 'archi_graph') return Promise.resolve(healthyGraph());
    if (command === 'archi_drift') return Promise.resolve(driftReport());
    if (command === 'archi_module') {
      return Promise.resolve({ ...detailOf('App'), api });
    }
    if (command === 'archi_file_tree') return Promise.resolve(fileTree());
    if (command === 'archi_api_check') return Promise.resolve(apiCheck());
    if (command === 'read_file') {
      const content = '# 内容\n';
      return Promise.resolve({
        content,
        stat: { size: content.length, modifiedMs: null, isFile: true, isDir: false },
        offset: 0,
        nextOffset: content.length,
        truncated: false,
        encoding: 'utf8',
      });
    }
    return Promise.reject(new Error(`未预期命令: ${command}`));
  });
  render(<ArchitecturePanel root={'/ws'} mode="full" />);
  await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());
  // 模块详情落定（元素信息面板契约段挂载）才查文档页签，避免取数未回即断言的假绿
  await waitFor(() => expect(screen.getByTestId('archi-contract-drawer-empty')).toBeTruthy());
}

/** 文档分段的文件页签名清单（文件页签挂在 `FileViewerBlock` 的纵向 Tabs 根下）。 */
function docTabs(): string[] {
  const viewer = document.querySelector<HTMLElement>(
    '[data-slot="tabs"][data-orientation="vertical"]',
  );
  if (viewer === null) return [];
  return within(viewer)
    .queryAllByRole('tab')
    .map((tab) => tab.textContent ?? '');
}

describe('右栏文档分段：三路径各自独立出线（矩阵 3 形态 + 2 越界态）', () => {
  it('应在只有接口定义时只出该页签（文档行不渲、零 crash）', async () => {
    await renderDocSection({
      status: 'declared',
      contractPath: null,
      schemaPath: '.dev-team/architecture/models/App.Auth.schema.json',
      generatedPath: null,
    });
    expect(docTabs()).toEqual(['接口契约']);
  });

  it('应在只有文档时只出该页签', async () => {
    await renderDocSection({
      status: 'declared',
      contractPath: '.dev-team/architecture/models/App.Auth.md',
      schemaPath: null,
      generatedPath: null,
    });
    expect(docTabs()).toEqual(['文档']);
  });

  it('应在三条全在时按 文档 → 接口 → 生成物 的序出三个页签', async () => {
    await renderDocSection({
      status: 'declared',
      contractPath: '.dev-team/architecture/models/App.Auth.md',
      schemaPath: '.dev-team/architecture/models/App.Auth.schema.json',
      generatedPath: 'src/auth.i.ts',
    });
    expect(docTabs()).toEqual(['文档', '接口契约', '接口代码']);
  });

  it('应在三条全空时整段零页签（不渲空标题）', async () => {
    await renderDocSection({
      status: 'declared',
      contractPath: null,
      schemaPath: null,
      generatedPath: null,
    });
    expect(docTabs()).toEqual([]);
  });

  it('应在 status = none 而接口路径非空时仍渲接口行（越界态照报事实）', async () => {
    await renderDocSection({
      status: 'none',
      contractPath: null,
      schemaPath: '.dev-team/architecture/models/App.Auth.schema.json',
      generatedPath: null,
    });
    expect(docTabs()).toEqual(['接口契约']);
  });

  it('应在 status = none 且三路径全空时零页签（渲染面只看路径事实）', async () => {
    await renderDocSection({
      status: 'none',
      contractPath: null,
      schemaPath: null,
      generatedPath: null,
    });
    expect(docTabs()).toEqual([]);
  });
});

describe('停摆 / 空模型 / 报告缺席三态的左栏', () => {
  it('应在结构错停摆态与空模型分支挂载零契约视图（零 archi_api_check）', async () => {
    serveWithApiCheck(
      {
        elements: [],
        relations: [],
        diagnostics: [
          {
            kind: 'cycle',
            message: '依赖成环',
            file: '.dev-team/architecture/graph/model/01-core.toml',
            line: 4,
            column: 1,
          },
        ],
      },
      driftReport(),
    );
    const first = render(<ArchitecturePanel root={'/ws'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-error-panel')).toBeTruthy());
    expect(screen.queryByTestId('archi-contract-panel')).toBeNull();
    expect(screen.queryByTestId('archi-tree-mode')).toBeNull();
    expect(callsOf('archi_api_check')).toHaveLength(0);
    first.unmount();

    serveWithApiCheck({ elements: [], relations: [], diagnostics: [] }, driftReport());
    render(<ArchitecturePanel root={'/ws'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-canvas-empty')).toBeTruthy());
    expect(screen.queryByTestId('archi-contract-panel')).toBeNull();
    expect(callsOf('archi_api_check')).toHaveLength(0);
  });

  it('应在报告缺席时面板判据区为零且与漂移错误行内提示并存', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'archi_graph') return Promise.resolve(healthyGraph());
      if (command === 'archi_drift') return Promise.reject(new Error('git 不可用'));
      if (command === 'archi_module') return Promise.resolve(detailOf('App.Auth'));
      if (command === 'archi_file_tree') return Promise.resolve(fileTree());
      if (command === 'archi_api_check') return Promise.resolve(apiCheck());
      return Promise.reject(new Error(`未预期命令: ${command}`));
    });
    render(<ArchitecturePanel root={'/ws'} mode="incremental" />);
    await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());
    await openGraph();
    switchToContract();
    await waitFor(() => expect(screen.getByTestId('archi-contract-panel')).toBeTruthy());

    const findingsAxis = screen.getByTestId('archi-contract-axis-findings');
    expect(findingsAxis.textContent).toContain('判据（0）');
    expect(within(findingsAxis).queryAllByTestId('archi-contract-chip')).toHaveLength(0);
    expect(screen.getByTestId('archi-drift-error')).toBeTruthy();
  });
});

// ===========================================================================
// 边点击 → 关系态面板（`relation-api-dependency-check` / AC-7 / D14 / D15 / D16 / D17）
//
// 两态同槽互斥：点边 → `RelationInfo`，点节点 → `ModelInfo`。取数纪律是「显式动作
// 开窗」：挂载 / `root` 变化 / 重挂载零 `archi_relation`，点边恰一次，同一元素对
// 重复点开命中 hook 缓存。两张声明清单皆空的边零取数（面板仍开、空态① 渲染）；
// 纯 `types` 边与 `apis` 边同权取数。
// ===========================================================================

/** 可选边的图：聚焦 `App`（缺省顶层），两条出边（扁平元素，非直接子元素）一有
 * `apis` 一为空——子元素与聚焦之间的边不进入邻域三桶，故边点击语料用同层元素。 */
function selectableGraph(): ArchiGraph {
  return {
    elements: [element('App'), element('Auth'), element('Billing')],
    relations: [
      {
        from: 'App',
        to: 'Auth',
        description: '核心聚合认证',
        mark: 'none',
        reason: null,
        apis: ['Token', 'Session'],
        types: [],
      },
      {
        from: 'App',
        to: 'Billing',
        description: null,
        mark: 'none',
        reason: null,
        apis: [],
        types: [],
      },
    ],
    diagnostics: [],
  };
}

/** 关系详情 fixture（`archi_relation` 的返回体）。 */
function relationDetailOf(from: string, to: string): ArchiRelationDetail {
  return {
    from,
    to,
    description: '核心聚合认证',
    mark: 'none',
    reason: null,
    modelFile: '.dev-team/architecture/graph/model/06-frontend.toml',
    modelLine: 188,
    declared: ['Token', 'Session'],
    used: ['Token'],
    usedNotDeclared: [],
    declaredNotUsed: ['Session'],
    occurrences: [
      { file: 'src/views/a.ts', line: 4, specifier: '../../../types', typeOnly: false },
    ],
  };
}

/** 可选边语料的取数装置（`archi_relation` 可指定失败 / 报告可带豁免留痕或整份缺席）。 */
function serveSelectable(
  graph: ArchiGraph,
  options: {
    relationError?: Error;
    suppressed?: ArchiDriftReport['suppressed'];
    driftError?: Error;
  } = {},
): void {
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    if (command === 'archi_graph') return Promise.resolve(graph);
    if (command === 'archi_drift') {
      if (options.driftError !== undefined) return Promise.reject(options.driftError);
      return Promise.resolve(
        driftReport(options.suppressed === undefined ? {} : { suppressed: options.suppressed }),
      );
    }
    if (command === 'archi_module') {
      const element = typeof params?.element === 'string' ? params.element : '';
      return Promise.resolve(detailOf(element));
    }
    if (command === 'archi_file_tree') return Promise.resolve(fileTree());
    if (command === 'archi_relation') {
      if (options.relationError !== undefined) return Promise.reject(options.relationError);
      const from = typeof params?.from === 'string' ? params.from : '';
      const to = typeof params?.to === 'string' ? params.to : '';
      return Promise.resolve(relationDetailOf(from, to));
    }
    return Promise.reject(new Error(`未预期命令: ${command}`));
  });
}

/** 点击一条已渲染的边（xyflow 的 `rf__edge-<id>` 包裹层绑 `onEdgeClick`）。 */
async function clickEdge(id: string): Promise<void> {
  await measureNodes();
  await waitFor(() => expect(screen.queryByTestId(`rf__edge-${id}`)).not.toBeNull());
  fireEvent.click(screen.getByTestId(`rf__edge-${id}`));
}

/** 合成一次边点击（从观测垫片取 `ReactFlow` 的 `onEdgeClick`）：用于图上不存在的陈旧
 * id 与重复声明的动作面——两者都不保证有唯一 DOM 包裹层。 */
function clickEdgeProp(source: string, target: string): void {
  const props = flow() as unknown as {
    onEdgeClick: (event: unknown, edge: { source: string; target: string }) => void;
  };
  act(() => {
    props.onEdgeClick({}, { source, target });
  });
}

describe('边点击 → 关系态面板（两态同槽互斥）', () => {
  it('应在点击 apis 非空的边时切到关系面板并恰取一次详情', async () => {
    serveSelectable(selectableGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    await clickEdge('App->Auth');

    await waitFor(() => expect(screen.getByTestId('archi-relation-info')).toBeTruthy());
    expect(screen.queryByTestId('archi-drawer')).toBeNull();
    await waitFor(() => expect(callsOf('archi_relation')).toHaveLength(1));
    expect(callsOf('archi_relation')[0]).toEqual({
      root: 'C:\\demo\\alpha',
      from: 'App',
      to: 'Auth',
    });
    await waitFor(() =>
      expect(screen.getByTestId('archi-relation-used').textContent).toBe('Token'),
    );
  });

  it('应在选中边上只加粗既有描边（零新标记词汇）', async () => {
    serveSelectable(selectableGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    const before = flow()
      .edges.filter((edge) => edge.id === 'App->Auth')
      .map((edge) => (edge.style as { strokeWidth?: number }).strokeWidth);
    expect(before).toEqual([undefined]);

    await clickEdge('App->Auth');
    await waitFor(() => expect(screen.getByTestId('archi-relation-info')).toBeTruthy());

    const after = flow().edges.find((edge) => edge.id === 'App->Auth');
    expect((after?.style as { strokeWidth?: number } | undefined)?.strokeWidth).toBe(2);
    expect(after?.style).toMatchObject({ stroke: NEUTRAL.stroke });
    // 未选中的边零加粗
    const other = flow().edges.find((edge) => edge.id === 'App->Billing');
    expect((other?.style as { strokeWidth?: number } | undefined)?.strokeWidth).toBeUndefined();
  });

  it('应在点击节点时回到元素态并清空选中（零新增 invoke）', async () => {
    serveSelectable(selectableGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    await clickEdge('App->Auth');
    await waitFor(() => expect(screen.getByTestId('archi-relation-info')).toBeTruthy());
    const relationCalls = callsOf('archi_relation').length;

    await waitFor(() => expect(screen.queryByTestId('rf__node-Auth')).not.toBeNull());
    fireEvent.click(screen.getByTestId('rf__node-Auth'));

    await waitFor(() => expect(screen.getByTestId('archi-drawer')).toBeTruthy());
    expect(screen.queryByTestId('archi-relation-info')).toBeNull();
    expect(callsOf('archi_relation')).toHaveLength(relationCalls);
  });

  it('应在两清单皆空的边上照常开面板但零取数（空态①）', async () => {
    serveSelectable(selectableGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    await clickEdge('App->Billing');

    await waitFor(() => expect(screen.getByTestId('archi-relation-info')).toBeTruthy());
    expect(screen.getByTestId('archi-relation-undeclared').textContent).toContain('未声明依赖粒度');
    expect(callsOf('archi_relation')).toHaveLength(0);
  });

  it('应在纯 types 边上同样取数并渲染事实面', async () => {
    const graph = selectableGraph();
    graph.relations[1] = { ...graph.relations[1], types: ['BillingType'] };
    serveSelectable(graph);
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    await clickEdge('App->Billing');

    await waitFor(() => expect(screen.getByTestId('archi-relation-info')).toBeTruthy());
    await waitFor(() => expect(callsOf('archi_relation')).toHaveLength(1));
    expect(callsOf('archi_relation')[0]).toEqual({
      root: 'C:\\demo\\alpha',
      from: 'App',
      to: 'Billing',
    });
    await waitFor(() =>
      expect(screen.getByTestId('archi-relation-used').textContent).toBe('Token'),
    );
    expect(screen.getByTestId('archi-relation-declared-types').textContent).toBe('BillingType');
    expect(screen.queryByTestId('archi-relation-types-only')).toBeNull();
  });

  it('应在同一元素对重复点开时 invoke 计数恒 1（缓存跨面板两态切换）', async () => {
    serveSelectable(selectableGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    await clickEdge('App->Auth');
    await waitFor(() => expect(callsOf('archi_relation')).toHaveLength(1));

    await waitFor(() => expect(screen.queryByTestId('rf__node-Auth')).not.toBeNull());
    fireEvent.click(screen.getByTestId('rf__node-Auth'));
    await waitFor(() => expect(screen.getByTestId('archi-drawer')).toBeTruthy());

    await clickEdge('App->Auth');
    await waitFor(() => expect(screen.getByTestId('archi-relation-info')).toBeTruthy());
    expect(callsOf('archi_relation')).toHaveLength(1);
  });

  it('应在豁免留痕时把 kind 清单与理由一并呈现（空态③）', async () => {
    serveSelectable(selectableGraph(), {
      suppressed: [
        {
          kind: 'undeclaredDependency',
          element: null,
          from: 'App',
          to: 'Auth',
          reason: '迁移期允许',
        },
      ],
    });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    await clickEdge('App->Auth');

    await waitFor(() => expect(screen.getByTestId('archi-relation-exempt')).toBeTruthy());
    const exempt = screen.getByTestId('archi-relation-exempt');
    expect(exempt.textContent).toContain('undeclaredDependency');
    expect(exempt.textContent).toContain('迁移期允许');
  });

  it('应在取数失败时只落行内错误与重试（图与元素面板零影响）', async () => {
    serveSelectable(selectableGraph(), { relationError: new Error('取数失败') });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    const graphCalls = callsOf('archi_graph').length;
    const driftCalls = callsOf('archi_drift').length;

    await clickEdge('App->Auth');

    await waitFor(() => expect(screen.getByTestId('archi-relation-error')).toBeTruthy());
    expect(screen.getByTestId('archi-relation-error').textContent).toContain('取数失败');
    expect(screen.getByTestId('archi-relation-retry')).toBeTruthy();
    expect(callsOf('archi_graph')).toHaveLength(graphCalls);
    expect(callsOf('archi_drift')).toHaveLength(driftCalls);
    // 图照常渲染（节点仍在）
    expect(screen.queryByTestId('rf__node-App')).not.toBeNull();
  });

  it('应在挂载与 root 变化时零 archi_relation（取数只由显式动作发起）', async () => {
    serveSelectable(selectableGraph());
    const { rerender } = render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    rerender(<ArchitecturePanel root={'C:\\demo\\beta'} mode="full" />);
    await waitFor(() => expect(callsOf('archi_graph')).toHaveLength(2));
    expect(callsOf('archi_relation')).toHaveLength(0);

    // 换根重挂 → 右栏分段复位到缺省「文档」：重新切到关系图再点边
    await openGraph();
    await clickEdge('App->Auth');
    await waitFor(() => expect(callsOf('archi_relation')).toHaveLength(1));
    expect(callsOf('archi_relation')[0]?.root).toBe('C:\\demo\\beta');
  });

  it('应在结构错停摆时零边点击面与零 archi_relation', async () => {
    serveSelectable({
      elements: [],
      relations: [],
      diagnostics: [
        {
          kind: 'cycle',
          message: '依赖成环：App.A -> App.B -> App.A',
          file: '.dev-team/architecture/graph/model/01-core.toml',
          line: 4,
          column: 1,
        },
      ],
    });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-error-panel')).toBeTruthy());
    expect(document.querySelectorAll('.react-flow__edge')).toHaveLength(0);
    expect(callsOf('archi_relation')).toHaveLength(0);
  });

  it('应在 suppressed 为空或报告缺席时零豁免来源（点边零抛错）', async () => {
    const variants: {
      tag: string;
      options: { suppressed?: ArchiDriftReport['suppressed']; driftError?: Error };
    }[] = [
      { tag: 'suppressed 空', options: { suppressed: [] } },
      { tag: '报告缺席', options: { driftError: new Error('git 不可用') } },
    ];
    for (const variant of variants) {
      invokeMock.mockReset();
      flowProps.length = 0;
      serveSelectable(selectableGraph(), variant.options);
      const view = render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
      await openGraph();

      await clickEdge('App->Auth');

      await waitFor(() => expect(screen.getByTestId('archi-relation-info')).toBeTruthy());
      expect(screen.queryByTestId('archi-relation-exempt'), variant.tag).toBeNull();
      expect(callsOf('archi_relation'), variant.tag).toHaveLength(1);
      if (variant.options.driftError !== undefined) {
        expect(screen.getByTestId('archi-drift-error'), variant.tag).toBeTruthy();
      }
      view.unmount();
    }
  });

  it('应在点击不在图内的陈旧边 id 时保持元素态并零 archi_relation', async () => {
    serveSelectable(selectableGraph());
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    const graphCalls = callsOf('archi_graph').length;

    clickEdgeProp('App.Ghost', 'Auth');
    await act(async () => {
      await Promise.resolve();
    });

    expect(screen.getByTestId('archi-drawer')).toBeTruthy();
    expect(screen.queryByTestId('archi-relation-info')).toBeNull();
    expect(callsOf('archi_relation')).toHaveLength(0);
    expect(callsOf('archi_graph')).toHaveLength(graphCalls);
  });

  it('应在模型重复声明同一元素对时按 (from, to) 去重（零双面板）', async () => {
    const graph = selectableGraph();
    graph.relations.push({ ...relation('App', 'Auth', '核心聚合认证'), apis: ['Token'] });
    serveSelectable(graph);
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    clickEdgeProp('App', 'Auth');

    await waitFor(() => expect(screen.getAllByTestId('archi-relation-info')).toHaveLength(1));
    expect(callsOf('archi_relation')).toHaveLength(1);
    expect(callsOf('archi_relation')[0]).toEqual({
      root: 'C:\\demo\\alpha',
      from: 'App',
      to: 'Auth',
    });
  });

  it('应让入 / 出边分区作为容器：边身份与过滤语义不因选中而变', async () => {
    const graph = selectableGraph();
    graph.relations.push({ ...relation('Auth', 'App', '反向引用'), apis: ['Token'] });
    serveSelectable(graph);
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    await clickEdge('Auth->App');

    await waitFor(() => expect(screen.getByTestId('archi-relation-info')).toBeTruthy());
    expect(callsOf('archi_relation')).toHaveLength(1);
    expect(callsOf('archi_relation')[0]).toEqual({
      root: 'C:\\demo\\alpha',
      from: 'Auth',
      to: 'App',
    });
    // 反向关系成为入边分区的成员；正向两条仍是出边分区成员——两分区容器都在节点集
    expect(screen.getByTestId('rf__node-incoming')).toBeTruthy();
    expect(screen.getByTestId('rf__node-outgoing')).toBeTruthy();
    expect(
      flow()
        .edges.map((edge) => edge.id)
        .sort(),
    ).toEqual(['App->Auth', 'App->Billing', 'Auth->App']);
    const incoming = flow().edges.find((edge) => edge.id === 'Auth->App');
    expect(incoming?.source).toBe('Auth');
    expect(incoming?.target).toBe('App');
  });

  it('应在 root 变化时清空选中回到元素态', async () => {
    serveSelectable(selectableGraph());
    const { rerender } = render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await clickEdge('App->Auth');
    await waitFor(() => expect(screen.getByTestId('archi-relation-info')).toBeTruthy());

    rerender(<ArchitecturePanel root={'C:\\demo\\beta'} mode="full" />);

    await waitFor(() => expect(screen.getByTestId('archi-drawer')).toBeTruthy());
    expect(screen.queryByTestId('archi-relation-info')).toBeNull();
  });

  it('应在重挂载后不复活旧选中', async () => {
    serveSelectable(selectableGraph());
    const first = render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();
    await clickEdge('App->Auth');
    await waitFor(() => expect(screen.getByTestId('archi-relation-info')).toBeTruthy());

    first.unmount();
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);

    await openGraph();
    expect(screen.queryByTestId('archi-relation-info')).toBeNull();
  });

  it('应在源码内零定时器（点边取数不被自动重取放大）', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/architecture-panel.tsx'),
      'utf8',
    );
    expect(source).not.toContain('setInterval');
    expect(source).not.toContain('setTimeout');
  });
});

// ---------------------------------------------------------------------------
// 缺省视图的时机与分段控件（AC-5 / AC-6）
// ---------------------------------------------------------------------------

describe('左栏分段控件与缺省视图（AC-5 / AC-6）', () => {
  it('应按「元素 / 文件 / 契约」声明分段钮且缺省选中「元素」', async () => {
    render(<ArchitecturePanel root={'/ws'} mode="full" />);
    await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());

    const tabs = within(screen.getByTestId('archi-tree-mode')).getAllByRole('tab');
    expect(tabs.map((tab) => tab.textContent)).toEqual(['元素', '文件', '契约']);
    // 选中态由 base-ui `TabsTab` 提供（退役口径：自绘 `aria-pressed` / `data-mode`）
    expect(tabs.map((tab) => tab.getAttribute('aria-selected'))).toEqual([
      'true',
      'false',
      'false',
    ]);
  });

  it('应在三视图切换后把选中态移到目标钮（零重取图 / 抽屉 / 漂移）', async () => {
    serveWithApiCheck(healthyGraph(), driftReport());
    render(<ArchitecturePanel root={'/ws'} mode="incremental" />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());

    const selected = (): (string | null)[] =>
      within(screen.getByTestId('archi-tree-mode'))
        .getAllByRole('tab')
        .filter((tab) => tab.getAttribute('aria-selected') === 'true')
        .map((tab) => tab.textContent);
    const baseline = {
      graph: callsOf('archi_graph').length,
      module: callsOf('archi_module').length,
      drift: callsOf('archi_drift').length,
    };
    // 缺省恰一枚选中且是「元素」
    expect(selected()).toEqual(['元素']);

    for (const [label, anchor] of [
      ['文件', 'archi-file-tree'],
      ['契约', 'archi-contract-panel'],
      ['元素', 'archi-element-tree'],
    ] as const) {
      switchTo(label);
      await waitFor(() => expect(screen.getByTestId(anchor)).toBeTruthy());
      expect(selected()).toEqual([label]);
    }

    expect(callsOf('archi_graph')).toHaveLength(baseline.graph);
    expect(callsOf('archi_module')).toHaveLength(baseline.module);
    expect(callsOf('archi_drift')).toHaveLength(baseline.drift);
  });

  it('应在两处挂载形态（full / incremental）下都缺省渲元素树且零文件树取数', async () => {
    for (const mode of ['full', 'incremental'] as const) {
      invokeMock.mockReset();
      serveGraphAndDrift(healthyGraph(), driftReport());
      render(<ArchitecturePanel root={'C:demoalpha'} mode={mode} />);

      await waitFor(() => expect(screen.getByTestId('archi-element-tree')).toBeTruthy());
      expect(callsOf('archi_file_tree')).toHaveLength(0);
      // 漂移载荷逐值透传（判定恒全仓 ⇒ 只有 root；两挂载形态同判）
      await waitFor(() => expect(callsOf('archi_drift').length).toBeGreaterThan(0));
      expect(callsOf('archi_drift').at(-1)).toEqual({ root: 'C:demoalpha' });
      cleanup();
    }
  });
});

// ---------------------------------------------------------------------------
// 源码自证：缺省值与声明序各自单点（AC-8 / D7 / D8）
// ---------------------------------------------------------------------------

describe('源码自证（缺省值单点 / 声明序单点）', () => {
  it('应把缺省视图与分段声明序各自单点持有（dashboard 子层）', () => {
    const dashboard = readFileSync(
      resolve(
        process.cwd(),
        'src/views/architecture/components/dashboard/architecture-dashboard.tsx',
      ),
      'utf8',
    );

    // 插桩不敏感形态：Stryker 沙箱把初始化式包成
    // `stryMutAct_*(…) ? "" : (stryCov_*(…), 'element')`，整表达式逐字邻接在沙箱内消失，
    // 故判据只取「声明锚 + 同行字面量」两段（先例 use-config-chat.test.ts:601）。
    // 缺省值单点：全源恰一处 `TreeMode` 初值声明，且该行初值为 'element'
    expect(dashboard.match(/useState<TreeMode>\(/g) ?? []).toHaveLength(1);
    expect(dashboard).toMatch(/useState<TreeMode>\([^\n]*'element'/);
    // 否定臂：'file' / 'contract' 不作初值（缺省不是文件树 / 契约视图）
    expect(dashboard).not.toMatch(/useState<TreeMode>\([^\n]*'(file|contract)'/);

    const column = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/tree-column.tsx'),
      'utf8',
    );
    // 声明序单点：三钮显示名首现次序 元素 → 文件 → 契约
    // （锚显示名字面量而非 `mode: '…'` 邻接——字面量不被插桩，邻接会）
    const displayOrder = ["'元素'", "'文件'", "'契约'"].map((label) => column.indexOf(label));
    for (const index of displayOrder) expect(index).toBeGreaterThan(-1);
    expect(displayOrder).toEqual([...displayOrder].sort((left, right) => left - right));
    expect(column).toMatch(/label: [^\n]*'元素'/);
    expect(column).toMatch(/label: [^\n]*'文件'/);
    expect(column).toMatch(/label: [^\n]*'契约'/);

    // 分段钮与面板内容都由同一份 options 派生（JSX 内零第二份顺序）
    expect(column.includes('<TabsTrigger value={option.mode}>')).toBe(true);
    expect(column.includes('<TabsContent value={option.mode}>')).toBe(true);
    expect(column.includes('options.map(')).toBe(true);
    expect(column.includes('data-testid="archi-tree-mode"')).toBe(true);
    expect(column.includes('role="group"')).toBe(true);

    // 旧注释口径零命中（缺省陈述只由 treeMode 初值持有）
    for (const source of [dashboard, column]) {
      expect(source.includes('缺省文件树')).toBe(false);
      expect(source.includes('左栏缺省为文件树')).toBe(false);
    }
  });

  it('应让 file-tree.tsx 不再自行持有缺省值（缺省与声明序归 dashboard 子层）', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/file-tree.tsx'),
      'utf8',
    );

    // 旧注释形态（「缺省」后接反引号包裹的 file）零命中；任何「缺省」行不得
    // 自行陈述缺省值（缺省值单点在 architecture-dashboard.tsx 的 treeMode 初值）
    expect(source.includes('缺省 `file`')).toBe(false);
    for (const line of source.split('\n').filter((candidate) => candidate.includes('缺省'))) {
      expect(line).not.toMatch(/'(element|file|contract)'/);
    }
    // 跨文件反证：本文件零 `TreeMode` 初值声明
    expect(source).not.toMatch(/useState<TreeMode>\(/);

    // 导出面与 testid 零变动（组件行为与「缺省视图」解耦）
    expect(source.includes('export function FileTree')).toBe(true);
    expect(source.includes('export interface FileTreeProps')).toBe(true);
    for (const testId of [
      'archi-file-tree',
      'archi-file-node',
      'archi-file-mark',
      'archi-file-tree-error',
      'archi-file-tree-loading',
      'archi-file-tree-empty',
    ]) {
      expect(source.includes(`data-testid="${testId}"`)).toBe(true);
    }

    // 三值联合与声明序在 tree-column.tsx（单点；声明锚 + 三取值 indexOf 均在锚后）
    const column = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/tree-column.tsx'),
      'utf8',
    );
    const unionAnchor = column.indexOf('export type TreeMode =');
    expect(unionAnchor).toBeGreaterThan(-1);
    expect(column.match(/export type TreeMode =/g) ?? []).toHaveLength(1);
    for (const literal of ["'file'", "'element'", "'contract'"]) {
      expect(column.indexOf(literal)).toBeGreaterThan(unionAnchor);
    }

    // 对照臂：旧缺省口径在缺省值持有者内同样零命中
    const dashboardSource = readFileSync(
      resolve(
        process.cwd(),
        'src/views/architecture/components/dashboard/architecture-dashboard.tsx',
      ),
      'utf8',
    );
    expect(dashboardSource.includes('缺省文件树')).toBe(false);
  });
});

// ---------------------------------------------------------------------------
// `resolvedEntry` 投影三态（`absence` 两值 + `null`）：字段换面后照常渲染
// ---------------------------------------------------------------------------

describe('ArchitecturePanel：入口投影三态', () => {
  const states: Array<{ label: string; resolved: ArchiResolvedEntry }> = [
    {
      label: '未声明（undeclared）',
      resolved: { path: null, absence: 'undeclared', problem: '未声明 `entry`' },
    },
    {
      label: '明说无入口（disabled）',
      resolved: { path: null, absence: 'disabled', problem: null },
    },
    {
      label: '有值（resolved）',
      resolved: { path: 'src/lib.rs', absence: null, problem: null },
    },
  ];

  it.each(states)('应在入口投影为 $label 时照常渲染画布与抽屉', async ({ resolved }) => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'archi_graph') return Promise.resolve(healthyGraph());
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_module')
        return Promise.resolve({ ...detailOf('App.Auth'), resolvedEntry: resolved });
      return Promise.resolve(null);
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App.Auth')).toBeTruthy());
    fireEvent.click(screen.getByTestId('rf__node-App.Auth'));
    await waitFor(() =>
      expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('App.Auth'),
    );
    expect(screen.queryByTestId('archi-canvas-error')).toBeNull();
  });

  it('应在夹具面零 `via` 旧键（字段恰 path / absence / problem）', () => {
    const detail = detailOf('App');
    expect(Object.keys(detail.resolvedEntry)).toEqual(['path', 'absence', 'problem']);
    expect(JSON.stringify(detail)).not.toContain('"via"');
  });
});

// ===========================================================================
// 右栏「公共面」分段（`architecture-node.tsx` 三处接线：AC-1 / AC-2 / AC-5 /
// AC-6 / AC-7 / AC-8）。挂载面沿用整棵 `ArchitecturePanel`——只有它能同时观察
// 「分段名 / 文档段页签 / 画布 / 左栏三视图」。
// ===========================================================================

/** 文件切片的最小书面形状（文档段读面用）。 */
function fileSlice(content: string) {
  return {
    content,
    stat: { size: content.length, modifiedMs: null, isFile: true, isDir: false },
    offset: 0,
    nextOffset: content.length,
    truncated: false,
    encoding: 'utf8',
  };
}

/**
 * 公共面分段的取数装置：`archi_module` 的载荷由 `payload(fqn)` 直出（可挂起、可
 * reject、可按元素分叉），其余命令按既有形制回稳定值。
 */
function serveApiSection(graph: ArchiGraph, payload: (fqn: string) => unknown): void {
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    if (command === 'archi_graph') return Promise.resolve(graph);
    if (command === 'archi_drift') return Promise.resolve(driftReport());
    if (command === 'archi_module') {
      const fqn = typeof params?.element === 'string' ? params.element : '';
      return Promise.resolve(payload(fqn));
    }
    if (command === 'archi_file_tree') return Promise.resolve(fileTree());
    if (command === 'read_file') return Promise.resolve(fileSlice('# 接口\n'));
    return Promise.reject(new Error(`未预期命令: ${command}`));
  });
}

/** 「在盘且三组各一项」的接口资产。 */
const API_ASSET: Partial<ArchiInterfaceAsset> = {
  present: true,
  path: '.dev-team/architecture/models/App.schema.json',
  bytes: 2048,
  ops: ['load'],
  classes: [],
  types: ['Session'],
  reexports: ['AgentInput'],
  categories: { class: 2, enum: 1 },
  abstract: '接口面：一个操作、一个类型、一个透传',
};

/** 健康图 + 一条对 `App` 的入向声明（`apis` / `types` 各一项）。 */
function declaredGraph(): ArchiGraph {
  const base = healthyGraph();
  return {
    ...base,
    elements: [...base.elements, element('App.Core')],
    relations: [
      ...base.relations,
      relation('App.Core', 'App', '公共面依赖', 'none', { apis: ['load'], types: ['Session'] }),
    ],
  };
}

/** 渲染面板并等右栏就绪（模块详情未必已落定）。 */
async function renderPanelReady(root = '/ws'): Promise<void> {
  render(<ArchitecturePanel root={root} mode="full" />);
  await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());
  await waitFor(() => expect(screen.getByTestId('archi-drawer')).toBeTruthy());
}

/** 等模块详情落定（抽屉契约段挂载即 `detail !== null`）。 */
async function awaitModuleDetail(): Promise<void> {
  await waitFor(() => expect(screen.getByTestId('archi-contract-drawer-empty')).toBeTruthy());
}

/** 右栏三段名（按「公共面」所在 `TabsList` 的声明序）。 */
function rightPanelTabs(): string[] {
  const trigger = screen.getByRole('tab', { name: '公共面' });
  const list = trigger.closest('[data-slot="tabs-list"]');
  if (list === null) return [];
  return within(list as HTMLElement)
    .queryAllByRole('tab')
    .map((tab) => tab.textContent ?? '');
}

/** 切到右栏「公共面」分段并等分段外壳挂载。 */
async function openApiSection(): Promise<HTMLElement> {
  fireEvent.click(screen.getByRole('tab', { name: '公共面' }));
  return screen.findByTestId('archi-api-panel');
}

function apiNameRow(name: string): HTMLElement | undefined {
  return screen
    .queryAllByTestId('archi-api-group')
    .find((row) => row.getAttribute('data-name') === name);
}

/** 四条既有取数命令 + 文档读面的调用计数快照。 */
function callTotals(): Record<string, number> {
  return {
    module: callsOf('archi_module').length,
    graph: callsOf('archi_graph').length,
    drift: callsOf('archi_drift').length,
    relation: callsOf('archi_relation').length,
    read: callsOf('read_file').length,
  };
}

describe('右栏公共面分段：分段名与内部键（AC-1）', () => {
  it('应把三段名换成「文档 / 公共面 / 关系图」且旧「接口」名零命中', async () => {
    serveGraphAndDrift(healthyGraph(), driftReport());
    await renderPanelReady();

    expect(rightPanelTabs()).toEqual(['文档', '公共面', '关系图']);
    expect(screen.getByRole('tab', { name: '公共面' })).toBeTruthy();
    expect(screen.queryByRole('tab', { name: '接口' })).toBeNull();
  });

  it('应在源码内保留 Tabs 内部键 value="api"（文案换面不动内部键）', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/architecture-node.tsx'),
      'utf8',
    );

    expect(source.match(/<TabsTrigger value="api">/g) ?? []).toHaveLength(1);
    expect(source.match(/<TabsContent value="api">/g) ?? []).toHaveLength(1);
    expect(source).toContain('<TabsTrigger value="api">公共面</TabsTrigger>');
    expect(source.includes('>接口<')).toBe(false);
  });

  it('应在三条 / 单条 / 零条路径下保持文档段三页签原样（换名不触文档段）', async () => {
    await renderDocSection({
      status: 'declared',
      contractPath: '.dev-team/architecture/models/App.Auth.md',
      schemaPath: '.dev-team/architecture/models/App.Auth.schema.json',
      generatedPath: 'src/auth.i.ts',
    });
    expect(docTabs()).toEqual(['文档', '接口契约', '接口代码']);

    cleanup();
    await renderDocSection({
      status: 'declared',
      contractPath: null,
      schemaPath: '.dev-team/architecture/models/App.Auth.schema.json',
      generatedPath: null,
    });
    expect(docTabs()).toEqual(['接口契约']);

    cleanup();
    await renderDocSection({
      status: 'declared',
      contractPath: null,
      schemaPath: null,
      generatedPath: null,
    });
    expect(docTabs()).toEqual([]);
  });
});

describe('右栏公共面分段：挂载与取数纪律（AC-2 / AC-5）', () => {
  it('应在切到公共面后按 archi_module 载荷渲摘要与三组计数', async () => {
    serveApiSection(healthyGraph(), (fqn) => detailOf(fqn, { asset: API_ASSET }));
    await renderPanelReady();
    await awaitModuleDetail();

    const panel = await openApiSection();
    expect(
      within(panel)
        .queryAllByTestId('archi-api-group-trigger')
        .map((trigger) => trigger.textContent),
    ).toEqual(['function (1)', 'type (1)', 'reexport (1)']);
  });

  it('应在三段往返切换后保持四条取数命令与文档读面的计数不变', async () => {
    const payload = (fqn: string) => ({
      ...detailOf(fqn, { asset: API_ASSET }),
      api: {
        status: 'declared' as const,
        contractPath: '.dev-team/architecture/models/App.md',
        schemaPath: '.dev-team/architecture/models/App.schema.json',
        generatedPath: 'src/app.i.ts',
      },
    });
    serveApiSection(healthyGraph(), payload);
    await renderPanelReady();
    await awaitModuleDetail();
    // 文档段挂载即读一次正文（唯一读面），待其落定后取基线
    await waitFor(() => expect(callsOf('read_file').length).toBeGreaterThan(0));
    const baseline = callTotals();

    await openApiSection();
    expect(callTotals()).toEqual(baseline);

    fireEvent.click(screen.getByRole('tab', { name: '关系图' }));
    await waitFor(() => expect(screen.queryByTestId('archi-api-panel')).toBeNull());
    expect(callTotals()).toEqual(baseline);

    await openApiSection();
    expect(callTotals()).toEqual(baseline);
  });

  it('应在公共面内点开名字行后不改四条取数命令计数（仅经 read_file 读抽屉）', async () => {
    serveApiSection(declaredGraph(), (fqn) => ({
      ...detailOf(fqn, { asset: API_ASSET }),
      api: {
        status: 'declared' as const,
        contractPath: null,
        schemaPath: '.dev-team/architecture/models/App.schema.json',
        generatedPath: null,
      },
    }));
    await renderPanelReady();
    await awaitModuleDetail();
    await openApiSection();
    const baseline = callTotals();

    fireEvent.click(apiNameRow('load')!);
    await screen.findByTestId('archi-api-drawer');
    await waitFor(() => expect(callsOf('read_file').length).toBe(baseline.read + 1));

    const after = callTotals();
    expect(after.module).toBe(baseline.module);
    expect(after.graph).toBe(baseline.graph);
    expect(after.drift).toBe(baseline.drift);
    expect(after.relation).toBe(baseline.relation);
  });
});

describe('右栏公共面分段：四态接线（AC-6）', () => {
  it('应在 archi_module 挂起时于公共面渲「读取中」且画布与左栏照常', async () => {
    serveApiSection(healthyGraph(), () => new Promise(() => {}));
    await renderPanelReady();

    const panel = await openApiSection();
    expect(within(panel).getByTestId('archi-api-loading').textContent).toContain('读取中');
    expect(screen.getByTestId('archi-canvas')).toBeTruthy();
    expect(screen.getByTestId('archi-element-tree')).toBeTruthy();
  });

  it('应在 archi_module reject 时只让本分段落错误块（画布与左栏三视图照常）', async () => {
    serveApiSection(healthyGraph(), () =>
      Promise.reject(new Error('archi_module 失败：C:\\x 不存在')),
    );
    await renderPanelReady();

    const panel = await openApiSection();
    expect(within(panel).getByTestId('archi-api-error').textContent).toContain(
      'archi_module 失败：C:\\x 不存在',
    );
    expect(within(panel).queryAllByTestId('archi-api-group')).toHaveLength(0);
    // 失败只落本分段：抽屉（CardHeader 两态）与左栏、画布都在
    expect(screen.getByTestId('archi-drawer')).toBeTruthy();
    expect(screen.getByTestId('archi-element-tree')).toBeTruthy();
    expect(screen.getByTestId('archi-canvas')).toBeTruthy();
  });

  it('应在 present = false 时让公共面落空态且文本逐字等于 assets.interface.abstract', async () => {
    serveApiSection(healthyGraph(), (fqn) => detailOf(fqn));
    await renderPanelReady();
    await awaitModuleDetail();

    const panel = await openApiSection();
    expect(within(panel).getByTestId('archi-api-empty').textContent).toBe(
      '接口未写（`.schema.json` 不在盘）',
    );
  });

  it('应在 assets.interface 为 null 时收 asset = null 并落空态（零 panic、零组）', async () => {
    const base = detailOf('App');
    const broken = {
      ...base,
      assets: { ...base.assets, interface: null },
    } as unknown as ArchiModuleDetail;
    serveApiSection(healthyGraph(), () => broken);
    await renderPanelReady();
    await awaitModuleDetail();

    const panel = await openApiSection();
    expect(within(panel).getByTestId('archi-api-empty').textContent).toBe('');
    expect(within(panel).queryAllByTestId('archi-api-group')).toHaveLength(0);
  });
});

describe('右栏公共面分段：关系清单接线与聚焦链路（AC-5 / AC-7）', () => {
  it('应把父级 relations 透传进公共面（两条入向声明各出「引用 1」）', async () => {
    serveApiSection(declaredGraph(), (fqn) => detailOf(fqn, { asset: API_ASSET }));
    await renderPanelReady();
    await awaitModuleDetail();
    await openApiSection();

    expect(apiNameRow('load')?.textContent ?? '').toContain('引用 1');
    expect(apiNameRow('Session')?.textContent ?? '').toContain('引用 1');
  });

  it('应在点模块行后切聚焦到声明者（graph / drift / relation 计数不变）', async () => {
    serveApiSection(declaredGraph(), (fqn) => detailOf(fqn, { asset: API_ASSET }));
    await renderPanelReady();
    await awaitModuleDetail();
    await openApiSection();
    fireEvent.click(apiNameRow('load')!);
    const baseline = callTotals();

    await screen.findByTestId('archi-api-drawer');
    fireEvent.click(screen.getByRole('tab', { name: '被引用' }));
    fireEvent.click(screen.getByTestId('archi-api-dependency'));

    await waitFor(() =>
      expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('App.Core'),
    );
    expect(callsOf('archi_graph')).toHaveLength(baseline.graph);
    expect(callsOf('archi_drift')).toHaveLength(baseline.drift);
    expect(callsOf('archi_relation')).toHaveLength(baseline.relation);
    // 详情只按既有 hook 对新元素重取（增量 = 既有两个消费点各一次），不新增按分段取数
    await waitFor(() =>
      expect(callsOf('archi_module').at(-1)).toEqual({ root: '/ws', element: 'App.Core' }),
    );
    expect(callsOf('archi_module')).toHaveLength(baseline.module + 2);
    // 左栏元素树同步取得聚焦态
    const focusedRow = screen
      .getAllByTestId('archi-tree-node')
      .find((row) => row.getAttribute('data-fqn') === 'App.Core');
    expect(focusedRow?.className ?? '').toContain('bg-muted');
    expect(screen.getByTestId('archi-api-panel')).toBeTruthy();
  });

  it('应在聚焦切到「无接口资产」的元素后仍保留分段并落空态', async () => {
    serveApiSection(declaredGraph(), (fqn) =>
      detailOf(fqn, { asset: fqn === 'App' ? API_ASSET : {} }),
    );
    await renderPanelReady();
    await awaitModuleDetail();
    await openApiSection();
    fireEvent.click(apiNameRow('load')!);
    await screen.findByTestId('archi-api-drawer');
    fireEvent.click(screen.getByRole('tab', { name: '被引用' }));

    fireEvent.click(screen.getByTestId('archi-api-dependency'));

    await waitFor(() => expect(screen.getByTestId('archi-api-empty')).toBeTruthy());
    expect(screen.getByTestId('archi-api-panel')).toBeTruthy();
    expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('App.Core');
  });

  it('应在 api.status = none 而接口在盘时照渲摘要与三组（零红字、零「入口」组）', async () => {
    serveApiSection(healthyGraph(), (fqn) => ({
      ...detailOf(fqn, { asset: API_ASSET }),
      api: {
        status: 'none' as const,
        contractPath: null,
        schemaPath: '.dev-team/architecture/models/App.schema.json',
        generatedPath: null,
      },
    }));
    await renderPanelReady();
    await awaitModuleDetail();

    const panel = await openApiSection();
    expect(within(panel).getByTestId('archi-api-summary')).toBeTruthy();
    expect(within(panel).queryAllByTestId('archi-api-group')).toHaveLength(3);
    expect(panel.textContent ?? '').not.toContain('无接口面');
    expect(panel.textContent ?? '').not.toContain('入口');
    expect(panel.querySelectorAll('.text-fail')).toHaveLength(0);
    expect(document.body.textContent ?? '').not.toContain('无接口面');
  });
});

describe('右栏公共面分段：早退与零外溢（AC-8）', () => {
  it('应在 focus 为 null 时只渲「未选中任何元素」（公共面不挂载、零 archi_module）', () => {
    render(
      <ArchitectureNode
        graph={healthyGraph()}
        focus={null}
        setFocusOverride={vi.fn()}
        driftError={null}
        selectedEdge={null}
        onSelectEdge={vi.fn()}
        inspector={{
          root: '/ws',
          focused: null,
          relations: [],
          findings: [],
          selection: null,
          onRetry: vi.fn(),
        }}
      />,
    );

    expect(document.body.textContent ?? '').toContain('未选中任何元素');
    expect(screen.queryByTestId('archi-api-panel')).toBeNull();
    expect(callsOf('archi_module')).toHaveLength(0);
  });

  it('应保持 architecture-node.tsx 的既有结构面与调用面（零外溢）', () => {
    const node = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/architecture-node.tsx'),
      'utf8',
    );

    // CardHeader 两态与画布锚逐字在位
    expect(node).toContain('<CardHeader>');
    expect(node).toContain('<InspectorPanels {...inspector} />');
    expect(node.includes('data-testid="archi-canvas"')).toBe(true);
    // 关系图段入参与调用面不变
    for (const prop of [
      'graph={graph}',
      'focus={focus}',
      'setFocusOverride={setFocusOverride}',
      'driftError={driftError}',
      'selectedEdge={selectedEdge}',
      'onSelectEdge={onSelectEdge}',
    ]) {
      expect(node.includes(prop), `NodeRelationGraph 入参 ${prop} 在位`).toBe(true);
    }
    // 三处 TabsTrigger 声明序：文档 → 公共面 → 关系图
    const triggerOrder = [
      '<TabsTrigger value="doc">',
      '<TabsTrigger value="api">',
      '<TabsTrigger value="relations">',
    ].map((marker) => node.indexOf(marker));
    for (const index of triggerOrder) expect(index).toBeGreaterThan(-1);
    expect(triggerOrder).toEqual([...triggerOrder].sort((left, right) => left - right));
  });

  it('应让元素目录入口只导出 ArchitectureView（命名空间键集合为主、字面量面为辅）', () => {
    // 语义面（主判据）：插桩只改模块体、不动导出名 ⇒ 新增 ApiPanel / surfaceUsage 等导出即判红
    expect(Object.keys(architectureEntry)).toEqual(['ArchitectureView']);
    expect(typeof architectureEntry.ArchitectureView).toBe('function');

    // 字面量面（辅判据）：只依赖插桩不动的字面量，不依赖行号 / 相邻行 / 空白与缩进
    const entry = readFileSync(resolve(process.cwd(), 'src/views/architecture/index.ts'), 'utf8');
    expect(entry.match(/^export /gm) ?? []).toHaveLength(1);
    expect(entry).toContain("from './architecture-view';");
    expect(entry.includes('ApiPanel')).toBe(false);
    expect(entry.includes('surfaceUsage')).toBe(false);
  });
});

describe('豁免 kind 清单（本变更：kind 索引与单元素跳过）', () => {
  it('应在同一元素对两条成对留痕下按出现序聚合 kind 清单并零新 invoke', async () => {
    serveSelectable(selectableGraph(), {
      suppressed: [
        {
          kind: 'unfulfilledDeclaration',
          element: null,
          from: 'App',
          to: 'Auth',
          reason: '迁移期',
        },
        {
          kind: 'unusedDeclaration',
          element: null,
          from: 'App',
          to: 'Auth',
          reason: '迁移期',
        },
        {
          kind: 'unfulfilledDeclaration',
          element: null,
          from: 'App',
          to: 'Auth',
          reason: '迁移期',
        },
      ],
    });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    await clickEdge('App->Auth');
    await waitFor(() => expect(screen.getByTestId('archi-relation-exempt')).toBeTruthy());
    const text = screen.getByTestId('archi-relation-exempt').textContent ?? '';
    expect(text).toContain('unfulfilledDeclaration / unusedDeclaration');
    expect(text).toContain('迁移期');
    expect(text.split('unfulfilledDeclaration').length - 1).toBe(1);

    expect(callsOf('archi_drift')).toHaveLength(1);
    expect(callsOf('archi_relation')).toHaveLength(1);
  });

  it('应在 suppressed 只含单元素锚点条目时索引为空且点边不抛错（空态③退化未知）', async () => {
    const graph = selectableGraph();
    graph.relations[0] = { ...graph.relations[0]!, mark: 'exempt', reason: '存量' };
    serveSelectable(graph, {
      suppressed: [
        {
          kind: 'apiWithoutPath',
          element: 'App.Ghost',
          from: null,
          to: null,
          reason: '存量',
        },
      ],
    });
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await openGraph();

    await clickEdge('App->Auth');
    await waitFor(() => expect(screen.getByTestId('archi-relation-exempt')).toBeTruthy());
    const text = screen.getByTestId('archi-relation-exempt').textContent ?? '';
    expect(text).toContain('已豁免（未知）');
    expect(text).toContain('存量');
    expect(callsOf('archi_relation')).toHaveLength(1);
  });

  it('应把 exemptKinds 索引交给 dashboard 并经 node 透传到关系面板（源码自证）', () => {
    const panel = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/architecture-panel.tsx'),
      'utf8',
    );
    expect(panel).toContain('exemptKinds');
    expect(panel).toContain('exemptKinds={exemptKinds}');
    // 插桩不敏感形态：`??` 等逻辑表达式在沙箱内被 `stryMutAct_*` / `stryCov_*` 拆开，
    // 整表达式逐字邻接会失效——只锚可存活的成员链与属性字面量，聚合去重与单元素跳过
    // 由上方真实渲染用例承载。
    expect(panel).toContain('report?.suppressed');
    for (const retired of ['exemptVias', "'config' | 'inline'"]) {
      expect(panel.includes(retired), `architecture-panel.tsx 零 ${retired}`).toBe(false);
    }

    const dashboard = readFileSync(
      resolve(
        process.cwd(),
        'src/views/architecture/components/dashboard/architecture-dashboard.tsx',
      ),
      'utf8',
    );
    expect(dashboard).toContain('exemptKinds: Map<string, string[]>');
    expect(dashboard).toContain('exemptKinds.get(');
    expect(dashboard).toContain('${edge.from}->${edge.to}');
    for (const retired of ['exemptVia', "'config' | 'inline'", 'exemptVias']) {
      expect(dashboard.includes(retired), `architecture-dashboard.tsx 零 ${retired}`).toBe(false);
    }

    const node = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/architecture-node.tsx'),
      'utf8',
    );
    expect(node).toContain('exemptKinds: string[] | null');
    expect(node).toContain('exemptKinds={selection.exemptKinds}');
    for (const retired of ['exemptVia', "'config' | 'inline'"]) {
      expect(node.includes(retired), `architecture-node.tsx 零 ${retired}`).toBe(false);
    }
  });
});
