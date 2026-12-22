// 生成于 archi-api 0.1.0 · common.json@sha256:ca3d163bab05 —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 坐标查询的入参：三组坐标至少给一组，三组全空由调用方与领域层各自拒（不产出空切片）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveInput {
    /// repo 相对 POSIX 源文件路径（入参序即出线序）。
    pub files: Vec<String>,
    /// repo 相对目录：按目录路径本身做前缀比较，不展开成源文件。
    pub dirs: Vec<String>,
    /// 元素 FQN（超上限即截断，`coverage.truncated` 留痕，不升格为错误）。
    pub elements: Vec<String>,
    /// 是否附带每个元素拥有的源文件清单（落 `ResolveElement.files`）。
    pub include_files: bool,
}

/// 一份坐标切片：模型规模、本次覆盖读数、逐文件归属、命中元素的三资产与缺口、资产落点、缺口六类、区域四类（键恒在场，空输入下各数组为空）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveReport {
    /// 模型规模事实。
    pub model: ResolveModel,
    /// 本次输入的覆盖读数。
    pub coverage: ResolveCoverage,
    /// 逐文件的归属事实（入参文件序；超上限截断）。
    pub matches: Vec<ResolveMatch>,
    /// 命中元素的结构与资产事实（FQN 序）。
    pub elements: Vec<ResolveElement>,
    /// 三份资产与模型声明的落点（按四类分组）。
    pub asset_files: ResolveAssetFiles,
    /// 缺口六类（事实数组）。
    pub gaps: ResolveGaps,
    /// 区域四类（仅 `dirs` 输入时非空）。
    pub region: ResolveRegion,
}

/// 模型规模事实：回答「这份切片出自多大的模型」，供调用方判断读数是否可信。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveModel {
    /// 元素总数。
    pub elements: i64,
    /// `path` 非空的元素数。
    pub with_path: i64,
    /// 关系总数。
    pub relations: i64,
}

/// 本次输入的覆盖读数：`files` 是输入真值，其余是按输入算出的分类计数；超上限只截断出线数组，计数位不受影响。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveCoverage {
    /// 输入文件数（真值，含被截断掉的部分）。
    pub files: i64,
    /// 有主的文件数。
    pub owned: i64,
    /// 无主的文件数。
    pub unowned: i64,
    /// 命中扫描排除面的文件数。
    pub excluded: i64,
    /// 出线元素数。
    pub elements: i64,
    /// 输入是否超上限而被截断（`matches` / `elements` / `region` 只含前若干条）。
    pub truncated: bool,
}

/// 单文件的归属事实：`element = null` 即无主（无主是事实，不是错误）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveMatch {
    /// 输入文件（repo 相对 POSIX）。
    pub file: String,
    /// 命中元素 FQN；无主为 `null`。
    pub element: Option<String>,
    /// 命中来源：`path`（`path` 前缀命中）/ `generated`（生成物恒等命中）；无主为 `null`。
    pub via: Option<String>,
    /// 命中的那条 `path` 条目原文；生成物恒等命中与无主为 `null`。
    pub matched: Option<String>,
    /// 文件是否在盘。
    pub exists: bool,
    /// 是否源码文件（`.rs` 与四种 TS/JS 扩展）。
    pub source: bool,
    /// 命中的扫描排除规则名；未命中为 `null`。
    pub excluded: Option<String>,
    /// 覆盖该文件的元素数（含归属者与包住它的祖先，按元素去重）。
    pub contains_elements: i64,
}

/// 单元素的结构与资产事实：调用方凭它判「这个模块的契约面齐不齐」，不必再逐项调详情。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveElement {
    /// 元素 FQN。
    pub fqn: String,
    /// 元素种类线格式词（`package` / `module` / `composite`）。
    pub kind: String,
    /// 一行摘要；未声明为 `null`。
    pub summary: Option<String>,
    /// 声明所在文件（repo 相对）。
    pub model_file: String,
    /// 声明所在行（1 起始）。
    pub model_line: i64,
    /// 覆盖范围（模型原文序；空数组是合法形态，缺 `path` 由 `gaps` 报）。
    pub path: Vec<String>,
    /// 入口三态。
    pub entry: ResolveEntry,
    /// 直接子元素 FQN（字典序）。
    pub children: Vec<String>,
    /// 后代元素数（严格 FQN 前缀，不含自身）。
    pub descendants: i64,
    /// 三份资产的在盘事实。
    pub assets: ResolveAssets,
    /// 该元素自身命中的缺口类别名（`path` / `entry` / `doc` / `schema` / `generated`；零缺口为空数组），与顶层 `ResolveGaps` 六数组同源同判据。
    pub gaps: Vec<String>,
    /// 邻居汇总组（整棵子树口径的入 / 出向汇总，每侧至多 MAX_NEIGHBORS 组）。
    pub neighbors: ResolveNeighbors,
    /// 该元素拥有的源文件（`includeFiles = false` 为 `null`；上限内字典序）。
    pub files: Option<Vec<String>>,
}

/// 入口三态的出线形态：`path` 有值是可用入口；`absence` 标合法缺席的两态；`problem` 标形态非法或不在盘。三字段互斥，最多一者非空。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveEntry {
    /// repo 相对 POSIX 入口路径；不可用或缺席为 `null`。
    pub path: Option<String>,
    /// 合法缺席的两态（`undeclared` 未声明 / `disabled` 明说无入口）；有值或不可用时为 `null`。
    pub absence: Option<String>,
    /// 不可用的人读成因；可用或合法缺席时为 `null`。
    pub problem: Option<String>,
}

/// 三份资产的在盘事实：`applicable = false`（`composite` 或无 `path`）时三段恒「无路径、不在盘」，调用方 MUST NOT 把它读成缺口。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveAssets {
    /// 该元素是否承载契约资产。
    pub applicable: bool,
    /// 模块文档。
    pub doc: ResolveAsset,
    /// 接口定义。
    pub schema: ResolveAsset,
    /// 生成物。
    pub generated: ResolveAsset,
}

/// 单份资产的派生路径与在盘事实：`path` 为 `null` 即这份资产对该元素无落点（不适用），与「有落点但不在盘」是两件事。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveAsset {
    /// 派生路径（repo 相对）；派生不出为 `null`。
    pub path: Option<String>,
    /// 是否在盘。
    pub present: bool,
}

/// 资产落点按四类分组：`model` 是模型声明文件（可多条），其余三份按元素派生。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveAssetFiles {
    /// 模型声明文件。
    pub model: Vec<ResolveAssetFile>,
    /// 模块文档落点。
    pub doc: Vec<ResolveAssetFile>,
    /// 接口定义落点。
    pub schema: Vec<ResolveAssetFile>,
    /// 生成物落点。
    pub generated: Vec<ResolveAssetFile>,
}

/// 单条资产落点。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveAssetFile {
    /// 归属元素 FQN（模型声明文件归空串）。
    pub element: String,
    /// repo 相对路径。
    pub path: String,
    /// 是否在盘。
    pub present: bool,
}

/// 缺口六类（事实数组，零政策位）：每类是该类的元素 FQN 或文件路径，空数组即该类无缺口。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveGaps {
    /// 无主的源码文件（`matches[].element = null` 的那一类）。
    pub unowned: Vec<String>,
    /// `package` / `module` 缺 `path` 的元素。
    pub paths: Vec<String>,
    /// `entry` 未声明 / 形态非法 / 不在盘的元素。
    pub entries: Vec<String>,
    /// 承载资产但模块文档不在盘的元素。
    pub docs: Vec<String>,
    /// `api = declared` 但接口定义不在盘的元素。
    pub schemas: Vec<String>,
    /// 入口可用而生成物不在盘的元素。
    pub generated: Vec<String>,
}

/// 邻居汇总组（整棵子树口径）：子树的全部叶子边按对端归组——出向组 = T 内指向 T 外按 `to` 归、入向组 = T 外指向 T 内按 `from` 归，组序按对端 FQN 字典序；组的 `description` 为贡献子边 `[<实际from> -> <实际to>]  <desc> ` 拼接串（`desc` 缺省头行仍在）；每侧超上限即截断并置 `truncated`。多跳影响面归拓扑面。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveNeighbors {
    /// 出向汇总组（我依赖谁；整棵子树口径）。
    pub depends_on: Vec<ResolveNeighbor>,
    /// 入向汇总组（谁依赖我；整棵子树口径）。
    pub depended_by: Vec<ResolveNeighbor>,
    /// 是否因每侧组数上限被截断。
    pub truncated: bool,
}

/// 邻居汇总组（出 / 入同形）：一个对端的全部贡献叶子边。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveNeighbor {
    /// 对端元素 FQN（出向 = `to`、入向 = `from`）。
    pub target: String,
    /// 贡献子边拼接说明：每条子边一行 `[<实际from> -> <实际to>]` 头行 + 正文行（模型 `(from, to)` 序）；`desc` 缺省时头行仍在、正文行可缺。
    pub description: Option<String>,
}

/// 区域四类：`equal` / `inside` / `partial` 是「路径落在查询目录内」的三个方向，`containing` 是「路径包住查询目录」的祖先方向——`containing` 与 `matches` 是两个键，祖先永不进 `matches`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveRegion {
    /// 归一后的查询目录（入参序）。
    pub query: Vec<String>,
    /// `path` 条目恰等于查询目录。
    pub equal: Vec<RegionEntry>,
    /// 查询目录覆盖该元素的 `path` 条目。
    pub inside: Vec<RegionEntry>,
    /// 元素的 `path` 条目部分在内、部分在外。
    pub partial: Vec<RegionPartial>,
    /// 该元素的 `path` 条目覆盖查询目录（祖先方向）。
    pub containing: Vec<RegionEntry>,
    /// 是否因每类上限被截断。
    pub truncated: bool,
}

/// 区域内的元素（`paths` 是命中的 `path` 条目原文，不是归一后的路径）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RegionEntry {
    /// 元素 FQN。
    pub fqn: String,
    /// 命中的 `path` 条目原文。
    pub paths: Vec<String>,
    /// 直接子元素数。
    pub children: i64,
}

/// 跨区域边界的元素：两份清单合计为该元素的全部 `path` 条目，故调用方据此判「这个元素横跨了两块目录」。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RegionPartial {
    /// 元素 FQN。
    pub fqn: String,
    /// 落在查询目录内的 `path` 条目。
    pub inside_paths: Vec<String>,
    /// 落在查询目录外的 `path` 条目。
    pub outside_paths: Vec<String>,
}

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
    pub declared: Option<PairDeclared>,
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

/// 元素对的事实面：声明（可空）+ 两桶求差 + 命中点 + 取样面大小。与边事实查询同一份对账，MUST NOT 另算一份。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PairFacts {
    /// 模型声明；未声明为 `null`。
    pub declared: Option<PairDeclared>,
    /// 代码实际用到的名字（并集，去重）。
    pub used: Vec<String>,
    /// 用了但没声明的名字（严格种类桶的并集）。
    pub used_not_declared: Vec<String>,
    /// 声明了但没用到的名字（严格种类桶的并集）。
    pub declared_not_used: Vec<String>,
    /// 元素对里存在名字不可枚举的 import（glob / namespace / `export *`）：为真时 `declaredNotUsed` 不可判——判定面对该元素对抑制 `declared ∖ used` 并产 `globImport`。
    pub name_blind: bool,
    /// 命中点。
    pub occurrences: Vec<TraceOccurrence>,
    /// 本次取样面大小（起点元素拥有的源文件数）。
    pub scanned_files: i64,
}

/// 一条关系的模型声明面：说明 + 两份名字清单 + 声明所在位置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PairDeclared {
    /// 关系说明；模型未写为 `null`。
    pub description: Option<String>,
    /// 依赖 API 名清单（模型原文序）。
    pub apis: Vec<String>,
    /// 依赖类型 / 定义名清单（模型原文序）。
    pub types: Vec<String>,
    /// 声明所在文件（repo 相对）。
    pub model_file: String,
    /// 声明所在行（`from` 键行，1 起始）。
    pub model_line: i64,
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

