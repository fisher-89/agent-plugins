# 测试设计: archi-assets-phase-responsibility

> **输入**: 本目录 `proposal.md`（**20 条 AC** + 「变更范围」四张表 + 「测试文件」影响表）、`design.md`（C1–C10、D-1–D-12、「公共函数 / API」表、「类型定义」表、「数据模型 · 判据档位表」、Q-1…Q-6）、`tasks.md`（§0–§14：§13「承载面收口」已落，§14 为第二轮回退补入的「文档算术与读数核对」）、`specs/` 十份 delta。初版覆盖 AC-1…AC-19；**本版是 2026-12-02 提案回退重发后的对齐版**：补 **AC-20**（承载面收口）、补登提案重发时新增的 7 个测试文件章节（`api/emit/mod_test.rs` / `sdk/mount_test.rs` ★ / `infra/archi/src/report_test.rs` / `infra/checks/src/mutation/mod_test.rs` / `commands/change_flow/mod_test.rs` / `src/lib/ipc.test.ts` / `hooks/use-archi-api-check.test.ts`）与 `archi-knowledge.md` 的独立章节，并把 AC-6 / AC-8 / AC-9 / AC-12 / AC-13 / AC-15 的映射对补到提案的四张表口径。
> **本次重做（2026-12-03，回溯修复）**: 只补 per-file 章节的**场景面缺口**，AC 清单、验收范围表与其余章节不动——① 9 节各补「异常」用例（`sdk/mount_test.rs` / `sdk/preclose_test.rs` / `commands/change_flow/mod_test.rs` / `orchestration/decision_test.rs` / `api/paths_test.rs` / `edit/warnings_test.rs` / `infra/archi/src/report_test.rs` / `api/emit/mod_test.rs` / `hooks/use-archi-drift.test.ts`）；② `steps_test.rs` 与 `change_flow/mod_test.rs` 补「边界」；③ `preclose_test.rs` 承接提案「测试文件」表（`proposal.md:265`）的 **fail-open 三面**（notice / 不改 `TurnDone` 的 `subtype` / 不可阻断收敛）。补入后每个 per-file 章节的 `#### 用例` 均含正向 / 异常 / 边界三类场景。
> **本轮算术核对（2026-12-03，第三轮）**: 与 proposal / design 的第二轮回退重发同源对齐，判据面与用例面零变化——步数合计 **32**（requirement 表逐相位 `[4,2,4,2,4,3,2,1,1,9]`，31 → 32 只由 dev-design +1 步）/ **26**（test-only 表逐相位 `[4,2,4,2,3,2,9]`，25 → 26 只由 code-analyze +1 步），两串数与 `phase_table_test.rs` 的 `REQUIREMENT_STEP_COUNTS` / `TEST_ONLY_STEP_COUNTS` 实测一致；工作树读数 **432 可扫 / 361 排除 / 2 真无主**（432 − 2 = 430 份被元素认领）。原文的「31 → 33 / 合计 33」是按「两相位都记在 requirement 表」误算的陈旧值，本文各处的「33」只余 `schemaMissing` 读数的判据面语义（AC-5 / 与 explore 的偏离五），与步数无关。
> **范围**: 只设计单元测试范围与公共 API 签名；不写测试命令细节。`cargo fmt` / `cargo clippy` / `bindings:export` / `archi_generate` 重跑 / `git status` / corpus golden 的机械重写由桌面端执行，本相位不复制命令串。
> **性质**: 本变更的**契约面零 delta**（`design.md` 明记「字段面（`gate` / `api` / `apis`）零改动，模型与接口定义零字节变化」）。因此被测面全部是**实现面**：档位派生函数、元素事实单点、两段求值序、归属面放开、模式轴撤线、四处挂载、两句处置提示、前端取数面；另加 **AC-20 的承载面**（三处工具描述与知识骨架的工具行——断言对象是散文，落 `mount_test.rs` / `archi_knowledge_test.rs`）。
> **测试框架与测区（实测）**: `packages/desktop` 为 Tauri 2 + React 19。后端是 Rust 2021 workspace，运行器 `cargo nextest run --workspace`（rustc 内建 harness），无外部断言库——断言一律 `assert!` / `assert_eq!` / `assert_ne!` 带中文失败消息，异步用例 `#[tokio::test]`；crate 内测试是**同目录 sidecar `<源文件主干>_test.rs`**，经父模块 `#[cfg(test)] mod <名>_test;` 挂载（如 `drift/mod.rs` 尾部的 `mod mod_test;`）；跨 crate 语料是 `crates/core/archi/tests/{vocabulary_test,golden_test,perf}.rs`。前端是 vite-plus（`vp test`，`vite-plus/test` 提供 `describe` / `expect` / `it` / `vi`），sidecar 命名 `<源文件主干>.test.ts(x)`，组件断言用 `@testing-library/react`，进程边界用 `vi.mock('@tauri-apps/api/core')`。
> **夹具惯例（复用、零新造）**: Rust 侧临时根用各测试文件既有的 `TempDir`（`drift/mod_test` / `scan/mod_test` / `api/check_test` / `api/mod_test` / `edit/*_test` 各有 std 自建实现，本 crate 零 dev-dependency）；模型 TOML 与源文件真实落盘；源码自证用 `include_str!("<源文件>")`；runner 侧沿 `runner_test` 既有报告夹具与 `RecordingArchiCheck` 型捕获替身；前端沿 `drift-marks.test.ts` 的内联报告夹具与 `use-archi-drift.test.ts` 的 `invokeMock`。
> **`#### 待测功能` 取值口径**: ① **契约面下限**——`archi_module` 返回的接口面逐 op / 逐具名类型必须在本模块的某一节里成条目并有用例；② 其余条目只取 `design.md`「公共函数 / API」表「所在文件」为该源文件的行，以及「类型定义」表与组件正文 C1–C10 钉死的行为；**不 grep 源码导出声明、不虚构条目**。两表皆无的源文件只留章节框架 + HTML 注释，其 `#### 用例` 表只锚 `design.md`「修改文件」表与 AC 已登记的机械传导。
> **左侧为什么是模块根（三处）**: `Backend.Core.Archi`（`api = declared`，`packages/desktop/src-tauri/crates/core/archi/`，接口定义 `Backend/Core/Archi.schema.json` 在盘 1819 B，恰两个纯标量 op `is_identifier` / `is_fqn`、零具名类型）、`Backend.Infra.ArchiRuntime`（`api = declared`，`packages/desktop/src-tauri/crates/infra/archi/`，接口定义在盘 1909 B，op `file_stem` + 具名类型 `LocalArchiCheck`）、`Desktop.Views.Architecture`（`api = declared`，`packages/desktop/src/views/architecture/`，接口面**留白**：schema 在盘但零 op / 零类型 ⇒ 按 C5 口径退回 `design.md` 公共 API 子表，左侧仍是模块根）。其余模块 `api = none`（`Backend.Core.Orchestration` / `Backend.Core.Workflow` / `Backend.Infra.AgentRuntime` / `Backend.Shell`）⇒ 左侧降级写源文件路径。契约面 op 的落点：`is_identifier` / `is_fqn` 在 `api/mod_test.rs` 一节覆盖并以 `crates/core/archi` 根断言可达；`file_stem` + `LocalArchiCheck` 在 `runner_test.rs` 一节覆盖。
> **契约资产核对（过程 4f）**: `proposal.md`「契约资产（本相位落地）」三份模块文档**均在盘并已定稿**——`Backend/Core/Archi.md`（18333 B，含「判据面」四原则 / 元素事实 / `version 4` 段）、`Backend/Infra/ArchiRuntime.md`（5934 B，含四处挂载 / 全仓 / 零 vcs 段）、`Desktop/Views/Architecture.md`（14960 B，含 `errors[] ∪ warnings[]` 两段取数段）；13 份 `<叶段>.schema.json` 与六个 `NN-*.toml` **零改动**（契约资产不需要新落盘）。2026-12-03 复核（第三轮）实测：三份 md 为 18333 B / 5934 B / 14960 B，`Backend/Core/Archi.schema.json` 1819 B / `Backend/Infra/ArchiRuntime.schema.json` 1909 B / `Desktop/Views/Architecture.schema.json` 436 B 均未变动。⇒ **无缺失契约资产**，`## 不可测试项` 不记该项。
> **承载面两半（AC-20）**: 本变更的「承载面」是**散文断言面**（不参与编译与判定，删漏不会红，R-13）：`sdk/mount.rs` 三处工具描述 + `archi-knowledge.md` 的工具行。断言对象是 prose，故两处各配描述断言（`mount_test.rs` / `archi_knowledge_test.rs`）并在 `## 单元测试` 里各占独立章节；`archi-knowledge.md` 与 `archi_knowledge.rs` 分列两节（前者是 `include_str!` 的正文与体量锚对象，后者是装配函数与 doc 面）。
> **验收范围表形态**: 3 列 `AC ID | 验收条件 | 被测文件或模块`（模板固定，MUST NOT 加列）。原「覆盖方式」列降为表下注记，实质判据落各 per-file 章节的 `#### 用例` 表。「被测文件或模块」列写「源文件 -> 测试文件」映射对（全路径相对项目根）；`crates/core/archi/**` 与 `crates/infra/archi/**` 的映射对在 `## 单元测试` 里以模块根作标题左侧（见上条）。

## 验收范围

<!-- 逐条映射 proposal.md「验收标准」的 20 条 AC（AC-1…AC-20）。第三列 = 「源文件 -> 测试文件」映射对（可多值，全路径相对项目根）；
     无单元测试面的纯静态 / 逐字节 diff / 文档面 / 工作区读数 AC 落「—（见不可测试项 N）」。 -->

| AC ID | 验收条件 | 被测文件或模块 |
|-------|---------|----------------|
| AC-1 | **四原则派生（判据面唯一语义锚）**：同一判据在「元素有代码 / 无代码」两模型上分别得 Err / Warn；语料按判据族单点归属——契约侧两条（`apiMissing` / `apiSignatureMismatch`）在 `api/check_test.rs`，漂移侧两条（`unfulfilledDeclaration` / `unusedDeclaration`）在 `drift/mod_test.rs`，档位表逐值对拍在 `drift/report_test.rs`，三处互不重复；`gate` 从 `off` 改 `strict` 后读数逐字相同（零档位开关的反证） | `packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs -> packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/check.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/edit/warnings.rs -> packages/desktop/src-tauri/crates/core/archi/src/edit/warnings_test.rs` |
| AC-2 | **元素事实的判据面**：`element_has_code` 四正两反（目录型根有文件 / 单文件根 / 空目录 / `path` 空 / 预声明 `entry` 未落盘 / 目录型根四候选全不落盘）；源码锚：该函数零 `entry_state` 调用、零 `cargo` / 进程调用 | `packages/desktop/src-tauri/crates/core/archi/src/drift/fact.rs -> packages/desktop/src-tauri/crates/core/archi/src/drift/fact_test.rs` |
| AC-3 | **归属面放开（前置机制）**：全量检查后 `scan.matched` 非空（本仓 432 可扫 / 361 份命中排除规则且逐条账目不变 / 430 份被元素认领，残余 2 份真无主）、`unmatchedFiles` 只剩真无主；`gate = off` 元素的文件不再落 `unmatchedFiles`；`scan.excluded` 条目级账目逐条不变 | `packages/desktop/src-tauri/crates/core/archi/src/scan/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/scan/mod_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/scan/owner.rs -> packages/desktop/src-tauri/crates/core/archi/src/scan/owner_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs`；工作区 ② 读数留痕见不可测试项 7 |
| AC-4 | **①/①ᵃ 三档与三种降级**：声明零 import 的边且 `from` 有代码且有其他跨元素 import 事实 ⇒ `errors[]` 一条、`status = errors`、`passed = false`；三降级各一夹具（`path` 无源文件 ⇒「未激活」/ 引用方命中 `scan.unresolved` ⇒「不可判」/ 引入方零跨元素 import 事实 ⇒「依赖事实取不到」），`message` 逐条点名成因；**语料单点落 `drift/mod_test.rs`** | `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/drift/fact.rs -> packages/desktop/src-tauri/crates/core/archi/src/drift/fact_test.rs`、`packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs`（corpus 逐 case 与 undeclared-three-gates 重写：errors[] / warnings[] 两桶落位） |
| AC-5 | **`schemaMissing` 进场**：`api = declared` ∧ schema 不在盘 ⇒ 一条 `schemaMissing`（`warn`、`category = schema`），**与 md 是否在盘无关**（「md 在盘、schema 缺」是隔离该判据的夹具形态）；补空 schema（`$defs {}` + `properties {}`）⇒ 该条消失且零新增；`api = none` 元素零该条 | `packages/desktop/src-tauri/crates/core/archi/src/api/check.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs` |
| AC-6 | **观察项退役**：报告 JSON 零 `observations` 键、`version = 4`；`ArchiDriftKind::ALL` 长度 7 且前五值逐字与序不变；`ArchiObservationKind` 在 crate / bindings / 前端三处零命中 | `packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs -> packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/dto.rs -> packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/lib.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs`（再导出面零命中）、`packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs`、`packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs`（version 4 / 报告侧零 `observations` 键 / 期望列按 `kind` 合并取数 / 报告面键集）、`packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view_test.rs`、`packages/desktop/src/views/architecture/lib/drift-marks.ts -> packages/desktop/src/views/architecture/lib/drift-marks.test.ts`、`packages/desktop/src/lib/ipc.ts -> packages/desktop/src/lib/ipc.test.ts`（生成绑定面：`ArchiObservationKind` 类型零定义） |
| AC-7 | **`status` / `passed` 单条推导**：`status == errors ⟺ passed == false` 恒成立（四类夹具各一）；`docMissing` / `schemaMissing` 只抬到 `warnings`、MUST NOT 打假 `passed`；`skipped` / `noChanges` 语义逐字不变 | `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/drift/report.rs -> packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs`、`packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs`（金样逐 case 的 status / passed 对拍） |
| AC-8 | **四处挂载与零新步词**：`ArchiCheck` 恰五处表项 / 四个相位（`initialize` / `dev-design` / `code-analyze` / `implement`）；步数合计 32（requirement 逐相位 `[4,2,4,2,4,3,2,1,1,9]`）/ 26（test-only 逐相位 `[4,2,4,2,3,2,9]`）；`StepNode` / `RunStepKind` / `ChangeStepKind` 仍 23 值且 `as_str` 逐字不变 | `packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table.rs -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`、`packages/desktop/src-tauri/crates/core/orchestration/src/walker.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/walker_test.rs`、`packages/desktop/src-tauri/src/commands/change_flow/mod.rs -> packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs`（真件全链：`initialize` 四节点含 `archi_check`） |
| AC-9 | **零 vcs 取数**：`ArchiCheck` 步的 `change_edit_set` 调用数 = 0（四处挂载全数）；`ArchiCheckMode` 在 crate / port / report / bindings 四层零命中；报告 `mode` / `base` / `changedFiles` 三键离场后前端零引用 | `packages/desktop/src-tauri/crates/core/orchestration/src/port.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/port_test.rs`、`packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/steps_test.rs`、`packages/desktop/src-tauri/crates/core/orchestration/src/walker.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/walker_test.rs`、`packages/desktop/src-tauri/crates/infra/archi/src/runner.rs -> packages/desktop/src-tauri/crates/infra/archi/src/runner_test.rs`、`packages/desktop/src-tauri/src/commands/archi/mod.rs -> packages/desktop/src-tauri/src/commands/archi/mod_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/relation.rs -> packages/desktop/src-tauri/crates/core/archi/src/relation_test.rs`、`packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs`、`packages/desktop/src-tauri/crates/infra/agent/src/sdk/preclose.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/preclose_test.rs`、`packages/desktop/src-tauri/crates/infra/archi/ -> packages/desktop/src-tauri/crates/infra/archi/src/report_test.rs`（报告体 / 落盘文本 `version = 4`、零 `mode` / `base`）、`packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod.rs -> packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod_test.rs`（`ArchiCheckMode` 离场后的组合根不触缝）、`packages/desktop/src-tauri/src/commands/change_flow/mod.rs -> packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs`（真件全链：报告零 `mode` / `base` / `scan.changedFiles`）、`packages/desktop/src/lib/ipc.ts -> packages/desktop/src/lib/ipc.test.ts`（12 根级键、零 `mode`）；`packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`（crate 头注释改准）见不可测试项 4 |
| AC-10 | **全仓一次检查的成本与幂等**：同一 root 连跑两次，报告除 `timestamp` 外逐字段相同；release 下全量扫描 p95 ≤ 3 s（本仓 432 可扫文件；`tests/perf.rs` 夹具为 1000 文件 / 300 元素） | `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs`、`packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/tests/perf.rs`；release p95 测点见不可测试项 6 |
| AC-11 | **写权分工（软挡）**：`proposal-planner.md` 含「拓扑 + 登记预测 + 文档初稿」+ 两条禁令 + 契约资产清单责任；`dev-design-planner.md` / `code-analyze-planner.md` 含「登记定稿 + 接口定义 + 模块文档 + 生成物」与「MUST NOT 改拓扑（回 proposal）」；`code-analyze` 另含执行前提；三份 md 零字段形态长表、零路径模板；其余 11 份 md 字节零变化 | `packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`、`packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs`、`packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs` |
| AC-12 | **矩阵与知识骨架**：`(proposal, executor)` = 六名（零 `archi_api` / 零 `archi_generate`）；写工具 ⇔ `model_write_lock` 对拍集仍恰 `{archi_element, archi_relation}`；骨架含「拓扑 / 登记」分层与「该值能否从代码或磁盘事实读出」判据、设计顺序三段跨相位表述，体量锚按重测值冻结 | `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs -> packages/desktop/src-tauri/crates/infra/agent/src/compose_test.rs`、`packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge.rs -> packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs`、`packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md -> packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs` |
| AC-13 | **前端与绑定**：`drift-marks.ts` 的 `unfulfilled` 读 `errors[] ∪ warnings[]` 两段 + `suppressed[]` 三段（`observations` 零命中、MUST NOT 区分三条降级档）；仅 `warnings[]` 命中 ⇒ 该边仍灰虚线；契约面板零 `enabled` 分支；`bindings:export` 幂等、差异恰六项类目（第 6 项 = 第 5 项的同一模式轴投影，见 design Q-1 / tasks §10） | `packages/desktop/src/views/architecture/lib/drift-marks.ts -> packages/desktop/src/views/architecture/lib/drift-marks.test.ts`、`packages/desktop/src/views/architecture/hooks/use-archi-drift.ts -> packages/desktop/src/views/architecture/hooks/use-archi-drift.test.ts`、`packages/desktop/src/views/architecture/components/architecture-panel.tsx -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx`、`packages/desktop/src/views/architecture/components/dashboard/contract-panel.tsx -> packages/desktop/src/views/architecture/components/dashboard/contract-panel.test.tsx`、`packages/desktop/src/views/architecture/hooks/use-archi-api-check.ts -> packages/desktop/src/views/architecture/hooks/use-archi-api-check.test.ts`、`packages/desktop/src/lib/ipc.ts -> packages/desktop/src/lib/ipc.test.ts`（绑定 DTO 类型面与 `archiApiCheck` 四键）、`packages/desktop/src-tauri/src/bindings/mod.rs -> packages/desktop/src-tauri/src/bindings/mod_test.rs` |
| AC-14 | **存量债留痕与门禁可绿**：一次全量检查的逐 `kind` 读数写进 change `reports/`（MUST NOT 写进 crate 语料、MUST NOT 断言为 0）；① 的 `error` 档为 0（50 条后端 Cargo 派生边按第三降级落 Warn，`message` 逐条点名「依赖事实取不到」）；收口 `status = warnings` / `passed = true` | `packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs`（降级语料）；工作区读数与收口见不可测试项 7 |
| AC-15 | **零数据与零契约漂移**：六个 `NN-*.toml` 与 13 份 `.schema.json` 逐字节不变；`archi_generate` 重跑后 `.i.*` / `INDEX.toml` 逐字节不变；`archi_api` 的 `check` 三轴为零 | `packages/desktop/src-tauri/crates/core/archi/src/api/paths.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs`、`packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs`（渲染与装载零漂移）、`packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/mod_test.rs`（渲染规则零改动，仅词汇断言随动）；逐字节 diff 与 CLI 三轴见不可测试项 8 |
| AC-16 | **改动集与版本**：`git status --porcelain` ⊆ 本提案「变更范围」所列文件（另加本 change 目录）；`package.json` +1 patch、`src-tauri/Cargo.toml` 逐字不变；`openspec/specs/**` 基线零改动 | —（`packages/desktop/package.json` / `packages/desktop/src/types/generated/**` / `.dev-team/architecture/config.json` 的静态门，见不可测试项 1 / 2 / 3 / 9 / 11） |
| AC-17 | **spec delta 形态**：`specs/` 恰 10 个能力目录；每条 `### Requirement` 带 SHALL / MUST 且至少一个 `#### Scenario:`；纯机械随动注册在 `## Module Contract` 增量表 | —（规格文本机械校验，见不可测试项 10） |
| AC-18 | **两句处置提示的取舍**：`compose_text` 末行由**同一常量 `FIX_HINT` 的两段可选句**构成——① `errors[]` 同时含「缺边」与 `apiMissing` ⇒ 两句各一次；② 只含一类 ⇒ 只出对应一句（另一句零命中）；③ 仅 P1 结构错 ⇒ 两句皆不出现；单源锚（一个常量、两句字面量各恰一次）；既有有界性逐字保留 | `packages/desktop/src-tauri/crates/infra/archi/src/runner.rs -> packages/desktop/src-tauri/crates/infra/archi/src/runner_test.rs`、`packages/desktop/src-tauri/crates/core/orchestration/src/walker.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/walker_test.rs`（只断言透传） |
| AC-19 | **决策 prompt 两行对照**：`decision_prompt` 输出恒含两行静态对照（拓扑类 ⇒ `proposal`；登记类 ⇒ `dev-design` / `code-analyze`）；任一 `DecisionInput`（三个 phase 各取一次）下恒在场、不依赖候选报告或失败清单内容；`DecisionInput` 字段面零增删；`allowed_backtrack_phases` 逐相位集合逐字相同 | `packages/desktop/src-tauri/crates/core/orchestration/src/prompt.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/prompt_test.rs`、`packages/desktop/src-tauri/crates/core/orchestration/src/decision.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/decision_test.rs` |
| AC-20 | **承载面收口（工具描述 + 知识骨架的「两格例外」）**：① `mount.rs` 三处描述与判据面同向——`archi_api` 零 `enabled` / 零「不等于零问题」、冷启动由 `schemaMissing`（warn 不阻断）表达；`archi_drift` 零「`gate` 全 off 时 `unmatchedFiles`」句，改为「归属面覆盖全部 `path` 非空元素 + 非空即逐条修、warn 不阻断」；`archi_scaffold` 的 `bootstrap` 指路限定到已下发 `archi_api` 的会话——三处 `mount_test.rs` 断言同批换面；② 骨架工具行按可用面分层（读四件 + 写两件 + 两格例外 + 自我定位句，零「读五件」并列、零相位名 / 步名 / 零 `enabled` / 零 `observations`）；③ 承载面 diff 只出现在五处 | `packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount_test.rs`、`packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md -> packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs`、`packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge.rs -> packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs`；②的全仓 grep 门与③的 diff 面见不可测试项 14 |

