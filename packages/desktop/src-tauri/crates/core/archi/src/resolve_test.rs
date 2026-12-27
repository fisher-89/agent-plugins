//! `resolve`（坐标层）的单元测试：单文件归属 / 目录区域四类 / 空模型合法 / 三资产缺口
//! 六类 / 六处上限与 `coverage.truncated`（一律零 `Err`）/ 排除面 / 确定性，以及契约类型
//! `Resolve*` 与 `Region*` 的键形、`via` 三态与三字段互斥面。
//!
//! 零 mock：真实 std 自建 `TempDir` 模型树（真实 `graph/model/*.toml` + `models/**` 资产 +
//! 真实源码文件）+ 本仓真实语料读数锚（`resolve` 的「在盘」判定与缺口分类一旦替身化，
//! 「缺口分类」与「空模型合法」两件事就不可辨）。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::layout::{archi_config_path, archi_models_dir};
use serde_json::{json, Value};

use super::resolve::resolve;
use crate::{ResolveInput, ResolveMatch, ResolveReport};

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-resolve-test-{}-{}-{}",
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

    fn write_model(&self, _name: &str, content: &str) {
        for (fqn, body) in split_model_source(content) {
            write_element_model(&self.0, &fqn, &body);
        }
    }

    fn write_config(&self, content: &str) {
        let path = archi_config_path(&self.0);
        fs::create_dir_all(path.parent().expect("父目录")).expect("创建架构域目录失败");
        fs::write(&path, content).expect("写配置失败");
    }

    fn write_asset(&self, relative: &str, content: &str) {
        let path = archi_models_dir(&self.0).join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建资产目录失败");
        }
        fs::write(&path, content).expect("写资产文件失败");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------
// 入口包装与语料锚
// ---------------------------------------------------------------------------

fn input(files: &[&str], dirs: &[&str], elements: &[&str], include_files: bool) -> ResolveInput {
    ResolveInput {
        files: files.iter().map(|value| (*value).to_owned()).collect(),
        dirs: dirs.iter().map(|value| (*value).to_owned()).collect(),
        elements: elements.iter().map(|value| (*value).to_owned()).collect(),
        include_files,
    }
}

fn run(root: &Path, input: ResolveInput) -> Result<ResolveReport, String> {
    resolve(&root.to_string_lossy(), input)
}

fn slice(root: &Path, input: ResolveInput) -> ResolveReport {
    run(root, input).expect("坐标切片应成功")
}

/// 仓库根（`<root>/packages/desktop/src-tauri/crates/core/archi` 上溯六层）。
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(6)
        .expect("仓库根应可上溯六层")
        .to_path_buf()
}

fn assert_repo_corpus(root: &Path) {
    assert!(
        archi_models_dir(root).is_dir(),
        "本仓语料应在盘：{}",
        archi_models_dir(root).display()
    );
}

/// 递归复制目录（源 → 目标）：只建目标父目录并逐文件字节复制。
fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("创建目标目录失败");
    for entry in fs::read_dir(from).expect("读源目录失败").flatten() {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            fs::copy(&path, &target).expect("复制语料文件失败");
        }
    }
}

/// 夹具根（C13 / DD19）：临时根承载本仓模型语料副本（`.dev-team/architecture/graph/model`
/// + `models`）并写新形态 `config.json`（两键 + 成对条目 `checks: ["unfulfilledDeclaration"]`）。
///
/// 换根不换事实：本仓 `.dev-team/architecture/config.json` 按 D9 v4 零改动（旧 pair 条目
/// 在新严格解析下缺 `checks` 即 `Err`），四条读本仓根的用例因此改读这份夹具根。
fn corpus_root(tag: &str) -> TempDir {
    let source = repo_root();
    let temp = TempDir::new(tag);
    copy_dir(&archi_models_dir(&source), &archi_models_dir(temp.root()));
    copy_dir(&archi_models_dir(&source), &archi_models_dir(temp.root()));
    temp.write_config(
        "{\n  \"ignore\": [\n    { \"from\": \"Desktop.Views.Changes.Agent\", \"to\": \"Desktop.Components.Ui\", \"checks\": [\"unfulfilledDeclaration\"], \"reason\": \"该元素对仅测试文件引用（本仓测试文件跨元素引用不产生违例），非架构依赖\" }\n  ],\n  \"exclude\": [\"openspec/**\"]\n}\n",
    );
    temp
}

/// 对象键集（`serde_json` 的插入序）。
fn keys(value: &Value) -> Vec<String> {
    value
        .as_object()
        .expect("响应恒为 JSON 对象")
        .keys()
        .cloned()
        .collect()
}

fn key_set(value: &Value) -> BTreeSet<String> {
    keys(value).into_iter().collect()
}

/// 代码行（剔 `//` / `///` / `//!` 起首行）：单点与零解析断言只看代码面。
fn code_lines(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect()
}

// ---------------------------------------------------------------------------
// 合成语料
// ---------------------------------------------------------------------------

/// 四类缺口各一例的合成模型（`docs` / `schemas` / `entries` / `generated` + `paths`）。
const GAPS_MODEL: &str = concat!(
    "[element.\"App\"]\n",
    "kind = \"package\"\n",
    "path = [\"./src/app/\"]\n",
    "entry = \"./src/app/lib.rs\"\n",
    "summary = \"应用根\"\n",
    "\n",
    "[element.\"App.Core\"]\n",
    "kind = \"module\"\n",
    "path = [\"./src/core/\"]\n",
    "api = \"src/core/x.i.ts\"\n",
    "entry = \"none\"\n",
    "\n",
    "[element.\"App.Ui\"]\n",
    "kind = \"composite\"\n",
    "path = [\"./src/ui/\"]\n",
    "entry = \"none\"\n",
    "\n",
    "[element.\"App.Plain\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"App.Full\"]\n",
    "kind = \"module\"\n",
    "path = [\"./src/full/\"]\n",
    "entry = \"./src/full/mod.ts\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"App\"\n",
    "to = \"App.Core\"\n",
    "desc = \"根依赖核心\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"App.Full\"\n",
    "to = \"App.Core\"\n",
);

/// 缺口/资产夹具：`App`（有 doc 无协议 + 入口可用而协议不在盘）/ `App.Core`
/// （协议在盘无 doc）/ `App.Ui`（`composite` ⇒ 不适用）/ `App.Plain`（无 `path` 且
/// `entry` 未声明）/ `App.Full`（三资产齐备）。
fn gaps_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    temp.write_model("01-gaps.toml", GAPS_MODEL);
    temp.write("src/app/lib.rs", "pub fn root() {}\n");
    temp.write("src/core/x.ts", "export const x = 1;\n");
    temp.write("src/core/x.i.ts", "export declare function x(): void;\n");
    temp.write("src/ui/y.ts", "export const y = 1;\n");
    temp.write("src/full/mod.ts", "export const full = 1;\n");
    temp.write(
        "src/full/mod.i.ts",
        "export declare function full(): void;\n",
    );
    temp.write_asset("App.md", "# App\n\n## 职能\n\n应用根。\n");
    temp.write_asset("App/Full.md", "# App.Full\n");
    temp
}

