//! 架构漂移报告结构（三组封闭词汇 + 全部线面 wire 类型 + 档位派生单点 + 处置层派生单点）。
//!
//! 纯数据（零 IO、零判定）：词汇与字段面在这里单点定义，判定与装配在
//! [`super::check`]，报告落盘在 `crates/infra/archi`。
//!
//! **词汇封闭且单点**：`status`（五值）、漂移条目 `kind`（**九值**）、**接口判据
//! `kind`（十一值）** 各持一份 `ALL` 常量——新增变体必须同补 `ALL`（长度即红灯），
//! 语料对拍覆盖全部取值。三组词汇 MUST NOT 复用既有 DTO 词汇（`DiagnosticKind` 结构
//! 诊断十一类 / `EdgeMark` / `NodeMark` 画布标记）——混用会让「结构错」「漂移违例」两类
//! 在类型上不可辨。（观察项那一组词汇已退役：`unfulfilledDeclaration` /
//! `unusedDeclaration` 两值并入漂移组。）
//!
//! **档位是函数不是配置项**：判据档位 = `f(判据语义类别, 元素是否有代码)`，唯一实现是
//! 私有 [`tier`]，对外只有 [`severity`]（契约判据面）与 [`drift_severity`]（漂移判据
//! 面）两张薄壳。三值常量表已退役：没有 `off` 档、没有元素 `gate` 的读面、没有配置键 /
//! 环境变量 / 命令行 flag 可改档位。
//!
//! **处置层也是函数**：[`FixScope`] / [`FixTarget`] 与私有 [`Principle`] / [`tier`] 同
//! 类——**进程内派生态**，零 `Serialize` / 零 `specta::Type` / 零绑定 / 零报告 JSON 键，
//! 故「三组封闭词汇」仍是三组。两张薄壳 [`drift_fix_scope`] / [`api_fix_scope`] 回答
//! 「这条判据该改哪个对象」，[`FixScope::layer`] 是唯一的层派生点；枚举只有两层、零相位
//! 名（它不回答「哪个相位能改」）。
//!
//! **线面名带 `Archi` 前缀**：specta 的类型注册表按**裸类型名**唯一（`dto.rs` 的
//! `ArchiDiagnosticKind` 先例同约束），故报告类型一律前缀化，短名 `Report` 经
//! `pub use` 别名出线（消费侧仍按 spec Module Contract 的短名引用）。

use serde::{Deserialize, Serialize};

use crate::dto::{ArchiDiagnostic, GateTier};

/// 报告结构版本号（字段演进须递增并走显式兼容说明）。
///
/// **`version = 4`**：字段面净删除（`observations` / `mode` / `base` 三键离场）。
/// 消费方只读本次调用返回的报告；历史 `version = 3` 报告按目录自然淘汰，MUST NOT 回放、
/// MUST NOT 补默认值。
pub(crate) const REPORT_VERSION: u32 = 4;

/// 检查结论状态（封闭五值；线格式 `lowercase` 其四 + `noChanges` 驼峰）。
///
/// 五值语义：`clean`（有扫描、零 errors 零 warnings）/ `errors`（`errors` 非空或
/// 模型结构错）/ `warnings`（零 errors、`warnings` 非空）/ `noChanges`（无文件
/// 可判）/ `skipped`（无模型）。`skipped` 与 `noChanges` MUST NOT 被呈现或消费为
/// 「通过」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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

impl ArchiCheckStatus {
    /// 线格式词。
    pub fn as_str(self) -> &'static str {
        match self {
            ArchiCheckStatus::Clean => "clean",
            ArchiCheckStatus::Errors => "errors",
            ArchiCheckStatus::Warnings => "warnings",
            ArchiCheckStatus::NoChanges => "noChanges",
            ArchiCheckStatus::Skipped => "skipped",
        }
    }

    /// 全部合法值（清单单点：新增变体不同步即语料红）。
    pub const ALL: [ArchiCheckStatus; 5] = [
        ArchiCheckStatus::Clean,
        ArchiCheckStatus::Errors,
        ArchiCheckStatus::Warnings,
        ArchiCheckStatus::NoChanges,
        ArchiCheckStatus::Skipped,
    ];
}

