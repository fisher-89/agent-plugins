//! Rust 依赖提取：观察根下发现 workspace / crate 清单 → crate 清单 → 逐 crate
//! 模块树 → `use` 树最长前缀匹配落到文件。
//!
//! **零子进程**（MUST NOT 调 `cargo metadata`）：只读 `Cargo.toml`（workspace
//! `members` 含 glob，经 `globset` 展开）+ `syn` 解析源文件的 `mod` / `use` /
//! `#[path]` 属性。
//!
//! 不可判定面一律留痕到 `unresolved`（宏生成的 `mod` / `include!` / 孤儿 `.rs` /
//! `mod` 声明定位不到文件 / `use` 解析失败）；**外部 crate 静默丢弃**（`std` /
//! 第三方无元素覆盖，记进报告只是噪声）。不做类型检查、不展开宏、不做完整 name
//! resolution；`pub use` 只算「声明了依赖」，不穿透追源。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use globset::{Glob, GlobSetBuilder};
use syn::spanned::Spanned;

use crate::drift::report::ArchiUnresolvedFile;

use super::ImportFact;

/// 目录递归扫描深度上限（workspace member 目录发现；相对**清单所在目录**，
/// `crates/a/b/c` 级足够）。
const MEMBER_WALK_DEPTH: usize = 4;

/// Rust specifier 解析器（crate 清单 + 模块路径 → 文件表 + 建树期 `unresolved`）。
pub struct RustResolver {
    /// crate 名 → 模块表
    crates: BTreeMap<String, CrateModules>,
    /// 建树期不可判定项（宏 `mod` / `include!` / 孤儿 `.rs` / `mod` 定位失败）
    unresolved: Vec<ArchiUnresolvedFile>,
}

/// 单 crate 的模块表。
struct CrateModules {
    /// 模块路径（`""` = crate 根；其余形如 `a::b`）→ 文件（repo 相对 POSIX）
    modules: BTreeMap<String, String>,
    /// 文件（repo 相对 POSIX）→ 模块路径
    files: BTreeMap<String, String>,
}

/// 建树累加器（读盘 + 留痕；模块表在 `RustResolver` 内）。
struct TreeBuilder<'a> {
    root: &'a Path,
    modules: CrateModules,
    unresolved: Vec<ArchiUnresolvedFile>,
    visited: BTreeSet<String>,
}

/// Rust 清单面错误（二态）：TOML 语法错（`Syntax`）与清单语义 / 缺项（`Invalid`）可辨
/// ——语法错在门禁面转为失败结论，语义错仍归扫描硬失败。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RustError {
    /// 清单 TOML 语法错（含 EOF 截断）——文案带 repo 相对路径与解析器行列
    Syntax(String),
    /// 清单语义 / 读取失败（缺 `[package] name` / 无入口 / `members` 非法 / 非法 glob）
    Invalid(String),
}

impl RustError {
    /// 错误面人读文案（两态各自透传内层）。
    pub fn message(&self) -> String {
        match self {
            RustError::Syntax(message) | RustError::Invalid(message) => message.clone(),
        }
    }
}

impl RustResolver {
    /// 解析观察根下的清单 + workspace member glob → crate 清单 → 逐 crate 模块树。
    ///
    /// workspace 清单不要求落在观察根（可在任意嵌套目录，本仓即
    /// `packages/desktop/src-tauri/Cargo.toml`）；`members` glob 相对清单所在目录
    /// 展开。观察根下无任何 `Cargo.toml` → 零 crate（纯 TS 工程合法）；member glob
    /// 命中的目录无 `Cargo.toml` → 跳过（glob 过近似的常态）；清单 / member 存在
    /// 但不可解析、缺 crate 名或无入口 → `Err`（配置面坏了不该静默变成「零命中」）。
    ///
    /// crate 表按**源码标识符形态**登记（清单名 `archi-runtime` → 键 `archi_runtime`）：
    /// `use` 路径里写的是标识符，用连字符名查表必然全部落空（声明边会被误报成
    /// 「声明未兑现」）。
    pub fn new(root: &Path) -> Result<RustResolver, RustError> {
        let mut crates: BTreeMap<String, CrateModules> = BTreeMap::new();
        let mut unresolved: Vec<ArchiUnresolvedFile> = Vec::new();
        for spec in discover_crates(root)? {
            let mut builder = TreeBuilder {
                root,
                modules: CrateModules {
                    modules: BTreeMap::new(),
                    files: BTreeMap::new(),
                },
                unresolved: Vec::new(),
                visited: BTreeSet::new(),
            };
            let module_dir = module_dir_of(&spec.entry);
            builder.build_file(&spec.entry, "", &module_dir);
            builder.collect_orphans(&spec.entry);
            crates.insert(identifier_of(&spec.name), builder.modules);
            unresolved.append(&mut builder.unresolved);
        }
        Ok(RustResolver { crates, unresolved })
    }

    /// 建树期不可判定项（宏 `mod` / `include!` / 孤儿 `.rs` / `mod` 定位失败）。
    pub fn unresolved(&self) -> &[ArchiUnresolvedFile] {
        &self.unresolved
    }

