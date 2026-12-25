# Backend.Core.Archi.Graph

## 定位与功能

内存架构图的**唯一**构建点：节点与出入边索引、1-hop 邻域、子树切片与汇总组原语
（`subtree_slice` / `subtree_rollup`，整棵子树口径）、强连通分量成环检出。

## 环境背景

只消费 `Model`（AST）、`api::paths` 的判定小件与 `foundation::layout` 的目录派生（文件
身份判据的期望路径）；零读盘、零缓存。结构校验、画布、检索、详情、漂移判定读的都是这
一份图。

## 模块内共识

- 只有两端都已声明的关系入图（悬空边留给诊断，不进图）。
- **成环按强连通分量判**（多节点分量或单节点自环），不靠深度遍历撞运气；环上 FQN 排序列出。
- **声明位置判据居输出序前两位**（O(n) 单趟，halt 级）：`misfiledElement`（元素 FQN ≠
  路径派生 FQN——`<archi_models_rel_dir>/<dir_segments>/<leaf_name>.toml`；单段 FQN 期望
  `models/<FQN>.toml`）→ `relationNotOwned`（`relation.file` ≠ `from` 元素声明文件，`from`
  缺席归 `unknownReference` 跳过）→ 其余六类原序（orphanHierarchy / cycle /
  dependsOnAncestor / unknownReference / outsidePath / duplicatePath）。
- 结构诊断非空即停摆：图投影退化为空集合加诊断清单，读面直接报错。
- 节点集合用有序容器承载，输出按 FQN 字节序——同输入同输出。

## 特殊场景

- 元素依赖自己的祖先 → `dependsOnAncestor`（结构诊断）。
- 自环 / 互依赖环 → `cycle`（结构诊断，整图停摆）。
- 手改把元素文件放到别的路径 / 把出边写在别人的文件里 → `misfiledElement` / `relationNotOwned`（整图停摆）。