/// 漂移条目种类（封闭九值；线格式 camelCase）：`undeclaredDependency`（未声明
/// 依赖）、`undeclaredApi`（关系写了 `apis` / `types` 而代码用了对应清单外的名字；
/// 值 / 类型按消费侧分类）、`pathNotFound`（元素 path 失效）、`noPath`（`package` /
/// `module` 未声明 `path`；`composite` 空 `path` 是合法形态）、
/// `unfulfilledDeclaration`（声明未兑现）、`unusedDeclaration`（关系 `apis` / `types`
/// 里的名字未在对应事实里出现）、`siblingOverlap`（同级 `path` 范围互相包含，I5）、
/// `ancestorContainment`（子范围未严格落在最近持 `path` 祖先之内，I6）、
/// `globImport`（名字不可枚举的 glob / namespace / `export *` 使该元素对的粒度不可判；
/// 导引改写具名 import）。
///
/// **两条范围判据是范围不变式**（`pathRules.disabled[]` 可按规则名关闭报告）：它们与归属面
/// 正交——归属仍按最长前缀裁决，`matched[]` / `unmatchedFiles[]` 零变化。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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
    /// 名字不可枚举的 import（Rust glob / TS namespace / `export *`）使关系粒度不可判
    GlobImport,
}

impl ArchiDriftKind {
    /// 线格式 camelCase 词。
    pub fn as_str(self) -> &'static str {
        match self {
            ArchiDriftKind::UndeclaredDependency => "undeclaredDependency",
            ArchiDriftKind::PathNotFound => "pathNotFound",
            ArchiDriftKind::NoPath => "noPath",
            ArchiDriftKind::UndeclaredApi => "undeclaredApi",
            ArchiDriftKind::UnfulfilledDeclaration => "unfulfilledDeclaration",
            ArchiDriftKind::UnusedDeclaration => "unusedDeclaration",
            ArchiDriftKind::SiblingOverlap => "siblingOverlap",
            ArchiDriftKind::AncestorContainment => "ancestorContainment",
            ArchiDriftKind::GlobImport => "globImport",
        }
    }

    /// 全部合法值（新值置末：既有值的位置不因扩充而变）。
    pub const ALL: [ArchiDriftKind; 9] = [
        ArchiDriftKind::UndeclaredDependency,
        ArchiDriftKind::PathNotFound,
        ArchiDriftKind::NoPath,
        ArchiDriftKind::UndeclaredApi,
        ArchiDriftKind::UnfulfilledDeclaration,
        ArchiDriftKind::UnusedDeclaration,
        ArchiDriftKind::SiblingOverlap,
        ArchiDriftKind::AncestorContainment,
        ArchiDriftKind::GlobImport,
    ];
}

/// 判据级档位（封闭二值，纯进程内枚举——零 serde / specta，不进 IPC）：`warn` 产出
/// 提示、`error` 产出提示并阻断门禁。
///
/// **`off` 已退役**：判据面不再有「不产出条目」这一档——档位恒由判据语义类别 × 元素
/// 事实派生（见 [`severity`] / [`drift_severity`]），两人配项为零。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ApiFindingSeverity {
    /// 产出提示（结构债 / 中间态 / 判不了的档位）
    #[default]
    Warn,
    /// 产出提示并进 `status = errors` 与 `passed = false`
    Error,
}

impl ApiFindingSeverity {
    /// 线格式小写词。
    pub fn as_str(self) -> &'static str {
        match self {
            ApiFindingSeverity::Warn => "warn",
            ApiFindingSeverity::Error => "error",
        }
    }

    /// 全部合法值（清单单点）。
    pub const ALL: [ApiFindingSeverity; 2] = [ApiFindingSeverity::Warn, ApiFindingSeverity::Error];
}

