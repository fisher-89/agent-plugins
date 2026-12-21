use serde::{Deserialize, Serialize};
use specta::Type;

pub use workflow::state::RunEdgeKind as EdgeKind;

/// run 状态六档（camelCase 线格式）：三态运行期（running / 两类停等）与
/// 三态终局（completed / stopped / failed）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ChangeRunStatus {
    /// 运行中
    Running,
    /// phase 间停等用户确认
    WaitingConfirm,
    /// ask 中断，等待自由文本应答
    WaitingAsk,
    /// 全相位（含 archive 相位）pass 走完
    Completed,
    /// 受控终止（用户停止 / confirm=false / 决策 stop 动作）
    Stopped,
    /// 失败终止（写面 / 会话失败 / 决策解析失败显式停给用户）
    Failed,
}

impl ChangeRunStatus {
    /// 终局判别：终态 run 自注册表除名、订阅释放（run 运行史已落库
    /// unify-run-state-persistence——图派生源 = 库读史 ∪ 注册表在飞 run，
    /// 重启后库史可达，本判别仅承载订阅释放与除名时点）。
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Stopped | Self::Failed)
    }
}

/// 步词汇（四类节点可辨）：WorkerAgent 步（executor / evaluator / decision /
/// spec-sync / resolve-conflicts）+ 相位机 / 工具步（phase-start / phase-log /
/// static-check / test-execution / mutation-test / archi-check / api-generate /
/// preflight / seal）+ Git 步
///（clean / commit / rebase / merge / cleanup / finalize——clean 为 initialize
/// 基线恢复步）+ Gate 三门。
//
// 辅助步与三门 gate 为存量解码词汇：PhaseStart / PhaseLog / VerdictGate /
// RetryGate / WhitelistGate 新写面零产出（开相 / 落账改相位机固定动作、verdict
// 裁决内化进 evaluator 步、动作裁决写 decision 节点 detail），但出线词与节点身份
// 键的存量行依赖它们——变体与序冻结，MUST NOT 删除或重排。注记用 `//` 而非
// `///`：线面 bindings 直出 doc 注释，本词汇面值集零变化，注释不得溢出入线面。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ChangeStepKind {
    /// executor 会话
    Executor,
    /// evaluator 会话
    Evaluator,
    /// 决策会话
    Decision,
    /// phase-start 相位机步
    // decode-only：开相改相位机固定动作（`enter_phase`），新写面零产出
    PhaseStart,
    /// static-check 工具步
    StaticCheck,
    /// test-execution 门禁工具步（确定性测试执行链，绿跑零 agent）
    TestExecution,
    /// mutation-test 门禁工具步（确定性突变执行链，独立反馈边②）
    MutationTest,
    /// initialize 基线恢复步（vcs）
    Clean,
    /// phase-log 相位机步
    // decode-only：落账改相位机固定动作（`settle_phase`），新写面零产出
    PhaseLog,
    /// verdict 解析门
    // decode-only：裁决内化进 evaluator 步，新写面零产出
    VerdictGate,
    /// retry 预算门（phase-next 重试 / 上限分叉）
    // decode-only：节点写面已归零，变体沿辅助步先例冻结
    RetryGate,
    /// backtrack 白名单门（决策越权预校验）
    // decode-only：动作裁决写 decision 节点 detail，节点写面已归零
    WhitelistGate,
    /// 归档前置只读校验步（内联步）
    Preflight,
    /// 归档 worktree 提交步（vcs）
    Commit,
    /// 归档分支重放步（vcs）
    Rebase,
    /// 归档合入冲突解算步（agent 会话；条件执行）
    ResolveConflicts,
    /// 归档主仓快进步（vcs）
    Merge,
    /// 归档 delta specs 同步步（agent 会话）
    SpecSync,
    /// 归档 worktree 清理步（vcs，尽力步）
    Cleanup,
    /// 归档双写收口步（内联步）
    Seal,
    /// 归档落盘提交步（vcs）
    Finalize,
    /// archi-check 门禁工具步（架构漂移判定，定向反馈边）
    ArchiCheck,
    /// 契约生成工具步（dev-design 相位确定性生成一轮；尾部追加）
    ApiGenerate,
}

