# 任务: archi-assets-phase-responsibility

> 依据 `design.md`（C1–C10 / D-1–D-12）与 `proposal.md` 的验收标准。**次序即依赖**：先落「元素事实与归属面」（C1 / C2），再落判据语义（C3–C5），最后落检查点与承载面（C6–C10）；存量债收口在门禁可跑之后。测试与语料由测试相位承接，本清单不含测试编写任务。
>
> **回退重发（2026-12-02）补入**：提案已重发「变更范围」权威清单（9 个 † 源文件、`sdk/mount.rs` + `mount_test.rs`、21 个测试文件、例外三格）。§0–§12 是已落部分；**§13 是承载面收口**——`mount.rs` 三处工具描述与骨架工具行已换面（AC-20），改动集已按提案四张表重核（AC-16）；`mount_test.rs` / `archi_knowledge_test.rs` 的断言改写与体量锚重冻归测试相位。
>
> **第二轮回退重发（2026-12-02）**：只修**文档算术与读数计数**——步数合计 **32**（requirement，31 → 32：基线 31 仅 dev-design +1 步；`code-analyze` 在 test-only 表 25 → 26）、全量读数 **432 可扫 / 361 排除 / 2 真无主**（433/360 为漏记新增 `drift/fact.rs` 与 `drift/fact_test.rs`）。按回溯结论，§0–§13 的实现与承载面**零返工**；新增 **§14** 只做五处文档（proposal / spec / design / test-design / reports）的数值一致性核对。§14 是本轮唯一未落项。
>
> **执行序（章节号是关注点分组，不是严格序号）**：§1 的类型换面单独不编译 → §3 的报告结构清理（含 `drift/mod.rs` 构造点）给出第一个编译绿点 → §2 的全量留痕在此之后执行（51 条 ① 的既有读数取基线报告，升格后的落点在 §11 复核）→ §4 / §5 的语义与判据 → §6–§10 的承载面 → §11 / §12 收口 → §13 承载面收口与改动集重核 → §14 文档数值核对（第二轮回退的唯一增量）。

## 0 · 前置核对（零落笔）

- [x] 确认模型面零 delta：`git status --porcelain .dev-team/architecture/graph/model` 为空；`archi_module` 概览仍 54 元素 / 127 关系
- [x] 确认契约面零 delta：13 份 `.dev-team/architecture/models/**/<叶段>.schema.json` 与六个 `NN-*.toml` 逐字节未变（`git diff --stat` 只命中三份 `.md`）
- [x] 确认三份契约资产 md 已在工作树（`Backend/Core/Archi.md` / `Backend/Infra/ArchiRuntime.md` / `Desktop/Views/Architecture.md`），且本次定稿后的 `Archi.md` 已无「接口面启用」「档位常量表」残留（`grep -n '启用是一次性\|判据十条\|输入是根目录与模式'` 零命中）

## 1 · 元素事实与归属面（前置机制：不做则整套判据不成立）

- [x] 新建 `packages/desktop/src-tauri/crates/core/archi/src/drift/fact.rs`：`ElementFacts`（`with_code`（FQN 集）+ `unresolved`（FQN → 成因清单 `file：message`，去重））、`ElementFacts::build(root, elements, unresolved_files)`（一次 `walk_source_files` + 一次 `OwnerIndex::build`，排除约定不参与）、`ElementFacts::has_code` / `unresolved` / `unresolved_notes`（降级文案的成因来源）、`element_has_code(root, element)`（单元素包装，零 `entry` 读、零编译）、`has_import_facts(edges, fqn)`（`edge.from == fqn`）
- [x] 在 `crates/core/archi/src/drift/mod.rs` 顶部加 `pub mod fact;`，并让 `fact` 只依赖 `scan` / `dto` / `drift::report` 的类型（`api` 侧稍后反向引用它）
- [x] `crates/core/archi/src/scan/owner.rs`：`Owner::Element` 去 `gate` 分量、`OwnerEntry` 去 `gate`，`build` / `owner_of` / `longest_prefix_hits` 的返回元组降一元（归属判据：归一 / 三候选并集 / 最长前缀 / 同长不任选，逐字不动）
- [x] `crates/core/archi/src/scan/mod.rs`：归属循环删 `GateTier::Off` 分支（命中即入 `matched_files`，`unmatched_files` 只剩 `Ambiguous` / `None`）；`ScanInput` 改 `{ root, files: Option<&'a [String]>, exclude, elements, cancel }`；删 `changed_files` 计数与增量过滤（保留 `files: Some(list)` 的白名单过滤分支）
- [x] `crates/core/archi/src/drift/report.rs`：`ArchiScanReport` 删 `mode` / `changed_files`；同一批删 `ArchiDriftMode` 类型（其余报告字段本步不动）
- [x] `crates/core/archi/src/relation.rs`：`ScanInput` 构造改 `files: Some(&from_side_sources(root, &elements, from))`，删 `ArchiDriftMode::Incremental` 引用；`relation_detail` 的返回面零变化
- [x] `.../archi/src/drift/mod.rs` 的 `CheckInput` 改 `{ root, change, cancel }`（删 `mode` / `changed`），四处构造点同步去参：`crates/infra/archi/src/runner.rs`、`packages/desktop/src-tauri/src/commands/archi/mod.rs`、`crates/infra/agent/src/sdk/archi_tool.rs`、`crates/infra/agent/src/sdk/preclose.rs`（`core/archi/tests/perf.rs` 属测试相位）；同批把本文件 `scan::scan(ScanInput { … })` 的 `mode` / `changed` 换成 `files: None`（全仓）——本步只要求「入参与口径换面」，`cargo check -p archi` 的绿点与 `Report` / `ArchiScanReport` 构造清理同批在 §3 收口（本步单独处于已知不可编译的中间态），装配逻辑仍在下一阶段改