    /// 单文件 `use` 树抽取：产出规范化后的 use 路径字符串（`crate::a::b` /
    /// `self::a` / `super::a` / `<首段>::a::b` 形态）与行号。
    ///
    /// **显式 crate 引用保留前导 `::`**（`::agent::X`）：`agent::X` 与 `::agent::X`
    /// 在 Rust 名解析里起点不同（本地同名模块 vs 外部 crate），抽取期丢掉前导 `::`
    /// 会让解析侧无从消歧。
    ///
    /// 解析失败（`syn` 报错）→ `unresolved`（MUST NOT 冒充违例）。
    pub fn extract(
        &self,
        file_rel: &str,
        source: &str,
    ) -> (Vec<ImportFact>, Vec<ArchiUnresolvedFile>) {
        let mut facts = Vec::new();
        let mut unresolved = Vec::new();
        let parsed = match syn::parse_file(source) {
            Ok(parsed) => parsed,
            Err(error) => {
                unresolved.push(ArchiUnresolvedFile {
                    file: file_rel.to_owned(),
                    specifier: None,
                    message: format!("Rust 源文件解析失败：{error}"),
                });
                return (facts, unresolved);
            }
        };
        // 消费侧值引用面：本体是表达式路径首段（`f()` / `C::new()` / `C::CONST` /
        // `E::Variant` / unit 构造器）。类型注解、泛型、bound、impl 头与结构体字面量
        // `C { .. }` 不进（它们是类型命名空间）；`obj.method()` 的 receiver 不做类型
        // 追踪——按约定落类型依赖。宏调用实参按表达式重解析进本访客；宏体不展开，
        // 故宏展开生成的值引用仍不可见。
        let mut value_refs = ValueRefs::default();
        syn::visit::Visit::visit_file(&mut value_refs, &parsed);

        for item in &parsed.items {
            let syn::Item::Use(item_use) = item else {
                continue;
            };
            let line = item_use.span().start().line.max(1) as u32;
            let absolute = item_use.leading_colon.is_some();
            let reexport = !matches!(item_use.vis, syn::Visibility::Inherited);
            let mut leaves: Vec<UseLeaf> = Vec::new();
            flatten_use_tree(&item_use.tree, &mut Vec::new(), &mut leaves);
            for leaf in leaves {
                let specifier = if absolute {
                    format!("::{}", leaf.path)
                } else {
                    leaf.path
                };
                let Some(imported) = leaf.imported else {
                    // glob 的零名事实要标记「粒度不可判」；`use foo::self` 是模块本身，
                    // 不是名字面缺口，按普通零名事实走。
                    facts.push(ImportFact::new(
                        specifier,
                        line,
                        false,
                        Vec::new(),
                        Vec::new(),
                        leaf.glob,
                        reexport,
                    ));
                    continue;
                };
                // `pub use` 暂时按值依赖归档（伴生类型名由 drift 侧按 companion_map
                // 翻成类型）；普通 `use` 看 local 名有没有值引用。
                let is_type = !reexport
                    && !leaf
                        .local
                        .as_ref()
                        .is_some_and(|local| value_refs.names.contains(local));
                let type_names: Vec<String> = if is_type {
                    vec![imported.clone()]
                } else {
                    Vec::new()
                };
                facts.push(ImportFact::new(
                    specifier,
                    line,
                    // `use` 声明本身无 type-only 面（Rust 的 `use` 不区分值 / 类型）
                    false,
                    [imported],
                    type_names,
                    false,
                    reexport,
                ));
            }
        }
        (facts, unresolved)
    }

    /// 模块路径最长前缀匹配落到文件；首段是外部 crate → `None`（静默丢弃）。
    ///
    /// **uniform path 先查当前模块作用域**：本地 `mod agent;` 与同名外部 `agent` crate
    /// 并存时 Rust 解析到本地模块，只有当前模块下没有该子模块时才查 crate 表。
    /// `::agent::` 显式 crate 形态（[`Self::extract`] 保留前导 `::`）不参与本地匹配。
    /// bin 根 / `build.rs` 等不在任何模块树内的文件没有本地作用域，照旧只按 crate
    /// 表解析。
    pub fn resolve(&self, file_rel: &str, specifier: &str) -> Option<String> {
        // `::` 前缀 = 显式 crate 引用：首段只按 crate 表解释
        let explicit_crate = specifier.starts_with("::");
        let segments: Vec<&str> = specifier
            .split("::")
            .filter(|segment| !segment.is_empty())
            .collect();
        let first = *segments.first()?;
        let tail: Vec<String> = segments[1..]
            .iter()
            .map(|segment| (*segment).to_owned())
            .collect();
        let located = self.locate(file_rel);

        if explicit_crate {
            return longest_prefix(self.crates.get(first)?, &tail);
        }

        // uniform path 首段先在**当前模块**的子模块里找：本地模块阴影同名外部 crate
        if let Some((crate_name, module_segments)) = &located {
            let mut local: Vec<String> = module_segments.clone();
            local.push(first.to_owned());
            let modules = self.crates.get(crate_name)?;
            if modules.modules.contains_key(&local.join("::")) {
                local.extend(tail.iter().cloned());
                return longest_prefix(modules, &local);
            }
        }

        let Some((crate_name, module_segments)) = located else {
            // bin 根 / build.rs 等不在模块树内：上下文路径（crate:: / self:: /
            // super::）没有模块路径可用，只有 workspace crate 名照旧查表。
            return longest_prefix(self.crates.get(first)?, &tail);
        };
        let (target_crate, tail) = match first {
            "crate" => (crate_name, tail),
            "self" => {
                let mut full = module_segments;
                full.extend(tail);
                (crate_name, full)
            }
            "super" => {
                let mut rest = segments;
                let mut base = module_segments;
                while rest.first() == Some(&"super") {
                    base.pop();
                    rest.remove(0);
                }
                base.extend(rest.into_iter().map(str::to_owned));
                (crate_name, base)
            }
            // 已知 crate 名（外部 crate）：本地作用域已在上面查过
            _ => (first.to_owned(), tail),
        };
        let modules = self.crates.get(&target_crate)?;
        longest_prefix(modules, &tail)
    }