/// 档位规则的四条判据原则 + 「判不了」一档（**私有**：词汇面外溢为零）。
///
/// P1 结构 / 自相矛盾、P2 有实现无声明、P3 声明有实现无、P4 声明有资产无；`Unavailable`
/// 是「判不了」（入口不可解析 / 声明不完整），恒 `warn` 且 MUST NOT 被读成「没问题」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Principle {
    /// P1：结构 / 自相矛盾（恒 error）
    Contradiction,
    /// P2：有实现无声明（恒 warn）
    ImplementationUndeclared,
    /// P3：声明有、实现无（元素有代码 ⇒ error；无代码 ⇒ warn「未激活」）
    DeclaredUnbuilt,
    /// P4：声明有、资产无（恒 warn）
    AssetMissing,
    /// 判不了（恒 warn）
    Unavailable,
}

/// 档位规则单点（两面共用）：P1 与元素事实无关、P3 随元素事实两档、其余恒 `warn`。
fn tier(principle: Principle, element_has_code: bool) -> ApiFindingSeverity {
    match principle {
        Principle::Contradiction => ApiFindingSeverity::Error,
        Principle::DeclaredUnbuilt if element_has_code => ApiFindingSeverity::Error,
        Principle::DeclaredUnbuilt
        | Principle::ImplementationUndeclared
        | Principle::AssetMissing
        | Principle::Unavailable => ApiFindingSeverity::Warn,
    }
}

/// 契约判据的档位（**唯一来源**）：判据类别 × 元素是否有代码。
///
/// 调用方 MUST NOT 另写档位表、MUST NOT 读元素 `gate`；`error` 档只可能落在「声明已
/// 成立且元素有代码」的组合上——这是 `status == errors ⟺ passed == false` 的结构性保证。
pub fn severity(kind: ArchiApiFindingKind, element_has_code: bool) -> ApiFindingSeverity {
    let principle = match kind {
        ArchiApiFindingKind::ApiShadowing
        | ArchiApiFindingKind::ApiRefMissing
        | ArchiApiFindingKind::ApiNestedCrossCrate
        | ArchiApiFindingKind::ApiConstructorDeclared
        | ArchiApiFindingKind::ApiRelationMismatch
        | ArchiApiFindingKind::ApiUnexpected => Principle::Contradiction,
        ArchiApiFindingKind::ApiUndeclared => Principle::ImplementationUndeclared,
        ArchiApiFindingKind::ApiMissing => Principle::DeclaredUnbuilt,
        ArchiApiFindingKind::DocMissing | ArchiApiFindingKind::SchemaMissing => {
            Principle::AssetMissing
        }
        ArchiApiFindingKind::ApiEntryMissing => Principle::Unavailable,
    };
    tier(principle, element_has_code)
}

/// 漂移判据的档位（**唯一来源**）：同一张 [`tier`] 规则，另一张类别映射。
///
/// 两条范围判据（`siblingOverlap` / `ancestorContainment`）归 **P2 有实现无声明**：范围
/// 本身能算出唯一答案（归属不受影响），只是声明写得不够严——恒 `warn`，与元素是否有代码
/// 无关（不设降级档，也没有假阳防线）。**理由落在这里而不是 `ArchiDriftKind` 的变体
/// doc**：该枚举派生 `specta::Type`，变体 doc 是绑定文本（`bindings.ts` 的 JSDoc 源），
/// 一句注释会把一次措辞编辑变成一次生成物再生。
pub fn drift_severity(kind: ArchiDriftKind, element_has_code: bool) -> ApiFindingSeverity {
    let principle = match kind {
        ArchiDriftKind::UndeclaredDependency
        | ArchiDriftKind::UndeclaredApi
        | ArchiDriftKind::SiblingOverlap
        | ArchiDriftKind::AncestorContainment
        | ArchiDriftKind::GlobImport => Principle::ImplementationUndeclared,
        ArchiDriftKind::UnfulfilledDeclaration | ArchiDriftKind::UnusedDeclaration => {
            Principle::DeclaredUnbuilt
        }
        ArchiDriftKind::PathNotFound => Principle::AssetMissing,
        ArchiDriftKind::NoPath => Principle::Unavailable,
    };
    tier(principle, element_has_code)
}

