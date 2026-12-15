import type { ArchiDriftReport, ArchiGraph } from '../../../types/generated/bindings';

/**
 * 漂移报告 → 图标记（纯函数：只读报告、零判定、零 IO、零渲染依赖）。
 *
 * 只消费报告的三段（判定在 `desktop-archi-drift` 的判定纯函数里，本函数 MUST NOT
 * 重算归属或违例）：
 * - `errors[]` ∪ `warnings[]` 的 `kind === 'unfulfilledDeclaration'` → 该
 *   `(from, to)` 边 `unfulfilled`（状态色 `var(--fail)`，线形由声明形态另给）。**两段
 *   同读**：同一判据的两档分居两桶（元素有代码 ⇒ `errors[]`；未激活 / 不可判 / 依赖
 *   事实取不到 ⇒ `warnings[]`），只读 `errors[]` 会把三条降级档全部漏掉；
 * - `suppressed[]` 的**成对锚点条目** → 该 `(from, to)` 边 `exempt`（`reason` 随面板呈现；
 *   不按 `kind` 过滤——被任一检查项豁免即置 `exempt`），单元素锚点条目（`element` 条目，
 *   无对应边）跳过。
 *
 * 取数层 MUST NOT 区分「未激活 / 不可判 / 依赖事实取不到」——那是判定面的事，这里只按
 * `kind` 取数。两段命中同一元素对时取 `unfulfilled`（冲突只可能来自拼接了不同时点的
 * 报告；「未兑现」是更值得提示的偏差）。**只产边标记**：画布与元素树不呈现节点标记
 * （见 desktop-archi-canvas「节点标记不呈现」），本函数 MUST NOT 改写元素 `mark`
 * ——否则等于维护一份永不渲染的数据。`marks.ts` 的两条通道（颜色 = 标记、线形 =
 * 声明形态）契约**零改动**：本函数只产标记，不碰形状。
 */
export function driftMarks(report: ArchiDriftReport | null, graph: ArchiGraph): ArchiGraph {
  if (report === null) return graph;

  const exempt = new Map<string, string>();
  for (const entry of report.suppressed) {
    if (entry.from === null || entry.to === null) continue;
    exempt.set(`${entry.from}->${entry.to}`, entry.reason);
  }

  const unfulfilled = new Set<string>();
  for (const entry of [...report.errors, ...report.warnings]) {
    if (entry.kind !== 'unfulfilledDeclaration') continue;
    if (entry.from === null || entry.to === null) continue;
    unfulfilled.add(`${entry.from}->${entry.to}`);
  }

  const relations = graph.relations.map((relation) => {
    const key = `${relation.from}->${relation.to}`;
    if (unfulfilled.has(key)) {
      return { ...relation, mark: 'unfulfilled' as const, reason: null };
    }
    const reason = exempt.get(key);
    if (reason !== undefined) {
      return { ...relation, mark: 'exempt' as const, reason };
    }
    return relation;
  });

  return { ...graph, relations };
}
