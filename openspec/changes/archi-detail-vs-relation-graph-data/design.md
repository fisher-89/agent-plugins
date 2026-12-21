# 设计: archi-detail-vs-relation-graph-data

> **输入**：`proposal.md`（范围 / 风险 / AC-1…AC-9）与六份能力 delta spec（`desktop-archi-model` / `desktop-archi-agent` / `desktop-archi-canvas` / `desktop-archi-contract-panel` / `desktop-archi-drift` / `desktop-ipc-type-bindings`）。
> **本相位已落盘（契约先行）**：`Backend.Core.Archi` 的接口定义 `.dev-team/architecture/models/Backend/Core/Archi.schema.json`（删 `ArchiRelationDetail`、增 `ArchiModulePage` / `ArchiRollupGroup`、rollup 语义 description）、模块文档 `Archi.md` 面地图（坐标行 rollup 措辞、图行补邻域原语、关系行改名 `关系事实`）、生成物 `crates/core/archi/src/lib.i.rs`（`archi_contract(action = "generate")` 重生，零手改）；回溯重做补落 `Desktop.Views.Architecture` 的模块文档 `.dev-team/architecture/models/Desktop/Views/Architecture.md`（随动口径：两态面板塌缩为恒 `ModelInfo`、关系态面板 / `use-archi-relation` / `onEdgeClick` 退场、`surfaceUsage` 改收 `ArchiRollupGroup` 汇总组、接口面仍留白不写 `.schema.json`；见 C13）。
> **回溯重做第二轮（登记类 doc / 注释）**：`Archi.md` 的「名字级两桶」不变量仍写「`relation.rs` 的两桶与 drift 共用 `declared_names` 与 `api_buckets` / 求差入参是 `apis ∪ types`」——`relation_detail` 已删、两消费面（漂移对账与 `archi_trace(edge)` 的 `edge_facts`）实际都走严格种类装配（`edge_used_for` + `api_buckets_by_kind`），并集单点 `declared_names` 零生产调用点（`drift/mod.rs:950-951` 自述）；本相位已改 `Archi.md`（删两桶 / 共用 `declared_names` 表述、按严格种类对账现状改口，C14），另两处注释口径（`drift/mod.rs` 的 `declared_names` doc 自相矛盾、`architecture-panel.tsx:30` 仍指已删「关系面板空态③」）写进 C14 与 `tasks.md` 阶段 12（实现相位落笔）。
> **契约先行窗口已闭合（Q1 定为相位内 B）**：接口定义先动、代码在实现相位追平。`lib.i.rs` 重生后 `apiMissing(ArchiModulePage / ArchiRollupGroup)` 不报（生成声明副本经 `lib.rs` 的 `pub use api_gen::*` 进抽取面，`$defs` 的存在性判据因此已满足）。`Backend.Shell → Backend.Core.Archi` 的 `types` 登记清单差异（去 `ArchiModuleDetail` / `ArchiRelationDetail`、加 `ArchiModulePage`）按 **Q1 裁决 B** 落位：模型声明文件逐字不动（与 AC-9 一致），差异由 `.dev-team/architecture/config.json` 一条 `ignore` 压制进 `suppressed`（`apiRelationMismatch` / `undeclaredApi` / `unusedDeclaration` 三项，`suppressed` 31 → 34 为预期增量）；实测 `errors` / `apiErrors` / `structuralErrors` 全空、`artifacts` 三列全空。「解锁后按 A 翻面、回收 ignore、复读归零」记为后续债务（见 Q1）。

## 与 proposal 的对齐说明

| 项 | 结论 |
|---|---|
| `### 涉及模块` 5 组 | 与模型覆盖一致（`archi_detail` / `archi_resolve` 读数）：`Backend.Core.Archi`（`./packages/desktop/src-tauri/crates/core/archi/`）/ `Backend.Shell`（`./packages/desktop/src-tauri/src/`）/ `Backend.Infra.AgentRuntime`（`./packages/desktop/src-tauri/crates/infra/agent/`）/ `Desktop.Views.Architecture`（`./packages/desktop/src/views/architecture/`）/ `Desktop.GeneratedBindings`（`./packages/desktop/src/types/generated/`）。逐组见下清单。 |
| 追加第 6 组 `Desktop` | proposal 未列、也非禁改；但 `desktop-ipc-type-bindings` 的「前端载荷语料同随」点名 `packages/desktop/src/lib/ipc-contract.test.ts`，`archi_resolve` 对该文件的归属读数 = `Desktop`（`./packages/desktop/src/`，`containsElements: 1`）。按模型归属重分组单列一组（**不静默并进 `Desktop.Views.Architecture`**）。 |
| `### 禁止修改模块` | 四组按 `archi_detail` 覆盖范围翻成文件（见 `### 禁止修改文件`）：`Backend.Infra.ArchiRuntime`（`./packages/desktop/src-tauri/crates/infra/archi/`，10 文件）/ `Desktop.Views.Changes`（`./packages/desktop/src/views/changes/`，68 文件，含 `flow/` 子树）/ `Desktop.Views.Changes.Flow`（`./packages/desktop/src/views/changes/flow/`，30 文件）/ `Backend.Core.Foundation`（`./packages/desktop/src-tauri/crates/core/foundation/`，13 文件）。均不进变更清单。其中两处测试夹具与 `archi_module` 新应答不同形，见 **Q2**。 |
| 模型声明（`.dev-team/architecture/graph/model/*.toml`） | 逐字不动（Q1 定为相位内 B：模型零改动，与 AC-9 一致；不调用 `archi_element` / `archi_relation`）。Shell → Archi 的 `types` 登记差异由 `.dev-team/architecture/config.json` 的 `ignore` 条目压制（见无归属表与 Q1）；「解锁后按 A 翻面并回收 ignore」为后续债务。 |
| 契约资产落点 | `.dev-team/architecture/models/**` 不在任何元素覆盖内（`archi_resolve` 归属 = `null`）⇒ 按覆盖读数归 `### 无归属`（与 `archi-graph-agent-tools` 先例 Q-21 同口径），不挂 `Backend.Core.Archi` 分组。 |
| 契约资产落盘相位（与 proposal 的偏差，显式说明） | proposal 写「接口定义由实现相位落 `.schema.json`，本相位不写」；本相位按 dev-design 的架构写面（接口定义 / 模块文档是手写真相、与 `design.md` 的「公共函数 / API」「类型定义」**同批一致**；生成物只经 `archi_contract(generate)` 刷新）**提前落盘同一批改动**（`Archi.schema.json` / `Archi.md` / `lib.i.rs`，与 `archi-graph-agent-tools` / `rust-reexport-alias-materialization` 两例同形）。实现相位不再手改这几份（要重生成仍走 `archi_contract(generate)`）；净结果与 proposal 的「同批」要求一致——只是把「同批」提前到设计相位，避免 `design.md` 与接口定义各说一套。 |
| 模块文档随动（回溯缺陷修补，本相位补落） | 回溯登记类（doc）缺陷：`Desktop.Views.Architecture` 的模块文档 `.dev-team/architecture/models/Desktop/Views/Architecture.md` 在实现批漏改，仍写已删行为（两态面板 / `relation-info.tsx` / 关系详情按需取数 / 点边选中 / 关系态八段 / `surfaceUsage` 关系清单入参）。本相位按覆盖读数补进 `### 无归属`（`models/**` 元素归属 = `null`，不挂 `Desktop.Views.Architecture` 分组）并已改该文档（C13）：两态塌缩为恒 `ModelInfo`、关系态面板 / `use-archi-relation` / `onEdgeClick` 退场、`surfaceUsage` 改收 `ArchiRollupGroup` 汇总组；接口面仍留白，**不写 `Views/Architecture.schema.json`**。代码与 spec 零改动。 |
| 模块文档随动（回溯缺陷修补 · 第二轮） | `Backend.Core.Archi` 的模块文档 `.dev-team/architecture/models/Backend/Core/Archi.md` 仍写已不成立的「`relation.rs` 的两桶与 drift 共用 `declared_names` / 求差入参是 `apis ∪ types`」——`relation_detail` 已删，生产口径是严格种类对账（`edge_used_for` + `api_buckets_by_kind`），并集单点 `declared_names` 零生产调用点（`#[allow(dead_code)]` 保留）。本相位按覆盖读数改该文档（C14；`models/**` 元素归属 = `null` ⇒ 归 `### 无归属`）：删两桶 / 共用 `declared_names` 表述，按严格种类对账现状改口。另两处代码注释（`drift/mod.rs` 的 `declared_names` doc 自相矛盾、`architecture-panel.tsx:30` 的「关系面板空态③」）属实现相位落笔，登记在 C14 与 `tasks.md` 阶段 12；代码与 spec 零改动。 |
| 接口面状态说明（留白 / 缺失 / `api = none` 三分） | `Desktop.Views.Architecture`：`api = declared` 且 `Views/Architecture.schema.json` 在盘留白（空 schema）——**接口面留白 / 无可用契约**；`Backend.Shell` / `Desktop`：`api = declared` 但 `.schema.json` 不在盘——**接口定义缺失**（`schemaMissing` 存量债，**缺失 ≠ 留白**），无可用契约；`Desktop.GeneratedBindings`：`api = none`——显式无接口面（不写 schema）。四组本相位均不补写。这些分组的「公共函数 / API」与「类型定义」只登记落位与签名，契约处置记 `不适用（无可用契约）`，MUST NOT 被读成「接口定义缺行」。 |

### 验收标准落点

| AC | 落点 |
|---|---|
| AC-1 邻域原语单点 | C1（`graph.rs` 的 `subtree_slice` / `subtree_rollup`）；消费面 C2 / C3 / C4 |
| AC-2 两个消费面同源 | C2（`module_detail_from` 两入口共用同一次 load；`dependsOn` / `dependedBy` 与 `rollup` 同源投影）、C6（`ArchiModulePage` `$defs` / `properties`）、C7（Shell `archi_module` 就地返回页、命令数不变、零新命令）、C8（agent `archi_detail` 形态不变、零重算） |
| AC-3 口径对齐 | C2（`topology_asset` 的 `out` / `in` 读汇总组数）、C3（`resolve.rs` neighbors 走 rollup、`MAX_NEIGHBORS = 20` 切组数；`children` 仍直接子元素）、`resolve_test.rs` 的 `hub_dir` 夹具重写（阶段 3 同批随动）、C1（`graph.neighborhood` 保留） |
| AC-4 前端展示面 | C9（`use-archi-module` / `drift-marks` / `surface-usage` / `use-relation-graph`）、C10（面板与节点、豁免行新文案 `({kinds.join(' / ')})` 缺省省括号） |
| AC-5 退役清理 | C5（`relation.rs` / `lib.rs` / `naming.rs` / `drift/mod.rs`）、C7（Shell 命令与注册行）、C10（`relation-info` / `use-archi-relation` 删除）、C11（绑定重生成） |
| AC-6 DTO / 绑定 | C2（`ArchiModulePage` / `ArchiRollupGroup`）、C6（`$defs` / `properties`）、C11（`bindings:export` + `DTO_TYPES`） |
| AC-7 措辞改口 | C6（schema 三处 + `resolve` op description + `ArchiTopologyAsset` / `ArchiDependsOn` / `ArchiDependedBy` / `ArchiModuleDetail` 的 doc 措辞）、C3（`resolve.rs` 模块头 / `MAX_NEIGHBORS` doc）、C8（`mount.rs` 描述）、C12（`Archi.md` 面地图已落盘；`openspec/specs` 两处措辞随 delta 归档合并） |
| AC-8 判据零改动 | 判据词汇 / drift 规则 / `api::check` 十一条判据的求值零改动；`Backend.Shell → Backend.Core.Archi` 的三项登记差异按 Q1 裁决 B 进 `config.json` `ignore`（`suppressed` 31 → 34 为预期增量），不新增 `errors` / `apiErrors` / 结构错 |
| AC-9 拓扑零改动与版本纪律 | 模型 TOML 逐字不动（Q1 定为相位内 B，与 AC-9 一致）；`packages/desktop/package.json` version patch（C12）；`tauri.conf.json` 跟随、`Cargo.toml` crate 版本行不随动 |
| 回溯缺陷（模块文档随动） | C13（`models/Desktop/Views/Architecture.md`：两态塌缩为恒 `ModelInfo`、关系态面板 / `use-archi-relation` / `onEdgeClick` 退场、`surfaceUsage` 改收 `ArchiRollupGroup` 汇总组；接口面仍留白不写 `.schema.json`；`models/**` 元素归属 = `null` ⇒ 归 `### 无归属`） |
| 回溯缺陷（登记类 doc / 注释 · 第二轮） | C14（`Archi.md`「名字级两桶」不变量删两桶 / 共用 `declared_names` 表述并按严格种类对账现状改口——本相位已落盘；`drift/mod.rs` 的 `declared_names` doc 与 `architecture-panel.tsx` 的 `exemptKinds` 注释口径——实现相位落笔，`tasks.md` 阶段 12） |