/// 处置对象（封闭九值，**纯进程内枚举**——零 `Serialize` / 零 `specta::Type` / 零报告键，
/// 与私有 `Principle` / `tier` 同类）：一条判据「该改哪个对象」。
///
/// 它存在的理由是**反馈文本的落点**：旧做法的取段判据是「按报告的桶」（`errors` 非空 ⇒
/// 拓扑段），于是只含 `pathNotFound`（`warnings[]`、`path` 是登记簿字段）的报告把「改
/// `path`」指成「回 proposal 补拓扑声明」。本枚举把「写权矩阵的那根轴」与「提示的那根
/// 轴」钉在同一份对象清单上：九值经 [`FixScope::layer`] 归成两层，矩阵与取段共用它。
///
/// **MUST NOT 表达相位**：只有两层、零相位名——能不能改是相位的事，本枚举只回答「改
/// 哪个对象」。**三个自由文本字段刻意不入**（`desc` / `summary` / `metadata`）：当前零
/// 判据（无任何 `kind` 因它们产出），塞进来会让读者以为它们能诱发报告条目。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

impl FixScope {
    /// 线格式 camelCase 词（本枚举不进线面，词面只服务人读与对拍）。
    pub fn as_str(self) -> &'static str {
        match self {
            FixScope::ElementExists => "elementExists",
            FixScope::Kind => "kind",
            FixScope::Hierarchy => "hierarchy",
            FixScope::Relation => "relation",
            FixScope::RelationApis => "relationApis",
            FixScope::Path => "path",
            FixScope::Entry => "entry",
            FixScope::Schema => "schema",
            FixScope::Doc => "doc",
        }
    }

    /// 全部合法值（清单单点：新增对象不同步即语料红）。**恰九值**。
    pub const ALL: [FixScope; 9] = [
        FixScope::ElementExists,
        FixScope::Kind,
        FixScope::Hierarchy,
        FixScope::Relation,
        FixScope::RelationApis,
        FixScope::Path,
        FixScope::Entry,
        FixScope::Schema,
        FixScope::Doc,
    ];

    /// 处置落点的**唯一派生点**：值能否从代码或磁盘事实读出——`ElementExists` / `Kind` /
    /// `Hierarchy` / `Relation` 只能改拓扑（`Topology`），其余五项是登记字段或资产
    /// （`Registry`）。**没有第三层**，也不按报告的桶推断（`pathNotFound` 只落
    /// `warnings[]` 却属登记层、`unfulfilledDeclaration` 与 `unusedDeclaration` 是 P3
    /// 对偶却分属两层）。
    pub fn layer(self) -> FixTarget {
        match self {
            FixScope::ElementExists | FixScope::Kind | FixScope::Hierarchy | FixScope::Relation => {
                FixTarget::Topology
            }
            FixScope::RelationApis
            | FixScope::Path
            | FixScope::Entry
            | FixScope::Schema
            | FixScope::Doc => FixTarget::Registry,
        }
    }
}

/// 处置落点的层（封闭二值，纯进程内枚举）：[`FixScope::layer`] 的值域，也是反馈文本的
/// **段序**（`ALL` 的顺序即 `FIX_HINT` 的行序，拓扑段恒在前）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixTarget {
    /// 拓扑层（元素 / `kind` / 层级 / 关系）
    Topology,
    /// 登记层（`apis` / `path` / `entry` / 接口定义 / 文档）
    Registry,
}

impl FixTarget {
    /// 线格式小写词（零线面，词面只服务人读与对拍）。
    pub fn as_str(self) -> &'static str {
        match self {
            FixTarget::Topology => "topology",
            FixTarget::Registry => "registry",
        }
    }

    /// 全部合法值（**顺序即提示段的固定序**：拓扑段在前、登记段在后）。
    pub const ALL: [FixTarget; 2] = [FixTarget::Topology, FixTarget::Registry];
}

