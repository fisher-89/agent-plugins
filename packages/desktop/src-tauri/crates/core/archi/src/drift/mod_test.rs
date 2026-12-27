//! `drift`（判定单点）的单元测试：模型读取 → 看护配置 → 扫描 → 对账 → 定级 → 契约判据
//! 装配 → `status` 推导 → 报告装配，以及 `CheckError::message` 的封闭四值文案。
//!
//! 零 mock：真实 tempdir 落模型 / 协议 / 源文件 / 配置（判定链路的输入事实即被测语义），
//! 真实 `dto::graph_view` 与真实两套解析器；时钟与摘要只断言形态。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::cancel::CancelFlag;

use super::report::{ApiFindingSeverity, ArchiApiFindingKind, ArchiCheckStatus, ArchiDriftKind};
use super::{
    api_buckets, api_buckets_by_kind, assets_hash, check, edge_used_for, occurrences_of,
    CheckError, CheckInput, Report,
};
use crate::scan::DependencyEdge;

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-drift-test-{}-{}-{}",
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

    fn write(&self, relative: &str, content: &str) -> PathBuf {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录失败");
        }
        fs::write(&path, content).expect("写文件失败");
        path
    }

    /// 落模型：把夹具源**按元素拆分**为每元素一份
    /// `<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`（关系归其 `from` 元素的文件）
    /// ——「文件即身份」形态。调用点的源文本形态零改。
    fn write_model(&self, content: &str) {
        for (fqn, body) in split_model_source(content) {
            let segments: Vec<&str> = fqn.split('.').collect();
            let leaf = segments.last().copied().unwrap_or(fqn.as_str());
            let mut path = String::from(".dev-team/architecture/models");
            for segment in &segments[..segments.len().saturating_sub(1)] {
                path.push('/');
                path.push_str(segment);
            }
            path.push('/');
            path.push_str(leaf);
            path.push_str(".toml");
            self.write(&path, &body);
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 把一份（可能多元素的）模型源拆成 `(FQN, 该元素文件全文)` 清单：元素表归属自身，关系
/// 条目归属其 `from` 元素（出边住 `from` 自己的文件）。
fn split_model_source(content: &str) -> Vec<(String, String)> {
    let mut elements: Vec<(String, String)> = Vec::new();
    let mut relations: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut current_relation: Option<(String, String)> = None;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("[element.\"") {
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            let fqn = rest.split('"').next().unwrap_or_default().to_owned();
            let mut body = String::from("[element.\"");
            body.push_str(&fqn);
            body.push_str("\"]\n");
            current = Some((fqn, body));
            continue;
        }
        if trimmed == "[[relation]]" {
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
            if let Some(rest) = trimmed.strip_prefix("from = \"") {
                from.push_str(rest.split('"').next().unwrap_or_default());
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

/// 单元素夹具源（`App.Alpha` / `App.Beta` 与其改值版）。
const ELEMENT_ALPHA: &str = "[element.\"App.Alpha\"]\nkind = \"module\"\n";
const ELEMENT_ALPHA_X: &str = "[element.\"App.Alpha\"]\nkind = \"module\"\nsummary = \"改过\"\n";
const ELEMENT_BETA: &str = "[element.\"App.Beta\"]\nkind = \"module\"\n";
const ELEMENT_BETA_X: &str = "[element.\"App.Beta\"]\nkind = \"module\"\nsummary = \"改过\"\n";

/// 判定入口（全仓口径）。
fn run(root: &Path) -> Report {
    check(CheckInput {
        root,
        change: Some("case"),
        cancel: CancelFlag::never(),
    })
    .expect("判定应成功")
}

/// 取某一漂移 kind 的条目数（`errors` 与 `warnings` 合并计数）。
fn count_kind(report: &Report, kind: ArchiDriftKind) -> usize {
    report
        .errors
        .iter()
        .chain(report.warnings.iter())
        .filter(|entry| entry.kind == kind)
        .count()
}

// ---------------------------------------------------------------------------
// 空模型 / 报告形状
// ---------------------------------------------------------------------------

/// 正向：模型目录缺席或零个 `*.toml` ⇒ `skipped`（与「有模型且干净 = clean」在门禁语义
/// 上相反）；`passed()` 为真、零判据。
#[test]
fn 空模型判skipped() {
    let temp = TempDir::new("empty-model");
    let report = run(temp.root());
    assert_eq!(report.status, ArchiCheckStatus::Skipped, "无模型 ⇒ skipped");
    assert!(report.passed(), "skipped 不阻断门禁");
    assert!(report.api_findings.is_empty(), "零判据");
    assert_eq!(report.version, 5, "报告结构版本 5");
    assert!(
        report.model_hash.starts_with("sha256:"),
        "模型哈希带前缀：{}",
        report.model_hash
    );
}

/// 正向：有模型时 `model` 面给出元素 / 关系计数与结构诊断槽；`scan` 面给文件清单；
/// `status` 与 `passed()` 同源（`status == errors ⟺ !passed()`）。
#[test]
fn 报告形状与status同源() {
    let temp = TempDir::new("report-shape");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\nentry = \"none\"\npath = [\"./src/\"]\n\n\
         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"src/core/lib.rs\"\n\
         path = [\"./src/core/\"]\n",
    );
    temp.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }\n",
    );
    temp.write(
        "src/core/lib.i.rs",
        "pub trait Ops { fn load(&self) -> String; }\n",
    );

    let report = run(temp.root());
    assert_eq!(report.model.elements, 2, "两元素入表");
    assert!(report.model.structural_errors.is_empty(), "零结构错");
    assert_eq!(
        report.scan.scanned_files, 2,
        "扫描文件数（实现入口 + 协议）：{:?}",
        report.scan
    );
    assert_eq!(
        report.status == ArchiCheckStatus::Errors,
        !report.passed(),
        "`status == errors ⟺ !passed()`"
    );
}

// ---------------------------------------------------------------------------
// apiWithoutPath：换锚到协议地址
// ---------------------------------------------------------------------------

/// 正向（D-11 可达性）：`apiWithoutPath` 的两条判据是「元素**有协议地址** ∧ `path` 空」
/// ——装载期 I4 的落位判据以 `path` 非空为前置，故该形态装载放行、进得到漂移面：`model.
/// warnings` 恰一条 `apiWithoutPath`（occurrence = 协议地址 + `line = 0`），与 `noPath`
/// 并列产出；`path` 空元素不进 12 判据（零 `apiFindings`），`passed = true`、`status`
/// 不受该条目影响（推导序不变——`model.warnings` 不入 `derive_status` 的入参，与 `noPath`
/// 同档；`desktop-archi-drift` 的「MUST NOT 影响 `passed` 与 `status`」句为准）。
#[test]
fn apiWithoutPath换锚协议地址() {
    let temp = TempDir::new("api-without-path");
    temp.write_model(
        "[element.\"App\"]
kind = \"composite\"

         [element.\"App.Core\"]
kind = \"module\"
api = \"src/core/lib.i.rs\"
         entry = \"none\"
",
    );
    temp.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }
",
    );

    let report = run(temp.root());
    assert!(
        report.model.structural_errors.is_empty(),
        "空 `path` 不再停摆：{:?}",
        report.model.structural_errors
    );
    assert_eq!(report.model.elements, 2, "两元素入表");
    let entries: Vec<_> = report
        .model
        .warnings
        .iter()
        .filter(|entry| entry.kind == ArchiDriftKind::ApiWithoutPath)
        .collect();
    assert_eq!(entries.len(), 1, "恰一条 `apiWithoutPath`：{entries:?}");
    let entry = entries[0];
    assert_eq!(entry.from.as_deref(), Some("App.Core"), "点名元素 FQN");
    for needle in ["不在判据射程", "从未被读取"] {
        assert!(
            entry.message.contains(needle),
            "message 应点名 `{needle}`：{}",
            entry.message
        );
    }
    assert_eq!(
        entry.occurrences.len(),
        1,
        "命中点恰一条：{:?}",
        entry.occurrences
    );
    assert_eq!(entry.occurrences[0].file, "src/core/lib.i.rs", "协议地址");
    assert_eq!(entry.occurrences[0].line, 0, "path 类条目恒 `line = 0`");
    assert!(
        report
            .model
            .warnings
            .iter()
            .any(|warning| warning.kind == ArchiDriftKind::NoPath),
        "`apiWithoutPath` 与 `noPath` 并列产出（module 需要 path）"
    );
    assert!(
        report
            .errors
            .iter()
            .all(|entry| entry.kind != ArchiDriftKind::ApiWithoutPath),
        "`apiWithoutPath` 恒 warn（不进 errors）"
    );
    assert!(
        report.api_findings.is_empty(),
        "`path` 空元素不进 12 判据：{:?}",
        report.api_findings
    );
    assert!(report.passed(), "warn 不进 `passed`");
    assert!(
        report.status != ArchiCheckStatus::Errors,
        "条目不影响 `status`（推导序不变）：{:?}",
        report.status
    );
}

/// 边界（D-11）：`composite` 不需要 `path` ⇒ 空 `path` + 协议地址时 `apiWithoutPath`
/// 是 `model.warnings` 的唯一一条；无协议地址（`api = "none"` / `entry = "none"`）⇒ 零
/// `apiWithoutPath`（判据两条缺一不可）。
#[test]
fn apiWithoutPath与noPath分档且无地址零条() {
    let temp = TempDir::new("api-without-path-composite");
    temp.write_model(
        "[element.\"App\"]
kind = \"composite\"

         [element.\"App.Layer\"]
kind = \"composite\"
api = \"src/layer/lib.i.rs\"
",
    );
    let report = run(temp.root());
    assert!(
        report.model.structural_errors.is_empty(),
        "空 `path` 装载放行：{:?}",
        report.model.structural_errors
    );
    assert_eq!(
        report.model.warnings.len(),
        1,
        "composite 豁免 `noPath` ⇒ 恰一条：{:?}",
        report.model.warnings
    );
    assert_eq!(
        report.model.warnings[0].kind,
        ArchiDriftKind::ApiWithoutPath,
        "唯一一条是 `apiWithoutPath`"
    );

    for (tag, api_line) in [
        ("none", "api = \"none\"\n"),
        ("absent", "entry = \"none\"\n"),
    ] {
        let temp = TempDir::new(&format!("api-without-path-{tag}"));
        temp.write_model(&format!(
            "[element.\"App\"]\nkind = \"composite\"\n\n         [element.\"App.Blank\"]\nkind = \"composite\"\n{api_line}"
        ));
        let report = run(temp.root());
        assert!(
            report
                .model
                .warnings
                .iter()
                .all(|entry| entry.kind != ArchiDriftKind::ApiWithoutPath),
            "{tag}：无协议地址 ⇒ 零 `apiWithoutPath`：{:?}",
            report.model.warnings
        );
    }
}

// ---------------------------------------------------------------------------
// 契约判据装配：apiFindings 并列槽位
// ---------------------------------------------------------------------------

/// 正向：协议与实现齐备的干净元素 ⇒ 零 `apiFindings`（`docMissing` 仍需文档在盘——
/// 文档缺席只报 `docMissing` 一条 warn 档）。
#[test]
fn apiFindings由api_check装配() {
    let temp = TempDir::new("api-findings");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"src/core/lib.rs\"\n\
         path = [\"./src/core/\"]\n",
    );
    temp.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }\n",
    );
    temp.write(
        "src/core/lib.i.rs",
        "pub trait Ops { fn load(&self) -> String; }\nimpl Ops for () { fn load(&self) -> String { super::load() } }\n",
    );
    temp.write(".dev-team/architecture/models/App/Core.md", "# Core\n");

    let report = run(temp.root());
    let missing_doc: Vec<_> = report
        .api_findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::DocMissing)
        .collect();
    assert!(
        missing_doc.is_empty(),
        "文档在盘 ⇒ 零 `docMissing`：{missing_doc:?}"
    );
}

