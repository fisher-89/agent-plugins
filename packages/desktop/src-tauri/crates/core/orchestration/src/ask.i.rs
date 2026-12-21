// 生成于 archi-api 0.1.0 · common.json@sha256:1f8f0ec14abb —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub(crate) use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};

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

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type Description = fn() -> String;
pub type Parameters = fn() -> serde_json::Value;
pub type Validate = fn(serde_json::Value) -> serde_json::Value;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: Description = super::ask::description;
const _: Parameters = super::ask::parameters;
const _: Validate = super::ask::validate;
