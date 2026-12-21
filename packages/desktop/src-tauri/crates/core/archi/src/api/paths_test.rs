//! `api::paths` 的单元测试：`<root>` 归一两步法（不去扩展名）、三类路径派生
//! （契约 / schema / 生成物）、入口三态与两值 `EntryProblem`、范围判据原语、
//! `#[path]` 值退化为生成物文件名、跨目录 `$ref` 前缀、分层目录段与语言判定。
//!
//! 零 mock：`entry_state` / `generated_path` 的存在性探测用真实临时目录落空文件
//! （零内容即足以驱动分支），其余函数零 IO；`foundation::layout` 的真实派生值是
//! 前缀断言的基准（路径单点即被测语义）。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::layout::archi_models_dir;

use crate::api::emit::ts::render as render_ts;
use crate::api::emit::{EmitTarget, ModuleRef};
use crate::api::mod_test::{declare_ancestors, mirrored_schema_text, reexport_def};
use crate::api::{load_contracts, meta, render_all};
use crate::dto::{ApiStatus, ArchiElement, ElementKind, EntryAbsence, NodeMark};
use crate::parse::{SourceParser, TomlParser};

use super::paths::{
    checked_root, contract_path, crate_root, dir_segments, directory, duplicate_entry,
    duplicate_root, entry_state, generated_kind, generated_path, generated_rel, generation_entry,
    is_fqn, is_generated_file_name, is_module_segment, is_rust_keyword, language_of, leaf_name,
    main_root, module_name, normalize_root, range_covers, ranges_overlap, ranges_strictly_held,
    ref_relative, rust_module_path, schema_fqn, schema_path, ts_import_specifier, within_path,
    EntryForm, EntryProblem, EntryState, GeneratedKind, Language, RootConflict,
};

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-api-paths-test-{}-{}-{}",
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

    /// 落一个空的 repo 相对文件（自动建父目录；`entry_state` 只看 `is_file`）。
    fn touch(&self, relative: &str) {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录失败");
        }
        fs::write(&path, "").expect("落文件失败");
    }

    /// 落一个 repo 相对文件（带内容；模型 / 契约 / 入口源文）。
    fn write(&self, relative: &str, content: &str) {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录失败");
        }
        fs::write(&path, content).expect("写文件失败");
    }

    /// 落模型（`.dev-team/architecture/graph/model/01-test.toml`）。
    ///
    /// 叶元素的祖先链自动补齐：`render_all` 的元素表经 `dto::graph_view` 取数，
    /// 缺祖先即 `orphanHierarchy` 结构错（fail-closed）。
    fn write_model(&self, content: &str) {
        self.write(
            ".dev-team/architecture/graph/model/01-test.toml",
            &declare_ancestors(content),
        );
    }

    /// 落两资产：文档（`<archi_models_dir>/<分层目录…>/<叶段>.md`，只为「在盘」这一事实）+
    /// 手写接口定义原文（`.schema.json`）。渲染的输入面是接口定义，两资产成对落盘。
    fn write_contract(&self, fqn: &str, schema: &str) {
        let path = contract_path(self.root(), fqn).expect("测试 FQN 恒为合法形态");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建契约目录失败");
        }
        fs::write(&path, super::mod_test::doc_of(fqn)).expect("写契约失败");
        let schema_path = super::paths::schema_path(self.root(), fqn).expect("合法 FQN");
        fs::write(schema_path, schema).expect("写接口定义失败");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 元素构造器（`path` 原文直传，不经归一——归一是被测行为）。