    /// 文件 → (所属 crate, 模块路径段)。
    fn locate(&self, file_rel: &str) -> Option<(String, Vec<String>)> {
        for (name, modules) in &self.crates {
            if let Some(module) = modules.files.get(file_rel) {
                let segments = if module.is_empty() {
                    Vec::new()
                } else {
                    module.split("::").map(str::to_owned).collect()
                };
                return Some((name.clone(), segments));
            }
        }
        None
    }
}

/// 模块路径最长前缀 → 文件（`""` 条目恒在案：未知尾段降级到 crate 根）。
///
/// `resolve` 之外无第二份模块前缀匹配。
fn longest_prefix(modules: &CrateModules, tail: &[String]) -> Option<String> {
    for length in (0..=tail.len()).rev() {
        let key = tail[..length].join("::");
        if let Some(file) = modules.modules.get(&key) {
            return Some(file.clone());
        }
    }
    None
}

impl TreeBuilder<'_> {
    /// 单文件建树：解析 → 登记 → 递归 `mod` 项。
    fn build_file(&mut self, file_rel: &str, module_path: &str, dir: &str) {
        if !self.visited.insert(file_rel.to_owned()) {
            return;
        }
        let full = self.root.join(file_rel);
        let source = match std::fs::read_to_string(&full) {
            Ok(source) => source,
            Err(error) => {
                self.unresolved.push(ArchiUnresolvedFile {
                    file: file_rel.to_owned(),
                    specifier: None,
                    message: format!("Rust 源文件读取失败：{error}"),
                });
                return;
            }
        };
        let parsed = match syn::parse_file(&source) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.unresolved.push(ArchiUnresolvedFile {
                    file: file_rel.to_owned(),
                    specifier: None,
                    message: format!("Rust 源文件解析失败：{error}"),
                });
                return;
            }
        };
        self.modules
            .modules
            .insert(module_path.to_owned(), file_rel.to_owned());
        self.modules
            .files
            .insert(file_rel.to_owned(), module_path.to_owned());
        self.walk_items(&parsed.items, file_rel, module_path, dir, false);
    }

    /// 项级遍历：`mod` 四种形态（外部文件 / 内联 / `#[path]` / `cfg` 两臂同路径）
    /// 与宏 / `include!` 留痕。
    ///
    /// `inline` = 当前项是否位于内联模块块内：`#[path]` 的基准目录在两种位置下
    /// 不同（见 [`Self::locate_mod`]）。
    fn walk_items(
        &mut self,
        items: &[syn::Item],
        file_rel: &str,
        module_path: &str,
        dir: &str,
        inline: bool,
    ) {
        for item in items {
            match item {
                syn::Item::Mod(item_mod) => {
                    // 模块路径保留 raw 形态（`r#loop`）：`use` 路径里写的就是它；
                    // 文件名 / 目录名用剥掉 `r#` 的标识符（盘上无 `r#` 字样）。
                    let name = item_mod.ident.to_string();
                    let file_name = name.strip_prefix("r#").unwrap_or(&name);
                    let child = join_module(module_path, &name);
                    match &item_mod.content {
                        // 内联 `mod x { … }`：登记路径（映射到本文件），子项在
                        // `<dir>/x/` 下解析
                        Some((_, inner_items)) => {
                            self.modules
                                .modules
                                .insert(child.clone(), file_rel.to_owned());
                            let inner_dir = format!("{dir}/{file_name}");
                            self.walk_items(inner_items, file_rel, &child, &inner_dir, true);
                        }
                        None => {
                            let target =
                                self.locate_mod(item_mod, file_rel, dir, file_name, inline);
                            match target {
                                Some(target) => {
                                    let target_dir = module_dir_of(&target);
                                    self.build_file(&target, &child, &target_dir);
                                }
                                None => self.unresolved.push(ArchiUnresolvedFile {
                                    file: file_rel.to_owned(),
                                    specifier: None,
                                    message: format!(
                                        "mod {name} 定位不到文件（{} 下既无 {file_name}/mod.rs 也无 \
                                         {file_name}.rs，且无 #[path]）",
                                        if dir.is_empty() { "." } else { dir }
                                    ),
                                }),
                            }
                        }
                    }
                }
                syn::Item::Macro(item_macro) => {
                    let message = if item_macro.ident.is_some() {
                        format!(
                            "macro_rules! {} 可能生成 mod，模块树不完整",
                            item_macro
                                .ident
                                .as_ref()
                                .map(ToString::to_string)
                                .unwrap_or_default()
                        )
                    } else if item_macro.mac.path.is_ident("include") {
                        "include! 展开的文件不在模块树内".to_owned()
                    } else {
                        "宏调用可能生成 mod，模块树不完整".to_owned()
                    };
                    self.unresolved.push(ArchiUnresolvedFile {
                        file: file_rel.to_owned(),
                        specifier: None,
                        message,
                    });
                }
                _ => {}
            }
        }
    }

    /// `mod x;` 的文件定位：`#[path = "…"]` 优先，其次目录形态 `x/mod.rs` 优先、
    /// 再退 `x.rs`（两形态同存时按目录形态取用，MUST NOT 报错）。
    ///
    /// `#[path]` 的基准目录分两态（rustc 规则）：顶层声明的路径相对**源文件所在
    /// 目录**（`src/foo.rs` + `#[path = "foo_test.rs"]` → `src/foo_test.rs`，不是
    /// `src/foo/foo_test.rs`）；内联模块块内的声明相对当前模块目录（`dir`）。
    /// 取值先归一（`\` → `/`、折叠 `.` / `..`）并**限根**：绝对路径或上溯越过观察根
    /// 的形态一律不采信（模块树 MUST NOT 被带出仓外），留痕走「`mod` 定位不到文件」。
    fn locate_mod(
        &self,
        item_mod: &syn::ItemMod,
        file_rel: &str,
        dir: &str,
        name: &str,
        inline: bool,
    ) -> Option<String> {
        if let Some(path) = path_attribute(&item_mod.attrs) {
            let parent;
            let base = if inline {
                dir
            } else {
                parent = parent_dir(file_rel);
                parent.as_str()
            };
            let candidate = normalize_rel(&join_rel(base, &path))?;
            return self.exists(&candidate).then_some(candidate);
        }
        let directory_form = format!("{dir}/{name}/mod.rs");
        if self.exists(&directory_form) {
            return Some(directory_form);
        }
        let file_form = format!("{dir}/{name}.rs");
        self.exists(&file_form).then_some(file_form)
    }

    /// 孤儿 `.rs` 检出：crate `src/` 下既不在模块树、又非入口的文件（无 `mod`
    /// 声明纳入）→ `unresolved`。
    ///
    /// 与入口同级的 `lib.rs` / `main.rs` 是同一包的**另一个 crate 根**（模块树只建
    /// 入口那一棵；另一棵的跨 crate `use` 走 crate 名解析），MUST NOT 记孤儿。
    fn collect_orphans(&mut self, entry: &str) {
        let src_dir = match entry.rsplit_once('/') {
            Some((dir, _)) => dir.to_owned(),
            None => String::new(),
        };
        let scan_root = if src_dir.is_empty() {
            self.root.to_path_buf()
        } else {
            self.root.join(&src_dir)
        };
        for file in walk_rs_files(&scan_root) {
            let rel = match file.strip_prefix(self.root) {
                Ok(rel) => super::posix(&rel.to_string_lossy()),
                Err(_) => continue,
            };
            if rel == entry || self.modules.files.contains_key(&rel) {
                continue;
            }
            let base = rel.rsplit('/').next().unwrap_or(&rel);
            if (base == "lib.rs" || base == "main.rs") && parent_dir(&rel) == src_dir {
                continue;
            }
            self.unresolved.push(ArchiUnresolvedFile {
                file: rel,
                specifier: None,
                message: "孤儿 .rs（未被任何 mod 声明纳入模块树）".to_owned(),
            });
        }
    }

    /// 相对路径在场判定（`root` 锚）。
    fn exists(&self, rel: &str) -> bool {
        self.root.join(rel).is_file()
    }
}

