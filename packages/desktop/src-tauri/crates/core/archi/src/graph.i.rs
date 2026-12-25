// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi.Graph 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/graph.rs 写 `#[path = "graph.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use crate::model::api_gen::Relation;
use serde::{Deserialize, Serialize};

/// 内存架构图（唯一构建点产物；非 `Clone`——单点持有语义）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelGraph;

/// 1-hop 邻域三项（出边 / 入边 / 直接子元素）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct Neighborhood {
    /// 出边（按 `(from, to)` 字典序）
    pub depends_on: Vec<Relation>,
    /// 入边（按 `(from, to)` 字典序）
    pub depended_by: Vec<Relation>,
    /// 直接子元素 FQN（字典序）
    pub children: Vec<String>,
}

/// 汇总组的贡献叶子边（crate 内图面类型，模型 `(from, to)` 序）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RollupEdge {
    /// 实际起点元素 FQN（子树内）
    pub from: String,
    /// 实际终点元素 FQN（子树内）
    pub to: String,
}

/// 整棵子树口径的邻居汇总组：子树与一个外部对端之间的全部叶子边（`apis` / `types` 并集去重字典序；`edges` 列贡献叶子边）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RollupGroup {
    /// 对端元素 FQN（出向 = `to`、入向 = `from`）
    pub target: String,
    /// 贡献子边拼接说明：每条子边一行 `[<实际from> -> <实际to>]\n <desc>\n`（按模型 `(from, to)` 序；`desc` 缺省时头行仍在、正文行缺）
    pub description: String,
    /// 组内 `apis` 并集（去重 + 字典序）
    pub apis: Vec<String>,
    /// 组内 `types` 并集（去重 + 字典序）
    pub types: Vec<String>,
    /// 贡献叶子边（模型 `(from, to)` 序）
    pub edges: Vec<RollupEdge>,
}

/// 出 / 入向两组汇总组（组序按 `target` 字典序；crate 内图面类型）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubtreeRollup {
    /// 出向汇总组（T 内指向 T 外按 `to` 归组）
    pub outgoing: Vec<RollupGroup>,
    /// 入向汇总组（T 外指向 T 内按 `from` 归组）
    pub incoming: Vec<RollupGroup>,
}

/// 整棵子树切片（crate 内借用视图 `SubtreeSlice<'a>`）：T（`tree`）、T ∪ 跨界端点（`members`）与触及 T 的三桶叶子边。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubtreeSlice {
    /// 子树 T 的 FQN（字典序）
    pub tree: Vec<String>,
    /// 切片成员（T ∪ 跨界端点；FQN 字典序）
    pub members: Vec<String>,
    /// 两端皆在 T 内的叶子边（`(from, to)` 字典序）
    pub internal: Vec<Relation>,
    /// T 外 → T 内的叶子边（`(from, to)` 字典序）
    pub incoming: Vec<Relation>,
    /// T 内 → T 外的叶子边（`(from, to)` 字典序）
    pub outgoing: Vec<Relation>,
}

#[allow(dead_code, async_fn_in_trait)]
trait Ops {}

impl Ops for () {}
