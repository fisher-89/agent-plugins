// 生成于 archi-api 0.1.0 · common.json@sha256:1f8f0ec14abb —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};

/// run 状态六档（线词 camelCase）：三态运行期（`running` 与两类停等）+ 三态终局（`completed` / `stopped` / `failed`）。判「已定局」只认三个终局值，MUST NOT 用「不是 running」代理——两个停等态同样不是 running，但 run 还在飞。停等两态不落库（运行史只记终局与起点），故重启后不可恢复；终局由编排侧的单一收口出口写一次，`finished` 之后再出现的状态回写即缺陷。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ChangeRunStatus {
    /// 运行中（发起后的初值）
    Running,
    /// 相位间停等用户确认（停等面载荷另走确认事件）
    WaitingConfirm,
    /// 阻塞提问在等自由文本应答（载荷见 `AskPayload`）
    WaitingAsk,
    /// 全部相位（含归档）通过
    Completed,
    /// 受控终止（用户停止 / 确认不继续 / 决策动作 stop）：非失败语义，不记失败原因
    Stopped,
    /// 失败终止（写面失败 / 会话失败收敛 / 决策越权或无法解析）
    Failed,
}

/// 执行图步词汇（线词 camelCase，23 值）：会话型步（executor / evaluator / decision / specSync / resolveConflicts）、相位机与工具步、git 步、三门。**变体序与值冻结**：它同时是节点身份键的第二段（身份串里写的是 `as_str()` 的 snake_case 词，与落库侧同一词面，边表两端因此逐字可比），删改任一值都会让存量节点与边解不回来。`phaseStart` / `phaseLog` / `verdictGate` / `retryGate` / `whitelistGate` 五个是**存量解码词**：开相与落账已改为相位机固定动作、裁决已内化进 evaluator 与 decision 节点，新写面零产出——但它们 MUST NOT 被删除或重排。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ChangeStepKind {
    /// 相位执行会话（唯一有反馈边续注的会话角色）
    Executor,
    /// 相位评估会话（收口产出 checklist，verdict 由 checklist 推导）
    Evaluator,
    /// 失败路由决策会话（两动作封闭集）
    Decision,
    /// 开相（存量解码词：新写面零产出）
    PhaseStart,
    /// 静态检查门禁（可走定向反馈边）
    StaticCheck,
    /// 测试执行门禁（确定性执行链，绿跑零会话）
    TestExecution,
    /// 突变门禁（确定性执行链，首败即交决策、零会话）
    MutationTest,
    /// 基线恢复（git，initialize 相位）
    Clean,
    /// 相位落账（存量解码词：新写面零产出）
    PhaseLog,
    /// 裁决门（存量解码词：新写面零产出）
    VerdictGate,
    /// 相位重试预算门（存量解码词：新写面零产出）
    RetryGate,
    /// 回溯白名单门（存量解码词：动作裁决写 decision 节点 detail）
    WhitelistGate,
    /// 归档前置只读核对（内联步，零子进程）
    Preflight,
    /// worktree 全域提交（git）
    Commit,
    /// change 分支重放至主仓当前分支（git；冲突态保留给下一步）
    Rebase,
    /// 合入冲突解算会话（条件执行：无冲突即零会话跳过）
    ResolveConflicts,
    /// 主仓快进合入（git；零 merge commit）
    Merge,
    /// delta specs 同步会话（无 delta 或用户跳过即零会话）
    SpecSync,
    /// worktree 清理（尽力步：失败只记警告，步恒 passed）
    Cleanup,
    /// 归档双写收口（目录改名 + 状态翻转，单事务写面）
    Seal,
    /// 归档落盘提交（git，pathspec 圈定）
    Finalize,
    /// 架构漂移门禁（判据恒全仓，零版本控制取数）
    ArchiCheck,
    /// 契约生成（确定性渲染与写盘；零产出是成功）
    ApiGenerate,
}

/// 步状态四档。`stopped` 与 `failed` 是两件事：前者是停止 / 终止收敛（用户意图），MUST NOT 在呈现上读成红节点；后者才是这门禁没过。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ChangeStepStatus {
    /// 进行中（节点 pulse 态）
    Running,
    /// 通过（含「跳过」形态：跳过不是独立状态，跳过因写在 detail 里）
    Passed,
    /// 失败（图上红节点）
    Failed,
    /// 因停止 / 终止收敛（非失败语义）
    Stopped,
}