/// 异常（语法错停摆）：协议文件语法坏 ⇒ `CheckError::Syntax`（判定不产出报告）。
#[test]
fn 协议语法错判Syntax() {
    let temp = TempDir::new("syntax");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"src/core/lib.rs\"\n\
         path = [\"./src/core/\"]\n",
    );
    temp.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }\n",
    );
    temp.write("src/core/lib.i.rs", "pub trait Ops {\n");

    let error = check(CheckInput {
        root: temp.root(),
        change: Some("case"),
        cancel: CancelFlag::never(),
    })
    .expect_err("协议语法坏 ⇒ Err");
    assert!(
        matches!(error, CheckError::Syntax(_)),
        "语法错归 `CheckError::Syntax`：{error:?}"
    );
    assert!(
        error.message().contains("语法"),
        "文案点明语法错：{}",
        error.message()
    );
}

/// 异常（配置语法错）：架构域配置 JSON 坏 ⇒ `CheckError::Syntax`；`message()` 透传内层。
#[test]
fn 配置语法错判Syntax且message透传() {
    let temp = TempDir::new("config-syntax");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"none\"\n\
         path = [\"./src/core/\"]\n",
    );
    temp.write(".dev-team/architecture/config.json", "{ not json");

    let error = check(CheckInput {
        root: temp.root(),
        change: None,
        cancel: CancelFlag::never(),
    })
    .expect_err("配置语法坏 ⇒ Err");
    assert!(
        matches!(error, CheckError::Syntax(_)),
        "配置语法错归 Syntax：{error:?}"
    );
    assert!(
        error.message().contains("JSON") || error.message().contains("配置"),
        "`message()` 透传内层文案：{}",
        error.message()
    );
}

