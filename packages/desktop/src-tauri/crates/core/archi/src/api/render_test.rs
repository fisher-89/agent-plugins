//! `api::render`（应生成物渲染单点）的单元测试：三类生成物齐备（`.i.rs` / `.i.ts` /
//! `INDEX.toml`；`.schema.json` 是手写真相、不进应生成集）、输出序确定与幂等、结构诊断
//! fail-closed（`ApiError::Element`
//! 且零部分产出）、坏模型零写盘、空模型 / 零契约的冷启动应生成集、`root` 形态边界、
//! 超大语料规模与零 spawn 自证。
//!
//! 零 mock：自建 `TempDir` RAII + `AtomicU64`（本 crate 无 dev-dependency）、真实
//! `elements_of` → `load_contracts` → `render_all` 组合——渲染序与 fail-closed 即被测
//! 语义，替身会引入第二事实源。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use crate::api::mod_test::{declare_ancestors, mirrored_schema_text};
use crate::api::paths;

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
            "archi-api-render-test-{}-{}-{}",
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

    /// 落模型（`.dev-team/architecture/graph/model/01-test.toml`，祖先链自动补齐）。
    ///
    /// `elements_of` 经 `dto::graph_view` 取数：缺祖先即 `orphanHierarchy` 结构错，
    /// 而本文件多数夹具只声明叶元素，故统一在落盘前补齐（与 `paths_test` 同一装置）。
    fn write_model(&self, content: &str) {
        self.write(
            ".dev-team/architecture/graph/model/01-test.toml",
            &declare_ancestors(content),
        );
    }

    /// 落两资产：文档（只为「在盘」这一事实）+ 手写接口定义原文（渲染的输入面）。
    fn write_contract(&self, fqn: &str, schema: &str) {
        let doc = paths::contract_path(self.root(), fqn).expect("测试 FQN 恒为合法形态");
        if let Some(parent) = doc.parent() {
            fs::create_dir_all(parent).expect("创建契约目录失败");
        }
        fs::write(&doc, crate::api::mod_test::doc_of(fqn)).expect("写契约失败");
        let schema_path = paths::schema_path(self.root(), fqn).expect("测试 FQN 恒为合法形态");
        fs::write(&schema_path, schema).expect("写接口定义失败");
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

/// 只含 `api-types` 一 fence 的最小合法契约（H1 = `fqn`）。
fn typed_contract(fqn: &str) -> String {
    mirrored_schema_text(fqn, r#""Item": {"type": "object", "properties": {}}"#, "")
}

/// 双元素语料：crate 形态（`src/lib.rs` 入口）+ 前端文件型根（根文件自身即入口）。
///
/// 返回 `(core, frontend)` 两个 FQN；模型与契约（及两处入口源文）已落盘。
fn write_two_language_corpus(temp: &TempDir) -> (String, String) {
    let core = "App.Core.Archi";
    let frontend = "App.Frontend.Welcome";
    temp.write_model(&format!(
        "[element.\"{core}\"]\nkind = \"module\"\ngate = \"warn\"\n\
         path = [\"./crates/core/archi/\"]\n\n\
         [element.\"{frontend}\"]\nkind = \"module\"\ngate = \"warn\"\n\
         path = [\"views/welcome-view.tsx\"]\n"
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

// ---------------------------------------------------------------------------
// 正向：四类生成物 / 输出序 / 幂等
// ---------------------------------------------------------------------------

/// 正向（AC-2 / R1）：目录型元素根 + 前端文件型元素根 + 在案接口定义 → 三类产物落点齐备
/// （两份 `.i.*` + `INDEX.toml`），手写 `.schema.json` 零生成；每份落 `root` 之下、内容非空。
#[test]
fn workspace_render四类生成物齐备() {
    let temp = TempDir::new("render-four-kinds");
    let (core, frontend) = write_two_language_corpus(&temp);

    let files = workspace_render(temp.root()).expect("渲染应成功");
    let paths_of: Vec<&Path> = files.iter().map(|file| file.path.as_path()).collect();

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
    let index = paths::index_path(temp.root());

    for expected in [&rust_generated, &ts_generated, &index] {
        assert!(
            paths_of.contains(&expected.as_path()),
            "生成物落点齐备：{expected:?}（实际：{paths_of:?}）"
        );
    }
    assert_eq!(files.len(), 3, "两份 `.i.*` + 一份索引");
    for fqn in [&core, &frontend] {
        let schema = paths::schema_path(temp.root(), fqn).expect("合法 FQN");
        assert!(
            !paths_of.contains(&schema.as_path()),
            "`<叶段>.schema.json` 是手写真相，MUST NOT 出现在应生成集：{schema:?}"
        );
    }

    for file in &files {
        assert!(
            file.path.starts_with(temp.root()),
            "每份生成物落 root 之下：{:?}",
            file.path
        );
        assert!(!file.content.is_empty(), "内容非空：{:?}", file.path);
    }
}

/// 正向（AC-4 / D4 前提）：输出序 = 契约 FQN 序 → 各元素 `.i.*` → `INDEX.toml` 末位；
/// 两次调用逐字段相等（幂等，无 HashMap 序泄漏）。
#[test]
fn workspace_render输出序确定且幂等() {
    let temp = TempDir::new("render-order");
    let (core, frontend) = write_two_language_corpus(&temp);

    let first = workspace_render(temp.root()).expect("渲染应成功");
    let second = workspace_render(temp.root()).expect("渲染应成功");
    assert_eq!(first, second, "同语料两次渲染逐字段相等（幂等）");

    let ordered: Vec<PathBuf> = first.iter().map(|file| file.path.clone()).collect();
    let (_, _) = (core, frontend);
    assert_eq!(
        ordered,
        vec![
            paths::generated_path(
                temp.root(),
                "crates/core/archi/src/lib.rs",
                paths::GeneratedKind::Rust
            )
            .expect("Rust 生成物路径"),
            paths::generated_path(
                temp.root(),
                "views/welcome-view.tsx",
                paths::GeneratedKind::TypeScript
            )
            .expect("TS 生成物路径"),
            paths::index_path(temp.root()),
        ],
        "序为元素序（`.i.rs` 先于 `.i.ts`）→ 索引末位"
    );
}

// ---------------------------------------------------------------------------
// 异常：结构诊断 fail-closed / 零写盘
// ---------------------------------------------------------------------------

/// 三类结构错模型（环 / 孤儿层级 / 未知引用）。
fn broken_models() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "cycle",
            "[element.\"App\"]\nkind = \"package\"\n\n\
             [element.\"App.A\"]\nkind = \"module\"\n\n\
             [element.\"App.B\"]\nkind = \"module\"\n\n\
             [[relation]]\nfrom = \"App.A\"\nto = \"App.B\"\n\n\
             [[relation]]\nfrom = \"App.B\"\nto = \"App.A\"\n",
        ),
        (
            "orphanHierarchy",
            "[element.\"App.Auth.Token\"]\nkind = \"module\"\n",
        ),
        (
            "unknownReference",
            "[element.\"App\"]\nkind = \"package\"\n\n\
             [element.\"App.Auth\"]\nkind = \"domain\"\n\n\
             [[relation]]\nfrom = \"App.Auth\"\nto = \"App.Shared\"\n",
        ),
    ]
}

/// 异常（AC-4 / D1 fail-closed）：模型含①环②孤儿层级③未知引用任一 → `Err(ApiError::Element)`，
/// 文案含「模型结构错」与诊断种类；MUST NOT 返回部分生成物集。
#[test]
fn workspace_render结构诊断非空即err() {
    for (kind, model) in broken_models() {
        let temp = TempDir::new(&format!("render-broken-{kind}"));
        // 绕过 `declare_ancestors` 直接落盘坏模型（补齐会让孤儿层级变成合法树）
        temp.write(".dev-team/architecture/graph/model/01-test.toml", model);
        temp.write_contract("App.Core.Archi", &typed_contract("App.Core.Archi"));

        let error = workspace_render(temp.root()).expect_err("结构错 ⇒ 整体 Err");
        assert!(
            matches!(error, ApiError::Element(_)),
            "{kind}：错误面为 Element，实际：{error:?}"
        );
        assert!(
            error.message().contains("模型结构错"),
            "{kind}：文案点名结构诊断：{}",
            error.message()
        );
        assert!(
            error.message().contains(kind),
            "{kind}：文案含诊断种类（{}）：{}",
            kind,
            error.message()
        );
        assert!(
            error.message().contains("模型结构错（共 "),
            "{kind}：文案含诊断条数前缀：{}",
            error.message()
        );
    }
}

/// 异常（AC-4 / AC-2 的行为侧证）：结构错模型 → `Err` 前后对 `root` 递归快照（字节 + mtime）
/// 相等；零临时文件残留（`.tmp` 形态零出现）。
#[test]
fn workspace_render坏模型零写盘() {
    let temp = TempDir::new("render-broken-no-write");
    temp.write(
        ".dev-team/architecture/graph/model/01-test.toml",
        broken_models()[0].1,
    );
    temp.write_contract("App.Core.Archi", &typed_contract("App.Core.Archi"));

    let before = temp.snapshot();
    let error = workspace_render(temp.root()).expect_err("结构错 ⇒ Err");
    assert!(matches!(error, ApiError::Element(_)), "错误面为 Element");
    let after = temp.snapshot();

    assert_eq!(before, after, "纯读盘：字节与 mtime 逐项相等");
    assert!(
        !after
            .iter()
            .any(|(relative, _, _)| relative.contains(".tmp")),
        "零临时文件残留：{after:?}"
    );
}

// ---------------------------------------------------------------------------
// 边界：空模型 / 零契约 / root 形态 / 超大语料
// ---------------------------------------------------------------------------

/// 边界（AC-4 / D1）：①模型目录缺席②`models/` 存在但零 `*.toml` → 均 `Ok`；返回集**恰一份**
/// `INDEX.toml`（零 `.i.rs` / 零 `.i.ts` / 零 `.schema.json`）。
#[test]
fn workspace_render空模型冷启动应生成集() {
    let absent = TempDir::new("render-empty-absent");
    let no_toml = TempDir::new("render-empty-no-toml");
    fs::create_dir_all(no_toml.root().join(".dev-team/architecture/graph/model"))
        .expect("建空模型声明目录");

    for (tag, temp) in [("模型目录缺席", &absent), ("零 toml", &no_toml)] {
        let files = workspace_render(temp.root()).expect("空模型不报错");
        assert_eq!(files.len(), 1, "{tag}：恰一份生成物");
        assert_eq!(
            files[0].path,
            paths::index_path(temp.root()),
            "{tag}：唯一生成物是 INDEX.toml"
        );
        assert!(!files[0].content.is_empty(), "{tag}：索引内容非空");
    }
}

/// 边界（AC-4 / D1）：模型非空但契约面缺席 → `Ok`；仅 `INDEX.toml`，不 `Err`
/// （判据缺口归 `check`，归集行为归 `compare`）。
#[test]
fn workspace_render零契约() {
    let temp = TempDir::new("render-no-contract");
    temp.write_model(
        "[element.\"App.Core.Archi\"]\nkind = \"module\"\ngate = \"warn\"\n\
         path = [\"crates/core/archi/\"]\n",
    );

    let files = workspace_render(temp.root()).expect("零契约不报错");
    assert_eq!(files.len(), 1, "只有索引一份（零 schema / 零 .i.*）");
    let names: Vec<String> = files
        .iter()
        .map(|file| file.path.to_string_lossy().replace('\\', "/"))
        .collect();
    assert!(
        names.iter().all(|name| name.ends_with("INDEX.toml")),
        "仅 INDEX.toml：{names:?}"
    );
}

/// 边界（边界 / `&Path` 映射）：`root` 为空 `Path` / 不存在路径 / 指向文件 → 均 `Ok`
/// 且返回集恰一份 `INDEX.toml`（元素表空 ⇒ 零 schema / 零 `.i.*`）；超长（>1000 chars）/
/// 含空格 / 非 ASCII / emoji 的 `root` → 同形，不 panic。
#[test]
fn workspace_render_root形态边界() {
    let file_root = TempDir::new("render-root-is-file");
    file_root.write("plain.txt", "not a dir\n");
    let file_path = file_root.root().join("plain.txt");

    let long_root = std::env::temp_dir().join("x".repeat(1200));
    let spaced = std::env::temp_dir().join("archi render with space");
    let non_ascii = std::env::temp_dir().join("架构-渲染-根");
    let emoji = std::env::temp_dir().join("archi-render-🎯-root");

    let cases: Vec<(&str, PathBuf)> = vec![
        ("空 Path", PathBuf::from("")),
        (
            "不存在路径",
            std::env::temp_dir().join("archi-render-no-such-root"),
        ),
        ("指向文件", file_path),
        ("超长路径", long_root),
        ("含空格", spaced),
        ("非 ASCII", non_ascii),
        ("含 emoji", emoji),
    ];

    for (tag, root) in cases {
        let outcome = workspace_render(&root);
        match outcome {
            Ok(files) => {
                assert_eq!(files.len(), 1, "{tag}：无非空模型 ⇒ 恰一份生成物");
                assert!(
                    files[0].path.to_string_lossy().ends_with("INDEX.toml"),
                    "{tag}：唯一生成物是索引：{:?}",
                    files[0].path
                );
                assert!(!files[0].content.is_empty(), "{tag}：索引内容非空");
            }
            Err(error) => panic!("{tag}：元素表缺席不应 Err，实际：{error:?}"),
        }
    }
}

/// 边界（边界 / list 映射）：合成 60 元素各带接口定义且无实现入口（⇒ 零 `.i.*`）→ 返回集
/// 规模 = 1 份索引（接口文件不是生成物）；两次调用逐字段相等；不抛错。
#[test]
fn workspace_render超大语料() {
    let temp = TempDir::new("render-large-corpus");
    let mut model = String::new();
    for index in 0..60 {
        let fqn = format!("App.Core.M{index:02}");
        model.push_str(&format!(
            "[element.\"{fqn}\"]\nkind = \"module\"\ngate = \"warn\"\n\
             path = [\"crates/core/m{index:02}/\"]\n\n"
        ));
    }
    temp.write_model(&model);
    for index in 0..60 {
        let fqn = format!("App.Core.M{index:02}");
        temp.write_contract(&fqn, &typed_contract(&fqn));
    }

    let first = workspace_render(temp.root()).expect("大语料不抛错");
    let second = workspace_render(temp.root()).expect("大语料不抛错");
    assert_eq!(first, second, "两次渲染逐字段相等");
    assert_eq!(first.len(), 1, "零 `.i.*`（无入口）⇒ 只剩索引一份产物");
    assert_eq!(
        first.last().map(|file| file.path.clone()),
        Some(paths::index_path(temp.root())),
        "索引恒在末位"
    );
}

// ---------------------------------------------------------------------------
// 纪律：纯读盘零 spawn（源码自证）
// ---------------------------------------------------------------------------

/// 异常（AC-4 / 纪律判据）：`include_str!("render.rs")` 自证零写盘 / 零 spawn / 零自建遍历；
/// `pub fn` 计数恰 1；三个下潜调用各恰一处（零第二份 collect）。
#[test]
fn workspace_render纯读盘零spawn() {
    let source = include_str!("render.rs");
    for forbidden in [
        "fs::write",
        "create_dir",
        "create_dir_all",
        "File::create",
        "std::process",
        "tokio::process",
        "WalkBuilder",
        "read_dir",
    ] {
        assert!(
            !source.contains(forbidden),
            "`api/render.rs` 零 `{forbidden}`（纯读盘、零 spawn、零自建遍历）"
        );
    }
    assert_eq!(
        source.matches("pub fn ").count(),
        1,
        "公共面恰一个函数（workspace_render）"
    );
    assert_eq!(
        source.matches("elements_of(root)").count(),
        1,
        "元素表取数恰一处（零第二份投影）"
    );
    assert_eq!(
        source.matches("load_contracts(root, &elements)").count(),
        1,
        "契约装载恰一处"
    );
    assert_eq!(
        source.matches("render_all(root, &snapshot)").count(),
        1,
        "渲染恰一处（零第二份 collect）"
    );
}
// ---------------------------------------------------------------------------
// 元素根重复前置闸（AC-2：装配序 `elements_of` → 根唯一闸 → `load_contracts`）
// ---------------------------------------------------------------------------

/// 同根模型夹具：两元素声明归一后同一条 `path`（各自可带不同 `entry`，返回两侧 FQN）。
fn write_duplicate_root_model(temp: &TempDir, entries: Option<(&str, &str)>) -> (String, String) {
    let left = "App.Core.Alpha";
    let right = "App.Core.Zeta";
    let (left_entry, right_entry) = match entries {
        Some((left_entry, right_entry)) => (
            format!("\nentry = \"{left_entry}\""),
            format!("\nentry = \"{right_entry}\""),
        ),
        None => (String::new(), String::new()),
    };
    temp.write_model(&format!(
        "[element.\"{left}\"]\nkind = \"module\"\ngate = \"warn\"\n\
         path = [\"./crates/shared/\"]{left_entry}\n\n\
         [element.\"{right}\"]\nkind = \"module\"\ngate = \"warn\"\n\
         path = [\"crates\\\\shared\"]{right_entry}\n"
    ));
    (left.to_owned(), right.to_owned())
}

/// 取 `signature` 起的函数体原文（到首个行首 `}` 为止）——`api/mod.rs` 切片用。
fn body_of<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("缺少函数签名 `{signature}`"));
    let rest = &source[start..];
    let end = rest.find("\n}\n").map_or(rest.len(), |index| index + 1);
    &rest[..end]
}

