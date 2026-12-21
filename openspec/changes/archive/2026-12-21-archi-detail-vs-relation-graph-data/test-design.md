# 测试设计: archi-detail-vs-relation-graph-data

> **输入**: `proposal.md`（AC-1–AC-9 + `### 涉及模块` 5 组 + `### 禁止修改模块` 4 组 + 风险 / 遗留）、`design.md`（C1–C14、模块分组 6 组 + `### 无归属` + `### 禁止修改文件` + 「公共函数 / API」与「类型定义」两表 + Q1–Q6；C13 = 回溯缺陷修补：`models/Desktop/Views/Architecture.md` 模块文档随动；C14 = 回溯缺陷修补 · 第二轮：登记类 doc / 注释随动——`.dev-team/architecture/models/Backend/Core/Archi.md` 的「名字级两桶」不变量改口 + `drift/mod.rs` 的 `declared_names` doc 与 `architecture-panel.tsx` 的 `exemptKinds` 注释口径，零行为改动）、六份 delta spec（`desktop-archi-model` / `desktop-archi-agent` / `desktop-archi-canvas` / `desktop-archi-drift` / `desktop-archi-contract-panel` / `desktop-ipc-type-bindings`，各含 `#### Scenario:` 与 `## Module Contract`）、`tasks.md`（阶段 0–12，含交接测试面清单、模块文档随动（阶段 11）与登记类 doc / 注释随动（阶段 12））。
> **范围**: 只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写覆盖率归因。
> **性质**: 邻域原语单点化（`subtree_slice` / `subtree_rollup`）+ 两消费面同源（agent `archi_detail` 裁切 / IPC `archi_module` 全量页）+ 口径对齐（`topology.out/in` 与 `resolve.neighbors` 改组数）+ 前端展示面换面 + `archi_relation` IPC 命令 / `relation_detail` / `ArchiRelationDetail` 退役 + 绑定再生。判据语义零改动、拓扑零改动、零新命令。
> **测试框架与测区（实测）**:
> - 后端 Rust workspace（`crates/core/archi` / `crates/infra/agent` / `src-tauri/src`）：crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块尾部 `#[cfg(test)] mod <名>_test;` 挂载（`crates/core/archi/src/lib.rs` 挂 `graph_test` / `dto_test` / `resolve_test` / `trace_test` / `relation_test` / `lib_test` 等；`crates/infra/agent/src/sdk/mod.rs` 挂 `archi_tool_test` / `mount_test`；`src/lib.rs` 挂 `lib_test.rs`，`bindings/mod.rs` 挂 `bindings/mod_test.rs`，`commands/archi/mod.rs` 挂 `commands/archi/mod_test.rs`）。断言一律 `assert!` / `assert_eq!` 带中文失败消息；中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；`crates/core/archi` 无 `tempfile` dev-dep，用 `std::env::temp_dir()` 自建 RAII `TempDir`（`TempDir::new(tag)` / `write(relative, content)` 形态），`crates/infra/agent` 用 `tempfile::TempDir`；源码自证用 `include_str!`（先剔 `//` / `///` / `//!` 起首行再计数）；`crates/core/archi/tests/{vocabulary_test, golden_test}.rs` 为集成面。测试文件扩展名 `.rs`。
> - 前端 `packages/desktop/src`：`vite-plus/test`（`vp test`）——`describe` / `it` / `it.each` / `expect` / `vi` 自 `vite-plus/test` 导入，`@testing-library/react` + jsdom；测试文件与源同目录、后缀 `*.test.ts` / `*.test.tsx`（`describe` / `it` 中文标题）。Tauri IPC（`@tauri-apps/api/core` 的 `invoke`）是**进程边界**替身：`vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }))` + `vi.hoisted`，按命令名分发；组件查询只用 `data-testid` / `data-*`；`lib/ipc-contract.test.ts` 以 `readFileSync` + 生成物 zod schema 断言形状与键序；`architecture-panel.test.tsx` 另有 xyflow / 分栏度量环境垫片（非业务 mock）。测试文件扩展名 `.ts` / `.tsx`。
> **契约资产核对（`design.md` 变更清单，模块模式）**:
> - `Backend.Core.Archi`：接口定义 `.dev-team/architecture/models/Backend/Core/Archi.schema.json` **在盘且可解析**（189 677 B）：**9 个 op**（`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`）+ **157 个 `$defs` 具名类型**（无纯 `$ref` 别名）：本批新增 `$defs.ArchiModulePage` / `$defs.ArchiRollupGroup`、`properties.ArchiModulePage` 导出；删除 `$defs.ArchiRelationDetail` 与 `properties.ArchiRelationDetail`；`properties` 45 键 = 9 op + 36 类型导出 `$ref`（不变）；`ResolveNeighbors` / `ResolveNeighbor` / `ResolveElement.neighbors` / `resolve` op / `ArchiTopologyAsset` / `ArchiDependsOn` / `ArchiDependedBy` / `ArchiModuleDetail` / `ArchiModulePage` / `ArchiRollupGroup` 的 description 已改 rollup 语义；`ArchiRollupGroup` 只在 `$defs`、不进 `properties`（与 design 类型表一致）；`slice` / `rollup` / `edges` 项按值位内联 object 表达。模块文档 `Archi.md` 在盘（26 699 B / 277 行；面地图「图」行补邻域原语、「坐标」行 rollup 措辞、「关系事实」行 `edge_facts`；C14 第二轮：「名字级两桶」不变量删两桶 / 共用 `declared_names` 表述并按严格种类对账现状改口，全文零 `declared_names` 提及）；生成物 `crates/core/archi/src/lib.i.rs` 在盘（含 `ArchiModulePage` / `ArchiRollupGroup`、零 `ArchiRelationDetail`；生成物**不进**待测功能取数面，只在用例观察面被读）；模型声明 `.dev-team/architecture/graph/model/*.toml` 在盘、本批零改动（Q1 已裁决为相位内 B：模型 TOML 逐字不动，`Backend.Shell → Backend.Core.Archi` 的 `types` 登记差异由 `.dev-team/architecture/config.json` 一条 `ignore` 压制进 `suppressed`（31 → 34 为预期增量，`errors` / `apiErrors` / `structuralErrors` 空、`artifacts` 三列全空）；「解锁后按 A 翻面、回收 ignore、复读归零」记为后续债务）。
> - `Backend.Infra.AgentRuntime`：接口定义 `.dev-team/architecture/models/Backend/Infra/AgentRuntime.schema.json` **在盘**（18 126 B；9 op + 10 `$defs` = 19 条，`properties` 19 键），本批**零 diff**；模块文档 `AgentRuntime.md` 在盘（10 366 B）。工具描述措辞（`mount.rs`）不进出线 DTO 键面，接口面零变化。
> - `Desktop.Views.Architecture`：接口定义 `.dev-team/architecture/models/Desktop/Views/Architecture.schema.json` **在盘但留白**（436 B，`$defs {}` + `properties {}`，零 op / 零类型）⇒ **无有效契约**；schema 本相位不补写。模块文档 `.dev-team/architecture/models/Desktop/Views/Architecture.md` **在盘且已随动**（22 757 B / 249 行；C13 回溯缺陷修补：两态塌缩为恒 `ModelInfo`、关系态面板 / `use-archi-relation` / `onEdgeClick` 退场、`surfaceUsage` 改收 `ArchiRollupGroup` 汇总组、`driftMarks` 喂切片与组级聚合、五 fetch hook；已删行为措辞零残留）；该文档归 `### 无归属`（`models/**` 元素归属 = `null`，不挂本分组），**接口面仍留白、不写 `.schema.json`**。
> - `Backend.Shell`：接口定义 `.dev-team/architecture/models/Backend/Shell.schema.json` **不在盘**（`assets.interface.present = false`，`abstract = 「接口未写（.schema.json 不在盘）」`）⇒ **接口定义缺失 / 无有效契约**（`design.md` 对齐说明记「`api = declared` 但 `.schema.json` 不在盘」、`archi_detail` 读数 `api.status = none`，两者对「无有效契约」结论一致；本相位不补写）。
> - `Desktop`：接口定义 `.dev-team/architecture/models/Desktop.schema.json` **不在盘** ⇒ 无有效契约；本组唯一改动文件是测试 `packages/desktop/src/lib/ipc-contract.test.ts`（载荷语料随动，公开面零变化）⇒ 无测试变更。
> - `Desktop.GeneratedBindings`：`api = none`——显式无接口面（无 schema 可写）；`entry = "none"`（`resolvedEntry = { path: null, absence: "disabled", problem: null }`）；生成物 `bindings.ts` / `bindings.zod.ts` 实现相位经 `pnpm run bindings:export` 再生（MUST NOT 手改）。生成物不进入待测功能取数面。
> - `### 无归属`（`.dev-team/architecture/models/Backend/Core/Archi.schema.json` / `Archi.md` / `.dev-team/architecture/models/Desktop/Views/Architecture.md` / `.dev-team/architecture/config.json` / `packages/desktop/package.json` / `openspec/changes/**`）：`Archi.schema.json` / `Archi.md`（含 C14 不变量改口）由 `Backend.Core.Archi` 章「契约资产同源」用例行读盘核对；`Desktop/Views/Architecture.md`（C13 模块文档随动）由 `Desktop.Views.Architecture` 的 `components/architecture-panel.tsx` 章「模块文档随动读盘核对」用例行读盘核对（两处契约资产均在盘、不另立文件级章节、不挂模块分组）；`config.json`（Q1 裁决 B 的 `ignore` 条目）与 `package.json` 版本行、change 规格稿无单测路径（`## 不可测试项` 6 / 8）。
> **一致性核对（契约面 ⇄ `design.md`，过程 3）**:
> - `Backend.Core.Archi`：接口定义可解析且非空（**9 op / 157 具名类型 = 166 条**）= **有效契约**，与 `design.md` **一致**。正向核对：`design.md`「类型定义」新增 / 修改条目逐一命中 —— `ArchiModulePage`（新增）↔ `$defs.ArchiModulePage` + `properties.ArchiModulePage`（`detail` / `slice` / `rollup` 嵌套，`slice` / `rollup` 值位内联）；`ArchiRollupGroup`（新增）↔ `$defs.ArchiRollupGroup`（`target` / `description` / `apis` / `types` / `edges` 内联项）；`ArchiModuleDetail`（语义修改）↔ `$defs.ArchiModuleDetail`（字段面零变化）；`ResolveNeighbors` / `ResolveNeighbor` / `ResolveElement.neighbors`（语义修改）↔ `$defs.ResolveNeighbors` / `$defs.ResolveNeighbor` / `$defs.ResolveElement.properties.neighbors`（description 改 rollup 语义，`ResolveNeighbor.description` 保持可空）；`ArchiTopologyAsset` / `ArchiDependsOn` / `ArchiDependedBy`（语义修改）↔ 对应 `$defs` description；`ArchiRelationDetail`（删除）↔ `$defs` / `properties` 已无该键。`design.md`「公共函数 / API」中 `module_detail`（`ArchiModuleDetail` 在 `$defs` / `properties`）、`resolve` / `edge_facts` / `trace_subtree`（op 在 `properties`）两侧在盘；标「不适用（crate 内面 / 私有）」的 `subtree_slice` / `subtree_rollup` / `module_detail_from` / `module_page`（Q4）/ `topology_asset` 与「删除」的 `relation_detail` 不入 `properties` / `$defs`（`subtree_slice` / `subtree_rollup` 契约表达不了 `&Model` 入参与借用返回，`module_page` 与 `module_detail` 同形不入 op；design 明写不补 op）。反向核对：接口定义本次新增 / 修改条目（`ArchiModulePage` / `ArchiRollupGroup` 新增、`ArchiModuleDetail` / `ArchiTopologyAsset` / `ArchiDependsOn` / `ArchiDependedBy` / `ResolveNeighbors` / `ResolveNeighbor` / `ResolveElement` / `resolve` description 改口、`ArchiRelationDetail` 删除）在 `design.md` C6 / 类型定义表 / 对齐说明均有说明。⇒ **一致性核对通过**，无缺口；`properties` 45 / `$defs` 157 为现行计数。
> - `Backend.Infra.AgentRuntime`：接口定义在盘（9 op / 10 类型 = 19 条），本批零 diff；`design.md` 公共 API / 类型定义两表**零本组行**（`sdk/mount.rs` / `sdk/archi_tool.rs` 为工具描述与执行体措辞，`archi_detail` / `archi_resolve` 的响应形状由 `Backend.Core.Archi` 契约拥有）⇒ 两侧零差异，**一致性核对通过**。
> - `Desktop.Views.Architecture` / `Backend.Shell` / `Desktop` / `Desktop.GeneratedBindings`：接口面留白 / 缺失 / `api = none` ⇒ 无有效契约，双向核对不适用；design 侧公共 API 与类型定义行按文件级降级测试面承接（见各文件章节），缺口登记 `## 不可测试项 2` / `3` / `4` / `5`。**`$defs` 新增条目不以生成物或 grep 源码导出声明替代取数。** C13 的模块文档随动（`models/Desktop/Views/Architecture.md`）不改变接口面——`Views/Architecture.schema.json` 仍留白、不写；该文档的读盘核对记在 `components/architecture-panel.tsx` 章。C14 的 doc / 注释随动（`Archi.md` 不变量、`drift/mod.rs` 的 `declared_names` doc、`architecture-panel.tsx` 的 `exemptKinds` 注释）不改接口定义、不改公共 API / 类型面（`Archi.schema.json` / `lib.i.rs` 零 diff），不改变一致性核对结论；其读盘 / 源码自证条件落在 `Backend.Core.Archi` 的「`api/naming.rs` / `drift/mod.rs` 两消费面措辞」行、「契约资产同源」行与 `components/architecture-panel.tsx` 章的源码自证行。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi`（`kind = package`、修改意图 `新增行为`） | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **有效契约且一致**（`Archi.schema.json` 9 op / 157 具名类型 = 166 条；新增 / 修改 9 个类型 + 删除 1 个 + 4 个 op 语义改口，其余为回归口径条目）+ `design.md` 公共 API 表本组行（`subtree_slice` / `subtree_rollup` / `module_detail` / `module_detail_from` / `module_page` / `relation_detail` 删除 / `edge_facts` / `resolve` / `trace_subtree` / `topology_asset`）+ 类型定义表模块内类型（`SubtreeSlice` / `SubtreeRollup` / `RollupGroup` / `RollupEdge` / 内联容器）+ C14 的 doc 口径（`drift/mod.rs` 的 `declared_names` doc、`Archi.md` 不变量；零行为） | **模块级（恰一个章节）** | 入口同级 `…/core/archi/src/lib_test.rs`（既有，改）+ 既有 sidecar：`…/src/graph_test.rs`（新 + 回归）、`…/src/dto_test.rs`（改 + 新）、`…/src/resolve_test.rs`（改 + 新）、`…/src/trace_test.rs`（改 + 新）、`…/src/relation_test.rs`（改：删旧用例）、`…/src/drift/report_test.rs`（回归锚）、`…/tests/vocabulary_test.rs`（回归锚） |
| `Backend.Shell`（`kind = module`、修改意图 `修改行为`） | `packages/desktop/src-tauri/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | 无有效契约（`.schema.json` 不在盘）⇒ 测试面取 `design.md` 公共 API 表本组 4 行（`archi_module` / `archi_module_inner` 修改、`archi_relation` / `archi_relation_inner` 删除）+ 修改文件表（`commands/mod.rs` 注册行、`bindings/mod_test.rs` 清单守卫）+ `desktop-archi-model` / `desktop-ipc-type-bindings` 的七命令 / 清单随动场景 | **模块级（恰一个章节）** | 入口同级 `packages/desktop/src-tauri/src/lib_test.rs`（既有，改：`all_commands!` 条目数 74 → 73）+ `…/src/commands/archi/mod_test.rs`（改）+ `…/src/bindings/mod_test.rs`（改） |
| `Backend.Infra.AgentRuntime`（`kind = package`、修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **有效契约且一致**（`AgentRuntime.schema.json` 9 op / 10 具名类型 = 19 条，本批零 diff ⇒ 回归口径）+ 模块内面（`archi_detail` 汇总组投影与形态裁剪、`archi_resolve` neighbors 走 rollup、`archi_trace(edge)` 仍走 `edge_facts`、`mount.rs` / `archi_tool.rs` 措辞改口） | **模块级（恰一个章节）** | 入口同级 `…/infra/agent/src/lib_test.rs`（回归锚）+ `…/src/sdk/archi_tool_test.rs`（改 + 新）+ `…/src/sdk/mount_test.rs`（回归锚：描述面） |
| `Desktop.Views.Architecture`（`kind = module`、修改意图 `修改行为`） | **未声明**（`resolvedEntry.path = null`、`absence = "undeclared"`、`problem = "未声明 `entry`（设计阶段）…"`） | 接口面留白（空 schema）⇒ **无有效契约**；测试面取 `design.md` 公共 API 表本组 7 行（`useArchiModule` / `driftMarks` / `rollupGroupMark` / `markSeverity` / `surfaceUsage` / `callersOf` / `useRelationGraph`）+ 类型定义表本组 4 行（`ArchiModuleState` / `ElementDrawerProps` / `InspectorInputs` / `RelationGraphContext`）+ 修改文件表逐文件公开导出 + C13 模块文档随动（`models/Desktop/Views/Architecture.md` 读盘核对，归 `### 无归属`；不改接口面）+ C14 的 `architecture-panel.tsx` 的 `exemptKinds` 注释口径（零行为） | **文件级（被迫降级）**：12 章（每条改动 / 夹具随动源文件一章；`architecture-panel.test.tsx` 同时承载 `node-relation-graph.tsx` / `architecture-panel.tsx` / `architecture-dashboard.tsx` / `architecture-node.tsx` 四章），**零模块级章节** | 按源同目录同主干：`hooks/use-archi-module.ts` → `hooks/use-archi-module.test.ts`；`lib/drift-marks.ts` → `lib/drift-marks.test.ts`；`lib/marks.ts` → `lib/marks.test.ts`（严重度序断言归测试相位新增，design 修改文件表零 diff）；`lib/surface-usage.ts` → `lib/surface-usage.test.ts` / `lib/surface-items.test.ts`（同组夹具随动）；`components/graph/use-relation-graph.ts` → `components/graph/use-relation-graph.test.ts`；`components/graph/node-relation-graph.tsx` → `components/architecture-panel.test.tsx`；`components/architecture-panel.tsx` → `components/architecture-panel.test.tsx`（含 C13 模块文档读盘核对）；`components/dashboard/architecture-dashboard.tsx` → `components/architecture-panel.test.tsx`；`components/dashboard/architecture-node.tsx` → `components/architecture-panel.test.tsx`；`components/dashboard/api-panel.tsx` → `components/dashboard/api-panel.test.tsx`；`components/model-info.tsx` → `components/model-info.test.tsx`；`architecture-view.tsx` → `architecture-view.test.tsx` |
| `Desktop.GeneratedBindings`（`kind = module`、`entry = "none"`、`api = none`） | `resolvedEntry = { path: null, absence: "disabled", problem: null }`（模型**显式**声明无入口） | 无契约面（`api = none`）⇒ 测试面取 `design.md` 修改文件表本组 2 行（`bindings.ts` / `bindings.zod.ts` 的生成物形态）+ `desktop-ipc-type-bindings` 的「生成物含新区块且退役项离场」「重导出幂等」「前端载荷语料同随」场景 | **文件级（降级；模型显式 `entry = "none"`）** | `packages/desktop/src/types/generated/bindings.ts` → `packages/desktop/src/lib/ipc-contract.test.ts`；`packages/desktop/src/types/generated/bindings.zod.ts` → `packages/desktop/src/lib/ipc-contract.test.ts` |
| `Desktop`（design 以模型归属补分组；**不在 proposal `### 涉及模块`**） | **未声明**（`absence = "undeclared"`；接口定义缺失） | 无（修改意图 `内部实现`，公开面零变化；唯一改动文件为载荷语料守卫测试 `packages/desktop/src/lib/ipc-contract.test.ts`） | **无测试变更**（三件套见 `## 不可测试项 4`）；该测试文件断言随动已列入 `Desktop.GeneratedBindings` 两章右侧并在该两章用例表中承接 | — |
| `### 无归属`（`Archi.schema.json` / `Archi.md`（`Backend/Core`） / `Architecture.md`（`Desktop/Views`） / `package.json` / `openspec/changes/**`） | — | 无 | **无测试单元**：`Archi.schema.json` / `Archi.md`（含 C14 不变量改口）由 `Backend.Core.Archi` 章「契约资产同源」用例行读盘核对、`Desktop/Views/Architecture.md`（C13 模块文档随动）由 `components/architecture-panel.tsx` 章「模块文档随动读盘核对」用例行读盘核对（契约资产，不设文件级章节）；`package.json` 版本行与 change 规格文本属文件读数（`## 不可测试项 6`） | — |

