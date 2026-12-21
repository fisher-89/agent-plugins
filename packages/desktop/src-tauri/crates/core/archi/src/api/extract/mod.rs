//! 取数器分派与签名归一：按元素语言分派到 [`rust`] / [`ts`]，产出候选
//! [`ApiSymbol`]（名字 / 归属 / 形态 / 归一签名 / `visibility` / 位置）。
//!
//! **取数器非权威**：它只供 bootstrap 起草与判据的「代码导出集」一侧；契约权威在
//! `<archi_models_dir>/<分层目录…>/<叶段>.md`。两套事实源各自单点，判据在
//! [`crate::api::check`] 汇合。
//!
//! **构造器识别不在取数器**：取数器如实抽名、MUST NOT 过滤构造器——过滤只在两处调用
//! [`crate::api::contract::is_constructor`]（判据的声明集 / 导出集比对与 `emit` 的
//! 自动构造器产出）。
//!
//! **两个取数入口的能力面不同**：[`extract_element`] 是**整元素导出集**（Rust 从实现入口沿
//! `mod` 树走、TS 从入口沿 `export … from` / `export * from` 走入口导出闭包；两者都在
//! 同一取数面**物化继承链**——trait supertrait / 默认方法与 TS `extends` 链的成员按
//! `owner = 派生类型` 入集，判据因此不需要第二套祖先解析；TS class 自身未声明构造器且
//! 可解析继承链没有公共构造器时，同批补一条隐式默认构造器 `new`——判据与 bootstrap 的唯一取数面）；[`extract`] 是**单文件入口面**（只抽一份源
//! 文本），**本期产品路径零调用者**——判据与 bootstrap 一律经 `extract_element`，`extract`
//! 保留为「按文件而非按元素起草」这一能力面的预留接口（`extract/mod_test.rs` 的调用测的是
//! **接口正确性**，不是接线状态）；退出条件 = 首个「按文件起草」的 bootstrap 需求落地时
//! 接线。MUST NOT 为让判据变绿而新增产品调用者（「造消费者满足判据」比零调用者更坏），
//! MUST NOT 因本条把 `rust::extract_file` 的 `pub` 降级（删 `extract` 会让它产品侧零调用
//! 者，两件事必须一起不做）。
//!
//! **类型词汇三层各有唯一落点**（D43）：逻辑类型词汇 = [`ApiType`]；位置词汇 =
//! [`Position`]（`Param` / `Return` / `Field`，产品侧只此一处）；短形写出点 = 本文件的私有
//! `render`（仅 [`normalize_signature`] 与 [`signature_of`] 消费）。[`schema_type`] 是 JSON
//! Schema → 逻辑类型的单点，语言无关（「位置 × 语言 → 文本形」的映射在 `emit`，判据只调用
//! 本文件的公开函数、MUST NOT 自建第二份）。
//!
//! 边界：[`extract`]（与 `ts` / 归一纯函数）只吃调用方给的 `source`，零读盘、零写盘、
//! 零 spawn；[`extract_element`]（与 [`rust::extract_crate`]）按入口与闭包内目标文件、
//! 继承链祖先文件**读盘**，零写盘、零 spawn。

pub mod rust;
pub mod ts;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use crate::dto::ArchiElement;
use crate::scan::owner::{Owner, OwnerIndex};
use crate::scan::ts::TsResolver;

use super::paths::{self, Language};

/// 代码符号形态（封闭四值；构造器不单独成值——用 `is_constructor(name)` 判）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
    List(Box<ApiType>),
    /// `BTreeMap<K, V>` / `Record<K, V>`
    Map(Box<ApiType>),
    /// `Option<T>` / `T | null`
    Optional(Box<ApiType>),
    /// 具名类型
    Named(String),
    /// 无法归类（原文保留）
    Unknown(String),
}

/// 类型出现的位置（**位置词汇的唯一落点**，D43）。
///
/// 同一段 JSON Schema 在不同位置对应不同逻辑类型：`{"type": "string"}` 在入参位是
/// [`ApiType::Str`]（代码 `&str`）、在返回位与字段位是 [`ApiType::OwnedString`]
/// （代码 `String`）。故「schema → 逻辑类型」必须带位置，而位置词汇只在此处定义——
/// 两侧渲染器与判据一律 `use` 本枚举，MUST NOT 各建一份（`emit` 只负责
/// 「位置 × 语言 → 文本形」的映射，判据只调用本文件的 [`schema_type`] /
/// [`signature_of`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    /// 入参位
    Param,
    /// 返回位
    Return,
    /// 字段位与容器元素位（`items` / `additionalProperties`）
    Field,
}

/// 单参数（名字不参与签名比对，仅供 bootstrap 起草与人读）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiParam {
    /// 参数名
    pub name: String,
    /// 逻辑类型
    pub ty: ApiType,
    /// 可选（缺省值 / `Option` 语义）
    pub optional: bool,
}

