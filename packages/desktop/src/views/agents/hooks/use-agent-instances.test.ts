import { act, renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import { driftCount, driftReports, resetDrift } from '../../../lib/ipc-drift';
import type { AgentEngineKind, AgentInstanceRecord } from '../../../types/generated/bindings';
import { useAgentInstances } from './use-agent-instances';

// ---------------------------------------------------------------------------
// 进程边界 Mock：invoke 按命令名分发替身（list_agent_instances /
// save_agent_instance / delete_agent_instance / get_default_agent_instance /
// set_default_agent_instance，可切换 resolve / reject 并记录调用序列）；sonner
// 以 vi.fn 替身注入 toast.error（动作轨错误呈现断言，沿 use-agent-providers
// 同口径）。
// ---------------------------------------------------------------------------

const ROOT = 'C:\\ws\\甲';

const { invokeMock, toastErrorMock } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
  toastErrorMock: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: invokeMock,
}));

vi.mock('sonner', () => ({
  toast: { error: toastErrorMock },
}));

/** agent 实例 fixture（serde camelCase 线格式；默认选择不在记录上）。 */
function instance(id: number, name: string, engine: AgentEngineKind): AgentInstanceRecord {
  return { id, name, engine, providerId: null };
}

/** 可变“库存”：list 返回当前库存，save/remove 同步修改；defaultId 独立。 */
let stored: AgentInstanceRecord[];
let defaultId: number | null;

function mockDispatch() {
  invokeMock.mockImplementation((command: string, params?: Record<string, unknown>) => {
    // 入参窄化助手（invoke 参数对象为 unknown 载荷，typeof 守卫收窄）
    const textOf = (key: string): string => {
      const value = params?.[key];
      return typeof value === 'string' ? value : '';
    };
    const numOr = (key: string, fallback: number): number => {
      const value = params?.[key];
      return typeof value === 'number' ? value : fallback;
    };
    if (command === 'list_agent_instances') {
      return Promise.resolve([...stored]);
    }
    if (command === 'get_default_agent_instance') {
      return Promise.resolve(defaultId);
    }
    if (command === 'save_agent_instance') {
      const record: AgentInstanceRecord = {
        id: numOr('id', stored.length + 1),
        name: textOf('name'),
        engine: textOf('engine') === 'sdk' ? 'sdk' : 'cli',
        providerId: params?.providerId === null ? null : numOr('providerId', 0),
      };
      stored = [...stored.filter((row) => row.id !== record.id), record];
      return Promise.resolve(record);
    }
    if (command === 'delete_agent_instance') {
      const id = numOr('id', -1);
      stored = stored.filter((row) => row.id !== id);
      if (defaultId === id) defaultId = null;
      return Promise.resolve(true);
    }
    if (command === 'notification_record') {
      return Promise.resolve(null);
    }
    if (command === 'set_default_agent_instance') {
      const id = numOr('id', -1);
      if (textOf('root') === '') return Promise.reject('非法 root');
      const target = stored.find((row) => row.id === id);
      if (!target) return Promise.reject(new Error('db: agent 不存在: id=404'));
      defaultId = id;
      return Promise.resolve(null);
    }
    return Promise.resolve(null);
  });
}

async function settleLoaded(): Promise<void> {
  await waitFor(() => {
    expect(invokeMock).toHaveBeenCalledWith('list_agent_instances');
    expect(invokeMock).toHaveBeenCalledWith('get_default_agent_instance', { root: ROOT });
  });
}

function countOf(command: string): number {
  return invokeMock.mock.calls.filter(([name]) => name === command).length;
}