/// 架构漂移判据词表（十值封闭，线格式 camelCase）：它是漂移条目的唯一分类位，消费方 MUST NOT 另按文案或路径特征猜类别。新增变体必须同补全量常量（长度即红灯），新值一律置末——既有值的位置不因扩充而变。**`siblingOverlap` / `ancestorContainment` 是范围不变式**（可按 `ignore` 成对条目的 `checks` 按元素对屏蔽报告）：它们与归属面正交——归属仍按最长前缀裁决，`matched[]` / `unmatchedFiles[]` 零变化。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ArchiDriftKind {
    /// 代码存在跨元素 import 而模型未声明该关系
    UndeclaredDependency,
    /// 元素 `path` 指向不存在的目录 / 文件
    PathNotFound,
    /// `package` / `module` 未声明 `path`（不参与归属；容器空 `path` 是合法形态）
    NoPath,
    /// 关系写了 `apis` / `types` 而代码对该元素对用了两张清单之外的名字（符号级对偶）
    UndeclaredApi,
    /// 模型声明 `A -> B` 而代码无该 import（P3：三档——兑现 / 未激活 / 不可判）
    UnfulfilledDeclaration,
    /// 关系 `apis` / `types` 里的名字未在扫描事实里出现（P3 同族）
    UnusedDeclaration,
    /// 同级 `path` 范围互相包含（含相等；I5）
    SiblingOverlap,
    /// 子范围未严格落在最近持 `path` 祖先之内（I6）
    AncestorContainment,
    /// `api = declared` 而 `path` 为空：接口面不在判据射程、schema 在盘也从未被读取（恒 `warn`，不进 `passed`）
    ApiWithoutPath,
    /// 名字不可枚举的 import（Rust glob / TS namespace / `export *`）使关系粒度不可判（恒 `warn`，导引改写具名 import）
    GlobImport,
}

/// 架构域看护配置（两键封闭：`ignore` / `exclude`；文件缺失即空配置）。`ignore` 每条按两级锚点之一声明并按 `checks` 所列检查项屏蔽，`exclude` 是文件级排除 glob（追加于七条默认约定之后，不替换）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CheckConfig {
    /// 看护豁免条目（第 2 层忽略规则；每条只免 `checks` 列出的检查项）。
    pub ignore: Vec<IgnoreRule>,
    /// 文件级排除 glob（追加于七条默认约定之后，不替换）。
    pub exclude: Vec<String>,
}

/// 校验后的一条看护豁免：两级锚点恰一种形态（单元素 `element` 或成对 `from` + `to`，另一形态字段为 `null`——由 `load_config` 校验保证），`checks` 必填非空（21 值封闭词表，须与锚点 arity 匹配），`reason` 必填非空白。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct IgnoreRule {
    /// 单元素锚点：只认该元素（无 `to` 的检查）；成对条目为 `null`。
    pub element: Option<String>,
    /// 成对锚点：引入方 / 定级依据侧（`siblingOverlap` 取模型声明序左）；单元素条目为 `null`。
    pub from: Option<String>,
    /// 成对锚点：被引入方 / 目标侧（`ancestorContainment` 取最近持 `path` 祖先）；单元素条目为 `null`。
    pub to: Option<String>,
    /// 要免的检查项（21 值封闭词表，必填非空；重复项保留原序，成员判定按存在性）。
    pub checks: Vec<String>,
    /// 豁免理由（必填非空白——「为什么这条豁免是对的」必须可审计）。
    pub reason: String,
}

/// 被抑制的违例条目（豁免不等于不存在：保留锚点、检查项与理由）。锚点恰一种形态：单元素条目 `element` 有值、`from` / `to` 为 `null`；成对条目 `from` + `to` 有值、`element` 为 `null`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDriftSuppressedEntry {
    /// 被抑制的检查项（21 值词表的线格式词：`ArchiDriftKind` 十值 + `ArchiApiFindingKind` 十一值；开放值集字符串，词表文档化）。
    pub kind: String,
    /// 单元素锚点（`element` 条目；与 `from` / `to` 互斥）。
    pub element: Option<String>,
    /// 成对锚点：引入方 / 左侧。
    pub from: Option<String>,
    /// 成对锚点：被引入方 / 右侧。
    pub to: Option<String>,
    /// 豁免理由（必填非空白）。
    pub reason: String,
}

/// 一条继承边（`class extends` / `interface extends`；`ns.Base` 的 `ns` 进 `namespace`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Ancestor {
    /// 命名空间限定词（`extends ns.Base` 的 `ns`；裸名祖先为 `None`）
    pub namespace: Option<String>,
    /// 祖先类型名（路径末段）
    pub name: String,
}

/// 判据求值入参（全部借用；零 clone 大结构）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ApiCheckInput {
    /// 观察根
    pub root: String,
    /// 模型元素表（`path` 非空者参与判据）
    pub elements: Vec<ArchiElement>,
    /// 模型关系表（关系名字 / 类别判据的输入；空表 ⇒ 零条）
    pub relations: Vec<ArchiRelation>,
    /// 已装载的接口投影
    pub contracts: Vec<Contract>,
    /// FQN → 接口定义原文（`$defs` 只读这里，MUST NOT 并读文档正文）
    pub schemas: BTreeMap<String, serde_json::Value>,
    /// FQN → 代码符号集
    pub symbols: BTreeMap<String, Vec<ApiSymbol>>,
    /// FQN → 派生 `<叶段>.md` 是否在盘（check 侧唯一读取面：零读盘）
    pub doc_present: BTreeMap<String, bool>,
    /// 元素事实（档位的第二入参；`drift` 侧同批构建的唯一一份）
    pub facts: ElementFacts,
}

/// 接口面错误面（封闭四值）：接口定义是判定的输入资产，资产坏了应「检查不执行、不产出 半真报告」（[`crate::drift::check`] 把它映射进 `CheckError::Syntax` / `Config`， 新增 `Syntax` 变体承接输入文件语法错误）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ApiError {
    /// 读盘失败（接口定义文件存在但不可读 / 被目录占位）
    Io,
    /// 接口定义非法（身份 / 键空间 / 形态 / 导出一致 / `$ref` 前缀 / 顶层键 / 名字 / `$defs` 规则）
    Contract,
    /// 元素入参非法（FQN 不存在 / 无可用入口 / 语言不可判）或元素表不可得 （模型结构性错，见 [`elements_of`]——不新增第五变体）
    Element,
    /// 接口定义文件 JSON 语法错误（可定位行列；与语义非法的 `Contract` 可辨）
    Syntax,
}

/// 判据级档位（封闭二值，纯进程内枚举——零 serde / specta，不进 IPC）：`warn` 产出 提示、`error` 产出提示并阻断门禁。 **`off` 已退役**：判据面不再有「不产出条目」这一档——档位恒由判据语义类别 × 元素 事实派生（见 [`severity`] / [`drift_severity`]），两人配项为零。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ApiFindingSeverity {
    /// 产出提示（结构债 / 中间态 / 判不了的档位）
    Warn,
    /// 产出提示并进 `status = errors` 与 `passed = false`
    Error,
}

/// 生成载元（`schema` / `emit` / 索引三处**共用**的一份；MUST NOT 另立第二份）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ApiMeta {
    /// 生成器版本（头注释与索引说明段的工具标识）
    pub tool_version: String,
    /// 映射规则资产摘要（`sha256:<hex>`；渲染侧截前 12 位）
    pub common_digest: String,
    /// schema 方言常量（draft 2020-12）
    pub schema_uri: String,
    /// 跨语言映射规则表（键 = 协议名字，值 = 各语言单槽位；D54 ②）
    pub common: BTreeMap<String, CommonRule>,
}

/// 单参数（名字不参与签名比对，仅供 bootstrap 起草与人读）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ApiParam {
    /// 参数名
    pub name: String,
    /// 逻辑类型
    pub ty: ApiType,
    /// 可选（缺省值 / `Option` 语义）
    pub optional: bool,
}

/// 一次装载的只读快照（接口投影 / 接口原文 / 代码符号集 / 文档存在性）。 **无「缺接口清单」字段**：`api = declared` 而接口文件缺失在判据面上**零对象** （装载期即跳过该元素，MUST NOT 以别名预铺），故不需要、也 MUST NOT 存一份清单 ——同一事实的第二个来源必然漂移。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ApiSnapshot {
    /// 已通过校验的接口投影（FQN 字典序）
    pub contracts: Vec<Contract>,
    /// FQN → 接口定义原文（`$defs` / 判据 / 渲染的唯一读取面）
    pub schemas: BTreeMap<String, serde_json::Value>,
    /// FQN → 代码符号集（取数器产出，判据的「代码导出集」一侧）
    pub symbols: BTreeMap<String, Vec<ApiSymbol>>,
    /// FQN → 派生 `<叶段>.md` 是否在盘（与接口装载同批产出；`docMissing` 的唯一来源）
    pub doc_present: BTreeMap<String, bool>,
}

/// 接口承诺开关（封闭二值；缺省 `Declared`）。 语义：`declared` = 本模块承诺有公共接口面（缺省）、`none` = 显式声明本模块 无 API。它是元素的**属性**而非协议正文——签名 / 符号 / 接口定义 MUST NOT 出现在 模型里（接口权威在同目录的 `<叶段>.schema.json`，本枚举只是状态指针）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ApiStatus {
    /// 承诺有接口面（缺省）
    Declared,
    /// 显式声明本模块无 API
    None,
}

/// 一个候选代码符号（bootstrap 与判据共用的中间形态）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ApiSymbol {
    /// 符号名
    pub name: String,
    /// 归属类型名（方法 / 关联函数；自由函数为 `None`）
    pub owner: Option<String>,
    /// 声明形态
    pub kind: ApiSymbolKind,
    /// 导出类型轴（值 / 类型 / 两者；取数面按语言的 AST 判定）
    pub face: SymbolFace,
    /// 是否只经 type-only 导出路径到达（`export type`）：面已收窄为 `Type`，供 `apiUndeclared` 排除类型面收窄带来的噪声；任一值路径到达即为 `false`。
    pub type_only: bool,
    /// 参数清单（`Function` 才有）
    pub params: Vec<ApiParam>,
    /// 返回类型（`Function`）；类型别名（`kind = Type ∧ face = Type`）也复用本字段存别名 RHS——错误面已拆到 `throw`，本字段只答正常返回
    pub returns: ApiType,
    /// 错误通道（`Function` 才有意义；`x-constructor` 禁 `throw`）：失败面类型，与 `returns` 同值位；无错误面为 `null`
    pub throw: Option<ApiType>,
    /// 是否异步（`Function` 才有意义）
    pub is_async: bool,
    /// 定义所在行（1 起始）
    pub line: u32,
    /// 定义所在文件（repo 相对 POSIX） 语言无关同义「这个符号写在哪」：TS 取抽取面（[`ts::extract_surface`] / [`ts::extract_file`]）的 `file` 形参（闭包一跳之后它就是目标文件，不再是入口）； Rust 取贯穿 [`rust::extract_crate`] 模块树的**当前模块文件**（内联 `mod` 与父同文件）。 MUST NOT 填入口串——注记（[`crate::api::bootstrap`]）据此指向真实定义处，指错文件 比没有注记更坏。
    pub file: String,
    /// 可见性
    pub visibility: Visibility,
}

/// 代码符号形态（封闭四值；构造器不单独成值——用 `is_constructor(name)` 判）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ApiSymbolKind {
    /// 类型（`struct` / `interface` / `class` / `type`）
    Type,
    /// trait / 形状承诺
    Trait,
    /// 枚举
    Enum,
    /// 函数（自由函数或方法）
    Function,
}

/// 归一后的逻辑类型（`Unknown` 使归一仍可比对且显式留痕）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ApiType {
    /// `&str`
    Str,
    /// `String`（自有字符串）
    OwnedString,
    /// 整型
    Int,
    /// 浮点
    Float,
    /// 布尔
    Bool,
    /// `&[T]` / `Vec<T>` / `T[]`
    List,
    /// `BTreeMap<K, V>` / `Record<K, V>`
    Map,
    /// `Option<T>` / `T | null`
    Optional,
    /// 具名类型
    Named,
    /// 无法归类（原文保留）
    Unknown,
}

/// 生成物新鲜度的出线事实（`archi_api_check` 出参）。 三类差异合起来恰是「点生成会写什么」的完整清单；三列元素为 repo 相对 POSIX 串（经 `api::display` 单点产出，MUST NOT 在命令层或前端另归一）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiApiCheck {
    /// 生成载元（`api::meta()` 投影）
    pub meta: ArchiApiMeta,
    /// 内容不符（文件在盘但字节与渲染结果不同）
    pub mismatched: Vec<String>,
    /// 应删未删（盘上存在、命名符合生成物判据、不在应生成集）
    pub orphaned: Vec<String>,
    /// 应生成未生成（盘上缺失；应生成集为空 ⇒ 三列全空是正确读数）
    pub missing: Vec<String>,
}