/// 正向（AC-2 文案）：两元素同根 ⇒ `Err(ApiError::Element)`，文案三行齐备——首行含
/// 「元素根重复（共 1 处）」、逐处行含两侧 FQN 与**归一根**、末行含处置句「改模型，不要
/// 改实现」。
#[test]
#[allow(non_snake_case)]
fn workspace_render重复根即err且文案三行() {
    let temp = TempDir::new("render-duplicate-root");
    let (left, right) = write_duplicate_root_model(&temp, None);

    let error = workspace_render(temp.root()).expect_err("重复根 ⇒ 整体 Err");
    assert!(
        matches!(error, ApiError::Element(_)),
        "错误面为 Element（不新增第四变体）：{error:?}"
    );
    let message = error.message();
    let lines: Vec<&str> = message.lines().collect();
    assert_eq!(lines.len(), 3, "三行：首行 / 逐处 / 处置句：{message}");
    assert!(
        lines[0].contains("元素根重复（共 1 处）"),
        "首行点名冲突条数：{}",
        lines[0]
    );
    assert!(
        lines[1].contains(&left) && lines[1].contains(&right),
        "逐处行点名两侧 FQN：{}",
        lines[1]
    );
    assert!(
        lines[1].contains("crates/shared"),
        "逐处行给归一根（非原文）：{}",
        lines[1]
    );
    assert!(
        lines[2].contains("改模型，不要改实现"),
        "末行含处置句：{}",
        lines[2]
    );
}

