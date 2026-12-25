// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Orchestration.State 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/orchestration/src/state.rs 写 `#[path = "state.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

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

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {}

impl Ops for () {}

/// 执行图节点身份键：`(phase, attempt, step, instance_no)`。
pub type NodeKey = (String, u32, ChangeStepKind, u32);
