// 生成于 archi-api 0.1.0 · common.json@sha256:ca3d163bab05 —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub(crate) use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type FinalAssistantText = fn(&[serde_json::Value]) -> Option<String>;
pub type FailureReason = fn(&[serde_json::Value]) -> Option<String>;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: FinalAssistantText = super::transcript::final_assistant_text;
const _: FailureReason = super::transcript::failure_reason;
