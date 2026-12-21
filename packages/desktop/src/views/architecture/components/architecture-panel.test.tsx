import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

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
  ArchiModulePage,
  ArchiRelation,
  ArchiResolvedEntry,
  ArchiRollupGroup,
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
    // 契约状态投影（`ArchiModuleDetail.api` 为必填）：`declared` 才在左栏契约视图呈现判据列表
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

/** 汇总组构造：同 target 归组、组内 `apis` / `types` 并集去重字典序、`edges` 唯一有序、`description` 拼接。 */
function rollupGroups(
  relations: ArchiRelation[],
  targetOf: (relation: ArchiRelation) => string,
): ArchiRollupGroup[] {
  const byEdge = (left: ArchiRelation, right: ArchiRelation): number =>
    left.from === right.from
      ? left.to.localeCompare(right.to)
      : left.from.localeCompare(right.from);
  const buckets = new Map<string, ArchiRelation[]>();
  for (const relation of relations) {
    const target = targetOf(relation);
    const bucket = buckets.get(target) ?? [];
    bucket.push(relation);
    buckets.set(target, bucket);
  }
  return [...buckets.keys()].sort().map((target) => {
    const bucket = (buckets.get(target) ?? []).slice().sort(byEdge);
    return {
      target,
      description: bucket
        .map((relation) =>
          relation.description === null
            ? `[${relation.from} -> ${relation.to}]\n`
            : `[${relation.from} -> ${relation.to}]\n ${relation.description}\n`,
        )
        .join(''),
      apis: [...new Set(bucket.flatMap((relation) => relation.apis))].sort(),
      types: [...new Set(bucket.flatMap((relation) => relation.types))].sort(),
      edges: [
        ...new Map(
          bucket.map((relation) => [
            `${relation.from}->${relation.to}`,
            { from: relation.from, to: relation.to },
          ]),
        ).values(),
      ],
    };
  });
}

/** 由整图按聚焦元素推导 `archi_module` 页：切片成员 / 三桶 / 汇总组 / 直接子元素清单。 */
function pageOfGraph(
  graph: ArchiGraph,
  fqn: string,
  detail: Record<string, unknown>,
): ArchiModulePage {
  const inSubtree = (candidate: string): boolean =>
    candidate === fqn || candidate.startsWith(`${fqn}.`);
  const tree = graph.elements.filter((candidate) => inSubtree(candidate.fqn));
  const children = tree
    .filter(
      (candidate) => candidate.fqn !== fqn && !candidate.fqn.slice(fqn.length + 1).includes('.'),
    )
    .map((candidate) => candidate.fqn)
    .sort();
  const byEdge = (left: ArchiRelation, right: ArchiRelation): number =>
    left.from === right.from
      ? left.to.localeCompare(right.to)
      : left.from.localeCompare(right.from);
  const internal = graph.relations.filter(
    (relation) => inSubtree(relation.from) && inSubtree(relation.to),
  );
  const incomingEdges = graph.relations.filter(
    (relation) => !inSubtree(relation.from) && inSubtree(relation.to),
  );
  const outgoingEdges = graph.relations.filter(
    (relation) => inSubtree(relation.from) && !inSubtree(relation.to),
  );
  const members = new Set<string>([
    ...tree.map((candidate) => candidate.fqn),
    ...incomingEdges.map((relation) => relation.from),
    ...outgoingEdges.map((relation) => relation.to),
  ]);
  const elements = graph.elements
    .filter((candidate) => members.has(candidate.fqn))
    .sort((left, right) => left.fqn.localeCompare(right.fqn));
  const relations = [...internal, ...incomingEdges, ...outgoingEdges].sort(byEdge);
  return {
    detail: { ...(detail as unknown as ArchiModuleDetail), children },
    slice: { elements, relations },
    rollup: {
      outgoing: rollupGroups(outgoingEdges, (relation) => relation.to),
      incoming: rollupGroups(incomingEdges, (relation) => relation.from),
    },
  };
}

/** `archi_module` 应答归一（三段页形态）：`detail` 段按需给；给定整图时切片 / 汇总组由整图推导。 */
function pageOfDetail(detail: unknown, graph?: ArchiGraph): unknown {
  const fqn = (detail as { element?: { fqn?: string } }).element?.fqn ?? 'App';
  if (graph !== undefined) {
    return pageOfGraph(graph, fqn, detail as Record<string, unknown>);
  }
  return {
    detail,
    slice: {
      elements: [(detail as { element: ArchiElement }).element],
      relations: [],
    },
    rollup: { outgoing: [], incoming: [] },
  };
}

function callsOf(command: string): Record<string, unknown>[] {
  return invokeMock.mock.calls
    .filter(([name]) => name === command)
    .map(([, params]) => (params ?? {}) as Record<string, unknown>);
}

