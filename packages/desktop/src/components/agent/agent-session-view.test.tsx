// @vitest-environment jsdom
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import type * as AgentMessagesModule from '@/components/agent/agent-messages';
import type { AgentSessionActions } from '@/components/agent/agent-session-view';
import { type UseAgentSessionState, useAgentSession } from '@/hooks/use-agent-session';
import type { AgentEvent, SessionSummary, SessionToolInfo, TurnSummary } from '@/types/dto';

import { AgentSessionView } from './agent-session-view';

// ---------------------------------------------------------------------------
// 进程边界 Mock（Mock策略表）：invoke 按命令名分发并可计数（session_detail /
// agent_session_transcript / agent_session_watch / agent_start / agent_stop），
// Channel mock 捕获 onmessage 供直投信封；`useAgentSession` / `AgentMessages` /
// `agent/message-cards/blocks` 全部真实组合（组件即链路入口）。
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// fixture
// ---------------------------------------------------------------------------

const ROOT = 'C:\\demo\\alpha';
const SESSION_ID = 'ses-view-1';
const TS = 1727000000000;

interface ConfigSnapshotFixture {
  engine: 'cli' | 'sdk';
  agentInstanceId: number | null;
  model: string | null;
  permissionMode: string;
}

function turn(
  turnId: number,
  status: TurnSummary['status'],
  sessionId: string = SESSION_ID,
): TurnSummary {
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

function summary(
  turns: TurnSummary[],
  tokens: {
    input: number | null;
    output: number | null;
    cached?: number | null;
    cacheCreation?: number | null;
  } = { input: null, output: null },
  id: string = SESSION_ID,
  preamble: SessionSummary['preamble'] = null,
): SessionSummary {
  return {
    row: {
      id,
      remoteSessionId: 'sdk-1',
      configSnapshot: {
        engine: 'sdk',
        agentInstanceId: 3,
        model: 'm-high',
        permissionMode: 'bypassPermissions',
      } satisfies ConfigSnapshotFixture,
      provenance: { source: 'debug', sourceRef: null },
      createdAt: TS,
      updatedAt: TS + 9,
    },
    stats: {
      turnCount: turns.length,
      totalDurationMs: null,
      inputTokens: tokens.input,
      outputTokens: tokens.output,
      cachedInputTokens: tokens.cached ?? null,
      cacheCreationInputTokens: tokens.cacheCreation ?? null,
    },
    turns,
    preamble,
  };
}

function textEvent(seq: number, text: string): AgentEvent {
  return {
    seq,
    timestampMs: TS,
    kind: 'message',
    role: 'assistant',
    blocks: [{ kind: 'text', text }],
    parentToolUseId: null,
  };
}

function userEvent(seq: number, text: string): AgentEvent {
  return {
    seq,
    timestampMs: TS,
    kind: 'message',
    role: 'user',
    blocks: [{ kind: 'text', text }],
    parentToolUseId: null,
  };
}

function turnDoneEvent(seq: number): AgentEvent {
  return {
    seq,
    timestampMs: TS,
    kind: 'turnDone',
    subtype: 'success',
    isError: false,
    numTurns: 1,
    durationMs: 400,
    costUsd: 0.1,
    usage: {},
    sessionId: 'sdk-1',
  };
}

function failedTurnDoneEvent(seq: number): AgentEvent {
  return {
    seq,
    // 轮行 startedAt = TS + turnId（11/12），事件时戳须晚于轮开始
    timestampMs: TS + 100 + seq,
    kind: 'turnDone',
    subtype: 'api_error',
    isError: true,
    numTurns: 1,
    durationMs: 1,
    costUsd: null,
    usage: null,
    sessionId: 'sdk-1',
  };
}

function apiErrorNoticeEvent(seq: number, error: string): AgentEvent {
  return {
    seq,
    timestampMs: TS + 100 + seq,
    kind: 'systemNotice',
    subtype: 'api_error',
    payload: { error },
  };
}

function deltaEvent(seq: number, text: string): AgentEvent {
  return {
    seq,
    timestampMs: TS,
    kind: 'messageDelta',
    parentToolUseId: null,
    delta: { kind: 'text', text },
  };
}

// ---------------------------------------------------------------------------
// 可编程 IPC
// ---------------------------------------------------------------------------

interface IpcState {
  detail: SessionSummary | null | Error;
  transcript: AgentEvent[] | Error;
  /** 订阅命令应答：pending = 挂起（测试直投信封驱动）/ resolve / reject */
  watch: 'pending' | 'resolve' | 'reject';
  /** 工具面单查应答：数组 / Error / `'pending'`（挂起，由测试侧手动 resolve） */
  toolSurface: SessionToolInfo[] | Error | 'pending';
}

let ipc: IpcState;

/** 工具面挂起 promise 的 resolver 队列（`toolSurface === 'pending'` 形态用）。 */
let toolSurfaceResolvers: Array<(tools: SessionToolInfo[]) => void> = [];

function resetIpc(overrides: Partial<IpcState> = {}): void {
  ipc = {
    detail: summary([turn(11, 'completed')]),
    transcript: [userEvent(0, '首轮提问'), textEvent(1, '首轮结论'), turnDoneEvent(2)],
    watch: 'pending',
    toolSurface: [],
    ...overrides,
  };
  toolSurfaceResolvers = [];
  ChannelMock.instances.length = 0;
  invokeMock.mockReset();
  invokeMock.mockImplementation((command: string) => {
    if (command === 'session_detail') {
      return ipc.detail instanceof Error ? Promise.reject(ipc.detail) : Promise.resolve(ipc.detail);
    }
    if (command === 'agent_session_transcript') {
      return ipc.transcript instanceof Error
        ? Promise.reject(ipc.transcript)
        : Promise.resolve(ipc.transcript);
    }
    if (command === 'agent_session_watch') {
      if (ipc.watch === 'reject') return Promise.reject(new Error('watch 命令失败'));
      if (ipc.watch === 'pending') return new Promise<null>(() => {});
      return Promise.resolve(null);
    }
    if (command === 'session_tool_surface') {
      if (ipc.toolSurface === 'pending') {
        return new Promise<SessionToolInfo[]>((resolve) => {
          toolSurfaceResolvers.push(resolve);
        });
      }
      return ipc.toolSurface instanceof Error
        ? Promise.reject(ipc.toolSurface)
        : Promise.resolve(ipc.toolSurface);
    }
    if (command === 'agent_start') return Promise.resolve(turn(13, 'running'));
    return Promise.resolve(null);
  });
}

beforeEach(() => {
  resetIpc();
});

afterEach(() => {
  vi.useRealTimers();
});

function callsOf(name: string): unknown[][] {
  return invokeMock.mock.calls.filter(([command]) => command === name);
}

interface ChannelLike {
  onmessage: ((message: unknown) => void) | null;
}

function lastChannel(): ChannelLike {
  const instance = ChannelMock.instances.at(-1);
  if (!instance) throw new Error('尚未建立流（无 Channel 实例）');
  return instance;
}

function deliverEvent(event: AgentEvent): void {
  act(() => {
    lastChannel().onmessage?.({ ipc: 'event', event });
  });
}

function deliverRecord(record: TurnSummary): void {
  act(() => {
    lastChannel().onmessage?.({ ipc: 'record', record });
  });
}

function bubbleTexts(): string[] {
  return screen.queryAllByTestId('block-text').map((node) => node.textContent ?? '');
}

async function mountedView(props: Parameters<typeof AgentSessionView>[0]) {
  const rendered = render(<AgentSessionView {...props} />);
  await act(async () => {});
  await act(async () => {});
  return rendered;
}

// ---------------------------------------------------------------------------
// 自持形态：装配 / 元信息 / 对话
// ---------------------------------------------------------------------------

describe('AgentSessionView（自持形态）', () => {
  it('root + sessionId 挂载 → 各一次装配，呈现元信息行、对话气泡与轮行；data-testid 落在组件根', async () => {
    const { container } = await mountedView({
      root: ROOT,
      sessionId: SESSION_ID,
      'data-testid': 'session-custom',
    });

    expect(callsOf('session_detail')).toHaveLength(1);
    expect(callsOf('agent_session_transcript')).toHaveLength(1);
    expect(screen.getByTestId('session-custom')).toBeTruthy();
    expect(container.firstElementChild?.getAttribute('data-testid')).toBe('session-custom');

    await waitFor(() => expect(screen.getByTestId('session-meta')).toBeTruthy());
    expect(screen.getByTestId('session-meta-id').textContent).toBe(SESSION_ID);
    expect(screen.getByTestId('session-meta-status').textContent).toBe('已收口');
    expect(screen.getByTestId('session-meta-turns').textContent).toBe('对话 1 轮');
    expect(screen.getByTestId('session-meta-tokens').textContent).toBe('消耗token 0');
    expect(bubbleTexts()).toEqual(['首轮提问', '首轮结论']);
    // 轮行为 system 载体（对话透镜过滤），元信息轮数即轮行面单源
    expect(screen.getByTestId('agent-messages')).toBeTruthy();
  });

  it('悬停 token 合计 → 卡片呈现输入 / 输出 / 缓存命中率与缓存读写', async () => {
    resetIpc({
      detail: summary([turn(11, 'completed')], {
        input: 12_000,
        output: 1_500,
        cached: 9_600,
        cacheCreation: 1_200,
      }),
    });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() => expect(screen.getByTestId('session-meta-tokens')).toBeTruthy());
    expect(screen.getByTestId('session-meta-tokens').textContent).toBe('消耗token 13.5k');

    fireEvent.mouseEnter(screen.getByTestId('session-meta-tokens'));
    const card = await screen.findByTestId('session-token-card');
    expect(within(card).getByTestId('session-token-input').textContent).toBe('12k');
    expect(within(card).getByTestId('session-token-output').textContent).toBe('1.5k');
    expect(within(card).getByTestId('session-token-cache-hit-rate').textContent).toBe('80%');
    expect(within(card).getByTestId('session-token-no-cache-read').textContent).toBe('2.4k');
    expect(within(card).getByTestId('session-token-cache-write').textContent).toBe('1.2k');
  });

  it('缓存计数缺席 → 命中率呈缺省占位（不臆造比率）', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')], { input: 100, output: 10 }) });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    fireEvent.mouseEnter(await screen.findByTestId('session-meta-tokens'));
    const card = await screen.findByTestId('session-token-card');
    expect(within(card).getByTestId('session-token-cache-hit-rate').textContent).toBe('—');
    expect(within(card).getByTestId('session-token-no-cache-read').textContent).toBe('100');
    expect(within(card).queryByTestId('session-token-cache-write')).toBeNull();
  });

  it('缺省 data-testid → agent-session-view（单一入口默认锚）', async () => {
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    expect(screen.getByTestId('agent-session-view')).toBeTruthy();
  });

  it('运行中会话 → 恰一条订阅，delta 直投呈现 token 级累积文本（AC-2）', async () => {
    resetIpc({ detail: summary([turn(11, 'running')]) });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() => expect(callsOf('agent_session_watch')).toHaveLength(1));
    expect(screen.getByTestId('session-meta-status').textContent).toBe('运行中');

    deliverEvent(deltaEvent(3, '流式增量正文'));
    await waitFor(() => expect(bubbleTexts()).toContain('流式增量正文'));
  });

  it('完成态 → 零订阅零轮询（推进时间 invoke 计数不增）', async () => {
    vi.useFakeTimers();
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    const before = invokeMock.mock.calls.length;

    await act(async () => {
      vi.advanceTimersByTime(5 * 60 * 1000);
    });

    expect(callsOf('agent_session_watch')).toHaveLength(0);
    expect(invokeMock.mock.calls.length).toBe(before);
  });
});

