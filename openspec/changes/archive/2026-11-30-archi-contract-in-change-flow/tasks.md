# 任务: archi-contract-in-change-flow

> 顺序即依赖：前一组解锁后一组。落地口径见 `design.md`（组件 C1–C14、决策 `DD-1`…`DD-20`、数据模型的三个固定点表）与 `specs/` 八份 delta。
> 纪律：接口面（12 份 `.schema.json`）与拓扑（`graph/model/*.toml`）本变更**零 delta**，任何任务都 MUST NOT 顺手改它们；生成物（`.i.*` / `INDEX.toml`）与 `packages/desktop/src/types/generated/**` **MUST NOT 手改**（bindings 由 `bindings:export` 重生成）；机械门禁（`cargo fmt` / `cargo clippy` / `bindings:export` / `vp check` / `knip` / corpus golden 以外的测试执行）由桌面端执行，agent 内不重复执行——例外是 golden 的**显式重写**本身（阶段 7 的既定动作）。
> 测试纪律：**新增用例 / golden 由测试设计相位编写**；本清单只做「既有断言按新事实机械改判」与「装配 / 签名机械传导」——凡标「同批」的条目，MUST 与该断言的源改动落在**同一阶段**（提前改判必红、延后改判必红整阶段）。
> 顺序红线：三枚举新变体一律**末位追加**（`RunNodeRecord.step` 经 bincode 按下标编码）；MUST NOT 重排、MUST NOT 复用既有下标。

## 阶段 1 · 生成面（定案 A：双消费面 + 两处同批 + 文案改准）

- [x] `crates/core/archi/src/api/paths.rs`：把现有 `pub fn entry_state(...)` 的函数体原样迁入私有 `fn resolve(root: &Path, elements: &[ArchiElement], element: &ArchiElement, require_present: bool) -> EntryState`，唯一改动是「存在」判据加守卫（`if require_present && !root.join(&declared).is_file()`）；判序、四条判据、`entry_candidates` / `normalize_root` / `form_of` / `language_of` / `within_path` / `duplicate_of` 逐字不变（DD-2）。
- [x] 同文件：`pub fn entry_state(root: &Path, elements: &[ArchiElement], element: &ArchiElement) -> EntryState` → `resolve(…, true)`；新增 `pub fn generation_entry(...) -> EntryState` → `resolve(…, false)`；两个薄入口各带 doc（检查面 / 生成面语义 + 「MUST NOT 复制第二份候选派生」一句）。
- [x] 同文件：`resolve` 的约定默认分支加生成面兜底——候选按在盘取首个（既有逻辑不动），未命中且 `require_present == false` 且 `candidates.len() == 1 && crate::scan::is_source_file(&candidates[0])` ⇒ `Resolved { form: form_of(&candidates[0], element), entry: candidates[0] }`（同批跑 `within_path` / `duplicate_of` 两条判据）；目录型根（四候选全不落盘）仍 `Absent`。MUST NOT 按扩展名 / 目录存在性猜目录型根入口（DD-1）。
- [x] `crates/core/archi/src/api/mod.rs`：`render_all` 内取 `Resolved { form, entry }` 的表达式由 `paths::entry_state` 改 `paths::generation_entry`，**行内注释同批改写**（现文写死「无可用入口 ⇒ 该接口不产 `.i.*`」）；其余跳过条件与产出形态逐字不变。
- [x] `crates/core/archi/src/api/mod.rs`：`generated_path_of` **同批**改取 `paths::generation_entry`，并在其 doc 补一句「与 `render_all` 同源、MUST 同批换面」（DD-3）——只换一处即「文件已落盘而索引说无生成物」。
- [x] `crates/core/archi/src/api/mod.rs`：`element_symbols` / `api_ref_of` / `bootstrap` / `entry_problem_reason` **零改动**（仍取检查面；`entry_problem_reason` 另供 `dto` 的 `resolvedEntry.problem`，DD-20）。
- [x] `crates/core/archi/src/api/check.rs`：`entry_missing_message` 的 `NotOnDisk` 臂文案改为「元素 `{fqn}` 声明的入口 `{entry}` 尚未落地（契约先行中间态）——生成面已按声明派生落点；源文件落地后本条自动消失」，删掉「写接口定义之前先修入口或删掉声明」；判据 / 档位 / 条数 / category 零改动。
- [x] 同批机械改判（不改即本阶段红）：`.../api/check_test.rs` 的 `NotOnDisk` 用例期望片段由「不在盘上」改「尚未落地」并断言零「先修入口或删掉声明」；`.../api/mod_test.rs` 的 `render_all无可用入口不产生成物且index留空` 拆两态（`Absent` 元素零 `.i.*` + `generated` 留空串；声明 `entry` 未落盘的元素**产出** `.i.rs` 且 `generated` 有值；「盘上既有 `.i` 不充当入口证据」转为只在 `entry_state` 上断言）；`.../api/mod_test.rs` 的 `entry_problem_reason与check文案关键片段一致` 的 NotOnDisk needle 改逐侧表（`check` 侧「尚未落地」/ `reason` 侧「不在盘」），其余三变体 needle 不变（DD-20）。
- [x] 同批零改动核对：`.../api/paths_test.rs` 的既有 `entry_state` 用例**逐字不改**（不改即证检查面零漂移）；`.../api/mod_test.rs` 的 `api_ref_of` NotOnDisk 断言（`generated_path = None`）逐字保留（投影面未换面的正面证据）。

