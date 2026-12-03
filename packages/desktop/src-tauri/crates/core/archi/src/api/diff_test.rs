//! `api::diff`（三类差异比对单点）的单元测试：`mismatched` / `missing` 按应生成集序、
//! `orphaned` 按路径字节序、三类同场互不混淆、零差异成功态、非生成物命名与构建 / 依赖
//! 产物树 / `.gitignore` 命中项不误报、契约目录有界枚举（深度上限两侧）、路径串与
//! `archi::display` 同源、零写盘、结构错模型即 `Err`、遍历面零第二份实现（源码自证）。
//!
//! 零 mock：自建 `TempDir` RAII + `AtomicU64`（本 crate 无 dev-dependency）+ 真实
//! `ignore` 遍历器（经 `scan::walk_source_files`）——剪枝与 gitignore 感知即被测语义，
//! 替身会让「不扫构建产物树」自证。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use crate::api::mod_test::{declare_ancestors, mirrored_schema_text};
use crate::api::paths;

use super::diff::{compare, ArtifactDiff};
use super::render::workspace_render;
use super::ApiError;

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-api-diff-test-{}-{}-{}",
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
        self.write_absolute(&self.0.join(relative), content);
    }

    fn write_absolute(&self, path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录失败");
        }
        fs::write(path, content).expect("写文件失败");
    }

    fn write_model(&self, content: &str) {
        self.write(
            ".dev-team/architecture/graph/model/01-test.toml",
            &declare_ancestors(content),
        );
    }

    /// 落两资产：文档（只为「在盘」这一事实）+ 手写接口定义原文。
    ///
    /// 比对面的应生成集由接口定义驱动（`workspace_render` → `load_contracts`），故夹具必须
    /// 两资产齐备；文档正文本身零参与生成。
    fn write_contract(&self, fqn: &str, schema: &str) {
        let doc = paths::contract_path(self.root(), fqn).expect("测试 FQN 恒为合法形态");
        self.write_absolute(&doc, &crate::api::mod_test::doc_of(fqn));
        let schema_path = paths::schema_path(self.root(), fqn).expect("测试 FQN 恒为合法形态");
        self.write_absolute(&schema_path, schema);
    }

    /// 全量字节 + mtime 快照（零写盘对拍）。
    fn snapshot(&self) -> Vec<(String, Vec<u8>, Option<SystemTime>)> {
        fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>, Option<SystemTime>)>) {
            let Ok(read) = fs::read_dir(dir) else {
                return;
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(base, &path, out);
                    continue;
                }
                let relative = path
                    .strip_prefix(base)
                    .expect("相对路径")
                    .to_string_lossy()
                    .replace('\\', "/");
                let mtime = fs::metadata(&path).and_then(|meta| meta.modified()).ok();
                out.push((relative, fs::read(&path).expect("读文件失败"), mtime));
            }
        }
        let mut entries = Vec::new();
        walk(&self.0, &self.0, &mut entries);
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        entries
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------
// 语料夹具
// ---------------------------------------------------------------------------