> **覆盖方式归处**（表下注记；实质判据一律在各 `#### 用例` 表，不在本表复述第二次）：
> - **AC-1** → `report_test.rs` 的 `severity()` / `drift_severity()` 逐值对拍（11 × 2 与 7 × 2 两表）+ `gate` 零参与源码锚；`check_test.rs` 的 P3 契约两项两档；`mod_test.rs` 的 ①/①ᵃ 三档；`warnings_test.rs` 的写面档位同源（`severity(kind, true)`）。
> - **AC-2 / AC-4** → `fact_test.rs` 四正两反 + 三查询 + 源码锚；`mod_test.rs` 的三降级夹具（单点，`check_test.rs` MUST NOT 重复）；`golden_test.rs` 的 corpus 逐 case 与 `undeclared-three-gates` 重写（`errors[]` / `warnings[]` 两桶落位）。
> - **AC-3** → `scan/mod_test.rs` 的 `matched` 全量 / `unmatched` 收窄 / `excluded` 零改；`owner_test.rs` 的 `Owner` 去 `gate`。
> - **AC-5 / AC-7** → `check_test.rs` 的资产段并列 + `schemaMissing` 正反例；`mod_test.rs` 的 `derive_status` 单链与 `passed` 三合取；`golden_test.rs` 的金样 `status` / `passed` 逐 case 对拍与报告面键集。
> - **AC-6** → `report_test.rs` 的七值 / 零 `observations` / `version 4`；`vocabulary_test.rs` 的词汇长度；`golden_test.rs` 的 `version = 4` 与报告侧零 `observations` 键（登记面三字段离场、`mode` 改 `variant`，`observations` 期望列保留并按 `kind` 合并取数）；`archi_drift_view_test.rs` 的 summary 键集；`drift-marks.test.ts` 的取数面；`ipc.test.ts` 的生成绑定面零 `ArchiObservationKind`。
> - **AC-8 / AC-9** → `phase_table_test.rs` 的两相位四步序与步数；`port_test.rs` / `steps_test.rs` / `walker_test.rs` 的零 `mode` 与零 vcs；`runner_test.rs` 的三参；`mod_test.rs`（commands）的去参；`report_test.rs`（infra/archi）的落盘体 `version = 4`；`mutation/mod_test.rs` 的三参假件；`change_flow/mod_test.rs` 的真件全链报告体；`ipc.test.ts` 的 12 根级键。
> - **AC-10** → `mod_test.rs` 的两次跑幂等；`perf.rs` 的规模量级。
> - **AC-11 / AC-12** → 三份 md 的 `phase_table_test.rs` 断言面；`compose_test.rs` 的六名矩阵与对拍集；`archi_knowledge_test.rs` 的五段与体量锚（对象分两节：`archi_knowledge.rs` 的装配与 doc 面、`archi-knowledge.md` 的正文与工具行分层）。
> - **AC-13** → 五份前端测试 + `bindings/mod_test.rs` 的键集与清单 + `ipc.test.ts` 的 DTO 类型面。
> - **AC-15** → `api/paths_test.rs` / `api/mod_test.rs` / `api/emit/mod_test.rs` 的零漂移与词汇随动。
> - **AC-18 / AC-19** → `runner_test.rs` 的三取样与单源锚；`prompt_test.rs` 的恒在场 / 字段面 / 白名单；`walker_test.rs` 只断言 `fix_prompt` 逐字透传。
> - **AC-20** → `mount_test.rs` 的三处描述断言换面（`archi_api` 冷启动句 / `archi_drift` 归属与读数句 / `archi_scaffold` 的 `bootstrap` 限定）+ 参数面零变化；`archi_knowledge_test.rs` 的工具行可用面分层（读四件 + 两格例外）与体量锚重冻；全仓 grep 门与 diff 面见不可测试项 14。

---

## 单元测试

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/drift/report_test.rs

本变更加的是「档位从三值常量表变成 `principle × 元素事实` 的函数」，报告词汇同时收缩（观察项退役、`Off` 档退役、`ArchiApiFinding` 多一个进程内字段）。本文件是**档位表与词汇面的唯一语料家**。

#### 待测功能

- severity(): 契约判据档位的唯一来源——`ArchiApiFindingKind` 十一值 × 元素事实两值
- drift_severity(): 漂移判据档位的唯一来源——`ArchiDriftKind` 七值 × 元素事实两值（同一 `tier` 规则、另一张类别映射）
- ApiFindingSeverity::ALL() / as_str() / Default: 词汇由三值收为二值（`Off` 退役，缺省 `Warn`）
- has_error_tier(): 判据体改读 `finding.tier`（不再读 `kind`）
- Report::passed(): 三合取形状不变（`errors` 空 ∧ `structural_errors` 空 ∧ 零 `error` 档 `apiFindings`）
- ArchiDriftKind::ALL(): 七值，前五值逐字与序不变、两新值末位追加
- ArchiApiFindingKind::ALL(): 十一值，`SchemaMissing` 末位追加
- ArchiApiFinding: 六线面字段零变化 + `#[serde(skip)] tier` 不落线

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| severity(): P1 五值 | 正向 | `apiShadowing` / `apiRefMissing` / `apiNestedCrossCrate` / `apiConstructorDeclared` / `apiUnexpected` × `element_has_code ∈ {true,false}` ⇒ 十字全 `error`（表驱动，逐值断言 `as_str() == "error"`） | 新增 |
| severity(): P2 与判不了 | 正向 | `apiUndeclared` × 两事实 ⇒ 恒 `warn`；`apiEntryMissing` × 两事实 ⇒ 恒 `warn`（元素事实零影响） | 修改 |
| severity(): P3 两值随事实 | 边界 | `apiMissing` / `apiSignatureMismatch`：`true ⇒ error`、`false ⇒ warn`；两值同档（同一 `Principle`） | 新增 |
| severity(): P4 两值 | 边界 | `docMissing` / `schemaMissing` × 两事实 ⇒ 恒 `warn`（`schemaMissing` 是新值，落 P4 而非 P3） | 新增 |
| severity(): 全覆盖与单点 | 异常 | `ArchiApiFindingKind::ALL` 逐值都进入显式臂（无 `_ =>` 兜底到达路径：源码锚 `fn severity(` 体内 `ArchiApiFindingKind::ALL` 覆盖与 `_` 臂的可达性由「新值必须显式决定」注释 + 逐值对拍保证）；`include_str!("report.rs")` 内 `fn tier(` 定义恰 1 处、`severity` / `drift_severity` 各恰 1 处调用；两函数体零 `gate` 字样 | 新增 |
| drift_severity(): P2 三值 | 正向 | `undeclaredDependency` / `undeclaredApi` / `ambiguousOwner` × 两事实 ⇒ 恒 `warn` | 新增 |
| drift_severity(): P3 两值随事实 | 边界 | `unfulfilledDeclaration` / `unusedDeclaration`：`true ⇒ error`、`false ⇒ warn` | 新增 |
| drift_severity(): P4 与判不了 | 边界 | `pathNotFound` × 两事实 ⇒ 恒 `warn`；`noPath` × 两事实 ⇒ 恒 `warn`（声明不完整不是「声明有实现无」） | 新增 |
| ApiFindingSeverity 二值 | 边界 | `ALL.len() == 2`；`ALL` 逐值 `as_str()` 两两不等且恰为 `warn` / `error`；`include_str!("report.rs")` 内 `ApiFindingSeverity::Off` 零命中；非法线格式词反序列化 `Err`；`Default::default() == Warn` 且 `as_str() == "warn"` | 修改 |
| has_error_tier(): 读字段不读 kind | 异常 | 夹具 `kind = ApiMissing` 但 `tier = Warn` ⇒ `false`；`kind = DocMissing` 但 `tier = Error` ⇒ `true`；空切片 ⇒ `false`；全 `warn` ⇒ `false`（反证「按 kind 重算」会误判） | 修改 |
| passed(): 三合取四夹具 | 组合 | ① `errors` 一条 ⇒ `false`；② `structural_errors` 一条 ⇒ `false`；③ `apiFindings` 含 `error` 档 ⇒ `false`；④ 三者皆空（`warnings` / `apiFindings` 全 warn）⇒ `true`；`status` 与 `passed` 的反向也断言（AC-7） | 修改 |
| ArchiDriftKind::ALL() 七值 | 正向 | `len() == 7`；前五值逐字与序 = `UndeclaredDependency` / `PathNotFound` / `AmbiguousOwner` / `NoPath` / `UndeclaredApi`；末两位 = `UnfulfilledDeclaration` / `UnusedDeclaration`；逐值 `as_str()` 为 camelCase 且两两不等；线格式词反序列化往返相等 | 修改 |
| ArchiApiFindingKind::ALL() 十一值 | 正向 | `len() == 11`；前十字逐字与序不变；末位 `SchemaMissing` 且 `as_str() == "schemaMissing"`；逐值往返 | 修改 |
| ArchiApiFinding 线面 | 边界 | `serde_json::to_value` 键集恰 `{kind, category, element, target, message, occurrences}`（**零 `tier` 键**）；反序列化缺 `tier` 的 JSON ⇒ `tier == Warn`（`Default` 兜底，Q-3 的落盘语义）；`tier` 不进 `Serialize` / `Deserialize` 派生面（源码锚：`#[serde(skip)]` **属性行**恰一处，按行首 trim 后匹配，`///` 注释里引用的同字面量不计） | 新增 |
| 报告字段面收缩 | 异常 | `ArchiDriftReport` 序列化后零 `mode` / `base` / `observations` 三键；`ArchiScanReport` 零 `mode` / `changedFiles` 两键；旧 `version 3` 报告含三键反序列化被忽略（既有「未知字段忽略」口径保留，MUST NOT 补默认值） | 修改 |
| 版本与事实投影 | 边界 | `Report.version == 4`（`REPORT_VERSION` 常量在 `report.rs` 且 `pub(crate)`）；`ArchiDriftEntry.gate` 与 `ArchiDriftModel.by_gate` 仍在键集中（事实投影、零定级语义，`byGate` 三计数字段逐字不变） | 修改 |
| 既有语料边界保留 | 边界 | 「超大与超长面」「行号边界往返」「计数边界往返」「occurrence 复用形状」「空报告确定性与契约面」五组既有断言逐字保留（本变更不动 occurrences / 计数 / 诊断类型） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：报告 / 条目 / 判据全由结构体字面量与 `serde_json::json!` 直接构造；档位表是纯函数（枚举 + `bool`），零 IO | 全部用例 |
| 源码文本 | 真实文件文本 `include_str!("report.rs")`（同 crate 同目录），零替身 | 档位单点 / `Off` 零残留 / `serde(skip)` 三处源码锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/drift/mod_test.rs

①/①ᵃ 从「观察项」升为漂移条目是本变更的语义核心，也是**判据族语料的唯一家**（`api/check_test.rs` MUST NOT 重复）。同时承载装配序（`ElementFacts` 唯一构建点、`api::findings` 传 `facts`）与 `derive_status` 单链。

#### 待测功能

- check(): 装配序 = 模型 → 配置 → path → 扫描 → `ElementFacts::build` → ②/②ᵃ/④（恒 `warnings`）→ ① 家族（三档 + 三降级）→ `api::findings` → `derive_status`
- CheckInput: 三字段 `{ root, change, cancel }`（删 `mode` / `changed`）
- derive_status(): 单条推导，吃**全量** `api_findings`
- ElementFacts 的构建与使用: 唯一构建点 + 传参给 `crate::api::findings`（源码锚）
- ② / ②ᵃ / ④ 的恒 `warnings`（删 `off` 短路与 `strict` 分档）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| check(): ① 的 `error` 档 | 正向 | 模型声明 `A → B`、`A` 的 `path` 下有源文件（含至少一条到 `C` 的跨元素 import）、无到 `B` 的 import ⇒ `errors[]` 恰一条 `unfulfilledDeclaration`、`status = errors`、`passed = false` | 新增 |
| check(): 降级一「未激活」 | 异常 | 同一声明但 `A` 的 `path` 下无源文件 ⇒ `warnings[]` 一条、`message` 含「未激活」与元素对；`errors[]` 零该条 | 新增 |
| check(): 降级二「不可判」 | 异常 | 引用方源文件命中 `scan.unresolved`（如 Rust 解析器无法归属的 use）⇒ `warnings[]` 一条、`message` 点名 `unresolved` 的 `file` 与 `message`；同一夹具去掉 `unresolved` ⇒ 落 `errors[]`（两跑对照） | 新增 |
| check(): 降级三「依赖事实取不到」 | 异常 | `A` 有源文件但本次扫描零跨元素 import 事实（后端 Cargo 派生边形态）⇒ `warnings[]` 一条、`message` 含「依赖事实取不到」；`from` 加一条无关跨元素 import ⇒ 同一声明转 `errors[]` | 新增 |
| check(): ①ᵃ 同族同构 | 边界 | 关系写 `apis`、扫描事实里 `declared ∖ used` 非空 ⇒ 同三档（有代码 + 有 import 事实 ⇒ `errors[]`；无代码 / 零事实 ⇒ `warnings[]`）；`apis` 为空的关系零该条（既有语义） | 新增 |
| derive_status(): 单链五臂 | 组合 | 表驱动：结构错 ⇒ `errors`；`errors[]` 非空 ⇒ `errors`；`apiFindings` 含 `error` 档 ⇒ `errors`；`scannedFiles == 0` 且前三空 ⇒ `noChanges`；`warnings[]` 非空或 `apiFindings` 全 warn ⇒ `warnings`；全空 ⇒ `clean`；序固定 `skipped → errors → noChanges → warnings → clean` | 修改 |
| derive_status(): `status` ⇔ `passed` | 边界 | 四类夹具（结构错 / `errors[]` / `error` 档判据 / 全 warn）各断言 `status == errors ⟺ passed == false`；P4 两条（`docMissing` / `schemaMissing`）只抬 `warnings`、`passed` 仍 `true` | 新增 |
| check(): P2 / P4 恒 `warnings` | 正向 | `undeclaredDependency` / `undeclaredApi` / `pathNotFound` 三类条目一律落 `warnings[]`（`gate = strict` 与 `off` 两跑读数逐字相同——AC-1 的反证形态）；`message` 去掉 `gate=` 定级措辞 | 修改 |
| check(): `gate` 零定级语义 | 组合 | 同一模型只把某元素 `gate` 从 `off` 改 `strict`：`errors` / `warnings` / `apiFindings` / `status` / `passed` 逐字相同（唯一差异是 `model.byGate` 与条目 `gate` 投影） | 新增 |
| check(): 归属面放开后的读数 | 组合 | `gate = off` 元素覆盖的文件进 `scan.matched[]`、不进 `unmatchedFiles[]`；② 的读数由 import 事实产出（零 import 即零条目）——链路 `check → scan → ElementFacts` | 修改 |
| check(): 幂等 | 边界 | 同一 root 连跑两次，两次报告除 `timestamp` 外逐字段相等（AC-10 的可执行面） | 新增 |
| check(): `CheckInput` 三字段 | 边界 | 构造 `CheckInput { root, change: Some("…"), cancel }` 即编译通过（零 `mode` / 零 `changed`）；`change = None`（命令面）与 `Some(name)`（门禁面）两形态的 `report.change` 逐字对应 | 修改 |
| check(): 装配单点源码锚 | 异常 | `include_str!("mod.rs")`：`ElementFacts::build(` 恰 1 处调用、`crate::api::findings(` 恰 1 处且实参含 `&facts`、`gating_findings` 零命中、`ArchiObservation` / `ArchiDriftMode` 零命中、`derive_status(` 恰 1 处调用且第五实参为全量 `api_findings` | 新增 |
| check(): skipped / 无模型分支 | 保留 | 无模型 / 模型目录空 ⇒ `skipped` 报告（`version 4`、零条目、零 `matched`）；空模型与单元素模型 ⇒ `clean`；`noChanges` 判据（无源文件）逐字不变 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（数据文件为真实进程边界） | 真实 `TempDir`：模型 `graph/model/*.toml` + 两族元素源文件 + 架构域 `config.json` 全部真实落盘并真实读盘；`dto::graph_view` / `scan::scan` / `ElementFacts` / `api::findings` 真实组合，不替身任一环 | 全部用例 |
| 取消信号 | 真实 `foundation::cancel::CancelFlag`（置位 / 未置位两形态），不替身 | 取消与幂等用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/drift/fact_test.rs