/// 契约判据条目（`apiFindings[]` 的条目形状）。 `element` 对应既有条目的「引入方」语义、`target` 对应「被引入方」语义； `occurrences` 复用 [`ArchiDriftOccurrence`]（同元素对的多处命中聚在一条内，不按行 铺开）。`category` 是**开放值集字符串**（无 `ALL`，渲染层据此分组）：新增分类只改 打标处，不动枚举、不动 `ALL`、不动金样词汇对拍。 **档位不落线**：`tier` 是进程内派生态（构造期由 [`severity`] 一次算出），JSON 键集 因此与改动前逐字相同、`bindings` 面不多出字段。反序列化后该字段回落缺省 `warn` ——档位只在**组装态**有效，MUST NOT 从落盘报告重算结论（`passed()` 的调用点紧跟 `check()`，恒内存态）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiApiFinding {
    /// 判据种类
    pub kind: ArchiApiFindingKind,
    /// 报告分组（开放值集，**八值**：`entry` / `contract` / `signature` / `reexport` / `nesting` / `constructor` / `doc` / `schema`——`doc` / `schema` 各自单成员）
    pub category: String,
    /// 归属元素 FQN
    pub element: Option<String>,
    /// 涉及对象（缺定义的类型名 / 缺失的 op / 重复类型名等）
    pub target: Option<String>,
    /// 人读文案
    pub message: String,
    /// 命中点（同元素对聚合）
    pub occurrences: Vec<ArchiDriftOccurrence>,
    /// 判据档位（进程内派生态；`#[serde(skip)]` 同时管住线面与 specta 类型图）
    pub tier: ApiFindingSeverity,
}

/// 接口判据种类（封闭十一值；线格式 camelCase）。 **本变更两处词汇变化**：`apiSignatureMismatch` 退役（签名归编译器——class 走生成 trait 的 `E0046` / `E0053`，function 走签名见证的 `E0308`；脚本不做归一化比较）； 新增 `apiRelationMismatch`（关系 `apis` / `types` 的名字必须是目标元素的公共导出， class 只许进 `apis`）。总数仍十一值。 **与 [`ArchiDriftKind`] 分立**（不并入的两套封闭词汇）：① 事实源不同—— `ArchiDriftKind` 是「模型 relation 图 vs 代码」，本枚举是「契约文件 vs 代码」； ② 扩展节奏不同——契约判据按迁移进度逐个打开，混装要动既有语料金样与全部 `match` 臂。档位两者共通：都走 [`tier`] 一处规则。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ArchiApiFindingKind {
    /// 元素根路径下既无生成物也无实现入口（结构前提失效）
    ApiEntryMissing,
    /// 有约定无兑现（声明的 op / 类型在代码里没有）
    ApiMissing,
    /// 代码有 `external` 面但契约未声明（完备性判据，恒 `warn`）
    ApiUndeclared,
    /// 留白与其反面矛盾（**单形态**：`api = none` 而 `<叶段>.schema.json` 在盘）
    ApiUnexpected,
    /// 父 `$defs` 与子元素 `$defs` 类型名交集非空
    ApiShadowing,
    /// 跨模块 `$ref` 目标缺失 / 未 declared / 跨 crate / 指向祖先 / 未导出；射程含 `properties` 层外部 op 指针且目标类别须 Function
    ApiRefMissing,
    /// 嵌套元素父子分属不同 crate
    ApiNestedCrossCrate,
    /// 契约 `### 操作` 声明了构造器（应由生成器产出）
    ApiConstructorDeclared,
    /// 关系 `apis` / `types` 的名字不在目标元素接口协议的公共导出面（`properties` 键）
    ApiRelationMismatch,
    /// 文档未就位（单成因）：派生的 `<archi_models_dir>/<分层目录…>/<叶段>.md` 不在盘， **与 `api` 状态、`doc` 字段都无关**
    DocMissing,
    /// 接口定义未就位：`api = declared` 而派生的 `<叶段>.schema.json` 不在盘（P4，恒 `warn`——「留白」= 空 schema 在盘，不是文件缺）
    SchemaMissing,
}

/// 生成载元的出线形态（`ArchiApiCheck.meta`）。 只两项：`ApiMeta` 的 `schemaUri` / `common` 规则表 MUST NOT 出线（前端不消费，出线等于把内部载元变成协议面）。`commonDigest` 出**全量** `sha256:<hex>`——截断只发生在生成物文本（`api::short_digest`），面板自行截断显示。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiApiMeta {
    /// 生成器 crate 版本（`CARGO_PKG_VERSION`）
    pub tool_version: String,
    /// 映射规则资产摘要（全量 `sha256:<hex>`）
    pub common_digest: String,
}

/// 接口状态与三条路径的线面投影（并列字段，**投影只报文件在案事实**）： - `status` = **接口文件在案**（`declared` ⟺ `<叶段>.schema.json` 在盘；`none` 否则）； - 三条路径**各自独立**：`contractPath` 是文档（`<叶段>.md`，理由）、`schemaPath` 是 接口（`<叶段>.schema.json`，手写真相）、`generatedPath` 是生成物（`.i.rs` / `.i.ts`）——各自在盘才出串（生成物有可用入口即给串，即便尚未生成）。 该字段 MUST NOT 回写模型字段（模型存的是意图，投影报的是事实——「`declared` 而文件缺失」是迁移期主形态，不得被投影抹平），MUST NOT 承载协议正文。 **字段名 `contract_path` 是文档路径**（历史命名）：名字不改以免动 IPC 形状， 语义以本 doc 为准，改名留清理轮。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiApiRef {
    /// 接口状态（接口文件在案事实）
    pub status: ApiStatus,
    /// **文档**（`<archi_models_dir>/<分层目录…>/<叶段>.md`）的 repo 相对路径
    pub contract_path: Option<String>,
    /// **接口**（同目录 `<叶段>.schema.json`，手写真相而非生成物）的 repo 相对路径
    pub schema_path: Option<String>,
    /// 元素生成物（实现入口同级的 `<入口主干>.i.rs` / `<入口主干>.i.ts`）的 repo 相对 路径；无可用入口（`Absent` / `Invalid`）⇒ `null`
    pub generated_path: Option<String>,
}

/// 生成物写盘结果（`archi_api_generate` 出参）。 `written` = 本次实际写入（新创建或内容变化）；`unchanged` = 应生成且盘上已一致 （本次零写入、mtime 不动）。两者不交叠；生成从不删文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiApiWriteOutcome {
    /// 本次实际写入的生成物（repo 相对 POSIX 串）
    pub written: Vec<String>,
    /// 应生成且盘上已一致的生成物（repo 相对 POSIX 串）
    pub unchanged: Vec<String>,
}

/// 模块三份资产的结构面（`assets`）：三段各自 `present`，**MUST NOT 全或全无**。 旧的三路径全或无投影把「三份资产各自的存在事实」压成一个开关；这里每段独立回答自己 在不在盘、有多大、该读什么。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiAssetSet {
    /// 拓扑（模型声明位置与出入度数；零额外读盘）
    pub topology: ArchiTopologyAsset,
    /// 接口（`<叶段>.schema.json`；只给键名摘要，不给 content）
    pub interface: ArchiInterfaceAsset,
    /// 文档（`<叶段>.md`；只给 `##` 段名与体量，不给正文）
    pub doc: ArchiDocAsset,
}

/// 模型结构 diff 摘要（归档确认面「架构变更」区块的数据源）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiChangeSummary {
    /// 新增元素 FQN（字典序）
    pub elements_added: Vec<String>,
    /// 删除元素 FQN（字典序）
    pub elements_removed: Vec<String>,
    /// 新增关系数
    pub relations_added: u32,
    /// 删除关系数
    pub relations_removed: u32,
    /// 改动侧结构诊断（红字面；不阻断确认）
    pub diagnostics: Vec<ArchiDiagnostic>,
}

/// 检查结论状态（封闭五值；线格式 `lowercase` 其四 + `noChanges` 驼峰）。 五值语义：`clean`（有扫描、零 errors 零 warnings）/ `errors`（`errors` 非空或 模型结构错）/ `warnings`（零 errors、`warnings` 非空）/ `noChanges`（无文件 可判）/ `skipped`（无模型）。`skipped` 与 `noChanges` MUST NOT 被呈现或消费为 「通过」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ArchiCheckStatus {
    /// 零违例零提示
    Clean,
    /// 存在违例（或模型结构错）
    Errors,
    /// 零违例、存在提示
    Warnings,
    /// 无文件可判（扫描面内无源文件）
    NoChanges,
    /// 无模型（不检查）
    Skipped,
}

/// 入向汇总组（`dependedBy` 条目）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDependedBy {
    /// 依赖方元素 FQN
    pub source: String,
    /// 关系说明
    pub description: Option<String>,
}

/// 出向汇总组（`dependsOn` 条目）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDependsOn {
    /// 被依赖元素 FQN
    pub target: String,
    /// 关系说明
    pub description: Option<String>,
}

/// 结构诊断投影（`line == 0` 表示位置未知）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDiagnostic {
    /// 诊断种类 —— 形状留白（`DiagnosticKind`）
    pub kind: serde_json::Value,
    /// 原文文案（parser 面原样含行 / 列 / 片段 / caret）
    pub message: String,
    /// 所在文件（repo 相对）
    pub file: String,
    /// 所在行（1 起始；0 = 位置未知）
    pub line: u32,
    /// 所在列（1 起始；未知即 `null`）
    pub column: Option<u32>,
}

/// 结构诊断种类（封闭十一值：parser 免费五 + 自实现六；线格式 camelCase）。 类型名带 `Archi` 前缀是**线面约束**：specta 的类型注册表按裸类型名唯一，工作区 配置侧已有同名的 `DiagnosticKind`（两侧同名为注册冲突），故本枚举的导出名带 前缀；进程内仍以 [`DiagnosticKind`] 别名引用。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ArchiDiagnosticKind {
    /// 非法 TOML（漏引号 / 漏闭合）
    SyntaxError,
    /// 缺必填字段
    MissingField,
    /// 值不在封闭值域（错误里列出全部合法值）
    InvalidValue,
    /// 未知字段（拼错的键）
    UnknownField,
    /// 重复声明（同文件 + 跨文件）
    DuplicateElement,
    /// 成环
    Cycle,
    /// 依赖自己的祖先
    DependsOnAncestor,
    /// 关系引用不存在的元素
    UnknownReference,
    /// 子元素已声明而祖先未声明
    OrphanHierarchy,
    /// `entry` 不在该元素 `path` 的覆盖范围内（I4）
    EntryOutsidePath,
    /// 同一归一路径 / 同一入口被两个元素声明（I7 + I8）
    DuplicatePath,
}

/// 结构诊断种类（进程内名）：`pub use ArchiDiagnosticKind as DiagnosticKind` 的别名——与 `ArchiDiagnosticKind` 同一枚举（形状读 `$defs.ArchiDiagnosticKind`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticKind;

/// 文档资产：`<叶段>.md` 的段名与体量（**零正文**）。 文档无结构（段名任意），故只报段名让调用方判断「要不要整读」；正文一律用 `read` 取。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDocAsset {
    /// 文档的 repo 相对路径（派生不出路径时为 `null`）
    pub path: Option<String>,
    /// 文件是否在盘（`false` 时 `headings` 为空、`bytes` / `lines` 为 `0`）
    pub present: bool,
    /// 文件字节数（不在盘 ⇒ `0`）
    pub bytes: u64,
    /// 文件行数（不在盘 ⇒ `0`）
    pub lines: u32,
    /// `## ` 级段名（不含 `#` 前缀，按文件序）
    pub headings: Vec<String>,
}

/// 漂移条目（`errors[]` / `warnings[]` / `model.warnings[]` 共用形状）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDriftEntry {
    /// 条目种类
    pub kind: ArchiDriftKind,
    /// 引入方元素 FQN（定级依据；path 类条目为该 path 所属元素）
    pub from: Option<String>,
    /// 被引入元素 FQN（path 类条目为 `null`）
    pub to: Option<String>,
    /// 人读文案
    pub message: String,
    /// 命中点（path 类条目恒一条、`line = 0`）
    pub occurrences: Vec<ArchiDriftOccurrence>,
}

/// 模型面事实（元素 / 关系计数 + 结构错 + 模型警告）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDriftModel {
    /// 元素总数
    pub elements: u32,
    /// 关系总数
    pub relations: u32,
    /// 结构诊断（读存量模型遇错也照录；进 `status = errors` 但不进 `errors[]`）
    pub structural_errors: Vec<ArchiDiagnostic>,
    /// 模型警告（`pathNotFound` / `noPath`——判定域自己的模型警告）
    pub warnings: Vec<ArchiDriftEntry>,
}

