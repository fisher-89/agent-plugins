# 设计: archi-contract-in-change-flow

> **变更**: `archi-contract-in-change-flow`（契约面接进流程的五个接口：生成面信任声明 / 确定性生成步 / 类型继承 / 测试派生与覆盖率归因 / 一致性判据）
> **输入**: 本目录 `proposal.md`（定稿）、`explore.md` 全篇（§3–§8 六条定案）、`specs/` 八份 delta（`desktop-archi-api` / `desktop-archi-model` / `desktop-archi-agent` / `desktop-workflow-write-face` / `desktop-change-orchestration` / `desktop-change-flow-view` / `desktop-phase-prompts` / `desktop-corpus-regression`）
> **性质**: 契约优先的流程接线一次交付。六条定案全部落在**桌面端进程内 / 编译期装配面**（Class B）——`paths.rs`、`phase_table.rs`、walker、`prompt.rs` 与四份 prompt md。唯一 Class A 面是 delta spec 的规格改写本身。
> **模型面**: **零 delta**——不调用 `archi_element` / `archi_relation`，不新增 / 删除元素、关系、op、类型；12 份 `<叶段>.schema.json` 与 `graph/model/*.toml` 逐字节不变，`.i.*` 存量零 diff。唯一契约资产改动是 `Backend.Core.Archi.md` 的「入口解析三态」段（**工作树已在提案相位落地**，本相位只做措辞核对，见 C12）。

本设计遵守三资产分工：**TOML 答拓扑、schema 答接触面、md 答理由**。本变更的拓扑与接口都是零 delta，只有「入口解析给谁看哪个面」（A）、「谁在什么时候机械生成一轮」（B）、「下游相位拿着契约读什么」（C / D / E）在变。因此落笔顺序退化为：接触面的两个消费面（C1–C3）→ 生成步的 port 与执行体（C4–C7）→ 知识面与判据面（C8–C10）→ 消费面与语料（C11–C13）→ 版本（C14）。

---

## 架构组件 (Architecture Components)

### C1 · 入口解析的双消费面（`core/archi/src/api/paths.rs`）

- **职责**：把同一条解析链拆成两个薄入口——`entry_state`（检查面，含在盘判据，三态与四条判据逐字不变）与 `generation_entry`（生成面，声明即信任）。两面共用候选派生、归一、判序、落位与形态派生。
- **文件**：`packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs`。
- **依赖**：`crate::scan::is_source_file`（既有的文件型根判据）、`EntryState` / `EntryProblem` / `EntryForm`（同文件既有类型）。零新增依赖。
- **技术**：
  - 新增私有 `fn resolve(root: &Path, elements: &[ArchiElement], element: &ArchiElement, require_present: bool) -> EntryState`——现有 `entry_state` 的**函数体原样迁入**，唯一改动是「存在」判据加守卫 `if require_present && !root.join(&declared).is_file()`（检查面行为逐字不变）。
  - `pub fn entry_state(…)` → `resolve(…, true)`；`pub fn generation_entry(…)` → `resolve(…, false)`。两行薄入口，零第二份候选派生。
  - 生成面的约定默认分支：先把候选**按在盘取首个**（既有逻辑，命中即走落位 + 唯一两条判据），未命中时**只多一条兜底**——`candidates.len() == 1 && is_source_file(&candidates[0])` ⇒ 取该候选（`Resolved { form: form_of(…), entry: candidates[0] }`，落位 + 唯一两条判据同批跑）。该条件与 `entry_candidates` 的 ② 文件型根**等价**（① 已在函数首部返回、④ 产出空表），故不需要任何语言 / 位置启发式，也不新增第四条候选规则；目录型根（③ 的四候选全不落盘）仍 `Absent`。
  - `entry_candidates` / `normalize_root` / `form_of` / `language_of` / `within_path` / `duplicate_of` 逐字不变。
- **零读盘增量**：生成面比检查面**少**一次 `is_file`（声明分支）或**多**一次纯字符串判断（兜底分支）；两个面都不额外读源码、不抽符号。

### C2 · 生成面的两个消费者（`core/archi/src/api/mod.rs`）

- **职责**：把「生成物落哪些文件」（`render_all`）与「索引里 `generated` 列写什么」（`generated_path_of` ← `index_entries`）切到生成面。
- **文件**：`.../core/archi/src/api/mod.rs`。
- **依赖**：`paths::generation_entry`（C1）。零新增依赖。
- **技术**：
  - `render_all` 内取 `paths::EntryState::Resolved { form, entry }` 的表达式由 `paths::entry_state` 改 `paths::generation_entry`；该处**行内注释同批改写**（现文写死「无可用入口 ⇒ 该接口不产 `.i.*`」，新口径是「生成面按声明派生，入口未落地即产出」）。其余跳过条件（`path` 空 / 无 schema / 接口面留白）与产出形态逐字不变。
  - `generated_path_of` 同批换面，并在其 doc 里标注「与 `render_all` 同源、MUST 同批换面」——只换一处会让「文件已落盘而索引说无生成物」（或反之）。
  - **不换**：`element_symbols`（判据面要读代码导出集）、`api_ref_of`（投影面如实呈「入口还没落盘」）、`bootstrap`（本需读源码抽符号，对新模块仍无效）。`def_shape` / `categories_of` / `index_entries` 的其余列零改动。

### C3 · `NotOnDisk` 文案改准（`core/archi/src/api/check.rs`）

- **职责**：把与契约优先方向相反的反向指引换成中间态表述。
- **文件**：`.../core/archi/src/api/check.rs`（`entry_missing_message` 的 `NotOnDisk` 臂）。
- **技术**：文案改为「元素 `{fqn}` 声明的入口 `{entry}` **尚未落地（契约先行中间态）**——生成面已按声明派生落点；源文件落地后本条自动消失」。删掉「写接口定义之前先修入口或删掉声明」。判据、档位分派、`apiEntryMissing` 条数与 category 零改动。
- **刻意不动**：`api/mod.rs` 的 `entry_problem_reason`（`EntryProblem::NotOnDisk` → `` `{entry}` 不在盘上 ``）**逐字不变**——它同时是 `bootstrap` 失败文案与 `dto` 的 `resolvedEntry.problem` 的素材，改它即改 `archi_module` 的投影读数（违 AC-2）。⇒ 同一个 `EntryProblem` 的两个读者面**有意分叉**：`check` 的 finding 文案（给读到判据的人 / agent，需要中间态引导）与 `resolvedEntry` / `bootstrap` 的事实陈述（回答「为什么抽不出符号 / 为什么解析不到」，事实就是「不在盘上」）。分叉由 `mod_test.rs` 的逐侧 needle 表钉住（DD-20）。

### C4 · 生成步的 port 面（`core/orchestration/src/port.rs`）

- **职责**：给「机械生成一轮」一个命令、一个产出、一个结果结构与一条**独立** runner 缝。
- **文件**：`.../core/orchestration/src/port.rs`。
- **依赖**：`RunFault`（同文件）、`CancelFlag`（`foundation::cancel`，既有）。零新增第三方依赖。
- **技术**：
  - `ToolCommand::ApiGenerate { change_id: String }`（载荷形状与既有各臂同形）。
  - `ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome)`。
  - `pub struct ArtifactGenerateOutcome { pub written: Vec<String>, pub unchanged: Vec<String>, pub diagnostics: Vec<String>, pub fault: Option<RunFault> }`——**零 `Serialize`，不出线**（不进 `RunUpdate` / `RunNodeRecord` / bindings，与 `RunFault` 同口径）。
  - `pub trait ArtifactGenerateRunner: Send + Sync { fn run(&self, root: &str, cancel: CancelFlag) -> BoxToolFuture; }`——**独立 trait**，MUST NOT 塞进 `ArchiCheckRunner`（一个 runner 一件事：那是只读判定、这是写盘动作）。

### C5 · 生成步的执行臂与分派（`core/orchestration/src/{steps,walker}.rs`）