/// crate 发现结果（crate 名 + 入口文件 repo 相对路径）。
struct CrateSpec {
    name: String,
    entry: String,
}

/// 清单文件名（workspace 清单与 member 清单同名）。
const MANIFEST_FILE_NAME: &str = "Cargo.toml";

/// 观察根下的清单 → crate 清单（member glob 展开 + 逐 member 读 `[package] name`
/// 与入口；**零子进程**）。
///
/// 观察根下任意深度带 `Cargo.toml` 的目录都参与发现：workspace 清单 MUST NOT 假定
/// 落在观察根（本仓即 `packages/desktop/src-tauri/Cargo.toml`）。
///
/// - `[workspace]` 清单：`members` glob 相对**清单所在目录**展开；清单自身带
///   `[package]` 时按 crate 登记（workspace 根包 = 隐式 member）；
/// - 其余清单：按单 crate 登记（观察根单包 / 嵌套单包同形）。
///
/// 零 crate 只在观察根下没有任何清单时出现（纯 TS 工程合法）；清单存在但不可解析 /
/// 缺 crate 名 / 无入口 → 显式 `Err`（配置面坏了 MUST NOT 静默变成「零 crate = 零
/// 命中」）。
fn discover_crates(root: &Path) -> Result<Vec<CrateSpec>, RustError> {
    let mut specs: Vec<CrateSpec> = Vec::new();
    for dir in discover_manifest_dirs(root) {
        let Some(value) = read_manifest(root, &dir)? else {
            continue;
        };
        if value.get("workspace").is_some() {
            for member in expand_members(root, &dir, &value)? {
                // member glob 过近似命中的非 crate 目录 → 跳过
                if let Some(spec) = read_crate_spec(&root.join(&member), &member)? {
                    specs.push(spec);
                }
            }
            if value.get("package").is_some() {
                if let Some(spec) = read_crate_spec(&root.join(&dir), &dir)? {
                    specs.push(spec);
                }
            }
        } else if let Some(spec) = read_crate_spec(&root.join(&dir), &dir)? {
            specs.push(spec);
        }
    }
    specs.sort_by(|left, right| left.name.cmp(&right.name));
    specs.dedup_by(|left, right| left.name == right.name);
    Ok(specs)
}

