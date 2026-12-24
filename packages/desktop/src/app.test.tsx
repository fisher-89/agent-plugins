import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { HashRouter } from 'react-router';
import { toast } from 'sonner';
import { beforeEach, describe, expect, expectTypeOf, it, vi } from 'vite-plus/test';

import App from './app';
import type {
  ChangeDetail,
  ChangeList,
  ModelInfo,
  RecordEnvelope,
  WorkspaceRecord,
} from './types/dto';
import type {
  ArchiElement,
  ArchiInterfaceAsset,
  ArchiModuleDetail,
  CodeStatsReport,
  Notification,
  UpdateInfo,
  WorkspaceConfigReport,
} from './types/generated/bindings';

const { ChannelMock, getVersionMock, invokeMock, openMock } = vi.hoisted(() => {
  // 与真实 `Channel` 同构的最小替身（原型 accessor + 私有字段）：壳态的收件箱
  // 订阅会 `new Channel<Notification>()`，本文件不投递消息，只需构造不炸。
  class ChannelMock {
    public static instances: ChannelMock[] = [];
    #onmessage: ((event: unknown) => void) | null = () => {};
    constructor() {
      ChannelMock.instances.push(this);
    }
    public get onmessage(): ((event: unknown) => void) | null {
      return this.#onmessage;
    }
    public set onmessage(handler: ((event: unknown) => void) | null) {
      this.#onmessage = handler;
    }
    public deliver(event: unknown): void {
      if (typeof this.#onmessage === 'function') this.#onmessage(event);
    }
  }

  return {
    ChannelMock,
    getVersionMock: vi.fn(),
    invokeMock: vi.fn(),
    openMock: vi.fn(),
  };
});

vi.mock('@tauri-apps/api/app', () => ({ getVersion: getVersionMock }));
vi.mock('@tauri-apps/api/core', () => ({ Channel: ChannelMock, invoke: invokeMock }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: openMock }));
// updater 数据面经 Rust 三命令（update_check / update_download / update_install）
// 走 invokeMock 路由；启动检查判据为 `mode === 'prod'`（IPC `app_environment`
// 单源）——默认 dev fixture 跳过启动检查，需检查路径的用例经
// `environmentMode = 'prod'` + `updateInfo` fixture 切换
// 保留 HashRouter 实现、仅观测 props：锁定「路由更新同步提交」修复点
vi.mock(import('react-router'), async (importOriginal) => {
  const actual = await importOriginal();
  return { ...actual, HashRouter: vi.fn(actual.HashRouter) };
});

// ---------------------------------------------------------------------------
// fixture：workspace 清单为默认序（canonical root 升序），FIRST 即默认序第一名
// ---------------------------------------------------------------------------

const FIRST: WorkspaceRecord = {
  root: 'C:\\demo\\alpha',
  name: 'alpha',
  addedAt: 1,
};
const SECOND: WorkspaceRecord = {
  root: 'C:\\demo\\beta',
  name: 'beta',
  addedAt: 1,
};

/** change 身份锚（uuid 形态）——URL 段 / 取数键恒该值，'add-feature' 恒展示面。 */
const CHANGE_ID = '0199a2f0-3001-7e45-8a9b-000000003001';

const fakeList: ChangeList = {
  active: [
    {
      id: CHANGE_ID,
      name: 'add-feature',
      title: 'add-feature',
      source: 'active',
      status: 'active',
      activePhase: null,
      created: '2026-10-01',
      archivedAt: null,
    },
  ],
  archiveGroups: [],
};

const fakeDetail: ChangeDetail = {
  id: CHANGE_ID,
  name: 'add-feature',
  title: 'add-feature',
  source: 'active',
  status: 'active',
  created: null,
  pipeline: [],
  activePhase: null,
  runs: [],
  artifacts: [],
  worktree: null,
  execRoot: null,
};

// db 查看域 fixture：DbInspectorView 挂载即 invoke("db_models")，mock 必须回
// 数组形态（null 会使 hook state.models 置 null 而崩）；db_records 回分页信封
// （records 按 offset/limit 切页 + total = 库存全量计数）
const DB_MODELS: ModelInfo[] = [
  { name: 'workspace', count: 2 },
  { name: 'agent_run', count: 1 },
  { name: 'agent_event', count: 0 },
];
const DB_RECORDS: RecordEnvelope[] = [
  { key: 'C:\\demo\\alpha', value: { root: 'C:\\demo\\alpha', name: 'alpha', addedAt: 1 } },
  { key: 1, value: { id: 1, prompt: '你好', status: 'completed' } },
  { key: { runId: 1, seq: 0 }, value: { eventKey: '0x1', runId: 1, event: { seq: 0 } } },
];

// 基础信息域 fixture：InfoView 挂载即以 (root, depth=5) invoke("code_stats")，
// 三面 DTO（totals.files > 0 → 非空态），树面顶层节点默认展开在 DOM
const CODE_STATS: CodeStatsReport = {
  totals: { files: 12, code: 340, comments: 40, blanks: 20 },
  languages: [
    { name: 'Rust', files: 6, code: 220, comments: 30, blanks: 10, share: 64.7 },
    { name: 'TypeScript', files: 6, code: 120, comments: 10, blanks: 10, share: 35.3 },
  ],
  tree: [
    {
      kind: 'dir',
      node: {
        name: 'src',
        path: 'src',
        files: 9,
        code: 300,
        comments: 35,
        blanks: 18,
        children: [],
      },
    },
  ],
};

// 配置域 fixture：ConfigView 挂载即 invoke("workspace_config")，camelCase 信封
// （config + diagnostics）；context 归属 root 由 configReportFor 注入（切换
// 用例区分新旧根数据）
const WORKSPACE_CONFIG: WorkspaceConfigReport = {
  config: {
    $schema: null,
    schema: 'spec-driven',
    context: null,
    rules: { proposal: ['提案规则'], tasks: null },
    staticAnalysis: 'clippy',
    projects: [{ root: 'packages/desktop', language: null, dependsOn: null, install: null }],
    tests: [
      {
        root: 'packages/desktop',
        framework: 'vite-plus',
        cwd: 'packages/desktop',
        config: null,
        includes: null,
        excludes: null,
        coverage: { lines: 80, branches: 70, functions: 75 },
        mutation: { cwd: null, score: 70, ignorePatterns: null },
      },
    ],
    writeProtection: null,
    extra: [],
  },
  diagnostics: [
    {
      kind: 'defaultApplied',
      path: 'tests[0].coverage.lines',
      message: '覆盖率阈值 lines 未设置，使用默认值 80。',
    },
  ],
};

/** 配置报告 fixture 深拷贝（防用例间引用残留），context 承载归属 root。 */
function configReportFor(root: string): WorkspaceConfigReport {
  const report = JSON.parse(JSON.stringify(WORKSPACE_CONFIG)) as WorkspaceConfigReport;
  report.config.context = root;
  return report;
}

// ---------------------------------------------------------------------------
// 进程边界 Mock：IPC 按命令名分发；文件夹对话框按用例 resolve / reject / cancel；
// 版本号固定 resolve。sonner <Toaster /> 不 mock：App 根真实挂载，toast 断言走
// DOM 文案 + waitFor。sonner toast 状态为模块级单例、跨用例存活，beforeEach
// 统一 dismiss 防残留。
// ---------------------------------------------------------------------------

let remaining: WorkspaceRecord[];
let addBehavior: 'ok' | 'reject' = 'ok';
let addRecord: WorkspaceRecord | null = null;
let listReject: string | null = null;
let configReject: string | null = null;
let configPending = false;
/// 架构页取数失败注入位（`archi_graph` reject 形态）
let archiReject: string | null = null;
/// 收件箱订阅失败注入位（`notification_subscribe` reject 形态）
let subscribeReject: string | null = null;
/// 收件箱首屏 fixture（`notification_list` 返回体；抽屉打开时拉取）
let inboxItems: Notification[] = [];

/** 架构图 fixture（两元素零关系零诊断；`archi_graph` / `archi_module` 共用）。 */
const ARCHI_ELEMENTS = [
  {
    fqn: 'App',
    kind: 'package' as const,
    api: null,
    path: [],
    summary: null,
    metadata: {},
    modelFile: '.dev-team/architecture/graph/model/01-core.toml',
    modelLine: 2,
    entry: null,
    doc: null,
    mark: 'none' as const,
  },
  {
    fqn: 'App.Auth',
    kind: 'composite' as const,
    api: 'none',
    path: ['./src/auth/'],
    summary: '认证域',
    metadata: {},
    modelFile: '.dev-team/architecture/graph/model/01-core.toml',
    modelLine: 6,
    entry: null,
    doc: null,
    mark: 'none' as const,
  },
];