新增文件（`drift/fact.rs`）的唯一测试家：元素事实是 P3 两档的**第二入参**，单点两条（`element_has_code` 与批量 `ElementFacts::build`）必须等价。

#### 待测功能

- element_has_code(): 「`path` 下存在至少一个源文件」的单元素判据（零 `entry` 读、零编译）
- ElementFacts::build(): 一次遍历 + 一次归属索引的批量形态（`with_code` + `unresolved` 两 FQN 集合）
- ElementFacts::has_code(): P3 两档的入参
- ElementFacts::unresolved(): 「不可判」降级的入参
- ElementFacts::unresolved_notes(): 降级文案的成因来源（`file：message`，去重后按字典序）
- has_import_facts(): ①/①ᵃ 第三降级的机械判据（引入方视角，零启发式）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| element_has_code(): 目录型根有文件 | 正向 | `path = ["src/mod/"]` 且目录下有一条 `.rs` ⇒ `true`；仅有 `.tsx` 的目录同样 `true`（五扩展名白名单共享 `scan::is_source_file`） | 新增 |
| element_has_code(): 单文件根 | 正向 | `path` 首条是源文件（`.rs` / `.tsx`）且在盘 ⇒ `true`（文件型根取根自身） | 新增 |
| element_has_code(): 空目录与 `path` 空 | 边界 | 目录存在但零源文件（仅 `.md` / `.json`）⇒ `false`；`path = []` ⇒ `false`（零遍历、零 panic） | 新增 |
| element_has_code(): 预声明 `entry` 未落盘 | 异常 | 元素声明合法 `entry`（落在 `path` 内）而文件不在盘 ⇒ `false`（**不读 `entry`**：生成面 `Resolved` 与检查面「无代码」并存是本判据的关键反例） | 新增 |
| element_has_code(): 目录型根四候选全不落盘 | 边界 | 目录型根 + 未声明 `entry` + `src/lib.rs` / `mod.rs` / `index.ts` / `index.tsx` 全不在盘 ⇒ `false`（不为目录型根造语言 / 位置启发式） | 新增 |
| ElementFacts::build(): 两集合口径 | 正向 | 三元素（有代码 / 无代码 / 空 `path`）+ 一条 `unresolved` 记录 ⇒ `has_code` 命中恰第一个、`unresolved` 命中 `unresolved.file` 归属的元素；未归属的 `unresolved.file` 不进集合 | 新增 |
| ElementFacts::build(): 排除约定不参与 | 边界 | 被 `config.exclude` / 默认排除规则命中的源文件仍使元素 `has_code == true`（`matched[]` 是归属结果、不是代码存在性的权威；`MUST NOT` 用 `matched` 反推） | 新增 |
| ElementFacts::build(): 与单元素形态等价 | 组合 | 同一夹具：`ElementFacts::build(root, &elements, &[]).has_code(fqn)` 与 `element_has_code(root, &element)` 逐元素同值（批量是单点的批量形态） | 新增 |
| ElementFacts::build(): 一次遍历源码锚 | 边界 | `include_str!("fact.rs")`：`walk_source_files(` 恰 1 处、`OwnerIndex::build(` 恰 1 处、零 `entry_state` / 零 `Command::new` / 零 `std::process` / 零 `matched` 读取 | 新增 |
| ElementFacts: 查询边界 | 边界 | `has_code("")` / `unresolved("")` / `unresolved_notes("")` ⇒ `false` / `false` / 空切片；未在册 FQN ⇒ `false` / `false` / 空切片；大小写敏感（`app.auth` ≠ `App.Auth`）；只读语义（两次查询同值） | 新增 |
| unresolved_notes(): 成因清单 | 正向 | 同一元素命中两条 `unresolved`（不同 `file`）⇒ 切片长度 2、逐条为「`file：message`」形态且按字典序；同一 `file` + `message` 重复两次 ⇒ 去重后一条；未归属任何元素的 `unresolved.file` 不进任何切片（消费面的文案拼接由 `check_test.rs` / `mod_test.rs` 的降级用例各自断言） | 新增 |
| has_import_facts(): 引入方视角 | 正向 | `edges` 含 `from = "App.A"` → `to = "App.B"` ⇒ `has_import_facts(edges, "App.A") == true`，且 `has_import_facts(edges, "App.B") == false`（只作为 `to` 出现不算事实） | 新增 |
| has_import_facts(): 退化输入 | 异常 | 空 `edges` ⇒ `false`；`fqn = ""` ⇒ `false`；同 `from` 多条边 ⇒ `true`（首条即返回）；超长 FQN / 含 `\n` 与 emoji 的 FQN ⇒ `false` 且零 panic | 新增 |
| 规模边界 | 边界 | 1000 元素 × 1000 边：`build` 与 `has_import_facts` 正确且不爆时（列表上下界：`[]` / 单元素 / 超大） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`TempDir` 真实落源文件（空文件即足以驱动分支），`scan::walk_source_files` / `scan::owner::OwnerIndex` 真实组合；`unresolved` 记录由结构体字面量构造（被测函数的显式入参） | 全部用例 |
| 源码文本 | `include_str!("fact.rs")` 真实文本，零替身 | 单点与「零 `entry` / 零进程」源码锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/scan/owner_test.rs

`gate = off` 不再排除归属面 ⇒ `Owner` 枚举与 `OwnerEntry` 去档位分量，归属判据（归一 / 三候选并集 / 最长前缀 / 同长不任选）逐字不动。本文件只改**形状与调用面**，不改判据。

#### 待测功能

- Owner::Element: 去 `gate` 分量（`{ fqn: String }`）
- OwnerIndex::build(): 条目降为二元组（`fqn` + 前缀 + 文件型主干），仍只收 `path` 非空元素
- OwnerIndex::owner_of(): 三候选并集（整组剥离 ∪ 替换扩展名 ∪ 主干对齐）→ 最长前缀 → 同长 `Ambiguous`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| Owner::Element 形状 | 正向 | 唯一最长前缀命中 ⇒ `Owner::Element { fqn }`（解构只取 `fqn` 即编译期判据：零 `gate` 字段）；`gate = off` 与 `strict` 两元素同夹具下归属结果逐字相同 | 修改 |
| owner_of(): 同长多命中 | 异常 | 两元素 `path` 前缀同长 ⇒ `Owner::Ambiguous`（候选 FQN 字典序、MUST NOT 任选）；`gate` 取值不影响是否 `Ambiguous` | 保留 |
| owner_of(): 无命中 | 边界 | 前缀不覆盖该路径 ⇒ `Owner::None`；`path` 空元素不进索引 | 保留 |
| owner_of(): 三候选并集 | 边界 | `.i.rs`（整组剥离）、`src/dir.i.ts` 对 `src/dir.ts`（替换扩展名）、`views/welcome-view.i.ts` 对文件型根（主干对齐）三形态各自命中且不短路；三候选都不命中 ⇒ `None` | 保留 |
| build(): 归一与丢弃 | 边界 | `\` → `/`、前导 `./` 剥离、尾 `/` 去掉、空串条目丢弃；同一元素多条 `path` 各成一条目 | 保留 |
| 归属判据零漂移 | 保留 | 既有 1102 行语料（归一 / 候选 / 最长前缀 / 同长不任选 / 非源文件形态 / 超长路径 / 大小写敏感）逐条断言逐字保留，仅把 `Owner::Element` 的解构改为一元 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`ArchiElement` 由结构体字面量构造（`gate` 字段仍在 `dto` 面，只是归属不读它），`owner_of` 是纯字符串运算，零读盘 | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/scan/mod_test.rs

扫描面的两处换面：归属循环删 `off` 分支（命中即入 `matched`），入参从「模式 + 变更集」换成「可选文件白名单」。排除矩阵逐字不动。

#### 待测功能

- scan(): `files: None` = 全仓（判定唯一口径）/ `files: Some(list)` = 只扫清单内源文件（`relation_detail` 定向取样）
- ScanInput: 新形状 `{ root, files: Option<&[String]>, exclude, elements, cancel }`
- 归属循环: 命中即入 `matched_files`；`unmatched_files` 只剩 `Ambiguous` / `None`
- is_source_file() / posix() / walk_source_files(): 零改动（保留语料）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| scan(): 全仓口径 | 正向 | `files = None` ⇒ 观察根下全部源文件进入候选与归属；`scannedFiles` = 候选 − 排除；`matched` 非空（AC-3 的可执行面） | 修改 |
| scan(): 白名单口径 | 正向 | `files = Some(["a/one.rs"])` ⇒ 只扫该文件（`scannedFiles == 1`、`matched` 只含其归属元素）；清单外的同元素文件零抽取 | 修改 |
| scan(): 白名单边界 | 边界 | `Some(&[])` ⇒ 零候选、`scannedFiles == 0`、`matched` / `unmatchedFiles` 空；清单含非源文件（`.md`）⇒ 被 `is_source_file` 过滤；清单含重复项 ⇒ 去重 | 新增 |
| scan(): `off` 元素归属 | 正向 | `gate = off` 元素覆盖的源文件进 `matched[]`、**不**进 `unmatchedFiles[]`；其依赖照常抽取（`from` 为该元素的边仍产出） | 修改 |
| scan(): 真无主与不确定 | 异常 | 全元素 `off` 且路径不覆盖 ⇒ 该文件落 `unmatchedFiles[]`；同长前缀 ⇒ `AmbiguousOwner` finding 一条且文件落 `unmatchedFiles[]`（不任选） | 保留 |
| scan(): 排除面零改动 | 保留 | 默认 13 条 + `config.exclude` 追加 + 条目级 `excluded[]`（`file` + `rule` 原文）逐条不变；`scanned_files` 不变量（候选 − 排除）保持 | 保留 |
| scan(): helper 语料零漂移 | 保留 | `is_source_file`（五扩展名 + 非法值 + 只看末段）/ `posix`（三形态 + 幂等 + 尾斜杠）/ `walk_source_files`（六类剪枝 + 忽略文件感知 + 不存在与空目录）三组既有断言逐条保留（`ScanInput` 换面不借机改判据） | 保留 |
| scan(): 报告面无 `mode` | 边界 | `ArchiScanReport` 构造零 `mode` / 零 `changed_files`（解构即编译期判据）；`changed_files` 计数逻辑与增量过滤分支零残留（源码锚） | 修改 |
| scan(): 取消与错误面 | 异常 | 取消置位 ⇒ `Err(CheckError::Stopped)`；非法 `exclude` 语法 ⇒ `Err(CheckError::Scan)`；源文件读盘失败 ⇒ `unresolved` 留痕不 panic | 保留 |
| scan(): 规模与边界 | 边界 | 空根 / 不存在根 ⇒ 空产出；300+ 文件规模下 `matched` 按元素聚合且序确定（FQN 字典序、`files` 路径字典序） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`TempDir` 真实落源文件与 `.gitignore`；`ExcludeSet` / `OwnerIndex` / 两套解析器真实组合；`CancelFlag` 取真实值 | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/relation_test.rs

`relation_detail` 是 `ScanInput` 换面的第二个消费面（`ArchiDriftMode::Incremental` 的唯一既有 `scan` 调用点），输出面必须零变化。

#### 待测功能

- relation_detail(): 定向取样改 `files: Some(from_side_sources(..))`，`Mark` / 两桶 / `occurrences` 输出零变化
- from_side_sources(): 保留（`from` 元素 `path` 下源文件的仓相对清单）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| relation_detail(): 定向取样 | 正向 | 三元素夹具（`from` / `to` / `other` 各有源文件）⇒ 只扫 `from` 侧文件；`to` 与 `other` 的文件不进取样面（用同名 import 的 `other` 文件做反证：它不影响两桶） | 修改 |
| relation_detail(): 输出面零变化 | 保留 | `from` / `to` / `description` / `modelFile` / `modelLine` / `used` / `declared` 两桶 / `occurrences` / `mark = None` / `reason = None` 逐字与改前相同（既有断言逐条保留） | 保留 |
| relation_detail(): `from` 侧零源文件 | 异常 | `from` 元素 `path` 空或目录无源文件 ⇒ 零候选、两桶皆空（`apis` 非空时 `declared` 桶含全部名字）、零 panic | 保留 |
| relation_detail(): 错误面五形态 | 保留 | 模型结构错 / 关系缺席 / 起点元素缺席 / 看护配置非法 / 扫描硬失败五条文案逐字不变（点名对象与规模提示） | 保留 |
| relation_detail(): 零模式词 | 边界 | `include_str!("relation.rs")` 内 `ArchiDriftMode` 零命中、`ArchiDriftMode::Incremental` 零命中；`ScanInput` 构造用 `files`（解构即编译期判据） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：真实 `TempDir`（模型 TOML + 两族源文件 + 架构域配置），`drift::config` / `scan` / `api_buckets` 真实组合 | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/check_test.rs

求值序改「资产段并列 + 实现段首错」，新增 `schemaMissing`，`apiUndeclared` 转 `warn`，P3 契约两项读元素事实。本文件是**契约侧 P3 两条档位语料的唯一家**（漂移侧两条归 `drift/mod_test.rs`，MUST NOT 重复）。

#### 待测功能

- check(): 资产段（`schemaMissing` / `docMissing`）并列不短路 + 实现段（`apiEntryMissing` → `apiMissing` / 一致性）单支首错 + `api = none` 支（`apiUnexpected` 在前）
- category_of(): 八分组（新增 `schema`）
- 每条 finding 的 `tier`: 构造期由 `severity(kind, facts.has_code(element))` 一次算出，P3 两项在 `facts.unresolved(element)` 时降 `warn`
- apiUndeclared: 恒产出（`warn`、每元素至多一条、`occurrences` 聚合）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| check(): 资产段 ⓐ `schemaMissing` | 正向 | `api = declared` + 派生 md 在盘 + 派生 schema 不在盘 ⇒ 恰一条 `schemaMissing`（`tier = warn`、`category = "schema"`、`target` 点名 `<叶段>.schema.json`）；同夹具 `docMissing` 零命中 | 新增 |
| check(): 资产段并列不短路 | 组合 | 同夹具再删 md ⇒ 两条（`schemaMissing` + `docMissing`）同时在场、互不遮蔽（`schemaMissing` 读数 33 条遮蔽同 33 个元素 `docMissing` 的反例形态——这里的 33 是判据读数，与步数合计无关） | 新增 |
| check(): 补空 schema 即消 | 边界 | 落一份 `$defs {}` + `properties {}` 的 schema ⇒ `schemaMissing` 消失且零新增条目（「留白 = 已声明的空」）；同一份再写坏（非法 JSON）⇒ 装载期 `Err`、零半真报告 | 新增 |
| check(): `api = none` 支 | 异常 | `api = none` 元素 ⇒ 零 `schemaMissing`；派生路径上冒出 schema ⇒ `apiUnexpected` 一条（`entry` 分组）；`docMissing` 仍可一条（两支各自成立） | 修改 |
| check(): 实现段首错 | 边界 | `apiEntryMissing` 命中 ⇒ `apiMissing` / `apiSignatureMismatch` / 构造器三条零命中；入口可用但类型缺 ⇒ `apiMissing` 命中且一致性零命中；`apiMissing` 零命中且签名不一致 ⇒ 一致性一条（三档各一夹具） | 保留 |
| check(): P3 契约两项两档 | 正向 | `apiMissing` / `apiSignatureMismatch`：`facts.has_code(element) == true` ⇒ `tier = Error`；`false` ⇒ `tier = Warn`（同夹具只切事实，其余字段逐字相同） | 新增 |
| check(): P3 的 `unresolved` 降级 | 异常 | 元素在 `facts.unresolved` 内 ⇒ 两项 `tier` 强制 `Warn`，`message` 点名命中的 `unresolved` `file` / `message`；同一夹具把元素移出 `unresolved` ⇒ 恢复 `Error`（只降不升：无代码时不会因此升 `Error`） | 新增 |
| check(): `apiUndeclared` 转 Warn | 正向 | 代码有 `external` 面而 schema 未声明 ⇒ 一条 `apiUndeclared`（`tier = warn`、`category = "contract"`、`occurrences` 聚合多处）；同元素多处导出仍只一条（每元素至多一条） | 修改 |
| check(): 档位取自词汇单点 | 边界 | 逐 kind 断言 `finding.tier == report::severity(kind, facts.has_code(element))`（表驱动，`ArchiApiFindingKind::ALL` 全覆盖）；`include_str!("check.rs")` 内零 `drift_severity` / 零 `has_import_facts`（判据族单点不复制）、`tier:` 赋值点单处 | 新增 |
| category_of(): 八分组 | 异常 | 十一值 → 八分组逐值对拍：`entry`（`apiEntryMissing` / `apiUnexpected`）、`contract`（`apiMissing` / `apiUndeclared`）、`signature`、`reexport`（`apiShadowing` / `apiRefMissing`）、`nesting`、`constructor`、`doc`（`docMissing`）、`schema`（`schemaMissing` 单成员）；分组集合长度 8 | 修改 |
| check(): 排序与 push 序脱钩 | 边界 | 返回前按 `(kind, element, target)` 稳定排序：`apiUnexpected` 与 `docMissing` 同元素时报告字节与「先算资产段」与否无关；同输入两次调用逐字段相等 | 修改 |
| check(): pair 锚点与既有语料 | 保留 | `skip`（`path` 空）零参与；pair 锚点序 `nestedCrossCrate → refMissing → shadowing` 不变；四理由文案、构造器排除、`x-class` 不进判据面、`occurrences` 行号两族分列等既有断言逐字保留（仅 `enabled` 相关用例删除） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 被测 API 显式入参 | `ApiCheckInput` 由既有 `Fixture` 构造（元素 / `Contract` / `ApiSymbol` / `doc_present`），本变更**加一参 `facts`**：由真实 `ElementFacts::build` 对同一 `TempDir` 装配（不手搓集合，避免与判据口径分叉） | 全部判据用例 |
| 无其它 mock | schema 与入口探测走真实临时目录（`paths::schema_path` / `is_file`）；`severity` 真实调用（不替身档位表） | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/mod_test.rs

装配面换参（`findings` +1 参、`ApiCheckInput` 去 `enabled` 加 `facts`）与两层退役（`api::enabled` / `gating_findings`）。`render_all` / `load_contracts` / `bootstrap` 零改动是本节的零漂移锚。

#### 待测功能

- findings(): 三参装配（装载 → 求值 → 稳定排序），`facts` 透传给 `check`
- ApiCheckInput: 去 `enabled`、加 `facts: &'a ElementFacts`
- artifact_check(): 四键出参（`meta` + 三列），去 `enabled` 赋值与空转的 `elements_of` 调用
- api::enabled() / api::gating_findings(): 删除（零定义、零调用）
- crate 根再导出面（`lib.rs`）: 删 `api_enabled` / `gating_findings` / `ArchiDriftMode` / `ArchiObservationKind`，零新增根级再导出；`drift::fact` 模块与 `drift::report::{severity, drift_severity}` 经模块路径可达
- is_identifier(): 契约面 op——ASCII 标识符判据经 crate 根可达（零回归）
- is_fqn(): 契约面 op——元素 FQN 形态判据经 crate 根可达（零回归）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| findings(): 三参装配 | 正向 | 真实 `TempDir`（模型 + schema + md + 源文件）⇒ `findings(root, &elements, &facts)` 逐条 `tier` 与 `severity(kind, facts.has_code(element))` 相等；同输入两次调用逐字相等（稳定排序） | 修改 |
| findings(): 坏资产即 `Err` | 异常 | 任一份 schema 非法 ⇒ `Err(ApiError::Contract(…))`（MUST NOT 半真报告）；`path` 空元素零参与 | 保留 |
| artifact_check(): 四键出参 | 正向 | 三列（`mismatched` / `orphaned` / `missing`）与 `meta` 逐字不变；模型结构错仍 `Err`（`diff::compare → workspace_render → render_all → elements_of` 同一条链保住 `Err` 面） | 修改 |
| 两层退役 | 边界 | `include_str!("mod.rs")` 内 `fn enabled(` / `fn gating_findings(` 零命中、`enabled:` 赋值零命中；`gating_findings` 在 crate 内非测试文件零调用（源码锚） | 新增 |
| crate 根再导出面 | 边界 | `include_str!("../lib.rs")`：`api_enabled` / `gating_findings` / `ArchiDriftMode` / `ArchiObservationKind` 零命中；零新增根级再导出（本变更只删不加）；`archi::drift::report::severity` / `drift_severity` 与 `archi::drift::fact::{ElementFacts, element_has_code, has_import_facts}` 经**模块路径**可达（`pub mod` + `pub fn`） | 新增 |
| is_identifier(): 契约 op 经 crate 根可达 | 正向 | `crate::is_identifier("file_stem")` 为真、`is_identifier("1abc")` / `""` / 含 `-` 与 emoji 为假（判据本体零回归，形态边界见 `contract_test` 既有语料）；本变更不在 `lib.rs` 增删该导出 | 保留 |
| is_fqn(): 契约 op 经 crate 根可达 | 正向 | `crate::is_fqn("App.Auth")` 为真、`is_fqn("")` / `"App..Auth"` / 含空格为假；与 `ElementFacts` 的 FQN 入参口径同源（同一 FQN 串在两侧同判） | 保留 |
| 生成物三件与装载 | 保留 | `render_all` 三类生成物（`.i.rs` / `.i.ts` / `INDEX.toml`）集合与字节、`load_contracts` 九道写闸、`bootstrap` 双草稿闭环逐条断言逐字保留（本变更零新渲染分支、零新写闸） | 保留 |
| 空面与退化 | 边界 | 空元素表 / 零 schema / 零 md ⇒ 判据空集、`artifact_check` 三列按既往口径；`facts` 为空集合（零元素）时零 panic | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`TempDir` 真实落模型 TOML + `<叶段>.schema.json` + `<叶段>.md` + 入口源文件；`ElementFacts::build` 真实装配 | 全部用例 |
| `common.json`（映射规则表） | 不替换：`meta()` 是 `include_str!` 编译期纯函数 | 装在与生成物用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/paths_test.rs

