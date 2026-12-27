//! 执行体两条的单元测试：[`LocalArchiCheck`]（判定 → 报告落盘 → outcome 派生）与
//! [`LocalArtifactGenerate`]（`format::plans` → 写盘的薄委托），以及协议写盘单点
//! [`write_artifacts`] 的越根拦截 / 先比后写。
//!
//! 零 mock：真实 tempdir 落模型 / 协议 / 源文件，判定与整理都走真实 `archi` 单点；
//! 报告目录经 `foundation::layout::change_reports` 真实派生。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use archi::GeneratedFile;
use foundation::cancel::CancelFlag;
use foundation::layout::{change_reports, ReportSlot};
use orchestration::port::{
    ArchiCheckOutcome, ArchiCheckRunner, ArtifactGenerateOutcome, ArtifactGenerateRunner, RunFault,
    ToolStepOutput,
};
use orchestration::protocol::verdict::MAX_REPORT_CHARS;

use crate::api_artifacts::write_artifacts;
use crate::{LocalArchiCheck, LocalArtifactGenerate};

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-runtime-test-{}-{}-{}",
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

    fn write_model(&self, content: &str) {
        for (fqn, body) in split_model_source(content) {
            write_element_model(&self.0, &fqn, &body);
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 跑一次门禁执行体，取 `ArchiCheckOutcome`。
fn run_check(root: &Path, cancel: CancelFlag) -> ArchiCheckOutcome {
    let outcome =
        futures_lite_block_on(LocalArchiCheck::new().run(&root.to_string_lossy(), "case", cancel));
    match outcome.expect("执行体应成功返回") {
        ToolStepOutput::ArchiCheck(value) => value,
        other => panic!("门禁执行体 MUST 产出 ArchiCheck：{other:?}"),
    }
}

/// 跑一次整理执行体，取 `ArtifactGenerateOutcome`。
fn run_generate(root: &Path, cancel: CancelFlag) -> ArtifactGenerateOutcome {
    let outcome =
        futures_lite_block_on(LocalArtifactGenerate::new().run(&root.to_string_lossy(), cancel));
    match outcome.expect("执行体应成功返回") {
        ToolStepOutput::ApiGenerate(value) => value,
        other => panic!("整理执行体 MUST 产出 ApiGenerate：{other:?}"),
    }
}

/// 已置位的取消信号。
fn cancelled() -> CancelFlag {
    let flag = CancelFlag::never();
    flag.handle().set();
    flag
}

/// 极简阻塞执行器（本 crate 无异步运行时 dev-dependency；future 恒单次 poll 就绪的
/// 情况不成立，故用 std 的 `block_on` 语义手写一个 poll 循环）。
fn futures_lite_block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::task::{Context, Poll};

    struct NoopWake;
    impl std::task::Wake for NoopWake {
        fn wake(self: std::sync::Arc<Self>) {}
    }

    let waker = std::task::Waker::from(std::sync::Arc::new(NoopWake));
    let mut context = Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

// ---------------------------------------------------------------------------
// LocalArchiCheck
// ---------------------------------------------------------------------------

/// 正向：时间戳 → 文件名主干只保留数字与 `T` / `Z`；空输入退化为 `report`。
#[test]
fn file_stem只留数字与TZ() {
    assert_eq!(
        LocalArchiCheck::file_stem("2026-10-20T08:31:12Z"),
        "20261020T083112Z",
        "冒号（Windows 非法）被剥"
    );
    assert_eq!(LocalArchiCheck::file_stem(""), "report", "空输入退化");
    assert_eq!(
        LocalArchiCheck::file_stem(":::"),
        "report",
        "全非法字符退化"
    );
}

/// 正向（干净仓）：零模型 ⇒ 判定 `skipped`、`passed = true`、报告落盘且 `report_ref`
/// 指向 `<reports>/archi` 下的文件；`report_dir` 与 `change_reports` 派生同值。
#[test]
fn 门禁执行体判定并落报告() {
    let temp = TempDir::new("check-clean");
    let outcome = run_check(temp.root(), CancelFlag::never());
    assert!(outcome.passed, "空模型不阻断：{}", outcome.diagnostics);
    assert_eq!(outcome.fault, None, "零进程 ⇒ fault 恒 None");
    assert_eq!(
        outcome.report_dir,
        change_reports(temp.root(), "case", ReportSlot::Archi)
            .to_string_lossy()
            .into_owned(),
        "报告目录经 layout 派生"
    );
    let report_ref = outcome.report_ref.expect("报告应落盘并给出路径");
    let path = PathBuf::from(&report_ref);
    assert!(path.is_file(), "报告文件在盘：{}", path.display());
    let text = fs::read_to_string(&path).expect("读报告失败");
    assert!(
        text.contains("\"version\": 5") || text.contains("\"version\":5"),
        "报告结构版本 5：{text}"
    );
}

/// 异常（语法错转失败结论）：协议语法坏 ⇒ `passed = false`、`diagnostics` 透传语法错、
/// `fault = None`、`report_ref = None`（不落报告——报告结构无承载位）。
#[test]
fn 门禁执行体语法错转失败结论() {
    let temp = TempDir::new("check-syntax");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n\
         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"src/core/lib.rs\"\n\
         path = [\"./src/core/\"]\n",
    );
    temp.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }\n",
    );
    temp.write("src/core/lib.i.rs", "pub trait Ops {\n");

    let outcome = run_check(temp.root(), CancelFlag::never());
    assert!(!outcome.passed, "语法错 ⇒ 失败结论");
    assert!(
        outcome.diagnostics.contains("语法"),
        "文案点明语法错：{}",
        outcome.diagnostics
    );
    assert_eq!(outcome.fault, None, "输入资产语法错不是执行面故障");
    assert_eq!(outcome.report_ref, None, "语法错不落报告");
}

