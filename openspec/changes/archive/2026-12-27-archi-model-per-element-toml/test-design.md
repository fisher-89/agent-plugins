# 测试设计: archi-model-per-element-toml

> **输入**: `proposal.md`（AC-1…AC-11、`### 涉及模块` 9 组 + `### 禁止修改模块` 5 组、`### 变更范围`、风险）、`design.md`（C1–C9、D-1…D-16、Q-1…Q-9、变更清单 9 个模块分组 + `### 无归属` + `### 禁止修改文件`、「公共函数 / API」「工具面」「类型定义」三表、数据模型、依赖）、9 份 delta spec（`desktop-archi-model` / `desktop-archi-agent` / `desktop-archi-api` / `desktop-archi-drift` / `desktop-archi-gate` / `workspace-layout-resolution` / `desktop-write-protection` / `desktop-agent-execution` / `desktop-archi-chat`，各含 `#### Scenario:` 与 `## Module Contract`）、`tasks.md`（阶段 0–13）。
> **范围**: 只设计单元测试范围、测试面、用例条件与 Mock 策略；不写测试命令细节、不做静态检查、不产出评估结论、不写覆盖率归因。
> **变更性质**: 架构模型布局改造——`<archi_dir>/models/<FQN 段链去叶段>/<叶段>.toml` 每元素一份、与 `<叶段>.md` 同目录伴生；`graph/` 与 `graph/model/` 整族退役；解析收面换 `models/**/*.toml` 递归；诊断 11 → 14（`multipleElementsInFile` / `misfiledElement` / `relationNotOwned`，全 halt 级）；写面自动寻址（`api::paths::element_path` 单点）、删除 = 真删文件（`cascade` 退役）、layout 只留 section 序、表头 `# <FQN>`、`EditErrorKind` 23 → 20；drift 覆盖面换 `models/**/*.toml`；相位锁并一条、拒串单模板、知识方位一段化；生成物 `ArchiDiagnosticKind` 14 值重生成。**契约先行已落盘**：协议 4 份（`api/mod.i.rs` / `dto.i.rs` / `edit/mod.i.rs` / `foundation/src/lib.i.rs`）+ 模块文档 9 份；仓库自身模型资产迁移与版本改动归后续/实现相位。
> **测试框架与测区（实测）**:
> - 后端 Rust workspace（`crates/core/archi` / `crates/core/foundation` / `crates/infra/agent`）：crate 内测试为同目录 sidecar `<源文件主干>_test.rs`，经父模块尾部 `#[cfg(test)] mod <名>_test;` 挂载；断言一律 `assert!` / `assert_eq!` 带中文失败消息；中文测试函数名由 `#![cfg_attr(test, allow(non_snake_case))]` 放行；`crates/core/archi` 无 `tempfile` dev-dep、自建 `std::env::temp_dir()` RAII `TempDir`，`crates/infra/agent` 用 `tempfile::TempDir`；源码自证用 `include_str!`（先剔 `//` / `///` / `//!` 起首行再计数）；`crates/core/archi/tests/{vocabulary_test,golden_test}.rs` + `tests/perf.rs` 为集成面（金样只经 `DESKTOP_GOLDEN_REWRITE=1` 重录），`tests/corpus/**` 为语料夹具。测试文件扩展名 `.rs`。
> - 前端 `packages/desktop/src`：`vite-plus/test`（`vp test`）——`describe` / `it` / `expect` / `vi` 自 `vite-plus/test` 导入；测试文件与源同目录、后缀 `*.test.ts` / `*.test.tsx`（中文标题）；`src/lib/ipc.test.ts` 以 `generatedSource()` / `zodLiteralsOf()` 读生成物文本断言值域与顺序。测试文件扩展名 `.ts` / `.tsx`。
> **契约资产核对（`design.md` 变更清单，`archi_detail` 实测；本相位已落盘）**:
> - 协议 4 份在盘且非空：`crates/core/archi/src/api/mod.i.rs`（2 op `element_path` / `is_fqn` + 31 具名类型）、`crates/core/archi/src/dto.i.rs`（36 具名类型、无 op）、`crates/core/archi/src/edit/mod.i.rs`（10 具名类型、无 op）、`crates/core/foundation/src/lib.i.rs`（13 op + 4 具名类型）。其余涉改模块协议在盘、本批零 diff：`archi/src/lib.i.rs`（仅 reexport `GeneratedFile` + 空 `Ops`）、`parse/mod.i.rs`（2 类型）、`graph.i.rs`（6 类型）、`drift/mod.i.rs`（3 op + 23 类型）、`infra/agent/src/lib.i.rs`（9 op + 11 类型）。`Desktop.GeneratedBindings` = `api = "none"`（显式无接口面）。
> - 模块文档 9 份在盘（`models/Backend/Core/Archi.md`、`Archi/{Api,Parse,Graph,Edit,Drift,Model}.md`、`Backend/Core/Foundation.md`、`Backend/Infra/AgentRuntime.md`，design 相位已落盘）；模型声明 `.dev-team/architecture/graph/model/02-backend-core.toml` 在盘含 `Graph → Foundation` 新边（proposal 相位落盘，`archi_detail` 读出）；契约资产全部先在盘，无缺失项。函数级 op 面按 `design.md` D-16 显式留白（见下条）。
> **一致性核对（契约面 ⇄ `design.md`，过程 3）**:
> - `Backend.Core.Archi.Api`：有效契约，**一致**。正向：`design.md` 新增 `element_path` ↔ `api/mod.i.rs` op `element_path(root: &Path, fqn: &str) -> Option<PathBuf>`（D-2 同形）；`is_fqn` 为既有 op。类型面零新增 / 修改（31 类型零 diff）。反向：协议本批新增条目只有 `element_path`（`design.md` 公共 API 表 + C3 + 修改文件表有说明）。
> - `Backend.Core.Foundation`：有效契约，**一致**。`archi_models_dir` / `archi_models_rel_dir` 语义修改 ↔ `foundation/src/lib.i.rs` 既有 op（doc 已换语义扩容版）；`archi_graph_*` 4 个删除条目与 2 段名常量在协议零命中（协议原有 3 条 `archi_graph_*` op 已删，D-10）。
> - `Backend.Core.Archi.Dto` / `Edit`：有效契约，**类型面一致**——`ArchiDiagnosticKind` 11 → 14（3 新变体置末）↔ `dto.i.rs`；`ElementSpec`（去 `file` / `create`）、`WriteOutcome`（`file: PathBuf` / `removed` / `write: Option<ModelWrite>` / 去 `reordered`）、`EditErrorKind` 20 值（三旧值零命中）↔ `edit/mod.i.rs`；`Reorder` / `DeleteSet` 删除 ↔ 协议已无。
> - **函数面留白（`design.md` D-16 明写「接口面留白 / 无可用契约」及原因；登记 `## 不可测试项 1`）**：`design.md`「公共函数 / API」表中下列 11 条修改条目在各模块协议中**无对应 op**（`parse/mod.i.rs` / `graph.i.rs` / `dto.i.rs` / `edit/mod.i.rs` 的 `trait Ops {}` 为空；`drift/mod.i.rs` 的 `trait Ops` 只有 3 条无关 op `load_config` / `drift_fix_scope` / `api_fix_scope`；协议本批零 diff；D-16 已声明这是显式留白而非「协议落后」的不一致）：`parse_dir`（`parse/mod.i.rs`）、`ModelGraph.diagnostics`（`graph.i.rs`）、`change_summary`（`dto.i.rs`）、`apply_element_spec` / `apply_relation_upsert` / `apply_relation_delete` / `plan_element_upsert` / `plan_element_delete` / `plan_relation_upsert` / `plan_relation_delete`（`edit/mod.i.rs`，含删除条目 `apply_element_delete` / `DeleteSet` 的落位一致）、`assets_hash`（`drift/mod.i.rs`）；`design.md`「工具面」表 3 行（`archi_element` 参数面 / 响应面、`archi_relation`）在 `infra/agent/src/lib.i.rs` 无对应 op / 具名类型（agent 工具定义在 `sdk/mount.rs` / `sdk/archi_tool.rs`，不属该协议声明的 lib 导出面）。**测试面取 `design.md` 现行设计**（函数条目落各自模块级章节并另起待测功能条目），协议 op 面缺口点名登记，MUST NOT 用协议静默替代或省略。
> - `Backend.Core.Archi`（包根）：`lib.i.rs` 只有 `#[allow(unused_imports)] pub use crate::api::api_gen::GeneratedFile;` + `trait Ops {}`（**无 op、无具名类型**）⇒ **无有效契约**；测试面退回 `design.md` 公共 API 表本组 + 类型定义表本组 + 修改文件表 + spec；缺口登记 `## 不可测试项 1`。
> - `Desktop.GeneratedBindings`：`api = "none"`（显式无接口面）⇒ 无有效契约；测试面取 `design.md` 修改文件表两行 + `desktop-archi-model`「消费面词汇集一致性对拍」与 `desktop-archi-drift`「outsidePath 无痕换代」场景；不补写 `.i.*`。
> - **取数面边界**：本相位未以 grep 源码导出 / 生成物替代契约面取数；协议键面以上 `archi_detail` 的 `assets.interface` 读数与协议文件直读为准；生成物只在用例观察面被读（`include_str!` / `generatedSource` / `readFileSync`）。
> **覆盖读数（`archi_detail`，9 组与 `design.md` 对齐说明一致）**: `Backend.Core.Archi` = `./packages/desktop/src-tauri/crates/core/archi/`（入口 `…/archi/src/lib.rs`）；`Backend.Core.Archi.Api` = `…/archi/src/api/`（入口 `…/api/mod.rs`）；`Backend.Core.Archi.Parse` = `…/archi/src/parse/`（入口 `…/parse/mod.rs`）；`Backend.Core.Archi.Graph` = `…/archi/src/graph.rs` + `graph_test.rs`（入口 `graph.rs`）；`Backend.Core.Archi.Dto` = `…/archi/src/dto.rs` + `dto_test.rs`（入口 `dto.rs`）；`Backend.Core.Archi.Edit` = `…/archi/src/edit/`（入口 `…/edit/mod.rs`）；`Backend.Core.Archi.Drift` = `…/archi/src/drift/`（入口 `…/drift/mod.rs`）；`Backend.Core.Foundation` = `./packages/desktop/src-tauri/crates/core/foundation/`（入口 `…/foundation/src/lib.rs`）；`Backend.Infra.AgentRuntime` = `./packages/desktop/src-tauri/crates/infra/agent/`（入口 `…/agent/src/lib.rs`）；`Desktop.GeneratedBindings` = `./packages/desktop/src/types/generated/`（**入口 `none`**、`api = none`）。
> **粒度判定（入口定单元 / 契约面与 `design.md` 公共 API 定测什么）**:

| `design.md` 分组 | 入口读数（`archi_detail`） | 契约面 / `design.md` 公共 API | 测试单元 | 测试文件落点 |
|---|---|---|---|---|
| `Backend.Core.Archi` | `…/archi/src/lib.rs`（path 有值、`absence = null`） | **无有效契约**（`lib.i.rs` 只有 reexport + 空 `Ops`，`## 不可测试项 1`）⇒ 测试面取 `design.md` 公共 API 表本组（根出口随动：`element_path` 增、`apply_element_delete` / `DeleteSet` / `Reorder` / `REORDER_BLOCKS_CAP` 删）+ 类型定义表本组 + 修改文件表 + `tests/**` 交接面 + spec | **模块级（恰一个章节）** | 入口同级 `…/archi/src/lib_test.rs` + `…/archi/tests/vocabulary_test.rs` / `golden_test.rs` / `perf.rs` |
| `Backend.Core.Archi.Api` | `…/archi/src/api/mod.rs`（path 有值、`absence = null`） | **有效契约**（`api/mod.i.rs`：2 op + 31 类型，一致性通过）⇒ op / 具名类型逐条 + `design.md` 公共 API 本组（`element_path` 新增） | **模块级（恰一个章节）** | 入口同级 `…/archi/src/api/mod_test.rs` + `…/api/paths_test.rs` / `check_test.rs` / `extract/mod_test.rs` |
| `Backend.Core.Archi.Parse` | `…/archi/src/parse/mod.rs`（path 有值、`absence = null`） | **有效契约**（`parse/mod.i.rs`：2 类型，零 op）⇒ 具名类型逐条 + `design.md` 公共 API（`parse_dir` 修改，模块面条目）+ C1 / spec | **模块级（恰一个章节）** | 入口同级 `…/archi/src/parse/mod_test.rs` + `…/parse/toml_test.rs` |
| `Backend.Core.Archi.Graph` | `…/archi/src/graph.rs`（path 有值、`absence = null`） | **有效契约**（`graph.i.rs`：6 类型，零 op）⇒ 具名类型逐条 + `design.md` 公共 API（`ModelGraph.diagnostics` 修改，模块面条目）+ C1 / spec | **模块级（恰一个章节）** | 入口同级 `…/archi/src/graph_test.rs` |
| `Backend.Core.Archi.Dto` | `…/archi/src/dto.rs`（path 有值、`absence = null`） | **有效契约**（`dto.i.rs`：36 类型，零 op）⇒ 具名类型逐条 + `design.md` 公共 API（`change_summary` 修改，模块面条目）+ C2 / spec | **模块级（恰一个章节）** | 入口同级 `…/archi/src/dto_test.rs` |
| `Backend.Core.Archi.Edit` | `…/archi/src/edit/mod.rs`（path 有值、`absence = null`） | **有效契约**（`edit/mod.i.rs`：10 类型，零 op）⇒ 具名类型逐条 + `design.md` 公共 API 本组（`apply_*` / `plan_*` 7 行修改 + `apply_element_delete` 删除；模块面条目）+ 类型定义表（`ElementSpec` / `WriteOutcome` / `EditErrorKind` / `Reorder` / `DeleteSet`）+ 修改文件表 + spec | **模块级（恰一个章节）** | 入口同级 `…/archi/src/edit/mod_test.rs` + `…/edit/layout_test.rs` / `messages_test.rs` |
| `Backend.Core.Archi.Drift` | `…/archi/src/drift/mod.rs`（path 有值、`absence = null`） | **有效契约**（`drift/mod.i.rs`：3 op + 23 类型，零 diff）⇒ op / 具名类型逐条 + `design.md` 公共 API（`assets_hash` 修改，模块面条目）+ C5 / spec | **模块级（恰一个章节）** | 入口同级 `…/archi/src/drift/mod_test.rs` + `…/drift/report_test.rs` / `config_test.rs` / `fact_test.rs` |
| `Backend.Core.Foundation` | `…/foundation/src/lib.rs`（path 有值、`absence = null`） | **有效契约**（`foundation/src/lib.i.rs`：13 op + 4 类型，一致性通过）⇒ op / 具名类型逐条 + `design.md` 公共 API 本组（`archi_models_*` 语义修改 + `archi_graph_*` 4 行删除）+ C4 / spec | **模块级（恰一个章节）** | 入口同级 `…/foundation/src/lib_test.rs`（模块级落点，见 `## 不可测试项 2`）+ `…/foundation/src/layout/mod_test.rs`（既有随动） |
| `Backend.Infra.AgentRuntime` | `…/agent/src/lib.rs`（path 有值、`absence = null`） | **有效契约**（`infra/agent/src/lib.i.rs`：9 op + 11 类型，零 diff）⇒ op / 具名类型逐条 + `design.md`「工具面」表 + 公共 API 本组（无行）+ 修改文件表（`archi_tool.rs` / `mount.rs` / `archi_knowledge.rs` / `archi-knowledge.md` / `compose.rs` / `protect/reason.rs` / `preclose.rs`）+ C6 / C7 + spec | **模块级（恰一个章节）** | 入口同级 `…/agent/src/lib_test.rs` + `…/sdk/archi_tool_test.rs` / `sdk/mount_test.rs` / `archi_knowledge_test.rs` / `compose_test.rs` / `sdk/preclose_test.rs` / `sdk/protect/reason_test.rs` / `sdk/protect/mod_test.rs` / `sdk/protect/rules_test.rs` / `sdk/loop_test.rs` / `sdk/runner_test.rs` / `sdk/archi_drift_view_test.rs` |
| `Desktop.GeneratedBindings` | **`entry = "none"`**（显式无入口，`absence = "disabled"`）；`api = "none"` | 无接口面（`api = none`）⇒ 测试面取 `design.md` 修改文件表两行（`bindings.ts` / `bindings.zod.ts` 重生成）+ 生成物公开导出（`ArchiDiagnosticKind` 值域）+ spec | **文件级（降级；显式无入口）：2 章** | `…/types/generated/bindings.ts` → `…/src/lib/ipc.test.ts`；`bindings.zod.ts` → 同 |
| `### 无归属` | — | 无 | **无独立测试单元**（模型声明 `.dev-team/architecture/graph/model/02-backend-core.toml` / 9 份模块文档 / `packages/desktop/package.json` 无单元测试落点；`packages/desktop/src/lib/ipc.test.ts` 是测试文件——已列 `Desktop.GeneratedBindings` 两章右侧，见 `## 不可测试项 8`） | — |

> **测试面与落点的唯一表达**: 入口已声明的 9 个模块（`Backend.Core.Archi` / `Api` / `Parse` / `Graph` / `Dto` / `Edit` / `Drift`、`Backend.Core.Foundation`、`Backend.Infra.AgentRuntime`）**各恰一个**模块级章节，各章右侧首项为入口同级测试文件（`lib_test.rs` / `api/mod_test.rs` / `parse/mod_test.rs` / `graph_test.rs` / `dto_test.rs` / `edit/mod_test.rs` / `drift/mod_test.rs` / `foundation/src/lib_test.rs` / `agent/src/lib_test.rs`；`Foundation` 的既有 `layout/mod_test.rs` 同列该章右侧、随动不另立章）：Module 内的所有修改 / 新增文件（`lib.rs` / `lib.i.rs` / `api/paths.rs` / `api/mod.rs` / `parse/toml.rs` / `dto.rs` / `edit/layout.rs` / `edit/messages.rs` / `edit/warnings.rs` 零改 / `drift/report.rs` / `foundation/layout/mod.rs` / `sdk/*.rs` / `compose.rs` / `sdk/protect/reason.rs` / `sdk/preclose.rs` / `archi_knowledge.rs` / `archi-knowledge.md` 等）**MUST NOT** 另立文件级章节，登记在 `## 间接覆盖`；修改既有测试文件全部出现在各章右侧（`paths_test.rs` / `check_test.rs` / `extract/mod_test.rs` / `toml_test.rs` / `layout_test.rs` / `messages_test.rs` / `drift/*_test.rs` / `sdk/*_test.rs` / `archi_knowledge_test.rs` / `compose_test.rs` / `.../protect/{mod,rules,reason}_test.rs` / `loop_test.rs` / `runner_test.rs` / `archi_drift_view_test.rs` / `tests/vocabulary_test.rs` / `tests/golden_test.rs` / `tests/perf.rs` / `packages/desktop/src/lib/ipc.test.ts`）。`Desktop.GeneratedBindings`（`entry = "none"`）**零模块级章节**，按文件级降级登记两章（左侧写源文件路径）；本变更**无「无测试变更」模块**——每个涉改模块均有既有断言随动或新增用例（`edit/warnings_test.rs` 属零改动文件、不入右侧清单）。
> **降级说明（合法状态，不是终态）**: `Desktop.GeneratedBindings` 的 `entry = "none"` 是模型显式声明（`absence = disabled`）⇒ 文件级（降级）、`api = none` ⇒ 无契约面，测试面取 `design.md` 修改文件表 + 生成物公开导出（`ArchiDiagnosticKind` 值域）；本相位 MUST NOT 自行补模型声明或补写 `.i.*`。本变更不属 test-only 补测（公开面有新增行为）。
> **范围越界面**: proposal `### 涉及模块` 列 9 组；`### 禁止修改模块` 5 组（`Backend.Core.Archi.Scan` / `Resolve`·`Trace`·`Search`·`Suggest`·`Relation`·`Tree`·`Diff` / `Backend.Shell` / `Backend.Infra.ArchiRuntime` / `Desktop.Views.Architecture`）零测试单元（`## 不可测试项 10`）；其测试夹具旧引用（Q-1 / Q-2）不越权改写（`## 不可测试项 4` / `5`）。
> **迭代类型词汇**: `新增`（本变更引入的断言面）/ `修改`（既有断言换面、同批随动）/ `回归`（断言语义不变的对照与零改动反向锚）。**路径类型词汇**: `正向` / `边界` / `异常` / `回归`。
> **边界 / 异常系统化映射**: 各章 `#### 用例` 对参数类型逐类布边界——`str`（`""` / 超长 >1000 字符 / `\n`·`\0`·emoji / `None`）、`Path`（空 / 相对 / 尾分隔符 / 不存在根 / 超长）、`list`（`[]` / 单元素 / 超大 / `None`）、`dict`（`{}` / 缺必填字段 / 多余键 / `None`）、`Optional[T]`（`None` 与越界合并）、`Enum`（每个枚举值 + 非法值拒绝）、`bool`（true / false）、`int`（0 / 1 / 大值 / 未知位置 0 行）；无 `float` 参数面。