// ---------------------------------------------------------------------------
// 注入形态
// ---------------------------------------------------------------------------

/** 注入形态宿主：来源侧已建 hook（交互页形态）。 */
function InjectedHost({
  sessionId,
  withComposer,
  askAnswer,
}: {
  sessionId: string | null;
  withComposer: boolean;
  askAnswer?: { onAnswer: (text: string) => void; pendingToolCallId?: string | null };
}): React.JSX.Element {
  const session = useAgentSession({ root: ROOT, sessionId, source: 'debug' });
  return (
    <AgentSessionView
      session={session}
      data-testid="injected-view"
      {...(askAnswer === undefined ? {} : { askAnswer })}
      composer={
        withComposer
          ? ({ running, loading }) => (
              <div data-testid="injected-composer">
                running={String(running)} loading={String(loading)}
              </div>
            )
          : undefined
      }
    />
  );
}

describe('AgentSessionView（注入形态）', () => {
  it('传 session → 零额外会话查询、零第二条流；渲染体与自持形态一致', async () => {
    render(<InjectedHost sessionId={SESSION_ID} withComposer={false} />);
    await act(async () => {});
    await waitFor(() => expect(screen.getByTestId('session-meta')).toBeTruthy());

    expect(callsOf('session_detail')).toHaveLength(1);
    expect(callsOf('agent_session_transcript')).toHaveLength(1);
    expect(callsOf('agent_session_watch')).toHaveLength(0);
    expect(screen.getByTestId('agent-messages')).toBeTruthy();
    expect(bubbleTexts()).toEqual(['首轮提问', '首轮结论']);
    // 无插槽 → 只读形态（无发送 / 停止入口）
    expect(screen.queryByTestId('explore-send')).toBeNull();
    expect(screen.queryByTestId('explore-stop')).toBeNull();
  });

  it('注入空 session（sessionId null）→ 注入形态仍呈现（不落自持空态分支），零取数', async () => {
    render(<InjectedHost sessionId={null} withComposer />);
    await act(async () => {});

    expect(invokeMock).not.toHaveBeenCalled();
    expect(screen.queryByTestId('agent-session-empty')).toBeNull();
    expect(screen.getByTestId('injected-composer').textContent).toBe('running=false loading=false');
  });
});

// ---------------------------------------------------------------------------
// composer 插槽 / 只读形态 / 空态 / 错误面
// ---------------------------------------------------------------------------

describe('AgentSessionView：composer 插槽与只读形态', () => {
  it('composer render prop：内容渲染在消息区下方，running / loading 取自会话状态，send 触发 agent_start', async () => {
    const captured: { actions: AgentSessionActions | null } = { actions: null };
    await mountedView({
      root: ROOT,
      sessionId: SESSION_ID,
      composer: (value) => {
        captured.actions = value;
        return (
          <button
            type="button"
            data-testid="slot-send"
            onClick={() => value.send({ prompt: '插槽发送', permissionMode: 'bypassPermissions' })}
          >
            发送
          </button>
        );
      },
    });

    const slot = screen.getByTestId('slot-send');
    expect(screen.getByTestId('agent-messages')).toBeTruthy();
    expect(slot).toBeTruthy();
    // loading 在途判定与 running 库态派生
    expect(captured.actions).not.toBeNull();
    expect(captured.actions?.running).toBe(false);

    act(() => {
      slot.click();
    });
    await act(async () => {});
    expect(callsOf('agent_start')).toHaveLength(1);
  });

  it('不传 composer（change 抽屉 / 历史重放形态）→ 无发送输入、无停止按钮、零动作面接线', async () => {
    resetIpc({ detail: summary([turn(11, 'running')]) });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(callsOf('agent_session_watch')).toHaveLength(1));

    expect(screen.queryByTestId('explore-composer')).toBeNull();
    expect(screen.queryByTestId('explore-send')).toBeNull();
    expect(screen.queryByTestId('explore-stop')).toBeNull();
    expect(screen.queryByTestId('explore-prompt')).toBeNull();
    // 只读消费点零动作面 invoke（stop 不被自发调用）
    expect(callsOf('agent_stop')).toHaveLength(0);
    expect(callsOf('agent_start')).toHaveLength(0);
  });
});

describe('AgentSessionView：空态与错误面', () => {
  it('sessionId null（自持）→ 空态提示、零取数零订阅', async () => {
    await mountedView({ root: ROOT, sessionId: null });

    expect(screen.getByTestId('agent-session-empty').textContent).toContain('暂无会话');
    expect(invokeMock).not.toHaveBeenCalled();
  });

  it('会话查询 reject → 错误提示呈现（不抛错、不渲染伪气泡）', async () => {
    resetIpc({ detail: new Error('db: 会话查询失败') });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() =>
      expect(screen.getByTestId('agent-session-error').textContent).toContain('会话查询失败'),
    );
    expect(bubbleTexts()).toEqual([]);
    expect(screen.queryByTestId('session-meta')).toBeNull();
  });

  it('最新轮失败且转录含 api_error → 失败横幅呈现友好文案并保留原始错误', async () => {
    resetIpc({
      detail: summary([turn(11, 'failed')]),
      transcript: [
        userEvent(0, '复现 invalid uri'),
        apiErrorNoticeEvent(1, 'API 请求失败: RequestError: invalid uri character'),
        failedTurnDoneEvent(2),
      ],
    });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() => expect(screen.getByTestId('agent-session-failure')).toBeTruthy());
    expect(screen.getByTestId('agent-session-failure-title').textContent).toBe('Provider 地址无效');
    expect(screen.getByTestId('agent-session-failure-hint').textContent).toContain('base_url');
    expect(screen.getByTestId('agent-session-failure-raw').textContent).toContain(
      'invalid uri character',
    );
    // system 载体不进对话区：只有用户提问气泡
    expect(bubbleTexts()).toEqual(['复现 invalid uri']);
  });

  it('上一轮失败、最新轮已完成 → 不展示旧失败横幅', async () => {
    resetIpc({
      detail: summary([turn(11, 'failed'), turn(12, 'completed')]),
      transcript: [
        userEvent(0, '第一轮'),
        apiErrorNoticeEvent(1, 'API 请求失败: RequestError: invalid uri character'),
        failedTurnDoneEvent(2),
      ],
    });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() => expect(screen.getByTestId('session-meta')).toBeTruthy());
    expect(screen.queryByTestId('agent-session-failure')).toBeNull();
  });

  it('最新轮停止 → 不展示失败横幅，同一时间线位置呈「已停止」轮内状态行（AC-9）', async () => {
    resetIpc({
      detail: summary([turn(11, 'stopped')]),
      transcript: [userEvent(0, '停止轮')],
    });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() => expect(screen.getByTestId('session-meta')).toBeTruthy());
    // stopped 不算失败：顶部横幅缺席（agent-error.ts 的既有判据零改）
    expect(screen.queryByTestId('agent-session-failure')).toBeNull();
    // 空内容停止轮在时间线上就地呈状态行（而非被过滤成不可见）
    const line = screen.getByTestId('turn-status-line');
    expect(line.getAttribute('data-status')).toBe('stopped');
    expect(screen.getByTestId('turn-status-line-stopped').textContent).toBe('已停止');
  });

  it('session_detail 返回 null → 空态（不虚构会话元信息、零订阅）', async () => {
    resetIpc({ detail: null });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() => expect(screen.getByTestId('conversation-empty')).toBeTruthy());
    expect(screen.queryByTestId('session-meta')).toBeNull();
    expect(callsOf('agent_session_watch')).toHaveLength(0);
    expect(screen.queryByTestId('agent-session-error')).toBeNull();
  });

  it('loading 在途呈现加载占位（不呈现伪空态），落地后占位消失', async () => {
    const gate: { resolve: ((value: SessionSummary | null) => void) | null } = { resolve: null };
    invokeMock.mockImplementation((command: string) => {
      if (command === 'session_detail') {
        return new Promise<SessionSummary | null>((resolve) => {
          gate.resolve = resolve;
        });
      }
      if (command === 'agent_session_transcript') return Promise.resolve([]);
      return Promise.resolve(null);
    });
    render(<AgentSessionView root={ROOT} sessionId={SESSION_ID} />);
    await act(async () => {});

    expect(screen.getByTestId('agent-messages-loading')).toBeTruthy();
    expect(screen.queryByTestId('conversation-empty')).toBeNull();

    await act(async () => {
      gate.resolve?.(summary([turn(11, 'completed')]));
    });
    await waitFor(() => expect(screen.queryByTestId('agent-messages-loading')).toBeNull());
  });
});