/// 可见性（封闭四值，bootstrap 剪枝的机械判据）。
///
/// **词表封闭，本期可判值域按语言分列**：Rust 侧四值全可判（`pub mod` 链 / `pub(crate)` /
/// `#[cfg(test)]` 树 / 由调用方按引用事实降级 `Unused`）；TS 侧**生产面只产
/// [`Visibility::External`]**（有 `export`），其余三值留白——`Unused` 的降级路径存在但
/// 未接线（见下节），`CrateOnly` / `TestOnly` 的判据都是「谁引用了这个符号」这类跨文件
/// import 反向事实，而 TS 取数器只吃单文件 AST（`ts::extract_file(file, source)`），结构上
/// 拿不到；将来补齐所需的输入是 `scan` 的 `ImportFact`（specifier + `typeOnly`）与 knip
/// 报告的 files 条目。
///
/// **文件名族不得作 proxy**：`.test.` / `.spec.` / `__tests__` / `fixtures` 与引用关系无必然
/// 联系（`foo.test.ts` 可以只被生产代码 import，`foo.ts` 也可只被测试 import），用文件名冒充
/// `testOnly` 是伪判据，不是近似。
///
/// **`unused` 本期生产面不产出（未接线）**：knip 报告未接线（见待决 5 / 12），
/// [`crate::api::extract::ts::apply_knip_report`] 是**零产品调用者的预留接口**——它的签名与
/// 「`None` 即不降级」语义都已实现，`ts_test` 的五条用例测的是**接口正确性**，不是接线状态。
/// 接线是独立变更（需要确认 knip 报文形态与版本兼容性），MUST NOT 用「已实现」掩盖该留白。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    /// 跨元素可达（真承诺，保留）
    External,
    /// 仅同 crate 或同元素目录内可达（内部契约，降格保留）
    ///
    /// TS 侧本期不产出（留白，见枚举 doc）。
    CrateOnly,
    /// 全仓无引用者（伪公共，首选删除）
    Unused,
    /// 仅测试树引用（不进 API）
    ///
    /// TS 侧本期不产出（留白，见枚举 doc）。
    TestOnly,
}

impl Visibility {
    /// 线格式小写词。
    pub fn as_str(self) -> &'static str {
        match self {
            Visibility::External => "external",
            Visibility::CrateOnly => "crateOnly",
            Visibility::Unused => "unused",
            Visibility::TestOnly => "testOnly",
        }
    }

    /// 全部合法值（清单单点）。
    pub const ALL: [Visibility; 4] = [
        Visibility::External,
        Visibility::CrateOnly,
        Visibility::Unused,
        Visibility::TestOnly,
    ];
}

/// 符号在目标语言模块里的含义面（**导出类型轴**，与声明形态 [`ApiSymbolKind`] 正交）。
///
/// TS 由导出形态的 AST 判定：`export function` / `export const f = (…) => …` 是 `Value`，
/// `export interface` / `export type` 是 `Type`，class 与 enum 两者兼有；`export type {…}`
/// 的透传经 [`SymbolFace::type_only`] 取交集。Rust 由声明形态判定（函数 `Value`、
/// struct / enum `Both`、trait / type 别名 `Type`）——语言差异只在取数面，判据侧统一读本轴。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolFace {
    /// 仅类型含义（`interface` / `type` / trait）
    Type,
    /// 仅值含义（函数 / 非类型导出）
    Value,
    /// 类型与值双含义（class / enum）
    Both,
}

impl SymbolFace {
    /// `export type {…}` 的含义收窄：只剩类型面。值符号（函数 / 调用初始化式 const）
    /// **不消失**——它的类型含义仍可通过 `typeof` 使用；符号是否仅由 type-only 路径
    /// 到达由 [`ApiSymbol::type_only`] 记录，供 `apiUndeclared` 排除噪声。
    pub fn type_only(self) -> SymbolFace {
        SymbolFace::Type
    }

    /// 同一 `(name, kind, owner)` 经多条路径到达时的含义并集：任一路径导出值即有值面。
    pub fn union(self, other: SymbolFace) -> SymbolFace {
        match (self, other) {
            (SymbolFace::Both, _) | (_, SymbolFace::Both) => SymbolFace::Both,
            (SymbolFace::Type, SymbolFace::Value) | (SymbolFace::Value, SymbolFace::Type) => {
                SymbolFace::Both
            }
            (one, _) => one,
        }
    }
}

/// 一个候选代码符号（bootstrap 与判据共用的中间形态）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiSymbol {
    /// 符号名
    pub name: String,
    /// 归属类型名（方法 / 关联函数；自由函数为 `None`）
    pub owner: Option<String>,
    /// 声明形态
    pub kind: ApiSymbolKind,
    /// 导出类型轴（值 / 类型 / 两者；取数面按语言的 AST 判定）
    pub face: SymbolFace,
    /// 是否只经 type-only 导出路径到达（`export type`）：面已收窄为 `Type`，供
    /// `apiUndeclared` 排除类型面收窄带来的噪声；任一值路径到达即为 `false`。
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
    /// 定义所在文件（repo 相对 POSIX）
    ///
    /// 语言无关同义「这个符号写在哪」：TS 取抽取面（[`ts::extract_surface`] /
    /// [`ts::extract_file`]）的 `file` 形参（闭包一跳之后它就是目标文件，不再是入口）；
    /// Rust 取贯穿 [`rust::extract_crate`] 模块树的**当前模块文件**（内联 `mod` 与父同文件）。
    /// MUST NOT 填入口串——注记（[`crate::api::bootstrap`]）据此指向真实定义处，指错文件
    /// 比没有注记更坏。
    pub file: String,
    /// 可见性
    pub visibility: Visibility,
}

