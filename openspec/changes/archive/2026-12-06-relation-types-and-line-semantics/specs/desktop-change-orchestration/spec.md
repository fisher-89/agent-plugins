# desktop-change-orchestration Specification（delta: relation-types-and-line-semantics）

## Purpose

门禁反馈的「登记类」字段清单补 `types`：该清单是**登记字段全集**的措辞，本期 `types` 不进任何漂移判据。判据取段（`FixScope` 九值）、`FIX_HINT` 的单常量两段句结构、反馈边分派与有界性全部零改动。

## MODIFIED Requirements

### Requirement: ArchiCheck 步接线与反馈边

Walker SHALL 执行架构漂移门禁步（`StepNode::ArchiCheck` / `ToolCommand::ArchiCheck`，相位序列见 desktop-workflow-write-face「相位定义有序 step 序列与 artifact 清单」），并 SHALL 以**步声明的 `on_fail`** 分派两个执行体（MUST NOT 按相位名判断）：

| 表项声明 | 执行体 | 行为 |
|---|---|---|
| `FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }`（dev-design / code-analyze） | `step_archi_check_feedback` | 违例注入同一 executor 会话修复（契约与登记定稿后立刻闭合），超限升格相位 fail |
| `FeedbackLoop { limit: 3 }`（implement） | `step_archi_check_feedback` | 同上（逐字不变） |
| `Terminal`（initialize 表头） | `step_archi_check_terminal` | 单发一次：`passed` 继续 / `failed` 终态停止 run，零会话、零反馈边 |
| `Escalate` / `None` | —— | 计划图漂移：显式 `Err`（不静默 `Proceed`、不退化为任一执行体） |

该步 SHALL 经 `ArchiCheckRunner` port（定义落 `crates/core/orchestration::port`，实现落 `crates/infra/archi`，见 desktop-archi-gate「ArchiCheck runner port 与报告落盘」）取结论，产出走既有 `ToolStepOutput` 封闭集变体 `ArchiCheck(ArchiCheckOutcome)`；`workflow` 侧 MUST NOT 出现任何 `archi` 依赖或 `archi_check` 字面判据。

分派语义 SHALL 与既有门禁步同型：

- **fault 先于结论**：`ArchiCheckOutcome.fault` 在位时早退——`Environment` → 步节点 `failed` + `Terminal::failed`，`Stopped` → 步节点 `stopped` + `Terminal::stopped`；两臂均 MUST NOT 发起 WorkerAgent 会话、MUST NOT 消耗反馈边计数。架构检查零进程 spawn，故 `fault` 在生产路径上恒 `None`；字段与分派臂保留是为了让 walker 的第四个 runner 与既有三步同形。
- **通过（所有挂载同式）**：`passed = true` → 步节点 `passed`（detail 携状态词与扫描文件数，经既有 `diagnose_brief` 口径截断；**detail MUST NOT 再携 `mode`**）→ 继续下一步（dev-design / code-analyze / implement → evaluator；initialize → test-execution）。
- **不通过 · 反馈边臂（三处 `FeedbackLoop` 挂载）**：`passed = false` → 步节点 `failed`（detail 为诊断摘要）→ 独立计数 `feedback`（上限取步声明，与 static-check 的 5 次互不占用）→ 未超限时把违例诊断注入**同一 executor 会话**（`continue_session`，`WorkerRole::Executor`，`EdgeKind::Feedback`，修复节点为 `instance_no` 递增的新节点）后重跑本步；已超限时 SHALL 升格相位 fail：经相位收口 `settle_phase(PhaseSettle::Fail(..))` 代写 fail checklist（不跑 evaluator、仅携 executor 槽位），置 `cursor.failed` 并回 `phase_next` 进决策分叉。
- **不通过 · 终态臂（initialize）**：`passed = false` → 步节点 `failed` → `Terminal::failed`，文案取 initialize 族专用常量（携 `outcome.report_dir`）；MUST NOT 注入任何会话、MUST NOT 递增反馈计数、MUST NOT 代写 fail checklist。
- **反馈文案有界**：注入 executor 的文本 SHALL 由 runner 侧装配（按元素对聚合、每条附档位与出现次数与至多两处 `file:line`，结构性错误单列），整体 MUST 不超过 `MAX_REPORT_CHARS` 量级——MUST NOT 逐行铺开全部出现点。
- **反馈的处置提示按缺陷类别分两句（本变更新增第二句）**：文本 SHALL 含一条固定提示模板，按报告里出现的判据类别各出现一次——① **拓扑类**（缺元素 / 缺边 / `kind` 错）：「先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例」；② **登记类**（`entry` / `path` / `apis` / `types` / schema / doc）：「改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现」。**`types` 只是登记字段全集的措辞**——本期没有 `types` 判据（`ArchiDriftKind` 仍 8 值、`FixScope` 仍 9 值），该清单 MUST NOT 被读成「已有 types finding」，也 MUST NOT 为它新增 `FixScope` 变体。两句来自**同一常量**（不是两份文案常量，装配在 `infra/archi` 的 `compose_text`，本层只透传 `outcome.diagnostics`），且 MUST NOT 依赖 `prompts/` 静态角色 md 的措辞（其余 **11 份**字节零变化；三份 planner md 由历史轮 `archi-assets-phase-responsibility` 按写权分工改写——本轮 `relation-types-and-line-semantics` 对 14 份角色 prompt 零改动）；缺任一类判据时该句不出现。
- **零 vcs 取数（本变更撤线）**：`steps.rs` 的 `ArchiCheck` 臂 MUST NOT 调用 `change_edit_set`、MUST NOT 触碰 `ArchiveVcsPort`；port 不再收 `mode` / `changed`（见 desktop-archi-gate「ArchiCheck runner port 与报告落盘」）。「变更集取数失败即步失败」这一失败面随之消失，MUST NOT 在本步保留该分支。

