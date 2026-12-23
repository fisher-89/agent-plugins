use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use specta::Type;
use tokio::sync::Notify;

use crate::event::AgentEventKind;

/// permission-mode 三档；无头模式下档位决定工具审批行为（档位语义由能力
/// spec 留痕，本 crate 不解释）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AgentPermissionMode {
    /// CLI 默认档（需审批工具在无头下直接被拒）
    Default,
    /// 自动接受文件编辑
    AcceptEdits,
    /// 跳过全部审批（调试页默认档）
    BypassPermissions,
}

/// run 状态五档（落库 / 出线契约）：与 [`crate::state::AgentRunState`] 状态机
/// 内存态两型并存——本枚举是 serde camelCase 线格式与 store 落库形态的值域
/// 契约，状态机类型不出契约面（编排侧显式 `match` 映射）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AgentRunStatus {
    /// 运行中（轮 begin 落库行初值）
    Running,
    /// 正常收敛（TurnDone 事件 is_error=false）
    Completed,
    /// 失败收敛（TurnDone 事件 is_error=true / 无 TurnDone 异常终止 / 落库失败）
    Failed,
    /// 用户主动终止收敛（stop 显式请求，语义区别于引擎失败）
    Stopped,
    /// 进程中断后的客观终止（与 change run 域 `RunStatus::Interrupted` 同义）。
    /// 唯一写入点是启动标定 `calibrate_interrupted_agent_turns`——运行期收口
    /// （`finish_agent_turn` / kernel 映射 / 陈旧轮清理）MUST NOT 产生该值。
    /// 变体末位追加以保落库 bincode 变体索引不变（旧行解码值不变、零版本递增、
    /// 零迁移）。
    Interrupted,
}

/// 收口档位词汇：core 只承载词汇（`EvaluatorChecklist` = evaluator 步的逐项
/// checklist 收口，`Decision` = 决策步的路由决策收口），不认识 verdict / 动作语义
///（工具定义与校验归 infra / orchestration）。serde camelCase 线值
/// `"evaluatorChecklist"` / `"decision"`。**不派生 `specta::Type`**——引擎侧会话
/// 词汇不出线 IPC。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FinishSpec {
    /// evaluator 步：`{ report, items: [{ id, pass, evidence }] }` 形态
    EvaluatorChecklist,
    /// 决策步：两动作封闭集（backtrack / stop）
    Decision,
}

/// ask 装配档位：`Generic` = 只阻塞等应答（通用会话面，应答由聊天窗活卡回流）/
/// `Flow` = 额外经 `AskPort` 广播编排状态（change 会话面，停等态与行内卡据此
/// 驱动）。serde camelCase 线值 `"generic"` / `"flow"`。**不派生
/// `specta::Type`**——引擎侧会话词汇不出线 IPC；不加 `Default`（避免 ask 位被
/// 误缺省成「挂载」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AskMode {
    /// 只阻塞等应答，零编排广播
    Generic,
    /// 额外经 `AskPort` 广播「已开始 / 已解除」
    Flow,
}

/// 会话级写入禁区规则（相位锁的会话来源载体）。
///
/// 纯数据：`glob` 由装配层归一（相对形态带 `**/` 前缀、绝对形态原样），`reason` 可
/// 携 `%s` / `%t` 占位符（拒绝串模板由装配层取单点文案）。**不派生
/// `specta::Type`**——引擎侧会话词汇不出线 IPC。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionProtectRule {
    /// 保护 glob（装配层已归一；会话规则位次在内置之后、用户之前）
    pub glob: String,
    /// 拒绝串模板（携 `%s` / `%t`；替换由 protect 判定面完成）
    pub reason: String,
}