/** 接口资产的「不在盘」九字段（本套件不切公共面，取空态；`categories` 随协议面退役）。 */
function interfaceAsset(): ArchiInterfaceAsset {
  return {
    path: 'src/auth/src/lib.i.rs',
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
 * `ArchitectureNodeViews` 渲染期即求值 `module.detail?.assets.interface`，缺它抛
 * `TypeError` 使整树卸载（`body` 空 `<div />`）。
 */
function moduleDetailOf(fqn: string): ArchiModuleDetail {
  return {
    element: { ...ARCHI_ELEMENTS[0], fqn },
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

// 构建模式单源（IPC `app_environment`）：默认 dev fixture（徽标在场、更新检查
// 不发起）；需检查路径的用例切 'prod'；另备 reject / pending / null / 非法载荷
// 四档表达「未就绪 / 取数失败 / 载荷不合法」。
const DEV_DATA_ROOT = 'C:\\u\\.dev-team\\dev';
const PROD_DATA_ROOT = 'C:\\u\\.dev-team';
const DEV_ENVIRONMENT = { mode: 'dev', dataRoot: DEV_DATA_ROOT, source: 'dev-default' };
const PROD_ENVIRONMENT = { mode: 'prod', dataRoot: PROD_DATA_ROOT, source: 'prod' };
let environmentMode: 'dev' | 'prod' | 'reject' | 'pending' | 'null' | 'invalid' = 'dev';
/** update_check 的发现结果（null = 无更新）与失败注入。 */
let updateInfo: UpdateInfo | null = null;
let updateCheckReject: string | null = null;
/** update_download 是否挂起（进度用例维持 downloading 形态）。 */
let holdDownload = false;

function mockIpc() {
  ChannelMock.instances = [];
  remaining = [FIRST, SECOND];
  addBehavior = 'ok';
  addRecord = null;
  listReject = null;
  configReject = null;
  configPending = false;
  archiReject = null;
  subscribeReject = null;
  inboxItems = [];
  environmentMode = 'dev';
  updateInfo = null;
  updateCheckReject = null;
  holdDownload = false;
  invokeMock.mockImplementation(
    (command: string, params?: { root?: string; id?: string; offset?: number; limit?: number }) => {
      // 构建模式单源（壳层挂载一次）：dev / prod fixture 与 reject / pending /
      // null / 非法载荷四档（后四档落入「mode 未知」路径）
      if (command === 'app_environment') {
        if (environmentMode === 'reject') return Promise.reject(new Error('IPC 不可用'));
        if (environmentMode === 'pending') return new Promise<unknown>(() => {});
        if (environmentMode === 'null') return Promise.resolve(null);
        if (environmentMode === 'invalid') {
          return Promise.resolve({ mode: 'other', dataRoot: 5 });
        }
        return Promise.resolve(
          environmentMode === 'prod' ? { ...PROD_ENVIRONMENT } : { ...DEV_ENVIRONMENT },
        );
      }
      // 更新三命令（Rust 侧数据面）：启动 / 主动检查经 update_check；下载可挂起
      // 以观测进度；安装 resolve（Windows 真机上命令永不 resolve，此处只观测
      // 调用面）
      if (command === 'update_check') {
        if (updateCheckReject !== null) return Promise.reject(new Error(updateCheckReject));
        return Promise.resolve(updateInfo === null ? null : { ...updateInfo });
      }
      if (command === 'update_download') {
        return holdDownload ? new Promise<unknown>(() => {}) : Promise.resolve(null);
      }
      if (command === 'update_install') {
        return Promise.resolve(null);
      }
      if (command === 'list_workspaces') {
        if (listReject !== null) return Promise.reject(new Error(listReject));
        return Promise.resolve([...remaining]);
      }
      // 移除面（选择器 UI 已不含移除入口——保留命令桩：导航 / 欢迎态用例的
      // 「零 remove 命令」负断言仍在场）
      if (command === 'remove_workspace') {
        remaining = remaining.filter((r) => r.root !== params?.root);
        return Promise.resolve(true);
      }
      if (command === 'add_workspace') {
        if (addBehavior === 'reject') {
          return Promise.reject(new Error('canonicalize: 入库失败'));
        }
        const rec: WorkspaceRecord = addRecord ?? {
          root: params?.root ?? '',
          name: 'picked',
          addedAt: 1,
        };
        // 对齐后端：库存按默认序（canonical root 升序）返回，新记录未必居首
        remaining = [...remaining.filter((r) => r.root !== rec.root), rec].sort((a, b) =>
          a.root < b.root ? -1 : a.root > b.root ? 1 : 0,
        );
        return Promise.resolve(rec);
      }
      if (command === 'list_changes') {
        return Promise.resolve(fakeList);
      }
      if (command === 'get_change_detail') {
        // 统一视图信封（detail ∪ activeRun——unify-run-state-persistence 线面）
        return Promise.resolve({ detail: fakeDetail, activeRun: null });
      }
      if (command === 'db_models') {
        return Promise.resolve(DB_MODELS.map((model) => ({ ...model })));
      }
      if (command === 'db_records') {
        const offset = params?.offset ?? 0;
        const limit = params?.limit ?? 50;
        const records = DB_RECORDS.slice(offset, offset + limit).map((e) => ({ ...e }));
        return Promise.resolve({ records, total: DB_RECORDS.length });
      }
      if (command === 'agent_sessions') {
        return Promise.resolve({ sessions: [], total: 0 });
      }
      if (command === 'agent_session_transcript') {
        return Promise.resolve([]);
      }
      // agent 选择器挂载取数（useAgentOptions 发起 list_agent_instances）：同回
      // 数组形态（null 会使实例清单置 null 而崩），页面切页断言不涉及其内容
      if (command === 'list_agent_instances') {
        return Promise.resolve([]);
      }
      // 基础信息页挂载取数（useCodeStats 挂载发起 code_stats）：回三面 DTO，
      // fixture 深拷贝防用例间引用残留
      if (command === 'code_stats') {
        return Promise.resolve(JSON.parse(JSON.stringify(CODE_STATS)) as CodeStatsReport);
      }
      // 配置页挂载取数（useWorkspaceConfig 挂载发起 workspace_config）：
      // resolve（context 归属 root）/ reject / 手动 pending 三态控制
      if (command === 'workspace_config') {
        if (configReject !== null) return Promise.reject(new Error(configReject));
        if (configPending) return new Promise<WorkspaceConfigReport>(() => {});
        return Promise.resolve(configReportFor(params?.root ?? ''));
      }
      // 架构页挂载取数（useArchiGraph 挂载发起 archi_graph）：正确形态回健康图；
      // reject 形态由 archiReject 控制（错误态用例）
      if (command === 'archi_graph') {
        if (archiReject !== null) return Promise.reject(new Error(archiReject));
        return Promise.resolve({ elements: [...ARCHI_ELEMENTS], relations: [], diagnostics: [] });
      }
      // 收件箱订阅（壳态壳层固定挂载一次）：初值未读 0；reject 形态由
      // subscribeReject 控制（订阅失败静默用例）
      if (command === 'notification_subscribe') {
        if (subscribeReject !== null) return Promise.reject(new Error(subscribeReject));
        return Promise.resolve(0);
      }
      // 收件箱首屏（抽屉打开时拉一次）：fixture 深拷贝防用例间引用残留
      if (command === 'notification_list') {
        return Promise.resolve({
          items: inboxItems.map((item) => ({ ...item })),
          total: inboxItems.length,
        });
      }
      // 收件箱写命令（单条 / 全部已读）：返回剩余未读（本文件只观测调用面）
      if (command === 'notification_mark_read' || command === 'notification_mark_all_read') {
        return Promise.resolve(0);
      }
      if (command === 'archi_module') {
        return Promise.resolve(moduleDetailOf(ARCHI_ELEMENTS[0].fqn));
      }
      return Promise.resolve(null);
    },
  );
}

// ---------------------------------------------------------------------------
// 装置
// ---------------------------------------------------------------------------

/** mock.calls 中某命令的调用次数。 */
function countOf(command: string): number {
  return invokeMock.mock.calls.filter(([name]) => name === command).length;
}

/**
 * 除壳层固有取数外的命令序列（环境取数次数单列断言）。
 *
 * `notification_subscribe` 属壳层固有挂载面（壳态下铃铛订阅一次，与 root 无关），
 * `update_check` 属 prod 壳层固有启动检查（dev 零调用），与 `app_environment`
 * 同口径从业务序列里滤掉；各自次数由 `countOf` 单列。
 */
function commandsExceptEnvironment(): string[] {
  return invokeMock.mock.calls
    .map(([name]) => name as string)
    .filter(
      (name) =>
        name !== 'app_environment' && name !== 'notification_subscribe' && name !== 'update_check',
    );
}

/** mock.calls 中某命令最近一次的入参对象（无调用即报错）。 */
function lastParamsOf(command: string): Record<string, unknown> {
  const calls = invokeMock.mock.calls.filter(([name]) => name === command);
  if (calls.length === 0) throw new Error(`命令 ${command} 无调用记录`);
  return calls.at(-1)?.[1] as Record<string, unknown>;
}

/** workspace 选择器 trigger（DropdownMenuTrigger 收敛到 data-slot）。 */
function workspaceTrigger(): HTMLElement {
  const trigger = document.querySelector<HTMLElement>('[data-slot="dropdown-menu-trigger"]');
  if (!trigger) throw new Error('workspace 选择器 trigger 不存在');
  return trigger;
}

/** 打开 workspace 选择器：base-ui Menu 以 mousedown 打开、开启动作为 frame
 * 异步执行，以菜单组标签「工作区」出现收敛最终态。 */
async function openWorkspaceMenu(): Promise<void> {
  fireEvent.mouseDown(workspaceTrigger());
  await screen.findByText('工作区');
}

/** 有记录启动：等待自动恢复第一名进入列表视图（列表已渲染）。 */
async function restored() {
  render(<App />);
  await waitFor(() =>
    expect(invokeMock).toHaveBeenCalledWith('list_changes', { root: FIRST.root }),
  );
  await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));
}

function fakeUpdateInfo(version = '0.2.0'): UpdateInfo {
  return { version, body: '修复若干问题' };
}

// 流程图区（建档详情，status 在场）挂载 ReactFlow：jsdom 缺口垫片（环境 stub
// 而非业务 mock）——进入详情视图的用例全局兜底（xyflow 边标签度量另需
// SVGGraphicsElement.getBBox 零包围盒垫片）
class ResizeObserverStub {
  public observe = vi.fn();
  public unobserve = vi.fn();
  public disconnect = vi.fn();
}

beforeEach(() => {
  vi.stubGlobal('ResizeObserver', ResizeObserverStub);
  const svgPrototype = globalThis.SVGElement?.prototype as unknown as
    | Record<string, unknown>
    | undefined;
  if (svgPrototype !== undefined && typeof svgPrototype.getBBox !== 'function') {
    svgPrototype.getBBox = () => ({ x: 0, y: 0, width: 0, height: 0 });
  }
});

describe('App：启动恢复、欢迎屏清单与视图状态（AC-9）', () => {
  beforeEach(() => {
    // 路由化后 App 自含 HashRouter（design D6）：jsdom location 跨用例存活，
    // 上一用例残留的 hash 会改变下一用例启动路由初态，先重置
    window.location.hash = '';
    getVersionMock.mockReset();
    invokeMock.mockReset();
    openMock.mockReset();
    // useUpdater 挂载拉取版本号：走独立 mock，不混入 invoke 调用序列断言
    getVersionMock.mockResolvedValue('0.1.0');
    toast.dismiss(); // sonner 模块级 toast 状态跨用例存活：清残留
    mockIpc();
  });

  it('list_workspaces 返回空清单启动：呈现欢迎屏空态与「添加新文件夹」入口，不进入列表视图', async () => {
    remaining = [];
    render(<App />);

    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));

    expect(screen.getByText(/还没有记录/) !== null).toBe(true);
    expect(screen.getByText(/添加一个项目根目录开始浏览/) !== null).toBe(true);
    expect(screen.queryByRole('button', { name: '刷新' })).toBeNull();
    // 除挂载自动 load 与壳层环境取数外无任何取数
    expect(commandsExceptEnvironment().every((name) => name === 'list_workspaces')).toBe(true);
    expect(countOf('app_environment')).toBe(1);
  });

  it('HashRouter 显式关闭 transition：流式 sync 更新不再饿死导航', async () => {
    await restored();
    expect(vi.mocked(HashRouter).mock.calls.some(([props]) => props.useTransitions === false)).toBe(
      true,
    );
  });

  it('欢迎屏加载中：挂载取数未返回时呈现「加载中…」，清单返回后消失', async () => {
    let resolveLoad: (records: WorkspaceRecord[]) => void = () => {};
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_workspaces') {
        return new Promise<WorkspaceRecord[]>((resolve) => {
          resolveLoad = resolve;
        });
      }
      return Promise.resolve(null);
    });
    render(<App />);

    await waitFor(() => expect(screen.getByText('加载中…') !== null).toBe(true));
    await act(async () => {
      resolveLoad([]);
    });
    await waitFor(() => expect(screen.queryByText('加载中…')).toBeNull());
    // 加载结束仍未有根：停留欢迎屏空态
    expect(screen.getByText('添加新文件夹') !== null).toBe(true);
  });

  it('有记录启动：自动恢复默认序第一名为当前根并进入列表视图（无任何 workspace 动作命令）', async () => {
    await restored();

    expect(screen.getByText(/进行中/) !== null).toBe(true);
    // 恢复为纯查询链：挂载取数 → 以默认序第一名取 change 列表，无动作命令
    expect(commandsExceptEnvironment()).toEqual(['list_workspaces', 'list_changes']);
    expect(countOf('app_environment')).toBe(1);
  });

  it('恢复进入列表后：列表项点击进入详情视图（hash 落 #/changes/<fixture id>），返回列表后「刷新」重发 list_changes', async () => {
    await restored();

    fireEvent.click(screen.getByText('add-feature'));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('get_change_detail', {
        root: FIRST.root,
        id: CHANGE_ID,
      }),
    );
    // 路由段 id 化：URL 段为 change id（非展示名）；详情标题取 detail.name
    expect(window.location.hash).toBe(`#/changes/${CHANGE_ID}`);
    expect(window.location.hash).not.toBe('#/changes/add-feature');
    expect(screen.getByRole('heading', { name: 'add-feature' }) !== null).toBe(true);

    // 刷新按钮随 header 瘦身迁入清单页头部（图标钮 aria-label=刷新）：详情视图内不在场，返回列表后可操作
    expect(screen.queryByRole('button', { name: '刷新' })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: '返回列表' }));
    await waitFor(() => expect(screen.getByRole('button', { name: '刷新' }) !== null).toBe(true));

    const before = invokeMock.mock.calls.filter(([name]) => name === 'list_changes').length;
    fireEvent.click(screen.getByRole('button', { name: '刷新' }));
    await waitFor(() => {
      const after = invokeMock.mock.calls.filter(([name]) => name === 'list_changes').length;
      expect(after).toBe(before + 1);
    });
  });

  it('添加对话框取消（返回 null）：不调用 add_workspace、停留欢迎屏', async () => {
    remaining = [];
    render(<App />);
    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));

    openMock.mockResolvedValue(null);
    fireEvent.click(screen.getByText('添加新文件夹'));

    await waitFor(() => expect(openMock).toHaveBeenCalled());
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(commandsExceptEnvironment().every((name) => name === 'list_workspaces')).toBe(true);
    expect(screen.getByText('添加新文件夹') !== null).toBe(true);
  });

  it('添加流以标准参数调用文件夹对话框，并将选中路径入库后打开（欢迎屏「添加新文件夹」入口保留登记）', async () => {
    remaining = [];
    render(<App />);
    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));

    openMock.mockResolvedValue('C:\\picked');
    fireEvent.click(screen.getByText('添加新文件夹'));

    // 对话框参数契约：目录模式 + 单选
    await waitFor(() =>
      expect(openMock).toHaveBeenCalledWith({ directory: true, multiple: false }),
    );
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('add_workspace', { root: 'C:\\picked' }),
    );
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('list_changes', { root: 'C:\\picked' }),
    );
    expect(screen.queryByText('添加新文件夹')).toBeNull();
  });
});