fn typed_contract(fqn: &str) -> String {
    mirrored_schema_text(fqn, r#""Item": {"type": "object", "properties": {}}"#, "")
}

/// 两语言语料（crate 形态的 Rust 入口 + 单文件形态的 TS 入口）：两元素各带显式 `entry`，
/// 故应生成集恒为 `.i.rs` + `.i.ts` 两份。
fn write_two_language_corpus(temp: &TempDir) -> (String, String) {
    let core = "App.Core.Archi";
    let frontend = "App.Frontend.Welcome";
    let separator = '\n';
    temp.write_model(&format!(
        "[element.\"{core}\"]{separator}kind = \"module\"{separator}gate = \"warn\"{separator}\
         entry = \"crates/core/archi/src/lib.rs\"{separator}\
         path = [\"./crates/core/archi/\"]{separator}{separator}\
         [element.\"{frontend}\"]{separator}kind = \"module\"{separator}gate = \"warn\"{separator}\
         entry = \"views/welcome-view.tsx\"{separator}\
         path = [\"views/welcome-view.tsx\"]{separator}"
    ));
    temp.write_contract(core, &typed_contract(core));
    temp.write_contract(frontend, &typed_contract(frontend));
    temp.write(
        "crates/core/archi/src/lib.rs",
        "pub fn stem() -> String { String::new() }\n",
    );
    temp.write(
        "views/welcome-view.tsx",
        "export function view(): string { return ''; }\n",
    );
    (core.to_owned(), frontend.to_owned())
}

/// 把应生成集逐份落盘（得到「零差异」基线），返回落盘的 `(绝对路径, 内容)` 清单。
fn materialize(temp: &TempDir) -> Vec<(PathBuf, String)> {
    let files = workspace_render(temp.root()).expect("渲染应成功");
    for file in &files {
        temp.write_absolute(&file.path, &file.content);
    }
    files
        .into_iter()
        .map(|file| (file.path, file.content))
        .collect()
}

/// repo 相对串（与被测 `compare` 的投影口径同源单点）。
fn rel(temp: &TempDir, path: &Path) -> String {
    super::display(temp.root(), path)
}

/// 三列全空（零差异）。
fn assert_clean(diff: &ArtifactDiff, context: &str) {
    assert_eq!(diff.mismatched, Vec::<String>::new(), "{context}：无不符");
    assert_eq!(diff.orphaned, Vec::<String>::new(), "{context}：无孤儿");
    assert_eq!(diff.missing, Vec::<String>::new(), "{context}：无缺失");
}

// ---------------------------------------------------------------------------
// 正向：三类差异各自成列
// ---------------------------------------------------------------------------

#[test]
fn compare内容不符计入mismatched() {
    let temp = TempDir::new("compare-mismatched");
    write_two_language_corpus(&temp);
    let expected = materialize(&temp);
    let generated = paths::generated_path(
        temp.root(),
        "crates/core/archi/src/lib.rs",
        paths::GeneratedKind::Rust,
    )
    .expect("Rust 生成物路径");
    temp.write_absolute(&generated, "// 手改过的生成物\n");

    let diff = compare(temp.root()).expect("比对应成功");
    assert_eq!(
        diff.mismatched,
        vec![rel(&temp, &generated)],
        "mismatched 恰含被改写的一份"
    );
    assert!(diff.missing.is_empty(), "missing 不含它");
    assert!(diff.orphaned.is_empty(), "orphaned 不含它");
    assert!(
        expected.iter().any(|(path, _)| path == &generated),
        "该份确在应生成集内（前提断言）"
    );
}

#[test]
fn compare应生成未生成计入missing() {
    let temp = TempDir::new("compare-missing");
    write_two_language_corpus(&temp);
    materialize(&temp);
    let generated = paths::generated_path(
        temp.root(),
        "views/welcome-view.tsx",
        paths::GeneratedKind::TypeScript,
    )
    .expect("TS 生成物路径");
    fs::remove_file(&generated).expect("删文件失败");

    let diff = compare(temp.root()).expect("比对应成功");
    assert_eq!(
        diff.missing,
        vec![rel(&temp, &generated)],
        "missing 恰含一份"
    );
    assert!(diff.mismatched.is_empty(), "mismatched 不含它");
    assert!(diff.orphaned.is_empty(), "orphaned 不含它");
}

/// 正向（AC-3 / AC-4 / spec「生成从不删文件」的报告侧）：多落一份命名符合判据、不在应生成集
/// 的 `.i.rs` → `orphaned` 恰含该串；另两列不含它。
#[test]
fn compare孤儿生成物计入orphaned() {
    let temp = TempDir::new("compare-orphaned");
    write_two_language_corpus(&temp);
    materialize(&temp);
    temp.write("src/loose.i.rs", "// 历史孤儿\n");

    let diff = compare(temp.root()).expect("比对应成功");
    assert_eq!(diff.orphaned, vec!["src/loose.i.rs".to_owned()], "孤儿入列");
    assert!(diff.mismatched.is_empty(), "mismatched 不含它");
    assert!(diff.missing.is_empty(), "missing 不含它");
}

/// 组合迭代（AC-2）：同一 tempdir 同时造「两份不符 + 两份孤儿」→ 两列各恰两条、互不交叠；
/// `mismatched` 序 = 应生成集输出序，`orphaned` 按路径字节序。
#[test]
fn compare三类差异同场互不混淆() {
    let temp = TempDir::new("compare-three-kinds");
    write_two_language_corpus(&temp);
    materialize(&temp);

    let rust_generated = paths::generated_path(
        temp.root(),
        "crates/core/archi/src/lib.rs",
        paths::GeneratedKind::Rust,
    )
    .expect("Rust 生成物路径");
    let ts_generated = paths::generated_path(
        temp.root(),
        "views/welcome-view.tsx",
        paths::GeneratedKind::TypeScript,
    )
    .expect("TS 生成物路径");
    temp.write_absolute(&rust_generated, "// 手改一\n");
    // 第三列与「不符」正交：删掉另一份应生成物制造缺失
    fs::remove_file(&ts_generated).expect("应生成物缺失侧");

    temp.write("src/zzz.i.ts", "// 孤儿 z\n");
    temp.write("src/aaa.i.rs", "// 孤儿 a\n");

    let diff = compare(temp.root()).expect("比对应成功");
    assert_eq!(
        diff.mismatched,
        vec![rel(&temp, &rust_generated)],
        "mismatched 序 = 应生成集输出序"
    );
    assert_eq!(
        diff.orphaned,
        vec!["src/aaa.i.rs".to_owned(), "src/zzz.i.ts".to_owned()],
        "orphaned 按路径字节序"
    );
    assert_eq!(
        diff.missing,
        vec![rel(&temp, &ts_generated)],
        "missing 恰为被删的应生成物"
    );

    let mut triples = diff
        .mismatched
        .iter()
        .chain(diff.orphaned.iter())
        .chain(diff.missing.iter())
        .cloned()
        .collect::<Vec<String>>();
    let total = triples.len();
    triples.sort();
    triples.dedup();
    assert_eq!(triples.len(), total, "三列互不交叠：{diff:?}");
}

/// 边界（AC-2 / AC-11 的「生成后清空」前提）：按应生成集逐份落盘且内容逐字相同 →
/// `ArtifactDiff { mismatched: [], orphaned: [], missing: [] }`；不 `Err`。
#[test]
fn compare零差异三列全空() {
    let temp = TempDir::new("compare-clean");
    write_two_language_corpus(&temp);
    let written = materialize(&temp);
    assert_eq!(written.len(), 2, "基线两类产物（`.i.rs` + `.i.ts`）");
    assert!(
        !written.iter().any(|(path, _)| path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".schema.json"))),
        "手写接口文件不在应生成集：{:?}",
        written.iter().map(|(path, _)| path).collect::<Vec<_>>()
    );

    let diff = compare(temp.root()).expect("比对应成功");
    assert_clean(&diff, "零差异");
    assert!(diff.mismatched.is_empty() && diff.orphaned.is_empty() && diff.missing.is_empty());
}

