// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi.Trace 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/trace.rs 写 `#[path = "trace.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 多跳邻域查询的入参。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExpandRequest {
    /// 起点元素 FQN（缺席即错误，不返回空子图）。
    pub element: String,
    /// 遍历方向。
    pub direction: TraceDirection,
    /// 跳数上限（1..3）。
    pub depth: i64,
}

/// 最短依赖链查询的入参。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PathRequest {
    /// 起点元素 FQN。
    pub from: String,
    /// 终点元素 FQN。
    pub to: String,
    /// 链的方向（只收 `in` / `out`）。
    pub direction: TraceDirection,
}

/// 子树聚合查询的入参：层级容器的直接出入边常为零，聚合读数是它唯一能回答影响面的形态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubtreeRequest {
    /// 子树根元素 FQN。
    pub element: String,
}

/// 元素对边事实查询的入参：未声明的元素对同样可查（声明缺席是事实，不是错误）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EdgeRequest {
    /// 起点元素 FQN。
    pub from: String,
    /// 终点元素 FQN。
    pub to: String,
}

/// 拓扑节点：已带 `kind` / `summary` / `path`，调用方不必为邻居再调详情。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TraceNode {
    /// 元素 FQN。
    pub fqn: String,
    /// 元素种类线格式词（`package` / `module` / `composite`）。
    pub kind: String,
    /// 一行摘要；未声明为 `null`。
    pub summary: Option<String>,
    /// 覆盖范围（模型原文序）。
    pub path: Vec<String>,
    /// 距起点的跳数（起点为 0）。
    pub distance: i64,
}

/// 拓扑边：带模型声明的 `apis` / `types` 两份名字清单，与边事实面的两桶同源。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TopologyEdge {
    /// 起点元素 FQN。
    pub from: String,
    /// 终点元素 FQN。
    pub to: String,
    /// 关系说明；模型未写为 `null`。
    pub description: Option<String>,
    /// 依赖 API 名清单（模型原文序）。
    pub apis: Vec<String>,
    /// 依赖类型 / 定义名清单（模型原文序）。
    pub types: Vec<String>,
}

/// 收敛点：达到跳数上限仍有未展开边的节点，连同出入度数——调用方据此判「要不要再深一跳」。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FrontierNode {
    /// 元素 FQN。
    pub fqn: String,
    /// 出边数。
    pub out: i64,
    /// 入边数。
    pub r#in: i64,
}

/// 计数位：与三个数组长度对拍；被截断时仍是真值。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TraceCounts {
    /// 节点数。
    pub nodes: i64,
    /// 边数。
    pub edges: i64,
    /// 收敛点数。
    pub frontier: i64,
}

/// 多跳邻域报告：节点按 BFS 层序、同层按 FQN 序，边按端点序——同输入逐字节相同。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExpandReport {
    /// 起点元素 FQN。
    pub root: String,
    /// 实际遍历方向线格式词（`in` / `out` / `both`）。
    pub direction: String,
    /// 本次使用的跳数上限。
    pub depth: i64,
    /// 到达的节点（超上限截断）。
    pub nodes: Vec<TraceNode>,
    /// 两端都在 `nodes` 内的边。
    pub edges: Vec<TopologyEdge>,
    /// 收敛点。
    pub frontier: Vec<FrontierNode>,
    /// 计数位（真值）。
    pub counts: TraceCounts,
    /// 是否因节点 / 边上限被截断。
    pub truncated: bool,
}

/// 最短依赖链报告：找不到链回 `found = false`（缺席是事实，不是错误），多解只取一条确定性链、不承诺唯一。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PathReport {
    /// 起点元素 FQN。
    pub from: String,
    /// 终点元素 FQN。
    pub to: String,
    /// 链的方向线格式词（`in` / `out`）。
    pub direction: String,
    /// 是否找到链。
    pub found: bool,
    /// 链上节点（起点在前；未找到为空数组）。
    pub nodes: Vec<TraceNode>,
    /// 链上边（未找到为空数组）。
    pub edges: Vec<TopologyEdge>,
    /// 计数位（`frontier` 恒 0）。
    pub counts: TraceCounts,
}

/// 子树三类边清单（每类受上限约束；真值见 `SubtreeCounts`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubtreeEdges {
    /// 子树内部边（两端都在子树内）。
    pub internal: Vec<TopologyEdge>,
    /// 入向边（子树外 → 子树内）。
    pub incoming: Vec<TopologyEdge>,
    /// 出向边（子树内 → 子树外）。
    pub outgoing: Vec<TopologyEdge>,
}

