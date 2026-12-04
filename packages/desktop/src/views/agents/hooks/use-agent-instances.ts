import { useCallback, useEffect, useState } from 'react';

import { ipc } from '../../../lib/ipc';
import { notify } from '../../../lib/notify';
import { type AgentEngineKind, type AgentInstanceRecord } from '../../../types/generated/bindings';

/** 动作失败 toast 固定前缀（文案供断言；remove 的 store miss 幂等非错误不 toast） */
const ACTION_ERROR_PREFIX = {
  save: '保存 agent 失败：',
  remove: '删除 agent 失败：',
  setDefault: '设置默认 agent 失败：',
} as const;

/** save 动作入参（id null 新建 / number 更新；sdk 未选 provider 由后端校验 reject） */
interface AgentInstanceSaveInput {
  id: number | null;
  name: string;
  engine: AgentEngineKind;
  providerId: number | null;
}

export interface AgentInstancesState {
  /** agent 定义清单（全局库，user 维度） */
  instances: AgentInstanceRecord[];
  /** 当前 workspace 默认 agent id（无默认 / 悬空 id 不在清单内时表现为无徽标） */
  defaultId: number | null;
  loading: boolean;
  /**
   * 仅承载 list_agent_instances 加载失败（双轨语义：save/remove/setDefault
   * 动作失败在 hook 内经 `lib/notify.ts` 门面呈现，不置本字段）。
   */
  error: string | null;
  /**
   * 仅承载 get_default_agent_instance 读取失败（降级面：无徽标、清单仍可
   * 操作；不升级为清单 error）。
   */
  defaultError: string | null;
  save: (input: AgentInstanceSaveInput) => Promise<AgentInstanceRecord | null>;
  remove: (id: number) => Promise<boolean>;
  /** 标记即切换（当前工作区单行覆盖），成功刷新清单与默认 */
  setDefault: (id: number) => Promise<boolean>;
}

/**
 * agent 管理取数收口 hook：定义清单（全局）与当前工作区默认选择（workspace）
 * 并行取数——挂载 / root 变化 / 显式动作刷新时各 invoke 一次，无轮询。错误
 * 呈现双轨（沿 use-agent-providers 同口径）：查询轨道加载失败置 error 态
 * inline 持久，默认选择读取失败单独置 defaultError 降级；动作轨道失败 hook
 * 内经 `lib/notify.ts` 门面呈现（固定前缀 + String(err)），不置 error 态。
 * remove 返回 false（store miss）为幂等非错误。
 */
export function useAgentInstances(root: string): AgentInstancesState {
  const [instances, setInstances] = useState<AgentInstanceRecord[]>([]);
  const [defaultId, setDefaultId] = useState<number | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [defaultError, setDefaultError] = useState<string | null>(null);
  const [tick, setTick] = useState(0);

  const refresh = useCallback(() => setTick((t) => t + 1), []);
  const { save, remove, setDefault } = useAgentInstancesActions(root, refresh);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setDefaultError(null);
    setDefaultId(null);
    ipc
      .listAgentInstances()
      .then((result) => {
        if (cancelled) return;
        setInstances(result);
        setLoading(false);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(String(err));
        setLoading(false);
      });
    ipc
      .getDefaultAgentInstance(root)
      .then((result) => {
        if (cancelled) return;
        setDefaultId(result);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setDefaultError(String(err));
      });
    return () => {
      cancelled = true;
    };
  }, [tick, root]);

  return { instances, defaultId, loading, error, defaultError, save, remove, setDefault };
}

/** 动作轨道：失败经 `lib/notify.ts` 门面呈现（不置 error 态），返回值仅供流程控制 */
function useAgentInstancesActions(root: string, refresh: () => void) {
  const save = useCallback(
    async (input: AgentInstanceSaveInput): Promise<AgentInstanceRecord | null> => {
      try {
        const record = await ipc.saveAgentInstance(
          input.id,
          input.name,
          input.engine,
          input.providerId,
        );
        refresh();
        return record;
      } catch (err: unknown) {
        notify('error', `${ACTION_ERROR_PREFIX.save}${String(err)}`);
        return null;
      }
    },
    [refresh],
  );

  const remove = useCallback(
    async (id: number): Promise<boolean> => {
      try {
        const hit = await ipc.deleteAgentInstance(id);
        refresh();
        return hit;
      } catch (err: unknown) {
        notify('error', `${ACTION_ERROR_PREFIX.remove}${String(err)}`);
        return false;
      }
    },
    [refresh],
  );

  const setDefault = useCallback(
    async (id: number): Promise<boolean> => {
      try {
        await ipc.setDefaultAgentInstance(root, id);
        refresh();
        return true;
      } catch (err: unknown) {
        notify('error', `${ACTION_ERROR_PREFIX.setDefault}${String(err)}`);
        return false;
      }
    },
    [refresh, root],
  );

  return { save, remove, setDefault };
}