/// 按元素语言分派取数（未知语言 → 空 `Vec`——不猜测）。
///
/// 单文件形态（bootstrap 的入口文件面）：只抽这一份源文本。元素 `path` 为空时
/// `<root>` 取空串（[`paths::module_name`] 对空串返回空串，`crate_name` 只作诊断
/// 留痕，不影响抽取面）——**MUST NOT 索引 `path[0]`**：容器元素无 `path`，索引会
/// panic 而「无 path 的元素问它自己的符号集」是合法调用。
///
/// **显式留白（D52）：本期产品路径零调用者**——判据与 bootstrap 一律经 [`extract_element`]
/// （整元素导出集），本函数是**单文件入口面**的预留接口；`extract/mod_test.rs` 的调用测的是
/// **接口正确性**，不是接线状态。退出条件 = 首个「按文件而非按元素起草」的 bootstrap 需求
/// 落地时接线（届时同批补判据与 spec 措辞）。MUST NOT 新增产品调用者，MUST NOT 删除接口。
pub fn extract(element: &ArchiElement, file: &str, source: &str) -> Vec<ApiSymbol> {
    let element_root = paths::main_root(&element.path).unwrap_or_default();
    match paths::language_of(file) {
        Language::Rust => rust::extract_file(file, source, &paths::module_name(&element_root)),
        Language::TypeScript => ts::extract_file(file, source),
        Language::Unknown => Vec::new(),
    }
}

/// 整元素导出集（判据的「代码导出集」唯一取数面）：从实现入口出发，按语言决定是否走
/// 模块树——一个元素的公开面散在入口与它声明的各文件里，只看入口会把大部分操作判成缺失。
///
/// **Rust 分支**走 `mod` 树（[`rust::extract_crate`]），并在**嵌套元素边界截断**：属于
/// 后代元素的模块文件（`path` 根或其 `entry`）不入本元素的导出集——否则父元素的
/// `apiUndeclared` 会把子元素导出当噪声，`apiMissing` 也会被子模块同名实现遮住。**TS
/// 分支**走**入口导出闭包**（barrel 的内容天然全是 re-export，只看入口单文件对前端元素
/// 恒零产出）：从入口沿 `export … from` / `export * from` 递归并入目标文件的导出，同元素
/// 约束按 owner 子树裁（[`reexport_ok`]）——元素与元素表在这一分支参与同元素约束。
///
/// **继承链在同一取数面物化**（两种语言同一条判据口径：`owner = 派生类型`）：Rust 侧由
/// [`rust::extract_crate`] 的 supertrait / 默认方法展开完成；TS 侧由 [`Closure`] 在每个
/// 文件面沿 `extends` 链递归克隆祖先公共成员（同文件 / 具名 import / barrel / default
/// import 四路解析，`implements` 不入——它不提供实现）。继承成员保留定义处的 `file` /
/// `line`，判据的 `owner == class` 精确匹配不需要第二套规则；解析不到的祖先（外部包 /
/// mixin）跳过，不猜。**隐式构造器同批补齐**：class 自身未声明构造器（任意可见性）且可
/// 解析继承链没有公共构造器时，语言提供默认构造器——补一条无参 `new`（参数面归编译器，
/// 判据只判存在）。
///
/// 入口读不到 → 空 `Vec`（既有语义；缺口由 `apiEntryMissing` 报）；语言未知 → 空 `Vec`。
pub fn extract_element(
    root: &Path,
    elements: &[ArchiElement],
    element: &ArchiElement,
    entry: &str,
) -> Vec<ApiSymbol> {
    match paths::language_of(entry) {
        Language::Rust => {
            let boundaries = nested_boundaries(elements, element);
            rust::extract_crate(root, entry, &boundaries)
        }
        Language::TypeScript => {
            let owners = OwnerIndex::build(elements);
            Closure::new(root, &owners, element).collect(entry, None, false)
        }
        Language::Unknown => Vec::new(),
    }
}

/// 后代元素的取数边界（`path` 根 + `entry` 路径）：父元素走 `mod` 树时，命中边界的模块
/// 子树属于另一个元素，必须整体跳过。
///
/// 判定只认 **FQN 前缀后代**（`<父>.` 开头）；根 / 入口取归一后的 repo 相对形态
/// （[`paths::main_root`] / [`paths::checked_root`]），非法形态不入边界。空表 = 无后代。
fn nested_boundaries(elements: &[ArchiElement], element: &ArchiElement) -> Vec<String> {
    let mut boundaries: Vec<String> = Vec::new();
    for candidate in elements {
        if !is_descendant_fqn(&candidate.fqn, &element.fqn) {
            continue;
        }
        if let Some(root) = paths::main_root(&candidate.path) {
            boundaries.push(root);
        }
        if let Some(entry) = candidate.entry.as_deref() {
            if entry != paths::ENTRY_NONE {
                if let Some(normalized) = paths::checked_root(entry) {
                    boundaries.push(normalized);
                }
            }
        }
    }
    boundaries.sort();
    boundaries.dedup();
    boundaries
}