impl ChangeStepKind {
    /// 线格式 snake_case 词（节点身份串口径——与落库侧 `RunStepKind::as_str()`
    /// 同词面，边表端点跨两侧逐字可比）。
    pub fn as_str(self) -> &'static str {
        match self {
            ChangeStepKind::Executor => "executor",
            ChangeStepKind::Evaluator => "evaluator",
            ChangeStepKind::Decision => "decision",
            ChangeStepKind::PhaseStart => "phase_start",
            ChangeStepKind::StaticCheck => "static_check",
            ChangeStepKind::TestExecution => "test_execution",
            ChangeStepKind::MutationTest => "mutation_test",
            ChangeStepKind::Clean => "clean",
            ChangeStepKind::PhaseLog => "phase_log",
            ChangeStepKind::VerdictGate => "verdict_gate",
            ChangeStepKind::RetryGate => "retry_gate",
            ChangeStepKind::WhitelistGate => "whitelist_gate",
            ChangeStepKind::Preflight => "preflight",
            ChangeStepKind::Commit => "commit",
            ChangeStepKind::Rebase => "rebase",
            ChangeStepKind::ResolveConflicts => "resolve_conflicts",
            ChangeStepKind::Merge => "merge",
            ChangeStepKind::SpecSync => "spec_sync",
            ChangeStepKind::Cleanup => "cleanup",
            ChangeStepKind::Seal => "seal",
            ChangeStepKind::Finalize => "finalize",
            ChangeStepKind::ArchiCheck => "archi_check",
            ChangeStepKind::ApiGenerate => "api_generate",
        }
    }
}

/// 步状态四档。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ChangeStepStatus {
    /// 步进行中（节点 pulse 运行态）
    Running,
    /// 步通过
    Passed,
    /// 步失败（图上红节点）
    Failed,
    /// 步因停止 / 终止收敛（非失败语义）
    Stopped,
}

/// 步状态行：一次 `RunUpdate::Step` 的载荷，运行步节点推导的唯一输入面。稳定
/// 身份键 = `(phase, attempt, step, instance_no)`——同 `(phase, attempt, step)` 的
/// 多次执行（feedback 重跑）以 `instance_no` 递增区分，前端直读直渲染。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeStepState {
    /// 相位 id
    pub phase: String,
    /// attempt 号
    pub attempt: u32,
    /// 步词汇
    pub step: ChangeStepKind,
    /// 同 `(phase, attempt, step)` 内的执行实例号（每次执行递增）
    pub instance_no: u32,
    /// 步状态
    pub status: ChangeStepStatus,
    /// WorkerAgent 步所属会话 id（工具步 / Gate 步为 None）
    pub session_id: Option<String>,
    /// 人读详情（失败记因 / 通过摘要）
    pub detail: Option<String>,
    /// 全量输出引用（`ExecOutput::Recorded { exec_id }`；Transient 恒 None）
    pub output_ref: Option<String>,
    /// 步开始时刻（UTC unix 毫秒，与域内 `now_millis()` 同源口径）——running
    /// emit 铸造；`accumulate_node` 合并无条件保首见（终态 emit 携带的同刻值
    /// 被丢弃，瞬步单 emit 首见即真值）
    pub started_at: i64,
    /// 步收口时刻（UTC unix 毫秒；running 恒 None，崩溃残留步终态 emit 未达
    /// 恒 None）——终态 emit 铸造；`accumulate_node` 合并 some 才覆写
    pub ended_at: Option<i64>,
    /// 本步 turn token 增量（`TurnDone.usage` 求和；仅 WorkerAgent 步终态有值，
    /// 缺席合法缺省）；`accumulate_node` 合并 some 才覆写
    pub token_input: Option<u64>,
    /// 本步 turn token 增量（输出向；口径同 [`ChangeStepState::token_input`]）
    pub token_output: Option<u64>,
}

/// 执行图节点身份键：`(phase, attempt, step, instance_no)`。
pub type NodeKey = (String, u32, ChangeStepKind, u32);