/// 违例命中点（同元素对的全部命中点聚合在一条条目内，不按行铺开）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDriftOccurrence {
    /// 命中文件（repo 相对 POSIX）
    pub file: String,
    /// 命中行（1 起始；`0` = 位置未知——`path` 类条目恒 0）
    pub line: u32,
    /// import 声明原文 specifier
    pub specifier: Option<String>,
    /// 是否 type-only 导入（只标注，MUST NOT 因它豁免）
    pub type_only: bool,
}

/// 架构漂移检查报告（命令面出线与门禁面 `passed` 派生同源；恒全仓口径）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDriftReport {
    /// 报告结构版本号（字段演进须递增并走显式兼容说明）
    pub version: u32,
    /// RFC3339 UTC 时间戳
    pub timestamp: String,
    /// 观察根（绝对路径）
    pub root: String,
    /// change 磁盘名（命令面无 change 上下文时 `null`）
    pub change: Option<String>,
    /// `models/*.toml` 聚合哈希（`sha256:<hex>`）
    pub model_hash: String,
    /// 模型面事实
    pub model: ArchiDriftModel,
    /// 扫描面事实
    pub scan: ArchiScanReport,
    /// 违例（P1 与 P3 的 Err 档，含①家族）
    pub errors: Vec<ArchiDriftEntry>,
    /// 提示（P2 / P4 / 判不了 / `noPath` / ①家族的 warn 档）
    pub warnings: Vec<ArchiDriftEntry>,
    /// 被抑制的违例（豁免留痕）
    pub suppressed: Vec<ArchiDriftSuppressedEntry>,
    /// 接口判据（并列槽位；空数组 = 无接口问题）。**全量参与** `status` 与 `passed`： 任一条 `error` 档即 `passed = false`（档位由 [`severity`] 派生，构造期已定）
    pub api_findings: Vec<ArchiApiFinding>,
    /// 检查结论
    pub status: ArchiCheckStatus,
}

/// 架构漂移报告（`drift` 模块的短名出口）：`pub use ArchiDriftReport as Report` 的别名——与 `ArchiDriftReport` 同一类型（形状读 `$defs.ArchiDriftReport`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Report;

/// 元素投影（`modelFile` / `modelLine` 指向声明表头，可直接 `edit`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiElement {
    /// 完整限定名
    pub fqn: String,
    /// 元素种类
    pub kind: ElementKind,
    /// 覆盖路径（原文，不归一）
    pub path: Vec<String>,
    /// 一行摘要
    pub summary: Option<String>,
    /// 自由元数据表
    pub metadata: BTreeMap<String, String>,
    /// 声明所在文件（repo 相对）
    pub model_file: String,
    /// 声明所在行（1 起始）
    pub model_line: u32,
    /// 节点标记（本期恒 `none`）
    pub mark: NodeMark,
    /// 接口承诺开关（模型字段的拷贝；协议正文不进模型）
    pub api: ApiStatus,
    /// 实现入口指针（模型字段的拷贝；线格式 `entry`，缺省 `null`，**显式字段不省略** ——与「投影不补默认值」同款）
    pub entry: Option<String>,
    /// 入口文档指针（模型字段的拷贝；单值，仅 `api = none` 元素有值；`declared` 的 入口文档由派生 `contract_path` 给出）
    pub doc: Option<String>,
}

/// 元素薄条目（`archi_search` 的检索条目 / 候选与画像面的公共投影；`module_overview` 退役后不存在「省略元素即看全量薄概览」的形态）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiElementBrief {
    /// 完整限定名
    pub fqn: String,
    /// 元素种类
    pub kind: ElementKind,
    /// 接口承诺开关（模型字段的拷贝）
    pub api: ApiStatus,
    /// 一行摘要
    pub summary: Option<String>,
    /// `path` 面是否有值（`path` 数组非空；纯投影——不补默认值、不替模型兜底）。 字段不省略：一次无参调用即可判出「谁缺 `path`」。
    pub has_path: bool,
}

/// 被排除的文件（逐条留痕，MUST NOT 静默丢弃）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiExcludedFile {
    /// 被排除文件（repo 相对 POSIX）
    pub file: String,
    /// 命中的具体 glob 规则原文
    pub rule: String,
}

/// 文件树条目（七字段按声明序出线；扁平、无嵌套）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiFileEntry {
    /// repo 相对 POSIX 路径（无前导 `./`、无尾 `/`；顶层条目即其单段名）
    pub path: String,
    /// 末段名（无 `/` 时等于 `path`）
    pub name: String,
    /// 形态（目录 / 文件）
    pub kind: FileEntryKind,
    /// 归属标记（四值单值）
    pub mark: FileTreeMark,
    /// 归属 FQN（字典序去重）：`elementRoot` / `member` 恰 1，其余空数组
    pub owners: Vec<String>,
    /// 后代模块数（严格前缀、按 FQN 去重、不含自身）；`kind = File` 恒 0
    pub contains: u32,
    /// `Dir` 且为模块根时该目录是否在盘（其余恒 `true`）
    pub exists: bool,
}

/// 文件树数据（扁平条目数组、`path` 字节序、确定性；不产 `""` 根条目）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiFileTree {
    /// 条目（扁平：嵌套关系由前端按 `path` 前缀派生）
    pub entries: Vec<ArchiFileEntry>,
}

/// 画布数据（停摆判据 = `diagnostics` 非空；停摆态 `elements` / `relations` 恒空）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiGraph {
    /// 元素（FQN 字典序；停摆态为空数组）
    pub elements: Vec<ArchiElement>,
    /// 关系（`(from, to)` 字典序；停摆态为空数组）
    pub relations: Vec<ArchiRelation>,
    /// 结构诊断（非空即停摆）
    pub diagnostics: Vec<ArchiDiagnostic>,
}

/// 接口资产：`<叶段>.schema.json` 的键名摘要、形状分布与一句话判读（**零 content**）。 四个名字数组即定义：`ops` = 带 `x-function` 的 `properties` 键 ∨ op reexport 键（`properties.<k>` 带外部 op 指针者，`is_op_reexport` 共享判据）、`classes` = 带 `x-class` 的条目键（顶层内联与 `$defs` 两处）、`types` = `$defs` 本地定义键、 `reexports` = 透传条目键（含 `$ref` 且其余键 ⊆ 注记集）。整读接口文件会灌爆上下文， 且键名已够定位。`categories` 是同一次 `$defs` 遍历内的形状分布（`reexport` / `class` / `enum` / `variant` / `scalar` / `object`，零值键可省）。 `reexportedAs` 是父链上的一跳再导出别名（只扫本元素 FQN 的父链、不扫全仓、不做不动点）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiInterfaceAsset {
    /// 接口定义文件的 repo 相对路径（派生不出路径时为 `null`）
    pub path: Option<String>,
    /// 文件是否在盘（`false` 时四数组为空、`bytes = 0`）
    pub present: bool,
    /// 文件字节数（不在盘 ⇒ `0`）
    pub bytes: u64,
    /// 操作键（`properties` 里带 `x-function` 的键 ∨ op reexport 键——`properties.<k>` 带外部 op 指针者，共享 `is_op_reexport` 判据）
    pub ops: Vec<String>,
    /// class 键（带 `x-class` 的条目：顶层内联与 `$defs` 两处，去重、字典序）
    pub classes: Vec<String>,
    /// 本模块自有类型键（`$defs` 里**非透传条目**者；含 `$defs` x-class）
    pub types: Vec<String>,
    /// 透传键（`$defs` 里的**透传条目**者）
    pub reexports: Vec<String>,
    /// `$defs` 形状分布（形状名 → 条数；字典序，零条目的形状不出现）
    pub categories: BTreeMap<String, u64>,
    /// 一句话判读（`abstract` 是 Rust 保留字，故字段名带后缀、线格式由 `rename` 出线）
    pub r#abstract: String,
    /// 一跳再导出别名（只扫本元素 FQN 的父链：祖先 schema 的 `properties.<alias>` op 指针或 `$defs.<alias>` 透传条目指向本元素；不扫全仓、不做不动点；`present = false` 时为空数组）
    pub reexported_as: Vec<ArchiReexportAlias>,
}

/// 接口面的一跳再导出别名：本元素的名字被哪个祖先元素以何别名再导出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiReexportAlias {
    /// 本元素内的名字（op 名或 `$defs` 名）
    pub name: String,
    /// 再导出方 FQN
    pub element: String,
    /// 再导出名
    pub alias: String,
}

/// 按元素聚合的归属结果（元素 FQN 字典序、`files` 路径字典序）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiMatchedElement {
    /// 元素 FQN
    pub element: String,
    /// 归属到该元素的文件（repo 相对 POSIX）
    pub files: Vec<String>,
}

/// 单元素详情（定位工具的响应面；与 IPC `archi_module` 同一投影）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiModuleDetail {
    /// 元素本体
    pub element: ArchiElement,
    /// 出向汇总组（整棵子树口径；与 `archi_module.rollup.outgoing` 同源同序）
    pub depends_on: Vec<ArchiDependsOn>,
    /// 入向汇总组（整棵子树口径；与 `archi_module.rollup.incoming` 同源同序）
    pub depended_by: Vec<ArchiDependedBy>,
    /// 直接子元素 FQN（字典序）
    pub children: Vec<String>,
    /// 模型 `doc` 字段的原样投影（**约定字段，零判据读者**：约定只有 `api = none` 的 元素会写，`declared` 写了也照原样出线）；呈现规则（只在 `api = none` 渲染 「入口文档」段）不在投影层
    pub doc: Option<String>,
    /// 接口状态与三条路径的并列字段（文档 / 接口 / 生成物各自独立）
    pub api: ArchiApiRef,
    /// 入口解析结果（三态：有值 `path` / `absence` 两值 / 不可用成因 `problem`）
    pub resolved_entry: ArchiResolvedEntry,
    /// 元素声明文件的**当前内容哈希**（`sha256:<hex>`；写面 `expect` 的读侧闭环） 与 [`crate::drift::file_hash`] 同一函数产出、同前缀，可直接作写工具的 `expect`。 MUST NOT 与 `archi_drift` 报告的 `modelHash` 比较（后者是全量聚合、非同粒度）， MUST NOT 承担「模型是否被改动」的判定（那是 `assets_hash` 的用途）。
    pub file_hash: String,
    /// 三份资产的结构面（拓扑 / 接口 / 文档，三段各自 `present`）
    pub assets: ArchiAssetSet,
    /// 一句话读法指引（静态文本，零变量插值）
    pub reading: String,
}

/// 单元素关系图页（`archi_module` 的返回）：`detail` / `slice` / `rollup` 三段嵌套——`detail` 与 agent 工具 `archi_detail` 同一投影，`slice` 为子树切片（`subtree_slice` 的投影）、`rollup` 为汇总组（`subtree_rollup` 的投影）；无 `counts`、无 `truncated`（IPC 不截断，长度直接可得）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiModulePage {
    /// 元素详情（与 `archi_detail` 同一投影）。
    pub detail: ArchiModuleDetail,
    /// 子树切片：`elements` 含子树 T 成员与跨界端点、`relations` 为触及 T 的叶子边。
    pub slice: ArchiModuleSlice,
    /// 汇总组：出 / 入向各一串，组序按对端 FQN 字典序。
    pub rollup: ArchiModuleRollup,
}

/// 子树切片（`ArchiModulePage.slice` 的值位容器）：`elements` 含子树 T 成员与跨界端点、`relations` 为触及 T 的叶子边。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiModuleSlice {
    /// 切片元素（含子树 T 成员与跨界端点；FQN 字典序）。
    pub elements: Vec<ArchiElement>,
    /// 触及 T 的叶子边（`(from, to)` 字典序）。
    pub relations: Vec<ArchiRelation>,
}

/// 汇总组（`ArchiModulePage.rollup` 的值位容器）：出 / 入向各一串，组序按对端 FQN 字典序。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiModuleRollup {
    /// 出向汇总组（T 内指向 T 外按 `to` 归组）。
    pub outgoing: Vec<ArchiRollupGroup>,
    /// 入向汇总组（T 外指向 T 内按 `from` 归组）。
    pub incoming: Vec<ArchiRollupGroup>,
}

