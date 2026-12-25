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

use super::rust::{extract_crate, extract_file, extract_protocol};
use super::{ApiSymbol, ApiSymbolKind, ApiType, SymbolFace, Visibility};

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
        ApiType::OwnedString,
        "返回位 Result<String, String> 拆成正常返回 OwnedString"
    );
    assert_eq!(
        symbol.throw,
        Some(ApiType::OwnedString),
        "返回位 Result 的第二实参进 throw"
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
        ("f_result", ApiType::Named("Result".to_owned())),
        ("f_map", ApiType::Map(Box::new(ApiType::Int))),
        ("f_custom", ApiType::Named("Custom".to_owned())),
    ];
    for (name, expected) in cases {
        let symbol = find(&symbols, name);
        assert_eq!(symbol.params[0].ty, expected, "{name} 的入参映射");
    }
    // 非返回位的 `Result<…>` 不再拆错误面：全部函数的 `throw` 恒 `None`
    assert!(
        symbols.iter().all(|symbol| symbol.throw.is_none()),
        "入参位的 `Result<…>` 不进 `throw`（错误通道只认返回位）：{:?}",
        symbols
            .iter()
            .map(|symbol| (&symbol.name, &symbol.throw))
            .collect::<Vec<_>>()
    );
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
    // BareFn 走真签名（不是旧占位 `?`）：`fn()` 的原文如实入 `Unknown`
    assert_eq!(
        find(&symbols, "f_never").params[0].ty,
        ApiType::Unknown("fn()".to_owned()),
        "`f_never(input: fn())` 的 Unknown 原文为 `fn()`（BareFn 真签名）"
    );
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