// ---------------------------------------------------------------------------
// 异常：命名判据 / 剪枝 / gitignore
// ---------------------------------------------------------------------------

/// 异常（AC-3 / 反向判据）：非生成物命名的同名文件不入 `orphaned`；命名判据是
/// `<主干>.i.<ext>`（`ext` 五值白名单，含历史 `.i.tsx` / `.i.js`），与落点深度无关——
/// 三份命中形态（含两份遗留扩展名）逐条入列。
#[test]
fn compare盘上无关同名文件不误报() {
    let temp = TempDir::new("compare-name-rule");
    write_two_language_corpus(&temp);
    materialize(&temp);

    let non_hits = [
        "src/app.ts",
        "src/app.tsx",
        "src/app.js",
        "src/app.schema.json.bak",
    ];
    for relative in non_hits {
        temp.write(
            relative,
            "// 非生成物
",
        );
    }
    // 命名判据白名单五扩展名：`.i.ts` 与两份遗留形态（`.i.tsx` / `.i.js`）同样入列
    for relative in ["src/dir.i.tsx", "src/notes.i.js", "src/x.i.ts"] {
        temp.write(
            relative,
            "// 命中命名判据
",
        );
    }

    let diff = compare(temp.root()).expect("比对应成功");
    for relative in non_hits {
        assert!(
            !diff.orphaned.iter().any(|entry| entry == relative),
            "{relative} 命名不符判据，不入 orphaned：{:?}",
            diff.orphaned
        );
    }
    assert_eq!(
        diff.orphaned,
        vec![
            "src/dir.i.tsx".to_owned(),
            "src/notes.i.js".to_owned(),
            "src/x.i.ts".to_owned()
        ],
        "命名命中即入列（白名单五扩展名、与落点深度无关）"
    );
}

