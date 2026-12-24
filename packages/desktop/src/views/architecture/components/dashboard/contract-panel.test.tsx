import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { renderToStaticMarkup } from 'react-dom/server';
import { toast } from 'sonner';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import { Toaster } from '@/components/ui/sonner';
import type { ArchiApiCheck, ArchiApiFinding } from '@/types/generated/bindings';

import { ContractPanel, type ContractPanelProps } from './contract-panel';

/**
 * `ContractPanel` 单测：两轴并列与各自计数（零跨轴合计）、两列分组与组内计数、chip 由
 * 数据派生与过滤、条目点击 = 聚焦、路径行经 `FileViewer` + `read_file`、状态词两向、
 * 整理格式二次确认与调用序、`full` 零整理入口与只读提示、`meta` 头部短摘要。
 *
 * 进程边界 mock：`@tauri-apps/api/core` 的 `invoke`，按命令名分发 `archi_api_check` /
 * `archi_api_format` / `read_file`。`useArchiApiCheck` / `FileViewer` / `StandardDialog` /
 * `sonner` 的 `<Toaster />` 均真实渲染（确认文案与 toast 内容是被测面）。
 *
 * 查询锚点一律 `data-testid` / `data-axis` / `data-kind` / `data-category` / `data-source`。
 */

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

const ROOT = '/ws';

/** 协议对账 DTO 夹具（两列缺省空；头部载元取不含「6」的形态）。 */
function apiCheck(overrides: Partial<ArchiApiCheck> = {}): ArchiApiCheck {
  return {
    meta: { toolVersion: '0.1.0', commonDigest: `sha256:${'b'.repeat(64)}` },
    unformatted: [],
    orphaned: [],
    ...overrides,
  };
}

/** 判据夹具。 */
function finding(overrides: Partial<ArchiApiFinding> = {}): ArchiApiFinding {
  return {
    kind: 'apiRelationMismatch',
    category: 'relation',
    element: 'App.Auth',
    target: 'login',
    message: '关系名字不在协议声明集',
    occurrences: [{ file: 'src/auth/lib.rs', line: 3, specifier: null, typeOnly: false }],
    ...overrides,
  };
}

/** 后端 `FileSlice` 的最小书面形状。 */
function sliceOf(content: string) {
  return {
    content,
    stat: { size: content.length, modifiedMs: null, isFile: true, isDir: false },
    offset: 0,
    nextOffset: content.length,
    truncated: false,
    encoding: 'utf8',
  };
}

/** 缺省取数实现：`archi_api_check` 回传入 DTO、`archi_api_format` 回全 written。 */
function serve(check: ArchiApiCheck | Error): void {
  invokeMock.mockImplementation((command: string) => {
    if (command === 'archi_api_check') {
      return check instanceof Error ? Promise.reject(check) : Promise.resolve(check);
    }
    if (command === 'archi_api_format') {
      return Promise.resolve({ written: ['a.i.rs'], unchanged: [] });
    }
    if (command === 'read_file') return Promise.resolve(sliceOf('// 协议\n'));
    if (command === 'notification_record') return Promise.resolve(null);
    return Promise.reject(new Error(`未预期命令: ${command}`));
  });
}

/** 渲染面板（+ 真实 `<Toaster />`），返回 `onFocus` 观察器。 */
function renderPanel(overrides: Partial<ContractPanelProps> = {}) {
  const onFocus = vi.fn();
  const props: ContractPanelProps = {
    root: ROOT,
    mode: 'incremental',
    findings: [],
    onFocus,
    ...overrides,
  };
  render(
    <>
      <ContractPanel {...props} />
      <Toaster />
    </>,
  );
  return { onFocus };
}

function axis(axisName: 'artifacts' | 'findings'): HTMLElement {
  return screen.getByTestId(`archi-contract-axis-${axisName}`);
}

function itemsIn(axisName: 'artifacts' | 'findings'): HTMLElement[] {
  return within(axis(axisName)).queryAllByTestId('archi-contract-item');
}

/** 读组件源码（源码自证用例的取数面）。 */
function sourceOf(relativePath: string): string {
  return readFileSync(resolve(process.cwd(), relativePath), 'utf8');
}

const CONTRACT_PANEL_SOURCE = 'src/views/architecture/components/dashboard/contract-panel.tsx';

beforeEach(() => {
  invokeMock.mockReset();
  toast.dismiss();
  serve(apiCheck());
});