## 架构组件 (Architecture Components)

### C1 · 邻域原语单点（`crates/core/archi/src/graph.rs`）

- **职责**：整棵子树口径的邻域分桶与汇总组拼接的唯一实现——`subtree_slice`（切片）与 `subtree_rollup`（汇总组）。MUST NOT 存在第二套子树成员判定 / 边界分桶 / 组内并集 / `description` 拼接。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/graph.rs`（新增 4 个类型 + 2 个函数；`ModelGraph` / `Neighborhood` / `neighborhood()` 逐字不动——`neighborhood()` 保留但**不再喂任何对外邻域**，`edit` 报错文案经 `depends_on` 方法，既有测试仍读它）。
- **依赖**：`crate::model::{Model, Relation}`（零新依赖；不依赖 `dto` / `scan`）。
- **技术**：`BTreeMap` / `BTreeSet` 排序确定性；借用切片 `&'a Relation` / `&'a str`（零克隆边本体）；`pub(crate)`（契约表达不了 `&Model` 入参与借用返回，且消费面全在本 crate——不入 `properties`、不新增 op）。
- **形状**：
  - `T(fqn) = { fqn } ∪ { e.fqn | e.fqn 以 "fqn." 开头 }`（严格 FQN 前缀，逐字沿 `trace.rs::subtree` 的既有判据）。
  - 叶子边分桶（只收 `from ∈ T ∨ to ∈ T`）：`internal`（两端皆在 T）/ `incoming`（T 外 → T 内）/ `outgoing`（T 内 → T 外）；每桶按 `(from, to)` 字典序（与 `archi_graph.relations` 同序口径）。
  - `subtree_slice` 输出 `tree`（T，FQN 字典序）、`members`（T ∪ 跨界端点，FQN 字典序）、三桶。
  - `subtree_rollup` 输出 `outgoing` / `incoming`（组序按 `target` 字典序）：`outgoing` 按 `relation.to` 归组、`incoming` 按 `relation.from` 归组；组内 `apis` / `types` 为贡献子边并集（去重 + 字典序）；`edges` 为贡献叶子边 `{ from, to }`（模型 `(from, to)` 序，组内唯一）；`description` = 每条贡献子边一行 `[<实际from> -> <实际to>]\n <desc>\n` 拼接（`desc` 为 `None` 时头行仍在、正文行缺；单边组不省头行）。

### C2 · 投影与契约类型（`crates/core/archi/src/dto.rs`）

- **职责**：邻域原语到线面 DTO 的唯一投影——`module_detail_from`（两入口共用同一 load）、`module_page`（`archi_module` 出参）、`ArchiModulePage` / `ArchiRollupGroup` 两个新具名 DTO；`ArchiRelationDetail` 退场。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/dto.rs`。
- **依赖**：`crate::graph::{subtree_slice, subtree_rollup, SubtreeRollup}`（C1）、既有 `load` / `to_element` / `interface_asset` / `reexport_aliases_of`。
- **技术**：手写 `specta::Type` 结构（真身）；`slice` / `rollup` / `edges` 项的内联形状由 `#[specta(inline)]` 的容器结构承载（**只新增两个具名 DTO 类型**——`ArchiModulePage` / `ArchiRollupGroup`，不进 `DTO_TYPES` 的容器结构不具名出线，见 Q3）。
- **要点**：
  - `module_detail` 变薄包装：`load` → 诊断前置 → `module_detail_from(&root, &loaded, fqn)`；签名与错误文案逐字不变（agent `archi_detail` 零改）。
  - `module_detail_from` 的 `dependsOn` / `dependedBy` 从 `subtree_rollup` 投影（只裁剪 `{target, description}` / `{source, description}`，零重算）；`children` 仍取 `neighborhood` / `children`。
  - `topology_asset` 的 `out` / `in` 改读汇总组数（`rollup.outgoing.len()` / `rollup.incoming.len()`）；`module_page` 的一次 `subtree_rollup` 结果同时喂 `detail`（`dependsOn` / `dependedBy` / `topology`）与 `rollup` 段，**同一次 load 只算一次 rollup**。
  - `module_page(root, fqn) -> Result<ArchiModulePage, String>`：`load`（诊断非空即 `Err`，与 `module_detail` 同口径）→ `module_detail_from` → `slice` / `rollup` 投影；`slice.elements` = `members` 的 `to_element` 投影（FQN 字典序）、`slice.relations` = 三桶合并后按 `(from, to)` 序的 `ArchiRelation` 投影。

### C3 · 坐标层（`crates/core/archi/src/resolve.rs`）

- **职责**：`archi_resolve` 的 `neighbors` 换汇总组语义（`dependsOn` / `dependedBy` 组数、每组 `target` + 拼接 `description`）；`MAX_NEIGHBORS` 从「每侧边数上限」变「每侧**组数**上限」。
- **文件**：`crates/core/archi/src/resolve.rs`。
- **依赖**：C1（`subtree_rollup`）。
- **技术**：`resolve_element` 不再调 `graph.neighborhood(fqn)` 取邻接（`children` 仍取 `graph.children`）；`truncated = outgoing.len() > MAX_NEIGHBORS || incoming.len() > MAX_NEIGHBORS`；每侧 `take(MAX_NEIGHBORS)`。
- **措辞**：模块头（2 处「一跳邻居」）、`MAX_NEIGHBORS` doc、`resolve_element` doc 改汇总组语义（AC-7）。

### C4 · 拓扑层（`crates/core/archi/src/trace.rs`）

- **职责**：`trace_subtree` 走 `subtree_slice`（同一 slice）；节点 / 边的 120 / 240 上限与 `truncated` 留本层；`counts` 仍为三类边真值。
- **文件**：`crates/core/archi/src/trace.rs`。
- **依赖**：C1（`subtree_slice`）。
- **技术**：`nodes` 取 `slice.tree`（T 成员）前 120（`truncated` 初值 = `slice.tree.len() > MAX_SUBTREE_NODES`）；三类边取三桶各前 240（超出即 `truncated = true`）；`counts` = `slice.internal.len()` / `slice.incoming.len()` / `slice.outgoing.len()`（未截断真值）；`TraceNode` / `TopologyEdge` 构造沿用既有 `node_of` / `edge_of`。`trace_expand` / `trace_path` / `trace_edge` 逐字不动。

### C5 · 退役清理（`relation.rs` / `lib.rs` / `api/naming.rs` / `drift/mod.rs`）

- **职责**：`archi_relation` 与 `relation_detail` 的下游退场；`edge_facts` 保留（`archi_trace(edge)` 与漂移对账共用）。
- **文件**：`crates/core/archi/src/relation.rs`、`lib.rs`、`api/naming.rs`、`drift/mod.rs`。
- **依赖**：无新增外部依赖；被删的 `relation_detail` 唯一消费面是 `commands/archi` 的 `archi_relation`（C7 同批删除）；`edge_facts` 保留既有两消费面（`trace.rs::trace_edge`、`drift` 对账的 `api_buckets_by_kind`）；`lib.rs` 出口面变更依赖 C2 的 `ArchiModulePage` 真身落位。
- **技术**：零新增依赖、零新机制——纯文本删除（`relation_detail` 函数体 / import / 模块头段落的既有文本编辑）与 `pub use` 出口面调整（`lib.rs` 的 use 列表增删，逐字编辑）；`api/naming.rs` / `drift/mod.rs` 只改 doc 注释文本、判据代码零触碰；无生成物。
- **要点**：删 `relation_detail` 函数 + 其 `ArchiRelationDetail` import + 模块头「详情面」段；`lib.rs` 出口 `pub use relation::{edge_facts, relation_detail};` → `pub use relation::edge_facts;`；`lib.rs` 的 `pub use dto::{…}` 增 `ArchiModulePage`（`ArchiRollupGroup` 不进根导出面）；`api/naming.rs` 的 `companion_map` doc 与 `drift/mod.rs` 的 `api_buckets` doc 把「`archi_relation` 详情 / `relation::relation_detail`」改成「`archi_trace(edge)` 的 `edge_facts`」（判据语义零改动）；`drift/mod.rs` 的 `declared_names` doc **不按「两消费面共用」改口径**（该函数零生产调用点，照抄会自相矛盾）——按 **C14** 的现状口径重写（删「两消费面共用本函数 / 事实面 kind-blind / 两桶只能按并集求差」，改记零生产调用点的并集单点）。

### C6 · 契约资产（`Archi.schema.json` + `Archi.md` + `lib.i.rs`）

- **职责**：接口定义 / 模块文档 / 生成物的同批定稿（本相位已落盘）。
- **文件**：`.dev-team/architecture/models/Backend/Core/Archi.schema.json`、`Archi.md`、`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`。
- **依赖**：C1（`subtree_slice` / `subtree_rollup` 的语义是 description 文案的准据）、C2（`ArchiModulePage` / `ArchiRollupGroup` / `ArchiModuleDetail` 等真身与 `$defs` 同名同形）；生成器 `archi_contract(action = "generate")`（既有，本批零改动）。
- **技术**：schema 手写真相；`lib.i.rs` 只经 `archi_contract(action = "generate")` 写（MUST NOT 手改）。
- **落盘内容**：
  - 删 `$defs.ArchiRelationDetail` 与 `properties.ArchiRelationDetail`；
  - 增 `$defs.ArchiModulePage`（`detail` / `slice` / `rollup` 嵌套；`slice` / `rollup` 为值位内联 object）、`$defs.ArchiRollupGroup`（`target` / `description` / `apis` / `types` / `edges[{from,to}]`），并在 `properties.ArchiModulePage` 导出；
  - description 改 rollup 语义：`ResolveNeighbors`（含 `dependsOn` / `dependedBy` / `truncated` 三字段）、`ResolveElement.neighbors`、`ResolveNeighbor`（含 `target` / `description`）、`properties.resolve.x-function.description` 的「一跳邻居是谁」、`ArchiTopologyAsset`（`out` / `in` 组数 + 类型描述）、`ArchiModuleDetail.dependsOn` / `dependedBy`、`ArchiDependsOn` / `ArchiDependedBy`；
  - `Archi.md` 面地图：`坐标` 行 rollup 措辞、`图` 行补邻域原语、`关系详情` 行 → `关系事实`（`edge_facts`）；
  - `lib.i.rs` 由 `archi_contract(generate)` 重生（`ArchiRelationDetail` 段消失、`ArchiModulePage` / `ArchiRollupGroup` 段出现；内联 object 字段按 L1 已知静默落 `serde_json::Value` 声明副本，见 Q3）。