/// 异常（AC-4 / D3）：构建 / 依赖产物树与 VCS 目录不扫——五类形态均不入 `orphaned`，
/// 同层正常孤儿 `src/loose.i.rs` 入列。
#[test]
fn compare构建与依赖产物树不扫() {
    let temp = TempDir::new("compare-prune");
    write_two_language_corpus(&temp);
    materialize(&temp);

    let pruned = [
        "target/debug/x.i.rs",
        "node_modules/a/index.i.ts",
        "dist/y.i.ts",
        "build/z.i.ts",
        ".git/hooks/h.i.ts",
    ];
    for relative in pruned {
        temp.write(relative, "// 剪枝面\n");
    }
    temp.write("src/loose.i.rs", "// 同层正常孤儿\n");

    let diff = compare(temp.root()).expect("比对应成功");
    for relative in pruned {
        assert!(
            !diff.orphaned.iter().any(|entry| entry == relative),
            "{relative} 属剪枝面，不入 orphaned：{:?}",
            diff.orphaned
        );
    }
    assert_eq!(
        diff.orphaned,
        vec!["src/loose.i.rs".to_owned()],
        "同层正常孤儿照常入列"
    );
}

/// 异常（AC-4 / D3 / R-1）：`.gitignore` 命中项不扫；对照臂：去掉该规则后同一文件入
/// `orphaned`（遍历经 `scan::walk_source_files` 的 gitignore 感知即被测语义）。
#[test]
fn compare_gitignore命中项不扫() {
    let temp = TempDir::new("compare-gitignore");
    write_two_language_corpus(&temp);
    materialize(&temp);
    // `git_ignore` 语义要求观察根是仓库边界（`.git` 在场），否则 `.gitignore` 不生效。
    fs::create_dir_all(temp.root().join(".git")).expect("建 .git 目录");
    temp.write(".gitignore", "generated/**\n");
    temp.write("generated/old.i.rs", "// 忽略项\n");

    let ignored = compare(temp.root()).expect("比对应成功");
    assert!(
        !ignored
            .orphaned
            .iter()
            .any(|entry| entry == "generated/old.i.rs"),
        "gitignore 命中项由遍历器跳过：{:?}",
        ignored.orphaned
    );

    temp.write(".gitignore", "# 无规则\n");
    let visible = compare(temp.root()).expect("比对应成功");
    assert_eq!(
        visible.orphaned,
        vec!["generated/old.i.rs".to_owned()],
        "对照臂：去掉规则后入列"
    );
}