本文件的被测行为**零变化**（`proposal` 的「不要修改」表逐字列入 `api/paths.rs`）。它的价值是 AC-15 的「相邻面零漂移」证据：入口解析四判据不动，判据层的换面不得借机改它。

#### 待测功能

- entry_state(): 检查面四判据（基准 / 落位 / 唯一 / 在盘）逐字不变
- generation_entry(): 生成面三信任规则逐字不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| entry_state(): Resolved 主形 | 正向 | 目录型根声明 `entry` 且候选在盘 ⇒ `Resolved`（`form` 与相对路径逐字）；单文件根指向在盘文件 ⇒ `Resolved`；`path` 下已有源文件而 `entry` 未声明 ⇒ 结论仍 `Absent`（入口解析与元素事实解耦，本变更零换面） | 新增 |
| entry_state(): 四判据零漂移 | 保留 | `Malformed` / `OutsidePath` / `Duplicated` / `NotOnDisk` 四形态与 `Resolved`（三 `form`）逐条断言逐字保留（3558 行既有语料零改） | 保留 |
| generation_entry(): 三信任规则 | 保留 | 声明即信任 / 文件型根取根自身 / 目录型根未声明 `entry` 仍 `Absent` 三条逐字保留 | 保留 |
| 与元素事实的分界 | 边界 | 「`entry` 可解析」与「`path` 下有源文件」互不蕴含（两函数组合断言：`Resolved` + `element_has_code == false` 与 `Absent` + `has_code == true` 各一形态）——只锚分界，不在本文件重算元素事实 | 新增 |
| entry_state(): 非法入口四形态不升级为失败 | 异常 | `entry` 非标识符 / 空串 ⇒ `Invalid(Malformed)`、越界（`..` 或落在 `path` 之外）⇒ `Invalid(OutsidePath)`、与目录型根候选重复 ⇒ `Invalid(Duplicated)`、声明在盘外 ⇒ `Invalid(NotOnDisk)`；`path` 为空 / 指向不存在目录两形态同判；四形态一律返回 `EntryState`（零 `Err`、零 panic）——入口解析是检查面的事实来源，不是失败面 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`std` 自建 `TempDir` 落真实空文件；`foundation::layout` 真实派生值作基准 | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/api/emit/mod_test.rs

<!-- `Backend.Core.Archi` 的接口面恰两个 op（`is_identifier` / `is_fqn`），本文件不承载其契约断言（见 `api/mod_test.rs` 一节）；条目只取 design.md「修改文件」表对本文件的登记与 AC-15 / AC-6 的词汇随动。 -->

`emit` 的**渲染规则本体零改动**（提案「不要修改」表的例外格：`api/emit/**` 只允许 `mod_test.rs`）；本文件改的只是随词汇面走的断言（`ApiFindingSeverity` 二值、`ArchiApiFindingKind` 十一值）。

#### 待测功能

- render_target(): 两路渲染分派与字面规则逐字不变（本变更零新渲染分支）
- 警告面与判据词汇的分界: `x-class` 警告不新增 `kind`，`ArchiApiFindingKind` 仍十一值、`ApiFindingSeverity` 二值
- verify_defs() / render_all 的既有语料: 零漂移（渲染与写闸规则不动）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 警告面与判据词汇分界 | 正向 | 带 `x-class` 警告与无警告两次 `render_target` 的头注释逐字相等（警告不改产物头）；`ArchiApiFindingKind::ALL.len() == 11`（`schemaMissing` 属资产段、与 `x-class` 无关） | 修改 |
| 严重度词汇二值 | 边界 | `ApiFindingSeverity::ALL.len() == 2` 且逐值 `as_str()` 恰 `warn` / `error`（`Off` 词零命中）——渲染不读档位，但词汇面同一批收口 | 修改 |
| 两路渲染零漂移 | 保留 | `render_target` 的 Rust / TS 分派、单契约粒度、泛型零支持、无 `type` 值退化不 panic、空契约、两侧键集一致六组既有断言逐字保留 | 保留 |
| 写盘与头注释 | 保留 | `render_target` 纯出 `String` 零写盘（源码自证）；两路头注释的 `archi-api <CARGO_PKG_VERSION>` + `common.json@sha256:` 摘要逐字保留 | 保留 |
| 规则本体零 diff | 边界 | `include_str!` 读 `emit/mod.rs` / `rust.rs` / `ts.rs` 三份规则文件：`tier` / `severity` / `observations` 三词零命中（渲染规则不读档位、不读观察桶；词汇面变化只发生在 `mod_test.rs` 的断言侧） | 新增 |
| verify_defs() 与装载期判据 | 保留 | `x-class` 字段在 `verify_defs` 合法（判据面不再拦截）、泛型 `typeParameters` / `typeArguments` 一律 `Err` 并点名、required 判据只在 `schema.rs`（`emit/` 内零 `$defs` 判错分支）三条既有断言逐字保留（本变更不碰写闸与装载期判据） | 保留 |
| 词表外值即 `Err`（零静默兜底） | 异常 | `ApiFindingSeverity` 线格式词之外（`"off"` / `"Info"` / 空串）反序列化 `Err`；`ArchiApiFindingKind` 词表外值（`"unknown"` / `"schemaMissing2"`）反序列化 `Err`——渲染与装载 MUST NOT 把未知词兜底成 `warn` 或最相近 kind（`serde` 封闭枚举即判据）；`schemaMissing` 进场不放松 `verify_defs`：未知 `x-*` 扩展与 `$defs` 非法形态的判错面逐字不变 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`Contract` / `serde_json::Value` / `EmitTarget` 全由本文件既有工厂（`prepare_local` / `target` / `sample_modules`）构造；渲染是两个纯函数 | 全部用例 |
| 源码文本 | `include_str!("mod.rs")` 真实文本，零替身 | 规则本体零 diff 的源码锚 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/dto_test.rs

`ArchiApiCheck` 由五键收为四键（`enabled` 退役）——这是 AC-13 绑定差异的第 3 类在 crate 内的可执行面。

#### 待测功能

- ArchiApiCheck: 四键 `{ meta, mismatched, orphaned, missing }`（删除 `enabled`）
- JSON 键集与反序列化: 缺 `enabled` 的报文可解析，旧报文带 `enabled` 被忽略

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| ArchiApiCheck 键集 | 正向 | `serde_json::to_value` 键集恰 `["meta","mismatched","orphaned","missing"]`（既有五键断言改四键）；`meta` 两键（`toolVersion` / `commonDigest`）逐字不变 | 修改 |
| ArchiApiCheck 边界 | 边界 | 三列空数组 / 单元素 / 超大列表 / 含 `""` 与超长路径与 `\n` 特殊字符 ⇒ 往返逐字保真；`missing` 空表示「全在盘」（不再靠 `enabled` 表达冷启动） | 修改 |
| 旧报文兼容 | 异常 | 带 `enabled: false` 的旧 JSON 反序列化 ⇒ `Ok` 且该键被忽略（未知字段忽略口径）；零 `enabled` 字段残留（源码锚 `dto.rs` 内该字段零命中） | 新增 |
| 其余 DTO 零改动 | 保留 | `ArchiApiRef` / `ArchiApiWriteOutcome` / `ArchiApiMeta` 字段面与往返逐字保留 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：DTO 由结构体字面量与 `serde_json::json!` 构造，`specta` 类型面由编译期派生 | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/src/edit/warnings_test.rs

写面只报两条与元素事实无关的判据（P4 `docMissing` / P1 `apiUnexpected`），`contract_severity` 改调 `report::severity(kind, true)`——D-10 的单源锚，词面与降噪不变式零变化。

#### 待测功能

- upsert_warnings(): 五条 upsert 判据与降噪不变式（`kind` / `severity` 词面不变）
- contract_severity(): 改调 `report::severity(kind, true)`，不另立档位表

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| contract_severity(): 同源 | 正向 | `docMissing` 与 `apiUnexpected` 两条 ⇒ `severity == "warn"`（两事实值下同档：`true` 与 `false` 都得 `warn`，反证「写面自建第二张表」无处可藏） | 修改 |
| upsert_warnings(): 词面零变化 | 保留 | 五条判据的 `kind` / `severity` 逐值仍取自两枚举 `as_str` 与档位单点；`EditWarning` 三字段形状不变 | 保留 |
| 降噪不变式 | 保留 | 只改 `summary` / `gate` / `metadata` / `doc` ⇒ 恒空；`noPath` / `pathNotFound` 只由 `path`（或 `kind`）诱发；`apiUnexpected` 只由 `api` 诱发；`docMissing` 只由 `created` 诱发 | 保留 |
| 单源源码锚 | 边界 | `include_str!("warnings.rs")`：`report::severity(` 恰 1 处调用且第二实参为 `true`；零本地档位映射分支（`match kind` 产档位的形状零命中） | 新增 |
| 跨族判据不得进写面 | 异常 | 写面 `warning.kind` 只出现 `noPath` / `pathNotFound` / `apiUnexpected` / `docMissing` 四值；P3 族（`apiMissing` / `apiSignatureMismatch` / `unfulfilledDeclaration` / `unusedDeclaration`）与 `schemaMissing` / `apiUndeclared` 在写面 warning 中零命中（它们归门禁步，写面 MUST NOT 报——变异夹具：把 `api=declared` 元素的 schema 删掉 / 把关系声明改成零 import，写面 warning 仍空）；`contract_severity` 以 `false` 调用时两值仍 `warn`（P1 / P4 与元素事实无关），而写面恒传 `true`（源码锚 `severity(kind, true)` 单处、`false` 零命中） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：真实 `TempDir`（模型 TOML + 派生 md / schema 的存在性），`Element` 由写面重解析结果构造 | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/tests/vocabulary_test.rs

跨 crate 的词汇对拍面（`archi` 作为库被外部测试读）：本变更的三处词汇长度变化必须同批改这里，否则「长度即红灯」的判据失效。

#### 待测功能

- ArchiApiFindingKind::ALL 与线格式: 十 → 十一值（`schemaMissing` 末位）
- ApiFindingSeverity: 三值 → 二值（`Off` 零命中）
- ArchiDriftKind: 五 → 七值（两新值末位）
- ArchiObservationKind: 零定义（crate 外不可见）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| ArchiApiFindingKind 十一值 | 正向 | `ALL.len() == 11`；逐值 `as_str()` 两两不等且与 `serde_json` 线格式同值；首值仍 `ApiEntryMissing`；末值 `SchemaMissing` | 修改 |
| ApiFindingSeverity 二值 | 边界 | `ALL.len() == 2`；初值 `Warn` / 末值 `Error`；`off` 词零命中（`ALL` 与源码两处） | 修改 |
| ArchiDriftKind 七值 | 正向 | `ALL.len() == 7`；前五值序与词逐字不变；两新值末位且 camelCase | 修改 |
| ArchiObservationKind 零定义 | 异常 | `archi::drift::report::ArchiObservationKind` 零可达（编译期：该路径写出来即编译失败，故用 `include_str!` 源码锚 + `pub use` 面零命中双向断言） | 修改 |
| 结构诊断九类与既有词汇 | 保留 | `DiagnosticKind` 仍九值、`EdgeMark` / `NodeMark` 词汇零改（本变更不碰结构诊断与画布标记） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：词汇常量与 `serde_json` 直接用；`include_str!` 读 `src/drift/report.rs` 与 `src/lib.rs` | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/tests/perf.rs

`perf.rs` 是**唯一显式豁免**的全仓零命中门（`tasks.md` §12）：它仍持 `ArchiDriftMode` / `CheckInput.mode`，本相位必须改写。

#### 待测功能

- check() 的规模与成本: 全仓一次检查的文件量级与时耗（AC-10）
- CheckInput: 三字段构造（去 `mode` / `changed`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 全仓规模检查 | 正向 | 生成 N（既有量级，≥ 400）源文件 + 单元素覆盖全树 ⇒ 一次 `check(CheckInput { root, change: None, cancel })` 成功、`scannedFiles == N`、`status` 可预期（零源文件时为 `noChanges` 的反例） | 修改 |
| 时耗量级 | 边界 | 一次全仓检查的墙钟采样（多次取中位）落在既有阈值内；`include_str!` 无关断言的既有上限保留（release p95 见不可测试项 6） | 修改 |
| 零落盘与零进程 | 边界 | 检查前后临时树文件集合相同（报告落盘在 `infra/archi`，判定域零写盘）；本 crate 零 `std::process` | 保留 |
| 模式词零残留 | 异常 | `include_str!("perf.rs")` 内 `ArchiDriftMode` / `mode:` 零命中（改写完成的机械锚） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`TempDir` 真实落 N 个源文件；不替身扫描器与解析器（性能锚必须走真链路） | 全部用例 |

### packages/desktop/src-tauri/crates/core/archi/ -> packages/desktop/src-tauri/crates/core/archi/tests/golden_test.rs

金样面按 `version 4` / 七值词汇 / 单支首错重写。**Q-2 的裁决已落（测试相位判定）**：`DriftExpectation` 原自带 `mode` / `changed` / `changed_files` / `observations` 四字段，其中前三者离场（`mode` 退化为文件名标签 `variant`），`observations` 降为期望列（报告侧零该键）；`undeclared-three-gates` 的期望锚的正是本变更取代的行为，须逐 case 重写。

#### 待测功能

- golden 驱动: corpus 逐 case 的报告与期望对拍（`version` / `status` / `errors` / `warnings` / `apiFindings` / `scan`）
- DriftExpectation 登记面: `mode` / `changed` / `changed_files` 三字段离场（`mode` 退化为纯文件名标签 `variant`）；`observations` 保留为**期望列**（按 `kind` 从 `errors[]` ∪ `warnings[]` 合并取数，不是报告字段）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| corpus 逐 case | 正向 | 既有 case 目录数与语料目录不变（不新增 case），期望逐条按新判据重写：`unfulfilledDeclaration` 按「有代码 + 有 import 事实 / 三降级」落 `errors` 或 `warnings`，`observations` 期望列按 `kind` 从两桶合并取数（报告侧零该键）；`DESKTOP_GOLDEN_REWRITE=1` 生成后**人工确认 diff 范围**（只含本变更声明的差异） | 修改 |
| `undeclared-three-gates` 重写 | 异常 | 该 case 的旧期望（`off` 元素进 `unmatched`、`strict` 产 `errors`）按新行为改写：`off` 元素文件进 `matched`、`undeclaredDependency` 三档全落 `warnings`；改写后断言失败文案点名改动依据 | 修改 |
| 登记面字段面 | 边界 | `DriftExpectation` 的 `mode` / `changed` / `changed_files` 三字段离场后，语料 TOML/JSON 的相关键零残留（源码锚 + 语料 grep 双向）；`variant` 只作 `expected/<case>.<variant>.json` 的文件名分量、不进判定；`observations` 期望列保留（按 `kind` 合并取数）；`DriftCase` 其余登记字段（名称 / 元素 / 关系 / 期望桶）逐字保留 | 修改 |
| 报告面键集 | 边界 | 金样报告零 `mode` / `base` / `observations` 键，`version == 4`；`apiFindings` 六键（含 `category` 八分组取值）；`gate` / `byGate` 仍在 | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（数据文件为真实进程边界） | 零 mock：corpus 目录树 + 模型 TOML + 源文件真实落盘与读盘，`check` 走真实装配 | 全部用例 |
| 期望文件 | 真实语料文件（`tests/corpus/drift/**`），不是替身；重写走显式开关后人工 review | golden 重写用例 |

### packages/desktop/src-tauri/crates/infra/archi/ -> packages/desktop/src-tauri/crates/infra/archi/src/report_test.rs

<!-- `Backend.Infra.ArchiRuntime` 的接口面（op `file_stem` + 类型 `LocalArchiCheck`）在 `runner_test.rs` 一节覆盖；本文件是契约面之外的落盘适配面，条目只取 design.md「修改文件」表（`report.rs` 零改动）与 AC-9 / AC-10 的登记。 -->