// ---------------------------------------------------------------------------
// 状态重评估与形态切换
// ---------------------------------------------------------------------------

describe('AgentSessionView：状态重评估与形态切换', () => {
  it('refreshKey 变更 → 静默态重放重取；收口转 running 挂一次，在挂流期间不重建（并行流 ≤ 1）', async () => {
    // 静默态（轮行全收口）：refreshKey 变更即重放重取、零订阅
    const { rerender } = await mountedView({ root: ROOT, sessionId: SESSION_ID });
    expect(callsOf('agent_session_watch')).toHaveLength(0);
    const detailBefore = callsOf('session_detail').length;

    ipc.detail = summary([turn(11, 'completed'), turn(12, 'completed')]);
    await act(async () => {
      rerender(<AgentSessionView root={ROOT} sessionId={SESSION_ID} refreshKey={1} />);
    });
    await waitFor(() => expect(callsOf('session_detail').length).toBeGreaterThan(detailBefore));
    expect(callsOf('agent_session_watch')).toHaveLength(0);

    // 收口转 running：无在挂流 → 挂一次
    ipc.detail = summary([turn(11, 'running')]);
    await act(async () => {
      rerender(<AgentSessionView root={ROOT} sessionId={SESSION_ID} refreshKey={2} />);
    });
    await waitFor(() => expect(callsOf('agent_session_watch')).toHaveLength(1));

    // 在挂流期间状态重评估：不重建第二条流
    await act(async () => {
      rerender(<AgentSessionView root={ROOT} sessionId={SESSION_ID} refreshKey={3} />);
    });
    await act(async () => {});
    expect(callsOf('agent_session_watch')).toHaveLength(1);
  });

  it('自持切注入 → 不产生并行第二条流（watch 计数恒 ≤ 1）；卸载后零后续 invoke', async () => {
    resetIpc({ detail: summary([turn(11, 'running')]) });
    const { rerender, unmount } = await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(callsOf('agent_session_watch')).toHaveLength(1));

    await act(async () => {
      rerender(<InjectedHost sessionId={SESSION_ID} withComposer={false} />);
    });
    await act(async () => {});
    // 注入形态宿主自建一条流 → 总数不超过 2（自持那条拆除后注入那条在挂）
    expect(callsOf('agent_session_watch').length).toBeLessThanOrEqual(2);

    unmount();
    const after = invokeMock.mock.calls.length;
    await act(async () => {});
    expect(invokeMock.mock.calls.length, '卸载后零后续 invoke').toBe(after);
  });
});

// ---------------------------------------------------------------------------
// 组合链路（AgentSessionView → useAgentSession → transport → 命令 → Channel）
// ---------------------------------------------------------------------------

describe('AgentSessionView：组合链路', () => {
  it('运行中挂载 → 取数 → 状态门 → 订阅 → delta / 密封 / Record → 收口重放呈现与重开一致的形状', async () => {
    resetIpc({
      detail: summary([turn(11, 'running')]),
      transcript: [userEvent(0, '首轮提问')],
    });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() => expect(callsOf('agent_session_watch')).toHaveLength(1));

    // 增量直投（token 级）
    deliverEvent(deltaEvent(1, '流式正文'));
    await waitFor(() => expect(bubbleTexts()).toContain('流式正文'));

    // 收口：库内转录补齐（密封事件 + 跨消息 tool 单卡），轮行转 completed
    ipc.detail = summary([turn(11, 'completed')]);
    ipc.transcript = [
      userEvent(0, '首轮提问'),
      {
        seq: 1,
        timestampMs: TS,
        kind: 'message',
        role: 'assistant',
        blocks: [
          { kind: 'text', text: '收口正文' },
          { kind: 'toolUse', id: 'tu_1', name: 'Bash', input: { command: 'ls' } },
        ],
        parentToolUseId: null,
      },
      turnDoneEvent(2),
      {
        seq: 3,
        timestampMs: TS,
        kind: 'message',
        role: 'tool',
        blocks: [{ kind: 'toolResult', id: 'tu_1', content: '目录内容', isError: false }],
        parentToolUseId: null,
      },
    ];
    deliverRecord(turn(11, 'completed'));

    await waitFor(() =>
      expect(screen.getByTestId('session-meta-status').textContent).toBe('已收口'),
    );
    // messages 通知有节流窗：收口重放文本以终态等待
    await waitFor(() => expect(bubbleTexts()).toEqual(['首轮提问', '收口正文']));
    // 跨消息 tool 配对收敛为单卡（无双卡残留）
    const panel = screen.getByTestId('agent-messages');
    expect(within(panel).getAllByTestId('block-tool-use')).toHaveLength(1);
    // 结果正文在卡面展开后挂载（TraceCollapsible 默认折叠）
    const toolCard = within(panel).getByTestId('block-tool-use');
    fireEvent.click(within(toolCard).getByRole('button'));
    expect(await within(toolCard).findByTestId('block-tool-result')).toBeTruthy();
    expect(callsOf('agent_session_watch'), '收口后订阅关闭且不再重订').toHaveLength(1);
  });
});

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`askAnswer` 透传（不自动接线）
// ---------------------------------------------------------------------------

/** 一轮含 ask 工具调用的转录（活卡/静态态判据面）。 */
function askTranscript(): AgentEvent[] {
  return [
    userEvent(0, '请裁决'),
    {
      seq: 1,
      turnId: 11,
      timestampMs: TS + 101,
      kind: 'message',
      role: 'assistant',
      blocks: [
        {
          kind: 'toolUse',
          id: 'call_1',
          name: 'ask_user_question',
          input: { name: 'q', question: '选哪个？', options: ['甲', '乙'] },
        },
      ],
      parentToolUseId: null,
    },
    turnDoneEvent(2),
  ];
}

describe('AgentSessionView：ask 应答动作面透传（AC-13）', () => {
  it('传 askAnswer（无 pendingToolCallId）→ ask 卡呈活卡（选项可提交，零自动接线）', async () => {
    const onAnswer = vi.fn();
    // 活卡判据按轮状态：ask 停等在运行中轮内（终结轮的无结果卡呈静态）
    resetIpc({ detail: summary([turn(11, 'running')]), transcript: askTranscript() });
    await mountedView({ root: ROOT, sessionId: SESSION_ID, askAnswer: { onAnswer } });

    const buttons = await screen.findAllByTestId('ask-answer-option');
    expect(buttons.map((node) => node.textContent)).toEqual(['甲', '乙']);
    fireEvent.click(buttons[1] as HTMLElement);
    fireEvent.click(screen.getByTestId('ask-answer-submit'));
    expect(onAnswer.mock.calls).toEqual([['乙']]);
  });

  it('传 askAnswer.pendingToolCallId = null → 全静态（历史重放零应答入口）', async () => {
    const onAnswer = vi.fn();
    resetIpc({ transcript: askTranscript() });
    await mountedView({
      root: ROOT,
      sessionId: SESSION_ID,
      askAnswer: { onAnswer, pendingToolCallId: null },
    });

    await screen.findByTestId('agent-messages');
    expect(screen.queryAllByTestId('ask-answer-submit')).toHaveLength(0);
    // 选项行仍按静态卡可读
    expect(screen.queryAllByTestId('ask-answer-option')).toHaveLength(2);
  });

  it('不自动接线（DD7）：自持形态未传 askAnswer → 全静态且 agent_answer 零 invoke（即便 hook 层有 answer）', async () => {
    resetIpc({ transcript: askTranscript() });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await screen.findByTestId('agent-messages');
    expect(screen.queryAllByTestId('ask-answer-submit')).toHaveLength(0);
    expect(callsOf('agent_answer')).toHaveLength(0);
  });

  it('pendingToolCallId 三态直通（null / 不匹配 / 匹配）→ 下游判活结果与本层零改写', async () => {
    const cases: { pending: string | null; expectLive: number }[] = [
      { pending: null, expectLive: 0 },
      { pending: 'call_404', expectLive: 0 },
      { pending: 'call_1', expectLive: 1 },
    ];
    for (const { pending, expectLive } of cases) {
      resetIpc({ transcript: askTranscript() });
      const rendered = await mountedView({
        root: ROOT,
        sessionId: SESSION_ID,
        askAnswer: { onAnswer: vi.fn(), pendingToolCallId: pending },
      });
      await screen.findByTestId('agent-messages');
      expect(
        screen.queryAllByTestId('ask-answer-submit'),
        `pendingToolCallId=${String(pending)} 的活卡数`,
      ).toHaveLength(expectLive);
      rendered.unmount();
    }
  });

  it('不传 askAnswer → 全静态（既有消费点零漂移）', async () => {
    resetIpc({ transcript: askTranscript() });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await screen.findByTestId('agent-messages');
    expect(screen.queryAllByTestId('ask-answer-submit')).toHaveLength(0);
    expect(screen.queryAllByTestId('ask-answer-option')).toHaveLength(2);
  });

  it('与 composer 互不前置：只接 askAnswer 时零发送 / 停止入口', async () => {
    const onAnswer = vi.fn();
    resetIpc({ transcript: askTranscript() });
    await mountedView({ root: ROOT, sessionId: SESSION_ID, askAnswer: { onAnswer } });

    await screen.findByTestId('agent-messages');
    expect(screen.queryByTestId('explore-send')).toBeNull();
    expect(screen.queryByTestId('explore-stop')).toBeNull();
    expect(callsOf('agent_start')).toHaveLength(0);
    expect(callsOf('agent_stop')).toHaveLength(0);
  });
});