/// 边界（错误面封闭四值）：`CheckError::message()` 的 `Stopped` 是固定文案，其余三值
/// 透传内层。
#[test]
fn 错误面四值与文案() {
    assert_eq!(CheckError::Stopped.message(), "检查已取消");
    assert_eq!(
        CheckError::Config("配置坏了".to_owned()).message(),
        "配置坏了"
    );
    assert_eq!(
        CheckError::Scan("扫描坏了".to_owned()).message(),
        "扫描坏了"
    );
    assert_eq!(
        CheckError::Syntax("语法坏了".to_owned()).message(),
        "语法坏了"
    );
}

// ---------------------------------------------------------------------------
// 名字级两桶与 occurrences 聚合
// ---------------------------------------------------------------------------

/// 正向：`api_buckets` 两桶互斥且并集为 declared；`api_buckets_by_kind` 只分名字不判
/// 可空；两份同源（同一输入同值）。
#[test]
fn api_buckets名字级两桶() {
    let declared: Vec<String> = ["load", "save", "Thing"]
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let used: Vec<String> = ["load", "missing"]
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    let (undeclared, unused) = api_buckets(&declared, &used);
    assert_eq!(undeclared, vec!["missing".to_owned()], "未声明桶");
    assert_eq!(
        unused,
        vec!["Thing".to_owned(), "save".to_owned()],
        "未用桶（字典序）"
    );

    let kinds = api_buckets_by_kind(&declared, &[], &used, &[]);
    assert_eq!(kinds.undeclared_apis, undeclared, "两入口同源（未声明桶）");
    assert_eq!(kinds.unused_apis, unused, "两入口同源（未用桶）");
    assert!(
        kinds.undeclared_types.is_empty() && kinds.unused_types.is_empty(),
        "空类型名单两桶皆空"
    );
}