---

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 11 条 AC（AC-1…AC-11）；每条都必须在此出现；内部文件不进本列，由 `## 间接覆盖` 承接。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|---|---|---|
| AC-1 | **解析**：`parse_dir` 只扫 `<archi_models_dir>/**/*.toml`（递归、repo 相对路径字典序）；`<archi_dir>/graph/model/` 下 `.toml` 不再被读（不双扫）；`models/` 缺席或零 toml ⇒ 空模型零诊断 | `Backend.Core.Archi.Parse`（模块级：`parse/mod_test.rs` 的 `parse_dir` 行 / `parse/toml_test.rs`）；`Backend.Core.Archi.Graph`（`graph_test.rs` 的 `misfiledElement` 期望路径经 `archi_models_rel_dir` 行）；`Backend.Core.Archi.Drift`（`drift/mod_test.rs` 的 `model_files` 不读 `graph/model` 行） |
| AC-2 | **诊断 14 值**：`DiagnosticKind::ALL` 长度 14 且与 `as_str` 逐值对拍；`multipleElementsInFile` 出自 parse 层（第 2 个元素表头位置、message 列全部 FQN）；`misfiledElement` / `relationNotOwned` 出自 `graph.rs::diagnostics()` 且居输出序前两位；三条均 halt 级；`graph.rs::diagnostics()` 输出序固定八类 | `Backend.Core.Archi.Parse`（`parse/toml_test.rs` 的 `multipleElementsInFile` 行）；`Backend.Core.Archi.Graph`（`graph_test.rs` 的 `misfiledElement` / `relationNotOwned` / 八类固定序行）；`Backend.Core.Archi.Dto`（`dto_test.rs` 的 `ArchiDiagnosticKind` 14 值与 `ALL` 行）；`Backend.Core.Archi`（`tests/vocabulary_test.rs` 词表对拍行）；`Desktop.GeneratedBindings`（两文件级章：14 值 union / zod literal 同序） |
| AC-3 | **写面自动寻址**：新建元素落 `models/<FQN 段链>/<叶段>.toml`（经 `api::paths::element_path` 单点）；`file` / `create` 不再是 `archi_element` 参数；既有元素仍落 `element.file`；`is_single_model_file_name` 退役；`FqnInvalid` 拦 `/`、`\`、空段 | `Backend.Core.Archi.Api`（`api/mod_test.rs` / `api/paths_test.rs` 的 `element_path` 行）；`Backend.Core.Archi.Edit`（`edit/mod_test.rs` 的自动寻址 / `FqnInvalid` / `check_target` 行）；`Backend.Infra.AgentRuntime`（`sdk/archi_tool_test.rs` / `sdk/mount_test.rs` 的参数面零 `file` / `create` 行）；`Backend.Core.Archi`（`lib_test.rs` 根出口 `element_path` 行） |
| AC-4 | **删除**：`archi_element(action = "delete")` 恒为真删文件（`WriteOutcome { file, removed, write: Option<ModelWrite> }`）；响应 `hash = null`；阻塞只看子元素 / 入边（`DeleteHasRelations` 判据句改「被入边引用」）；`cascade` 参数、`CascadeCrossFile`、`apply_element_delete`、`DeleteSet`、`cascade_set`、`collect_subtree` 零命中；空目录不删 | `Backend.Core.Archi.Edit`（`edit/mod_test.rs` 的 `plan_element_delete` 行 / `messages_test.rs` 的 `EditErrorKind` 20 值行）；`Backend.Infra.AgentRuntime`（`sdk/archi_tool_test.rs` 删除臂 `hash: null` / `commit` remove 分支行）；`Backend.Core.Archi`（`lib_test.rs` 根出口退役名零命中行 + `tests/vocabulary_test.rs` 旧值零命中行） |
| AC-5 | **布局序与表头**：`layout` 仅保留 section 序（元素区前、关系区后）；`Reorder` / `reordered` / `REORDER_BLOCKS_CAP` / LCS 零命中；新文件表头恒 `# <FQN>`；`backfill_header_counts` / `header_block_end` / `digit_end` 退役 | `Backend.Core.Archi.Edit`（`edit/layout_test.rs` 的 section 序行 + `edit/mod_test.rs` 的表头 / 存量括号保留 / 退役名零命中行）；`Backend.Core.Archi`（`lib_test.rs` 出口面 `Reorder` / `REORDER_BLOCKS_CAP` 零命中行） |
| AC-6 | **错误面**：`EditErrorKind` 恰 20 值（`ALL` 与 `criterion()` 同步）；`CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid` 零命中 | `Backend.Core.Archi.Edit`（`edit/messages_test.rs` 的 20 值 / 对拍 / 三旧词零命中行）；`Backend.Core.Archi`（`tests/vocabulary_test.rs` 的 `EditErrorKind::ALL` 20 值行） |
| AC-7 | **布局**：4 个 `archi_graph_*` 函数与 2 个段名常量在产品源码与 `lib.i.rs` 契约条目零命中；`archi_models_dir` / `archi_models_rel_dir` 返回值不变、语义扩容为「模型 + 契约同目录」 | `Backend.Core.Foundation`（模块级：`foundation/src/lib_test.rs` 的 `archi_graph_*` 零命中 / `archi_models_*` 返回值与语义行；`layout/mod_test.rs` 既有断言随动）；`Backend.Core.Archi.Api`（`api/mod_test.rs` 的 `element_path` 落点经 `archi_models_dir` 行）；`Backend.Core.Archi`（`lib_test.rs` 出口面零旧词行） |
| AC-8 | **drift**：`model_hash` 覆盖 `models/**/*.toml`；`assets_hash` 覆盖面含 `.toml`（改任一元素 toml 即变）；`file_hash` / `file_hash_of` 语义不变 | `Backend.Core.Archi.Drift`（`drift/mod_test.rs` 的 `model_files` / `model_hash` / `assets_hash` 行 + `drift/report_test.rs` 回归）；`Backend.Core.Archi`（`tests/golden_test.rs` 的 `modelHash` 金样重录行） |
| AC-9 | **锁面与知识**：`model_write_lock` 挂锁格恰一条 `**/{archi_models_rel_dir}/**`、单份拒串模板；preclose `touched` 单前缀；知识文本目录方位并成一段、冷启动句去 `file` / `create` | `Backend.Infra.AgentRuntime`（模块级：`compose_test.rs` 挂锁格行 / `sdk/protect/reason_test.rs` 单模板行 / `sdk/preclose_test.rs` 单前缀行 / `archi_knowledge_test.rs` 方位一段与冷启动句行 / `sdk/mount_test.rs` 描述面行） |
| AC-10 | **生成物与前端**：`bindings:export` 重生成后 `ArchiDiagnosticKind` 14 值与执行期 `ALL` 一致；前端长度锚与 `modelFile` 假数据随动 | `Desktop.GeneratedBindings`（文件级两章：`bindings.ts` / `bindings.zod.ts` → `packages/desktop/src/lib/ipc.test.ts` 的 14 值 / 顺序 / 长度锚行）；前端 `Desktop.Views.Architecture` 的 `modelFile` 假数据属禁止修改模块（Q-2，见 `## 不可测试项 5`） |
| AC-11 | **节拍**：代码零迁移器、零双扫 / 兼容分支；门禁相关代码零改动；资产后补前仓库自身模型读数为空是预期 | 无直接测试单元（静态 / 人工读数，见 `## 不可测试项 7`）；零双扫的负向断言落 `Backend.Core.Archi.Parse` 的 `parse_dir` 不读 `graph/model` 行与 `Backend.Core.Archi.Drift` 的 `model_files` 行；门禁零改动为静态读数 |

> **覆盖方式归处（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）**:
> - AC-1 → `Backend.Core.Archi.Parse` 章 `parse_dir()` 行（递归 / 只收 `.toml` / 不双扫 `graph/model` / 缺席与零 toml / 字典序 / `duplicateElement` / `modelFile` 回填）；`Backend.Core.Archi.Graph` 章 `misfiledElement` 与 `relationNotOwned` 行。
> - AC-2 → `Backend.Core.Archi.Parse` 章 `multipleElementsInFile` 行；`Backend.Core.Archi.Graph` 章 `ModelGraph.diagnostics()` 八类固定序 + 两条新判据行；`Backend.Core.Archi.Dto` 章 `ArchiDiagnosticKind` 行；`Backend.Core.Archi` 章 `tests/vocabulary_test.rs` 行；`Desktop.GeneratedBindings` 两章 `ArchiDiagnosticKind` 行。
> - AC-3 → `Backend.Core.Archi.Api` 章 `element_path()` / `is_fqn()` 行；`Backend.Core.Archi.Edit` 章新建寻址 / 既有落 `element.file` / `FqnInvalid` 行；`Backend.Infra.AgentRuntime` 章 `archi_element` 参数面行；`Backend.Core.Archi` 章根出口行。
> - AC-4 → `Backend.Core.Archi.Edit` 章 `plan_element_delete()` 行 + `EditErrorKind` 行 + `WriteOutcome` 行；`Backend.Infra.AgentRuntime` 章删除臂 / `commit` remove 分支 / 阻塞行；`Backend.Core.Archi` 章退役名零命中行。
> - AC-5 → `Backend.Core.Archi.Edit` 章 `layout::normalize()` 行 + 表头 / 存量括号保留行 + 退役名零命中行。
> - AC-6 → `Backend.Core.Archi.Edit` 章 `EditErrorKind()` / `messages_test.rs` 行；`Backend.Core.Archi` 章词汇行。
> - AC-7 → `Backend.Core.Foundation` 章 `archi_models_dir()` / `archi_models_rel_dir()` / 退役族零命中行；`Backend.Core.Archi.Api` 章 `element_path` 共用 `archi_models_dir` 行。
> - AC-8 → `Backend.Core.Archi.Drift` 章 `assets_hash()` / `model_files` / `model_hash` 行；`Backend.Core.Archi` 章 golden 行。
> - AC-9 → `Backend.Infra.AgentRuntime` 章挂锁格 / 单模板 / 单前缀 / 知识方位 / 冷启动句 / 描述面行。
> - AC-10 → `Desktop.GeneratedBindings` 两文件级章；`packages/desktop/src/lib/ipc.test.ts` 同时为两章右侧。
> - AC-11 → `## 不可测试项 7` 的静态读数；负向断言落 `Parse` / `Drift` 章。
> 契约面全覆盖自检见各章 `#### 待测功能` 与 `#### 用例` 的逐条对应（每个 op / 具名类型至少一行用例）。

---

## 单元测试

### Backend.Core.Archi -> packages/desktop/src-tauri/crates/core/archi/src/lib_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs / packages/desktop/src-tauri/crates/core/archi/tests/perf.rs

**粒度判定**：入口已声明（`packages/desktop/src-tauri/crates/core/archi/src/lib.rs`，`resolvedEntry.path` 有值、`absence = null`、`problem = null`）⇒ **模块级**、恰一个章节；模块内文件（`lib.rs` / `lib.i.rs` / `parse/toml.rs` / `graph.rs` / `dto.rs` / `edit/mod.rs` / `edit/layout.rs` / `edit/messages.rs` / `drift/mod.rs` / `drift/report.rs` / `api/paths.rs` / `api/mod.rs` / `src/validate/*.rs` 等）**不另立文件级章节**，登记 `## 间接覆盖`；右侧含 `design.md` 修改文件表明列的四份测试面文件（`src/lib_test.rs` 入口同级 + `tests/vocabulary_test.rs` / `tests/golden_test.rs` / `tests/perf.rs`），`tests/corpus/**` 语料随 `golden_test.rs` 用例行承接（不单列内部文件行）。

**测试面**：`lib.i.rs` 仅 `#[allow(unused_imports)] pub use crate::api::api_gen::GeneratedFile;` + `trait Ops {}`（无 op、无具名类型）⇒ **无有效契约**（`## 不可测试项 1`）；按过程 3 / 4b 测试面取 `design.md` 公共 API 表（根出口面：`element_path` 增、`apply_element_delete` / `DeleteSet` / `Reorder` / `REORDER_BLOCKS_CAP` 删；`plan_*` / `apply_*` 再导出随动）+ 类型定义表本组 + 修改文件表（`lib.rs` / `lib_test.rs` / `tests/**`）+ C9 + AC-2 / AC-4 / AC-5 / AC-6 / AC-8 / AC-10 + spec。

**用例分配**：

| 测试文件 | 承载的用例 |
|---|---|
| `src/lib_test.rs`（改 + 新） | 根出口面（`element_path` 在位、退役名零命中）、出口 `apply_*` 返回 `Result<String, EditError>`、`plan_*` 根出口签名回归、既有夹具随动（`archi_graph_model_dir` / `ElementSpec { file }` 去）、`lib.i.rs` 零改自证、契约资产读盘核对 |
| `tests/vocabulary_test.rs`（改） | 三面词汇对拍（`DiagnosticKind::ALL` 14 值 + `as_str` 逐值、全词汇语料含 3 新坏点、`EditErrorKind::ALL` 20 值、知识文本只承载 `kind` / `api`、五组与契约判据词汇互不混装） |
| `tests/golden_test.rs`（改 + 新增语料行） | 语料换形（每元素一文 + 目录镜像 FQN）、新诊断金样、`modelHash` 金样重录 |
| `tests/perf.rs`（改） | 300 元素 / 300 文件夹具与阈值重测 |

#### 待测功能

- `element_path()`（根出口）: `pub use api::paths::{api_path, api_rel, element_path, is_fqn}` 增 `element_path`（AC-3 / AC-7）
- `apply_element_spec()`（根出口）: 纯函数写回，返回 `Result<String, EditError>`（去 `Reorder`）
- `apply_relation_upsert()`（根出口）: 同上
- `apply_relation_delete()`（根出口）: 同上
- `plan_element_upsert()`（根出口）: 新建落 `element_path(root, fqn)`、既有落 `element.file`；无 `file` / `create` 前置
- `plan_element_delete()`（根出口）: 去 `cascade` 参数；阻塞 = 子元素 ∪ 入边；真删文件（`removed: true`、`write: None`）
- `plan_relation_upsert()`（根出口）: 新增关系落 `element_path(root, from)`；既有 `(from, to)` 走声明文件
- `plan_relation_delete()`（根出口）: 落点 = 既有 `(from, to)` 声明文件
- `apply_element_delete()`（删除）: 整件退役（根出口零命中）
- `DeleteSet()`（删除）: 整件退役（根出口零命中）
- `Reorder()`（删除）: 整件退役（`REORDER_BLOCKS_CAP` 连带；根出口零命中）
- `tests/vocabulary_test.rs 三面词汇对拍`: `DiagnosticKind::ALL` 14 值与 `as_str` 逐值；全词汇语料（`kind` 三值 / `api` 两态 / 14 诊断各一坏点 / 边标记四值 / 节点标记两值）；进程内诊断集 / `archi_detail` 响应 / IPC DTO 三面词汇集相等；知识文本只承载 `kind` 与 `api`（十四结构诊断词零命中）；`EditErrorKind::ALL` 20 值与三旧词零命中
- `tests/golden_test.rs 语料换形`: `tests/corpus/**` 每元素一文 + 目录镜像 FQN（36 个 toml 中 23 个多元素已拆）；新诊断金样落点（`multipleElementsInFile` / `misfiledElement` / `relationNotOwned`）；22 份含 `modelHash` 的 golden 重录（`DESKTOP_GOLDEN_REWRITE=1`）
- `tests/perf.rs 300 元素 / 300 文件`: 每元素一份 toml 的夹具与阈值重测（`archi_graph_model_dir` 引用随动）
- `lib.i.rs（协议零改）`: 仅 reexport `GeneratedFile` + 空 `Ops`——无 op / 具名类型（无有效契约，测试面缺口见 `## 不可测试项 1`）
- `契约资产读盘核对（`### 无归属` 模块文档 9 份）`: `Archi.md` 布局与十四类措辞 / `Archi/Api.md` `element_path` 单点 / `Parse.md` 递归收面与 parse 自实现一 / `Graph.md` 前置两条 / `Edit.md` 自动寻址与真删文件 / `Drift.md` 覆盖面 / `Model.md` 十四类 / `Foundation.md` 目录清单 / `AgentRuntime.md` 共识

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `element_path()` 根出口在位 | 正向 | `lib.rs` 出口 `pub use api::paths::{api_path, api_rel, element_path, is_fqn}` 含 `element_path` 且可命名调用（`crate::element_path(root, "Backend.Core.Auth")` 返回 `Some("…/models/Backend/Core/Auth.toml")`） | 新增 |
| 根出口退役名零命中 | 异常 | `lib.rs` 出口面与源码零 `apply_element_delete` / `DeleteSet` / `Reorder` / `REORDER_BLOCKS_CAP`（`include_str!` 剔注释行计数 + `pub use edit::{…}` 块内逐名断言） | 修改 |
| `apply_element_spec()` / `apply_relation_upsert()` / `apply_relation_delete()` 返回 `Result<String, EditError>` | 正向 | 三函数编译期类型锚定（去 `Reorder` 元组）；既有调用点随动后重跑既有断言（写回保留注释、三态、键序） | 修改 |
| `plan_element_upsert()` / `plan_element_delete()` / `plan_relation_upsert()` / `plan_relation_delete()` 根出口签名回归 | 回归 | 四函数根出口可命名、签名不变；`plan_element_delete(root, fqn, expect)` 三参形态（去 `cascade`）；`plan_element_upsert` / `plan_relation_upsert` / `plan_relation_delete` 既有签名逐参在位 | 修改 |
| `tests/vocabulary_test.rs` `DiagnosticKind::ALL` 14 值 | 正向 | `ALL.len() == 14`；`as_str` 逐值唯一且与语料词一致；三新词 `multipleElementsInFile` / `misfiledElement` / `relationNotOwned` 置末（旧 11 相对序不变）；`outsidePath` 在案、`entryOutsidePath` 零命中 | 修改 |
| `vocabulary_test` 全词汇语料 | 正向 | 语料含 14 类诊断各一坏点（3 新坏点：单文件两元素 / 文件身份错位 / 出边不在 from 文件）、`kind` 三值、`api` 两态、边标记四值、节点标记两值；`domain` 零命中；不含「文档诊断」条目 | 修改 |
| `vocabulary_test` 三面词汇集相等 | 正向 | 同一语料经进程内诊断集 / `archi_detail` 响应 / IPC DTO 投影三面词汇集相等；缺失项使测试失败并点名缺失词汇 | 修改 |
| `vocabulary_test` 新增词汇未同步即红 | 异常 | 从语料删坏点或删 `ALL` 一项 → 词汇对拍失败（不静默通过） | 修改 |
| `vocabulary_test` 知识文本只承载 `kind` 与 `api` | 异常 | 架构会话知识文本（`source = "archi"` preamble）：十四结构诊断线词零命中；`kind` 三值 / `api` 两态语义在场；`domain` / `INDEX.toml` 零命中 | 修改 |
| `vocabulary_test` `EditErrorKind::ALL` 20 值 | 正向 | 恰 20 值；`CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid` 零命中；与 `criterion()` 逐值对拍仍成立 | 修改 |
| `tests/golden_test.rs` 语料每元素一文 | 正向 | `tests/corpus/**` 每个 `.toml` 恰 1 个 `[element."…"]` 表、目录镜像 FQN（路径派生 == FQN）；既有 36 toml 中多元素 23 个已拆分；解析零 `multipleElementsInFile` / 零 `misfiledElement` | 修改 |
| `golden_test` 新诊断金样 | 正向 | 新诊断（`multipleElementsInFile` / `misfiledElement` / `relationNotOwned`）金样落点生成 / 比对（`DESKTOP_GOLDEN_REWRITE=1` 重录） | 新增 |
| `golden_test` `modelHash` 金样重录 | 边界 | 22 份含 `modelHash` 的 golden 按新收面（`models/**/*.toml`）重录；同盘两跑 `modelHash` 逐字相同 | 修改 |
| `tests/perf.rs` 300 元素 / 300 文件 | 边界 | 夹具改为每元素一份 toml（300 文件、目录镜像 FQN）；`archi_graph_model_dir` 引用换 `archi_models_dir`；阈值按实测重定且全量判定 p95 不越新硬线 | 修改 |
| `lib_test.rs` 既有夹具随动 | 回归 | `TempDir::write_model` 夹具改 `archi_models_dir` 派生路径（按 FQN 分段）；`ElementSpec { file / create }` 字面量去；`plan_relation_upsert` 调用点随动后既有断言全绿 | 修改 |
| `lib_test.rs` `lib.i.rs` 零改自证 | 回归 | `lib.i.rs` 只余 `GeneratedFile` reexport + 空 `Ops`（无 op / 无具名类型）；`lib.rs` 的 `#[path = "lib.i.rs"]` 接线与 `pub use api_gen::*;` 逐字在位 | 回归 |
| `element_path()` 根出口参数边界 | 边界 | FQN = `""`（空串）/ `"."` / `"App..Auth"` / `"App/Auth"` / `"App\\Auth"` → `None`（与 `api::paths::element_path` 同值）；超长合法 FQN（1200 字符段链）→ `Some` 且段链逐段映射无截断；emoji / 空格 FQN → `is_fqn` 放行 `Some`；root 为空 `Path::new("")` / 尾分隔符 / 不存在根 → 纯推导正常返回 | 新增 |
| `apply_*()` 根出口空源与坏源边界 | 异常 | 源 `""` / 仅空白 / 无 `[element]` 表 → `Err`（`SourceParseFailed` / `ElementTableMissing`），零文本产出；超长源（>1000 行注释 + 表）→ `Ok` 且逐行保留 | 新增 |
| `plan_*()` 根出口字符串与可选值边界 | 边界 | `fqn = ""` → 删除臂 `ElementNotFound`、新建臂 `FqnInvalid`；`from` / `to` = `""` → `RelationEndpointMissing`；`expect = Some("")` / `Some("sha256:错值")` → `ExpectMismatch`，`None` → 不校验；`relations = []` → 四计数全 0 | 新增 |
| `vocabulary_test` 非法词汇与非法枚举值拒绝 | 异常 | 未知线词（`""` / `"unknownKind"` / 大小写错写 `"Misfiledelement"` / 旧词 `"entryOutsidePath"` / `"ambiguousOwner"`）与数字型 JSON 值反序列化 → `Err`（不静默回落缺省）；`EditErrorKind` 三旧词反序列化拒绝 | 新增 |
| `golden_test` 空模型与规模边界 | 边界 | `models/` 缺席 / 零 toml 的空模型金样（零元素零诊断）；三新诊断坏点金样与既有八类坏点金样同批；`modelHash` 空模型确定摘要、两跑逐字相同 | 新增 |
| `tests/perf.rs` 规模边界 | 边界 | 0 元素 / 1 元素 / 300 元素（300 文件）三规模夹具；阈值按实测重定且三规模均不越硬线；`archi_graph_model_dir` 引用零命中 | 新增 |
| `lib_test.rs` 超长与特殊字符边界 | 边界 | 1200 字符合法 FQN 落盘路径逐段映射（不截断）；含 emoji / 空格 FQN 新建臂放行（`is_fqn` 三条判据）；含 `\n` / 引号 / 方括号 / `#` → `FqnInvalid` 零落盘 | 新增 |
| 契约资产读盘核对（`### 无归属` 模块文档 9 份） | 回归 | 逐份读盘：`Archi.md`「十四类」+「每元素一份」措辞、`Api.md` `element_path` 单点、`Parse.md` 递归 + parse 自实现一、`Graph.md` `misfiledElement` / `relationNotOwned`、`Edit.md` 自动寻址 + 真删文件（零 cascade / `REORDER_BLOCKS_CAP`）、`Drift.md` 覆盖面、`Model.md` 十四类、`Foundation.md` 目录名清单去 `graph` / `model`、`AgentRuntime.md` 共识 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统（`TempDir` 真实盘） | `std::env::temp_dir()` 自建 RAII `TempDir` 落真实 `models/**` 树（每元素一份）；目录缺席 / 零 toml / 多元素 / 错位文件各用独立临时根；「零写入」以调用前后字节比对断言 | 根出口 `element_path` / `plan_*` 行 |
| 无（纯函数面） | 纯函数入参以字符串 / 结构体内存构造（`apply_*` 无 fs）；`vocabulary_test` / `golden_test` 的语料为静态文件与 `include_str!` | 词汇 / 金样 / 词表行 |
| 无时钟 / 无网络 / 无子进程 | 所有路径为相对或临时根锚定；不 mock 生成物（生成物只在观察面读） | 全部 describe |

