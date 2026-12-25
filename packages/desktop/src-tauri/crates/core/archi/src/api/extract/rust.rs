//! Rust 声明抽取（`syn`，AST 归一——MUST NOT 用正则抽签名：多行签名占 `pub fn` 的
//! 30–62%，单行 `grep` 抽取会截半）。
//!
//! **单文件入口 [`extract_file`]**：只抽一个文件里的 `pub` 项（按文件起草的逐文件面）。
//! **整包入口 [`extract_crate`]**：从实现入口出发沿 `mod` 声明递归走模块树（这是判据
//! 「代码导出集」的唯一取数面——一个 crate 的公开面散在 `lib.rs` 与它声明的各模块
//! 文件里，只看入口文件会把大部分操作判成缺失）。
//!
//! 抽取面：`pub struct` → 类型、`pub trait` → trait、`pub enum` → 枚举、`pub type` → 类型（face = Type）、
//! 自由 `pub fn`、`impl` 内 `pub fn` 与 **trait body 内的方法** → 函数（`owner` = 接收类型名 / trait 名；
//! trait impl 的方法没有 `pub` 限定词，按 `owner` = `self` 类型入表）。**构造器如实抽名、
//! 不过滤**（构造器不单独成形态，判据按名字判）。
//!
//! **继承链在收集后展开**（[`expand_inherited`]）：① `trait Derived: Base` 的 Base 方法
//! 克隆为 `owner = Derived`（supertrait 路径末段解析，深链 / 环防；own 同名优先）；
//! ② `impl Trait for C` 未覆盖的 trait 默认方法克隆为 `owner = C`（只对本地声明、可在
//! 本元素符号集里解析的 trait 生效）。trait impl 的 own 方法本身已按 `owner = C` 入表，
//! 不依赖 `…Protocol` 命名；`Deref` 目标方法、外部 trait 的默认方法、宏生成 `mod` /
//! `include!` 与边界外 supertrait 仍在射程外（不猜、零 panic）。
//!
//! **`ApiSymbol.file` = 该符号所在的模块文件**（repo 相对）：子模块里的 `pub fn` 指向子模块
//! 文件，**内联 `mod` 与父同文件**。它由 [`walk_items`] / [`walk_modules`] 贯穿的同一个
//! 「当前模块文件」形参给出——MUST NOT 用入口串顶替（`pub fn` 写在 `src/op.rs`、注记却写
//! `src/lib.rs` 就是注解说谎）。
//!
//! `visibility` 四值判据：经 `pub mod` 链或 glob 边出线可达 → `External`；`pub(crate)` /
//! 私有 `mod` 内的 `pub` → `CrateOnly`；`#[cfg(test)]` 子树 → `TestOnly`；`Unused` 由调用方
//! 按引用事实降级（本模块不造第二套死代码扫描）。
//!
//! **inherent 方法的可达性按接收类型判**（本仓真实形态：`impl LocalArchiCheck` 写在私有
//! 模块里，类型本身经 `pub use` 出线）：类型 `External` 时其 `pub` 方法同为 `External`。
//!
//! **两处取数面的结构前提**（D44，缺任一条则自有协议文件的元素上恒假阳）：① `mod` 带
//! `#[path = "…"]` 时按**属性值相对当前模块目录**定位目标文件（协议文件落实现入口同级、值
//! 为同目录文件名，即靠它进符号集）；② `pub use <路径>::*` 的**完整路径段**经
//! [`resolve_module`] 命中模块表后，由 glob 边并入可达闭包（[`resolve_glob_reachability`]）
//! 与导出展开（[`resolve_aliases`]）——通配不再按 ident 名撞、也不限 crate 根一层。
//!
//! **`#[path]` 读盘面与写盘面同一条限根纪律**（D49）：定位走三步——① **反斜杠归一在折叠
//! 之前**（`split('/')` 切不开 `\`，整串会被当单段名原样入栈 ⇒ `Path::join` 的纯拼接不折叠
//! `..` ⇒ Windows 上逐级上溯到观察根之外）；② 分段折叠（`""` / `.` 跳过、`..` 弹栈、栈空即
//! 拒）；③ **`join` 后复核**目标仍在观察根之下（`starts_with(root)`）。任一步不成立即**不
//! 命中该子树**（零 `ApiError` 变体、零 panic）。这与 `scan/rust.rs` 的 `normalize_rel` /
//! `docs.rs` 的 `resolved_within` 是同一条纪律，本处是**同一形态的第三处**——MUST NOT 抽跨
//! crate 公共归一函数（三处入参面不同：本处还要回带「该文件的父目录」作下一层模块目录）。
//!
//! **glob 统一解析**（`pub use x::*` 只有一套）：完整路径段进 `GlobFact` → 整段模块路径
//! 解析（[`resolve_module`]）→ 可达闭包（`ModEdge` 的 `pub` 边 + glob 边）→ 回写
//! `modules[*].reachable` → `declared_pub` 后提升 → `resolve_aliases` 的 exports 展开（全
//! kind；显式压 glob；两条 glob 同名不同 index 不登记）。可达性 / 名字面 / 导出展开三面都是
//! 同一份解析结果的消费方。
//!
//! **已知近似**：`#[path]` 值越出观察根（绝对路径 / 盘符 / `..` 上溯到根之上）一律不命中；
//! 宏生成的 `mod` / `include!` 仍在射程外。这二者都不冒充精确结果——模型里没有的元素即无
//! 路径可派生。
//!
//! 边界：读入口文件与它声明的模块文件（`mod` 定位失败即跳过该子树）；零写盘、零 spawn、
//! 零宏展开。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use proc_macro2::Span;
use syn::spanned::Spanned;

use super::{ApiParam, ApiSymbol, ApiSymbolKind, ApiType, SymbolFace, Visibility};
use crate::api::paths;

/// 单文件抽取（`file` = 该符号的定义文件，`crate_name` 保留以便未来区分同名 crate 符号）。
pub fn extract_file(file: &str, source: &str, crate_name: &str) -> Vec<ApiSymbol> {
    let Ok(parsed) = syn::parse_file(source) else {
        // 语法错即零符号（近似误差如实留痕，MUST NOT 猜）
        return Vec::new();
    };
    let mut collected = Collected::default();
    walk_items(&parsed.items, "", true, false, file, true, &mut collected);
    register_module(&mut collected, "", 0, true, false, file);
    collect_use_facts(&parsed.items, "", true, false, &mut collected);
    // 不跑 `resolve_glob_reachability`：本入口没有模块树（`walk_modules` 不跑 ⇒ 无模块边），
    // 而那里的 `declared_pub` 后提升会把内联私有 `mod` 的 `pub` 符号按「根可达」误提——
    // 内联体的可达性已在 `walk_items` 里按 `reachable && is_pub` 判过。
    resolve_aliases(&mut collected);
    expand_inherited(&mut collected);
    propagate_owners(&mut collected.symbols);
    let _ = crate_name;
    collected.symbols
}

/// 整包抽取：从实现入口出发走模块树（`root` = 观察根，`entry` = 入口 repo 相对路径）。
///
/// `boundaries` = **后代元素边界**（`path` 根 / `entry`，见 [`super::extract_element`]）：
/// 定位到的模块文件命中边界即跳过该子树——该模块属于另一个元素，不是本元素的公开面。
///
/// 入口读不到 → 空 `Vec`（缺口由 `apiEntryMissing` 报）；模块定位失败 → 跳过该子树
/// （宏生成 `mod` 的已知近似）。
pub fn extract_crate(root: &Path, entry: &str, boundaries: &[String]) -> Vec<ApiSymbol> {
    let entry_path = root.join(entry);
    let Ok(source) = fs::read_to_string(&entry_path) else {
        return Vec::new();
    };
    let Ok(parsed) = syn::parse_file(&source) else {
        return Vec::new();
    };
    let mut collected = Collected::default();
    walk_items(&parsed.items, "", true, false, entry, false, &mut collected);
    register_module(&mut collected, "", 0, true, false, entry);
    collect_use_facts(&parsed.items, "", true, false, &mut collected);
    // 模块树：`mod` 声明（带 `;` 无 body）按 `mod.rs` / `<名>.rs` / `#[path]` 定位后递归
    let module_dir = module_dir(entry);
    walk_modules(
        &parsed.items,
        root,
        &module_dir,
        entry,
        true,
        false,
        boundaries,
        "",
        &mut collected,
    );
    // 管线次序不可换：glob 边与可达闭包先回写 `modules[*].reachable`（`resolve_aliases` 的
    // 三判定读它）→ 别名解析（`Rename` 叶克隆物化、`Name` 叶原地升级）→ trait 继承展开 →
    // owner 传播（继承方法 / 默认方法此时才存在）。
    resolve_glob_reachability(&mut collected);
    resolve_aliases(&mut collected);
    // 继承链在整棵模块树收齐后展开：trait 方法 / supertrait / trait impl 的默认方法
    // 都按「派生类型拥有」物化，判据的 `owner == class` 匹配因此不需要第二套规则。
    expand_inherited(&mut collected);
    propagate_owners(&mut collected.symbols);
    collected.symbols
}

