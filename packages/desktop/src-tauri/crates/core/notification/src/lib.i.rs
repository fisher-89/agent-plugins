// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Notification 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/notification/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 一条通知（出线 DTO 亦是它：通道投递与命令返回同型）。载荷全量出线、MUST NOT 降位为 kind-only 信号——通知是内容本身，与「状态已变、请重查」的失效信号语义不同。不含读状态：读属收件箱记录面，投递面是「不可变的一条内容」。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Notification {
    /// 稳定标识：事件为幂等串（同主键重投即更新同一行），反馈为前端铸造的 UUID。
    pub(crate) id: String,
    /// 用途二值（事件 / 反馈）：过滤与未读口径靠本字段单点判定，消费方 MUST NOT 另立过滤分支。
    pub(crate) kind: NotificationKind,
    /// 呈现级别四档。
    pub(crate) level: NotificationLevel,
    /// 主文案（事件文案的字面唯一真相在编排侧的投影函数，本字段只承载已投影的结果）。
    pub(crate) message: String,
    /// 副文案（前端呈现为 sonner 的 `description`）；无则 null。
    pub(crate) body: Option<String>,
    /// 工作区归属字符串（记录自带归属，MUST NOT 依赖跨库 join）；反馈轨恒 null。
    pub(crate) root: Option<String>,
    /// 触发源引用（事件为 change id）；反馈轨恒 null。
    pub(crate) source_ref: Option<String>,
    /// 产生时刻（UTC unix 毫秒）。
    pub(crate) created_at: i64,
}

pub trait NotificationProtocol {
    fn feedback(input: NotificationFeedbackInput, created_at: i64) -> Notification;
}

/// 呈现级别的四档（camelCase 线格式）：逐档对位前端 sonner 的四档呈现。变体序冻结——对位关系是线面契约，重排即呈现档位错位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum NotificationLevel {
    /// 信息档（对位 sonner 的裸 `toast(...)`；前端不为它弹第二遍）
    Info,
    /// 成功档（对位 `toast.success`）
    Success,
    /// 警告档（对位 `toast.warning`）
    Warning,
    /// 错误档（对位 `toast.error`）
    Error,
}

/// 通知的两种用途（camelCase 线格式）：后端事件与前端动作反馈是同一模型的两用途，MUST NOT 拆两张表——过滤与未读口径靠本字段单点。变体序冻结：落库行以 serde 编码承载本枚举，重排即旧行解码错位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum NotificationKind {
    /// 后端事件（流程停等 / 终态）：进收件箱列表、计入未读、经通道实时增量
    Event,
    /// 前端动作反馈：只落库，不进列表、不计未读、不广播（本窗口的交互反馈）
    Feedback,
}

/// 收件箱分页信封：本页条目 + 全量计数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationPage {
    /// 本页条目（倒序，页界自洽）。
    pub items: Vec<Notification>,
    /// 事件类记录的全量计数（非本页长度；分页边界与行集同一读快照）。
    pub total: u32,
}

/// 前端反馈轨的落库入参：id 由前端铸造，服务端补 kind / root / sourceRef / createdAt（反馈构造器是唯一收口点），故本类型只带四个字段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationFeedbackInput {
    /// 前端铸造的唯一标识（反馈天生唯一，无 dedupe 需求）。
    pub id: String,
    /// 呈现级别四档。
    pub level: NotificationLevel,
    /// 主文案。
    pub message: String,
    /// 副文案；无则 null。
    pub body: Option<String>,
}

/// 扇出点：按装配顺序遍历 sinks 各投递一次。 顺序即装配顺序（壳侧固定「先落库 sink、后 in-app sink」——行在呈现之前 落库）。**不** `catch_unwind`：panic 是实现缺陷而非「失败」，本仓既有 sink 纪律是回调 panic 不被吞掉；「一 sink 失败不影响其他」的落地形态是 sink 内部 把自身的 `Err` 降级为一行留痕。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Hub;

/// 投递缝：同步、无返回值、非 `async`、无 `Result`——重试 / 退避 / 批量 / 排队 全部归实现内部，core 侧不 await。失败 MUST NOT 上抛（旁路不变量）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Sink;

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {}

impl Ops for () {}