## 阶段 2 · 生成步的 port 与三枚举（定案 B 的词汇层）

- [x] `crates/core/orchestration/src/port.rs`：新增 `ToolCommand::ApiGenerate { change_id: String }`、`ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome)`、`pub struct ArtifactGenerateOutcome { pub written: Vec<String>, pub unchanged: Vec<String>, pub diagnostics: Vec<String>, pub fault: Option<RunFault> }`（**零 `Serialize`**、doc 写明不出线）、`pub trait ArtifactGenerateRunner: Send + Sync { fn run(&self, root: &str, cancel: CancelFlag) -> BoxToolFuture; }`（**独立 trait**，MUST NOT 并进 `ArchiCheckRunner`）。
- [x] `crates/core/workflow/src/state.rs`：`StepNode` **末位**（`ArchiCheck` 之后）追加 `ApiGenerate` + `as_str() = "api_generate"`；`group()` 落 `StepGroup::Exec`、`role()` 落 `None`（两处 match 同批补臂，缺一即编译失败）。
- [x] `crates/core/workflow/src/state.rs`：`RunStepKind` **末位**追加 `ApiGenerate` + `as_str() = "api_generate"`（与 `StepNode` 1:1 同词面）。
- [x] `crates/core/orchestration/src/state.rs`：`ChangeStepKind` **末位**追加 `ApiGenerate` + `as_str() = "api_generate"`；既有 22 词的相对序与线词零变化。
- [x] 同批机械改判：`.../workflow/src/state_test.rs` 的 `ORDER` / `NODES` 常量数组与 `all.len()` / `groups.len()` 由 22 改 23、用例名与 doc 的「二十二值」措辞同批；`.../orchestration/src/state_test.rs` 的 `all.len() == 22`（`:436`）/ `wires.len()`（`:451`）/ 身份串互异（`:462`）与「二十二值」措辞同批改 23（新增值显式断言由测试相位写）；两侧的旧库行 22 值解码样本逐字保留。

## 阶段 3 · 相位表与生成步执行体（B 的执行面 + infra 装配）

