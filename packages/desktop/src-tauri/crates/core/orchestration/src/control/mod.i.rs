// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Orchestration.Control 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/orchestration/src/control/mod.rs 写 `#[path = "mod.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// run 控制注册表：命令层读写、walker 持 [`RunGuard`] 写。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeFlowControl;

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

/// walker 持有的单 run 控制柄：emit / 当前会话槽 / 停等 / 取消观测。终态 收口在 walker 主入口单点 [`RunGuard::finish`]（消费 self——终态出口唯一）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunGuard;

/// 事件轨出口缝：core 只认 trait，实现驻壳层（壳把它转发到通知扇出点）。 **旁路语义**：三个方法都无返回值、非 `async`——投递失败由实现自降级（一行 留痕），MUST NOT 上抛、MUST NOT 让随后的 `control.publish` 或命令返回值受 影响；实现 MUST NOT 在本 trait 内为失败再发一条通知（递归禁止）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunNotifier;

/// `'static` 步状态发射器：`(root, change_id)` 复合键 + 注册表 `Arc`，唯一构造面 是 [`RunGuard::emitter`]。 `'static` 约束是硬性的——上抛回调跨 port 边界（`ToolStepRequest.on_output_ref`）， 不能借用 `&RunGuard`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StepEmitter;

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 步状态行 emit：节点累积 + Notice 广播（同稳定身份键的后续 emit 就地合并）；步级时间铸造收本单点——running emit 铸 `(now, None)`、终态 emit 铸 `(now, Some(now))`，started 同刻值是否被采信由合并侧裁定。
    fn emit_node(guard: RunGuard, phase: &str, attempt: i64, step: ChangeStepKind, instance_no: i64, settle: serde_json::Value) -> serde_json::Value;

    /// 当前 UTC unix 毫秒（时钟早于 epoch 取 0，不 panic）——run 收口时刻铸造点；corpus 确定性由测试注入定值承载，本时钟只在生产路径消费。
    fn now_millis() -> i64;
}

impl Ops for () {
    fn emit_node(guard: RunGuard, phase: &str, attempt: i64, step: ChangeStepKind, instance_no: i64, settle: serde_json::Value) -> serde_json::Value {
        super::control::emit_node(guard, phase, attempt, step, instance_no, settle)
    }

    fn now_millis() -> i64 {
        super::control::now_millis()
    }
}