## 2 · 全量留痕（AC-14 第一段，P3 升格前必须落地）

> 执行时机：§3 的编译同步清理之后（见文首执行序）。本跑的对照基线 `reports/archi/20261201T1738092987153Z.json` 已含 51 条 `unfulfilledDeclaration` 观察项；本节看的是 `matched` 放开后的 ② 读数与逐 `kind` 差额，51 条 ① 升格后的落点在 §11 复核。

- [x] 以仓库根为观察根跑一次全量检查，把**逐 `kind` 读数**（`errors` / `warnings` / `suppressed` / `apiFindings` + `scan.matched` / `unmatchedFiles` / `scannedFiles` / `unresolved`）写进 `openspec/changes/archi-assets-phase-responsibility/reports/`（新文件，MUST NOT 写进 crate 语料、MUST NOT 断言为 0）
- [x] 对照基线报告（`reports/archi/20261201T1738092987153Z.json`：`matched = 0` / `unmatchedFiles = 431` / `scannedFiles = 431`）逐项解释差额，特别是 `matched` 转全量后新出现的 `undeclaredDependency`（② 读数）与既有 51 条 `unfulfilledDeclaration`（基线读数）的差异；升格后的落点在 §11 复核

## 3 · 报告面与档位（C3）

- [x] `.../archi/src/drift/report.rs`：`REPORT_VERSION` 3 → 4（常量现值在 `drift/mod.rs:48`；按 design 的「报告结构单点」迁入本文件，`pub(crate)`，`mod.rs` 以 `use report::REPORT_VERSION;` 引用，`mod_test.rs` / `report_test.rs` 的 `super::REPORT_VERSION` 断言保持可见）；`ArchiDriftKind` 末位追加 `UnfulfilledDeclaration` / `UnusedDeclaration`（`ALL: [Self; 7]`，前五值序不变；`as_str` 两臂同批）；删除 `ArchiObservationKind` / `ArchiDriftObservation`；`ArchiDriftReport` 删 `mode` / `base` / `observations`
- [x] `.../archi/src/drift/mod.rs`：**报告结构删除的编译同步清理**（与上条 `report.rs` 同批；不做则 §1 的 `cargo check` 停在 `Report` 构造，§2 无法执行）——删 `mode` / `base` / `observations` 的读写：`~L285` / `~L289` 的 `match input.mode` 两臂、`~L295` / `~L343` 的两条 `ArchiDriftObservation` push、`~L379` / `~L382` 与 `~L454` / `~L457` 的 `Report` 三键、`~L467` 的 `ArchiScanReport` 两键（`~L83` 的 `CheckInput.mode` 字段已在 §1 删除）；同步收窄 `use report::{…}` 的 `ArchiDriftObservation` / `ArchiObservationKind` / `ArchiDriftMode`；`REPORT_VERSION` 按上条迁入 `report.rs` 后在本文件仅留引用。① 家族迁入 `errors` / `warnings` 与三条降级的语义仍归 §4，本步只保证 `cargo check -p archi` 通过
- [x] 同文件：`ArchiApiFindingKind` 末位追加 `SchemaMissing`（`ALL: [Self; 11]`；`as_str` 与 `category_of` 各加 `SchemaMissing` 臂，`category_of` 的 `schema` 分组归 §5 的八分组但为 §3 编译先落）；`ApiFindingSeverity` 收为二值（删 `Off`、`ALL: [Self; 2]`、补 `Default = Warn`，`as_str` 的 `Off` 臂同删）；`ArchiApiFindingKind::severity()` 的 `ApiUndeclared => Off` 臂改 `Warn`（过渡薄壳），非测试调用点同批收口——`api/check.rs:168` 的 `Off` 守卫按 §5 的恒产出语义删除、`edit/warnings.rs:166` 改 `report::severity(kind, true)`（D-10）、`report.rs::has_error_tier` 改读 `tier`，否则 §3 的 `cargo check -p archi` 不过
- [x] 同文件：新增 `pub fn severity(kind, element_has_code) -> ApiFindingSeverity`、`pub fn drift_severity(kind, element_has_code) -> ApiFindingSeverity`，两者共用私有 `tier(principle, element_has_code)` 与私有 `Principle`（D-2）
- [x] 同文件：`ArchiApiFinding` 加 `#[serde(skip)] pub tier: ApiFindingSeverity`（D-1；specta 字段解析同样认 `serde(skip)`，类型图同步跳过）；同批给 `api/check.rs` 的唯一非测试构造器 `finding(...)`（`~L675`）补 `tier: ApiFindingSeverity::Warn` 占位（§5 改为 `severity(kind, facts.has_code(element))`）；`has_error_tier` 改读 `finding.tier`；`passed()` 三合取形状不变；`ArchiDriftEntry.gate` / `ArchiDriftModel.by_gate` 保留并把注释改为「事实投影、零定级语义」
- [x] `crates/core/archi/src/lib.rs`：再导出面删 `ArchiDriftMode` / `ArchiObservationKind` / `api_enabled` / `gating_findings`，并导出 `fact` 模块的公开项与 `severity` / `drift_severity`