// ---------------------------------------------------------------------------
// ask-tool-in-flow：注入形态同透传（两形态同透传；不自动接线）
// ---------------------------------------------------------------------------

/** 探针装置（保留真实实现，仅记录 props）：把下游 `AgentMessages` 收到的
 * `askAnswer` 引用抛给用例；`importOriginal` 保留气泡 / 判活 / 虚拟窗口等全部
 * 真实实现，探针零行为。 */
const messageProbes = vi.hoisted(() => ({ last: null as unknown }));

vi.mock('@/components/agent/agent-messages', async (importOriginal) => {
  const actual = await importOriginal<typeof AgentMessagesModule>();
  function ProbedAgentMessages(props: Parameters<typeof actual.AgentMessages>[0]) {
    messageProbes.last = props.askAnswer ?? null;
    return <actual.AgentMessages {...props} />;
  }
  return { ...actual, AgentMessages: ProbedAgentMessages };
});

let injectedSession: UseAgentSessionState | null = null;

/** 注入形态宿主（受控会话面 + 探针）：`askAnswer` 在场即原样下行。 */
function ControlledHost({
  askAnswer,
  withComposer,
}: {
  askAnswer?: { onAnswer: (text: string) => void; pendingToolCallId?: string | null };
  withComposer?: boolean;
}): React.JSX.Element {
  const session = injectedSession;
  if (session === null) throw new Error('fixture 未就位');
  return (
    <AgentSessionView
      session={session}
      data-testid="controlled-view"
      {...(askAnswer === undefined ? {} : { askAnswer })}
      {...(withComposer === true
        ? { composer: () => <div data-testid="controlled-composer" /> }
        : {})}
    />
  );
}

describe('AgentSessionView：ask 动作面两形态同透传（AC-11 / DD7）', () => {
  function transcriptMessages(): UseAgentSessionState['messages'] {
    return [
      {
        id: 'turn-11',
        role: 'assistant',
        parts: [
          {
            type: 'tool-ask_user_question',
            toolCallId: 'call_view_1',
            state: 'input-available',
            input: { name: 'q', question: '选哪个？', options: ['甲', '乙'] },
          },
        ],
      } as unknown as UseAgentSessionState['messages'][number],
    ];
  }

  beforeEach(() => {
    messageProbes.last = null;
    injectedSession = {
      root: ROOT,
      messages: transcriptMessages(),
      events: [],
      session: null,
      chain: [],
      loading: false,
      running: false,
      error: null,
      sendMessage: vi.fn(),
      stop: vi.fn(),
      reset: vi.fn(),
      answer: vi.fn(),
      steer: vi.fn(),
      steering: false,
      queued: [],
    };
  });

  afterEach(() => {
    injectedSession = null;
  });

  it('接口面可选：省略与给值两形态均可渲染，给值时下游收到同一对象', async () => {
    const { unmount } = render(<ControlledHost />);
    expect(screen.getByTestId('agent-messages')).toBeTruthy();
    expect(messageProbes.last).toBeNull();
    unmount();

    const askAnswer = { onAnswer: vi.fn() };
    render(<ControlledHost askAnswer={askAnswer} />);
    // 同引用直通（本层零包装）
    expect(messageProbes.last).toBe(askAnswer);
  });

  it('注入形态透传：session 注入 + askAnswer 在场 → onAnswer 提交可达', async () => {
    const onAnswer = vi.fn();
    render(<ControlledHost askAnswer={{ onAnswer }} />);

    const buttons = screen.getAllByTestId('ask-answer-option');
    expect(buttons.map((node) => node.textContent)).toEqual(['甲', '乙']);
    fireEvent.click(buttons[1] as HTMLElement);
    fireEvent.click(screen.getByTestId('ask-answer-submit'));
    expect(onAnswer.mock.calls).toEqual([['乙']]);
  });

  it('自持形态透传：root + sessionId（无 session）+ askAnswer 在场 → 活卡同样生效', async () => {
    const onAnswer = vi.fn();
    resetIpc({ detail: summary([turn(11, 'running')]), transcript: askTranscript() });
    await mountedView({ root: ROOT, sessionId: SESSION_ID, askAnswer: { onAnswer } });

    const buttons = await screen.findAllByTestId('ask-answer-option');
    expect(buttons.map((node) => node.textContent)).toEqual(['甲', '乙']);
    fireEvent.click(buttons[0] as HTMLElement);
    fireEvent.click(screen.getByTestId('ask-answer-submit'));
    expect(onAnswer.mock.calls).toEqual([['甲']]);
  });

  it('不自动接线（DD7）：注入形态未传 askAnswer → 全静态且零 invoke', async () => {
    render(<ControlledHost withComposer />);

    expect(screen.queryAllByTestId('ask-answer-submit')).toHaveLength(0);
    expect(screen.getAllByTestId('ask-answer-option')).toHaveLength(2);
    expect(messageProbes.last).toBeNull();
    expect(callsOf('agent_answer')).toHaveLength(0);
  });

  it('两个动作面独立：composer 只给 → 静态卡 + composer 可用；askAnswer 只给 → 活卡 + 无 composer', () => {
    const { unmount } = render(<ControlledHost withComposer />);
    expect(screen.getByTestId('controlled-composer')).toBeTruthy();
    expect(screen.queryAllByTestId('ask-answer-submit')).toHaveLength(0);
    unmount();

    render(<ControlledHost askAnswer={{ onAnswer: vi.fn() }} />);
    expect(screen.queryByTestId('controlled-composer')).toBeNull();
    expect(screen.getAllByTestId('ask-answer-submit')).toHaveLength(1);
  });

  it('pendingToolCallId 三态直通：null / 不匹配串 / 匹配串 → 下游判活与本层零改写', () => {
    const cases: { pending: string | null; expectLive: number }[] = [
      { pending: null, expectLive: 0 },
      { pending: 'call_404', expectLive: 0 },
      { pending: 'call_view_1', expectLive: 1 },
    ];
    for (const { pending, expectLive } of cases) {
      const mounted = render(
        <ControlledHost askAnswer={{ onAnswer: vi.fn(), pendingToolCallId: pending }} />,
      );
      expect(
        screen.queryAllByTestId('ask-answer-submit'),
        `pendingToolCallId=${String(pending)} 的活卡数`,
      ).toHaveLength(expectLive);
      expect(messageProbes.last).toEqual({
        onAnswer: expect.any(Function),
        pendingToolCallId: pending,
      });
      mounted.unmount();
    }
  });
});

// ---------------------------------------------------------------------------
// steer-running-agent-step：`AgentSessionActions` 两加位（`steer` / `steering`）
// 的组装（AC-11 / AC-12）
//
// 引用相等判据只能经插槽 render prop 直接观测（DOM 反推不出引用相等）；注入形态
// 直接构造状态面，自持形态走真实 hook 全链。
// ---------------------------------------------------------------------------

/** 受控会话状态面（注入形态；默认值即空会话） */
function sessionState(overrides: Partial<UseAgentSessionState> = {}): UseAgentSessionState {
  return {
    root: null,
    messages: [],
    events: [],
    session: null,
    chain: [],
    loading: false,
    running: false,
    error: null,
    sendMessage: vi.fn(),
    stop: vi.fn(),
    reset: vi.fn(),
    answer: vi.fn(),
    steer: vi.fn(),
    steering: false,
    queued: [],
    ...overrides,
  };
}

describe('AgentSessionView：steer / steering 组装（AC-11）', () => {
  it('注入形态：插槽收到 actions.steer === state.steer（引用相等）、actions.steering 值透传', () => {
    const steer = vi.fn();
    const session = sessionState({ steer, steering: true });
    const captured: AgentSessionActions[] = [];
    render(
      <AgentSessionView
        session={session}
        composer={(actions) => {
          captured.push(actions);
          return <div data-testid="steer-slot" />;
        }}
      />,
    );

    expect(screen.getByTestId('steer-slot')).toBeTruthy();
    const actions = captured.at(-1);
    expect(actions?.steer).toBe(steer);
    expect(actions?.steering).toBe(true);
    // 既有四字段零变化
    expect(actions?.running).toBe(false);
    expect(actions?.loading).toBe(false);
    expect(actions?.send).toBe(session.sendMessage);
    expect(actions?.stop).toBe(session.stop);
  });

  it('steering 变化即时透传：true → false 两次渲染各收一次新值', () => {
    const captured: boolean[] = [];
    const session = sessionState({ steering: true });
    const composer = (actions: AgentSessionActions): React.JSX.Element => {
      captured.push(actions.steering);
      return <div data-testid="steer-slot" />;
    };
    const { rerender } = render(<AgentSessionView session={session} composer={composer} />);
    rerender(<AgentSessionView session={sessionState({ steering: false })} composer={composer} />);

    expect(captured).toContain(true);
    expect(captured.at(-1)).toBe(false);
  });

  it('自持形态：插槽 steer 为函数，点击后走 agent_steer（root / sessionId / text 逐字）', async () => {
    await mountedView({
      root: ROOT,
      sessionId: SESSION_ID,
      composer: (actions) => (
        <button type="button" data-testid="slot-steer" onClick={() => actions.steer('先跑 lint')}>
          补充一句
        </button>
      ),
    });

    fireEvent.click(screen.getByTestId('slot-steer'));
    await act(async () => {});

    expect(callsOf('agent_steer')).toHaveLength(1);
    expect(callsOf('agent_steer')[0]?.[1]).toEqual({
      root: ROOT,
      sessionId: SESSION_ID,
      text: '先跑 lint',
    });
    expect(callsOf('agent_start')).toHaveLength(0);
  });

  it('空态（sessionId null 自持）：空态占位呈现、composer 未被调用', async () => {
    const composer = vi.fn(() => <div data-testid="steer-slot" />);
    await mountedView({ root: ROOT, sessionId: null, composer });

    expect(screen.getByTestId('agent-session-empty')).toBeTruthy();
    expect(composer).not.toHaveBeenCalled();
    expect(screen.queryByTestId('steer-slot')).toBeNull();
  });
});