/// 正向（条数 / 序）：两处冲突 ⇒ 首行「共 2 处」、逐处各一行，FQN 取字典序（不随模型
/// 文件书写序）。
#[test]
#[allow(non_snake_case)]
fn workspace_render两处冲突逐处一行() {
    let temp = TempDir::new("render-duplicate-root-two");
    temp.write_model(
        "[element.\"App.Core.Zulu\"]\nkind = \"module\"\npath = [\"crates/b/\"]\n\n\
         [element.\"App.Core.Alpha\"]\nkind = \"module\"\npath = [\"crates/a/\"]\n\n\
         [element.\"App.Core.Yankee\"]\nkind = \"module\"\npath = [\"crates/b\"]\n\n\
         [element.\"App.Core.Bravo\"]\nkind = \"module\"\npath = [\"./crates/a\"]\n",
    );

    let error = workspace_render(temp.root()).expect_err("两处重复根 ⇒ Err");
    assert!(matches!(error, ApiError::Element(_)), "错误面为 Element");
    let message = error.message();
    let lines: Vec<&str> = message.lines().collect();
    assert_eq!(lines.len(), 4, "首行 + 两处 + 处置句：{message}");
    assert!(
        lines[0].contains("元素根重复（共 2 处）"),
        "首行条数：{}",
        lines[0]
    );
    assert!(
        lines[1].contains("`crates/a`")
            && lines[1].contains("App.Core.Alpha")
            && lines[1].contains("App.Core.Bravo"),
        "第一处按归一根字典序，FQN 字典序：{}",
        lines[1]
    );
    assert!(
        lines[2].contains("`crates/b`")
            && lines[2].contains("App.Core.Yankee")
            && lines[2].contains("App.Core.Zulu"),
        "第二处同理（书写序不参与）：{}",
        lines[2]
    );
}