/// 整包抽取的累加面（符号集 + 模块 / glob / 继承链事实；打包成一项以免递归参数继续
/// 膨胀）。
#[derive(Default)]
struct Collected {
    /// 已抽到的符号（声明序）
    symbols: Vec<ApiSymbol>,
    /// trait 声明（supertrait 链与默认方法名；继承展开的输入）
    traits: Vec<TraitInfo>,
    /// trait impl（默认方法补齐的输入；仅记有 `self` 类型名的 impl）
    impls: Vec<ImplInfo>,
    /// 逻辑模块路径表（键 = `mod` ident 从 crate 根拼出的路径，crate 根键 = `""`）
    modules: BTreeMap<String, ModuleEntry>,
    /// 各模块的 `pub use` 事实（`Rename` 叶克隆物化、`Name` 叶原地升级的输入）
    use_facts: Vec<UseFact>,
    /// 各模块 `pub use <路径>::*` 的事实（完整路径段；可达闭包与 exports 展开的输入）
    globs: Vec<GlobFact>,
    /// 模块父子边（`walk_modules` 登记；可达闭包的输入）
    mod_edges: Vec<ModEdge>,
    /// 已解析的生产 glob 边（[`resolve_glob_reachability`] 产出）
    glob_edges: Vec<GlobEdge>,
    /// 声明 `pub` ∧ 非 test 的符号下标 + 所在模块路径（`declared_pub` 后提升的唯一依据）
    declared_pub: Vec<(usize, String)>,
    /// 边界命中模块的自由符号名字表（键 = 该模块的逻辑路径；只读供别名解析查，
    /// **不**并入本元素导出集）
    boundary_symbols: BTreeMap<String, Vec<ApiSymbol>>,
}

/// 一条 `pub use <路径>::*` 的事实（根 / 内联 / 文件模块共用一份形态）。
struct GlobFact {
    /// 该 `use` 所在的逻辑模块路径
    module: String,
    /// 目标模块路径段（**完整**：含 `crate` / `self` / `super` 前缀段）
    segments: Vec<String>,
    /// 该 `use` 是否位于 `#[cfg(test)]` 子树
    in_test: bool,
    /// 是否 `pub`（只收 `is_pub` 的 use 项）
    public: bool,
}

/// 模块父子边（内联 / 文件两支登记）：`is_pub` = `pub mod` 声明，`in_test` = 测试子树。
struct ModEdge {
    /// 父模块的逻辑路径（crate 根 = `""`）
    parent: String,
    /// 子模块的逻辑路径
    child: String,
    /// 子模块是否以 `pub mod` 声明
    is_pub: bool,
    /// 子模块是否位于 `#[cfg(test)]` 子树
    in_test: bool,
}

/// 已解析的生产 glob 边（`#[cfg(test)]` 的 glob 与解析不到 / 边界目标不产边）。
#[derive(Clone)]
struct GlobEdge {
    /// glob 所在模块（`pub use x::*` 的持有者）
    parent: String,
    /// glob 目标模块（`resolve_module` 命中的 `modules` 键）
    child: String,
}

/// 一个逻辑模块的登记事实（模块表条目）。
struct ModuleEntry {
    /// 该模块内直接声明的符号在 `symbols` 里的下标（`owner == None`，声明序）
    direct: Vec<usize>,
    /// 该模块是否经 `pub mod` 链或 glob 边出线可达（[`resolve_glob_reachability`] 回写）
    reachable: bool,
    /// 该模块是否位于 `#[cfg(test)]` 子树
    in_test: bool,
    /// 该模块的定义文件（repo 相对；内联 mod 与父同文件）
    #[allow(dead_code)]
    file: String,
}

/// 一条模块内 `pub use` 的事实（`Rename` 叶保原路径与别名，`Name` 叶保原路径与原名）。
#[derive(Clone)]
struct UseFact {
    /// 该 `use` 所在的逻辑模块路径
    module: String,
    /// 所在模块是否经 `pub mod` 链可达（walk 时的快照；解析时以模块表回写值为准）
    reachable: bool,
    /// 该 `use` 是否位于 `#[cfg(test)]` 子树
    in_test: bool,
    /// 是否 `pub`（只收 `is_pub` 的 use 项）
    public: bool,
    /// 原路径段（含原名；`a::b::validate` → `["a", "b", "validate"]`）
    segments: Vec<String>,
    /// 本模块内的引入名（`Rename` 叶 = 别名，`Name` 叶 = 原名）
    local: String,
    /// 是否 `as` 别名叶（`Rename` 叶克隆物化，`Name` 叶原地升级）
    renamed: bool,
}

/// trait 声明的继承事实：own 方法（`owner = trait 名`）+ supertrait 名字 + 默认方法名。
struct TraitInfo {
    /// trait 名（与 `ApiSymbol.owner` 同口径的短名）
    name: String,
    /// trait 符号在 `symbols` 里的下标（`declared_pub` 后提升后据此刷新 `visibility` 快照）
    symbol_index: usize,
    /// trait 自身的可见性（继承成员的可见性按派生 trait 判）
    visibility: Visibility,
    /// supertrait 路径末段名（声明序、去重；跨 crate / 边界外自然解析不到）
    supertraits: Vec<String>,
    /// own 方法（含默认实现；`owner = name`）
    methods: Vec<ApiSymbol>,
    /// 带默认实现的方法名（impl 未覆盖时补到实现类型上）
    defaults: BTreeSet<String>,
}

/// 一个 trait impl 的继承事实（默认方法补齐的输入）。
struct ImplInfo {
    /// `self` 类型名（无法从类型路径取末段时为 `None`——该 impl 不补默认方法）
    owner: Option<String>,
    /// 被实现的 trait 路径末段名
    trait_name: String,
    /// impl body 里已声明的方法名（默认方法补齐时跳过被覆盖的名字）
    own_methods: BTreeSet<String>,
    /// impl 所在模块是否经 `pub mod` 链可达
    reachable: bool,
    /// impl 是否位于 `#[cfg(test)]` 子树
    in_test: bool,
}

/// 模块树递归（`mod x;` → `<dir>/x.rs` 或 `<dir>/x/mod.rs`；带 `#[path = "…"]` 时按
/// 属性值定位，D44）。
///
/// `file` = **当前模块文件**（repo 相对；模块内符号的定义文件）。内联模块与父同文件，
/// 文件型模块切到它自己定位出的文件。
///
/// 每个登记进模块表的子模块同时补记一条 [`ModEdge`]（`is_pub` = `pub mod` 声明、
/// `in_test` = 测试子树），供 [`resolve_glob_reachability`] 算可达闭包。
// 参数面 = 项 + 定位锚（根 / 目录 / 文件）+ 可达与测试两态 + 边界 + 逻辑路径 + 累加面：
// 逐层变化的定位锚无法并进 `Collected`（后者只承载跨层累加），拆结构体只增间接。
#[allow(clippy::too_many_arguments)]
fn walk_modules(
    items: &[syn::Item],
    root: &Path,
    directory: &str,
    file: &str,
    reachable: bool,
    in_test: bool,
    boundaries: &[String],
    module_path: &str,
    collected: &mut Collected,
) {
    for item in items {
        let syn::Item::Mod(item_mod) = item else {
            continue;
        };
        let is_test = in_test || has_cfg_test(&item_mod.attrs);
        let name = item_mod.ident.to_string();
        // 逻辑模块路径只沿 `mod` 的 ident 拼（内联 / `mod op;` / `#[path]` 三形态同一
        // 拼法）：文件名与 `#[path]` 都对不上逻辑名。
        let child_path = join_module(module_path, &name);
        let inner_reachable = reachable && is_pub(&item_mod.vis);
        if let Some((_, nested)) = &item_mod.content {
            // 内联模块：body 就地递归（模块目录与模块文件都仍是当前的）
            let before = collected.symbols.len();
            walk_items(
                nested,
                &child_path,
                inner_reachable,
                is_test,
                file,
                false,
                collected,
            );
            register_module(
                collected,
                &child_path,
                before,
                inner_reachable,
                is_test,
                file,
            );
            collected.mod_edges.push(ModEdge {
                parent: module_path.to_owned(),
                child: child_path.clone(),
                is_pub: is_pub(&item_mod.vis),
                in_test: is_test,
            });
            collect_use_facts(nested, &child_path, inner_reachable, is_test, collected);
            walk_modules(
                nested,
                root,
                directory,
                file,
                inner_reachable,
                is_test,
                boundaries,
                &child_path,
                collected,
            );
            continue;
        }
        let located = match path_attribute(&item_mod.attrs) {
            // `#[path]` 存在但文件读不到 ⇒ 跳过该子树（与既有「模块定位失败即跳过」同口径）
            Some(value) => locate_declared_module(root, directory, &value, &name),
            None => locate_module(root, directory, &name),
        };
        let Some((module_file, next_dir)) = located else {
            continue;
        };
        // 后代元素边界：该模块属于另一个元素，整棵子树跳过（父元素导出集 MUST NOT 含
        // 子元素声明）——但该模块直接声明的自由符号名进只读名字表，供父元素的别名解析查
        // （边界命中别名因此不再一律解析失败）。
        if is_boundary(&module_file, boundaries) {
            collect_boundary_symbols(root, &module_file, &child_path, is_test, collected);
            continue;
        }
        let Ok(source) = fs::read_to_string(root.join(&module_file)) else {
            continue;
        };
        let Ok(parsed) = syn::parse_file(&source) else {
            continue;
        };
        let before = collected.symbols.len();
        walk_items(
            &parsed.items,
            &child_path,
            inner_reachable,
            is_test,
            &module_file,
            false,
            collected,
        );
        register_module(
            collected,
            &child_path,
            before,
            inner_reachable,
            is_test,
            &module_file,
        );
        collected.mod_edges.push(ModEdge {
            parent: module_path.to_owned(),
            child: child_path.clone(),
            is_pub: is_pub(&item_mod.vis),
            in_test: is_test,
        });
        collect_use_facts(
            &parsed.items,
            &child_path,
            inner_reachable,
            is_test,
            collected,
        );
        walk_modules(
            &parsed.items,
            root,
            &next_dir,
            &module_file,
            inner_reachable,
            is_test,
            boundaries,
            &child_path,
            collected,
        );
    }
}

/// 子模块逻辑路径（`join(parent, name)`：父为空（crate 根）即 `name`，否则
/// `parent::name`）。
fn join_module(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}::{name}")
    }
}