## 4 · 漂移判定装配（C4）

- [x] `.../archi/src/drift/mod.rs`：② 对账删 `off` 短路与 `GateTier` 分档（恒 `warnings`，`message` 去掉 `gate=` 定级措辞）；④ `pathNotFound` 恒 `warnings`
- [x] 同文件：① 家族（`unfulfilledDeclaration` / `unusedDeclaration`）从观察项迁入桶——档位由 `drift_severity(kind, facts.has_code(from))` 决定，三条降级按序判（无代码 ⇒「未激活」；`facts.unresolved(from)` ⇒「不可判」并点名 `unresolved` 的 file / message；`!has_import_facts(&outcome.edges, from)` ⇒「依赖事实取不到」），`message` 逐条点名成因
- [x] 同文件：扫描后调 `fact::ElementFacts::build(input.root, &graph.elements, &outcome.report.unresolved)`，并把 `&facts` 传给 `crate::api::findings`；②ᵃ 恒 `warnings`；`derive_status` 删纳管子集入参、改吃全量 `apiFindings`；删 `crate::api::gating_findings` 调用与所有观察项装配

## 5 · 契约判据（C5）

- [x] `.../archi/src/api/check.rs`：求值序改「资产段并列（ⓐ `schemaMissing` / ⓑ `docMissing`，各报一条、不短路）+ 实现段首错（② `apiEntryMissing` → ③ `apiMissing` → ④ 签名 / 构造器）+ `api = none` 支（`apiUnexpected` 先、`docMissing` 后）+ pair 锚点」
- [x] 同文件：新建 `schemaMissing`（`api = declared` ∧ 派生 `<叶段>.schema.json` 不在盘 ⇒ 一条 warn、`category = schema`）；`category_of` 加 `SchemaMissing => "schema"`
- [x] 同文件：每条 finding 构造时定 `tier = severity(kind, facts.has_code(element))`；P3 两项在 `facts.unresolved(element)` 时降 `warn` 并点名 `unresolved`；删 `apiUndeclared` 的 `Off` 守卫（恒产出、每元素至多一条，`occurrences` 聚合）
- [x] `.../archi/src/api/mod.rs`：`ApiCheckInput` 删 `enabled`、加 `facts: &'a ElementFacts`；`findings(root, elements, facts)`（+1 参）；删 `enabled` 与 `gating_findings`；`artifact_check` 删 `enabled` 赋值与空转的 `elements_of` 调用（模型结构错的 `Err` 面由 `diff::compare` 链保住）
- [x] `.../archi/src/dto.rs`：`ArchiApiCheck` 删 `enabled`（四键），`missing` 字段注释去 `enabled = false` 措辞
- [x] `.../archi/src/edit/warnings.rs`：`contract_severity(kind)` 改调 `report::severity(kind, true)`（D-10），写面 `EditWarning` 的 `kind` / `severity` 词面不变
- [x] 编译核对（**本步只收 `crates/core/archi/src` 库面**）：`cargo check -p archi` 通过，且四名（`gating_findings` / `api::enabled` / `ArchiObservationKind` / `ArchiDriftMode`）在 `packages/desktop/src-tauri/crates/core/archi/src` 内**非测试文件**零命中（`grep -rn … --include=*.rs --exclude='*_test.rs'`）；删净 §3 的 `ArchiApiFindingKind::severity()` 过渡薄壳（非测试调用面已在 §3 改完，测试面归测试相位）；**全仓四名收口在 §12**，本步不得提前断言（§6 的 `port.rs` / `runner.rs`、§9 的 `archi_tool.rs` / `preclose.rs`、§10 的 `commands/archi/mod.rs` 同名字样尚未清理）