/// 观察根下所有 `Cargo.toml` 的所在目录（repo 相对 POSIX；观察根目录为空串）。
///
/// 观察根自身的清单无条件参选；其余经扫描面同一遍历器（gitignore 感知、跳过隐藏与
/// 产物树）枚举——扫描面看不见的清单也不进 crate 表。
fn discover_manifest_dirs(root: &Path) -> Vec<String> {
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    if root.join(MANIFEST_FILE_NAME).is_file() {
        dirs.insert(String::new());
    }
    for file in super::walk_source_files(root) {
        if !file.ends_with(MANIFEST_FILE_NAME) {
            continue;
        }
        let Ok(rel) = file.strip_prefix(root) else {
            continue;
        };
        let rel = super::posix(&rel.to_string_lossy());
        dirs.insert(
            rel.rsplit_once('/')
                .map_or(String::new(), |(dir, _)| dir.to_owned()),
        );
    }
    dirs.into_iter().collect()
}

/// 单清单读取与解析（`Ok(None)` = 清单在枚举后被删除）。
fn read_manifest(root: &Path, dir: &str) -> Result<Option<toml::Value>, RustError> {
    let manifest = manifest_path(root, dir);
    let relative = join_rel(dir, MANIFEST_FILE_NAME);
    let text = match std::fs::read_to_string(&manifest) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(RustError::Invalid(format!(
                "清单读取失败（{relative}）：{error}"
            )))
        }
    };
    toml::from_str(&text).map(Some).map_err(|error| {
        RustError::Syntax(format!(
            "清单语法错误（{relative}）：{error}——修复该文件语法后重新运行架构检查"
        ))
    })
}

/// workspace `members` glob → 成员目录（repo 相对 POSIX；零匹配合法）。
///
/// 匹配面是**清单所在目录**的相对路径（Cargo 语义），不是观察根锚的绝对路径—
/// 成员条目在本仓形如 `crates/core/agent`，绝对路径永不命中。条目先归一（`\` →
/// `/`、剥 `./`）。
fn expand_members(
    root: &Path,
    workspace_dir: &str,
    manifest: &toml::Value,
) -> Result<Vec<String>, RustError> {
    let Some(members) = manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
    else {
        return Ok(Vec::new());
    };
    let members = members.as_array().ok_or_else(|| {
        RustError::Invalid(format!(
            "workspace members 不是数组（{}）",
            manifest_path(root, workspace_dir).display()
        ))
    })?;
    let mut builder = GlobSetBuilder::new();
    let mut any = false;
    for entry in members {
        let Some(pattern) = entry.as_str() else {
            continue;
        };
        let pattern = super::posix(pattern);
        let glob = Glob::new(&pattern).map_err(|error| {
            RustError::Invalid(format!(
                "workspace members 条目非法：\"{pattern}\"（{error}；{}）",
                manifest_path(root, workspace_dir).display()
            ))
        })?;
        builder.add(glob);
        any = true;
    }
    if !any {
        return Ok(Vec::new());
    }
    let set = builder.build().map_err(|error| {
        RustError::Invalid(format!(
            "workspace members 编译失败（{}）：{error}",
            manifest_path(root, workspace_dir).display()
        ))
    })?;
    let base = if workspace_dir.is_empty() {
        root.to_path_buf()
    } else {
        root.join(workspace_dir)
    };
    let prefix = format!("{workspace_dir}/");
    let mut found: BTreeSet<String> = BTreeSet::new();
    for dir in walk_dirs(&base) {
        let Ok(rel) = dir.strip_prefix(root) else {
            continue;
        };
        let rel = super::posix(&rel.to_string_lossy());
        let relative_to_workspace = if workspace_dir.is_empty() {
            rel.clone()
        } else {
            match rel.strip_prefix(&prefix) {
                Some(rest) => rest.to_owned(),
                None => continue,
            }
        };
        if set.is_match(&relative_to_workspace) {
            found.insert(rel);
        }
    }
    Ok(found.into_iter().collect())
}

/// 清单绝对路径（`root` 锚；`dir` 为空即观察根）。
fn manifest_path(root: &Path, dir: &str) -> std::path::PathBuf {
    root.join(dir).join(MANIFEST_FILE_NAME)
}