describe('useAgentInstances：取数收口（挂载一次 + 动作轨道，无轮询）', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    toastErrorMock.mockReset();
    stored = [];
    defaultId = null;
  });

  it('挂载并行 invoke 清单与当前工作区默认各恰一次，态回填；无轮询（调用数稳定）', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') {
        return Promise.resolve([instance(1, 'cli-a', 'cli'), instance(2, 'sdk-b', 'sdk')]);
      }
      if (command === 'get_default_agent_instance') return Promise.resolve(2);
      return Promise.resolve(null);
    });
    const { result } = renderHook(() => useAgentInstances(ROOT));

    await waitFor(() => expect(result.current.loading).toBe(false));
    await waitFor(() => expect(result.current.defaultId).toBe(2));

    expect(invokeMock.mock.calls.map(([name]) => name)).toEqual([
      'list_agent_instances',
      'get_default_agent_instance',
    ]);
    expect(result.current.instances).toHaveLength(2);
    expect(result.current.loading).toBe(false);
    expect(result.current.error).toBeNull();
    expect(result.current.defaultError).toBeNull();

    // 无轮询：连续轮询调用数不再增长
    let previous = -1;
    await waitFor(
      () => {
        const current = invokeMock.mock.calls.length;
        if (current !== previous) {
          previous = current;
          throw new Error('取数链尚未稳定');
        }
      },
      { timeout: 3000, interval: 50 },
    );
    expect(countOf('list_agent_instances')).toBe(1);
    expect(countOf('get_default_agent_instance')).toBe(1);
  });

  it('save / remove 动作：对应 invoke 后清单刷新（显式动作刷新）', async () => {
    mockDispatch();
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await settleLoaded();

    await act(async () => {
      const saved = await result.current.save({
        id: null,
        name: '新实例',
        engine: 'cli',
        providerId: null,
      });
      expect(saved?.name).toBe('新实例');
    });
    expect(invokeMock).toHaveBeenCalledWith('save_agent_instance', {
      id: null,
      name: '新实例',
      engine: 'cli',
      providerId: null,
    });
    await waitFor(() =>
      expect(result.current.instances.map((row) => row.name)).toContain('新实例'),
    );

    await act(async () => {
      const hit = await result.current.remove(1);
      expect(hit).toBe(true);
    });
    expect(invokeMock).toHaveBeenCalledWith('delete_agent_instance', { id: 1 });
    // remove(1) 恰移除刚保存的实例（id=1）：刷新后清单为空
    await waitFor(() => expect(result.current.instances).toEqual([]));
  });

  it('setDefault：invoke 携 root + id，成功后刷新清单与默认态（本工作区单行切换）', async () => {
    mockDispatch();
    stored = [instance(1, '甲', 'cli'), instance(2, '乙', 'cli')];
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await waitFor(() => expect(result.current.instances).toHaveLength(2));

    await act(async () => {
      const switched = await result.current.setDefault(2);
      expect(switched).toBe(true);
    });

    expect(invokeMock).toHaveBeenCalledWith('set_default_agent_instance', { root: ROOT, id: 2 });
    await waitFor(() => expect(countOf('list_agent_instances')).toBe(2));
    await waitFor(() => expect(result.current.defaultId).toBe(2));
  });

  it('root 变更：重新读取该工作区默认（徽标跟随工作区切换）', async () => {
    mockDispatch();
    stored = [instance(1, '甲', 'sdk'), instance(2, '乙', 'sdk')];
    defaultId = 1;
    const { result, rerender } = renderHook((root: string) => useAgentInstances(root), {
      initialProps: ROOT,
    });
    await waitFor(() => expect(result.current.defaultId).toBe(1));

    defaultId = 2;
    rerender('C:\\ws\\乙');
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith('get_default_agent_instance', {
        root: 'C:\\ws\\乙',
      }),
    );
    await waitFor(() => expect(result.current.defaultId).toBe(2));
  });
});

// ---------------------------------------------------------------------------
// 错误双轨：清单加载失败置 inline error 态（查询轨）；默认读取失败单独降级
// （defaultError）；save / remove / setDefault 失败 toast 固定前缀且不置错误态。
// ---------------------------------------------------------------------------