/// 边界：crate 根的 `pub use inner::Runner;`（`Name` 叶）按路径解析命中并**原地**把目标
/// 符号升为 `External`，其 `pub` 方法随接收类型经 owner 传播同批出线（本仓
/// `impl LocalArchiCheck` 写私有模块、类型经 `pub use` 出线的真实形态）。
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
        "`pub use` 出的类型经路径解析原地升 external"
    );
    assert_eq!(
        find(&symbols, "run").visibility,
        Visibility::External,
        "接收类型 external ⇒ 其 pub 方法随 owner 传播同为 external"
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

    // 两向对照：六条入表符号两面皆在（字段面已由上一条全量对拍）
    for name in ["S", "m", "Tr", "E", "free", "c_only"] {
        assert_eq!(
            find(&from_crate, name).returns,
            find(&from_file, name).returns,
            "`{name}` 的返回类型两面同源"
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
        5,
        "`syn::parse_file` 恰五处（单文件 / 整包 / 内层模块 / 边界文件 / 协议文件解析）"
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

/// 边界（AC-20 ④，Rust 侧）：`visibility` 的三值产出点合计**恰 23 处**
/// （`External` 7 / `CrateOnly` 6 / `TestOnly` 10；`pub` 判据、trait impl 判据、继承链展开、
/// 三判定单点 `resolved_visibility`、`declared_pub` 后提升与 owner 传播各一组——按名升级
/// 那一套退场后它的两处 `External` 已摘掉，新管线补四处）；`Visibility::Unused`
/// 在 `rust.rs` **零命中**（`unused` 由调用方按引用事实降级，不造第二套死代码扫描）；
/// `TestOnly` 由 `#[cfg(test)]` 子树语法判定而非文件名（零 `.test.` 字面量）。
#[test]
fn rust侧visibility值域三值且零unused() {
    let source = include_str!("rust.rs");
    let external = source.matches("Visibility::External").count();
    let crate_only = source.matches("Visibility::CrateOnly").count();
    let test_only = source.matches("Visibility::TestOnly").count();
    assert_eq!(
        external + crate_only + test_only,
        26,
        "三值产出点合计恰 26 处（External {external} / CrateOnly {crate_only} / TestOnly {test_only}）"
    );
    assert_eq!(
        (external, crate_only, test_only),
        (10, 6, 10),
        "分组重冻：`pub` 判据 + trait impl 判据 + 三判定单点 + `declared_pub` 后提升 + owner 传播 + 协议声明集三处"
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

/// 正向（AC-22 ④ / D44 缺口②）：`pub use api_gen::*;` 的完整路径段解析成 glob 边 ⇒
/// `api_gen` 并入可达闭包、其内 `pub` 符号经 `declared_pub` 后提升为 `External`（生成物内
/// 的类型与 op 均出线）；对照：未被 glob 边覆盖的私有子模块内 `pub fn` 仍 `CrateOnly`。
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
        "glob 边 + `declared_pub` 后提升：生成物内的类型 → External"
    );
    assert_eq!(
        find(&symbols, "file_stem").visibility,
        Visibility::External,
        "glob 边 + `declared_pub` 后提升：生成物内的 op → External"
    );
    assert_eq!(
        find(&symbols, "helper").visibility,
        Visibility::CrateOnly,
        "未被 glob 边覆盖的私有子模块内 `pub fn` 仍 CrateOnly（边不互相污染）"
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
    let two = TempDir::new("crate-two-globs");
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
        glob_branch.contains("globs.push"),
        "glob 分支内记完整 `stack` 段（不再只留末段名，也不再直接丢弃）：{glob_branch}"
    );
}

// ---------------------------------------------------------------------------
// D43：逻辑类型词汇同源（Rust 取数器侧）
// ---------------------------------------------------------------------------

/// 边界（AC-21 / D43）：本文件零本地短形拼装——`ApiType` 的映射产出的变体全落在
/// `extract::` 的十值词表内。
#[test]
fn rust侧类型词汇同源且零短形拼装() {
    let source = include_str!("rust.rs");
    assert!(
        !source.contains("enum Position"),
        "`extract/rust.rs` 零本地位置表（D43：类型词汇只在 `extract/mod.rs`）"
    );
    assert!(
        !source.contains("optional<") && !source.contains("list<"),
        "本文件零短形拼装（短形词汇随 schema 面退役）"
    );

    // 行为面：四类 Rust 类型归一后落到同一批逻辑变体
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
        "`Option<String>` → Optional(OwnedString)"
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

    // 源码自证：越根仍走「不命中」而非 `Err`——代码面唯一的 `ApiError` 产出点是协议语法错
    let source = include_str!("rust.rs");
    let code = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join(
            "
",
        );
    assert_eq!(
        code.matches("ApiError::").count(),
        1,
        "`extract/rust.rs` 代码面唯一 `ApiError::` 是协议语法错（越根不扩错误面，D49）"
    );
    assert!(
        code.contains("ApiError::Syntax("),
        "该产出点是 `ApiError::Syntax`（协议文件解析失败）"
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
fn file形参保持私有与face形参() {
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
        5,
        "五处符号构造点各落 `file`（实现侧三处 + 协议声明集两处）"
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

    // `face` 形参：`push_type` 定义 1 处 + 调用点 4 处（Struct / Type / Trait / Enum 各一）
    assert_eq!(
        source.matches("fn push_type(").count(),
        1,
        "`push_type` 定义恰 1 处"
    );
    assert_eq!(
        source.matches("push_type(").count(),
        5,
        "`push_type` 定义 1 处 + 调用点恰 4 处"
    );
    assert_eq!(
        (
            source.matches("SymbolFace::Both").count(),
            source.matches("SymbolFace::Type").count()
        ),
        (2, 3),
        "实现侧四调用点各传 face（Struct / Enum → Both，Trait / Type → Type）+ 协议声明集一处 Type"
    );
    assert_eq!(
        source.matches("face: match kind").count(),
        0,
        "`push_type` 体内的 kind→face 映射已删（face 由调用点显式给）"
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

/// 正向（AC-1 / DD1 / DD6）：`Collected` 模块表与 `use` 事实的可观察面——`Name` 叶走路径
/// 解析但**不克隆符号**（`pub use ask::validate;` 只原地升级目标，`validate` 仍恰 1 条）；
/// 子模块按「父路径 + ident」登记（`pub use ask::run as flow_run;` 可解即证）。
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
        "`Name` 叶走路径解析但不克隆符号（原地升级 `validate`，仍恰 1 条）：{:?}",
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

// ---------------------------------------------------------------------------
// glob 统一解析（DD1–DD4）/ Name 叶路径解析（DD5 / DD6）/ owner 传播（DD7）
// ---------------------------------------------------------------------------

/// 按 owner + 名字找符号（trait / impl 成员与重名符号用）。
fn owned<'a>(symbols: &'a [ApiSymbol], owner: &str, name: &str) -> Vec<&'a ApiSymbol> {
    symbols
        .iter()
        .filter(|symbol| symbol.owner.as_deref() == Some(owner) && symbol.name == name)
        .collect()
}

/// 同名符号条数（「零副本」与重名断言用）。
fn count_named(symbols: &[ApiSymbol], name: &str) -> usize {
    symbols.iter().filter(|symbol| symbol.name == name).count()
}

/// 按定义文件 + 名字找符号（不同模块的同名符号用）。
fn find_in_file<'a>(symbols: &'a [ApiSymbol], file: &str, name: &str) -> &'a ApiSymbol {
    symbols
        .iter()
        .find(|symbol| symbol.name == name && symbol.file == file)
        .unwrap_or_else(|| {
            panic!(
                "`{file}` 里没有符号 `{name}`（实际：{:?}）",
                symbols
                    .iter()
                    .map(|symbol| (symbol.name.as_str(), symbol.file.as_str()))
                    .collect::<Vec<_>>()
            )
        })
}

/// 正向（DD8 / DD9）：`extract_crate` 的管线次序不可换——glob 统一解析（可达闭包回写
/// `modules[*].reachable` + `declared_pub` 后提升）先于别名解析（三判定读回写后的
/// `reachable`）、先于继承展开（`TraitInfo.visibility` 快照刷新），owner 传播跑在
/// `expand_inherited` 之后（继承默认方法此时才存在）；管线内零退役名。
#[test]
fn extract_crate管线次序与退役名零命中() {
    let temp = TempDir::new("pipeline-order");
    temp.write(
        "src/lib.rs",
        concat!(
            "#[path = \"gen.i.rs\"]\n",
            "mod api_gen;\n",
            "pub use api_gen::*;\n",
            "mod ask;\n",
            "mod inner;\n",
            "pub use inner::*;\n",
            "pub use ask::S;\n",
        ),
    );
    temp.write(
        "src/gen.i.rs",
        "pub struct LocalArchiCheck;\npub fn file_stem(input: &str) -> String {\n    String::new()\n}\n",
    );
    temp.write(
        "src/ask.rs",
        concat!(
            "pub trait Named {\n",
            "    fn label(&self) -> String {\n",
            "        String::new()\n",
            "    }\n",
            "}\n",
            "pub struct S;\n",
            "impl Named for S {}\n",
            "pub fn validate() {}\n",
        ),
    );
    temp.write(
        "src/inner.rs",
        "pub use crate::ask::validate as ask_validate;\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);

    assert_eq!(
        find(&symbols, "LocalArchiCheck").visibility,
        Visibility::External,
        "glob 边 + `declared_pub` 后提升：生成物内的类型出线"
    );
    assert_eq!(
        find(&symbols, "file_stem").visibility,
        Visibility::External,
        "glob 边 + `declared_pub` 后提升：生成物内的 op 出线"
    );
    assert_eq!(
        find(&symbols, "ask_validate").visibility,
        Visibility::External,
        "`inner` 经 glob 边出线 ⇒ `resolve_aliases` 读到回写后的 `reachable`（三判定 External）"
    );
    assert_eq!(
        find(&symbols, "S").visibility,
        Visibility::External,
        "私有 Name 叶按路径解析原地把 `S` 升 External"
    );
    let default_method = owned(&symbols, "S", "label");
    assert_eq!(
        default_method.len(),
        1,
        "继承的默认方法补到实现类型：{symbols:?}"
    );
    assert_eq!(
        default_method[0].visibility,
        Visibility::External,
        "`propagate_owners` 晚于 `expand_inherited`：继承默认方法随接收类型同批出线"
    );
    assert_eq!(
        find(&symbols, "Named").visibility,
        Visibility::CrateOnly,
        "私有模块内的 trait 未被 glob 边覆盖（对照）"
    );
    assert_eq!(
        symbols.len(),
        8,
        "管线零增删符号：{:?}",
        symbols
            .iter()
            .map(|symbol| (&symbol.name, symbol.visibility))
            .collect::<Vec<_>>()
    );

    // 源码自证：公开签名不变 + 管线次序 + 管线内零退役名
    let source = include_str!("rust.rs");
    let crate_start = source
        .find(
            "pub fn extract_crate(root: &Path, entry: &str, boundaries: &[String]) -> Vec<ApiSymbol>",
        )
        .expect("`extract_crate` 公开签名不变");
    let body_end = source[crate_start..]
        .find("struct Collected")
        .expect("累加面定义紧随 `extract_crate`")
        + crate_start;
    let body = &source[crate_start..body_end];
    let glob = body
        .find("resolve_glob_reachability(&mut collected)")
        .expect("glob 统一解析在管线内");
    let aliases = body
        .find("resolve_aliases(&mut collected)")
        .expect("别名解析在管线内");
    let inherited = body
        .find("expand_inherited(&mut collected)")
        .expect("继承展开在管线内");
    let owners = body
        .find("propagate_owners(&mut collected.symbols)")
        .expect("owner 传播在管线内");
    assert!(
        glob < aliases && aliases < inherited && inherited < owners,
        "管线次序不可换：glob 可达 → 别名 → 继承 → owner 传播（{glob} / {aliases} / {inherited} / {owners}）"
    );
    for retired in [
        "collect_reexports",
        "upgrade_reexported",
        "glob_types",
        "reexported",
    ] {
        assert!(
            !body.contains(retired),
            "`extract_crate` 管线内零 `{retired}`：{body}"
        );
    }
}

/// 正向（DD1）：根 `#[path]` 模块的 `pub use api_gen::*;` 记**完整路径段**的 glob 事实 ⇒
/// `api_gen` 经 glob 边出线、其 `pub` 符号后提升为 `External`；`pub use` 不出符号副本。
#[test]
fn glob事实采集_根path模块glob() {
    let temp = TempDir::new("glob-root-path");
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
        "完整路径段解析：生成物内的类型 → External"
    );
    assert_eq!(
        find(&symbols, "file_stem").visibility,
        Visibility::External,
        "完整路径段解析：生成物内的 op → External"
    );
    assert_eq!(
        find(&symbols, "helper").visibility,
        Visibility::CrateOnly,
        "未被 glob 边覆盖的私有子模块仍 CrateOnly"
    );
    assert_eq!(
        symbols.len(),
        3,
        "只含声明处 3 条（`pub use` 不出副本）：{symbols:?}"
    );
}

/// 正向（DD1）：非根直接子模块里的 `pub use inner::*;` 同样产 glob 事实（`module` =
/// 该 `use` 所在模块）——`a::inner` 经 glob 边出线、`pub fn` 后提升 `External`（递归时
/// 不再传空通配前缀）。
#[test]
fn glob事实采集_非根直接子模块glob() {
    let temp = TempDir::new("glob-file-module");
    temp.write("src/lib.rs", "pub mod a;\n");
    temp.write("src/a.rs", "mod inner;\npub use inner::*;\n");
    temp.write("src/a/inner.rs", "pub fn f() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "f").visibility,
        Visibility::External,
        "非根直接子模块的 glob 生效：`a::inner` 出线 → 后提升 External"
    );
    assert_eq!(symbols.len(), 1, "零多余符号：{symbols:?}");
}

/// 正向（DD2 / AC-1）：`pub use a::b::*;` 按**完整模块路径**解析——只有 `a::b` 被展开；
/// 同名的无关 `mod b` 不因 ident 名撞上。
#[test]
fn 多段完整路径解析不按ident名撞() {
    let temp = TempDir::new("glob-multi-segment");
    temp.write(
        "src/lib.rs",
        concat!(
            "mod a {\n",
            "    pub mod b {\n",
            "        pub fn f() {}\n",
            "    }\n",
            "}\n",
            "mod b;\n",
            "pub use a::b::*;\n",
        ),
    );
    temp.write("src/b.rs", "pub fn g() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "f").visibility,
        Visibility::External,
        "仅完整段 `a::b` 被解析并展开 → External"
    );
    assert_eq!(
        find(&symbols, "g").visibility,
        Visibility::CrateOnly,
        "无关 `mod b` 不因 ident 名 `b` 被撞（保持 CrateOnly）"
    );
    assert_eq!(symbols.len(), 2, "两条声明各一条符号：{symbols:?}");
}

/// 正向（DD2）：深层嵌套模块路径与模块内局部裸名 glob 都按完整路径解析生效。
#[test]
fn 嵌套深层模块路径与局部裸名glob() {
    let temp = TempDir::new("glob-deep-nested");
    temp.write("src/lib.rs", "pub mod a;\npub use a::b::c::*;\n");
    temp.write("src/a.rs", "mod b;\npub use b::*;\n");
    temp.write("src/a/b.rs", "pub mod c;\npub fn g() {}\n");
    temp.write("src/a/b/c.rs", "pub fn f() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "f").visibility,
        Visibility::External,
        "深层 glob `a::b::c` 命中 ⇒ `f` External"
    );
    assert_eq!(
        find(&symbols, "g").visibility,
        Visibility::External,
        "`a` 内的局部裸名 glob 解析到 `a::b` ⇒ `g` External"
    );
    assert_eq!(symbols.len(), 2, "零多余符号：{symbols:?}");
}

/// 正向（DD2）：glob 路径归一的四形态各命中对应模块（`crate::` 截根 / `self::` 当前模块
/// / `super::` 上弹 / 裸名先当前模块再 crate 根），当前模块与根同名并存时当前模块优先。
#[test]
fn glob路径归一四形态与当前模块优先() {
    let truncate = TempDir::new("glob-crate-prefix");
    truncate.write("src/lib.rs", "mod inner;\npub use crate::inner::*;\n");
    truncate.write("src/inner.rs", "pub fn f() {}\n");
    assert_eq!(
        find(&extract_crate(truncate.root(), "src/lib.rs", &[]), "f").visibility,
        Visibility::External,
        "`crate::inner::*` 截到 crate 根命中 `inner`"
    );

    let current = TempDir::new("glob-self-prefix");
    current.write("src/lib.rs", "pub mod a;\n");
    current.write("src/a.rs", "mod inner;\npub use self::inner::*;\n");
    current.write("src/a/inner.rs", "pub fn f() {}\n");
    assert_eq!(
        find(&extract_crate(current.root(), "src/lib.rs", &[]), "f").visibility,
        Visibility::External,
        "`self::inner::*` 取当前模块 `a` → `a::inner`"
    );

    let up = TempDir::new("glob-super-prefix");
    up.write("src/lib.rs", "pub mod a;\n");
    up.write("src/a.rs", "pub mod b;\nmod sib;\n");
    up.write("src/a/b.rs", "pub use super::sib::*;\n");
    up.write("src/a/sib.rs", "pub fn f() {}\n");
    assert_eq!(
        find(&extract_crate(up.root(), "src/lib.rs", &[]), "f").visibility,
        Visibility::External,
        "`super::sib::*` 从 `a::b` 上弹到 `a` → `a::sib`"
    );

    let bare = TempDir::new("glob-bare-priority");
    bare.write("src/lib.rs", "mod inner;\npub mod a;\n");
    bare.write("src/inner.rs", "pub fn root_f() {}\n");
    bare.write("src/a.rs", "mod inner;\npub use inner::*;\n");
    bare.write("src/a/inner.rs", "pub fn cur_f() {}\n");
    let bare_symbols = extract_crate(bare.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&bare_symbols, "cur_f").visibility,
        Visibility::External,
        "裸名首个候选（当前模块 `a`）命中即返"
    );
    assert_eq!(
        find(&bare_symbols, "root_f").visibility,
        Visibility::CrateOnly,
        "同名 crate 根模块未被该 glob 命中（候选序保持）"
    );
}

/// 异常（DD2）：glob 目标不在 `modules` 表（`ghost`）/ 余段空（`crate::*` / `self::*` /
/// `super::*`）⇒ 不产 glob 边、零新符号、零 finding、零 panic，其余符号集不受影响。
#[test]
fn glob目标不可解析与余段空静默跳过() {
    let temp = TempDir::new("glob-unresolvable");
    temp.write(
        "src/lib.rs",
        concat!(
            "mod inner {\n",
            "    pub fn kept() {}\n",
            "}\n",
            "pub use ghost::*;\n",
            "pub use crate::*;\n",
            "pub use self::*;\n",
            "pub use super::*;\n",
        ),
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(symbols.len(), 1, "四形态均静默跳过、零新符号：{symbols:?}");
    assert_eq!(
        find(&symbols, "kept").visibility,
        Visibility::CrateOnly,
        "其余符号集不受影响"
    );
}

/// 边界（DD3 / AC-1）：边界命中的模块不进 `modules` 表 ⇒ 不记 `ModEdge`、不产 `GlobEdge`，
/// glob 不展开父导出集；具名边界别名仍物化（既有「边界名字表可解而不并入父导出集」口径）。
#[test]
fn 边界命中模块的glob不展开exports() {
    let temp = TempDir::new("glob-boundary");
    temp.write(
        "src/lib.rs",
        "pub mod child;\npub use child::*;\npub use child::validate as ask_validate;\n",
    );
    temp.write(
        "src/child.rs",
        "pub fn validate() {}\npub fn other() {}\npub struct ChildType;\n",
    );
    let boundaries = vec!["src/child.rs".to_owned()];
    let symbols = extract_crate(temp.root(), "src/lib.rs", &boundaries);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(
        names.contains(&"ask_validate"),
        "具名边界别名仍物化：{names:?}"
    );
    assert_eq!(
        find(&symbols, "ask_validate").visibility,
        Visibility::External,
        "别名可见性由父侧 `pub use` 决定"
    );
    assert_eq!(
        find(&symbols, "ask_validate").file,
        "src/child.rs",
        "`file` 指回边界文件的定义处"
    );
    for absent in ["other", "ChildType", "validate"] {
        assert!(
            !names.contains(&absent),
            "边界模块的 glob 不展开父导出集（`{absent}`）：{names:?}"
        );
    }
    assert_eq!(symbols.len(), 1, "零 panic、零多余符号：{symbols:?}");
}

/// 正向（DD3）：可达闭包由 `pub mod` 边与 glob 边共同构成——三夹具的 `f` 都写在
/// `a::b`（`src/a/b.rs`）内：夹具 A（`pub mod b`）→ `External`；夹具 B（`mod b` 私有）→
/// `CrateOnly`；夹具 C（B + 根 glob）→ glob 边让 `a::b` 出线，`f` 经后提升 `External`。
#[test]
fn 可达闭包由pub_mod边与glob边共同构成() {
    let public_chain = TempDir::new("closure-pub-mod");
    public_chain.write("src/lib.rs", "pub mod a;\n");
    public_chain.write("src/a.rs", "pub mod b;\n");
    public_chain.write("src/a/b.rs", "pub fn f() {}\n");
    assert_eq!(
        find(&extract_crate(public_chain.root(), "src/lib.rs", &[]), "f").visibility,
        Visibility::External,
        "夹具 A：`pub mod` 边父可达 → 子可达 ⇒ `a::b` 内的 `f` External"
    );

    let private_chain = TempDir::new("closure-private-mod");
    private_chain.write("src/lib.rs", "pub mod a;\n");
    private_chain.write("src/a.rs", "mod b;\n");
    private_chain.write("src/a/b.rs", "pub fn f() {}\n");
    assert_eq!(
        find(&extract_crate(private_chain.root(), "src/lib.rs", &[]), "f").visibility,
        Visibility::CrateOnly,
        "夹具 B：`mod b` 私有 ⇒ `a::b` 不可达 ⇒ 其内 `f` 为 CrateOnly"
    );

    let glob_edge = TempDir::new("closure-glob-edge");
    glob_edge.write("src/lib.rs", "pub mod a;\npub use a::b::*;\n");
    glob_edge.write("src/a.rs", "mod b;\n");
    glob_edge.write("src/a/b.rs", "pub fn f() {}\n");
    assert_eq!(
        find(&extract_crate(glob_edge.root(), "src/lib.rs", &[]), "f").visibility,
        Visibility::External,
        "夹具 C：glob 边让 `a::b` 出线 ⇒ 其内 `f` 后提升 External"
    );
}

/// 边界（DD3）：`#[cfg(test)]` 子树内的 `pub mod` 边不传染生产可达集——`helper` 落
/// `TestOnly`，不被生产闭包提升为 `External`。
#[test]
fn cfg_test子树边不传染可达闭包() {
    let temp = TempDir::new("closure-cfg-test");
    temp.write(
        "src/lib.rs",
        concat!(
            "#[cfg(test)]\n",
            "pub mod tests {\n",
            "    pub mod deeper {\n",
            "        pub fn helper() {}\n",
            "    }\n",
            "}\n",
        ),
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "helper").visibility,
        Visibility::TestOnly,
        "`#[cfg(test)]` 子树不被生产可达闭包提升"
    );
    assert_eq!(symbols.len(), 1, "零多余符号：{symbols:?}");
}

/// 边界（DD1 / DD3）：`#[cfg(test)]` 的 glob 不喂生产面——不产 `GlobEdge`、不使私有模块
/// 出线、不参与 exports 展开，`hidden` 保持 `CrateOnly`。
#[test]
fn cfg_test的glob不喂生产面() {
    let temp = TempDir::new("glob-cfg-test");
    temp.write(
        "src/lib.rs",
        concat!(
            "mod inner {\n",
            "    pub fn hidden() {}\n",
            "}\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    pub use super::inner::*;\n",
            "}\n",
        ),
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "hidden").visibility,
        Visibility::CrateOnly,
        "test glob 不使 `inner` 出线"
    );
    assert_eq!(symbols.len(), 1, "零 panic、零符号增删：{symbols:?}");
}

/// 边界（DD2）：`resolve_module` 只查 `modules`（边界命中模块不在表 ⇒ 静默 `None`）；
/// 候选序列首个命中即返（`self::` 当前模块候选先于 crate 根同名候选）。
#[test]
fn glob只查modules表且首个候选即返() {
    let boundary = TempDir::new("glob-boundary-target");
    boundary.write("src/lib.rs", "pub mod child;\npub use child::*;\n");
    boundary.write("src/child.rs", "pub fn other() {}\n");
    let boundaries = vec!["src/child.rs".to_owned()];
    let symbols = extract_crate(boundary.root(), "src/lib.rs", &boundaries);
    assert!(
        symbols.is_empty(),
        "边界模块不入 `modules` 表 ⇒ glob 目标 `None` 静默跳过：{symbols:?}"
    );

    let first_hit = TempDir::new("glob-first-candidate");
    first_hit.write("src/lib.rs", "mod inner;\npub mod a;\n");
    first_hit.write("src/inner.rs", "pub fn root_f() {}\n");
    first_hit.write("src/a.rs", "mod inner;\npub use self::inner::*;\n");
    first_hit.write("src/a/inner.rs", "pub fn cur_f() {}\n");
    let symbols = extract_crate(first_hit.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "cur_f").visibility,
        Visibility::External,
        "当前模块候选命中即返"
    );
    assert_eq!(
        find(&symbols, "root_f").visibility,
        Visibility::CrateOnly,
        "crate 根同名模块未被命中"
    );
}