// ---------------------------------------------------------------------------
// 关系一：sidebar 工作区选择器交互 → workspace 动作链（切换 / 添加）
// （工作区组由「清单直排 + 逐项右键移除」改为单一当前项 trigger + DropdownMenu
//  ——菜单项承载切换与添加；IPC 时序/次数/参数断言与现状逐字一致（AC-3 硬约束））
// ---------------------------------------------------------------------------

describe('App：sidebar 工作区选择器交互 → workspace 动作链（AC-3/AC-4/AC-5）', () => {
  beforeEach(() => {
    // 路由化后 App 自含 HashRouter（design D6）：jsdom location 跨用例存活，
    // 上一用例残留的 hash 会改变下一用例启动路由初态，先重置
    window.location.hash = '';
    getVersionMock.mockReset();
    invokeMock.mockReset();
    openMock.mockReset();
    getVersionMock.mockResolvedValue('0.1.0');
    toast.dismiss();
    mockIpc();
  });

  it('选择器切换非当前项：本地切换当前根（无 workspace 动作命令）→ list_changes 以新根发起 → change 选中清空', async () => {
    await restored();
    // 先进入详情视图，验证切换后选中被清空
    fireEvent.click(screen.getByText('add-feature'));
    await waitFor(() =>
      expect(screen.getByRole('heading', { name: 'add-feature' }) !== null).toBe(true),
    );

    await openWorkspaceMenu();
    fireEvent.click(screen.getByRole('menuitem', { name: SECOND.name }));

    await waitFor(() => {
      const lastListChanges = invokeMock.mock.calls
        .filter(([name]) => name === 'list_changes')
        .at(-1);
      expect(lastListChanges).toEqual(['list_changes', { root: SECOND.root }]);
    });
    // 本地切换：无 add 等任何 workspace 动作命令
    expect(countOf('add_workspace')).toBe(0);
    // change 选中清空：详情视图退出回到列表视图，且不以新根重发 get_change_detail
    expect(screen.queryByRole('heading', { name: 'add-feature' })).toBeNull();
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));
    const detailCalls = invokeMock.mock.calls.filter(([name]) => name === 'get_change_detail');
    expect(detailCalls.length).toBeGreaterThan(0);
    expect(detailCalls.every(([, params]) => params?.root === FIRST.root)).toBe(true);
  });

  it('切换后选择器 trigger 迁移：主文本由原当前项迁至新当前项，菜单清单保持默认序不重排', async () => {
    await restored();

    // 初始 trigger 主文本 = 当前项名 + 父目录副文本
    expect(workspaceTrigger().textContent).toContain(FIRST.name);
    expect(within(workspaceTrigger()).getByTestId('workspace-sub').textContent).toContain(
      'C:\\demo',
    );

    await openWorkspaceMenu();
    // 菜单清单默认序（alpha → beta），不随当前项重排
    const menuNames = screen.getAllByRole('menuitem').map((item) => item.textContent ?? '');
    expect(menuNames.slice(0, 2)).toEqual([FIRST.name, SECOND.name]);
    fireEvent.click(screen.getByRole('menuitem', { name: SECOND.name }));

    await waitFor(() => {
      expect(workspaceTrigger().textContent).toContain(SECOND.name);
    });
    expect(workspaceTrigger().textContent).not.toContain(FIRST.name);
  });

  it('选择器点击当前项自身：无命令发起、视图状态无抖动', async () => {
    remaining = [FIRST];
    render(<App />);
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('list_changes', { root: FIRST.root }),
    );

    const callsBefore = invokeMock.mock.calls.length;
    await openWorkspaceMenu();
    fireEvent.click(screen.getByRole('menuitem', { name: FIRST.name }));

    // 本地切换当前项自身：无任何新命令，root 无抖动
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 10));
    });
    expect(invokeMock.mock.calls.length).toBe(callsBefore);
    const lastListChanges = invokeMock.mock.calls
      .filter(([name]) => name === 'list_changes')
      .at(-1);
    expect(lastListChanges).toEqual(['list_changes', { root: FIRST.root }]);
    expect(screen.getByText('add-feature') !== null).toBe(true);
  });

  it('选择器菜单「添加工作区」：open({directory:true, multiple:false}) → add_workspace → 以返回记录打开 → list_changes 以返回记录的 canonical root 发起（改写：欢迎屏入口 → 选择器菜单项）', async () => {
    await restored();
    // 返回记录的 canonical root 与对话框原串书写不等价（模拟 canonicalize）
    addRecord = { root: 'C:\\canonical\\picked', name: 'picked', addedAt: 1 };
    openMock.mockResolvedValue('/raw/PICKED DIR');

    await openWorkspaceMenu();
    fireEvent.click(screen.getByRole('menuitem', { name: '添加工作区' }));

    // 对话框参数契约断言逐字保留：目录模式 + 单选
    await waitFor(() =>
      expect(openMock).toHaveBeenCalledWith({ directory: true, multiple: false }),
    );
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('add_workspace', { root: '/raw/PICKED DIR' }),
    );
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('list_changes', { root: 'C:\\canonical\\picked' }),
    );
    // 以返回记录为当前项：trigger 主文本迁移至新记录名（canonical root 承载）
    await waitFor(() => expect(workspaceTrigger().textContent).toContain('picked'));
  });

  it('对话框取消（null）：不调用 add_workspace、停留当前态——两处入口（欢迎屏 / 选择器菜单）行为一致', async () => {
    await restored();
    openMock.mockResolvedValue(null);

    // 入口一：壳态选择器菜单
    await openWorkspaceMenu();
    fireEvent.click(screen.getByRole('menuitem', { name: '添加工作区' }));
    await waitFor(() => expect(openMock).toHaveBeenCalled());
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 10));
    });
    expect(countOf('add_workspace')).toBe(0);
    expect(workspaceTrigger().textContent).toContain(FIRST.name);

    // 入口二：欢迎屏「添加新文件夹」（空清单）
    remaining = [];
    cleanup();
    render(<App />);
    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));
    fireEvent.click(screen.getByText('添加新文件夹'));
    await waitFor(() => expect(openMock).toHaveBeenCalledTimes(2));
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 10));
    });
    expect(countOf('add_workspace')).toBe(0);
    expect(screen.getByText('添加新文件夹') !== null).toBe(true);
  });
});

// ---------------------------------------------------------------------------
// 关系二：错误双轨呈现——动作 reject → toast / 查询 reject → inline（AC-8）
// toast 轨经真实 sonner DOM 断言（D8 固定文案前缀 + waitFor）；inline 轨由
// workspace_restore / ChangeListView 等既有套件承载，此处核对 App 层形态。
// ---------------------------------------------------------------------------