describe('useAgentInstances：错误双轨', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    toastErrorMock.mockReset();
    stored = [];
    defaultId = null;
  });

  it('清单加载 reject → error 态置位（查询轨 inline 呈现，无 toast）', async () => {
    invokeMock.mockImplementation((command: string) =>
      command === 'list_agent_instances'
        ? Promise.reject(new Error('IPC 断开'))
        : Promise.resolve(null),
    );
    const { result } = renderHook(() => useAgentInstances(ROOT));

    await waitFor(() => expect(result.current.error).not.toBeNull());

    expect(result.current.error).toContain('IPC 断开');
    expect(result.current.instances).toEqual([]);
    expect(result.current.loading).toBe(false);
    expect(toastErrorMock).not.toHaveBeenCalled();
  });

  it('默认读取 reject → defaultError 置位、清单照常加载、无 toast、不升级为 error', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') {
        return Promise.resolve([instance(1, '甲', 'sdk')]);
      }
      if (command === 'get_default_agent_instance') {
        return Promise.reject(new Error('db: 打开失败'));
      }
      return Promise.resolve(null);
    });
    const { result } = renderHook(() => useAgentInstances(ROOT));

    await waitFor(() => expect(result.current.defaultError).not.toBeNull());

    expect(result.current.defaultError).toContain('db: 打开失败');
    expect(result.current.defaultId).toBeNull();
    expect(result.current.instances).toHaveLength(1);
    expect(result.current.error).toBeNull();
    expect(toastErrorMock).not.toHaveBeenCalled();
  });

  it('save reject → toast.error 固定前缀「保存 agent 失败：」且不置 error 态', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') return Promise.resolve([]);
      if (command === 'get_default_agent_instance') return Promise.resolve(null);
      return Promise.reject(new Error('db: agent 名已存在'));
    });
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await settleLoaded();

    await act(async () => {
      const saved = await result.current.save({
        id: null,
        name: '重复实例',
        engine: 'cli',
        providerId: null,
      });
      expect(saved).toBeNull();
    });

    expect(toastErrorMock).toHaveBeenCalledTimes(1);
    expect(toastErrorMock).toHaveBeenCalledWith('保存 agent 失败：Error: db: agent 名已存在');
    expect(result.current.error).toBeNull();
  });

  it('remove reject → toast.error 固定前缀「删除 agent 失败：」且不置 error 态', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') return Promise.resolve([instance(1, '甲', 'cli')]);
      if (command === 'get_default_agent_instance') return Promise.resolve(null);
      return Promise.reject(new Error('db: 打开失败'));
    });
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await waitFor(() => expect(result.current.instances).toHaveLength(1));

    await act(async () => {
      const hit = await result.current.remove(1);
      expect(hit).toBe(false);
    });

    expect(toastErrorMock).toHaveBeenCalledWith('删除 agent 失败：Error: db: 打开失败');
    expect(result.current.error).toBeNull();
  });

  it('setDefault reject → toast.error 固定前缀「设置默认 agent 失败：」且不置 error 态', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') return Promise.resolve([instance(1, '甲', 'cli')]);
      if (command === 'get_default_agent_instance') return Promise.resolve(null);
      return Promise.reject(new Error('db: agent 不存在: id=404'));
    });
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await waitFor(() => expect(result.current.instances).toHaveLength(1));

    await act(async () => {
      const switched = await result.current.setDefault(404);
      expect(switched).toBe(false);
    });

    expect(toastErrorMock).toHaveBeenCalledTimes(1);
    expect(toastErrorMock).toHaveBeenCalledWith(
      '设置默认 agent 失败：Error: db: agent 不存在: id=404',
    );
    expect(result.current.error).toBeNull();
  });
});

// ---------------------------------------------------------------------------
// cli mock 数据处置（fixture 面）：hook 透传不校验（拒 Cli 校验单点在 store），
// 后端拒收经动作轨 toast 透传不吞
// ---------------------------------------------------------------------------