- **职责**：把命令接到 runner；把结果接成「passed / 定向反馈边 / 升格」三分派；把 change 目录名填进决策输入。
- **文件**：`.../core/orchestration/src/steps.rs`、`.../orchestration/src/walker.rs`。
- **技术**：
  - `steps.rs`：`LocalToolSteps` 增 `generate: Option<Arc<dyn ArtifactGenerateRunner>>` 字段（`Option` 让「装配缺席」可表达、可测；MUST NOT 用「永远 Err 的空实现」兜底），`new()` 形参 +1，`execute()` 增 `ToolCommand::ApiGenerate { .. }` 臂——臂内直接调 `generate.run(&step.root, cancel)`，**不落审计行**（见 DD-6）；`None` ⇒ 显式 `Err`（文案点名装配缺失），零写盘、不 panic。
  - `walker.rs`：`run_step` 增 `StepNode::ApiGenerate => step_api_generate(ctx, trace, cursor, step).await`；新增 `async fn step_api_generate(ctx: &StepContext<'_>, trace: &mut EdgeTrace, cursor: &mut PhaseCursor, step: &StepDefinition) -> Result<StepFlow, Terminal>`，形制照 `step_archi_check_feedback`：`on_fail` 非 `FeedbackLoop` 即 `Err(计划图漂移)` → 循环「`begin_node` + `emit_node(running)` → `run_tool(ToolCommand::ApiGenerate{…}, "api-generate", Some(StepIdentity))`」→ `fault` 先行（`settle_fault(…, None, "", None)`）→ `diagnostics` 空即 `StepSettle::passed(Some(detail))` + `Proceed` → 非空则 `StepSettle::failed(Some(diagnose_brief(…)))`，未超 `feedback_limit(step, "api-generate")` 时把诊断注回**同一 executor 会话**（`WorkerRole::Executor` + `EdgeKind::Feedback`，`cursor.executor_session` 覆写），超限则 `step_gate_fail_phase_log(GateFailLog { item: "契约生成", … })` + `StepFlow::Upgraded`。
  - `walker.rs`：新增 `impl TryFrom<ToolStepOutput> for ArtifactGenerateOutcome`（与既有 10 个 impl 同址同式），供 `run_tool::<ArtifactGenerateOutcome>` 使用。
  - `walker.rs`：`build_decision_input` 增 `change: detail.name.clone()`（**目录名**，非 `change_id`）。
  - 步 detail 固定文案：成功 `生成物：写入 N 份 / 未变 M 份`；两数皆零 ⇒ `生成物：零产出（契约面留白或入口未解析）`；失败走 `diagnose_brief`。
  - 反馈边提示固定文案：`契约生成失败（第 {feedback}/{limit} 次反馈修复）：请按诊断修订契约（.schema.json 或模型声明）后重新提交：\n\n{diagnostics}`。

### C6 · 三枚举末位追加与相位表（`core/workflow/src/{state.rs,write/phase_table.rs}`）

- **职责**：加第 23 个步词（三处 1:1 同词面、末位追加）并把 dev-design 改成三步序列。
- **文件**：`.../core/workflow/src/state.rs`、`.../core/orchestration/src/state.rs`、`.../core/workflow/src/write/phase_table.rs`。
- **技术**：
  - `StepNode::ApiGenerate`（`workflow/src/state.rs`）：`as_str() = "api_generate"`、`group() → StepGroup::Exec`、`role() → None`；变体**追加在 `ArchiCheck` 之后**（bincode 下标纪律）。
  - `RunStepKind::ApiGenerate` 同文件同序同词；`ChangeStepKind::ApiGenerate`（`orchestration/src/state.rs`）同序同词。
  - `DEV_DESIGN_STEPS` → `[Executor(None), ApiGenerate(Some(FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT })), Evaluator(None)]`；其余 static（`INITIALIZE_STEPS` / `PROPOSAL_STEPS` / `TEST_DESIGN_STEPS` / `IMPLEMENT_STEPS` / `TEST_GEN_STEPS` / `TEST_EXECUTION_STEPS` / `CODE_REVIEW_STEPS` / `ACCEPTANCE_STEPS` / `ARCHIVE_STEPS` / `CODE_ANALYZE_STEPS`）逐字不变。
- **纪律**：三枚举词面 1:1，`as_str()` 三处逐字一致；既有 22 词的相对序与线词零变化（corpus 的旧值样本继续解码）。

### C7 · infra runner 与壳层装配（`core/infra/archi` + `src-tauri/src/commands/change_flow/mod.rs`）

- **职责**：给 `ArtifactGenerateRunner` 一个实现——薄委托渲染与写盘两个既有单点。
- **文件**：`packages/desktop/src-tauri/crates/infra/archi/src/runner.rs`、`.../infra/archi/src/lib.rs`、`packages/desktop/src-tauri/src/commands/change_flow/mod.rs`。
- **依赖**：`archi::workspace_render`（`core/archi`，纯读零写盘）、`crate::api_artifacts::write_artifacts`（本 crate 的写盘单点）、`foundation::cancel::CancelFlag`。三者都已在依赖表内 ⇒ **零新增 crate 依赖**。
- **技术**：
  - `pub struct LocalArtifactGenerate;` + `impl LocalArtifactGenerate { pub fn new() -> Self }` + `impl Default`（照 `LocalArchiCheck` 既有形制；零字段名义类型，故不进 `.schema.json`——本变更零 `$defs` delta，`apiUndeclared` 档位 `off` 也不产 finding）。
  - `impl ArtifactGenerateRunner for LocalArtifactGenerate`：`run(root, cancel)` → 取消置位即 `fault = Some(RunFault::Stopped)`（渲染前与写盘前各判一次；不改 `workspace_render` 的签名）→ `workspace_render(root)` 的 `Err` 与 `write_artifacts(root, &files)` 的 `Err` **各自折叠成一条诊断串**（`diagnostics` 非空 ⇒ 走反馈边），成功把 `ArchiApiWriteOutcome { written, unchanged }` 搬进 `ArtifactGenerateOutcome`。MUST NOT 重实现渲染 / 比对 / 写盘，MUST NOT 出现第二份 `fs::write`。
  - `lib.rs`：`pub use runner::LocalArtifactGenerate;`（`mod runner` 现为私有；这一行是本变更对 crate 根的**唯一**新增面，且不改变任何已声明导出）。
  - shell：`LocalToolSteps::new(..., Some(Arc::new(LocalArtifactGenerate::new())) as Option<Arc<dyn ArtifactGenerateRunner>>, ...)`——装配 +1 行位。

### C8 · 决策知识面（`core/orchestration/src/{decision,prompt}.rs` + 填充点）

- **职责**：给决策 prompt 补「变更目录」一行与「覆盖率不足的归因框架」段（粗门控）。
- **文件**：`.../core/orchestration/src/decision.rs`、`.../orchestration/src/prompt.rs`（填充点在 C5 的 `walker.rs`）。
- **技术**：
  - `DecisionInput` 增 `pub change: String`（change **目录名**，非 `change_id`；渲染按原值插入，不做兜底推断——空串即渲染出空目录段，生产路径上恒有值）。
  - `decision_prompt` 的 `format!` 增一个插值位与一行文本：`变更目录：openspec/changes/{change}/（提案与变更范围见其 proposal.md）`，位置在**开头句之后、回溯重做窗口段之前**（窗口段仍是最前的**段**；本行是「一行」不是「一段」，故「不改变既有段序」成立）。
  - 归因框架段：段题 `## 覆盖率不足的归因框架`，正文按 explore §7.4 的定稿文本（① 用例设计遗漏 → `test-design`；② 文档落后于代码 → `dev-design`；③ 模块间依赖 / 接口设计不合理 → `dev-design`，并写 ③ 的止损：先对比 `proposal.md` 的变更范围，范围外 ⇒ `stop`（reason 写清根因 / 影响面 / 建议）或先 `ask_user_question`）。段位固定在「失败清单」之后、「可回溯白名单」之前。
  - 门控：`input.phase == "test-execution"` 时插入，否则零该段零残留标题（不加失败类别字段——粗门控已裁定）。
  - MUST NOT 引入 Tera（orchestration 零 tera 依赖）；`decision_fix_prompt` / `spec_sync_prompt` / `merge_conflict_prompt` 逐字不变。