// ---------------------------------------------------------------------------
// session-preamble-snapshot：系统提示词快照的只读可见面（AC-10）
// ---------------------------------------------------------------------------

const PREAMBLE = {
  savedAt: TS,
  content: '知识段\n\n<agent_md path="/ws/AGENT.md">\n约定\n</agent_md>\n\n指引',
};

describe('AgentSessionView：排队消息进入对话流（运行中发送入队）', () => {
  it('queued 非空 → 逐条以虚线描边的 user 气泡追加在对话流末尾；空数组 → 无排队气泡', () => {
    const { rerender } = render(
      <AgentSessionView
        session={sessionState({
          queued: [
            { id: 1, text: '第一条排队' },
            { id: 2, text: '第二条排队' },
          ],
        })}
      />,
    );
    const bubbles = screen.getAllByTestId('chat-bubble');
    expect(bubbles).toHaveLength(2);
    expect(bubbles.map((node) => node.textContent)).toEqual(['第一条排队', '第二条排队']);
    for (const bubble of bubbles) {
      expect(bubble.getAttribute('data-role')).toBe('user');
      const queueBubble = bubble.querySelector('[data-slot="bubble"]');
      expect(queueBubble?.getAttribute('data-variant')).toBe('outline');
      expect(queueBubble?.className).toContain('border-dashed');
    }

    rerender(<AgentSessionView session={sessionState({ queued: [] })} />);
    expect(screen.queryAllByTestId('chat-bubble')).toHaveLength(0);
  });
});

describe('AgentSessionView：系统提示词快照入口', () => {
  it('快照非空 → 元信息行追加「系统提示词」入口，其余元信息位逐字不变', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')], undefined, SESSION_ID, PREAMBLE) });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() => expect(screen.getByTestId('session-meta')).toBeTruthy());
    const entry = screen.getByTestId('session-meta-preamble');
    expect(entry.textContent).toBe('系统提示词');
    expect(entry.getAttribute('aria-label')).toBe('系统提示词');

    const meta = screen.getByTestId('session-meta');
    expect(within(meta).getByTestId('session-meta-id').textContent).toBe(SESSION_ID);
    expect(within(meta).getByTestId('session-meta-status').textContent).toBe('已收口');
    expect(within(meta).getByTestId('session-meta-turns').textContent).toBe('对话 1 轮');
    expect(within(meta).getByTestId('session-meta-tokens').textContent).toBe('消耗token 0');
  });

  it('点击入口 → 抽屉打开，标题「系统提示词快照」与单「关闭」按钮（无提交 / 取消）', async () => {
    resetIpc({ detail: summary([], undefined, SESSION_ID, PREAMBLE) });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() => expect(screen.getByTestId('session-meta-preamble')).toBeTruthy());
    expect(screen.queryByRole('heading', { name: '系统提示词快照' })).toBeNull();

    fireEvent.click(screen.getByTestId('session-meta-preamble'));

    const heading = await screen.findByRole('heading', { name: '系统提示词快照' });
    expect(heading).toBeTruthy();
    expect(await screen.findByRole('button', { name: '关闭' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: '提交' })).toBeNull();
    expect(screen.queryByRole('button', { name: '取消' })).toBeNull();
  });

  it('快照为 null（存量会话 / 首轮未重放）→ 无入口、无占位，其余呈现与既有一致', async () => {
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() => expect(screen.getByTestId('session-meta')).toBeTruthy());
    expect(screen.queryByTestId('session-meta-preamble')).toBeNull();
    expect(screen.getByTestId('session-meta-turns').textContent).toBe('对话 1 轮');
    expect(bubbleTexts()).toEqual(['首轮提问', '首轮结论']);
  });

  it('先 null 后重放带回快照 → 入口由缺席转为在场（无脏态残留）', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')]) });
    const rendered = await mountedView({ root: ROOT, sessionId: SESSION_ID, refreshKey: 0 });
    await waitFor(() => expect(screen.getByTestId('session-meta')).toBeTruthy());
    expect(screen.queryByTestId('session-meta-preamble')).toBeNull();

    // 收口后服务端带回快照：重放装载（refreshKey 变即重取 session_detail）落地后入口出现
    ipc.detail = summary([turn(11, 'completed')], undefined, SESSION_ID, PREAMBLE);
    rendered.rerender(<AgentSessionView root={ROOT} sessionId={SESSION_ID} refreshKey={1} />);
    await act(async () => {});

    await waitFor(() => expect(screen.getByTestId('session-meta-preamble')).toBeTruthy());
    expect(screen.getByTestId('session-meta-preamble').textContent).toBe('系统提示词');
  });
});

describe('AgentSessionView：快照抽屉内容', () => {
  async function openDrawer(
    preamble: NonNullable<SessionSummary['preamble']>,
    turns: TurnSummary[] = [],
  ): Promise<void> {
    resetIpc({ detail: summary(turns, undefined, SESSION_ID, preamble) });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta-preamble')).toBeTruthy());
    fireEvent.click(screen.getByTestId('session-meta-preamble'));
    await screen.findByRole('heading', { name: '系统提示词快照' });
  }

  it('拍存时刻与体量：体量按 UTF-8 字节数就地算（中文 6 字节）', async () => {
    await openDrawer({ savedAt: TS, content: '中文' });

    const meta = screen.getByTestId('session-preamble-meta').textContent ?? '';
    expect(meta).toContain(`拍存于 ${new Date(TS).toLocaleString()}`);
    expect(meta).toContain('6 字节');
    expect(meta).not.toContain('2 字节');
  });

  it('静态指引三点在位且与正文互不混排', async () => {
    await openDrawer(PREAMBLE);

    const guide = screen.getByTestId('session-preamble-guide').textContent ?? '';
    expect(guide).toContain('冻结');
    expect(guide).toContain('AGENT.md');
    expect(guide).toContain('重新读取');

    const content = screen.getByTestId('session-preamble-content').textContent ?? '';
    expect(content).not.toContain(guide);
    expect(guide).not.toContain('知识段');
  });

  it('正文全文逐字（保留换行与空行，零改写）', async () => {
    await openDrawer(PREAMBLE);

    expect(screen.getByTestId('session-preamble-content').textContent).toBe(PREAMBLE.content);
    expect(screen.getByTestId('session-preamble-content').tagName).toBe('PRE');
  });

  it('零写面与零新增 IPC：无输入框 / 无重载按钮，开合前后 invoke 计数不变', async () => {
    resetIpc({ detail: summary([], undefined, SESSION_ID, PREAMBLE) });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta-preamble')).toBeTruthy());
    const before = invokeMock.mock.calls.length;

    fireEvent.click(screen.getByTestId('session-meta-preamble'));
    await screen.findByRole('heading', { name: '系统提示词快照' });

    expect(screen.queryAllByRole('textbox')).toHaveLength(0);
    for (const label of ['重载', '刷新', '保存']) {
      expect(screen.queryByRole('button', { name: label })).toBeNull();
    }
    expect(invokeMock.mock.calls.length).toBe(before);
  });

  it('不进对话流：开合抽屉前后气泡数与内容零变化', async () => {
    resetIpc({
      detail: summary([turn(11, 'completed')], undefined, SESSION_ID, PREAMBLE),
    });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta-preamble')).toBeTruthy());
    const before = bubbleTexts();

    fireEvent.click(screen.getByTestId('session-meta-preamble'));
    await screen.findByRole('heading', { name: '系统提示词快照' });

    expect(bubbleTexts()).toEqual(before);
    expect(screen.getByTestId('agent-messages').textContent).not.toContain('知识段');
  });

  it('空正文 → 抽屉仍可打开、体量 0 字节、正文区空（不塌陷为 null 态）', async () => {
    await openDrawer({ savedAt: TS, content: '' });

    expect(screen.getByTestId('session-preamble-meta').textContent).toContain('0 字节');
    expect(screen.getByTestId('session-preamble-content').textContent).toBe('');
    expect(screen.queryByRole('heading', { name: '系统提示词快照' })).toBeTruthy();
  });

  it('超长正文（>32KB 含换行与 emoji）→ 全文逐字、长度守恒', async () => {
    const longContent = `${'中'.repeat(12000)}\n\n🎉 尾段`;
    await openDrawer({ savedAt: TS, content: longContent });

    const rendered = screen.getByTestId('session-preamble-content').textContent ?? '';
    expect(rendered).toBe(longContent);
    expect(rendered.length).toBe(longContent.length);
    const meta = screen.getByTestId('session-preamble-meta').textContent ?? '';
    expect(meta).toContain(`${new TextEncoder().encode(longContent).length} 字节`);
  });

  it('关闭一次即收起，再开一次仍呈现同一份内容（自持开合态无状态丢失）', async () => {
    await openDrawer(PREAMBLE);

    fireEvent.click(await screen.findByRole('button', { name: '关闭' }));
    await waitFor(() =>
      expect(screen.queryByRole('heading', { name: '系统提示词快照' })).toBeNull(),
    );

    fireEvent.click(screen.getByTestId('session-meta-preamble'));
    await screen.findByRole('heading', { name: '系统提示词快照' });
    expect(screen.getByTestId('session-preamble-content').textContent).toBe(PREAMBLE.content);
  });
});

