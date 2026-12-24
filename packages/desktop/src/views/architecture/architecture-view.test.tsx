import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type {
  ArchiElement,
  ArchiInterfaceAsset,
  ArchiModuleDetail,
  ArchiModulePage,
  SessionPage,
  TurnSummary,
} from '../../types/dto';
import { ArchitectureView } from './architecture-view';

/**
 * `ArchitectureView` 单测：整宽页头（标题 / 刷新）+ 横向分栏（左栏通用 Agent 面板
 * 默认收起为窄条、右栏画布全宽）+ 显式刷新语义零变化（`key` 重挂恰一次
 * `archi_graph`）+ 收起态零会话取数 + 画布零放宽（AC-9）+ 写后不自动刷新（AC-8 /
 * AC-13）。
 *
 * 进程边界 mock：`@tauri-apps/api/core` 的 `invoke`（archi 两命令 + 会话六命令按名
 * 分派）+ 可编程 `Channel`；xyflow / 分栏度量垫片照抄既有先例（环境垫片，非业务
 * mock）。
 */

const { ChannelMock, invokeMock } = vi.hoisted(() => {
  class ChannelMock {
    public onmessage: ((message: unknown) => void) | null = null;
    public static instances: ChannelMock[] = [];
    constructor() {
      ChannelMock.instances.push(this);
    }
  }
  return { ChannelMock, invokeMock: vi.fn() };
});

vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock, Channel: ChannelMock }));

/** 分栏 / xyflow 共用的 ResizeObserver 垫片（可重放观测，尺寸取 offsetWidth）。 */
class ResizeObserverStub {
  private elements: Element[] = [];
  public static instances: ResizeObserverStub[] = [];

  constructor(private readonly callback: ResizeObserverCallback) {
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

  /** 重放全部观测目标（分栏读 `borderBoxSize[0]` 判分支，垫片同步给出报告尺寸）。 */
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
            borderBoxSize: [
              {
                inlineSize: (target as HTMLElement).offsetWidth,
                blockSize: (target as HTMLElement).offsetHeight,
              },
            ],
          }) as unknown as ResizeObserverEntry,
      );
      observer.callback(entries, observer);
    }
  }
}

const nativeOffsetWidth = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'offsetWidth');
const nativeOffsetHeight = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'offsetHeight');
const nativeFontSize = document.documentElement.style.fontSize;

const ROOT = 'C:\\demo\\alpha';
const TS = 1_727_200_000_000;

function element(fqn: string): ArchiElement {
  return {
    fqn,
    kind: 'module',
    api: null,
    path: [],
    summary: null,
    metadata: {},
    modelFile: '.dev-team/architecture/graph/model/01-core.toml',
    modelLine: 2,
    entry: null,
    doc: null,
    mark: 'none',
  };
}

/** 接口资产的「不在盘」八字段（本套件不切公共面，取空态且不改变既有断言）。 */
function interfaceAsset(): ArchiInterfaceAsset {
  return {
    path: '.dev-team/architecture/models/App.md',
    present: false,
    bytes: 0,
    ops: [],
    classes: [],
    types: [],
    reexports: [],
    abstract: '协议未写（i 文件不在盘）',
    reexportedAs: [],
  };
}

/**
 * `archi_module` 应答：`ArchiModuleDetail` 十字段全给。
 *
 * 返回类型标注是**防漂移手段**：`assets` 是必填字段，而 `architecture-node.tsx` 在
 * `ArchitectureNodeViews` 渲染期即求值 `module.detail?.assets.interface`（JSX children
 * 表达式，不是切到分段才求值），缺它抛 `TypeError` 并卸载整树。
 */