## 6 · 门禁执行体与挂载点（C6 / C7）

- [x] `.../core/orchestration/src/port.rs`：删 `ArchiCheckMode`（含 `as_str`）；`ToolCommand::ArchiCheck { change_id: String }`；`ArchiCheckRunner::run(&self, root: &str, name: &str, cancel: CancelFlag) -> BoxToolFuture`；`ArchiCheckOutcome` 零改动
- [x] `.../core/orchestration/src/steps.rs`：`ArchiCheck` 臂删 `changed` 取数与模式 `match`，改三参调用；name 解析、审计行、`Err` 面逐字保留；本臂零 `ArchiveVcsPort` 引用
- [x] `.../core/orchestration/src/walker.rs`：两处 `ToolCommand::ArchiCheck` 构造去 `mode`；两执行体 doc 去模式表述；`fix_prompt` 仍只拼 `outcome.diagnostics`（本层零文案、零类别判断）
- [x] `.../crates/infra/archi/src/runner.rs`：`impl ArchiCheckRunner::run` 改三参；删 `drift_mode`；`CheckInput { root, change: Some(&name), cancel }`；`compose_text` 三条摘要行去 `mode=`；末行改 `FIX_HINT` 单常量两句可选（拓扑段 ⇔ `errors ∨ warnings` 非空；登记段 ⇔ `apiFindings` 非空；`Warnings` / `Errors` 两臂都按判据追加，`Clean` / `Skipped` / `NoChanges` 不加），截断仍走 `clip` / `TRUNCATED`
- [x] `.../crates/infra/archi/src/lib.rs`：头注释的「零 vcs（变更集经 port 注入）」改准为「零 vcs（无变更集概念）」
- [x] `.../core/workflow/src/write/phase_table.rs`：`DEV_DESIGN_STEPS` / `CODE_ANALYZE_STEPS` 各在 `ApiGenerate` 之后、`Evaluator` 之前插入 `StepNode::ArchiCheck`（`on_fail = FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }`）；两 static 的 doc 改为 4 步；`INITIALIZE_STEPS` / `IMPLEMENT_STEPS` / `TEST_EXECUTION_STEPS` / `ARCHIVE_STEPS` 与 `StepNode` / `RunStepKind` / `ChangeStepKind` 逐字不动

## 7 · 反馈文案与决策 prompt（C9 / AC-18 / AC-19）

- [x] 复核 `FIX_HINT` 在 `crates/infra/archi` 内**恰一个常量**、两句字面量各恰出现一次（`MUST NOT` 第二份副本、`MUST NOT` 拆成两个常量），且既有有界性（按元素对聚合、每条至多两处 `file:line`、`MAX_REPORT_CHARS` 截断）逐字保留
- [x] `.../core/orchestration/src/prompt.rs`：新增私有 `write_scope_attribution_section() -> &'static str`（两行静态对照：拓扑类 ⇒ 回 `proposal`；登记类 ⇒ 回 `dev-design` / `code-analyze`，测试向工作流由 `code-analyze` 承接），在 `decision_prompt` 里恒拼接（与 `phase` 无关）
- [x] `.../core/orchestration/src/decision.rs`：仅补 doc 一句「写权分工对照段落在 `prompt.rs`」；`DecisionInput` 字段面、`allowed_backtrack_phases` 集合零改动

## 8 · 工具面、知识骨架与三份 planner md（C8）