> **测试面与落点的唯一表达**: 三个入口已声明模块（`Backend.Core.Archi` / `Backend.Shell` / `Backend.Infra.AgentRuntime`）**各恰一个**模块级章节，各章右侧首项均为入口同级 `lib_test.rs`；`Desktop.Views.Architecture`（入口未声明）与 `Desktop.GeneratedBindings`（`entry = "none"`）**零模块级章节**，按文件级章节（左侧写源文件路径）登记；`Desktop` 组公开面零变化（无测试变更）⇒ 不出测试单元。模块内文件（`graph.rs` / `dto.rs` / `resolve.rs` / `trace.rs` / `relation.rs` / `lib.rs` / `api/naming.rs` / `drift/mod.rs` / `lib.i.rs` / `commands/archi/mod.rs` / `commands/mod.rs` / `sdk/mount.rs` / `sdk/archi_tool.rs` 等）**MUST NOT** 另立文件级章节，登记在 `## 间接覆盖`。删除文件（`relation-info.tsx` / `relation-info.test.tsx` / `use-archi-relation.ts` / `use-archi-relation.test.ts`）不纳入被测范围（`## 不可测试项 10`）。
> **降级说明（合法状态，不是终态）**: `Desktop.Views.Architecture` 入口未声明 ⇒ 本次**零模块级章节**，源文件级 12 章；`index.ts` 是元素目录的导出面事实，**不是**模型 `entry`，MUST NOT 据此推定模块级单元（建议补入口见 `## 不可测试项 1`，本相位 MUST NOT 自行补模型声明）。`Desktop.GeneratedBindings` 的 `entry = "none"` 是模型显式声明（`absence = disabled`）⇒ 同样文件级（见 `## 不可测试项 5`）。本变更不属 test-only 补测（公开面有新增行为）⇒ 「无测试变更」仅适用于 `Desktop` 组（公开面未变）。
> **范围越界面**: proposal `### 涉及模块` 只列 5 组（不含 `Desktop`）；`design.md` 以模型归属补出第 6 组 `Desktop`（`desktop-ipc-type-bindings` 点名的 `ipc-contract.test.ts` 归属读数 = `Desktop`）。本相位按 design 分组如实登记该组为「无测试变更」，其测试文件 `ipc-contract.test.ts` 的断言随动归 `Desktop.GeneratedBindings` 两章右侧与用例表承接，不扩成新测试面。`proposal` 的 `### 禁止修改模块` 四组（`Backend.Infra.ArchiRuntime` / `Desktop.Views.Changes` / `Desktop.Views.Changes.Flow` / `Backend.Core.Foundation`）零测试单元（`## 不可测试项 11`）。
> **取数面边界**: 待测功能派生源只到接口定义（`Archi.schema.json` 9 op + 157 `$defs`；`AgentRuntime.schema.json` 9 op + 10 `$defs`）、`design.md` 公共 API 两表 / 修改文件表 / C1–C14（与文件公开导出；C13 只动模块文档 `.dev-team/architecture/models/Desktop/Views/Architecture.md`、C14 只动 `Archi.md` 不变量与两处源码注释（`drift/mod.rs` / `architecture-panel.tsx`），**不入待测功能派生面**、只入读盘核对 / 源码自证观察面）。`lib.i.rs` / `bindings.ts` / `bindings.zod.ts` 等生成物**不进入**待测功能派生面，只在**用例观察面**被读（`readFileSync` / `include_str!` / 响应 JSON）。**用例条件**取 `design.md`（C1–C14、Q1–Q6、数据模型、风险表）与六份 delta spec 的 `#### Scenario:`，接口定义只作条目派生与接口面描述。
> **迭代类型词汇**: `新增`（本变更引入的断言面）/ `修改`（既有断言换面、同批随动或退役删除）/ `回归`（断言语义不变的对照与零改动反向锚）。**路径类型词汇**: `正向` / `边界` / `异常` / `回归`。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 9 条 AC（AC-1…AC-9）；每条都必须在此出现；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **邻域原语单点**：`core/archi` 提供 `subtree_slice` 与 `subtree_rollup`（T = focus ∪ 全部后代）；`RollupGroup = { target, description, apis, types, edges }` 且 `apis` / `types` 组内并集去重字典序、`edges` 列全贡献叶子边（模型 `(from,to)` 序）；`description` 所有组（含单边）统一 `[<实际from> -> <实际to>]\n <desc>\n`，`desc` 缺省头行仍在、正文行可缺；同一输入连续两次调用逐字节相等；`trace.rs::subtree` 走同一 `subtree_slice`（节点 ≤ 120 / 边 ≤ 240 截断留 trace 层，`counts` 口径不变）；全仓无第二套分组 / 拼接实现 | `Backend.Core.Archi`（模块级：`graph_test.rs` / `dto_test.rs` / `resolve_test.rs` / `trace_test.rs` / `lib_test.rs`）；`Backend.Infra.AgentRuntime`（模块级：`sdk/archi_tool_test.rs`） |
| AC-2 | **两个消费面同源**：`archi_detail` 的 `dependsOn` / `dependedBy` 形态不动（`{target, description}` / `{source, description}`，零 `apis` / `types` / `edges`），语义为汇总组；`archi_module` 就地返回 `ArchiModulePage`（嵌套 `detail` / `slice` / `rollup`，零 `counts` / 零 `truncated`），命令数不变、零新命令，`detail` 与 agent 工具同一投影、经 `module_detail_from` 复用同一次 load；同元素 `archi_module.rollup` 与 `archi_detail.dependsOn/dependedBy` 逐组同源（同目标、同拼接 description） | `Backend.Core.Archi`（模块级：`dto_test.rs` / `lib_test.rs`）；`Backend.Shell`（模块级：`commands/archi/mod_test.rs` / `lib_test.rs`）；`Backend.Infra.AgentRuntime`（模块级：`sdk/archi_tool_test.rs`）；`Desktop.Views.Architecture`（文件级：`hooks/use-archi-module.ts` / `components/graph/use-relation-graph.ts` / `components/architecture-panel.tsx` 章）；`Desktop.GeneratedBindings`（文件级：`bindings.ts` / `bindings.zod.ts` 章） |
| AC-3 | **口径对齐**：`assets.topology.out/in` = `rollup.outgoing.len()` / `incoming.len()`（本仓实测 `Backend.Core` 0/0 → 0/7、`Backend.Infra` 0/0 → 8/1、`Desktop.Views` 0/0 → 9/1、`Desktop.Components.Agent` 6/7 → 5/7）；`archi_resolve.neighbors` 走同一 rollup、`MAX_NEIGHBORS = 20` 切组数；`children` 仍直接子元素；`graph.neighborhood` 保留（`edit/mod.rs` 报错文案来源）；`hub_dir` 夹具重写为「Hub 指向 21 个外部对端」 | `Backend.Core.Archi`（模块级：`dto_test.rs` / `resolve_test.rs` / `graph_test.rs`）；`Backend.Infra.AgentRuntime`（模块级：`sdk/archi_tool_test.rs`）；本仓读数见 `## 不可测试项 7` |
| AC-4 | **前端展示面**：画布吃 `slice` / `rollup` / `detail.children`，`toNeighborhood` 与 `isChildFqn` 手写正则零命中；分区成员 = 汇总组（组内 `apis` / `types` 并集 → 线形、权重、hover）；组 mark = 组内最严重（严重度序单点 `lib/marks.ts`，四值 `unfulfilled > crossKind > exempt > none`）；组 reason = 贡献子边 `[from -> to]\n <reason>\n` 拼接；`driftMarks` 喂切片（同形、键同叶子 `(from,to)`），叶子 exempt reason 由覆盖写改 `\n` 拼接；`surfaceUsage` 喂 rollup 组（`Desktop.Components.Standard` 入向 0 → 12 组为连带读数）；`exemptKinds` 接 `ModelInfo.ExemptSection`，行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`（kinds 缺省省括号、testid 沿用）；每聚焦 `archi_module` 仍恰两次、零新增 invoke | `Desktop.Views.Architecture`（文件级 12 章：`hooks/use-archi-module.ts` / `lib/drift-marks.ts` / `lib/marks.ts` / `lib/surface-usage.ts` / `components/graph/use-relation-graph.ts` / `components/graph/node-relation-graph.tsx` / `components/architecture-panel.tsx` / `components/dashboard/architecture-dashboard.tsx` / `components/dashboard/architecture-node.tsx` / `components/dashboard/api-panel.tsx` / `components/model-info.tsx` / `architecture-view.tsx`）；本仓读数见 `## 不可测试项 7` |
| AC-5 | **退役清理**：IPC `archi_relation` / `archi_relation_inner` / `commands/mod.rs` 注册行、`relation::relation_detail`、`dto::ArchiRelationDetail`、`lib.rs` 出口 `relation_detail` 全部零命中；`relation::edge_facts` 保留并供 `archi_trace(edge)` 与漂移对账复用，`api/naming.rs` / `drift/mod.rs` 两消费面措辞改 `edge_facts`；`relation-info.tsx` 与 `use-archi-relation.ts` 整件删除；agent 写工具 `archi_relation` 零改动；`Archi.schema.json` 删 `ArchiRelationDetail` 的 `$defs` 后 `lib.i.rs` 经 `archi_contract generate` 重生（零手改） | `Backend.Core.Archi`（模块级：`lib_test.rs` / `relation_test.rs` / `dto_test.rs` / `trace_test.rs`）；`Backend.Shell`（模块级：`commands/archi/mod_test.rs` / `bindings/mod_test.rs` / `lib_test.rs`）；`Desktop.Views.Architecture`（文件级：`components/architecture-panel.tsx` 章源码自证 + `hooks/use-archi-module.ts` 等）；`Backend.Infra.AgentRuntime`（模块级：`sdk/archi_tool_test.rs` / `sdk/mount_test.rs` 写工具回归）；删除文件本身不纳入被测范围（`## 不可测试项 10`） |
| AC-6 | **DTO / 绑定**：`bindings:export` 后 `bindings.ts` 含 `ArchiModulePage`（嵌套 `slice` / `rollup`）与 `ArchiRollupGroup`、`archiModule` 返回 `Promise<ArchiModulePage>`；`archiRelation` 包装与 `ArchiRelationDetail` 零命中；`bindings.zod.ts` 同随；清单守卫 `COMMAND_NAMES` / `COMMAND_WRAPPERS` 67 → 66、`ARCHI_COMMANDS` 8 → 7、`DTO_TYPES` 121 → 122、`ARCHI_DTO_TYPES` 26 → 27（删 `ArchiRelationDetail`、按字典序增两新类型；以实测同批核对） | `Backend.Core.Archi`（模块级：`dto_test.rs` / `lib_test.rs`）；`Desktop.GeneratedBindings`（文件级：`bindings.ts` / `bindings.zod.ts` → `packages/desktop/src/lib/ipc-contract.test.ts`）；`Backend.Shell`（模块级：`bindings/mod_test.rs`）；`Desktop`（测试文件随动，归 `Desktop.GeneratedBindings` 两章） |
| AC-7 | **措辞改口**：`Archi.schema.json` 的 `ResolveNeighbors` / `ResolveElement.neighbors` / `ResolveNeighbor` description、`resolve.rs` 模块头与 `MAX_NEIGHBORS` doc、`mount.rs` 的 `archi_resolve` 描述、`Archi.md` 面地图、`desktop-archi-agent` 两处「一跳邻居」措辞均改 rollup 语义；`archi_detail` 描述不动 | `Backend.Core.Archi`（模块级：`lib_test.rs` 契约资产同源与源码措辞行 + `resolve_test.rs` doc 锚，读盘核对 `Archi.schema.json` / `Archi.md`）；`Backend.Infra.AgentRuntime`（模块级：`sdk/mount_test.rs` / `sdk/archi_tool_test.rs`）；`Backend.Shell`（模块级：`commands/archi/mod_test.rs` 模块头七命令措辞）；`openspec/specs` 两处措辞见 `## 不可测试项 9` |
| AC-8 | **判据零改动**：结构诊断仍 11 类（不新增 `DependsOnDescendant`）；`ArchiDriftKind` 十值、`ArchiApiFindingKind` 十一值、`EdgeMark` 四值零变化；drift 检查规则与门禁 `passed` 读数不变；`archi_check` 不新增 `errors` / `apiErrors` / 结构错；`artifacts` 三列在实现批重生后保持全空 | `Backend.Core.Archi`（模块级：`drift/report_test.rs` / `tests/vocabulary_test.rs` / `dto_test.rs` 回归锚）；仓库读数与 `archi_check` 事实（含 Q1 裁决 B：`config.json` 一条 `ignore`、`suppressed` 31 → 34 预期增量）见 `## 不可测试项 8` |
| AC-9 | **拓扑零改动与版本纪律**：模型声明文件逐字不动（零新元素 / 零新边 / 零 `kind` 改动）；`packages/desktop/package.json` `version` patch +1，`tauri.conf.json` 跟随，`src-tauri/Cargo.toml` crate 版本行不随动；六份能力 delta 归档合并时不丢无关 requirement，`desktop-archi-model` 的 Purpose 同步「七命令」口径 | 静态 / `archi_check` 读数（模型 TOML 零 diff，Q1 相位内 B）与版本行（`## 不可测试项 8` / `6`）；`Backend.Core.Archi` 契约资产同源行与 `tests/vocabulary_test.rs` 回归行旁证 |

> **覆盖方式归处（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）**：
> - **AC-1 / AC-2 / AC-3** → `Backend.Core.Archi` 章的 `subtree_slice` / `subtree_rollup` / `module_detail` / `module_detail_from` / `module_page` / `topology_asset` 行 + `resolve` / `trace_subtree` / `edge_facts` / `trace_edge` op 行 + `ResolveNeighbors` / `ResolveNeighbor` / `ArchiTopologyAsset` / `ArchiDependsOn` / `ArchiDependedBy` / `ArchiModuleDetail` / `ArchiModulePage` / `ArchiRollupGroup` 类型行；`Backend.Shell` 章 `archi_module` / `archi_module_inner` 行；`Backend.Infra.AgentRuntime` 章 `archi_detail` / `archi_resolve` 工具行与跨面同源对比行；前端 `use-archi-module.ts` / `use-relation-graph.ts` 章。
> - **AC-4** → `Desktop.Views.Architecture` 十二条文件级章节的 `#### 用例`（`marks.ts` 严重度序 / `drift-marks.ts` `\n` 拼接与组级聚合 / `surface-usage.ts` 组粒度 / `use-relation-graph.ts` 三分桶 / 面板与节点 / `api-panel.tsx` `incoming` / `model-info.tsx` `exemptKinds` 行文案 / `architecture-panel.tsx` 源码自证与恰两次 invoke）。
> - **AC-5** → `Backend.Core.Archi` 的 `relation_detail` / `ArchiRelationDetail` 删除行 + `lib.rs` 出口行 + 措辞行；`Backend.Shell` 的 `archi_relation` / `archi_relation_inner` 删除与注册行删除行 + 清单零命中和 `all_commands!` 条目数行；`Desktop.Views.Architecture` 的 `architecture-panel.test.tsx` 源码自证行（`relation-info` / `use-archi-relation` / `isChildFqn` / `toNeighborhood` 零命中）；`Backend.Infra.AgentRuntime` 的写工具 `archi_relation` 回归行。
> - **AC-6** → `Archi` 的 `ArchiModulePage` / `ArchiRollupGroup` 行；`Desktop.GeneratedBindings` 两章生成物形态与 zod 载荷行；`Backend.Shell` 的清单守卫行（五清单计数、插入位、尾锚、持衡、不同步即红）。
> - **AC-7** → `Archi` 契约措辞 / 面地图 / `resolve.rs` 措辞行；`AgentRuntime` 的 `mount.rs` 描述行；`Shell` 的模块头七命令行。
> - **AC-8 / AC-9** → 判据词汇回归行（`drift/report_test.rs` / `tests/vocabulary_test.rs`）+ 契约资产同源行；仓库读数与版本 / 拓扑零改动归 `## 不可测试项 6` / `8`。
> - **回溯缺陷（C13 模块文档随动，非 proposal 的独立 AC）** → `Desktop.Views.Architecture` 文件级 `components/architecture-panel.tsx` 章的「模块文档随动读盘核对」行（读盘 `.dev-team/architecture/models/Desktop/Views/Architecture.md`：已删行为措辞零残留 + 新随动口径在位）；接口面留白维持见 `## 不可测试项 2`，无归属登记见 `## 不可测试项 6`。
> - **回溯缺陷（登记类 doc / 注释随动 · 第二轮 C14，非 proposal 的独立 AC）** → `Backend.Core.Archi` 章「`api/naming.rs` / `drift/mod.rs` 两消费面措辞」行（`api_buckets` doc 改 `edge_facts`；`declared_names` doc 按 C14 现状口径重写：并集单点零生产调用点 + 两消费面走 `edge_used_for` + `api_buckets_by_kind` 严格种类装配 + 删「两消费面共用本函数 / 事实面 kind-blind」两段、函数体与 `#[allow(dead_code)]` 零改动）+「契约资产同源」行（`Archi.md` 不变量「名字级两桶」删共用 `declared_names` / 两桶表述、按严格种类对账现状改口、零 `declared_names` 提及）；`Desktop.Views.Architecture` 的 `components/architecture-panel.tsx` 章「源码自证锚」行（`exemptKinds` 注释「关系面板空态③ 呈现」改「元素信息面板 `ModelInfo` 的豁免段（`ExemptSection`）行文案呈现」、构造零改动）；零行为改动 ⇒ 无新测试面（`## 不可测试项 6`）。

---

## 单元测试

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/core/archi/src/graph_test.rs / packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs / packages/desktop/src-tauri/crates/core/archi/src/resolve_test.rs / packages/desktop/src-tauri/crates/core/archi/src/trace_test.rs / packages/desktop/src-tauri/crates/core/archi/src/relation_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/edit/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`graph.rs` / `dto.rs` / `resolve.rs` / `trace.rs` / `relation.rs` / `lib.rs` / `api/naming.rs` / `drift/mod.rs` / `lib.i.rs` 均为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）。本章标题即本批测试文件清单的唯一表达（10 份，全部既有：`lib_test.rs` 为入口同级契约同源、出口面与措辞锚；`graph_test.rs` 邻域原语新用例；`dto_test.rs` / `resolve_test.rs` / `trace_test.rs` / `relation_test.rs` 改 + 新；`drift/mod_test.rs` / `edit/mod_test.rs` 注释措辞同批随动（断言零改动）；`drift/report_test.rs` 与 `tests/vocabulary_test.rs` 判据词汇回归锚）。

