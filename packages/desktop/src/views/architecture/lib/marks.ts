import type { ArchiRelation } from '../../../types/generated/bindings';

/**
 * 边的两条视觉通道（封闭词汇 / 声明形态，两个纯函数各管一条）。
 *
 * **颜色 = 边标记**（`edgeVisual`）：`none` 主色 / `unfulfilled` 红 / `crossKind` 橙 /
 * `exempt` 灰实线。词汇**外**的值退化为中性且不抛错（标记扩展走「改能力 spec + 同步
 * 对拍语料」两处，不得静默新增）。
 *
 * **线形 = 声明形态**（`granularityDash`）：只声明了类型依赖（`types` 非空、`apis`
 * 空）走虚线，其余实线。两条通道互不读取——形状不因状态变、颜色不因清单变。
 *
 * 标记的**产生**（何时算漂移）不在本模块——本期生产者恒空，渲染契约先立。
 */
export interface EdgeVisual {
  /** 描边色（CSS 变量，随主题） */
  stroke: string;
}

/**
 * 边标记 → 描边色；词汇外与 `none` 同款中性。
 *
 * 入参按 `string` 收面（`EdgeMark` 是其子集）：词汇封闭由退化分支承载——运行时
 * 拿到的词汇外值不崩溃、不空白，扩展词汇仍须「改能力 spec + 同步对拍语料」两处。
 */
export function edgeVisual(mark: string): EdgeVisual {
  switch (mark) {
    case 'unfulfilled':
      return { stroke: 'var(--fail)' };
    case 'crossKind':
      return { stroke: 'var(--warn)' };
    case 'exempt':
      return { stroke: 'var(--muted-foreground)' };
    default:
      return { stroke: 'var(--chart-2)' };
  }
}

/**
 * 边标记的严重度序（**单点**）：`unfulfilled > crossKind > exempt > none`。
 *
 * 按 `EdgeMark` 闭集**全四值**定义——`crossKind` 当前无生产者，仍 MUST NOT 从序中裁掉
 * （否则新生产者进场时这里会静默把它排到最末）。词汇外的值按 `none` 参与比较。
 */
export function markSeverity(mark: string): number {
  switch (mark) {
    case 'unfulfilled':
      return 3;
    case 'crossKind':
      return 2;
    case 'exempt':
      return 1;
    default:
      return 0;
  }
}

/**
 * 关系声明形态 → 虚线模式（`null` = 实线）。
 *
 * 只读两张清单、**不读 `mark`**：线形的唯一生产者是声明形态。纯 `types` 边（值面
 * 无声明、类型面有声明）走虚线，`apis` 非空与两者皆空都走实线——`apis` 优先是刻意
 * 的，一条边同时借值与借类型时中线标记仍按 `apis` 落点。
 */
export function granularityDash(relation: Pick<ArchiRelation, 'apis' | 'types'>): string | null {
  return relation.apis.length === 0 && relation.types.length > 0 ? '6 4' : null;
}
