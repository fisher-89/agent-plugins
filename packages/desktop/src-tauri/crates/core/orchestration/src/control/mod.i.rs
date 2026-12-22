// 生成于 archi-api 0.1.0 · common.json@sha256:ca3d163bab05 —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub(crate) use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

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

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type EmitNode = fn(RunGuard, &str, i64, ChangeStepKind, i64, serde_json::Value) -> serde_json::Value;
pub type NowMillis = fn() -> i64;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: EmitNode = super::control::emit_node;
const _: NowMillis = super::control::now_millis;