/// 一条跨元素依赖事实夹具（`import` 形态）。
fn edge(from: &str, to: &str, names: &[&str], line: u32) -> DependencyEdge {
    DependencyEdge {
        from: from.to_owned(),
        to: to.to_owned(),
        file: "src/consumer/index.ts".to_owned(),
        line,
        specifier: "crate::core::auth::_api".to_owned(),
        type_only: false,
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        type_names: Vec::new(),
        name_blind: false,
        reexport: false,
    }
}

/// 正向：`occurrences_of` 逐事实一条并按 `(file, line)` 升序（`specifier` 原样进来、
/// `type_only` 只标注不豁免）；`edge_used_for` 按名字种类分册（值 / 类型 / 不可枚举）。
#[test]
fn occurrences排序与edge_used_for分册() {
    let late = edge("App.Billing", "App.Auth", &["load"], 12);
    let early = edge("App.Billing", "App.Auth", &["load"], 3);
    let mut typed = edge("App.Billing", "App.Auth", &["Thing"], 5);
    typed.type_names = vec!["Thing".to_owned()];
    let mut blind = edge("App.Billing", "App.Auth", &[], 7);
    blind.name_blind = true;

    let edges = [late.clone(), early.clone(), typed.clone(), blind.clone()];
    let refs: Vec<&DependencyEdge> = edges.iter().collect();
    let occurrences = occurrences_of(&refs);
    assert_eq!(occurrences.len(), 4, "逐事实一条");
    assert_eq!(
        occurrences.iter().map(|item| item.line).collect::<Vec<_>>(),
        vec![3, 5, 7, 12],
        "按 (file, line) 升序"
    );
    assert_eq!(
        occurrences[0].specifier.as_deref(),
        Some("crate::core::auth::_api"),
        "specifier 原样进来"
    );

    let kinds = edge_used_for(&refs);
    assert!(kinds.apis.contains(&"load".to_owned()), "值名字进 apis");
    assert!(
        kinds.types.contains(&"Thing".to_owned()),
        "类型名字进 types"
    );
    assert!(
        !kinds.apis.contains(&"Thing".to_owned()),
        "类型名字不进 apis"
    );
    assert!(kinds.name_blind, "不可枚举事实留痕");
}

