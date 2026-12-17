/**
 * 节点度量纯函数模块：毫秒耗时人读分级 + token 缩写 + 缺席判定单点。
 *
 * 缺席 / 0ms 判定收本模块单点（`startedAt <= 0` 等缺席口径 MUST NOT 散落调用
 * 侧魔数比较——flow-view delta 条款）；耗时分级核心 `formatDurationMs` 模块私有
 * （分级边界经导出标签函数覆盖）。
 */

import type { RuntimeFlowNode } from './types';

/** 耗时分级（毫秒 → 人读串）：`< 60_000` 秒一位小数（`1.2s` / `59.9s`，999ms
 * → `1.0s` 边界留痕）；`< 3_600_000` 分 + 整秒余量（`3m20s`）；≥ 3_600_000 时
 * + 两位补零分（`1h05m`）。 */
function formatDurationMs(ms: number): string {
  if (ms < 60_000) {
    return `${(ms / 1000).toFixed(1)}s`;
  }
  if (ms < 3_600_000) {
    return `${Math.floor(ms / 60_000)}m${Math.floor((ms % 60_000) / 1000)}s`;
  }
  const hours = Math.floor(ms / 3_600_000);
  const minutes = Math.floor((ms % 3_600_000) / 60_000);
  return `${hours}h${String(minutes).padStart(2, '0')}m`;
}

/** 已收口步耗时段标签：缺席（旧库行 `startedAt <= 0` 或 `endedAt == null`）→
 * `"-"`；0ms 瞬步（`endedAt <= startedAt`）→ `null`（调用侧省显该段）；正值 →
 * 分级串。 */
export function settledDurationLabel(startedAt: number, endedAt: number | null): string | null {
  if (startedAt <= 0 || endedAt === null) return '-';
  if (endedAt <= startedAt) return null;
  return formatDurationMs(endedAt - startedAt);
}

/** running 走秒段标签：缺席（旧库行 `startedAt <= 0`）→ `"-"`；否则
 * `now - startedAt` 分级串（`now` 由组件 tick 注入，纯函数直测）。 */
export function runningDurationLabel(startedAt: number, now: number): string {
  if (startedAt <= 0) return '-';
  return formatDurationMs(now - startedAt);
}

/** 变更整体汇总：耗时 = 各步耗时累加（不含步间 / run 间空隙）；token = 仅
 * workerAgent 步累加（其余组口径恒 null，缺席按 0 归并）。`durationMs` 为
 * `null` 表示没有任何可测步（无步或全为旧库缺时间行）。 */
export interface ChangeMetrics {
  stepCount: number;
  durationMs: number | null;
  tokenInput: number;
  tokenOutput: number;
  totalTokens: number;
}

/** 单步耗时（毫秒）：已收口步取 `endedAt - startedAt`；仅活面 running 步按
 * `now - startedAt` 走秒；缺席（旧库 `startedAt <= 0` / 非活面 `endedAt == null`
 * 残留）不计入（返回 null）。 */
function stepDurationMs(node: RuntimeFlowNode, now: number): number | null {
  if (node.startedAt <= 0) return null;
  if (node.endedAt !== null) return Math.max(0, node.endedAt - node.startedAt);
  if (node.live && node.status === 'running') return Math.max(0, now - node.startedAt);
  return null;
}

/** 变更整体耗时与 token 汇总（纯函数，`now` 由调用侧 tick 注入）。步间暂停 /
 * 跨 run 空隙天然不计入（只累加各步自身持续时长）；运行中活面步随 `now` 走秒。 */
export function aggregateChangeMetrics(
  nodes: readonly RuntimeFlowNode[],
  now: number,
): ChangeMetrics {
  let durationMs: number | null = null;
  let tokenInput = 0;
  let tokenOutput = 0;
  for (const node of nodes) {
    const stepMs = stepDurationMs(node, now);
    if (stepMs !== null) durationMs = (durationMs ?? 0) + stepMs;
    if (node.group === 'workerAgent') {
      tokenInput += node.tokenInput ?? 0;
      tokenOutput += node.tokenOutput ?? 0;
    }
  }
  return {
    stepCount: nodes.length,
    durationMs,
    tokenInput,
    tokenOutput,
    totalTokens: tokenInput + tokenOutput,
  };
}

/** 整体耗时段标签：无可测步（`durationMs === null`）→ `"-"`；否则分级串
 * （0ms 汇总亦显 `"0.0s"`——整体汇总恒在场呈现，不做单步式省显）。 */
export function totalDurationLabel(durationMs: number | null): string {
  if (durationMs === null) return '-';
  return formatDurationMs(durationMs);
}
