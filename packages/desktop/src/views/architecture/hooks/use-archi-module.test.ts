import { act, renderHook, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type { ArchiModuleDetail } from '../../../types/generated/bindings';
import { useArchiModule } from './use-archi-module';

/**
 * `useArchiModule` 单测（AC-6 / AC-18）：`fqn` 变化即重取、`null` 不发 invoke、
 * 错误面落 `error`、零 watch 零轮询。文档正文取数归 `components/file` 的
 * `FileViewer`（其自身单测覆盖）。
 *
 * 进程边界 mock：`@tauri-apps/api/core` 的 `invoke`（按命令名分发 fixture）。
 */

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

/** 元素详情 fixture（含邻接 / 子元素 / 文档）。 */
function detailOf(fqn: string): ArchiModuleDetail {
  return {
    element: {
      fqn,
      kind: 'composite',
      api: 'declared',
      path: ['./src/auth/'],
      summary: '认证域',
      metadata: { owner: 'core' },
      modelFile: '.dev-team/architecture/graph/model/01-core.toml',
      modelLine: 6,
      entry: null,
      doc: null,
      mark: 'none',
    },
    dependsOn: [{ target: 'App.Billing', description: '认证调用计费' }],
    dependedBy: [],
    children: [`${fqn}.Token`],
    doc: null,
    api: { status: 'declared', contractPath: null, schemaPath: null, generatedPath: null },
    resolvedEntry: { path: null, absence: 'undeclared', problem: '未声明 `entry`' },
    fileHash: 'sha256:0f'.padEnd(71, '0'),
    assets: {
      topology: {
        file: '.dev-team/architecture/graph/model/01-core.toml',
        line: 6,
        out: 0,
        in: 0,
      },
      interface: {
        path: null,
        present: false,
        bytes: 0,
        ops: [],
        classes: [],
        types: [],
        reexports: [],
        categories: {},
        abstract: '',
        reexportedAs: [],
      },
      doc: {
        path: null,
        present: false,
        bytes: 0,
        lines: 0,
        headings: [],
      },
    },
    reading: 'none',
  };
}

function callsOf(command: string): Record<string, unknown>[] {
  return invokeMock.mock.calls
    .filter(([name]) => name === command)
    .map(([, params]) => (params ?? {}) as Record<string, unknown>);
}

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    if (command === 'archi_module') {
      const element = typeof params?.element === 'string' ? params.element : '';
      return Promise.resolve(detailOf(element));
    }
    return Promise.reject(new Error(`未预期命令: ${command}`));
  });
});

/** 按命令名分发 `archi_module`，响应体在 `detailOf` 基础上打补丁（其余命令一律拒绝）。 */
function serveDetail(patch: Partial<ArchiModuleDetail>): void {
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    if (command !== 'archi_module') return Promise.reject(new Error(`未预期命令: ${command}`));
    const element = typeof params?.element === 'string' ? params.element : '';
    return Promise.resolve({ ...detailOf(element), ...patch });
  });
}

/** `resolvedEntry` 三态投影（`absence` 两值 + `null`）：hook 只搬运，零词表判定。 */
const RESOLVED_ENTRY_STATES: [string, ArchiModuleDetail['resolvedEntry']][] = [
  [
    '未声明 ⇒ undeclared + problem 非空',
    {
      path: null,
      absence: 'undeclared',
      problem: '未声明 `entry`（设计阶段；写 `entry = "none"` 可明说无入口）',
    },
  ],
  [
    'entry = "none" ⇒ disabled 且 problem 为 null',
    { path: null, absence: 'disabled', problem: null },
  ],
  [
    '有值 ⇒ path 非空且 absence 为 null',
    { path: 'crates/x/src/lib.rs', absence: null, problem: null },
  ],
];