步节点 SHALL 以 `ChangeStepKind::ArchiCheck` 上图与落库（`RunStepKind::ArchiCheck`，见 desktop-change-state-store「run 执行图落库」），报告路径随步 detail 呈现（有界截断下可能不全，权威指针在 initialize 的终态文案与 `reports/archi` 目录），MUST NOT 走节点 `output_ref`（该字段是 exec-outputs 回查通道，架构报告是 JSON 文件、非 exec 输出）。

**本变更为本 requirement 带来的改动点（三处，逐条自足）**：① **挂载面扩到四处**——分派表从「一个 `FeedbackLoop` 臂 + 一个 `Terminal` 臂」变为「三处 `FeedbackLoop` + 一处 `Terminal`」，执行体**零新增**（同一 `step_archi_check_feedback` 被三处调用，`limit` 由步声明给）；② **detail 去 `mode`**（模式轴退役的连带；状态词与扫描文件数保留）；③ **反馈提示分两类**（拓扑 / 登记），文案仍单源常量。MUST NOT 改动：`fault` 两臂、反馈边计数与升格入口、`Terminal` 臂的零会话语义、runner 与报告槽位。

#### Scenario: 反馈边超限升格相位 fail

- **WHEN** 同一 attempt 内 ArchiCheck 连续 3 次不通过（修复后仍违例）
- **THEN** walker 不再发起第 4 次修复会话，经相位收口代写 fail checklist（item「架构检查」、report 携汇总诊断、`skipped=false`、仅 executor 槽位），相位按 fail 收场回 `phase_next` 进决策分叉；evaluator 步不执行

#### Scenario: 通过后进入 evaluator

- **WHEN** ArchiCheck 步以 `passed = true` 收场（`errors`、`structuralErrors`、`error` 档 `apiFindings` 皆空）
- **THEN** 步节点 `passed`、零反馈会话，walker 顺序进入 evaluator 步；静态检查步与生成步的反馈计数不受影响

#### Scenario: 初始化表项单发终态零会话

- **WHEN** 同一 `step_archi_check` 分派入口被 initialize 表项（`on_fail=Terminal`）调用且结论为 `errors`
- **THEN** 步节点 `failed`、run `Terminal::failed`（基线架构文案）；零 WorkerAgent 会话、零 `feedback` 边、零 fail checklist 落账；同一 attempt 内不重跑该步

#### Scenario: 计划图漂移不静默

- **WHEN** `on_fail` 声明为 `Escalate`（或缺失）的 `ArchiCheck` 步被分派
- **THEN** walker 显式 `Err`（计划图漂移文案），MUST NOT 退化为反馈边臂或终态臂、MUST NOT 静默 `Proceed`

#### Scenario: 零进程零会话的失败面

- **WHEN** 审查 `step_archi_check_terminal` / `step_archi_check_feedback` 与 `ArchiCheckRunner` 实现的进程触点与会话触点
- **THEN** 除反馈边注入的 executor 续注外零 WorkerAgent 会话、零进程 spawn；`fault` 恒 `None`，`settle_fault` 分支仅作为同形保留

