import { act, renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import { driftCount, driftReports, resetDrift } from '../../../lib/ipc-drift';
import type { AgentInstanceRecord } from '../../../types/generated/bindings';
import { useAgentOptions } from './use-agent-options';

// ---------------------------------------------------------------------------
// 进程边界 Mock：invoke 按命令名分发（list_agent_instances 固定 fixture +
// get_default_agent_instance 当前工作区默认 id，可切换 resolve / reject 并记录
// 调用序列）；取数收口 hook（挂载一次；默认值随 root 取）。
// ---------------------------------------------------------------------------

const ROOT = 'C:\\ws\\甲';

const { invokeMock } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: invokeMock,
}));

/** agent 实例 fixture（serde camelCase 线格式；默认选择不在记录上）。 */
function agentInstance(
  id: number,
  name: string,
  engine: AgentInstanceRecord['engine'],
): AgentInstanceRecord {
  return { id, name, engine, providerId: null };
}

function mockCommands(instances: unknown[], defaultId: number | null = null): void {
  invokeMock.mockImplementation((command: string) => {
    if (command === 'list_agent_instances') return Promise.resolve(instances);
    if (command === 'get_default_agent_instance') return Promise.resolve(defaultId);
    return Promise.resolve(null);
  });
}

function countOf(command: string): number {
  return invokeMock.mock.calls.filter(([name]) => name === command).length;
}

describe('useAgentOptions：选择器取数（AC-8 前置）', () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it('挂载并行取清单与当前工作区默认；defaultId 来自默认命令、instances 回填、loading 收敛', async () => {
    mockCommands([agentInstance(3, 'cli-a', 'cli'), agentInstance(7, 'sdk-b', 'sdk')], 7);
    const { result } = renderHook(() => useAgentOptions(ROOT));

    await waitFor(() => expect(result.current.loading).toBe(false));
    await waitFor(() => expect(result.current.defaultId).toBe(7));

    expect(invokeMock.mock.calls.map(([name]) => name)).toEqual([
      'list_agent_instances',
      'get_default_agent_instance',
    ]);
    expect(invokeMock).toHaveBeenCalledWith('get_default_agent_instance', { root: ROOT });
    expect(result.current.instances).toHaveLength(2);
    expect(result.current.instances[0]).toEqual(agentInstance(3, 'cli-a', 'cli'));
    expect(result.current.loading).toBe(false);
  });

  it('无默认 → defaultId null（表单保持缺省语义）', async () => {
    mockCommands([agentInstance(3, 'cli-a', 'cli'), agentInstance(5, 'sdk-b', 'sdk')], null);
    const { result } = renderHook(() => useAgentOptions(ROOT));

    await waitFor(() => expect(result.current.loading).toBe(false));
    await waitFor(() => expect(countOf('get_default_agent_instance')).toBe(1));

    expect(result.current.instances).toHaveLength(2);
    expect(result.current.defaultId).toBeNull();
  });

  it('空清单 → instances [] + defaultId null（不崩）', async () => {
    mockCommands([], null);
    const { result } = renderHook(() => useAgentOptions(ROOT));

    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.instances).toEqual([]);
    expect(result.current.defaultId).toBeNull();
  });

  it('root 缺席 → 只取清单、不发起 workspace 默认命令', async () => {
    mockCommands([agentInstance(7, 'sdk-b', 'sdk')], 7);
    const { result } = renderHook(() => useAgentOptions(null));

    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.instances).toHaveLength(1);
    expect(result.current.defaultId).toBeNull();
    expect(countOf('get_default_agent_instance')).toBe(0);
  });

  it('无轮询：取数链稳定判据（连续轮询调用数不再增长）', async () => {
    invokeMock.mockImplementation(
      (command: string) =>
        new Promise((resolve) => {
          setTimeout(() => {
            if (command === 'list_agent_instances') {
              resolve([agentInstance(7, 'sdk-b', 'sdk')]);
            } else {
              resolve(7);
            }
          }, 0);
        }),
    );
    const { result } = renderHook(() => useAgentOptions(ROOT));

    // 等待取数链稳定：连续两次轮询调用数不再增长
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

    expect(result.current.defaultId).toBe(7);
    expect(countOf('list_agent_instances')).toBe(1);
    expect(countOf('get_default_agent_instance')).toBe(1);
  });

  it('清单加载失败静默为空清单：instances []、loading 收敛、默认读取照常（发起面保持可用）', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') return Promise.reject(new Error('IPC 断开'));
      return Promise.resolve(7);
    });
    const { result } = renderHook(() => useAgentOptions(ROOT));

    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.instances).toEqual([]);
    expect(result.current.defaultId).toBe(7);
  });

  it('默认读取失败静默降级：defaultId null、清单照常', async () => {
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') {
        return Promise.resolve([agentInstance(7, 'sdk-b', 'sdk')]);
      }
      return Promise.reject(new Error('db: 打开失败'));
    });
    const { result } = renderHook(() => useAgentOptions(ROOT));

    await waitFor(() => expect(result.current.loading).toBe(false));
    await waitFor(() => expect(countOf('get_default_agent_instance')).toBe(1));

    expect(result.current.instances).toHaveLength(1);
    expect(result.current.defaultId).toBeNull();
  });

  it('卸载取消：清单在卸载后才返回时不置状态、不再取数', async () => {
    let resolveLoad: (records: AgentInstanceRecord[]) => void = () => {};
    invokeMock.mockImplementation((command: string) => {
      if (command === 'list_agent_instances') {
        return new Promise<AgentInstanceRecord[]>((resolve) => {
          resolveLoad = resolve;
        });
      }
      return Promise.resolve(null);
    });
    const { unmount } = renderHook(() => useAgentOptions(ROOT));
    unmount();

    await act(async () => {
      resolveLoad([agentInstance(7, 'sdk-b', 'sdk')]);
    });

    expect(countOf('list_agent_instances')).toBe(1);
  });
});