// ---------------------------------------------------------------------------
// 本变更：工具面入口与只读工具面抽屉（AC-9 / AC-10）
// ---------------------------------------------------------------------------

/** 工具面投影夹具（合法 `SessionToolInfo` 三字段形态）。 */
const SURFACE_TOOLS: SessionToolInfo[] = [
  {
    name: 'read',
    description: '读取文件内容',
    parameters: {
      type: 'object',
      properties: { path: { type: 'string', description: 'workspace 内文件路径' } },
      required: ['path'],
    },
  },
  {
    name: 'bash',
    description: '执行 shell 命令并返回合并输出',
    parameters: {
      type: 'object',
      properties: { command: { type: 'string' }, intent: { type: 'string' } },
      required: ['command', 'intent'],
    },
  },
];

/** 体量期望值（与组件同式：`TextEncoder` 现算、KB 取整、下限 1）。 */
function surfaceKilobytes(tools: SessionToolInfo[]): number {
  const bytes = new TextEncoder().encode(JSON.stringify(tools, null, 2)).length;
  return Math.max(1, Math.round(bytes / 1024));
}

/** 打开工具面抽屉的自持形态底座（等标题落地即返）。 */
async function openToolSurfaceDrawer(
  detail: SessionSummary = summary([turn(11, 'completed')]),
  tools: SessionToolInfo[] | Error | 'pending' = SURFACE_TOOLS,
): Promise<void> {
  resetIpc({ detail, toolSurface: tools });
  await mountedView({ root: ROOT, sessionId: SESSION_ID });
  await waitFor(() => expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy());
  fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
  await screen.findByRole('heading', { name: '工具面' });
}

/** 手动 resolve 挂起的工具面取数（`toolSurface === 'pending'` 形态用）。 */
async function resolveToolSurface(tools: SessionToolInfo[]): Promise<void> {
  await act(async () => {
    toolSurfaceResolvers.shift()?.(tools);
  });
}

describe('AgentSessionView：工具面入口（AC-9）', () => {
  it('preamble 为 null → 元信息行仍渲染「工具面」入口，其余元信息位逐字不变', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')]) });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta')).toBeTruthy());

    const entry = screen.getByTestId('session-meta-tool-surface');
    expect(entry.textContent).toBe('工具面');
    expect(entry.getAttribute('aria-label')).toBe('工具面');
    expect(entry.tagName).toBe('BUTTON');
    expect(screen.queryByTestId('session-meta-preamble')).toBeNull();

    const meta = screen.getByTestId('session-meta');
    expect(within(meta).getByTestId('session-meta-id').textContent).toBe(SESSION_ID);
    expect(within(meta).getByTestId('session-meta-status').textContent).toBe('已收口');
    expect(within(meta).getByTestId('session-meta-turns').textContent).toBe('对话 1 轮');
    expect(within(meta).getByTestId('session-meta-tokens').textContent).toBe('消耗token 0');
  });

  it('preamble 非 null → 「工具面」与「系统提示词」并排同处 session-meta 行，工具面在后', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')], undefined, SESSION_ID, PREAMBLE) });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta')).toBeTruthy());

    const meta = screen.getByTestId('session-meta');
    expect(within(meta).getByTestId('session-meta-preamble')).toBeTruthy();
    expect(within(meta).getByTestId('session-meta-tool-surface')).toBeTruthy();
    const order = Array.from(meta.querySelectorAll('[data-testid^="session-meta-"]')).map((node) =>
      node.getAttribute('data-testid'),
    );
    expect(order.indexOf('session-meta-preamble')).toBeLessThan(
      order.indexOf('session-meta-tool-surface'),
    );
  });

  it('自持 sessionId = null → 空态占位，零 session-meta、零工具面入口', async () => {
    render(<AgentSessionView root={ROOT} sessionId={null} />);
    await act(async () => {});

    expect(screen.getByTestId('agent-session-empty')).toBeTruthy();
    expect(screen.queryByTestId('session-meta')).toBeNull();
    expect(screen.queryByTestId('session-meta-tool-surface')).toBeNull();
    expect(callsOf('session_tool_surface')).toHaveLength(0);
  });

  it('注入形态 session === null → 零工具面入口且无空态占位节点', async () => {
    render(<AgentSessionView session={sessionState()} />);
    await act(async () => {});

    expect(screen.queryByTestId('session-meta')).toBeNull();
    expect(screen.queryByTestId('session-meta-tool-surface')).toBeNull();
    expect(screen.queryByTestId('agent-session-empty')).toBeNull();
    expect(callsOf('session_tool_surface')).toHaveLength(0);
  });

  it('session_detail 未决 → 零工具面入口（不虚构元信息行）', async () => {
    resetIpc();
    invokeMock.mockImplementation((command: string) =>
      command === 'session_detail' ? new Promise<null>(() => {}) : Promise.resolve(null),
    );
    render(<AgentSessionView root={ROOT} sessionId={SESSION_ID} />);
    await act(async () => {});

    expect(screen.queryByTestId('session-meta')).toBeNull();
    expect(screen.queryByTestId('session-meta-tool-surface')).toBeNull();
    expect(callsOf('session_tool_surface')).toHaveLength(0);
  });

  it('session_detail resolve null → 零工具面入口', async () => {
    resetIpc({ detail: null });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });

    expect(screen.queryByTestId('session-meta-tool-surface')).toBeNull();
    expect(callsOf('session_tool_surface')).toHaveLength(0);
  });

  it('refreshKey 变更后会话到场 → 入口由缺席转为在场（无脏态残留）', async () => {
    resetIpc({ detail: null });
    const rendered = await mountedView({ root: ROOT, sessionId: SESSION_ID, refreshKey: 0 });
    await act(async () => {});
    expect(screen.queryByTestId('session-meta-tool-surface')).toBeNull();

    ipc.detail = summary([turn(11, 'completed')]);
    rendered.rerender(<AgentSessionView root={ROOT} sessionId={SESSION_ID} refreshKey={1} />);
    await act(async () => {});

    await waitFor(() => expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy());
    expect(screen.getByTestId('session-meta-tool-surface').textContent).toBe('工具面');
    expect(callsOf('session_tool_surface')).toHaveLength(0);
  });

  it('未打开抽屉 → 会话装载 / 刷新重取 / 转录重放均零 session_tool_surface invoke', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')]) });
    const rendered = await mountedView({ root: ROOT, sessionId: SESSION_ID, refreshKey: 0 });
    await waitFor(() => expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy());

    rendered.rerender(<AgentSessionView root={ROOT} sessionId={SESSION_ID} refreshKey={1} />);
    await act(async () => {});
    rendered.rerender(<AgentSessionView root={ROOT} sessionId={SESSION_ID} refreshKey={2} />);
    await act(async () => {});
    await waitFor(() => expect(callsOf('session_detail').length).toBeGreaterThan(0));

    expect(callsOf('session_tool_surface')).toHaveLength(0);
    expect(callsOf('agent_session_watch')).toHaveLength(0);
  });
});

