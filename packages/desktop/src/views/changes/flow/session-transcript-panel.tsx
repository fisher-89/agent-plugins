import {
  type AskAnswerActions,
  AgentInput,
  AgentSessionView,
  type AgentSessionViewProps,
} from '@/components/agent';
import { ipc } from '@/lib/ipc';

import type { RoleSessionRef } from './types';

interface SessionTranscriptPanelProps {
  root: string | null;
  roleRef: RoleSessionRef | null;
  /** 会话状态重评估信号（会话事件通知并入统一视图重查 tick；组件据其重评估
   * 是否挂流——delta 不经通知重查，实时面走会话订阅） */
  refreshKey?: number;
  /** ask 应答动作面（与 composer 插槽互不前置） */
  askAnswer?: AskAnswerActions;
}

/** 槽位缺席空态（不虚构会话、零取数零订阅） */
function SessionSlotEmpty({ text }: { text: string }): React.JSX.Element {
  return (
    <div className="text-[13px] text-muted-foreground" data-testid="drawer-session-empty">
      {text}
    </div>
  );
}

/**
 * role 会话转录面板（接 composer 插槽）：会话 id 直查 + 会话级组件自持形态
 * 渲染，插槽呈输入 + 停止（运行中发送经 `send` → 后端 `agent_queue_prompt`
 * 入队并软停当前步，worker 收口后同会话续跑下一轮；一轮一命不破由 worker 承接）；
 * 不呈 permission-mode 档位与新会话入口。`roleRef.sessionId` 缺席呈步面空态
 * （「此步无会话记录」，不渲染 composer），`roleRef` 缺席呈「当前选中无关联会话」。
 */
export function SessionTranscriptPanel({
  root,
  roleRef,
  refreshKey,
  askAnswer,
}: SessionTranscriptPanelProps): React.JSX.Element {
  if (!roleRef) {
    return <SessionSlotEmpty text="（当前选中无关联会话）" />;
  }
  const sessionId = roleRef.sessionId;
  if (sessionId === null) {
    return <SessionSlotEmpty text="此步无会话记录" />;
  }
  // 自持形态入参：本面板的 root / sessionId / 重评估键即视图 props
  const viewProps: AgentSessionViewProps = {
    root,
    sessionId,
    refreshKey,
    // 运行中发送：入后端排队表并软停当前步（worker 收口后同会话开下一轮）
    composer: (actions) => (
      <AgentInput
        idPrefix="step-session"
        placeholder="给这一步发消息（运行中会先收口当前步，再按顺序开启新一轮）"
        running={actions.running}
        hidePermissionMode
        onSend={({ text }) => {
          if (actions.running) {
            // 运行中：后端排队 + 软停（worker 收口后同会话续跑），不开前端新轮
            if (root !== null) {
              void ipc
                .agentQueuePrompt(root, sessionId, text)
                .catch(() => undefined);
            }
            return;
          }
          // 非运行态（已收口步）：保持补充说明既有语义（后端 Err 由会话错误面说话）
          actions.steer(text);
        }}
        onStop={actions.stop}
      />
    ),
    ...(askAnswer === undefined ? {} : { askAnswer }),
    'data-testid': 'session-transcript',
  };
  return (
    <section className="flex h-full min-h-0 flex-col" data-testid="session-transcript-panel">
      <div className="flex min-h-0 flex-1 flex-col" data-transcript-role={roleRef.role}>
        <AgentSessionView {...viewProps} />
      </div>
    </section>
  );
}
