import type {
  ArchiDriftReport,
  ArchiGraph,
  ArchiRelation,
  ArchiRollupGroup,
  EdgeMark,
} from '../../../types/generated/bindings';
import { markSeverity } from './marks';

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
 *   无对应边）跳过。同 `(from, to)` 多条按报告出现序以 `\n` 拼接（叶级 `reason` 为裸
 *   文本，`exemptKinds` 另行聚合）。
 *
 * 取数层 MUST NOT 区分「未激活 / 不可判 / 依赖事实取不到」——那是判定面的事，这里只按
 * `kind` 取数。两段命中同一元素对时取 `unfulfilled`（冲突只可能来自拼接了不同时点的
 * 报告；「未兑现」是更值得提示的偏差）。**只产边标记**：画布与元素树不呈现节点标记
 * （见 desktop-archi-canvas「节点标记不呈现」），本函数 MUST NOT 改写元素 `mark`
 * ——否则等于维护一份永不渲染的数据。`marks.ts` 的两条通道（颜色 = 标记、线形 =
 * 声明形态）契约**零改动**：本函数只产标记，不碰形状。
 *
 * 入参可以是 `archi_graph` 的整图，也可以是 `archi_module` 的切片（同形 `{elements,
 * relations, diagnostics: []}`、键同叶子 `(from, to)`）——返回图只含入参里的元素与边。
 */
export function driftMarks(report: ArchiDriftReport | null, graph: ArchiGraph): ArchiGraph {
  if (report === null) return graph;

  const exempt = new Map<string, string>();
  for (const entry of report.suppressed) {
    if (entry.from === null || entry.to === null) continue;
    const key = `${entry.from}->${entry.to}`;
    const collected = exempt.get(key);
    exempt.set(key, collected === undefined ? entry.reason : `${collected}\n${entry.reason}`);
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

/** 汇总组的组级标记与理由（取数侧纯函数，与 `driftMarks` 同一取数面）。 */
interface RollupGroupMark {
  /** 组内最严重的贡献子边标记（无贡献子边可见时为 `none`） */
  mark: EdgeMark;
  /** 贡献子边 `[<from> -> <to>]\n <reason>\n` 拼接；全无 reason 为 `null` */
  reason: string | null;
}

/**
 * 汇总组 → 组级标记与理由：贡献叶子边（`group.edges`）在已带标记的切片关系里按
 * `(from, to)` 逐条取回，`mark` 取最严重（[`markSeverity`] 单点），`reason` 只拼带
 * reason 的子边（无 reason 不占行）。
 */
export function rollupGroupMark(
  group: ArchiRollupGroup,
  relations: ArchiRelation[],
): RollupGroupMark {
  const byKey = new Map(
    relations.map((relation) => [`${relation.from}->${relation.to}`, relation]),
  );
  let mark: EdgeMark = 'none';
  let reason: string | null = null;
  for (const edge of group.edges) {
    const relation = byKey.get(`${edge.from}->${edge.to}`);
    if (relation === undefined) continue;
    if (markSeverity(relation.mark) > markSeverity(mark)) mark = relation.mark;
    if (relation.reason !== null) {
      reason = `${reason ?? ''}[${edge.from} -> ${edge.to}]\n ${relation.reason}\n`;
    }
  }
  return { mark, reason };
}