- [x] `.../crates/infra/agent/src/compose.rs`：`("proposal", "executor")` 行改为 `[ARCHI_MODULE_TOOL, ARCHI_SEARCH_TOOL, ARCHI_DRIFT_TOOL, ARCHI_SCAFFOLD_TOOL, ARCHI_ELEMENT_TOOL, ARCHI_RELATION_TOOL]`（撤 `ARCHI_API_TOOL` / `ARCHI_GENERATE_TOOL`）；其余八行与 `model_write_lock` 同集对拍逐字不动；`archi_matrix` doc 补「`api` / `generate` 收面为两处登记相位」
- [x] `.../crates/infra/agent/src/archi-knowledge.md`：新增「拓扑 / 登记两层」段（含「该字段的值能不能从代码或磁盘事实里读出来」判据与两类归属点名），把「设计顺序」的单相位三步换成一句跨相位表述；新增禁令「判据档位与检查点知识 MUST NOT 进骨架」（零四原则 / 零「元素有代码 ⇒ error」/ 零相位名）
- [x] `.../crates/infra/agent/src/archi_knowledge.rs`：骨架说明与体量锚按重测值同批更新（两处精确 `assert_eq!` + 三处门限文案；超限压缩同段冗余，MUST NOT 抬门限），`build` 的目录追加段与 `<>` 占位符禁令不变
- [x] `.../core/workflow/src/prompts/proposal-planner.md`：工具行改六名；写面写「拓扑定稿 + 登记预测 + 文档初稿」；两条禁令（MUST NOT 写 `.schema.json` / MUST NOT 调 `archi_generate`）；「变更范围 - 实现文件 MUST 列出架构契约资产清单（模块文档 / 接口定义 / 模型声明）」；自查边界（只处理拓扑类，`entry` / `apis` / schema / doc 属下游）
- [x] `.../core/workflow/src/prompts/dev-design-planner.md` / `code-analyze-planner.md`：写面写「登记定稿 + 接口定义 + 模块文档 + 生成物」；「MUST NOT 改拓扑（缺元素 / 缺边 / `kind` 错 ⇒ 回 proposal 由用户裁决）」；`code-analyze` 另加执行前提（待分析模块实现已就位，不成立即停，MUST NOT 扩写权）与「P3 的 `error` 指向实现未到位」边界句；三份 md 零字段形态长表、零路径模板

## 9 · agent 侧机械随动（† 补遗文件）

- [x] `.../crates/infra/agent/src/sdk/archi_tool.rs`：`archi_drift` 工具调用改 `CheckInput { root, change: None, cancel }`；`archi_api` 的 `check` 动作构造 `ElementFacts::build(&self.root, &graph.elements, &[])` 并传给 `api::findings`
- [x] `.../crates/infra/agent/src/sdk/preclose.rs`：收口自检的 `CheckInput` 去 `mode` / `changed`
- [x] `.../crates/infra/agent/src/sdk/archi_drift_view.rs`：`drift_summary` 删 `mode` 键、`counts.observations`、`scan.changedFiles`；`bySeverity` 改读 `finding.tier.as_str()`；`drift_entries` 删 `observations` 注入；三 scope 的层级（summary ⊂ entries ⊂ files）不变
- [x] `cargo check -p agent-runtime`（或对应 crate）通过，确认 agent 侧无 `report.mode` / `report.observations` 残留

## 10 · 命令面与前端（C10 / AC-13）

- [x] `packages/desktop/src-tauri/src/commands/archi/mod.rs`：`archi_drift(root: String)` 与 `archi_drift_inner(root: &Path)` 去 `mode` 与 `vcs` 依赖（`ProcessArchiveVcs` / `ArchiveVcsPort` / `CheckInput.mode` 引用一并撤除）；`archi_api_check` / `archi_api_check_inner` 出参去 `enabled`
- [x] `packages/desktop/src/views/architecture/lib/drift-marks.ts`：`unfulfilled` 取数改 `report.errors` ∪ `report.warnings` 的 `kind === 'unfulfilledDeclaration'`（两段同读），`suppressed` 与冲突取 `unfulfilled` 的口径不变；文件 doc 同步（MUST NOT 再引用 `observations`）
- [x] `packages/desktop/src/views/architecture/hooks/use-archi-drift.ts`：`useArchiDrift(root: string | null)`（−1 参）、`loadedKey` 改 `${root}`、`commands.archiDrift(root)`
- [x] `packages/desktop/src/views/architecture/components/architecture-panel.tsx`：调用点改 `useArchiDrift(root)`；`mode: CanvasMode` 入参保留（它只承载能力差异的写入口门控）
- [x] `packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx`：删 `enabled` 分支与「接口面未启用」文案；冷启动态改由 `schemaMissing` / `docMissing` 读数呈现（零二次 invoke、零重算判据）
- [x] 重跑 `bindings:export`（不得手改 `packages/desktop/src/types/generated/**`），review diff 恰为 design「路由 / API 设计」的**六项**绑定差异类目——① `ArchiObservationKind` 类型离场 ② `ArchiDriftKind` +2 值 ③ `ArchiApiCheck.enabled` 离场 ④ `ArchiDriftReport.observations` 离场 ⑤ 报告 `mode` / `base` / `changedFiles` 三键离场 ⑥ 模式轴的同一投影（`ArchiDriftMode` 类型离场 + `archiDrift(root)` −1 参 + `ArchiScanReport.mode` / `changedFiles` 离场，见 Q-1）；且 `DTO_TYPES` 清单净减 3（`ArchiDriftObservation` / `ArchiDriftMode` / `ArchiObservationKind`）、零新增