describe('App：错误双轨呈现——动作 reject → toast / 查询 reject → inline（AC-8）', () => {
  beforeEach(() => {
    // 路由化后 App 自含 HashRouter（design D6）：jsdom location 跨用例存活，
    // 上一用例残留的 hash 会改变下一用例启动路由初态，先重置
    window.location.hash = '';
    getVersionMock.mockReset();
    invokeMock.mockReset();
    openMock.mockReset();
    getVersionMock.mockResolvedValue('0.1.0');
    toast.dismiss();
    mockIpc();
  });

  it('欢迎屏 add reject：toast 呈现「添加 workspace 失败：」、无 error-note、可重试（改写：原「error-note 呈现」断言 → toast 断言；对话框调用 reject 分支静默保持现状语义）', async () => {
    remaining = []; // 必须先于 render：挂载即自动取数
    render(<App />);
    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));

    // 分支一：对话框调用 reject —— 静默保持欢迎屏可重试
    openMock.mockRejectedValue(new Error('对话框崩溃'));
    fireEvent.click(screen.getByText('添加新文件夹'));
    await waitFor(() => expect(openMock).toHaveBeenCalled());
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 10));
    });
    expect(screen.getByText('添加新文件夹') !== null).toBe(true);

    // 分支二：add_workspace reject —— toast 呈现、inline 通道归零、停留欢迎屏
    openMock.mockResolvedValue('C:\\picked');
    addBehavior = 'reject';
    fireEvent.click(screen.getByText('添加新文件夹'));
    await waitFor(() =>
      expect(screen.getByText(/添加 workspace 失败：.*canonicalize: 入库失败/) !== null).toBe(true),
    );
    expect(screen.queryAllByTestId('error-note')).toHaveLength(0);
    expect(screen.getByText('添加新文件夹') !== null).toBe(true);

    // 可重试：再次添加成功后以返回记录的 root 进入列表视图
    addBehavior = 'ok';
    fireEvent.click(screen.getByText('添加新文件夹'));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('add_workspace', { root: 'C:\\picked' }),
    );
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('list_changes', { root: 'C:\\picked' }),
    );
    expect(screen.queryByText('添加新文件夹')).toBeNull();
  });

  it('全部动作与查询成功：无 toast、无 error-note（零呈现基线）', async () => {
    render(<App />);
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('list_changes', { root: FIRST.root }),
    );
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 10));
    });

    expect(document.querySelector('[data-sonner-toast]')).toBeNull();
    expect(screen.queryAllByTestId('error-note')).toHaveLength(0);
  });

  it('list_workspaces reject：欢迎屏 error-note 持久渲染不消失（「workspace 清单加载失败」前缀语义）——查询轨 inline 不入双轨', async () => {
    listReject = 'db: 清单打开失败';
    render(<App />);

    await waitFor(() => expect(screen.getByTestId('error-note') !== null).toBe(true));
    expect(screen.getByTestId('error-note').textContent).toContain('workspace 清单加载失败');
    expect(screen.getByTestId('error-note').textContent).toContain('db: 清单打开失败');
    // 持久渲染不消失（inline 轨语义），且不经 toast
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 20));
    });
    expect(screen.getByTestId('error-note') !== null).toBe(true);
    expect(document.querySelector('[data-sonner-toast]')).toBeNull();
  });

  it('updater error：「重试更新」按钮在场且点击语义不变（不经 toast，UpdateIndicator 逐字不动）', async () => {
    // 安装版语义（mode='prod'）：启用启动检查，发现新版本 →「更新到 v0.2.0」
    environmentMode = 'prod';
    updateInfo = fakeUpdateInfo();
    render(<App />);
    await waitFor(() =>
      expect(screen.getByRole('button', { name: '更新到 v0.2.0' }) !== null).toBe(true),
    );

    // 用户触发更新（start 内重查失败）→ error 态转「重试更新」
    updateCheckReject = 'network: 更新检查失败';
    fireEvent.click(screen.getByRole('button', { name: '更新到 v0.2.0' }));
    await waitFor(() =>
      expect(screen.getByRole('button', { name: '重试更新' }) !== null).toBe(true),
    );
    expect(countOf('update_check')).toBe(2); // 启动检查 + start 重查

    // 点击语义不变：重新 check；错误呈现不经 toast
    fireEvent.click(screen.getByRole('button', { name: '重试更新' }));
    await waitFor(() => expect(countOf('update_check')).toBe(3));
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 10));
    });
    expect(document.querySelector('[data-sonner-toast]')).toBeNull();
    expect(screen.getByRole('button', { name: '重试更新' }) !== null).toBe(true);
  });

  it('更新下载进度呈「下载中 42%」精确文案，finished 转「正在安装…」终态并退出下载态', async () => {
    // 安装版语义（mode='prod'）：启用启动检查
    environmentMode = 'prod';
    updateInfo = fakeUpdateInfo(); // 启动检查发现新版本
    holdDownload = true; // update_download 挂起以维持 downloading 形态
    render(<App />);
    const entry = await screen.findByRole('button', { name: '更新到 v0.2.0' });
    fireEvent.click(entry);
    await waitFor(() =>
      expect(invokeMock.mock.calls.some(([name]) => name === 'update_download')).toBe(true),
    );
    const channel = ChannelMock.instances.at(-1);
    expect(channel instanceof ChannelMock).toBe(true);

    // 下载中段：started(contentLength=100) + progress(chunkLength=42) → 42%
    act(() => {
      channel?.deliver({ event: 'started', contentLength: 100 });
      channel?.deliver({ event: 'progress', chunkLength: 42 });
    });
    await waitFor(() => expect(screen.getByText('下载中 42%') !== null).toBe(true));
    expect(screen.queryByText('正在安装…')).toBeNull();

    // finished → installing 终态（Windows 上其后命令永不 resolve）
    act(() => {
      channel?.deliver({ event: 'finished' });
    });
    await waitFor(() => expect(screen.getByText('正在安装…') !== null).toBe(true));
    expect(screen.queryByText(/下载中/)).toBeNull();
  });

  it('版本号拉取失败：currentVersion=null 时顶栏不呈版本号文本（v 前缀 span 不渲染）', async () => {
    getVersionMock.mockRejectedValue(new Error('version: 不可用'));
    render(<App />);
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

    // 断言收敛于顶栏（内容区 v2 inventory 徽标等与版本指示无关）
    const header = document.querySelector('header');
    expect(header !== null).toBe(true);
    expect(within(header!).queryByText(/^v\d/)).toBeNull();
    expect(within(header!).queryByText('v')).toBeNull(); // 守卫被移除时会渲染出孤立的「v」
    expect(within(header!).getByText('Dev Team') !== null).toBe(true); // 顶栏其余元素在场
  });
});

// ---------------------------------------------------------------------------
// 关系三：壳层布局与折叠形态——App 壳 ↔ ui/sidebar（AC-1/AC-2/AC-7）
// jsdom 断言拓扑与语义属性（data-slot / data-sidebar / data-state）而非观感。
// ---------------------------------------------------------------------------

describe('App：壳层布局与折叠形态（AC-1/AC-2/AC-7）', () => {
  beforeEach(() => {
    // 路由化后 App 自含 HashRouter（design D6）：jsdom location 跨用例存活，
    // 上一用例残留的 hash 会改变下一用例启动路由初态，先重置
    window.location.hash = '';
    getVersionMock.mockReset();
    invokeMock.mockReset();
    openMock.mockReset();
    getVersionMock.mockResolvedValue('0.1.0');
    toast.dismiss();
    mockIpc();
  });

  it('壳态渲染 SidebarProvider / AppSidebar / 主内容区 main 的 DOM 标记，宽度撑满主内容容器', async () => {
    await restored();

    expect(document.querySelector('[data-slot="sidebar-wrapper"]') !== null).toBe(true);
    const sidebar = document.querySelector('[data-slot="sidebar"]');
    expect(sidebar?.getAttribute('data-side')).toBe('left');
    expect(sidebar?.getAttribute('data-state')).toBe('expanded');
    expect(document.querySelector('[data-sidebar="sidebar"]') !== null).toBe(true);
    // 主内容区为裸 main（ScrollArea 迁移后不再经 SidebarInset 包装）
    const main = document.querySelector('[data-slot="sidebar-wrapper"] > main');
    expect(main !== null).toBe(true);

    // 宽度撑满主内容容器（路由内容包裹层为 ScrollArea 根）
    const container = main?.querySelector('[data-slot="scroll-area"]') ?? null;
    expect(container !== null).toBe(true);
    expect(container?.className).toContain('w-full');
    expect(container?.contains(screen.getByText('add-feature'))).toBe(true);
    expect(main?.querySelectorAll('main')).toHaveLength(0);
  });

  it('页面无 combobox：queryByRole("combobox") 为 null（AC-1 硬断言；取代原「下拉保持可操作」废弃用例）', async () => {
    await restored();

    expect(screen.queryByRole('combobox')).toBeNull();
    expect(screen.queryAllByRole('option')).toHaveLength(0);
  });

  it('header 终态：折叠钮（SidebarTrigger）+ 标题「Desktop Terminal」+ 版本/更新指示在场；无「刷新」「移除」按钮', async () => {
    await restored();

    const header = document.querySelector('header');
    expect(header !== null).toBe(true);
    const scope = within(header!);
    expect(header?.querySelector('[data-sidebar="trigger"]') !== null).toBe(true);
    expect(scope.getByText('Dev Team') !== null).toBe(true);
    expect(scope.getByText('v0.1.0') !== null).toBe(true);
    // 刷新入口迁清单页头部、移除入口迁右键菜单：header 内不再有这两枚按钮
    expect(scope.queryByRole('button', { name: '刷新' })).toBeNull();
    expect(scope.queryByText('移除')).toBeNull();
    // dev 构建不渲染更新检查入口（prod 用例另行覆盖）
    expect(scope.queryByRole('button', { name: '检查更新' })).toBeNull();
  });

  it('root=null（空清单启动）：无 SidebarProvider / AppSidebar DOM，WelcomeView 全屏文案在场', async () => {
    remaining = [];
    render(<App />);

    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));

    expect(document.querySelector('[data-slot="sidebar-wrapper"]')).toBeNull();
    expect(document.querySelector('[data-slot="sidebar"]')).toBeNull();
    expect(document.querySelector('header')).toBeNull();
    expect(screen.getByText(/还没有记录/) !== null).toBe(true);
    expect(screen.getByText(/添加一个项目根目录开始浏览/) !== null).toBe(true);
  });

  it('Toaster 与条件渲染同级置于 App 根：欢迎态与壳态各验一次 sonner 容器在场', async () => {
    remaining = [];
    const welcome = render(<App />);
    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));
    expect(document.querySelector('section[aria-label^="Notifications"]') !== null).toBe(true);
    welcome.unmount();

    remaining = [FIRST, SECOND];
    await restored();
    expect(document.querySelector('section[aria-label^="Notifications"]') !== null).toBe(true);
  });

  it('collapsible="icon"：触发折叠后 sidebar 容器呈 icon 折叠标记（data-collapsible / data-state），导航项 Tooltip 在折叠态可显（D4-②）', async () => {
    await restored();

    const sidebar = document.querySelector('[data-slot="sidebar"]')!;
    expect(sidebar.getAttribute('data-collapsible')).toBe('');
    fireEvent.keyDown(window, { key: 'b', ctrlKey: true });
    expect(sidebar.getAttribute('data-state')).toBe('collapsed');
    expect(sidebar.getAttribute('data-collapsible')).toBe('icon');

    // 折叠态 Tooltip 仍可显：导航项以 label 为 tooltip 内容即显（Popup 无
    // role="tooltip"，以 data-slot 收敛——折叠态 hidden=false 才出线）
    fireEvent.focus(screen.getByTestId('nav-changes'));
    const labeled = await screen.findAllByText('变更');
    expect(labeled.some((node) => node.closest('[data-slot="tooltip-content"]') !== null)).toBe(
      true,
    );
  });

  it('Ctrl/Cmd+B：对 window 派发 keyDown（ctrlKey 与 metaKey 两形态）在 collapsed/expanded 间切换（D1 会话内 state）', async () => {
    await restored();

    const sidebar = document.querySelector('[data-slot="sidebar"]')!;
    fireEvent.keyDown(window, { key: 'b', ctrlKey: true });
    expect(sidebar.getAttribute('data-state')).toBe('collapsed');
    fireEvent.keyDown(window, { key: 'b', metaKey: true });
    expect(sidebar.getAttribute('data-state')).toBe('expanded');
  });

  it('折叠态不持久化（D1）：卸载重挂回到展开态（新 sidebar provider 会写 sidebar_state cookie 但从不回读，折叠态不被恢复）', async () => {
    await restored();
    const sidebar = document.querySelector('[data-slot="sidebar"]')!;
    fireEvent.keyDown(window, { key: 'b', ctrlKey: true });
    expect(sidebar.getAttribute('data-state')).toBe('collapsed');

    cleanup();
    await restored();
    const sidebarAgain = document.querySelector('[data-slot="sidebar"]')!;
    expect(sidebarAgain.getAttribute('data-state')).toBe('expanded');
  });
});