/// 正向（`api_check` 一次装配）：`api_findings` 是有序稳定数组（同输入两次判定同值），
/// 且 `passed()` 对 `error` 档判据敏感（任一 error 档即假）。
#[test]
fn apiFindings稳定序与passed判据() {
    let temp = TempDir::new("api-findings-order");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"src/core/lib.rs\"\n\
         path = [\"./src/core/\"]\n",
    );
    temp.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }\n",
    );
    temp.write(
        "src/core/lib.i.rs",
        "pub trait Ops { fn load(&self) -> String; fn save(&self) -> String; }\n",
    );

    let first = run(temp.root());
    let second = run(temp.root());
    let kinds = |report: &Report| -> Vec<String> {
        report
            .api_findings
            .iter()
            .map(|finding| finding.kind.as_str().to_owned())
            .collect()
    };
    assert_eq!(kinds(&first), kinds(&second), "同一输入两次判定同值");

    let unfulfilled: Vec<_> = first
        .api_findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::ApiUnfulfilled)
        .collect();
    assert!(
        !unfulfilled.is_empty(),
        "协议有 `save`、实现无 ⇒ `apiUnfulfilled` 一条：{:?}",
        kinds(&first)
    );
    assert!(
        unfulfilled
            .iter()
            .any(|finding| finding.tier == ApiFindingSeverity::Error),
        "有代码的元素 ⇒ P3 两档走 error"
    );
    assert!(!first.passed(), "error 档判据打断 `passed()`");
    assert_eq!(
        first.status,
        ArchiCheckStatus::Errors,
        "`status` 同源抬到 errors"
    );
}

/// 边界（词表封闭）：漂移词表恰十值，接口判据词表恰十二值。
#[test]
fn 词表封闭十值与十二值() {
    assert_eq!(ArchiDriftKind::ALL.len(), 10, "漂移词表十值");
    assert_eq!(ArchiApiFindingKind::ALL.len(), 12, "接口判据词表十二值");
    assert_eq!(count_kind(&run(Path::new("")), ArchiDriftKind::NoPath), 0);
}

/// 边界（AC-9 换源）：旧 `.schema.json` 不再是判定输入——契约目录放坏 JSON 不触发
/// `CheckError::Syntax`，检查照常产出报告且零结构错。
#[test]
fn 旧schema坏json不触发Syntax() {
    let temp = TempDir::new("schema-dead");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\nentry = \"none\"\npath = [\"./src/\"]\n\n\
         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"src/core/lib.rs\"\n\
         path = [\"./src/core/\"]\n",
    );
    temp.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }\n",
    );
    temp.write(
        ".dev-team/architecture/models/App/Core.schema.json",
        "{ not json",
    );
    temp.write(
        ".dev-team/architecture/models/Archi.schema.json",
        "{ not json",
    );

    let report = run(temp.root());
    assert_eq!(report.version, 5, "检查照常产出报告");
    assert!(
        report.model.structural_errors.is_empty(),
        "旧 schema 坏 JSON 不产生结构诊断：{:?}",
        report.model.structural_errors
    );
    assert_ne!(
        report.status,
        ArchiCheckStatus::Skipped,
        "模型在盘 ⇒ 判定非 skipped"
    );
}

// ===========================================================================
// 本变更（C5 / AC-8）：`model_files` / `model_hash` / `assets_hash` 覆盖面换 `models/**`
// ===========================================================================