/// 一步的状态行，也是运行步节点的唯一输入面。**稳定身份键 = `(phase, attempt, step, instanceNo)`**：同一身份键会被多次 emit（running 拍 → 终态拍 → 会话 id / 输出引用的补挂拍），消费方按键合并，MUST NOT 把同键多拍当重复数据；反馈边重跑与同相位重跑产出的是**递增的 instanceNo 新节点**，故「同 phase 同 attempt 同 step 出现多个节点」是正常形态。合并纪律：状态与 detail 后到者覆盖，`startedAt` 保首见，`endedAt` 与 token 两值只在有值时覆写。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeStepState {
    /// 相位 id（相位表口径）。
    pub phase: String,
    /// 该相位的 attempt 号：回溯 / 重跑都会开新 attempt，故它跨重试单调递增、不回退。
    pub attempt: u32,
    /// 步词汇（身份键第三段）。
    pub step: ChangeStepKind,
    /// 同 `(phase, attempt, step)` 内的执行实例号，从 0 递增（身份键第四段）：反馈边修复重跑即递增新实例。
    pub instance_no: u32,
    /// 步状态（后到者覆盖）。
    pub status: ChangeStepStatus,
    /// 会话型步（executor / evaluator / decision / specSync / resolveConflicts）所属会话 id；工具步与 git 步恒 null。running 拍可能先为空、会话首个事件到达时补挂——「running 且 sessionId 为空」不是异常，消费方据此判「还没有可查的转录」。
    pub session_id: Option<String>,
    /// 人读一行：通过摘要 / 跳过因 / 失败记因，有界（超出即截断留痕）。它是摘要而非取数通道——全量诊断在会话转录或报告树里。
    pub detail: Option<String>,
    /// 输出记录引用（exec-outputs 的回查键，用它可以取回该步的完整 stdout）；不是报告路径——架构 / 测试报告的位置在 detail 或报告树里，MUST NOT 拿本字段拼报告路径。
    pub output_ref: Option<String>,
    /// 步起点（UTC unix 毫秒）。同键后续拍不改写它——瞬步的 `startedAt == endedAt` 是正常形态。
    pub started_at: i64,
    /// 收口时刻（UTC unix 毫秒）；running 恒 null。持续为 null 即「这步没收口」（进程中断的残留步也如此）——不是 0，也不是「立即结束」。
    pub ended_at: Option<i64>,
    /// 本步会话用量（输入向，该步各轮的求和）；只有会话型步的终态有值。null = 未记录（用量缺席合法），MUST NOT 读成 0。
    pub token_input: Option<u64>,
    /// 本步会话用量（输出向；缺席语义同 `tokenInput`）。
    pub token_output: Option<u64>,
}

/// 阻塞提问的等待中载荷：问题 + 候选选项。选项只是候选——用户可自由作答，应答原文才是权威，消费方 MUST NOT 按选项下标回填答案。两个可选列是后续追加的：旧线载荷读 null，缺省因此**合法**（不是数据损坏）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AskPayload {
    /// 要用户裁决的问题（单问）。
    pub question: String,
    /// 候选选项（非空；用户也可自由作答）。
    pub options: Vec<String>,
    /// 本次提问对应的工具调用 id，行内卡据此判「这条 ask 是否仍在等」；旧线载荷为 null，此时判活 MUST NOT 以「载荷在场」代理。
    pub tool_call_id: Option<String>,
    /// 发起该提问的会话 id（转录面板据此定位到那一轮）；旧线载荷为 null。
    pub session_id: Option<String>,
}

/// 归档前的只读聚合像（库读 + 版本控制探测）：归档停等面的数据面，归档相位的 Preflight 步以同一函数重算并交给后续步。它是**视图**——改它不改变任何归档决定，真正的写动作由后续步各自执行。两列根各钉一侧：`worktree` 是落位目录（git 步的锚），`execRoot` 是记录的执行根（产物与 delta specs 探测的锚），MUST NOT 互相顶替（拿执行根喂 git 步会删错目录，拿落位目录探测产物会恒「全缺」）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchivePreflight {
    /// change 磁盘名（裸名，一切磁盘面路径由它拼）。
    pub name: String,
    /// 完成度结论：相位表内全部相位均为非 stale 的 pass / skipped。工作流类型无相位表时恒 false——那读作「不可核算」，不是「一个都没过」。
    pub completed: bool,
    /// 未通过的相位 id 清单；工作流类型不受支持时为空（与 `completed = false` 合读即「不可核算」）。
    pub incomplete_phases: Vec<String>,
    /// 缺席的产物文档（proposal.md / design.md / tasks.md 的子集；文件名口径）。
    pub missing_artifacts: Vec<String>,
    /// delta specs 的 capability 清单（含 `spec.md` 的子目录名，字典序）。空清单即「无 delta 可同步」，归档链的同步步据此零会话跳过。
    pub delta_specs: Vec<String>,
    /// change 的落位目录（git 步与清理步的唯一锚）；null = 存量主仓形态（无独立 worktree），后续 git 步全部幂等跳过。
    pub worktree: Option<String>,
    /// 记录的执行根原始列；null = 与 `worktree` 同值（旧记录的缺省语义）。
    pub exec_root: Option<String>,
    /// change 分支名（`change/<name>`）：只在 worktree 记录在场时在案。
    pub branch: Option<String>,
    /// 合入目标（主仓当前分支名）：worktree 记录在场才探测，探测失败为 null——呈现面 MUST NOT 把 null 读成「无需合入」。
    pub merge_target: Option<String>,
}

/// 发起的立即返回凭据（与提前 resolve 的命令面同型）：发起那一刻 run 标识就已定，运行态另经事件通道流出。消费方 MUST NOT 拿本返回值当状态查询面（它不随 run 推进而更新）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRunSummary {
    /// 本 run 的串链标识（运行史按它归组）；只在单次发起的生命周期内有意义。
    pub run_id: String,
    /// 返回时刻的状态（恒为 running）。
    pub status: ChangeRunStatus,
}

/// ToolStep 契约（进程内缝）：相位机四步由编排侧 [`crate::steps::LocalToolSteps`] 直调写面，static-check 委托注入的 [`StaticCheckRunner`]。 archi-check 门禁产出（`passed` 由 runner 侧从报告派生，判据是三合取：`errors` 空 ∧ `model.structuralErrors` 空 ∧ 零 `error` 档接口判据——`warnings` / `suppressed` / `warn` 档判据一律不影响通过判定）。**零 Serialize 不进 IPC**：只在进程内 walker 反馈边与步 detail 消费，全量明细留报告文件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ArchiCheckOutcome {
    /// 门禁结论（`errors` 空 ∧ 结构错空 ∧ 零 `error` 档接口判据）
    pub passed: bool,
    /// 诊断文本（runner 侧装配并**有界**：通过态为人读摘要、失败态为违例明细 + 按命中类别取舍的两类处置提示；整体不超过 `MAX_REPORT_CHARS` 量级）
    pub diagnostics: String,
    /// 执行面归因（生产路径恒 `None`——本 runner 零进程；字段保留以与既有三 outcome 同形，取消时落 `Some(RunFault::Stopped)`）
    pub fault: Option<RunFault>,
    /// 报告目录（`reports/archi`，经 layout 槽位单点派生）
    pub report_dir: String,
    /// 报告文件路径（`None` = 落盘失败——审计面降级不阻断结论）
    pub report_ref: Option<String>,
}