fn element_of<'a>(report: &'a ResolveReport, fqn: &str) -> &'a crate::ResolveElement {
    report
        .elements
        .iter()
        .find(|element| element.fqn == fqn)
        .unwrap_or_else(|| panic!("{fqn} 应在 elements[] 内"))
}

/// 区域四类各一例的合成模型（`equal` / `inside` / `partial` / `containing`）。
const REGION_MODEL: &str = concat!(
    "[element.\"Q\"]\n",
    "kind = \"package\"\n",
    "path = [\"./src/q/\"]\n",
    "\n",
    "[element.\"Q.In\"]\n",
    "kind = \"module\"\n",
    "path = [\"./src/q/in/\"]\n",
    "\n",
    "[element.\"Mix\"]\n",
    "kind = \"module\"\n",
    "path = [\"./src/q/mix/\", \"./src/other/\"]\n",
    "\n",
    "[element.\"Anc\"]\n",
    "kind = \"package\"\n",
    "path = [\"./src/\"]\n",
);

fn region_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    temp.write_model("01-region.toml", REGION_MODEL);
    temp
}

/// 每类超上限（`region` 50）的合成语料。
fn many_region_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    let mut source = String::new();
    for index in 0..51 {
        source.push_str(&format!(
            "[element.\"M{index:02}\"]\nkind = \"module\"\npath = [\"./src/many/{index:02}/\"]\n\n"
        ));
    }
    temp.write_model("01-many.toml", &source);
    temp
}

/// 邻居（每侧 20 组）与源文件清单（每元素 40）双上限的合成语料：`Hub` 的整棵子树
/// （`Hub` + 21 个 `Hub.Nxx`）各有一条指向子树外 `ExtXX` 的出边 ⇒ 出向汇总组恰 21 组
/// （超 `MAX_NEIGHBORS` 一组）。
fn hub_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    let mut source =
        String::from("[element.\"Hub\"]\nkind = \"module\"\npath = [\"./src/hub/\"]\n\n");
    for index in 0..21 {
        source.push_str(&format!(
            "[element.\"Hub.N{index:02}\"]\nkind = \"module\"\n\n"
        ));
    }
    for index in 0..21 {
        source.push_str(&format!(
            "[element.\"Ext{index:02}\"]\nkind = \"module\"\n\n"
        ));
    }
    for index in 0..21 {
        source.push_str(&format!(
            "[[relation]]\nfrom = \"Hub.N{index:02}\"\nto = \"Ext{index:02}\"\n\n"
        ));
    }
    temp.write_model("01-hub.toml", &source);
    for index in 0..41 {
        temp.write(&format!("src/hub/f{index:02}.rs"), "pub fn f() {}\n");
    }
    temp
}

/// 输入上限（`files` 200 / `dirs` 50 / `elements` 100）的合成语料。
fn many_elements_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    let mut source = String::new();
    for index in 0..101 {
        source.push_str(&format!("[element.\"E{index:03}\"]\nkind = \"module\"\n\n"));
    }
    temp.write_model("01-elements.toml", &source);
    temp
}

// ---------------------------------------------------------------------------
// `resolve` · 单文件归属 / 无主 / 覆盖率
// ---------------------------------------------------------------------------

/// 正向（AC-1 / AC-3）：本仓语料下一次 `files = 2` 的切片给出归属（含无主）、`via`、
/// 命中条目、覆盖该文件的元素数，且 `coverage` 五计数与 `matches` 逐条对拍。
#[test]
fn resolve单文件归属一步到位() {
    // 合成语料（本仓模型数据仍为旧格式，按发布门控另行迁移）：归属者 + 包住它的祖先
    let temp = TempDir::new("single-file");
    temp.write_model(
        "01-model.toml",
        concat!(
            "[element.\"Backend\"]\nkind = \"package\"\n\n",
            "[element.\"Backend.Infra\"]\nkind = \"composite\"\n",
            "path = [\"packages/desktop/src-tauri/crates/infra\"]\n\n",
            "[element.\"Backend.Infra.AgentRuntime\"]\nkind = \"module\"\n",
            "path = [\"packages/desktop/src-tauri/crates/infra/agent\"]\n",
        ),
    );
    let owned = "packages/desktop/src-tauri/crates/infra/agent/src/sdk/archi_tool.rs";
    temp.write(owned, "pub fn archi_tool() {}\n");
    // 无主候选必须落在**所有** `path` 条目之外：归属是纯前缀判据，不看在盘与否，
    // 故「不存在但位于某条 `path` 内」的文件仍是该元素的有主文件。
    let orphan = "packages/desktop/scripts/new-feature.ts";
    let report = slice(temp.root(), input(&[owned, orphan], &[], &[], false));

    assert_eq!(report.matches.len(), 2, "入参两条各出一条归属事实");
    let first: &ResolveMatch = &report.matches[0];
    assert_eq!(
        first.element.as_deref(),
        Some("Backend.Infra.AgentRuntime"),
        "文件 → 模块一步到位"
    );
    assert_eq!(first.via.as_deref(), Some("path"), "命中来源是 path 前缀");
    assert_eq!(
        first.matched.as_deref(),
        Some("packages/desktop/src-tauri/crates/infra/agent"),
        "matched 是归一后的 path 条目"
    );
    assert!(first.exists, "在盘文件 exists = true");
    assert!(first.source, "`.rs` 是源码文件");
    assert!(first.excluded.is_none(), "未命中排除面");
    assert_eq!(
        first.contains_elements, 2,
        "覆盖该文件的元素数（归属者 + 包住它的祖先，按元素去重）"
    );

    let second = &report.matches[1];
    assert!(second.element.is_none(), "无主是事实（element = null）");
    assert!(second.via.is_none(), "无主零 via");
    assert!(second.matched.is_none(), "无主零 matched");
    assert!(!second.exists, "不在盘的文件 exists = false");
    assert_eq!(
        report.gaps.unowned,
        vec![orphan.to_owned()],
        "无主集合 = matches 中 element = null 的源码文件"
    );

    assert_eq!(report.coverage.files, 2, "files 是输入真值");
    assert_eq!(report.coverage.owned, 1, "有主一条");
    assert_eq!(report.coverage.unowned, 1, "无主一条");
    assert_eq!(report.coverage.excluded, 0, "零排除");
    assert_eq!(
        report.coverage.elements,
        report.elements.len() as i64,
        "出线元素数 = elements[] 长度"
    );
    assert!(!report.coverage.truncated, "未超上限 ⇒ truncated = false");
}