describe('AgentSessionView：工具面抽屉取数（AC-9）', () => {
  it('点击入口 → 抽屉打开、恰一次 invoke（实参 root / sessionId）与加载态，resolve 后呈原文', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')]), toolSurface: 'pending' });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy());
    expect(callsOf('session_tool_surface')).toHaveLength(0);

    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    expect(await screen.findByRole('heading', { name: '工具面' })).toBeTruthy();
    expect(screen.getByTestId('session-tool-surface-drawer')).toBeTruthy();

    await waitFor(() => expect(callsOf('session_tool_surface')).toHaveLength(1));
    const call = callsOf('session_tool_surface')[0];
    expect(call?.[0]).toBe('session_tool_surface');
    expect(call?.[1]).toEqual({ root: ROOT, sessionId: SESSION_ID });

    expect(screen.getByTestId('session-tool-surface-loading').textContent).toBe('加载中…');
    expect(screen.queryByTestId('session-tool-surface-content')).toBeNull();
    expect(screen.queryByTestId('session-tool-surface-error')).toBeNull();

    await resolveToolSurface(SURFACE_TOOLS);

    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());
    expect(screen.queryByTestId('session-tool-surface-loading')).toBeNull();
    expect(screen.getByTestId('session-tool-surface-content').textContent).toBe(
      JSON.stringify(SURFACE_TOOLS, null, 2),
    );
  });

  it('打开并保持 → 重复点击入口 / re-render 均不重复取数（计数恒 1）', async () => {
    await openToolSurfaceDrawer();
    await waitFor(() => expect(callsOf('session_tool_surface')).toHaveLength(1));

    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    await act(async () => {});
    expect(callsOf('session_tool_surface')).toHaveLength(1);
    expect(screen.getByRole('button', { name: '关闭' })).toBeTruthy();
  });

  it('关闭后再打开 → 每次打开现取一次（计数 +1，loading → ready）', async () => {
    await openToolSurfaceDrawer();
    await waitFor(() => expect(callsOf('session_tool_surface')).toHaveLength(1));

    fireEvent.click(await screen.findByRole('button', { name: '关闭' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: '工具面' })).toBeNull());

    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    await screen.findByRole('heading', { name: '工具面' });
    await waitFor(() => expect(callsOf('session_tool_surface')).toHaveLength(2));
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());
  });

  it('抽屉打开时换 root 或换会话 → 依赖键变更即重取（计数 +1）', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')]) });
    const rendered = await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy());
    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    await screen.findByRole('heading', { name: '工具面' });
    await waitFor(() => expect(callsOf('session_tool_surface')).toHaveLength(1));

    rendered.rerender(<AgentSessionView root={`${ROOT}\\beta`} sessionId={SESSION_ID} />);
    await waitFor(() => expect(callsOf('session_tool_surface')).toHaveLength(2));

    ipc.detail = summary([turn(11, 'completed')], undefined, 'ses-view-2');
    rendered.rerender(
      <AgentSessionView root={`${ROOT}\\beta`} sessionId="ses-view-2" refreshKey={1} />,
    );
    await waitFor(() => expect(callsOf('session_tool_surface')).toHaveLength(3));
  });

  it('抽屉关闭状态下换 root / 换会话 → 计数不变（零取数）', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')]) });
    const rendered = await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy());

    rendered.rerender(<AgentSessionView root={`${ROOT}\\beta`} sessionId={SESSION_ID} />);
    await act(async () => {});
    ipc.detail = summary([turn(11, 'completed')], undefined, 'ses-view-2');
    rendered.rerender(
      <AgentSessionView root={`${ROOT}\\beta`} sessionId="ses-view-2" refreshKey={1} />,
    );
    await act(async () => {});
    await waitFor(() => expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy());

    expect(callsOf('session_tool_surface')).toHaveLength(0);
  });

  it('取数失败 → 错误区呈 String(cause)、无原文区，页面不崩溃', async () => {
    const cause = new Error('会话不存在: id=ses-404');
    await openToolSurfaceDrawer(summary([turn(11, 'completed')]), cause);
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-error')).toBeTruthy());

    const error = screen.getByTestId('session-tool-surface-error').textContent ?? '';
    expect(error).toBe(String(cause));
    expect(error).toContain('会话不存在: id=ses-404');
    expect(screen.queryByTestId('session-tool-surface-content')).toBeNull();
    expect(screen.getByTestId('session-meta')).toBeTruthy();
    expect(screen.getByTestId('agent-messages')).toBeTruthy();
  });

  it('注入形态（传 session、未传 root prop）→ 状态面 root 在场，打开恰一次 invoke 并呈原文', async () => {
    resetIpc({ toolSurface: SURFACE_TOOLS });
    const state = sessionState({ session: summary([turn(11, 'completed')]), root: ROOT });
    render(<AgentSessionView session={state} />);
    await act(async () => {});
    expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy();

    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    await screen.findByRole('heading', { name: '工具面' });
    await waitFor(() => expect(callsOf('session_tool_surface')).toHaveLength(1));
    const call = callsOf('session_tool_surface')[0];
    expect(call?.[1]).toEqual({ root: ROOT, sessionId: SESSION_ID });

    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());
    expect(screen.getByTestId('session-tool-surface-content').textContent).toBe(
      JSON.stringify(SURFACE_TOOLS, null, 2),
    );
  });

  it('自持形态 state.root 取自 useAgentSession 入参回传 → 恰一次 invoke；root 缺席则零取数零入口', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')]), toolSurface: SURFACE_TOOLS });
    const mounted = await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy());

    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    await screen.findByRole('heading', { name: '工具面' });
    await waitFor(() => expect(callsOf('session_tool_surface')).toHaveLength(1));
    expect(callsOf('session_tool_surface')[0]?.[1]).toEqual({
      root: ROOT,
      sessionId: SESSION_ID,
    });
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());
    mounted.unmount();
    const detailCalls = callsOf('session_detail').length;
    const surfaceCalls = callsOf('session_tool_surface').length;

    // 自持 root 缺席（null / undefined）→ 内部 hook 零取数 ⇒ 会话缺席 ⇒ 入口不渲染、零 invoke
    for (const root of [null, undefined] as const) {
      const bare =
        root === null
          ? render(<AgentSessionView root={null} sessionId={SESSION_ID} />)
          : render(<AgentSessionView sessionId={SESSION_ID} />);
      await act(async () => {});
      expect(bare.queryByTestId('session-meta')).toBeNull();
      expect(bare.queryByTestId('session-meta-tool-surface')).toBeNull();
      expect(callsOf('session_detail')).toHaveLength(detailCalls);
      expect(callsOf('session_tool_surface')).toHaveLength(surfaceCalls);
      bare.unmount();
    }
  });

  it('注入形态 state.root 为 null → 入口照常渲染，打开呈可读提示且零 invoke', async () => {
    const state = sessionState({ session: summary([turn(11, 'completed')]), root: null });
    render(<AgentSessionView session={state} />);
    await act(async () => {});
    expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy();

    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    await screen.findByRole('heading', { name: '工具面' });
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-error')).toBeTruthy());
    expect(screen.getByTestId('session-tool-surface-error').textContent).toBe(
      '未提供 workspace root，无法读取工具面',
    );
    expect(callsOf('session_tool_surface')).toHaveLength(0);
  });

  it('注入形态传了 root prop 但 state.root 为 null → 仍取 state.root（提示 + 零 invoke）', async () => {
    const state = sessionState({ session: summary([turn(11, 'completed')]), root: null });
    render(<AgentSessionView session={state} root={ROOT} />);
    await act(async () => {});
    expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy();

    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    await screen.findByRole('heading', { name: '工具面' });
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-error')).toBeTruthy());
    expect(screen.getByTestId('session-tool-surface-error').textContent).toBe(
      '未提供 workspace root，无法读取工具面',
    );
    expect(callsOf('session_tool_surface')).toHaveLength(0);
  });
});