/// archi-check 门禁缝（infra 实现，`crates/infra/archi`；检查域家族第四成员， 与 [`MutationRunner`] 同式——**本 runner 零进程**，判定全部复用 `archi` 的 漂移判定纯函数）。产出契约同 `ToolStepOutput` 封闭集 （`ToolStepOutput::ArchiCheck`）。**三参显式化**：`root` = exec root （worktree / 主仓根——模型与源码同根）、`name` = change 磁盘名（报告目录 `change_reports(root, name, ReportSlot::Archi)` 派生）、末位取消信号。报告槽位不设 形参（恒 `ReportSlot::Archi`，runner 内部取用）——三处挂载点同树落 `reports/archi`， 靠报告体自述区分。**没有模式形参**：判定恒全仓、零 vcs 取数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiCheckRunner;

/// git 步执行缝（walker 第三执行缝）：归档相位的 git 步（commit / rebase / merge / finalize）与前置探测（current_branch / branch_merged）经本缝直调； port 定义落消费者（core/orchestration），实现驻 `crates/infra/vcs` （进程 spawn 不进 core）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveVcsPort;

/// 契约生成步产出载荷（`ToolStepOutput::ApiGenerate`）：**零产出是成功**（四类 跳过形态都记空 `written` / `unchanged`），内容失败只在 `diagnostics` 非空时表达 （走定向反馈边），执行面归因在 `fault`。 **零 `Serialize`、不出线**：不进 `RunUpdate` / `RunNodeRecord`、不改 `src/types/generated/bindings.ts`（与 [`RunFault`] 同口径）。节点 `detail` 只放 计数摘要（完整路径清单对读图的人是噪声，回查归 `git status` 与生成物检查）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactGenerateOutcome {
    /// 本轮实际写入的生成物（repo 相对 POSIX 串）
    pub written: Vec<String>,
    /// 字节相同、未重写的目标（幂等面）
    pub unchanged: Vec<String>,
    /// 渲染 / 写盘失败诊断行（非空即走反馈边；零产出时为空）
    pub diagnostics: Vec<String>,
    /// 执行面归因（`None` = 结论本身有效）
    pub fault: Option<RunFault>,
}

/// 契约生成缝（infra 实现，`crates/infra/archi`）：**独立** trait，MUST NOT 并进 [`ArchiCheckRunner`]——一个 runner 一件事（那是只读判定，这是写盘动作）。 实现 MUST 委托既有单点（渲染 `archi::api::workspace_render` + 写盘 `api_artifacts::write_artifacts`），MUST NOT 重实现渲染 / 比对 / 写盘、MUST NOT 出现第二份 `fs::write` 生成物。形参不收 `name`（生成物零报告槽位），但收 `cancel`：`fault = Stopped` 只能由本 runner 产生（walker 无法凭空造它）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactGenerateRunner;

/// ask 编排状态面（实现驻壳层 sink）：`ask_started` 广播「本条 ask 已开始」 （携完整载荷——`question` / `options` / `tool_call_id` / `session_id`）， `ask_resolved` 表达「本条 ask 结束」（停等态清理单点触发）。 与 [`RunEventSink`] 分立：前者是 `RunUpdate` 六变体的通用出口，本 trait 是 ask 语义的收窄面（两方法），非 change 来源可由空实现满足。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AskPort;

/// ask 参数校验产物。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AskQuestion {
    /// 本问标识：应答 map 的键（`^[A-Za-z][A-Za-z0-9_-]{0,63}$`）
    pub name: String,
    /// 要问用户的问题（单问；多问经多次调用）
    pub question: String,
    /// 候选选项（非空；用户也可自由作答）
    pub options: Vec<String>,
}

/// 候选相位最近一次 eval report（决策有界输入的第三面）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CandidateReport {
    pub phase: String,
    /// 形状留白（`Option<Verdict>`）
    pub verdict: Option<serde_json::Value>,
    pub report: Option<String>,
}

/// run 控制注册表：命令层读写、walker 持 [`RunGuard`] 写。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeFlowControl;

/// 重挂快照：进程内 run 控制注册表在 view 重建时的状态恢复面（run 终态后 为 None——快照只覆盖运行期，收口后常驻渲染由库读史承载）。合并查询活面 消费（`ActiveRunView` 投影源，unify-run-state-persistence D11）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRunSnapshot {
    pub run_id: String,
    pub status: ChangeRunStatus,
    /// 当前相位（停等定位用）
    pub phase: Option<String>,
    /// 当前 attempt
    pub attempt: Option<u32>,
    /// waitingAsk 时的中断载荷
    pub ask: Option<AskPayload>,
    /// waitingConfirm 且停等点为 archive 前时的归档前置载荷（其余停等点 None）
    pub archive: Option<ArchivePreflight>,
    /// 发起时刻（UTC unix 毫秒；与 RunRequest.started_at 同值入表）
    pub started_at: i64,
    /// 节点累积器快照（全词汇 emit 序，稳定身份键；重挂恢复节点表不再恒空）
    pub nodes: Vec<ChangeStepState>,
    /// 边累积器快照（四 kind emit 序；重挂恢复边表不再恒空）
    pub edges: Vec<ChangeStepEdge>,
}