/// 正向（AC-4 第二例）：`src/components` 目录区域 —— `inside` 15、`partial` 恰 1 个
/// （`Desktop.Shell`，2 内 / 3 外）、`containing` 恰 1 个（`Desktop`）。
#[test]
fn resolve目录区域components部分跨界() {
    // 合成语料：15 个全在内 + `Desktop.Shell` 2 内 3 外 + `Desktop` 为 containing
    let temp = TempDir::new("region-components");
    let mut source = String::from(concat!(
        "[element.\"Desktop\"]\nkind = \"package\"\n",
        "path = [\"packages/desktop/src\"]\n\n",
        "[element.\"Desktop.Views\"]\nkind = \"composite\"\n",
        "path = [\"packages/desktop/src/views\"]\n\n",
        "[element.\"Desktop.Shell\"]\nkind = \"module\"\n",
        "path = [\"packages/desktop/src/components/a\", \"packages/desktop/src/components/b\", ",
        "\"packages/desktop/src/shell\", \"packages/desktop/src/main\", ",
        "\"packages/desktop/src/utils\"]\n\n",
    ));
    for index in 0..15 {
        source.push_str(&format!(
            "[element.\"Desktop.Views.V{index:02}\"]\nkind = \"module\"\npath = [\"packages/desktop/src/components/v{index:02}\"]\n\n"
        ));
    }
    temp.write_model("01-components.toml", &source);
    let query = "packages/desktop/src/components";
    let report = slice(temp.root(), input(&[], &[query], &[], false));

    assert_eq!(report.region.inside.len(), 15, "`src/components` 内 15 个");
    assert_eq!(report.region.partial.len(), 1, "跨区域边界的元素恰一个");
    let partial = &report.region.partial[0];
    assert_eq!(partial.fqn, "Desktop.Shell", "跨界者是 Desktop.Shell");
    assert_eq!(partial.inside_paths.len(), 2, "两条 path 在内");
    assert_eq!(partial.outside_paths.len(), 3, "三条 path 在外");
    assert_eq!(
        partial.inside_paths.len() + partial.outside_paths.len(),
        5,
        "两份清单合计为该元素的全部 path 条目"
    );
    let inside: Vec<&str> = report
        .region
        .inside
        .iter()
        .map(|entry| entry.fqn.as_str())
        .collect();
    assert!(
        !inside.contains(&"Desktop.Shell"),
        "partial 元素不出现在 inside"
    );
    assert_eq!(
        report.region.containing.len(),
        1,
        "containing 恰一个（Desktop）"
    );
    assert_eq!(report.region.containing[0].fqn, "Desktop");
}

/// 正向：模型三计数按合成语料逐项对拍（5 元素 / 4 带 path / 2 关系）。
#[test]
fn resolve模型规模三计数() {
    let temp = gaps_dir("model-counts");
    let report = slice(temp.root(), input(&[], &[], &["App"], false));
    assert_eq!(report.model.elements, 5, "合成语料 5 元素");
    assert_eq!(report.model.with_path, 4, "合成语料 4 个带 path");
    assert_eq!(report.model.relations, 2, "合成语料 2 条关系");
}

// ---------------------------------------------------------------------------
// `resolve` · 区域四类与上限
// ---------------------------------------------------------------------------

/// 边界：四类各一例、`paths` 保留条目原文、`equal` 与 `inside` 不重复计入、
/// `partial` 不与 `inside` 重叠、无 `dirs` 输入时六键恒在场且四类为空。
#[test]
fn resolve区域四类与序() {
    let temp = region_dir("region-four");
    let report = slice(temp.root(), input(&[], &["src/q"], &[], false));

    assert_eq!(report.region.equal.len(), 1, "equal 恰一例");
    assert_eq!(report.region.equal[0].fqn, "Q", "p == Q 只入 equal");
    assert_eq!(
        report.region.equal[0].paths,
        vec!["./src/q/".to_owned()],
        "paths 是命中的 path 条目原文（不是归一后的路径）"
    );
    assert_eq!(
        report.region.inside[0].fqn, "Q.In",
        "inside 恰一例且不含 equal 命中者"
    );
    assert_eq!(report.region.partial[0].fqn, "Mix", "部分在内即 partial");
    assert_eq!(
        report.region.containing[0].fqn, "Anc",
        "祖先方向即 containing"
    );
    assert!(!report.region.truncated, "四类均未超上限");
    assert_eq!(
        report.region.query,
        vec!["src/q".to_owned()],
        "query 回显归一后的目录串"
    );

    // 归一只在比较面用：非归形态入参（前导 `./` + 尾 `/`）回显同一 query，四类命中不变
    let mangled = slice(temp.root(), input(&[], &["./src/q/"], &[], false));
    assert_eq!(
        mangled.region.query, report.region.query,
        "`./src/q/` 归一后与 `src/q` 同一回显"
    );
    assert_eq!(
        mangled.region.equal[0].fqn, "Q",
        "归一只在比较面用，equal 仍命中"
    );

    // 无 dirs 输入：键恒在场、四类为空
    let empty = slice(temp.root(), input(&["src/q/in/x.ts"], &[], &[], false));
    assert!(empty.region.query.is_empty(), "无 dirs ⇒ query 空");
    assert!(empty.region.equal.is_empty(), "equal 空数组在场");
    assert!(empty.region.inside.is_empty(), "inside 空数组在场");
    assert!(empty.region.partial.is_empty(), "partial 空数组在场");
    assert!(empty.region.containing.is_empty(), "containing 空数组在场");
}

/// 边界：某类超 50 ⇒ `region.truncated = true` 且清单截断至 50（响应仍是合法 JSON，
/// 零 `Err`）。
#[test]
fn resolve区域每类上限截断() {
    let temp = many_region_dir("region-caps");
    let report = slice(temp.root(), input(&[], &["src/many"], &[], false));
    assert!(report.region.truncated, "超每类上限即留痕");
    assert_eq!(report.region.inside.len(), 50, "清单截断至上限 50");
    let fqns: Vec<&str> = report
        .region
        .inside
        .iter()
        .map(|entry| entry.fqn.as_str())
        .collect();
    let mut sorted = fqns.clone();
    sorted.sort_unstable();
    assert_eq!(fqns, sorted, "四类各自序 = FQN 字典型（零哈希序渗入）");
    assert_eq!(fqns.first(), Some(&"M00"), "截断取 FQN 序的前 50 条");
    assert_eq!(fqns.last(), Some(&"M49"), "前 50 条止于 M49");
    let value = serde_json::to_value(&report).expect("响应可序列化");
    assert!(
        value["region"]["inside"].is_array(),
        "截断后仍是合法 JSON 数组（零半截结果）"
    );
}

// ---------------------------------------------------------------------------
// `resolve` · 异常面与上限（一律零 `Err`）
// ---------------------------------------------------------------------------

/// 异常：三组坐标全空 ⇒ `Err` 点名入参与合法形态（MUST NOT 返回全量、MUST NOT 静默退化）。
#[test]
fn resolve入参三组全空即err() {
    let temp = gaps_dir("empty-input");
    let error = run(temp.root(), input(&[], &[], &[], false)).expect_err("三组全空应 Err");
    for needle in ["files", "dirs", "elements"] {
        assert!(
            error.contains(needle),
            "文案点名 {needle} 与合法形态：{error}"
        );
    }
}