/// 登记一个逻辑模块（`direct` = 本次 `walk_items` 新收的符号里 `owner == None` 的下标）。
fn register_module(
    collected: &mut Collected,
    path: &str,
    before: usize,
    reachable: bool,
    in_test: bool,
    module_file: &str,
) {
    let direct: Vec<usize> = (before..collected.symbols.len())
        .filter(|index| collected.symbols[*index].owner.is_none())
        .collect();
    collected.modules.insert(
        path.to_owned(),
        ModuleEntry {
            direct,
            reachable,
            in_test,
            file: module_file.to_owned(),
        },
    );
}

/// 边界命中模块的自由符号名字表：读 + parse 边界文件，只登记该模块直接声明的自由符号
/// （`owner == None` 的 `struct` / `trait` / `enum` / `fn`），**不**进 `symbols` /
/// `modules` / 父导出集；子树仍不进入（内联子 mod 不展开）。
fn collect_boundary_symbols(
    root: &Path,
    module_file: &str,
    module_path: &str,
    in_test: bool,
    collected: &mut Collected,
) {
    let Ok(source) = fs::read_to_string(root.join(module_file)) else {
        return;
    };
    let Ok(parsed) = syn::parse_file(&source) else {
        return;
    };
    let mut boundary = Collected::default();
    walk_items(
        &parsed.items,
        module_path,
        true,
        in_test,
        module_file,
        false,
        &mut boundary,
    );
    let symbols: Vec<ApiSymbol> = boundary
        .symbols
        .into_iter()
        .filter(|symbol| symbol.owner.is_none())
        .collect();
    collected
        .boundary_symbols
        .insert(module_path.to_owned(), symbols);
}

/// 收集一个模块内所有 `pub use` 的叶事实与 glob 事实（`Rename` / `Name` 叶进 `use_facts`，
/// `pub use <路径>::*` 进 `globs`；根 / 内联 / 文件模块共用）。
fn collect_use_facts(
    items: &[syn::Item],
    module: &str,
    reachable: bool,
    in_test: bool,
    collected: &mut Collected,
) {
    for item in items {
        let syn::Item::Use(item_use) = item else {
            continue;
        };
        if !is_pub(&item_use.vis) {
            continue;
        }
        let is_test = in_test || has_cfg_test(&item_use.attrs);
        let mut leaves: Vec<UseLeaf> = Vec::new();
        let mut stack: Vec<String> = Vec::new();
        let mut globs: Vec<Vec<String>> = Vec::new();
        flatten_use_tree(&item_use.tree, &mut stack, &mut leaves, &mut globs);
        for leaf in leaves {
            collected.use_facts.push(UseFact {
                module: module.to_owned(),
                reachable,
                in_test: is_test,
                public: true,
                segments: leaf.segments,
                local: leaf.local,
                renamed: leaf.renamed,
            });
        }
        for segments in globs {
            collected.globs.push(GlobFact {
                module: module.to_owned(),
                segments,
                in_test: is_test,
                public: true,
            });
        }
    }
}

/// 别名解析的解到的目标（[`resolve_aliases`] 按叶型查表后的命中）。
enum AliasTarget {
    /// 命中 `symbols` 里的下标（exports 或 glob 侧表唯一命中）
    Indexed(usize),
    /// 命中边界名字表的符号（只有 `Rename` 叶能物化它；无下标可原地改）
    Boundary(ApiSymbol),
}

/// exports 侧表的值：glob 展开的声明状态（`Conflict` 不登记 ⇒ lookup 未命中）。
enum GlobClaim {
    /// 单一 glob 来源指向的符号下标
    Unique(usize),
    /// 两条 glob 同名不同 index（歧义 ⇒ 静默跳过，零 panic、零 finding）
    Conflict,
}

/// 解析出线可见性的三判定单点（`Rename` 叶克隆与 `Name` 叶原地升级共用）。
fn resolved_visibility(in_test: bool, public: bool, reachable: bool) -> Visibility {
    if in_test {
        Visibility::TestOnly
    } else if public && reachable {
        Visibility::External
    } else {
        Visibility::CrateOnly
    }
}

/// `pub use` 事实的解析（DD5 / DD6）：两类叶都入解析——`Rename` 叶克隆物化新符号，
/// `Name` 叶只在 exports 登记 + 原地重设目标符号的 `visibility`（**不** push 符号）。
/// 不动点每轮**先**按 glob 边展开 exports 侧表（显式压 glob、两 glob 同名不登记），**后**
/// 解析 facts；解析失败（目标模块不在表 / 目标名不在导出表 / `super::` 越界 / 目标是
/// `mod`）静默跳过（零 finding、零 panic）。
fn resolve_aliases(collected: &mut Collected) {
    if collected.use_facts.is_empty() {
        return;
    }
    // 导出表初值 = 各模块 `direct` 里 `owner == None` 的符号（声明序下标）
    let mut exports: BTreeMap<(String, String), usize> = BTreeMap::new();
    for (module, entry) in &collected.modules {
        for index in &entry.direct {
            if let Some(symbol) = collected.symbols.get(*index) {
                if symbol.owner.is_none() {
                    exports.insert((module.clone(), symbol.name.clone()), *index);
                }
            }
        }
    }
    let glob_edges: Vec<GlobEdge> = collected.glob_edges.clone();
    let facts: Vec<UseFact> = collected.use_facts.clone();
    let mut glob_claims: BTreeMap<(String, String), GlobClaim> = BTreeMap::new();
    let mut resolved: BTreeSet<usize> = BTreeSet::new();
    loop {
        let mut progressed = false;
        // ① 先 glob 展开：`child` 的当前可用导出名（`exports` 与侧表的 `Unique` 键，全 kind）
        // 逐个并入 `parent` 的侧表——显式 `exports` 已占该名 ⇒ 跳过（显式压 glob）
        for edge in &glob_edges {
            let mut names: BTreeMap<String, usize> = BTreeMap::new();
            for ((module, name), index) in &exports {
                if module == &edge.child {
                    names.insert(name.clone(), *index);
                }
            }
            for ((module, name), claim) in &glob_claims {
                if module == &edge.child {
                    if let GlobClaim::Unique(index) = claim {
                        names.insert(name.clone(), *index);
                    }
                }
            }
            for (name, index) in names {
                if exports.contains_key(&(edge.parent.clone(), name.clone())) {
                    continue;
                }
                let key = (edge.parent.clone(), name);
                match glob_claims.get(&key) {
                    None => {
                        glob_claims.insert(key, GlobClaim::Unique(index));
                        progressed = true;
                    }
                    Some(GlobClaim::Unique(existing)) if *existing == index => {}
                    // 冲突已登记 ⇒ 不再变化（其余名字照常展开）
                    Some(GlobClaim::Conflict) => {}
                    Some(GlobClaim::Unique(_)) => {
                        glob_claims.insert(key, GlobClaim::Conflict);
                        progressed = true;
                    }
                }
            }
        }
        // ② 后 facts 解析
        for (position, fact) in facts.iter().enumerate() {
            if resolved.contains(&position) {
                continue;
            }
            let Some(target) = lookup_alias_target(collected, &exports, &glob_claims, fact) else {
                continue;
            };
            let module = collected.modules.get(&fact.module);
            let in_test = fact.in_test || module.is_some_and(|entry| entry.in_test);
            let reachable = module.map_or(fact.reachable, |entry| entry.reachable);
            if fact.renamed {
                let mut symbol = match target {
                    AliasTarget::Indexed(index) => {
                        let Some(symbol) = collected.symbols.get(index) else {
                            continue;
                        };
                        symbol.clone()
                    }
                    AliasTarget::Boundary(symbol) => symbol,
                };
                symbol.name = fact.local.clone();
                symbol.owner = None;
                symbol.visibility = resolved_visibility(in_test, fact.public, reachable);
                let index = collected.symbols.len();
                collected.symbols.push(symbol);
                exports.insert((fact.module.clone(), fact.local.clone()), index);
                resolved.insert(position);
                progressed = true;
            } else {
                match target {
                    // `Name` 叶：只改名字对外可达的范围，`file` / `line` / `kind` /
                    // `params` / `returns` / `owner` 保持定义处不动（MUST NOT 克隆符号）
                    AliasTarget::Indexed(index) => {
                        exports.insert((fact.module.clone(), fact.local.clone()), index);
                        if let Some(symbol) = collected.symbols.get_mut(index) {
                            symbol.visibility =
                                resolved_visibility(in_test, fact.public, reachable);
                        }
                        resolved.insert(position);
                        progressed = true;
                    }
                    // 边界符号无 `symbols` 下标可原地改 ⇒ 静默跳过（不并入父导出集）
                    AliasTarget::Boundary(_) => {
                        resolved.insert(position);
                    }
                }
            }
        }
        if !progressed {
            break;
        }
    }
}

/// 一条 `use` 事实的路径归一 + 最长模块前缀命中 + 目标查表：先查 `exports`（显式表）、
/// 再查 `glob_claims` 的 `Unique`（`Conflict` 视为未命中），未命中时同键回退
/// `boundary_symbols`（边界名字表）。不做递归回退——exports 表由不动点自己长全。
fn lookup_alias_target(
    collected: &Collected,
    exports: &BTreeMap<(String, String), usize>,
    glob_claims: &BTreeMap<(String, String), GlobClaim>,
    fact: &UseFact,
) -> Option<AliasTarget> {
    for (start, path) in normalized_bases(&fact.module, &fact.segments)? {
        let Some((module, name)) = module_and_name(&start, &path) else {
            continue;
        };
        if let Some(index) = exports.get(&(module.clone(), name.clone())) {
            if collected.symbols.get(*index).is_some() {
                return Some(AliasTarget::Indexed(*index));
            }
        }
        if let Some(GlobClaim::Unique(index)) = glob_claims.get(&(module.clone(), name.clone())) {
            if collected.symbols.get(*index).is_some() {
                return Some(AliasTarget::Indexed(*index));
            }
        }
        if let Some(symbol) = collected
            .boundary_symbols
            .get(&module)
            .and_then(|symbols| symbols.iter().find(|symbol| symbol.name == name))
        {
            return Some(AliasTarget::Boundary(symbol.clone()));
        }
    }
    None
}

