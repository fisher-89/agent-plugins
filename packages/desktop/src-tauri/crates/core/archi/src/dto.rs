use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::graph::{subtree_rollup, subtree_slice, ModelGraph, SubtreeRollup, SubtreeSlice};
use crate::model::{Diagnostic, Element, Model, Relation};
use crate::parse;
use crate::{diff, search, suggest};

// ---------------------------------------------------------------------------
// 封闭词汇（十枚举，词汇单点）
// ---------------------------------------------------------------------------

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

impl ElementKind {
    /// 线格式小写词。
    pub fn as_str(self) -> &'static str {
        match self {
            ElementKind::Package => "package",
            ElementKind::Module => "module",
            ElementKind::Composite => "composite",
        }
    }

    /// 全部合法值（清单单点：工具描述从同一份词表派生，不另抄一份字面量）。
    pub const ALL: [ElementKind; 3] = [
        ElementKind::Package,
        ElementKind::Module,
        ElementKind::Composite,
    ];

    /// `path` 是否必填（`package` / `module`；`composite` 空 `path` 是标准形态）。
    ///
    /// 这是「`path` 缺失算不算缺口」的**唯一判据**：`drift` 的 `noPath` 与
    /// `resolve` 的 `gaps.paths` 共用它，MUST NOT 各写一份 `matches!`。
    ///
    /// **crate 内面**：枚举不是 class，契约的 op 没有 by-value `self` 位。
    pub(crate) fn requires_path(self) -> bool {
        matches!(self, ElementKind::Package | ElementKind::Module)
    }

    /// `path` 的基数上界是否可多于一条（`package` 至多一条包根，其余可多条）。
    ///
    /// `parse::validate_path` 的基数判据（纯重构的单一来源）。**crate 内面**（同上）。
    pub(crate) fn allows_multiple_paths(self) -> bool {
        !matches!(self, ElementKind::Package)
    }
}

/// 接口承诺开关（封闭二值；缺省 `Declared`）。
///
/// 语义：`declared` = 本模块承诺有公共接口面（缺省）、`none` = 显式声明本模块
/// 无 API。它是元素的**属性**而非协议正文——签名 / 符号 / 接口定义 MUST NOT 出现在
/// 模型里（接口权威在同目录的 `<叶段>.schema.json`，本枚举只是状态指针）。
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type,
)]
#[serde(rename_all = "lowercase")]
pub enum ApiStatus {
    /// 承诺有接口面（缺省）
    #[default]
    Declared,
    /// 显式声明本模块无 API
    None,
}

impl ApiStatus {
    /// 线格式小写词。
    pub fn as_str(self) -> &'static str {
        match self {
            ApiStatus::Declared => "declared",
            ApiStatus::None => "none",
        }
    }

    /// 全部合法值（清单单点：全量常量 = 知识文本 `api` 字段行与语料对拍的唯一派生源）。新增
    /// 变体必须同补本常量（长度即红灯），MUST NOT 在消费侧手抄一份词表字面量。
    pub const ALL: [ApiStatus; 2] = [ApiStatus::Declared, ApiStatus::None];
}

/// 结构诊断种类（封闭十一值：parser 免费五 + 自实现六；线格式 camelCase）。
///
/// 类型名带 `Archi` 前缀是**线面约束**：specta 的类型注册表按裸类型名唯一，工作区
/// 配置侧已有同名的 `DiagnosticKind`（两侧同名为注册冲突），故本枚举的导出名带
/// 前缀；进程内仍以 [`DiagnosticKind`] 别名引用。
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

/// 进程内词汇名（线面导出名为 `ArchiDiagnosticKind`，见其 doc）。
pub use ArchiDiagnosticKind as DiagnosticKind;

impl ArchiDiagnosticKind {
    /// 线格式 camelCase 词。
    pub fn as_str(self) -> &'static str {
        match self {
            DiagnosticKind::SyntaxError => "syntaxError",
            DiagnosticKind::MissingField => "missingField",
            DiagnosticKind::InvalidValue => "invalidValue",
            DiagnosticKind::UnknownField => "unknownField",
            DiagnosticKind::DuplicateElement => "duplicateElement",
            DiagnosticKind::Cycle => "cycle",
            DiagnosticKind::DependsOnAncestor => "dependsOnAncestor",
            DiagnosticKind::UnknownReference => "unknownReference",
            DiagnosticKind::OrphanHierarchy => "orphanHierarchy",
            DiagnosticKind::EntryOutsidePath => "entryOutsidePath",
            DiagnosticKind::DuplicatePath => "duplicatePath",
        }
    }

    /// 全部合法值（清单单点：全量常量 = 语料对拍的唯一派生源；知识文本不列
    /// 诊断全量词）。新增
    /// 变体必须同补本常量（长度即红灯），MUST NOT 在消费侧手抄一份词表字面量。
    pub const ALL: [DiagnosticKind; 11] = [
        DiagnosticKind::SyntaxError,
        DiagnosticKind::MissingField,
        DiagnosticKind::InvalidValue,
        DiagnosticKind::UnknownField,
        DiagnosticKind::DuplicateElement,
        DiagnosticKind::Cycle,
        DiagnosticKind::DependsOnAncestor,
        DiagnosticKind::UnknownReference,
        DiagnosticKind::OrphanHierarchy,
        DiagnosticKind::EntryOutsidePath,
        DiagnosticKind::DuplicatePath,
    ];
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

/// 节点标记（封闭两值；结构错不入标记——结构错一律停摆）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum NodeMark {
    /// 正常（⚪）
    None,
    /// 存在未兑现声明（🟡）
    Unfulfilled,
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