/// 异常（在盘探测的边界）：`files` 入参 MUST 是 repo 相对 POSIX 路径——绝对路径 / `~` /
/// 盘符前缀 / `.` / `..` / 空段一律 `Err` 点名合法形态。`root.join(绝对路径)` 会**替换**
/// base、`..` 段会**上溯**，放行即把 `exists` 变成仓库外的任意文件存在性探测（八个 archi
/// 工具无路径参数，沙箱改写面在这一层不介入）。
#[test]
fn resolve文件入参非repo相对即err() {
    let temp = gaps_dir("file-form");
    let outside = temp
        .root()
        .parent()
        .expect("临时目录必有父目录")
        .join("archi-outside.rs");
    fs::write(&outside, "fn outer() {}\n").expect("写仓库外文件");

    for probe in [
        "../archi-outside.rs",
        "/etc/passwd",
        "C:/Windows/win.ini",
        "~/secrets.rs",
        "src/./app/lib.rs",
        "src//app/lib.rs",
        "src/app/",
        "",
    ] {
        let error = run(temp.root(), input(&[probe], &[], &[], false))
            .expect_err("非 repo 相对路径应被形态闸拒");
        assert!(
            error.contains("files 入参非法") && error.contains("repo 相对"),
            "{probe:?} 应在 Err 文案里点名参数与合法形态：{error}"
        );
    }

    // 单条非法即整次拒（形态闸不按位置放行），文案回显该条入参
    let error = run(
        temp.root(),
        input(&["src/app/lib.rs", "../archi-outside.rs"], &[], &[], false),
    )
    .expect_err("混入一条非法路径即整次拒");
    assert!(
        error.contains("../archi-outside.rs"),
        "文案回显被拒的那条入参：{error}"
    );

    // 对照臂：合法形态照常出线，在盘判定仍按 root 拼路径（仓库内文件才为真）
    let report = slice(temp.root(), input(&["src/app/lib.rs"], &[], &[], false));
    assert_eq!(report.matches[0].file, "src/app/lib.rs", "合法形态照常出线");
    assert!(report.matches[0].exists, "仓库内文件在盘");
}

/// 边界（C1 / Q-16 ①）：`elements` > 100 ⇒ **截断**而非 `Err`：`coverage.truncated = true`、
/// `elements[]` 截断至 100。
#[test]
fn resolve元素数上限截断零err() {
    let temp = many_elements_dir("many-elements");
    let all: Vec<String> = (0..101).map(|index| format!("E{index:03}")).collect();
    let report = run(
        temp.root(),
        ResolveInput {
            files: Vec::new(),
            dirs: Vec::new(),
            elements: all,
            include_files: false,
        },
    )
    .expect("元素数超限是截断，不是错误");
    assert!(report.coverage.truncated, "输入级截断的唯一载体");
    assert_eq!(report.elements.len(), 100, "elements[] 截断至上限 100");
    assert_eq!(
        report.coverage.elements, 100,
        "计数位 = 出线元素数（不受截断影响的口径）"
    );
}

/// 边界：`files` > 200 / `dirs` > 50 ⇒ `coverage.truncated = true` + 计数位仍为输入真值，
/// 六处一律零 `Err`。
#[test]
fn resolve文件与目录上限截断零err() {
    let temp = gaps_dir("input-caps");
    let files: Vec<String> = (0..201)
        .map(|index| format!("src/app/f{index:03}.rs"))
        .collect();
    let dirs: Vec<String> = (0..51)
        .map(|index| format!("src/app/d{index:02}"))
        .collect();
    let report = run(
        temp.root(),
        ResolveInput {
            files,
            dirs,
            elements: Vec::new(),
            include_files: false,
        },
    )
    .expect("输入超限是截断，不是错误");
    assert!(report.coverage.truncated, "输入级截断留痕");
    assert_eq!(report.matches.len(), 200, "matches 截断至 200");
    assert_eq!(report.coverage.files, 201, "files 是输入真值");
    assert_eq!(report.region.query.len(), 50, "query 回显截断至 50");
}

/// 边界：每元素每侧汇总组 > 20 ⇒ `neighbors.truncated = true` 且清单截断（自己的位，不借
/// `coverage`）；`includeFiles` 每元素 > 40 ⇒ 源文件清单截断至 40（字典序）**并置
/// `coverage.truncated`**——`ResolveElement` 无该位，清单级截断与输入级截断共用同一个载体。
#[test]
fn resolve邻居与源文件清单上限() {
    let temp = hub_dir("neighbor-cap");
    let report = slice(temp.root(), input(&[], &[], &["Hub"], true));
    let hub = element_of(&report, "Hub");
    assert_eq!(hub.neighbors.depends_on.len(), 20, "出向汇总组截断至 20 组");
    assert!(hub.neighbors.truncated, "邻居超限留痕");
    let files = hub
        .files
        .as_ref()
        .expect("includeFiles = true ⇒ files 非 null");
    assert_eq!(files.len(), 40, "源文件清单截断至 40");
    let mut sorted = files.clone();
    sorted.sort();
    assert_eq!(files, &sorted, "清单按字典序");
    assert!(
        report.coverage.truncated,
        "源文件清单超上限同样留痕 `coverage.truncated`（`ResolveElement` 无该位）"
    );

    // includeFiles = false ⇒ 清单恒 null（同一元素）；邻居超限有自己的位
    // （`neighbors.truncated`），不借 `coverage.truncated` 表达
    let report = slice(temp.root(), input(&[], &[], &["Hub"], false));
    let hub = element_of(&report, "Hub");
    assert!(hub.files.is_none(), "includeFiles = false 时 files 为 null");
    assert!(
        hub.neighbors.truncated,
        "邻居截断由 `neighbors.truncated` 表达"
    );
    assert!(
        !report.coverage.truncated,
        "输入级与清单级都未超限 ⇒ `coverage.truncated = false`"
    );
}

/// 边界：空模型合法（冷启动不是错误）——`model.elements = 0`、归属全 `null`、
/// `gaps.unowned` 含该文件、`region` 四类皆空而键在场。
#[test]
fn resolve空模型合法() {
    let temp = TempDir::new("empty-model");
    fs::create_dir_all(archi_models_dir(temp.root())).expect("建空模型声明目录");
    temp.write("src/cold/start.ts", "export const cold = 1;\n");
    let report = slice(temp.root(), input(&["src/cold/start.ts"], &[], &[], false));

    assert_eq!(report.model.elements, 0, "空模型零元素");
    assert_eq!(report.model.with_path, 0, "空模型零 path");
    assert_eq!(report.model.relations, 0, "空模型零关系");
    assert!(report.matches[0].element.is_none(), "归属全 null");
    assert_eq!(
        report.gaps.unowned,
        vec!["src/cold/start.ts".to_owned()],
        "无主文件进 gaps.unowned"
    );
    assert!(!report.coverage.truncated, "空模型不是截断");
    assert!(report.region.equal.is_empty(), "region 键在场且四类皆空");
    assert!(report.elements.is_empty(), "无命中元素");
}