### C7 · Shell 命令面（`packages/desktop/src-tauri/src/commands/archi/mod.rs`）

- **职责**：IPC 命令面：`archi_module` 返回 `ArchiModulePage`；`archi_relation` / `archi_relation_inner` 删除；注册行删除。
- **文件**：`commands/archi/mod.rs`、`commands/mod.rs`（`all_commands!` 删 `archi_relation` 一行）、`commands/archi/mod_test.rs`、`bindings/mod_test.rs`（随动）。
- **依赖**：`archi::dto::module_page`（C2）。
- **技术**：`archi_module_inner(root: &Path, element: &str) -> Result<ArchiModulePage, String>`：`check_root` → `dto::module_page(root, element)`（错误映射逐字不变）；imports 换面（去 `ArchiModuleDetail` / `ArchiRelationDetail`，加 `ArchiModulePage`）；登记差异按 Q1 裁决 B 由 `config.json` `ignore` 压制（模型 TOML 零改动）。

### C8 · Agent 工具面（`crates/infra/agent/src/sdk/mount.rs`）

- **职责**：`archi_resolve` 的工具描述改 rollup 措辞；工具名 / 参数 schema / 执行体零改动（`archi_detail` / `archi_resolve` 的邻域已由 C2 / C3 在领域层换面，agent 侧只转投影）。
- **文件**：`crates/infra/agent/src/sdk/mount.rs`（描述文本；`ARCHI_RESOLVE_TOOL` 常量 doc）、`crates/infra/agent/src/sdk/archi_tool.rs`（模块头「一跳」措辞）、`crates/infra/agent/src/sdk/archi_tool_test.rs`（`dependsOn[0].description` 断言随动）。
- **依赖**：C2（`module_detail` 的 `dependsOn` / `dependedBy` 换汇总组投影）、C3（`resolve` 的 neighbors 换汇总组）；既有 `archi::trace_edge` → `edge_facts`；agent 写工具 `archi_relation` 零改动。
- **技术**：纯文案改口（工具描述字符串与模块头 doc）+ 既有断言文本随动；工具名 / 参数 schema / 执行体零改动，零新依赖、零契约变更。
- **约束**：`archi_detail` 的描述不动（不逐字段枚举）；`archi_trace(edge)` 仍走 `archi::trace_edge` → `edge_facts`；写工具 `archi_relation`（agent 侧）零改动。

### C9 · 前端取数层与图数据（`views/architecture/{hooks,lib,components/graph}`）

- **职责**：`archi_module` 新应答的消费；画布数据换 `slice` + `detail.children` + `rollup`；`driftMarks` 喂切片；`surfaceUsage` 吃 `rollup.incoming`；组级 `mark` / `reason` 聚合纯函数。
- **文件**：`hooks/use-archi-module.ts`（+ `.test.ts`）、`lib/drift-marks.ts`（+ `.test.ts`）、`lib/marks.ts`（`marks.test.ts` 实为零 diff，不列）、`lib/surface-usage.ts`（+ `.test.ts`，`lib/surface-items.test.ts` 同批随动）、`components/graph/use-relation-graph.ts`（+ `.test.ts`）、`components/graph/node-relation-graph.tsx`。
- **依赖**：C2（`ArchiModulePage` 三段真身）、C11 的绑定重生成产物（`bindings.ts` 的 `ArchiModulePage` / `ArchiRollupGroup` 类型先于本组在盘——`bindings:export` 前置于本组，见 `tasks.md` 阶段 7）；既有 `lib/marks.ts` / `lib/drift-marks.ts` / `lib/surface-usage.ts`。
- **技术**：纯函数 + `useMemo`；结果按 `(page 切片, focus)` 缓存（`useRelationGraph` 的 memo 依赖换 `page` 引用）；三分桶（inside / outgoing / incoming）留在视图派生层（IPC 不出桶）。
- **要点**：
  - `useArchiModule` 返回 `{ detail, slice, rollup, loading, error }`（三段均取自同一 `ArchiModulePage`；无根 / 无选中 / 未回数均为 `null`）；触发条件与组合键零改动（每聚焦恰两次：`ModelInfo` 与右栏视图各一次）。
  - `driftMarks(report, graph)` 函数体零改动，唯一例外：`suppressed` 同键多条从覆盖写改 `\n` 拼接；入参由全量 `ArchiGraph` 改切片构造的 `{ elements: slice.elements, relations: slice.relations, diagnostics: [] }`。
  - `marks.ts` 增设严重度序单点（`unfulfilled > crossKind > exempt > none`，四值全定义，`crossKind` 无生产者不得裁剪）；`edgeVisual` / `granularityDash` 逐字不变。
  - 组级 `mark` / `reason` 聚合在 `drift-marks.ts` 的纯函数里（贡献子边标记取最严重；`reason` = 有 reason 的贡献子边 `[<from> -> <to>]\n <reason>\n` 拼接）。
  - `surfaceUsage(incoming: ArchiRollupGroup[]): SurfaceUsage`：入参即 `rollup.incoming` 组（已按焦点入向切好，旧签名的 `fqn` 过滤参数随入参收窄去掉——不再有 `to === fqn` 过滤）；每组 `target` 为声明者、`apis` / `types` 摊进两张表（组内已并集去重，表内按元素去重）；`callersOf` / `SurfaceUsage` 不变。
  - `useRelationGraph(page, focus)`：删 `toNeighborhood` 与 `isChildFqn` 正则；`inside` 成员 = `detail.children` 精确 FQN 集合、`outgoing` / `incoming` 成员 = `rollup` 组（每组一枚徽章节点）；线形 / 权重 / hover 读组的 `apis` / `types` 并集；边数据取切片叶子边。

### C10 · 前端面板与退役清理（`views/architecture/components`）

- **职责**：两态面板塌缩成单态 `ModelInfo`；删 `RelationInfo` / `useArchiRelation`；`ApiPanel` 吃 `rollup.incoming`；`ModelInfo` 增 `exemptKinds`；豁免行文案改 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`（kinds 查不到时省去括号 → `{from} → {to}：已豁免：{reason}`）。
- **文件**：`components/architecture-panel.tsx`（+ `.test.tsx`）、`components/dashboard/architecture-dashboard.tsx`、`components/dashboard/architecture-node.tsx`、`components/dashboard/api-panel.tsx`（+ `.test.tsx`）、`components/model-info.tsx`（+ `.test.tsx`）、`architecture-view.test.tsx`（夹具随动）；**整件删除** `components/dashboard/relation-info.tsx`（+ `.test.tsx`）、`components/dashboard/use-archi-relation.ts`（+ `.test.ts`）。
- **依赖**：C9（`useArchiModule` 三段、`driftMarks` 组级聚合、`surfaceUsage` 入参、`useRelationGraph` 新签名）、C11 的绑定重生成产物（`ArchiModulePage` / `ArchiRollupGroup` 类型）；既有 `report.suppressed` 的 `exemptKinds` 聚合构造（零新 invoke）。
- **技术**：`ArchitecturePanel` 不再算 `marked`（`driftMarks` 移入右栏），把 `report` 原样透传给 Dashboard → Node；`exemptKinds` 构造保留在 Panel（`report.suppressed` 成对条目按 `from->to` 聚合，零新 invoke）。
- **要点**：
  - `InspectorInputs` 去 `selection` / `onRetry`、加 `exemptKinds`；`CardHeader` 恒 `ModelInfo`（两态塌缩）。
  - 右栏视图（`ArchitectureNode`）持 `useArchiModule` 的 `ArchiModulePage` 载荷：`slice` 构造 `driftMarks` 的图入参 → `markedSlice`；`ModelInfo` 收 `relations = markedSlice.relations`（**仅切片内豁免边**）与 `exemptKinds`；`NodeRelationGraph` 收 `page`（slice / rollup / children）+ `markedSlice`。`ModelInfo` 自身的 `useArchiModule` 只取 `detail`（第二处调用，计数仍 2）。
  - `NodeRelationGraph`：删 `selectedEdge` / `onSelectEdge` / `onEdgeClick` 接线；徽章节点按汇总组出（同目标一条）；`archi-canvas-node` 等 testid 不变。
  - `ApiPanel`：`relations: ArchiRelation[]` → `incoming: ArchiRollupGroup[]`；`usage = surfaceUsage(incoming)`；其余四态 / 抽屉 / 分组 / 排序逐字不动。
  - `ModelInfo`：`ElementDrawerProps` 加 `exemptKinds: string[] | null`（`ExemptSection` 的 kind 清单）；豁免行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`——查不到 kinds 时**省去括号**（`{from} → {to}：已豁免：{reason}`）；`reason` 裸文本、同 `(from, to)` 多条以 `\n` 拼接；前缀 `[from -> to]` 只给组级（叶级行不重复）；testid `archi-exempt-reason` 沿用。

### C11 · 生成绑定与守卫（`Desktop.GeneratedBindings` + `Desktop`）

- **职责**：`bindings:export` 重生两条产物；命令 / DTO 清单守卫随动；`ipc-contract.test.ts` 载荷语料换面。
- **文件**：`packages/desktop/src/types/generated/{bindings.ts,bindings.zod.ts}`（生成物，经 `pnpm run bindings:export`）、`packages/desktop/src-tauri/src/bindings/mod_test.rs`、`packages/desktop/src/lib/ipc-contract.test.ts`。
- **依赖**：C2（`ArchiModulePage` / `ArchiRollupGroup` 真身是导出源）、C7（命令面七条与 `archi_module` 新出参）；`export-bindings` 导出器（既有，零改动）。本组产物是 C9 / C10 的类型前置（`bindings.ts` 的 `ArchiModulePage['slice']` / `ArchiRollupGroup`）。
- **技术**：`pnpm run bindings:export`（`cargo run -p export-bindings` + zod 自检）；`bindings.zod.check.ts` 期望零 diff。
- **要点**：生成物含 `export type ArchiModulePage`（`slice` / `rollup` 内联）与 `export type ArchiRollupGroup`（`edges` 项内联）；`archiRelation` 包装与 `ArchiRelationDetail` 零命中；`DTO_TYPES` 121 → 122、`ARCHI_DTO_TYPES` 26 → 27。

### C12 · 措辞改口与版本（本相位已落盘 + 版本纪律）

- **职责**：AC-7 的措辞全集；version patch。
- **文件**：`Archi.schema.json` / `Archi.md`（本相位已落盘，见 C6）、`resolve.rs` / `mount.rs` / `archi_tool.rs`（实现相位，见 C3 / C8）、`openspec/specs/desktop-archi-agent/spec.md` 两处（随 delta 归档合并）、`packages/desktop/package.json`（version patch +1；`src-tauri/tauri.conf.json` 的 `"version": "../package.json"` 跟随、`src-tauri/Cargo.toml` 的 crate 版本行**不随动**）。
- **依赖**：C6（schema / `Archi.md`，本相位已落盘）、C3 / C8（实现相位的措辞）、六份能力 delta spec 的归档合并（`openspec/specs` 两处措辞）。
- **技术**：字符串文案改口（零行为）与 `package.json` 的 `version` 字段 patch 递增（`tauri.conf.json` 经 `"version": "../package.json"` 跟随）；零生成物。