function moduleDetailOf(fqn: string): ArchiModuleDetail {
  return {
    element: element(fqn),
    dependsOn: [],
    dependedBy: [],
    children: [],
    doc: null,
    api: { contractPath: null, apiPath: null },
    resolvedEntry: { path: null, absence: 'undeclared', problem: '未声明 `entry`' },
    fileHash: `sha256:${'b'.repeat(64)}`,
    assets: {
      topology: {
        file: '.dev-team/architecture/graph/model/01-core.toml',
        line: 2,
        out: 0,
        in: 0,
      },
      interface: interfaceAsset(),
      doc: {
        path: '.dev-team/architecture/models/App.md',
        present: false,
        bytes: 0,
        lines: 0,
        headings: [],
      },
    },
    reading: '拓扑看 file/line 与出入边、接口看 `assets.interface` 的键名。',
  };
}

/** `archi_module` 页应答（`detail` / `slice` / `rollup` 三段）。 */
function modulePageOf(fqn: string): ArchiModulePage {
  return {
    detail: moduleDetailOf(fqn),
    slice: { elements: [], relations: [] },
    rollup: { outgoing: [], incoming: [] },
  };
}

function turn(turnId: number, status: TurnSummary['status'], sessionId: string): TurnSummary {
  return {
    turnId,
    sessionId,
    status,
    startedAt: TS + turnId,
    finishedAt: status === 'running' ? null : TS + turnId + 900,
    numTurns: status === 'running' ? null : 1,
    costUsd: status === 'running' ? null : 0.1,
    durationMs: status === 'running' ? null : 500,
    error: null,
  };
}

/** `archi_graph` 应答形态切换点（停摆诊断 / 正常图）。 */
let graphDiagnostics: {
  kind: string;
  message: string;
  file: string;
  line: number;
  column: null;
}[] = [];
let sessionPage: SessionPage = { sessions: [], total: 0 };
let sessionDetail: unknown = null;

function callsOf(command: string): Record<string, unknown>[] {
  return invokeMock.mock.calls
    .filter(([name]) => name === command)
    .map(([, params]) => (params ?? {}) as Record<string, unknown>);
}

function countOf(command: string): number {
  return invokeMock.mock.calls.filter(([name]) => name === command).length;
}

function lastChannel(): { onmessage: ((message: unknown) => void) | null } {
  const instance = ChannelMock.instances.at(-1);
  if (!instance) throw new Error('尚未建立流（无 Channel 实例）');
  return instance;
}

beforeEach(() => {
  graphDiagnostics = [];
  sessionPage = { sessions: [], total: 0 };
  sessionDetail = null;
  ChannelMock.instances.length = 0;
  invokeMock.mockReset();
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    if (command === 'archi_graph') {
      return Promise.resolve({
        elements: [element('App'), element('App.Auth')],
        relations: [
          {
            from: 'App.Auth',
            to: 'App',
            description: null,
            mark: 'none',
            reason: null,
            apis: [],
            types: [],
          },
        ],
        diagnostics: graphDiagnostics,
      });
    }
    if (command === 'archi_module') {
      const fqn = typeof params?.element === 'string' ? params.element : '';
      return Promise.resolve(modulePageOf(fqn));
    }
    if (command === 'session_detail') return Promise.resolve(sessionDetail);
    if (command === 'agent_session_transcript') return Promise.resolve([]);
    if (command === 'agent_session_watch') return new Promise<null>(() => {});
    if (command === 'agent_start') {
      return Promise.resolve(turn(1, 'running', 'ses-archi-1'));
    }
    if (command === 'list_archi_chat_sessions') return Promise.resolve(sessionPage);
    return Promise.reject(new Error(`未预期命令: ${command}`));
  });

  ResizeObserverStub.instances = [];
  vi.stubGlobal('ResizeObserver', ResizeObserverStub);
  // jsdom 无 CSS 引擎：`3rem` 收起尺寸需根字号可解析（浏览器默认 16px 口径）
  document.documentElement.style.fontSize = '16px';
  Object.defineProperty(HTMLElement.prototype, 'offsetWidth', {
    configurable: true,
    get: () => 100,
  });
  Object.defineProperty(HTMLElement.prototype, 'offsetHeight', {
    configurable: true,
    get: () => 100,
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
  if (nativeOffsetWidth !== undefined) {
    Object.defineProperty(HTMLElement.prototype, 'offsetWidth', nativeOffsetWidth);
  }
  if (nativeOffsetHeight !== undefined) {
    Object.defineProperty(HTMLElement.prototype, 'offsetHeight', nativeOffsetHeight);
  }
  document.documentElement.style.fontSize = nativeFontSize;
});