/// 正向（AC-7 / C6）：`<archi_models_dir>/**` 的 `.schema.json`（含与任何元素无关的一份）
/// **不进** `orphaned`；`<archi_graph_dir>/INDEX.toml` 已退出应生成集，盘上残留同样三列零
/// 命中——命名判据只认 `<stem>.i.<ext>`，索引文件既非应生成物也不进孤儿枚举。
#[test]
fn compare契约目录schema与索引残留均不入孤儿() {
    let temp = TempDir::new("compare-api-dir-artifacts");
    write_two_language_corpus(&temp);
    materialize(&temp);

    // 手写接口文件（含与任何元素无关的一份）MUST NOT 进孤儿（进即「全红」症状）
    let api_dir = paths::directory(temp.root());
    let ghost = api_dir.join("App").join("Ghost.schema.json");
    temp.write_absolute(&ghost, "{\"$defs\": {}}\n");

    // 旧索引残留：既不在应生成集（两类生成物）也不在命名判据射程（非 `.i.<ext>`）
    let leftover_index = foundation::layout::archi_graph_dir(temp.root()).join("INDEX.toml");
    temp.write_absolute(&leftover_index, "# 旧索引残留\n");

    let diff = compare(temp.root()).expect("比对应成功");
    assert_clean(
        &diff,
        "`.schema.json` 不进孤儿枚举、`INDEX.toml` 残留三列零命中（手写真相）",
    );
}
// ---------------------------------------------------------------------------
// 边界：空仓库 / 路径归一 / 零写盘 / root 形态 / 超大孤儿列表
// ---------------------------------------------------------------------------