/// 漂移判据 → 处置对象（八行，`match` 穷尽 ⇒ 新增 `kind` 编译期红）。
///
/// 与 [`severity`] / [`drift_severity`] 同形：是**函数**不是 `kind` 的方法（方法会让读者
/// 以为每条 `kind` 有固定档位）。两处按字段归属定档、不按桶：`unfulfilledDeclaration`
/// （关系存在、代码没有）与 `unusedDeclaration`（`apis` 名字没出现）是 P3 对偶却分属两层。
pub fn drift_fix_scope(kind: ArchiDriftKind) -> FixScope {
    match kind {
        ArchiDriftKind::UndeclaredDependency | ArchiDriftKind::UnfulfilledDeclaration => {
            FixScope::Relation
        }
        ArchiDriftKind::UnusedDeclaration | ArchiDriftKind::UndeclaredApi => FixScope::RelationApis,
        ArchiDriftKind::GlobImport => FixScope::Relation,
        ArchiDriftKind::PathNotFound
        | ArchiDriftKind::NoPath
        | ArchiDriftKind::SiblingOverlap
        | ArchiDriftKind::AncestorContainment => FixScope::Path,
    }
}

/// 契约判据 → 处置对象（十一行，`match` 穷尽 ⇒ 新增 `kind` 编译期红）。
///
/// 按**字段归属**定档而非按事实位置：`apiMissing` 的事实虽在代码里，处置却可能只是补
/// 资产（登记段原文已含「或补资产」），故归 `Schema`；`apiRelationMismatch` 的事实是模型
/// 关系的 `apis` / `types` 名字集，归 `RelationApis`。
pub fn api_fix_scope(kind: ArchiApiFindingKind) -> FixScope {
    match kind {
        ArchiApiFindingKind::ApiEntryMissing => FixScope::Entry,
        ArchiApiFindingKind::ApiNestedCrossCrate => FixScope::Hierarchy,
        ArchiApiFindingKind::ApiRelationMismatch => FixScope::RelationApis,
        ArchiApiFindingKind::DocMissing => FixScope::Doc,
        ArchiApiFindingKind::ApiMissing
        | ArchiApiFindingKind::ApiUndeclared
        | ArchiApiFindingKind::ApiUnexpected
        | ArchiApiFindingKind::ApiShadowing
        | ArchiApiFindingKind::ApiRefMissing
        | ArchiApiFindingKind::ApiConstructorDeclared
        | ArchiApiFindingKind::SchemaMissing => FixScope::Schema,
    }
}

/// 接口判据种类（封闭十一值；线格式 camelCase）。
///
/// **本变更两处词汇变化**：`apiSignatureMismatch` 退役（签名归编译器——class 走生成
/// trait 的 `E0046` / `E0053`，function 走签名见证的 `E0308`；脚本不做归一化比较）；
/// 新增 `apiRelationMismatch`（关系 `apis` / `types` 的名字必须是目标元素的公共导出，
/// class 只许进 `apis`）。总数仍十一值。
///
/// **与 [`ArchiDriftKind`] 分立**（不并入的两套封闭词汇）：① 事实源不同——
/// `ArchiDriftKind` 是「模型 relation 图 vs 代码」，本枚举是「契约文件 vs 代码」；
/// ② 扩展节奏不同——契约判据按迁移进度逐个打开，混装要动既有语料金样与全部 `match`
/// 臂。档位两者共通：都走 [`tier`] 一处规则。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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
    /// 跨模块 `$ref` 目标缺失 / 未 declared / 跨 crate / 指向祖先 / 未导出
    ApiRefMissing,
    /// 嵌套元素父子分属不同 crate
    ApiNestedCrossCrate,
    /// 契约 `### 操作` 声明了构造器（应由生成器产出）
    ApiConstructorDeclared,
    /// 关系 `apis` / `types` 的名字不是目标元素的公共导出（未导出 / 内部），或类别错位
    /// （class 只许进 `apis`）。本变更只覆盖 class 导出面；存量关系名字分期迁移。
    ApiRelationMismatch,
    /// 文档未就位（单成因）：派生的 `<archi_models_dir>/<分层目录…>/<叶段>.md` 不在盘，
    /// **与 `api` 状态、`doc` 字段都无关**
    DocMissing,
    /// 接口定义未就位：`api = declared` 而派生的 `<叶段>.schema.json` 不在盘（P4，恒
    /// `warn`——「留白」= 空 schema 在盘，不是文件缺）
    SchemaMissing,
}