### Backend.Core.Archi.Api -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs / packages/desktop/src-tauri/crates/core/archi/src/api/extract/mod_test.rs

**粒度判定**：入口已声明（`…/archi/src/api/mod.rs`）⇒ **模块级**、恰一个章节；`api/paths.rs` / `api/mod.rs` / `api/mod.i.rs` 为模块内文件，登记 `## 间接覆盖`；右侧含入口同级 `api/mod_test.rs` 与 `design.md` 修改文件表明列的三份随动测试（`api/paths_test.rs` / `api/check_test.rs` / `api/extract/mod_test.rs`）。

**测试面**：`api/mod.i.rs` 有效契约（2 op：`element_path`（新增）/ `is_fqn`；31 具名类型）——与 `design.md` 一致性核对通过（`## 结论` 见文首）。按过程 4b 取 `archi_detail` 接口面：**2 个操作与 31 个具名类型逐个映射为 `#### 待测功能` 条目**，每条在 `#### 用例` 至少一行；本次变更的模块内面（`design.md` 公共 API 表本组 `element_path` 新增 + 修改文件表 + C3 + spec）另起条目。**用例条件**取 `design.md` C3 / D-2 / D-6 + `desktop-archi-api` delta 场景 + `desktop-archi-model`「新建元素自动寻址」场景。

#### 待测功能