/// 正向：`assets_hash` 覆盖面含三类资产——改任一 `models/**/*.toml` / `.md` /
/// `.schema.json` 一字节即变；未改两次调用逐字相同。
#[test]
fn 资产哈希覆盖模型与文档与接口三类() {
    let temp = TempDir::new("assets-hash-cover");
    temp.write(
        ".dev-team/architecture/models/App/Alpha.toml",
        ELEMENT_ALPHA,
    );
    temp.write(
        ".dev-team/architecture/models/App/Alpha.md",
        "# App.Alpha\n",
    );
    temp.write(
        ".dev-team/architecture/models/App/Alpha.schema.json",
        "{\"$schema\": \"http://json-schema.org/draft-07/schema#\"}\n",
    );

    let baseline = assets_hash(temp.root());
    assert!(
        baseline.starts_with("sha256:"),
        "摘要形态 sha256:<hex>：{baseline}"
    );
    assert_eq!(assets_hash(temp.root()), baseline, "未改两次调用逐字相同");

    // 改任一 .toml → 变
    temp.write(
        ".dev-team/architecture/models/App/Alpha.toml",
        ELEMENT_ALPHA_X,
    );
    let after_toml = assets_hash(temp.root());
    assert_ne!(after_toml, baseline, "改模型 toml 一字节即变");

    // 改任一 .md → 变
    temp.write(
        ".dev-team/architecture/models/App/Alpha.md",
        "# App.Alpha\n\n正文\n",
    );
    let after_md = assets_hash(temp.root());
    assert_ne!(after_md, after_toml, "改文档 md 即变");

    // 改任一 .schema.json → 变
    temp.write(
        ".dev-team/architecture/models/App/Alpha.schema.json",
        "{\"$schema\": \"http://json-schema.org/draft-07/schema#\", \"title\": \"x\"}\n",
    );
    let after_schema = assets_hash(temp.root());
    assert_ne!(after_schema, after_md, "改接口 schema.json 即变");
}

/// 边界：只改 md 不动 toml → 报告 `modelHash` 不变、`assets_hash` 变；`assets_hash` 不被
/// 写进报告、不取代 `modelHash`。
#[test]
fn 资产哈希与模型哈希分工() {
    let temp = TempDir::new("assets-vs-model-hash");
    temp.write(
        ".dev-team/architecture/models/App/Alpha.toml",
        ELEMENT_ALPHA,
    );
    temp.write(
        ".dev-team/architecture/models/App/Alpha.md",
        "# App.Alpha\n",
    );

    let before_report = run(temp.root());
    let before_assets = assets_hash(temp.root());

    temp.write(
        ".dev-team/architecture/models/App/Alpha.md",
        "# App.Alpha\n\n改过的正文\n",
    );

    let after_report = run(temp.root());
    let after_assets = assets_hash(temp.root());
    assert_eq!(
        after_report.model_hash, before_report.model_hash,
        "只改 md 不动 toml ⇒ 报告 modelHash 不变"
    );
    assert_ne!(after_assets, before_assets, "assets_hash 变");

    // 报告里不出现 assets_hash 键（不被写进报告）
    let value = serde_json::to_value(&after_report).expect("序列化成功");
    assert!(
        value.get("assetsHash").is_none() && value.get("assets_hash").is_none(),
        "报告零 assetsHash 键（不取代 modelHash）"
    );
    assert!(
        after_report.model_hash.starts_with("sha256:"),
        "modelHash 仍在报告里"
    );
}

/// 边界：空域与容错——无 `models/` 空根 → 确定摘要串零错零 panic；目录缺席按零条目
/// 收敛（两次调用逐字相同）。
#[test]
fn 资产哈希空域与目录缺席() {
    let empty = TempDir::new("assets-hash-empty");
    let first = assets_hash(empty.root());
    let second = assets_hash(empty.root());
    assert!(first.starts_with("sha256:"), "空域仍产出确定摘要：{first}");
    assert_eq!(first, second, "空域两次调用逐字相同");

    // 只有非资产文件 → 与空域同值（不参与累加）
    empty.write(".dev-team/architecture/models/App/notes.txt", "非资产\n");
    assert_eq!(
        assets_hash(empty.root()),
        first,
        "非三类资产的文件不参与累加"
    );
}