describe('useAgentInstances：cli mock 数据处置（fixture 面）', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    toastErrorMock.mockReset();
    stored = [];
    defaultId = null;
  });

  it('纯 cli 清单照常加载呈现——hook 透传不校验（校验单点在 store）', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') {
        return Promise.resolve([instance(1, 'cli-a', 'cli'), instance(2, 'cli-b', 'cli')]);
      }
      if (command === 'get_default_agent_instance') return Promise.resolve(null);
      return Promise.resolve(null);
    });
    const { result } = renderHook(() => useAgentInstances(ROOT));

    await waitFor(() => expect(result.current.instances).toHaveLength(2));

    expect(result.current.instances.map((row) => row.engine)).toEqual(['cli', 'cli']);
    expect(result.current.error).toBeNull();
    expect(result.current.loading).toBe(false);
  });

  it('sdk + cli 混合清单照常加载（默认态独立于记录）', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') {
        return Promise.resolve([instance(1, 'cli存量', 'cli'), instance(2, 'sdk活档', 'sdk')]);
      }
      if (command === 'get_default_agent_instance') return Promise.resolve(2);
      return Promise.resolve(null);
    });
    const { result } = renderHook(() => useAgentInstances(ROOT));

    await waitFor(() => expect(result.current.instances).toHaveLength(2));

    expect(result.current.instances.map((row) => row.engine)).toEqual(['cli', 'sdk']);
    await waitFor(() => expect(result.current.defaultId).toBe(2));
  });

  it('save 携 cli 被后端 mock reject（CLI_TENANT_RETIRED 文案）→ 错误态透传不吞', async () => {
    const RETIRED =
      'db: CLI 租户已下线：请前往 Agent 管理页（/agents）新建或改用 sdk agent，并将其设为默认（存量 cli 实例可读可删不可改）';
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') return Promise.resolve([]);
      if (command === 'get_default_agent_instance') return Promise.resolve(null);
      if (command === 'save_agent_instance') return Promise.reject(new Error(RETIRED));
      return Promise.resolve(null);
    });
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await settleLoaded();

    await act(async () => {
      const saved = await result.current.save({
        id: null,
        name: 'cli新实例',
        engine: 'cli',
        providerId: null,
      });
      expect(saved).toBeNull();
    });

    // 后端拒收呈现链：toast 固定前缀 + 退役文案透传（不吞不改写语义）
    expect(toastErrorMock).toHaveBeenCalledTimes(1);
    const [message] = toastErrorMock.mock.calls[0] as [string];
    expect(message).toContain('保存 agent 失败：');
    expect(message).toContain('CLI 租户已下线');
    expect(message).toContain('/agents');
    expect(message).toContain('存量 cli 实例可读可删不可改');
    // 动作轨失败不置 error 态（错误双轨口径零改动）
    expect(result.current.error).toBeNull();
  });
});

// ---------------------------------------------------------------------------
// 经 `ipc` 的运行期校验面（change ipc-zod-runtime-schema）：命令的参数面放行
// （`id` / `providerId` 的 null 可过，默认命令携 root）、后端拒面的既有 toast
// 文案、结果面 soft-report。
// ---------------------------------------------------------------------------