/// 正向（DD4）：`declared_pub` 后提升只提 `pub` ∧ 非 test 的 `CrateOnly` 符号——
/// `pub fn` 升 `External`、`pub(crate) fn` 维持 `CrateOnly`、`TestOnly` 不被提升。
#[test]
fn declared_pub后提升区分pub与pub_crate() {
    let temp = TempDir::new("declared-pub-promotion");
    temp.write("src/lib.rs", "mod inner;\npub use inner::*;\n");
    temp.write(
        "src/inner.rs",
        concat!(
            "pub fn a() {}\n",
            "pub(crate) fn b() {}\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    pub fn t() {}\n",
            "}\n",
        ),
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "a").visibility,
        Visibility::External,
        "可达模块里的 `pub fn` 后提升 External"
    );
    assert_eq!(
        find(&symbols, "b").visibility,
        Visibility::CrateOnly,
        "`pub(crate)` 不在 `declared_pub` ⇒ 维持 CrateOnly"
    );
    assert_eq!(
        find(&symbols, "t").visibility,
        Visibility::TestOnly,
        "`TestOnly` 符号不被后提升"
    );
}

/// 边界（DD4）：`declared_pub` 六类入表点（struct / type / enum / trait / 自由 fn /
/// inherent impl 方法）后提升；trait impl 方法与 trait 自身方法不登记（由 trait 符号后提升 +
/// owner 传播出线）；已是 `External` 的符号只升不降。
#[test]
fn declared_pub五类入表点与只升不降() {
    let temp = TempDir::new("declared-pub-sites");
    temp.write(
        "src/lib.rs",
        "pub mod open;\nmod inner;\npub use inner::*;\n",
    );
    temp.write("src/open.rs", "pub fn already() {}\n");
    temp.write(
        "src/inner.rs",
        concat!(
            "pub struct S;\n",
            "pub enum E {\n",
            "    A,\n",
            "}\n",
            "pub trait T {\n",
            "    fn own(&self);\n",
            "}\n",
            "impl T for S {\n",
            "    fn own(&self) {}\n",
            "}\n",
            "impl S {\n",
            "    pub fn m(&self) {}\n",
            "}\n",
            "pub fn f() {}\n",
        ),
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "already").visibility,
        Visibility::External,
        "已是 External 的符号保持 External（只升不降）"
    );
    for name in ["S", "E", "T", "m", "f"] {
        assert_eq!(
            find(&symbols, name).visibility,
            Visibility::External,
            "五类入表点 `{name}` 经后提升 External"
        );
    }
    assert_eq!(
        owned(&symbols, "T", "own")[0].visibility,
        Visibility::External,
        "trait 自身方法不由自身登记，随 trait 符号后提升 + owner 传播出线"
    );
    assert_eq!(
        owned(&symbols, "S", "own")[0].visibility,
        Visibility::External,
        "trait impl 方法随实现类型的 owner 传播出线"
    );
    assert_eq!(symbols.len(), 8, "零增删符号：{symbols:?}");

    let source = include_str!("rust.rs");
    assert_eq!(
        source
            .matches("mark_declared_pub(collected, index, module,")
            .count(),
        6,
        "六类入表点各一处登记（struct / type / trait / enum / fn / inherent impl 方法）"
    );
    assert!(
        source.contains("if trait_name.is_none() {"),
        "trait impl 方法不登记 `declared_pub`（只有 inherent impl 方法登记）"
    );
}

/// 边界（DD4）：`TraitInfo` 快照在 `expand_inherited` **之前**刷新——私有模块内 trait 经
/// glob 边后提升为 `External` 后，supertrait 克隆出的继承成员同批拿 `External`（不掉回
/// `CrateOnly`）。
#[test]
fn trait快照在expand_inherited之前刷新() {
    let temp = TempDir::new("trait-snapshot-refresh");
    temp.write("src/lib.rs", "mod inner;\npub use inner::*;\n");
    temp.write(
        "src/inner.rs",
        concat!(
            "pub trait Base {\n",
            "    fn m(&self);\n",
            "    fn d(&self) -> bool {\n",
            "        true\n",
            "    }\n",
            "}\n",
            "pub trait Derived: Base {\n",
            "    fn own(&self);\n",
            "}\n",
        ),
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "Base").visibility,
        Visibility::External,
        "trait 符号经 `declared_pub` 后提升 External"
    );
    assert_eq!(
        find(&symbols, "Derived").visibility,
        Visibility::External,
        "派生 trait 符号后提升 External"
    );
    for name in ["m", "d"] {
        let inherited = owned(&symbols, "Derived", name);
        assert_eq!(
            inherited.len(),
            1,
            "supertrait 成员克隆为派生 trait 成员（`{name}`）：{symbols:?}"
        );
        assert_eq!(
            inherited[0].visibility,
            Visibility::External,
            "继承成员按刷新后的 `TraitInfo.visibility` 判（`{name}` 不掉回 CrateOnly）"
        );
    }
}

/// 异常（DD9）：`extract_file` 不跑 `resolve_glob_reachability`——私有内联 `mod` 的 `pub` 符号
/// 保持 `CrateOnly`（不被后提升误提）；`extract_crate` 同源内联 `mod` 亦 `CrateOnly`。
#[test]
fn extract_file不跑后提升() {
    let source = "mod secret {\n    pub fn f() {}\n}\n";
    let from_file = extract_file("src/lib.rs", source, "x");
    assert_eq!(
        find(&from_file, "f").visibility,
        Visibility::CrateOnly,
        "`extract_file` 无模块树 ⇒ 不做 `declared_pub` 后提升"
    );

    let temp = TempDir::new("extract-file-no-promotion");
    temp.write("src/lib.rs", source);
    let from_crate = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&from_crate, "f").visibility,
        Visibility::CrateOnly,
        "对照：`extract_crate` 的私有内联 `mod` 同样 CrateOnly（两侧同口径）"
    );
}

/// 边界（AC-1）：`extract_crate` 的 `entry` / `boundaries` 边界——空 `entry` 零符号；
/// 空数组 / 单元素（不命中）/ 超大列表对符号集零漂移、零 panic。
#[test]
fn extract_crate参数边界_entry与boundaries() {
    let temp = TempDir::new("crate-param-boundary");
    temp.write("src/lib.rs", "pub mod a;\npub fn top() {}\n");
    temp.write("src/a.rs", "pub fn f() {}\n");
    let baseline = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(baseline.len(), 2, "基线两条声明：{baseline:?}");

    let single = vec!["src/other.rs".to_owned()];
    assert_eq!(
        extract_crate(temp.root(), "src/lib.rs", &single),
        baseline,
        "单元素边界不命中 ⇒ 符号集不漂移"
    );

    let huge: Vec<String> = (0..500)
        .map(|index| format!("src/ghost{index}.rs"))
        .collect();
    assert_eq!(
        extract_crate(temp.root(), "src/lib.rs", &huge),
        baseline,
        "超大边界列表零 panic、对符号集零漂移"
    );

    assert!(
        extract_crate(temp.root(), "", &[]).is_empty(),
        "`entry = \"\"` 零符号零 panic"
    );
}

/// 边界（AC-2）：`extract_file` 的源文本与形参边界——空源零符号；含 `\\0` / emoji 的源零
/// panic、不猜符号；语法错源零符号；`file` 形态只影响 `file` 字段；`crate_name` 为 `""` /
/// 含 emoji 不改符号集。
#[test]
fn extract_file源文本边界_空源与特殊字符() {
    assert!(
        extract_file("src/lib.rs", "", "x").is_empty(),
        "空源零符号零 panic"
    );

    let weird = "pub fn f() {}\n// \u{0} 🚀 零字节与 emoji 同行\n";
    let symbols = extract_file("src/lib.rs", weird, "x");
    assert!(
        symbols.is_empty() || symbols.iter().all(|symbol| symbol.name == "f"),
        "含零字节 / emoji 的源零 panic、不猜符号：{symbols:?}"
    );

    assert!(
        extract_file("src/lib.rs", "pub fn f( {\n", "x").is_empty(),
        "语法错源不猜符号"
    );

    let located = extract_file("crates/x/src/op.rs", "pub fn f() {}\n", "x");
    assert_eq!(located.len(), 1, "一条函数：{located:?}");
    assert_eq!(
        located[0].file, "crates/x/src/op.rs",
        "`file` 形参逐字落 `ApiSymbol.file`（形态只影响该字段）"
    );

    for crate_name in ["", "emoji🎯crate"] {
        assert_eq!(
            extract_file("crates/x/src/op.rs", "pub fn f() {}\n", crate_name),
            located,
            "`crate_name`（{crate_name:?}）不改符号集"
        );
    }
}

