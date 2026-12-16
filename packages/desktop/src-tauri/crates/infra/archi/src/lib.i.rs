// 生成于 archi-api 0.1.0 · common.json@sha256:1f8f0ec14abb —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

/// 门禁判定的执行体：把判定域的结论落成审计报告，再派生门禁通过与否。不持状态——可自由构造、跨线程共享，也可直接装箱成端口给相位走线。判定、归属与定级都不在这里：本类型只做执行面，改判据请改判定域。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalArchiCheck;

/// 契约生成 runner 的载体（写盘动作的执行体；零字段名义类型，`LocalArchiCheck` 同形制）。实现只用既有单点，本类型不持任何状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalArtifactGenerate;

impl LocalArchiCheck {
    /// 构造器（自动产出；契约 MUST NOT 声明构造器）
    pub fn new() -> Self {
        Self
    }
}

impl LocalArtifactGenerate {
    /// 构造器（自动产出；契约 MUST NOT 声明构造器）
    pub fn new() -> Self {
        Self
    }
}

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type FileStem = fn(&str) -> String;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: FileStem = super::LocalArchiCheck::file_stem;
const _: fn() -> super::LocalArchiCheck = super::LocalArchiCheck::new;
const _: fn() -> super::LocalArtifactGenerate = super::LocalArtifactGenerate::new;