afterEach(() => {
  cleanup();
  toast.dismiss();
});

// ---------------------------------------------------------------------------
// 两轴并列 / 两列 / chip
// ---------------------------------------------------------------------------

describe('ContractPanel：两轴并列', () => {
  it('应分轴计数且零跨轴合计（上轴协议对账、下轴判据各自取值）', async () => {
    serve(apiCheck({ unformatted: ['m.i.rs'], orphaned: ['o.i.ts'] }));
    renderPanel({
      findings: [
        finding({ category: 'entry' }),
        finding({ category: 'protocol' }),
        finding({ category: 'protocol' }),
      ],
    });
    await waitFor(() => expect(itemsIn('artifacts')).toHaveLength(2));

    expect(axis('artifacts').textContent).toContain('协议对账（2）');
    expect(axis('findings').textContent).toContain('判据（3）');
    expect(document.body.textContent).not.toContain('（5）');
  });

  it('应两列呈现且组内计数随数据（某列空即计数 0 且零条目）', async () => {
    serve(apiCheck({ unformatted: ['m1.i.rs', 'm2.i.rs'], orphaned: [] }));
    renderPanel();
    await waitFor(() => expect(itemsIn('artifacts')).toHaveLength(2));

    expect(axis('artifacts').textContent).toContain('未刷格式 2');
    expect(axis('artifacts').textContent).toContain('孤儿 0');
    expect(
      itemsIn('artifacts').filter((item) => item.getAttribute('data-kind') === 'unformatted'),
    ).toHaveLength(2);
  });

  it('上区两列应为 unformatted / orphaned 且 mismatched / missing 零命中', async () => {
    serve(apiCheck({ unformatted: ['m.i.rs'], orphaned: ['o.i.ts'] }));
    renderPanel();
    await waitFor(() => expect(itemsIn('artifacts')).toHaveLength(2));

    const check = apiCheck();
    expect('mismatched' in check).toBe(false);
    expect('missing' in check).toBe(false);
    const text = axis('artifacts').textContent ?? '';
    expect(text).toContain('未刷格式 1');
    expect(text).toContain('孤儿 1');
    expect(text).not.toContain('不符');
    expect(text).not.toContain('缺失');
    const source = sourceOf(CONTRACT_PANEL_SOURCE);
    expect(source).not.toContain('mismatched');
    expect(source).not.toContain('missing');
  });

  it('下区 chip 由 apiFindings 派生：protocol / api 在场、constructor / schema 零命中', async () => {
    renderPanel({
      findings: [
        finding({ category: 'protocol' }),
        finding({ category: 'api' }),
        finding({ category: 'relation' }),
      ],
    });
    const chips = await screen.findAllByTestId('archi-contract-chip');
    const names = chips.map((chip) => chip.getAttribute('data-category'));
    expect(names).toContain('protocol');
    expect(names).toContain('api');
    expect(names).not.toContain('constructor');
    expect(names).not.toContain('schema');
    const source = sourceOf(CONTRACT_PANEL_SOURCE);
    expect(source).not.toContain('constructor');
    expect(source).not.toContain('schema');
  });

  it('应由数据派生 chip（去重 + 排序 + 零计数类别不渲）', async () => {
    renderPanel({
      findings: [
        finding({ category: 'protocol' }),
        finding({ category: 'api' }),
        finding({ category: 'protocol' }),
      ],
    });
    const chips = await screen.findAllByTestId('archi-contract-chip');
    expect(chips.map((chip) => chip.getAttribute('data-category'))).toEqual(['api', 'protocol']);
    expect(chips.map((chip) => chip.textContent)).toEqual(['api 1', 'protocol 2']);
  });

  it('应在 findings = [] 时零 chip 零条目且不崩', async () => {
    renderPanel({ findings: [] });
    await waitFor(() => expect(axis('findings')).toBeTruthy());
    expect(screen.queryAllByTestId('archi-contract-chip')).toHaveLength(0);
    expect(axis('findings').textContent).toContain('无契约判据');
  });

  it('应支持 chip 过滤与取消（再点同 chip 恢复全量）', async () => {
    renderPanel({
      findings: [finding({ category: 'api' }), finding({ category: 'protocol' })],
    });
    const chips = await screen.findAllByTestId('archi-contract-chip');
    const apiChip = chips.find((chip) => chip.getAttribute('data-category') === 'api');
    expect(apiChip).toBeTruthy();
    apiChip?.click();
    await waitFor(() => expect(itemsIn('findings')).toHaveLength(1));
    expect(itemsIn('findings')[0]?.getAttribute('data-kind')).toBe('apiRelationMismatch');
    apiChip?.click();
    await waitFor(() => expect(itemsIn('findings')).toHaveLength(2));
  });
});

