# desktop-change-orchestration Specification

## Purpose

Desktop 后端 change run 编排运行时（薄图 walker，core/orchestration）：对 PGE 工作流执行硬编码单图相位循环，三类节点（WorkerAgent / ToolStep / Gate）统一可观测；路由权威驻 core/workflow 写面（walker 零自持转移规则）；提供运行控制命令面（发起 / 停止 / 应答 / 确认）与决策协议。

## Requirements

### Requirement: 薄图 walker 相位循环与路由红线

Desktop 后端 SHALL 提供编排运行时（walker，core/orchestration），对 change run 执行**计划图驱动的 step 循环**：每相位依序迭代其 `PhaseDefinition.steps`（`StepDefinition` 序列，kind = exec | agent | gate | git，定义见 desktop-workflow-write-face「相位定义有序 step 序列与 artifact 清单」），不再在 `drive()` 内硬编码步序。**`steps` SHALL 只含真实业务步**：开相与落账是相位机的固定动作（`enter_phase` / `settle_phase`，见「相位入口与收口内化（计划图仅含真实步）」），MUST NOT 以计划步表达。每步执行后 SHALL 问写面 `phase_next` 决定推进 / 重试 / 决策（路由权威不变）；`STATIC_CHECK_PHASES` / `TEST_EXECUTION_PHASES` 两个门禁布局常量 SHALL 退役（门禁步由 step 定义声明）。initialize SHALL 为 walker 的第 1 个路由相位（两表表头一次性基线检查相位，执行体见「initialize 基线检查相位执行体」）；archive 相位 SHALL 为 walker 的第 11 个路由相位（`REQUIREMENT_TABLE` 第 10 相位，`PhaseDefinition.executor=None` / `evaluator=None`），其 9 步序列按序执行；drive 主循环 MUST NOT 保留 `next.evaluator.is_none()` 的冗余提前检查（真正消费 evaluator 的 `step_evaluator` 自有 None 检查兜底）。

相位内 step 序列的特殊控制流 SHALL 以 step 级语义表达，MUST NOT 以 walker 内 step 类型特判实现：

- **feedback 边**（门禁步失败 → 同一 agent 会话修复 → 重跑）：失败步 `on_fail` 声明的定向反馈循环，独立计数 ≤5，超限升格相位 fail；每次重跑为 `instance_no` 递增的**新节点**，图上以 `feedback` 边表达。注入对象 SHALL 仅 static-check / archi-check 失败注入本相位 executor 会话（initialize 相位例外——其检查步 `on_fail=Terminal`，无反馈边；test-execution / mutation-test 例外——其步 `on_fail=Escalate`，见下条）；
- **失败升格**（门禁步失败 → 零会话落账 → 回 `phase_next` 交决策）：`on_fail=Escalate` 的步（TestExecution / MutationTest）失败即代写一条 fail checklist 落账、截断本相位余下步（`StepFlow::Upgraded`）并回 `phase_next` 进决策分叉；全程 MUST NOT 发起 WorkerAgent 会话。同一步词在不同表项语义不同（initialize 表项的 TestExecution 为 `Terminal`），语义由表项声明承载，walker MUST NOT 按相位名判断；
- **归档步失败**：archive 相位步 `on_fail=None` 的失败即 `Terminal`（不唤决策、不进相位重试）；`Cleanup` 为唯一例外——尽力步恒以 `passed` 收口（失败仅 step detail 警告，见 desktop-change-archive「Cleanup 步与 worktree 自动清理」）；
- **phase 间 confirm 停等**：仍为 run 级 `auto_next_phase` 开关，并支持「按指定 phase 停止」（archive 为固定停止点）。

红线保持：walker MUST NOT 持有任何相位转移规则——每步过渡 SHALL 问写面 `phase_next`；`PIPELINE_PHASES` 与后端 `detail.rs` 相位列 SHALL 保持纯布局身份（requirement 10 列含 initialize 与 archive、test-only 7 列），MUST NOT 上位为路由权威。重启 run SHALL 自 active_phase 续走（active_phase 持久化于 db `ChangeRecord`，已 pass 相位 MUST NOT 重头执行，续走由 `phase_next` 依 eval 历史重算）。写面全部落库载体为 workspace 库，walker 对载体无感知。

#### Scenario: 相位内计划步全循环自动走完

- **WHEN** 以假引擎 + 假写面 + 假 vcs port 驱动某相位 run（含 archive 相位 9 步）
- **THEN** walker 依该相位 `PhaseDefinition.steps` 序逐 step 执行（exec / agent / gate / git 按声明），pass 后经写面 `phase_next` 推进下一相位，全程无人工干预

#### Scenario: archive 相位确定性承接

- **WHEN** walker 走到 archive 相位且 9 步全 pass
- **THEN** 相位以 Preflight → Commit → Rebase → ResolveConflicts → Merge → SpecSync → Cleanup → Seal → Finalize 承接（零 executor / evaluator 会话），相位收口以空 checklist 落账 pass 后推进 done

#### Scenario: evaluator 检查下沉不破坏安全不变量

- **WHEN** 审查 drive 主循环与 `step_evaluator`
- **THEN** drive 无 `next.evaluator.is_none()` 检查；声明 Evaluator 步而 `evaluator=None` 的漂移仍被 `step_evaluator` 的 None 检查拦截；archive 相位（`evaluator=None` 且 steps 无 Evaluator 步）零拦截

#### Scenario: verdict fail 直接决策分叉

- **WHEN** 任意带评估步或升格门禁步的相位落 verdict=fail 条目（最新 fail 条目未挂决策会话）
- **THEN** 写面 `phase_next` 不自走重路由同相位（盲目重跑的会话消耗高于一次决策），立即返回决策分叉触发；窗口 fail 数达 `MAX_RETRY_TIMES`（5）时以重试上限变体（`MaxRetriesExceeded`）标注、否则以 verdict fail 变体（`VerdictFail`）标注——两变体同一决策路径，仅标注与文案不同。判据 SHALL 取「`evaluator.is_some()` 或 `steps` 含 `OnFail::Escalate` 步」：test-execution 为零角色 spec 的确定性相位，其门禁步的 `Escalate` 声明即「首败交决策」的自描述，故**照常触发**分叉。无评估步且无升格步的确定性相位（initialize / archive）不触发，fail 落账照常同相位重路由

#### Scenario: fail 重试与预算上限

- **WHEN** 同一相位窗口 fail 数达 `MAX_RETRY_TIMES`（5）且该相位在决策分叉面内（带评估步或升格门禁步）
- **THEN** `phase_next` 以重试上限变体标注分叉（与 verdict fail 变体同一决策路径）；重做本相位 SHALL 由决策回溯到自身表达（白名单自含），MUST NOT 自走同相位重跑；预算判断先于 verdict 判断，二者均进决策，无自走重跑分支

#### Scenario: 中断续走不重头

- **WHEN** walker 于 implement#2 运行中被停止（或桌面重启）后重新发起该 change 的 run
- **THEN** walker 自 db `ChangeRecord.active_phase`=implement 的下一 attempt 续走，已 pass 的 initialize / proposal / dev-design 等相位不重新执行；archive 相位完成后 run completed

#### Scenario: test-execution 相位确定性承接

- **WHEN** walker 走到 test-execution 相位且 runner 结论 pass
- **THEN** 相位以 runner 门禁步承接（零 executor / evaluator 会话），机械 checklist 由相位收口落账 pass 后推进；fail / error 首败即落账升格、回 `phase_next` 进决策分叉（零修复会话，见 desktop-test-execution「失败即升格交决策（零 agent 修复）」）

### Requirement: 自动确认运行模式（auto_next_phase）

Desktop run SHALL 支持「自动确认」运行模式：`RunRequest.auto_next_phase`（bool）为 run 级属性、发起时定格，经运行控制命令面发起入口透传。`auto_next_phase=true` 时，walker SHALL 在 phase 间确认点跳过 `ConfirmWait` 广播与 `wait_confirm` 挂起，直接推进下一相位；auto 模式 run MUST NOT 进入 `WaitingConfirm` 状态、MUST NOT 产生 `ConfirmWait` 事件。`auto_next_phase=false`（默认）时既有停等语义不变。

`auto_next_phase` SHALL 泛化出「按指定 phase 停止」能力：run SHALL 支持在指定相位前停止（stop-before-phase，形态由 design 定稿——`RunRequest.stop_before: Option<String>` 或等价策略），archive 为该能力的固定停止点。无论 auto / 手动模式，run 走完全部前序路由相位（一次性 initialize + 内容相位——requirement 9 个、test-only 6 个）后 SHALL 停在 archive 前（archive 为独立手动执行门）：MUST NOT 自动推进进入 archive 相位；用户显式确认后才进入 archive 相位。

语义边界：

- **ask 中断不自动应答**：auto 模式下决策 agent 的 ask 到来 SHALL 照常进入 `WaitingAsk` 停等用户应答；自动确认只作用于 phase 间停等。
- **归档前停等**：全部前序路由相位（含一次性 initialize）pass 后 SHALL 停在 archive 前（"Ready for archiving" 改写为「等待确认进入归档」），MUST NOT 自动归档；archive 相位完成后 run 才 `completed`。

运行中停等节奏 MUST NOT 可切换：节奏变更 SHALL 经停止后重发（自 `active_phase` 续走）；auto 模式下用户干预的合法动作与既有运行面一致（停止）。

#### Scenario: auto run 直达 archive 前停等

- **WHEN** 以 auto_next_phase=true 发起多相位 run（各相位 evaluator 全 pass）
- **THEN** 更新流逐相位自动推进（零 `ConfirmWait`，initialize 收口后照常直进），至 archive 前停等（stop-before-archive），未确认不进 archive 相位、未 completed；用户确认后 archive 相位执行、run completed

#### Scenario: 手动模式语义不变

- **WHEN** 以 auto_next_phase=false（默认）发起同一 run
- **THEN** `ConfirmWait` 逐相位流出（initialize 收口后照常停等）、挂起至 `change_flow_confirm` 应答，proceed=false / 等待期间取消 → 受控 `stopped`（与既有契约逐字一致）

#### Scenario: auto run 的 ask 仍停等人

- **WHEN** auto 模式 run 中决策 agent 输出 ask 动作（verdict fail 决策分叉的提问）
- **THEN** run 照常进入 `WaitingAsk` 并呈现问题与选项，walker 挂起等应答；MUST NOT 自动选择任何选项，用户应答后 run 继续

#### Scenario: 发起定格与停止重发

- **WHEN** 运行中的 run 需要变更停等节奏
- **THEN** 唯一路径为停止当前 run 后以目标节奏重新发起（自 `active_phase` 续走，已 pass 相位不重头执行）；运行中不存在节奏切换命令或事件

### Requirement: 四类节点统一 walker 与可观测均一

Walker SHALL 将每相位循环表达为四类节点词汇（step 定义声明 kind）——辅助步退场后**新写面只产前三类**（WorkerAgent / ToolStep / Git），Gate 类为零产出的存量解码词汇：

- **WorkerAgent 节点**（executor / evaluator / decision / spec_sync / resolve_conflicts 的 agent 会话步）：经 compose_turn 开新会话，转录可观测、可停止；
- **ToolStep 节点**（static-check / test-execution / mutation-test / archi-check 检查域 spawn 步落 checks 边界 + preflight / seal 内联校验与写面步）：无智能；
- **Git 节点**（clean / commit / rebase / merge / cleanup / finalize vcs 步，落 vcs 边界 `crates/infra/vcs`）：经独立 vcs 缝 `Arc<dyn ArchiveVcsPort>` 进程 spawn 执行；initialize 相位 `clean` 为基线恢复步（`restore_baseline`，见「initialize 基线检查相位执行体」）；`cleanup` 为尽力步——失败仅 step detail 警告、步恒 `passed`（不呈失败态，见 desktop-change-archive「Cleanup 步与 worktree 自动清理」）；
- **Gate 节点**（`verdict_gate` / `retry_gate` / `whitelist_gate`）：**存量解码专用词汇**——辅助步退场后新写面零产出（verdict 裁决内化进 evaluator 步、动作裁决写 decision 节点 detail），三词与 `StepGroup::Gate` 分支为旧库行解码必需而保留，MUST NOT 删除变体或重排。

ToolStep / Git MUST NOT 以命令式内联实现：其执行结果 SHALL 作为图上节点状态可观测（失败 = 可见失败态，与 WorkerAgent 失败同等呈现）。节点状态 SHALL 为派生视图 = **库读史（`RunRecord` / `RunNodeRecord` / `RunEdgeRecord`）∪ 进程内注册表在飞 run（`RunEntry` 节点 + 边累积器）**；节点行 SHALL 直接携 `session_id`（会话转录经 session id 直查，不再按 provenance 反查会话集）；执行图节点 SHALL 以稳定身份键 `(run_id, phase, attempt, step, instance_no)` 寻址，边 SHALL 以 `RunEdgeRecord` 四值 `edge_kind ∈ { forward, feedback, retry, backtrack }` 显式落库（`retry` 为**存量解码专用**：新写面零产出、查询面投影前屏蔽，见 desktop-change-queries；决策回溯到自身产生的重做入口边为 `backtrack`）。步词汇 SHALL 为全词汇封闭集（agent 阶段 + 脚本阶段 + 流程面步骤 + 三门 gate（存量解码）+ 9 个归档步 + initialize 基线步 clean），落库与回显同一份词汇，二十二值冻结。已收口 run 的任一节点状态与边 SHALL 可由库读史单独重算得出。

#### Scenario: ToolStep / Git 失败同等可见

- **WHEN** static-check / test-execution spawn 步、vcs 步（clean / commit / rebase / merge / finalize）或内联校验步以非零退出 / 显式 Err 收场
- **THEN** 图上该节点呈失败态（与 executor 会话失败同等的可观测性），run 不静默越过该节点

#### Scenario: Cleanup 尽力步警告可见不呈失败

- **WHEN** archive 相位 Cleanup 步的 `git worktree remove` 非零退出
- **THEN** 该节点 `passed` 收口、`detail` 携警告（worktree 路径 + 手动清理指引）在图上可读；run 续走 Seal / Finalize 与相位收口正常完成，链不因清理失败停摆

#### Scenario: 节点与边两源派生可重算

- **WHEN** 审查编排运行时的持久化面与读路
- **THEN** runs / run_nodes / run_edges 三表在案、在飞 run 节点与边驻进程内注册表（RunEntry）；已收口 run 的任一节点状态与边均可由库读史重算得出，不依赖进程内存

#### Scenario: 归档步词汇上图与边四值可辨

- **WHEN** 一次 run 含 initialize 相位 3 步与 archive 相位 9 步（含 git 步与相位收口）
- **THEN** initialize 步词节点（clean / static_check / test_execution）与归档 9 个步词节点全落 `RunNodeRecord`（四类节点类型可辨），串行 forward 边落边表；同 run 若另含 feedback / backtrack，该二 kind 边齐备且显式落库（`retry` 仅存量库行可达、新写面零产出）

### Requirement: 零 CLI 子进程写通道与 crate 依赖方向

Walker MUST NOT 经任何 CLI 子进程变更 change 流程状态（dev-team CLI 子命令面不存在）：所有 workflow 状态变更 SHALL 经 core/workflow 写面进程内直调（desktop-workflow-write-face 契约，落库 workspace 库），MUST NOT 读写 workflow.json。依赖方向 SHALL 为 orchestration → workflow；`crates/infra/devteam` MUST NOT 存在（整体删除）。进程 spawn 例外家族为检查域门禁（static-check / test-execution，落 `crates/infra/checks`）与 vcs 域 git 步（initialize 基线恢复 `restore_baseline` + 归档 commit / rebase / merge / cleanup / finalize，落 `crates/infra/vcs`）——两者均经 port 缝下沉、spawn 不进 core（core/orchestration 自身零进程 spawn；检查域见 desktop-checks-domain，vcs 域见 desktop-crate-layout）。

#### Scenario: 零 CLI 写触点

- **WHEN** 审查编排运行时与命令组源码中对 change 流程状态的变更触点
- **THEN** 零 CLI 子进程调用、零 devteam 子进程依赖、零 workflow.json 读写；全部状态变更经进程内写面调用返回确认并落库

#### Scenario: spawn 边界保持（checks 与 vcs 双例外）

- **WHEN** 审查 core/orchestration 源码的进程创建调用
- **THEN** orchestration 模块内零进程 spawn；检查域 spawn（static-check / test-execution）经 port 缝由 `crates/infra/checks` 承载，git 步 spawn（含 initialize 相位 `restore_baseline` 的基线恢复与 cleanup 的 worktree 移除）经 `ArchiveVcsPort` 缝由 `crates/infra/vcs` 承载

### Requirement: 会话挂靠 provenance 与转录 session id 直查

Walker 发起的 executor / evaluator / decision / spec_sync / resolve_conflicts 会话 SHALL 携带 provenance：`source="change"`、`source_ref=<id>/<phase>/<role>/<attempt>`（身份段为 change id——单一身份锚贯穿，name 可变不入寻址键；归档步两会话的 source_ref 定式由 design 定稿，MUST 在同 phase 同 attempt 内唯一，避免 spec_sync 与 resolve_conflicts 撞号）。该 `source_ref` SHALL 由 walker 在会话创建时写入并随会话记录持久化（`SessionProvenance` 字段面保持），作为来源归属留痕。节点运行态与转录寻址 SHALL 经 run 节点行的 `session_id` 直查（run 节点行携该步会话 id，见 desktop-change-state-store「run 执行图落库」；前端不再按 provenance 反查会话集）。节点 `session_id` SHALL 在会话首个事件到达时提前挂到运行中的会话型步节点（running emit 不携 id、终态 emit 才回写；首挂补发一拍 `step` 通知触发统一视图重查），确保运行中节点按 id 直查实时转录；后续会话事件 MUST NOT 重复挂载 / 重复补发 `step` 通知。会话转录 SHALL 可观测：运行中实时流、结束后重放一致。会话停止 SHALL 复用 StopRegistry 既有终止面，对已终态目标幂等忽略。

#### Scenario: provenance 留痕与 session id 直查

- **WHEN** 某 change 的 implement#2 相位已发起 executor 与 evaluator 会话（或 archive 相位已发起 spec_sync 会话）
- **THEN** 两会话记录各自 `SessionProvenance.source="change"` 且 `source_ref="<id>/<phase>/<role>/<attempt>"` 逐字在案（归档步两会话 source_ref 同 phase 同 attempt 内唯一）；节点转录经其 run 节点行 `session_id` 直查（无需 `agentSessions` 按 source / sourceRef 反查）

#### Scenario: 运行中节点 session id 提前挂载

- **WHEN** executor 会话的 running 节点已在图上（running emit 未携 session id），该会话首个事件经 run 事件出口到达
- **THEN** 该节点快照的 `session_id` 即刻落值并补发一拍 `step` 通知（前端重查统一视图后按 id 直查实时转录）；后续会话事件仅广播 `sessionEvent`，不重复挂载、不重复补发 `step` 通知

#### Scenario: 转录可观测与停止

- **WHEN** executor 会话运行中用户请求停止
- **THEN** 该会话经 StopRegistry 收敛为 `stopped`，walker 收到终止终态并按停止收敛处理 run；对已终态会话的重复停止请求幂等忽略

### Requirement: 变更文件上下文降级 git diff

Desktop run 的 executor / evaluator prompt 组装 SHALL 以 git diff（工作区变更面）提供变更文件上下文（承接原 file_log「让 agent 识别变更文件」的既有用途）。file_log 概念 SHALL 随双向墙整体退役：desktop 全链 MUST NOT 读写任何 `file_log`（不提取转录写路径、不调 `change-files`、不展示 file_log 条目）；存量 skill 路径 workflow.json 内的 file_log 数据随其文件留档不动，desktop 不再解析与展示。

#### Scenario: desktop 全链零 file_log 触点

- **WHEN** 扫描 desktop 源码（core / infra / commands / views）对 file_log 的读与写触点
- **THEN** 零触点；既有 skill 路径产生的 file_log 数据不被触碰（workflow.json 原样留档）

### Requirement: static-check spawn 步门禁

implement / test-gen 相位的 executor 收口后，walker SHALL 必经 static-check 步（checks 边界 `crates/infra/checks` spawn 执行，承接原 SubagentStop hook 的门禁职责；该步由相位 step 定义声明，非 `STATIC_CHECK_PHASES` 常量注入）；initialize 相位 SHALL 声明同款 static-check 步承载基线绿门（语义分叉见下）。static-check 步 SHALL 经 id → 记录 → name 解析（`store.get_change(id).map(name)`，与 test-execution 分支同式）把 change name 传入 `StaticCheckRunner::run(root, name)`——name 供 infra 侧 output 落盘（recorded，`output_ref` 回填，`<report_dir>/exec-outputs/<exec_id>.log`）；未建档（无 `ChangeRecord`）显式 `Err`。**`output_ref` 不再只在终态出现**：本步（与 test-execution 步）SHALL 经 `run_tool` 携带 `on_output_ref` 回调（见「脚本步运行中输出引用前置上抛」），使 running 与终态两拍节点携**同一** `output_ref`——运行中节点因此可直接进入 stdout 面板。implement / test-gen 相位的 static-check 失败 SHALL 走**定向反馈边**：将捕获的诊断反馈注入同一 executor 会话（Continue）修复，独立计数上限 5 次（沿原 hook `loop_limit` 语义）；每次修复重跑为 `instance_no` 递增的新节点、图上以 `feedback` 边表达。超限 SHALL 升格为相位 fail（walker 以桌面代写的 fail checklist 经写面 `phase_log` 落账，不跑 evaluator，进入决策分叉——重做本相位经决策回溯到自身表达（白名单自含），窗口 fail 计数即预算面）。MUST NOT 将反馈边重试直接计入相位 retry 预算。initialize 相位的 static-check 步失败 SHALL 以 `Terminal` 收敛（`on_fail=Terminal`，无反馈边、零 agent 会话注入——基线的债不属于本次变更，见「initialize 基线检查相位执行体」）。非 implement / test-gen / initialize 相位 MUST NOT 触发 static-check（其 step 序列不含 static-check 步）。

#### Scenario: 修复反馈边

- **WHEN** executor 收口后 static-check 报 lint / fmt 错误
- **THEN** walker 将诊断文本注入同一 executor 会话（Continue）重试修复，反馈边计数 +1，新修复节点 `instance_no` 递增；修复后 static-check 通过则相位继续 evaluator 步

#### Scenario: 反馈边超限升格

- **WHEN** 同一相位内定向反馈边已达 5 次仍不通过
- **THEN** walker 以代写 fail checklist 经写面 `phase_log` 落账（不跑 evaluator），相位按 fail 收场进入决策分叉（重做本相位经决策回溯到自身表达），walker 不再注入反馈边

#### Scenario: 门禁相位限定

- **WHEN** proposal / dev-design 等非门禁（implement / test-gen / initialize）相位 executor 收口
- **THEN** walker 不发起 static-check spawn（该相位 step 序列不含 static-check 步），直接进入 evaluator 步

#### Scenario: static-check 步 name 解析与 recorded

- **WHEN** walker 走到某已建档 change 的 static-check 步（假 store 供给 name）
- **THEN** `StaticCheckRunner::run(root, name)` 收到该 change 的裸名，`StaticCheckOutcome.output_ref` 回填（passed 与 failed 两分支均携 `output_ref`），节点可经 stdout 面板回查；change 未建档则显式 `Err`

#### Scenario: 运行中节点已携输出引用

- **WHEN** static-check 步的 `running` emit 已发出、进程尚未结束（假 runner 回调 `exec_id` 后挂起）
- **THEN** 该节点 `status == running` 且 `output_ref == Some(exec_id)`，与进程结束后终态 emit 的 `output_ref` 同一值；节点在运行中即可被点击进入 stdout 面板

#### Scenario: initialize 基线步无反馈边

- **WHEN** initialize 相位的 static-check 步失败
- **THEN** 步以 `Terminal` 收敛 run failed（零反馈边、零 executor 会话注入），文案引导在基线上修复后重新发起；不消耗 FeedbackLoop 预算

### Requirement: evaluator 收口裁决内化与相位收口落账

Evaluator 会话 SHALL 以 `finish_step` 工具收口（协议定义见 desktop-agent-execution，非本能力射程），其结构化载荷经 `WorkerTurnOutcome.finalized` 抵达 walker。**verdict 裁决 SHALL 内化进 `step_evaluator` 步本体**：读 `finalized` 的 `FinishPayload::Evaluator(checklist)` 臂即「本步 passed、携 `verdict`」，缺席即「本步 failed + `Terminal::failed`」——**不存在独立的 verdict 门步，也不存在独立节点**。MUST NOT 臆测 verdict、MUST NOT 静默跳过落账、MUST NOT 从最终消息文本二次解析。

裁决与终态 emit 的**先后顺序** SHALL 由 `run_worker` 的 `SettleMode` 承载：`SettleMode::Deferred` 只发 `running` 拍、终态由调用方在 `finalized` 判定之后一次性 emit（evaluator 与 decision 两会话步用 `Deferred`，因它们的终态取决于收口载荷是否在场）；`SettleMode::Immediate`（缺省，其余会话步）语义与既有逐字一致。MUST NOT 保留「先 emit passed 再发现无收口载荷」的自相矛盾拍（同实例既有 passed 又有 failed 终态会导致节点终态取决于 emit 序）。

缺席成因 SHALL 分两文案（判据 `transcript` 内是否含 `output_truncated` notice）：**输出被截断** → 「评估输出被截断（output_truncated），未产生 finish_step 收口产物」；否则 → 「未调用 finish_step 收口（相位 evaluator 会话 Completed 但无收口载荷）」。

落账 SHALL 内化为**相位收口动作** `settle_phase`（非计划步、非图节点）：相位内计划步全部走完后由 walker 调用一次——三分流按「产物在否」分离（test-execution 相位走 `test_outcome` + `mutation_outcome` 双槽机械 checklist → 评估相位走 `evaluator_turn` 的 checklist → 无二者（archive）走空 checklist，`derive_verdict([]) = Pass`），语义与既有三分流逐字一致、零 `phase == archive` 特判。`phase` / `attempt` / `skipped` 由 walker 盖戳，`ChecklistItem` 形状（`item` / `pass` / `evidence` 三字段）不变，`item` 为 md 静态清单「检查项」列的权威正文。落账产生的 `RunUpdate::Step` 与 `StepRecord` 审计行 SHALL NOT 存在（收口是相位机的固定动作，不是可观测步）。

#### Scenario: 收口载荷落账并推进