// ---------------------------------------------------------------------------
// `resolve` · 三资产缺口与 `assets`
// ---------------------------------------------------------------------------

/// 正向：四类缺口各进自己的数组（`docs` / `schemas` / `entries` / `generated` + `paths`），
/// 与 `elements[].assets` 的在盘事实同源。
#[test]
fn resolve三资产缺口四类() {
    let temp = gaps_dir("gaps");
    let report = slice(
        temp.root(),
        input(
            &[],
            &[],
            &["App", "App.Core", "App.Full", "App.Plain", "App.Ui"],
            false,
        ),
    );
    assert_eq!(
        report.gaps.docs,
        vec!["App.Core".to_owned()],
        "协议在盘无 doc ⇒ docs"
    );
    assert_eq!(
        report.gaps.protocols,
        vec!["App".to_owned()],
        "有协议地址而协议不在盘 ⇒ protocols"
    );
    assert_eq!(
        report.gaps.paths,
        vec!["App.Plain".to_owned()],
        "package / module 缺 path ⇒ paths"
    );
    assert_eq!(
        report.gaps.entries,
        vec!["App.Plain".to_owned()],
        "entry 未声明 ⇒ entries"
    );

    let app = element_of(&report, "App");
    assert!(app.assets.applicable, "有 path 且非 composite ⇒ 适用");
    assert!(app.assets.doc.present, "文档在盘");
    assert!(!app.assets.protocol.present, "协议不在盘");
    assert_eq!(
        app.assets.doc.path.as_deref(),
        Some(".dev-team/architecture/models/App.md"),
        "文档落点按叶段派生"
    );

    let core = element_of(&report, "App.Core");
    assert!(core.assets.protocol.present, "协议在盘");
    assert!(!core.assets.doc.present, "文档不在盘");

    let full = element_of(&report, "App.Full");
    assert!(full.assets.doc.present, "三资产齐备：doc");
    assert!(full.assets.protocol.present, "三资产齐备：protocol");
    assert!(full.gaps.is_empty(), "齐备元素零缺口");
    assert_eq!(
        full.assets.protocol.path.as_deref(),
        Some("src/full/mod.i.ts"),
        "协议落点 = 入口同级 `<主干>.i.<扩展>`"
    );
}

/// 边界：`applicable = false`（`composite` / 无 `path`）时三段恒「无路径、不在盘」，
/// 且不进任何资产缺口数组；有 `path` 而 doc 缺失 ⇒ `applicable = true` 且进 `gaps.docs`。
#[test]
fn resolve资产不适用不读成缺口() {
    let temp = gaps_dir("not-applicable");
    let report = slice(
        temp.root(),
        input(&[], &[], &["App.Ui", "App.Plain"], false),
    );

    let ui = element_of(&report, "App.Ui");
    assert!(!ui.assets.applicable, "composite ⇒ 不适用");
    for asset in [&ui.assets.doc, &ui.assets.protocol] {
        assert!(asset.path.is_none(), "不适用的资产零落点");
        assert!(!asset.present, "不适用的资产恒不在盘");
    }
    assert!(ui.gaps.is_empty(), "不适用不产出任何缺口类别");

    let plain = element_of(&report, "App.Plain");
    assert!(!plain.assets.applicable, "无 path ⇒ 不适用");
    assert_eq!(
        plain.gaps,
        vec!["path".to_owned(), "entry".to_owned()],
        "自身缺口只有 path 与 entry（资产不适用即不记 doc / schema / generated）"
    );
}

// ---------------------------------------------------------------------------
// `resolve` · 零解析 / 零扫代码 / 确定性
// ---------------------------------------------------------------------------

/// 边界：**代码面**（剔注释）零 schema 正文读取、零目录递归遍历；响应内零文档正文。
#[test]
fn resolve零解析零扫代码() {
    let source = include_str!("resolve.rs");
    let code = code_lines(source);
    let count = |needle: &str| code.iter().filter(|line| line.contains(needle)).count();
    assert_eq!(
        count("read_dir"),
        0,
        "零目录递归遍历（region 是纯前缀比较）"
    );
    assert_eq!(count("read_to_string"), 0, "零 schema / 文档正文读取");
    assert_eq!(count("fs::read"), 0, "零文件正文读取");
    assert!(count("is_file") > 0, "在盘判定只用 is_file");
    assert_eq!(
        count("walk_source_files"),
        1,
        "源文件清单只有一处遍历（includeFiles 才走）"
    );
    assert_eq!(
        count("include_files.then("),
        1,
        "includeFiles = false 时零读取（清单挂在 then 分支上）"
    );

    // 响应内零文档正文：文档里放哨兵串，切片只给路径与在盘事实
    let temp = gaps_dir("no-doc-body");
    temp.write_asset("App.md", "# App\n\nSENTINEL-DOC-BODY\n");
    let report = slice(temp.root(), input(&[], &[], &["App"], false));
    let text = serde_json::to_string(&report).expect("响应可序列化");
    assert!(
        !text.contains("SENTINEL-DOC-BODY"),
        "响应内零文档正文（只给落点与在盘）"
    );
    assert!(
        !text.contains("SENTINEL-SCHEMA-BODY"),
        "响应内零 schema 正文"
    );
}

/// 边界：同输入连续两次调用逐字相等；`matches` 序 = 入参文件序、`elements` 序 = FQN 序、
/// `region` 每类 = FQN 序（零哈希序渗入）。
#[test]
fn resolve确定性与出线序() {
    let temp = gaps_dir("determinism");
    let make = || {
        input(
            &["src/app/lib.rs", "src/core/x.ts"],
            &["src"],
            &["App.Plain", "App"],
            false,
        )
    };
    let first = serde_json::to_value(slice(temp.root(), make())).expect("序列化");
    let second = serde_json::to_value(slice(temp.root(), make())).expect("序列化");
    assert_eq!(first, second, "同输入两次逐字相等");

    let report = slice(temp.root(), make());
    let files: Vec<&str> = report
        .matches
        .iter()
        .map(|entry| entry.file.as_str())
        .collect();
    assert_eq!(
        files,
        vec!["src/app/lib.rs", "src/core/x.ts"],
        "matches 序 = 入参文件序"
    );
    let fqns: Vec<&str> = report
        .elements
        .iter()
        .map(|element| element.fqn.as_str())
        .collect();
    let mut sorted = fqns.clone();
    sorted.sort_unstable();
    assert_eq!(fqns, sorted, "elements 序 = FQN 序");
}

