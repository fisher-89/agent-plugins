//! `api::extract`（双集合抽取）的单元测试：语言分派（Rust / TS / 未知语言 → 空
//! `Vec`）、封闭词汇 `Visibility` / `ApiSymbolKind` / `ApiType` + `ApiSymbol` 字段面，
//! 以及 `extract_element`（实现导出集唯一取数面）的整元素抽取。
//!
//! 零 mock：真实 `extract::rust` / `extract::ts` 取数器（分派语义即被测对象，替身
//! 会让「语言判错」不可见）；`extract` 零落盘（接 `source: &str`），`extract_element`
//! 用自建 `TempDir` RAII（本 crate 无 dev-dependency）落真实模块树。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::dto::{ArchiElement, ElementKind, NodeMark};

use super::{extract, extract_element, ApiSymbol, ApiSymbolKind, ApiType, SymbolFace, Visibility};

/// 元素构造器（`path` 决定语言分派）。
fn element(fqn: &str, paths: &[&str]) -> ArchiElement {
    ArchiElement {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        api: None,
        entry: None,
        path: paths.iter().map(|path| (*path).to_owned()).collect(),
        summary: None,
        metadata: BTreeMap::new(),
        model_file: ".dev-team/architecture/graph/model/01-test.toml".to_owned(),
        model_line: 1,
        mark: NodeMark::None,
        doc: None,
    }
}

// ---------------------------------------------------------------------------
// extract：语言分派
// ---------------------------------------------------------------------------

/// 正向：Rust 元素（`path` 首条 `.rs`）→ 真实 `syn` 抽取，`pub fn` 一条、参数与返回
/// 归一到逻辑类型。
#[test]
fn extract的rust分派() {
    let symbols = extract(
        &element("App.Backend.Core.Archi", &["crates/core/archi/src/lib.rs"]),
        "crates/core/archi/src/lib.rs",
        "pub fn parse(input: &str) -> String {\n    String::new()\n}\n",
    );
    assert_eq!(symbols.len(), 1, "一条 `pub fn`");
    assert_eq!(symbols[0].name, "parse");
    assert_eq!(symbols[0].kind, ApiSymbolKind::Function);
    assert_eq!(symbols[0].params.len(), 1, "一个参数");
    assert_eq!(symbols[0].params[0].ty, ApiType::Str, "入参 &str → Str");
    assert_eq!(
        symbols[0].returns,
        ApiType::OwnedString,
        "返回 String → OwnedString"
    );
    assert!(!symbols[0].is_async, "非异步");
}

/// 正向（AC-5）：TS 元素（`path` 首条 `.tsx`）→ 真实 `oxc` 抽取，`export function`
/// 一条。
#[test]
fn extract的ts分派() {
    let symbols = extract(
        &element("App.Frontend.Views.Welcome", &["src/views/x.tsx"]),
        "src/views/x.tsx",
        "export function load(): string {\n  return '';\n}\n",
    );
    assert_eq!(symbols.len(), 1, "一条 export function");
    assert_eq!(symbols[0].name, "load");
    assert_eq!(symbols[0].kind, ApiSymbolKind::Function);
    assert!(!symbols[0].is_async, "同步函数");
    assert_eq!(symbols[0].returns, ApiType::Str, "返回 string");
}

/// 异常：`README.md` / 无扩展名 / `.py` / `path` 空 → 全空 `Vec`（不猜测、零 panic）。
#[test]
fn extract未知语言返回空集() {
    let cases = [
        (element("App.Docs", &["README.md"]), "README.md"),
        (element("App.NoExt", &["scripts/run"]), "scripts/run"),
        (element("App.Py", &["scripts/x.py"]), "scripts/x.py"),
        (element("App.Container", &[]), ""),
    ];
    for (element, file) in cases {
        let symbols = extract(&element, file, "pub fn ignored() {}");
        assert!(
            symbols.is_empty(),
            "未知语言不猜符号（{file:?}）：{symbols:?}"
        );
    }
}

/// 异常（D19-a 同族：容器元素的 `path` 为空）：`extract` 在 `path = []` 上 MUST NOT
/// panic——`<root>` 取空串（`module_name("")` → `""`），`crate_name` 只作诊断留痕，
/// 抽取面（`pub` 项）与 `path` 非空时逐字相同。
#[test]
fn extract容器元素零path不panic() {
    let source = "pub fn file_stem(timestamp: &str) -> String { String::new() }\n";
    let container = element("App", &[]);
    let symbols = extract(&container, "crates/core/archi/src/lib.rs", source);
    assert!(
        symbols.iter().any(|symbol| symbol.name == "file_stem"),
        "空 path 仍按文件语言抽取：{symbols:?}"
    );

    // 与 path 非空时逐字段相等（crate_name 不参与抽取面）
    let with_path = element("App.Backend.Core.Archi", &["crates/core/archi/"]);
    let expected = extract(&with_path, "crates/core/archi/src/lib.rs", source);
    assert_eq!(symbols, expected, "空 path 与有 path 的抽取面逐字段相等");
}

/// 边界：空源 / 语法错源 / 100 KB 单文件 → 不 panic，返回形态可判。
#[test]
fn extract空源与语法错源() {
    let rust_element = element("App.Backend.Core.Archi", &["crates/core/archi/src/lib.rs"]);
    assert!(
        extract(&rust_element, "crates/core/archi/src/lib.rs", "").is_empty(),
        "空源零符号"
    );

    let broken = extract(&rust_element, "crates/core/archi/src/lib.rs", "pub fn f( {");
    assert!(
        broken.is_empty(),
        "语法错源不猜测（syn 解析失败 → 空集）：{broken:?}"
    );

    let ts_element = element("App.Frontend.Views.Welcome", &["src/views/x.ts"]);
    let broken_ts = extract(&ts_element, "src/views/x.ts", "export function f( {");
    assert!(
        broken_ts.is_empty(),
        "TS 语法错源不猜测（解析 panic 即零符号）：{broken_ts:?}"
    );

    let mut big = String::new();
    for index in 0..2000 {
        big.push_str(&format!(
            "pub fn op{index}(input: &str) -> String {{\n    String::new()\n}}\n"
        ));
    }
    assert!(big.len() > 100_000, "夹具应超 100 KB");
    let symbols = extract(&rust_element, "crates/core/archi/src/lib.rs", &big);
    assert_eq!(symbols.len(), 2000, "大文件不 panic、符号不截断");
}

// ---------------------------------------------------------------------------
// 封闭词汇：Visibility / ApiSymbolKind
// ---------------------------------------------------------------------------

/// 正向（AC-5 / AC-9）：`Visibility::ALL` 四值、`as_str()` 逐值逐字、去重后长度不变。
#[test]
fn visibility四值与all() {
    assert_eq!(Visibility::ALL.len(), 4, "四值封闭");
    let words: Vec<&str> = Visibility::ALL.iter().map(|value| value.as_str()).collect();
    assert_eq!(
        words,
        vec!["external", "crateOnly", "unused", "testOnly"],
        "四值线词逐字"
    );

    let mut unique = words.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 4, "ALL 无重复值");
}

/// 正向（N+1）：`ApiSymbolKind` 四值封闭，构造器不单独成值（`is_constructor(name)` 判
/// 而非新 kind）。
#[test]
fn api_symbol_kind四值封闭() {
    let kinds = [
        ApiSymbolKind::Type,
        ApiSymbolKind::Trait,
        ApiSymbolKind::Enum,
        ApiSymbolKind::Function,
    ];
    assert_eq!(kinds.len(), 4, "四值封闭（无第五值）");
    for (index, left) in kinds.iter().enumerate() {
        for right in &kinds[index + 1..] {
            assert_ne!(left, right, "四值可辨");
        }
    }
    // 构造器不单独成值：枚举上没有 `Constructor` 变体（编译期由穷尽 match 保证）
    let named = match kinds[0] {
        ApiSymbolKind::Type => "type",
        ApiSymbolKind::Trait => "trait",
        ApiSymbolKind::Enum => "enum",
        ApiSymbolKind::Function => "function",
    };
    assert_eq!(named, "type", "穷尽 match 证明无第五变体");
}

// ---------------------------------------------------------------------------
// extract_element：判据唯一取数面（整元素导出集）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-api-extract-mod-test-{}-{}-{}",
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