impl FileEntryKind {
    /// 线格式小写词。
    pub fn as_str(self) -> &'static str {
        match self {
            FileEntryKind::Dir => "dir",
            FileEntryKind::File => "file",
        }
    }

    /// 全部合法值（清单单点：新增变体必须同补本常量，长度即红灯）。
    pub const ALL: [FileEntryKind; 2] = [FileEntryKind::Dir, FileEntryKind::File];
}

/// 文件树节点的归属标记（封闭四值；优先级单值
/// `elementRoot > member > containsElements > none`）。
///
/// 与画布节点标记 [`NodeMark`] **同名不同义、MUST NOT 复用**：后者归画布节点、生命
/// 周期在漂移报告；本词表只表达归属，MUST NOT 承载漂移违例 / 门禁 / 契约状态，且
/// MUST NOT 进「模型面词汇对拍」（三面锚定模型词汇，另一条生命周期）。
///
/// 「多归属」值已退役：同根 / 同入口的模型在装载期停摆（`duplicatePath`），归属面因此
/// 只剩单值，第三个值没有生产者。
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

impl FileTreeMark {
    /// 线格式 camelCase 词。
    pub fn as_str(self) -> &'static str {
        match self {
            FileTreeMark::ElementRoot => "elementRoot",
            FileTreeMark::Member => "member",
            FileTreeMark::ContainsElements => "containsElements",
            FileTreeMark::None => "none",
        }
    }

    /// 全部合法值（清单单点：新增变体必须同补本常量，长度即红灯）。
    pub const ALL: [FileTreeMark; 4] = [
        FileTreeMark::ElementRoot,
        FileTreeMark::Member,
        FileTreeMark::ContainsElements,
        FileTreeMark::None,
    ];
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

impl SearchScope {
    /// 线格式词 → 枚举（其余值 `Err` 并列出合法值）。
    pub fn parse(raw: &str) -> Result<SearchScope, String> {
        match raw {
            "elements" => Ok(SearchScope::Elements),
            "doc" => Ok(SearchScope::Doc),
            "all" => Ok(SearchScope::All),
            other => Err(format!(
                "非法 scope: {other}（合法值：elements / doc / all）"
            )),
        }
    }
}

// ---------------------------------------------------------------------------
// 线面 DTO（specta::Type → bindings.ts）
// ---------------------------------------------------------------------------

/// 接口状态与三条路径的线面投影（并列字段，**投影只报文件在案事实**）：
///
/// - `status` = **接口文件在案**（`declared` ⟺ `<叶段>.schema.json` 在盘；`none` 否则）；
/// - 三条路径**各自独立**：`contractPath` 是文档（`<叶段>.md`，理由）、`schemaPath` 是
///   接口（`<叶段>.schema.json`，手写真相）、`generatedPath` 是生成物（`.i.rs` /
///   `.i.ts`）——各自在盘才出串（生成物有可用入口即给串，即便尚未生成）。
///
/// 该字段 MUST NOT 回写模型字段（模型存的是意图，投影报的是事实——「`declared`
/// 而文件缺失」是迁移期主形态，不得被投影抹平），MUST NOT 承载协议正文。
/// **字段名 `contract_path` 是文档路径**（历史命名）：名字不改以免动 IPC 形状，
/// 语义以本 doc 为准，改名留清理轮。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiApiRef {
    /// 接口状态（接口文件在案事实）
    pub status: ApiStatus,
    /// **文档**（`<archi_models_dir>/<分层目录…>/<叶段>.md`）的 repo 相对路径
    pub contract_path: Option<String>,
    /// **接口**（同目录 `<叶段>.schema.json`，手写真相而非生成物）的 repo 相对路径
    pub schema_path: Option<String>,
    /// 元素生成物（实现入口同级的 `<入口主干>.i.rs` / `<入口主干>.i.ts`）的 repo 相对
    /// 路径；无可用入口（`Absent` / `Invalid`）⇒ `null`
    pub generated_path: Option<String>,
}

/// 画布数据（停摆判据 = `diagnostics` 非空；停摆态 `elements` / `relations` 恒空）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiGraph {
    /// 元素（FQN 字典序；停摆态为空数组）
    pub elements: Vec<ArchiElement>,
    /// 关系（`(from, to)` 字典序；停摆态为空数组）
    pub relations: Vec<ArchiRelation>,
    /// 结构诊断（非空即停摆）
    pub diagnostics: Vec<ArchiDiagnostic>,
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

/// 生成载元的出线形态（`ArchiApiCheck.meta`）。
///
/// 只两项：`ApiMeta` 的 `schemaUri` / `common` 规则表 MUST NOT
/// 出线（前端不消费，出线等于把内部载元变成协议面）。`commonDigest` 出**全量**
/// `sha256:<hex>`——截断只发生在生成物文本（`api::short_digest`），面板自行截断显示。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiApiMeta {
    /// 生成器 crate 版本（`CARGO_PKG_VERSION`）
    pub tool_version: String,
    /// 映射规则资产摘要（全量 `sha256:<hex>`）
    pub common_digest: String,
}

/// 生成物新鲜度的出线事实（`archi_api_check` 出参）。
///
/// 三类差异合起来恰是「点生成会写什么」的完整清单；三列元素为 repo 相对 POSIX
/// 串（经 `api::display` 单点产出，MUST NOT 在命令层或前端另归一）。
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