/// 边界：排除面命中时 `excluded` 记规则原文、`coverage.excluded` 计数；非源码文件
/// `source = false` 且不入 `gaps.unowned`（`coverage.unowned` 是输入级计数，仍含它）。
#[test]
fn resolve覆盖读数与排除面() {
    let temp = gaps_dir("exclude");
    temp.write("src/legacy/a.ts", "export const legacy = 1;\n");
    temp.write_config("{\"exclude\": [\"src/legacy/**\"]}");
    let report = slice(
        temp.root(),
        input(&["src/legacy/a.ts", "README.md"], &[], &[], false),
    );

    assert_eq!(
        report.matches[0].excluded.as_deref(),
        Some("src/legacy/**"),
        "excluded 记命中的规则原文"
    );
    assert_eq!(report.coverage.excluded, 1, "排除面计数");
    assert!(report.matches[1].excluded.is_none(), "未命中排除面为 null");
    assert!(!report.matches[1].source, "README.md 不是源码文件");
    assert_eq!(
        report.gaps.unowned,
        vec!["src/legacy/a.ts".to_owned()],
        "`gaps.unowned` 只收源码文件（非源码的 README.md 不入；排除面不改变归属事实）"
    );
    assert_eq!(
        report.coverage.unowned, 2,
        "`coverage.unowned` 是输入级分类计数（`element = null` 的条目数，含非源码文件）"
    );
    assert_eq!(report.coverage.elements, report.elements.len() as i64);
}

// ---------------------------------------------------------------------------
// 契约类型：`Resolve*` / `Region*`
// ---------------------------------------------------------------------------

/// 边界：`ResolveInput` 四键齐备；单给 / 两两组合 / 三者全给均可调用；`files` 入参序即
/// 出线序。
#[test]
fn ResolveInput四键与组合可用() {
    let temp = gaps_dir("input-combos");
    let cases = [
        input(&["src/app/lib.rs"], &[], &[], false),
        input(&[], &["src/app"], &[], false),
        input(&[], &[], &["App"], false),
        input(&["src/app/lib.rs"], &["src/app"], &[], false),
        input(&["src/app/lib.rs"], &[], &["App"], false),
        input(&[], &["src/app"], &["App"], false),
        input(&["src/app/lib.rs"], &["src/app"], &["App"], false),
    ];
    for case in cases {
        let report = slice(temp.root(), case);
        assert!(!report.coverage.truncated, "单组 / 两两 / 三组全给都不截断");
    }

    let a = "src/app/lib.rs";
    let b = "src/core/x.ts";
    let report = slice(temp.root(), input(&[b, a], &[], &[], false));
    let order: Vec<&str> = report
        .matches
        .iter()
        .map(|entry| entry.file.as_str())
        .collect();
    assert_eq!(order, vec![b, a], "files 入参序即出线序");
}