/// 正向（AC-9 / D19）：Rust 元素的 op 实现在私有子模块 `src/op.rs` 内、由入口
/// `pub use` 出线 → 返回集**含**该 op（只看入口会漏判）；`owner` / `visibility` 与
/// `rust::extract_crate` 逐字段相等（判据唯一取数面，零第二套抽取）。
#[test]
fn extract_element整元素导出集含子模块op() {
    let temp = TempDir::new("element-rust");
    temp.write(
        "crates/x/src/lib.rs",
        "mod op;\npub use op::run;\n\npub struct Handle;\n\npub fn top() -> String {\n    String::new()\n}\n",
    );
    temp.write(
        "crates/x/src/op.rs",
        "pub fn run(input: &str) -> String {\n    String::new()\n}\n\nfn helper() {}\n",
    );

    let elements = [element("App.Core.X", &["crates/x/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "crates/x/src/lib.rs");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert!(names.contains(&"run"), "子模块的 op 在案：{names:?}");
    assert!(names.contains(&"top"), "入口的自由函数在案：{names:?}");
    assert!(names.contains(&"Handle"), "入口的类型在案：{names:?}");
    assert!(!names.contains(&"helper"), "私有函数不进导出集：{names:?}");

    let run = symbols
        .iter()
        .find(|symbol| symbol.name == "run")
        .expect("run 在案");
    assert_eq!(
        run.visibility,
        Visibility::External,
        "经 crate 根 `pub use` 出线即 External（`Name` 叶路径解析原地升级）"
    );
    assert_eq!(run.owner, None, "自由函数无 owner");

    let from_crate = super::rust::extract_crate(temp.root(), "crates/x/src/lib.rs", &[]);
    assert_eq!(
        symbols, from_crate,
        "extract_element 的 Rust 分支即 extract_crate（逐字段相等，零第二套）"
    );
}

/// 正向（本变更）：Rust 分支按**后代元素边界**截断——登录在父元素 `path` 内的子元素模块
/// （平铺 `<根>.rs` 与目录 `mod.rs` 两形态）整体跳过；无子元素声明时同一模块照常入集。
#[test]
fn extract_element按后代元素边界截断() {
    let temp = TempDir::new("element-boundary");
    temp.write(
        "crates/x/src/lib.rs",
        "mod flat;\nmod nested;\n\npub fn parent() -> String {\n    String::new()\n}\n",
    );
    temp.write(
        "crates/x/src/flat.rs",
        "pub fn flat_op() -> String {\n    String::new()\n}\n",
    );
    temp.write(
        "crates/x/src/nested/mod.rs",
        "pub fn nested_op() -> String {\n    String::new()\n}\n",
    );

    let parent = element("App.Core.X", &["crates/x/"]);
    let flat_child = element("App.Core.X.Flat", &["crates/x/src/flat"]);
    let nested_child = element("App.Core.X.Nested", &["crates/x/src/nested"]);
    let all = [parent.clone(), flat_child.clone(), nested_child.clone()];

    let names: Vec<String> = extract_element(temp.root(), &all, &parent, "crates/x/src/lib.rs")
        .into_iter()
        .map(|symbol| symbol.name)
        .collect();
    assert_eq!(
        names,
        vec!["parent"],
        "父元素导出集只留自身声明（子元素模块整体截断）"
    );

    for child in [&flat_child, &nested_child] {
        let only = [parent.clone(), child.clone()];
        let single: Vec<String> =
            extract_element(temp.root(), &only, &parent, "crates/x/src/lib.rs")
                .into_iter()
                .map(|symbol| symbol.name)
                .collect();
        let hidden = if child.fqn.ends_with("Flat") {
            "flat_op"
        } else {
            "nested_op"
        };
        assert!(
            !single.contains(&hidden.to_owned()),
            "单后代边界同样截断（{hidden} 不在集）：{single:?}"
        );
    }

    // 反向：不声明子元素时，同一模块树的两个 op 都在父元素导出集里
    let unbounded = extract_element(
        temp.root(),
        std::slice::from_ref(&parent),
        &parent,
        "crates/x/src/lib.rs",
    )
    .into_iter()
    .map(|symbol| symbol.name)
    .collect::<Vec<_>>();
    assert!(
        unbounded.contains(&"flat_op".to_owned()) && unbounded.contains(&"nested_op".to_owned()),
        "无边界时子模块照常入集：{unbounded:?}"
    );
}

/// 正向（D19）：TS 元素——源文无透传，故返回集等于对入口源跑 `ts::extract_file`
/// （声明面）；`.tsx` 入口同形不 panic。
#[test]
fn extract_element的ts走单文件() {
    let temp = TempDir::new("element-ts");
    let source = "export function load(a: string): string {\n  return a;\n}\n\nexport interface Shape { x: number }\n";
    let elements = [element("App.Frontend.Views", &["views/", "tsx/"])];
    temp.write("views/index.ts", source);

    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let direct = super::ts::extract_file("views/index.ts", source);
    assert_eq!(symbols, direct, "TS 元素 = 声明面（零模块树、零透传）");
    assert_eq!(symbols.len(), 2, "一个操作 + 一个类型：{symbols:?}");

    temp.write(
        "tsx/index.tsx",
        "export function view(): string {\n  return '';\n}\n\nexport const Card = () => null;\n",
    );
    let tsx = extract_element(temp.root(), &elements, &elements[0], "tsx/index.tsx");
    assert_eq!(
        tsx.len(),
        2,
        "「.tsx」入口同形抽取（function + 箭头 const）：{tsx:?}"
    );
    assert_eq!(tsx[0].name, "view");
    assert_eq!(tsx[1].name, "Card");
    assert_eq!(tsx[1].kind, ApiSymbolKind::Function);
}

/// 异常：入口路径不存在 / 入口是目录 / 入口不可读（以目录占位表达）/ `entry = ""`
/// → 全空 `Vec`（不 panic、不伪造符号；缺口由 `apiEntryMissing` 报）。
#[test]
fn extract_element入口读不到返回空集() {
    let temp = TempDir::new("element-entry-missing");
    // 目录占位入口（`read_to_string` 对目录必然失败）
    fs::create_dir_all(temp.root().join("dir/src/lib.rs")).expect("建目录占位");

    let cases = ["nowhere/src/lib.rs", "dir/src/lib.rs", "", "nowhere/x.ts"];
    let elements = [element("App.Core.X", &["crates/x/"])];
    for entry in cases {
        assert!(
            entry.is_empty() || !temp.root().join(entry).is_file(),
            "夹具应为「读不到」形态：{entry:?}"
        );
        let symbols = extract_element(temp.root(), &elements, &elements[0], entry);
        assert!(
            symbols.is_empty(),
            "入口读不到即空集（不猜测）：{entry:?} → {symbols:?}"
        );
    }
}

/// 边界：入口语言未知（`README.md` / 无扩展名 / `.py`）→ 空 `Vec`（与 `extract` 的
/// `Unknown` 分支同口径，不猜测）。
#[test]
fn extract_element语言未知返回空集() {
    let temp = TempDir::new("element-unknown-lang");
    let elements = [element("App.Core.Scripts", &["scripts/"])];
    for line in ["README.md", "scripts/run", "scripts/x.py"] {
        temp.write(line, "pub fn ignored() {}\n");
        let symbols = extract_element(temp.root(), &elements, &elements[0], line);
        assert!(
            symbols.is_empty(),
            "未知语言不猜符号：{line:?} → {symbols:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// 源码自证：取数面单点（AC-20 ① / ⑥）
// ---------------------------------------------------------------------------

/// 边界（AC-20 ⑥）：未知语言返回空集是**唯一**的回落形态——`extract/mod.rs` 内
/// `Language::Unknown => Vec::new()` 恰 **2 处**（`extract` 与 `extract_element` 各一），
/// 两处之外零「猜成 Rust / TypeScript」的回落分支（未知语言绝不猜测）。
#[test]
fn 未知语言落空集恰两处且无猜测回落() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("Language::Unknown => Vec::new()").count(),
        2,
        "未知语言落空集恰两处（extract / extract_element 各一）"
    );
    // 只按语言分派：两处 `match paths::language_of(..)` 恰对应两个函数
    assert_eq!(
        source.matches("match paths::language_of(").count(),
        2,
        "语言分派只在 extract / extract_element 两处"
    );
    // 第三处 `paths::language_of(` 是 TS 闭包的目标白名单过滤（`export_target`），
    // 不是分派：MUST NOT 因此多出第三个按语言取数的分支
    assert_eq!(
        source.matches("paths::language_of(").count(),
        3,
        "`language_of` 恰三处：两处分派 + 闭包的一处 TS 面过滤"
    );
    // 回落臂（`_ =>`）零命中：三值穷尽，MUST NOT 有「猜成 Rust / TypeScript」的兜底
    assert!(
        !source.contains("_ =>"),
        "语言分派三值穷尽、零兜底臂（未知语言不猜测）"
    );
    // 两个未知分支的产物都是空集（不是某个具体语言的取数器）
    for (offset, _) in source.match_indices("Language::Unknown => Vec::new()") {
        let tail = &source[offset..];
        let line = tail.lines().next().unwrap_or_default();
        assert_eq!(
            line.trim(),
            "Language::Unknown => Vec::new(),",
            "未知分支的产物恰为空集：{line}"
        );
    }
}

// ---------------------------------------------------------------------------
// extract 的显式留白（D52 / AC-29）
// ---------------------------------------------------------------------------

/// 边界（**D52 / AC-29**）：`extract` 是**单文件入口面的预留接口**，产品侧零调用者——
/// ① 产品 `.rs`（滤 `*_test.rs`）内 `extract::extract(` 零命中；② 留白句 ≥ 2 处（模块
/// doc + 函数 doc 各一处）；③ `pub fn extract(` 恰 1（接口未删，**MUST 用带 `(` 的定形
/// 串**——裸 `pub fn extract` 会把 `extract_element` 一并命中）；行为面：`extract` 与
/// `extract_element` 在同一单文件 Rust 入口上符号集逐字段相等（留白不是死代码）。
#[test]
fn extract显式留白() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("pub fn extract(").count(),
        1,
        "`pub fn extract(` 恰 1 处（接口未删；定形串带 `(` 以避开 `extract_element`）"
    );
    assert_eq!(
        source.matches("pub fn extract_element(").count(),
        1,
        "`pub fn extract_element(` 恰 1 处（判据唯一取数面）"
    );

    // ② 留白句 ≥ 2：模块 doc 与函数 doc 各一处「零调用者 / 预留接口」语义
    let blank_markers = source.matches("显式留白").count() + source.matches("零调用者").count();
    assert!(
        blank_markers >= 2,
        "留白句 ≥ 2 处（模块 doc + 函数 doc），实际 {blank_markers} 处"
    );

    // ① 产品侧零调用者（滤测试文件后零命中）
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut hits: Vec<(String, String)> = Vec::new();
    scan_product_rs(&manifest.join("src"), &mut hits);
    let mut src_tauri = manifest.clone();
    for _ in 0..3 {
        src_tauri.pop();
    }
    scan_product_rs(&src_tauri.join("crates"), &mut hits);
    scan_product_rs(&src_tauri.join("src"), &mut hits);
    let callers: Vec<&(String, String)> = hits
        .iter()
        .filter(|(_, line)| {
            !line.trim_start().starts_with("//") && line.contains("extract::extract(")
        })
        .collect();
    assert!(
        callers.is_empty(),
        "`extract::extract(` 产品侧零调用者（留白是既定形态，缺它即有人加了第二取数面）：{callers:?}"
    );

    // 行为面：同一单文件 Rust 入口上 `extract` 与 `extract_element` 符号集逐字段相等
    let temp = TempDir::new("extract-blank-same-face");
    let elements = [element("App.Core.Alpha", &["src/alpha/src/lib.rs"])];
    let body = "pub struct T;\npub fn a(input: &str) -> String { String::new() }\n";
    temp.write("src/alpha/src/lib.rs", body);
    let entry = "src/alpha/src/lib.rs";
    let by_extract = extract(&elements[0], entry, body);
    let by_element = extract_element(temp.root(), &elements, &elements[0], entry);
    assert_eq!(
        by_extract.len(),
        by_element.len(),
        "两条入口的符号条数相等（留白不改语义）"
    );
    for (left, right) in by_extract.iter().zip(by_element.iter()) {
        assert_eq!(left, right, "符号逐字段相等（共用同一取数器）");
    }
}

/// 递归收集产品 `.rs`（排除 `*_test.rs` 与构建产物目录）的（路径，行）二元组。
fn scan_product_rs(dir: &Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let skip = path
                .file_name()
                .map(|name| name == "target" || name == "node_modules")
                .unwrap_or(false);
            if !skip {
                scan_product_rs(&path, out);
            }
            continue;
        }
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        if !name.ends_with(".rs") || name.ends_with("_test.rs") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let display = path.to_string_lossy().replace('\\', "/");
        for line in text.lines() {
            out.push((display.clone(), line.to_owned()));
        }
    }
}