// ---------------------------------------------------------------------------
// 条目交互
// ---------------------------------------------------------------------------

describe('ContractPanel：条目交互', () => {
  it('应在判据条目点击时调一次 onFocus（实参为该条的 element）', async () => {
    const { onFocus } = renderPanel({ findings: [finding({ element: 'App.Auth' })] });
    const [item] = await waitFor(() => {
      const items = itemsIn('findings');
      expect(items).toHaveLength(1);
      return items;
    });
    item?.click();
    expect(onFocus).toHaveBeenCalledTimes(1);
    expect(onFocus).toHaveBeenCalledWith('App.Auth');
  });

  it('应对 element = null 的判据只渲文本、点击零 onFocus', async () => {
    const { onFocus } = renderPanel({ findings: [finding({ element: null })] });
    const [item] = await waitFor(() => {
      const items = itemsIn('findings');
      expect(items).toHaveLength(1);
      return items;
    });
    item?.click();
    expect(onFocus).not.toHaveBeenCalled();
  });

  it('应在协议条目「打开」时经 FileViewer 触达 read_file', async () => {
    serve(apiCheck({ unformatted: ['src/a/lib.i.rs'] }));
    renderPanel();
    const [row] = await waitFor(() => {
      const rows = itemsIn('artifacts');
      expect(rows).toHaveLength(1);
      return rows;
    });
    const button = within(row as HTMLElement).getByRole('button', { name: '打开' });
    button.click();
    await waitFor(() => {
      const readCalls = invokeMock.mock.calls.filter(([name]) => name === 'read_file');
      expect(readCalls.length).toBeGreaterThan(0);
    });
    const readCall = invokeMock.mock.calls.find(([name]) => name === 'read_file');
    expect((readCall?.[1] as { path?: string } | undefined)?.path).toBe(`${ROOT}/src/a/lib.i.rs`);
  });
});

// ---------------------------------------------------------------------------
// 状态矩阵
// ---------------------------------------------------------------------------

describe('ContractPanel：状态矩阵', () => {
  it('应在零差异零判据时渲「协议格式已对齐，判据 0 条」', async () => {
    renderPanel();
    await waitFor(() =>
      expect(screen.getByTestId('archi-contract-status').textContent).toContain(
        '协议格式已对齐，判据 0 条',
      ),
    );
  });

  it('应在差异非零且判据空时零状态词', async () => {
    serve(apiCheck({ unformatted: ['m.i.rs'] }));
    renderPanel();
    await waitFor(() => expect(itemsIn('artifacts')).toHaveLength(1));
    expect(screen.queryByTestId('archi-contract-status')).toBeNull();
  });

  it('应在差异全 0 而判据非空时零状态词', async () => {
    renderPanel({ findings: [finding()] });
    await waitFor(() => expect(itemsIn('findings')).toHaveLength(1));
    expect(screen.queryByTestId('archi-contract-status')).toBeNull();
  });

  it('应在检查失败时渲行内错误且不渲状态词', async () => {
    serve(new Error('模型读不出来'));
    renderPanel();
    await waitFor(() => expect(screen.getByTestId('archi-contract-error')).toBeTruthy());
    const error = screen.getByTestId('archi-contract-error');
    expect(error.getAttribute('data-source')).toBe('check');
    expect(error.textContent).toContain('模型读不出来');
    expect(screen.queryByTestId('archi-contract-status')).toBeNull();
  });

  it('应在 root = null 时渲「无工作区根」且零 invoke', async () => {
    renderPanel({ root: null });
    await waitFor(() =>
      expect(screen.getByTestId('archi-contract-status').textContent).toContain('无工作区根'),
    );
    expect(invokeMock.mock.calls.filter(([name]) => name === 'archi_api_check')).toHaveLength(0);
  });

  it('首帧未载入态应渲「解析中…」', () => {
    const html = renderToStaticMarkup(
      <ContractPanel findings={[]} mode="incremental" onFocus={() => {}} root={ROOT} />,
    );
    expect(html).toContain('解析中…');
  });
});

// ---------------------------------------------------------------------------
// 整理格式交互
// ---------------------------------------------------------------------------