/** 漂移报告 fixture（声明侧 / 豁免 / 判据三段与状态可指定；其余字段取稳定默认值）。 */
function driftReport(
  options: {
    declarations?: ArchiDriftReport['warnings'];
    suppressed?: ArchiDriftReport['suppressed'];
    apiFindings?: ArchiDriftReport['apiFindings'];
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
    apiFindings: options.apiFindings ?? [],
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
      return Promise.resolve(pageOfDetail(detailOf(fqn), graph));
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

  it('应零调用 archi_relation 且不渲染任何关系详情面板（点边与详情面已退役）', async () => {
    render(<ArchitecturePanel root={'C:\\demo\\alpha'} mode="full" />);
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(2));

    expect(callsOf('archi_relation')).toHaveLength(0);
    expect(screen.queryByTestId('archi-relation-info')).toBeNull();
    expect(screen.queryByTestId('archi-relation-exempt')).toBeNull();
    // 正锚：右栏信息面仍在（只是不再有 relation 第二态）
    expect(screen.getByTestId('archi-drawer')).toBeTruthy();
    expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('App');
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
      'API（2）：Session、Token',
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
    expect(apiRelation.getAttribute('aria-label')).toBe('API（2）：Session、Token');
    expect(typeRelation.getAttribute('aria-label')).toBe('TYPE（2）：TypeA、TypeB');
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

    // 聚焦 Src1 的邻域：出边（Dst1 / Svc 成出边分区，组序按 target 字典序）+ 无入边 + 无子元素
    await waitFor(() =>
      expect(renderedNodeIds().sort()).toEqual(['Dst1', 'Src1', 'Svc', 'outgoing']),
    );
    expect(flow().edges.map((edge) => edge.id)).toEqual(['Src1->Dst1', 'Src1->Svc']);
    // 聚焦卡片（160×36）与两条徽章的出边分区（220×208）垂直居中：
    // 卡片 (0,104)，分区 (280,0)，徽章相对行 (30,66) / (30,142)
    expect(nodeTransform('Src1')).toBe('translate(0px,104px)');
    expect(nodeTransform('outgoing')).toBe('translate(280px,0px)');
    // 成员坐标是绝对坐标（父容器 280,0 + 相对 30,66 / 30,142）；组序按 target 字典序
    expect(nodeTransform('Dst1')).toBe('translate(310px,66px)');
    expect(nodeTransform('Svc')).toBe('translate(310px,142px)');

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
    await waitFor(() =>
      expect(renderedNodeIds().sort()).toEqual(['Dst1', 'Src1', 'Svc', 'incoming']),
    );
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
      if (command === 'archi_module')
        return Promise.resolve(pageOfDetail(detailOf('App'), healthyGraph()));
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
        return Promise.resolve(pageOfDetail(detailOf(fqn), hubGraph()));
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
    await waitFor(() =>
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
      ),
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
        return Promise.resolve(pageOfDetail(detailOf(fqn), hubGraph()));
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
        return Promise.resolve(pageOfDetail(detailOf(fqn), healthyGraph()));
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
        return Promise.resolve(pageOfDetail(detailOf(fqn), healthyGraph()));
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
        return Promise.resolve(pageOfDetail(detailOf(fqn), healthyGraph()));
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
        return Promise.resolve(pageOfDetail(detailOf(fqn), healthyGraph()));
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
      return Promise.resolve(pageOfDetail(detailOf(fqn), graph));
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

  it('应把 apiFindings 下传到面板两轴与右栏「警告」分段', async () => {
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

    // 右栏「警告」分段按 `element === fqn` 过滤：缺省聚焦 `App`（零判据 ⇒ 零 Alert）
    fireEvent.click(screen.getByRole('tab', { name: '警告' }));
    await waitFor(() => expect(screen.getByRole('tab', { name: '警告' })).toBeTruthy());
    expect(screen.queryAllByRole('alert')).toHaveLength(0);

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
      expect(screen.getByTestId('archi-canvas').textContent).toContain('契约签名与代码签名不一致'),
    );
    expect(screen.getByTestId('archi-canvas').textContent).not.toContain('实现缺失');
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
    await waitFor(() =>
      expect(renderedNodeIds().sort()).toEqual([
        'App.Auth',
        'App.Billing',
        'App.Billing.Invoice',
        'incoming',
      ]),
    );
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
        return Promise.resolve(
          pageOfDetail(
            {
              ...detailOf('App'),
              api: { status: 'declared', contractPath, schemaPath, generatedPath },
            },
            healthyGraph(),
          ),
        );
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
      return Promise.resolve(pageOfDetail({ ...detailOf('App'), api }, healthyGraph()));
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
  // 模块详情落定（右栏 `useArchiModule` 两处消费都已冲刷）才查文档页签，避免取数未回即断言的假绿
  await awaitModuleDetail();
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
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command === 'archi_graph') return Promise.resolve(healthyGraph());
      if (command === 'archi_drift') return Promise.reject(new Error('git 不可用'));
      if (command === 'archi_module') {
        const fqn = typeof params?.element === 'string' ? params.element : '';
        return Promise.resolve(pageOfDetail(detailOf(fqn), healthyGraph()));
      }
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

/**
 * 插桩不敏感窗口锚（Stryker 沙箱）：沙箱把对象字面量 / 逻辑式 / shorthand 包成
 * `stryMutAct_*(…) ? … : (stryCov_*(…), …)` 并去尾逗号，凡依赖整表达式逐字邻接的锚都会
 * 失效。判据改为「锚头在位 + 其后有限窗口内命中标识符级片段」——标识符、属性名与字面量
 * 不经插桩改写。
 */
function anchored(source: string, head: string, label: string): string {
  const start = source.indexOf(head);
  expect(start, `${label}：锚 ${head} 在位`).toBeGreaterThan(-1);
  return source.slice(start, start + 480);
}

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
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command === 'archi_graph') return Promise.resolve(healthyGraph());
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_module') {
        const fqn = typeof params?.element === 'string' ? params.element : '';
        return Promise.resolve(
          pageOfDetail({ ...detailOf(fqn), resolvedEntry: resolved }, healthyGraph()),
        );
      }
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
      const answer = payload(fqn);
      // 挂起 / reject 的载荷原样透传（不得把 Promise 当成 detail 包进页壳）
      if (answer !== null && typeof answer === 'object' && 'then' in answer) {
        return answer as Promise<unknown>;
      }
      return Promise.resolve(pageOfDetail(answer, graph));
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

/** 健康图 + 一条对 `App` 的入向声明（声明者 `Core` 在 `App` 子树之外，`apis` / `types` 各一项）。 */
function declaredGraph(): ArchiGraph {
  const base = healthyGraph();
  return {
    ...base,
    elements: [...base.elements, element('Core')],
    relations: [
      ...base.relations,
      relation('Core', 'App', '公共面依赖', 'none', { apis: ['load'], types: ['Session'] }),
    ],
  };
}

/** 渲染面板并等右栏就绪（模块详情未必已落定）。 */
async function renderPanelReady(root = '/ws'): Promise<void> {
  render(<ArchitecturePanel root={root} mode="full" />);
  await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());
  await waitFor(() => expect(screen.getByTestId('archi-drawer')).toBeTruthy());
}

