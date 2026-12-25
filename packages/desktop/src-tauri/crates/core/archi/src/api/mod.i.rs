// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Archi.Api 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs 写 `#[path = "mod.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use crate::drift::api_gen::ElementFacts;
use crate::dto::api_gen::{ArchiElement, ArchiRelation};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
pub struct ApiCheckInput<'a> {
    /// 观察根
    pub root: &'a std::path::Path,
    /// 模型元素表（`path` 非空者参与判据）
    pub elements: &'a [ArchiElement],
    /// 模型关系表（关系名字 / 类别判据的输入；空表 ⇒ 零条）
    pub relations: &'a [ArchiRelation],
    /// FQN → 协议声明集
    pub protocols: &'a BTreeMap<String, ProtocolSet>,
    /// FQN → 协议地址（repo 相对）
    pub protocol_rel: &'a BTreeMap<String, String>,
    /// FQN → 代码符号集
    pub symbols: &'a BTreeMap<String, Vec<ApiSymbol>>,
    /// FQN → 派生 `<叶段>.md` 是否在盘（check 侧唯一读取面：零读盘）
    pub doc_present: &'a BTreeMap<String, bool>,
    /// FQN → 是否接线（S1）
    pub wired: &'a BTreeMap<String, bool>,
    /// 元素事实（档位的第二入参）
    pub facts: &'a ElementFacts,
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

/// 接口判据的生成载元（`archi_api_check` 的 `meta` 面）：工具版本 + 规则管道资产摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiMeta {
    /// 生成器版本（`CARGO_PKG_VERSION`）
    pub tool_version: &'static str,
    /// 规则管道资产摘要（`sha256:<hex>`；头注释常量 + 规则标识）
    pub common_digest: String,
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

/// 一次装载的只读快照（协议声明集 / 代码符号集 / 文档存在性 / 接线事实）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiSnapshot {
    /// FQN → 协议声明集（只读协议文件；在盘且可解析者）
    pub protocols: BTreeMap<String, ProtocolSet>,
    /// FQN → 协议地址（repo 相对；在盘者才入表）
    pub protocol_rel: BTreeMap<String, String>,
    /// FQN → 代码符号集（实现导出集，排除协议文件）
    pub symbols: BTreeMap<String, Vec<ApiSymbol>>,
    /// FQN → 派生 `<叶段>.md` 是否在盘（`docMissing` 的唯一来源）
    pub doc_present: BTreeMap<String, bool>,
    /// FQN → 是否接线（S1）
    pub wired: BTreeMap<String, bool>,
}

/// 一个候选代码符号（实现导出集与协议声明集共用的中间形态）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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
    /// 错误通道（`Function` 才有意义；构造器不写 `throw`）：失败面类型，与 `returns` 同值位；无错误面为 `null`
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

/// 生成物写盘端口（**纯类型**：本 crate 仍零写盘、零 spawn、零 IO，实现由壳层注入）。 它只声明「把一批应生成物写到某个 root」这一动作，使 `agent-runtime` 面无需依赖 `infra/archi`——写盘单点仍是 `crates/infra/archi::api_artifacts::write_artifacts`， 唯一实现（`src-tauri` 的薄委托）由组合根注入到 agent 工具执行体。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactWriter;

/// 入口形态（封闭三值）：只由**入口自身**派生（[`form_of`]），供入口形态投影；TS specifier 由入口到入口派生，见 [`ts_import_specifier`]。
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

/// 入口解析的结论（封闭三态：有值 / 不可用 / 缺席）。 `Resolved` 的 `form` 只供入口形态投影（TS 侧形态位，本期零 `.i.ts` 实例）， `entry` 是落点派生与取数的唯一输入；`Absent` 是**合法终态**（该元素不参与契约面）， 且两值可分（未声明 = 设计阶段；`none` = 明说无入口）——MUST NOT 用 `api = none` 冒充。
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

/// 头注释槽位（`{fqn}` / `{entry}` / `{stem}`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderSlots {
    /// 元素 FQN
    pub fqn: String,
    /// 元素实现入口（repo 相对）
    pub entry: String,
    /// 协议文件主干（`<入口主干>`）
    pub stem: String,
    /// 语言（决定用哪段头文本）
    pub language: Language,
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

/// 一条协议地址（收录集条目）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolAddress {
    /// 元素 FQN
    pub fqn: String,
    /// 协议文件绝对路径
    pub path: std::path::PathBuf,
    /// 协议文件 repo 相对 POSIX 串
    pub rel: String,
    /// 头注释槽位（收录集同一趟求出的唯一来源）
    pub slots: HeaderSlots,
}

/// 协议里的一条 `use` / `import` 事实（红线两闸的输入）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolImport {
    /// 原始模块路径 / specifier
    pub path: String,
    /// 引用的名字
    pub names: Vec<String>,
    /// 是否指向别的元素的协议文件
    pub protocol: bool,
    /// 声明行（1 起始）
    pub line: u32,
}

/// 协议里的一条 reexport。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolReexport {
    /// 被再导出的名字
    pub name: String,
    /// 别名（`as <alias>`）
    pub alias: Option<String>,
    /// 目标（Rust 模块路径 / TS specifier）
    pub target: String,
    /// 声明行（1 起始）
    pub line: u32,
}

/// 协议声明集（只读协议文件）：名字清单的唯一持有者。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProtocolSet {
    /// 声明面符号（`Function` = op、`Type` / `Enum` = class / type）
    pub symbols: Vec<ApiSymbol>,
    /// 协议 reexport（祖先元素的别名来源）
    pub reexports: Vec<ProtocolReexport>,
    /// 依赖事实（红线两闸的输入）
    pub imports: Vec<ProtocolImport>,
    /// S2 见证（Rust `impl Ops for ()` / TS `satisfies typeof apiGen.x`）
    pub witnessed: bool,
    /// S3 构造面认领（TS 类值侧）
    pub constructor_claimed: bool,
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

#[allow(dead_code, async_fn_in_trait)]
trait Ops {
    /// 元素 FQN 的形态判据：非空、不含路径分隔符与盘符前缀、无空段。FQN 同时充当契约资产的文件名（叶段）与分层目录段，故它是「这串能不能拿去派生成落盘路径」的唯一前置——放行一个含路径分隔符或空段的串，下层探测与写盘就会越出契约目录。调用方 MUST NOT 用「看起来像 FQN」代替本判据。
    fn is_fqn(fqn: &str) -> bool {
        super::paths::is_fqn(fqn)
    }

    /// 元素模型文件（toml）的派生单点：`<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`（与 `contract_path` 同款、共用 `is_fqn` 闸与目录段 / 叶段派生子件）。写面自动寻址与 `misfiledElement` 判据共用这一条派生；FQN 形态非法 → `None`。
    fn element_path(root: &std::path::Path, fqn: &str) -> Option<std::path::PathBuf> {
        super::paths::element_path(root, fqn)
    }
}

impl Ops for () {}