/// 生成物写盘结果（`archi_api_generate` 出参）。
///
/// `written` = 本次实际写入（新创建或内容变化）；`unchanged` = 应生成且盘上已一致
/// （本次零写入、mtime 不动）。两者不交叠；生成从不删文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiApiWriteOutcome {
    /// 本次实际写入的生成物（repo 相对 POSIX 串）
    pub written: Vec<String>,
    /// 应生成且盘上已一致的生成物（repo 相对 POSIX 串）
    pub unchanged: Vec<String>,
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
    /// 接口承诺开关（模型字段的拷贝；协议正文不进模型）
    pub api: ApiStatus,
    /// 实现入口指针（模型字段的拷贝；线格式 `entry`，缺省 `null`，**显式字段不省略**
    /// ——与「投影不补默认值」同款）
    pub entry: Option<String>,
    /// 入口文档指针（模型字段的拷贝；单值，仅 `api = none` 元素有值；`declared` 的
    /// 入口文档由派生 `contract_path` 给出）
    pub doc: Option<String>,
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
    /// 依赖 API 名清单（模型字段的投影拷贝、**字段不省略**、顺序按模型原文；空数组
    /// = 未声明 API 粒度）。画布据此在点开前呈现声明清单，零额外取数
    pub apis: Vec<String>,
    /// 依赖类型 / 定义名清单（模型字段的投影拷贝、**字段不省略**、顺序按模型原文；
    /// 空数组 = 未声明类型粒度）。与 [`Self::apis`] 互不充抵：画布的线形只看这两张
    /// 清单，面板的「声明类型」段也直接从这里读，零额外取数
    pub types: Vec<String>,
}

/// 结构诊断投影（`line == 0` 表示位置未知）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDiagnostic {
    /// 诊断种类
    pub kind: DiagnosticKind,
    /// 原文文案（parser 面原样含行 / 列 / 片段 / caret）
    pub message: String,
    /// 所在文件（repo 相对）
    pub file: String,
    /// 所在行（1 起始；0 = 位置未知）
    pub line: u32,
    /// 所在列（1 起始；未知即 `null`）
    pub column: Option<u32>,
}

/// 元素薄条目（`archi_search` 的检索条目 / 候选与画像面的公共投影；`module_overview`
/// 退役后不存在「省略元素即看全量薄概览」的形态）。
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
    /// `path` 面是否有值（`path` 数组非空；纯投影——不补默认值、不替模型兜底）。
    /// 字段不省略：一次无参调用即可判出「谁缺 `path`」。
    pub has_path: bool,
}

/// 入口解析缺席的两态（封闭二值；线格式小写词）：`undeclared` = 未声明（设计阶段，
/// 由 `apiEntryMissing` 报）、`disabled` = 模型写了 `entry = "none"`（明说无入口，零判据）。
///
/// 它是**合法缺席**的语义携带者：`ArchiResolvedEntry.absence` 只在入口不可用时非空，
/// MUST NOT 与 `problem`（不可用成因）混用——「没有门」与「门坏了」是两个事实。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum EntryAbsence {
    /// 未声明 `entry`（设计阶段；`apiEntryMissing` 一条 warn）
    Undeclared,
    /// 模型写了 `entry = "none"`（明说无入口，合法的终态）
    Disabled,
}

impl EntryAbsence {
    /// 线格式小写词。
    pub fn as_str(self) -> &'static str {
        match self {
            EntryAbsence::Undeclared => "undeclared",
            EntryAbsence::Disabled => "disabled",
        }
    }

    /// 全部合法值（清单单点：新增变体必须同补本常量，长度即红灯）。
    pub const ALL: [EntryAbsence; 2] = [EntryAbsence::Undeclared, EntryAbsence::Disabled];
}

/// 入口解析结果（`resolvedEntry`；三字段皆不省略）。
///
/// 判据单点在 `api::paths::entry_state`；`EntryForm`（crate / subdir / single-file）
/// 不出线——本类型只回答「入口在哪、缺席是哪种、为什么不可用」，形态位无消费方。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiResolvedEntry {
    /// repo 相对 POSIX 入口路径（不可用 / 缺席时 `null`）
    pub path: Option<String>,
    /// 合法缺席的两态（未声明 / 明说无入口；有值或不可用时 `null`）
    pub absence: Option<EntryAbsence>,
    /// 不可用的人读成因（可用 / 缺席时 `null`）
    pub problem: Option<String>,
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

/// 入向汇总组（`dependedBy` 条目）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDependedBy {
    /// 依赖方元素 FQN
    pub source: String,
    /// 关系说明
    pub description: Option<String>,
}

/// 模块三份资产的结构面（`assets`）：三段各自 `present`，**MUST NOT 全或全无**。
///
/// 旧的三路径全或无投影把「三份资产各自的存在事实」压成一个开关；这里每段独立回答自己
/// 在不在盘、有多大、该读什么。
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

/// 拓扑资产：元素在模型里的声明位置与出入汇总组数（整棵子树口径；键名 `in` 是 Rust
/// 关键字，故字段名带后缀、线格式由 `rename` 出线）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiTopologyAsset {
    /// 元素声明所在文件（repo 相对 POSIX，即 `element.modelFile`）
    pub file: String,
    /// 元素声明所在行（1 起始，即 `element.modelLine`）
    pub line: u32,
    /// 出向汇总组数（整棵子树口径：T 内指向 T 外按目标归组）
    pub out: usize,
    /// 入向汇总组数（整棵子树口径：T 外指向 T 内按来源归组）
    #[serde(rename = "in")]
    pub in_degree: usize,
}