/// 单清单目录的 crate 名与入口（`[lib].path` → `src/lib.rs` → `src/main.rs`）。
///
/// `Ok(None)` = 该目录无 `Cargo.toml`（member glob 过近似命中，不是 crate）；
/// 有清单但读 / 解析失败、缺 `[package] name`、无入口文件 → `Err`（MUST NOT 静默
/// 吞成「少一个 crate」，那会让该 crate 的跨 crate 依赖整体消失）。
fn read_crate_spec(crate_dir: &Path, dir: &str) -> Result<Option<CrateSpec>, RustError> {
    let manifest = crate_dir.join("Cargo.toml");
    let relative = join_rel(dir, MANIFEST_FILE_NAME);
    let text = match std::fs::read_to_string(&manifest) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(RustError::Invalid(format!(
                "member 清单读取失败（{relative}）：{error}"
            )))
        }
    };
    let value: toml::Value = toml::from_str(&text).map_err(|error| {
        RustError::Syntax(format!(
            "member 清单语法错误（{relative}）：{error}——修复该文件语法后重新运行架构检查"
        ))
    })?;
    let name = value
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(toml::Value::as_str)
        .ok_or_else(|| RustError::Invalid(format!("member 缺 [package] name（{relative}）")))?
        .to_owned();
    let lib_path = value
        .get("lib")
        .and_then(|lib| lib.get("path"))
        .and_then(toml::Value::as_str);
    let mut candidates: Vec<&str> = Vec::new();
    if let Some(path) = lib_path {
        candidates.push(path);
    }
    candidates.push("src/lib.rs");
    candidates.push("src/main.rs");
    for candidate in candidates {
        if crate_dir.join(candidate).is_file() {
            return Ok(Some(CrateSpec {
                name,
                entry: join_rel(dir, candidate),
            }));
        }
    }
    Err(RustError::Invalid(format!(
        "member 无入口文件（{relative}）"
    )))
}

/// 拼接 repo 相对路径（`dir` 为空即文件名本身）。
fn join_rel(dir: &str, rel: &str) -> String {
    if dir.is_empty() {
        rel.to_owned()
    } else {
        format!("{dir}/{rel}")
    }
}

/// 清单名 → 源码标识符形态（`-` → `_`；`use` 路径里写的是标识符）。
fn identifier_of(name: &str) -> String {
    name.replace('-', "_")
}

/// 相对路径归一（`\` → `/`、折叠 `.` 与 `..`、去空段）。
///
/// **限根**：绝对路径（前导 `/` 或含盘符的 `:`）与上溯越过观察根的形态（`..` 把
/// 栈弹空）一律 `None`——`#[path = "../../out/x.rs"]` MUST NOT 把模块树带出仓外；
/// 归一结果为空（如 `#[path = "."]`）同判 `None`。
fn normalize_rel(path: &str) -> Option<String> {
    let unified = path.replace('\\', "/");
    if unified.starts_with('/') || unified.contains(':') {
        return None;
    }
    let mut segments: Vec<&str> = Vec::new();
    for segment in unified.split('/') {
        match segment {
            "" | "." => continue,
            ".." => {
                segments.pop()?;
            }
            other => segments.push(other),
        }
    }
    if segments.is_empty() {
        return None;
    }
    Some(segments.join("/"))
}

/// 模块路径拼接（crate 根模块路径为空串）。
fn join_module(module_path: &str, name: &str) -> String {
    if module_path.is_empty() {
        name.to_owned()
    } else {
        format!("{module_path}::{name}")
    }
}

/// 文件所属模块的子模块目录（`src/lib.rs` / `src/main.rs` → `src`；
/// `src/foo.rs` → `src/foo`；`src/foo/mod.rs` → `src/foo`）。
///
/// 三个 crate 入口文件与 `mod.rs` 同判：其子模块落在**文件所在目录**下；其余
/// `foo.rs` 的子模块落在 `foo/` 目录下（rustc 的 file-module 规则）。
fn module_dir_of(file_rel: &str) -> String {
    let base = file_rel.rsplit('/').next().unwrap_or(file_rel);
    if base == "mod.rs" || base == "lib.rs" || base == "main.rs" {
        return parent_dir(file_rel);
    }
    match file_rel.strip_suffix(".rs") {
        Some(stripped) => stripped.to_owned(),
        None => parent_dir(file_rel),
    }
}

/// 父目录（repo 相对 POSIX；顶层文件 → 空串）。
fn parent_dir(file_rel: &str) -> String {
    file_rel
        .rsplit_once('/')
        .map_or(String::new(), |(dir, _)| dir.to_owned())
}

/// `#[path = "…"]` 属性值（唯一覆盖默认推导的形态）。
fn path_attribute(attrs: &[syn::Attribute]) -> Option<String> {
    for attr in attrs {
        if !attr.path().is_ident("path") {
            continue;
        }
        if let syn::Meta::NameValue(meta) = &attr.meta {
            if let syn::Expr::Lit(literal) = &meta.value {
                if let syn::Lit::Str(value) = &literal.lit {
                    return Some(value.value());
                }
            }
        }
    }
    None
}