/// 会话级注入六位：`preamble`（会话系统提示词快照正文）/ `tools`（本轮下发的工具**名字
/// 清单**，`None` = infra 内建七件）/ `finish`（收口档位，`None` = 本步无收口
/// 工具）/ `ask`（ask 装配档位，`None` = 显式禁用）/ `protect`（会话级写入禁区
/// 规则，`None` = 不追加）/ `before_done`（收口前钩子档位，`None` = 不装配）。
/// 工具定义与准入档唯一真源在 infra 挂载清单——core 只承载名字与档位词汇，非法名
/// 在装配层（compose）`Err`。serde additive：旧线 JSON 缺字段读出 `None`。
///
/// `ask = None` 是**显式禁用**（该会话拿不到 ask 工具），非「未实现」——装配层
/// MUST 逐臂显式置位（`SessionInjections::default()` 的 `ask = None` 是
/// fail-closed 形态，MUST NOT 用作兜底装配）。
///
/// `protect = None` = 不追加会话规则；glob 由装配层从 `foundation::layout` 派生，
/// core 不解释路径语义。本类型无 `specta::Type` ⇒ 不进 TS bindings。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionInjections {
    /// 会话系统提示词快照正文（None = 本会话不注入 System 消息）；合成、拍存与
    /// 读回归 infra 装配层（内核组合根），core 只作不透明承载
    pub preamble: Option<String>,
    /// 本轮下发的工具名字清单（None = infra 内建七件；Some = 按挂载清单序过滤）
    pub tools: Option<Vec<String>>,
    /// 收口档位（None = 本步无收口工具）
    #[serde(default)]
    pub finish: Option<FinishSpec>,
    /// ask 装配档位（None = 显式禁用：该会话拿不到 ask 工具；Some = 按档挂载）
    #[serde(default)]
    pub ask: Option<AskMode>,
    /// 会话级写入禁区规则（None = 不追加；Some = 插在内置之后、用户之前）
    #[serde(default)]
    pub protect: Option<Vec<SessionProtectRule>>,
    /// 收口前钩子档位（None = 不装配；具体行为归 infra，core 只承载词汇）
    #[serde(default)]
    pub before_done: Option<BeforeDoneSpec>,
}

/// 收口前钩子档位词汇（与 [`FinishSpec`] 同型：core 只承载词汇，行为归 infra；
/// serde camelCase 线值，**不派生 `specta::Type`**——引擎侧会话词汇不出线 IPC）。
/// 由装配层按会话来源置位，MUST NOT 由引擎侧从 `preamble` / 工具名等旁证推断。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BeforeDoneSpec {
    /// 架构域收口自检（`source = "archi"` 会话）
    ArchiPreclose,
}

/// 模型等级（轮级选型档位）：引擎侧按档取 provider 双档模型（High = 高能力
/// 档，Low = 轻量档）；档位语义归编排 / 相位表解释，本 crate 只承载词汇。
/// 缺省 High——additive 演进旧 JSON 反序列化与既有单模型行为对齐。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelLevel {
    #[default]
    High,
    Low,
}

/// 轮级上下文：workspace root + permission-mode + 模型等级。serde 不加
/// `deny_unknown_fields`（未知字段忽略）——additive 演进不破线格式。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCtx {
    /// 工作目录（隐含当前 workspace root，无用户输入）
    pub workspace_root: PathBuf,
    /// permission-mode 档位
    pub permission_mode: AgentPermissionMode,
    /// 模型等级（缺省 High，旧形态 JSON 反序列化承接）
    #[serde(default)]
    pub model_level: ModelLevel,
}

/// 会话引用（协议寻址单位）：`New` 建立新会话；`Continue { id }` 以既有会话
/// 续发新一轮。`--continue` 类隐式续会话不进参数面。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionRef {
    /// 新建会话
    New,
    /// 以既有会话续发
    Continue { id: String },
}

/// 会话建立参数（协议唯一入口的入参）：注入面 + 上下文 + 会话引用 + core 铸
/// 会话 id + 引擎侧先行句柄（Continue 时由编排侧自会话记录提取回供；New 恒
/// None）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionOpen {
    /// 会话级注入（injections/轮分离不变量的会话级半边）
    pub injections: SessionInjections,
    /// 轮级上下文
    pub ctx: SessionCtx,
    /// 会话引用
    pub session: SessionRef,
    /// core 铸的会话 id（ask 注册表登记键；引擎侧另持自己的 `sdk-…` 标识，两者
    /// 不同义，MUST NOT 互换）
    pub session_id: String,
    /// 引擎侧先行句柄（引擎自译为传输层形态；None 即全新会话）
    pub prior_handle: Option<String>,
}