// ---------------------------------------------------------------------------
// extract_element：TS 入口导出闭包（re-export 沿 `export … from` / `export * from` 走）
// ---------------------------------------------------------------------------

/// 正向（AC-1 / AC-2）：具名名单**精确取**——入口 `export { A } from './x'` 只取 `A`，
/// 目标文件里的 `B` / `C` 零命中（具名名单不虚增）；`file` / `line` 指目标文件内的定义
/// 处，不是入口串。
#[test]
fn extract_element闭包具名名单不虚增() {
    let temp = TempDir::new("closure-named");
    temp.write("views/index.ts", "export { A } from './x';\n");
    temp.write(
        "views/x.ts",
        "export function A(): string {\n  return '';\n}\n\n\
         export function B(): string {\n  return '';\n}\n\n\
         export function C(): string {\n  return '';\n}\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert_eq!(symbols.len(), 1, "具名名单只取一个名字：{symbols:?}");
    assert_eq!(symbols[0].name, "A");
    assert_eq!(symbols[0].kind, ApiSymbolKind::Function);
    assert_eq!(
        symbols[0].file, "views/x.ts",
        "`file` 指目标文件（MUST NOT 是入口串）"
    );
    assert_eq!(symbols[0].line, 1, "`line` 是目标文件内的定义行");
    for absent in ["B", "C"] {
        assert!(
            !symbols.iter().any(|symbol| symbol.name == absent),
            "未在名单里的 `{absent}` 零命中：{symbols:?}"
        );
    }
}

/// 正向：入口自带未导出声明 + `export { … }`（无 `from`）⇒ 声明进入口导出面——函数 /
/// 箭头 const / interface 成员 / class 成员一起入集，别名改对外名并同步成员 owner。
#[test]
fn extract_element本文件具名导出进入口面() {
    let temp = TempDir::new("closure-local-named");
    temp.write(
        "views/index.ts",
        "function helper(): string { return ''; }\n\
         const opener = (x: string) => x;\n\
         interface Shape { run(): void }\n\
         class Panel { open(): void {} }\n\
         export { helper, opener as open, Shape, Panel as Box };\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let members: Vec<(&str, Option<&str>)> = symbols
        .iter()
        .map(|symbol| (symbol.name.as_str(), symbol.owner.as_deref()))
        .collect();
    assert_eq!(
        members,
        vec![
            ("helper", None),
            ("open", None),
            ("Shape", None),
            ("run", Some("Shape")),
            ("Box", None),
            ("open", Some("Box")),
            ("new", Some("Box")),
        ],
        "声明 + 成员 + 隐式构造器按导出名入集：{symbols:?}"
    );
    for name in ["helper", "open", "Shape", "run", "Box"] {
        let symbol = symbols
            .iter()
            .find(|symbol| symbol.name == name)
            .unwrap_or_else(|| panic!("`{name}` 在集：{symbols:?}"));
        assert_eq!(symbol.file, "views/index.ts", "`file` 指定义文件");
    }
}

/// 正向：`export { Widget as Renamed }`（无 `from`）⇒ 继承成员按对外名物化
/// （owner = `Renamed`，`line` 指祖先定义处），与 `export … from` 的别名同口径。
#[test]
fn extract_element本文件具名导出别名随继承物化() {
    let temp = TempDir::new("closure-local-alias-inherit");
    temp.write(
        "views/index.ts",
        "class Base { run(): boolean { return true; } }\n\
         class Widget extends Base { own(): void {} }\n\
         export { Widget as Renamed };\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let mut members: Vec<(&str, Option<&str>)> = symbols
        .iter()
        .map(|symbol| (symbol.name.as_str(), symbol.owner.as_deref()))
        .collect();
    members.sort_unstable();
    assert_eq!(
        members,
        vec![
            ("Renamed", None),
            ("new", Some("Renamed")),
            ("own", Some("Renamed")),
            ("run", Some("Renamed")),
        ],
        "继承成员随别名改名：{symbols:?}"
    );
    let inherited = symbols
        .iter()
        .find(|symbol| symbol.name == "run")
        .expect("继承成员在集");
    assert_eq!(inherited.line, 1, "继承成员保留祖先定义行");
}

/// 正向：`import { W } from './w'; export { W };`（无 `from`）⇒ 闭包按 import 来源
/// 递归取 `W`（`file` / `line` 指定义文件），与 `export { W } from './w'` 同口径。
#[test]
fn extract_element本文件具名导出import绑定闭包取回() {
    let temp = TempDir::new("closure-local-import");
    temp.write(
        "views/index.ts",
        "import { W } from './w';\nexport { W };\n",
    );
    temp.write("views/w.ts", "export class W {\n  run(): void {}\n}\n");

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["W", "run", "new"],
        "W 与成员一起取回：{symbols:?}"
    );
    let widget = symbols
        .iter()
        .find(|symbol| symbol.name == "W")
        .expect("W 在集");
    assert_eq!(widget.file, "views/w.ts", "`file` 指定义文件");
    assert_eq!(widget.line, 1);
    assert_eq!(
        symbols
            .iter()
            .find(|symbol| symbol.name == "run")
            .expect("成员在集")
            .owner
            .as_deref(),
        Some("W")
    );
}

/// 正向（type-only）：`export type { Widget }`（无 `from`）⇒ 取回的声明面与继承成员
/// 同批收窄为 `Type`（own / 继承 / 隐式构造器），`type_only` 置真。
#[test]
fn extract_element本文件具名导出type_only随继承收窄() {
    let temp = TempDir::new("closure-local-type-only");
    temp.write(
        "views/index.ts",
        "class Base { run(): boolean { return true; } }\n\
         class Widget extends Base { own(): void {} }\n\
         export type { Widget };\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    for name in ["Widget", "own", "run", "new"] {
        let symbol = symbols
            .iter()
            .find(|symbol| symbol.name == name)
            .unwrap_or_else(|| panic!("`{name}` 在集：{symbols:?}"));
        assert_eq!(symbol.face, SymbolFace::Type, "`{name}` 面收窄");
        assert!(symbol.type_only, "`{name}` 标 type-only");
    }
}

/// 正向（AC-2）：同一簇「三条逐名 re-export」与「一条 `export * from`」两个入口 ⇒
/// 产出逐字段相等（名字集与顺序均同，各 3 条）。
#[test]
fn extract_element闭包精确名单与通配等价() {
    let temp = TempDir::new("closure-star-equal");
    temp.write(
        "views/x.ts",
        "export function A(): string { return ''; }\n\
         export function B(): string { return ''; }\n\
         export function C(): string { return ''; }\n",
    );
    temp.write(
        "views/named.ts",
        "export { A } from './x';\nexport { B } from './x';\nexport { C } from './x';\n",
    );
    temp.write("views/star.ts", "export * from './x';\n");

    let elements = [element("App.Frontend.Views", &["views/"])];
    let by_named = extract_element(temp.root(), &elements, &elements[0], "views/named.ts");
    let by_star = extract_element(temp.root(), &elements, &elements[0], "views/star.ts");

    let names: Vec<&str> = by_star.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(names, vec!["A", "B", "C"], "各 3 条且顺序 = 声明序");
    assert_eq!(
        by_named, by_star,
        "两条路径逐字段相等（精确名单与通配等价）"
    );
}

/// 正向（AC-1 / AC-2）：多跳闭包——入口自带声明 + `export * from './mid'`，`mid`
/// 自带声明并 `export * from './leaf'` ⇒ 三条全在集，顺序 = 入口语句序 + `mid`
/// 语句序 + `leaf` 声明序。
#[test]
fn extract_element闭包多跳顺序() {
    let temp = TempDir::new("closure-multi-hop");
    temp.write(
        "views/index.ts",
        "export function rootOp(): string { return ''; }\nexport * from './mid';\n",
    );
    temp.write(
        "views/mid.ts",
        "export function midOp(): string { return ''; }\nexport * from './leaf';\n",
    );
    temp.write(
        "views/leaf.ts",
        "export function leafOp(): string { return ''; }\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["rootOp", "midOp", "leafOp"],
        "顺序 = 入口语句序 + 目标文件声明序"
    );
    assert_eq!(
        symbols[2].file, "views/leaf.ts",
        "多跳后 `file` 仍指真正的定义文件：{symbols:?}"
    );
}

/// 正向（AC-1）：`export { A as B } from './x'` ⇒ 入集名 `B`，而 `file` / `line` /
/// `kind` / `is_async` 仍指 `./x` 内 `A` 的定义（改名只改 `name`）。
#[test]
fn extract_element闭包别名改名只改名字() {
    let temp = TempDir::new("closure-alias");
    temp.write("views/index.ts", "export { A as B } from './x';\n");
    temp.write(
        "views/x.ts",
        "// 头部注释\nexport async function A(): Promise<string> { return ''; }\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert_eq!(symbols.len(), 1, "别名一条：{symbols:?}");
    assert_eq!(symbols[0].name, "B", "对外名 = `exported`");
    assert_eq!(symbols[0].file, "views/x.ts", "定义文件不变（只改名字）");
    assert_eq!(symbols[0].line, 2, "定义行不变（只改名字）");
    assert_eq!(symbols[0].kind, ApiSymbolKind::Function);
    assert!(symbols[0].is_async, "`is_async` 不被改名影响");
}

/// 正向（AC-1 / R-3 本仓形态）：入口同一目标两条语句（`export { V }` + `export type
/// { Actions, Props }`）⇒ 3 名全部在集——`visited` 键含名字集，两条语句互不吞名。
#[test]
fn extract_element闭包同目标两语句不吞名() {
    let temp = TempDir::new("closure-same-target");
    temp.write(
        "views/index.ts",
        "export { V } from './v';\nexport type { Actions, Props } from './v';\n",
    );
    temp.write(
        "views/v.ts",
        "export const V = memo(() => null);\n\
         export type Actions = { a: string };\n\
         export interface Props { b: string }\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(names, vec!["V", "Actions", "Props"], "两条语句互不吞名");
}

/// 正向（AC-4 值域）：闭包内全部符号 `visibility == External`（含跨文件并入的符号），
/// 零 `CrateOnly` / `TestOnly` / `Unused` 产出。
#[test]
fn extract_element闭包值域恒external() {
    let temp = TempDir::new("closure-visibility");
    temp.write(
        "views/index.ts",
        "export function own(): string { return ''; }\nexport { far } from './far';\nexport * from './more';\n",
    );
    temp.write(
        "views/far.ts",
        "export function far(): string { return ''; }\n",
    );
    temp.write(
        "views/more.ts",
        "export interface More { x: number }\nexport enum Mode { A }\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert_eq!(
        symbols.len(),
        4,
        "声明 + 具名 + 通配两面全并入：{symbols:?}"
    );
    for symbol in &symbols {
        assert_eq!(
            symbol.visibility,
            Visibility::External,
            "闭包内全 External（含跨文件）：{} 为 {:?}",
            symbol.name,
            symbol.visibility
        );
    }
}

/// 正向（AC-2）：入口自带声明 + 具名 re-export + 通配 re-export ⇒ 顺序恒
/// `声明 → 具名 → 通配`，各段内按语句序。
#[test]
fn extract_element闭包混合序() {
    let temp = TempDir::new("closure-mixed-order");
    temp.write(
        "views/index.ts",
        "export function own(): string { return ''; }\n\
         export { namedFirst } from './named';\n\
         export { namedSecond } from './named';\n\
         export * from './starred';\n",
    );
    temp.write(
        "views/named.ts",
        "export function namedFirst(): string { return ''; }\nexport function namedSecond(): string { return ''; }\n",
    );
    temp.write(
        "views/starred.ts",
        "export function starFirst(): string { return ''; }\nexport interface StarType { x: number }\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["own", "namedFirst", "namedSecond", "starFirst", "StarType"],
        "声明段 → 具名段 → 通配段，段内按语句序"
    );
}

/// 边界（AC-3）：环 `a → b → a`（各含一条声明、互 `export *`）⇒ 零 panic、零无限递归，
/// 两符号各恰一次。
#[test]
fn extract_element闭环收敛() {
    let temp = TempDir::new("closure-cycle");
    temp.write(
        "views/a.ts",
        "export function fa(): string { return ''; }\nexport * from './b';\n",
    );
    temp.write(
        "views/b.ts",
        "export function fb(): string { return ''; }\nexport * from './a';\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/a.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(names, vec!["fa", "fb"], "环上两符号各恰一次：{symbols:?}");
}

/// 边界（AC-3）：菱形——入口 `export * from './l'` 与 `export * from './r'`，两者都
/// `export * from './leaf'` ⇒ `leaf` 的符号按 `(name, kind)` 恰一条。
#[test]
fn extract_element闭包菱形去重() {
    let temp = TempDir::new("closure-diamond");
    temp.write(
        "views/index.ts",
        "export * from './l';\nexport * from './r';\n",
    );
    temp.write("views/l.ts", "export * from './leaf';\n");
    temp.write("views/r.ts", "export * from './leaf';\n");
    temp.write(
        "views/leaf.ts",
        "export function shared(): string { return ''; }\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert_eq!(symbols.len(), 1, "菱形只留一条：{symbols:?}");
    assert_eq!(symbols[0].name, "shared");
}

/// 边界（AC-3）：去重键含 `kind`——两条路径带来**同名不同 kind**（`export type A` 与
/// `export function A`）⇒ 两条都在（去重不按名字或结构合并）。
#[test]
fn extract_element闭包去重键含kind() {
    let temp = TempDir::new("closure-dedupe-kind");
    temp.write(
        "views/index.ts",
        "export * from './l';\nexport * from './r';\n",
    );
    temp.write("views/l.ts", "export type Dup = { a: string };\n");
    temp.write(
        "views/r.ts",
        "export function Dup(): string { return ''; }\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert_eq!(symbols.len(), 2, "同名不同 kind 两条都在：{symbols:?}");
    let kinds: Vec<ApiSymbolKind> = symbols.iter().map(|symbol| symbol.kind).collect();
    assert_eq!(
        kinds,
        vec![ApiSymbolKind::Type, ApiSymbolKind::Function],
        "去重键 = (name, kind, owner)"
    );
}

/// 正向（type-only 传播）：`export type {…}` / `export type *` 只保留类型面——函数值
/// 被丢弃、class 只留类型（成员不随行）；值导出（同语句里的值 specifier / `export *`）
/// 不受影响。
#[test]
fn extract_element闭包type_only只留类型面() {
    let temp = TempDir::new("closure-type-only");
    temp.write(
        "views/index.ts",
        "export type { helper, Widget } from './impl';\nexport type * from './more';\n",
    );
    temp.write(
        "views/impl.ts",
        "export function helper(): void {}\nexport class Widget { run(): void {} }\n",
    );
    temp.write(
        "views/more.ts",
        "export function hidden(): void {}\nexport interface Shape { x: number }\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["helper", "Widget", "run", "new", "hidden", "Shape"],
        "type-only 只收窄面、不丢符号（值符号的类型含义仍可 `typeof`）：{symbols:?}"
    );
    for symbol in &symbols {
        assert_eq!(
            symbol.face,
            SymbolFace::Type,
            "全部符号只剩类型面：{symbols:?}"
        );
        assert!(symbol.type_only, "全部符号标记 type-only 来源：{symbols:?}");
    }
    for name in ["helper", "Widget", "run", "new", "hidden", "Shape"] {
        assert!(
            symbols.iter().any(|symbol| symbol.name == name),
            "`{name}` 以类型面在集：{symbols:?}"
        );
    }
    let widget = symbols
        .iter()
        .find(|symbol| symbol.name == "Widget")
        .expect("class 类型面保留");
    assert_eq!(widget.owner, None);
    let shape = symbols
        .iter()
        .find(|symbol| symbol.name == "Shape")
        .expect("interface 类型面保留");
    assert_eq!(shape.face, SymbolFace::Type);
}

/// 正向（type-only 与 value 同文件同名字）：visited 键必须带模式位——先 type-only
/// 后 value 到达同一文件时，值面不得被类型面的缓存吞掉；去重时 face 取并集。
#[test]
fn extract_element闭包type_only与value各展开一次() {
    let temp = TempDir::new("closure-type-only-mode");
    temp.write(
        "views/index.ts",
        "export type { T } from './mid';\nexport { T } from './mid';\n",
    );
    temp.write("views/mid.ts", "export { T } from './leaf';\n");
    temp.write("views/leaf.ts", "export class T { run(): void {} }\n");

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let t = symbols
        .iter()
        .find(|symbol| symbol.name == "T" && symbol.kind == ApiSymbolKind::Type)
        .expect("T 类型符号在集");
    assert_eq!(t.face, SymbolFace::Both, "type-only + value 并集 = Both");
    assert!(
        symbols
            .iter()
            .any(|symbol| symbol.name == "run" && symbol.owner.as_deref() == Some("T")),
        "value 路径的成员随行：{symbols:?}"
    );
}

/// 正向（class 具名透传）：`export { Widget as Renamed }` 把 class 与它的成员一起带出，
/// 类名与成员 owner 一起改成对外名，成员名不变。
#[test]
fn extract_element闭包class成员随别名改名() {
    let temp = TempDir::new("closure-class-alias");
    temp.write(
        "views/index.ts",
        "export { Widget as Renamed } from './widget';\n",
    );
    temp.write(
        "views/widget.ts",
        "export class Widget {\n  constructor() {}\n  run(): void {}\n  static open(): void {}\n}\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let renamed = symbols
        .iter()
        .find(|symbol| symbol.name == "Renamed")
        .expect("class 对外名改名");
    assert_eq!(renamed.kind, ApiSymbolKind::Type);
    assert_eq!(renamed.face, SymbolFace::Both);
    for member in ["new", "run", "open"] {
        let symbol = symbols
            .iter()
            .find(|symbol| symbol.name == member)
            .unwrap_or_else(|| panic!("成员 `{member}` 在集：{symbols:?}"));
        assert_eq!(
            symbol.owner.as_deref(),
            Some("Renamed"),
            "成员 owner 跟随别名"
        );
    }
}

/// 边界（去重键含 owner）：两个 class 的同名方法必须并存，不得按 `(name, kind)` 合并。
#[test]
fn extract_element闭包同名成员不同owner不合并() {
    let temp = TempDir::new("closure-member-owner");
    temp.write(
        "views/index.ts",
        "export * from './a';\nexport * from './b';\n",
    );
    temp.write("views/a.ts", "export class A { run(): void {} }\n");
    temp.write("views/b.ts", "export class B { run(): void {} }\n");

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let runs: Vec<&str> = symbols
        .iter()
        .filter(|symbol| symbol.name == "run")
        .map(|symbol| symbol.owner.as_deref().unwrap_or(""))
        .collect();
    assert_eq!(
        runs,
        vec!["A", "B"],
        "同名成员按 owner 各留一条：{symbols:?}"
    );
}

/// 正向（继承链）：同文件 `extends` 深链的公共成员克隆为派生 class 的成员；
/// private 成员不随行；own / 近祖先同名优先。
#[test]
fn extract_element继承链同文件父类成员() {
    let temp = TempDir::new("heritage-class-same-file");
    temp.write(
        "views/index.ts",
        "\
export class A {
  constructor() {}
  a(): void {}
}
export class B extends A {
  b(): void {}
}
export class Widget extends B {
  own(): void {}
  private hidden(): void {}
}
",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let count = |owner: &str, name: &str| {
        symbols
            .iter()
            .filter(|symbol| {
                symbol.kind == ApiSymbolKind::Function
                    && symbol.owner.as_deref() == Some(owner)
                    && symbol.name == name
            })
            .count()
    };
    for inherited in ["new", "a", "b", "own"] {
        assert_eq!(
            count("Widget", inherited),
            1,
            "Widget 继承/自有成员 `{inherited}` 恰一条：{symbols:?}"
        );
    }
    assert_eq!(count("A", "a"), 1, "祖先自己的成员仍在集");
    assert_eq!(count("B", "b"), 1, "中间祖先自己的成员仍在集");
    assert_eq!(count("Widget", "hidden"), 0, "private 成员不继承");
}

/// 正向（继承链）：跨文件具名 import 的父类——父类未被入口导出也在继承解析射程内。
#[test]
fn extract_element继承链跨文件import父类() {
    let temp = TempDir::new("heritage-class-import");
    temp.write("views/index.ts", "export { Widget } from './widget';\n");
    temp.write(
        "views/widget.ts",
        "import { Base } from './base';\nexport class Widget extends Base {\n  own(): void {}\n}\nexport class Other extends Base {\n  other(): void {}\n}\n",
    );
    temp.write(
        "views/base.ts",
        "export class Base {\n  run(): boolean { return true; }\n}\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let inherited = symbols
        .iter()
        .find(|symbol| symbol.name == "run")
        .unwrap_or_else(|| panic!("import 父类成员未继承：{symbols:?}"));
    assert_eq!(inherited.owner.as_deref(), Some("Widget"));
    assert_eq!(
        inherited.file, "views/base.ts",
        "继承成员保留定义文件（base.ts 未被入口导出）"
    );
    assert!(
        symbols
            .iter()
            .all(|symbol| !(symbol.name == "run" && symbol.owner.as_deref() == Some("Base"))),
        "未被导出的父类不产自己的成员：{symbols:?}"
    );
    assert!(
        symbols
            .iter()
            .all(|symbol| symbol.owner.as_deref() != Some("Other")),
        "具名名单外的派生类的继承成员 MUST NOT 虚增：{symbols:?}"
    );
}

/// 正向（继承链）：interface `extends` 链的成员复制到派生 interface。
#[test]
fn extract_element接口extends链成员() {
    let temp = TempDir::new("heritage-interface");
    temp.write(
        "views/index.ts",
        "\
export interface Base {
  run(): boolean;
}
export interface Widget extends Base {
  own(): void;
}
",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let run = symbols
        .iter()
        .find(|symbol| symbol.name == "run" && symbol.owner.as_deref() == Some("Widget"))
        .unwrap_or_else(|| panic!("interface 继承成员缺失：{symbols:?}"));
    assert_eq!(run.kind, ApiSymbolKind::Function);
    assert_eq!(run.returns, ApiType::Bool);
}

/// 边界（`implements` 不提供实现）：interface 声明的方法不因为 class `implements` 它
/// 就成为 class 的成员——实现必须来自 class body 或 `extends` 链。
#[test]
fn extract_element_implements不入继承链() {
    let temp = TempDir::new("heritage-implements");
    temp.write(
        "views/index.ts",
        "\
export interface I {
  run(): void;
}
export class Widget implements I {
  own(): void {}
}
",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert!(
        symbols
            .iter()
            .all(|symbol| !(symbol.name == "run" && symbol.owner.as_deref() == Some("Widget"))),
        "`implements` MUST NOT 把 interface 方法记成 class 成员：{symbols:?}"
    );
    assert!(
        symbols
            .iter()
            .any(|symbol| symbol.name == "run" && symbol.owner.as_deref() == Some("I")),
        "interface 自身成员仍按 owner = I 在集"
    );
}

/// 正向（别名）：继承成员随 class 别名同步改 owner（与 own 成员同一规则）。
#[test]
fn extract_element继承成员随别名同步owner() {
    let temp = TempDir::new("heritage-alias");
    temp.write(
        "views/index.ts",
        "export { Widget as Renamed } from './widget';\n",
    );
    temp.write(
        "views/widget.ts",
        "\
export class Base {
  run(): void {}
}
export class Widget extends Base {}
",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert!(
        symbols
            .iter()
            .any(|symbol| symbol.name == "run" && symbol.owner.as_deref() == Some("Renamed")),
        "继承成员 owner 跟随别名：{symbols:?}"
    );
}

/// 边界（type-only）：`export type { Widget }` 只留类型含义，但继承成员仍随类型面入集
/// （实例形状是类型承诺；只收窄面、不丢成员）。
#[test]
fn extract_element继承成员随type_only收窄面() {
    let temp = TempDir::new("heritage-type-only");
    temp.write(
        "views/index.ts",
        "export type { Widget } from './widget';\n",
    );
    temp.write(
        "views/widget.ts",
        "\
export class Base {
  run(): void {}
}
export class Widget extends Base {}
",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let run = symbols
        .iter()
        .find(|symbol| symbol.name == "run")
        .expect("继承成员随类型面入集");
    assert_eq!(run.owner.as_deref(), Some("Widget"), "owner = 派生类型");
    assert_eq!(run.face, SymbolFace::Type, "继承成员面收窄为类型");
    assert!(run.type_only, "继承成员标记 type-only 来源");
    let widget = symbols
        .iter()
        .find(|symbol| symbol.name == "Widget")
        .expect("Widget 类型面保留");
    assert_eq!(widget.face, SymbolFace::Type);
    assert!(widget.type_only);
}

/// 正向（barrel）：父类经 `export { Base } from './base'` 中转，继承解析沿 re-export 链
/// 找到声明（与入口具名名单互不干扰）。
#[test]
fn extract_element继承链经barrel解析父类() {
    let temp = TempDir::new("heritage-barrel");
    temp.write("views/index.ts", "export { Widget } from './barrel';\n");
    temp.write(
        "views/barrel.ts",
        "export { Widget } from './widget';\nexport { Base } from './base';\n",
    );
    temp.write(
        "views/widget.ts",
        "import { Base } from './barrel';\nexport class Widget extends Base {}\n",
    );
    temp.write(
        "views/base.ts",
        "export class Base {\n  run(): void {}\n}\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert!(
        symbols
            .iter()
            .any(|symbol| symbol.name == "run" && symbol.owner.as_deref() == Some("Widget")),
        "barrel 中转的父类成员未继承：{symbols:?}"
    );
}

/// 正向（default 导出）：`import Base from './base'` + `export default class Base` 的
/// 祖先解析走 default_declaration。
#[test]
fn extract_element继承链解析default导出父类() {
    let temp = TempDir::new("heritage-default");
    temp.write(
        "views/index.ts",
        "import Base from './base';\nexport class Widget extends Base {}\n",
    );
    temp.write(
        "views/base.ts",
        "export default class Base {\n  run(): void {}\n}\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert!(
        symbols
            .iter()
            .any(|symbol| symbol.name == "run" && symbol.owner.as_deref() == Some("Widget")),
        "default 导出父类成员未继承：{symbols:?}"
    );
}

/// 正向（隐式构造器）：class 自身与可解析继承链都未声明构造器 ⇒ 语言自动提供默认构造器，
/// 取数面补一条无参 `new`（构造器不单独成值，因此不算缺失）；interface 不补。
#[test]
fn extract_element隐式构造器补齐无参new() {
    let temp = TempDir::new("implicit-constructor");
    temp.write(
        "views/index.ts",
        "export class Widget {\n  run(): void {}\n}\nexport interface Shape {\n  area(): number;\n}\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let constructor = symbols
        .iter()
        .find(|symbol| symbol.name == "new" && symbol.owner.as_deref() == Some("Widget"))
        .unwrap_or_else(|| panic!("隐式构造器未补齐：{symbols:?}"));
    assert_eq!(
        constructor.kind,
        ApiSymbolKind::Function,
        "构造器是函数形态"
    );
    assert_eq!(constructor.face, SymbolFace::Value);
    assert!(constructor.params.is_empty(), "隐式构造器无参");
    assert_eq!(constructor.file, "views/index.ts", "file = 声明处");
    assert_eq!(constructor.line, 1, "line = class 声明行");
    assert!(
        !symbols
            .iter()
            .any(|symbol| symbol.name == "new" && symbol.owner.as_deref() == Some("Shape")),
        "interface 不补构造器：{symbols:?}"
    );
}

/// 边界（隐式构造器）：class 显式声明构造器时（含 `private`——语言不再补隐式构造器）
/// MUST NOT 再补无参 `new`；公共显式构造器照常入集（保留自己的参数面）。
#[test]
fn extract_element显式构造器不补隐式() {
    let temp = TempDir::new("explicit-constructor");
    temp.write(
        "views/index.ts",
        "export class Sealed {\n  private constructor() {}\n}\nexport class Open {\n  constructor(value: string) {}\n}\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert!(
        !symbols
            .iter()
            .any(|symbol| symbol.name == "new" && symbol.owner.as_deref() == Some("Sealed")),
        "private 构造器不产公共构造面，也不补隐式构造器：{symbols:?}"
    );
    let open: Vec<&ApiSymbol> = symbols
        .iter()
        .filter(|symbol| symbol.name == "new" && symbol.owner.as_deref() == Some("Open"))
        .collect();
    assert_eq!(open.len(), 1, "显式构造器恰一条：{symbols:?}");
    assert_eq!(open[0].params.len(), 1, "保留显式构造器的参数面");
}

/// 边界（隐式构造器）：继承链上已有构造器 ⇒ 由继承物化承担（保留祖先参数面），
/// MUST NOT 再补一条无参 `new`。
#[test]
fn extract_element继承构造器不补无参() {
    let temp = TempDir::new("inherited-constructor");
    temp.write(
        "views/index.ts",
        "class Base {\n  constructor(value: string) {}\n}\nexport class Widget extends Base {}\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let constructors: Vec<&ApiSymbol> = symbols
        .iter()
        .filter(|symbol| symbol.name == "new" && symbol.owner.as_deref() == Some("Widget"))
        .collect();
    assert_eq!(
        constructors.len(),
        1,
        "继承构造器恰一条（不再补无参）：{symbols:?}"
    );
    assert_eq!(
        constructors[0].params.len(),
        1,
        "继承物化保留祖先构造器的参数面"
    );
}

/// 边界（AC-3）：同一输入连续两次调用 ⇒ 逐字段相等（零哈希序依赖）；顺序同时与「精确
/// 名单与通配等价」用例互证。
#[test]
fn extract_element闭包稳定序() {
    let temp = TempDir::new("closure-stable");
    temp.write(
        "views/index.ts",
        "export { a } from './x';\nexport * from './y';\nexport { c } from './x';\n",
    );
    temp.write(
        "views/x.ts",
        "export function a(): string { return ''; }\nexport function c(): string { return ''; }\n",
    );
    temp.write("views/y.ts", "export interface Y { value: string }\n");

    let elements = [element("App.Frontend.Views", &["views/"])];
    let first = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let second = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert_eq!(first, second, "两次调用逐字段相等（稳定序）");
    let names: Vec<&str> = first.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(names, vec!["a", "c", "Y"], "具名段在前、通配段在后");
}

/// 边界（AC-2 空面，逐值迭代 3 值）：入口空源 / 仅注释 / `export * from './x'` 而
/// `./x` 零导出 ⇒ 空集。
#[test]
fn extract_element闭包空面() {
    let temp = TempDir::new("closure-empty-faces");
    temp.write("views/blank.ts", "");
    temp.write("views/comments.ts", "// 只有注释\nexport {};\n");
    temp.write("views/empty-target.ts", "export * from './nothing';\n");
    temp.write("views/nothing.ts", "// 零导出\n");

    let elements = [element("App.Frontend.Views", &["views/"])];
    for entry in [
        "views/blank.ts",
        "views/comments.ts",
        "views/empty-target.ts",
    ] {
        let symbols = extract_element(temp.root(), &elements, &elements[0], entry);
        assert!(symbols.is_empty(), "空面即空集（{entry}）：{symbols:?}");
    }
}

/// 边界（AC-2 规模，规模迭代 2 夹具）：入口 500 条具名 re-export ⇒ 500 符号零截断零
/// 重复；目标文件 1000 条通配语句 ⇒ 不 panic（环防键命中的重复语句被跳过）。
#[test]
fn extract_element闭包规模() {
    let named = TempDir::new("closure-scale-named");
    let mut target = String::new();
    let mut entry = String::new();
    for index in 0..500 {
        target.push_str(&format!("export function op{index}(): void {{}}\n"));
        entry.push_str(&format!("export {{ op{index} }} from './x';\n"));
    }
    named.write("views/x.ts", &target);
    named.write("views/index.ts", &entry);
    let elements = [element("App.Frontend.Views", &["views/"])];
    let symbols = extract_element(named.root(), &elements, &elements[0], "views/index.ts");
    assert_eq!(symbols.len(), 500, "500 条具名 re-export 零截断");
    let mut names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 500, "500 条零重复");

    let starred = TempDir::new("closure-scale-star");
    let mut many = String::new();
    let mut stars = String::new();
    for index in 0..1000 {
        many.push_str(&format!("export function fn{index}(): void {{}}\n"));
    }
    for _ in 0..1000 {
        stars.push_str("export * from './x';\n");
    }
    starred.write("views/x.ts", &many);
    starred.write("views/index.ts", &stars);
    let wide = extract_element(starred.root(), &elements, &elements[0], "views/index.ts");
    assert_eq!(
        wide.len(),
        1000,
        "1000 条通配语句不 panic、不重复（环防键跳过重复目标）"
    );
}

/// 边界（AC-4）：`elements = []`（无任何归属）⇒ 所有 re-export 目标判 `Owner::None`
/// 被拒，只剩入口自身的声明。
#[test]
fn extract_element闭包elements空表() {
    let temp = TempDir::new("closure-no-elements");
    temp.write(
        "views/index.ts",
        "export function own(): string { return ''; }\nexport { far } from './far';\n",
    );
    temp.write(
        "views/far.ts",
        "export function far(): string { return ''; }\n",
    );

    let owner = element("App.Frontend.Views", &["views/"]);
    let empty: [ArchiElement; 0] = [];
    let symbols = extract_element(temp.root(), &empty, &owner, "views/index.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(names, vec!["own"], "零归属 ⇒ re-export 全拒、入口声明保留");
}

/// 边界（AC-4，逐值迭代 2 值）：元素表**仅本元素**且 `path` 是文件型入口 ⇒ 兄弟文件
/// 无元素认领、re-export 全拒（入口声明保留）；500 元素表 ⇒ 零 panic、归属仍单点。
#[test]
fn extract_element闭包元素表极端() {
    let single = TempDir::new("closure-single-element");
    single.write(
        "views/index.ts",
        "export function own(): string { return ''; }\nexport { sibling } from './sibling';\n",
    );
    single.write(
        "views/sibling.ts",
        "export function sibling(): string { return ''; }\n",
    );
    // 文件型 `path`：本元素的归属面只有入口自身，兄弟文件无主
    let lone = [element("App.Frontend.Views.Welcome", &["views/index.ts"])];
    let symbols = extract_element(single.root(), &lone, &lone[0], "views/index.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(names, vec!["own"], "兄弟文件无主 ⇒ re-export 被拒");

    // 500 元素表：归属仍单点（`OwnerIndex` 只建一次），结果不变
    let crowded = TempDir::new("closure-many-elements");
    crowded.write("views/index.ts", "export { far } from './far';\n");
    crowded.write(
        "views/far.ts",
        "export function far(): string { return ''; }\n",
    );
    let mut elements: Vec<ArchiElement> = Vec::new();
    for index in 0..499 {
        elements.push(element(
            &format!("App.Frontend.Bulk{index}"),
            &[&format!("views/bulk{index}/")],
        ));
    }
    elements.push(element("App.Frontend.Views", &["views/"]));
    let subject = elements.last().expect("本元素在表尾");
    let symbols = extract_element(crowded.root(), &elements, subject, "views/index.ts");
    assert_eq!(symbols.len(), 1, "500 元素表下归属仍正确：{symbols:?}");
    assert_eq!(symbols[0].name, "far");
}

/// 异常（AC-4，表驱动 3 行）：三条 re-export——① 目标归属本元素子树 ② 归属另一元素
/// ③ 无元素认领 ⇒ 只 ① 入集，其余零符号零 panic。
///
/// 「两元素等长前缀」一态随 `Owner::Ambiguous` 退役：同根由装载期停摆拦下，归属只剩
/// 「有主 / 无主」两态，该第三态已不可构造。
#[test]
fn extract_element闭包同元素约束三值() {
    let temp = TempDir::new("closure-owner-four");
    temp.write(
        "views/agent/index.ts",
        "export { ownOp } from './input/a';\n\
         export { otherOp } from '../other/o';\n\
         export { orphanOp } from '../../shared/s';\n",
    );
    temp.write(
        "views/agent/input/a.ts",
        "export function ownOp(): string { return ''; }\n",
    );
    temp.write(
        "views/other/o.ts",
        "export function otherOp(): string { return ''; }\n",
    );
    temp.write(
        "shared/s.ts",
        "export function orphanOp(): string { return ''; }\n",
    );

    let elements = [
        element("App.Frontend.Components.Agent", &["views/agent/"]),
        element(
            "App.Frontend.Components.Agent.Input",
            &["views/agent/input/"],
        ),
        element("App.Frontend.Components.Other", &["views/other/"]),
    ];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/agent/index.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["ownOp"],
        "只有子树命中的一条入集（另一元素 / 无主两条全拒）"
    );
    assert_eq!(
        symbols[0].file, "views/agent/input/a.ts",
        "入集符号仍如实带目标文件"
    );
}

/// 异常（AC-4）：目标归属 `…Components.AgentFoo`（裸前缀相同、按 `.` 分段比较不等）⇒
/// 不入集；对照 `…Components.Agent.Input` 入集。
#[test]
fn extract_element闭包分段前缀不误认() {
    let temp = TempDir::new("closure-segment-prefix");
    temp.write(
        "views/agent/index.ts",
        "export { fooOp } from '../agentfoo/a';\nexport { childOp } from './input/b';\n",
    );
    temp.write(
        "views/agentfoo/a.ts",
        "export function fooOp(): string { return ''; }\n",
    );
    temp.write(
        "views/agent/input/b.ts",
        "export function childOp(): string { return ''; }\n",
    );

    let elements = [
        element("App.Frontend.Components.Agent", &["views/agent/"]),
        element(
            "App.Frontend.Components.Agent.Input",
            &["views/agent/input/"],
        ),
        element("App.Frontend.Components.AgentFoo", &["views/agentfoo/"]),
    ];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/agent/index.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["childOp"],
        "裸前缀相同的兄弟元素不被误认（分段比较）：{symbols:?}"
    );
}

/// 异常（AC-4，逐值迭代 4 值）：仓外包 / 不在盘 / 非 TS 目标（`.json` / `.css`）⇒ 静默
/// 跳过：零符号、零 panic（入口自身声明照常产出）。
#[test]
fn extract_element闭包解析失败静默跳过() {
    let temp = TempDir::new("closure-unresolved");
    temp.write(
        "views/agent/index.ts",
        "export function own(): string { return ''; }\n\
         export { extOp } from 'react-resizable-panels';\n\
         export { missingOp } from './not-on-disk';\n\
         export { jsonOp } from './data.json';\n\
         export { cssOp } from './style.css';\n",
    );
    temp.write("views/agent/data.json", "{\"a\": 1}\n");
    temp.write("views/agent/style.css", ".a { color: red }\n");

    let elements = [element("App.Frontend.Components.Agent", &["views/agent/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/agent/index.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["own"],
        "仓外包 / 不在盘 / 非 TS 目标静默跳过：{symbols:?}"
    );
}

/// 边界（entry 边界，表驱动 4 行）：`entry` 超长（>1000 chars）/ 含 emoji 与 `\n` /
/// 零扩展名 / 含 `\0` ⇒ 空集或正常返回，零 panic。
#[test]
fn extract_element的entry边界() {
    let temp = TempDir::new("closure-entry-boundary");
    temp.write(
        "views/index.ts",
        "export function own(): string { return ''; }\n",
    );

    let elements = [element("App.Frontend.Views", &["views/"])];
    let long = format!("views/{}.ts", "a".repeat(1200));
    assert!(long.chars().count() > 1000, "夹具应超 1000 chars");
    let cases = [
        long,
        "views/🎯\nemoji.ts".to_owned(),
        "views/no-extension".to_owned(),
        format!("views/x{}.ts", '\0'),
    ];
    for entry in &cases {
        let symbols = extract_element(temp.root(), &elements, &elements[0], entry);
        assert!(
            symbols.is_empty(),
            "异常 entry 不 panic、不猜符号（{entry:?}）：{symbols:?}"
        );
    }

    // 对照：合法 entry 正常返回（异常 entry 零共享状态）
    let normal = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    assert_eq!(normal.len(), 1, "合法入口不受影响：{normal:?}");
}

/// 边界（element 边界，表驱动 3 行）：`path` 空（容器）/ `fqn` 空串 / `fqn` 超长 ⇒
/// 零 panic；`path` 空 ⇒ 归属判据恒 `None`（re-export 全拒，入口声明保留）。
#[test]
fn extract_element的element边界() {
    let temp = TempDir::new("closure-element-boundary");
    temp.write(
        "views/index.ts",
        "export function own(): string { return ''; }\nexport { far } from './far';\n",
    );
    temp.write(
        "views/far.ts",
        "export function far(): string { return ''; }\n",
    );

    let long_fqn = format!("App.{}", "a".repeat(1500));
    let container = element("App.Frontend.Container", &[]);
    let cases = [
        element("App.Frontend.Container", &[]),
        element("", &["views/"]),
        element(&long_fqn, &["views/"]),
    ];
    for subject in &cases {
        let symbols = extract_element(
            temp.root(),
            std::slice::from_ref(&container),
            subject,
            "views/index.ts",
        );
        assert!(
            !symbols.iter().any(|symbol| symbol.name == "far"),
            "异常元素面下 re-export 不被放行（{}）：{symbols:?}",
            subject.fqn
        );
        assert!(
            symbols.iter().any(|symbol| symbol.name == "own"),
            "入口自身声明照常产出（{}）",
            subject.fqn
        );
    }
}

/// 正向（AC-6）：Rust 元素分支与 `rust::extract_crate` 逐字段相等（含 `file`），
/// `elements` / `element` 不参与分派。
#[test]
fn extract_element的rust分支与extract_crate同源() {
    let temp = TempDir::new("closure-rust-branch");
    temp.write(
        "crates/x/src/lib.rs",
        "mod op;\npub use op::run;\n\npub struct Handle;\n",
    );
    temp.write(
        "crates/x/src/op.rs",
        "pub fn run(input: &str) -> String {\n    String::new()\n}\n",
    );

    let elements = [element("App.Core.X", &["crates/x/"])];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "crates/x/src/lib.rs");
    let from_crate = super::rust::extract_crate(temp.root(), "crates/x/src/lib.rs", &[]);
    assert_eq!(
        symbols, from_crate,
        "Rust 分支即 extract_crate（逐字段相等，含 file）"
    );
    let run = symbols
        .iter()
        .find(|symbol| symbol.name == "run")
        .expect("子模块的 run 在案");
    assert_eq!(
        run.file, "crates/x/src/op.rs",
        "`file` = 子模块文件（MUST NOT 是入口串）"
    );
}

/// 边界（AC-8 / 单点源码自证）：闭包只减不增与「零第二份解析 / 归属」的机械面——
/// `pub fn extract_element(` 恰 1 处、`format!("{}.",…)` 恰 1 处（分段前缀而非裸
/// `starts_with`）、`TsResolver::new` / `OwnerIndex::build` / 环防键各恰 1 处、
/// `api/` 内零第二份解析器与归属判据、零 `unresolved` 写入。
#[test]
fn 闭包边界单点源码自证() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("pub fn extract_element(").count(),
        1,
        "整元素导出集入口恰 1 处"
    );
    assert_eq!(
        source.matches("format!(\"{ancestor}.\")").count(),
        1,
        "FQN 按 `.` 分段比较恰 1 处（`is_descendant_fqn` 单点，MUST NOT 裸 `starts_with`）"
    );
    assert_eq!(
        source.matches("TsResolver::new").count(),
        1,
        "specifier 解析单点只构造一次（每元素一次）"
    );
    assert_eq!(
        source.matches("OwnerIndex::build").count(),
        1,
        "归属索引只建一次"
    );
    assert_eq!(
        source
            .matches("BTreeSet<(String, bool, Option<Vec<String>>)>")
            .count(),
        1,
        "环防键形态恰 1 处"
    );
    for needle in [
        "oxc_resolver",
        "TsconfigOptions",
        "fn owner_of",
        "prefix_matches",
    ] {
        assert!(
            !source.contains(needle),
            "`extract/mod.rs` MUST NOT 命中 `{needle}`（零第二份解析 / 归属）"
        );
    }
    assert!(
        !source.contains("ArchiUnresolvedFile") && !source.contains("unresolved.push"),
        "取数器零 `unresolved` 写入（那是依赖边抽取的账）"
    );

    // 同目录族的其余产品文件同样零第二份解析 / 归属
    for (path, text) in [
        ("check.rs", include_str!("../check.rs")),
        ("format.rs", include_str!("../format.rs")),
        ("naming.rs", include_str!("../naming.rs")),
        ("paths.rs", include_str!("../paths.rs")),
        ("extract/ts.rs", include_str!("ts.rs")),
        ("extract/rust.rs", include_str!("rust.rs")),
    ] {
        for needle in [
            "oxc_resolver",
            "Resolver::new",
            "TsconfigOptions",
            "fn owner_of",
            "prefix_matches",
        ] {
            assert!(
                !text.contains(needle),
                "`api/{path}` MUST NOT 命中 `{needle}`（零第二份解析 / 归属）"
            );
        }
    }
}

/// 边界（design「私有签名变化」段）：`Closure` 及私有辅助全部**私有**（零 `pub` 命中），
/// 只经 `extract_element` 行为面观测（MUST NOT 为可测性升格）。
#[test]
fn 闭包辅助保持私有() {
    let source = include_str!("mod.rs");
    for private in [
        "pub struct Closure",
        "pub fn collect",
        "pub fn reexport_ok",
        "pub fn export_target",
        "pub fn visited_key",
        "pub fn dedupe",
        "pub fn keeps",
    ] {
        assert!(
            !source.contains(private),
            "闭包辅助 MUST NOT 升格为公开面：`{private}`"
        );
    }
    for defined in [
        "struct Closure<'a>",
        "fn collect(&mut self",
        "fn reexport_ok(",
        "fn export_target(",
        "fn visited_key(",
        "fn dedupe(",
        "fn keeps(",
        "fn keeps_symbol(",
    ] {
        assert_eq!(
            source.matches(defined).count(),
            1,
            "私有辅助各恰 1 处定义：`{defined}`"
        );
    }
}

/// 边界（AC-5 真值源 / design「类型定义」表）：`ApiSymbol.file` 非 `Option`、紧邻
/// `line`（中间无第二个字段），产品侧 5 处构造点各带 `file:`。
#[test]
fn api_symbol_file字段形状() {
    let source = include_str!("mod.rs");
    assert!(
        source.contains("pub file: String,"),
        "`file` 是非 `Option` 的 `String`"
    );
    assert!(
        !source.contains("pub file: Option"),
        "`file` MUST NOT 是 `Option`（每个符号都有定义文件）"
    );
    let line_at = source.find("pub line: u32").expect("`line` 字段在案");
    let file_at = source.find("pub file: String").expect("`file` 字段在案");
    assert!(file_at > line_at, "`file` 紧随 `line`");
    let between = &source[line_at + "pub line: u32,".len()..file_at];
    assert!(
        !between.contains("    pub "),
        "`file` 与 `line` 相邻（中间无第二个字段）：{between}"
    );

    // 产品侧构造点：`ts::{push_signature,push_type,implicit_constructor,extract_protocol}` 与
    // `rust::{push_type,function_symbol,extract_protocol}`
    for (path, text, expected) in [
        ("extract/ts.rs", include_str!("ts.rs"), 7usize),
        ("extract/rust.rs", include_str!("rust.rs"), 5usize),
    ] {
        assert_eq!(
            text.matches("file: file.to_owned(),").count(),
            expected,
            "`{path}` 恰 {expected} 处构造点各落 `file`"
        );
    }
}

/// 边界（design「修改文件」表模块 doc）：`extract/mod.rs` 的边界句在案——`extract_element`
/// 与 `rust::extract_crate` 按入口与闭包内目标文件读盘、零写盘、零 spawn；TS 分支已走
/// 入口导出闭包。
#[test]
fn 模块doc边界句在案() {
    let source = include_str!("mod.rs");
    for phrase in ["按入口与闭包内目标文件", "零写盘、零 spawn", "入口导出闭包"]
    {
        assert!(
            source.contains(phrase),
            "模块 doc 边界句在案：`{phrase}` 缺失"
        );
    }
}

// ---------------------------------------------------------------------------
// `ApiType` / `ApiSymbol` 字段面：C2 / DD16
// ---------------------------------------------------------------------------

/// 修改（AC-7 / AC-8）：`ApiType` 变体恰 10（无 `Outcome`）；`ApiSymbol` 字段面 12 项
/// （`throw` 紧跟 `returns`）；`api/extract/mod.rs` 代码面零 `ApiType::Outcome` / `Outcome(`
/// 残留；本文件 `ApiSymbol` 字面量恰 1 处（`symbol` 工厂）并已补 `throw: None`。
#[test]
fn ApiType十变体与ApiSymbol字段面() {
    let source = include_str!("mod.rs");

    // `ApiType` 变体恰 10
    let enum_body = source
        .split_once("pub enum ApiType {")
        .expect("`ApiType` 定义在案")
        .1
        .split_once("\n}\n")
        .expect("`ApiType` 体收口")
        .0;
    let variants: Vec<&str> = enum_body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("///"))
        .collect();
    assert_eq!(
        variants.len(),
        10,
        "`ApiType` 恰十变体（删 `Outcome`，11 → 10）：{variants:?}"
    );
    assert!(!enum_body.contains("Outcome"), "`ApiType` 体内零 `Outcome`");

    // `ApiSymbol` 字段面 12 项，`throw` 紧跟 `returns`
    let symbol_body = source
        .split_once("pub struct ApiSymbol {")
        .expect("`ApiSymbol` 定义在案")
        .1
        .split_once("\n}\n")
        .expect("`ApiSymbol` 体收口")
        .0;
    let fields: Vec<&str> = symbol_body
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("pub "))
        .collect();
    assert_eq!(fields.len(), 12, "字段面恰 12 项：{fields:?}");
    let returns_at = fields
        .iter()
        .position(|field| field.starts_with("pub returns:"))
        .expect("`returns` 字段在案");
    assert_eq!(
        fields[returns_at + 1],
        "pub throw: Option<ApiType>,",
        "`throw` 紧跟 `returns`"
    );

    // 代码面零 `Outcome` 残留（剔注释行）
    for line in source.lines().filter(|l| !l.trim_start().starts_with("//")) {
        assert!(
            !line.contains("ApiType::Outcome") && !line.contains("Outcome("),
            "`api/extract/mod.rs` 代码面零 `Outcome` 残留：{line}"
        );
    }

    // 本文件零 `ApiSymbol` 字面量（`symbol` 工厂随签名归一夹具退役）
    let this = include_str!("mod_test.rs");
    let literals = this
        .lines()
        .filter(|line| line.trim() == "ApiSymbol {")
        .count();
    assert_eq!(
        literals, 0,
        "本文件零 `ApiSymbol` 字面量（测试侧不另造字面量，工厂已退役）"
    );
}

// ---------------------------------------------------------------------------
// 实现导出集排除协议文件（本变更）
// ---------------------------------------------------------------------------

/// 正向 / 边界：`extract_element` 的实现导出集不把协议文件读进来——Rust 入口
/// `#[path = "lib.i.rs"] mod api_gen; pub use api_gen::*;` 不带走 `.i.rs` 声明
/// （`#[path] mod api_gen` 不再让协议自证）；TS 经 `export * from './index.i'` 也不
/// 把 `.i.ts` 声明带进实现导出集。
#[test]
fn extract_element实现导出集排除协议文件() {
    let temp = TempDir::new("protocol-excluded");
    temp.write(
        "src/alpha/lib.rs",
        "#[path = \"lib.i.rs\"]\nmod api_gen;\npub use api_gen::*;\npub fn load() {}\n",
    );
    temp.write(
        "src/alpha/lib.i.rs",
        "pub trait Ops {\n    fn generated(&self);\n}\npub struct GenType;\n",
    );
    let mut rust_element = element("App.Core.Alpha", &["src/alpha/"]);
    rust_element.entry = Some("src/alpha/lib.rs".to_owned());
    rust_element.api = Some("src/alpha/lib.i.rs".to_owned());
    let elements = vec![rust_element];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "src/alpha/lib.rs");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert!(
        names.contains(&"load"),
        "Rust 实现导出集含实现 op：{names:?}"
    );
    for hidden in ["generated", "GenType", "Ops"] {
        assert!(
            !names.contains(&hidden),
            "Rust 协议文件不进实现导出集（零 {hidden}）：{names:?}"
        );
    }
    assert!(
        symbols.iter().all(|symbol| !symbol.file.ends_with(".i.rs")),
        "符号 file 不来自协议文件：{:?}",
        symbols
            .iter()
            .map(|symbol| symbol.file.as_str())
            .collect::<Vec<_>>()
    );

    temp.write(
        "views/index.ts",
        "export function load(): string { return ''; }\nexport * from './index.i';\n",
    );
    temp.write(
        "views/index.i.ts",
        "export declare function generated(): void;\nexport interface GenType { id: string; }\n",
    );
    let mut ts_element = element("App.Views.Index", &["views/"]);
    ts_element.entry = Some("views/index.ts".to_owned());
    ts_element.api = Some("views/index.i.ts".to_owned());
    let elements = vec![ts_element];
    let symbols = extract_element(temp.root(), &elements, &elements[0], "views/index.ts");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert!(names.contains(&"load"), "TS 实现导出集含实现 op：{names:?}");
    for hidden in ["generated", "GenType"] {
        assert!(
            !names.contains(&hidden),
            "TS 协议文件不进实现导出集（零 {hidden}）：{names:?}"
        );
    }
}
