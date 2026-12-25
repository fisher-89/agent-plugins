// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi.Drift 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/drift/mod.rs 写 `#[path = "mod.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use crate::dto::api_gen::ArchiDiagnostic;
use serde::{Deserialize, Serialize};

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

/// 接口判据种类（封闭十二值；线格式 camelCase）。**本变更换面**：`apiMissing` 换面为「应有协议地址而 i 文件不在盘」、`apiUnfulfilled` 承接旧「有约定无兑现」；另增 `protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` 三值；旧 schema 侧三值随面退役。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ArchiApiFindingKind {
    /// 元素根路径下既无生成物也无实现入口（结构前提失效）
    ApiEntryMissing,
    /// 有约定无兑现（协议声明的 op / 类型在代码里没有）
    ApiUnfulfilled,
    /// 代码有 `external` 面但协议未声明（完备性判据，恒 `warn`）
    ApiUndeclared,
    /// 留白与其反面矛盾（`api = "none"` 而 i 文件在盘）
    ApiUnexpected,
    /// 父协议与子元素协议的类型名交集非空
    ApiShadowing,
    /// 嵌套元素父子分属不同 crate
    ApiNestedCrossCrate,
    /// 关系 `apis` / `types` 的名字不在目标元素协议的公共导出面
    ApiRelationMismatch,
    /// 文档未就位（单成因）：派生的 `<archi_models_dir>/<分层目录…>/<叶段>.md` 不在盘，**与 `api` 状态、`doc` 字段都无关**
    DocMissing,
    /// 应有协议地址而 i 文件不在盘（`api` 省略 / 显式路径 ⇒ 派生地址，文件缺席）
    ApiMissing,
    /// 协议 `use` / `import` 指向非协议文件（跨元素纪律）
    ProtocolForeignDep,
    /// 协议 `use` 到的名字不在目标元素 relation 的 `apis ∪ types` 里
    ProtocolUndeclaredDep,
    /// 协议未接线 / 缺见证（S1 / S2 / S3 软性继承链；恒 `warn`）
    ProtocolUnlinked,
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
    /// 协议文件（`<入口主干>.i.rs` / `.i.ts`，手写真相）
    Api,
    /// 模块文档（`<叶段>.md`）
    Doc,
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

/// 被排除的文件（逐条留痕，MUST NOT 静默丢弃）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiExcludedFile {
    /// 被排除文件（repo 相对 POSIX）
    pub file: String,
    /// 命中的具体 glob 规则原文
    pub rule: String,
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

/// 看护配置错误面（二态）：JSON 语法错（`Syntax`）与语义 / 形态错（`Invalid`）可辨—— 语法错在门禁面转为失败结论（可反馈修复），语义错仍按配置非法中止。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ConfigError {
    /// 配置文件 JSON 语法错（含 EOF 截断）——文案带路径与解析器行列
    Syntax,
    /// 配置语义 / 形态非法（未知键 / 锚点形态违例 / `checks` 缺失或为空 / 未知检查项 / 形态 × 检查项不匹配 / `reason` 缺失或空白 / 非法条目 / 读取失败）
    Invalid,
}

/// 一次判定所需的元素级事实（构建后只读）。 `with_code` / `unresolved` 是 FQN 集合；`unresolved_notes` 保留命中成因（`file： message`），供判据的降级文案点名——契约要求「`message` SHALL 点名命中的 file / message」，而集合本身写不出这句。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ElementFacts;

/// 处置落点的层（封闭二值，纯进程内枚举）：[`FixScope::layer`] 的值域，也是反馈文本的 **段序**（`ALL` 的顺序即 `FIX_HINT` 的行序，拓扑段恒在前）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum FixTarget {
    /// 拓扑层（元素 / `kind` / 层级 / 关系）
    Topology,
    /// 登记层（`apis` / `path` / `entry` / 接口定义 / 文档）
    Registry,
}

/// 架构漂移报告（`drift` 模块的短名出口）：`pub use ArchiDriftReport as Report` 的别名——与 `ArchiDriftReport` 同一类型（形状读 `$defs.ArchiDriftReport`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Report;

#[allow(dead_code, async_fn_in_trait)]
trait Ops {
    /// 看护配置唯一读面：读 `<archi_dir>/config.json` 并校验——文件缺失即空配置（零豁免、零报错，冷启动合法起点）；`ignore` 条目按两级锚点二选一（`element` 或 `from` + `to`，混写与残缺一律拒绝）、`checks` 必填非空（21 值封闭词表，形态 × 检查项 arity 必须匹配；未知值并列全部合法值）、`reason` 必填非空白、锚点须为模型内元素 FQN（`known` 给出全集）；旧第三键 `pathRules` 与一切未知键一律拒绝。任何一条非法即整份拒绝（文案点名第 N 条），调用方 MUST NOT 以空配置掩盖配置写坏。
    fn load_config(root: &str, known: &[String]) -> Result<CheckConfig, String> {
        super::config::load_config(root, known)
    }

    /// 漂移判据 → 处置对象：把一条漂移条目的 `kind` 映射到「这条判据该改哪个对象」（`FixScope` 九值）。处置层（拓扑 / 登记）由 `FixScope::layer` 派生，调用方 MUST NOT 按报告的桶推断落点；映射按字段归属定档——`unfulfilledDeclaration` 与 `unusedDeclaration` 是 P3 对偶却分属两层。纯函数，零失败面。
    fn drift_fix_scope(kind: ArchiDriftKind) -> FixScope {
        super::report::drift_fix_scope(kind)
    }

    /// 契约判据 → 处置对象：把一条契约判据的 `kind` 映射到「这条判据该改哪个对象」（`FixScope` 九值）。按字段归属定档而非按事实位置：`apiUnfulfilled` 的事实虽在代码里，处置却可能只是补协议，故归 `Api`；`apiRelationMismatch` 与 `protocolUndeclaredDep` 的事实是模型关系的 `apis` / `types` 名字集，归 `RelationApis`。纯函数，零失败面。
    fn api_fix_scope(kind: ArchiApiFindingKind) -> FixScope {
        super::report::api_fix_scope(kind)
    }
}

impl Ops for () {}
