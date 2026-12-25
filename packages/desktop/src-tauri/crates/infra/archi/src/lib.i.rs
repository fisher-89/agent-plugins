// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Infra.ArchiRuntime 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/infra/archi/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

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

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 时间戳 → 报告文件名主干：只保留 ASCII 数字与 `T` / `Z`（`2026-10-20T08:31:12Z` → `20261020T083112Z`；冒号在 Windows 文件名上非法）。空输入退化为 `report`——调用方 MUST NOT 为「空时间戳」另设分支。
    fn file_stem(timestamp: &str) -> String;
}

impl Ops for () {
    fn file_stem(timestamp: &str) -> String {
        super::LocalArchiCheck::file_stem(timestamp)
    }
}
