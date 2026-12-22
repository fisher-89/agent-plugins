// 生成于 archi-api 0.1.0 · common.json@sha256:ca3d163bab05 —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type AskDescription = crate::ask::Description;
pub type AskParameters = crate::ask::Parameters;
pub type AskValidate = crate::ask::Validate;
pub type FinishDescription = crate::finish::Description;
pub type FinishParameters = crate::finish::Parameters;
pub type FinishValidate = crate::finish::Validate;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: AskDescription = super::ask_description;
const _: AskParameters = super::ask_parameters;
const _: AskValidate = super::ask_validate;
const _: FinishDescription = super::finish_description;
const _: FinishParameters = super::finish_parameters;
const _: FinishValidate = super::finish_validate;