/// 异常（取消语义）：取消置位 ⇒ `passed = false`、`fault = Some(RunFault::Stopped)`，且
/// MUST NOT 以 `Err` 表达取消。
#[test]
fn 门禁执行体取消落fault() {
    let temp = TempDir::new("check-cancel");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n\
         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"src/core/lib.rs\"\n\
         path = [\"./src/core/\"]\n",
    );
    temp.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }\n",
    );
    let outcome = run_check(temp.root(), cancelled());
    assert_eq!(outcome.fault, Some(RunFault::Stopped), "取消走 fault");
    assert!(!outcome.passed, "取消不判 passed");
}

// ---------------------------------------------------------------------------
// LocalArtifactGenerate
// ---------------------------------------------------------------------------

/// 正向（整理面）：首轮写协议头注释块（`written` 一条），复跑字节相同 ⇒ 全部
/// `unchanged`、`written` 为空（幂等面）；`diagnostics` 为空、`fault` 为 None。
#[test]
fn 整理执行体首轮写盘复跑幂等() {
    let temp = TempDir::new("generate");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n\
         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"src/core/lib.rs\"\n\
         path = [\"./src/core/\"]\n",
    );
    temp.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }\n",
    );
    temp.write(
        "src/core/lib.i.rs",
        "pub trait Ops {\n    fn load(&self) -> String;\n}\n",
    );

    let first = run_generate(temp.root(), CancelFlag::never());
    assert!(
        first.diagnostics.is_empty(),
        "无诊断：{:?}",
        first.diagnostics
    );
    assert_eq!(first.fault, None, "零进程 ⇒ fault 恒 None");
    assert!(
        first.written.iter().any(|rel| rel == "src/core/lib.i.rs"),
        "首轮写协议：{:?}",
        first.written
    );
    let text = fs::read_to_string(temp.root().join("src/core/lib.i.rs")).expect("读协议");
    assert!(
        text.starts_with("// >>> archi-protocol-header"),
        "写出的文件带头注释块：{text}"
    );
    assert!(
        !text.contains("{fqn}") && text.contains("App.Core"),
        "头注释块的槽位已按收录集条目替换：{text}"
    );

    let second = run_generate(temp.root(), CancelFlag::never());
    assert!(
        second.written.is_empty(),
        "字节相同不重写：{:?}",
        second.written
    );
    assert!(
        second
            .unchanged
            .iter()
            .any(|rel| rel == "src/core/lib.i.rs"),
        "计入 unchanged：{:?}",
        second.unchanged
    );
}

/// 异常（坏块折叠为诊断）：协议头注释块被手改坏 ⇒ `diagnostics` 非空（走定向反馈边，
/// MUST NOT 以 `Err` 打断），零写盘。
#[test]
fn 整理执行体坏注释块折叠诊断() {
    let temp = TempDir::new("generate-broken");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n\
         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"src/core/lib.rs\"\n\
         path = [\"./src/core/\"]\n",
    );
    temp.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }\n",
    );
    temp.write(
        "src/core/lib.i.rs",
        "// >>> archi-protocol-header\n// 第一块\n// <<<\n// >>> archi-protocol-header\n// 第二块\n// <<<\npub trait Ops { fn load(&self) -> String; }\n",
    );

    let outcome = run_generate(temp.root(), CancelFlag::never());
    assert!(
        !outcome.diagnostics.is_empty(),
        "坏块 MUST 出诊断（折叠成串，不进 Err）"
    );
    assert!(
        outcome.written.is_empty(),
        "坏块不写盘：{:?}",
        outcome.written
    );
    assert_eq!(outcome.fault, None, "内容失败不是执行面故障");
}

