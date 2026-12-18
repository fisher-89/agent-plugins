//! `api::extract::rust`（Rust 取数器）的单元测试：四类声明抽取、多行签名的 AST 归一
//! （对照「按行截取」反例）、`visibility` 四值判据（`pub mod` 链 / 私有 `mod` /
//! `pub(crate)` / `#[cfg(test)]` 子树）、`impl` 方法的 owner 与可达性、构造器如实抽名、
//! `ApiType` 映射表、无法归类类型的留痕与行号边界。
//!
//! 零 mock：真实 `syn` / `proc-macro2` AST 解析（多行签名与行号即被测语义，任何替身
//! 都会抹掉「截半」判据）；零落盘（`extract_file` 接源文本，`extract_crate` 用真实
//! 临时目录里的模块树）。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::normalize_signature;
use super::rust::{extract_crate, extract_file};
use super::{ApiSymbol, ApiSymbolKind, ApiType, Visibility};

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-extract-rust-test-{}-{}-{}",
            std::process::id(),
            unique,
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("创建临时目录失败");
        TempDir(dir)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录失败");
        }
        fs::write(&path, content).expect("写文件失败");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 单文件抽取的缺省实参（`file` / `crate_name` 只供诊断定位，不改符号集）。
fn extract(source: &str) -> Vec<ApiSymbol> {
    extract_file("crates/x/src/lib.rs", source, "x")
}

/// 按名字找符号（缺失即断言失败——抽取缺项是真缺陷而非可选）。
fn find<'a>(symbols: &'a [ApiSymbol], name: &str) -> &'a ApiSymbol {
    symbols
        .iter()
        .find(|symbol| symbol.name == name)
        .unwrap_or_else(|| {
            panic!(
                "符号 `{name}` 未抽出（实际：{:?}）",
                symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
            )
        })
}

/// 子串所在行号（1 起始）。
fn line_at(source: &str, needle: &str) -> u32 {
    let index = source
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("源文本中找不到 {needle:?}"));
    index as u32 + 1
}

// ---------------------------------------------------------------------------
// 四类声明
// ---------------------------------------------------------------------------

/// 正向（AC-5）：`pub struct` / `pub trait` / `pub enum` / `pub fn` → 四条符号，
/// `kind` 与 `name` 逐项，`line` 均为声明行（1 起始）。
#[test]
fn extract_file四类声明抽取() {
    let source = "pub struct S;\npub trait T {}\npub enum E {\n    A,\n}\npub fn f() -> String {\n    String::new()\n}\n";
    let symbols = extract(source);
    assert_eq!(symbols.len(), 4, "四条声明各一符号：{symbols:?}");

    let expected = [
        ("S", ApiSymbolKind::Type, "pub struct S;"),
        ("T", ApiSymbolKind::Trait, "pub trait T {}"),
        ("E", ApiSymbolKind::Enum, "pub enum E {"),
        ("f", ApiSymbolKind::Function, "pub fn f()"),
    ];
    for (name, kind, needle) in expected {
        let symbol = find(&symbols, name);
        assert_eq!(symbol.kind, kind, "{name} 的形态");
        assert_eq!(
            symbol.line,
            line_at(source, needle),
            "{name} 的行号指向声明行"
        );
        assert_eq!(
            symbol.visibility,
            Visibility::External,
            "顶层 pub 链可达 → external"
        );
    }
}

// ---------------------------------------------------------------------------
// 多行签名（proposal 反例在案）
// ---------------------------------------------------------------------------

/// 正向：跨 5 行的签名 → 参数与返回完整抽取；对照「按行截取」只得残缺参数（断言
/// 真实抽取与截半结果不相等）。
#[test]
fn extract_file多行签名ast归一() {
    let source = "pub fn f(\n    a: &str,\n    b: Vec<u8>,\n) -> Result<String, String> {\n    Ok(String::new())\n}\n";
    let symbols = extract(source);
    assert_eq!(symbols.len(), 1, "一条函数：{symbols:?}");
    let symbol = &symbols[0];
    assert_eq!(symbol.name, "f");
    assert_eq!(symbol.params.len(), 2, "跨行参数全抽（按行截取只得残缺）");
    assert_eq!(symbol.params[0].ty, ApiType::Str);
    assert_eq!(
        symbol.params[1].ty,
        ApiType::List(Box::new(ApiType::Int)),
        "Vec<u8> → list<int>"
    );
    assert_eq!(
        symbol.returns,
        ApiType::Outcome(Box::new(ApiType::OwnedString)),
        "Result<String, String> → Outcome(OwnedString)"
    );

    // 「按行截取」反例：首行只有 `pub fn f(` 之前的内容，切成 0 个参数
    let first_line = source.lines().next().expect("首行");
    let greedy: Vec<&str> = first_line
        .strip_prefix("pub fn f(")
        .unwrap_or(first_line)
        .split(',')
        .filter(|part| !part.trim().is_empty())
        .collect();
    assert_eq!(greedy.len(), 0, "按行截取（首行）得零参数");
    assert_ne!(
        greedy.len(),
        symbol.params.len(),
        "真实抽取得 {} 个参数，与截半结果不相等",
        symbol.params.len()
    );
}

// ---------------------------------------------------------------------------
// visibility 四值
// ---------------------------------------------------------------------------

/// 正向（D19）：`pub mod` 链可达 → `External`；顶层 `pub struct` → `External`。
#[test]
fn extract_file的pub链可达为external() {
    let source = "pub mod a {\n    pub fn f() {}\n    pub struct Inner;\n}\npub struct S;\n";
    let symbols = extract(source);
    assert_eq!(
        find(&symbols, "f").visibility,
        Visibility::External,
        "pub mod 内的 pub fn 可达"
    );
    assert_eq!(
        find(&symbols, "Inner").visibility,
        Visibility::External,
        "pub mod 内的 pub struct 可达"
    );
    assert_eq!(
        find(&symbols, "S").visibility,
        Visibility::External,
        "顶层 pub struct 可达"
    );
}

/// 边界：私有 `mod` 内的 `pub` → `CrateOnly`（`pub` 不等于 external）。
#[test]
fn extract_file的私有mod内pub为crateonly() {
    let source = "mod inner {\n    pub fn f() {}\n}\n";
    let symbols = extract(source);
    assert_eq!(
        find(&symbols, "f").visibility,
        Visibility::CrateOnly,
        "私有 mod 内的 pub 链断 → crateOnly"
    );
}

/// 边界：`pub(crate)` → `CrateOnly`；`pub(super)` / `pub(in crate::x)` 不在跨元素可达面
/// （`crate` 以外的 restricted 判据不命中 → 不入符号表；四值内、零第五值）。
#[test]
fn extract_file的restricted可见性() {
    let source =
        "pub(crate) fn write_report() {}\npub(super) fn a() {}\npub(in crate::x) fn b() {}\n";
    let symbols = extract(source);
    assert_eq!(
        find(&symbols, "write_report").visibility,
        Visibility::CrateOnly,
        "pub(crate) → crateOnly"
    );
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["write_report"],
        "`pub(super)` / `pub(in crate::x)` 不入公开面"
    );
    for symbol in &symbols {
        assert!(
            Visibility::ALL.contains(&symbol.visibility),
            "所有落入符号表的可见性都在四值内"
        );
    }
}

/// 边界：`#[cfg(test)]` 子树 → `TestOnly`（判据挂在 `mod` 属性上，子树内全部符号随之
/// 降级）；同文件另含 `pub fn prod()` → 该条仍 `External`（互不污染）。
#[test]
fn extract_file的cfg_test树为testonly() {
    let source = "#[cfg(test)]\nmod tests {\n    pub fn helper() {}\n    pub struct Fixture;\n}\n\npub fn prod() {}\n";
    let symbols = extract(source);
    assert_eq!(
        find(&symbols, "helper").visibility,
        Visibility::TestOnly,
        "cfg(test) mod 内的函数 → testOnly"
    );
    assert_eq!(
        find(&symbols, "Fixture").visibility,
        Visibility::TestOnly,
        "cfg(test) mod 内的类型 → testOnly"
    );
    assert_eq!(
        find(&symbols, "prod").visibility,
        Visibility::External,
        "同文件生产符号不受污染"
    );
}

// ---------------------------------------------------------------------------
// impl 方法与构造器
// ---------------------------------------------------------------------------

/// 正向（D19）：`impl S { pub fn m(&self) {} }` → `owner = Some("S")`、`kind = Function`、
/// 可见性随接收类型的模块链（私有 `mod` 内 → `CrateOnly`）。
#[test]
fn extract_file的impl方法owner与可达性() {
    let external = "pub struct S;\nimpl S {\n    pub fn m(&self) {}\n}\n";
    let symbols = extract(external);
    let method = find(&symbols, "m");
    assert_eq!(method.owner.as_deref(), Some("S"), "owner 取接收类型名");
    assert_eq!(method.kind, ApiSymbolKind::Function, "方法仍是函数");
    assert_eq!(
        method.visibility,
        Visibility::External,
        "pub 类型的方法可达"
    );

    // 链断（私有 mod 内）→ 方法与类型同为 crateOnly（可达性随模块链，不随 pub 字面量）
    let private_module =
        "mod hidden {\n    pub struct Hidden;\n    impl Hidden {\n        pub fn m(&self) {}\n    }\n}\n";
    let symbols = extract(private_module);
    assert_eq!(
        find(&symbols, "m").visibility,
        Visibility::CrateOnly,
        "私有 mod 内 impl 的 pub 方法 → crateOnly"
    );
    assert_eq!(
        find(&symbols, "Hidden").visibility,
        Visibility::CrateOnly,
        "同链上的类型亦 crateOnly"
    );
}

/// 边界（D11）：构造器如实抽名、不过滤（过滤只在 `check` / `emit` 侧）。
#[test]
fn extract_file的构造器不过滤() {
    let source = "pub struct S;\nimpl S {\n    pub fn new() -> Self { Self }\n}\n";
    let symbols = extract(source);
    let constructor = find(&symbols, "new");
    assert_eq!(
        constructor.owner.as_deref(),
        Some("S"),
        "构造器如实入表（零过滤）"
    );
    assert_eq!(constructor.kind, ApiSymbolKind::Function);
}

/// 边界：`use x::*;` 不产生符号；同名符号两处声明（不同 mod）→ 两条各自在案、`line`
/// 可辨（不静默去重）。
#[test]
fn extract_file的glob导入与同名符号() {
    let glob = "use x::*;\npub struct S;\n";
    let symbols = extract(glob);
    assert_eq!(symbols.len(), 1, "glob 导入不产符号：{symbols:?}");
    assert_eq!(symbols[0].name, "S");

    let source = "pub mod a {\n    pub fn f() {}\n}\npub mod b {\n    pub fn f() {}\n}\n";
    let symbols = extract(source);
    let same_name: Vec<&ApiSymbol> = symbols.iter().filter(|symbol| symbol.name == "f").collect();
    assert_eq!(same_name.len(), 2, "同名两处各自在案（不静默去重）");
    assert_ne!(same_name[0].line, same_name[1].line, "line 可辨");
}

// ---------------------------------------------------------------------------
// ApiType 映射表
// ---------------------------------------------------------------------------