/// 入口导出闭包（TS 分支的递归状态；一次 [`extract_element`] 一个实例）。
///
/// `resolver` 带实例而非按调用新建：specifier 解析要编译就近 tsconfig，闭包内复用同一份
/// 缓存。`owners` 同理（归属索引只建一次）。
struct Closure<'a> {
    /// 观察根（repo 相对路径的锚）
    root: &'a Path,
    /// 归属索引（同元素约束的唯一依据）
    owners: &'a OwnerIndex,
    /// 取数元素（owner 子树比较的左侧）
    element: &'a ArchiElement,
    /// specifier 解析单点（[`crate::scan::ts::TsResolver`]，零第二份解析）
    resolver: TsResolver,
    /// 环防：键 =（目标文件, type-only 模式, 本次请求的名字集排序后）
    visited: BTreeSet<(String, bool, Option<Vec<String>>)>,
    /// 文件 → 导出面缓存（导出闭包与继承解析共用；同一文件只解析一次）
    surfaces: BTreeMap<String, ts::ExportSurface>,
}

impl<'a> Closure<'a> {
    /// 构造（`owners` 由调用方构建并持有——索引只建一次）。
    fn new(root: &'a Path, owners: &'a OwnerIndex, element: &'a ArchiElement) -> Closure<'a> {
        Closure {
            root,
            owners,
            element,
            resolver: TsResolver::new(root),
            visited: BTreeSet::new(),
            surfaces: BTreeMap::new(),
        }
    }

    /// 一层导出面：声明面按 `names` 过滤 + 具名 / 通配两面各递归一跳。
    ///
    /// `names = None` 即「全量面」（通配与入口起点），`Some` 即「只要这些名字」（具名
    /// re-export 精确取，别名 `A as B` 由调用方改名；class 成员随 owner 一起入集）。
    /// `type_only` 为真时整层只保留类型面（face 交集为空即丢弃，声明面与递归面一致）。
    /// 终止性由 `visited` 保证（键集 ⊆ 文件 × 模式 × ({`None`} ∪ 各 `local` 的单元素集)，
    /// 有限），**MUST NOT 再叠深度上限**——触顶就会多出「部分面冒充完整面」的第二套语义。
    /// 顺序 = 入口语句序 + 目标文件声明序，故同一输入两次调用逐字相等（不依赖哈希序）。
    fn collect(&mut self, file: &str, names: Option<&[String]>, type_only: bool) -> Vec<ApiSymbol> {
        if !self.visited.insert(visited_key(file, names, type_only)) {
            return Vec::new();
        }
        // 读不到（不在盘 / 仓外）⇒ 空集：取数器非权威，缺口由契约面判据显示
        let Some(surface) = self.surface_of(file) else {
            return Vec::new();
        };
        // 继承成员按派生 owner 物化。type-only 只收窄面、不丢成员：类的实例形状
        // （含继承成员与隐式构造器）仍是对外类型承诺。
        let inherited = self.inherited_members(file, &surface);
        let mut out: Vec<ApiSymbol> = surface
            .symbols
            .into_iter()
            .filter(|symbol| keeps_symbol(names, symbol))
            .map(|mut symbol| {
                if type_only {
                    symbol.face = symbol.face.type_only();
                    symbol.type_only = true;
                }
                symbol
            })
            .collect();
        // 继承成员与声明面同一名字过滤：具名名单只带出被请求的类型，MUST NOT 虚增
        out.extend(
            inherited
                .into_iter()
                .filter(|symbol| keeps_symbol(names, symbol))
                .map(|mut symbol| {
                    if type_only {
                        symbol.face = symbol.face.type_only();
                        symbol.type_only = true;
                    }
                    symbol
                }),
        );
        for export in surface.named {
            if !keeps(names, &export.exported) {
                continue;
            }
            let Some(target) = export_target(&mut self.resolver, file, &export.specifier) else {
                continue;
            };
            if !reexport_ok(self.owners, self.element, &target) {
                continue;
            }
            // 只取 `local`（具名名单精确，不虚增），入集名改为 `exported`（别名如实反映）
            let mut inherited = self.collect(
                &target,
                Some(std::slice::from_ref(&export.local)),
                type_only || export.type_only,
            );
            for symbol in &mut inherited {
                // 别名改名要穿透 class：类名本身改名，成员的 owner 跟随改名（成员名不变）
                if symbol.name == export.local {
                    symbol.name = export.exported.clone();
                }
                if symbol.owner.as_deref() == Some(export.local.as_str()) {
                    symbol.owner = Some(export.exported.clone());
                }
            }
            out.extend(inherited);
        }
        for star in surface.star {
            let Some(target) = export_target(&mut self.resolver, file, &star.specifier) else {
                continue;
            };
            if !reexport_ok(self.owners, self.element, &target) {
                continue;
            }
            out.extend(self.collect(&target, None, type_only || star.type_only));
        }
        dedupe(out)
    }

    /// 文件 → 导出面（读盘 / 解析缓存：导出闭包与继承解析共用，同一文件只解析一次）。
    fn surface_of(&mut self, file: &str) -> Option<ts::ExportSurface> {
        if let Some(surface) = self.surfaces.get(file) {
            return Some(surface.clone());
        }
        let source = std::fs::read_to_string(self.root.join(file)).ok()?;
        let surface = ts::extract_surface(file, &source);
        self.surfaces.insert(file.to_owned(), surface.clone());
        Some(surface)
    }

    /// 继承成员物化：对每个导出的 class / interface，沿 `extends` 链递归克隆祖先公共
    /// 成员，`owner = 派生类型名`。own / 近祖先同名优先；解析不到的祖先跳过（不猜）。
    ///
    /// **隐式构造器同批补齐**：class 自身未声明构造器（任意可见性）且可解析的继承链没有
    /// 公共构造器时，语言自动提供默认构造器（派生类把参数转发给 `super`）——补一条无参
    /// `new`，否则契约声明 `x-constructor` 而代码用隐式构造器时恒报 `apiMissing`。
    ///
    /// **type-only 同批收窄**：`export type { Base }` / `export type { Base as B }` 的
    /// 继承成员与取回的声明面符号同口径（`face.type_only()` + `type_only = true`）。
    fn inherited_members(&mut self, file: &str, surface: &ts::ExportSurface) -> Vec<ApiSymbol> {
        let exported: BTreeSet<&str> = surface
            .symbols
            .iter()
            .filter(|symbol| symbol.kind != ApiSymbolKind::Function)
            .map(|symbol| symbol.name.as_str())
            .collect();
        let mut inherited = Vec::new();
        for declaration in &surface.declarations {
            if !exported.contains(declaration.name.as_str()) {
                continue;
            }
            let mut seen: BTreeSet<String> = declaration
                .members
                .iter()
                .map(|member| member.name.clone())
                .collect();
            let mut visited: BTreeSet<(String, String)> = BTreeSet::new();
            let mut resolving: BTreeSet<(String, String)> = BTreeSet::new();
            let mut materialized = Vec::new();
            self.collect_ancestor_members(
                file,
                &declaration.ancestors,
                &declaration.name,
                &mut seen,
                &mut visited,
                &mut resolving,
                &mut materialized,
            );
            if !declaration.is_interface
                && !declaration.declares_constructor
                && !seen.contains("new")
            {
                materialized.push(ts::implicit_constructor(declaration, file));
            }
            if declaration.type_only {
                for symbol in &mut materialized {
                    symbol.face = symbol.face.type_only();
                    symbol.type_only = true;
                }
            }
            inherited.extend(materialized);
        }
        inherited
    }

    /// 一条派生类型的祖先链递归：先取祖先 own 成员（近祖先优先），再下钻它的祖先。
    /// `visited` 按（声明文件, 声明名）防菱形重复；`seen` 按成员名保证 own / 近祖先优先。
    #[allow(clippy::too_many_arguments)]
    fn collect_ancestor_members(
        &mut self,
        file: &str,
        ancestors: &[ts::Ancestor],
        owner: &str,
        seen: &mut BTreeSet<String>,
        visited: &mut BTreeSet<(String, String)>,
        resolving: &mut BTreeSet<(String, String)>,
        out: &mut Vec<ApiSymbol>,
    ) {
        for ancestor in ancestors {
            let Some((declaration_file, declaration)) =
                self.resolve_decl(file, ancestor, resolving)
            else {
                continue;
            };
            if !visited.insert((declaration_file.clone(), declaration.name.clone())) {
                continue;
            }
            for member in &declaration.members {
                if !seen.insert(member.name.clone()) {
                    continue;
                }
                let mut inherited = member.clone();
                inherited.owner = Some(owner.to_owned());
                out.push(inherited);
            }
            self.collect_ancestor_members(
                &declaration_file,
                &declaration.ancestors,
                owner,
                seen,
                visited,
                resolving,
                out,
            );
        }
    }

    /// 祖先名 → 声明。解析顺序：同文件声明 → 具名 import（含 barrel re-export）→
    /// default import；`ns.Base` 只在 `ns` 是 namespace import 时解析。解析不到
    /// （外部包 / mixin 一类复杂表达式）⇒ `None`（不猜）。
    fn resolve_decl(
        &mut self,
        file: &str,
        ancestor: &ts::Ancestor,
        resolving: &mut BTreeSet<(String, String)>,
    ) -> Option<(String, ts::TypeDecl)> {
        let surface = self.surface_of(file)?;
        if let Some(namespace) = &ancestor.namespace {
            let binding = surface.imports.get(namespace)?;
            if !binding.namespace {
                return None;
            }
            let target = export_target(&mut self.resolver, file, &binding.specifier)?;
            return self.find_exported_decl(&target, &ancestor.name, resolving);
        }
        if let Some(declaration) = surface
            .declarations
            .iter()
            .find(|declaration| declaration.name == ancestor.name)
        {
            return Some((file.to_owned(), declaration.clone()));
        }
        let binding = surface.imports.get(&ancestor.name)?;
        let target = export_target(&mut self.resolver, file, &binding.specifier)?;
        if binding.namespace {
            return None;
        }
        match &binding.imported {
            Some(imported) => self.find_exported_decl(&target, imported, resolving),
            None => self.find_exported_decl(&target, "default", resolving),
        }
    }

    /// 目标文件的导出声明：本文件声明 → 具名 re-export（含别名）→ 通配 re-export；
    /// `default` 走目标文件的 `default_declaration`。`resolving` 防 re-export 环。
    fn find_exported_decl(
        &mut self,
        file: &str,
        name: &str,
        resolving: &mut BTreeSet<(String, String)>,
    ) -> Option<(String, ts::TypeDecl)> {
        if !resolving.insert((file.to_owned(), name.to_owned())) {
            return None;
        }
        let surface = self.surface_of(file)?;
        let lookup = if name == "default" {
            surface.default_declaration.as_deref().unwrap_or(name)
        } else {
            name
        };
        if let Some(declaration) = surface
            .declarations
            .iter()
            .find(|declaration| declaration.name == lookup)
        {
            return Some((file.to_owned(), declaration.clone()));
        }
        for export in &surface.named {
            if export.exported != name {
                continue;
            }
            let Some(target) = export_target(&mut self.resolver, file, &export.specifier) else {
                continue;
            };
            if let Some(found) = self.find_exported_decl(&target, &export.local, resolving) {
                return Some(found);
            }
        }
        // `export * from` 不转发 default 导出；default 解析只能停在具名 re-export / 本文件
        if name != "default" {
            for star in &surface.star {
                let Some(target) = export_target(&mut self.resolver, file, &star.specifier) else {
                    continue;
                };
                if let Some(found) = self.find_exported_decl(&target, name, resolving) {
                    return Some(found);
                }
            }
        }
        None
    }
}

/// 同元素约束（**唯一判据**）：re-export 目标 SHALL 归属本元素或其子元素。
///
/// FQN 按 `.` 分段比较（`"{fqn}."` 前缀），MUST NOT 裸 `starts_with(element.fqn)`——否则
/// `…Components.Agent` 会误认 `…Components.AgentFoo`。`Owner::None` 一律拒绝（不放行）：
/// 无元素认领的文件不是本元素的公共面。
fn reexport_ok(owners: &OwnerIndex, element: &ArchiElement, target: &str) -> bool {
    match owners.owner_of(target) {
        Owner::Element { fqn, .. } => fqn == element.fqn || is_descendant_fqn(&fqn, &element.fqn),
        Owner::None => false,
    }
}

/// FQN 严格后代判据（**唯一分段实现**）：`candidate` 以 `ancestor + "."` 开头。
///
/// MUST NOT 裸 `starts_with(ancestor)`——`…Components.Agent` 会误认
/// `…Components.AgentFoo`。跨元素取数边界与 TS re-export 约束共用本函数。
fn is_descendant_fqn(candidate: &str, ancestor: &str) -> bool {
    candidate.starts_with(&format!("{ancestor}."))
}

/// specifier → 目标文件（repo 相对）；解析失败或目标不是 TS 面 ⇒ `None`（静默跳过）。
///
/// 解析走 [`TsResolver::resolve`] 单点（`baseUrl` / `paths` / 别名 / 扩展名 / index 折叠），
/// 零第二份。语言过滤用 [`paths::language_of`]——resolver 的扩展名表含 `.json`，而 JSON
/// 不是导出面。**不记 `unresolved`**：那是依赖边抽取的账，取数器非权威。
fn export_target(resolver: &mut TsResolver, file: &str, specifier: &str) -> Option<String> {
    let target = resolver.resolve(file, specifier)?;
    matches!(paths::language_of(&target), Language::TypeScript).then_some(target)
}

/// 环防键（名字集排序后再作键：同一集合的不同到达序不重复展开；模式位区分 value /
/// type-only 两种含义——同一文件在两种模式下必须各展开一次）。
fn visited_key(
    file: &str,
    names: Option<&[String]>,
    type_only: bool,
) -> (String, bool, Option<Vec<String>>) {
    let mut sorted = names.map(<[String]>::to_vec);
    if let Some(sorted) = &mut sorted {
        sorted.sort();
    }
    (file.to_owned(), type_only, sorted)
}

/// 具名透传名单的名字判据（`None` = 全量面；`Some` = 只要这些**对外名**）。
fn keeps(names: Option<&[String]>, name: &str) -> bool {
    match names {
        Some(names) => names.iter().any(|candidate| candidate == name),
        None => true,
    }
}

/// 声明面符号判据：自由符号按名字匹配；**class 成员随 owner 匹配**——请求 `Widget`
/// 时类本身与它的方法一起入集（成员名不是导出名，不得按名字单独匹配被请求）。
fn keeps_symbol(names: Option<&[String]>, symbol: &ApiSymbol) -> bool {
    match names {
        None => true,
        Some(names) => names.iter().any(|requested| match symbol.owner.as_deref() {
            Some(owner) => owner == requested.as_str(),
            None => symbol.name.as_str() == requested.as_str(),
        }),
    }
}

/// 去重（键 = `(name, kind, owner)`，保留首次出现、**含义面取并集**）：同一符号经多条
/// 路径到达只留一条；MUST NOT 按结构去重（两个同名字不同类型不得合并）。`owner` 进键是
/// 因为两个 class 的同名方法必须并存（成员身份 = 类名 + 方法名）；face 取并集是因为
/// type-only 与 value 两条路径到达同一名字时，值面不得被先到的类型面遮住。
fn dedupe(symbols: Vec<ApiSymbol>) -> Vec<ApiSymbol> {
    let mut kept: Vec<ApiSymbol> = Vec::with_capacity(symbols.len());
    for symbol in symbols {
        if let Some(existing) = kept.iter_mut().find(|existing| {
            existing.name == symbol.name
                && existing.kind == symbol.kind
                && existing.owner == symbol.owner
        }) {
            existing.face = existing.face.union(symbol.face);
            // 任一路径是值路径 ⇒ 该符号不再算 type-only 来源
            existing.type_only = existing.type_only && symbol.type_only;
            continue;
        }
        kept.push(symbol);
    }
    kept
}

/// 归一签名（`fn(<类型序列>) -> <返回类型>`）：参数名 / 空白 / 多行排列不参与，故
/// 契约 `input: string` 与代码 `input: &str` 归一后一致。判据比对与 bootstrap 投影
/// 共用本函数（MUST NOT 各写一份）。带错误通道时出短形 `result<T, E>`。
pub fn normalize_signature(symbol: &ApiSymbol) -> String {
    let params = symbol
        .params
        .iter()
        .map(|param| render(&param.ty))
        .collect::<Vec<String>>()
        .join(", ");
    match &symbol.throw {
        Some(throw) => format!(
            "fn({params}) -> result<{}, {}>",
            render(&symbol.returns),
            render(throw)
        ),
        None => format!("fn({params}) -> {}", render(&symbol.returns)),
    }
}

/// 契约侧归一签名（与 [`normalize_signature`] 同一短形词汇；判据的唯一契约侧写出点）。
///
/// 入参是 `api-op` fence 原文：既接受裸形态（`params` / `returns` / `throw` / `async`），
/// 也接受 `{"x-function": …}` 包裹形态（装配后的 `properties` 值即该形态）。逐参数
/// `schema_type(param["schema"] 或 param, Position::Param)`，**`optional == true` 的参数
/// 包 [`ApiType::Optional`]**（漏该分支即「契约写可选参数、代码写 `Option<T>`」恒不等，
/// 属静默假阳）；返回位走 `Position::Return`，`throw` 同在返回位并折进短形
/// `result<T, E>`。缺 `params` / `returns` 时按空序列 / 空返回处理（与代码侧 `()` 的
/// [`ApiType::Unknown`] 留痕同形）。
pub fn signature_of(signature: &Value) -> String {
    let function = signature.get("x-function").unwrap_or(signature);
    let params = function
        .get("params")
        .and_then(Value::as_array)
        .map(|params| {
            params
                .iter()
                .map(|param| {
                    let ty = schema_type(param.get("schema").unwrap_or(param), Position::Param);
                    let ty = if param.get("optional").and_then(Value::as_bool) == Some(true) {
                        ApiType::Optional(Box::new(ty))
                    } else {
                        ty
                    };
                    render(&ty)
                })
                .collect::<Vec<String>>()
                .join(", ")
        })
        .unwrap_or_default();
    let returns = match function.get("returns") {
        Some(schema) => render(&schema_type(schema, Position::Return)),
        // 空返回是「无结果」而非「未知类型」，故不落 `Unknown` 的 `?` 前缀（与代码侧
        // 零返回的 `Unknown("()")` 同形命名，两侧都写 `()`）
        None => "()".to_owned(),
    };
    match function.get("throw") {
        Some(schema) => format!(
            "fn({params}) -> result<{returns}, {}>",
            render(&schema_type(schema, Position::Return))
        ),
        None => format!("fn({params}) -> {returns}"),
    }
}

/// 可空形状识别的一次判定结果（[`nullable_breakdown`] 的产出）。
///
/// `non_null` = 可渲染的非空分支（`None` = 纯 `null` 档，无任何非空分支可取）；
/// `explicit_null` = 显式 null 的存在，是渲染面 `| null` 的**唯一依据**（渲染器 MUST NOT
/// 回到 `schema.get("type")` 二次判 null）。分支数组里的 null 分支走 `Cow::Borrowed`
/// （零克隆），`type` 数组形态走 `Cow::Owned`（窄化克隆，与既有 `nullable_inner`
/// 同一次开销）。
#[derive(Debug, Clone)]
pub(crate) struct NullableBreakdown<'a> {
    /// 可渲染的非空分支（`None` = 纯 `null` 档）
    pub non_null: Option<Cow<'a, Value>>,
    /// 显式 null 的存在（渲染面 `| null` 的唯一依据）
    pub explicit_null: bool,
}