/// 执行图边：端点恒为节点身份键，`kind` 四值封闭集（[`EdgeKind`]）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeStepEdge {
    /// 源节点身份键 —— 形状留白（`NodeKey`）
    pub from: serde_json::Value,
    /// 目标节点身份键 —— 形状留白（`NodeKey`）
    pub to: serde_json::Value,
    /// 边 kind（四值） —— 形状留白（`EdgeKind`）
    pub kind: serde_json::Value,
}

/// 决策动作封闭集（线形态见 `finish.rs` 的 decision 形态 parameters）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum DecisionAction {
    /// 白名单内自主回溯
    Backtrack,
    /// 受控终止 run
    Stop,
}

/// 决策有界输入。 字段面是**有界契约**（零增删）：prompt 侧恒注入的「写权分工（缺陷类型 → 回哪个 相位）」对照段在 [`crate::prompt::decision_prompt`] 装配，不读本结构之外的事实、 MUST NOT 成为白名单来源（回溯目标仍只由 `allowed` 决定）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct DecisionInput {
    /// 失败相位 id
    pub phase: String,
    /// 失败 attempt 号
    pub attempt: u32,
    /// change **目录名**（`openspec/changes/<change>/` 的 `<change>`；取值链单处 = `build_decision_input` 取 `ChangeDetail.name`）。**MUST NOT 用 `change_id`**—— 那是 UUID 形态的身份锚，拼出的路径不存在。用途只补路径、不预抽内容。
    pub change: String,
    /// fail checklist（fail 项 + evidence）
    pub fail_checklist: Vec<serde_json::Value>,
    /// 失败条目 `report` 原文（升格落账写入的完整明细，有界 ≤ [`MAX_REPORT_CHARS`](crate::verdict::MAX_REPORT_CHARS)）——决策 prompt 「失败相位报告」段的唯一来源
    pub fail_report: String,
    /// phase-next 白名单（随 error 响应下发，walker 不自相位表推导——守住路由 红线）；每项携相位特性描述（路由层自相位表下发），决策 prompt 逐条渲染 供判断
    pub allowed: Vec<serde_json::Value>,
    /// 候选相位最近 eval report
    pub candidates: Vec<CandidateReport>,
    /// 回溯重做窗口集合（透传自写面 error 响应；walker MUST NOT 自读 store、 MUST NOT 自相位表二次推导——判据与渲染单源 = 写面「回溯重做窗口推导 与 prompt 携带」）
    pub backtrack_window: Vec<serde_json::Value>,
}

/// git diff 变更文件上下文缝（infra 实现；W5——git diff 是进程 spawn，落 infra）。产出为拼接好的上下文文本（porcelain 清单 + diff HEAD 补丁）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DiffContextPort;

/// verdict 封闭结构（收口载荷的 evaluator 臂）：`verdict` 恒由 [`derive_verdict`] 从 `checklist` 推导（模型不可提交），`report` 与 `checklist` 来自 `finish_step` 参数；phase / attempt / skipped 由 walker 按 provenance 盖戳落账（evaluator 不回声，故本类型不含三字段）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EvaluatorChecklist {
    /// 形状留白（`Verdict`）
    pub verdict: serde_json::Value,
    pub report: String,
    pub checklist: Vec<serde_json::Value>,
}

/// 收口载荷（`SystemNotice{finish_step}.payload` 的线形态）：外部 tag，线值为 `{"evaluator": {...}}` / `{"decision": {...}}`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum FinishPayload {
    /// evaluator 步：逐项 checklist（verdict 由 checklist 推导）
    Evaluator,
    /// 决策步：两动作封闭集之一
    Decision,
}

/// `ls-files -s` 解析像（stage 0 = 正常条目；1/2/3 = unmerged 三方）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntry {
    /// 文件模式（如 `100644`）
    pub mode: String,
    /// blob sha
    pub hash: String,
    /// stage 号（unmerged 三方为 1/2/3）
    pub stage: i64,
    /// 路径
    pub path: String,
}

/// 进程内工具步骤
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LocalToolSteps;

/// 突变归并计数载荷（`MutationMeasured` 计数面的 port 流量像——载荷类型自持， core/orchestration 零 checks 依赖）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct MutationCounts {
    pub killed: u64,
    pub survived: u64,
    pub timeout: u64,
    pub compile_error: u64,
    pub runtime_error: u64,
    pub ignored: u64,
    pub total: u64,
}

/// mutation-test spawn 缝（checks 边界 infra 实现；检查域家族第三成员，W4 红线 与 [`TestExecutionRunner`] 同型——spawn 不进 core）。产出契约同 `ToolStepOutput` 封闭集（`ToolStepOutput::MutationTest`）。**四参显式化**（E3）：`root` = exec root（worktree）、`name` = change 磁盘名（报告目录 `change_test_reports(root, name)` 派生）、`files` = 突变面清单入参、`patch` = `--in-diff` 补丁入参—— 两者同经 vcs 缝（[`ArchiveVcsPort::change_edit_set`] / [`change_edit_patch`]） 取数后由 `steps.rs` 注入，checks-runtime 依赖面零 vcs（清单 / 补丁唯一入口在 vcs 边界）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MutationRunner;