- `element_path()`: 元素模型文件派生单点 `<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`；`is_fqn` 不过 → `None`；与 `contract_path` 共用 `dir_segments` / `leaf_name`
- `is_fqn()`: FQN 形态判据——非空、不含路径分隔符与盘符前缀、无空段
- `ExportKind()`: 导出面类别（Class / Function / Type）
- `ModuleRef()`: 透传目标三项事实（Rust 模块路径 / TS specifier / 是否公共边界）
- `Position()`: 类型位置词汇唯一落点（Param / Return / Field）
- `Ancestor()`: 一条继承边（namespace + name）
- `ApiCheckInput()`: 判据求值入参（全部借用的只读视图）
- `ApiError()`: 接口面错误面（Io / Contract / Element / Syntax）
- `ApiMeta()`: 接口判据生成载元（tool_version / common_digest）
- `ApiParam()`: 单参数（name / ty / optional）
- `ApiSnapshot()`: 一次装载的只读快照（protocols / protocol_rel / symbols / doc_present / wired）
- `ApiSymbol()`: 候选代码符号（实现导出集与协议声明集共用形态）
- `ApiSymbolKind()`: 代码符号形态（Type / Trait / Enum / Function）
- `ApiType()`: 归一后的逻辑类型（十值，含 Unknown）
- `ArtifactWriter()`: 生成物写盘端口纯类型（crate 内零写盘）
- `EntryForm()`: 入口形态三值（Crate / SubdirModule / SingleFile）
- `EntryProblem()`: 入口不可用理由二值（Malformed / NotOnDisk）
- `EntryState()`: 入口解析结论三态（Resolved / Invalid / Absent）
- `ExportSurface()`: 单文件导出面（symbols / named / star / declarations / imports / default_declaration）
- `GeneratedFile()`: 应生成物内存载体（path / content）
- `GeneratedKind()`: 生成物种类二值（Rust / TypeScript）
- `HeaderSlots()`: 头注释槽位（fqn / entry / stem / language）
- `ImportBinding()`: 一条顶层 import 绑定
- `Language()`: 源文件语言三值（Rust / TypeScript / Unknown）
- `NamedExport()`: 一条具名 re-export
- `ProtocolAddress()`: 一条协议地址（fqn / path / rel / slots）
- `ProtocolImport()`: 协议里一条 `use` / `import` 事实（红线两闸输入）
- `ProtocolReexport()`: 协议里一条 reexport
- `ProtocolSet()`: 协议声明集（symbols / reexports / imports / witnessed / constructor_claimed）
- `StarExport()`: 一条通配 re-export
- `SymbolFace()`: 符号导出类型轴（Type / Value / Both）
- `TypeDecl()`: 顶层 class / interface 声明继承元数据
- `Visibility()`: 可见性四值（External / CrateOnly / Unused / TestOnly）
- 模块内面 `element_path` 逐字落点（design C3）：新建元素自动寻址与 `misfiledElement` 期望路径同一派生单点（`element_path` 与 `api_rel` / `contract_path` 同款）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `element_path()` 嵌套 FQN | 正向 | `"Backend.Core.Auth"` → `<archi_models_dir>/Backend/Core/Auth.toml`（与 `contract_path(root, "Backend.Core.Auth")` 同段链、同叶段、扩展名 `.toml`） | 新增 |
| `element_path()` 单段 FQN | 边界 | `"Backend"` → `<archi_models_dir>/Backend.toml`（目录段为空、无空段） | 新增 |
| `element_path()` 非法 FQN | 异常 | `""` / `"App..Auth"` / `"App.Auth."` / `"src/auth"` / `"C:x"` / `"C:\\x"` / `"App/Auth"` / `"App\\Auth"` → `None`（`is_fqn` 闸） | 新增 |
| `element_path()` 共用派生单点 | 回归 | 任意合法 FQN：`element_path` 与 `contract_path` 去掉扩展名后逐段相同；`api/paths.rs` 源码零第二份段派生（复用 `dir_segments` / `leaf_name`） | 新增 |
| `is_fqn()` 判据回归 | 边界 | 非空合法 / `""` / 空段 / `/` / `\` / 盘符前缀 / 尾点 / 超长串（1200）/ emoji / 空格（三条判据放行）逐值断言 | 回归 |
| `ExportKind()` 三值线格式 | 回归 | Class / Function / Type 序列化逐字；往返相等 | 回归 |
| `ModuleRef()` 三字段 | 回归 | module_path / ts_specifier（None 与有值）/ is_public 序列化往返 | 回归 |
| `Position()` 三值 | 回归 | Param / Return / Field 序列化与往返 | 回归 |
| `Ancestor()` 两字段 | 回归 | namespace None 与有值 / name 序列化往返 | 回归 |
| `ApiCheckInput()` 借用视图 | 回归 | 构造全字段入参（空表 / 非空表）调用判据面零 clone | 回归 |
| `ApiError()` 四值 | 回归 | Io / Contract / Element / Syntax 线格式逐值 | 回归 |
| `ApiMeta()` 两字段 | 回归 | tool_version / common_digest 构造与投影 | 回归 |
| `ApiParam()` 三字段 | 回归 | name / ty / optional 缺省与序列化 | 回归 |
| `ApiSnapshot()` 五表 | 回归 | 空表 / 单元素 / 多元素三态构造与读取 | 回归 |
| `ApiSymbol()` 全字段 | 回归 | owner None 与有值、type_only 两态、throw None 与有值、is_async 两态往返 | 回归 |
| `ApiSymbolKind()` 四值 | 回归 | Type / Trait / Enum / Function 线格式 | 回归 |
| `ApiType()` 十值 | 回归 | Str / OwnedString / Int / Float / Bool / List / Map / Optional / Named / Unknown 线格式逐值 | 回归 |
| `ArtifactWriter()` 纯类型 | 回归 | 类型可序列化 / specta 注册；`core/archi` 零写盘（源码零 `fs::write` / `std::process`） | 回归 |
| `EntryForm()` 三值 | 回归 | Crate / SubdirModule / SingleFile 线格式 | 回归 |
| `EntryProblem()` 二值 | 回归 | Malformed / NotOnDisk | 回归 |
| `EntryState()` 三态 | 回归 | Resolved / Invalid / Absent | 回归 |
| `ExportSurface()` 六字段 | 回归 | 空面 / 多符号 / default_declaration 两态序列化往返 | 回归 |
| `GeneratedFile()` 两字段 | 回归 | path / content 序列化（含末尾换行） | 回归 |
| `GeneratedKind()` 二值 | 回归 | Rust / TypeScript | 回归 |
| `HeaderSlots()` 四字段 | 回归 | fqn / entry / stem / language 构造与读取 | 回归 |
| `ImportBinding()` 三字段 | 回归 | imported None 与有值 / namespace 两态 | 回归 |
| `Language()` 三值 | 回归 | Rust / TypeScript / Unknown（扩展名判定单点回归） | 回归 |
| `NamedExport()` 四字段 | 回归 | type_only 两态、local/exported/specifier 往返 | 回归 |
| `ProtocolAddress()` 四字段 | 回归 | fqn / path / rel / slots 构造 | 回归 |
| `ProtocolImport()` 四字段 | 回归 | names 空 / 多元素、protocol 两态、line 逐值 | 回归 |
| `ProtocolReexport()` 四字段 | 回归 | alias None 与有值 | 回归 |
| `ProtocolSet()` 五字段 | 回归 | Default 空态与全字段构造（witnessed / constructor_claimed 两态） | 回归 |
| `StarExport()` 二字段 | 回归 | type_only 两态 | 回归 |
| `SymbolFace()` 三值 | 回归 | Type / Value / Both | 回归 |
| `TypeDecl()` 七字段 | 回归 | is_interface / declares_constructor 两态、ancestors / members 空与非空 | 回归 |
| `Visibility()` 四值 | 回归 | External / CrateOnly / Unused / TestOnly 线格式 | 回归 |
| 既有 `api/mod_test.rs` / `check_test.rs` / `extract/mod_test.rs` 夹具随动 | 修改 | 夹具中的 `graph/model` 路径与 `archi_graph_model_dir` 引用改 `archi_models_dir` / `models/**`；既有判据断言原样复跑 | 修改 |
| `api/paths_test.rs` 既有断言随动 | 修改 | 既有 `api_rel` / `api_path` / `contract_path` / `is_fqn` 断言原样在位；新增 `element_path` 用例落本章 | 修改 |
| `element_path()` 参数边界（root / fqn） | 边界 | root = `""`（空 `Path`）/ `.` / 相对路径 / 尾分隔符（`/` 与 `\`）/ 不存在根 / 超长（>1000 字符）→ 纯推导同形（无 IO、不 panic）；fqn = `""` / `"."` / `".."` / `"App.."` / `"..App"` → `None`；10 段深 FQN → 逐段映射 `Some`；1200 字符合法 FQN → `Some` 不截断；emoji / 空格 FQN → `is_fqn` 放行 `Some`；`\n` 由写面卫生闸二次拦（本函数不判） | 新增 |
| `is_fqn()` 非法与边界全集 | 异常 | `""` / `"/"` / `"\\"` / `"C:"` / `"C:x"` / `"C:\\x"` / `"."` / `"App."` / `".App"` / `"App..Auth"` 逐值 `false`；`"Backend"` / `"App.Auth"` / 10 段深 FQN / 1200 字符单段 逐值 `true` | 回归 |
| `element_path()` 与 `contract_path()` 共用子件边界 | 回归 | 非法 FQN 两函数同返 `None`；合法 FQN 两路径除末段扩展名（`.toml` / `.md`）外逐段一致；单段 FQN 两路径同目录；`api/paths.rs` 源码零第二份段派生 | 新增 |
| 枚举类型非法值拒绝 | 异常 | `ExportKind` / `Position` / `ApiError` / `ApiSymbolKind` / `ApiType` / `EntryForm` / `EntryProblem` / `EntryState` / `GeneratedKind` / `Language` / `SymbolFace` / `Visibility` 各以非法线词（`""` / 未知词 / 大小写错写）反序列化 → `Err`（不静默回落缺省） | 回归 |
| 集合与可选字段边界 | 边界 | `ApiSnapshot` 五表空 / 单元素 / 超大（1000 项）；`ExportSurface.symbols`、`ProtocolSet`、`TypeDecl.ancestors`·`members`、`ProtocolImport.names` 空 / 单元素 / 大列表；`ApiSymbol` 各 Option 字段 None ↔ Some；`ModuleRef.ts_specifier` None；`ApiParam` 超长类型串（>1000 字符）往返逐字 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无（纯函数面） | `element_path` / `is_fqn` / 类型序列化均为纯字符串与路径推导，入参内存构造；不碰 fs | 全部 describe |
| 文件系统（既有 `api/mod_test` 夹具） | 既有临时根真实盘（`TempDir`）沿用；不引入替身 | 既有夹具随动行 |

### Backend.Core.Archi.Parse -> packages/desktop/src-tauri/crates/core/archi/src/parse/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/parse/toml_test.rs

**粒度判定**：入口已声明（`…/archi/src/parse/mod.rs`）⇒ **模块级**、恰一个章节；`parse/mod.rs` / `parse/toml.rs` / `parse/mod.i.rs` 为模块内文件，登记 `## 间接覆盖`；右侧含入口同级 `parse/mod_test.rs` 与 `design.md` 修改文件表明列的 `parse/toml_test.rs`。

**测试面**：`parse/mod.i.rs` 有效契约（2 具名类型 `SourceParser` / `TomlParser`，零 op）；与 `design.md` 一致性：类型面零 diff；`design.md` 公共 API `parse_dir`（修改）无对应 op（`design.md` D-16 明写接口面留白 / 无可用契约；模块内面条目，`## 不可测试项 1` 已登记）。按过程 4b：2 个具名类型逐条映射；模块内面另起 `parse_dir` / `to_model` 条目。**用例条件**取 `design.md` C1 / D-6 + `desktop-archi-model`「多文件聚合与声明定位」「结构诊断十四类分工」场景 + AC-1 / AC-2。

#### 待测功能

- `SourceParser()`: 单文件解析契约（关联函数，无接收者；产出诊断不带文件身份，`file` 留空由聚合层回填）
- `TomlParser()`: TOML 源解析器（`SourceParser` 的唯一实现）
- `parse_dir()`（design 公共 API，修改）: 递归 `<archi_models_dir>/**/*.toml`、repo 相对路径字典序（`/` 归一）；不双扫 `graph/model`；目录缺席 / 零 toml → 空模型零诊断
- `to_model()`（design C1 / 修改文件表 `parse/toml.rs`）: 单文件元素表 > 1 → `MultipleElementsInFile`（第 2 个元素表头位置、`message` 列全部 FQN）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `parse_dir()` 递归聚合 `models/**/*.toml` | 正向 | `<root>/.dev-team/architecture/models/Backend/Core/{Zeta,Alpha}.toml`（各声明不同元素，Zeta 引用 Alpha）：聚合含全部元素与关系，跨文件 `unknownReference` 不误报，每条 `modelFile` 指向各自文件 | 新增 |
| `parse_dir()` 字典序定序 | 边界 | 多文件按 **repo 相对路径字典序**（`/` 归一）聚合（`Alpha` 先于 `Zeta`；字节序非数字序）；`duplicateElement` 的 `file` / `line` 指向字典序靠后的那个声明 | 修改 |
| `parse_dir()` 只收 `.toml` | 边界 | 同目录并排 `<叶段>.md` / `<叶段>.schema.json` 不进收面：元素 / 关系计数与 `diagnostics` 不变，`modelFile` 为 `.toml` 路径 | 新增 |
| `parse_dir()` 不双扫 `graph/model` | 异常 | `<archi_dir>/graph/model/` 仍有历史 `NN-<域>.toml` 而 `models/` 为空或不存在 → 空模型（零元素 / 零关系 / 零诊断）；`graph/model` 的 `.toml` 不入收面 | 新增 |
| `parse_dir()` 目录缺席 / 零 toml | 边界 | `models/` 不存在、以及存在但零 `*.toml`（或仅 `.md`）→ 空模型零诊断零 panic（冷启动合法起点） | 修改 |
| `parse_dir()` 单文件读失败 / 语法错 | 异常 | 单文件坏 TOML → 该文件 `syntaxError` 带 `file` + 位置；其余文件仍聚合（不短路） | 修改 |
| `parse_dir()` 跨文件 `duplicateElement` | 异常 | `Backend/Core/Auth.toml` 与 `Backend/Core/Auth2.toml` 同声明 `[element."Backend.Core.Auth"]` → 一条 `duplicateElement`，`file` 为字典序靠后文件、`line` 为该声明行；不静默保留任一份 | 修改 |
| `parse_dir()` 声明位置回填 | 正向 | 元素 `modelFile` / `modelLine`（表头行）；关系 `modelLine`（`from` 键所在行）；逐文件回填非空 | 回归 |
| `to_model()` `multipleElementsInFile` 两元素 | 异常 | 单文件声明两个不同 FQN 的 `[element."…"]` 表 → 恰一条 `multipleElementsInFile`，`line` 取**第 2 个**元素表头，`message` 列出该文件全部 FQN；模型停摆（halt 级） | 新增 |
| `multipleElementsInFile` 三元素与单元素 | 边界 | 三元素：`message` 列全部 3 个 FQN、位置第 2 个表头；单元素文件：零诊断（正常形态） | 新增 |
| `multipleElementsInFile` 与其余诊断一次报全 | 边界 | 同文件两元素 + 未知字段 / 非法值：诊断同批产出（不首错短路）；各自 `message` 不丢 FQN 清单 | 新增 |
| `SourceParser()` 关联函数契约 | 回归 | `TomlParser::parse(source)` 只吃 `&str` 零 fs；产出诊断 `file` 留空（由聚合层回填）；零诊断源产出模型与 `file` 空串 | 回归 |
| `TomlParser()` 解析面回归 | 回归 | 既有全字段 / 缺省 / 值面六拒 / 位置行号 / 字段七项（`ELEMENT_FIELD_NAMES`）断言原样复跑；`parse/toml_test.rs` 夹具随 `models/**` 路径随动 | 修改 |
| `parse/mod_test.rs` 既有聚合断言随动 | 修改 | 夹具路径由 `graph/model` 换 `models/**`（每元素一份 / 多元素文件形态按需拆）；既有聚合断言（字典序、回填、坏模型不 panic）全绿 | 修改 |
| `parse_dir()` 空根 / 空文件边界 | 边界 | root = `""` / 不存在根 → 空模型零诊断；`models/` 下 0 字节 `.toml` / 仅空白 `.toml` → 诊断（缺元素表 / 语法错）不 panic；多文件同时坏 → 全部诊断同批（不首错短路） | 新增 |
| `parse_dir()` 后缀精确匹配边界 | 边界 | `.TOML` / `.Toml` / `x.toml.bak` / 目录名 `foo.toml/` 均不入收面（仅精确 `.toml` 后缀的普通文件）；同目录 `.md` / `.schema.json` 不入 | 新增 |
| `parse_dir()` 深目录与超长段边界 | 边界 | 10 段深目录 / 1200 字符超长 FQN 路径 → 正常聚合、`modelFile` 为 repo 相对 POSIX 串；100 文件规模聚合序稳定确定 | 新增 |
| `parse_dir()` 字典序字节边界 | 边界 | `a.toml` 与 `a/b.toml` 按 `/` 归一字节序（`a.toml` 先于 `a/b.toml`）；数字前缀 `10-` 先于 `2-`（字节序非数字序）；RFC / 大小写敏感次序稳定 | 新增 |
| `parse_dir()` 合法字符串值边界 | 边界 | 元素 `summary` 含 emoji / 超长（>1000 字符）/ 含 `\t` → 正常解析逐字保留；含换行 / 引号 / 方括号的 FQN 表头 → 该文件结构化诊断带位置不 panic | 新增 |
| `to_model()` `multipleElementsInFile` 规模边界 | 边界 | 单文件 10 个元素表 → 恰一条 `multipleElementsInFile`、`line` = 第 2 个表头、`message` 列全 10 个 FQN 不截断；零元素表文件 → 不误报 `multipleElementsInFile` | 新增 |
| `SourceParser()` 空源与超长源边界 | 边界 | `TomlParser::parse("")` / 仅空白 → 零 panic、诊断 `file` 为空串；>1000 行源 → 解析成功且行号逐行正确；非法枚举字面值 → `invalidValue` 列全合法值 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统（`TempDir` 真实盘） | `std::env::temp_dir()` 自建 RAII `TempDir`：按 FQN 段链建 `models/<segments>/<leaf>.toml` 树；`graph/` 历史目录与 `models/` 缺席两态各用独立根；`std::fs` 真实读写（无替身） | `parse_dir()` 全部行 |
| 无（纯函数面） | `TomlParser::parse(&str)` 入参内存字符串构造（坏点逐族 fixture） | `to_model()` / `multipleElementsInFile` / 类型回归行 |

### Backend.Core.Archi.Graph -> packages/desktop/src-tauri/crates/core/archi/src/graph_test.rs

**粒度判定**：入口已声明（`…/archi/src/graph.rs`）⇒ **模块级**、恰一个章节；`graph.rs` 为模块内文件（`graph.i.rs` 零改动），登记 `## 间接覆盖`；右侧为入口同级 `graph_test.rs`（唯一随动测试文件）。

**测试面**：`graph.i.rs` 有效契约（6 具名类型 `ModelGraph` / `Neighborhood` / `RollupEdge` / `RollupGroup` / `SubtreeRollup` / `SubtreeSlice`，零 op）；类型面零 diff；`design.md` 公共 API `ModelGraph.diagnostics`（修改）无对应 op（`design.md` D-16 明写接口面留白 / 无可用契约；模块内面条目，`## 不可测试项 1`）。按过程 4b：6 个具名类型逐条映射；模块内面另起 `diagnostics()` 条目。**用例条件**取 `design.md` C1 / D-4 / D-8 + `desktop-archi-model`「结构诊断十四类分工」场景（`misfiledElement` / `relationNotOwned` / `图诊断输出序固定八类`）+ AC-2。

#### 待测功能

- `ModelGraph()`: 内存架构图（唯一构建点产物；非 Clone 的单点持有语义）
- `Neighborhood()`: 1-hop 邻域三项（depends_on / depended_by / children）
- `RollupEdge()`: 汇总组的贡献叶子边（from / to）
- `RollupGroup()`: 整棵子树口径的邻居汇总组（target / description / apis / types / edges）
- `SubtreeRollup()`: 出 / 入向两组汇总组（outgoing / incoming）
- `SubtreeSlice()`: 整棵子树切片（tree / members / internal / incoming / outgoing）
- `ModelGraph.diagnostics()`（design 公共 API，修改）: 八类固定输出序（`misfiledElement` → `relationNotOwned` → 六类原序）；`misfiledElement` 经 `foundation::layout::archi_models_rel_dir` 派生期望路径；`relationNotOwned` 判 `relation.file != element(from).file`（`from` 缺席跳过）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ModelGraph.diagnostics()` 八类固定输出序 | 正向 | 同一坏模型同时触发 `misfiledElement` / `relationNotOwned` / `orphanHierarchy` / `unknownReference` / `outsidePath`（另加 `cycle` / `dependsOnAncestor` / `duplicatePath` 各一坏点）：`diagnostics` 的 kind 相对序 = `misfiledElement` → `relationNotOwned` → `orphanHierarchy` → `cycle` → `dependsOnAncestor` → `unknownReference` → `outsidePath` → `duplicatePath`（Q-6 口径落此断言） | 新增 |
| `misfiledElement` 嵌套 FQN 错位 | 异常 | `models/Backend/Core/Archi.toml` 写 `[element."Backend.Core.X"]` → 一条 `misfiledElement`，`file` = 该声明文件、`line` = 元素表头行、`message` 点名实际文件与期望路径 `models/Backend/Core/X.toml`；模型停摆 | 新增 |
| `misfiledElement` 单段 FQN 期望 `models/<FQN>.toml` | 边界 | `models/Backend.toml` 写 `[element."Backend.Core.Y"]`、以及 `models/Backend/Core/Y.toml` 写单段 `[element."Y"]` → 各一条 `misfiledElement`，单段期望为 `models/Y.toml`（`dir_segments` 为空） | 新增 |
| `misfiledElement` 对位零诊断 | 边界 | 元素 `element.file` == 派生路径（嵌套 / 单段）→ 零 `misfiledElement` | 新增 |
| `misfiledElement` 期望路径经布局单点派生 | 回归 | `graph.rs` 源码含 `use foundation::layout::archi_models_rel_dir`（兑现 `Graph → Foundation` 新边），零 `graph/model` 字面量、零行内 `models` 段拼接 | 新增 |
| `relationNotOwned` 出边不在 from 元素文件 | 异常 | `B.toml` 声明 `[[relation]] from = "A"` 而 `A` 声明在 `A.toml` → 一条 `relationNotOwned`，`file` = `B.toml`、`line` = `from` 键行、`message` 点名 `from` 元素文件（`A.toml`）；模型停摆 | 新增 |
| `relationNotOwned` `from` 缺席归 `unknownReference` | 边界 | `[[relation]] from = "Ghost"` 指向不存在元素 → 只报 `unknownReference`，不另报 `relationNotOwned` | 新增 |
| `relationNotOwned` 对位零诊断 | 边界 | `relation.file` == `element(from).file` → 零 `relationNotOwned` | 新增 |
| 八类 halt 与停摆态回归 | 回归 | 任一结构诊断非空 → `graph_view` 的 `elements` / `relations` 清空（三条新诊断不得降档 warn）；健康模型零诊断；`graph.i.rs` 等既有 56 处 `.diagnostics()` 调用面随 helper `element(fqn)` 派生 `file` 后原断言全绿 | 修改 |
| 既有六类诊断回归 | 回归 | `orphanHierarchy` / `cycle` / `dependsOnAncestor` / `unknownReference` / `outsidePath`（三字段 message 点名字段）/ `duplicatePath`（三对象 message 分指）断言原样复跑 | 回归 |
| `ModelGraph()` 建图与索引 | 回归 | 建图保留模型本体、邻接规模与入参一致；非 `Clone` 语义（编译面锚） | 回归 |
| `Neighborhood()` 1-hop 三项 | 回归 | 出边 / 入边 / 直接子元素（字典序）；空态三空 | 回归 |
| `RollupEdge()` 两字段 | 回归 | from / to；`(from, to)` 模型序 | 回归 |
| `RollupGroup()` 五字段 | 回归 | target / description（每条子边一行）/ apis·types（并集去重字典序）/ edges；空组 | 回归 |
| `SubtreeRollup()` 两向组 | 回归 | outgoing / incoming（组序按 target 字典序） | 回归 |
| `SubtreeSlice()` 五字段 | 回归 | tree / members / internal / incoming / outgoing 三桶叶子边与字典序 | 回归 |
| `ModelGraph.diagnostics()` 空模型 / 单元素边界 | 边界 | 零元素零关系 → 零诊断；单元素单段 FQN 自洽 → 零诊断；单元素错位文件 → 恰一条 `misfiledElement` | 新增 |
| `misfiledElement` 多错位与深段边界 | 边界 | 同模型 3 个元素错位 → 3 条（不短路）、各带 `file` + `line` + 期望路径；10 段深 FQN 期望路径逐段映射；1200 字符超长 FQN 期望路径不截断 | 新增 |
| `relationNotOwned` 多错位与自环边界 | 边界 | 同模型多条错位关系 → 逐条报（不短路）；自环关系 `A → A` 住 `A.toml` → 零 `relationNotOwned`；0 / 1 / 多条出边逐条判 | 新增 |
| `ModelGraph.diagnostics()` 幂等与确定性 | 回归 | 同一 `ModelGraph` 连调两次 `diagnostics()` 逐字段相等（确定序、不依赖 HashMap 迭代序） | 回归 |
| `ModelGraph.diagnostics()` 期望路径派生边界 | 回归 | 单段 FQN 期望 `models/<FQN>.toml`；嵌套段链 `/` 分隔（零 `\` 混入）；期望路径与 `api::paths::element_path` 同源同形 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无（纯内存模型面） | `Model` / `Element` / `Relation` 以结构体入参内存构造（`element(fqn)` helper 派生 `file`），`ModelGraph::build` 纯内存；不碰 fs | 全部 describe |
| 文件系统（`dto::graph_view` 端到端行） | 既有 `graph_test` 夹具用真实临时目录（`std::env::temp_dir()`）落 `models/**` 树；不 mock | `dto::graph_view` 端到端行 |

### Backend.Core.Archi.Dto -> packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs

**粒度判定**：入口已声明（`…/archi/src/dto.rs`）⇒ **模块级**、恰一个章节；`dto.rs` / `dto.i.rs` 为模块内文件，登记 `## 间接覆盖`；右侧为入口同级 `dto_test.rs`。

**测试面**：`dto.i.rs` 有效契约（36 具名类型，零 op）；类型面一致性通过（`ArchiDiagnosticKind` 3 新变体置末）；`design.md` 公共 API `change_summary`（修改）无对应 op（`design.md` D-16 明写接口面留白 / 无可用契约；模块内面条目，`## 不可测试项 1`）。按过程 4b：36 个具名类型逐条映射；模块内面另起 `change_summary` 条目。**用例条件**取 `design.md` C2 / D-4 / D-12 + `desktop-archi-model`「消费面词汇集一致性对拍」「结构诊断十四类分工」场景 + `desktop-archi-drift`「outsidePath 无痕换代」+ AC-2 / AC-7。

#### 待测功能

- `ArchiDiagnosticKind()`: 结构诊断种类（封闭十四值，线格式 camelCase；11 → 14 追加 `MultipleElementsInFile` / `MisfiledElement` / `RelationNotOwned` 置末）
- `DiagnosticKind()`: `ArchiDiagnosticKind` 的进程内别名（同一枚举）
- `ArchiApiCheck()`: 协议格式与孤儿的出线事实（meta / unformatted / orphaned）
- `ArchiApiMeta()`: 生成载元出线（toolVersion / commonDigest）
- `ArchiApiRef()`: 两条路径线面投影（contractPath / apiPath）
- `ArchiApiWriteOutcome()`: 生成物写盘结果（written / unchanged）
- `ArchiAssetSet()`: 模块三份资产结构面（topology / interface / doc 各自 present）
- `ArchiChangeSummary()`: 模型结构 diff 摘要（elementsAdded / elementsRemoved / relationsAdded / relationsRemoved / diagnostics）
- `ArchiDependedBy()`: 入向汇总组条目（source / description）
- `ArchiDependsOn()`: 出向汇总组条目（target / description）
- `ArchiDiagnostic()`: 结构诊断投影（kind / message / file / line / column）
- `ArchiDocAsset()`: 文档资产（path / present / bytes / lines / headings，零正文）
- `ArchiElement()`: 元素投影（含 `modelFile` / `modelLine` / `api` 三态 / `resolvedEntry` / `assets`）
- `ArchiElementBrief()`: 元素薄条目
- `ArchiFileEntry()`: 文件树条目（七字段声明序）
- `ArchiFileTree()`: 文件树数据（扁平条目数组、path 字节序）
- `ArchiGraph()`: 画布数据（停摆判据 = diagnostics 非空）
- `ArchiInterfaceAsset()`: 接口资产（协议声明名摘要与判读，零 content）
- `ArchiModuleDetail()`: 单元素详情
- `ArchiModulePage()`: 单元素关系图页（detail / slice / rollup 三段嵌套）
- `ArchiModuleRollup()`: 汇总组值位容器（出 / 入向各一串）
- `ArchiModuleSlice()`: 子树切片值位容器
- `ArchiReexportAlias()`: 接口面一跳再导出别名
- `ArchiRelation()`: 关系投影（from / to / description / mark / reason / apis / types）
- `ArchiResolvedEntry()`: 入口解析结果（path / absence / problem 三字段皆不省略）
- `ArchiRollupEdge()`: 汇总组贡献叶子边
- `ArchiRollupGroup()`: 汇总组（target / description / apis / types / edges）
- `ArchiSearchResult()`: 检索结果（薄条目 + 入口文档路径串）
- `ArchiTopologyAsset()`: 拓扑资产（声明位置与出入汇总组数）
- `EdgeMark()`: 边标记（封闭四值）
- `ElementKind()`: 元素种类（封闭三值）
- `EntryAbsence()`: 入口解析缺席两态（undeclared / disabled）
- `FileEntryKind()`: 文件树条目形态（封闭二值）
- `FileTreeMark()`: 文件树节点归属标记（封闭四值）
- `NodeMark()`: 节点标记（封闭两值）
- `SearchScope()`: 检索范围（封闭三值）
- `change_summary()`（design 公共 API，修改）: 模型目录源 `archi_graph_model_dir` → `archi_models_dir`（两侧）；签名不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ArchiDiagnosticKind()` 14 值追加 | 正向 | 恰 14 变体；既有 11 相对序不变；`MultipleElementsInFile` → `MisfiledElement` → `RelationNotOwned` 追加末尾（D-4）；`as_str` 逐值：`multipleElementsInFile` / `misfiledElement` / `relationNotOwned`；`ALL` 长度 14 且逐值对拍；doc 改「封闭十四值：parser 免费五 + parse 自实现一 + graph 自实现八」 | 修改 |
| `ArchiDiagnosticKind()` 旧词零命中 | 异常 | `entryOutsidePath` 零命中；三新词在列；`outerPath` 等不虚构词零命中 | 修改 |
| `ArchiDiagnosticKind()` 线格式与反序列化 | 边界 | 14 线词 camelCase 序列化 / 反序列化往返逐值；非法值反序列化拒绝（不静默） | 修改 |
| `DiagnosticKind()` 别名同一性 | 回归 | `DiagnosticKind` 与 `ArchiDiagnosticKind` 可互赋值（同一枚举）；14 值集合一致 | 回归 |
| `change_summary()` 模型目录源换面 | 正向 | 两侧（main_root / next_root）经 `foundation::layout::archi_models_dir` 读 `models/**/*.toml`：新建 / 删除元素、增删关系、改动侧结构诊断逐字段正确；签名不变 | 修改 |
| `change_summary()` 不读 `graph/model` | 边界 | 只在 `graph/model/` 有 toml、`models/` 缺席 → 摘要为空 / 无差异（`Ok(None)` 形态）；两目录并存时旧目录不入统计 | 修改 |
| `ArchiApiCheck()` 三字段 | 回归 | meta / unformatted / orphaned 序列化；空数组与非空 | 回归 |
| `ArchiApiMeta()` 两字段 | 回归 | toolVersion / commonDigest 出线逐字 | 回归 |
| `ArchiApiRef()` 两字段 | 回归 | contractPath / apiPath 各自 null 与有值（四组合） | 回归 |
| `ArchiApiWriteOutcome()` 两字段 | 回归 | written / unchanged 不交叠、空数组形态 | 回归 |
| `ArchiAssetSet()` 三段 | 回归 | topology / interface / doc 各自 present 四组合（不全或全无） | 回归 |
| `ArchiChangeSummary()` 五字段 | 回归 | elementsAdded / elementsRemoved 字典序、relationsAdded / relationsRemoved、diagnostics 空与非空 | 回归 |
| `ArchiDependedBy()` 两字段 | 回归 | source / description None 与有值 | 回归 |
| `ArchiDependsOn()` 两字段 | 回归 | target / description None 与有值 | 回归 |
| `ArchiDiagnostic()` 五字段 | 回归 | kind / message / file / line / column（`line == 0` 位置未知形态）；三新 kind 出线形状同旧 | 回归 |
| `ArchiDocAsset()` 五字段 | 回归 | present false 时 headings 空 / bytes / lines 0；present true 时 headings 按文件序 | 回归 |
| `ArchiElement()` 字段面 | 回归 | `modelFile` / `modelLine` / `api` 三态 / `resolvedEntry` / `assets` 出线；`modelFile` 值为 `models/**/<叶段>.toml` 形态 | 回归 |
| `ArchiElementBrief()` 字段面 | 回归 | 检索条目 / 候选投影往返 | 回归 |
| `ArchiFileEntry()` 七字段 | 回归 | 声明序出线、扁平无嵌套 | 回归 |
| `ArchiFileTree()` 字段面 | 回归 | 扁平条目数组、path 字节序、不产 `""` 根条目 | 回归 |
| `ArchiGraph()` 停摆判据 | 回归 | diagnostics 非空 → elements / relations 恒空；空模型可区分停摆态 | 回归 |
| `ArchiInterfaceAsset()` 字段面 | 回归 | 协议声明名摘要与判读（零 content、零 schema 词汇） | 回归 |
| `ArchiModuleDetail()` 字段面 | 回归 | 单元素详情投影（与 `archi_module` 同源） | 回归 |
| `ArchiModulePage()` 三段嵌套 | 回归 | detail / slice / rollup 三段齐备；无 `counts` / `truncated` 键 | 回归 |
| `ArchiModuleRollup()` 值位容器 | 回归 | outgoing / incoming 各一串、空数组形态 | 回归 |
| `ArchiModuleSlice()` 值位容器 | 回归 | elements / relations 两数组、空数组形态 | 回归 |
| `ArchiReexportAlias()` 字段面 | 回归 | 再导出别名字段往返 | 回归 |
| `ArchiRelation()` 七字段 | 回归 | from / to / description / mark / reason / apis / types 键序与不省略 | 回归 |
| `ArchiResolvedEntry()` 三字段 | 回归 | path / absence / problem 不省略；absence 两态（undeclared / disabled） | 回归 |
| `ArchiRollupEdge()` 两字段 | 回归 | from / to 出线 | 回归 |
| `ArchiRollupGroup()` 五字段 | 回归 | target / description / apis / types / edges 出线（含空数组） | 回归 |
| `ArchiSearchResult()` 字段面 | 回归 | 薄条目 + doc 路径串（None 与有值） | 回归 |
| `ArchiTopologyAsset()` 字段面 | 回归 | 声明位置与出入汇总组数（`in` 键线格式 rename） | 回归 |
| `EdgeMark()` 四值 | 回归 | none / unfulfilled / crossKind / exempt 线格式 | 回归 |
| `ElementKind()` 三值 | 回归 | package / module / composite；`domain` 零命中 | 回归 |
| `EntryAbsence()` 二值 | 回归 | undeclared / disabled | 回归 |
| `FileEntryKind()` 二值 | 回归 | 两值线格式 | 回归 |
| `FileTreeMark()` 四值 | 回归 | elementRoot / member / containsElements / none（优先级序） | 回归 |
| `NodeMark()` 二值 | 回归 | none / unfulfilled | 回归 |
| `SearchScope()` 三值 | 回归 | 三值线格式 | 回归 |
| `change_summary()` 空差与同根边界 | 边界 | `main_root == next_root` → `Ok(None)`；两侧目录皆缺席 → `Ok(None)`；一侧缺席另一侧有模型 → 全量新增 / 删除；两侧空模型 → 无差 | 新增 |
| `change_summary()` 坏输入与规模边界 | 异常 | 模型目录含语法错 toml → `Err(String)`（点名路径与语法）；100 元素 / 1000 关系两侧差 → 各字段按候选字典序完整不截断；超长 FQN（1200 字符）摘要逐字保留 | 新增 |
| 枚举类型非法值拒绝 | 异常 | `EdgeMark` / `ElementKind` / `EntryAbsence` / `FileEntryKind` / `FileTreeMark` / `NodeMark` / `SearchScope` 各以非法线词（`""` / 未知词 / 大小写错写 / 旧词 `ambiguousOwner`·`domain`）反序列化 → `Err` | 回归 |
| 数值与可选字段边界 | 边界 | `ArchiDiagnostic.line` = 0（未知位置）/ 1 / 大值（1_000_000）与 `column` None ↔ Some；`ArchiDocAsset.bytes` / `lines` = 0（present=false）与大值；`ArchiTopologyAsset` 出入度数 = 0；`ArchiApiRef` 两字段 None 四组合 | 回归 |
| 集合字段边界 | 边界 | `ArchiRelation.apis` / `types` 空数组 / 单元素 / 大列表（1000 项）；`ArchiElement.metadata` 空表 / 多余未知键（自由元数据逐字保留）/ 等值键；`ArchiFileTree.entries` 空数组 / 单条目 / path 字节序；`ArchiModulePage` 三段空容器嵌套 | 回归 |
| 字符串超长与特殊字符边界 | 边界 | `ArchiDiagnostic.message` / `ArchiElement.summary` 超长（>1000 字符）与含 emoji / `\n` / `\t` 往返逐字（不截断、不丢字） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无（纯序列化与内存视图） | `dto.rs` 投影与 serde / specta 往返以内存模型构造；`change_summary` 用真实临时目录（`TempDir`）落 `models/**` 与 `graph/model/` 两态 | 全部 describe |
| 文件系统（`change_summary` 行） | `std::env::temp_dir()` RAII `TempDir` 真实盘（不替身）；零写盘 | `change_summary()` 用例 |

### Backend.Core.Archi.Edit -> packages/desktop/src-tauri/crates/core/archi/src/edit/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/edit/layout_test.rs / packages/desktop/src-tauri/crates/core/archi/src/edit/messages_test.rs

**粒度判定**：入口已声明（`…/archi/src/edit/mod.rs`）⇒ **模块级**、恰一个章节；`edit/mod.rs` / `edit/layout.rs` / `edit/messages.rs` / `edit/mod.i.rs` 为模块内文件，登记 `## 间接覆盖`（`edit/warnings.rs` / `warnings_test.rs` 零改动，不入右侧清单）；右侧含入口同级 `edit/mod_test.rs` 与 `design.md` 修改文件表明列的 `layout_test.rs` / `messages_test.rs`。

**测试面**：`edit/mod.i.rs` 有效契约（10 具名类型，零 op）；类型面一致性通过（`ElementSpec` 去 `file` / `create`、`WriteOutcome` 换形、`EditErrorKind` 20 值、`Reorder` / `DeleteSet` 删除）；`design.md` 公共 API `apply_*` / `plan_*` 7 行（修改）与 `apply_element_delete`（删除）无对应 op（`design.md` D-16 明写接口面留白 / 无可用契约；模块内面条目，`## 不可测试项 1`）。按过程 4b：10 个具名类型逐条映射；模块内面另起条目。**用例条件**取 `design.md` C3 / D-3 / D-5 / D-6 / D-7 + `desktop-archi-model`「模型写回原语族」「写面反馈判据」场景 + AC-3 / AC-4 / AC-5 / AC-6。

#### 待测功能

- `EditError()`: 写面错误（判据封闭枚举 + 当前事实段）
- `EditErrorKind()`: 写面判据封闭二十值（删 `CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid`；`DeleteHasRelations` 判据句改「元素仍被入边引用，拒绝删除」；`FqnInvalid` 接 `is_fqn`）
- `EditWarning()`: 一条写面 warning（kind / severity / message，既有单点 as_str）
- `ElementSpec()`: 元素写回规格（`fqn` + `kind` + 三态字段 + 内联出边 + `expect`；无 `file` / `create`）
- `ModelWrite()`: 待落盘产物（file / content / hash 三元组不变）
- `RelationSpec()`: 内联出边唯一入参（to + desc / apis / types 三态 + action）
- `RelationTally()`: 四态计数（四者之和恒等于入参 `relations` 长度）
- `WriteAction()`: 写面动作封闭二值（Upsert / Delete）
- `WriteCounts()`: 元素 / 关系计数（counts 与 model 共用）
- `WriteOutcome()`: 计划层产物（file / removed / write Option / warnings / changed / created / relations / counts / model；去 `reordered`）
- `apply_element_spec()`（design 公共 API，修改）: 纯函数写回，返回 `Result<String, EditError>`
- `apply_relation_upsert()`（design 公共 API，修改）: 纯函数写回，返回 `Result<String, EditError>`
- `apply_relation_delete()`（design 公共 API，修改）: 纯函数写回，返回 `Result<String, EditError>`
- `apply_element_delete()`（design 公共 API，删除）: 整件退役
- `plan_element_upsert()`（design 公共 API，修改）: 新建落 `element_path(root, fqn)`、既有落 `element.file`；无 `file` / `create` 前置
- `plan_element_delete()`（design 公共 API，修改）: 去 `cascade`；阻塞 = 子元素 ∪ 入边；真删文件；残留多元素回落删块
- `plan_relation_upsert()`（design 公共 API，修改）: 新增关系落 `element_path(root, from)`；既有走声明文件
- `plan_relation_delete()`（design 公共 API，修改）: 落既有 `(from, to)` 声明文件
- `DeleteSet()`（design 公共 API，删除）: 整件退役
- `Reorder()`（design 类型定义，删除）: 与 `REORDER_BLOCKS_CAP` 同删
- `layout::normalize()`（design C3 / AC-5）: 只留 section 序（元素区恒在关系区之前）；返回 `()`；无 `Err` 臂
- `new_file_content` / 表头（design C3 / AC-5）: 新建文件首行 `# <FQN>\n\n`；`backfill_header_counts` / `header_block_end` / `digit_end` 退役；存量 `（N 元素 / M 关系）` 括号不改不删

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ElementSpec()` 去 `file` / `create` | 正向 | 字段面 = fqn / kind / api / entry / path / doc / summary / metadata / relations / expect；源码零 `file: Option<String>` / `create: bool` / `is_single_model_file_name`；`serde` 往返 | 修改 |
| `plan_element_upsert()` 新建自动寻址 | 正向 | 缺席 FQN（父已声明）→ `Ok`：落 `element_path(root, fqn)`（`models/<段链>/<叶段>.toml`）、表头 `# <FQN>`、字段按 `kind` / `api` / `entry` / `path` / `doc` / `summary` / `metadata` 规范序；`created = true`；plan 零写盘（文件不在盘仍可产出） | 新增 |
| `plan_element_upsert()` 既有落 `element.file` | 边界 | 既有元素（声明在 `.toml`）→ 改写其声明文件，落点 = `element.file`（声明处是真相）；不挪文件 | 修改 |
| `plan_element_upsert()` 模型目录缺席/冷启动 | 边界 | `models/` 不存在根上对单段 FQN（`kind` 必填）→ `Ok`（`created = true`，`file` = `element_path`）；plan 层零 fs 写（目录由消费面 `commit` 的 `create_dir_all` 建出） | 新增 |
| `FqnInvalid` 形态闸 | 异常 | 新建 FQN 含 `/`、`\`、空段（`App..Auth`、尾点）、空白、`"`、`[`、`]`、`#`、换行 → 各 `Err` `FqnInvalid` 点名成因；合法 FQN 放行；非新建臂不跑该闸 | 修改 |
| 新建元素其余前置 | 异常 | 缺 `kind` → `ElementKindMissing`；FQN 已在案且给 `kind` → `ElementAlreadyExists`；多段 FQN 无父 / 单段 FQN 冷启动 → `ParentMissing`（祖先须显式声明） | 修改 |
| 三态逐位可辨 | 边界 | `summary = None` / `Some(None)` / `Some(Some("一句话"))` 三次调用：不动 / 删键 / 设值；`path` / `metadata` 以 `Some(空集合)` 清键（回读空数组 / 空表、键不在源）；`api = Some(None)` 删键 | 回归 |
| 内联出边四条约束 | 边界 / 异常 | 一批 `[A(apis+types)、B(desc 清空)、C(delete)]` → 建 A、清 B、删 C、未列出既有边零改动、四计数之和 = 3；同批重复 `to` → `Err`（1 基下标 + action + `to`）；`delete` 项带 `desc` / `apis` / `types` → `Err` `RelationDeleteHasFields`（点名三字段互斥）；零文本产出 | 修改 |
| 幂等与 `changed` | 正向 | 同值重放：`changed = []`、`created = false`、`content` 与源逐字节相等、`relations.unchanged` 吸收；`changed` ⊆ 参数面字段名且空 ⇔ 字节零变化 | 回归 |
| `expect` 乐观锁 | 异常 | 过期 `expect` → `Err` `ExpectMismatch`（期望 / 实际双值 + 出路）、零文本产出；删除臂同样校验；`ModelWrite.hash` 与落盘后 `file_hash` 逐字相等 | 回归 |
| 自证链 | 异常 | 渲染不可解析 / 回读值不一致 → `RenderSelfCheck` / `ReadBackMismatch`、零文本产出；形态越界（`apis` 含空白 / 跨清单同名）经重解析自证落 `RenderSelfCheck` | 回归 |
| `WriteOutcome()` 形状 | 正向 | 字段面 = file / removed / write: Option / warnings / changed / created / relations / counts / model；写回 `write = Some`（`ModelWrite{file,content,hash}` 三元组不变）；零 `reordered` / `moved` / `blocks`（响应与回执键面零命中） | 修改 |
| `plan_element_delete()` 真删文件放行 | 正向 | 无子且无入边（只有出边）→ `Ok`：`removed = true`、`write = None`、`file = element_path(fqn)`、`counts = {0,0}`、`model` = 前值 −1 元素 −该文件 `[[relation]]` 条数；目标 toml 被删（消费面 `commit`）、出边随文件消失、其余文件逐字不变、空目录保留 | 新增 |
| `plan_element_delete()` 阻塞只看子元素与入边 | 异常 | 有已声明子元素 → `Err` `DeleteHasChildren`（事实段点名子元素 FQN）；有入边（别文件 `B → A`）→ `Err` `DeleteHasRelations`（判据句「元素仍被入边引用，拒绝删除」、事实段点名入边关系对）；出边不构成阻塞；零文本产出 | 修改 |
| `plan_element_delete()` 残留多元素回落 | 边界 | 被删元素与别的元素同文件（手改多元素残留）→ 回落「重写文件删块」；写后重解析 `elements.len() == 0` 才走 remove 分支；非空则 `removed = false` + `write = Some` | 新增 |
| `plan_element_delete()` 元素缺席与 expect | 异常 | 不存在 FQN → `Err` `ElementNotFound`（附现有 FQN 清单或元素总数）；`expect` 不匹配 → `Err` `ExpectMismatch`；`cascade` 参数不存在（签名三参） | 修改 |
| `plan_relation_upsert()` 新关系落点与键序 | 正向 | 缺席 `(from, to)` → 落 `element_path(from)`（回读 `modelFile` 命中派生路径）；条目键序 `from` / `to` / `desc` / `apis` / `types`、位于文件关系区尾；缺省字段不写行 | 修改 |
| `plan_relation_upsert()` 既有与清空 | 边界 | 既有 `(from, to)` → 走其声明文件更新（改 `desc` / `apis` / `types`），关系条数不变；`apis = Some(&[])` / `types = Some(&[])` 清空该项（键从源中消失，不可写 `apis = []`）；端点元素缺席 → `Err` `RelationEndpointMissing` 点名缺失端 | 修改 |
| `plan_relation_delete()` 落点 | 回归 | 既有 `(from, to)` 落其声明文件；不存在 → `Err` `RelationNotFound`（附现有出边候选） | 回归 |
| 结构错模型拒绝全部写回 | 异常 | 模型含任一结构诊断（如 `cycle` / `misfiledElement` / `relationNotOwned`）→ 四个 `plan_*` 全 `Err` `ModelHasDiagnostics`（事实段列诊断种类）、零文本产出 | 修改 |
| `apply_element_spec()` / `apply_relation_upsert()` / `apply_relation_delete()` 去 `Reorder` | 正向 | 三函数返回 `Result<String, EditError>`；写回保留注释 / 空行 / 键序（例外仅 section 序归一）；既有 `apply_*` 断言随动后全绿 | 修改 |
| `layout::normalize()` section 序 | 正向 / 边界 | `[[relation]]` 写在元素表之前 → 写回归位为「元素区→关系区」、块内字节逐字保留、`changed = []`；合规文件写回逐字节相等；返回值 `()` | 修改 |
| `layout::normalize()` 序违例零诊零 Err | 边界 | section 序违例源调 `apply_*` 返回 `Ok`；结构诊断零新增、warnings 不因归一新增；`finish` 自证链零序断言；`normalize` 无 `Err` 臂 | 新增 |
| 退役布局件零命中 | 异常 | 产品源码零 `Reorder` / `reordered` / `REORDER_BLOCKS_CAP` / `minimal_moved` / `blocks_of` / `moved_root` / `Slot`（`layout.rs` 源码自证）；`layout_test.rs` 中多元素 LCS / 块归组 / `reordered()` helper 用例随退役删除，保留 section 序与多元素残留 DFS 归一断言 | 修改 |
| `new_file_content` 表头 `# <FQN>` 与存量括号保留 | 正向 / 边界 | 新建文件首行为 `# <FQN>`（无括号、无计数）；对带存量 `（9 元素 / 10 关系）` 首部注释的旧文件做「`summary` 改成当前值」写回 → 产出与源逐字节相等（括号原样保留、不回填不删除） | 修改 |
| 退役表头件零命中 | 异常 | `edit/mod.rs` 源码零 `backfill_header_counts` / `header_block_end` / `digit_end`；`WriteOutcome.counts` 仍为写后文件重解析计数 | 修改 |
| `EditErrorKind()` 20 值对拍 | 正向 | 枚举恰 20 变体（前置 18 + 自证 2）；`ALL` 长度 20 且与 `criterion()` 分支集合逐值相等；`criterion()` 逐值非空且互异、零改档零占位；`DeleteHasRelations` 判据句 =「元素仍被入边引用，拒绝删除」；`FqnInvalid` doc 含 `is_fqn` 闸（`/`、`\`、空段） | 修改 |
| `EditErrorKind()` 三旧值零命中 | 异常 | `CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid` 在 `messages.rs` 枚举 / `ALL` / `criterion()` / 语料零命中；`check_inline_relations` 零 `RelationOwnedElsewhere` 臂 | 修改 |
| `EditError()` / `EditWarning()` 形态回归 | 回归 | `message()` = 判据句 + 事实 + 下一步（第一行自足）；`facts` 边界逐字保留；`EditWarning.kind` / `severity` 取既有 `as_str` 单点（零第二份词表） | 回归 |
| `ModelWrite()` / `RelationSpec()` / `RelationTally()` / `WriteAction()` / `WriteCounts()` | 回归 | 五类型字段面、序列化往返、缺省与空值形态逐字段断言（`WriteAction` 二值、`RelationTally` 四计数守恒、`WriteCounts` 两字段） | 回归 |
| `DeleteSet()` / `Reorder()` 退役零命中 | 异常 | `edit/mod.rs` / `layout.rs` 零 `DeleteSet` / `DeleteSet::of` / `Reorder` / `Reorder::of` / `apply_element_delete` / `cascade_set` / `collect_subtree`；`cascade` 参数零命中 | 修改 |
| `edit/warnings_test.rs` 零改动回归 | 回归 | 六条 warning 判据与降噪不变式断言原样复跑（零 diff 文件，不入右侧清单） | 回归 |
| `ElementSpec()` / `plan_element_upsert()` 字符串边界 | 边界 / 异常 | `fqn = ""` → `Err`（新建臂 `FqnInvalid` / 既有臂按前置判据）；`fqn` 含 `\n` / `\t` / 空白 / 引号 / 方括号 / `#` → `FqnInvalid`；emoji / 空格按 `is_fqn` 放行落派生路径；1200 字符合法 FQN → `Ok` 路径逐段映射不截断 | 新增 |
| `ElementSpec()` 集合与可选字段边界 | 边界 | `relations = []` → 四计数全 0、既有边零改动；`relations` 单元素 / 同批 100 条（`to` 全唯一）→ 按序处理、四计数和 = 100；`metadata = Some({})` 清键与多余未知键逐字往返；`expect` 四态（`None` / `Some("")` / 错值 / 当前值）；三态位（`entry` / `doc` / `summary` / `path` / `metadata`）`None` ↔ `Some(None)` ↔ `Some(Some(v))` 逐位 | 新增 |
| `plan_element_upsert()` `kind` 枚举边界 | 边界 | `kind = None` 新建 → `ElementKindMissing`；`kind = Some(package / module / composite)` 三值各建一元素逐字段断言；既有元素给 `kind` → `ElementAlreadyExists`；非法 `kind` 线词由 serde 拒并列全合法值 | 修改 |
| `plan_element_delete()` 边界（空 FQN / 自环入边 / 末文件 / expect 四态） | 边界 | `fqn = ""` → `ElementNotFound`；被自环 `A → A` 引用 → `DeleteHasRelations`（入边含自身）；删唯一元素文件后父目录链保留（不删空目录）；`expect = Some("")` / 错值 → `ExpectMismatch`、`None` → 不校验 | 新增 |
| `plan_element_delete()` 多条阻塞边界 | 异常 | 同时有多个子元素（≥2）→ `DeleteHasChildren` 事实段列出全部；多条入边（≥2）→ `DeleteHasRelations` 事实段逐条点名关系对（不丢项）；子元素与入边并存 → 按实现顺序先判子元素 | 新增 |
| `plan_relation_upsert()` / `plan_relation_delete()` 边界 | 边界 / 异常 | `from = ""` / `to = ""` → `RelationEndpointMissing` 点名缺失端；自环 `from == to` → 自证链检出结构诊断 → `Err` `RenderSelfCheck` 零文本产出；`apis` / `types` = `Some(&[])`（清空）/ 单元素 / 超大（1000 项）/ `None`（不动）四态；`desc` 三态；`expect` 四态 | 新增 |
| `apply_*()` 源文本与形态边界 | 异常 | 源 `""` / 仅空白 / 缺 `[element]` 表 → `Err`（`SourceParseFailed` / `ElementTableMissing`）；`apis` 含空串 / 空白 / 跨清单同名 → 自证链 `RenderSelfCheck`；>1000 行源写回保留全部注释与空行 | 新增 |
| `layout::normalize()` 残留多元素与空文档边界 | 边界 | 空文档 / 仅元素表无关系 / 仅关系无元素表（残留）→ 不 panic、返回 `()`；2 元素 + 各自 `[[relation]]` 残留 → 元素区在关系区之前、块内字节与同层首次出现序保留；无尾换行源保持既有尾形态 | 新增 |
| `WriteOutcome()` 布尔与数值边界 | 边界 | 删除臂 `removed = true` / `write = None` / `changed = []` / `counts = {0,0}`；写回臂 `removed = false` / `write = Some` / `changed` 空（幂等）与多字段；`counts` / `model` 零值与 300 元素大值；`warnings` 0 与 6 条 | 新增 |
| `EditErrorKind()` 枚举非法值与长度边界 | 边界 | 未知线词 / 三旧词 / 大小写错写 / 空串反序列化拒绝；`ALL` 长度 20 且无重复；`criterion()` 20 条逐条非空互异；`DeleteHasRelations` 判据句逐字「元素仍被入边引用，拒绝删除」 | 修改 |
| `ModelWrite()` / `EditWarning()` / `WriteAction()` 边界 | 边界 / 异常 | `ModelWrite` 空 `content` 与 >1000 行 content、`hash` 形态 `sha256:` + 64 位小写十六进制；`EditWarning` 六条各一与空数组；`WriteAction` 两值 + 非法线词拒绝 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统（`TempDir` 真实盘） | `std::env::temp_dir()` RAII `TempDir` 落 `models/<段链>/<叶段>.toml` 树（每元素一份）；`plan_*` 行的「零写盘 / 真删文件 / 空目录保留 / 其余文件逐字不变」以真实盘字节与 before/after 目录快照断言；`expect` 行以真实 `drift::file_hash` 取当前值 | 全部 `plan_*` / `WriteOutcome` / 删除行 |
| 无（纯函数面） | `apply_*` 是纯文本函数，源文本以字符串 fixture 内存构造（含 `<叶段>.toml` 命名与目录无关的形态）；`layout::normalize` 以 `toml_edit::DocumentMut` 内存构造 | `apply_*` / `normalize` / 三态 / 内联出边行 |
| 无时钟 / 无网络 / 无子进程；不 mock 内部模块 | parse / graph / dto / api / drift 全部真实组合（写面自证链真实调用 `TomlParser` / `ModelGraph` / `file_hash`） | 全部 describe |

### Backend.Core.Archi.Drift -> packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/config_test.rs / packages/desktop/src-tauri/crates/core/archi/src/drift/fact_test.rs

**粒度判定**：入口已声明（`…/archi/src/drift/mod.rs`）⇒ **模块级**、恰一个章节；`drift/mod.rs` / `drift/report.rs` 为模块内文件，登记 `## 间接覆盖`；右侧含入口同级 `drift/mod_test.rs` 与 `design.md` 修改文件表明列的 `report_test.rs` / `config_test.rs` / `fact_test.rs`。

**测试面**：`drift/mod.i.rs` 有效契约（3 op `load_config` / `drift_fix_scope` / `api_fix_scope` + 23 具名类型，本批零 diff）；`design.md` 公共 API `assets_hash`（修改）无对应 op（`design.md` D-16 明写接口面留白 / 无可用契约；模块内面条目，`## 不可测试项 1`）。按过程 4b：3 个操作与 23 个具名类型逐条映射；模块内面另起 `assets_hash` / `model_files` / `model_hash` 条目。**用例条件**取 `design.md` C5 + `desktop-archi-drift`「报告结构与 status 五值」「资产哈希（assets_hash）与报告 modelHash 的分工」「单文件哈希（写面乐观锁粒度）」场景 + AC-8。

#### 待测功能

- `load_config()`: 架构域看护配置装载（两键封闭 `ignore` / `exclude`；anchors 恰一种形态；`checks` 必填非空）
- `drift_fix_scope()`: 漂移判据十值 → `FixScope` 十行映射
- `api_fix_scope()`: 契约判据十二值 → `FixScope` 十二行映射
- `ArchiDriftKind()`: 漂移判据词表十值封闭（线格式 camelCase；新值置末）
- `CheckConfig()`: 架构域看护配置（`ignore` / `exclude` 两键；文件缺失即空配置）
- `IgnoreRule()`: 校验后一条看护豁免（两级锚点恰一种形态 + `checks` + `reason`）
- `ArchiDriftSuppressedEntry()`: 被抑制违例条目（五键 `kind` / `element` / `from` / `to` / `reason`）
- `ArchiApiFindingKind()`: 接口判据种类封闭十二值
- `FixScope()`: 处置对象封闭九值（含 `Api`）
- `ApiFindingSeverity()`: 判据级档位二值（warn / error）
- `ArchiApiFinding()`: 契约判据条目（element / target / occurrences 等）
- `ArchiCheckStatus()`: 检查结论状态封闭五值（skipped / noChanges / clean / warnings / errors）
- `ArchiDriftEntry()`: 漂移条目（errors / warnings / model.warnings 共用形状）
- `ArchiDriftModel()`: 模型面事实（元素 / 关系计数 + 结构错 + 模型警告）
- `ArchiDriftOccurrence()`: 违例命中点（聚合条目）
- `ArchiDriftReport()`: 架构漂移检查报告（version 5 字段面）
- `ArchiExcludedFile()`: 被排除的文件（留痕不静默丢弃）
- `ArchiMatchedElement()`: 按元素聚合的归属结果
- `ArchiScanReport()`: 扫描面事实（枚举 / 排除 / 归属 / 留痕）
- `ArchiUnresolvedFile()`: 不可判定的文件 / 导入（留痕）
- `CheckError()`: 判定域错误面（四值，含 `Stopped` / `Syntax`）
- `CheckInput()`: 判定入参（观察根 + change 上下文 + 取消标志）
- `ConfigError()`: 看护配置错误面（Syntax / Invalid）
- `ElementFacts()`: 元素级事实（with_code / unresolved / notes）
- `FixTarget()`: 处置落点层二值
- `Report()`: `ArchiDriftReport` 别名（同一类型）
- `assets_hash()`（design 公共 API，修改）: 覆盖面三类资产（`models/**/*.toml` + `models/**/*.md` + `models/**/*.schema.json`），按相对路径排序累加
- `model_files()` / `model_hash()`（design 修改文件表）: 递归 `<archi_models_dir>/**/*.toml`（repo 相对字典序），base 换 `archi_models_dir`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `assets_hash()` 含 `.toml` | 正向 | 固定盘面上改任一 `models/**/*.toml` 一字节 → `assets_hash` 变；改任一 `models/**/*.md` → 变；改任一同级 `*.schema.json` → 变；未改两次调用（含跨进程）逐字相同 | 修改 |
| `assets_hash()` 与 `modelHash` 分工 | 边界 | 只改 md 不动 toml → 报告 `modelHash` 不变、`assets_hash` 变；`assets_hash` 不被写进报告、不取代 `modelHash` | 修改 |
| `assets_hash()` 空域与容错 | 边界 | 无 `models/` 空根 → 确定摘要串零错零 panic；单文件读取失败按空字节参与；目录 / 文件缺失按不参与累加收敛 | 修改 |
| `model_files()` 递归与序 | 正向 | `<archi_models_dir>` 下 `**/*.toml` 递归收集、repo 相对路径字典序（`/` 归一）；不读 `graph/model/`（历史 `NN-<域>.toml` 不入列表）；同目录 `.md` / `.schema.json` 不入 | 修改 |
| `model_hash()` 覆盖面 | 正向 | 改任一 `models/**/*.toml` 即变；未改逐字相同；只改 `<叶段>.md` 或 `.i.*` 不变；空模型（无 `models/` 或零 toml）确定值 | 修改 |
| `file_hash()` / `file_hash_of()` 语义零改 | 回归 | 同文件两次 `file_hash` 相同、改一字节即变；形态 `sha256:` + 64 位小写十六进制；`file_hash_of(file, content)` == 落盘后 `file_hash(file)`；异名同内容两文件值不等；不可与目录粒度哈希互比 | 回归 |
| `report.rs` 注释十一→十四 | 回归 | `drift/report.rs` 模块头「诊断十四类」（旧「十一类」零命中） | 修改 |
| `load_config()` 配置校验 | 回归 | 两键封闭；`ignore` anchors 单元素 / 成对 two-form 恰一种；`checks` 必填且值在封闭集；`exclude` glob；缺文件即空配置；坏 JSON / 语义错分别 `ConfigError::Syntax` / `Invalid` | 回归 |
| `drift_fix_scope()` 十行 | 回归 | `ArchiDriftKind::ALL` 十值与映射逐值相等（`apiWithoutPath` → Path、`globImport` → Relation 等）；新值未补映射即编译期红 | 回归 |
| `api_fix_scope()` 十二行 | 回归 | `ArchiApiFindingKind::ALL` 十二值与映射逐值相等（`apiMissing` / `apiUnfulfilled` 等 → Api / RelationApis / Doc / Entry 归类不变） | 回归 |
| `ArchiDriftKind()` 十值 | 回归 | 十值线格式逐字、`ALL` 长度 10、`ambiguousOwner` 零命中、新值置末约定 | 回归 |
| `CheckConfig()` / `IgnoreRule()` | 回归 | 默认空配置；字段与锚点校验 | 回归 |
| `ArchiDriftSuppressedEntry()` 五键 | 回归 | 键集恰 `kind` / `element` / `from` / `to` / `reason`；零 `via` / `file` / `line`；两锚点形态 | 回归 |
| `ArchiApiFindingKind()` 十二值 | 回归 | 十二值线格式逐值；三旧词（`apiConstructorDeclared` / `apiRefMissing` / `schemaMissing`）零命中 | 回归 |
| `FixScope()` 九值 | 回归 | 九值含 `Api`（线词 `api`）、`Schema` 零命中；`layer()` 拓扑 / 登记分组不变 | 回归 |
| `ApiFindingSeverity()` 二值 | 回归 | warn / error 两值；`off` 零命中 | 回归 |
| `ArchiApiFinding()` 字段面 | 回归 | element / target / occurrences 等字段出线 | 回归 |
| `ArchiCheckStatus()` 五值 | 回归 | skipped / noChanges / clean / warnings / errors 线格式与五值可辨 | 回归 |
| `ArchiDriftEntry()` 字段面 | 回归 | errors / warnings / model.warnings 共用形状往返 | 回归 |
| `ArchiDriftModel()` 字段面 | 回归 | elements / relations / structuralErrors（含 14 类）/ warnings | 回归 |
| `ArchiDriftOccurrence()` 字段面 | 回归 | 命中点聚合（同元素对多命中聚合一条） | 回归 |
| `ArchiDriftReport()` 字段面 | 回归 | version 5、键集不变（含 `modelHash` / `status` / `passed`）；`observations` 零键 | 回归 |
| `ArchiExcludedFile()` / `ArchiMatchedElement()` / `ArchiScanReport()` / `ArchiUnresolvedFile()` | 回归 | 扫描面四类型字段与留痕断言原样复跑 | 回归 |
| `CheckError()` 四值 | 回归 | Stopped / Syntax / Config / ... 四值可辨；`Syntax` 承接模型输入错误 | 回归 |
| `CheckInput()` 字段面 | 回归 | root + change 上下文 + 取消标志；无模式与变更集字段 | 回归 |
| `ConfigError()` 二值 | 回归 | Syntax / Invalid 可辨 | 回归 |
| `ElementFacts()` 字段面 | 回归 | with_code / unresolved 集合与 notes 保留 | 回归 |
| `FixTarget()` 二值 | 回归 | 二值与段序（拓扑段在前） | 回归 |
| `Report()` 别名同一性 | 回归 | `Report` 与 `ArchiDriftReport` 同一类型可互赋值 | 回归 |
| `drift/mod_test.rs` 结构诊断 14 类断言随动 | 修改 | `ALL` 长度 14；空模型 → `skipped`；结构错 → `errors` / `structuralErrors`；`apiWithoutPath` 换锚、报告形状与 status 同源原样复跑 | 修改 |
| `drift/config_test.rs` / `fact_test.rs` 随动 | 修改 | 检查项封闭集与 14 类诊断计数锚随动；既有断言全绿 | 修改 |
| `load_config()` 文件与字段边界 | 边界 / 异常 | 配置文件 0 字节 / 仅空白 / 顶层非对象 / 坏 JSON → `ConfigError::Syntax`；未知顶层键（多余字段）逐条断言；`ignore = []` / `exclude = []` 合法；`checks = []` → `ConfigError::Invalid`；超长 `reason`（>1000 字符）保留 | 回归 |
| `model_files()` 空域与目录边界 | 边界 | `models/` 缺席 / 零 `.toml` / 仅 `.md`·`.schema.json` → 空列表；`foo.toml/` 目录与 `.TOML` 后缀不入；100 文件递归字典序稳定 | 修改 |
| `model_hash()` / `assets_hash()` 规模与文件名边界 | 边界 | 空模型（无目录 / 零 toml）确定摘要；单 toml 改一字节即变；1000 文件规模稳定；文件名含空格 / emoji / 超长（>1000 字符路径）相对路径逐字参与 | 新增 |
| 枚举类型非法值拒绝 | 异常 | `ArchiDriftKind` / `ArchiApiFindingKind` / `ArchiCheckStatus` / `FixScope` / `ApiFindingSeverity` / `CheckError` / `ConfigError` / `FixTarget` 非法线词（`""` / 未知 / 大小写错写 / 旧词 `ambiguousOwner`）反序列化 → `Err` | 回归 |
| 报告集合与数值边界 | 边界 | `errors` / `warnings` / `apiFindings` / `occurrences` 空数组 / 单条 / 超大（1000 条）；`ArchiDriftModel` 计数 0 与非 0；`CheckInput` 取消标志 true / false；`ArchiApiFinding` 同元素对多命中聚合边界（0 / 1 / 多） | 回归 |
| `drift_fix_scope()` / `api_fix_scope()` 全值边界 | 回归 | 十值 / 十二值逐值映射对拍（含末位新值）；新增变体未补映射即编译期红（match 穷尽） | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统（`TempDir` 真实盘） | `std::env::temp_dir()` RAII `TempDir` 建 `<root>/.dev-team/architecture/models/**` 与 `src/**` 真实树；`assets_hash` / `model_hash` 以真实盘前后字节比对；「未改两跑逐字相同」跨两进程调用取值断言 | `assets_hash` / `model_hash` / `model_files` / 报告行 |
| 无（纯枚举与配置面） | `load_config` 以 JSON 片段内存构造 / 临时配置文件；枚举 / 映射断言零 IO | `FixScope` / `*_fix_scope` / 词表行 |
| 无时钟 / 无网络 / 无子进程 | 报告 `timestamp` 以固定构造参与序列化断言；不 mock 内部模块（`check` 调 `parse` / `scan` / `api` 真实组合） | 全部 describe |

### Backend.Core.Foundation -> packages/desktop/src-tauri/crates/core/foundation/src/lib_test.rs / packages/desktop/src-tauri/crates/core/foundation/src/layout/mod_test.rs

**粒度判定**：入口已声明（`…/foundation/src/lib.rs`）⇒ **模块级**、恰一个章节；`layout/mod.rs` / `lib.rs` / `lib.i.rs` 为模块内文件，登记 `## 间接覆盖`。**落点按规则**：模块级测试文件与入口同级 = `…/foundation/src/lib_test.rs`（`lib.rs → lib_test.rs`；本相位把该文件纳入设计落点，实现相位新建并在 `lib.rs` 尾按本 crate 既有 `#[cfg(test)] mod <名>_test;` 惯例挂载 `#[cfg(test)] mod lib_test;`）；既有 `layout/mod_test.rs` 保留既有断言、只做机械随动（删 `archi_graph_*` 断言），同列本章右侧、不另立章节（见 `## 不可测试项 2`）。

**测试面**：`foundation/src/lib.i.rs` 有效契约（13 op + 4 具名类型）——与 `design.md` 一致性核对通过（`archi_models_*` 语义修改 ↔ 既有 op；`archi_graph_*` 删除条目零命中）。按过程 4b：13 个操作与 4 个具名类型逐个映射为 `#### 待测功能` 条目，每条在 `#### 用例` 至少一行（用例落入口同级 `lib_test.rs`；`layout/mod_test.rs` 只保留既有断言随动）；本次变更另起 `design.md` 删除条目（`archi_graph_*` 4 函数 + 2 段名常量）。**用例条件**取 `design.md` C4 / D-10 + `workspace-layout-resolution` delta 场景（graph 族退役而 models 单点为模型与契约共用 / 相对串与服务族逐段一致 / 消费者与零 graph 串）+ AC-7。

#### 待测功能

- `is_archi_rel_path()`: 架构域 repo 相对路径判定（`/` 与 `\` 归一并判祖先）
- `archi_rel_dir()`: 架构域根 repo 相对路径（`/` 分隔、无前导 `./`）
- `archi_models_rel_dir()`: `<archi_rel_dir>/models`（模型 + 契约资产目录；返回值不变、语义扩容）
- `workspace_identity_segment()`: workspace 身份段派生
- `is_pruned_dir_name()`: 剪枝目录名判定
- `is_reserved_path()`: 保留路径判定
- `is_set()`: 取消标志读取
- `archi_models_dir()`: `<archi_dir>/models`（模型声明 + 契约资产目录单点；返回值不变、语义扩容为「模型 + 契约同目录」）
- `change_reports()`: 变更报告路径派生（slot 两值）
- `config_path()`: 工作区配置路径 `<root>/.dev-team/config.json`
- `domain_dir_name()`: 架构域目录名常量族出口
- `resolve()`: workspace 磁盘布局（进行中 / 已归档 / explores 三树）
- `change_test_reports_in()`: 测试报告目录派生
- `CancelFlag()`: 取消标志读端（克隆共享同一原子）
- `CancelHandle()`: 取消标志写端（构造面收口在读端）
- `Layout()`: workspace 磁盘布局三字段
- `ReportSlot()`: 报告槽位封闭三值（Test / Baseline / 另一值）
- `archi_graph_dir()` / `archi_graph_model_dir()` / `archi_graph_rel_dir()` / `archi_graph_model_rel_dir()`（design 公共 API，删除）: 整族退役，产品 `.rs` 与 `lib.i.rs` 契约条目零命中
- `GRAPH_DIR_NAME()` / `MODEL_DIR_NAME()`（design 公共 API，删除）: 两段名常量随族退役

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `archi_models_dir()` 返回值不变 | 正向 | `<root>/.dev-team/architecture/models`（root 尾分隔符 / 空路径 / 不存在 root 均纯推导正常返回，逐字不变） | 回归 |
| `archi_models_dir()` 语义扩容 | 边界 | doc 换「模型声明 + 契约资产同目录」；同值同函数（模型目录 == 契约资产目录 == `archi_models_dir(root)`） | 修改 |
| `archi_models_rel_dir()` 返回值不变与语义 | 正向 | `.dev-team/architecture/models`（`/` 分隔、无前导 `./`、无 `\`）；doc 语义扩容 | 修改 |
| `archi_graph_*` 四函数零命中 | 异常 | `foundation/src/layout/mod.rs` 与货架产品源码（剔 `*_test.rs`）零 `archi_graph_dir` / `archi_graph_model_dir` / `archi_graph_rel_dir` / `archi_graph_model_rel_dir`（`include_str!` 计数 + `pub fn` 扫描） | 修改 |
| `GRAPH_DIR_NAME` / `MODEL_DIR_NAME` 零命中 | 异常 | `layout/mod.rs` 源码零两常量；目录名清单不含 `graph` / `model` 段（`archi_models_dir` 不受影响） | 修改 |
| `foundation/src/lib.i.rs` 契约条目 | 异常 | `lib.i.rs` 零 `archi_graph_*`（原 3 条 op 已删，D-10）；`archi_models_dir` / `archi_models_rel_dir` doc 为语义扩容版；其余 op 逐字不变 | 修改 |
| `is_archi_rel_path()` 判定 | 回归 | `.dev-team/architecture/models/02-auth.toml` / `.dev-team/architecture` / `.dev-team\architecture\models\x.toml` 命中（反斜杠归一）；`openspec/architecture/...` / `.dev-team/archived/...` 不命中 | 回归 |
| `archi_rel_dir()` 相对串 | 回归 | `.dev-team/architecture`（结尾形态、`/` 分隔、无前导 `./`）；与服务族剥 root 前缀逐段一致 | 回归 |
| `workspace_identity_segment()` | 回归 | 既有身份段派生断言原样复跑 | 回归 |
| `is_pruned_dir_name()` / `is_reserved_path()` | 回归 | 既有判定正负样本原样复跑 | 回归 |
| `is_set()` | 回归 | 取消标志读端两态（克隆共享底层原子） | 回归 |
| `change_reports()` | 回归 | 两 slot 路径派生（Test 缺省 / Baseline） | 回归 |
| `config_path()` | 回归 | `<root>/.dev-team/config.json`；与 `archi_config_path` 无前缀关系 | 回归 |
| `domain_dir_name()` | 回归 | 常量族出口逐字 | 回归 |
| `resolve()` | 回归 | 三树布局同输入稳定可比；不存在 root 纯推导正常返回 | 回归 |
| `change_test_reports_in()` | 回归 | 目录派生逐字 | 回归 |
| `CancelFlag()` / `CancelHandle()` | 回归 | 读端克隆共享原子；写端构造收口（只能由读端 `handle()` 铸造） | 回归 |
| `Layout()` 三字段 | 回归 | 进行中 / 已归档 / explores 三树字段构造与比较 | 回归 |
| `ReportSlot()` 三值 | 回归 | 三值与缺省语义（Test 为缺省槽位） | 回归 |
| `layout/mod_test.rs` 既有断言随动 | 修改 | 删 `archi_graph_*` 断言；`archi_models_*` 及本模块余下既有断言逐字保留复跑（该文件只承接既有断言随动；新增模块级用例落 `lib_test.rs`） | 修改 |
| `archi_models_dir()` 参数边界 | 边界 | root = `""`（空 `Path`）/ `.` / 相对路径 / 尾分隔符（`/` 与 `\`）/ 不存在根 / 超长（>1000 字符）→ 纯推导正常返回且以 `models` 结尾、逐字一致（零 IO） | 新增 |
| `archi_models_rel_dir()` 常量边界 | 回归 | 与 `archi_rel_dir()` 前缀逐段一致、`/` 分隔、无前导 `./`、无尾 `/`、无 `\`；多次调用逐字相等 | 回归 |
| `is_archi_rel_path()` 边界全集 | 边界 | `""` / `".dev-team"` / `".dev-team/"` / `".dev-team/architecture2/x"` / `"x/.dev-team/architecture"` / `"../.dev-team/architecture"` / `".DEV-TEAM/architecture"` 不命中；`".dev-team/architecture"` / `".dev-team/architecture/x.toml"` / 超长路径（>1000 字符）命中 | 回归 |
| `is_pruned_dir_name()` / `is_reserved_path()` 边界 | 边界 | `""` / `"."` / `".."` / 单字符 / 超长名 / 含路径分隔符名 / 保留设备名大小写变体（`CON` / `con`）逐条正负样本 | 回归 |
| `config_path()` / `change_reports()` / `change_test_reports_in()` / `resolve()` 参数边界 | 边界 | root = `""` / 尾分隔符 / 不存在根 / 超长 root；`change_reports` 两 slot（Test 缺省 / Baseline）；`change_test_reports_in` 超长 change id（>1000 字符）纯推导正常返回 | 回归 |
| `ReportSlot()` 枚举值边界 | 回归 | 三值逐值可辨（Test 缺省 / Baseline / 第三值）；非法枚举值若有 serde 派生则拒绝（否则编译面穷尽断言） | 回归 |
| `CancelFlag()` / `CancelHandle()` 边界 | 边界 | 初始 `is_set() == false`；`set` 后 `true`；克隆共享同一原子（一侧 set 另一侧可见）；`CancelHandle` 只能由读端 `handle()` 铸造（编译面锚） | 回归 |
| `lib.i.rs` 契约条目全集核对 | 回归 | 13 条 op 逐名在位（`archi_models_dir` / `archi_models_rel_dir` / `archi_rel_dir` / `change_reports` / `change_test_reports_in` / `config_path` / `domain_dir_name` / `is_archi_rel_path` / `is_pruned_dir_name` / `is_reserved_path` / `is_set` / `resolve` / `workspace_identity_segment`）+ 4 类型逐名在位（`CancelFlag` / `CancelHandle` / `Layout` / `ReportSlot`） | 修改 |
| `lib_test.rs` 挂载与端口声明回归 | 回归 | `foundation/src/lib.rs` 含 `#[cfg(test)] mod lib_test;`（新增挂载行）且既有 `pub mod`（`cancel` / `identity` / `layout` / `prune` / `windows_name`）与 4 个既有 `mod *_test;` 逐字不变 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无（纯路径推导，零 IO） | 全部函数为纯路径推导：入参 root 以字符串 / `Path` 内存构造（含不存在 root、尾分隔符、空串）；源码自证用 `include_str!`；不碰 fs | 全部 describe |

### Backend.Infra.AgentRuntime -> packages/desktop/src-tauri/crates/infra/agent/src/lib_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/compose_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/preclose_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/protect/reason_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/protect/mod_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/protect/rules_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/loop_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/runner_test.rs / packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view_test.rs

**粒度判定**：入口已声明（`…/agent/src/lib.rs`）⇒ **模块级**、恰一个章节；`sdk/archi_tool.rs` / `sdk/mount.rs` / `archi_knowledge.rs` / `archi-knowledge.md` / `compose.rs` / `sdk/protect/reason.rs` / `sdk/preclose.rs` / `sdk/atomic.rs`（零改）/ `lib.rs` 为模块内文件，登记 `## 间接覆盖`；右侧含入口同级 `lib_test.rs` 与 `design.md` 修改文件表明列的 11 份随动测试文件。

**测试面**：`infra/agent/src/lib.i.rs` 有效契约（9 op + 11 具名类型，本批零 diff）——按过程 4b：9 个操作与 11 个具名类型逐个映射；`design.md`「工具面」表 3 行（`archi_element` 参数面 / 响应面、`archi_relation`）不在该协议的 op / 具名类型面内（`design.md` D-16 明写接口面留白 / 无可用契约；模块内面条目，`## 不可测试项 1`），另起条目；知识面 / 锁面 / 收口面取 `design.md` 修改文件表 + C6 / C7 + spec。**用例条件**取 `design.md` C6 / C7 / D-14 + `desktop-archi-agent`（写工具面 / 响应体与错误面 / 冷启动 / 知识注入）、`desktop-write-protection`（拒绝指令文案 / 会话级写入禁区 / 架构域路径不在内置锁面）、`desktop-agent-execution`（protect 位装配）、`desktop-archi-chat`（写权落点）、`desktop-archi-gate` 场景 + AC-4 / AC-9。

#### 待测功能

- `catalog()`: 模型目录读取（两级目录根，建议面）
- `parse_model_spec()`: 模型名后缀解析（裸名 + 窗长候选；非法后缀 `ModelSpecError`）
- `compose_turn()`: 组合根装配一轮（内核 + runner + store 查询面）
- `tool_surface()`: 按注入面组装工具定义（名字清单 → 挂载清单；非法名显式 Err）
- `write_atomic()`: 原子写盘单点（父目录缺失即 Err，语义零改）
- `init_engine_log()`: 引擎日志初始化
- `append_engine_log()`: 引擎日志追加
- `install_engine_panic_hook()`: 引擎 panic hook 安装
- `session_query()`: 会话查询面
- `ComposedTurn()`: 组合根装配产物
- `CatalogModel()`: 模型目录单模型条目
- `CatalogProtocol()`: 模型目录单协议段
- `ModelCatalog()`: 两级模型目录根
- `EngineConfig()`: 引擎门面连接配置字段面
- `ModelSpec()`: 模型名解析产物
- `ModelSpecError()`: 模型名后缀非法错误
- `EngineKind()`: 引擎二值（cli / sdk）
- `KernelWorkerPort()`: worker 会话执行器
- `EngineFacade()`: 引擎门面（`runner_for` 唯一 match 点等）
- `ResumeTranscript()`: 续会话转录装载缝类型
- `archi_element` 参数面（design 工具面，修改）: 删 `file` / `create` / `cascade` 三键；`action = delete` 只取 `element` / `expect`；`action = upsert` 由 FQN 自动寻址
- `archi_element` 响应面（design 工具面，修改）: 删 `reordered`；删除臂 `hash: null` / `removed: true` / `file` 恒在场；写回臂 `hash` 照旧
- `archi_relation` 参数面 / 响应面（design 工具面，修改）: 删 `reordered`；键面恰八项（`warnings` / `action` / `from` / `to` / `file` / `hash` / `created` / `changed`）；参数面零变
- `mount.rs` 描述面（design C6）: `archi_element` 参数删三键、`action` 描述改「delete（删；只取 element / expect）」；描述去 cascade / reordered 两段；`archi_relation` 描述删 reordered 句；`WRITE_LIMITS.file` 退役
- `archi_knowledge.rs` / `archi-knowledge.md`（design C6）: 目录方位两段并一段（只引 `archi_models_rel_dir`：`<叶段>.toml` 与 `<叶段>.md` 同目录伴生）；冷启动句改 `archi_element(upsert, 单段 FQN, kind)`；体量锚重测重冻
- `model_write_lock`（design C7 / D-14）: 挂锁格恰一条 `**/{archi_models_rel_dir}/**`（reason = `session_lock_template()`）；不挂锁格（archi 源 / change 通用会话 / 三写权相位）零改
- `session_lock_template`（design C7 / D-14）: 单模板四要素（② 改「架构模型与契约资产在本会话相位不可写」；③ 并入契约侧三条指路）；`contract_lock_template` / `CONTRACT_LOCK_TEMPLATE` 删
- `preclose touched`（design C7）: 前缀数组缩为单条 `format!("{}/", archi_models_rel_dir())`；`assets_hash` 比对语义不变
- `commit` 删除分支 / 写回分支（design C6）: `removed` 走 `evaluate_target` → `fs::remove_file`（不删空目录）；写回保留 `create_dir_all` + `atomic::write_atomic`；建目录失败文案点名

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `archi_element` 参数面删三键 | 正向 / 异常 | `parameters` 内 `file` / `create` / `cascade` 零命中；`action` 二值（upsert / delete）；`delete` 臂只取 `element` / `expect`；值域与上限派生不变（`ElementKind::ALL` / `WriteAction` 二值） | 修改 |
| `archi_element` upsert 走通并自动寻址 | 正向 | `archi_element { upsert, Backend.Core.Billing, kind: module, path: [...], summary }` → 元素文件 `models/Backend/Core/Billing.toml` 新建（表头 `# Backend.Core.Billing`、字段规范序）、响应 `created = true`、`changed` 覆盖给予字段、`file` 为派生路径、`hash` 为新值、键面零 `reordered`；同值再调 → `created = false`、`changed = []`、盘上字节零变化 | 修改 |
| `archi_element` 响应面形状 | 正向 | 响应键集：`warnings` / `action` / `element` / `file` / `hash` / `created` / `changed` / `relations` / `counts` / `model`；删除臂 `hash = null`、`removed` 出线（Q-5 裁决项，见 `## 不可测试项 6`）、`file` 恒在场（repo 相对 POSIX 串）、`created = false`、`changed = []`、`counts = { elements: 0, relations: 0 }`、`model` = 前值 −1 元素 −该文件关系数；键面零 `reordered` | 修改 |
| `archi_element` 删除臂阻塞与真删 | 异常 / 正向 | 有子 → `is_error`（`DeleteHasChildren`）；有入边（别文件 `B → A`）→ `is_error`（`DeleteHasRelations`，事实段 / 判据句「被入边引用」）；无子无入边只有出边 → `Ok`：目标 toml 被真删、出边随文件消失、空目录保留、盘上其余字节零变化 | 修改 |
| `commit` 删除分支与写回分支 | 边界 | `outcome.removed` → `evaluate_target` 照旧 → `fs::remove_file`（不删空目录）；写回分支 `create_dir_all` 先于 `write_atomic`（`sdk/atomic.rs` 的「父目录缺失即 Err」语义零改＝壳层 `commands/atomic_test` 两条断言保持绿） | 修改 |
| 冷启动首元素（目录缺席） | 边界 | `models/` 不存在根上 `archi_element { upsert, "Backend", kind: "package" }` → `Ok`：`models/Backend.toml` 落盘（`# Backend` + `[element."Backend"]` + `kind = "package"`）、`created = true`、`file` 派生、`hash` 新值；`warnings` 含 `docMissing`（不阻断） | 新增 |
| 冷启动多段无父拒 | 异常 | 多段 FQN 无父（`Backend.Core`）→ `Err` `ParentMissing`（祖先须显式声明，不自动补）；空模型目录（在但为空）照常 `Ok` | 修改 |
| 建目录失败文案 | 异常 | `models/` 不可建（只读 / 权限）→ `Err` 含「目录创建失败（路径）：错误」形态，MUST NOT 落为「写入临时文件失败」 | 新增 |
| 写工具自证零落盘 | 异常 | 坏渲染边界（`apis = [""]` 等）→ `Err` 零落盘（盘上字节零变化）；`Err` 第一行自足（含 `重试：` / `下一步：` / `改用 <工具名>` 或可复制 JSON 片段） | 回归 |
| `archi_relation` 响应键面与删 reordered | 正向 | 响应恰八项（`warnings` 恒空数组 / `action` / `from` / `to` / `file` / `hash` / `created` / `changed`）；零 `relations` / `counts` / `model`；零 `reordered`；参数面零变（`action` / `from` / `to` / `desc` / `apis` / `types` / `expect`） | 修改 |
| `mount.rs` 描述面 | 正向 / 异常 | `archi_element` 描述 / 参数删 `file` / `create` / `cascade` 三键；`action` 描述「delete（删；只取 element / expect）」；`archi_relation` 描述删 reordered 句；两工具描述含「坏文本不可产出」「`expect` / `hash` 闭环」「删除 = 真删文件（阻塞只看子元素与入边）」「落点自动派生」；零字段形态示例、零 cascade / reordered 措辞；`WRITE_LIMITS.file` 退役 | 修改 |
| `archi-knowledge.md` 冷启动句 | 正向 | 冷启动句 = `archi_element(upsert, 单段 FQN, kind)`（去 `file` / `create=true` 与「首元素只能单段 FQN + 显式 file」）；「模型声明目录为空」措辞随动；七段结构与既有禁针（schema 词汇 / 结构诊断词）零命中 | 修改 |
| `archi_knowledge.rs` 目录方位一段化 | 正向 | 程序追加段恰含**一段**目录方位（`<archi_models_rel_dir>`：`<叶段>.toml` 与 `<叶段>.md` 同目录伴生）；零契约索引串；零 `archi_graph_model_rel_dir` / `archi_graph_rel_dir` 消费 | 修改 |
| `archi_knowledge_test` 体量锚重冻 | 边界 | 骨架与全文两处精确 `assert_eq!` 与三处门限文案按改写后实测同批冻结（MUST NOT 抬锚）；全文不超新门限；删除段不得涉三资产分工 / 模块文档要点 / 拓扑登记 / 设计顺序 / 手改出口 / 留给判断 | 修改 |
| `model_write_lock` 挂锁格恰一条 | 正向 / 异常 | `source = "archi"` 与 `(proposal / dev-design / code-analyze, executor)` → `protect = None`（不挂锁）；`implement/executor` / `dev-design/evaluator` / `code-analyze/evaluator` / `explore` / `debug` / 畸形 `source_ref` / `test-gen/executor` → `protect = Some([一条：**/{archi_models_rel_dir}/**])`（fail-closed）；规则 glob 经 `foundation::layout` 派生（零行内字面量）；挂锁格数恰 1（旧两条零命中） | 修改 |
| `session_lock_template` 单模板四要素 | 正向 / 异常 | 四要素：① 携路径与工具名 `%t`（`write` / `edit` / `bash` 三形态）；② 「架构模型与契约资产在本会话相位不可写」；③ 补救路径（写进 `design.md` / `tasks.md` 并停止写入，或改用架构页会话；契约与代码不符时先确认哪一方对——契约对就改代码追上它，契约不可实现 / 写错就停下述冲突等裁决）；④ 「不要改用其他命令或工具尝试绕过」；`contract_lock_template` / `CONTRACT_LOCK_TEMPLATE` 零命中、模板恰一份只定义一处 | 修改 |
| 会话锁覆盖面（工具面） | 正向 / 异常 | 非白名单相位 `write` / `edit` / `bash`（重定向 / `tee` / node-inline / `git checkout <ref> -- <path>`）写 `models/**/*.toml` 与同目录 `.md` → 同一相位锁串（模型与契约同锁同串）；`.i.rs` / `.i.ts` / `config.json` 放行；白名单相位与架构页会话 `evaluate = None`；内置清单仍恰 `config.json` 一条（`models/**` 不入内置面） | 修改 |
| 用户显式规则命中写工具 | 异常 | 用户规则 glob 模型路径 + 白名单相位 + `archi_element` 写该落点 → 同一 `ProtectRules` 拒绝（`%s` = 解析出的目标路径、`%t` = `archi_element`）、盘上字节零变化；未命中落点照常写入 | 修改 |
| `preclose touched` 单前缀 | 正向 | `preclose.rs` `touched` 前缀数组恰一条 `models/`（旧 `graph/model/` 前缀零命中）；`assets_hash` 比对语义不变；改任一 `models/**` 文件被记为 touched | 修改 |
| `lib_test.rs` 既有回归锚 | 回归 | 模块级既有回归（`crate` 根导出面 / `engine_kind` / `resume_transcript` 等）原样复跑 | 回归 |
| `sdk/loop_test.rs` / `sdk/runner_test.rs` / `sdk/archi_drift_view_test.rs` 随动 | 修改 | 夹具与断言随新工具面 / 新诊断值域随动（`archi_check` 读面、会话循环不引退役名）；既有断言全绿 | 修改 |
| `catalog()` | 回归 | 两级目录根形状（protocols / models 非空不变量）与建议面语义原样复跑 | 回归 |
| `parse_model_spec()` | 回归 | 裸名 + 窗长候选；非法后缀 `ModelSpecError` 含模型名原文与原因（不含凭据） | 回归 |
| `compose_turn()` | 回归 | 组合根装配产物（内核 / runner / store 查询面）形状不变；`SessionInjections` 六位形态零改 | 回归 |
| `tool_surface()` | 回归 | 名字清单 → 定义组装；非法名显式 Err；`archi_element` / `archi_relation` 定义取自挂载清单 | 回归 |
| `write_atomic()` | 回归 | 原子写盘（同目录临时文件 + rename）；父目录缺失即 Err（语义零改） | 回归 |
| `init_engine_log()` / `append_engine_log()` / `install_engine_panic_hook()` / `session_query()` | 回归 | 四 op 既有断言原样复跑 | 回归 |
| `ComposedTurn()` / `CatalogModel()` / `CatalogProtocol()` / `ModelCatalog()` / `EngineConfig()` / `ModelSpec()` / `ModelSpecError()` / `EngineKind()` / `KernelWorkerPort()` / `EngineFacade()` / `ResumeTranscript()` | 回归 | 11 个协议类型字段面 / serde 往返 / 构造断言原样复跑（零 diff） | 回归 |
| `archi_element` 入参字符串 / 集合 / 枚举边界 | 边界 / 异常 | `element = ""` → `Err`（新建臂 `FqnInvalid` / 删除臂 `ElementNotFound`）；1200 字符合法 FQN → `Ok` 落派生路径不截断；`element` 含 `\n` / 空白 / 引号 / 方括号 / `#` → `FqnInvalid`；`relations = []` / 单元素 / 同批 100 条唯一 `to` → 四计数和 = 入参数；`relations` 重复 `to` / `delete` 带字段 → `Err`（1 基下标 + `action` + `to` / 三字段互斥）；`action` / `kind` 非法枚举值 → serde 拒并列全合法值；`expect` 四态（`None` / `Some("")` / 过期 / 当前值） | 新增 |
| `archi_element` 响应键集边界 | 边界 | 写回 / 删除两臂键集同形（`warnings` / `action` / `element` / `file` / `hash` / `created` / `changed` / `relations` / `counts` / `model` + `removed`（Q-5））；`counts` / `model` 零值与 300 元素大值；`warnings` 空数组与六条各一；`changed` 空（幂等）与多字段；零 `reordered` | 新增 |
| `archi_relation` 入参边界 | 边界 / 异常 | `from = ""` / `to = ""` → `Err` `RelationEndpointMissing`；超长 `desc`（>1000 字符）往返逐字；`apis` / `types` 空数组（清空）/ 单元素 / 超大（1000 项）；`expect` 四态；响应八键恒在场（`warnings` 恒空数组、`hash` 写后值） | 新增 |
| `model_write_lock` 挂锁格边界 | 边界 / 异常 | `source_ref` 畸形全集（`""` / `"a"` / `"a/b/c"` / 未知相位 / 未知角色 / 多余空白）→ fail-closed 挂锁一条；相位 × 角色矩阵逐格（挂锁 / 不挂锁）；规则数组长度恰 1、glob 逐字 `**/.dev-team/architecture/models/**` | 修改 |
| `session_lock_template` 文案边界 | 边界 | 占位符 `%s` / `%t` 全替换无残留 `%`；超长路径（>1000 字符）与含空格路径替换逐字；空路径替换后模板四要素仍齐备；模板恰一份定义（`CONTRACT_LOCK_TEMPLATE` / `contract_lock_template` 零命中） | 修改 |
| `preclose touched` 前缀边界 | 边界 | `models/a.toml` 命中；`models2/a.toml` / `x/models/a.toml` 不命中；`touched` 空列表 → 零变化；多文件 touched 逐条判定 | 修改 |
| `archi_knowledge` / 体量锚边界 | 边界 | 骨架 / 全文 / 目录方位段逐字断言；字节锚（`lf_bytes`）精确相等（含空行与末尾换行）；超门限即红；段数恰 7；`<archi_models_rel_dir>` 单段与 `<叶段>.toml` / `<叶段>.md` 同目录伴生句在场 | 修改 |
| 9 op 入参边界 | 边界 / 异常 | `catalog` 空目录 / 不存在目录 → 空目录根不 panic；`parse_model_spec` `""` / 超长模型名（>1000 字符）/ 非法后缀 → `ModelSpecError`；`tool_surface` 空清单 / 未知名 / 重复名 / 超长清单（100 项）→ 显式判定；`write_atomic` 空内容 / 父目录缺失 → `Err`；`session_query` 空结果 / 多结果；`EngineKind` 非法线词拒绝 | 回归 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 文件系统（`tempfile::TempDir` 真实盘） | 真实临时根落 `models/<段链>/<叶段>.toml` 树；删除 / 建目录 / 零落盘以真实盘字节与目录 `snapshot()` 前后对比断言；只读目录场景以权限或坏路径构造 | 全部 `archi_element` / 删除 / 冷启动 / `preclose` 行 |
| 进程内注入端口（`ArchiContext.writer` 等既有端口） | 作为被测 API 显式入参 / 注入依赖，按需传真实实现或 `None`（端口缺席臂）；不替身内部模块（`archi::edit` / `archi::display` / `ProtectRules` / `SessionInjections` 真实组合） | `archi_element` / `archi_relation` / `tool_surface` 行 |
| 引擎 provider（既有 mock 引擎） | 既有 `sdk` 测试的 mock 流 / 假引擎沿用（`loop_test` / `runner_test` 既有装置）；本变更不改引擎行为 | `sdk/loop_test` / `sdk/runner_test` 随动行 |
| 知识文本 | 零 mock：`include_str!` 读真实 `archi-knowledge.md`（与运行时同一份字节）；体量按 `lf_bytes(trim_end)` 实测 | 知识 / 体量锚行 |

### packages/desktop/src/types/generated/bindings.ts -> packages/desktop/src/lib/ipc.test.ts

**粒度判定**：`Desktop.GeneratedBindings` 的 `entry = "none"`（显式无入口，`absence = disabled`）⇒ **文件级降级、零模块级章节**；`api = "none"`（显式无接口面）⇒ 无有效契约；测试面取 `design.md` 修改文件表本行（`bindings.ts` 重生成）+ 文件公开导出（`ArchiDiagnosticKind` 值域）+ spec。`packages/desktop/src/lib/ipc.test.ts` 归属 `Desktop`（不在 `### 涉及模块` 九组内，`design.md` `### 无归属` 已登记）——它是本生成物的观察面测试文件，列于本两章右侧，不另立 `Desktop` 源文件章节（`ipc.ts` 零改动）；见 `## 不可测试项 8`。

#### 待测功能

- `ArchiDiagnosticKind`（union）：14 值字面量联合，新三值 `multipleElementsInFile` / `misfiledElement` / `relationNotOwned` 追加在末（既有 11 相对序不变；`entryOutsidePath` 零命中）
- 生成物其余面零 diff（`bindings.ts` 仅 `ArchiDiagnosticKind` 值域随重生成变化；手改零容忍）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ArchiDiagnosticKind` union 14 值有序 | 正向 | 读 `bindings.ts`：`ArchiDiagnosticKind` 联合字面量恰 14 值，前 11 为既有序（`syntaxError` … `outsidePath` / `duplicatePath`），末 3 为 `multipleElementsInFile` → `misfiledElement` → `relationNotOwned`；`Set(union).size == 14` | 修改 |
| `ArchiDiagnosticKind` 旧词与退役词零命中 | 异常 | `bindings.ts` 零 `entryOutsidePath` / `ambiguousOwner` / `domain`；不虚构额外值 | 修改 |
| `bindings.ts` 其余面零 diff | 回归 | `ArchiDiagnosticKind` 之外既有导出断言（`ArchiDriftKind` 十值、`ElementKind` 三值、`EntryAbsence` 两值、`ArchiResolvedEntry` 三字段、`ArchiDriftSuppressedEntry` 五键）原样复跑 | 回归 |
| `ArchiDiagnosticKind` 非法值与字面量边界 | 异常 | 未知词 / 空串 / 大小写错写（`"Misfiledelement"`）/ 旧词（`entryOutsidePath` / `ambiguousOwner`）不在 union 内；14 个字面量去重后恰 14 个且皆非空小写驼峰串 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无（纯文本观察面） | `generatedSource('src/types/generated/bindings.ts')` 读真实文件文本 + `unionLiteralsOf` 解析；零 mock、不手改生成物 | 全部 describe |

### packages/desktop/src/types/generated/bindings.zod.ts -> packages/desktop/src/lib/ipc.test.ts

**粒度判定**：同一 `Desktop.GeneratedBindings` 文件级降级（`entry = "none"`、`api = "none"`）；左侧写源文件路径；右侧 `packages/desktop/src/lib/ipc.test.ts`（`design.md` `### 无归属` 登记的测试面：`toHaveLength(11)` → 14）。`bindings.zod.check.ts` 零改（手写桩，判据是能编译，见 `## 不可测试项 9`）。

#### 待测功能

- `ArchiDiagnosticKindSchema`（zod literal 联合）：14 值与 `bindings.ts` union 逐值同序；长度锚 `toHaveLength(14)`（旧 11 → 14）
- 生成物双面同源：union 字面量序 == zod literal 序

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---|---|---|---|
| `ArchiDiagnosticKindSchema` 14 literal | 正向 | 读 `bindings.zod.ts`：`zodLiteralsOf(source, 'ArchiDiagnosticKind')` 恰 14 值、与 `bindings.ts` union 逐值相等（同序）；`slice(9, 11)` 仍为 `['outsidePath', 'duplicatePath']`（既有末位不位移）；`slice(11)` 为三新值 | 修改 |
| 前端长度锚随动 | 修改 | `ipc.test.ts` 的 `expect(structural).toHaveLength(14)`（旧 `toHaveLength(11)` 零命中）；`source` 零 `"domain"` / `"ambiguous"` / `entryOutsidePath` | 修改 |
| 生成物双面同源回归 | 回归 | 既有「union 字面量序 == zod literal 序」对拍断言（`ArchiDriftKind` 等）原样复跑；`bindings.zod.check.ts` 零改动、类型面仍可编译 | 回归 |
| `ArchiDiagnosticKindSchema` 非法值与边界 | 异常 | zod 枚举对未知词 / 空串 / 大小写错写 / 旧词拒绝；14 literal 去重后恰 14 个且与 `bindings.ts` union 长度、顺序逐值相等；与 crates 侧 `DiagnosticKind::ALL` 的 14 个 `as_str` 词同序对拍 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---|---|---|
| 无（纯文本观察面） | `generatedSource('src/types/generated/bindings.zod.ts')` + `zodLiteralsOf` 读真实生成物文本；零 mock、零手改 | 全部 describe |

---

## 间接覆盖

<!-- 本次修改 / 新增的内部文件（入口已声明模块内、导出不在测试面内、或未设直接用例的文件）逐条登记；未修改 / 未新增的既有内部文件不登记。`Backend.Core.Archi.Edit` 的 `edit/warnings.rs`、`Backend.Core.Archi.Graph` 的 `graph.i.rs`、`Backend.Core.Archi.Parse` 的 `parse/mod.i.rs`、`Backend.Core.Archi` 的 `lib.i.rs`、`Backend.Infra.AgentRuntime` 的 `lib.i.rs`、`sdk/atomic.rs` 零改动，不登记。`tests/corpus/**` 语料随 `tests/golden_test.rs` 用例行承接，不单列。`Desktop.GeneratedBindings` 两份生成物为文件级测试单元（各立章），不登记本表。`### 无归属` 契约资产（模型声明 / 9 份模块文档 / `package.json`）不属模块内文件，见 `## 不可测试项 8`。 -->

| 模块 FQN | 内部文件 | 覆盖它的模块级用例 | 依据 |
|---|---|---|---|
| `Backend.Core.Archi` | `crates/core/archi/src/lib.rs`（改：出口面删退役名、增 `element_path`） | `lib_test.rs` 的「`element_path()` 根出口在位」「根出口退役名零命中」「`apply_*` 返回 `Result<String, EditError>`」「`plan_*` 根出口签名回归」行 | `design.md` C9 / 修改文件表 `lib.rs` 行 / AC-4 / AC-7 |
| `Backend.Core.Archi.Api` | `crates/core/archi/src/api/paths.rs`（改：新增 `element_path`，共用 `dir_segments` / `leaf_name`） | `Backend.Core.Archi.Api` 章「`element_path()` 嵌套 / 单段 / 非法 / 共用派生单点」行 | `design.md` C3 / 修改文件表 `api/paths.rs` 行 / AC-3 |
| `Backend.Core.Archi.Api` | `crates/core/archi/src/api/mod.rs`（改：模块头注释 `graph/model/*.toml` → `models/**/<叶段>.toml`，文案级） | `Backend.Core.Archi.Api` 章「既有夹具随动」行 + `lib_test.rs` 零旧词自证 | `design.md` 修改文件表 `api/mod.rs` 行 / 术语随动 |
| `Backend.Core.Archi.Api` | `crates/core/archi/src/api/mod.i.rs`（**协议已落盘**：`Ops` 增 `element_path`） | `Backend.Core.Archi.Api` 章 `element_path()` 全部行 + 协议一致性核对 | `design.md` 公共 API `element_path` / 修改文件表 `api/mod.i.rs` 行 / D-2 |
| `Backend.Core.Archi.Parse` | `crates/core/archi/src/parse/mod.rs`（改：`parse_dir` 递归 `models/**/*.toml`、不双扫、字典序） | `Backend.Core.Archi.Parse` 章 `parse_dir()` 全部行 | `design.md` C1 / 修改文件表 `parse/mod.rs` 行 / AC-1 |
| `Backend.Core.Archi.Parse` | `crates/core/archi/src/parse/toml.rs`（改：`to_model` 产 `multipleElementsInFile`） | `Backend.Core.Archi.Parse` 章 `to_model()` 三行（两元素 / 三元素与单元素 / 一次报全） | `design.md` C1 / 修改文件表 `parse/toml.rs` 行 / AC-2 |
| `Backend.Core.Archi.Graph` | `crates/core/archi/src/graph.rs`（改：`diagnostics()` 八类固定序 + 两新判据；`use foundation::layout::archi_models_rel_dir`） | `Backend.Core.Archi.Graph` 章「`diagnostics()` 八类固定序」「`misfiledElement` 三行」「`relationNotOwned` 三行」「期望路径经布局单点派生」行 | `design.md` C1 / 修改文件表 `graph.rs` 行 / AC-2；新边 `Graph → Foundation` |
| `Backend.Core.Archi.Dto` | `crates/core/archi/src/dto.rs`（改：`ArchiDiagnosticKind` 14 值、`change_summary` 目录源换 `archi_models_dir`） | `Backend.Core.Archi.Dto` 章 `ArchiDiagnosticKind()` 三行 + `change_summary()` 两行 + `DiagnosticKind()` 别名行 | `design.md` C2 / D-12 / 修改文件表 `dto.rs` 行 / AC-2 / AC-7 |
| `Backend.Core.Archi.Dto` | `crates/core/archi/src/dto.i.rs`（**协议已落盘**：同 3 变体 + doc 十四值） | `Backend.Core.Archi.Dto` 章 `ArchiDiagnosticKind()` 行 + 协议一致性核对 | `design.md` 类型定义 `ArchiDiagnosticKind` 行 / 修改文件表 `dto.i.rs` 行 |
| `Backend.Core.Archi.Edit` | `crates/core/archi/src/edit/mod.rs`（改：删 `ElementSpec.file` / `create`；`check_target` 两情形；`FqnInvalid` 接 `is_fqn`；`plan_element_delete` 去 `cascade`；删 `apply_element_delete` / `DeleteSet` / `cascade_set` / `collect_subtree` / `is_single_model_file_name`；`WriteOutcome` 换形；`new_file_content` 表头 `# <FQN>`；删 `backfill_header_counts` / `header_block_end` / `digit_end`；`finish` 单趟；`plan_relation_upsert` 新关系落 `element_path(from)`） | `Backend.Core.Archi.Edit` 章「`ElementSpec()`」「`plan_element_upsert()` 三行」「`FqnInvalid`」「新建元素其余前置」「`WriteOutcome()`」「`plan_element_delete()` 四行」「`plan_relation_upsert()` 两行」「表头 `# <FQN>` 与存量括号保留」「退役表头件零命中」「退役件零命中」行 | `design.md` C3 / D-3 / D-6 / D-7 / 修改文件表 `edit/mod.rs` 行 / AC-3 / AC-4 / AC-5 |
| `Backend.Core.Archi.Edit` | `crates/core/archi/src/edit/layout.rs`（改：`normalize` 只留 section 序、返回 `()`；删 `Reorder` / `REORDER_BLOCKS_CAP` / LCS 最小移动族） | `Backend.Core.Archi.Edit` 章「`layout::normalize()` section 序」「`layout::normalize()` 序违例零诊零 Err」「退役布局件零命中」行 | `design.md` C3 / 修改文件表 `edit/layout.rs` 行 / AC-5 |
| `Backend.Core.Archi.Edit` | `crates/core/archi/src/edit/messages.rs`（改：`EditErrorKind` 20 值、`ALL` / `criterion()` 同步、判据句改、`FqnInvalid` doc 补 `is_fqn`） | `Backend.Core.Archi.Edit` 章「`EditErrorKind()` 20 值对拍」「`EditErrorKind()` 三旧值零命中」行 + `Backend.Core.Archi` 章 `vocabulary_test` 行 | `design.md` C3 / D-5 / 修改文件表 `edit/messages.rs` 行 / AC-6 |
| `Backend.Core.Archi.Edit` | `crates/core/archi/src/edit/mod.i.rs`（**协议已落盘**：删 `DeleteSet` / `Reorder`、`EditErrorKind` 20 值、`ElementSpec` 去 `file` / `create`、`WriteOutcome` 换形） | `Backend.Core.Archi.Edit` 章类型面全部行 + 协议一致性核对 | `design.md` 类型定义 `ElementSpec` / `WriteOutcome` / `EditErrorKind` / `Reorder` / `DeleteSet` 行 / 修改文件表 `edit/mod.i.rs` 行 |
| `Backend.Core.Archi.Drift` | `crates/core/archi/src/drift/mod.rs`（改：`model_files` / `model_hash` 扫 `models/**/*.toml`；`collect_assets` keep 加 `.toml`） | `Backend.Core.Archi.Drift` 章「`assets_hash()` 三行」「`model_files()`」「`model_hash()`」行 | `design.md` C5 / 修改文件表 `drift/mod.rs` 行 / AC-8 |
| `Backend.Core.Archi.Drift` | `crates/core/archi/src/drift/report.rs`（改：模块头注释「诊断十一类」→「诊断十四类」，文案级） | `Backend.Core.Archi.Drift` 章「`report.rs` 注释十一→十四」行 | `design.md` 修改文件表 `drift/report.rs` 行 / AC-2 同批 |
| `Backend.Core.Foundation` | `crates/core/foundation/src/layout/mod.rs`（改：删 4 个 `archi_graph_*` 函数 + 2 段名常量；`archi_models_*` doc 语义扩容） | `Backend.Core.Foundation` 章「`archi_models_dir()`」「`archi_models_rel_dir()`」「`archi_graph_*` 四函数零命中」「`GRAPH_DIR_NAME` / `MODEL_DIR_NAME` 零命中」行 | `design.md` C4 / D-10 / 修改文件表 `layout/mod.rs` 行 / AC-7 |
| `Backend.Core.Foundation` | `crates/core/foundation/src/lib.i.rs`（**协议已落盘**：删 3 条 `archi_graph_*` op；`archi_models_*` doc 扩容） | `Backend.Core.Foundation` 章「`foundation/src/lib.i.rs` 契约条目」行 | `design.md` 公共 API `archi_models_dir` / `archi_models_rel_dir` / `archi_graph_*` 行 / D-10 |
| `Backend.Core.Foundation` | `crates/core/foundation/src/lib.rs`（改：新增 `#[cfg(test)] mod lib_test;` 测试挂载行；既有 `pub mod` 与 4 个既有 `mod *_test;` 声明零改） | `Backend.Core.Foundation` 章「`lib_test.rs` 挂载与端口声明回归」行 + 该章 `lib_test.rs` 全部模块级用例行（经入口 `lib.rs` 暴露的 `layout` 模块取数） | `design.md` 入口读数（`resolvedEntry.path = …/foundation/src/lib.rs`）/ 过程 5 落点规则 / `## 不可测试项 2` |
| `Backend.Infra.AgentRuntime` | `crates/infra/agent/src/sdk/archi_tool.rs`（改：`ElementWriteInput` 删 `file` / `create` / `cascade`；`spec()` 同步；`delete` 臂调 `plan_element_delete`；`commit` 增 `removed` 分支；响应删 `reordered`、删除臂 `hash: null`） | `Backend.Infra.AgentRuntime` 章「`archi_element` 参数面」「upsert 走通」「响应面形状」「删除臂阻塞与真删」「`commit` 删除分支与写回分支」「冷启动」「建目录失败文案」「`archi_relation` 响应键面」行 | `design.md` C6 / 修改文件表 `sdk/archi_tool.rs` 行 / AC-4 / AC-9 |
| `Backend.Infra.AgentRuntime` | `crates/infra/agent/src/sdk/mount.rs`（改：参数删三键、描述面删 cascade / reordered、`WRITE_LIMITS.file` 退役） | `Backend.Infra.AgentRuntime` 章「`mount.rs` 描述面」行 | `design.md` C6 / 修改文件表 `sdk/mount.rs` 行 / AC-9 |
| `Backend.Infra.AgentRuntime` | `crates/infra/agent/src/archi_knowledge.rs`（改：后缀两段并一段，只引 `archi_models_rel_dir`；不再调 `archi_graph_model_rel_dir`） | `Backend.Infra.AgentRuntime` 章「`archi_knowledge.rs` 目录方位一段化」行 | `design.md` C6 / D-13 / 修改文件表 `archi_knowledge.rs` 行 / AC-9 |
| `Backend.Infra.AgentRuntime` | `crates/infra/agent/src/archi-knowledge.md`（改：冷启动句改 `archi_element(upsert, 单段 FQN, kind)`；措辞随动；体量锚重冻） | `Backend.Infra.AgentRuntime` 章「`archi-knowledge.md` 冷启动句」「`archi_knowledge_test` 体量锚重冻」行 | `design.md` C6 / D-13 / 修改文件表 `archi-knowledge.md` 行 / AC-9 |
| `Backend.Infra.AgentRuntime` | `crates/infra/agent/src/compose.rs`（改：`model_write_lock` 两条 protect rule 并一条 `**/{archi_models_rel_dir}/**`） | `Backend.Infra.AgentRuntime` 章「`model_write_lock` 挂锁格恰一条」行 + `compose_test.rs` 随动行 | `design.md` C7 / D-14 / 修改文件表 `compose.rs` 行 / AC-9 |
| `Backend.Infra.AgentRuntime` | `crates/infra/agent/src/sdk/protect/reason.rs`（改：`SESSION_LOCK_TEMPLATE` ② 改、③ 并入契约侧指路；删 `CONTRACT_LOCK_TEMPLATE` / `contract_lock_template()`） | `Backend.Infra.AgentRuntime` 章「`session_lock_template` 单模板四要素」行 | `design.md` C7 / D-14 / 修改文件表 `sdk/protect/reason.rs` 行 / AC-9 |
| `Backend.Infra.AgentRuntime` | `crates/infra/agent/src/sdk/preclose.rs`（改：`touched` 前缀数组缩为单条 `models/`） | `Backend.Infra.AgentRuntime` 章「`preclose touched` 单前缀」行 | `design.md` C7 / 修改文件表 `sdk/preclose.rs` 行 / AC-9 |