/// 汇总组：整棵子树与一个外部对端之间的全部叶子边（组内 `apis` / `types` 并集去重字典序；`edges` 列贡献叶子边；`description` 为贡献子边拼接串）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiRollupGroup {
    /// 对端元素 FQN（出向 = `to`、入向 = `from`）。
    pub target: String,
    /// 贡献子边的拼接说明：每条子边一行 `[<实际from> -> <实际to>]  <description> `，按模型 `(from, to)` 序；`desc` 缺省时头行仍在、正文行可缺。
    pub description: String,
    /// 组内 `apis` 并集（去重 + 字典序）。
    pub apis: Vec<String>,
    /// 组内 `types` 并集（去重 + 字典序）。
    pub types: Vec<String>,
    /// 贡献叶子边（`(from, to)` 唯一；模型 `(from, to)` 序）。
    pub edges: Vec<ArchiRollupEdge>,
}

/// 汇总组的贡献叶子边（`ArchiRollupGroup.edges` 的值位容器）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiRollupEdge {
    /// 贡献叶子边的起点元素 FQN。
    pub from: String,
    /// 贡献叶子边的终点元素 FQN。
    pub to: String,
}

/// 关系投影（`reason` 本期恒 `null`，`exempt` 场景的呈现载体）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiRelation {
    /// 起点元素 FQN
    pub from: String,
    /// 终点元素 FQN
    pub to: String,
    /// 关系说明
    pub description: Option<String>,
    /// 边标记（本期恒 `none`）
    pub mark: EdgeMark,
    /// 豁免理由（本期恒 `null`）
    pub reason: Option<String>,
    /// 依赖 API 名清单（模型字段的投影拷贝、**字段不省略**、顺序按模型原文；空数组 = 未声明 API 粒度）。画布据此在点开前呈现声明清单，零额外取数
    pub apis: Vec<String>,
    /// 依赖类型 / 定义名清单（模型字段的投影拷贝、**字段不省略**、顺序按模型原文； 空数组 = 未声明类型粒度）。与 [`Self::apis`] 互不充抵：画布的线形只看这两张 清单，面板的「声明类型」段也直接从这里读，零额外取数
    pub types: Vec<String>,
}

/// 入口解析结果（`resolvedEntry`；三字段皆不省略）。 判据单点在 `api::paths::entry_state`；`EntryForm`（crate / subdir / single-file） 不出线——本类型只回答「入口在哪、缺席是哪种、为什么不可用」，形态位无消费方。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiResolvedEntry {
    /// repo 相对 POSIX 入口路径（不可用 / 缺席时 `null`）
    pub path: Option<String>,
    /// 合法缺席的两态（未声明 / 明说无入口；有值或不可用时 `null`）
    pub absence: Option<EntryAbsence>,
    /// 不可用的人读成因（可用 / 缺席时 `null`）
    pub problem: Option<String>,
}

/// 扫描面事实（枚举 / 排除 / 归属 / 留痕）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiScanReport {
    /// 实际可判源文件数（候选源文件 − 被排除数）
    pub scanned_files: u32,
    /// 被排除文件（逐条留痕）
    pub excluded: Vec<ArchiExcludedFile>,
    /// 无元素认领的文件（真无主 / 归属不确定）
    pub unmatched_files: Vec<String>,
    /// 按元素聚合的归属结果
    pub matched: Vec<ArchiMatchedElement>,
    /// 不可判定留痕
    pub unresolved: Vec<ArchiUnresolvedFile>,
}

/// 检索结果（薄条目 + 入口文档路径串）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiSearchResult {
    /// 命中元素（FQN 字典序）
    pub elements: Vec<ArchiElementBrief>,
    /// 命中的资产路径（文档 / 接口两条固定规则；repo 相对 POSIX，路径字典序）
    pub doc: Vec<String>,
}

/// 拓扑资产：元素在模型里的声明位置与出入汇总组数（整棵子树口径；键名 `in` 是 Rust 关键字，故字段名带后缀、 线格式由 `rename` 出线）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiTopologyAsset {
    /// 元素声明所在文件（repo 相对 POSIX，即 `element.modelFile`）
    pub file: String,
    /// 元素声明所在行（1 起始，即 `element.modelLine`）
    pub line: u32,
    /// 出向汇总组数（整棵子树口径：T 内指向 T 外按目标归组）
    pub out: u64,
    /// 入向汇总组数（整棵子树口径：T 外指向 T 内按来源归组）
    pub r#in: u64,
}

/// 不可判定的文件 / 导入（留痕，MUST NOT 冒充违例）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiUnresolvedFile {
    /// 文件（repo 相对 POSIX）
    pub file: String,
    /// 涉及的 specifier（无可归因时为 `null`）
    pub specifier: Option<String>,
    /// 不可判定原因
    pub message: String,
}

/// 三类差异（进程内类型；出线由 [`super::artifact_check`] 投影为 `ArchiApiCheck`）。 三列均为 repo 相对 POSIX 串；`mismatched` / `missing` 按 [`workspace_render`] 的 输出序（契约 FQN 序 → 各元素 `.i.*`），`orphaned` 按路径字节序——同一稳定序是 「CLI / IPC 两驱动面逐条相等」的可验形态。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactDiff {
    /// 内容不符（文件在盘但字节与渲染结果不同）
    pub mismatched: Vec<String>,
    /// 应删未删（盘上存在、命名符合生成物判据、不在应生成集）
    pub orphaned: Vec<String>,
    /// 应生成未生成
    pub missing: Vec<String>,
}

/// 生成物写盘端口（**纯类型**：本 crate 仍零写盘、零 spawn、零 IO，实现由壳层注入）。 它只声明「把一批应生成物写到某个 root」这一动作，使 `agent-runtime` 面无需依赖 `infra/archi`——写盘单点仍是 `crates/infra/archi::api_artifacts::write_artifacts`， 唯一实现（`src-tauri` 的薄委托）由组合根注入到 agent 工具执行体。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactWriter;

/// 起草的两段文本（**唯一返回形**，CLI 与 agent 工具两个出口共用同一份内容）。 两段都不含段模板：`schema` 是可直接过写闸的接口骨架，`doc` 只有 H1 与一句指引 （文档无结构，给段名等于把一条已废除的约定重新推荐）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapDrafts {
    /// 接口骨架（`<叶段>.schema.json` 的初稿；可直接落盘并过写闸）
    pub schema: String,
    /// 文档骨架（`# <FQN>` + 一句指引；零 `##` 段名、零 fence）
    pub doc: String,
}

/// 判定域错误面（封闭四值）：取消与失败面必须**可辨**——runner 靠 `Stopped` 映射 `fault = Some(RunFault::Stopped)`；语法错（`Syntax`）在门禁面转成失败结论（可反馈 修复），配置语义非法 / 契约语义非法 / 扫描硬失败透传文案（检查不执行、不产出报告）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum CheckError {
    /// 取消（扫描长尾命中）
    Stopped,
    /// 判定输入资产非法（看护配置未知键 / 锚点形态违例 / `checks` 缺失或为空 / 未知检查项 / 形态 × 检查项不匹配 / `reason` 缺失 / 非元素 FQN / 非法 exclude，或契约资产结构非法）
    Config,
    /// 扫描硬失败（排除规则编译失败 / 清单缺项）
    Scan,
    /// 输入架构资产语法错误（看护配置 JSON / 契约 schema JSON / `Cargo.toml` TOML）
    Syntax,
}

/// 判定入参（观察根 + change 上下文 + 取消标志）。 `root` 单参贯穿：模型与源码同根读盘（MUST NOT 出现「模型读主仓、源码读 worktree」的 混根）。**没有模式与变更集**：判据面恒全仓一次幂等检查，位置无关。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CheckInput {
    /// 观察根（workspace 级 = 主仓根 / change 级 = worktree）
    pub root: String,
    /// change 磁盘名（命令面无 change 上下文时为 `None`）
    pub change: Option<String>,
    /// 取消标志（扫描循环内轮询） —— 形状留白（`CancelFlag`）
    pub cancel: serde_json::Value,
}

/// 跨语言映射规则的一条（`common.json` 解析后的内存形态）。 资产键 = **协议名字**（与 `ApiType` 变体名同形）；本类型的语言槽位是「协议在目标语言里就地展开成什么文本形」的唯一承载（D54 ① / D57 ①）。规则表本期置空（`{}`；机制与查表位保留）——`degraded` / `note` 只作留痕，不驱动渲染。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CommonRule {
    /// Rust 侧文本形（含恰 ≥1 个 `{}` 内容位占位符）
    pub rust: String,
    /// TypeScript 侧文本形（含恰 ≥1 个 `{}` 占位符）
    pub typescript: String,
    /// 降级语言（该语言的形态不在类型系统内时记名）
    pub degraded: Option<String>,
    /// 自由注记（不进生成物、不参与判据）
    pub note: Option<String>,
}

/// 看护配置错误面（二态）：JSON 语法错（`Syntax`）与语义 / 形态错（`Invalid`）可辨—— 语法错在门禁面转为失败结论（可反馈修复），语义错仍按配置非法中止。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ConfigError {
    /// 配置文件 JSON 语法错（含 EOF 截断）——文案带路径与解析器行列
    Syntax,
    /// 配置语义 / 形态非法（未知键 / 锚点形态违例 / `checks` 缺失或为空 / 未知检查项 / 形态 × 检查项不匹配 / `reason` 缺失或空白 / 非法条目 / 读取失败）
    Invalid,
}

/// 一份接口定义的内存投影（手写真相的读面形态）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct Contract {
    /// 元素 FQN（= `title`，与文件名同源）
    pub fqn: String,
    /// `title` 原文
    pub title: String,
    /// 接口文件（repo 相对 POSIX，错误文案与报告用）
    pub file: String,
    /// 操作清单（`properties` 声明序）
    pub ops: Vec<ContractOp>,
    /// **全部** x-class（顶层内联 + `$defs` x-class；键空间闸保证名字互斥）
    pub classes: BTreeMap<String, serde_json::Value>,
    /// 公共导出面（`properties` 键 → 类别；`$ref` 已按目标是否 x-class 归类）
    pub public_surface: BTreeMap<String, ExportKind>,
    /// 公共 class 名（`public_surface` 中类别为 `Class` 的键）
    pub public_classes: Vec<String>,
    /// 本模块自有 `$defs` 定义（**非透传条目**，声明序；含 `$defs` x-class）
    pub types: BTreeMap<String, serde_json::Value>,
    /// 透传清单（**透传条目**且目标可反查：键 = 导出名、值 = 同 crate 目标元素 FQN）
    pub reexports: BTreeMap<String, serde_json::Value>,
    /// op reexport 清单（键 = 别名键、值 = 目标元素 FQN 与目标 op；`properties.<k>` 外部 op 指针的投影）
    pub op_reexports: BTreeMap<String, OpReexport>,
}

/// 一个操作 + 其签名（`properties.<op>.x-function` 解包后的值）；op reexport 键无 `x-function`，`signature` 恒 `{}`、`reexport` 记目标。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ContractOp {
    /// 操作 id（`properties` 的键）
    pub id: String,
    /// 声明行（schema 无行号 ⇒ 恒 `0`，即「位置未知」口径）
    pub line: u32,
    /// `x-function` 解包后的原文（不含 `description`）；op reexport 键恒为 `{}`
    pub signature: serde_json::Value,
    /// op reexport 目标（非 reexport op 为 `null`）
    pub reexport: Option<OpReexport>,
}

/// 删除动作的唯一入参形态：待删元素集 + 待删关系对集。 单元素删除只是「集合恰含一个 FQN」的退化形——MUST NOT 另有第二种删除形态。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSet {
    /// 待删元素 FQN
    pub elements: Vec<String>,
    /// 待删关系对 `(from, to)`
    pub relations: Vec<serde_json::Value>,
}

/// 跨元素依赖事实（已剔除同元素内边；目标不可归属的边不在此列）。 `from` 可以是任一 `path` 非空元素——归属不看 `path` 之外任何字段，定级在 [`crate::drift`] 侧按判据类别 × 元素事实处理。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct DependencyEdge {
    /// 引入方元素 FQN
    pub from: String,
    /// 被引入元素 FQN
    pub to: String,
    /// 命中文件（repo 相对 POSIX）
    pub file: String,
    /// 命中行（1 起始）
    pub line: u32,
    /// 原文 specifier
    pub specifier: String,
    /// 是否 type-only
    pub type_only: bool,
    /// 被引入的符号名（[`ImportFact::names`] 原样透传；空 = 取不到名字）
    pub names: Vec<String>,
    /// 名字中按消费侧形态判为类型依赖的子集（[`ImportFact::type_names`] 原样透传）
    pub type_names: Vec<String>,
    /// 名字不可枚举（[`ImportFact::name_blind`] 原样透传）
    pub name_blind: bool,
    /// 可见性重导出（[`ImportFact::reexport`] 原样透传）
    pub reexport: bool,
}