/// 突变跳过因两值（`Option` 缺省 = 已执行；线格式 snake_case 词）： `EmptyDiff` = 突变面为空（diff 空跳过）、`NoExecutor` = 全部 suite 无突变 执行器（框架设计上无执行器，与「工具没装」语义不同）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum MutationSkipReason {
    /// 突变面为空（编辑集无可突变文件落入任何 suite 桶）
    EmptyDiff,
    /// 全部 suite 无突变执行器（node-test 等）
    NoExecutor,
}

/// mutation-test 门禁结论三值（`TestExecutionConclusion` 同型；线格式小写词）： `Pass` = 逐 suite 全达标（含跳过面——null 观察期不判 fail）、`Fail` = 全部段 跑完但有 suite 未达标、`Error` = 段中断（段执行 error / harness 崩 / 超时）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum MutationTestConclusion {
    /// 逐 suite 全部达标 / 跳过面收口
    Pass,
    /// 全部段跑完但有 suite 未达标
    Fail,
    /// 段中断（错误摘要随 `feedback_text` 即时反馈，不等汇总）
    Error,
}

/// mutation-test 门禁产出载荷（**零 Serialize 不进 IPC**：只在进程内 walker 反馈边②与机械 checklist 消费，MUST NOT 经 bindings / `RunUpdate` 出线—— 全量明细留报告文件）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct MutationTestOutcome {
    /// 聚合结论
    pub conclusion: MutationTestConclusion,
    /// 跳过因（`None` = 已执行）
    pub skip: Option<MutationSkipReason>,
    /// 归并块口径得分（skip 时 0.0 占位）
    pub score: f64,
    /// 归并块口径阈值（首块阈值；skip 时 0.0 占位）
    pub threshold: f64,
    /// 归并计数
    pub counts: MutationCounts,
    /// 段级 + 归并报告路径清单（POSIX）
    pub report_paths: Vec<String>,
    /// 反馈文本（反馈边②报告指引式：结论摘要 + 报告路径清单；pass 恒空串； MUST NOT 内联存活突变体清单——明细由 executor 自行读报告）
    pub feedback_text: String,
    /// 执行面归因（`None` = 结论本身有效；在位时 `conclusion` 不参与门禁分派—— walker 先查 `fault`。mutation 面只产 `Stopped`：段超时仍走 `Interrupted` + `conclusion = Error`，有意不进 fault）
    pub fault: Option<RunFault>,
    /// 输出记录引用（`ExecOutput::Recorded { exec_id }`；跳过面 / 记录面降级 为空串 = 未记录——与 `TestExecutionOutcome.exec_id` 同口径，报告文件仍为 全量权威）
    pub exec_id: String,
}

/// 投影上下文：五个值全部由发起侧已读出的 `ChangeRecord` 与 run 局部量携带 （MUST NOT 为文案或主键再查一次 store）。 进程内类型：不出线、不进命令签名。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct NotifyContext {
    /// 工作区归属字符串（workspace root）
    pub root: String,
    /// change id（`source_ref` 的取值）
    pub change_id: String,
    /// change 展示名（文案必含要素）
    pub change_name: String,
    /// run id（幂等主键的成分）
    pub run_id: String,
    /// 工作流类型（`ConfirmWait` 的相位人话标签按它查相位表）
    pub workflow_type: String,
}

/// 输出引用上抛回调：脚本步在 `exec_id` 铸造（且 live 记录文件已创建）后立即触发 一次，使运行中的节点即可携 `output_ref` 进入 stdout 面板。 `Clone` 派生 + 手写 `Debug` / `PartialEq` / `Eq`（`Arc<dyn Fn>` 不实现后两者）： `Eq` 语义为**身份比较**（同一底层闭包才相等，沿 [`CancelFlag`] 的「同一底层对象 才相等」先例），故 [`ToolStepRequest`] 的 `derive(PartialEq, Eq)` 保持不变。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OutputRefSink;

/// rebase 结果：冲突语义 = 冲突态保留、不 abort——收口归调用方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum RebaseOutcome {
    /// 重放完成（分支已立于 onto 之上——等待主仓 ff-only 快进）。
    Rebased,
    /// 冲突（unmerged 清单非空；`-z` 归一路径；冲突态保留在 worktree）。
    Conflicted,
}

/// run 状态流出口：命令层桥接到 Channel 与 broadcast（walker 只认本缝）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunEventSink;

/// 执行面归因（检查结论**之外**的原因；`None` 侧 = 结论本身有效）。 `Stopped` = 用户停止（cancel 置位 → 进程树击杀 → `Terminal::stopped`）； `Environment(String)` = 环境错误摘要（瞬态锁耗尽 / 超时——相位重试必然再失败， MUST NOT 注回 executor、MUST NOT 升格相位 fail）。 **零 `Serialize`——不出线**：不进 `RunUpdate` / `RunNodeRecord` 载荷、不改 `src/types/generated/bindings.ts`（三 outcome 均只在进程内 walker 消费）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum RunFault {
    /// 用户停止（节点 `stopped`、run `stopped`）
    Stopped,
    /// 环境错误摘要（节点 `failed`、run `failed`；不注回 executor）
    Environment,
}

/// walker 持有的单 run 控制柄：emit / 当前会话槽 / 停等 / 取消观测。终态 收口在 walker 主入口单点 [`RunGuard::finish`]（消费 self——终态出口唯一）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunGuard;

/// run 运行史落库缝（unify-run-state-persistence）：walker 侧两写（起点第 一写 running 行 / 终态出口第二写终态 + 步整包）的唯一通道。sync 签名零 tokio（walker 调用点均在 async 语境但写面同步——store 同步调用惯例）； `Err` 串语义与既有 port 同型（`Display` 记因）。实现驻 `crate::run_history::StoreRunHistory`（组合根装配，core 零 infra 依赖）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunHistoryPort;