describe('useArchiModule 入口投影透传', () => {
  it.each(RESOLVED_ENTRY_STATES)('应原样透传（%s）', async (_label, resolvedEntry) => {
    serveDetail({ resolvedEntry });
    const { result } = renderHook(() => useArchiModule('C:\\demo\\alpha', 'App.Auth'));

    await waitFor(() => expect(result.current.detail).not.toBeNull());
    expect(result.current.detail?.resolvedEntry).toEqual(resolvedEntry);
    // 三字段恒在场（`null` 不省键）；`via` 已退役，键面零残留
    expect(Object.keys(result.current.detail!.resolvedEntry)).toEqual([
      'path',
      'absence',
      'problem',
    ]);
    expect(JSON.stringify(result.current.detail)).not.toContain('"via"');
  });

  it('边界：interface.categories 六键随响应透传（hook 不裁剪字段）', async () => {
    const categories: Record<string, number> = {
      class: 2,
      enum: 1,
      object: 3,
      reexport: 4,
      scalar: 1,
      variant: 2,
    };
    const base = detailOf('App.Auth');
    serveDetail({
      assets: {
        ...base.assets,
        interface: {
          ...base.assets.interface,
          path: '.dev-team/architecture/models/App.Auth.schema.json',
          present: true,
          bytes: 1819,
          ops: ['is_fqn'],
          classes: [],
          types: ['App.Auth.Token'],
          reexports: ['archi::ElementKind'],
          categories,
          abstract: '认证域契约',
        },
      },
    });

    const { result } = renderHook(() => useArchiModule('C:\\demo\\alpha', 'App.Auth'));
    await waitFor(() => expect(result.current.detail).not.toBeNull());
    expect(result.current.detail?.assets.interface.categories).toEqual(categories);
    expect(Object.keys(result.current.detail!.assets.interface.categories)).toHaveLength(6);
    // 同趟遍历的三列互不吞并（`types` / `reexports` / `categories` 各自在场）
    expect(result.current.detail?.assets.interface.types).toEqual(['App.Auth.Token']);
    expect(result.current.detail?.assets.interface.reexports).toEqual(['archi::ElementKind']);
  });
});

describe('useArchiModule 取数', () => {
  it('应在 root 与 fqn 均在场时发起一次 archi_module 并落地详情', async () => {
    const { result } = renderHook(() => useArchiModule('C:\\demo\\alpha', 'App.Auth'));

    await waitFor(() => expect(result.current.detail).not.toBeNull());
    expect(result.current.detail?.element.fqn).toBe('App.Auth');
    expect(result.current.detail?.dependsOn).toHaveLength(1);
    expect(result.current.detail?.doc).toBeNull();
    const calls = callsOf('archi_module');
    expect(calls).toHaveLength(1);
    expect(calls[0]).toEqual({ root: 'C:\\demo\\alpha', element: 'App.Auth' });
  });

  it('应在 fqn 或 root 变化时重发，同一 fqn 重渲不重复 invoke', async () => {
    const { result, rerender } = renderHook(
      ({ root, fqn }: { root: string; fqn: string }) => useArchiModule(root, fqn),
      { initialProps: { root: 'C:demoalpha', fqn: 'App.Auth' } },
    );
    await waitFor(() => expect(result.current.detail).not.toBeNull());

    rerender({ root: 'C:demoalpha', fqn: 'App.Billing' });
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(2));
    expect(callsOf('archi_module')[1]).toEqual({
      root: 'C:demoalpha',
      element: 'App.Billing',
    });

    rerender({ root: 'C:demo\beta', fqn: 'App.Billing' });
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(3));
    expect(callsOf('archi_module')[2]).toEqual({
      root: 'C:demo\beta',
      element: 'App.Billing',
    });

    // 同一 (root, fqn) 重渲不重复取数
    rerender({ root: 'C:demo\beta', fqn: 'App.Billing' });
    await act(async () => {
      await Promise.resolve();
    });
    expect(callsOf('archi_module')).toHaveLength(3);
  });

  it('应在 fqn 或 root 为 null 时不发 invoke 且 detail 为 null', async () => {
    const onlyFqnNull = renderHook(() => useArchiModule('C:\\demo\\alpha', null));
    const onlyRootNull = renderHook(() => useArchiModule(null, 'App.Auth'));
    const bothNull = renderHook(() => useArchiModule(null, null));
    await act(async () => {
      await Promise.resolve();
    });
    expect(callsOf('archi_module')).toHaveLength(0);
    expect(onlyFqnNull.result.current.detail).toBeNull();
    expect(onlyRootNull.result.current.detail).toBeNull();
    expect(bothNull.result.current.detail).toBeNull();
  });

  it('应把 reject 收进 error 并在切到有效 fqn 后清空', async () => {
    invokeMock.mockImplementationOnce(() => Promise.reject(new Error('元素不存在：App.Missing')));
    const { result, rerender } = renderHook(
      ({ fqn }: { fqn: string }) => useArchiModule('C:\\demo\\alpha', fqn),
      { initialProps: { fqn: 'App.Missing' } },
    );
    await waitFor(() => expect(result.current.error).not.toBeNull());
    expect(result.current.error).toContain('元素不存在');
    expect(result.current.detail).toBeNull();
    expect(result.current.loading).toBe(false);

    rerender({ fqn: 'App.Auth' });
    // 等待信号取「成功后才有」的详情：`error` 在 effect 起始即同步清空，
    // 以它作信号会在成功分支落状态前通过（与 use-archi-graph 同源竞态）。
    await waitFor(() => expect(result.current.detail).not.toBeNull());
    expect(result.current.error).toBeNull();
    expect(result.current.detail?.element.fqn).toBe('App.Auth');
  });
});

