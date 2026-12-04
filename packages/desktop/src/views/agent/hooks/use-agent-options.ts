import { useEffect, useState } from 'react';

import { ipc } from '../../../lib/ipc';
import { type AgentInstanceRecord } from '../../../types/generated/bindings';

interface AgentOptionsState {
  /** agent 实例清单（id 升序，选择器选项数据面；全局定义） */
  instances: AgentInstanceRecord[];
  loading: boolean;
  /** 当前 workspace 默认 agent id（读取失败 / 无默认 / root 缺席回 null） */
  defaultId: number | null;
}

/**
 * 调试页 agent 选择器取数 hook：清单挂载 invoke("list_agent_instances") 一次
 * （无轮询、无显式刷新——管理页增删改后重进调试页即得新清单）；当前工作区
 * 默认值随 root 取 `get_default_agent_instance`（root 缺席不发起 workspace
 * 命令）。两路失败均静默降级：清单为空 / 默认 null，发起面保持可用，缺省
 * 发起由后端解析路径显式报错（错误横幅呈现），本 hook 不做二次呈现。
 */
export function useAgentOptions(root: string | null): AgentOptionsState {
  const [instances, setInstances] = useState<AgentInstanceRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [defaultId, setDefaultId] = useState<number | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    ipc
      .listAgentInstances()
      .then((result) => {
        if (cancelled) return;
        setInstances(result);
        setLoading(false);
      })
      .catch(() => {
        if (cancelled) return;
        setInstances([]);
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (root === null) {
      setDefaultId(null);
      return;
    }
    let cancelled = false;
    ipc
      .getDefaultAgentInstance(root)
      .then((result) => {
        if (cancelled) return;
        setDefaultId(result);
      })
      .catch(() => {
        if (cancelled) return;
        setDefaultId(null);
      });
    return () => {
      cancelled = true;
    };
  }, [root]);

  return { instances, loading, defaultId };
}