/// 接口资产：`<叶段>.schema.json` 的键名摘要、形状分布与一句话判读（**零 content**）。
///
/// 四个名字数组即定义：`ops` = 带 `x-function` 的 `properties` 键 ∨ op reexport 键
/// （`properties.<k>` 带外部 op 指针者，`is_op_reexport` 共享判据）、`classes` = 带
/// `x-class` 的条目键（顶层内联与 `$defs` 两处）、`types` = `$defs` 本地定义键、
/// `reexports` = 透传条目键（含 `$ref` 且其余键 ⊆ 注记集）。整读接口文件会灌爆上下文，
/// 且键名已够定位。`categories` 是同一次 `$defs` 遍历内的形状分布（`reexport` / `class` /
/// `enum` / `variant` / `scalar` / `object` / `array` / `map`，零值键可省）。`reexportedAs`
/// 是父链上的一跳
/// 再导出别名（只扫本元素 FQN 的父链、不扫全仓、不做不动点）。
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
    pub categories: BTreeMap<String, usize>,
    /// 一句话判读（`abstract` 是 Rust 保留字，故字段名带后缀、线格式由 `rename` 出线）
    #[serde(rename = "abstract")]
    pub abstract_note: String,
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

/// 文档资产：`<叶段>.md` 的段名与体量（**零正文**）。
///
/// 文档无结构（段名任意），故只报段名让调用方判断「要不要整读」；正文一律用 `read` 取。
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

/// 接口面一句话判读的静态常量（`assets.interface.abstract` 的六形态，优先级见
/// [`interface_asset`]）。
const INTERFACE_UNREADABLE: &str = "接口文件不可解析（用 `archi_check` 看诊断）";
/// 接口面留白（schema 在盘、无 op 无类型）。
const INTERFACE_BLANK: &str = "接口面留白（schema 在盘且无 op / 无类型）";
/// 接口面未写（schema 不在盘）。
const INTERFACE_ABSENT: &str = "接口未写（`.schema.json` 不在盘）";
/// 只声明了操作。
const INTERFACE_OPS_ONLY: &str = "只有操作";
/// 只声明了类型。
const INTERFACE_TYPES_ONLY: &str = "只有类型";
/// 操作与类型都有。
const INTERFACE_BOTH: &str = "既有操作也有类型";
/// 含透传 alias。
const INTERFACE_REEXPORTS: &str = "含透传";

/// `archi_detail` 的读法指引（**静态常量**，零变量插值）：写在响应里而不是 prompt 里——
/// 这段话写进 prompt 会被 `AGENT.md` 的体量淹没，写进返回值才在调用点生效。
const READING: &str = "理解本模块已足够：拓扑看 file/line 与出入边、接口看 `assets.interface` 的键名、文档看 `assets.doc` 的段名。文档正文用 `read` 整读（文档无结构，MUST NOT 用 `grep` / `offset` 拼凑）。接口不必整读：键名即定义，需要细节时直接读 `.schema.json` 的相关片段。";

/// 拓扑资产装配（零额外读盘：`file` / `line` 与出入汇总组数都在手）。
fn topology_asset(element: &Element, rollup: &SubtreeRollup) -> ArchiTopologyAsset {
    ArchiTopologyAsset {
        file: element.file.clone(),
        line: element.line,
        out: rollup.outgoing.len(),
        in_degree: rollup.incoming.len(),
    }
}

/// 接口资产装配：只读 `<叶段>.schema.json` 的**键名**与体量。
///
/// **坏 JSON 不 `Err`**（D-9）：`archi_detail` 是定位 / 导航面，坏文件不能让 agent 连拓扑都
/// 看不见——`present = true`、`bytes` 照实、三数组为空、`abstract` 指向 `archi_check` 的
/// `apiWarnings`。报告面（`findings` / `drift`）仍 `ApiError` 停摆，不产半真报告。
fn interface_asset(
    root: &Path,
    fqn: &str,
    aliases: Vec<ArchiReexportAlias>,
) -> ArchiInterfaceAsset {
    let path = crate::api::paths::schema_path(root, fqn);
    let present = path.as_ref().is_some_and(|path| path.is_file());
    let display = path.as_ref().map(|path| crate::api::display(root, path));
    if !present {
        return ArchiInterfaceAsset {
            path: display,
            present: false,
            bytes: 0,
            ops: Vec::new(),
            classes: Vec::new(),
            types: Vec::new(),
            reexports: Vec::new(),
            categories: BTreeMap::new(),
            abstract_note: INTERFACE_ABSENT.to_owned(),
            reexported_as: Vec::new(),
        };
    }
    let resolved = path.expect("present 已在上面判过");
    let bytes = std::fs::metadata(&resolved)
        .map(|meta| meta.len())
        .unwrap_or(0);
    let Ok(source) = std::fs::read_to_string(&resolved) else {
        return ArchiInterfaceAsset {
            path: display,
            present: true,
            bytes,
            ops: Vec::new(),
            classes: Vec::new(),
            types: Vec::new(),
            reexports: Vec::new(),
            categories: BTreeMap::new(),
            abstract_note: INTERFACE_UNREADABLE.to_owned(),
            reexported_as: Vec::new(),
        };
    };
    let Ok(schema) = serde_json::from_str::<serde_json::Value>(&source) else {
        return ArchiInterfaceAsset {
            path: display,
            present: true,
            bytes,
            ops: Vec::new(),
            classes: Vec::new(),
            types: Vec::new(),
            reexports: Vec::new(),
            categories: BTreeMap::new(),
            abstract_note: INTERFACE_UNREADABLE.to_owned(),
            reexported_as: Vec::new(),
        };
    };
    let mut ops: Vec<String> = Vec::new();
    let mut classes: Vec<String> = Vec::new();
    if let Some(properties) = schema
        .get("properties")
        .and_then(serde_json::Value::as_object)
    {
        for (name, property) in properties {
            if property.get(crate::api::contract::X_FUNCTION).is_some()
                || crate::api::contract::is_op_reexport(property)
            {
                ops.push(name.clone());
            } else if crate::api::contract::is_class_definition(property) {
                classes.push(name.clone());
            }
        }
    }
    let mut types: Vec<String> = Vec::new();
    let mut reexports: Vec<String> = Vec::new();
    let mut categories: BTreeMap<String, usize> = BTreeMap::new();
    for (name, definition) in schema
        .get("$defs")
        .and_then(serde_json::Value::as_object)
        .into_iter()
        .flatten()
    {
        if crate::api::contract::is_reexport_entry(definition) {
            reexports.push(name.clone());
        } else {
            if crate::api::contract::is_class_definition(definition) && !classes.contains(name) {
                classes.push(name.clone());
            }
            types.push(name.clone());
        }
        // 形状分布与键名摘要共用同一次 `$defs` 遍历（`def_shape` 单点，零额外读盘）
        *categories
            .entry(crate::api::def_shape(definition).to_owned())
            .or_insert(0) += 1;
    }
    let abstract_note = interface_abstract(&ops, &classes, &types, &reexports);
    ArchiInterfaceAsset {
        path: display,
        present: true,
        bytes,
        ops,
        classes,
        types,
        reexports,
        categories,
        abstract_note,
        reexported_as: aliases,
    }
}