/// 轮级驱动词汇：一次提问。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnQuestion {
    /// 提示词（必填，空串交由上层参数面禁用）
    pub prompt: String,
}

#[derive(Debug)]
pub struct AgentSession {
    /// 观察回流：引擎产未盖戳事件种类，seq / 时间戳由内核统一盖戳
    pub observations: tokio::sync::mpsc::Receiver<AgentEventKind>,
    /// 轮驱动：单问送达（一轮一命——引擎泵服务恰此一问后返回，观测通道随
    /// 之关闭）
    pub questions: tokio::sync::mpsc::Sender<TurnQuestion>,
    /// 运行句柄（逻辑终止信号，kill 机制归租户实现）
    pub handle: RunHandle,
    /// 用户 → turn 的单向注入（补充说明 / steer）：发送端交内核登记，接收入端
    /// 由引擎侧建通道时交给泵并随本轮 loop 生命周期存亡（一轮一命不破）。
    pub steers: tokio::sync::mpsc::UnboundedSender<crate::steer::SteerMessage>,
}

#[derive(Debug, Clone, Default)]
pub struct RunHandle {
    /// 终止请求标志（置位后不可清除；首个收敛生效语义的信号半边）
    stop_requested: Arc<AtomicBool>,
    /// 软停止标志：置位后本轮在当前步（一次模型响应 + 其工具调用）收口后
    /// 以 stopped 收敛，不打断在途请求、不继续下一步
    soft_stop_requested: Arc<AtomicBool>,
    /// 等待方唤醒原语：`request_stop` 置位后唤醒所有在途等待
    notify: Arc<Notify>,
}

impl RunHandle {
    /// 置位终止请求并唤醒等待方（幂等：重复置位无副作用、不重复 panic）。
    pub fn request_stop(&self) {
        self.stop_requested.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    /// 置位软停止请求（幂等）：当前步收口后停止，不打断在途请求。
    pub fn request_soft_stop(&self) {
        self.soft_stop_requested.store(true, Ordering::SeqCst);
    }

    /// 同步观测软停止请求（loop 步边界判定：当前步收口后以 stopped 收敛）。
    pub fn soft_stop_requested(&self) -> bool {
        self.soft_stop_requested.load(Ordering::SeqCst)
    }

    /// 同步观测终止请求（编排侧 EOF 收敛判定：状态机未收敛但信号已置位
    /// → 显式收敛 stopped）。
    pub fn stop_requested(&self) -> bool {
        self.stop_requested.load(Ordering::SeqCst)
    }

    /// 异步等待终止请求（租户泵 select 半边）：已置位立即返回；未置位挂起
    /// 至 `request_stop` 唤醒。置位与注册等待之间的竞态经「先注册、再复查」
    /// 关闭（enable 先于复查，复查先于挂起）。
    pub async fn wait_requested(&self) {
        if self.stop_requested() {
            return;
        }
        let mut notified = std::pin::pin!(self.notify.notified());
        notified.as_mut().enable();
        if self.stop_requested() {
            return;
        }
        notified.await;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentStartError {
    /// CLI 不可发现
    CliMissing(String),
    /// 启动进程失败
    SpawnFailed(String),
    /// 启动所需配置缺失或非法（认证凭据未配 / 模型标识缺失 / 引用的会话
    /// 不存在或不属产出方等；消息区分成因）。中性命名：契约面不解释配置
    /// 从何而来，也不出现任何引擎字样。
    ConfigMissing(String),
}

impl fmt::Display for AgentStartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CliMissing(msg) => write!(f, "CLI 未找到: {msg}"),
            Self::SpawnFailed(msg) => write!(f, "启动失败: {msg}"),
            Self::ConfigMissing(msg) => write!(f, "配置缺失: {msg}"),
        }
    }
}

pub trait AgentRunner: Send + Sync {
    fn open_session(&self, open: SessionOpen) -> Result<AgentSession, AgentStartError>;
}