/// 执行图边：端点恒为节点身份键，`kind` 四值封闭集（[`EdgeKind`]）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeStepEdge {
    /// 源节点身份键
    pub from: NodeKey,
    /// 目标节点身份键
    pub to: NodeKey,
    /// 边 kind（四值）
    pub kind: EdgeKind,
}

impl ChangeStepEdge {
    /// 源节点身份串（边表端点口径，与 store `RunNodeRecord::node_id()` 同式）。
    pub fn from_node_key(&self) -> String {
        node_id(&self.from)
    }

    /// 目标节点身份串。
    pub fn to_node_key(&self) -> String {
        node_id(&self.to)
    }
}

/// 节点身份串组装单点：`"{phase}:{attempt}:{step}:{instance_no}"`（step 为
/// snake_case 线词，与落库侧 `RunStepKind::as_str()` 同词面）。
pub fn node_id(key: &NodeKey) -> String {
    format!("{}:{}:{}:{}", key.0, key.1, key.2.as_str(), key.3)
}

/// ask 载荷：阻塞工具 `ask_user_question` 的等待中问题与候选选项（详情页
/// `AskCard` 与聊天窗 ask 活卡共读同一载荷）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AskPayload {
    pub question: String,
    pub options: Vec<String>,
    /// 行内卡对账：本次 ask 对应哪个 `tool_use`（旧线载荷读 `None`）
    #[serde(default)]
    pub tool_call_id: Option<String>,
    /// core 铸会话 id（转录面板定位；旧线载荷读 `None`）
    #[serde(default)]
    pub session_id: Option<String>,
}

/// 归档前置只读载荷（store 读 + vcs 探测的聚合像）：归档相位前的停等面数据面，
/// 随 `RunUpdate::ConfirmWait` / `ChangeRunSnapshot` 出线（进程内，不落库）；
/// 归档相位的 Preflight 步以同一函数重算并交 `PhaseCursor` 供后续步消费。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchivePreflight {
    pub name: String,
    /// 完成度结论（workflow 相位表全相位 non-stale pass / skipped；无相位表恒
    /// false——警告词汇单点承载）
    pub completed: bool,
    /// 未过相位清单（workflow_type 不受支持时为空——不可核算）
    pub incomplete_phases: Vec<String>,
    /// 缺席产物文档（proposal.md / design.md / tasks.md 子集）
    pub missing_artifacts: Vec<String>,
    /// delta specs capability 清单（定位目录 specs/ 子树非空者）
    pub delta_specs: Vec<String>,
    /// worktree 记录（**落位目录 / host**；None = legacy 主 root change）。
    /// git 步（commit / rebase / merge / cleanup）与 merge-first 判定吃本列
    pub worktree: Option<String>,
    /// 执行根原始列（None = 与 `worktree` 同值；工件与 delta specs 探测吃本列）
    pub exec_root: Option<String>,
    /// change 分支名（worktree 记录在场才在案：`change/<name>`）
    pub branch: Option<String>,
    /// 主仓当前分支名（合入目标；worktree 记录在场才探测）
    pub merge_target: Option<String>,
}

/// 重挂快照：进程内 run 控制注册表在 view 重建时的状态恢复面（run 终态后
/// 为 None——快照只覆盖运行期，收口后常驻渲染由库读史承载）。合并查询活面
/// 消费（`ActiveRunView` 投影源，unify-run-state-persistence D11）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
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

/// 发起提前 resolve 返回值：run_id 立即可知，运行态经 Channel 流出（与
/// agent_start 提前 resolve 契约同型）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRunSummary {
    pub run_id: String,
    pub status: ChangeRunStatus,
}

