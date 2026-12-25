# Backend.Core.Archi.Trace

## 定位与功能

拓扑遍历四个 op（`trace_expand` / `trace_path` / `trace_subtree` / `trace_edge`）：多跳
邻域、最短链、子树聚合与元素对边事实的判定原语。

## 环境背景

只读 `Model`（AST）与图邻域；**一次建邻接表**，零跨调用缓存。子树聚合按整棵子树口径
（与 1-hop 邻域区分）。

## 模块内共识

- 三档上限（节点 120 / 边 240 / 子树节点 120）只是活性护栏：超出即截断，`frontier` 是
  「要不要继续展开」的收敛点；计数恒为真值。
- `path` 找不到即 `found = false`（不是错误）；`edge` 对未声明的元素对同样有效。
- 两桶与命中点的判定**唯一一份**在 Relation 面（`edge_facts`），本面 MUST NOT 另算。

## 特殊场景

- 起点元素不存在 → `Err`（打错 FQN）；元素对不存在 → 仍出报告（`declared = null`）。