### C9 · 角色 prompt 与注入矩阵（四份 md + `infra/agent/src/compose.rs`）

- **职责**：把三条下游纪律（继承生成物类型 / 契约面派生 + T10 / C11 + `archi_api`）落到角色知识与工具面。
- **文件**：`core/workflow/src/prompts/{implementation-generator,test-design-planner,test-design-evaluator,code-review-evaluator}.md`、`core/infra/agent/src/compose.rs`。
- **技术**：
  - `implementation-generator.md`：契约纪律补第 ④ 条「继承生成物类型」（先整读 `<入口主干>.i.rs` / `.i.ts`；类型以它为准、MUST NOT 重复声明同名类型（`E0428`）；`impl` 写在本模块手写文件）。①②③ 与 archi 工具三名逐字保留。
  - `test-design-planner.md`：过程 4a 左侧改为「有契约面 ⇒ 模块根 / 无契约面 ⇒ 源文件」；4b `#### 待测功能` 改为从 schema 派生（`properties` 的 `x-function` 键 + `$defs` 非纯 `$ref` 类型）；4c 用例覆盖契约声明场景 + 场景异常 + 边界；新增自检「契约面每个 op / type 至少一行用例」；明写「覆盖率归因 MUST NOT 进 `test-design.md`」。
  - `test-design-evaluator.md`：T8-U1 左侧放宽为「文件路径**或模块根路径**」；T2 的「被测文件或模块」列与 heading 左侧双向一致（模块根同判）；新增 T10（契约面覆盖）。T1–T9 逐字保留。
  - `code-review-evaluator.md`：工具行补 `archi_api`；Check List 追加 C11（只判「契约声明的行为是否落实」+ 三条边界：名字存在性归 `apiMissing` / 无契约面按 `assets.interface.abstract` 记 pass 并注明 / 覆盖面只到本次变更涉及的模块）。C1–C10 逐字保留，零「与 C3 的分工」类元规则。
  - `compose.rs`：`("code-review", "evaluator")` 行由 `[archi_module]` 改为 `[archi_module, archi_api]`；其余七行与 archi 来源臂逐格不变；写权对拍集仍恰 `{archi_element, archi_relation}`（`archi_api` 只读，不入对拍）。

### C10 · 前端步词汇（`packages/desktop/src/views/changes/flow/`）

- **职责**：让第 23 个步词在活面 / 库读史两面都可归一、可渲染。
- **文件**：`.../views/changes/flow/run-state.ts`、`.../views/changes/flow/run-step-node.tsx`。
- **技术**：
  - `normalizeKind` 增 `case 'api_generate': return 'apiGenerate';`；`stepWord` 增反向 `case 'apiGenerate': return 'api_generate';`（两处单点，词汇 22 → 23）。
  - `groupOf` **零新分支**——`apiGenerate` 走既有 `default` 归 `toolStep`（与后端 `StepGroup::Exec` 同判），只把函数 doc 的类比清单补一个词。
  - `STEP_LABEL`（`Record<ChangeStepKind, string>`，缺键即编译失败）补 `apiGenerate: '契约生成'`。
  - 其余渲染面（节点类型、布局、边表、抽屉、常驻度量行）逐字不变。

### C11 · 语料与 golden（`core/workflow/tests/`）

- **职责**：让「节点全词汇样本」覆盖第 23 个词。
- **文件**：`.../core/workflow/tests/fixtures/`（run 域种子构造器）、`.../tests/corpus_golden_test.rs`、`.../tests/golden/*.json`。
- **技术**：全词汇样本补一条 `api_generate` 节点（dev-design 相位、工具步、token 四字段皆 `None`）；既有 22 词样本与五条存量解码样本（`phase_start` / `phase_log` / `verdict_gate` / `retry_gate` / `whitelist_gate`）逐字保留；`golden/` 经 `DESKTOP_GOLDEN_REWRITE=1` **显式重写并人工确认 diff 范围**（预期差异 = 仅该节点 + 词汇计数），MUST NOT 静默重写、MUST NOT 手改 golden。

### C12 · 契约资产核对（`.dev-team/architecture/models/Backend/Core/Archi.md`）

- **职责**：让理由文档与「同一条解析链、两个消费面」的事实一致。
- **现状**：该段**已在提案相位落地**（工作树 `M`，六个新增行，文中已写「判据、投影与草稿要求入口在盘」「生成物渲染与索引的 `generated` 列信任声明」「在此之前它在检查面恒为『不可用』，那属于中间态而不是债」）。
- **本相位口径**：只核对措辞与实现命名一致（`entry_state` / `generation_entry` 两面、`bootstrap` 归检查面）；**MUST NOT** 追加导出名、**MUST NOT** 复述判据清单、MUST NOT 为「找正例」给 `Desktop.GeneratedBindings` 补 `entry` 或造 `index.ts`。

### C13 · 生成物与绑定

- **职责**：确认「零导出变化」与「唯一线面变化」。
- **技术**：3 份 `lib.i.rs` 与 `INDEX.toml` 重跑生成后**逐字节不变**（`archi_api check` 三类差异仍空）；`packages/desktop/src/types/generated/**` 随 `bindings:export` 重生成（唯一差异 = `changeStepKind` 多一个 `api_generate`），提交前 review diff，MUST NOT 手改。

### C14 · 版本与改动集边界（`packages/desktop/package.json`）

- **技术**：`version` 相对落地时 `HEAD` +1 patch；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动；`check` 的三段命令串（`server:check` → `bindings:export` → `client:check`）逐字不变。

---

## 变更清单 (Change Inventory)

<!-- 新增文件：本变更新增 0 个文件——所有改动落在既有实现 / 测试 / 文档文件内；`.schema.json` 与 `graph/model/*.toml` 零 delta。 -->

### 修改文件