impl ArchiApiFindingKind {
    /// 线格式 camelCase 词。
    pub fn as_str(self) -> &'static str {
        match self {
            ArchiApiFindingKind::ApiEntryMissing => "apiEntryMissing",
            ArchiApiFindingKind::ApiMissing => "apiMissing",
            ArchiApiFindingKind::ApiUndeclared => "apiUndeclared",
            ArchiApiFindingKind::ApiUnexpected => "apiUnexpected",
            ArchiApiFindingKind::ApiShadowing => "apiShadowing",
            ArchiApiFindingKind::ApiRefMissing => "apiRefMissing",
            ArchiApiFindingKind::ApiNestedCrossCrate => "apiNestedCrossCrate",
            ArchiApiFindingKind::ApiConstructorDeclared => "apiConstructorDeclared",
            ArchiApiFindingKind::ApiRelationMismatch => "apiRelationMismatch",
            ArchiApiFindingKind::DocMissing => "docMissing",
            ArchiApiFindingKind::SchemaMissing => "schemaMissing",
        }
    }

    /// 全部合法值（清单单点：新增变体不同步即语料红）。**恰十一值**。
    pub const ALL: [ArchiApiFindingKind; 11] = [
        ArchiApiFindingKind::ApiEntryMissing,
        ArchiApiFindingKind::ApiMissing,
        ArchiApiFindingKind::ApiUndeclared,
        ArchiApiFindingKind::ApiUnexpected,
        ArchiApiFindingKind::ApiShadowing,
        ArchiApiFindingKind::ApiRefMissing,
        ArchiApiFindingKind::ApiNestedCrossCrate,
        ArchiApiFindingKind::ApiConstructorDeclared,
        ArchiApiFindingKind::ApiRelationMismatch,
        ArchiApiFindingKind::DocMissing,
        ArchiApiFindingKind::SchemaMissing,
    ];
}

/// 豁免来源（封闭二值；线格式小写词）：`config` = 架构域配置元素对、`inline` =
/// 内联注释 `// archi-ignore-next-line: <reason>`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ArchiSuppressVia {
    /// 配置元素对豁免
    Config,
    /// 内联注释豁免
    Inline,
}

impl ArchiSuppressVia {
    /// 线格式小写词。
    pub fn as_str(self) -> &'static str {
        match self {
            ArchiSuppressVia::Config => "config",
            ArchiSuppressVia::Inline => "inline",
        }
    }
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
    /// 定级依据的 gate 档（`null` = 无元素可归因）。
    ///
    /// **事实投影、零定级语义**（本变更起）：档位由判据类别 × 元素事实派生，条目落
    /// `errors` / `warnings` 已表达结论；本字段只供审计对读模型当时的值，随
    /// `archi-model-field-shrink` 退役。
    pub gate: Option<GateTier>,
    /// 人读文案
    pub message: String,
    /// 命中点（path 类条目恒一条、`line = 0`）
    pub occurrences: Vec<ArchiDriftOccurrence>,
}

/// 被抑制的违例（豁免不等于不存在——保留条目 + 理由 + 来源，豁免了什么才可
/// 审计）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDriftSuppressedEntry {
    /// 引入方元素 FQN
    pub from: String,
    /// 被引入元素 FQN
    pub to: String,
    /// 豁免来源
    pub via: ArchiSuppressVia,
    /// 豁免理由（必填非空白）
    pub reason: String,
    /// 内联豁免所在文件（`via = config` 时 `null`）
    pub file: Option<String>,
    /// 内联豁免所在行（`via = config` 时 `null`）
    pub line: Option<u32>,
}