/// 边界（前沿口径不误报）：单元素多 `path`（`Desktop.Shell` 五条形根）⇒ `Ok`，零 `Err`。
#[test]
#[allow(non_snake_case)]
fn workspace_render单元素多path不误报() {
    let temp = TempDir::new("render-single-multi-path");
    temp.write_model(
        "[element.\"Desktop.Shell\"]\nkind = \"module\"\ngate = \"warn\"\n\
         path = [\"apps/shell/\", \"apps/shell/src/\", \"apps/shell/web/\", \
         \"apps/shell/web/src/\", \"apps/shell/assets/\"]\n",
    );
    let files = workspace_render(temp.root()).expect("单元素多 path 不误报");
    assert_eq!(files.len(), 1, "零契约 ⇒ 只剩索引一份");
}

/// 边界：前缀嵌套父子（`a/` + `a/b/`）与同元素重复声明同一条 `path` ⇒ 均 `Ok`。
#[test]
#[allow(non_snake_case)]
fn workspace_render前缀嵌套与重复声明仍ok() {
    let nested = TempDir::new("render-nested-prefix");
    nested.write_model(
        "[element.\"App.Core.Parent\"]\nkind = \"module\"\ngate = \"warn\"\n\
         path = [\"crates/parent/\"]\n\n\
         [element.\"App.Core.Child\"]\nkind = \"module\"\ngate = \"warn\"\n\
         path = [\"crates/parent/child/\"]\n",
    );
    assert!(
        workspace_render(nested.root()).is_ok(),
        "父子嵌套是合法形态（最长前缀裁决归属）"
    );

    let repeated = TempDir::new("render-repeated-path");
    repeated.write_model(
        "[element.\"App.Core.Archi\"]\nkind = \"module\"\ngate = \"warn\"\n\
         path = [\"crates/core/archi/\", \"./crates/core/archi\"]\n",
    );
    assert!(
        workspace_render(repeated.root()).is_ok(),
        "同元素重复声明同一条 `path` 不是冲突"
    );
}