/// 变更通知（唯一 IPC 信封；unify-run-state-persistence D3 通知降位）：六 kind-only 变体与 [`RunUpdate`] 一一同型、零载荷——通知仅失效信号，查询 结果权威，客户端收通知自行重查统一视图（`get_change_detail`）与转录库。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum RunNotice {
    /// 步状态变更（→ 统一视图重查）
    Step,
    /// 执行图边变更（→ 统一视图重查）
    Edge,
    /// WorkerAgent 会话事件透传（→ 转录库重查）
    SessionEvent,
    /// ask 中断（→ 统一视图重查）
    Ask,
    /// phase 间停等确认（→ 统一视图重查）
    ConfirmWait,
    /// 终态收口（→ 统一视图重查定局）
    Finished,
}

/// 事件轨出口缝：core 只认 trait，实现驻壳层（壳把它转发到通知扇出点）。 **旁路语义**：三个方法都无返回值、非 `async`——投递失败由实现自降级（一行 留痕），MUST NOT 上抛、MUST NOT 让随后的 `control.publish` 或命令返回值受 影响；实现 MUST NOT 在本 trait 内为失败再发一条通知（递归禁止）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunNotifier;

/// run 发起入参：workspace 根（exec root —— 会话 cwd / 检查域执行目录）+ 主 workspace root（归档相位的主仓锚：layout 解析 / 归档双写 / 落盘提交）+ change id + 会话窗口标识（`new_run_id` 铸造，每 run 一个）+ 发起时刻（命令层铸造， 与 `begin_run` 同值入 RunEntry——运行史 started_at 与统一视图 startedAt 的 同源锚）+ 「按指定 phase 停止」停止点（stop-before-phase）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct RunRequest {
    pub root: String,
    /// 主 workspace root（双 root 拆分：`root` 为 worktree exec root 时本字段 恒主仓；归档步的 git / layout 锚）
    pub main_root: String,
    /// worktree 落位目录（**host**，`None` = legacy 主 root change）。git 步与 回收的唯一锚——MUST NOT 从 `root`（执行根）反推：子目录 workspace 下两者 恒不等，拿执行根喂 `restore_baseline` / `worktree_snapshot` 会得到「命令 都成功但域外改动被丢 / 索引缩域」的半域失败形态
    pub worktree: Option<String>,
    /// change 身份锚（uuid 形态；一切寻址入参）
    pub change_id: String,
    pub run_id: String,
    pub auto_next_phase: bool,
    /// 停止点相位名（`Some(phase)` = 进入该相位前必停等确认一次，无论 auto 与 否；命令层固定 `Some("archive")`——归档为独立手动执行门）
    pub stop_before: Option<String>,
    /// 发起时刻（UTC unix 毫秒；run 运行史 started_at 落库与快照投影同源）
    pub started_at: i64,
}

/// run 状态流信封（tag `ipc` 判别，TS 镜像经 bindings 再生成直出）： 步状态与执行图边上图、会话事件透传转录面板、ask / 确认停等驱动控制面 板、终态收口。 进程内 seam 类型（命令层 worker sink 载荷消费）；IPC 面经 [`RunNotice`] kind-only 降位（D3），载荷不出进程。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum RunUpdate {
    /// 步状态变更（运行步节点上图输入）
    Step,
    /// 执行图边（边表累积输入；四 kind 显式落边）
    Edge,
    /// WorkerAgent 会话事件透传（转录面板实时流）
    SessionEvent,
    /// ask 中断（阻塞工具 `ask_user_question` 正在等待应答）
    Ask,
    /// phase 间停等确认（archive 前停等点随行归档前置只读载荷；其余停等点 None）
    ConfirmWait,
    /// 终态收口（walker 收敛唯一出口）
    Finished,
}

/// static-check 门禁产出（passed=false 走定向反馈边）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct StaticCheckOutcome {
    pub passed: bool,
    pub diagnostics: String,
    /// 执行面归因（`None` = 结论本身有效；在位时 `passed` 不参与门禁分派—— walker 先查 `fault`）
    pub fault: Option<RunFault>,
    /// 全量输出引用（`ExecOutput::Recorded { exec_id }`；默认 recorded → 恒回填 `Some(exec_id)`，落盘失败降级 `None`——不阻断检查主流程；反馈边仍只消费 `diagnostics`，全量经本引用回查）
    pub output_ref: Option<String>,
    /// 报告目录（按槽位经 layout 单点派生，pass / fail / 无配置直过三分支均携 ——baseline Terminal 文案供给面，与 `TestExecutionOutcome.report_dir` 对称）
    pub report_dir: String,
}

/// static-check spawn 缝（infra 实现；W4——static-check 非 agent 会话，独立 port 不并入 [`WorkerAgentPort`]）。产出契约与 [`ToolStepPort`] 同封闭集 （`ToolStepOutput::StaticCheck`）。**磁盘面 port 收 name**（报告目录 `change_reports(root, name, slot)` 为 name 化磁盘面、按槽位派生，infra 侧零 store 依赖）；id → 记录 → name 的解析在 `steps.rs` 消费点（与 [`TestExecutionRunner`] 同式）。`slot` 报告槽位：test 缺省 / baseline 基线 检查——报告锚点与 exec-outputs 记录同锚派生，执行语义零分叉。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StaticCheckRunner;

/// `status --porcelain -z` 解析像（XY = index / worktree 状态码；untracked 为 "?","?"；rename 条目记新路径）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StatusEntry {
    /// index 侧状态码
    pub x: String,
    /// worktree 侧状态码（' ' = 工作区对 index 干净）
    pub y: String,
    /// 路径（rename / copy 条目记新路径）
    pub path: String,
}