/// 路径归一（DD2）：返回（起点模块路径，余下段）的候选表；`crate::` 截断成 crate 根、
/// `self::` 取当前模块、连续 `super::` 逐级上溯（越界 ⇒ `None`）；前导 `::` 与裸路径
/// 统一「先当前模块、再 crate 根」。余段归零（`crate` / `self` / `super` 后无余段）⇒ `None`。
fn normalized_bases(module: &str, segments: &[String]) -> Option<Vec<(String, Vec<String>)>> {
    let first = segments.first()?.as_str();
    match first {
        "crate" => {
            let path = segments[1..].to_vec();
            (!path.is_empty()).then(|| vec![(String::new(), path)])
        }
        "self" => {
            let path = segments[1..].to_vec();
            (!path.is_empty()).then(|| vec![(module.to_owned(), path)])
        }
        "super" => {
            let mut parts: Vec<&str> = module
                .split("::")
                .filter(|segment| !segment.is_empty())
                .collect();
            let mut index = 0;
            while index < segments.len() && segments[index] == "super" {
                parts.pop()?;
                index += 1;
            }
            let path = segments[index..].to_vec();
            if index == 0 || path.is_empty() {
                return None;
            }
            Some(vec![(parts.join("::"), path)])
        }
        _ => Some(vec![
            (module.to_owned(), segments.to_vec()),
            (String::new(), segments.to_vec()),
        ]),
    }
}

/// 起点模块 + 余下段 → （模块键，名字）：余下段恰留末段为名，前缀并入模块键。
fn module_and_name(start: &str, path: &[String]) -> Option<(String, String)> {
    let (name, prefix) = path.split_last()?;
    let module = if prefix.is_empty() {
        start.to_owned()
    } else if start.is_empty() {
        prefix.join("::")
    } else {
        format!("{start}::{}", prefix.join("::"))
    };
    Some((module, name.clone()))
}

/// 整段模块路径解析（DD2）：路径归一后逐候选拼 `modules` 键，首个命中即返。
///
/// 与 [`module_and_name`] 的区别：**整段都是模块路径**（没有末段留作名字）；只查 `modules`
/// （边界命中模块不在表 ⇒ 自然 `None`，零 finding、零 panic）。
fn resolve_module(
    modules: &BTreeMap<String, ModuleEntry>,
    start: &str,
    segments: &[String],
) -> Option<String> {
    for (base, path) in normalized_bases(start, segments)? {
        let candidate = if base.is_empty() {
            path.join("::")
        } else {
            format!("{base}::{}", path.join("::"))
        };
        if modules.contains_key(&candidate) {
            return Some(candidate);
        }
    }
    None
}

/// glob 统一解析（DD3 / DD4）：glob 事实 → 生产 glob 边 → 可达闭包 → 回写模块表 →
/// `declared_pub` 后提升 → 刷新 `TraitInfo.visibility` 快照。
///
/// 必须早于 [`resolve_aliases`]（后者读回写后的 `reachable` 做三判定）且早于
/// [`expand_inherited`]（trait 快照先刷新，继承方法同批拿到新可见性）。
fn resolve_glob_reachability(collected: &mut Collected) {
    // ① glob 事实 → glob 边（`#[cfg(test)]` 的 glob 不喂生产面；解析不到 / 边界目标不产边）
    let mut edges: Vec<GlobEdge> = Vec::new();
    for fact in &collected.globs {
        if !fact.public || fact.in_test {
            continue;
        }
        let Some(child) = resolve_module(&collected.modules, &fact.module, &fact.segments) else {
            continue;
        };
        edges.push(GlobEdge {
            parent: fact.module.clone(),
            child,
        });
    }
    collected.glob_edges = edges;

    // ② 可达闭包不动点（种子 = crate 根）：`pub mod` 边父可达 → 子可达（test 边不传染）；
    // glob 边源可达 → 目标出线（`pub use x::*` 让 `x` 的公开面整体可达）
    let mut reachable: BTreeSet<String> = BTreeSet::new();
    reachable.insert(String::new());
    loop {
        let mut progressed = false;
        for edge in &collected.mod_edges {
            if edge.is_pub
                && !edge.in_test
                && reachable.contains(&edge.parent)
                && reachable.insert(edge.child.clone())
            {
                progressed = true;
            }
        }
        for edge in &collected.glob_edges {
            if reachable.contains(&edge.parent) && reachable.insert(edge.child.clone()) {
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }
    // ③ 回写模块表（`resolve_aliases` 的 `module.map_or(fact.reachable, |e| e.reachable)` 读它）
    for (module, entry) in &mut collected.modules {
        entry.reachable = reachable.contains(module);
    }

    // ④ `declared_pub` 后提升：可达模块里声明 `pub` ∧ 非 test 的 `CrateOnly` 符号升
    // `External`（只升不降；`pub(crate)` 不在 `declared_pub` ⇒ 不动）
    let mut promoted: Vec<usize> = Vec::new();
    for (index, module) in &collected.declared_pub {
        if collected
            .modules
            .get(module)
            .is_some_and(|entry| entry.reachable)
        {
            promoted.push(*index);
        }
    }
    for index in promoted {
        if let Some(symbol) = collected.symbols.get_mut(index) {
            if symbol.visibility == Visibility::CrateOnly {
                symbol.visibility = Visibility::External;
            }
        }
    }

    // ⑤ trait 快照刷新（`expand_inherited` 之前：继承方法的可见性按派生 trait 判）
    for info in &mut collected.traits {
        if let Some(symbol) = collected.symbols.get(info.symbol_index) {
            info.visibility = symbol.visibility;
        }
    }
}

/// 模块文件是否命中后代元素边界（整棵子树属于另一个元素）。
///
/// 两种边界形态：
/// - **文件型**（以源扩展名收尾，如 `src/views/foo.tsx`）：只精确命中该文件；
/// - **目录型**（`src/api/drift`）：命中该目录下的任意文件，以及 `<边界>.rs` 平铺模块
///   （`src/api/drift.rs` 与目录 `src/api/drift` 是同一逻辑模块的两种落法）。
fn is_boundary(file: &str, boundaries: &[String]) -> bool {
    boundaries.iter().any(|boundary| {
        if crate::scan::is_source_file(boundary) {
            return file == boundary;
        }
        file == boundary
            || file.starts_with(&format!("{boundary}/"))
            || file == format!("{boundary}.rs")
    })
}

/// `#[path = "…"]` 的属性值（`Meta::NameValue` 的字符串字面量；缺省或非字符串 → `None`）。
///
/// 属性值本身是**字面量**（Rust 属性值不能求值），故本函数只读取、不推导：值的形态由
/// 写入口行的人负责——入口同级后它恒为协议文件名（零 `../`），等值性归 `paths_test`。
fn path_attribute(attributes: &[syn::Attribute]) -> Option<String> {
    for attribute in attributes {
        if !attribute.path().is_ident("path") {
            continue;
        }
        let syn::Meta::NameValue(named) = &attribute.meta else {
            return None;
        };
        let syn::Expr::Lit(literal) = &named.value else {
            return None;
        };
        let syn::Lit::Str(text) = &literal.lit else {
            return None;
        };
        return Some(text.value());
    }
    None
}

/// `#[path]` 声明模块的定位：属性值**相对当前模块目录**解析（入口同级后恒为
/// `lib.i.rs` 一类同目录文件名）；命中即取该文件、模块目录为「该文件的父目录」。
///
/// **三步限根**（D49，与写盘面同一条纪律，见模块 doc）：① 反斜杠归一见先于折叠展开；
/// ② 分段折叠；③ `root.join(candidate)` 必须 `starts_with(root)`。任一步不成立 → `None`
/// （不命中该子树）。绝对路径 / `~` / 盘符一并拒收——它们会让 `Path::join` 丢弃 base。
fn locate_declared_module(
    root: &Path,
    directory: &str,
    value: &str,
    name: &str,
) -> Option<(String, String)> {
    // ① 反斜杠归一**在折叠之前**：`split('/')` 切不开 `\`，不归一则 `..\..\x.rs` 整串被当
    // 单段名入栈，`Path::join` 的纯拼接把 `..` 原样带到 Windows 的路径解析里
    let unified = value.replace('\\', "/");
    if unified.starts_with('/') || unified.starts_with('~') || unified.contains(':') {
        return None;
    }
    let mut stack: Vec<&str> = directory.split('/').filter(|seg| !seg.is_empty()).collect();
    // ② 分段折叠（前向 `/` 形态的深度已由 `stack` 初值即上界自限：`pop()?` 在栈空即返回，
    // 故任意多个 `..` 只能弹到「至少保留 1 段」——MUST NOT 加严成「限制 `..` 个数」）
    for segment in unified.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                stack.pop()?;
            }
            other => stack.push(other),
        }
    }
    if stack.is_empty() {
        return None;
    }
    let file = stack.join("/");
    // ③ `join` 后复核：`starts_with` 按分量比较，等价于 `strip_prefix(..).is_ok()`（`join`
    // 遇绝对路径 / 盘符会丢弃 base，此处复核它没有发生）
    if !root.join(&file).starts_with(root) {
        return None;
    }
    // 子模块目录 = 该文件的父目录 + 模块名（多文件模块形态；与 `locate_module` 的
    // `<dir>/<name>/mod.rs` 一支同口径）
    let parent = file.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
    let next_dir = if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}/{name}")
    };
    Some((file, next_dir))
}

/// `mod <name>;` 的文件定位：`<dir>/<name>.rs` 或 `<dir>/<name>/mod.rs`；返回（repo 相对
/// 文件路径，该模块的子模块目录）。
fn locate_module(root: &Path, directory: &str, name: &str) -> Option<(String, String)> {
    let flat = format!("{directory}/{name}.rs");
    if root.join(&flat).is_file() {
        return Some((flat, format!("{directory}/{name}")));
    }
    let nested = format!("{directory}/{name}/mod.rs");
    if root.join(&nested).is_file() {
        return Some((nested, format!("{directory}/{name}")));
    }
    None
}