| 文件 | 具体修改 | 说明 |
|---|---|---|
| `.../crates/core/archi/src/api/paths.rs` | 现有 `entry_state` 函数体迁入私有 `resolve(…, require_present: bool)`（「存在」判据加守卫）；新增 `pub fn generation_entry(...)`（`resolve(…, false)`）；生成面兜底 = 「候选恰一条且 `is_source_file`」取根自身，其余仍 `Absent`；`entry_candidates` / `normalize_root` / `form_of` / `language_of` / `within_path` / `duplicate_of` 逐字不变 | C1；MUST NOT 为目录型根造语言 / 位置启发式（那是第二份判定） |
| `.../crates/core/archi/src/api/mod.rs` | `render_all` 与 `generated_path_of` **同批**改取 `paths::generation_entry`（两处各一行 + 行内注释同批改写）；`generated_path_of` doc 标注「与 `render_all` 同源」 | C2；`element_symbols` / `api_ref_of` / `bootstrap` 仍取 `entry_state`；`index_entries` 其余列、`def_shape` / `categories_of` 零改动 |
| `.../crates/core/archi/src/api/check.rs` | `entry_missing_message` 的 `NotOnDisk` 臂文案改为「尚未落地（契约先行中间态）」，删反向指引 | C3；判据 / 档位 / 条数 / category 零改动；`entry_problem_reason` 逐字不变（DD-20） |
| `.../crates/core/orchestration/src/port.rs` | 新增 `ToolCommand::ApiGenerate { change_id }`、`ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome)`、`struct ArtifactGenerateOutcome`、`trait ArtifactGenerateRunner` | C4；结果结构零 `Serialize`、不出线 |
| `.../crates/core/orchestration/src/steps.rs` | `LocalToolSteps` 加 `generate: Option<Arc<dyn ArtifactGenerateRunner>>` + `new()` 形参 +1 + `execute()` 的 `ApiGenerate` 臂（`None` ⇒ 显式 `Err`） | C5；不落审计行（DD-6） |
| `.../crates/core/orchestration/src/walker.rs` | `run_step` 增 `StepNode::ApiGenerate` 分派；新增 `step_api_generate`；新增 `impl TryFrom<ToolStepOutput> for ArtifactGenerateOutcome`；`build_decision_input` 填 `change: detail.name.clone()` | C5；照 `step_archi_check_feedback` 的 FeedbackLoop 臂 |
| `.../crates/core/orchestration/src/state.rs` | `ChangeStepKind::ApiGenerate` + `as_str() = "api_generate"`（**末位追加**） | C6 |
| `.../crates/core/orchestration/src/decision.rs` | `DecisionInput` 加 `pub change: String`（目录名；注释点名 MUST NOT 用 `change_id`） | C8 |
| `.../crates/core/orchestration/src/prompt.rs` | `decision_prompt` 增「变更目录」一行 + 「覆盖率不足的归因框架」段（`phase == "test-execution"` 粗门控、段序在失败清单之后 / 白名单之前）；其余段与三个 prompt 逐字不变 | C8；零 Tera |
| `.../crates/core/workflow/src/state.rs` | `StepNode::ApiGenerate` + `as_str()`；`RunStepKind::ApiGenerate` + `as_str()`（均末位追加，`group() → Exec`、`role() → None`） | C6；三枚举 1:1 同词面 |
| `.../crates/core/workflow/src/write/phase_table.rs` | `DEV_DESIGN_STEPS` → `[Executor, ApiGenerate(FeedbackLoop{ARCHI_FEEDBACK_LIMIT}), Evaluator]` | C6；其余 static 逐字不变 |
| `.../crates/infra/archi/src/runner.rs` | 新增 `pub struct LocalArtifactGenerate` + `new()` + `Default` + `impl ArtifactGenerateRunner`（委托 `workspace_render` + `write_artifacts`） | C7；零第二份写盘 / 零第二份渲染 |
| `.../crates/infra/archi/src/lib.rs` | 装配 +1 行 `pub use runner::LocalArtifactGenerate;` | C7；不改变任何已声明导出 |
| `packages/desktop/src-tauri/src/commands/change_flow/mod.rs` | `LocalToolSteps::new(…)` 增一位 `Some(Arc::new(LocalArtifactGenerate::new()))` | C7 |
| `.../crates/core/workflow/src/prompts/test-design-planner.md` | 4a 左侧「有契约面 ⇒ 模块根」；4b 从 schema 派生；4c 覆盖契约场景 + 异常 + 边界；自检「每个 op / type 至少一行用例」；「覆盖率归因 MUST NOT 进 `test-design.md`」 | C9 |
| `.../prompts/test-design-evaluator.md` | T8-U1 放宽；T2 双向一致；新增 T10 | C9；T1–T9 逐字保留 |
| `.../prompts/implementation-generator.md` | 契约纪律补第 ④ 条「继承生成物类型」 | C9；①②③ 与工具三名逐字不变 |
| `.../prompts/code-review-evaluator.md` | 工具行补 `archi_api`；Check List 追加 C11（三条边界写死） | C9；C1–C10 逐字保留 |
| `.../crates/infra/agent/src/compose.rs` | `("code-review", "evaluator")` 行加 `ARCHI_API_TOOL` | C9；其余七行与 archi 臂零改动 |
| `packages/desktop/src/views/changes/flow/run-state.ts` | `normalizeKind` 补 `'api_generate' → 'apiGenerate'`；`stepWord` 补反向；`groupOf` doc 补词（零新分支） | C10 |
| `packages/desktop/src/views/changes/flow/run-step-node.tsx` | `STEP_LABEL` 补 `apiGenerate: '契约生成'` | C10 |
| `packages/desktop/package.json` | `version` patch +1（相对落地时 `HEAD`） | C14；三条脚本命令串逐字不变 |
| `.dev-team/architecture/models/Backend/Core/Archi.md` | 「入口解析三态」段补「同一条解析链两个消费面」六行 | C12；**工作树已在提案相位落地**，本相位只核对措辞 |

> **与提案「变更范围 - 实现文件」的逐行对齐**：提案实现文件表 21 行（含 `runner.rs`（+ `lib.rs` 装配）与四份 md），本表逐行覆盖；本表另登记一项**契约资产**（`Archi.md`，来自提案「契约资产」表，且工作树已就位）。本表**零新增提案外文件**——AC-13 的改动集判据因此可直接按本表 + 测试表 + 本 change 目录逐项核对。

### 零改动面（核对结论，同批断言）

| 对象 | 理由 |
|---|---|
| 12 份 `.dev-team/architecture/models/**/<叶段>.schema.json`、全部 `graph/model/*.toml` | 拓扑与接口零 delta：零元素 / 零关系 / 零 op / 零 `$defs` 变化 |
| `.../api/emit/**`、`.../api/schema.rs`、`.../api/common.json` | 零契约词汇、零渲染规则、零写闸变化；改它们会污染「存量生成物零 diff」这条验收锚 |
| `.../api/drift/**`、`.../api/check.rs` 的判据与档位、`REPORT_VERSION` | 十判据、七 `category`、`error` 恰两项、纳管口径逐字不变（`check.rs` 只动一句文案） |
| `.../api/mod.rs` 的 `entry_problem_reason` | 它同时供 `bootstrap` 失败文案与 `dto` 的 `resolvedEntry.problem`；改它即改 `archi_module` 的投影读数（违 AC-2）⇒ `NotOnDisk` 的两处文案**有意分叉**（DD-20） |
| `.../infra/agent/src/sdk/mount.rs`（`archi_generate` 定义 / 描述五句 / 响应三字段 / 档位） | **描述句 ② 逐字不变即已改准**：现文写「入口未解析 / 接口面留白 / 未写 `.schema.json` 的元素不产生生成物」——A 之后「入口未解析」的语义自动收窄为「目录型根未声明 `entry` 且候选全不落盘 / `path` 为空 / 形态非法」，**已声明 `entry` 的新模块不再属此列**（它现在解析得出）。改一个字反而与 AC-7 的「逐字不变」冲突（DD-18） |
| `.../workflow/src/write/phase_next.rs`、`.../orchestration/src/verdict.rs`、`.../checks/aggregate.rs` | 决策分叉判据（`evaluator.is_some()` 或含 `Escalate` 步）在加入 `ApiGenerate`（`FeedbackLoop`）后逐字成立；覆盖率判定与升格机制零改动 |
| `.../workflow/src/prompts/{proposal-planner,dev-design-planner,dev-design-evaluator,acceptance-evaluator}.md` 与其余 6 份 md | 提案「不要修改」已裁定的两份零改动；`dev-design-evaluator.md` 提案未登记（新鲜生成物只作其既有判据的输入改善，MUST NOT 顺手加 checklist 条目，DD-16）；acceptance 只做 proposal 产品级验收，C11 唯一落点是 code-review |
| `ACCEPTANCE_STEPS`（仍 `[Evaluator]`）、`.../workflow/src/write/archive*.rs` 归档链 | acceptance 只做 proposal 的产品级验收、C11 唯一落点是 code-review（MUST NOT 在此复刻契约巡检）；归档链与 SpecSync 面与本变更零交集 |
| `.../core/workflow/src/state.rs` 的 `StepKind`（审计词枚举） | **不新增第四个枚举变体**：生成步不落审计行（DD-6），加变体既是提案外的第四条枚举，又会牵动审计线词 |
| `.../crates/*/Cargo.toml`（含 `src-tauri/Cargo.toml`） | 零依赖变化、零 crate 版本跟随（`AGENT.md` 版本纪律） |
| `.../crates/infra/archi/src/api_artifacts.rs`、`.../core/archi/src/api/render.rs` | 写盘单点与渲染单点逐字不变——本变更只新增「谁在什么时候调它」 |
| `packages/desktop/src/types/generated/**`、`.dev-team/architecture/graph/INDEX.toml`、`*.i.*` | 生成物与 bindings MUST NOT 手改；bindings 由 `bindings:export` 重生成（唯一差异 = `api_generate`） |
| `openspec/specs/**` 基线 | delta-only；本变更只带八份 delta |

### 测试文件（影响登记；新增用例由测试相位承接）