## 11 · 存量债收口（AC-14 第二段，门禁可绿）

- [x] 处置 ① 的残余 1 条（`Desktop.Views.Changes.Agent → Desktop.Components.Ui`，唯一引用点仅测试文件）：默认在 `.dev-team/architecture/config.json` 的 `ignore` 追加该元素对 + `reason`（MUST NOT 用 glob、MUST NOT 用 `exclude` 掩盖）；若用户裁决改模型（删边），则同步收回「模型零字节」的判据口径
- [x] 确认 `errors[]` 内 `unfulfilledDeclaration` / `unusedDeclaration` 的 `error` 档为 **0**（后端 50 条 Cargo 派生边必须落 `warn` 且 `message` 逐条点名「依赖事实取不到」），残余免豁免可指
- [x] 再跑两次全量检查：第二次报告除 `timestamp` 外与第一次逐字段相同（幂等）；收口读数 `status = warnings`、`passed = true`，并把这份「首日后读数」写进 change `reports/`

## 12 · 契约资产与收口核对

- [x] 三份模块文档定稿核对：`Backend/Core/Archi.md`（四原则与元素事实、观察项退役、`version 4`、`schemaMissing` 与「留白 = 空 schema」、零「接口面启用」）、`Backend/Infra/ArchiRuntime.md`（四处挂载 / 全仓 / 零 vcs / 三合取换面）、`Desktop/Views/Architecture.md`（`errors[] ∪ warnings[]` 两段取数 + `enabled` 退役后的冷启动读数）；三份 MUST NOT 列导出名
- [x] `archi_generate` 重跑：`.i.rs` / `.i.ts` / `INDEX.toml` 逐字节不变；`archi_api` 的 `check` 三轴为零
- [x] `archi_drift` 自查一次：`archi_drift` 非空即逐条修（本变更起它读的是新判据面），确认无新增的 `schemaMissing` 之外的意外条目
- [x] **全仓四名收口（本清单的最终门）**：`grep -rn "gating_findings\|api::enabled\|ArchiObservationKind\|ArchiDriftMode" packages/desktop/src-tauri/crates packages/desktop/src-tauri/src --include=*.rs --exclude='*_test.rs' --exclude='perf.rs'` 零命中；并单独核对 `ArchiCheckMode` 在 `crates/core/orchestration` / `crates/infra/archi` / `crates/core/archi` / `src-tauri/src` 的非测试文件零命中（AC-9）。**测试面显式豁免**：`*_test.rs` 由测试相位改写；`crates/core/archi/tests/perf.rs`（`L34` / `L182` 仍持 `ArchiDriftMode` / `CheckInput.mode`）不在 `*_test.rs` 排除式内，MUST 以 `--exclude='perf.rs'` 显式排除，并在测试相位改写——本清单 MUST NOT 用「全仓零命中」覆盖它
- [x] `packages/desktop/package.json` 的 `version` +1 patch；确认 `src-tauri/tauri.conf.json` 与 `src-tauri/Cargo.toml` 逐字不变
- [x] 改动集核对：`git status --porcelain` ⊆ 本 change 目录 + design「修改文件」清单（含 † 补遗 9 项）+ 三份契约资产 md + 必要时 `config.json`；`openspec/specs/**` 零改动

## 13 · 承载面收口与改动集重核（回退重发补入，已落）

> 三项依据：AC-20（承载面收口）、AC-12（骨架工具行按可用面分层）、AC-16（权威清单换口径）。三处旧句**不参与编译与判定**，删漏不会红（R-13）——故本节逐条给可 grep 的落点，不靠「读一遍觉得对」。