/** 等模块详情落定（右栏 `archi_module` 两处消费都已发起并冲刷其 Promise 续延）。 */
async function awaitModuleDetail(): Promise<void> {
  await waitFor(() => expect(callsOf('archi_module').length).toBeGreaterThanOrEqual(2));
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

/** 右栏分段名（按「公共面」所在 `TabsList` 的声明序）。 */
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
    read: callsOf('read_file').length,
  };
}

describe('右栏公共面分段：分段名与内部键（AC-1）', () => {
  it('应把四段名按「文档 / 公共面 / 关系图 / 警告」声明序呈现且旧「接口」名零命中', async () => {
    serveGraphAndDrift(healthyGraph(), driftReport());
    await renderPanelReady();

    expect(rightPanelTabs()).toEqual(['文档', '公共面', '关系图', '警告']);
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

    await waitFor(() => expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('Core'));
    expect(callsOf('archi_graph')).toHaveLength(baseline.graph);
    expect(callsOf('archi_drift')).toHaveLength(baseline.drift);
    // 详情只按既有 hook 对新元素重取（增量 = 既有两个消费点各一次），不新增按分段取数
    await waitFor(() =>
      expect(callsOf('archi_module').at(-1)).toEqual({ root: '/ws', element: 'Core' }),
    );
    expect(callsOf('archi_module')).toHaveLength(baseline.module + 2);
    // 左栏元素树同步取得聚焦态
    const focusedRow = screen
      .getAllByTestId('archi-tree-node')
      .find((row) => row.getAttribute('data-fqn') === 'Core');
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
    expect(screen.getByTestId('archi-drawer-fqn').textContent).toBe('Core');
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
        focus={null}
        setFocusOverride={vi.fn()}
        driftError={null}
        report={null}
        inspector={{
          root: '/ws',
          focused: null,
          findings: [],
          exemptKinds: new Map<string, string[]>(),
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

    // CardHeader 恒承载元素信息面板（两态塌缩为常显）与画布锚逐字在位
    expect(node).toContain('<CardHeader>');
    expect(node).toContain('<ModelInfo');
    expect(node.includes('data-testid="archi-canvas"')).toBe(true);
    // 关系图段入参：吃页载荷与带标记切片，边不可点（点边详情命令已退役）
    for (const prop of [
      'page={page}',
      'markedSlice={markedSlice}',
      'focus={focus}',
      'setFocusOverride={setFocusOverride}',
      'driftError={driftError}',
    ]) {
      expect(node.includes(prop), `NodeRelationGraph 入参 ${prop} 在位`).toBe(true);
    }
    for (const retired of ['selectedEdge', 'onSelectEdge', 'selection', 'onRetry']) {
      expect(node.includes(retired), `architecture-node.tsx 零 ${retired}`).toBe(false);
    }
    // 四处 TabsTrigger 声明序：文档 → 公共面 → 关系图 → 警告
    const triggerOrder = [
      '<TabsTrigger value="doc">',
      '<TabsTrigger value="api">',
      '<TabsTrigger value="relations">',
      '<TabsTrigger value="warnings">',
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

describe('豁免 kind 清单（kind 索引经 dashboard → node → ModelInfo 透传）', () => {
  it('应把聚合后的 exemptKinds 索引与报告一起经 dashboard → node 交给元素信息面板（源码自证）', () => {
    const panel = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/architecture-panel.tsx'),
      'utf8',
    );
    expect(panel).toContain('exemptKinds');
    expect(panel).toContain('exemptKinds={exemptKinds}');
    // 插桩不敏感形态：`??` 等逻辑表达式在沙箱内被 `stryMutAct_*` / `stryCov_*` 拆开，
    // 整表达式逐字邻接会失效——只锚可存活的成员链与属性字面量，聚合去重与单元素跳过
    // 由既有元素信息面板用例承载。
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
    // 插桩不敏感形态：`inspector` 对象字面量的 shorthand 在沙箱内被重排为无尾逗号的
    // `exemptKinds`（`exemptKinds,` 逐字邻接消失）⇒ 锚 `inspector=` 之后的标识符。
    expect(anchored(dashboard, 'inspector={', 'architecture-dashboard.tsx')).toMatch(
      /\bexemptKinds\b/,
    );
    for (const retired of ['exemptVia', "'config' | 'inline'", 'exemptVias']) {
      expect(dashboard.includes(retired), `architecture-dashboard.tsx 零 ${retired}`).toBe(false);
    }

    const node = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/architecture-node.tsx'),
      'utf8',
    );
    expect(node).toContain('exemptKinds: Map<string, string[]>');
    expect(node).toContain('exemptKinds={inspector.exemptKinds}');
    for (const retired of ['exemptVia', "'config' | 'inline'"]) {
      expect(node.includes(retired), `architecture-node.tsx 零 ${retired}`).toBe(false);
    }
  });
});

// ---------------------------------------------------------------------------
// 本变更：汇总组徽章去重、豁免行可见面、点边下线与源码自证锚（AC-4 / AC-5 /
// AC-10）
// ---------------------------------------------------------------------------

describe('汇总组徽章与豁免行可见面（本变更）', () => {
  it('应让同目标的贡献子边只出一枚徽章，组线形与线色取组并集与组级最严重标记', async () => {
    serveGraph({
      elements: [
        element('Svc', { kind: 'package' }),
        element('Svc.A'),
        element('Dst1'),
        element('Dst2'),
      ],
      relations: [
        relation('Svc', 'Dst1', '出边一'),
        relation('Svc.A', 'Dst1', '出边二', 'none', { apis: ['Token'] }),
        relation('Svc', 'Dst2', '出边三', 'unfulfilled'),
      ],
      diagnostics: [],
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());

    // 两条贡献子边（Svc → Dst1、Svc.A → Dst1）归一组 ⇒ Dst1 恰一枚徽章
    expect(renderedNodeIds().filter((id) => id === 'Dst1')).toHaveLength(1);
    expect(renderedNodeIds().filter((id) => id === 'Svc.A')).toHaveLength(1);
    expect(flow().edges.map((edge) => edge.id)).toEqual(['Svc->Dst1', 'Svc->Dst2']);
    // 组 Dst1 并集 apis = ['Token']（apis 非空 ⇒ 实线）、组级标记 none ⇒ 主色
    expect(flow().edges[0]?.style).toStrictEqual(NEUTRAL);
    // 组 Dst2 贡献子边 unfulfilled ⇒ 组级最严重标记 unfulfilled（失败色）
    expect(flow().edges[1]?.style).toStrictEqual(UNFULFILLED);
  });

  it('应把切片上被报告豁免的边经右栏传给「警告」分段并呈现带 kinds 的 Alert 标题与 reason', async () => {
    serveGraphAndDrift(
      healthyGraph(),
      driftReport({
        suppressed: [
          {
            kind: 'undeclaredDependency',
            element: null,
            from: 'App.Auth',
            to: 'App',
            reason: '迁移期允许',
          },
        ],
      }),
    );
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    fireEvent.click(screen.getByRole('tab', { name: '警告' }));

    // 右栏「警告」分段收到 markedSlice.relations 与 exemptKinds：
    // Alert 标题带 kinds 括号、reason 裸文本落 AlertDescription
    await waitFor(() => {
      const alert = screen.getByRole('alert');
      expect(alert.textContent).toContain('→ App 临时屏蔽（undeclaredDependency）');
      expect(alert.textContent).toContain('迁移期允许');
    });
    // 每聚焦仍恰两次 archi_module、零 archi_relation
    expect(callsOf('archi_module')).toHaveLength(2);
    expect(callsOf('archi_relation')).toHaveLength(0);
  });

  it('应按 element === fqn 严格过滤本元素检查异常并渲 Alert（标题 kind · target / 正文 message）', async () => {
    serveGraphAndDrift(
      healthyGraph(),
      driftReport({
        apiFindings: [
          {
            kind: 'apiRelationMismatch',
            category: 'signature',
            element: 'App',
            target: 'login',
            message: '契约签名与代码签名不一致',
            occurrences: [],
          },
          {
            kind: 'apiMissing',
            category: 'entry',
            element: 'App.Auth',
            target: 'compose',
            message: '邻元素判据',
            occurrences: [],
          },
          {
            kind: 'apiUnexpected',
            category: 'schema',
            element: 'App',
            target: null,
            message: '无 target 判据',
            occurrences: [],
          },
        ],
      }),
    );
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    fireEvent.click(screen.getByRole('tab', { name: '警告' }));

    await waitFor(() => expect(screen.getAllByRole('alert')).toHaveLength(2));
    const alerts = screen.getAllByRole('alert');
    expect(alerts[0]?.textContent).toContain('apiRelationMismatch · login');
    expect(alerts[0]?.textContent).toContain('契约签名与代码签名不一致');
    // target 为 null 时标题只出 kind
    expect(alerts[1]?.textContent).toContain('apiUnexpected');
    expect(alerts[1]?.textContent).toContain('无 target 判据');
    expect(screen.getByTestId('archi-canvas').textContent).not.toContain('邻元素判据');
  });

  it('应在本元素零检查异常且零豁免时「警告」分段不渲任何 Alert', async () => {
    serveGraphAndDrift(healthyGraph(), driftReport());
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    fireEvent.click(screen.getByRole('tab', { name: '警告' }));

    await waitFor(() => expect(screen.getByRole('tab', { name: '警告' })).toBeTruthy());
    expect(screen.queryAllByRole('alert')).toHaveLength(0);
    expect(screen.getByTestId('archi-canvas').textContent).not.toContain('本元素无漂移');
  });

  it('应把同 (from, to) 多条 suppressed 的 reason 以 \\n 拼接后原样透传', async () => {
    const long = '理'.repeat(1001);
    serveGraphAndDrift(
      healthyGraph(),
      driftReport({
        suppressed: [
          {
            kind: 'unfulfilledDeclaration',
            element: null,
            from: 'App.Auth',
            to: 'App',
            reason: '平台层特例',
          },
          {
            kind: 'undeclaredDependency',
            element: null,
            from: 'App.Auth',
            to: 'App',
            reason: long,
          },
        ],
      }),
    );
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    fireEvent.click(screen.getByRole('tab', { name: '警告' }));

    await waitFor(() => expect(screen.getAllByRole('alert')).toHaveLength(1));
    const alert = screen.getByRole('alert');
    expect(alert.textContent).toContain(
      '→ App 临时屏蔽（unfulfilledDeclaration / undeclaredDependency）',
    );
    expect(alert.textContent).toContain(`平台层特例\n${long}`);
  });

  it('应把单元素锚点（element 模式）的 suppressed 条目呈现为「本元素 临时屏蔽」行', async () => {
    serveGraphAndDrift(
      healthyGraph(),
      driftReport({
        suppressed: [
          {
            kind: 'noPath',
            element: 'App',
            from: null,
            to: null,
            reason: '存量',
          },
          {
            kind: 'apiWithoutPath',
            element: 'App',
            from: null,
            to: null,
            reason: '待补 path',
          },
          {
            kind: 'noPath',
            element: 'App.Auth',
            from: null,
            to: null,
            reason: '邻元素',
          },
        ],
      }),
    );
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    fireEvent.click(screen.getByRole('tab', { name: '警告' }));

    await waitFor(() => expect(screen.getAllByRole('alert')).toHaveLength(1));
    const alert = screen.getByRole('alert');
    expect(alert.textContent).toContain('本元素 临时屏蔽（noPath / apiWithoutPath）');
    expect(alert.textContent).toContain('存量\n待补 path');
    expect(alert.textContent).not.toContain('邻元素');
  });

  it('应在豁免行查不到 kinds 时省去括号（仅「→ App 临时屏蔽」）', async () => {
    // 切片关系带 reason 但 report.suppressed 为空 ⇒ exemptKinds 无对应项
    invokeMock.mockImplementation((command: string) => {
      if (command === 'archi_graph') return Promise.resolve(healthyGraph());
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_module') {
        const page = pageOfDetail(detailOf('App'), healthyGraph()) as Record<string, unknown>;
        return Promise.resolve({
          ...page,
          slice: {
            elements: healthyGraph().elements,
            relations: [
              {
                ...relation('App.Auth', 'App', '认证调用计费', 'exempt', { apis: ['login'] }),
                reason: '无 kinds 索引',
              },
            ],
          },
        });
      }
      if (command === 'archi_file_tree') return Promise.resolve(fileTree());
      return Promise.reject(new Error(`未预期命令: ${command}`));
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    fireEvent.click(screen.getByRole('tab', { name: '警告' }));

    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('临时屏蔽'));
    expect(screen.getByRole('alert').textContent).toContain('→ App 临时屏蔽无 kinds 索引');
  });

  it('应在点击画布边或中点标签后零新增 invoke 且不出现关系详情面板', async () => {
    const graph = hubGraph();
    graph.relations[0] = { ...graph.relations[0], apis: ['Token'] };
    serveGraph(graph);
    render(<ArchitecturePanel root={'C:demoalpha'} mode="full" />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-Svc')).toBeTruthy());
    await measureNodes();
    await waitFor(() => expect(screen.getAllByTestId('archi-edge-label')).toHaveLength(1));

    const before = invokeMock.mock.calls.length;
    fireEvent.click(screen.getByTestId('archi-edge-label'));
    const path = document.querySelector('.react-flow__edge-path');
    if (path !== null) fireEvent.click(path);
    await act(async () => {
      await Promise.resolve();
    });

    expect(invokeMock.mock.calls.length).toBe(before);
    expect(screen.queryByTestId('archi-relation-info')).toBeNull();
    expect(screen.queryByTestId('archi-relation-exempt')).toBeNull();
  });

  it('应在切片与汇总组为空数组时照常渲染聚焦卡片（不崩、不空白）', async () => {
    const graph = healthyGraph();
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command === 'archi_graph') return Promise.resolve(graph);
      if (command === 'archi_drift') return Promise.resolve(driftReport());
      if (command === 'archi_module') {
        const fqn = typeof params?.element === 'string' ? params.element : '';
        const base = detailOf(fqn);
        return Promise.resolve({
          detail: { ...base, children: [] },
          slice: { elements: [base.element], relations: [] },
          rollup: { outgoing: [], incoming: [] },
        });
      }
      if (command === 'archi_file_tree') return Promise.resolve(fileTree());
      return Promise.reject(new Error(`未预期命令: ${command}`));
    });
    render(<ArchitecturePanel root={'C:demoalpha'} mode={'full'} />);
    await openGraph();
    await waitFor(() => expect(screen.getByTestId('rf__node-App')).toBeTruthy());
    expect(screen.queryByTestId('rf__node-incoming')).toBeNull();
    expect(screen.queryByTestId('rf__node-outgoing')).toBeNull();
  });
});

describe('源码自证锚：旧实现零命中与右栏载荷来源（本变更）', () => {
  const SOURCE_ROOT = resolve(process.cwd(), 'src/views/architecture/components');

  it('应让 panel / dashboard / node / 画布四文件零旧实现名（relation-info / use-archi-relation / isChildFqn / toNeighborhood）', () => {
    const sources: Array<[string, string]> = [
      ['architecture-panel.tsx', readFileSync(`${SOURCE_ROOT}/architecture-panel.tsx`, 'utf8')],
      [
        'architecture-dashboard.tsx',
        readFileSync(`${SOURCE_ROOT}/dashboard/architecture-dashboard.tsx`, 'utf8'),
      ],
      [
        'architecture-node.tsx',
        readFileSync(`${SOURCE_ROOT}/dashboard/architecture-node.tsx`, 'utf8'),
      ],
      [
        'node-relation-graph.tsx',
        readFileSync(`${SOURCE_ROOT}/graph/node-relation-graph.tsx`, 'utf8'),
      ],
    ];
    for (const [label, source] of sources) {
      for (const retired of [
        'relation-info',
        'use-archi-relation',
        'isChildFqn',
        'toNeighborhood',
      ]) {
        expect(source.includes(retired), `${label} 零 ${retired}`).toBe(false);
      }
    }
  });

  it('应让边标记计算归右栏（panel / dashboard 零 driftMarks，node 按切片构造）', () => {
    const panel = readFileSync(`${SOURCE_ROOT}/architecture-panel.tsx`, 'utf8');
    const dashboard = readFileSync(`${SOURCE_ROOT}/dashboard/architecture-dashboard.tsx`, 'utf8');
    const node = readFileSync(`${SOURCE_ROOT}/dashboard/architecture-node.tsx`, 'utf8');
    expect(panel.includes('driftMarks(')).toBe(false);
    expect(dashboard.includes('driftMarks')).toBe(false);
    // 插桩不敏感形态：对象字面量被沙箱包成
    // `stryMutAct_*(…) ? … : (stryCov_*(…), { … })` 且尾逗号被去掉 ⇒ 锚「调用头 + 其后
    // 窗口内的属性名 / 空数组字面量」（属性名与字面量不经插桩改写）。
    const markedSliceCall = anchored(node, 'driftMarks(report,', 'architecture-node.tsx');
    expect(markedSliceCall, '切片 elements 进 driftMarks').toMatch(
      /\belements:\s*slice\.elements\b/,
    );
    expect(markedSliceCall, '切片 relations 进 driftMarks').toMatch(
      /\brelations:\s*slice\.relations\b/,
    );
    expect(markedSliceCall, '切片空诊断壳 diagnostics').toMatch(/\bdiagnostics:\s*[^\n]*\[\]/);
  });

  it('应让 dashboard 零关系选中态，画布零点边接线（onEdgeClick / selectedEdge / onSelectEdge）', () => {
    const dashboard = readFileSync(`${SOURCE_ROOT}/dashboard/architecture-dashboard.tsx`, 'utf8');
    for (const retired of [
      'useArchiRelation',
      'selectedEdge',
      'RelationSelection',
      'relationOf',
      'selectionOf',
      'onSelectEdge',
    ]) {
      expect(dashboard.includes(retired), `architecture-dashboard.tsx 零 ${retired}`).toBe(false);
    }
    const graph = readFileSync(`${SOURCE_ROOT}/graph/node-relation-graph.tsx`, 'utf8');
    for (const retired of ['onEdgeClick', 'selectedEdge', 'onSelectEdge']) {
      expect(graph.includes(retired), `node-relation-graph.tsx 零 ${retired}`).toBe(false);
    }
    // 组级标记与线形走单点纯函数、边数据取组并集
    expect(graph).toContain('rollupGroupMark(group, marked)');
    expect(graph).toContain('granularityDash(group)');
    // 组并集进边数据：对象字面量在沙箱内被插桩拆成多行（`data: stryMutAct_*…`）⇒
    // 锚属性级片段，不依赖单行 / 花括号 / 尾逗号邻接。
    expect(graph).toMatch(
      /data:[\s\S]{0,240}?apis:\s*group\.apis[\s\S]{0,160}?types:\s*group\.types/,
    );
  });

  it('应让 panel 的 exemptKinds 按 report.suppressed 成对条目聚合（源码锚）', () => {
    const panel = readFileSync(`${SOURCE_ROOT}/architecture-panel.tsx`, 'utf8');
    expect(panel).toContain('report?.suppressed');
    // 插桩不敏感形态：`||` 逻辑式在沙箱内被 `stryMutAct_*` / `stryCov_*` 拆开 ⇒ 锚两侧
    // 空判与跳过关键字（单元素锚点条目跳过），与 drift-marks.test.ts 同款。
    expect(panel).toContain('entry.from === null');
    expect(panel).toContain('entry.to === null');
    expect(panel).toContain('continue;');
    expect(panel).toContain('`${entry.from}->${entry.to}`');
    expect(panel).toContain('kinds.get(key)');
    // C14（回溯修补 · 第二轮）：`exemptKinds` 注释指右栏「警告」分段的成对锚点豁免行
    // （`ExemptSection`）呈现，已删「关系面板空态③」零残留；注释其余字句零改动。
    expect(panel).toContain('右栏「警告」分段的成对锚点豁免行（`ExemptSection`）呈现');
    expect(panel).not.toContain('关系面板空态');
    expect(panel).toContain(
      '报告已取回、零新 invoke；单元素锚点条目无对应边跳过（「警告」分段另按 `element` 直接读',
    );
    expect(panel).toContain(
      '`report.suppressed` 呈「本元素 临时屏蔽」行），同元素对多条按报告出现序去重追加',
    );
    expect(panel).toContain('exemptKinds={exemptKinds}');
  });

  it('应让 report 经 dashboard → node 透传且右栏载荷逐项接线（源码锚）', () => {
    const dashboard = readFileSync(`${SOURCE_ROOT}/dashboard/architecture-dashboard.tsx`, 'utf8');
    expect(dashboard).toContain('report={report}');
    expect(anchored(dashboard, 'inspector={', 'architecture-dashboard.tsx')).toMatch(
      /\bexemptKinds\b/,
    );
    const node = readFileSync(`${SOURCE_ROOT}/dashboard/architecture-node.tsx`, 'utf8');
    // 插桩不敏感形态：JSX 属性内的 `??` 在沙箱内被包成 `stryMutAct_*` / `stryCov_*`，
    // `relations={markedSlice?.relations ?? []}` 的整式邻接消失 ⇒ 锚「属性名 + 成员链」。
    expect(node).toMatch(/relations=\{[^\n]*markedSlice\?\.relations/);
    expect(node).toContain('exemptKinds={inspector.exemptKinds}');
    expect(node).toContain('page={page}');
    expect(node).toContain('markedSlice={markedSlice}');
    expect(node).toMatch(/incoming=\{[^\n]*module\.rollup\?\.incoming/);
  });
});

describe('模块文档随动读盘核对（C13 · 无归属契约资产）', () => {
  const DOC_REL = '.dev-team/architecture/models/Desktop/Views/Architecture.md';
  const SCHEMA_REL = '.dev-team/architecture/models/Desktop/Views/Architecture.schema.json';

  // 突变沙箱把 `packages/desktop` 复制进 `<change>/reports/test/.../mutation/_stryker-tmp/sandbox-*`，
  // `.dev-team` 不进沙箱 ⇒ 相对 `packages/desktop` 的 `../..` 落不到仓库根。
  // 改为按锚点文件自 cwd / 本文件目录逐级上溯定位仓库根，找不到即抛错（红）。
  const repoRoot = (): string => {
    const anchors = [process.cwd(), dirname(fileURLToPath(import.meta.url))];
    for (const anchor of anchors) {
      let dir = anchor;
      for (;;) {
        if (existsSync(resolve(dir, DOC_REL))) return dir;
        const parent = dirname(dir);
        if (parent === dir) break;
        dir = parent;
      }
    }
    throw new Error(`未定位仓库根：自 ${anchors.join(' / ')} 上溯均未见 ${DOC_REL}`);
  };
  const DOC = (): string => resolve(repoRoot(), DOC_REL);
  const SCHEMA = (): string => resolve(repoRoot(), SCHEMA_REL);

  it('应让已删行为措辞在模块文档零残留', () => {
    const doc = readFileSync(DOC(), 'utf8');
    for (const retired of [
      '信息面板两态',
      'relation-info',
      'use-archi-relation',
      'onEdgeClick',
      '关系详情',
      '六个 fetch hook',
    ]) {
      expect(doc.includes(retired), `Architecture.md 零「${retired}」残留`).toBe(false);
    }
  });

  it('应让随动口径在位（恒 ModelInfo / 边不可点 / 汇总组 / 组级聚合 / 五 hook / 豁免行）', () => {
    const doc = readFileSync(DOC(), 'utf8');
    // 两态塌缩为恒 `ModelInfo`
    expect(doc, '恒在元素态在位').toContain('恒在元素态');
    expect(doc, 'ModelInfo 在位').toContain('ModelInfo');
    // 边不可点 + 零按需查询
    expect(doc, '边不可点在位').toContain('边不可点');
    expect(doc, '零按需查询在位').toContain('零按需查询');
    // 入向改收汇总组
    expect(doc, 'rollup.incoming 汇总组在位').toContain('rollup.incoming');
    expect(doc, '汇总组措辞在位').toContain('汇总组');
    // driftMarks 喂切片 + 组级聚合与严重度序单点
    expect(doc, 'driftMarks 喂切片在位').toContain('driftMarks');
    expect(doc, '喂切片措辞在位').toContain('喂切片');
    expect(doc, 'rollupGroupMark 在位').toContain('rollupGroupMark');
    expect(doc, 'markSeverity 在位').toContain('markSeverity');
    // 取数面五个 hook
    expect(doc, '五个 fetch hook 在位').toContain('五个 fetch hook');
    // 豁免行标题带 kinds（查不到时省括号）
    expect(doc, '豁免行标题在位').toContain('临时屏蔽');
  });

  it('应维持契约面留白且不写接口定义（436 B、$defs / properties 皆空）', () => {
    const doc = readFileSync(DOC(), 'utf8');
    expect(doc, '「契约面留白」段仍在').toContain('## 契约面留白');

    const raw = readFileSync(SCHEMA());
    expect(raw.length, '接口定义留白未写（436 B）').toBe(436);
    const schema = JSON.parse(raw.toString('utf8')) as {
      $defs?: Record<string, unknown>;
      properties?: Record<string, unknown>;
    };
    expect(schema.$defs, '留白 schema 零 $defs').toEqual({});
    expect(schema.properties, '留白 schema 零 properties').toEqual({});
  });
});