/// 边界（DD2）：路径段边界的异常形态（超长段 > 1000 字符、巨大段数、余段空）在
/// `modules.contains_key` 不命中即静默跳过，零 panic、零 finding。
#[test]
fn glob路径段边界_超长段与巨大段数() {
    let long_segment = "a".repeat(1001);
    let deep_segments = vec!["m"; 300].join("::");
    let temp = TempDir::new("glob-segment-boundary");
    temp.write(
        "src/lib.rs",
        &format!(
            "pub use {long_segment}::*;\npub use {deep_segments}::*;\npub use crate::*;\npub use self::*;\npub fn top() {{}}\n"
        ),
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        symbols.len(),
        1,
        "超长段 / 巨大段数 / 余段空均静默跳过：{symbols:?}"
    );
    assert_eq!(
        find(&symbols, "top").visibility,
        Visibility::External,
        "其余符号集不受影响"
    );
}

/// 边界（DD1）：`flatten_use_tree` 的 `UseTree::Glob` 分支带空 `stack` 守卫——空 `stack`
/// 不 push 空段（源码锚），余段空的 glob 形态行为面零 panic、零 glob 事实。
#[test]
fn flatten_use_tree空stack守卫() {
    let source = include_str!("rust.rs");
    let glob_start = source
        .find("syn::UseTree::Glob")
        .expect("`UseTree::Glob` 分支在案");
    let glob_branch = &source[glob_start..glob_start + 200];
    assert!(
        glob_branch.contains("if !stack.is_empty()"),
        "空 `stack` 不 push 空段：{glob_branch}"
    );
    assert!(
        glob_branch.contains("globs.push(stack.clone())"),
        "非空 `stack` 记完整路径段（不再只留末段名）：{glob_branch}"
    );

    let temp = TempDir::new("glob-empty-stack");
    temp.write(
        "src/lib.rs",
        "pub use crate::*;\npub use self::*;\npub use super::*;\npub fn top() {}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        symbols.len(),
        1,
        "余段空的 glob 不成事实、零 panic：{symbols:?}"
    );
}