/// 异常（取消语义）：取消置位 ⇒ `fault = Some(RunFault::Stopped)`、零写盘。
#[test]
fn 整理执行体取消零写盘() {
    let temp = TempDir::new("generate-cancel");
    let outcome = run_generate(temp.root(), cancelled());
    assert_eq!(outcome.fault, Some(RunFault::Stopped), "取消走 fault");
    assert!(outcome.written.is_empty(), "取消置位即不写盘");
}

// ---------------------------------------------------------------------------
// write_artifacts：越根复核与先比后写
// ---------------------------------------------------------------------------

/// 正向：字节相同 ⇒ `unchanged` 且不重写；内容不同 ⇒ `written` 且落盘；两次调用
/// 第二次全 `unchanged`（幂等）。
#[test]
fn write_artifacts先比后写() {
    let temp = TempDir::new("write-artifacts");
    let target = temp.root().join("src/core/lib.i.rs");
    let files = vec![GeneratedFile {
        path: target.clone(),
        content: "//! 块\n".to_owned(),
    }];

    let first = write_artifacts(temp.root(), &files).expect("写盘应成功");
    assert_eq!(
        first.written,
        vec!["src/core/lib.i.rs".to_owned()],
        "首轮写入"
    );
    assert!(first.unchanged.is_empty(), "首轮无 unchanged");
    assert_eq!(
        fs::read_to_string(&target).expect("读盘失败"),
        "//! 块\n",
        "内容落盘"
    );

    let second = write_artifacts(temp.root(), &files).expect("写盘应成功");
    assert!(second.written.is_empty(), "字节相同不重写");
    assert_eq!(
        second.unchanged,
        vec!["src/core/lib.i.rs".to_owned()],
        "计入 unchanged"
    );
}

/// 异常（越根拦截）：目标不在观察根下 ⇒ `Err` 且**该份不写**（两层判据的第二层）。
#[test]
fn write_artifacts越根拒绝() {
    let temp = TempDir::new("write-artifacts-root");
    let outside = PathBuf::from("/elsewhere/outside.i.rs");
    let files = vec![GeneratedFile {
        path: outside,
        content: "//! 块\n".to_owned(),
    }];

    let error = write_artifacts(temp.root(), &files).expect_err("越根 MUST Err");
    assert!(error.contains("越出观察根"), "文案点明越根：{error}");
    assert!(
        !files[0].path.exists(),
        "越根目标 MUST NOT 被写出（第二层拦截）"
    );
}

/// 正向 / 异常：`FIX_HINT` 登记段含 `api` scope 名（随 `FixScope::Api` 线词）、
/// `runner.rs` 零 `schema`。
#[test]
fn fix_hint登记段scope名为api() {
    let source = include_str!("runner.rs");
    assert!(
        source.contains("登记类（entry / path / apis / types / api / doc）"),
        "`FIX_HINT` 登记段含 `api` scope 名"
    );
    assert!(
        !source.contains("schema"),
        "runner.rs 零 `schema`（`FixScope::Schema` 已换名 `Api`）"
    );
}

/// 边界（零产出是成功）：模型声明了可派生协议地址的元素但盘上零协议文件 ⇒
/// `format::plans` 空应写集 ⇒ `written` / `unchanged` / `diagnostics` 全空、`fault = None`。
#[test]
fn 整理执行体空产出是成功() {
    let temp = TempDir::new("generate-empty");
    temp.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"src/core/lib.rs\"\n         path = [\"./src/core/\"]\n",
    );
    temp.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }\n",
    );

    let outcome = run_generate(temp.root(), CancelFlag::never());
    assert!(outcome.written.is_empty(), "零产出：written 空");
    assert!(outcome.unchanged.is_empty(), "零产出：unchanged 空");
    assert!(
        outcome.diagnostics.is_empty(),
        "零产出是成功不是失败（diagnostics 空）：{:?}",
        outcome.diagnostics
    );
    assert_eq!(outcome.fault, None, "零产出零故障");
    assert!(
        !temp.root().join("src/core/lib.i.rs").exists(),
        "缺盘不造：协议文件未被创建"
    );
}

/// 异常（坏模型折叠诊断）：模型结构错 ⇒ `format::plans` 返回 `Err`，折叠为一条
/// `diagnostics`（非 `Err`、`fault = None`）且零写盘。
#[test]
fn 整理执行体坏模型折叠诊断零写盘() {
    let temp = TempDir::new("generate-bad-model");
    temp.write_model(
        "[element.\"Broken\"]\nkind = \"module\"\npath = [\"src/broken/\"]\napi = \"declared\"\n",
    );

    let outcome = run_generate(temp.root(), CancelFlag::never());
    assert!(
        !outcome.diagnostics.is_empty(),
        "坏模型 MUST 出诊断（折叠成串，不进 Err）"
    );
    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|entry| entry.contains("模型结构错") && entry.contains("invalidValue")),
        "折叠诊断按契约只投 kind @ file:line（模型结构错 + invalidValue，不依赖字段名）：{:?}",
        outcome.diagnostics
    );
    assert!(
        outcome.written.is_empty(),
        "坏模型不写盘：{:?}",
        outcome.written
    );
    assert!(outcome.unchanged.is_empty(), "坏模型零 unchanged");
    assert_eq!(outcome.fault, None, "内容失败不是执行面故障");
    assert!(
        !temp.root().join("src").exists(),
        "坏模型 Err 零写盘（父目录也不建）"
    );
}