- **WHEN** evaluator 经 `finish_step` 提交合规 checklist（逐项 pass，report 1000 字符）且相位内所有计划步走完
- **THEN** evaluator 节点为其 attempt 内**唯一**实例且 passed（detail 含 `verdict=pass`）；`settle_phase` 以该 checklist 经写面 `phase_log` 落 eval 记录（verdict 由 checklist 推导）；`phase_next` 随后推进；无 `verdict_gate` / `phase_log` 节点、无 `feedback` 边

#### Scenario: 收口产物缺席即失败

- **WHEN** evaluator 会话以 `status = Completed` 结束但 `finalized` 为 `None`（模型自然结束、未调 `finish_step`）
- **THEN** 该 evaluator 节点呈 failed（detail 为「未调用 finish_step 收口」类文案），相位以 `Terminal::failed` 收口；状态库无新增 eval 记录、零反馈边重试、零 `settle_phase` 调用

#### Scenario: 截断成因可区分

- **WHEN** evaluator 输出因 `max_tokens` 截断收场（转录含 `output_truncated` notice）且 `finalized` 缺席
- **THEN** evaluator 节点 failed 的成因文案点明「输出被截断」而非「未调用 finish_step」，两者不共用同一段文案

#### Scenario: 确定性相位三分流互不误判

- **WHEN** 分别驱动评估相位（`evaluator_turn` 产物）、test-execution 相位（`test_outcome` + `mutation_outcome` 双槽产物）与 archive 相位（二者皆无）
- **THEN** `settle_phase` 三分支按产物在否分离，无按 phase 名判断、无跨分支误判；archive 分支落空 checklist 且 `verdict=pass`

#### Scenario: 收口判定先于终态拍

- **WHEN** evaluator 会话以 `status = Completed` 结束且 `finalized` 为 `None`
- **THEN** 该 evaluator 节点只出现一次终态拍且为 failed（`SettleMode::Deferred` 下 `run_worker` 只发 running、终态由 `step_evaluator` 在判定后发出）；MUST NOT 出现同实例 passed 后又被 failed 覆盖的拍序

#### Scenario: 收口不出节点不出审计

- **WHEN** 审查一次完整 run 的 `RunNodeRecord` / `StepRecord`
- **THEN** 无 `phase_log` 节点行、无 `StepKind::PhaseLog` 审计行；相位落账只体现为 `PhaseRecord` + `ChecklistItemRecord` 与 `active_phase` 清位

### Requirement: 决策协议

写面 `phase_next` 返回决策分叉触发（任意相位最新 fail 条目未挂决策会话；或窗口 fail 数达重试上限的标注变体）时，walker SHALL 唤起决策 agent（compose_turn 新会话，`ModelLevel::High`）；walker 自走同相位重跑 SHALL 退役（盲目重跑的会话消耗高于一次决策）。确定性相位（initialize / archive：executor / evaluator 双缺席）不触发决策，fail 落账照常同相位重路由。决策 agent 输入 SHALL 有界且来自 db 状态与写面响应：fail checklist（fail 项 + evidence）、失败条目 `report`（失败报告原文，见「失败升格落账与决策信息面」）、`change`（change **目录名**，供 agent 定位 `openspec/changes/<name>/` 与其中的 `proposal.md` 变更范围）、`allowed_backtrack_phases`（写面 `phase_next` 白名单，**随分叉错误响应下发**——walker MUST NOT 跨轮缓存（run 首轮即分叉时无「上一站」可缓存），MUST NOT 自相位表推导；每项 SHALL 携相位特性描述与该相位声明的可操作产物清单，描述 / 产物单源 = 本期相位表 `PhaseDefinition.description` / `PhaseDefinition.artifact_manifest`，随表分派不串味）、候选相位最近一次 eval report、`backtrack_window`（回溯重做窗口集合，透传自写面 error 响应——每项携发起相位 / 目标相位 / 两个泳道序 / 原因原文；walker MUST NOT 自读 store、MUST NOT 自相位表二次推导，判据单源见 desktop-workflow-write-face「回溯重做窗口推导与 prompt 携带」）。决策 prompt 白名单段 SHALL 逐条渲染 `- <相位 id>（<特性描述>）：<可操作产物段>`，供决策 agent 判断回溯目标（回溯即重做该相位产物；描述空串退化为 id-only 行，零声明产物渲染「无声明产物」）。决策输入 MUST NOT 携相位 retry 语义标记（retry 已退役，无「评估-only / 带 executor」二分支指引）。决策输出 SHALL 为**经 `finish_step` 工具提交**的封闭集**两动作**（本变更把 `ask` 迁出为独立工具，`ask` 不再是决策动作）：

- `{ action: "backtrack", to ∈ 白名单, reason ≤500 }` — 自治，walker 经写面 `backtrack` 执行；目标为失败相位自身即「重做本相位」（仅当该相位在白名单内）；
- `{ action: "stop", reason }` — 终止 run。

**无法裁决时 SHALL 调用 `ask` 工具**（`ask_user_question`，见 desktop-agent-execution「ask 工具协议与阻塞应答通道」与本文「流程内 ask 停等与双入口应答」）——该工具在同一 turn 内阻塞、应答后模型继续，MUST NOT 以决策动作的形式提交提问（`finish_step` 的 decision 形态 `enum` MUST NOT 含 `ask`，`question` / `options` 两个 property 随之删除）。`finish_step` 的 decision 形态 `description` SHALL 明示该指路（两动作 + 「无法裁决时调用 `ask_user_question` 工具（问题 + 非空选项）」）。

封闭集外的动作（含已退役的 `retry` 与已迁出的 `ask`）与形状漂移 SHALL 由 `finish_step` 的工具校验 `Err` **当场回灌**（is_error ToolResult，模型在同一 turn 内纠正重试）——MUST NOT 一次即打死 run，MUST NOT 跨轮计数。`DecisionAction` SHALL 只含 `backtrack` / `stop` 两变体（`Ask` 历史遗留已删除，不再为历史 `SystemNotice{finish_step}` 载荷保留反序列化兼容）——封闭集外的历史 `ask` 载荷 SHALL 在 schema / `validate` / 载荷提取三层同源拒绝，MUST NOT 保留第三变体、MUST NOT 为它保留 walker 防御臂。重做语义 SHALL 由白名单自含承载（单一载体）：`allowed_backtrack_phases` 含失败相位自身 ⟺ 该相位可重做（其 step 序列含 agent 步）；零 agent 步的相位（test-execution / archive）自身不入白名单——决策上下文里不存在「重做本相位」这个选项。

决策 prompt SHALL 增「回溯重做窗口」段：段内容 SHALL 复用写面渲染单点（MUST NOT 在 orchestration 侧另持第二份文案或第二份判据），只渲染各窗口的原因原文、以 `<backtrack reason>` / `</backtrack>` 定界、零相位 id 与零属性；集合为空时整段省略（不留标题）。段位置 SHALL 在 `## 失败相位报告` **之前**（段序最前，紧跟开头一句「相位…评估失败，需要你做出路由决策」之后）——背景信息比失败明细更宏观。该段与「可回溯白名单」段不构成语义混淆：白名单供 agent 选目标（携相位 id 与产物、有硬约束力），窗口段供 agent 知道为什么被叫回来（零相位 id、零约束力）。

段内条目数 SHALL 由写面下发的集合决定，且该集合的规模语义 MUST 写成双分支（与写面同一双分支，MUST NOT 只写其中一支）：**未超过写面上限（`MAX_BACKTRACK_WINDOWS`，0 / 1 / 2 层）时全量并集**（0 层即整段省略，1 / 2 层全部渲染，多窗互不暂停互不覆盖）；**超过上限时取创建序末位两层**，被裁的恒为创建序最早那条（等价于该组中 `from_index` 最大者；「最旧最宽」只是其常见口语后果）。越限裁剪的**唯一实现点**在写面「回溯重做窗口推导与 prompt 携带」——本侧对传入集合逐条渲染，MUST NOT 自行实现一次上限裁剪（第二套裁剪会与写面的并集语义分叉）；该常量定义在写面 `phase_table.rs`，本侧只引用其语义、不另行定义。

决策面携带窗口的收益 SHALL 如实记为**语义级**而非结构级：窗口段只渲染原因原文（不含 `from` / `to`），故「同一原因再次回跳同一目标」只能靠原因文本的语义理解识别，MUST NOT 宣称其与「渲染 `from` / `to` 的结构判据」等价。该降级已接受（现状决策 prompt 零历史回溯信息，弱化后仍显著优于现状；深层重复回跳仍由 `MAX_ROUNDS=20` 兜底）；升级路径为渲染 fn 单点加回 `from` / `to`，结构体与判据零改动。

决策 prompt SHALL 渲染**变更目录**一行（紧随开头一句、不改变既有段序与段内容）：`openspec/changes/<change>/`（`<change>` 取 `DecisionInput.change`，即 change **目录名**；MUST NOT 用 `change_id`——它是 UUID，拼出的路径不存在），并注明提案与变更范围见该目录的 `proposal.md`。该行**只补路径、不预抽内容**：agent 自行决定读不读、读哪一段（把内容塞进 prompt 会多一处文件解析与一处文本裁剪，且 `proposal.md` 形态可能漂移）。

决策 prompt SHALL 增「覆盖率不足的归因框架」段，且注入口径 SHALL 为**粗门控**：`input.phase == "test-execution"` 时恒注入（纯测试失败也会看到该段，属噪声但无害；MUST NOT 为区分「测试失败」与「覆盖率不达标」给 `DecisionInput` 增失败类别字段——那要多一字段 + 一处填充 + 一处测试，收益不足）。段首 SHALL 给出判定单位：覆盖率与突变结论按 `test-design.md` 的模块级章节聚合，不按单文件归因——同一模块的多个文件失败 / 覆盖不足按一个模块单元决定回退；内部文件不在直接测试单元内，其覆盖缺口不单独触发回退（test-only 补测按 proposal 范围）。段内容 SHALL 给出三类根因与各自的责任相位：

- **① 用例设计遗漏**（契约 / 文档已描述的场景、场景异常、边界没有对应用例）⇒ 回溯 `test-design`，重做测试设计；
- **② 文档落后于代码**（契约没跟上实现）⇒ 回溯契约写权相位（requirement 的 `dev-design` / test-only 的 `code-analyze`；`proposal` 亦可承接），修订接口定义并重走生成；
- **③ 模块间依赖与接口设计不合理**（模块里出现了与它职责不符的判定——典型形态是本该由调用方经**注入**传入的决策被写成模块内部的分支判断）⇒ 回溯 **契约写权相位**（requirement 的 `dev-design` / test-only 的 `code-analyze`；`proposal` 亦可承接）修订依赖与接口设计（责任相位不是 implement：实现只是照着错误的设计实现了一遍）。**该分支在模块文档里没有场景说明（本不该有），测试设计因此无从派生，覆盖率才出现空洞**——MUST NOT 把它当作契约缺陷：MUST NOT 为它新增 `x-unexpressible` 一类契约标注位，也 MUST NOT 登记为「契约词汇表达不出」。

**③ 的止损 SHALL 写进同一段**：此类问题往往是存量债务，修复可能牵动本次变更范围之外的模块 ⇒ agent 动手前 SHALL 对比 `proposal.md` 的「变更范围」：改动落在范围内 ⇒ `backtrack` 到契约写权相位；需要范围外重构 ⇒ `stop`（`reason` MUST 写清**根因**（哪个模块的哪条依赖 / 接口设计不合理）、**影响面**（需要动哪些范围外的文件 / 模块）、**建议**（是否值得单开变更））或先经 `ask_user_question` 征询用户后再决定——MUST NOT 擅自动范围外的代码。段位置 SHALL 在「失败清单」之后、「可回溯白名单」之前（先给判断依据，再给可选动作）；非 `test-execution` 相位的决策 prompt MUST NOT 含该段。

决策 prompt SHALL 另增「架构契约资产缺失的归因」段，注入口径同样为**粗门控**：`input.phase ∈ {"code-analyze", "test-design"}` 时恒注入，两相位文案分述。code-analyze 段 SHALL 说明本相位是 test-only 的契约写权相位（回溯本相位重做即可补落盘；白名单含 proposal 时也可回溯 proposal；其它非写权相位不能补）；test-design 段 SHALL 说明 T11 / T14 类失败的责任相位是白名单内的契约写权相位（`proposal` / `dev-design` / `code-analyze`——测试向工作流没有 `dev-design`，由 `code-analyze` 承接）：T11 重做 `test-design` 不能补落盘（该相位没有模型写权）；T14 由同一契约写权相位对齐 `design.md` 与接口定义（同名 / 同签名 / 同类型），或由设计决定在 `design.md` 明写「接口面留白 / 无可用契约」及原因。两段均 SHALL 要求回溯目标从白名单内选择，白名单不含写权相位时 `stop` 并说明缺口；段位置 SHALL 与覆盖率归因段同位（失败清单之后、可回溯白名单之前）；其它相位的决策 prompt MUST NOT 含该段。

决策 prompt 的「写权分工（缺陷类型 → 回哪个相位）」段（与 `phase` 无关、恒注入）SHALL 保持两行静态对照（拓扑类 ⇒ 回 proposal 补拓扑声明；登记类 ⇒ 回 dev-design / code-analyze），MUST NOT 掺入相位专属语境。

决策 prompt SHALL 另增「变更清单遗漏的归因」段，注入口径为**粗门控**：`input.phase == "code-review"` 时恒注入。段 SHALL 说明 C8 / C6 指向的文件不在 `design.md` 变更清单内（或清单外随动文件被 C6 点名）时是**变更清单漏登**，不是实现或评审相位的缺陷 ⇒ 回设计相位（`dev-design`）补登清单（术语 / 文案影响面普查，含仅注释 / 文案级文件），不在 implement / code-review 相位直接改，也不放宽 C8 的 diff ⊆ 清单判据；回溯目标 MUST 从白名单内选择，白名单不含写权相位时 `stop` 并说明缺口。该段 SHALL 为静态措辞、零入参，不新增 `DecisionInput` 字段、不扩白名单集合、不读候选报告或失败清单内容；段位置 SHALL 与覆盖率归因段同位（失败清单之后、可回溯白名单之前）；其它相位的决策 prompt MUST NOT 含该段。

决策决议的兑现 SHALL 依赖「每个 fail 条目只触发一次决策」语义：决策会话挂账（decision_session_id）后的同一条目 MUST NOT 重复触发决策分叉（该条目已进入过决策，不再重复分叉）。唯一合法重入路径 SHALL 为决策 backtrack——写面改写最新条目 `backtrack_to` → 下一轮 `phase_next` 的回溯分支先手接管路由（走不到两道分叉判断）→ 目标相位真执行 → 新落账 fail 条目无决策标记，触发点对新条目照常生效。MUST NOT 以「放行同相位重跑」作为兑现面：删掉该幂等闸后，fail 过的相位在重做 pass 后仍会因最新 fail 条目再次分叉、相位永不执行，直烧到 `MAX_ROUNDS=20` 硬失败。

写面 `backtrack` SHALL 对 `backtrack_to` 做白名单二次校验（工具侧兜底）：越权目标 SHALL 被拒绝且不落任何越权回跳账（状态库零变更）。决策收口后 walker SHALL 仍执行 `ensure_backtrack_allowed`（自包含校验无法覆盖的运行时门：白名单随 `phase_next` 动态下发）：通过则返回动作；越权 SHALL **一次即** `Terminal::failed`（文案携 `allowed` 列表；自环文案提示零 agent 步相位不支持重做）——动作裁决 SHALL 写 decision 节点 detail（见「驳回与动作裁决经节点 detail 可见」），MUST NOT 另立 gate 节点。

#### Scenario: 白名单条目携相位特性描述与可操作产物

- **WHEN** 决策 prompt 渲染可回溯白名单
- **THEN** 完整决策 prompt 的每条白名单行形如 `- <相位 id>（<相位特性描述>）：<可操作产物段>`（描述取本期相位表 `PhaseDefinition.description`、产物取 `PhaseDefinition.artifact_manifest`，随 workflow_type 分派——requirement / test-only 同名相位描述与产物不串味），产物段逐项渲染 `` `<相对路径>`（<产物标题>） ``、多项以「、」分隔，相位零声明产物时显式渲染「无声明产物」；评估 checklist MUST NOT 出现在产物段（PhaseRecord 投影、非相位声明产物），失败相位自身条目在描述后追加「（= 重做本相位）」

#### Scenario: 白名单内自治回跳

- **WHEN** test-execution#1 fail 且决策 agent 经 `finish_step` 提交 `{action:"backtrack", to:"test-gen", reason:...}`（test-gen 在白名单内）
- **THEN** walker 经写面 `backtrack` 落回跳记录（落库），`phase_next` 随后路由至 test-gen 重做，reason 随边标签可读；重做相位首节点 incoming 边为 `backtrack`

#### Scenario: 越权决议被兜底拦截

- **WHEN** 决策 agent 输出的 backtrack_to 不在 allowed_backtrack_phases 内（或写面 `backtrack` 被直接以越权目标调用）
- **THEN** walker 侧 `ensure_backtrack_allowed` 一次即判：decision 节点终态 failed、detail 携拒绝文案与 `allowed` 列表，run `Terminal::failed`（无第二轮纠正、无独立 gate 节点）；写面 `backtrack` 的二次校验对越权目标仍显式拒绝且状态库零变更（不落任何越权回跳账）

#### Scenario: ask 不再是决策动作

- **WHEN** 决策 agent 尝试经 `finish_step` 提交 `{action:"ask", question, options}`
- **THEN** 工具校验 `Err` 当场回灌（`action` 枚举只含 `backtrack` / `stop`，文案指路调用 `ask_user_question` 工具），run 不中断、不进入停等；同一 turn 内模型改为调用 ask 工具后问答照常成立

#### Scenario: 决策 ask 往返不再消耗整轮

- **WHEN** 决策会话中模型调用 `ask_user_question` 并获用户应答
- **THEN** 该决策 turn 继续（零 `Continue` 重开、零 `decision_answer_prompt`），模型随后在同一 turn 内以 `finish_step` 提交 `backtrack` 或 `stop`；决策会话数 1

#### Scenario: verdict fail 分叉与重做自含

- **WHEN** code-review#1 落 verdict=fail（评估-only 相位，自身在白名单内）且决策 agent 经 `finish_step` 提交 `{action:"backtrack", to:"code-review", reason:...}`
- **THEN** walker 唤起决策 agent 恰一次，回溯落账后同相位以新 attempt 真执行（重做本相位由白名单自含表达，`retry` 动作不存在）；重跑再落新 fail 条目时决策分叉对新条目照常触发。带 executor 相位（如 implement）verdict fail 同式分叉，重做携带失败清单段

#### Scenario: verdict fail 分叉与 retry 兑现

- **WHEN** 审查决策协议的兑现路径（本条为历史 scenario 名的存续面）
- **THEN** 原「`retry` 决议兑现」路径已退役（`DecisionAction::Retry` 删除、未知名由 `finish_step` 校验 Err 当场回灌），兑现语义改为「每个 fail 条目只触发一次决策」幂等闸 + 决策 backtrack 重入；重做本相位经回溯到自身兑现（见「verdict fail 分叉与重做自含」与「已决条目不重复分叉」）

#### Scenario: 已决条目不重复分叉

- **WHEN** 某相位最新 fail 条目已挂决策会话（decision_session_id 在案）后 `phase_next` 再被调用
- **THEN** 该条目不触发第二次决策分叉（幂等闸生效）；决策回溯到上游后重入产生的新 fail 条目（无决策槽位）照常分叉

#### Scenario: 决策 prompt 携回溯重做窗口段

- **WHEN** 失败相位落在某开放回溯窗口内且 walker 组装决策 prompt
- **THEN** prompt 含 `## 回溯重做窗口` 段，段内按创建序逐条渲染 `<backtrack reason>` / `</backtrack>` 包裹的原因原文；段索引小于 `## 失败相位报告` 索引；`input.backtrack_window` 的 `from_phase` / `to_phase` 字面量在 prompt 正文零命中

#### Scenario: 决策 prompt 的条目数与双分支一致且零二次裁剪

- **WHEN** 决策 prompt 用例分别以 2 条与 3 条窗口的 `DecisionInput.backtrack_window` 组装（生产路径上写面已按上限裁剪，3 条为直接构造的边界用例）
- **THEN** 2 条时两条原因全部渲染（≤ 上限的全量并集，按创建序升序）；3 条时同样逐条渲染输入集合、本侧不做任何裁剪（orchestration 只消费写面集合，`MAX_BACKTRACK_WINDOWS` 的裁剪不在此处发生）
- **AND** 生产路径不变式：写面下发的集合长度恒 ≤ `MAX_BACKTRACK_WINDOWS`，故 ≥3 层时决策 prompt 实际只见创建序末位两条（创建序最早那条、即该组 `from_index` 最大者已在写面被裁）

#### Scenario: 空窗口整段省略

- **WHEN** `DecisionInput.backtrack_window` 为空集合
- **THEN** 决策 prompt 零 `## 回溯重做窗口` 字样、零空标题残留；其余段序与内容逐字不变

#### Scenario: 窗口背景由写面透传而非本地推导

- **WHEN** 审查 `build_decision_input` 的取数面
- **THEN** 字段值原样取自写面 error 响应的 `backtrack_window`；函数体内零 store 读取、零相位表遍历推导窗口

#### Scenario: 覆盖率归因段按相位注入且段序固定

- **WHEN** 分别以 `phase = "test-execution"` 与 `phase = "implement"` 组装决策 prompt
- **THEN** 前者含判定单位（按 `test-design.md` 模块级章节聚合，不按单文件归因；内部文件覆盖缺口不单独触发回退）与三类根因（① 用例设计遗漏 → test-design、② 文档落后于代码 → 契约写权相位（dev-design / code-analyze / proposal）、③ 依赖 / 接口设计不合理 → 同一写权相位）与 ③ 的止损（范围外 ⇒ `stop`，`reason` 含根因 / 影响面 / 建议；或先经 `ask_user_question`）；后者零该段、零残留标题。前者段索引起点 SHALL 大于「失败清单」段末、小于「可回溯白名单」段起点（先判断依据、后可选动作）；粗门控如实成立（纯测试失败也会注入，属已接受的噪声）

#### Scenario: 契约资产归因段仅 code-analyze / test-design 注入

- **WHEN** 分别以 `phase = "code-analyze"` / `phase = "test-design"` 与 `phase = "test-execution"` / `phase = "implement"` 组装决策 prompt
- **THEN** 前两者各含「架构契约资产缺失的归因」段（各恰一处）：code-analyze 段指出本相位即 test-only 写权相位（重做可补落盘，白名单含 proposal 时也可回溯 proposal）；test-design 段指出 T11 / T14 的责任相位是白名单内的契约写权相位（`proposal` / `dev-design` / `code-analyze`；测试向工作流没有 `dev-design`，由 `code-analyze` 承接），T11 重做 test-design 不能补落盘，T14 由同一写权相位对齐两侧；后两者零该段、零残留标题；该段与覆盖率归因段同位（失败清单之后、可回溯白名单之前）

#### Scenario: 变更清单遗漏归因段仅 code-review 注入

- **WHEN** 分别以 `phase = "code-review"` 与其它相位（`proposal` / `dev-design` / `implement` / `test-execution` / `test-design` / `code-analyze` / 空串等）组装决策 prompt
- **THEN** 前者含「变更清单遗漏的归因」段恰一处：C8 / C6 指向的文件不在 `design.md` 变更清单内（或清单外随动文件被 C6 点名）⇒ 回设计相位（`dev-design`）补登清单（术语 / 文案影响面普查，含仅注释 / 文案级文件），不在 implement / code-review 相位直接改，也不放宽 C8 的 diff ⊆ 清单判据，回溯目标 MUST 从白名单内选择；段位置在失败清单之后、可回溯白名单之前；后者零该段、零残留标题、归因关键词零泄漏；恒注入的「写权分工」段仍只含两行静态对照（拓扑类 / 登记类），不掺入相位专属语境

#### Scenario: 变更目录渲染为目录名而非 id

- **WHEN** 以 `DecisionInput.change = "archi-contract-in-change-flow"` 与同一 run 的 `change_id`（UUID 形态）组装决策 prompt
- **THEN** prompt 正文出现 `openspec/changes/archi-contract-in-change-flow/` 与「`proposal.md`」指引（其余段序与段内容逐字不变）；UUID 字面量在 prompt 正文零命中；`build_decision_input` 的填充取 `ChangeDetail.name`（源码锚：函数体内零 `change_id` 参与该字段）

### Requirement: 失败升格落账与决策信息面

失败升格落账（test-execution / mutation-test 首败及此后每次失败）SHALL 写一条 fail PhaseRecord：`report` 携完整失败明细（test-execution = `findings_detail`、mutation-test = `feedback_text`，上限 `MAX_REPORT_CHARS = 2000` 字符，超长截断留省略号），`checklist` 恰一条 `pass=false`，evidence 为诊断摘要（`diagnose_brief` 口径）+ 报告目录，executor / evaluator / decision 三会话槽位恒 `None`（本相位零会话；决策会话槽位由 `decision-log` 另行挂账）。决策有界输入 `DecisionInput` SHALL 增 `fail_report: String`（取失败条目 `report` 原文）、`change: String`（change **目录名**，填充取 `ChangeDetail.name`——MUST NOT 用 `change_id`，渲染与用途见「决策协议」），并保留 fail checklist（fail 项 + evidence）、`allowed`（白名单，项 = 相位 id + 特性描述）、`candidates`（候选相位最近一次 eval report）、`backtrack_window`（回溯重做窗口集合，透传自 error 响应；渲染与判据归「决策协议」与 desktop-workflow-write-face「回溯重做窗口推导与 prompt 携带」，本条只登记它是决策输入的第五个有界面）；`eval_only` 字段 SHALL 删除（retry 退役后无消费者）。决策 prompt SHALL 增「失败相位报告」段（渲染 `fail_report`），并 SHALL 明示决策 agent 可用 `read` 工具读取报告文件（test-execution 的 `reports/test/summary.json`、突变的段级 / 归并报告）取全量明细。决策输入 MUST NOT 内联全量 findings / 存活突变体清单（有界：报告文本 ≤2000 字符 + checklist 项 + 候选 report）。

#### Scenario: 决策输入携完整失败报告

- **WHEN** test-execution 升格落账后唤起决策会话（findings 明细 1500 字符）
- **THEN** `DecisionInput.fail_report` 为该明细原文、决策 prompt 含「失败相位报告」段与读报告文件指引；`DecisionInput` 无 `eval_only` 字段

#### Scenario: 决策输入有界

- **WHEN** 失败明细超 2000 字符
- **THEN** 落账 `report` 与 `DecisionInput.fail_report` 均按 2000 字符截断（省略号留痕），决策 prompt 不含全量 findings 数组 / 存活突变体清单

#### Scenario: 报告目录可回查

