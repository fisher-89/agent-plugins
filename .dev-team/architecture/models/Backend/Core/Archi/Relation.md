# Backend.Core.Archi.Relation

## 定位与功能

元素对的边事实取样（`edge_facts`）：模型声明（可空）+ 代码实际用到的名字 + 两桶求差 +
命中点 + 取样面大小。

## 环境背景

读模型声明（漂移判定域的关系对账口径）+ 扫描事实（归属索引与遍历入参）+ 沿线词汇。
取消标志取自 `foundation::cancel`。

## 模块内共识

- **两桶口径唯一**：`edge_used_for` 逐名聚合 + `api_buckets_by_kind` 对两张清单各求差；
  本面与漂移对账共用同一装配，MUST NOT 第二份集合差。
- `declared ∖ used` 无证据（under-approx）≠ 反证；`name_blind` 为真时抑制该桶。
- 取样面大小 = 起点元素拥有的源文件数；未声明的元素对同样是有效查询对象。

## 特殊场景

- `from` 元素不存在 → `Err`（「打错 FQN，不是没依赖」）。
- 无命中 → `used` 空、`occurrences` 空，不报错。
