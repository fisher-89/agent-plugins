import { useState } from 'react';

import { AgentSessionView } from '@/components/agent';
import { Button } from '@/components/ui/button';
import { useAgentSession } from '@/hooks/use-agent-session';

import { AgentRawStream } from './components/agent-raw-stream';
import { AgentRunForm, type AgentStartInput } from './components/agent-run-form';
import { AgentRunHistory } from './components/agent-run-history';
import { useAgentOptions } from './hooks/use-agent-options';
import { useAgentRunHistory, type AgentHistorySource } from './hooks/use-agent-run-history';

export interface AgentDebugViewProps {
  /** 当前 workspace root（cwd 隐含来源）；null 即未选定 workspace */
  root: string | null;
}

/** 视图切换行（页面级 chrome）：时间线 / 原始 JSONL 切换 + 运行中停止入口 */
function StreamToggle({
  showRaw,
  onToggle,
  running,
  onStop,
}: {
  showRaw: boolean;
  onToggle: (showRaw: boolean) => void;
  running: boolean;
  onStop: () => void;
}): React.JSX.Element {
  return (
    <div className="mb-3 flex items-center gap-2" data-testid="stream-toggle">
      <span className="text-xs text-muted-foreground">实时流视图</span>
      <Button
        aria-pressed={!showRaw}
        className={showRaw ? 'bg-muted text-muted-foreground' : undefined}
        data-testid="toggle-timeline"
        onClick={() => onToggle(false)}
      >
        时间线
      </Button>
      <Button
        aria-pressed={showRaw}
        className={showRaw ? undefined : 'bg-muted text-muted-foreground'}
        data-testid="toggle-raw"
        onClick={() => onToggle(true)}
      >
        原始 JSONL
      </Button>
      {running && (
        <Button className="ml-auto" data-testid="run-stop" onClick={onStop}>
          停止运行
        </Button>
      )}
    </div>
  );
}

/** 错误横幅：启动阶段失败（CLI 缺失 / spawn 失败 / store 失败）直出 */
function RunErrorBanner({ error }: { error: string }): React.JSX.Element {
  return (
    <div
      className="mb-4 break-all rounded-md bg-fail-bg px-3 py-2 text-fail"
      data-testid="run-error"
    >
      运行发起失败：{error}
    </div>
  );
}

/**
 * Agent 调试页
 */
export function AgentDebugView({ root }: AgentDebugViewProps): React.JSX.Element {
  const [source, setSource] = useState<AgentHistorySource>('debug');
  const history = useAgentRunHistory(root, source);
  const agentOptions = useAgentOptions(root);
  const [showRaw, setShowRaw] = useState(false);
  // 交互形态：会话状态面由页面持有（原始转录切换 / 表单禁发 / 停止共用），
  // 渲染经组件注入形态（不另建第二条流）
  const session = useAgentSession({ source: 'debug', sessionId: null, root });

  // 每跑重置（每跑 New 会话）：上一跑 messages / events / chain / 会话镜像
  // 清空，不串场
  const start = (input: AgentStartInput) => {
    session.reset();
    session.sendMessage(input);
  };

  if (root === null) {
    return (
      <div className="text-muted-foreground" data-testid="agent-no-root">
        请先在侧栏选择一个 workspace。
      </div>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <AgentRunForm
        agents={agentOptions.instances}
        defaultAgentId={agentOptions.defaultId}
        disabled={session.running}
        onStart={start}
      />
      {session.error !== null && <RunErrorBanner error={session.error} />}
      <StreamToggle
        showRaw={showRaw}
        onToggle={setShowRaw}
        running={session.running}
        onStop={session.stop}
      />
      {showRaw ? (
        <AgentRawStream events={session.events} />
      ) : (
        <AgentSessionView
          session={session}
          askAnswer={{ onAnswer: session.answer }}
          data-testid="agent-timeline"
        />
      )}
      <AgentRunHistory root={root} state={history} source={source} onSourceChange={setSource} />
    </div>
  );
}