### C13 · 模块文档随动（`models/Desktop/Views/Architecture.md`，回溯缺陷修补，本相位已落盘）

- **职责**：补上 `Desktop.Views.Architecture` 模块文档的随动——实现相位落地的公开行为已变（两态面板塌缩为恒 `ModelInfo`、关系态面板与点边取数面退场、画布数据面换 `slice` / `detail.children` / `rollup`、`surfaceUsage` 改收入向汇总组），文档仍写已删行为 ⇒ 按实现事实改口。接口面不动：**留白维持，不写 `.schema.json`**。
- **文件**：`.dev-team/architecture/models/Desktop/Views/Architecture.md`（唯一改动文件；归属 `### 无归属`——`models/**` 元素归属 = `null`，不挂 `Desktop.Views.Architecture` 分组）。
- **依赖**：C9 / C10（前端落地后的真实行为是改口准据）、C11（`ArchiModulePage` / `ArchiRollupGroup` 出线形状）；不依赖新工具、零新生成物（`Views/Architecture.schema.json` **不写**）。
- **技术**：手写模块文档的文本改口（零代码 / 零 spec）；文档正文整读后逐段对齐实现。
- **随动口径**：
  - 两态塌缩为恒 `ModelInfo`：职能段、部件地图（删 `relation-info.tsx` 行、画布面板改「三 tab + 单态元素面板装配」、元素面板行改「概览 / 契约 / 入口文档 / 豁免（行带 kinds 清单）」）、「信息面板两态」段改「元素信息面板」单态（段序固定；豁免段行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`、kinds 查不到省括号、`reason` 裸文本 `\n` 拼接、`[from -> to]` 只给组级；删「模型行号是契约面」一行）；
  - 关系态面板 / `use-archi-relation` / `onEdgeClick` 退场：取数纪律表删「关系详情」行、「失败面相互独立」去关系详情、删「关系详情按需取数」段（补「元素详情一次应答整页 `ArchiModulePage`、每聚焦恰两次、零按需查询」）；交互面改「点节点 = 切聚焦；边不可点（关系面板与点边取数面已退役，点击边零响应）」；线形段去「右栏关系面板徽标 / 选中边加粗（2px）」措辞；
  - 画布数据面：邻域三桶改「取自 `archi_module` 页载荷（零前端再切）」——`slice.elements` / `slice.relations`、`detail.children` 精确 FQN 集合、分区成员 = `rollup` 汇总组（每组一枚徽章）；边标记段补 `\n` 拼接与「喂切片与组级聚合」（`driftMarks` 喂切片、组 `mark` 取最严重、严重度序单点 `unfulfilled > crossKind > exempt > none` 四值全定义、组 `reason` 拼接）；
  - `surfaceUsage` 改收 `ArchiRollupGroup`：部件地图入向反查行、公共面分段「依赖面来自入向汇总组（`rollup.incoming`）」与「依赖方向是入向」段（组 `target` 即声明者、组 `apis` / `types` 为组内并集、组数即依赖数）；
  - 计数随动：部件地图取数面「六个 fetch hook」→「五个 fetch hook」、不变量（两个面板 → 元素信息面板、六个 hook → 五个 hook、邻域分区只读 `archi_module` 页载荷、组级标记只经 `rollupGroupMark` / `markSeverity`）、承载理由同改；
  - 接口面仍留白：`## 契约面留白` 段维持，**不写 `.dev-team/architecture/models/Desktop/Views/Architecture.schema.json`**。
- **约束**：代码与六份能力 delta spec 零改动（回溯裁定）；文档内容以已落地实现为准，MUST NOT 引入未实现的行为描述。

### C14 · 登记类 doc / 注释随动（回溯缺陷修补 · 第二轮）

- **职责**：把三处「doc / 注释与实现不一致」的登记类缺陷（回溯两项阻断）改口到实现现状——① `Archi.md` 的「名字级两桶」不变量仍写「`relation.rs` 的两桶与 drift 共用 `declared_names` 与 `api_buckets` / 求差入参是 `apis ∪ types`」（`relation_detail` 已删；两消费面实际走严格种类装配，并集单点 `declared_names` 零生产调用点——`drift/mod.rs:950-951` 自述）；② `drift/mod.rs` 的 `declared_names` doc 自相矛盾（前半写「两消费面（漂移对账与 `archi_trace(edge)` 的 `edge_facts`）共用本函数；事实面 kind-blind……两桶只能按并集求差」，后半写「`archi_relation` 退役后两消费面实际都走严格种类装配（`api_buckets_by_kind`），并集口径暂无生产调用点」）；③ `architecture-panel.tsx:30` 的注释仍指已删的「关系面板空态③」。
- **文件**：`.dev-team/architecture/models/Backend/Core/Archi.md`（**本相位已改**，归属 `### 无归属`——`models/**` 元素归属 = `null`）、`crates/core/archi/src/drift/mod.rs`（`declared_names` doc 注释；实现相位）、`src/views/architecture/components/architecture-panel.tsx`（`exemptKinds` 注释；实现相位）。
- **依赖**：实现相位已落地的严格种类对账（`edge_used_for` + `api_buckets_by_kind`）、`relation_detail` / `archi_relation` 退场（C5 / C7）、`RelationInfo` 退场与 `exemptKinds` 改接线 `ModelInfo.ExemptSection`（C10）。零新工具、零生成物、零代码行为改动。
- **技术**：纯文本改口（模块文档段落重写 + 两处源码注释改写）；MUST NOT 触碰函数签名 / 函数体 / 判据代码 / 生成物。
- **现状口径**：
  - **`Archi.md`（本相位已落盘）**：不变量「名字级两桶只对写了 `apis` 或 `types` 的关系」删去「求差入参是 `apis ∪ types`」与「`relation.rs` 的两桶与 drift 共用 `declared_names` 与 `api_buckets`」表述，改按严格种类对账现状：`edge_used_for` 逐名聚合（值优先 + 伴生名归一）产 `used_apis` / `used_types`；`api_buckets_by_kind` 对两张清单各调一次 `api_buckets` 出四桶（值未声明 / 类型未声明 / apis 未用 / types 未用）；两消费面（漂移对账与 `archi_trace(edge)` 的 `edge_facts`）共用同一装配、MUST NOT 第二份集合差；闸门在两张清单皆空时跳过；`used ∖ declared` 恒提示（`undeclaredApi`）；`declared ∖ used` 按元素事实分档（`unusedDeclaration`：元素有代码即拦、三条降级（元素无代码 / 引用方命中未解析 / 引入方零跨元素事实）为提示）；名字不可枚举（`globImport`）抑制 `declared ∖ used` 两桶；`declared ∖ used` 的文案按来源清单分组（「apis 中 …；types 中 …」）。**不再提 `declared_names`**（零生产调用点的内部并集单点不属模块不变量）。面地图「关系事实」行与其余措辞不动。
  - **`drift/mod.rs` 的 `declared_names` doc（实现相位）**：删去「两消费面（漂移对账与 `archi_trace(edge)` 的 `edge_facts`）共用本函数」与「事实面 kind-blind（Rust `use` 不区分值 / 类型），两桶只能按并集求差——种类错位（类型名写进 `apis` 等）需要逐名种类事实，属后续轮」两段（与同 doc 末段自相矛盾，且消费侧逐名种类事实已落地），收成单一现状口径：并集单点 = `apis ∪ types`（`apis` 在前、`types` 在后，各自原文序）；**零生产调用点**——漂移对账与 `archi_trace(edge)` 的 `edge_facts` 两消费面都走严格种类装配（`edge_used_for` + `api_buckets_by_kind`），`archi_relation` / `relation_detail` 退役后无并集求差面；`#[allow(dead_code)]` 保留为 `apis ∪ types` 的单一定义点，避免下一位读者另写一份并集；跨清单同名在解析期已拒收。函数签名、函数体与 `#[allow(dead_code)]` 零改动。
  - **`architecture-panel.tsx` 的 `exemptKinds` 注释（实现相位）**：注释里的「关系面板空态③ 呈现」改「元素信息面板 `ModelInfo` 的豁免段（`ExemptSection`）行文案呈现」；其余字句（「报告已取回、零新 invoke；单元素锚点条目无对应边跳过，同元素对多条按报告出现序去重追加」）与 `exemptKinds` 构造零改动。
- **约束**：代码行为、判据词汇、六份能力 delta spec、`Archi.schema.json`、`lib.i.rs`、`Views/Architecture.md` 零改动；`archi_check` 读数不变（`status = warnings` / `passed = true` / `errors 0` / `apiErrors 0` / `artifacts` 三列全空 / `suppressed 34`）。

## 变更清单 (Change Inventory)

> **登记口径**：`*_test.rs` / `*.test.ts(x)` 是文件范围登记的一部分；既有断言的机械随动（换名 / 换形状 / 删旧用例）写进所在模块的文件表**并作为所属源码任务的「同批随动」子句**；新增用例归独立测试相位，本清单不列新增用例内容。
> **边界四态**：模块分组（下六组）= 实现相位要改的文件；`### 无归属` = 不属任何模块分组的文件（契约资产与 change 自己的文稿、版本文件）；`### 禁止修改文件` = proposal 禁令经覆盖范围翻译的文件（零改动）；`### 公共函数 / API` 与 `### 类型定义` = 跨组的签名 / 类型汇总表。

### 模块 `Backend.Core.Archi`

- **入口**：`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/core/archi/`（单条）
- **修改意图**：`新增行为`（新增邻域原语与 `ArchiModulePage` 出线面；`relation_detail` / `ArchiRelationDetail` 退场；`archi_detail` / `archi_resolve` 邻域语义换 rollup）

**新增文件**