describe('useArchiModule 加载态与竞态', () => {
  it('应在新 fqn 取数未回时置空 detail 并保持 loading（不展示上一元素详情）', async () => {
    const pending: ((detail: ArchiModuleDetail) => void)[] = [];
    invokeMock.mockReset();
    invokeMock.mockImplementation(
      () =>
        new Promise<ArchiModuleDetail>((resolve) => {
          pending.push(resolve);
        }),
    );
    const { result, rerender } = renderHook(
      ({ fqn }: { fqn: string }) => useArchiModule('C:\\demo\\alpha', fqn),
      { initialProps: { fqn: 'App.Auth' } },
    );

    await act(async () => {
      pending[0]?.(detailOf('App.Auth'));
    });
    await waitFor(() => expect(result.current.detail?.element.fqn).toBe('App.Auth'));
    expect(result.current.loading).toBe(false);

    rerender({ fqn: 'App.Billing' });
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(2));
    expect(result.current.loading).toBe(true);
    expect(result.current.detail).toBeNull();

    await act(async () => {
      pending[1]?.(detailOf('App.Billing'));
    });
    await waitFor(() => expect(result.current.detail?.element.fqn).toBe('App.Billing'));
    expect(result.current.loading).toBe(false);
    expect(result.current.error).toBeNull();
  });

  it('应丢弃被替换请求的迟到应答（旧 fqn 结果不覆盖新 fqn 详情）', async () => {
    const pending: ((detail: ArchiModuleDetail) => void)[] = [];
    invokeMock.mockReset();
    invokeMock.mockImplementation(
      () =>
        new Promise<ArchiModuleDetail>((resolve) => {
          pending.push(resolve);
        }),
    );
    const { result, rerender } = renderHook(
      ({ fqn }: { fqn: string }) => useArchiModule('C:\\demo\\alpha', fqn),
      { initialProps: { fqn: 'App.Auth' } },
    );
    rerender({ fqn: 'App.Billing' });
    await waitFor(() => expect(callsOf('archi_module')).toHaveLength(2));

    await act(async () => {
      pending[1]?.(detailOf('App.Billing'));
    });
    await waitFor(() => expect(result.current.detail?.element.fqn).toBe('App.Billing'));

    // 旧请求迟到：不得回写
    await act(async () => {
      pending[0]?.(detailOf('App.Auth'));
    });
    expect(result.current.detail?.element.fqn).toBe('App.Billing');
  });
});

describe('useArchiModule：reexportedAs 随载荷透传', () => {
  it('应逐字透传非空 reexportedAs 且不新增取数（组合键与调用次数不变）', async () => {
    const aliases = [
      { name: 'validate', element: 'Backend.Core.Orchestration', alias: 'ask_validate' },
    ];
    const base = detailOf('App.Auth');
    serveDetail({
      assets: {
        ...base.assets,
        interface: { ...base.assets.interface, present: true, reexportedAs: aliases },
      },
    });
    const { result } = renderHook(() => useArchiModule('C:\\demo\\alpha', 'App.Auth'));
    await waitFor(() => expect(result.current.detail?.element.fqn).toBe('App.Auth'));

    expect(result.current.detail?.assets.interface.reexportedAs).toEqual(aliases);
    const calls = callsOf('archi_module');
    expect(calls).toHaveLength(1);
    expect(calls[0]).toEqual({ root: 'C:\\demo\\alpha', element: 'App.Auth' });
  });
});
