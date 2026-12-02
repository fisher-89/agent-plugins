# desktop-change-orchestration Specification（delta: archi-assets-phase-responsibility）

## Purpose

`ArchiCheck` 步的执行体不变、**调用它的表项由两处变四处**，且「模式」与「变更集取数」两件事从本步撤线（检查退化为全仓幂等快照）。因此本 delta 只改一处 requirement：分派表扩到四挂载、detail 去 `mode`、`steps.rs` 的取数面归零、反馈文案按「拓扑 / 登记」两类缺陷给不同落点。

- **不变面**：`fault` 先于结论的早退语义（`Environment` → 步 `failed` + `Terminal::failed`；`Stopped` → 步 `stopped` + `Terminal::stopped`）、反馈边注入同一 executor 会话（`continue_session` + `WorkerRole::Executor` + `EdgeKind::Feedback`）、超限升格经 `settle_phase(PhaseSettle::Fail(..))` 代写 fail checklist、`Terminal` 臂零会话零反馈边、`worker` / `workflow` 的依赖方向（`workflow` ⇄ `archi` 互不依赖）、步节点上图口径（`ChangeStepKind::ArchiCheck`、不走 `output_ref`）——全部逐字保留。
- **一处新增语义**：反馈文本的固定处置提示按报告命中的判据类别分两句（拓扑类 → 回 proposal；登记类 → 在本相位修）。文案单源（同一常量 `FIX_HINT`，装配在 `infra/archi` 的 `compose_text`，本层只透传 `outcome.diagnostics`），不新增第二条常量；本层零文案改动。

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
- **反馈的处置提示按缺陷类别分两句（本变更新增第二句）**：文本 SHALL 含一条固定提示模板，按报告里出现的判据类别各出现一次——① **拓扑类**（缺元素 / 缺边 / `kind` 错）：「先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例」；② **登记类**（`entry` / `path` / `apis` / schema / doc）：「改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现」。两句来自**同一常量**（不是两份文案常量，装配在 `infra/archi` 的 `compose_text`，本层只透传 `outcome.diagnostics`），且 MUST NOT 依赖 `prompts/` 静态角色 md 的措辞（其余 **11 份**字节零变化；三份 planner md 由本变更按写权分工改写，口径见 proposal 的 AC-11）；缺任一类判据时该句不出现。
- **零 vcs 取数（本变更撤线）**：`steps.rs` 的 `ArchiCheck` 臂 MUST NOT 调用 `change_edit_set`、MUST NOT 触碰 `ArchiveVcsPort`；port 不再收 `mode` / `changed`（见 desktop-archi-gate「ArchiCheck runner port 与报告落盘」）。「变更集取数失败即步失败」这一失败面随之消失，MUST NOT 在本步保留该分支。

步节点 SHALL 以 `ChangeStepKind::ArchiCheck` 上图与落库（`RunStepKind::ArchiCheck`，见 desktop-change-state-store「run 执行图落库」），报告路径随步 detail 呈现（有界截断下可能不全，权威指针在 initialize 的终态文案与 `reports/archi` 目录），MUST NOT 走节点 `output_ref`（该字段是 exec-outputs 回查通道，架构报告是 JSON 文件、非 exec 输出）。

**本变更为本 requirement 带来的改动点（三处，逐条自足）**：① **挂载面扩到四处**——分派表从「一个 `FeedbackLoop` 臂 + 一个 `Terminal` 臂」变为「三处 `FeedbackLoop` + 一处 `Terminal`」，执行体**零新增**（同一 `step_archi_check_feedback` 被三处调用，`limit` 由步声明给）；② **detail 去 `mode`**（模式轴退役的连带；状态词与扫描文件数保留）；③ **反馈提示分两类**（拓扑 / 登记），文案仍单源常量。MUST NOT 改动：`fault` 两臂、反馈边计数与升格入口、`Terminal` 臂的零会话语义、runner 与报告槽位。

#### Scenario: 违例注入同一 executor 会话（dev-design）

- **WHEN** dev-design 相位 executor 收口后 ArchiCheck 步报一条 `apiMissing`（元素 `path` 下有源文件）
- **THEN** 步节点 `failed`（detail 含该违例摘要、零 `mode` 字样），反馈边计数 +1，`WorkerRole::Executor` 以 `continue_session` 发起一轮修复会话，新修复节点 `instance_no` 递增并以 `feedback` 边连回；修复后重跑本步

#### Scenario: 三处反馈边挂载同式

- **WHEN** 分别以 `status = errors` 的报告驱动 dev-design / code-analyze / implement 三处挂载
- **THEN** 三者都进 `step_archi_check_feedback`（各自独立计数，上限取各自步声明）；任一处连续超限即经相位收口代写 fail checklist 并回 `phase_next` 进决策分叉，evaluator 步不执行

#### Scenario: 通过后进入 evaluator