<!-- 本模块零新增源文件：邻域原语落既有 `graph.rs`，投影落既有 `dto.rs`，测试落既有 sidecar（`graph_test.rs` / `dto_test.rs` / `resolve_test.rs` / `trace_test.rs` / `relation_test.rs` / `lib_test.rs`）。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `crates/core/archi/src/graph.rs` | 新增 `SubtreeSlice<'a>`（`tree` / `members` / `internal` / `incoming` / `outgoing`）、`SubtreeRollup`（`outgoing` / `incoming`）、`RollupGroup`（`target` / `description` / `apis` / `types` / `edges`）、`RollupEdge`（`from` / `to`）与 `pub(crate) fn subtree_slice(model: &Model, fqn: &str) -> SubtreeSlice<'_>` / `pub(crate) fn subtree_rollup(model: &Model, fqn: &str) -> SubtreeRollup`；`ModelGraph` / `Neighborhood` / `neighborhood` / `depends_on` / `depended_by` / `children` / `diagnostics` 逐字不动 | C1 唯一实现；`tree` 是 T 的唯一判定产出（trace 的 `nodes` 来源），`members` = T ∪ 跨界端点（IPC 切片来源） |
| `crates/core/archi/src/dto.rs` | 删 `ArchiRelationDetail`；新增 `ArchiModulePage { detail, slice, rollup }` / `ArchiRollupGroup { target, description, apis, types, edges }`（+ 三个内联容器结构，`#[specta(inline)]`）；新增 `pub fn module_page(root: &Path, fqn: &str) -> Result<ArchiModulePage, String>`；拆 `pub(crate) fn module_detail_from(root: &Path, loaded: &Loaded, fqn: &str) -> Result<ArchiModuleDetail, String>`（`module_detail` 变薄包装、签名不变）；`dependsOn` / `dependedBy` 从 `subtree_rollup` 裁剪投影；`topology_asset` 改吃 rollup（`out` / `in` = 组数）；`ArchiDependsOn` / `ArchiDependedBy` / `ArchiTopologyAsset` / `ArchiModuleDetail` 的 doc 随措辞改口 | C2；两入口各自只 `load` 一次；`module_page` 的 `slice.relations` = 三桶合并按 `(from, to)` 序 |
| `crates/core/archi/src/resolve.rs` | `resolve_element` 的 `neighbors` 改吃 `subtree_rollup`（`dependsOn` ← `outgoing`、`dependedBy` ← `incoming`，只投影 `{target, description}`）；`truncated` 与 `take(MAX_NEIGHBORS)` 改按组数；`children` 仍取 `graph.children`；模块头 / `MAX_NEIGHBORS` doc / `resolve_element` doc 改汇总组语义 | C3；`MAX_NEIGHBORS = 20` 值不变 |
| `crates/core/archi/src/trace.rs` | `subtree` 改吃 `subtree_slice`：`nodes` 取 `slice.tree`（前 `MAX_SUBTREE_NODES`）、三桶各取前 `MAX_SUBTREE_EDGES`、`counts` = 三桶长（真值）、`truncated` 口径不变；模块头 doc 补「邻域原语单点在 `graph.rs`」；`trace_expand` / `trace_path` / `trace_edge` 零改动 | C4 |
| `crates/core/archi/src/relation.rs` | 删 `relation_detail` 与其 `ArchiRelationDetail` import、模块头「详情面」段；模块头与 `facts_at` doc 只余 `edge_facts`；`edge_facts` / `facts_at` 本体零改动 | C5（AC-5） |
| `crates/core/archi/src/lib.rs` | `pub use relation::{edge_facts, relation_detail};` → `pub use relation::edge_facts;`；`pub use dto::{…}` 增 `ArchiModulePage`（`ArchiRollupGroup` 不进根导出）；其余出口逐字不动 | C5 |
| `crates/core/archi/src/api/naming.rs` | `companion_map` doc 的「drift 对账与 `archi_relation` 详情共用」→「漂移对账与 `archi_trace(edge)` 的 `edge_facts` 共用」 | C5（AC-5 措辞） |
| `crates/core/archi/src/drift/mod.rs` | `api_buckets` doc 的「两消费面（drift 对账与 `relation::relation_detail`）」→「漂移对账与 `archi_trace(edge)` 的 `edge_facts`」；`declared_names` doc 按 **C14** 现状口径重写（删「两消费面共用本函数 / 事实面 kind-blind / 两桶只能按并集求差」的自相矛盾表述；改记并集单点零生产调用点、`#[allow(dead_code)]` 保留、两消费面走严格种类装配）；函数签名与语义、判据词汇、`severity` 零改动 | C5（AC-5 / AC-8）+ C14（回溯修补 · 第二轮） |
| `crates/core/archi/src/drift/mod_test.rs` | 既有 doc 措辞随动：两处注释的「`relation::relation_detail`」→「`archi_trace(edge)` 的 `edge_facts`」（另一处夹具注释缩进随动）；断言与夹具零改动 | 同批随动（AC-5 措辞） |
| `crates/core/archi/src/edit/mod_test.rs` | 既有 doc 措辞随动：一处注释的「`relation::relation_detail`」→「`edge_facts`」；断言零改动 | 同批随动（AC-5 措辞） |
| `crates/core/archi/src/lib.i.rs` | **生成物**（本相位已由 `archi_contract(generate)` 重生）：删 `ArchiRelationDetail`、增 `ArchiModulePage` / `ArchiRollupGroup`、rollup 语义 doc 改口；MUST NOT 手改 | C6 |
| `crates/core/archi/src/dto_test.rs` | 既有断言随动：`ArchiRelationDetail` / `relation_detail` 相关断言删；`module_detail` 的 `dependsOn` / `dependedBy` / `topology.out/in` 断言按汇总组重录（`healthy_dir` 等语料）；`ArchiDependsOn` / `ArchiTopologyAsset` doc 断言（若有）同改 | 同批随动，不新增用例 |
| `crates/core/archi/src/resolve_test.rs` | 既有断言随动：`hub_dir` 邻域夹具按汇总组重写（20 组上限 / `truncated` / 组 `description` 拼接串）；`ResolveNeighbors键形与邻居序` 的「邻居序 / description」断言按新语义重录 | 同批随动 |
| `crates/core/archi/src/trace_test.rs` | `subtree` 断言随动（`counts` 与节点集口径不变）；`relation_detail` 的引用（import / 用例）删或改走 `edge_facts` | 同批随动 |
| `crates/core/archi/src/relation_test.rs` | 删 `relation_detail` 用例（`edge_facts` 用例保留） | 同批随动 |
| `crates/core/archi/src/lib_test.rs` | `lib出口面…` 断言改 `pub use relation::edge_facts;`（去 `relation_detail`）；`根出口面与删除名零命中` 补 `relation_detail` / `ArchiRelationDetail` 删除锚；`ArchiRelationDetail` 字段集回归用例删；`$defs` 项数断言 156 → 157（删 1 增 2；`properties` 45 不变）与断言文案同改 | 同批随动 |

### 模块 `Backend.Shell`

- **入口**：`packages/desktop/src-tauri/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/src/`（单条）
- **修改意图**：`修改行为`（`archi_module` 出参换 `ArchiModulePage`；`archi_relation` 命令退场）
- **接口面**：**接口定义缺失、无可用契约**（`api = declared` 但 `.schema.json` 不在盘——**缺失，不是留白**；`schemaMissing` 存量债，本相位不补写）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/src/commands/archi/mod.rs` | `archi_module` / `archi_module_inner` 返回类型改 `ArchiModulePage`（体内改调 `dto::module_page`）；删 `archi_relation` / `archi_relation_inner`；imports 换面（去 `ArchiModuleDetail` / `ArchiRelationDetail`，加 `ArchiModulePage`）；模块头 doc 八命令 → 七命令、删 `archi_relation` 段、「四条取数命令」清单随实重列 | C7（AC-3 / AC-5）；错误映射与 `check_root` 逐字不变 |
| `packages/desktop/src-tauri/src/commands/mod.rs` | `all_commands!` 清单删 `$crate::commands::archi::archi_relation,` 一行 | C7（AC-5）；其余命令逐字不动 |
| `packages/desktop/src-tauri/src/commands/archi/mod_test.rs` | 既有断言随动：`archi_module` 断言按 `ArchiModulePage` 重录；`archi_relation` / `archi_relation_inner` 用例删；命令名清单里的 `archi_relation` 删 | 同批随动 |
| `packages/desktop/src-tauri/src/bindings/mod_test.rs` | `COMMAND_NAMES` 删 `archi_relation`；`DTO_TYPES` 删 `ArchiRelationDetail`、按字典序插 `ArchiModulePage` / `ArchiRollupGroup`，`len` 断言 121 → 122；`ARCHI_DTO_TYPES: [&str; 26]` → `27` 且名单同改；wrappers 映射删 `("archi_relation", "archiRelation")`；`archi_relation` / `ArchiRelationDetail` 的产物断言段删 | C11（AC-6）；`ArchiModuleDetail` 十字段断言不动 |

### 模块 `Backend.Infra.AgentRuntime`

- **入口**：`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（模型声明；`resolvedEntry` 可用）
- **覆盖**：`./packages/desktop/src-tauri/crates/infra/agent/`（单条）
- **修改意图**：`修改行为`（`archi_resolve` 工具描述改 rollup 措辞；执行体零重算、出线形状不变）
- **接口面**：无出线 DTO 键变化（`AgentRuntime.schema.json` 零改动）；工具描述面随动

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs` | `archi_resolve_definition` 描述里的「一跳邻居」改「邻居汇总组（整棵子树口径）」；`ARCHI_RESOLVE_TOOL` 常量 doc 的「缺口 · 一跳」同改；`archi_detail_definition` 描述逐字不动；工具名与参数 schema 逐字不变 | C8（AC-7） |
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs` | 模块头 doc 第 4 行的「缺口 · 一跳」改汇总组语义；执行体零改动（`detail_payload` → `archi::dto::module_detail`、`resolve_payload` → `archi::resolve`、`trace_payload` → `archi::trace_*` 已走单点） | C8（措辞；零行为） |
| `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs` | 既有断言随动：`archi_detail指定元素返回邻接与声明位置` 的 `dependsOn[0].description` 断言按拼接串重录（`[<from> -> <to>]\n <desc>\n`） | 同批随动 |

### 模块 `Desktop.Views.Architecture`

- **入口**：未声明（`resolvedEntry.absence = undeclared`）
- **覆盖**：`./packages/desktop/src/views/architecture/`（单条）
- **修改意图**：`修改行为`（画布数据面换 `slice` / `rollup` / `children`；`archi_module` 新应答消费；`archi_relation` 消费面退场）
- **接口面**：**接口面留白 / 无可用契约**（`api = declared` 且 `Views/Architecture.schema.json` 留白，存量；本相位维持留白）
- **模块文档**：`models/Desktop/Views/Architecture.md` 随动（本相位已改，C13）——归属 `### 无归属`（`models/**` 元素归属 = `null`），不挂本分组；接口面仍留白（不写 `.schema.json`）

**新增文件**