/// `'static` 步状态发射器：`(root, change_id)` 复合键 + 注册表 `Arc`，唯一构造面 是 [`RunGuard::emitter`]。 `'static` 约束是硬性的——上抛回调跨 port 边界（`ToolStepRequest.on_output_ref`）， 不能借用 `&RunGuard`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StepEmitter;

/// [`RunHistoryPort`] 的 store 适配器（组合根装配）：写面校验与落库全归 `workflow::write` 单点（run_start / run_finish），本适配器零业务逻辑。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreRunHistory;

/// db 快照源：绑定 workspace 根与 store 缝（组合根装配）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreSnapshot {
    /// 绑定的 workspace 根
    pub root: String,
}

/// test-execution 门禁结论三值（checks 域聚合 `Conclusion` 的 port 映射像； 线格式小写词，`WorkerRole` 先例同型）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum TestExecutionConclusion {
    /// 全部 suite 通过且覆盖达阈
    Pass,
    /// 存在测试失败 / 覆盖或突变未达阈
    Fail,
    /// 存在执行错误（命令非零退出且结果不可解析 / 超时等）
    Error,
}

/// test-execution 门禁产出载荷
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct TestExecutionOutcome {
    /// 聚合结论
    pub conclusion: TestExecutionConclusion,
    /// 用例总数
    pub total: u64,
    /// 通过数
    pub passed: u64,
    /// 失败数
    pub failed: u64,
    /// 跳过数
    pub skipped: u64,
    /// 诊断摘要（单条截断 + 至多 10 条，walker `diagnose_brief` 口径）
    pub findings_brief: String,
    /// 修复边明细文本（fail / error 非空、pass 恒空串）
    pub findings_detail: String,
    /// 报告目录（change 报告树，全量 findings 所在）
    pub report_dir: String,
    /// 输出记录引用（`ExecOutput::Recorded { exec_id }`，经 `exec::read_exec_output` 回查；与 `report_dir` 同锚同口径，落盘失败空串 = 未记录——`report_dir` 报告仍为全量权威）
    pub exec_id: String,
    /// 执行面归因（`None` = 结论本身有效；在位时 `conclusion` 不参与门禁分派—— walker 先查 `fault`）
    pub fault: Option<RunFault>,
}

/// test-execution spawn 缝（checks 边界 infra 实现；W4 红线与 [`StaticCheckRunner`] 同型——检查域家族第二成员，spawn 不进 core）。产出 契约同 `ToolStepOutput` 封闭集（`ToolStepOutput::TestExecution`）。**磁盘面 port 收 name**（报告目录 `change_reports(root, name, slot)` 为 name 化磁盘面、 按槽位派生，infra 侧零 store 依赖）；id → 记录 → name 的解析在 `steps.rs` 消费点（D7）。`slot` 报告槽位：test 缺省（既有 `reports/test` 语义零改动）/ baseline 基线检查（`reports/baseline` 分树隔离）——复用门按本槽位报告树判定。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TestExecutionRunner;

/// 工具步命令封闭集（相位机四步 + 四检查门禁 + 归档内联三步；写通道唯一—— 相位机载荷直载写面输入类型，进程内直调 `workflow::write`）。各变体定位载荷 为 change **id**（一切寻址以 id 为准；磁盘面 name 由消费点经记录解析）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ToolCommand {
    /// 相位路由（read-only；run_id 为会话窗口标识）
    PhaseNext,
    /// 开启阶段（attempt 计时）
    PhaseStart,
    /// 评估落账（桌面代写）
    PhaseLog,
    /// 回溯落账（白名单自决策输出来源随行，写面二次校验兜底）
    Backtrack,
    /// 决策会话槽位挂账（该相位最新 eval 条目定点改写，幂等覆写）
    DecisionLog,
    /// static-check 门禁（`change_id` 归键：审计行按 change 可枚举；`slot` 报告 槽位——test 缺省 / baseline 基线检查，报告落点经 layout 槽位单点派生）
    StaticCheck,
    /// test-execution 门禁（确定性测试执行链；id 定位写面与记录，报告目录 派生经记录 name 解析；`slot` 报告槽位——test 缺省 / baseline 基线检查）
    TestExecution,
    /// mutation-test 门禁（确定性突变执行链；清单 / 补丁经 vcs 缝取数注入， 报告目录派生经记录 name 解析）
    MutationTest,
    /// archi-check 门禁（架构漂移判定，三处挂载：initialize 基线 / code-analyze / implement；报告槽位恒 `ReportSlot::Archi` 由 runner 单点取用 ——不设 slot 字段，避免出现恒一值的形参；三处同树落 `reports/archi`。 **零 vcs 触碰、恒全仓口径**：判据面是位置无关的幂等快照，没有模式与变更集）
    ArchiCheck,
    /// 归档前置只读载荷（store 读 + vcs 探测；请求 root 恒主 workspace root ——layout 解析与主仓分支探测锚）
    ArchivePreflight,
    /// 归档忽略面搬运（`openspec/changes/*` 由 gitignore 排除时，change 目录 不随合入进入主仓——自执行根复制 active 目录，供 SpecSync 的 delta 读取 与 Seal 的目录改名消费；请求 root 恒主 workspace root，执行根自记录 解析；复制面仍被排除面覆盖，零提交动作）
    ArchiveStage,
    /// 归档双写收口（写面 `archive` 单点复用：目录改名 + db 翻转；请求 root 恒主 workspace root）
    ArchiveSeal,
    /// 契约生成步（确定性渲染 + 写盘；`dev-design` 相位在 evaluator 之前机械生成 一轮）。`change_id` 只作同形寻址锚——本臂不读 store、不落审计行。
    ApiGenerate,
}