// ---------------------------------------------------------------------------
// 关系四：侧栏 NavLink 页面导航组 → HashRouter 路由表 → 顶层页面切换
// （选中重置语义沿 D10 路由化保留：切回后 /changes 无 :id 段 → 清单呈现、
// get_change_detail 不以旧选中重发）。AgentDebugView 经真实 hooks 挂载
// （挂载不取数），既有清单命令 mock 承载；hash 落点在此核对，完整路由级
// 矩阵归 route_pages.test.tsx。
// ---------------------------------------------------------------------------

describe('App：路由化顶层页面切换（changes | agent | db）', () => {
  beforeEach(() => {
    // 路由化后 App 自含 HashRouter（design D6）：jsdom location 跨用例存活，
    // 上一用例残留的 hash 会改变下一用例启动路由初态，先重置
    window.location.hash = '';
    getVersionMock.mockReset();
    invokeMock.mockReset();
    openMock.mockReset();
    getVersionMock.mockResolvedValue('0.1.0');
    toast.dismiss();
    mockIpc();
  });

  it('启动（hash 空）经 / 重定向落 #/changes：清单内容在场、Agent 调试页不在场、nav-changes 激活', async () => {
    await restored();

    expect(window.location.hash).toBe('#/changes');
    expect(screen.getByText('add-feature') !== null).toBe(true);
    expect(screen.queryByTestId('agent-run-form')).toBeNull();
    expect(screen.getByTestId('nav-changes').hasAttribute('data-active')).toBe(true);
    expect(screen.getByTestId('nav-agent').hasAttribute('data-active')).toBe(false);
  });

  it('侧栏点击「Agent 调试」→ hash 落 #/agent、AgentDebugView 呈现、变更页内容卸载；点击「变更」→ hash 回 #/changes 切回清单', async () => {
    await restored();

    fireEvent.click(screen.getByTestId('nav-agent'));
    await waitFor(() => expect(screen.getByTestId('agent-run-form') !== null).toBe(true));
    expect(window.location.hash).toBe('#/agent');
    expect(screen.queryByText('add-feature')).toBeNull();
    expect(screen.getByTestId('nav-agent').hasAttribute('data-active')).toBe(true);

    fireEvent.click(screen.getByTestId('nav-changes'));
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));
    expect(window.location.hash).toBe('#/changes');
    expect(screen.queryByTestId('agent-run-form')).toBeNull();
  });

  it('侧栏点击「数据库」→ DbInspectorView 呈现且 db_models 取数发起、其余两分支不挂载（db 分支渲染）', async () => {
    await restored();

    fireEvent.click(screen.getByTestId('nav-db'));
    await waitFor(() => expect(screen.getByTestId('db-model-list') !== null).toBe(true));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('db_models', {
        scope: 'workspace',
        root: FIRST.root,
      }),
    );
    expect(screen.queryByText('add-feature')).toBeNull();
    expect(screen.queryByTestId('agent-run-form')).toBeNull();
    expect(screen.getByTestId('nav-db').hasAttribute('data-active')).toBe(true);
    expect(screen.getByTestId('nav-changes').hasAttribute('data-active')).toBe(false);
    expect(screen.getByTestId('nav-agent').hasAttribute('data-active')).toBe(false);
  });

  it('db 分支选中模型后记录表格经 fixture { records, total } 信封渲染（组合链：路由 → 壳 → DbInspectorView）', async () => {
    await restored();

    fireEvent.click(screen.getByTestId('nav-db'));
    await waitFor(() => expect(screen.getByTestId('db-model-list') !== null).toBe(true));

    // 选中计数非 0 的 workspace 模型 → db_records 携 offset/limit 取分页信封
    fireEvent.click(screen.getAllByTestId('db-model-item')[0]);
    await waitFor(() =>
      expect(lastParamsOf('db_records')).toMatchObject({
        scope: 'workspace',
        root: FIRST.root,
        model: 'workspace',
        offset: 0,
        limit: 50,
      }),
    );

    // fixture `{ records, total }` 信封驱动表格渲染：列 = key + value 顶层键并集
    const table = await screen.findByRole('table');
    const heads = within(table)
      .getAllByRole('columnheader')
      .map((cell) => cell.textContent);
    expect(heads).toEqual([
      'key',
      'root',
      'name',
      'addedAt',
      'id',
      'prompt',
      'status',
      'eventKey',
      'runId',
      'event',
    ]);
    expect(within(table).getAllByRole('row')).toHaveLength(DB_RECORDS.length + 1); // + 表头行

    // total 出线为页界文案（共 3 条 → 恰 1 页），fixture 面与生成物同形
    expect(screen.getByText(/第 1 \/ 1 页（共 3 条）/) !== null).toBe(true);
  });

  it('切至 db 页再切回 changes：清单页重挂重发 list_changes 恰一次、list_workspaces 不增长（清单取数入清单页）', async () => {
    await restored();

    const listChangesBefore = countOf('list_changes');
    const listWorkspacesBefore = countOf('list_workspaces');

    fireEvent.click(screen.getByTestId('nav-db'));
    await waitFor(() => expect(screen.getByTestId('db-model-list') !== null).toBe(true));
    fireEvent.click(screen.getByTestId('nav-changes'));
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

    // 清单页卸载重挂即重取：list_changes 恰新增一次；workspace 清单仍留 App 层不重发
    expect(countOf('list_changes')).toBe(listChangesBefore + 1);
    expect(countOf('list_workspaces')).toBe(listWorkspacesBefore);
  });

  it('侧栏点击「数据库」→ DbInspectorView 呈现且 db_models 取数发起、其余两分支不挂载（db 分支渲染）', async () => {
    await restored();

    fireEvent.click(screen.getByTestId('nav-db'));
    await waitFor(() => expect(screen.getByTestId('db-model-list') !== null).toBe(true));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('db_models', {
        scope: 'workspace',
        root: FIRST.root,
      }),
    );
    expect(screen.queryByText('add-feature')).toBeNull();
    expect(screen.queryByTestId('agent-run-form')).toBeNull();
    expect(screen.getByTestId('nav-db').hasAttribute('data-active')).toBe(true);
    expect(screen.getByTestId('nav-changes').hasAttribute('data-active')).toBe(false);
    expect(screen.getByTestId('nav-agent').hasAttribute('data-active')).toBe(false);
  });

  it('侧栏点击「Agent 调试」→ agent_sessions 挂载取数携当前 workspace root 与分页入参（SessionPage 信封形态）', async () => {
    await restored();

    fireEvent.click(screen.getByTestId('nav-agent'));
    await waitFor(() => expect(screen.getByTestId('agent-run-form') !== null).toBe(true));

    expect(invokeMock).toHaveBeenCalledWith('agent_sessions', {
      root: FIRST.root,
      source: 'debug',
      sourceRef: null,
      offset: 0,
      limit: 20,
    });
  });

  it('进入 change 详情后切 Agent 页再切回：hash 落 /changes（无 :id 段）、选中重置回清单、get_change_detail 不以旧选中重发（D10 路由化保留）', async () => {
    await restored();

    fireEvent.click(screen.getByText('add-feature'));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('get_change_detail', {
        root: FIRST.root,
        id: CHANGE_ID,
      }),
    );
    expect(window.location.hash).toBe(`#/changes/${CHANGE_ID}`);

    fireEvent.click(screen.getByTestId('nav-agent'));
    await waitFor(() => expect(screen.getByTestId('agent-run-form') !== null).toBe(true));
    fireEvent.click(screen.getByTestId('nav-changes'));
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

    // 选中重置：URL 无 :id 段 + 清单视图（详情标题不在场），get_change_detail 不重发
    expect(window.location.hash).toBe('#/changes');
    expect(screen.queryByRole('heading', { name: 'add-feature' })).toBeNull();
    expect(countOf('get_change_detail')).toBe(1);
  });

  it('change 清单取数入清单页：切页往返 list_changes 随挂载重发、list_workspaces 仍留 App 层不重发', async () => {
    await restored();

    const workspacesBefore = countOf('list_workspaces');
    const listChangesBefore = countOf('list_changes');
    expect(workspacesBefore).toBeGreaterThan(0);

    fireEvent.click(screen.getByTestId('nav-agent'));
    fireEvent.click(screen.getByTestId('nav-changes'));
    fireEvent.click(screen.getByTestId('nav-agent'));
    await waitFor(() => expect(screen.getByTestId('agent-run-form') !== null).toBe(true));

    expect(countOf('list_workspaces')).toBe(workspacesBefore);
    // /changes 重挂一次即重取一次（清单数据随清单页生命周期，不留 App 层）
    expect(countOf('list_changes')).toBe(listChangesBefore + 1);
    // 重挂取数后清单照常可见
    fireEvent.click(screen.getByTestId('nav-changes'));
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));
    expect(countOf('list_changes')).toBe(listChangesBefore + 2);
  });

  it('导航点击不触发任何 workspace 命令（两入口语义不串扰）', async () => {
    await restored();

    const addBefore = countOf('add_workspace');
    const removeBefore = countOf('remove_workspace');
    const listBefore = countOf('list_workspaces');
    fireEvent.click(screen.getByTestId('nav-agent'));
    fireEvent.click(screen.getByTestId('nav-changes'));

    expect(countOf('add_workspace')).toBe(addBefore);
    expect(countOf('remove_workspace')).toBe(removeBefore);
    expect(countOf('list_workspaces')).toBe(listBefore);
  });

  it('root=null（无 workspace）时欢迎屏持有、页面导航不在场（含 nav-db）、不崩', async () => {
    remaining = [];
    render(<App />);

    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));

    expect(screen.queryByTestId('nav-agent')).toBeNull();
    expect(screen.queryByTestId('nav-changes')).toBeNull();
    expect(screen.queryByTestId('nav-db')).toBeNull();
    expect(screen.queryByText('系统工具')).toBeNull();
    expect(screen.queryByTestId('db-model-list')).toBeNull();
    expect(screen.getByText(/还没有记录/) !== null).toBe(true);
    // 清单域取数形态不变：agent_sessions / db_models 零调用，root 无从携带
    expect(countOf('agent_sessions')).toBe(0);
    expect(countOf('db_models')).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// 壳层滚动框架（回溯修订）：壳态路由内容包裹层增 flex min-h-0 flex-col 立高度
// 链起点；其余路由页为内容自适应 flex item，呈现不变。jsdom 以 className 拓扑
// 为代理断言（真实观感归人工验收）。
// ---------------------------------------------------------------------------

