// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

/// 包根留白：拆分后各面（Model / Parse / Graph / Dto / …）各持自己的协议文件，类型与
/// op 归子元素；包根对外只余 `check as api_check` 一个别名再导出（其入参带借用视图，
/// 按 Archi.md「契约面」边界不进契约 op，函数面本就不入 `apiUndeclared`）。
// 包根的一跳再导出（协议 reexport）：`GeneratedFile` 在 crate 根出线、由
// `Backend.Infra.ArchiRuntime` 经根名引用（扫描面记的是根元素）——名字落在根协议，
// 定义仍在 `Backend.Core.Archi.Api` 的协议里。
#[allow(unused_imports)]
pub use crate::api::api_gen::GeneratedFile;

#[allow(dead_code, async_fn_in_trait)]
trait Ops {}

impl Ops for () {}