`report.rs` 是报告落盘单点（`ReportSlot::Archi` 的目录派生与 `to_vec_pretty` 写入），**零改动面**（提案「不要修改」表逐字列入）。本文件的改动只来自报告体本身：夹具的 `version` 与键集随 `version 4` 同批，落盘 / 降级规则逐字不变。

#### 待测功能

- 报告落盘: 目录派生单点（`change_reports(root, name, ReportSlot::Archi)`）+ 文件名主干 + 多级创建 + 同秒覆盖 / 跨秒堆积
- 写盘失败降级: `Err` 前置到 `create_dir_all`，零半写残留
- 报告体往返: `version = 4` 的报告写入 → 读回逐字段相等（`tier` 是进程内派生态、不落线）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 报告体 `version` 往返 | 正向 | 夹具 `version: 4` 的报告写入后读回 `back.version == 4`；落盘文本含 `"version": 4`（线面版本为数字 4） | 修改 |
| 落盘文本零新键 | 边界 | 读回 JSON 根级键集 = `version` / `timestamp` / `root` / `change` / `modelHash` / `model` / `scan` / `errors` / `warnings` / `suppressed` / `apiFindings` / `status` 十二键（零 `mode` / `base` / `observations`）；`ArchiApiFinding` 落盘键集六键（零 `tier`） | 修改 |
| 目录派生与文件名 | 保留 | 落点逐字等于 `change_reports` 派生值；文件名过滤数字 + `T` + `Z`、跨平台合法、长度 < 255；多级目录创建两形态 | 保留 |
| 写盘失败降级 | 保留 | `reports/archi` 位置被普通文件占位 ⇒ `Err` 且零半写残留；同时间戳覆盖 / 不同时间戳堆积 / 三槽位隔离逐字不变 | 保留 |
| 报告面词汇零漂移 | 边界 | 夹具中的 `ArchiDriftEntry.gate` 与 `ArchiDriftModel.by_gate` 仍在（事实投影、零定级语义）；`ArchiDriftKind` 七值往返、`ArchiApiFinding.kind` 十一值往返（落盘面不裁剪词汇） | 修改 |
| 读回面损坏与旧版本报文 | 异常 | 落盘文件被截断 / 非法 JSON / 缺必填键（`version` / `status` / `scan`）三形态 ⇒ `serde_json::from_slice::<ArchiDriftReport>` 返回 `Err`（消费面零半真报告、MUST NOT 补默认值）；`version: 3` 的旧报文不做兼容垫片——报告面零按 `version` 分支（源码锚 `REPORT_VERSION` 单点、零 `match version`），历史文件按目录自然淘汰；`unknown` 顶层键沿用「忽略未知字段」既有口径（只 `tier` 与三退役键属反向断言） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（数据文件与报告目录为真实进程边界） | 零 mock：真实 `TempDir` 与真实文件系统；`foundation::layout` 的真实派生值作期望值（同源断言，不硬编码目录串） | 全部用例 |
| 报告夹具 | 结构体字面量（`empty_report` / `report_with_errors` 既有工厂）+ `serde_json` 直读落盘文件 | 全部用例 |

### packages/desktop/src-tauri/crates/infra/archi/ -> packages/desktop/src-tauri/crates/infra/archi/src/runner_test.rs

本模块 `api = declared`，接口定义 `.dev-team/architecture/models/Backend/Infra/ArchiRuntime.schema.json` 在盘（1909 B）：一个 op `file_stem`（owner `LocalArchiCheck`）+ 一个具名类型 `LocalArchiCheck`（零字段 `object`）。两者都在本文件覆盖。执行面同时承载 AC-18 的两句可选提示与 AC-9 的三参 `run`。

#### 待测功能

- LocalArchiCheck.file_stem(): 契约 op——时间戳 → 报告文件名主干（只留 ASCII 数字与 `T` / `Z`，空输入退化 `report`）
- LocalArchiCheck: 契约具名类型——零字段门禁执行体（可自由构造 / `Default` / 跨线程共享）
- ArchiCheckRunner::run(): 三参 `(root, name, cancel)`，恒全仓、零模式映射、`CheckInput` 三字段
- compose_text(): 三条摘要行去 `mode=`；末行两句可选提示按报告桶取舍

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| LocalArchiCheck.file_stem(): 正例 | 正向 | `"2026-10-20T08:31:12Z"` ⇒ `"20261020T083112Z"`（冒号在 Windows 文件名非法，逐字断言） | 保留 |
| LocalArchiCheck.file_stem(): 边界 | 边界 | `""` / 全非法字符（`"----"`）/ 无 `T` 与 `Z` 的纯数字串 / 超长（>1000 chars）/ 含 `\n` `\0` emoji 与非 ASCII ⇒ 滤除后成主干、空则 `report`；零 panic | 保留 |
| LocalArchiCheck: 类型面 | 正向 | 零字段可构造 + `Default` + `Send + Sync`（装箱成 `Arc<dyn ArchiCheckRunner>` 可用）；报告目录 / 槽位不进契约（`ReportSlot::Archi` 由 `change_reports` 单点取用） | 保留 |
| run(): 三参透传 | 正向 | `run(root, name, cancel)` 后 `CheckInput { root, change: Some(name), cancel }` 逐值到达判定域（用真实 `TempDir` 观察报告 `root` / `change`）；零 `mode` 字样（`include_str!("runner.rs")` 内 `ArchiCheckMode` / `drift_mode` 零命中） | 修改 |
| run(): 取消与错误面 | 异常 | 取消置位 ⇒ 正常返回 + `fault = Some(RunFault::Stopped)` + `report_ref = None`；配置非法 / 扫描硬失败 ⇒ `Err(message)`（零部分结论）；报告写盘失败 ⇒ `report_ref = None` 但结论保留（既有降级逐字不变） | 保留 |
| compose_text(): 两句各一次 | 组合 | `status = errors` 且 `errors[]` 同时含「缺边」（拓扑类）与 `apiMissing`（登记类）⇒ `FIX_HINT` 拓扑段与登记段各出现一次（`matches(..).count() == 1`）；摘要行零 `mode=` | 新增 |
| compose_text(): 只含一类 | 异常 | 只含拓扑类 ⇒ 只出拓扑段、登记段零命中；只含 `apiFindings`（`warnings` / `errors` 空）⇒ 只出登记段、拓扑段零命中 | 新增 |
| compose_text(): 仅结构错 | 边界 | `errors` / `warnings` / `apiFindings` 三空、仅 `structural_errors` 非空 ⇒ 两句皆不出现，结构错仍按既有「单列」形态呈现 | 新增 |
| compose_text(): 四臂取舍 | 边界 | `Clean` / `Skipped` / `NoChanges` 三臂恒零两句；`Warnings` 臂按同一判据追加（`warnings` 非空 ⇒ 拓扑段、`apiFindings` 非空 ⇒ 登记段）；`TRUNCATED` 尾注只在截断时出现 | 新增 |
| FIX_HINT 单源锚 | 异常 | `include_str!("runner.rs")` 内 `const FIX_HINT` 恰 1 处；两句字面量（拓扑类首句 / 登记类首句）各恰出现 1 次；`const ` 形式的第二份提示零命中（MUST NOT 拆两常量或第二副本） | 新增 |
| compose_text(): 有界性保留 | 保留 | 条目按元素对聚合、每条至多两处 `file:line`；`clip` + `MAX_REPORT_CHARS` 截断与 `TRUNCATED` 尾注逐字不变（既有断言保留） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（数据文件与报告目录为真实进程边界） | 零 mock：真实 `TempDir` 落模型与源文件（`foundation::layout` 派生报告槽位），`check` 走真实判定域；`ArchiDriftReport` 夹具由结构体字面量构造（`compose_text` 的显式入参） | 全部用例 |
| 源码文本 | `include_str!("runner.rs")` 真实文本 | 单源锚与零模式词 |

### packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod.rs -> packages/desktop/src-tauri/crates/infra/checks/src/mutation/mod_test.rs

<!-- `Backend.Infra.ChecksRuntime` 的 `api = none`（接口未写），无契约面；条目只取 design.md「修改文件」表（本文件不在表内，属 `ArchiCheckRunner::run` 换面的第二驱动面）与 AC-9 的登记：组合根装配的假件必须跟 port 形状。 -->

mutation 组合根是 `ArchiCheckRunner` 的**第二个真实装配点**（`LocalToolSteps` 的注入缝）；本变更只把假件的 `run` 降到三参，组合链路的「不触缝」语义零变化。

#### 待测功能

- 组合根的 archi 假件: `UnusedArchiSeam` 实现三参 `run(root, name, cancel)`（形参序与 trait 同形）
- 不触缝语义: MutationTest 链路不触发 archi 门禁缝（触发即显式炸出，不静默吞）
- 组合链路既有断言: mutation 报告的聚合与 skip 语义零改动

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 三参假件可装配 | 正向 | `UnusedArchiSeam` 装箱为 `Arc<dyn ArchiCheckRunner>` 后可注入组合根并编译通过（形参三枚：`&str` / `&str` / `CancelFlag`）；`ArchiCheckMode` 在本文件零命中（源码锚） | 修改 |
| 不触缝断言 | 异常 | 组合链路走 MutationTest 分支 ⇒ 假件 `run` 零调用（若被调用则返回固定错误串、用例显式红：缝错位可见） | 保留 |
| 形参序错位防护 | 边界 | 三个假件（archi / static-check / test-execution）同批注入：任一形参序与 trait 不一致即编译失败——断言只锚「编译期防护 + 运行期零调用」两面 | 保留 |
| mutation 报告面零漂移 | 保留 | 既有 mutation 聚合（survivors / skipped / 报告体）与 `MutationSkipReason` 语料逐条保留（本变更不碰 mutation 判定） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 三个检查缝假件 | 本文件既有「未触缝占位假件」形制（显式注入的依赖替身，返回固定错误串） | 不触缝与形参序断言 |
| 无其它 mock | 真实组合根装配与真实报告类型；mutation 命令执行面沿既有假 exec 缝（进程边界） | 全部用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/port.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/port_test.rs

模式轴在端口面整体撤线：`ArchiCheckMode` 删除、`ToolCommand::ArchiCheck` −1 字段、trait `run` −2 参。`ArchiCheckOutcome` 五字段零改动。

#### 待测功能

- ArchiCheckRunner.run(): `(root, name, cancel) -> BoxToolFuture`（恒全仓由形态自表达）
- ToolCommand::ArchiCheck: `{ change_id: String }`（`mode` 字段退役）
- ArchiCheckMode: 删除（含 `as_str` 与 `ALL`）
- ArchiCheckOutcome: 五字段逐字不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| ArchiCheckRunner.run() 三参 | 正向 | 捕获式假 runner 经 `Arc<dyn ArchiCheckRunner>` 注入 ⇒ `root` / `name` 逐字、`cancel.is_set()` 两形态逐值到达；返回值 `ToolStepOutput::ArchiCheck` 五字段与假产出相等 | 修改 |
| ArchiCheckRunner.run() 边界 | 边界 | `root` 空串 / 超长（>1000 chars）/ 含 `\n` `\0` emoji；`name` 同上 ⇒ 原样承载（零校验、零裁剪） | 修改 |
| ToolCommand::ArchiCheck 载荷 | 正向 | 变体恰一字段 `change_id`；穷尽 `match`（`describe` / `change_id` 归键）逐变体对拍，其余 11 变体载荷与归键逐字不变（命令封闭集仍 12 值，本变更不增删变体） | 修改 |
| ArchiCheckMode 零定义 | 异常 | `include_str!("port.rs")` 内 `ArchiCheckMode` 零命中、`match mode` 形态零命中；`ToolCommand::ArchiCheck { change_id, mode }` 构造即编译失败（类型层反证） | 修改 |
| ArchiCheckOutcome 零改动 | 保留 | 五字段（`passed` / `diagnostics` / `fault` / `report_dir` / `report_ref`）解构即编译期判据；`fault` 三态（`None` / `Stopped` / `Environment`）各可构造；`diagnostics` 空串 / 超长 / 特殊字符往返保真 | 保留 |
| 取消语义 | 边界 | `CancelFlag` 未置位 / 置位两形态经 trait 对象透传；取消 MUST NOT 以 `Err` 表达（假 runner 两形态各一） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `ArchiCheckRunner` 假实现 | 捕获式替身（沿既有 `RecordingArchiCheck` 形制，记录 `(root, name, cancel.is_set())`）经显式注入传入——被测 API 的注入依赖 | 委托与边界往返 |
| 无其它 mock | 真实 `ToolCommand` / `ToolStepOutput` / `RunFault` 枚举与真实 `CancelFlag` | 全部用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/steps.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/steps_test.rs

`ArchiCheck` 臂删变更集取数与模式分派：本臂对 vcs 缝**零调用**（AC-9 的可执行断言），name 解析 / 审计行 / `Err` 面逐字保留。

#### 待测功能

- LocalToolSteps::run() 的 ArchiCheck 臂: 三参调用 `archi.run(root, name, cancel)`，零 `change_edit_set`
- 审计行与错误面: `archi_check passed=…` 与 `Err` 透传逐字保留

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| ArchiCheck 臂：零 vcs 调用 | 正向 | 装配 fake vcs（记录调用）⇒ 跑 `ArchiCheck { change_id }` 后 vcs 调用计数 == 0（`change_edit_set` 零命中）；`archi` fake 收到的 `(root, name, cancel)` 逐值 | 修改 |
| ArchiCheck 臂：name 解析与审计行 | 保留 | 由 `change_id` 解析 change 磁盘名（`name`）后透传；成功后落 `archi_check passed=…` 审计行（`StepKind` 与文本逐字不变） | 保留 |
| ArchiCheck 臂：错误面 | 异常 | runner 返回 `Err` ⇒ 原样上抛（`err_string` 形态，不经 `audit_outcome` 改写）；`fault = Stopped` ⇒ 正常返回不落失败审计 | 保留 |
| ArchiCheck 臂：`change_id` 退化与 name 原样承载 | 边界 | `change_id` 空串 / 超长（>1000 chars）/ 含 `\n` `\0` emoji / 磁盘无对应记录 ⇒ `resolve_change_name` 显式 `Err`（文案点名「架构漂移门禁」）、`archi` 假件零调用、vcs 零调用、审计行零落（步未执行）；记录命中时 `name`（含非 ASCII / 空格）逐字透传、零裁剪；`cancel` 置位 ⇔ 未置位两形态经臂透传到 runner（本臂不改写标志） | 新增 |
| 其余六臂零波及 | 保留 | `StaticCheck` / `TestExecution` / `MutationTest`（仍用 vcs）/ `ApiGenerate` / `ArchivePreflight` / `ArchiveSeal` 的分派与审计行逐字不变（`LocalToolSteps` 的 vcs 字段保留） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `ArchiCheckRunner` / `ArchiveVcsPort` 假实现 | 既有 `assemble*` 夹具显式注入（记录型替身），断言 vcs 计数为零 | 零 vcs 与委托断言 |
| DB（进程边界） | 既有 `TestDb` 真实临时 sqlite 种子（不替身 store 实现） | 审计行断言 |

### packages/desktop/src-tauri/crates/core/orchestration/src/walker.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/walker_test.rs

四处挂载天然落进同一对执行体（`Terminal` 一臂 / `FeedbackLoop` 一臂）：walker 侧只做分派与透传，**零新增文案、零类别判断**。

#### 待测功能

- step_archi_check_terminal() / step_archi_check_feedback(): 两处 `ToolCommand::ArchiCheck` 构造去 `mode`，分派仍按 `on_fail`
- fix_prompt(): 只拼 `outcome.diagnostics`（逐字透传，零类别判断）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 四处挂载的分派 | 组合 | `initialize` 的 `ArchiCheck(Terminal)` ⇒ 失败即停（零反馈会话）；`dev-design` / `code-analyze` / `implement` 的 `ArchiCheck(FeedbackLoop{3})` ⇒ 诊断注入同一 executor 会话、≤3 次后升格；两臂方向写在用例名里 | 修改 |
| 命令构造零 `mode` | 边界 | 两处构造的 `ToolCommand::ArchiCheck { change_id }` 一字段；`include_str!("walker.rs")` 内 `ArchiCheckMode` / `mode:` 零命中 | 修改 |
| fix_prompt 透传 | 正向 | 假 `ArchiCheckOutcome.diagnostics` 含两句提示文本 ⇒ `fix_prompt` 逐字含该串（本层零新增文案：两句字面量在 `walker.rs` 内零命中） | 新增 |
| 失败清单与 detail | 边界 | detail 零 `mode` 键；`diagnose_brief(&outcome.diagnostics)` 逐字不变；`passed = true` ⇒ 不产反馈 | 修改 |
| 计划图漂移 | 异常 | `on_fail` 既非 `Terminal` 也非 `FeedbackLoop`（或相位表外节点）⇒ `Err`（既有守卫逐字不变） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `ToolStepPort` / `WorkerAgentPort` 假实现 | 既有 `walker_test` 注入缝（记录命令与会话） | 分派与透传 |
| 无其它 mock | 真实相位表（`workflow::write::phase_table` 的四处挂载）与真实 `RunFault` | 全部用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/prompt.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/prompt_test.rs

`decision_prompt` 恒拼一段两行静态对照（缺陷类型 → 回哪个相位）；`DecisionInput` 字段面与 `allowed_backtrack_phases` 白名单零变化（对照组是措辞，MUST NOT 成为白名单来源）。

#### 待测功能

- decision_prompt(): 输出现含两行写权分工对照段
- write_scope_attribution_section(): 私有 `&'static str` 常量段（与 `phase` 无关、恒注入）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| decision_prompt(): 两行恒在场 | 正向 | `phase ∈ {dev-design, code-analyze, implement}` 三份输入（各取一次）⇒ 两行（拓扑类 ⇒ `proposal`；登记类 ⇒ `dev-design` / `code-analyze`）各出现恰一次；测试向工作流句（无 `dev-design` 时由 `code-analyze` 承接）在场 | 新增 |
| decision_prompt(): 与内容无关 | 异常 | 候选 eval report 空 / 超长（> `MAX_REPORT_CHARS`）/ fail checklist 空与多项 ⇒ 两行仍各一次（MUST NOT 依赖两者内容）；`DecisionInput` 其余段内容变化不影响对照段字节 | 新增 |
| decision_prompt(): 段序 | 边界 | 对照段位于「失败清单」之后、「可回溯白名单」之前；既有段序（窗口 → 失败相位报告 → 失败清单 → 归属对照 → 白名单 → 候选 → 报告文件）逐位可比；同输入两次组装逐字节一致（零占位残留） | 新增 |
| DecisionInput 字段面零增删 | 边界 | 既有 `base_input()` 构造点不改即编译通过（字段数与名逐字相同）；对照段不经新字段注入（`write_scope_attribution_section()` 零入参） | 新增 |
| allowed_backtrack_phases 零变化 | 保留 | 逐相位白名单集合与改前逐字相同（两行对照不扩集、不删相）；`allowed_phase*` 既有构造语料逐条保留 | 保留 |
| 单源锚 | 异常 | `include_str!("prompt.rs")`：`fn write_scope_attribution_section(` 恰 1 处定义、`decision_prompt` 内恰 1 处调用、两行字面量在 crate 内各恰 1 次（MUST NOT 第二份副本） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`DecisionInput` 由既有 `base_input()` + 覆盖函数构造；`BacktrackOption` 由字面量构造；纯字符串组装零 IO | 全部用例 |
| 源码文本 | `include_str!("prompt.rs")` 真实文本 | 单源锚用例 |