/// run 状态流信封（tag `ipc` 判别，TS 镜像经 bindings 再生成直出）：
/// 步状态与执行图边上图、会话事件透传转录面板、ask / 确认停等驱动控制面
/// 板、终态收口。
/// 进程内 seam 类型（命令层 worker sink 载荷消费）；IPC 面经 [`RunNotice`]
/// kind-only 降位（D3），载荷不出进程。
#[derive(Debug, Clone, Serialize, Type)]
#[serde(tag = "ipc", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum RunUpdate {
    /// 步状态变更（运行步节点上图输入）
    Step { step: ChangeStepState },
    /// 执行图边（边表累积输入；四 kind 显式落边）
    Edge { edge: ChangeStepEdge },
    /// WorkerAgent 会话事件透传（转录面板实时流）
    SessionEvent {
        session_id: String,
        event: agent::AgentEvent,
    },
    /// ask 中断（阻塞工具 `ask_user_question` 正在等待应答）
    Ask { ask: AskPayload },
    /// phase 间停等确认（archive 前停等点随行归档前置只读载荷；其余停等点 None）
    ConfirmWait {
        phase: String,
        archive: Option<ArchivePreflight>,
    },
    /// 终态收口（walker 收敛唯一出口）
    Finished {
        status: ChangeRunStatus,
        reason: Option<String>,
    },
}

impl RunUpdate {
    /// kind 判别词（通知投影单点：`RunNotice` 六变体与 `RunUpdate` 六变体
    /// 一一同型对应）。
    pub fn kind(&self) -> &'static str {
        match self {
            RunUpdate::Step { .. } => "step",
            RunUpdate::Edge { .. } => "edge",
            RunUpdate::SessionEvent { .. } => "sessionEvent",
            RunUpdate::Ask { .. } => "ask",
            RunUpdate::ConfirmWait { .. } => "confirmWait",
            RunUpdate::Finished { .. } => "finished",
        }
    }
}

/// 变更通知（唯一 IPC 信封；unify-run-state-persistence D3 通知降位）：六
/// kind-only 变体与 [`RunUpdate`] 一一同型、零载荷——通知仅失效信号，查询
/// 结果权威，客户端收通知自行重查统一视图（`get_change_detail`）与转录库。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "ipc", rename_all = "camelCase")]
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

impl From<&RunUpdate> for RunNotice {
    /// kind 投影（载荷剥离单点：`ChangeFlowControl::publish` 广播侧消费）。
    fn from(update: &RunUpdate) -> Self {
        match update {
            RunUpdate::Step { .. } => RunNotice::Step,
            RunUpdate::Edge { .. } => RunNotice::Edge,
            RunUpdate::SessionEvent { .. } => RunNotice::SessionEvent,
            RunUpdate::Ask { .. } => RunNotice::Ask,
            RunUpdate::ConfirmWait { .. } => RunNotice::ConfirmWait,
            RunUpdate::Finished { .. } => RunNotice::Finished,
        }
    }
}

/// run 发起入参：workspace 根（exec root —— 会话 cwd / 检查域执行目录）+ 主
/// workspace root（归档相位的主仓锚：layout 解析 / 归档双写 / 落盘提交）+ change
/// id + 会话窗口标识（`new_run_id` 铸造，每 run 一个）+ 发起时刻（命令层铸造，
/// 与 `begin_run` 同值入 RunEntry——运行史 started_at 与统一视图 startedAt 的
/// 同源锚）+ 「按指定 phase 停止」停止点（stop-before-phase）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRequest {
    pub root: String,
    /// 主 workspace root（双 root 拆分：`root` 为 worktree exec root 时本字段
    /// 恒主仓；归档步的 git / layout 锚）
    pub main_root: String,
    /// worktree 落位目录（**host**，`None` = legacy 主 root change）。git 步与
    /// 回收的唯一锚——MUST NOT 从 `root`（执行根）反推：子目录 workspace 下两者
    /// 恒不等，拿执行根喂 `restore_baseline` / `worktree_snapshot` 会得到「命令
    /// 都成功但域外改动被丢 / 索引缩域」的半域失败形态
    pub worktree: Option<String>,
    /// change 身份锚（uuid 形态；一切寻址入参）
    pub change_id: String,
    pub run_id: String,
    pub auto_next_phase: bool,
    /// 停止点相位名（`Some(phase)` = 进入该相位前必停等确认一次，无论 auto 与
    /// 否；命令层固定 `Some("archive")`——归档为独立手动执行门）
    pub stop_before: Option<String>,
    /// 发起时刻（UTC unix 毫秒；run 运行史 started_at 落库与快照投影同源）
    pub started_at: i64,
}