/// 边界（三写法）：`./x/` / `x\` / `x` 落两个元素 ⇒ `Err`，且文案给**归一根**而非原文。
#[test]
#[allow(non_snake_case)]
fn workspace_render三写法给归一根() {
    let temp = TempDir::new("render-three-writings");
    temp.write_model(
        "[element.\"App.Core.Alpha\"]\nkind = \"module\"\npath = [\"./apps/web/\"]\n\n\
         [element.\"App.Core.Beta\"]\nkind = \"module\"\npath = [\"apps\\\\web\"]\n\n\
         [element.\"App.Core.Gamma\"]\nkind = \"module\"\npath = [\"apps/web/\"]\n",
    );
    let error = workspace_render(temp.root()).expect_err("三写法归一后同根 ⇒ Err");
    let message = error.message();
    assert!(message.contains("（共 1 处）"), "三种写法归一处：{message}");
    assert!(message.contains("`apps/web`"), "文案给归一根：{message}");
    assert!(
        !message.contains("./apps/web") && !message.contains("apps\\web"),
        "文案不回显未归一原文：{message}"
    );
}

/// 异常（AC-2 硬锚）：`Err` 前后对 `root` 递归快照（字节 + `mtime`）逐值相等；`Ok` 侧同样
/// 零写盘（纯读盘，两种情况同一根断言）。
#[test]
#[allow(non_snake_case)]
fn workspace_render重复根零写盘() {
    let temp = TempDir::new("render-duplicate-root-no-write");
    let (left, right) = write_duplicate_root_model(&temp, None);
    temp.write_contract(&left, &typed_contract(&left));
    temp.write_contract(&right, &typed_contract(&right));

    let before = temp.snapshot();
    let error = workspace_render(temp.root()).expect_err("重复根 ⇒ Err");
    assert!(matches!(error, ApiError::Element(_)), "错误面为 Element");
    assert_eq!(before, temp.snapshot(), "`Err` 前后字节与 mtime 逐项相等");

    // `Ok` 侧同一断言：闸放行也不写盘
    let clean = TempDir::new("render-clean-no-write");
    clean.write_model(
        "[element.\"App.Core.Solo\"]\nkind = \"module\"\ngate = \"warn\"\n\
         path = [\"crates/solo/\"]\n",
    );
    clean.write_contract("App.Core.Solo", &typed_contract("App.Core.Solo"));
    let clean_before = clean.snapshot();
    workspace_render(clean.root()).expect("无冲突模型应 `Ok`");
    assert_eq!(
        clean_before,
        clean.snapshot(),
        "`Ok` 侧同样零写盘（应生成集只进返回值）"
    );
}