describe('App：壳层滚动框架', () => {
  beforeEach(() => {
    // 路由化后 App 自含 HashRouter（design D6）：jsdom location 跨用例存活，
    // 上一用例残留的 hash 会改变下一用例启动路由初态，先重置
    window.location.hash = '';
    getVersionMock.mockReset();
    invokeMock.mockReset();
    openMock.mockReset();
    getVersionMock.mockResolvedValue('0.1.0');
    toast.dismiss();
    mockIpc();
  });

  /** 壳态路由内容包裹层（主内容区 main 下的 ScrollArea 根容器）。 */
  function shellContentWrapper(): Element {
    const wrapper = document.querySelector(
      '[data-slot="sidebar-wrapper"] > main > [data-slot="scroll-area"]',
    );
    if (!wrapper) throw new Error('壳态路由内容包裹层不存在');
    return wrapper;
  }

  it('壳态路由内容包裹层增 flex min-h-0 flex-col 类（高度链起点），既有留白类不回归', async () => {
    await restored();

    const wrapper = shellContentWrapper();
    for (const className of [
      'mx-auto',
      'flex',
      'min-h-0',
      'w-full',
      'flex-1',
      'flex-col',
      'px-4',
      'py-4',
    ]) {
      expect(wrapper.className).toContain(className);
    }
    // 高度链起点在壳层语义内：包裹层即 ScrollArea 根（路由内容在其视口内滚动）
    expect(wrapper.contains(screen.getByText('add-feature'))).toBe(true);
  });

  it('切页往返（changes → db → changes）包裹层框架类稳定，清单 / 数据库页呈现不回归', async () => {
    await restored();

    fireEvent.click(screen.getByTestId('nav-db'));
    await waitFor(() => expect(screen.getByTestId('db-model-list') !== null).toBe(true));
    for (const className of ['flex', 'min-h-0', 'flex-1', 'flex-col']) {
      expect(shellContentWrapper().className).toContain(className);
    }

    fireEvent.click(screen.getByTestId('nav-changes'));
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));
    for (const className of ['flex', 'min-h-0', 'flex-1', 'flex-col']) {
      expect(shellContentWrapper().className).toContain(className);
    }
    // 非滚动场景页为内容自适应 flex item：切页往返后清单照常呈现
    expect(screen.getByTestId('nav-changes').hasAttribute('data-active')).toBe(true);
  });
});

// ---------------------------------------------------------------------------
// HashRouter 自含挂载与路由初态（design D2/D6/D7）：render(<App />) 不包任何
// Router 即得路由（D2 收敛点）；启动前预置 hash 验证深链直达与未知路径兜底
// （D7）。深链用例 beforeEach 已重置 hash，此处用例内显式预置。
// ---------------------------------------------------------------------------

describe('App：HashRouter 自含挂载与路由初态（D2/D6/D7）', () => {
  beforeEach(() => {
    // 路由化后 App 自含 HashRouter（design D6）：jsdom location 跨用例存活，
    // 上一用例残留的 hash 会改变下一用例启动路由初态，先重置
    window.location.hash = '';
    getVersionMock.mockReset();
    invokeMock.mockReset();
    openMock.mockReset();
    getVersionMock.mockResolvedValue('0.1.0');
    toast.dismiss();
    mockIpc();
  });

  it('壳态启动不包任何 Router 包裹：hash 落 #/changes、清单渲染、sidebar-wrapper / header 在场（D2 自含 HashRouter）', async () => {
    render(<App />);

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('list_changes', { root: FIRST.root }),
    );
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

    expect(window.location.hash).toBe('#/changes');
    expect(document.querySelector('[data-slot="sidebar-wrapper"]') !== null).toBe(true);
    expect(document.querySelector('header') !== null).toBe(true);
  });

  it('启动前 hash 已为 #/changes/<id>：直出详情视图并以 URL 段 id 取数（深链直达 D7，无导航点击）', async () => {
    window.location.hash = `#/changes/${CHANGE_ID}`;
    render(<App />);

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('get_change_detail', {
        root: FIRST.root,
        id: CHANGE_ID,
      }),
    );

    await waitFor(() =>
      expect(screen.getByRole('heading', { name: 'add-feature' }) !== null).toBe(true),
    );
    expect(countOf('get_change_detail')).toBe(1);
    // 深链直达不产生行点击之外的清单动作命令
    expect(countOf('add_workspace')).toBe(0);
    expect(countOf('remove_workspace')).toBe(0);
  });

  it('启动前 hash 已为 #/agent：直出 AgentDebugView（agent-run-form 在场）且 nav-agent 呈激活态', async () => {
    window.location.hash = '#/agent';
    render(<App />);

    await waitFor(() => expect(screen.getByTestId('agent-run-form') !== null).toBe(true));

    expect(window.location.hash).toBe('#/agent');
    expect(screen.getByTestId('nav-agent').hasAttribute('data-active')).toBe(true);
    expect(screen.getByTestId('nav-changes').hasAttribute('data-active')).toBe(false);
    // Agent 页不挂变更页：无 detail 取数
    expect(countOf('get_change_detail')).toBe(0);
  });

  it('启动前 hash 为未知路径（#/bogus）：兜底落 #/changes 渲染清单，不空白不崩', async () => {
    window.location.hash = '#/bogus';
    render(<App />);

    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

    expect(window.location.hash).toBe('#/changes');
    // 落清单而非详情：无详情标题
    expect(screen.queryByRole('heading', { name: 'add-feature' })).toBeNull();
    expect(countOf('get_change_detail')).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// 关系五：/info 基础信息路由（AC-1）——侧栏 nav-info → HashRouter /info 路由项
// → InfoView 真实挂载（AppRoutes / InfoView / useCodeStats 不 mock，进程边界
// 收敛于 invoke 的 code_stats 分支）。路由表为组合声明文件、无独立测试路径，
// 按链路入口挂靠规则以本套件组合用例承载（/info 路由项 + * 兜底回归 +
// 欢迎态隔离）。
// ---------------------------------------------------------------------------

describe('App：/info 基础信息路由可达与欢迎态隔离（AC-1）', () => {
  beforeEach(() => {
    // 路由化后 App 自含 HashRouter（design D6）：jsdom location 跨用例存活，
    // 上一用例残留的 hash 会改变下一用例启动路由初态，先重置
    window.location.hash = '';
    getVersionMock.mockReset();
    invokeMock.mockReset();
    openMock.mockReset();
    getVersionMock.mockResolvedValue('0.1.0');
    toast.dismiss();
    mockIpc();
  });

  it('壳态点击 nav-info：hash 落 #/info、基础信息页呈现（info-summary 在场）、变更页内容卸载、nav-info 激活', async () => {
    await restored();

    fireEvent.click(screen.getByTestId('nav-info'));

    await waitFor(() => expect(window.location.hash).toBe('#/info'));
    await waitFor(() => expect(screen.getByTestId('info-summary') !== null).toBe(true));
    expect(screen.queryByText('add-feature')).toBeNull();
    expect(screen.getByTestId('nav-info').hasAttribute('data-active')).toBe(true);
    expect(screen.getByTestId('nav-changes').hasAttribute('data-active')).toBe(false);
    // InfoView 挂载即以 (root, depth=5) 发起解析
    expect(invokeMock).toHaveBeenCalledWith('code_stats', { root: FIRST.root, depth: 5 });
  });

  it('启动前 hash 已为 #/info：深链直出基础信息页且 nav-info 激活（对齐既有深链用例形态）', async () => {
    window.location.hash = '#/info';
    render(<App />);

    await waitFor(() => expect(screen.getByTestId('info-summary') !== null).toBe(true));

    expect(window.location.hash).toBe('#/info');
    expect(screen.getByTestId('nav-info').hasAttribute('data-active')).toBe(true);
    expect(screen.getByTestId('nav-changes').hasAttribute('data-active')).toBe(false);
    expect(countOf('code_stats')).toBe(1);
    // 变更页未挂载：无 change 内容、无详情取数
    expect(screen.queryByText('add-feature')).toBeNull();
    expect(countOf('get_change_detail')).toBe(0);
  });

  it('未知路径兜底回归：#/bogus 仍兜底落 #/changes（/info 插入不破 * 兜底语义）、不误触 code_stats', async () => {
    window.location.hash = '#/bogus';
    render(<App />);

    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

    expect(window.location.hash).toBe('#/changes');
    expect(screen.queryByTestId('info-view')).toBeNull();
    expect(countOf('code_stats')).toBe(0);
  });

  it('#/info/xyz（路由表无 /info 子段）：兜底落 #/changes，不空白不崩', async () => {
    window.location.hash = '#/info/xyz';
    render(<App />);

    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

    expect(window.location.hash).toBe('#/changes');
    expect(screen.queryByTestId('info-view')).toBeNull();
    expect(countOf('code_stats')).toBe(0);
  });

  it('欢迎态（root=null）：无壳无 nav-info，#/info 不渲染基础信息页、仅欢迎屏（无 Router 挂壳的隔离）', async () => {
    window.location.hash = '#/info';
    remaining = [];
    render(<App />);

    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));

    expect(document.querySelector('[data-slot="sidebar-wrapper"]')).toBeNull();
    expect(screen.queryByTestId('nav-info')).toBeNull();
    expect(screen.queryByTestId('info-view')).toBeNull();
    expect(screen.getByText(/还没有记录/) !== null).toBe(true);
    expect(countOf('code_stats')).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// 关系六：/config 配置路由（AC-4 / AC-6 / AC-7 / AC-8）——侧栏 nav-config →
// HashRouter /config 路由项 → ConfigView 真实挂载（AppRoutes / ConfigView /
// useWorkspaceConfig 不 mock，进程边界收敛于 invoke 的 workspace_config 分支，
// /info 路由套件先例同型）。路由表为组合声明文件、无独立测试路径，按链路
// 入口挂靠规则以本套件组合用例承载。
// ---------------------------------------------------------------------------

describe('App：/config 配置路由可达与欢迎态隔离（AC-4/AC-6/AC-7）', () => {
  beforeEach(() => {
    // 路由化后 App 自含 HashRouter（design D6）：jsdom location 跨用例存活，
    // 上一用例残留的 hash 会改变下一用例启动路由初态，先重置
    window.location.hash = '';
    getVersionMock.mockReset();
    invokeMock.mockReset();
    openMock.mockReset();
    getVersionMock.mockResolvedValue('0.1.0');
    toast.dismiss();
    mockIpc();
  });

  it('壳态点击 nav-config：hash 落 #/config、config-view 在场、nav-config 激活、变更页内容卸载、workspace_config 以 { root: 当前根 } 发起', async () => {
    await restored();

    fireEvent.click(screen.getByTestId('nav-config'));

    await waitFor(() => expect(window.location.hash).toBe('#/config'));
    // config-view 根节点 loading 期即在场：以数据到达后的分区在场为准
    await waitFor(() => expect(screen.getByTestId('config-basic') !== null).toBe(true));
    expect(screen.queryByText('add-feature')).toBeNull();
    expect(screen.getByTestId('nav-config').hasAttribute('data-active')).toBe(true);
    expect(screen.getByTestId('nav-changes').hasAttribute('data-active')).toBe(false);
    expect(invokeMock).toHaveBeenCalledWith('workspace_config', { root: FIRST.root });
  });

  it('启动前 hash 已为 #/config：深链直出配置页且 nav-config 激活，恰发起一次解析（对齐 /info 深链用例形态）', async () => {
    window.location.hash = '#/config';
    render(<App />);

    await waitFor(() => expect(screen.getByTestId('config-basic') !== null).toBe(true));

    expect(window.location.hash).toBe('#/config');
    expect(screen.getByTestId('nav-config').hasAttribute('data-active')).toBe(true);
    expect(countOf('workspace_config')).toBe(1);
    // 变更页未挂载：无 change 内容、无详情取数
    expect(screen.queryByText('add-feature')).toBeNull();
    expect(countOf('get_change_detail')).toBe(0);
  });

  it('未知路径兜底回归：#/bogus 仍兜底落 #/changes（/config 插入不破 * 兜底语义）、不误触 workspace_config', async () => {
    window.location.hash = '#/bogus';
    render(<App />);

    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

    expect(window.location.hash).toBe('#/changes');
    expect(screen.queryByTestId('config-view')).toBeNull();
    expect(countOf('workspace_config')).toBe(0);
  });

  it('#/config/xyz（路由表无子段）：兜底落 #/changes、不空白不崩', async () => {
    window.location.hash = '#/config/xyz';
    render(<App />);

    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

    expect(window.location.hash).toBe('#/changes');
    expect(screen.queryByTestId('config-view')).toBeNull();
    expect(countOf('workspace_config')).toBe(0);
  });

  it('欢迎态（root=null）：无壳无 nav-config，#/config 不渲染配置页仅欢迎屏、解析零发起（AC-4 后半）', async () => {
    window.location.hash = '#/config';
    remaining = [];
    render(<App />);

    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));

    expect(document.querySelector('[data-slot="sidebar-wrapper"]')).toBeNull();
    expect(screen.queryByTestId('nav-config')).toBeNull();
    expect(screen.queryByTestId('config-view')).toBeNull();
    expect(screen.getByText(/还没有记录/) !== null).toBe(true);
    expect(countOf('workspace_config')).toBe(0);
  });

  it('workspace_config reject（含无效 root Err reject）：config-error inline 呈现、无 toast 顶替、壳不崩（AC-7 全链核对）', async () => {
    await restored();

    configReject = 'root 无效（C:\\demo\\alpha）：不存在';
    fireEvent.click(screen.getByTestId('nav-config'));

    await waitFor(() => expect(screen.getByTestId('config-error') !== null).toBe(true));
    expect(screen.getByTestId('config-error').textContent).toContain('解析失败');
    expect(screen.getByTestId('config-error').textContent).toContain('root 无效');
    // inline 持久、无 toast 顶替
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 20));
    });
    expect(screen.getByTestId('config-error') !== null).toBe(true);
    expect(document.querySelector('[data-sonner-toast]')).toBeNull();

    // 壳不崩：可切回变更页
    fireEvent.click(screen.getByTestId('nav-changes'));
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));
  });

  it('切换 workspace（sidebar 选择器）后停留 /config：以新根重发 workspace_config、旧根配置不呈现（AC-6 切换重取的壳层核对）', async () => {
    await restored();

    fireEvent.click(screen.getByTestId('nav-config'));
    await waitFor(() =>
      expect(screen.getByTestId('config-view').textContent).toContain(FIRST.root),
    );

    await openWorkspaceMenu();
    fireEvent.click(screen.getByRole('menuitem', { name: SECOND.name }));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('workspace_config', { root: SECOND.root }),
    );
    await waitFor(() =>
      expect(screen.getByTestId('config-view').textContent).toContain(SECOND.root),
    );
    // 旧根配置不呈现、恰以新旧根各重取一次
    expect(screen.getByTestId('config-view').textContent).not.toContain(FIRST.root);
    const configRoots = invokeMock.mock.calls
      .filter(([name]) => name === 'workspace_config')
      .map(([, params]) => (params as { root: string }).root);
    expect(configRoots).toEqual([FIRST.root, SECOND.root]);
  });
});