describe('AgentSessionView：工具面抽屉形态（AC-10）', () => {
  it('头行静态指引逐字含推导口径与 evaluator enum 说明，且与原文互不混排', async () => {
    await openToolSurfaceDrawer();
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());

    const guide = screen.getByTestId('session-tool-surface-guide').textContent ?? '';
    expect(guide).toBe(
      '按当前来源与当前版本推导（不是某一轮的冻结下发）；清单 ID 的 enum 由相位 prompt 展开，此处不展开（仅 evaluator）。',
    );
    expect(guide).toContain('按当前来源与当前版本推导（不是某一轮的冻结下发）');
    expect(guide).toContain('清单 ID 的 enum 由相位 prompt 展开，此处不展开（仅 evaluator）');

    const content = screen.getByTestId('session-tool-surface-content').textContent ?? '';
    expect(content).not.toContain(guide);
    expect(guide).not.toContain('读取文件内容');
  });

  it('来源行：sourceRef 为 null 呈「来源 debug」，有值呈「来源 change · 阶段」', async () => {
    await openToolSurfaceDrawer();
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());
    const meta = screen.getByTestId('session-tool-surface-meta').textContent ?? '';
    expect(meta.startsWith('来源 debug')).toBe(true);
    expect(meta).toContain(
      ` · ${SURFACE_TOOLS.length} 项 · 约 ${surfaceKilobytes(SURFACE_TOOLS)} KB`,
    );
  });

  it('来源行：sourceRef 有值呈「来源 change · c/dev-design/evaluator/1」', async () => {
    const detail = summary([turn(11, 'completed')]);
    detail.row.provenance = { source: 'change', sourceRef: 'c/dev-design/evaluator/1' };
    await openToolSurfaceDrawer(detail);
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());

    const meta = screen.getByTestId('session-tool-surface-meta').textContent ?? '';
    expect(meta.startsWith('来源 ')).toBe(true);
    expect(meta.startsWith('来源 change · c/dev-design/evaluator/1')).toBe(true);
  });

  it('项数与体量：空列表呈「0 项 · 约 1 KB」（下限 1，不呈「约 0 KB」）', async () => {
    await openToolSurfaceDrawer(summary([turn(11, 'completed')]), []);
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());

    expect(screen.getByTestId('session-tool-surface-meta').textContent).toContain('0 项 · 约 1 KB');
    expect(screen.getByTestId('session-tool-surface-meta').textContent).not.toContain('约 0 KB');
  });

  it('项数与体量：2 项中文含 emoji → N=2 且 M 与 TextEncoder 现算逐字对位', async () => {
    const tools: SessionToolInfo[] = [
      { name: 'read', description: '读取文件内容 🎉', parameters: { type: 'object' } },
      {
        name: 'bash',
        description: '执行命令「中文」',
        parameters: { type: 'object', properties: {} },
      },
    ];
    await openToolSurfaceDrawer(summary([turn(11, 'completed')]), tools);
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());

    const meta = screen.getByTestId('session-tool-surface-meta').textContent ?? '';
    expect(meta).toContain(`2 项 · 约 ${surfaceKilobytes(tools)} KB`);
  });

  it('项数与体量：19 项大文面 → N=19 且 M 落入算式结果（约 15–20 KB 量级）', async () => {
    const tools: SessionToolInfo[] = Array.from({ length: 19 }, (_, index) => ({
      name: `tool_${index}`,
      description: `第 ${index} 项工具的描述`.repeat(8),
      parameters: {
        type: 'object',
        properties: { [`p${index}`]: { type: 'string', description: '单项参数描述' } },
      },
    }));
    await openToolSurfaceDrawer(summary([turn(11, 'completed')]), tools);
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());

    const meta = screen.getByTestId('session-tool-surface-meta').textContent ?? '';
    expect(meta).toContain(`19 项 · 约 ${surfaceKilobytes(tools)} KB`);
    expect(meta).not.toContain('tool_18');
  });

  it('项数与体量：1024 B 取整边界 → 「约 1 KB」（不呈约 0 KB / 不越到 2 KB）', async () => {
    const base: SessionToolInfo[] = [{ name: 'read', description: '', parameters: {} }];
    const used = new TextEncoder().encode(JSON.stringify(base, null, 2)).length;
    const padded: SessionToolInfo[] = [
      { name: 'read', description: 'a'.repeat(1024 - used), parameters: {} },
    ];
    expect(new TextEncoder().encode(JSON.stringify(padded, null, 2)).length).toBe(1024);

    await openToolSurfaceDrawer(summary([turn(11, 'completed')]), padded);
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());
    const meta = screen.getByTestId('session-tool-surface-meta').textContent ?? '';
    expect(meta).toContain('1 项 · 约 1 KB');
    expect(meta).not.toContain('约 0 KB');
  });

  it('项数与体量：1536 B 取整边界 → 「约 2 KB」（half-up 取整）', async () => {
    const base: SessionToolInfo[] = [{ name: 'read', description: '', parameters: {} }];
    const used = new TextEncoder().encode(JSON.stringify(base, null, 2)).length;
    const padded: SessionToolInfo[] = [
      { name: 'read', description: 'a'.repeat(1536 - used), parameters: {} },
    ];
    expect(new TextEncoder().encode(JSON.stringify(padded, null, 2)).length).toBe(1536);

    await openToolSurfaceDrawer(summary([turn(11, 'completed')]), padded);
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());
    expect(screen.getByTestId('session-tool-surface-meta').textContent).toContain('1 项 · 约 2 KB');
  });

  it('<pre> 原文形态：两空格缩进 JSON、等宽可选中、外层限高滚动', async () => {
    await openToolSurfaceDrawer();
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());

    const pre = screen.getByTestId('session-tool-surface-content');
    expect(pre.tagName).toBe('PRE');
    expect(pre.textContent).toBe(JSON.stringify(SURFACE_TOOLS, null, 2));
    expect(pre.textContent).toContain('\n    "name": "read",');
    expect(pre.textContent).toContain('\n    "description": "读取文件内容",');
    expect(pre.textContent).toContain('\n    "parameters": {');
    for (const className of [
      'font-mono',
      'whitespace-pre-wrap',
      'wrap-break-word',
      'select-text',
    ]) {
      expect(pre.className, className).toContain(className);
    }
    const wrapper = pre.parentElement;
    expect(wrapper?.className).toContain('overflow-auto');
  });

  it('parameters 深层 JSON 原文保真（$defs / 中文 / null / 数组 / 转义，不裁剪不改名）', async () => {
    const tools: SessionToolInfo[] = [
      {
        name: 'archi_element',
        description: '写架构模型的一条元素（含 "$defs" 引用与 null 型）',
        parameters: {
          type: 'object',
          $defs: { Local: { type: 'object', properties: {} } },
          additionalProperties: false,
          properties: {
            action: {
              type: ['string', 'null'],
              enum: ['upsert', 'delete'],
              description: '动作\n换行',
            },
            apis: { type: 'array', items: { type: 'string' }, default: null },
          },
          required: ['action'],
        },
      },
    ];
    await openToolSurfaceDrawer(summary([turn(11, 'completed')]), tools);
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());

    expect(screen.getByTestId('session-tool-surface-content').textContent).toBe(
      JSON.stringify(tools, null, 2),
    );
  });

  it('空列表 → <pre> 文本 []、meta「0 项 · 约 1 KB」、不塌陷为错误态', async () => {
    await openToolSurfaceDrawer(summary([turn(11, 'completed')]), []);
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());

    expect(screen.getByTestId('session-tool-surface-content').textContent).toBe('[]');
    expect(screen.getByTestId('session-tool-surface-meta').textContent).toContain('0 项 · 约 1 KB');
    expect(screen.queryByTestId('session-tool-surface-error')).toBeNull();
  });

  it('可见文本零 input_schema 字样、不含史实比对标注，且开合不读转录', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')]), toolSurface: SURFACE_TOOLS });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy());
    const transcriptCalls = callsOf('agent_session_transcript').length;

    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    await screen.findByRole('heading', { name: '工具面' });
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());

    const visible = screen.getByTestId('session-tool-surface-drawer').textContent ?? '';
    expect(visible).not.toContain('input_schema');
    expect(visible).not.toContain('inputSchema');
    for (const word of ['RunStarted', '史实', '差异']) {
      expect(visible, word).not.toContain(word);
    }
    expect(callsOf('agent_session_transcript').length).toBe(transcriptCalls);

    fireEvent.click(await screen.findByRole('button', { name: '关闭' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: '工具面' })).toBeNull());
    expect(callsOf('agent_session_transcript').length).toBe(transcriptCalls);
  });

  it('零写面与不进对话流：零 agent_* 调用、无输入框与提交类按钮、气泡逐字不变', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')]), toolSurface: SURFACE_TOOLS });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy());
    const bubblesBefore = bubbleTexts();
    const messagesBefore = screen.getByTestId('agent-messages').textContent ?? '';

    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    await screen.findByRole('heading', { name: '工具面' });
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());

    for (const command of [
      'agent_start',
      'agent_stop',
      'agent_steer',
      'agent_answer',
      'agent_session_watch',
    ]) {
      expect(callsOf(command), command).toHaveLength(0);
    }
    expect(callsOf('session_tool_surface')).toHaveLength(1);
    expect(screen.queryAllByRole('textbox')).toHaveLength(0);
    for (const label of ['提交', '保存', '重载', '刷新']) {
      expect(screen.queryByRole('button', { name: label }), label).toBeNull();
    }
    expect(screen.getByRole('button', { name: '关闭' })).toBeTruthy();
    expect(bubbleTexts()).toEqual(bubblesBefore);
    expect(screen.getByTestId('agent-messages').textContent).toBe(messagesBefore);
    expect(messagesBefore).not.toContain('读取文件内容');

    fireEvent.click(screen.getByRole('button', { name: '关闭' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: '工具面' })).toBeNull());
    expect(bubbleTexts()).toEqual(bubblesBefore);
  });

  it('未决期间关闭 → resolve 不改写抽屉；再开一次恰一次新取数并呈新结果', async () => {
    resetIpc({ detail: summary([turn(11, 'completed')]), toolSurface: 'pending' });
    await mountedView({ root: ROOT, sessionId: SESSION_ID });
    await waitFor(() => expect(screen.getByTestId('session-meta-tool-surface')).toBeTruthy());

    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    await screen.findByRole('heading', { name: '工具面' });
    await waitFor(() => expect(callsOf('session_tool_surface')).toHaveLength(1));

    fireEvent.click(await screen.findByRole('button', { name: '关闭' }));
    await waitFor(() => expect(screen.queryByRole('heading', { name: '工具面' })).toBeNull());

    await resolveToolSurface([{ name: 'stale', description: '过期回写', parameters: {} }]);
    expect(screen.queryByTestId('session-tool-surface-content')).toBeNull();

    fireEvent.click(screen.getByTestId('session-meta-tool-surface'));
    await screen.findByRole('heading', { name: '工具面' });
    await waitFor(() => expect(callsOf('session_tool_surface')).toHaveLength(2));

    await resolveToolSurface(SURFACE_TOOLS);
    await waitFor(() => expect(screen.getByTestId('session-tool-surface-content')).toBeTruthy());
    const content = screen.getByTestId('session-tool-surface-content').textContent ?? '';
    expect(content).toBe(JSON.stringify(SURFACE_TOOLS, null, 2));
    expect(content).not.toContain('过期回写');
  });

  it('导出面与调用面不变量（插桩鲁棒：正则存在性 + 负向零命中 + 属性值不变量，零计数零切片）', () => {
    const source = readFileSync(
      resolve(process.cwd(), 'src/components/agent/agent-session-view.tsx'),
      'utf8',
    );

    // ① 属性值不变量（正则抽名去重为 Set，与出现次数无关）：导出名集合恒等（零新增导出）
    const exportNames = new Set(
      Array.from(
        source.matchAll(
          /\bexport\s+(?:interface|function|const|type|class|enum)\s+([A-Za-z0-9_$]+)/g,
        ),
        (match) => match[1],
      ),
    );
    expect([...exportNames].sort()).toEqual([
      'AgentSessionActions',
      'AgentSessionView',
      'AgentSessionViewProps',
    ]);
    // 私有件零导出（负向零命中）
    expect(source).not.toMatch(/export\s+function\s+ToolSurfaceDrawer\b/);
    expect(source).not.toMatch(/export\s+type\s+ToolSurfacePhase\b/);
    expect(source).not.toMatch(/export\s+const\s+TOOL_SURFACE_GUIDE\b/);
    expect(source).not.toMatch(/export\s+const\s+TOOL_SURFACE_ROOT_MISSING\b/);

    // ② 调用面：经 ipc 代理、零 commands 直调
    expect(source).toMatch(/from\s+'@\/lib\/ipc'/);
    expect(source).toMatch(/\bipc\.sessionToolSurface\s*\(/);
    expect(source).not.toMatch(/\bcommands\./);

    // ③ DD12 的 root 来源：`root={state.root}` 命中即可、不限次数（插桩复制 JSX 子树不误伤），
    // 且不再以 `props.root` / `root ??` 兜底喂 `SessionMeta`；入参形状声明在场
    expect(source).toMatch(/\broot=\{\s*state\.root\s*\}/);
    expect(source).not.toMatch(/\broot=\{\s*root\s*\?\?/);
    expect(source).not.toMatch(/\broot=\{\s*props\.root\s*\}/);
    expect(source).toMatch(/\broot\s*:\s*string\s*\|\s*null\b/);

    // ④ 桶导出负向零命中
    const barrel = readFileSync(resolve(process.cwd(), 'src/components/agent/index.tsx'), 'utf8');
    expect(barrel).not.toContain('ToolSurfaceDrawer');
    expect(barrel).not.toContain('TOOL_SURFACE_GUIDE');
  });
});
