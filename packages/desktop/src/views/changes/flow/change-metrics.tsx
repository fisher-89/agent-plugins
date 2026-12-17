import { useEffect, useState } from 'react';

import { TextTooltip } from '@/components/standard/tooltip';
import { formatTokens } from '@/lib/token';

import { aggregateChangeMetrics, totalDurationLabel } from './metrics';
import type { FlowNode } from './types';

/** 走秒 tick 周期（活面 running 步在场时整体耗时每秒刷新）。 */
const TICK_MS = 1000;

/** 变更整体度量行：`⏱ <总耗时>` 段 + `tokens <合计>` 段（耗时 = 全部步耗时
 * 累加、步间暂停不计；token = workerAgent 步累加，明细经 TextTooltip 呈
 * 「输入：… / 输出：…」）。无步节点（未跑 / 空史）整行省显。 */
export function ChangeMetricsRow({
  nodes,
}: {
  nodes: readonly FlowNode[];
}): React.JSX.Element | null {
  const ticking = nodes.some((node) => node.live && node.status === 'running');
  const [tickNow, setTickNow] = useState(() => Date.now());
  useEffect(() => {
    if (!ticking) return;
    setTickNow(Date.now());
    const timer = setInterval(() => setTickNow(Date.now()), TICK_MS);
    return () => clearInterval(timer);
  }, [ticking]);
  if (nodes.length === 0) return null;
  const metrics = aggregateChangeMetrics(nodes, tickNow);
  return (
    <div className="mt-1 text-xs text-muted-foreground" data-testid="detail-metrics">
      <span data-testid="detail-metrics-duration">⏱ {totalDurationLabel(metrics.durationMs)}</span>
      <span> ▸ </span>
      <TextTooltip
        text={`输入：${formatTokens(metrics.tokenInput)} / 输出：${formatTokens(metrics.tokenOutput)}`}
      >
        <span data-testid="detail-metrics-tokens">tokens {formatTokens(metrics.totalTokens)}</span>
      </TextTooltip>
    </div>
  );
}