---

## 不可测试项

1. **契约面缺口与一致性核对（过程 3 点名两侧条目与出处）** ——
   ① `Backend.Core.Archi`（包根）：`packages/desktop/src-tauri/crates/core/archi/src/lib.i.rs` 可解析但只有 `#[allow(unused_imports)] pub use crate::api::api_gen::GeneratedFile;` + 空 `trait Ops {}`（**无 op、无具名类型**）⇒ **无有效契约**；`design.md` 公共 API 表本组（根出口 `element_path` 增 + `apply_element_delete` / `DeleteSet` / `Reorder` / `REORDER_BLOCKS_CAP` 删）与类型定义表本组无对应协议条目可对（design 侧出处：`design.md`「公共函数 / API」「类型定义」表与修改文件表 `lib.i.rs` 零改动行；协议侧出处：`lib.i.rs` 空 `Ops`）。测试面退回 `design.md` 现行设计（`lib_test.rs` / `tests/**` 章），**MUST NOT** 以空协议静默生成空测试面；本缺口不构成「验收标准要求接口协议而接口定义缺失」——本变更不由 AC 要求给包根补 op。
   ② **函数面 / 工具面条目在协议中无对应 op（`design.md` D-16 明写「接口面留白 / 无可用契约」及原因；协议本批零 diff，非「协议落后」不一致）**：`parse_dir`（design「公共函数 / API」表 vs `parse/mod.i.rs` 空 `Ops`）；`ModelGraph.diagnostics`（design 同表 vs `graph.i.rs` 空 `Ops`，类型面 `ModelGraph` 在盘 ✓）；`change_summary`（design 同表 vs `dto.i.rs` 空 `Ops`）；`apply_element_spec` / `apply_relation_upsert` / `apply_relation_delete` / `plan_element_upsert` / `plan_element_delete` / `plan_relation_upsert` / `plan_relation_delete` 与删除条目 `apply_element_delete` / `DeleteSet`（design 同表 vs `edit/mod.i.rs` 空 `Ops`——删除条目与协议删 `DeleteSet` 一致）；`assets_hash`（design 同表 vs `drift/mod.i.rs` 无该 op，其 3 op 为 `api_fix_scope` / `drift_fix_scope` / `load_config`）；`design.md`「工具面」表 3 行（`archi_element` 参数面 / 响应面、`archi_relation` 参数面 / 响应面 vs `infra/agent/src/lib.i.rs` 的 9 个既有 lib 导出 op 与 11 具名类型——agent 工具定义在 `sdk/mount.rs` / `sdk/archi_tool.rs`，不属该协议面）。按过程 3：**测试面以 `design.md` 现行设计为准**（以上条目在各模块级章节 `#### 待测功能` / `#### 用例` 均另起条目），协议 op 面缺口如实登记，MUST NOT 用落后一方静默生成用例，MUST NOT 以「由桌面端检查工具承接」转交（检查工具不产出资产）。
   ③ `Desktop.GeneratedBindings`：`api = "none"`（显式无接口面）⇒ 无有效契约（不是缺口，是显式留白）；测试面取 `design.md` 修改文件表两行 + 生成物文件公开导出，不补写 `.i.*`。
   ④ 一致性核对**通过**的两组：`Backend.Core.Archi.Api`（`element_path` op ↔ design 新增；31 类型零 diff）；`Backend.Core.Foundation`（`archi_models_dir` / `archi_models_rel_dir` op ↔ design 语义修改；`archi_graph_*` 删除条目协议零命中）。类型面核对通过：`ArchiDiagnosticKind` / `EditErrorKind` / `ElementSpec` / `WriteOutcome` / `Reorder` / `DeleteSet` 与 `dto.i.rs` / `edit/mod.i.rs` 双向一致。