/// 异常（闸先于 `load_contracts`）：把某元素的 `.schema.json` 写成非法 JSON（装载必 `Err`）
/// ⇒ 返回的仍是 `ApiError::Element` 的根重复文案（等价桩证明 schema 零读盘）。
#[test]
#[allow(non_snake_case)]
fn workspace_render闸先于契约装载() {
    let temp = TempDir::new("render-gate-before-contracts");
    let (left, right) = write_duplicate_root_model(&temp, None);
    for fqn in [&left, &right] {
        let schema = paths::schema_path(temp.root(), fqn).expect("合法 FQN");
        temp.write_absolute(&schema, "{ 这不是 JSON");
        let doc = paths::contract_path(temp.root(), fqn).expect("合法 FQN");
        temp.write_absolute(&doc, &crate::api::mod_test::doc_of(fqn));
    }

    let error = workspace_render(temp.root()).expect_err("重复根先拦");
    assert!(
        matches!(error, ApiError::Element(_)),
        "错误面仍为 Element（不是 schema 类错误）：{error:?}"
    );
    assert!(
        error.message().contains("元素根重复"),
        "文案是根重复（`load_contracts` 未被读到）：{}",
        error.message()
    );
    assert!(
        !error.message().contains("接口定义"),
        "零 schema 读盘（非法 JSON 未被装载）：{}",
        error.message()
    );
}

