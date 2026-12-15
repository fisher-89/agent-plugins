# 测试设计: archi-config-ignore-check-scope

> **输入**: 本目录 `proposal.md`（**v4 回溯修订**：D1–D9 全拍板（**D9 定稿「不迁移」**——本仓 `.dev-team/architecture/config.json` 零改动 + 4 个读本仓根 `resolve_test` 改读夹具根处置入 AC-7；保留 v3 的 `Backend.Shell` 窄例外 AC-9）、`### 涉及模块` 8 项 + `### 禁止修改模块` 1 项（`Desktop.Views.Changes`）、AC-1–AC-9）、`design.md`（**v4 回溯修订**：C1–C14（C13 改写为「夹具根改写 + 本仓配置零改动」）、DD1–DD19（DD18 / DD19）、契约面处置、变更清单七组有改动模块 + `### 无归属` + `### 禁止修改文件`、「公共函数 / API」与「类型定义」两表、数据模型 / 抑制生效点八处 / 匹配与留痕口径）、5 份 delta spec（`desktop-archi-drift` / `desktop-archi-agent` / `desktop-archi-canvas` / `desktop-archi-gate` / `workspace-layout-resolution`，各含 `## Module Contract` 与 `#### Scenario:`）。本稿为 **v4 回溯修订**：在 v2 契约对齐稿（`Archi.schema.json` **9 op / 39 `$defs` / 24 `properties` 键**，`Backend.Core.Archi` 测试面 = **接口定义全量 48 条**）基础上，同步 v4 的 D9 改判（`.dev-team/architecture/config.json` **零改动、不迁移**——保持无 `checks` 旧 pair 形态；新严格解析下读本仓根配置非法属预期残余）与 AC-7 的 4 个读本仓根 `resolve_test` **改读夹具根**（C13 / DD19：临时根承载本仓模型语料副本 + 写新形态 `config.json`，四条断言面逐条保留、换根不换断言、不删用例、MUST NOT 改本仓配置绕过），保留 v3 的 `Backend.Shell` 窄例外（AC-9，仅两份测试文件断言随动，新增模块级章节）、AC-7 点名的其余测试相位欠账（`tree_test` 旧夹具、`config_test` / `mod_test` / `report_test` / `lib_test` 源码自证与夹具、余 22 份金样 `version` 5 重录）。
> **范围**: 只设计单元测试范围、测试面、断言口径与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写覆盖率归因。
> **性质**: 看护配置形状换面（两键 + `ignore` 双形态 + `checks` 必填非空 21 值 + arity 匹配）＋ 判定抑制面扩展（八处生效点、留痕新五键）＋ 遗留两通道下线（`pathRules` / 行内豁免）＋ 报告版本 4 → 5。用例分四类：① **新增行为**（双形态校验、八处抑制点、`suppressed[]` 五键、元素级 / 契约 / 新通道豁免）；② **机械随动**（配置夹具补 `checks`、版本断言 4 → 5、绑定五键、前端 kind 清单、知识句改写与体量重冻、金样重录、4 个读本仓根 `resolve_test` 改读夹具根）；③ **零改动回归锚**（第 1 层声明即豁免、`ArchiDriftKind` / `ArchiApiFindingKind` 词表、`api::check` 零配置、状态推导序、`ArchiDriftSuppressedEntry` 之外报告字段）；④ **无测试变更**（`Backend.Core.Foundation`：零文件改动；`Backend.Core.Archi` 的测试文件随动归 ② 与 ③）；另有 **test-only 例外**（`Backend.Infra.ArchiRuntime` / `Backend.Shell` 的既有测试夹具与断言随动，按模块级补测、不适用「无测试变更」）。
> **测试框架与测区（实测）**:
> - 后端 Rust workspace（`crates/core/archi` / `crates/infra/archi` / `crates/infra/agent` / `src-tauri/src`）：crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块尾部 `#[cfg(test)] mod <名>_test;` 挂载（`crates/core/archi/src/lib.rs` 的 `drift` / `scan` 子模块同样以 `drift/mod.rs` / `scan/mod.rs` 挂 sidecar）；集成面落 `crates/core/archi/tests/*.rs`（`golden_test.rs` / `vocabulary_test.rs` / `perf.rs`）；断言一律 `assert!` / `assert_eq!` 带中文失败消息，中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行（`Backend.Shell` 的 `src/bindings/mod_test.rs` / `src/commands/change_flow/mod_test.rs` 沿同一约定）；`core/archi` 无 `tempfile` dev-dep，用 `std::env::temp_dir()` 自建 RAII `TempDir`，`infra/*` 用 `tempfile::TempDir`；源码形态（单点 / 零命中 / 零随动 / 字段面）的既有手法是 `include_str!` 自证（**先剔 `//` / `///` / `//!` 起首行再计数**）。
> - 前端 `packages/desktop/src`：`vite-plus`（`vp test`）——`describe` / `it` / `it.each` / `expect` / `vi`，`@testing-library/react` + jsdom，测试文件后缀 `*.test.ts(x)`；Tauri IPC（`@tauri-apps/api/core` 的 `invoke` / `Channel`）是**进程边界**替身（既有夹具 `invokeMock` 按命令名分发），内部模块（`drift-marks` / `architecture-panel` / `architecture-dashboard` / `architecture-node` / `relation-info` / `ipc` / `ipc-drift`）真实组合；`lib/ipc.test.ts` 的既有手法是 `generatedSource('src/types/generated/bindings.zod.ts')` + `zodLiteralsOf(source, '<Enum>')` 直读生成物文本；源码自证用 `readFileSync`（负向零命中 + 正则 / 属性值不变量，不数片段出现次数）。
> **契约资产核对（`design.md` 变更清单，模块模式）**:
> - `Backend.Core.Archi`：接口定义 `.dev-team/architecture/models/Backend/Core/Archi.schema.json` 在盘（52 696 B；`ops` **9 条** = `is_identifier` / `is_fqn` / `resolve` / `edge_facts` / `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` / `load_config`；`types` **39 条** = 既有 36 + `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry`；`properties` **24 键** = 9 op + 15 类型导出；categories enum 2 / object 37）；模块文档 `Archi.md` 在盘（25 839 B / 271 行）；生成物 `crates/core/archi/src/lib.i.rs` 已在 design 相位经 `archi_contract(generate)` 重生成（在盘；本相位不读其取数）。
> - `Backend.Infra.ArchiRuntime`：接口定义 `Backend/Infra/ArchiRuntime.schema.json` 在盘（1 909 B；op `file_stem` + 类型 `LocalArchiCheck`）；模块文档 `ArchiRuntime.md` 在盘（6 840 B / 85 行；旧语义段落已按 C12 改写）；本批 schema 零写入。
> - `Backend.Infra.AgentRuntime`：`AgentRuntime.schema.json` / `AgentRuntime.md` **不在盘**（`api.status = none`，既有 `schemaMissing` / `docMissing` 缺口）⇒ 无可用契约，登记 `## 不可测试项 1`。
> - `Desktop.Views.Architecture`：`Architecture.schema.json` 在盘且**留白**（`$defs {}` + `properties {}`，无 op / 无类型 ⇒ 无有效契约）；`Views/Architecture.md` 在盘（21 900 B / 246 行；旧语义段落已按 design C12 同批改写）。
> - `Desktop.GeneratedBindings`：`api = none`（生成物目录，无接口定义）；`entry = "none"`（`resolvedEntry.absence = disabled`）。
> - `Desktop`：`Desktop.schema.json` **不在盘**（`api.status = none`）；`entry` 未声明（`absence = undeclared`、`problem` 非空）。
> - `Backend.Shell`（AC-9 窄例外）：`Shell.schema.json` / `Shell.md` **不在盘**（`archi_detail` 的 `assets.interface.present = false`、`api.status = none`，既有 `schemaMissing` / `docMissing` 缺口）⇒ 无可用契约；入口已声明（`packages/desktop/src-tauri/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）；`design.md` 两表零本组行（AC-9 仅两份测试文件断言随动，无产品 API 变化）。
> - `Backend.Core.Foundation`：`Foundation.schema.json` 在盘（9 op、零具名类型），本批零写入。
> - `### 无归属`：4 份 `.dev-team` 契约资产——`Archi.schema.json` / `Archi.md` **本相位已落盘**（契约对齐：+op `load_config` / +3 `$defs` / `ArchiDriftKind` 描述位），`ArchiRuntime.md` / `Views/Architecture.md` 在盘、旧语义段落已按 design C12 同批改写（不设测试单元）；`.dev-team/architecture/config.json` 为本仓看护配置（非契约资产），按 **D9 v4 定稿「不迁移」零改动**（保持无 `checks` 旧 pair 形态；新严格解析下读本仓根配置非法属预期残余；既有 4 个读本仓根 `resolve_test` 改读夹具根——临时根承载本仓模型语料副本 `.dev-team/architecture/graph/model` + `models`，写新形态 `config.json` 两键 + 成对条目 `checks: ["unfulfilledDeclaration"]`，见 C13 / DD19）；`packages/desktop/package.json` 在盘。
> **一致性核对（契约面 ⇄ `design.md`，逐模块）**:
> - `Backend.Core.Archi`：接口定义可解析且非空（**9 op / 39 具名类型**）= **有效契约**，与 `design.md` **一致**——`load_config`（修改）↔ op `load_config`（params `root: string` / `known: array<string>`；`returns.outcome → $ref CheckConfig`；公开签名 `pub fn load_config(root: &str, known: &[String]) -> Result<CheckConfig, String>`）；`CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry`（修改）↔ `$defs` + `properties` 导出；`IgnoreAnchor`（撤回）两侧皆无；删除项 `PathRule` / `PathRules` / `ArchiSuppressVia` 接口定义侧无条目；`check` 标「—（签名 / 返回类型零变化，非契约 op，DD15）」，其八处抑制行为由三类型 + `load_config` 承载；接口定义本次新增 / 修改条目（op `load_config`、三 `$defs`、`ArchiDriftKind` 描述位）在 `design.md`「契约面处置」逐条有说明 ⇒ **一致性核对通过**。本模块测试面 = **接口定义全量 9 op / 39 具名类型 = 48 条**（含既有 8 op / 36 类型的回归口径条目：接口面描述所述行为，MUST NOT 当「回归锚」略过；用例条件另取 design C1–C5 / C13 / 数据模型 / DD（含 DD18 / DD19）/ spec scenarios，MUST NOT 只从接口定义复述）。
> - `Backend.Infra.ArchiRuntime`：接口定义（op `file_stem` + 类型 `LocalArchiCheck`）在盘；`design.md` 两表**零本组行**（公开面零变化）⇒ 两侧零差异，一致性核对通过。本批测试面取接口定义（回归锚 `file_stem` / `LocalArchiCheck`）+ design C11 / AC-7 的测试夹具随动面。
> - `Backend.Infra.AgentRuntime`：无可用契约（schema 不在盘）⇒ 测试面退回 `design.md`「公共函数 / API」表 `check_problems` 一行 + C9 / C10 的模块内面（`archi-knowledge.md`）；缺口见 `## 不可测试项 1`。
> - `Desktop.Views.Architecture`：接口面留白（空 schema）⇒ 无有效契约；测试面取 `design.md`「公共函数 / API」表 5 行（`driftMarks` / `ArchitecturePanel` / `ArchitectureDashboard` / `ArchitectureNode` / `RelationInfo`）+「类型定义」`RelationInfoProps`；入口未声明 ⇒ 文件级降级（见 `## 不可测试项 2`）。
> - `Desktop.GeneratedBindings` / `Desktop`：无契约面 ⇒ 文件级降级，测试面取 `design.md` C7 / C8 与修改文件表（生成物不进入待测功能的取数面，只作观察面）。
> - `Backend.Shell`：无可用契约（`Shell.schema.json` 不在盘）且 `design.md` 两表零本组行（无产品 API 变化）⇒ 待测功能仅留空章节框架；入口已声明 + AC-9 明确要求两份测试文件断言随动 ⇒ 按 test-only 例外设**模块级**章节，用例条件取 `design.md` C14 / AC-9 与 gate / drift delta（见 `## 不可测试项 3`）。
> - `Backend.Core.Foundation`：接口定义在盘（9 op）但本批零文件改动、`design.md` 两表零本组行 ⇒ 公开面零变化 ⇒ 无测试变更（三件套见 `## 不可测试项 4`）。
> **粒度判定（两个正交判据：入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi`（`kind = package`、修改意图 `新增行为`） | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | **有效契约且一致**（`Archi.schema.json` 9 op / 39 具名类型）⇒ 测试面 = 接口定义全量 48 条（9 op + 39 类型；新增 / 修改 4 条 = `load_config` / `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry`，其余 44 条为回归口径条目）；`check` 不入 op（DD15），八处抑制行为经三类型 + `load_config` 行覆盖 | **模块级（恰一个章节）** | 入口同级 `…/core/archi/src/lib_test.rs` + 既有 sidecar 与集成测试：`src/drift/{config,mod,report,fact}_test.rs`、`src/scan/mod_test.rs`、`src/api/{contract,paths}_test.rs`、`src/resolve_test.rs`（改：4 个读本仓根用例改读夹具根，C13 / DD19）、`src/relation_test.rs`、`src/trace_test.rs`、`src/tree_test.rs`、`tests/vocabulary_test.rs`、`tests/golden_test.rs` |
| `Backend.Infra.ArchiRuntime`（`kind = package`、修改意图 `内部实现`；proposal 变更范围「改（夹具）」+ AC-7 明确要求改测试夹具与版本断言） | `packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | 接口定义在盘（op `file_stem` + 类型 `LocalArchiCheck`）本批零写入且与 `design.md` 零差异 ⇒ 接口面为回归锚；本批测试面取 C11 / AC-7 的夹具与版本断言随动 + gate spec 的 `Err` 臂场景 ⇒ 按 test-only 例外设模块级章节（不适用「无测试变更」） | **模块级（恰一个章节）** | 入口同级 `…/infra/archi/src/lib_test.rs`（回归锚）+ `…/infra/archi/src/runner_test.rs`（夹具，改）+ `…/infra/archi/src/report_test.rs`（版本断言，改） |
| `Backend.Infra.AgentRuntime`（`kind = package`、修改意图 `修改行为`） | `packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | 无可用契约（`AgentRuntime.schema.json` 不在盘）⇒ `design.md` 公共 API 表 `check_problems` 一行 + C9 / C10 模块内面（`archi-knowledge.md`） | **模块级（恰一个章节）** | 入口同级 `…/infra/agent/src/lib_test.rs`（回归锚）+ `…/infra/agent/src/sdk/archi_drift_view_test.rs`（改）+ `…/infra/agent/src/archi_knowledge_test.rs`（改） |
| `Desktop.Views.Architecture`（`kind = module`、修改意图 `修改行为`） | **未声明**（`resolvedEntry.path = null`、`absence = undeclared`、`problem` 非空） | 接口面留白（空 schema）⇒ 无有效契约；`design.md` 公共 API 表 5 行 + `RelationInfoProps`；缺入口 ⇒ 被迫降级为**文件级**（记「建议补入口」，本相位 MUST NOT 补模型声明） | **文件级（降级）** | 5 个源文件各一文件级章节：`lib/drift-marks.ts` → `lib/drift-marks.test.ts`；`components/architecture-panel.tsx` → `components/architecture-panel.test.tsx`；`components/dashboard/architecture-dashboard.tsx` / `components/dashboard/architecture-node.tsx` → `components/architecture-panel.test.tsx`；`components/dashboard/relation-info.tsx` → `components/dashboard/relation-info.test.tsx` |
| `Desktop.GeneratedBindings`（`kind = module`、`entry = "none"`、`api = none`） | `resolvedEntry.absence = "disabled"`、`path = null` | 无契约面（`api = none`）⇒ 文件公开导出（design C7 / 修改文件表的生成出线面）；不读生成物取数 | **文件级（降级；`entry = "none"` 为模型显式声明，记「建议补入口」）** | `types/generated/bindings.ts` → `src/lib/ipc.test.ts`；`types/generated/bindings.zod.ts` → `src/lib/ipc.test.ts` |
| `Desktop`（`kind = package`、修改意图 `内部实现`；proposal 变更范围「改（测试面）」） | **未声明**（`resolvedEntry.path = null`、`absence = undeclared`、`problem` 非空） | 无契约面（`Desktop.schema.json` 不在盘）⇒ 文件公开导出（`ipc` 的 `resultSchemas.archiDrift` 运行期校验装配）+ `ARCHI_DRIFT_KINDS` 常量；记「建议补入口」 | **文件级（被迫降级）** | `packages/desktop/src/lib/ipc.ts` → `packages/desktop/src/lib/ipc.test.ts`（改） |
| `Backend.Shell`（`kind = module`、修改意图 `内部实现`；AC-9 窄例外仅两份测试文件断言随动） | `packages/desktop/src-tauri/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | 无有效契约（`Shell.schema.json` 不在盘，`api.status = none` 既有缺口）+ `design.md` 两表零本组行 ⇒ 空章节框架；AC-9 / C14 明确要求改两份既有测试文件断言 ⇒ 按 **test-only 例外**设模块级章节（不适用「无测试变更」） | **模块级（恰一个章节）** | 入口同级 `…/src-tauri/src/lib_test.rs`（回归锚）+ `…/src-tauri/src/bindings/mod_test.rs`（改）+ `…/src-tauri/src/commands/change_flow/mod_test.rs`（改） |
| `Backend.Core.Foundation`（`kind = package`、修改意图 `内部实现`；零文件改动） | `…/core/foundation/src/lib.rs`（`resolvedEntry.path` 有值、`problem = null`） | 接口定义在盘（9 op）本批零写入；`design.md` 两表零本组行 ⇒ 公开面零变化 | **无测试变更**（三件套见 `## 不可测试项 4`） | 无落点（零文件改动） |
| 其余分组（`### 无归属` / `### 禁止修改文件`） | — | 无 | **无测试单元**：版本行、4 份 `.dev-team` 契约资产、`.dev-team/architecture/config.json` 零改动（D9 v4 不迁移）与 `packages/desktop/package.json` 版本行为文件读数（`## 不可测试项 5`）；本 change 规格文稿无测试单元；`Desktop.Views.Changes` 属禁止修改面（零 diff），不设测试单元 | — |