/// 接口摘要的六形态判读（优先级 = 含透传 > 空 > 只有操作 > 只有类型 > 两者都有）。
fn interface_abstract(
    ops: &[String],
    classes: &[String],
    types: &[String],
    reexports: &[String],
) -> String {
    if !reexports.is_empty() {
        return INTERFACE_REEXPORTS.to_owned();
    }
    match (ops.is_empty(), types.is_empty() && classes.is_empty()) {
        (true, true) => INTERFACE_BLANK.to_owned(),
        (false, true) => INTERFACE_OPS_ONLY.to_owned(),
        (true, false) => INTERFACE_TYPES_ONLY.to_owned(),
        (false, false) => INTERFACE_BOTH.to_owned(),
    }
}

/// 文档资产装配：只读 `##` 段名 + 行数 + 字节（**零正文**）。
fn doc_asset(root: &Path, fqn: &str) -> ArchiDocAsset {
    let path = crate::api::paths::contract_path(root, fqn);
    let present = path.as_ref().is_some_and(|path| path.is_file());
    let display = path.as_ref().map(|path| crate::api::display(root, path));
    if !present {
        return ArchiDocAsset {
            path: display,
            present: false,
            bytes: 0,
            lines: 0,
            headings: Vec::new(),
        };
    }
    let resolved = path.expect("present 已在上面判过");
    let bytes = std::fs::metadata(&resolved)
        .map(|meta| meta.len())
        .unwrap_or(0);
    let source = std::fs::read_to_string(&resolved).unwrap_or_default();
    let headings: Vec<String> = source
        .lines()
        .filter_map(|line| line.trim_end().strip_prefix("## "))
        .map(|heading| heading.trim().to_owned())
        .collect();
    ArchiDocAsset {
        path: display,
        present: true,
        bytes,
        lines: source.lines().count() as u32,
        headings,
    }
}

/// 单元素详情（定位工具的响应面；与 IPC `archi_module` 同一投影）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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
    /// 模型 `doc` 字段的原样投影（**约定字段，零判据读者**：约定只有 `api = none` 的
    /// 元素会写，`declared` 写了也照原样出线）；呈现规则（只在 `api = none` 渲染
    /// 「入口文档」段）不在投影层
    pub doc: Option<String>,
    /// 接口状态与三条路径的并列字段（文档 / 接口 / 生成物各自独立）
    pub api: ArchiApiRef,
    /// 入口解析结果（三态：有值 `path` / `absence` 两值 / 不可用成因 `problem`）
    pub resolved_entry: ArchiResolvedEntry,
    /// 元素声明文件的**当前内容哈希**（`sha256:<hex>`；写面 `expect` 的读侧闭环）
    ///
    /// 与 [`crate::drift::file_hash`] 同一函数产出、同前缀，可直接作写工具的 `expect`。
    /// MUST NOT 与 `archi_drift` 报告的 `modelHash` 比较（后者是全量聚合、非同粒度），
    /// MUST NOT 承担「模型是否被改动」的判定（那是 `assets_hash` 的用途）。
    pub file_hash: String,
    /// 三份资产的结构面（拓扑 / 接口 / 文档，三段各自 `present`）
    pub assets: ArchiAssetSet,
    /// 一句话读法指引（静态文本，零变量插值）
    pub reading: String,
}

/// 单元素关系图页（`archi_module` 的返回）：`detail` / `slice` / `rollup` 三段嵌套——`detail` 与 agent 工具 `archi_detail` 同一投影，`slice` 为子树切片（`subtree_slice` 的投影）、`rollup` 为汇总组（`subtree_rollup` 的投影）；无 `counts`、无 `truncated`（IPC 不截断，长度直接可得）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiModulePage {
    /// 元素详情（与 `archi_detail` 同一投影）。
    pub detail: ArchiModuleDetail,
    /// 子树切片：`elements` 含子树 T 成员与跨界端点、`relations` 为触及 T 的叶子边。
    #[specta(inline)]
    pub slice: ArchiModuleSlice,
    /// 汇总组：出 / 入向各一串，组序按对端 FQN 字典序。
    #[specta(inline)]
    pub rollup: ArchiModuleRollup,
}

/// `ArchiModulePage.slice` 的值位内联容器（不出线名、不进 `$defs`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiModuleSlice {
    /// 切片元素（含子树 T 成员与跨界端点；FQN 字典序）。
    pub elements: Vec<ArchiElement>,
    /// 触及 T 的叶子边（`(from, to)` 字典序）。
    pub relations: Vec<ArchiRelation>,
}

