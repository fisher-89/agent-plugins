import { useCallback, useEffect, useState } from 'react';

import { commands, type ChangeTestReport } from '../../../types/generated/bindings';

export interface ChangeTestReportState {
  /** 最近一次执行的报告（无报告目录 / 无 summary 为 null） */
  report: ChangeTestReport | null;
  loading: boolean;
  /** 命令 reject（`summary.json` 非法等）；单 suite 错误走 `report.plans[].error` */
  error: string | null;
  /** 手动刷新（显式入口） */
  refresh: () => void;
}

/**
 * 变更测试报告取数：只在页签激活时挂载，按 `revision` 重取（门禁步结束信号）。
 * 不轮询、不跟全局 refreshTick——聊天通知逐条重读大 JSON 没有收益。
 */
export function useChangeTestReport(
  root: string | null,
  id: string | null,
  revision: string,
): ChangeTestReportState {
  const [report, setReport] = useState<ChangeTestReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [tick, setTick] = useState(0);

  const refresh = useCallback(() => setTick((value) => value + 1), []);

  useEffect(() => {
    if (root === null || id === null) {
      setReport(null);
      setLoading(false);
      setError(null);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);
    commands
      .getChangeTestReport(root, id)
      .then((result) => {
        if (cancelled) return;
        setReport(result);
        setLoading(false);
      })
      .catch((reason: unknown) => {
        if (cancelled) return;
        setError(String(reason));
        setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [root, id, revision, tick]);

  return { report, loading, error, refresh };
}