/// 子树三类边计数：不受清单上限影响，故它是唯一可用于「影响面多大」的读数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubtreeCounts {
    /// 子树内部边数。
    pub internal: i64,
    /// 入向边数。
    pub incoming: i64,
    /// 出向边数。
    pub outgoing: i64,
}

/// 子树聚合报告：节点是自身加全部后代（严格 FQN 前缀、FQN 序）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SubtreeReport {
    /// 子树根元素 FQN。
    pub element: String,
    /// 子树节点（含根，超上限截断）。
    pub nodes: Vec<TraceNode>,
    /// 三类边清单。
    pub edges: SubtreeEdges,
    /// 三类边计数（真值）。
    pub counts: SubtreeCounts,
    /// 是否因节点 / 边上限被截断。
    pub truncated: bool,
}

/// 元素对边事实报告：声明可空、两桶求差、命中点与取样面大小一并给出。`scannedFiles = 0` 是有效信号——该元素自身没有源文件，事实藏在子元素里。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EdgeReport {
    /// 起点元素 FQN。
    pub from: String,
    /// 终点元素 FQN。
    pub to: String,
    /// 模型声明；未声明为 `null`（未声明不是错误）。
    pub declared: Option<crate::relation::api_gen::PairDeclared>,
    /// 代码实际用到的名字（并集，去重）。
    pub used: Vec<String>,
    /// 用了但没声明的名字（严格种类桶的并集）。
    pub used_not_declared: Vec<String>,
    /// 声明了但没用到的名字（严格种类桶的并集）。
    pub declared_not_used: Vec<String>,
    /// 元素对里存在名字不可枚举的 import（glob / namespace / `export *`）：为真时 `declaredNotUsed` 不可判——判定面对该元素对抑制 `declared ∖ used` 并产 `globImport`。
    pub name_blind: bool,
    /// 命中点（文件 + 行 + import 原文）。
    pub occurrences: Vec<TraceOccurrence>,
    /// 本次取样面大小（起点元素拥有的源文件数）。
    pub scanned_files: i64,
}

/// 一条命中点：回答「这个依赖写在哪个文件的哪一行」。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TraceOccurrence {
    /// 命中文件（repo 相对 POSIX）。
    pub file: String,
    /// 命中行（1 起始；`0` = 位置未知）。
    pub line: i64,
    /// import 声明原文 specifier；无 import 形态时为 `null`。
    pub specifier: Option<String>,
    /// 是否 type-only 导入（只标注，可用于判豁免）。
    pub type_only: bool,
}

/// 拓扑遍历方向（三值封闭）：`in` 是「谁依赖我」，`out` 是「我依赖谁」，`both` 两者并集；`trace_path` 只收 `in` / `out`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum TraceDirection {
    /// 入向：沿入边回溯（谁依赖我）。
    In,
    /// 出向：沿出边展开（我依赖谁）。
    Out,
    /// 双向：入边与出边并集。
    Both,
}

#[allow(dead_code, async_fn_in_trait)]
trait Ops {
    /// 多跳邻域：给起点、方向与 1..3 跳，一次给出子图与收敛点，替代「逐个邻居调详情」与调用方自己 BFS。节点序是 BFS 层序、同层按 FQN 序，边按端点序——同输入逐字节相同（零跨调用缓存）。超节点 / 边上限即截断并以 `truncated` 留痕，计数位仍是真值。
    fn trace_expand(root: &str, request: ExpandRequest) -> Result<ExpandReport, String> {
        super::trace_expand(root, request)
    }

    /// 最短依赖链：回答「A 与 B 怎么连」。找不到链回一条 `found = false` 的报告而不是错误——缺席是事实；多解只取一条确定性链，不承诺唯一。起点或终点不存在才拒绝。
    fn trace_path(root: &str, request: PathRequest) -> Result<PathReport, String> {
        super::trace_path(root, request)
    }

    /// 子树聚合：把「这一层整体依赖谁、谁依赖它」按内部 / 入向 / 出向三类边一次算清。层级容器的直接出入边常为零，本操作是唯一能回答它影响面的形态——`counts` 是三类边真值，清单受上限约束。根元素不存在即拒绝。
    fn trace_subtree(root: &str, request: SubtreeRequest) -> Result<SubtreeReport, String> {
        super::trace_subtree(root, request)
    }

    /// 元素对边事实的拓扑投影：与 `edge_facts` 同一份对账，只是以元素对为入口、供「这条边真的存在吗」的问答使用。声明缺席回 `declared = null`（不是错误），起点元素不存在才拒绝。
    fn trace_edge(root: &str, request: EdgeRequest) -> Result<EdgeReport, String> {
        super::trace_edge(root, request)
    }
}

impl Ops for () {}