/// 契约判据条目（`apiFindings[]` 的条目形状）。
///
/// `element` 对应既有条目的「引入方」语义、`target` 对应「被引入方」语义；
/// `occurrences` 复用 [`ArchiDriftOccurrence`]（同元素对的多处命中聚在一条内，不按行
/// 铺开）。`category` 是**开放值集字符串**（无 `ALL`，渲染层据此分组）：新增分类只改
/// 打标处，不动枚举、不动 `ALL`、不动金样词汇对拍。
///
/// **档位不落线**：`tier` 是进程内派生态（构造期由 [`severity`] 一次算出），JSON 键集
/// 因此与改动前逐字相同、`bindings` 面不多出字段。反序列化后该字段回落缺省 `warn`
/// ——档位只在**组装态**有效，MUST NOT 从落盘报告重算结论（`passed()` 的调用点紧跟
/// `check()`，恒内存态）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiApiFinding {
    /// 判据种类
    pub kind: ArchiApiFindingKind,
    /// 报告分组（开放值集，**八值**：`entry` / `contract` / `signature` / `reexport` /
    /// `nesting` / `constructor` / `doc` / `schema`——`doc` / `schema` 各自单成员）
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
    #[serde(skip)]
    pub tier: ApiFindingSeverity,
}

/// gate 档位计数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiGateCount {
    /// strict 档元素数
    pub strict: u32,
    /// warn 档元素数
    pub warn: u32,
    /// off 档元素数
    pub off: u32,
}

/// 模型面事实（元素 / 关系计数 + 结构错 + 模型警告）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiDriftModel {
    /// 元素总数
    pub elements: u32,
    /// 关系总数
    pub relations: u32,
    /// gate 档位分布（**事实投影、零定级语义**：档位不读 `gate`；随
    /// `archi-model-field-shrink` 退役）
    pub by_gate: ArchiGateCount,
    /// 结构诊断（读存量模型遇错也照录；进 `status = errors` 但不进 `errors[]`）
    pub structural_errors: Vec<ArchiDiagnostic>,
    /// 模型警告（`pathNotFound` / `noPath`——判定域自己的模型警告）
    pub warnings: Vec<ArchiDriftEntry>,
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

/// 架构漂移检查报告（命令面出线与门禁面 `passed` 派生同源；恒全仓口径）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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
    /// 接口判据（并列槽位；空数组 = 无接口问题）。**全量参与** `status` 与 `passed`：
    /// 任一条 `error` 档即 `passed = false`（档位由 [`severity`] 派生，构造期已定）
    pub api_findings: Vec<ArchiApiFinding>,
    /// 检查结论
    pub status: ArchiCheckStatus,
}

impl ArchiDriftReport {
    /// 门禁布尔单点（`status == errors ⟺ passed == false`）：`errors` 空 ∧ 模型结构错
    /// 空 ∧ **零 `error` 档判据**（三合取形状逐字不变，第三项的取数面换面：全量判据、
    /// 不再有纳管子集）。
    ///
    /// `error` 档的触发条件都蕴含「声明已成立且元素有代码」，故不存在「打断了 `passed`
    /// 却不进 `status`」的旁路。门禁执行体只读本方法，MUST NOT 另写一份判据。
    pub fn passed(&self) -> bool {
        self.errors.is_empty()
            && self.model.structural_errors.is_empty()
            && !has_error_tier(&self.api_findings)
    }
}

/// 「含任一 `error` 档判据」的唯一判据：[`ArchiDriftReport::passed`] 与
/// `drift::derive_status` 共用，MUST NOT 各写一份。
pub fn has_error_tier(findings: &[ArchiApiFinding]) -> bool {
    findings
        .iter()
        .any(|finding| finding.tier == ApiFindingSeverity::Error)
}

/// 报告结构短名（spec Module Contract 的 `Report`；线面名带 `Archi` 前缀是
/// specta 注册表按裸名唯一的约束，见模块 doc）。
pub use ArchiDriftReport as Report;