/// 工具步产出（封闭集，载荷 = 写面原生类型；PhaseNext 体量最大（白名单 + prompt 双 Vec），Box 收敛变体尺寸差）。`MutationTestOutcome` 载荷携 f64 （score / threshold）——本枚举只派生 `PartialEq`（零 `Eq`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ToolStepOutput {
    PhaseNext,
    PhaseStart,
    PhaseLog,
    Backtrack,
    DecisionLog,
    StaticCheck,
    TestExecution,
    MutationTest,
    ArchiCheck,
    ArchivePreflight,
    ArchiveStage,
    ArchiveSeal,
    ApiGenerate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ToolStepPort;

/// 工具步请求：workspace 根 + 步命令 + 取消信号 + 输出引用上抛回调。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ToolStepRequest {
    /// workspace 根（写面 layout 解析与 spawn cwd）
    pub root: String,
    pub command: ToolCommand,
    /// 取消信号（run 级进程面标志；walker `run_tool` 单点从 `guard.cancel_flag()` 取值填充，各步函数不各自取值。缺省 `CancelFlag::never()` = 永不取消—— 非取消路径行为零变化）。`Eq` 语义为**身份比较**（同一底层原子才相等）， 故本载荷 derive 保持不变。 —— 形状留白（`CancelFlag`）
    pub cancel: serde_json::Value,
    /// 输出引用上抛回调（缺省 `None` = 老行为：running 拍不带输出引用，终态拍按 产出回填）。在位时 runner 须在 live 记录文件**已创建之后**调用一次。
    pub on_output_ref: Option<OutputRefSink>,
}

/// WorkerAgent 会话执行契约（假引擎缝）：infra 内核适配实现，测试以预录 事件序列的假引擎直驱 walker。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkerAgentPort;

/// WorkerAgent 角色（source_ref 定式的第三段；D3）。归档相位的两 agent 步各 占一词（`spec_sync` / `resolve_conflicts`）——同 phase 同 attempt 内 source_ref 唯一，不撞号。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum WorkerRole {
    Executor,
    Evaluator,
    Decision,
    /// 归档 delta specs 同步会话（SpecSync 步）
    SpecSync,
    /// 归档合入冲突解算会话（ResolveConflicts 步）
    ResolveConflicts,
}

/// WorkerAgent 会话产出：密封事件全集（提取器输入）+ 终态 + 最终消息载体 所属会话 id + 收口载荷（`finish_step` 的工具协议产物；缺席 = 本步未收口）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct WorkerTurnOutcome {
    pub session_id: String,
    /// 形状留白（`AgentRunStatus`）
    pub status: serde_json::Value,
    pub final_message: Option<String>,
    pub transcript: Vec<serde_json::Value>,
    /// 收口载荷（转录末条 `SystemNotice{finish_step}` 反序列化；缺失 / 损坏即 `None`——提取单点在 [`crate::transcript::finish_payload`]）
    pub finalized: Option<FinishPayload>,
}

/// WorkerAgent 会话执行请求：一轮新会话（walker 恒 New——每步每会话独立， static-check 反馈边经 `continue_session` 同会话续注）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct WorkerTurnRequest {
    /// workspace 根（会话 cwd）
    pub root: String,
    /// 组装好的轮 prompt
    pub prompt: String,
    /// 来源归属（source 恒 "change"，source_ref = change id / 相位 / 角色 / attempt 四段） —— 形状留白（`SessionProvenance`）
    pub provenance: serde_json::Value,
    /// permission 档（run 恒 bypassPermissions） —— 形状留白（`AgentPermissionMode`）
    pub permission: serde_json::Value,
    /// 模型等级 —— 形状留白（`ModelLevel`）
    pub model_level: serde_json::Value,
    /// 同会话续注（static-check 定向反馈边注入同一 executor 会话）
    pub continue_session: Option<String>,
    /// agent 实例 id（None 走默认解析）
    pub agent: Option<i64>,
    /// 角色（provenance sourceRef 组装面）
    pub role: WorkerRole,
}

/// 只读快照契约：`ChangeDetail` 只读装配（决策输入与前置校验的输入面；读、 写是两个关注点——写触点唯一经 `workflow::write` 写面）。第二参为 change **id**（经 queries id 寻址）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowSnapshotPort;

/// worktree 工作区快照（合入冲突后验的 A/B 对比基面，锚 = worktree）：A = 冲突 即时、B = 解冲突收口前各取一次，由归档链纯函数逐字对比。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct WorktreeSnapshot {
    /// HEAD（A 时点 = 重放停止时的 HEAD——rebase 半程不前移分支引用）。
    pub head: String,
    /// rebase 目标分支或commit
    pub rebase_head: Option<String>,
    /// porcelain 状态条目（`-z` 归一）。
    pub status: Vec<StatusEntry>,
    /// 索引条目（`ls-files -s -z` 归一）。
    pub index: Vec<IndexEntry>,
}

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type NewRunId = fn() -> String;
pub type FinalAssistantText = fn(&[serde_json::Value]) -> Option<String>;
pub type WalkRun = fn(WorkerAgentPort, ToolStepPort, ArchiveVcsPort, WorkflowSnapshotPort, RunHistoryPort, ChangeFlowControl, RunGuard, RunRequest, Option<RunNotifier>) -> ChangeRunStatus;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: NewRunId = super::walker::new_run_id;
const _: FinalAssistantText = super::transcript::final_assistant_text;
const _: WalkRun = super::walker::walk_run;