/// `ArchiModulePage.rollup` 的值位内联容器（不出线名、不进 `$defs`）。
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
    /// 贡献子边的拼接说明：每条子边一行 `[<实际from> -> <实际to>]\n <description>\n`，按模型 `(from, to)` 序；`desc` 缺省时头行仍在、正文行可缺。
    pub description: String,
    /// 组内 `apis` 并集（去重 + 字典序）。
    pub apis: Vec<String>,
    /// 组内 `types` 并集（去重 + 字典序）。
    pub types: Vec<String>,
    /// 贡献叶子边（`(from, to)` 唯一；模型 `(from, to)` 序）。
    #[specta(inline)]
    pub edges: Vec<ArchiRollupEdge>,
}

/// `ArchiRollupGroup.edges` 项的值位内联容器（不出线名、不进 `$defs`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiRollupEdge {
    /// 贡献叶子边的起点元素 FQN。
    pub from: String,
    /// 贡献叶子边的终点元素 FQN。
    pub to: String,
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

/// 模型结构 diff 摘要（归档确认面「架构变更」区块的数据源）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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

// ---------------------------------------------------------------------------
// 投影管线（单点构建 + 零改写映射）
// ---------------------------------------------------------------------------

/// 已加载模型：图（唯一构建点产物）+ 合并后的诊断（解析免费五类 ++ 图自实现四类）。
///
/// `pub(crate)`：`relation` 的按需取数复用同一份装载（MUST NOT 第二份 parse → build）。
pub(crate) struct Loaded {
    pub(crate) graph: ModelGraph,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

/// 读盘 → 建图 → 诊断合并（本 crate 内 `ModelGraph::build` 的唯一调用点）。
pub(crate) fn load(root: &Path) -> Loaded {
    let outcome = parse::parse_dir(root);
    let parse_diagnostics = outcome.diagnostics;
    let graph = ModelGraph::build(outcome.model);
    let mut diagnostics = parse_diagnostics;
    diagnostics.extend(graph.diagnostics());
    Loaded { graph, diagnostics }
}

/// 元素投影（只裁剪）。`pub(crate)`：检索面的载体派生复用同一份投影（MUST NOT 另拼
/// 第二份 `ArchiElement`）。
pub(crate) fn to_element(element: &Element) -> ArchiElement {
    ArchiElement {
        fqn: element.fqn.clone(),
        kind: element.kind,
        path: element.path.clone(),
        summary: element.summary.clone(),
        metadata: element.metadata.clone(),
        model_file: element.file.clone(),
        model_line: element.line,
        mark: NodeMark::None,
        api: element.api,
        entry: element.entry.clone(),
        doc: element.doc.clone(),
    }
}

/// 关系投影（只裁剪；标记与豁免理由本期恒空）。
fn to_relation(relation: &Relation) -> ArchiRelation {
    ArchiRelation {
        from: relation.from.clone(),
        to: relation.to.clone(),
        description: relation.description.clone(),
        mark: EdgeMark::None,
        reason: None,
        apis: relation.apis.clone(),
        types: relation.types.clone(),
    }
}

/// 诊断投影（只裁剪）。
fn to_diagnostic(diagnostic: &Diagnostic) -> ArchiDiagnostic {
    ArchiDiagnostic {
        kind: diagnostic.kind,
        message: diagnostic.message.clone(),
        file: diagnostic.file.clone(),
        line: diagnostic.line,
        column: diagnostic.column,
    }
}

/// 薄条目投影（只裁剪）。
fn to_brief(element: &Element) -> ArchiElementBrief {
    ArchiElementBrief {
        fqn: element.fqn.clone(),
        kind: element.kind,
        api: element.api,
        summary: element.summary.clone(),
        has_path: !element.path.is_empty(),
    }
}

/// 诊断清单 → 单条错误文案（`kind @ file:line` 逐行；使调用方一眼看出「模型
/// 本身坏了」而不是「没有这个模块」）。
///
/// `pub(crate)`：`relation` 的 `Err` 复用同一文案单点。
pub(crate) fn diagnostics_error(diagnostics: &[Diagnostic]) -> String {
    diagnostics_lines(
        diagnostics
            .iter()
            .map(|diagnostic| (diagnostic.kind, diagnostic.file.as_str(), diagnostic.line)),
    )
}

/// 同一文案的投影侧入口（`api` 面经 [`graph_view`] 取元素时的错误面、agent 工具
/// `archi_check` 的结构错回灌）——文案单点在 [`diagnostics_lines`]，MUST NOT 在调用方
/// 另拼一份。
pub fn graph_diagnostics_error(diagnostics: &[ArchiDiagnostic]) -> String {
    diagnostics_lines(
        diagnostics
            .iter()
            .map(|diagnostic| (diagnostic.kind, diagnostic.file.as_str(), diagnostic.line)),
    )
}

/// 两族诊断类型（进程内 / 线面投影）共用的文案形。
fn diagnostics_lines<'a>(items: impl Iterator<Item = (DiagnosticKind, &'a str, u32)>) -> String {
    let mut lines: Vec<String> = items
        .map(|(kind, file, line)| {
            let kind = kind.as_str();
            if line == 0 {
                format!("{kind} @ {file}")
            } else {
                format!("{kind} @ {file}:{line}")
            }
        })
        .collect();
    lines.insert(0, format!("模型结构错（共 {} 条）：", lines.len()));
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// 六个投影入口（三消费面同源）
// ---------------------------------------------------------------------------

/// 画布数据单点：无结构诊断 → 完整图（元素 FQN 序、关系 `(from, to)` 序、标记
/// 恒 `none`）；有任一结构诊断 → 停摆态（`elements` / `relations` 空 + 诊断全量）。
pub fn graph_view(root: &Path) -> Result<ArchiGraph, String> {
    let loaded = load(root);
    if !loaded.diagnostics.is_empty() {
        return Ok(ArchiGraph {
            elements: Vec::new(),
            relations: Vec::new(),
            diagnostics: loaded.diagnostics.iter().map(to_diagnostic).collect(),
        });
    }
    let model = loaded.graph.model();
    let mut elements: Vec<ArchiElement> = model.elements.iter().map(to_element).collect();
    elements.sort_by(|left, right| left.fqn.cmp(&right.fqn));
    let mut relations: Vec<ArchiRelation> = model.relations.iter().map(to_relation).collect();
    relations.sort_by(|left, right| {
        left.from
            .cmp(&right.from)
            .then_with(|| left.to.cmp(&right.to))
    });
    Ok(ArchiGraph {
        elements,
        relations,
        diagnostics: Vec::new(),
    })
}

/// 元素缺席的 `Err` 两形态：有近似候选 → 四段多行；零候选 → 单行（逐字为加候选前的
/// 文案）。本函数只拼首行 / 标题 / 末句——候选判据与候选行渲染都在 [`crate::suggest`]。
fn missing_element_error(model: &Model, query: &str) -> String {
    let total = model.elements.len();
    let candidates = suggest::near(model, query);
    if candidates.is_empty() {
        return format!(
            "元素不存在：{query}（模型共 {total} 个元素；不知道 FQN 时用 archi_search 检索）"
        );
    }
    format!(
        "元素不存在：{query}（模型共 {total} 个元素）\n近似候选：\n{}\n不知道 FQN 时用 archi_search 检索",
        suggest::block(&candidates)
    )
}

/// 单元素投影：元素 + 邻域（出向 / 入向汇总组 / 直接子元素）+ `doc` 单值 + 接口面 + 三份资产。
/// 结构错 → `Err`（附诊断清单）；元素缺席 → `Err`（附近似候选，零候选时附元素总数提示）。
pub fn module_detail(root: &Path, fqn: &str) -> Result<ArchiModuleDetail, String> {
    let loaded = load(root);
    if !loaded.diagnostics.is_empty() {
        return Err(diagnostics_error(&loaded.diagnostics));
    }
    module_detail_from(root, &loaded, fqn)
}

/// [`module_detail`] 的已装载形态：`archi_module` 的返回页与 `archi_detail` 共用**同一次
/// `load`**（`archi_module` 只 `load` 一次，`detail` / `slice` / `rollup` 三段同源）。
pub(crate) fn module_detail_from(
    root: &Path,
    loaded: &Loaded,
    fqn: &str,
) -> Result<ArchiModuleDetail, String> {
    let model = loaded.graph.model();
    let element = model
        .element(fqn)
        .ok_or_else(|| missing_element_error(model, fqn))?;
    let rollup = subtree_rollup(model, fqn);
    Ok(detail_of(root, loaded, fqn, element, &rollup))
}

/// 详情投影本体（邻域吃已算好的汇总组：`archi_module` 的一次 rollup 同时喂 `detail` 与
/// `rollup` 段，零重算）。
fn detail_of(
    root: &Path,
    loaded: &Loaded,
    fqn: &str,
    element: &Element,
    rollup: &SubtreeRollup,
) -> ArchiModuleDetail {
    let model = loaded.graph.model();
    // 投影一次即够：接口状态与入口解析都吃同一份投影（跨元素唯一判据在装载期已断，不需全表）
    let current = to_element(element);
    // 父链一跳再导出别名：只扫本元素 FQN 的前缀祖先（不扫全仓、不跑 `load_contracts`）
    let elements: Vec<ArchiElement> = model.elements.iter().map(to_element).collect();
    let aliases = crate::api::reexport_aliases_of(root, &elements, fqn);
    ArchiModuleDetail {
        element: current.clone(),
        // 邻域只裁剪：`dependsOn` / `dependedBy` 是 `subtree_rollup` 的组投影（零重算）
        depends_on: rollup
            .outgoing
            .iter()
            .map(|group| ArchiDependsOn {
                target: group.target.clone(),
                description: Some(group.description.clone()),
            })
            .collect(),
        depended_by: rollup
            .incoming
            .iter()
            .map(|group| ArchiDependedBy {
                source: group.target.clone(),
                description: Some(group.description.clone()),
            })
            .collect(),
        children: loaded
            .graph
            .children(fqn)
            .into_iter()
            .map(str::to_owned)
            .collect(),
        // `doc` 原样投影（该字段零判据读者：写了不报、指不到不报）；前端「入口文档」段
        // 仍只在 `api = none` 渲染，预期呈现规则不进投影层
        doc: element.doc.clone(),
        // 接口状态的定位与投影单点在 `crate::api`（本层零路径拼接、零二次读模型）
        api: crate::api::api_ref_of(root, &current),
        resolved_entry: resolve_entry(root, &current),
        // 单文件哈希与 `drift::file_hash` 同一函数（读侧闭环；`modelFile` 已在手 ⇒ 零额外定位）
        file_hash: crate::drift::file_hash(&root.join(&element.file)),
        // 三资产一次给全：拓扑取模型事实、接口读键名、文档读段名（各自 present 独立）
        assets: ArchiAssetSet {
            topology: topology_asset(element, rollup),
            interface: interface_asset(root, fqn, aliases),
            doc: doc_asset(root, fqn),
        },
        reading: READING.to_owned(),
    }
}

/// `archi_module` 的返回页：`detail` / `slice` / `rollup` 三段取自**同一次 `load`**
/// （一次 `subtree_rollup` 同时喂 `detail` 的邻域 / 拓扑与 `rollup` 段）；无 `counts`、
/// 无 `truncated`（IPC 不截断）。结构错 → `Err`（与 [`module_detail`] 同口径）。
pub fn module_page(root: &Path, fqn: &str) -> Result<ArchiModulePage, String> {
    let loaded = load(root);
    if !loaded.diagnostics.is_empty() {
        return Err(diagnostics_error(&loaded.diagnostics));
    }
    let model = loaded.graph.model();
    let element = model
        .element(fqn)
        .ok_or_else(|| missing_element_error(model, fqn))?;
    let rollup = subtree_rollup(model, fqn);
    Ok(ArchiModulePage {
        detail: detail_of(root, &loaded, fqn, element, &rollup),
        slice: slice_of(model, &subtree_slice(model, fqn)),
        rollup: rollup_of(&rollup),
    })
}

/// 子树切片投影（成员 = 子树 T ∪ 跨界端点；三桶合并为 `(from, to)` 序的叶子边）。
fn slice_of(model: &Model, slice: &SubtreeSlice<'_>) -> ArchiModuleSlice {
    let elements: Vec<ArchiElement> = slice
        .members
        .iter()
        .filter_map(|fqn| model.element(fqn))
        .map(to_element)
        .collect();
    let mut relations: Vec<ArchiRelation> = slice
        .internal
        .iter()
        .chain(&slice.incoming)
        .chain(&slice.outgoing)
        .map(|relation| to_relation(relation))
        .collect();
    relations.sort_by(|left, right| {
        left.from
            .cmp(&right.from)
            .then_with(|| left.to.cmp(&right.to))
    });
    ArchiModuleSlice {
        elements,
        relations,
    }
}

/// 汇总组投影（域原语 → 线面；字段逐项克隆，零重组）。
fn rollup_of(rollup: &SubtreeRollup) -> ArchiModuleRollup {
    ArchiModuleRollup {
        outgoing: rollup.outgoing.iter().map(rollup_group).collect(),
        incoming: rollup.incoming.iter().map(rollup_group).collect(),
    }
}

/// 单个汇总组的投影（域 [`crate::graph::RollupGroup`] → 线面 `ArchiRollupGroup`）。
fn rollup_group(group: &crate::graph::RollupGroup) -> ArchiRollupGroup {
    ArchiRollupGroup {
        target: group.target.clone(),
        description: group.description.clone(),
        apis: group.apis.clone(),
        types: group.types.clone(),
        edges: group
            .edges
            .iter()
            .map(|edge| ArchiRollupEdge {
                from: edge.from.clone(),
                to: edge.to.clone(),
            })
            .collect(),
    }
}

/// 入口解析结果的投影（判据单点在 `api::paths::entry_state`；本函数只做三态映射）。
pub(crate) fn resolve_entry(root: &Path, element: &ArchiElement) -> ArchiResolvedEntry {
    match crate::api::paths::entry_state(root, element) {
        crate::api::paths::EntryState::Resolved { entry, .. } => ArchiResolvedEntry {
            path: Some(entry),
            absence: None,
            problem: None,
        },
        crate::api::paths::EntryState::Invalid(problem) => ArchiResolvedEntry {
            path: None,
            absence: None,
            problem: Some(crate::api::entry_problem_reason(&problem)),
        },
        crate::api::paths::EntryState::Absent(absence) => ArchiResolvedEntry {
            path: None,
            absence: Some(absence),
            // 未声明是**设计阶段**（入口判据是 warn，不是坏值）；`"none"` 是合法终态，
            // 零成因可报（两态可辨即这个字段存在的理由）
            problem: match absence {
                crate::dto::EntryAbsence::Undeclared => {
                    Some("未声明 `entry`（设计阶段）：入口判据只是一条 warn——补显式 `entry`，或写 `entry = \"none\"` 明说无入口".to_owned())
                }
                crate::dto::EntryAbsence::Disabled => None,
            },
        },
    }
}

/// 检索投影（元素薄条目 + 入口文档路径串）。
pub fn search(root: &Path, query: &str, scope: SearchScope) -> Result<ArchiSearchResult, String> {
    let loaded = load(root);
    if !loaded.diagnostics.is_empty() {
        return Err(diagnostics_error(&loaded.diagnostics));
    }
    let outcome = search::search(&loaded.graph, root, query, scope)?;
    let mut elements: Vec<ArchiElementBrief> = outcome
        .element_fqns
        .iter()
        .filter_map(|fqn| loaded.graph.model().element(fqn))
        .map(to_brief)
        .collect();
    elements.sort_by(|left, right| left.fqn.cmp(&right.fqn));
    Ok(ArchiSearchResult {
        elements,
        doc: outcome.doc,
    })
}

/// 模型结构 diff 摘要：两侧模型声明目录俱缺席 → `None`；两侧等价（`is_empty` 且
/// 改动侧零诊断）→ `None`（零占位）；否则摘要 + 改动侧诊断随行。
pub fn change_summary(
    main_root: &Path,
    next_root: &Path,
) -> Result<Option<ArchiChangeSummary>, String> {
    let main_models = foundation::layout::archi_graph_model_dir(main_root);
    let next_models = foundation::layout::archi_graph_model_dir(next_root);
    if !main_models.exists() && !next_models.exists() {
        return Ok(None);
    }
    let base = load(main_root);
    let next = load(next_root);
    let model_diff = diff::model_diff(base.graph.model(), next.graph.model());
    if model_diff.is_empty() && next.diagnostics.is_empty() {
        return Ok(None);
    }
    Ok(Some(ArchiChangeSummary {
        elements_added: model_diff.elements_added,
        elements_removed: model_diff.elements_removed,
        relations_added: model_diff.relations_added,
        relations_removed: model_diff.relations_removed,
        diagnostics: next.diagnostics.iter().map(to_diagnostic).collect(),
    }))
}