/// 可空**形状**识别的唯一单点：`Option::Some` ⟺ schema 含显式 null。
///
/// 三分支（纯 `null` 的 `type` / 含 `null` 的 `type` 数组 / `anyOf`-`oneOf` 内含
/// `{"type": "null"}` 的分支数组）的识别在此整体收口，判据面（[`schema_type`] 的
/// nullable 一支）与两侧渲染面（`emit::{ts,rust}::value_type`）共用同一份判定——两端
/// 各写一份即「判据认得、渲染不认得」的不对称。
///
/// **本函数不收字段级语境**：可选轴不属它（可选性只在字段级单点判定），MUST NOT 因
/// 可选性扩参——同一 schema 片段在必填位与可选位必须判出同值。
/// 多分支 union 沿用既有「取首个非空分支」语义（完整表达不在本期）。
pub(crate) fn nullable_breakdown(schema: &Value) -> Option<NullableBreakdown<'_>> {
    if let Some(branches) = schema
        .get("anyOf")
        .or_else(|| schema.get("oneOf"))
        .and_then(Value::as_array)
    {
        if branches.iter().any(is_null_schema) {
            return Some(NullableBreakdown {
                non_null: branches
                    .iter()
                    .find(|branch| !is_null_schema(branch))
                    .map(Cow::Borrowed),
                explicit_null: true,
            });
        }
    }
    match schema.get("type") {
        Some(Value::String(kind)) if kind == "null" => Some(NullableBreakdown {
            non_null: None,
            explicit_null: true,
        }),
        Some(Value::Array(kinds)) => {
            let mut names: Vec<&str> = kinds.iter().filter_map(Value::as_str).collect();
            if !names.contains(&"null") {
                return None;
            }
            names.retain(|name| *name != "null");
            let Some(inner_kind) = names.first() else {
                return Some(NullableBreakdown {
                    non_null: None,
                    explicit_null: true,
                });
            };
            let mut narrowed = schema.as_object()?.clone();
            narrowed.insert("type".to_owned(), Value::String((*inner_kind).to_owned()));
            Some(NullableBreakdown {
                non_null: Some(Cow::Owned(Value::Object(narrowed))),
                explicit_null: true,
            })
        }
        // 三形态穷尽（字符串 `null` / 类型数组 / 其余），零兜底臂：语言与形态的分派都不
        // 猜测——兜底臂会让「新形态」静默落进某个既有分支
        Some(_) | None => None,
    }
}

