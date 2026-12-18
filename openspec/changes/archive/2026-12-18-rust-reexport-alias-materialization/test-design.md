# 测试设计: rust-reexport-alias-materialization

> **输入**: `proposal.md`（`### 涉及模块` 4 项 + `### 禁止修改模块` 3 项 + AC-1–AC-10 + 决策 D1–D15 + 风险表）、`design.md`（C1–C10、DD1–DD15、模块分组 7 个（含 Q1 裁决 (A) 补入的 `Backend.Shell` 模块组 7）+ `### 无归属` + `### 禁止修改文件` + `### 配置` + Q1 裁决 (A) / Q2、变更清单「公共函数 / API」与「类型定义」两表 + 契约资产表）、五份 delta spec（`desktop-archi-api` / `desktop-archi-api-check` / `desktop-archi-agent` / `desktop-archi-canvas` / `desktop-ipc-type-bindings`，各含 `#### Scenario:` 与 `## Module Contract`）。本文件为修订版（在上一版基础上按 `design.md` 的 Q1 裁决 (A) 补 `### Backend.Shell` 模块级章节、刷新 AC-8 落位与 `## 不可测试项 5`）。
> **范围**: 只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写覆盖率归因。
> **性质**: 三块规则能力（Rust 取数器 reexport 别名物化 / op reexport 契约词汇与写闸 / 生成物与知识面）+ 一块接口面展示（`dto` 读面 + 前端公共面与抽屉）+ 出线 DTO / 绑定再生。判据语义零改动（`apiMissing` / `apiUndeclared` / `apiRelationMismatch` / `severity` / `category_of` 不动；`apiRefMissing` 只扩射程）、拓扑零改动、零新增元素 / 零新增边。
> **测试框架与测区（实测）**:
> - 后端 Rust workspace（`crates/core/archi` / `crates/infra/agent`）：crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块尾部 `#[cfg(test)] mod <名>_test;` 挂载（`api/mod.rs` 挂 `api/{check,contract,mod,schema}_test.rs`，`api/emit/mod.rs` 挂 `emit/{mod,rust,ts}_test.rs`，`api/extract/mod.rs` 挂 `extract/{mod,rust,ts}_test.rs`，`lib.rs` 挂 `lib_test.rs` / `dto_test.rs` 等；`agent` 的 `src/lib.rs` 与 `sdk/mod.rs` 同款挂法）；集成面落 `crates/core/archi/tests/{golden_test,vocabulary_test,perf}.rs`。断言一律 `assert!` / `assert_eq!` 带中文失败消息；中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；`core/archi` 无 `tempfile` dev-dep，用 `std::env::temp_dir()` 自建 RAII `TempDir`（`TempDir::new(tag)` / `write(relative, content)` 形态），`infra/agent` 用 `tempfile::TempDir`；源码自证用 `include_str!`（`rust_test.rs` 的 `include_str!("rust.rs")`）。测试文件扩展名 `.rs`。
> - 前端 `packages/desktop/src`：`vite-plus/test`（`vp test`）——`describe` / `it` / `it.each` / `expect` / `vi` 自 `vite-plus/test` 导入，`@testing-library/react` + jsdom；测试文件与源同目录、后缀 `*.test.ts` / `*.test.tsx`（`describe` / `it` 中文标题）。Tauri IPC（`@tauri-apps/api/core` 的 `invoke`）是**进程边界**替身：`vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }))` + `vi.hoisted`，按命令名分发（`read_file` 返回 `{ content, stat, offset, nextOffset, truncated, encoding }` 切片）；组件查询只用 `data-testid` / `data-*`；`ipc-contract.test.ts` 以 `readFileSync` + zod schema 断言生成物形状与键序（`Object.keys(ArchiInterfaceAssetSchema.shape)` 逐键断序）；`api-panel.test.tsx` 的 fixture `asset(overrides: Partial<ArchiInterfaceAsset>)` 是**覆盖式叠加**（基座 `present: true` + 三组非空 + `categories` 非空）。
> **契约资产核对（`design.md` 变更清单）**:
> - `Backend.Core.Archi`：接口定义 `.dev-team/architecture/models/Backend/Core/Archi.schema.json` **在盘**（188 267 B）：`ops` **9 条**（`is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`）；`$defs` **156 条**（113 object + 34 enum + 9 opaque（trait / 状态私有）；无纯 `$ref`，无`$defs` 内纯引用别名）；`properties` **45 键** = 9 op + 36 类型导出 `$ref`（纯引用）。本相位已按 design 落好：`$defs.ArchiReexportAlias`（新增）、`$defs.OpReexport`（新增）、`$defs.ArchiInterfaceAsset.reexportedAs`（+ `required`）、`$defs.Contract.op_reexports`（+ `required`）、`$defs.ContractOp.reexport`（`anyOf` `OpReexport` / `null`）、`$defs.ArchiApiFindingKind` 的 `apiRefMissing` 描述句补射程句；`properties` 45 键零增删。生成物 `crates/core/archi/src/lib.i.rs` 已由 `archi_contract(action = "generate")` 重生成（生成物，**不进**待测功能取数面）。模块文档 `Archi.md` 在盘（`assets.doc.present = true`）、本批零 diff。
> - `Backend.Infra.AgentRuntime`：接口定义 `.dev-team/architecture/models/Backend/Infra/AgentRuntime.schema.json` **在盘**（18 126 B；9 op + 10 `$defs` = 19 条；`properties` 19 键 = 9 op + 10 类型导出 `$ref`），本批**零 diff**；模块文档 `AgentRuntime.md` 在盘（零 diff）；知识骨架 `src/archi-knowledge.md` 本批改动（两句 + 体量重冻）。
> - `Desktop.Views.Architecture`：接口定义 `.dev-team/architecture/models/Desktop/Views/Architecture.schema.json` 在盘但**留白**（436 B，`$defs {}` + `properties {}`，`assets.interface.abstract = 「接口面留白（schema 在盘且无 op / 无类型）」`）⇒ **无有效契约**；模块文档 `Views/Architecture.md` 在盘（零 diff）；本批不写 schema。
> - `Desktop.Views.Changes` / `Desktop`：`api = declared` / `api = none`，`.schema.json` 均不在盘（历史缺失）；`entry` 均**未声明**（`absence = undeclared`）；design 以模型归属补分组（不在 proposal `### 涉及模块` 内），只有测试夹具编译随动。
> - `Desktop.GeneratedBindings`：`api = none`（无接口定义）；`entry = "none"`（`resolvedEntry.absence = "disabled"`）；生成物 `bindings.ts` / `bindings.zod.ts` 实现相位经 `bindings:export` 再生（本相位不读生成物取数）。
> - `Backend.Shell`：接口定义 `.dev-team/architecture/models/Backend/Shell.schema.json` **不在盘**（`api = declared`，历史缺失）、模块文档 `Shell.md` 不在盘 ⇒ **接口面留白 / 无可用契约**；本批只改其测试文件 `bindings/mod_test.rs` 的清单 / 字段断言（Q1 裁决 (A) 的唯一窄例外，`design.md` 模块组 7）、零生产代码改动、`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零变化；`design.md` 公共函数 / API 与类型定义两表零本组行（HTML 注释明写零公开函数变化、零类型变化）。
> - 模型声明 `.dev-team/architecture/graph/model/*.toml` **零改动**（拓扑零改动）；`.dev-team/architecture/config.json` 三条 `apiRelationMismatch` 豁免逐字不动；`### 无归属` 的 `packages/desktop/package.json` 版本行、`openspec/changes/**` 规格增量均无测试单元（见 `## 不可测试项`）。
> **一致性核对（契约面 ⇄ `design.md`，过程 3）**:
> - `Backend.Core.Archi`：接口定义可解析且非空（**9 op / 156 具名类型 = 165 条**）= **有效契约**，与 `design.md` **一致**。design「类型定义」新增 / 修改 5 条逐一命中 `$defs`：`ArchiReexportAlias`（新增）↔ `$defs.ArchiReexportAlias`（`name` / `element` / `alias` + `required`）；`ArchiInterfaceAsset`（修改）↔ `$defs.ArchiInterfaceAsset.reexportedAs`（`$ref` `ArchiReexportAlias` 数组）+ `required` 追加 + `ops` 描述扩面；`OpReexport`（新增）↔ `$defs.OpReexport`（`target_fqn` / `op` + `required`）；`Contract`（修改）↔ `$defs.Contract.op_reexports`（`additionalProperties: $ref OpReexport`）+ `required` 追加；`ContractOp`（修改）↔ `$defs.ContractOp.reexport`（`anyOf [OpReexport, null]`）；`ArchiApiFindingKind` 词面零改动、`apiRefMissing` 描述句与 `drift/report.rs` doc 同句已同步。反向核对：接口定义本次新增 / 修改条目在 `design.md` 均有说明（DD6 / DD8 / DD11 / DD12 / AC-5）。「公共函数 / API」7 行：2 行「进契约」（`Contract::from_schema` → `Contract.op_reexports` / `ContractOp.reexport` / `OpReexport`；`module_detail` → `ArchiInterfaceAsset.reexportedAs`）两侧在盘；4 行「不适用（模块内）」（`extract_file` / `extract_crate` / `render`（Rust）/ `render`（TS））+ 1 行「接口面留白 / 无可用契约」（`validate_schema`）不入 `properties` 键面（design 口径：45 键零增删，补键会搅动 `properties` 计数与既有判据读数、超出 AC）⇒ 无被误标修改而契约缺项的条目 ⇒ **一致性核对通过**；留白登记 `## 不可测试项 3`。
> - `Backend.Infra.AgentRuntime`：接口定义在盘（9 op / 10 类型），本批零 diff；`design.md` 两表**零本组行**（HTML 注释明写零公开函数 / 零类型改动）⇒ 两侧零差异，**一致性核对通过**。
> - `Desktop.Views.Architecture` / `Desktop.Views.Changes` / `Desktop.GeneratedBindings` / `Desktop`：接口面留白或 schema 缺席 ⇒ 无有效契约，双向核对不适用；`Views.Architecture` 的 design 侧 6 条 vs 契约侧 0 条登记 `## 不可测试项 2`。**`$defs` 内新增条目（`ArchiReexportAlias` / `OpReexport`）不以生成物或 grep 源码导出声明替代取数**。
> - `Backend.Shell`：接口定义不在盘（`api = declared` 历史缺失）⇒ 无有效契约；`design.md` 公共 API / 类型定义两表**零本组行**（公开面零变化、只改测试文件 `bindings/mod_test.rs`）⇒ 双向核对不适用、两侧零差异，**一致性核对通过**；留白登记 `## 不可测试项 5`（Q1 已裁决 (A)，该模块仅 AC-8 的测试断言随动面）。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi`（`kind = package`、修改意图 `新增行为`） | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **有效契约且一致**（`Archi.schema.json` 9 op / 156 具名类型 = 165 条；新增 / 修改 5 条 = `ArchiReexportAlias` / `OpReexport` / `ArchiInterfaceAsset` / `Contract` / `ContractOp`，其余 160 条为回归口径条目）+ `design.md` 公共 API 表 7 行（2 行进契约、4 行模块内、1 行接口面留白见 `## 不可测试项 3`） | **模块级（恰一个章节）** | 入口同级 `…/core/archi/src/lib_test.rs` + 既有 sidecar / 集成测试：`src/api/extract/rust_test.rs`（改 + 新）、`src/api/schema_test.rs`（新）、`src/api/contract_test.rs`（新）、`src/api/check_test.rs`（新 + 随动）、`src/api/mod_test.rs`（新）、`src/api/emit/rust_test.rs`（新）、`src/api/emit/ts_test.rs`（新）、`src/dto_test.rs`（新）、`src/drift/report_test.rs`（回归）、`tests/vocabulary_test.rs`（回归）、`tests/golden_test.rs`（回归） |
| `Backend.Infra.AgentRuntime`（`kind = package`、修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | **有效契约且一致**（`AgentRuntime.schema.json` 9 op / 10 具名类型 = 19 条，本批零 diff ⇒ 全量回归口径）+ 模块内面（`archi-knowledge.md` 两句 + 体量四数重冻；`archi_detail` 读面 `ops` 扩面 + `reexportedAs`） | **模块级（恰一个章节）** | 入口同级 `…/infra/agent/src/lib_test.rs`（回归锚）+ `…/infra/agent/src/archi_knowledge_test.rs`（改：体量重冻 + 两句断言）+ `…/infra/agent/src/sdk/archi_tool_test.rs`（新：`assets.interface` 扩面行）+ `…/infra/agent/src/sdk/mount_test.rs`（回归：描述面零改动） |
| `Desktop.Views.Architecture`（`kind = module`、修改意图 `新增行为`） | **未声明**（`resolvedEntry.path = null`、`absence = "undeclared"`、`problem` 非空） | 接口面留白（空 schema）⇒ **无有效契约**；测试面取 `design.md` 公共 API 表 4 行（`interfaceItemDetail` / `resolveRefTarget` / `ApiItemDrawer` / `ApiPanel`）+「类型定义」2 行（`InterfaceItemDetail` / `ApiItemDrawerProps`）+ 文件公开导出；缺入口 ⇒ 被迫降级为**文件级**（记「建议补入口」，本相位 MUST NOT 补模型声明） | **文件级（被迫降级）**：7 章（3 处改动源文件章节 + 4 份夹具随动测试文件章节；`api-panel.test.tsx` 同承 `api-item-drawer.tsx` 与 `api-panel.tsx` 两章），**零模块级章节** | 按源同目录同主干：`lib/interface-detail.ts` → `lib/interface-detail.test.ts`；`components/dashboard/api-item-drawer.tsx` → `components/dashboard/api-panel.test.tsx`；`components/dashboard/api-panel.tsx` → `components/dashboard/api-panel.test.tsx`；`components/architecture-panel.tsx` → `components/architecture-panel.test.tsx`（既有，夹具补）；`architecture-view.tsx` → `architecture-view.test.tsx`（既有，夹具补）；`lib/surface-items.ts` → `lib/surface-items.test.ts`（既有，夹具补）；`hooks/use-archi-module.ts` → `hooks/use-archi-module.test.ts`（既有，夹具补） |
| `Desktop.GeneratedBindings`（`kind = module`、`entry = "none"`、`api = none`） | `resolvedEntry = { path: null, absence: "disabled", problem: null }`（模型**显式**声明无入口） | 无契约面（`api = none`）⇒ 测试面取文件公开导出（`design.md` 修改文件表：`ArchiReexportAlias` 新类型 + `ArchiInterfaceAsset.reexportedAs` 字段）；生成物不进入待测功能取数面 | **文件级（降级；`entry = "none"` 为模型显式声明 ⇒ 记「建议补入口」）** | `packages/desktop/src/types/generated/bindings.ts` → `packages/desktop/src/lib/ipc-contract.test.ts`；`packages/desktop/src/types/generated/bindings.zod.ts` → `packages/desktop/src/lib/ipc-contract.test.ts`（`bindings.zod.check.ts` 编译桩零改动，回归锚只读） |
| `Desktop.Views.Changes`（design 以模型归属补分组；**不在 proposal `### 涉及模块`**） | **未声明**（`absence = "undeclared"`；`api = declared` 而 schema 不在盘） | 无（公开面零变化；仅测试夹具编译随动 `reexportedAs: []`） | 文件级（既有，回归适配；零新增断言） | `packages/desktop/src/views/changes/change-detail-view.tsx` → `packages/desktop/src/views/changes/change-detail-view.test.tsx` |
| `Desktop`（design 以模型归属补分组；**不在 proposal `### 涉及模块`**） | **未声明**（`absence = "undeclared"`；`api = none`） | 无（公开面零变化；仅测试夹具编译随动 + 键序断言随 `Desktop.GeneratedBindings` 两章观察） | 文件级（既有，回归适配；零新增断言） | `packages/desktop/src/app.tsx` → `packages/desktop/src/app.test.tsx`（`src/lib/ipc-contract.test.ts` 的断言随 `Desktop.GeneratedBindings` 两章，章节右侧已列） |
| `Backend.Shell`（`kind = module`、修改意图 `内部实现`；Q1 裁决 (A) 补入，模块组 7；**不在 proposal `### 涉及模块`**） | `packages/desktop/src-tauri/src/lib.rs`（`resolvedEntry.path` 有值、`absence = null`、`problem = null`） | 无有效契约（`api = declared` 而 `Shell.schema.json` 不在盘）；`design.md` 公共 API / 类型定义两表**零本组行**（公开面零变化）；测试面取 `design.md` 修改文件表 `bindings/mod_test.rs` 行（AC-8 既有断言随动）+ `desktop-ipc-type-bindings` 的「清单守卫对拍」场景 + 文件公开导出 | **模块级（恰一个章节）**：`bindings/mod_test.rs` 为模块内测试文件，**不另立文件级章节**（右侧列出） | 入口同级 `packages/desktop/src-tauri/src/lib_test.rs`（回归锚）+ `packages/desktop/src-tauri/src/bindings/mod_test.rs`（改：`DTO_TYPES` / `ARCHI_DTO_TYPES` 清单 +1、长度断言 `120 → 121`、`archi三资产四类型逐名出线` 十键断言） |
| `### 无归属`（`Archi.schema.json` 契约资产 / `openspec/changes/**` / `packages/desktop/package.json`） | — | 无 | **无测试单元**：`Archi.schema.json` 由 `Backend.Core.Archi` 章「契约同源」用例行核对（契约资产，不设文件级章节）；change 规格资产与版本行为文件读数（`## 不可测试项 6`） | — |

> **测试面与落点的唯一表达**: 三个入口已声明模块（`Backend.Core.Archi` / `Backend.Infra.AgentRuntime` / `Backend.Shell`）**各恰一个**模块级章节，右侧首项均为入口同级 `lib_test.rs`（`Backend.Shell` 另含模块内测试文件 `bindings/mod_test.rs`，其修改意图虽为 `内部实现`，但 AC-8 明确要求既有断言随动 ⇒ 不是「无测试变更」）；`Desktop.Views.Architecture`（入口未声明）、`Desktop.GeneratedBindings`（`entry = "none"`）、`Desktop.Views.Changes` / `Desktop`（入口未声明、补分组）**零模块级章节**，全部按文件级章节（左侧写源文件路径）登记。模块内文件（`api/extract/rust.rs` / `api/schema.rs` / `api/contract.rs` / `api/naming.rs` / `api/check.rs` / `api/mod.rs` / `api/emit/rust.rs` / `api/emit/ts.rs` / `drift/report.rs` / `dto.rs` / `lib.i.rs` / `archi-knowledge.md` 等）**MUST NOT** 另立文件级章节，登记在 `## 间接覆盖`。
> **降级说明（合法状态，不是终态）**: `Desktop.Views.Architecture` 入口未声明 ⇒ 本模块本次**零模块级章节**，源文件级章节 7 章（3 处改动源文件章节 + 4 处夹具随动章节；`api-panel.test.tsx` 同承 `api-item-drawer.tsx` 与 `api-panel.tsx` 两章）；`index.ts` 是元素目录的导出面事实，**不是**模型 `entry`，MUST NOT 据此推定模块级单元。`Desktop.GeneratedBindings` 的 `entry = "none"` 是模型显式声明（`absence = disabled`）⇒ 同样文件级。两处均记「建议补入口」在 `## 不可测试项 1` / `4`（本相位 MUST NOT 自行补模型声明）。本变更不属 test-only 补测（公开面有新增行为）⇒ 「无测试变更」不适用。
> **范围越界面（回归适配的收录理由）**: proposal `### 涉及模块` 只有 4 项（`Backend.Core.Archi` / `Backend.Infra.AgentRuntime` / `Desktop.Views.Architecture` / `Desktop.GeneratedBindings`）；design 以模型归属补出 `Desktop.Views.Changes` / `Desktop` 两组，并以 **Q1 裁决 (A)** 把 `Backend.Shell` 的 `bindings/mod_test.rs` 立为 AC-8 的唯一窄例外（从 `### 禁止修改文件` 排除、以模型归属入变更清单——模块组 7 `Backend.Shell`，其余 49 个 `src-tauri/src/**` 文件仍逐字零改动）。`Desktop.Views.Changes` / `Desktop` 两处**只改测试夹具 / 键序断言**（`ArchiInterfaceAsset` 新增**必填**字段 `reexportedAs` ⇒ TS2741 编译必红，`design.md` 对齐说明明写「属 AC-8 的机械随动，不是新行为、不是新测试用例」）；收录口径：**只补夹具、零新断言**（断言行逐条保持不变、记 `回归`；夹具行记 `修改`），不把这两组扩成新测试面；`src/lib/ipc-contract.test.ts` 的 `ArchiReexportAliasSchema` 新断言归 `Desktop.GeneratedBindings` 两章（`reexportedAs` 出线面是 AC-8 的范围）。`ipc-contract.test.ts` 同时位于 `Desktop` 的 `path` 内，其断言随 `bindings.zod.ts` 章登记，不另立重复章节。`Backend.Shell` 的 `bindings/mod_test.rs` 只收录 AC-8 明列的四处既有断言随动（清单各 +1 / 长度断言 / 十键断言与文案），不改 AC-8 口径、不扩范围。
> **取数面边界**: 待测功能派生源只到接口定义（`Archi.schema.json` 9 op + 156 `$defs`；`AgentRuntime.schema.json` 9 op + 10 `$defs`）与 `design.md` 公共 API 两表 / 修改文件表 / 架构组件 / DD（及文件公开导出）。接口定义是手写真相，MUST NOT 用 grep 源码导出声明替代取数；生成物（`lib.i.rs` / `bindings.ts` / `bindings.zod.ts` / `bindings.zod.check.ts`）**不进入**待测功能的派生面，生成物只在**用例的观察面**上被读（`readFileSync` / `include_str!` / 响应 JSON）。**用例条件**取 `design.md`（DD1–DD15、C1–C10、修改文件表、数据模型、风险表）与五份 delta spec 的 `#### Scenario:`，接口定义只作条目派生与接口面描述。`Backend.Shell` 无有效契约且公共 API 两表零本组行 ⇒ 待测功能取 `design.md` 修改文件表 `bindings/mod_test.rs` 行（AC-8 四处既有断言随动）与 `desktop-ipc-type-bindings` 的「清单守卫对拍」场景，仍不 grep 源文件导出、不虚构条目。
> **夹具口径**: `api-panel.test.tsx` 的 `asset(overrides)` 缺省基座须补 `reexportedAs: []`（新必填字段）；新用例按需覆写 `reexportedAs: [{ name, element, alias }]`。`architecture-panel.test.tsx` 的 `interfaceOf(overrides)` 缺省「不在盘」语义不变、补 `reexportedAs: []`；`architecture-view.test.tsx` / `change-detail-view.test.tsx` / `app.test.tsx` 的 `interfaceAsset()`、`surface-items.test.ts` 的 `asset()`、`use-archi-module.test.ts` 的 `detailOf()` 的 interface 字面量一律补 `reexportedAs: []`（返回标注为 `ArchiInterfaceAsset` / `ArchiModuleDetail` ⇒ 缺必填字段即 TS2741）。`ipc-contract.test.ts` 的 `interfaceAsset()` 补 `reexportedAs: []`，`ArchiInterfaceAssetSchema.shape` 键序断言由 9 键改 10 键（`reexportedAs` 追加在 `abstract` 之后）。
> **迭代类型词汇**: `新增`（本变更引入的断言面）/ `修改`（既有断言换面或同批随动）/ `回归`（断言语义不变的对照与零改动反向锚）。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 10 条 AC（AC-1…AC-10）；每条都必须在此出现；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **取数器物化**：`pub use ask::validate as ask_validate;`（crate 根）/ 模块 entry 的别名 / 内联 `mod a { pub mod b { pub fn f() {} } }` + 根 `pub use a::b::f as g;` / `#[path]` 模块 / 目录 `mod op;` 五种形态各物化为 External 符号且参数 / 返回克隆自目标；私有模块里的 `pub use … as` 为 CrateOnly；`#[cfg(test)]` 树内为 TestOnly（`apiMissing` 看不见）；别名链两跳 / `super::` / `self::` / 前导 `::` 可解；不可解析路径（`pub use ghost::f as g;`）静默跳过零符号零 panic；边界命中的模块子树不进父导出集而名字表可解；内联 mod 双递归钉点 `inner.len() == 2 → 1` | `Backend.Core.Archi`（模块级；`api/extract/rust_test.rs`；`TestOnly` 与 `apiMissing` 的联动面在 `api/check_test.rs`） |
| AC-2 | **契约反证**：契约 op 写 `validate` 而代码只有别名 `ask_validate` ⇒ 仍 `apiMissing`（不按名撞运）；声明 op reexport 键（`properties.ask_validate` = op 指针）后该键零 `apiMissing`；正反两例在 `check_test.rs` 以 `extract_element` 真实抽取的 fixture 上锁死 | `Backend.Core.Archi`（模块级；`api/check_test.rs` + `api/contract_test.rs`） |
| AC-3 | **op 指针写闸**：合法 `"properties.<别名>": { "$ref": "<rel><叶段>.schema.json#/properties/<op>" }` 过写闸（`<op>` 过 `is_identifier`，文件部分逐字等于 `ref_relative`）；fragment 非 `#/properties/<op>`（含 `#/<op>`、`#/$defs/<名>`）、前缀不逐字、写进 `$defs` 条目或值位 ⇒ `ApiError` 零落盘；写闸错误文案给出三形态出路（`x-function` / 本文件 `#/$defs/<名>` / 同 crate 子元素 `<rel>.schema.json#/properties/<op>`）；构造器名别名（`new` / `default` / `build` / `empty` / `never` / `open` / `from_*` / `with_*`）⇒ `Err` 且文案点名别名与出路，普通名（`ask_validate`）⇒ `Ok` | `Backend.Core.Archi`（模块级；`api/schema_test.rs` + `api/contract_test.rs`） |
| AC-4 | **生成物**：reexport op 在 `.i.rs` 出 `pub type AskValidate = crate::ask::Validate;` + witness `const _: AskValidate = super::ask_validate;`；在 `.i.ts` 出 `export type { Validate as AskValidate } from '<specifier>';`；`module_path` / specifier 查表缺席时渲染器降级为 `// 透传自 …` 注释（不 panic）；无子元素（同 element）场景退化为常规 `pub type <F> = fn(…) -> …;` + witness；`cargo check` 与 `tsc --noEmit` 通过 | `Backend.Core.Archi`（模块级；`api/emit/rust_test.rs` / `api/emit/ts_test.rs` + `api/mod_test.rs` 的 `module_refs` 目标来源）；`cargo check` / `tsc --noEmit` 属执行门禁（`## 不可测试项 9`） |
| AC-5 | **判据零改动对拍**：`ArchiApiFindingKind` 仍十一值、`severity` / `category_of` / 两支求值序 / 报告结构逐字不变；唯一射程变化是 `apiRefMissing` 扩到 `properties` 层外部 op 指针并判目标类别须 Function；`apiUndeclared` 名字去重（`Report / Report` → `Report`）；本仓 `apiRelationMismatch` / `apiMissing` 读数不因本变更新增；D3 接受的三条 warn 在案留痕（Archi `DiagnosticKind`、Archi `Report`；Workflow `BootstrapProject`）且不改架构模型 / 导出代码 | `Backend.Core.Archi`（模块级；`api/check_test.rs` + `drift/report_test.rs` + `tests/vocabulary_test.rs`）；仓库读数与三条 warn 留痕见 `## 不可测试项 7` |
| AC-6 | **接口面展示**：`archi_detail` 的 `assets.interface.ops` 含 op reexport 键；`reexportedAs` 恰一跳（父链命中 / 非父链不命中 / `$defs` 类型透传同表命中）；公共面 function 组显示 `ask_validate` 条目（`kind = function`）；0 引用且有别名时行内呈再导出徽章（不裸显「引用 0」）；抽屉被引用页签呈 `无直接引用；经 <element>.<alias> 再导出` 且导出方可点跳转（零新增 invoke）；抽屉属性 / 签名页签对 `function-ref` 顺 `$ref` 读子 schema 显真签名 + `透传自 <target>`，读不到降级 `透传引用 <target>`；`surface-usage.ts` / `surface-items.ts` 零改动 | `Backend.Core.Archi`（模块级；`dto_test.rs` + `api/mod_test.rs`）；`Backend.Infra.AgentRuntime`（模块级；`sdk/archi_tool_test.rs`）；`Desktop.Views.Architecture`（文件级 7 章：`lib/interface-detail.ts` / `components/dashboard/api-panel.tsx` / `components/dashboard/api-item-drawer.tsx` / `lib/surface-items.ts` 章 + 回归适配章 `components/architecture-panel.tsx` / `architecture-view.tsx` / `hooks/use-archi-module.ts`（仅夹具补 `reexportedAs: []`、零新断言）） |
| AC-7 | **知识面与出路句**：`archi-knowledge.md` 补 op reexport 形态与跨元素复用类型生成形态两句（零围栏、零 `<>` 占位、零 `[element."` / `kind = ` 行首、零诊断词）；骨架 / 全文两精确值与两门限文案按实测同批重冻（门限 9020 / 9209 与派生段 189 B 不动）；`apiMissing` Rust 出路句含 `pub use <mod>::<原> as <别名>;` 句且 `check_test.rs` 文案断言同批 | `Backend.Infra.AgentRuntime`（模块级；`archi_knowledge_test.rs`）；`Backend.Core.Archi`（模块级；`api/check_test.rs`） |
| AC-8 | **DTO / 绑定**：`bindings:export` 后 `bindings.ts` / `bindings.zod.ts` 含 `ArchiReexportAlias` 与 `ArchiInterfaceAsset.reexportedAs`；`DTO_TYPES` / `ARCHI_DTO_TYPES` 各 +1（`ArchiReexportAlias` 按字典序插入，非尾部追加——尾部追加序断言不动）；`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零变化 | `Backend.Core.Archi`（模块级；`dto_test.rs`）；`Desktop.GeneratedBindings`（文件级：`bindings.ts` / `bindings.zod.ts` → `ipc-contract.test.ts`）；`Desktop` / `Desktop.Views.Changes`（夹具回归适配章）；`Backend.Shell`（模块级；`bindings/mod_test.rs`：`DTO_TYPES` / `ARCHI_DTO_TYPES` 清单各 +1、`DTO_TYPES.len()` 120 → 121、`archi三资产四类型逐名出线` 九键断言改十键——Q1 裁决 (A) 唯一窄例外） |
| AC-9 | **版本纪律**：`packages/desktop/package.json` `version` 按 patch +1（`0.7.97` → `0.7.98`）；`tauri.conf.json` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行不随动 | `packages/desktop/package.json`（`### 无归属`；无单测路径，见 `## 不可测试项 6`） |
| AC-10 | **架构模型零改动**：模型声明文件逐字不动（无新元素 / 无新边 / 无 `kind` 改动）；`archi_check` 不新增结构错与 `apiErrors`；`artifacts` 三列保持全空（`.i` 变更只在 `Backend.Core.Archi` 契约资产落笔之后的正常再生路径） | 模型声明 / `archi_check` 读数（`## 不可测试项 8`）；`tests/golden_test.rs` 语料零漂移回归行 |

---

## 单元测试

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/schema_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/contract_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts_test.rs / packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`api/extract/rust.rs` / `api/schema.rs` / `api/contract.rs` / `api/naming.rs` / `api/check.rs` / `api/mod.rs` / `api/emit/rust.rs` / `api/emit/ts.rs` / `drift/report.rs` / `dto.rs` / `lib.i.rs` 均为模块内文件，**不另立文件级章节**（登记 `## 间接覆盖`）。本章标题即本批测试文件清单的唯一表达（12 份，全部既有：`lib_test.rs` 为入口同级契约同源与出口回归锚；`api/extract/rust_test.rs` 改 + 新；`api/schema_test.rs` / `api/contract_test.rs` / `api/check_test.rs` / `api/mod_test.rs` / `api/emit/rust_test.rs` / `api/emit/ts_test.rs` / `dto_test.rs` 新增断言面；`drift/report_test.rs` / `tests/vocabulary_test.rs` / `tests/golden_test.rs` 回归锚）。

**测试面**：`Archi.schema.json` 在盘、可解析且非空（**9 op / 156 具名类型** = 165 条；`properties` 45 键 = 9 op + 36 类型导出 `$ref`（纯引用，不另立条目）；`$defs` 156 项 = 113 object + 34 enum + 9 opaque（trait / 状态私有，无纯 `$ref`））= **有效契约**，与 `design.md` 一致性核对**通过**（见文首）。按过程 4b 测试面取 `archi_detail` 返回的接口面：**9 个操作与 156 个具名类型逐个映射为 `#### 待测功能` 条目（9 + 156 = 165 条）**，每条在 `#### 用例` 至少一行——既有的 154 op / 类型同样是待测功能条目（回归口径：其接口面描述所述行为，MUST NOT 当回归锚略过）。本次变更的模块内面（`design.md` 公共 API 表 7 行 + 内部接线面 + 修改文件表 + DD1–DD15）另起条目，**不替代**契约面条目。**用例条件**取 `design.md`（DD1–DD15、C1–C6、AC-1–AC-5、数据模型、修改文件表、`## 风险`）与 `desktop-archi-api` / `desktop-archi-api-check` delta 的 `#### Scenario:`。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/api/extract/rust_test.rs`（改 + 新） | 取数器物化全部行为行（根 / 模块 entry / 内联 mod / `#[path]` / 目录 mod 五形态；可见性三判定；别名链 / 路径归一 / 环；不可解静默；边界名字表；内联双递归钉点 `2 → 1`）+ 三条源码锚随动（`syn::parse_file` 3 → 4；visibility 三值合计 17 → 实测；`file形参保持私有` 不变锚）+ 既有回归复跑 |
| `src/api/schema_test.rs`（新） | 写闸 op 指针分支全部行（合法放行 / fragment 非 `#/properties/<op>` / 本地 `#/properties/...` / 前缀不逐字 / `$defs` 与值位拒收 / 构造器名别名拒收 / 三形态出路文案）+ 既有闸回归（`形态恰一键` / `前缀由ref_relative单点决定` / `九闸各自独立可判` / `verify_defs` 等） |
| `src/api/contract_test.rs`（新） | `op_reexport_fragment` / `is_op_reexport` / `from_schema` 分流 / `OpReexport` 形状 / 反查失败跳过 / 链式一跳 / `verify_companions` 排除 op reexport 键 + 既有契约投影回归 |
| `src/api/check_test.rs`（新 + 随动） | AC-2 正反真实抽取 fixture / 声明集含 op reexport 键 / `apiRefMissing` 射程扩 `properties` 层 + 类别判 Function / `apiUndeclared` 名字去重 / `remedies` Rust 出路句追加（TS 零随动）/ `TestOnly` 别名不满足存在性 + 既有判据回归 |
| `src/api/mod_test.rs`（新） | `reexport_aliases_of` 一跳父链扫描全部行（op 指针命中 / `$defs` 透传命中 / 非祖先零命中 / 祖先 schema 缺席与坏 JSON / 字典序 / 零全仓扫描）+ `module_refs` 目标来源含 `op_reexports.target_fqn` 的渲染查表联动行 |
| `src/api/emit/rust_test.rs`（新） | Rust op 段 reexport 分支（`pub type <F> = <module_path>::<op PascalCase>;` + witness 不变 / 同 element 退化 / `module_path` 缺席注释降级 / 转义一行）+ 既有渲染回归 |
| `src/api/emit/ts_test.rs`（新） | TS op 段 reexport 分支（`export type { <op> as <F> } from '<specifier>';` / specifier 缺失注释降级 / 同 element 退化）+ 既有渲染回归 |
| `src/dto_test.rs`（新） | `interface_asset` ops 收集扩面 / `reexported_as` 入参与填充（含 `present = false`、读失败、坏 JSON ⇒ 空数组）/ `ArchiReexportAlias` 形状与线名 / `module_detail` 全字段面 + 既有 `assets` 三态回归 |
| `src/lib_test.rs`（回归锚） | 契约同源行（`Archi.schema.json` 五个新增 / 修改条目与 `dto.rs` / `contract.rs` / `lib.i.rs` 声明副本同名同句；`properties` 45 键 / `$defs` 156 项零增删）+ crate 根出口面零随动行 |
| `src/drift/report_test.rs`（回归锚） | `ArchiApiFindingKind` 十一值 / `ALL: [Self; 11]` / `as_str` / `severity` / `category_of` 逐字不变 + `ApiRefMissing` 描述句与 schema 同文行 |
| `tests/vocabulary_test.rs`（回归锚） | `契约判据十一值三面对拍` / `entry不派生词表且四面封闭` 复跑（AC-5） |
| `tests/golden_test.rs`（回归锚） | 语料未受本变更触动（`tests/corpus/**` 无 `pub use … as` / 内联 mod 形态，金样零漂移）复跑 |

#### 待测功能

**契约面 · 操作（`Archi.schema.json` 的 9 个 `x-function` 键，按 schema 序）**

- `is_identifier()`: ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`）——`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用这一条实现；入参 token，返回 boolean
- `is_fqn()`: 元素 FQN 形态判据——非空、不含路径分隔符与盘符前缀、无空段；FQN 兼作契约资产文件名（叶段）与分层目录段，是落盘路径派生的唯一前置
- `resolve()`: 坐标切片——文件 / 目录 / 元素 FQN → 归属、区域四类、三资产在盘、缺口六类、资产落点、一跳邻居；空模型合法（全归 `null` 并进 `gaps.unowned`）、三组坐标全空拒绝、超上限截断以 `coverage.truncated` 留痕
- `edge_facts()`: 元素对边事实——模型声明（可空）+ 代码实际用到的名字 + 两桶求差 + 命中点 + 取样面大小；未声明元素对同样可查、起点元素不存在才拒绝
- `trace_expand()`: 多跳邻域（1..3 跳）——节点 BFS 层序、同层 FQN 序、边按端点序（同输入逐字节相同）；超节点 / 边上限截断并 `truncated` 留痕、计数位仍是真值
- `trace_path()`: 最短依赖链——找不到链回 `found = false` 报告而不是错误；多解只取一条确定性链、不承诺唯一；起点或终点不存在才拒绝
- `trace_subtree()`: 子树聚合——内部 / 入向 / 出向三类边一次算清（`counts` 真值、清单受上限约束）；根元素不存在即拒绝
- `trace_edge()`: 元素对边事实的拓扑投影——与 `edge_facts` 同一份对账、以元素对为入口；声明缺席回 `declared = null`（不是错误）；起点元素不存在才拒绝
- `load_config()`: 看护配置唯一读面——读 `<archi_dir>/config.json` 并校验（文件缺失即空配置；`ignore` 两级锚点二选一、`checks` 必填非空 21 值且与 arity 匹配、`reason` 必填非空白、锚点在 `known` 内；未知键 / 旧 `pathRules` 拒绝；任一条非法整份拒绝并点名第 N 条）

**契约面 · 具名类型（`Archi.schema.json` 的 156 个 `$defs`，按 schema 序；113 object + 34 enum + 9 opaque（trait / 状态私有），无纯 `$ref`）**

**回归口径条目（150 条，接口面描述所述行为复跑）**

- `ResolveInput`: 坐标查询的入参：三组坐标至少给一组，三组全空由调用方与领域层各自拒（不产出空切片）
- `ResolveReport`: 一份坐标切片：模型规模、本次覆盖读数、逐文件归属、命中元素的三资产与缺口、资产落点、缺口六类、区域四类（键恒在场，空输入下各数组为空）
- `ResolveModel`: 模型规模事实：回答「这份切片出自多大的模型」，供调用方判断读数是否可信
- `ResolveCoverage`: 本次输入的覆盖读数：`files` 是输入真值，其余是按输入算出的分类计数；超上限只截断出线数组，计数位不受影响
- `ResolveMatch`: 单文件的归属事实：`element = null` 即无主（无主是事实，不是错误）
- `ResolveElement`: 单元素的结构与资产事实：调用方凭它判「这个模块的契约面齐不齐」，不必再逐项调详情
- `ResolveEntry`: 入口三态的出线形态：`path` 有值是可用入口；`absence` 标合法缺席的两态；`problem` 标形态非法或不在盘（三字段互斥，最多一者非空）
- `ResolveAssets`: 三份资产的在盘事实：`applicable = false`（`composite` 或无 `path`）时三段恒「无路径、不在盘」，调用方 MUST NOT 把它读成缺口
- `ResolveAsset`: 单份资产的派生路径与在盘事实：`path` 为 `null` 即这份资产对该元素无落点（不适用），与「有落点但不在盘」是两件事
- `ResolveAssetFiles`: 资产落点按四类分组：`model` 是模型声明文件（可多条），其余三份按元素派生
- `ResolveAssetFile`: 单条资产落点
- `ResolveGaps`: 缺口六类（事实数组，零政策位）：每类是该类的元素 FQN 或文件路径，空数组即该类无缺口
- `ResolveNeighbors`: 一跳邻居：只出直接对端，多跳影响面归拓扑面；每侧超上限即截断并置 `truncated`
- `ResolveNeighbor`: 邻居对端（出 / 入同形）
- `ResolveRegion`: 区域四类：`equal` / `inside` / `partial` 是「路径落在查询目录内」的三个方向，`containing` 是「路径包住查询目录」的祖先方向——`containing` 与 `matches` 分列不入 `matches`
- `RegionEntry`: 区域内的元素（`paths` 是命中的 `path` 条目原文，不是归一后的路径）
- `RegionPartial`: 跨区域边界的元素：两份清单合计为该元素的全部 `path` 条目，故调用方据此判「这个元素横跨了两块目录」
- `ExpandRequest`: 多跳邻域查询的入参
- `PathRequest`: 最短依赖链查询的入参
- `SubtreeRequest`: 子树聚合查询的入参：层级容器的直接出入边常为零，聚合读数是它唯一能回答影响面的形态
- `EdgeRequest`: 元素对边事实查询的入参：未声明的元素对同样可查（声明缺席是事实，不是错误）
- `TraceNode`: 拓扑节点：已带 `kind` / `summary` / `path`，调用方不必为邻居再调详情
- `TopologyEdge`: 拓扑边：带模型声明的 `apis` / `types` 两份名字清单，与边事实面的两桶同源
- `FrontierNode`: 收敛点：达到跳数上限仍有未展开边的节点，连同出入度数——调用方据此判「要不要再深一跳」
- `TraceCounts`: 计数位：与三个数组长度对拍；被截断时仍是真值
- `ExpandReport`: 多跳邻域报告：节点按 BFS 层序、同层按 FQN 序，边按端点序——同输入逐字节相同
- `PathReport`: 最短依赖链报告：找不到链回 `found = false`（缺席是事实，不是错误），多解只取一条确定性链、不承诺唯一
- `SubtreeEdges`: 子树三类边清单（每类受上限约束；真值见 `SubtreeCounts`）
- `SubtreeCounts`: 子树三类边计数：不受清单上限影响，故它是唯一可用于「影响面多大」的读数
- `SubtreeReport`: 子树聚合报告：节点是自身加全部后代（严格 FQN 前缀、FQN 序）
- `EdgeReport`: 元素对边事实报告：声明可空、两桶求差、命中点与取样面大小一并给出（`scannedFiles = 0` 是有效信号）
- `TraceOccurrence`: 一条命中点：回答「这个依赖写在哪个文件的哪一行」
- `PairFacts`: 元素对的事实面：声明（可空）+ 两桶求差 + 命中点 + 取样面大小（与边事实查询同一份对账）
- `PairDeclared`: 一条关系的模型声明面：说明 + 两份名字清单 + 声明所在位置
- `TraceDirection`: 拓扑遍历方向（三值封闭）：`in` 是「谁依赖我」，`out` 是「我依赖谁」，`both` 两者并集；`trace_path` 只收 `in` / `out`
- `ArchiDriftKind`: 架构漂移判据词表（十值封闭，线格式 camelCase）：它是漂移条目的唯一分类位，消费方 MUST NOT 另按文案或路径特征猜类别
- `CheckConfig`: 架构域看护配置（两键封闭：`ignore` / `exclude`；文件缺失即空配置）
- `IgnoreRule`: 校验后的一条看护豁免：两级锚点恰一种形态（`element` 或 `from` + `to`，另一形态字段为 `null`），`checks` 必填非空
- `ArchiDriftSuppressedEntry`: 被抑制的违例条目（豁免不等于不存在：保留锚点、检查项与理由）
- `Ancestor`: 一条继承边（`class extends` / `interface extends`；`ns.Base` 的 `ns` 进 `namespace`）
- `ApiCheckInput`: 判据求值入参（全部借用；零 clone 大结构）
- `ApiError`: 接口面错误面（封闭四值）：接口定义是判定的输入资产，资产坏了应「检查不执行、不产出半真报告」
- `ApiFindingSeverity`: 判据级档位（封闭二值，纯进程内枚举）：`warn` 产出提示、`error` 产出提示并阻断门禁
- `ApiMeta`: 生成载元（`schema` / `emit` / 索引三处共用的一份；MUST NOT 另立第二份）
- `ApiParam`: 单参数（名字不参与签名比对，仅供 bootstrap 起草与人读）
- `ApiSnapshot`: 一次装载的只读快照（接口投影 / 接口原文 / 代码符号集 / 文档存在性）
- `ApiStatus`: 接口承诺开关（封闭二值；缺省 `Declared`）：`declared` 承诺接口面、`none` 显式无 API
- `ApiSymbol`: 一个候选代码符号（bootstrap 与判据共用的中间形态）
- `ApiSymbolKind`: 代码符号形态（封闭四值；构造器不单独成值——用 `is_constructor(name)` 判）
- `ApiType`: 归一后的逻辑类型（`Unknown` 使归一仍可比对且显式留痕）
- `ArchiApiCheck`: 生成物新鲜度的出线事实（`archi_api_check` 出参）
- `ArchiApiFinding`: 契约判据条目（`apiFindings[]` 的条目形状）
- `ArchiApiFindingKind`: 接口判据种类（封闭十一值；线格式 camelCase）——本变更词面零改动（`ALL: [Self; 11]`、`as_str` / `severity` / `category_of` 逐字不变），`apiRefMissing` 描述句补射程句（与 `drift/report.rs` doc 同文）
- `ArchiApiMeta`: 生成载元的出线形态（`ArchiApiCheck.meta`）
- `ArchiApiRef`: 接口状态与三条路径的线面投影（并列字段，投影只报文件在案事实）
- `ArchiApiWriteOutcome`: 生成物写盘结果（`archi_api_generate` 出参）
- `ArchiAssetSet`: 模块三份资产的结构面（`assets`）：三段各自 `present`，MUST NOT 全或全无
- `ArchiChangeSummary`: 模型结构 diff 摘要（归档确认面「架构变更」区块的数据源）
- `ArchiCheckStatus`: 检查结论状态（封闭五值；线格式 `lowercase` 其四 + `noChanges` 驼峰）
- `ArchiDependedBy`: 入边对端（`dependedBy` 条目）
- `ArchiDependsOn`: 出边对端（`dependsOn` 条目）
- `ArchiDiagnostic`: 结构诊断投影（`line == 0` 表示位置未知）
- `ArchiDiagnosticKind`: 结构诊断种类（封闭十一值：parser 免费五 + 自实现六；线格式 camelCase）
- `ArchiDocAsset`: 文档资产：`<叶段>.md` 的段名与体量（零正文）
- `ArchiDriftEntry`: 漂移条目（`errors[]` / `warnings[]` / `model.warnings[]` 共用形状）
- `ArchiDriftModel`: 模型面事实（元素 / 关系计数 + 结构错 + 模型警告）
- `ArchiDriftOccurrence`: 违例命中点（同元素对的全部命中点聚合在一条条目内，不按行铺开）
- `ArchiDriftReport`: 架构漂移检查报告（命令面出线与门禁面 `passed` 派生同源；恒全仓口径）
- `ArchiElement`: 元素投影（`modelFile` / `modelLine` 指向声明表头，可直接 edit）
- `ArchiElementBrief`: 元素薄条目（`archi_search` 的检索条目 / 候选与画像面的公共投影）
- `ArchiExcludedFile`: 被排除的文件（逐条留痕，MUST NOT 静默丢弃）
- `ArchiFileEntry`: 文件树条目（七字段按声明序出线；扁平、无嵌套）
- `ArchiFileTree`: 文件树数据（扁平条目数组、`path` 字节序、确定性；不产 `""` 根条目）
- `ArchiGraph`: 画布数据（停摆判据 = `diagnostics` 非空；停摆态 `elements` / `relations` 恒空）
- `ArchiInterfaceAsset`: 接口资产（`<叶段>.schema.json` 的键名摘要、形状分布与一句话判读，零 content）——本变更增 `reexported_as`（线名 `reexportedAs`，声明序在 `abstract` 之后、required）且 `ops` 语义扩到「`x-function` ∨ op reexport」；既有九字段零改动
- `ArchiReexportAlias`: 接口面的一跳再导出别名：本元素的名字被哪个祖先元素以何别名再导出（`{ name, element, alias }`，`specta::Type` + `rename_all = "camelCase"`）
- `ArchiMatchedElement`: 按元素聚合的归属结果（元素 FQN 字典序、`files` 路径字典序）
- `ArchiModuleDetail`: 单元素详情（定位工具的响应面；与 IPC `archi_module` 同一投影）
- `ArchiRelation`: 关系投影（`reason` 本期恒 `null`，`exempt` 场景的呈现载体）
- `ArchiRelationDetail`: 单条关系的详情投影（`archi_relation` 的出参）
- `ArchiResolvedEntry`: 入口解析结果（`resolvedEntry`；三字段皆不省略，判据单点在 `api::paths::entry_state`）
- `ArchiScanReport`: 扫描面事实（枚举 / 排除 / 归属 / 留痕）
- `ArchiSearchResult`: 检索结果（薄条目 + 入口文档路径串）
- `ArchiTopologyAsset`: 拓扑资产：元素在模型里的声明位置与度数（键名 `in` 带后缀、线格式由 `rename` 出线）
- `ArchiUnresolvedFile`: 不可判定的文件 / 导入（留痕，MUST NOT 冒充违例）
- `ArtifactDiff`: 三类差异（进程内类型；出线由 `artifact_check` 投影为 `ArchiApiCheck`）
- `ArtifactWriter`: 生成物写盘端口（纯类型：本 crate 仍零写盘、零 spawn、零 IO，实现由壳层注入）
- `BootstrapDrafts`: 起草的两段文本（唯一返回形，CLI 与 agent 工具两个出口共用同一份内容）
- `CheckError`: 判定域错误面（封闭四值）：取消与失败面必须可辨
- `CheckInput`: 判定入参（观察根 + change 上下文 + 取消标志）；无模式与变更集（判据面恒全仓）
- `CommonRule`: 跨语言映射规则的一条（`common.json` 解析后的内存形态）
- `ConfigError`: 看护配置错误面（二态）：JSON 语法错（`Syntax`）与语义 / 形态错（`Invalid`）可辨
- `Contract`: 一份接口定义的内存投影（手写真相的读面形态）——本变更增 `op_reexports: BTreeMap<String, OpReexport>`（尾部追加、required）；`from_schema` 对 `properties.$ref` 分流
- `ContractOp`: 一个操作 + 其签名（`x-function` 解包后的值）——本变更增 `reexport: Option<OpReexport>`（尾部追加），reexport op 的 `signature` 恒 `{}`
- `DeleteSet`: 删除动作的唯一入参形态：待删元素集 + 待删关系对集
- `DependencyEdge`: 跨元素依赖事实（已剔除同元素内边；目标不可归属的边不在此列）
- `Diagnostic`: 结构化诊断（`line == 0` 表示位置未知）
- `EdgeMark`: 边标记（封闭四值；本期生产者恒 `None`）
- `EditError`: 写面错误：失败的判据（封闭枚举）+ 当前事实
- `EditErrorKind`: 写面判据（封闭二十三值：前置组二十一 + 自证组二）
- `EditWarning`: 一条写面 warning：判据词 + 档位词 + 判据句与下一步
- `Element`: 单个架构元素
- `ElementFacts`: 一次判定所需的元素级事实（构建后只读；`with_code` / `unresolved` 是 FQN 集合）
- `ElementKind`: 元素种类（封闭三值；线格式小写词）
- `ElementSpec`: 元素写回规格：`fqn` + 可写字段的三态 + `kind`（新建判别）+ 内联出边 + 落点 + 乐观锁
- `EmitTarget`: 单份生成物的渲染目标（语言 + 入口形态 + 透传查表）；形态与透传路径由调用方给
- `EntryAbsence`: 入口解析缺席的两态（封闭二值；线格式小写词）：`undeclared` / `disabled`
- `EntryForm`: 入口形态（封闭三值）：只由入口自身派生，供 `EmitTarget.form`
- `EntryProblem`: 入口不可用的理由（封闭二值）：`Malformed` / `NotOnDisk`
- `EntryState`: 入口解析的结论（封闭三态：有值 / 不可用 / 缺席）；`Resolved` 的 `form` 只供 `EmitTarget.form`
- `ExcludeSet`: 编译一次复用的排除矩阵：默认规则在前、配置追加在后（追加不替换）；最小下标优先
- `ExportKind`: 导出面的类别（统一导出模型：`properties` 的键只有三种落点）
- `ExportSurface`: 单文件的导出面（`extract_surface` 两遍语句遍历的产物）
- `FileEntryKind`: 文件树条目的形态（封闭二值）
- `FileTreeMark`: 文件树节点的归属标记（封闭四值；优先级单值 `elementRoot > member > containsElements > none`）
- `FixScope`: 处置对象（封闭九值，纯进程内枚举——零 serde / 零 specta）
- `FixTarget`: 处置落点的层（封闭二值，纯进程内枚举）：也是反馈文本的段序
- `GeneratedFile`: 应生成物（内存载体）：写盘归工具 crate，本类型只承载「应生成什么」
- `GeneratedKind`: 生成物种类（封闭二值）
- `ImportBinding`: 一条顶层 import 绑定（本地名 → 来源；只供继承解析，不产 API 符号）
- `ImportFact`: 两套解析器的共同产出形状（单条 import 事实）
- `Language`: 源文件语言（封闭三值；按扩展名判定）；两个消费面对 `Unknown` 的处置不同
- `Model`: 聚合后的完整模型（多文件合并，声明序保留）
- `ModelDiff`: 两模型结构差异（全零即等价）
- `ModelGraph`: 内存架构图（唯一构建点产物；非 `Clone`）
- `ModelWrite`: 待落盘产物（绝对路径 + 全文 + 写后内容哈希）
- `ModuleRef`: 一条透传目标的三项事实：`module_path` / `is_public` / `ts_specifier`
- `NamedExport`: 一条具名 re-export（`export { A, B as C } from './x'` 里的一个 specifier）
- `Neighborhood`: 1-hop 邻域三项（出边 / 入边 / 直接子元素）
- `NodeMark`: 节点标记（封闭两值；结构错不入标记——结构错一律停摆）
- `OpReexport`: op reexport 的目标：目标元素 FQN + 目标 op 名（`properties.<k>` 外部 op 指针 `#/properties/<op>` 的投影）
- `Owner`: 归属结果（封闭二值）
- `OwnerIndex`: 归属索引（构建一次复用）：归一后的 `(元素 FQN, 前缀)` 条目表 + 生成物入口索引
- `ParseOutcome`: 解析产物：模型 + 诊断（单次加载单次诊断，不做首个错误短路）
- `Position`: 类型出现的位置（位置词汇的唯一落点）
- `Relation`: 单条关系（`from -> to`）
- `RelationSpec`: 内联出边的唯一入参形态：`to` + 三态字段（`desc` / `apis` / `types`）+ 动作
- `RelationTally`: 内联出边四态计数（四者之和恒等于入参 `relations` 长度）
- `Reorder`: 一次写回顺带搬迁的块回报（恒在场：零值也写 `{"moved":0,"blocks":[]}`）
- `RustError`: Rust 清单面错误（二态）：TOML 语法错（`Syntax`）与清单语义 / 缺项（`Invalid`）可辨
- `RustResolver`: Rust specifier 解析器（crate 清单 + 模块路径 → 文件表 + 建树期 `unresolved`）
- `ScanInput`: 扫描入参（观察根 + 可选文件白名单 + 配置排除 + 取消标志 + 已建好的模型元素表）
- `ScanOutcome`: 扫描产出（事实面）
- `SearchOutcome`: 检索结果（元素 FQN 清单 + 资产路径串）
- `SearchScope`: 检索范围（封闭三值）
- `SourceParser`: 单文件解析契约（关联函数，无接收者）：产出诊断不带文件身份，聚合层回填 repo 相对路径
- `SourceSpan`: 源文本字节区间（进程内，不进线面、无 serde）
- `StarExport`: 一条通配 re-export（`export * from './x'`）
- `SymbolFace`: 符号在目标语言模块里的含义面（导出类型轴，与 `ApiSymbolKind` 正交）
- `TomlParser`: TOML 源解析器（`SourceParser` 的唯一实现）
- `TsResolver`: TS / JS specifier 解析器（观察根 + 就近 tsconfig 缓存 + 按配置树缓存的 resolver）
- `TypeDecl`: 一个顶层 class / interface 声明的继承元数据（只供取数器解析祖先，不是 API 面）
- `Visibility`: 可见性（封闭四值，bootstrap 剪枝的机械判据）；Rust 侧四值全可判
- `WriteAction`: 写面动作（封闭二值）：内联出边的 `action` 与两写工具的顶层 `action` 共用这一份词表
- `WriteCounts`: 元素 / 关系计数（本文件 `counts` 与全模型 `model` 共用一形）
- `WriteOutcome`: 计划层产物：待落盘三元组 + 反馈面（`warnings` 恒在场，空数组 = 无异常）

**本次变更的模块内面（`design.md` 公共 API 表 / 内部接线面 / 修改文件表 / 架构组件 C1–C6 / DD1–DD15 / delta 场景）**

- 模块内面 · `extract_file(file: &str, source: &str, crate_name: &str) -> Vec<ApiSymbol>`（`api/extract/rust.rs`；`design.md` 公共 API 表「不适用（模块内）」）：单文件抽取 `walk_items(descend_inline = true)` 清内联 mod 双递归；`collect_use_facts` + `resolve_aliases` 物化 Rename 叶别名（DD3 / DD4）；边界表为空（无模块树）；签名不变
- 模块内面 · `extract_crate(root: &Path, entry: &str, boundaries: &[String]) -> Vec<ApiSymbol>`（同文件；「不适用（模块内）」）：`walk_items(descend_inline = false)` + `walk_modules(module_path)` 建 `modules` / `use_facts`；边界命中登记 `boundary_symbols`（DD5）；完成一趟 `resolve_aliases`；`upgrade_reexported` 既有按名升格不动（D2 / DD3）
- 接口面留白 · `validate_schema(fqn: &str, text: &str) -> Result<Contract, ApiError>`（`api/schema.rs`，`lib.rs` 出口；「接口面留白 / 无可用契约」）：写闸 `verify_shape` 放行 `properties.<k>` 外部 op 指针（`op_reexport_fragment` + `is_identifier`）并拒收构造器名别名；错误文案扩三形态出路（DD7）；`verify_mirror` / `verify_defs` / `walk_refs` / `verify_ref_prefix` 零改动（`verify_ref_prefix` 对 `properties` 层外部 `$ref` 自动覆盖）
- 模块内面 · `Contract::from_schema(fqn: &str, file: &str, schema: &Value) -> Contract`（`api/contract.rs`；「进契约」，落点 `$defs.Contract.op_reexports` / `$defs.ContractOp.reexport` / `$defs.OpReexport`）：`properties.$ref` 分流（`#/$defs/` 原路 / op 指针 → `op_reexports` + `public_surface: Function` + `ContractOp { signature: {}, reexport: Some }`）；`x-function` 支补 `reexport: None`（DD8）
- 模块内面 · `render`（Rust，`api/emit/rust.rs`；「不适用（模块内）」）：op 段对 reexport op 出 `pub type <F> = <module_path>::<目标 op PascalCase>;`（同 element 退化常规 `op_function_type`；查表缺席只出 `// 透传自` 注释）；witness 不变（`super::<别名>`）；`op.signature.owner` 为 `None`（DD9）
- 模块内面 · `render`（TS，`api/emit/ts.rs`；「不适用（模块内）」）：op 段对 reexport op 出 `export type { <目标 op PascalCase> as <F> } from '<specifier>';`（specifier 缺失 ⇒ 注释降级；同 element 常规 `function_type`）（DD9）
- 模块内面 · `module_detail(root: &Path, fqn: &str) -> Result<ArchiModuleDetail, String>`（`dto.rs`；「进契约」，落点 `ArchiInterfaceAsset.reexportedAs`）：经 `api::reexport_aliases_of(root, &elements, fqn)` 取父链一跳别名传入 `interface_asset`；`assets.interface` 多 `reexportedAs` 且 `ops` 含 op reexport 键；其余逐字不变（DD10 / DD11）
- 内部接线面 · `ModuleEntry { direct: Vec<usize>, reachable: bool, in_test: bool, file: String }` / `UseFact { module, reachable, in_test, public, segments, local, renamed }` / `Collected` 三个新字段 `modules` / `use_facts` / `boundary_symbols`（`api/extract/rust.rs`，私有；DD1）：`direct` = 该模块内 `owner == None` 的符号下标（声明序）；`boundary_symbols` 与 `symbols` 隔离（永不进导出集）
- 内部接线面 · `collect_use_facts(items, module, reachable, in_test, collected)` / `resolve_aliases(collected)`（同文件，私有；DD3 / DD5）：路径归一（`crate::` / `self::` / `super::` / 前导 `::` / 裸路径）+ 最长模块前缀 + exports 命中 + 多趟不动点 + visited 防环 + 三判定 visibility + 失败静默跳过；`pub(crate) use` 不登记（`is_pub` 只看 `Visibility::Public`）
- 内部接线面 · `op_reexport_fragment(reference) -> Option<&str>` / `is_op_reexport(property) -> bool`（`api/contract.rs`，`pub(crate)`；DD6 单点，与 `is_reexport_entry` 同址）：共用方 = `schema::verify_shape`、`contract::from_schema`、`check::cross_file_refs` / `ref_problem`、`naming::verify_companions`、`dto::interface_asset`、`api::reexport_aliases_of`
- 内部接线面 · `reexport_aliases_of(root: &Path, elements: &[ArchiElement], target_fqn: &str) -> Vec<ArchiReexportAlias>`（`api/mod.rs`，`pub(crate)`；DD10）：按 `.` 逐级截 FQN 前缀（不含自身、不含空）；每级须在 `elements` 中存在且 `paths::schema_path` 在盘（读失败 / 非 JSON 跳过）；op 指针分支 + `$defs` 纯透传分支同表；结果按 `(name, element, alias)` 字典序；一跳、零全仓扫描、零 `load_contracts`
- 内部接线面 · `interface_asset(root, fqn, aliases: Vec<ArchiReexportAlias>)`（`dto.rs`，私有，签名变化；DD11）：`ops` 收集 = `property.get("x-function").is_some() || is_op_reexport(property)`；`present = false` / 读取失败 / JSON 坏 ⇒ `reexported_as: Vec::new()`
- 内部接线面 · `cross_file_refs(schema) -> Vec<(String, String, bool)>`（`api/check.rs`，私有，返回形态；DD13）：第三位 = 是否 op 指针；`properties.<k>.$ref` 含 `.schema.json#` 者逐键收（`name` = 属性键）；`ref_problem` 末段对 op 指针要求 `public_surface[referenced] == ExportKind::Function`
- 内部接线面 · `naming::verify_companions` 的 declared 收集排除 op reexport 键（`&& !is_op_reexport(property)`）；`module_refs` 目标来源加 `op_reexports.target_fqn`；`check.rs::undeclared` 名字清单 `sort_unstable()` 后 `dedup()`；`check.rs::remedies` Rust `missing_functions` 既有分句逐字保留、追加 `父模块可用 \`pub use <mod>::<原> as <别名>;\` 把子模块函数以别名纳入导出集` 一项
- 内部接线面 · `drift/report.rs` `ArchiApiFindingKind::ApiRefMissing` 文档句补「射程含 `properties` 层外部 op 指针且目标类别须 Function」（词面、档位、桶、`ALL: [Self; 11]` 逐字不变）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `extract_crate` 根别名物化（夹具 A） | 正向 | 临时根 `src/lib.rs` = `mod ask;\npub use ask::validate as ask_validate;`，`src/ask.rs` 含 `pub fn validate(args: &Value) -> Result<AskQuestion, String>` ⇒ 导出集含 `ask_validate`：`visibility == External`、`kind == Function`、`params` / `returns` 与目标 `validate` 克隆一致、`owner == None`、`file` / `line` 指向 `ask.rs` 目标定义处（D4） | 新增 |
| `extract_crate` 模块 entry 别名（夹具 B） | 正向 | `pub mod ask;` 且 `ask.rs` 内 `mod inner; pub use inner::validate as x;` ⇒ 导出集含 `x`（External，同克隆三判） | 新增 |
| 内联 mod 路径拼法 + 根别名 | 正向 | `pub mod a { pub mod b { pub fn f() {} } }` + 根 `pub use a::b::f as g;` ⇒ `g` External（child = 父路径 + `mod` ident，不取文件名） | 新增 |
| `#[path]` 模块别名 | 正向 | `#[path = "x.rs"] mod api_gen;` + `pub use api_gen::foo as bar;` ⇒ `bar` External（`#[path]` 不拆路径段） | 新增 |
| 目录 `mod op;` 别名 | 正向 | `mod op;`（`op/mod.rs`）+ `pub use op::run as run_op;` ⇒ `run_op` External | 新增 |
| 私有模块的 `pub use … as` ⇒ CrateOnly | 边界 | 上述三形态把中间 `mod` 的 `pub` 去掉 ⇒ 各别名均 `visibility == CrateOnly`（`public && module.reachable` 不成立） | 新增 |
| `pub(crate) use` 不登记与私有模块边界 | 边界 | `pub(crate) use ask::validate as v;` ⇒ 不登记（只收 `is_pub`）；`pub(crate)` 模块内 `pub use … as` ⇒ CrateOnly | 新增 |
| `#[cfg(test)]` 树内别名 ⇒ TestOnly | 边界 | `#[cfg(test)] mod tests { pub use super::f as g; }` ⇒ `g.visibility == TestOnly`；`apiMissing` 存在性判定看不见它（`TestOnly` 不计入实现存在性） | 新增 |
| 别名链两跳与环收敛 | 边界 | 两跳链（`pub use a::f as g;` 后 `pub use g as h;` 于不同模块）⇒ 链式别名解到目标定义（`h` 克隆目标）；环（`A as B` 与 `B as A` 互指）⇒ visited 收敛、零 panic、零无限循环 | 新增 |
| 路径归一五形态 | 正向 | `crate::` 截断到根 / `self::` → 当前模块 / `super::` 逐级上溯（越界 ⇒ 失败静默）/ 前导 `::` 与裸路径先试当前模块再试 crate 根 ⇒ 各命中正确模块；同名双挂时 `self` 当前模块优先 | 新增 |
| 不可解析路径静默跳过 | 异常 | `pub use ghost::f as g;`（目标模块不在表）与 `pub use ask::missing as m;`（目标名不在 exports）⇒ 两次零符号、零 panic、零 finding，其余符号集不受影响；跨 crate 别名形态（`pub use workflow::state::RunEdgeKind as EdgeKind;`）同样静默跳过 | 新增 |
| 边界名字表可解而不并入父导出集 | 边界 | `boundaries` 命中某模块文件（不进 `modules` 表），父写 `pub use <该模块>::validate as ask_validate;` ⇒ `ask_validate` 物化为 External（名字表回退命中）；父导出集 MUST NOT 含该子模块其它未写别名的符号（零命中） | 新增 |
| `ModuleEntry` / `UseFact` 采集与 `Collected` 三新字段 | 新增 | `extract_crate` 对临时根建于 `modules`：根模块键 `""`（`reachable = true`、`in_test = false`、`file = entry`），子模块 `child = 父路径 + mod ident`；`direct` = 该模块内 `owner == None` 的符号下标（声明序稳定句柄）；`use_facts` 只收 `Rename` 叶（`segments` = 原路径段、`local` = 别名、`renamed: true`），`Name` 叶不产 fact；`boundary_symbols` 与 `symbols` 隔离（不进 `symbols` / `modules` / 父导出集） | 新增 |
| `collect_use_facts` / `resolve_aliases` 物化入口 | 新增 | `resolve_aliases` 只对 `renamed == true` 物化（`Name` 叶维持 `upgrade_reexported` 按名升格）；exports 初值 = 各模块 `direct` 里 `owner == None` 的符号，物化后登记 `(fact.module, local)`（别名链可解）；`pub(crate) use` 不入 `use_facts` | 新增 |
| 物化全 kind（D3） | 正向 | `pub use ask::AskQuestion as AskQ;`（struct）/ `pub use ask::Kind as K;`（enum）/ `pub use ask::Run as R;`（trait）⇒ 全 kind 克隆（`name = local`、`owner = None`、定义处 `file` / `line`） | 新增 |
| 内联 mod 双递归钉点翻转 | 修改 | 既有 `extract_crate的modrs形态与内联mod`：`inner.len() == 2` → `1`（`walk_items(descend_inline)` 清理；`extract_file` 仍 `true`、`extract_crate` / `walk_modules` 为 `false`），附注随动；名字集断言不变 | 修改 |
| 源码锚 `syn::parse_file` 3 → 4 | 修改 | 既有 `rust侧走ast不截行且零正则`：`rust.rs` 的 `syn::parse_file` 计数 3 → 4（边界文件解析新增第 4 处），文案同步 | 修改 |
| 源码锚 visibility 三值合计 17 → 实测 | 修改 | 既有 `rust侧visibility值域三值且零unused`：三值产出点合计由 17 改为实测值（预期 20 = External / CrateOnly / TestOnly 各 +1）；`Visibility::Unused` 零命中、零 `.test.` 字面量不变 | 修改 |
| 源码锚 `file形参保持私有` 不变 | 回归 | `file: file.to_owned(),` 2 处 / `fn walk_items(` 1 处 / `fn function_symbol(` 1 处（预期保持，如实测变化按新值重冻并说明）；`walk_modules` 不升格 `pub` | 回归 |
| 写闸 op 指针放行 | 正向 | `verify_shape` / `validate_schema` 对 `{"properties": {"ask_validate": {"$ref": "./Orchestration/Ask.schema.json#/properties/validate"}}}`（文件部分逐字等于 `ref_relative`、`<op>` 过 `is_identifier`）⇒ `Ok`；`properties` 45 键计数面不变 | 新增 |
| 写闸 fragment 非法逐形态 | 异常 | `#/validate`、`#/$defs/Validate`、`#/properties/not-an-ident`、`#/properties/`（空 op）、`#/properties/a/b`（含 `/`）⇒ 各 `ApiError`，文案点名 fragment 固定 `#/properties/<op>` 与 `is_identifier`；零落盘 | 新增 |
| 写闸本地 `#/properties/...` 落第三形态 | 异常 | `properties.<k>` 写 `{"$ref": "#/properties/validate"}` ⇒ `ApiError`（文件部分为空 ⇒ 不是 op 指针），出路「指向子元素 schema 文件」 | 新增 |
| 写闸前缀不逐字 | 异常 | op 指针文件部分少一层 `../` / 多一段目录 / 越界前缀 ⇒ `ApiError`（`verify_ref_prefix` 遍历全部 `$ref` 自动覆盖；文案并列当前串与期望串） | 新增 |
| 写闸 `$defs` 条目与值位 op 指针拒收 | 异常 | 同一合法 op 指针串写进 `$defs.X` 条目或值位（`params[].schema` 等）⇒ `ApiError`（既有 `is_external_ref` / `walk_refs` 拒；射程零改动） | 新增 |
| 写闸构造器名别名拒收 | 异常 | `properties.open` / `with_validate` / `new` / `default` / `build` / `empty` / `never` / `from_x` 写 op 指针（`is_constructor(别名)`）⇒ `ApiError`，专用文案点名别名与出路（「模块级 op 别名 MUST NOT 用构造器名；构造入口写 `$defs.<T>.x-constructor` / `x-static`；别名改叫 `ask_validate` 一类」），不落 `apiConstructorDeclared`；`ask_validate` ⇒ `Ok` | 新增 |
| 写闸三形态出路文案 | 修改 | 非 op 指针的 `properties.<k>.$ref` 错误文案含三形态出路（`x-function` / 本文件 `#/$defs/<名>` / 同 crate 子元素 `<rel>.schema.json#/properties/<op>`）；既有 `形态恰一键` 的「形态非法」断言面同批随动 | 修改 |
| 写闸既有闸零改动回归 | 回归 | `verify_mirror` / `verify_defs` / `walk_refs` 零改动（`$defs` 透传仍只认 `#/$defs/<名>`，注记可与 `$ref` 并存）；既有 `形态恰一键` / `前缀由ref_relative单点决定` / `九闸各自独立可判` / `闸序固定` 复跑 | 回归 |
| `op_reexport_fragment` 字符串层单点 | 正向 | 合法串 → `Some("<op>")`；非 `.schema.json` 收尾 / fragment 不是 `#/properties/` / `<op>` 空 / 含 `/` / 非 `is_identifier` ⇒ `None`（边界：超长 op / 非 ASCII） | 新增 |
| `is_op_reexport` 对象层单点 | 边界 | 恰一键 `$ref` 且串过 fragment ⇒ `true`；`$ref` + 兄弟键 / 空对象 / 数组 / `x-function` 对象 / `$ref` 非字符串 ⇒ `false` | 新增 |
| `Contract::from_schema` op 指针分流 | 正向 | `properties.ask_validate` = op 指针 ⇒ `op_reexports["ask_validate"] == OpReexport { target_fqn, op: "validate" }`、`public_surface["ask_validate"] == ExportKind::Function`、`ops` 尾含 `ContractOp { id: "ask_validate", line: 0, signature: json!({}), reexport: Some(..) }`；`x-function` 键支 `reexport == None` | 新增 |
| `from_schema` op 指针反查失败 ⇒ 跳过 | 异常 | `reexport_target(fqn, reference)` 为 `None`（前缀解不出目标 FQN）⇒ 该键跳过（不进 `op_reexports` / 不进 `ops` / 不 panic，与透传分支同口径） | 新增 |
| 链式 op reexport 只记一跳 | 边界 | A 的 `properties.x` 指向 B 的 op，B 的 `properties.y` 指向 C 的 op ⇒ A 的 `op_reexports["x"].target_fqn == B`（直接目标，非 C）；`signature == {}` 走 `verify` 空转不崩 | 新增 |
| `verify_companions` 不把 op reexport 键当已声明类型名 | 边界 | 元素同时声明合法类型 `AskValidate` 与 op reexport 别名 `ask_validate` ⇒ `verify_companions` 不报冲突（declared 收集 `&& !is_op_reexport(property)`）；去掉排除即撞名（反证） | 新增 |
| 既有契约投影回归 | 回归 | `签名即x_function解包值` / `描述不进签名` / `透传与类型按纯alias二分` / `空schema投影为零` / `投影零过滤` / `verify伴生名正例` / `verify伴生名碰撞` 复跑（新字段可选 / 追加，既有断言面不破） | 回归 |
| AC-2 反证（真实抽取 fixture） | 异常 | 同一 `extract_element` 真实抽取 fixture（`pub use ask::validate as ask_validate;`）：契约 op 写 `validate` ⇒ 恰一条 `apiMissing` 点名 `validate`（不按名撞运）；契约声明 op reexport 键 `ask_validate`（op 指针）⇒ 零 `apiMissing`（`ask_validate` 在导出集） | 新增 |
| 声明集含 op reexport 键 | 正向 | `properties.ask_validate` op 指针进 `contract.ops`（`signature = {}`、`reexport = Some`）与 `public_surface: Function` ⇒ 导出集同名 `Function` 满足存在性；同元素不再出第二条实现段判据（首错） | 新增 |
| `apiRefMissing` 射程含 `properties` 层外部 op 指针 | 正向 | 父 `properties.ask_validate` 指向同 crate 子元素 `Ask`（`validate` 在目标 `public_surface` 且类别 Function）⇒ 零 `apiRefMissing`；`properties` 层外部 `$ref` 被 `cross_file_refs` 收到 | 新增 |
| op 指针目标类别非 Function | 异常 | op 指针指向目标键为类型（如 `#/properties/AskQuestion`）或 class ⇒ 恰一条 `apiRefMissing`，文案点名目标元素与键并点出「类别非 Function」；改为目标 op 后消失 | 新增 |
| op 指针五类拒收复用既有判 | 异常 | 同 crate 兄弟目标 / 跨 crate / 祖先目标 / 目标 `api = none` / 目标接口文件不在盘 ⇒ 各一条 `apiRefMissing`（复用既有判序，不另立判据） | 新增 |
| `undeclared`（`apiUndeclared`）名字去重 | 修改 | 两个 external 同名符号 `Report`（`drift/mod.rs` 与 `drift/report.rs` 同别名 `pub use … as Report`）而 schema 未声明 ⇒ 恰一条 `apiUndeclared`，`target` / `message` 名单 `Report` 恰出现一次（`Report / Report` 零命中）；把一个改名成另一未声明名 ⇒ 名单出现两个名字 | 修改 |
| `remedies` Rust 出路句追加别名分支 | 修改 | Rust 入口元素构造一条 `apiMissing` ⇒ `message` 除既有 `pub fn` / `impl <C>Protocol` 分句（逐字保留）外另含 `pub use <mod>::<原> as <别名>;` 句；改为 TypeScript 入口时该句不出现、既有 TS 句逐字不变 | 修改 |
| 判据零改动对拍（首错序与档位） | 回归 | 两支求值序 / 并列段三步 / `apiMissing` 首错短路 / `severity` 两档 / `category_of` 八值消费面逐字不变（既有 `判据词汇十一值三档八分类` / `并列段三步各报一条互不短路` / `首错短路只留实现缺失` 等复跑）；`TestOnly` 别名不满足实现存在性 | 回归 |
| `reexport_aliases_of` op 指针父链命中 | 正向 | 祖先 `Orchestration` 的 schema 在盘，`properties.ask_validate.$ref = "./Orchestration/Ask.schema.json#/properties/validate"`；目标 `Backend.Core.Orchestration.Ask` ⇒ `[{ name: "validate", element: "Backend.Core.Orchestration", alias: "ask_validate" }]`（按 `(name, element, alias)` 字典序） | 新增 |
| `reexport_aliases_of` `$defs` 透传同表命中 | 正向 | 祖先 `$defs.Y = { "$ref": "<本元素>.schema.json#/$defs/Y" }`（纯透传条目，`is_reexport_entry`）⇒ `{ name: "Y", element: 祖先 FQN, alias: "Y" }`（与 op 指针同表、同排序规则） | 新增 |
| `reexport_aliases_of` 非父链零命中与边界 | 边界 | 兄弟元素（同 crate 非祖先）再导出 ⇒ 零命中（已知边界）；目标自身无祖先 ⇒ 空数组；祖先 schema 不在盘 / 坏 JSON / 非对象 ⇒ 跳过零报错；多级父链逐级查；同一 alias 多祖先按字典序 | 新增 |
| `module_refs` 目标来源含 `op_reexports.target_fqn` | 正向 | 契约含 op reexport 指向子元素 ⇒ 渲染查表含该目标元素（`module_path` / `ts_specifier` 可得），渲染器能查到目标模块路径（否则退化注释降级） | 新增 |
| `render`（Rust）reexport op 段 | 正向 | reexport op `ask_validate`（`target_fqn != contract.fqn` 且查表 `module_path = "crate::ask"`）⇒ 输出 `pub type AskValidate = crate::ask::Validate;`；witness 仍 `const _: AskValidate = super::ask_validate;`；`op.signature.owner == None` | 新增 |
| `render`（Rust）同 element 退化 | 边界 | `target_fqn == contract.fqn`（无子元素）⇒ 退化为常规 `pub type <F> = fn(…) -> …;` + witness（`op_function_type` 形态） | 新增 |
| `render`（Rust）查表缺席降级 | 异常 | `module_path` 缺席（`modules` 无目标或 `module_path` 空）⇒ 只出 `// 透传自 <目标 FQN>` 一行注释（`rust_comment_text` 转义，不 panic、不产半截语句）；`declared_ops` 零改动 | 新增 |
| `render`（TS）reexport op 段 | 正向 | reexport op 且 `ts_specifier` 在场 ⇒ `export type { Validate as AskValidate } from '<specifier>';`（`<specifier>` 转义后） | 新增 |
| `render`（TS）同 element 退化与 specifier 缺失降级 | 边界 | 同 element ⇒ 既有 `export type <F> = (…) => …;`；`ts_specifier` 缺失 ⇒ `// 透传自 <目标 FQN>` 一行注释（`ts_comment_text` 转义，不 panic） | 新增 |
| 两渲染器既有形态零随动 | 回归 | `render的签名见证形态` / `render的透传pub_use` / `render的函数类型别名pascal_而参数名原样` / `render的透传export_type` / `render幂等与键序` 复跑 | 回归 |
| `dto::interface_asset` ops 收集扩面 | 正向 | schema `properties` 同时含 `x-function` 键 `parse` 与 op reexport 键 `ask_validate` ⇒ `ops` 含两名（与 `x-function` 键同列）；`classes` / `types` / `reexports` / `categories` 逐字不变 | 新增 |
| `ArchiInterfaceAsset.reexported_as` 入参与填充 | 正向 | `interface_asset(root, fqn, aliases)` 收到别名列表 ⇒ `reexported_as == aliases`；`module_detail` 调 `reexport_aliases_of` 传入（经 `module_detail` 的 `assets.interface.reexportedAs` 断言） | 新增 |
| `reexported_as` 空数组四形态 | 边界 | `present = false` / 文件读取失败 / JSON 坏 / 无别名 ⇒ `reexported_as == Vec::new()`（不省略字段、不出 `null`） | 新增 |
| `ArchiReexportAlias` 形状与线名 | 新增 | `{ name, element, alias }` 三字段（`Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type` + `rename_all = "camelCase"`）；出线键名 `name` / `element` / `alias`；构造与 serde 往返 | 新增 |
| `module_detail` 全字段面 | 新增 | `assets.interface` 十字段按声明序出线（`path` / `present` / `bytes` / `ops` / `classes` / `types` / `reexports` / `categories` / `abstract` / `reexportedAs`，`reexportedAs` 在 `abstract` 之后）；既有 `三资产皆缺` / `只有接口文件` / `只有文档` 三态用例复跑 | 新增 |
| 契约同源行（`lib_test.rs`） | 新增 | 读真实 `Archi.schema.json`：`$defs.ArchiReexportAlias` / `$defs.OpReexport` / `$defs.ArchiInterfaceAsset.properties.reexportedAs` + `required` / `$defs.Contract.properties.op_reexports` + `required` / `$defs.ContractOp.properties.reexport` 在盘且与 `dto.rs` / `contract.rs` / `lib.i.rs` 声明副本同名同句；`properties` 45 键 / `$defs` 156 项零增删；`$defs.ArchiApiFindingKind` 的 `apiRefMissing` 描述句与 `drift/report.rs` doc 同文 | 新增 |
| crate 根出口面零随动 | 回归 | `lib.rs` 既有 `pub use` 出口面逐字不变（`reexport_aliases_of` 为 `pub(crate)` 不出口；无新增 pub 导出） | 回归 |
| `ApiRefMissing` 文档句同步 | 修改 | `drift/report_test.rs`：`ArchiApiFindingKind::ApiRefMissing` 的 `doc` / 描述句含射程句；词面 `as_str`、档位 `severity`、桶、`ALL: [Self; 11]` 逐字不变 | 修改 |
| 判据词汇三方对拍 | 回归 | `tests/vocabulary_test.rs` 的 `契约判据十一值三面对拍` / `entry不派生词表且四面封闭` 零改复跑；`ArchiApiFindingKind::ALL` 恰 11 | 回归 |
| 金样语料零漂移 | 回归 | `tests/golden_test.rs` 全量复跑（`tests/corpus/**` 无 `pub use … as` / 内联 mod 形态，金样零改动） | 回归 |
| `is_identifier()` | 回归 | 接口面描述所述行为复跑：`[A-Za-z_][A-Za-z0-9_]*` 全串匹配；`"abc"` / `"_x1"` true，`""` / `"1a"` / `"a-b"` / 非 ASCII false；`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用同一条实现（既有 `api/contract_test.rs` 断言复跑） | 回归 |
| `is_fqn()` | 回归 | 接口面描述所述行为复跑：非空、不含路径分隔符与盘符前缀、无空段；`"App.Core.Archi"` true；`""` / `".App"` / `"App..X"` / `"a/b"` / `"C:App"` false（既有 `api/paths_test.rs` 断言复跑） | 回归 |
| `resolve()` | 回归 | 接口面描述所述行为复跑：坐标切片；空模型合法、三组全空拒绝、`includeFiles` 才读源文件清单、超上限截断以 `coverage.truncated` 留痕；区域四类（`containing` 永不进 `matches`）（既有 `resolve_test.rs` 复跑） | 回归 |
| `edge_facts()` | 回归 | 接口面描述所述行为复跑：`declared` 可空 + `used` + 两桶求差 + `occurrences` + `scannedFiles`；未声明元素对可查；起点元素不存在拒绝（既有 `relation_test.rs` 复跑） | 回归 |
| `trace_expand()` | 回归 | 接口面描述所述行为复跑：depth 1..3；BFS 层序 / 同层 FQN 序 / 边端点序确定性；超上限截断留痕且 `counts` 真值（既有 `trace_test.rs` 复跑） | 回归 |
| `trace_path()` | 回归 | 接口面描述所述行为复跑：有链确定性单链 `found = true`；无链 `found = false` 是合法报告；起点 / 终点不存在拒绝；`direction` 只收 `in` / `out`（既有 `trace_test.rs` 复跑） | 回归 |
| `trace_subtree()` | 回归 | 接口面描述所述行为复跑：节点 = 自身 + 严格 FQN 前缀后代；`counts` 三类边真值、清单受上限约束；根元素不存在拒绝（既有 `trace_test.rs` 复跑） | 回归 |
| `trace_edge()` | 回归 | 接口面描述所述行为复跑：以元素对为入口的拓扑投影；`declared = null` 缺席不是错误；起点元素不存在拒绝（既有 `trace_test.rs` 复跑） | 回归 |
| `load_config()` | 回归 | 接口面描述所述行为复跑：文件缺失 ⇒ 空配置；`ignore` 两级锚点二选一、`checks` 必填非空 21 值、arity 匹配、`reason` 必填非空白、锚点在 `known` 内；未知键与旧 `pathRules` 拒绝（既有 `drift/config_test.rs` 复跑） | 回归 |
| `ResolveInput` | 回归 | 接口面描述所述行为复跑：坐标查询的入参：三组坐标至少给一组，三组全空由调用方与领域层各自拒（既有断言复跑） | 回归 |
| `ResolveReport` | 回归 | 接口面描述所述行为复跑：一份坐标切片：模型规模、覆盖读数、逐文件归属、三资产与缺口、资产落点、缺口六类、区域四类（既有断言复跑） | 回归 |
| `ResolveModel` | 回归 | 接口面描述所述行为复跑：模型规模事实（既有断言复跑） | 回归 |
| `ResolveCoverage` | 回归 | 接口面描述所述行为复跑：`files` 是输入真值，其余是分类计数；超上限只截断出线数组（既有断言复跑） | 回归 |
| `ResolveMatch` | 回归 | 接口面描述所述行为复跑：单文件归属；`element = null` 即无主（既有断言复跑） | 回归 |
| `ResolveElement` | 回归 | 接口面描述所述行为复跑：单元素的结构与资产事实（既有断言复跑） | 回归 |
| `ResolveEntry` | 回归 | 接口面描述所述行为复跑：入口三态（`path` 有值 / `absence` 两态 / `problem`），三字段互斥（既有断言复跑） | 回归 |
| `ResolveAssets` | 回归 | 接口面描述所述行为复跑：`applicable = false` 时三段恒「无路径、不在盘」（既有断言复跑） | 回归 |
| `ResolveAsset` | 回归 | 接口面描述所述行为复跑：`path` 为 `null` 即无落点，与「有落点但不在盘」两件事（既有断言复跑） | 回归 |
| `ResolveAssetFiles` | 回归 | 接口面描述所述行为复跑：资产落点按四类分组（既有断言复跑） | 回归 |
| `ResolveAssetFile` | 回归 | 接口面描述所述行为复跑：单条资产落点（既有断言复跑） | 回归 |
| `ResolveGaps` | 回归 | 接口面描述所述行为复跑：缺口六类，空数组即该类无缺口（既有断言复跑） | 回归 |
| `ResolveNeighbors` | 回归 | 接口面描述所述行为复跑：一跳邻居只出直接对端、每侧超上限截断置 `truncated`（既有断言复跑） | 回归 |
| `ResolveNeighbor` | 回归 | 接口面描述所述行为复跑：邻居对端（出 / 入同形）（既有断言复跑） | 回归 |
| `ResolveRegion` | 回归 | 接口面描述所述行为复跑：区域四类（`containing` 是祖先方向、不入 `matches`）（既有断言复跑） | 回归 |
| `RegionEntry` | 回归 | 接口面描述所述行为复跑：区域内的元素（`paths` 是原文，不是归一后路径）（既有断言复跑） | 回归 |
| `RegionPartial` | 回归 | 接口面描述所述行为复跑：跨区域边界元素的全部 `path` 条目（既有断言复跑） | 回归 |
| `ExpandRequest` | 回归 | 接口面描述所述行为复跑：多跳邻域查询的入参（既有断言复跑） | 回归 |
| `PathRequest` | 回归 | 接口面描述所述行为复跑：最短依赖链查询的入参（既有断言复跑） | 回归 |
| `SubtreeRequest` | 回归 | 接口面描述所述行为复跑：子树聚合查询的入参（既有断言复跑） | 回归 |
| `EdgeRequest` | 回归 | 接口面描述所述行为复跑：元素对边事实查询的入参：未声明元素对同样可查（既有断言复跑） | 回归 |
| `TraceNode` | 回归 | 接口面描述所述行为复跑：拓扑节点带 `kind` / `summary` / `path`（既有断言复跑） | 回归 |
| `TopologyEdge` | 回归 | 接口面描述所述行为复跑：拓扑边带 `apis` / `types` 两份名字清单（既有断言复跑） | 回归 |
| `FrontierNode` | 回归 | 接口面描述所述行为复跑：收敛点连同出入度数（既有断言复跑） | 回归 |
| `TraceCounts` | 回归 | 接口面描述所述行为复跑：计数位与三个数组长度对拍、截断时仍是真值（既有断言复跑） | 回归 |
| `ExpandReport` | 回归 | 接口面描述所述行为复跑：节点 BFS 层序 / 同层 FQN 序 / 边端点序，同输入逐字节相同（既有断言复跑） | 回归 |
| `PathReport` | 回归 | 接口面描述所述行为复跑：找不到链回 `found = false`，多解只取一条确定性链（既有断言复跑） | 回归 |
| `SubtreeEdges` | 回归 | 接口面描述所述行为复跑：子树三类边清单受上限约束（既有断言复跑） | 回归 |
| `SubtreeCounts` | 回归 | 接口面描述所述行为复跑：子树三类边计数不受清单上限影响（既有断言复跑） | 回归 |
| `SubtreeReport` | 回归 | 接口面描述所述行为复跑：节点是自身加全部后代（既有断言复跑） | 回归 |
| `EdgeReport` | 回归 | 接口面描述所述行为复跑：声明可空、两桶求差、命中点与取样面大小（既有断言复跑） | 回归 |
| `TraceOccurrence` | 回归 | 接口面描述所述行为复跑：命中点（文件 + 行）（既有断言复跑） | 回归 |
| `PairFacts` | 回归 | 接口面描述所述行为复跑：声明（可空）+ 两桶求差 + 命中点 + 取样面大小（既有断言复跑） | 回归 |
| `PairDeclared` | 回归 | 接口面描述所述行为复跑：一条关系的模型声明面（既有断言复跑） | 回归 |
| `TraceDirection` | 回归 | 接口面描述所述行为复跑：三值封闭 `in` / `out` / `both`；`trace_path` 只收 `in` / `out`（既有断言复跑） | 回归 |
| `ArchiDriftKind` | 回归 | 接口面描述所述行为复跑：十值封闭词表、线格式 camelCase、`ALL` 长度锚（既有断言复跑） | 回归 |
| `CheckConfig` | 回归 | 接口面描述所述行为复跑：两键封闭 `ignore` / `exclude`、文件缺失即空配置（既有断言复跑） | 回归 |
| `IgnoreRule` | 回归 | 接口面描述所述行为复跑：两级锚点恰一种形态、`checks` 必填非空（既有断言复跑） | 回归 |
| `ArchiDriftSuppressedEntry` | 回归 | 接口面描述所述行为复跑：被抑制条目保留锚点 / 检查项 / 理由（既有断言复跑） | 回归 |
| `Ancestor` | 回归 | 接口面描述所述行为复跑：一条继承边（既有断言复跑） | 回归 |
| `ApiCheckInput` | 回归 | 接口面描述所述行为复跑：判据求值入参（全部借用）（既有断言复跑） | 回归 |
| `ApiError` | 回归 | 接口面描述所述行为复跑：封闭四值 `Io` / `Contract` / `Element` / `Syntax`（既有断言复跑） | 回归 |
| `ApiFindingSeverity` | 回归 | 接口面描述所述行为复跑：封闭二值 `warn` / `error`（既有断言复跑） | 回归 |
| `ApiMeta` | 回归 | 接口面描述所述行为复跑：生成载元（既有断言复跑） | 回归 |
| `ApiParam` | 回归 | 接口面描述所述行为复跑：单参数（既有断言复跑） | 回归 |
| `ApiSnapshot` | 回归 | 接口面描述所述行为复跑：一次装载的只读快照（既有断言复跑） | 回归 |
| `ApiStatus` | 回归 | 接口面描述所述行为复跑：封闭二值、缺省 `Declared`（既有断言复跑） | 回归 |
| `ApiSymbol` | 回归 | 接口面描述所述行为复跑：一个候选代码符号（既有断言复跑） | 回归 |
| `ApiSymbolKind` | 回归 | 接口面描述所述行为复跑：封闭四值；构造器不单独成值（既有断言复跑） | 回归 |
| `ApiType` | 回归 | 接口面描述所述行为复跑：归一后的逻辑类型（既有断言复跑） | 回归 |
| `ArchiApiCheck` | 回归 | 接口面描述所述行为复跑：生成物新鲜度出线事实（既有断言复跑） | 回归 |
| `ArchiApiFinding` | 回归 | 接口面描述所述行为复跑：契约判据条目形状（既有断言复跑） | 回归 |
| `ArchiApiFindingKind` | 回归 | 接口面描述所述行为复跑：十一值封闭词汇、线格式 camelCase、`ALL` 长度锚、`as_str` / `severity` / `category_of` 逐字不变；`apiRefMissing` 描述句含射程句（与 `drift/report.rs` 同文） | 回归 |
| `ArchiApiMeta` | 回归 | 接口面描述所述行为复跑：生成载元出线形态（既有断言复跑） | 回归 |
| `ArchiApiRef` | 回归 | 接口面描述所述行为复跑：接口状态与三条路径并列字段（既有断言复跑） | 回归 |
| `ArchiApiWriteOutcome` | 回归 | 接口面描述所述行为复跑：生成物写盘结果（既有断言复跑） | 回归 |
| `ArchiAssetSet` | 回归 | 接口面描述所述行为复跑：三段各自 `present`、不全或全无（既有断言复跑） | 回归 |
| `ArchiChangeSummary` | 回归 | 接口面描述所述行为复跑：模型结构 diff 摘要（既有断言复跑） | 回归 |
| `ArchiCheckStatus` | 回归 | 接口面描述所述行为复跑：封闭五值（既有断言复跑） | 回归 |
| `ArchiDependedBy` | 回归 | 接口面描述所述行为复跑：入边对端（既有断言复跑） | 回归 |
| `ArchiDependsOn` | 回归 | 接口面描述所述行为复跑：出边对端（既有断言复跑） | 回归 |
| `ArchiDiagnostic` | 回归 | 接口面描述所述行为复跑：结构诊断投影（既有断言复跑） | 回归 |
| `ArchiDiagnosticKind` | 回归 | 接口面描述所述行为复跑：封闭十一值（既有断言复跑） | 回归 |
| `ArchiDocAsset` | 回归 | 接口面描述所述行为复跑：文档段名与体量（零正文）（既有断言复跑） | 回归 |
| `ArchiDriftEntry` | 回归 | 接口面描述所述行为复跑：漂移条目共用形状（既有断言复跑） | 回归 |
| `ArchiDriftModel` | 回归 | 接口面描述所述行为复跑：模型面事实（既有断言复跑） | 回归 |
| `ArchiDriftOccurrence` | 回归 | 接口面描述所述行为复跑：违例命中点聚合（既有断言复跑） | 回归 |
| `ArchiDriftReport` | 回归 | 接口面描述所述行为复跑：全仓口径漂移报告（既有断言复跑） | 回归 |
| `ArchiElement` | 回归 | 接口面描述所述行为复跑：元素投影（既有断言复跑） | 回归 |
| `ArchiElementBrief` | 回归 | 接口面描述所述行为复跑：元素薄条目（既有断言复跑） | 回归 |
| `ArchiExcludedFile` | 回归 | 接口面描述所述行为复跑：被排除文件逐条留痕（既有断言复跑） | 回归 |
| `ArchiFileEntry` | 回归 | 接口面描述所述行为复跑：文件树条目七字段（既有断言复跑） | 回归 |
| `ArchiFileTree` | 回归 | 接口面描述所述行为复跑：扁平条目、`path` 字节序、不产 `""` 根条目（既有断言复跑） | 回归 |
| `ArchiGraph` | 回归 | 接口面描述所述行为复跑：停摆判据 = `diagnostics` 非空（既有断言复跑） | 回归 |
| `ArchiInterfaceAsset` | 新增 | 本变更增 `reexported_as`（线名 `reexportedAs`、声明序在 `abstract` 之后、required）且 `ops` 收集口径扩到「`x-function` ∨ op reexport」；既有九字段名 / 类型 / 顺序逐字不变；`present = false` ⇒ 空数组（`dto_test.rs` 形状行 + `ipc-contract.test.ts` 十键键序行见 `Desktop.GeneratedBindings` 章） | 新增 |
| `ArchiReexportAlias` | 新增 | `{ name, element, alias }` 三字段 + `required`；`specta::Type` + `camelCase`；出线形态与 `dto.rs` 手写体 / `lib.i.rs` 声明副本同源（`dto_test.rs` 构造往返 + `lib_test.rs` 契约同源行） | 新增 |
| `ArchiMatchedElement` | 回归 | 接口面描述所述行为复跑：按元素聚合的归属结果（既有断言复跑） | 回归 |
| `ArchiModuleDetail` | 回归 | 接口面描述所述行为复跑：单元素详情十字段投影（既有断言复跑） | 回归 |
| `ArchiRelation` | 回归 | 接口面描述所述行为复跑：关系投影（既有断言复跑） | 回归 |
| `ArchiRelationDetail` | 回归 | 接口面描述所述行为复跑：单条关系详情（既有断言复跑） | 回归 |
| `ArchiResolvedEntry` | 回归 | 接口面描述所述行为复跑：入口解析结果三字段不省略（既有断言复跑） | 回归 |
| `ArchiScanReport` | 回归 | 接口面描述所述行为复跑：扫描面事实（既有断言复跑） | 回归 |
| `ArchiSearchResult` | 回归 | 接口面描述所述行为复跑：检索结果（既有断言复跑） | 回归 |
| `ArchiTopologyAsset` | 回归 | 接口面描述所述行为复跑：拓扑资产与度数（既有断言复跑） | 回归 |
| `ArchiUnresolvedFile` | 回归 | 接口面描述所述行为复跑：不可判定文件留痕（既有断言复跑） | 回归 |
| `ArtifactDiff` | 回归 | 接口面描述所述行为复跑：三类差异（既有断言复跑） | 回归 |
| `ArtifactWriter` | 回归 | 接口面描述所述行为复跑：生成物写盘端口纯类型（既有断言复跑） | 回归 |
| `BootstrapDrafts` | 回归 | 接口面描述所述行为复跑：起草两段文本唯一返回形（既有断言复跑） | 回归 |
| `CheckError` | 回归 | 接口面描述所述行为复跑：判定域错误面封闭四值（既有断言复跑） | 回归 |
| `CheckInput` | 回归 | 接口面描述所述行为复跑：判定入参、恒全仓（既有断言复跑） | 回归 |
| `CommonRule` | 回归 | 接口面描述所述行为复跑：跨语言映射规则一条（既有断言复跑） | 回归 |
| `ConfigError` | 回归 | 接口面描述所述行为复跑：看护配置错误面二态（既有断言复跑） | 回归 |
| `Contract` | 新增 | 本变更增 `op_reexports: BTreeMap<String, OpReexport>`（尾部追加、required）；`from_schema` 分流投影（`#/$defs/` 原路 / op 指针 → `op_reexports` + `public_surface: Function` + `ContractOp`）；`module_refs` 目标来源加 `op_reexports.target_fqn`；既有九字段零改动 | 新增 |
| `ContractOp` | 新增 | 本变更增 `reexport: Option<OpReexport>`（尾部追加，非 required）；reexport op 的 `signature` 恒 `json!({})`、`line` 恒 0；`x-function` 支 `reexport = None` | 新增 |
| `DeleteSet` | 回归 | 接口面描述所述行为复跑：删除动作唯一入参形态（既有断言复跑） | 回归 |
| `DependencyEdge` | 回归 | 接口面描述所述行为复跑：跨元素依赖事实（既有断言复跑） | 回归 |
| `Diagnostic` | 回归 | 接口面描述所述行为复跑：结构化诊断（既有断言复跑） | 回归 |
| `EdgeMark` | 回归 | 接口面描述所述行为复跑：边标记封闭四值（既有断言复跑） | 回归 |
| `EditError` | 回归 | 接口面描述所述行为复跑：写面错误（既有断言复跑） | 回归 |
| `EditErrorKind` | 回归 | 接口面描述所述行为复跑：写面判据封闭二十三值（既有断言复跑） | 回归 |
| `EditWarning` | 回归 | 接口面描述所述行为复跑：写面 warning（既有断言复跑） | 回归 |
| `Element` | 回归 | 接口面描述所述行为复跑：单个架构元素（既有断言复跑） | 回归 |
| `ElementFacts` | 回归 | 接口面描述所述行为复跑：元素级事实（既有断言复跑） | 回归 |
| `ElementKind` | 回归 | 接口面描述所述行为复跑：封闭三值（既有断言复跑） | 回归 |
| `ElementSpec` | 回归 | 接口面描述所述行为复跑：元素写回规格（既有断言复跑） | 回归 |
| `EmitTarget` | 回归 | 接口面描述所述行为复跑：渲染目标（语言 + 入口形态 + 透传查表）（既有断言复跑） | 回归 |
| `EntryAbsence` | 回归 | 接口面描述所述行为复跑：缺席两态（既有断言复跑） | 回归 |
| `EntryForm` | 回归 | 接口面描述所述行为复跑：入口形态三值（既有断言复跑） | 回归 |
| `EntryProblem` | 回归 | 接口面描述所述行为复跑：入口不可用理由二值（既有断言复跑） | 回归 |
| `EntryState` | 回归 | 接口面描述所述行为复跑：入口解析结论三态（既有断言复跑） | 回归 |
| `ExcludeSet` | 回归 | 接口面描述所述行为复跑：编译一次复用的排除矩阵（既有断言复跑） | 回归 |
| `ExportKind` | 回归 | 接口面描述所述行为复跑：导出面类别（既有断言复跑） | 回归 |
| `ExportSurface` | 回归 | 接口面描述所述行为复跑：单文件导出面（既有断言复跑） | 回归 |
| `FileEntryKind` | 回归 | 接口面描述所述行为复跑：文件树条目形态二值（既有断言复跑） | 回归 |
| `FileTreeMark` | 回归 | 接口面描述所述行为复跑：归属标记四值（既有断言复跑） | 回归 |
| `FixScope` | 回归 | 接口面描述所述行为复跑：处置对象封闭九值（既有断言复跑） | 回归 |
| `FixTarget` | 回归 | 接口面描述所述行为复跑：处置落点层二值（既有断言复跑） | 回归 |
| `GeneratedFile` | 回归 | 接口面描述所述行为复跑：应生成物内存载体（既有断言复跑） | 回归 |
| `GeneratedKind` | 回归 | 接口面描述所述行为复跑：生成物种类二值（既有断言复跑） | 回归 |
| `ImportBinding` | 回归 | 接口面描述所述行为复跑：顶层 import 绑定（既有断言复跑） | 回归 |
| `ImportFact` | 回归 | 接口面描述所述行为复跑：单条 import 事实（既有断言复跑） | 回归 |
| `Language` | 回归 | 接口面描述所述行为复跑：源文件语言三值（既有断言复跑） | 回归 |
| `Model` | 回归 | 接口面描述所述行为复跑：聚合后的完整模型（既有断言复跑） | 回归 |
| `ModelDiff` | 回归 | 接口面描述所述行为复跑：两模型结构差异（既有断言复跑） | 回归 |
| `ModelGraph` | 回归 | 接口面描述所述行为复跑：内存架构图（既有断言复跑） | 回归 |
| `ModelWrite` | 回归 | 接口面描述所述行为复跑：待落盘产物（既有断言复跑） | 回归 |
| `ModuleRef` | 回归 | 接口面描述所述行为复跑：透传目标三项事实（既有断言复跑） | 回归 |
| `NamedExport` | 回归 | 接口面描述所述行为复跑：一条具名 re-export（既有断言复跑） | 回归 |
| `Neighborhood` | 回归 | 接口面描述所述行为复跑：1-hop 邻域三项（既有断言复跑） | 回归 |
| `NodeMark` | 回归 | 接口面描述所述行为复跑：节点标记两值（既有断言复跑） | 回归 |
| `OpReexport` | 新增 | `{ target_fqn: String, op: String }` 两字段 + `required`；`Contract.op_reexports` 的值、`ContractOp.reexport` 的载荷；`Debug, Clone, PartialEq, Eq`（`$defs` 生成副本带 serde / specta 派生）；`lib_test.rs` 契约同源行 | 新增 |
| `Owner` | 回归 | 接口面描述所述行为复跑：归属结果二值（既有断言复跑） | 回归 |
| `OwnerIndex` | 回归 | 接口面描述所述行为复跑：归属索引（既有断言复跑） | 回归 |
| `ParseOutcome` | 回归 | 接口面描述所述行为复跑：解析产物（既有断言复跑） | 回归 |
| `Position` | 回归 | 接口面描述所述行为复跑：类型出现位置（既有断言复跑） | 回归 |
| `Relation` | 回归 | 接口面描述所述行为复跑：单条关系（既有断言复跑） | 回归 |
| `RelationSpec` | 回归 | 接口面描述所述行为复跑：内联出边唯一入参形态（既有断言复跑） | 回归 |
| `RelationTally` | 回归 | 接口面描述所述行为复跑：内联出边四态计数（既有断言复跑） | 回归 |
| `Reorder` | 回归 | 接口面描述所述行为复跑：写回搬迁块回报（既有断言复跑） | 回归 |
| `RustError` | 回归 | 接口面描述所述行为复跑：Rust 清单面错误二态（既有断言复跑） | 回归 |
| `RustResolver` | 回归 | 接口面描述所述行为复跑：Rust specifier 解析器（既有断言复跑） | 回归 |
| `ScanInput` | 回归 | 接口面描述所述行为复跑：扫描入参（既有断言复跑） | 回归 |
| `ScanOutcome` | 回归 | 接口面描述所述行为复跑：扫描产出（既有断言复跑） | 回归 |
| `SearchOutcome` | 回归 | 接口面描述所述行为复跑：检索结果（既有断言复跑） | 回归 |
| `SearchScope` | 回归 | 接口面描述所述行为复跑：检索范围三值（既有断言复跑） | 回归 |
| `SourceParser` | 回归 | 接口面描述所述行为复跑：单文件解析契约（既有断言复跑） | 回归 |
| `SourceSpan` | 回归 | 接口面描述所述行为复跑：源文本字节区间（既有断言复跑） | 回归 |
| `StarExport` | 回归 | 接口面描述所述行为复跑：通配 re-export（既有断言复跑） | 回归 |
| `SymbolFace` | 回归 | 接口面描述所述行为复跑：符号含义面（既有断言复跑） | 回归 |
| `TomlParser` | 回归 | 接口面描述所述行为复跑：TOML 解析器（既有断言复跑） | 回归 |
| `TsResolver` | 回归 | 接口面描述所述行为复跑：TS specifier 解析器（既有断言复跑） | 回归 |
| `TypeDecl` | 回归 | 接口面描述所述行为复跑：继承元数据（既有断言复跑） | 回归 |
| `Visibility` | 回归 | 接口面描述所述行为复跑：可见性封闭四值（既有断言复跑） | 回归 |
| `WriteAction` | 回归 | 接口面描述所述行为复跑：写面动作二值（既有断言复跑） | 回归 |
| `WriteCounts` | 回归 | 接口面描述所述行为复跑：元素 / 关系计数共享形（既有断言复跑） | 回归 |
| `WriteOutcome` | 回归 | 接口面描述所述行为复跑：计划层产物（既有断言复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实 `extract_crate` / `extract_file` / `resolve_aliases`） | 临时目录夹具 `TempDir::new(tag)`（`std::env::temp_dir()`，`write(relative, content)` 落源文件）真实跑取数器；不替身任何抽取内部函数 | AC-1 全部形态 / 路径归一 / 别名链 / 边界名字表行 |
| 无 mock（真实 `validate_schema` / `verify_shape`） | 纯 JSON `serde_json::Value` 直接调用写闸；零 fs、零网络 | 写闸全部行（AC-3） |
| 无 mock（真实 `extract_element` 真实抽取 fixture） | AC-2 正反两例在临时根写 `lib.rs` / `ask.rs` + schema，经 `extract_element` 真抽取与 `check` 真求值；不手造 `ApiSymbol` 假装抽取结果 | AC-2 反证 / 声明集含 op reexport 键行 |
| 无 mock（真实 `Contract::from_schema` / `module_refs` / `render`） | 直接构造 schema JSON 与 `EmitTarget` / `BTreeMap<String, Value>` 查表跑投影与渲染 | contract / emit / mod 全部行 |
| 进程边界替身：无（`dto::module_detail` 仅临时根读盘） | 临时根写 `.dev-team/architecture/graph/model/*.toml` + `models/**/*.schema.json` + 派生 md；真实读盘，零 mock | `reexport_aliases_of` / `interface_asset` / `module_detail` 行 |
| 夹具构造器 | 既有 `element(fqn, paths)` / `blank_element` / `with_contract_schema` / `symbols` 等 `check_test.rs` helper 复用；新增 `op_reexport` 属性的 `OpReexport` 字面量与 `Contract.reexports` 并列 | 全部 check 行 |
| 零时钟 / 零网络 / 零子进程 | `archi` crate 零写盘、零 spawn、零网络依赖保持（既有结构锚复跑） | 全部用例 |

---

### Backend.Infra.AgentRuntime -> packages/desktop/src-tauri/crates/infra/agent/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`archi-knowledge.md` / `sdk/archi_tool.rs` / `sdk/mount.rs` 均为模块内文件，**不另立文件级章节**（`archi-knowledge.md` 登记 `## 间接覆盖`；`sdk/archi_tool.rs` / `sdk/mount.rs` 零改动面，不登记）。本章标题即本批测试文件清单的唯一表达（4 份，全部既有：`lib_test.rs` 入口同级回归锚；`archi_knowledge_test.rs` 同批随动 + 新断言；`sdk/archi_tool_test.rs` 新增 `assets.interface` 扩面行；`sdk/mount_test.rs` 回归锚）。