### packages/desktop/src-tauri/crates/core/orchestration/src/decision.rs -> packages/desktop/src-tauri/crates/core/orchestration/src/decision_test.rs

<!-- 本文件无契约面（Backend.Core.Orchestration 是 api = none），design.md「公共函数 / API」表也未声明其公共 API 变更：本变更是零代码改动（只补 doc 一句），故本节只锚零漂移。 -->

#### 待测功能

<!-- 无契约面且 design.md 未声明本文件的公共 API 变更；下述条目取自 design.md「修改文件」表对该文件的登记（零代码改动、只补 doc）。 -->

- decision() / DecisionInput: 零代码改动，既有行为与字段面逐字保留
- validate_decision() 的白名单面: `allowed_backtrack_phases` 逐相位集合零变化（两行对照是措辞，MUST NOT 成为白名单来源）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| decision 既有语料 | 保留 | `decision_test.rs` 既有断言逐条保留（决策分支、输入字段、错误面），零文案改动 | 保留 |
| validate_decision(): 白名单内放行 | 正向 | `backtrack` 到 `allowed_backtrack_phases` 内的相位 ⇒ `Ok` 且目标相位逐字透传；`DecisionInput` 的 phase / 失败清单 / 候选报告换两组取值后结论一致（既有纯输入构造，零新字段、零新模板） | 保留 |
| 文件级零代码改动 | 边界 | `include_str!("decision.rs")` 的代码行（非注释）与改前逐字节一致（只允许 doc 注释新增一句「写权分工对照段在 `prompt.rs`」）；`DecisionInput` 字段数与名不变 | 保留 |
| validate_decision(): 越权不因对照段放行 | 异常 | 空白名单下任何 `backtrack` ⇒ `Err`（无跳转出口）、白名单外相位 ⇒ `Err`、自环 ⇒ `Err` 且与通用越权文案不相等、非 `backtrack` 动作恒 `Ok`——四形态逐字与改前相同（白名单机制零改动）；源码锚 `include_str!("decision.rs")` 内两行对照字面量（拓扑类 / 登记类）与 `write_scope_attribution_section` 零命中（对照段只在 `prompt.rs`，不参与放行判定） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：沿用既有 `decision_test` 的纯输入构造 | 全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table.rs -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

挂载点只增加表项：`DEV_DESIGN_STEPS` / `CODE_ANALYZE_STEPS` 各 +1 步（`ApiGenerate` 之后、`Evaluator` 之前），复用既有 `StepNode::ArchiCheck` 与 `FeedbackLoop { ARCHI_FEEDBACK_LIMIT }`。

#### 待测功能

- DEV_DESIGN_STEPS: 4 步序 `Executor → ApiGenerate → ArchiCheck → Evaluator`
- CODE_ANALYZE_STEPS: 4 步序同上
- on_fail 归属守卫: `FeedbackLoop` 允许集扩入 dev-design / code-analyze 的 `ArchiCheck`
- 步数合计与零新步词: 32 / 26，`StepNode` / `RunStepKind` / `ChangeStepKind` 二十三值冻结

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| DEV_DESIGN_STEPS 步序 | 正向 | 四步逐位 = `Executor` / `ApiGenerate` / `ArchiCheck` / `Evaluator`；`ArchiCheck.on_fail = FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }`（值 3，与 implement 同源） | 修改 |
| CODE_ANALYZE_STEPS 步序 | 正向 | 同上四步逐位；test-only 工作流无 dev-design 时该表承担登记定稿后的门禁 | 修改 |
| 步数合计 | 边界 | requirement 表 10 相位逐项 = `[4,2,4,2,4,3,2,1,1,9]`（合计 32：31 → +1，仅 dev-design）、test-only 表 7 相位逐项 = `[4,2,4,2,3,2,9]`（合计 26：25 → +1，仅 code-analyze）；两表 `initialize` 共用同一 static（四步）；`INITIALIZE_STEPS`（四步）/ `IMPLEMENT_STEPS` / `TEST_EXECUTION_STEPS` / `ARCHIVE_STEPS`（9 步）逐字不变；逐相位步数断言表同步 | 修改 |
| `ArchiCheck` 四处挂载 | 组合 | 全表遍历：`StepNode::ArchiCheck` 恰五处表项、四个相位（`initialize` / `dev-design` / `code-analyze` / `implement`）；仅 `initialize` 为 `Terminal`，其余三处 `FeedbackLoop`（反向断言：非 initialize 的 `ArchiCheck` 恒非 `Terminal`） | 修改 |
| on_fail 归属守卫 | 异常 | 守卫把两处新 `ArchiCheck` 并入 `FeedbackLoop` 允许集；不属于该集的步用 `FeedbackLoop` 即断言失败（守卫仍在，未被放宽成「任意步可反馈」） | 修改 |
| 二十三值冻结 | 边界 | `StepNode` / `RunStepKind` / `ChangeStepKind` 仍 23 值、`as_str` 逐字不变、无新变体（`ArchiCheck` 复用，MUST NOT 新增）；`PhasePlan` bincode 往返后步数与序一致 | 保留 |
| prompt md 面零残留 | 保留 | 其余 11 份角色 md 零 archi 工具字样、字节零变化（含 `test-design-planner` / `test-design-evaluator`）；三份 planner md 的断言归下三节 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：相位表是编译期 `static`，`include_str!` 读三份 md；`bincode` 往返用真实序列化 | 全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/proposal-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

写权分工的软挡只由 prompt 承载：proposal 定稿拓扑、预测登记、写文档初稿，且必须产出契约资产清单（补上 T11 核对空转的空窗）。

#### 待测功能

- 工具行: 六名 `archi_module` / `archi_search` / `archi_drift` / `archi_scaffold` / `archi_element` / `archi_relation`
- 写面与两条禁令: 拓扑定稿 + 登记预测 + 文档初稿；MUST NOT 写 `.schema.json` / MUST NOT 调 `archi_generate`
- 契约资产清单责任与自查边界: 「变更范围 - 实现文件 MUST 列出架构契约资产清单」；自查只处理拓扑类

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 工具行六名 | 正向 | `include_str!` 文本含六名且 `archi_api` / `archi_generate` 两个工具名零命中（`MUST NOT` 例外句里的自然语言提及也按词断言） | 修改 |
| 写面句 | 正向 | 含「拓扑」定稿、「登记」预测、「文档初稿」三要素（按词断言，不做整句匹配） | 新增 |
| 两条禁令 | 异常 | 含「MUST NOT 写 `.schema.json`」与「MUST NOT 调 `archi_generate`」两处禁令 | 新增 |
| 契约资产清单责任 | 正向 | 含「变更范围」「实现文件」「契约资产」与三类资产（模块文档 / 接口定义 / 模型声明）词面 | 新增 |
| 自查边界 | 边界 | 含「拓扑类」落点句（缺元素 / 缺边 / `kind` 错）；`entry` / `apis` / schema / doc 归下游的表述在场 | 新增 |
| 零形态长表与零路径模板 | 边界 | 零字段形态长表（`kind = "` / `api = "` 形态行零命中）、零路径模板（`.dev-team/architecture/` 字面量零命中） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`include_str!` 取编译期内嵌 md（与 `phase_table.rs` 同一份字节） | 全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/dev-design-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

<!-- 同前：本文件无契约面，条目取自 design.md「修改文件」表与 AC-11 的登记。 -->

#### 待测功能

- 写面句: 登记定稿 + 接口定义 + 模块文档 + 生成物
- 拓扑禁令: MUST NOT 改拓扑（缺元素 / 缺边 / `kind` 错 ⇒ 回 proposal）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 写面四要素 | 正向 | 含「登记」定稿、「接口定义」、「模块文档」、「生成物」四要素（按词断言） | 修改 |
| 拓扑禁令 | 异常 | 含「MUST NOT 改拓扑」与三条回退对象（缺元素 / 缺边 / `kind` 错 ⇒ 回 `proposal`）；零「本相位是拓扑作者」旧表述残留 | 新增 |
| 零形态长表与零路径模板 | 边界 | 同proposal 面：零字段形态长表、零 `.dev-team/architecture/` 字面量 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`include_str!` 编译期内嵌文本 | 全部用例 |

### packages/desktop/src-tauri/crates/core/workflow/src/prompts/code-analyze-planner.md -> packages/desktop/src-tauri/crates/core/workflow/src/write/phase_table_test.rs

<!-- 同前：本文件无契约面，条目取自 design.md「修改文件」表与 AC-11 的登记。 -->

#### 待测功能

- 写面句: 同 dev-design（登记定稿 + 接口定义 + 模块文档 + 生成物）
- 执行前提句: 待分析模块实现已就位，不成立即停、不扩写权
- P3 边界句: `error` 档指向实现未到位

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 写面四要素 + 拓扑禁令 | 正向 | 与 dev-design 同口径（四要素 + MUST NOT 改拓扑 + 三回退对象） | 修改 |
| 执行前提句 | 异常 | 含「实现已就位」「不成立即停」（按词断言）；零「可先补实现」一类扩权措辞 | 新增 |
| P3 边界句 | 边界 | 含 P3 的 `error` 档指向「实现未到位」（按词断言：`apiMissing` / `apiSignatureMismatch` 或「声明有实现无」表述） | 新增 |
| 零路径模板 | 边界 | 零 `.dev-team/architecture/` 字面量、零字段形态长表 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`include_str!` 编译期内嵌文本 | 全部用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/compose.rs -> packages/desktop/src-tauri/crates/infra/agent/src/compose_test.rs

矩阵的 `(proposal, executor)` 行改六名（撤 `archi_api` / `archi_generate`、增 `archi_drift`）；写工具 ⇔ `model_write_lock` 的同集对拍逐字不变。

#### 待测功能

- archi_matrix(): `("proposal","executor")` 六名集合；其余八行逐字不变
- model_write_lock(): 不挂锁集合与两模型写工具下发表逐格相等（仍恰 `{archi_element, archi_relation}`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| proposal 行六名 | 正向 | `[ARCHI_MODULE_TOOL, ARCHI_SEARCH_TOOL, ARCHI_DRIFT_TOOL, ARCHI_SCAFFOLD_TOOL, ARCHI_ELEMENT_TOOL, ARCHI_RELATION_TOOL]` 逐位相等；长度 6 | 修改 |
| proposal 行零撤除项 | 异常 | 该行内 `ARCHI_API_TOOL` 与 `ARCHI_GENERATE_TOOL` 零命中（反向断言，防止「只增不减」） | 新增 |
| 其余八行零波及 | 保留 | `dev-design` / `code-analyze`（executor + evaluator）/ `test-design` / `implement` / `code-review` / `acceptance` 八行逐位与改前相同（含 `archi_generate` 仍在两处登记相位） | 保留 |
| 写工具 ⇔ 锁同集 | 组合 | 全相位 × 角色的下发表中，`{ARCHI_ELEMENT_TOOL, ARCHI_RELATION_TOOL}` 出现处恰等于 `model_write_lock(..).is_none()` 的三处写权相位 + archi 来源会话；对拍集长度 2 不变 | 保留 |
| archi 来源会话面 | 边界 | `source = "archi"` 的下发集仍八名（含 `archi_api` / `archi_generate`），零 `model_write_lock` 锁 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`SessionProvenance` / 相位角色串由字面量构造，矩阵是纯函数 | 全部用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge.rs -> packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs

骨架第四次改写：新增「拓扑 / 登记」分层与可读出判据、设计顺序改跨相位表述、新增「判据档位与检查点知识 MUST NOT 进骨架」禁令；**工具面按可用面分层（读四件 + 两格例外）**；体量锚按重测值同批冻结。本节的断言对象是 `build()` 装配结果（含 `include_str!` 的骨架正文），正文级表达另见下一节。

#### 待测功能

- knowledge(): 五段骨架（三资产分工 / 设计顺序 / 三条不可越界 / 工具面 / 留给判断）+ 新增「拓扑 / 登记」段（共六段）
- build(): 目录追加段与 `<>` 占位符禁令（零改动）
- 模块 doc 面: `archi_knowledge.rs` 的模块说明由「第三个写工具 `archi_generate`」改为「两格例外（`archi_api` / `archi_generate`）」措辞
- 体量锚: 骨架与全文双门限按重测值冻结

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| knowledge(): 五段在场 | 正向 | 五段标题全部在场（「三资产分工」「设计顺序」「不可越界」「工具面」「留给判断」）+ 新增「拓扑 / 登记」段标题在场 | 修改 |
| knowledge(): 可读出判据 | 正向 | 含「该字段的值能不能从代码或磁盘事实里读出来」判据句与两类归属点名（拓扑 ← 人的决策 / 登记 ← 代码与磁盘事实） | 新增 |
| knowledge(): 设计顺序跨相位 | 边界 | 设计顺序段为跨相位表述（先拓扑 → 再接触面 → 最后理由），零单相位三步旧句残留 | 修改 |
| knowledge(): 判据知识禁令 | 异常 | 骨架内四原则清单零命中、零「元素有代码 ⇒ error」一类档位判据、零相位名（`initialize` / `implement` 等词零命中）；零值域行 / 零字段形态 / 零诊断词表三条既有禁令断言保留 | 新增 |
| knowledge(): 工具面分层（AC-12 / AC-20 ②） | 正向 | 装配后的骨架含读四件逐名（`archi_search` / `archi_module` / `archi_drift` / `archi_scaffold`）与写两件（`archi_element` / `archi_relation`）；`archi_api` / `archi_generate` 只以「两格例外」措辞在场（与「登记与接触面的写权会话」限定同段）；**「读五件」零命中**（旧并列形态的反向断言） | 新增 |
| knowledge(): 自我定位句 | 边界 | 含「本会话未下发者即不属本相位，MUST NOT 调用」自我定位句；骨架零 `enabled` / 零 `observations`（AC-12 的既有两禁） | 新增 |
| 模块 doc 面改口 | 异常 | `include_str!("archi_knowledge.rs")`：模块 doc 含「两格例外」措辞、零「第三个写工具」旧句；`SKELETON` 的 doc 段清单与骨架实际段数一致（段名逐项对拍，零漏列） | 修改 |
| 体量双门限 | 边界 | 骨架字节与全文字节的精确值与门限按**重测值**同批冻结（两处 `assert_eq!` + 三处门限文案同步）；超限只压缩同段冗余——MUST NOT 抬门限恢复语法教学（既有断言式保留） | 修改 |
| build(): 目录段零改动 | 保留 | 目录追加段（两处派生目录）与 `<>` 占位符禁令逐字不变；`knowledge()` 是 `build(SKELETON).ok()` 的纯函数零 IO | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`include_str!("archi-knowledge.md")` 取编译期内嵌同一份字节（禁测试内第二份文本）；模块 doc 面用 `include_str!("archi_knowledge.rs")` | 全部用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/archi-knowledge.md -> packages/desktop/src-tauri/crates/infra/agent/src/archi_knowledge_test.rs

<!-- `Backend.Infra.AgentRuntime` 是 `api = none`（接口未写），无契约面；本文件是 `include_str!` 的正文（数据面），条目只取 design.md 的 C8 正文与 AC-20 ② 的登记（工具面按可用面分层、两格例外、自我定位句）。 -->

骨架正文是**跨相位注入的产品文本**：它不参与编译与判定（删漏不会红，R-13），故正文每一处口径都配一条反向断言——旧口径（「读五件」并列、`archi_api` / `archi_generate` 与读件同列）必须逐词离场。

#### 待测功能