- **WHEN** 决策 agent 依指引 `read` 报告树
- **THEN** evidence 中的报告目录路径可解析到 `summary.json` 与逐 suite / 段级报告（升格落账与 runner 落盘同锚，路径零改写）

#### Scenario: 决策输入窗口字段与既有面并列

- **WHEN** 升格落账后唤起决策会话且失败相位落在开放窗口内
- **THEN** `DecisionInput` 同时携 fail checklist / `fail_report` / `allowed` / `candidates` / `backtrack_window` 五面；新增字段不改变其余四面的取值与有界纪律（报告 ≤2000 字符、候选 report 不内联全量 findings）

### Requirement: run 双 root 组合与 exec root 解析

change run SHALL 以双 root 组合执行（能力语义见 desktop-change-worktree）：`change_flow_start` SHALL 解析 exec root——记录 `exec_root` 在案 → 该绝对路径；`exec_root=None` 且 `worktree` 在案 → 该 worktree 绝对路径；两者皆 `None`（legacy）→ 主 workspace root（访问器单点，`is_dir` 校验与文案沿用）——`RunRequest.root` SHALL 恒为 exec root，会话 cwd（`turn.root → SessionCtx.workspace_root`）、工件根（`Layout::resolve`）、git diff 与检查器（static-check / test-execution）执行目录 SHALL 全部随 exec root 落位。`RunRequest` SHALL 另携 `worktree: Option<String>`（**host**，即 git 落位目录；legacy → `None`）作 git 步与回收的唯一锚：walker 的 git 步 MUST NOT 从 exec root 反推 host（`reset --hard` 全树 vs `clean -fd` / `ls-files` 子树，反推即半域 / 缩域），legacy 判据 SHALL 读 `request.worktree.is_none()`、MUST NOT 以 `request.root == request.main_root` 这类路径相等代理判定（子目录 workspace 下二者恒不等，代理的成立只是巧合）。store / db 半边 SHALL 恒以 workspace root 解析：`compose_turn` 的 store 半边为命令层预解析注入的 workspace root 库实例，worktree 路径 MUST NOT 进入 `for_root`；`StoreSnapshot` 的 fs 半边（产物发现 / detail 装配）取 exec root、db 半边取注入的 store 实例（既有构造形态天然满足）。相位状态机零 fs、会话 resume 链（记录不存 cwd）MUST 保持零改动。SDK 路径沙箱前缀校验以 exec root 为锚（既有机制零改动），worktree change 的文件编辑囚于 worktree 内（只读四工具不受路径沙箱限制）；worktree 内 `git diff HEAD` 恰为本 change 编辑集（「变更文件上下文降级 git diff」requirement 的 diff 面语义在 worktree 内自然收窄，无模板改动）。

#### Scenario: worktree run 全链落执行根

- **WHEN** 以带 worktree 记录的 change 发起 run（假引擎驱动一相位）
- **THEN** executor / evaluator 会话 cwd = 执行根（根 workspace 下即 worktree 根）、static-check 与 test-execution spawn 的执行目录 = 执行根、git diff 上下文取自 worktree 且仅含本 change 编辑集；`RunRequest.worktree` 携 host

#### Scenario: 子目录 workspace 的三根分离

- **WHEN** workspace root 为 git 仓库子目录（`rel = packages/desktop`）的 change 发起 run
- **THEN** `RunRequest.main_root` = workspace root、`RunRequest.root` = `host/packages/desktop`、`RunRequest.worktree` = `host`；会话 cwd / Layout / 检查器 spawn 均落执行根；归档与 initialize 的 git 步（`restore_baseline` / `worktree_snapshot` / `commit_all`）收到 host

#### Scenario: store 身份恒 workspace root

- **WHEN** 审查 worktree change run 的组合根装配与 compose_turn 调用
- **THEN** store 实例由命令层以 workspace root `for_root` 解析后注入（provider / 会话 / 建档 / StepRecord 落 workspace 库），全程无以 worktree 路径进 `for_root` 的调用点

#### Scenario: legacy run 零变化

- **WHEN** 以 `worktree=None` 的存量建档 change 发起 run
- **THEN** exec root 解析为主 workspace root、`RunRequest.worktree = None`（legacy 判据的唯一来源），既有 run 全链（cwd / Layout / diff / 检查器 / 快照）语义零变化

#### Scenario: 并行 change 各自 worktree

- **WHEN** 同 workspace 两个带各自 worktree 的 change 同时发起 run（假引擎）
- **THEN** 两 run 互不干扰（各自 exec root 的编辑 / diff / 检查隔离），db 写入经既有进程内并发支撑

### Requirement: 运行控制命令面

命令面 SHALL 提供 change run 的控制入口，命令体收拢为编排运行时公共 API 的薄包装（沿三件事纪律）：

- **发起**：按 change id 发起 run（id → 记录解析 worktree / name），`auto_next_phase` 参数（bool；false=默认停等节奏，true=自动确认模式）与「按指定 phase 停止」参数（形态 design 定稿；archive 为固定停止点）随发起定格并透传 walker；发起 SHALL 先解析 exec root；沿 agent 执行先例提前 resolve（run 记录进入运行态后即返回），RunRecord 起始行（status=running）SHALL 随发起建立；
- **停止**：终止当前 WorkerAgent 会话并收敛 run 为受控终态（archive 相位进行中的停止复用本命令）；对非运行态目标幂等忽略；
- **应答**：ask 中断态下回传用户应答——**通道唯一**：命令 SHALL 经 run 的当前会话 id（`current_session(root, change_id)`）转投会话级 ask 注册表（`AskRegistry`，见 desktop-agent-execution「ask 工具协议与阻塞应答通道」），MUST NOT 维护第二套应答通道（原 `answer_tx` 槽与 `wait_answer()` 退役，`grep` 零命中）。无运行 run / 无当前会话 / 无等待方 SHALL 显式 `Err`（前者文案携 change id，后两者含「无等待中的 ask」）；命令层 MUST NOT 清理停等态（清理单点在 ask 执行体返回后，见「流程内 ask 停等与双入口应答」）；
- **确认**：phase 间停等点（含 archive 前停等点）的用户确认（继续 / 终止）——受理与清理语义逐字不变：同一把注册表锁内先解除停等态（`status` 回 `running`、`archive` 载荷槽同刻清空）、再向等待方投递并广播失效通知，解除条件为「当前 status 恰为该停等态」。

**读路统一（推拉反转）**：`get_change_detail`（或其扩展）SHALL 一次返回「库读史 ∪ 内存在飞 run」统一视图——库面 runs / steps 读史并入在飞 run 的状态 / 停等与 ask 载荷 / RunEntry 步表，合并发生在读时；客户端 MUST NOT 双命令拼接（`useChangeDetail` + `useChangeFlowRun` 双真相源拼缝退场；归档链 `useArchiveFlow` 第三真相源随 archive_flow 命令面退役）。`RunUpdate` SHALL 降位为变更通知：客户端收通知后自行重查统一视图。stop / confirm / answer 控制面 SHALL 维持请求-应答形态不变。

运行状态 Channel SHALL 与 agent 执行流同构。发起前置校验 SHALL 覆盖：目标 change 已建档、无同 workspace 同 change 并行 run——并行冲突键 SHALL 为 `(workspace root, change id)` 复合——无建档的 change SHALL 显式拒绝发起。

#### Scenario: 发起提前 resolve 与通知流

- **WHEN** 前端发起某 change 的 run
- **THEN** invoke 在 run 进入运行态后即 resolve（run 起始行已落），后续节点 / 相位状态变化经 Channel 以变更通知流出，客户端收通知重查统一视图；终态以通知收尾

#### Scenario: 通知触发重查统一视图

- **WHEN** run 运行期间某步状态变化通知到达（含 archive 相位步）
- **THEN** 客户端经单命令统一视图重查（库读史 ∪ 在飞 run 含步表），无第二命令拼接、无前端载荷累积

#### Scenario: 归档前停等确认续走

- **WHEN** run 到达 archive 前停等点，用户在停等面选择继续（或终止）
- **THEN** 确认后 walker 进入 archive 相位执行至收口；终止则 run 收敛为受控终态；停止命令对 archive 相位运行中目标幂等生效

#### Scenario: 停止幂等

- **WHEN** 对已收口（completed / stopped / failed）的 run 调停止命令
- **THEN** 幂等忽略：状态不变、不报错、不产生新事件

#### Scenario: 发起前置校验与复合键并行

- **WHEN** 对无 db 建档的 change 发起 run、或同 workspace 同一 change 已有运行中的 run 再次发起
- **THEN** 发起命令显式 `Err`（呈现未建档或并行冲突原因），不进入运行态、不落任何账；不同 change / 不同 workspace 不受影响

#### Scenario: stop-before-phase 随发起透传

- **WHEN** 前端发起 run（含「按指定 phase 停止」参数），随后另一 run 以不同停止点发起
- **THEN** 两 run 各自按发起参数定格停止点；archive 为固定停止点不随参数省略而自动归档

#### Scenario: 控制面请求-应答不变

- **WHEN** 用户对 waitingAsk 态应答、对 phase 间停等确认、对运行中 run 停止
- **THEN** 三控制命令沿既有请求-应答契约执行（提前 resolve / 幂等 / 回流驱动语义不变），不经通知通道

#### Scenario: ask 应答经会话 id 单通道转投

- **WHEN** 命令层受理一次 ask 应答
- **THEN** 命令先取该 run 的当前会话 id（无会话 → `Err`），再向 ask 注册表投递该 id 与应答文本（用户原文；结构由执行体铸造）；投递成功即 `Ok`，等待方收到原文；命令体内零注册表条目操作、零通知广播、零停等态清理（清理由 ask 执行体返回后单点执行）

#### Scenario: 重复应答与迟到应答显式失败

- **WHEN** 同一 ask 被应答两次，或 run 已收口后补答
- **THEN** 第二次与迟到应答均返回显式 `Err`（「当前无等待中的 ask」类文案），MUST NOT 幂等 `Ok`、MUST NOT 改写任何会话状态

#### Scenario: 停等态解除与 confirm 侧不变

- **WHEN** 一次 phase 间停等确认被受理
- **THEN** 与本次变更前逐字一致：同一把锁内先解除停等态（`status` 回 `running`、`archive` 槽清空）、再投递并广播失效通知；解除条件为「当前 status 恰为该停等态」，`Finished` 已先到时终态 MUST NOT 被倒灌回运行中；失效通知复用 `RunNotice::Step`（`Ask` / `ConfirmWait` 在通知面表示「新停等开始」，MUST NOT 用作解除信号）

### Requirement: V1 范围与边界留痕

以下边界 SHALL 作为 V1 显式限制留痕（后续变更偿还，不由实现隐式吸收）：

1. **引擎随默认 agent 解析（SDK 承载）**：change 执行会话经组合根缺省解析（当前 workspace 默认 agent）发起——CLI 租户已随 retire-cli-engine 退役，change 执行由 SDK 租户承载。原「引擎恒 CLI」依据随桌面相位知识静态化（desktop-phase-prompts：14 个纯静态 prompt、MUST NOT 携带插件 Agent / MCP 工具假设——插件已退役，该条为防回退护栏）与插件整体退役失效；原「SDK 引擎 MUST NOT 承载 change 执行」禁令同步退役。change run 发起自此依赖 SDK 连接配置（默认 sdk agent + provider），缺失时按既有显式 `Err` 面失败并引导管理页，MUST NOT 静默回退。
2. **工作流类型**：requirement 与 test-only 工作流全链；bug-fix 相位表后续独立 change。
3. **计划图静态编译期、非通用图引擎**：计划图（workflow → phase → step 序列 + 依赖边 + artifact 清单）SHALL 为编译期 const 表 + `include_str!` 静态装配，MUST NOT 实现运行时加载的通用图引擎或图定义文件格式；执行图（节点 + 边）为 db 落库的运行记录，MUST NOT 上位为路由权威（路由仍问 `phase_next`）。原「walker 只硬编码 walk 本相位循环图」表述随本变更翻案显式立项（step 序列下沉为 `PhaseDefinition.steps`）。
4. **file_log 载体退役**：desktop run 与视图全链零 file_log 触点（git diff 供变更上下文）为既定裁定；外部归档对账（openspec CLI 归档改名后的 db status 翻转时机）留 design 定稿（见 proposal 待决问题）。

（原「sessionAnchors 精度损失」「sweep-phase 缺口」两条边界随写面进程内锚点复活而消失，不再留痕；原「file_log 不记录」边界随本变更升级为载体退役，不再是单侧不写；原「protect-files 护栏缺口」边界随桌面原生写入保护落地（`crates/infra/agent/src/sdk/protect/`，loop 守卫链第四段，见 desktop-write-protection）而偿还，按同款惯例**不再留痕**——已偿还的边界留在清单里只会稀释真边界，防回退职责归 desktop-write-protection 的不变量，与引擎形态无关。）

#### Scenario: 边界留痕可考

- **WHEN** 查阅本 spec
- **THEN** 四条边界均可考（含计划图静态编译期翻案留痕），后续变更无需重新论证是否知情

#### Scenario: 已偿还边界不留痕

- **WHEN** 审查四条边界清单
- **THEN** 清单不含已偿还项（护栏缺口 / sessionAnchors 精度 / sweep-phase / file_log 不记录）
- **AND** 写入保护的不变量只在 desktop-write-protection 承载，不由本清单重复声明

#### Scenario: 引擎边界生效

- **WHEN** 审查 walker 发起 WorkerAgent 会话的引擎解析路径
- **THEN** 走组合根缺省解析（当前 workspace 默认 agent）构造引擎，SDK 租户承载、无 CLI 分支；默认 agent 缺失或 SDK 连接配置不齐时显式 `Err`（管理页引导），change run 发起依赖 SDK 连接配置

### Requirement: 版本交付

本变更 SHALL 将 `packages/desktop/package.json` 的 `version` 由 `0.4.37` 升级为 `0.4.38`（`src-tauri/tauri.conf.json` 经 `../package.json` 自动跟随，`src-tauri/Cargo.toml` 版本不随动）。

#### Scenario: 版本号升级

- **WHEN** 本变更实现完成（归档时执行版本升级）
- **THEN** `packages/desktop/package.json` 的 version 为 0.4.38，`src-tauri/Cargo.toml` 版本不随动

### Requirement: run 落库写缝与累积器驻服务端

run 落库写缝 SHALL 收在 walker 侧单点：`walk_run` 终态出口（`guard.finish` 处）一次完成终态更新 + 节点整包 + 边整包 + active_phase 处置（同事务，desktop-change-state-store「run 执行图落库」「启动标定与 active_phase 悬挂处置」）；`ChangeFlowControl` SHALL 保持进程内零 IO 不变量（不持 store 句柄，store 写经 walker 侧 port / 命令层装配注入）。累积器 SHALL 移驻服务端并升级为**节点 + 边双累积**：`RunEntry`（注册表条目）自持节点列表（全词汇、emit 序、`instance_no` 分配）与边列表（feedback / retry / backtrack 显式落边），walker 经 `RunGuard::emit` 间达零变化；重挂快照 SHALL 含 nodes + edges（重挂恢复不再恒空）。启动装配 SHALL 执行启动标定（残留 running → interrupted，操作面见 desktop-change-state-store）。停止 / 会话失败 / 决策解析失败 / 相位预算耗尽等一切 run 死亡路径 SHALL 汇聚同一 finish 落包出口（终态出口唯一既有不变量）。

#### Scenario: 写缝单点与 control 零 IO

- **WHEN** 审查 walker 终态路径与 control 源码
- **THEN** 落包仅出现在 walk_run 终态出口一处；control 无 store 句柄、无 IO 调用（进程内纯状态不变量保持）

#### Scenario: 全死亡路径同一出口

- **WHEN** run 分别以 completed / stopped（用户停止）/ failed（会话失败、决策解析失败）收口
- **THEN** 三路径均经同一 finish 落包出口：终态 + reason + 节点整包 + 边整包 + active_phase 处置单事务落库，库读史与内存面终态一致

#### Scenario: 重挂恢复节点与边完整

- **WHEN** run 运行中（已 emit 多节点与 feedback 边）视图重挂后读取快照
- **THEN** 快照 nodes 与 edges 与已 emit 逐条一致（emit 序、`instance_no` 稳定），后续通知继续触发重读；不依赖前端累积

### Requirement: 相位 prompt 组装面（模板渲染 change 名 + 动态 append）

executor / evaluator 会话 prompt SHALL 以写面下发的角色知识文本（desktop-phase-prompts / desktop-workflow-write-face）为主体；change 名 SHALL 经唯一模板占位符 `{{change}}` 由写面在 `build_phase_response` 内以记录 `name` 渲染（Tera，autoescape=false），渲染发生在写面、orchestration 只消费已渲染文本。其余动态面 SHALL 全部 append 而非模板替换：回溯重做窗口段（见「决策协议」与 desktop-workflow-write-face「回溯重做窗口推导与 prompt 携带」）、失败反馈段（门禁修复注入 / fail 重试注入；**同源格由写面整段省略**，见下）、输出协议附录（evaluator）、decision 两动作与有界输入段（决策会话）与一句「无法裁决时调用 `ask_user_question` 工具」指路。prompt 组装 MUST NOT 使用 `<change>` / `<phase>` 模板替换（该两占位符已退役）。段序 SHALL 为「静态主体（`{{change}}` 已渲染）→ 回溯重做窗口段 → 失败反馈段（门禁修复注入）→ 输出协议附录（evaluator）」：窗口段是失败反馈段的上位语境（前者答「为什么这个相位被叫回来」，后者答「本相位这次错在哪」），MUST NOT 倒置于反馈段之后；单行「回溯原因」形式已退役（窗口段完全取代，单点渲染）。该段序 SHALL 以**两段并存**为前置条件：同源格（写面判据：覆盖当前相位的开放窗口集合中存在 `from_phase == 当前相位`）下失败反馈段整段缺席，序退化为「静态主体（`{{change}}` 已渲染）→ 回溯重做窗口段 →（evaluator）输出协议附录」。反馈段的在场性 SHALL 完全由写面下发的 prompt 文本决定：orchestration MUST NOT 依据 `PhaseNextOutcome.backtrack_window` 自行抑制、裁剪或补回反馈段，MUST NOT 另持一份「同源」判据（判据单源 = desktop-workflow-write-face「回溯重做窗口推导与 prompt 携带」）。窗口段的条目数与裁剪完全由写面下发的集合决定（写面常量 `MAX_BACKTRACK_WINDOWS`：≤ 该上限时全量并集、超限取创建序末位两层；双分支完整表述见「决策协议」与 desktop-workflow-write-face「回溯重做窗口推导与 prompt 携带」），orchestration 侧 MUST NOT 二次裁剪、亦不定义该常量。**verdict 裁决内化后动态面 SHALL NOT 含任何「verdict 解析失败修复注入」**——纠错由 `finish_step` 工具在同一 turn 内闭合，不产生跨轮反馈注入。**协议形状不进 prompt 主体**：`finish_step` 与 `ask_user_question` 的 description / parameters 形状 SHALL 由**工具挂载面**承载（挂载清单 + 动态 schema），MUST NOT 作为 prompt 正文重复一遍——prompt 侧只留「何时收口 / 何时提问」的各一句指引与落账归属红线。`decision_answer_prompt`（ask 应答的唯一再提示面）SHALL 随 ask 停等内移一并退役（应答不再开新一轮，`grep` 零命中）。`WorkerTurnRequest.provenance.source_ref = <change>/<phase>/<role>/<attempt>` 与 `root` / `model_level` 结构化通道不变——phase / attempt 盖戳不依赖 prompt 文本。

#### Scenario: change 名经模板槽位渲染

- **WHEN** walker 发起 executor / evaluator 会话
- **THEN** prompt 中 `{{change}}` 已渲染为写面记录的 `name`（产物路径 / 命令内为裸名），零 `{{…}}` 残留
- **AND** prompt 主体为静态角色知识文本，无 `<change>` / `<phase>` 模板替换痕迹

#### Scenario: 反馈注入仍 append

- **WHEN** static-check / archi-check 失败走定向反馈边
- **THEN** 修复反馈文本以 append 注入同一 executor 会话 prompt（不重写静态主体）
- **AND** 回溯场景改为 append 回溯重做窗口段（单行回溯原因行零残留）

#### Scenario: 段序窗口段先于反馈段

- **WHEN** walker 为一个既落在回溯窗口内、又带 fail 重试反馈、且**不是**该窗口发起相位的相位（异源并存格）组装 evaluator prompt
- **THEN** 序为「静态主体（`{{change}}` 已渲染）→ 回溯重做窗口段 → 失败反馈段 → 输出协议附录」；窗口段索引小于失败反馈段索引，输出协议附录仍在最后

#### Scenario: 决策 prompt 指路 ask 工具而非承载其形状

- **WHEN** 审查决策会话 prompt 文本与工具 definitions
- **THEN** prompt 只含两动作说明与一句「无法裁决时调用 `ask_user_question` 工具（问题 + 非空选项）」；`question` / `options` 的字段形状只出现在该工具的 parameters 中；`decision_answer_prompt` 全仓零命中

#### Scenario: 同源格反馈段由写面省略

- **WHEN** 写面路由回某开放窗口的发起相位（其最新条目即回溯标记行），`PhaseNextOutcome.executor` / `evaluator` 的 prompt 已不含 `⚠️ 上次评估未通过` 段
- **THEN** walker 原样下发该 prompt（零补写、零依据 `backtrack_window` 的本地抑制 / 补回分支），executor / evaluator 请求的 prompt 中窗口段在场、反馈段缺席
- **AND** 源码审查确认 orchestration 侧零「同源」判据、零 `from_phase ==` 类比较、零 `retry_feedback` 概念

#### Scenario: 决策 prompt 不受同源抑制

- **WHEN** 失败相位自身即某开放窗口的发起相位，决策分叉进入决策会话
- **THEN** 决策 prompt 仍携失败清单段、`## 失败相位报告` 段与 `## 回溯重做窗口` 段（决策面消费 `DecisionInput.fail_report` / checklist / `backtrack_window` 三面，同源抑制只作用于相位 prompt 渲染层）

### Requirement: 角色要点静态化（role_brief 退役）

`core/orchestration/src/prompt.rs` SHALL 删除 `role_brief` 15 行静态表与 `strip_call_agent`（角色自述已溶解进 desktop-phase-prompts 各 md）。`executor_prompt` SHALL 不再前置「你以角色…」+ role_brief 段，改为直出静态 prompt 主体（不再消费 `agent_type`）；`evaluator_prompt` SHALL 仅追加输出协议附录。`prompt.rs` MUST NOT 残留按角色名分发要点的逻辑。

#### Scenario: role_brief 退役

- **WHEN** 审查 `prompt.rs` 与 executor prompt 组装
- **THEN** 无 `role_brief` 表、无 `strip_call_agent`、无 `__CALL_AGENT` 解析
- **AND** executor prompt 主体直出静态 md 文本（角色自述已含于其中）

#### Scenario: evaluator 协议仍唯一追加

- **WHEN** 组装 evaluator prompt
- **THEN** 仅追加输出协议附录，无角色要点前导、无 `__CALL_AGENT` 相关处理

### Requirement: evaluator 输出协议瘦身

`evaluator_protocol` 输出协议附录 SHALL 要求 evaluator **调用 `finish_step` 工具收口**（形状与落账红线由工具参数给出；MUST NOT 要求在最终消息输出任何 JSON 对象、MUST NOT 说明 `verdict` / `phase` / `attempt` / `skipped` 字段——verdict 由 checklist 推导、其余由 walker 按 provenance 盖戳）。协议 SHALL 声明落账归属红线（评估落账由桌面编排代写，agent 只产结论、不写任何落账数据含 `workflow.json`），MUST NOT 点名插件时代的 MCP 工具（`phase_log` / `phase_next` / `phase_start` / `backtrack`——桌面工具面不存在这些名字，点名只会诱发幻觉调用）；checklist 至少一项、逐项含 `id`（取自 prompt `## Check List` 表首列）+ `title`（同表第二列「检查项」原文，见「checklist 项标题的搬运与权威校验」）+ `pass`（布尔）+ `evidence`（事实依据，含 `file:line`）；`report` ≤ `MAX_REPORT_CHARS`。协议附录 MUST NOT 与 schema description 各写一份 `title` 取值措辞（措辞单点落位见「checklist 项标题的搬运与权威校验」的「模型可见的取值要求」条：二者择一，由 design 定稿）。

#### Scenario: 协议改为工具收口

- **WHEN** 读取 evaluator 输出协议附录文本
- **THEN** 要求「调用 `finish_step` 收口」
- **AND** 无「输出一个 checklist JSON 对象」「形状为 `{ verdict, report, checklist }`」类要求，无「输出 phase / attempt / skipped 字段」要求
- **AND** 仍含落账归属红线与 `report` 上限

#### Scenario: 逐项字段枚举含标题

- **WHEN** 读取 evaluator 输出协议附录的 checklist 逐项字段枚举
- **THEN** 含 `id` / `title` / `pass` / `evidence` 四项，`title` 指明取 prompt `## Check List` 表第二列原文
- **AND** 该附录不重复书写「逐字」等取值措辞的第二份表述（`title` 取值纪律的措辞单点在 schema description 与附录之间只占一处）

#### Scenario: 退役修复注入零命中

- **WHEN** 审查 `prompt.rs` 的动态面组装
- **THEN** 无「verdict 解析失败」相关文案与注入分支（`verdict_fix_prompt` / `decision_fix_prompt` 已退役，`grep` 零命中）

### Requirement: 计划图与执行图对齐与步粒度回退

计划图（源码，desktop-workflow-write-face「相位定义有序 step 序列与 artifact 清单」）与执行图（db，desktop-change-state-store「run 执行图落库」）SHALL 经 **step kind + phase + attempt + instance_no** 对齐：执行图节点是计划 step 的运行时实例，节点身份键 SHALL 为 `(run_id, phase, attempt, step, instance_no)`；执行图边 SHALL 显式落 `RunEdgeRecord`，`edge_kind ∈ { forward, feedback, retry, backtrack }`——archive 相位九步串行为 forward 边，无回边；`retry` 为存量解码专用（新写面 MUST NOT 产出，查询面投影前屏蔽），决策回溯到自身的重做入口边为 `backtrack`。计划图 MUST NOT 落库（定义恒为编译期静态）；执行图 MUST NOT 上位为路由权威。回退（backtrack）的语义单位 SHALL 保持 phase 粒度；本变更 MUST NOT 把回退载荷改为 step 粒度。**开相与相位收口 SHALL NOT 出现在任一侧**：`enter_phase` / `settle_phase` 是相位机的固定动作（无计划步、无节点、无审计行），故辅助步退场后计划图与执行图的步集合仍逐一对齐；`phase_start` / `phase_log` 两词仅存量节点行可达。