**测试面**：`Archi.schema.json` 在盘、可解析且非空（**9 op / 157 具名类型 = 166 条**；`properties` 45 键 = 9 op + 36 类型导出 `$ref`；`$defs` 157 项，无纯 `$ref` 别名）= **有效契约**，与 `design.md` 一致性核对**通过**（见文首）。按过程 4b 测试面取 `archi_detail` 返回的接口面：**9 个操作与 157 个具名类型逐个映射为 `#### 待测功能` 条目（9 + 157 = 166 条）**，每条在 `#### 用例` 至少一行——既有条目按接口面描述所述行为作回归口径，MUST NOT 当回归锚略过。本次变更的模块内面（`design.md` 公共 API 表本组 10 行 + 类型定义表模块内类型 7 项 + 修改文件表 + C1–C8 / C12 / C14）另起条目，**不替代**契约面条目。**用例条件**取 `design.md`（C1–C8、C12、C14、Q1–Q6、数据模型、修改文件表、`## 风险`）与 `desktop-archi-model` / `desktop-archi-agent` / `desktop-archi-drift` delta 的 `#### Scenario:`。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/graph_test.rs`（新 + 回归） | `subtree_slice` / `subtree_rollup` 全部行为行（T 判定 / 严格前缀 / 成员集 / 三桶 / 组序 / 组内并集 / `edges` 唯一与序 / 单边组与多边组 `description` / `desc = None` 头行 / 确定性 / 单一实现源码自证）+ `ModelGraph` / `Neighborhood` / `neighborhood()` 保留回归行 + 契约面 `Model` / `ModelGraph` / `Neighborhood` / `Relation` / `Element` / `Diagnostic` / `DependencyEdge` 等模型面类型回归行 |
| `src/dto_test.rs`（改 + 新） | `module_detail` / `module_detail_from` / `module_page` / `topology_asset` 行 + `ArchiModulePage` / `ArchiRollupGroup` / `ArchiModuleDetail` / `ArchiDependsOn` / `ArchiDependedBy` / `ArchiTopologyAsset` / `ArchiElement` / `ArchiRelation` / `ArchiGraph` 等出线 DTO 行 + `ArchiRelationDetail` 字段集回归用例删除行 + 既有模块详情 / 图投影回归行 |
| `src/resolve_test.rs`（改 + 新） | `resolve` op 行 + 坐标面类型（`ResolveInput` / `ResolveReport` / `ResolveModel` / `ResolveCoverage` / `ResolveMatch` / `ResolveElement` / `ResolveEntry` / `ResolveAssets` / `ResolveAsset` / `ResolveAssetFiles` / `ResolveAssetFile` / `ResolveGaps` / `ResolveNeighbors` / `ResolveNeighbor` / `ResolveRegion` / `RegionEntry` / `RegionPartial`）行 + `hub_dir` 夹具重写（Hub 指向 21 个外部对端）行 |
| `src/trace_test.rs`（改 + 新） | `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` op 行 + 拓扑面类型（`ExpandRequest` / `PathRequest` / `SubtreeRequest` / `EdgeRequest` / `TraceNode` / `TopologyEdge` / `FrontierNode` / `TraceCounts` / `ExpandReport` / `PathReport` / `SubtreeEdges` / `SubtreeCounts` / `SubtreeReport` / `EdgeReport` / `TraceOccurrence` / `PairFacts` / `PairDeclared` / `TraceDirection`）行 + `relation_detail` 引用删除 / 改走 `edge_facts` 行 |
| `src/relation_test.rs`（改） | `edge_facts` op 行（模型声明 / 两桶 / 命中点 / `nameBlind`）+ `relation_detail` 用例删除与 `edge_facts` 保留行 |
| `src/drift/mod_test.rs` / `src/edit/mod_test.rs`（措辞随动） | 既有注释措辞随动（`relation::relation_detail` → `archi_trace(edge)` 的 `edge_facts`）+ 判据行为回归行（断言与夹具零改动） |
| `src/lib_test.rs`（改 + 新） | `is_identifier` / `is_fqn` / `load_config` op 行 + `lib.rs` 根出口面行 + 契约资产同源行（`$defs` 157 / `properties` 45 / 新增删名措辞 + C14 `Archi.md` 不变量改口）+ 措辞改口行（schema / `resolve.rs` / `api/naming.rs` / `drift/mod.rs`（含 C14 `declared_names` doc 现状口径）/ `Archi.md`）+ 其余契约面类型回归行（词表 / 接口判据 / 契约 / 扫描 / 写入 / 检索面） |
| `src/drift/report_test.rs`（回归锚） | `ArchiDriftKind` 十值 / `ArchiApiFindingKind` 十一值 / `ArchiCheckStatus` 五值 / `EdgeMark` 四值 / `ArchiDriftEntry` / `ArchiDriftModel` / `ArchiDriftOccurrence` / `ArchiDriftReport` / `ArchiApiCheck` / `ArchiApiFinding` / `ArchiApiMeta` / `ArchiApiRef` / `ArchiApiWriteOutcome` / `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` 回归行 |
| `tests/vocabulary_test.rs`（回归锚） | `ArchiDriftKind` / `ArchiApiFindingKind` / `DiagnosticKind` 等三面词汇对拍与 `entry不派生词表且四面封闭` 复跑（AC-8） |

#### 待测功能

**契约面 · 操作（`Archi.schema.json` 的 9 个 `x-function` 键，按 schema 序）**

- `is_identifier()`: ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`）——`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用这一条实现；入参 token，返回 boolean
- `is_fqn()`: 元素 FQN 形态判据——非空、不含路径分隔符与盘符前缀、无空段；FQN 兼作契约资产文件名（叶段）与分层目录段
- `resolve()`: 坐标切片——文件 / 目录 / 元素 FQN → 归属、区域四类、三资产在盘、缺口六类、资产落点与**邻居汇总组**（整棵子树口径）；空模型合法、三组坐标全空拒绝、超上限截断以 `coverage.truncated` 留痕；`MAX_NEIGHBORS = 20` 切**组数**（每侧）
- `edge_facts()`: 元素对边事实——模型声明（可空）+ 代码实际用到的名字 + 两桶求差 + 命中点 + 取样面大小；未声明元素对同样可查、起点元素不存在才拒绝
- `trace_expand()`: 多跳邻域（1..3 跳）——节点 BFS 层序、同层 FQN 序、边按端点序（同输入逐字节相同）；超节点 / 边上限截断并 `truncated` 留痕、计数位仍是真值
- `trace_path()`: 最短依赖链——找不到链回 `found = false` 报告而不是错误；多解只取一条确定性链、不承诺唯一；起点或终点不存在才拒绝
- `trace_subtree()`: 子树聚合——内部 / 入向 / 出向三类边一次算清（`counts` 真值、清单受上限约束）；切片成员与边由 `subtree_slice` 单点产出（与 IPC `slice` 同一实现）；根元素不存在即拒绝
- `trace_edge()`: 元素对边事实的拓扑投影——与 `edge_facts` 同一份对账、以元素对为入口；声明缺席回 `declared = null`（不是错误）；起点元素不存在才拒绝
- `load_config()`: 看护配置唯一读面——读 `<archi_dir>/config.json` 并校验（文件缺失即空配置；`ignore` 两级锚点二选一、`checks` 必填非空且与 arity 匹配、`reason` 必填非空白、锚点在 `known` 内；未知键 / 旧 `pathRules` 拒绝；任一条非法整份拒绝并点名第 N 条）

**契约面 · 具名类型（`Archi.schema.json` 的 157 个 `$defs`，按 schema 序）**

- `ResolveInput`: 坐标查询入参：`files` / `dirs` / `elements` / `includeFiles`，三组坐标至少给一组
- `ResolveReport`: 坐标切片报告七键恒在场（`model` / `coverage` / `matches` / `elements` / `assetFiles` / `gaps` / `region`）
- `ResolveModel`: 模型规模事实（`elements` / `withPath` / `relations`）
- `ResolveCoverage`: 覆盖读数（`files` / `owned` / `unowned` / `excluded` / `elements` / `truncated`）
- `ResolveMatch`: 单文件归属事实（`file` / `element` / `via` / `matched` / `exists` / `source` / `excluded` / `containsElements`）
- `ResolveElement`: 单元素结构与资产事实十三字段（含 `neighbors`）
- `ResolveEntry`: 入口三态（`path` / `absence` / `problem`，最多一者非空）
- `ResolveAssets`: 三资产在盘事实（`applicable` + `doc` / `schema` / `generated`）
- `ResolveAsset`: 单份资产派生路径与在盘（`path` / `present`）
- `ResolveAssetFiles`: 资产落点四类（`model` / `doc` / `schema` / `generated`）
- `ResolveAssetFile`: 单条资产落点
- `ResolveGaps`: 缺口六类事实数组（`unowned` / `paths` / `entries` / `docs` / `schemas` / `generated`）
- `ResolveNeighbors`: 邻居汇总组三段（`dependsOn` / `dependedBy` / `truncated`；本变更改 rollup 语义，按组截断）
- `ResolveNeighbor`: 邻居汇总组条目（`target` / `description` 可空；`description` 为贡献子边拼接串）
- `ResolveRegion`: 区域四类（`query` / `equal` / `inside` / `partial` / `containing` / `truncated`）
- `RegionEntry`: 区域内的元素（`paths` 为命中原文）
- `RegionPartial`: 跨区域边界的元素（`insidePaths` / `outsidePaths`）
- `ExpandRequest`: 多跳邻域查询入参（`element` / `direction` / `depth`）
- `PathRequest`: 最短依赖链查询入参（`from` / `to` / `direction`）
- `SubtreeRequest`: 子树聚合查询入参（`element`）
- `EdgeRequest`: 元素对边事实查询入参（`from` / `to`）
- `TraceNode`: 拓扑节点（`fqn` / `kind` / `summary` / `path` / `distance`）
- `TopologyEdge`: 拓扑边（`from` / `to` / `description` / `apis` / `types`）
- `FrontierNode`: 收敛点（`fqn` / `out` / `in` 出入度数）
- `TraceCounts`: 计数位（`nodes` / `edges` / `frontier`，截断时仍为真值）
- `ExpandReport`: 多跳邻域报告（node 按 BFS 层序 / 同层 FQN 序；边按端点序）
- `PathReport`: 最短依赖链报告（`found` + `nodes` / `edges` / `counts`）
- `SubtreeEdges`: 子树三类边清单（`internal` / `incoming` / `outgoing`）
- `SubtreeCounts`: 子树三类边计数（真值，不受清单上限影响）
- `SubtreeReport`: 子树聚合报告（`nodes` = 自身加全部后代）
- `EdgeReport`: 元素对边事实报告（`declared` 可空 + 两桶 + `occurrences` + `scannedFiles`）
- `TraceOccurrence`: 一条命中点（`file` / `line` / `specifier` / `typeOnly`）
- `PairFacts`: 元素对事实面（声明可空 + 两桶 + 命中点 + 取样面大小）
- `PairDeclared`: 一条关系的模型声明面（`description` / `apis` / `types` / 位置）
- `TraceDirection`: 拓扑遍历方向三值（`in` / `out` / `both`，`trace_path` 只收 `in` / `out`）
- `ArchiDriftKind`: 架构漂移判据词表十值（线格式 camelCase，本变更零改动）
- `CheckConfig`: 架构域看护配置两键（`ignore` / `exclude`）
- `IgnoreRule`: 校验后的一条看护豁免（两级锚点恰一种形态 + `checks` + `reason`）
- `ArchiDriftSuppressedEntry`: 被抑制的违例条目（锚点 + 检查项 + 理由）
- `Ancestor`: 一条继承边（class / interface extends；namespace 归属）
- `ApiCheckInput`: 判据求值入参
- `ApiError`: 接口面错误面四值（`Io` / `Contract` / `Element` / `Syntax`）
- `ApiFindingSeverity`: 判据级档位二值（`warn` / `error`）
- `ApiMeta`: 生成载元（`schema` / `emit` / 索引三处共用）
- `ApiParam`: 单参数（名字 / 类型 / 可选 / 说明）
- `ApiSnapshot`: 一次装载的只读快照（接口投影 / 接口原文 / 代码符号集 / 文档存在性）
- `ApiStatus`: 接口承诺开关二值（`declared` 缺省 / `none`）
- `ApiSymbol`: 一个候选代码符号
- `ApiSymbolKind`: 代码符号形态四值（`Type` / `Trait` / `Enum` / `Function`）
- `ApiType`: 归一后的逻辑类型（`Unknown` 显式留痕）
- `ArchiApiCheck`: 生成物新鲜度的出线事实（三类差异 + `meta`）
- `ArchiApiFinding`: 契约判据条目（`element` / `target` / `occurrences` / `message`）
- `ArchiApiFindingKind`: 接口判据种类十一值（线格式 camelCase，本变更零改动）
- `ArchiApiMeta`: 生成载元的出线形态（两项）
- `ArchiApiRef`: 接口状态与三条路径（`status` / `contractPath` / `schemaPath` / `generatedPath`）
- `ArchiApiWriteOutcome`: 生成物写盘结果（`written` / `unchanged`）
- `ArchiAssetSet`: 模块三份资产结构面（`topology` / `interface` / `doc`，三段各自 `present`）
- `ArchiChangeSummary`: 模型结构 diff 摘要
- `ArchiCheckStatus`: 检查结论状态五值（`clean` / `warnings` / `errors` / `skipped` / `noChanges`）
- `ArchiDependedBy`: 入向汇总组（`dependedBy` 条目：`source` / `description`；本变更语义改汇总组拼接串）
- `ArchiDependsOn`: 出向汇总组（`dependsOn` 条目：`target` / `description`；本变更语义改汇总组拼接串）
- `ArchiDiagnostic`: 结构诊断投影（`line == 0` 表示位置未知）
- `ArchiDiagnosticKind`: 结构诊断种类十一值（线格式 camelCase）
- `ArchiDocAsset`: 文档资产（`path` / `present` / `bytes` / `lines` / `headings`，零正文）
- `ArchiDriftEntry`: 漂移条目（`errors` / `warnings` / `model.warnings` 共用形状）
- `ArchiDriftModel`: 模型面事实（元素 / 关系计数 + 结构错 + 模型警告）
- `ArchiDriftOccurrence`: 违例命中点（同元素对聚合）
- `ArchiDriftReport`: 架构漂移检查报告（恒全仓口径）
- `ArchiElement`: 元素投影十一字段（`fqn` / `kind` / `path` / `summary` / `metadata` / `modelFile` / `modelLine` / `mark` / `api` / `entry` / `doc`）
- `ArchiElementBrief`: 元素薄条目五字段（`fqn` / `kind` / `api` / `summary` / `hasPath`）
- `ArchiExcludedFile`: 被排除的文件留痕
- `ArchiFileEntry`: 文件树条目（七字段按声明序）
- `ArchiFileTree`: 文件树数据（扁平 / 字节序 / 零空根）
- `ArchiGraph`: 画布数据（停摆态 `elements` / `relations` 恒空）
- `ArchiInterfaceAsset`: 接口资产摘要（`ops` / `classes` / `types` / `reexports` / `categories` / `abstract` / `reexportedAs`，零 content）
- `ArchiReexportAlias`: 接口面的一跳再导出别名
- `ArchiMatchedElement`: 按元素聚合的归属结果
- `ArchiModuleDetail`: 单元素详情（与 `archi_detail` 同一投影；十字段，本变更字段面零变化、`dependsOn` / `dependedBy` / `topology.out/in` 改汇总组语义）
- `ArchiModulePage`: 单元素关系图页（`detail` / `slice` / `rollup` 三段嵌套；无 `counts` / 无 `truncated`；`archi_module` 返回）
- `ArchiRollupGroup`: 汇总组（`target` / `description` / `apis` / `types` / `edges`，`edges` 项内联 `{from,to}`）
- `ArchiRelation`: 关系投影（`from` / `to` / `description` / `mark` / `reason` / `apis` / `types`）
- `ArchiResolvedEntry`: 入口解析结果三字段（`path` / `absence` / `problem`）
- `ArchiScanReport`: 扫描面事实（枚举 / 排除 / 归属 / 留痕）
- `ArchiSearchResult`: 检索结果（薄条目 + 入口文档路径串）
- `ArchiTopologyAsset`: 拓扑资产（`file` / `line` / `out` / `in`；本变更 `out` / `in` 改读汇总组数）
- `ArchiUnresolvedFile`: 不可判定的文件 / 导入留痕
- `ArtifactDiff`: 三类差异（`mismatched` / `orphaned` / `missing`）
- `ArtifactWriter`: 生成物写盘端口（纯类型）
- `BootstrapDrafts`: 起草的两段文本（`schema` / `doc`）
- `CheckError`: 判定域错误面四值（`Stopped` / `Config` / `Scan` / `Syntax`）
- `CheckInput`: 判定入参（观察根 + change 上下文 + 取消标志）
- `CommonRule`: 跨语言映射规则的一条
- `ConfigError`: 看护配置错误面二态（`Syntax` / `Invalid`）
- `Contract`: 一份接口定义的内存投影
- `ContractOp`: 一个操作 + 其签名
- `DeleteSet`: 删除动作唯一入参（待删元素集 + 待删关系对集）
- `DependencyEdge`: 跨元素依赖事实（已剔除同元素内边）
- `Diagnostic`: 结构化诊断
- `EdgeMark`: 边标记四值（`none` / `unfulfilled` / `crossKind` / `exempt`）
- `EditError`: 写面错误（判据 + 当前事实）
- `EditErrorKind`: 写面判据二十三值
- `EditWarning`: 一条写面 warning（判据词 + 档位词 + 判据句与下一步）
- `Element`: 单个架构元素
- `ElementFacts`: 一次判定所需的元素级事实
- `ElementKind`: 元素种类三值（`package` / `module` / `composite`）
- `ElementSpec`: 元素写回规格（`fqn` + 可写字段三态 + `kind` + 内联出边 + 落点 + 乐观锁）
- `EmitTarget`: 单份生成物的渲染目标
- `EntryAbsence`: 入口解析缺席二值（`undeclared` / `disabled`）
- `EntryForm`: 入口形态三值（`Crate` / `SubdirModule` / `SingleFile`）
- `EntryProblem`: 入口不可用二值（`Malformed` / `NotOnDisk`）
- `EntryState`: 入口解析结论三态（`Resolved` / `Invalid` / `Absent`）
- `ExcludeSet`: 编译一次复用的排除矩阵
- `ExportKind`: 导出面的类别三值（`Class` / `Function` / `Type`）
- `ExportSurface`: 单文件的导出面
- `FileEntryKind`: 文件树条目形态二值（`dir` / `file`）
- `FileTreeMark`: 文件树节点归属标记四值（优先级 `elementRoot > member > containsElements > none`）
- `FixScope`: 处置对象九值
- `FixTarget`: 处置落点二值（`Topology` / `Registry`）
- `GeneratedFile`: 应生成物（内存载体）
- `GeneratedKind`: 生成物种类二值（`Rust` / `TypeScript`）
- `ImportBinding`: 一条顶层 import 绑定
- `ImportFact`: 两套解析器的共同产出形状
- `Language`: 源文件语言三值（`Rust` / `TypeScript` / `Unknown`）
- `Model`: 聚合后的完整模型
- `ModelDiff`: 两模型结构差异（全零即等价）
- `ModelGraph`: 内存架构图（唯一构建点产物；`neighborhood()` 保留但不再喂对外邻域，仅作 `edit` 报错文案来源）
- `ModelWrite`: 待落盘产物（绝对路径 + 全文 + 写后内容哈希）
- `ModuleRef`: 一条透传目标的三项事实
- `NamedExport`: 一条具名 re-export
- `Neighborhood`: 1-hop 邻域三项（出边 / 入边 / 直接子元素；保留）
- `NodeMark`: 节点标记二值（`none` / `unfulfilled`）
- `OpReexport`: op reexport 的目标（目标元素 FQN + 目标 op 名）
- `Owner`: 归属结果二值（`Element` / `None`）
- `OwnerIndex`: 归属索引（构建一次复用）
- `ParseOutcome`: 解析产物（模型 + 诊断）
- `Position`: 类型出现位置三值（`Param` / `Return` / `Field`）
- `Relation`: 单条关系（`from -> to`，含 `description` 可空）
- `RelationSpec`: 内联出边的唯一入参形态
- `RelationTally`: 内联出边四态计数
- `Reorder`: 一次写回顺带搬迁的块回报
- `RustError`: Rust 清单面错误二态（`Syntax` / `Invalid`）
- `RustResolver`: Rust specifier 解析器
- `ScanInput`: 扫描入参（观察根 + 白名单 + 配置排除 + 取消标志 + 元素表）
- `ScanOutcome`: 扫描产出（事实面）
- `SearchOutcome`: 检索结果（元素 FQN 清单 + 资产路径串）
- `SearchScope`: 检索范围三值（`elements` / `doc` / `all`）
- `SourceParser`: 单文件解析契约（关联函数，无接收者）
- `SourceSpan`: 源文本字节区间（进程内，不进线面）
- `StarExport`: 一条通配 re-export
- `SymbolFace`: 符号在目标语言模块里的含义面三值（`Type` / `Value` / `Both`）
- `TomlParser`: TOML 源解析器
- `TsResolver`: TS / JS specifier 解析器
- `TypeDecl`: 一个顶层 class / interface 声明的继承元数据
- `Visibility`: 可见性四值（`External` / `CrateOnly` / `Unused` / `TestOnly`）
- `WriteAction`: 写面动作二值（`Upsert` / `Delete`）
- `WriteCounts`: 元素 / 关系计数
- `WriteOutcome`: 计划层产物（待落盘三元组 + 反馈面）

**本次变更的模块内面（`design.md` 公共 API 表本组行 + 类型定义表模块内类型 + 修改文件表 + C1–C8 / C12 / C14）**

- 模块内面 · `subtree_slice<'a>(model: &'a Model, fqn: &str) -> SubtreeSlice<'a>`（新增 `pub(crate)`）：`T(fqn) = { fqn } ∪ { e.fqn | e.fqn.startsWith(fqn + ".") }`（严格 FQN 前缀，非「去掉点号前缀」）；`tree` = T（FQN 字典序）；`members` = T ∪ 跨界端点（`incoming.from` / `outgoing.to`，去重 FQN 字典序）；三桶只收 `from ∈ T ∨ to ∈ T` 的 `Model.relations`：`internal`（两端皆在 T）/ `incoming`（T 外 → T 内）/ `outgoing`（T 内 → T 外），每桶按 `(from, to)` 字典序；借用 `&'a str` / `&'a Relation`，零克隆边本体
- 模块内面 · `subtree_rollup(model: &Model, fqn: &str) -> SubtreeRollup`（新增 `pub(crate)`）：调 `subtree_slice`；`outgoing` 按 `relation.to` 归组、`incoming` 按 `relation.from` 归组，组序按 `target` 字典序；组内 `apis` / `types` = 贡献子边并集（去重 + 字典序）；`edges` = 贡献叶子边 `RollupEdge { from, to }`（组内 `(from, to)` 唯一 + `(from, to)` 序）；`description` = 每条贡献子边按模型 `(from, to)` 序拼 `[<实际from> -> <实际to>]\n <desc>\n`（`desc = None` 时只拼头行 `[<实际from> -> <实际to>]\n`，单边组同样带头行）
- 模块内面 · `module_detail(root: &Path, fqn: &str) -> Result<ArchiModuleDetail, String>`（修改，签名不变）：变薄包装 `load` → 诊断前置 → `module_detail_from`；`dependsOn` / `dependedBy` 从 `subtree_rollup` 裁剪投影（只 `{target, description}` / `{source, description}`，零重算）；`children` 仍直接子元素；`assets.topology.out/in` 读组数；错误文案逐字不变
- 模块内面 · `module_detail_from(root: &Path, loaded: &Loaded, fqn: &str) -> Result<ArchiModuleDetail, String>`（新增 `pub(crate)`）：两入口共用同一 `load` 的单点投影；只做裁剪型投影（零重算、零排序、零拼接、零补默认值）
- 模块内面 · `module_page(root: &Path, fqn: &str) -> Result<ArchiModulePage, String>`（新增 `pub fn`，不入 `properties` op，Q4）：一次 `load` → 诊断非空即 `Err`（与 `module_detail` 同口径）→ `module_detail_from` → `slice`（`elements` = `members` 的 `to_element` 投影，FQN 字典序；`relations` = 三桶合并后按 `(from, to)` 序的 `ArchiRelation` 投影）与 `rollup`（`subtree_rollup` 投影，字段逐项克隆）；响应无 `counts` / 无 `truncated`；元素不存在 / 结构诊断错误面与 `module_detail` 一致
- 模块内面 · `topology_asset(element: &Element, rollup: &SubtreeRollup) -> ArchiTopologyAsset`（私有，修改）：`out = rollup.outgoing.len()`、`in = rollup.incoming.len()`（`u64` 组数）；`file` / `line` 逐字不变；零额外读盘
- 模块内面 · `relation_detail` / `ArchiRelationDetail` 删除：删 `relation::relation_detail` 函数与 `ArchiRelationDetail` import、模块头「详情面」段；`lib.rs` 出口 `pub use relation::{edge_facts, relation_detail};` → `pub use relation::edge_facts;`；`dto::ArchiRelationDetail` 结构体删除；schema `$defs` / `properties` 零 `ArchiRelationDetail`；`edge_facts` / `facts_at` 本体零改动并供 `archi_trace(edge)` 与漂移对账复用
- 模块内面 · `lib.rs` 根出口面：`pub use dto::{…}` 增 `ArchiModulePage`（`ArchiRollupGroup` 不进根导出）；其余出口逐字不动；类型只经 `api_gen` glob 出线
- 模块内面 · `api/naming.rs` / `drift/mod.rs` 两消费面措辞：`companion_map` / `api_buckets` doc 的「`archi_relation` 详情 / `relation::relation_detail`」改「漂移对账与 `archi_trace(edge)` 的 `edge_facts`」；函数签名 / 判据代码 / `severity` 零改动
- 模块内面 · `drift/mod.rs` 的 `declared_names` doc（C14 回溯修补 · 第二轮）：按现状口径重写——并集单点 = `apis ∪ types`（`apis` 在前、`types` 在后，各自原文序）、**零生产调用点**（漂移对账与 `archi_trace(edge)` 的 `edge_facts` 两消费面都走严格种类装配 `edge_used_for` + `api_buckets_by_kind`，`archi_relation` / `relation_detail` 退役后无并集求差面）、`#[allow(dead_code)]` 保留为并集单一定义点、跨清单同名在解析期已拒收；删「两消费面共用本函数」与「事实面 kind-blind……属后续轮」两段自相矛盾表述；函数签名 / 函数体 / `#[allow(dead_code)]` 与 `api_buckets` doc 零改动
- 模块内面 · 类型定义：`SubtreeSlice<'a>`（`tree` / `members` / `internal` / `incoming` / `outgoing`）、`SubtreeRollup`（`outgoing` / `incoming`）、`RollupGroup`（`target` / `description` / `apis` / `types` / `edges`）、`RollupEdge`（`from` / `to`）——crate 内面、零 serde、不进 schema；`ArchiModuleSlice` / `ArchiModuleRollup` / `ArchiRollupEdge`——`ArchiModulePage` / `ArchiRollupGroup` 的内联容器结构（`#[specta(inline)]`），**非具名 DTO**，不进 `DTO_TYPES` / `$defs`
- 模块内面 · 契约资产同源（C6 / C12 / C14，`### 无归属` 的 `Backend.Core.Archi` 契约资产 `Archi.schema.json` / `Archi.md` 由本章核对；`models/Desktop/Views/Architecture.md`（C13）属 `Desktop.Views.Architecture` 的 `components/architecture-panel.tsx` 章读盘核对）：`Archi.schema.json` `$defs` 157（删 `ArchiRelationDetail`、增 `ArchiModulePage` / `ArchiRollupGroup`）与 `properties` 45 键不变；`ResolveNeighbors` / `ResolveNeighbor` / `ResolveElement.neighbors` / `resolve` op / `ArchiTopologyAsset` / `ArchiDependsOn` / `ArchiDependedBy` / `ArchiModuleDetail` / `ArchiModulePage` / `ArchiRollupGroup` description 改 rollup 语义；`Archi.md` 面地图三行（坐标 rollup / 图补原语 / 关系事实 `edge_facts`）零「一跳邻居」残留 + C14「名字级两桶」不变量按严格种类对账现状改口（零 `declared_names` 提及、零「两桶与 drift 共用 `declared_names` / 求差入参是 `apis ∪ types`」旧表述、含 `edge_used_for` + `api_buckets_by_kind` 严格种类装配表述、`declared ∖ used` 文案按来源清单分组）；`lib.i.rs` 由 `archi_contract(generate)` 重生（声明副本含新类型、零旧类型；不手改）
- 模块内面 · 措辞改口（AC-7）：`resolve.rs` 模块头两处「一跳邻居」/ `MAX_NEIGHBORS` doc / `resolve_element` doc 改汇总组语义；`MAX_NEIGHBORS = 20` 值不变；`resolve.rs` 模块头与 `MAX_NEIGHBORS` doc 不再出现「一跳邻居」

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `is_identifier()` | 回归 | 接口面描述所述行为复跑：ASCII 标识符判据（合法 / 空串 / 数字开头 / 连字符 / 非 ASCII / 超长串）与 `$ref` 末段名复用 | 回归 |
| `is_fqn()` | 回归 | 接口面描述所述行为复跑：非空 / 无路径分隔符 / 无盘符前缀 / 无空段；空串与 `.` 分隔边界 | 回归 |
| `resolve()` | 修改 | `neighbors` 走 `subtree_rollup`：21 个外部对端各贡献一组 ⇒ `dependsOn` 恰 20 组 + `truncated = true`（`hub_dir` 夹具重写为「Hub 指向 21 个外部对端」）；一条组由 3 条子边贡献只计 1 组；直接子元素关系为 `internal` 不计组；组 `description` 为拼接串；`children` 仍直接子元素；同元素 `archi_detail.dependsOn` / `archi_module.rollup.outgoing` 逐组同源；`MAX_NEIGHBORS = 20` 值不变；其余读数（归属 / 区域 / 资产 / 缺口 / 空模型 / 上限截断）回归 | 修改 |
| `edge_facts()` | 回归 | 接口面描述所述行为复跑：模型声明可空、两桶求差、命中点、`nameBlind`、取样面大小；未声明元素对可查；与 `trace_edge` 同源（`relation_detail` 退场后仍由 `edge_facts` 承接） | 回归 |
| `trace_expand()` | 回归 | 接口面描述所述行为复跑：BFS 层序 / 同层 FQN 序 / 边按端点序、`frontier`、节点 ≤ 120 / 边 ≤ 240 截断与 `counts` 真值 | 回归 |
| `trace_path()` | 回归 | 接口面描述所述行为复跑：无链回 `found = false` 非错、多解确定性、起点 / 终点缺席拒绝 | 回归 |
| `trace_subtree()` | 修改 | `subtree` 走 `subtree_slice`：`nodes` 取 `slice.tree` 前 120、三桶各取前 240、`truncated` 口径不变、`counts` = 三桶长（真值）；与 IPC `slice` 同一实现；根元素不存在拒绝；`Backend.Core` 子树（internal / incoming / outgoing 计数）与层级容器聚合回归 | 修改 |
| `trace_edge()` | 修改 | 接口面描述所述行为复跑：与 `edge_facts` 同一份对账；声明缺席 `declared = null`；起点不存在才拒绝；`trace_test.rs` 对 `relation_detail` 的引用删除 / 改走 `edge_facts` | 修改 |
| `load_config()` | 回归 | 接口面描述所述行为复跑：空配置 / 两级锚点二选一 / `checks` 必填与 arity / `reason` 非空 / 未知键与 `pathRules` 拒收 | 回归 |
| `ResolveInput` / `ResolveReport` / `ResolveModel` / `ResolveCoverage` / `ResolveMatch` | 回归 | 接口面描述所述行为复跑：七键恒在场、覆盖读数与逐条对拍、`matches` 八字段、`via` 三态、空模型 / 上限截断 | 回归 |
| `ResolveElement` / `ResolveEntry` / `ResolveAssets` / `ResolveAsset` / `ResolveAssetFiles` / `ResolveAssetFile` / `ResolveGaps` | 回归 | 接口面描述所述行为复跑：十三字段、入口三态互斥、`assets.applicable` 与三段 `present`、资产落点四类、缺口六类事实数组 | 回归 |
| `ResolveNeighbors` / `ResolveNeighbor` | 修改 | 形状不变（`dependsOn` / `dependedBy` / `truncated`；`target` / `description` 可空）；语义改 rollup：组序按对端 FQN、`description` 拼接串（单边组带头行 / 多边按 `(from,to)` 序 / `desc` 缺省头行仍在）、`truncated` 按组数；`MAX_NEIGHBORS` 切组数 | 修改 |
| `ResolveRegion` / `RegionEntry` / `RegionPartial` | 回归 | 接口面描述所述行为复跑：区域四类、`containing` 与 `matches` 分离、`partial` 两清单、`region.truncated` | 回归 |
| `ExpandRequest` / `PathRequest` / `SubtreeRequest` / `EdgeRequest` | 回归 | 接口面描述所述行为复跑：四类入参键形与必填面、非法值拒绝 | 回归 |
| `TraceNode` / `TopologyEdge` / `FrontierNode` / `TraceCounts` | 回归 | 接口面描述所述行为复跑：节点带 `kind` / `summary` / `path`、边带 `apis` / `types`、`frontier` 出入度数（键 `in`）、计数位与数组长度对拍（截断时真值） | 回归 |
| `ExpandReport` / `PathReport` / `SubtreeEdges` / `SubtreeCounts` / `SubtreeReport` / `EdgeReport` | 回归 | 接口面描述所述行为复跑：报告键形与确定性、`SubtreeCounts` 真值、`EdgeReport` 两桶与 `scannedFiles` | 回归 |
| `TraceOccurrence` / `PairFacts` / `PairDeclared` | 回归 | 接口面描述所述行为复跑：命中点排序与 `file` / `line` / `specifier` / `typeOnly`、`PairFacts` 与 `edge_facts` 同源、`PairDeclared` 声明面 | 回归 |
| `TraceDirection` | 回归 | 接口面描述所述行为复跑：三值封闭、`trace_path` 只收 `in` / `out`、词外值拒绝 | 回归 |
| `ArchiDriftKind` | 回归 | 接口面描述所述行为复跑：十值封闭、`as_str` 与 serde 线形 camelCase 往返、`ALL.len() == 10`（AC-8） | 回归 |
| `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` / `Ancestor` | 回归 | 接口面描述所述行为复跑：两键配置、豁免条目锚点二选一、抑制条目锚点形态、继承边元数据 | 回归 |
| `ArchiCheckStatus` / `ArchiDriftEntry` / `ArchiDriftModel` / `ArchiDriftOccurrence` / `ArchiDriftReport` | 回归 | 接口面描述所述行为复跑：五值封闭、条目 / 模型 / 命中点 / 报告形状与往返 | 回归 |
| `ArchiDiagnostic` / `ArchiDiagnosticKind` | 回归 | 接口面描述所述行为复跑：结构诊断十一值（不新增 `DependsOnDescendant`）、位置未知 `line = 0` | 回归 |
| `ArchiApiCheck` / `ArchiApiFinding` / `ArchiApiFindingKind` / `ArchiApiMeta` / `ArchiApiRef` / `ArchiApiWriteOutcome` | 回归 | 接口面描述所述行为复跑：十一值封闭、条目与载元形状、`ArchiApiRef` 四字段、写盘结果两列 | 回归 |
| `ApiCheckInput` / `ApiError` / `ApiFindingSeverity` / `ApiMeta` / `ApiParam` / `ApiSnapshot` / `ApiStatus` / `ApiSymbol` / `ApiSymbolKind` / `ApiType` | 回归 | 接口面描述所述行为复跑：接口域词表（`ApiError` 四值 / `ApiFindingSeverity` 二值 / `ApiStatus` 二值 / `ApiSymbolKind` 四值 / `ApiType` 十一支）与形状 | 回归 |
| `ArchiAssetSet` / `ArchiDocAsset` / `ArchiInterfaceAsset` / `ArchiReexportAlias` / `ArchiTopologyAsset` | 修改 | 资产三段各自 `present`、接口键名摘要与 `reexportedAs`、文档段名体量零正文、`ArchiTopologyAsset.out/in` 改读汇总组数（`Backend.Core` 式 0/0 → 0/7 合成语料） | 修改 |
| `ArchiChangeSummary` / `ArchiExcludedFile` / `ArchiFileEntry` / `ArchiFileTree` / `ArchiUnresolvedFile` | 回归 | 接口面描述所述行为复跑：diff 摘要、文件树条目七字段 / 扁平字节序、排除与不可判定留痕 | 回归 |
| `ArchiElement` / `ArchiElementBrief` | 回归 | 接口面描述所述行为复跑：元素十一字段（`doc` / `api` / `entry` / `mark` / `metadata` 显式空值）、薄条目五字段 | 回归 |
| `ArchiGraph` / `ArchiRelation` | 回归 | 接口面描述所述行为复跑：停摆态零图数据、关系七字段（`apis` / `types` 不省略）、`slice.relations` 复用同一投影 | 回归 |
| `ArchiMatchedElement` / `ArchiResolvedEntry` / `ArchiScanReport` / `ArchiSearchResult` | 回归 | 接口面描述所述行为复跑：归属聚合、入口三字段、扫描留痕、检索结果形状 | 回归 |
| `ArchiDependsOn` / `ArchiDependedBy` / `ArchiModuleDetail` | 修改 | 形态不变（`dependsOn` 条目两键 `target` / `description`、`dependedBy` 两键 `source` / `description`、零 `apis` / `types` / `edges`）；取值来自 `subtree_rollup`（拼接 `description`）；`ArchiModuleDetail` 十字段零变化；`assets.topology.out/in` = 组数；`children` 仍直接子元素；`description` 可空形态保留（本期恒非空串） | 修改 |
| `ArchiModulePage` / `ArchiRollupGroup` | 新增 | `ArchiModulePage` 顶键恰 `detail` / `slice` / `rollup`（嵌套不平铺），`slice` 含 `elements` / `relations`，`rollup` 含 `outgoing` / `incoming`；响应零 `counts` / 零 `truncated`；`ArchiRollupGroup` 五键 + `edges` 项内联 `{from,to}`；`apis` / `types` 并集去重字典序、`edges` `(from,to)` 唯一有序；schema `$defs` / `properties` 在场、`lib.i.rs` 声明副本同形；同输入两次序列化逐字节相等 | 新增 |
| `Contract` / `ContractOp` / `OpReexport` / `BootstrapDrafts` / `EmitTarget` / `ModuleRef` / `GeneratedFile` / `GeneratedKind` | 回归 | 接口面描述所述行为复跑：契约投影 / op 签名 / op reexport / 起草两段 / 渲染目标 / 透传三项 / 应生成物与种类 | 回归 |
| `ArtifactDiff` / `ArtifactWriter` | 回归 | 接口面描述所述行为复跑：三类差异、写盘端口纯类型（进程内零写盘） | 回归 |
| `ExportKind` / `ExportSurface` / `NamedExport` / `StarExport` / `Position` / `SymbolFace` / `TypeDecl` / `Visibility` | 回归 | 接口面描述所述行为复跑：导出面 / 具名与通配 re-export / 位置三值 / 符号面三值 / 继承元数据 / 可见性四值 | 回归 |
| `Language` / `SourceParser` / `TomlParser` / `RustResolver` / `TsResolver` / `ImportBinding` / `ImportFact` / `ParseOutcome` / `SourceSpan` / `RustError` | 回归 | 接口面描述所述行为复跑：语言三值、解析器契约、import 事实、解析产物、源区间、清单错误二态 | 回归 |
| `ScanInput` / `ScanOutcome` / `SearchScope` / `SearchOutcome` | 回归 | 接口面描述所述行为复跑：扫描入参 / 产出、检索范围三值与检索结果 | 回归 |
| `Model` / `ModelDiff` / `ModelGraph` / `Neighborhood` / `Element` / `Relation` / `Diagnostic` / `DependencyEdge` | 回归 | 接口面描述所述行为复跑：模型聚合、diff、`ModelGraph` 单点构建与 `neighborhood()` 保留（仅 `edit` 报错文案来源，不再喂对外邻域）、元素 / 关系 / 诊断 / 依赖事实 | 回归 |
| `DeleteSet` / `ElementSpec` / `RelationSpec` / `RelationTally` / `EditError` / `EditErrorKind` / `EditWarning` / `Reorder` / `WriteAction` / `WriteCounts` / `WriteOutcome` / `ModelWrite` / `ElementFacts` / `ExcludeSet` / `Owner` / `OwnerIndex` | 回归 | 接口面描述所述行为复跑：写入规格 / 删除集 / 错误面 / 告警 / 搬迁回报 / 写动作 / 计数 / 计划产物 / 元素事实 / 排除矩阵 / 归属二值 / 归属索引 | 回归 |
| `CommonRule` / `ConfigError` / `CheckError` / `CheckInput` | 回归 | 接口面描述所述行为复跑：跨语言规则、配置错误二态、判定域错误四值、判定入参 | 回归 |
| `EdgeMark` / `NodeMark` / `FileTreeMark` / `FileEntryKind` / `ElementKind` / `EntryAbsence` / `EntryForm` / `EntryProblem` / `EntryState` / `FixScope` / `FixTarget` | 回归 | 接口面描述所述行为复跑：`EdgeMark` 四值零变化、`NodeMark` 二值、`FileTreeMark` 四值优先级、文件条目二值、元素种类三值、入口缺席 / 形态 / 问题 / 状态词表、处置对象九值与落点二值 | 回归 |
| `subtree_slice` | 新增 | T = focus ∪ `fqn.` 前缀后代（`A.B` 不命中 `A.BC` / `A`）；`tree` 与 `members` 去重 FQN 字典序；三桶只收触及 T 的叶子边、各按 `(from,to)` 字典序；空模型 / 叶焦点 / 单元素边界；同一输入两次调用逐字节相等；源码自证全仓仅此一份成员判定 / 分桶实现 | 新增 |
| `subtree_rollup` | 新增 | `outgoing` 按 `to` / `incoming` 按 `from` 归组、组序按 `target` 字典序；组内 `apis` / `types` 并集去重字典序（重复名合并）；`edges` 组内唯一且按 `(from,to)` 序；`description` 单边组与多边组统一 `[<实际from> -> <实际to>]\n <desc>\n` 前缀、多边按模型 `(from,to)` 序、`desc = None` 时头行仍在且无正文行；`incoming` / `outgoing` 空数组；同一输入两次调用逐字节相等；源码自证无第二套分组 / 拼接 | 新增 |
| `module_detail` | 修改 | 变薄包装委托 `module_detail_from`（签名与错误文案逐字不变）；`dependsOn` / `dependedBy` 从 `subtree_rollup` 投影为两键形态（零 `apis` / `types` / `edges`）；`description` 拼接串；`children` 仍直接子元素；`assets.topology.out/in` = 组数；`doc` / `api` / `resolvedEntry` / `fileHash` / `assets` 其余段 / `reading` 逐项回归；缺席与结构错两臂、边界形态回归 | 修改 |
| `module_detail_from` | 新增 | 以已 `load` 的 `Loaded` 直接投影，零二次 `load`；两入口（`module_detail` / `module_page`）对同一元素产出同一 `ArchiModuleDetail`；只裁剪不重算（`dependsOn` / `dependedBy` 与 `rollup` 同目标同 `description`）；诊断前置后的错误面与 `module_detail` 一致 | 新增 |
| `module_page` | 新增 | `load` 一次后 `detail` / `slice` / `rollup` 三段同源；`slice.elements` = `members` 投影（FQN 序，含跨界端点）、`slice.relations` = 三桶合并按 `(from,to)` 序；`rollup` 与 `subtree_rollup` 同形；零 `counts` / 零 `truncated`；元素不存在 / 结构诊断错误面与 `module_detail` 逐字一致；空模型 / 叶子 / 无跨界边边界；连续两次调用逐字节相等 | 新增 |
| `topology_asset` | 修改 | `out` / `in` 改读 `rollup.outgoing.len()` / `incoming.len()`（组数）：`composite` 容器式直接边为 0 仍出非 0 组数（合成 0/0 → 0/7 语料）；`file` / `line` 逐字不变；零额外读盘 | 修改 |
| `relation_detail` / `ArchiRelationDetail` 删除 | 回归 | 源码零命中：`relation.rs` / `dto.rs` / `lib.rs` 无 `relation_detail` / `ArchiRelationDetail`；`lib.rs` 出口仅 `edge_facts`；schema `$defs` / `properties` 无 `ArchiRelationDetail`；`dto_test.rs` 的 `ArchiRelationDetail` 字段集用例删除；`relation_test.rs` 的 `relation_detail` 用例删除、`edge_facts` 用例保留；`edge_facts` 仍供 `trace_edge` 与漂移对账 | 修改 |
| `lib.rs` 根出口面 | 修改 | `pub use relation::{edge_facts, relation_detail};` → `pub use relation::edge_facts;`（逐字一行）；`pub use dto::{…}` 含 `ArchiModulePage`、不含 `ArchiRollupGroup`；`pub use api_gen::*;` 与 `#[path = "lib.i.rs"]` 在案；其余出口逐字不动 | 修改 |
| `api/naming.rs` / `drift/mod.rs` 两消费面措辞（含 C14 `declared_names` doc） | 修改 | 源码自证（剔除注释起首行后）：旧措辞（「`archi_relation` 详情」/ `relation::relation_detail`）零命中；`companion_map` / `api_buckets` doc 含「漂移对账与 `archi_trace(edge)` 的 `edge_facts`」；`declared_names` doc 为单一现状口径——含「零生产调用点」/ `edge_used_for` + `api_buckets_by_kind` 严格种类装配 / `#[allow(dead_code)]` 保留 / 并集单点 `apis ∪ types`，且「两消费面……共用本函数」与「事实面 kind-blind……属后续轮」两段零命中；`declared_names` 函数签名 / 函数体与 `#[allow(dead_code)]` 逐字不动；判据代码零改动（既有 `api_buckets` / `api_buckets_by_kind` / `edge_used_for` 测试复跑） | 修改 |
| `drift/mod_test.rs` / `edit/mod_test.rs` 注释措辞随动 | 修改 | `drift/mod_test.rs` 两处注释与 `edit/mod_test.rs` 一处注释的「`relation::relation_detail`」改「`archi_trace(edge)` 的 `edge_facts`」（夹具注释缩进随动）；断言与夹具零改动，既有测试原样复跑 | 修改 |
| 契约资产同源（`Archi.schema.json` / `Archi.md` / `lib.i.rs`，含 C14 不变量） | 修改 | 读盘断言：`$defs` 157 项（156 → 157；删 `ArchiRelationDetail`、增 `ArchiModulePage` / `ArchiRollupGroup`）、`properties` 45 键不变（9 op + 36 类型导出）；`ArchiModulePage` 在 `$defs` + `properties`、`ArchiRollupGroup` 只在 `$defs`；新类型 description 与 `design.md` 同文；schema / `Archi.md` 面地图 / `resolve.rs` 零「一跳邻居」残留；`Archi.md` 不变量「名字级两桶」段按严格种类对账现状（`edge_used_for` / `api_buckets_by_kind` / 四桶 / 两消费面同一装配）且全文零 `declared_names` 提及、零「两桶与 drift 共用」旧表述；`lib.i.rs` 声明副本含新类型、零 `ArchiRelationDetail`、非手改（生成物只在观察面读） | 修改 |
| `SubtreeSlice` / `SubtreeRollup` / `RollupGroup` / `RollupEdge` / 内联容器 | 新增 | 类型字段面与 `design.md` 类型定义表一致（`tree` / `members` / 三桶；`outgoing` / `incoming`；`target` / `description` / `apis` / `types` / `edges`；`from` / `to`）；`ArchiModuleSlice` / `ArchiModuleRollup` / `ArchiRollupEdge` 为 `#[specta(inline)]` 内联容器、不进 `DTO_TYPES` / `$defs`、线格式 camelCase 键形显式在场 | 新增 |
| `resolve.rs` / `MAX_NEIGHBORS` doc 措辞 | 修改 | 源码自证：模块头两处「一跳邻居」、`MAX_NEIGHBORS` doc、`resolve_element` doc 改汇总组语义且旧措辞零命中；`MAX_NEIGHBORS = 20` 值与既有上限测试回归 | 修改 |
| 判据词汇回归（AC-8） | 回归 | `ArchiDriftKind` 十值（`ALL.len() == 10`）、`ArchiApiFindingKind` 十一值（`ALL.len() == 11`）、`EdgeMark` 四值、`DiagnosticKind` 十一值、`ArchiCheckStatus` 五值、`NodeMark` 二值 / `FileTreeMark` 四值、不新增 `DependsOnDescendant`；drift 规则既有断言复跑（`drift/report_test.rs` / `tests/vocabulary_test.rs`） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（进程内真实 `TempDir` + 真实模型 / 源码 / schema 文件） | 沿用 `TempDir::new(tag)` / `write_model` / `write` 夹具；`graph_test` 用内存 `Model` 直构；`dto_test` / `resolve_test` / `trace_test` / `relation_test` 真实读盘，零替身 | 全部行为用例 |
| 无 mock（`graph.rs` / `dto.rs` / `trace.rs` / `resolve.rs` 内部调用） | MUST NOT 用替身替换内部模块；`subtree_slice` / `subtree_rollup` / `module_detail_from` / `to_element` 真实组合（单点性是被测面的一部分） | 模块内面 / 契约面行 |
| 契约资产读盘 | `lib_test.rs` 以仓库相对路径真实读 `Archi.schema.json` / `Archi.md`（`fs::read_to_string`），不 mock 文件系统 | 契约同源 / 措辞行 |
| 源码自证 | `include_str!` 读 `lib.rs` / `relation.rs` / `resolve.rs` / `graph.rs` / `dto.rs` / `api/naming.rs` / `drift/mod.rs`（剔除 `//` 起首行后计数） | 单一实现 / 零命中 / 措辞行 |
| 零时钟 / 零网络 / 零子进程 | 本模块不引入进程边界依赖，既有离线约束保持 | 全部用例 |