- [x] `.../crates/infra/agent/src/sdk/mount.rs` 三处描述收口（判据面已在 §3–§5 落完，描述面尚未跟上）：
  - `archi_api_definition`（doc + 描述）：第 ④ 句由「`check` 的 `artifacts.enabled = false` 即接口面未启用（此时 `findings` 恒空，不等于零问题）」改为「判据摘要全量、无『接口面是否启用』这一层：没有 schema 时每个 `api = declared` 元素各一条 `schemaMissing`（`warn` 档不阻断）」——**零 `enabled`、零「不等于零问题」**，`schemaMissing` 与「不阻断」两个针必须在场
  - `archi_drift_definition`（doc + 描述）：删「gate 全 off 时 unmatchedFiles 是数百条量级的常态不是错误」整句，改为「归属面覆盖全部 `path` 非空元素（`gate` 不参与匹配）、`unmatchedFiles` 只剩真无主（明细只在 `scope = files` 出现）；`errors` / `warnings` / `apiFindings` 非空即逐条修——`warn` 档不阻断、`errors` 档阻断」；「恒全量、零写盘」「`files` 只在排查归属问题时用」「`durationMs` 让重复调用的浪费可见」三句逐字保留
  - `archi_scaffold_definition`（描述）：`bootstrap` 指路限定到已下发 `archi_api` 的会话（两格例外）——「接口面的草稿（契约骨架 + 文档骨架）用 `archi_api` 的 `bootstrap` 取——该工具只在已下发它的会话（登记与接触面的写权会话）可用」
  - 零变化面（改多即误改）：参数 schema 与 `required`、工具名常量、`ToolTier` / `ToolExec`、`build_registry` 项数、兄弟描述函数；`mount.rs` 的改动只出现在上述四处行号附近
- [x] `.../crates/infra/agent/src/archi-knowledge.md` 的「工具面」段按可用面分层重写（现文一行「读五件…」）：全相位读四件逐名各一句何时用（`archi_search` 发现 / `archi_module` 定位 / `archi_drift` 漂移读数 / `archi_scaffold` 字段词典）+ 写两件（`archi_element` / `archi_relation`——参数面即字段清单、坏文本零落盘）+ 「MUST NOT 手拼 TOML」+ 手改出口一句（工具表达不了的才手改，改完 `archi_module` 自查 `file:line`）+ 自检纪律（`archi_drift` 非空即逐条修）；`archi_api`（三动作）与 `archi_generate`（生成物重生成）**移入「两格例外」**（只在登记与接触面的写权会话下发）并配自我定位句「本会话未下发者即不属本相位，MUST NOT 调用」；**零「读五件」式并列、零相位名 / 步名 / 零 `enabled` / 零 `observations`**；「三资产分工」「拓扑与登记两层」「设计顺序（跨相位）」「三条不可越界」「留给判断」五段内容不动
- [x] `.../crates/infra/agent/src/archi_knowledge.rs`：模块 doc 的「archi 工具面共三写工具…第三个写工具 `archi_generate`…在骨架里以一句点名、不占写面名单」改为「两格例外（`archi_api` / `archi_generate`）」措辞；`SKELETON` 的 doc 段清单（现已含「拓扑与登记两层」）随工具面改面并核对与骨架实际段数一致；`build` 的目录追加段与 `<>` 占位符禁令逐字不动
- [x] 骨架体量复测（门限重冻归测试相位）：改后按 LF 归一 + `trim_end` 实测骨架 **2022 B** / 全文 **2211 B**（改写前 1824 / 2013；派生段 189 B 未变，故门限按同批重测值应为 2029 / 2229，即原「实测 +7 / +18」包线）。两处精确断言与三处门限文案的改写按下一格归测试相位（`archi_knowledge_test.rs`），本相位不制造测试 diff；超限已只在工具面同段压缩冗余（`archi_api` 三动作只留动作名），三条禁令（零值域行 / 零字段形态 / 零诊断词表）逐字保留
- [x] 全仓承载面 grep 门（AC-20 ②）：`artifacts.enabled`、`gate 全 off` 在 `archi-knowledge.md`、三份 planner md、`packages/desktop/src-tauri/crates/core/workflow/src/prompts/**` 其余 11 份里**零命中**（实测零命中）；`archi_api` / `archi_generate` 在骨架里只以「两格例外」措辞出现（不与之并列成可用面），骨架「读五件」零命中、零相位名 / 零步名 / 零 `enabled` / 零 `observations`（实测零命中）。唯一在案的「读五件」在 `dev-design-planner.md` 的工具行（该相位矩阵确下发五只读 + 两写 + 一生成物写，且该行按 `desktop-phase-prompts` 的 Module Contract「工具行八名逐字不变」保持原样，AC-12 的「MUST NOT 并列成读五件」只约束骨架）
- [x] 承载面 diff 面核对（AC-20 ③）：`git status --porcelain` 的承载面部分只出现在 `sdk/mount.rs` / `archi_knowledge.rs` / `archi-knowledge.md` 三处（`sdk/mount_test.rs` 与 `archi_knowledge_test.rs` 在本轮为零 diff）；`mount_test.rs` 与 `archi_knowledge_test.rs` 的断言改写归测试相位，本相位只改正文（既有描述断言在此后会红，属预期，MUST NOT 为转绿改测试）
- [x] 编译核对：本节只改 prose（`mount.rs` 的描述常量与 doc 注释、`archi_knowledge.rs` 的模块 doc、`archi-knowledge.md` 经 `include_str!` 编译期嵌入）——零 Rust 语法面变化、零新符号、零 import 变化。按相位纪律**未在 agent 内执行** `cargo check -p agent-runtime` / `-p workflow`（静态脚本由桌面端执行）
- [x] 改动集核对换口径（AC-16）：`git status --porcelain` ⊆ 提案「变更范围」四张表（实现文件 / 测试文件 / 契约资产 / 「不要修改」的两格例外）+ 本 change 目录；逐项确认 9 个 † 源文件、`sdk/mount.rs`、21 个测试文件在列（`mount_test.rs` 本轮零 diff，归测试相位）；**零 diff 行逐行交代**（`api/paths.rs` 零行为变化、`decision.rs` 仅 doc、`infra/archi/lib.rs` 仅头注释、`dto.rs` 的 `missing` 注释、`sdk/mount.rs` 的兄弟描述函数 / 工具名常量 / 参数 schema / `build_registry` 项数）；`scan/exclude.rs` / `drift/config.rs` 的排除规则、`api/emit/**` 渲染规则、`edit/**` 除 `warnings.rs`、其余 11 份角色 md、`src-tauri/Cargo.toml` / `tauri.conf.json` 一律零 diff
- [x] `openspec/specs/**` 零改动（delta-only，实测零命中）与 `packages/desktop/package.json` 的 `version` 已在 §12 核对（0.7.37 → 0.7.38）；本节收口后复跑 `archi_drift` 与 `archi_api`：模型面零 delta（**54 元素 / 127 关系**、`byGate = off 54`、`structuralErrors = 0`、`modelHash` 与基线同源）；生成物三轴零差异（`mismatched` / `orphaned` / `missing` 全空）；判据摘要为 `apiFindings = 80`（`docMissing` 35 + `schemaMissing` 33 + `apiUndeclared` 12，`error` 档 0）