/// 边界（结构诊断优先）：坏模型（缺祖先声明）叠加重复根 ⇒ 仍报既有结构诊断 `Err`，
/// 根唯一闸不掩盖它。
#[test]
#[allow(non_snake_case)]
fn workspace_render结构诊断优先于根唯一闸() {
    let temp = TempDir::new("render-structure-first");
    // 绕过 `declare_ancestors`：两元素同根且祖先声明缺席（orphanHierarchy）
    temp.write(
        ".dev-team/architecture/graph/model/01-test.toml",
        "[element.\"App.Auth.Token\"]\nkind = \"module\"\npath = [\"crates/shared/\"]\n\n\
         [element.\"App.Auth.Other\"]\nkind = \"module\"\npath = [\"crates/shared\"]\n",
    );

    let error = workspace_render(temp.root()).expect_err("结构错 ⇒ Err");
    assert!(matches!(error, ApiError::Element(_)), "错误面为 Element");
    assert!(
        error.message().contains("模型结构错"),
        "结构诊断仍是首因：{}",
        error.message()
    );
    assert!(
        !error.message().contains("元素根重复"),
        "根唯一闸不掩盖结构诊断：{}",
        error.message()
    );
}

/// 正向（闸不进 `elements_of`）：同重复根模型下 `api::bootstrap` 仍返回双草稿——两侧各自
/// 显式声明不同 `entry`，故入口唯一判据不介入。
#[test]
#[allow(non_snake_case)]
fn workspace_render重复根下bootstrap仍双草稿() {
    let temp = TempDir::new("render-bootstrap-unaffected");
    let (left, right) = write_duplicate_root_model(
        &temp,
        Some(("crates/shared/alpha.rs", "crates/shared/beta.rs")),
    );
    temp.write("crates/shared/alpha.rs", "pub fn alpha() {}\n");
    temp.write("crates/shared/beta.rs", "pub fn beta() {}\n");

    assert!(
        workspace_render(temp.root()).is_err(),
        "渲染面仍被闸拦下（同一模型）"
    );
    for fqn in [&left, &right] {
        let drafts = crate::api::bootstrap(temp.root(), fqn)
            .unwrap_or_else(|error| panic!("{fqn}：起草不受闸影响，实际：{error:?}"));
        assert!(!drafts.schema.is_empty(), "{fqn}：接口草稿非空");
        assert!(!drafts.doc.is_empty(), "{fqn}：文档草稿非空");
    }
}