---

### Backend.Shell -> packages/desktop/src-tauri/src/lib_test.rs / packages/desktop/src-tauri/src/commands/archi/mod_test.rs / packages/desktop/src-tauri/src/bindings/mod_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`commands/archi/mod.rs` / `commands/mod.rs` 为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）。本章标题即本批测试文件清单的唯一表达（3 份，全部既有：`lib_test.rs` 入口同级（`all_commands!` 条目数随动）；`commands/archi/mod_test.rs` 改 + 新；`bindings/mod_test.rs` 改 + 新）。

**测试面**：接口定义 `.dev-team/architecture/models/Backend/Shell.schema.json` 不在盘 ⇒ **无有效契约**；按过程 3/4b 测试面取 `design.md`「公共函数 / API」表本组 4 行（`commands::archi::archi_module` / `archi_module_inner` 修改、`archi_relation` / `archi_relation_inner` 删除）+ 修改文件表（`commands/archi/mod.rs`、`commands/mod.rs`、两份测试文件）+ `desktop-archi-model` 的「七命令在册且恰一个写面」「archi_module 返回页三段嵌套」「archi_relation 命令与详情类型退役」场景 + `desktop-ipc-type-bindings` 的「四处计数随动且持衡」「清单不同步即红」场景。**不 grep 源文件导出声明虚构条目**。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/lib_test.rs`（改） | `all_commands!` 登记面条目数 74 → 73（删 `archi_relation` 一行）行 + 入口五 `pub mod` / 尾锚 / 测试挂载行回归行 |
| `src/commands/archi/mod_test.rs`（改 + 新） | `archi_module` / `archi_module_inner` 返回 `ArchiModulePage` 行 + 错误面与 root 校验行 + 读命令零写盘 / offload 行 + `archi_relation` / `archi_relation_inner` 与旧用例删除行 + 模块头七命令 / 措辞行 |
| `src/bindings/mod_test.rs`（改 + 新） | 命令 / DTO 五份清单随动行（`COMMAND_NAMES` / `COMMAND_WRAPPERS` 67 → 66、`ARCHI_COMMANDS` 8 → 7、`DTO_TYPES` 121 → 122、`ARCHI_DTO_TYPES` 26 → 27；删 `ArchiRelationDetail`、按字典序增 `ArchiModulePage` / `ArchiRollupGroup`；插入位 / 首尾锚 / archi 段尾序；零命中退役项；两两持衡；不同步即红）+ 生成物断言段随动行（`archiRelation` / `ArchiRelationDetail` 段删、`ArchiModuleDetail` 十字段断言不动） |

#### 待测功能

- `commands::archi::archi_module(root: String, element: String) -> Result<ArchiModulePage, String>`（修改）：薄包装（root 校验 → 调 `archi::dto::module_page` → 错误映射逐字不变）；出参 `ArchiModulePage`（`detail` / `slice` / `rollup` 嵌套）；`archi_module_inner` 结果逐字段一致
- `commands::archi::archi_module_inner(root: &Path, element: &str) -> Result<ArchiModulePage, String>`（修改）：`check_root` → `dto::module_page`；root 非法四形态一律 `Err` 且不触达投影（校验前置、零装载）
- `commands::archi::archi_relation` / `archi_relation_inner`（删除）：命令函数与 `*_inner` 零命中；`commands/archi/mod.rs` 模块头八命令 → 七命令、删 `archi_relation` 段与「四条取数命令」清单随实重列；`commands/mod.rs` 的 `all_commands!` 删 `$crate::commands::archi::archi_relation,` 一行，其余命令逐字不动
- 命令面约束（`desktop-archi-model` 七命令契约）：读命令零写盘（除 `archi_api_generate` 外六条不触盘）；`archi_module` 与 `archi_detail` 同源（走同一 `dto` 投影）；`archi_module` 返回页三段嵌套、零 `counts` / 零 `truncated`
- 清单守卫（`bindings/mod_test.rs`，`desktop-ipc-type-bindings`）：`COMMAND_NAMES` / `COMMAND_WRAPPERS` 67 → 66（删 `archi_relation` / `archiRelation`，`read_file` 仍为尾条）；`ARCHI_COMMANDS`：`[(&str, &str); 8]` → `7`（删 `("archi_relation", "archiRelation")`，余七条零位移）；`DTO_TYPES` 121 → 122（删 `ArchiRelationDetail`，按字典序增 `ArchiModulePage` < `ArchiModuleDetail` 之后 > 与 `ArchiRollupGroup` < `ArchiRelation` 之后 >；首锚 `ActivePhase` / 尾锚 `FileCoverageView` 不变）；`ARCHI_DTO_TYPES` `[&str; 26]` → `27`；两两持衡；`all_commands!` archi 段期望 vec 八项 → 七项（尾部追加序断言同批）；生成物断言段删 `archi_relation` / `ArchiRelationDetail`；`ArchiModuleDetail` 十字段断言不动
- 生成物断言（`bindings/mod_test.rs` 既有）：`bindings.ts` / `bindings.zod.ts` 由权威导出生成、逐字节一致 / 幂等；`archiModule` 包装返回 `ArchiModulePage`、`archiRelation` 包装与 `ArchiRelationDetail` 类型零命中；本批只随动断言面（不手改生成物）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `archi_module` / `archi_module_inner` 返回 `ArchiModulePage` | 修改 | 既有 `module三形态` / `二命令与inner结果逐字段一致` 随 `ArchiModulePage` 重录：外层与 `_inner` 顶键恰 `detail` / `slice` / `rollup`（嵌套）；缺席元素 / 结构错 `Err` 文案逐字不变；`archi_module(String::new(), "App")` 等 root 非法 `Err`；读命令零写盘（快照字节零变化）；`archi_module` 与 `archi::dto::module_page` 结果逐字段一致 | 修改 |
| `archi_module` 错误面与校验前置 | 异常 | 既有 `八命令root校验四形态一律err` 改「七命令」：root 非法四形态（空串 / 非目录 / 缺模型 / 结构错）对 `archi_module` / `archi_module_inner` 均 `Err` 且零投影装载；`archi_relation` / `archi_relation_inner` 用例删除（符号已不存在） | 修改 |
| `archi_relation` / `archi_relation_inner` 删除零命中 | 修改 | `commands/archi/mod.rs` 源码自证：`archi_relation` / `archi_relation_inner` / 模块头「八命令」零命中、模块头七命令清单七名在位；`commands/mod.rs` 的 `all_commands!` 不再含 `commands::archi::archi_relation`（源码零命中 + 编译展开）；既有 `四条取数命令首次poll为pending` 改按七命令实况复跑 | 修改 |
| `lib.rs` 测试 `all_commands!` 条目数随动 | 修改 | `壳层入口出口面_五模块在位且all_commands末项为session_tool_surface` 中 `compact.len()` 74 → 73（删 `archi_relation` 一行；尾项仍 `session_tool_surface`、倒数第二项仍 `get_change_test_report`、`session_tool_surface` 恰一处） | 修改 |
| `bindings/mod_test.rs` 五份清单计数与持衡 | 修改 | `COMMAND_NAMES.len() == 66`、`COMMAND_WRAPPERS.len() == 66`、`ARCHI_COMMANDS.len() == 7`、`DTO_TYPES.len() == 122`、`ARCHI_DTO_TYPES.len() == 27`；`COMMAND_NAMES` 与 `COMMAND_WRAPPERS` 一一对应（同长、同序对位）；`archi_relation` / `archiRelation` / `ArchiRelationDetail` 在三份 / 四份清单零命中 | 修改 |
| `bindings/mod_test.rs` 清单插入位与首尾锚 | 边界 | `DTO_TYPES` 删 `ArchiRelationDetail` 后，`ArchiModulePage` 紧跟 `ArchiModuleDetail`、`ArchiRollupGroup` 紧跟 `ArchiRelation`（字典序）；首锚 `ActivePhase`、尾锚 `FileCoverageView` 逐字不变；`ARCHI_DTO_TYPES` 同增删；`ArchiRelationDetail` 不再位于 `ArchiRelation` 之后（既有对其余两项的相邻断言随动） | 修改 |
| `bindings/mod_test.rs` archi 段尾序与 `all_commands!` | 修改 | 尾部追加序断言：`all_commands!` archi 段期望 vec 由八项改七项（`archi_relation` 缺席、其余前缀零位移、`archi_module` 紧跟 `archi_graph`）；wrappers 映射删 `("archi_relation", "archiRelation")`；其余既有锚点不动 | 修改 |
| `bindings/mod_test.rs` 生成物断言段随动 | 修改 | 既有 `archiRelation` 三参数包装 / invoke 命令名 `archi_relation` / `ArchiRelationDetail` 类型段断言删；`ArchiModuleDetail` 十字段断言逐字不动；`archiModule` 包装返回 `ArchiModulePage` 断言（与生成物观察）；重导出幂等（两次导出逐字节一致）与篡改恢复回归 | 修改 |
| `bindings/mod_test.rs` 清单不同步即红 | 异常 | 只删命令登记面一行而不同步 `COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS`，或只换 DTO 而不同步两份 DTO 清单 ⇒ 守卫报红并点名缺失 / 多余条目（既有长度与逐名命中断言复跑） | 回归 |
| 模块头措辞七命令（AC-7） | 修改 | `commands/archi/mod.rs` 模块头 doc 源码自证：七命令名逐一在位、`archi_module` 段描述 `ArchiModulePage`（`detail` / `slice` / `rollup`），零 `archi_relation` 残留 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| Tauri 运行时（进程边界） | `commands/archi/mod_test.rs` 沿用 `App<tauri::test::MockRuntime>` 与真实 `TempDir` 根；命令包装 / `_inner` 真实调用；零业务替身 | 命令面行 |
| 无 mock（`commands/mod.rs` / `bindings/mod_test.rs` 清单守卫） | 直接读既有生成物与源码（`include_str!` / `fs::read_to_string`；`bindings/mod_test.rs` 既有 `FileLock` 保护，零替身） | 清单 / 生成物断言行 |
| 无 Store / 文件系统替身 | `TempDir` 真实模型与源码文件；`archi_module` 真实读盘 + 快照对比零写盘 | 全部行为用例 |
| 零时钟 / 零网络 / 零子进程 | 本模块不引入新进程边界；既有离线约束保持 | 全部用例 |

---

### Backend.Infra.AgentRuntime -> packages/desktop/src-tauri/crates/infra/agent/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`sdk/mount.rs` / `sdk/archi_tool.rs` 为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）。本章标题即本批测试文件清单的唯一表达（3 份，全部既有：`lib_test.rs` 入口同级回归锚；`sdk/archi_tool_test.rs` 改 + 新；`sdk/mount_test.rs` 回归锚（描述面））。

**测试面**：`AgentRuntime.schema.json` 在盘、可解析且非空（**9 op / 10 具名类型 = 19 条**；`properties` 19 键 = 9 op + 10 类型导出 `$ref`）＝ **有效契约**，本批零 diff，与 `design.md` 一致性核对**通过**（design 两表零本组行）。按过程 4b 测试面取 `archi_detail` 返回的接口面：**9 个操作与 10 个具名类型逐个映射为 `#### 待测功能` 条目（9 + 10 = 19 条）**，每条在 `#### 用例` 至少一行（回归口径：接口面描述所述行为）。本次变更的模块内面（`design.md` C8 + 修改文件表 + `desktop-archi-agent` 的 ADDED「archi_detail 邻域汇总语义（rollup）」与 MODIFIED「archi_resolve 只读工具的坐标契约」「archi_trace 只读工具的拓扑契约」场景）另起条目。**用例条件**取 `design.md`（C8、AC-2 / AC-3 / AC-7、修改文件表）与 `desktop-archi-agent` delta 的 `#### Scenario:`。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/lib_test.rs`（回归锚） | 组合根 / 查询面 / 门面再导出回归行（本批零公开签名改动） |
| `src/sdk/archi_tool_test.rs`（改 + 新） | 19 条契约面回归行 + `archi_detail` 汇总组投影 / 形态裁剪 / `description` 拼接串行 + `archi_resolve` neighbors 透传与组数截断行 + `archi_trace(edge)` 仍走 `edge_facts` 行 + 跨面同源对比行（`archi_module.rollup` 与 `archi_detail.dependsOn/dependedBy` 逐组同源；`archi_resolve.neighbors` 同源）+ 写工具 `archi_relation` 回归行 + 模块头措辞行 |
| `src/sdk/mount_test.rs`（回归锚） | 工具定义面回归行 + `archi_resolve` 描述改 rollup 语义 / `archi_detail` 描述不动 / 八名与参数 schema 逐字不变行 |