fn element(fqn: &str, paths: &[&str]) -> ArchiElement {
    ArchiElement {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        api: ApiStatus::Declared,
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

/// 路径的 `..` / `.` 段清单（目录穿越自证）。
fn dot_segments(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|component| match component {
            Component::ParentDir => Some("..".to_owned()),
            Component::CurDir => Some(".".to_owned()),
            _ => None,
        })
        .collect()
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
// normalize_root：两步归一（不去扩展名）
// ---------------------------------------------------------------------------

/// 正向（D2）：`./` 前缀、`\` 分隔、尾 `/` 三形态归一到同一串，且等于无前缀无尾
/// 斜杠形态（四写法逐字相等）。
#[test]
fn normalize_root四写法逐字相等() {
    let expected = "packages/desktop/src-tauri/crates/infra/archi";
    let cases = [
        "./packages/desktop/src-tauri/crates/infra/archi/",
        "packages\\desktop\\src-tauri\\crates\\infra\\archi",
        "packages/desktop/src-tauri/crates/infra/archi",
        "packages/desktop/src-tauri/crates/infra/archi/",
    ];
    for raw in cases {
        assert_eq!(
            normalize_root(raw),
            expected,
            "四写法归一后逐字相等：{raw:?}"
        );
    }
}

/// 边界（D2 反例在案）：MUST NOT 去文件扩展名——前端单文件元素的 `<root>` 保留
/// `.tsx`，否则生成物文件名会错位。
#[test]
fn normalize_root不去文件扩展名() {
    assert_eq!(
        normalize_root("./packages/desktop/src/views/architecture.tsx"),
        "packages/desktop/src/views/architecture.tsx",
        "扩展名是模块身份的一部分"
    );
}

/// 边界：空串 / 仅 `./` / `.` / `/` / 中段双斜杠 / 超长输入 → 不 panic 且结果可判。
#[test]
fn normalize_root边界值零panic() {
    for raw in ["", "./", ".", "/", "a//b"] {
        let once = normalize_root(raw);
        // 中段双斜杠不折叠，但必须幂等（调用方按单次归一结果比对）
        assert_eq!(
            normalize_root(&once),
            once,
            "归一结果自身必须是不动点：{raw:?}"
        );
    }
    assert_eq!(normalize_root(""), "", "空串归空串");
    assert_eq!(normalize_root("./"), "", "仅 `./` 归空串");
    assert_eq!(normalize_root("/"), "", "仅 `/` 归空串");
    assert_eq!(normalize_root("a//b"), "a//b", "中段双斜杠不折叠");

    let long = "a".repeat(1200);
    assert_eq!(normalize_root(&long), long, "超长输入原样返回");
}

/// 边界：任一形态归一两次 == 归一一次（幂等是 diff 门稳定的前提）。
#[test]
fn normalize_root幂等() {
    for raw in ["./a/b/", "a\\b\\", "packages/desktop/src/views/x.tsx"] {
        let once = normalize_root(raw);
        assert_eq!(
            normalize_root(&once),
            once,
            "normalize(normalize(x)) == normalize(x)：{raw:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// contract_path / schema_path：同目录、分层目录段
// ---------------------------------------------------------------------------

/// 正向（AC-4）：`App.Backend.Infra.ArchiRuntime` → `<archi_models_dir>/App/Backend/Infra/...`
/// （FQN 段链去掉叶段）；两函数父目录逐字相等、均以 `archi_models_dir(root)` 为前缀
/// （零行内段名）。
#[test]
fn contract_path与schema_path同目录同前缀() {
    let root = Path::new("/ws");
    let fqn = "App.Backend.Infra.ArchiRuntime";

    let contract = contract_path(root, fqn).expect("合法 FQN 应可派生");
    let schema = schema_path(root, fqn).expect("合法 FQN 应可派生");

    assert_eq!(
        contract.parent(),
        schema.parent(),
        "契约与 schema 必须同目录"
    );
    assert_eq!(
        contract
            .parent()
            .and_then(|parent| parent.file_name())
            .map(|name| name.to_string_lossy().into_owned()),
        Some("Infra".to_owned()),
        "目录末段 = 父 FQN 末段"
    );
    assert_eq!(
        contract
            .file_name()
            .map(|name| name.to_string_lossy().into_owned()),
        Some(format!("{}.md", leaf_name(fqn))),
        "契约文件名 = <叶段>.md"
    );
    assert_eq!(
        schema
            .file_name()
            .map(|name| name.to_string_lossy().into_owned()),
        Some(format!("{}.schema.json", leaf_name(fqn))),
        "schema 文件名 = <叶段>.schema.json"
    );
    assert_eq!(
        contract.parent(),
        Some(
            archi_models_dir(root)
                .join("App")
                .join("Backend")
                .join("Infra")
                .as_path()
        ),
        "目录段 = FQN 段链去叶段（App.Backend.Infra → App/Backend/Infra）"
    );
}

/// 边界：单段 FQN 落契约目录根（无分层段）；含 emoji 的合法 FQN → 路径可判且零目录
/// 穿越（不含 `..` 段）；形态非法的 FQN → `None`。
#[test]
fn contract_path顶层落契约目录根且零穿越() {
    let root = Path::new("/ws");
    assert_eq!(
        contract_path(root, "App")
            .and_then(|path| path.parent().map(|parent| parent.to_path_buf())),
        Some(directory(root)),
        "单段 FQN 落契约目录根"
    );
    assert_eq!(
        contract_path(root, "App.Backend")
            .and_then(|path| path.parent().map(|parent| parent.to_path_buf())),
        Some(directory(root).join("App")),
        "根段参与目录分层（只去掉叶段）"
    );

    for fqn in ["App.🎯.Target", "App.Core.Alpha"] {
        let path = contract_path(root, fqn).expect("合法 FQN 应可派生");
        assert!(
            dot_segments(&path).is_empty(),
            "契约路径 MUST NOT 含目录穿越段：{fqn:?} → {path:?}"
        );
        assert!(
            path.starts_with(archi_models_dir(root)),
            "契约路径恒在 archi_models_dir 之下：{fqn:?}"
        );
    }
}

/// 边界（路径形态校验，安全边界）：绝对路径 / 盘符 / `..` 段 / 空段 / 空串的 FQN
/// 一律 `None`——放行即让 `root.join(fqn)` 替换 base 或上溯，把 `is_file()` 探测
/// 变成任意文件读、把工具 crate 的写盘变成任意文件写。
#[test]
fn contract_path与schema_path拒收越界形态() {
    let root = Path::new("/ws");
    for fqn in [
        "",
        ".",
        "..",
        "App..Target",
        "App.",
        ".App",
        "../App.Core.Alpha",
        "App/../../etc/passwd",
        "/abs/path/Fqn",
        r"C:\windows\x",
        r"App.Core.Alpha\x",
    ] {
        assert_eq!(contract_path(root, fqn), None, "契约路径拒收：{fqn:?}");
        assert_eq!(schema_path(root, fqn), None, "schema 路径拒收：{fqn:?}");
    }
}

// ---------------------------------------------------------------------------
// generated_path：入参是入口（落点 = 入口同级）
// ---------------------------------------------------------------------------

/// 正向（AC-3）：crate / 子目录模块 / 文件型根三种入口形态的落点均为
/// `<入口目录>/<入口主干>.i.<后缀>`——入口同级，不再回元素根同级。
#[test]
fn generated_path三种入口形态() {
    let root = Path::new("/ws");
    let cases = [
        (
            "crates/infra/archi/src/lib.rs",
            GeneratedKind::Rust,
            "/ws/crates/infra/archi/src/lib.i.rs",
        ),
        (
            "crates/core/archi/src/scan/mod.rs",
            GeneratedKind::Rust,
            "/ws/crates/core/archi/src/scan/mod.i.rs",
        ),
        (
            "views/welcome-view.tsx",
            GeneratedKind::TypeScript,
            "/ws/views/welcome-view.i.ts",
        ),
    ];
    for (entry, kind, expected) in cases {
        let path = generated_path(root, entry, kind).expect("路径应可派生");
        assert_eq!(path, PathBuf::from(expected), "生成物落点：{entry}");
        let entry_dir = Path::new(entry).parent().expect("入口有目录段");
        assert_eq!(
            path.parent(),
            Some(root.join(entry_dir).as_path()),
            "入口同级：与入口同目录"
        );
    }
}

/// 边界：`path` 空（容器元素）→ `None`；`path` 首条为空串 → `None`（`<root>` 归一
/// 后为空即无生成物）；断言均不 panic 且不以 `..` 穿越。
#[test]
fn generated_path路径空为零() {
    let root = Path::new("/ws");
    assert_eq!(
        generated_path(root, "", GeneratedKind::Rust),
        None,
        "容器元素天然无生成物"
    );
    assert_eq!(
        generated_path(root, "", GeneratedKind::Rust),
        None,
        "首条空串归约为空 root → 无生成物"
    );
}

/// 边界（路径形态校验，安全边界）：绝对路径 / 盘符 / 含 `..` 段 / 空段 / `~` 起始 →
/// `generated_path` 给 `None`、`entry_state` 给 `Absent`（候选表为空）——
/// `root.join(绝对路径)` 会丢弃 base、`..` 段会上溯、`~` 会被下游 shell 形态展开，
/// 放行即让生成物落到仓外。
#[test]
fn generated_path与entry_state拒收越界形态() {
    let root = Path::new("/ws");
    for raw in [
        "/abs/elsewhere",
        "../outside/repo",
        "crates/../../outside",
        r"C:\windows",
        "crates//double",
        "~/home/repo",
    ] {
        let candidate = element("App.Core.X", &[raw]);
        assert_eq!(
            generated_path(root, raw, GeneratedKind::Rust),
            None,
            "生成物路径拒收：{raw:?}"
        );
        assert_eq!(
            entry_state(root, &candidate),
            EntryState::Absent(crate::dto::EntryAbsence::Undeclared),
            "入口解析拒收：{raw:?}"
        );
    }
}

/// 边界（主干取法）：入口主干 = 文件名最后一次 `.` 之前的部分；无扩展名 / 仓根入口
/// 不丢文件名；扩展名只随 `kind`（`kind` 由调用方经 `generated_kind` 分派，本函数零
/// 第二次语言判定）。
#[test]
fn generated_path主干取法与扩展名随kind() {
    let root = Path::new("/ws");
    assert_eq!(
        generated_path(root, "views/a.b.tsx", GeneratedKind::TypeScript),
        Some(root.join("views/a.b.i.ts")),
        "主干取最后一次 `.` 之前（`a.b` 整体保留）"
    );
    assert_eq!(
        generated_path(root, "lib", GeneratedKind::Rust),
        Some(root.join("lib.i.rs")),
        "无扩展名入口：整个文件名即主干"
    );
    assert_eq!(
        generated_path(root, "lib.rs", GeneratedKind::Rust),
        Some(root.join("lib.i.rs")),
        "仓根入口不丢文件名（目录段为空）"
    );
    for (kind, expected) in [
        (GeneratedKind::Rust, "src/view.i.rs"),
        (GeneratedKind::TypeScript, "src/view.i.ts"),
    ] {
        assert_eq!(
            generated_path(root, "src/view.ts", kind),
            Some(root.join(expected)),
            "扩展名只随 kind：{kind:?}"
        );
    }
}

/// 异常（D41 / 删除面）：`entry_form` 与 `mod_path_attr` 两个函数体已删——`paths.rs`
/// 内零定义 / 零词形（含注释）、产品 `.rs` 零调用形、本测试文件不再 import 该名。
#[test]
fn 已删函数零残留() {
    let entry_form = ["entry", "_form"].concat();
    let mod_path_attr = ["mod_path", "_attr"].concat();

    let source = include_str!("paths.rs");
    for removed in [&entry_form, &mod_path_attr] {
        assert_eq!(
            source.matches(&format!("fn {removed}(")).count(),
            0,
            "`{removed}` 定义已删"
        );
        assert_eq!(
            source.matches(removed.as_str()).count(),
            0,
            "`{removed}` 在 `paths.rs` 内零命中（含注释）"
        );
    }

    // 产品 `.rs` 的调用形零命中（扫描排除 `*_test.rs`；注释里的词形不构成调用）
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut src_tauri = manifest.clone();
    for _ in 0..3 {
        src_tauri.pop();
    }
    let mut hits: Vec<(String, String)> = Vec::new();
    scan_product_rs(&src_tauri.join("crates"), &mut hits);
    scan_product_rs(&src_tauri.join("src"), &mut hits);
    let calls: Vec<&(String, String)> = hits
        .iter()
        .filter(|(_, line)| {
            let code = line.trim_start();
            !code.starts_with("//")
                && (code.contains(&format!("{entry_form}("))
                    || code.contains(&format!("{mod_path_attr}(")))
        })
        .collect();
    assert!(calls.is_empty(), "产品 `.rs` 零旧名调用：{calls:?}");

    // 本测试文件的 import 区不再引入这两个名字
    let own = include_str!("paths_test.rs");
    let header = own
        .find("// ---")
        .map(|index| &own[..index])
        .expect("测试文件以注释分隔区成形");
    for removed in [&entry_form, &mod_path_attr] {
        assert!(
            !header.contains(removed.as_str()),
            "`paths_test.rs` 的 import 区不再含 `{removed}`"
        );
    }
}

/// 两种源语言各归一种生成物；语言不可判（`Unknown`）⇒ `None`（该入口派生不出生成物种类，
/// 故不猜 Rust 形态）。
#[test]
fn generated_kind语言分派单点() {
    assert_eq!(generated_kind(Language::Rust), Some(GeneratedKind::Rust));
    for file in ["a.ts", "a.tsx", "a.js", "a.jsx"] {
        assert_eq!(
            generated_kind(language_of(file)),
            Some(GeneratedKind::TypeScript),
            "{file} 同归 TypeScript"
        );
    }
    assert_eq!(
        generated_kind(Language::Unknown),
        None,
        "语言不可判 ⇒ 无生成物种类（MUST NOT 猜 Rust）"
    );
    assert_eq!(generated_kind(language_of("a.py")), None);
    assert_eq!(generated_kind(language_of("noext")), None);
}

// ---------------------------------------------------------------------------
// entry_state：入口解析链三态（未声明 / `"none"` / 显式在盘）
//
// `entry` 是元素的唯一出入口——`path` 已退出入口推导（约定候选退役），三态判据只读显式
// `entry` 与盘上事实。`EntryProblem` 恰两值（形态 / 存在）；落位（I4）与跨元素唯一
// （I8）在装载期停摆，检查期根本看不到那样的图。
// ---------------------------------------------------------------------------

/// 正向（三态逐态）：未声明 ⇒ `Absent(Undeclared)`；`"none"` ⇒ `Absent(Disabled)`；
/// 显式在盘入口 ⇒ `Resolved { form, entry }`。
#[test]
fn entry_state三态逐态() {
    let temp = TempDir::new("entry-three-states");

    let undeclared = element("App.Core.Archi", &["crates/core/archi/"]);
    assert_eq!(
        entry_state(temp.root(), &undeclared),
        EntryState::Absent(EntryAbsence::Undeclared),
        "未声明 ⇒ Undeclared（设计阶段）"
    );

    let disabled = declared(
        "App.Frontend.GeneratedBindings",
        &["crates/core/generated/"],
        "none",
    );
    assert_eq!(
        entry_state(temp.root(), &disabled),
        EntryState::Absent(EntryAbsence::Disabled),
        "`\"none\"` ⇒ Disabled（明说无入口）"
    );

    temp.touch("crates/infra/archi/src/lib.rs");
    let resolved = declared(
        "Backend.Infra.ArchiRuntime",
        &["crates/infra/archi/"],
        "crates/infra/archi/src/lib.rs",
    );
    assert_eq!(
        entry_state(temp.root(), &resolved),
        EntryState::Resolved {
            form: EntryForm::Crate,
            entry: "crates/infra/archi/src/lib.rs".to_owned(),
        },
        "显式 + 形态合法 + 在盘 ⇒ Resolved（载荷为归一后入口）"
    );
}

/// 正向（契约先行合法）：形态合法但文件不在盘 ⇒ `Invalid(NotOnDisk)`，载荷是**归一后**
/// 的入口串（`./` 已剥，扩展名不去）。
#[test]
fn entry_state不在盘归not_on_disk() {
    let temp = TempDir::new("entry-not-on-disk");
    let missing = declared(
        "App.Core.Archi",
        &["crates/core/archi/"],
        "./crates/core/archi/src/lib.rs",
    );
    assert_eq!(
        entry_state(temp.root(), &missing),
        EntryState::Invalid(EntryProblem::NotOnDisk {
            entry: "crates/core/archi/src/lib.rs".to_owned(),
        }),
        "缺在盘判据 ⇒ NotOnDisk（载荷归一后原文）"
    );
}

/// 异常（形态面）：基准判据逐值拒收——绝对路径 / `..` 段 / 盘符 / `~` 起始 / 空串 /
/// 无源文件扩展名，各返 `Malformed { entry }`，且**不进**在盘判据（临时目录零落盘）。
#[test]
fn entry_state形态非法不进在盘判据() {
    let temp = TempDir::new("entry-malformed-values");
    // （声明值，归一后原文）：反斜杠由 `normalize_root` 归一为 `/`，其余逐字不变
    let cases = [
        ("/abs/x.rs", "/abs/x.rs"),
        ("../x.rs", "../x.rs"),
        ("C:\\x.rs", "C:/x.rs"),
        ("~/x.rs", "~/x.rs"),
        ("", ""),
        ("a", "a"),
        ("src/lib.txt", "src/lib.txt"),
    ];
    for (declared_value, normalized) in cases {
        let target = declared("App.A", &["src/a/"], declared_value);
        assert_eq!(
            entry_state(temp.root(), &target),
            EntryState::Invalid(EntryProblem::Malformed {
                entry: normalized.to_owned(),
            }),
            "声明 {declared_value:?} 形态非法 ⇒ Malformed（载荷 {normalized:?}）"
        );
    }
}

/// 边界（形状锚）：`Absent` 带 `EntryAbsence` 载荷（不是单元变体）、`Invalid` 带
/// `EntryProblem`、`Resolved` 带 `form` + `entry` 两字段——三态互斥且穷尽。
#[test]
fn entry_state三态形状锚() {
    let absent = EntryState::Absent(EntryAbsence::Undeclared);
    assert!(matches!(
        absent,
        EntryState::Absent(EntryAbsence::Undeclared)
    ));
    assert_ne!(
        EntryState::Absent(EntryAbsence::Undeclared),
        EntryState::Absent(EntryAbsence::Disabled),
        "两值可分（未声明 ⇏ 明说无入口）"
    );
    assert_ne!(
        EntryState::Invalid(EntryProblem::Malformed {
            entry: "a".to_owned(),
        }),
        EntryState::Invalid(EntryProblem::NotOnDisk {
            entry: "a".to_owned(),
        }),
        "两理由可分"
    );
    assert_ne!(
        EntryState::Resolved {
            form: EntryForm::Crate,
            entry: "a/src/lib.rs".to_owned(),
        },
        EntryState::Resolved {
            form: EntryForm::SingleFile,
            entry: "a/src/lib.rs".to_owned(),
        },
        "形态位参与相等判定"
    );
}

/// 正向（形态位只由入口自身派生）：`…/src/lib.rs` ⇒ `Crate`；末段 `mod.rs` /
/// `index.ts` / `index.tsx` ⇒ `SubdirModule`；其余 ⇒ `SingleFile`。
#[test]
fn 形态位只由入口自身派生() {
    let temp = TempDir::new("entry-forms");
    let cases: [(&str, EntryForm); 7] = [
        ("crates/core/archi/src/lib.rs", EntryForm::Crate),
        ("a/src/lib.rs", EntryForm::Crate),
        ("a/mod.rs", EntryForm::SubdirModule),
        ("a/index.ts", EntryForm::SubdirModule),
        ("a/index.tsx", EntryForm::SubdirModule),
        ("a/token.rs", EntryForm::SingleFile),
        ("a/src/main.rs", EntryForm::SingleFile),
    ];
    for (entry, form) in cases {
        temp.touch(entry);
        let target = declared("App.Probe", &[], entry);
        assert_eq!(
            entry_state(temp.root(), &target),
            EntryState::Resolved {
                form,
                entry: entry.to_owned(),
            },
            "入口 {entry} 的形态位应为 {form:?}"
        );
    }
}

/// 异常（源码锚）：形态位不反推元素根——`form_of` 体内零 `path.first()`、零 `element`
/// 入参，且 `path` 不参与入口三态判定（`resolve` 体内零 `path` 读取）。
#[test]
fn 形态位不反推元素根() {
    let source = include_str!("paths.rs");
    let form_body = function_body(source, "fn form_of(entry: &str)");
    assert!(
        !form_body.contains("path.first()") && !form_body.contains("element"),
        "形态位只看入口串：{form_body}"
    );
    let resolve_body = function_body(source, "fn resolve(root: &Path, element: &ArchiElement, ");
    assert!(
        !resolve_body.contains("path") && !resolve_body.contains("path.first()"),
        "三态判据不读 `path`（约定候选退役）：{resolve_body}"
    );
}

/// 异常（零候选兜底）：目录内任何源文件都不构成入口——未声明 `entry` 时两面恒
/// `Absent(Undeclared)`；`entry_candidates` 整函数在 `paths.rs` 零命中。
#[test]
fn 未声明时目录内源文件一律不算入口() {
    let temp = TempDir::new("entry-no-candidate");
    for (root, file) in [
        ("crates/core/archi/", "crates/core/archi/src/lib.rs"),
        ("crates/core/archi/", "crates/core/archi/lib.rs"),
        ("src/views/", "src/views/index.ts"),
        ("src/views/", "src/views/index.tsx"),
        ("src/views/", "src/views/mod.rs"),
        ("src/views/", "src/views/x.ts"),
    ] {
        temp.touch(file);
        let target = element("App.Probe", &[root]);
        assert_eq!(
            entry_state(temp.root(), &target),
            EntryState::Absent(EntryAbsence::Undeclared),
            "{file} 在盘也不算入口（零候选兜底）"
        );
        assert_eq!(
            generation_entry(temp.root(), &target),
            EntryState::Absent(EntryAbsence::Undeclared),
            "生成面同样不推导（{file}）"
        );
    }
    assert_eq!(
        include_str!("paths.rs").matches("entry_candidates").count(),
        0,
        "`entry_candidates` 整函数删除（定义 / 调用 / 注释三处零命中）"
    );
}
// ---------------------------------------------------------------------------
// 落点（入口同级）与 `#[path]` 值退化为文件名
// ---------------------------------------------------------------------------

/// 正向（D6）：crate / 子目录模块 / 文件型根三形态的落点均为 `<入口主干>.i.<后缀>`，
/// 与入口同目录；`<入口主干>` 不是元素根末段。
#[test]
fn generated_path落入口同级三形态() {
    let root = Path::new("/ws");
    for (entry, kind, expected) in [
        (
            "crates/infra/archi/src/lib.rs",
            GeneratedKind::Rust,
            "crates/infra/archi/src/lib.i.rs",
        ),
        (
            "crates/core/archi/src/scan/mod.rs",
            GeneratedKind::Rust,
            "crates/core/archi/src/scan/mod.i.rs",
        ),
        (
            "views/welcome-view.tsx",
            GeneratedKind::TypeScript,
            "views/welcome-view.i.ts",
        ),
        (
            "views/architecture/index.ts",
            GeneratedKind::TypeScript,
            "views/architecture/index.i.ts",
        ),
    ] {
        let derived = generated_path(root, entry, kind).expect("形态合法");
        assert_eq!(
            derived,
            root.join(expected),
            "落点 = <入口主干>.i.<后缀>（入口同级）"
        );
        assert!(
            dot_segments(&derived).is_empty(),
            "落点零 `..` 段（入口同级后不再手算层数）"
        );
    }

    // 入口无目录段：落仓根（主干不丢文件名）
    assert_eq!(
        generated_path(root, "lib.rs", GeneratedKind::Rust),
        Some(root.join("lib.i.rs")),
        "无目录段时目录为空"
    );
}

/// 边界（AC-3）：`#[path]` 的值是**字面量**，等值真值源退化为 `generated_path` 的
/// 文件名——对已编排入口 `crates/infra/archi/src/lib.rs`，入口行字面量逐字等于
/// `generated_path(entry).file_name()`，且恒无 `../`；`mod_path_attr` 已删，产品 `.rs`
/// 内零命中。
#[test]
fn 入口行字面量等于生成物文件名() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // crates/core/archi → crates/core → crates → src-tauri
    let mut src_tauri = manifest.clone();
    for _ in 0..3 {
        src_tauri.pop();
    }
    let lib_rs = src_tauri.join("crates/infra/archi/src/lib.rs");
    let source = fs::read_to_string(&lib_rs).expect("入口编排文件在案");
    let attribute = source
        .lines()
        .find_map(|line| line.trim().strip_prefix("#[path = \""))
        .and_then(|tail| tail.strip_suffix("\"]"))
        .expect("入口行含 `#[path = \"…\"]` 字面量");

    let expected = generated_path(
        Path::new("/ws"),
        "crates/infra/archi/src/lib.rs",
        GeneratedKind::Rust,
    )
    .and_then(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
    })
    .expect("生成物路径可派生");
    assert_eq!(attribute, expected, "字面量 == generated_path 的文件名");
    assert!(
        !attribute.contains('/') && !attribute.contains(".."),
        "值恒为文件名（零 `../`、零目录段）：{attribute}"
    );

    // 旧名零残留：`mod_path_attr(` 在产品 `.rs` 内零命中（函数已删）
    let mut hits: Vec<(String, String)> = Vec::new();
    scan_product_rs(&src_tauri.join("crates"), &mut hits);
    scan_product_rs(&src_tauri.join("src"), &mut hits);
    let calls: Vec<&(String, String)> = hits
        .iter()
        .filter(|(_, line)| !line.trim_start().starts_with("//") && line.contains("mod_path_attr("))
        .collect();
    assert!(
        calls.is_empty(),
        "`mod_path_attr` 已删（入口同级后属性值恒为文件名）：{calls:?}"
    );
}

/// 边界（AC-3 机械面）：入口行上方注释与真实落点一致——零「与 `mod_path_attr` 输出
/// 等值」与「`mod_path_attr` 零产品调用者」两句旧表述，且点名「入口同级」
/// 「（值）恒为文件名」两条新纪律（注释改口是落点迁移的记账面，不能停在旧句上）。
#[test]
fn 入口行注释与入口同级落点一致() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // crates/core/archi → crates/core → crates → src-tauri
    let mut src_tauri = manifest.clone();
    for _ in 0..3 {
        src_tauri.pop();
    }
    let lib_rs = src_tauri.join("crates/infra/archi/src/lib.rs");
    let source = fs::read_to_string(&lib_rs).expect("入口编排文件在案");

    let lines: Vec<&str> = source.lines().collect();
    let attribute_at = lines
        .iter()
        .position(|line| line.trim_start().starts_with("#[path = \""))
        .expect("入口行含 `#[path = \"…\"]` 字面量");
    let mut comment: Vec<&str> = lines[..attribute_at]
        .iter()
        .rev()
        .take_while(|line| line.trim_start().starts_with("//"))
        .map(|line| line.trim_start().trim_start_matches("//").trim())
        .collect();
    comment.reverse();
    let text = comment.join("\n");
    assert!(!text.is_empty(), "入口行上方有紧邻注释块");

    for stale in ["输出等值", "零产品调用者", "mod_path_attr"] {
        assert!(
            !text.contains(stale),
            "入口行注释零旧句 `{stale}`（等值真值源已退化为 `generated_path`）：
{text}"
        );
    }
    for current in ["入口同级", "恒为文件名"] {
        assert!(
            text.contains(current),
            "入口行注释点到 `{current}`：
{text}"
        );
    }
    assert!(
        !source.contains("mod_path_attr"),
        "整文件零 `mod_path_attr` 词形（函数已删、注释同批改述）"
    );
}

/// 正向（本变更）：TS import specifier 按来源 / 目标**入口**逐段派生——同目录 `./`、
/// 跨目录入口到入口；目标主干取生成物 `<主干>.i`（无 `.ts` 扩展）。非法入口 / 非 TS 入口
/// ⇒ `None`（调用方降级为注释）。
#[test]
fn ts_import_specifier入口到入口派生() {
    assert_eq!(
        ts_import_specifier("src/api/mod.ts", "src/api/input.ts"),
        Some("./input.i".to_owned()),
        "同目录：`./<目标入口主干>.i`"
    );
    assert_eq!(
        ts_import_specifier("src/api/mod.ts", "src/api/drift/mod.ts"),
        Some("./drift/mod.i".to_owned()),
        "下沉一层：目标目录逐段追加"
    );
    assert_eq!(
        ts_import_specifier("src/api/mod.ts", "src/other/index.tsx"),
        Some("../other/index.i".to_owned()),
        "跨目录：先上溯到公共祖先再下行（`.tsx` 目标同样取 `.i`）"
    );
    assert_eq!(
        ts_import_specifier("src/api/mod.ts", "src/api/mod.ts"),
        Some("./mod.i".to_owned()),
        "同入口退化为同目录引用"
    );
    assert_eq!(
        ts_import_specifier("views/architecture.tsx", "views/welcome-view.tsx"),
        Some("./welcome-view.i".to_owned()),
        "单文件根：目标入口主干不含扩展名"
    );
    assert_eq!(
        ts_import_specifier("mod.ts", "src/api/input.ts"),
        Some("./src/api/input.i".to_owned()),
        "来源在仓库根：`./` 起手进入目录"
    );
    assert_eq!(
        ts_import_specifier("src/api/mod.rs", "src/api/input.ts"),
        None,
        "非 TS 来源入口 → 无 TS specifier"
    );
    for (from, to) in [
        ("", "src/api/input.ts"),
        ("src/api/mod.ts", ""),
        ("/abs/mod.ts", "src/api/input.ts"),
        ("src/api/mod.ts", "../input.ts"),
        ("src/api/mod.ts", "src/api/input.rs"),
    ] {
        assert_eq!(
            ts_import_specifier(from, to),
            None,
            "非法 / 非 TS 入口对（{from:?} → {to:?}）"
        );
    }
}

// ---------------------------------------------------------------------------
// ref_relative / dir_segments / module_name
// ---------------------------------------------------------------------------

/// 正向（AC-11）：同目录 → `./`；同层跨子树 → `../<段>/`；向上回根层 → 逐层 `../`；
/// 向下进子层 → `./<段>/`。前缀恒以 `/` 收尾，层数由段链求出（零手算）。
#[test]
fn ref_relative同目录同层与跨层() {
    assert_eq!(
        ref_relative("App.Backend.Core.Archi", "App.Backend.Core.Foundation"),
        "./",
        "同目录用 `./`"
    );
    assert_eq!(
        ref_relative("App.Backend.Infra.ArchiRuntime", "App.Backend.Core.Archi"),
        "../Core/",
        "同层跨子树用 `../<段>/`"
    );
    assert_eq!(
        ref_relative("App.Backend.Core.Archi", "App"),
        "../../../",
        "目标为单段 FQN（零目录段）→ 从三层逐层上溯到契约目录根"
    );
    assert_eq!(
        ref_relative(
            "App.Frontend.Components.Agent",
            "App.Frontend.Components.Agent.AgentInput"
        ),
        "./Agent/",
        "目标在子层 → 向下进一段"
    );
    assert_eq!(
        ref_relative(
            "App.Frontend.Components.Agent.AgentInput",
            "App.Backend.Core.Archi"
        ),
        "../../../Backend/Core/",
        "跨层：先上溯到公共祖先再逐段下行"
    );
}

/// 边界（R-8）：上下游末段撞名不影响前缀（元素身份是 FQN，撞名只落在不同层次）；
/// `from == to` → `./`。
#[test]
fn ref_relative撞名段与自引用() {
    let left = ref_relative("App.Backend.Core.Agent", "App.Frontend.Components.Agent");
    let right = ref_relative("App.Frontend.Components.Agent", "App.Backend.Core.Agent");
    assert_eq!(left, "../../Frontend/Components/", "目标段链完整给出");
    assert_eq!(right, "../../Backend/Core/", "反向目标段链完整给出");
    assert_ne!(left, right, "撞名只影响布局，前缀仍按目标段链算");
    assert_eq!(
        ref_relative("App.Backend.Core.Archi", "App.Backend.Core.Archi"),
        "./",
        "自引用视为同目录"
    );
}

/// 边界：FQN 段链去掉叶段（根段保留）；单段 → 零段（契约落目录根）；空串 → `None`；
/// 尾点形态可判（空段由 `is_fqn` 挡在派生之外）。
#[test]
fn dir_segments形态() {
    assert_eq!(
        dir_segments("App.Backend.Infra.ArchiRuntime"),
        Some(vec![
            "App".to_owned(),
            "Backend".to_owned(),
            "Infra".to_owned()
        ])
    );
    assert_eq!(
        dir_segments("App.Agent"),
        Some(vec!["App".to_owned()]),
        "两段 FQN 的目录段 = 根段"
    );
    assert_eq!(dir_segments("App"), Some(Vec::new()), "单段 FQN 零段");
    assert_eq!(dir_segments(""), None, "空串无段链");
    // 尾点形态：`App.` 的叶段为空串（可判、不 panic）；`App..X` 的中间段为空串
    assert_eq!(dir_segments("App."), Some(vec!["App".to_owned()]));
    assert_eq!(
        dir_segments("App..X"),
        Some(vec!["App".to_owned(), String::new()])
    );
}

/// 正向（D40 正例 / 反例）：`module_name("<root>")` 是透传 `<name>` 的唯一产出点——
/// 元素 `App.Backend.Infra.ArchiRuntime`（FQN 末段 `ArchiRuntime`）的元素根末段是
/// `archi`，两值**不相等**；同前缀形态（尾 `/`、前导 `./`）归一后结果不变；`emit/`
/// 内零 `rsplit('.')`（FQN 派生第二套命名的在案反例）。
#[test]
fn module_name是透传name的唯一产出点() {
    let element_root = "packages/desktop/src-tauri/crates/infra/archi";
    let name = module_name(element_root);
    assert_eq!(name, "archi", "路径末段");
    assert_eq!(
        dir_segments("App.Backend.Infra.ArchiRuntime")
            .and_then(|segments| segments.last().cloned()),
        Some("Infra".to_owned())
    );
    let fqn_tail = "App.Backend.Infra.ArchiRuntime"
        .rsplit('.')
        .next()
        .expect("FQN 末段");
    assert_eq!(fqn_tail, "ArchiRuntime");
    assert_ne!(
        name, fqn_tail,
        "路径末段 vs FQN 末段（D40 的在案分叉，两值 MUST NOT 相等）"
    );

    for equivalent in [
        "./packages/desktop/src-tauri/crates/infra/archi/",
        "packages/desktop/src-tauri/crates/infra/archi/",
    ] {
        assert_eq!(
            module_name(equivalent),
            name,
            "前缀与尾斜杠归一后不变：{equivalent:?}"
        );
    }

    let ts_source = include_str!("emit/ts.rs");
    let rust_source = include_str!("emit/rust.rs");
    for (label, source) in [("ts.rs", ts_source), ("rust.rs", rust_source)] {
        assert!(
            !source.contains("rsplit('.')"),
            "`emit/{label}` 内零 `rsplit('.')`（FQN 派生第二套命名的在案反例）"
        );
    }
}

/// 正向：`<root>` 末段（不去扩展名）是三形态的唯一来源。
#[test]
fn module_name取末段不去扩展名() {
    assert_eq!(module_name("crates/infra/archi"), "archi");
    assert_eq!(
        module_name("views/welcome-view.tsx"),
        "welcome-view.tsx",
        "末段保留扩展名（D2）"
    );
    assert_eq!(
        module_name("./packages/desktop/src-tauri/crates/infra/archi/"),
        "archi",
        "前缀与尾斜杠先归一"
    );
}

/// 边界：空串 / `/` / 超长 / emoji → 不 panic，末段原样。
#[test]
fn module_name边界() {
    assert_eq!(module_name(""), "", "空串末段为空串");
    assert_eq!(module_name("/"), "", "仅分隔符末段为空串");
    let long = "a".repeat(1200);
    assert_eq!(module_name(&long), long, "超长输入不 panic");
    assert_eq!(module_name("src/🎯/模块"), "模块", "非 ASCII 末段原样");
}

// ---------------------------------------------------------------------------
// rust_module_path：Rust 透传模块路径的单点（D40）
// ---------------------------------------------------------------------------

/// 正向（D40）：模块路径按相对 crate `src/` 的路径段派生——crate 根 → `crate`、深层目录
/// 逐段 → `crate::a::b`；`lib.rs` / `main.rs` / `mod.rs` 收尾按 crate 根 / 父目录处理，
/// 单文件模块取主干。无 `src` 段（crate 目录形态）退回末段。
#[test]
fn rust_module_path路径段派生() {
    assert_eq!(
        rust_module_path("packages/desktop/src-tauri/crates/core/archi"),
        Some("crate::archi".to_owned()),
        "crate 目录无 `src` 段 → 末段（既有形态）"
    );
    assert_eq!(
        rust_module_path("packages/desktop/src-tauri/crates/infra/archi"),
        Some("crate::archi".to_owned()),
        "两个不同 crate 的同名元素同路径（零 crate 名推导）"
    );
    assert_eq!(
        rust_module_path("packages/desktop/src-tauri/crates/core/archi/src"),
        Some("crate".to_owned()),
        "crate `src/` 根 → `crate`"
    );
    assert_eq!(
        rust_module_path("packages/desktop/src-tauri/crates/core/archi/src/lib.rs"),
        Some("crate".to_owned()),
        "`lib.rs` 收尾 → crate 根"
    );
    assert_eq!(
        rust_module_path("packages/desktop/src-tauri/crates/core/archi/src/main.rs"),
        Some("crate".to_owned()),
        "`main.rs` 收尾 → crate 根"
    );
    assert_eq!(
        rust_module_path("packages/desktop/src-tauri/crates/core/archi/src/api/drift"),
        Some("crate::api::drift".to_owned()),
        "深层目录逐段派生"
    );
    assert_eq!(
        rust_module_path("packages/desktop/src-tauri/crates/core/archi/src/api/drift.rs"),
        Some("crate::api::drift".to_owned()),
        "单文件模块取主干"
    );
    assert_eq!(
        rust_module_path("packages/desktop/src-tauri/crates/core/archi/src/api/mod.rs"),
        Some("crate::api".to_owned()),
        "`mod.rs` 收尾 → 父目录链"
    );
    assert_eq!(
        rust_module_path("packages/desktop/src-tauri/crates/core/archi/src/api.rs"),
        Some("crate::api".to_owned()),
        "平铺单文件模块取主干"
    );
    assert_eq!(
        rust_module_path("src/views/welcome-view.tsx"),
        None,
        "非标识符段（`-` / `.`）→ 不入源码（TS 形态在 Rust 侧拒收）"
    );
}

/// 边界（D40）：空串 / `/` / 非 ASCII 段 / 超长 / 前导 `./` 与尾 `/` → 不 panic；输出
/// 零点分段（`App.X.Y` 形态即错），且与 `module_name` 的末段语义互不冒充。
#[test]
fn rust_module_path边界与形态闸() {
    assert_eq!(rust_module_path(""), None, "空串无路径可派生");
    assert_eq!(rust_module_path("/"), None, "仅分隔符同形");
    assert_eq!(
        rust_module_path("src/🎯/模块"),
        None,
        "非 ASCII 段不是 Rust 标识符"
    );
    assert_eq!(
        rust_module_path("src/api/loop"),
        None,
        "关键字段不是合法模块段（MUST NOT 出 `r#` 第二形态）"
    );

    assert_eq!(
        rust_module_path("./packages/desktop/src-tauri/crates/infra/archi/"),
        Some("crate::archi".to_owned()),
        "前导 `./` 与尾 `/` 归一后同形"
    );

    let long = "a".repeat(1200);
    assert_eq!(
        rust_module_path(&long),
        Some(format!("crate::{long}")),
        "超长输入不 panic（无 `src` 段 → 末段）"
    );

    for fqn in ["App.Backend.Infra.ArchiRuntime", "App.X.Y"] {
        let path = rust_module_path("crates/infra/archi").expect("crate 目录形态应成立");
        assert!(
            !path.contains(fqn),
            "MUST NOT 把 FQN 点分段当 Rust 路径：{fqn}"
        );
    }
    assert!(
        !rust_module_path("crates/infra/archi")
            .expect("crate 目录形态应成立")
            .contains('.'),
        "输出零点分段（`App.X.Y` 形态即错）"
    );
}

/// 正向（本变更）：crate 根按 `src` 段归一；无 `src` 时按 `crates/<组>/<名>` 兼容 crate
/// 目录形态；两者皆无（前端目录 / 相对 `src`）→ `None`（无 crate 概念）。
#[test]
fn crate_root按src与crates段归一() {
    let path = |raw: &str| vec![raw.to_owned()];
    assert_eq!(
        crate_root(&path(
            "packages/desktop/src-tauri/crates/core/archi/src/api/drift"
        )),
        Some("packages/desktop/src-tauri/crates/core/archi".to_owned()),
        "`src` 段的父目录"
    );
    assert_eq!(
        crate_root(&path("crates/infra/archi/src")),
        Some("crates/infra/archi".to_owned()),
        "crate `src/` 根"
    );
    assert_eq!(
        crate_root(&path("crates/core/archi/")),
        Some("crates/core/archi".to_owned()),
        "crate 目录形态（无 `src` 段）"
    );
    assert_eq!(
        crate_root(&path("crates/core/archi/src/api/drift")),
        Some("crates/core/archi".to_owned()),
        "深层目录仍归 crate 根"
    );
    assert_eq!(
        crate_root(&path("views/agent")),
        None,
        "无 `src` / `crates` 段：前端目录无 crate 概念"
    );
    assert_eq!(
        crate_root(&path("src/views")),
        None,
        "`src` 在首段：无包前缀可归"
    );
    assert_eq!(crate_root(&[]), None, "空 path 无 crate");
}

/// 异常（D40 反例在案）：`emit/rust.rs` 的 `pub use` 目标取 `ModuleRef.module_path` 而非
/// 目标 FQN 的点分段——该文件内零 `rsplit('.')`、零 `replace('.', "::")`，且
/// `module.module_path` 是唯一模块段来源。
#[test]
fn rust_module_path是透传路径的唯一产出点() {
    let source = include_str!("emit/rust.rs");
    assert!(
        !source.contains("rsplit('.')"),
        "`emit/rust.rs` 零 FQN 点分段切分（D40 反例在案）"
    );
    assert!(
        !source.contains("replace('.', \"::\")"),
        "零「点 → ::」替换（第二套命名即错）"
    );
    assert_eq!(
        source.matches("module.module_path").count(),
        1,
        "`pub use` 的模块段只取自 `ModuleRef.module_path`（单点）"
    );
}

// ---------------------------------------------------------------------------
// language_of：六扩展名与未知面
// ---------------------------------------------------------------------------

/// 正向（D19 分派）：`.rs` → Rust；`.ts` / `.tsx` / `.js` / `.jsx` → TypeScript。
#[test]
fn language_of六扩展名() {
    assert_eq!(language_of("x.rs"), Language::Rust);
    for file in ["x.ts", "x.tsx", "x.js", "x.jsx"] {
        assert_eq!(language_of(file), Language::TypeScript, "同族归并：{file}");
    }
}

/// 异常：`x.py` / 无扩展名 / `x.rs.bak` / 空串 / 大写 `x.RS` → 全 `Unknown`（不猜测；
/// 取数器对 `Unknown` 返回空 `Vec`）。
#[test]
fn language_of未知面不猜测() {
    for file in ["x.py", "x", "x.rs.bak", "", "x.RS"] {
        assert_eq!(
            language_of(file),
            Language::Unknown,
            "词面外一律 Unknown：{file:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// directory / index_path：契约目录的单点派生
// ---------------------------------------------------------------------------

/// 正向（AC-4 / AC-5 前置）：`directory(root)` 与 `foundation::layout::archi_models_dir(root)`
/// **逐字相等**（同一值，不是相等前缀；契约目录不另设函数）；`root` 含空格 / 非 ASCII /
/// 尾分隔符三形态均成立。
#[test]
fn directory单点转发与layout同值() {
    let roots = [
        Path::new("/tmp/with space/ws"),
        Path::new("/tmp/中文根/ws"),
        Path::new("/tmp/trailing/"),
    ];
    for root in roots {
        assert_eq!(
            directory(root),
            archi_models_dir(root),
            "directory 是 archi_models_dir 的唯一转发点（同一值）：{root:?}"
        );
        assert_eq!(
            directory(root).file_name().map(|name| name.to_owned()),
            archi_models_dir(Path::new("/tmp"))
                .file_name()
                .map(|name| name.to_owned()),
            "末段沿用 layout 的段名（零行内拼段）：{root:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// 形态判据单点（D33 源码自证）与语言分派的唯一 match 点（D40）
// ---------------------------------------------------------------------------

/// 边界（D33 源码自证）：`is_fqn` / `is_repo_relative` / `checked_root` 三判据各**恰 1
/// 处**定义，四类派生函数的形态校验**只经这三处**（零行内重复判据）——放行即让
/// `is_file()` 探测变成任意文件读、让工具 crate 的写盘变成任意文件写。
#[test]
fn 形态判据三单点各一处定义() {
    let source = include_str!("paths.rs");
    for (label, needle) in [
        ("is_fqn", "fn is_fqn("),
        ("is_repo_relative", "fn is_repo_relative("),
        ("checked_root", "fn checked_root("),
    ] {
        assert_eq!(
            source.matches(needle).count(),
            1,
            "`{label}` 恰一处定义（形态判据单点）"
        );
    }

    // 形态校验只经四处：`contract_path` / `schema_path` / `schema_rel` 各调 `is_fqn` 一次（共 3）；
    // `checked_root` 定义 1 + 六个消费面（`generated_rel` / `resolve` / `main_root` /
    // `duplicate_root` / `duplicate_entry` / `entry_dir`）
    assert_eq!(
        source.matches("!is_fqn(").count(),
        3,
        "`contract_path` / `schema_path` / `schema_rel` 的形态校验各经 `is_fqn` 一次"
    );
    assert_eq!(
        source.matches("checked_root(").count(),
        7,
        "`checked_root` 定义 1 + 六个消费面（`generated_rel` / `resolve` / `main_root` / \
         `duplicate_root` / `duplicate_entry` / `entry_dir`）——根唯一判据经同一处归一与形态闸，\
         零第二份 trim"
    );
    // `is_repo_relative` 无第二份实现：定义 1 + `checked_root` 1 + 落位判据 1
    assert_eq!(
        source.matches("is_repo_relative(").count(),
        3,
        "`is_repo_relative` 定义 1 + 两处消费（`checked_root` / `within_path`）"
    );
}

/// 边界（D40 同源纪律）：语言 → `GeneratedKind` 的 `match` 只在 `generated_kind`；
/// `api/` 其余产品文件至多一处语言 `match`，且只许是 `check::remedies` 的实现形态
/// 出路文案分派（取数面 MUST NOT 各自打第二套语言表）。
#[test]
fn 语言match点只在paths与check文案() {
    let source = include_str!("paths.rs");
    assert_eq!(
        source.matches("match language").count(),
        1,
        "语言 → 生成物种类的 `match` 恰一处（`generated_kind` 体内）"
    );

    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let api_dir = manifest.join("src/api");
    let mut hits: Vec<(String, String)> = Vec::new();
    scan_product_rs(&api_dir, &mut hits);
    let language_matches: Vec<&(String, String)> = hits
        .iter()
        .filter(|(path, line)| !path.ends_with("api/paths.rs") && line.contains("match language"))
        .collect();
    assert_eq!(
        language_matches.len(),
        1,
        "`api/` 其余产品文件至多一处语言 `match`（`check::remedies` 的文案分派）：{language_matches:?}"
    );
    assert!(
        language_matches[0].0.ends_with("api/check.rs"),
        "唯一的语言 `match` 只许落在 `check::remedies`：{:?}",
        language_matches[0]
    );
}

// ---------------------------------------------------------------------------
// 路径派生的模块段进目标语言源码（D48）：Rust 侧形态闸 / TS 侧字面量转义
// ---------------------------------------------------------------------------

/// 边界（D48；`pub(crate)` 私有备案）：`is_module_segment` 的形态判据是
/// `[A-Za-z_][A-Za-z0-9_]*`（**空串不合法**）——合法 5 形态通过、7 形态被拒。
///
/// **零归一化断言**：`a-b` 恒 `false`（MUST NOT 把 `-` 换成 `_` 后再判——那是第二套命名，
/// D40 明禁）。**与 TS 侧的分工断言**：`is_module_segment` 在 `emit/ts.rs` 内零命中
/// （TS 的字面量面由 `emit::ts::ts_string_literal` 承接）。
#[test]
fn is_module_segment形态判据() {
    for token in ["archi", "Input", "_x", "a1", "A"] {
        assert!(
            is_module_segment(token),
            "合法模块段应通过：{token:?}（`[A-Za-z_][A-Za-z0-9_]*`）"
        );
    }

    // 非法形态逐条：空串 / 带 `.` 与 `-` / 空格（含非 ASCII）/ 引号 / 换行 / 首字符数字 /
    // 纯 emoji（非 ASCII 首字符）
    for token in [
        "",
        "welcome-view.tsx",
        "带 空格",
        "it's",
        "a\nb",
        "1abc",
        "🎯",
    ] {
        assert!(
            !is_module_segment(token),
            "非法模块段应被拒：{token:?}（该值进 `pub use` 的语法位置即不可编译）"
        );
    }

    // 零归一化：`-` 不被换成 `_` 后再判（第二套命名 = D40 明禁的静默错配来源）
    assert!(
        !is_module_segment("a-b"),
        "`is_module_segment(\"a-b\")` 恒 false（MUST NOT 清洗字符集后再判）"
    );
    assert_ne!(
        is_module_segment("a-b"),
        is_module_segment("a_b"),
        "`-` 与 `_` 两态 MUST NOT 被归一成同一结果（零清洗）"
    );

    // 分工断言：Rust 侧的形态闸只在装配点被消费，渲染器零命中（TS 侧用字面量转义）
    let ts_source = include_str!("emit/ts.rs");
    assert!(
        !ts_source.contains("is_module_segment"),
        "`emit/ts.rs` 内零 `is_module_segment`（TS 的 specifier 落在字符串字面量里，\
         由 `ts_string_literal` 承接；拿 Rust 标识符判据筛 TS 会误杀合法透传）"
    );
    let rust_source = include_str!("emit/rust.rs");
    assert!(
        !rust_source.contains("is_module_segment"),
        "`emit/rust.rs` 内零 `is_module_segment`（形态闸在装配期 `api::module_refs`，\
         渲染期零二次校验）"
    );
}

/// 异常（D48 行为面）：透传目标的元素根末段非法 ⇒ 该 FQN **不在** `EmitTarget.modules`
/// ——`render_all` 的 Rust 产物只含 `// 透传自 <FQN>` 注释、**不含** `pub use`
/// （`crate::welcome-view.tsx` 是不可编译文本）；同一目标在 **TS 产物**里**仍入表**
/// （specifier 落在字面量里、带扩展名合法）⇒ 两侧对同一目标的取舍**刻意不同**；
/// 空末段（`"./"` 归一后）两语言都不入表。
///
/// `kind` 取**消费方契约**的语言（`render_all` 按消费方元素根扩展名经
/// `paths::generated_kind` 分派）：A（Rust 消费方）与 D（TS 消费方）透传同一批目标，
/// 于是同一目标在两份产物里的取舍可直接对照。
#[test]
fn module_refs的rust分支筛选() {
    let temp = TempDir::new("module-refs-branch");
    let rust_consumer = "App.Backend.Infra.ArchiRuntime";
    let ts_consumer = "App.Frontend.Views.Architecture";
    let dotted_target = "App.Frontend.Views.Welcome";
    let empty_target = "App.Core.EmptyTail";
    let valid_target = "App.Backend.Core.Foundation";
    let dotted_root = "views/welcome-view.tsx";
    let empty_root = "./";
    let valid_root = "crates/core/foundation/";

    // 模型**逐字**声明各元素入口（`render_all` 回读盘上的模型取元素表，不复用下方
    // `elements` 实参）：A / D / B 各按自己的入口派生 `.i`，C（非法根）与 E（合法目录根
    // 但无入口）写 `entry = "none"`，明说无入口
    temp.write_model(&format!(
        "[element.\"{rust_consumer}\"]\nkind = \"module\"\n\
         entry = \"crates/infra/archi/src/lib.rs\"\n\
         path = [\"crates/infra/archi/\"]\n\n\
         [element.\"{ts_consumer}\"]\nkind = \"module\"\n\
         entry = \"views/architecture.tsx\"\n\
         path = [\"views/architecture.tsx\"]\n\n\
         [element.\"{dotted_target}\"]\nkind = \"module\"\n\
         entry = \"{dotted_root}\"\n\
         path = [\"{dotted_root}\"]\n\n\
         [element.\"{empty_target}\"]\nkind = \"module\"\n\
         entry = \"none\"\n\
         path = [\"{empty_root}\"]\n\n\
         [element.\"{valid_target}\"]\nkind = \"module\"\n\
         entry = \"none\"\n\
         path = [\"{valid_root}\"]\n"
    ));

    // 同一份透传声明由两个消费方共用：B 末段 `welcome-view.tsx`（非法模块段）、
    // C 的 `./` 归一后为空末段（语言无关的退化）
    let reexports = |fqn: &str| {
        mirrored_schema_text(
            fqn,
            format!(
                "{}, {}, {}, {}",
                reexport_def(fqn, "AgentView", dotted_target),
                reexport_def(fqn, "Empty", empty_target),
                reexport_def(fqn, "Base", valid_target),
                r#""Thing": {"type": "object", "properties": {}}"#
            ),
            "",
        )
    };

    // A：Rust 消费方（crate 形态入口 `<dir>/src/lib.rs`）
    temp.write_contract(rust_consumer, &reexports(rust_consumer));
    temp.write(
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );

    // D：TS 消费方（元素根本身带 `.tsx` ⇒ 文件型根，入口 = 根文件自身）
    temp.write_contract(ts_consumer, &reexports(ts_consumer));
    temp.write("views/architecture.tsx", "export const architecture = 1;\n");

    // B：被透传的 TS 元素（同一个带扩展名的元素根，也有自己的入口 → 自带 `.i.ts`）
    temp.write_contract(
        dotted_target,
        &mirrored_schema_text(
            dotted_target,
            r#""Item": {"type": "object", "properties": {}}"#,
            "",
        ),
    );
    temp.write("views/welcome-view.tsx", "export interface Item {}\n");

    // 入口一律显式声明（约定候选已删）：A / D / B 各按自己的入口派生 `.i`，C（非法根）与
    // E（合法目录根但无入口）写 `entry = "none"`，明说无入口
    let elements = [
        declared(
            rust_consumer,
            &["crates/infra/archi/"],
            "crates/infra/archi/src/lib.rs",
        ),
        declared(
            ts_consumer,
            &["views/architecture.tsx"],
            "views/architecture.tsx",
        ),
        declared(dotted_target, &[dotted_root], dotted_root),
        declared(empty_target, &[empty_root], "none"),
        declared(valid_target, &[valid_root], "none"),
    ];
    let snapshot = load_contracts(temp.root(), &elements).expect("装载应成功");
    let files = render_all(temp.root(), &snapshot).expect("渲染应成功");

    // Rust 侧（A 的 `.i.rs`）：两目标都不入表 ⇒ 只出注释、零 `pub use`
    let rust_path = generated_path(
        temp.root(),
        "crates/infra/archi/src/lib.rs",
        GeneratedKind::Rust,
    )
    .expect("Rust 路径");
    let rust_file = files
        .iter()
        .find(|file| file.path == rust_path)
        .expect("A 的 .i.rs 在案");
    for target in [dotted_target, empty_target] {
        assert!(
            rust_file.content.contains(&format!("// 透传自 {target}")),
            "非合法 / 空末段的目标只留透传注释（FQN 原文）：\n{}",
            rust_file.content
        );
    }
    // 合法末段（`foundation`）一侧仍**入表**并产出 `pub use`（正例对照：闸只拒非法形态，
    // 不误杀合法透传）
    assert!(
        rust_file
            .content
            .contains("pub(crate) use crate::foundation::Base;"),
        "合法模块段仍走 `pub(crate) use <module_path>::<name>`（目标为内部 module）：\n{}",
        rust_file.content
    );
    for forbidden in ["pub use crate::welcome-view.tsx", "pub use crate::::"] {
        assert!(
            !rust_file.content.contains(forbidden),
            "MUST NOT 产出不可编译的 `{forbidden}`：\n{}",
            rust_file.content
        );
    }

    // TS 侧（D 的 `.i.ts`）：同一批目标里 B **仍入表**——带扩展名的 specifier 是前端单文件
    // 元素合法且必需的引用形式（两侧刻意不对称）；C 的空末段在 TS 侧同样不入表
    let ts_path = generated_path(
        temp.root(),
        "views/architecture.tsx",
        GeneratedKind::TypeScript,
    )
    .expect("TS 路径");
    let ts_file = files
        .iter()
        .find(|file| file.path == ts_path)
        .expect("D 的 .i.ts 在案");
    // D 是文件型根（入口 `views/architecture.tsx`）；目标 B 入口为 `views/welcome-view.tsx`
    // ⇒ 同目录 specifier 指向 B 的生成物主干 `welcome-view.i`
    let expected = ts_import_specifier("views/architecture.tsx", "views/welcome-view.tsx")
        .expect("两端 TS 入口应派生 specifier");
    assert_eq!(expected, "./welcome-view.i");
    assert!(
        ts_file.content.contains(&format!("from '{expected}'")),
        "TS 侧按入口到入口派生 specifier：\n{}",
        ts_file.content
    );
    assert!(
        ts_file
            .content
            .contains(&format!("// 透传自 {empty_target}")),
        "空末段的目标在 TS 侧同样不入表（语言无关的退化）：\n{}",
        ts_file.content
    );
    assert!(
        !ts_file.content.contains("Empty }"),
        "空末段目标零 specifier：\n{}",
        ts_file.content
    );

    // 语料落盘形态已改写：文件型根的入口是**根文件本身**，故被透传的 B 自己也产
    // `.i.ts`（旧 `views/welcome-view.tsx/index.ts` 目录形态在新链下是 `NotOnDisk`）
    let dotted_generated = generated_path(temp.root(), dotted_root, GeneratedKind::TypeScript)
        .expect("文件型根的入口形态合法");
    assert_eq!(
        dotted_generated,
        temp.root().join("views/welcome-view.i.ts"),
        "B 的落点与入口同级（根文件的兄弟文件）"
    );
    assert!(
        files.iter().any(|file| file.path == dotted_generated),
        "被透传的单文件根元素自身产 `.i.ts`：{:?}",
        files.iter().map(|file| &file.path).collect::<Vec<_>>()
    );

    // 形态闸单点在 `paths::rust_module_path`：`api/mod.rs` 只消费其结果，不另判段
    let api_source = include_str!("mod.rs");
    assert_eq!(
        api_source.matches("paths::rust_module_path(").count(),
        1,
        "`api/mod.rs` 内 `rust_module_path(` 恰 1 处消费（`module_refs`）"
    );
    assert!(
        !api_source.contains("is_module_segment("),
        "段形态闸归 `paths::rust_module_path`（装配点零第二份判据）"
    );
    assert!(
        api_source.contains("kind == paths::GeneratedKind::Rust"),
        "判据按语言分列（`kind == Rust` 才筛，TS 侧零筛选）"
    );
}

/// 正向（**D48 ②** / 闸二补漏面）：`render` 的 `from` 经 `ts_string_literal` 产出——
/// specifier 含 `'` / 反斜杠 / 换行时产物仍是**合法 TS**（不是裸插值）。
///
/// 源码自证两条：`ts_string_literal(specifier)` 恰 1 处；裸拼 `from '{<插值}` 形态零命中。
#[test]
fn render的from经ts_string_literal() {
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let file = ".dev-team/architecture/models/Backend/Infra/App.Backend.Infra.ArchiRuntime.md";
    let source = mirrored_schema_text(fqn, reexport_def(fqn, "Archived", fqn), "");
    let (contract, schema): (crate::api::contract::Contract, serde_json::Value) =
        crate::api::mod_test::prepare(&source, fqn, file);

    for name in ["it's", "a\\b", "a\nb"] {
        let mut modules = BTreeMap::new();
        modules.insert(
            fqn.to_owned(),
            ModuleRef {
                module_path: rust_module_path("crates/infra/archi").expect("合法模块路径"),
                ts_specifier: Some(name.to_owned()),
                is_public: true,
            },
        );
        let target = EmitTarget {
            kind: GeneratedKind::TypeScript,
            form: EntryForm::SubdirModule,
            is_public: true,
            modules,
        };
        let text = render_ts(&contract, &schema, &meta(), &target, &BTreeMap::new());
        let literal = crate::api::emit::ts::ts_string_literal(name);
        assert!(
            text.contains(&format!("from {literal};")),
            "specifier 经 `ts_string_literal` 产出（合法 TS，非裸插值；name = {name:?}）：\n{text}"
        );
        // 断言单引号串形态：`from '` 开、`';` 收（裸插值同样形，故再钉转义后的差异）
        assert!(
            literal.starts_with('\'') && literal.ends_with('\''),
            "字面量首末均为单引号：{literal:?}"
        );
        if name.contains('\'') {
            assert!(
                literal.contains("\\'"),
                "`'` 被转义（裸插值会断串）：{literal:?}"
            );
        }
        if name.contains('\\') {
            assert!(literal.contains("\\\\"), "反斜杠被转义：{literal:?}");
        }
        if name.contains('\n') {
            assert!(
                !literal.contains('\n'),
                "裸换行 MUST NOT 进字面量：{literal:?}"
            );
        }
    }

    let ts_source = include_str!("emit/ts.rs");
    assert_eq!(
        ts_source.matches("ts_string_literal(specifier)").count(),
        1,
        "`ts_string_literal(specifier)` 恰 1 处（唯一 specifier 转义点）"
    );
    assert!(
        !ts_source.contains("from '{"),
        "裸拼 `from '{{<插值>` 的形态零命中（D48 ② 的补漏面）"
    );
    assert!(
        !ts_source.contains("from '{specifier}'"),
        "裸拼 `from '{{specifier}}'` 的形态零命中"
    );
}

// ---------------------------------------------------------------------------
// 模块段的关键字面（D50）：关键字即拒绝、常量表单点持有、零第二形态
// ---------------------------------------------------------------------------

/// 从来源文件内机械抽取 `const RUST_KEYWORDS` 的 51 个字面量（两段之间不插行注释，
/// 故逐值对拍不会因折行失真）。
fn rust_keywords(source: &str) -> Vec<String> {
    let start = source
        .find("const RUST_KEYWORDS: [&str; 51] = [")
        .expect("`const RUST_KEYWORDS: [&str; 51]` 在案");
    let body = &source[start..];
    let end = body.find("];").expect("常量表以 `];` 收尾");
    body[..end]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// 正向（**D50** 行为判据）：Rust 关键字一律拒绝——`pub use crate::<关键字>::X;` 是
/// **语法位置**，放行即产出不可编译文本（本仓真实来源：
/// `crates/infra/agent/src/sdk/mod.rs` 的 `pub(crate) mod r#loop;`）；合法非关键字一律
/// 通过。判定只经 `is_module_segment` 的公共语义观测（`pub(crate)` 对本模块可见，
/// 零 test-only `pub` 放宽）。
#[test]
fn is_module_segment关键字即拒绝() {
    for keyword in [
        "loop", "crate", "self", "type", "super", "impl", "use", "fn", "mod", "pub", "struct",
        "enum", "match", "move", "ref", "where", "while", "return", "static", "trait", "unsafe",
        "as", "async", "await", "break", "const", "continue", "dyn", "else", "extern", "false",
        "for", "if", "in", "let", "mut", "Self", "true", "abstract", "become", "box", "do",
        "final", "macro", "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
    ] {
        assert!(
            !is_module_segment(keyword),
            "关键字 `{keyword}` MUST 被拒（进 `pub use` 的模块段位置即不可编译）"
        );
    }

    for token in [
        "archi",
        "agent",
        "foundation",
        "welcome",
        "_x1",
        "x",
        "A1",
        "u8",
    ] {
        assert!(
            is_module_segment(token),
            "合法非关键字 `{token}` MUST 通过（闸只拒关键字，不误伤形态合法名）"
        );
    }

    // 反例：`r#<关键字>` 是第二形态、MUST NOT 产出——一旦引入，`paths.rs` 内必现 `r#`
    let source = include_str!("paths.rs");
    assert_eq!(
        source.matches("\"r#\"").count(),
        0,
        "`paths.rs` 内零 `\"r#\"` 形态（零改名、零第二形态）"
    );
}

/// 边界（**D48 / D50**）：字符集与空串边界——`[A-Za-z_][A-Za-z0-9_]*` 且空串不合法；
/// **零归一化**（`-` 不被换成 `_`、不剥扩展名、不大小写折叠）；超长形态不 panic。
#[test]
fn is_module_segment字符集边界() {
    for token in [
        "",
        "1abc",
        "a-b",
        "a b",
        "a.b",
        "a/b",
        "welcome-view.tsx",
        "中文",
        "🎯",
        "a\nb",
        "a/b/c",
        "$x",
    ] {
        assert!(
            !is_module_segment(token),
            "非法模块段 MUST 被拒：{token:?}（形态 `[A-Za-z_][A-Za-z0-9_]*`）"
        );
    }

    for token in ["_", "_9", "A", "a", "abc123", "A_b_C"] {
        assert!(
            is_module_segment(token),
            "形态合法且非关键字 MUST 通过：{token:?}"
        );
    }

    // 超长（>1000 chars）合法形态：不 panic、裁定可判
    let long = "a".repeat(1200);
    assert!(
        is_module_segment(&long),
        "超长纯 ASCII 标识符仍是合法形态（无长度上限）"
    );

    // 零归一化：`-` 不被清洗成 `_` 后再判（清洗即第二套命名，D40 明禁）
    assert_ne!(
        is_module_segment("a-b"),
        is_module_segment("a_b"),
        "零归一化：`a-b` 与 `a_b` 的裁定 MUST NOT 相同（不自动改写）"
    );

    // 末段取自路径时零清洗：`module_name` 体内零字符改写调用
    let source = include_str!("paths.rs");
    let start = source
        .find("pub fn module_name(element_root: &str) -> String {")
        .expect("`module_name` 在案");
    let body = &source[start..];
    let end = body.find("\n}\n").expect("`module_name` 函数体收尾");
    let body = &body[..end];
    for cleaner in [
        "replace(",
        "trim_matches(",
        "trim_end_matches(",
        "to_lowercase(",
    ] {
        assert!(
            !body.contains(cleaner),
            "`module_name` 体内零 `{cleaner}`（纯派生、零清洗）"
        );
    }
}

/// 正向（**D50**）：`RUST_KEYWORDS` 恰 **51** 值（38 严格关键字 + 13 保留字），逐值
/// `is_module_segment(词) == false`；去重后长度不变（漏值 / 重复不可绕过）。值的真值源
/// 是产品文件内的常量表本体（`include_str!` 机械抽取，MUST NOT 手抄第二份）。
#[test]
fn rust_keywords封闭五十一值() {
    let source = include_str!("paths.rs");
    let keywords = rust_keywords(source);
    assert_eq!(
        keywords.len(),
        51,
        "常量表恰 51 值（38 严格关键字 + 13 保留字）：{keywords:?}"
    );

    let mut unique = keywords.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 51, "常量表零重复（去重后长度不变）");

    for keyword in &keywords {
        assert!(
            !is_module_segment(keyword),
            "常量表内的 `{keyword}` MUST 被 `is_module_segment` 拒绝"
        );
    }

    // 38 + 13 两段的分界：严格关键字段与保留字段各在案（首段末位 `while`、次段首位
    // `abstract`，两段之间不插行注释，故此处逐值对拍不受折行影响）
    assert_eq!(
        keywords.iter().position(|word| word.as_str() == "abstract"),
        Some(38),
        "严格关键字段恰 38 项（`abstract` 是保留字段首位）"
    );
    assert_eq!(
        keywords.last().map(String::as_str),
        Some("yield"),
        "保留字段末位 `yield`"
    );
}

/// 边界（**D50** 源码自证）：`const RUST_KEYWORDS` 在 `paths.rs` 内**恰 1 处**且类型为
/// `[&str; 51]`；零 `matches!(token` 长臂（关键字判据 MUST 由常量表持有、MUST NOT 散在
/// 匹配臂里）；`is_module_segment` 体内**同时**含常量引用与字符集判定（两项缺一即不成
/// 合取）；关键字集在其余产品文件内零第二份。
#[test]
fn rust_keywords单点持有() {
    let source = include_str!("paths.rs");
    assert_eq!(
        source.matches("const RUST_KEYWORDS").count(),
        1,
        "`const RUST_KEYWORDS` 恰 1 处定义"
    );
    assert!(
        source.contains("const RUST_KEYWORDS: [&str; 51]"),
        "常量类型为 `[&str; 51]`（长度即契约，改表必改类型）"
    );
    assert!(
        !source.contains("matches!(token"),
        "零 `matches!(token` 长臂（常量表之外的匹配臂形态即第二份判据）"
    );

    // 判据体的合取二项：字符集判定在 `is_module_segment`、常量引用在唯一词表入口
    // `is_rust_keyword`（两者合取仍成立，只是常量引用多一层单点包装）
    let start = source
        .find("pub(crate) fn is_module_segment(token: &str) -> bool {")
        .expect("`is_module_segment` 在案");
    let body = &source[start..];
    let end = body.find("\n}\n").expect("判据体收尾");
    let body = &body[..end];
    assert!(
        body.contains("is_rust_keyword("),
        "`is_module_segment` 调唯一词表入口（合取第二项）：\n{body}"
    );
    assert!(
        body.contains("is_ascii_alphabetic") && body.contains("is_ascii_alphanumeric"),
        "判据体内含字符集判定（合取第一项）：\n{body}"
    );
    let keyword_start = source
        .find("pub(crate) fn is_rust_keyword(token: &str) -> bool {")
        .expect("`is_rust_keyword` 在案（词表的唯一读取点）");
    let keyword_body = &source[keyword_start..];
    let keyword_end = keyword_body.find("\n}\n").expect("词表入口收尾");
    assert!(
        keyword_body[..keyword_end].contains("RUST_KEYWORDS"),
        "词表入口引用常量表（合取第二项）：\n{keyword_body}"
    );

    // 关键字集零第二份：其余产品文件不各持一份关键字清单
    for (path, other) in [
        ("emit/rust.rs", include_str!("emit/rust.rs")),
        ("emit/ts.rs", include_str!("emit/ts.rs")),
        ("contract.rs", include_str!("contract.rs")),
        ("check.rs", include_str!("check.rs")),
    ] {
        assert!(
            !other.contains("RUST_KEYWORDS"),
            "`{path}` 内零 `RUST_KEYWORDS`（关键字表单点）"
        );
    }
}

/// 异常（**D50** 源码自证 / 逐产品文件枚举——MUST NOT 目录级 `grep`：`*_test.rs` 的
/// 字面量会把判据变噪声）：`paths.rs`（模块段不得出 `r#`）与 `naming.rs`
/// 的 `r#`（字段位的关键字转义，出在 [`field_ident`] 单点）两面分判；
/// `paths.rs` 内零 `replace('-', '_')`（零清洗 = 零第二套命名的直接证据）。
#[test]
fn 零第二形态与零清洗() {
    let paths = include_str!("paths.rs");
    assert_eq!(
        paths.matches("\"r#\"").count(),
        0,
        "`paths.rs` 内零 `\"r#\"`（模块段改名成原始标识符是第二形态，MUST NOT）"
    );
    assert_eq!(
        paths.matches("r#{").count(),
        0,
        "`paths.rs` 内零 `r#{{`（`format!` 侧同样不产原始标识符）"
    );

    // `naming.rs` 的 `r#` 只能出在字段名派生单点（关键字转义是本变更的正式词汇，而非清洗）：
    // 字面量恰 1 处（`RAW_PREFIX` 常量）、产出恰 1 处（`format!("r#{{name}}")`）。
    let naming = include_str!("naming.rs");
    assert_eq!(
        naming.matches("\"r#\"").count(),
        1,
        "`naming.rs` 的 `\"r#\"` 字面量恰 1 处（`RAW_PREFIX` 常量）"
    );
    assert_eq!(
        naming.matches("r#{name}").count(),
        1,
        "`naming.rs` 的 `r#{{name}}` 恰 1 处（`field_ident` 的关键字转义单点）"
    );
    let rust = include_str!("emit/rust.rs");
    assert_eq!(
        rust.matches("\"r#\"").count(),
        0,
        "字段名派生已迁 `naming.rs`：`emit/rust.rs` 零 `\"r#\"` 字面量"
    );

    let source = include_str!("paths.rs");
    for cleaner in [
        "replace('-', '_')",
        "replace('-',\"_\")",
        "replace('-', \"_\")",
    ] {
        assert!(
            !source.contains(cleaner),
            "`paths.rs` 内零 `{cleaner}`（末段零清洗：清洗即静默错配）"
        );
    }
}

/// 边界（**AC-5 / C9**）：`is_rust_keyword` 是 `RUST_KEYWORDS` 的唯一读取入口，两面分工
/// 可逐值对拍——关键字词恒 `true`；合法非关键字段（`view` / `_x` / `a1`）恒 `false`。
///
/// `&str` 无 `None` 形态，故边界只经字符比较：空串 / NUL / emoji / 控制字符 / 超长（>1000
/// chars）一律 `false`、零 panic、**零归一化**（首末空白不 trim、大小写不折叠、子串不命中）。
/// 与 `is_module_segment` 的空串拒收同判（`""` 两边都 `false`）。
///
/// 合取两项的行为面证据：`is_module_segment(t) == (形态合法 ∧ !is_rust_keyword(t))`——词表
/// 判定只有一处，模块段判定只是「字符集 ∧ 非关键字」的合取。
#[test]
fn is_rust_keyword词表入口与str边界() {
    // 形态判据的测试侧对照物（`[A-Za-z_][A-Za-z0-9_]*`）：只用于对拍合取两项，不进产品面
    let well_formed = |token: &str| {
        let mut characters = token.chars();
        match characters.next() {
            Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
            _ => return false,
        }
        characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
    };

    for keyword in ["fn", "type", "in", "abstract", "match", "move", "loop"] {
        assert!(is_rust_keyword(keyword), "关键字 `{keyword}` MUST 命中词表");
    }

    // 四不可 raw 词仍在词表内——「不可 raw」是装载期写闸的分档（`schema.rs`），词表入口零
    // 分档：给它另立一套判据就是第二份真相
    for denied in ["self", "Self", "super", "crate"] {
        assert!(
            is_rust_keyword(denied),
            "`{denied}` 仍是关键字（词表入口零分档，拒收理由在装载期写闸）"
        );
        assert!(
            !is_module_segment(denied),
            "`{denied}` 作模块段 MUST 被拒（合取第二项命中）"
        );
    }

    for legal in ["view", "_x", "a1", "A_b_C"] {
        assert!(
            !is_rust_keyword(legal),
            "合法非关键字段 `{legal}` MUST 不命中词表"
        );
        assert!(
            is_module_segment(legal),
            "合法非关键字段 `{legal}` MUST 作模块段通过"
        );
    }

    // 关键字组 / 合法组 / 形态非法组三段对拍（按组合并只为可读，判据同一条）
    let groups: [&[&str]; 3] = [
        &["fn", "in", "abstract", "self", "crate", "type"],
        &["view", "_x", "a1"],
        &["1abc", "a-b", "", "🎯", "a\nb"],
    ];
    for group in groups {
        for &token in group {
            assert_eq!(
                is_module_segment(token),
                well_formed(token) && !is_rust_keyword(token),
                "`{token:?}` 的模块段裁定 MUST 等于「形态合法 ∧ 非关键字」（词表入口唯一）"
            );
        }
    }

    let boundaries: [&[&str]; 2] = [
        &["", "\0", "\0fn", "🎯", "🎯fn"],
        &["\n", "\r", "a\tb", " fn", "fn ", "FN"],
    ];
    for group in boundaries {
        for &token in group {
            assert!(
                !is_rust_keyword(token),
                "`{token:?}` MUST 不命中词表（零归一化、零 trim、零大小写折叠、零子串匹配）"
            );
        }
    }
    assert!(
        !is_module_segment(""),
        "空串两边同判：`is_module_segment(\"\")` 为 false（与词表入口的空串 false 一致）"
    );

    // 超长（>1000 chars）：命中判据是等值比较而非包含，故长串即便以关键字收尾 / 重复也不命中
    let long = "a".repeat(1200);
    let long_prefixed = format!("{long}fn");
    let long_repeated = "fn".repeat(600);
    for (label, token) in [
        ("1200 个 a", long.as_str()),
        ("超长且以 `fn` 收尾", long_prefixed.as_str()),
        ("`fn` 重复 600 次", long_repeated.as_str()),
    ] {
        assert!(
            !is_rust_keyword(token),
            "{label}（{} chars）MUST 不命中词表、零 panic",
            token.chars().count()
        );
    }
}

/// 边界：空 root / 盘符风格 root / 尾分隔符 / 超长 root（1200 字符）——`directory` 恒与
/// `archi_models_dir` 同值、末段恒 `models`，不 panic。
#[test]
fn directory边界root形态仍与layout同值() {
    let long = format!("C:\\{}", "a".repeat(1200));
    for (label, root) in [
        ("空 root", Path::new("")),
        ("盘符 root", Path::new(r"C:\demo\alpha")),
        ("尾分隔符 root", Path::new("/ws/")),
        ("超长 root", Path::new(long.as_str())),
    ] {
        assert_eq!(
            directory(root),
            archi_models_dir(root),
            "{label}：`directory` 与 `archi_models_dir` 是同一值"
        );
        assert_eq!(
            directory(root).file_name().and_then(|name| name.to_str()),
            Some("models"),
            "{label}：末段恒 models"
        );
    }
}

/// 边界（AC-1）：`schema_path` 末段恒 `<叶段>.schema.json`、单段 FQN 落契约目录根、root
/// 三形态父链与 `contract_path` 同源。
#[test]
fn schema_path边界形态与contract同源() {
    for root in [Path::new("/ws"), Path::new(""), Path::new("/ws/")] {
        let path = schema_path(root, "App")
            .unwrap_or_else(|| panic!("合法 FQN 应可派生：root = {root:?}"));
        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some("App.schema.json"),
            "末段恒 `<叶段>.schema.json`：root = {root:?}"
        );
        assert_eq!(
            path.parent(),
            Some(directory(root).as_path()),
            "单段 FQN 落契约目录根：root = {root:?}"
        );

        let contract = contract_path(root, "App.Backend.Infra.ArchiRuntime").expect("合法 FQN");
        let schema = schema_path(root, "App.Backend.Infra.ArchiRuntime").expect("合法 FQN");
        assert_eq!(
            schema.parent(),
            contract.parent(),
            "两函数父目录逐字相等：root = {root:?}"
        );
    }
}

/// 边界：超长合法 FQN（1200 字符、零分隔符）与含换行的合法 FQN 均 `Some` 且不 panic
/// （判据只看形态，不清洗内容）。
#[test]
fn contract_path超长与特殊字符fqn放行() {
    let root = Path::new("/ws");
    let long = format!("App.{}", "a".repeat(1200));
    let path = contract_path(root, &long).unwrap_or_else(|| panic!("超长合法 FQN 应可派生"));
    assert_eq!(
        path.parent(),
        Some(directory(root).join("App").as_path()),
        "父目录 = `models/App`（`App.<末段>` 去掉叶段后只剩根段）"
    );
    assert!(schema_path(root, &long).is_some(), "schema 路径同步放行");

    for fqn in ["App.🎯.Target", "App.Core.Line\nBreak"] {
        let contract =
            contract_path(root, fqn).unwrap_or_else(|| panic!("形态合法即放行：{fqn:?}"));
        let schema = schema_path(root, fqn).unwrap_or_else(|| panic!("形态合法即放行：{fqn:?}"));
        assert_eq!(
            contract.parent(),
            schema.parent(),
            "两函数父目录同源：{fqn:?}"
        );
        assert!(
            dot_segments(&contract).is_empty() && dot_segments(&schema).is_empty(),
            "零目录穿越段：{fqn:?}"
        );
    }
}

/// 取 `signature` 起的函数体原文（到首个行首 `}` 为止）。
fn function_body<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("缺少函数签名 `{signature}`"));
    let rest = &source[start..];
    let end = rest.find("\n}\n").map_or(rest.len(), |index| index + 1);
    &rest[..end]
}

// ---------------------------------------------------------------------------
// schema_fqn：接口文件相对路径（分层目录段 + 叶段主干）的唯一反查
// ---------------------------------------------------------------------------

/// 正向：分层目录段 + 叶段主干拼回 FQN；与 `schema_path` 的落盘（相对契约目录）往返一致。
#[test]
fn 路径反查唯一() {
    assert_eq!(
        schema_fqn(Path::new("App/Auth.schema.json")),
        Some("App.Auth".to_owned())
    );
    assert_eq!(
        schema_fqn(Path::new("App/Backend/Infra/ArchiRuntime.schema.json")),
        Some("App.Backend.Infra.ArchiRuntime".to_owned())
    );
    for fqn in ["App.Auth", "App.Backend.Infra.ArchiRuntime"] {
        let path = schema_path(Path::new(""), fqn).expect("合法 FQN");
        let relative = path
            .strip_prefix(directory(Path::new("")))
            .expect("落点恒在契约目录内");
        assert_eq!(
            schema_fqn(relative),
            Some(fqn.to_owned()),
            "落盘路径往返一致：{fqn}"
        );
    }
    assert_eq!(
        schema_fqn(Path::new("App.schema.json")),
        Some("App".to_owned()),
        "单段 FQN 落契约目录根 ⇒ Some"
    );
}

/// 异常：非接口后缀 / 旧式全 FQN 文件名（主干带点）/ 空主干 / `..` / 绝对前缀 ⇒ 全 `None`
/// ——反查只认「分层目录段 + 无点叶段」这一种派生形态。
#[test]
fn 非派生形态零命中() {
    for path in [
        Path::new("App/Auth.md"),
        Path::new("schema.json"),
        Path::new("App/Auth.schema.JSON"),
        Path::new("App.Core.Auth.schema.json"),
        Path::new("App/../App/Auth.schema.json"),
        Path::new("/App/Auth.schema.json"),
    ] {
        assert_eq!(schema_fqn(path), None, "非派生形态零命中：{path:?}");
    }
}

/// 边界：超长叶段 / 含 emoji 的叶段原样保留；多重后缀 ⇒ 主干仍带点 ⇒ `None`（不 panic）。
#[test]
fn 叶段边界不panic() {
    let long = PathBuf::from(format!("App/{}.schema.json", "a".repeat(1200)));
    assert!(
        schema_fqn(&long).is_some_and(|fqn| fqn == format!("App.{}", "a".repeat(1200))),
        "超长叶段仍按后缀切分"
    );
    assert_eq!(
        schema_fqn(Path::new("App/🎯.schema.json")),
        Some("App.🎯".to_owned()),
        "emoji 叶段原样保留"
    );
    assert_eq!(
        schema_fqn(Path::new("App/Auth.schema.json.json")),
        None,
        "后缀不在串尾 ⇒ 主干带点 ⇒ None（后缀常量唯一，零模糊匹配）"
    );
}

// ---------------------------------------------------------------------------
// 形态判据的可见性：`is_fqn` / `checked_root`（写闸与 link 共用同一判据）
// ---------------------------------------------------------------------------

/// 边界：`is_fqn` 已提为 `pub`（`link` 的 FQN 形态判据复用）；合法四段 / 单段 / 空串 /
/// 带中划线四形态逐值。
#[test]
fn link复用同一判据() {
    for valid in ["App", "App.Auth", "App.Backend.Infra.ArchiRuntime"] {
        assert!(is_fqn(valid), "合法 FQN：{valid}");
    }
    for invalid in ["", "App..Auth", "App.", "App/Auth", "C:App"] {
        assert!(!is_fqn(invalid), "非法 FQN：{invalid:?}");
    }
}

/// 边界：`checked_root` 已提为 `pub(crate)`（写面 `path_on_disk` 复用「归一 + 越根」判据）
/// ——`""` / `"."` / `"./"` / `"a/./b"` / `"../x"` / 绝对路径六形态与 `entry_state` 同判据；
/// 两次调用幂等。
#[test]
fn 写面复用同一归一() {
    assert_eq!(checked_root(""), None, "空串越根");
    assert_eq!(checked_root("."), None, "单个点段越根");
    assert_eq!(checked_root("./"), None, "点斜杠归一后为空");
    assert_eq!(checked_root("a/./b"), None, "含点段");
    assert_eq!(checked_root("../x"), None, "越根");
    assert_eq!(checked_root("/etc/passwd"), None, "绝对路径");
    assert_eq!(
        checked_root("./src/alpha/"),
        Some("src/alpha".to_owned()),
        "合法形态归一去前导点斜杠与尾斜杠"
    );
    assert_eq!(
        checked_root("./src/alpha/"),
        checked_root("./src/alpha/"),
        "两次调用幂等"
    );
}

/// 异常（资产① 落点单份）：`paths.rs` 内 `carrier_path` / `doc_path` 零命中——文档落点
/// 恒为派生 `<叶段>.md`，不存在第二份载体派生。
#[test]
fn 载体派生单份() {
    let source = include_str!("paths.rs");
    for retired in [
        "pub fn carrier_path",
        "pub fn doc_path",
        "carrier_path(",
        "doc_path(",
    ] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "该符号已随资产① 落点收面退役：{retired}"
        );
    }
}

// ---------------------------------------------------------------------------
// 生成面 `generation_entry`（同一条解析链 + 声明即信任）
//
// 两面共用 `resolve`：本节每个用例都把 `entry_state` 与 `generation_entry` 并置断言，
// 「哪一面松、松在哪一条判据」因此逐条可读——不是两份互相独立的期望表。
// ---------------------------------------------------------------------------

/// 带显式 `entry` 声明的元素（声明原文直传，归一由被测函数完成）。
fn declared(fqn: &str, paths: &[&str], entry: &str) -> ArchiElement {
    let mut element = element(fqn, paths);
    element.entry = Some(entry.to_owned());
    element
}

/// 正向（声明即信任）：显式声明且形态合法而文件**不在盘** ⇒ 生成面 `Resolved`、检查面
/// 同夹具 `Invalid(NotOnDisk)`——两面唯一差别是存在判据，形态位与入口串逐字相同。
#[test]
fn generation_entry声明即信任() {
    let temp = TempDir::new("generation-entry-trust");

    let crate_element = declared(
        "App.Core.Archi",
        &["crates/core/archi/"],
        "crates/core/archi/src/lib.rs",
    );
    assert_eq!(
        generation_entry(temp.root(), &crate_element),
        EntryState::Resolved {
            form: EntryForm::Crate,
            entry: "crates/core/archi/src/lib.rs".to_owned(),
        },
        "声明即信任：文件不在盘也产出入口（契约先行中间态）"
    );
    assert_eq!(
        entry_state(temp.root(), &crate_element),
        EntryState::Invalid(EntryProblem::NotOnDisk {
            entry: "crates/core/archi/src/lib.rs".to_owned(),
        }),
        "同夹具检查面仍判 NotOnDisk"
    );

    let subdir = declared("App.Views", &["src/views/"], "src/views/index.tsx");
    assert_eq!(
        generation_entry(temp.root(), &subdir),
        EntryState::Resolved {
            form: EntryForm::SubdirModule,
            entry: "src/views/index.tsx".to_owned(),
        },
        "目录形态入口按声明派生态位"
    );

    let single = declared(
        "App.Frontend.Welcome",
        &["views/welcome-view.tsx"],
        "views/welcome-view.tsx",
    );
    assert_eq!(
        generation_entry(temp.root(), &single),
        EntryState::Resolved {
            form: EntryForm::SingleFile,
            entry: "views/welcome-view.tsx".to_owned(),
        },
        "单文件形态：文件未落盘也按声明派生"
    );

    let messy = declared(
        "App.Core.Archi",
        &["crates/core/archi/"],
        "./crates/core/archi/src/api.rs",
    );
    assert_eq!(
        generation_entry(temp.root(), &messy),
        EntryState::Resolved {
            form: EntryForm::SingleFile,
            entry: "crates/core/archi/src/api.rs".to_owned(),
        },
        "归一后原样（不去扩展名、零清洗）；形态只由入口自身派生——`src/api.rs` 不是          `src/lib.rs`、也不是 `mod.rs` / `index.*`，故是单文件形态"
    );
}

/// 边界：未声明 ⇒ 两面恒 `Absent(Undeclared)`（候选已删，目录型根不再有兜底）；`"none"`
/// ⇒ 两面 `Absent(Disabled)`；形态非法 ⇒ 两面 `Invalid(Malformed)`。
#[test]
fn generation_entry未声明与none恒absent() {
    let temp = TempDir::new("generation-entry-absent");

    // 目录型根 + 目录内 `src/lib.rs` 在盘：未声明仍 Absent（零候选兜底）
    temp.touch("crates/core/generated/src/lib.rs");
    let undeclared = element("App.Backend.GeneratedBindings", &["crates/core/generated/"]);
    assert_eq!(
        generation_entry(temp.root(), &undeclared),
        EntryState::Absent(EntryAbsence::Undeclared),
        "生成面不推导候选"
    );
    assert_eq!(
        entry_state(temp.root(), &undeclared),
        EntryState::Absent(EntryAbsence::Undeclared),
        "检查面同判"
    );

    let disabled = declared("App.Frontend.Bindings", &["src/types/generated/"], "none");
    assert_eq!(
        generation_entry(temp.root(), &disabled),
        EntryState::Absent(EntryAbsence::Disabled),
        "`\"none\"` 在生成面同样零产出"
    );

    let malformed = declared("App.Core.X", &["crates/core/x/"], "../x.rs");
    assert_eq!(
        generation_entry(temp.root(), &malformed),
        EntryState::Invalid(EntryProblem::Malformed {
            entry: "../x.rs".to_owned(),
        }),
        "形态非法在生成面同样拒收（不猜 Rust）"
    );
}

/// 边界（签名锚）：两函数入参恰 `(root, element)`——`elements` 形参零命中，全 crate
/// 零 `entry_state(root, &elements,` 形态的调用点。
#[test]
fn 两个薄入口去elements形参() {
    let source = include_str!("paths.rs");
    assert_eq!(
        source
            .matches("pub fn entry_state(root: &Path, element: &ArchiElement) -> EntryState")
            .count(),
        1,
        "检查面签名恰两参"
    );
    assert_eq!(
        source
            .matches("pub fn generation_entry(root: &Path, element: &ArchiElement) -> EntryState")
            .count(),
        1,
        "生成面签名恰两参"
    );
    for retired in [
        "entry_state(root, elements",
        "generation_entry(root, elements",
        "entry_state(root, &elements",
        "generation_entry(root, &elements",
    ] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "`elements` 形参零残留：{retired}"
        );
    }
}
// ---------------------------------------------------------------------------
// 解析链单点源码自证（两面共用 `resolve`：零第二份判定 / 零第二份读盘）
// ---------------------------------------------------------------------------

/// 某函数定义到首个顶格 `}` 之间的产品代码行（剔行注释后切片）。
fn paths_function_body(lines: &[&str], signature: &str) -> Vec<String> {
    let start = lines
        .iter()
        .position(|line| line.contains(signature))
        .unwrap_or_else(|| panic!("源码缺 {signature:?}"));
    let mut end = start;
    while end + 1 < lines.len() {
        end += 1;
        // 顶格 `}` 才是函数收口（嵌套块的收口带缩进）
        if lines[end] == "}" {
            break;
        }
    }
    lines[start..=end]
        .iter()
        .map(|line| (*line).to_owned())
        .collect()
}

/// 正向（单点）：`fn resolve(` 恰一处定义；`is_file(` 恰一处且在该函数体内（唯一读盘点）；
/// 两个薄入口各恰一行 `resolve(` 调用，第二实参分别 `true` / `false`。
#[test]
fn 两面共用resolve单点() {
    let code: Vec<&str> = include_str!("paths.rs")
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert_eq!(
        code.iter()
            .filter(|line| line.contains("fn resolve("))
            .count(),
        1,
        "`fn resolve(` 定义恰一处"
    );
    assert_eq!(
        code.iter().filter(|line| line.contains("is_file(")).count(),
        1,
        "存在判据恰一处（约定候选已删）"
    );
    let resolve_body = paths_function_body(&code, "fn resolve(").join("\n");
    assert_eq!(
        resolve_body.matches("is_file(").count(),
        1,
        "唯一读盘点在 `resolve` 体内"
    );

    let calls: Vec<&str> = code
        .iter()
        .copied()
        .filter(|line| line.trim_start().starts_with("resolve(root, element, "))
        .collect();
    assert_eq!(calls.len(), 2, "两个薄入口各恰一行 `resolve(` 调用");
    assert_eq!(
        calls.iter().filter(|line| line.contains(", true)")).count(),
        1,
        "检查面实参恒 `true`"
    );
    assert_eq!(
        calls
            .iter()
            .filter(|line| line.contains(", false)"))
            .count(),
        1,
        "生成面实参恒 `false`"
    );
}

// ---------------------------------------------------------------------------
// 契约面第二个 op `is_fqn`（AC9）：形态边界零回归，本变更零 delta
// ---------------------------------------------------------------------------

/// 边界（AC9 契约面零回归）：`is_fqn` 与 `link` / `$ref` 前缀共用形态判据——合法（单段 / 四段 /
/// 千字符超长）与非法（空串 / 空段 / 尾点 / 首点 / 含 `/` / 含 `\` / 盘符前缀）逐值；带点段的
/// 「文件名形态」不归本谓词（归 `schema_fqn` 的 stem 判据）。
#[test]
fn is_fqn边界与schema_fqn分工() {
    let long = "A".repeat(1200);
    for valid in [
        "App",
        "App.Auth",
        "App.Backend.Infra.ArchiRuntime",
        long.as_str(),
    ] {
        assert!(is_fqn(valid), "合法 FQN：{valid:.20?}");
    }
    for invalid in [
        "",
        "App..Auth",
        "App.",
        ".App",
        "App/Auth",
        r"App\Auth",
        "C:App",
    ] {
        assert!(!is_fqn(invalid), "非法 FQN：{invalid:?}");
    }

    assert!(
        is_fqn("App.Core.Mod.schema.json"),
        "形态谓词只管点段形态（后缀归 `schema_fqn`）"
    );
    assert_eq!(
        schema_fqn(Path::new("App/Core/Mod.schema.json")),
        Some("App.Core.Mod".to_owned()),
        "分层目录段 + 叶段主干拼回 FQN"
    );
    assert_eq!(
        schema_fqn(Path::new("App/Core/Mod.Schema.json")),
        None,
        "主干带点 / 后缀不符 ⇒ 反查失败（不把非派生位置当接口）"
    );

    let source = include_str!("paths.rs");
    assert_eq!(
        source.matches("pub fn is_fqn").count(),
        1,
        "契约面 op `is_fqn` 定义恰一处（本变更零 delta）"
    );
}

// ---------------------------------------------------------------------------
// 与元素事实的分界（`entry` 可解析 ⇎ `path` 下有源文件）
// ---------------------------------------------------------------------------

/// 边界（AC-15 相邻面）：入口解析与元素事实**互不蕴含**，两函数组合各断言一形态——
/// ① `Resolved` + `element_has_code == false`：入口存在性判据只看 `is_file`，而元素事实
/// 走 `walk_source_files`（构建产物目录被遍历剪枝，两判据不同源）；
/// ② `Absent` + `has_code == true`：目录型根未声明 `entry`、约定候选全不落盘，但目录里
/// 有源文件。本用例只锚分界，不在本文件重算元素事实。
#[test]
fn 入口解析与元素事实互不蕴含() {
    let declared = TempDir::new("entry-vs-fact");
    declared.touch("dist/mod/index.ts");
    let trusted = ArchiElement {
        entry: Some("dist/mod/index.ts".to_owned()),
        ..element("App.Dist", &["dist/mod/"])
    };
    let state = entry_state(declared.root(), &trusted);
    assert!(
        matches!(state, EntryState::Resolved { .. }),
        "声明的入口在盘且落在 path 内 ⇒ Resolved：{state:?}"
    );
    assert!(
        !crate::drift::fact::element_has_code(declared.root(), &trusted),
        "遍历面剪掉构建产物目录 ⇒ 元素事实为「无代码」（两判据不同源）"
    );

    let plain = TempDir::new("fact-vs-entry");
    plain.touch("src/mod/x.ts");
    let bare = element("App.Mod", &["src/mod/"]);
    assert_eq!(
        entry_state(plain.root(), &bare),
        EntryState::Absent(crate::dto::EntryAbsence::Undeclared),
        "目录型根未声明 entry 且约定候选全不落盘 ⇒ Absent"
    );
    assert!(
        crate::drift::fact::element_has_code(plain.root(), &bare),
        "目录下有源文件 ⇒ 元素事实为「有代码」（互不蕴含的另一半）"
    );
}

// ---------------------------------------------------------------------------
// 元素根唯一判据 `duplicate_root` / `RootConflict`
// （本变更：生成前置闸与写面提示共用的唯一实现）
// ---------------------------------------------------------------------------

/// 元素根投影：`(FQN, path 原文)` 表 → `duplicate_root` 的入参形态（两个消费面各投影一行，
/// MUST NOT 为此另建元素表）。
fn conflicts(elements: &[(&str, &[&str])]) -> Vec<RootConflict> {
    let owned: Vec<(&str, Vec<String>)> = elements
        .iter()
        .map(|(fqn, paths)| {
            (
                *fqn,
                paths
                    .iter()
                    .map(|path| (*path).to_owned())
                    .collect::<Vec<String>>(),
            )
        })
        .collect();
    duplicate_root(owned.iter().map(|(fqn, paths)| (*fqn, paths.as_slice())))
}

/// 仓库根（`crates/core/archi` 上溯六层）——契约面资产的读面基准。
fn repo_root() -> PathBuf {
    let mut root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for _ in 0..6 {
        root = root.parent().expect("archi crate 应位于仓库内的六层深处");
    }
    root.to_path_buf()
}

/// 正向（口径一 / 口径五）：两元素声明同一归一根 ⇒ 恰 1 条，`path` 为**归一根**、`fqns`
/// 为字典序；输入序（谁先声明）不影响结论。
#[test]
#[allow(non_snake_case)]
fn duplicate_root同根报一条且fqns字典序() {
    let forward = conflicts(&[
        ("App.Zeta", &["crates/shared/"]),
        ("App.Alpha", &["crates/shared"]),
    ]);
    assert_eq!(forward.len(), 1, "同根恰一条：{forward:?}");
    assert_eq!(
        forward[0].path, "crates/shared",
        "`path` 是归一根（去尾斜杠）"
    );
    assert_eq!(
        forward[0].fqns,
        vec!["App.Alpha".to_owned(), "App.Zeta".to_owned()],
        "`fqns` 字典序"
    );

    let reversed = conflicts(&[
        ("App.Alpha", &["crates/shared"]),
        ("App.Zeta", &["crates/shared/"]),
    ]);
    assert_eq!(forward, reversed, "输入序不影响结论");
}

/// 正向（口径二）：多 `path` 元素逐条入表——`Desktop.Shell` 五条形根分别与三个不同元素
/// 共根 ⇒ 恰 3 条冲突，每条 `fqns` 含该元素（不是「该元素只报一次」）。
#[test]
#[allow(non_snake_case)]
fn duplicate_root多path元素逐条入表() {
    let shell = [
        "crates/a/",
        "crates/b/",
        "crates/c/",
        "crates/d/",
        "crates/e/",
    ];
    let found = conflicts(&[
        ("Desktop.Shell", &shell[..]),
        ("Desktop.Alpha", &["crates/b"]),
        ("Desktop.Beta", &["crates/d/"]),
        ("Desktop.Gamma", &["crates/e"]),
    ]);
    assert_eq!(found.len(), 3, "三条根冲突：{found:?}");
    assert_eq!(
        found
            .iter()
            .map(|conflict| conflict.path.as_str())
            .collect::<Vec<&str>>(),
        vec!["crates/b", "crates/d", "crates/e"],
        "逐条按归一根字典序出线"
    );
    for conflict in &found {
        assert_eq!(conflict.fqns.len(), 2, "每条只承载真冲突的两方");
        assert!(
            conflict.fqns.iter().any(|fqn| fqn == "Desktop.Shell"),
            "五条形元素的每一条命中都入表：{conflict:?}"
        );
    }
}

/// 正向：三方共根 ⇒ 恰 1 条冲突承载全部 FQN（按根一条，不按对展开）。
#[test]
#[allow(non_snake_case)]
fn duplicate_root三方共根一条承载全部fqn() {
    let found = conflicts(&[
        ("App.One", &["crates/three/"]),
        ("App.Two", &["crates/three"]),
        ("App.Three", &["./crates/three/"]),
    ]);
    assert_eq!(found.len(), 1, "按根一条：{found:?}");
    assert_eq!(
        found[0].fqns,
        vec![
            "App.One".to_owned(),
            "App.Three".to_owned(),
            "App.Two".to_owned()
        ],
        "全部 FQN 字典序、零重复"
    );
}

/// 正向（输出序确定）：乱序输入的四处冲突按归一根字典序出线，两次调用逐值相等。
#[test]
#[allow(non_snake_case)]
fn duplicate_root输出序按归一根字典序() {
    let input = [
        ("App.M4", &["roots/d/"][..]),
        ("App.M1", &["roots/a"][..]),
        ("App.M3", &["roots/c"][..]),
        ("App.M2", &["roots/b"][..]),
        ("App.N4", &["roots/d"][..]),
        ("App.N1", &["roots/a/"][..]),
        ("App.N3", &["roots/c/"][..]),
        ("App.N2", &["roots/b/"][..]),
    ];
    let first = conflicts(&input);
    assert_eq!(
        first
            .iter()
            .map(|conflict| conflict.path.as_str())
            .collect::<Vec<&str>>(),
        vec!["roots/a", "roots/b", "roots/c", "roots/d"],
        "输出序由归一根字典序决定（不随输入序）"
    );
    assert_eq!(first, conflicts(&input), "两次调用逐值相等（报告字节确定）");
}

/// 边界（口径二）：同元素重复声明同一条 `path` ⇒ 零条——`BTreeSet` 按 FQN 去重，集合
/// 大小仍是 1（不是「同元素自己与自己冲突」）。
#[test]
#[allow(non_snake_case)]
fn duplicate_root同元素重复声明不报() {
    assert!(
        conflicts(&[(
            "App.Core.Archi",
            &[
                "crates/core/archi/",
                "crates/core/archi",
                "./crates/core/archi/"
            ],
        )])
        .is_empty(),
        "同元素三条同根声明仍是 1 个 declarer"
    );
}

/// 边界：空 `path`（`composite` / `domain` 容器）⇒ 零条，且不与其他容器构成冲突。
#[test]
#[allow(non_snake_case)]
fn duplicate_root空path零冲突() {
    let empty: &[&str] = &[];
    assert!(
        conflicts(&[("App.Core", empty), ("App.Frontend", empty)]).is_empty(),
        "两个空 `path` 容器不构成同根冲突"
    );
}

/// 边界（口径五）：三种写法 `./x/` / `x\` / `x` 归一后同根 ⇒ 恰 1 条、`path` 为 `x`。
#[test]
#[allow(non_snake_case)]
fn duplicate_root三写法归一后同根() {
    let found = conflicts(&[
        ("App.Dot", &["./x/"]),
        ("App.Backslash", &["x\\"]),
        ("App.Plain", &["x"]),
    ]);
    assert_eq!(found.len(), 1, "三写法同根恰一条：{found:?}");
    assert_eq!(found[0].path, "x", "出线的是归一根而非任一原文");
    assert_eq!(found[0].fqns.len(), 3, "三种写法各算一个 declarer");
}

/// 异常（口径一）：非法形态逐形态跳过（`checked_root` 为 `None`）⇒ 零条且不 panic，
/// 同一批里的合法对仍照报。
#[test]
#[allow(non_snake_case)]
fn duplicate_root非法形态逐形态跳过() {
    for illegal in ["/abs", "C:/x", "~/x", "a/../b", "a//b", ""] {
        let found = conflicts(&[
            ("App.Left", &[illegal]),
            ("App.Right", &[illegal]),
            ("App.Twin", &["crates/ok/"]),
            ("App.Twin2", &["crates/ok/"]),
        ]);
        assert_eq!(
            found.len(),
            1,
            "非法形态 {illegal:?} 零冲突，合法对仍报：{found:?}"
        );
        assert_eq!(found[0].path, "crates/ok");
    }
}

/// 边界（口径三）：前缀嵌套 `a/` 与 `a/b/` ⇒ 零条（只判全等，零前缀比较）；本仓实测
/// 形态的 60 对父子嵌套逐对零冲突。
#[test]
#[allow(non_snake_case)]
fn duplicate_root前缀嵌套不报() {
    assert!(
        conflicts(&[("App.Parent", &["a/"]), ("App.Child", &["a/b/"])]).is_empty(),
        "父子嵌套是合法形态，由最长前缀裁决归属"
    );
    for index in 0..60 {
        let parent = format!("crates/scope{index:02}/");
        let child = format!("crates/scope{index:02}/inner/");
        assert!(
            conflicts(&[
                ("App.Parent", &[parent.as_str()]),
                ("App.Child", &[child.as_str()]),
            ])
            .is_empty(),
            "第 {index} 对父子嵌套零冲突"
        );
    }
}
/// 边界（口径四）：同根但两侧声明**不同** `entry`（含 `None` 与 `Some` 混搭）⇒ 仍报——
/// 判据**不读** `entry`（入口归属坏了下游判不出模块）。
///
/// 行为断言是主证据；源码锚只放行两种可执行形态：①签名锚（入参项只有 FQN 与 `path`
/// 列表）；②形态化 body 锚（`entry` 的每个出现点必须是 `BTreeMap::entry` 归组的
/// `.entry(` 形态）+ ③载体字段锚（`RootConflict` 恰 `path` / `fqns`）。MUST NOT 用
/// `!body.contains("entry")` 这类宽子串否定——`roots.entry(root)` 是方法名而非元素字段读，
/// 宽锚会把它一并判红。
#[test]
#[allow(non_snake_case)]
fn duplicate_root同根不同entry仍报() {
    let crate_form = declared(
        "App.Core.Alpha",
        &["crates/shared/"],
        "crates/shared/src/lib.rs",
    );
    let module_form = declared("App.Core.Beta", &["crates/shared"], "crates/shared/mod.rs");
    let mut absent_entry = element("App.Core.Gamma", &["crates/shared/"]);
    absent_entry.entry = None;

    let elements = [crate_form, module_form, absent_entry];
    let found = duplicate_root(
        elements
            .iter()
            .map(|element| (element.fqn.as_str(), element.path.as_slice())),
    );
    assert_eq!(found.len(), 1, "不同 `entry` 不消解根冲突：{found:?}");
    assert_eq!(found[0].fqns.len(), 3, "三条声明同根的 `path` 全部入表");

    let source = include_str!("paths.rs");
    let body = function_body(source, "pub(crate) fn duplicate_root");
    assert!(
        body.contains("IntoIterator<Item = (&'a str, &'a [String])>"),
        "签名锚：入参项只有 FQN 与 `path` 列表，无 `entry` 分量"
    );
    let mut occurrences = 0usize;
    let mut cursor = 0usize;
    while let Some(offset) = body[cursor..].find("entry") {
        let at = cursor + offset;
        let before = body[..at].trim_end();
        let after = body[at + "entry".len()..].trim_start();
        assert!(
            before.ends_with('.') && after.starts_with('('),
            "`entry` 只以 `BTreeMap::entry` 归组形态（`.entry(`）出现于判据体；\
             出现 `element.entry` / `.entry.` / `entry:` 字段读形态即红（偏移 {at}）"
        );
        occurrences += 1;
        cursor = at + "entry".len();
    }
    assert!(
        occurrences >= 1 && body.contains(".entry("),
        "归组形态 `.entry(` 在案（锚非空转）"
    );

    let carrier = function_body(source, "pub(crate) struct RootConflict");
    for field in ["pub path: ", "pub fqns: "] {
        assert!(carrier.contains(field), "载体字段在案：{field}");
    }
    assert!(
        !carrier.contains("entry"),
        "载体字段恰 `path` / `fqns`（零 `entry`）"
    );
}

/// 边界（口径六）：目录型根与同主干文件型根（`a/b` 与 `a/b.rs`）⇒ 零条——归一去尾 `/`
/// 但**不去扩展名**，两条根不相等（那属归属面的 `Ambiguous`，不在根唯一面）。
#[test]
#[allow(non_snake_case)]
fn duplicate_root目录型与文件型主干不报() {
    assert!(
        conflicts(&[("App.Dir", &["a/b/"]), ("App.File", &["a/b.rs"])]).is_empty(),
        "主干重合不改写根身份"
    );
    assert!(
        conflicts(&[("App.DirTs", &["a/b"]), ("App.FileTs", &["a/b.ts"])]).is_empty(),
        "前端单文件根同理"
    );
}

/// 边界：空迭代器 / 单元素 / 单元素单 `path` ⇒ 返回空 `Vec`（零 panic）。
#[test]
#[allow(non_snake_case)]
fn duplicate_root空与单元素零冲突() {
    assert!(
        duplicate_root(std::iter::empty::<(&str, &[String])>()).is_empty(),
        "空迭代器零冲突"
    );
    let no_elements: &[(&str, &[&str])] = &[];
    assert!(conflicts(no_elements).is_empty(), "空元素表零冲突");
    let solo = element("App.Solo", &["crates/solo/"]);
    assert!(
        duplicate_root(std::iter::once((solo.fqn.as_str(), solo.path.as_slice()))).is_empty(),
        "单元素零冲突"
    );
    assert!(
        conflicts(&[("App.Solo2", &["crates/solo2/"])]).is_empty(),
        "单元素单 `path` 零冲突"
    );
}

/// 边界（超长 / 特殊字符）：>1000 字符与 `\n` / NUL / emoji 的根归一后可比较、可配对成
/// 冲突，不 panic。
#[test]
#[allow(non_snake_case)]
fn duplicate_root超长与特殊字符可配对() {
    let long = format!("crates/{}", "a".repeat(1200));
    let elements: Vec<(&str, Vec<String>)> = vec![
        ("App.Long", vec![long.clone()]),
        ("App.LongTwin", vec![format!("{long}/")]),
        ("App.Newline", vec!["crates/a\nb".to_owned()]),
        ("App.NewlineTwin", vec!["crates/a\nb/".to_owned()]),
        ("App.Nul", vec!["crates/a\0b".to_owned()]),
        ("App.NulTwin", vec!["./crates/a\0b".to_owned()]),
        ("App.Emoji", vec!["crates/🎯".to_owned()]),
        ("App.EmojiTwin", vec!["crates\\🎯\\".to_owned()]),
    ];
    let found = duplicate_root(elements.iter().map(|(fqn, paths)| (*fqn, paths.as_slice())));
    assert_eq!(found.len(), 4, "四组特殊形态各配成一条：{found:?}");
    assert!(
        found
            .iter()
            .all(|conflict| conflict.fqns.len() == 2 && !conflict.path.is_empty()),
        "每条两组 FQN、`path` 非空"
    );
    assert!(
        found
            .iter()
            .any(|conflict| conflict.path.chars().count() > 1000),
        "超长根仍是可比较形态"
    );
    assert!(
        found.iter().any(|conflict| conflict.path.contains('\n')),
        "含换行的根原样参与比较"
    );
    assert!(
        found.iter().any(|conflict| conflict.path.contains('\0')),
        "含 NUL 的根原样参与比较"
    );
    assert!(
        found.iter().any(|conflict| conflict.path.contains('🎯')),
        "含 emoji 的根原样参与比较"
    );
}

/// 正向（字段面）：`path` 是归一后形态、`fqns` 已去重且字典序；派生面恰
/// `Debug / Clone / PartialEq / Eq`——零 `Serialize` / 零 `specta::Type` / 零线面。
#[test]
#[allow(non_snake_case)]
fn RootConflict字段面与零线面() {
    let found = conflicts(&[("App.B", &["./x/"]), ("App.A", &["x\\"])]);
    let conflict = &found[0];
    assert_eq!(conflict.path, "x", "`path` 是归一根");
    assert_eq!(
        conflict.fqns,
        vec!["App.A".to_owned(), "App.B".to_owned()],
        "`fqns` 去重且字典序"
    );

    let source = include_str!("paths.rs");
    assert!(
        source.contains("#[derive(Debug, Clone, PartialEq, Eq)]\npub(crate) struct RootConflict"),
        "`RootConflict` 的派生面恰 `Debug / Clone / PartialEq / Eq`"
    );
    let body = function_body(source, "pub(crate) struct RootConflict");
    for forbidden in ["Serialize", "Deserialize", "specta", "serde_json"] {
        assert!(
            !body.contains(forbidden),
            "进程内载体零线面（{forbidden} 零命中）"
        );
    }
}

/// 异常（反向不变式）：混合输入（非法形态 / 空 `path` / 同元素重复 / 前缀嵌套 / 真冲突）
/// 下出线的每一条 MUST 满足 `fqns.len() >= 2` 且无重复、`path` 与 `checked_root` 逐字
/// 相等且非空——任一条带空串 / 尾 `/` / 未归一形态即红。
#[test]
#[allow(non_snake_case)]
fn duplicate_root混合输入的反向不变式() {
    let empty: &[&str] = &[];
    let found = conflicts(&[
        ("App.Illegal", &["/abs"][..]),
        ("App.IllegalTwin", &["/abs"][..]),
        ("App.Empty", empty),
        ("App.Dup", &["crates/dup/", "crates/dup"][..]),
        ("App.Parent", &["crates/parent/"][..]),
        ("App.Child", &["crates/parent/child/"][..]),
        ("App.RealA", &["./crates/real/"][..]),
        ("App.RealB", &["crates\\real"][..]),
    ]);
    assert_eq!(found.len(), 1, "混合输入只出真冲突：{found:?}");

    for conflict in &found {
        assert!(conflict.fqns.len() >= 2, "每条冲突至少两方：{conflict:?}");
        let mut sorted = conflict.fqns.clone();
        sorted.sort();
        let mut deduped = sorted.clone();
        deduped.dedup();
        assert_eq!(deduped, sorted, "`fqns` 无重复");
        assert_eq!(conflict.fqns, deduped, "`fqns` 已字典序");
        assert!(!conflict.path.is_empty(), "`path` 非空");
        assert!(
            !conflict.path.ends_with('/') && !conflict.path.contains('\\'),
            "`path` 是归一后形态：{:?}",
            conflict.path
        );
        assert_eq!(
            checked_root(&conflict.path),
            Some(conflict.path.clone()),
            "`path` 与 `checked_root` 的归一结果逐字相等（幂等且合法）"
        );
    }
}

/// 边界（归一调用链单点，反向锚）：`normalize_root` 定义与反斜杠 / 尾斜杠处理各恰一处；
/// `duplicate_root` 体内零第二份 trim / 零前缀比较；归属面 `scan/owner.rs` 零消费本判据
/// （它是另一条归一链，本变更零改动）。
#[test]
#[allow(non_snake_case)]
fn duplicate_root归一单点与零第二份trim() {
    let source = include_str!("paths.rs");
    assert_eq!(
        source.matches("fn normalize_root(").count(),
        1,
        "`normalize_root` 恰一处定义"
    );
    assert_eq!(
        source.matches("replace('\\\\', \"/\")").count(),
        1,
        "反斜杠归一只在 `normalize_root` 内一处"
    );
    assert_eq!(
        source.matches("trim_end_matches('/')").count(),
        1,
        "尾斜杠处理只一处"
    );

    let body = function_body(source, "pub(crate) fn duplicate_root");
    for forbidden in [
        "replace(",
        "trim_end_matches",
        "strip_prefix",
        "starts_with",
    ] {
        assert!(
            !body.contains(forbidden),
            "判据体内零第二份归一 / 零前缀比较（{forbidden} 零命中）"
        );
    }
    assert!(
        body.contains("checked_root("),
        "归一与形态闸只经 `checked_root`"
    );

    let owner = include_str!("../scan/owner.rs");
    for forbidden in ["duplicate_root", "normalize_root", "RootConflict"] {
        assert!(
            !owner.contains(forbidden),
            "归属面零消费根唯一判据（{forbidden} 零命中，`scan/owner.rs` 零改动）"
        );
    }
}

/// 边界（可见性）：`duplicate_root` / `RootConflict` 恰为 `pub(crate)`——`lib.rs` 再导出面、
/// `lib.i.rs` 生成面与两份契约面 `.schema.json` 全零命中（crate 外零命中）。
#[test]
#[allow(non_snake_case)]
fn duplicate_root可见性crate外零命中() {
    let source = include_str!("paths.rs");
    assert_eq!(
        source.matches("pub(crate) fn duplicate_root").count(),
        1,
        "`duplicate_root` 为 `pub(crate)`（恰一处定义）"
    );
    assert_eq!(
        source.matches("pub(crate) struct RootConflict").count(),
        1,
        "`RootConflict` 为 `pub(crate)`（恰一处定义）"
    );
    assert_eq!(
        source.matches("pub fn duplicate_root").count(),
        0,
        "`duplicate_root` MUST NOT 为 `pub`"
    );

    for (label, text) in [
        ("lib.rs", include_str!("../lib.rs")),
        ("lib.i.rs", include_str!("../lib.i.rs")),
    ] {
        for forbidden in ["duplicate_root", "RootConflict"] {
            assert!(
                !text.contains(forbidden),
                "{label} 零 {forbidden}（不进再导出面 / 生成面）"
            );
        }
    }

    let repo = repo_root();
    for fqn in ["Backend.Core.Archi", "Backend.Infra.ArchiRuntime"] {
        let path = schema_path(&repo, fqn).expect("测试 FQN 恒为合法形态");
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("读接口定义失败：{}（{error}）", path.display()));
        for forbidden in ["duplicate_root", "RootConflict"] {
            assert!(
                !text.contains(forbidden),
                "{}：契约面零 {forbidden}（不进模型接口）",
                path.display()
            );
        }
    }
}