| 文件 | 机械传导（实现相位必须同批做；不新增 golden） |
|---|---|
| `.../core/archi/src/api/paths_test.rs` | 既有 `entry_state` 用例逐字不变（断言强度不变即证检查面零漂移）；新增双解析面正反例（声明 `entry` 未落盘 ⇒ 检查面 `Invalid(NotOnDisk)` / 生成面 `Resolved`；目录型根四候选全缺 ⇒ 两面 `Absent`；文件型根 ⇒ 两面取根自身；基准 / 落位 / 唯一三条反例在生成面同值） |
| `.../core/archi/src/api/mod_test.rs` | **两处既有改判**（与源改动同批，不改即阶段 1 红）：① `render_all无可用入口不产生成物且index留空` 拆两态——`Absent` 元素仍零 `.i.*` 且 `generated` 留空串、**声明 `entry` 未落盘的元素改为产出 `.i.rs` 且 `generated` 有值**（「盘上既有 `.i` 不充当检查面入口证据」该句转为只在 `entry_state` 上断言）；② `entry_problem_reason与check文案关键片段一致` 的 NotOnDisk needle 改**逐侧**表（`check` 侧「尚未落地」/ `reason` 侧「不在盘」，逐侧各取自己的措辞），其余三变体 needle 不变。另新增「预声明 `entry` 未落盘 + 非空接口面 ⇒ `render_all` 产出且 `generated` 有值」的同夹具两断言由测试相位写 |
| `.../core/archi/src/api/check_test.rs` | `NotOnDisk` 用例的期望片段由「不在盘上」改「尚未落地」（文案改准的机械传导），并断言零「先修入口或删掉声明」；`apiEntryMissing` 条数与档位在同例上不变 |
| `.../core/orchestration/src/{port,steps}_test.rs` | 装配面 +1 参的机械传导；`ApiGenerate` 命令分派与「装配缺席 ⇒ `Err`」 |
| `.../core/orchestration/src/walker_test.rs` | 新步分派：成功 ⇒ 步 `passed` + `written` / `unchanged` 进 detail；生成失败 ⇒ 注回同一 executor 会话、计数 ≤3 后升格相位 fail；`fault = Stopped` ⇒ 节点 `stopped` / run `stopped`；`Environment` ⇒ `Terminal::failed` 且零会话 |
| `.../core/orchestration/src/decision_test.rs`、`prompt_test.rs` | 既有 `DecisionInput { … }` 构造点补 `change` 字段（机械）；归因段在场 / 段序 / 相位门控；`<change>` 渲染为目录名（UUID 形态用例必须不出现） |
| `.../crates/infra/archi/src/runner_test.rs` | 新 runner 委托锚（`workspace_render` + `write_artifacts` 各恰一处、`fs::write` 零命中）；两跑幂等；取消 ⇒ `fault = Stopped` |
| `.../core/workflow/src/write/phase_table_test.rs` | 4 处 `steps.len()` 硬断言（`:1458` / `:2135` / `:3546` / `:3557`）、步数合计 **30 → 31**（`:3554` 文案同批）、dev-design 三步序、`on_fail` 归属守卫把 `ApiGenerate` 并入 `FeedbackLoop` 允许集、23 值冻结 |
| `.../core/workflow/src/state_test.rs`、`.../core/orchestration/src/state_test.rs` | 二十二值 → 二十三值：`ORDER` / `NODES` 常量数组、`all.len()` / `groups.len()` / 互异断言的计数、用例名与 doc 的「二十二值」措辞同批；`ChangeStepKind` 的线词 / 身份串词面与 1:1 同词面断言扩到 23；旧库行 22 值样本解码结果不变 |
| `.../core/workflow/tests/corpus_golden_test.rs` + `tests/fixtures/` + `tests/golden/*.json` | 全词汇样本 +1 节点、计数 22 → 23；golden 经 `DESKTOP_GOLDEN_REWRITE=1` 显式重写并人工确认范围（预期差异 = 仅该节点 + 计数） |
| `.../crates/infra/agent/src/compose_test.rs` | `code-review/evaluator` 行 = `[archi_module, archi_api]`；写权对拍集的断言逐字不变（对拍集仍恰 `{archi_element, archi_relation}`） |
| `packages/desktop/src/views/changes/flow/run-state.test.ts` | 词汇表 / 逐词对拍 / 身份键三处锚 22 → 23；`apiGenerate` 归 `toolStep` |
| `packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs` | 装配链路断言（新 runner 在位；缺装配不改默认成功语义） |
| prompt 断言面（`phase_table_test.rs` 内的 md 断言 + `orchestration/prompt_test.rs`） | 四份 md 的定稿断言：`code-review-evaluator` 含 `archi_api` + C11、零「与 C3 的分工」；`implementation-generator` 含三条继承句、archi 工具仍三名（零 `archi_generate`）；`test-design-planner` 含派生句与模块根章节形态；`test-design-evaluator` 含 T10；其余 md 零 archi 工具字样逐字不变 |

> 新增用例（双解析面四例、生成面两处同批、归因段、C11 / T10 断言等）**由测试设计相位编写**；本相位只登记机械传导与实现口径。MUST NOT 在实现相位新增 golden。

### 公共函数 / API

| 标识符 | 所在文件 | 新增/修改 | 完整签名 | 说明 |
|---|---|---|---|---|
| `api::paths::entry_state` | `.../api/paths.rs` | 修改（薄入口，语义零变化） | `pub fn entry_state(root: &Path, elements: &[ArchiElement], element: &ArchiElement) -> EntryState` | 检查面：`resolve(…, true)`。三态、四条判据、判序、`apiEntryMissing` 语义逐字不变 |
| `api::paths::generation_entry` | `.../api/paths.rs` | 新增 | `pub fn generation_entry(root: &Path, elements: &[ArchiElement], element: &ArchiElement) -> EntryState` | 生成面：`resolve(…, false)`——声明即信任；三条信任规则见 `desktop-archi-api` |
| `api::render_all` | `.../api/mod.rs` | 修改（换面） | `pub fn render_all(root: &Path, snapshot: &ApiSnapshot) -> Result<Vec<GeneratedFile>, ApiError>` | 三类生成物的集合与落点零变化；只把入口来源换成生成面 |
| `api::check::check`（及 `findings` / `artifact_check` / `gating_findings`） | `.../api/check.rs` | 签名零变化、行为零变化 | `pub fn check(input: ApiCheckInput<'_>) -> Vec<crate::drift::report::ArchiApiFinding>` | 只改一条文案（`NotOnDisk` 臂） |
| `port::ArtifactGenerateRunner::run` | `.../core/orchestration/src/port.rs` | 新增 | `fn run(&self, root: &str, cancel: CancelFlag) -> BoxToolFuture` | 收 `root` + `cancel`，不收 `name`（生成物零报告槽位）；`fault = Stopped` 只能由本 runner 产生 |
| `steps::LocalToolSteps::new` | `.../core/orchestration/src/steps.rs` | 修改（形参 +1） | `pub fn new(anchors: Arc<SessionAnchors>, static_check: Arc<dyn StaticCheckRunner>, test_execution: Arc<dyn TestExecutionRunner>, mutation: Arc<dyn MutationRunner>, archi: Arc<dyn ArchiCheckRunner>, generate: Option<Arc<dyn ArtifactGenerateRunner>>, vcs: Arc<dyn ArchiveVcsPort>, store: Arc<dyn ChangeStateStore>, run_id: String) -> Self` | 装配面 +1 位；`Option` 让「装配缺席」可表达 |
| `prompt::decision_prompt` | `.../core/orchestration/src/prompt.rs` | 修改（内容；签名不变） | `pub fn decision_prompt(input: &DecisionInput) -> String` | 增变更目录一行 + 归因段（粗门控）；其余段逐字不变 |
| `infra::archi::LocalArtifactGenerate::new` | `.../crates/infra/archi/src/runner.rs` | 新增 | `pub fn new() -> Self` | 零字段名义类型（同 `LocalArchiCheck` 形制）；`Default::default()` 同批 |
| `infra::archi::LocalArtifactGenerate` 的 `ArtifactGenerateRunner::run` | `.../crates/infra/archi/src/runner.rs` | 新增（trait 实现） | `fn run(&self, root: &str, cancel: CancelFlag) -> BoxToolFuture` | 委托 `archi::workspace_render` + `crate::api_artifacts::write_artifacts`；`Err` 折叠为 `diagnostics` |