- [x] `crates/core/workflow/src/write/phase_table.rs`：`DEV_DESIGN_STEPS` 改 `[Executor(None), ApiGenerate(Some(FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT })), Evaluator(None)]`；其余 static（`INITIALIZE_STEPS` / `PROPOSAL_STEPS` / `TEST_DESIGN_STEPS` / `IMPLEMENT_STEPS` / `TEST_GEN_STEPS` / `TEST_EXECUTION_STEPS` / `CODE_REVIEW_STEPS` / `ACCEPTANCE_STEPS` / `ARCHIVE_STEPS` / `CODE_ANALYZE_STEPS`）逐字不变。
- [x] 同批机械改判 `.../workflow/src/write/phase_table_test.rs`：4 处 `steps.len()` 硬断言（`:1458` / `:2135` / `:3546` / `:3557`）与步数合计 **30 → 31**（`:3554` 文案同批）、dev-design 三步序、`on_fail` 归属守卫把 `ApiGenerate` 并入 `FeedbackLoop` 允许集、23 值冻结；test-only 表仍 24、零 `ApiGenerate` 步。
- [x] `crates/core/orchestration/src/steps.rs`：`LocalToolSteps` 加 `generate: Option<Arc<dyn ArtifactGenerateRunner>>` 字段、`new()` 形参 +1（该处已有 `#[allow(clippy::too_many_arguments)]`，无需新增标注）、`execute()` 入参面同批 +1 并在其内增 `ToolCommand::ApiGenerate { .. }` 臂——`Some` ⇒ `generate.run(&step.root, cancel).await`，`None` ⇒ 显式 `Err`（文案点名装配缺失），**不落审计行**（DD-6）。`ToolStepRequest` 的形状零变化。
- [x] `crates/core/orchestration/src/walker.rs`：`run_step` 增 `StepNode::ApiGenerate => step_api_generate(ctx, trace, cursor, step).await`。
- [x] 同文件：新增 `async fn step_api_generate(ctx: &StepContext<'_>, trace: &mut EdgeTrace, cursor: &mut PhaseCursor, step: &StepDefinition) -> Result<StepFlow, Terminal>`——`on_fail` 非 `FeedbackLoop` 即 `Err(Terminal::failed("计划图漂移：… api-generate …"))`；循环体照 `step_archi_check_feedback`：`begin_node(ChangeStepKind::ApiGenerate, EdgeKind::Forward)` + `emit_node(running)` → `run_tool(ToolCommand::ApiGenerate { change_id }, "api-generate", Some(StepIdentity{…}))` → `fault` 先行（`settle_fault(ctx.guard, ctx.phase, cursor.attempt, ChangeStepKind::ApiGenerate, instance_no, fault, None, "", None)`）→ `diagnostics` 空即 `StepSettle::passed(Some(detail))` + `Proceed` → 非空则 `StepSettle::failed(Some(diagnose_brief(&diagnostics.join("\n"))))`；`feedback_limit(step, "api-generate")` 未超限时把诊断注回**同一 executor 会话**（`WorkerRole::Executor` + `EdgeKind::Feedback`，覆写 `cursor.executor_session`），超限则 `step_gate_fail_phase_log(GateFailLog { item: "契约生成", reason: "契约生成反馈边超限（连续修复仍未通过），相位升格 fail", diagnostics })` + `StepFlow::Upgraded`。
- [x] 同文件：步 detail 固定文案——成功 `生成物：写入 {n} 份 / 未变 {m} 份`；两数皆零 ⇒ `生成物：零产出（契约面留白或入口未解析）`（零产出 = 成功，DD-19）；反馈提示固定为 `契约生成失败（第 {feedback}/{limit} 次反馈修复）：请按诊断修订契约（.schema.json 或模型声明）后重新提交：\n\n{diagnostics}`。
- [x] 同文件：新增 `impl TryFrom<ToolStepOutput> for ArtifactGenerateOutcome`（与既有 10 个 impl 同址同式，`Err` 文案「output drift」形态一致）（DD-8）。
- [x] `crates/infra/archi/src/runner.rs`：新增 `pub struct LocalArtifactGenerate;` + `impl LocalArtifactGenerate { pub fn new() -> Self }` + `impl Default`（照 `LocalArchiCheck` 形制）+ `impl ArtifactGenerateRunner for LocalArtifactGenerate`——取消置位即 `fault = Some(RunFault::Stopped)`（渲染前与写盘前各判一次，不改 `workspace_render` 签名）→ `archi::workspace_render(root)` 的 `Err` 与 `crate::api_artifacts::write_artifacts(root, &files)` 的 `Err` 各折叠成一条 `diagnostics` 串 → 成功把 `ArchiApiWriteOutcome { written, unchanged }` 搬入 `ArtifactGenerateOutcome`。MUST NOT 重实现渲染 / 比对 / 写盘，MUST NOT 出现第二份 `fs::write`。
- [x] `crates/infra/archi/src/lib.rs`：装配 +1 行 `pub use runner::LocalArtifactGenerate;`（`mod runner` 保持私有；这是本变更对 crate 根唯一的新增面，不改变任何已声明导出）。
- [x] `packages/desktop/src-tauri/src/commands/change_flow/mod.rs`：`LocalToolSteps::new(...)` 在 `archi` 与 `vcs` 之间增一位 `Some(Arc::new(LocalArtifactGenerate::new()))`（`use archi_runtime::LocalArtifactGenerate;` 同批）。
- [x] 同批机械传导：`.../orchestration/src/{steps,port}_test.rs`（装配 +1 参、`ApiGenerate` 命令分派、装配缺席 ⇒ `Err`）、`.../orchestration/src/walker_test.rs`（新步分派与三分派）、`.../infra/archi/src/runner_test.rs`（委托锚 / 两跑幂等 / 取消）、`packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs`（装配链路）——**新增断言由测试相位写**，本条目只做编译与既有断言传导。