/// JSON Schema 片段 → 逻辑类型（**schema → 类型的唯一单点**，D43）。
///
/// 语言无关：产出 [`ApiType`]，**零语言文本形**（`&str` / `Vec<T>` / `Record<…>` 一类是
/// `emit` 的射程）。判据与两侧渲染器一律经本函数取逻辑类型，MUST NOT 各写一份映射。
///
/// 判序固定：`$ref` → [`ApiType::Named`]（`ref_name` 剥 `#/$defs/` 取末段，与代码侧
/// 具名类型同口径——契约「引用」与代码「裸名」归一成同一短形）；nullable 三分支 →
/// [`ApiType::Optional`]；其余按 `type` 分派（`string` 按位置分流 `Str` /
/// `OwnedString`，`array` 与对象型 `additionalProperties` 的内容位固定
/// [`Position::Field`]）。
///
/// nullable 一支的**形状识别**在 [`nullable_breakdown`]，本函数只消费其非空分支——渲染面
/// 同源取数，MUST NOT 保留「判据认得、渲染不认得」的不对称。
pub fn schema_type(schema: &Value, position: Position) -> ApiType {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        return ApiType::Named(super::ref_name(reference));
    }
    if let Some(inner) = nullable_inner(schema, position) {
        return ApiType::Optional(Box::new(inner));
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("string") => match position {
            Position::Param => ApiType::Str,
            Position::Return | Position::Field => ApiType::OwnedString,
        },
        Some("integer") => ApiType::Int,
        Some("number") => ApiType::Float,
        Some("boolean") => ApiType::Bool,
        Some("array") => ApiType::List(Box::new(match schema.get("items") {
            Some(items) => schema_type(items, Position::Field),
            None => ApiType::Unknown(String::new()),
        })),
        Some("object") => match schema
            .get("additionalProperties")
            .filter(|value| value.is_object())
        {
            Some(values) => ApiType::Map(Box::new(schema_type(values, Position::Field))),
            None => ApiType::Unknown("object".to_owned()),
        },
        Some(other) => ApiType::Unknown(other.to_owned()),
        None => ApiType::Unknown(String::new()),
    }
}