/// 正向（AC-5 / D10）：14 种入参形态逐项映射（`&str` / `String` / `&'static str` /
/// 整型族 / `f64` / `bool` / `&[T]` / `Vec<T>` / `Option<T>` / `Result<T, String>` /
/// `BTreeMap<K, V>` / 自定义类型）。
#[test]
fn extract_file的api_type映射表() {
    let source = "\
pub fn f_str(input: &str) {}
pub fn f_owned(input: String) {}
pub fn f_static(input: &'static str) {}
pub fn f_i64(v: i64) {}
pub fn f_u32(v: u32) {}
pub fn f_usize(v: usize) {}
pub fn f_f64(v: f64) {}
pub fn f_bool(v: bool) {}
pub fn f_slice(v: &[u8]) {}
pub fn f_vec(v: Vec<String>) {}
pub fn f_opt(v: Option<u8>) {}
pub fn f_result(v: Result<u8, String>) {}
pub fn f_map(v: std::collections::BTreeMap<String, u8>) {}
pub fn f_custom(v: Custom) {}
";
    let symbols = extract(source);
    let cases: [(&str, ApiType); 14] = [
        ("f_str", ApiType::Str),
        ("f_owned", ApiType::OwnedString),
        // `&'static str` 是引用形态，剥壳后与 `&str` 同归 `Str`
        ("f_static", ApiType::Str),
        ("f_i64", ApiType::Int),
        ("f_u32", ApiType::Int),
        ("f_usize", ApiType::Int),
        ("f_f64", ApiType::Float),
        ("f_bool", ApiType::Bool),
        ("f_slice", ApiType::List(Box::new(ApiType::Int))),
        ("f_vec", ApiType::List(Box::new(ApiType::OwnedString))),
        ("f_opt", ApiType::Optional(Box::new(ApiType::Int))),
        ("f_result", ApiType::Outcome(Box::new(ApiType::Int))),
        ("f_map", ApiType::Map(Box::new(ApiType::Int))),
        ("f_custom", ApiType::Named("Custom".to_owned())),
    ];
    for (name, expected) in cases {
        let symbol = find(&symbols, name);
        assert_eq!(symbol.params[0].ty, expected, "{name} 的入参映射");
    }
}

/// 异常：`impl Trait` / 关联类型 / 元组 → `Unknown(原文)` 且原文非空（归一仍可比对）；
/// `Box<dyn Trait>` 按路径末段归 `Named("Box")`（取数器的已知近似，如实断言）。
#[test]
fn extract_file无法归类类型留痕() {
    let source = "\
pub fn f_impl(input: impl Iterator<Item = u8>) {}
pub fn f_tuple(input: (u8, u8)) {}
pub fn f_never(input: fn()) {}
pub fn f_assoc(input: <T as Tr>::Item) {}
pub fn f_boxed(input: Box<dyn std::fmt::Debug>) {}
";
    let symbols = extract(source);
    for name in ["f_impl", "f_tuple", "f_never"] {
        let ty = &find(&symbols, name).params[0].ty;
        match ty {
            ApiType::Unknown(raw) => {
                assert!(!raw.is_empty(), "{name} 的 Unknown 原文非空（可辨留痕）");
            }
            other => panic!("{name} 应归 Unknown，实际：{other:?}"),
        }
    }
    // 已知近似：`Box<dyn Trait>` 与关联类型 `<T as Tr>::Item` 的 AST 路径末段分别是
    // `Box` / `Item`，泛型实参与限定段不求值 → 归 `Named(末段)`，如实断言不虚构
    for (name, expected) in [("f_boxed", "Box"), ("f_assoc", "Item")] {
        assert_eq!(
            find(&symbols, name).params[0].ty,
            ApiType::Named(expected.to_owned()),
            "{name} 按路径末段归 Named"
        );
    }
}

// ---------------------------------------------------------------------------
// 异常 / 边界：语法错、行号、宏、规模、形参
// ---------------------------------------------------------------------------

/// 异常：空源 → 空 `Vec`；缺右括号 / 非法 token → 空 `Vec`（`syn::parse_file` 失败即
/// 不猜测）；100 KB 源不 panic。
#[test]
fn extract_file语法错源不猜() {
    assert!(extract("").is_empty(), "空源零符号");
    assert!(
        extract("pub fn f( {").is_empty(),
        "缺右括号即解析失败 → 空集"
    );
    assert!(
        extract("pub pub fn @@() {}").is_empty(),
        "非法 token 即解析失败 → 空集"
    );

    let mut big = String::new();
    for index in 0..2000 {
        big.push_str(&format!(
            "/// 文档注释 {index}\npub fn op{index}(input: &str) -> String {{\n    String::new()\n}}\n"
        ));
    }
    assert!(big.len() > 100_000, "夹具应超 100 KB");
    let symbols = extract(&big);
    assert_eq!(symbols.len(), 2000, "大文件不 panic、不截断");
}

/// 边界（int 边界）：声明在首行 → `line == 1`；第 1000 行 → `line == 1000`；`span-locations`
/// 特性生效（行号恒 ≠ 0）。
#[test]
fn extract_file行号边界() {
    let first_line = extract("pub fn f() {}\n");
    assert_eq!(first_line[0].line, 1, "首行声明 line == 1");

    let mut padded = String::new();
    for index in 0..999 {
        padded.push_str(&format!("// 填充 {index}\n"));
    }
    padded.push_str("pub fn f() {}\n");
    let symbols = extract(&padded);
    assert_eq!(
        find(&symbols, "f").line,
        1000,
        "第 1000 行声明 line == 1000"
    );
    assert_ne!(
        find(&symbols, "f").line,
        0,
        "span-locations 生效（行号恒 ≠ 0）"
    );
}

/// 边界：`#[derive(..)]` 属性不产生符号；`macro_rules!` 零符号；属性值字符串不被当
/// 符号。
#[test]
fn extract_file宏与属性干扰() {
    let derived = "#[derive(Debug, Clone)]\npub struct S;\n";
    let symbols = extract(derived);
    assert_eq!(symbols.len(), 1, "属性不产生符号：{symbols:?}");
    assert_eq!(symbols[0].name, "S");

    let macro_only = "macro_rules! m {\n    () => {};\n}\n";
    assert!(extract(macro_only).is_empty(), "macro_rules! 零符号");

    let attr_value = "#[serde(rename_all = \"camelCase\")]\npub struct S;\n";
    let symbols = extract(attr_value);
    assert_eq!(symbols.len(), 1, "属性值字符串不被当符号：{symbols:?}");
    assert!(
        !symbols.iter().any(|symbol| symbol.name == "camelCase"),
        "属性值不进符号表"
    );
}

/// 边界：500 个 `pub fn` → 符号数 500、无重复、无截断。
#[test]
fn extract_file大文件规模() {
    let mut source = String::new();
    for index in 0..500 {
        source.push_str(&format!(
            "pub fn op{index}(input: &str) -> String {{\n    String::new()\n}}\n"
        ));
    }
    let symbols = extract(&source);
    assert_eq!(symbols.len(), 500, "500 条无截断");
    let mut names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 500, "500 条无重复");
}

/// 边界：`crate_name` 形参为 `""` / 含 emoji → 不 panic 且符号集不受影响。
#[test]
fn extract_file的crate_name形参不影响符号集() {
    let source = "pub fn f(input: &str) -> String {\n    String::new()\n}\n";
    let baseline = extract_file("crates/x/src/lib.rs", source, "x");
    for crate_name in ["", "emoji🎯crate"] {
        let symbols = extract_file("crates/x/src/lib.rs", source, crate_name);
        assert_eq!(
            symbols.len(),
            baseline.len(),
            "crate_name 不改符号集（{crate_name:?}）"
        );
        assert_eq!(symbols[0].name, baseline[0].name);
        assert_eq!(symbols[0].params.len(), baseline[0].params.len());
    }
}

// ---------------------------------------------------------------------------
// extract_crate：模块树与 pub use 白名单
// ---------------------------------------------------------------------------