describe('useAgentInstances：经 ipc 的参数面 / 结果面', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    toastErrorMock.mockReset();
    stored = [];
    defaultId = null;
    resetDrift();
    vi.spyOn(console, 'warn').mockImplementation(() => {});
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('新建 saveAgentInstance(null, name, "sdk", null) → 两个 null 可空位放行、invoke 恰 1 次', async () => {
    mockDispatch();
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await settleLoaded();

    await act(async () => {
      await result.current.save({ id: null, name: 'sdk-new', engine: 'sdk', providerId: null });
    });

    expect(countOf('save_agent_instance')).toBe(1);
    expect(invokeMock.mock.calls.find(([name]) => name === 'save_agent_instance')?.[1]).toEqual({
      id: null,
      name: 'sdk-new',
      engine: 'sdk',
      providerId: null,
    });
    expect(driftCount()).toBe(0);
  });

  it.each([
    [
      'save（更新，id 为数字）',
      'save',
      { id: 1, name: 'renamed', engine: 'sdk', providerId: null },
    ],
    ['setDefault', 'setDefault', 1],
    ['remove', 'remove', 1],
  ] as const)('%s → 参数面放行、结果干净零漂移', async (_label, action, input) => {
    mockDispatch();
    stored = [instance(1, 'sdk-a', 'sdk')];
    defaultId = 1;
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await settleLoaded();

    await act(async () => {
      if (action === 'save') await result.current.save(input as never);
      if (action === 'setDefault') await result.current.setDefault(input as number);
      if (action === 'remove') await result.current.remove(input as number);
    });

    expect(driftCount()).toBe(0);
    expect(result.current.error).toBeNull();
  });

  it.each([
    ['悬空 provider 引用', 'store: 保存 agent 失败: provider 不存在: id=9'],
    ['cli 引擎不可改', 'CLI_TENANT_RETIRED：cli 实例不可修改'],
    ['默认标记仅 sdk', 'store: 默认标记仅 sdk 可设'],
  ])(
    '后端 reject（%s）→ 既有 toast 固定前缀 + String(err) 文案不变、零漂移',
    async (_label, message) => {
      invokeMock.mockImplementation((command: string) => {
        if (command === 'list_agent_instances') return Promise.resolve([]);
        if (command === 'get_default_agent_instance') return Promise.resolve(null);
        return Promise.reject(message);
      });
      const { result } = renderHook(() => useAgentInstances(ROOT));
      await settleLoaded();

      await act(async () => {
        await result.current.save({ id: null, name: 'x', engine: 'sdk', providerId: 9 });
      });

      expect(toastErrorMock).toHaveBeenCalledWith(`保存 agent 失败：${message}`);
      expect(driftCount()).toBe(0);
    },
  );

  it('结果面契约外（record 缺 engine）→ 漂移恰 1 条、既有清单更新逻辑不崩', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') {
        return Promise.resolve([{ id: 2, name: 'broken', providerId: null }]);
      }
      return Promise.resolve(null);
    });
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(driftCount()).toBe(1);
    expect(driftReports()[0].cmd).toBe('listAgentInstances');
    expect(result.current.instances).toHaveLength(1);
  });

  it('空清单 → 放行、零漂移、既有空态不变', async () => {
    invokeMock.mockImplementation((command: string) =>
      Promise.resolve(command === 'list_agent_instances' ? [] : null),
    );
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.instances).toEqual([]);
    expect(driftCount()).toBe(0);
  });

  it('engine: "cli" 保存 → 前端参数面放行（拒面单点在 store），后端 reject 经既有 toast 呈现', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') return Promise.resolve([]);
      if (command === 'get_default_agent_instance') return Promise.resolve(null);
      return Promise.reject('CLI_TENANT_RETIRED：cli 实例不可修改');
    });
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await settleLoaded();

    await act(async () => {
      await result.current.save({ id: 1, name: 'cli-a', engine: 'cli', providerId: null });
    });

    expect(countOf('save_agent_instance')).toBe(1);
    expect(toastErrorMock).toHaveBeenCalledWith(
      '保存 agent 失败：CLI_TENANT_RETIRED：cli 实例不可修改',
    );
    expect(driftCount()).toBe(0);
  });
});

// ---------------------------------------------------------------------------
// 通知门面落库旁路（desktop-notification-hub AC-2）：三动作失败原文案不变 +
// `notification_record` 各恰一次
// ---------------------------------------------------------------------------

/** `notification_record` 的落库入参序列。 */
function recordCalls(): { level: string; message: string; body: string | null }[] {
  return invokeMock.mock.calls
    .filter(([name]) => name === 'notification_record')
    .map(
      ([, params]) =>
        (params as { record: { level: string; message: string; body: string | null } }).record,
    );
}