/// 结构化诊断（`line == 0` 表示位置未知——serde 自定义错误无 span 时的表达）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    /// 诊断种类（封闭九值） —— 形状留白（`DiagnosticKind`）
    pub kind: serde_json::Value,
    /// 原文文案（parser 面零加工，含行 / 列 / 片段 / caret）
    pub message: String,
    /// 所在文件（repo 相对、`/` 分隔）
    pub file: String,
    /// 所在行（1 起始；0 = 位置未知）
    pub line: u32,
    /// 所在列（1 起始，按 char 计；未知即 `None`）
    pub column: Option<u32>,
}

/// 边标记（封闭四值；本期生产者恒 `None`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum EdgeMark {
    /// 无标记（实线）
    None,
    /// 声明未兑现（灰虚线）
    Unfulfilled,
    /// 跨种类向上（橙虚线）
    CrossKind,
    /// 豁免（灰实线）
    Exempt,
}

/// 写面错误：失败的判据（封闭枚举）+ 当前事实。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EditError {
    /// 失败的是哪条判据
    pub kind: EditErrorKind,
    /// 当前事实 + 下一步
    pub facts: String,
}

/// 写面判据（封闭二十三值：前置组二十一 + 自证组二）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum EditErrorKind {
    /// 模型结构诊断非空（写坏模型 = 读出错）
    ModelHasDiagnostics,
    /// 目标元素不在案
    ElementNotFound,
    /// 元素声明不是表形态
    ElementNotTable,
    /// 新建元素的父元素未声明（祖先须显式声明）
    ParentMissing,
    /// 关系端点元素未声明
    RelationEndpointMissing,
    /// 落点非法（缺 `file` / 逃出模型声明目录一级 / 目录缺席且 `create = false` / 改既有元素落点）
    TargetInvalid,
    /// 新建元素缺 `kind`
    ElementKindMissing,
    /// 元素已在案（给 `kind` 即新建意图，与在案冲突）
    ElementAlreadyExists,
    /// 新建元素的 FQN 形态非法（含空白 / 引号 / 方括号 / `#` / 换行）
    FqnInvalid,
    /// 模型文件读取失败
    SourceReadFailed,
    /// 模型源不可解析
    SourceParseFailed,
    /// 模型源缺少 `element` 表
    ElementTableMissing,
    /// 目标文件已变（`expect` 乐观锁不匹配）
    ExpectMismatch,
    /// 元素仍有已声明子元素，拒绝删除
    DeleteHasChildren,
    /// 元素仍被关系引用，拒绝删除
    DeleteHasRelations,
    /// 目标关系不在案
    RelationNotFound,
    /// 同一 `(from, to)` 多处声明（模型面跨文件 / 文件面同源，fail-closed）
    RelationDuplicated,
    /// 内联删边项带了字段（删除动作与字段赋值互斥）
    RelationDeleteHasFields,
    /// 同一批 `relations` 重复声明同一目标（先 upsert 后 delete 取决于数组序）
    RelationDuplicateInBatch,
    /// 级联闭包跨模型文件（一次计划只承载一个文件）
    CascadeCrossFile,
    /// 内联边已声明在别的模型文件（一次计划只写一个文件）
    RelationOwnedElsewhere,
    /// 渲染后重解析出诊断（自证失败，零文本产出）
    RenderSelfCheck,
    /// 回读值与规格不一致（零文本产出）
    ReadBackMismatch,
}

/// 一条写面 warning：判据词 + 档位词 + 判据句与下一步。 `kind` / `severity` 存既有单点的 `as_str()` 返回值——字面量持有者仍是那两个枚举， 档位规则归 [`crate::drift::report::severity`]，写面 MUST NOT 新增第三份词表。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EditWarning {
    /// 判据词（`ArchiDriftKind` / `ArchiApiFindingKind` 的线格式词）
    pub kind: String,
    /// 档位词（`warn` / `error`）
    pub severity: String,
    /// 判据句 + 事实 + 下一步（不重复 `kind` 字面量）
    pub message: String,
}

/// 单个架构元素。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Element {
    /// 完整限定名（层级由 FQN 最长前缀推导）
    pub fqn: String,
    /// 元素种类
    pub kind: ElementKind,
    /// 接口承诺开关（缺省 `declared`）：`declared` = 断言本模块应有一份 `<models>/<分层目录…>/<叶段>.schema.json`、`none` = 显式无接口面（schema 在盘即违约）。 **它不再兼任入口文档载体的开关**：文档（资产①）的落点恒为派生 `<models>/<分层目录…>/<叶段>.md`，与 `api` 无关。协议正文 MUST NOT 进模型——签名 / 导出符号 / 接口定义写在架构域 `models/` 目录的接口定义文件里（与文档同目录）。
    pub api: ApiStatus,
    /// 实现入口指针（**三态**）：`None` = 未声明（设计阶段）；`"none"` = 明说无入口 （合法终态）；有值 = 单个 repo 相对 POSIX 路径（与 `path` 同口径，`./` 前缀由 归一剥除、不参与身份）。 判据分工归 [`crate::api::paths`]：值面与存在判据是检查期 warn （`EntryProblem::Malformed` / `NotOnDisk`），落位（I4）与跨元素唯一（I8）是装载期 停摆（[`crate::graph::ModelGraph::diagnostics`]）。本字段只承载「入口在哪一扇门」， MUST NOT 承载协议正文。
    pub entry: Option<String>,
    /// 覆盖范围（原文，不归一）：这个元素持有 / 覆盖哪些代码，多值、目录型或文件型。 MUST NOT 参与入口推导（入口只由 `entry` 给出）；首条只经 [`crate::api::paths::main_root`] 作「根在哪」的取值（透传命名与 crate 名诊断）。 范围关系（包含 / 交叉 / 严格包含）归 [`crate::api::paths`] 的字符串原语。
    pub path: Vec<String>,
    /// 文档指针（**约定，非机械判据**）：单值、repo 相对 POSIX；约定只有 `api = none` 的元素会写（`declared` 元素的文档在派生落点）。 **零判据读者**：判据面 / 纳管面 / 路径派生面 / 检索语料面都不读它——写了不报、 指不到盘也不报（`apiUnexpected` 的形态② 已随字段惰性化删除）。保留它是为了外部 工作区写了 `doc` 不突然变成 `unknownField` 结构错；其值仅供 `archi_detail` 投影与 画布「入口文档」段呈现。
    pub doc: Option<String>,
    /// 一行摘要
    pub summary: Option<String>,
    /// 自由元数据表（字符串 → 字符串，未知键忽略）
    pub metadata: BTreeMap<String, String>,
    /// 声明所在文件（repo 相对、`/` 分隔；由聚合层回填）
    pub file: String,
    /// 声明所在行（1 起始；0 = 位置未知）
    pub line: u32,
}

/// 一次判定所需的元素级事实（构建后只读）。 `with_code` / `unresolved` 是 FQN 集合；`unresolved_notes` 保留命中成因（`file： message`），供判据的降级文案点名——契约要求「`message` SHALL 点名命中的 file / message」，而集合本身写不出这句。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ElementFacts;

/// 元素种类（封闭三值；线格式小写词）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ElementKind {
    /// 包级（最小编译单元 / 独立依赖管理）
    Package,
    /// 模块级（目录型模块 / 视图 / 单文件组件）
    Module,
    /// 组合（无实际层级，仅将过多的同级元素分类；可嵌套在任意类型之上）
    Composite,
}

/// 元素写回规格：`fqn` + 可写字段的三态 + `kind`（新建判别）+ 内联出边 + 落点 + 乐观锁。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ElementSpec {
    /// 目标元素完整限定名
    pub fqn: String,
    /// **新建意图**（新建必填）：在案元素给了即 `ElementAlreadyExists`
    pub kind: Option<ElementKind>,
    /// 契约状态指针（无清空臂）
    pub api: Option<ApiStatus>,
    /// 实现入口指针：`Some(None)` 删键
    pub entry: Option<String>,
    /// 覆盖路径：`Some(空集合)` 删键
    pub path: Option<Vec<String>>,
    /// 入口文档指针：`Some(None)` 删键
    pub doc: Option<String>,
    /// 一行摘要：`Some(None)` 删键
    pub summary: Option<String>,
    /// 自由元数据（内联表写出）：`Some(空集合)` 删键
    pub metadata: Option<BTreeMap<String, String>>,
    /// 内联出边（省略 / 空数组 = 出边不动；批量四条见模块 doc）
    pub relations: Vec<RelationSpec>,
    /// 新建落点（repo 相对、模型声明目录一级 `*.toml`）；既有元素只允许同值
    pub file: Option<String>,
    /// 新建文件的显式许可（目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`；目录缺席时写盘消费面建出目录）
    pub create: bool,
    /// 目标文件**当前**内容哈希（`None` = 不校验）
    pub expect: Option<String>,
}

/// 单份生成物的渲染目标（语言 + 入口形态 + 透传查表）。 **形态与透传路径由调用方给**（D40 / D41）：渲染器只读字段、零派生、零读模型。 落点路径与元素根**不是渲染入参**（D58）：生成物落点由调用方直接写进 [`super::GeneratedFile`]，TS specifier 由 [`ModuleRef::ts_specifier`] 决定（入口到入口 的相对路径由 [`super::paths::ts_import_specifier`] 单点产出）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct EmitTarget {
    /// 生成物语言（决定渲染器）
    pub kind: GeneratedKind,
    /// 入口形态（调用方经 [`super::paths::entry_state`] 的 `Resolved` 求出；保留为调用方 事实，渲染器零形态推导、零消费）
    pub form: EntryForm,
    /// 本元素是否为 `package`（公共边界）：决定实现文件的重导出形态 （`pub use api_gen::{...}` vs `pub(crate) use api_gen::{...}`）
    pub is_public: bool,
    /// 透传目标查表（键 = 目标元素 FQN；调用方从元素表逐条解析）
    pub modules: BTreeMap<String, ModuleRef>,
}

/// 入口解析缺席的两态（封闭二值；线格式小写词）：`undeclared` = 未声明（设计阶段， 由 `apiEntryMissing` 报）、`disabled` = 模型写了 `entry = "none"`（明说无入口，零判据）。 它是**合法缺席**的语义携带者：`ArchiResolvedEntry.absence` 只在入口不可用时非空， MUST NOT 与 `problem`（不可用成因）混用——「没有门」与「门坏了」是两个事实。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum EntryAbsence {
    /// 未声明 `entry`（设计阶段；`apiEntryMissing` 一条 warn）
    Undeclared,
    /// 模型写了 `entry = "none"`（明说无入口，合法的终态）
    Disabled,
}

/// 入口形态（封闭三值）：只由**入口自身**派生（[`form_of`]），供 `EmitTarget.form` （入口形态投影；TS specifier 由入口到入口派生，见 [`ts_import_specifier`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum EntryForm {
    /// `<dir>/src/lib.rs`（crate 形态）
    Crate,
    /// `<dir>/mod.rs` / `<dir>/index.ts(x)`（目录形态）
    SubdirModule,
    /// 其余（单文件模块 / 未接线的形态）
    SingleFile,
}

/// 入口不可用的理由（封闭二值）：与 `apiEntryMissing` 的两条理由一一对应（形态 / 存在）。落位（I4）与跨元素唯一（I8）在装载期停摆，检查期根本看不到那样的图，故 不在本枚举内。 每个变体自带载荷（`entry` 是归一后的声明值），判据结论因此自带措辞素材——`check` 不再回读模型字段拼文案。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum EntryProblem {
    /// 声明的 `entry` 不是 repo 相对 POSIX 形态（基准判据） 归一后的声明值
    Malformed,
    /// 声明的入口不在盘上（存在判据；契约先行合法） 归一后的声明值
    NotOnDisk,
}

/// 入口解析的结论（封闭三态：有值 / 不可用 / 缺席）。 `Resolved` 的 `form` 只供 `EmitTarget.form`（TS 侧形态位，本期零 `.i.ts` 实例）， `entry` 是落点派生与取数的唯一输入；`Absent` 是**合法终态**（该元素不参与契约面）， 且两值可分（未声明 = 设计阶段；`none` = 明说无入口）——MUST NOT 用 `api = none` 冒充。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum EntryState {
    /// 可用入口：形态位 + repo 相对入口路径 入口形态（只由入口自身派生） 入口的 repo 相对 POSIX 路径
    Resolved,
    /// 有入口事实但被判不可用（两理由各带载荷）
    Invalid,
    /// 无入口事实（未声明 / 明说无入口）
    Absent,
}