/// 正向（两消费面同源）：写法 A 由元素表 DTO（`ArchiElement.fqn` / `.path`）投影、写法 B
/// 由写模型（`Element.fqn` / `.path`，真实 `TomlParser` 解析）投影 ⇒ 同一模型下两次调用
/// 结果逐值相等。
#[test]
#[allow(non_snake_case)]
fn duplicate_root两消费面同源() {
    let dto_elements = [
        element("App.Core.Alpha", &["./crates/shared/"]),
        element("App.Core.Beta", &["crates\\shared"]),
        element("App.Core.Gamma", &["crates/solo/"]),
    ];
    let from_dto = duplicate_root(
        dto_elements
            .iter()
            .map(|element| (element.fqn.as_str(), element.path.as_slice())),
    );

    let source = concat!(
        "[element.\"App.Core.Alpha\"]\nkind = \"module\"\npath = [\"./crates/shared/\"]\n\n",
        "[element.\"App.Core.Beta\"]\nkind = \"module\"\npath = [\"crates\\\\shared\"]\n\n",
        "[element.\"App.Core.Gamma\"]\nkind = \"module\"\npath = [\"crates/solo/\"]\n",
    );
    let outcome = TomlParser::parse(source);
    assert!(
        outcome.diagnostics.is_empty(),
        "合成模型应零结构诊断：{:?}",
        outcome.diagnostics
    );
    let from_model = duplicate_root(
        outcome
            .model
            .elements
            .iter()
            .map(|element| (element.fqn.as_str(), element.path.as_slice())),
    );

    assert_eq!(from_dto, from_model, "两投影同源（同一判据、零第二套模型）");
    assert_eq!(from_dto.len(), 1, "同一模型下恰一处冲突：{from_dto:?}");
    assert_eq!(from_dto[0].path, "crates/shared", "归一根");
}