#### Scenario: 节点身份稳定且 feedback 独立

- **WHEN** 同 phase 同 attempt 内 static-check 失败触发 executor 修复重跑，随后决策回溯到该相位自身（重做）
- **THEN** executor 首次与修复各为 `instance_no` 递增的独立节点，feedback 边指向前一节点；重做产生新 attempt，其相位入口边为 `backtrack`（新写面 MUST NOT 产出 `retry` 边）

#### Scenario: 归档步为 forward 边

- **WHEN** archive 相位一次 run 收口后查询执行图
- **THEN** 归档 9 步节点以 forward 边串行落 `RunEdgeRecord`，零 feedback / retry / backtrack 边；`run_id` / `from_node_key` 两二级索引可达

#### Scenario: 边四值与查询

- **WHEN** 审查一次含前进 / 反馈 / 回跳的 run 执行图
- **THEN** forward / feedback / backtrack 三 kind 齐备且 `run_id` / `from_node_key` 两二级索引可达（`retry` 仅存量解码面可达、投影面屏蔽）；`backtrack` 边指向白名单内目标相位首节点（含指向失败相位自身相位的重做入口）

### Requirement: 确定性相位空 checklist 落账

archive 相位（无 evaluator、无 checklist 的确定性相位）SHALL 在**相位收口动作** `settle_phase` 以空 checklist 落账：`settle_phase` 在 test_outcome 分支之后、evaluator 分支之前插入 archive 分支——构造 `PhaseLogInput { phase: "archive", report: String::new(), checklist: vec![], skipped: false, executor/evaluator/decision 三槽位 None }` 并直接 `run_phase_log`。落账 SHALL 复用既有 `derive_verdict([])=Pass` 口径（空 checklist = 无条件通过），零 `if phase == archive` 特判、零新增落账函数。三分流按「产物在否」分离：archive 相位无 TestExecution 步（test_outcome 恒 None）、无 Evaluator 步（evaluator 产物恒 None），仅命中空 checklist 分支。

#### Scenario: 空 checklist 落账 pass

- **WHEN** archive 相位 9 步走完进入相位收口
- **THEN** `run_phase_log` 以空 report + 空 checklist 落 `verdict=pass` 的 PhaseRecord，`active_phase` 清位（phase_log 单事务），`phase_next` 随后路由 done

#### Scenario: 三分流互不误判

- **WHEN** 分别驱动评估相位（evaluator 产物）、test-execution 相位（test_outcome 产物）与 archive 相位（空 checklist）
- **THEN** `settle_phase` 三分支按产物在否分离，无按 phase 名判断、无跨分支误判

### Requirement: 发起前置校验类型分派（严格拒绝未知类型）

`change_flow_start` 前置校验 SHALL 保留「`phase_table(record.workflow_type)` 返回 `None` → 显式拒绝」的门：`"requirement"` / `"test-only"` 出线放行（test-only 进表后自然放行），其余（含空白 / bug-fix）SHALL 显式 `Err`。错误文案 SHALL 通吃 `{requirement, test-only}`，MUST NOT 再写死「V1 仅 requirement」、MUST NOT 引入「未知类型静默跑 requirement」的 fallback。walker 全程 SHALL 不新增 workflow_type 分支——相位序 / 步序列仍由写面 `phase_next` 依 `record.workflow_type` 下发的相位表承载。

#### Scenario: test-only 发起放行

- **WHEN** 对已建档 `workflow_type="test-only"` 的 change 调用 `change_flow_start` 前置校验
- **THEN** 校验通过（test-only 相位表在位），run 按 `TEST_ONLY_TABLE` 相位序走（proposal → code-analyze → … → archive）

#### Scenario: 未知类型显式拒绝

- **WHEN** 对 `workflow_type="bug-fix"`（或空白）的 change 调用 `change_flow_start`
- **THEN** 显式 `Err`（文案含 `{requirement, test-only}` 支持面），不进入运行态、不落任何账

### Requirement: MutationTest 步接线与失败升格

walker SHALL 在 test-execution 相位按 `TEST_EXECUTION_STEPS` 步序列（`TestExecution → MutationTest`，定义见 desktop-workflow-write-face）顺序执行：TestExecution 结论 pass 后才执行 MutationTest 门禁步（`ToolCommand::MutationTest` 经 `MutationRunner` port 由 checks 边界 infra 实现）；TestExecution fail / error 首败即升格、截断余下步回 `phase_next` 进决策分叉——「测试 / 覆盖率修绿后再执行突变」由「升格截断 + 决策回溯后真重跑」天然保证，walker MUST NOT 在 TestExecution 未 pass 时发起突变 spawn。两步 `on_fail` SHALL 均为 `OnFail::Escalate`：失败即零会话代写 fail checklist 经写面 `phase_log` 落账（report 携完整明细、evidence 携摘要 + 报告目录），随后回 `phase_next` 进决策分叉；相位内 MUST NOT 存在反馈边（`feedback_limit` 的 test-execution / mutation-test 计数面删除）。反馈边注入对象 SHALL 仅剩 static-check / archi-check 失败注入 executor。`settle_phase` 的 test 分支 SHALL 消费 `test_outcome` + `mutation_outcome` 双槽（机械 checklist 双槽，见 desktop-test-execution）；archive 分支双槽恒 None（三分流按「产物在否」分离语义不变）。

#### Scenario: 拆步时序绿后才突变

- **WHEN** TestExecution 首次 fail（升格交决策）后经决策回溯修复重入并通过
- **THEN** MutationTest 仅在 TestExecution pass 后执行；决策等待与修复期零突变进程 spawn，步序列零乱序；重入为独立 attempt

#### Scenario: 突变失败零会话升格

- **WHEN** MutationTest 首次以 `conclusion=Fail`（未达标）或 `conclusion=Error`（段中断）收场
- **THEN** 零 WorkerAgent 会话请求、一条 fail PhaseRecord（「突变测试」一项 `pass=false`，executor / evaluator / decision 三槽位 None）、回 `phase_next` 进决策分叉；MUST NOT 注入修复会话

#### Scenario: 双槽分支分离不误判

- **WHEN** 分别驱动 test-execution 相位（test_outcome + mutation_outcome 双槽产物）与 archive 相位（双槽恒 None）
- **THEN** `settle_phase` test 分支消费双槽机械 checklist，archive 分支仅命中空 checklist 分支，互不误判

### Requirement: 步级时间戳与 token 消耗随行

步状态行 `ChangeStepState` SHALL 增四字段并全链随行：`started_at: i64`（UTC unix 毫秒，域内 `now_millis()` 口径）、`ended_at: Option<i64>`（running 恒 None）、`token_input: Option<u64>` / `token_output: Option<u64>`（本步 turn 增量，仅 WorkerAgent 步终态有值，缺席合法缺省）。`StepSettle` SHALL 同步扩四字段（emit 载荷收窄面）。

**时间铸造 SHALL 收 `emit_node` 单点**（复用既有 `now_millis()`，MUST NOT 新增时钟注入缝——收口时刻铸造只在生产路径消费）：

- running emit：`started_at = now`、`ended_at = None`、token 两值 None；
- 终态 emit（passed / failed / stopped）：`ended_at = now`，随行 `started_at = now`（该值是否被采信由合并侧裁定）。

**合并语义（`accumulate_node`）SHALL 为**：`started_at` 无条件保首见（running emit 落值后不被终态 emit 顶替，终态行携带的同刻值被丢弃）；`ended_at` / `token_input` / `token_output` 与 `session_id` 同款「some 才覆写」。节点累积器（`RunEntry.nodes`）、活面快照（`ChangeRunSnapshot` / `ActiveRunView`）与收口整包（`finish_command` → `RunNodeEntry`）SHALL 逐字段同值透传，零逻辑分支。辅助步退场后生产路径**已无双 emit 之外的瞬步形态**（`enter_phase` / `settle_phase` 零 emit），故「单 emit 首见即真值」这一半语义 SHALL 仅由直构用例承载，MUST NOT 因无生产例而删除该合并分支。

**token 求和 SHALL 在 `run_worker` 终态 emit 前单次落值**：对 `outcome.transcript` 的 `AgentEventKind::TurnDone.usage` 求 in / out 两键之和（`worker.run(turn).await` 收口后 transcript 已含 TurnDone——终态单次落值即会话结束后累计结果，MUST NOT 建二次刷新通道）；usage 缺席（引擎未返回）= None；工具步 / Git 步恒 None。token 求和函数 SHALL 唯一实现于 core/agent（`AgentEventKind::TurnDone` 定义所在 crate，orchestration 已依赖；agent crate 禁 workspace 内依赖而函数仅吃 `&[AgentEvent]` 天然合规），infra/store 的会话统计 SHALL 引同一实现（依赖方向 infra → core 不可反向，MUST NOT 保留双实现）。`RunUpdate::Step` 载荷随 `ChangeStepState` 自动扩展，IPC 通知 kind-only 降位形态（载荷不出进程、客户端收通知重查统一视图）MUST NOT 改变。

#### Scenario: 双 emit 起止落值与首见保留

- **WHEN** 某 WorkerAgent 步经 running emit（时刻 T0）后于时刻 T1 以 passed 收口（终态 emit）
- **THEN** 合并后节点 `started_at == T0`（终态行携带的 T1 起始值被丢弃）、`ended_at == T1`；活面快照与收口整包同值

#### Scenario: token 本步增量落值

- **WHEN** `run_worker` 收口的 `outcome.transcript` 含两条 TurnDone（usage 各 `input_tokens` / `output_tokens`）
- **THEN** 终态节点 `token_input` / `token_output` = 本步 transcript 内 TurnDone usage 各键求和；usage 全缺席的会话两值为 None；同 run 的 static-check 工具步节点两值恒 None

#### Scenario: 停止与崩溃面

- **WHEN** 用户停止 run 使在飞 WorkerAgent 步以 stopped 收口（或进程被杀、终态 emit 未达）
- **THEN** stopped 路径同有 `ended_at`；被杀路径节点留 running 形态（`ended_at` 恒 None），零补值逻辑

#### Scenario: 求和函数单源

- **WHEN** 审查 orchestration 与 infra/store 对 TurnDone usage 求和的实现触点
- **THEN** 唯一实现居 core/agent，两消费方同源引用；store 会话统计输出与上移前逐字段一致；orchestration 依赖面零 infra 新增

#### Scenario: 通知面零影响

- **WHEN** 运行中步状态变化触发 Channel 通知
- **THEN** IPC 通知仍为 kind-only（载荷不出进程），客户端经统一视图重查取到含四字段的节点行；通知契约零变化

#### Scenario: 单 emit 首见即真值

- **WHEN** 以直构 `ChangeStepState` 注入单条终态 emit（时刻 T，无 running 先行拍）
- **THEN** 合并后节点 `started_at == ended_at == T`（耗时 0ms），无特判分支；该分支语义不因辅助步退场而无生产例而删除

### Requirement: initialize 基线检查相位执行体

Walker SHALL 以两表表头一次性 `initialize` 相位（`INITIALIZE_STEPS`，见 desktop-workflow-write-face「相位定义有序 step 序列与 artifact 清单」）承接变更流程启动前的基线绿门：步序 `Clean → StaticCheck → ArchiCheck → TestExecution`（开相与相位收口不在 `steps` 内，由 `enter_phase` / `settle_phase` 承载），全部**检查** SHALL 在 exec root 内执行（主仓未提交改动不进 worktree，基线语义纯净）；**恢复（Clean 步）SHALL 锚 host 全树**——`reset --hard` 覆盖全树而 `clean -fd` 只认 cwd 子树，锚 exec root 会得半域恢复（域外 tracked 改动被丢、域外 untracked 垃圾留下），故 Clean 的锚恒为 `RunRequest.worktree`（host）。initialize 相位 SHALL 为确定性相位（零 executor / evaluator / decision 会话，全程零 WorkerAgent）：

- **Clean 步**（vcs 直调先例同归档 git 步，不经 ToolCommand 枚举）：walker 经 `ArchiveVcsPort::restore_baseline(host, 排除面)` 恢复 worktree 至基线态（锚 = `RunRequest.worktree`（host），MUST NOT 传 exec root；非 git 仓根输入由 `restore_baseline` fail-closed `Err`）——tracked 修改 reset、untracked 清除，排除面 = foundation 共享的依赖与工具产物树名单（node_modules / dist / build / target / coverage / .nyc_output + dot 目录，见 desktop-checks-domain「依赖与工具产物树名单共享单源」）+ `openspec/` 工件树（proposal 等过程文档与报告树为未跟踪面，MUST NOT 被 clean 删除）。Clean 步 MUST 仅在 host 在案（`RunRequest.worktree.is_some()`）时执行；失败即 `Terminal`（`on_fail=None`）。
- **StaticCheck / TestExecution 步**：复用既有检查域 runner（`StaticCheckRunner` / `TestExecutionRunner`，报告槽位为 baseline 变体，见 desktop-test-execution「baseline 报告槽位与树隔离」），MUST NOT 执行 mutation（基线检查明确不含突变）。两步声明 `on_fail=Terminal`：失败 SHALL 以 `Terminal` 收敛 run failed，MUST NOT 走反馈边（无 agent 会话可注入，重试基线无意义）。失败文案 SHALL 区分：test-execution `conclusion=Error`（环境 / 配置问题——引导查配置与环境后重新发起）与 `conclusion=Fail`（测试红——引导在基线上修复测试后重新发起）；static-check 失败引导在基线上修复后重新发起；文案 SHALL 携 baseline 报告目录路径供回查。
- **ArchiCheck 步（本挂载点为全量基线检查）**：复用既有架构漂移门禁 runner（`ArchiCheckRunner`，报告槽位恒 `ReportSlot::Archi`——**MUST NOT** 落 `reports/baseline`），命令 SHALL 为 `ToolCommand::ArchiCheck { change_id, mode: ArchiCheckMode::Full }`，变更集为空且 `steps.rs` MUST NOT 触碰 vcs 缝（全量模式忽略变更集；增量口径在基线上恒 `noChanges` = 空转，见 desktop-archi-gate「门禁挂载点」）。该步声明 `on_fail=Terminal`：`passed` → 节点 passed 后继续 test-execution；`failed`（`errors` 或模型结构错）→ 节点 failed + `Terminal::failed`（文案为基线架构专用模板，携 `reports/archi` 目录——三检查步不共用文案）；`skipped`（无模型）/ `noChanges`（零可判文件）→ 步 passed，但 detail MUST 逐字写「未检查（无模型）」/「未检查（无可判文件）」，MUST NOT 冒充「检查通过」（未接入架构模型的工作区 MUST NOT 因本步被阻断）；取消 → 节点 stopped + run stopped（fault 先于结论）。该臂 MUST NOT 发起 WorkerAgent 会话、MUST NOT 消耗反馈边计数、MUST NOT 自动改写模型或源码。

相位收口 SHALL 由 `settle_phase` 以机械 checklist 纯桌面代写（零 agent，沿 `test_execution_phase_log_input` 先例——steps 含 TestExecution 步则 `test_outcome` 自动挂载、三分支天然分派），report 指向 baseline 报告目录，三会话槽位恒 `None`；ArchiCheck 步的既存面（`mode=full`）MUST NOT 改变该分派（判据是「steps 是否含 TestExecution 步」，MUST NOT 引入按步新增分支）。

一次性语义 SHALL 由既有落账机制天然成立：任一步 `Terminal` 失败时 PhaseRecord 零 initialize 条目（图节点照常落 `RunNodeRecord` 留痕可回查）→ 再发起时 `phase_next` 仍路由 initialize、Clean 步清残留后干净重试；全绿 pass 落 PhaseRecord（机械 checklist，verdict=pass）→ 持久跳过（后续 run 不再重跑基线检查）。**三检查步在一次性语义上完全同权**：archi 基线红与 static 红、测试红一样，零 PhaseRecord 条目、零「部分检查已通过」残留。initialize 收口后的 phase 间停等 SHALL 与全相位一致（`auto_next_phase=false` 时照常 `ConfirmWait` 停等，零特判豁免）。legacy 记录（`ChangeRecord.worktree=None` ⟺ `RunRequest.worktree = None`——判据 SHALL 读后者，MUST NOT 以 `root == main_root` 路径相等代理）SHALL 整相位短路：步序列零执行、零 spawn、零判定（含 archi 全量扫描零执行）、主仓 MUST NOT 被 reset 或 clean，以 `enter_phase` → `settle_phase(skipped=true)` 收口（跳过因注明 legacy 主仓执行无 worktree 基线，一次性持久同 pass 语义）。

#### Scenario: 全绿序曲与一次性跳过

- **WHEN** 新建 requirement change 发起 run（基线 static-check、archi-check 与 test-execution 全绿，auto_next_phase=true）
- **THEN** initialize 相位先于 proposal 执行：Clean / StaticCheck / ArchiCheck / TestExecution 四节点按序上图（零 WorkerAgent 会话），checks 域两报告落 `reports/baseline`、漂移报告落 `reports/archi`；相位收口机械 checklist 落账 pass 后后续相位照常推进；同 change 再次发起 run 时 initialize 被持久跳过（零重跑）

#### Scenario: 基线 static-check 红 Terminal 停止

- **WHEN** 基线 static-check 失败（真件 shim 配置为红）
- **THEN** run 以 `Terminal` 收敛 failed，文案引导「在基线上修复后重新发起」并携 baseline 报告目录；PhaseRecord 零 initialize 条目、零反馈边注入；后续步（含 archi-check 与 test-execution）零执行；再发起时 Clean 步恢复基线后重试

#### Scenario: 基线 archi-check 红 Terminal 停止

- **WHEN** 基线全量架构判定返回 `errors` 非空或 `model.structuralErrors` 非空（且 static-check 已绿）
- **THEN** archi-check 节点 failed（detail 为诊断摘要）、test-execution 步零执行；run 以 `Terminal::failed` 收敛，终态文案为基线架构专用模板并携 `reports/archi` 目录；零 WorkerAgent 会话、零反馈边计数、模型与源码零改写；PhaseRecord 零 initialize 条目；再发起时 Clean 恢复基线后重跑四步

#### Scenario: 基线无模型不阻断

- **WHEN** 观察根下不存在架构模型（`<archi_dir>/models` 缺席或零 `*.toml`）
- **THEN** archi-check 节点 passed 且 detail 逐字「未检查（无模型）」，流程继续 test-execution；run 不因本步失败，报告 `status = skipped` 原样保留

#### Scenario: test-execution Error 与 Fail 分文案

- **WHEN** 基线 test-execution 分别以 `conclusion=Error`（框架探测失败 / spawn 失败等环境问题）与 `conclusion=Fail`（测试红）收场
- **THEN** 两者均以 `Terminal` 停止 run，但终态 reason 文案可辨：Error 引导查配置 / 环境，Fail 引导修基线测试；两态不共用同一段文案，且两者都与基线架构文案相异

#### Scenario: clean 恢复基线且排除面保留

- **WHEN** 上一次 run 失败后 worktree 残留未提交代码改动与 untracked 文件，再发起进入 initialize 的 Clean 步
- **THEN** tracked 修改被 reset、untracked 残留被清除，worktree 恢复基线态（**全树范围**：host 根与执行根子树内的残留一并清除）；node_modules / dist / build / target / coverage / .nyc_output 与 dot 目录、`openspec/` 工件树原样保留（依赖与过程文档不丢，后续基线测试可跑、已落产物与既存 `reports/archi` 报告可读）

#### Scenario: 子目录 workspace 的 Clean 锚 host 全树

- **WHEN** 子目录 workspace（`rel = packages/desktop`）的 worktree change 进入 initialize 的 Clean 步，且 worktree 内存在两类残留：执行根内的 tracked 修改、执行根之外的 tracked 修改与 untracked 文件（上一轮手工实验）
- **THEN** `restore_baseline` 收到 host（`RunRequest.worktree`）；host 全域的 tracked 修改被 reset、全域 untracked 被清除（无半域残留）；`openspec/` 工件树与依赖产物树原样保留；节点 detail 与既有文案形态一致

#### Scenario: legacy 整相位短路

- **WHEN** 以 `worktree=None` 的存量记录发起 run
- **THEN** initialize 步序列零执行（零 vcs / 零检查 spawn / 零架构全量扫描），主仓零 reset 零 clean，相位经 `enter_phase` + `settle_phase(skipped=true)` 落账（跳过因可见），后续相位照常路由

#### Scenario: 收口停等与全相位一致

- **WHEN** 手动档（auto_next_phase=false）run 的 initialize 相位收口落账 pass
- **THEN** run 照常进入 phase 间停等（`ConfirmWait`），用户确认后续走 proposal；无「发起即确认」特判豁免

### Requirement: 停止贯通到进程执行（cancel 传播）

run 的停止信号 SHALL 由「相位 / 步边界观测」贯通到**运行中的外部进程**：

- **注册表侧**：`RunEntry` SHALL 持取消标志（`foundation::cancel::CancelFlag`，与既有取消 `watch` 同道），`begin_run` 时铸造；`request_stop()` SHALL **双写**——既有 `watch::send_replace(true)` 保留（停等 / 应答等待的异步观测面不变）**且** `cancel_flag.set()`（无订阅者也不丢位）；重复停止幂等。
- **控制柄侧**：`RunGuard` SHALL 暴露 `cancel_flag() -> CancelFlag`（克隆共享同一原子，供同步读取）。
- **请求侧**：`ToolStepRequest` SHALL 增 `cancel: CancelFlag` 字段；三个检查域 runner port 签名 SHALL 各加一参——`StaticCheckRunner::run(root, name, slot, cancel)`、`TestExecutionRunner::run(root, name, slot, cancel)`、`MutationRunner::run(root, name, files, patch, cancel)`。
- **透传侧**：`LocalToolSteps` SHALL 把 `step.cancel` 透传给三 runner（`steps.rs`）；walker 的 `run_tool` SHALL 在**单点**以 `guard.cancel_flag()` 填充该字段（MUST NOT 逐调用点各写一遍取值逻辑）。
- **终态语义（本变更改判，取代过渡形态）**：取消使 runner 以 `fault = Some(RunFault::Stopped)` 正常返回产出（MUST NOT 返回 `Err("执行已取消")`）；walker 按「执行面归因 RunFault 与门禁步分派」把该步节点收敛 `stopped`、run 收敛 `Stopped`——MUST NOT 收敛为 failed。此前「run failed 的过渡形态」表述 SHALL 视为已被本要求取代，MUST NOT 在 spec / 代码注释中留第二套口径。

#### Scenario: 停止运行中的检查步秒级收敛

- **WHEN** user 对正在执行 static-check / test-execution / mutation 步的 run 发停止命令
- **THEN** 取消标志置位 → 执行体终止进程树（不残留 rustc 类子孙）→ runner 返回 `fault = Some(Stopped)` → 该步 `stopped`、run 在秒级收敛 `stopped`（MUST NOT 等命令自然结束，如等 340–393 s 的 suite 跑完）

#### Scenario: 双写幂等且无订阅者不丢

- **WHEN** 对同一运行中 run 连续两次调停止命令，或该 run 当前无任何 watch 订阅者
- **THEN** 两次调用均不报错（幂等），且第二次后 `RunEntry` 的取消标志仍为已置位（`CancelFlag::is_set()` 为真）——置位不因无订阅者丢失

#### Scenario: 停止终态为 stopped

- **WHEN** 停止导致检查步取消（`fault = Stopped`）
- **THEN** 该步节点 status 为 `stopped`、run 终态为 `stopped`（非 `failed`）；图上不呈现「执行已取消」失败文案，MUST NOT 有 failed 节点残留

#### Scenario: 缺省取消信号零行为变化

- **WHEN** 既有测试 / 非取消路径以 `CancelFlag::never()` 构造 `ToolStepRequest` 与 runner 调用
- **THEN** 行为与本变更前逐字等价（执行体走正常完成臂、`fault` 与取消无关），既有 walker / steps / port 测试除新增 `fault` 字段字面量外零改动

#### Scenario: 透传单点

- **WHEN** 审查 walker 中 `ToolStepRequest` 的构造点
- **THEN** `cancel` 仅在 `run_tool` 一处从 `guard.cancel_flag()` 取值填充，各步函数不各自取值；`steps.rs` 仅做字段透传不做决策

### Requirement: 执行面归因 RunFault 与门禁步分派

walker SHALL 把「执行面归因（检查结论之外的原因）」作为独立载荷承载，与「检查结论」彻底分开：

- **载荷**：`orchestration::port` SHALL 定义 `RunFault`（`Stopped` = 用户停止 / `Environment(String)` = 环境错误摘要），并为 `StaticCheckOutcome` / `TestExecutionOutcome` / `MutationTestOutcome` 各增 `fault: Option<RunFault>`（`None` = 结论本身有效）。`RunFault` MUST NOT 出线（不进 IPC、不进 `RunUpdate` / `RunNodeRecord` 载荷、不改 `src/types/generated/bindings.ts`）。
- **分派序（fault 先于结论）**：五处门禁步执行体 SHALL 先查 `fault` 再查 `passed` / `conclusion`：

  | 步执行体 | `fault = Stopped` | `fault = Environment` | `fault = None` |
  |---|---|---|---|
  | `step_static_check`（implement / test-gen） | 节点 `stopped` + `Terminal::stopped` | 节点 `failed` + `Terminal::failed` | 既有定向反馈边 / 升格分支 |
  | `step_static_check_terminal`（initialize 基线） | 节点 `stopped` + `Terminal::stopped` | 节点 `failed` + `Terminal::failed` | 既有基线红文案分支 |
  | `step_test_execution` 及其 `escalate` / `terminal` 执行体 | 节点 `stopped` + `Terminal::stopped` | 节点 `failed` + `Terminal::failed` | 既有 pass / 升格 / 基线三态分支 |
  | `step_mutation_test`（escalate） | 节点 `stopped` + `Terminal::stopped` | （mutation 不产此面） | 既有 pass / 升格分支 |