/// 入口文件的模块目录（`<dir>/src/lib.rs` → `<dir>/src`、`<dir>/mod.rs` → `<dir>`、
/// `<dir>.rs` → `<dir>` 的父目录）。
fn module_dir(entry: &str) -> String {
    let normalized = paths::normalize_root(entry);
    match normalized.rsplit_once('/') {
        Some((parent, "lib.rs" | "mod.rs")) => parent.to_owned(),
        Some((parent, _)) => parent.to_owned(),
        None => String::new(),
    }
}

/// use 树展开的一个叶（`Name`：原名 → `local` = 原名；`Rename`：`local` = 别名、
/// `segments` 保留原路径段）。
struct UseLeaf {
    /// 原路径段（含叶自身名字）
    segments: Vec<String>,
    /// 本模块内的引入名（`Rename` 叶 = 别名）
    local: String,
    /// 是否 `as` 别名叶
    renamed: bool,
}

/// use 树展开（`pub use a::b::{C, D}` → 两个叶）。
///
/// `UseTree::Glob` 记**完整 `stack` 段**（`pub use a::b::*` → `["a", "b"]`）进 `globs`，
/// 由 [`collect_use_facts`] 产 [`GlobFact`]：整段模块路径解析留给
/// [`resolve_glob_reachability`]（不再按末段 ident 名撞、也不限 crate 根一层）。`stack` 空
/// 的 glob（`use ::*;` 一类不成句形态）不收。
///
/// `Rename` / `Name` 叶保留原路径段（`segments`）与本地名（`local`），供
/// [`collect_use_facts`] 产 [`UseFact`] 走路径解析。
fn flatten_use_tree(
    tree: &syn::UseTree,
    stack: &mut Vec<String>,
    leaves: &mut Vec<UseLeaf>,
    globs: &mut Vec<Vec<String>>,
) {
    match tree {
        syn::UseTree::Path(path) => {
            stack.push(path.ident.to_string());
            flatten_use_tree(&path.tree, stack, leaves, globs);
            stack.pop();
        }
        syn::UseTree::Name(name) => {
            let local = name.ident.to_string();
            leaves.push(UseLeaf {
                segments: leaf_segments(stack, &local),
                local,
                renamed: false,
            });
        }
        syn::UseTree::Rename(rename) => {
            let local = rename.rename.to_string();
            leaves.push(UseLeaf {
                segments: leaf_segments(stack, &rename.ident.to_string()),
                local,
                renamed: true,
            });
        }
        syn::UseTree::Group(group) => {
            for item in &group.items {
                flatten_use_tree(item, stack, leaves, globs);
            }
        }
        syn::UseTree::Glob(_) => {
            if !stack.is_empty() {
                globs.push(stack.clone());
            }
        }
    }
}

/// 叶的原路径段：外层路径段 + 叶自身原名。
fn leaf_segments(stack: &[String], name: &str) -> Vec<String> {
    let mut segments = stack.to_vec();
    segments.push(name.to_owned());
    segments
}

/// owner 二次传播：`External` 类型（`kind != Function`）的成员（`owner` 命中）升为
/// `External`——inherent 方法的可达性按接收类型判（本仓 `impl LocalArchiCheck` 写在私有
/// 模块、类型经 `pub use` 出线的真实形态）。
///
/// 跑在 [`expand_inherited`] 之后（继承默认方法 / supertrait 方法此时才存在）且幂等：
/// 多条事实指向同一符号重复设 `External` 无害。`TestOnly` 成员不升（测试子树不进生产面）。
fn propagate_owners(symbols: &mut [ApiSymbol]) {
    let external_types: BTreeSet<String> = symbols
        .iter()
        .filter(|symbol| {
            symbol.visibility == Visibility::External && symbol.kind != ApiSymbolKind::Function
        })
        .map(|symbol| symbol.name.clone())
        .collect();
    if external_types.is_empty() {
        return;
    }
    for symbol in symbols.iter_mut() {
        // `TestOnly` 不下沉出线（`#[cfg(test)]` 的 trait 方法 / impl 方法不进生产面：
        // `apiMissing` 的存在性判定看不见它）
        if symbol.visibility == Visibility::TestOnly {
            continue;
        }
        if let Some(owner) = &symbol.owner {
            if external_types.contains(owner) {
                symbol.visibility = Visibility::External;
            }
        }
    }
}

/// 递归遍历项（`module` = 当前逻辑模块路径；`reachable` = `pub mod` 链可达；
/// `in_test` = `#[cfg(test)]` 子树内；`file` = 当前模块文件；`descend_inline` = 是否递归
/// 内联 `mod` 体）。
///
/// `module` 只用于登记 `declared_pub`（符号下标 + 所在模块；`declared_pub` 后提升的依据）。
///
/// 内联 `mod` 的体内符号由谁收：`extract_file` 只有一趟 `walk_items`（`descend_inline =
/// true`）；`extract_crate` / `walk_modules` 另有 `walk_modules` 按逻辑模块路径收内联体，
/// 故传 `false`（否则同一 `pub fn` 被抽两次）。
fn walk_items(
    items: &[syn::Item],
    module: &str,
    reachable: bool,
    in_test: bool,
    file: &str,
    descend_inline: bool,
    collected: &mut Collected,
) {
    for item in items {
        match item {
            syn::Item::Struct(item_struct) => {
                let index = push_type(
                    &item_struct.vis,
                    &item_struct.ident,
                    item_struct.span(),
                    ApiSymbolKind::Type,
                    SymbolFace::Both,
                    reachable,
                    in_test,
                    file,
                    &mut collected.symbols,
                );
                if let Some(index) = index {
                    mark_declared_pub(collected, index, module, &item_struct.vis, in_test);
                }
            }
            syn::Item::Type(item_type) => {
                let index = push_type(
                    &item_type.vis,
                    &item_type.ident,
                    item_type.span(),
                    ApiSymbolKind::Type,
                    SymbolFace::Type,
                    reachable,
                    in_test,
                    file,
                    &mut collected.symbols,
                );
                if let Some(index) = index {
                    mark_declared_pub(collected, index, module, &item_type.vis, in_test);
                    // 别名 RHS 复用 `returns`（不新增字段）
                    if let Some(symbol) = collected.symbols.get_mut(index) {
                        symbol.returns = convert_type(&item_type.ty);
                    }
                }
            }
            syn::Item::Trait(item_trait) => {
                let index = push_type(
                    &item_trait.vis,
                    &item_trait.ident,
                    item_trait.span(),
                    ApiSymbolKind::Trait,
                    SymbolFace::Type,
                    reachable,
                    in_test,
                    file,
                    &mut collected.symbols,
                );
                if let Some(index) = index {
                    mark_declared_pub(collected, index, module, &item_trait.vis, in_test);
                    record_trait(item_trait, index, reachable, in_test, file, collected);
                }
            }
            syn::Item::Enum(item_enum) => {
                let index = push_type(
                    &item_enum.vis,
                    &item_enum.ident,
                    item_enum.span(),
                    ApiSymbolKind::Enum,
                    SymbolFace::Both,
                    reachable,
                    in_test,
                    file,
                    &mut collected.symbols,
                );
                if let Some(index) = index {
                    mark_declared_pub(collected, index, module, &item_enum.vis, in_test);
                }
            }
            syn::Item::Fn(item_fn) => {
                if let Some(symbol) = function_symbol(
                    &item_fn.vis,
                    &item_fn.sig,
                    None,
                    item_fn.span(),
                    reachable,
                    in_test,
                    file,
                ) {
                    let index = collected.symbols.len();
                    collected.symbols.push(symbol);
                    mark_declared_pub(collected, index, module, &item_fn.vis, in_test);
                }
            }
            syn::Item::Impl(item_impl) => {
                // trait impl 的方法没有（也不能有）可见性限定词：实现经 trait 公开。
                // 所有 trait impl 都按 `owner = self 类型` 入表——`<C>Protocol` 只是其中
                // 一族；class 成员由任意 trait impl 提供时同样算「实际存在」。
                let owner = type_name(&item_impl.self_ty);
                let trait_name = item_impl.trait_.as_ref().and_then(|(_, path, _)| {
                    path.segments
                        .last()
                        .map(|segment| segment.ident.to_string())
                });
                let mut own_methods: BTreeSet<String> = BTreeSet::new();
                for impl_item in &item_impl.items {
                    let syn::ImplItem::Fn(method) = impl_item else {
                        continue;
                    };
                    let method_test = in_test || has_cfg_test(&method.attrs);
                    let symbol = match &trait_name {
                        Some(_) => trait_method_symbol(
                            &method.sig,
                            owner.as_deref(),
                            method.span(),
                            reachable,
                            method_test,
                            file,
                        ),
                        None => function_symbol(
                            &method.vis,
                            &method.sig,
                            owner.as_deref(),
                            method.span(),
                            reachable,
                            method_test,
                            file,
                        ),
                    };
                    if let Some(symbol) = symbol {
                        let index = collected.symbols.len();
                        own_methods.insert(symbol.name.clone());
                        collected.symbols.push(symbol);
                        // trait impl 方法不登记 `declared_pub`：它的出线走 impl 类型的 owner
                        // 传播（[`propagate_owners`]）
                        if trait_name.is_none() {
                            mark_declared_pub(collected, index, module, &method.vis, method_test);
                        }
                    }
                }
                if let Some(trait_name) = trait_name {
                    if owner.is_some() {
                        collected.impls.push(ImplInfo {
                            owner,
                            trait_name,
                            own_methods,
                            reachable,
                            in_test,
                        });
                    }
                }
            }
            syn::Item::Mod(item_mod) => {
                if !descend_inline {
                    continue;
                }
                let Some((_, nested)) = &item_mod.content else {
                    continue;
                };
                let is_test = in_test || has_cfg_test(&item_mod.attrs);
                let inner_reachable = reachable && is_pub(&item_mod.vis);
                let child_path = join_module(module, &item_mod.ident.to_string());
                walk_items(
                    nested,
                    &child_path,
                    inner_reachable,
                    is_test,
                    file,
                    descend_inline,
                    collected,
                );
            }
            _ => {}
        }
    }
}