#### 待测功能

**契约面 · 操作（`AgentRuntime.schema.json` 的 9 个 `x-function` 键，按 schema 序）**

- `catalog()`: 模型目录读数——纯静态表、零 IO、零参数、零凭据；每次返回新构造的对象（不引共享缓存单例）
- `parse_model_spec()`: 模型名解析纯函数单点——末尾 `[1m]` 后缀 → 裸名 + 1M 窗长候选；其余方括号形态显式失败；无后缀 → 裸名 + null
- `compose_turn()`: 运行发起解析 + 装配（解析单点）——组装内核、runner 与 store 查询面，产出 `ComposedTurn`；解析缺省或 provider 缺件显式失败
- `tool_surface()`: 会话可用工具清单（只读投影）——按 provenance 装配注入面后投影成名字 / 描述 / 参数原文三项
- `write_atomic()`: 原子写回单点——同目录临时文件 + rename 覆盖，失败清临时文件；父目录缺失即失败且不代建目录
- `init_engine_log()`: 初始化引擎日志目录（进程一次，重复调用幂等保留首值）
- `append_engine_log()`: 追加一行引擎日志（未初始化或 IO 失败静默；unix 毫秒前缀）
- `install_engine_panic_hook()`: panic 钩子——panic 信息追加进引擎日志后链式调用既有默认 hook
- `session_query()`: 会话域查询面构造（core 查询契约的 store 实现单点）

**契约面 · 具名类型（`AgentRuntime.schema.json` 的 10 个 `$defs`，按 schema 序）**

- `ComposedTurn`: 组合根装配产物：内核 + 解析好的 runner + store 查询面 + 快照定型双面
- `CatalogModel`: 模型目录的单模型条目（完整模型原文 + 能力元数据 + 模型级 effort 覆盖）
- `CatalogProtocol`: 模型目录的单协议段（协议级 effort 建议值域 + 该协议常用模型条目）
- `ModelCatalog`: 两级模型目录根（`protocols` 非空、每条协议 `models` 非空）
- `EngineConfig`: 引擎门面连接配置字段面（协议 + 凭据 + 端点 + 双档模型）
- `ModelSpec`: 模型名解析产物（裸名 + 窗长候选）
- `ModelSpecError`: 模型名后缀非法（模型名原文 + 原因；结构上不含凭据）
- `EngineKind`: 引擎二值（`cli` 退役态·协议预留 / `sdk` 唯一活档；serde camelCase）
- `KernelWorkerPort`: worker 会话执行器（绑定组合 turn + run 事件出口）
- `EngineFacade`: 引擎门面（`runner_for` 唯一构造 match 点；`resume` 装载缝与 sdk 旁路载荷）

**本次变更的模块内面（`design.md` 公共 API 表本组零行 + 修改文件表 + C8 + delta 场景）**

- 模块内面 · `archi_detail` 工具执行体（`detail_payload` → `archi::dto::module_detail`）：`dependsOn` / `dependedBy` 形态不动（`{target, description}` / `{source, description}`），语义为整棵子树汇总组；`description` 为贡献子边拼接串（`[<实际from> -> <实际to>]\n <description>\n`，`desc` 缺省头行仍在）；条目零 `apis` / `types` / `edges`；执行体零分组 / 排序 / 拼接
- 模块内面 · `archi_resolve` 工具执行体（`resolve_payload` → `archi::resolve`）：`neighbors` 走同一 `subtree_rollup`（`dependsOn` / `dependedBy` 汇总组、`truncated` 按组数、`MAX_NEIGHBORS = 20` 切组数）；`children` 仍直接子元素
- 模块内面 · `archi_trace(edge)` 仍调 `archi::trace_edge` → `edge_facts`（`relation_detail` 引用移除）；写工具 `archi_relation`（工具名）零改动；`archi_detail` 描述不动；八名工具与参数 schema 逐字不变
- 模块内面 · `sdk/mount.rs` 描述面：`archi_resolve_definition` 描述与 `ARCHI_RESOLVE_TOOL` 常量 doc 的「一跳邻居」改邻居汇总组语义；`archi_detail_definition` 描述逐字不动
- 模块内面 · `sdk/archi_tool.rs` 模块头 doc：第 4 行「缺口 · 一跳」改汇总组语义；执行体零改动

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `catalog()` | 回归 | 接口面描述所述行为复跑：纯静态表、零 IO、零参数、每次新构造 | 回归 |
| `parse_model_spec()` | 回归 | 接口面描述所述行为复跑：`[1m]` 后缀解析 / 其余方括号形态显式失败 / 无后缀 null / 空串合法 | 回归 |
| `compose_turn()` | 回归 | 接口面描述所述行为复跑：解析缺省或 provider 缺件显式失败、`Cli` 实例拒收 | 回归 |
| `tool_surface()` | 回归 | 接口面描述所述行为复跑：工具清单按挂载清单序投影三项 | 回归 |
| `write_atomic()` | 回归 | 接口面描述所述行为复跑：同目录临时文件 + rename；父目录缺失即失败且不代建目录 | 回归 |
| `init_engine_log()` / `append_engine_log()` / `install_engine_panic_hook()` | 回归 | 接口面描述所述行为复跑：进程一次幂等 / 未初始化或 IO 失败静默 / panic 钩子链式调用默认 hook | 回归 |
| `session_query()` | 回归 | 接口面描述所述行为复跑：查询面构造单点 | 回归 |
| `ComposedTurn` / `CatalogModel` / `CatalogProtocol` / `ModelCatalog` | 回归 | 接口面描述所述行为复跑：四类形状与目录不变量 | 回归 |
| `EngineConfig` / `ModelSpec` / `ModelSpecError` | 回归 | 接口面描述所述行为复跑：连接必需字段、裸名 + 窗长候选、错误结构不含凭据 | 回归 |
| `EngineKind` / `KernelWorkerPort` / `EngineFacade` | 回归 | 接口面描述所述行为复跑：二值线形、端口形状、`runner_for` 唯一 match 点 | 回归 |
| `archi_detail` 汇总组投影与形态裁剪 | 修改 | 既有 `archi_detail指定元素返回邻接与声明位置` 随动：两条子边贡献入向组 ⇒ `dependedBy` 恰一条 `{source, description}`，`description` 逐字为按 `(from,to)` 序拼接串；`desc = None` 子边只出头行；条目键集恰两键（零 `apis` / `types` / `edges`）；同一响应连续两次调用逐字节相等；既有 `archi_detail` 响应 `doc` 单值 / `api` / `resolvedEntry` / `assets` 回归 | 修改 |
| `archi_resolve` neighbors 走 rollup | 修改 | `archi_resolve` 工具透传入参与响应（既有 `archi_resolve透传入参与校验` 复跑）；21 个外部对端 ⇒ `neighbors.dependsOn` 恰 20 组 + `truncated = true`；一条组由 3 条子边贡献只计 1 组；`description` 拼接串；直接子元素关系为 `internal` 不计组；`children` 仍直接子元素 | 修改 |
| 跨面同源对比（`archi_module.rollup` vs `archi_detail` vs `archi_resolve.neighbors`） | 新增 | 同一临时根 / 同一元素：agent 工具 `archi_detail` 的 `dependsOn` / `dependedBy` 与 `archi::dto::module_page(...).rollup` 的 `outgoing` / `incoming` 逐组相等（同目标、同 `description`）；`archi_resolve` 的 `neighbors.dependsOn` / `dependedBy` 与同源组一致（截断前）；三面均零第二份分组 / 拼接 | 新增 |
| `archi_trace(edge)` 与写工具 `archi_relation` 回归 | 回归 | `archi_trace(action = "edge")` 仍走 `edge_facts`（声明可空 / 两桶 / 命中点）；写工具 `archi_relation` upsert / delete 响应面与参数面零改动（既有锚复跑）；`archi_tool.rs` 零 `relation_detail` 引用 | 回归 |
| `mount.rs` 描述面改口与 `archi_detail` 描述不动 | 修改 | `mount_test.rs` 复跑：`archi_resolve` 定义描述与 `ARCHI_RESOLVE_TOOL` doc 无「一跳邻居」残留、含汇总组语义；`archi_detail` 定义描述逐字未动；八名工具与参数 schema / 参数键集逐字不变；`archi_tool_definition` 长度约束既有断言复跑 | 修改 |
| `archi_tool.rs` 模块头措辞 | 修改 | 源码自证：模块头第 4 行无「缺口 · 一跳」残留、改汇总组语义；执行体源码零改动（零分组 / 排序 / 拼接） | 修改 |
| `crate` 根导出面回归 | 回归 | `lib_test.rs` 既有组合根 / 查询面 / 门面再导出断言零改复跑（本批零公开签名改动） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实 `tempfile::TempDir` 根 + 真实 `archi::dto` / `archi::resolve` 投影） | `sdk/archi_tool_test.rs` 沿用既有 `healthy` / `write_model` / `write_file` 夹具，调工具执行体走真实读盘；不替身 `archi` 内部函数 | `archi_detail` / `archi_resolve` / `archi_trace` 行 |
| 无 mock（真实 `mount.rs` 注册表） | `mount_test.rs` 直接取 `ToolMount` 定义面与常量 doc；零替身 | 描述面行 |
| 零模型 / provider 替身 | 本批不触模型调用；既有离线约束保持 | 全部用例 |
| 零时钟 / 零网络 / 零子进程 | 本模块不引入新进程边界 | 全部用例 |

---

### packages/desktop/src/views/architecture/hooks/use-archi-module.ts -> packages/desktop/src/views/architecture/hooks/use-archi-module.test.ts

**粒度判定**：`Desktop.Views.Architecture` 的 `resolvedEntry.path = null`（`absence = "undeclared"`）⇒ **文件级（被迫降级）**，`MUST NOT` 出模块级章节；左侧写源文件路径，右侧为源同目录同主干测试文件（既有）。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约（`Views/Architecture.schema.json` 留白）⇒ 取 `design.md`「公共函数 / API」的 `useArchiModule` 一行 +「类型定义」的 `ArchiModuleState` 一行 + 修改文件表本行 + C9 / `desktop-archi-canvas`「零新增 invoke 与 archi_module 恰两次」场景。**查询锚**：`renderHook` 返回对象（`detail` / `slice` / `rollup` / `loading` / `error`）与 `invokeMock` 按命令名计数。

#### 待测功能

- `useArchiModule(root: string | null, fqn: string | null): ArchiModuleState`: 返回 `{ detail, slice, rollup, loading, error }`——三段同取自一次 `archiModule` 应答（`ArchiModulePage`）；无根 / 无选中 / 未回数时三段均为 `null`（不出现「三段中一段有新值一段旧值」）；`fqn` 或 `root` 变化即重取、同一 fqn 重渲不重复 invoke；`null` 发零 invoke；reject 收进 `error`、切到有效 fqn 后清空；新 fqn 未回时置空三段并保持 `loading`；丢弃被替换请求的迟到应答；触发条件与组合键零改动
- `ArchiModuleState`: `{ detail: ArchiModuleDetail | null, slice: ArchiModulePage['slice'] | null, rollup: ArchiModulePage['rollup'] | null, loading: boolean, error: string | null }`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `useArchiModule` 夹具换 `ArchiModulePage` 形态 | 修改 | 既有 `detailOf(fqn)` 夹具改 `ArchiModulePage`（`detail` + `slice: {elements, relations}` + `rollup: {outgoing, incoming}`）；`invokeMock` 的 `archi_module` 分支返回整页；既有 `resolveEntry` 透传 / `categories` 透传断言改经 `detail` 段复跑 | 修改 |
| `useArchiModule` 三段同源 | 新增 | `archi_module` 返回页面后 `result.current.detail` / `slice` / `rollup` 与页面三段逐字段相等；未回数 / `root = null` / `fqn = null` 时三段全 `null`；reject 时 `error` 非空、三段 `null`；切到有效 fqn 后 `error` 清空 | 新增 |
| `useArchiModule` 取数与竞态 | 回归 | 既有 `useArchiModule 取数` / `加载态与竞态` 全量复跑：`root` 与 `fqn` 在场发起恰一次 `archi_module`；同一 fqn 重渲零新增；fqn / root 变化重发；null 零 invoke；新 fqn 未回置空旧三段；迟到应答丢弃 | 回归 |
| `useArchiModule` 边界形态 | 边界 | 页面 `slice.elements` / `slice.relations` / `rollup.outgoing` / `rollup.incoming` 为空数组 / 超大数组（如 500 条）时不裁剪、原样透传；`detail` 字段含空数组与 `null` 显式键原样透传；hook 不补默认值 | 边界 |
| `ArchiModuleState` 类型面 | 修改 | `slice` / `rollup` 类型取 `ArchiModulePage['slice']` / `['rollup']`；`detail` 仍 `ArchiModuleDetail`；`loading` 布尔、`error` 字符串或 `null`（编译期断言 + 既有断言随动） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有 `vi.mock` + `vi.hoisted` `invokeMock`，按命令名分发：`archi_module` 返回 `ArchiModulePage` fixture；未预期命令 reject | 全部用例 |
| 无 React 子组件 / 无时钟 | `renderHook` + `act` / `waitFor`；不装配 fake timers | 全部用例 |
| 夹具构造器 | `pageOf(fqn)` / `detailOf(fqn)` 直构页面对象（含 `slice` / `rollup` 空与非空两态） | 全部用例 |

### packages/desktop/src/views/architecture/lib/drift-marks.ts -> packages/desktop/src/views/architecture/lib/drift-marks.test.ts

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**；左侧写源文件路径，右侧为源同目录同主干测试文件（既有）。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约 ⇒ 取 `design.md` 公共 API 的 `driftMarks` / `rollupGroupMark` 两行 + 修改文件表本行 + C9 + `desktop-archi-canvas`「漂移标记呈现契约」的「报告驱动标记（两段都读）且喂切片」「同键多条 suppressed 的叶级 reason 拼接」「组 mark 取最严重且按四值词表」「driftMarks 喂切片结果与喂整图逐边相等」场景。

#### 待测功能

- `driftMarks(report: ArchiDriftReport | null, graph: ArchiGraph): ArchiGraph`: 签名不变；只读 `errors[] ∪ warnings[]` 的 `unfulfilledDeclaration` → 边 `unfulfilled`；`suppressed[]` 成对锚点条目 → 边 `exempt`（不按 `kind` 过滤）；单元素锚点条目跳过；**同 `(from, to)` 多条 suppressed 由覆盖写改 `\n` 拼接**（按报告出现序）；入参可为切片构造的 `{ elements, relations, diagnostics: [] }`（键同叶子 `(from, to)`）；报告未提及的边保持 `none` / 既有 `crossKind` 不被覆写；不读 `observations`；不派生节点标记；不改写入参；畸形报告不抛错
- `rollupGroupMark(group: ArchiRollupGroup, relations: ArchiRelation[]): { mark: EdgeMark; reason: string | null }`: 组级聚合纯函数——组 `mark` = 各贡献子边（组 `edges` 命中的切片叶子边经 `driftMarks` 后的标记）中最严重者（经 `markSeverity` 单点）；组 `reason` = 有 `reason` 的贡献子边按 `(from, to)` 序 `[<from> -> <to>]\n <reason>\n` 拼接、无 reason 子边不占行、全无 reason 为 `null`；组内无命中关系 / `edges` 为空 ⇒ `none` / `null`
- `EdgeMark` 四值词表与严重度序协作：`unfulfilled > crossKind > exempt > none`（`crossKind` 当前无生产者仍参与比较）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `driftMarks` 喂切片与喂整图逐边相等 | 新增 | 同一报告分别喂 `{ elements: slice.elements, relations: slice.relations, diagnostics: [] }` 与同源整图 ⇒ 切片内每条边 `mark` / `reason` 逐字相等；切片外元素不出现在返回图；`slice.relations` 键同叶子 `(from,to)` | 新增 |
| `driftMarks` 同键多条 suppressed 叶级 reason 拼接 | 新增 | `suppressed[]` 对同一 `(from, to)` 两条成对条目（`kind` 分别 `undeclaredDependency` / `unusedDeclaration`，reason 各一）⇒ 该边只标一次 `exempt`，`reason` 逐字为 `<reason1>\n<reason2>`（报告出现序，不覆盖）；三条时三行拼接；空 reason 条目照常参与拼接（不擅自补文案） | 新增 |
| `driftMarks` 单元素锚点条目跳过 | 回归 | `suppressed[]` 只含单元素锚点（`element` 有值、`from` / `to` 为 `null`）⇒ 全部边 `none`、不崩溃 | 回归 |
| `driftMarks` 两段都读与节点标记不派生 | 回归 | `errors[]` 一条 + `warnings[]` 一条 `unfulfilledDeclaration` 分别标 `unfulfilled`；同一元素对两段都命中只标一条；节点 `mark` 原样透传 | 回归 |
| `driftMarks` 空报告 / 零漂移 / 畸形报告 | 回归 | `report = null` 原样返回入参图；`clean` / `skipped` / `noChanges` 全 `none`；报告指向不存在的边 / 元素不新增节点不抛错；空图 + 非空报告返回空图 | 回归 |
| `driftMarks` 既有 `crossKind` 保持与纯函数性 | 回归 | 既有 `crossKind` 标记不被覆写；不改写入参、两次调用深相等；规模面（1000 条观察 + 1000 条豁免 + 1000 条边）不爆时 | 回归 |
| `driftMarks` 源码自证（零 observations / 零节点标记 / 零旧措辞） | 回归 | 源码零 `observations` 引用；零 `FileTreeMark` 分支；`unfulfilled` doc 措辞为状态色（旧「灰虚线」零残留） | 回归 |
| `rollupGroupMark` 组 mark 取最严重 | 新增 | 组由三条子边贡献，切片经 `driftMarks` 后标记为 `none` / `exempt` / `unfulfilled` ⇒ `mark = unfulfilled`；`exempt` + `none` ⇒ `exempt`；`none` × N ⇒ `none`；含 `crossKind` 与 `exempt` ⇒ `crossKind`（四值全序） | 新增 |
| `rollupGroupMark` 组 reason 拼接格式与顺序 | 新增 | 贡献子边中 `exempt` 带 reason、`unfulfilled` 无 reason ⇒ `reason` 恰为 `[<from> -> <to>]\n <reason>\n`（无 reason 子边不占行）；多条带 reason 子边按 `(from, to)` 序拼接；顺序与 `relations` 入参数组顺序无关（按 `edges` / `(from,to)` 序） | 新增 |
| `rollupGroupMark` 边界：无 reason / 空组 / 未见关系 | 边界 | 组内子边全无 reason ⇒ `reason = null`（`edge` 中无 reason 不占行）；组 `edges` 为空 ⇒ `{ mark: 'none', reason: null }`；组 `edges` 指向不存在的叶子边 ⇒ 忽略、不抛错；`relations = []` ⇒ `none` / `null` | 边界 |
| `rollupGroupMark` 纯函数与确定性 | 边界 | 同一入参两次调用深相等；不改写入参；不改写传入 `relations` / `group` 对象 | 边界 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（纯函数 + 字面量报告 / 图对象） | 直接构造 `ArchiDriftReport` / `ArchiGraph` / `ArchiRollupGroup` 字面量并调用导出函数；零 fs、零 IPC | 全部行为用例 |
| 零 IPC 装置（反向锚） | 不装配 `vi.mock('@tauri-apps/api/core')`：若实现偷调命令，测试因 jsdom 无 Tauri 宿主直接失败 | 全部用例 |
| 源码自证读盘 | 既有 `readFileSync(resolve('src/views/architecture/lib/drift-marks.ts'))`（只读，不 mock 文件系统） | 源码自证行 |