/// 正向（契约面回归锚）：合法点分段形态逐值 `true`（本变更零改动）。
#[test]
#[allow(non_snake_case)]
fn is_fqn合法形态逐值放行() {
    for valid in ["App", "App.Auth", "Backend.Core.Archi"] {
        assert!(is_fqn(valid), "合法 FQN：{valid}");
    }
}

/// 异常（契约面回归锚）：四条判据逐条打假且零 panic——非空 / 路径分隔符 / 盘符前缀 /
/// 空段；判据之外的字形不参与判定（空格、emoji 仍 `true`）；>1000 字符的合法形态仍 `true`。
#[test]
#[allow(non_snake_case)]
fn is_fqn四条判据逐条打假() {
    for (reason, invalid) in [
        ("非空", ""),
        ("路径分隔符", "App/Auth"),
        ("反斜杠分隔符", "App\\Auth"),
        ("盘符前缀", "C:App"),
        ("空段", "App..Auth"),
        ("尾点空段", "App."),
    ] {
        assert!(!is_fqn(invalid), "{reason} ⇒ 拒：{invalid:?}");
    }
    for shaped in ["App.A uth", "App.A😀"] {
        assert!(
            is_fqn(shaped),
            "判据之外的字形不参与判定（只判分隔符 / 盘符 / 空段）：{shaped:?}"
        );
    }
    let long = format!("App.{}", "a".repeat(1200));
    assert!(is_fqn(&long), "超长但形态合法的 FQN 仍放行");
}

