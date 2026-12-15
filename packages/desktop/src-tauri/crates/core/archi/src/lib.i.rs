// 生成于 archi-api 0.1.0 · common.json@sha256:1f8f0ec14abb —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};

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
    /// 一跳邻居。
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

/// 一跳邻居：只出直接对端，多跳影响面归拓扑面；每侧超上限即截断并置 `truncated`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveNeighbors {
    /// 出边对端（我依赖谁）。
    pub depends_on: Vec<ResolveNeighbor>,
    /// 入边对端（谁依赖我）。
    pub depended_by: Vec<ResolveNeighbor>,
    /// 是否因每侧上限被截断。
    pub truncated: bool,
}

/// 邻居对端（出 / 入同形）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveNeighbor {
    /// 对端元素 FQN。
    pub target: String,
    /// 关系说明；模型未写为 `null`。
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
