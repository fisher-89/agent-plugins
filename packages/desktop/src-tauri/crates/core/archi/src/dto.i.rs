// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi.Dto 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/dto.rs 写 `#[path = "dto.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 协议格式与孤儿的出线事实（`archi_api_check` 出参）。
///
/// 两列合起来恰是「盘上协议与 TOML 收录集对不对得上」的完整清单；元素为 repo 相对
/// POSIX 串（经 `api::display` 单点产出，MUST NOT 在命令层或前端另归一）。协议缺失
/// 不进任何列（归判据 `apiMissing`），`orphaned` 不删只报。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiApiCheck {
    /// 生成载元（`api::meta()` 投影）
    pub meta: ArchiApiMeta,
    /// 头注释块过旧 / 未刷（`format_source(原文) != 原文`）
    pub unformatted: Vec<String>,
    /// 孤儿协议（盘上命名符合 `.i.*` 判据、不在 TOML 收录集；不删只报）
    pub orphaned: Vec<String>,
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

/// 两条路径的线面投影（并列字段，**投影只报文件在案事实**）：
///
/// - `contractPath` = **文档**（`<archi_models_dir>/<分层目录…>/<叶段>.md`，理由）；
/// - `apiPath` = **协议**（实现入口同级 `<入口主干>.i.<ext>` 或模型 `api` 给出的显式
///   地址）——**在盘才给串**。
///
/// 两字段**各自独立**、各自在盘才出串。`api` 是否「承诺协议」由 [`ArchiElement::api`]
/// 唯一持有（三态）；`apiPath` 非 `null` ⟺ 协议文件在盘。该字段 MUST NOT 回写模型字段
/// （模型存的是意图，投影报的是事实），MUST NOT 承载协议正文。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiApiRef {
    /// **文档**（`<archi_models_dir>/<分层目录…>/<叶段>.md`）的 repo 相对路径
    pub contract_path: Option<String>,
    /// **协议**（`.i.rs` / `.i.ts`，手写真相）的 repo 相对路径；不在盘 / 无协议地址 ⇒ `null`
    pub api_path: Option<String>,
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

/// 结构诊断种类（封闭十四值：parser 免费五 + parse 自实现一 + graph 自实现八；线格式 camelCase）。 类型名带 `Archi` 前缀是**线面约束**：specta 的类型注册表按裸类型名唯一，工作区 配置侧已有同名的 `DiagnosticKind`（两侧同名为注册冲突），故本枚举的导出名带 前缀；进程内仍以 [`DiagnosticKind`] 别名引用。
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
    /// `path` / `entry` / `api` 声明的地址不在该元素 `path` 覆盖范围内（I4；message 必点名字段）
    OutsidePath,
    /// 同一归一路径 / 同一入口 / 同一协议地址被两个元素声明（I7 + I8 + I9）
    DuplicatePath,
    /// 单文件元素表 > 1（「每元素一份 toml」的机械判据；位置取第 2 个元素表头，message 列全部 FQN）
    MultipleElementsInFile,
    /// 元素 FQN ≠ 路径派生 FQN（`element.file` ≠ `<archi_models_rel_dir>/<dir_segments>/<leaf_name>.toml`；单段 FQN 期望 `models/<FQN>.toml`）
    MisfiledElement,
    /// `relation.file` ≠ `from` 元素声明文件（出边归属 = `from` 元素所在文件；`from` 缺席归 `unknownReference`，跳过）
    RelationNotOwned,
}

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
    /// 协议地址指针（模型字段的拷贝、三态：`null` = 省略由 `entry` 派生 / `"none"` =
    /// 显式标记尚未定义 i 文件 / 路径 = 显式协议地址；协议正文不进模型）
    pub api: Option<String>,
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
    /// 协议地址指针（模型字段的拷贝、三态）
    pub api: Option<String>,
    /// 一行摘要
    pub summary: Option<String>,
    /// `path` 面是否有值（`path` 数组非空；纯投影——不补默认值、不替模型兜底）。 字段不省略：一次无参调用即可判出「谁缺 `path`」。
    pub has_path: bool,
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