/// 异常（判据串门即红）：`is_identifier` 是契约文本的名字判据、`is_repo_relative` 是路径
/// 形态判据——`paths.rs` 零 `is_identifier(` 调用、`contract.rs` 零 `is_repo_relative`
/// 调用，`duplicate_root` 的形态闸只经 `is_repo_relative`（收在 `checked_root` 一处）。
#[test]
#[allow(non_snake_case)]
fn is_identifier与路径判据各守一侧() {
    let paths = include_str!("paths.rs");
    assert_eq!(
        paths.matches("is_identifier(").count(),
        0,
        "`paths.rs` 零 `is_identifier(` 调用（doc 述及不算调用）"
    );
    let contract = include_str!("contract.rs");
    assert_eq!(
        contract.matches("fn is_identifier(").count(),
        1,
        "`is_identifier` 在 `api/contract.rs` 恰一处定义"
    );
    assert_eq!(
        contract.matches("is_repo_relative").count(),
        0,
        "`contract.rs` 全文零 `is_repo_relative`（两个判据各守一侧）"
    );

    let checked = function_body(paths, "pub(crate) fn checked_root");
    assert!(
        checked.contains("is_repo_relative("),
        "路径形态闸只经 `is_repo_relative`"
    );
    let brief = function_body(paths, "pub(crate) fn duplicate_root");
    assert!(
        !brief.contains("is_repo_relative(") && !brief.contains("is_identifier("),
        "判据体内零形态判据直调（形态闸收在 `checked_root` 一处）"
    );
}