## 阶段 4 · 决策知识面（定案 D-2）

- [x] `crates/core/orchestration/src/decision.rs`：`DecisionInput` 增 `pub change: String`（doc 写明「change **目录名**；MUST NOT 用 `change_id`——UUID 形态拼出的路径不存在」）。
- [x] `crates/core/orchestration/src/walker.rs`：`build_decision_input` 增 `change: detail.name.clone()`（填充点单处，取 `ChangeDetail.name`）。
- [x] `crates/core/orchestration/src/prompt.rs`：`decision_prompt` 的 `format!` 增一个插值位，在开头句之后插「变更目录：`openspec/changes/{change}/`（提案与变更范围见其 `proposal.md`）」一行；窗口段仍紧随其后（DD-11：窗口仍是最前的**段**、本行是「一行」）。
- [x] 同文件：新增「`## 覆盖率不足的归因框架`」段，正文按 explore §7.4 定稿（① 用例设计遗漏 → `test-design`；② 文档落后于代码 → `dev-design`；③ 模块间依赖 / 接口设计不合理 → `dev-design`；③ 的止损：先对比 `proposal.md` 的变更范围，范围外 ⇒ `stop` 且 reason 写清根因 / 影响面 / 建议，或先 `ask_user_question`）；段位固定在「失败清单」之后、「可回溯白名单」之前，门控 `input.phase == "test-execution"`（非该相位零该段、零残留标题）；MUST NOT 引入 Tera，`decision_fix_prompt` / `spec_sync_prompt` / `merge_conflict_prompt` 与其余段逐字不变。
- [x] 同批机械传导：`.../orchestration/src/{decision,prompt}_test.rs` 内所有 `DecisionInput { … }` 构造点补 `change`（建议夹具默认非空目录名形态），既有段序 / 窗口段 / 失败报告断言逐字保留；新增归因段与 UUID 反例断言由测试相位写。

## 阶段 5 · 角色知识面与注入矩阵（定案 C / D-1 / E）