### packages/desktop/src/views/architecture/lib/marks.ts -> packages/desktop/src/views/architecture/lib/marks.test.ts

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**；右侧为源同目录同主干测试文件（既有）。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约 ⇒ 取 `design.md` 公共 API 的 `markSeverity` 一行 + 修改文件表 `lib/marks.ts` 行 + C9 + `desktop-archi-canvas`「组 mark 取最严重且按四值词表」场景；`edgeVisual` / `granularityDash` 逐字不变作回归锚。`marks.test.ts` 实为零 diff（既有断言不涉及 `markSeverity`，不列 design 修改文件表）——本相位按测试面为 `markSeverity` 设计新增断言（测试相位新增用例），既有 `edgeVisual` / `granularityDash` 用例原样复跑。

#### 待测功能

- `markSeverity(mark: string): number`: 严重度序单点——`unfulfilled = 3 > crossKind = 2 > exempt = 1 > none = 0`；四值全定义（`crossKind` 当前无生产者也不得裁剪）；词汇外值与 `none` 同值（0）；入参按 `string` 收面（`EdgeMark` 是其子集）
- `edgeVisual(mark: string): EdgeVisual`: 标记 → 描边色四值映射（`none` 主色 / `unfulfilled` `var(--fail)` / `crossKind` `var(--warn)` / `exempt` `var(--muted-foreground)`）；词汇外退化为中性；只返回 `stroke`
- `granularityDash(relation: Pick<ArchiRelation, 'apis' | 'types'>): string | null`: 声明形态 → 虚线（纯 `types` 虚线 `'6 4'`，`apis` 非空或两者皆空实线 `null`）；只读两张清单不读 `mark`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `markSeverity` 四值全序 | 新增 | `markSeverity('unfulfilled') === 3`、`markSeverity('crossKind') === 2`、`markSeverity('exempt') === 1`、`markSeverity('none') === 0`；四值两两严格递减；`crossKind` 在序中（非 `undefined` / 非 0） | 新增 |
| `markSeverity` 词表外退化 | 边界 | 空串 / `'UNFULFILLED'` / `'unknown'` / `'none '` / emoji / 超长串（>1000）⇒ 均 0（与 `none` 同值，不抛错） | 边界 |
| `markSeverity` 纯函数与词表锚 | 边界 | 同一入参两次调用相等；不改写入参；源码含四值全定义（`crossKind` 零裁剪） | 边界 |
| `edgeVisual` 四值映射与词汇外退化 | 回归 | 既有 `边标记视觉映射（只出描边色）` 全量复跑：四值色值、`unfulfilled` 与 `exempt` 可分、词汇外与 `none` 同款、只返回 `stroke` | 回归 |
| `granularityDash` 声明形态 | 回归 | 既有 `声明形态线形映射` 全量复跑：`apis` / `types` 四组合、不读 `mark`、四值 × 四态纯函数 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（纯函数 + 字面量） | 直接调用 `markSeverity` / `edgeVisual` / `granularityDash`；零渲染、零 IPC、零 fs（源码自证用只读 `readFileSync` 时不 mock） | 全部用例 |
| 零环境垫片 | 不装配 jsdom 交互 / 无 fake timers | 全部用例 |

### packages/desktop/src/views/architecture/lib/surface-usage.ts -> packages/desktop/src/views/architecture/lib/surface-usage.test.ts / packages/desktop/src/views/architecture/lib/surface-items.test.ts

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**；右侧为源同目录同主干测试文件（既有）与同组 `surface-items.test.ts`（既有，design 修改文件表「`surfaceUsage` 夹具由 `ArchiRelation` 改 `ArchiRollupGroup` 汇总组」随动）。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约 ⇒ 取 `design.md` 公共 API 的 `surfaceUsage` 一行 + 修改文件表本行 + C9 + `desktop-archi-canvas` 的「surfaceUsage 组粒度」场景 +「入向反查按清单分表合并」「同一个名字被多个元素声明时按元素去重」场景。`callersOf` / `SurfaceUsage` 不变作回归锚。

#### 待测功能

- `surfaceUsage(incoming: ArchiRollupGroup[]): SurfaceUsage`: 入参即 `rollup.incoming` 汇总组（已按焦点入向切好；**不再收 `fqn`**，旧 `to === fqn` 过滤随入参收窄去掉）——每组 `target` 为声明者、组 `apis` / `types` 摊进两张表；组内已并集去重（同名在组内多条子边只计一次）；同一名字被多个 `target` 声明 ⇒ 声明者按元素去重 + 字典序；名字跨 `apis` / `types` 两张表不串表（各自记）；空数组 / 零组 ⇒ 两张空表；名字与 FQN 逐字精确匹配（不 trim / 不归一 / 大小写敏感）；纯函数确定性
- `callersOf(usage: SurfaceUsage, name: string): string[]`: 两张清单并集合并（同名跨 apis / types 取并集、同一声明者去重 + 字典序）；不变
- `SurfaceUsage`: 接口不变（`apis: Map<string, string[]>` / `types: Map<string, string[]>`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `surfaceUsage` 夹具换汇总组入参 | 修改 | 既有 `relation(...)` 夹具改 `group(target, { apis, types })` 形态（`ArchiRollupGroup`：含 `description` / `edges` 字段）；既有 `renderPanel` 侧 `incoming` 由组清单构造；入参 `incoming = []` ⇒ 两表空 | 修改 |
| `surface-items.test.ts` 夹具随动 | 修改 | `surfaceUsage` 夹具由 `ArchiRelation` 改 `ArchiRollupGroup` 汇总组；`surfaceGroups` 断言逐字不动、既有断言原样复跑 | 修改 |
| `surfaceUsage` 组粒度摊平 | 修改 | 两个汇总组：`{target: 'App.Core', apis: ['X'], types: []}` 与 `{target: 'App.Svc', apis: ['X'], types: []}` ⇒ `X` 的声明者为 `['App.Core', 'App.Svc']`（2 组）；同一组内 `apis` / `types` 已并集、同名只记一次（不按子边数计）；组 `target` 为声明者、`group.apis` 只进 `apis` 表、`group.types` 只进 `types` 表 | 修改 |
| `surfaceUsage` 两表互不充抵 | 回归 | 既有同名跨两张清单断言复跑：同名同时出现在组 `apis` 与另一组 `types` 时两表各自记（不并表、不补空数组）；`callersOf` 按名合并两表并集 | 回归 |
| `surfaceUsage` 声明者去重与字典序 | 回归 | 同一 `target` 多组出现（同源重复）⇒ 只记一次；声明者清单按 `localeCompare` 字典序（不保留输入序）；既有断言复跑 | 回归 |
| `surfaceUsage` 边界形态 | 边界 | `incoming = []` / 组 `apis` / `types` 全空 ⇒ 返回两张空 Map（零键、零抛错）；入参仅 `incoming`（无 `fqn` 形参、无 `to === fqn` 过滤：组 `target` 与任意焦点字符串不同也整组计入）；名字 / FQN 形态边界（空串 / 空白 / 超长 / 换行 / NUL / emoji / 大小写变体）逐字精确匹配零归一；组内重复名不抬数 | 边界 |
| `surfaceUsage` 规模面与确定性 | 回归 | 500 组（其中 200 组同名）完整清单不截断、零抛错；纯函数两次调用两表逐字相等；输入组换序后值清单不变（键序不作判据） | 回归 |
| `callersOf` / `SurfaceUsage` 不变 | 回归 | 既有 `callersOf：按名字合并两张清单` 与 `返回值形态` 断言复跑；`SurfaceUsage` 接口两表形状不变 | 回归 |
| `surfaceUsage` 源码自证 | 回归 | 既有源码自证复跑：零 IO / 零命令 / 零 `$ref` / 导出面恰三处；入参不再读 `ArchiRelation` 清单（改读 `incoming` 组）；源码无 `fqn` 形参 / 无 `to === fqn` 过滤残留 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（纯函数 + 汇总组字面量） | 直接构造 `ArchiRollupGroup[]` 调 `surfaceUsage` / `callersOf`；零 fs（源码自证只读 `readFileSync`） | 全部行为用例 |
| 零 IPC 装置（反向锚） | 沿用既有不装配 `vi.mock('@tauri-apps/api/core')`：实现若偷调命令直接失败 | 全部用例 |

### packages/desktop/src/views/architecture/components/graph/use-relation-graph.ts -> packages/desktop/src/views/architecture/components/graph/use-relation-graph.test.ts

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**；右侧为源同目录同主干测试文件（既有）。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约 ⇒ 取 `design.md` 公共 API 的 `useRelationGraph` 一行（含 `RelationGraphPage` 形态）+「类型定义」的 `RelationGraphContext` 一行 + 修改文件表本行 + C9 + `desktop-archi-canvas` 的「画布数据面：子树切片与汇总组」全部场景（分区派生零正则 / 分区成员为汇总组且取组并集 / 零新增 invoke）。

#### 待测功能

- `useRelationGraph(page: RelationGraphPage | null, focus: string): RelationGraphContext`: `RelationGraphPage = Pick<ArchiModulePage, 'slice' | 'rollup'> & { detail: { children: string[] } }`；`inside` 成员 = `detail.children` 精确 FQN 集合（不再由 FQN 前缀正则派生）；`inside` 关系 = 两端皆在 children 集合的 `slice.relations`；`outgoing` / `incoming` 成员 = `rollup.outgoing` / `rollup.incoming` 汇总组（每组 `target` 一枚徽章节点，同目标多条子边只出一枚）；组的 `apis` / `types` 并集 → 徽章线形（纯 `types` 且 `apis` 空 ⇒ 虚线；否则实线）、力导权重（`apis.length + types.length * TYPES_WEIGHT + 1`）与 hover 标签；边数据取 `slice.relations`；结果按 `(page 切片, focus)` 缓存（`useMemo` 依赖 `page` 引用与 `focus`）；`page = null` 安全（空节点 / 空边不抛错）；`toNeighborhood` / `isChildFqn` / 以 `focus` 拼的 `RegExp` 零命中
- `RelationGraphContext`: `zones` 三分区（inside / incoming / outgoing；无成员分区可空）与 `relations`（`inside` / `outgoing` / `incoming` 三分组）形状不变，语义改由切片 + `children` + `rollup` 派生
- `RelationGraphPage`: 类型面 = `slice` / `rollup` 取 `ArchiModulePage` 同形 + `detail.children: string[]`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `useRelationGraph` 夹具换 `ArchiModulePage` 形态 | 修改 | `page` 形参类型 `RelationGraphPage`（`slice` / `rollup` + `detail.children`）、返回 `RelationGraphContext`（`zones` 三分区 + `relations` 三分组）；既有 `ArchiGraph` 夹具改 `page`（`slice.elements` / `slice.relations` / `rollup.outgoing` / `rollup.incoming` / `detail.children`）；既有 `力导权重` / `内部边避让` / `力导几何与作用域回归` 断言按组并集输入重录 | 修改 |
| 分区派生零正则（三段 FQN） | 新增 | 聚焦 `Backend.Core.Archi`（三段 FQN，旧 `focus.replace('.', '\\.')` 会把 `Core` 与 `Archi` 之间变通配）⇒ `children` 恰取 `detail.children` 精确 FQN 集合（同前缀兄弟 / 孙元素不入）；`slice.relations` 两端皆在 children 集合才算 `inside`；源码自证 `toNeighborhood` / `isChildFqn` / `new RegExp(`（以 focus 拼）零命中 | 新增 |
| 分区成员为汇总组且取组并集 | 新增 | 入向一组由三条子边贡献（组 `apis` 含值依赖名、`types` 含类型名）⇒ 入边分区只出该 `target` 一枚徽章（不是三枚）；徽章线形按组并集判定（`types` 非空且 `apis` 空 ⇒ 虚线，否则实线）；权重按组并集长度（`apis.length + types.length * 0.5 + 1`）；hover 标签显示组并集名；同 `target` 多组（不应出现）合并为一枚 | 新增 |
| 聚焦子元素边与邻域三桶边界 | 边界 | 聚焦卡片与直接子元素之间的边不属于三桶（不渲 `inside` / `incoming` / `outgoing`）；直接子元素之间的依赖进 `inside`；两端皆在 children 集合之外的边不出现在结果；无入 / 出独立组时对应分区为空（`null`）；`rollup` 空数组 ⇒ 零徽章 | 边界 |
| `useRelationGraph` 空页面与边界 | 边界 | `page = null` ⇒ 返回空 zones / 空 relations 且不抛错；`slice.elements = []` / `slice.relations = []` / `detail.children = []` 各自边界不抛错；超大组并集（1000 名）权重压在 `(0, 0.9]` 且坐标有限（既有断言复跑） | 边界 |
| `useRelationGraph` 缓存与确定性 | 边界 | 同一 `page` 引用与 `focus` 重渲返回相同引用（memo 命中、零重算）；`page` 引用或 `focus` 变化重算；同输入两次调用结果深相等 | 边界 |
| 力导几何与作用域回归 | 回归 | 既有 `内部边避让` / `力导几何与作用域回归` 断言复跑（层间距 / 类型半权折算单点 / 五条力接线 / 入出边分区竖直排布 / 单边不扰动 / 近平行推开 / 圆节点最小圆心距） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实 `d3-force`） | 沿用既有真实 `d3-force`（默认随机源确定性 LCG + 固定 tick）；不替身 `forceLink`（权重接入即被测面） | 力导权重 / 几何行 |
| 无 mock（纯 hook 计算） | `renderHook` + `cleanup`；直接构造 `page` 字面量；零 IPC（不装配 invoke mock，反向锚） | 分区 / 缓存行 |
| 源码自证读盘 | 既有 `readFileSync` 只读 `use-relation-graph.ts` | 零正则行 |

### packages/desktop/src/views/architecture/components/graph/node-relation-graph.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**；`node-relation-graph.tsx` 无独立测试文件，既有画布渲染用例区在 `architecture-panel.test.tsx`（经 `ArchitecturePanel` / `ArchitectureNode` 挂载）⇒ 落点 `components/architecture-panel.test.tsx`（既有，改 + 新）。**不另立独立集成测试章节**。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约 ⇒ 取 `design.md` 修改文件表本行 + C10 + `desktop-archi-canvas` 的「入 / 出边虚线分区按汇总组出成员」「子元素依赖直线边」「缺省 1-hop 分区」场景 + `desktop-archi-canvas` REMOVED 条（点边下线 / `onEdgeClick` 接线移除）。**查询锚**：`archi-canvas-node`（既有）、分区标题「被以下模块引用」/「引用以下模块」、既有 `data-testid` 面不变。

#### 待测功能

- `NodeRelationGraph`: 入参换 `page`（`slice` / `rollup` / `children`）+ `markedSlice`；边数据取 `slice.relations`（`curve` / `insideDependency` 类型与几何不变）；徽章节点按汇总组出（同目标一条，`id = target`，`parentId` 挂分区）；分组标题与分区节点按 `rollup.incoming` / `rollup.outgoing` 有无成员决定；线色 / 线形读 `markedSlice.relations` 的 `mark`（`edgeVisual`）与组 `apis` / `types`（`granularityDash`）；**删 `onEdgeClick` / `selectedEdge` / `onSelectEdge` 接线**；`archi-canvas-node` 等 testid 不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| 画布节点按 `slice` + `detail.children` + `rollup` 渲染 | 修改 | 面板渲染后：聚焦节点卡片 + 直接子元素圆节点（`parentId = 聚焦`、`extent = 'parent'`）+ 入 / 出边分区与徽章节点；每汇总组只出一枚徽章（三条子边贡献一组仍一枚，`id = target`）；无成员的分区缺席；三分区自左向右横排 | 修改 |
| 画布边数据取切片叶子边与线色 / 线形 | 修改 | 边数据来自 `slice.relations`（`markedSlice` 修过标记）；`unfulfilled` 边 `var(--fail)`、`exempt` 边 `var(--muted-foreground)`、`crossKind` `var(--warn)`、`none` `var(--chart-2)`；纯 `types` 边虚线 `6 4`、`apis` 非空实线；直接子元素之间的依赖呈 `insideDependency` 直线边且不进分区；聚焦与子元素之间的边不渲染 | 修改 |
| 点边下线：零边点击 / 零选中边态 | 修改 | 点击画布边或边标签 ⇒ 不触发任何取数（`invokeMock` 零新增）、不出现 `archi-relation-info` / relation 面板、不改变节点选中态；`NodeRelationGraph` 源码自证 `onEdgeClick` / `selectedEdge` / `onSelectEdge` 零命中；`renderHook` / 渲染调用不接收 `onSelectEdge` | 修改 |
| 画布 testid 与几何回归 | 回归 | 四类节点均挂 `data-testid="archi-canvas-node"`（既有断言复跑）；`curve` / `insideDependency` 类型、分区标题文案、无成员分区缺席、坐标布局断言复跑 | 回归 |
| 空页面 / 缺省聚焦 1-hop | 边界 | 模型数十元素未显式聚焦 ⇒ 画布只渲染缺省聚焦节点及其 1-hop 分区（全量不铺开）；`slice` / `rollup` 空数组 ⇒ 画布节点不崩、不空白 | 边界 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用 `architecture-panel.test.tsx` 既有 `vi.mock` + `invokeMock` 按命令名分发（`archi_graph` / `archi_drift` / `archi_module` / `read_file` 等）；`archi_relation` 分支删除（若实现仍调用即计数断言失败） | 全部用例 |
| xyflow / 分栏度量环境垫片 | 沿用既有 `XyflowModule` 垫片与 `ResizeObserver` / 度量垫片（环境垫片，非业务 mock）；节点 / 边真实组件渲染 | 全部用例 |
| 无 `useRelationGraph` 替身 | 真实 hook 派生三分区（分区派生即被测面） | 画布渲染行 |
| 夹具构造器 | `pageOf(...)` / `modulePageFixture(...)` 返回 `ArchiModulePage`；`markedSlice` 为 `driftMarks` 结果或字面量 | 全部用例 |

### packages/desktop/src/views/architecture/components/architecture-panel.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**；右侧为源同目录同主干测试文件（既有）。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约 ⇒ 取文件公开导出 `ArchitecturePanel({ root, mode }: ArchitectureCanvasProps)` + `design.md` 修改文件表本行 + C10 + `desktop-archi-canvas` 的「零新增 invoke 与 archi_module 恰两次」「三触发取数与零监听」「缺省 1-hop 分区」场景 + REMOVED 条（RelationInfo 与边点击）+ C13（`models/Desktop/Views/Architecture.md` 模块文档随动读盘核对，归 `### 无归属`）+ C14（`architecture-panel.tsx` 的 `exemptKinds` 注释口径改口，纯注释）。

#### 待测功能

- `ArchitecturePanel({ root, mode }: ArchitectureCanvasProps): React.JSX.Element`: 去掉 `marked = driftMarks(report, graph)` 计算，`graph` 原样 + `report` 透传给 `ArchitectureDashboard`；`exemptKinds` 构造保留（`report.suppressed` 成对条目按 `from->to` 聚合，零新 invoke）；`loading` / `error` / 空模型 / 结构错分支逐字不变；三触发纪律（挂载 / `root` 变化 / 显式刷新；零 watch 零轮询；零按需查询开窗）不变；每聚焦 `archi_module` 恰两次（`ModelInfo` 与右栏视图各一次）；`archi_relation` 零调用；`archi_graph` / `archi_drift` / `archi_file_tree` 按既有三触发；源码自证 `relation-info` / `use-archi-relation` / `isChildFqn` / `toNeighborhood` 零命中；C14：`exemptKinds` 注释的「关系面板空态③ 呈现」改「元素信息面板 `ModelInfo` 的豁免段（`ExemptSection`）行文案呈现」，其余注释字句与 `exemptKinds` 构造 / 聚合行为零改动
- 模块文档随动读盘（C13，`### 无归属` 的 `.dev-team/architecture/models/Desktop/Views/Architecture.md`）：正文读盘核对——已删行为措辞零残留（「信息面板两态」/ `relation-info` / `use-archi-relation` / `onEdgeClick` / 「关系详情」 / 「六个 fetch hook」）；随动口径在位（两态塌缩为恒 `ModelInfo`（「恒在元素态」）/ 「边不可点」+「零按需查询」 / 入向汇总组 `rollup.incoming` / `driftMarks` 喂切片 + `rollupGroupMark` + `markSeverity` 四值 / 「五个 fetch hook」 / 豁免行 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`）；「契约面留白」段仍在、`Views/Architecture.schema.json` 不写（留白 436 B 不变）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `architecture-panel.test.tsx` `archi_module` 夹具换页形态 | 修改 | `serveSelectable` / 缺省 `archi_module` 分支返回 `ArchiModulePage`（`detail` + `slice` + `rollup`）；`archi_module` 计数断言保留（每聚焦恰两次）；夹具替换后既有 1-hop / 分区 / 卡片断言复跑 | 修改 |
| `archi_relation` 与关系面板断言段删除 / 零调用 | 修改 | `archi_relation` 调用计数恒 0（`callsOf('archi_relation')` 为 0）；`archi-relation-info` / `archi-relation-exempt` / 点边详情断言段删除；画布与 info 面板不渲染 relation 详情；`RelationInfo` 相关旧用例删除 | 修改 |
| 豁免行文案新断言（面板可见面） | 修改 | 既有「已豁免（未知）」断言随动：聚焦有豁免边的元素 ⇒ 豁免行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`（kinds 在场）；kinds 查不到 ⇒ `{from} → {to}：已豁免：{reason}`（省括号）；`<ModelInfo …>` 字面量补 `exemptKinds` prop；testid `archi-exempt-reason` 沿用 | 修改 |
| 源码自证锚：旧实现零命中（含 C14 注释口径） | 修改 | `architecture-panel.tsx` / `architecture-dashboard.tsx` / `architecture-node.tsx` 源码零 `relation-info` / `use-archi-relation` / `isChildFqn` / `toNeighborhood`；`architecture-panel.tsx` 零 `driftMarks(`（改在右栏视图计算）；`exemptKinds` 构造仍按 `report?.suppressed` 成对条目聚合（源码锚）；C14：`architecture-panel.tsx` 的 `exemptKinds` 注释零「关系面板空态③」、改指元素信息面板 `ModelInfo` 的豁免段（`ExemptSection`）行文案，注释其余字句与构造零改动 | 修改 |
| 模块文档随动读盘核对（C13） | 修改 | `readFileSync` 读 `.dev-team/architecture/models/Desktop/Views/Architecture.md`：已删行为措辞零残留（「信息面板两态」/ `relation-info` / `use-archi-relation` / `onEdgeClick` / 「关系详情」 / 「六个 fetch hook」）；新口径在位（「恒在元素态」+ `ModelInfo` / 「边不可点」+「零按需查询」 / `rollup.incoming` 汇总组 / `driftMarks` 喂切片 + `rollupGroupMark` + `markSeverity` / 「五个 fetch hook」 / `{from} → {to}：已豁免` 行文案）；「契约面留白」段仍在；`Views/Architecture.schema.json` 留白未写（436 B、`$defs {}` + `properties {}`） | 修改 |
| 三触发、零监听与零新增 invoke | 回归 | 既有断言复跑：挂载 / `root` 变化 / 刷新三处发起取数；无 watch / 定时轮询 / `archi_relation` 一类按需查询 invoke；磁盘外改模型不自动变化；每聚焦 `archi_module` 恰两次、`archi_graph` / `archi_drift` 按既有三触发各一次 | 回归 |
| 停摆态 / 加载 / 错误 / 空模型分支 | 回归 | 既有断言复跑：`diagnostics` 非空只渲错误面板（零节点零边零 ReactFlow）；空模型 / 加载 / 取数失败分支逐字不变 | 回归 |
| 面板联动：`report` 透传与 `exemptKinds` 进 inspector | 修改 | 渲染后 `ArchitectureDashboard` / `ArchitectureNode` 收到 `report` 原样；`exemptKinds` 经 `inspector` 传入 `ModelInfo`；`ModelInfo` 收到 `relations = markedSlice.relations`（仅切片内豁免边）；源码自证 `exemptKinds: Map<string, string[]>`、`exemptKinds.get(`、`${edge.from}->${edge.to}` 在位（既有锚随动） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有 `vi.mock` + `invokeMock` 按命令名分发；`archi_module` 返回 `ArchiModulePage`；`archi_relation` 分支不再被预期（若调用计数 > 0 即失败） | 全部用例 |
| xyflow / 分栏度量环境垫片 | 沿用既有环境垫片；子组件真实渲染 | 全部用例 |
| 无子组件替身 | `ArchitectureDashboard` / `ArchitectureNode` / `NodeRelationGraph` / `ApiPanel` / `ModelInfo` 真实组合（联动即被测面） | 面板联动行 |
| 夹具构造器 | `archiElement(...)` / `relation(...)` / `pageOf(...)` / `suppressedEntry(...)`（成对与单元素锚点两形态）；既有 `selectableGraph()` 形态随切片构造 | 全部用例 |
| 架构模型文档读盘（只读） | 以仓库相对路径真实 `readFileSync` 读 `.dev-team/architecture/models/Desktop/Views/Architecture.md` 与 `Desktop/Views/Architecture.schema.json`（不 mock 文件系统、不装配 IPC；该测试文件已有 `node:fs` 读盘先例） | 模块文档随动读盘核对行 |