/// 边界（空容器）：空模型与零契约冷启动 ⇒ `Ok`，应生成集与既有基线逐值相同（只有索引
/// 一份、内容非空）。
#[test]
#[allow(non_snake_case)]
fn workspace_render首启应生成集与基线相同() {
    let absent = TempDir::new("render-gate-empty-absent");
    let zero_contract = TempDir::new("render-gate-zero-contract");
    zero_contract.write_model(
        "[element.\"App.Core.Archi\"]\nkind = \"module\"\ngate = \"warn\"\n\
         path = [\"crates/core/archi/\"]\n",
    );

    for (tag, temp) in [("模型目录缺席", &absent), ("零契约", &zero_contract)] {
        let files = workspace_render(temp.root()).expect("零冲突零 Err");
        assert_eq!(files.len(), 1, "{tag}：恰一份生成物");
        assert_eq!(
            files[0].path,
            paths::index_path(temp.root()),
            "{tag}：唯一生成物是 INDEX.toml"
        );
        assert!(!files[0].content.is_empty(), "{tag}：索引内容非空");
    }
}

/// 边界（文档头与装配序，源码锚）：头注释点名两处 fail-closed 与三处不进闸；装配序为
/// `elements_of` → `duplicate_root` → `load_contracts`；闸不下沉进 `elements_of`、不上浮
/// 进 `bootstrap` / `api_ref` / `api_ref_of` / `render_all`。
#[test]
#[allow(non_snake_case)]
fn workspace_render模块文档头与装配序单点() {
    let render = include_str!("render.rs");
    assert!(
        render.contains("fail-closed 有两个来源"),
        "文档头点名两处 fail-closed 来源"
    );
    assert!(
        render.contains("三处**故意不进闸**"),
        "文档头点名三处故意不进闸"
    );
    for mentioned in ["`bootstrap`", "`api_ref`", "`render_all`"] {
        assert!(
            render.contains(mentioned),
            "文档头点名不进闸的消费面：{mentioned}"
        );
    }

    let body = body_of(render, "pub fn workspace_render");
    let take = body.find("elements_of(root)").expect("元素表取数在体内");
    let gate = body
        .find("duplicate_root(")
        .expect("根唯一闸在体内（装配序固定）");
    let contracts = body
        .find("load_contracts(root, &elements)")
        .expect("契约装载在体内");
    assert!(take < gate, "闸在 `elements_of` 之后");
    assert!(
        gate < contracts,
        "闸在 `load_contracts` 之前（不白读 schema）"
    );

    let module = include_str!("mod.rs");
    for (label, signature) in [
        ("elements_of", "fn elements_of("),
        ("bootstrap", "pub fn bootstrap("),
        ("api_ref", "pub fn api_ref("),
        ("api_ref_of", "pub fn api_ref_of("),
    ] {
        let body = body_of(module, signature);
        assert!(
            !body.contains("duplicate_root"),
            "{label} 体内零根唯一闸（闸不下沉 / 不上浮）"
        );
    }
}
