import { AgentPanel } from './components/agent-panel';
import { ProviderPanel } from './components/provider-panel';
import { useAgentInstances } from './hooks/use-agent-instances';
import { useAgentProviders } from './hooks/use-agent-providers';
import { useModelCatalog } from './hooks/use-model-catalog';

/**
 * Agent 管理页（/agents）：单页上下两段——上段 Providers（连接档案 CRUD）
 * + 下段 Agents（引擎实例 CRUD + 当前工作区默认标记切换）。定义面落全局库
 * （user 维度）；默认选择落当前 workspace 库（页面接收壳态 root，标签随工作区
 * 切换）。取数收在三个取数 hook（清单挂载 invoke 一次 + 动作轨道刷新，模型
 * 目录挂载一次，均无轮询）。目录取数收口在视图根、以 `catalog` 下传面板——
 * 面板保持无取数职责。
 */
export function AgentsView({ root }: { root: string }): React.JSX.Element {
  const providersState = useAgentProviders();
  const instancesState = useAgentInstances(root);
  const catalogState = useModelCatalog();
  return (
    <div className="flex flex-col gap-3" data-testid="agents-view">
      <h2 className="m-0 text-[15px]">Agent 管理</h2>
      <div
        className="break-all text-xs text-muted-foreground"
        data-testid="agents-default-scope"
        title={root}
      >
        默认 agent 仅当前工作区生效：{root}
      </div>
      <div className="flex flex-col gap-3">
        <ProviderPanel catalog={catalogState.catalog} state={providersState} />
        <AgentPanel providers={providersState.providers} state={instancesState} />
      </div>
    </div>
  );
}
