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

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type NewRunId = fn() -> String;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: NewRunId = super::walker::new_run_id;