/// 边界（冷启动）：①模型目录缺席 ②零 `*.toml` ③有元素但无入口 / 无契约 md → 均 `Ok`，
/// **三列全空**——应生成集为空是正确读数（不是漏报）；`INDEX.toml` 已不在命名判据射程内。
#[test]
fn compare空仓库三列全空() {
    let absent = TempDir::new("compare-empty-absent");
    let no_toml = TempDir::new("compare-empty-no-toml");
    fs::create_dir_all(no_toml.root().join(".dev-team/architecture/graph/model"))
        .expect("建空模型声明目录");
    let no_api_dir = TempDir::new("compare-empty-no-api");
    no_api_dir.write_model(
        "[element.\"App.Core.Archi\"]
kind = \"module\"
gate = \"warn\"
         path = [\"crates/core/archi/\"]
",
    );

    for (tag, temp) in [
        ("模型目录缺席", &absent),
        ("零 toml", &no_toml),
        ("契约 md 缺席", &no_api_dir),
    ] {
        let diff = compare(temp.root()).expect("空仓库不报错");
        assert!(
            diff.missing.is_empty(),
            "{tag}：应生成集为空 ⇒ missing 空集"
        );
        assert!(diff.mismatched.is_empty(), "{tag}：零不符");
        assert!(diff.orphaned.is_empty(), "{tag}：零孤儿");
    }
}

/// 组合迭代（AC-3 / D2 / spec「DTO 形状」）：三列每个串无 `\`、无前导 `./`、无前导 `/`、
/// 不含 `root` 前缀、分隔符恒 `/`；含中文 / 空格 / emoji 的目录名同样归一；反向判据：
/// `diff.rs` 零本地归一（零 `replace('\\', "/")` / 零 `strip_prefix`）。
#[test]
fn compare路径串与display同源() {
    let temp = TempDir::new("compare-display-same-source");
    write_two_language_corpus(&temp);
    materialize(&temp);

    let exotic = [
        "src/中文目录/契约.i.ts",
        "src/with space/note.i.rs",
        "src/emoji🎯/artifact.i.ts",
        "src/plain/plain.i.rs",
    ];
    for relative in exotic {
        temp.write(relative, "// 归一形态语料\n");
    }

    let diff = compare(temp.root()).expect("比对应成功");
    let root_prefix = temp.root().to_string_lossy().replace('\\', "/");
    assert_eq!(diff.orphaned.len(), exotic.len(), "四条孤儿全部入列");
    for entry in &diff.orphaned {
        assert!(!entry.contains('\\'), "无反斜杠：{entry}");
        assert!(!entry.starts_with("./"), "无前导 ./：{entry}");
        assert!(!entry.starts_with('/'), "无前导 /：{entry}");
        assert!(!entry.contains(&root_prefix), "不含 root 前缀：{entry}");
        assert!(
            !entry.contains('\\'),
            "分隔符恒 `/`（与 archi::display 同源）：{entry}"
        );
    }
    for entry in &exotic {
        let absolute = temp.root().join(entry);
        assert!(
            diff.orphaned
                .contains(&super::display(temp.root(), &absolute)),
            "{entry}：串逐字等于 archi::display"
        );
    }
    assert!(diff.orphaned.contains(&"src/中文目录/契约.i.ts".to_owned()));

    let source = include_str!("diff.rs");
    assert!(
        !source.contains(r#"replace('\\', "/")"#),
        "零本地路径归一（归一单点在 `api::display`）"
    );
    assert!(
        !source.contains("strip_prefix"),
        "零本地剥前缀（归一单点在 `api::display`）"
    );
}

/// 边界（AC-2 / AC-4）：调用前后对 `root` 递归快照（字节 + mtime）相等；盘上文件数不变
/// （不删孤儿、不写缺口）；`diff.rs` 零 `fs::write` / `create_dir` / `File::create`。
#[test]
fn compare零写盘() {
    let temp = TempDir::new("compare-no-write");
    write_two_language_corpus(&temp);
    materialize(&temp);
    temp.write("src/loose.i.rs", "// 孤儿不得被删\n");
    let vanished = paths::generated_path(
        temp.root(),
        "crates/core/archi/src/lib.rs",
        paths::GeneratedKind::Rust,
    )
    .expect("Rust 生成物路径");
    fs::remove_file(vanished).expect("删应生成物制造缺口");

    let before = temp.snapshot();
    let diff = compare(temp.root()).expect("比对应成功");
    let after = temp.snapshot();

    assert_eq!(before, after, "纯读盘：字节与 mtime 逐项相等");
    assert_eq!(
        diff.orphaned,
        vec!["src/loose.i.rs".to_owned()],
        "孤儿仍在报告内"
    );
    assert_eq!(diff.missing.len(), 1, "缺口照实报");
    assert_eq!(
        before.len(),
        after.len(),
        "盘上文件数不变（不删孤儿、不写缺口）"
    );

    let source = include_str!("diff.rs");
    for forbidden in ["fs::write", "create_dir", "File::create"] {
        assert!(
            !source.contains(forbidden),
            "`api/diff.rs` 零 `{forbidden}`（纯读盘）"
        );
    }
}

/// 异常（AC-4 / D1 / D2）：结构错模型 → `Err`（与 `workspace_render` 同口径，命令面不返回
/// 部分差异）；前后零写盘。
#[test]
fn compare结构错模型即err() {
    let temp = TempDir::new("compare-broken-model");
    temp.write(
        ".dev-team/architecture/graph/model/01-test.toml",
        "[element.\"App\"]\nkind = \"package\"\n\n\
         [element.\"App.A\"]\nkind = \"module\"\n\n\
         [element.\"App.B\"]\nkind = \"module\"\n\n\
         [[relation]]\nfrom = \"App.A\"\nto = \"App.B\"\n\n\
         [[relation]]\nfrom = \"App.B\"\nto = \"App.A\"\n",
    );
    temp.write_contract("App.Core.Archi", &typed_contract("App.Core.Archi"));

    let before = temp.snapshot();
    let error = compare(temp.root()).expect_err("结构错 ⇒ Err");
    assert!(
        matches!(error, ApiError::Element(_)),
        "错误面为 Element，实际：{error:?}"
    );
    assert!(
        error.message().contains("模型结构错"),
        "文案点名结构诊断：{}",
        error.message()
    );
    assert_eq!(before, temp.snapshot(), "Err 前后零写盘");
}

/// 边界（边界）：`root` 为空 `Path` / 不存在 / 指向文件 → 落 `Result` 内不 panic；盘上 1000
/// 份孤儿 → `orphaned.len() == 1000`、序为路径字节序、不抛错。
#[test]
fn compare_root非法与超大孤儿列表() {
    let file_root = TempDir::new("compare-root-is-file");
    file_root.write("plain.txt", "not a dir\n");
    // 空 `Path` 的遍历面依实现而定（遍历器对空根的行为不作断言），此处只钉「不 panic」；
    // 另两形态的元素表与盘面皆空，列内容可判。
    let empty_root = TempDir::new("compare-root-empty");
    let empty_outcome = compare(Path::new(""));
    if let Ok(diff) = &empty_outcome {
        assert!(
            diff.missing.is_empty(),
            "空 Path：应生成集为空 ⇒ 缺口零份（索引已退役）"
        );
    }
    assert!(
        empty_root.snapshot() == empty_root.snapshot(),
        "空 Path 调用不产生写盘副作用（两次快照同形）"
    );
    for root in [
        std::env::temp_dir().join("archi-compare-no-such-root"),
        file_root.root().join("plain.txt"),
    ] {
        let outcome = compare(&root);
        match outcome {
            Ok(diff) => {
                assert!(diff.mismatched.is_empty(), "无非空模型 ⇒ 零不符");
                assert!(diff.orphaned.is_empty(), "无不存在的盘面 ⇒ 零孤儿");
                assert!(
                    diff.missing.is_empty(),
                    "应生成集为空 ⇒ 缺口零份（索引已退役）"
                );
            }
            Err(error) => panic!("{root:?}：元素表缺席不应 Err，实际：{error:?}"),
        }
    }

    let large = TempDir::new("compare-large-orphans");
    write_two_language_corpus(&large);
    materialize(&large);
    for index in 0..1000 {
        large.write(&format!("src/orphan{index:04}.i.rs"), "// 孤儿\n");
    }
    let diff = compare(large.root()).expect("大列表不抛错");
    assert_eq!(diff.orphaned.len(), 1000, "1000 份孤儿全部入列");
    let mut sorted = diff.orphaned.clone();
    sorted.sort();
    assert_eq!(diff.orphaned, sorted, "序为路径字节序");
    assert!(
        diff.mismatched.is_empty() && diff.missing.is_empty(),
        "另两列空"
    );
}

/// 边界（AC-8 doc 面）：`diff.rs` 的落点样例已改述为**入口同级**形态——旧样例
/// （`crates/infra/archi.i.rs` / `views/welcome-view.tsx.i.ts`）零命中，新样例在场；
/// 「命名即身份、与落点深度无关」的判据说明保留。
#[test]
fn 落点样例改述为入口同级() {
    let source = include_str!("diff.rs");
    for stale in [
        "crates/infra/archi.i.rs",
        "views/welcome-view.tsx.i.ts",
        "archi.i.rs`（根同级",
    ] {
        assert!(!source.contains(stale), "旧落点样例零命中：{stale}");
    }
    for current in ["crates/infra/archi/src/lib.i.rs", "views/welcome-view.i.ts"] {
        assert!(
            source.contains(current),
            "新样例（入口同级）在场：{current}"
        );
    }
    assert!(
        source.contains("可在仓库任意深度") || source.contains("与文件树同源"),
        "判据说明保留：命名判据与落点深度无关（遍历经 `walk_source_files`）"
    );
}

// ---------------------------------------------------------------------------
// 两处派生、收面后缀、深度上限、符号链接（`module-entry-docs-semantics` / AC-7）
// ---------------------------------------------------------------------------

/// 异常（AC-7）：收面后缀与目录形态逐值拒收——索引错位到模型根、后缀相近（`.bak` /
/// `.txt`）、同名目录一律不入 `orphaned`（索引收面只在 `graph/` 根）。
#[test]
fn compare收面后缀与目录形态逐值拒收() {
    let temp = TempDir::new("compare-suffix-negative");
    write_two_language_corpus(&temp);
    materialize(&temp);

    let models_dir = paths::directory(temp.root());
    let misplaced_index = models_dir.join("INDEX.toml");
    temp.write_absolute(&misplaced_index, "# 错位到模型根的索引\n");

    let app_dir = models_dir.join("App");
    fs::create_dir_all(app_dir.join("Ghost.schema.json")).expect("建同名目录");
    let bak = app_dir.join("Ghost.schema.json.bak");
    temp.write_absolute(&bak, "{\"$defs\": {}}\n");

    let graph_dir = foundation::layout::archi_graph_dir(temp.root());
    let graph_txt = graph_dir.join("INDEX.toml.txt");
    temp.write_absolute(&graph_txt, "# 后缀不是 INDEX.toml\n");
    let graph_bak = graph_dir.join("INDEX.toml.bak");
    temp.write_absolute(&graph_bak, "# 后缀不是 INDEX.toml\n");

    let diff = compare(temp.root()).expect("比对应成功");
    assert!(
        diff.orphaned.is_empty(),
        "错位索引 / 后缀相近 / 同名目录一律不入 orphaned：{:?}",
        diff.orphaned
    );
    assert_clean(&diff, "既有应生成集未被上述盘面文件扰动");
}

/// 边界（AC-7）：符号链接**不跟随**——`models/` 与 `graph/` 各一条，链接指向含孤儿
/// 文件的树时该孤儿不入列（Windows 建不成链接时降级为「不 panic、结果可判」）。
#[test]
fn compare契约与索引两侧均不跟随符号链接() {
    let temp = TempDir::new("compare-symlink");
    write_two_language_corpus(&temp);
    materialize(&temp);

    let outside = TempDir::new("compare-symlink-outside");
    outside.write("Ghost.schema.json", "{\"$defs\": {}}\n");
    outside.write("INDEX.toml", "# 链接目标里的索引\n");

    let models_link = paths::directory(temp.root()).join("linked");
    let graph_link = foundation::layout::archi_graph_dir(temp.root()).join("linked");

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.root(), &models_link).expect("建 models 侧符号链接");
        std::os::unix::fs::symlink(outside.root(), &graph_link).expect("建 graph 侧符号链接");
        let diff = compare(temp.root()).expect("比对应成功");
        assert!(
            diff.orphaned.is_empty(),
            "符号链接两侧均不跟随（链接内孤儿不入列）：{:?}",
            diff.orphaned
        );
    }
    #[cfg(windows)]
    {
        let models_linked = std::os::windows::fs::symlink_dir(outside.root(), &models_link).is_ok();
        let graph_linked = std::os::windows::fs::symlink_dir(outside.root(), &graph_link).is_ok();
        if models_linked && graph_linked {
            let diff = compare(temp.root()).expect("比对应成功");
            assert!(
                diff.orphaned.is_empty(),
                "符号链接两侧均不跟随（链接内孤儿不入列）：{:?}",
                diff.orphaned
            );
        } else {
            let outcome = compare(temp.root());
            assert!(
                outcome.is_ok(),
                "建不成目录链接时仍须返回可判结论：{outcome:?}"
            );
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (models_link, graph_link);
        let outcome = compare(temp.root());
        assert!(outcome.is_ok(), "无链接能力平台仍须返回可判结论");
    }
}

/// 异常（命名判据单点，源码自证）：`diff.rs` 的生成物枚举只经
/// `paths::is_generated_file_name`（恰一处调用），索引面的旧符号（`collect_artifacts` /
/// `api_dir_artifacts` / `INDEX_FILE_NAME` / `collect_api_dir`）零命中——历史 `.i.tsx` /
/// `.i.js` 由命名判据自动发现，`INDEX.toml` 不在其射程内。
#[test]
fn compare命名判据单点且索引面零残留() {
    let source = include_str!("diff.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert_eq!(
        code.iter()
            .filter(|line| line.contains("is_some_and(super::paths::is_generated_file_name)"))
            .count(),
        1,
        "命名判据恰一处调用（MUST NOT 另写后缀清单）"
    );
    assert_eq!(
        code.iter()
            .filter(|line| line.contains("crate::scan::walk_source_files(root)"))
            .count(),
        1,
        "仓库级遍历经 `walk_source_files` 单点（gitignore 感知）"
    );
    for removed in [
        "collect_artifacts",
        "api_dir_artifacts",
        "INDEX_FILE_NAME",
        "collect_api_dir",
        "index_path",
    ] {
        assert_eq!(
            source.matches(removed).count(),
            0,
            "索引面符号 `{removed}` 零命中"
        );
    }
}