<!-- 本模块零新增源文件（新纯函数落既有 `lib/marks.ts` / `lib/drift-marks.ts`）。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `src/views/architecture/hooks/use-archi-module.ts` | `ArchiModuleState` 扩为 `{ detail, slice, rollup, loading, error }`（`slice` / `rollup` 类型取 `ArchiModulePage['slice']` / `['rollup']`，三段同取自一次 `archiModule` 应答）；触发条件与组合键零改动 | C9（AC-4） |
| `src/views/architecture/hooks/use-archi-module.test.ts` | 既有断言随动：`archiModule` 夹具改 `ArchiModulePage` 形态；计数断言（恰两次）保留 | 同批随动 |
| `src/views/architecture/lib/drift-marks.ts` | `suppressed` 同 `(from, to)` 多条由覆盖写改 `\n` 拼接；新增组级聚合纯函数（贡献子边取最严重 mark；`reason` 按 `[<from> -> <to>]\n <reason>\n` 拼接、无 reason 子边不占行）；`driftMarks(report, graph)` 签名不变（喂切片构造的 `{ elements, relations, diagnostics: [] }`） | C9（AC-4） |
| `src/views/architecture/lib/drift-marks.test.ts` | 既有断言随动（`\n` 拼接、切片输入键）；组级聚合新用例归测试相位 | 同批随动 |
| `src/views/architecture/lib/marks.ts` | 增设严重度序单点（四值全定义：`unfulfilled > crossKind > exempt > none`，词表外同 `none`）；`edgeVisual` / `granularityDash` 逐字不变 | C9（AC-4）；`marks.test.ts` 实为零 diff——既有断言不涉及 `markSeverity`，不列本表（严重度序冻结断言归测试相位） |
| `src/views/architecture/lib/surface-usage.ts` | `surfaceUsage` 入参由 `(relations: ArchiRelation[], fqn: string)` 改 `(incoming: ArchiRollupGroup[]): SurfaceUsage`——入参即 `rollup.incoming`、不再收 `fqn`（旧 `to === fqn` 过滤随入参收窄去掉）；组 `target` 为声明者、组 `apis` / `types` 摊进两表；`callersOf` 不变；`SurfaceUsage` 接口不变 | C9（AC-4） |
| `src/views/architecture/lib/surface-usage.test.ts` | 既有断言随动（夹具由关系清单改汇总组清单） | 同批随动 |
| `src/views/architecture/lib/surface-items.test.ts` | 既有断言随动：`surfaceUsage` 夹具由 `ArchiRelation` 改 `ArchiRollupGroup` 汇总组（`surfaceGroups` 断言逐字不动） | 同批随动 |
| `src/views/architecture/components/graph/use-relation-graph.ts` | 删 `toNeighborhood` 与 `isChildFqn` 正则；`useRelationGraph(page, focus)` 吃 `slice` + `detail.children` + `rollup`：`inside` 成员 = `detail.children` 精确 FQN 集合、`outgoing` / `incoming` 成员 = 汇总组（每组一枚徽章）；组的 `apis` / `types` 并集进线形 / 权重 / hover；按 `(page 切片, focus)` 缓存 | C9（AC-4） |
| `src/views/architecture/components/graph/use-relation-graph.test.ts` | 既有断言随动（输入换 `ArchiModulePage` 形态；三分桶改由 `children` / `rollup` 派生） | 同批随动 |
| `src/views/architecture/components/graph/node-relation-graph.tsx` | 边数据换切片叶子边（`curve` / `insideDependency` 类型与几何不变）；徽章节点按汇总组出（同目标一条）；删 `onEdgeClick` / `selectedEdge` / `onSelectEdge` 接线；testid `archi-canvas-node` 不变 | C10（AC-4） |
| `src/views/architecture/components/architecture-panel.tsx` | 去掉 `marked = driftMarks(report, graph)` 计算，`graph` 原样 + `report` 透传给 `ArchitectureDashboard`；`exemptKinds` 构造保留（`report.suppressed` 成对条目按 `from->to` 聚合，零新 invoke）；`exemptKinds` 注释的「关系面板空态③ 呈现」改「元素信息面板 `ModelInfo` 的豁免段（`ExemptSection`）行文案呈现」（C14）；`loading` / `error` / 空模型 / 结构错分支逐字不变 | C10（AC-4）+ C14（回溯修补 · 第二轮） |
| `src/views/architecture/components/dashboard/architecture-dashboard.tsx` | 删 `RelationSelection` / `relationOf` / `selectionOf` / `selectedEdge` / `useArchiRelation` / `useEffect(root 清选中)`；入参加 `report: ArchiDriftReport | null`；`exemptKinds` 进 `inspector`；`ArchitectureNode` 入参去 `selectedEdge` / `onSelectEdge`、加 `report` | C10（AC-4 / AC-5） |
| `src/views/architecture/components/dashboard/architecture-node.tsx` | `InspectorInputs` 去 `selection` / `onRetry`、加 `exemptKinds`；`CardHeader` 恒 `ModelInfo`（两态塌缩）；右栏视图持 `useArchiModule` 的 `ArchiModulePage` 载荷，`slice` 构造 `driftMarks` 图入参得 `markedSlice`，供 `ModelInfo`（`relations = markedSlice.relations`）与 `NodeRelationGraph`（slice / rollup / children / markedSlice） | C10（AC-4 / AC-5） |
| `src/views/architecture/components/dashboard/api-panel.tsx` | `ApiPanelProps.relations` 换 `incoming: ArchiRollupGroup[]`；`usage = useMemo(() => surfaceUsage(incoming), [incoming])`；其余四态 / 抽屉 / 分组 / 排序逐字不变 | C10（AC-4） |
| `src/views/architecture/components/dashboard/api-panel.test.tsx` | 既有断言随动（入参换汇总组清单） | 同批随动 |
| `src/views/architecture/components/model-info.tsx` | `ElementDrawerProps` 加 `exemptKinds: string[] | null`；`ExemptSection` 行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`——查不到 kinds 时省去括号（`{from} → {to}：已豁免：{reason}`）；概览 / 契约段 / 入口文档段逐字不变 | C10（AC-4） |
| `src/views/architecture/components/model-info.test.tsx` | 既有断言随动：`<ModelInfo …>` 字面量到处补 `exemptKinds` prop；豁免行断言按新文案改口（kinds 缺省省括号） | 同批随动 |
| `src/views/architecture/components/architecture-panel.test.tsx` | 既有断言随动：`archi_module` 夹具改 `ArchiModulePage`；`archi_relation` / `archi-relation-info` 断言段删；源码自证锚（`relation-info` / `use-archi-relation` / `isChildFqn` / `toNeighborhood` 零命中）与豁免行新文案断言随动（kinds 缺省省括号） | 同批随动 |
| `src/views/architecture/architecture-view.test.tsx` | 既有断言随动：`moduleDetailOf` 夹具改 `ArchiModulePage` 形态 | 同批随动 |

**删除文件**

| 路径 | 说明 |
|---|---|
| `src/views/architecture/components/dashboard/relation-info.tsx` | 整件删除（`archi_relation` 消费面退场，AC-5）；`RelationInfo` 组件不再有生产者 |
| `src/views/architecture/components/dashboard/relation-info.test.tsx` | 随整件删除 |
| `src/views/architecture/components/dashboard/use-archi-relation.ts` | 整件删除（`archi_relation` 取数 hook 退场，AC-5） |
| `src/views/architecture/components/dashboard/use-archi-relation.test.ts` | 随整件删除 |

### 模块 `Desktop.GeneratedBindings`

- **入口**：`none`（模型声明 `entry = "none"`，生成面即本模块的产出）
- **覆盖**：`./packages/desktop/src/types/generated/`（单条）
- **修改意图**：`修改行为`（出线 DTO 成员换面：删 `ArchiRelationDetail`、增 `ArchiModulePage` / `ArchiRollupGroup`；`archiModule` 包装返回 `ArchiModulePage`；`archiRelation` 包装退场）
- **接口面**：`api = none`——显式无接口面（不写 schema；非留白非缺失）

**新增文件**

<!-- 零新增：三份既有产物，只重生成前两份。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/types/generated/bindings.ts` | **生成物**（`pnpm run bindings:export`）：含 `export type ArchiModulePage = { detail: ArchiModuleDetail; slice: { elements: ArchiElement[]; relations: ArchiRelation[] }; rollup: { outgoing: ArchiRollupGroup[]; incoming: ArchiRollupGroup[] } }` 与 `export type ArchiRollupGroup = { target: string; description: string; apis: string[]; types: string[]; edges: { from: string; to: string }[] }`；`archiModule` 包装返回 `Promise<ArchiModulePage>`；`archiRelation` 包装与 `ArchiRelationDetail` 类型零命中 | C11（AC-6）；MUST NOT 手改 |
| `packages/desktop/src/types/generated/bindings.zod.ts` | **生成物**：`ArchiModulePageSchema` / `ArchiRollupGroupSchema` 出现，`ArchiRelationDetailSchema` 与 `archiRelation` 包装消失 | C11（AC-6）；MUST NOT 手改 |

（`bindings.zod.check.ts` 为自检桩，期望零 diff——不列修改。）

### 模块 `Desktop`

- **入口**：未声明（`resolvedEntry.absence = undeclared`）
- **覆盖**：`./packages/desktop/src/`（单条，与各 `Desktop.Views.*` 覆盖重叠）
- **修改意图**：`内部实现`（只动载荷语料守卫，公开面不变）
- **接口面**：**接口定义缺失、无可用契约**（`api = declared` 但 `Desktop.schema.json` 不在盘——**缺失，不是留白**：留白指空 schema 在盘；`schemaMissing` 存量债，本相位不补写）

**新增文件**

<!-- 本模块零新增源文件。 -->

**修改文件**

| 路径 | 具体修改 | 说明 |
|---|---|---|
| `packages/desktop/src/lib/ipc-contract.test.ts` | 载荷语料随动：删 `ArchiModuleDetailSchema` 在 `archiModule` 结果面顶层的直读（改经 `ArchiModulePage` 的 `detail` 段）、删 `ArchiRelationDetail` 语料、补 `ArchiModulePage` / `ArchiRollupGroup` 语料（`resultSchemas.archiModule` 解包后的 `shape` 顶键为 `detail` / `slice` / `rollup`）；零新增判据语言 | C11（AC-6，`desktop-ipc-type-bindings` 点名） |

> `packages/desktop/src/app.test.tsx` 的 `moduleDetailOf` 夹具沿用 `ArchiModuleDetail` 类型仍可编译、既有断言只查 `archi-canvas` 在场（可选链不炸）——**不列入本清单**；若实现相位实测失败，按 **Q2** 处置（该文件属 `Desktop`，可改）。

### 无归属

不属于任何模块分组的文件（覆盖读数 `element = null`）：

| 路径 | 原因 | 本批动作 |
|---|---|---|
| `.dev-team/architecture/models/Backend/Core/Archi.schema.json` | 契约资产落点 `.dev-team/architecture/models/**` 不在任何元素的 `path` 覆盖内（全模型无元素覆盖） | **本相位已改**（C6）：契约先行（删 `ArchiRelationDetail`、增 `ArchiModulePage` / `ArchiRollupGroup`、rollup 措辞） |
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 同上 | **本相位已改**（C6）：面地图三行；第二轮（C14，回溯缺陷修补）：不变量「名字级两桶」删两桶 / 共用 `declared_names` 表述并按严格种类对账现状改口 |
| `.dev-team/architecture/models/Desktop/Views/Architecture.md` | 同上（`models/**` 元素归属 = `null`，不在任何元素的 `path` 覆盖内） | **本相位已改**（C13，回溯缺陷修补）：随动口径——两态面板塌缩为恒 `ModelInfo`、关系态面板 / `use-archi-relation` / `onEdgeClick` 退场、`surfaceUsage` 改收 `ArchiRollupGroup` 汇总组、`driftMarks` 喂切片与组级聚合、取数面五 hook；接口面仍留白，**不写 `Views/Architecture.schema.json`** |
| `.dev-team/architecture/config.json` | 架构模型配置（与契约资产同落 `.dev-team/architecture/`），不在任何元素的 `path` 覆盖内 | **实现相位已改**（Q1 裁决 B）：增一条 `ignore`（`from = "Backend.Shell"` / `to = "Backend.Core.Archi"` / `checks = ["apiRelationMismatch", "undeclaredApi", "unusedDeclaration"]` / `reason` 记债并写明回收口径）；`suppressed` +3 为预期增量 |
| `packages/desktop/package.json` | 仓库根 `package.json` 之上，模型无元素覆盖（`Desktop` 只覆盖 `src/`） | 实现相位改 `version` patch +1（C12） |
| `openspec/changes/archi-detail-vs-relation-graph-data/**` | change 自己的文稿，默认 `exclude: openspec/**` | 只读 / 本设计产物（`design.md` / `tasks.md`） |

### 禁止修改文件

proposal `### 禁止修改模块` 经 `archi_detail` / `archi_resolve` 覆盖范围翻译（**全部零改动**；确需改动走 Q2 裁决）：

| 模块（proposal） | 覆盖范围（模型） | 文件 |
|---|---|---|
| `Backend.Infra.ArchiRuntime` | `./packages/desktop/src-tauri/crates/infra/archi/` | 该目录下全部 10 个文件（`api_artifacts*.rs` / `lib.rs` / `lib_test.rs` / `report*.rs` / `runner*.rs`） |
| `Backend.Core.Foundation` | `./packages/desktop/src-tauri/crates/core/foundation/` | 该目录下全部 13 个文件 |
| `Desktop.Views.Changes` | `./packages/desktop/src/views/changes/` | 该目录下全部 68 个文件（含 `flow/` 子树）——Q2 涉及 `change-detail-view.test.tsx` |
| `Desktop.Views.Changes.Flow` | `./packages/desktop/src/views/changes/flow/` | 该目录下全部 30 个文件——Q2 涉及 `run-control-panel.test.tsx` 的注释 |