/// 边界：`ResolveReport` 七键在空输入与满输入两场景下恒在场；代码面零
/// `skip_serializing_if`（字段不因空值被省）。
#[test]
fn ResolveReport七键恒在场() {
    let temp = gaps_dir("report-keys");
    let full = serde_json::to_value(slice(
        temp.root(),
        input(&["src/app/lib.rs"], &["src/app"], &["App"], true),
    ))
    .expect("序列化");
    assert_eq!(
        key_set(&full),
        [
            "model",
            "coverage",
            "matches",
            "elements",
            "assetFiles",
            "gaps",
            "region"
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<BTreeSet<String>>(),
        "七键恒在场"
    );
    let empty =
        serde_json::to_value(slice(temp.root(), input(&[], &[], &["App"], false))).expect("序列化");
    assert_eq!(key_set(&empty), key_set(&full), "空输入下键不省略");
    assert_eq!(empty["matches"], json!([]), "空输入下数组位为空数组");

    let source = include_str!("resolve.rs");
    assert_eq!(
        code_lines(source)
            .iter()
            .filter(|line| line.contains("skip_serializing_if"))
            .count(),
        0,
        "零 skip_serializing_if：投影不补默认值、不省字段"
    );
}

/// 边界：`ResolveCoverage` 六键（含 `truncated`），五计数与 `matches` / `elements` 对拍。
#[test]
fn ResolveCoverage六键与计数对拍() {
    let temp = gaps_dir("coverage-keys");
    let report = slice(
        temp.root(),
        input(&["src/app/lib.rs"], &[], &["App"], false),
    );
    let value = serde_json::to_value(&report.coverage).expect("序列化");
    assert_eq!(
        key_set(&value),
        [
            "files",
            "owned",
            "unowned",
            "excluded",
            "elements",
            "truncated"
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<BTreeSet<String>>(),
        "六键齐备"
    );
    assert_eq!(report.coverage.files, report.matches.len() as i64);
    assert_eq!(
        report.coverage.owned + report.coverage.unowned,
        report.matches.len() as i64,
        "两分类计数与 matches 逐条对拍"
    );
    assert_eq!(report.coverage.elements, report.elements.len() as i64);
    assert_eq!(value["truncated"], json!(false), "未超上限即 false");
}

/// 边界：`ResolveMatch` 八字段与 `via` 三态（`path` / `generated` / 无主）。
#[test]
fn ResolveMatch八字段与via三态() {
    let temp = gaps_dir("match-via");
    let report = slice(
        temp.root(),
        input(
            &["src/core/x.ts", "src/full/mod.i.ts", "src/nowhere/x.ts"],
            &[],
            &[],
            false,
        ),
    );
    let value = serde_json::to_value(&report.matches[0]).expect("序列化");
    assert_eq!(
        key_set(&value),
        [
            "file",
            "element",
            "via",
            "matched",
            "exists",
            "source",
            "excluded",
            "containsElements"
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<BTreeSet<String>>(),
        "八字段齐备"
    );

    let by_path = &report.matches[0];
    assert_eq!(by_path.via.as_deref(), Some("path"), "path 命中");
    assert_eq!(
        by_path.matched.as_deref(),
        Some("src/core"),
        "path 命中时 matched 是归一后的条目"
    );
    let generated = &report.matches[1];
    assert_eq!(generated.element.as_deref(), Some("App.Full"), "生成物归属");
    assert_eq!(
        generated.via.as_deref(),
        Some("generated"),
        "生成物按入口派生路径恒等命中"
    );
    assert!(
        generated.matched.is_none(),
        "生成物不经 path ⇒ matched = null"
    );
    let orphan = &report.matches[2];
    assert!(
        orphan.element.is_none() && orphan.via.is_none() && orphan.matched.is_none(),
        "无主 ⇒ 三字段皆 null"
    );
}

/// 正向：`ResolveElement` 十三字段逐项在场、`files` 只在 `includeFiles = true` 时非
/// `null`、`elements[]` 按 FQN 去重。
#[test]
fn ResolveElement十三字段与源文件开关() {
    let temp = gaps_dir("element-fields");
    let report = slice(
        temp.root(),
        input(&["src/app/lib.rs", "src/app/z.rs"], &[], &["App"], true),
    );
    assert_eq!(report.elements.len(), 1, "同一元素只出线一次（去重）");
    let value = serde_json::to_value(&report.elements[0]).expect("序列化");
    assert_eq!(
        key_set(&value),
        [
            "fqn",
            "kind",
            "summary",
            "modelFile",
            "modelLine",
            "path",
            "entry",
            "children",
            "descendants",
            "assets",
            "gaps",
            "neighbors",
            "files"
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<BTreeSet<String>>(),
        "十三字段齐备"
    );
    assert_eq!(value["kind"], json!("package"), "kind 是线格式词");
    assert_eq!(value["summary"], json!("应用根"), "summary 透传");
    assert_eq!(
        value["modelFile"],
        json!(".dev-team/architecture/models/App.toml"),
        "modelFile 精确到文件"
    );
    assert_eq!(
        report.elements[0].children,
        vec![
            "App.Core".to_owned(),
            "App.Full".to_owned(),
            "App.Plain".to_owned(),
            "App.Ui".to_owned()
        ],
        "children 是直接子元素 FQN（字典序）"
    );
    assert_eq!(report.elements[0].descendants, 4, "后代数按严格 FQN 前缀");
    assert!(
        value["files"].is_array(),
        "includeFiles = true ⇒ files 非 null"
    );

    let report = slice(temp.root(), input(&[], &[], &["App"], false));
    let value = serde_json::to_value(&report.elements[0]).expect("序列化");
    assert_eq!(value["files"], json!(null), "includeFiles = false ⇒ null");
}

/// 边界：`ResolveEntry` 三态各一例——可用入口 / `disabled` / `undeclared`；`path` 只在
/// 可用时非空。
#[test]
fn ResolveEntry三态() {
    let temp = gaps_dir("entry-states");
    let report = slice(
        temp.root(),
        input(&[], &[], &["App.Plain", "App", "App.Core"], false),
    );
    let value = serde_json::to_value(&report.elements[0].entry).expect("序列化");
    assert_eq!(
        key_set(&value),
        ["path", "absence", "problem"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<String>>(),
        "三键齐备"
    );

    let plain = element_of(&report, "App.Plain").entry.clone();
    assert!(plain.path.is_none(), "未声明 ⇒ path 为 null");
    assert_eq!(
        plain.absence.as_deref(),
        Some("undeclared"),
        "absence 是线格式词 undeclared"
    );

    let app = element_of(&report, "App").entry.clone();
    assert_eq!(
        app.path.as_deref(),
        Some("src/app/lib.rs"),
        "可用入口给路径"
    );
    assert!(app.absence.is_none(), "可用时 absence 为 null");
    assert!(app.problem.is_none(), "可用时 problem 为 null");

    let core = element_of(&report, "App.Core").entry.clone();
    assert_eq!(
        core.absence.as_deref(),
        Some("disabled"),
        "明说无入口是合法缺席"
    );
    assert!(core.problem.is_none(), "disabled 零成因");
}

/// 边界：`ResolveAssets` 四组合（适用 / 不适用 × 在盘 / 不在盘）逐例；`ResolveAsset`
/// 的「无落点」与「有落点但不在盘」两态可辨。
#[test]
fn ResolveAssets四组合与ResolveAsset两态() {
    let temp = gaps_dir("assets-combos");
    let report = slice(
        temp.root(),
        input(
            &[],
            &[],
            &["App.Plain", "App", "App.Core", "App.Full", "App.Ui"],
            false,
        ),
    );
    let value = serde_json::to_value(&report.elements[0].assets).expect("序列化");
    assert_eq!(
        key_set(&value),
        ["applicable", "doc", "protocol"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<String>>(),
        "三键齐备"
    );
    assert_eq!(
        key_set(&value["doc"]),
        ["path", "present"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<String>>(),
        "ResolveAsset 两键"
    );

    // (applicable=false, present=false) / (true, true) / (true, false) / (false 段零落点)
    let ui = &element_of(&report, "App.Ui").assets;
    assert!(!ui.applicable && !ui.doc.present && ui.doc.path.is_none());
    let full = &element_of(&report, "App.Full").assets;
    assert!(full.applicable && full.doc.present, "组合 (true, true)");
    let app = &element_of(&report, "App").assets;
    assert!(
        app.applicable && !app.protocol.present,
        "组合 (true, false)"
    );
    assert!(
        app.protocol.path.is_some(),
        "有落点但不在盘：path 仍给派生串"
    );
    assert!(
        ui.doc.path.is_none(),
        "无落点（不适用）：path 为 null——与「有落点但不在盘」是两件事"
    );
}

/// 正向：`ResolveAssetFiles` 四列各出 `ResolveAssetFile`、`model` 列恒在场（每元素一条）、
/// 零资产元素只在 `model` 列出现。
#[test]
fn ResolveAssetFiles四列与落点三键() {
    let temp = gaps_dir("asset-files");
    let report = slice(temp.root(), input(&[], &[], &["App.Ui", "App.Full"], false));
    let value = serde_json::to_value(&report.asset_files).expect("序列化");
    assert_eq!(
        key_set(&value),
        ["model", "doc", "protocol"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<String>>(),
        "四列齐备"
    );
    assert_eq!(
        report.asset_files.model.len(),
        report.elements.len(),
        "model 列每条被查元素一条"
    );
    let ui_in_other_columns = report
        .asset_files
        .doc
        .iter()
        .chain(report.asset_files.protocol.iter())
        .any(|file| file.element == "App.Ui");
    assert!(!ui_in_other_columns, "零资产元素在三资产列零条目");

    let entry = &report.asset_files.protocol[0];
    let value = serde_json::to_value(entry).expect("序列化");
    assert_eq!(
        key_set(&value),
        ["element", "path", "present"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<String>>(),
        "ResolveAssetFile 三键"
    );
    assert_eq!(entry.element, "App.Full", "element 是拥有该落点的 FQN");
    assert!(entry.present, "在盘照实");
}

/// 边界：`ResolveGaps` 六数组键恒在场、空则 `[]`。
#[test]
fn ResolveGaps六数组键恒在场() {
    let temp = gaps_dir("gap-keys");
    let report = slice(temp.root(), input(&[], &[], &["App.Full"], false));
    let value = serde_json::to_value(&report.gaps).expect("序列化");
    assert_eq!(
        key_set(&value),
        ["unowned", "paths", "entries", "docs", "protocols"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<String>>(),
        "五数组键恒在场"
    );
    for key in keys(&value) {
        assert_eq!(value[key.as_str()], json!([]), "零缺口即空数组：{key}");
    }
}

/// 边界：`ResolveNeighbors` 三键与 `ResolveNeighbor` 两键；出 / 入同形；`description`
/// 缺席按 `null`（零占位符拼接）。
#[test]
fn ResolveNeighbors键形与邻居序() {
    let temp = gaps_dir("neighbor-keys");
    let report = slice(temp.root(), input(&[], &[], &["App.Core"], false));
    let core = element_of(&report, "App.Core");
    let value = serde_json::to_value(&core.neighbors).expect("序列化");
    assert_eq!(
        key_set(&value),
        ["dependsOn", "dependedBy", "truncated"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<String>>(),
        "三键齐备"
    );
    assert!(
        core.neighbors.depends_on.is_empty(),
        "App.Core 无出向汇总组"
    );
    let depended_by: Vec<&str> = core
        .neighbors
        .depended_by
        .iter()
        .map(|neighbor| neighbor.target.as_str())
        .collect();
    assert_eq!(
        depended_by,
        vec!["App", "App.Full"],
        "入向汇总组按对端字典序"
    );
    let neighbor = &core.neighbors.depended_by[0];
    let value = serde_json::to_value(neighbor).expect("序列化");
    assert_eq!(
        key_set(&value),
        ["target", "description"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<String>>(),
        "两键齐备"
    );
    assert_eq!(
        neighbor.description.as_deref(),
        Some("[App -> App.Core]\n 根依赖核心\n"),
        "description 为贡献子边拼接串"
    );
    assert_eq!(
        core.neighbors.depended_by[1].description.as_deref(),
        Some("[App.Full -> App.Core]\n"),
        "无 desc 的子边仍带头行（正文行可缺）"
    );
}

/// 边界：`ResolveRegion` 六键、`RegionEntry` 三键、`RegionPartial` 三键。
#[test]
fn ResolveRegion与两个区域类型键形() {
    let temp = region_dir("region-keys");
    let report = slice(temp.root(), input(&[], &["src/q"], &[], false));
    let value = serde_json::to_value(&report.region).expect("序列化");
    assert_eq!(
        key_set(&value),
        [
            "query",
            "equal",
            "inside",
            "partial",
            "containing",
            "truncated"
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<BTreeSet<String>>(),
        "六键恒在场"
    );
    let entry = serde_json::to_value(&report.region.equal[0]).expect("序列化");
    assert_eq!(
        key_set(&entry),
        ["fqn", "paths", "children"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<String>>(),
        "RegionEntry 三键"
    );
    assert_eq!(
        report.region.equal[0].children, 1,
        "children 是直接子元素数"
    );
    let partial = serde_json::to_value(&report.region.partial[0]).expect("序列化");
    assert_eq!(
        key_set(&partial),
        ["fqn", "insidePaths", "outsidePaths"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<String>>(),
        "RegionPartial 三键"
    );
}

// ---------------------------------------------------------------------------
// 本变更（AC-1）：`load_config` 调用点随动（入口 `&str` 根 + `known` 切片）
// ---------------------------------------------------------------------------

/// 回归（AC-1）：`resolve` 把入口 `&str` 根与模型内 `known` 全集传给 `load_config`——
/// 合法单元素条目（锚点是模型内 FQN）照常解析、行为与无配置逐字相同；锚点不在模型内
/// 即配置 `Err`（`known` 切片确实按模型全集传了）。
#[test]
fn load_config调用点传str根与known切片() {
    let temp = gaps_dir("resolve-config-known");
    temp.write_config(
        "{ \"ignore\": [{ \"element\": \"App.Core\", \"checks\": [\"noPath\"], \"reason\": \"存量\" }] }",
    );
    let report = slice(temp.root(), input(&["src/core/x.ts"], &[], &[], false));
    assert_eq!(report.matches.len(), 1, "看护配置合法 ⇒ 坐标切片照常成功");
    assert_eq!(
        report.matches[0].element.as_deref(),
        Some("App.Core"),
        "归属不受 `ignore` 影响（豁免只关判据报告）"
    );

    let ghost = gaps_dir("resolve-config-ghost");
    ghost.write_config(
        "{ \"ignore\": [{ \"element\": \"App.Ghost\", \"checks\": [\"noPath\"], \"reason\": \"存量\" }] }",
    );
    let error = run(ghost.root(), input(&["src/core/x.ts"], &[], &[], false))
        .expect_err("锚点不在模型内 ⇒ known 比对失败即 Err");
    assert!(
        error.contains("App.Ghost") && error.contains("不是模型内元素 FQN"),
        "文案点名该 FQN：{error}"
    );

    let source = include_str!("resolve.rs");
    let code: Vec<&str> = code_lines(source);
    assert!(
        code.iter()
            .any(|line| line.contains("crate::drift::config::load_config(config_root, &known)")),
        "调用点传入口 `&str` 根与 `known` 切片（`resolve` 签名零改动）"
    );
    assert!(
        code.iter()
            .any(|line| line.contains("pub fn resolve(root: &str, input: ResolveInput)")),
        "`resolve` 公开签名与本批前逐字相同"
    );
}

/// 把一份（可能多元素、含 `[[relation]]`）的模型源拆成 `(FQN, 该元素文件全文)` 清单
/// ——「每元素一份 toml」形态（关系归其 `from` 元素的文件）。
fn split_model_source(content: &str) -> Vec<(String, String)> {
    let mut elements: Vec<(String, String)> = Vec::new();
    let mut relations: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut current_relation: Option<(String, String)> = None;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("[element.") {
            let Some(fqn) = rest
                .trim_start_matches('"')
                .split('"')
                .next()
                .map(str::to_owned)
            else {
                continue;
            };
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            let body = format!("[element.\"{fqn}\"]\n");
            current = Some((fqn, body));
            continue;
        }
        if trimmed == "[[relation]]" {
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            current_relation = Some((String::new(), String::from("[[relation]]\n")));
            continue;
        }
        if let Some((_, body)) = current.as_mut() {
            body.push_str(line);
            body.push('\n');
        } else if let Some((from, body)) = current_relation.as_mut() {
            if let Some(rest) = trimmed.strip_prefix("from = ") {
                from.push_str(rest.trim_matches('"'));
            }
            body.push_str(line);
            body.push('\n');
        }
    }
    if let Some(done) = current.take() {
        elements.push(done);
    }
    if let Some(done) = current_relation.take() {
        relations.push(done);
    }
    for (from, body) in relations {
        if let Some((_, element_body)) = elements.iter_mut().find(|(fqn, _)| *fqn == from) {
            element_body.push('\n');
            element_body.push_str(&body);
        }
    }
    elements
}

/// 按 FQN 落一份元素模型文件（`<archi_models_dir>/<段链去叶段>/<叶段>.toml`）。
fn write_element_model(root: &Path, fqn: &str, body: &str) {
    let segments: Vec<&str> = fqn.split('.').collect();
    let leaf = segments.last().copied().unwrap_or(fqn);
    let mut dir = foundation::layout::archi_models_dir(root);
    for segment in &segments[..segments.len().saturating_sub(1)] {
        dir = dir.join(segment);
    }
    std::fs::create_dir_all(&dir).expect("创建模型分段目录失败");
    std::fs::write(dir.join(format!("{leaf}.toml")), body).expect("写模型文件失败");
}