/** 只让指定动作失败的分派（其余命令走既有 mockDispatch 语义）。 */
function failOnly(command: string, reason: string): void {
  mockDispatch();
  invokeMock.mockImplementation((name: string) => {
    if (name === command) return Promise.reject(new Error(reason));
    if (name === 'list_agent_instances') return Promise.resolve([...stored]);
    if (name === 'get_default_agent_instance') return Promise.resolve(defaultId);
    return Promise.resolve(null);
  });
}

describe('useAgentInstances：失败提示的门面落库旁路', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    toastErrorMock.mockReset();
    stored = [];
    defaultId = null;
  });

  it('正向：save / remove / setDefault 各失败一次 → 原文案 + 落库各一次', async () => {
    const actions = [
      {
        command: 'save_agent_instance',
        reason: 'db: agent 名已存在',
        call: (hook: ReturnType<typeof useAgentInstances>) =>
          hook.save({ id: null, name: '重复', engine: 'cli', providerId: null }),
        prefix: '保存 agent 失败：',
      },
      {
        command: 'delete_agent_instance',
        reason: 'db: agent 被引用',
        call: (hook: ReturnType<typeof useAgentInstances>) => hook.remove(1),
        prefix: '删除 agent 失败：',
      },
      {
        command: 'set_default_agent_instance',
        reason: 'db: agent 不存在: id=404',
        call: (hook: ReturnType<typeof useAgentInstances>) => hook.setDefault(404),
        prefix: '设置默认 agent 失败：',
      },
    ];

    for (const action of actions) {
      failOnly(action.command, action.reason);
      toastErrorMock.mockReset();
      stored = [instance(1, 'cli-a', 'cli')];
      const { result } = renderHook(() => useAgentInstances(ROOT));
      await waitFor(() => expect(result.current.loading).toBe(false));
      invokeMock.mockClear();

      await act(async () => {
        await action.call(result.current);
      });

      const message = `${action.prefix}Error: ${action.reason}`;
      expect(toastErrorMock).toHaveBeenCalledTimes(1);
      expect(toastErrorMock).toHaveBeenCalledWith(message);
      expect(recordCalls()).toHaveLength(1);
      expect(recordCalls()[0].level).toBe('error');
      expect(recordCalls()[0].message).toBe(message);
      expect(recordCalls()[0].body).toBeNull();
    }
  });

  it('正向：三动作成功路径零 toast、零落库', async () => {
    mockDispatch();
    stored = [instance(1, 'cli-a', 'cli'), instance(2, 'sdk-b', 'sdk')];
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await waitFor(() => expect(result.current.loading).toBe(false));
    invokeMock.mockClear();

    await act(async () => {
      await result.current.setDefault(2);
    });
    await act(async () => {
      await result.current.remove(1);
    });

    expect(toastErrorMock).not.toHaveBeenCalled();
    expect(recordCalls()).toHaveLength(0);
  });

  it('异常：落库 reject 时既有 toast 断言仍成立、清单刷新零变化', async () => {
    failOnly('delete_agent_instance', 'db: agent 被引用');
    stored = [instance(1, 'cli-a', 'cli')];
    const { result } = renderHook(() => useAgentInstances(ROOT));
    await waitFor(() => expect(result.current.loading).toBe(false));
    invokeMock.mockClear();
    invokeMock.mockImplementation((name: string) => {
      if (name === 'delete_agent_instance') return Promise.reject(new Error('db: agent 被引用'));
      if (name === 'list_agent_instances') return Promise.resolve([...stored]);
      if (name === 'get_default_agent_instance') return Promise.resolve(defaultId);
      if (name === 'notification_record') return Promise.reject(new Error('落库失败'));
      return Promise.resolve(null);
    });

    await act(async () => {
      await result.current.remove(1);
    });

    expect(toastErrorMock).toHaveBeenCalledTimes(1);
    expect(toastErrorMock).toHaveBeenCalledWith('删除 agent 失败：Error: db: agent 被引用');
    // 失败路径不刷新清单（既有语义零变化）
    expect(countOf('list_agent_instances')).toBe(0);
  });
});