/** 挂载并等画布首帧（archi_graph 已发）。 */
async function mountView(root: string | null = ROOT) {
  const rendered = render(<ArchitectureView root={root} />);
  if (root !== null) {
    await waitFor(() => expect(screen.getByTestId('archi-canvas')).toBeTruthy());
  } else {
    await waitFor(() => expect(screen.getByTestId('archi-canvas-empty')).toBeTruthy());
  }
  await act(async () => {});
  return rendered;
}

/**
 * 左栏面板的分栏元素：骨架自身即 `ResizablePanel`（默认收起 → 以窄条 / 头区动作
 * 任一在场锚点定位；`data-testid` 由分栏库占用，故经 `resizable-panel` 槽位上溯）。
 */
function chatPanelRoot(): HTMLElement {
  const anchor =
    screen.queryByTestId('archi-chat-actions') ?? screen.getByTestId('archi-chat-rail');
  return anchor.closest<HTMLElement>('[data-slot="resizable-panel"]')!;
}

/** 点窄条展开入口进入展开体（面板骨架自持折叠态，默认收起）。 */
async function expandChatPanel(): Promise<void> {
  await act(async () => {
    fireEvent.click(screen.getByTestId('archi-chat-expand'));
  });
}

describe('ArchitectureView：页头与分栏结构', () => {
  it('页头两件（标题 → 刷新）在分栏之上，分栏下左栏面板 / 右栏画布', async () => {
    await mountView();

    const title = screen.getByText('架构');
    const refresh = screen.getByTestId('archi-refresh');
    const group = document.querySelector('[data-slot="resizable-panel-group"]');
    expect(group, '分栏组在场').not.toBeNull();

    // 可观察次序：标题 → 刷新，且两者均位于分栏之前
    expect(
      (title.compareDocumentPosition(refresh) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0,
      '刷新位于标题之后',
    ).toBe(true);
    expect(
      (refresh.compareDocumentPosition(group as Node) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0,
      '页头整宽留在分栏之上',
    ).toBe(true);

    const panel = chatPanelRoot();
    expect(panel.closest('[data-slot="resizable-panel"]'), '左栏为面板').not.toBeNull();
    const canvasPanel = screen.getByTestId('archi-canvas').closest('[data-slot="resizable-panel"]');
    expect(canvasPanel, '右栏为画布').not.toBeNull();
    expect(panel, '左右两栏为不同分栏面板').not.toBe(canvasPanel);
  });
});

describe('ArchitectureView：默认收起与展开', () => {
  it('首拍即窄条（展开体缺席），窄条展开入口进入展开体', async () => {
    await mountView();
    ResizeObserverStub.flush();
    await act(async () => {});

    expect(screen.getByTestId('archi-chat-rail')).toBeTruthy();
    expect(screen.getByTestId('archi-chat-expand')).toBeTruthy();
    expect(screen.queryByTestId('archi-chat-actions'), '收起后展开体不在场').toBeNull();
    expect(screen.queryByTestId('archi-chat-prompt')).toBeNull();

    await expandChatPanel();
    expect(screen.getByTestId('archi-chat-actions')).toBeTruthy();
    expect(screen.getByTestId('archi-chat-prompt')).toBeTruthy();
    expect(screen.queryByTestId('archi-chat-rail')).toBeNull();
  });

  it('头区「收起Agent」两拍互逆：收起 → 窄条；再展开 → 展开体（自持折叠态）', async () => {
    await mountView();
    await expandChatPanel();

    await act(async () => {
      fireEvent.click(screen.getByTestId('archi-chat-collapse'));
    });
    expect(screen.getByTestId('archi-chat-rail')).toBeTruthy();
    expect(screen.queryByTestId('archi-chat-actions')).toBeNull();

    await expandChatPanel();
    expect(screen.getByTestId('archi-chat-session')).toBeTruthy();
    expect(screen.queryByTestId('archi-chat-rail')).toBeNull();
  });
});

describe('ArchitectureView：会话取数与刷新语义', () => {
  it('收起态零会话取数：唯一启动 invoke 为 archi_graph；展开面板不开历史亦零清单 invoke', async () => {
    await mountView();

    expect(countOf('archi_graph'), '画布启动取数').toBe(1);
    for (const command of [
      'list_archi_chat_sessions',
      'session_detail',
      'agent_session_transcript',
      'agent_session_watch',
    ]) {
      expect(countOf(command), `收起态 ${command} 零调用`).toBe(0);
    }

    await expandChatPanel();
    for (const command of [
      'list_archi_chat_sessions',
      'session_detail',
      'agent_session_transcript',
      'agent_session_watch',
      'agent_start',
    ]) {
      expect(countOf(command), `展开但不开历史 → ${command} 仍零调用`).toBe(0);
    }
  });

  it('点刷新 → archi_graph 以同 root 重发恰一次；面板展开 / 收起不触发 archi_graph', async () => {
    await mountView();
    expect(countOf('archi_graph')).toBe(1);

    await act(async () => {
      fireEvent.click(screen.getByTestId('archi-refresh'));
    });
    await waitFor(() => expect(countOf('archi_graph')).toBe(2));
    expect(callsOf('archi_graph')[1]).toEqual({ root: ROOT });

    await expandChatPanel();
    await act(async () => {
      fireEvent.click(screen.getByTestId('archi-chat-collapse'));
    });
    expect(countOf('archi_graph'), '面板折叠切换不触发画布重取').toBe(2);
  });
});

describe('ArchitectureView：画布零放宽（AC-9）', () => {
  it('写后不自动刷新：面板侧发送并收口后 archi_graph 零重发，假计时器 120s 亦零新增', async () => {
    await mountView();
    await expandChatPanel();

    fireEvent.change(screen.getByTestId('archi-chat-prompt'), {
      target: { value: '把 Auth 的摘要改一下' },
    });
    await act(async () => {
      fireEvent.click(screen.getByTestId('archi-chat-send'));
    });
    await act(async () => {});
    await waitFor(() => expect(countOf('agent_start')).toBe(1));

    // 收口信封：画布不因此重取（零 watch 零轮询，刷新只由按钮驱动）
    await act(async () => {
      lastChannel().onmessage?.({ ipc: 'record', record: turn(1, 'completed', 'ses-archi-1') });
    });
    await act(async () => {});
    expect(countOf('archi_graph'), '收口后画布零重发').toBe(1);

    vi.useFakeTimers();
    try {
      await act(async () => {
        vi.advanceTimersByTime(120_000);
      });
      expect(countOf('archi_graph'), '假计时器推进下零新增').toBe(1);
      expect(countOf('agent_session_watch'), '会话面无轮询').toBeLessThanOrEqual(1);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('ArchitectureView：假计时器零取数', () => {
  it('挂载后推进 120s：画布与会话双面零新增（零 watch 零轮询）', async () => {
    await mountView();
    const graphBefore = countOf('archi_graph');

    vi.useFakeTimers();
    try {
      await act(async () => {
        vi.advanceTimersByTime(120_000);
      });
      expect(countOf('archi_graph'), '画布零轮询').toBe(graphBefore);
      for (const command of [
        'list_archi_chat_sessions',
        'session_detail',
        'agent_session_transcript',
        'agent_session_watch',
      ]) {
        expect(countOf(command), `会话面 ${command} 零轮询`).toBe(0);
      }
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('ArchitectureView：root / 停摆诊断', () => {
  it('root = null → 零 invoke + 画布空态，面板仍可展开不白屏', async () => {
    await mountView(null);

    expect(countOf('archi_graph')).toBe(0);
    expect(screen.getByTestId('archi-canvas-empty')).toBeTruthy();
    expect(screen.getByTestId('archi-chat-rail')).toBeTruthy();

    await expandChatPanel();
    expect(chatPanelRoot()).toBeTruthy();
    expect(screen.getByTestId('archi-chat-prompt')).toBeTruthy();
  });

  it('archi_graph 返回诊断 → 画布停摆面板呈 file:line 清单；刷新后从正常切到停摆', async () => {
    await mountView();
    expect(screen.queryByTestId('archi-error-panel')).toBeNull();

    graphDiagnostics = [
      {
        kind: 'missingField',
        message: '缺少必填字段 kind',
        file: '.dev-team/architecture/graph/model/02-bad.toml',
        line: 7,
        column: null,
      },
    ];
    await act(async () => {
      fireEvent.click(screen.getByTestId('archi-refresh'));
    });
    await waitFor(() => expect(screen.getByTestId('archi-error-panel')).toBeTruthy());
    const rows = screen.getAllByTestId('archi-error-row');
    expect(rows).toHaveLength(1);
    expect(rows[0].textContent).toContain('.dev-team/architecture/graph/model/02-bad.toml:7');
    expect(rows[0].textContent).toContain('missingField');
    expect(
      screen.getByTestId('archi-canvas').querySelector('[data-testid="archi-drawer"]'),
      '停摆态零图数据（抽屉 / 节点全缺席）',
    ).toBeNull();
  });
});

// ---------------------------------------------------------------------------
// 本变更：三键 `archi_api_check` 夹具 + `ArchiApiRef` 两字段夹具 + 旧字段零命中
// ---------------------------------------------------------------------------

/** `archi_api_check` 三键 DTO 夹具（old mismatched / missing 离场）。 */
function apiCheckFixture(overrides: { unformatted?: string[]; orphaned?: string[] } = {}) {
  return {
    meta: { toolVersion: '0.8.9', commonDigest: `sha256:${'c'.repeat(64)}` },
    unformatted: overrides.unformatted ?? [],
    orphaned: overrides.orphaned ?? [],
  };
}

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

/** 右栏「文档」分段的文件页签名清单（两条路径各自独立出页签）。 */
function docTabs(): string[] {
  const viewer = document.querySelector<HTMLElement>(
    '[data-slot="tabs"][data-orientation="vertical"]',
  );
  if (viewer === null) return [];
  return within(viewer)
    .queryAllByRole('tab')
    .map((tab) => tab.textContent ?? '');
}

/** 在既有分发臂上补 `archi_api_check` / `read_file` / 自定 `archi_module` 的覆盖实现。 */
function extendInvoke(
  overrides: {
    check?: ReturnType<typeof apiCheckFixture>;
    detailApi?: { contractPath: string | null; apiPath: string | null };
  } = {},
): void {
  const base = invokeMock.getMockImplementation();
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    if (command === 'archi_api_check') {
      return Promise.resolve(overrides.check ?? apiCheckFixture());
    }
    if (command === 'read_file') return Promise.resolve(fileSlice('// 内容\n'));
    if (command === 'archi_module' && overrides.detailApi !== undefined) {
      const fqn = typeof params?.element === 'string' ? params.element : '';
      return Promise.resolve({
        ...modulePageOf(fqn),
        detail: { ...moduleDetailOf(fqn), api: overrides.detailApi },
      });
    }
    return base?.(command, params);
  });
}

/** 切到左栏「契约」分段（契约面板挂载即取 `archi_api_check`）。 */
async function switchToContract(): Promise<void> {
  await waitFor(() => expect(screen.getByTestId('archi-tree-mode')).toBeTruthy());
  fireEvent.click(within(screen.getByTestId('archi-tree-mode')).getByRole('tab', { name: '契约' }));
  await waitFor(() => expect(screen.getByTestId('archi-contract-panel')).toBeTruthy());
}

describe('ArchitectureView：三键 archi_api_check 夹具与 ArchiApiRef 两字段', () => {
  it('archi_api_check 三键（空数组）夹具应被契约面板消费且零旧列', async () => {
    extendInvoke({ check: apiCheckFixture() });
    await mountView();
    await switchToContract();

    await waitFor(() =>
      expect(screen.getByTestId('archi-contract-status').textContent).toContain(
        '协议格式已对齐，判据 0 条',
      ),
    );
    expect(callsOf('archi_api_check')[0]).toEqual({ root: ROOT });
    const fixture = apiCheckFixture();
    expect(Object.keys(fixture)).toEqual(['meta', 'unformatted', 'orphaned']);
    const artifactsAxis = screen.getByTestId('archi-contract-axis-artifacts');
    expect(within(artifactsAxis).queryAllByTestId('archi-contract-item')).toHaveLength(0);
    const text = document.body.textContent ?? '';
    expect(text).not.toContain('mismatched');
    expect(text).not.toContain('missing');
  });

  it('archi_api_check 三键（非空数组）夹具应被契约面板按两列消费', async () => {
    extendInvoke({
      check: apiCheckFixture({ unformatted: ['src/mod/lib.i.rs'], orphaned: ['src/old/x.i.ts'] }),
    });
    await mountView();
    await switchToContract();

    const axis = screen.getByTestId('archi-contract-axis-artifacts');
    await waitFor(() =>
      expect(within(axis).queryAllByTestId('archi-contract-item')).toHaveLength(2),
    );
    expect(axis.textContent).toContain('未刷格式 1');
    expect(axis.textContent).toContain('孤儿 1');
    expect(axis.textContent).toContain('src/mod/lib.i.rs');
    expect(axis.textContent).toContain('src/old/x.i.ts');
  });

  it('ArchiApiRef 两字段夹具应被右栏「文档」分段消费为两枚路径页签', async () => {
    extendInvoke({
      detailApi: {
        contractPath: '.dev-team/architecture/models/App.md',
        apiPath: 'src/app/lib.i.rs',
      },
    });
    await mountView();

    await waitFor(() =>
      expect(callsOf('archi_module').some((payload) => payload.element === 'App')).toBe(true),
    );
    await waitFor(() => expect(docTabs()).toEqual(['文档', '协议']));
  });

  it('旧字段零命中：夹具形状与源码零 categories / schemaPath / generatedPath / api.status', async () => {
    await mountView();
    const detail = moduleDetailOf('App');
    expect(Object.keys(detail.api)).toEqual(['contractPath', 'apiPath']);
    expect(Object.keys(detail.assets.interface)).not.toContain('categories');
    expect(Object.keys(detail.assets.interface)).not.toContain('generatedPath');

    const legacy = ['categories', 'schemaPath', 'generatedPath', 'mismatched', 'api.status'];
    for (const relative of [
      'src/views/architecture/architecture-view.tsx',
      'src/views/architecture/components/architecture-panel.tsx',
      'src/views/architecture/components/model-info.tsx',
      'src/views/architecture/components/dashboard/architecture-node.tsx',
      'src/views/architecture/components/dashboard/api-panel.tsx',
    ]) {
      const source = readFileSync(resolve(process.cwd(), relative), 'utf8');
      for (const field of legacy) {
        expect(source.includes(field), `${relative} 零 ${field}`).toBe(false);
      }
    }
    const contractSource = readFileSync(
      resolve(process.cwd(), 'src/views/architecture/components/dashboard/contract-panel.tsx'),
      'utf8',
    );
    for (const field of ['schemaPath', 'generatedPath', 'mismatched', 'api.status']) {
      expect(contractSource.includes(field), `contract-panel.tsx 零 ${field}`).toBe(false);
    }

    const text = document.body.textContent ?? '';
    for (const field of legacy) {
      expect(text.includes(field), `渲染输出零 ${field}`).toBe(false);
    }
  });
});