> **测试面与落点的唯一表达**: 四个入口已声明模块（`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime` / `Backend.Infra.AgentRuntime` / `Backend.Shell`）**各恰一个**模块级章节，各章右侧首项均为入口同级 sidecar（`lib_test.rs`）；`Desktop.Views.Architecture`（入口未声明）、`Desktop.GeneratedBindings`（`entry = "none"`）、`Desktop`（入口未声明）三组**零模块级章节**，按文件级章节（左侧写源文件路径）登记。模块内文件（`drift/*.rs` / `scan/mod.rs` / `sdk/archi_drift_view.rs` / `archi-knowledge.md` / `src/bindings/mod_test.rs` / `src/commands/change_flow/mod_test.rs` / corpus 等）**MUST NOT** 另立文件级章节。
> **取数面边界**: 待测功能的派生源只到接口定义 / 模型入口读数与 `design.md` 两表（及文件公开导出）。`Backend.Core.Archi` 的待测功能 = 接口定义 `Archi.schema.json` 的 9 op 与 39 具名类型逐条；`check` 不入该接口面（DD15）。生成物（`lib.i.rs` / `bindings.ts` / `bindings.zod.ts` / `bindings.zod.check.ts`）**不进入**待测功能的取数面——`Desktop.GeneratedBindings` 的条目取 `design.md` C7 / 修改文件表现行设计，生成物只在**用例的观察面**上被读（`generatedSource` / `zodLiteralsOf`）；`api::check`、`scan::scan` 的源码零改动只作源码自证观察面。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 AC-1–AC-9；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **看护配置两键 + 双形态**：`CheckConfig` 恰两键（`ignore` / `exclude`）；`ignore` 条目两形态互斥（混写 / 缺 `to` / 缺 `from` 均 `Err`）；`checks` 必填非空（缺 / `[]` 均 `Err`）；未知检查项 `Err` 并列 21 合法值；形态 × checks 不匹配 `Err` 并列「本形态可用检查项」（单元素 10 值 / 成对 11 值）；`element` / `from` / `to` 须模型内 FQN；`reason` 必填非空白；`pathRules` 成未知键 `Err`；缺失即空配置（冷启动零豁免、零报错）；本仓 `.dev-team/architecture/config.json` **零改动**（保持无 `checks` 旧 pair 形态，D9 不迁移；新严格解析下读本仓根配置非法属预期残余，见风险表） | `Backend.Core.Archi`（模块级；`load_config` 严格性行 + 本仓 `config.json` 零改动行 + `resolve_test` 夹具根改写行）；`.dev-team/architecture/config.json`（`### 无归属`，零改动、无独立测试单元） |
| AC-2 | **按检查项屏蔽语义**：只有「锚点命中 ∧ `kind` ∈ `checks`」才抑制；未列检查项照常报出；八处抑制点全部生效（元素级 `noPath` / `apiWithoutPath` / `pathNotFound`；范围判据 `siblingOverlap` / `ancestorContainment` 从 `pathRules` 迁入；`undeclaredDependency` / `unfulfilledDeclaration` / `unusedDeclaration` 带 kind 过滤；`undeclaredApi` / `globImport` 新通道；契约 11 值在 `api::check` 装配后按锚点过滤，`api::check` 源码零 config 读取）；被抑条目不入 `errors` / `warnings` / `model.warnings` / `apiFindings`、逐条入 `suppressed`；过滤在 `derive_status` 前 ⇒ 被抑 error 档不进 `passed` / `status` | `Backend.Core.Archi`（模块级） |
| AC-3 | **内联与 `pathRules` 下线**：`INLINE_IGNORE_PREFIX` / `inline_ignore()` / `DependencyEdge.inline_ignore` / `ArchiSuppressVia` / `RawPathRules` / `RawPathRule` / `PathRules` / `PathRule` / `parse_path_rules` / `CheckConfig.path_rules` 全仓零命中；`// archi-ignore-next-line:` 形态无抑制效果（按普通注释处理）；`tests/vocabulary_test.rs` 的 `PathRule` / `PathRules` 可命名断言删除 | `Backend.Core.Archi`（模块级） |
| AC-4 | **报告形状与版本**：`REPORT_VERSION` = 5；`ArchiDriftSuppressedEntry` 恰五键 `kind` / `element` / `from` / `to` / `reason`（锚点恰一种形态：`element` 有值或 `from`+`to` 有值，另一形态字段为 null）；零 `via` / `file` / `line`；`config-suppressed` case 改新形态；`inline-suppressed` case 从 `DRIFT_CASES` 摘除并删目录与金样；余 22 份金样 `version` 4 → 5 全量重录（`DESKTOP_GOLDEN_REWRITE=1`） | `Backend.Core.Archi`（模块级）；`Backend.Infra.ArchiRuntime`（模块级，`report_test.rs` 版本断言随动） |
| AC-5 | **绑定与前端呈现**：`bindings:export` 再生成 `bindings.ts` / `bindings.zod.ts`（`ArchiSuppressVia` 消失、新五键出线），生成物零手改；`drift-marks` 只看成对锚点条目置 `exempt`（不按 `kind` 过滤），单元素条目跳过不崩；`relation-info` 空态③ 显示 `kind` 清单 + `reason`；`architecture-panel` / `dashboard` / `node` 联合类型退役；前端单测与 `src/lib/ipc.test.ts` 随动 | `Desktop.GeneratedBindings`（`packages/desktop/src/types/generated/bindings.ts` / `bindings.zod.ts` → `packages/desktop/src/lib/ipc.test.ts`）；`Desktop.Views.Architecture`（`packages/desktop/src/views/architecture/lib/drift-marks.ts`、`components/architecture-panel.tsx`、`components/dashboard/architecture-dashboard.tsx` / `components/dashboard/architecture-node.tsx` / `components/dashboard/relation-info.tsx`）；`Desktop`（`packages/desktop/src/lib/ipc.ts` → `packages/desktop/src/lib/ipc.test.ts`） |
| AC-6 | **Agent 面与知识体量**：`archi_check` 响应 `suppressed` 每条新五键、零 `via` / `file` / `line`；`archi_drift_view` 范围过滤用 `from` / `to` / `element`；`archi-knowledge.md` 工具面 `config.json` 句含两键 + `checks` 必填 + 两形态 + `reason` 必填，`pathRules` 在知识全文零残留；`archi_knowledge_test.rs` 两键 + `checks` 必填断言在场、`pathRules` 逐键断言删；骨架与全文四数按新实测同批重冻（两处精确 `assert_eq!` + 两门限） | `Backend.Infra.AgentRuntime`（模块级） |
| AC-7 | **语料与门禁回归**：`runner_test.rs` 夹具改新形态 `ignore` 条目（`checks: ["ancestorContainment"]`）；**本仓 `.dev-team/architecture/config.json` 不迁移、零改动**——既有 4 个读本仓根配置的 `resolve_test`（`resolve单文件归属一步到位` / `resolve目录区域crates_core八元素一祖先` / `resolve目录区域components部分跨界` / `resolve模型规模三计数对拍语料`；均经 `slice(&repo_root(), …)` → `resolve` → `load_config(本仓根)`）在新严格解析下读缺 `checks` 的旧 pair 条目会 `Err` ⇒ 测试相位将它们**改读夹具根**：临时根承载本仓模型语料副本（`.dev-team/architecture/graph/model` + `models`）并在该根写新形态 `config.json`（两键；成对条目带 `checks: ["unfulfilledDeclaration"]`），四条断言面逐条保留（换根不换断言、不删用例），MUST NOT 用改本仓配置绕过；既有测试夹具 / 源码自证与金样随动（`tree_test` 旧夹具、`config_test` / `mod_test` / `report_test` / `lib_test` 的源码自证与夹具、余 22 份金样 `version` 5 重录）归测试相位执行；`cargo test --workspace` 全绿；前端 `vp test` 全绿；`bindings:export` 后 diff 仅预期变化（`ArchiSuppressVia` 消失 / 新字段 / 必填面），逐项复核 | `Backend.Core.Archi`（模块级；含 `resolve_test` 夹具根改写行）；`Backend.Infra.ArchiRuntime`（模块级）；`Backend.Infra.AgentRuntime`（模块级）；`Backend.Shell`（模块级）；`Desktop.Views.Architecture`（`packages/desktop/src/views/architecture/lib/drift-marks.ts` / `components/architecture-panel.tsx` / `components/dashboard/architecture-dashboard.tsx` / `components/dashboard/architecture-node.tsx` / `components/dashboard/relation-info.tsx`，文件级）；`Desktop`（`packages/desktop/src/lib/ipc.ts`，文件级）；`Desktop.GeneratedBindings`（`packages/desktop/src/types/generated/bindings.ts` / `bindings.zod.ts`，文件级） |
| AC-8 | **版本交付（归档时执行）**：`packages/desktop/package.json` `version` patch +1（0.7.86 → 0.7.87）；`src-tauri/tauri.conf.json` 经 `../package.json` 自动跟随；`src-tauri/Cargo.toml` 版本不随动 | `packages/desktop/package.json`（`### 无归属`；无单测路径，见 `## 不可测试项 5`） |
| AC-9 | **`Backend.Shell` 窄例外（Q-1 裁决）**：仅两处测试文件改动：`src/bindings/mod_test.rs` 删 `"ArchiSuppressVia"` 两处名单项并改计数（`DTO_TYPES` 121 → 120、`ARCHI_DRIFT_DTO_TYPES` `[&str; 12]` → `[&str; 11]`）、`src/commands/change_flow/mod_test.rs` 两处 `report["version"] == 4` 断言 → 5；`Backend.Shell` 其余文件（`commands/**` 除 `change_flow/mod_test.rs`、`bindings/**` 除 `mod_test.rs`、`lib.rs` 等）零 diff；`all_commands!` 注册表与命令面零变化 | `Backend.Shell`（模块级；`packages/desktop/src-tauri/src/bindings/mod_test.rs` / `packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs`） |

---

## 单元测试

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/config_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/fact_test.rs / packages/desktop/src-tauri/crates/core/archi/src/scan/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/contract_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs / packages/desktop/src-tauri/crates/core/archi/src/resolve_test.rs / packages/desktop/src-tauri/crates/core/archi/src/relation_test.rs / packages/desktop/src-tauri/crates/core/archi/src/trace_test.rs / packages/desktop/src-tauri/crates/core/archi/src/tree_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`drift/config.rs` / `drift/mod.rs` / `drift/report.rs` / `scan/mod.rs` / `lib.rs` / `relation.rs` / `resolve.rs` / `tree.rs` / `lib.i.rs` 与 corpus 都是模块内文件，**不另立文件级章节**。本章标题即本批测试文件清单的唯一表达（14 份：1 份入口同级 `lib_test.rs`（改，C5 调用点自证随动）+ 9 份改动 sidecar / 集成测试（`drift/{config,mod,report,fact}_test.rs`、`scan/mod_test.rs`、`resolve_test.rs`（改：4 个读本仓根用例改读夹具根，C13 / DD19）、`tree_test.rs`、`tests/vocabulary_test.rs`、`tests/golden_test.rs`）+ 4 份既有契约回归 sidecar（`api/{contract,paths}_test.rs`、`relation_test.rs`、`trace_test.rs`）；全部为既有文件）。