- **`Environment` 的收敛语义**：`Environment` MUST 一律收敛 `Terminal::failed`，且 MUST NOT 升格相位 fail（MUST NOT 代写 fail `phase_log`、MUST NOT 回 `phase_next` 进决策分叉 / 重试）、MUST NOT 注回 executor（MUST NOT 发起任何 WorkerAgent 会话、MUST NOT 消耗 static-check 反馈边计数）。理由：环境坏的相位重试必然再失败，把预算花在 agent 修复上是纯消耗。
- **`Stopped` 的收敛语义**：`Stopped` MUST 收敛 `Terminal::stopped`（run `stopped`），节点 status 为 `stopped`（非 `failed`），详情仅记「用户请求停止」类停因——MUST NOT 呈现为失败。
- **终局文案（本变更改为按成因分型）**：环境面 SHALL 有专用文案常量 `TXT_ENV_STATIC`（static-check）与 `TXT_ENV_TEST`（test-execution），内容 MUST 含：① 门禁名 + 「无法完成（环境错误）」定性；② `{fault}` 摘要；③ 报告目录（test-execution 面）。`{fault}` 摘要面 SHALL **按成因分型**，两类各自齐备且 MUST NOT 互相套用：

  | 成因 | `{fault}` 摘要 MUST 含 | MUST NOT 含 |
  |---|---|---|
  | 文件锁 / 瞬态耗尽 / 超时（既有面） | 占用进程名清单或「未定位占用者 + 可能为内核过滤驱动」、被锁文件路径、已自动重试次数（「每次重试会跳过已完成部分」）、环境侧处理指引（请 IT 在安全软件中排除 workspace **父目录**，逐 worktree 排除无效） | —— |
  | 命令行超平台长度上限（本变更新增，见 desktop-test-execution「命令展开长度预算与安全降级」） | 「harness 限制、非被测代码问题」定性、展开长度 / 平台预算 / 文件数三个数字、「收窄 suite includes 或拆分 suite」动作 | 占用者点名、被锁文件、重试次数、安全软件排除指引（成因不同，误引会把用户引向环境侧排查） |

  环境面文案与基线红文案（`TXT_BASELINE_STATIC_FAILED` / `TXT_BASELINE_TEST_FAILED` / `TXT_BASELINE_TEST_ERROR`）MUST 可辨：前者归类「环境错误」，后者引导「在基线上修复后重新发起」，MUST NOT 复用同一段文案。分型只影响 `{fault}` 摘要的装配方（checks 域单点），walker 侧两个模板常量与 `settle_fault` 逻辑 MUST 零改动。

#### Scenario: 环境错误不烧预算

- **WHEN** static-check 以 `fault = Some(Environment(…))` 收场（瞬态耗尽）
- **THEN** walker 不发任何 WorkerAgent 请求（修复会话计数为 0）、不代写 fail checklist、不调 `phase_next` 分叉；该步节点 `failed`、run 收敛 `failed`，终态 reason 含「已自动重试 N 次」与占用进程名

#### Scenario: 基线环境错误同样停给用户

- **WHEN** initialize 相位的基线 static-check / test-execution 以 `fault = Some(Environment(…))` 收场
- **THEN** run 以 `Terminal::failed` 收敛，文案为 `TXT_ENV_STATIC` / `TXT_ENV_TEST`（携占用者与重试次数），MUST NOT 落基线红文案（不误导用户去修基线）

#### Scenario: 停止收敛 stopped 而非 failed

- **WHEN** 用户停止运行中的检查步，runner 以 `fault = Some(Stopped)` 返回
- **THEN** 该步节点 status 为 `stopped`（非 `failed`）、run 终态为 `stopped`，图上无红节点、无「失败」措辞

#### Scenario: 真红分派零变

- **WHEN** static-check / test-execution 的产出 `fault == None` 且结论为红（`passed == false` / `conclusion != Pass`）
- **THEN** 走既有分支：static-check 定向反馈边（计数 +1、≤5 次后升格）、test-execution 升格交决策；行为与既有 spec 逐字一致

#### Scenario: 文案可辨

- **WHEN** 分别触发基线 static-check 环境错误与基线 static-check 检查红
- **THEN** 前者文案引导「排除 workspace 父目录（安全软件）」（含占用进程名），后者文案引导「在基线上修复后重新发起」；两段文案不共用同一句引导

#### Scenario: 命令行超限文案按成因分型

- **WHEN** test-execution 因展开长度超平台预算且不可安全降级以 `fault = Some(Environment(…))` 收场
- **THEN** run 收敛 `Terminal::failed`、节点 `failed`（零 WorkerAgent、零决策分叉、零 fail checklist 代写），终态 reason 展开为 `TXT_ENV_TEST` 且 `{fault}` 段含长度 / 预算 / 文件数与「收窄 includes 或拆分 suite」动作；MUST NOT 出现占用者点名、被锁文件、「已自动重试 N 次」或安全软件排除指引

#### Scenario: fault 不出线

- **WHEN** 审查 IPC 载荷与生成绑定
- **THEN** `RunFault` 未出现在 `RunUpdate` / `RunNodeRecord` / `bindings.ts` 中，生成物随重导出入库，过期由提交前人工核对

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
- **反馈的处置提示按缺陷类别分两句（本变更新增第二句）**：文本 SHALL 含一条固定提示模板，按报告里出现的判据类别各出现一次——① **拓扑类**（缺元素 / 缺边 / `kind` 错）：「先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例」；② **登记类**（`entry` / `path` / `apis` / `types` / schema / doc）：「改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现」。**`types` 只是登记字段全集的措辞**——没有 `types` 专属 kind（`ArchiDriftKind` 仍 8 值、`FixScope` 仍 9 值）；`types` 名字参与既有 `undeclaredApi` / `unusedDeclaration` 的并集对账，该清单 MUST NOT 被读成「已有 types 专属 finding」，也 MUST NOT 为它新增 `FixScope` 变体。两句来自**同一常量**（不是两份文案常量，装配在 `infra/archi` 的 `compose_text`，本层只透传 `outcome.diagnostics`），且 MUST NOT 依赖 `prompts/` 静态角色 md 的措辞（其余 **11 份**字节零变化；三份 planner md 由历史轮 `archi-assets-phase-responsibility` 按写权分工改写——本轮 `relation-types-and-line-semantics` 对 14 份角色 prompt 零改动）；缺任一类判据时该句不出现。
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

#### Scenario: 违例注入同一 executor 会话（code-analyze）

- **WHEN** code-analyze 相位 executor 收口后 ArchiCheck 步报一条 `apiMissing`（元素 `path` 下有源文件）
- **THEN** 步节点 `failed`（detail 含该违例摘要、零 `mode` 字样），反馈边计数 +1，`WorkerRole::Executor` 以 `continue_session` 发起一轮修复会话，新修复节点 `instance_no` 递增并以 `feedback` 边连回；修复后重跑本步

#### Scenario: 两处反馈边挂载同式

- **WHEN** 分别以 `status = errors` 的报告驱动 code-analyze / implement 两处挂载
- **THEN** 两者都进 `step_archi_check_feedback`（各自独立计数，上限取各自步声明）；任一处连续超限即经相位收口代写 fail checklist 并回 `phase_next` 进决策分叉，evaluator 步不执行。dev-design 不挂本步（实现面未改动，契约先行必然 `apiMissing`），模型结构 / 契约格式错误由同相位的 `ApiGenerate` 拦下

#### Scenario: 零 vcs 取数与两类提示

- **WHEN** 审查 `steps.rs` 的 `ArchiCheck` 臂与反馈文本模板
- **THEN** `change_edit_set` 零调用、`ArchiveVcsPort` 零引用；报告同时含「缺边」与 `apiMissing` 时注入文本含两句处置提示（回 proposal / 在本相位修），只含一类时只出对应一句；`prompts/` 其余 **11 份** md 字节零变化，三份 planner md 由历史轮 `archi-assets-phase-responsibility` 按写权分工改写——本轮 `relation-types-and-line-semantics` 对 14 份角色 prompt 零改动（零改动面见 proposal 的 AC-10）——本步对 md 措辞零依赖
- **AND** 本层只断言**透传**（`fix_prompt` 逐字含 `outcome.diagnostics`、零新增文案、零类别判断）；两句的装配与取舍归 `infra/archi` 的 `compose_text`，语料 `runner_test.rs`（见 `desktop-archi-gate`「ArchiCheck 步结论语义与反馈边」）

### Requirement: 脚本步运行中输出引用前置上抛

工具步 port SHALL 承载「输出引用上抛」通道，使脚本步（static-check / test-execution）在**运行中**即可暴露 `output_ref`：

- `ToolStepRequest` SHALL 增字段 `on_output_ref: Option<OutputRefSink>`；`OutputRefSink` SHALL 为 `Arc<dyn Fn(&str) + Send + Sync>` 的 newtype（`Clone`；手写 `Debug` 与 `PartialEq` / `Eq`——`Arc::ptr_eq` 身份语义，沿 `CancelFlag` 的「`Eq` = 同一底层对象」先例）。其构造面 SHALL 为 `pub fn new(run: impl Fn(&str) + Send + Sync + 'static) -> Self`（**跨 crate 可见**）：生产唯一路径是 `walker::run_tool`，但 `crates/infra/checks` 的顺序不变量用例（AC-11）必须能在回调内断言「上抛时刻 live `.log` 已在」，`pub(crate)` 会使该臂结构性不可写。投递面 SHALL 为 `pub fn emit(&self, exec_id: &str)`。
- `StaticCheckRunner::run` 与 `TestExecutionRunner::run` SHALL 各增末位形参 `on_output_ref: Option<OutputRefSink>`；实现（`crates/infra/checks`）在 live 记录文件**已创建之后**调用它一次（顺序与语义见 desktop-checks-domain「输出记录收敛到 infra/exec」）。**未提供或未调用 = 老行为**——既有测试 mock runner 只需在实现签名上补一个形参（忽略即可），其行为断言 MUST NOT 被迫改写。
- `walker::run_tool` SHALL 增 `identity: Option<StepIdentity>` 形参（`phase` / `attempt` / `step` / `instance_no` 四段），在位时为该步组装 `OutputRefSink`，回调内补发一拍带 `output_ref` 的 `running` 步状态；五位脚本步（static-check 两处 + test-execution 两处 + mutation-test 一处）传 `Some(identity)`，其余工具步传 `None`。
- 补发拍 SHALL 经 `ChangeFlowControl` 的现有累积器合并：`accumulate_node` 既有的「`output_ref` some 才覆写」语义 MUST NOT 改变——补发拍只补字段、MUST NOT 新增节点、MUST NOT 覆盖 `started_at`（保首见）、MUST NOT 改动 `status` 之外的在位值。
- 发射器 MUST 为 `'static`：回调跨 port 边界时不能借用 `&RunGuard`，故 SHALL 经 `RunGuard::emitter() -> StepEmitter`（持 `(root, change_id)` 复合键 + `Arc<ChangeFlowControl>`）重建，`StepEmitter::attach_output_ref(phase, attempt, step, instance_no, exec_id)` 复用同一铸造单点。
- **emit 面收口**：`StepSettle`、`emit_node`、`now_millis` SHALL 归位 `crates/core/orchestration/src/control.rs`（与 `accumulate_node` / `attach_session` 同文件、与 `RunGuard` 同模块），成为**铸造点单点**——`ChangeStepState` 加字段时只有一个地方要填、编译器可兜。walker 侧 SHALL 只扩一行 `use`，全部既有 `emit_node(guard, …)` 调用点（源码形与参数）MUST NOT 改动。
- 本上抛链 MUST NOT 改变 `RunUpdate` / `RunNotice` / `ChangeStepState` 的线面形状与 bincode 版本（`output_ref` 字段本就在案），MUST NOT 引入新通知类型。

#### Scenario: running 拍补发与终态同 id

- **WHEN** 假 runner 在 `run` 内回调 `on_output_ref("exec-x")` 后返回 `output_ref = Some("exec-x")` 的产出
- **THEN** 图上该节点先出一拍 `running + output_ref = Some("exec-x")`、终态拍同值；节点总数为 1（补发拍被就地合并，无重复节点）

#### Scenario: 未提供回调即老行为

- **WHEN** 以 `on_output_ref: None`（或 mock runner 从不调用回调）执行 static-check / test-execution 步
- **THEN** running emit 的 `output_ref` 仍为 `None`、终态拍按产出回填；零补发拍、零额外通知；既有 mock runner 只补一个未使用的形参即可通过编译，其行为断言零改写

#### Scenario: 补发拍不扰动既有合并语义

- **WHEN** 节点已有 running 拍（`started_at` 已铸），随后收到补发拍（携 `output_ref`）与终态拍
- **THEN** `started_at` 保持首见值、`ended_at` 与 token 仅 some 才覆写、`status` 按拍次推进；节点位置保持首次 emit 序

#### Scenario: emit 铸造单点归位后调用面零改

- **WHEN** 审查 `walker.rs` 与 `control.rs` 的 `emit_node` / `StepSettle` / `now_millis` 归属，与全部 `emit_node(...)` 调用点
- **THEN** 定义只在 `control.rs` 一处；`walker.rs` 侧仅 `use` 一行增加，全部调用点的源码文本与参数个数保持不变；既有时间戳 / token 铸造用例全绿

#### Scenario: 上抛时刻文件已在

- **WHEN** 回调内立刻（用其 `exec_id` + change 目录）读取 `<report_dir>/exec-outputs/<exec_id>.log`
- **THEN** 文件与其父目录均已在案（`Ok`），无需等待、无需重试——「先落盘后上抛」的顺序不变量在 walker 与 checks 两侧均由用例钉住。checks 侧用例 SHALL 能经 `OutputRefSink::new(..)`（`pub`）直构回调以完成该断言；真实双侧（walker × `ProcessStaticCheck`）的端到端组合用例 SHALL 落在同时依赖 `orchestration` 与 `checks-runtime` 的壳层 crate（`crates/core/orchestration` 的 `Cargo.toml` MUST NOT 为它引入 `checks-runtime` dev-dependency——那会形成 core → infra 反向依赖边）。

### Requirement: 相位入口与收口内化（计划图仅含真实步）

相位机 SHALL 以两个固定工程动作承载开相与落账，两者 MUST NOT 是计划步、MUST NOT emit 图节点、MUST NOT 产 `StepRecord` 审计行：

- **`enter_phase(tools, request, phase) -> Result<u32, Terminal>`**：相位入口——经写面既有 `phase_start` 能力单事务写 `active_phase`（phase / attempt / start_at），零 emit、零审计、零计划步。`attempt` 推导口径见「attempt 推导口径与 round 口径分离」。写失败 SHALL 收敛 `Terminal::failed`（store 坏 / 编程错误，重启由启动标定自愈），MUST NOT 虚构 attempt、MUST NOT 继续走步循环。
- **`settle_phase(tools, request, cursor, phase, settle: PhaseSettle) -> Result<u32, Terminal>`**：相位收口——单入口三形态：

  ```
  enum PhaseSettle<'a> {
      Pass,                     // 正常收口：三分流取自 PhaseCursor（机械双槽 / evaluator checklist / 空 checklist）
      Fail(PhaseFail<'a>),      // 门禁升格与归档步失败：代写 fail checklist（item / report / evidence / executor_session）
      Skipped(&'a str),         // legacy initialize 整相位短路：skipped=true + 跳过因
  }
  ```

  三形态共用同一落账单点（`run_phase_log` + `active_phase` 清位，单事务），零 emit、零审计。落账失败 SHALL 收敛 `Terminal::failed`（见「相位收口失败可辨与相位内系统异常仍标 failed」）。

`drive` 的单相位序列 SHALL 为 **`enter_phase` → 迭代 `next.steps`（`run_step`）→ `settle_phase(PhaseSettle::Pass)`**；`StepFlow::Upgraded`（门禁升格）SHALL 截断余下步并跳过 pass 收口（升格路径已由门禁执行体经 `PhaseSettle::Fail` 落账），直接回 `phase_next` 进决策分叉。`next.steps.is_empty()` SHALL 仍按计划图漂移 `Terminal::failed`（相位定义恒含至少一个真实步）。

#### Scenario: 开相不出节点不出审计

- **WHEN** 驱动任一相位 run 并审查该 attempt 的图节点与审计行
- **THEN** 节点序列以该相位首个真实步起手（如 proposal 的 executor、initialize 的 clean、archive 的 preflight），无 `phase_start` 节点、无 `StepKind::PhaseStart` 审计行；`active_phase` 的 attempt / start_at 在相位运行期间可读

#### Scenario: 收口时序与升格跳过

- **WHEN** 分别驱动（a）全步 pass 的相位与（b）门禁步升格的相位
- **THEN**（a）走完 `steps` 后调用 `settle_phase(PhaseSettle::Pass)` 落账一次并清位；（b）在升格点截断余下步，门禁执行体自行调 `settle_phase(PhaseSettle::Fail(..))` 落 fail 账，`drive` 不再调用 `Pass` 收口，直接回 `phase_next`

#### Scenario: 不可达步词显式失败

- **WHEN** 计划图漂移使 `next.steps` 含 `PhaseStart` / `PhaseLog` / `VerdictGate` / `RetryGate` / `WhitelistGate` / `Decision` 任一词
- **THEN** `run_step` 的不可达臂返回 `Terminal::failed`（文案点明该步词不出现在计划步序列内），MUST NOT 静默 `Proceed`（原空臂形态会把计划图漂移吞成一次空操作）；`StepNode` 仍 22 变体、`match` 保持穷尽

#### Scenario: 空步序列仍显式失败

- **WHEN** 写面下发的 `next.steps` 为空
- **THEN** `Terminal::failed`（文案点名相位缺计划步序列），MUST NOT 空转回 `phase_next`（活锁防护保持）

#### Scenario: 开相写失败即终态

- **WHEN** `enter_phase` 的 `phase_start` 返回 `Err`
- **THEN** run 以 `Terminal::failed` 收口，MUST NOT 进 `steps` 循环、MUST NOT 落任何 PhaseRecord；重启后由启动标定处置残留 `active_phase`

### Requirement: 相位收口失败可辨与相位内系统异常仍标 failed

run 的失败面 SHALL 分两型且文案可辨，MUST NOT 混同：

- **相位内步骤系统异常**（`run_worker` 返回 `Err`、会话 `status = Failed` / `Stopped` / `Interrupted`、门禁 runner `Err`、vcs 步失败）：**该步节点 SHALL 呈 failed（或 stopped）**，run 随之 `failed`（或 `stopped`）。红节点是用户定位失败步的唯一入口，MUST NOT 为统一形态而把节点染成 passed。其中 `status = Interrupted` SHALL 归入 **failed 侧**（详见下文「`Interrupted` 臂的收口语义」）；`status = Stopped` 仍归 stopped 侧（用户主动停止），两值 MUST NOT 互换归属。
- **相位收口落账失败**（相位内全部步皆 passed，`settle_phase` 的 `phase_log` 返回 `Err`）：**节点 SHALL 保持全绿**（它们确实都通过了），run SHALL `failed`，终态 reason SHALL 以固定前缀「相位 `<phase>` 全部步通过但落账失败: `<err>`」点明成因，MUST NOT 呈现为步失败。

两型的 reason 文案 MUST 可区分（前者含步骤 / 会话语境，后者含「全部步通过但落账失败」前缀）。该降级（全绿 + failed）为「落账不再是可观测步」的显式代价，已接受；缓解手段是原因文案可归因。

**`Interrupted` 臂的收口语义**：会话状态面分类单点 `worker_settle` 的穷尽 `match` SHALL 为 `AgentRunStatus` 五变体各设**显式变体臂**（MUST NOT 以 `_` 兜底臂吞掉任何变体）——`Completed` → passed 无终态；`Failed` → failed 携成因折叠；`Stopped` → stopped「会话被终止」；`Running` 漂移 → failed「会话收口缺终态」；`Interrupted` → **failed「会话被中断」**（`StepSettle::failed` + `Terminal::failed`，步 detail 与 run 终态同文）。理由：`interrupted` 由启动标定写入（见 desktop-workspace-store「agent 轮启动标定与 running 残留终结」），语义是「本步没有可信产出、且不是用户主动停止」——归 stopped 侧会误导用户以为自己停的，归 passed 侧则让 run 带着未完成相位继续前进；故按失败收口并让红节点 + 文案把成因说清。本臂在生产路径**不可达**（进程中断时 walker 一并死亡，标定发生在下次启动），其存在是枚举扩值经编译器强制的显式裁决面，MUST NOT 因此为它在运行时新增对账 / 复活逻辑（MUST NOT 新增独立的中断终态通道，节点词汇与 `Terminal` / `StepSettle` 变体面零扩展）。

#### Scenario: 落账失败节点全绿

- **WHEN** 某相位全部计划步 passed 后 `log_phase` 返回 `Err`（store 故障注入）
- **THEN** 该相位全部节点终态为 passed；run 终态 `failed`，reason 前缀「相位 `<phase>` 全部步通过但落账失败」并携 `Err` 文案；状态库无该 attempt 的 PhaseRecord

#### Scenario: 步骤异常仍是红节点

- **WHEN** 相位内 executor 会话以 `status = Failed` 收场（API 错 / 模型错）
- **THEN** 该 executor 节点呈 failed 并携失败诊断摘要，run `failed`；MUST NOT 出现「节点全绿但 run 失败」的形态，MUST NOT 调用 `settle_phase`

#### Scenario: 两型文案对拍

- **WHEN** 分别触发（a）步骤系统异常与（b）相位收口落账失败
- **THEN** 两终态 reason 不含同一句引导语，（b）必含「全部步通过但落账失败」前缀，（a）不含该前缀

#### Scenario: 中断轮按失败语义收口

- **WHEN** 以 `WorkerTurnOutcome.status = Interrupted` 直驱会话状态面分类单点（`worker_settle_probe` 直调面；生产路径不可达，由枚举扩值强制覆盖）
- **THEN** 步终态拍为 failed、detail 为「会话被中断」，run 终态 `Terminal::failed` 且 reason 同文；MUST NOT 呈 passed（`Completed` 臂形态）、MUST NOT 呈 stopped（`Stopped` 臂形态），文案 MUST 与「会话被终止」可辨

#### Scenario: 五态分类与实现同源

- **WHEN** 审查 `crates/core/orchestration/src/walker.rs` 的 `worker_settle` 与本节「相位内步骤系统异常」枚举
- **THEN** `AgentRunStatus` 五变体各有显式臂、无 `_` 兜底（新增变体由编译器强制落臂）；本节枚举（`Failed` / `Stopped` / `Interrupted` 三值进系统异常面）与实现逐值同源，MUST NOT 出现第二份状态分类判据

### Requirement: 驳回与动作裁决经节点 detail 可见

决策分叉的动作裁决 SHALL 由图面节点与 `detail` 承载，MUST NOT 以独立 gate 节点实例计数表达：一次决策分叉 SHALL 产 decision 节点（`WorkerRole::Decision` 的会话步），`instance_no` 按决策轮次递增；节点终态与 `detail` SHALL 为：

- **通过**（`ensure_backtrack_allowed` 放行）→ 节点 passed，`detail` 携动作摘要（`backtrack → <目标相位>` / `stop`）；
- **越权**（白名单门拒绝 / `backtrack` 目标不在 `allowed`）→ 节点 failed，`detail` 携拒绝文案与 `allowed` 列表，run `Terminal::failed`（一次即停，无第二轮纠正）。

`WhitelistGate` / `RetryGate` 节点 SHALL 零产出（`begin_node` 零调用点；两词保留为存量解码词汇）。`ensure_backtrack_allowed` SHALL 保持纯函数（入参动作 + 失败相位 + 白名单），MUST NOT 读运行时状态。`ToolCommand::DecisionLog` 保留（会话槽位挂账为业务数据，非图节点）。

#### Scenario: 越权一次即停且可归因

- **WHEN** 决策 agent 提交 `{action:"backtrack", to:"archive"}` 而 archive 不在 `allowed`
- **THEN** 本次决策的 decision 节点呈 failed、`detail` 含拒绝文案与 `allowed` 相位清单；run 以 `Terminal::failed` 收口（文案携 `allowed`）；图上零 `whitelist_gate` 节点

#### Scenario: 通过裁决写 detail

- **WHEN** 决策 agent 提交白名单内 `{action:"backtrack", to:"test-gen", reason:...}`
- **THEN** decision 节点 passed、`detail` 为 `backtrack → test-gen`；写面 `backtrack` 落账后目标相位首节点 incoming 边为 `backtrack`；图上零 `retry_gate` 节点

### Requirement: attempt 推导口径与 round 口径分离

相位 attempt 的推导 SHALL 为**全量含 stale** 口径：

```
attempt = store 内该 (change_id, phase) 的 PhaseRecord 全量条数（含 stale）+ 1
```

该式子 SHALL 由写面单点承载（`start_change_phase` 与 `log_change_phase` 同源，零新语义），walker MUST NOT 自推导、MUST NOT 取 `detail.pipeline[phase].attempts.len() + 1`——`queries/detail.rs` 装配前会过滤 stale 条目，而 backtrack 把下游 pass 条目标 stale 但保留行，用 pipeline 条数推导会让回溯导致 attempt 回退，节点身份键 `(phase, attempt, step, instance_no)` 与历史行撞号。

`phase_next` 的 `round`（回溯窗口口径，`entries.len() - anchor + 1`）与 attempt 是**两个不同口径**，MUST NOT 合并、MUST NOT 互相代入。`active_phase.attempt` 字段 SHALL 保留写入（落账即清位，事后无法推导该相位刚结束的是第几次 attempt；`queries/detail.rs` / `list.rs` 直接读该字段）——`enter_phase` 沿用 `start_phase` 既有写面（含 attempt 推导），`infra/store` 零改动。

#### Scenario: 回溯不使 attempt 回退

- **WHEN** implement#2 pass 后被决策 backtrack 标 stale（行保留），随后重做 implement
- **THEN** 新 attempt = 该相位 PhaseRecord 全量条数（含被标 stale 的 #2）+ 1 = 3；节点身份键 `(implement, 3, …)` 与历史 #1 / #2 不撞号；图面不出现同键节点覆盖

#### Scenario: 跨 run 不撞号

- **WHEN** 同一 change 先后两次 run 均走 implement 相位
- **THEN** 第二次 run 的 attempt 接着第一次的条数递增（写面单点推导跨 run 生效），MUST NOT 从 1 重来

#### Scenario: round 与 attempt 各算各的

- **WHEN** 审查 `phase_next` 的 `round` 计算与 `enter_phase` 的 `attempt` 取值
- **THEN** `round` 由回溯窗口 entries 与 anchor 派生（窗口口径），`attempt` 由 PhaseRecord 全量条数派生（历史口径）；两处零共享变量、零互相代入

### Requirement: 流程内 ask 停等与双入口应答

change 流程的 ask SHALL 由**阻塞工具** `ask_user_question`（`ToolExec::Ask(AskMode::Flow)`，同名覆盖通用档，见 desktop-agent-execution「ask 工具协议与阻塞应答通道」）承载，流程侧只额外负责编排状态广播与停等态清理：