// ---------------------------------------------------------------------------
// 范围原语（I4 / I5 / I6 同源）：`range_covers` / `ranges_overlap` /
// `ranges_strictly_held` / `within_path`
// ---------------------------------------------------------------------------

/// 正向（I4 覆盖判据）：目录型 `a` covers 自身与后代但**不** covers `ab`；文件型只 covers
/// 自身（扩展名白名单是型态判据，MUST NOT 去扩展名）。
#[test]
fn 范围覆盖目录型与文件型两分支() {
    for (outer, inner, expected) in [
        ("a", "a", true),
        ("a", "a/b", true),
        ("a", "a/b/c.rs", true),
        ("a", "ab", false),
        ("a/lib.rs", "a/lib.rs", true),
        ("a/lib.rs", "a/token.rs", false),
        ("a/lib.rs", "a/lib.rs/x", false),
        ("", "a", false),
        ("a", "", false),
    ] {
        assert_eq!(
            range_covers(outer, inner),
            expected,
            "range_covers({outer:?}, {inner:?}) 应为 {expected}"
        );
    }
}

/// 边界：两写法归一后同根（`./a/` 与 `a\`）互相 cover；尾 `/` 与不带尾 `/` 等价。
#[test]
fn 范围覆盖归一写法等价() {
    for (left, right) in [("./a/", "a\\"), ("a/", "a"), ("./a/", "./a")] {
        assert!(
            range_covers(left, right) && range_covers(right, left),
            "{left:?} 与 {right:?} 归一后同根，应互 cover"
        );
    }
}