/// 正向：入口 `pub mod` 链可读 → 模块文件内的 `pub` 项入表（判据的「代码导出集」面）。
#[test]
fn extract_crate走模块树() {
    let temp = TempDir::new("crate-tree");
    temp.write(
        "src/lib.rs",
        "pub mod scan;\npub fn top() -> String {\n    String::new()\n}\n",
    );
    temp.write(
        "src/scan.rs",
        "pub fn nested(input: &str) -> String {\n    String::new()\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);

    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert!(names.contains(&"top"), "入口的自由函数在案：{names:?}");
    assert!(
        names.contains(&"nested"),
        "模块树递归到的函数在案：{names:?}"
    );
    assert_eq!(
        find(&symbols, "nested").visibility,
        Visibility::External,
        "pub mod 链可达 → external"
    );
}

/// 边界：模块定位失败（`mod ghost;` 无文件）→ 跳过该子树、其余照抽；入口读不到 →
/// 空 `Vec`。
#[test]
fn extract_crate模块定位失败跳过() {
    let temp = TempDir::new("crate-ghost");
    temp.write(
        "src/lib.rs",
        "pub mod ghost;\npub fn top() -> String {\n    String::new()\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(symbols.len(), 1, "ghost 子树跳过：{symbols:?}");
    assert_eq!(symbols[0].name, "top");

    let missing = extract_crate(temp.root(), "src/missing.rs", &[]);
    assert!(missing.is_empty(), "入口读不到 → 空集");
}

/// 边界：crate 根的 `pub use` 白名单把私有模块内的类型与其 `pub` 方法升为 `External`
/// （本仓 `impl LocalArchiCheck` 写私有模块、类型经 `pub use` 出线的真实形态）。
#[test]
fn extract_crate的pub_use白名单升级() {
    let temp = TempDir::new("crate-reexport");
    temp.write("src/lib.rs", "mod inner;\npub use inner::Runner;\n");
    temp.write(
        "src/inner.rs",
        "pub struct Runner;\nimpl Runner {\n    pub fn run(&self) {}\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "Runner").visibility,
        Visibility::External,
        "pub use 出的类型升为 external"
    );
    assert_eq!(
        find(&symbols, "run").visibility,
        Visibility::External,
        "接收类型 external ⇒ 其 pub 方法同为 external"
    );
}

/// 正向（D19）：`<dir>/src/op/mod.rs` 形态（`mod op;` 命中 `mod.rs` 而非 `<名>.rs`）→
/// 子模块符号在案且经 `pub mod` 链判 `External`；入口内联 `pub mod a { pub fn f() {} }`
/// 的 `f` 亦在案（与 `extract_file` 同口径，零重复）。
#[test]
fn extract_crate的modrs形态与内联mod() {
    // `mod.rs` 形态：模块目录内没有 `<名>.rs`，只有 `<名>/mod.rs`
    let temp = TempDir::new("crate-modrs");
    temp.write("src/lib.rs", "pub mod op;\n");
    temp.write(
        "src/op/mod.rs",
        "pub fn run(input: &str) -> String {\n    String::new()\n}\n",
    );
    assert!(
        !temp.root().join("src/op.rs").exists(),
        "厂景须只留 `mod.rs` 形态（否则判据由扁平 `<名>.rs` 满足）"
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "run").visibility,
        Visibility::External,
        "`mod op;` 命中 `src/op/mod.rs` ⇒ 子模块符号在案：{:?}",
        symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );

    // 内联 `pub mod`：入口文件自带模块体（不落子文件）
    let inline = TempDir::new("crate-inline-mod");
    inline.write("src/lib.rs", "pub mod a {\n    pub fn f() {}\n}\n");
    let inner = extract_crate(inline.root(), "src/lib.rs", &[]);
    let found = find(&inner, "f");
    assert_eq!(
        found.visibility,
        Visibility::External,
        "内联 `pub mod` 可达 ⇒ external"
    );
    assert_eq!(found.kind, ApiSymbolKind::Function, "形态为函数");

    // 与 `extract_file` 同口径：同一份源文本按**名字集**比对相等（不另立一套判据）。
    //
    // 单次递归（本实现的实测事实）：`extract_crate` 用 `walk_items(descend_inline=false)`
    // 不双走内联体，内联体的符号由 `walk_modules` 按逻辑模块路径收一趟；`extract_file`
    // 仍 `descend_inline=true`，同样一次——两侧的原始条数都是 1。
    let from_file = extract("pub mod a {\n    pub fn f() {}\n}\n");
    let mut crate_names: Vec<&str> = inner.iter().map(|symbol| symbol.name.as_str()).collect();
    let mut file_names: Vec<&str> = from_file
        .iter()
        .map(|symbol| symbol.name.as_str())
        .collect();
    crate_names.sort_unstable();
    crate_names.dedup();
    file_names.sort_unstable();
    file_names.dedup();
    assert_eq!(
        crate_names, file_names,
        "内联模块的名字集两面同口径（整包抽取与单文件抽取不另立判据）"
    );
    assert_eq!(
        inner.len(),
        1,
        "单次递归：`walk_items(descend_inline=false)` 不双走内联体（`f` 在原始 Vec 中恰一条）"
    );
}

/// 异常：入口路径不存在 / 入口不是 Rust 源（`index.ts`） / `entry` 为空串 / 入口被目录
/// 占位 → 空 `Vec`（不猜测语言；语言分派在 `extract_element` 侧，本函数只处理 Rust 形态）。
#[test]
fn extract_crate的入口缺失与非rust入口() {
    let temp = TempDir::new("crate-bad-entry");
    temp.write(
        "src/lib.rs",
        "pub fn top() -> String {\n    String::new()\n}\n",
    );
    // 非 Rust 入口：TS 源文本在 `syn::parse_file` 阶段即失败（不猜语言）
    temp.write(
        "src/index.ts",
        "export function load(input: string): string {\n    return input;\n}\n",
    );
    fs::create_dir_all(temp.root().join("src/dir_entry.rs")).expect("建目录失败");

    for (label, entry) in [
        ("入口不存在", "src/nope.rs"),
        ("入口为 TS 源", "src/index.ts"),
        ("entry 为空串", ""),
        ("入口被目录占位", "src/dir_entry.rs"),
    ] {
        let symbols = extract_crate(temp.root(), entry, &[]);
        assert!(
            symbols.is_empty(),
            "{label}（entry = {entry:?}）应返回空集，实际：{:?}",
            symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
    }

    // 同一棵树下合法入口仍照常抽取（前四条不污染模块树状态）
    assert_eq!(
        extract_crate(temp.root(), "src/lib.rs", &[]).len(),
        1,
        "合法入口不受影响（零共享状态）"
    );
}

/// 边界（规模）：五层嵌套模块链全链在案；300 个 `pub fn` 分布在 30 个模块零丢失零
/// 重复；`mod` 自引用环（`a` → `b` → `a`）不死循环。
#[test]
fn extract_crate的深度与规模() {
    // 五层嵌套：`src/lib.rs` → m1 → m2 → m3 → m4 → m5（每层都是 `<名>.rs` 形态）
    let deep = TempDir::new("crate-deep-five");
    deep.write("src/lib.rs", "pub mod m1;\n");
    deep.write(
        "src/m1.rs",
        "pub mod m2;\npub fn f1() -> String {\n    String::new()\n}\n",
    );
    deep.write(
        "src/m1/m2.rs",
        "pub mod m3;\npub fn f2() -> String {\n    String::new()\n}\n",
    );
    deep.write(
        "src/m1/m2/m3.rs",
        "pub mod m4;\npub fn f3() -> String {\n    String::new()\n}\n",
    );
    deep.write(
        "src/m1/m2/m3/m4.rs",
        "pub mod m5;\npub fn f4() -> String {\n    String::new()\n}\n",
    );
    deep.write(
        "src/m1/m2/m3/m4/m5.rs",
        "pub fn f5() -> String {\n    String::new()\n}\n",
    );
    let deep_symbols = extract_crate(deep.root(), "src/lib.rs", &[]);
    let deep_names: Vec<&str> = deep_symbols.iter().map(|s| s.name.as_str()).collect();
    for level in 1..=5 {
        assert!(
            deep_names.contains(&format!("f{level}").as_str()),
            "五层链的第 {level} 层符号在案：{deep_names:?}"
        );
    }
    assert_eq!(deep_names.len(), 5, "五层链恰五个符号（零截断）");

    // 30 个模块 × 10 个 `pub fn` = 300 条
    let wide = TempDir::new("crate-wide-300");
    let mut entry = String::new();
    for module in 0..30 {
        entry.push_str(&format!("pub mod m{module};\n"));
        let mut body = String::new();
        for function in 0..10 {
            body.push_str(&format!(
                "pub fn m{module}_f{function}() -> String {{\n    String::new()\n}}\n"
            ));
        }
        wide.write(&format!("src/m{module}.rs"), &body);
    }
    wide.write("src/lib.rs", &entry);
    let wide_symbols = extract_crate(wide.root(), "src/lib.rs", &[]);
    assert_eq!(wide_symbols.len(), 300, "300 个 `pub fn` 零丢失");
    let mut unique: Vec<&str> = wide_symbols.iter().map(|s| s.name.as_str()).collect();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 300, "300 条名字互异（零重复）");

    // 自引用环：`src/a.rs` 声明 `pub mod b;`，`src/a/b.rs` 又声明 `pub mod a;`——模块目录
    // 随层级推进（`src` → `src/a` → `src/a/b` → `src/a/b/a`…），故环必然有界；断言返回
    // 且每层符号各恰一次（无限递归会以栈溢出 / 超时暴露）。
    let cyclic = TempDir::new("crate-cycle");
    cyclic.write("src/lib.rs", "pub mod a;\n");
    cyclic.write(
        "src/a.rs",
        "pub mod b;\npub fn a_op() -> String {\n    String::new()\n}\n",
    );
    cyclic.write(
        "src/a/b.rs",
        "pub mod a;\npub fn b_op() -> String {\n    String::new()\n}\n",
    );
    cyclic.write(
        "src/a/b/a/mod.rs",
        "pub fn deep_op() -> String {\n    String::new()\n}\n",
    );
    let cyclic_symbols = extract_crate(cyclic.root(), "src/lib.rs", &[]);
    let mut cyclic_names: Vec<&str> = cyclic_symbols.iter().map(|s| s.name.as_str()).collect();
    cyclic_names.sort_unstable();
    assert_eq!(
        cyclic_names,
        vec!["a_op", "b_op", "deep_op"],
        "环上每层的符号各恰一次（不死循环、零重复）"
    );
}

/// 边界（同源纪律）：单文件 crate（入口即全部实现、无 `mod` 声明）→ `extract_crate`
/// 与 `extract_file(入口源)` 的符号集**逐字段相等**（整包抽取是同口径的超集形态，
/// MUST NOT 出现两套 `visibility` 判据）。
///
/// 前置按设计 `:373` 的字面：**无 `mod`**（内联 `mod` 体的双递归是另一件事，见
/// `extract_crate的modrs形态与内联mod` 的已知近似钉点）。
#[test]
fn extract_crate与extract_file逐字段同源() {
    // 覆盖四种形态 + 三种可见性分支的对照源：类型 / trait / enum / 自由函数 /
    // inherent 方法 / `pub(crate)` / 私有（不入表）。
    //
    // 注：`#[cfg(test)]` **挂在 `mod` 上**才产生 `TestOnly`（子树降级），顶层
    // `#[cfg(test)] pub fn` 在两侧同为 `External`——本用例因此以 `mod` 之外的分支
    // 覆盖可见性对照，`TestOnly` 面由 `extract_file的cfg_test树为testonly` 承载。
    let source = concat!(
        "pub struct S;\n",
        "impl S {\n    pub fn m(&self) {}\n}\n",
        "pub trait Tr {}\n",
        "pub enum E {\n    A,\n}\n",
        "pub fn free(input: &str) -> String {\n    String::new()\n}\n",
        "pub(crate) fn c_only() {}\n",
        "fn private() {}\n",
    );
    let temp = TempDir::new("crate-single-file");
    temp.write("src/lib.rs", source);

    let from_crate = extract_crate(temp.root(), "src/lib.rs", &[]);
    let from_file = extract_file("src/lib.rs", source, "x");
    assert_eq!(
        from_crate,
        from_file,
        "单文件 crate（无 `mod`）的符号集逐字段相等（name / owner / kind / params / \
         returns / is_async / line / visibility 全字段）：\n crate={:?}\n file={:?}",
        from_crate
            .iter()
            .map(|s| (&s.name, &s.owner, s.visibility, s.line))
            .collect::<Vec<_>>(),
        from_file
            .iter()
            .map(|s| (&s.name, &s.owner, s.visibility, s.line))
            .collect::<Vec<_>>()
    );

    // 两向对照：六条入表符号两面皆在，归一签名逐字相等（同一 `normalize_signature` 口径）
    for name in ["S", "m", "Tr", "E", "free", "c_only"] {
        assert_eq!(
            normalize_signature(find(&from_crate, name)),
            normalize_signature(find(&from_file, name)),
            "`{name}` 的归一签名两面同源"
        );
    }
    // 可见性判据两侧同值：`External` / `CrateOnly` 各在案，私有项两面皆缺席
    for symbols in [&from_crate, &from_file] {
        assert_eq!(find(symbols, "c_only").visibility, Visibility::CrateOnly);
        assert_eq!(find(symbols, "S").visibility, Visibility::External);
        assert!(
            !symbols.iter().any(|symbol| symbol.name == "private"),
            "私有项不入表（两面同口径）：{:?}",
            symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
        assert!(
            symbols
                .iter()
                .all(|symbol| symbol.visibility != Visibility::Unused),
            "取数器不产 `Unused`（降级只在调用方按引用事实做）"
        );
    }
}

// ---------------------------------------------------------------------------
// 源码自证：走 AST 不截行、visibility 值域按语言分列（AC-20 ② / ④）
// ---------------------------------------------------------------------------

/// 边界（AC-20 ②）：Rust 侧走 `syn` AST 而非按行截取——`rust.rs` 内
/// `syn::parse_file` 恰 **4 处**（`extract_file` / `extract_crate` / 内层模块解析 /
/// 边界文件解析），`regex` / `Regex` **零命中**（正则抽签名正是「截半」缺陷的复发路径）。
#[test]
fn rust侧走ast不截行且零正则() {
    let source = include_str!("rust.rs");
    assert_eq!(
        source.matches("syn::parse_file").count(),
        4,
        "`syn::parse_file` 恰四处（单文件 / 整包 / 内层模块 / 边界文件解析）"
    );
    for forbidden in ["regex", "Regex"] {
        assert!(
            !source.contains(forbidden),
            "`rust.rs` MUST NOT 出现 `{forbidden}`（正则抽签名即「截半」缺陷）"
        );
    }
    // 行为面：多行签名的参数全取（按行截取只得 0 个）——判据与本文件
    // `extract_file多行签名ast归一` 同源，此处只作源码面的机械锚
    let source_text = "pub fn f(\n    a: &str,\n    b: Vec<u8>,\n) -> Result<String, String> {\n    Ok(String::new())\n}\n";
    assert_eq!(
        extract(source_text)[0].params.len(),
        2,
        "多行签名全取（与「按行截取得 0」互斥）"
    );
}

/// 边界（AC-20 ④，Rust 侧）：`visibility` 的三值产出点合计**恰 20 处**
/// （`External` 6 / `CrateOnly` 5 / `TestOnly` 9；`pub` 判据、trait impl 判据、继承链
/// 展开与别名物化各一组）；`Visibility::Unused` 在 `rust.rs` **零命中**（`unused` 由调用方按引用
/// 事实降级，不造第二套死代码扫描）；`TestOnly` 由 `#[cfg(test)]` 子树语法判定而非
/// 文件名（零 `.test.` 字面量）。
#[test]
fn rust侧visibility值域三值且零unused() {
    let source = include_str!("rust.rs");
    let external = source.matches("Visibility::External").count();
    let crate_only = source.matches("Visibility::CrateOnly").count();
    let test_only = source.matches("Visibility::TestOnly").count();
    assert_eq!(
        external + crate_only + test_only,
        20,
        "三值产出点合计恰 20 处（External {external} / CrateOnly {crate_only} / TestOnly {test_only}）"
    );
    assert!(
        external > 0 && crate_only > 0 && test_only > 0,
        "三值各有产出点"
    );
    assert_eq!(
        source.matches("Visibility::Unused").count(),
        0,
        "`rust.rs` 零 `Unused` 产出点（降级只在调用方按引用事实做）"
    );
    assert!(
        !source.contains(".test."),
        "`TestOnly` 由 `#[cfg(test)]` 子树判定，MUST NOT 用文件名族作 proxy"
    );

    // 行为面：`Unused` 不出现在任何产出集中（与上面源码面互证）
    let symbols = extract(
        "pub struct S;\npub(crate) fn c_only() {}\nmod inner {\n    pub fn hidden() {}\n}\n\
         #[cfg(test)]\nmod tests {\n    pub fn helper() {}\n}\n",
    );
    assert!(
        symbols
            .iter()
            .all(|symbol| symbol.visibility != Visibility::Unused),
        "取数器不产 `Unused`：{:?}",
        symbols
            .iter()
            .map(|symbol| (symbol.name.as_str(), symbol.visibility))
            .collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------------
// 取数面结构前提：`#[path]` 定位与通配升格（D44 / AC-22 ③④）
// ---------------------------------------------------------------------------

/// 试点形态的入口路径（三层深度：`../../` 恰好回到元素根同级）。
const CRATE_ENTRY: &str = "crates/infra/archi/src/lib.rs";

/// 元素根（`<root>`）。
const ELEMENT_ROOT: &str = "crates/infra/archi";

/// 正向（AC-22 ③ / D44 缺口①）：`#[path = "../../archi.i.rs"] mod api_gen;` 让生成物
/// 进符号集（此前整份 `.i.rs` 不可达）；`#[path]` 值相对**当前模块目录**解析（上层
/// 形态 `../x.rs` 命中元素根下的文件）；无属性时同一文件不在候选集内。
#[test]
fn extract_crate认path属性模块() {
    // ① crate 根同级生成物（真实形态：`crates/infra/archi.i.rs`）
    let temp = TempDir::new("crate-path-attr");
    temp.write(
        CRATE_ENTRY,
        "#[path = \"../../archi.i.rs\"]\nmod api_gen;\npub use api_gen::*;\n",
    );
    temp.write(
        "crates/infra/archi.i.rs",
        "pub struct LocalArchiCheck;\npub fn file_stem(input: &str) -> String {\n    String::new()\n}\n",
    );
    let symbols = extract_crate(temp.root(), CRATE_ENTRY, &[]);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert!(
        names.contains(&"LocalArchiCheck"),
        "`#[path]` 指向的生成物进符号集：{names:?}"
    );
    assert!(
        names.contains(&"file_stem"),
        "生成物内的 op 同样在案：{names:?}"
    );

    // ② 上一层形态：`src/lib.rs` 里 `#[path = "../x.rs"]` → 元素根下的 `x.rs`
    let upper = TempDir::new("crate-path-upper");
    upper.write(CRATE_ENTRY, "#[path = \"../x.rs\"]\nmod upper;\n");
    upper.write(&format!("{ELEMENT_ROOT}/x.rs"), "pub struct Upper;\n");
    let upper_symbols = extract_crate(upper.root(), CRATE_ENTRY, &[]);
    assert!(
        upper_symbols.iter().any(|symbol| symbol.name == "Upper"),
        "`#[path]` 值相对当前模块目录解析（上一层命中）：{:?}",
        upper_symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );

    // ③ 对照：同一份文件存在但入口**无** `#[path]` 属性 → 逐分支零命中
    let control = TempDir::new("crate-path-control");
    control.write(
        CRATE_ENTRY,
        "pub fn top() -> String {\n    String::new()\n}\n",
    );
    control.write("crates/infra/archi.i.rs", "pub struct LocalArchiCheck;\n");
    let control_symbols = extract_crate(control.root(), CRATE_ENTRY, &[]);
    assert!(
        !control_symbols
            .iter()
            .any(|symbol| symbol.name == "LocalArchiCheck"),
        "无 `#[path]` 属性时该文件不在候选集内（`<dir>.i.rs` 不在 `<dir>/src/` 下）：{:?}",
        control_symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert_eq!(control_symbols.len(), 1, "只有入口自身的符号");
}

/// 异常（D44 边界）：`#[path]` 定位失败即跳过该子树、零伪造符号、零 panic；
/// 空串与绝对路径同形跳过（越出观察根一律不命中）。
#[test]
fn extract_crate的path定位失败即跳过() {
    let temp = TempDir::new("crate-path-missing");
    temp.write(
        CRATE_ENTRY,
        "#[path = \"../../nope.rs\"]\nmod missing;\n\
         #[path = \"\"]\nmod empty;\n\
         #[path = \"/abs/x.rs\"]\nmod outside;\n\
         pub fn top() -> String {\n    String::new()\n}\n",
    );
    let symbols = extract_crate(temp.root(), CRATE_ENTRY, &[]);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["top"],
        "三形态定位失败均跳过、零伪造符号：{names:?}"
    );
}

/// 正向（AC-22 ④ / D44 缺口②）：`pub use api_gen::*;` 的通配前缀参与升格——生成物
/// 内的类型与 op 均 `External`；对照：未被通配覆盖的子模块内 `pub fn` 仍 `CrateOnly`。
#[test]
fn extract_crate的pub_use通配升格() {
    let temp = TempDir::new("crate-glob-upgrade");
    temp.write(
        CRATE_ENTRY,
        "#[path = \"../../archi.i.rs\"]\nmod api_gen;\npub use api_gen::*;\nmod private_mod;\n",
    );
    temp.write(
        "crates/infra/archi.i.rs",
        "pub struct LocalArchiCheck;\npub fn file_stem(input: &str) -> String {\n    String::new()\n}\n",
    );
    temp.write(
        &format!("{ELEMENT_ROOT}/src/private_mod.rs"),
        "pub fn helper() {}\n",
    );
    let symbols = extract_crate(temp.root(), CRATE_ENTRY, &[]);
    assert_eq!(
        find(&symbols, "LocalArchiCheck").visibility,
        Visibility::External,
        "通配升格：生成物内的类型 → External"
    );
    assert_eq!(
        find(&symbols, "file_stem").visibility,
        Visibility::External,
        "通配升格：生成物内的 op → External"
    );
    assert_eq!(
        find(&symbols, "helper").visibility,
        Visibility::CrateOnly,
        "未被通配覆盖的私有子模块内 `pub fn` 仍 CrateOnly（前缀不互相污染）"
    );

    // 计数对拍：升格不增删符号（三处声明各一条）
    assert_eq!(symbols.len(), 3, "升格只改 visibility 不增删：{symbols:?}");
}

/// 边界（D44）：具名 `pub use inner::S;` 的精确语义零变化（只有 `S` 升格）；两个通配
/// 前缀并存时各自子树互不覆盖；`pub use x::*;` 而 `x` 模块不存在 → 零符号、零 panic。
#[test]
fn pub_use通配升格只对通配前缀生效() {
    // ① 具名导出：只有 `S` 升格，`T` 与函数保持 CrateOnly
    let named = TempDir::new("crate-named-reexport");
    named.write(CRATE_ENTRY, "mod inner;\npub use inner::S;\n");
    named.write(
        &format!("{ELEMENT_ROOT}/src/inner.rs"),
        "pub struct S;\npub struct T;\npub fn f() {}\n",
    );
    let symbols = extract_crate(named.root(), CRATE_ENTRY, &[]);
    assert_eq!(
        find(&symbols, "S").visibility,
        Visibility::External,
        "具名 `pub use` 精确升级 `S`"
    );
    assert_eq!(
        find(&symbols, "T").visibility,
        Visibility::CrateOnly,
        "具名导出不影响同模块的其它名字"
    );
    assert_eq!(
        find(&symbols, "f").visibility,
        Visibility::CrateOnly,
        "具名导出不影响同模块的函数"
    );

    // ② 两个通配前缀并存：各自子树的名字各被自己的前缀升格
    let two = TempDir::new("crate-two-wildcards");
    two.write(
        CRATE_ENTRY,
        "mod a;\nmod b;\npub use a::*;\npub use b::*;\n",
    );
    two.write(&format!("{ELEMENT_ROOT}/src/a.rs"), "pub struct AType;\n");
    two.write(&format!("{ELEMENT_ROOT}/src/b.rs"), "pub struct BType;\n");
    let two_symbols = extract_crate(two.root(), CRATE_ENTRY, &[]);
    for name in ["AType", "BType"] {
        assert_eq!(
            find(&two_symbols, name).visibility,
            Visibility::External,
            "`{name}` 被自己的通配前缀升格"
        );
    }
    assert_eq!(two_symbols.len(), 2, "两子树各一条符号");

    // ③ 通配指向不存在的模块：不产符号、不 panic
    let ghost = TempDir::new("crate-wildcard-ghost");
    ghost.write(
        CRATE_ENTRY,
        "pub use ghost::*;\npub fn top() -> String {\n    String::new()\n}\n",
    );
    let ghost_symbols = extract_crate(ghost.root(), CRATE_ENTRY, &[]);
    assert_eq!(
        ghost_symbols.len(),
        1,
        "不存在的通配前缀零伪造符号：{:?}",
        ghost_symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
}

/// 边界（AC-22 基线判据 / D44）：补两处取数面后试点自身的 `$defs` 类型与 op 均进
/// 符号集且为 `External`（`apiMissing` 因此保持 13 而非 14）；源码自证：`#[path]`
/// 属性读取一处、`UseTree::Glob` 分支一处且分支内有记录动作。
#[test]
fn extract_crate补两处取数面后基线不漂移() {
    let temp = TempDir::new("crate-baseline");
    temp.write(
        CRATE_ENTRY,
        "#[path = \"../../archi.i.rs\"]\nmod api_gen;\npub use api_gen::*;\n",
    );
    temp.write(
        "crates/infra/archi.i.rs",
        "pub struct LocalArchiCheck;\n\
         impl LocalArchiCheck {\n    pub fn file_stem(input: &str) -> String {\n        String::new()\n    }\n}\n",
    );
    let symbols = extract_crate(temp.root(), CRATE_ENTRY, &[]);
    for name in ["LocalArchiCheck", "file_stem"] {
        assert_eq!(
            find(&symbols, name).visibility,
            Visibility::External,
            "试点元素的两处缺口名字均 External（缺口不出现 ⇒ 基线不漂移）"
        );
    }

    // 源码自证：两处结构前提各有唯一落点
    let source = include_str!("rust.rs");
    assert!(
        source.contains("Meta::NameValue") && source.contains("Lit::Str"),
        "`#[path]` 属性值经 `Meta::NameValue` 的 `Lit::Str` 读取"
    );
    assert!(
        source.contains("fn path_attribute"),
        "`#[path]` 读取单点（`path_attribute`）在案"
    );
    let glob_start = source
        .find("syn::UseTree::Glob")
        .expect("`UseTree::Glob` 分支在案");
    let glob_branch = &source[glob_start..glob_start + 400.min(source.len() - glob_start)];
    assert!(
        glob_branch.contains("wildcards.push"),
        "glob 分支内有记录动作（不再直接丢弃）：{glob_branch}"
    );
}

// ---------------------------------------------------------------------------
// D43：位置词汇与逻辑类型词汇同源（Rust 取数器侧）
// ---------------------------------------------------------------------------

/// 边界（AC-21 / D43）：本文件内零本地位置表与零本地短形拼装——`Position` 只 `use`
/// 不自建（本文件不参与位置分派）；`ApiType` 的映射产出的变体全落在
/// `extract::` 的十一值词表内，与 `schema_type` 同一逻辑词汇。
#[test]
fn rust侧零本地位置表且类型词汇同源() {
    let source = include_str!("rust.rs");
    assert!(
        !source.contains("enum Position"),
        "`extract/rust.rs` 零本地位置表（D43：唯一落点在 `extract/mod.rs`）"
    );
    assert!(
        !source.contains("optional<") && !source.contains("list<"),
        "本文件零短形拼装（短形唯一写出点是 `extract/mod.rs` 的私有 `render`）"
    );

    // 行为面：四类 Rust 类型归一后落到 `schema_type` 的同一批逻辑变体
    let source_text =
        "pub fn f(a: &str, b: i64, c: bool, d: Vec<u8>) -> Option<String> {\n    None\n}\n";
    let symbols = extract(source_text);
    let symbol = find(&symbols, "f");
    let expected = [
        ApiType::Str,
        ApiType::Int,
        ApiType::Bool,
        ApiType::List(Box::new(ApiType::Int)),
    ];
    let produced: Vec<ApiType> = symbol.params.iter().map(|p| p.ty.clone()).collect();
    assert_eq!(
        produced, expected,
        "四类 Rust 形态映射到同一逻辑词汇（Str / Int / Bool / List）"
    );
    assert_eq!(
        symbol.returns,
        ApiType::Optional(Box::new(ApiType::OwnedString)),
        "`Option<String>` → Optional(OwnedString)（与 `schema_type` 的 nullable 落点同形）"
    );

    // 两侧短形经公开入口比对（同一词汇 ⇒ 同一串）
    assert_eq!(
        normalize_signature(symbol),
        "fn(str, int, bool, list<int>) -> optional<String>",
        "归一签名即短形词汇的对外观测面"
    );
}

// ---------------------------------------------------------------------------
// `#[path]` 读盘面的限根三步（D49 / AC-26）
// ---------------------------------------------------------------------------

/// 正向（**D49 / AC-26 ①**）：反斜杠形态**在折叠之前**归一反斜杠——五个 `..` 分隔的
/// 反斜杠路径本应被当作单段名、`Path::join` 的纯拼接把 `..` 带到运行期解析（Windows 上
/// 逐级上溯到观察根之外）；归一后 `stack.pop()?` 在栈空即拒 ⇒ 该 `mod` 子树**零符号**，
/// 且**仓外哨兵文件未被读取**（用哨兵内容断言「未读」）。
#[test]
fn path读盘面反斜杠越根不命中() {
    // 哨兵：在观察根**之外**的平级目录里放唯一内容
    let outside = TempDir::new("crate-path-backslash-outside");
    let sentinel = "SENTINEL_CONTENT_MUST_NOT_BE_READ";
    outside.write("outside/x.rs", &format!("pub struct {sentinel};\n"));

    let temp = TempDir::new("crate-path-backslash");
    temp.write(
        CRATE_ENTRY,
        r#"#[path = "..\\..\\..\\..\\..\\outside\\x.rs"]
mod escaped;
pub fn top() -> String {
    String::new()
}
"#,
    );
    let symbols = extract_crate(temp.root(), CRATE_ENTRY, &[]);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["top"],
        "反斜杠越根形态不命中该子树（归一架在折叠之前）：{names:?}"
    );

    // 否定断言：哨兵内容不出现在任何符号名里（未读即为真）
    assert!(
        !names.iter().any(|name| name.contains(sentinel)),
        "仓外哨兵文件未被读取（符号集零命中）：{names:?}"
    );

    // 对照：同一形态用前向 `/` 且深度足够时同样不命中（前向形态的上界由 `stack` 初值自限）
    let forward = TempDir::new("crate-path-forward");
    forward.write(
        CRATE_ENTRY,
        "#[path = \"../../../../../../outside/x.rs\"]\nmod escaped;\n\
         pub fn top() -> String {\n    String::new()\n}\n",
    );
    let forward_symbols = extract_crate(forward.root(), CRATE_ENTRY, &[]);
    let forward_names: Vec<&str> = forward_symbols
        .iter()
        .map(|symbol| symbol.name.as_str())
        .collect();
    assert!(
        !forward_names.iter().any(|name| name.contains(sentinel)),
        "仓外哨兵文件未被读取（前向 `/` 形态）：{forward_names:?}"
    );
}

/// 边界（**D49 / AC-26 ②**）：前向 `/` 形态零回归——试点真实形态
/// `#[path = "../../archi.i.rs"]` 仍命中元素根同级的生成物；`../x.rs` 与 `./x.rs` 两形态
/// 指向同一文件时符号集逐字段相等（归一不改变既有语义）。
#[test]
fn path读盘面前向形态零回归() {
    let temp = TempDir::new("crate-path-forward-regression");
    temp.write(
        CRATE_ENTRY,
        "#[path = \"../../archi.i.rs\"]\nmod api_gen;\n",
    );
    temp.write(
        "crates/infra/archi.i.rs",
        "pub struct LocalArchiCheck;\npub fn file_stem(input: &str) -> String {\n    String::new()\n}\n",
    );
    let pilot = extract_crate(temp.root(), CRATE_ENTRY, &[]);
    let pilot_names: Vec<&str> = pilot.iter().map(|symbol| symbol.name.as_str()).collect();
    assert!(
        pilot_names.contains(&"LocalArchiCheck") && pilot_names.contains(&"file_stem"),
        "试点真实形态零回归：{pilot_names:?}"
    );

    // 两形态指向同一文件（`../x.rs` 与 `./x.rs`）→ 符号集逐字段相等
    let upper = TempDir::new("crate-path-dotdot");
    upper.write(CRATE_ENTRY, "#[path = \"../x.rs\"]\nmod same;\n");
    upper.write(&format!("{ELEMENT_ROOT}/x.rs"), "pub struct Same;\n");
    let by_dotdot = extract_crate(upper.root(), CRATE_ENTRY, &[]);

    let current = TempDir::new("crate-path-dot");
    current.write(
        "crates/infra/archi/src/lib.rs",
        "#[path = \"./x.rs\"]\nmod same;\n",
    );
    current.write("crates/infra/archi/src/x.rs", "pub struct Same;\n");
    let by_dot = extract_crate(current.root(), "crates/infra/archi/src/lib.rs", &[]);

    assert_eq!(
        by_dotdot.len(),
        1,
        "`../x.rs` 命中一条：{:?}",
        by_dotdot.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert_eq!(
        by_dot.len(),
        1,
        "`./x.rs` 命中一条：{:?}",
        by_dot.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert_eq!(by_dotdot[0].name, by_dot[0].name, "两形态指向同名符号");
    assert_eq!(
        by_dotdot[0].kind, by_dot[0].kind,
        "两形态指向同形态符号（归一零语义变化）"
    );
}

/// 边界（**D49 / AC-26 ③**）：未知 / 退化形态零 panic、零 `ApiError`——`#[path = ""]` /
/// `"."` / `"../"` / `"a//b.rs"`（空段）/ `#[path]` 无值五种形态各走「不命中该子树」通路
/// （与「模块定位失败即跳过」同口径）；源码自证 `extract/rust.rs` 内零 `ApiError::`。
#[test]
fn path读盘面未知形态零panic() {
    let temp = TempDir::new("crate-path-degenerate");
    temp.write(
        CRATE_ENTRY,
        "#[path = \"\"]\nmod empty;\n\
         #[path = \".\"]\nmod dot;\n\
         #[path = \"../\"]\nmod parent;\n\
         #[path = \"a//b.rs\"]\nmod blank_segment;\n\
         #[path]\nmod no_value;\n\
         pub fn top() -> String {\n    String::new()\n}\n",
    );
    let symbols = extract_crate(temp.root(), CRATE_ENTRY, &[]);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["top"],
        "五形态各走不命中通路（零伪造符号、零 panic）：{names:?}"
    );

    // 源码自证：零新错误面（越根走「不命中」而非 `Err`）
    let source = include_str!("rust.rs");
    assert_eq!(
        source.matches("ApiError::").count(),
        0,
        "`extract/rust.rs` 内零 `ApiError::`（越根不扩错误面，D49）"
    );
}

/// 边界（**D49** 源码自证）：限根三步的结构前提——`locate_declared_module` 体内同时出现
/// `replace(` 与 `"/"`（归一**在**折叠之前：人工核对 `replace` 出现在 `split('/')` 之前）、
/// `starts_with(root)` 复核在 `read_to_string` **之前**（`join` 后复核是第三步）。
#[test]
fn path限根三步的机械判据() {
    let source = include_str!("rust.rs");

    // 定位函数体
    let start = source
        .find("fn locate_declared_module(")
        .expect("`locate_declared_module` 在案");
    let body = &source[start..];
    let end = body
        .find("\n}\n")
        .map(|offset| offset + 2)
        .unwrap_or(body.len());
    let body = &body[..end];

    // ① 反斜杠归一并出现在分段折叠之前（锚代码行，避开 doc 注释里的同串）
    let normalize_at = body
        .find("let unified = value.replace(")
        .expect("归一步在案");
    let split_at = body
        .find("for segment in unified.split('/')")
        .expect("分段折叠在案");
    assert!(
        normalize_at < split_at,
        "反斜杠归一 MUST 在分段折叠之前（否则多段 `..` 整串被当单段名）"
    );

    // ② `starts_with(root)` 复核在案（第三步）
    assert!(
        body.contains("starts_with(root)"),
        "`join` 后复核目标仍在观察根之下（第三步）"
    );

    // ③ 调用序：`walk_modules` 体内先定位（三步限根）后读盘——定位在 `read_to_string`
    // 之前发生（越根即不命中，故仓外文件绝无读盘机会）
    let walk_start = source
        .find("fn walk_modules(")
        .expect("`walk_modules` 在案");
    let walk_body = &source[walk_start..];
    let walk_end = walk_body
        .find("\nfn ")
        .map(|offset| offset + 1)
        .unwrap_or(walk_body.len());
    let walk_body = &walk_body[..walk_end];
    let located_at = walk_body
        .find("locate_declared_module(")
        .expect("定位调用在 `walk_modules` 体内");
    let read_at = walk_body
        .find("fs::read_to_string(")
        .expect("读盘在 `walk_modules` 体内");
    assert!(
        located_at < read_at,
        "定位（含三步限根）MUST 在 `read_to_string` 之前（越根即不命中，仓外零读盘）"
    );

    // ④ 分段折叠的弹栈短路：`pop()?` 在栈空即返回
    assert!(
        body.contains("stack.pop()?"),
        "分段折叠的 `..` 用 `pop()?`（栈空即拒，不无限上溯）"
    );
}

// ---------------------------------------------------------------------------
// ApiSymbol.file：定义所在模块文件（repo 相对 POSIX，MUST NOT 是入口串冒充）
// ---------------------------------------------------------------------------

/// 正向（AC-5）：`extract_file` 的 `file` 形参是符号事实的**唯一来源**——入参逐字落
/// `ApiSymbol.file`（`crate_name` 仍只作诊断留痕）。
#[test]
fn extract_file的file落值() {
    let symbols = extract_file(
        "crates/x/src/op.rs",
        "pub fn run() {}\npub struct Handle;\n",
        "x",
    );
    assert_eq!(symbols.len(), 2, "两类声明各一：{symbols:?}");
    for symbol in &symbols {
        assert_eq!(
            symbol.file, "crates/x/src/op.rs",
            "`file` 取形参逐字（{}）",
            symbol.name
        );
    }
    // `crate_name` 不影响符号集（既有语义零变化）
    let renamed = extract_file(
        "crates/x/src/op.rs",
        "pub fn run() {}\npub struct Handle;\n",
        "另一个 crate",
    );
    assert_eq!(symbols, renamed, "`crate_name` 不改符号集（含 file）");
}

/// 正向（AC-5）：入口自身内的 `pub fn` / `pub struct` ⇒ `file == entry` 全串。
#[test]
fn extract_crate入口声明file为入口() {
    let temp = TempDir::new("file-entry-declarations");
    temp.write(
        "src/lib.rs",
        "pub fn top() -> String {\n    String::new()\n}\npub struct Handle;\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(symbols.len(), 2, "两条声明：{symbols:?}");
    for symbol in &symbols {
        assert_eq!(symbol.file, "src/lib.rs", "入口内声明的 `file` = 入口串");
    }
}

/// 正向（AC-5）：入口 `mod op;`、`op.rs` 内 `pub fn run` ⇒ `run.file` = 子模块文件
/// （MUST NOT 是入口串——`pub fn` 写在 `src/op.rs`、注记却写 `src/lib.rs` 就是注记
/// 说谎）。
#[test]
fn extract_crate子模块file指子模块文件() {
    let temp = TempDir::new("file-submodule");
    temp.write("src/lib.rs", "pub mod op;\n");
    temp.write(
        "src/op.rs",
        "pub fn run(input: &str) -> String {\n    String::new()\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let run = find(&symbols, "run");
    assert_eq!(run.file, "src/op.rs", "子模块符号的 `file` = 子模块文件");
    assert_ne!(run.file, "src/lib.rs", "MUST NOT 回落成入口串");
}

/// 正向（AC-5）：`mod op;` 命中 `src/op/mod.rs` ⇒ 该子模块符号 `file` = `mod.rs` 的
/// 定位路径（与 `<名>.rs` 形态走同一「当前模块文件」形参）。
#[test]
fn extract_crate的modrs形态file() {
    let temp = TempDir::new("file-mod-rs");
    temp.write("src/lib.rs", "pub mod op;\n");
    temp.write(
        "src/op/mod.rs",
        "pub fn run(input: &str) -> String {\n    String::new()\n}\n",
    );
    assert!(
        !temp.root().join("src/op.rs").exists(),
        "夹具须只留 `mod.rs` 形态"
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "run").file,
        "src/op/mod.rs",
        "`mod.rs` 形态同样落定位文件"
    );
}

/// 正向（AC-5，逐值迭代 2 行）：`#[path]` 模块两形态（同级 `gen/api.rs` 与三层
/// `../../archi.i.rs`）⇒ 符号 `file` = **定位到的文件路径**，两形态逐字段相等。
#[test]
fn extract_crate的path模块file() {
    let sibling = TempDir::new("file-path-attr");
    sibling.write("src/lib.rs", "#[path = \"gen/api.rs\"]\npub mod api_gen;\n");
    sibling.write("src/gen/api.rs", "pub fn gen_op() {}\n");
    let from_sibling = extract_crate(sibling.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&from_sibling, "gen_op").file,
        "src/gen/api.rs",
        "`#[path]` 指向的文件即 `file`"
    );

    let upward = TempDir::new("file-path-upward");
    upward.write(
        "src/api/mod.rs",
        "#[path = \"../../archi.i.rs\"]\npub mod api_gen;\n",
    );
    upward.write("archi.i.rs", "pub fn gen_op() {}\n");
    let from_upward = extract_crate(upward.root(), "src/api/mod.rs", &[]);
    assert_eq!(
        find(&from_upward, "gen_op").file,
        "archi.i.rs",
        "三层 `../` 折叠后的定位路径即 `file`"
    );

    assert_eq!(
        from_sibling
            .iter()
            .map(|symbol| (&symbol.name, &symbol.kind, symbol.visibility))
            .collect::<Vec<_>>(),
        from_upward
            .iter()
            .map(|symbol| (&symbol.name, &symbol.kind, symbol.visibility))
            .collect::<Vec<_>>(),
        "两形态的符号面（名字 / kind / visibility）逐字段相等，`file` 各指自己的定位文件"
    );
}

/// 正向（AC-5）：入口内联 `pub mod a { pub fn f() {} }` ⇒ `f.file == entry`（内联
/// `mod` 与父同文件，MUST NOT 写成 `a` 之类的模块名）。
#[test]
fn extract_crate内联mod的file为父文件() {
    let temp = TempDir::new("file-inline-mod");
    temp.write("src/lib.rs", "pub mod a {\n    pub fn f() {}\n}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let found = find(&symbols, "f");
    assert_eq!(found.file, "src/lib.rs", "内联 `mod` 与父同文件");
    assert_ne!(found.file, "a", "MUST NOT 是模块名");
}

/// 正向（AC-5 形态规范，表驱动：全部夹具复用）：产出符号的 `file` 非空、`/` 分隔、
/// 零 `\`、零前导 `/` 与 `./`、零 `../`（repo 相对 POSIX）。
#[test]
fn file形态规范为repo相对posix() {
    let temp = TempDir::new("file-shape");
    temp.write("crates/x/src/lib.rs", "pub mod op;\npub fn top() {}\n");
    temp.write("crates/x/src/op.rs", "pub mod deep;\npub fn run() {}\n");
    temp.write("crates/x/src/op/deep.rs", "pub fn leaf() {}\n");

    let symbols = extract_crate(temp.root(), "crates/x/src/lib.rs", &[]);
    assert_eq!(symbols.len(), 3, "三层各一条：{symbols:?}");
    for symbol in &symbols {
        let file = &symbol.file;
        assert!(!file.is_empty(), "`file` 非空（{}）", symbol.name);
        assert!(
            !file.contains('\\'),
            "`file` 零反斜杠（{}）：{file}",
            symbol.name
        );
        assert!(!file.starts_with('/'), "`file` 零前导 `/`：{file}");
        assert!(!file.starts_with("./"), "`file` 零前导 `./`：{file}");
        assert!(!file.contains("../"), "`file` 零 `../`：{file}");
    }
    let files: Vec<&str> = symbols.iter().map(|symbol| symbol.file.as_str()).collect();
    assert_eq!(
        files,
        vec![
            "crates/x/src/lib.rs",
            "crates/x/src/op.rs",
            "crates/x/src/op/deep.rs"
        ],
        "三层各指自身文件、按遍历序"
    );
}

/// 边界（AC-5）：五层嵌套模块链 ⇒ 每符号 `file` 指向其自身所在文件（不串到上层入口）。
#[test]
fn extract_crate深度的file不串层() {
    let temp = TempDir::new("file-deep-five");
    temp.write("src/lib.rs", "pub mod m1;\n");
    temp.write("src/m1.rs", "pub mod m2;\npub fn f1() {}\n");
    temp.write("src/m1/m2.rs", "pub mod m3;\npub fn f2() {}\n");
    temp.write("src/m1/m2/m3.rs", "pub mod m4;\npub fn f3() {}\n");
    temp.write("src/m1/m2/m3/m4.rs", "pub mod m5;\npub fn f4() {}\n");
    temp.write("src/m1/m2/m3/m4/m5.rs", "pub fn f5() {}\n");

    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    for (name, file) in [
        ("f1", "src/m1.rs"),
        ("f2", "src/m1/m2.rs"),
        ("f3", "src/m1/m2/m3.rs"),
        ("f4", "src/m1/m2/m3/m4.rs"),
        ("f5", "src/m1/m2/m3/m4/m5.rs"),
    ] {
        assert_eq!(
            find(&symbols, name).file,
            file,
            "`{name}` 的 `file` 指自身所在文件"
        );
    }
}

/// 边界（AC-5 规模）：300 个 `pub fn` 分布在 30 个模块 ⇒ `file` 取值集合恰 30 个互异
/// 路径，符号数 300 零丢失零重复。
#[test]
fn extract_crate规模的file集合() {
    let temp = TempDir::new("file-scale");
    let mut entry = String::new();
    for module in 0..30 {
        entry.push_str(&format!("pub mod m{module};\n"));
        let mut body = String::new();
        for index in 0..10 {
            body.push_str(&format!("pub fn f{module}_{index}() {{}}\n"));
        }
        temp.write(&format!("src/m{module}.rs"), &body);
    }
    temp.write("src/lib.rs", &entry);

    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(symbols.len(), 300, "300 个 `pub fn` 零丢失零重复");
    let mut files: Vec<&str> = symbols.iter().map(|symbol| symbol.file.as_str()).collect();
    files.sort_unstable();
    files.dedup();
    assert_eq!(
        files.len(),
        30,
        "`file` 取值集合恰 30 个互异路径：{files:?}"
    );
}

/// 边界（AC-6 同源）：单文件 crate（入口即全部实现、无 `mod`）⇒ `extract_crate` 与
/// `extract_file(入口源)` 逐字段相等（`file` 一并相等，均非空且等于入口串）。
#[test]
fn extract_crate与extract_file的file同源() {
    let source = "pub struct S;\npub fn free(input: &str) -> String {\n    String::new()\n}\n";
    let temp = TempDir::new("file-same-source");
    temp.write("src/lib.rs", source);

    let from_crate = extract_crate(temp.root(), "src/lib.rs", &[]);
    let from_file = extract_file("src/lib.rs", source, "x");
    assert_eq!(from_crate, from_file, "逐字段相等（含 file）");
    for symbol in &from_crate {
        assert_eq!(symbol.file, "src/lib.rs", "两面的 `file` 同值且非空");
    }
}

/// 边界（design「私有签名变化」段）：`walk_items` / `push_type` / `function_symbol`
/// 的 `file` 形参不外露（零 `pub` 升格），`ApiSymbol.file` 赋值点与符号构造点一致
/// （`push_type` / `function_symbol` 两处）——另 1 处是模块表条目的 `ModuleEntry.file`
/// （登记该模块的定义文件，非符号构造点）。
#[test]
fn file形参保持私有() {
    let source = include_str!("rust.rs");
    for private in [
        "pub fn walk_items",
        "pub fn push_type",
        "pub fn function_symbol",
        "pub fn walk_modules",
    ] {
        assert!(
            !source.contains(private),
            "私有形参 MUST NOT 升格为公开面：`{private}`"
        );
    }
    assert_eq!(
        source.matches("file: file.to_owned(),").count(),
        2,
        "两处符号构造点各落 `file`（`push_type` / `function_symbol`）"
    );
    assert_eq!(
        source.matches("fn walk_items(").count(),
        1,
        "`walk_items` 定义恰 1 处（同一「当前模块文件」形参贯穿）"
    );
    assert_eq!(
        source.matches("fn function_symbol(").count(),
        1,
        "`function_symbol` 定义恰 1 处"
    );
}

/// 正向（class 实现面）：trait impl 的方法没有 `pub`（Rust 不允许）——仍按
/// `owner = self 类型` 入表且判为公开面；`<C>Protocol` 的成员存在性检查靠这一面。
#[test]
fn trait_impl方法无可见性也入表() {
    let source = "\
pub struct Widget;

impl WidgetProtocol for Widget {
    fn new(kind: String) -> Widget { Widget }
    fn build() -> Widget { Widget }
    fn label(&self) -> String { String::new() }
}
";
    let symbols = extract_file("src/lib.rs", source, "x");
    let methods: Vec<&ApiSymbol> = symbols
        .iter()
        .filter(|symbol| symbol.kind == ApiSymbolKind::Function)
        .collect();
    let names: Vec<&str> = methods.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(names, ["new", "build", "label"], "impl 方法逐名入表");
    assert!(
        methods
            .iter()
            .all(|symbol| symbol.owner.as_deref() == Some("Widget")),
        "owner = self 类型"
    );
    assert!(
        methods
            .iter()
            .all(|symbol| symbol.visibility == Visibility::External),
        "可达模块内的 trait impl 方法属公开面（实现经 trait 公开）"
    );
}

/// 正向（继承链）：trait 声明的方法按 `owner = trait 名` 入表；supertrait 的方法克隆为
/// 派生 trait 的成员（深链展开），own 方法同名优先、不重复。
#[test]
fn trait声明与supertrait链方法入表() {
    let source = "\
pub trait Base {
    fn base(&self) -> String;
    fn defaulted(&self) -> bool { true }
}

pub trait Derived: Base {
    fn own(&self);
    fn base(&self);
}
";
    let symbols = extract_file("src/lib.rs", source, "x");
    let owned = |owner: &str, name: &str| -> Vec<&ApiSymbol> {
        symbols
            .iter()
            .filter(|symbol| {
                symbol.kind == ApiSymbolKind::Function
                    && symbol.owner.as_deref() == Some(owner)
                    && symbol.name == name
            })
            .collect()
    };
    assert_eq!(owned("Base", "base").len(), 1, "Base.base 为 own 成员");
    assert_eq!(
        owned("Base", "defaulted").len(),
        1,
        "Base.defaulted 为 own 成员"
    );
    assert_eq!(owned("Derived", "own").len(), 1, "Derived.own 为 own 成员");
    assert_eq!(
        owned("Derived", "base").len(),
        1,
        "Derived 的 own `base` 覆盖继承同名，只留一条"
    );
    assert_eq!(
        owned("Derived", "defaulted").len(),
        1,
        "supertrait 的 defaulted 克隆为 Derived 成员"
    );
    let inherited = owned("Derived", "defaulted")[0];
    assert_eq!(
        inherited.file, "src/lib.rs",
        "继承成员保留定义文件（派生外无路径可派生）"
    );
}

/// 正向（继承链）：trait impl 未覆盖的默认方法补到实现类型上；own 覆盖的成员不重复。
#[test]
fn trait默认方法补到实现类型() {
    let source = "\
pub trait Base {
    fn required(&self);
    fn defaulted(&self) -> bool { true }
}

pub struct Widget;

impl Base for Widget {
    fn required(&self) {}
}
";
    let symbols = extract_file("src/lib.rs", source, "x");
    let owned = |owner: &str, name: &str| -> Vec<&ApiSymbol> {
        symbols
            .iter()
            .filter(|symbol| {
                symbol.kind == ApiSymbolKind::Function
                    && symbol.owner.as_deref() == Some(owner)
                    && symbol.name == name
            })
            .collect()
    };
    assert_eq!(
        owned("Widget", "required").len(),
        1,
        "impl body 的 required 按 owner = Widget 入表"
    );
    assert_eq!(
        owned("Widget", "defaulted").len(),
        1,
        "未覆盖的默认方法补到实现类型"
    );
    assert_eq!(
        owned("Base", "defaulted").len(),
        1,
        "trait 自身的默认方法仍按 owner = Base 保留"
    );
}

/// 边界（可见性）：trait 内 `#[cfg(test)]` 方法落 `TestOnly`，不冒充生产成员。
#[test]
fn trait方法cfg_test落testonly() {
    let source = "\
pub trait Base {
    fn base(&self);
    #[cfg(test)]
    fn helper(&self);
}
";
    let symbols = extract_file("src/lib.rs", source, "x");
    let helper = symbols
        .iter()
        .find(|symbol| symbol.name == "helper")
        .unwrap_or_else(|| panic!("cfg(test) 的 trait 方法仍如实入表：{symbols:?}"));
    assert_eq!(
        helper.visibility,
        Visibility::TestOnly,
        "逐方法 cfg(test) 落 TestOnly"
    );
    let base = symbols
        .iter()
        .find(|symbol| symbol.name == "base")
        .expect("生产方法在案");
    assert_eq!(base.visibility, Visibility::External);
}

/// 正向（跨模块 supertrait）：模块树里声明的父 trait 与子 trait 在整包收集后统一展开。
#[test]
fn extract_crate的supertrait跨模块继承() {
    let temp = TempDir::new("crate-trait-inheritance");
    temp.write("src/lib.rs", "pub mod base;\npub mod derived;\n");
    temp.write("src/base.rs", "pub trait Base {\n    fn base(&self);\n}\n");
    temp.write(
        "src/derived.rs",
        "pub trait Derived: Base {\n    fn own(&self);\n}\n",
    );

    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let inherited = symbols
        .iter()
        .find(|symbol| {
            symbol.kind == ApiSymbolKind::Function
                && symbol.owner.as_deref() == Some("Derived")
                && symbol.name == "base"
        })
        .unwrap_or_else(|| panic!("跨模块 supertrait 成员未继承：{symbols:?}"));
    assert_eq!(inherited.visibility, Visibility::External);
}

// ---------------------------------------------------------------------------
// reexport 别名物化（DD1–DD5 / AC-1）
// ---------------------------------------------------------------------------

/// 正向（AC-1 / D4）：crate 根的 `pub use ask::validate as ask_validate;` ⇒ 导出集含别名
/// 克隆符号（`External` / `Function` / `owner == None` / 参数与返回与目标逐项一致 /
/// `file` 与 `line` 指向目标定义处）。
#[test]
fn extract_crate根别名物化() {
    let temp = TempDir::new("reexport-root-alias");
    temp.write(
        "src/lib.rs",
        "mod ask;\npub use ask::validate as ask_validate;\n",
    );
    temp.write(
        "src/ask.rs",
        "pub fn validate(args: &Value) -> Result<AskQuestion, String> {\n    Err(String::new())\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let target = find(&symbols, "validate");
    let alias = find(&symbols, "ask_validate");
    assert_eq!(
        alias.visibility,
        Visibility::External,
        "根模块可达且 `pub use` ⇒ external"
    );
    assert_eq!(alias.kind, ApiSymbolKind::Function, "形态随目标");
    assert_eq!(alias.owner, None, "自由函数别名 `owner == None`");
    assert_eq!(alias.params, target.params, "参数克隆自目标");
    assert_eq!(alias.returns, target.returns, "返回克隆自目标");
    assert_eq!(alias.file, "src/ask.rs", "`file` 指向目标定义处");
    assert_eq!(alias.line, target.line, "`line` 指向目标定义处");
}

/// 正向（AC-1）：模块 entry 内的 `pub use inner::validate as x;` ⇒ 别名 `External`，
/// 三判（形态 / 参数与返回 / 定义处）与目标一致。
#[test]
fn extract_crate模块entry别名() {
    let temp = TempDir::new("reexport-module-entry-alias");
    temp.write("src/lib.rs", "pub mod ask;\n");
    temp.write("src/ask.rs", "mod inner;\npub use inner::validate as x;\n");
    temp.write(
        "src/ask/inner.rs",
        "pub fn validate(input: &str) -> String {\n    input.to_owned()\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let target = find(&symbols, "validate");
    let alias = find(&symbols, "x");
    assert_eq!(
        alias.visibility,
        Visibility::External,
        "`pub mod ask` 可达 ⇒ 模块内 `pub use` 别名 external"
    );
    assert_eq!(alias.kind, ApiSymbolKind::Function, "形态随目标");
    assert_eq!(alias.params, target.params, "参数克隆自目标");
    assert_eq!(alias.returns, target.returns, "返回克隆自目标");
    assert_eq!(alias.file, "src/ask/inner.rs", "`file` 指向目标定义处");
    assert_eq!(alias.line, target.line, "`line` 指向目标定义处");
}

/// 正向（AC-1）：内联 `mod` 的逻辑模块路径按「父路径 + `mod` ident」拼（不取文件名），
/// 根 `pub use a::b::f as g;` 因此命中 `a::b` 的 `f`。
#[test]
fn 内联mod逻辑路径拼法与根别名() {
    let temp = TempDir::new("reexport-inline-mod-alias");
    temp.write(
        "src/lib.rs",
        "pub mod a {\n    pub mod b {\n        pub fn f() {}\n    }\n}\npub use a::b::f as g;\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let alias = find(&symbols, "g");
    assert_eq!(
        alias.visibility,
        Visibility::External,
        "内联 mod 的逻辑路径命中 ⇒ 根别名物化为 external"
    );
    assert_eq!(alias.kind, ApiSymbolKind::Function, "形态随目标");
    assert_eq!(alias.file, "src/lib.rs", "内联 mod 与父同文件");
    assert_eq!(alias.owner, None, "自由函数别名 `owner == None`");
}

/// 正向（AC-1）：`#[path = "x.rs"] mod api_gen;` 的模块逻辑名取 `mod` ident（不取
/// 文件名），根 `pub use api_gen::foo as bar;` 因此可解。
#[test]
fn extract_crate的path模块别名() {
    let temp = TempDir::new("reexport-path-mod-alias");
    temp.write(
        "src/lib.rs",
        "#[path = \"x.rs\"]\nmod api_gen;\npub use api_gen::foo as bar;\n",
    );
    temp.write(
        "src/x.rs",
        "pub fn foo() -> String {\n    String::new()\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let alias = find(&symbols, "bar");
    assert_eq!(
        alias.visibility,
        Visibility::External,
        "`#[path]` 模块逻辑名取 ident ⇒ 别名可解"
    );
    assert_eq!(alias.kind, ApiSymbolKind::Function, "形态随目标");
    assert_eq!(alias.file, "src/x.rs", "`file` 指向 `#[path]` 声明的文件");
}

/// 正向（AC-1）：目录模块 `mod op;`（`op/mod.rs`）内的 `run` 经 `pub use op::run as
/// run_op;` 物化。
#[test]
fn extract_crate目录mod别名() {
    let temp = TempDir::new("reexport-dir-mod-alias");
    temp.write("src/lib.rs", "mod op;\npub use op::run as run_op;\n");
    temp.write(
        "src/op/mod.rs",
        "pub fn run(input: &str) -> String {\n    String::new()\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let alias = find(&symbols, "run_op");
    assert_eq!(alias.visibility, Visibility::External, "目录模块别名物化");
    assert_eq!(alias.kind, ApiSymbolKind::Function, "形态随目标");
    assert_eq!(alias.file, "src/op/mod.rs", "`file` 指向 `mod.rs`");
}

/// 边界（AC-1 三判定）：别名可见性 = `public && 所在模块可达`——放在私有模块内即
/// `CrateOnly`（内联私有模块 / 私有文件模块 / 私有目录模块三形态各一条）。
#[test]
fn 私有模块内的pub_use别名为crateonly() {
    let inline = TempDir::new("reexport-private-inline");
    inline.write(
        "src/lib.rs",
        "mod ask;\nmod facade {\n    pub use crate::ask::validate as ask_validate;\n}\n",
    );
    inline.write("src/ask.rs", "pub fn validate() {}\n");
    assert_eq!(
        find(
            &extract_crate(inline.root(), "src/lib.rs", &[]),
            "ask_validate"
        )
        .visibility,
        Visibility::CrateOnly,
        "私有内联模块内的 `pub use … as` ⇒ crateOnly"
    );

    let file_mod = TempDir::new("reexport-private-file");
    file_mod.write("src/lib.rs", "mod ask;\n");
    file_mod.write("src/ask.rs", "mod inner;\npub use inner::validate as x;\n");
    file_mod.write("src/ask/inner.rs", "pub fn validate() {}\n");
    assert_eq!(
        find(&extract_crate(file_mod.root(), "src/lib.rs", &[]), "x").visibility,
        Visibility::CrateOnly,
        "私有 `mod ask;` 不可达 ⇒ 模块内别名 crateOnly"
    );

    let dir_mod = TempDir::new("reexport-private-dir");
    dir_mod.write("src/lib.rs", "mod op;\n");
    dir_mod.write(
        "src/op/mod.rs",
        "mod inner;\npub use inner::run as run_op;\n",
    );
    dir_mod.write("src/op/inner.rs", "pub fn run() {}\n");
    assert_eq!(
        find(&extract_crate(dir_mod.root(), "src/lib.rs", &[]), "run_op").visibility,
        Visibility::CrateOnly,
        "私有目录模块不可达 ⇒ 模块内别名 crateOnly"
    );
}

/// 边界（AC-1 / DD4）：`pub(crate) use … as` 不进 `use_facts`（只收 `pub` 的 use 项）
/// ⇒ 零别名符号；同模块内 `pub use … as` 仍照常物化（同批反证）。
#[test]
fn pubcrate_use不登记别名() {
    let temp = TempDir::new("reexport-pubcrate-use");
    temp.write(
        "src/lib.rs",
        "mod ask;\npub(crate) use ask::validate as v;\npub use ask::validate as ask_validate;\n",
    );
    temp.write("src/ask.rs", "pub fn validate() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert!(
        symbols.iter().all(|symbol| symbol.name != "v"),
        "`pub(crate) use` 不登记（只收 `pub`）：{:?}",
        symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert_eq!(
        find(&symbols, "ask_validate").visibility,
        Visibility::External,
        "同模块的 `pub use … as` 照常物化（反证：不是整条 use 被丢）"
    );
}

/// 边界（AC-1）：`#[cfg(test)]` 子树内的 `pub use … as` ⇒ `TestOnly`（不进实现存在性面）。
#[test]
fn cfg_test树内别名为testonly() {
    let temp = TempDir::new("reexport-cfg-test-alias");
    temp.write(
        "src/lib.rs",
        "pub fn f() {}\n#[cfg(test)]\nmod tests {\n    pub use super::f as g;\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let alias = find(&symbols, "g");
    assert_eq!(
        alias.visibility,
        Visibility::TestOnly,
        "`#[cfg(test)]` 子树内的别名 ⇒ testOnly"
    );
    assert_eq!(alias.kind, ApiSymbolKind::Function, "形态随目标");
    assert_eq!(alias.file, "src/lib.rs", "内联 test 模块与父同文件");
}

/// 边界（AC-1 / DD3）：别名链两跳可解到目标定义；互指的环（`A as B` 与 `B as A`）
/// 在不动点里收敛——零 panic、零无限循环、零伪造符号。
#[test]
fn 别名链两跳与环收敛() {
    let chain = TempDir::new("reexport-alias-chain");
    chain.write("src/lib.rs", "pub mod a;\npub mod b;\npub use b::g as h;\n");
    chain.write("src/a.rs", "pub fn f() -> String {\n    String::new()\n}\n");
    chain.write("src/b.rs", "pub use crate::a::f as g;\n");
    let symbols = extract_crate(chain.root(), "src/lib.rs", &[]);
    let target = find(&symbols, "f");
    let second = find(&symbols, "h");
    assert_eq!(
        second.visibility,
        Visibility::External,
        "两跳链的末端别名仍 external"
    );
    assert_eq!(second.params, target.params, "链式别名解到目标定义（参数）");
    assert_eq!(
        second.returns, target.returns,
        "链式别名解到目标定义（返回）"
    );
    assert_eq!(second.file, "src/a.rs", "链式别名指回目标定义文件");
    assert_eq!(second.line, target.line, "链式别名指回目标定义行");

    let ring = TempDir::new("reexport-alias-ring");
    ring.write(
        "src/lib.rs",
        "pub mod m;\npub use m::b as a;\npub use m::a as b;\n",
    );
    ring.write(
        "src/m.rs",
        "pub use super::a as b;\npub use super::b as a;\n",
    );
    let ring_symbols = extract_crate(ring.root(), "src/lib.rs", &[]);
    assert!(
        ring_symbols.is_empty(),
        "互指环收敛为零符号（不伪造、不死循环）：{:?}",
        ring_symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
}

/// 正向/边界（AC-1 / DD3）：路径归一五形态——`crate::` 截到 crate 根、`self::` 取当前
/// 模块（同名双挂时当前模块优先）、`super::` 逐级上溯、前导 `::` 与裸路径先当前模块再
/// crate 根；`super::` 越界静默跳过。
#[test]
fn 路径归一五形态() {
    let temp = TempDir::new("reexport-path-normalize");
    temp.write("src/lib.rs", "pub mod a;\npub mod c;\npub fn f() {}\n");
    temp.write("src/a.rs", "pub fn f() {}\npub use self::f as self_f;\n");
    temp.write("src/c.rs", "pub mod d;\npub use crate::a::f as crate_f;\n");
    temp.write("src/c/d.rs", "pub use super::super::a::f as super_f;\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "self_f").file,
        "src/a.rs",
        "`self::` 取当前模块的 `f`（同名双挂时当前模块优先）"
    );
    assert_eq!(
        find(&symbols, "crate_f").file,
        "src/a.rs",
        "`crate::` 截断到 crate 根 → `a::f`"
    );
    assert_eq!(
        find(&symbols, "super_f").file,
        "src/a.rs",
        "两级 `super::` 上溯到 crate 根 → `a::f`"
    );

    let bare = TempDir::new("reexport-bare-path");
    bare.write(
        "src/lib.rs",
        "pub mod a;\n#[path = \"rootf.rs\"]\npub mod root_f;\npub use root_f::f as root_alias;\n",
    );
    bare.write(
        "src/a.rs",
        "pub fn f() {}\npub use ::root_f::f as colon_f;\n",
    );
    bare.write("src/rootf.rs", "pub fn f() {}\n");
    let bare_symbols = extract_crate(bare.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&bare_symbols, "colon_f").file,
        "src/rootf.rs",
        "前导 `::` 与裸路径回退 crate 根命中"
    );
    assert_eq!(
        find(&bare_symbols, "root_alias").file,
        "src/rootf.rs",
        "裸路径先试当前模块再试 crate 根"
    );

    let overflow = TempDir::new("reexport-super-overflow");
    overflow.write("src/lib.rs", "pub use super::f as g;\npub fn f() {}\n");
    let overflow_symbols = extract_crate(overflow.root(), "src/lib.rs", &[]);
    assert!(
        overflow_symbols.iter().all(|symbol| symbol.name != "g"),
        "`super::` 越界 ⇒ 静默跳过（零符号零 panic）：{:?}",
        overflow_symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert_eq!(overflow_symbols.len(), 1, "其余符号集不受影响（`f` 在案）");
}

/// 异常（AC-1 / DD3）：不可解析的路径静默跳过——目标模块不在模块表（`ghost::f`）、
/// 目标名不在 exports（`ask::missing`）、跨 crate 别名（`workflow::state::RunEdgeKind`）
/// 三形态各零符号、零 panic，其余符号集不受影响。
#[test]
fn 不可解析路径静默跳过() {
    let temp = TempDir::new("reexport-unresolvable");
    temp.write(
        "src/lib.rs",
        "mod ask;\npub use ghost::f as ghost_alias;\n\
         pub use ask::missing as missing_alias;\n\
         pub use workflow::state::RunEdgeKind as EdgeKind;\n",
    );
    temp.write("src/ask.rs", "pub fn validate() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    for absent in ["ghost_alias", "missing_alias", "EdgeKind"] {
        assert!(
            !names.contains(&absent),
            "不可解析路径 `{absent}` 静默跳过：{names:?}"
        );
    }
    assert!(names.contains(&"validate"), "其余符号集不受影响：{names:?}");
}

/// 边界（AC-1 / DD5）：`boundaries` 命中某模块文件（不进 `modules` 表）时该模块直接声明
/// 的自由符号进只读名字表，父的 `pub use <该模块>::validate as ask_validate;` 可解；
/// 父导出集 MUST NOT 含该模块其它未写别名的符号。
#[test]
fn 边界名字表可解而不并入父导出集() {
    let temp = TempDir::new("reexport-boundary-name-table");
    temp.write(
        "src/lib.rs",
        "pub mod child;\npub use child::validate as ask_validate;\n",
    );
    temp.write(
        "src/child.rs",
        "pub fn validate() {}\npub fn other() {}\npub struct ChildType;\n",
    );
    let boundaries = vec!["src/child.rs".to_owned()];
    let symbols = extract_crate(temp.root(), "src/lib.rs", &boundaries);
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert!(
        names.contains(&"ask_validate"),
        "边界名字表回退命中 ⇒ 别名仍物化：{names:?}"
    );
    assert_eq!(
        find(&symbols, "ask_validate").visibility,
        Visibility::External,
        "别名可见性由父侧 `pub use` 决定"
    );
    for absent in ["other", "ChildType", "validate"] {
        assert!(
            !names.contains(&absent),
            "边界模块的自由符号 MUST NOT 并入父导出集（`{absent}`）：{names:?}"
        );
    }
}

/// 正向（AC-1 / DD1）：`Collected` 三新字段的可观察面——`use_facts` 只收 `Rename` 叶
/// （`pub use ask::validate;` 的 `Name` 叶不物化第二条同名符号）；子模块按「父路径 +
/// ident」登记（`pub use ask::run as flow_run;` 可解即证）。
#[test]
fn 模块表与use事实采集的可观察面() {
    let temp = TempDir::new("reexport-module-table");
    temp.write(
        "src/lib.rs",
        "pub mod ask;\npub use ask::validate;\npub use ask::run as flow_run;\n",
    );
    temp.write("src/ask.rs", "pub fn validate() {}\npub fn run() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let validates = symbols
        .iter()
        .filter(|symbol| symbol.name == "validate")
        .count();
    assert_eq!(
        validates,
        1,
        "`Name` 叶不产 `UseFact`（不物化第二条同名符号）：{:?}",
        symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert_eq!(
        find(&symbols, "flow_run").visibility,
        Visibility::External,
        "`Rename` 叶物化（`local` = 别名）"
    );
}

/// 正向（AC-1 / D3）：物化覆盖全部 kind——`struct` / `enum` / `trait` 别名各一条，
/// `kind` 随目标、`name` = 别名、`owner == None`、`file` / `line` 指向定义处。
#[test]
fn 物化全kind() {
    let temp = TempDir::new("reexport-all-kinds");
    temp.write(
        "src/lib.rs",
        "pub mod ask;\npub use ask::AskQuestion as AskQ;\n\
         pub use ask::Kind as K;\npub use ask::Run as R;\n",
    );
    temp.write(
        "src/ask.rs",
        "pub struct AskQuestion;\npub enum Kind {\n    A,\n}\npub trait Run {\n    fn run(&self);\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    for (alias, target_name, kind) in [
        ("AskQ", "AskQuestion", ApiSymbolKind::Type),
        ("K", "Kind", ApiSymbolKind::Enum),
        ("R", "Run", ApiSymbolKind::Trait),
    ] {
        let target = find(&symbols, target_name);
        let alias_symbol = find(&symbols, alias);
        assert_eq!(
            alias_symbol.kind, kind,
            "`{alias}` 的形态随目标 `{target_name}`"
        );
        assert_eq!(
            alias_symbol.visibility,
            Visibility::External,
            "`{alias}` 可见性"
        );
        assert_eq!(alias_symbol.owner, None, "`{alias}` 是自由符号");
        assert_eq!(alias_symbol.file, "src/ask.rs", "`{alias}` 指回定义文件");
        assert_eq!(alias_symbol.line, target.line, "`{alias}` 指回定义行");
    }
}