- **WHEN** ArchiCheck 步以 `passed = true` 收场（`errors`、`structuralErrors`、`error` 档 `apiFindings` 皆空）
- **THEN** 步节点 `passed`、零反馈会话，walker 顺序进入 evaluator 步；静态检查步与生成步的反馈计数不受影响

#### Scenario: 初始化表项单发终态零会话

- **WHEN** 同一 `step_archi_check` 分派入口被 initialize 表项（`on_fail=Terminal`）调用且结论为 `errors`
- **THEN** 步节点 `failed`、run `Terminal::failed`（基线架构文案）；零 WorkerAgent 会话、零 `feedback` 边、零 fail checklist 落账；同一 attempt 内不重跑该步

#### Scenario: 计划图漂移不静默

- **WHEN** `on_fail` 声明为 `Escalate`（或缺失）的 `ArchiCheck` 步被分派
- **THEN** walker 显式 `Err`（计划图漂移文案），MUST NOT 退化为反馈边臂或终态臂、MUST NOT 静默 `Proceed`

#### Scenario: 零 vcs 取数与两类提示

- **WHEN** 审查 `steps.rs` 的 `ArchiCheck` 臂与反馈文本模板
- **THEN** `change_edit_set` 零调用、`ArchiveVcsPort` 零引用；报告同时含「缺边」与 `apiMissing` 时注入文本含两句处置提示（回 proposal / 在本相位修），只含一类时只出对应一句；`prompts/` 其余 **11 份** md 字节零变化，三份 planner md 由本变更按写权分工改写（口径见 proposal 的 AC-11）——本步对 md 措辞零依赖
- **AND** 本层只断言**透传**（`fix_prompt` 逐字含 `outcome.diagnostics`、零新增文案、零类别判断）；两句的装配与取舍归 `infra/archi` 的 `compose_text`，语料 `runner_test.rs`（见 `desktop-archi-gate`「ArchiCheck 步结论语义与反馈边」）

#### Scenario: 零进程零会话的失败面

- **WHEN** 审查 `step_archi_check_terminal` / `step_archi_check_feedback` 与 `ArchiCheckRunner` 实现的进程触点与会话触点
- **THEN** 除反馈边注入的 executor 续注外零 WorkerAgent 会话、零进程 spawn；`fault` 恒 `None`，`settle_fault` 分支仅作为同形保留

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/orchestration/src/port.rs` | port 与产出封闭集 | `ArchiCheckMode` 删除；`ToolCommand::ArchiCheck { change_id }`；`ArchiCheckRunner::run(root, name, cancel)`；`ArchiCheckOutcome` 字段面零改动 |
| `crates/core/orchestration/src/steps.rs` | 命令面消费点 | `ArchiCheck` 臂零 `change_edit_set` / 零 `ArchiveVcsPort`；name 解析与审计行不变 |
| `crates/core/orchestration/src/walker.rs` | 四处挂载分派 | `step_archi_check` 的 `on_fail` 分派（`Terminal` / `FeedbackLoop` / 漂移 `Err`）逐字保留；detail 去 `mode`；注入文本取 `outcome.diagnostics` 逐字（本层零文案；语料 `walker_test.rs`：透传 + 四处分派） |
| `crates/core/orchestration/src/decision.rs` + `prompt.rs` | 决策回退指路 | 回退分工两行对照（拓扑类 → proposal；登记类 → dev-design / code-analyze）静态拼接、恒在场；`DecisionInput` 字段面零增删；`allowed_backtrack_phases` 集合零变化（语料 `prompt_test.rs`，见 proposal AC-19） |

### 模块增量：挂载面扩面与取数撤线（archi-assets-phase-responsibility）

主基线既有行逐字沿用；本变更受影响模块如下：

| 项 | 变化 | 描述 |
|---|---|---|
| 分派表 | 扩面 | 由两行（`FeedbackLoop` / `Terminal`）扩为四行（三处 `FeedbackLoop` + 一处 `Terminal`）；执行体零新增，`limit` 由步声明给 |
| 步 detail | 换面 | 去 `mode`（模式轴退役）；保留状态词与扫描文件数 |
| 反馈模板 | 扩为两句（载体在 `infra/archi` 的 `compose_text`，本层零改动） | 同一常量 `FIX_HINT` 内的两段可选句（拓扑类 / 登记类），按命中类别取舍（两句同现 / 只出一句 / 皆不出）；既有「MUST NOT 在此处硬改代码消违例」句保留在拓扑类一句内；语料 `runner_test.rs`（本层 `walker_test.rs` 只断言透传） |
| `steps.rs` 的取数 | 撤线 | `change_edit_set` 与「取数失败即步失败」分支整体删除；`ArchiveVcsPort` 在本步零引用 |
| `decision_prompt` | 增两行 | 回退分工对照（缺陷类型 → 回哪个相位）静态拼接、恒在场；不新增模板引擎、不新增 `DecisionInput` 字段、不扩白名单集合；语料 `prompt_test.rs` |