- **工具契约单源**：工具名 / `description` / `parameters` / `validate` SHALL 住 `crates/core/orchestration/src/ask.rs`（与 `finish.rs` 并列的模块），`AskQuestion { question, options }` 为校验产物；`ask_user_question` 与 `finish_step` MUST NOT 互相引用——**`ask.rs` 全文 MUST NOT 出现 `finish` 字样**，`finish.rs` 中的 `ask` MUST NOT 出现在代码路径（只允许出现在「无法裁决时调用 `ask_user_question`」的文案字符串里）；两模块的挂载也互不依赖（`ask` 位与 `finish` 位独立置位）。该解耦 SHALL 可机械验证（源码自证用例 + `grep` 判据）。
- **`AskPort`（编排侧状态面）**：SHALL 定义 `ask_started(&self, ask: AskPayload)` 与 `ask_resolved(&self)` 两方法（实现驻壳层 `ChangeFlowSink`）；`ask_started` 的载荷 SHALL 为完整 `AskPayload`（含 `question` / `options` / `tool_call_id` / `session_id`），`ask_resolved` 无载荷（解除信号只表达「本条 ask 结束」）。
- **执行体序列（`Flow` 档）**：`ask_started`（携本 tool_use 的 id 与 core session id）→ 登记 ask 注册表 → `select!` 阻塞（应答 / 停止两臂）→ **两臂返回后都** `ask_resolved`。停等态清理（`status` 回 `running`、`ask` 载荷槽清空、广播 `RunNotice::Step`）SHALL 全部落在 `ask_resolved` 的实现里（单点），MUST NOT 由应答命令承担——两入口（`change_flow_answer` / `agent_answer`）因此天然幂等（先到者胜），且清理与「应答从哪来」解耦。
- **双端同步呈现**：`AskPayload` SHALL 扩 `tool_call_id: Option<String>`（行内卡对账：本次 ask 对应哪个 `tool_use`）与 `session_id: Option<String>`（转录定位：提问属哪条会话）两 **additive** 字段（`#[serde(default)]`，旧线缺字段读 `None`）；`RunUpdate::Ask` SHALL 收敛为单载荷形态 `Ask { ask: AskPayload }`（载荷单源——MUST NOT 在变体字段与载荷类型里各存一份同义字段）；`RunNotice` 六变体与 `kind()` 投影 MUST NOT 变更（通知面仍 kind-only）。详情页 `AskCard` 与聊天窗 ask 活卡 SHALL 读**同一** `AskPayload`：两处任一入口应答后两处 SHALL 同步收起、`activeRun.status` SHALL 回 `running`。
- **失效信号**：停等解除 SHALL 广播 `RunNotice::Step`（既有「状态已变、请重查」通用 kind）；`Ask` / `ConfirmWait` 在通知面被读作「新停等已开始」，MUST NOT 用作解除信号（重放会让订阅方对已解除的等待再答一次）。
- **清理时点与终态保护**：清理 SHALL 仅在「当前 `status` 恰为 `WaitingAsk`」时执行——`Finished` 已先到时终态 MUST NOT 被倒灌回 `running`；停止 / 取消路径（`select!` 的停止臂）同样 SHALL 执行 `ask_resolved`（外层泵的 drop 不执行清理代码，故显式臂是唯一落点）。
- **`ask` 槽的必清契约**：应答后 `ask` 载荷槽 MUST NOT 残留（行内活的判据是「该 `tool_call_id` 仍在等待」，残留会让卡片永远判为「正在等」）。该契约由前置修复提供（应答受理即清）并在本变更下改写为「执行体返回即清」，两形态对前端等价。

#### Scenario: 流程 ask 走工具而非决策动作

- **WHEN** change 流程某决策会话需要用户裁决
- **THEN** 模型调用 `ask_user_question`（与通用会话同一工具名与 schema）；`run` 在同一 turn 内阻塞，`activeRun.status` 切到等待用户决策态、`activeRun.ask` 携 `question` / `options` / `toolCallId` / `sessionId`；决策会话 MUST NOT 因此收口

#### Scenario: 双入口应答幂等

- **WHEN** 用户分别经详情页 `AskCard`（`change_flow_answer`）与聊天窗活卡（`agent_answer`）应答同一 ask
- **THEN** 先到的一路投递成功、等待方收到该原文并继续；后到的一路返回 `Err`（「当前无等待中的 ask」）；两处卡片同步收起、`activeRun.status` 回 `running`、`ask` 槽清空，MUST NOT 出现第二次回灌

#### Scenario: 清理单点在执行体

- **WHEN** 审查 `Flow` 档 ask 执行体的返回路径与应答命令实现
- **THEN** `ask_resolved` 在应答臂与停止臂返回后各执行一次（respond 路径 `grep` 计数恰 1）；应答命令体内零状态清理、零通知广播；`ChangeFlowControl` 无 `answer_tx` 槽、无 `wait_answer()`（`grep` 零命中）

#### Scenario: 停止期间停等态不残留

- **WHEN** ask 阻塞期间用户停止 run
- **THEN** `select!` 停止臂返回 → `ask_resolved` 执行 → 停等态解除（`status` 回到运行态或随 run 收口为 stopped，`ask` 槽清空）；`AskRegistry` 该会话槽由轮收敛除名兜底（其后 `answer` → `Err`）

#### Scenario: 终态不被倒灌

- **WHEN** `Finished` 通知先于 `ask_resolved` 到达（收口与清理的竞态窗口）
- **THEN** 清理的「当前 status 恰为等待态」条件不成立、`status` 保持终态；`ask` 载荷槽仍被清空

#### Scenario: 与 finish_step 解耦

- **WHEN** 审查 `orchestration/ask.rs` 与 `orchestration/finish.rs`
- **THEN** `ask.rs` 全文零 `finish` 字样（无 `use crate::finish`、无共享类型）；`finish.rs` 的 `ask` 只出现在 description 的文案字符串；挂载面两条追加分支互不引用；`finish = None` 的会话仍下发 `ask_user_question`、`ask = None` 的会话仍下发 `finish_step`（若 `finish` 位在）

#### Scenario: 通知面 kind 零变更

- **WHEN** 审查 `RunUpdate` / `RunNotice` 的变体与投影
- **THEN** `RunUpdate::Ask` 载荷为单个 `AskPayload`；`RunNotice` 仍六变体且 `kind()` 逐字不变（`ask` 串不变）；失效信号仍为 `RunNotice::Step`

### Requirement: checklist 项标题的搬运与权威校验

evaluator 形态的 `finish_step` SHALL 让逐项结果自带**检查项标题**，使工具调用载荷（前端唯一可见面）自足可读；标题的权威性 SHALL 由工具校验守住，MUST NOT 在前端、落账面或 orchestration 侧另立第二份真相：

- **schema 面**（`crates/core/orchestration/src/finish.rs::parameters`）：evaluator 形态的 `items[].properties` SHALL 增 `title`（`type: "string"`），并 SHALL 进 `items[].required`（与 `id` / `pass` / `evidence` 平级）——缺席即校验 `Err`，MUST NOT 设为可选（可选则「标题恒在场」不可断言，展示面无法给出确定承诺）。decision 形态 schema MUST NOT 变化。
- **模型可见的取值要求**：`title` 的取值纪律（取本 prompt `## Check List` 表第二列「检查项」原文、逐字）SHALL 在**单点**承载（schema 的 `title.description`，或 `evaluator_protocol` 附录——二者择一，由 design 定稿），MUST NOT 两处各写一份独立措辞（两句措辞一旦分叉，模型按哪句都是「照协议做」）。
- **校验面**（`crates/core/orchestration/src/verdict.rs::validate_checklist`）：逐项 `title` SHALL 与 `checklist_entries(prompt)` 中同 `id` 条目的第二列正文比对；不一致 SHALL `Err` 拒绝并当场回灌（is_error ToolResult，模型在同一 turn 内纠正重试），Err 文案 SHALL 自足（该项 `id` + 期望原文 + 当前值）。`title` 缺失 / 非字符串 SHALL 单独成一条 `Err` 文案（与「ID 缺项 / 清单外 ID / 未知 ID」三类既成文案分列可辨）。比较 MUST NOT 退化为「语义等价」的模糊匹配（丢字的相似度判定即等于承认第二真相）；是否做首尾空白裁剪 / 内部连续空白折叠由 design 定稿为单点规则，MUST NOT 逐项各写。
- **落账面零变更**：`EvaluatorChecklist.checklist` 的 `ChecklistItem { item, pass, evidence }` 三字段形状与「`item` 取静态清单第二列权威正文」的映射 SHALL 逐字不变；`title` 是**展示搬运字段**，MUST NOT 进 `ChecklistItem`、MUST NOT 落库、MUST NOT 成为 `SystemNotice{finish_step}` 载荷的新字段。
- **零第二解析面**：`workflow::model::checklist::checklist_entries` 仍是「ID + 权威人读文案」的唯一解析实现；本变更 MUST NOT 在 orchestration 或前端新增 prompt md 解析、MUST NOT 把静态清单复制成代码常量 / 生成物 / 前端映射表。
- **可行性锚**：`checklist_entries` 只收第二列非空的行（空列行不入 `entries`，因而不进 `id.enum`），故凡会被要求提交 `title` 的 `id` 必然有权威正文可依——MUST NOT 出现「要求 `title` 却无权威文本」的 `id`。
- **两层严格性分治**：校验层（本 requirement）对**新提交**严格（`title` 缺失 / 空串 / 非字符串 / 不一致一律 `Err`）；展示层（desktop-agent-chat-infra「finish_step 收口卡呈现」）对**历史转录**宽容（`title` 缺席只呈 `id`）。二者不构成矛盾判据：宽容面只服务变更前已落库的会话，MUST NOT 被用作「新提交可省 `title`」的依据。

#### Scenario: 标题一致即通过且落账取权威

- **WHEN** 提交 `{ report, items: [{ id: "R1", title: "问题描述清晰，包含背景和动机", pass: true, evidence: "proposal.md:12" }, …] }`，其中各项 `title` 与该 prompt `## Check List` 表第二列逐字一致
- **THEN** `validate_checklist` 返回 `Ok`；`EvaluatorChecklist.checklist` 每项 `item` 为该权威正文、`pass` / `evidence` 原样；载荷序列化后**不含 `title` 键**；`verdict` 仍由 `derive_verdict` 从 checklist 推导

#### Scenario: 标题被改写即拒绝且可当场自纠

- **WHEN** 提交的 `items[2].title` 为改写句（如把「关键决策包含理由和被拒绝的备选方案」写成「关键决策有理由」）
- **THEN** `validate_checklist` 返回 `Err`，文案含该项 `id`、期望原文与当前值；该 `Err` 以 is_error ToolResult 回灌，会话继续（同一 turn 内可重试，不落账、不判相位失败、不产生跨轮计数）

#### Scenario: 标题缺席即拒绝

- **WHEN** 某项缺 `title` 字段，或 `title` 为 `null` / 数字 / 空串
- **THEN** `validate_checklist` 返回 `Err`，文案点明字段名 `items[<i>].title`、期望（本 prompt 静态清单表第二列原文）与实际值；MUST NOT 降级为「无标题通过」，MUST NOT 落账

#### Scenario: 两形态 schema 面分治

- **WHEN** 分别读取 `parameters(FinishSpec::EvaluatorChecklist, prompt)` 与 `parameters(FinishSpec::Decision, prompt)`
- **THEN** 前者 `items.items.properties.title.type == "string"` 且 `items.items.required` 逐值等于 `["id","title","pass","evidence"]`；后者返回值与改动前逐字相同（`action.enum` 仍为 `["backtrack","stop"]`，无 `title` 相关键）

### Requirement: ApiGenerate 步接线与确定性生成

Walker SHALL 执行契约生成步（`StepNode::ApiGenerate` / `ToolCommand::ApiGenerate`，相位序列见 `desktop-workflow-write-face`「相位定义有序 step 序列与 artifact 清单」），语义为**契约冻结之后机械生成一轮生成物**：evaluator 因此看到新鲜生成物，下游开相时生成物已就位（requirement 的 `implement` 与 test-only 的 `test-gen` 均无模型 / 契约写权，相位锁不许它们生成）。dev-design 与 code-analyze 两相位 SHALL 各在自己的 executor 之后、evaluator 之前声明本步（test-only 无 dev-design，code-analyze 是契约作者）。本步 MUST NOT 被当作门禁：它不判 `passed` 的检查结论、不代写 fail `phase_log`、不触发决策分叉。

- **port 四件**：`orchestration::port` SHALL 定义 `ToolCommand::ApiGenerate { change_id }`、`ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome)`、`struct ArtifactGenerateOutcome { written: Vec<String>, unchanged: Vec<String>, diagnostics: Vec<String>, fault: Option<RunFault> }`（repo 相对 POSIX 串 + 诊断行，**MUST NOT 出线**：不进 IPC、不进 `RunUpdate` / `RunNodeRecord`、不改 `bindings.ts`，与 `RunFault` 同口径），以及**独立** `trait ArtifactGenerateRunner`。MUST NOT 把生成塞进 `ArchiCheckRunner`——一个 runner 一件事，且那是只读判定、这是写盘动作。
- **写盘单点与零第二份实现**：runner 实现 SHALL 委托 `archi::api::workspace_render`（渲染，纯读、零写盘、零 spawn）+ `api_artifacts::write_artifacts`（唯一写盘单点）。orchestration 侧 MUST NOT 重实现渲染 / 比对 / 写盘，MUST NOT 出现第二份 `fs::write` 生成物，MUST NOT 新增第三方依赖（`infra/archi` 已具备 `archi` 与 `foundation`）。
- **fault 先于结论**（沿用「执行面归因 RunFault 与门禁步分派」的两条收敛语义）：`fault = Stopped` ⇒ 节点 `stopped` + `Terminal::stopped`；`fault = Environment(…)` ⇒ 节点 `failed` + `Terminal::failed`，零 WorkerAgent 会话、零反馈边计数、零 `phase_next` 分叉。
- **失败走定向反馈边**：`diagnostics` 非空 ⇒ 诊断注入**同一 executor 会话**、反馈计数 +1；超 `ARCHI_FEEDBACK_LIMIT`（3，与 implement 的 archi-check 同源常量）⇒ 升格相位 fail。成功（含 `written` 与 `unchanged` 皆空 = 零产出）⇒ 步 `passed`。**成因三类，处置两个方向**：① 写闸拒收（接口定义过不了写闸）与 ② IO 失败 —— 改**契约资产**；③ **元素根重复**（渲染前置闸 `workspace_render` 的 `Err`，见 `desktop-archi-api`「元素根唯一（生成前置闸）」）—— 改**模型**（改其中一侧的 `path` 或显式声明 `entry`），MUST NOT 改契约来迁就。三类的分支判据 MUST NOT 在本层重新判定：`workspace_render` 的 `ApiError::message()` 与写闸诊断串都是现成的透明度，runner 只把它们折进 `diagnostics`。
- **零产出是成功**：接口面留白、未写 `.schema.json`、入口未解析（目录型根未声明 `entry` 且候选全不落盘）⇒ `written` / `unchanged` 皆空、步 `passed`，MUST NOT 以 `Err` 或 fail 表达（口径同 `desktop-archi-agent`「archi_generate 生成物工具」）。
- **幂等**：同一契约连跑两次，第二次全部进 `unchanged`（写盘幂等语义归 `write_artifacts`，本步 MUST NOT 另实现一次比对）。
- **装配面**：`LocalToolSteps` SHALL 增 `generate` 字段（构造入参 +1）并在 `execute()` 内分派；shell 装配 SHALL 注入 infra 侧实现。runner 缺席（生产不可达）SHALL 以显式 `Err` 收场，MUST NOT 静默成功、MUST NOT panic。

#### Scenario: 生成成功且第二次幂等

- **WHEN** 在 `(dev-design, executor)` 或 `(code-analyze, executor)` 之后执行同一相位的 `ApiGenerate` 步两次（契约两次之间未变）
- **THEN** 第一次 `written` 与盘上实际变化一一对应、步 `passed`；第二次 `written` 为空、目标全进 `unchanged`、步仍 `passed`；两次期间未变化生成物的 `mtime` 不变

#### Scenario: 生成失败注回同一会话

- **WHEN** 接口文件过不了写闸（诊断非空）第 1 次与第 4 次
- **THEN** 前三次诊断注入同一 executor 会话（反馈计数逐次 +1、无新会话），第 4 次升格相位 fail（`ARCHI_FEEDBACK_LIMIT = 3`）；生成 / 检查之间不出现第二次写盘实现

#### Scenario: 元素根重复同样走反馈边且指路改模型

- **WHEN** 模型含一处重复元素根（两元素归一后同 `path`），在 `(dev-design, executor)` 之后执行该步
- **THEN** `diagnostics` 含「元素根重复（共 N 处）」与两侧 FQN、注入**同一** executor 会话（反馈计数 +1、无新会话）、磁盘零变化；文本的处置指向「改模型」而非「改契约」；`fault = None`（不是环境错误）

#### Scenario: 停止与环境错误各自可辨

- **WHEN** 生成过程中用户停止（`fault = Stopped`），以及 runner 以 `fault = Environment(…)` 收场
- **THEN** 前者节点 `stopped`、run 收敛 `Terminal::stopped`（MUST NOT 显为失败）；后者节点 `failed`、run 收敛 `Terminal::failed`，零会话、零反馈边计数、零决策分叉

#### Scenario: 零产出记成功

- **WHEN** 对「接口面留白」与「入口未解析（目录型根、未声明 `entry`、候选全不落盘）」两类元素执行该步
- **THEN** 步 `passed`、`written` 与 `unchanged` 皆空、磁盘零变化；evaluator 步照常执行（零产出不阻断相位）

#### Scenario: 装配缺席不静默成功

- **WHEN** runner 未装配（构造缺席）时执行该步
- **THEN** 返回显式 `Err`（文案点名装配缺失）、零写盘、进程不 panic、run 不静默推进

### Requirement: 决策 prompt 的测试代码自身归因（F1–F6）

`phase == "test-execution"` 的决策 prompt 的「覆盖率不足的归因框架」段 SHALL 在 ③ 之后、`MUST NOT 擅自动范围外的代码。` 之前增一段 F1–F6 归因序（同一字符串字面量内，沿既有 `\n\` 续行风格）：**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）→ 再疑**产码违约**（F5）→ 再疑**测试期望笔误**（F4）→ 最后是规范存疑（F6）；字面序 SHALL 为 F1 → F2 → F3 → F5 → F4 → F6——**F5 排在 F4 之前**（先疑产码违约、后疑测试期望笔误）；F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`；**MUST NOT 改断言迁就实现**。

该新增 SHALL NOT 改动既有三根因（① 用例设计遗漏 / ② 文档落后于代码 / ③ 模块间依赖与接口设计不合理）、③ 的止损（范围外 ⇒ `stop`，`reason` 写清根因 / 影响面 / 建议；或先 `ask_user_question`）与 `MUST NOT 擅自动范围外的代码` 的任何字面；`prompt_test.rs` 在该段的 9 条既有 needle 逐字保留。新增文本 MUST NOT 含其它相位零注入断言的 leak 串（`用例设计遗漏` / `文档落后于代码` / `擅自动范围外的代码`），故非 `test-execution` 相位的零注入断言零改动。

#### Scenario: test-execution 归因段含 F1–F6 且 F5 先于 F4

- **WHEN** 以 `phase = "test-execution"` 组装决策 prompt
- **THEN** prompt 含「先排除测试代码自身缺陷」（F1 编译 → F2 夹具 / 前置 → F3 时序）、「再疑**产码违约**（F5）」、「再疑**测试期望笔误**（F4）」、「最后是规范存疑（F6）」；字面序为 F1 → F2 → F3 → F5 → F4 → F6，F5 字面排在 F4 之前、与收束句 `MUST NOT 改断言迁就实现` 相邻；含「F5 只允许『按正确契约修产码』或 `stop` / `ask_user_question`」与「MUST NOT 改断言迁就实现」

#### Scenario: 既有三根因与 9 条 needle 逐字保留

- **WHEN** 读 `prompt.rs` 的 `phase_attribution_section("test-execution")` 与 `prompt_test.rs` 的 needle 数组
- **THEN** ① / ② / ③ 三行、「回溯 `test-design`」、「回溯 **契约写权相位**」、「test-only 的 `code-analyze`」、「`proposal` 亦可承接」、「`stop`，`reason` 写清根因 / 影响面 / 建议」、「`ask_user_question`」与 `MUST NOT 擅自动范围外的代码` 逐字在场
- **AND** 新增段插在 ③ 之后、`MUST NOT 擅自动范围外的代码。` 之前；段题 `## 覆盖率不足的归因框架` 仍恰一处（不新增标题）

#### Scenario: 其它相位零泄漏

- **WHEN** 以 `implement` / `dev-design` / `code-review` / `test-gen` / 空串 / `test-execution ` 组装决策 prompt
- **THEN** 零「覆盖率不足的归因框架」段、零 leak 串（`用例设计遗漏` / `文档落后于代码` / `擅自动范围外的代码`）；新增文本不含这三串，故 `decision_prompt归因段其它相位零注入` 的既有断言零改动