describe('ContractPanel：整理格式交互', () => {
  it('应在 incremental 下渲染可用的「整理格式」且零只读提示', async () => {
    renderPanel();
    await waitFor(() => expect(screen.getByTestId('archi-contract-format')).toBeTruthy());
    expect(screen.queryByTestId('archi-contract-readonly')).toBeNull();
  });

  it('应在 full 下零整理入口且出一行只读提示', async () => {
    renderPanel({ mode: 'full' });
    await waitFor(() => expect(screen.getByTestId('archi-contract-readonly')).toBeTruthy());
    expect(screen.queryByTestId('archi-contract-format')).toBeNull();
    expect(screen.getByTestId('archi-contract-readonly').textContent).toBe(
      '整理格式需开 change，或让左侧会话调用工具',
    );
  });

  it('应走二次确认 → 写盘一次 → 复检一次（对话框三件文案齐备）', async () => {
    serve(apiCheck({ unformatted: ['m.i.rs'], orphaned: ['o.i.ts'] }));
    renderPanel();
    await waitFor(() => expect(screen.getByTestId('archi-contract-format')).toBeTruthy());
    const button = screen.getByTestId('archi-contract-format');
    fireEvent.click(button);
    await waitFor(() => expect(screen.getByText(/将改写 1 份协议文件的头注释块/)).toBeTruthy());
    expect(screen.getByText(/保留 1 份孤儿协议不做处理/)).toBeTruthy();
    expect(screen.getByText(/写盘非原子/)).toBeTruthy();

    const before = invokeMock.mock.calls.filter(([name]) => name === 'archi_api_check').length;
    const confirm = screen.getByRole('button', { name: '提交' });
    fireEvent.click(confirm);
    await waitFor(() =>
      expect(invokeMock.mock.calls.filter(([name]) => name === 'archi_api_format')).toHaveLength(1),
    );
    await waitFor(() =>
      expect(invokeMock.mock.calls.filter(([name]) => name === 'archi_api_check').length).toBe(
        before + 1,
      ),
    );
    await waitFor(() =>
      expect(document.querySelector('[data-sonner-toast]')?.textContent ?? '').toContain(
        '改写 1 份 / 未变 0 份',
      ),
    );
  });

  it('取消二次确认后应零 archiApiFormat 调用且面板维持原差异', async () => {
    serve(apiCheck({ unformatted: ['m.i.rs'], orphaned: ['o.i.ts'] }));
    renderPanel();
    await waitFor(() => expect(itemsIn('artifacts')).toHaveLength(2));
    fireEvent.click(screen.getByTestId('archi-contract-format'));
    await waitFor(() => expect(screen.getByText(/将改写 1 份协议文件的头注释块/)).toBeTruthy());
    fireEvent.click(screen.getByRole('button', { name: '取消' }));
    await waitFor(() => expect(screen.queryByText(/将改写 1 份协议文件的头注释块/)).toBeNull());
    expect(invokeMock.mock.calls.filter(([name]) => name === 'archi_api_format')).toHaveLength(0);
    expect(itemsIn('artifacts')).toHaveLength(2);
  });

  it('整理进行中应禁用整理与检查按钮且连点零第二次写盘（禁并发）', async () => {
    serve(apiCheck({ unformatted: ['m.i.rs'] }));
    renderPanel();
    await waitFor(() => expect(screen.getByTestId('archi-contract-format')).toBeTruthy());
    const pending: ((outcome: unknown) => void)[] = [];
    const base = invokeMock.getMockImplementation();
    invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
      if (command === 'archi_api_format') {
        return new Promise<unknown>((resolve) => {
          pending.push((outcome: unknown) => resolve(outcome));
        });
      }
      return base?.(command, params);
    });

    fireEvent.click(screen.getByTestId('archi-contract-format'));
    await waitFor(() => expect(screen.getByText(/将改写 1 份协议文件的头注释块/)).toBeTruthy());
    fireEvent.click(screen.getByRole('button', { name: '提交' }));
    await waitFor(() => expect(pending).toHaveLength(1));
    await waitFor(() =>
      expect((screen.getByTestId('archi-contract-format') as HTMLButtonElement).disabled).toBe(
        true,
      ),
    );
    expect((screen.getByTestId('archi-contract-check') as HTMLButtonElement).disabled).toBe(true);

    fireEvent.click(screen.getByTestId('archi-contract-format'));
    fireEvent.click(screen.getByTestId('archi-contract-check'));
    expect(invokeMock.mock.calls.filter(([name]) => name === 'archi_api_format')).toHaveLength(1);

    await act(async () => {
      pending[0]?.({ written: ['m.i.rs'], unchanged: [] });
    });
    await waitFor(() =>
      expect((screen.getByTestId('archi-contract-format') as HTMLButtonElement).disabled).toBe(
        false,
      ),
    );
  });

  it('unformatted = 0 时入口降级：仍在位、确认文案改写 0 份且保留孤儿不做处理', async () => {
    serve(apiCheck({ unformatted: [], orphaned: ['o.i.ts'] }));
    renderPanel();
    await waitFor(() => expect(screen.getByTestId('archi-contract-format')).toBeTruthy());
    expect((screen.getByTestId('archi-contract-format') as HTMLButtonElement).disabled).toBe(false);
    fireEvent.click(screen.getByTestId('archi-contract-format'));
    await waitFor(() => expect(screen.getByText(/将改写 0 份协议文件的头注释块/)).toBeTruthy());
    expect(screen.getByText(/保留 1 份孤儿协议不做处理/)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '取消' }));
    expect(invokeMock.mock.calls.filter(([name]) => name === 'archi_api_format')).toHaveLength(0);
    expect(itemsIn('artifacts')).toHaveLength(1);
  });

  it('应在整理失败时顶部回显且错误块与检查错误分挂不同 data-source（失败零重跑）', async () => {
    serve(apiCheck({ unformatted: ['m.i.rs'] }));
    renderPanel();
    await waitFor(() => expect(screen.getByTestId('archi-contract-format')).toBeTruthy());
    const checksBeforeFailure = invokeMock.mock.calls.filter(
      ([name]) => name === 'archi_api_check',
    ).length;
    invokeMock.mockImplementation((command: string) => {
      if (command === 'archi_api_check')
        return Promise.resolve(apiCheck({ unformatted: ['m.i.rs'] }));
      if (command === 'archi_api_format') return Promise.reject(new Error('写盘失败'));
      return Promise.resolve(null);
    });
    fireEvent.click(screen.getByTestId('archi-contract-format'));
    await waitFor(() => expect(screen.getByText(/将改写 1 份协议文件的头注释块/)).toBeTruthy());
    fireEvent.click(screen.getByRole('button', { name: '提交' }));
    await waitFor(() =>
      expect(screen.getByTestId('archi-contract-error').textContent).toContain('整理失败'),
    );
    const error = screen.getByTestId('archi-contract-error');
    expect(error.getAttribute('data-source')).toBe('format');
    expect(invokeMock.mock.calls.filter(([name]) => name === 'archi_api_check').length).toBe(
      checksBeforeFailure,
    );
    await waitFor(() =>
      expect((screen.getByTestId('archi-contract-format') as HTMLButtonElement).disabled).toBe(
        false,
      ),
    );
  });

  it('archiApiGenerate 零命中：组件源码与调用计数均指向 archiApiFormat', async () => {
    serve(apiCheck({ unformatted: ['m.i.rs'] }));
    renderPanel();
    await waitFor(() => expect(screen.getByTestId('archi-contract-format')).toBeTruthy());
    expect(invokeMock.mock.calls.filter(([name]) => name === 'archiApiGenerate')).toHaveLength(0);
    const source = sourceOf(CONTRACT_PANEL_SOURCE);
    expect(source).not.toContain('archiApiGenerate');
    expect(source).toContain('archiApiFormat');
  });
});

// ---------------------------------------------------------------------------
// 头部与边界
// ---------------------------------------------------------------------------

describe('ContractPanel：头部与边界', () => {
  it('应在头部呈现工具版本与规则摘要前 12 位（不渲 64 位全量）', async () => {
    renderPanel();
    await waitFor(() => expect(screen.getByText(/协议面 0\.1\.0/)).toBeTruthy());
    const text = document.body.textContent ?? '';
    expect(text).toContain('b'.repeat(12));
    expect(text).not.toContain('b'.repeat(13));
  });

  it('应只取 archi_api_check（零 archi_graph / archi_module / archi_drift）', async () => {
    renderPanel();
    await waitFor(() => expect(axis('artifacts')).toBeTruthy());
    const names = new Set(invokeMock.mock.calls.map(([name]) => name));
    expect(names.has('archi_api_check')).toBe(true);
    for (const forbidden of ['archi_graph', 'archi_module', 'archi_drift']) {
      expect(names.has(forbidden)).toBe(false);
    }
  });
});