/// 正向：`model_files` 递归收 `<archi_models_dir>/**/*.toml`（repo 相对路径字典序、`/`
/// 归一）；不读 `graph/model/`（历史 `NN-<域>.toml` 不入列表）；同目录 `.md` /
/// `.schema.json` 不入。
#[test]
fn 模型文件清单递归且不读历史目录() {
    let temp = TempDir::new("model-files");
    temp.write(
        ".dev-team/architecture/models/App/Alpha.toml",
        ELEMENT_ALPHA,
    );
    temp.write(
        ".dev-team/architecture/models/App/Alpha.md",
        "# App.Alpha\n",
    );
    temp.write(
        ".dev-team/architecture/models/App/Alpha.schema.json",
        "{}\n",
    );
    temp.write(
        ".dev-team/architecture/models/App/Sub/Beta.toml",
        ELEMENT_BETA,
    );
    // 历史目录：不入列表
    temp.write(
        ".dev-team/architecture/graph/model/01-test.toml",
        ELEMENT_ALPHA,
    );

    let files = super::model_files(temp.root());
    let relative: Vec<String> = files
        .iter()
        .map(|file| {
            file.strip_prefix(temp.root())
                .expect("在 root 之下")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    assert_eq!(
        relative,
        vec![
            ".dev-team/architecture/models/App/Alpha.toml",
            ".dev-team/architecture/models/App/Sub/Beta.toml",
        ],
        "只收 models/**/*.toml、repo 相对字典序；graph/model 与 md / schema 不入"
    );
}

/// 正向：`model_hash` 覆盖面换 `models/**/*.toml`——改任一 toml 即变；未改逐字相同；
/// 只改 `<叶段>.md` / `.i.*` 不变；空模型确定值。
#[test]
fn 模型哈希覆盖面换models递归() {
    let temp = TempDir::new("model-hash");
    temp.write(
        ".dev-team/architecture/models/App/Alpha.toml",
        ELEMENT_ALPHA,
    );
    temp.write(
        ".dev-team/architecture/models/App/Sub/Beta.toml",
        ELEMENT_BETA,
    );

    let baseline = super::model_hash(temp.root());
    assert_eq!(super::model_hash(temp.root()), baseline, "未改逐字相同");

    // 嵌套子目录的 toml 也在覆盖面内
    temp.write(
        ".dev-team/architecture/models/App/Sub/Beta.toml",
        ELEMENT_BETA_X,
    );
    let changed = super::model_hash(temp.root());
    assert_ne!(changed, baseline, "改嵌套子目录 toml 即变");

    // 只改 md / .i.rs → 不变
    temp.write(".dev-team/architecture/models/App/Alpha.md", "# 改过\n");
    temp.write(
        ".dev-team/architecture/models/App/Alpha.i.rs",
        "pub trait Ops {}\n",
    );
    assert_eq!(
        super::model_hash(temp.root()),
        changed,
        "只改 md / .i.* 不变（覆盖面只有 .toml）"
    );

    // 空模型：确定值，且与「只有一个 history 目录」同值
    let empty = TempDir::new("model-hash-empty");
    let empty_first = super::model_hash(empty.root());
    empty.write(
        ".dev-team/architecture/graph/model/01-test.toml",
        ELEMENT_ALPHA,
    );
    assert_eq!(
        super::model_hash(empty.root()),
        empty_first,
        "空模型确定摘要；历史目录不入覆盖面"
    );
}

/// 回归：`file_hash` / `file_hash_of` 语义零改——同文件两次相同、改一字节即变、形态
/// `sha256:` + 64 位小写十六进制；`file_hash_of(file, content)` == 落盘后 `file_hash`；
/// 异名同内容两文件值不等。
#[test]
fn 单文件哈希语义零改() {
    let temp = TempDir::new("file-hash");
    let path = temp.write(
        ".dev-team/architecture/models/App/Alpha.toml",
        ELEMENT_ALPHA,
    );
    let second = temp.write(
        ".dev-team/architecture/models/App/Alpha2.toml",
        ELEMENT_ALPHA,
    );

    let first_hash = super::file_hash(&path);
    assert_eq!(super::file_hash(&path), first_hash, "同文件两次相同");
    let (prefix, hex) = first_hash.split_once(':').expect("形态 sha256:<hex>");
    assert_eq!(prefix, "sha256", "前缀 sha256");
    assert_eq!(hex.len(), 64, "64 位十六进制：{hex}");
    assert!(
        hex.chars()
            .all(|ch| ch.is_ascii_hexdigit() && !ch.is_uppercase()),
        "全小写十六进制：{hex}"
    );

    assert_eq!(
        super::file_hash_of(&path, ELEMENT_ALPHA),
        first_hash,
        "file_hash_of == 落盘后 file_hash"
    );
    assert_ne!(
        super::file_hash(&second),
        first_hash,
        "异名同内容两文件值不等（路径参与累加）"
    );

    temp.write(
        ".dev-team/architecture/models/App/Alpha.toml",
        ELEMENT_ALPHA_X,
    );
    assert_ne!(super::file_hash(&path), first_hash, "改一字节即变");
}

/// 回归：`drift/report.rs` 模块头注释换成「诊断十四类」（旧「十一类」零命中）。
#[test]
fn 报告模块头注释为十四类() {
    let source = include_str!("report.rs");
    let head: String = source.lines().take(40).collect::<Vec<_>>().join("\n");
    assert!(
        head.contains("诊断十四类"),
        "report.rs 模块头记十四类：{head}"
    );
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert!(
        !code.join("\n").contains("十一类"),
        "report.rs 代码面零「十一类」残留"
    );
}

/// 边界：`model_files` 空域与目录边界——`models/` 缺席 / 零 `.toml` / 仅 md·schema →
/// 空列表；`.TOML` 后缀与 `foo.toml/` 目录不入；100 文件递归字典序稳定。
#[test]
fn 模型文件清单空域与目录边界() {
    let absent = TempDir::new("model-files-absent");
    assert!(
        super::model_files(absent.root()).is_empty(),
        "models/ 缺席 → 空列表"
    );

    let only_md = TempDir::new("model-files-md-only");
    only_md.write(".dev-team/architecture/models/App.md", "# App\n");
    only_md.write(".dev-team/architecture/models/App.schema.json", "{}\n");
    assert!(
        super::model_files(only_md.root()).is_empty(),
        "仅 md / schema → 空列表"
    );

    let suffix = TempDir::new("model-files-suffix");
    suffix.write(".dev-team/architecture/models/Upper.TOML", ELEMENT_ALPHA);
    suffix.write(
        ".dev-team/architecture/models/Backup.toml.bak",
        ELEMENT_ALPHA,
    );
    suffix.write(".dev-team/architecture/models/foo.toml/Inner.txt", "x\n");
    assert!(
        super::model_files(suffix.root()).is_empty(),
        ".TOML / .bak / 目录名 .toml 均不入列表"
    );

    let many = TempDir::new("model-files-many");
    for index in (0..100).rev() {
        many.write(
            &format!(".dev-team/architecture/models/App/M{index:03}.toml"),
            ELEMENT_ALPHA,
        );
    }
    let files = super::model_files(many.root());
    assert_eq!(files.len(), 100, "100 文件全收");
    let relative: Vec<String> = files
        .iter()
        .map(|file| {
            file.strip_prefix(many.root())
                .expect("在 root 之下")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    let mut sorted = relative.clone();
    sorted.sort();
    assert_eq!(relative, sorted, "递归字典序稳定");
}

/// 边界：文件名含空格 / emoji / 超长路径 → 相对路径逐字参与摘要（改任一即变）。
#[test]
fn 模型哈希文件名边界() {
    let temp = TempDir::new("model-hash-names");
    temp.write(
        ".dev-team/architecture/models/App/With Space.toml",
        ELEMENT_ALPHA,
    );
    temp.write(
        ".dev-team/architecture/models/App/🚀Rocket.toml",
        ELEMENT_BETA,
    );
    // 超长文件名（`MAX_PATH` 附近仍合法：Windows 单段上限 255 字符，取 200 段长作超长锚）
    let long_name = format!("{}.toml", "n".repeat(200));
    temp.write(
        &format!(".dev-team/architecture/models/App/{long_name}"),
        ELEMENT_ALPHA,
    );

    let baseline = super::model_hash(temp.root());
    assert_eq!(super::model_files(temp.root()).len(), 3, "三文件全收");

    temp.write(
        ".dev-team/architecture/models/App/With Space.toml",
        ELEMENT_ALPHA_X,
    );
    assert_ne!(
        super::model_hash(temp.root()),
        baseline,
        "含空格文件名同样参与摘要（改内容即变）"
    );
}
