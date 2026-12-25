// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi.Search 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/search.rs 写 `#[path = "search.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 检索结果（元素 FQN 清单 + 资产路径串）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct SearchOutcome {
    /// 命中元素 FQN（字典序）
    pub element_fqns: Vec<String>,
    /// 命中的资产路径（`path` 非空元素的在盘 `<叶段>.md` ∪ 在盘 `<叶段>.schema.json`， 路径字典序）
    pub doc: Vec<String>,
}

#[allow(dead_code, async_fn_in_trait)]
trait Ops {}

impl Ops for () {}