/// `declared_pub` 登记（声明 `pub` ∧ 非 test 才记）：`declared_pub` 后提升的唯一依据
/// （[`resolve_glob_reachability`]）。`pub(crate)` 不命中 `is_pub` ⇒ 不记。
fn mark_declared_pub(
    collected: &mut Collected,
    index: usize,
    module: &str,
    vis: &syn::Visibility,
    in_test: bool,
) {
    if is_pub(vis) && !in_test {
        collected.declared_pub.push((index, module.to_owned()));
    }
}

/// trait 声明 → own 方法符号 + 继承事实（supertrait 链 / 默认方法名）。
///
/// trait body 的方法没有 `pub` 限定词，可见性随 trait 自身；逐方法叠加 `#[cfg(test)]`
/// 后落 `TestOnly`。默认方法名另存一份，供 `impl` 未覆盖时补到实现类型上。`symbol_index`
/// 记 trait 符号在 `symbols` 里的下标——`declared_pub` 后提升后据此刷新 `visibility` 快照。
fn record_trait(
    item_trait: &syn::ItemTrait,
    symbol_index: usize,
    reachable: bool,
    in_test: bool,
    file: &str,
    collected: &mut Collected,
) {
    let name = item_trait.ident.to_string();
    let Some(visibility) = visibility_of(&item_trait.vis, reachable, in_test) else {
        return;
    };
    let mut methods = Vec::new();
    let mut defaults = BTreeSet::new();
    for trait_item in &item_trait.items {
        let syn::TraitItem::Fn(method) = trait_item else {
            continue;
        };
        let method_visibility = if in_test || has_cfg_test(&method.attrs) {
            Visibility::TestOnly
        } else {
            visibility
        };
        let symbol = function_symbol_with(
            method_visibility,
            &method.sig,
            Some(&name),
            method.span(),
            file,
        );
        if method.default.is_some() {
            defaults.insert(symbol.name.clone());
        }
        collected.symbols.push(symbol.clone());
        methods.push(symbol);
    }
    let mut supertraits: Vec<String> = Vec::new();
    for bound in &item_trait.supertraits {
        let syn::TypeParamBound::Trait(bound) = bound else {
            continue;
        };
        let Some(segment) = bound.path.segments.last() else {
            continue;
        };
        let ancestor = segment.ident.to_string();
        if !supertraits.iter().any(|existing| existing == &ancestor) {
            supertraits.push(ancestor);
        }
    }
    collected.traits.push(TraitInfo {
        name,
        symbol_index,
        visibility,
        supertraits,
        methods,
        defaults,
    });
}

/// 继承链展开的入口：own / 祖先方法物化为「派生类型拥有」。
fn expand_inherited(collected: &mut Collected) {
    expand_trait_supertraits(&mut collected.symbols, &collected.traits);
    expand_trait_defaults(&mut collected.symbols, &collected.traits, &collected.impls);
}

/// trait 的 supertrait 链：祖先方法克隆为 `owner = 派生 trait`（own 同名优先，环防）。
fn expand_trait_supertraits(symbols: &mut Vec<ApiSymbol>, traits: &[TraitInfo]) {
    for info in traits {
        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut members: Vec<(&ApiSymbol, bool)> = Vec::new();
        trait_methods(&info.name, traits, &mut visited, &mut members);
        let mut seen: BTreeSet<String> = symbols
            .iter()
            .filter(|symbol| {
                symbol.kind == ApiSymbolKind::Function
                    && symbol.owner.as_deref() == Some(info.name.as_str())
            })
            .map(|symbol| symbol.name.clone())
            .collect();
        for (method, _) in members {
            if !seen.insert(method.name.clone()) {
                continue;
            }
            if method.visibility == Visibility::TestOnly && info.visibility != Visibility::TestOnly
            {
                continue;
            }
            let mut inherited = method.clone();
            inherited.owner = Some(info.name.clone());
            inherited.visibility = info.visibility;
            symbols.push(inherited);
        }
    }
}

/// trait 默认方法补齐：`impl Trait for C` 未覆盖的默认方法按 `owner = C` 入表。
///
/// 只对**本地声明**的 trait 生效（`traits` 里查得到）；外部 trait 的默认方法不可见，
/// 不猜。可见性口径与 trait impl 方法一致（测试子树 `TestOnly` / 可达 `External` /
/// 其余 `CrateOnly`）。
fn expand_trait_defaults(symbols: &mut Vec<ApiSymbol>, traits: &[TraitInfo], impls: &[ImplInfo]) {
    for imp in impls {
        let Some(owner) = &imp.owner else {
            continue;
        };
        if !traits.iter().any(|info| info.name == imp.trait_name) {
            continue;
        }
        let visibility = if imp.in_test {
            Visibility::TestOnly
        } else if imp.reachable {
            Visibility::External
        } else {
            Visibility::CrateOnly
        };
        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut members: Vec<(&ApiSymbol, bool)> = Vec::new();
        trait_methods(&imp.trait_name, traits, &mut visited, &mut members);
        for (method, has_default) in members {
            if !has_default || imp.own_methods.contains(&method.name) {
                continue;
            }
            if method.visibility == Visibility::TestOnly && visibility != Visibility::TestOnly {
                continue;
            }
            if symbols.iter().any(|symbol| {
                symbol.kind == ApiSymbolKind::Function
                    && symbol.owner.as_deref() == Some(owner.as_str())
                    && symbol.name == method.name
            }) {
                continue;
            }
            let mut inherited = method.clone();
            inherited.owner = Some(owner.clone());
            inherited.visibility = visibility;
            symbols.push(inherited);
        }
    }
}

/// trait 自身 + supertrait 链的方法（声明序；环防；默认位随方法返回）。
fn trait_methods<'a>(
    name: &str,
    traits: &'a [TraitInfo],
    visited: &mut BTreeSet<String>,
    out: &mut Vec<(&'a ApiSymbol, bool)>,
) {
    if !visited.insert(name.to_owned()) {
        return;
    }
    let Some(info) = traits.iter().find(|info| info.name == name) else {
        return;
    };
    for method in &info.methods {
        out.push((method, info.defaults.contains(&method.name)));
    }
    for ancestor in &info.supertraits {
        trait_methods(ancestor, traits, visited, out);
    }
}

/// 类型类符号入表（`pub` 才有资格；`pub(crate)` / 私有 `mod` 内的 `pub` 归 `CrateOnly`）。
/// 返回入表下标（`visibility_of` 为 `None` ⇒ `None`），供 `declared_pub` 登记与
/// [`record_trait`] 的 `symbol_index`。
// 参数面 = 声明事实（可见性 / 标识 / 位置 / 形态）+ 可达与测试两态 + 定义文件 + 累加面：
// 每一维都是独立判据的输入，包成结构体只会把同一批字段再拆一次。
#[allow(clippy::too_many_arguments)]
fn push_type(
    vis: &syn::Visibility,
    ident: &syn::Ident,
    span: Span,
    kind: ApiSymbolKind,
    face: SymbolFace,
    reachable: bool,
    in_test: bool,
    file: &str,
    out: &mut Vec<ApiSymbol>,
) -> Option<usize> {
    let visibility = visibility_of(vis, reachable, in_test)?;
    out.push(ApiSymbol {
        name: ident.to_string(),
        owner: None,
        kind,
        face,
        type_only: false,
        params: Vec::new(),
        returns: ApiType::Unknown("()".to_owned()),
        throw: None,
        is_async: false,
        line: line_of(span),
        file: file.to_owned(),
        visibility,
    });
    Some(out.len() - 1)
}

/// 函数符号（`pub` / `pub(crate)` 才有资格；私有函数不进 API 面）。
fn function_symbol(
    vis: &syn::Visibility,
    sig: &syn::Signature,
    owner: Option<&str>,
    span: Span,
    reachable: bool,
    in_test: bool,
    file: &str,
) -> Option<ApiSymbol> {
    let visibility = visibility_of(vis, reachable, in_test)?;
    Some(function_symbol_with(visibility, sig, owner, span, file))
}

/// trait impl 方法的符号（无可见性限定词；实现经 trait 公开）。
///
/// `<C>Protocol` 的成员在 `impl <C>Protocol for <C>` 里没有 `pub`（Rust 不允许 trait impl
/// 条目带可见性），判据面若只认 `pub` 会把每个 class 实现都读成缺失。可见性按 impl 所在
/// 模块的可达性与测试子树判：同一判据口径（不可达模块里的 impl 仍可能出线——`Name` 叶
/// 解析到的下标由 [`resolve_aliases`] 原地升级，owner 成员由 [`propagate_owners`] 传播）。
fn trait_method_symbol(
    sig: &syn::Signature,
    owner: Option<&str>,
    span: Span,
    reachable: bool,
    in_test: bool,
    file: &str,
) -> Option<ApiSymbol> {
    let visibility = if in_test {
        Visibility::TestOnly
    } else if reachable {
        Visibility::External
    } else {
        Visibility::CrateOnly
    };
    Some(function_symbol_with(visibility, sig, owner, span, file))
}