/// nullable 三分支（`"type": "null"` / 含 `"null"` 的 `type` 数组 / 分支数组内含
/// `{"type": "null"}` 分支）→ 非空分支的逻辑类型（由 [`schema_type`] 包成
/// [`ApiType::Optional`]）。非 nullable 形态 → `None`（交回常规分派）。
///
/// 位置语义不因 nullable 改变：`{"type": ["string", "null"]}` 在入参位仍按
/// [`Position::Param`] 解成 `Str`，故「契约写可选参数」与「代码写 `Option<T>`」两侧同形。
///
/// 形状识别已收口到 [`nullable_breakdown`]（判据面与两侧渲染面共用）。
fn nullable_inner(schema: &Value, position: Position) -> Option<ApiType> {
    let breakdown = nullable_breakdown(schema)?;
    Some(match breakdown.non_null {
        Some(inner) => schema_type(inner.as_ref(), position),
        None => ApiType::Unknown("null".to_owned()),
    })
}

/// `{"type": "null"}` 判据（nullable 分支的识别面）。
fn is_null_schema(schema: &Value) -> bool {
    schema.get("type").and_then(Value::as_str) == Some("null")
}

/// 逻辑类型的规范短形（**唯一写出点**，D43）。
///
/// 唯一消费方是同文件的 [`normalize_signature`] 与 [`signature_of`]（公开函数），故
/// **保持私有**——升格为 `pub` 即成为「仅测试可见的导出」。`String` → `str`、
/// `OwnedString` → `String`、…、`Unknown(raw)` → `?raw`；`emit` / `check` MUST NOT 各拼
/// 一份短形。
fn render(ty: &ApiType) -> String {
    match ty {
        ApiType::Str => "str".to_owned(),
        ApiType::OwnedString => "String".to_owned(),
        ApiType::Int => "int".to_owned(),
        ApiType::Float => "float".to_owned(),
        ApiType::Bool => "bool".to_owned(),
        ApiType::List(inner) => format!("list<{}>", render(inner)),
        ApiType::Map(inner) => format!("dict<{}>", render(inner)),
        ApiType::Optional(inner) => format!("optional<{}>", render(inner)),
        ApiType::Named(name) => name.clone(),
        ApiType::Unknown(raw) => format!("?{raw}"),
    }
}

#[cfg(test)]
mod mod_test;
#[cfg(test)]
mod rust_test;
#[cfg(test)]
mod ts_test;