/// 编译一次复用的排除矩阵：默认规则在前、配置追加在后（**追加不替换**）；规则 原文表与 `GlobSet` 命中下标一一对齐（最小下标优先 = 默认规则优先，确定性）。 非 `Clone`：编译产物只构建一次（`scan` 入口单点）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExcludeSet;

/// 导出面的类别（统一导出模型：`properties` 的键只有三种落点）。 `$ref` 的类别由目标决定——目标 `$defs` 条目是 `x-class` ⇒ [`ExportKind::Class`]， 否则 ⇒ [`ExportKind::Type`]；公共 / 内部只由导出面决定（未导出的 `$defs` 不在 `public_surface`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ExportKind {
    /// class（顶层内联 x-class，或 `$ref` 指向 `$defs` x-class）
    Class,
    /// function（`properties.<k>` 的 `x-function`）
    Function,
    /// pure type（`$ref` 指向非 x-class 的 `$defs` 条目）
    Type,
}

/// 单文件的导出面（[`extract_surface`] 两遍语句遍历的产物）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ExportSurface {
    /// 声明面（`export <声明>`，以及无 `from` 具名导出按名字取回的声明）
    pub symbols: Vec<ApiSymbol>,
    /// 具名透传面（`export … from` 的名单 + import 绑定的本文件具名导出，语句序）
    pub named: Vec<NamedExport>,
    /// 通配透传面（`export * from` 的 specifier，语句序）
    pub star: Vec<StarExport>,
    /// 顶层 class / interface 声明元数据（含未导出；继承解析的取数面）
    pub declarations: Vec<TypeDecl>,
    /// 顶层 import 绑定（继承解析的取数面）
    pub imports: BTreeMap<String, ImportBinding>,
    /// `export default class|interface <名>` 的声明名（default import 的解析入口）
    pub default_declaration: Option<String>,
}

/// 文件树条目的形态（封闭二值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum FileEntryKind {
    /// 目录（枚举文件的祖先目录 / 模块根目录 / 缺失的声明根）
    Dir,
    /// 文件（枚举出的源文件 / 单文件形模块根）
    File,
}

/// 文件树节点的归属标记（封闭四值；优先级单值 `elementRoot > member > containsElements > none`）。 与画布节点标记 [`NodeMark`] **同名不同义、MUST NOT 复用**：后者归画布节点、生命 周期在漂移报告；本词表只表达归属，MUST NOT 承载漂移违例 / 门禁 / 契约状态，且 MUST NOT 进「模型面词汇对拍」（三面锚定模型词汇，另一条生命周期）。 「多归属」值已退役：同根 / 同入口的模型在装载期停摆（`duplicatePath`），归属面因此 只剩单值，第三个值没有生产者。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum FileTreeMark {
    /// 本节点恰是一个元素的 `path` 根（`owners` 恰 1）
    ElementRoot,
    /// 位于某元素 `path` 的严格内部
    Member,
    /// 自身无归属，但后代含元素根
    ContainsElements,
    /// 以上都不成立
    None,
}

/// 处置对象（封闭九值；类型本体是契约 `$defs.FixScope` 的生成枚举，`drift/report.rs` 只补进程内面 `ALL` / `as_str` / `layer`——不进任何报告字段、不进绑定产物）：一条判据「该改哪个对象」。 它存在的理由是**反馈文本的落点**：旧做法的取段判据是「按报告的桶」（`errors` 非空 ⇒ 拓扑段），于是只含 `pathNotFound`（`warnings[]`、`path` 是登记簿字段）的报告把「改 `path`」指成「回 proposal 补拓扑声明」。本枚举把「写权矩阵的那根轴」与「提示的那根 轴」钉在同一份对象清单上：九值经 [`FixScope::layer`] 归成两层，矩阵与取段共用它。 **MUST NOT 表达相位**：只有两层、零相位名——能不能改是相位的事，本枚举只回答「改 哪个对象」。**三个自由文本字段刻意不入**（`desc` / `summary` / `metadata`）：当前零 判据（无任何 `kind` 因它们产出），塞进来会让读者以为它们能诱发报告条目。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum FixScope {
    /// 元素是否存在
    ElementExists,
    /// 元素 `kind`
    Kind,
    /// 元素层级（父 / 子、跨 crate 嵌套）
    Hierarchy,
    /// 关系 `from -> to`（拓扑边本身）
    Relation,
    /// 关系的 `apis` / `types` 名字集（登记簿字段）
    RelationApis,
    /// 元素的 `path` 条目
    Path,
    /// 元素的 `entry`
    Entry,
    /// 接口定义（`<叶段>.schema.json`，手写真相）
    Schema,
    /// 模块文档（`<叶段>.md`）
    Doc,
}

/// 处置落点的层（封闭二值，纯进程内枚举）：[`FixScope::layer`] 的值域，也是反馈文本的 **段序**（`ALL` 的顺序即 `FIX_HINT` 的行序，拓扑段恒在前）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum FixTarget {
    /// 拓扑层（元素 / `kind` / 层级 / 关系）
    Topology,
    /// 登记层（`apis` / `path` / `entry` / 接口定义 / 文档）
    Registry,
}

/// 应生成物（内存载体）：写盘归工具 crate，本类型只承载「应生成什么」。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedFile {
    /// 目标路径（调用方以 root 锚定）
    pub path: String,
    /// 全文内容（含末尾换行）
    pub content: String,
}

/// 生成物种类（封闭二值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum GeneratedKind {
    /// `<入口主干>.i.rs`
    Rust,
    /// `<入口主干>.i.ts`
    TypeScript,
}

/// 一条顶层 import 绑定（本地名 → 来源；只供继承解析，不产 API 符号）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportBinding {
    /// 具名导入的目标名；`None` = default / namespace
    pub imported: Option<String>,
    /// `import * as ns` 的命名空间绑定
    pub namespace: bool,
    /// 原文字面量（交给 specifier 解析单点，本模块不解释）
    pub specifier: String,
}

/// 两套解析器的共同产出形状（单条 import 事实）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ImportFact {
    /// import 声明原文 specifier（Rust 为规范化后的 use 路径；显式 crate 引用保留 前导 `::`）
    pub specifier: String,
    /// 声明起始行（1 起始）
    pub line: u32,
    /// 语句级 type-only 标注（`import type` / 全部 specifier 带 `type`；只标注， MUST NOT 因它豁免——逐名种类读 [`Self::type_names`]）
    pub type_only: bool,
    /// 被引入的符号名（去重 + 字典序；空 = 取不到名字——glob / `self` / default / namespace / `export *` 都不产名）
    pub names: Vec<String>,
    /// [`Self::names`] 中按**消费侧形态**判为类型依赖的子集（去重 + 字典序）： TS 读逐名 `type` 标记；Rust 是「未出现值引用」的名字。`names ∖ type_names` 即值依赖。
    pub type_names: Vec<String>,
    /// 名字不可枚举（Rust glob / TS namespace import / `export *`）：对账时按 「粒度不可判」处理——该元素对抑制 `declared ∖ used` 并产一条 `globImport`。
    pub name_blind: bool,
    /// 可见性重导出（Rust `pub use` / `pub(crate) use`；TS `export … from`）。Rust 重导出默认按值依赖归档（伴生类型名由 drift 侧按 `companion_map` 翻成类型）。
    pub reexport: bool,
}

/// 源文件语言（封闭三值；按扩展名判定）。 两个消费面对 `Unknown` 的处置不同，且都由本文件的单点函数回答： - **取数面**（[`crate::api::extract`]）：`Unknown` → 零符号（不猜测语法）； - **生成物面**（[`generated_kind`]）：`Unknown` → `None`（无生成物种类可派生）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum Language {
    /// `.rs`
    Rust,
    /// `.ts` / `.tsx` / `.js` / `.jsx`
    TypeScript,
    /// 其余（取数面按「零符号」处置；生成物面见 [`generated_kind`] 的 `None`）
    Unknown,
}

/// 聚合后的完整模型（多文件合并，声明序保留）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    /// 元素（文件序 + 声明序）
    pub elements: Vec<Element>,
    /// 关系（文件序 + 声明序）
    pub relations: Vec<Relation>,
}

/// 两模型结构差异（全零即等价）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ModelDiff {
    /// 新增元素 FQN（字典序）
    pub elements_added: Vec<String>,
    /// 删除元素 FQN（字典序）
    pub elements_removed: Vec<String>,
    /// 新增关系数
    pub relations_added: u32,
    /// 删除关系数
    pub relations_removed: u32,
}

/// 内存架构图（唯一构建点产物；非 `Clone`——单点持有语义）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelGraph;

/// 待落盘产物（绝对路径 + 全文 + 写后内容哈希）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelWrite {
    /// 目标模型文件（绝对路径）
    pub file: String,
    /// 待落盘全文（自证与回读的对象逐字等于它）
    pub content: String,
    /// 写后内容哈希（与 [`crate::drift::file_hash`] 同口径，可直接作下一次 `expect`）
    pub hash: String,
}

/// 一条透传目标的三项事实（D40 的唯一承载形态）：Rust 侧读 [`ModuleRef::module_path`] 与 [`ModuleRef::is_public`]、TS 侧读 [`ModuleRef::ts_specifier`]，互不派生。 **MUST NOT 合并为单字符串**：Rust 模块路径（目标根相对 crate `src/` 的逐段路径）与 TS import specifier（来源生成物到目标生成物的相对路径）是两个语言事实，`is_public` （目标是否公共边界）是第三个——塞进一个字符串就得让渲染器再切一次，那正是 D40 要消灭 的二次派生。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ModuleRef {
    /// 目标元素根的 Rust 模块路径（由 [`super::paths::rust_module_path`] 产出；TS 渲染 不读，可为空串）
    pub module_path: String,
    /// TS 侧 import specifier（由 [`super::paths::ts_import_specifier`] 按来源 / 目标入口 产出；Rust 渲染不读，为 `None`）——目标无可用入口时也 `None`
    pub ts_specifier: Option<String>,
    /// 目标元素是否为 `package`（公共边界）：决定透传的 `pub use` / `pub(crate) use`——内部 `module` 的类型不对外提升
    pub is_public: bool,
}

/// 一条具名 re-export（`export { A, B as C } from './x'` 里的一个 specifier）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct NamedExport {
    /// 目标文件里的名字（取什么）
    pub local: String,
    /// 本文件对外的名字（怎么叫；`A as B` 时为 `B`）
    pub exported: String,
    /// 原文字面量（交给 specifier 解析单点，本模块不解释它）
    pub specifier: String,
    /// `export type {…}` / `{ type A }`：只导出类型含义
    pub type_only: bool,
}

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

/// 节点标记（封闭两值；结构错不入标记——结构错一律停摆）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum NodeMark {
    /// 正常（⚪）
    None,
    /// 存在未兑现声明（🟡）
    Unfulfilled,
}

/// op reexport 的目标：目标元素 FQN + 目标 op 名（`properties.<k>` 外部 op 指针 `#/properties/<op>` 的投影）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct OpReexport {
    /// 目标元素 FQN（op 指针文件部分经 `ref_target` 反查）
    pub target_fqn: String,
    /// 目标 op 名（fragment `#/properties/<op>` 的 `<op>`）
    pub op: String,
}

/// 归属结果（封闭二值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum Owner {
    /// 唯一命中（最长前缀或入口派生路径恒等命中） 元素 FQN
    Element,
    /// 无元素认领
    None,
}

/// 归属索引（构建一次复用）：归一后的 `(元素 FQN, 前缀)` 条目表 + 生成物入口索引。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OwnerIndex;

/// 解析产物：模型 + 诊断（单次加载单次诊断，不做首个错误短路）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ParseOutcome {
    /// 聚合模型（有诊断时可能只含可解析部分）
    pub model: Model,
    /// 诊断清单（空即健康）
    pub diagnostics: Vec<Diagnostic>,
}

/// 类型出现的位置（**位置词汇的唯一落点**，D43）。 同一段 JSON Schema 在不同位置对应不同逻辑类型：`{"type": "string"}` 在入参位是 [`ApiType::Str`]（代码 `&str`）、在返回位与字段位是 [`ApiType::OwnedString`] （代码 `String`）。故「schema → 逻辑类型」必须带位置，而位置词汇只在此处定义—— 两侧渲染器与判据一律 `use` 本枚举，MUST NOT 各建一份（`emit` 只负责 「位置 × 语言 → 文本形」的映射，判据只调用本文件的 [`schema_type`] / [`signature_of`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum Position {
    /// 入参位
    Param,
    /// 返回位
    Return,
    /// 字段位与容器元素位（`items` / `additionalProperties`）
    Field,
}