### 公共函数 / API

> `Backend.Core.Archi` 的行与接口定义（`Archi.schema.json`）一一对应；其余模块无可用契约（`Desktop.Views.Architecture` 留白；`Backend.Shell` / `Desktop` 缺失；`Desktop.GeneratedBindings` `api = none`，见对齐说明），契约处置记 `不适用（无可用契约）`。私有函数与 `pub(crate)` 内部接线面不列（见各组件「要点」）。

| 标识符 | 所在文件 | 新增 / 修改 | 签名 | 说明 | 契约处置 |
|---|---|---|---|---|---|
| `archi::graph::subtree_slice` | `crates/core/archi/src/graph.rs` | 新增（`pub(crate)`） | `fn subtree_slice<'a>(model: &'a Model, fqn: &str) -> SubtreeSlice<'a>` | 子树 T / 成员 / 三桶叶子边（`(from, to)` 字典序） | 不适用（crate 内面；契约表达不了 `&Model` 入参与借用返回） |
| `archi::graph::subtree_rollup` | `crates/core/archi/src/graph.rs` | 新增（`pub(crate)`） | `fn subtree_rollup(model: &Model, fqn: &str) -> SubtreeRollup` | 出 / 入向汇总组（组序按 `target`；组内并集去重字典序 + 拼接说明） | 同上 |
| `archi::dto::module_detail` | `crates/core/archi/src/dto.rs` | 修改（签名不变） | `pub fn module_detail(root: &Path, fqn: &str) -> Result<ArchiModuleDetail, String>` | 变薄包装（委托 `module_detail_from`）；`dependsOn` / `dependedBy` / `topology.out/in` 换汇总组语义 | `archi_detail` 工具响应（`Backend.Core.Archi` 契约类型 `ArchiModuleDetail` 已在 `$defs`） |
| `archi::dto::module_detail_from` | `crates/core/archi/src/dto.rs` | 新增（`pub(crate)`） | `pub(crate) fn module_detail_from(root: &Path, loaded: &Loaded, fqn: &str) -> Result<ArchiModuleDetail, String>` | 两入口共用同一 `load` 的单点投影 | 不适用（crate 内面） |
| `archi::dto::module_page` | `crates/core/archi/src/dto.rs` | 新增 | `pub fn module_page(root: &Path, fqn: &str) -> Result<ArchiModulePage, String>` | `archi_module` 的返回页（`detail` / `slice` / `rollup`，同一次 load） | 不进 `properties` op（与 `module_detail` 同形：`dto` 模块面、非 crate 根导出）；类型面见类型定义表（Q4） |
| `archi::relation::relation_detail` | `crates/core/archi/src/relation.rs` | 删除 | — | 随 `archi_relation` 退役 | 零命中（AC-5） |
| `archi::relation::edge_facts` | `crates/core/archi/src/relation.rs` | 不变 | `pub fn edge_facts(root: &str, from: &str, to: &str) -> Result<PairFacts, String>` | 漂移对账与 `archi_trace(edge)` 共用 | 契约 op `edge_facts` 不变 |
| `archi::resolve::resolve` | `crates/core/archi/src/resolve.rs` | 修改（签名不变） | `pub fn resolve(root: &str, input: ResolveInput) -> Result<ResolveReport, String>` | `neighbors` 换汇总组语义 / 组数上限 | 契约 op `resolve`（description 已改口） |
| `archi::trace::trace_subtree` | `crates/core/archi/src/trace.rs` | 修改（签名不变） | `pub fn trace_subtree(root: &str, request: SubtreeRequest) -> Result<SubtreeReport, String>` | 内部走 `subtree_slice`；上限 / `counts` 口径不变 | 契约 op `trace_subtree` 不变 |
| `archi::dto::topology_asset` | `crates/core/archi/src/dto.rs` | 修改（私有） | `fn topology_asset(element: &Element, rollup: &SubtreeRollup) -> ArchiTopologyAsset` | `out` / `in` 改读汇总组数 | 不适用（私有） |
| `commands::archi::archi_module` | `packages/desktop/src-tauri/src/commands/archi/mod.rs` | 修改 | `pub fn archi_module(root: String, element: String) -> Result<ArchiModulePage, String>` | IPC `archi_module` 出参换页 | 不适用（无可用契约） |
| `commands::archi::archi_module_inner` | 同上 | 修改 | `pub fn archi_module_inner(root: &Path, element: &str) -> Result<ArchiModulePage, String>` | `check_root` → `dto::module_page` | 不适用（无可用契约） |
| `commands::archi::archi_relation` | 同上 | 删除 | — | IPC 命令退场（AC-5） | 零命中 |
| `commands::archi::archi_relation_inner` | 同上 | 删除 | — | 同上 | 零命中 |
| `useArchiModule` | `src/views/architecture/hooks/use-archi-module.ts` | 修改 | `export function useArchiModule(root: string \| null, fqn: string \| null): ArchiModuleState` | 返回 `{ detail, slice, rollup, loading, error }`（同一次 `archiModule` 应答） | 不适用（无可用契约） |
| `driftMarks` | `src/views/architecture/lib/drift-marks.ts` | 修改（行为） | `export function driftMarks(report: ArchiDriftReport \| null, graph: ArchiGraph): ArchiGraph` | `suppressed` 同键多条 `\n` 拼接；喂切片构造的 `{ elements, relations, diagnostics: [] }` | 不适用（无可用契约） |
| `rollupGroupMark` | `src/views/architecture/lib/drift-marks.ts` | 新增 | `export function rollupGroupMark(group: ArchiRollupGroup, relations: ArchiRelation[]): { mark: EdgeMark; reason: string \| null }` | 组级聚合纯函数：取贡献子边最严重 mark；`reason` = 有 reason 子边 `[<from> -> <to>]\n <reason>\n` 拼接（无 reason 不占行） | 不适用（无可用契约） |
| `markSeverity` | `src/views/architecture/lib/marks.ts` | 新增 | `export function markSeverity(mark: string): number` | 严重度序单点（`unfulfilled 3 > crossKind 2 > exempt 1 > none 0`，词表外同 `none`；四值全定义） | 不适用（无可用契约） |
| `surfaceUsage` | `src/views/architecture/lib/surface-usage.ts` | 修改 | `export function surfaceUsage(incoming: ArchiRollupGroup[]): SurfaceUsage` | 入参即 `rollup.incoming` 汇总组（已按焦点切好、不再收 `fqn`；`target` 为声明者；组 `apis` / `types` 摊进两表） | 不适用（无可用契约） |
| `callersOf` | `src/views/architecture/lib/surface-usage.ts` | 不变 | `export function callersOf(usage: SurfaceUsage, name: string): string[]` | 两张清单并集 | 不适用（无可用契约） |
| `useRelationGraph` | `src/views/architecture/components/graph/use-relation-graph.ts` | 修改 | `export function useRelationGraph(page: RelationGraphPage \| null, focus: string): RelationGraphContext`（`RelationGraphPage = Pick<ArchiModulePage, 'slice' \| 'rollup'> & { detail: { children: string[] } }`） | 吃切片 + `detail.children` + 汇总组；删 `toNeighborhood` / `isChildFqn` | 不适用（无可用契约） |

### 类型定义

> `Backend.Core.Archi` 的行与 `Archi.schema.json` 的 `$defs` / `properties` 同名同形；其余模块无契约（留白 / 缺失 / `api = none` 见对齐说明）。

| 类型名 | 所在文件 | 新增 / 修改 | 说明 | 契约处置 |
|---|---|---|---|---|
| `ArchiModulePage` | `crates/core/archi/src/dto.rs`（真身）+ `Archi.schema.json` `$defs.ArchiModulePage` / `properties.ArchiModulePage` | 新增 | `{ detail: ArchiModuleDetail, slice: { elements: ArchiElement[], relations: ArchiRelation[] }, rollup: { outgoing: ArchiRollupGroup[], incoming: ArchiRollupGroup[] } }`；`slice` / `rollup` 为值位内联 object；`specta::Type` 出线；`lib.rs` 根导出 | 接口定义 `$defs + properties`（本相位已落盘；`lib.i.rs` 声明副本里 `slice` / `rollup` 为 `serde_json::Value`，见 Q3） |
| `ArchiRollupGroup` | `crates/core/archi/src/dto.rs`（真身）+ `Archi.schema.json` `$defs.ArchiRollupGroup` | 新增 | `{ target: String, description: String, apis: Vec<String>, types: Vec<String>, edges: { from: String, to: String }[] }`；`edges` 项为值位内联 object；不进根导出、不进 `properties` | 接口定义 `$defs`（本相位已落盘） |
| `ArchiModuleSlice` / `ArchiModuleRollup` / `ArchiRollupEdge` | `crates/core/archi/src/dto.rs` | 新增（**非具名 DTO**） | `ArchiModulePage` 的内联容器结构（`#[specta(inline)]` 字段），不进 `DTO_TYPES`、不进 `$defs` | 不适用（内联容器，不出线名） |
| `SubtreeSlice<'a>` | `crates/core/archi/src/graph.rs` | 新增 | `{ tree: Vec<&'a str>, members: Vec<&'a str>, internal: Vec<&'a Relation>, incoming: Vec<&'a Relation>, outgoing: Vec<&'a Relation> }` | 不适用（crate 内面，零 serde） |
| `SubtreeRollup` | `crates/core/archi/src/graph.rs` | 新增 | `{ outgoing: Vec<RollupGroup>, incoming: Vec<RollupGroup> }` | 不适用（crate 内面，零 serde） |
| `RollupGroup` | `crates/core/archi/src/graph.rs` | 新增 | `{ target: String, description: String, apis: Vec<String>, types: Vec<String>, edges: Vec<RollupEdge> }` | 不适用（crate 内面，零 serde） |
| `RollupEdge` | `crates/core/archi/src/graph.rs` | 新增 | `{ from: String, to: String }` | 不适用（crate 内面，零 serde） |
| `ArchiRelationDetail` | `crates/core/archi/src/dto.rs` + `Archi.schema.json` | 删除 | 随 `archi_relation` / `relation_detail` 退场 | 已从 `$defs` / `properties` 删除（本相位） |
| `ArchiModuleDetail` | `crates/core/archi/src/dto.rs` + `$defs.ArchiModuleDetail` | 修改（语义） | 字段面零变化；`dependsOn` / `dependedBy` 换汇总组语义、`assets.topology.out/in` 换组数、`description` 改拼接串 | 契约 `$defs` description 已改口（本相位） |
| `ResolveNeighbors` / `ResolveNeighbor` / `ResolveElement.neighbors` | `Archi.schema.json` `$defs`（生成类型） | 修改（语义） | 形状不动（`dependsOn` / `dependedBy` / `truncated` 与 `target` / `description`），只 description 改 rollup 语义；`description` 仍可空（本期恒非空串） | 契约 `$defs` description 已改口（本相位） |
| `ArchiTopologyAsset` | `crates/core/archi/src/dto.rs` + `$defs.ArchiTopologyAsset` | 修改（语义） | 形状不动；`out` / `in` 从「边数」改「整棵子树口径的汇总组数」 | 契约 `$defs` description 已改口（本相位） |
| `ArchiDependsOn` / `ArchiDependedBy` | `crates/core/archi/src/dto.rs` + `$defs` | 修改（语义） | 形状不动（`{ target, description }` / `{ source, description }`）；`description` 为拼接串 | 契约 `$defs` description 已改口（本相位） |
| `ArchiModuleState` | `src/views/architecture/hooks/use-archi-module.ts` | 修改 | `{ detail: ArchiModuleDetail \| null, slice: ArchiModulePage['slice'] \| null, rollup: ArchiModulePage['rollup'] \| null, loading: boolean, error: string \| null }` | 不适用（无可用契约） |
| `ElementDrawerProps`（`model-info.tsx`） | `src/views/architecture/components/model-info.tsx` | 修改 | 加 `exemptKinds: string[] \| null` | 不适用（无可用契约） |
| `InspectorInputs` | `src/views/architecture/components/dashboard/architecture-node.tsx` | 修改 | 去 `selection` / `onRetry`，加 `exemptKinds` | 不适用（无可用契约） |
| `RelationGraphContext` | `src/views/architecture/components/graph/use-relation-graph.ts` | 修改 | `zones` 三分区不变；`relations` 的 `inside` / `outgoing` / `incoming` 改由切片 + `children` + `rollup` 派生 | 不适用（无可用契约） |