// ---------------------------------------------------------------------------
// 经 `ipc` 的运行期校验面（change ipc-zod-runtime-schema）：命令参数面放行与
// 结果面 soft-report。
// ---------------------------------------------------------------------------

describe('useAgentOptions：经 ipc 的参数面 / 结果面', () => {
  beforeEach(() => {
    invokeMock.mockReset();
    resetDrift();
    vi.spyOn(console, 'warn').mockImplementation(() => {});
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('挂载 → 参数面放行、结果干净零漂移', async () => {
    mockCommands([agentInstance(3, 'cli-a', 'cli')], null);
    const { result } = renderHook(() => useAgentOptions(ROOT));
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(countOf('list_agent_instances')).toBe(1);
    expect(result.current.instances).toHaveLength(1);
    expect(driftCount()).toBe(0);
  });

  it('结果条目 providerId: null（Option 面）→ 零漂移、选项照旧生成', async () => {
    mockCommands([agentInstance(7, 'sdk-b', 'sdk')], 7);
    const { result } = renderHook(() => useAgentOptions(ROOT));
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.instances[0].providerId).toBeNull();
    await waitFor(() => expect(result.current.defaultId).toBe(7));
    expect(driftCount()).toBe(0);
  });

  it('空清单 → 放行、零漂移、既有空态不变', async () => {
    mockCommands([], null);
    const { result } = renderHook(() => useAgentOptions(ROOT));
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.instances).toEqual([]);
    expect(result.current.defaultId).toBeNull();
    expect(driftCount()).toBe(0);
  });

  it('reject 串 → 既有空选项语义逐字不变、零漂移', async () => {
    invokeMock.mockRejectedValue('store 读失败');
    const { result } = renderHook(() => useAgentOptions(ROOT));
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(result.current.instances).toEqual([]);
    expect(driftCount()).toBe(0);
  });

  it('结果面契约外（engine 非 literal 枚举值）→ 漂移恰 1 条 + 既有过滤逻辑按原值处理', async () => {
    mockCommands([{ id: 1, name: 'legacy', engine: 'unknown-engine', providerId: null }], null);
    const { result } = renderHook(() => useAgentOptions(ROOT));
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(driftCount()).toBe(1);
    expect(driftReports()[0].cmd).toBe('listAgentInstances');
    expect(result.current.instances).toHaveLength(1);
  });

  it('结果面多余键（strictObject）→ 漂移 1 条、选项渲染不变', async () => {
    mockCommands([{ ...agentInstance(2, 'sdk-c', 'sdk'), surplusKey: 'x' }], null);
    const { result } = renderHook(() => useAgentOptions(ROOT));
    await waitFor(() => expect(result.current.loading).toBe(false));

    expect(driftCount()).toBe(1);
    expect(driftReports()[0].path).toBe('#/0');
    expect(result.current.instances).toHaveLength(1);
  });
});