> **内部单点（不计入公共 API）**：`paths::resolve`（私有，两面唯一实现）、`api::mod::generated_path_of`（私有）、`check::entry_missing_message`（私有）、`walker::step_api_generate`（私有执行体）、`impl TryFrom<ToolStepOutput> for ArtifactGenerateOutcome`（私有实现）。`archi_generate` 工具（agent 面）与 `archi_api` 三动作的参数面 / 响应面**逐字不变**，故不入本表。

### 类型定义

| 类型名 | 所在文件 | 新增/修改 | 说明 |
|---|---|---|---|
| `ArtifactGenerateOutcome` | `.../core/orchestration/src/port.rs` | 新增 | `{ written: Vec<String>, unchanged: Vec<String>, diagnostics: Vec<String>, fault: Option<RunFault> }`（derive `Debug, Clone, PartialEq, Eq`，与 `RunFault` 同口径）；**零 `Serialize`、不出线**（不进 `RunUpdate` / `RunNodeRecord` / `bindings.ts`） |
| `ArtifactGenerateRunner` | `.../core/orchestration/src/port.rs` | 新增 | `Send + Sync` 的独立 runner trait（一 runner 一事：生成 ≠ 只读判定） |
| `ToolCommand::ApiGenerate` | `.../core/orchestration/src/port.rs` | 新增（枚举变体） | `{ change_id: String }`——与既有各臂同形的寻址锚 |
| `ToolStepOutput::ApiGenerate` | `.../core/orchestration/src/port.rs` | 新增（枚举变体） | `(ArtifactGenerateOutcome)`；`ToolStepOutput` 只派生 `PartialEq`，新载荷同口径 |
| `StepNode::ApiGenerate` | `.../core/workflow/src/state.rs` | 新增（枚举变体，**末位**） | `as_str() = "api_generate"`；`group() → StepGroup::Exec`、`role() → None`；新增在 `ArchiCheck` 之后 |
| `RunStepKind::ApiGenerate` | `.../core/workflow/src/state.rs` | 新增（枚举变体，**末位**） | 与 `StepNode` 1:1 同词面；落库线词 `api_generate` |
| `ChangeStepKind::ApiGenerate` | `.../core/orchestration/src/state.rs` | 新增（枚举变体，**末位**） | `as_str() = "api_generate"`；`#[serde(rename_all = "camelCase")]` ⇒ 线面 `apiGenerate`（specta 出 `bindings.ts` 的 union 成员） |
| `DecisionInput` | `.../core/orchestration/src/decision.rs` | 修改（+1 字段） | 新增 `pub change: String`（change **目录名**；MUST NOT 用 `change_id`——UUID 形态拼出的路径不存在） |
| `LocalArtifactGenerate` | `.../crates/infra/archi/src/runner.rs` | 新增（公开零字段类型） | 生成步的 infra 实现载体；不进 `.schema.json`（`apiUndeclared` 档位 `off`，且本变更零 `$defs` delta） |

### 配置