## Module Contract

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/orchestration`（运行时域，tokio） | 薄图 walker：相位循环、三类节点执行、Gate 分支 | 红线：零相位转移规则（每步过渡问写面 phase-next）；ToolStep 节点化（不内联）；节点状态纯派生（库读史 run 节点行 ∪ 在飞 run，节点行携 `session_id`）；模块内零进程 spawn；依赖方向 orchestration → workflow；对落库载体无感知 |
| `crates/core/orchestration/src/walker.rs` | 相位机 walker | 四条边界口径；引擎走组合根缺省解析；写入保护护栏由 SDK 内 protect 层承载（不在 walker） |
| `crates/core/orchestration/src/port.rs` | 「相位机 + 工具步」进程内缝（语义换血） | ToolStepPort 进程内直调 core/workflow 写面；ToolCommand 封闭集收缩（ChangeFiles 出局）；WorkerAgentPort 契约不变；测试假引擎 + 假写面双缝直驱 |
| `crates/core/orchestration/src/steps.rs`（LocalToolSteps） | 相位机步进程内直调写面 | 直调面签名不变（载体在写面内换血）；每步结果落 StepRecord 审计行（经写面） |
| `crates/core/orchestration/src/snapshot.rs` | ChangeDetail 只读装配 | 读源改 workspace 库 change 状态（经 queries）；磁盘扫描保留产物发现 |
| `crates/core/orchestration/src/verdict.rs` + `decision.rs`（不改） | 结构化输出解析 | 封闭 schema（checklist 信封 + 决策两动作封闭集）；解析失败显式 Err 上抛——处置归 walker 按步声明分叉（verdict 反馈边 / 决策终态） |
| `crates/core/orchestration/src/prompt.rs`（不改） | prompt 组装与运行时插值 | 模板取自 core/workflow 相位表单源 |
| `crates/core/orchestration/src/transcript.rs`（砍半） | 会话转录消费 | 仅保留 `final_assistant_text`（verdict 提取）；`extract_write_paths` 出局 |
| `crates/infra/agent/src/worker.rs` | WorkerAgentPort 实现 + static-check spawn 缝 | compose_turn 新会话 + StopRegistry 终止 + 密封转录；provenance `source="change"`；spawn 不进 core |
| `src/commands/` change_flow 命令组 | 运行控制 IPC 面 | 发起前置校验改 db 建档校验（workflow.json 可解析校验退役）；发起 / 停止 / 应答 / 确认契约不变 |
| `crates/core/workflow`（写面 + 读面，见 desktop-workflow-write-face） | change 状态域权威 | 读写同屋檐、落库 workspace 库；walker 经进程内直调消费，不复制路由语义 |
| `crates/infra/store`（复用） | 会话记录 + change 状态落库 | `SessionRecord` 携 `SessionProvenance`（`source` / `source_ref` 留痕，会话创建时写入）；run 节点行携 `session_id` 供会话直查；不建 flow_runs 表 |
| `crates/infra/devteam` | **（删除）** | 整体删除（discover / runner），零遗留 |
| 既有 hooks（复用，不改） | 步前护栏与无外围账 | 插件 hook 路径随插件退役无载体（原「protect-files 原样生效（过渡期）」表述删除）；写入保护由 `crates/infra/agent/src/sdk/protect/` 承接（desktop-write-protection）；record-files / sweep-phase 已分别为 `change_edit_set` 与 no-op 取代；static-check 桌面模式由 spawn 步承接 |
| `crates/core/orchestration/src/walker.rs` | 停等节奏分支 | `RunRequest` + `auto_next_phase` 字段（run 级、发起定格）；drive() 确认点 `if !auto_next_phase` 才 emit `ConfirmWait` + `wait_confirm`；auto 模式不进 `WaitingConfirm`、零新事件；头注释口径同步 |
| `src/commands/change_flow/mod.rs` | 发起参数透传 | `change_flow_start` / `change_flow_start_with` 签名 + `auto_next_phase: bool`，透传 `RunRequest`；`Result<T, String>` 模板、前置校验、提前 resolve 不变 |
| `src/types/generated/bindings.ts`（重导） | IPC 类型跟随 | `changeFlowStart` + `autoNextPhase` 参数；生成物随前置重导出更新，过期由提交前人工核对 |
| `crates/core/orchestration/src/control.rs` / `state.rs`（不改） | 零触点红线 | confirm 应答通道 / `RunUpdate` / `ChangeRunSnapshot` / `ChangeRunStatus` DTO 不动 |
| `crates/core/orchestration/src/port.rs` | 「相位机 + 工具步」进程内缝（封闭集扩展） | `ToolCommand` 增 `TestExecution { change, … }` 变体；`ToolStepOutput` 增 `TestExecution(最小载荷)`；`TestExecutionRunner` port 与 `StaticCheckRunner` 并列（spawn 不进 core）；实现落 checks 边界 `crates/infra/checks`，core/orchestration 零依赖 checks |
| `crates/core/orchestration/src/walker.rs` | 检查域门禁步接入 | static-check 反馈边沿用（`STATIC_CHECK_FEEDBACK_LIMIT` 不变）；test-execution 相位 runner 门禁步按 `on_fail` 分派——TestExecution / MutationTest 两步 `Escalate`（零会话落账 → 回 `phase_next` 交决策，相位内零反馈边、零独立反馈预算） |
| `crates/infra/agent/src/worker.rs` | WorkerAgentPort 实现（收窄） | compose_turn 新会话 + StopRegistry 终止 + 密封转录 + provenance `source="change"`；static-check spawn 缝移出（落 `crates/infra/checks`，见 desktop-checks-domain） |
| `crates/core/orchestration/src/walker.rs` + `RunRequest` | 双 root run 载体 | `RunRequest.root` 恒 exec root（worktree / legacy 主 root）；fs 半边（Layout / diff / 检查 cwd / 快照产物发现）随 root 落位；store 经 port 注入不变 |
| `crates/core/orchestration/src/control.rs` | run 控制注册表键换锚 | `runs: HashMap<(String, String), RunEntry>` 键 `(workspace root, change)` → `(workspace root, change id)`（12 处构造点随动）；`RunUpdate` / `RunNotice` / `ChangeRunSnapshot` / `ChangeRunStatus` DTO 零改动（通知零载荷） |
| `crates/core/orchestration/src/walker.rs` | run 载体与 provenance | `RunRequest` / `RunStartCommand` / `RunFinishCommand` / `ToolCommand` 载荷 change → change id；provenance 定式 `<id>/<phase>/<role>/<attempt>`；`SessionAnchors` 键 `(change id, run_id)` |
| `crates/core/orchestration/src/port.rs` + `steps.rs` + `run_history.rs` + `snapshot.rs` | 载荷 id 化 | 相位机步直调写面携 change id；`TestExecutionRunner` / `WorkflowSnapshotPort` 签名随动（`detail(root, id)` → 经 queries id 寻址） |
| `crates/core/workflow/src/write/phase_next.rs`（SessionAnchors） | 进程内锚点键 | `(change, run_id)` → `(change id, run_id)`；锚点语义（续走不重头）不变 |
| `src/commands/change_flow/mod.rs` | 五命令 id 化 | start / stop / answer / confirm / watch 定位参数 == change id；`ChangeFlowSink` 键 `(root, id)`；前置校验（建档 / 互斥 / exec root 解析）按 id 读取记录；store 实例以 workspace root 解析后注入 compose（拆参形态见 desktop-agent-execution / design）；其余三件事纪律不变 |
| `crates/core/orchestration/src/walker.rs`（step_cleanup，新） | Cleanup 计划步执行 | 记录解析（id → 记录 → worktree 字段）；缺席 / legacy 幂等跳过；remove 失败吞为 detail 警告（步恒 `passed`、链必收口）；经 `ArchiveVcsPort` 缝调用 |
| `crates/core/orchestration/src/state.rs`（ChangeStepKind） | 步词面 | `Cleanup`（`as_str` = `cleanup`）入封闭集；与 `RunStepKind` 同词面 |
| `crates/core/orchestration/src/run_history.rs` | 词面映射 | `ChangeStepKind::Cleanup → RunStepKind::Cleanup` |
| `crates/core/orchestration/src/port.rs`（ArchiveVcsPort 清理面，扩） | vcs 缝扩展 | worktree 在场探测 + 移除（`git worktree remove [--force]`）；实现驻 `crates/infra/vcs`；`Err` 面带手动清理引导 |
| `crates/core/orchestration/src/state.rs`（`ChangeStepState`） | 活面契约单点 | 增 `started_at: i64` / `ended_at: Option<i64>` / `token_input: Option<u64>` / `token_output: Option<u64>`；doc 注释携口径与合并语义指针 |
| `crates/core/orchestration/src/walker.rs`（`StepSettle` + `emit_node` + `run_worker`） | 铸造与 token 落值 | `StepSettle` 扩四字段；`emit_node` 按 status 铸造单点（零新时钟缝）；`run_worker` 终态 emit 前 transcript TurnDone.usage 求和（in / out） |
| `crates/core/orchestration/src/control.rs`（`accumulate_node`） | 合并语义 | `started_at` 无条件保首见；`ended_at` / `token_input` / `token_output` some 才覆写（与 `session_id` 同款） |
| `crates/core/orchestration/src/run_history.rs`（`finish_command`） | 收口整包透传 | 四字段直复制进 `RunNodeEntry`（零过滤零改写） |
| `crates/core/agent/src/`（`sum_usage_tokens` 上移落位，design 定稿） | token 求和单源 | `pub fn`（`(&[AgentEvent], &str) -> Option<u64>` 同签名）；orchestration / infra/store 两消费方同源引用 |
| `crates/infra/store/src/store.rs`（会话统计） | 消费方改引 | 删除私有 `sum_usage_tokens`，改引 core/agent 实现；聚合行为零变化 |
| `crates/core/orchestration/src/walker.rs` | initialize 相位执行体 | `step_clean`（vcs 直调 `restore_baseline`，仅 worktree 在场执行；legacy 整相位短路先例同归档步）；static-check / test-execution 工具步 `OnFail::Terminal` 专用分支（`feedback_limit` 不再拒绝工具步 Terminal）；Error / Fail 分文案 Terminal reason；PhaseLog 机械 checklist 沿 `test_execution_phase_log_input`（report 指向 baseline 目录） |
| `crates/core/orchestration/src/port.rs` | vcs 缝扩展 | `ArchiveVcsPort::restore_baseline(worktree, 排除面)`（sync 签名；返回恢复摘要或 Err 带 git 语境）；port 归属消费者先例不变 |
| `crates/core/orchestration/src/steps.rs` | ToolStep 面随动 | `LocalToolSteps` 组合不变；检查 runner 调用透传 baseline 报告槽位（形态 design 定稿） |
| `crates/core/orchestration/src/state.rs` | 步词汇扩展 | `ChangeStepKind::Clean`（`as_str` = `clean`）白名单式入封闭集（20→21）；`RunUpdate::Step` 形态不变 |
| `crates/core/orchestration`（依赖方向不变） | spawn 红线 | orchestration → workflow；零 CLI 子进程；检查域 spawn 经 checks 缝、restore_baseline 经 vcs 缝，core 零 spawn |
| `crates/core/orchestration/src/decision.rs` | 决策动作封闭集 | `DecisionAction::{ Backtrack { to, reason }, Stop { reason } }`（`Retry` / `Ask` 变体删除；取代 Module Contract 原「决策四动作封闭集」表述）；`DecisionInput` 删 `eval_only`、增 `fail_report: String` |
| `crates/core/orchestration/src/prompt.rs`（`decision_prompt`） | 决策 prompt 组装 | 两动作协议段；白名单条目渲染 `- <id>（<特性描述>）：<可操作产物段>`（描述与产物自相位表随行，产物段逐项 `` `<相对路径>`（<标题>） ``、零产物渲染「无声明产物」）并对可重做相位自注记「（= 重做本相位）」；「失败相位报告」段渲染 `fail_report`；读报告文件指引；删 retry 二分支指引 |
| `crates/core/orchestration/src/walker.rs`（`decision_session`） | 动作裁决写 detail | 删 `WhitelistGate` 节点（`begin_node` / 三次 `emit_node`）；通过与越权写 decision 节点 `detail`；`ensure_backtrack_allowed` 调用面不变（越权一次即 `Terminal`）；决策会话零续注单轮收口 |
| `crates/core/orchestration/src/walker.rs`（`resolve_deadlock`） | 节点面收敛 | 删 `RetryGate` 节点的三次 emit；`trace.incoming = Backtrack` 与写面 `backtrack` 落账逐字不变 |
| `crates/core/orchestration/src/walker.rs`（`step_test_execution` / `step_mutation_test`） | 门禁步执行体 | 删反馈循环与 `fix_session`；`on_fail == Some(Escalate)` 前置分支（代写 fail 落账 → `StepFlow::Upgraded`）；保留 `Terminal` 前置分支与 runner `Err → Terminal` |
| `crates/core/workflow/src/write/phase_next.rs` | 路由与幂等闸 | `fail_decided` 保留、注释改为「该 fail 条目已进入过决策，不再重复分叉」；`eval_only` 派生删除、`PhaseNextError` 两变体去字段；`MaxRetriesExceeded` 文案改「本相位已连续失败 N 次」 |
| `crates/core/orchestration/src/state.rs` | Gate 节点词面 | `ChangeStepKind::RetryGate` 变体名与线词不变，注释改为「决策动作兑现门」 |
| `crates/core/workflow/src/state.rs` | 边词汇 | `RunEdgeKind::Retry` 变体保留（解码契约），注释改为「存量解码专用、新写面零产出、查询面投影前屏蔽」 |
| `crates/core/orchestration/src/control.rs` | run 控制注册表 | `RunEntry.cancel_flag: CancelFlag`；`request_stop(root, change_id) -> bool` 双写（`watch::send_replace(true)` + `cancel_flag.set()`）；`RunGuard::cancel_flag(&self) -> CancelFlag` |
| `crates/core/orchestration/src/port.rs` | port 契约 | `ToolStepRequest { root, command, cancel: CancelFlag }`；`StaticCheckRunner::run(root, name, slot, cancel)`、`TestExecutionRunner::run(root, name, slot, cancel)`、`MutationRunner::run(root, name, files, patch, cancel)` |
| `crates/core/orchestration/src/steps.rs` | 组合根直调 | `LocalToolSteps::execute` 把 `step.cancel` 透传给三 runner（零决策） |
| `crates/core/orchestration/src/walker.rs` | 透传单点 | `run_tool(tools, root, cancel, command, label)`：`cancel` 由 `ctx.guard.cancel_flag()` 取；取消步按 fault 分派收敛 stopped（见「执行面归因 RunFault 与门禁步分派」） |
| `crates/infra/checks` | runner 实现 | 三 runner 消费 `cancel` 并经 `exec::run_shell` 观测（见 desktop-checks-domain / desktop-mutation-testing） |
| `crates/infra/agent` / `crates/infra/vcs` | 不涉及 | 假件签名随 port 更新（`lib_test.rs`），生产实现零改动 |
| `crates/core/orchestration/src/port.rs` | 归因载荷 | `enum RunFault { Stopped, Environment(String) }`；`StaticCheckOutcome` / `TestExecutionOutcome` / `MutationTestOutcome` 各加 `fault: Option<RunFault>`；零 Serialize（不出线） |
| `crates/core/orchestration/src/walker.rs`（`step_static_check` / `step_static_check_terminal`） | static-check 分派 | fault 前置分支（`stopped` / `failed(env)`）先于 `passed` / 反馈边 / 基线红文案 |
| `crates/core/orchestration/src/walker.rs`（`step_test_execution` / `_escalate` / `_terminal`） | test-execution 分派 | fault 前置分支先于 `conclusion` 三分支；`Environment` 不进决策分叉 |
| `crates/core/orchestration/src/walker.rs`（`step_mutation_test_escalate`） | mutation 分派 | `Stopped` 前置分支（`Terminal::stopped`）先于 pass / 升格；runner `Err → Terminal` 不变 |
| `crates/core/orchestration/src/walker.rs`（文案常量） | 终局文案 | `TXT_ENV_STATIC` / `TXT_ENV_TEST`（门禁名 + 「无法完成（环境错误）」定性 + `{fault}` 摘要 + 报告目录）；`{fault}` 段按成因分型由 checks 域装配（锁 / 瞬态 / 超时面 vs 命令行超限面），walker 模板零变；与 `TXT_BASELINE_*` 不共用文案 |
| `crates/core/orchestration/src/walker.rs`（`Terminal` / `StepSettle`） | 收敛面 | `Terminal::stopped` / `StepSettle::stopped` 承载 `Stopped`；`Terminal::failed` 承载 `Environment`；节点词汇零扩展 |
| `crates/core/orchestration/src/state.rs` | 状态词汇 | 零改动（`ChangeRunStatus` / `ChangeStepStatus` / `RunUpdate` 不变） |
| `crates/core/orchestration/src/walker.rs` | 分派单点（零代码改动） | `settle_fault` 与 `TXT_ENV_STATIC` / `TXT_ENV_TEST` 逐字不变；命令行超限经同一 `Environment` 臂收敛 `Terminal::failed`——分型只发生在 `{fault}` 摘要的装配方（checks 域），walker MUST NOT 因成因不同新增分支 |
| `crates/core/orchestration/src/port.rs` | `RunFault` 面（零扩面） | 变体封闭集仍为 `{Stopped, Environment(String)}`（MUST NOT 为命令行超限新增变体）；`Environment(String)` 的摘要文本由 checks 域按成因分型装配 |
| `crates/core/orchestration/src/port.rs`（`ToolCommand`） | 命令封闭集 | 尾部追加 `ArchiCheck { change_id }`（载荷最简：报告槽位恒 `Archi`，由 runner 单点取用——不设 slot 字段，避免出现恒一值的形参；磁盘面 port 收 name，id → 记录 → name 解析在 `steps.rs`） |
| `crates/core/orchestration/src/port.rs`（`ToolStepOutput`） | 产出封闭集 | 尾部追加 `ArchiCheck(ArchiCheckOutcome)`；`ArchiCheckOutcome { passed, diagnostics, fault, report_dir, report_ref }`（`report_ref` 为报告文件路径，`None` = 落盘失败不阻断结论） |
| `crates/core/orchestration/src/port.rs`（`ArchiCheckRunner`） | 门禁 runner port | `fn run(&self, root: &str, name: &str, changed: Vec<String>, cancel: CancelFlag) -> BoxToolFuture`——`changed` 由 `steps.rs` 经 `ArchiveVcsPort::change_edit_set(root, "HEAD")` 注入（与 `MutationRunner` 同式，infra 侧零 git 依赖；取数失败显式传播，MUST NOT 降级为空清单）；报告槽位不设形参（恒 `ReportSlot::Archi`，由 runner 内部取用） |
| `crates/core/orchestration/src/steps.rs` | 分派与审计 | `ToolCommand::ArchiCheck` 分支：name 解析（未建档显式 `Err`）→ `change_edit_set` → runner → `StepKind::ArchiCheck` 审计行（摘要 `archi_check passed=<bool> status=<status>`，reference 为报告目录） |
| `crates/core/orchestration/src/walker.rs`（`step_archi_check`） | 反馈边执行体 | fault 先行、`FeedbackLoop` 计数 ≤3、超限代写 fail `phase_log` + `StepFlow::Upgraded`、未超限 `continue_session` 注入 executor |
| `crates/core/orchestration/src/run_history.rs` | 词汇映射 | `ChangeStepKind::ArchiCheck` → `RunStepKind::ArchiCheck` 1:1（`mapped_step` 穷尽臂） |
| `crates/core/orchestration/src/control.rs` | 步分派 | `is_session_step` 对 `ArchiCheck` 判假（工具步，非会话步） |
| `crates/core/orchestration/src/port.rs`（扩） | 工具步请求与 runner 契约 | `ToolStepRequest` 增 `on_output_ref: Option<OutputRefSink>`（缺省 `None` = 老行为）；`OutputRefSink` newtype（`Clone` + 手写 `Debug` + `PartialEq`/`Eq` 身份语义 + **`pub fn new(..)`**——跨 crate 构造面，checks 侧顺序不变量用例的前提）；`StaticCheckRunner::run` / `TestExecutionRunner::run` 各增末位 `on_output_ref: Option<OutputRefSink>`；`ToolStepOutput` / `RunFault` / 三 outcome 载荷零变更 |
| `crates/core/orchestration/src/steps.rs`（扩） | 进程内工具步透传 | static-check / test-execution 两分支把 `step.on_output_ref` 原样透传给对应 runner；其余分支不受影响（`Option` 未消费即丢弃） |
| `crates/core/orchestration/src/control.rs`（扩） | 步状态铸造与上抛发射器 | 上收 `StepSettle` / `emit_node` / `now_millis`（与 `accumulate_node` / `attach_session` 同文件，铸造点单点）；新增 `RunGuard::emitter() -> StepEmitter` 与 `StepEmitter { key, control: Arc<ChangeFlowControl> }`；`StepEmitter::attach_output_ref(phase, attempt, step, instance_no, exec_id)` 补发一拍 `running + output_ref`；`accumulate_node` 合并语义零改动 |
| `crates/core/orchestration/src/walker.rs`（收窄） | `run_tool` 组装回调 | 增 `identity: Option<StepIdentity>` 形参：在位时以 `guard.emitter()` 组装 `OutputRefSink`（回调内调 `attach_output_ref`），五位脚本步传 `Some`、其余传 `None`；`emit_node` / `StepSettle` / `now_millis` 定义移出本文件（顶层 `use` 扩一行，调用点零改动） |
| `crates/core/orchestration/src/state.rs`（零改动） | 活面契约 | `ChangeStepState` 字段面不变（`output_ref` 本就在案）；无新步词、无新状态值 |
| `src/commands/change_flow/mod.rs`（零改动） | 运行控制命令面 | `change_flow_start` / `stop` / `answer` / `confirm` / `watch` 签名与事件面不变；`RunUpdate::Step` 载荷不变 |
| `crates/infra/checks/src/static_check.rs` / `testexec/mod.rs`（消费面） | 上抛调用点 | 文件已建后调用 `on_output_ref(exec_id)` 一次；`on_output_ref == None` 时零行为差异（见 desktop-checks-domain） |
| `crates/infra/checks/src/mutation/**`（零改动） | 突变段 | 不接 `on_output_ref`（`MutationRunner::run` 签名不变），突变段零输出记录面 |
| `crates/core/orchestration/src/decision.rs`（扩） | 决策有界输入 | `DecisionInput` 增 `pub backtrack_window: Vec<workflow::write::BacktrackWindowEntry>`（字段 doc 注明透传自 error 响应、walker 不自行推导）；`DecisionAction` 两动作封闭集 / `ensure_backtrack_allowed` / `MAX_REASON_CHARS = 500` 逐字不变 |
| `crates/core/orchestration/src/prompt.rs`（扩） | 决策 prompt 组装 | `decision_prompt` 增「回溯重做窗口」段：调用写面窗口段渲染单点（零第二份文案 / 零第二份判据 / 零二次裁剪——上限裁剪唯一实现在写面），逐条渲染写面下发集合（≤ 上限时全量并集、超限时写面已取末位两层），空集合整段省略，插入位置 = `## 失败相位报告` 之前；`spec_sync_prompt` / `merge_conflict_prompt`（archive 两步）MUST NOT 携带该段；`decision_fix_prompt` 文本不变 |
| `crates/core/orchestration/src/walker.rs`（收窄） | 决策输入透传 | `build_decision_input` 透传 `next.backtrack_window`（零 store 读取、零相位表推导）；`resolve_deadlock` 调用点随行；`step_executor` doc 注释同步（不再写「回溯原因后缀全在写面」）。零新 port / 零新 step / 零 route 规则 |
| `crates/core/orchestration/src/{port.rs,steps.rs,control.rs,state.rs}`（零改动） | 工具步与状态面 | `ToolStepOutput::PhaseNext(Box<PhaseNextOutcome>)` 载荷自动携新字段；零新 port、零新步词、零新通知类型、零新状态值 |
| `crates/core/orchestration/src/prompt_test.rs` | 决策 prompt 语料 | 窗口段多条按创建序渲染 / 空集合整段省略 / 段位置先于失败相位报告 / 零相位 id 泄漏 / 2 条与 3 条入参均逐条渲染（证明本侧零二次裁剪）；`base_input()` 与两处完整构造器补字段（其余 `..base_input()` 自动随动） |
| `crates/core/orchestration/src/{port_test.rs,walker_test.rs,decision_test.rs}` | 结构体字面量随动 | `PhaseNextOutcome` 6 处 / `DecisionInput` 完整构造器 3 处补字段（编译器兜住，零运行期静默） |
| `crates/core/workflow/src/write/phase_next.rs` + `phase_table.rs`（见 desktop-workflow-write-face） | 窗口判据与文案单源 | 本能力只消费写面下发的 `backtrack_window` 与渲染单点，零判据副本 |
| `crates/core/orchestration/src/walker.rs`（`enter_phase`，新） | 相位入口固定动作 | 经 `ToolCommand::PhaseStart` 写 active_phase + attempt（全量含 stale + 1）；零 `begin_node` / 零 `emit_node` / 零审计；`Err → Terminal::failed` |
| `crates/core/orchestration/src/walker.rs`（`settle_phase` / `PhaseSettle` / `PhaseFail`，新） | 相位收口固定动作 | 单入口三形态 `PhaseSettle::{Pass, Fail(PhaseFail), Skipped(&str)}`；`Pass` 的三分流（`test_outcome` + 双槽 / `evaluator_turn` checklist / 空 checklist）原样搬入；`run_phase_log` 后清位；落账 `Err → Terminal::failed`「相位 X 全部步通过但落账失败」；零 emit |
| `crates/core/orchestration/src/walker.rs`（`EvaluatorTurn`，新） | evaluator 收口产物 | `{ outcome: WorkerTurnOutcome, checklist: EvaluatorChecklist }`——会话结果与载荷同源，消「有 outcome 无 checklist」非法态；`PhaseCursor` 的 `eval_outcome` + `verdict` 两槽合一为 `evaluator_turn: Option<EvaluatorTurn>` |
| `crates/core/orchestration/src/walker.rs`（`run_worker` + `SettleMode`，扩） | 终态 emit 时机 | 新增 `pub enum SettleMode { Immediate, Deferred }` 形参：`Deferred` 只发 `running` 拍、返回时不给终态（终态由调用方 emit）；evaluator / decision 两调用点传 `Deferred`，其余（executor / spec_sync / resolve_conflicts）传 `Immediate`，语义与既有逐字一致；token 求和与 `fault` 分派不变 |
| `crates/core/orchestration/src/walker.rs`（`step_evaluator`） | 裁决内化 | 读 `outcome.finalized`；`Some(Evaluator(..))` → 同实例 passed + `verdict=…` detail + 写 `cursor.evaluator_turn`；缺席 → 同实例 failed + `Terminal::failed`（截断 / 未收口两文案）；零反馈边、零独立门步 |
| `crates/core/orchestration/src/walker.rs`（`drive`） | 单相位序列 | `enter_phase` → 迭代 `steps` → `settle_phase`；`Upgraded` 截断余下步且跳过 `settle_phase`；legacy initialize 短路改走 `enter_phase` + `settle_phase(skipped)`；`steps.is_empty()` 仍 `Terminal::failed` |
| `crates/core/orchestration/src/walker.rs`（`run_step`） | 分派臂收窄 | `StepNode` 冻结 22 变体 ⇒ `match` 仍须穷尽：`PhaseStart` / `VerdictGate` / `PhaseLog` 三臂与 `Decision \| RetryGate \| WhitelistGate => Proceed` 空臂合并为**单一不可达臂**，对六变体返回 `Terminal::failed`（计划图漂移文案：该六词 MUST NOT 出现在任何 `steps` 内）；其余臂逐字不动（含 `ArchiCheck`） |
| `crates/core/orchestration/src/walker.rs`（`open_step` / `close_step`，新） | 归档步节点辅助合一 | 由 `begin_archive_node` / `settle_archive_node` 合流（二者只差「是否先发 running」）；调用点语义零变 |
| `crates/core/orchestration/src/walker.rs`（落账面） | 四处合流一处 | `step_phase_log` / `step_initialize_skipped_phase_log` 删除（职责并入 `settle_phase` 的 `Pass` / `Skipped` 形态）；`step_test_execution_upgraded_phase_log` / `step_mutation_test_upgraded_phase_log` 删除（并入 `PhaseSettle::Fail`）；`step_gate_fail_phase_log` 与 `GateFailLog` 参数化保留为**载荷构造辅助**（static-check / archi-check 共用），但函数体只装配 `PhaseFail` 并调 `settle_phase(PhaseSettle::Fail(..))`，原 `begin_node` / `emit_node` 两处删除 |
| `crates/core/orchestration/src/steps.rs`（`resolve_change_name`，新） | id → name 解析合流 | 四个门禁臂（StaticCheck / TestExecution / MutationTest / ArchiCheck）各写一遍的 `store.get_change(&change_id)?.map(\|r\| r.name)` 合为单函数；`ToolCommand::PhaseStart` / `PhaseLog` 命令与写面直调逐字不动 |
| `crates/core/workflow/src/write/phase_table.rs` | 计划步序列收窄 | 11 张 `*_STEPS` 删 30 处辅助步声明：initialize 3 / proposal 2 / dev-design 2 / test-design 2 / implement 4 / test-gen 3 / test-execution 2 / code-review 1 / acceptance 1 / archive 9 / code-analyze 2；doc 注释步序串同步 |
| `crates/core/workflow/src/state.rs`（`StepNode` / `StepGroup`） | 词汇冻结 | 二十二值保持（`PhaseStart` / `PhaseLog` / `VerdictGate` 标 `decode-only`）；`StepGroup::Gate` 分支保留（辅助步退场后无 StepNode 归属亦不删） |
| `crates/core/orchestration/src/state.rs`（`ChangeStepKind`） | 词汇冻结 | 二十二值保持、序不变（出线词与节点身份键的存量行依赖）；三个辅助步变体标 `decode-only` |
| `crates/core/orchestration/src/{port,control,snapshot,run_history,finish,verdict,decision,prompt,transcript}.rs` | 零改动 | 四个 runner port / `ToolCommand` 与 `ToolStepOutput` 封闭集 / `accumulate_node` 合并语义 / 快照装配 / `finish_step` 协议面（校验器 / 动态 schema / 载荷提取）/ `ensure_backtrack_allowed` 均不涉辅助步退场 |
| `crates/infra/store/**` | 零改动 | `PhaseRecord` / `StepRecord` / `RunNodeRecord` 形状与 `StepKind` 词面不变；`start_change_phase` / `log_change_phase` 的 attempt 推导式子逐字不动（词汇冻结即零迁移） |
| `packages/desktop/src/**` | 零改动（存量解码保留） | `run-state.ts` 的 `STEP_LABEL` 穷尽 Record 与 gate 分组保留三词（旧库行解码必需）；`change-flow-graph.tsx` 静默节点判据对「不存在的节点」天然无害 |
| `crates/core/orchestration/src/{walker_test,steps_test,control_test}.rs` + `crates/core/workflow/src/{write/phase_table_test,state_test}.rs` | 直测 | 形状面断言改锚点（`node_of(PhaseStart)` → 首个真实步；`step_instances(WhitelistGate)` → `step_instances(Decision)`；`node.step == PhaseLog` → `phase_log_input` 载荷 / pipeline attempts）；新增 `enter_phase` / `settle_phase` / 双失败面 / 词汇冻结守卫用例；6 处 `walk_run` 整链期望值重定 |
| `crates/core/orchestration/src/ask.rs`（新） | ask 工具定义与校验单点 | `pub const TOOL_NAME: &str = "ask_user_question"`；`pub fn description() -> &'static str`；`pub fn parameters() -> serde_json::Value`（`question` 必填、`options` `minItems: 1`）；`pub fn validate(args: &Value) -> Result<AskQuestion, String>`（question 非空 / options 非空字符串数组，Err 文案自足）；`pub struct AskQuestion { pub question: String, pub options: Vec<String> }`。**MUST NOT `use crate::finish`**（全文零 `finish` 字样，源码自证守卫） |
| `crates/core/orchestration/src/finish.rs`（收窄） | decision 形态两动作 | `parameters(FinishSpec::Decision)` 的 `action.enum` == `["backtrack","stop"]`，删除 `question` / `options` 两个 property；`description(Decision)` 改写为两动作 + 「无法裁决时调用 `ask_user_question` 工具（问题 + 非空选项）」；`validate` 仍走 `validate_decision`；evaluator 形态与 `FinishPayload` 逐字不变 |
| `crates/core/orchestration/src/decision.rs`（收窄） | 动作封闭集与 ask 历史遗留移除 | `DecisionAction::{ Backtrack, Stop }` 两变体（`Ask` 变体删除，历史 notice 反序列化兼容一并退场）；`validate_decision` 只含 `"backtrack"` / `"stop"` 两臂；`ensure_backtrack_allowed` / `MAX_REASON_CHARS` 逐字不变 |
| `crates/core/orchestration/src/prompt.rs`（改） | 决策 prompt 两动作 + ask 指路 | `decision_prompt` 的协议段由三选一改两选一 + 一句 ask 工具指路（形状不复述）；`decision_answer_prompt` **删除**（`grep` 零命中）；`evaluator_protocol` 零改动 |
| `crates/core/orchestration/src/walker.rs`（改） | 决策 ask 分支退役 | `decision_session` / `resolve_deadlock` 零 `Ask` 臂、零 `TXT_ASK_DRIFT` 常量（历史遗留已移除）；动作裁决只剩 `backtrack` / `stop` 两分支；`WhitelistGate` 每轮一节点语义不变 |
| `crates/core/orchestration/src/control.rs`（改 + 保留面） | 应答通道转投与 confirm 不动 | `answer(root, change_id, text)` 改为 `current_session()` → `AskRegistry::answer(session_id, text)`（无 run → `Err` 携 change id；无会话 / 无等待方 → `Err`）；删除 `answer_tx` 槽字段与 `wait_answer()`；**`accept_pending` / `confirm` / `wait_confirm` / 锁序纪律逐字不动**；`publish` 的 `RunUpdate::Ask` 臂随变体收敛改为 `entry.ask = Some(ask)`（其余四臂逐字不动）；`ChangeFlowControl::new(ask_registry: Arc<AskRegistry>)`；新增 `resolve_ask(root, change_id)`（`ask_resolved` 的注册表侧实现：条件清 status + `ask` 槽 + 广播 `RunNotice::Step`） |
| `crates/core/orchestration/src/port.rs`（扩） | 编排侧 ask 状态面 | `pub trait AskPort: Send + Sync { fn ask_started(&self, ask: AskPayload); fn ask_resolved(&self); }` |
| `crates/core/orchestration/src/state.rs`（扩） | 载荷扩展与变体收敛 | `AskPayload` 增 `#[serde(default)] pub tool_call_id: Option<String>` / `pub session_id: Option<String>`（additive）；`RunUpdate::Ask { question, options }` → `Ask { ask: AskPayload }`（`kind()` == `"ask"`、`From<&RunUpdate> for RunNotice` 投影逐字不变） |
| `crates/infra/agent/src/sdk/loop.rs`（扩） | `Flow` 档执行体 | `ToolExec::Ask(AskMode::Flow)` 臂：`port.ask_started(AskPayload { question, options, tool_call_id: Some(id), session_id: Some(core_session_id) })` → `registry.register` → `select!(oneshot, handle.wait_requested())` → `port.ask_resolved()`（两臂都执行）；`port` 缺席 → is_error 回灌 |
| `src-tauri/src/commands/change_flow/mod.rs`（扩） | 状态面实现与命令转投 | `impl AskPort for ChangeFlowSink`（`ask_started` → `control.publish(RunUpdate::Ask { ask })`；`ask_resolved` → `control.resolve_ask(root, change_id)`）；`change_flow_answer_with` 改调 `control.answer`（签名与前端参数面零改动）；`change_flow_start_with` 把 `Arc<AskRegistry>` 与 `Arc<dyn AskPort>`（该 sink 自身）传入 `compose_turn` |
| `packages/desktop/src/components/agent/message-cards/tool-cards.tsx` + `agent-messages.tsx` + `agent-session-view.tsx`（扩） | 聊天窗 ask 活卡 | `AgentToolCardProps.askAnswer?: { onAnswer: (text: string) => void }`；`AgentMessagesProps.askAnswer?: { onAnswer: (text: string) => void; pendingToolCallId?: string \| null }`；`AgentSessionViewProps.askAnswer?`（自持 / 注入两形态同透传）；未传即全卡静态（现状零变化）；活卡表单交互与 JSON 载荷口径见 desktop-agent-chat-infra「ask 工具卡活卡与应答动作面」 |
| `packages/desktop/src/views/changes/flow/{session-transcript-panel,detail-drawer,change-detail-view}.tsx`（扩） | 流程抽屉接线 | `askAnswer = { onAnswer: (text) => ipc.changeFlowAnswer(root, id, text), pendingToolCallId: activeRun?.ask?.toolCallId ?? null }` 逐层透传；`run-control-panel.tsx` 的 `AskCard` 零改动 |
| `crates/core/orchestration/src/finish.rs`（`parameters` / `description`，扩） | 标题入 schema 面 | evaluator 臂 `items.items.properties` 增 `title`（`type: "string"`），`items.items.required` 扩为 `["id","title","pass","evidence"]`；`id.enum` 派生规则与 decision 臂逐字不变（`action.enum` 仍 `["backtrack","stop"]`、无 `title` 相关键）；`description` 的 evaluator 臂逐项字段说明按「取值纪律单点」裁定同步（单点定在 schema 则该处只列字段名），decision 臂文本不变 |
| `crates/core/orchestration/src/verdict.rs`（`validate_checklist`，扩） | 标题一致性校验 | 增 `title` 读取与「与 `checklist_entries(prompt)` 第二列正文比对」两段；不一致 `Err`（文案含该项 `id` + 期望原文 + 当前值）、`title` 缺失 / 非字符串单独成一条 `Err`（与「ID 缺项 / 清单外 ID / 未知 ID」三类分列可辨）；`ChecklistItem` 映射（`item` 取权威）、`report` 上限、`derive_verdict` 推导逐字不变；`MAX_REPORT_CHARS` 零改动 |
| `crates/core/workflow/src/model/checklist.rs` / `domain.rs`（零改动） | 权威锚与落账形状 | `checklist_entries` 的第二列解析与「空列行丢弃」规则、`ChecklistItem { item, pass, evidence }` 三字段逐字不变——出现 diff 即说明另起了第二解析面 |
| `crates/core/orchestration/src/{ask,decision,transcript,walker}.rs`（零改动） | 收口载荷与裁决 | ask 零互引守卫、decision 校验、收口载荷提取、verdict 裁决与落账语义均不涉标题 |
| `crates/infra/agent/src/sdk/{mount,loop}.rs` / `crates/infra/store/**`（零改动） | 分派与落库 | `ToolExec::FinishStep` 分派与 `("已收口", false)` 结果正文不变；`ChecklistItemRecord` 与 `PhaseRecord` 落库形状不变 |
| `crates/core/workflow/src/prompts/*-evaluator.md`（8 份，零改动） | 静态清单三列表 | 表格是本变更的输入而非改动面（MUST NOT 复制成代码常量 / 生成物 / 前端映射表） |

### 模块增量：worker_settle 五变体显式臂（session-midturn-history-overwrite）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / Test） |
|------|------|------|
| `crates/core/orchestration/src/walker.rs`（`worker_settle`） | 分类单点补臂 | 增 `Interrupted` 臂（签名零改动，`match` 仍穷尽、无 `_`）：`AgentRunStatus::Interrupted` → `(StepSettle::failed(Some("会话被中断")), Some(Terminal::failed("会话被中断")))`；臂位置紧邻 `Stopped` 便于对拍；函数 doc 注释与 `worker_settle_probe` doc 注释的「四态 / 四臂」字面同步扩为五态 / 五臂 |
| `crates/core/orchestration/src/walker.rs`（`worker_settle_probe`） | 探针零签名改动 | 透传 `worker_settle` 的 `(StepSettle, Option<Terminal>)`，新臂经既有直调面自动可测（零新测试缝） |
| `crates/core/orchestration/src/walker_test.rs`（改） | 分类测试扩五态 | `worker_settle四态分类与成因折叠与边界` 改（含改名扩五态）：增 `Interrupted` 段——`step_status = Failed` / `detail = "会话被中断"` / `terminal_status = Failed` / `terminal_reason == detail`；函数名与文件头注释的「四态」字面同步改五态；既有 `Completed` / `Failed` / `Stopped` / `Running` 四段断言逐字不动 |
| `crates/core/orchestration/src/port.rs`（`RunFault`） | 零改动面 | 变体封闭集仍 `{Stopped, Environment(String)}`：中断不是门禁 runner 的产出（它是库态标定事实），MUST NOT 新增变体、MUST NOT 让 runner 产出它 |
| `Terminal` / `StepSettle` 变体面 | 零改动面 | 零扩展：中断复用 failed 面，MUST NOT 新增 `Terminal::interrupted` / `StepSettle::interrupted` |
| `crates/core/orchestration/src/state.rs`（`ChangeStepStatus` / `ChangeRunStatus` / `RunUpdate`） | 零改动面 | 状态词汇零扩展（节点 failed / run failed），前端流程视图零新词 |
| `crates/core/orchestration/src/ask.rs` + `control.rs`（`AskPort` / `ChangeFlowControl`） | 零改动面 | ask 停等态非 durable 的归属在 desktop-agent-execution「ask 工具协议与阻塞应答通道」与 desktop-workspace-store 标定，本能力不新增停等持久化 / 恢复面 |
| `crates/infra/store/**` | 零改动面 | 标定与轮状态落 desktop-workspace-store「agent 轮启动标定与 running 残留终结」 |
| 相位机其余面（`enter_phase` / `settle_phase` / `drive` / `run_step` / `run_worker`） | 零改动面 | 本 delta 只扩分类单点的一条臂，不改相位序列、不改窗口 / 决策 / 门禁任何分支 |

### 模块增量：initialize 基线架构检查（init-check-archi）

| 模块 | 职责 | 关键契约（Function / API） |
|------|------|------|
| `crates/core/orchestration/src/walker.rs` | 两执行体与分派 | `step_archi_check(ctx, trace, cursor, step)`（分派入口）→ `step_archi_check_terminal` / `step_archi_check_feedback`；`TXT_BASELINE_ARCHI_FAILED`（`{dir}` 占位，与 `TXT_BASELINE_STATIC_FAILED` / `TXT_BASELINE_TEST_ERROR` / `TXT_BASELINE_TEST_FAILED` 同族不共用）；`step_clean` / `step_static_check_terminal` / `step_test_execution_terminal` 零改动 |
| `crates/core/orchestration/src/steps.rs` | 命令消费点 | `ToolCommand::ArchiCheck { change_id, mode }` 两模式分派（增量取数 / 全量零 vcs）；审计行 `StepKind::ArchiCheck` 与摘要文本零改动 |
| `crates/core/orchestration/src/port.rs` | port 语义 | `ArchiCheckMode`、`ArchiCheckRunner::run(root, name, mode, changed, cancel)`、`ArchiCheckOutcome`（字段零变化） |
| `crates/core/workflow/src/write/phase_table.rs` | 挂载点 + 分派依据 | `INITIALIZE_STEPS` 四步（`ArchiCheck` 在 `StaticCheck` 与 `TestExecution` 之间，`Terminal`）；implement 的 `ArchiCheck(FeedbackLoop { limit: 3 })` 逐字不变 |
| `crates/core/workflow/src/state.rs` | 词汇面（零扩展） | `StepNode::ArchiCheck` / `RunStepKind::ArchiCheck` 已在二十二值内，变体与序 MUST NOT 变；`OnFail::Terminal` 的 doc 补第三处消费点（**非出线类型，`bindings.ts` 零变化**） |
| `crates/infra/archi/src/runner.rs` | 执行体 | 见 desktop-archi-gate「ArchiCheck runner port 与报告落盘」 |

### 模块增量：反馈段在场性交写面（backtrack-window-feedback-overlap）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / API） |
|------|------|----------|
| `crates/core/orchestration/src/walker.rs`（零改动） | 相位 prompt 消费方 | `step_executor` / `step_evaluator` 原样下发写面 `ResolvedPhaseSpec.prompt`；零依据 `next.backtrack_window` 的抑制 / 补回分支、零同源判据、零新 route 规则、零新 port |
| `crates/core/orchestration/src/prompt.rs`（零改动） | 组装面 | `executor_prompt` / `evaluator_prompt` 仍只追加静态主体与输出协议附录；`decision_prompt` 的失败清单 / `fail_report` / 窗口段三面逐字不变（同源抑制不作用于决策面） |
| `crates/core/workflow/src/write/phase_next.rs`（见 desktop-workflow-write-face） | 判据单源 | 同源抑制的唯一实现点与唯一判据；本能力只消费其结果，零判据副本 |
| `crates/core/orchestration/src/{port.rs,steps.rs,control.rs,state.rs}`（零改动） | 工具步与状态面 | `ToolStepOutput::PhaseNext(Box<PhaseNextOutcome>)` 载荷不变；零新步词、零新通知类型、零新状态值 |

#### Function: `crates/core/orchestration/src/walker.rs` / `prompt.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `step_executor` / `step_evaluator` | 零改动 | 会话 prompt 取自写面 `PhaseNextOutcome.executor` / `evaluator`；同源格少一段反馈文本是数据面差异，调用面零分支 |
| `evaluator_prompt(...)` | 零改动 | 仍只追加输出协议附录；同源格下最终序退化为「静态主体（已渲染）→ 窗口段 → 输出协议附录」 |
| `decision_prompt(...)` | 零改动 | 失败清单段 / `## 失败相位报告` / `## 回溯重做窗口` 三面与段序不变（同源抑制不触达决策面） |
| `build_decision_input(...)` | 零改动 | 仍透传 `next.backtrack_window`；零 store 读取、零相位表推导 |

#### API: `DecisionInput` / `PhaseNextOutcome`

| 项 | 变化 | 描述 |
|---|---|---|
| `DecisionInput` | 零改动 | `fail_report` / `allowed` / `candidates` / `backtrack_window` 字段面与有界纪律不变；同源抑制不改变任何字段值 |
| `PhaseNextOutcome` | 零改动 | 字段面与填充不变；唯一可观测差异在 `executor` / `evaluator` 的 `prompt` 文本（同源格少一段） |
| bindings | 零变化 | 两者均不出 bindings，`bindings:export` 零 diff |

#### CLI / Component: 零变化

| 项 | 变化 | 描述 |
|---|---|---|
| 运行控制命令面（`src/commands/change_flow/**`） | 零改动 | `start` / `stop` / `answer` / `confirm` / `watch` 签名与事件面不变 |
| 前端 `packages/desktop/src/**` | 零改动 | 无新类型、无新视图；prompt 文本不投影到前端 |

### 模块增量：三根分离与 Clean 锚 host（worktree-subdir-exec-root）

主基线既有行逐字沿用；本变更受影响模块如下：

| 模块 | 职责 | 关键契约（Function / API / CLI / Component） |
|------|------|------|
| `crates/core/orchestration/src/walker.rs`（`RunRequest`） | 运行请求 | 增 `pub worktree: Option<String>`（host；legacy → `None`）；`root` 恒 exec root、`main_root` 恒 workspace root 两条语义不变 |
| `crates/core/orchestration/src/walker.rs`（initialize 面） | 相位短路与 Clean | `step_clean` 的 `restore_baseline` 实参改 `request.worktree`（host）；initialize 短路判据与 Clean 双保险改 `request.worktree.is_none()`；其余步执行体逐字不变 |
| `crates/core/orchestration/src/steps.rs`（`run_archive_preflight`） | 归档前置载荷 | `ArchivePreflight.worktree` 填记录 host、`execRoot` 填记录执行根；`missing_artifacts` / `detect_delta_specs` 改吃执行根（见 desktop-change-archive） |
| `crates/core/orchestration/src/state.rs`（`ArchivePreflight`） | DTO | 增 `pub exec_root: Option<String>`（serde camelCase → `execRoot`）；既有七字段与语义不变 |
| `src/commands/change_flow/mod.rs` | 发起前置校验 | exec root 解析改记录访问器；`RunRequest.worktree` 由 `record.worktree` 直供 |
| `crates/core/orchestration/src/{walker,steps}_test.rs` | 测试 | 子目录夹具三根断言、Clean 锚 host 的全树断言、legacy 判据显式化 |

### 模块增量：ApiGenerate 步接线与决策 prompt 两处改写（archi-contract-in-change-flow）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: `crates/core/orchestration/src/port.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `ToolCommand::ApiGenerate { change_id }` | 新增 | 生成步的命令载荷 |
| `ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome)` | 新增 | 步输出；结果结构不出线 |
| `struct ArtifactGenerateOutcome { written, unchanged, diagnostics, fault }` | 新增 | 三实例字段 + `fault`（沿用 `RunFault` 两条收敛语义） |
| `trait ArtifactGenerateRunner` | 新增 | 独立 trait（MUST NOT 并入 `ArchiCheckRunner`） |

#### Function: `crates/core/orchestration/src/{steps,walker}.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `LocalToolSteps`（`generate` 字段 / `new()` 形参 / `execute()` 分派） | 改 | 装配面 +1；分派 `StepNode::ApiGenerate` |
| `run_step` + `step_api_generate` | 新增 | 照 `step_static_check` 的 FeedbackLoop 臂：fault 先于结论、失败注回同一会话、超 `ARCHI_FEEDBACK_LIMIT` 升格 |
| `build_decision_input` | 改 | 填 `DecisionInput.change = detail.name.clone()`（目录名，非 id） |

#### Function: `crates/core/orchestration/src/{state,decision,prompt}.rs`

| 项 | 变化 | 描述 |
|---|---|---|
| `ChangeStepKind::ApiGenerate` + `as_str()` | 新增 | `"api_generate"`，末位追加 |
| `DecisionInput.change` | 新增 | change 目录名 |
| `decision_prompt` | 改 | 首行变更目录 + 「覆盖率不足的归因框架」段（`phase == "test-execution"` 粗门控）+ 「架构契约资产缺失的归因」段（`phase == "code-analyze" || "test-design"` 粗门控，两相位文案分述；段序均在失败清单之后 / 白名单之前）；其余段与 `decision_fix_prompt` / `spec_sync_prompt` / `merge_conflict_prompt` 逐字不变；不引入 Tera |

#### Component: `crates/infra/archi` + shell 装配

| 项 | 变化 | 描述 |
|---|---|---|
| `crates/infra/archi/src/runner.rs`（新 runner 实现） | 新增 | 委托 `archi::api::workspace_render` + `api_artifacts::write_artifacts`；零第二份写盘 |
| `src-tauri/src/commands/change_flow/mod.rs` | 改 | 装配 +1 行 |

### 模块增量：挂载面扩面与取数撤线（archi-assets-phase-responsibility）

| 模块 | 职责 | 关键契约 |
|------|------|----------|
| `crates/core/orchestration/src/port.rs` | port 与产出封闭集 | `ArchiCheckMode` 删除；`ToolCommand::ArchiCheck { change_id }`；`ArchiCheckRunner::run(root, name, cancel)`；`ArchiCheckOutcome` 字段面零改动 |
| `crates/core/orchestration/src/steps.rs` | 命令面消费点 | `ArchiCheck` 臂零 `change_edit_set` / 零 `ArchiveVcsPort`；name 解析与审计行不变 |
| `crates/core/orchestration/src/walker.rs` | 三处挂载分派 | `step_archi_check` 的 `on_fail` 分派（`Terminal` / `FeedbackLoop` / 漂移 `Err`）逐字保留；detail 去 `mode`；注入文本取 `outcome.diagnostics` 逐字（本层零文案；语料 `walker_test.rs`：透传 + 三处分派） |
| `crates/core/orchestration/src/decision.rs` + `prompt.rs` | 决策回退指路 | 回退分工两行对照（拓扑类 → proposal；登记类 → dev-design / code-analyze）静态拼接、恒在场；`DecisionInput` 字段面零增删；`allowed_backtrack_phases` 集合零变化（语料 `prompt_test.rs`，见 proposal AC-19） |

主基线既有行逐字沿用；本变更受影响模块如下：

| 项 | 变化 | 描述 |
|---|---|---|
| 分派表 | 扩面 | 由两行（`FeedbackLoop` / `Terminal`）扩为四行（三处 `FeedbackLoop` + 一处 `Terminal`）；执行体零新增，`limit` 由步声明给 |
| 步 detail | 换面 | 去 `mode`（模式轴退役）；保留状态词与扫描文件数 |
| 反馈模板 | 扩为两句（载体在 `infra/archi` 的 `compose_text`，本层零改动） | 同一常量 `FIX_HINT` 内的两段可选句（拓扑类 / 登记类），按命中类别取舍（两句同现 / 只出一句 / 皆不出）；既有「MUST NOT 在此处硬改代码消违例」句保留在拓扑类一句内；语料 `runner_test.rs`（本层 `walker_test.rs` 只断言透传） |
| `steps.rs` 的取数 | 撤线 | `change_edit_set` 与「取数失败即步失败」分支整体删除；`ArchiveVcsPort` 在本步零引用 |
| `decision_prompt` | 增两行 | 回退分工对照（缺陷类型 → 回哪个相位）静态拼接、恒在场；不新增模板引擎、不新增 `DecisionInput` 字段、不扩白名单集合；语料 `prompt_test.rs` |

### 模块增量：ApiGenerate 步承接元素根重复的反馈边（element-root-uniqueness）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: `packages/desktop/src-tauri/crates/infra/archi/src/runner.rs`（生成步执行体）

| 项 | 变化 | 描述 |
|---|---|---|
| `ArtifactGenerateRunner` 实现 | 零改动（`Err` → `diagnostics` 的折叠不变） | `workspace_render` 的 `Err` 折进 `diagnostics` 的既有路径不变；元素根重复因此**自动**走反馈边，MUST NOT 为它新增 `fault` 变体或专支 |
| `api_artifacts::write_artifacts` | 零改动 | 唯一写盘单点；闸在渲染侧，写盘侧零条件 |

#### API: 步与 port（零形态变化）

| 项 | 变化 | 描述 |
|---|---|---|
| `ToolCommand::ApiGenerate` / `ArtifactGenerateOutcome` | 零改动 | 四字段（`written` / `unchanged` / `diagnostics` / `fault`）与不出线口径逐字不变 |
| `ArtifactGenerateRunner` port | 零改动 | 签名、装配（`LocalToolSteps` 的 `generate` 字段）与「runner 缺席即显式 `Err`」逐字不变 |
| `DESIGN_STEPS` / `CODE_ANALYZE_STEPS`（`phase_table.rs`） | 零改动 | 本步位置（executor 之后、evaluator 之前）与步数逐字不变 |
| 决策 prompt / `allowed_backtrack_phases` | 零改动 | 回退白名单不因新增失败成因扩集；「元素根重复」的处置指向由反馈文本承载（`diagnostics` 透传） |

#### CLI / 语料

| 项 | 变化 | 描述 |
|---|---|---|
| `.../infra/archi/src/*_test.rs`（生成步侧） | 语料（新增） | 重复根模型下该步 `diagnostics` 非空、注入同一会话、磁盘零变化；既有「写闸拒收三次后升格」「零产出记成功」「fault 两臂」逐字保留 |
| `.../crates/core/orchestration/src/walker_test.rs` | 零改动 | 生成步的分派与透传断言逐字不变（本层零文案） |
| `desktop-workflow-write-face` 的步序列语料 | 零改动 | 步数、`on_fail` 与 `StepNode` 词汇零变化 |

### 模块增量：登记类清单补 types（relation-types-and-line-semantics）

主基线既有行逐字沿用；本变更受影响模块如下：

#### Function: 登记类字段清单的三处载体（零判据改动）

| 模块 | 变化 | 描述 |
|---|---|---|
| `packages/desktop/src-tauri/crates/infra/archi/src/runner.rs` | 改 | `FIX_HINT` 的登记类清单补 `types`；仍为**一个常量两段可选句**、按 `fix_scope(kind).layer()` 取段；拓扑类句逐字不变 |
| `packages/desktop/src-tauri/crates/core/orchestration/src/prompt.rs` | 改 | 决策 prompt 的写权分工对照登记类清单补 `types`；拓扑类行逐字不变、`allowed_backtrack_phases` 零变化 |
| `packages/desktop/src-tauri/crates/infra/agent/src/compose.rs` | 改 | doc 注释里的「登记字段（`entry` / `path` / `apis`）」补 `types`（零行为） |

#### 测试增量

| 文件 | 断言 |
|---|---|
| `.../infra/archi/src/runner_test.rs` | 登记类新字面量（全部硬编码处与 `REGISTRY_SEGMENT` 常量同批）；`FIX_HINT` 单源锚与取段四态逐字保留 |
| `.../infra/archi/src/lib_test.rs`（新增；`lib.rs` 尾部追加 `#[cfg(test)] mod lib_test;`） | 模块级章节：`FIX_HINT` 登记段六项清单与拓扑段逐字（单源锚、两句各恰一次）；反馈文本登记段恰一次与「只含登记类判据 ⇒ 只出登记段」；`ArchiDriftKind::ALL` 仍 8 / `FixScope::ALL` 仍 9 的零漂移判据回归；`file_stem` 与 `LocalArchiCheck` 的契约 op 回归 |
| `.../core/orchestration/src/prompt_test.rs` | 写权分工两行对照的新字面量（常量与断言同批） |
| `.../infra/agent/src/compose_test.rs` | `archi_matrix` 的登记字段 doc 注释四项（含 `types`）、旧三项形态零残留（`include_str!` 源码文本锚，零行为）；既有工具集合 / 注入矩阵 / `model_write_lock` 断言原样复跑 |

#### 零改动面

| 项 | 描述 |
|---|---|
| `FixScope` / `ArchiDriftKind` | 九值 / 九值；无 `types` 专属 kind（名字参与既有两桶对账），`drift_fix_scope` 的两张 `match` 零改动 |
| 反馈边分派与有界性 | 三处 `FeedbackLoop` + 一处 `Terminal`、`ARCHI_FEEDBACK_LIMIT`、`MAX_REPORT_CHARS` 逐字不变 |
| `crates/core/workflow/src/prompts/**` | 14 份角色 prompt 零字节变化 |

### 模块增量：测试环节 prompt-only 第一批（test-phase-prompt-only-batch）

| 模块（FQN） | 落点 | 关键契约 |
|---|---|---|
| `Backend.Core.Orchestration.Protocol` | `crates/core/orchestration/src/protocol/prompt.rs` | `phase_attribution_section("test-execution")` 段内增 F1–F6 归因序（F5 排 F4 之前）；`decision_prompt` 签名与出参零变化，既有三根因字面零改动 |
| `Backend.Core.Orchestration.Protocol` | `crates/core/orchestration/src/protocol/prompt_test.rs` | 既有 9 条 needle 与其它相位零注入断言零改动；新增 needle `测试代码自身`（或 `F5`）可选 |