/// 回归（passed 派生三条件 / 报告落盘 / MAX_REPORT_CHARS）：`passed = errors 空 ∧ 结构错空
/// ∧ 无 error 档判据`；报告落盘后 `report_ref` 指向在盘文件；诊断文本超
/// `MAX_REPORT_CHARS` 时截断并留痕（全量仍落报告文件）。
#[test]
fn 门禁执行体passed派生与报告上限() {
    // ① skipped（空模型）：passed = true、逐字文案「未检查（无模型）」
    let skipped_root = TempDir::new("passed-skipped");
    let skipped = run_check(skipped_root.root(), CancelFlag::never());
    assert!(skipped.passed, "skipped 不阻断");
    assert_eq!(skipped.diagnostics, "未检查（无模型）", "skipped 文案逐字");
    assert_eq!(skipped.fault, None);

    // ② warnings（一条 pathNotFound + 至少一个可判文件）：passed = true、含 status=warnings
    let warn_root = TempDir::new("passed-warnings");
    warn_root.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n         [element.\"App.Bare\"]\nkind = \"module\"\npath = [\"./src/missing/\"]\n",
    );
    warn_root.write("src/app.rs", "pub fn x() {}\n");
    let warnings = run_check(warn_root.root(), CancelFlag::never());
    assert!(warnings.passed, "warnings 不阻断：{}", warnings.diagnostics);
    assert!(
        warnings.diagnostics.contains("status=warnings"),
        "诊断点明 status=warnings：{}",
        warnings.diagnostics
    );
    let report_ref = warnings.report_ref.as_deref().expect("报告应落盘");
    let report_text = fs::read_to_string(report_ref).expect("读报告失败");
    assert!(
        report_text.contains("\"status\"") && report_text.contains("warnings"),
        "落盘报告为全量结构：{report_text}"
    );

    // ③ errors（apiUnexpected error 档）：passed = false、含 status=errors、报告仍落盘
    let error_root = TempDir::new("passed-errors");
    error_root.write_model(
        "[element.\"App\"]\nkind = \"package\"\n\n         [element.\"App.Core\"]\nkind = \"module\"\nentry = \"src/core/lib.rs\"\n         path = [\"./src/core/\"]\napi = \"none\"\n",
    );
    error_root.write(
        "src/core/lib.rs",
        "pub fn load() -> String { String::new() }\n",
    );
    error_root.write(
        "src/core/lib.i.rs",
        "pub trait Ops { fn load(&self) -> String; }\n",
    );
    let errors = run_check(error_root.root(), CancelFlag::never());
    assert!(!errors.passed, "error 档判据阻断：{}", errors.diagnostics);
    assert!(
        errors.diagnostics.contains("status=errors"),
        "诊断点明 status=errors：{}",
        errors.diagnostics
    );
    assert!(
        errors.report_ref.is_some(),
        "error 面同样落报告（report_ref 在盘）"
    );

    // ④ MAX_REPORT_CHARS：两百条 pathNotFound 警告 ⇒ 诊断截断至上限并留痕；全量仍在报告文件
    let big_root = TempDir::new("report-cap");
    let mut model = String::from("[element.\"App\"]\nkind = \"package\"\n");
    for index in 0..200 {
        model.push_str(&format!(
            "\n[element.\"App.M{index:04}\"]\nkind = \"module\"\npath = [\"./src/missing{index:04}/\"]\n"
        ));
    }
    big_root.write_model(&model);
    big_root.write("src/app.rs", "pub fn x() {}\n");
    let capped = run_check(big_root.root(), CancelFlag::never());
    assert!(
        capped.diagnostics.chars().count() <= MAX_REPORT_CHARS,
        "诊断文本不超过 MAX_REPORT_CHARS：{}",
        capped.diagnostics.chars().count()
    );
    assert!(
        capped.diagnostics.contains("…（已截断，全量见报告文件）"),
        "截断留痕尾注在场"
    );
    let capped_ref = capped.report_ref.as_deref().expect("截断面仍落报告");
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(capped_ref).expect("读报告失败"))
            .expect("报告为合法 JSON");
    assert!(
        saved["warnings"]
            .as_array()
            .is_some_and(|list| list.len() >= 200),
        "全量警告落在报告文件（不随诊断截断）：{}",
        saved["warnings"]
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