2. **`Backend.Core.Foundation` 模块级测试落点 = 入口同级 `lib_test.rs`（新增落点，纠正上版 `layout/mod_test.rs` 落点）** —— 入口已声明（`crates/core/foundation/src/lib.rs`）⇒ 模块级、恰一个章节；按落点规则（`<入口目录>/<入口主干><测试后缀>`，`lib.rs → lib_test.rs`）本模块级测试文件为 `crates/core/foundation/src/lib_test.rs`——该文件当前不在盘，**本相位把它设计为新增模块级测试文件**（承载本章 `#### 用例` 的模块级用例：`archi_models_*` / `archi_graph_*` 退役零命中 / 13 op + 4 类型逐条 / 边界与异常行），实现相位新建并在 `lib.rs` 尾按本 crate 既有惯例挂载 `#[cfg(test)] mod lib_test;`（`lib.rs` 的该挂载行随新文件同批，既有 `pub mod` 与 4 个既有 `mod *_test` 声明零改；`lib.rs` 入 `## 间接覆盖`）。既有 `crates/core/foundation/src/layout/mod_test.rs` 保留既有断言、仅删 `archi_graph_*` 断言随动，同列本章右侧（不替代 `lib_test.rs`、不另立章节）。
3. **`Desktop.GeneratedBindings` 显式 `entry = "none"`（`absence = disabled`）⇒ 文件级降级（合法状态）** —— 该模块 `api = none`、无入口，测试单元为两份生成物的文件级章节（左侧写源文件路径）；不因 `index.ts` 一类目录导出事实推定入口、本相位 MUST NOT 补模型声明。两章右侧均为 `packages/desktop/src/lib/ipc.test.ts`（`design.md` `### 无归属` 登记的测试面；归属元素 `Desktop` 不在 `### 涉及模块` 九组内，`ipc.ts` 零改动 ⇒ 不另立 `Desktop` 源文件章节）。
4. **Q-1 · 禁止修改模块的测试夹具旧引用（待裁决，不在本测试范围）** —— `design.md` Q-1：`Backend.Core.Archi.Scan` / `Resolve` / `Trace` / `Search` / `Suggest` / `Relation` / `Tree` / `Diff`、`Backend.Infra.ArchiRuntime`、`Backend.Shell` 覆盖内 **16 个测试文件、54 处** 引用 `archi_graph_model_dir` 或 `graph/model` 字面量（`scan/mod_test.rs` / `scan/owner_test.rs` / `resolve_test.rs` / `trace_test.rs` / `search_test.rs` / `suggest_test.rs` / `relation_test.rs` / `tree_test.rs` / `diff_test.rs` / `infra/archi/src/{api_artifacts_test.rs,lib_test.rs,runner_test.rs}` / `src/commands/{archi,changes,change_flow,exec}/mod_test.rs`）。`archi_graph_*` 删除后这些测试**编译不过**；它们落在 `### 禁止修改模块` 覆盖内 ⇒ 本测试设计**不设测试单元、不越权改写**（测试范围以 proposal 涉及模块为上限）。若裁决允许机械随动（只改路径 / 函数名、不改断言语义），应另起测试面条目并在实现相位同批落；未裁决前记为阻塞缺口。
5. **Q-2 · 前端 `Desktop.Views.Architecture` 13 处 `modelFile` 假数据（待裁决，禁止修改模块）** —— `src/views/architecture/**` 的 `modelFile: '.dev-team/architecture/graph/model/…'` 夹具（`architecture-view.test.tsx` / `components/architecture-panel.test.tsx` / `components/dashboard/element-tree.test.tsx` / `components/graph/use-relation-graph.test.ts` / `components/model-info.test.tsx` / `hooks/use-archi-graph.test.ts` / `hooks/use-archi-module.test.ts` / `lib/drift-marks.test.ts`）属禁止修改模块 `Desktop.Views.Architecture`（Q-2）⇒ 本测试设计不设单元、不越权改写。`packages/desktop/src/lib/ipc.test.ts` 的长度锚（`toHaveLength(11)` → 14）已由 `Desktop.GeneratedBindings` 两章右侧承接（不属 Q-2 缺口）。
6. **Q-5 · `WriteOutcome.removed` 是否出线（待裁决）** —— `design.md` Q-5：响应 JSON 的 `removed` 键在 spec 只锚了 `hash: null` 与「其余键恒在场」，未明说 `removed` 是否进响应；设计默认「随响应出线（与 `WriteOutcome` 同形）」。本设计 `Backend.Infra.AgentRuntime` 章「`archi_element` 响应面形状」行按默认断言 `removed` 在场；若裁决不出线，实现期删该一行断言、`WriteOutcome.removed` 的断言仍留 `Backend.Core.Archi.Edit` 章。
7. **节拍 / 数据面 / 门禁零改动 / 版本纪律（AC-11）** —— 代码零迁移器、零双扫 / 兼容分支、门禁相关代码零改动（`Backend.Infra.ArchiRuntime` 与 `drift::check` 判定本体零改）⇒ 静态读数 / `git diff` 核对，无单元测试落点；仓库自身模型资产（64 份元素 toml + `Desktop` 两条错位 relation 归位 + `git rm graph/model`）明确在**变更之后的单独变更**人工完成，本变更期间 `archi_check` / `archi_drift` 对自身跑得空模型（零元素零诊断）是节拍而非缺陷；`packages/desktop/package.json` `version` `"0.8.20"` → `"0.8.22"`（patch +1 到 `"0.8.21"` 后被 master 的 app 版本段特性占用而顺延一档；`tauri.conf.json` 跟随、`src-tauri/Cargo.toml` crate 版本行不随动）——仓库无「断言版本号」的测试约定，无单测路径；存量首部注释 `（N 元素 / M 关系）` 不改不删（Q-7）的「不删不填」行为由 `Backend.Core.Archi.Edit` 章「表头 `# <FQN>` 与存量括号保留」行断言。Q-9（`config.json` 豁免条目 reason 文案里的 `REORDER_BLOCKS_CAP` 成惰性文本）按「`config.json` 零改动」本相位不动，纯文案无单测落点。
8. **`### 无归属` 与契约资产** —— 模型声明 `.dev-team/architecture/graph/model/02-backend-core.toml`（proposal 相位已加 `Graph → Foundation` 边，数据面；本变更不迁移仓库自身模型资产）、9 份模块文档（design 相位已落盘，由 `Backend.Core.Archi` 章「契约资产读盘核对」行读盘核对；各模块文档随动属契约资产，不另立文件级章节）、`packages/desktop/package.json`（实现相位 `version` `"0.8.20"` → `"0.8.22"`）、`openspec/changes/**` 文稿：均无独立测试单元、不立章节、不进 `## 间接覆盖`。`packages/desktop/src/lib/ipc.test.ts` 已列 `Desktop.GeneratedBindings` 两章右侧（见 `## 不可测试项 3`）。设计期读盘 `git diff` / `archi_check` 读数（如 `artifacts.unformatted` 24 份存量、窗口期 3 条 `apiErrors` + 1 条 `apiUndeclared` 归零）为实现相位读数，无单元断言。
9. **生成物重生成与编译面自检** —— `pnpm run bindings:export`（顺带 `bindings:zod-check`）重生成 `bindings.ts` / `bindings.zod.ts`、审 `git diff`、MUST NOT 手改生成物、`bindings.zod.check.ts` 零改（手写桩，「能编译」是判据）——属命令 / 编译面过程事实，无单元测试落点；生成物值域（14 值、顺序、长度锚）由 `Desktop.GeneratedBindings` 两章 `ipc.test.ts` 用例承接。
10. **禁止修改模块（proposal 5 组）零测试单元** —— `Backend.Core.Archi.Scan`（11 文件）/ `Backend.Core.Archi.{Resolve,Trace,Search,Suggest,Relation,Tree,Diff}`（各 2 文件）/ `Backend.Shell`（51 文件，含 `commands/archi/mod.rs` 七 IPC 命令面与 `src/lib.i.rs`）/ `Backend.Infra.ArchiRuntime`（10 文件）/ `Desktop.Views.Architecture`（55 文件）：实现与测试面均零改动、不设测试单元（夹具旧引用见 `## 不可测试项 4` / `5`；门禁零改动静态读数见 `## 不可测试项 7`）。`design.md` Q-8（`Desktop.Views.Architecture` doc 资产里的 `graph/model/*.toml` 旧词）同属禁止修改模块、本相位不越权改写，无单元测试落点。
11. **Q-6 · `diagnostics()` 八类输出序对拍口径** —— 已在 `Backend.Core.Archi.Graph` 章「`diagnostics()` 八类固定输出序」行钉住：按 kind 相对序 `misfiledElement` → `relationNotOwned` → `orphanHierarchy` → `cycle` → `dependsOnAncestor` → `unknownReference` → `outsidePath` → `duplicatePath` 断言（D-4 / spec 场景「图诊断输出序固定八类」）；不按逐字 message 前缀断言，若实现期需要逐字序再同批补断言。