/// 正向（I5 判据）：任一对任一向包含即交叉（含相等）；多条目任一对相交即 `true`；空表
/// 参与恒 `false`。
#[test]
fn 范围交叉任一对包含即成立() {
    let owned = |values: &[&str]| -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    };
    assert!(ranges_overlap(&owned(&["a"]), &owned(&["a/b"])));
    assert!(ranges_overlap(&owned(&["a/b"]), &owned(&["a"])));
    assert!(ranges_overlap(&owned(&["a"]), &owned(&["a"])));
    assert!(!ranges_overlap(&owned(&["a"]), &owned(&["b"])));
    assert!(ranges_overlap(&owned(&["a", "b"]), &owned(&["c", "b/x"])));
    assert!(!ranges_overlap(&owned(&[]), &owned(&["a"])));
    assert!(!ranges_overlap(&owned(&["a"]), &owned(&[])));
    assert!(!ranges_overlap(&owned(&[]), &owned(&[])));
}

/// 正向（I6 判据）：`inner` 每条都被 `outer` 某条**严格**包含（相等不算——父子范围相等
/// 是「挖洞」）；一条脱出即 `false`；空 `inner` 恒 `true`。
#[test]
fn 范围严格持有相等不算() {
    let owned = |values: &[&str]| -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    };
    assert!(ranges_strictly_held(&owned(&["a"]), &owned(&["a/b"])));
    assert!(!ranges_strictly_held(&owned(&["a"]), &owned(&["a"])));
    assert!(ranges_strictly_held(
        &owned(&["a", "b"]),
        &owned(&["a/x", "b/y"])
    ));
    assert!(!ranges_strictly_held(
        &owned(&["a"]),
        &owned(&["a/x", "c/y"])
    ));
    assert!(ranges_strictly_held(&owned(&["a"]), &owned(&[])));
    assert!(!ranges_strictly_held(&owned(&[]), &owned(&["a/x"])));
}