/// 边界：枚举全值覆盖——`GlobClaim::{Unique, Conflict}`（唯一来源可查 / 两 glob 同名不同
/// index 冲突不登记）、`AliasTarget::Indexed`（Name 叶命中 symbols 下标）、
/// `ApiSymbolKind` 四值、`Visibility` 三值（`Unused` 在 `rust.rs` 零产出）。
#[test]
fn 枚举全值覆盖_GlobClaim与ApiSymbolKind() {
    let temp = TempDir::new("glob-claim-enum");
    temp.write(
        "src/lib.rs",
        concat!(
            "mod a;\n",
            "mod b;\n",
            "pub use a::*;\n",
            "pub use b::*;\n",
            "pub use crate::f;\n",
            "pub use crate::f as alias_f;\n",
            "pub use crate::S;\n",
        ),
    );
    temp.write(
        "src/a.rs",
        concat!(
            "pub struct S;\n",
            "pub enum E {\n",
            "    X,\n",
            "}\n",
            "pub trait T {\n",
            "    fn m(&self);\n",
            "}\n",
            "pub fn f() {}\n",
        ),
    );
    temp.write("src/b.rs", "pub struct S;\npub fn g() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);

    let alias = find(&symbols, "alias_f");
    assert_eq!(
        alias.visibility,
        Visibility::External,
        "`GlobClaim::Unique` 命中 ⇒ 克隆 External"
    );
    assert_eq!(alias.kind, ApiSymbolKind::Function, "别名形态随目标");
    assert_eq!(
        count_named(&symbols, "S"),
        2,
        "`GlobClaim::Conflict` 不登记：`pub use crate::S;` 静默跳过、零伪造符号：{symbols:?}"
    );
    let kinds: Vec<ApiSymbolKind> = symbols.iter().map(|symbol| symbol.kind).collect();
    for kind in [
        ApiSymbolKind::Type,
        ApiSymbolKind::Enum,
        ApiSymbolKind::Trait,
        ApiSymbolKind::Function,
    ] {
        assert!(
            kinds.contains(&kind),
            "`ApiSymbolKind::{kind:?}` 在符号集里（四值封闭）：{kinds:?}"
        );
    }
    assert!(
        symbols
            .iter()
            .all(|symbol| symbol.visibility != Visibility::Unused),
        "`rust.rs` 零产出 `Unused`"
    );
    assert!(
        symbols
            .iter()
            .any(|symbol| symbol.visibility == Visibility::External),
        "`Visibility::External` 有产出点：{symbols:?}"
    );
    assert_eq!(symbols.len(), 8, "冲突零符号、其余照常：{symbols:?}");
}

/// 正向（DD5）：exports 展开 glob 覆盖全 kind（`struct` / `enum` / `trait` / `fn` 不按
/// `kind` 过滤）；链式 `pub use crate::f as g;` 克隆物化，签名与 `f` 逐项一致。
#[test]
fn exports展开glob全kind() {
    let temp = TempDir::new("glob-all-kinds");
    temp.write(
        "src/lib.rs",
        concat!(
            "mod a;\n",
            "pub use a::*;\n",
            "pub use crate::{S as SA, E as EA, T as TA, f as g};\n",
        ),
    );
    temp.write(
        "src/a.rs",
        concat!(
            "pub struct S;\n",
            "pub enum E {\n",
            "    X,\n",
            "}\n",
            "pub trait T {\n",
            "    fn m(&self);\n",
            "}\n",
            "pub fn f(input: &str) -> String {\n",
            "    String::new()\n",
            "}\n",
        ),
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let f = find(&symbols, "f");
    for (alias, kind) in [
        ("SA", ApiSymbolKind::Type),
        ("EA", ApiSymbolKind::Enum),
        ("TA", ApiSymbolKind::Trait),
        ("g", ApiSymbolKind::Function),
    ] {
        let cloned = find(&symbols, alias);
        assert_eq!(
            cloned.kind, kind,
            "`{alias}` 形态随目标（glob 展开含全 kind）"
        );
        assert_eq!(
            cloned.visibility,
            Visibility::External,
            "`{alias}` 可见性随父侧"
        );
        assert_eq!(cloned.file, "src/a.rs", "`{alias}` 指回定义文件");
    }
    let g = find(&symbols, "g");
    assert_eq!(g.params, f.params, "链式克隆的参数与 `f` 一致");
    assert_eq!(g.returns, f.returns, "链式克隆的返回与 `f` 一致");
    assert_eq!(g.line, f.line, "链式克隆的行号指回定义处");
}

/// 正向（DD5 / AC-2 delta 场景）：根 glob 展开把生成物内的名字放进根 exports，另一模块
/// 的链式 Name 叶 `pub use crate::CheckConfig;` 因此可解——目标原地升级 `External`、
/// 符号恰 1 条。
#[test]
fn 根glob接通链式Name叶() {
    let temp = TempDir::new("glob-chain-name-leaf");
    temp.write(
        "src/lib.rs",
        "#[path = \"lib.i.rs\"]\nmod api_gen;\npub use api_gen::*;\npub mod child;\n",
    );
    temp.write(
        "src/lib.i.rs",
        "pub struct CheckConfig;\npub fn file_stem(input: &str) -> String {\n    String::new()\n}\n",
    );
    temp.write("src/child.rs", "pub use crate::CheckConfig;\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        count_named(&symbols, "CheckConfig"),
        1,
        "Name 叶原地升级不出副本：{symbols:?}"
    );
    let config = find(&symbols, "CheckConfig");
    assert_eq!(
        config.visibility,
        Visibility::External,
        "根 glob 收 `(\"\", \"CheckConfig\")` ⇒ 链式 Name 叶命中并原地升级"
    );
    assert_eq!(config.file, "src/lib.i.rs", "`file` 保持定义处");
    assert_eq!(config.kind, ApiSymbolKind::Type, "形态保持定义处");
    assert_eq!(
        find(&symbols, "file_stem").visibility,
        Visibility::External,
        "`api_gen` 经 glob 边出线 ⇒ 其 `pub` 符号后提升"
    );
}

/// 正向（DD5 / AC-2 真实形态）：`drift::config::{CheckConfig, IgnoreRule}` 与
/// `drift::report::ArchiDriftKind` 的链式 Name 叶形态——三目标命中并原地升级为
/// `External`，各恰 1 条符号、`file` / `line` 保持定义处。
#[test]
fn 新链式Name叶三目标可解() {
    let temp = TempDir::new("glob-chain-three-targets");
    temp.write(
        "src/lib.rs",
        "#[path = \"lib.i.rs\"]\nmod api_gen;\npub use api_gen::*;\npub mod config;\npub mod report;\n",
    );
    let generated = "pub struct CheckConfig;\npub struct IgnoreRule;\npub enum ArchiDriftKind {\n    NoPath,\n}\n";
    temp.write("src/lib.i.rs", generated);
    temp.write(
        "src/config.rs",
        "pub use crate::{CheckConfig, IgnoreRule};\n",
    );
    temp.write("src/report.rs", "pub use crate::ArchiDriftKind;\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    for (name, needle, kind) in [
        (
            "CheckConfig",
            "pub struct CheckConfig;",
            ApiSymbolKind::Type,
        ),
        ("IgnoreRule", "pub struct IgnoreRule;", ApiSymbolKind::Type),
        (
            "ArchiDriftKind",
            "pub enum ArchiDriftKind {",
            ApiSymbolKind::Enum,
        ),
    ] {
        assert_eq!(
            count_named(&symbols, name),
            1,
            "`{name}` 原地升级不出副本：{symbols:?}"
        );
        let symbol = find(&symbols, name);
        assert_eq!(
            symbol.visibility,
            Visibility::External,
            "`{name}` 的链式 Name 叶命中 ⇒ External"
        );
        assert_eq!(symbol.file, "src/lib.i.rs", "`{name}` 的 `file` 保持定义处");
        assert_eq!(
            symbol.line,
            line_at(generated, needle),
            "`{name}` 的 `line` 保持定义处"
        );
        assert_eq!(symbol.kind, kind, "`{name}` 形态保持定义处");
    }
}

/// 边界（DD5）：显式声明压 glob——根 `pub fn f() {}` 占住 `("", "f")`，glob 展开跳过该名，
/// 别名解析取 direct 下标（`file` 指根文件而非 glob 来源）；其余名字照常展开。
#[test]
fn 显式声明压glob() {
    let temp = TempDir::new("glob-explicit-wins");
    temp.write(
        "src/lib.rs",
        concat!(
            "pub fn f() {}\n",
            "mod a;\n",
            "pub use a::*;\n",
            "pub use crate::f as root_f;\n",
        ),
    );
    temp.write("src/a.rs", "pub fn f() {}\npub fn g() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        count_named(&symbols, "f"),
        2,
        "两处声明各一条、零同名副本：{symbols:?}"
    );
    assert_eq!(
        find(&symbols, "root_f").file,
        "src/lib.rs",
        "别名解析取 direct 下标（显式压 glob），不是 `src/a.rs` 的 glob 来源"
    );
    assert_eq!(
        find_in_file(&symbols, "src/a.rs", "g").visibility,
        Visibility::External,
        "`g` 正常展开（glob 边让 `a` 出线）"
    );
    assert_eq!(
        find_in_file(&symbols, "src/a.rs", "f").visibility,
        Visibility::External,
        "`f`（glob 来源模块内）经后提升 External"
    );
}

/// 边界（DD5）：具名 `pub use` 压 glob——`pub use b::x;` 占住 `("", "x")`（显式表先于
/// glob 侧表），链式 `pub use crate::x as y;` 克隆的签名取 `b::x` 而非 glob 来源的 `a::x`。
#[test]
fn 具名pub_use压glob() {
    let temp = TempDir::new("glob-named-wins");
    temp.write(
        "src/lib.rs",
        concat!(
            "mod a;\n",
            "mod b;\n",
            "pub use a::*;\n",
            "pub use b::x;\n",
            "pub use crate::x as y;\n",
        ),
    );
    temp.write("src/a.rs", "pub fn x() {}\n");
    temp.write(
        "src/b.rs",
        "pub fn x(input: &str) -> String {\n    String::new()\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(count_named(&symbols, "x"), 2, "两处声明各一条：{symbols:?}");
    let target = find_in_file(&symbols, "src/b.rs", "x");
    let alias = find(&symbols, "y");
    assert_eq!(
        alias.params, target.params,
        "lookup 先显式表：`y` 的参数取 `b::x`"
    );
    assert_eq!(alias.returns, target.returns, "`y` 的返回取 `b::x`");
    assert_eq!(alias.file, "src/b.rs", "`y` 指回 `b::x` 的定义文件");
    assert_eq!(
        alias.visibility,
        Visibility::External,
        "克隆物化的别名 External"
    );
}

/// 异常（DD5）：`GlobClaim::Conflict`——两条 glob 同名不同 index 不登记，后续
/// `pub use crate::x;` 静默跳过（零符号、零 panic）；其余名字照常展开。
#[test]
fn 两glob同名不同index记冲突() {
    let temp = TempDir::new("glob-claim-conflict");
    temp.write(
        "src/lib.rs",
        concat!(
            "mod a;\n",
            "mod b;\n",
            "pub use a::*;\n",
            "pub use b::*;\n",
            "pub use crate::x;\n",
            "pub use crate::y as y_alias;\n",
        ),
    );
    temp.write("src/a.rs", "pub fn x() {}\npub fn y() {}\n");
    temp.write("src/b.rs", "pub fn x() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        count_named(&symbols, "x"),
        2,
        "冲突不登记 ⇒ 零伪造符号、零别名副本：{symbols:?}"
    );
    assert_eq!(
        find(&symbols, "y_alias").visibility,
        Visibility::External,
        "其余名字照常展开（`y_alias` 可解）"
    );
    assert_eq!(symbols.len(), 4, "两处 `x` + `y` + `y_alias`：{symbols:?}");
}

/// 边界（DD5）：两条 glob 边指向同一目标模块（同一模块重复 `pub use a::*;`）⇒ 侧表保持
/// `Unique(index)`、不判 `Conflict`；名字只展开一次、无重复符号。
#[test]
fn 两glob同名同index幂等() {
    let temp = TempDir::new("glob-claim-idempotent");
    temp.write(
        "src/lib.rs",
        concat!(
            "mod a;\n",
            "pub use a::*;\n",
            "pub use a::*;\n",
            "pub use crate::S as S2;\n",
        ),
    );
    temp.write("src/a.rs", "pub struct S;\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(count_named(&symbols, "S"), 1, "名字只展开一次：{symbols:?}");
    let alias = find(&symbols, "S2");
    assert_eq!(
        alias.visibility,
        Visibility::External,
        "同 index 不判 `Conflict` ⇒ 别名可解"
    );
    assert_eq!(alias.kind, ApiSymbolKind::Type, "形态随目标");
    assert_eq!(symbols.len(), 2, "零重复符号：{symbols:?}");
}

/// 正向（DD5）：多趟不动点——glob of glob（`a → b → c`）逐轮收敛后根 exports 含 `c` 的
/// `f`，链式 `pub use crate::f as g;` 可解；互 glob 的环收敛、零 panic、不无限循环。
#[test]
fn glob_of_glob多趟收敛与环收敛() {
    let temp = TempDir::new("glob-fixed-point");
    temp.write(
        "src/lib.rs",
        concat!(
            "mod a;\n",
            "mod b;\n",
            "mod c;\n",
            "pub use a::*;\n",
            "pub use crate::f as g;\n",
        ),
    );
    temp.write("src/a.rs", "pub use b::*;\n");
    temp.write("src/b.rs", "pub use c::*;\n");
    temp.write(
        "src/c.rs",
        "pub fn f(input: &str) -> String {\n    String::new()\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    let f = find(&symbols, "f");
    let g = find(&symbols, "g");
    assert_eq!(
        g.visibility,
        Visibility::External,
        "多轮收敛后根 exports 含 `f` ⇒ `g` 可解"
    );
    assert_eq!(g.file, "src/c.rs", "`g` 指回 `c.rs` 的定义处");
    assert_eq!(g.params, f.params, "`g` 的参数与 `f` 一致");
    assert_eq!(count_named(&symbols, "f"), 1, "零同名副本：{symbols:?}");
    assert_eq!(symbols.len(), 2, "零伪造符号：{symbols:?}");

    let ring = TempDir::new("glob-ring");
    ring.write("src/lib.rs", "pub mod a;\npub mod b;\n");
    ring.write("src/a.rs", "pub use crate::b::x;\n");
    ring.write("src/b.rs", "pub use crate::a::x;\n");
    assert!(
        extract_crate(ring.root(), "src/lib.rs", &[]).is_empty(),
        "互 glob 的环收敛且零伪造符号"
    );
}

/// 边界（DD5）：`lookup_alias_target` 不做递归回退——`a` 的 fact 不可解析时，根对
/// `a::f` 的链式别名不物化（exports 表由不动点自己长全，不按名递归查）。
#[test]
fn lookup无递归回退() {
    let temp = TempDir::new("lookup-no-recursion");
    temp.write("src/lib.rs", "mod a;\npub use a::f as g;\n");
    temp.write("src/a.rs", "pub use ghost::f;\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert!(
        symbols.iter().all(|symbol| symbol.name != "g"),
        "不可递归回退 ⇒ `g` 不物化、零 panic：{symbols:?}"
    );
    assert!(symbols.is_empty(), "零伪造符号：{symbols:?}");
}

/// 正向（DD6 / AC-2）：`pub use ask::validate;`（`Name` 叶）按路径解析命中并**原地**升级——
/// 符号恰 1 条、`visibility` 由 `CrateOnly` 变 `External`、其余字段保持定义处；同时把该
/// 下标登记进父 exports 供链式 fact 继续查。
#[test]
fn Name叶原地升级不克隆() {
    let temp = TempDir::new("name-leaf-in-place");
    let target_source = "pub fn validate(input: &str) -> String {\n    String::new()\n}\n";
    temp.write(
        "src/lib.rs",
        concat!(
            "mod ask;\n",
            "pub use ask::validate;\n",
            "pub use crate::validate as ask_validate;\n",
        ),
    );
    temp.write("src/ask.rs", target_source);
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        count_named(&symbols, "validate"),
        1,
        "`Name` 叶原地升级、零同名副本：{symbols:?}"
    );
    let validate = find(&symbols, "validate");
    assert_eq!(
        validate.visibility,
        Visibility::External,
        "原地重设 `visibility`（三判定）"
    );
    assert_eq!(validate.file, "src/ask.rs", "`file` 保持定义处");
    assert_eq!(
        validate.line,
        line_at(target_source, "pub fn validate"),
        "`line` 保持定义处"
    );
    assert_eq!(validate.kind, ApiSymbolKind::Function, "`kind` 保持定义处");
    assert_eq!(validate.owner, None, "`owner` 保持定义处");
    assert_eq!(validate.params.len(), 1, "`params` 保持定义处");
    assert_eq!(
        validate.returns,
        ApiType::OwnedString,
        "`returns` 保持定义处"
    );

    let chained = find(&symbols, "ask_validate");
    assert_eq!(
        chained.params, validate.params,
        "父 exports 收到该下标 ⇒ 链式 fact 继续查得到目标"
    );
    assert_eq!(chained.file, "src/ask.rs", "链式别名指回定义处");
    assert_eq!(symbols.len(), 2, "只多一条链式克隆：{symbols:?}");
}

/// 回归（DD6）：`Name` + `Rename` 共存夹具——`validate` 恰 1 条（原地升级）、`flow_run`
/// 恰 1 条（克隆物化），`symbols.len() == 3` 的既有锚不破。
#[test]
fn Name与Rename共存符号数不变() {
    let temp = TempDir::new("name-rename-coexist");
    temp.write(
        "src/lib.rs",
        concat!(
            "mod ask;\n",
            "pub use ask::validate;\n",
            "pub use ask::run as flow_run;\n",
        ),
    );
    temp.write(
        "src/ask.rs",
        "pub fn validate(input: &str) -> String {\n    String::new()\n}\npub fn run() {}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(count_named(&symbols, "validate"), 1, "`Name` 叶零副本");
    assert_eq!(
        count_named(&symbols, "flow_run"),
        1,
        "`Rename` 叶恰一条克隆"
    );
    assert_eq!(count_named(&symbols, "run"), 1, "目标符号自身仍在案");
    assert_eq!(
        symbols.len(),
        3,
        "符号数不变（2 声明 + 1 克隆）：{symbols:?}"
    );
    assert_eq!(
        find(&symbols, "validate").visibility,
        Visibility::External,
        "`Name` 叶原地升级"
    );
    assert_eq!(
        find(&symbols, "flow_run").visibility,
        Visibility::External,
        "`Rename` 叶克隆物化"
    );
}

/// 异常（AC-2）：同名符号不再按名误升——两个私有模块各含 `pub fn run() {}`，根只写
/// `pub use a::run;` ⇒ 只有 `a::run` 原地升 `External`，`b::run` 维持 `CrateOnly`。
#[test]
fn 同名符号不再按名误升() {
    let temp = TempDir::new("no-upgrade-by-name");
    temp.write("src/lib.rs", "mod a;\nmod b;\npub use a::run;\n");
    temp.write("src/a.rs", "pub fn run() {}\n");
    temp.write("src/b.rs", "pub fn run() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        count_named(&symbols, "run"),
        2,
        "两处同名声明各一条：{symbols:?}"
    );
    assert_eq!(
        find_in_file(&symbols, "src/a.rs", "run").visibility,
        Visibility::External,
        "被 `pub use` 指到的 `a::run` 原地升 External"
    );
    assert_eq!(
        find_in_file(&symbols, "src/b.rs", "run").visibility,
        Visibility::CrateOnly,
        "同名但未被指向的 `b::run` 维持 CrateOnly（不再按名全局误升）"
    );
}

/// 边界（DD6）：私有内联 / 私有文件 / 私有目录三形态的 `pub use crate::ask::validate;`
/// （`Name` 叶）⇒ 目标原地 `CrateOnly`（`public && module.reachable` 不成立）。
#[test]
fn 私有模块里的pub_use降为crateonly() {
    let inline = TempDir::new("name-leaf-private-inline");
    inline.write(
        "src/lib.rs",
        "pub mod ask;\nmod facade {\n    pub use crate::ask::validate;\n}\n",
    );
    inline.write("src/ask.rs", "pub fn validate() {}\n");
    let inline_symbols = extract_crate(inline.root(), "src/lib.rs", &[]);
    assert_eq!(
        count_named(&inline_symbols, "validate"),
        1,
        "原地升级不克隆：{inline_symbols:?}"
    );
    assert_eq!(
        find(&inline_symbols, "validate").visibility,
        Visibility::CrateOnly,
        "私有内联模块内的 `pub use` ⇒ 目标降 CrateOnly"
    );

    let file_mod = TempDir::new("name-leaf-private-file");
    file_mod.write("src/lib.rs", "pub mod ask;\nmod facade;\n");
    file_mod.write("src/ask.rs", "pub fn validate() {}\n");
    file_mod.write("src/facade.rs", "pub use crate::ask::validate;\n");
    assert_eq!(
        find(
            &extract_crate(file_mod.root(), "src/lib.rs", &[]),
            "validate"
        )
        .visibility,
        Visibility::CrateOnly,
        "私有文件模块内的 `pub use` ⇒ 目标降 CrateOnly"
    );

    let dir_mod = TempDir::new("name-leaf-private-dir");
    dir_mod.write("src/lib.rs", "pub mod ask;\nmod facade;\n");
    dir_mod.write("src/ask.rs", "pub fn validate() {}\n");
    dir_mod.write("src/facade/mod.rs", "pub use crate::ask::validate;\n");
    assert_eq!(
        find(
            &extract_crate(dir_mod.root(), "src/lib.rs", &[]),
            "validate"
        )
        .visibility,
        Visibility::CrateOnly,
        "私有目录模块内的 `pub use` ⇒ 目标降 CrateOnly"
    );
}

/// 边界（DD6）：`#[cfg(test)]` 子树里的 `pub use super::f;`（`Name` 叶）⇒ 目标原地
/// `TestOnly`（不 push 副本），`apiMissing` 的存在性判定因此看不见它。
#[test]
fn cfg_test的Name叶落testonly() {
    let temp = TempDir::new("name-leaf-cfg-test");
    temp.write(
        "src/lib.rs",
        concat!(
            "pub fn f() {}\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    pub use super::f;\n",
            "}\n",
        ),
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        count_named(&symbols, "f"),
        1,
        "`Name` 叶不 push 副本：{symbols:?}"
    );
    assert_eq!(
        find(&symbols, "f").visibility,
        Visibility::TestOnly,
        "`#[cfg(test)]` 的 `Name` 叶把目标原地降 TestOnly"
    );
    assert_eq!(symbols.len(), 1, "零多余符号：{symbols:?}");
}

/// 边界（DD1）：`pub(crate) use`（`Name` 叶与 `Rename` 叶两形态）不登记——只收 `pub` 的
/// use 项；反证同模块的 `pub use` 照常原地升级。
#[test]
fn pubcrate_use不登记glob与use事实() {
    let temp = TempDir::new("pubcrate-use-not-collected");
    temp.write(
        "src/lib.rs",
        concat!(
            "mod ask;\n",
            "pub(crate) use ask::validate;\n",
            "pub(crate) use ask::run as v;\n",
            "pub use ask::run;\n",
        ),
    );
    temp.write("src/ask.rs", "pub fn validate() {}\npub fn run() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert!(
        symbols.iter().all(|symbol| symbol.name != "v"),
        "`pub(crate) use … as` 不登记别名：{:?}",
        symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    assert_eq!(
        find(&symbols, "validate").visibility,
        Visibility::CrateOnly,
        "`pub(crate) use` 的 `Name` 叶不参与解析"
    );
    assert_eq!(
        find(&symbols, "run").visibility,
        Visibility::External,
        "反证：同模块的 `pub use` 照常原地升级"
    );
}

/// 异常（DD5 设计留白）：`pub use a;` 的目标是 `mod` 不是符号——`a` 在 `symbols` 查不到
/// ⇒ lookup 返回 `None`、零新符号、零 finding、零 panic，其余符号不受影响。
#[test]
fn 目标为mod的pub_use静默跳过() {
    let temp = TempDir::new("name-leaf-mod-target");
    temp.write("src/lib.rs", "pub mod a {}\npub use a;\npub fn top() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(symbols.len(), 1, "目标为 `mod` 静默跳过：{symbols:?}");
    assert_eq!(symbols[0].name, "top", "其余符号集不受影响");
}

/// 边界（DD5 / Q1）：`Name` 叶命中边界名字表（`AliasTarget::Boundary`）——无 `symbols`
/// 下标可原地改 ⇒ 记 `resolved` 后静默跳过（不 push 副本、不并入父导出集）；同夹具的
/// `Rename` 叶（`as ask_validate`）仍物化（对照）。
#[test]
fn 边界符号命中静默跳过() {
    let temp = TempDir::new("name-leaf-boundary-skip");
    temp.write(
        "src/lib.rs",
        "pub mod child;\npub use child::validate;\npub use child::validate as ask_validate;\n",
    );
    temp.write("src/child.rs", "pub fn validate() {}\n");
    let boundaries = vec!["src/child.rs".to_owned()];
    let symbols = extract_crate(temp.root(), "src/lib.rs", &boundaries);
    assert!(
        symbols.iter().all(|symbol| symbol.name != "validate"),
        "边界符号不并入父导出集：{:?}",
        symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    let alias = find(&symbols, "ask_validate");
    assert_eq!(
        alias.visibility,
        Visibility::External,
        "对照：`Rename` 叶仍以边界符号物化"
    );
    assert_eq!(alias.file, "src/child.rs", "`file` 指回边界文件定义处");
    assert_eq!(symbols.len(), 1, "`Name` 叶零副本：{symbols:?}");
}

/// 边界（DD5 / DD6）：链式 `Name` 叶两跳可解（`a::f` ← `b` ← 根）且 `f` 恰 1 条
/// `External`；互指环（两模块互相 `pub use` 同名）在不动点里收敛——零 panic、零无限循环、
/// 零伪造符号。
#[test]
fn 链式Name叶两跳与环收敛() {
    let chain = TempDir::new("name-leaf-chain");
    chain.write("src/lib.rs", "pub mod a;\npub mod b;\npub use b::f;\n");
    chain.write("src/a.rs", "pub fn f() {}\n");
    chain.write("src/b.rs", "pub use crate::a::f;\n");
    let symbols = extract_crate(chain.root(), "src/lib.rs", &[]);
    assert_eq!(
        count_named(&symbols, "f"),
        1,
        "两跳链只升目标、不克隆：{symbols:?}"
    );
    assert_eq!(
        find(&symbols, "f").visibility,
        Visibility::External,
        "链式 `Name` 叶经 exports 登记接通 ⇒ External"
    );
    assert_eq!(find(&symbols, "f").file, "src/a.rs", "`file` 仍指定义处");
    assert_eq!(symbols.len(), 1, "零伪造符号：{symbols:?}");

    let ring = TempDir::new("name-leaf-ring");
    ring.write("src/lib.rs", "pub mod a;\npub mod b;\n");
    ring.write("src/a.rs", "pub fn x() {}\npub use crate::b::x;\n");
    ring.write("src/b.rs", "pub use crate::a::x;\n");
    let ring_symbols = extract_crate(ring.root(), "src/lib.rs", &[]);
    assert_eq!(
        count_named(&ring_symbols, "x"),
        1,
        "互指环收敛且零伪造符号：{ring_symbols:?}"
    );
    assert_eq!(
        find(&ring_symbols, "x").visibility,
        Visibility::External,
        "环收敛后目标可见性按三判定落 External"
    );
}

/// 边界（DD6）：`resolved_visibility` 三判定矩阵——`in_test` 恒 `TestOnly`；可达模块
/// → `External`；私有模块 → `CrateOnly`；`Rename` 与 `Name` 两臂同夹具对照得同一结果。
#[test]
fn 三判定矩阵与两臂同源() {
    let temp = TempDir::new("visibility-matrix");
    temp.write(
        "src/lib.rs",
        concat!(
            "pub mod base;\n",
            "pub mod open;\n",
            "mod closed;\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    pub use crate::base::h;\n",
            "    pub use crate::base::k as k_test;\n",
            "}\n",
        ),
    );
    temp.write(
        "src/base.rs",
        "pub fn f() {}\npub fn g() {}\npub fn m() {}\npub fn h() {}\npub fn k() {}\n",
    );
    temp.write("src/open.rs", "pub use crate::base::f;\n");
    temp.write(
        "src/closed.rs",
        "pub use crate::base::m;\npub use crate::base::g as g_closed;\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "f").visibility,
        Visibility::External,
        "`in_test = false ∧ public ∧ reachable` → External"
    );
    assert_eq!(
        find(&symbols, "m").visibility,
        Visibility::CrateOnly,
        "`in_test = false ∧ reachable = false` → CrateOnly（`Name` 臂）"
    );
    assert_eq!(
        find(&symbols, "g_closed").visibility,
        Visibility::CrateOnly,
        "同一私有模块的 `Rename` 臂得同一结果（单点共用）"
    );
    assert_eq!(
        find(&symbols, "h").visibility,
        Visibility::TestOnly,
        "`in_test = true` → TestOnly（`Name` 臂，无论 public / reachable）"
    );
    assert_eq!(
        find(&symbols, "k_test").visibility,
        Visibility::TestOnly,
        "同一测试子树的 `Rename` 臂得同一结果（单点共用）"
    );
}

/// 边界（DD10 ② / ③ 的行为锁）：`Name` 叶的可见性可升可降——目标原 `External` 而
/// `Name` 叶在私有模块 ⇒ 原地降 `CrateOnly`；目标原 `CrateOnly` 而 `Name` 叶在可达模块
/// ⇒ 升 `External`。
#[test]
fn Name叶可见性可升可降() {
    let temp = TempDir::new("name-leaf-downgrade-upgrade");
    temp.write(
        "src/lib.rs",
        concat!(
            "pub mod base;\n",
            "mod private_mod;\n",
            "mod hidden;\n",
            "pub use hidden::up;\n",
        ),
    );
    temp.write("src/base.rs", "pub fn down() {}\n");
    temp.write("src/private_mod.rs", "pub use crate::base::down;\n");
    temp.write("src/hidden.rs", "pub fn up() {}\n");
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "down").visibility,
        Visibility::CrateOnly,
        "目标原 External、`Name` 叶在私有模块 ⇒ 原地降 CrateOnly"
    );
    assert_eq!(
        find(&symbols, "up").visibility,
        Visibility::External,
        "目标原 CrateOnly、`Name` 叶在可达模块 ⇒ 升 External"
    );
}

/// 正向（DD7）：`propagate_owners` 在 `expand_inherited` 之后统一生效——`S` 经 `pub use`
/// 原地升 `External` 后，`owner = S` 的成员（含继承来的默认方法）变 `External`；
/// `CrateOnly` 类型名不在 `external_types`，其 owner 成员不被误升。
#[test]
fn propagate_owners在expand_inherited之后生效() {
    let temp = TempDir::new("propagate-owners-after-inherit");
    temp.write("src/lib.rs", "mod ask;\npub use ask::S;\n");
    temp.write(
        "src/ask.rs",
        concat!(
            "pub trait T {\n",
            "    fn m(&self) {}\n",
            "}\n",
            "pub struct S;\n",
            "impl T for S {}\n",
            "pub struct Other;\n",
            "impl Other {\n",
            "    pub fn om(&self) {}\n",
            "}\n",
        ),
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "S").visibility,
        Visibility::External,
        "`S` 经 `Name` 叶原地升 External"
    );
    let inherited = owned(&symbols, "S", "m");
    assert_eq!(inherited.len(), 1, "默认方法补到实现类型：{symbols:?}");
    assert_eq!(
        inherited[0].visibility,
        Visibility::External,
        "`owner = S` 的继承成员随 owner 传播出线"
    );
    assert_eq!(
        owned(&symbols, "Other", "om")[0].visibility,
        Visibility::CrateOnly,
        "`CrateOnly` 类型名不在 `external_types` ⇒ 其成员不被误升"
    );
    assert_eq!(
        owned(&symbols, "T", "m")[0].visibility,
        Visibility::CrateOnly,
        "私有模块内的 trait 自身成员不受影响（对照）"
    );
}

/// 边界（DD7）：`external_types` 排除 `Function`——`External` 的函数名不驱动 owner 传播；
/// 只有 `External ∧ kind != Function`（`Type` / `Enum` / `Trait`）才是 owner 命中源。
#[test]
fn propagate_owners排除Function() {
    let temp = TempDir::new("propagate-owners-exclude-function");
    temp.write("src/lib.rs", "pub mod a;\nmod b;\n");
    temp.write("src/a.rs", "pub struct Widget;\npub fn run() {}\n");
    temp.write(
        "src/b.rs",
        concat!(
            "pub struct run;\n",
            "impl run {\n",
            "    pub fn m(&self) {}\n",
            "}\n",
            "impl crate::a::Widget {\n",
            "    pub fn wm(&self) {}\n",
            "}\n",
        ),
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&symbols, "run").kind,
        ApiSymbolKind::Function,
        "外部名字 `run` 是函数形态"
    );
    assert_eq!(
        find(&symbols, "run").visibility,
        Visibility::External,
        "`run` 本身 External（`pub mod` 链可达）"
    );
    assert_eq!(
        owned(&symbols, "run", "m")[0].visibility,
        Visibility::CrateOnly,
        "`External ∧ Function` 不进 `external_types` ⇒ 同名 owner 的成员不被升"
    );
    assert_eq!(
        owned(&symbols, "Widget", "wm")[0].visibility,
        Visibility::External,
        "`External ∧ Type` 进 `external_types` ⇒ owner 命中源生效"
    );
}

/// 边界（DD7）：`propagate_owners` 幂等——多条 `pub use` 事实指向同一符号（重复 / 多路径
/// 命中）⇒ 重复设 `External` 无害，符号数不变、可见性仍 `External`。
#[test]
fn propagate_owners幂等() {
    let temp = TempDir::new("propagate-owners-idempotent");
    temp.write(
        "src/lib.rs",
        "mod ask;\npub use ask::S;\npub use crate::ask::S;\n",
    );
    temp.write(
        "src/ask.rs",
        "pub struct S;\nimpl S {\n    pub fn m(&self) {}\n}\n",
    );
    let symbols = extract_crate(temp.root(), "src/lib.rs", &[]);
    assert_eq!(
        count_named(&symbols, "S"),
        1,
        "重复事实不增删符号：{symbols:?}"
    );
    assert_eq!(symbols.len(), 2, "零重复符号：{symbols:?}");
    assert_eq!(
        find(&symbols, "S").visibility,
        Visibility::External,
        "多条事实命中同一 index ⇒ 仍 External"
    );
    assert_eq!(
        owned(&symbols, "S", "m")[0].visibility,
        Visibility::External,
        "owner 传播重复执行同样幂等"
    );
}

/// 回归（DD8 / AC-3）：退役符号在 `rust.rs` 源码面零命中——`upgrade_reexported` /
/// `reexported` / `collect_reexports` / `collect_glob_types` / `glob_types` / `wildcards`
/// 全零；`walk_modules` 无 `wildcards` 形参（改带 `module_path`）；`UseTree::Glob` 分支记
/// 完整 `stack` 段。
#[test]
fn 退役名在rust_rs源码面零命中() {
    let source = include_str!("rust.rs");
    for retired in [
        "upgrade_reexported",
        "collect_reexports",
        "collect_glob_types",
        "glob_types",
        "wildcards",
        "reexported",
    ] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "退役名 `{retired}` 在 `rust.rs` 零命中"
        );
    }

    let signature_start = source
        .find("fn walk_modules(")
        .expect("`walk_modules` 定义在案");
    let signature_end = source[signature_start..]
        .find(')')
        .expect("`walk_modules` 签名收口")
        + signature_start;
    let signature = &source[signature_start..signature_end];
    assert!(
        !signature.contains("wildcards"),
        "`walk_modules` 无 `wildcards` 形参：{signature}"
    );
    assert!(
        signature.contains("module_path: &str") && signature.contains("collected: &mut Collected"),
        "`walk_modules` 形参面改为带逻辑模块路径：{signature}"
    );

    let glob_start = source
        .find("syn::UseTree::Glob")
        .expect("`UseTree::Glob` 分支在案");
    let glob_branch = &source[glob_start..glob_start + 200];
    assert!(
        glob_branch.contains("globs.push(stack.clone())"),
        "glob 分支记完整 `stack` 段（不再只留末段名）：{glob_branch}"
    );
}

// ---------------------------------------------------------------------------
// 类型别名（`pub type`）与错误通道（`throw`）：C1 / C2 / DD8
// ---------------------------------------------------------------------------

/// 正向（AC-1）：顶层 `pub type Count = u32;` 产一条类型符号（`kind = Type` /
/// `face = Type` / `External` / `returns = Int` / `line` 指声明行）；同文件 `pub struct S;`
/// 与 `pub type Alias = u8;` 共存时同 `kind` 两种 `face`（kind→face 非单射）。
#[test]
fn extract_file的type别名抽取() {
    let source = "pub type Count = u32;\npub struct S;\npub type Alias = u8;\n";
    let symbols = extract(source);
    assert_eq!(symbols.len(), 3, "三条声明各一符号：{symbols:?}");

    let count = find(&symbols, "Count");
    assert_eq!(count.kind, ApiSymbolKind::Type, "`pub type` → 类型");
    assert_eq!(count.face, SymbolFace::Type, "类型别名只有类型含义");
    assert_eq!(
        count.visibility,
        Visibility::External,
        "顶层 `pub` → External"
    );
    assert_eq!(count.returns, ApiType::Int, "别名 RHS 复用 `returns`");
    assert_eq!(count.owner, None, "顶层别名无 owner");
    assert!(count.params.is_empty(), "类型别名零参数");
    assert_eq!(count.throw, None, "类型别名无错误通道");
    assert!(!count.is_async, "类型别名非异步");
    assert_eq!(
        count.line,
        line_at(source, "pub type Count"),
        "行号指向声明行"
    );
    assert_eq!(count.file, "crates/x/src/lib.rs", "定义文件如实");

    // 同 `kind = Type` 的两种 face（kind→face 非单射）
    let struct_symbol = find(&symbols, "S");
    assert_eq!(struct_symbol.kind, ApiSymbolKind::Type, "struct 同为 Type");
    assert_eq!(struct_symbol.face, SymbolFace::Both, "struct 兼有值面");
    let alias = find(&symbols, "Alias");
    assert_eq!(alias.kind, ApiSymbolKind::Type, "别名同 kind");
    assert_eq!(alias.face, SymbolFace::Type, "别名仍只 Type");
    assert_eq!(alias.returns, ApiType::Int, "`u8` → Int");
}

/// 边界（AC-1）：`pub(crate) type` → `CrateOnly`；私有 `type` 不入集；
/// `#[cfg(test)] mod` 内 → `TestOnly`；`pub(super)` / `pub(in crate::x)` 不入集（沿用既有
/// restricted 语义）；`pub mod inner;` 内 → `External`，私有内联 `mod` 与私有文件 `mod` 内
/// → `CrateOnly`。
#[test]
fn extract_file的type别名可见性四值() {
    let source = concat!(
        "pub(crate) type TCrate = u8;\n",
        "type TPrivate = u8;\n",
        "pub(super) type TSuper = u8;\n",
        "pub(in crate::x) type TIn = u8;\n",
        "mod hidden {\n    pub type H = u8;\n}\n",
        "#[cfg(test)]\nmod tests {\n    pub type TTest = u8;\n}\n",
    );
    let symbols = extract(source);
    assert_eq!(
        find(&symbols, "TCrate").visibility,
        Visibility::CrateOnly,
        "`pub(crate) type` → CrateOnly"
    );
    assert_eq!(
        find(&symbols, "TTest").visibility,
        Visibility::TestOnly,
        "`#[cfg(test)] mod` 内的 `pub type` → TestOnly"
    );
    assert_eq!(
        find(&symbols, "H").visibility,
        Visibility::CrateOnly,
        "私有内联 `mod` 内的 `pub type` → CrateOnly"
    );
    for absent in ["TPrivate", "TSuper", "TIn"] {
        assert!(
            !symbols.iter().any(|symbol| symbol.name == absent),
            "`{absent}` 不入符号集（私有 / restricted 沿用既有语义）：{:?}",
            symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
    }

    // 文件子模块：`pub mod inner;` → External
    let public = TempDir::new("type-alias-pub-mod");
    public.write("src/lib.rs", "pub mod inner;\n");
    public.write("src/inner.rs", "pub type Alias = u8;\n");
    let public_symbols = extract_crate(public.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&public_symbols, "Alias").visibility,
        Visibility::External,
        "`pub mod inner;` 内的 `pub type` 可达 → External"
    );

    // 对照：私有文件模块 `mod inner;`（无 `pub use` / glob 边）→ CrateOnly
    let private = TempDir::new("type-alias-private-mod");
    private.write("src/lib.rs", "mod inner;\n");
    private.write("src/inner.rs", "pub type Alias = u8;\n");
    let private_symbols = extract_crate(private.root(), "src/lib.rs", &[]);
    assert_eq!(
        find(&private_symbols, "Alias").visibility,
        Visibility::CrateOnly,
        "私有 `mod inner;` 内的 `pub type` 沿用既有可达性语义 → CrateOnly"
    );
}

/// 正向（AC-1）：`pub use inner::Alias;`（Name 叶）→ 符号恰 1 条、原地升级为 `External`；
/// `pub use inner::Alias as B;`（Rename 叶）→ `Alias` 与 `B` 两条在案（克隆），三条轴
/// （`kind` / `face` / `returns`）保持。
#[test]
fn extract_crate的type别名重导出路径() {
    // 夹具 B：Name 叶——原地升级，不克隆
    let named = TempDir::new("type-alias-reexport-name");
    named.write("src/lib.rs", "pub mod inner;\npub use inner::Alias;\n");
    named.write("src/inner.rs", "pub type Alias = u8;\n");
    let named_symbols = extract_crate(named.root(), "src/lib.rs", &[]);
    assert_eq!(
        named_symbols.len(),
        1,
        "Name 叶原地升级不克隆：{:?}",
        named_symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    let alias = find(&named_symbols, "Alias");
    assert_eq!(alias.visibility, Visibility::External, "重导出后 External");
    assert_eq!(alias.kind, ApiSymbolKind::Type, "kind 保持");
    assert_eq!(alias.face, SymbolFace::Type, "face 保持");
    assert_eq!(alias.returns, ApiType::Int, "`u8` → Int 保持");

    // 夹具 C：Rename 叶——克隆出别名，两条在案
    let renamed = TempDir::new("type-alias-reexport-rename");
    renamed.write("src/lib.rs", "pub mod inner;\npub use inner::Alias as B;\n");
    renamed.write("src/inner.rs", "pub type Alias = u8;\n");
    let renamed_symbols = extract_crate(renamed.root(), "src/lib.rs", &[]);
    let mut names: Vec<&str> = renamed_symbols
        .iter()
        .map(|symbol| symbol.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["Alias", "B"], "Rename 叶 ⇒ 两条在案：{names:?}");
    for name in ["Alias", "B"] {
        let symbol = find(&renamed_symbols, name);
        assert_eq!(symbol.kind, ApiSymbolKind::Type, "{name} 的 kind");
        assert_eq!(symbol.face, SymbolFace::Type, "{name} 的 face");
        assert_eq!(symbol.returns, ApiType::Int, "{name} 的 RHS 保持");
    }
}

/// 正向（AC-1）：`#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;` 中的
/// `pub type IsIdentifier = fn(&str) -> bool;` 经 `mark_declared_pub` 提升为 `External`
/// （BareFn RHS 原文进 `Unknown`），`file` 指生成物；源码自证 `mark_declared_pub` 在
/// `Item::Type` 臂被调。
#[test]
fn extract_crate的type别名glob提升() {
    let temp = TempDir::new("type-alias-glob");
    temp.write(
        CRATE_ENTRY,
        "#[path = \"../../archi.i.rs\"]\nmod api_gen;\npub use api_gen::*;\n",
    );
    temp.write(
        "crates/infra/archi.i.rs",
        "pub type IsIdentifier = fn(&str) -> bool;\n",
    );
    let symbols = extract_crate(temp.root(), CRATE_ENTRY, &[]);
    let alias = find(&symbols, "IsIdentifier");
    assert_eq!(
        alias.visibility,
        Visibility::External,
        "glob 边 + `mark_declared_pub` 后提升为 External（漏调即停在 CrateOnly）"
    );
    assert_eq!(alias.kind, ApiSymbolKind::Type, "kind = Type");
    assert_eq!(alias.face, SymbolFace::Type, "face = Type");
    assert_eq!(
        alias.returns,
        ApiType::Unknown("fn(&str) -> bool".to_owned()),
        "`fn(&str) -> bool` 原文进 Unknown"
    );
    assert!(
        alias.file.ends_with("archi.i.rs"),
        "定义文件指生成物：{}",
        alias.file
    );

    let source = include_str!("rust.rs");
    assert!(
        source.contains("mark_declared_pub(collected, index, module, &item_type.vis, in_test)"),
        "`Item::Type` 臂必调 `mark_declared_pub`（否则 glob 提升失效）"
    );
}

/// 边界（AC-1）：单文件源含 `pub type Count = u32;`（无 `mod`）→ `extract_crate` 与
/// `extract_file` 的符号集逐字段相等（连 `throw` 一并）。
#[test]
fn extract_crate与extract_file的type别名同源() {
    let source = "pub type Count = u32;\npub type Names = Vec<String>;\n";
    let temp = TempDir::new("type-alias-same-source");
    temp.write("src/lib.rs", source);
    let from_crate = extract_crate(temp.root(), "src/lib.rs", &[]);
    let from_file = extract_file("src/lib.rs", source, "x");
    assert_eq!(
        from_crate, from_file,
        "单文件 crate（无 `mod`）的符号集逐字段相等：\n crate={from_crate:?}\n file={from_file:?}"
    );
    assert_eq!(from_crate.len(), 2, "两条类型别名各一符号");
    assert!(
        from_crate.iter().all(|symbol| symbol.throw.is_none()),
        "类型别名的 `throw` 恒 `None`"
    );
}

/// 修改（AC-2）：`quote_like` 的 BareFn 臂——函数指针类型出真签名（不再是 `?`），嵌套实参
/// 不求值（`fn(&str) -> Option<u8>` 只留 `Option`），如实断言近似而非精确。
#[test]
fn extract_file的barefn原文() {
    let source = concat!(
        "pub type Pred = fn(&str) -> bool;\n",
        "pub type Thunk = fn();\n",
        "pub type Map = fn(&str) -> Option<u8>;\n",
        "pub fn apply(cb: fn(&str) -> bool) {}\n",
    );
    let symbols = extract(source);
    assert_eq!(
        find(&symbols, "Pred").returns,
        ApiType::Unknown("fn(&str) -> bool".to_owned()),
        "带实参与返回的函数指针出真签名"
    );
    assert_eq!(
        find(&symbols, "Thunk").returns,
        ApiType::Unknown("fn()".to_owned()),
        "无实参无返回的函数指针"
    );
    assert_eq!(
        find(&symbols, "Map").returns,
        ApiType::Unknown("fn(&str) -> Option".to_owned()),
        "深一层实参不求值（近似如实断言）"
    );
    assert_eq!(
        find(&symbols, "apply").params[0].ty,
        ApiType::Unknown("fn(&str) -> bool".to_owned()),
        "参数位的函数指针同形态（同一 `quote_like`）"
    );
}

/// 正向（AC-7）：返回位外层 `Result<A, B>` 拆两槽——`returns = convert_type(A)`、
/// `throw = Some(convert_type(B))`；参数面不受影响。
#[test]
fn extract_file的return位Result拆分() {
    let source = concat!(
        "pub fn run() -> Result<u32, String> {\n    Ok(0)\n}\n",
        "pub fn listy() -> Result<Vec<u8>, String> {\n    Ok(Vec::new())\n}\n",
        "pub fn named() -> Result<Config, Err> {\n    todo!()\n}\n",
    );
    let symbols = extract(source);

    let run = find(&symbols, "run");
    assert_eq!(run.returns, ApiType::Int, "正常返回 = 第一实参");
    assert_eq!(
        run.throw,
        Some(ApiType::OwnedString),
        "错误通道 = 第二实参（`String`）"
    );
    assert!(run.params.is_empty(), "零参不变");

    let listy = find(&symbols, "listy");
    assert_eq!(
        listy.returns,
        ApiType::List(Box::new(ApiType::Int)),
        "`Vec<u8>` → List(Int)"
    );
    assert_eq!(listy.throw, Some(ApiType::OwnedString), "错误通道仍 String");

    let named = find(&symbols, "named");
    assert_eq!(
        named.returns,
        ApiType::Named("Config".to_owned()),
        "具名正常返回"
    );
    assert_eq!(
        named.throw,
        Some(ApiType::Named("Err".to_owned())),
        "具名错误通道"
    );
}

/// 边界（AC-7 / Q2 / DD8）：单参 `Result<T>` 与裸 `Result` 一律不拆（整型落
/// `Named("Result")`）；零返回值两槽分别为 `Unknown("()")` / `None`；非返回位
/// `&Result<…>` 同样落 `Named("Result")`。
#[test]
fn extract_file的Result边界() {
    let source = concat!(
        "pub fn only() -> Result<u32> {\n    Ok(0)\n}\n",
        "pub fn bare() -> Result {\n    todo!()\n}\n",
        "pub fn empty() {}\n",
        "pub fn take_ref(v: &Result<u32, String>) {}\n",
    );
    let symbols = extract(source);

    let only = find(&symbols, "only");
    assert_eq!(
        only.returns,
        ApiType::Named("Result".to_owned()),
        "单参 `Result<u32>` 不拆"
    );
    assert_eq!(only.throw, None, "单参 Result 不伪造错误面");

    let bare = find(&symbols, "bare");
    assert_eq!(
        bare.returns,
        ApiType::Named("Result".to_owned()),
        "裸 `Result` 不拆"
    );
    assert_eq!(bare.throw, None, "裸 `Result` 无错误面");

    let empty = find(&symbols, "empty");
    assert_eq!(
        empty.returns,
        ApiType::Unknown("()".to_owned()),
        "`ReturnType::Default` → `Unknown(\"()\")`"
    );
    assert_eq!(empty.throw, None, "零返回无错误通道");

    let take_ref = find(&symbols, "take_ref");
    assert_eq!(
        take_ref.params[0].ty,
        ApiType::Named("Result".to_owned()),
        "非返回位 `Result<…>` 落 Named(\"Result\")"
    );
    assert_eq!(take_ref.throw, None, "参数位不进错误通道");
}

/// 边界（AC-8）：`rust.rs` 模块头抽取面段补 `pub type → 类型（face = Type）`；
/// `quote_like` 的 doc 补函数指针一句（近似口径如实写明）。
#[test]
fn rust侧源码doc抽取面口径() {
    let source = include_str!("rust.rs");
    assert!(
        source.contains("`pub type` → 类型（face = Type）"),
        "模块头抽取面段补类型别名一行"
    );
    assert!(
        source.contains("函数指针类型") && source.contains("实参不求值"),
        "`quote_like` 的 doc 写明 BareFn 真签名与实参不求值的近似口径"
    );
}

// ---------------------------------------------------------------------------
// extract_protocol：协议声明集只读 `.i.rs`（`pub trait Ops` 方法 / 类型 / reexport / 见证）
// ---------------------------------------------------------------------------

/// 正向：`trait Ops` 方法（`-> impl Future<…>` 与 `async fn` 都判 async）/ `pub struct/enum/type` /
/// `pub use` reexport / 空 `impl Ops for () {}` 见证 / `use …::api_gen::X` 协议依赖事实；
/// 非 `pub` 类型不进集；有体实现不进声明集。
#[test]
fn extract_protocol只读协议声明集与见证() {
    let source = concat!(
        "trait Ops {\n",
        "    async fn run(&self, id: String) -> String {\n",
        "        super::run(id).await\n",
        "    }\n",
        "    fn load(&self, id: String) -> String;\n",
        "    fn fetch(&self) -> impl std::future::Future<Output = String> + Send;\n",
        "}\n",
        "pub struct Session {\n",
        "    pub id: String,\n",
        "}\n",
        "pub enum Mode {\n",
        "    A,\n",
        "}\n",
        "pub type Alias = (String, String);\n",
        "struct Hidden;\n",
        "fn private_helper() {}\n",
        "impl Ops for () {\n",
        "    fn load(&self, id: String) -> String {\n",
        "        super::load(id)\n",
        "    }\n",
        "    fn fetch(&self) -> impl std::future::Future<Output = String> + Send {\n",
        "        super::fetch()\n",
        "    }\n",
        "}\n",
        "use crate::other::api_gen::OtherThing;\n",
        "pub use super::api_gen::Shared;\n",
    );
    let set = extract_protocol("src/a.i.rs", source).expect("合法协议应 Ok");
    let names = set.names();
    for expected in ["load", "fetch", "Session", "Mode", "Alias"] {
        assert!(
            names.contains(&expected.to_owned()),
            "`{expected}` 进协议声明集：{names:?}"
        );
    }
    assert!(
        !names.contains(&"Hidden".to_owned()),
        "非 pub 类型不进声明集：{names:?}"
    );
    assert!(
        !names.contains(&"private_helper".to_owned()),
        "非 pub 自由函数不进声明集：{names:?}"
    );
    assert!(set.witnessed, "`impl Ops for ()` 记为见证（S2）");

    let load = set
        .symbols
        .iter()
        .find(|symbol| symbol.name == "load")
        .expect("load 在案");
    assert_eq!(load.kind, ApiSymbolKind::Function, "trait 方法 = op");
    assert!(!load.is_async, "同步方法不带 async");
    assert_eq!(load.returns, ApiType::OwnedString, "`String` 返回归一");
    assert_eq!(load.params.len(), 1, "接收者之外一个形参");
    assert_eq!(load.params[0].name, "id", "形参名原样");
    assert_eq!(load.file, "src/a.i.rs", "file 是协议文件");

    let fetch = set
        .symbols
        .iter()
        .find(|symbol| symbol.name == "fetch")
        .expect("fetch 在案");
    assert!(fetch.is_async, "`-> impl Future<Output = …>` 判 async");
    assert_eq!(fetch.returns, ApiType::OwnedString, "Future 的输出类型");

    let run = set
        .symbols
        .iter()
        .find(|symbol| symbol.name == "run")
        .expect("run 在案");
    assert!(run.is_async, "`async fn` 判 async");
    assert_eq!(run.returns, ApiType::OwnedString, "async fn 返回类型");

    let session = set
        .symbols
        .iter()
        .find(|symbol| symbol.name == "Session")
        .expect("Session 在案");
    assert_eq!(session.kind, ApiSymbolKind::Type, "`pub struct` 是 Type");
    assert_eq!(session.face, SymbolFace::Type, "只作类型含义");

    let mode = set
        .symbols
        .iter()
        .find(|symbol| symbol.name == "Mode")
        .expect("Mode 在案");
    assert_eq!(mode.kind, ApiSymbolKind::Enum, "`pub enum` 是 Enum");

    assert!(
        set.imports
            .iter()
            .any(|import| import.names == vec!["OtherThing".to_owned()] && import.protocol),
        "`use …::api_gen::X` 是协议依赖事实：{:?}",
        set.imports
    );
    assert!(
        set.imports.iter().all(
            |import| !import.names.contains(&"load".to_owned()) && import.path != "super::load"
        ),
        "见证体 `super::load(...)` 是路径引用不是 `use`（零 protocolForeignDep）：{:?}",
        set.imports
    );
    let shared = set
        .reexports
        .iter()
        .find(|reexport| reexport.name == "Shared")
        .expect("`pub use` 成 reexport");
    assert_eq!(shared.target, "super::api_gen", "reexport 目标是模块路径");
    assert_eq!(shared.alias, None, "无别名");
}

/// 边界 / 异常：非 `pub` 的 `trait Ops` 方法进声明集（协议 trait 非 `pub` 是推荐形态）；
/// 非 `pub` 的类型 / 自由函数不进声明集；语法错 ⇒ `ApiError::Syntax` 且文案点名协议文件。
#[test]
fn extract_protocol非pub不进集与语法错归syntax() {
    let source = "trait Ops {\n    fn hidden(&self);\n}\nstruct Hidden;\nfn helper() {}\n";
    let set = extract_protocol("src/a.i.rs", source).expect("合法协议应 Ok");
    assert!(
        set.names().contains(&"hidden".to_owned()),
        "非 pub `trait Ops` 方法进协议声明集：{:?}",
        set.names()
    );
    assert!(
        !set.names().contains(&"Hidden".to_owned()) && !set.names().contains(&"helper".to_owned()),
        "非 pub 类型 / 自由函数不进声明集：{:?}",
        set.names()
    );
    assert!(!set.witnessed, "无 `impl Ops for ()` ⇒ 无见证");

    let error = extract_protocol("src/bad.i.rs", "pub trait Ops {\n").expect_err("语法错应 Err");
    assert!(
        matches!(error, crate::api::ApiError::Syntax(_)),
        "语法错归 `ApiError::Syntax`：{error:?}"
    );
    assert!(
        error.message().contains("src/bad.i.rs"),
        "错误文案点名协议文件：{}",
        error.message()
    );
}