/// 接口资产：**协议文件**的声明名摘要与一句话判读（**零 content**）。
///
/// 四个名字数组即定义（来源 = 协议声明集）：`ops` = `pub trait Ops` 的方法 /
/// `export declare function|const`、`classes` = `export declare class`、`types` =
/// `pub struct/enum/type` / `export interface|type`、`reexports` = 协议 reexport
/// （`pub use …::X;` / `export type { X } from './y.i'`）。整读协议文件会灌爆上下文，且
/// 键名已够定位。`reexportedAs` 是父链上的一跳再导出别名（只扫本元素 FQN 的父链、不扫
/// 全仓、不做不动点）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiInterfaceAsset {
    /// 接口定义文件的 repo 相对路径（派生不出路径时为 `null`）
    pub path: Option<String>,
    /// 文件是否在盘（`false` 时四数组为空、`bytes = 0`）
    pub present: bool,
    /// 文件字节数（不在盘 ⇒ `0`）
    pub bytes: u64,
    /// 操作名（`pub trait Ops` 方法 / `export declare function|const`；去重、字典序）
    pub ops: Vec<String>,
    /// class 名（`export declare class`；去重、字典序）
    pub classes: Vec<String>,
    /// 类型名（`pub struct/enum/type` / `export interface|type`；去重、字典序）
    pub types: Vec<String>,
    /// 协议 reexport 名（`pub use …::X;` / `export type { X } from './y.i'`）
    pub reexports: Vec<String>,
    /// 一句话判读（`abstract` 是 Rust 保留字，故字段名带后缀、线格式由 `rename` 出线）
    pub r#abstract: String,
    /// 一跳再导出别名（只扫本元素 FQN 的父链：祖先协议文件的 reexport 带别名者；不扫全仓、不做不动点；`present = false` 时为空数组）
    pub reexported_as: Vec<ArchiReexportAlias>,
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

/// 汇总组（`ArchiModulePage.rollup` 的值位容器）：出 / 入向各一串，组序按对端 FQN 字典序。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiModuleRollup {
    /// 出向汇总组（T 内指向 T 外按 `to` 归组）。
    pub outgoing: Vec<ArchiRollupGroup>,
    /// 入向汇总组（T 外指向 T 内按 `from` 归组）。
    pub incoming: Vec<ArchiRollupGroup>,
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

/// 汇总组的贡献叶子边（`ArchiRollupGroup.edges` 的值位容器）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiRollupEdge {
    /// 贡献叶子边的起点元素 FQN。
    pub from: String,
    /// 贡献叶子边的终点元素 FQN。
    pub to: String,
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

/// 结构诊断种类（进程内名）：`pub use ArchiDiagnosticKind as DiagnosticKind` 的别名——与 `ArchiDiagnosticKind` 同一枚举（形状读 `$defs.ArchiDiagnosticKind`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticKind;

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

/// 入口解析缺席的两态（封闭二值；线格式小写词）：`undeclared` = 未声明（设计阶段， 由 `apiEntryMissing` 报）、`disabled` = 模型写了 `entry = "none"`（明说无入口，零判据）。 它是**合法缺席**的语义携带者：`ArchiResolvedEntry.absence` 只在入口不可用时非空， MUST NOT 与 `problem`（不可用成因）混用——「没有门」与「门坏了」是两个事实。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum EntryAbsence {
    /// 未声明 `entry`（设计阶段；`apiEntryMissing` 一条 warn）
    Undeclared,
    /// 模型写了 `entry = "none"`（明说无入口，合法的终态）
    Disabled,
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

/// 节点标记（封闭两值；结构错不入标记——结构错一律停摆）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum NodeMark {
    /// 正常（⚪）
    None,
    /// 存在未兑现声明（🟡）
    Unfulfilled,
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

#[allow(dead_code, async_fn_in_trait)]
trait Ops {}

impl Ops for () {}