#### Scenario: 违例注入同一 executor 会话（dev-design）

- **WHEN** dev-design 相位 executor 收口后 ArchiCheck 步报一条 `apiMissing`（元素 `path` 下有源文件）
- **THEN** 步节点 `failed`（detail 含该违例摘要、零 `mode` 字样），反馈边计数 +1，`WorkerRole::Executor` 以 `continue_session` 发起一轮修复会话，新修复节点 `instance_no` 递增并以 `feedback` 边连回；修复后重跑本步

#### Scenario: 三处反馈边挂载同式

- **WHEN** 分别以 `status = errors` 的报告驱动 dev-design / code-analyze / implement 三处挂载
- **THEN** 三者都进 `step_archi_check_feedback`（各自独立计数，上限取各自步声明）；任一处连续超限即经相位收口代写 fail checklist 并回 `phase_next` 进决策分叉，evaluator 步不执行

#### Scenario: 零 vcs 取数与两类提示

- **WHEN** 审查 `steps.rs` 的 `ArchiCheck` 臂与反馈文本模板
- **THEN** `change_edit_set` 零调用、`ArchiveVcsPort` 零引用；报告同时含「缺边」与 `apiMissing` 时注入文本含两句处置提示（回 proposal / 在本相位修），只含一类时只出对应一句；`prompts/` 其余 **11 份** md 字节零变化，三份 planner md 由历史轮 `archi-assets-phase-responsibility` 按写权分工改写——本轮 `relation-types-and-line-semantics` 对 14 份角色 prompt 零改动（零改动面见 proposal 的 AC-10）——本步对 md 措辞零依赖
- **AND** 本层只断言**透传**（`fix_prompt` 逐字含 `outcome.diagnostics`、零新增文案、零类别判断）；两句的装配与取舍归 `infra/archi` 的 `compose_text`，语料 `runner_test.rs`（见 `desktop-archi-gate`「ArchiCheck 步结论语义与反馈边」）

## Module Contract

### Function: 登记类字段清单的三处载体（零判据改动）

| 模块 | 变化 | 描述 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/archi/src/runner.rs` | 改 | `FIX_HINT` 的登记类清单补 `types`；仍为**一个常量两段可选句**、按 `fix_scope(kind).layer()` 取段；拓扑类句逐字不变 |
| `packages/desktop/src-tauri/crates/core/orchestration/src/prompt.rs` | 改 | 决策 prompt 的写权分工对照登记类清单补 `types`；拓扑类行逐字不变、`allowed_backtrack_phases` 零变化 |
| `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs` | 改 | doc 注释里的「登记字段（`entry` / `path` / `apis`）」补 `types`（零行为） |

### 测试增量

| 文件 | 断言 |
|---|---|
| `.../infra/archi/src/runner_test.rs` | 登记类新字面量（全部硬编码处与 `REGISTRY_SEGMENT` 常量同批）；`FIX_HINT` 单源锚与取段四态逐字保留 |
| `.../infra/archi/src/lib_test.rs`（新增；`lib.rs` 尾部追加 `#[cfg(test)] mod lib_test;`） | 模块级章节：`FIX_HINT` 登记段六项清单与拓扑段逐字（单源锚、两句各恰一次）；反馈文本登记段恰一次与「只含登记类判据 ⇒ 只出登记段」；`ArchiDriftKind::ALL` 仍 8 / `FixScope::ALL` 仍 9 的零漂移判据回归；`file_stem` 与 `LocalArchiCheck` 的契约 op 回归 |
| `.../core/orchestration/src/prompt_test.rs` | 写权分工两行对照的新字面量（常量与断言同批） |
| `.../infra/agent/src/compose_test.rs` | `archi_matrix` 的登记字段 doc 注释四项（含 `types`）、旧三项形态零残留（`include_str!` 源码文本锚，零行为）；既有工具集合 / 注入矩阵 / `model_write_lock` 断言原样复跑 |

### 零改动面

| 项 | 描述 |
|---|---|
| `FixScope` / `ArchiDriftKind` | 九值 / 八值不变；本期无 `types` 判据，`drift_fix_scope` 的两张 `match` 零改动 |
| 反馈边分派与有界性 | 三处 `FeedbackLoop` + 一处 `Terminal`、`ARCHI_FEEDBACK_LIMIT`、`MAX_REPORT_CHARS` 逐字不变 |
| `crates/core/workflow/src/prompts/**` | 14 份角色 prompt 零字节变化 |