/// `use` 树的一支叶子：路径原文 + 被引入名 + 本地绑定名。
struct UseLeaf {
    /// 规范化后的 use 路径（不含显式 crate 前导 `::`，由调用方补）
    path: String,
    /// 被引入名（`Rename` 取原名）；`self` / glob 为 `None`
    imported: Option<String>,
    /// 本地绑定名（`Rename` 取别名）；只供值引用分类，不进事实
    local: Option<String>,
    /// 是否 glob（零名事实的来源）
    glob: bool,
}

/// 消费侧值引用收集器：表达式路径**首段**即导入名的值使用（`f()` / `C::new()` /
/// `C::CONST` / `E::Variant` / unit / tuple 构造器）。结构体字面量 `C { .. }` 走
/// `ExprStruct`，不进本收集器（类型命名空间）；`obj.method()` 的 receiver 不追类型。
///
/// 只取首段：`C::new` 的 `new` 不是导入名，取全段会把同名导入 `use x::new` 误判为值。
///
/// 宏调用实参按表达式重解析（宏体仍不展开）：实参是 `TokenStream`，默认访问器不
/// 展开；重解析失败静默忽略，保持 under-approx。
#[derive(Default)]
struct ValueRefs {
    names: BTreeSet<String>,
}

impl<'ast> syn::visit::Visit<'ast> for ValueRefs {
    fn visit_expr_path(&mut self, node: &'ast syn::ExprPath) {
        if let Some(segment) = node.path.segments.first() {
            self.names.insert(segment.ident.to_string());
        }
        syn::visit::visit_expr_path(self, node);
    }

    fn visit_expr_macro(&mut self, node: &'ast syn::ExprMacro) {
        syn::visit::visit_expr_macro(self, node);
        self.visit_macro_args(&node.mac);
    }

    fn visit_stmt_macro(&mut self, node: &'ast syn::StmtMacro) {
        syn::visit::visit_stmt_macro(self, node);
        self.visit_macro_args(&node.mac);
    }

    fn visit_item_macro(&mut self, node: &'ast syn::ItemMacro) {
        // `macro_rules! name` 定义（ident 有值）是模板，不解析
        if node.ident.is_some() {
            return;
        }
        for attr in &node.attrs {
            syn::visit::Visit::visit_attribute(self, attr);
        }
        self.visit_item_macro_args(&node.mac);
    }

    fn visit_impl_item_macro(&mut self, node: &'ast syn::ImplItemMacro) {
        for attr in &node.attrs {
            syn::visit::Visit::visit_attribute(self, attr);
        }
        self.visit_item_macro_args(&node.mac);
    }

    fn visit_trait_item_macro(&mut self, node: &'ast syn::TraitItemMacro) {
        for attr in &node.attrs {
            syn::visit::Visit::visit_attribute(self, attr);
        }
        self.visit_item_macro_args(&node.mac);
    }

    fn visit_foreign_item_macro(&mut self, node: &'ast syn::ForeignItemMacro) {
        for attr in &node.attrs {
            syn::visit::Visit::visit_attribute(self, attr);
        }
        self.visit_item_macro_args(&node.mac);
    }
}

impl ValueRefs {
    /// 项位宏实参：先按项列表解析（`thread_local! { static X: T = ...; }` 一类），
    /// 失败退表达式重解析。
    fn visit_item_macro_args(&mut self, mac: &syn::Macro) {
        if is_non_evaluated_macro(&mac.path) {
            return;
        }
        if !self.visit_items_from_tokens(mac.tokens.clone()) {
            self.visit_macro_args(mac);
        }
    }

    fn visit_items_from_tokens(&mut self, tokens: proc_macro2::TokenStream) -> bool {
        let parser = |input: syn::parse::ParseStream<'_>| -> syn::Result<Vec<syn::Item>> {
            let mut items = Vec::new();
            while !input.is_empty() {
                items.push(input.parse::<syn::Item>()?);
            }
            Ok(items)
        };
        let Ok(items) = syn::parse::Parser::parse2(parser, tokens) else {
            return false;
        };
        for item in &items {
            syn::visit::Visit::visit_item(self, item);
        }
        true
    }

    /// 宏实参重解析：整段表达式列表 → 容错逐段（token tree 跳过，group 递归）。
    fn visit_macro_args(&mut self, mac: &syn::Macro) {
        if is_non_evaluated_macro(&mac.path) {
            return;
        }
        if is_pattern_macro(&mac.path) {
            visit_first_expression(self, mac.tokens.clone());
            return;
        }
        let parser = syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated;
        if let Ok(exprs) = syn::parse::Parser::parse2(parser, mac.tokens.clone()) {
            for expr in &exprs {
                syn::visit::Visit::visit_expr(self, expr);
            }
            return;
        }
        visit_macro_tokens(self, mac.tokens.clone());
    }
}

/// 模式宏（`matches!` / `assert_matches!`）：只取首参表达式；模式位里的类型路径
/// 不是值引用，重解析会把 `Enum::Variant` 误记成值（反向翻类型）。
fn is_pattern_macro(path: &syn::Path) -> bool {
    last_ident_in(path, &["matches", "assert_matches", "debug_assert_matches"])
}

