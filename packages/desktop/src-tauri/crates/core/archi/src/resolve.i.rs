// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi.Resolve 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/resolve.rs 写 `#[path = "resolve.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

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

/// 资产的在盘事实：`applicable = false`（`composite` 或无 `path`）时各段恒「无路径、不在盘」，调用方 MUST NOT 把它读成缺口。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveAssets {
    /// 该元素是否承载契约资产。
    pub applicable: bool,
    /// 模块文档。
    pub doc: ResolveAsset,
    /// 协议文件。
    pub protocol: ResolveAsset,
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

/// 资产落点按三类分组：`model` 是模型声明文件（可多条），其余按元素派生。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ResolveAssetFiles {
    /// 模型声明文件。
    pub model: Vec<ResolveAssetFile>,
    /// 模块文档落点。
    pub doc: Vec<ResolveAssetFile>,
    /// 协议文件落点。
    pub protocol: Vec<ResolveAssetFile>,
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

/// 缺口五类（事实数组，零政策位）：每类是该类的元素 FQN 或文件路径，空数组即该类无缺口。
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
    /// 应有协议地址而协议文件不在盘的元素。
    pub protocols: Vec<String>,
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

#[allow(dead_code, async_fn_in_trait)]
trait Ops {
    /// 坐标切片：把文件 / 目录 / 元素 FQN 翻成「归谁管、这块目录里有哪些模块、三份资产在不在盘、缺什么、资产落在哪、邻居汇总组是谁」。零解析零扫代码：不读 schema 内容、不读文档正文、不遍历目录树（`includeFiles` 才读元素 `path` 下的源文件清单）。空模型合法（全部归属为 `null` 并进 `gaps.unowned`），只有模型结构错与三组坐标全空才拒绝。超上限一律截断并以 `coverage.truncated` 留痕，MUST NOT 以半截结果静默收敛。
    fn resolve(root: &str, input: ResolveInput) -> Result<ResolveReport, String> {
        super::resolve(root, input)
    }
}

impl Ops for () {}