<!-- 配置：本变更不涉及配置键——`src-tauri/crates/core/config/config.schema.json`（`KNOWN_KEYS` / `TestFramework`）与工作区配置零改动，`crates/infra/agent/src/archi-knowledge.md`（体量锚锁死，8 B / 19 B 余量）也零改动；Q1 定为相位内 B 后 `.dev-team/architecture/config.json` 的 `ignore` 条目已落盘（架构模型配置，属模型登记面，见 `### 无归属` 表与 Q1），不入本表。 -->

## 数据模型 (Data Model)

**零持久化改动**（无库表 / 无文件格式变化；`ArchiModulePage` 只走 IPC 线面）。

### 领域层（进程内，零 serde）

| 类型 | 字段 | 语义 |
|---|---|---|
| `SubtreeSlice<'a>` | `tree: Vec<&'a str>` / `members: Vec<&'a str>` / `internal: Vec<&'a Relation>` / `incoming: Vec<&'a Relation>` / `outgoing: Vec<&'a Relation>` | `tree` = T（FQN 字典序）；`members` = T ∪ 跨界端点（字典序）；三桶 = 触及 T 的叶子边（`(from, to)` 字典序） |
| `SubtreeRollup` | `outgoing: Vec<RollupGroup>` / `incoming: Vec<RollupGroup>` | 组序按 `target` 字典序 |
| `RollupGroup` | `target: String` / `description: String` / `apis: Vec<String>` / `types: Vec<String>` / `edges: Vec<RollupEdge>` | `apis` / `types` = 组内并集去重字典序；`edges` = `(from, to)` 唯一、`(from, to)` 序；`description` = 贡献子边 `[<实际from> -> <实际to>]\n <desc>\n` 拼接（`desc` 为 `None` 时头行仍在） |
| `RollupEdge` | `from: String` / `to: String` | 贡献叶子边 |

### 线面（IPC / agent 工具）

| 类型 | 字段（wire） | 语义 |
|---|---|---|
| `ArchiModulePage` | `detail: ArchiModuleDetail` / `slice: { elements, relations }` / `rollup: { outgoing: ArchiRollupGroup[], incoming: ArchiRollupGroup[] }` | `archi_module` 返回；无 `counts` / 无 `truncated`（IPC 不截断） |
| `ArchiRollupGroup` | `target: String` / `description: String` / `apis: String[]` / `types: String[]` / `edges: { from, to }[]` | 与域 `RollupGroup` 同形 |
| `ArchiModuleDetail`（既有） | 字段面零变化 | `dependsOn` / `dependedBy` 改汇总组语义；`assets.topology.out/in` 改组数 |
| `ResolveNeighbors` / `ResolveNeighbor`（既有） | 形状零变化 | `dependsOn` / `dependedBy` 改汇总组（每侧至多 20 组）；`truncated` 按组数 |
| `ArchiRelation`（既有，不变） | `archi_graph.relations[]` 与切片 `slice.relations` 同形 | 逐字不变（切片复用同一投影） |

**确定性**：所有分组容器按 FQN / `(from, to)` 字典序或 `BTreeMap` 产出——同输入逐字节相同；零跨调用缓存。

## 路由 / API 设计 (Route / API Design)

IPC 命令面（`Backend.Shell`，Tauri `invoke`，无 HTTP / auth）：

| 命令 | 输入 | 输出 | 变更 |
|---|---|---|---|
| `archi_module` | `{ root: string, element: string }` | `ArchiModulePage` | **改**：返回体从 `ArchiModuleDetail` 换三段嵌套页（`detail` / `slice` / `rollup`） |
| `archi_relation` | `{ root: string, from: string, to: string }` | `ArchiRelationDetail` | **删**：命令、包装与类型零命中（AC-5） |
| 其余六条（`archi_graph` / `archi_change_summary` / `archi_drift` / `archi_file_tree` / `archi_api_check` / `archi_api_generate`） | 不变 | 不变 | 零改动（Q1 裁决 B 后 `archi_check` 的 `apiErrors` 为空——该关系对的三项登记差异由 `config.json` `ignore` 压制进 `suppressed`） |

Agent 工具面（**不变**：八名与参数 schema 逐字不动）：

| 工具 | 响应 | 变更 |
|---|---|---|
| `archi_detail` | `ArchiModuleDetail` | 字段面零变化；`dependsOn` / `dependedBy` 换汇总组语义（`description` 拼接串），描述文本不动 |
| `archi_resolve` | `ResolveReport` | `elements[].neighbors` 换汇总组语义；工具描述改口（`mount.rs`，C8） |
| `archi_trace` | `*Report` | `subtree` 走 `subtree_slice`（`counts` / 节点口径不变） |
| `archi_relation`（写工具） | 写模型关系 | 零改动（与已删的 IPC 同名命令不是同一个工具） |

## 依赖 (Dependencies)

### 运行时依赖

- 无新增（`core/archi` 只用 `std` + 既有 `petgraph` / `serde` / `specta`；前端只用既有 React / xyflow / `@/components/ui`）。
- 既有依赖的用途：`serde` + `specta`（DTO 出线）、`BTreeMap` / `BTreeSet`（确定性分组）、xyflow（关系图）。

### 构建 / 测试依赖

- `pnpm run bindings:export`（= `cargo run -p export-bindings` + `pnpm run bindings:zod-check`）：重生 `bindings.ts` / `bindings.zod.ts` 并自检（C11）。
- `archi_contract(action = "generate")`：重生 `crates/core/archi/src/lib.i.rs`（本相位已跑，实现相位若再改 schema 须重跑）。
- 无新增第三方依赖。

## 待决问题 (Open Questions)

- **Q1（已裁决 · 相位内 B）· Shell → Archi 的 `types` 登记清单 vs AC-9「模型声明文件逐字不动」**：`commands/archi/mod.rs` 的 import 换面后（去 `ArchiModuleDetail` / `ArchiRelationDetail`、加 `ArchiModulePage`），`04-backend-shell.toml` 的 Shell → Archi `types` 名单与代码事实产生三项差异：① `unusedDeclaration`（`ArchiModuleDetail` / `ArchiRelationDetail`，Shell 有代码 ⇒ **errors**）；② `undeclaredApi`（`ArchiModulePage`，warn）；③ `apiRelationMismatch`（`ArchiRelationDetail` 已不在 `properties`，本相位实测已在案）。**裁决（相位内 B，与 AC-9 一致）**：模型声明文件逐字不动（零新元素 / 零新边 / 零 `kind` 改动，`.dev-team/architecture/graph/model/*.toml` 零 diff）；实现相位在 `.dev-team/architecture/config.json` 增一条 `ignore`（`from = "Backend.Shell"` / `to = "Backend.Core.Archi"` / `checks = ["apiRelationMismatch", "undeclaredApi", "unusedDeclaration"]` / `reason` 记债并写明回收时该翻成的 `types` 名单），三项判据全部进 `suppressed[]`——实测 `errors` / `apiErrors` / `structuralErrors` 空、`suppressed` 31 → 34（+3 为预期增量）、`artifacts` 三列全空。
  **后续债务（不在本 change 实现批执行）**：待模型声明文件解锁后按 A 翻面一次——`archi_relation(upsert, from = "Backend.Shell", to = "Backend.Core.Archi", types = ["ArchiApiCheck", "ArchiApiWriteOutcome", "ArchiChangeSummary", "ArchiDriftReport", "ArchiFileTree", "ArchiGraph", "ArchiModulePage", "CheckInput"])`（只换 `types` 名单，不改边、不改 `desc`、不增删边），同时回收上述 `ignore` 条目并复读 `archi_check` 归零（`suppressed` 回落 31）。回收条件已原样写进 `reason`。
- **Q2（裁决级）· 禁改模块里的两处 `archi_module` 夹具**：`Desktop.Views.Changes` 的 `change-detail-view.test.tsx`（`moduleDetailOf` 返回 `ArchiModuleDetail`）与 `Desktop.Views.Changes.Flow` 的 `run-control-panel.test.tsx`（注释提及 `archi_module`）落在禁改模块。分析：既有断言只查 `archi-canvas` 在场与 `archi_graph` 调用、默认页签不挂关系图、可选链不炸 ⇒ **预计零改动可过**；若实现相位实测失败（类型或断言），需要用户裁决这条最小例外（一行夹具），MUST NOT 自行纳入变更清单。同类的 `packages/desktop/src/app.test.tsx` 属 `Desktop`（可改），实测失败再动。
- **Q3（口径）· `$defs.ArchiModulePage` / `ArchiRollupGroup` 的内联 object**：`slice` / `rollup` / `edges[].{from,to}` 用「值位内联 object」表达（协议内合法、L1 已知静默），故 `lib.i.rs` 的**声明副本**这几处是 `serde_json::Value`（真身在 `dto.rs` 手写结构、crate 根显式 `pub use` 遮住）。若要求契约侧也精确到字段，需另加三个具名 `$defs`（与 `desktop-ipc-type-bindings`「只新增两个具名 DTO 类型」冲突）——本设计按内联（与 TS 生成物形态同构）。
- **Q4（口径）· `dto::module_page` 的可见性**：定为 `pub fn`（`dto` 模块面，不入 crate 根再导出、不入 `properties` op——与 `module_detail` 同形），Shell 经 `archi::dto::module_page` 调用。若要求它进契约 `properties` 公共导出面，需在 `Archi.schema.json` 增一行 `x-function` op（并牵动 `apiRelationMismatch`）——本设计不做，留待确认。
- **Q5（实现风险）· `#[specta(inline)]` 在 `Vec<…>` 字段上的生成形态**：spec 期望 `edges: { from: string; to: string }[]` 与 `slice: { elements: …; relations: … }` 内联；若 specta 2.0.0-rc.26 对 `Vec<InlineStruct>` 仍产出具名引用（与 AC-6 的 TS 文本不符），实现须以 spec 文本为准调整（等价形态：把 `edges` 项 / `slice` 容器改成内联结构或换内联写法），**不改 spec**。
- **Q6（读数须知的存量）**：`Backend.Core.Archi` 的 `apiUndeclared`（`DiagnosticKind / Report` 1 条）与既有 30 / 24 / 22 / 28 条存量与 31 条 suppressed 逐字保留，不顺手补；`apiEntryMissing` 中 `Desktop` / `Desktop.Views.Changes` / `Desktop.Views.Changes.Flow` 未声明 `entry` 的存量债同样不动。