## 14 · 文档算术与读数核对（第二轮回退补入）

> 本轮回退的唯一失败是 AC-8 的**文档算术**（原文「31 → 33 / 合计 33」，源头在 proposal 与 spec，随动到 design / test-design / reports）；判据面与实现按回溯结论**无需返工**。本节只核对「同一组数字在五处同源」，不重跑实现、不改源码。

- [x] 复核步数表述一致且为 **32**（requirement，31 → 32）/ **26**（test-only，25 → 26）四处：`proposal.md`（AC-8 + 「能力」表）、`specs/desktop-workflow-write-face/spec.md`（逐相位求和 + Module Contract 增量）、`design.md`（C7 + AC-8 回应行）、`test-design.md`（AC-8 行与断言表）；陈旧值零命中（修订说明行显式豁免）——`grep -rn "合计 33\|31 → 33\|33 步\|33（requirement" proposal.md design.md test-design.md specs/ | grep -v "原文\|陈旧\|修订"` 为空（`exit = 1`）
- [x] 以 `phase_table.rs` 实测复核逐相位求和：requirement `4+2+4+2+4+3+2+1+1+9 = 32`、test-only `4+2+4+2+3+2+9 = 26`；两表的 +1 各在自己的表内（dev-design 在 requirement、code-analyze 在 test-only），MUST NOT 把 code-analyze 的步并计到 requirement 表（这是原文 33 的误算成因）
- [x] 复核全量读数计数为 **432 可扫 / 361 排除 / 430 认领 → 2 真无主**，且 `proposal.md`（AC-3 / AC-10 / R-5）、`design.md`（AC-3 / AC-10 回应行）、`reports/archi-readings-v4.md` 三处同源；陈旧值只允许以「原文 / 基线」身份出现：`433` 只许在 proposal / design 的修订说明里、`360` 只许作 `reports/archi-readings-v4.md` 的基线列（`excluded` 基线 360）与修订说明，MUST NOT 作为本次读数
- [x] 复核 `reports/archi-readings-v4.md` 的逐 kind 读数与最近一次实跑一致：`errors = 0` / `warnings = 92`（`unfulfilledDeclaration` 50 + `undeclaredDependency` 42）/ `suppressed = 1` / `apiFindings = 80`（`docMissing` 35 + `schemaMissing` 33 + `apiUndeclared` 12）；差值只允许来自工作树新增的可扫文件，且须在报告里逐条解释（新增 `drift/fact.rs` / `drift/fact_test.rs` 两条即此形态）
- [x] 确认本轮回退零源码返工：`git status --porcelain` 的源码面与上一轮一致（无新增实现 / 测试 diff）、`openspec/specs/**` 仍零改动（delta-only）；核对结论追加一行到 `reports/`（格式：「五处一致；实测 32 · 26；432 · 361 · 2」）