// ---------------------------------------------------------------------------
// 关系五：构建模式穿透（IPC `app_environment` 单源 → DEV 徽标 / 更新检查判据，
// desktop-build-mode-split AC-14）。徽标解决「两个 app 同跑，我看的是哪个库」：
// `title` 携数据根；prod 构建与环境未就绪（null）不渲染。版本号不加 `-dev`
// 后缀（不动版本语义，免污染 tag 与 updater 比较）。
// ---------------------------------------------------------------------------

describe('App：构建模式穿透（mode → DEV 徽标 / 更新检查判据）', () => {
  beforeEach(() => {
    window.location.hash = '';
    getVersionMock.mockReset();
    invokeMock.mockReset();
    openMock.mockReset();
    getVersionMock.mockResolvedValue('0.1.0');
    toast.dismiss();
    mockIpc();
  });

  it('挂载期新增恰一次 app_environment（不随视图切换 / 刷新重发）', async () => {
    await restored();

    expect(countOf('app_environment')).toBe(1);
    fireEvent.click(screen.getByRole('button', { name: '刷新' }));
    await waitFor(() =>
      expect(invokeMock.mock.calls.filter(([name]) => name === 'list_changes').length).toBe(2),
    );
    expect(countOf('app_environment')).toBe(1);
  });

  it("mode='dev' 呈 DEV 徽标：文本 DEV 且 title 逐字等于数据根", async () => {
    await restored();

    const badge = screen.getByTestId('dev-badge');
    expect(badge.textContent).toBe('DEV');
    expect(badge.getAttribute('title')).toBe(DEV_DATA_ROOT);
  });

  it("mode='prod' 无徽标且更新指示链路照常（check 一次、无新版本不渲染按钮）", async () => {
    environmentMode = 'prod';
    await restored();

    await waitFor(() => expect(countOf('update_check')).toBe(1));
    expect(screen.queryByTestId('dev-badge')).toBeNull();
    expect(screen.queryByRole('button', { name: /更新到/ })).toBeNull();
    // prod 无可用更新：呈主动「检查更新」入口
    expect(screen.getByRole('button', { name: '检查更新' }) !== null).toBe(true);
    expect(screen.getByText('v0.1.0') !== null).toBe(true);
  });

  it('mode 未就绪 / IPC 失败静默：三形态均无徽标、无错误态、其余取数不受阻', async () => {
    for (const mode of ['reject', 'pending', 'null'] as const) {
      invokeMock.mockReset();
      mockIpc();
      environmentMode = mode;
      cleanup();
      window.location.hash = '';
      toast.dismiss();

      render(<App />);
      await waitFor(() =>
        expect(invokeMock).toHaveBeenCalledWith('list_changes', { root: FIRST.root }),
      );
      await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

      expect(screen.queryByTestId('dev-badge')).toBeNull();
      expect(document.querySelector('[data-sonner-toast]')).toBeNull();
      expect(countOf('update_check')).toBe(0);
      cleanup();
    }
  });

  it('载荷不合法不污染壳态：非法枚举值 + 类型错 → 无徽标、更新检查零调用', async () => {
    environmentMode = 'invalid';
    await restored();

    expect(screen.queryByTestId('dev-badge')).toBeNull();
    expect(countOf('update_check')).toBe(0);
    expect(screen.getByText('add-feature') !== null).toBe(true);
  });

  it("mode='dev' 透传到 updater：check 零调用、版本号照拉且无 -dev 后缀", async () => {
    await restored();

    await waitFor(() => expect(getVersionMock).toHaveBeenCalledTimes(1));
    expect(countOf('update_check')).toBe(0);
    const header = document.querySelector('header');
    expect(header !== null).toBe(true);
    expect(within(header!).getByText('v0.1.0') !== null).toBe(true);
    // dev 构建不渲染检查 / 更新入口（不得检查生产 release）
    expect(within(header!).queryByRole('button', { name: '检查更新' })).toBeNull();
    expect(within(header!).queryByText(/v0\.1\.0-dev/)).toBeNull();
  });

  it("mode='prod' 透传到 updater：发现新版本时渲染「更新到 vX」入口", async () => {
    environmentMode = 'prod';
    updateInfo = fakeUpdateInfo('0.2.0');
    render(<App />);

    await waitFor(() =>
      expect(screen.getByRole('button', { name: '更新到 v0.2.0' }) !== null).toBe(true),
    );
    expect(screen.queryByTestId('dev-badge')).toBeNull();
  });

  it('既有序列断言 filter 口径：过滤 app_environment 后与既有期望序列相等', async () => {
    await restored();

    // 恢复为纯查询链（挂载取数 → 以默认序第一名取 change 列表）
    expect(commandsExceptEnvironment()).toEqual(['list_workspaces', 'list_changes']);
    // 「只有 list_workspaces」口径同样先 filter：空清单启动时过滤后无其它命令
    cleanup();
    invokeMock.mockReset();
    mockIpc();
    remaining = [];
    window.location.hash = '';
    render(<App />);
    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 10));
    });
    expect(commandsExceptEnvironment().every((name) => name === 'list_workspaces')).toBe(true);
    // 环境取数次数单列断言（与序列断言解耦）
    expect(countOf('app_environment')).toBe(1);
  });

  it('欢迎屏（空清单）无徽标：ShellHeader 仅在选中 workspace 后渲染', async () => {
    remaining = [];
    render(<App />);

    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));
    expect(screen.queryByTestId('dev-badge')).toBeNull();
    expect(countOf('app_environment')).toBe(1);
  });
});

// ---------------------------------------------------------------------------
// archi 章节：/architecture 路由（挂载点 A）与侧栏入口跳转
// ---------------------------------------------------------------------------