/// 正向（落位判据 `within_path`）：目录型根下命中、等于根命中、兄弟目录不命中；文件型根
/// 只判全等；`path` 条目形态非法时该条不成立。
#[test]
fn 落位判据按范围内任一条() {
    let owned = |values: &[&str]| -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    };
    for (paths, entry, expected) in [
        (vec!["a/"], "a", true),
        (vec!["a/"], "a/b.rs", true),
        (vec!["a/"], "b/x.rs", false),
        (vec!["a/lib.rs"], "a/lib.rs", true),
        (vec!["a/lib.rs"], "a/token.rs", false),
        (vec!["a/", "b/"], "b/x.rs", true),
        (vec!["/abs/"], "/abs/x.rs", false),
        (vec![], "a/x.rs", false),
    ] {
        assert_eq!(
            within_path(&owned(&paths), entry),
            expected,
            "within_path({paths:?}, {entry:?}) 应为 {expected}"
        );
    }
    assert!(!within_path(&owned(&["a/"]), ""), "空入口恒不落位");
}

// ---------------------------------------------------------------------------
// `main_root`：`path.first()` 的唯一字面访问器
// ---------------------------------------------------------------------------

/// 正向 / 边界：`["a/", "b/"]` ⇒ `Some("a")`；单条 ⇒ 该条（归一后）；空表 / 首条形态
/// 非法 ⇒ `None`。
#[test]
fn main_root取首条且形态非法为none() {
    let owned = |values: &[&str]| -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    };
    assert_eq!(main_root(&owned(&["a/", "b/"])), Some("a".to_owned()));
    assert_eq!(
        main_root(&owned(&["./crates/core/archi"])),
        Some("crates/core/archi".to_owned())
    );
    assert_eq!(main_root(&owned(&[])), None);
    for invalid in ["/abs", "../x", "C:/x", "~/x", ""] {
        assert_eq!(main_root(&owned(&[invalid])), None, "{invalid:?} 形态非法");
    }
}

/// 异常（源码锚）：`path.first()` 字面点在 `paths.rs` 恰一处（`main_root` 体内），取根
/// 的三个消费面（`module_name` / `form_of` / 落点派生）零 `path.first()`。
#[test]
fn 首条字面访问器恰一处() {
    let source = include_str!("paths.rs");
    assert_eq!(
        source.matches("paths.first()").count(),
        1,
        "`path.first()` 的字面点唯一"
    );
    let main_body = function_body(source, "pub(crate) fn main_root(");
    assert!(
        main_body.contains("paths.first()"),
        "唯一字面点在 `main_root` 体内"
    );
    for retired in ["pub fn entry_candidates", "pub(super) fn entry_candidates"] {
        assert_eq!(source.matches(retired).count(), 0, "{retired} 已删除");
    }
}

// ---------------------------------------------------------------------------
// `duplicate_entry`：跨元素入口唯一判据（I8）
// ---------------------------------------------------------------------------

/// 正向：两元素同归一入口 ⇒ 恰 1 条 `EntryConflict { entry, fqns }`（`fqns` 字典序去重）；
/// 三方同入口 ⇒ 1 条承载全部 FQN。
#[test]
fn 入口冲突按值一条且fqns字典序() {
    let conflicts = duplicate_entry([
        ("App.Zeta", Some("./shared/src/lib.rs")),
        ("App.Alpha", Some("shared/src/lib.rs")),
    ]);
    assert_eq!(conflicts.len(), 1, "同值入口一条：{conflicts:?}");
    assert_eq!(conflicts[0].entry, "shared/src/lib.rs", "载荷为归一后入口");
    assert_eq!(
        conflicts[0].fqns,
        vec!["App.Alpha".to_owned(), "App.Zeta".to_owned()],
        "FQN 字典序去重（不随书写序）"
    );

    let triple = duplicate_entry([
        ("App.C", Some("shared/src/lib.rs")),
        ("App.A", Some("shared/src/lib.rs")),
        ("App.B", Some("shared/src/lib.rs")),
    ]);
    assert_eq!(triple.len(), 1, "三方按值一条（不按对展开）");
    assert_eq!(triple[0].fqns.len(), 3, "一条承载全部 FQN");
}

/// 边界：静默形态逐条不报——两侧皆 `None`、两侧皆 `"none"`、`None` vs `"none"`、一侧
/// 形态非法（`"a"` / `"../x.rs"`）；空迭代器 / 单元素 ⇒ 空 `Vec`。
#[test]
fn 入口冲突静默形态逐条不报() {
    assert!(duplicate_entry([("App.A", None), ("App.B", None)]).is_empty());
    assert!(duplicate_entry([("App.A", Some("none")), ("App.B", Some("none"))]).is_empty());
    assert!(duplicate_entry([("App.A", None), ("App.B", Some("none"))]).is_empty());
    assert!(duplicate_entry([("App.A", Some("a")), ("App.B", Some("a"))]).is_empty());
    assert!(duplicate_entry([("App.A", Some("../x.rs")), ("App.B", Some("../x.rs"))]).is_empty());
    let empty: Vec<(&str, Option<&str>)> = Vec::new();
    assert!(duplicate_entry(empty).is_empty(), "零元素零冲突");
    assert!(
        duplicate_entry([("App.A", Some("x/src/lib.rs"))]).is_empty(),
        "单元素零冲突"
    );
}

/// 边界：多条目输出按入口值字典序；同元素重复声明同值只记一次（集合去重）。
#[test]
fn 入口冲突输出序与去重() {
    let conflicts = duplicate_entry([
        ("App.A", Some("zzz/src/lib.rs")),
        ("App.B", Some("zzz/src/lib.rs")),
        ("App.C", Some("aaa/src/lib.rs")),
        ("App.D", Some("aaa/src/lib.rs")),
    ]);
    assert_eq!(conflicts.len(), 2);
    assert_eq!(conflicts[0].entry, "aaa/src/lib.rs", "按入口值字典序");
    assert_eq!(conflicts[1].entry, "zzz/src/lib.rs");
}

// ---------------------------------------------------------------------------
// `generated_rel` / `is_generated_file_name`：落点与命名判据的两个单点
// ---------------------------------------------------------------------------

/// 正向：`<入口目录>/<入口主干>.i.<ext>` 三形态（crate / 子目录模块 / 单段）。
#[test]
fn 生成物落点三形态() {
    for (entry, kind, expected) in [
        (
            "crates/x/src/lib.rs",
            GeneratedKind::Rust,
            "crates/x/src/lib.i.rs",
        ),
        ("a/index.ts", GeneratedKind::TypeScript, "a/index.i.ts"),
        ("main.rs", GeneratedKind::Rust, "main.i.rs"),
        ("lib", GeneratedKind::Rust, "lib.i.rs"),
    ] {
        assert_eq!(
            generated_rel(entry, kind),
            Some(expected.to_owned()),
            "{entry} 的落点应为 {expected}"
        );
    }
}

/// 异常：非法入口形态 ⇒ `None`（`checked_root` 把关，与 `generated_path` 同源）；无点段
/// 入口仍可派生（形态闸在解析期，`generated_rel` 零形态拒绝）。
#[test]
fn 生成物落点非法入口为none() {
    for entry in ["", "../x.rs", "C:/x.rs", "~/.x.rs", "/abs/x.rs"] {
        assert_eq!(
            generated_rel(entry, GeneratedKind::Rust),
            None,
            "{entry:?} 形态非法 ⇒ 无落点"
        );
    }
    assert_eq!(
        generated_rel("a/noext", GeneratedKind::Rust),
        Some("a/noext.i.rs".to_owned()),
        "无点段入口照常派生（MUST NOT 丢文件名）"
    );
}

/// 正向（委托等价）：`generated_path(root, entry, kind) == Some(root.join(generated_rel))`；
/// `root` 带尾分隔符不产生双分隔符。
#[test]
fn 生成物绝对路径委托等价() {
    let root = Path::new("/ws/archi-root");
    for (entry, kind) in [
        ("crates/x/src/lib.rs", GeneratedKind::Rust),
        ("a/index.ts", GeneratedKind::TypeScript),
    ] {
        assert_eq!(
            generated_path(root, entry, kind),
            Some(root.join(generated_rel(entry, kind).expect("落点可用"))),
            "绝对路径 = root 拼接相对落点"
        );
    }
    let trailing = generated_path(Path::new("/ws/archi-root/"), "main.rs", GeneratedKind::Rust)
        .expect("落点可用");
    assert!(
        !trailing.to_string_lossy().contains("//"),
        "尾分隔符不产生双分隔符：{trailing:?}"
    );
}

/// 正向：五扩展名各一 ⇒ `true`；对照组 `a.b.i.rs` 亦 `true`（前置点段归主干）。
#[test]
fn 生成物命名判据五扩展名放行() {
    for name in [
        "a.i.rs", "a.i.ts", "a.i.tsx", "a.i.js", "a.i.jsx", "a.b.i.rs",
    ] {
        assert!(is_generated_file_name(name), "{name} 应判为生成物");
    }
}

/// 异常：非生成物形态逐条 `false`——普通源文件 / 无扩展名段 / 空主干 / 非 `i` 标记段 /
/// 白名单外扩展名 / 空串。
#[test]
fn 生成物命名判据逐条打假() {
    for name in [
        "a.rs", "a.ts", "a.i", ".i.rs", "ai.rs", "a.i.b.rs", "a.i.txt", "a.i.md", "",
    ] {
        assert!(!is_generated_file_name(name), "{name:?} 不是生成物");
    }
}

// ---------------------------------------------------------------------------
// `EntryProblem`：恰两值（形态 / 存在），落位与重复不在检查期
// ---------------------------------------------------------------------------

/// 边界（形状锚）：`Malformed { entry }` / `NotOnDisk { entry }` 两值各带载荷；`OutsidePath` /
/// `Duplicated` 两值在 `paths.rs` 零命中（I4 / I8 已搬装载期，出现即编译期红）。
#[test]
fn 入口不可用理由恰两值() {
    let malformed = EntryProblem::Malformed {
        entry: "a".to_owned(),
    };
    let not_on_disk = EntryProblem::NotOnDisk {
        entry: "a".to_owned(),
    };
    assert_ne!(malformed, not_on_disk, "两理由可辨");
    assert_eq!(
        malformed,
        EntryProblem::Malformed {
            entry: "a".to_owned(),
        },
        "载荷参与相等判定"
    );
    let source = include_str!("paths.rs");
    for retired in ["OutsidePath", "Duplicated"] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "`EntryProblem::{retired}` 已搬装载期：paths.rs 零命中"
        );
    }
}

// ---------------------------------------------------------------------------
// 索引面退役（AC-7 / D-9）：`index_path` / `INDEX_FILE_NAME` 零定义、零调用
// ---------------------------------------------------------------------------

/// 异常（AC-7 / D-9）：旧索引落点派生整面删除——`index_path` / `INDEX_FILE_NAME` 在
/// `paths.rs` 内零命中（定义 / 调用 / 注释三处），全 crate 产品 `.rs` 零调用形；
/// `graph/INDEX.toml` 字面量同样零命中（生成物枚举只剩命名判据
/// `is_generated_file_name`，孤儿扫描零索引根）。
#[test]
fn 索引落点两符号零命中() {
    let source = include_str!("paths.rs");
    for retired in ["index_path", "INDEX_FILE_NAME", "INDEX.toml"] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "索引落点符号 `{retired}` 在 `paths.rs` 内零命中（含注释）"
        );
    }

    // 产品 `.rs` 的调用形零命中（扫描排除 `*_test.rs`：测试文件的退役名清单不是调用）
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut src_tauri = manifest.clone();
    for _ in 0..3 {
        src_tauri.pop();
    }
    let mut hits: Vec<(String, String)> = Vec::new();
    scan_product_rs(&src_tauri.join("crates"), &mut hits);
    scan_product_rs(&src_tauri.join("src"), &mut hits);
    let calls: Vec<&(String, String)> = hits
        .iter()
        .filter(|(_, line)| {
            let code = line.trim_start();
            !code.starts_with("//")
                && (code.contains("index_path(") || code.contains("INDEX_FILE_NAME"))
        })
        .collect();
    assert!(
        calls.is_empty(),
        "全 crate 产品 `.rs` 零索引落点符号：{calls:?}"
    );
}

// ---------------------------------------------------------------------------
// 本变更（AC-1 回归锚）：`is_fqn` 判据与落盘路径派生前置零改动
// ---------------------------------------------------------------------------

/// 回归（契约 op）：`is_fqn` 的接口面描述所述行为复跑——非空、不含路径分隔符与盘符
/// 前缀、无空段；`"App.Core.Archi"` 真，`""` / `".App"` / `"App..X"` / `"a/b"` /
/// `"C:App"` 假；FQN 仍是契约资产落点派生的唯一前置（`contract_path` / `schema_path`
/// 与 `schema_rel` 三处 `!is_fqn(` 判据各一次）。
#[test]
fn is_fqn判据与落盘派生前置回归() {
    assert!(is_fqn("App.Core.Archi"), "合法多段 FQN");
    assert!(is_fqn("App"), "合法单段 FQN");
    for invalid in ["", ".App", "App..X", "App.", "a/b", "C:App", "a\\b"] {
        assert!(!is_fqn(invalid), "非法 FQN：{invalid:?}");
    }

    let source = include_str!("paths.rs");
    assert_eq!(
        source.matches("!is_fqn(").count(),
        3,
        "`contract_path` / `schema_path` / `schema_rel` 的形态校验各经 `is_fqn` 一次"
    );
    assert!(
        source.contains("pub fn leaf_name(") && source.contains("pub fn dir_segments("),
        "FQN 兼作契约资产文件名（叶段）与分层目录段（唯一派生面）"
    );
}

/// 新增（AC-5 / AC-7）：`throw` 不是 Rust 关键字——`is_rust_keyword("throw") == false`；
/// `field_ident("throw") == "throw"`（无需 `r#` 转义）；词表恰 51 项且与 `throw` 无交集。
#[test]
fn is_rust_keyword不含throw() {
    assert!(
        !is_rust_keyword("throw"),
        "`throw` 不是 Rust 关键字（它是 `x-function` 的字段名，进字段位无需转义）"
    );
    assert_eq!(
        super::naming::field_ident("throw"),
        "throw",
        "`field_ident(\"throw\")` 原样出（不加 `r#`）"
    );

    // 词表恰 51 项（本变更零增删）且不含 `throw`
    let source = include_str!("paths.rs");
    let table = source
        .split_once("const RUST_KEYWORDS: [&str; 51] = [")
        .expect("`RUST_KEYWORDS` 为 51 项表")
        .1
        .split_once("];")
        .expect("词表收口")
        .0;
    assert!(
        !table.contains("\"throw\""),
        "`throw` 与既有 RUST 关键字无交集：{table}"
    );
    assert_eq!(
        source.matches("const RUST_KEYWORDS: [&str; 51]").count(),
        1,
        "词表项数仍 51（`throw` 不入表）"
    );
}