| 配置键 | 所在文件 | 新增/修改 | 值类型 | 默认值 | 说明 |
|---|---|---|---|---|---|
| `version` | `packages/desktop/package.json` | 修改 | `string` | 落地时 `HEAD` 现值（`0.7.30`） | patch +1（预期 `0.7.31`）；`src-tauri/tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动 |

**零配置 delta**：架构域 `config.json` 的 `ignore` / `exclude`、工作区 `write_protection` 面、`KNOWN_KEYS` 面逐字不变（本变更不读写任何配置键）。

---

## 数据模型 (Data Model)

### 步词汇三枚举与 bincode 下标（唯一的「错了不报错」面）

| 面 | 编码 | 纪律 |
|---|---|---|
| `StepNode` / `RunStepKind`（`core/workflow`） | `RunNodeRecord.step` 经 **bincode 按下标**入库 | 新变体一律**末位追加**（`ArchiCheck` 之后）；MUST NOT 重排、MUST NOT 复用下标。中间插入会让**存量库行静默错位**——这是本变更唯一「错了不报错」的面 |
| `ChangeStepKind`（`core/orchestration`） | specta DTO → `bindings.ts` 的 camelCase union + 节点身份键串 | 与上两处 1:1 同词面；`as_str()` 三处逐字 `api_generate` |
| 既有 22 词 | 线词与相对序 | 逐字不变；`phase_start` / `phase_log` / `verdict_gate` 三词仍 `decode-only`（新表零引用、存量行解码必需）；`StepGroup::Gate` 枚举值与 `group()` 三词分支 MUST NOT 删除 |

### `ArtifactGenerateOutcome`（进程内结构，零持久化）

| 字段 | 类型 | 语义 | 线面 |
|---|---|---|---|
| `written` | `Vec<String>` | 本轮实际写入的生成物（repo 相对 POSIX） | 零（节点 `detail` 只放计数；`RunNodeRecord` 结构零变化） |
| `unchanged` | `Vec<String>` | 字节相同、未重写的目标 | 零（同上） |
| `diagnostics` | `Vec<String>` | 渲染 / 写盘失败诊断行（非空即走反馈边）；**零产出时为空** | 零 |
| `fault` | `Option<RunFault>` | `Stopped` / `Environment(…)`；`None` = 结论本身有效 | 零（`RunFault` 同口径：不进 IPC / 不进 `RunUpdate`） |

节点 `detail` 的可见面只有一句人读摘要（`生成物：写入 N 份 / 未变 M 份` 或 `生成物：零产出（契约面留白或入口未解析）`），故 `RunNodeRecord` 的形状零变化。

### `DecisionInput.change`（进程内，非出线）

| 项 | 值 |
|---|---|
| 类型 | `String`（`DecisionInput` 既有 derive `Debug, Clone, PartialEq, Eq` 保持） |
| 取值 | `ChangeDetail.name`——**change 目录名**（恒裸名），`build_decision_input` 单处填充 |
| 用途 | 渲染 `openspec/changes/<change>/` 与 `proposal.md` 指路；**只补路径、不预抽内容** |
| 禁止 | MUST NOT 用 `change_id`（UUID）；MUST NOT 从 run / store 二次推导（`detail` 已在手） |

### `INDEX.toml` 的 `generated` 列（语义扩展，形状不变）

| 项 | 变更前 | 变更后 |
|---|---|---|
| 取值来源 | `entry_state` 的 `Resolved` | `generation_entry` 的 `Resolved`（与 `render_all` 同批） |
| 何时有值 | 入口在盘 | 入口**可解析**（声明即信任 / 文件型根取根自身） |
| 列形状 / 键集合 / 其余列 | — | 逐字不变；`present`（schema 在盘）仍是 `generated` 有值的前置 |

⇒ 契约先行的新模块会出现「`present = true`、`generated` 有值、检查面 `apiEntryMissing`（warn）同时在案」的形态——该形态是**中间态**，不是矛盾：一列回答「生成物落在哪」，一条判据回答「入口是否已落地」。

### 持久化影响汇总

| 库 / 文件 | 影响 |
|---|---|
| run 节点行（bincode） | 新增第 23 个下标（末位），存量行解码结果不变 |
| `openspec/changes/**/workflow.json` / archive 面 | 零影响（生成步不落审计行、不写 workflow 状态） |
| `reports/archi/**` | 零影响（生成步不产报告） |
| 架构域 `graph/INDEX.toml` | 存量逐字节不变；新模块形态首次出现值（本仓本轮 0 例） |
| `.schema.json` / `graph/model/*.toml` | 零 delta |

---

## 路由 / API 设计 (Route / API Design)

本变更**零新增 HTTP 端点、零新增 IPC 命令、零新增 agent 工具**。唯一的「API」是进程内 port 命令：

| 面 | 值 |
|---|---|
| 命令 | `orchestration::port::ToolCommand::ApiGenerate { change_id: String }`（进程内 port，非 HTTP / 非 IPC） |
| 输入 | `ToolStepRequest { root: String（workspace 根）, command, cancel: CancelFlag, on_output_ref: None }` |
| 输出 | `ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome)`；失败形态三种——`diagnostics` 非空（内容失败，走反馈边）、`fault = Stopped / Environment`（执行面归因）、`Err`（装配缺席 / 输出漂移） |
| auth | 不适用（进程内，受 run 级 `CancelFlag` 与相位锁间接约束） |
| 幂等 | 是（同契约连跑两次，第二次全 `unchanged`；比对语义归 `write_artifacts`） |
| 既有面 | `archi_generate` 工具（agent）与 `archi_api_generate`（IPC）参数 / 响应 / 档位**逐字不变**——本变更只新增「谁在什么时候调它」 |

---

## 依赖 (Dependencies)

### 运行时依赖

| 依赖 | 用途 | 变化 |
|---|---|---|
| `archi`（`core/archi`） | `workspace_render`（渲染单点，crate 根再导出）、`api::paths::generation_entry` | 零新增 crate |
| `foundation` | `cancel::CancelFlag`、layout 派生 | 零新增 crate |
| `orchestration`（port / runner trait） | 生成步的命令与产出 | 零新增 crate |
| `workflow`（相位表 / 步词汇） | `StepNode` / `RunStepKind` / `DEV_DESIGN_STEPS` | 零新增 crate |

`infra/archi` 已具备 `archi` / `foundation` / `orchestration` 三条依赖 ⇒ **零新增第三方 crate、零新 workspace 依赖、零 `Cargo.toml` 改动**（提案「不要修改」表已裁定）。`orchestration` 仍**不依赖** `archi`：runner 实现留在 infra 侧（依赖方向 infra → core 单向）。

### 构建 / 测试依赖

| 依赖 | 用途 | 变化 |
|---|---|---|
| 无 | — | 零新增；golden 重写用既有的 `DESKTOP_GOLDEN_REWRITE=1` 机制，`vp` / `cargo` / `nextest` 工具链不动 |

---

## 决策留痕

| # | 决策 | 备选与否决理由 |
|---|---|---|
| DD-1 | 生成面的兜底判据 = 「候选恰一条且 `scan::is_source_file` ⇒ 取根自身」 | 复用 `entry_candidates` 的既有 ② 分支语义（① 已早返回、④ 产空表 ⇒ `len() == 1` ⟺ 文件型根），零第二份形态判定。否决「按扩展名 / 目录存在性猜目录型根的入口」：那是第二份判定，也是 specs 明令禁止的启发式（`desktop-archi-api` 信任规则第三条） |
| DD-2 | 双消费面用**私有 `resolve(…, require_present)` 单点**，两个 `pub` 薄入口各一行 | 否决「两个完整函数各写一遍」：候选派生 / 归一 / 判序 / 形态派生四处必然分叉，而 A 的全部价值就是「同一解析链、唯一差别是存在判据」 |
| DD-3 | `render_all` 与 `generated_path_of` **同批**换面，并在后者 doc 标注同源 | 只换一处会让「文件已落盘而索引说无生成物」（或反之），且该矛盾不会在任何单测里自然出现——两个调用点必须共用同一句 doc 锚（提案 R-2） |
| DD-4 | `ArtifactGenerateRunner::run(&self, root: &str, cancel: CancelFlag)`——**不收 `name`** | 生成物零报告槽位、`write_artifacts` 只吃 `root`；收 `name` 会诱导「在这里派生报告目录」的第二份路径知识。`cancel` 必须收：`fault = Stopped` 只能由 runner 产生（walker 无法凭空造它） |
| DD-5 | `LocalToolSteps.generate: Option<Arc<dyn ArtifactGenerateRunner>>` | 否决 `Arc<dyn …>` + 「永远 Err 的空实现」（Null Object）：那会把装配缺失伪装成运行时失败，且 spec 的「装配缺席不静默成功」Scenario 无法用真实构造证明。`Option` 让「构造缺席」成为可表达、可断言的事实 |
| DD-6 | 生成臂**不落审计行**（不新增 `workflow::state::StepKind` 变体） | `StepKind` 是**第四条**枚举（审计词），提案与 delta spec 都只扩 `StepNode` / `RunStepKind` / `ChangeStepKind` 三条；archive 内联两步已有「不写 StepRecord、图节点即落账」的先例。`change_id` 仍留在命令载荷里作同形寻址锚（不读写 store） |
| DD-7 | 内容失败走 `diagnostics`（反馈边），`Err` 只留给装配缺席与输出漂移 | spec 明写「`diagnostics` 非空（写闸拒收 / IO 失败）⇒ 诊断注入同一 executor 会话」；把契约 / IO 错误表达成 `Err` 会让它直达 `Terminal`，把「该相位能自修的事」判成「环境不可达」 |
| DD-8 | `impl TryFrom<ToolStepOutput> for ArtifactGenerateOutcome` 落 `walker.rs` | `run_tool::<V>` 要求 `V: TryFrom<ToolStepOutput>`；既有 10 个 impl 全在 `walker.rs` 尾部同一段，本 impl 同址同式（port.rs 只持类型与 trait，零转换实现） |
| DD-9 | 节点 detail 只放计数 / 零产出 / 诊断摘要，不放路径清单 | `written` / `unchanged` 的完整清单对读图的人是噪声（且新模块可能一次写几十份），路径回查归 `git status` 与生成物检查；`detail` 长度有界是既有纪律 |
| DD-10 | `DecisionInput.change` 取 `String`（非 `Option<String>`）而非可空 | 决策会话恒由某条落账 fail 条目触发，`detail` 恒在 ⇒ 目录名恒可得；做成 `Option` 会让 prompt 里多一条「无变更目录」分支，而那条分支生产上不可达 |
| DD-11 | 「变更目录」是**一行**、紧跟开头句且置于窗口段之前；窗口段仍是「最前的段」 | AC-10 的段序（窗口 → 失败相位报告 → 失败清单 → 归因段 → 白名单 → 候选 → 报告文件）与「变更目录紧随开头一句」并存，只有把前者读作「段」、后者读作「行」才同时成立；这也让基线「窗口段紧跟开头句」的既有断言零改动 |
| DD-12 | 归因段文案沿用 explore §7.4 定稿原文（含 ③ 的止损与 `ask_user_question` 软路径） | 段文本是知识层引导，改写只会引入「设计文本 vs 实现文本」第二处漂移；定稿已由用户裁定 |
| DD-13 | `groupOf` **零新分支**，`apiGenerate` 走既有 `default` 归 `toolStep` | `default` 已是「Exec 组」的 catch-all（与后端 `StepGroup::Exec` 同判）；为它加显式 case 会让「哪些步归 toolStep」出现第二处清单 |
| DD-14 | `STEP_LABEL.apiGenerate` 文案取 `契约生成` | 四字，与同组 `突变执行` / `架构检查` 同节奏；spec 只要求「非空人读文案」，故取最能自解释的形态（该步做的事 = 把契约渲染成生成物） |
| DD-15 | `Archi.md` 段**只核对不重写** | 该段已在提案相位（写权相位）落地并被本变更的 delta 直接引用；本相位重写只会产生无意义的 diff。核对口径：两面名称与实现一致（`entry_state` 检查面 / `generation_entry` 生成面）、`bootstrap` 归检查面、零导出名、零判据清单 |
| DD-16 | `dev-design-evaluator.md` **零改动** | 提案实现文件表未登记、`desktop-phase-prompts` 的 delta 也未涉及它；「evaluator 看到新鲜生成物」是 B 的**输入改善**（不新增 checklist 条目即已生效）。顺手加判据会越出「改动集 ⊆ 提案所列」的验收锚 |
| DD-17 | golden 重写 = `DESKTOP_GOLDEN_REWRITE=1` + 人工确认范围留痕，一次只接受「1 节点 + 计数」这一组差异 | 词表 +1 会重写整份 golden；不设范围确认就可能把其它字段的漂移一起「一把接受」（提案 R-14） |
| DD-18 | `mount.rs`（`archi_generate` 工具描述）**零改动**——描述句 ② 的语义自动收窄即已改准 | 现文写「**入口未解析** / 接口面留白 / 未写 `.schema.json` 的元素不产生生成物」；A 之后「已声明 `entry` 的元素恒解析得出」⇒ 它不再属「入口未解析」⇒ 新模块会产出。改字反而与 AC-7 的「描述五句逐字不变」冲突；AC-7 的「成因清单只剩五项」由 `render_all` 的跳过条件（`path` 空 / 无 schema / 接口面留白 / 入口未解析 / 形态非法）承载 |
| DD-19 | 零产出算**成功**（步 `passed`、`written` / `unchanged` 皆空） | 「接口面留白」「未写 `.schema.json`」「目录型根未声明 `entry`」都不是写权相位的错误；把它判 fail 会让每个「只改代码不动契约」的 dev-design 相位必然红一次 |
| DD-20 | `NotOnDisk` 的两处文案**有意分叉**：`check` 的 finding 文案 ↔ `entry_problem_reason`（`bootstrap` + `resolvedEntry.problem`）各留自己的措辞 | `entry_problem_reason` 被 `dto` 的 `resolvedEntry.problem` 复用 ⇒ 改它即改 `archi_module` 的投影读数（AC-2 的「逐字不变」）；而 finding 文案原先的反向指引（「先修入口或删掉声明」）又必须删。两个读者面要的东西不同（中间态引导 vs 事实陈述），故分叉并用 `mod_test.rs` 的逐侧 needle 表钉住；否决「统一文案」方案：任一侧都会有读者拿到不适用的措辞 |

---

## 提案风险的落点

| 风险 | 落点 |
|---|---|
| R-1 A 在本仓零正例 | AC-1 的证据形态**只有**单测构造（`paths_test.rs` 双解析面四例 + `mod_test.rs` 两处同批两断言）；本仓基线找不到正例是事实，不是缺口。反向以 AC-2 锚「检查面零漂移」（`apiFindings` 逐条相等）兜 |
| R-2 只换一处的自相矛盾 | DD-3 + `mod_test.rs` 的同夹具两断言（`render_all` 产出 且 `generated` 列有值） |
| R-3 `apiMissing` 误红 | C2 的「不换面」三处（`element_symbols` / `api_ref_of` / `bootstrap`）+ AC-2 的全仓 `apiFindings` 零差异 |
| R-4 bincode 变体序 | 三枚举末位追加（C6 / 数据模型）+ `state_test.rs` 的旧库行 22 值解码回归 |
| R-5 相位表硬断言散落 | 变更清单测试文件表逐处列出行号级锚（`:1458` / `:2135` / `:3546` / `:3557` / `:3554`） |
| R-6 已有 crate 扩 op 的红窗 | 已裁定可接受：中间三相位零编译门禁；MUST NOT 在 prompt 里加「此阶段勿跑 cargo」 |
| R-7 前端孤儿 `.i.ts` | 判据就是三条信任规则；MUST NOT 新增形态禁令，`knip` 行为不作判据依据 |
| R-8 归因段是知识层引导 | 只补路径、不预抽内容（DD-10 / DD-11）+ 保留 `ask_user_question` 软路径 |
| R-9 粗门控噪声 | 已裁定接受（DD-12 的段落不改可选动作集） |
| R-10 C11 与 `apiMissing` 重复 | C11 判据文本只锚「契约声明的行为是否落实」+ 三条边界写死（C9） |
| R-11 `.i.ts` 零实例 | 接受「C 本轮只在 Rust 侧可验证」；纪律两语言同构 |
| R-12 Class B 自举边界 | 验证策略 = 一次写好 + 单调断言；AC-1 / AC-5 / AC-10 都是可直接执行的单测锚，不依赖流程行为 |
| R-13 `decision_prompt` 用错标识 | `DecisionInput.change` 的类型与注释都写「目录名」；填充点单处（`build_decision_input` 取 `detail.name`）；AC-10 的 UUID 用例必须红 |
| R-14 golden 重写范围漂移 | DD-17：显式重写 + 人工确认（预期差异 = 仅该节点 + 计数） |
| R-15 A 被误读成「契约优先全流通」 | `bootstrap` 仍取检查面（C2）⇒ 对新模块无效是**已知边界**；`archi_generate` 的零产出成因清单按 DD-18 的语义收窄呈五项 |

---

## 验收标准回应

| AC | 落点（设计面） |
|---|---|
| AC-1 生成面正例 | C1（`generation_entry`）+ C2（两处同批）；证据形态 = `paths_test.rs` 四例 + `mod_test.rs` 两断言 |
| AC-2 检查面零漂移 | C2 的「不换面」三处 + C3 只改文案；`entry_state` 函数体原样迁入 `resolve`（DD-2） |
| AC-3 存量生成物零 diff | C13 + 零改动面表（`emit/**` / `schema.rs` / `common.json` 零 delta） |
| AC-4 `NotOnDisk` 文案 | C3 + DD-20（finding 文案改准；`entry_problem_reason` / `bootstrap` / `resolvedEntry` 逐字不变） |
| AC-5 相位表 | C6（三步序 + `FeedbackLoop{ARCHI_FEEDBACK_LIMIT}` + 三枚举 23 值末位 + 步数 31 / 24） |
| AC-6 生成步执行链 | C4 / C5 / C7（`passed` / 反馈边 ≤3 / `Stopped` / `Environment` / 写盘单点） |
| AC-7 `archi_generate` 工具面零变化 | DD-18（`mount.rs` 零改动、成因清单按 `render_all` 跳过条件呈五项） |
| AC-8 implement 继承纪律 | C9（`implementation-generator.md` 第 ④ 条 + 工具三名不变） |
| AC-9 test-design 契约面优先 | C9（planner 4a / 4b / 4c / 自检 + evaluator T8-U1 / T2 / T10） |
| AC-10 归因段与变更目录 | C8 + DD-10 / DD-11 / DD-12（段序、粗门控、目录名非 id） |
| AC-11 code-review 契约一致性 | C9（C11 三条边界 + 矩阵 `code-review/evaluator` 两工具 + 对拍集不变） |
| AC-12 前端与语料 | C6 / C10 / C11 / C13（23 值逐词对应 + bindings 重生成 + golden 显式重写） |
| AC-13 改动集与版本 | 变更清单「修改文件」表逐行 + C14 + 零改动面表；`openspec/specs/**` 零改动 |
| AC-14 spec delta 形态 | 已由提案相位落地（八份 delta 在案）；本设计不改 delta，只按它实现 |

---

## 待决问题 (Open Questions)

| # | 问题 | 现状 / 建议 |
|---|---|---|
| Q-1 | 生成步的 `change_id` 载荷在臂内无消费者（DD-6：不落审计行、不读 store） | 保留载荷（spec 的 port 四件已钉死形状，且与 `StaticCheck` / `ArchiCheck` 等臂同形的寻址锚有价值）。臂内以 `ToolCommand::ApiGenerate { .. }` 解构，零未使用绑定。若评审要求「无消费者即删载荷」，需同批改 `desktop-change-orchestration` 的 ADDED requirement——本设计不擅动 |
| Q-2 | `LocalArtifactGenerate` 作为**新增的公开类型**落在 `infra/archi`，而该元素的接口定义（`Backend.Infra.ArchiRuntime.schema.json`）本轮零 `$defs` delta | 可接受：`apiUndeclared` 档位为 `off`（调用点按档位跳过，永不产 finding）⇒ AC-2 的 `apiFindings` 零差异成立；`apiMissing` 只判「声明 → 代码」单向，故不报。若将来收紧 `apiUndeclared` 档位，需同批把该类型写进 `$defs`（独立变更） |
| Q-3 | `.i.ts` 零实例 ⇒ C（类型继承）与生成步的 TS 侧本轮无真实证据 | 接受（提案 R-11）；纪律两语言同构，Rust 侧跑通即作机制证据 |
| Q-4 | 归因段在纯测试失败时也会注入（粗门控噪声） | 已裁定接受（提案 R-9）；细门控需给 `DecisionInput` 加失败类别字段 + 一处填充 + 一处测试，收益不足，本变更不做 |
| Q-5 | `test-design.md` 与 `tasks.md` 的旧句是否需要随本变更改准（历史 change 出现过「设计文本落后于测试文稿」） | 本 change 目录的 `test-design.md` 尚不存在（本相位不产它）；测试设计相位落地时须按 delta spec 的「有契约面 ⇒ 模块根」口径写，MUST NOT 沿用旧模板的「源文件 → 测试文件」单一形态 |