- [x] `crates/core/workflow/src/prompts/implementation-generator.md`：契约纪律补第 ④ 条「继承生成物类型」——本模块若已有 `<入口主干>.i.rs` / `.i.ts`，**先整读**、类型以它为准、MUST NOT 重复声明同名类型（会 `E0428`）、`impl` 块写在本模块任意手写文件；①②③ 与 archi 工具三名（`archi_module` / `archi_api` / `archi_drift`，零 `archi_generate`）逐字保留。
- [x] `crates/core/workflow/src/prompts/test-design-planner.md`：过程 4a 三级标题左侧改「有契约面 ⇒ 模块根路径 / 无契约面 ⇒ 源文件（降级路径）」；4b `#### 待测功能` 改为从 schema 派生（`properties` 的 `x-function` 键 + `$defs` 非纯 `$ref` 类型）；4c 用例覆盖契约声明的场景 + 场景异常 + 边界；新增自检「契约面每个 op / type 至少一行用例」；明写「覆盖率归因 MUST NOT 写进 `test-design.md`」；「不得 grep 源文件导出声明或虚构条目」与「接口定义是手写真相」两句逐字保留。
- [x] `crates/core/workflow/src/prompts/test-design-evaluator.md`：T8-U1 的左侧放宽为「文件路径**或模块根路径**」；T2 的「被测文件或模块」列与 heading 左侧双向一致（模块根同判）；Check List 追加 T10（契约面覆盖：每个 `x-function` 键与每个非纯 `$ref` 的 `$defs` 类型都有 `#### 待测功能` 条目）；T1–T9 逐字保留（判据数 T1–T9 → T10）。
- [x] `crates/core/workflow/src/prompts/code-review-evaluator.md`：工具行补 `archi_api`（取 `check` 的两轴读数）；Check List 追加 C11「契约声明的行为在代码中已实现，且实现与模块文档的描述一致」，三条边界写死（名字存在性归 `apiMissing` / 无契约面按 `assets.interface.abstract` 记 pass 并注明 / 覆盖面只到本次变更涉及的模块）；C1–C10 逐字保留，MUST NOT 写「与 C3 的分工」类元规则。
- [x] `crates/infra/agent/src/compose.rs`：`archi_matrix` 的 `("code-review", "evaluator")` 行由 `[ARCHI_MODULE_TOOL]` 改为 `[ARCHI_MODULE_TOOL, ARCHI_API_TOOL]`；其余七行与 archi 来源臂逐格不变（`implement/executor` 仍零 `ARCHI_GENERATE_TOOL`，两起草相位仍全开）。
- [x] 同批机械传导：`crates/infra/agent/src/compose_test.rs` 的矩阵表断言按新行改判，写权对拍断言（对拍集恰 `{archi_element, archi_relation}`）逐字保留；`.../workflow/src/write/phase_table_test.rs` 内的 md 断言与 `.../orchestration/src/prompt_test.rs` 按四份 md 的定稿措辞改判（其余 10 份 md 的「零 archi 工具字样 / 零 `backtrack`」断言逐字保留）。

## 阶段 6 · 前端步词汇（B′）

- [x] `packages/desktop/src/views/changes/flow/run-state.ts`：`normalizeKind` 增 `case 'api_generate': return 'apiGenerate';`、`stepWord` 增反向 `case 'apiGenerate': return 'api_generate';`（两处单点，词汇 22 → 23）。
- [x] 同文件：`groupOf` **零新分支**（`apiGenerate` 走既有 `default` 归 `toolStep`），只把函数 doc 的类比清单补一个词（`archiCheck / mutationTest / apiGenerate / 相位机步`）（DD-13）。
- [x] `packages/desktop/src/views/changes/flow/run-step-node.tsx`：`STEP_LABEL`（穷尽 `Record<ChangeStepKind, string>`）补 `apiGenerate: '契约生成'`（DD-14）。
- [x] 同批机械改判：`packages/desktop/src/views/changes/flow/run-state.test.ts` 的词汇表 / 逐词对拍 / 身份键三处锚由 22 改 23，并断言 `apiGenerate` 归 `toolStep`（既有渲染面断言逐字保留）。
- [x] 核对 `packages/desktop/src/types/generated/**` 由 `bindings:export` 重生成（唯一差异 = `changeStepKind` 联合多一个 `'apiGenerate'`），MUST NOT 手改。本轮**不产任何 `.i.ts`**（本仓新模块 0 例）⇒ `knip` / `tsc` 的孤儿生成物风险不在本变更的判据面（设计 R-7 已登记）。

## 阶段 7 · 语料与 golden（B′）

- [x] `crates/core/workflow/tests/fixtures/`：run 域种子构造器补一条 `api_generate` 节点（dev-design 相位、工具步、token 四字段皆 `None`）；既有 22 词样本与五条存量解码样本（`phase_start` / `phase_log` / `verdict_gate` / `retry_gate` / `whitelist_gate`）逐字保留、注释仍标「存量形态」。
- [x] `crates/core/workflow/tests/corpus_golden_test.rs`：全词汇计数由 22 改 23（用例名 / doc 的「二十二值」措辞同批）。
- [x] `crates/core/workflow/tests/golden/*.json`：经 `DESKTOP_GOLDEN_REWRITE=1` **显式重写**并**人工确认 diff 范围**——预期差异只含「新增 `api_generate` 节点 + 词汇计数」，其它字段漂移即停并归因（DD-17）。MUST NOT 手改 golden、MUST NOT 静默接受整份重写。