/// 函数符号的共用装配（可见性已判）。
fn function_symbol_with(
    visibility: Visibility,
    sig: &syn::Signature,
    owner: Option<&str>,
    span: Span,
    file: &str,
) -> ApiSymbol {
    let params = sig
        .inputs
        .iter()
        .filter_map(|input| match input {
            syn::FnArg::Typed(typed) => Some(ApiParam {
                name: param_name(typed),
                ty: convert_type(&typed.ty),
                optional: matches!(convert_type(&typed.ty), ApiType::Optional(_)),
            }),
            // `self` 接收器不参与签名比对（方法归属由 `owner` 表达）
            syn::FnArg::Receiver(_) => None,
        })
        .collect();
    // 返回位的外层 `Result<A, B>` 拆成正常返回与错误通道；单参 `Result<T>` 不拆
    // （整型落 `Named("Result")`，与非返回位同形）
    let (returns, throw) = match &sig.output {
        syn::ReturnType::Default => (ApiType::Unknown("()".to_owned()), None),
        syn::ReturnType::Type(_, ty) => match result_parts(ty) {
            Some((ok, error)) => (convert_type(ok), Some(convert_type(error))),
            None => (convert_type(ty), None),
        },
    };
    ApiSymbol {
        name: sig.ident.to_string(),
        owner: owner.map(str::to_owned),
        kind: ApiSymbolKind::Function,
        face: SymbolFace::Value,
        type_only: false,
        params,
        returns,
        throw,
        is_async: sig.asyncness.is_some(),
        line: line_of(span),
        file: file.to_owned(),
        visibility,
    }
}

/// `pub` 判据（`pub mod` 链可达性的唯一判词）。
fn is_pub(vis: &syn::Visibility) -> bool {
    matches!(vis, syn::Visibility::Public(_))
}

/// 可见性判据（`pub` 且链可达 → `External`；`pub` 但链断 → `CrateOnly`；其余 `None`）。
fn visibility_of(vis: &syn::Visibility, reachable: bool, in_test: bool) -> Option<Visibility> {
    if in_test {
        return matches!(vis, syn::Visibility::Public(_)).then_some(Visibility::TestOnly);
    }
    match vis {
        syn::Visibility::Public(_) => Some(if reachable {
            Visibility::External
        } else {
            Visibility::CrateOnly
        }),
        syn::Visibility::Restricted(restricted) => restricted
            .path
            .is_ident("crate")
            .then_some(Visibility::CrateOnly),
        syn::Visibility::Inherited => None,
    }
}

/// 参数名（模式为 `ident` 时取名字，其余退化为稳定占位）。
fn param_name(typed: &syn::PatType) -> String {
    match typed.pat.as_ref() {
        syn::Pat::Ident(ident) => ident.ident.to_string(),
        _ => "arg".to_owned(),
    }
}

/// `#[cfg(test)]` 属性判据（内联测试子树的唯一标记；`cfg` 列表里出现 `test`
/// 标识符即命中）。
fn has_cfg_test(attributes: &[syn::Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        let Ok(list) = attribute.meta.require_list() else {
            return false;
        };
        if !list.path.is_ident("cfg") {
            return false;
        }
        list.tokens
            .clone()
            .into_iter()
            .any(|token| matches!(token, proc_macro2::TokenTree::Ident(ident) if ident == "test"))
    })
}

/// 类型路径的末段名（`impl` 接收类型 / 具名类型名的来源）。
fn type_name(ty: &syn::Type) -> Option<String> {
    match ty {
        syn::Type::Path(path) => path
            .path
            .segments
            .last()
            .map(|segment| segment.ident.to_string()),
        syn::Type::Reference(reference) => type_name(&reference.elem),
        _ => None,
    }
}

/// `syn::Type` → 逻辑类型（AST 归一；无法归类即 `Unknown(原文)`）。
fn convert_type(ty: &syn::Type) -> ApiType {
    match ty {
        syn::Type::Reference(reference) => match reference.elem.as_ref() {
            syn::Type::Slice(slice) => ApiType::List(Box::new(convert_type(&slice.elem))),
            inner => {
                // `&str` 的 AST 形态是 `Type::Path(str)`，由下面的 Path 分支判成 `Str`
                match convert_type(inner) {
                    ApiType::Named(name) if name == "str" => ApiType::Str,
                    other => other,
                }
            }
        },
        syn::Type::Slice(slice) => ApiType::List(Box::new(convert_type(&slice.elem))),
        syn::Type::Tuple(tuple) if tuple.elems.is_empty() => ApiType::Unknown("()".to_owned()),
        syn::Type::Path(path) => {
            let Some(segment) = path.path.segments.last() else {
                return ApiType::Unknown(quote_like(ty));
            };
            let name = segment.ident.to_string();
            match name.as_str() {
                "String" => ApiType::OwnedString,
                "str" => ApiType::Str,
                "bool" => ApiType::Bool,
                "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8" | "u16" | "u32" | "u64"
                | "u128" | "usize" => ApiType::Int,
                "f32" | "f64" => ApiType::Float,
                "Vec" => ApiType::List(Box::new(first_argument(segment))),
                "BTreeMap" | "HashMap" => ApiType::Map(Box::new(second_argument(segment))),
                "Option" => ApiType::Optional(Box::new(first_argument(segment))),
                _ => ApiType::Named(name),
            }
        }
        _ => ApiType::Unknown(quote_like(ty)),
    }
}

/// 返回位的外层 `Result<A, B>` 的两个类型实参（`A` = 正常返回、`B` = 错误通道）。
///
/// 只认「末段 `Result` ∧ 类型实参 ≥ 2」：单参 `Result<T>` 与其余形态一律 `None`
/// （返回位按常规 [`convert_type`] 落型——不静默丢错误面，也不伪造错误面）。
fn result_parts(ty: &syn::Type) -> Option<(&syn::Type, &syn::Type)> {
    let syn::Type::Path(path) = ty else {
        return None;
    };
    let segment = path.path.segments.last()?;
    if segment.ident != "Result" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };
    let mut types = arguments.args.iter().filter_map(|argument| match argument {
        syn::GenericArgument::Type(ty) => Some(ty),
        _ => None,
    });
    let ok = types.next()?;
    let error = types.next()?;
    Some((ok, error))
}

/// 泛型参数里第 1 个类型（不可判 → `Unknown`）。
fn first_argument(segment: &syn::PathSegment) -> ApiType {
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return ApiType::Unknown(segment.ident.to_string());
    };
    arguments
        .args
        .iter()
        .find_map(|argument| match argument {
            syn::GenericArgument::Type(ty) => Some(convert_type(ty)),
            _ => None,
        })
        .unwrap_or_else(|| ApiType::Unknown(segment.ident.to_string()))
}

/// 泛型参数里第 2 个类型（`Map` 的值位；不可判 → `Unknown`）。
fn second_argument(segment: &syn::PathSegment) -> ApiType {
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return ApiType::Unknown(segment.ident.to_string());
    };
    arguments
        .args
        .iter()
        .filter_map(|argument| match argument {
            syn::GenericArgument::Type(ty) => Some(convert_type(ty)),
            _ => None,
        })
        .nth(1)
        .unwrap_or_else(|| ApiType::Unknown(segment.ident.to_string()))
}

/// 类型原文的近似串（`Unknown` 留痕用；不含换行与多余空白）。
///
/// 只做可读留痕，MUST NOT 被当作签名解析面（归一比对走 [`ApiType`]）。函数指针类型
/// （`fn(<inputs>)[ -> <output>]`）出真签名；实参不求值（深一层的 `Option<u8>` 只留
/// `Option`），是近似而非精确。
fn quote_like(ty: &syn::Type) -> String {
    match ty {
        syn::Type::Path(path) => path
            .path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect::<Vec<String>>()
            .join("::"),
        syn::Type::Reference(reference) => format!("&{}", quote_like(&reference.elem)),
        syn::Type::Tuple(tuple) => {
            let inner = tuple
                .elems
                .iter()
                .map(quote_like)
                .collect::<Vec<String>>()
                .join(", ");
            format!("({inner})")
        }
        syn::Type::Slice(slice) => format!("[{}]", quote_like(&slice.elem)),
        syn::Type::BareFn(bare) => {
            let inputs = bare
                .inputs
                .iter()
                .map(|argument| quote_like(&argument.ty))
                .collect::<Vec<String>>()
                .join(", ");
            let output = match &bare.output {
                syn::ReturnType::Default => String::new(),
                syn::ReturnType::Type(_, ty) => format!(" -> {}", quote_like(ty)),
            };
            format!("fn({inputs}){output}")
        }
        _ => "?".to_owned(),
    }
}

/// 行号（1 起始；`proc-macro2` 的 `span-locations` 特性在 workspace 统一开启）。
fn line_of(span: Span) -> u32 {
    span.start().line as u32
}

