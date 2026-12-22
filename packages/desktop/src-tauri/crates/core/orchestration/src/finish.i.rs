// 生成于 archi-api 0.1.0 · common.json@sha256:ca3d163bab05 —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub(crate) use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};

/// 收口载荷（`SystemNotice{finish_step}.payload` 的线形态）：外部 tag，线值为 `{"evaluator": {...}}` / `{"decision": {...}}`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum FinishPayload {
    /// evaluator 步：逐项 checklist（verdict 由 checklist 推导）
    Evaluator,
    /// 决策步：两动作封闭集之一
    Decision,
}

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type Description = fn(serde_json::Value) -> String;
pub type Parameters = fn(serde_json::Value, &str) -> serde_json::Value;
pub type Validate = fn(serde_json::Value, serde_json::Value, &str) -> serde_json::Value;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: Description = super::finish::description;
const _: Parameters = super::finish::parameters;
const _: Validate = super::finish::validate;