### packages/desktop/src/views/architecture/components/dashboard/architecture-dashboard.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**；本组件无独立测试文件，既有交互 / 布局用例在 `architecture-panel.test.tsx` ⇒ 落点 `components/architecture-panel.test.tsx`（既有，改 + 新）。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约 ⇒ 取文件公开导出 `ArchitectureDashboard` + `design.md` 修改文件表本行 + C10 + `desktop-archi-canvas` 的「聚焦切换 / 左栏三视图 / 零新增 invoke」相关场景。

#### 待测功能

- `ArchitectureDashboard`: 删 `RelationSelection` / `relationOf` / `selectionOf` / `selectedEdge` / `useArchiRelation` / `useEffect(root 清选中)`；入参加 `report: ArchiDriftReport | null`；`exemptKinds` 进 `inspector`；`ArchitectureNode` 入参去 `selectedEdge` / `onSelectEdge`、加 `report`；聚焦 / `treeMode` / `root` 变化语义零改动

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ArchitectureDashboard` 删关系选中态与 `useArchiRelation` | 修改 | 渲染后零 `archi_relation` invoke；`root` 变化不再触发「清选中」effect（源码自证无 `useArchiRelation` / `selectedEdge` / `RelationSelection` / `relationOf` / `selectionOf`）；节点选中态 / 边选中态不参与渲染 | 修改 |
| `exemptKinds` 进 `inspector` 与 `report` 透传 | 修改 | `ArchitectureDashboard` 源码锚：`exemptKinds: Map<string, string[]>`、`exemptKinds.get(`、`${edge.from}->${edge.to}` 在位；`report` 经 props 传给 `ArchitectureNode`；既有 `exemptKinds` 聚合（成对条目按 `from->to`）随面板行复跑 | 修改 |
| 聚焦 / 左栏视图 / root 变化语义 | 回归 | 既有断言复跑：缺省聚焦首个顶层元素；左栏缺省元素树、切文件树恰取数一次、切回零新增取数；聚焦切换走图内交互；`root` 变化重取（三触发） | 回归 |
| `ArchitectureDashboard` 空 / 停摆边界 | 回归 | 停摆态 / 空模型 / 无选中渲染分支逐字不变（既有断言复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用 `architecture-panel.test.tsx` 既有按命令名分发；`archi_module` 返回页形态 | 全部用例 |
| xyflow / 分栏度量环境垫片 | 沿用既有环境垫片 | 全部用例 |
| 无子组件替身 | 右栏 `ArchitectureNode` 与 `ModelInfo` / `ApiPanel` 真实组合 | 全部用例 |

### packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**；本组件无独立测试文件，既有右栏载荷 / 面板断言在 `architecture-panel.test.tsx` ⇒ 落点 `components/architecture-panel.test.tsx`（既有，改 + 新）。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约 ⇒ 取文件公开导出 `ArchitectureNode` + `design.md`「类型定义」的 `InspectorInputs` 一行 + 修改文件表本行 + C10 + `desktop-archi-contract-panel` 的「元素信息面板零新 invoke」场景。

#### 待测功能

- `ArchitectureNode`: `CardHeader` 恒 `ModelInfo`（两态塌缩）；右栏视图持 `useArchiModule` 的 `ArchiModulePage` 载荷：`slice` 非空时构造 `{ elements: slice.elements, relations: slice.relations, diagnostics: [] }` → `driftMarks(report, …)` 得 `markedSlice`；`ModelInfo` 收 `relations = markedSlice.relations`（仅切片内豁免边）与 `exemptKinds`；`NodeRelationGraph` 收 `page`（slice / rollup / children）+ `markedSlice`；`ApiPanel` 收 `incoming`（`rollup.incoming`）；`ModelInfo` 自身的 `useArchiModule` 只取 `detail`（第二处调用，每聚焦仍恰两次）
- `InspectorInputs`: 去 `selection` / `onRetry`、加 `exemptKinds: Map<string, string[]>`；其余字段沿用

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ArchitectureNode` 右栏载荷来源与 `markedSlice` 构造 | 修改 | 面板挂载后 `useArchiModule` 两处各调一次 `archi_module`（总计数恰 2）；`driftMarks(report, { elements: slice.elements, relations: slice.relations, diagnostics: [] })` 得 `markedSlice`；`ModelInfo` 收到 `markedSlice.relations`（只含切片内豁免边）与 `exemptKinds`；`NodeRelationGraph` 收到 `page` + `markedSlice`；`ApiPanel` 收到 `incoming`（`rollup.incoming` 组） | 修改 |
| `InspectorPanels` 两态塌缩为恒 `ModelInfo` | 修改 | `CardHeader` 恒渲染 `ModelInfo`（`archi-drawer` testid 在位），不再存在第二态（无 relation-info 面板）；`ElementDrawerProps` 新增 `exemptKinds` 且必填；`selection` / `onRetry` 从 `InspectorInputs` 移除（编译期 + 渲染断言） | 修改 |
| `ArchitectureNode` 零新增 invoke | 回归 | `desktop-archi-contract-panel` 场景复跑：整面板打开后 `archi_module` 恰两次、`archi_api_check` / `archi_drift` 零新增、`archi_relation` 零调用（既有断言随页形态复跑） | 回归 |
| 分段视图与抽屉联动回归 | 回归 | 文档段三路径（`detail.api.contractPath` / `schemaPath` / `generatedPath` 非空项）、公共面（`detail.assets.interface` + `rollup.incoming`）、关系图（`slice` / `rollup` / `children`）既有断言复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有 `invokeMock` 按命令名分发（`archi_module` 返回页；`archi_drift` 返回报告；`read_file` 按路径）；`archi_relation` 分支删除 | 全部用例 |
| 无子组件替身 | `ModelInfo` / `ApiPanel` / `NodeRelationGraph` 真实组合 | 全部用例 |
| 夹具构造器 | `modulePageOf` / `reportOf`（含成对 suppressed 与单元素锚点两形态） | 全部用例 |

### packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx -> packages/desktop/src/views/architecture/components/dashboard/api-panel.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**；右侧为源同目录同主干测试文件（既有）。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约 ⇒ 取文件公开导出 `ApiPanel` / `ApiPanelProps`（`design.md` 修改文件表：`ApiPanelProps.relations` → `incoming: ArchiRollupGroup[]`）+ C10 + `desktop-archi-canvas` 的「入向反查按清单分表合并」「同一个名字被多个元素声明时按元素去重」「组内按依赖数倒序、条目带依赖数」场景（输入换 `rollup.incoming` 汇总组）。

#### 待测功能

- `ApiPanel({ asset, loading, error, incoming, fqn, onFocus, root, schemaPath, generatedPath }: ApiPanelProps): React.JSX.Element`: `relations: ArchiRelation[]` → `incoming: ArchiRollupGroup[]`；`usage = useMemo(() => surfaceUsage(incoming), [incoming])`（单参，不再把 `fqn` 传给 `surfaceUsage`）；其余四态 / 抽屉 / 分组 / 排序 / testid 逐字不变
- `ApiPanelProps`: `relations` 字段移除，新增 `incoming: ArchiRollupGroup[]`；其余字段不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `api-panel.test.tsx` 夹具换汇总组入参 | 修改 | 既有 `relation(...)` 夹具改 `group(target, { apis, types })`；`renderPanel` 缺省 `incoming: []`；既有 `relations` 引用全部换 `incoming`；既有全套断言复跑（四态早退 / 摘要与分组 / 排序 / 依赖数 / 抽屉 / focus / 源码自证 / testid） | 修改 |
| `ApiPanel` 组粒度计数与去重 | 修改 | `incoming` 两组：`App.Core` 组 `apis=['load']` + `App.Infra` 组 `types=['Session','AgentInput']` ⇒ `load` / `Session` / `AgentInput` 各 1 声明者；同一声明者多组或组内同名声不抬数（组内已并集）；同名跨 `apis` / `types` 按清单分表合并由 `callersOf` 并集 | 修改 |
| `ApiPanel` 组内同名去重与零依赖 | 边界 | 一组 `apis=['a','a']` / `types=['b']` ⇒ `a` 计 1 次（不因重复名抬数）；`incoming=[]` ⇒ 所有条目「引用 0」；`incoming` 无命中 ⇒ 被引用页签「无模块声明使用」 | 边界 |
| `ApiPanel` 依赖行切聚焦零取数 | 回归 | 点击被引用页签模块行触发一次 `onFocus`（短名 + `title` 全 FQN）；点击前后 `invokeMock` 调用计数不变（`archi_relation` 零调用） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有 `invokeMock`（`read_file` 按路径返回 schema / 生成物）；面板本件零 invoke 计数断言 | 全部用例 |
| 无 UI 原语替身 | `Badge` / `Button` / `Collapsible` / `ScrollArea` / `StandardDrawer` 真实渲染 | 全部用例 |
| 无 `surfaceUsage` 替身 | 真实组合（组粒度反查即被测语义） | 计数 / 排序行 |
| 夹具构造器 | `group(target, { apis, types, description, edges })`；`asset(overrides)` 既有；`onFocus = vi.fn()` | 全部用例 |

### packages/desktop/src/views/architecture/components/model-info.tsx -> packages/desktop/src/views/architecture/components/model-info.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**；右侧为源同目录同主干测试文件（既有）。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约 ⇒ 取 `design.md` 修改文件表本行 +「类型定义」的 `ElementDrawerProps` 一行（加 `exemptKinds: string[] | null`）+ C10 + `desktop-archi-canvas` 的「豁免段行文案带 kinds 且查不到时省括号」「概览呈现元素事实」「declared 元素只有契约段一条入口文档」「空态可辨」「本期无相邻报告区块」场景 + `desktop-archi-contract-panel` 的「元素信息面板零新 invoke」场景。

#### 待测功能

- `ModelInfo({ root, element, relations, findings, exemptKinds }: ElementDrawerProps): React.JSX.Element`: `ElementDrawerProps` 加 `exemptKinds: string[] | null`；`ExemptSection` 行文案 `{from} → {to}：已豁免（{kinds.join(' / ')}）：{reason}`——kinds 由 `exemptKinds` 按 `(from, to)` 查出，**查不到 kinds 时省去括号**（`{from} → {to}：已豁免：{reason}`）；`reason` 裸文本（同 `(from, to)` 多条 suppressed 以 `\n` 拼接自然折行）；前缀 `[from -> to]` 只给组级（叶级行不重复）；testid `archi-exempt-reason` 沿用；无豁免整段隐藏；概览 / 契约段 / 入口文档段逐字不变；取数经 `useArchiModule`（返回页取 `detail`）零新增 invoke
- `ElementDrawerProps`: 加 `exemptKinds: string[] | null`；其余字段不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `<ModelInfo>` 字面量补 `exemptKinds` prop | 修改 | `ElementDrawerProps` 新增必填 `exemptKinds`（类型 `string[]` 或 `null`）；既有约 20 处 `<ModelInfo …>` 字面量补 `exemptKinds`（`null` 或缺省值按类型要求）；`archi_module` mock 返回 `ArchiModulePage` 形态（`detail` 在 `detail` 段）；既有概览 / kind 词面 / 入口文档段 / 取数异常 / 取数态全量复跑 | 修改 |
| 豁免段行文案带 kinds | 修改 | `relations` 含 `exempt` 边 `App.Auth → App.Billing`、`exemptKinds = ['unfulfilledDeclaration', 'unusedDeclaration']` ⇒ 行文案逐字 `App.Auth → App.Billing：已豁免（unfulfilledDeclaration / unusedDeclaration）：平台层特例`（join `' / '`）；kinds 单值 / 多值（去重、模型出现序）；不重复 `[from -> to]` 前缀 | 修改 |
| 豁免段查不到 kinds 省括号 | 修改 | `exemptKinds` 无该 `(from, to)` 对应项（或 `null`）⇒ 行文案 `{from} → {to}：已豁免：{reason}`（无括号、无「未知」）；既有「已豁免（未知）」断言删除 / 改口 | 修改 |
| 豁免段 reason 多行与显示边界 | 边界 | `reason` 含 `\n`（同键多条 suppressed 拼接）⇒ 裸文本原样渲染、同一条 `archi-exempt-reason` 内自然折行；`reason` 空串 / 超长（>1000）/ 含 emoji 原样透传不 trim；只有 `from` 或只有 `to` 命中本元素的边呈现；无关边 / `unfulfilled` 边不呈现 | 边界 |
| 豁免段隐藏与取数纪律 | 回归 | 无豁免边 ⇒ 整段隐藏（零「豁免」标题、零 testid）；（既有断言复跑）；`archi_module` 恰一次（`ModelInfo` 自身 hook），无新增 invoke | 回归 |
| 概览 / 契约段 / 入口文档段零随动 | 回归 | 既有断言复跑：`kind` 三值徽标 / 无 path 占位 / 无声明位置行；契约段 `finding.element === fqn` 过滤与「本元素无漂移」空态；入口文档段（`api = none` 单值路径、`declared` 整段不渲、`doc = null` 空态、查看经 `read_file`）；「无相邻报告」无 errors / warnings 字样 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有 `vi.mock` + `invokeMock` 按命令名分发：`archi_module` 返回 `ArchiModulePage`（含 `detail` 段）；`read_file` 按路径返回文档正文 | 全部用例 |
| 无 UI 原语 / 子组件替身 | `Alert` / `StandardDrawer` / `FileViewerDrawer` / `Button` 真实渲染；`FileViewerBlock` 真实组合 | 全部用例 |
| 夹具构造器 | `element(overrides)`、`relation(overrides)` 既有；新增 `exemptEntry(...)` 或直接传 `exemptKinds` 数组；`archi_module` mock 包装 `detailOf(fqn)` 到 `ArchiModulePage.detail` | 全部用例 |
| 零时钟 | 不装配 fake timers（入口文档正文取数用受控 Promise，沿用既有手法） | 全部用例 |

### packages/desktop/src/views/architecture/architecture-view.tsx -> packages/desktop/src/views/architecture/architecture-view.test.tsx

**粒度判定**：`Desktop.Views.Architecture` 入口未声明 ⇒ **文件级（被迫降级）**；本文件**零行为改动**，仅既有测试夹具 `moduleDetailOf` 改 `ArchiModulePage` 形态 ⇒ 回归适配章。建议补入口见 `## 不可测试项 1`。

**测试面**：无有效契约、公开面零变化 ⇒ 测试面取文件公开导出 `ArchitectureView({ root }: { root: string | null })`（回归口径）。

#### 待测功能

- `ArchitectureView({ root }: { root: string | null }): React.JSX.Element`: 文件公开导出（本批零改动；既有断言原样复跑，仅 `archi_module` 夹具换 `ArchiModulePage` 形态）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `moduleDetailOf` 夹具改 `ArchiModulePage` 形态 | 修改 | 既有 `moduleDetailOf(...)` 返回 `ArchiModulePage`（`detail` + `slice` + `rollup`）；`archi_module` mock 返回整页；既有 `interfaceAsset()` / `resolvedEntry` 夹具保持 | 修改 |
| `ArchitectureView` 既有用例全量回归 | 回归 | 既有断言零改复跑（页头与分栏、默认收起与展开、会话取数、刷新语义、画布零放宽、假计时器零取数、`root = null`、停摆诊断），零新增断言 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有按命令名分发（archi 三命令 + 会话六命令 + `Channel` mock） | 全部用例 |
| 无子组件替身 | 整页真实渲染 | 全部用例 |
| 夹具构造器 | `moduleDetailOf` 改页面形态；其余既有 | 全部用例 |

---

### packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src/lib/ipc-contract.test.ts

**粒度判定**：`Desktop.GeneratedBindings` 的 `entry = "none"`（模型显式声明，`resolvedEntry = { path: null, absence: "disabled", problem: null }`）⇒ **文件级（降级）**，`MUST NOT` 出模块级章节；`api = none` ⇒ 无契约面。生成物 MUST NOT 手改；本相位只设计观察面，不把生成物读进待测功能取数面——条目取 `design.md` 修改文件表与 `desktop-ipc-type-bindings` delta 的「生成物含新区块且退役项离场」「重导出幂等」场景。记录 `## 不可测试项 5`。

**测试面**：无契约面 ⇒ 测试面取 `design.md` 修改文件表 `bindings.ts` 行 + `desktop-ipc-type-bindings` 的「archi_module 返回页与新出线 DTO 的清单随动」场景 + 文件公开导出（生成物形态的观察面）。

#### 待测功能

- 生成类型 `ArchiModulePage`: `export type ArchiModulePage = { detail: ArchiModuleDetail; slice: { elements: ArchiElement[]; relations: ArchiRelation[] }; rollup: { outgoing: ArchiRollupGroup[]; incoming: ArchiRollupGroup[] } }`——嵌套不平铺、无 `counts` / 无 `truncated`
- 生成类型 `ArchiRollupGroup`: `export type ArchiRollupGroup = { target: string; description: string; apis: string[]; types: string[]; edges: { from: string; to: string }[] }`——`edges` 项内联
- 生成包装 `archiModule`: 返回 `Promise<ArchiModulePage>`；入参 `root` / `element` 逐字不变
- 退役面：`archiRelation` 包装、`ArchiRelationDetail` 类型、`commands.archiRelation` 零命中

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `bindings.ts` 生成类型 `ArchiModulePage` | 新增 | 读生成物文本：`export type ArchiModulePage = { detail: ArchiModuleDetail; slice: { elements: ArchiElement[]; relations: ArchiRelation[] }; rollup: { outgoing: ArchiRollupGroup[]; incoming: ArchiRollupGroup[] } }` 在场；`slice` / `rollup` 嵌套（非平铺）；零 `counts` / 零 `truncated` 键 | 新增 |
| `bindings.ts` 生成类型 `ArchiRollupGroup` | 新增 | 读生成物文本：`export type ArchiRollupGroup = { target: string; description: string; apis: string[]; types: string[]; edges: { from: string; to: string }[] }` 在场；`edges` 项内联 `{ from: string; to: string }` | 新增 |
| `bindings.ts` 包装与导出面 | 修改 | `archiModule` 包装返回 `Promise<ArchiModulePage>`（参数 `root` / `element` 不变）；`archiRelation` 包装 / `ArchiRelationDetail` 类型 / `commands.archiRelation` 零命中；`DTO_TYPES` 清单未同步的旧名在产物中零命中 | 修改 |
| `bindings.ts` 重导出零手改与幂等 | 回归 | 既有 `authoritative_snapshot` / 幂等断言复跑（同输入两次导出逐字节一致、无机器路径嵌入；生成物由 `bindings:export` 写出）；`git diff` 只含可归因差异（执行门禁，见 `## 不可测试项 12`） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（只读生成物文本 + zod 生成 schema） | `ipc-contract.test.ts` 沿用 `readFileSync(resolve('src/types/generated/bindings.ts'))` 与生成物 zod 表；零 IPC 调用、零 fs 替身 | 全部用例 |
| 复用既有 `ipc-contract.test.ts` 夹具 | 既有 `archiElement()` / `interfaceAsset()` / `resolvedEntry()` 等构造器；`resultSchemas` 键集对拍既有断言 | 全部用例 |

### packages/desktop/src/types/generated/bindings.zod.ts -> packages/desktop/src/lib/ipc-contract.test.ts

**粒度判定**：同属 `Desktop.GeneratedBindings`（`entry = "none"`、`api = none`）⇒ **文件级（降级）**；落点 `packages/desktop/src/lib/ipc-contract.test.ts`（既有，改 + 新；`ipc-contract.test.ts` 位于 `Desktop` 的 `path` 内但观察面是生成物 `bindings.zod.ts`，与 `Desktop` 组不重复立章）。记录 `## 不可测试项 5`。

**测试面**：无契约面 ⇒ 测试面取 `design.md` 修改文件表 `bindings.zod.ts` 行 + `desktop-ipc-type-bindings` 的「前端载荷语料同随」「两处字段换面在案」「生成物含新区块且退役项离场」场景 + 文件公开导出（生成物观察面）。

#### 待测功能

- `ArchiModulePageSchema` / `ArchiRollupGroupSchema`: 生成 zod schema 出现；`resultSchemas.archiModule` 表项换 `ArchiModulePage` schema（解包后 shape 顶键 `detail` / `slice` / `rollup`）；嵌套 `slice` / `rollup` 字段与 `ArchiRollupGroup` 具名 schema
- `argsSchemas.archiModule`: `root` / `element` 入参 schema 逐字不变
- 退役面：`ArchiRelationDetailSchema` 与 `archiRelation` 表项离场；`degraded(...)` 标记面零新增
- 载荷语料：`ipc-contract.test.ts` 的 `ArchiModuleDetailSchema` 直读改经 `ArchiModulePage` 的 `detail` 段；删 `ArchiRelationDetail` 语料、补 `ArchiModulePage` / `ArchiRollupGroup` 语料

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `bindings.zod.ts` schema 在场与退役离场 | 修改 | 生成物含 `ArchiModulePageSchema` / `ArchiRollupGroupSchema`；`ArchiRelationDetailSchema` 与 `archiRelation` 包装 / `resultSchemas.archiRelation` / `argsSchemas.archiRelation` 零命中；`degraded(...)` 标记面零新增 | 修改 |
| `resultSchemas.archiModule` 形状与键序 | 修改 | `Object.keys(resultSchemas)` 与 `Object.keys(commands)` 逐键相等（既有断言复跑）；`resultSchemas.archiModule` 解包后 `shape` 顶键恰 `detail` / `slice` / `rollup`；`detail` 引用既有 `ArchiModuleDetailSchema`；`slice` shape 含 `elements` / `relations`；`rollup` shape 含 `outgoing` / `incoming`（元素 schema 为 `ArchiRollupGroupSchema`） | 修改 |
| `ArchiModulePage` / `ArchiRollupGroup` 运行期解析 | 新增 | 合法最小 `ArchiModulePage`（`detail` 合法 + 空 `slice` / 空 `rollup`）解析成功；`ArchiModuleDetailSchema` 仍由 `detail` 段承载（既有 `ArchiElementSchema` 单实例断言改经 `ArchiModulePageSchema.shape.detail.shape.element`? 按既有断言随动）；缺 `detail` / 多 `counts` / 多 `truncated` 键 ⇒ `safeParse` 失败（strictObject）；`ArchiRollupGroupSchema` 五键必填、`edges` 项 `{from,to}` 严格 | 新增 |
| `ipc-contract.test.ts` 载荷语料随动 | 修改 | 既有 `ArchiModuleDetailSchema` 顶层直读断言改经 `ArchiModulePageSchema.shape.detail`（或解包后 `detail` 段）；`ArchiRelationDetail` 语料与 `archiRelation` 相关断言段删除；新增 `ArchiModulePage`（`detail` / `slice` / `rollup`）与 `ArchiRollupGroup` 语料；零新增判据语言 | 修改 |
| `bindings.zod.ts` 产物文本回归 | 回归 | 既有 `doc` 单值面（`bindings.zod.ts` 无 `docs` / `warnings` 键）断言复跑；`ArchiModulePage` / `ArchiRollupGroup` 名在 zod 产物中在场、`ArchiRelationDetail` 零命中 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（只读生成物 + zod 解析） | `readFileSync` 读 `bindings.zod.ts` / `bindings.ts`；`resultSchemas` 与 `ArchiModulePageSchema` 直接 `safeParse` / `parse`；零 IPC 装置 | 全部用例 |
| 复用既有 `ipc-contract.test.ts` 夹具 | `archiElement()` / `detail` 字面量；`expectTypeOf` / `MutualAssignable` 类型断言既有形制 | 全部用例 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/graph.rs`（改：新增 `SubtreeSlice` / `SubtreeRollup` / `RollupGroup` / `RollupEdge` 与 `subtree_slice` / `subtree_rollup`；`ModelGraph` / `Neighborhood` / `neighborhood` / `depends_on` / `depended_by` / `children` / `diagnostics` 逐字不动） | `subtree_slice` / `subtree_rollup` 全部行 + `ModelGraph` / `Neighborhood` / `Model` / `Relation` 类型回归行 + 单一实现源码自证行 | `design.md` C1 / 修改文件表 `graph.rs` 行 / AC-1 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/dto.rs`（改：删 `ArchiRelationDetail`；新增 `ArchiModulePage` / `ArchiRollupGroup` + 内联容器；新增 `module_page`；拆 `module_detail_from`；`module_detail` 变薄；`topology_asset` 读组数；`dependsOn` / `dependedBy` 投影 rollup） | `module_detail` / `module_detail_from` / `module_page` / `topology_asset` 行 + `ArchiModulePage` / `ArchiRollupGroup` / `ArchiModuleDetail` / `ArchiDependsOn` / `ArchiDependedBy` / `ArchiTopologyAsset` / `ArchiElement` / `ArchiRelation` / `ArchiGraph` 类型行 + `ArchiRelationDetail` 删除行 | `design.md` C2 / 修改文件表 `dto.rs` 行 / AC-2 / AC-3 / AC-6 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/resolve.rs`（改：`resolve_element` 的 `neighbors` 走 `subtree_rollup`、`truncated` 与 `take(MAX_NEIGHBORS)` 按组数、`children` 仍 `graph.children`、模块头与 `MAX_NEIGHBORS` doc 措辞） | `resolve()` op 行 + `ResolveNeighbors` / `ResolveNeighbor` 行 + `resolve.rs` / `MAX_NEIGHBORS` doc 措辞行 + `hub_dir` 夹具重写行 | `design.md` C3 / 修改文件表 `resolve.rs` 行 / AC-3 / AC-7 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/trace.rs`（改：`subtree` 走 `subtree_slice`；`nodes` 取 `slice.tree` 前 120、三桶各取前 240、`counts` 真值、`truncated` 口径不变；模块头 doc 补原语单点；`trace_expand` / `trace_path` / `trace_edge` 零改动） | `trace_subtree()` op 行 + `trace_edge()` op 行 + `SubtreeReport` / `SubtreeEdges` / `SubtreeCounts` / `TraceNode` / `TopologyEdge` 等拓扑面类型行 | `design.md` C4 / 修改文件表 `trace.rs` 行 / AC-1 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/relation.rs`（改：删 `relation_detail` 与其 `ArchiRelationDetail` import、模块头「详情面」段；`edge_facts` / `facts_at` 本体零改动） | `edge_facts()` op 行 + `relation_detail` / `ArchiRelationDetail` 删除行 + `trace_edge()` 行（`relation_test.rs` 删旧用例留 `edge_facts`） | `design.md` C5 / 修改文件表 `relation.rs` 行 / AC-5 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（改：`pub use relation::{edge_facts, relation_detail};` → `pub use relation::edge_facts;`；`pub use dto::{…}` 增 `ArchiModulePage`（不进 `ArchiRollupGroup`）；其余出口逐字不动） | `lib.rs` 根出口面行 + `lib_test.rs` 既有 `lib出口面六op与类型glob` 随动行 + 根出口删除名零命中行 | `design.md` C5 / 修改文件表 `lib.rs` 行 / AC-5 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/naming.rs`（改：`companion_map` doc 两消费面措辞改 `edge_facts`；判据代码零改动） | `api/naming.rs` / `drift/mod.rs` 两消费面措辞行（源码自证 + 既有判据回归） | `design.md` C5 / 修改文件表 `api/naming.rs` 行 / AC-5 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs`（改：`api_buckets` doc 措辞改 `edge_facts`；`declared_names` doc 按 C14 现状口径重写——删「两消费面共用本函数 / 事实面 kind-blind」两段，改记并集单点零生产调用点 + 两消费面走 `edge_used_for` + `api_buckets_by_kind` 严格种类装配 + `#[allow(dead_code)]` 保留；签名 / 函数体 / `api_buckets_by_kind` / `edge_used_for` / 判据词汇 / `severity` 零改动） | `api/naming.rs` / `drift/mod.rs` 两消费面措辞行（含 C14 `declared_names` doc 现状口径）+ 判据词汇回归行（`drift/report_test.rs` / `tests/vocabulary_test.rs`） | `design.md` C5 + C14 / 修改文件表 `drift/mod.rs` 行 / AC-5 / AC-8 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（**生成物**：删 `ArchiRelationDetail`、增 `ArchiModulePage` / `ArchiRollupGroup`、rollup 语义 doc 改口；MUST NOT 手改） | 契约资产同源行（`$defs` 157 / `properties` 45 / 新类型与删名）+ `ArchiModulePage` / `ArchiRollupGroup` 契约类型行 | `design.md` C6 / 修改文件表 `lib.i.rs` 行 / AC-5 / AC-6 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/archi/mod.rs`（改：`archi_module` / `archi_module_inner` 返回 `ArchiModulePage` 并调 `dto::module_page`；删 `archi_relation` / `archi_relation_inner`；imports 换面；模块头八命令 → 七命令、删 `archi_relation` 段） | `archi_module` / `archi_module_inner` 返回页行 + `archi_relation` / `archi_relation_inner` 删除零命中行 + 模块头措辞七命令行 | `design.md` C7 / 修改文件表 `commands/archi/mod.rs` 行 / AC-3 / AC-5 / AC-7 |
| `Backend.Shell` | `packages/desktop/src-tauri/src/commands/mod.rs`（改：`all_commands!` 清单删 `$crate::commands::archi::archi_relation,` 一行；其余命令逐字不动） | `lib.rs` 测试 `all_commands!` 条目数随动行（74 → 73）+ `archi_relation` 删除零命中行 + `bindings/mod_test.rs` archi 段尾序行 | `design.md` C7 / 修改文件表 `commands/mod.rs` 行 / AC-5 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs`（改：`archi_resolve_definition` 描述与 `ARCHI_RESOLVE_TOOL` 常量 doc 改汇总组语义；`archi_detail_definition` 描述逐字不动；八名工具与参数 schema 逐字不变） | `mount.rs` 描述面改口与 `archi_detail` 描述不动行 + 契约面 9 op / 10 类型回归行 | `design.md` C8 / 修改文件表 `mount.rs` 行 / AC-7 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs`（改：模块头 doc 第 4 行「缺口 · 一跳」改汇总组语义；执行体零改动） | `archi_tool.rs` 模块头措辞行 + `archi_detail` / `archi_resolve` / `archi_trace` 执行体行 | `design.md` C8 / 修改文件表 `archi_tool.rs` 行 / AC-2 / AC-7 |

> 说明：`design.md` 修改清单中的测试文件（`graph_test.rs` / `dto_test.rs` / `resolve_test.rs` / `trace_test.rs` / `relation_test.rs` / `lib_test.rs` / `drift/mod_test.rs` / `edit/mod_test.rs` / `commands/archi/mod_test.rs` / `bindings/mod_test.rs` / `sdk/archi_tool_test.rs` / `use-archi-module.test.ts` / `drift-marks.test.ts` / `surface-usage.test.ts` / `surface-items.test.ts` / `use-relation-graph.test.ts` / `architecture-panel.test.tsx` / `model-info.test.tsx` / `api-panel.test.tsx` / `architecture-view.test.tsx` / `ipc-contract.test.ts`）均已列在所属章节右侧并由 `#### 用例` 直接承接，不登记本表；`lib/marks.test.ts` 在 design 修改文件表为零 diff（不列），其 `markSeverity` 严重度序断言归测试相位新增、已列 `lib/marks.ts` 章右侧；`Desktop.Views.Architecture` 的改动 / 随动源文件各有直接文件级章节（文件级降级模块的每处源文件本身就是测试单元），不设入口间接覆盖；`Desktop.GeneratedBindings` 两份生成物各自立章（左侧写源文件路径）；`Desktop` 唯一改动文件 `packages/desktop/src/lib/ipc-contract.test.ts` 是测试文件（已列 `Desktop.GeneratedBindings` 两章右侧），无内部生产文件；`### 无归属` 的 `Archi.schema.json` / `Archi.md` 由 `Backend.Core.Archi` 章契约资产同源行读盘核对（`Archi.md` 的 C14 不变量改口同在该行）、`models/Desktop/Views/Architecture.md`（C13 模块文档随动）由 `components/architecture-panel.tsx` 章「模块文档随动读盘核对」行读盘核对（三者均不挂模块分组——design 对齐说明：覆盖读数为 `null`——也不另立文件级章节）；`.dev-team/architecture/config.json` 属模型登记配置（实现相位已按 Q1 裁决 B 落 `ignore`），无单测路径（见 `## 不可测试项 6` / `8`）。

---

## 不可测试项

1. **`Desktop.Views.Architecture` 入口未声明 ⇒ 文件级降级（合法状态，建议补入口）**：`archi_detail Desktop.Views.Architecture` 的 `resolvedEntry = { path: null, absence: "undeclared", problem: "未声明 `entry`（设计阶段）…" }`。本相位按口径降级为源文件级 12 章（`hooks/use-archi-module.ts` / `lib/drift-marks.ts` / `lib/marks.ts` / `lib/surface-usage.ts` / `components/graph/use-relation-graph.ts` / `components/graph/node-relation-graph.tsx` / `components/architecture-panel.tsx` / `components/dashboard/architecture-dashboard.tsx` / `components/dashboard/architecture-node.tsx` / `components/dashboard/api-panel.tsx` / `components/model-info.tsx` / `architecture-view.tsx`）、**零模块级章节**，且 MUST NOT 自行补模型声明或按语言约定推定入口（`index.ts` 是目录导出面事实，不是模型 `entry`）。**建议**：在模型登记面为 `Desktop.Views.Architecture` 写显式 `entry`（或 `entry = "none"` 明说无入口），下一轮登记相位落；本轮只记不改。

2. **契约面缺口：`Desktop.Views.Architecture` 接口定义在盘但留白（`$defs {}` + `properties {}`），无有效契约**：`Desktop/Views/Architecture.schema.json` 436 B、零 op、零具名类型（`assets.interface.abstract = 「接口面留白（schema 在盘且无 op / 无类型）」`）⇒ 测试面按口径退回 `design.md` 公共 API 与类型定义两表。两侧点名：**design 侧** 11 条 —— 公共 API 7 行（`useArchiModule` / `driftMarks` / `rollupGroupMark` / `markSeverity` / `surfaceUsage` / `callersOf` / `useRelationGraph`）+ 类型定义 4 行（`ArchiModuleState` / `ElementDrawerProps` / `InspectorInputs` / `RelationGraphContext`）；**契约侧** 0 条。缺口性质是**判定结论**（前端视图无跨元素契约面、历史留白；`design.md` 明写本相位维持留白、不写 schema），不是漏登记。后果：改 / 新符号的行为只能在文件级直接观察；若将来把公共面升格进 schema，须同批写接口定义并重跑本相位。

3. **`Backend.Shell` 接口定义缺失 ⇒ 无有效契约（一致性核对不适用）**：`.dev-team/architecture/models/Backend/Shell.schema.json` 不在盘（`assets.interface.present = false`、`abstract = 「接口未写（.schema.json 不在盘）」`；`design.md` 对齐说明记「`api = declared` 但 `.schema.json` 不在盘」，`archi_detail` 读数 `api.status = none`，两者对「无有效契约」结论一致）。`design.md` 公共 API 表本组 4 行（`archi_module` / `archi_module_inner` 修改、`archi_relation` / `archi_relation_inner` 删除）无接口定义可对——**design 侧 4 条 vs 契约侧 0 条**，测试面退回 `design.md` 公共 API 表与修改文件表（见 `### Backend.Shell` 章）；缺口登记在案（`schemaMissing` 存量债，本相位不补写）。

4. **`Desktop` 组无测试变更（三件套）**：**修改意图** —— `design.md` 模块 `Desktop` 行明写 `内部实现`（只动载荷语料守卫 `packages/desktop/src/lib/ipc-contract.test.ts`，公开面不变）；**公开面未变的证据** —— 修改文件表仅列该测试文件一行（无 `src/lib/*.ts` 生产文件改动），`api = declared` 而 `Desktop.schema.json` 不在盘（无契约面），`ipc-contract.test.ts` 的语料随动是对生成物 `bindings.zod.ts` 的观察面（归 `Desktop.GeneratedBindings` 两章），不是公开行为变化；**保留的既有测试** —— `packages/desktop/src/lib/ipc-contract.test.ts` 其余既有断言与 `packages/desktop/src/app.test.tsx`（`moduleDetailOf` 沿用 `ArchiModuleDetail` 类型仍可编译、既有断言只查 `archi-canvas` 在场，design 明写不列入清单；若实现相位实测失败按 Q2 处置）原样保留。另注：`Desktop` 不在 proposal `### 涉及模块` 内（design 以模型归属补分组），本相位只登记其测试文件归 `Desktop.GeneratedBindings` 两章，不扩新测试面。

5. **`Desktop.GeneratedBindings` 的 `entry = "none"`（模型显式声明）⇒ 文件级降级（合法终态）**：`resolvedEntry = { path: null, absence: "disabled", problem: null }`、`api = none` ⇒ 无契约面；本相位按口径走文件级两章（`bindings.ts` / `bindings.zod.ts` → `src/lib/ipc-contract.test.ts`）、**零模块级章节**，且 MUST NOT 以「`entry = "none"` 即无测试」略去出线面（AC-6）。**建议**：若模型侧希望该模块可被模块级观察，可改写显式 `entry` / 升 `api`；本轮只记不改。另：`bindings.ts` / `bindings.zod.ts` 是生成物（MUST NOT 手改），`bindings:export` 幂等与 `tsc --noEmit -p tsconfig.zod.json` 通过属执行门禁（`bindings.zod.check.ts` 编译桩零改动只作回归锚），不在单元测试面。

6. **`### 无归属` 与版本纪律（AC-9 / 回溯缺陷 C13 / C14）**：`packages/desktop/package.json` 的 `version` `0.7.98` → `0.7.99`（`tauri.conf.json` 经 `"../package.json"` 跟随、`src-tauri/Cargo.toml` 的 crate 版本行不随动）——仓库无「断言版本号」的测试约定，`package.json` 亦不落任何元素 `path` 覆盖 ⇒ 无单测路径；`openspec/changes/archi-detail-vs-relation-graph-data/**` 的 proposal / design / tasks / specs 增量属规格文本与 change 资产 ⇒ 无单测；`.dev-team/architecture/models/Backend/Core/Archi.schema.json` 与 `Archi.md` 契约资产由 `Backend.Core.Archi` 章「契约资产同源」用例行读盘核对（不另立文件级章节；C14 的「名字级两桶」不变量改口同在该行核对）；`.dev-team/architecture/models/Desktop/Views/Architecture.md`（C13 回溯缺陷修补：模块文档随动，`models/**` 元素归属 = `null`、按覆盖读数归 `### 无归属`）由 `Desktop.Views.Architecture` 的 `components/architecture-panel.tsx` 章「模块文档随动读盘核对」用例行读盘核对（不另立文件级章节、不挂 `Desktop.Views.Architecture` 分组），且**接口面留白维持——不写 `.dev-team/architecture/models/Desktop/Views/Architecture.schema.json`**；`.dev-team/architecture/config.json`（实现相位已按 Q1 裁决 B 增一条 `ignore`：`from = "Backend.Shell"` / `to = "Backend.Core.Archi"` / `checks = ["apiRelationMismatch", "undeclaredApi", "unusedDeclaration"]`）属模型登记配置，无单测路径，由执行期 `archi_check` 读盘核对（`suppressed` 31 → 34 为预期增量、`errors` / `apiErrors` / `structuralErrors` 空、`artifacts` 三列全空；见 `## 不可测试项 8`）；本变更不涉及应用配置键（`config.schema.json` / `KNOWN_KEYS` / `TestFramework` 零改动）。C14 的两处源码注释（`crates/core/archi/src/drift/mod.rs` 的 `declared_names` doc、`src/views/architecture/components/architecture-panel.tsx` 的 `exemptKinds` 注释）属实现相位落笔的纯注释改口（零行为改动、无独立单测面），分别由 `Backend.Core.Archi` 章「`api/naming.rs` / `drift/mod.rs` 两消费面措辞」行与 `components/architecture-panel.tsx` 章「源码自证锚」行覆盖。

7. **AC-3 / AC-4 的仓库读数与连带读数（不是单元测试面）**：`assets.topology.out/in` 实测读数（`Backend.Core` 0/0 → 0/7、`Backend.Infra` 0/0 → 8/1、`Desktop.Views` 0/0 → 9/1、`Desktop.Components.Agent` 6/7 → 5/7）与 `surfaceUsage` 连带读数（`Desktop.Components.Standard` 入向 0 → 12 组、`Desktop.Components.Agent` 7 → 7 不变）是对本仓真实语料的读数；单元测试面用临时根合成语料设计行为（`dto_test.rs` 的 `out/in` 组数行、`surface-usage.test.ts` 的组粒度行），真实仓库读数由执行期 `archi_module` / `archi_check` 与实现批实测核对，不写进单测。

8. **AC-8 判据零改动 / AC-9 拓扑零改动与门禁读数**：结构诊断 11 类（不新增 `DependsOnDescendant`）、`ArchiDriftKind` 十值、`ArchiApiFindingKind` 十一值、`EdgeMark` 四值、drift 规则与门禁 `passed` 读数不变、`archi_check` 不新增 `errors` / `apiErrors` / 结构错、`artifacts` 三列全空、模型声明 `.dev-team/architecture/graph/model/*.toml` 逐字不动（零新元素 / 零新边 / 零 `kind` 改动）——均为静态与 `archi_check` 事实读数（`reports/` 留痕 + 既有词汇回归锚 `drift/report_test.rs` / `tests/vocabulary_test.rs`），不设独立单测。另注：`design.md` Q1 已裁决为**相位内 B**（与 AC-9 一致）——模型声明文件逐字不动；`Backend.Shell → Backend.Core.Archi` 的 `types` 登记清单差异（去 `ArchiModuleDetail` / `ArchiRelationDetail`、加 `ArchiModulePage`）由 `.dev-team/architecture/config.json` 增一条 `ignore`（`checks = ["apiRelationMismatch", "undeclaredApi", "unusedDeclaration"]`）压制进 `suppressed`（31 → 34 为预期增量）；实测 `errors` / `apiErrors` / `structuralErrors` 全空、`artifacts` 三列全空。「解锁后按 A 翻面（只换 `types` 名单）、回收 ignore、复读归零」记为后续债务，不在本 change 实现批执行；不影响本相位测试面。

9. **AC-7 的规格文本与模块文档面**：`openspec/specs/desktop-archi-agent/spec.md` 两处「一跳邻居」措辞随 delta 归档合并、`openspec/changes/**` 自身文稿措辞——属规格文本，无单测路径；`Archi.md` 面地图三行已按 C6 落在盘，由 `Backend.Core.Archi` 章契约资产同源行读盘核对（源码 / 文档文本，非业务逻辑单测）；`Archi.schema.json` 三处 description 与 `resolve` op description 亦由该行核对。另：`.dev-team/architecture/models/Desktop/Views/Architecture.md`（C13 模块文档随动，非 AC-7）归 `### 无归属`，其读盘核对行在 `components/architecture-panel.tsx` 章（见 `## 不可测试项 6`）；`Archi.md` 的 C14 不变量改口（「名字级两桶」，归 `### 无归属`，非 AC-7）同由 `Backend.Core.Archi` 章契约资产同源行读盘核对（见 `## 不可测试项 6`）。

10. **删除文件不纳入被测范围**：`packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx`、`relation-info.test.tsx`、`use-archi-relation.ts`、`use-archi-relation.test.ts` 整件删除（AC-5）。按口径删除文件不设测试单元、不立章节；删除事实与零残留引用由 `architecture-panel.test.tsx` / `architecture-panel.tsx` 的源码自证行（`relation-info` / `use-archi-relation` 零命中）与 `use-archi-module.ts` / `architecture-dashboard.tsx` 的零 `useArchiRelation` 断言旁证；删除本身无需单测。

11. **`### 禁止修改文件`（零改动面）**：`Backend.Infra.ArchiRuntime`（`./packages/desktop/src-tauri/crates/infra/archi/` 10 文件）、`Backend.Core.Foundation`（`./packages/desktop/src-tauri/crates/core/foundation/` 13 文件）、`Desktop.Views.Changes`（`./packages/desktop/src/views/changes/` 68 文件，含 Q2 提及的 `change-detail-view.test.tsx`）、`Desktop.Views.Changes.Flow`（`./packages/desktop/src/views/changes/flow/` 30 文件，含 Q2 提及的 `run-control-panel.test.tsx`）逐字零改动（`design.md` 对齐说明：`archi_module` 新应答与两处夹具不同形，见 Q2——预计零改动可过，若实现失败走 Q2 最小例外裁决，MUST NOT 自行纳入变更清单）⇒ 无测试单元；`Desktop.Views.Changes` / `Flow` 的既有测试只作既有回归，不因本变更新增断言。

12. **执行门禁（非单元测试）**：`pnpm run bindings:export` 幂等与生成物零手改（`git diff` 复核）、`tsc --noEmit -p tsconfig.zod.json` 通过、`cargo check` / `cargo clippy`、`pnpm check`（`vp check` + `knip`：若 `knip` 报 `rollupGroupMark` / `markSeverity` 仅测试引用，说明面板没接上，回实现阶段修）、`cargo nextest` / `vp test` 全绿跑动——均属静态检查与执行门禁跑道，不在本相位测试设计内复制命令串。