describe('App：架构页路由（/architecture）', () => {
  beforeEach(() => {
    window.location.hash = '';
    getVersionMock.mockReset();
    invokeMock.mockReset();
    openMock.mockReset();
    getVersionMock.mockResolvedValue('0.1.0');
    toast.dismiss();
    mockIpc();
  });

  it('应在 hash 落 #/architecture 时渲染架构页并激活 nav-architecture', async () => {
    window.location.hash = '#/architecture';
    render(<App />);

    await waitFor(() => expect(screen.getByTestId('archi-refresh') !== null).toBe(true));
    await waitFor(() => expect(screen.getByTestId('archi-canvas') !== null).toBe(true));
    expect(screen.getByTestId('nav-architecture').hasAttribute('data-active')).toBe(true);
    expect(screen.getByTestId('nav-changes').hasAttribute('data-active')).toBe(false);
    expect(screen.queryByText('add-feature')).toBeNull();
    // 取数只发 archi_graph（携当前根）
    expect(invokeMock).toHaveBeenCalledWith('archi_graph', { root: FIRST.root });
  });

  it('应在元素夹具上只用三值 kind（`domain` 由类型层拒绝）', async () => {
    // 类型层拒绝：`ElementKind` 四→三后 `'domain'` 取出即 `never`（编译期红即证）
    expectTypeOf<Extract<ArchiElement['kind'], 'domain'>>().toBeNever();

    window.location.hash = '#/architecture';
    render(<App />);
    await waitFor(() => expect(screen.getByTestId('archi-element-tree')).not.toBeNull());

    // 夹具两元素（`package` / `composite`）照常成行：词表收窄不改渲染面
    const fqns = [...screen.getByTestId('archi-element-tree').querySelectorAll('[data-fqn]')].map(
      (node) => node.getAttribute('data-fqn'),
    );
    expect(fqns).toEqual(['App', 'App.Auth']);
    expect(JSON.stringify(fqns)).not.toContain('domain');
    expect(screen.getByTestId('archi-element-tree').textContent).not.toContain('domain');
  });

  it('应从侧栏进入架构页并在切回变更页时复原（分支卸载 / 挂载）', async () => {
    await restored();
    expect(screen.getByText('add-feature') !== null).toBe(true);

    fireEvent.click(screen.getByTestId('nav-architecture'));
    await waitFor(() => expect(screen.getByTestId('archi-canvas') !== null).toBe(true));
    expect(window.location.hash).toBe('#/architecture');
    expect(screen.queryByText('add-feature')).toBeNull();

    fireEvent.click(screen.getByTestId('nav-changes'));
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));
    expect(window.location.hash).toBe('#/changes');
    expect(screen.queryByTestId('archi-canvas')).toBeNull();
  });

  it('应在 archi_graph reject 时停在 #/architecture 并呈现错误态（不白屏不重定向）', async () => {
    archiReject = 'root 无效（C:）';
    window.location.hash = '#/architecture';
    render(<App />);

    await waitFor(() => expect(screen.getByTestId('archi-canvas-error') !== null).toBe(true));
    expect(screen.getByTestId('archi-canvas-error').textContent).toContain('root 无效');
    expect(window.location.hash).toBe('#/architecture');
    expect(screen.getByTestId('nav-architecture').hasAttribute('data-active')).toBe(true);

    // 切走再切回仍可用（错误不污染路由）
    fireEvent.click(screen.getByTestId('nav-changes'));
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));
    expect(window.location.hash).toBe('#/changes');
  });

  it('应在切走再切回时重发 archi_graph（挂载触发，不做跨挂载缓存）', async () => {
    window.location.hash = '#/architecture';
    render(<App />);
    await waitFor(() => expect(countOf('archi_graph')).toBe(1));

    fireEvent.click(screen.getByTestId('nav-changes'));
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

    fireEvent.click(screen.getByTestId('nav-architecture'));
    await waitFor(() => expect(countOf('archi_graph')).toBe(2));
  });

  it('应在 hash 直入 #/architecture 时零文件树取数（缺省元素树）', async () => {
    window.location.hash = '#/architecture';
    render(<App />);

    // 正锚：画布与元素树在场（缺省视图 = 元素树）
    await waitFor(() => expect(screen.getByTestId('archi-canvas') !== null).toBe(true));
    await waitFor(() => expect(screen.getByTestId('archi-element-tree') !== null).toBe(true));
    expect(countOf('archi_graph')).toBe(1);
    // 文件树懒取数：既不挂载也不取数（既不发起也不处加载态）
    expect(countOf('archi_file_tree')).toBe(0);
    expect(screen.queryByTestId('archi-file-tree-loading')).toBeNull();
    expect(screen.getByTestId('nav-architecture').hasAttribute('data-active')).toBe(true);
  });

  it('应从侧栏进入架构页时零文件树取数（第二入口）', async () => {
    await restored();
    fireEvent.click(screen.getByTestId('nav-architecture'));

    await waitFor(() => expect(screen.getByTestId('archi-canvas') !== null).toBe(true));
    await waitFor(() => expect(screen.getByTestId('archi-element-tree') !== null).toBe(true));
    expect(window.location.hash).toBe('#/architecture');
    expect(countOf('archi_graph')).toBe(1);
    expect(countOf('archi_file_tree')).toBe(0);
  });

  it('应在切走再切回后仍零文件树取数（每次挂载回落缺省元素树）', async () => {
    window.location.hash = '#/architecture';
    render(<App />);
    await waitFor(() => expect(countOf('archi_graph')).toBe(1));
    await waitFor(() => expect(screen.getByTestId('archi-element-tree') !== null).toBe(true));

    fireEvent.click(screen.getByTestId('nav-changes'));
    await waitFor(() => expect(screen.getByText('add-feature') !== null).toBe(true));

    // 第二次挂载：左栏仍回落缺省元素树，图重新取数（不做跨挂载缓存）
    fireEvent.click(screen.getByTestId('nav-architecture'));
    await waitFor(() => expect(countOf('archi_graph')).toBe(2));
    await waitFor(() => expect(screen.getByTestId('archi-element-tree') !== null).toBe(true));
    expect(countOf('archi_file_tree')).toBe(0);
  });

  it('收起态下新增架构 Agent 面板不引入会话取数（invoke 序列按 filter 口径稳定）', async () => {
    window.location.hash = '#/architecture';
    render(<App />);

    await waitFor(() => expect(screen.getByTestId('archi-chat-rail') !== null).toBe(true));
    expect(
      commandsExceptEnvironment().filter((name) =>
        [
          'list_archi_chat_sessions',
          'session_detail',
          'agent_session_transcript',
          'agent_session_watch',
          'agent_start',
        ].includes(name),
      ),
      '收起态零会话取数（新增面板不改变壳层 invoke 序列）',
    ).toEqual([]);
    expect(countOf('archi_graph')).toBe(1);
  });
});

// ---------------------------------------------------------------------------
// 壳态收件箱入口（desktop-notification-hub）：铃铛随壳态挂载、欢迎态不挂、
// 订阅失败静默（不阻断壳、零错误 toast）
// ---------------------------------------------------------------------------

describe('App：顶栏收件箱入口（desktop-notification-hub）', () => {
  beforeEach(() => {
    window.location.hash = '';
    getVersionMock.mockReset();
    getVersionMock.mockResolvedValue('0.1.0');
    invokeMock.mockReset();
    mockIpc();
    toast.dismiss();
  });

  it('壳态渲染后铃铛在场且订阅恰一次（既有壳层取数次数不变）', async () => {
    await restored();

    expect(screen.getByRole('button', { name: '通知' }) !== null).toBe(true);
    expect(countOf('notification_subscribe')).toBe(1);
    expect(countOf('app_environment')).toBe(1);
    expect(countOf('list_workspaces')).toBe(1);
    expect(countOf('list_changes')).toBe(1);
    // 既有 <Toaster /> 单点零改动：本用例全程零 toast（DOM 无 toast 节点）
    expect(document.querySelectorAll('[data-sonner-toast]').length).toBe(0);
  });

  it('欢迎态（root 为 null）不挂铃铛且零订阅调用', async () => {
    remaining = [];
    render(<App />);
    await waitFor(() => expect(screen.getByText('添加新文件夹') !== null).toBe(true));
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 10));
    });

    expect(screen.queryByRole('button', { name: '通知' })).toBeNull();
    expect(countOf('notification_subscribe')).toBe(0);
  });

  it('订阅失败静默：壳照常渲染、零错误 toast、零白屏', async () => {
    subscribeReject = 'IPC 不可达';
    await restored();

    // 壳态完整：侧栏工作区选择器 + 列表视图 + 顶栏仍在
    expect(workspaceTrigger() !== null).toBe(true);
    expect(screen.getByText('add-feature') !== null).toBe(true);
    expect(screen.getByRole('button', { name: '通知' }) !== null).toBe(true);
    expect(document.querySelectorAll('[data-sonner-toast]').length).toBe(0);
    // 订阅失败不进 error 态：徽标缺席但铃铛仍可点
    expect(screen.queryByTestId('notification-badge')).toBeNull();
  });

  it('跨根通知行：先切根（零 workspace 动作命令）再跳 /changes/<id>，随后 list_changes 以新根取数', async () => {
    await restored();

    // 收件箱 fixture：一条归属另一工作区（root = SECOND）的事件通知
    inboxItems = [
      {
        id: 'run:r9:finished',
        kind: 'event',
        level: 'warning',
        message: '变更「add-feature」停在 archive 前等你确认',
        body: null,
        root: SECOND.root,
        sourceRef: CHANGE_ID,
        createdAt: 1_727_000_000_000,
      },
    ];

    // 打开抽屉即拉首屏（权威补拉），行按后端返回序呈现
    fireEvent.click(screen.getByRole('button', { name: '通知' }));
    const [row] = await screen.findAllByTestId('notification-item');
    expect(countOf('notification_list')).toBe(1);

    fireEvent.click(row);

    // 先切根再跳转：路由以 change id 寻址落详情
    await waitFor(() => expect(window.location.hash).toBe(`#/changes/${CHANGE_ID}`));
    // 切根是本地状态切换：零 workspace 动作命令
    expect(countOf('add_workspace')).toBe(0);
    expect(countOf('remove_workspace')).toBe(0);
    // 跳转后的取数以新根发起（detail 面 root 段即通知的 root）
    await waitFor(() => {
      const lastDetail = invokeMock.mock.calls
        .filter(([name]) => name === 'get_change_detail')
        .at(-1);
      expect(lastDetail).toEqual(['get_change_detail', { root: SECOND.root, id: CHANGE_ID }]);
    });

    // 随后回清单：list_changes 以新根取数（根切换对新根全链生效）
    fireEvent.click(screen.getByTestId('nav-changes'));
    await waitFor(() => {
      const lastListChanges = invokeMock.mock.calls
        .filter(([name]) => name === 'list_changes')
        .at(-1);
      expect(lastListChanges).toEqual(['list_changes', { root: SECOND.root }]);
    });
  });
});

describe('App：本变更夹具换形（api 三态与旧字段零命中）', () => {
  it('ARCHI_ELEMENTS 夹具为换形后 api 三态字符串（null / "none"），无旧字段', () => {
    expect(ARCHI_ELEMENTS.map((element) => element.api)).toEqual([null, 'none']);
    for (const element of ARCHI_ELEMENTS) {
      expect(element.api === null || typeof element.api === 'string').toBe(true);
    }
  });

  it('api 三态（null / "none" / 路径）均可表达且不依赖旧字段', () => {
    const probes: Array<string | null> = [null, 'none', 'src/auth/src/lib.i.rs'];
    for (const api of probes) {
      const element: ArchiElement = { ...ARCHI_ELEMENTS[1], api };
      expect(element.api).toBe(api);
    }
    const detail = moduleDetailOf('App.Auth');
    expect(detail.api).toEqual({ contractPath: null, apiPath: null });
    expect('categories' in detail.assets.interface).toBe(false);
    expect(detail.assets.interface.path ?? '').not.toContain('schema.json');
  });

  it('旧字段零命中：夹具不含 categories / schemaPath / generatedPath / mismatched / missing', () => {
    const serialized = JSON.stringify({
      elements: ARCHI_ELEMENTS,
      detail: moduleDetailOf('App.Auth'),
    });
    for (const retired of ['categories', 'schemaPath', 'generatedPath', 'mismatched', 'missing']) {
      expect(serialized, `夹具零 ${retired}`).not.toContain(retired);
    }
  });
});