**测试面**：`AgentRuntime.schema.json` 在盘、可解析且非空（**9 op / 10 具名类型** = 19 条；`properties` 19 键 = 9 op + 10 类型导出 `$ref`）＝ **有效契约**，本批零 diff，与 `design.md` 一致性核对**通过**（design 两表零本组行）。按过程 4b 测试面取 `archi_detail` 返回的接口面：**9 个操作与 10 个具名类型逐个映射为 `#### 待测功能` 条目（9 + 10 = 19 条）**，每条在 `#### 用例` 至少一行（回归口径：接口面描述所述行为）。本次变更的模块内面（`archi-knowledge.md` 两句 + 体量重冻；`archi_detail` 读面 `ops` 扩面 + `reexportedAs` 一跳）另起条目。**用例条件**取 `design.md`（C7、DD10–DD12、DD14、AC-6、AC-7、修改文件表）与 `desktop-archi-agent` delta 的 `#### Scenario:`（「reexport 形态句进骨架且体量四数重冻」「reexportedAs 只扫父链且恰一跳」「reexportedAs 含 $defs 类型透传同表」「interface.ops 含 op reexport 键」）。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/archi_knowledge_test.rs`（改 + 新） | 知识两句在场行 + 体量四数重冻行（`骨架与全文双门限冻结` / `体量冻结重冻实测值与门限一致` / `体量冻结派生段追加且行尾归一` / `体量门限文案随动` / `体量冻结超限文案如实且结构未动`）+ 机械面零回退回归 |
| `src/sdk/archi_tool_test.rs`（新） | `archi_detail` 响应 `assets.interface.ops` 扩面行 + `reexportedAs` 一跳 / 空数组 / `$defs` 透传 / 兄弟零命中行 + 既有 `assets` 三态与响应面回归 |
| `src/lib_test.rs`（回归锚） | `crate根导出面锚定_组合根与查询面与既有门面re_export可达` 零改复跑（本批零公开签名改动） |
| `src/sdk/mount_test.rs`（回归锚） | 工具面描述五句 ≤1500 B 与 `archi_contract_definition` 逐字不变（DD14：`mount.rs` 不改）复跑 |

#### 待测功能

**契约面 · 操作（`AgentRuntime.schema.json` 的 9 个 `x-function` 键，按 schema 序）**

- `catalog()`: 模型目录读数——纯静态表、零 IO、零参数、零凭据；每次返回新构造的对象（不引共享缓存单例）；只作建议面
- `parse_model_spec()`: 模型名解析纯函数单点（保存期与启动期共用）——末尾 `[1m]` 后缀 → 裸名 + 1M 窗长候选；其余方括号形态显式失败；无后缀 → 裸名 + null；空串 / 全空白是合法空模型名
- `compose_turn()`: 运行发起解析 + 装配（解析单点）——按默认 / 显式实例 / provider 解析引擎与参数，组装内核、runner 与 store 查询面；解析缺省或 provider 缺件显式失败
- `tool_surface()`: 会话可用工具清单（只读投影）——按 provenance 装配注入面后投影成挂载定义的名字 / 描述 / 参数原文三项（序 = 挂载清单序）
- `write_atomic()`: 原子写回单点（全仓唯一落盘实现）——同目录临时文件 + rename 覆盖，失败清临时文件；父目录缺失即失败且不代建目录
- `init_engine_log()`: 初始化引擎日志目录（进程一次，重复调用幂等保留首值；目录不预建，首次写入随文件创建失败而静默）
- `append_engine_log()`: 追加一行引擎日志（未初始化或 IO 失败静默；unix 毫秒前缀）
- `install_engine_panic_hook()`: panic 钩子——panic 信息追加进引擎日志后链式调用既有默认 hook
- `session_query()`: 会话域查询面构造（core 查询契约的 store 实现单点）

**契约面 · 具名类型（`AgentRuntime.schema.json` 的 10 个 `$defs`，按 schema 序）**

- `ComposedTurn`: 组合根装配产物：内核 + 解析好的 runner + store 查询面 + 快照定型双面
- `CatalogModel`: 模型目录的单模型条目：完整模型原文 + 能力元数据 + 模型级 effort 覆盖；目录只是建议面
- `CatalogProtocol`: 模型目录的单协议段：协议级 effort 建议值域 + 该协议常用模型条目
- `ModelCatalog`: 两级模型目录根（`protocols` 非空、每条协议 `models` 非空）：形状与不变量才是契约
- `EngineConfig`: 引擎门面连接配置字段面（协议 + 凭据 + 端点 + 双档模型）；`context_length` / `max_tokens` 不进本类型；凭据不入日志
- `ModelSpec`: 模型名解析产物：裸名 + 窗长候选
- `ModelSpecError`: 模型名后缀非法（保存期与启动期共用）：只承载模型名原文与原因，结构上不含凭据
- `EngineKind`: 引擎二值（`cli` 退役态·协议预留 / `sdk` 唯一活档；serde camelCase）
- `KernelWorkerPort`: worker 会话执行器：绑定组合 turn + run 事件出口，实现编排域 `WorkerAgentPort`
- `EngineFacade`: 引擎门面：`runner_for` 是引擎构造唯一 match 点；`resume` 装载缝与 sdk 引擎旁路载荷

**本次变更的模块内面（`design.md` 修改文件表 / 架构组件 C7 / DD12 / DD14 / delta 场景）**

- 模块内面 · `archi-knowledge.md` 两句（「三资产分工」段第 14 行「跨元素复用类型写 `$ref`…」段末同段续写、不新增段）：op reexport 形态句（`properties.<别名>` 用 `$ref` 指向同 crate 子元素 schema 的 op：`<相对前缀><叶段>.schema.json#/properties/<op>`；子留 `validate`、父出 `ask_validate`）+ 生成形态句（`.i.rs` 的 `pub type AskValidate = crate::ask::Validate;` / 手写 `pub use ask::validate as ask_validate;`、`.i.ts` 的 `export type { Validate as AskValidate } from '<specifier>';`、查表缺席只出 `// 透传自` 注释）
- 模块内面 · 体量四数重冻：两处精确 `assert_eq!` 按新实测同批重冻（预期骨架 9004 / 全文 9193）+ 两门限文案随动；门限 9020 / 9209 与派生段 189 B 不动
- 模块内面 · `archi_detail` 读面增量（经 `dto::module_detail` 投影自动带出，`sdk/archi_tool.rs` 零改动）：`assets.interface.ops` 含 op reexport 键；`assets.interface.reexportedAs` 一跳父链别名（`$defs` 透传同表）
- 模块内面 · 零改动面：`sdk/archi_tool.rs` 执行体零新分支 / 零新参数；`sdk/mount.rs` 描述面（五句 ≤1500 B 与 `archi_contract_definition`）逐字不变；`AgentRuntime.schema.json` / `AgentRuntime.md` 零 diff

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| 知识两句在场（op reexport 形态句 + 生成形态句） | 新增 | `archi-knowledge.md` 骨架含 op reexport 形态句的必需串（`properties.<别名>` / `$ref` 指向同 crate 子元素 schema 的 op / `<相对前缀><叶段>.schema.json#/properties/<op>` / 子留 `validate`、父出 `ask_validate`）与生成形态句的必需串（`pub type AskValidate = crate::ask::Validate;` / `pub use ask::validate as ask_validate;` / `export type { Validate as AskValidate } from '<specifier>';`）；两句位于「三资产分工」段（第 14 行）同段续写、不新增段 | 新增 |
| 体量四数重冻（`骨架与全文双门限冻结`） | 修改 | 既有精确值 `8429` / `8618` → 实测（预期 `9004` / `9193`）；门限仍 `9020` / `9209`（不抬锚）；全文 = 骨架 + 派生段 189 B | 修改 |
| 体量门限文案随动 | 修改 | 同文件其余 `8429` / `8618` 字面（`体量冻结重冻实测值与门限一致` / `体量冻结派生段追加且行尾归一` / `体量门限文案随动` / `体量冻结超限文案如实且结构未动` 的断言与文案）按同新值替换；两处门限文案与 `增量全在骨架` 的 189 B 不动 | 修改 |
| 知识机械面零回退 | 回归 | 零围栏（` ``` ` 计数 0）、零 `<>` 占位、零 `[element."` 前缀、零 `kind = ` 行首、零结构诊断词、七段全在、不改既有句（既有 `段标题逐句在场` / `语法教学段全离场` / `零结构诊断可执行词` / `骨架零尖括号占位` / `跨元素ref规则在场` 复跑） | 回归 |
| `archi_detail` 响应 `assets.interface.ops` 含 op reexport 键 | 新增 | 临时根 schema 的 `properties` 同时含 `x-function` 键 `parse` 与 op reexport 键 `ask_validate`（op 指针） ⇒ `payload["assets"]["interface"]["ops"]` 含两名（`ask_validate` 与 `parse` 同列）；`classes` / `types` / `reexports` / `categories` 逐字不变 | 新增 |
| `assets.interface.reexportedAs` 一跳父链 | 新增 | 元素 `Backend.Core.Orchestration.Ask`（父 `Orchestration` schema 在盘，`properties.ask_validate.$ref = "./Orchestration/Ask.schema.json#/properties/validate"`）⇒ `reexportedAs == [{ name: "validate", element: "Backend.Core.Orchestration", alias: "ask_validate" }]` | 新增 |
| `reexportedAs` 空数组三形态 | 边界 | `Backend.Core.Orchestration` 自身无祖先再导出 ⇒ `[]`；父 schema 缺席 ⇒ `[]`（零报错）；`assets.interface.present = false` ⇒ `[]`（字段不省略、不出 `null`） | 新增 |
| `reexportedAs` `$defs` 类型透传同表与兄弟零命中 | 边界 | 祖先 `$defs.Y = { "$ref": "<本元素>.schema.json#/$defs/Y" }` ⇒ `{ name: "Y", element: 祖先 FQN, alias: "Y" }`；同 crate 非祖先兄弟再导出 ⇒ 零命中（父链外，已知边界） | 新增 |
| `archi_detail` 既有字段面零改动 | 回归 | `element` / `dependsOn` / `dependedBy` / `children` / `doc` / `api` / `resolvedEntry` / `fileHash` / `assets`（`topology` / `interface` / `doc` 三段）/ `reading` 逐字不变；既有 `三资产皆缺` / `只有接口文件` / `只有文档` 三态与 `six_shape_root` 的 `assets.interface` 断言复跑 | 回归 |
| `mount.rs` / `archi_tool.rs` 零改动面回归 | 回归 | `mount_test.rs` 既有断言复跑（描述五句 ≤1500 B、`archi_contract_definition` 逐字不变）；`archi_tool_test.rs` 既有 `archi_detail` 参数面（`element` 必填 / 未知键拒收）与响应形状用例复跑 | 回归 |
| `crate根导出面锚定` | 回归 | `lib_test.rs` 的 `crate根导出面锚定_组合根与查询面与既有门面re_export可达` 零改复跑（本批零公开签名改动） | 回归 |
| `catalog()` | 回归 | 接口面描述所述行为复跑：纯静态表、零 IO、零参数、每次新构造（既有断言复跑） | 回归 |
| `parse_model_spec()` | 回归 | 接口面描述所述行为复跑：`[1m]` 后缀解析 / 其余方括号形态显式失败 / 无后缀 null / 空串合法（既有断言复跑） | 回归 |
| `compose_turn()` | 回归 | 接口面描述所述行为复跑：解析缺省或 provider 缺件显式失败（既有断言复跑） | 回归 |
| `tool_surface()` | 回归 | 接口面描述所述行为复跑：工具清单按挂载清单序投影三项（既有断言复跑） | 回归 |
| `write_atomic()` | 回归 | 接口面描述所述行为复跑：同目录临时文件 + rename；父目录缺失即失败且不代建目录（既有断言复跑） | 回归 |
| `init_engine_log()` | 回归 | 接口面描述所述行为复跑：进程一次、重复调用幂等保留首值（既有断言复跑） | 回归 |
| `append_engine_log()` | 回归 | 接口面描述所述行为复跑：未初始化或 IO 失败静默（既有断言复跑） | 回归 |
| `install_engine_panic_hook()` | 回归 | 接口面描述所述行为复跑：panic 信息追加进日志后链式调用默认 hook（既有断言复跑） | 回归 |
| `session_query()` | 回归 | 接口面描述所述行为复跑：查询面构造单点（既有断言复跑） | 回归 |
| `ComposedTurn` | 回归 | 接口面描述所述行为复跑：组合根装配产物四段形状（既有断言复跑） | 回归 |
| `CatalogModel` | 回归 | 接口面描述所述行为复跑：单模型条目建议面字段（既有断言复跑） | 回归 |
| `CatalogProtocol` | 回归 | 接口面描述所述行为复跑：协议段建议值域 + 常用模型（既有断言复跑） | 回归 |
| `ModelCatalog` | 回归 | 接口面描述所述行为复跑：两级目录根非空不变量（既有断言复跑） | 回归 |
| `EngineConfig` | 回归 | 接口面描述所述行为复跑：连接必需字段、旁路载荷不在本类型、凭据不入日志（既有断言复跑） | 回归 |
| `ModelSpec` | 回归 | 接口面描述所述行为复跑：裸名 + 窗长候选（既有断言复跑） | 回归 |
| `ModelSpecError` | 回归 | 接口面描述所述行为复跑：模型名原文与原因、结构不含凭据（既有断言复跑） | 回归 |
| `EngineKind` | 回归 | 接口面描述所述行为复跑：`cli` / `sdk` 二值、serde camelCase（既有断言复跑） | 回归 |
| `KernelWorkerPort` | 回归 | 接口面描述所述行为复跑：worker 执行器端口形状（既有断言复跑） | 回归 |
| `EngineFacade` | 回归 | 接口面描述所述行为复跑：`runner_for` 唯一构造 match 点与装载缝（既有断言复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（`include_str!` / 真实 `knowledge()`） | `archi_knowledge_test.rs` 直接读内嵌骨架与拼装输出（`skeleton()` / `text()`），零替身、零 fs | 知识两句 / 体量重冻 / 机械面行 |
| 无 mock（真实 `tempfile::TempDir` 根 + 真实 `dto::module_detail` 投影） | `archi_tool_test.rs` 用既有 `TempDir` 写 `.dev-team/architecture/graph/model/*.toml` + `models/**/*.schema.json`，调工具执行体走真实读盘 | `archi_detail` 扩面行 / `reexportedAs` 行 |
| 无 mock（真实 `mount.rs` 注册表） | `mount_test.rs` 直接取 `ToolMount` 定义面与 `archi_contract_definition`，零替身 | 零改动面回归行 |
| 零时钟 / 零网络 / 零子进程 | 本模块本批不引入新的进程边界；既有离线约束保持 | 全部用例 |

---

### packages/desktop/src/views/architecture/lib/interface-detail.ts -> packages/desktop/src/views/architecture/lib/interface-detail.test.ts

**粒度判定**：`Desktop.Views.Architecture` 的 `resolvedEntry.path = null`（`absence = "undeclared"`）⇒ **文件级（被迫降级）**，`MUST NOT` 出模块级章节；左侧写源文件路径，右侧为源同目录同主干测试文件（既有，落点同 `lib/fqn.test.ts` / `lib/marks.test.ts` 款）。建议补入口见 `## 不可测试项 1`。

**测试面**：有效契约无（`$defs {}` + `properties {}`）⇒ 取 `design.md`「公共函数 / API」的 `interfaceItemDetail` / `resolveRefTarget` 两行 +「类型定义」的 `InterfaceItemDetail` 一行，配 C8 / DD14 与 `desktop-archi-canvas` delta 的「function-ref 顺 $ref 读子 schema 显签名」场景（第三态 + 路径归一）。零猜测：条目全部来自这两处，无一条来自 `grep` 源文件的导出声明。

**查询锚**：纯函数，断言直接取 `interfaceItemDetail(...)` / `resolveRefTarget(...)` 返回值；既有 `describe('interfaceItemDetail：函数条目')` 等区块沿用；零渲染、零 IPC。

#### 待测功能

- `interfaceItemDetail(schema: unknown, kind: SurfaceItemKind, name: string): InterfaceItemDetail | null`: `kind === 'function'` 三态——`'x-function' in property` ⇒ 既有 `{ kind: 'function', name, function }`；`typeof property.$ref === 'string'` ⇒ `{ kind: 'function-ref', name, target: property.$ref }`；其余 ⇒ `null`；`class` / `type` / `reexport` 三支逐字不变
- `resolveRefTarget(schemaPath: string, reference: string): { path: string; op: string } | null`: 拆 `filePart | '#/properties/<op>'` 与 `dirname(schemaPath) + filePart` 的 `.` / `..` 归一（纯函数、零 IO）；非 `.schema.json#` / 无 `/properties/` ⇒ `null`
- `InterfaceItemDetail`: 联合新增 `{ kind: 'function-ref'; name: string; target: string }`（`target` = `properties.<k>.$ref` 原文）；既有 `class` / `function` / `type` / `reexport` 四支逐字不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `interfaceItemDetail` function 条目带 `x-function`（回归） | 回归 | 既有 `interfaceItemDetail：函数条目` 两例逐字复跑（入参含 optional 与返回；条目缺席 `null`） | 回归 |
| `interfaceItemDetail` function 条目为 op 指针 ⇒ `function-ref` | 新增 | `schema.properties = { ask_validate: { $ref: './Orchestration/Ask.schema.json#/properties/validate' } }` 调 `interfaceItemDetail(schema, 'function', 'ask_validate')` ⇒ `{ kind: 'function-ref', name: 'ask_validate', target: './Orchestration/Ask.schema.json#/properties/validate' }`（`target` 逐字原文） | 新增 |
| `interfaceItemDetail` function 三态第三支 ⇒ `null` | 边界 | `properties.<k>` 为空对象 / 只有 `description` / `$ref` 非字符串（`42` / `null` / `{}`）/ 条目缺席 ⇒ 均 `null`（不抛、不落 `function`） | 新增 |
| `interfaceItemDetail` `$ref` 空串边界 | 边界 | `properties.x = { $ref: '' }` ⇒ `{ kind: 'function-ref', name: 'x', target: '' }`（`typeof === 'string'` 判定不变；下游 `resolveRefTarget` 返回 `null` 走降级） | 新增 |
| `interfaceItemDetail` 其它三支零随动 | 回归 | `describe('interfaceItemDetail：class 条目')` / `类型条目` / `透传条目` 既有断言复跑（`class` / `type` / `reexport` 逐字不变） | 回归 |
| `resolveRefTarget` 相对前缀拆解与归一 | 新增 | `schemaPath = '.dev-team/architecture/models/Backend/Core/Orchestration.schema.json'`，`reference = './Orchestration/Ask.schema.json#/properties/validate'` ⇒ `{ path: '.dev-team/architecture/models/Backend/Core/Orchestration/Ask.schema.json', op: 'validate' }`；`../<祖先>/X.schema.json#/properties/<op>` 上溯归一无 `..` 残留 | 新增 |
| `resolveRefTarget` `.` / 多重 `..` 归一 | 边界 | `././A/../B.schema.json#/properties/run` / `../../a/../b.schema.json#/properties/run` ⇒ `path` 无 `.` / `..` 段残留；`op` 为 fragment 末段原文 | 新增 |
| `resolveRefTarget` 非法形态 ⇒ `null` | 异常 | `reference` 为空串 / 不含 `#` / `#/$defs/Validate`（无 `/properties/`）/ `#/properties/`（空 op）/ `#/validate` / 非 `.schema.json#` 收尾 ⇒ `null`（不抛） | 新增 |
| `resolveRefTarget` 纯函数零 IO | 边界 | 同一入参连续两次返回逐字相等；不装配 invoke mock 仍可调用（源码自证零 `commands.` / 零 `invoke` / 零 `@tauri-apps` / 零 fs 导入） | 新增 |
| `InterfaceItemDetail` 类型面 | 新增 | 联合新增支 `{ kind: 'function-ref'; name: string; target: string }` 可被类型收窄；既有四支逐字不变（编译期断言 + 源码自证） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（纯函数 + 字面量 schema 对象） | 直接以对象字面量 / `JSON.parse` 构造 schema，调用两导出函数；零 fs、零渲染 | 全部行为用例 |
| 零 IPC 装置（反向锚） | 不装配 `vi.mock('@tauri-apps/api/core')`：若 `interface-detail.ts` 偷调命令，测试因 jsdom 无 Tauri 宿主直接失败 | 全部用例（纯函数零 IO 的运行时保证） |
| 无 mock（既有断言不变量） | `interface-detail.test.ts` 既有断言零改复跑 | 回归用例 |

### packages/desktop/src/views/architecture/components/dashboard/api-item-drawer.tsx -> packages/desktop/src/views/architecture/components/dashboard/api-panel.test.tsx

**粒度判定**：同属 `Desktop.Views.Architecture`，入口未声明 ⇒ **文件级**；`api-item-drawer.tsx` 无独立测试文件，既有抽屉用例区在 `api-panel.test.tsx`（`describe('ApiPanel：条目抽屉')`，抽屉只经 `ApiPanel` 挂载）⇒ 落点 `components/dashboard/api-panel.test.tsx`（既有，改 + 新）。**不另立独立集成测试章节**。

**测试面**：有效契约无 ⇒ 取 `design.md`「公共函数 / API」的 `ApiItemDrawer` 一行 +「类型定义」的 `ApiItemDrawerProps` 一行，配 C8 / DD14 / DD15 与 `desktop-archi-canvas` delta 的「抽屉被引用页签的别名可点跳转」「function-ref 顺 $ref 读子 schema 显签名」两场景。**查询锚**：`archi-api-drawer` / `archi-api-drawer-attributes` / `archi-api-drawer-deps` / `archi-api-dependency`（既有）+ `archi-api-drawer-function-ref`（本变更新增 testid）；`read_file` 经 `invokeMock` 按路径分发计数。

#### 待测功能

- `ApiItemDrawer({ root, item, schemaPath, generatedPath, reexportedAs, fqn, onClose, onFocus }: ApiItemDrawerProps): React.JSX.Element`: ① 「属性 / 签名」页签 `function-ref` 支——`resolveRefTarget` → `useFileText(root, target.path)` → 解析 JSON → `interfaceItemDetail(targetSchema, 'function', detail.op)` 取 `FunctionView` → 复用 `FunctionBlock` 渲真签名 + 一行 `透传自 <target>`；读不到 / 解析不出 / 条目缺失 ⇒ 降级 `透传引用 <target>`（`data-testid="archi-api-drawer-function-ref"`）；② 「被引用」页签——`callers.length === 0` 且有 `reexportedAs.find(a => a.name === item.name)` 时呈 `无直接引用；经 <element>.<alias> 再导出`，导出方 `Button` `onClick={() => onFocus(alias.element)}`；③ 其余逐字不变（零新增 invoke，只多一次既有 `read_file` 按需读）
- `ApiItemDrawerProps`: 增 `reexportedAs: ArchiReexportAlias[]`（`import type` 自 `@/types/generated/bindings`）；既有七字段零改动

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ApiItemDrawer` 属性页签 `function-ref` 显真签名 | 新增 | 条目 `ask_validate`（`properties.ask_validate = { $ref: '…/Ask.schema.json#/properties/validate' }`）；点条目开抽屉再切「属性 / 签名」页签 ⇒ 经 `read_file` 读 `resolveRefTarget` 解析出的目标路径（恰一次）；目标 schema 的 `properties.validate` 带 `x-function` ⇒ 渲 `FunctionBlock`（入参 / 返回与子 op 的 `x-function` 逐项一致）+ 一行 `透传自 <target>`（`data-testid="archi-api-drawer-function-ref"`） | 新增 |
| `ApiItemDrawer` 属性页签 `function-ref` 读不到 ⇒ 降级 `透传引用 <target>` | 异常 | `read_file` 对目标路径返回 `null`（目标不在盘）⇒ 降级显示 `透传引用 <target>`（不空白、不崩溃）；无 `FunctionBlock` | 新增 |
| `ApiItemDrawer` 属性页签 `function-ref` 解析不出 / 条目缺失 ⇒ 降级 | 异常 | 目标 schema 非 JSON / 目标 `properties.validate` 缺席 / 目标 `x-function` 缺席 ⇒ 降级 `透传引用 <target>`（同一形态，不落空白占位） | 新增 |
| `ApiItemDrawer` 属性页签 `function-ref` `path = null` ⇒ 零 invoke | 边界 | `resolveRefTarget` 返回 `null`（`$ref` 非法形态）⇒ 不发目标 `read_file`（`invokeMock` 计数 0）；页签仍可开不崩，显示降级 `透传引用 <target>` | 新增 |
| `ApiItemDrawer` 页签懒读：激活才读目标 schema | 边界 | 打开抽屉时不读目标 schema（只按既有契约读本元素 schema / 生成物）；切到「属性 / 签名」才发一次目标 schema 读；切页签往返不重复读 | 新增 |
| `ApiItemDrawer` 被引用页签别名可点跳转 | 新增 | 条目 `validate`（callers 为空、`reexportedAs` 含 `{ name: 'validate', element: 'Backend.Core.Orchestration', alias: 'ask_validate' }`）⇒ 切「被引用」页签呈 `无直接引用；经 Backend.Core.Orchestration.ask_validate 再导出`；导出方为 `Button`，点击触发一次 `onFocus('Backend.Core.Orchestration')`；点击前后 `invokeMock` 调用计数不变（零新增 invoke） | 新增 |
| `ApiItemDrawer` 被引用页签 callers 非空 ⇒ 名单照旧 | 边界 | callers 非空且有别名 ⇒ 既有声明者清单呈现（别名不替换清单，只作补充）；零「无直接引用；经 …」文案 | 新增 |
| `ApiItemDrawer` 被引用页签无别名 ⇒ 既有空态 | 回归 | callers 为空且 `reexportedAs` 无同名别名 ⇒ 既有「无模块声明使用」（既有断言复跑） | 回归 |
| `ApiItemDrawer` 抽屉既有用例全量回归 | 回归 | `describe('ApiPanel：条目抽屉')` 既有断言复跑（三页签在位 / 属性页签 class 与 type / `read_file` 只读一次拼 root / 类型代码页签按需读与无生成物提示 / 被引用清单短名 + title + 点击聚焦 / schema 缺盘「文件不存在」/ 关闭抽屉卸载 / 零重新取数） | 回归 |
| `ApiItemDrawerProps` 入参面 | 新增 | props 增 `reexportedAs: ArchiReexportAlias[]`（必填）；`ApiPanel` 传 `asset.reexportedAs`（源码自证 `<ApiItemDrawer … reexportedAs={asset.reexportedAs} />`）；既有七字段逐字不变 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用 `api-panel.test.tsx` 既有 `vi.mock` + `invokeMock` 按命令名分发：`read_file` 按路径返回本元素 schema / 生成物 / 目标子元素 schema（新增 `…/Ask.schema.json` 夹具路径）；未预期命令 reject | 全部用例（`function-ref` 读盘 / 调用计数） |
| 无 UI 原语替身 | `StandardDrawer` / `Tabs` / `Button` / `Badge` 真实渲染（页签切换、按钮可点为被测面）；`FunctionBlock` 真实复用 | 属性页签 / 被引用页签 |
| 无 `interface-detail` 替身 | `interfaceItemDetail` / `resolveRefTarget` / `functionView` 真实组合（三态与路径归一即被测面的一部分） | `function-ref` 四行 |
| `onFocus` 注入依赖 | `vi.fn()` 作为 `ApiPanel` props 传入（透传至抽屉），断言调用次数与入参 | 被引用页签别名行 |
| 夹具构造器 | `asset(overrides)` 补 `reexportedAs: []` 基座；带别名用例覆写 `reexportedAs: [{ name, element, alias }]`；`relation(from, to, { apis, types })` 既有形制 | 全部用例 |
| 零时钟 | 不装配 fake timers（零 effect 面保持） | 全部用例 |

### packages/desktop/src/views/architecture/components/dashboard/api-panel.tsx -> packages/desktop/src/views/architecture/components/dashboard/api-panel.test.tsx

**粒度判定**：同属 `Desktop.Views.Architecture`，入口未声明 ⇒ **文件级**；落点按组件约定（源同目录同主干 `api-panel.test.tsx`，与 `contract-panel.test.tsx` / `element-tree.test.tsx` 同款；本组件是元素内部件，不经 `index.ts` 外露，测试按 props 直挂）。

**测试面**：有效契约无 ⇒ 取 `design.md`「公共函数 / API」的 `ApiPanel` 一行 +「类型定义」的 `ApiPanelProps` 一行（`ApiPanelProps` 零改动），配 C8 / DD15 与 `desktop-archi-canvas` delta 的「op reexport 条目进 function 组且零引用时呈再导出徽章」场景及 testid 清单（新增 `archi-api-reexport-badge`）。**`surfaceGroups` / `surfaceUsage` 不在此章复测**（行为归 `surface-items` / `surface-usage` 章），本章只判「徽章落地与单点消费」。

**查询锚**：只用 spec 逐字给出的 testid —— 既有 `archi-api-panel` / `archi-api-summary` / `archi-api-shape` / `archi-api-group`（`data-group`）/ `archi-api-group-trigger` / `archi-api-name`（`data-name` / `data-kind`）/ `archi-api-deps` / `archi-api-loading` / `archi-api-error` / `archi-api-empty` + 新增 `archi-api-reexport-badge`；`MUST NOT` 以样式类名作查询挂钩。

#### 待测功能

- `ApiPanel({ asset, loading, error, relations, fqn, onFocus, root, schemaPath, generatedPath }: ApiPanelProps): React.JSX.Element`: 行「被引用」列——`callers.length === 0` 且 `asset.reexportedAs.find(a => a.name === item.name)` 命中 ⇒ `Badge variant="secondary"`（文案 `再导出 → <element>.<alias>`，`data-testid="archi-api-reexport-badge"`），不裸显「引用 0」；`callers` 非空时徽章只作补充；`<ApiItemDrawer … reexportedAs={asset.reexportedAs} />`；function 组自动含 op reexport 条目（读 `asset.ops`，零改动）；分组 / 排序 / 四态 / 其余 testid 逐字不变
- `ApiPanelProps`: 零改动（`asset` 自带新字段；不含 `api.status` / `apiFindings` / `resolvedEntry` / 漂移标记）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ApiPanel` 零引用 + 别名命中 ⇒ 再导出徽章（不裸显「引用 0」） | 新增 | `asset({ ops: ['ask_validate'], reexportedAs: [{ name: 'ask_validate', element: 'Backend.Core.Orchestration', alias: 'ask_validate' }] })`、零 relations ⇒ 该行「被引用」列呈 `data-testid="archi-api-reexport-badge"`，文案 `再导出 → Backend.Core.Orchestration.ask_validate`；该行文本零「引用 0」；同表其它零引用且无别名的行仍呈「引用 0」 | 新增 |
| `ApiPanel` op reexport 条目进 function 组且 `data-kind` 为 function | 新增 | `asset.ops` 同时含 `parse`（x-function 键）与 `ask_validate`（op reexport 键）⇒ function 组（`data-group="ops"`）两行齐（`data-name` 含两名），`data-kind` 同为 `function`（`KIND_LABELS` 同）；`classes` / `types` / `reexports` 组不受影响 | 新增 |
| `ApiPanel` callers 非空 + 别名 ⇒ 徽章只作补充 | 边界 | `relations` 含一个 `from=App.Core, apis=['ask_validate']` 声明 ⇒ 行仍呈「引用 1」与声明者清单；徽章可呈（补充），不替换引用数 | 新增 |
| `ApiPanel` `reexportedAs` 按 `name` 精确匹配 | 边界 | `reexportedAs` 多条目（`name` 分别为 `validate` / `load`）且当前条目为 `load` ⇒ 只取 `load` 的别名为徽章文案；`name` 大小写不同 / 前后缀不同不串行 | 新增 |
| `ApiPanel` 别名不进入向计数 | 边界 | 仅凭 `reexportedAs` 命中而 relations 为空 ⇒ 依赖数为 0（`reexportedAs` 不进 `surfaceUsage` 计数）；徽章文案不改「引用 N」为别名数 | 新增 |
| `ApiPanel` 夹具 `asset()` 补 `reexportedAs: []` 与既有用例全量回归 | 修改 | `asset(overrides)` 基座补 `reexportedAs: []`（TS2741 解红）；既有 `describe` 全量复跑（四态早退 / 摘要与分组 / 排序 / 依赖数 / 抽屉 / 挂载与 props 边界 / 源码自证 / testid 清单） | 修改 |
| `ApiPanel` 源码自证（零 effect / 零 invoke / 单点消费） | 回归 | 真实源全文：零 `useEffect` / `setInterval` / `invoke(` / `commands.`；`reexportedAs` 只在行内徽章（`asset.reexportedAs.find`）与 `<ApiItemDrawer` props 两处消费；`surfaceGroups(` 既有单点调用不新增第二份 | 回归 |
| `ApiPanelProps` 入参面（零改动） | 回归 | 既有 props 面（`asset` / `loading` / `error` / `relations` / `fqn` / `onFocus` / `root` / `schemaPath` / `generatedPath`）逐字不变；`asset` 自带新字段 `reexportedAs`，无新增 props；不含 `api.status` / `apiFindings` / `resolvedEntry` / 漂移标记（既有断言复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有 `vi.mock` + `invokeMock`；面板本件零 invoke（计数恒 0 反向锚） | 全部用例 |
| 无 UI 原语替身 | `Badge` / `Button` / `Collapsible` / `ScrollArea` / `StandardDrawer` 真实渲染 | 徽章 / 分组 / 抽屉 |
| 无 `surfaceUsage` / `surfaceGroups` 替身 | 真实组合（入向反查与分组即被测语义；两生产函数零改动仍真实跑） | 计数 / 分组行 |
| 夹具构造器 | `asset(overrides)` 基座补 `reexportedAs: []`（`present: true` / 三组非空 / `categories` 非空保持）；`relation(from, to, { apis, types })`；`onFocus = vi.fn()` | 全部用例 |
| 零时钟 | 不装配 fake timers | 全部用例 |

### packages/desktop/src/views/architecture/components/architecture-panel.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

**粒度判定**：同属 `Desktop.Views.Architecture`，入口未声明 ⇒ **文件级**；本文件**零行为改动**，仅既有测试夹具 `interfaceOf(overrides)` 因 `ArchiInterfaceAsset` 新增必填字段 `reexportedAs` 而编译随动（TS2741）⇒ 回归适配章（只补夹具、零新断言）。

**测试面**：有效契约无、`design.md` 公共 API 两表对本文件**零条目**（公开面零变化）⇒ 测试面取文件公开导出 `ArchitecturePanel({ root, mode }: ArchitectureCanvasProps)`（回归口径）。

#### 待测功能

- `ArchitecturePanel({ root, mode }: ArchitectureCanvasProps): React.JSX.Element`: 文件公开导出（本批零改动；行为由既有断言原样复跑，仅夹具补 `reexportedAs: []`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `interfaceOf` 夹具补 `reexportedAs: []` | 修改 | `interfaceOf(overrides: Partial<ArchiInterfaceAsset>): ArchiInterfaceAsset` 返回标注 ⇒ 缺 `reexportedAs` 即 TS2741；补 `reexportedAs: []` 且缺省「不在盘」语义不变（`present: false` + 三组空 + `bytes: 0`） | 修改 |
| `ArchitecturePanel` 既有用例全量回归 | 回归 | 既有断言零改复跑（左栏三视图 / `CardHeader` 两态 / 画布与边标记 / 信息面板两态 / 聚焦切换 / 分段切换），零新增断言 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有按命令名分发（`archi_graph` / `archi_drift` / `archi_module` / `read_file` 等） | 全部用例 |
| 无 UI 原语 / 子组件替身 | 整棵 `ArchitecturePanel` 真实渲染 | 全部用例 |
| 夹具构造器 | `interfaceOf(overrides)` 补 `reexportedAs: []`；`detailOf(fqn)` 十字段既有形制 | 全部用例 |
| 零 fs | 本章零源码自证用例 | — |

### packages/desktop/src/views/architecture/architecture-view.tsx -> packages/desktop/src/views/architecture/architecture-view.test.tsx

**粒度判定**：同属 `Desktop.Views.Architecture`，入口未声明 ⇒ **文件级**；本文件**零行为改动**，仅既有 `interfaceAsset()` 夹具补 `reexportedAs: []`（`ArchiInterfaceAsset` 返回标注 ⇒ TS2741）⇒ 回归适配章。

**测试面**：公开面零变化 ⇒ 测试面取文件公开导出 `ArchitectureView({ root }: { root: string | null })`（回归口径）。

#### 待测功能

- `ArchitectureView({ root }: { root: string | null }): React.JSX.Element`: 文件公开导出（本批零改动；既有断言原样复跑，仅夹具补 `reexportedAs: []`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `interfaceAsset` 夹具补 `reexportedAs: []` | 修改 | `interfaceAsset(): ArchiInterfaceAsset` 返回标注 ⇒ 补 `reexportedAs: []`；`moduleDetailOf` 十字段全文随动带出 | 修改 |
| `ArchitectureView` 既有用例全量回归 | 回归 | 既有断言零改复跑（整页挂载与路由面），零新增断言 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有按命令名分发 | 全部用例 |
| 无子组件替身 | 整页真实渲染 | 全部用例 |
| 夹具构造器 | `interfaceAsset()` 补 `reexportedAs: []` | 全部用例 |
| 零 fs | 本章零源码自证用例 | — |

### packages/desktop/src/views/architecture/lib/surface-items.ts -> packages/desktop/src/views/architecture/lib/surface-items.test.ts

**粒度判定**：同属 `Desktop.Views.Architecture`，入口未声明 ⇒ **文件级**；本文件**零改动**（`surface-items.ts` 分组与排序读 `asset` 的四个数组，`ops` 已含 op reexport 键 ⇒ 自动入 function 组，不新增组）；仅既有测试夹具 `asset()` 补 `reexportedAs: []`（`asset(overrides: Partial<ArchiInterfaceAsset>): ArchiInterfaceAsset` 返回标注 ⇒ TS2741）⇒ 回归适配章。

**测试面**：公开面零变化 ⇒ 测试面取文件公开导出 `surfaceGroups(asset: ArchiInterfaceAsset, usage: SurfaceUsage): SurfaceGroup[]`（回归口径）。

#### 待测功能

- `surfaceGroups(asset: ArchiInterfaceAsset, usage: SurfaceUsage): SurfaceGroup[]`: 四组分组（class → ops → types → reexports）与组内按依赖数倒序 + 名字字典序（本批零改动；`ops` 含 op reexport 键时自动入 `ops` 组）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `asset()` 夹具补 `reexportedAs: []` | 修改 | 既有两个夹具点（`asset(overrides)` 缺省字面量与其返回标注）补 `reexportedAs: []`；其余断言面零改 | 修改 |
| op reexport 键自动入 function 组 | 回归 | `asset({ ops: ['parse', 'ask_validate'], ... })` ⇒ `surfaceGroups` 的 `ops` 组含两行（`surface-items.ts` 零改动：只读四数组）；四组键序仍 `['classes', 'ops', 'types', 'reexports']`（既有断言复跑形） | 回归 |
| `surfaceGroups` 既有用例全量回归 | 回归 | 既有断言零改复跑（四组 / 组内排序 / 类型组剔已归组名 / 空组），零新增断言 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（纯函数 + 字面量资产） | `asset(overrides)` / `usage` 构造器直出；零 fs、零渲染、零 IPC | 全部用例 |
| 零 IPC 装置（反向锚） | 不装配 `vi.mock('@tauri-apps/api/core')` | 全部用例 |
| 无 `surface-usage` 替身 | 真实 `surfaceUsage` 组合（`usage` 即被测入参，不假造第二份反查） | 排序行 |

### packages/desktop/src/views/architecture/hooks/use-archi-module.ts -> packages/desktop/src/views/architecture/hooks/use-archi-module.test.ts

**粒度判定**：同属 `Desktop.Views.Architecture`，入口未声明 ⇒ **文件级**；本文件**零改动**（触发条件、组合键与返回形状逐字不变，新字段随 `archi_module` 载荷到场）；仅既有 `detailOf()` 的 `interface` 字面量补 `reexportedAs: []`（返回标注 `ArchiModuleDetail` ⇒ TS2741）⇒ 回归适配章。

**测试面**：公开面零变化 ⇒ 测试面取文件公开导出 `useArchiModule(root: string | null, fqn: string | null): ArchiModuleState`（回归口径）。

#### 待测功能

- `useArchiModule(root: string | null, fqn: string | null): ArchiModuleState`: 取数 hook（触发条件、组合键与返回形状逐字不变；`assets.interface.reexportedAs` 随 `archi_module` 载荷到场，不新增取数）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `detailOf()` 接口字面量补 `reexportedAs: []` | 修改 | `detailOf(fqn: string): ArchiModuleDetail` 的 `interface` 字面量补 `reexportedAs: []`；`:148` 的 `...base.assets.interface` 展开随之带出，无需另改 | 修改 |
| `reexportedAs` 随载荷透传（零新增取数） | 回归 | `detailOf` 的 interface 带非空 `reexportedAs` ⇒ `result.current.detail?.assets.interface.reexportedAs` 逐字到场；`archi_module` 调用次数与组合键不变（既有取数纪律复跑） | 回归 |
| `useArchiModule` 既有用例全量回归 | 回归 | 既有断言零改复跑（取数触发 / 重取 / 错误面 / 三列互不吞并），零新增断言 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有按命令名分发（`archi_module` 返回 `detailOf(fqn)`） | 全部用例 |
| 无 React 替身 | `@testing-library/react` 的 `renderHook` 真实挂载 | 全部用例 |
| 夹具构造器 | `detailOf(fqn)` 补 `reexportedAs: []` | 全部用例 |
| 零时钟 | 不装配 fake timers | 全部用例 |

---

### packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src/lib/ipc-contract.test.ts

**粒度判定**：`Desktop.GeneratedBindings` 的 `entry = "none"`（模型显式声明，`resolvedEntry = { path: null, absence: "disabled", problem: null }`）⇒ **文件级（降级）**，`MUST NOT` 出模块级章节；`api = none` ⇒ 无契约面。建议补入口见 `## 不可测试项 4`。生成物 MUST NOT 手改；本相位只设计观察面，不把生成物读进待测功能取数面——条目取 `design.md` 修改文件表与 `desktop-ipc-type-bindings` delta 的「两处字段在导出产物在场」「重导出幂等」场景。

**测试面**：文件公开导出（`design.md` 修改文件表：`ArchiReexportAlias` 新类型 + `ArchiInterfaceAsset.reexportedAs` 字段，字段序在 `abstract` 之后）；既有导出零变化（`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零变化）。

#### 待测功能

- `ArchiReexportAlias`（生成类型，`bindings.ts`）: `export type ArchiReexportAlias = { name: string; element: string; alias: string }`
- `ArchiInterfaceAsset.reexportedAs`（生成类型字段）: `reexportedAs: ArchiReexportAlias[]`（声明序在 `abstract` 之后）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `bindings.ts` 含 `export type ArchiReexportAlias =` | 新增 | 读生成物文本：含 `export type ArchiReexportAlias =`，三字段 `name` / `element` / `alias` 均为 `string` | 新增 |
| `ArchiInterfaceAsset.reexportedAs`：`bindings.ts` 含 `reexportedAs: ArchiReexportAlias[]` | 新增 | 读生成物文本：`ArchiInterfaceAsset` 类型声明含 `reexportedAs: ArchiReexportAlias[]`（字段序在 `abstract` 之后）；既有九字段逐字不变 | 新增 |
| 类型与 zod 投影互相可赋值 | 新增 | `expectTypeOf<MutualAssignable<z.infer<typeof ArchiInterfaceAssetSchema>, ArchiInterfaceAsset>>().toEqualTypeOf<true>()`（字段必填 ⇒ 缺 `reexportedAs` 即不等价） | 新增 |
| 既有导出面零变化 | 回归 | `COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零变化（`commands` / `ipc` 键集断言复跑）；既有类型导出逐字不变；`bindings.ts` 零手改（生成标识头在场） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实生成物） | `readFileSync(resolve('src/types/generated/bindings.ts'))` 直读真实产物；类型面 `import type` 真类型 | 全部用例 |
| 无 IPC / 无渲染 / 无 fs 替身 | 本文件既有形态就是生成物文本 + 类型 / zod 断言，零 `invoke` mock | 全部用例 |
| 编译桩（回归锚） | `bindings.zod.check.ts` 零改动，随产物自动受检（`tsc --noEmit -p tsconfig.zod.json` 属执行门禁） | 回归 |

### packages/desktop/src/types/generated/bindings.zod.ts -> packages/desktop/src/lib/ipc-contract.test.ts

**粒度判定**：同属 `Desktop.GeneratedBindings`（`entry = "none"`、`api = none`）⇒ **文件级（降级）**；落点 `src/lib/ipc-contract.test.ts`（既有，改 + 新；`ipc-contract.test.ts` 位于 `Desktop` 的 `path` 内但观察面是生成物 `bindings.zod.ts`，与 `Desktop` 章不重复立章）。建议补入口见 `## 不可测试项 4`。

**测试面**：文件公开导出（生成 zod schema：`ArchiReexportAliasSchema` 具名 schema + `ArchiInterfaceAssetSchema.reexportedAs` 字段 schema，挂 `archi_module` 的 `resultSchemas` 可达链）；条目取 `design.md` 修改文件表与 delta 场景。

#### 待测功能

- `ArchiReexportAliasSchema`（生成具名 schema）: 三字段 `name` / `element` / `alias`（string）、`strictObject`；`z.infer` 与 `ArchiReexportAlias` 互相可赋值
- `ArchiInterfaceAssetSchema.reexportedAs`（生成字段 schema）: `ArchiReexportAliasSchema` 数组（必填、不省略）；`ArchiInterfaceAssetSchema.shape` 恰 10 键（`reexportedAs` 第 10 键，序在 `abstract` 之后）；挂 `archi_module` 的 `resultSchemas` 可达链

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ArchiInterfaceAssetSchema.shape` 键序 9 → 10 | 修改 | 既有 `Object.keys(ArchiInterfaceAssetSchema.shape)` 断言追加 `'reexportedAs'` 为第 10 键（序在 `'abstract'` 之后），文案「九键」随改「十键」 | 修改 |
| `interfaceAsset()` 夹具补 `reexportedAs: []` | 修改 | `interfaceAsset(overrides)` 补 `reexportedAs: []`（`z.infer` 面必填）；`ArchiInterfaceAssetSchema.parse(interfaceAsset())` 通过，既有 `categories` 断言面复跑 | 修改 |
| `ArchiInterfaceAssetSchema.reexportedAs`：字段 schema 正常 / 边界 | 新增 | `[]` 合法；多元素 `[{ name: 'validate', element: 'Backend.Core.Orchestration', alias: 'ask_validate' }]` 合法并可往返；缺 `reexportedAs` 键 / 非数组（`null` / 对象 / 串）/ 元素缺任一字段 / 元素多余字段 / 字段非 string ⇒ `safeParse` false | 新增 |
| `ArchiReexportAliasSchema` 具名 schema | 新增 | 生成物含 `ArchiReexportAliasSchema` 具名导出，`shape` 键恰 `name` / `element` / `alias`；`expectTypeOf<MutualAssignable<z.infer<typeof ArchiReexportAliasSchema>, ArchiReexportAlias>>()` 为 true | 新增 |
| `resultSchemas` 可达链含 `reexportedAs` schema | 新增 | `archi_module` / `archi_detail` 共用 DTO 的 `resultSchemas`（`ArchiModuleDetail` 可达链经 `assets.interface`）含 `reexportedAs` 字段 schema；既有 `三表 runtime 面：键集与 commands 逐一对应` 复跑（零新命令） | 新增 |
| 既有断言面回归 | 回归 | `describe('ArchiInterfaceAsset.categories')` 其余断言（空对象 / 六键分布 / 非数被拒 / 负数合法）与 `ipc-contract.test.ts` 既有 `命令调用面` / `resultSchemas` / `argsSchemas` 等全量复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实生成物 + zod） | `readFileSync(resolve('src/types/generated/bindings.zod.ts'))` 直读真实产物；`import { ArchiInterfaceAssetSchema, ArchiReexportAliasSchema } from '@/types/generated/bindings.zod'` 真实解析 | 全部用例 |
| 无 IPC / 无渲染 / 无 fs 替身 | 本文件既有形态就是生成物文本 + zod schema 断言，零 `invoke` mock | 全部用例 |
| 编译桩（回归锚） | `bindings.zod.check.ts` 零改动，随产物自动受检（`tsc --noEmit` 属执行门禁） | 回归 |

### packages/desktop/src/app.tsx -> packages/desktop/src/app.test.tsx

**粒度判定**：`Desktop`（`path = ./packages/desktop/src/`）**入口未声明**（`absence = undeclared`）⇒ **文件级（既有，回归适配）**；design 以模型归属补分组（**不在 proposal `### 涉及模块`**），本文件**零行为改动**，仅既有 `interfaceAsset()` 夹具补 `reexportedAs: []`（`ArchiInterfaceAsset` 返回标注 ⇒ TS2741）⇒ 回归适配章（只补夹具、零新断言）。`src/lib/ipc-contract.test.ts` 同属 `Desktop` 的 `path`，其断言随 `Desktop.GeneratedBindings` 两章登记，不重复立章。

**测试面**：公开面零变化 ⇒ 测试面取文件公开导出 `App`（回归口径）。

#### 待测功能

- `App`（`src/app.tsx`）: 路由入口（本批零改动；既有断言原样复跑，仅夹具补 `reexportedAs: []`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `interfaceAsset()` 夹具补 `reexportedAs: []` | 修改 | `interfaceAsset(): ArchiInterfaceAsset` 返回标注 ⇒ 补 `reexportedAs: []`；`archi_module` 应答十字段随动带出（`detailOf` / `moduleDetailOf` 面） | 修改 |
| `App` 既有用例全量回归 | 回归 | 既有断言零改复跑（路由与整页挂载），零新增断言 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有按命令名分发 | 全部用例 |
| 无子组件替身 | 路由树真实渲染 | 全部用例 |
| 夹具构造器 | `interfaceAsset()` 补 `reexportedAs: []` | 全部用例 |
| 零 fs | 本章零源码自证用例 | — |

### packages/desktop/src/views/changes/change-detail-view.tsx -> packages/desktop/src/views/changes/change-detail-view.test.tsx

**粒度判定**：`Desktop.Views.Changes`（`path = ./packages/desktop/src/views/changes/`）**入口未声明** ⇒ **文件级（既有，回归适配）**；design 以模型归属补分组（**不在 proposal `### 涉及模块`**），本文件**零行为改动**，仅既有 `interfaceAsset()` 夹具补 `reexportedAs: []`（TS2741）⇒ 回归适配章（只补夹具、零新断言）。

**测试面**：公开面零变化 ⇒ 测试面取文件公开导出 `ChangeDetailView`（回归口径）。

#### 待测功能

- `ChangeDetailView`（`src/views/changes/change-detail-view.tsx`）: 变更详情页（本批零改动；既有断言原样复跑，仅夹具补 `reexportedAs: []`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `interfaceAsset()` 夹具补 `reexportedAs: []` | 修改 | `interfaceAsset(): ArchiInterfaceAsset` 补 `reexportedAs: []`；`moduleDetailOf`（`:171` 引用）随之带出 | 修改 |
| `ChangeDetailView` 既有用例全量回归 | 回归 | 既有断言零改复跑（详情页页签与架构画布挂载），零新增断言 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| `@tauri-apps/api/core` 的 `invoke` | 沿用既有按命令名分发 | 全部用例 |
| 无子组件替身 | 整页真实渲染 | 全部用例 |
| 夹具构造器 | `interfaceAsset()` 补 `reexportedAs: []` | 全部用例 |
| 零 fs | 本章零源码自证用例 | — |


### Backend.Shell -> packages/desktop/src-tauri/src/lib_test.rs / packages/desktop/src-tauri/src/bindings/mod_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`bindings/mod_test.rs` 为模块内既有测试文件（`#[cfg(test)] mod mod_test;` 挂载于 `bindings/mod.rs`），**不另立文件级章节**。本章标题即本批测试文件清单的唯一表达（2 份既有测试：`lib_test.rs` 为入口同级回归锚；`bindings/mod_test.rs` 改：AC-8 四处既有断言随动）。**Q1 裁决 (A)**：`bindings/mod_test.rs` 是本模块唯一可改文件（从 `design.md`「禁止修改文件」的 `Backend.Shell` 行排除、以模型归属入变更清单——模块组 7），其余 49 个 `src-tauri/src/**` 文件仍逐字零改动。

**测试面**：接口定义 `Shell.schema.json` 不在盘（`api = declared` 历史缺失）⇒ **无有效契约**；`design.md` 公共函数 / API 与类型定义两表**零本组行**（公开面零变化、修改意图 `内部实现`）。本模块非「无测试变更」——AC-8 与 `desktop-ipc-type-bindings` 的「清单守卫同批随动」明确要求既有断言随 `ArchiInterfaceAsset` 新必填字段 `reexportedAs` 与新出线类型 `ArchiReexportAlias` 随动 ⇒ 测试面取 `design.md` 修改文件表 `bindings/mod_test.rs` 行（四处既有断言随动）+ `desktop-ipc-type-bindings` 的「清单守卫对拍」场景 + 文件公开导出（测试文件无生产导出）。**用例条件**取 `design.md`（AC-8 / 模块组 7 修改文件表 / Q1 裁决留痕）与 delta 场景；不 grep 源文件导出、不虚构条目。

#### 待测功能

- `DTO_TYPES 清单守卫`（`bindings/mod_test.rs`）: `DTO_TYPES` 按字典序在 `"ArchiModuleDetail"` 与 `"ArchiRelation"` 之间插入 `"ArchiReexportAlias"`（非尾部追加——首锚 `ActivePhase` / 尾锚 `FileCoverageView` 不动、既有条目零位移）
- `ARCHI_DTO_TYPES 清单守卫`（`bindings/mod_test.rs`）: `ARCHI_DTO_TYPES: [&str; 25]` → `[&str; 26]`，同位置插入 `"ArchiReexportAlias"`（既有 25 条零位移；`ArchiRelation → ArchiRelationDetail` 相邻断言不受插入影响）
- `dto类型清单零补录_条目数与首尾锚持衡`（`bindings/mod_test.rs`）: `DTO_TYPES.len()` 断言 `120` → `121` 并同改文案注释（首锚 / 尾锚与 `SessionToolInfo` / `NotificationPage` / `NodeMark` / `AppEnvironment` / `WriteProtectionFile` 在册断言不动）
- `archi三资产四类型逐名出线`（`bindings/mod_test.rs`）: `field_names(&interface)` 九键断言补 `"reexportedAs"` 为第 10 键（序在 `"abstract"` 之后）并同改「接口面九键」文案；`ArchiAssetSet` / `ArchiTopologyAsset` / `ArchiDocAsset` 键面断言与 `archi接口资产categories字段出线` 的相对位次断言（`reexports < categories < abstract`）不受影响
- `清单与产物三面自洽`（`bindings/mod_test.rs`，既有判据）: `for dto in DTO_TYPES` 逐名命中生成物 `bindings.ts` 与 `ARCHI_DTO_TYPES ⊆ DTO_TYPES` 的既有判据不变；`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 零变化；`lib_test.rs` 的壳层入口出口面与命令末项锚零改动

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `DTO_TYPES 清单守卫`：字典序插入 `ArchiReexportAlias` | 修改 | `DTO_TYPES` 含 `"ArchiReexportAlias"`，落在 `"ArchiModuleDetail"` 与 `"ArchiRelation"` 之间（字典序插入、非尾部追加）；`DTO_TYPES.first() == Some(&"ActivePhase")`、`DTO_TYPES.last() == Some(&"FileCoverageView")` 逐字不动 | 修改 |
| `ARCHI_DTO_TYPES 清单守卫`：定长 25 → 26 与同位置插入 | 修改 | `ARCHI_DTO_TYPES` 类型声明 `[&str; 26]`；`"ArchiReexportAlias"` 位于 `"ArchiModuleDetail"` 与 `"ArchiRelation"` 之间；既有 25 条逐条原位零位移；`for dto in ARCHI_DTO_TYPES` 的 `DTO_TYPES.contains(&dto)` 断言复跑；`生成物_关系详情类型紧随关系类型在册` 的 `ArchiRelation → ArchiRelationDetail` 相邻断言零改复跑 | 修改 |
| `dto类型清单零补录_条目数与首尾锚持衡` 长度断言 | 修改 | `DTO_TYPES.len()` 断言 `120` → `121`（文案注释同改）；首锚 / 尾锚与五条在册锚点（`SessionToolInfo` / `NotificationPage` / `NodeMark` / `AppEnvironment` / `WriteProtectionFile`）断言行逐字不动 | 修改 |
| `archi三资产四类型逐名出线`：interface 十键断言 | 修改 | `field_names(&interface)` 改十字：`path` / `present` / `bytes` / `ops` / `classes` / `types` / `reexports` / `categories` / `abstract` / `reexportedAs`（`reexportedAs` 序在 `abstract` 之后）；文案「接口面九键」→「接口面十键」；四类型（`ArchiAssetSet` / `ArchiTopologyAsset` / `ArchiInterfaceAsset` / `ArchiDocAsset`）仍在 `DTO_TYPES` / `ARCHI_DTO_TYPES` / 产物三面在册；`ArchiAssetSet` 三键 / `ArchiTopologyAsset` 四键 / `ArchiDocAsset` 五键断言逐字不动 | 修改 |
| `archi接口资产categories字段出线` 相对位次不动 | 回归 | 既有相对位次断言 `reexports < categories < abstract` 零改复跑（`reexportedAs` 尾随 `abstract` 之后，不改相对位次） | 回归 |
| `清单与产物三面自洽`：漏项失败面（反证） | 异常 | 漏写任一新条目：`DTO_TYPES` 漏 `"ArchiReexportAlias"` ⇒ `ARCHI_DTO_TYPES ⊆ DTO_TYPES` 与产物逐名命中面点名缺失；`ARCHI_DTO_TYPES` 漏之 ⇒ `[&str; 26]` 定长声明不成立；长度断言只作连带核对（语义判据是逐名命中） | 新增 |
| `清单与产物三面自洽`：产物逐名命中 + 零新命令 | 回归 | `dto_types清单不残留退役幽灵条目` 的 `for dto in DTO_TYPES` 与产物 `export type {dto} =` 逐名命中复跑（`ArchiReexportAlias` 在生成物命中 `export type ArchiReexportAlias =`）；`COMMAND_NAMES` / `COMMAND_WRAPPERS` / `ARCHI_COMMANDS` 三份清单零变化断言复跑 | 回归 |
| `Backend.Shell` 既有用例全量回归（`lib_test.rs` + `bindings/mod_test.rs`） | 回归 | `lib_test.rs` 的 `壳层入口出口面_五模块在位且all_commands末项为session_tool_surface` 零改复跑（`pub mod` 五项与命令末项锚不变）；`bindings/mod_test.rs` 其余既有断言零改复跑（含 `archi命令族在册且既有条目零位移` / 生成物一致性 / 清单守卫），零新增断言；其余 49 个 `src-tauri/src/**` 文件零 diff | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（真实生成物 `authoritative_snapshot()` + `include_str!` 源码自证） | `bindings/mod_test.rs` 沿用既有 `authoritative_snapshot()` 读真实 `bindings.ts` 产物与 `lock()` 互斥锁；`lib_test.rs` 用 `include_str!("lib.rs")` 自证出口面；零替身、零 fs 写 | 全部用例 |
| 无 IPC / 无渲染 / 无网络 / 无子进程 | 本模块本批只改测试断言（IPC 命令面零变化），不装配任何 `invoke` / 进程替身 | 全部用例 |
| 生成与编译门禁（非单测） | `bindings:export` 幂等与 `cargo check` / `tsc --noEmit` 属执行门禁（`## 不可测试项 9`）；本章只观察既有断言随动 | — |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/extract/rust.rs`（改：`Collected` 增 `modules` / `use_facts` / `boundary_symbols`；`walk_items(descend_inline)`；`walk_modules(module_path)`；`flatten_use_tree` 的 `Rename` 叶产 `UseFact`；`resolve_aliases`；边界命中改读 + parse 登记名字表） | AC-1 全部行为行（根 / 模块 entry / 内联 mod / `#[path]` / 目录 mod 五形态；三判定 visibility；别名链 / 路径归一 / 环；不可解静默；边界名字表；物化全 kind；内联双递归钉点 `2 → 1`）+ 三条源码锚随动（`syn::parse_file` 3 → 4；visibility 三值合计 17 → 实测；`file形参保持私有`）+ 契约面 `Visibility` / `ApiSymbol` / `ApiSymbolKind` / `ApiType` 回归行 | `design.md` C1 / DD1–DD5 / 修改文件表 `api/extract/rust.rs` 行 / `desktop-archi-api` ADDED「Rust 取数面的模块路径表与 reexport 别名物化」 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/schema.rs`（改：`verify_shape` 的 `properties.<k>.$ref` 分支加 op 指针判定 + 构造器名拒收；`shape_error` 与 `$ref` 错误文案扩三形态出路） | AC-3 全部行（op 指针放行 / fragment 非法逐形态 / 本地 `#/properties` / 前缀不逐字 / `$defs` 与值位拒收 / 构造器名别名拒收 / 三形态出路文案 / 既有闸零改动回归）+ 契约面 `ApiError` 回归行 | `design.md` C2 / DD7 / 修改文件表 `api/schema.rs` 行 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/contract.rs`（改：`OpReexport` 新增；`Contract.op_reexports` / `ContractOp.reexport`；`op_reexport_fragment` / `is_op_reexport` 单点；`from_schema` 的 `properties.$ref` 分流） | `op_reexport_fragment` / `is_op_reexport` / `from_schema` 分流 / 反查失败跳过 / 链式一跳 / `verify_companions` 排除 / 既有契约投影回归 + AC-2 正反 fixture + 契约面 `Contract` / `ContractOp` / `OpReexport` 行 | `design.md` C3 / DD6 / DD8 / 修改文件表 `api/contract.rs` 行 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/naming.rs`（改：`verify_companions` 的 declared 收集 `&& !is_op_reexport(property)`） | `verify_companions` 不把 op reexport 键当已声明类型名行 | `design.md` C3 / DD6 / 修改文件表 `api/naming.rs` 行 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/check.rs`（改：`cross_file_refs` 扩 `properties` 层外部 `$ref` 并带 op 指针标记；`ref_problem` 类别判（op 指针要求 Function）；`undeclared` 名字去重；`remedies` Rust 出路句追加） | AC-2 反证行 + 声明集含 op reexport 键行 + `apiRefMissing` 射程 / 类别非 Function / 五类拒收行 + `apiUndeclared` 去重行 + `remedies` 出路句行 + 判据零改动对拍行 + 契约面 `ArchiApiFinding` / `ArchiApiFindingKind` / `CheckInput` 回归行 | `design.md` C4 / DD13 / 修改文件表 `api/check.rs` 行 / `desktop-archi-api-check` delta |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs`（改：`module_refs` 目标来源加 `op_reexports.target_fqn`；新增 `reexport_aliases_of`） | `module_refs` 目标来源行 + `reexport_aliases_of` 三行（op 指针命中 / `$defs` 透传 / 非父链零命中与边界）+ 契约面 `ModuleRef` / `ApiSnapshot` 回归行 | `design.md` C5 / C6 / DD8 / DD10 / 修改文件表 `api/mod.rs` 行 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/rust.rs`（改：`render_scope` 的「函数类型别名」段按 `op.reexport` 分流） | Rust 渲染 reexport op 段 / 同 element 退化 / 查表缺席降级 + 两渲染器既有形态零随动（Rust 侧）+ 契约面 `EmitTarget` 回归行 | `design.md` C5 / DD9 / 修改文件表 `api/emit/rust.rs` 行 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/api/emit/ts.rs`（改：同段 TS 侧分流） | TS 渲染 reexport op 段 / 同 element 退化与 specifier 缺失降级 + 两渲染器既有形态零随动（TS 侧） | `design.md` C5 / DD9 / 修改文件表 `api/emit/ts.rs` 行 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs`（改：`ArchiApiFindingKind::ApiRefMissing` 文档句补射程句；词面 / 档位 / 桶 / `ALL: [Self; 11]` 不动） | `ApiRefMissing` 文档句同步行 + 判据词汇三方对拍行（`tests/vocabulary_test.rs` 复跑） | `design.md` AC-5 / 修改文件表 `drift/report.rs` 行 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/dto.rs`（改：新增 `ArchiReexportAlias`；`ArchiInterfaceAsset.reexported_as`；`interface_asset` 加别名入参 + `ops` 收集 `∨ is_op_reexport`；`module_detail` 调 `reexport_aliases_of`） | `dto::interface_asset` ops 扩面行 + `reexported_as` 入参与填充行 + 空数组四形态行 + `ArchiReexportAlias` 形状与线名行 + `module_detail` 全字段面行 + 契约面 `ArchiInterfaceAsset` / `ArchiReexportAlias` / `ArchiModuleDetail` 行 | `design.md` C6 / DD11 / 修改文件表 `dto.rs` 行 / AC-8 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（**生成物**：design 相位经 `archi_contract(action = "generate")` 再生——+`ArchiReexportAlias` / `OpReexport` 两 struct、`ArchiInterfaceAsset.reexported_as`、`Contract.op_reexports`、`ContractOp.reexport`、`ArchiApiFindingKind` 描述句；MUST NOT 手改） | 契约同源行（五处新增 / 修改条目与手写体同源）+ 契约面 165 条回归行 + crate 根出口面零随动行 | `design.md` 契约资产表 / DD8 / DD11 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md`（改：「三资产分工」段第 14 行同段续写两句 op reexport / 生成形态；体量重冻） | 知识两句在场行 + 体量四数重冻行 + 体量门限文案随动行 + 知识机械面零回退行 + 契约面 19 条回归行 | `design.md` C7 / DD12 / 修改文件表 `archi-knowledge.md` 行 / AC-7 |

> 说明：`design.md` 修改清单中的测试文件（`api/extract/rust_test.rs` / `archi_knowledge_test.rs` / `api-panel.test.tsx` / `bindings/mod_test.rs` 等）与零改动既有内部文件（`sdk/archi_tool.rs` / `sdk/mount.rs` / `surface-usage.ts` / `surface-items.ts` / `interface-snippet.ts` / `use-archi-module.ts` / `architecture-node.tsx` / `bindings.zod.check.ts` 等）不登记本表；`Backend.Shell` 本批**零内部生产文件改动**（唯一改动是测试文件 `bindings/mod_test.rs`，已列在 `### Backend.Shell` 章节右侧并由该章 `#### 用例` 直接承接）⇒ 本表零 `Backend.Shell` 行；`Desktop.Views.Architecture` 的四处改动 / 随动源文件均有直接文件级章节（文件级降级模块的每处源文件本身就是测试单元），不设「经入口间接覆盖」；`Desktop` / `Desktop.Views.Changes` 只改测试文件、无被测源文件改动；`api/naming.rs` 无独立 sidecar（其测试挂在 `api/contract_test.rs`），已按上述 `verify_companions` 行覆盖。

---

## 不可测试项

1. **`Desktop.Views.Architecture` 入口未声明 ⇒ 文件级降级（合法状态，建议补入口）**：`archi_detail Desktop.Views.Architecture` 的 `resolvedEntry = { path: null, absence: "undeclared", problem: "未声明 `entry`（设计阶段）…" }`。本相位按口径降级为源文件级章节 7 章（`lib/interface-detail.ts` / `components/dashboard/api-item-drawer.tsx` / `components/dashboard/api-panel.tsx` 三处改动源文件 + `architecture-panel.tsx` / `architecture-view.tsx` / `lib/surface-items.ts` / `hooks/use-archi-module.ts` 四份夹具随动测试）、**零模块级章节**，且 MUST NOT 自行补模型声明或按语言约定推定入口（`index.ts` 是目录导出面事实，不是模型 `entry`）。**建议**：在模型登记面为 `Desktop.Views.Architecture` 写显式 `entry`（或 `entry = "none"` 明说无入口），下一轮登记相位落；本轮只记不改。

2. **契约面缺口：`Desktop.Views.Architecture` 接口定义在盘但留白（`$defs {}` + `properties {}`），无有效契约**：`Desktop/Views/Architecture.schema.json` 436 B、零 op、零具名类型（`assets.interface.abstract = 「接口面留白（schema 在盘且无 op / 无类型）」）⇒ 测试面按口径退回 `design.md` 公共 API 与类型定义两表。两侧点名：**design 侧** 6 条 —— `interfaceItemDetail` / `resolveRefTarget` / `ApiItemDrawer` / `ApiPanel`（公共函数）+ `InterfaceItemDetail` / `ApiItemDrawerProps`（类型定义）；**契约侧** 0 条。缺口性质是**判定结论**（前端视图无跨元素契约面、历史留白；`design.md` 明写本相位维持留白、不写 schema），不是漏登记。后果：四条新 / 改符号的行为只能在文件级直接观察（`interface-detail.test.ts` / `api-panel.test.tsx`），契约面不提供回归锚；若将来把公共面升格进 schema，须同批写接口定义并重跑本相位。

3. **`Backend.Core.Archi` 的「接口面留白 / 模块内」公共函数（一致性核对通过，不静默降级）**：`design.md` 公共 API 表 7 行中，`extract_file` / `extract_crate` / `render`（Rust）/ `render`（TS）标「不适用（模块内）」、`validate_schema` 标「接口面留白 / 无可用契约（不在 schema `properties` 键面）」——共 5 行不在 `Archi.schema.json` 的 `properties` 键面（`properties` 45 键 = 9 op + 36 纯引用；`$defs` 156 项零增删，design 明写补键会搅动计数与既有判据读数、超出 AC）。它们的行为由「本次变更的模块内面」条目 + `$defs` 新增 / 修改条目（`Contract.op_reexports` / `ContractOp.reexport` / `OpReexport` / `ArchiInterfaceAsset.reexportedAs`）+ `api/extract/rust_test.rs` / `api/schema_test.rs` / `api/contract_test.rs` / `api/emit/{rust,ts}_test.rs` 的行为用例承载，**不虚报 op 条目**。

4. **`Desktop.GeneratedBindings` 的 `entry = "none"`（模型显式声明）⇒ 文件级降级（建议补入口）**：`resolvedEntry = { path: null, absence: "disabled", problem: null }` 是合法终态（零 `apiEntryMissing`），`api = none` ⇒ 无契约面；本相位按口径走文件级章节（`bindings.ts` / `bindings.zod.ts` → `src/lib/ipc-contract.test.ts`）、**零模块级章节**，且 MUST NOT 以「`entry = "none"` 即无测试」略去出线面（AC-8）。**建议**：若模型侧希望该模块可被模块级观察，可改写显式 `entry` / 升 `api`；本轮只记不改。另：`bindings.ts` / `bindings.zod.ts` 是生成物（MUST NOT 手改），`bindings:export` 幂等与 `tsc --noEmit -p tsconfig.zod.json` 通过属执行门禁（`bindings.zod.check.ts` 编译桩零改动只作回归锚），不在单元测试面。

5. **`Backend.Shell` 的唯一窄例外与其余 49 文件禁改面（Q1 已裁决 (A)，不再待决）**：`packages/desktop/src-tauri/src/bindings/mod_test.rs` 含 `DTO_TYPES` / `ARCHI_DTO_TYPES` 清单守卫（`DTO_TYPES.len()` 原 120、`ARCHI_DTO_TYPES: [&str; 25]`、`:2291` 九键断言）——AC-8 要求清单各 +1（`ArchiReexportAlias` 按字典序插入、非尾部追加）且 `:2291` 九键断言补 `"reexportedAs"` 第 10 键。**Q1 已裁决 (A)**：该文件从 `design.md`「禁止修改文件」的 `Backend.Shell` 行排除、以模型归属入变更清单（`### 模块 Backend.Shell`，模块组 7、修改意图 `内部实现`），是 AC-8 的**唯一窄例外**；`tasks.md` Step 9 的该步已转为无条件步骤；其断言设计已落 `### Backend.Shell` 模块级章节（`#### 待测功能` / `#### 用例`），实现相位按该步执行。`Backend.Shell` 的 `Shell.schema.json` 不在盘（`api = declared` 历史缺失）⇒ 接口面留白 / 无可用契约（本变更不补 schema）；其余 49 个 `src-tauri/src/**` 文件仍逐字零改动（零生产代码改动、IPC 命令面零变化、无测试单元）。

6. **`### 无归属` 与版本纪律（AC-9）**：`packages/desktop/package.json` 的 `version` `0.7.97` → `0.7.98`（`tauri.conf.json` 经 `"../package.json"` 跟随、`src-tauri/Cargo.toml` 的 `version = "0.1.0"` 行不随动）——仓库无「断言版本号」的测试约定，`package.json` 亦不落任何元素 `path` 覆盖 ⇒ 无单测路径；`openspec/changes/rust-reexport-alias-materialization/**` 的 proposal / design / tasks / specs 增量属规格文本与 change 资产 ⇒ 无单测；`.dev-team/architecture/models/Backend/Core/Archi.schema.json` 契约资产由 `Backend.Core.Archi` 章「契约同源行」读盘核对（不另立文件级章节）；`### 配置` 零运行期配置键改动（`.dev-team/architecture/config.json` 三条 `apiRelationMismatch` 豁免留档不动，MUST NOT 当本轮已解）。

7. **AC-5 的仓库读数与 D3 三条 warn 留痕**：本仓 `apiRelationMismatch` / `apiMissing` 读数不因本变更新增、D3 接受的三条 `apiUndeclared` warn（`Backend.Core.Archi` 的 `DiagnosticKind` 与 `Report`——两条同别名 `pub use … as Report` 去重后一条；`Backend.Core.Workflow` 的 `BootstrapProject`）在案留痕且不改架构模型 / 导出代码——均为 `archi_check` 事实读数与 change `reports/` 留痕（静态 / 执行门禁），不设单测；`apiUndeclared` 名字去重本身由 `api/check_test.rs` 的去重行作为测试面。

8. **AC-10 架构模型零改动 / 拓扑零改动**：`.dev-team/architecture/graph/model/*.toml` 逐字不动（零新元素 / 零新边 / 零 `kind` 改动）、`archi_check` 不新增 `errors` / `apiErrors` / `structuralErrors`、`artifacts` 三列全空——静态与 `archi_check` 读数（仓库无读真实模型文件的单测约定）；`tests/golden_test.rs` 的语料零漂移回归行只作间接确认。

9. **执行门禁（非单元测试）**：AC-4 的 `cargo check` 与 `tsc --noEmit` 通过、`bindings:export` 幂等与生成物零手改（`git diff` 复核）、`cargo check -p archi --all-targets`；以及 `cargo test --workspace` / `vp test` 全绿跑动——属静态检查与执行门禁跑道，不在本相位测试设计内复制命令串。

10. **`### 禁止修改文件`（零改动面）**：`Backend.Core.Orchestration`（30 文件，含 `ask_test.rs:434` 注释与 `orchestration/src/lib.rs` 样板注释）、`Backend.Infra.ArchiRuntime`（9 文件，写盘单点与漂移 runner 语义不变）、`Backend.Shell` 其余 49 文件（`src-tauri/src/**`，含 `lib.rs` / `lib_test.rs` / `bindings/{mod.rs,zod.rs,zod_test.rs}` 等——`bindings/mod_test.rs` 已按 Q1 裁决 (A) 排除出禁令、入 `Backend.Shell` 章，命令面零改动）逐字零 diff；`Orchestration.schema.json` / `ask.rs` / `finish.rs` 属第二轮「如实声明既有导出」——均为不修改面、无测试单元；AC-2 的反证 fixture 不依赖该 crate 的真实文件（用临时根 `extract_element` 真实抽取）。

11. **`Desktop` / `Desktop.Views.Changes` 的补分组与 `Backend.Shell` 的 Q1 裁决 (A) 例外（范围越界面）**：proposal `### 涉及模块` 只有 4 项，design 以模型归属补出 `Desktop` / `Desktop.Views.Changes` 两组（`design.md` 对齐说明：AC-8 的机械随动，不是新行为、不是新测试用例）⇒ 本相位只收录夹具适配的回归章节（`app.test.tsx` / `change-detail-view.test.tsx`，零新增断言），不扩成新测试面；两组内 `src/lib/ipc-contract.test.ts` 的 `ArchiReexportAliasSchema` / 键序新断言归 `Desktop.GeneratedBindings` 两章；`Backend.Shell` 以 **Q1 裁决 (A)** 立为 AC-8 唯一窄例外（模块组 7），只收录 `bindings/mod_test.rs` 的四处既有断言随动（清单各 +1 / 长度断言 / 十键断言与文案），不改 AC-8 口径、不扩范围、不补 `Shell.schema.json`。该收录是**设计意图对齐**，已按 `## 验收范围` AC-8 列的回归适配行与 `### Backend.Shell` 章逐条落位。