**测试面**：`Archi.schema.json` 在盘、可解析且非空（**9 op / 39 具名类型** = 48 条；`properties` 24 键 = 9 op + 15 类型导出）= **有效契约**，与 `design.md` 一致性核对通过（`load_config` ↔ op `load_config`；`CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` ↔ `$defs` + 导出；`check` 标「—（签名 / 返回类型零变化，非契约 op，DD15）」）。按过程 4b 测试面取 `archi_detail` 返回的接口面：**9 个操作与 39 个具名类型（2 enum + 37 object）逐个映射为 `#### 待测功能` 条目（9 + 39 = 48 条）**，每条在 `#### 用例` 至少一行——既有的 8 op / 36 类型同样是待测功能条目（回归口径：其接口面描述所述行为，MUST NOT 当回归锚略过）。`check` 的八处抑制点行为经 `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` 与 `load_config` 行覆盖，不另立待测功能条目。**用例条件**取 `design.md`（C1–C5 / C13、DD1–DD8、DD11–DD19、数据模型「看护配置」「报告线格式」「抑制生效点」「匹配与留痕口径」）与 `desktop-archi-drift` delta 的判据条与 `#### Scenario:`；新增 / 修改 4 条的用例条件取 design 现行设计（接口定义只作条目派生与接口面描述），MUST NOT 只从接口定义复述。AC-7 点名的测试相位欠账（4 个读本仓根 `resolve_test` 改读夹具根（C13 / DD19）、`tree_test` 旧夹具、`config_test` / `mod_test` / `report_test` / `lib_test` 源码自证与夹具、余 22 份金样 `version` 5 重录）在本章用例表中登记为测试条件；本仓 `.dev-team/architecture/config.json` 按 D9 v4 **零改动**（不迁移）在本章用例表登记为文件面 / 预期残余读数。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/drift/config_test.rs`（改） | `load_config` 全部校验行（空配置 / 两键 / 双形态 / 互斥补全 / checks 必填非空 / reason / FQN & glob / 未知项 / arity / 词表单点 / 规范化 / 校验顺序 / root & known 入参与调用点随动，含 C5 夹具 helper `load(root: &Path)` 按新签名随动）+ `CheckConfig` / `IgnoreRule` 形状行 + `pathRules` 三件套零命中行 |
| `src/drift/mod_test.rs`（改） | `check` 八处抑制点全部行（元素级三值 / 范围判据 / undeclaredDependency / unfulfilledDeclaration / unusedDeclaration / undeclaredApi / globImport / 契约 11 值）+ 只免列出行 + 去重与 reason 首条 + 派生前过滤 + 死豁免 + 声明即豁免 + 内联下线 + 五键形状行 + `version, 4` 9 处 → 5 与 `IgnoreRule` 扁平字面量随动 |
| `src/drift/report_test.rs`（改） | `REPORT_VERSION` 5 行 + `ArchiDriftSuppressedEntry` 五键往返行 + `ArchiDriftKind` 回归行 + `ArchiSuppressVia` 删除行 |
| `src/scan/mod_test.rs`（改） | 内联豁免 8 个既有用例删除 / 边摘要元组去 `inline_ignore` 行 + 内联前缀零命中行 |
| `src/drift/fact_test.rs`（改） | 边夹具删 `inline_ignore: None`（编译闭合 + 既有断言复跑，不新增用例） |
| `tests/vocabulary_test.rs`（改） | `PathRule` / `PathRules` 可命名断言删除行 + 词表 21 值 / 两 `ALL` 零改动行 |
| `tests/golden_test.rs`（改） | 语料 `config-suppressed` / `inline-suppressed` 摘除 / 22 份金样重录行 + `DRIFT_CASES` 20 项与两处 version 5 断言 |
| `src/lib_test.rs`（改：C5 源码自证调用点随动） | crate 根出口面与删除名零命中行 + `api::check` 零配置源码自证行（调用点断言随 `for finding in crate::api::check(crate::api::ApiCheckInput {` 新形态）+ 契约见证行 |
| `src/api/contract_test.rs`（既有） | `is_identifier` 回归行 |
| `src/api/paths_test.rs`（既有） | `is_fqn` 回归行 |
| `src/resolve_test.rs`（改：C13 / DD19） | 4 个读本仓根用例（`resolve单文件归属一步到位` / `resolve目录区域crates_core八元素一祖先` / `resolve目录区域components部分跨界` / `resolve模型规模三计数对拍语料`）改读夹具根（临时根承载本仓模型语料副本 + 新形态 `config.json`；四条断言面逐条保留、换根不换断言、不删用例）+ `resolve` 与 `Resolve*` / `Region*` 类型回归行 + `load_config` 调用点随动行为 |
| `src/relation_test.rs`（既有） | `edge_facts` 与 `Pair*` 类型回归行 + `load_config` 调用点随动行为（TempDir 夹具，不读本仓根配置） |
| `src/trace_test.rs`（既有） | `trace_expand` / `trace_path` / `trace_subtree` / `trace_edge` 与 `Trace*` / `Expand*` / `Path*` / `Subtree*` / `Edge*` 类型回归行 |
| `src/tree_test.rs`（改） | 旧夹具 `豁免键不参与文件树` 的 `ignore` 条目补 `"checks": ["undeclaredDependency"]`（pair 合法形态，TempDir 夹具）+ `file_tree` 对带 `ignore` 键的配置不 `Err`（AC-7） |

#### 待测功能

**契约面 · 操作（`Archi.schema.json` 的 9 个 `x-function` 键，按 schema 序）**

- `is_identifier()`: ASCII 标识符判据（`[A-Za-z_][A-Za-z0-9_]*`）——`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用这一条实现；入参 `token: string`，返回 boolean
- `is_fqn()`: 元素 FQN 的形态判据——非空、不含路径分隔符与盘符前缀、无空段；FQN 兼作契约资产文件名（叶段）与分层目录段，是落盘路径派生的唯一前置；入参 `fqn: string`，返回 boolean
- `resolve()`: 坐标切片——文件 / 目录 / 元素 FQN → 归属、区域四类、三资产在盘、缺口六类、资产落点、一跳邻居；空模型合法（全归 `null` 并进 `gaps.unowned`）、三组坐标全空拒绝、超上限一律截断并以 `coverage.truncated` 留痕（`root` + `ResolveInput` → `ResolveReport`）
- `edge_facts()`: 元素对边事实——模型声明（可空）+ 代码实际用到的名字 + 两桶求差 + 命中点 + 取样面大小；未声明的元素对同样是有效查询对象、起点元素不存在才拒绝（`root, from, to` → `PairFacts`）
- `trace_expand()`: 多跳邻域（1..3 跳）——节点 BFS 层序、同层按 FQN 序、边按端点序（同输入逐字节相同）；超节点 / 边上限即截断并以 `truncated` 留痕、计数位仍是真值（`root` + `ExpandRequest` → `ExpandReport`）
- `trace_path()`: 最短依赖链——找不到链回 `found = false` 的报告而不是错误；多解只取一条确定性链、不承诺唯一；起点或终点不存在才拒绝（`root` + `PathRequest` → `PathReport`）
- `trace_subtree()`: 子树聚合——内部 / 入向 / 出向三类边一次算清（`counts` 为真值、清单受上限约束）；层级容器影响面的唯一形态；根元素不存在即拒绝（`root` + `SubtreeRequest` → `SubtreeReport`）
- `trace_edge()`: 元素对边事实的拓扑投影——与 `edge_facts` 同一份对账、以元素对为入口；声明缺席回 `declared = null`（不是错误）；起点元素不存在才拒绝（`root` + `EdgeRequest` → `EdgeReport`）
- `load_config()`: 看护配置唯一读面——读 `<archi_dir>/config.json` 并校验：文件缺失即空配置（零豁免、零报错）；`ignore` 条目按两级锚点二选一（`element` 或 `from` + `to`，混写与残缺一律拒绝）、`checks` 必填非空（21 值封闭词表，形态 × 检查项 arity 必须匹配；未知值并列全部合法值）、`reason` 必填非空白、锚点须为模型内元素 FQN（`known` 给出全集）；旧第三键 `pathRules` 与一切未知键一律拒绝；任一条非法即整份拒绝（文案点名第 N 条）（`root: string` / `known: array<string>` → `CheckConfig`）

**契约面 · 具名类型（`Archi.schema.json` 的 39 个 `$defs`，按 schema 序；2 enum + 37 object，无纯 `$ref`）**

- `ResolveInput`: 坐标查询的入参（`files` / `dirs` / `elements` / `includeFiles`；三组坐标至少给一组）
- `ResolveReport`: 一份坐标切片（`model` / `coverage` / `matches` / `elements` / `assetFiles` / `gaps` / `region`，键恒在场）
- `ResolveModel`: 模型规模事实（`elements` / `withPath` / `relations`）
- `ResolveCoverage`: 本次输入的覆盖读数（`files` 为输入真值，`owned` / `unowned` / `excluded` / `elements` / `truncated`）
- `ResolveMatch`: 单文件归属事实（`file` / `element` / `via` / `matched` / `exists` / `source` / `excluded` / `containsElements`；`element = null` 即无主）
- `ResolveElement`: 单元素的结构与资产事实（`fqn` / `kind` / `summary` / `modelFile` / `modelLine` / `path` / `entry` / `children` / `descendants` / `assets` / `gaps` / `neighbors` / `files`）
- `ResolveEntry`: 入口三态的出线形态（`path` / `absence` / `problem`；三字段互斥，最多一者非空）
- `ResolveAssets`: 三份资产的在盘事实（`applicable` / `doc` / `schema` / `generated`；`applicable = false` 时三段恒「无路径、不在盘」）
- `ResolveAsset`: 单份资产的派生路径与在盘事实（`path` / `present`；`path = null` 即不适用）
- `ResolveAssetFiles`: 资产落点四类分组（`model` / `doc` / `schema` / `generated`）
- `ResolveAssetFile`: 单条资产落点（`element` / `path` / `present`）
- `ResolveGaps`: 缺口六类事实数组（`unowned` / `paths` / `entries` / `docs` / `schemas` / `generated`）
- `ResolveNeighbors`: 一跳邻居（`dependsOn` / `dependedBy` / `truncated`；每侧超上限即截断并置位）
- `ResolveNeighbor`: 邻居对端（`target` / `description`，出入同形）
- `ResolveRegion`: 区域四类（`query` / `equal` / `inside` / `partial` / `containing` / `truncated`；`containing` 永不进 `matches`）
- `RegionEntry`: 区域内的元素（`fqn` / `paths` / `children`）
- `RegionPartial`: 跨区域边界的元素（`fqn` / `insidePaths` / `outsidePaths`；两清单合计为该元素全部 `path` 条目）
- `ExpandRequest`: 多跳邻域查询的入参（`element` / `direction` / `depth`）
- `PathRequest`: 最短依赖链查询的入参（`from` / `to` / `direction`）
- `SubtreeRequest`: 子树聚合查询的入参（`element`）
- `EdgeRequest`: 元素对边事实查询的入参（`from` / `to`；未声明元素对同样可查）
- `TraceNode`: 拓扑节点（`fqn` / `kind` / `summary` / `path` / `distance`）
- `TopologyEdge`: 拓扑边（`from` / `to` / `description` / `apis` / `types`）
- `FrontierNode`: 收敛点（`fqn` / `out` / `in`）
- `TraceCounts`: 计数位（`nodes` / `edges` / `frontier`；与三数组长度对拍、被截断时仍是真值）
- `ExpandReport`: 多跳邻域报告（`root` / `direction` / `depth` / `nodes` / `edges` / `frontier` / `counts` / `truncated`；同输入逐字节相同）
- `PathReport`: 最短依赖链报告（`from` / `to` / `direction` / `found` / `nodes` / `edges` / `counts`）
- `SubtreeEdges`: 子树三类边清单（`internal` / `incoming` / `outgoing`；每类受上限约束）
- `SubtreeCounts`: 子树三类边计数（`internal` / `incoming` / `outgoing`；唯一可用于影响面大小的读数）
- `SubtreeReport`: 子树聚合报告（`element` / `nodes` / `edges` / `counts` / `truncated`）
- `EdgeReport`: 元素对边事实报告（`from` / `to` / `declared` / `used` / `usedNotDeclared` / `declaredNotUsed` / `nameBlind` / `occurrences` / `scannedFiles`）
- `TraceOccurrence`: 一条命中点（`file` / `line` / `specifier` / `typeOnly`）
- `PairFacts`: 元素对的事实面（`declared` / `used` / `usedNotDeclared` / `declaredNotUsed` / `nameBlind` / `occurrences` / `scannedFiles`；与 `edge_facts` 同一份对账）
- `PairDeclared`: 一条关系的模型声明面（`description` / `apis` / `types` / `modelFile` / `modelLine`）
- `TraceDirection`: 拓扑遍历方向三值封闭（`in` / `out` / `both`；`trace_path` 只收 `in` / `out`）
- `ArchiDriftKind`: 架构漂移判据词表十值封闭（线格式 camelCase；`siblingOverlap` / `ancestorContainment` 是范围不变式，可按 `ignore` 成对条目的 `checks` 按元素对屏蔽报告）；新增置末、既有值位置不变
- `CheckConfig`: 架构域看护配置（两键封闭：`ignore` / `exclude`；删 `path_rules`；文件缺失即空配置；`Default` 手写空配置；契约 `$defs` 生成，wire 面 `Serialize` / `Deserialize` / `specta::Type`；`exclude` 追加于七条默认约定之后）
- `IgnoreRule`: 校验后的一条看护豁免——扁平五字段 `{ element: Option<String>, from: Option<String>, to: Option<String>, checks: Vec<String>, reason: String }`；两级锚点恰一种形态（单元素 `element` 或成对 `from` + `to`，另一形态字段为 `null`，由 `load_config` 校验保证）；`checks` 必填非空（21 值封闭词表且须与锚点 arity 匹配，存词表规范词、重复项保留原序）；`reason` 必填非空白
- `ArchiDriftSuppressedEntry`: 被抑制的违例条目——五键 `{ kind: String, element: Option<String>, from: Option<String>, to: Option<String>, reason: String }`；`kind` 为 21 值词表线格式词（开放值集 `String`）；锚点恰一种形态（单元素 `element` 有值、成对 `from` + `to` 有值，另一形态为 `null`）；零 `via` / `file` / `line`；契约 `$defs` 生成（`drift::report` 再导出）

> `check(input: CheckInput<'_>) -> Result<Report, CheckError>` 不入契约 op（DD15：签名与返回类型零变化）；其八处抑制点行为由 `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` 与 `load_config` 的用例行承载。

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `load_config` 空配置 | 正向 | `<archi_dir>/config.json` 不存在 ⇒ `Ok(CheckConfig)`：`ignore = []`、`exclude = []`（与 `Default` 等价），零报错、零 warning；`<archi_dir>` 路径经 `foundation::layout::archi_config_path` 唯一合法定位 | 修改 |
| `load_config` 两键封闭与未知键 | 异常 | 两键 `{ignore, exclude}` 合法；写旧第三键 `{"pathRules": {"disabled": []}}` ⇒ `Err`（serde 未知字段，外层「架构域配置解析失败（{path}）」包装）；拼错键 `{"ignores": [...]}` ⇒ 同样 `Err`；`CheckConfig` 字段面恰两键（源码形状锚：无 `path_rules` / 无 `RawPathRules` / `RawPathRule` / `parse_path_rules`） | 修改 |
| `load_config` 双形态正路径 | 正向 | 单元素条目 `{ "element": "App.Ghost", "checks": ["noPath", "apiWithoutPath"], "reason": "存量" }` ⇒ `Ok`，`IgnoreRule { element: Some("App.Ghost"), from: None, to: None, checks: ["noPath", "apiWithoutPath"], reason: "存量" }`，checks 原序保留；成对条目 `{ "from": "App.Billing", "to": "App.Auth", "checks": ["undeclaredDependency", "unfulfilledDeclaration"], "reason": "迁移期" }` ⇒ `Ok`，`IgnoreRule { element: None, from: Some("App.Billing"), to: Some("App.Auth"), ... }`（扁平五字段两形态） | 修改 |
| `load_config` root & known 入参与调用点随动 | 边界 | 契约签名 `pub fn load_config(root: &str, known: &[String]) -> Result<CheckConfig, String>`：入口 `Path::new(root)`；`known` 以切片成员比对（`known.contains(&s)`）；空 `known` 切片 + 空 `ignore` ⇒ `Ok`、含锚点则 FQN `Err`；调用点（`drift/mod.rs` / `relation.rs` / `resolve.rs` / `tree.rs`）经 `root.to_str()` 转 `&str`、非 UTF-8 工作区根路径回既有「工作区根路径不是合法 UTF-8」`CheckError::Config`（`lib.rs` 根出口含 `load_config`）；`config_test.rs` 夹具 helper `load(root: &Path)` 改按新签名调 `load_config(root.to_str().expect("UTF-8"), &known())`（`known()` 返回 `Vec<String>`） | 修改 |
| `load_config` 锚点形态互斥 / 补全 | 异常 | 混写 `{element, from, to, checks, reason}` 或 `{element, from, checks, reason}` ⇒ `Err`（混写）；仅 `from` 缺 `to` ⇒ `Err`（缺 `to`）；仅 `to` 缺 `from` ⇒ `Err`（缺 `from`）；`element` / `from` / `to` 三者皆无 ⇒ `Err`（缺锚点，提示写 `element` 或 `from` + `to`）；四例检查不执行、不落报告 | 新增 |
| `load_config` checks 必填与非空 | 异常 | 缺 `checks`（旧 pair 条目 `{from, to, reason}`）⇒ `Err`（缺 `checks`：必填且非空，缺省不是「全免」）；`checks: []` ⇒ `Err`（`checks` 不得为空）；`checks: null` ⇒ `Err`（等同缺）；三例均不产出报告 | 新增 |
| `load_config` reason 必填非空白 | 异常 | 缺 `reason` ⇒ `Err`；`reason: ""` / `"   "` / `"\t\n"` ⇒ `Err`（沿用「豁免必须带理由」句式）；超长非空白 `reason`（>1000 chars）⇒ `Ok` 且原文保留；含 `\n` / emoji 的非空白 `reason` ⇒ `Ok` | 修改 |
| `load_config` 锚点 FQN 与 glob 拒绝 | 异常 | `element = "App.Ghost"`（`known` 外）⇒ `Err`；`from` 或 `to` 任一不在 `known` ⇒ `Err`（沿用「不是模型内元素 FQN」句式）；`element = "src/legacy/**"` 与 `{from: "src/legacy/**", to: "App.Auth", checks: ["undeclaredDependency"]}` ⇒ `Err`（glob 形态被拒）；`element = ""` / 含 `\n` / emoji 的非 FQN ⇒ `Err` | 修改 |
| `load_config` 未知检查项 | 异常 | `checks: ["siblingOverlapp"]` ⇒ `Err` 且文案并列**全部 21 个合法值**（漂移 `ALL` 序 + 契约 `ALL` 序，`" / "` 联接）；`checks: [""]` ⇒ 同样按未知项 `Err`；`checks: ["undeclared_dependency"]`（线格式不符）⇒ 未知项 `Err` | 新增 |
| `load_config` arity 不匹配 | 异常 | 单元素条目 `checks: ["undeclaredDependency"]` ⇒ `Err` 并列「本形态可用检查项」（单元素 10 值）；成对条目 `checks: ["noPath"]` ⇒ `Err` 并列成对 11 值；混合列表（一项合法一项不匹配）⇒ 仍 `Err` 且不静默保留合法项 | 新增 |
| `load_config` 21 值词表单点与 arity 分表 | 边界 | 词表 = `ArchiDriftKind::ALL`（10）+ `ArchiApiFindingKind::ALL`（11）= 21、无重名、顺序固定不去重；`allowed_checks(Element)` 恰 10 值（`pathNotFound` / `noPath` / `apiWithoutPath` + 契约 7 值）、`allowed_checks(Pair)` 恰 11 值（含 `apiShadowing` / `apiNestedCrossCrate` / `apiRefMissing` / `apiRelationMismatch`）；`DiagnosticKind` 值（如 `duplicatePath` / `orphanHierarchy` / `dependsOnAncestor`）作 checks ⇒ 未知项 `Err`；`drift_arity` / `api_arity` 为穷尽 match（新增枚举变体即编译期红） | 新增 |
| `load_config` checks 规范化与重复项 | 边界 | `checks: [" undeclaredDependency "]`（前后空白）⇒ 命中并存词表规范词 `"undeclaredDependency"`；重复项 `["noPath", "noPath"]` 不报错、保留原序（成员判定按存在性、语义幂等）；超长重复列表（同一项重复多次）同样 `Ok` | 新增 |
| `load_config` 校验顺序与第 N 条定位 | 边界 | 第 2 条条目同时缺 `checks` 与 `reason` ⇒ `Err` 文案点名第 2 条，且按固定序先报 `checks`（顺序：锚点形态 → checks 缺 / 空 → reason → FQN 存在性 → checks 逐项未知值 / arity）；第 1 条合法、第 3 条 FQN 不存在 ⇒ 文案点名第 3 条 | 新增 |
| `CheckConfig` / `IgnoreRule` 形状 | 修改 | `CheckConfig` 两字段（`ignore: Vec<IgnoreRule>` / `exclude: Vec<String>`）、删 `path_rules`、手写 `impl Default` 即空配置 `{ ignore: [], exclude: [] }`；`IgnoreRule` 扁平五字段（`element` / `from` / `to` 均 `Option<String>`、`checks: Vec<String>`、`reason: String`）——两形态互斥由 `load_config` 校验保证（内存态无第二套枚举、`IgnoreAnchor` 零命中）；两型由契约 `$defs` 生成（`drift::config` 再导出 `crate::{CheckConfig, IgnoreRule}`），wire 面 `Serialize` / `Deserialize` / `specta::Type` | 修改 |
| `pathRules` 三件套删除零命中 | 异常 | `RawPathRules` / `RawPathRule` / `PathRules` / `PathRule` / `parse_path_rules` / `CheckConfig.path_rules` 在产品源码与测试源码零命中（`vocabulary_test.rs` 的「`范围开关类型可从config模块命名`」整测删除、根面零再导出名单收缩为 `EntryAbsence`）；配置文本含 `pathRules` ⇒ `Err` | 修改 |
| `check` 元素级新挂点（`noPath` / `apiWithoutPath`） | 正向 | 元素 `App.Ghost`（`module`、`api = declared`、`path` 空）本产 `noPath` + `apiWithoutPath` 两条 `model.warnings`；配置 `{element: "App.Ghost", checks: ["apiWithoutPath"], reason: "存量"}` ⇒ `model.warnings` 只剩 `noPath`；`suppressed[]` 含 `{kind: "apiWithoutPath", element: "App.Ghost", from: null, to: null, reason: "存量"}`；`passed` / `status` 不受影响 | 新增 |
| `check` 元素级 `pathNotFound` 挂点与去重 | 正向 | 元素 `path` 指向不存在目录 / 文件，本产 `pathNotFound`（`model.warnings` + `warnings`）；单元素条目 `checks: ["pathNotFound"]` ⇒ 两桶均无该条、`suppressed[]` 一条五键；同一元素多条缺失 `path` 只留一条 `suppressed`（DD5 去重）；`pathNotFound` 的查表在元素级一次判定即覆盖该元素全部缺 path 条目 | 新增 |
| `check` 单元素只认 `element` | 边界 | 配置单元素条目 `{element: "App.Billing", checks: ["pathNotFound"]}`：另一元素的 `pathNotFound` 照常报出；不做任一侧模糊匹配（`element` 不等于 `from` / `to` 侧的相邻元素时绝不命中成对检查）；`element` 命中而元素级条目未列出的 kind 照常报出 | 新增 |
| `check` 范围判据成对屏蔽（`siblingOverlap` / `ancestorContainment`） | 正向 | 同父 `X = ["./src/aa/"]`、`Y = ["./src/aa/bb/"]`（模型声明序 X 在左）本产 `siblingOverlap`；配置 `{from: "X", to: "Y", checks: ["siblingOverlap"], reason}` ⇒ 零 `siblingOverlap`、`suppressed[]` 一条 `{kind: "siblingOverlap", element: null, from: "X", to: "Y", reason}`；`ancestorContainment`（`from` = 子 `Q`、`to` = 最近持 `path` 祖先 `P`）同表；归属结果与 `matched[]` 逐字相同（屏蔽只关报告）；`path_range_entries` 去 `rules` 形参、删 `closed`、恒算两判据 | 修改 |
| `check` 范围判据只免列出的 kind 与写反不命中 | 边界 | 同元素对 `siblingOverlap` 被列 ⇒ 该对 `ancestorContainment` 或其它检查项照常报出；成对条目写反（`from` = 右、`to` = 左）⇒ 不命中、`siblingOverlap` 照常进 `warnings[]`（D8 精确匹配）；`checks` 未列 `siblingOverlap` ⇒ 两判据均照常 warn | 新增 |
| `check` `undeclaredDependency` 带 kind 过滤 | 正向 | 代码存在 `A → B` 未声明 import，本产 `warnings[]` `undeclaredDependency`；配置 `{from: A, to: B, checks: ["undeclaredDependency"], reason}` ⇒ 入 `suppressed[]`（五键）、`warnings[]` 零该条；配置 `checks: ["unfulfilledDeclaration"]`（不含该 kind）⇒ `undeclaredDependency` 照常报出；第 3 层内联分支已删（`edge.inline_ignore` 不再存在） | 修改 |
| `check` `unfulfilledDeclaration` 带 kind 过滤（两档） | 正向 | 模型声明 `A → B`、代码零该 import 本产 `unfulfilledDeclaration`（有代码 ⇒ `errors[]`；无代码 / 不可判 / 依赖事实取不到 ⇒ `warnings[]`）；成对条目 `checks: ["unfulfilledDeclaration"]` ⇒ 对应桶零条目、`suppressed[]` 一条五键；被抑的 error 档不进 `passed` / `status` | 修改 |
| `check` `unusedDeclaration` 带 kind 过滤 | 正向 | 关系写 `apis` / `types`、名字在扫描事实未出现本产 `unusedDeclaration`；成对条目 `checks: ["unusedDeclaration"]` ⇒ 抑制并留痕；未列该 kind ⇒ 照常进原桶 | 修改 |
| `check` `undeclaredApi` 新通道 | 新增 | 关系写 `apis = ["A"]`、代码对该元素对只用 `B`（本产 `warnings[]` `undeclaredApi`，旧豁免不吃）；成对条目 `checks: ["undeclaredApi"]` ⇒ `suppressed[]` 一条 `{kind: "undeclaredApi", element: null, from, to, reason}`、`warnings[]` 零该条；`apis` 与 `types` 两清单同时产出该 kind ⇒ 共用一条留痕（DD5） | 新增 |
| `check` `globImport` 新通道 | 新增 | 代码存在 glob import（本产 `warnings[]` `globImport`）；成对条目 `checks: ["globImport"]` ⇒ 抑制并留痕；未列该 kind ⇒ 照常报出 | 新增 |
| `check` 只免列出的检查项（核心新能力） | 正向 | 关系 `App.Billing -> App.Auth` 写 `apis = ["A"]`，代码只用 `B`（`undeclaredApi`）且 `A` 未出现（`unusedDeclaration`）；成对条目 `checks: ["undeclaredApi"]` ⇒ `undeclaredApi` 进 `suppressed[]`，`unusedDeclaration` 照常进 `errors[]`、`status = errors`、`passed = false` | 新增 |
| `check` 契约 7 个单元素值按 `finding.element` | 正向 | `apiFindings` 本含同元素 `docMissing`（warn）与 `apiMissing`（error）；单元素条目 `{element: "X", checks: ["apiMissing"], reason}` ⇒ `apiFindings` 只剩 `docMissing`、`suppressed[]` 含 `{kind: "apiMissing", element: "X", from: null, to: null, reason}`、`passed = true`、`status = warnings`；单元素 7 值（`apiEntryMissing` / `apiMissing` / `apiUndeclared` / `apiUnexpected` / `apiConstructorDeclared` / `docMissing` / `schemaMissing`）锚点只认 `finding.element`（`target` 为 null 或元素内符号名 / 名字清单不参与匹配） | 新增 |
| `check` 契约 4 个成对值按 `(finding.element, finding.target)` | 正向 | `apiRefMissing`（`element` = 引用方、`target` = 目标 FQN，error 档）配成对条目 `{from: "A", to: "B", checks: ["apiRefMissing"], reason}` ⇒ `apiFindings` 零该条、`suppressed[]` 含 `{kind: "apiRefMissing", element: null, from: "A", to: "B", reason}`、error 档不进 `passed`；`apiShadowing` / `apiNestedCrossCrate`（`element` = 父、`target` = 子）与 `apiRelationMismatch`（`element` = `relation.from`、`target` = `relation.to`）同映射 | 新增 |
| `check` `api::check` 零配置 | 边界 | **源码自证**：`api/check.rs` 与 `api` 模块零 `CheckConfig` / `load_config` / `ignore` 读取（剔注释后零命中）；`api::check` 签名与调用零改动；契约 11 值过滤「先元素锚点后成对锚点」两次查表至多命中其一（配置校验已拒 arity 不匹配）；过滤发生在 `drift::check` 装配 `api_findings` 之后、`derive_status` 之前 | 新增 |
| `check` 过滤在 `derive_status` 之前 | 边界 | 被抑 `errors[]`（`unfulfilledDeclaration` 或 error 档 `apiFindings`）⇒ `passed = true` 且 `status` 不含 `errors`；被抑 warn 档且无其它违例 ⇒ `status = clean`；`status == errors ⟺ passed == false` 不变量保持；`suppressed[]` 条目不参与 `passed` / `status` 推导 | 新增 |
| `check` 留痕去重与 reason 首条（DD5） | 边界 | 同 `(kind, element, from, to)` 多条产出（`pathNotFound` 多 `path`、`undeclaredApi` 两清单、同锚点多条契约判据）⇒ `suppressed[]` 恰一条；同锚点同 kind 的重复规则命中取首条 `reason`；不同 kind 各自一条 | 新增 |
| `check` 死豁免不报 | 边界 | 配置了 `checks` 但该检查零违例 ⇒ `suppressed[]` 零条、零报错（N4 现状口径逐字不变） | 回归 |
| `check` 声明即豁免（第 1 层）仍优先 | 回归 | 模型有声明 `A -> B` 且代码有 import ⇒ 无 `undeclaredDependency`、无 `suppressed` 条目；补声明后原有未声明依赖消除（不是加豁免）；第 1 层 > 第 2 层豁免层序不变 | 回归 |
| `check` 内联豁免下线 | 异常 | `import` 上一行写 `// archi-ignore-next-line: 迁移期临时直连，见 ADR-0007`，该 import 构成未声明依赖 ⇒ 照常进 `warnings[]`（`kind = undeclaredDependency`）、`suppressed[]` 零条目；`INLINE_IGNORE_PREFIX` / `inline_ignore` / `DependencyEdge.inline_ignore` / `ArchiSuppressVia` 在产品源码与测试源码零命中；`scan/mod_test.rs` 内联用例删除、边摘要元组无 `inline_ignore` 字段 | 修改 |
| `suppressed[]` 五键形状与 null 恒在场 | 边界 | 单元素条目 `{kind, element, from: null, to: null, reason}`；成对条目 `{kind, element: null, from, to, reason}`；JSON 序列化键集恰五键（`Option` 不 `skip_serializing_if`，null 照出）；零 `via` / `file` / `line` 键；`ArchiDriftSuppressedEntry` 由契约 `$defs` 生成（`drift::report` 只 `pub use crate::ArchiDriftSuppressedEntry;`，手写 struct 删除），保留 `serde` / `specta::Type` 派生 | 修改 |
| `REPORT_VERSION` 5 与报告版本断言 | 修改 | `REPORT_VERSION = 5`（源码自证 `pub(crate) const REPORT_VERSION: u32 = 5;`）；`report_test.rs` 的 `version: 4` 夹具与全部版本断言 4 → 5；`mod_test.rs` 的 `version, 4` 断言 9 处 → 5；`golden_test.rs` 两处 version 断言 5；版本 doc 写 `version = 5` 兼容说明 | 修改 |
| `ArchiDriftSuppressedEntry` 往返与删除面 | 修改 | `report_test.rs` 构造 / 往返换五键（单元素与成对两形态各一）；删 `ArchiSuppressVia` 往返用例与 import；`ArchiSuppressVia` 在 crate / bindings / 前端零命中（本文件侧为 crate 源码与报告 JSON） | 修改 |
| `ArchiDriftKind` / `ArchiApiFindingKind` 词汇零改动 | 回归 | `ArchiDriftKind::ALL` 十值（含 `apiWithoutPath` / `globImport`）与 `ArchiApiFindingKind::ALL` 十一值逐字不变；`checks` 21 值 = 两组 `ALL` 之并、无重名（21 = 10 + 11）；`DiagnosticKind` 11 值不进词表；`drift_fix_scope` 十行与 `api_fix_scope` 十一行零改动；`ArchiDriftKind` 接口面描述已按契约对齐改写（去 `pathRules` 措辞、改按 `ignore` 成对条目 `checks` 按元素对屏蔽报告），类型本体重生成前后逐字不变；`vocabulary_test.rs` 的 `PathRule` / `PathRules` 可命名断言删除后剩余词汇断言全绿 | 回归 |
| 语料 `config-suppressed` 新形态 | 修改 | `tests/corpus/drift/config-suppressed/config.json` 的 `ignore[0]` 补 `"checks": ["undeclaredDependency"]`（其余字段不变）；`expected/config-suppressed.full.json` 的 `suppressed[]` 一条 `{kind: "undeclaredDependency", element: null, from: "App.Billing", to: "App.Auth", reason}`、`version` 5、`warnings[]` 仍 `[]`（语义逐字等价） | 修改 |
| 语料 `inline-suppressed` 摘除 | 修改 | `DRIFT_CASES` 摘除 `inline-suppressed` 行（登记 case 21 → 20；计数断言与注释随动）；`tests/corpus/drift/inline-suppressed/` 整目录与 `expected/inline-suppressed.full.json` 删除；「新增 case 未登记 / 登记了但目录不存在」红线仍成立 | 修改 |
| 22 份金样重录面 | 修改 | `tests/corpus/drift/expected/*.json` 余 22 份 `version` 4 → 5；除 `config-suppressed.full.json` 的 `suppressed[]` 新五键外零其它字段漂移（`errors` / `warnings` / `apiFindings` / `model` / `scan` / `status` 逐字不变）；重录经 `DESKTOP_GOLDEN_REWRITE=1` 显式留痕；`golden_test.rs` 的 `config-suppressed` 行随新金样 | 修改 |
| `fact_test.rs` / `mod_test.rs` 夹具随动 | 修改 | 边夹具删 `inline_ignore: None`（`fact_test.rs` / `mod_test.rs`）；`mod_test.rs` 删 `open_rules` / `closed` helper 与 pathRules 三组用例、内联豁免用例组、`ArchiSuppressVia` import；`suppressed.via` 断言换五键；配置豁免夹具补 `checks` 且 `IgnoreRule` 字面量换扁平五字段（`element` / `from` / `to`）；`version, 4` 断言 9 处 → 5 | 修改 |
| 根出口面与 `api::check` 零改动 | 回归 | `lib.rs` 的 `pub use drift::config::{load_config, CheckConfig, IgnoreRule};`（`load_config` 根出口 + 契约见证 `const _: LoadConfig = super::load_config;`）；`ArchiSuppressVia` 不在 crate 根 / `drift::report` 出口；其余 `pub` 面（`api::check` / `drift_severity` / `severity` / `drift_fix_scope` / `api_fix_scope` / `resolve` / `trace_*` / `edge_facts`）签名与行为零改动（既有断言复跑） | 回归 |
| `lib_test.rs` 源码自证调用点随动（C5 / AC-7） | 修改 | `lib_test.rs` 的源码自证 `api_check零配置读取` 调用点断言按 `drift::check` 过滤后的源码形态更新（`for finding in crate::api::check(crate::api::ApiCheckInput {`）；`api/check.rs` 与 `api` 模块仍零 `CheckConfig` / `load_config` / `ignore` 读取（剔注释后零命中）；`lib.rs` 根出口含 `load_config`（契约见证）；`ArchiSuppressVia` 在 crate 根 / `drift::report` 出口零命中 | 修改 |
| `tree_test.rs` 旧夹具随动（C5 / AC-7） | 修改 | `src/tree_test.rs` 的旧夹具 `豁免键不参与文件树` 的 `ignore` 条目补 `"checks": ["undeclaredDependency"]`（pair 合法形态，`from` / `to` / `reason` 不动；TempDir 夹具，不读本仓根配置）；`load_config` 返回 `Ok`（缺 `checks` 的旧夹具在新校验下即 `Err`）；`file_tree` 对带 `ignore` 键的配置仍不 `Err`，且 `豁免键不参与文件树` 断言保持 Green（ignore 键不参与文件树归属） | 修改 |
| `resolve_test` 4 个读本仓根用例改读夹具根（C13 / DD19 · AC-7） | 修改 | 夹具根形态（DD19 定稿）：私有 helper（如 `corpus_root(tag) -> TempDir`）建临时根——① 递归复制 `<repo_root()>/.dev-team/architecture/graph/model/**` → `archi_graph_model_dir(temp.root())`（本仓模型语料副本：55 元素 / 49 带 `path` / 145 关系）；② 递归复制 `<repo_root()>/.dev-team/architecture/models/**` → `archi_models_dir(temp.root())`（三资产语料副本，`resolve` 的资产在盘事实与读本仓根时同形）；③ 经既有 `TempDir::write_config` 写新形态 `config.json`（**两键**：`exclude: ["openspec/**"]` + `ignore` 成对条目 `{from: "Desktop.Views.Changes.Agent", to: "Desktop.Components.Ui", checks: ["unfulfilledDeclaration"], reason: "该元素对仅测试文件引用（本仓测试文件跨元素引用不产生违例），非架构依赖"}`）。四条用例**换根不换断言、不删用例**：`resolve单文件归属一步到位`（夹具根另建 `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs` 使 `exists = true`；无主候选 `packages/desktop/scripts/new-feature.ts` 不建、`exists = false`；`contains_elements = 2` 等断言逐字不变）；`resolve目录区域crates_core八元素一祖先`（`inside` 8 个 `Backend.Core.*` / `containing = Backend`）；`resolve目录区域components部分跨界`（`inside` 15 / `partial = Desktop.Shell`（2 内 3 外）/ `containing = Desktop`）；`resolve模型规模三计数对拍语料`（55 / 49 / 145 + 合成 `gaps_dir` 的 5 / 4 / 2）。夹具根下 `load_config(夹具根, known)` 返回 `Ok`、`assert_repo_corpus(&root)` 照常成立；MUST NOT 改本仓配置绕过；「本仓根在新解析下 `Err` 点名缺 `checks`」对账断言可选、不设为必需（AC-7 括注 / DD19） | 修改 |
| 本仓 `.dev-team/architecture/config.json` 零改动（D9 v4 · AC-1 / AC-7） | 边界 | ① 文件面零改动：`git diff -- .dev-team/architecture/config.json` 为空、`git status --porcelain` 无该文件；保持无 `checks` 旧 pair 形态（`ignore` 一条 `{from: "Desktop.Views.Changes.Agent", to: "Desktop.Components.Ui", reason}` + `exclude: ["openspec/**"]`）——不补 `checks`、不删条目、不改模型边；② 新严格解析下读本仓根配置 `load_config(本仓根, known)` 返回 `Err` 点名缺 `checks`（必填且非空）属**预期残余**（环境约束：变更内门禁旧版解析器读含 `checks` 新形态会 `unknown field checks` 解析失败；本仓 `archi_check` 暂不可用属预期，不固化为恒真断言）；③ 迁移延后另办的等价语义留档：届时补 `checks: ["unfulfilledDeclaration"]` ⇒ `suppressed` 恰一条、`status = warnings` 不翻 `errors`（不在本 change 执行；反证：补 `["undeclaredDependency"]` 或删条目 / 删模型边 ⇒ 该边报 error 档、`status` 翻 `errors`） | 修改 |
| `is_identifier()` | 回归 | 接口面描述所述行为复跑：`[A-Za-z_][A-Za-z0-9_]*` 全串匹配；`"abc"` / `"_x1"` true，`""` / `"1a"` / `"a-b"` / 非 ASCII false；`properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用同一条实现（既有 `api/contract_test.rs` 断言复跑） | 回归 |
| `is_fqn()` | 回归 | 非空、不含路径分隔符与盘符前缀、无空段；`"App.Core.Archi"` true；`""` / `".App"` / `"App..X"` / `"a/b"` / `"C:App"` false；FQN 落盘路径派生前置（既有 `api/paths_test.rs` 断言复跑） | 回归 |
| `resolve()` | 回归 | 三组坐标（`files` / `dirs` / `elements`）归属与 `matched` / `via`；空模型合法（全部 `element = null` 进 `gaps.unowned`）；三组坐标全空拒绝；`includeFiles` 才读元素 `path` 下源文件清单；超上限截断以 `coverage.truncated` 留痕；区域四类（`containing` 永不进 `matches`）；本批 `load_config` 调用点改 `&str` 后行为逐字不变（既有 `resolve_test.rs` 复跑；其中 4 个读本仓根用例按 C13 / DD19 改读夹具根，四条断言面逐条保留） | 回归 |
| `edge_facts()` | 回归 | `declared` 可空 + `used` + `usedNotDeclared` / `declaredNotUsed` 两桶 + `occurrences` + `scannedFiles`（0 是有效信号）；未声明元素对可查；起点元素不存在拒绝；与 `trace_edge` 同一份对账（既有 `relation_test.rs` 复跑） | 回归 |
| `trace_expand()` | 回归 | depth 1..3（0 / 4 拒绝）；节点 BFS 层序 / 同层 FQN 序 / 边端点序确定性（同输入逐字节相同）；超上限截断留痕且 `counts` 真值（既有 `trace_test.rs` 复跑） | 回归 |
| `trace_path()` | 回归 | 有链返回确定性单链 `found = true`；无链 `found = false` 是合法报告非错误；起点 / 终点不存在拒绝；`direction` 只收 `in` / `out`（`both` 拒绝）（既有 `trace_test.rs` 复跑） | 回归 |
| `trace_subtree()` | 回归 | 节点 = 自身 + 严格 FQN 前缀后代（FQN 序）；`counts` 为三类边真值、清单受上限约束；根元素不存在拒绝（既有 `trace_test.rs` 复跑） | 回归 |
| `trace_edge()` | 回归 | 以元素对为入口的拓扑投影；`declared = null` 缺席不是错误；起点元素不存在拒绝；与 `edge_facts` 同一份对账（既有 `trace_test.rs` 复跑） | 回归 |
| `ResolveInput` | 回归 | 四字段 `files` / `dirs` / `elements` / `includeFiles`；三组坐标至少给一组（全空由调用方与领域层各自拒）；线面键名与可空面与 `$defs` 一致（既有断言复跑） | 回归 |
| `ResolveReport` | 回归 | 七键恒在场（`model` / `coverage` / `matches` / `elements` / `assetFiles` / `gaps` / `region`），空输入下各数组为空而非缺键（既有断言复跑） | 回归 |
| `ResolveModel` | 回归 | `elements` / `withPath` / `relations` 三计数与模型规模真值一致（既有断言复跑） | 回归 |
| `ResolveCoverage` | 回归 | `files` 为输入真值，`owned` / `unowned` / `excluded` / `elements` 按输入计算；超上限仅截断出线数组、计数位不受影响（`truncated` 留痕）（既有断言复跑） | 回归 |
| `ResolveMatch` | 回归 | 单文件归属：`element = null` 即无主（不是错误）；`file` / `via` / `matched` / `exists` / `source` / `excluded` / `containsElements` 键在场（既有断言复跑） | 回归 |
| `ResolveElement` | 回归 | 单元素结构与资产事实 13 键（`fqn` / `kind` / `summary` / `modelFile` / `modelLine` / `path` / `entry` / `children` / `descendants` / `assets` / `gaps` / `neighbors` / `files`）（既有断言复跑） | 回归 |
| `ResolveEntry` | 回归 | `path` / `absence` / `problem` 三字段互斥（最多一者非空）：可用入口 `path` 有值；合法缺席 `absence` 两态；不可用 `problem` 非空（既有断言复跑） | 回归 |
| `ResolveAssets` | 回归 | `applicable` / `doc` / `schema` / `generated`；`applicable = false`（`composite` 或无 `path`）时三段恒「无路径、不在盘」（既有断言复跑） | 回归 |
| `ResolveAsset` | 回归 | `path` / `present`；`path = null`（不适用）与「有落点但不在盘」可分辨（既有断言复跑） | 回归 |
| `ResolveAssetFiles` | 回归 | `model`（可多条）/ `doc` / `schema` / `generated` 四类落点分组（既有断言复跑） | 回归 |
| `ResolveAssetFile` | 回归 | 单条落点 `element` / `path` / `present` 三键（既有断言复跑） | 回归 |
| `ResolveGaps` | 回归 | 六类事实数组 `unowned` / `paths` / `entries` / `docs` / `schemas` / `generated`（空数组即该类无缺口，零政策位）（既有断言复跑） | 回归 |
| `ResolveNeighbors` | 回归 | 一跳邻居 `dependsOn` / `dependedBy` / `truncated`（只出直接对端，每侧超上限即截断并置位）（既有断言复跑） | 回归 |
| `ResolveNeighbor` | 回归 | `target` / `description` 两键（出入同形）（既有断言复跑） | 回归 |
| `ResolveRegion` | 回归 | `query` / `equal` / `inside` / `partial` / `containing` / `truncated`；`containing` 与 `matches` 是两键、祖先永不进 `matches`（既有断言复跑） | 回归 |
| `RegionEntry` | 回归 | `fqn` / `paths`（`path` 条目原文）/ `children`（既有断言复跑） | 回归 |
| `RegionPartial` | 回归 | `fqn` / `insidePaths` / `outsidePaths`（两清单合计为该元素全部 `path` 条目）（既有断言复跑） | 回归 |
| `ExpandRequest` | 回归 | `element` / `direction` / `depth`（depth 1..3、越界拒绝）（既有断言复跑） | 回归 |
| `PathRequest` | 回归 | `from` / `to` / `direction`（`trace_path` 只收 `in` / `out`）（既有断言复跑） | 回归 |
| `SubtreeRequest` | 回归 | `element` 单字段（既有断言复跑） | 回归 |
| `EdgeRequest` | 回归 | `from` / `to` 两字段（未声明元素对同样可查）（既有断言复跑） | 回归 |
| `TraceNode` | 回归 | `fqn` / `kind` / `summary` / `path` / `distance` 五键（已带摘要，不必为邻居再调详情）（既有断言复跑） | 回归 |
| `TopologyEdge` | 回归 | `from` / `to` / `description` / `apis` / `types`（名字清单与边事实同源）（既有断言复跑） | 回归 |
| `FrontierNode` | 回归 | `fqn` / `out` / `in` 出入度数（既有断言复跑） | 回归 |
| `TraceCounts` | 回归 | `nodes` / `edges` / `frontier` 与三个数组长度对拍；被截断时仍是真值（既有断言复跑） | 回归 |
| `ExpandReport` | 回归 | 八键（含 `truncated`）；节点 BFS 层序、同层 FQN 序、边按端点序——同输入逐字节相同（既有断言复跑） | 回归 |
| `PathReport` | 回归 | 七键；`found = false` 是合法报告非错误；多解仅一条确定性链（既有断言复跑） | 回归 |
| `SubtreeEdges` | 回归 | `internal` / `incoming` / `outgoing` 三类边清单（每类受上限约束、真值见 `SubtreeCounts`）（既有断言复跑） | 回归 |
| `SubtreeCounts` | 回归 | `internal` / `incoming` / `outgoing` 三计数不受清单上限影响（既有断言复跑） | 回归 |
| `SubtreeReport` | 回归 | `element` / `nodes`（自身 + 严格前缀后代、FQN 序）/ `edges` / `counts` / `truncated`（既有断言复跑） | 回归 |
| `EdgeReport` | 回归 | 十键；`declared` 可空、两桶求差、`occurrences`、`scannedFiles`（0 是有效信号）（既有断言复跑） | 回归 |
| `TraceOccurrence` | 回归 | `file` / `line` / `specifier` / `typeOnly` 四键（既有断言复跑） | 回归 |
| `PairFacts` | 回归 | 七键（`declared` 可空 + 两桶 + `occurrences` + `scannedFiles`）与 `edge_facts` 同一份对账（既有断言复跑） | 回归 |
| `PairDeclared` | 回归 | `description` / `apis` / `types` / `modelFile` / `modelLine` 五键（既有断言复跑） | 回归 |
| `TraceDirection` | 回归 | 三值封闭 `in` / `out` / `both`（线格式 camelCase）；`trace_path` 只收 `in` / `out`（既有断言复跑） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（真实 `TempDir` + 真实模型 / 源码盘面） | `load_config` 与 `drift::check` 走真实临时目录（`std::env::temp_dir()` 自建 RAII `TempDir`）+ 真实 `graph/model/*.toml` + 真实源文件；`foundation::layout::archi_config_path` 真实派生；**不注入 fs 替身**——配置解析与抑制判定都依赖真实盘面，替身会让「缺失即空配置」与「路径派生单点」不可辨 | 全部 `load_config` / `check` / 语料行 |
| 无 mock（夹具根 = 真实 TempDir 语料副本） | C13 / DD19 行：临时根经 `foundation::layout::archi_graph_model_dir` / `archi_models_dir` 定位，递归复制本仓 `.dev-team/architecture/graph/model/**` 与 `.dev-team/architecture/models/**`，经既有 `TempDir::write_config` 写新形态 `config.json`（两键 + 成对条目 `checks: ["unfulfilledDeclaration"]`）；不注入 fs 替身、不复制本仓旧 `config.json`、不写本仓盘面——「换根不换事实」只能用真实语料副本验证 | `resolve_test` 夹具根改写行 / `resolve()` 回归行 |
| 无 mock（本仓根只读观察，不执行迁移） | D9 v4 零改动行只读真实仓库根 `.dev-team/architecture/config.json` 字节（保持旧 pair 形态、`git diff` 为空）与文件面，不造替身、不写盘；新严格解析下读本仓根 `Err` 属预期残余（对账断言可选，不设为必需） | 本仓 `config.json` 零改动行 / `tree_test.rs` 随动行 |
| 无 mock（真实 `api::check` 与扫描） | 契约 11 值过滤走真实 `api::check` 产出 + 真实扫描事实；不替身扫描器或契约判据——替身会让「`api::check` 零配置」「过滤在装配后」失去可判形态 | 契约 11 值行 / `api::check` 零配置行 / 范围判据行 |
| 无 mock（源码自证 `include_str!`） | 单点、零命中、字段面、删除面一律读真实源文件（`drift/config.rs` / `drift/mod.rs` / `drift/report.rs` / `scan/mod.rs` / `api/check.rs` / `lib.rs` / `tests/vocabulary_test.rs`），**先剔注释行再计数** | `api::check` 零配置行 / `pathRules` 三件套零命中行 / `INLINE_IGNORE_*` 零命中行 / 根出口面行 |
| 无 mock（金样纯文本对拍） | `tests/golden_test.rs` 走真实 `scan → drift::check → report` 链路与真实 `expected/*.json` 文本；`DESKTOP_GOLDEN_REWRITE=1` 只重写快照，判定仍按登记面 | 语料 / 金样 / 重录行 |
| 无 mock（零时钟 / 零网络 / 零子进程 / 零随机） | 唯一外部状态是 `TempDir` 路径与进程 id；判据全是纯计算 + 进程内文件系统 | 全部用例 |

---

### Backend.Infra.ArchiRuntime -> packages/desktop/src-tauri/crates/infra/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/archi/src/runner_test.rs / packages/desktop/src-tauri/crates/infra/archi/src/report_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节。`design.md` 修改意图为 `内部实现`（公开面不变：runner 本体零逻辑改动，配置非法与 `passed` 口径经既有单点传导），但 proposal「变更范围」的 `Backend.Infra.ArchiRuntime` 行与 AC-7 明确要求改造既有测试夹具与版本断言（`runner_test.rs` / `report_test.rs`）⇒ 按 **test-only 例外**设模块级章节（不适用「无测试变更」），`runner.rs` / `report.rs` 等模块内文件不另立文件级章节。本章标题即本批测试文件清单的唯一表达（3 份均既有，`src/` 与入口同级）。

**测试面**：接口定义 `ArchiRuntime.schema.json` 在盘且非空（op `file_stem` + 类型 `LocalArchiCheck`）= 有效契约，与 `design.md` 零差异（两表零本组行）；该契约面本批零改动，作**回归锚**取 `file_stem` / `LocalArchiCheck` 两条目。本批实际测试面取 `design.md` C11 / 变更清单「修改文件」子表 + `desktop-archi-gate` delta 的 `Err` 臂场景（看护配置非法示例换新形态）+ AC-7 夹具随动。用例条件取 `design.md` C11 / AC-7 与 `desktop-archi-gate` spec，MUST NOT 只从接口定义复述。

#### 待测功能

**契约面（`ArchiRuntime.schema.json`，本批零改动 · 回归锚）**

- `file_stem(timestamp: string) -> string`: 时间戳 → 报告文件名主干（只保留 ASCII 数字与 `T` / `Z`：`2026-10-20T08:31:12Z` → `20261020T083112Z`；空输入退化为 `report`），签名与行为本批零改动
- `LocalArchiCheck`: 零字段 `object` 类型（门禁判定执行体）：不持状态、可自由构造 / 跨线程共享；本批未改形状与成员

**本次变更的模块内面（`design.md` C11 / AC-7 / gate spec）**

- `runner_test.rs` 跨 crate 嵌套夹具: `{"pathRules": {"disabled": [{"rule": "ancestorContainment", ...}]}}` → `{"ignore": [{"from": "App.Inner", "to": "App", "checks": ["ancestorContainment"], "reason": "跨 crate 嵌套语料"}]}`（`ancestorContainment` 的 `from` = 子元素、`to` = 最近持 `path` 祖先，按 `(from, to)` 精确匹配）
- `report_test.rs` 版本断言随动: `version: 4` 夹具 → 5；`back.version` / `report.version` / `json!(4)` / 落盘文本 `"version": 4` 断言 → 5；源码自证 `pub(crate) const REPORT_VERSION: u32 = 4;` → `= 5;`
- 门禁 `Err` 臂透传（runner 本体零逻辑改动）: `CheckError::Config(message)`（配置非法：缺 `checks` / `checks: []` / 未知检查项 / 混写 / 未知键含旧 `pathRules`）经 `Err` 臂直达 `run_tool` 的 `Terminal::failed`，不产出报告、不落盘、零 panic；`passed` 口径经 `drift::check` 单点传导

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `file_stem` 回归锚 | 回归 | 既有用例逐条复跑：`2026-10-20T08:31:12Z` → `20261020T083112Z`；空串 → `report`；只留 ASCII 数字与 `T` / `Z`（冒号等非法字符剔除）；签名 `fn(&str) -> String` 不变 | 回归 |
| `LocalArchiCheck` 回归锚 | 回归 | 零字段类型构造 / `Default` / 端口走线断言逐条复跑；`lib_test.rs` 的 `ArchiDriftKind::ALL` 10、`FixScope::ALL` 9 与「本 crate 零判据分支」断言逐字不变 | 回归 |
| runner 跨 crate 嵌套夹具改新形态 | 修改 | 夹具配置换 `{"ignore": [{"from": "App.Inner", "to": "App", "checks": ["ancestorContainment"], "reason": "跨 crate 嵌套语料"}]}`（注释去 `pathRules`）；该对 `ancestorContainment` 被抑制，`warnings[]` 零该条、`suppressed[]` 一条 `{kind: "ancestorContainment", element: null, from: "App.Inner", to: "App", reason}`；报告 `report.version == 5`；`passed` / `status` 经 `drift::check` 单点传导不变 | 修改 |
| 看护配置非法走 `Err` 臂 | 异常 | 观察根下 `config.json` 的 `ignore` 缺 `checks` / `checks: []` / 未知检查项 / 锚点混写 / 写旧 `pathRules` 第三键 ⇒ runner 返回 `Err(CheckError::Config)`（内层文案点名具体条目：第 N 条与成因），不产出报告、不落盘、零 panic；`run_tool` 直达 `Terminal::failed`（文案形态「archi-check 失败: <内层文案>」） | 修改 |
| `report_test.rs` 版本断言随动 | 修改 | `version: 4` 夹具 → 5；`back.version` / `report.version` 断言 5；`value["version"] == json!(5)`；落盘文本含 `"version": 5`；源码自证 `pub(crate) const REPORT_VERSION: u32 = 5;` 恰一处（`REPORT_VERSION` 单点、零 match on version 分支） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（真实 `TempDir` 工作区） | `run` 走真实 `tempfile::TempDir` 工作区（模型 + 报告槽位）、真实 `CancelFlag`、报告落盘真实 fs；不替身 fs / 判定域——「配置非法走 `Err` 臂」与「`passed` 单点传导」依赖真实 `drift::check` | 夹具行 / `Err` 臂行 |
| 无 mock（源码自证 `include_str!`） | `report_test.rs` 读真实 `src/report.rs` 文本核对 `REPORT_VERSION: u32 = 5;` 单点；`lib_test.rs` 读真实源核对零判据分支 | 版本断言行 / 回归锚行 |
| 无 mock（纯函数 / 内存夹具） | `file_stem` 纯字符串运算直调；报告夹具直构内存 `ArchiDriftReport`（`version: 5`）往返 `serde_json` | `file_stem` 行 / 报告往返行 |
| 无 mock（零时钟 / 零网络 / 零子进程） | 判据是纯计算 + 进程内盘面 | 全部用例 |

---

### Backend.Infra.AgentRuntime -> packages/desktop/src-tauri/crates/infra/agent/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/infra/agent/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`sdk/archi_drift_view.rs` / `archi-knowledge.md` / `archi_knowledge.rs` 是模块内文件，**不另立文件级章节**。本章标题即本批测试文件清单的唯一表达（3 份均既有；`lib_test.rs` 为入口同级回归锚，`sdk/archi_drift_view_test.rs` 与 `archi_knowledge_test.rs` 为改动的 sidecar）。

**测试面**：无可用契约（`AgentRuntime.schema.json` 不在盘，`api.status = none`，既有 `schemaMissing` / `docMissing` 缺口）⇒ 退回 `design.md`「公共函数 / API」表 `check_problems` 一行（`pub(crate)`，crate 内面）+ `design.md` C9 / C10 与修改文件表的模块内面（`archi-knowledge.md` 工具面 `config.json` 句、体量四数重冻）。`design.md`「类型定义」表零本组条目（`CheckScope` 形状逐字不变）。缺口登记 `## 不可测试项 1`。**用例条件**取 `design.md` C9 / C10 与 `desktop-archi-agent` delta 的 `suppressed 新形状逐条照录` / `知识 config 句两键且 checks 必填` / `体量与目录方位实测` 场景。

#### 待测功能

**`design.md`「公共函数 / API」（1 行；本模块无接口定义）**

- `check_problems(report: &Report, artifacts: &archi::ArchiApiCheck, scope: Option<&CheckScope>) -> Value`: `archi_check` 响应与收口 notice 的单一投影点；`suppressed` 范围过滤改用 `[entry.from, entry.to, entry.element]` 三锚点（files 入参传空数组）；`suppressed` 出线形状随 core `ArchiDriftSuppressedEntry` 换面（五键，零 `via` / `file` / `line`）；`budgeted` / 分槽 / `truncated` / `artifacts` 零改动

**本次变更的模块内面（`design.md` C10 / 修改文件表 / spec 场景）**

- `archi-knowledge.md` 工具面 `config.json` 句: `config.json` 管 `ignore` / `exclude`——`ignore` 条目必填 `checks`（要免的检查项，多选；缺 `checks` 即非法），元素级检查写 `element`，成对检查写 `from` + `to`，`reason` 必填；全文零 `pathRules` / `archi-ignore-next-line`
- `archi_knowledge_test.rs` 断言与体量重冻: 原 `知识config三键且索引与入口三态链零命中` 改两键 + `checks` 必填断言；`pathRules` 逐键断言删；骨架 / 全文两处精确 `assert_eq!`（现 8164 / 8353）与两门限（现 8970 / 9159）按新实测同批重冻；七段结构逐段保留
- `sdk/archi_drift_view_test.rs` 机械随动: `逐条给原因且抑制面带六字段` 改新五键断言（`kind` / `element` / `from` / `to` / `reason` 在场、`via` / `file` / `line` 零命中）；suppressed 夹具换五键；import 去 `ArchiSuppressVia`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `check_problems` suppressed 范围过滤 · 单元素锚点 | 正向 | 报告含单元素抑制条目（`kind = apiWithoutPath`、`element = "App.Ghost"`、`from` / `to` 为 null）；`scope = Some({elements: ["App.Ghost"], files: []})` ⇒ 该条保留；`elements = ["Other.X"]` ⇒ 剔除；`scope = None` ⇒ 全量保留；范围过滤不改变 `passed` / `status`（恒按全量判定） | 新增 |
| `check_problems` suppressed 范围过滤 · 成对锚点 | 正向 | 成对抑制条目（`from` / `to` 有值、`element` 为 null）；`elements` 命中 `from` 或 `to`（含父前缀式匹配：`element.starts_with(subject + ".")` 或反向）⇒ 保留；`files` 单独命中时**不**保留 suppressed（files 入参传空数组，`file` 字段已删）；三锚点皆 `Option`，null 不 panic | 新增 |
| `check_problems` suppressed 新五键形状 | 修改 | 响应 `suppressed` 每条含 `kind` / `element` / `from` / `to` / `reason` 五键（锚点另一形态为 null）；零 `via` / `file` / `line` 键；`逐条给原因且抑制面带六字段` 改为新五键断言（`via` / `file` / `line` 零命中）；suppressed 夹具换五键、import 去 `ArchiSuppressVia` | 修改 |
| `check_problems` 其余槽位与预算零改动 | 回归 | 其余槽（`passed` / `status` / `errors` / `apiErrors` / `warnings` / `apiWarnings` / `modelWarnings` / `structuralErrors` / `truncated` / `artifacts`）键集与预算策略（`CHECK_BUDGET_BYTES = 24 * 1024`、warn 聚合带 `message` + `hint`、error 全量、`tier` `#[serde(skip)]`）逐字不变；零 `suppressed` 报告 ⇒ `suppressed: []`；过滤不改条目档位 | 回归 |
| `archi-knowledge.md` `config.json` 句 | 修改 | 工具面段 `config.json` 句含 `` `config.json` ``、`` `ignore` / `exclude` ``、`checks` 必填（缺 `checks` 即非法）、两形态（元素级写 `element` / 成对写 `from` + `to`）与 `reason` 必填；句内无 `<>` 占位符；`pathRules` 与 `archi-ignore-next-line` 在知识全文（骨架 + 派生段）零命中 | 修改 |
| `archi_knowledge_test.rs` 断言随动与体量重冻 | 修改 | `知识config三键且索引与入口三态链零命中` 改两键（`` `ignore` / `exclude` `` 同句）+ `checks` 必填断言（`checks` 必填 / 缺 `checks` 即非法等 needle）；`pathRules` 逐键断言删；体量四数（两处精确 `assert_eq!` 现 8164 / 8353 + 两门限现 8970 / 9159）按改写后新实测同批重冻，模块头 / 测试 doc / 失败文案 / `体量门限文案随动` 旧数字同步；七段结构逐段可指认（MUST NOT 删任一段） | 修改 |
| `archi_knowledge` 拼装与降级语义 | 回归 | `knowledge()` 经真实 `build` + 真实 `foundation::layout` 派生拼装；拼装失败降级 `preamble = None`（不炸 run）；派生段含模型 / 契约资产目录方位；`<>` 占位符零命中 | 回归 |
| crate 根出口面零随动（`lib_test.rs`） | 回归 | `check_problems` 仍为 `pub(crate)`（非 crate 根导出）；`lib.rs` 既有根导出（`compose_turn` / `ComposedTurn` / `session_query` / `EngineConfig` / `EngineFacade` / `EngineKind` / `ResumeTranscript` / `parse_model_spec` 等）逐项可达；`mount.rs` 不改（DD9：`archi_check` 描述不补字段面，`mount_test.rs` 零 diff） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（真实 `drift::check` 产出报告） | `check_problems` 直接吃真实 `archi::drift::check(...)` 在真实 `TempDir` 盘面产出的 `Report`（沿既有 `archi_drift_view_test.rs` 装置：`write_model` + `write_file` + `report_of`）；不直构 30+ 字段替身——替身会掩盖真实计数与 suppressed 形态 | suppressed 三行 / 槽位回归行 |
| 无 mock（内存 `CheckScope`） | `scope` 按 `elements` / `files` 向量直构；`artifacts` 经既有 `artifacts_of` 真实比对产出 | 两个范围过滤行 |
| 无 mock（真实知识文本） | `include_str!("archi-knowledge.md")` 取编译期内嵌同一份字节 + `knowledge()` 真实拼装；零文本替身 | 知识面三行 |
| 无 mock（零时钟 / 零网络 / 零子进程） | 判据是纯投影 + 文本匹配 | 全部用例 |

---

### packages/desktop/src/views/architecture/lib/drift-marks.ts -> packages/desktop/src/views/architecture/lib/drift-marks.test.ts

> `Desktop.Views.Architecture`：入口**未声明**（`resolvedEntry.absence = undeclared`、`problem` 非空）+ 接口面留白（`Architecture.schema.json` 空 schema）⇒ 按过程**被迫降级**为**文件级**章节（左侧写源文件路径）；记「建议补入口」（本相位 MUST NOT 自行补模型声明）。测试面取 `design.md`「公共函数 / API」表 `driftMarks` 一行 + `desktop-archi-canvas` delta 场景。

#### 待测功能

- `driftMarks(report: ArchiDriftReport | null, graph: ArchiGraph): ArchiGraph`: 只读报告三段（`errors` ∪ `warnings` ∪ `suppressed`）；`suppressed[]` 迭代全部条目、**不按 `kind` 过滤**——成对锚点条目（`from` / `to` 非 null）按 `(from, to)` 置边 `exempt`（`reason` 后条覆盖），单元素锚点条目（`from` / `to` 为 null）跳过不崩；`unfulfilledDeclaration` 派生与冲突优先级（`unfulfilled` 胜过 `exempt`）逐字不变；零判定、零 IO

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `driftMarks` 成对锚点条目置 `exempt` | 正向 | `suppressed` 含 `{kind: "undeclaredDependency", element: null, from: "App.Auth", to: "App.Billing", reason: "迁移期"}` ⇒ 该边 `mark = "exempt"`、`reason = "迁移期"`；不按 `kind` 过滤（`kind = "unusedDeclaration"` / `"siblingOverlap"` 等任意词同样置 `exempt`）；未提及的边保持 `none` | 修改 |
| `driftMarks` 单元素锚点条目跳过 | 边界 | `suppressed` 只含单元素条目（`{kind: "apiWithoutPath", element: "App.Ghost", from: null, to: null, reason}`）⇒ 全部边取 `none`、不崩溃；`from` 或 `to` 任一为 null 的条目跳过（不生成 `null->…` 键） | 新增 |
| `driftMarks` 同元素对多条 suppressed | 边界 | 同一 `(from, to)` 两条成对条目（不同 `reason`）⇒ 边 `exempt` 且 `reason` 取后条覆盖（DD7 现状语义）；不同 `kind` 不导致过滤；`suppressed` 空数组 ⇒ 全边 `none` | 修改 |
| `driftMarks` `unfulfilled` 优先级与回归 | 回归 | `errors[] ∪ warnings[]` 的 `unfulfilledDeclaration` 边 → `mark = "unfulfilled"`、`reason = null`；同一元素对既有 `unfulfilled` 又有 `exempt` ⇒ `unfulfilled` 胜出（优先级逐字不变）；`report = null` ⇒ 原样返回；畸形 suppressed 字段不抛错；只产边标记（不改元素 `mark`） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（纯函数直调） | `driftMarks` 吃类型字面量直构的 `ArchiDriftReport` / `ArchiGraph`（沿既有 `drift-marks.test.ts` 夹具形制），零 fs、零渲染、零 IO | 全部四行 |
| 无 mock（源码自证 `readFileSync`） | 需要零 `via` / `file` / `line` 读取与不按 `kind` 过滤时，读真实 `drift-marks.ts`（负向零命中 + 正则存在性） | 五键换形行 / 跳过行 |

---

### packages/desktop/src/views/architecture/components/architecture-panel.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

> `Desktop.Views.Architecture` 入口未声明 ⇒ 文件级章节（左侧源文件路径；记「建议补入口」，本相位 MUST NOT 自行补模型声明）；测试面取 `design.md`「公共函数 / API」表 `ArchitecturePanel` 一行 + C6 + `desktop-archi-canvas` delta 场景。

#### 待测功能

- `ArchitecturePanel({ root, mode }: ArchitectureCanvasProps): React.JSX.Element`: props 签名不变；内部 `exemptVias: Map<string, 'config' | 'inline'>` → `exemptKinds: Map<string, string[]>`（迭代 `report?.suppressed ?? []`，`from` / `to` 缺失的条目跳过，按报告出现序去重追加 `entry.kind`，键 = `` `${from}->${to}` ``）；向 `ArchitectureDashboard` 传 `exemptKinds`；零新 invoke

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `ArchitecturePanel` kind 索引与关系态呈现 | 正向 | 报告 `suppressed` 含同元素对（`App.Auth -> App.Billing`）两条成对条目（`kind = "unfulfilledDeclaration"` 与 `"unusedDeclaration"`，reason 在位）⇒ 索引按 `from->to` 聚合、按报告出现序去重；点该边进关系态后呈现 `kind` 清单（原 `toContain('config')` 断言换 kind 断言）；零新 invoke（调用计数与既有断言不变） | 修改 |
| `ArchitecturePanel` 单元素条目跳过 | 边界 | `suppressed` 只含单元素锚点条目（`from` / `to` 为 null，如 `kind = "apiWithoutPath"`, `element = "App.Ghost"`）⇒ 索引为空、点边不抛错、空态③ 退化 `未知`；`from` / `to` 缺失的条目跳过 | 新增 |
| `ArchitecturePanel` suppressed 空 / 报告缺席 | 回归 | `suppressed: []` 或 `archi_drift` 报告缺席 ⇒ 无豁免来源、点边零抛错（既有空 suppressed 用例随动）；props `{ root, mode }` 与 `mode` 透传零变化；两处 suppressed 夹具换五键 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 进程边界（`@tauri-apps/api/core` 的 `invoke` / `Channel`） | 沿用既有 `vi.mock('@tauri-apps/api/core')` + `invokeMock` 按命令名分发（`serveGraphAndDrift` 夹具）；本批零新增替身 | 三行全部 |
| 无 mock（真实组件组合） | `ArchitecturePanel` 真实渲染 `ArchitectureDashboard` → `ArchitectureNode` → `RelationInfo`；不替身内部组件——`exemptKinds` 索引到空态③ 的链路即被测语义 | kind 索引行 / 跳过行 / 空报告行 |
| 无 mock（源码自证 `readFileSync`） | 需验证 `'config' \| 'inline'` 联合类型退役与 props 透传时读真实 `architecture-panel.tsx` | 边界 / 回归行 |

---

### packages/desktop/src/views/architecture/components/dashboard/architecture-dashboard.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

> `Desktop.Views.Architecture` 入口未声明 ⇒ 文件级章节（左侧源文件路径；记「建议补入口」，本相位 MUST NOT 自行补模型声明）；该文件无独立测试文件，既有判据挂靠 `architecture-panel.test.tsx`（其中已导入 `ArchitectureNode` 并对 dashboard / node 做源码自证与渲染观测）。测试面取 `design.md`「公共函数 / API」表 `ArchitectureDashboard` 一行 + C6。

#### 待测功能

- `ArchitectureDashboard({ graph, root, mode, driftError, apiFindings, exemptKinds }: { graph: ArchiGraph; root: string | null; mode: CanvasMode; driftError: string | null; apiFindings: ArchiApiFinding[]; exemptKinds: Map<string, string[]> }): React.JSX.Element`: prop `exemptVias` → `exemptKinds: Map<string, string[]>`；内部 `RelationSelection.exemptVia` → `exemptKinds: string[] | null`；`selectionOf` 按 `` `${edge.from}->${edge.to}` `` 取 kind 清单；向 `ArchitectureNode` / `RelationInfo` 透传

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `ArchitectureDashboard` 入参与 `selectionOf` 映射 | 正向 | props 键为 `exemptKinds: Map<string, string[]>`；`selectionOf` 按 `from->to` 取 kinds（命中 → 该边 `exemptKinds` 数组；未命中 → `null`）；`'config' \| 'inline'` 联合类型在源码零命中（源码自证）；`exemptVia` 字段名零命中 | 修改 |
| `ArchitectureDashboard` 选边后 kind 清单透传 | 正向 | 经 `ArchitecturePanel` 真实渲染：点击有 kinds 的边 ⇒ 选中态携对应 `exemptKinds` 且关系态面板显示该清单；点击无 kinds 的边 ⇒ `exemptKinds = null`；节点点击清空选中边回元素态（两态互斥） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 进程边界（`@tauri-apps/api/core` 的 `invoke` / `Channel`） | 沿用既有 `invokeMock` 命令分发夹具（`archi_drift` / `archi_graph` / `archi_relation` 等）；本批零新增替身 | 两行 |
| 无 mock（真实组件组合 + 源码自证） | 经 `ArchitecturePanel` 真实渲染 dashboard；类型退役与字段名用 `readFileSync` 读真实 `architecture-dashboard.tsx`（负向零命中） | 两行 |

---

### packages/desktop/src/views/architecture/components/dashboard/architecture-node.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

> `Desktop.Views.Architecture` 入口未声明 ⇒ 文件级章节（左侧源文件路径；记「建议补入口」，本相位 MUST NOT 自行补模型声明）；该文件无独立测试文件，既有判据挂靠 `architecture-panel.test.tsx`（已直接渲染 `ArchitectureNode` 并对该文件做源码自证）。测试面取 `design.md`「公共函数 / API」表 `ArchitectureNode` 一行 + C6。

#### 待测功能

- `ArchitectureNode(props: { graph: ArchiGraph; focus: string | null; setFocusOverride: (focus: string) => void; driftError: string | null; selectedEdge: RelationEdge | null; onSelectEdge: (edge: RelationEdge | null) => void; inspector: InspectorInputs }): React.JSX.Element`: 内部 `RelationSelection` 字段 `exemptVia` → `exemptKinds: string[] | null`（内部 interface，不导出）；向 `RelationInfo` 传 `exemptKinds={selection.exemptKinds}`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `ArchitectureNode` `exemptKinds` 透传与字段退役 | 正向 | 源码零 `exemptVia` 字面量（源码自证）；`RelationSelection.exemptKinds` 为 `string[] \| null`；向 `RelationInfo` 传 `exemptKinds={selection.exemptKinds}`；点边后关系态面板收到父级 kinds，点节点回元素态并清空选中边 | 修改 |
| `ArchitectureNode` 既有结构面回归 | 回归 | CardHeader 两态、`archi-canvas` 锚、`InspectorPanels` 调用、三 TabsTrigger 声明序（doc / api / relations）、`focus = null` 早退且 `archi_module` 零调用等既有断言逐字复跑 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 进程边界（`@tauri-apps/api/core` 的 `invoke` / `Channel`） | 沿用既有 `invokeMock` 夹具；本批零新增替身 | 两行 |
| 无 mock（真实组件渲染 + 源码自证） | 直渲 `ArchitectureNode`（既有形制）与 `readFileSync` 读真实 `architecture-node.tsx`（负向零命中 + 属性值不变量） | 两行 |

---

### packages/desktop/src/views/architecture/components/dashboard/relation-info.tsx -> packages/desktop/src/views/architecture/components/dashboard/relation-info.test.tsx

> `Desktop.Views.Architecture` 入口未声明 ⇒ 文件级章节（左侧源文件路径；记「建议补入口」，本相位 MUST NOT 自行补模型声明）；测试面取 `design.md`「公共函数 / API」表 `RelationInfo` 一行 +「类型定义」`RelationInfoProps` 一行 + C6 + `desktop-archi-canvas` delta 场景。

#### 待测功能

- `RelationInfo({ root, edge, relation, state, exemptKinds, onRetry }: RelationInfoProps): React.JSX.Element`: 空态③ 文案 `已豁免（{kinds.join(' / ')}）：{relation.reason ?? '无理由'}`（kinds 缺席 / 空退化为 `未知`）；`exempt` 徽标与四态优先级、面板八段零改动；零新标记值
- `RelationInfoProps`: `exemptVia: 'config' | 'inline' | null` → `exemptKinds: string[] | null`（导出 interface，其余字段不变）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `RelationInfo` 空态③ kind 清单文案 | 修改 | `exemptKinds = ['unfulfilledDeclaration', 'unusedDeclaration']`、`relation.reason = "迁移期"` ⇒ 文案 `已豁免（unfulfilledDeclaration / unusedDeclaration）：迁移期`；原 `['config', 'inline']` 参数化用例改 kind 清单断言；徽标沿用 `exempt`，零新标记值 | 修改 |
| `RelationInfo` kinds 缺席 / 空 / 边界退化 | 边界 | `exemptKinds = null` 与 `exemptKinds = []` ⇒ 文案 `已豁免（未知）：…`；`relation.reason = null` ⇒ `无理由`；单元素清单直联显示；超长清单（>1000 chars）不截断不崩；`RelationInfoProps` 字段名 `exemptVia` 零命中（类型层编译断 + 源码自证） | 修改 |
| `RelationInfo` 四态优先级与面板八段回归 | 回归 | 失败 > 豁免 > 未声明依赖粒度 > 取数中 > 事实段优先级逐字不变；空态①②③④ 文案与 testid 各自可辨；「两清单皆空零 invoke」「重试才发起第二次 invoke」既有断言复跑；`'config' \| 'inline'` 联合类型零命中 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 进程边界（`@tauri-apps/api/core` 的 `invoke` / `Channel`） | 沿用既有 `invokeMock` 夹具（`archi_relation` 成功 / 失败两态）；本批零新增替身 | 三行 |
| 无 mock（真实组件渲染 + 类型断言） | 直渲 `RelationInfo`（既有 `renderPanel` 夹具：`exemptKinds` 夹具换型）；`RelationInfoProps` 退役字段用编译期字面量赋值失败 + `readFileSync` 源码零命中双证 | 三行 |

---

### packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src/lib/ipc.test.ts

> `Desktop.GeneratedBindings`：`entry = "none"`（模型显式声明，`resolvedEntry.absence = disabled`）+ `api = none` ⇒ **无入口 / 无契约面**，按过程降级为**文件级**章节（左侧写源文件路径），记「建议补入口」（本相位 MUST NOT 改模型声明）。**测试面**取 `design.md` C7 / 修改文件表的生成物出线描述（生成物不进入取数面；只在用例观察面经既有 `generatedSource` 直读）。

#### 待测功能

- `ArchiDriftSuppressedEntry`（生成型）: 五键 `kind: string` / `element: string | null` / `from: string | null` / `to: string | null` / `reason: string`（`bindings:export` 再生成，MUST NOT 手改）
- `ArchiSuppressVia`（生成型，删除）: union 与 schema 随内联下线消失，`bindings.ts` 零命中
- `ArchiDriftKind`（生成型，JSDoc 随动）: union 十值逐字不变；JSDoc 随 `Archi.schema.json` 描述位重生成（实现相位）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `ArchiDriftSuppressedEntry` 出线形态 | 修改 | 生成文本中该类型恰五键（`kind` / `element` / `from` / `to` / `reason`），`element` / `from` / `to` 为 `string \| null`；`ArchiSuppressVia` 在 `bindings.ts` 零命中；`ArchiDriftKind` union 十值逐字不变（既有断言复跑）；重生成由 `bindings:export` 产出，生成物零手改 | 修改 |
| 生成面零越界 | 回归 | 重生成 diff 仅预期变化（新五键 + `ArchiSuppressVia` 消失）；零新增命令、零新增 DTO 类型；`bindings.zod.check.ts` 零 diff（见 `## 不可测试项 7`） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（直读生成物文本） | 既有 `generatedSource('src/types/generated/bindings.ts')` 手法（只作观察面，不进入待测功能取数）；零替身 | 两行 |
| 进程边界（`@tauri-apps/api/core` 的 `invoke` / `Channel`，既有夹具） | 沿用 `ipc.test.ts` 既有替身，仅为同文件其余断言组共存；本组用例不触 `invoke` | 两行 |

---

### packages/desktop/src/types/generated/bindings.zod.ts -> packages/desktop/src/lib/ipc.test.ts

> `Desktop.GeneratedBindings`：`entry = "none"` + `api = none` ⇒ 文件级章节（左侧写源文件路径），记「建议补入口」。**测试面**取 `design.md` C7 / C8 / 修改文件表（不读生成物取数；观察面经 `generatedSource` + `zodLiteralsOf`）。

#### 待测功能

- `ArchiDriftSuppressedEntrySchema`（生成 schema）: zod `z.strictObject` 五键——`kind: string` / `element: string | null` / `from: string | null` / `to: string | null` / `reason: string`；旧字段 `via` / `file` / `line` 成多余键即 parse 失败
- `ArchiSuppressViaSchema`（生成 schema，删除）+ `ArchiDriftKindSchema`（十值，零改动）: 前者零命中；后者 literal 十值逐字不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `ArchiDriftSuppressedEntrySchema` strict 五键 | 修改 | 五键齐备的对象（成对锚点 / 单元素锚点各一）parse 通过；`element` / `from` / `to` 的 string 与 null 两态均通过；`kind` 非 string（如 `42`）parse 失败；含旧字段 `via` / `file` / `line` 的对象 parse 失败（多余键拒绝） | 修改 |
| `ArchiSuppressViaSchema` 消失与词表回归 | 修改 | `ArchiSuppressViaSchema` 在生成文本零命中；`zodLiteralsOf(source, 'ArchiDriftKind')` 十值逐字不变（既有断言复跑）；`bindings.zod.check.ts` 编译自检不受影响 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（直读生成物文本） | 既有 `generatedSource('src/types/generated/bindings.zod.ts')` + `zodLiteralsOf` 直读真实文本；零替身 | 两行 |
| 进程边界（`@tauri-apps/api/core` 的 `invoke` / `Channel`，既有夹具） | 沿用 `ipc.test.ts` 既有替身，仅同文件共存 | 两行 |

---

### packages/desktop/src/lib/ipc.ts -> packages/desktop/src/lib/ipc.test.ts

> `Desktop`：`entry` **未声明**（`resolvedEntry.absence = undeclared`、`problem` 非空）+ `api.status = none`（`Desktop.schema.json` 不在盘）⇒ 按过程**被迫降级**为**文件级**章节（左侧写源文件路径），记「建议补入口」（本相位 MUST NOT 自行补模型声明）。本组无产品代码改动（`design.md` C8：只改 `src/lib/ipc.test.ts` 的绑定面结构断言）。

#### 待测功能

- `ipc`（`resultSchemas.archiDrift` 的运行期参数 / 结果校验装配）: 对报告 `suppressed[]` 新五键的 strict 校验——`kind` / `reason` 必填 string、`element` / `from` / `to` 可空 string、旧字段 `via` / `file` / `line` 拒绝；`ARCHI_NULLABLE_PATHS` / `ARCHI_NESTED_WRONG_TYPES` / `ARCHI_OUT_OF_VOCAB` 三张断言表随新五键换形
- `ARCHI_DRIFT_KINDS`（测试内常量）: 漂移 kind 十值（前六值序不变；`siblingOverlap` / `ancestorContainment` / `apiWithoutPath` / `globImport` 序不变）——本批零改动

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| `ipc` suppressed 五键 parse 通过 | 修改 | `suppressed` 夹具换 `{ kind: 'undeclaredDependency', element: null, from: 'App.Auth', to: 'App.Billing', reason: '迁移期' }`；单元素条目 `{ kind: 'apiWithoutPath', element: 'App.Ghost', from: null, to: null, reason: '存量' }` 同样 parse 通过；整份 `archiDriftReport()` 的 12 根级字段 parse 通过 | 修改 |
| `ipc` 可空位 / 错型 / 词外拒绝表随动 | 异常 | `ARCHI_NULLABLE_PATHS` 的 `suppressed[0].file` / `suppressed[0].line` 换 `suppressed[0].element` / `suppressed[0].from` / `suppressed[0].to`（有值 / null 两态均 parse 通过）；`ARCHI_NESTED_WRONG_TYPES` 的 `suppressed[0].line` 换 `suppressed[0].kind = 42`（parse 失败）；`ARCHI_OUT_OF_VOCAB` 删 `suppressVia 词外值` 行；删 `it.each(['config', 'inline'])('suppressed[0].via …')` 用例；旧字段 `via` / `file` / `line` 出现在 suppressed 条目中 parse 失败 | 修改 |
| `ipc` 其余断言组零副作用回归 | 回归 | `ARCHI_DRIFT_KINDS` 十值断言不变（`errors[0].kind` / `warnings[0].kind` 逐值放行与词外拒绝既有组复跑）；信封投影 / 参数校验失败文案 / `ipc-drift` 三条既有组逐字不变；除 suppressed 夹具与三张断言表外零 diff | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 进程边界（`@tauri-apps/api/core` 的 `invoke` / `Channel`） | 沿用既有 `ipc.test.ts` 夹具（`ChannelMock` / `AccessorChannelMock`）；本批零新增 | 三行 |
| 无 mock（生成物与 `ipc-drift` 真实组合） | `resultSchemas.archiDrift` 由真实再生成的 `bindings.zod.ts` 装配；`ipc-drift` 真实组合，不替身 | 三行 |

---

### Backend.Shell -> packages/desktop/src-tauri/src/lib_test.rs / packages/desktop/src-tauri/src/bindings/mod_test.rs / packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`）⇒ **模块级**，本模块**恰一个**章节；`src/bindings/mod.rs` / `src/commands/change_flow/mod.rs` 等模块内文件不另立文件级章节。`design.md` 修改意图为 `内部实现`（产品代码零改动，公开面不变），但 proposal AC-9 / `### 涉及模块` 的窄例外明确要求改两份既有测试文件的断言（`src/bindings/mod_test.rs` / `src/commands/change_flow/mod_test.rs`）⇒ 按 **test-only 例外**设模块级章节（不适用「无测试变更」）。本章标题即本批测试文件清单的唯一表达（3 份均既有：入口同级 `lib_test.rs` 回归锚 + 2 份改动的 sidecar）。

**测试面**：接口定义 `Shell.schema.json` 不在盘（`archi_detail` 的 `assets.interface.present = false`、`api.status = none`，既有 `schemaMissing` 缺口）⇒ 无有效契约；`design.md`「公共函数 / API」与「类型定义」两表**零本组条目**（无产品 API 变化，AC-9 仅两份测试文件断言随动）⇒ `#### 待测功能` 仅留空章节框架；测试条件取 `design.md` C14 / AC-9 与 `desktop-archi-drift` / `desktop-archi-gate` delta（`DTO_TYPES` / `ARCHI_DRIFT_DTO_TYPES` 名单与计数、报告版本断言、窄例外收口）。

#### 待测功能

<!-- 该模块无有效契约且 design.md 未声明公共 API 变更（Shell.schema.json 不在盘；AC-9 仅两份测试文件断言随动，无产品 API 变化）。 -->

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `bindings/mod_test.rs` DTO 清单与计数断言随动 | 修改 | `DTO_TYPES` 删 `"ArchiSuppressVia"`，全类型计数断言 `121` → `120`（失败文案旧数字同批校正）；`ARCHI_DRIFT_DTO_TYPES` `[&str; 12]` → `[&str; 11]` 并删 `"ArchiSuppressVia"`，上方注释旧数同批校正；其余 DTO 名项与顺序不变；`bindings:export` 生成物 `ArchiSuppressVia` 零命中 | 修改 |
| `commands/change_flow/mod_test.rs` 报告版本断言随动 | 修改 | 两处 `assert_eq!(report["version"], 4, "报告版本 4")` → `5`（失败文案同批更新）；报告 `version == 5`；其余变更流断言不变 | 修改 |
| `Backend.Shell` 窄例外收口与零越界 | 边界 | `packages/desktop/src-tauri/src/**` 的 diff 仅上述两份测试文件；`commands/**`（除 `commands/change_flow/mod_test.rs`）、`bindings/**`（除 `bindings/mod_test.rs`）、`lib.rs`、`all_commands!` 注册表与命令面零 diff；`lib_test.rs` 既有断言逐条复跑绿 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无 mock（既有测试夹具直调） | 两份测试文件的断言随动在既有测试装置内完成（列表 / 计数常量断言与报告 JSON 版本断言），零新增替身 | 两份测试行 |
| 无 mock（源码 / diff 自查） | 窄例外收口读真实 `packages/desktop/src-tauri/src` 盘面（逐文件 diff 核对），零网络 / 零子进程替身 | 收口边界行 |

---

## 间接覆盖

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|----------|----------|--------------------|------|
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/drift/config.rs`（改：`CheckConfig` / `IgnoreRule` 删手写改契约 `$defs` 再导出 + 手写 `impl Default`；删 `PathRules` / `PathRule` / `RawPathRules` / `RawPathRule` / `parse_path_rules` / `CheckConfig.path_rules`；`RawIgnoreRule` 换面；`load_config(root: &str, known: &[String])` 校验序与 21 值 arity 单点） | `load_config` 全部校验行（空配置 / 两键 / 双形态 / 互斥 / checks / reason / FQN / 未知项 / arity / 词表单点 / 规范化 / 校验顺序 / root & known 入参）+ `CheckConfig` / `IgnoreRule` 形状行 + `pathRules` 三件套零命中行 + 本仓 `config.json` 零改动（D9 v4）行（旧 pair 缺 `checks` 即 `Err` 的成因） | `design.md` C1 / C13 / DD18 / 变更清单 `drift/config.rs` 行 / AC-1 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs`（改：`REPORT_VERSION` 4 → 5；删手写 `ArchiDriftSuppressedEntry` 改契约 `$defs` 再导出；删 `ArchiSuppressVia` 及 `impl`） | `REPORT_VERSION` 5 与报告版本断言行 + `suppressed[]` 五键形状与 null 恒在场行 + `ArchiDriftSuppressedEntry` 往返与删除面行 + `ArchiDriftKind` 词汇零改动行 | `design.md` C2 / 变更清单 `drift/report.rs` 行 / AC-4 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs`（改：`pair_ignored` / `element_ignored` / `pair_suppressed` / `element_suppressed` / `push_suppressed`；八处抑制点；删 `ignore_rule` / `config_suppressed` 与第 3 层内联分支；`load_config` 入参改 `root.to_str()` + `known` 切片） | `check` 八处抑制点全部行（`IgnoreRule` / `ArchiDriftSuppressedEntry` 载体）+ 只免列出行 + 去重与 reason 首条 + 派生前过滤 + 死豁免 + 声明即豁免 + 内联下线 + `load_config` root & known 入参与调用点随动行 | `design.md` C3 / 变更清单 `drift/mod.rs` 行 / AC-2 / AC-3 / DD11 / DD12 / DD13 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/lib.rs`（改：`pub use drift::config::{load_config, CheckConfig, IgnoreRule};`——`load_config` 根出口与契约见证行起点） | `load_config` root & known 入参与调用点随动行 + 根出口面与 `api::check` 零改动行 + `lib_test.rs` 源码自证调用点随动行 | `design.md` C1 / 变更清单 `lib.rs` 行 / DD13 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/relation.rs`（改：`facts_at` 的 `load_config` 调用改传 `root.to_str()` 与 `known` 切片；`edge_facts` 签名不变） | `edge_facts()` 回归行 + `load_config` root & known 入参与调用点随动行（`root.to_str()` + `known` 切片、非 UTF-8 回 `CheckError::Config`） | `design.md` 变更清单 `relation.rs` 行 / DD13 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/resolve.rs`（改：`resolve(root: &str, …)` 的 `load_config` 调用改传入口 `&str` 根与 `known` 切片） | `resolve()` 回归行 + `load_config` root & known 入参与调用点随动行 + `resolve_test` 4 个读本仓根用例改读夹具根（C13 / DD19）行 | `design.md` 变更清单 `resolve.rs` 行 / C13 / DD13 / DD19 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/tree.rs`（改：`file_tree` 的 `load_config` 调用改传 `root.to_str()` 与 `known` 切片；`file_tree` 签名不变） | `resolve()` 回归行（文件树归属走同一配置读面）+ `tree_test.rs` 旧夹具随动行（TempDir 夹具，不读本仓根配置）+ `load_config` root & known 入参与调用点随动行 | `design.md` 变更清单 `tree.rs` 行 / DD13 / AC-7 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs`（改：删 `INLINE_IGNORE_PREFIX` / `inline_ignore()` / `DependencyEdge.inline_ignore` 与 `edges.push` 处抽取调用点） | `check` 内联豁免下线行（`// archi-ignore-next-line:` 按普通注释、照常报 `undeclaredDependency`、`suppressed` 零条目）+ `scan/mod_test.rs` 零命中 / 边摘要元组行 | `design.md` C4 / 变更清单 `scan/mod.rs` 行 / AC-3 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/tests/corpus/drift/config-suppressed/config.json`（改：`ignore[0]` 补 `"checks": ["undeclaredDependency"]`） | 语料 `config-suppressed` 新形态行（`suppressed[]` 五键 `{kind: "undeclaredDependency", element: null, from: "App.Billing", to: "App.Auth", reason}`、`version` 5、`warnings[]` 仍 `[]`） | `design.md` C5 / AC-4 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/tests/corpus/drift/expected/*.json`（余 22 份：`version` 4 → 5；`config-suppressed.full.json` 的 `suppressed[]` 新五键；重录 `DESKTOP_GOLDEN_REWRITE=1`） | 22 份金样重录面行 + 语料 `config-suppressed` 新形态行（`tests/golden_test.rs` 的 `DRIFT_CASES` 20 项与两处 version 断言逐份对拍） | `design.md` C5 / AC-4 / AC-7 |
| `Backend.Core.Archi` | `packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs`（**生成物**：design 相位经 `archi_contract(generate)` 重生成——+`CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` 三 struct、+`LoadConfig` 别名与见证行、`ArchiDriftKind` doc 随描述位更新；MUST NOT 手改） | 契约面 48 条中的回归行（三型 + `load_config` 形状 / op 见证）+ `CheckConfig` / `IgnoreRule` 形状行 + `suppressed[]` 五键形状行 + `ArchiDriftKind` 词汇零改动行 | `design.md` C12 / 契约面处置 / DD10 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view.rs`（改：`check_problems` 的 `suppressed` 范围过滤改 `[entry.from, entry.to, entry.element]`、files 传空；其余槽位 / 预算零改动） | `check_problems` suppressed 范围过滤 · 单元素锚点行 + 成对锚点行 + 新五键形状行 + 其余槽位与预算零改动行 | `design.md` C9 / 变更清单 `sdk/archi_drift_view.rs` 行 / AC-6 |
| `Backend.Infra.AgentRuntime` | `packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md`（改：工具面 `config.json` 句两键 + `checks` 必填 + 两形态 + `reason` 必填；`pathRules` 整句删） | `archi-knowledge.md` `config.json` 句行 + `archi_knowledge_test.rs` 断言随动与体量重冻行（`include_str!` 与 `knowledge()` 读同一份字节） | `design.md` C10 / 变更清单 `archi-knowledge.md` 行 / AC-6 |

> 不登记：`views/architecture` 五个源文件与 `bindings.ts` / `bindings.zod.ts` / `ipc.ts`（各有文件级章节）；`sdk/mount.rs`（DD9 明确不改）；`drift/fact.rs` / `archi_knowledge.rs` 等**未修改**的既有内部文件不登记（保留其既有测试即可）；测试文件本身与删除文件不纳入本表（删除的 `tests/corpus/drift/inline-suppressed/**` 与 `expected/inline-suppressed.full.json` 不属被测范围）。`Backend.Infra.ArchiRuntime` 与 `Backend.Shell` 本批仅改测试文件、无内部产品文件改动，不登记；`.dev-team/architecture/config.json`（`### 无归属`，本仓看护配置）按 D9 v4 **零改动**（不迁移）——不属模块内文件，由 `Backend.Core.Archi` 模块级「本仓 `.dev-team/architecture/config.json` 零改动（D9 v4）」行 + 「`resolve_test` 4 个读本仓根用例改读夹具根（C13 / DD19）」行覆盖；新严格解析下读本仓根配置非法属预期残余（见 `## 不可测试项 5`）。

---

## 不可测试项

1. **`Backend.Infra.AgentRuntime` 无接口定义（既有 schemaMissing 缺口，本批不补写）**：`AgentRuntime.schema.json` 与 `AgentRuntime.md` 均不在盘（`archi_detail` 的 `api.status = none`、`assets.interface.present = false`）⇒ 无可用契约。测试面退回 `design.md`「公共函数 / API」表 `check_problems` 一行 + C9 / C10 的模块内面（`archi-knowledge.md` 工具面 `config.json` 句与体量四数）。`design.md` 明写本批不补写（既有缺口）。
2. **`Desktop` / `Desktop.GeneratedBindings` / `Desktop.Views.Architecture` 无契约面 + 入口降级**：`Desktop.schema.json` 不在盘（`api.status = none`）且 `entry` 未声明（`absence = undeclared`、`problem` 非空）⇒ 记「建议补入口」；`Desktop.GeneratedBindings` 的 `entry = "none"`（`absence = disabled`）+ `api = none` ⇒ 文件级降级，同记「建议补入口」（模型显式声明，本相位 MUST NOT 改模型声明）；`Desktop.Views.Architecture` 的 `entry` 未声明（`absence = undeclared`）⇒ 文件级降级 + 记「建议补入口」，其 `Architecture.schema.json` 在盘但留白（`$defs {}` + `properties {}`，零 op / 零类型 ⇒ 无有效契约），测试面取 `design.md` 公共 API 表（`driftMarks` / `ArchitecturePanel` / `ArchitectureDashboard` / `ArchitectureNode` / `RelationInfo` + `RelationInfoProps`）。本相位 MUST NOT 自行补模型声明。
3. **`Backend.Shell` 无接口定义（既有 schemaMissing 缺口）+ AC-9 窄例外范围**：`Shell.schema.json` / `Shell.md` 不在盘（`archi_detail` 的 `assets.interface.present = false`、`api.status = none`，既有 `schemaMissing` / `docMissing` 缺口）⇒ 无可用契约；`design.md` 两表零本组条目（无产品 API 变化）⇒ `#### 待测功能` 仅留空章节框架（不虚构条目）。提案回溯修订（Q-1 裁决）把 `Backend.Shell` 移入 `### 涉及模块` 并开**窄例外**：仅 `src/bindings/mod_test.rs`（`DTO_TYPES` 删 `"ArchiSuppressVia"` 并 121 → 120、`ARCHI_DRIFT_DTO_TYPES` `[&str; 12]` → `[&str; 11]`、上方注释旧数同批）与 `src/commands/change_flow/mod_test.rs`（两处 `report["version"] == 4` → 5）可改；其余 `Backend.Shell` 文件（`commands/**` 除 `change_flow/mod_test.rs`、`bindings/**` 除 `mod_test.rs`、`lib.rs`、`all_commands!` 注册表）零 diff（AC-9 收口）；本模块测试单元见模块级章节 `Backend.Shell -> …`。
4. **`Backend.Core.Foundation` — 无测试变更（内部实现，公开面不变，零文件改动）**：入口已声明（`…/core/foundation/src/lib.rs`，`resolvedEntry.path` 有值、`problem = null`），修改意图 `内部实现` ⇒ 按过程**不设测试单元、不出章节**。三件套：① **修改意图**：proposal 该行为「零代码改动（仅规范措辞）」——`workspace-layout-resolution` delta 的 `archi_config_path` 括注由「豁免元素对 / 扫描排除 glob / `pathRules` 开关」改为「`ignore` 按检查项屏蔽 / 扫描排除 glob」（spec 文本修订，已在本 change 的 delta spec 内）；② **公开面未变的证据**：`design.md` 变更清单为 `Backend.Core.Foundation` 登记**零文件**；`Foundation.schema.json`（9 op、零具名类型）在盘且本批零写入；`archi_config_path(root)` 签名与行为逐字不变、消费者零变化；③ **保留的既有测试**：`crates/core/foundation` 既有测试（`layout/mod_test.rs` 等）逐条原地保留、零改写、零新增用例。
5. **`### 无归属` 各行均为文件读数**：① `packages/desktop/package.json`：归档时 `version` `0.7.86` → `0.7.87`（全仓无版本号断言测试约定；`src-tauri/tauri.conf.json` 经 `"../package.json"` 自动跟随、`src-tauri/Cargo.toml` 的 crate 版本行不随动）；② 4 份 `.dev-team` 契约资产：`Archi.schema.json`（本相位已落盘：+op `load_config` / +3 `$defs` / `properties` 24 键 / `ArchiDriftKind` 描述位）与 `Archi.md`（本相位已落盘：契约面 / 不变量 / 版本段）为已对齐契约资产；`Backend/Infra/ArchiRuntime.md` 与 `Desktop/Views/Architecture.md` 在盘、旧语义段落已按 design C12 同批改写（不设测试单元）；`lib.i.rs` 已经 `archi_contract(generate)` 重生成（在盘）；③ `.dev-team/architecture/config.json` 按 **D9 v4 定稿「不迁移」零改动**：保持无 `checks` 旧 pair 形态（`ignore` 一条 `{from: "Desktop.Views.Changes.Agent", to: "Desktop.Components.Ui", reason}` + `exclude: ["openspec/**"]`）——不补 `checks`、不删条目、不改模型边（`git diff -- .dev-team/architecture/config.json` 为空）；新严格解析下读本仓根配置非法（`CheckError::Config`，缺 `checks`）属**预期残余**（环境约束：变更内门禁旧版解析器读含 `checks` 新形态会 `unknown field checks` 解析失败、门禁无法通过；迁移延后至桌面端含新解析器后另办，届时补 `checks: ["unfulfilledDeclaration"]` 语义等价 ⇒ `suppressed` 一条、`status = warnings` 不翻 `errors`）；既有 4 个读本仓根配置的 `resolve_test`（`resolve单文件归属一步到位` / `resolve目录区域crates_core八元素一祖先` / `resolve目录区域components部分跨界` / `resolve模型规模三计数对拍语料`）改读夹具根（C13 / DD19：临时根承载本仓模型语料副本 `.dev-team/architecture/graph/model` + `models`，写新形态 `config.json` 两键 + 成对条目 `checks: ["unfulfilledDeclaration"]`，四条断言面逐条保留、换根不换断言、不删用例、MUST NOT 改本仓配置绕过；「本仓根在新解析下 `Err` 点名缺 `checks`」对账断言可选、不设为必需）——验证由 `Backend.Core.Archi` 模块级「本仓 `.dev-team/architecture/config.json` 零改动（D9 v4）」行 + 「`resolve_test` 4 个读本仓根用例改读夹具根（C13 / DD19）」行覆盖，不设独立文件级章节；本 change 自身 `specs/**` / `proposal.md` / `design.md` / `explore.md` / `tasks.md` 为规格文本形态，无测试单元。
6. **AC-3 零命中射程**：`INLINE_IGNORE_PREFIX` / `inline_ignore` / `DependencyEdge.inline_ignore` / `ArchiSuppressVia` / `RawPathRules` / `RawPathRule` / `PathRules` / `PathRule` / `parse_path_rules` / `CheckConfig.path_rules` / `IgnoreAnchor` 的「全仓零命中」按**产品源码与测试源码**读；本 change 的 `specs/**` / `proposal.md` / `design.md` / `explore.md`、`tests/vocabulary_test.rs` 的负向断言字面量、`.dev-team/architecture/models/**` 待改写文档（C12）不属命中断言射程。`packages/desktop/src-tauri/src/bindings/mod_test.rs` 的 `ArchiSuppressVia` 名单项已按 AC-9 窄例外删除（不再命中）、`src/commands/change_flow/mod_test.rs` 的版本断言已改 5（见本表第 3 项）。
7. **`Desktop.GeneratedBindings` 生成物与手改禁令**：`bindings.ts` / `bindings.zod.ts` 是 `bindings:export` 生成物（MUST NOT 手改，本相位零手编）；`bindings.zod.check.ts` 是**编译期自检桩**（零断言、零测试框架，判据是「能编译」，本批零 diff）⇒ 不设独立测试单元；其运行期断言落在 `packages/desktop/src/lib/ipc.test.ts`（本稿 `Desktop.GeneratedBindings` 两章与 `Desktop` 章共用同一测试文件）。重生成 diff 预期只含：`ArchiDriftSuppressedEntry` 五键 + `ArchiSuppressVia`（union / schema）消失 + `ArchiDriftKind` JSDoc 描述位随动。
8. **`Backend.Core.Archi` 的契约面口径与 `api::check` 零配置**：`Archi.schema.json`（9 op / 39 `$defs`）与 `design.md` 一致性核对通过，测试面 = 接口定义全量 48 条（见 Archi 章 `#### 待测功能`），无契约缺口登记；`check` 不入契约 op（DD15：签名与返回类型零变化），其八处抑制行为经 `CheckConfig` / `IgnoreRule` / `ArchiDriftSuppressedEntry` / `load_config` 行承载；`api::check` 签名与源码零 config 读取（AC-2）不产生独立行为用例，由 Archi 章 `check` `api::check` 零配置行、`lib_test.rs` 源码自证调用点随动行与根出口面行以 `include_str!` 源码自证承接；`lib.i.rs` 为生成物（design 相位已重生成），不进入待测功能取数面（见 `## 间接覆盖`）。