/// 单条关系（`from -> to`）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Relation {
    /// 起点元素 FQN
    pub from: String,
    /// 终点元素 FQN
    pub to: String,
    /// 关系说明
    pub description: Option<String>,
    /// 依赖 API 名清单（模型原文序；缺省空 = 不声明 API 粒度；去重 / 排序只在 判定侧的 `drift::api_buckets` 内做）
    pub apis: Vec<String>,
    /// 依赖类型 / 定义名清单（与 [`Self::apis`] 同纪律的**开放值集**：值域是任意代码 标识符，原文序、缺省空 = 不声明类型粒度；去重 / 排序只在判定侧做，本期无判定侧 读者）。 不进任何派生 `ALL` 常量、不进封闭词汇对拍、不进 drift 对账——「登记与呈现」是它 本期的全部射程。
    pub types: Vec<String>,
    /// 声明所在文件（repo 相对、`/` 分隔）
    pub file: String,
    /// 声明所在行（`from` 键行，1 起始；0 = 位置未知）
    pub line: u32,
    /// 声明源区间（占位：当前只消费行号，不消费列区间）
    pub span: Option<SourceSpan>,
}

/// 内联出边的唯一入参形态：`to` + 三态字段（`desc` / `apis` / `types`）+ 动作。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RelationSpec {
    /// 目标元素 FQN
    pub to: String,
    /// 关系说明：`None` 不动、`Some(None)` 删键
    pub desc: Option<String>,
    /// 关系的 apis：`None` 不动、`Some(空集合)` 删键
    pub apis: Option<Vec<String>>,
    /// 关系的 types：`None` 不动、`Some(空集合)` 删键
    pub types: Option<Vec<String>>,
    /// 本条边的动作（缺省 `Upsert`）
    pub action: WriteAction,
}

/// 内联出边四态计数（四者之和恒等于入参 `relations` 长度）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RelationTally {
    /// 新建
    pub created: u64,
    /// 改值
    pub updated: u64,
    /// 删除
    pub deleted: u64,
    /// 值已相同（幂等）
    pub unchanged: u64,
}

/// 一次写回顺带搬迁的块回报（恒在场：零值也写 `{"moved":0,"blocks":[]}`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Reorder {
    /// 搬迁的**块数真值**（元素块 + 关系块；永不截断）
    pub moved: u64,
    /// 各块的首元素 FQN（元素面）/ `from` FQN（关系面），按交付文本序、至多 [`REORDER_BLOCKS_CAP`] 项
    pub blocks: Vec<String>,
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

/// Rust 清单面错误（二态）：TOML 语法错（`Syntax`）与清单语义 / 缺项（`Invalid`）可辨 ——语法错在门禁面转为失败结论，语义错仍归扫描硬失败。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum RustError {
    /// 清单 TOML 语法错（含 EOF 截断）——文案带 repo 相对路径与解析器行列
    Syntax,
    /// 清单语义 / 读取失败（缺 `[package] name` / 无入口 / `members` 非法 / 非法 glob）
    Invalid,
}

/// Rust specifier 解析器（crate 清单 + 模块路径 → 文件表 + 建树期 `unresolved`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RustResolver;

/// 扫描入参（观察根 + 可选文件白名单 + 配置排除 + 取消标志 + 已建好的模型元素表）。 `elements` 由调用方（[`crate::drift::check`]）经 `dto::graph_view` 单点取来后 传入——扫描面 MUST NOT 二次读模型、二次建图（图单点构建纪律）。 `files` 是**扫描范围白名单**（`None` = 全仓，判定面的唯一口径；`Some(list)` = 只扫 清单内的源文件，供 `relation` 的按需事实取样）。它不是第二个模式轴：不进报告、不参与 定级、不由版本控制派生。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanInput {
    /// 观察根（模型与源码同根）
    pub root: String,
    /// 扫描范围白名单（`None` = 全仓）
    pub files: Option<Vec<String>>,
    /// 架构域配置的 `exclude` 追加项（默认约定之外的追加，不替换）
    pub exclude: Vec<String>,
    /// 模型元素表（归属索引构建源）
    pub elements: Vec<ArchiElement>,
    /// 取消标志（枚举与解析循环内轮询） —— 形状留白（`CancelFlag`）
    pub cancel: serde_json::Value,
}

/// 扫描产出（事实面）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanOutcome {
    /// 扫描面事实
    pub report: ArchiScanReport,
    /// 跨元素依赖事实（已剔除同元素内边）
    pub edges: Vec<DependencyEdge>,
}

/// 检索结果（元素 FQN 清单 + 资产路径串）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct SearchOutcome {
    /// 命中元素 FQN（字典序）
    pub element_fqns: Vec<String>,
    /// 命中的资产路径（`path` 非空元素的在盘 `<叶段>.md` ∪ 在盘 `<叶段>.schema.json`， 路径字典序）
    pub doc: Vec<String>,
}

/// 检索范围（封闭三值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum SearchScope {
    /// 只搜元素
    Elements,
    /// 只搜入口文档路径
    Doc,
    /// 两者皆搜
    All,
}

/// 单文件解析契约（关联函数，无接收者）：产出诊断不带文件身份（`file` 留空）， 由聚合层回填该文件的 repo 相对路径。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SourceParser;

/// 源文本字节区间（进程内，不进线面、无 serde）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SourceSpan {
    /// 起始字节偏移
    pub start: u64,
    /// 结束字节偏移
    pub end: u64,
}

/// 一条通配 re-export（`export * from './x'`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct StarExport {
    /// 原文字面量（交给 specifier 解析单点，本模块不解释它）
    pub specifier: String,
    /// `export type * from './x'`：只导出类型含义
    pub type_only: bool,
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

/// 符号在目标语言模块里的含义面（**导出类型轴**，与声明形态 [`ApiSymbolKind`] 正交）。 TS 由导出形态的 AST 判定：`export function` / `export const f = (…) => …` 是 `Value`， `export interface` / `export type` 是 `Type`，class 与 enum 两者兼有；`export type {…}` 的透传经 [`SymbolFace::type_only`] 取交集。Rust 由声明形态判定（函数 `Value`、 struct / enum `Both`、trait / type 别名 `Type`）——语言差异只在取数面，判据侧统一读本轴。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum SymbolFace {
    /// 仅类型含义（`interface` / `type` / trait）
    Type,
    /// 仅值含义（函数 / 非类型导出）
    Value,
    /// 类型与值双含义（class / enum）
    Both,
}

/// TOML 源解析器（[`SourceParser`] 的唯一实现）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TomlParser;

/// TS / JS specifier 解析器（观察根 + 就近 tsconfig 缓存 + 按配置树缓存的 resolver）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TsResolver;

/// 一个顶层 class / interface 声明的继承元数据（只供取数器解析祖先，不是 API 面）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct TypeDecl {
    /// 声明名（class 绑定名 / interface 名；匿名 default class 用 `default`）
    pub name: String,
    /// 声明行（1 起始）
    pub line: u32,
    /// 是否为 interface（同名 interface 声明合并，class 不合并）
    pub is_interface: bool,
    /// class 自身是否声明了构造器（**任意可见性**：`private` / `protected` 也意味着语言 不再补隐式构造器；接口恒 `false`）
    pub declares_constructor: bool,
    /// 实现继承链（`extends`；`implements` 不入——它不提供实现）
    pub ancestors: Vec<Ancestor>,
    /// own 公共成员（函数形态；不含继承成员）
    pub members: Vec<ApiSymbol>,
    /// 该声明只经 `export type { … }` 具名导出对外（继承成员物化同批收窄面； own 符号已在取回时收窄）
    pub type_only: bool,
}

/// 可见性（封闭四值，bootstrap 剪枝的机械判据）。 **词表封闭，本期可判值域按语言分列**：Rust 侧四值全可判（`pub mod` 链 / `pub(crate)` / `#[cfg(test)]` 树 / 由调用方按引用事实降级 `Unused`）；TS 侧**生产面只产 [`Visibility::External`]**（有 `export`），其余三值留白——`Unused` 的降级路径存在但 未接线（见下节），`CrateOnly` / `TestOnly` 的判据都是「谁引用了这个符号」这类跨文件 import 反向事实，而 TS 取数器只吃单文件 AST（`ts::extract_file(file, source)`），结构上 拿不到；将来补齐所需的输入是 `scan` 的 `ImportFact`（specifier + `typeOnly`）与 knip 报告的 files 条目。 **文件名族不得作 proxy**：`.test.` / `.spec.` / `__tests__` / `fixtures` 与引用关系无必然 联系（`foo.test.ts` 可以只被生产代码 import，`foo.ts` 也可只被测试 import），用文件名冒充 `testOnly` 是伪判据，不是近似。 **`unused` 本期生产面不产出（未接线）**：knip 报告未接线（见待决 5 / 12）， [`crate::api::extract::ts::apply_knip_report`] 是**零产品调用者的预留接口**——它的签名与 「`None` 即不降级」语义都已实现，`ts_test` 的五条用例测的是**接口正确性**，不是接线状态。 接线是独立变更（需要确认 knip 报文形态与版本兼容性），MUST NOT 用「已实现」掩盖该留白。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum Visibility {
    /// 跨元素可达（真承诺，保留）
    External,
    /// 仅同 crate 或同元素目录内可达（内部契约，降格保留） TS 侧本期不产出（留白，见枚举 doc）。
    CrateOnly,
    /// 全仓无引用者（伪公共，首选删除）
    Unused,
    /// 仅测试树引用（不进 API） TS 侧本期不产出（留白，见枚举 doc）。
    TestOnly,
}

/// 写面动作（封闭二值）：内联出边的 `action` 与两写工具的顶层 `action` 共用这一份词表。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum WriteAction {
    /// 建或改（缺省）
    Upsert,
    /// 删
    Delete,
}

/// 元素 / 关系计数（本文件 `counts` 与全模型 `model` 共用一形）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WriteCounts {
    /// 元素条数
    pub elements: u64,
    /// 关系条数
    pub relations: u64,
}

/// 计划层产物：待落盘三元组 + 反馈面（`warnings` 恒在场，空数组 = 无异常）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WriteOutcome {
    /// 待落盘产物（绝对路径 + 全文 + 写后哈希）
    pub write: ModelWrite,
    /// 已落盘、未阻断的事实（七条判据的子集；关系写面恒空）
    pub warnings: Vec<EditWarning>,
    /// 实际变化的参数面字段名（空 = 幂等）
    pub changed: Vec<String>,
    /// 本次是否新建（幂等凭据）
    pub created: bool,
    /// 内联出边四态计数
    pub relations: RelationTally,
    /// 写后本文件计数（重解析结果）
    pub counts: WriteCounts,
    /// 全模型计数（前值 ± 本次增量）
    pub model: WriteCounts,
    /// 本次写回顺带搬迁的块（规范化所报；零值形态 `{"moved":0,"blocks":[]}` 恒在场）
    pub reordered: Reorder,
}

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type IsIdentifier = fn(&str) -> bool;
pub type IsFqn = fn(&str) -> bool;
pub type Resolve = fn(&str, ResolveInput) -> Result<ResolveReport, String>;
pub type EdgeFacts = fn(&str, &str, &str) -> Result<PairFacts, String>;
pub type TraceExpand = fn(&str, ExpandRequest) -> Result<ExpandReport, String>;
pub type TracePath = fn(&str, PathRequest) -> Result<PathReport, String>;
pub type TraceSubtree = fn(&str, SubtreeRequest) -> Result<SubtreeReport, String>;
pub type TraceEdge = fn(&str, EdgeRequest) -> Result<EdgeReport, String>;
pub type LoadConfig = fn(&str, &[String]) -> Result<CheckConfig, String>;
pub type DriftFixScope = fn(ArchiDriftKind) -> FixScope;
pub type ApiFixScope = fn(ArchiApiFindingKind) -> FixScope;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: IsIdentifier = super::is_identifier;
const _: IsFqn = super::is_fqn;
const _: Resolve = super::resolve;
const _: EdgeFacts = super::edge_facts;
const _: TraceExpand = super::trace_expand;
const _: TracePath = super::trace_path;
const _: TraceSubtree = super::trace_subtree;
const _: TraceEdge = super::trace_edge;
const _: LoadConfig = super::load_config;
const _: DriftFixScope = super::drift_fix_scope;
const _: ApiFixScope = super::api_fix_scope;