/// 实参不是被求值表达式的宏：重解析会把字面量 / 模板里的标识符误记成值引用。
fn is_non_evaluated_macro(path: &syn::Path) -> bool {
    last_ident_in(
        path,
        &[
            "stringify",
            "cfg",
            "quote",
            "quote_spanned",
            "include",
            "include_str",
            "include_bytes",
            "env",
            "option_env",
            "compile_error",
            "line",
            "column",
            "file",
            "module_path",
            "concat",
        ],
    )
}

/// 按末段名判定（兼容 `std::stringify!` 形态）。
fn last_ident_in(path: &syn::Path, names: &[&str]) -> bool {
    path.segments
        .last()
        .is_some_and(|segment| names.iter().any(|name| segment.ident == *name))
}

/// 只访问宏实参里的首个表达式（模式宏用）。
fn visit_first_expression(visitor: &mut ValueRefs, tokens: proc_macro2::TokenStream) {
    let parser = |input: syn::parse::ParseStream<'_>| -> syn::Result<()> {
        let expr: syn::Expr = input.parse()?;
        syn::visit::Visit::visit_expr(visitor, &expr);
        let _rest: proc_macro2::TokenStream = input.parse()?;
        Ok(())
    };
    let _ = syn::parse::Parser::parse2(parser, tokens);
}

/// 容错逐段：每轮消费一个表达式或一个 token tree（group 递归进内部 token），必然
/// 终止；解析失败静默忽略。
fn visit_macro_tokens(visitor: &mut ValueRefs, tokens: proc_macro2::TokenStream) {
    use syn::parse::discouraged::Speculative as _;
    let parser = |input: syn::parse::ParseStream<'_>| -> syn::Result<()> {
        while !input.is_empty() {
            let fork = input.fork();
            if let Ok(expr) = fork.parse::<syn::Expr>() {
                input.advance_to(&fork);
                syn::visit::Visit::visit_expr(visitor, &expr);
                continue;
            }
            let tree = input.step(|cursor| match cursor.token_tree() {
                Some((tree, rest)) => Ok((tree, rest)),
                None => Err(cursor.error("无法解析的宏实参")),
            })?;
            if let proc_macro2::TokenTree::Group(group) = tree {
                visit_macro_tokens(visitor, group.stream());
            }
        }
        Ok(())
    };
    let _ = syn::parse::Parser::parse2(parser, tokens);
}

/// `use` 树展开为叶子清单（`use a::{b, c}` → `a::b` / `a::c` 两条，各带自己的名字）。
///
/// 名字口径（唯一实现）：`Name` → 该标识符；`Rename` → **被引入名**（`node.ident`，
/// 不是别名 `rename`）；`Glob` → 模块路径、**无名**（glob 没有可枚举的符号）；
/// 末段恰为 `self` → **无名**（`self` 就是模块本身，最长前缀会吃掉全部段）。
fn flatten_use_tree(tree: &syn::UseTree, prefix: &mut Vec<String>, out: &mut Vec<UseLeaf>) {
    match tree {
        syn::UseTree::Path(node) => {
            prefix.push(node.ident.to_string());
            flatten_use_tree(&node.tree, prefix, out);
            prefix.pop();
        }
        syn::UseTree::Name(node) => {
            let ident = node.ident.to_string();
            let mut segments = prefix.clone();
            segments.push(ident.clone());
            let (imported, local) = if ident == "self" {
                (None, None)
            } else {
                (Some(ident.clone()), Some(ident))
            };
            out.push(UseLeaf {
                path: segments.join("::"),
                imported,
                local,
                glob: false,
            });
        }
        syn::UseTree::Rename(node) => {
            let ident = node.ident.to_string();
            let mut segments = prefix.clone();
            segments.push(ident.clone());
            let (imported, local) = if ident == "self" {
                (None, None)
            } else {
                (Some(ident), Some(node.rename.to_string()))
            };
            out.push(UseLeaf {
                path: segments.join("::"),
                imported,
                local,
                glob: false,
            });
        }
        syn::UseTree::Glob(_) => {
            if !prefix.is_empty() {
                out.push(UseLeaf {
                    path: prefix.join("::"),
                    imported: None,
                    local: None,
                    glob: true,
                });
            }
        }
        syn::UseTree::Group(node) => {
            for item in &node.items {
                flatten_use_tree(item, prefix, out);
            }
        }
    }
}

/// 目录枚举（member glob 匹配用；跳过构建 / 依赖产物树与隐藏目录，深度受限）。
fn walk_dirs(root: &Path) -> Vec<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    let mut frontier: Vec<(std::path::PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = frontier.pop() {
        if depth >= MEMBER_WALK_DEPTH {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.')
                || matches!(name.as_str(), "target" | "node_modules" | "dist" | "build")
            {
                continue;
            }
            if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                continue;
            }
            let child = entry.path();
            dirs.push(child.clone());
            frontier.push((child, depth + 1));
        }
    }
    dirs
}

/// crate `src/` 下的 `.rs` 文件清单（孤儿检出用；跳过隐藏与产物树）。
fn walk_rs_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    let mut frontier: Vec<std::path::PathBuf> = vec![dir.to_path_buf()];
    while let Some(current) = frontier.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || matches!(name.as_str(), "target" | "node_modules") {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                frontier.push(entry.path());
            } else if kind.is_file() && name.ends_with(".rs") {
                files.push(entry.path());
            }
        }
    }
    files
}