- 工具面段: 读四件 + 写两件的分层表述（`archi_search` 发现 / `archi_module` 定位 / `archi_drift` 漂移读数 / `archi_scaffold` 词典 + `archi_element` / `archi_relation`）
- 两格例外: `archi_api`（三动作）与 `archi_generate`（生成物重生成）限定在登记与接触面的写权会话，不当成「全相位可用」
- 自我定位句与禁用词: 「本会话未下发者即不属本相位，MUST NOT 调用」；零相位名 / 步名 / 零 `enabled` / 零 `observations` / 零「读五件」
- 既有五段内容零改写: 三资产分工 / 拓扑与登记两层 / 设计顺序 / 三条不可越界 / 留给判断

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 工具面：读四件逐名 | 正向 | 正文含 `archi_search` / `archi_module` / `archi_drift` / `archi_scaffold` 四名，且各带一句「何时用」语义（发现 / 定位 / 漂移读数 / 词典，按词断言不做整句匹配） | 新增 |
| 工具面：写两件 | 正向 | 含 `archi_element` / `archi_relation` 两名与「参数面即字段清单」「坏文本零落盘」两句；含「MUST NOT 手拼 TOML」与手改出口句（改完 `archi_module` 自查 `file:line`） | 新增 |
| 两格例外限定 | 异常 | `archi_api` / `archi_generate` 出现在「两格例外」段内且同段含「登记与接触面的写权会话」限定；正文零「读五件」（旧并列形态的反向断言）、零「接口面草稿用 `archi_api`」式的无条件指路（指路句必须带「该工具只在已下发它的会话可用」） | 修改 |
| 自我定位句与禁用词 | 边界 | 含「本会话未下发者即不属本相位，MUST NOT 调用」；正文零相位名（`initialize` / `dev-design` / `implement` 等）、零步名（`ArchiCheck`）、零 `enabled`、零 `observations`、零「四原则」档位判据 | 新增 |
| 五段内容零改写 | 保留 | 「三资产分工」「拓扑与登记两层」「设计顺序（跨相位）」「三条不可越界」「留给判断」五段正文逐字不变（本变更只改工具面段与段首禁令，五段是既已定稿面） | 保留 |
| 单行 / 体量形态 | 边界 | 骨架非空、`trim_end` 后字节数落在重测门限内；零代码围栏（``` ）、零裸 TOML 行（`[element.`）——正文是散文不是示例集 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`include_str!("archi-knowledge.md")` 真实文本（与 `knowledge()` 消费同一份字节，禁测试内第二份副本） | 全部用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/mount_test.rs

<!-- `Backend.Infra.AgentRuntime` 是 `api = none`（接口未写），无契约面；条目只取 design.md 的 C8 / 修改文件表（★ 行）与 AC-20 ① 的登记：三处工具描述与判据面同向、参数面零变化。 -->

★ 本变更新增的**承载面断言家**（提案「测试文件」表 ★ 行）：三处工具描述是判据面的同向投影——判据面变了，旧口径必须整句离场（R-13：散文删漏不会红）。本文件的断言对象是 `ToolDefinition.description`（`lookup(ARCHI_*_TOOL)`），参数面与注册表项数是**零变化的反向锚**。

#### 待测功能

- archi_api 描述: 冷启动句由 `artifacts.enabled = false` 改为「无启用前置：无 schema ⇒ 每个 `api = declared` 元素各一条 `schemaMissing`，`warn` 不阻断」
- archi_drift 描述: 删「`gate` 全 `off` 时 `unmatchedFiles` 是常态」整句，改为「归属面覆盖全部 `path` 非空元素（`gate` 不参与匹配）、`unmatchedFiles` 只剩真无主；`errors` / `warnings` / `apiFindings` 非空即逐条修」
- archi_scaffold 描述: `bootstrap` 指路限定到已下发 `archi_api` 的会话（两格例外）
- 参数面与注册表零变化: `action` 三值 / `required` / `scope` 三值 / `kind` enum / 工具名常量 / `build_registry` 项数逐字不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| archi_api 冷启动句 | 正向 | 描述按 `。` 切句后，含 `schemaMissing` 的那一段同时含「`api = declared`」与「不阻断」；反向断言：描述内 `enabled` 零命中、「不等于零问题」零命中、`artifacts.enabled` 零命中 | 修改 |
| archi_api 落位与尾句 | 边界 | 下标单调 `两轴事实 → bootstrap → 第一步 → 生成物三类 → schemaMissing`（末位判定句 `（先修模型）` 不动）；`schemaMissing` 段落在诊断收尾句之前、不越位 | 修改 |
| archi_drift 归属与读数句 | 正向 | 描述含「归属面覆盖全部」「`unmatchedFiles` 只剩真无主」「`errors` / `warnings` / `apiFindings` 非空即逐条修」「`warn` 档不阻断」四要素；反向断言：「`gate` 全 `off` 时 `unmatchedFiles`」零命中、「常态不是错误」零命中 | 修改 |
| archi_drift 保留三句 | 保留 | 「恒全量、零写盘」「`files` 只在排查归属问题时用」「`durationMs` 让重复调用的浪费可见」三句逐字保留（描述改面不许顺手删读数口径） | 保留 |
| archi_scaffold bootstrap 限定 | 正向 | 描述含「`bootstrap`」指路句与「只在已下发它的会话（登记与接触面的写权会话）可用」限定；该限定与指路句同句或紧邻（拆到两段即红——读者会把 `archi_api` 当全相位可用） | 新增 |
| 参数面与注册表零变化 | 边界 | `archi_api`：`action` enum 三值 `["check","bootstrap","link"]`、`required == ["action"]`、`element` / `from` / `to` / `name` 均 string；`archi_drift`：`scope` enum 逐值 = `DRIFT_SCOPES`、`required == []`、属性键集恰 `["scope"]`（零 `mode` / 零 `root`）；`archi_scaffold`：属性键集恰 `["kind"]`；`build_registry` 项数与工具名常量集合逐字不变 | 保留 |
| 单源与单行形态 | 保留 | 三处描述的 `lookup` 与下发路径同源（清单与执行体零第二份）；`archi_scaffold` 描述单行散文（零换行 / 零代码围栏 / 零裸 TOML 行）逐字保留 | 保留 |
| 描述面零项目专用命令 | 保留 | 全 `registry()` 描述零 `pnpm` / `cargo run` / `api:export` / `archi-api-gen`（产品通用文本纪律，本变更不破） | 保留 |
| 旧口径整面离场（兄弟描述零波及） | 异常 | 对 `registry()` **全量**描述做反向断言：`artifacts.enabled` / `enabled = false` /「接口面未启用」/「不等于零问题」/「`gate` 全 `off` 时」/「常态不是错误」六串零命中（不只三处目标描述——兄弟描述函数误改或被顺手回填即红）；三处旧句（`artifacts.enabled = false` 冷启动句、`gate` 全 `off` 的 `unmatchedFiles` 常态句、无限定的 `bootstrap` 指路）逐句零命中，且旧句回填即用例失败；`mount.rs` 内旧串仅在三处目标描述内出现、零第二份副本 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`lookup` / `registry()` 读真实静态表（`ToolDefinition` 是编译期数据，零 IO、零会话）；`DRIFT_SCOPES` 取真实常量作词表期望 | 全部用例 |
| 源码文本 | `include_str!("mount.rs")` 真实文本 | 单源锚与「描述文案不在第二处重复」 |

### packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool_test.rs

agent 侧的第二个驱动面：`archi_drift` 工具改三字段 `CheckInput`，`archi_api` 的 `check` 动作自建 `ElementFacts` 传给 `api::findings`。

#### 待测功能

- archi_drift 工具: `CheckInput { root, change: None, cancel }`（恒全仓、无 change 上下文）
- archi_api 的 check 动作: `ElementFacts::build(root, elements, &[])` 传入 `api::findings`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| archi_drift：三字段构造 | 正向 | 工具响应（`scope = summary`）在场且报告 `change == None`；`include_str!("archi_tool.rs")` 内 `mode:` / `ArchiDriftMode` 零命中 | 修改 |
| archi_drift：读数面零模式 | 边界 | `summary` / `entries` / `files` 三 scope 的响应零 `mode` 键、零 `observations` 键、零 `scan.changedFiles` 键（与 `archi_drift_view` 同源） | 修改 |
| archi_api check：facts 传参 | 正向 | 夹具：有代码元素的一处类型缺失 ⇒ 响应含 `apiMissing` 且其档位按 `has_code == true` 落 `error`（反证未传空 `facts`：传空集合会得 `warn`） | 修改 |
| archi_api check：空 `unresolved` | 边界 | `ElementFacts::build(root, &elements, &[])` ⇒ 三 scope 响应与命令面同源（同模型同根逐字段相同，除 `timestamp`） | 新增 |
| 模型脏早退 | 异常 | 模型结构错 ⇒ `ensure_model_clean` 早退 `Err`（既有行为零改） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（数据文件为真实进程边界） | 零 mock：真实 `TempDir` 落模型 + schema + 源文件；工具层直接调 `check` / `api::findings` | 全部用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/sdk/preclose.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/preclose_test.rs

收口自检的 `CheckInput` 去 `mode` / `changed`；`changedAssets` / `touched` 两条判定逐字保留。

#### 待测功能

- 收口自检: `CheckInput { root, change: None, cancel }`（三字段）
- changedAssets / touched: `assets_hash` 与写面触碰判定零改动
- fail-open 三面（提案「测试文件」表 `preclose_test.rs` 行）: 任何 `CheckError` / 任务 `JoinError` ⇒ `SystemNotice{subtype: "archi_preclose_skipped", payload: {reason}}` + 引擎日志，**照常收口**——notice 面、不改 `TurnDone` 的 `subtype` / `is_error`、不可阻断收敛三面逐字不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 收口自检三字段 | 正向 | 触碰模型 / 契约资产后自检返回含 `archi` 段（报告逐字段与命令面同源，除 `timestamp`）；`include_str!("preclose.rs")` 内 `mode:` / `ArchiDriftMode` 零命中 | 修改 |
| changedAssets 判定 | 保留 | `assets_hash` 前后不同的判定与 `touched` 布尔逐字不变（两分支各一夹具） | 保留 |
| 零触碰即零报告 | 边界 | 未触碰且资产未变 ⇒ 零 archi 段、零报告落盘（既有短路保留） | 保留 |
| fail-open ①：notice 面 | 异常 | 架构域配置非法（`drift::check` 返回 `CheckError`）⇒ 事件流恰一条 `SystemNotice`、`subtype == "archi_preclose_skipped"`、`payload.reason` 含成因（`unknownKey`），引擎日志落「收口自检失败」一行；起手哈希缺席（起手任务失败）⇒ 静默早退零事件；`JoinError` 臂不造人为崩溃——以「两个 match 臂共用同一 `archi_preclose_skipped` 常量」的源码锚（`include_str!("preclose.rs")`，常量为两臂共用、零第二份字面量）覆盖 | 修改 |
| fail-open ②③：不改 `TurnDone` 且不可阻断收敛 | 异常 | 触发面（T1 / T2 命中）与失败面（`CheckError`）两形态的事件种类集合 ⊆ `{SystemNotice}`——零 `TurnDone`（其 `subtype` / `is_error` 不被本钩子改写）、零 `api_error`、零新增事件词汇；`before_done` 三臂（成功 / `CheckError` / 起手缺失早退）一律正常返回（返回 `()`、零 `Err` 上抛）；receiver 先行关闭（sender 丢弃）仍不 panic、不阻断收敛；`payload` 不回灌模型（零 `Message` / `MessageDelta` 事件、零历史追加） | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：真实 `TempDir` 落模型与资产，`assets_hash` 真实计算 | 全部用例 |

### packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view.rs -> packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_drift_view_test.rs

三 scope 投影随报告面收缩：删 `mode` / `counts.observations` / `scan.changedFiles`，`bySeverity` 改读进程内档位。

#### 待测功能

- drift_summary(): 键集去 `mode` / `counts.observations` / `scan.changedFiles`；`bySeverity` 两值（`warn` / `error`）按 `finding.tier` 计数
- drift_entries() / drift_files(): 零 `observations` 注入；三 scope 层级不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| drift_summary(): 键集 | 正向 | summary 顶层零 `mode` 键；`counts` 零 `observations`；`scan` 零 `changedFiles`；其余键（`modelHash` / `model` / `status` / `counts` 的 `errors` / `warnings` / `suppressed` / `apiFindings`）逐字保留 | 修改 |
| drift_summary(): bySeverity 读 tier | 边界 | `bySeverity` 恰 `{warn, error}` 两键且计数和 = `apiFindings.len()`；夹具含「kind = `apiMissing` 但 tier = `warn`」的条目 ⇒ 计入 `warn`（反证「按 kind 重算」会误计） | 修改 |
| drift_entries(): 零 observations | 异常 | entries scope 响应零 `observations` 键；`errors` / `warnings` / `suppressed` / `apiFindings` 四段在场且条目字段逐字 | 修改 |
| 三 scope 层级 | 保留 | `summary ⊂ entries ⊂ files` 的字段包含关系与既有断言逐字保留；空报告 / 超大报告（>1000 条目）两形态 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：`ArchiDriftReport` 由结构体字面量构造（投影函数的显式入参），`serde_json` 直出 | 全部用例 |

### packages/desktop/src-tauri/src/commands/archi/mod.rs -> packages/desktop/src-tauri/src/commands/archi/mod_test.rs

<!-- Backend.Shell 是 api = none，无契约面；条目取自 design.md「公共函数 / API」表（`archi_drift` 命令面未列，故按「修改文件」表 + AC-9 / AC-13 登记）。 -->

命令面收口：`archi_drift(root)` −1 参、`archi_drift_inner(root)` 零 `mode` 零 vcs；`archi_api_check` 出参四键。

#### 待测功能

- archi_drift(): `root: String`（`mode` 退役）
- archi_drift_inner(): `root: &Path`（零 `mode`、零 vcs）
- archi_api_check_inner(): 出参四键（无 `enabled`）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| archi_drift_inner：零 vcs 与零模式 | 正向 | 真实 `TempDir` 模型 + 源文件 ⇒ 一次调用成功、报告 `change == None`、`version == 4`；装配面零 `ArchiveVcsPort`（`include_str!("mod.rs")` 内 `ArchiveVcsPort` / `ProcessArchiveVcs` / `mode` 形参零命中） | 修改 |
| archi_drift：root 校验前置 | 异常 | 非法 root（不存在 / 非绝对）⇒ `Err` 且**零判定**（零报告落盘、零扫描）——校验在 `spawn_blocking` 之前 | 保留 |
| archi_drift：offload 形态 | 边界 | 命令为 async + `spawn_blocking`（既有 `assert_offloaded` 形态保留）；单参签名（旧两参调用即编译失败） | 修改 |
| archi_api_check_inner：四键 | 正向 | 出参 `serde_json::to_value` 键集恰 `["meta","mismatched","orphaned","missing"]`（`enabled` 零命中）；三列读数与 `artifact_check` 逐字一致 | 修改 |
| 与门禁同源 | 组合 | 同一 root 的 `archi_drift_inner` 与 `runner_test` 的 runner 产出逐字段相同（除 `timestamp` / `change`）——两个驱动面同源的可执行锚 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（数据文件为真实进程边界） | 零 mock：真实 `TempDir`；`spawn_blocking` 走真实 runtime（既有 `assert_offloaded` 形态） | 全部用例 |

### packages/desktop/src-tauri/src/commands/change_flow/mod.rs -> packages/desktop/src-tauri/src/commands/change_flow/mod_test.rs

<!-- Backend.Shell 是 api = none，无契约面；条目取自 design.md「修改文件」表未列本文件（属机械随动）与 AC-8 / AC-9 的登记：真件全链的报告体与 initialize 四节点。 -->

真件全链是**跨模块组合用例的入口模块**（链路方向：`change_flow::start` → `orchestration::walker` → `infra/archi::runner` → `core/archi::drift::check`）：它一次跑通相位表、门禁步、报告落盘与 DB 记账，是「四处挂载 + 报告 `version 4` + 零模式轴」唯一端到端可执行面。

#### 待测功能

- initialize 四节点: `clean` / `static_check` / `archi_check` / `test_execution` 逐位（门禁步在 static 与 test 之间）
- 报告落盘真件: 报告写 worktree 的 `reports/archi/`（与 baseline 树分树隔离），报告体 `version = 4`、`change` = change 名、零 `mode` / `base` / `scan.changedFiles`
- 组合根装配: `LocalArchiCheck::new()` 真实注入（`RecordingArchiRunner` 假件断言三参调用面）
- 检查步的四条结论路径: `Terminal` 阻断（initialize）/ `FeedbackLoop` 升格（dev-design / code-analyze / implement）/ runner `Err` 透传 / 三种非绿结论（`skipped` / `Stopped` / 截断）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| initialize 节点序 | 正向 | 绿走后 `list_run_nodes` 的 initialize 词序恰 `["clean","static_check","archi_check","test_execution"]`；initialize 先于 proposal 路由（表头先行） | 保留 |
| 架构报告真件落盘（零模式轴） | 组合 | worktree `reports/archi/` 恰一份 JSON：根级零 `mode` / `base`，`scan` 零 `changedFiles`，`version == 4`，`change == CHANGE`（`archi_check` 经 runner 走真实判定域） | 修改 |
| 四处挂载的组合根分派 | 组合 | 假 `RecordingArchiRunner` 记录 `(root, name)` 两值（取消信号不记账）：requirement 工作流的 run 命中 `initialize`（`Terminal` 一臂）+ `dev-design` / `implement`（`FeedbackLoop` 两臂）；test-only 工作流的 run 命中 `code-analyze`（`FeedbackLoop`）——两条工作流各一 fixture，四处挂载全部覆盖 | 修改 |
| 检查在 worktree 内执行 | 保留 | baseline 报告树与 `exec-outputs` 落 worktree 内（不写主仓）；静检 / 测试执行两缝走真实注入 | 保留 |
| 相位记账零波及 | 保留 | `PhaseRecord` / `RunNodeRecord` 的 verdict 与 audit 行逐字不变；vcs 缝仍被 mutation / 归档臂使用（`LocalToolSteps` 的 vcs 字段保留） | 保留 |
| initialize 的 `Terminal` 一臂：失败即停与 `Err` 透传 | 异常 | 假 `RecordingArchiRunner` 返回 `passed = false` + `diagnostics` ⇒ run 以失败收敛、`proposal` 及之后零 run 节点、审计行 `archi_check passed=false` 在案、报告仍落盘（不因门禁红而半写）；runner 返回 `Err` ⇒ 步失败透传（`err_string` 形态，审计不入 pass）、run 失败面不吞错；两形态均零「继续跑下一相位」 | 新增 |
| `FeedbackLoop` 一臂：诊断注入与升格上限 | 异常 | implement（及 dev-design / code-analyze）的 `ArchiCheck(FeedbackLoop{3})` 失败 ⇒ 诊断逐字注入同一 executor 会话、未越「重开新会话」；同一 `ARCHI_FEEDBACK_LIMIT` 次（3）仍红 ⇒ 升格为相位失败（既有反馈边计数语义，零新增退出码）；注入文本含 `outcome.diagnostics` 逐字且本层零新增文案 | 新增 |
| 检查步的三种非绿结论 | 边界 | 无模型 ⇒ 报告 `status = skipped`、`diagnostics` 逐字「未检查（无模型）」、`passed = true`（真件全链仍算绿——「没检查」不得读成「检查过了没问题」）；`cancel` 置位 ⇒ `fault = Stopped`、`report_ref = None`，节点与台账沿用既有口径（不落失败审计）；报告超长 ⇒ 反馈文本按 `MAX_REPORT_CHARS` 截断并带 `TRUNCATED` 尾注，审计行 `archi_check passed=…` 不受截断影响 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| DB（进程边界） | 既有 `TestDb` 真实临时 sqlite 种子（`seed_change` / `seed_change_full`），不替身 store 实现 | 相位记账与前置校验 |
| vcs（进程边界） | 既有 `run_git` 真实 git 仓（temp root），不替身 | worktree 与提交断言 |
| archi runner（被测 API 的注入依赖） | 既有 `RecordingArchiRunner` 捕获式替身（`calls` + 可编程错误面）注入组合根；报告真件用例改用真实 `LocalArchiCheck::new()` | 分派与真件两族 |

### packages/desktop/src-tauri/src/bindings/mod.rs -> packages/desktop/src-tauri/src/bindings/mod_test.rs

<!-- Backend.Shell 是 api = none，无契约面；条目取自 design.md「路由 / API 设计 · bindings:export 的差异类目」表与 AC-13 / AC-6 的登记。 -->

绑定面是 AC-13 的机械锚：`DTO_TYPES` 净减 3、类型与键集差异恰六项类目，`ArchiApiFinding.tier` 不出线。

#### 待测功能

- DTO_TYPES: 净减 3（`ArchiDriftObservation` / `ArchiDriftMode` / `ArchiObservationKind`），零新增
- 出线类型与键集: `ArchiDriftKind` 七值、`ArchiApiCheck` 四键、`ArchiDriftReport` 三键离场、`ArchiScanReport` 两键离场、`ArchiApiFinding` 六键

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| DTO_TYPES 净减 3 | 正向 | 三个退役名在清单内零命中；清单长度 = 改前 − 3；首锚 / 末锚与既有在册项逐字不变 | 修改 |
| ArchiDriftKind 七值 | 正向 | 生成面枚举七值且线格式词与 `as_str` 逐值相同；前五值序不变 | 修改 |
| ArchiApiCheck 四键 | 异常 | 生成的类型面 `enabled` 零命中；`archiApiCheck` 命令返回类型键集四键 | 修改 |
| 报告三键与扫描两键离场 | 异常 | `ArchiDriftReport` 生成面零 `mode` / `base` / `observations`；`ArchiScanReport` 零 `mode` / `changedFiles` | 修改 |
| tier 不出线 | 边界 | `ArchiApiFinding` 生成面键集恰六键（零 `tier`）；`ArchiDriftMode` 类型在生成面零定义 | 修改 |
| 生成物幂等（半可测） | 保留 | 重跑 `bindings:export` 后 `bindings.ts` / `bindings.zod.ts` 的差异恰为上述六类类目（字节级幂等见不可测试项 1） | 修改 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock（生成物为真实进程边界） | 零 mock：读真实生成物文本与 `specta` 类型注册表（既有形态） | 全部用例 |

### packages/desktop/src/lib/ipc.ts -> packages/desktop/src/lib/ipc.test.ts

<!-- `Desktop`（`packages/desktop/src/`）是 `api = none`（接口未写），无契约面；条目只取 design.md「路由 / API 设计 · bindings:export 的差异类目」表与 AC-6 / AC-9 / AC-13 的登记（生成绑定的 DTO 类型面）。 -->

生成绑定是**跨端唯一边界**（`bindings:export` 产出、MUST NOT 手改）：本文件用 `resultSchemas.archiDrift` / `argsSchemas.archiDrift` 把「报告键集 / 词表 / 命令形参」变成可执行断言——这是 AC-6 / AC-9 / AC-13 在前端的可执行面（字节级幂等仍归静态门）。

#### 待测功能

- resultSchemas.archiDrift: 根级十二键（`mode` / `base` / `observations` 已离场）、`model` / `scan` 各五键、条目六键
- ArchiDriftKind 词表: 七值（两新值末位）、`unfulfilledDeclaration` / `unusedDeclaration` 可被条目 `kind` 接受
- `archiApiCheck` 结果面: 四键（`enabled` 零命中）
- `archiDrift` 形参面: `argsSchemas.archiDrift.shape` 键序恰 `[root]`（`mode` 离场）
- ArchiObservationKind / ArchiDriftMode: 生成面零定义（类型离场）

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| archiDrift 根级十二键 | 正向 | 全字段夹具 `safeParse` 成功；`Object.keys(report)` 长度 12 且逐名 = `version` / `timestamp` / `root` / `change` / `modelHash` / `model` / `scan` / `errors` / `warnings` / `suppressed` / `apiFindings` / `status`；嵌套面计数 model 5 / scan 5 / 条目 6 / 命中点 4 / 结构诊断 5 | 修改 |
| 三键离场（反向断言） | 异常 | 夹具带 `mode` / `base` / `observations` 任一键 ⇒ `strictObject` 判失败（多余键被拒）；`scan.changedFiles` 同判；`apiFindings[].tier` 同判（进程内档位不出线） | 修改 |
| ArchiDriftKind 七值 | 正向 | 条目 `kind` 逐值取七词各 `safeParse` 成功；`undeclared_dependency` 一类词外值即失败；两新值（`unfulfilledDeclaration` / `unusedDeclaration`）在 `errors[]` 与 `warnings[]` 两段都合法（P3 两档同词） | 修改 |
| archiApiCheck 四键 | 异常 | `resultSchemas.archiApiCheck` 四键夹具成功；带 `enabled` 的旧报文 ⇒ 判失败（`strictObject` 拒绝）；类型面 `ArchiApiCheck` 的 `enabled` 零命中 | 修改 |
| archiDrift 形参面 | 边界 | `argsSchemas.archiDrift.shape` 键序恰 `["root"]`（`mode` 零命中）；`parameters: {}` / `{}` 与 `{ root }` 两形态的合法性逐条对拍（既有形态保留） | 修改 |
| 两种退役类型零定义 | 边界 | `bindings.zod.ts` / `bindings.ts` 文本内 `ArchiObservationKind` / `ArchiDriftMode` 零命中；`resultSchemas` / `argsSchemas` 无同名 getter（与 `bindings/mod_test.rs` 的 `DTO_TYPES` 净减 3 同源） | 新增 |
| 既有 IPC 骨架零漂移 | 保留 | 键遍历面 / 参数面本地拒绝 / 结果面漂移上报 / Channel 信封 / 表项 getter 六组既有断言逐字保留（本变更只换 DTO 面，不碰包装层） | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke` 与 `Channel`（进程边界） | 既有 `vi.mock` + `invokeMock` / `ChannelMock` / `AccessorChannelMock` 三替身；`bindings.ts` / `bindings.zod.ts` / `ipc-drift.ts` 一律真实组合（替身化即绕开被测对象） | 全部用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/lib/drift-marks.test.ts

本模块接口面**留白**（schema 在盘、零 op / 零类型）⇒ 待测功能退回 `design.md`「公共函数 / API」表本文件行。取数面由 `observations[]` 改 `errors[] ∪ warnings[]`：只读错误桶会漏掉三条降级档的灰虚线。

#### 待测功能

- driftMarks(): `unfulfilled` 取数改 `errors[] ∪ warnings[]` 两段的 `kind === 'unfulfilledDeclaration'`；`suppressed[]` → `exempt`；冲突取 `unfulfilled`

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| driftMarks(): `errors[]` 命中 | 正向 | `errors[]` 一条 `unfulfilledDeclaration` ⇒ 该 `(from,to)` 边 `mark = 'unfulfilled'`、`reason = null`；节点标记不派生 | 修改 |
| driftMarks(): 仅 `warnings[]` 命中 | 异常 | `errors[]` 空、`warnings[]` 一条 `unfulfilledDeclaration`（三条降级档之一）⇒ 该边**仍**灰虚线（反证「只读 `errors[]`」会漏；取数层 MUST NOT 区分三档） | 新增 |
| driftMarks(): 两段各一条 | 组合 | 两段各命中一条不同元素对 ⇒ 两条边皆灰虚线；同一元素对两段都命中 ⇒ 只一条边（集合去重） | 新增 |
| driftMarks(): `observations` 零引用 | 异常 | 报告夹具删 `observations` 字段（`TS` 类型层即不可读）；源码锚 `include_str!("drift-marks.ts")` 内 `observations` 零命中（doc 同步改口） | 修改 |
| driftMarks(): `suppressed[]` 与冲突 | 保留 | `exempt` 三段取数（`reason` 空串如实透传）、同一元素对同时命中两段时取 `unfulfilled` —— 既有断言逐字保留 | 保留 |
| driftMarks(): 纯函数与规模 | 边界 | 不改写入参、两次调用深相等；1000 条 `errors` + 1000 条 `warnings` + 1000 条 `suppressed` + 1000 条边 ⇒ 正确标记且不爆时；畸形报告（越集 `kind` / 空串 FQN / 缺字段）降级为零标记 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| 无 mock | 零 mock：内联报告夹具 + `ArchiGraph` 字面量；纯函数零 IO、零 `invoke` | 全部用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/hooks/use-archi-drift.test.ts

<!-- 本模块接口面留白 ⇒ 待测功能取自 design.md「公共函数 / API」表本文件行。 -->

#### 待测功能

- useArchiDrift(): `(root: string | null)`（−1 参）；`loadedKey` 改 `${root}`；`commands.archiDrift(root)` 单参

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| useArchiDrift(): 挂载即取数 | 正向 | 挂载后 `invoke('archi_drift', { root })` 恰一次（参数面**只有 `root`**，零 `mode`）；报告落地 | 修改 |
| useArchiDrift(): root 变化 | 正向 | root 换值 ⇒ 以新 root 重发、`loadedKey` 变 `${newRoot}`、丢弃旧根迟到应答（旧报告不冒充本次结论） | 修改 |
| useArchiDrift(): 无根与失败 | 边界 | `root === null` ⇒ 零 invoke、四状态清零；失败 ⇒ `report = null` + `error` 行内保留（不阻断图渲染）；失败后刷新成功 ⇒ 错误面清空（不粘滞） | 保留 |
| useArchiDrift(): 三触发与返回面 | 边界 | 手动 `refresh` 累计调用（不去重）、渲染后一个宏任务窗口零新增（零 watch 零轮询）；返回四键（`report` / `loading` / `error` / `refresh`）且 `refresh` 引用稳定；卸载后回写前取消 | 保留 |
| useArchiDrift(): 畸形 / 旧报文零本地判定 | 异常 | `invoke` 解析为带 `mode` / `observations` / `scan.changedFiles` 三键的旧报文、或缺 `errors` / `warnings` 的残报文 ⇒ hook 零崩溃、原样落地（`report` 与 `loadedKey` 同源），不读 `observations`、不派生标记、不补默认值（源码锚 `include_str!("use-archi-drift.ts")` 内 `observations` / `mode` / `changedFiles` 三词零命中）；reject 与畸形报文两形态下画布退回零标记图（`report` 为 `null`，或经 `drift-marks` 降级为零标记），行内 `error` 不阻断图渲染 | 新增 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke`（进程边界） | `vi.mock('@tauri-apps/api/core')`（既有 `invokeMock` 形态），断言命令名与参数面 | 全部用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/hooks/use-archi-api-check.test.ts

<!-- 本模块接口面留白（schema 在盘、零 op / 零类型）⇒ 待测功能退回 design.md 的 C10 与「路由 / API 设计」表；本文件不被公共 API 表列签名，条目只锚 AC-13 的登记（出参无 `enabled` 的取数断言）。 -->

`useArchiApiCheck` 是契约面板的唯一取数点：`ArchiApiCheck.enabled` 退役后，hook 对四键 DTO 的透传与三触发纪律必须逐字不变——`enabled` 一旦回到取数面，面板就会重新长出「接口面未启用」分支（AC-13 的组件侧反证）。

#### 待测功能

- useArchiApiCheck(): 出参 `check` 为四键 `ArchiApiCheck`（`meta` + 三列，零 `enabled`），三触发（挂载 / `root` 变化 / `refresh()`）
- 无根与失败面: `root === null` 零 invoke、失败清旧数据只落行内 `error`、迟到应答不回写
- 返回面与形态: 四成员键集、`refresh` 引用稳定、超大差异纯透传

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 四键 DTO 透传 | 正向 | 挂载后 `invoke('archi_api_check', { root })` 恰一次；`result.current.check` 与四键夹具深相等（`meta` + `mismatched` / `orphaned` / `missing`）；`Object.keys(check)` 长度 4（零 `enabled`） | 修改 |
| `enabled` 零进入 | 异常 | 夹具带 `enabled` 不会被 hook 读取（`check.enabled` 在类型面不存在即编译失败；源码锚 `include_str!("use-archi-api-check.ts")` 内 `enabled` 零命中）；「接口面未启用」一类文案零命中 | 新增 |
| 三触发 | 保留 | `root` 变化以新 root 重发；`refresh()` 重发（载荷同 root，loading 期间为 true）；`root === null` 零 invoke 且四成员复位；由值转 null 清空上一轮结果 | 保留 |
| 失败与竞态 | 保留 | 失败 ⇒ 旧数据清空只落 `error`（不阻断面板渲染）；迟到应答不回写；卸载后不写状态 | 保留 |
| 规模与边界 | 边界 | 三列空数组 / 单元素 / 超大列表（>1000）/ 特殊字符路径纯透传（无重排、无深拷贝语义变化）；零 watch 零轮询 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke`（进程边界） | 既有 `vi.mock` + `invokeMock`（按命令名 `archi_api_check` 分发 fixture，记录调用序列与载荷） | 全部用例 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/components/architecture-panel.test.tsx

<!-- 本文件在接口面留白范围内、且 design.md「公共函数 / API」表未列其签名 ⇒ 条目只锚「修改文件」表与 AC-13 的登记（调用点 −1 参、`mode` 保留）。 -->

#### 待测功能

- ArchitecturePanel(): 漂移取数调用点改 `useArchiDrift(root)`；`mode: CanvasMode` 入参保留（只承载写入口门控）
- 标记合并: 报告 → `driftMarks(report, graph)` 单行合并，失败降级零标记图

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 取数调用面 | 正向 | 挂载后面板发出 `archi_drift` invoke 参数恰 `{ root }`（零 `mode`）；`archi_graph` 与既有取数面零变化 | 修改 |
| `mode` 入参保留 | 边界 | 传入 `mode = 'incremental'` 与 `'full'` 两形态：写入口门控（改档能力）随之变化，但**取数参数不变**（反证 `mode` 未被误当取数键） | 修改 |
| 灰虚线合并 | 组合 | 报告含 `warnings[]` 的 `unfulfilledDeclaration`（降级档）⇒ 画布该边灰虚线（端到端：hook → drift-marks → 画布）；节点标记零派生 | 新增 |
| 漂移失败降级 | 异常 | `archi_drift` reject ⇒ 行内提示 + 零标记图（图本身照常渲染）；`root === null` ⇒ 零 invoke | 保留 |
| 空模型早退 | 边界 | 模型为空 ⇒ 早退提示分支、零画布、零漂移标记 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke`（进程边界） | 既有 `vi.mock` 按命令名分发的 `invokeMock` | 全部用例 |
| `@xyflow/react`（渲染环境缺口） | 既有 mock（环境缺口而非业务替身） | 画布断言 |

### packages/desktop/src/views/architecture/ -> packages/desktop/src/views/architecture/components/dashboard/contract-panel.test.tsx

<!-- 本文件在接口面留白范围内、且 design.md「公共函数 / API」表未列其签名 ⇒ 条目只锚「修改文件」表与 AC-13 的登记（删 `enabled` 分支）。 -->

#### 待测功能

- ContractPanel(): 零 `enabled` 分支；冷启动态由判据轴（`schemaMissing` / `docMissing`，来自 `archi_drift`）呈现
- 三列呈现: `mismatched` / `orphaned` / `missing` 逐列不变

#### 用例

| 测试对象 | 路径类型 | 测试条件 | 迭代类型 |
|---------|----------|----------|----------|
| 零 `enabled` 分支 | 异常 | 四键夹具（无 `enabled`）⇒ 面板正常渲染三列；`include_str!("contract-panel.tsx")` 内 `check.enabled` 与「接口面未启用」文案零命中（零 `enabled` 分支，不是对字面量的全文禁词） | 修改 |
| 冷启动态 | 正向 | `missing` 非空（如只 `INDEX.toml`）⇒ 逐条列出、不渲成空面板（既有 `enabled = false` 用例按新口径改写：删 `enabled` 字段、断言不变） | 修改 |
| 零二次取数与零重算 | 边界 | 面板只读 `archi_api_check` 一次（零二次 invoke）；判据读数不重算（`schemaMissing` / `docMissing` 由 `archi_drift` 呈现，本组件零本地判定） | 新增 |
| 三列边界 | 边界 | 三列全空 / 各含一条 / 超大列表（>1000）/ 含特殊字符路径 | 保留 |

#### Mock策略

| Mock主体 | Mock方案 | 应用场景 |
|---------|----------|----------|
| `@tauri-apps/api/core` 的 `invoke`（进程边界） | 既有 `vi.mock` 按命令名分发 | 全部用例 |

---

## 不可测试项

1. **`packages/desktop/src/types/generated/**`（生成物逐字节面）**：AC-13 的「`bindings:export` 幂等、差异恰六类类目」中的**字节级幂等**无单元测试面——生成物由 `bindings:export` 重生成、MUST NOT 手改，仓库既有口径也是「review git diff」。可执行的只有键集 / 类型面断言（已落 `packages/desktop/src-tauri/src/bindings/mod_test.rs` 一节）；字节 diff 归桌面端静态门。
2. **`packages/desktop/package.json` 的 `version` +1 patch（AC-16）**：版本纪律常量，仓库无既有版本断言；`src-tauri/tauri.conf.json` 跟随、`src-tauri/Cargo.toml` 不随动同属静态核对。
3. **`.dev-team/architecture/config.json` 的条件新增 `ignore` 条目（AC-14）**：仅当 ① 残余 1 条处置选豁免时新增，属工作区数据而非 crate 代码；`ignore` 的**语法与 reason 必填**校验已由 `drift/config_test.rs` 既有语料覆盖（本变更不改该规则），条目本身（`from` / `to` / `reason` 文本）无单测面。
4. **`packages/desktop/src-tauri/crates/infra/archi/src/lib.rs`（crate 头注释改准）**：零代码改动（「零 vcs（变更集经 port 注入）」→「零 vcs（无变更集概念）」），注释面无单元测试面；`tasks.md` §6 只要求头注释与代码一致。
5. **三份模块文档的措辞面（`Backend/Core/Archi.md` / `Backend/Infra/ArchiRuntime.md` / `Desktop/Views/Architecture.md`）**：文档正文不是可执行判据（「MUST NOT 列导出名」「四原则 / 四处挂载 / 两段取数」等表述由评审与 `archi_api` 的文档面读），无单测面。**资产已在盘并定稿**（核对见文首），不属「契约资产未落盘」。
6. **AC-10 的 release p95 ≤ 3 s**：`crates/core/archi/tests/perf.rs` 能测规模与墙钟量级（debug 构建），但 release 构建下的 p95 需专用测量环境；本相位不登记性能基准，测点与阈值按 AC-10 由执行期在 release 构建下采集。
7. **AC-14 的存量债读数与收口（`reports/` 留痕、① `error` 档为 0、`status = warnings` / `passed = true`）**：这是**工作区测量结果**，`proposal` 明令「MUST NOT 写进 crate 语料、MUST NOT 断言为 0」。可执行面已落 `drift/mod_test.rs` 的三降级夹具（机制正确性）；读数本身归 change `reports/` 与执行期决策。
8. **AC-15 的逐字节 diff（六个 `NN-*.toml` + 13 份 `<叶段>.schema.json` + `.i.*` / `INDEX.toml`）与 `archi_api` 的 `check` 三轴为零**：纯静态门（`git diff --stat` / 生成器重跑 / CLI 三列）。可执行面是 `api/paths_test.rs` 与 `api/mod_test.rs` 的零漂移语料（已登记）。
9. **AC-16 的改动集判据（`git status --porcelain` ⊆ 变更范围清单，另加本 change 目录）**：静态门，无单元测试面。
10. **AC-17 的 spec delta 形态（`specs/` 恰 10 个能力目录、每条 Requirement 带 SHALL / MUST 与 `#### Scenario:`、Module Contract 增量表）**：规格文本的机械校验，归 spec 相位与静态脚本。
11. **`openspec/specs/**` 基线零改动（delta-only）与 `.dev-team/architecture/graph/model/**` 模型零字节**：逐字节静态门；模型零 delta 的可执行面是「零 `archi_element` / `archi_relation` 调用」（`archi_module` 实测 54 元素 / 127 关系在变更前后不变）。
12. **`Backend.Core.Archi` / `Backend.Infra.ArchiRuntime` 契约面（`.schema.json`）的字节不变性**：接口定义是手写真相且本变更零 delta，但它不是被测代码；`report_test.rs` / `runner_test.rs` 只断言 op 行为（`is_identifier` / `is_fqn` / `file_stem`）与模块可见性，字节 diff 归静态门（同第 8 项）。
13. **`packages/desktop/src-tauri/src/commands/archi/mod.rs` 的 `archi_drift` 命令在真实 Tauri runtime 下的 `spawn_blocking` 行为细节**：`mod_test.rs` 只断言 offload 形态与返回值（既有 `assert_offloaded` 形态），真实 IPC 编解码与前端 `invoke` 的端到端链路由前端测试的 `invokeMock` 与手动验证覆盖，不在单测面。
14. **AC-20 ② 的全仓承载面 grep 门与 ③ 的 diff 面**：`artifacts.enabled` / 「gate 全 off」/「读五件」在 `archi-knowledge.md`、三份 planner md 与 `prompts/**` 其余 11 份里的零命中，以及「承载面 diff 只出现在 `mount.rs` / `mount_test.rs` / `archi_knowledge.rs` / `archi-knowledge.md` / 三份 planner md 五处」——两者都是**跨文件静态扫描**（`grep -r` / `git status --porcelain` 面），无单元测试承接。可执行面已落两节：`sdk/mount_test.rs` 的三处描述断言（反向断言在单文件内等价实现「旧句离场」）与 `archi_knowledge_test.rs` 的工具面分层 / 零「读五件」断言；跨 14 份 md 的整面扫描与 diff 面归 tasks §13 的收口核对。
15. **`sdk/mount.rs` 三处描述的 doc 注释面（`archi_api_definition` 的 doc 等）**：doc 注释不参与描述文本（`description` 字段），断言面只覆盖对 agent 可见的 `description`；doc 与正文的一致性由实现相位同批改写 + 代码评审覆盖，无独立单测面。
16. **`packages/desktop/src/types/generated/**` 的生成物字节级幂等（AC-13 的 `bindings:export` 重跑零意外 diff）**：`ipc.test.ts` 与 `bindings/mod_test.rs` 断言的是**键集 / 词表 / 形参面**（可执行面）；「重跑后字节零变化」仍是生成物静态门（同第 1 项口径）。