/// 协议声明集读取（**只读 `.i.rs` 协议文件**）：`pub trait Ops` 的每个方法 = op、
/// `pub struct/enum/type` = type、`pub use …::X;` = reexport、`impl Ops for ()` = 见证（S2）、
/// `use …;` = 依赖事实（红线两闸的输入）。
///
/// 与 [`extract_file`] / [`extract_crate`]（实现导出集）**互不重叠**：协议文件里的声明项
/// 只进协议声明集，实现文件的 `pub` 项只进实现导出集。两集产出的 `ApiSymbol` 同构，判据
/// 因此零第二套比较器。
///
/// 语法错 ⇒ `ApiError::Syntax`（带 `file:line`）——装载消费停摆，MUST NOT 产半真集合。
pub fn extract_protocol(
    file: &str,
    source: &str,
) -> Result<super::ProtocolSet, crate::api::ApiError> {
    let parsed = syn::parse_file(source).map_err(|error| {
        let span = error.span();
        crate::api::ApiError::Syntax(format!("{file}:{}: 协议文件语法错：{error}", line_of(span)))
    })?;
    let mut set = super::ProtocolSet::default();
    // 旧载体签名见证（`const _: <别名> = <路径>::<名>;`）：别名 → 声明的 op 名。一次预扫，
    // 供 `pub type` 判断「这对别名是不是旧生成器的产物」。
    let witnesses: BTreeMap<String, String> = parsed
        .items
        .iter()
        .filter_map(|item| match item {
            syn::Item::Const(item_const) => legacy_witness(item_const),
            _ => None,
        })
        .collect();
    for item in &parsed.items {
        match item {
            syn::Item::Trait(item_trait) => {
                // 协议 trait 统一名 `Ops`（非 `pub` 也认：`#[allow(dead_code, async_fn_in_trait)] trait Ops`
                // 是推荐形态——只被空 `impl Ops for ()` 引用，不导出给消费侧）。
                if item_trait.ident != "Ops" {
                    continue;
                }
                for trait_item in &item_trait.items {
                    let syn::TraitItem::Fn(method) = trait_item else {
                        continue;
                    };
                    let signature = &method.sig;
                    let params: Vec<ApiParam> = signature
                        .inputs
                        .iter()
                        .filter_map(|argument| match argument {
                            syn::FnArg::Typed(typed) => Some(ApiParam {
                                name: param_name(typed),
                                ty: convert_type(&typed.ty),
                                optional: false,
                            }),
                            syn::FnArg::Receiver(_) => None,
                        })
                        .collect();
                    let (returns, is_async) = match &signature.output {
                        syn::ReturnType::Default => (
                            ApiType::Unknown("()".to_owned()),
                            signature.asyncness.is_some(),
                        ),
                        syn::ReturnType::Type(_, ty) => match future_output(ty) {
                            Some(inner) => (convert_type(inner), true),
                            None => (convert_type(ty), signature.asyncness.is_some()),
                        },
                    };
                    set.symbols.push(ApiSymbol {
                        name: signature.ident.to_string(),
                        owner: None,
                        kind: ApiSymbolKind::Function,
                        face: SymbolFace::Value,
                        type_only: false,
                        params,
                        returns,
                        throw: None,
                        is_async,
                        line: line_of(signature.ident.span()),
                        file: file.to_owned(),
                        visibility: Visibility::External,
                    });
                }
            }
            syn::Item::Struct(item_struct) if is_pub(&item_struct.vis) => {
                set.symbols
                    .push(protocol_type(file, &item_struct.ident, ApiSymbolKind::Type));
            }
            syn::Item::Enum(item_enum) if is_pub(&item_enum.vis) => {
                set.symbols
                    .push(protocol_type(file, &item_enum.ident, ApiSymbolKind::Enum));
            }
            syn::Item::Type(item_type) if is_pub(&item_type.vis) => {
                // 旧载体产物（D26 数据面零改动）不是协议声明：成对的函数类型别名
                // `pub type <F> = fn(…)` 由同名见证声明 op（见上），跨元素类型别名
                // `pub type <A> = crate::…::<T>;` 的语义是转出（原生写法是 `pub use`）。
                if is_legacy_alias(item_type, &witnesses) {
                    continue;
                }
                set.symbols
                    .push(protocol_type(file, &item_type.ident, ApiSymbolKind::Type));
            }
            syn::Item::Const(item_const) => {
                if let Some((_, name)) = legacy_witness(item_const) {
                    set.symbols.push(ApiSymbol {
                        name,
                        owner: None,
                        kind: ApiSymbolKind::Function,
                        face: SymbolFace::Value,
                        type_only: false,
                        params: Vec::new(),
                        returns: ApiType::Unknown(String::new()),
                        throw: None,
                        is_async: false,
                        line: line_of(item_const.ident.span()),
                        file: file.to_owned(),
                        visibility: Visibility::External,
                    });
                }
            }
            syn::Item::Impl(item_impl) => {
                let Some((_, path, _)) = &item_impl.trait_ else {
                    continue;
                };
                let last = path
                    .segments
                    .last()
                    .map(|segment| segment.ident.to_string())
                    .unwrap_or_default();
                if last == "Ops" && is_unit_type(&item_impl.self_ty) {
                    set.witnessed = true;
                }
            }
            syn::Item::Use(item_use) => {
                let mut leaves: Vec<(Vec<String>, Option<String>)> = Vec::new();
                flatten_protocol_use(&item_use.tree, &mut Vec::new(), &mut leaves);
                let line = line_of(item_use.use_token.span());
                for (segments, alias) in leaves {
                    if segments.len() < 2 {
                        continue;
                    }
                    let (last, head) = (
                        segments[segments.len() - 1].clone(),
                        segments[..segments.len() - 1].to_vec(),
                    );
                    set.imports.push(super::ProtocolImport {
                        path: head.join("::"),
                        names: vec![last.clone()],
                        protocol: is_protocol_module_path(&head),
                        line,
                    });
                    if is_pub(&item_use.vis) {
                        set.reexports.push(super::ProtocolReexport {
                            name: last,
                            alias,
                            target: head.join("::"),
                            line,
                        });
                    }
                }
            }
            _ => {}
        }
    }
    Ok(set)
}

/// `use` 树摊平成（路径段 + 别名）叶子清单（协议读取的局部实现）。
fn flatten_protocol_use(
    tree: &syn::UseTree,
    stack: &mut Vec<String>,
    out: &mut Vec<(Vec<String>, Option<String>)>,
) {
    match tree {
        syn::UseTree::Path(path) => {
            stack.push(path.ident.to_string());
            flatten_protocol_use(&path.tree, stack, out);
            stack.pop();
        }
        syn::UseTree::Name(name) => {
            stack.push(name.ident.to_string());
            out.push((stack.clone(), None));
            stack.pop();
        }
        syn::UseTree::Rename(rename) => {
            stack.push(rename.ident.to_string());
            out.push((stack.clone(), Some(rename.rename.to_string())));
            stack.pop();
        }
        syn::UseTree::Group(group) => {
            for item in &group.items {
                flatten_protocol_use(item, stack, out);
            }
        }
        syn::UseTree::Glob(_) => {}
    }
}

/// 旧载体别名判据（只认两类旧生成器产物，原生写法照常进协议声明集）：
/// ① 函数类型别名 `pub type <F> = fn(…)`——文件里存在同名见证 `<F>` 时它就是旧 op 的伴随物；
/// ② 跨元素转出别名 `pub type <A> = crate::…::<T>;`——右侧是 `crate::` / `super::` /
///    `self::` 限定的多段路径（旧载体的真实形态）。本地类型别名（`pub type <A> = <本地类型>;`，
///    如 `pub type Alias = u32;`）是原生协议声明，照常进协议声明集。
fn is_legacy_alias(item_type: &syn::ItemType, witnesses: &BTreeMap<String, String>) -> bool {
    match item_type.ty.as_ref() {
        syn::Type::BareFn(_) => witnesses.contains_key(&item_type.ident.to_string()),
        syn::Type::Path(path) => is_cross_element_path(&path.path),
        _ => false,
    }
}

/// 跨元素转出路径（`crate::` / `super::` / `self::` 起首的**多段**路径）——旧载体把别处
/// 类型转出的写法；单段本地类型名（`u32` / `Item`）不是转出。
fn is_cross_element_path(path: &syn::Path) -> bool {
    let mut segments = path.segments.iter();
    let Some(first) = segments.next() else {
        return false;
    };
    let qualified = first.ident == "crate" || first.ident == "super" || first.ident == "self";
    qualified && segments.next().is_some()
}

/// 旧载体签名见证：`const _: <别名> = <路径>::<名>;` → `<别名>` → 声明的 op 名 `<名>`。
///
/// 路径至少两段（单段是本地常量，不是签名见证）；非路径表达式不认。
fn legacy_witness(item_const: &syn::ItemConst) -> Option<(String, String)> {
    if item_const.ident != "_" {
        return None;
    }
    let syn::Expr::Path(path) = item_const.expr.as_ref() else {
        return None;
    };
    let segments = &path.path.segments;
    if segments.len() < 2 {
        return None;
    }
    let alias = item_const.ty.as_ref();
    let syn::Type::Path(alias) = alias else {
        return None;
    };
    Some((
        alias.path.segments.last()?.ident.to_string(),
        segments.last()?.ident.to_string(),
    ))
}

/// 协议声明项（`pub struct/enum/type`）的符号形。
fn protocol_type(file: &str, ident: &syn::Ident, kind: ApiSymbolKind) -> ApiSymbol {
    ApiSymbol {
        name: ident.to_string(),
        owner: None,
        kind,
        face: SymbolFace::Type,
        type_only: false,
        params: Vec::new(),
        returns: ApiType::Unknown(String::new()),
        throw: None,
        is_async: false,
        line: line_of(ident.span()),
        file: file.to_owned(),
        visibility: Visibility::External,
    }
}

/// 模块路径是否指向**别的元素的协议文件**（`…::api_gen::X` 的 `api_gen` 段）。
fn is_protocol_module_path(segments: &[String]) -> bool {
    segments.iter().any(|segment| segment == "api_gen")
}

/// `impl Future<Output = T>` / `-> impl Future<Output = T> + Send` 的 `T`（RPITIT 声明面；
/// `async fn` 的返回类型不经此函数，由 `signature.asyncness` 判 async）。
fn future_output(ty: &syn::Type) -> Option<&syn::Type> {
    match ty {
        syn::Type::ImplTrait(impl_trait) => {
            impl_trait.bounds.iter().find_map(|bound| match bound {
                syn::TypeParamBound::Trait(trait_bound) => future_assoc(&trait_bound.path),
                _ => None,
            })
        }
        syn::Type::Path(path) => future_assoc(&path.path),
        _ => None,
    }
}

/// `Future<Output = T>` 路径的 `Output` 关联类型。
fn future_assoc(path: &syn::Path) -> Option<&syn::Type> {
    let segment = path.segments.last()?;
    if segment.ident != "Future" {
        return None;
    }
    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };
    arguments.args.iter().find_map(|argument| match argument {
        syn::GenericArgument::AssocType(assoc) if assoc.ident == "Output" => Some(&assoc.ty),
        _ => None,
    })
}

/// `()` 判据（见证的接收者）。
fn is_unit_type(ty: &syn::Type) -> bool {
    matches!(ty, syn::Type::Tuple(tuple) if tuple.elems.is_empty())
}