## 阶段 8 · 契约资产核对与版本

- [x] `.dev-team/architecture/models/Backend/Core/Archi.md`：「入口解析三态」段的六行工作树改动**只核对不重写**——口径核对清单：① 两面按「判据 / 投影 / `bootstrap`」vs「生成物渲染 / 索引 `generated` 列」分述（与 `entry_state` / `generation_entry` 的实现一致）；② 明写检查面的四条不可用理由即该面读数、中间态不是债；③ 零导出名、零判据清单、零架构域路径模板。若发现措辞与实现分叉，就地改这一处（DD-15）。
- [x] `.dev-team/architecture/models/**/*.schema.json`（12 份）与 `graph/model/*.toml`：**零改动**（拓扑与接口零 delta；MUST NOT 为「找正例」给 `Desktop.GeneratedBindings` 补 `entry` 或造 `index.ts`）。
- [x] `packages/desktop/package.json`：`version` 相对落地时 `HEAD` 现值 +1 patch（预期 `0.7.31`）；`src-tauri/tauri.conf.json` 经 `"version": "../package.json"` 跟随；`src-tauri/Cargo.toml` 的 crate 版本行 MUST NOT 随动；`check` 的三段命令串（`server:check` → `bindings:export` → `client:check`）逐字不变。

## 阶段 9 · 只读自查（零写入）

- [x] 生成物固定点自查：3 份 `lib.i.rs` 与 `graph/INDEX.toml` 重跑生成为**逐字节不变**（零导出 / 零 `$defs` 变化）；`packages/desktop/src/types/generated/**` 的唯一差异 = `changeStepKind` 多一个词（生成由桌面端链路执行，agent 只读 diff）。
- [x] `archi_drift` 零 error、`archi_api check` 的三类差异仍空（`artifacts.mismatched` / `missing` / `orphaned`）、`apiFindings` 与基线逐条相等（`apiEntryMissing` 仍零、`apiMissing` / `apiSignatureMismatch` 仍 `error` 档）；`archi_module` 的 `resolvedEntry` 与 `bootstrap` 行为逐字不变。
- [x] 改动集自查：`git status --porcelain` ⊆（`design.md` 变更清单「修改文件」表 23 行 + 测试影响表 14 行 + 本 change 目录全量：`proposal.md` / `explore.md` / `design.md` / `tasks.md` / `test-design.md` / `specs/**` / `reports/**`）；12 份 `.schema.json`、`graph/model/*.toml`、`api/emit/**`、`api/schema.rs`、`common.json`、接口判据与档位、`infra/agent/src/sdk/mount.rs`、`workflow/src/write/phase_next.rs`、`checks/**`、`ACCEPTANCE_STEPS`、`crates/*/Cargo.toml` 零 diff；`openspec/specs/**` 基线零改动。
- [x] 三枚举序自查（R-4）：`StepNode` / `RunStepKind` / `ChangeStepKind` 三处变体序的**前 22 词逐字不变**、`ApiGenerate` 在末位、三处 `as_str()` 逐字 `"api_generate"`；`StepGroup::Gate` 与 `group()` 三词分支仍在。
- [x] 阶段顺序自查：逐阶段核对「该阶段做完即全绿」——阶段 1 的 `mod_test` 两处改判与 `check_test` needle 随源改动同批；阶段 2 的 22→23 词表随枚举同批；阶段 3 的相位表 4 处 `steps.len()` 与合计 31 随 `DEV_DESIGN_STEPS` 同批；阶段 4 的 `DecisionInput` 构造点随字段同批；阶段 5 的矩阵行与 md 断言随源改动同批；阶段 6 的前端词表随 `bindings:export` 同批。任何「前序阶段依赖后续阶段产物」的条目即错位。
