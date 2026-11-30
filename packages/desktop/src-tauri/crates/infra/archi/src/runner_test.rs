//! `runner`（架构漂移门禁执行体）的单元测试：`check`（模式由入参声明——全量 /
//! 增量，`change = Some(name)`）→ `write_report` → `{ passed, diagnostics, fault,
//! report_dir, report_ref }`；三态分派、`skipped` / `noChanges` 逐字文案、写盘失败
//! 降级、取消落 `fault`、反馈文本有界、两模式同树共居，以及「零第二套判定 / 零
//! 进程」的源码自证。
//!
//! 零 mock：真实 `archi::drift::check`（同源即被测语义，AC-10）+ 真实写盘 + 真实
//! `tempfile::TempDir`；失败面以「目录位置普通文件占位」注入（进程边界真实、零桩）。

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

use archi::drift::{ArchiCheckStatus, ArchiDriftMode, ArchiDriftReport};
use foundation::cancel::CancelFlag;
use foundation::layout::{change_reports, ReportSlot};
use orchestration::port::{
    ArchiCheckMode, ArchiCheckOutcome, ArchiCheckRunner, ArtifactGenerateOutcome,
    ArtifactGenerateRunner, RunFault, ToolStepOutput,
};
use orchestration::verdict::MAX_REPORT_CHARS;
use tempfile::TempDir;

use crate::{LocalArchiCheck, LocalArtifactGenerate};

// ---------------------------------------------------------------------------
// 最小执行器（本 crate 零 tokio 依赖，故手写 noop-waker block_on）
// ---------------------------------------------------------------------------

/// 单 future 阻塞执行：被测 future 全同步推进（零 IO 等待），poll 到 `Ready` 即返回。
fn block_on<F: Future>(future: F) -> F::Output {
    fn noop(_: *const ()) {}
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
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
// 夹具
// ---------------------------------------------------------------------------

/// 跑一次 runner（缺省增量形态的简写；`Err` 面原样返回，产出类型漂移即断言失败）。
fn run(
    root: &Path,
    name: &str,
    changed: Vec<String>,
    cancel: CancelFlag,
) -> Result<ArchiCheckOutcome, String> {
    let runner = LocalArchiCheck::new();
    let output = block_on(runner.run(
        &root.to_string_lossy(),
        name,
        ArchiCheckMode::Incremental,
        changed,
        cancel,
    ))?;
    match output {
        ToolStepOutput::ArchiCheck(outcome) => Ok(outcome),
        other => panic!("产出类型漂移（期望 ArchiCheck）：{other:?}"),
    }
}

/// 从 `ToolStepOutput` 取出 `ArchiCheck` 载荷（类型漂移即失败）。
fn unwrap_check(output: ToolStepOutput) -> ArchiCheckOutcome {
    match output {
        ToolStepOutput::ArchiCheck(outcome) => outcome,
        other => panic!("产出类型漂移（期望 ArchiCheck）：{other:?}"),
    }
}

/// 落一个 repo 相对文件（自动建父目录）。
fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("创建父目录失败");
    }
    fs::write(&path, content).expect("写文件失败");
}

/// 落模型。
fn write_model(root: &Path, content: &str) {
    write(
        root,
        ".dev-team/architecture/graph/model/01-test.toml",
        content,
    );
}

/// 报告目录（被测派生单点）。
fn report_dir(root: &Path, name: &str) -> PathBuf {
    change_reports(root, name, ReportSlot::Archi)
}

/// 落「strict 引入方 + off 被引入方 + 跨元素 import」夹具。
fn strict_fixture(root: &Path) {
    write_model(
        root,
        "[element.\"Auth\"]\nkind = \"module\"\ngate = \"off\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\ngate = \"strict\"\npath = [\"./src/billing/\"]\n",
    );
    write(root, "src/auth/token.ts", "export const token = 1;\n");
    write(
        root,
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
}

/// 从落盘报告读回结构（`report_ref` 必在位）。
fn read_report(report_ref: &str) -> ArchiDriftReport {
    serde_json::from_slice(&fs::read(report_ref).expect("读报告失败")).expect("反序列化失败")
}

// ---------------------------------------------------------------------------
// 正向：三态分派与全字段
// ---------------------------------------------------------------------------

/// 正向：clean 全字段——`passed`、有界摘要、`fault = None`、`report_dir` 派生、
/// `report_ref` 在位且文件存在。
#[test]
fn clean全字段() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model(
        temp.path(),
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n",
    );
    write(
        temp.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );

    let outcome = run(
        temp.path(),
        "demo",
        vec!["src/auth/token.ts".to_owned()],
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    assert!(outcome.passed, "clean ⇒ passed");
    assert!(!outcome.diagnostics.is_empty(), "摘要非空");
    assert!(
        !outcome.diagnostics.contains("未检查"),
        "检查过的结论不得写成「未检查」：{}",
        outcome.diagnostics
    );
    assert_eq!(outcome.fault, None, "生产路径 fault 恒 None");
    assert_eq!(
        outcome.report_dir,
        report_dir(temp.path(), "demo").to_string_lossy(),
        "report_dir 经 layout 槽位单点派生"
    );
    let reference = outcome.report_ref.expect("clean 应回填报告路径");
    assert!(Path::new(&reference).is_file(), "报告文件应真实存在");
    assert_eq!(
        read_report(&reference).status,
        ArchiCheckStatus::Clean,
        "报告 status 原样保留"
    );
}

/// 正向（AC-12 三态分派）：`warn` 档 → `passed`，摘要含「N 条提示」量词且不含
/// 固定处置提示。
#[test]
fn warnings档通过() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model(
        temp.path(),
        "[element.\"Auth\"]\nkind = \"module\"\ngate = \"off\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\ngate = \"warn\"\npath = [\"./src/billing/\"]\n",
    );
    write(
        temp.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );
    write(
        temp.path(),
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );

    let outcome = run(
        temp.path(),
        "demo",
        vec!["src/billing/x.ts".to_owned()],
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    assert!(outcome.passed, "warnings ⇒ passed");
    assert!(
        outcome.diagnostics.contains("1 条提示"),
        "摘要含量词：{}",
        outcome.diagnostics
    );
    assert!(
        !outcome.diagnostics.contains("回到 dev-design"),
        "通过态不附固定处置提示：{}",
        outcome.diagnostics
    );
}

/// 正向（AC-12 三态分派）：`strict` 违例 → `passed = false`，摘要含元素对 / 档位 /
/// 出现次数 / `file:line` / 固定处置提示。
#[test]
fn errors档失败() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());
    let outcome = run(
        temp.path(),
        "demo",
        vec!["src/billing/x.ts".to_owned()],
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    assert!(!outcome.passed, "errors ⇒ passed = false");
    let text = &outcome.diagnostics;
    assert!(text.contains("Billing → Auth"), "含元素对：{text}");
    assert!(text.contains("gate=strict"), "含引入方档位：{text}");
    assert!(text.contains("命中 1 处"), "含出现次数：{text}");
    assert!(
        text.contains("src/billing/x.ts:1"),
        "含至多两处 file:line：{text}"
    );
    assert!(
        text.contains("回到 dev-design"),
        "失败态含固定处置提示：{text}"
    );
}

/// 异常（AC-12）：模型含 `dependsOnAncestor` → `passed = false`，摘要含结构错的
/// file / 元素名，零 panic。
#[test]
fn 结构错拦截() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model(
        temp.path(),
        "[element.\"Root\"]\nkind = \"package\"\npath = [\"./src/\"]\n\n[element.\"Root.Child\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[[relation]]\nfrom = \"Root.Child\"\nto = \"Root\"\n",
    );
    write(
        temp.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );
    let outcome = run(temp.path(), "demo", Vec::new(), CancelFlag::never()).expect("runner 不 Err");
    assert!(!outcome.passed, "结构错 ⇒ passed = false");
    assert!(
        outcome.diagnostics.contains("结构错"),
        "摘要单列结构错：{}",
        outcome.diagnostics
    );
    assert!(
        outcome.diagnostics.contains("dependsOnAncestor"),
        "含结构错 kind：{}",
        outcome.diagnostics
    );
    assert!(
        outcome.diagnostics.contains("01-test.toml"),
        "含结构错 file：{}",
        outcome.diagnostics
    );
}

// ---------------------------------------------------------------------------
// 边界：skipped / noChanges 逐字文案
// ---------------------------------------------------------------------------

/// 边界（AC-13）：无 `<archi_dir>/models` → `passed = true` 且 detail **逐字**
/// 「未检查（无模型）」。
#[test]
fn skipped逐字文案() {
    let temp = TempDir::new().expect("建临时目录失败");
    write(temp.path(), "src/a.ts", "export const a = 1;\n");
    let outcome = run(temp.path(), "demo", Vec::new(), CancelFlag::never()).expect("runner 不 Err");
    assert!(outcome.passed, "skipped 不失败（不冒充检查过）");
    assert_eq!(
        outcome.diagnostics, "未检查（无模型）",
        "逐字文案：不附路径、不写「通过」"
    );
    assert_eq!(outcome.fault, None, "skipped 非执行面故障");
    let reference = outcome.report_ref.expect("skipped 也落报告");
    assert_eq!(
        read_report(&reference).status,
        ArchiCheckStatus::Skipped,
        "报告 status 原样保留"
    );
}

/// 边界（AC-13）：增量零变更 → `passed = true` 且 detail 逐字
/// 「未检查（无可判文件）」，报告 `status` 原样为 `noChanges`。
#[test]
#[allow(non_snake_case)]
fn noChanges逐字文案() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model(
        temp.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(temp.path(), "src/a.ts", "export const a = 1;\n");
    let outcome = run(temp.path(), "demo", Vec::new(), CancelFlag::never()).expect("runner 不 Err");
    assert!(outcome.passed, "noChanges 不失败");
    assert_eq!(
        outcome.diagnostics, "未检查（无可判文件）",
        "逐字文案（不附路径）"
    );
    let reference = outcome.report_ref.expect("noChanges 也落报告");
    let report = read_report(&reference);
    assert_eq!(
        report.status,
        ArchiCheckStatus::NoChanges,
        "报告 status 原样保留"
    );
    assert_eq!(report.scan.scanned_files, 0, "零可判文件");
}

// ---------------------------------------------------------------------------
// 正向：判定同源与变更集注入
// ---------------------------------------------------------------------------

/// 正向（AC-10 前置）：落盘报告与同输入 `drift::check` 直出逐字段相等（仅
/// `timestamp` 允许不同），且 `change` / `mode` / `base` 逐值。
#[test]
fn 报告与判定同源() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());
    let changed = vec!["src/billing/x.ts".to_owned()];
    let outcome =
        run(temp.path(), "demo", changed.clone(), CancelFlag::never()).expect("runner 不 Err");
    let reference = outcome.report_ref.expect("报告应落盘");
    let mut written = read_report(&reference);

    let direct = archi::drift::check(archi::drift::CheckInput {
        root: temp.path(),
        mode: ArchiDriftMode::Incremental,
        changed: &changed,
        change: Some("demo"),
        cancel: CancelFlag::never(),
    })
    .expect("直出判定应成功");

    assert_eq!(written.change.as_deref(), Some("demo"), "change 为磁盘名");
    assert_eq!(
        written.mode,
        ArchiDriftMode::Incremental,
        "模式由入参声明（增量形态；runner 不自行推断）"
    );
    assert_eq!(written.base.as_deref(), Some("HEAD"), "增量基准恒 HEAD");

    written.timestamp = direct.timestamp.clone();
    assert_eq!(
        written, direct,
        "除 timestamp 外逐字段相等（判定单源，无第二份实现）"
    );
}

/// 边界（AC-15）：变更集注入——`changed = [文件A]` → `scan.changed_files == 1` 且
/// 只判 A；`changed = []` → `noChanges`。
#[test]
fn 变更集注入() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());
    let changed = vec!["src/billing/x.ts".to_owned()];
    let outcome = run(temp.path(), "demo", changed, CancelFlag::never()).expect("runner 不 Err");
    let report = read_report(&outcome.report_ref.expect("报告应落盘"));
    assert_eq!(report.scan.changed_files, 1, "变更集计数 1");
    assert_eq!(report.scan.scanned_files, 1, "只判变更集内文件");
    assert_eq!(report.errors.len(), 1, "变更集内的违例照报");

    let no_change =
        run(temp.path(), "demo", Vec::new(), CancelFlag::never()).expect("runner 不 Err");
    let report = read_report(&no_change.report_ref.expect("报告应落盘"));
    assert_eq!(
        report.status,
        ArchiCheckStatus::NoChanges,
        "零变更集 ⇒ noChanges（不降级为假通过）"
    );
}

// ---------------------------------------------------------------------------
// 边界：反馈文本有界
// ---------------------------------------------------------------------------

/// 边界（AC-12）：12 条违例（其中一条聚合 40 处命中）→ 文本长度 ≤
/// `MAX_REPORT_CHARS`，每条至多两处 `file:line`，全量明细只可从报告文件回查。
#[test]
fn 反馈文本有界() {
    let temp = TempDir::new().expect("建临时目录失败");
    let mut model = String::new();
    for index in 0..12 {
        model.push_str(&format!(
            "[element.\"Source{index}\"]\nkind = \"module\"\ngate = \"strict\"\npath = [\"./src/s{index}/\"]\n\n"
        ));
        model.push_str(&format!(
            "[element.\"Target{index}\"]\nkind = \"module\"\ngate = \"off\"\npath = [\"./src/t{index}/\"]\n\n"
        ));
    }
    write_model(temp.path(), &model);
    for index in 0..12 {
        write(
            temp.path(),
            &format!("src/t{index}/y.ts"),
            "export const y = 1;\n",
        );
        let fan_out = if index == 0 { 40 } else { 1 };
        for file in 0..fan_out {
            write(
                temp.path(),
                &format!("src/s{index}/f{file:02}.ts"),
                &format!("import {{ y }} from '../t{index}/y';\n"),
            );
        }
    }

    let mut changed: Vec<String> = Vec::new();
    for index in 0..12 {
        let fan_out = if index == 0 { 40 } else { 1 };
        for file in 0..fan_out {
            changed.push(format!("src/s{index}/f{file:02}.ts"));
        }
    }
    let outcome = run(temp.path(), "demo", changed, CancelFlag::never()).expect("runner 不 Err");
    assert!(!outcome.passed, "12 条违例 ⇒ 失败");
    assert!(
        outcome.diagnostics.chars().count() <= MAX_REPORT_CHARS,
        "文本长度 {} 超过上限 {MAX_REPORT_CHARS}",
        outcome.diagnostics.chars().count()
    );
    assert!(
        outcome.diagnostics.contains("另 38 处"),
        "聚合条目的余量以「另 N 处」收口：{}",
        outcome.diagnostics
    );
    let report = read_report(&outcome.report_ref.expect("全量明细在报告文件"));
    assert_eq!(report.errors.len(), 12, "报告保留全量条目");
    assert_eq!(
        report.errors[0].occurrences.len(),
        40,
        "聚合条目的 40 处命中点全量在报告内"
    );
}

/// 边界：单条 `message` > 1000 chars（超长 FQN）→ 文本仍截断到上限内且不 panic
/// （不出现 UTF-8 边界截断崩）。
#[test]
fn 超长单条message() {
    let temp = TempDir::new().expect("建临时目录失败");
    // 扁平原名（无点 ⇒ 无层级，避免 orphanHierarchy 抢先停摆）
    let long_fqn = "长".repeat(1200);
    write_model(
        temp.path(),
        &format!(
            "[element.\"Auth\"]\nkind = \"module\"\ngate = \"off\"\npath = [\"./src/auth/\"]\n\n[element.\"{long_fqn}\"]\nkind = \"module\"\ngate = \"strict\"\npath = [\"./src/long/\"]\n"
        ),
    );
    write(
        temp.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );
    write(
        temp.path(),
        "src/long/x.ts",
        "import { token } from '../auth/token';\n",
    );

    let outcome = run(
        temp.path(),
        "demo",
        vec!["src/long/x.ts".to_owned()],
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    assert!(!outcome.passed, "超长元素名的违例仍失败");
    assert!(
        outcome.diagnostics.chars().count() <= MAX_REPORT_CHARS,
        "超长文本仍截断到上限内"
    );
    assert!(
        outcome.diagnostics.ends_with("（已截断，全量见报告文件）"),
        "截断留痕尾注在文本末尾（实际长度 {}）",
        outcome.diagnostics.chars().count()
    );
}

// ---------------------------------------------------------------------------
// 异常：写盘失败降级与取消
// ---------------------------------------------------------------------------

/// 异常（AC-14）：报告目录位置被普通文件占位 → `Ok`（不 `Err`）、`passed` 与
/// `diagnostics` 与正常一致、`report_ref == None`、`report_dir` 照常。
#[test]
fn 写盘失败降级() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());
    let blocking = report_dir(temp.path(), "demo");
    fs::create_dir_all(blocking.parent().expect("父目录")).expect("建父目录失败");
    fs::write(&blocking, "占位普通文件\n").expect("写占位文件失败");

    let outcome = run(
        temp.path(),
        "demo",
        vec!["src/billing/x.ts".to_owned()],
        CancelFlag::never(),
    )
    .expect("降级不返回 Err");
    assert!(!outcome.passed, "结论保留（strict 违例仍失败）");
    assert!(
        outcome.diagnostics.contains("Billing → Auth"),
        "违例明细保留：{}",
        outcome.diagnostics
    );
    assert_eq!(outcome.report_ref, None, "落盘失败 ⇒ report_ref 为 None");
    assert_eq!(
        outcome.report_dir,
        blocking.to_string_lossy(),
        "report_dir 照常为预期目录"
    );
}

/// 异常（AC-13 / D18）：`cancel` 预置 → `Ok(outcome)` 且 `fault ==
/// Some(RunFault::Stopped)`（取消不以 `Err` 表达）。
#[test]
fn 取消落fault() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model(
        temp.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(temp.path(), "src/a.ts", "export const a = 1;\n");
    let cancel = CancelFlag::never();
    cancel.handle().set();
    let outcome = run(temp.path(), "demo", Vec::new(), cancel).expect("取消不返回 Err");
    assert_eq!(
        outcome.fault,
        Some(RunFault::Stopped),
        "取消落 fault（正常返回）"
    );
    assert!(!outcome.passed, "取消不冒充通过");
    assert_eq!(outcome.report_ref, None, "取消不产报告");
}

// ---------------------------------------------------------------------------
// 边界：零进程 / 零第二套判定（源码自证）
// ---------------------------------------------------------------------------

/// 边界（AC-14 零进程）：clean / warnings / errors / skipped 四态 → `fault` 全
/// `None`；`runner.rs` 源码不含任何进程创建面。
#[test]
#[allow(non_snake_case)]
fn 生产路径fault恒None且零进程() {
    let clean = TempDir::new().expect("建临时目录失败");
    write_model(
        clean.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(clean.path(), "src/a.ts", "export const a = 1;\n");

    let warnings = TempDir::new().expect("建临时目录失败");
    write_model(
        warnings.path(),
        "[element.\"Auth\"]\nkind = \"module\"\ngate = \"off\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\ngate = \"warn\"\npath = [\"./src/billing/\"]\n",
    );
    write(
        warnings.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );
    write(
        warnings.path(),
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );

    let errors = TempDir::new().expect("建临时目录失败");
    strict_fixture(errors.path());

    let skipped = TempDir::new().expect("建临时目录失败");
    write(skipped.path(), "src/a.ts", "export const a = 1;\n");

    for (tag, root, changed) in [
        ("clean", clean.path(), vec!["src/a.ts".to_owned()]),
        (
            "warnings",
            warnings.path(),
            vec!["src/billing/x.ts".to_owned()],
        ),
        ("errors", errors.path(), vec!["src/billing/x.ts".to_owned()]),
        ("skipped", skipped.path(), vec!["src/a.ts".to_owned()]),
    ] {
        let outcome = run(root, "demo", changed, CancelFlag::never())
            .unwrap_or_else(|error| panic!("{tag} 应正常返回：{error}"));
        assert_eq!(outcome.fault, None, "{tag} 态 fault 恒 None（零进程）");
    }

    let source = include_str!("runner.rs");
    for needle in ["std::process", "Command::new", "tokio::process"] {
        assert!(
            !source.contains(needle),
            "runner 源码 MUST NOT 含进程创建面 {needle}"
        );
    }
}

/// 边界（AC-4 / AC-10）：`runner.rs` 零归属 / 定级 / `status` 推导实现——`status` 只从
/// 报告读取，`passed` 只经 `report.passed()`（门禁布尔单点，含 error 档判据）。
#[test]
fn 零第二套判定() {
    let source = include_str!("runner.rs");
    for forbidden in ["owner_of", "ArchiDriftKind", "derive_status", "OwnerIndex"] {
        assert!(
            !source.contains(forbidden),
            "runner 源码 MUST NOT 含判定面实现 {forbidden}"
        );
    }
    assert!(
        source.contains("check(archi::drift::CheckInput"),
        "判定必须经 archi::drift::check 单点"
    );
    assert_eq!(
        source.matches("report.passed()").count(),
        1,
        "passed 只经报告门禁布尔单点"
    );
    assert!(
        !source.contains("errors.is_empty() && report.model.structural_errors.is_empty()"),
        "零第二份门禁判定（errors / 结构错双判已收进 `Report::passed`）"
    );
}

// ---------------------------------------------------------------------------
// 边界：构造面 / 根边界 / 槽位隔离
// ---------------------------------------------------------------------------

/// 边界：`LocalArchiCheck::new()` 与 `default()` 行为等价（同输入同 outcome 的
/// 结论面），零参构造不触盘、不 panic。
#[test]
fn 构造面等价() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());
    let by_new = block_on(LocalArchiCheck::new().run(
        &temp.path().to_string_lossy(),
        "demo",
        ArchiCheckMode::Incremental,
        vec!["src/billing/x.ts".to_owned()],
        CancelFlag::never(),
    ))
    .expect("new 不 Err");
    let by_default = block_on(<LocalArchiCheck as Default>::default().run(
        &temp.path().to_string_lossy(),
        "demo",
        ArchiCheckMode::Incremental,
        vec!["src/billing/x.ts".to_owned()],
        CancelFlag::never(),
    ))
    .expect("default 不 Err");

    let ArchiCheckOutcome {
        passed: new_passed,
        fault: new_fault,
        report_dir: new_dir,
        ..
    } = unwrap_check(by_new);
    let ArchiCheckOutcome {
        passed: default_passed,
        fault: default_fault,
        report_dir: default_dir,
        ..
    } = unwrap_check(by_default);
    assert_eq!(new_passed, default_passed, "结论一致");
    assert_eq!(new_fault, default_fault, "fault 一致");
    assert_eq!(new_dir, default_dir, "报告目录一致");
}

/// 边界：`root` 指向不存在路径 → `Ok`（skipped）且不 panic；`name` 空串 → 报告
/// 目录派生结果可判。
#[test]
fn 根边界() {
    let temp = TempDir::new().expect("建临时目录失败");
    let missing = temp.path().join("no-such-root");
    let outcome = run(&missing, "demo", Vec::new(), CancelFlag::never()).expect("不 panic");
    assert!(outcome.passed, "无模型 ⇒ skipped ⇒ 不失败");
    assert_eq!(outcome.diagnostics, "未检查（无模型）", "skipped 逐字文案");

    let named = TempDir::new().expect("建临时目录失败");
    write_model(
        named.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(named.path(), "src/a.ts", "export const a = 1;\n");
    let outcome = run(named.path(), "", Vec::new(), CancelFlag::never()).expect("不 panic");
    assert!(
        outcome
            .report_dir
            .starts_with(&*named.path().to_string_lossy()),
        "空 name 的目录派生仍在 root 内：{}",
        outcome.report_dir
    );
}

/// 边界（AC-14）：一次 `run` 后 `reports/test` / `reports/baseline` 零创建（与
/// `report_test` 的写盘面单点交叉闭合）。
#[test]
fn 槽位隔离() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());
    let _ = run(
        temp.path(),
        "demo",
        vec!["src/billing/x.ts".to_owned()],
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    assert!(
        !change_reports(temp.path(), "demo", ReportSlot::Test).exists(),
        "reports/test 零创建"
    );
    assert!(
        !change_reports(temp.path(), "demo", ReportSlot::Baseline).exists(),
        "reports/baseline 零创建"
    );
    assert!(
        report_dir(temp.path(), "demo").is_dir(),
        "只创建 reports/archi"
    );
}

// ===========================================================================
// 试点元素与契约字段面（`module-api-contract-format` / AC-13 / AC-16 / D18 / D23）
//
// `file_stem` 的实现体迁入 `runner.rs` 的 `impl LocalArchiCheck`（`report.rs` 零副本），
// 故它的**行为断言只在**本文件；`compose_text` / `write_report` 的可见性、生成物
// `.i.rs` 的签名见证与 `api_findings` 对 `passed` 的零影响也在此收口。
// ===========================================================================

use archi::drift::report::ArchiApiFindingKind;

/// 落一份契约 md（`<archi_models_dir>/<分层目录…>/<叶段>.md`；目录取 FQN 祖先链去根段）。
fn write_contract(root: &Path, fqn: &str, content: &str) {
    let path = archi::api::paths::contract_path(root, fqn).expect("合法 FQN");
    let relative = path
        .strip_prefix(root)
        .expect("repo 相对路径")
        .to_string_lossy()
        .replace('\\', "/");
    write(root, &relative, content);
}

/// 落一份**接口定义文件**（`<叶段>.schema.json`，手写真相；空留白形态即合法最小件）。
///
/// 判据面只在「`api = declared` ∧ schema 在盘」时纳管——需要一条**纳管档**判据的夹具
/// 必须先把接口文件放到盘上。
fn write_schema(root: &Path, fqn: &str) {
    let path = archi::api::paths::schema_path(root, fqn).expect("合法 FQN");
    let relative = path
        .strip_prefix(root)
        .expect("repo 相对路径")
        .to_string_lossy()
        .replace('\\', "/");
    write(
        root,
        &relative,
        &format!(
            "{{\n  \"$id\": \"{fqn}.schema.json\",\n  \"title\": \"{fqn}\",\n  \
             \"$defs\": {{}},\n  \"properties\": {{}}\n}}\n"
        ),
    );
}

/// 与代码签名**不一致**的接口定义（`file_stem` 的返回位声明为 `integer`）。
///
/// 判据面的事实源是 `.schema.json`（手写真相），故不一致必须落在接口文件上——文档
/// `<叶段>.md` 只写理由、零结构，改了它不影响任何判据。
fn write_mismatched_schema(root: &Path, fqn: &str) {
    let path = archi::api::paths::schema_path(root, fqn).expect("合法 FQN");
    let relative = path
        .strip_prefix(root)
        .expect("repo 相对路径")
        .to_string_lossy()
        .replace('\\', "/");
    write(
        root,
        &relative,
        &format!(
            "{{\n  \"$id\": \"{fqn}.schema.json\",\n  \"title\": \"{fqn}\",\n  \
             \"$defs\": {{}},\n  \"properties\": {{\n    \"file_stem\": {{\n      \
             \"x-function\": {{\n        \"owner\": \"LocalArchiCheck\",\n        \
             \"params\": [{{ \"name\": \"timestamp\", \"schema\": {{ \"type\": \"string\" }} }}],\n        \
             \"returns\": {{ \"type\": \"integer\" }}\n      }}\n    }}\n  }}\n}}\n"
        ),
    );
}

/// 单元素模型（含祖先链声明，避免 `orphanHierarchy` 结构错）。
fn declared_chain_model(fqn: &str, element_root: &str, api: &str) -> String {
    let segments: Vec<&str> = fqn.split('.').collect();
    let mut model = String::new();
    for (index, _segment) in segments.iter().enumerate() {
        let prefix = segments[..=index].join(".");
        let last = index + 1 == segments.len();
        let (kind, gate, path, api_line) = if last {
            (
                "module",
                "warn",
                format!("[\"{element_root}\"]"),
                format!("api = \"{api}\"\n"),
            )
        } else if index == 0 {
            ("package", "off", "[]".to_owned(), String::new())
        } else {
            ("domain", "off", "[]".to_owned(), String::new())
        };
        model.push_str(&format!(
            "[element.\"{prefix}\"]\nkind = \"{kind}\"\ngate = \"{gate}\"\n{api_line}path = {path}\n\n"
        ));
    }
    model
}

/// 与代码签名一致的试点契约（1 op `file_stem` + 1 类型）。
fn pilot_contract(fqn: &str) -> String {
    format!(
        "# {fqn}\n\n## 职能\n\n门禁执行体。\n\n## 操作\n\n### file_stem\n\n```json api-op\n\
         {{\"params\": [{{\"name\": \"timestamp\", \"schema\": {{\"type\": \"string\"}}}}], \
         \"returns\": {{\"type\": \"string\"}}}}\n```\n\n## 类型\n\n```json api-types\n\
         {{\"LocalArchiCheck\": {{\"type\": \"object\", \"properties\": {{}}}}}}\n```\n"
    )
}

/// 与代码签名**不一致**的契约（`file_stem` 的返回位声明为 `integer`）。
fn mismatched_contract(fqn: &str) -> String {
    format!(
        "# {fqn}\n\n## 操作\n\n### file_stem\n\n```json api-op\n\
         {{\"params\": [{{\"name\": \"timestamp\", \"schema\": {{\"type\": \"string\"}}}}], \
         \"returns\": {{\"type\": \"integer\"}}}}\n```\n"
    )
}

/// 试点形态树（模型 + 入口 + 契约），返回（临时目录，试点 FQN）。
fn pilot_tree() -> (TempDir, &'static str) {
    let fqn = "App.Backend.Infra.ArchiRuntime";
    let temp = TempDir::new().expect("建临时目录失败");
    write_model(
        temp.path(),
        &declared_chain_model(fqn, "crates/infra/archi/", "declared"),
    );
    write(
        temp.path(),
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    write_contract(temp.path(), fqn, &pilot_contract(fqn));
    (temp, fqn)
}

/// 正向（AC-13）：`LocalArchiCheck::file_stem` 的紧凑形态（三个真实时间戳）——过滤出
/// ASCII 数字 + `T` + `Z`，无冒号 / 短横线。
#[test]
fn file_stem紧凑形态() {
    for (timestamp, expected) in [
        ("2026-10-20T08:31:12Z", "20261020T083112Z"),
        ("2026-10-31T00:00:00+00:00", "20261031T0000000000"),
        ("2026-10-20T08:31:12.1234567Z", "20261020T0831121234567Z"),
    ] {
        let stem = LocalArchiCheck::file_stem(timestamp);
        assert_eq!(stem, expected, "{timestamp} 的紧凑形态");
        assert!(!stem.contains(':'), "结果无冒号：{stem}");
        assert!(!stem.contains('-'), "结果无短横线：{stem}");
    }
    let with_offset = LocalArchiCheck::file_stem("2026-10-31T00:00:00+00:00");
    assert!(
        with_offset
            .chars()
            .all(|character| character.is_ascii_digit() || character == 'T' || character == 'Z'),
        "带时区偏移的输入也只留数字 / T / Z：{with_offset}"
    );
    assert!(
        with_offset.starts_with("20261031T"),
        "日期与时间段的数字原序保留：{with_offset}"
    );
}

/// 边界（AC-13）：空输入退化 `report`；零数字零 T/Z 的输入同样退化；单字符 `T` / `Z`
/// 不退化。
#[test]
fn file_stem空输入退化() {
    assert_eq!(LocalArchiCheck::file_stem(""), "report", "空串退化");
    assert_eq!(LocalArchiCheck::file_stem("abc"), "report", "零字符集退化");
    assert_eq!(
        LocalArchiCheck::file_stem("中文时间"),
        "report",
        "非 ASCII 退化"
    );
    assert_eq!(
        LocalArchiCheck::file_stem("\u{0}\n\t"),
        "report",
        "控制字符退化"
    );
    assert_eq!(
        LocalArchiCheck::file_stem("T"),
        "T",
        "有字符即不退化（判据只看字符集）"
    );
    assert_eq!(LocalArchiCheck::file_stem("Z"), "Z", "Z 单独在场亦不退化");
    assert_eq!(
        LocalArchiCheck::file_stem("2026t10z"),
        "202610",
        "小写 t / z 不在字符集内（剥掉）"
    );
    assert_eq!(
        LocalArchiCheck::file_stem("abcT123Zdef"),
        "T123Z",
        "非时间戳文本按字符集过滤（不做格式校验）"
    );
}

/// 边界（AC-13）：路径安全——任意输入下结果不含平台非法字符、超长输入不 panic
/// （纯字符过滤，不截断）。
#[test]
fn file_stem路径安全() {
    let inputs = [
        "2026-10-20T08:31:12Z",
        "abc/def\\ghi:jkl*mno?pqr\"stu<vwx>yz|",
        "2026-10-20T08:31:12Z 含 中文 与 emoji 🎯",
    ];
    for input in inputs {
        let stem = LocalArchiCheck::file_stem(input);
        for forbidden in [":", "/", "\\", "*", "?", "\"", "<", ">", "|"] {
            assert!(
                !stem.contains(forbidden),
                "{input:?} 的结果 {stem} MUST NOT 含 {forbidden}"
            );
        }
    }

    let long = "9".repeat(1200);
    let stem = LocalArchiCheck::file_stem(&long);
    assert_eq!(stem.len(), 1200, "超长纯数字全保留（不 panic、不截断）");
    let long_mixed = format!("{}T{}Z", "7".repeat(600), "8".repeat(600));
    let stem = LocalArchiCheck::file_stem(&long_mixed);
    assert_eq!(stem.len(), 1202, "超长混合输入的数字与 T / Z 全保留");
}

/// 边界（AC-16 / D23）：`file_stem` 已提升为 `pub` 且只有一处实现——`report.rs` 零
/// `fn file_stem` 定义；生成物 `.i.rs` 内的签名见证指向它（契约与实现的编译期绑定），
/// 且类型与构造器也**只**来自生成物。
#[test]
fn file_stem可见性与实现单点() {
    // `pub` 生效：可作函数值取用（签名与本 crate 外可见）
    let stem: fn(&str) -> String = LocalArchiCheck::file_stem;
    assert_eq!(stem("2026-10-20T08:31:12Z"), "20261020T083112Z");

    let runner = include_str!("runner.rs");
    assert!(
        runner.contains("pub fn file_stem(timestamp: &str) -> String"),
        "实现体在 runner.rs 的 impl 内且为 pub"
    );
    assert!(
        !include_str!("report.rs").contains("fn file_stem"),
        "report.rs 零 file_stem 定义（非复制）"
    );

    let generated = include_str!("lib.i.rs");
    assert!(
        generated.contains("const _: fn(&str) -> String = super::LocalArchiCheck::file_stem;"),
        "生成物内的签名见证指向 file_stem：{generated}"
    );
    assert!(
        generated
            .contains("const _: fn() -> super::LocalArchiCheck = super::LocalArchiCheck::new;"),
        "生成物内的构造器见证在案（签名不符即 E0308）"
    );
    assert!(
        generated.contains("pub struct LocalArchiCheck;"),
        "类型定义只来自生成物（手写侧无第二份）"
    );
    assert!(
        generated.contains("pub fn new() -> Self"),
        "构造器由生成物产出"
    );
    assert!(
        !runner.contains("pub struct LocalArchiCheck"),
        "手写侧零 `pub struct LocalArchiCheck` 定义（否则 E0255）"
    );
    assert!(
        !runner.contains("pub use"),
        "本地引用面零第二出口（判据串锚全串 `pub use`，非复合串）：\
         `runner.rs` 只以普通 `use crate::LocalArchiCheck;` 引入该名供本文件 `impl` 块解析，\
         `LocalArchiCheck` 由 `lib.rs` 的 `pub use api_gen::*;` 单点提供"
    );
    assert!(
        runner.contains("use crate::LocalArchiCheck;"),
        "正面锚在案：该名确以普通 `use` 引入（否定断言非恒真自证）"
    );
}

/// 异常（空转禁例 / AC-30 ④ / D38）：上一用例的否定判据 MUST **可判红**——把普通 `use`
/// 引入误写成带可见性前缀的形态，以及仅排版变化（前缀与路径分行）的形态漂移，都必须被
/// 同一判据捕获。本用例以**同一判据单独求值**证明其判据力：复合串形态对这两类注入为
/// **绿**（空转），全串形态为**红**。
#[test]
fn 全串pub_use判据可判红() {
    let runner = include_str!("runner.rs");

    // 注入按**行**求值（逐行前缀匹配）：以含换行的字面针做 `replacen` 会把行尾与空行
    // 纳入匹配面；逐行匹配只剩「行首前缀」一个自由度。
    fn inject(source: &str, replacement: &str) -> String {
        let needle = "use crate::LocalArchiCheck;";
        let mut hit = false;
        let mut out = String::with_capacity(source.len() + replacement.len());
        for line in source.lines() {
            if line.trim_start().starts_with(needle) && !line.contains("pub use") {
                out.push_str(replacement);
                hit = true;
            } else {
                out.push_str(line);
            }
            out.push('\n');
        }
        assert!(hit, "注入前提：产品面以普通 `use` 引入该名");
        out
    }

    assert!(
        runner.contains("use crate::LocalArchiCheck;"),
        "产品面以普通 `use` 引入该名"
    );

    // ① 全形误写：复合串判据（旧形态）**绿**、全串判据（新形态）**红**
    let reexported = inject(runner, "pub use crate::LocalArchiCheck;");
    assert!(
        reexported.contains("pub use"),
        "判据力自证：全串 `pub use` 判据在本注入下必红（上一用例的断言即此判据）"
    );
    assert!(
        reexported
            .lines()
            .any(|line| line.starts_with("pub use crate::")),
        "注入形态落在行首（可被形态漂移观察到）"
    );

    // ② 仅排版漂移（前缀与路径分行）：复合串失配而全串仍命中
    let wrapped = inject(runner, "pub use \ncrate::LocalArchiCheck;");
    assert!(
        !wrapped.contains("pub use crate::LocalArchiCheck;"),
        "排版漂移令复合串失配 ⇒ 形态漂移对旧判据不可见"
    );
    assert!(
        wrapped.contains("pub use"),
        "排版漂移下全串判据仍命中 ⇒ 形态漂移可见"
    );

    // ③ 产品面零带前缀再导出：两处判据的被检文件 MUST 分列（生成物侧断言见
    //    `透传查表值经paths单点`，此处不动生成物）
    assert!(!runner.contains("pub use"), "工作树产品面本身零 `pub use`");
}

/// 边界（D23）：`compose_text` 保持私有、不进契约（生成物内零 `compose_text` 见证，
/// 源码内无可见性前缀）。
#[test]
fn compose_text保持私有() {
    let source = include_str!("runner.rs");
    assert!(
        source.contains("fn compose_text(report: &ArchiDriftReport"),
        "compose_text 在案"
    );
    assert!(
        !source.contains("pub fn compose_text") && !source.contains("pub(crate) fn compose_text"),
        "compose_text MUST NOT 带可见性前缀（私有实现细节）"
    );
    let generated = include_str!("lib.i.rs");
    assert!(
        !generated.contains("compose_text"),
        "生成物内零 compose_text 见证（不进契约）：{generated}"
    );
    assert!(
        !include_str!("lib.rs").contains("compose_text"),
        "lib.rs 不导出 compose_text"
    );
}

/// 边界（事实校准 11）：`write_report` 仍 `pub(crate)` 且不进契约（`lib.rs` 无
/// `pub use report::write_report`；生成物内零见证）。
#[test]
fn write_report不进契约() {
    assert!(
        include_str!("report.rs").contains("pub(crate) fn write_report("),
        "write_report 可见性零变化（pub(crate)）"
    );
    assert!(
        !include_str!("lib.rs").contains("write_report"),
        "lib.rs MUST NOT 导出 write_report（E0364 反例不在案）"
    );
    assert!(
        !include_str!("lib.i.rs").contains("write_report"),
        "crateOnly 可见性 ⟹ 不进契约"
    );
}

/// 正向（AC-13）：试点形态（模型 + 入口 + 契约 + 生成物）→ `run` 的 `passed == true`
/// 且报告 `api_findings` 为空（十判据零命中）。
#[test]
fn 试点元素判据零命中() {
    let (temp, _fqn) = pilot_tree();

    let outcome = run(
        temp.path(),
        "demo",
        vec!["crates/infra/archi/src/lib.rs".to_owned()],
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    assert!(outcome.passed, "试点元素判据零命中 ⇒ passed");
    let reference = outcome.report_ref.expect("报告应落盘");
    let report = read_report(&reference);
    assert!(
        report.api_findings.is_empty(),
        "试点元素十判据零命中：{:?}",
        report
            .api_findings
            .iter()
            .map(|finding| (finding.kind, finding.message.clone()))
            .collect::<Vec<_>>()
    );
    assert_eq!(report.version, 3, "报告版本 3（REPORT_VERSION）");
}

/// 正向（AC-6 / AC-13）：`run` 产出的报告 `api_findings` 只把 `status` 抬到 `warnings`
/// （契约在案元素的判据纳管），**不影响** `passed` / `diagnostics` 的结论面——契约不一致
/// 时槽位非空，`errors` 面与无契约形态逐值相等。
#[test]
fn api_findings不影响passed() {
    let fqn = "App.Backend.Infra.ArchiRuntime";

    // 树一：无契约目录（契约面未启用）
    let baseline = TempDir::new().expect("建临时目录失败");
    write_model(
        baseline.path(),
        &declared_chain_model(fqn, "crates/infra/archi/", "declared"),
    );
    write(
        baseline.path(),
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    let before = run(
        baseline.path(),
        "demo",
        vec!["crates/infra/archi/src/lib.rs".to_owned()],
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    let before_report = read_report(&before.report_ref.clone().expect("报告应落盘"));

    // 树二：同一代码 + 不一致契约
    let with_contract = TempDir::new().expect("建临时目录失败");
    write_model(
        with_contract.path(),
        &declared_chain_model(fqn, "crates/infra/archi/", "declared"),
    );
    write(
        with_contract.path(),
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    write_contract(with_contract.path(), fqn, &mismatched_contract(fqn));
    write_mismatched_schema(with_contract.path(), fqn);
    let after = run(
        with_contract.path(),
        "demo",
        vec!["crates/infra/archi/src/lib.rs".to_owned()],
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    let after_report = read_report(&after.report_ref.clone().expect("报告应落盘"));

    assert!(before_report.api_findings.is_empty(), "无契约面 ⇒ 空槽位");
    assert!(
        !after_report.api_findings.is_empty(),
        "不一致契约 ⇒ 非空槽位：{:?}",
        after_report
            .api_findings
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>()
    );
    assert!(
        after_report
            .api_findings
            .iter()
            .any(|finding| finding.kind == ArchiApiFindingKind::ApiSignatureMismatch),
        "非空槽位由签名不符构成"
    );
    assert!(before.passed, "无契约面 ⇒ 门禁布尔为真（既有用例零改动）");
    assert!(
        !after.passed,
        "error 档判据（签名不符）纳管 ⇒ 门禁布尔为假（旧「不影响 passed」语义反转）"
    );
    // 文本面：两侧同属「通过」摘要（passed 同真的表达），差异只在 status 词——契约判据
    // 不逐条进反馈文本（逐条事实在报告文件里）
    assert!(
        before
            .diagnostics
            .contains("架构检查通过（mode=incremental status=clean"),
        "无契约面 ⇒ clean 摘要：{}",
        before.diagnostics
    );
    assert!(
        !after
            .diagnostics
            .contains("架构检查通过（mode=incremental status=warnings"),
        "error 档判据不再走「通过」摘要：{}",
        after.diagnostics
    );
    assert!(
        !after.diagnostics.contains("apiSignatureMismatch"),
        "反馈文本零契约词汇（判据不逐条进 diagnostics）：{}",
        after.diagnostics
    );
    assert_eq!(
        before_report.status,
        ArchiCheckStatus::Clean,
        "无契约面 ⇒ clean"
    );
    assert_eq!(
        after_report.status,
        ArchiCheckStatus::Errors,
        "error 档判据纳管 ⇒ errors"
    );
    assert_eq!(before_report.errors, after_report.errors, "errors 面零变化");
}

/// 边界（AC-4）：`ArchiCheckOutcome` 的五字段面（`passed` / `diagnostics` / `fault` /
/// `report_dir` / `report_ref`）不含契约槽位——槽位只在报告文件里；`passed` 的派生
/// 单点只读 `report.passed()`（源码自证，零第二份双判）。
#[test]
fn 槽位不进outcome且passed派生单点() {
    let source = include_str!("runner.rs");
    assert!(
        !source.contains("api_findings"),
        "runner.rs 内零 api_findings 引用（槽位由 drift 装配、只随报告落盘）"
    );
    assert!(
        source.contains("let passed = report.passed();"),
        "passed 只经报告门禁布尔单点"
    );
    assert!(
        !source.contains("api_findings.is_empty()"),
        "runner 侧零契约槽位直读（判定归 `Report::passed`）"
    );
}

/// 边界（AC-16 零债务消解）：`ArchiCheckRunner` 实现体、`FIX_HINT` / `TRUNCATED` 常量
/// 与报告装配逻辑逐字未变——源码自证零新增判定分支、零第二套文本装配。
#[test]
fn 实现体与常量零新增分支() {
    let source = include_str!("runner.rs");
    for needle in [
        "const FIX_HINT: &str = \"先按模型改代码；若真实设计如此，应回到 dev-design 补模型声明，",
        "const TRUNCATED: &str = \"…（已截断，全量见报告文件）\";",
        "impl ArchiCheckRunner for LocalArchiCheck {",
        "let report_ref = write_report(root_path, &name, &report).ok();",
        "let passed = report.passed();",
        "let diagnostics = compose_text(&report, report_ref.as_deref());",
    ] {
        assert!(source.contains(needle), "实现体逐字在案：{needle}");
    }
    // 四种 `status` 分支的文本装配在 `compose_text` 内单点（零第二处拼装）
    assert_eq!(
        source.matches("fn compose_text").count(),
        1,
        "compose_text 单点定义"
    );
    assert_eq!(
        source.matches("ArchiCheckStatus::").count(),
        5,
        "status 四分支 + 一处 use（零新增分支）"
    );
    assert!(
        !source.contains("api_findings") && !source.contains("ArchiApiFinding"),
        "runner.rs 零契约判据引用（零新增分支）"
    );
}

// ---------------------------------------------------------------------------
// 透传查表值经 `paths` 单点（D40 / D48）
// ---------------------------------------------------------------------------

/// 边界（**D40 / D48**）：透传查表值（`ModuleRef.name` / `module_path`）与 TS specifier
/// 一律取自 `paths` 的三个单点函数——执行面（`runner.rs` / `report.rs`）**零二次派生**
/// 与零 FQN 派生：本 crate 内零 `rsplit('.')` / 零 `replace('.', "::")`（把 FQN 点分段当
/// 语言路径即非法）；试点元素的生成物零透传条目（契约无 `api-reexport`），故
/// `crates/infra/archi.i.rs` 内零 `pub use`。
#[test]
fn 透传查表值经paths单点() {
    use archi::api::paths::{rust_module_path, ts_import_specifier, EntryForm};

    // ① 两值单点的逐字形态（真值源在本 crate 外，本 crate 只消费）
    assert_eq!(
        rust_module_path("crates/infra/archi"),
        "crate::archi",
        "Rust 透传模块路径取 `<root>` 末段（MUST NOT 用 FQN 点分段）"
    );
    assert_eq!(
        rust_module_path("crates/core/archi"),
        "crate::archi",
        "两个同名末段的不同 crate 给同一模块路径（跨 crate 父子另由 `apiNestedCrossCrate` 判）"
    );
    assert_eq!(
        ts_import_specifier(EntryForm::SubdirModule, "archi"),
        "../archi.i",
        "TS 目录形态 specifier"
    );
    assert_eq!(
        ts_import_specifier(EntryForm::SingleFile, "architecture.tsx"),
        "./architecture.tsx.i",
        "TS 单文件形态 specifier（带扩展名合法且必需）"
    );

    // ② 试点元素的生成物零透传条目（契约无 `api-reexport`）
    let pilot = include_str!("lib.i.rs");
    assert!(
        !pilot.contains("pub use "),
        "试点契约零透传条目 ⇒ 生成物零 `pub use`：\n{pilot}"
    );

    // ③ 执行面零二次派生：本 crate 零 FQN 点分段当语言路径的形态
    for (path, source) in [
        ("runner.rs", include_str!("runner.rs")),
        ("report.rs", include_str!("report.rs")),
    ] {
        assert!(
            !source.contains("rsplit('.')"),
            "`{path}` 内零 `rsplit('.')`（FQN 派生的第二套命名，D40 明禁）"
        );
        assert!(
            !source.contains("replace('.', \"::\")"),
            "`{path}` 内零 `replace('.', \"::\")`（点分段冒充 Rust 路径即非法）"
        );
    }
}

// ===========================================================================
// 门禁布尔随 error 档判据变化（warn 档不阻断 / 存量 docMissing 债不阻断）
// ===========================================================================

/// 异常（AC-4）：仅 `warn` 档 apiFindings（`docMissing`）⇒ `passed == true` 且摘要
/// 仍为「通过」（OQ-5 的呈现缺口按现文案断言，MUST NOT 顺手修）。
///
/// 纳管口径 = `api = declared` ∧ `<叶段>.schema.json` 在盘，故 pending 落**空留白接口件**
/// 且**不落**派生 `<叶段>.md` ⇒ 唯一判据是 `docMissing`（warn 且纳管），`status` 抬到
/// `warnings` 而门禁仍通过。
#[test]
fn warn档判据不阻断门禁() {
    let temp = TempDir::new().expect("建临时目录");
    let pilot = "App.Backend.Infra.ArchiRuntime";
    let pending = "App.Backend.Infra.PendingRuntime";
    write_model(
        temp.path(),
        &format!(
            "{}\n[element.\"{pending}\"]\nkind = \"module\"\ngate = \"warn\"\npath = [\"crates/infra/pending/\"]\n",
            declared_chain_model(pilot, "crates/infra/archi/", "declared"),
        ),
    );
    write(
        temp.path(),
        "crates/infra/archi/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    write(
        temp.path(),
        "crates/infra/pending/src/lib.rs",
        "pub fn pending() -> String { String::new() }\n",
    );
    // 试点元素的载体在盘（自身零判据）；pending 的接口件在盘但派生 md 缺失 ⇒ `docMissing`
    write_contract(temp.path(), pilot, &pilot_contract(pilot));
    write_schema(temp.path(), pending);

    let outcome = run(
        temp.path(),
        "demo",
        vec!["crates/infra/pending/src/lib.rs".to_owned()],
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    let report = read_report(&outcome.report_ref.clone().expect("报告应落盘"));
    assert!(
        report
            .api_findings
            .iter()
            .any(|finding| finding.kind == ArchiApiFindingKind::DocMissing),
        "warn 档判据在案：{:?}",
        report
            .api_findings
            .iter()
            .map(|finding| finding.kind)
            .collect::<Vec<_>>()
    );
    assert_eq!(report.status, ArchiCheckStatus::Warnings, "纳管 ⇒ warnings");
    assert!(outcome.passed, "warn 档判据不阻断归档");

    // 呈现缺口（OQ-5）按现文案断言：只有 passed 被消费，判据不逐条进摘要
    assert!(
        outcome
            .diagnostics
            .contains("架构检查通过（mode=incremental status=warnings"),
        "摘要词随 status 抬到 warnings（呈现面零改动）：{}",
        outcome.diagnostics
    );
}

/// 边界（AC-5）：零入口文档的存量项目（43 条 `docMissing`）⇒ `passed == true`、
/// `status == clean`（存量债不被常态化为永久 warnings）。
#[test]
fn 存量docmissing不阻断门禁() {
    let temp = TempDir::new().expect("建临时目录");
    let mut model = String::from(
        "[element.\"App\"]
kind = \"package\"
path = []

[element.\"App.Core\"]
kind = \"domain\"
path = []

",
    );
    for index in 0..44 {
        model.push_str(&format!(
            "[element.\"App.Core.E{index:02}\"]\nkind = \"module\"\ngate = \"warn\"\npath = [\"src/e{index:02}/\"]\n\n"
        ));
        write(
            temp.path(),
            &format!("src/e{index:02}/src/lib.rs"),
            "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
        );
    }
    model.push_str("[element.\"App.Core.Pilot\"]\nkind = \"module\"\ngate = \"warn\"\npath = [\"src/pilot/\"]\n\n");
    write_model(temp.path(), &model);
    write(
        temp.path(),
        "src/pilot/src/lib.rs",
        "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
    );
    // 试点元素的接口文件把契约面打开（启用判据 = `api = declared` ∧ schema 在盘），
    // 该元素自身文档在盘、入口齐备 ⇒ 零判据；其余 44 个元素只有模型声明 ⇒ 各一条 `docMissing`
    write_contract(
        temp.path(),
        "App.Core.Pilot",
        &pilot_contract("App.Core.Pilot"),
    );
    write_schema(temp.path(), "App.Core.Pilot");

    let outcome = run(
        temp.path(),
        "demo",
        vec!["src/pilot/src/lib.rs".to_owned()],
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    let report = read_report(&outcome.report_ref.clone().expect("报告应落盘"));
    let doc_missing = report
        .api_findings
        .iter()
        .filter(|finding| finding.kind == ArchiApiFindingKind::DocMissing)
        .count();
    assert_eq!(
        doc_missing, 44,
        "44 个元素缺载体（分母口径）：{doc_missing}"
    );
    assert_eq!(
        report.status,
        ArchiCheckStatus::Clean,
        "`docMissing` 永不纳管 ⇒ status 停在 clean"
    );
    assert!(outcome.passed, "存量入口文档债不阻断归档");
}

// ---------------------------------------------------------------------------
// 全量观察口径（init-check-archi / AC-4）：`mode: Full` 的落盘 / 判定同源 /
// 变更集忽略 / 两态降级 / 两模式共存 / 映射单点（源自证）
// ---------------------------------------------------------------------------

/// 跑一次 runner（显式模式；`Err` 面原样返回，产出类型漂移即断言失败）。
fn run_mode(
    root: &Path,
    name: &str,
    mode: ArchiCheckMode,
    changed: Vec<String>,
    cancel: CancelFlag,
) -> Result<ArchiCheckOutcome, String> {
    let runner = LocalArchiCheck::new();
    let output = block_on(runner.run(&root.to_string_lossy(), name, mode, changed, cancel))?;
    match output {
        ToolStepOutput::ArchiCheck(outcome) => Ok(outcome),
        other => panic!("产出类型漂移（期望 ArchiCheck）：{other:?}"),
    }
}

/// 正向（AC-4 主判据）：真实模型 + `changed = []` + `Full` → 报告落
/// `reports/archi/<stem>.json`（`report_ref` 在盘）、报告 `mode = full`、
/// `base = None`、`change = Some(name)`、`scan.changed_files = 0`、
/// `scan.scanned_files` = 全根可判文件数（> 0）。
#[test]
fn 全量模式落盘与报告字段() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model(
        temp.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(temp.path(), "src/a.ts", "export const a = 1;\n");
    write(temp.path(), "src/b.ts", "export const b = 2;\n");

    let outcome = run_mode(
        temp.path(),
        "demo",
        ArchiCheckMode::Full,
        Vec::new(),
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    assert!(outcome.passed, "clean ⇒ passed");
    assert_eq!(outcome.fault, None, "生产路径 fault 恒 None");
    assert_eq!(
        outcome.report_dir,
        report_dir(temp.path(), "demo").to_string_lossy(),
        "report_dir 经 layout 槽位单点派生（两挂载点同树）"
    );
    let reference = outcome.report_ref.expect("全量也落盘");
    assert!(Path::new(&reference).is_file(), "报告文件应真实存在");

    let report = read_report(&reference);
    assert_eq!(report.mode, ArchiDriftMode::Full, "报告自述 mode = full");
    assert_eq!(report.base, None, "全量无基准（base = None）");
    assert_eq!(report.change.as_deref(), Some("demo"), "change = change 名");
    assert_eq!(report.scan.changed_files, 0, "全量 changed_files 恒 0");
    assert_eq!(report.scan.scanned_files, 2, "扫描全根可判文件数");
    assert_eq!(report.status, ArchiCheckStatus::Clean, "全量 clean");
}

/// 正向（AC-4 passed 派生）：全量三态 × `passed`——`clean` / `warnings` 通过，
/// `errors`（strict 违例）失败（与增量同一 `passed` 派生面）。
#[test]
fn 全量模式三态passed派生() {
    // clean
    let clean = TempDir::new().expect("建临时目录失败");
    write_model(
        clean.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(clean.path(), "src/a.ts", "export const a = 1;\n");
    let outcome = run_mode(
        clean.path(),
        "demo",
        ArchiCheckMode::Full,
        Vec::new(),
        CancelFlag::never(),
    )
    .expect("clean 不 Err");
    assert!(outcome.passed, "clean ⇒ passed");
    assert_eq!(
        read_report(&outcome.report_ref.expect("落盘")).status,
        ArchiCheckStatus::Clean
    );

    // warnings
    let warnings = TempDir::new().expect("建临时目录失败");
    write_model(
        warnings.path(),
        "[element.\"Auth\"]\nkind = \"module\"\ngate = \"off\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\ngate = \"warn\"\npath = [\"./src/billing/\"]\n",
    );
    write(
        warnings.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );
    write(
        warnings.path(),
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let outcome = run_mode(
        warnings.path(),
        "demo",
        ArchiCheckMode::Full,
        Vec::new(),
        CancelFlag::never(),
    )
    .expect("warnings 不 Err");
    assert!(outcome.passed, "warnings ⇒ passed = true");
    assert_eq!(
        read_report(&outcome.report_ref.expect("落盘")).status,
        ArchiCheckStatus::Warnings
    );

    // errors
    let errors = TempDir::new().expect("建临时目录失败");
    strict_fixture(errors.path());
    let outcome = run_mode(
        errors.path(),
        "demo",
        ArchiCheckMode::Full,
        Vec::new(),
        CancelFlag::never(),
    )
    .expect("errors 不 Err");
    assert!(!outcome.passed, "errors ⇒ passed = false");
    assert!(outcome.diagnostics.contains("Billing → Auth"));
    assert_eq!(
        read_report(&outcome.report_ref.expect("落盘")).status,
        ArchiCheckStatus::Errors
    );
}

/// 正向（AC-4 判定单源）：落盘的全量报告与同输入 `drift::check(CheckInput {
/// mode: Full, … })` 直出逐字段相等（仅 `timestamp` 允许不同）——全量不引入第二
/// 套判定。
#[test]
fn 全量报告与判定同源() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());

    let outcome = run_mode(
        temp.path(),
        "demo",
        ArchiCheckMode::Full,
        Vec::new(),
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    let reference = outcome.report_ref.expect("报告应落盘");
    let mut written = read_report(&reference);

    let direct = archi::drift::check(archi::drift::CheckInput {
        root: temp.path(),
        mode: ArchiDriftMode::Full,
        changed: &[],
        change: Some("demo"),
        cancel: CancelFlag::never(),
    })
    .expect("直出判定应成功");
    assert_eq!(direct.mode, ArchiDriftMode::Full, "直出亦全量");

    written.timestamp = direct.timestamp.clone();
    assert_eq!(
        written, direct,
        "除 timestamp 外逐字段相等（全量 = 同一判定 + 另一口径）"
    );
}

/// 异常（AC-4 反向钉住）：`Full` + 非空 `changed` → 变更集被忽略——`changed_files
/// = 0`、扫描全根、变更集内外的违例照报（全量不看编辑集）。
#[test]
fn 全量模式忽略变更集() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());

    let outcome = run_mode(
        temp.path(),
        "demo",
        ArchiCheckMode::Full,
        vec!["src/auth/token.ts".to_owned()],
        CancelFlag::never(),
    )
    .expect("runner 不 Err");
    assert!(!outcome.passed, "变更集外的违例照报（全量扫描全根）");
    assert!(outcome.diagnostics.contains("Billing → Auth"));

    let report = read_report(&outcome.report_ref.expect("落盘"));
    assert_eq!(report.scan.changed_files, 0, "全量 changed_files 恒 0");
    assert_eq!(report.scan.scanned_files, 2, "扫描全根两文件（忽略变更集）");
    assert_eq!(report.errors.len(), 1, "违例照报");
}

/// 异常（AC-4 两态）：`Full` + 无模型 → `skipped`（passed、逐字「未检查（无
/// 模型）」、报告 `status = skipped` 且 `mode = full`）；`Full` + 有模型但零可判
/// 文件 → `noChanges`（逐字「未检查（无可判文件）」、`scanned_files = 0`）。
#[test]
fn 全量模式skip两态() {
    let skipped = TempDir::new().expect("建临时目录失败");
    write(skipped.path(), "src/a.ts", "export const a = 1;\n");
    let outcome = run_mode(
        skipped.path(),
        "demo",
        ArchiCheckMode::Full,
        Vec::new(),
        CancelFlag::never(),
    )
    .expect("不 Err");
    assert!(outcome.passed, "skipped 不失败");
    assert_eq!(outcome.diagnostics, "未检查（无模型）", "逐字文案");
    let report = read_report(&outcome.report_ref.expect("skipped 也落报告"));
    assert_eq!(report.status, ArchiCheckStatus::Skipped);
    assert_eq!(report.mode, ArchiDriftMode::Full, "全量下同样可能 skipped");

    let no_changes = TempDir::new().expect("建临时目录失败");
    write_model(
        no_changes.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    let outcome = run_mode(
        no_changes.path(),
        "demo",
        ArchiCheckMode::Full,
        Vec::new(),
        CancelFlag::never(),
    )
    .expect("不 Err");
    assert!(outcome.passed, "noChanges 不失败");
    assert_eq!(outcome.diagnostics, "未检查（无可判文件）", "逐字文案");
    let report = read_report(&outcome.report_ref.expect("noChanges 也落报告"));
    assert_eq!(report.status, ArchiCheckStatus::NoChanges);
    assert_eq!(report.scan.scanned_files, 0, "零可判文件");
}

/// 异常（AC-4 取消 / 降级两态）：`Full` + `cancel` 预置 → `Ok` 且
/// `fault = Some(Stopped)`、`report_ref = None`；`reports/archi` 位置被普通文件
/// 占位 → `report_ref = None`、`passed` 结论保留、detail 含违例明细。
#[test]
fn 全量模式取消与写盘降级() {
    let cancel = TempDir::new().expect("建临时目录失败");
    write_model(
        cancel.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(cancel.path(), "src/a.ts", "export const a = 1;\n");
    let flag = CancelFlag::never();
    flag.handle().set();
    let outcome = run_mode(
        cancel.path(),
        "demo",
        ArchiCheckMode::Full,
        Vec::new(),
        flag,
    )
    .expect("取消不以 Err 表达");
    assert_eq!(outcome.fault, Some(RunFault::Stopped), "取消落 fault");
    assert_eq!(outcome.report_ref, None, "取消不产报告");
    assert!(!outcome.passed, "取消不冒充通过");

    let degraded = TempDir::new().expect("建临时目录失败");
    strict_fixture(degraded.path());
    let blocking = report_dir(degraded.path(), "demo");
    fs::create_dir_all(blocking.parent().expect("父目录")).expect("建父目录失败");
    fs::write(&blocking, "占位普通文件\n").expect("写占位文件失败");
    let outcome = run_mode(
        degraded.path(),
        "demo",
        ArchiCheckMode::Full,
        Vec::new(),
        CancelFlag::never(),
    )
    .expect("降级不返回 Err");
    assert!(!outcome.passed, "结论保留");
    assert!(outcome.diagnostics.contains("Billing → Auth"), "明细保留");
    assert_eq!(outcome.report_ref, None, "写盘失败 ⇒ report_ref = None");
    assert_eq!(
        outcome.report_dir,
        blocking.to_string_lossy(),
        "report_dir 照常"
    );
}

/// 边界（AC-4 name 边界）：`""` / 超长（> 1000 chars）/ 特殊字符（换行 + emoji）
/// → 报告目录仍在 root 内、文件名主干取时间戳（与增量同规则）、不 panic。
#[test]
fn 全量模式name边界不panic() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model(
        temp.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(temp.path(), "src/a.ts", "export const a = 1;\n");

    let long_name = "长".repeat(1200);
    for name in ["", long_name.as_str(), "a\nb🚀"] {
        let outcome = run_mode(
            temp.path(),
            name,
            ArchiCheckMode::Full,
            Vec::new(),
            CancelFlag::never(),
        )
        .unwrap_or_else(|error| panic!("name {name:?} 不应 Err：{error}"));
        assert!(
            outcome
                .report_dir
                .starts_with(&*temp.path().to_string_lossy()),
            "报告目录仍在 root 内（name {name:?}）：{}",
            outcome.report_dir
        );
        match outcome.report_ref {
            Some(reference) => {
                let stem = Path::new(&reference)
                    .file_stem()
                    .expect("文件名主干")
                    .to_string_lossy()
                    .into_owned();
                assert!(
                    stem.chars()
                        .all(|ch| ch.is_ascii_digit() || ch == 'T' || ch == 'Z')
                        && !stem.is_empty(),
                    "文件名主干取时间戳（name 长度 {}）：{stem}",
                    name.chars().count()
                );
            }
            None => assert!(
                !outcome.diagnostics.is_empty(),
                "写盘降级仍产诊断（name 长度 {}）",
                name.chars().count()
            ),
        }
    }
}

/// 边界（AC-4 槽位隔离）：一次全量跑动后 `reports/test` / `reports/baseline` 零
/// 创建（`reports/archi` 恰一个文件）。
#[test]
fn 全量模式槽位隔离() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());
    let _ = run_mode(
        temp.path(),
        "demo",
        ArchiCheckMode::Full,
        Vec::new(),
        CancelFlag::never(),
    )
    .expect("runner 不 Err");

    assert!(
        !change_reports(temp.path(), "demo", ReportSlot::Test).exists(),
        "reports/test 零创建"
    );
    assert!(
        !change_reports(temp.path(), "demo", ReportSlot::Baseline).exists(),
        "reports/baseline 零创建"
    );
    let reports: Vec<_> = fs::read_dir(report_dir(temp.path(), "demo"))
        .expect("读 reports/archi")
        .flatten()
        .collect();
    assert_eq!(reports.len(), 1, "reports/archi 恰一个报告文件");
}

/// 边界（R-3 同树共居）：同 root 同 name 先 `Full` 后 `Incremental` → 两个报告
/// 文件并存于同一 `reports/archi` 目录，各自身自述 `mode`（不互相覆盖 / 不串档）。
#[test]
fn 全量与增量同树共居各自述模式() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());

    let full = run_mode(
        temp.path(),
        "demo",
        ArchiCheckMode::Full,
        Vec::new(),
        CancelFlag::never(),
    )
    .expect("全量不 Err");
    let full_ref = full.report_ref.expect("全量落盘");
    // 报告名主干为秒级时间戳：跨秒再跑，确保两文件并存（不覆盖）
    std::thread::sleep(std::time::Duration::from_millis(1_100));
    let incremental = run_mode(
        temp.path(),
        "demo",
        ArchiCheckMode::Incremental,
        vec!["src/billing/x.ts".to_owned()],
        CancelFlag::never(),
    )
    .expect("增量不 Err");
    let incremental_ref = incremental.report_ref.expect("增量落盘");
    assert_ne!(full_ref, incremental_ref, "两报告文件不同名");

    let files: Vec<_> = fs::read_dir(report_dir(temp.path(), "demo"))
        .expect("读 reports/archi")
        .flatten()
        .collect();
    assert_eq!(files.len(), 2, "同目录并存两份报告");
    assert_eq!(
        read_report(&full_ref).mode,
        ArchiDriftMode::Full,
        "全量报告自述 full"
    );
    assert_eq!(
        read_report(&incremental_ref).mode,
        ArchiDriftMode::Incremental,
        "增量报告自述 incremental"
    );
}

/// 边界（报告字段面零改动）：两模式报告同形状——`version == 3`、`api_findings`
/// 槽位齐备（序列化字段在场）。
#[test]
fn 两模式报告字段面同形状() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());

    for mode in [ArchiCheckMode::Full, ArchiCheckMode::Incremental] {
        let outcome = run_mode(
            temp.path(),
            "demo",
            mode,
            vec!["src/billing/x.ts".to_owned()],
            CancelFlag::never(),
        )
        .expect("runner 不 Err");
        let reference = outcome.report_ref.expect("落盘");
        let report = read_report(&reference);
        assert_eq!(report.version, 3, "{mode:?} 报告版本不变");
        let raw: serde_json::Value =
            serde_json::from_slice(&fs::read(&reference).expect("读报告原文"))
                .expect("报告为 JSON");
        let object = raw.as_object().expect("报告为对象");
        for field in [
            "version",
            "timestamp",
            "mode",
            "root",
            "change",
            "base",
            "modelHash",
            "model",
            "scan",
            "errors",
            "warnings",
            "suppressed",
            "observations",
            "status",
            "apiFindings",
        ] {
            assert!(object.contains_key(field), "{mode:?} 报告缺字段 {field}");
        }
    }
}

/// 异常（AC-4 Err 面，两模式同形）：看护配置非法（未知键）与扫描硬失败（非法
/// `exclude` glob）→ `Err(<内层文案>)`——错误面两模式逐字相同（模式不进错误面）、
/// 不产部分结论、不落报告（零 `reports/archi` 目录）。
#[test]
fn 全量模式错误面两模式同形() {
    for (tag, config, needle) in [
        ("bad-config", "{ \"rules\": [] }", "unknown field"),
        (
            "bad-glob",
            "{ \"exclude\": [\"src/[legacy\"] }",
            "src/[legacy",
        ),
    ] {
        // 同一 root 复用（Err 面零写盘）：错误文案含配置路径，同一 root 才能逐字对拍
        let temp = TempDir::new().expect("建临时目录失败");
        write_model(
            temp.path(),
            "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
        );
        write(temp.path(), "src/a.ts", "export const a = 1;\n");
        let config_path = foundation::layout::archi_config_path(temp.path());
        fs::create_dir_all(config_path.parent().expect("配置父目录")).expect("建架构域根失败");
        fs::write(&config_path, config).expect("写看护配置失败");

        let mut messages: Vec<String> = Vec::new();
        for mode in [ArchiCheckMode::Full, ArchiCheckMode::Incremental] {
            let error = match run_mode(temp.path(), "demo", mode, Vec::new(), CancelFlag::never()) {
                Err(error) => error,
                Ok(outcome) => panic!("{mode:?} 面应 Err（{tag}），实际产出结论：{outcome:?}"),
            };
            assert!(
                error.contains(needle),
                "{mode:?} 错误文案透传内层（{tag}）：{error}"
            );
            assert!(
                !report_dir(temp.path(), "demo").exists(),
                "{mode:?} 不产部分结论 ⇒ 零报告目录（{tag}）"
            );
            messages.push(error);
        }
        assert_eq!(
            messages.len(),
            2,
            "{tag} 两模式各一条错误面（Full / Incremental）"
        );
        assert_eq!(messages[0], messages[1], "{tag} 两模式错误面逐字同形");
    }
}

/// 边界（D10 映射单点，源自证）：`runner.rs` 内 `fn drift_mode(` 恰一处、
/// `mode: drift_mode(mode),` 调用恰一处、`run` 体内零 `ArchiDriftMode::`；
/// `changed.is_empty()` / `if changed` 类分支零命中（runner 不做第二套模式判定）。
#[test]
fn drift_mode映射单点且零第二套模式判定() {
    let source = include_str!("runner.rs");
    assert_eq!(
        source.matches("fn drift_mode(").count(),
        1,
        "映射函数定义恰一处"
    );
    assert_eq!(
        source.matches("mode: drift_mode(mode),").count(),
        1,
        "映射调用恰一处"
    );

    let run_at = source
        .find("impl ArchiCheckRunner for LocalArchiCheck {")
        .expect("run 实现在场");
    let run_body = &source[run_at..];
    let end = run_body.find("\n}\n").expect("impl 闭合");
    let run_body = &run_body[..end];
    assert!(
        !run_body.contains("ArchiDriftMode::"),
        "run 体内零判定域词汇（映射只在 drift_mode 单点）"
    );
    for forbidden in ["changed.is_empty()", "if changed"] {
        assert!(
            !source.contains(forbidden),
            "runner 不得按变更集判模式（{forbidden}）"
        );
    }
}

// ---------------------------------------------------------------------------
// 契约生成 runner（AC-6）：薄委托 / 幂等 / 零产出 / 失败折叠 / 取消落 Stopped
//
// 生成物内容的判据在 `archi` crate 的渲染面（`api::mod_test` 的
// `render_all声明未落盘与在盘同内容`）；本节只判**委托与折叠**：runner 的产出必须与
// `archi::workspace_render` 的直调结果逐字相等，且写盘只经
// `crate::api_artifacts::write_artifacts` 一处。
// ---------------------------------------------------------------------------

/// 跑一次生成 runner（缺省不取消；`Err` 面原样返回到断言处）。
fn run_generate(root: &Path, cancel: CancelFlag) -> Result<ArtifactGenerateOutcome, String> {
    let runner = LocalArtifactGenerate::new();
    block_on(runner.run(&root.to_string_lossy(), cancel)).map(|output| match output {
        ToolStepOutput::ApiGenerate(outcome) => outcome,
        other => panic!("产出类型漂移（期望 ApiGenerate）：{other:?}"),
    })
}

/// 最小可渲染工作区（`App` 包 + 单模块 + 在盘入口；`api = declared` 但无接口定义 ⇒
/// 零 `.i.*`，渲染仍产 `INDEX.toml` 一份——委托面因此有确定的非空产出可对拍）。
fn renderable_fixture(root: &Path) {
    write_model(
        root,
        "[element.\"App\"]\nkind = \"package\"\ngate = \"off\"\npath = []\n\n\
[element.\"App.Widget\"]\nkind = \"module\"\ngate = \"warn\"\npath = [\"src/widget/\"]\n",
    );
    write(root, "src/widget/src/lib.rs", "pub fn run() {}\n");
}

/// 有内容的接口定义（1 op `run` + 1 类型 `Widget` + 镜像 `$ref`）：过 `validate_schema`
/// 九闸，`render_all` 因此为该元素产 `<入口主干>.i.rs`（空留白的接口面会被跳过，零 `.i.*`）。
fn typed_schema(fqn: &str) -> String {
    format!(
        r##"{{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "{fqn}.schema.json",
  "title": "{fqn}",
  "$defs": {{ "Widget": {{ "type": "object", "properties": {{}} }} }},
  "properties": {{
    "run": {{
      "x-function": {{
        "description": "",
        "owner": "Widget",
        "params": [{{ "name": "input", "schema": {{ "type": "string" }} }}],
        "returns": {{ "type": "string" }}
      }}
    }},
    "Widget": {{ "$ref": "#/$defs/Widget" }}
  }}
}}
"##
    )
}

/// 落一份**有内容**的接口定义（落点经 `paths::schema_path` 单点派生，口径同 [`write_schema`]）。
fn write_typed_schema(root: &Path, fqn: &str) {
    let path = archi::api::paths::schema_path(root, fqn).expect("合法 FQN");
    let relative = path
        .strip_prefix(root)
        .expect("repo 相对路径")
        .to_string_lossy()
        .replace('\\', "/");
    write(root, &relative, &typed_schema(fqn));
}

/// 可产出 `.i.*` 的最小工作区（`App` 包 + 单模块 + 在盘入口 + 有内容的接口定义 ⇒
/// `render_all` 产 `src/widget/src/lib.i.rs` 与 `INDEX.toml` 两份）。
fn generated_fixture(root: &Path) {
    write_model(
        root,
        "[element.\"App\"]\nkind = \"package\"\ngate = \"off\"\npath = []\n\n\
[element.\"App.Widget\"]\nkind = \"module\"\ngate = \"warn\"\napi = \"declared\"\n\
path = [\"src/widget/\"]\n",
    );
    write(root, "src/widget/src/lib.rs", "pub fn run() {}\n");
    write_typed_schema(root, "App.Widget");
}

/// **预声明入口而未落盘**的工作区（生成面正例）：`entry` 显式声明且落在 `path` 内、接口
/// 定义在盘——`generation_entry` 信任声明 ⇒ `.i.*` 照产（检查面同元素仍 `NotOnDisk`）。
///
/// 返回声明的入口串（断言「入口未落盘」的锚）。
fn declared_entry_fixture(root: &Path) -> &'static str {
    let entry = "src/widget/src/lib.rs";
    write_model(
        root,
        "[element.\"App\"]\nkind = \"package\"\ngate = \"off\"\npath = []\n\n\
[element.\"App.Widget\"]\nkind = \"module\"\ngate = \"warn\"\napi = \"declared\"\n\
entry = \"src/widget/src/lib.rs\"\npath = [\"src/widget/\"]\n",
    );
    write_typed_schema(root, "App.Widget");
    entry
}

/// 重渲染工作区（200 个元素，各自入口在盘 + 有内容的接口定义）：渲染阶段的耗时足以让并发
/// 的取消置位落在渲染之后（即「写盘前」那次判据的观测窗口）。
fn bulk_fixture(root: &Path) {
    let mut model =
        String::from("[element.\"App\"]\nkind = \"package\"\ngate = \"off\"\npath = []\n\n");
    for index in 0..200 {
        let fqn = format!("App.M{index:03}");
        model.push_str(&format!(
            "[element.\"{fqn}\"]\nkind = \"module\"\ngate = \"off\"\napi = \"declared\"\n\
path = [\"src/m{index:03}/\"]\n\n"
        ));
        write(
            root,
            &format!("src/m{index:03}/src/lib.rs"),
            "pub fn run() {}\n",
        );
        write_typed_schema(root, &fqn);
    }
    write_model(root, &model);
}

/// `workspace_render` 直调产物 → repo 相对路径清单（runner 产出串的同口径基准）。
fn expected_written(root: &Path) -> Vec<String> {
    let mut paths: Vec<String> = archi::workspace_render(root)
        .expect("最小夹具的渲染应成功")
        .into_iter()
        .map(|file| archi::display(root, &file.path))
        .collect();
    paths.sort();
    paths
}

/// 正向（AC-6）：`new()` 与 `default()` 等价、零字段、可装箱为
/// `Arc<dyn ArtifactGenerateRunner>`；构造零副作用（零 IO / 零 panic）。
#[test]
fn local_artifact_generate构造零字段可装箱() {
    let boxed: Arc<dyn ArtifactGenerateRunner> = Arc::new(LocalArtifactGenerate::new());
    // trait 对象可 await：空工作区的运行不 panic（取消置位 ⇒ 立刻 Stopped）
    let cancel = CancelFlag::never();
    cancel.handle().set();
    let output = block_on(boxed.run("", cancel)).expect("runner 恒 Ok（取消落 fault）");
    match output {
        ToolStepOutput::ApiGenerate(outcome) => assert_eq!(
            outcome,
            ArtifactGenerateOutcome {
                written: Vec::new(),
                unchanged: Vec::new(),
                diagnostics: Vec::new(),
                fault: Some(RunFault::Stopped),
            },
            "取消置位 ⇒ 零产出 + Stopped（空 root 也不 panic）"
        ),
        other => panic!("产出类型漂移：{other:?}"),
    }

    // `new()` 与 `default()` 同值（零字段 ⇒ 无可比字段，以同型构造 + 零字段见证表达）
    let explicit = LocalArtifactGenerate::new();
    let defaulted = LocalArtifactGenerate;
    assert_eq!(
        std::mem::size_of_val(&explicit),
        std::mem::size_of_val(&defaulted),
        "零字段名义类型（两构造同型同尺寸）"
    );
    assert_eq!(
        std::mem::size_of::<LocalArtifactGenerate>(),
        0,
        "零字段（ZST）"
    );
}

/// 边界（AC-6）：`Send + Sync` 成立（跨线程 `Arc` 共享的编译见证）；零字段名义类型 ⇒ 不进
/// `.schema.json`（不出线）。
#[test]
fn local_artifact_generate_send_sync且不出线() {
    fn assert_send_sync<T: Send + Sync + ?Sized>() {}
    assert_send_sync::<LocalArtifactGenerate>();
    assert_send_sync::<dyn ArtifactGenerateRunner>();

    let source = include_str!("runner.rs");
    assert!(
        source.contains("pub struct LocalArtifactGenerate;"),
        "零字段名义类型（无字段即无出线面）"
    );
    let at = source
        .find("pub struct LocalArtifactGenerate;")
        .expect("定义在案");
    let derives_start = source[..at].rfind("#[derive(").unwrap_or(at);
    let derives = &source[derives_start..at];
    assert!(
        !derives.contains("Serialize") && !derives.contains("specta"),
        "MUST NOT 派生 `Serialize` / `specta::Type`（零字段常量不进 bindings）：{derives}"
    );
}

/// 正向（AC-6 委托面）：成功委托 ⇒ `written` 含该元素的 `.i.rs` 与 `INDEX.toml`，且与
/// `archi::workspace_render` 直调产物的路径集合逐字相等；`unchanged` 空、`diagnostics`
/// 空、`fault = None`。
#[test]
fn local_artifact_generate委托workspace_render与写盘() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    generated_fixture(root);

    let outcome = run_generate(root, CancelFlag::never()).expect("runner 恒 Ok");
    let mut written = outcome.written.clone();
    written.sort();
    assert_eq!(
        written,
        expected_written(root),
        "`written` 与 `workspace_render` 直调产物的路径集合逐字相等"
    );
    assert!(
        written.iter().any(|path| path == "src/widget/src/lib.i.rs"),
        "入口同级的 `<入口主干>.i.rs` 在写入清单：{written:?}"
    );
    assert!(
        written.iter().any(|path| path.ends_with("INDEX.toml")),
        "`INDEX.toml` 恒写入：{written:?}"
    );
    assert!(outcome.unchanged.is_empty(), "首轮零未变");
    assert!(outcome.diagnostics.is_empty(), "成功轮零诊断");
    assert_eq!(outcome.fault, None, "成功不造 Stopped");

    // 落盘事实：目标文件在盘
    for path in &written {
        assert!(root.join(path).is_file(), "生成物已落盘：{path}");
    }
}

/// 组合（AC-6 链路）：`run → archi::workspace_render → api_artifacts::write_artifacts`——
/// `.i.rs` 与 `INDEX.toml` 的落盘内容与 `workspace_render` 直调产物的
/// `GeneratedFile.content` 逐字相等。
#[test]
fn local_artifact_generate落盘内容与直调产物逐字相等() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    generated_fixture(root);
    let expected = archi::workspace_render(root).expect("渲染应成功");
    assert_eq!(expected.len(), 2, "一份 `.i.rs` + 一份 `INDEX.toml`");

    let _ = run_generate(root, CancelFlag::never()).expect("runner 恒 Ok");
    for file in expected {
        let relative = archi::display(root, &file.path);
        let actual = fs::read_to_string(&file.path)
            .unwrap_or_else(|error| panic!("读回生成物 {relative} 失败：{error}"));
        assert_eq!(
            actual, file.content,
            "落盘内容与 `workspace_render` 直调产物逐字相等：{relative}"
        );
    }
}

/// 异常（AC-6 失败折叠）：坏模型（结构诊断）⇒ `diagnostics` 恰一条（`workspace_render` 的
/// `Err` 折叠），`written` / `unchanged` 空、`fault = None`、零写盘、不返回 `Err`。
#[test]
fn local_artifact_generate坏模型折叠成一条诊断() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    // 子元素已声明而祖先缺失 ⇒ `elements_of` 的结构诊断（fail-closed）
    write_model(
        root,
        "[element.\"App.Core.Widget\"]\nkind = \"module\"\ngate = \"warn\"\npath = [\"src/widget/\"]\n",
    );

    let outcome = run_generate(root, CancelFlag::never()).expect("runner 恒 Ok（诊断折叠）");
    assert_eq!(outcome.diagnostics.len(), 1, "渲染 Err 折叠成恰一条诊断");
    assert!(!outcome.diagnostics[0].is_empty(), "诊断文本非空");
    assert!(outcome.written.is_empty(), "失败轮零写入");
    assert!(outcome.unchanged.is_empty(), "失败轮零未变");
    assert_eq!(outcome.fault, None, "内容失败不落 fault（走反馈边）");
    assert!(
        !root
            .join(".dev-team/architecture/graph/INDEX.toml")
            .exists(),
        "失败轮零写盘（渲染在写盘之前）"
    );
}

/// 边界（AC-6）：零产出（空接口面）⇒ 三空 + `fault = None`；两跑幂等：第二次全
/// `unchanged`、`written` 空、目标文件字节不变。
#[test]
fn local_artifact_generate两跑幂等且零产出成功() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    renderable_fixture(root);

    let first = run_generate(root, CancelFlag::never()).expect("首跑应 Ok");
    assert!(!first.written.is_empty(), "首跑有写入");
    let index = root.join(".dev-team/architecture/graph/INDEX.toml");
    let bytes_first = fs::read(&index).expect("读回 INDEX 失败");

    let second = run_generate(root, CancelFlag::never()).expect("次跑应 Ok");
    assert!(
        second.written.is_empty(),
        "次跑零重写：{:?}",
        second.written
    );
    assert_eq!(
        second.unchanged, first.written,
        "次跑全落 `unchanged`（与首跑的 `written` 同集）"
    );
    assert!(second.diagnostics.is_empty(), "幂等轮零诊断");
    assert_eq!(second.fault, None, "幂等轮不造 Stopped");
    assert_eq!(
        fs::read(&index).expect("读回 INDEX 失败"),
        bytes_first,
        "目标文件字节不变（幂等）"
    );
}

/// 正向（AC-6 取消分派）：渲染前 cancel 置位 ⇒ `fault = Some(Stopped)`、零写盘、零生成物。
#[test]
fn local_artifact_generate渲染前取消落stopped且零写盘() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    renderable_fixture(root);
    let cancel = CancelFlag::never();
    cancel.handle().set();

    let outcome = run_generate(root, cancel).expect("取消落 fault（不以 Err 表达）");
    assert_eq!(
        outcome,
        ArtifactGenerateOutcome {
            written: Vec::new(),
            unchanged: Vec::new(),
            diagnostics: Vec::new(),
            fault: Some(RunFault::Stopped),
        },
        "取消置位 ⇒ 零产出 + Stopped（MUST NOT 返回 Err）"
    );
    assert!(
        !root
            .join(".dev-team/architecture/graph/INDEX.toml")
            .exists(),
        "渲染前取消 ⇒ 零写盘、零生成物"
    );
}

/// 边界（AC-6 取消面联动）：cancel 未置位 ⇒ `fault = None`（不得凭空造 Stopped）；stopped
/// 时诊断为空（诊断不入反馈边）。
#[test]
fn local_artifact_generate未取消不造stopped且停止轮零诊断() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    renderable_fixture(root);

    let outcome = run_generate(root, CancelFlag::never()).expect("应 Ok");
    assert_eq!(outcome.fault, None, "未取消 ⇒ fault 恒 None");
    assert!(
        outcome.diagnostics.is_empty(),
        "未取消的成功轮零诊断（fault 与 diagnostics 正交）"
    );

    let cancel = CancelFlag::never();
    cancel.handle().set();
    let stopped = run_generate(root, cancel).expect("应 Ok");
    assert!(
        stopped.diagnostics.is_empty(),
        "stopped 轮零诊断（不入反馈边）"
    );
    assert!(stopped.written.is_empty(), "stopped 轮零写入");
}

/// 正向（AC-6 单点源码锚）：`workspace_render(` 与 `write_artifacts(` 各恰一处调用。
#[test]
fn local_artifact_generate单点委托源码自证() {
    let source = include_str!("runner.rs");
    assert_eq!(
        source.matches("archi::workspace_render(").count(),
        1,
        "渲染调用单点（恰一处）"
    );
    assert_eq!(
        source
            .matches("crate::api_artifacts::write_artifacts(")
            .count(),
        1,
        "写盘调用单点（恰一处）"
    );
}

/// 异常（AC-6 单点源码锚）：`fs::write` / `fs::create_dir` / `render_all(` 零命中（零第二份
/// 写盘、零第二份渲染）；`write_report(` 只出现在 archi-check 臂（生成面零报告槽位）。
#[test]
fn local_artifact_generate零第二份写盘与渲染() {
    let source = include_str!("runner.rs");
    for forbidden in ["fs::write", "fs::create_dir", "render_all("] {
        assert_eq!(
            source.matches(forbidden).count(),
            0,
            "MUST NOT 出现 `{forbidden}`（渲染 / 写盘各归既有单点）"
        );
    }
    // 生成臂函数体内零报告写盘（`write_report` 只服务 archi-check 的判定报告）
    let start = source
        .find("impl ArtifactGenerateRunner for LocalArtifactGenerate")
        .expect("生成臂实现块在案");
    let block = &source[start + 1..];
    let body = &source[start..start + 1 + block.find("\n}").expect("实现块收口")];
    assert_eq!(
        body.matches("write_report(").count(),
        0,
        "生成臂零报告写盘（生成物不是报告）：{body}"
    );
    assert_eq!(
        body.matches("change_reports(").count(),
        0,
        "生成臂零报告目录派生（零报告槽位）"
    );
}

/// 组合（AC-6 链路 / 生成面正例）：合法模型 + 在盘契约 + **预声明未落盘入口** ⇒
/// `written` 非空、`unchanged` 空、`diagnostics` 空、`fault = None`；落盘内容与
/// `workspace_render` 直调产物的 `GeneratedFile.content` 逐字相等（契约先行的新模块不因
/// 入口尚未落地而缺席生成物）。
#[test]
fn local_artifact_generate预声明未落盘入口仍产出且内容逐字相等() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    let entry = declared_entry_fixture(root);
    assert!(!root.join(entry).exists(), "前提：声明入口未落盘");

    let mut expected: Vec<String> = archi::workspace_render(root)
        .expect("生成面信任声明 ⇒ 渲染应成功")
        .into_iter()
        .map(|file| archi::display(root, &file.path))
        .collect();
    assert!(
        expected
            .iter()
            .any(|path| path == "src/widget/src/lib.i.rs"),
        "声明即信任 ⇒ `.i.rs` 进应生成集：{expected:?}"
    );

    let outcome = run_generate(root, CancelFlag::never()).expect("runner 恒 Ok");
    let mut written = outcome.written.clone();
    written.sort();
    expected.sort();
    assert_eq!(written, expected, "`written` = 应生成集（路径逐字）");
    assert!(!outcome.written.is_empty(), "成功轮 `written` 非空");
    assert!(
        outcome.unchanged.is_empty(),
        "首轮零未变：{:?}",
        outcome.unchanged
    );
    assert!(
        outcome.diagnostics.is_empty(),
        "成功轮零诊断：{:?}",
        outcome.diagnostics
    );
    assert_eq!(outcome.fault, None, "成功不造 Stopped");

    for file in archi::workspace_render(root).expect("二次渲染应成功") {
        let relative = archi::display(root, &file.path);
        let actual = fs::read_to_string(&file.path)
            .unwrap_or_else(|error| panic!("读回生成物 {relative} 失败：{error}"));
        assert_eq!(
            actual, file.content,
            "落盘内容与 `workspace_render` 直调产物逐字相等：{relative}"
        );
    }
    assert!(
        !root.join(entry).exists(),
        "入口仍未落盘（生成物不回流成入口）"
    );
}

/// 异常（AC-6 写盘折叠）：写盘失败（目标位被目录占位 ⇒ `fs::write` 恒失败，跨平台同形态）
/// ⇒ `diagnostics` 恰一条、`written` / `unchanged` 空、`fault = None`、不 panic、不返回
/// `Err`，且首个目标失败即短路（不写半批）。
#[test]
fn local_artifact_generate写盘失败折叠成一条诊断() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    generated_fixture(root);
    let blocked = root.join("src/widget/src/lib.i.rs");
    fs::create_dir_all(&blocked).expect("目录占位应成功");

    let outcome = run_generate(root, CancelFlag::never()).expect("写盘失败不返回 Err");
    assert_eq!(
        outcome.diagnostics.len(),
        1,
        "写盘 `Err` 折叠成恰一条诊断：{:?}",
        outcome.diagnostics
    );
    assert!(!outcome.diagnostics[0].is_empty(), "诊断文本非空");
    assert!(
        outcome.diagnostics[0].contains("lib.i.rs"),
        "诊断点名失败目标：{:?}",
        outcome.diagnostics
    );
    assert!(
        outcome.written.is_empty(),
        "失败轮零写入：{:?}",
        outcome.written
    );
    assert!(
        outcome.unchanged.is_empty(),
        "失败轮零未变：{:?}",
        outcome.unchanged
    );
    assert_eq!(outcome.fault, None, "IO 失败不落 fault（走反馈边）");
    assert!(blocked.is_dir(), "目标位仍是占位目录（零半批写盘）");
    assert!(
        !root
            .join(".dev-team/architecture/graph/INDEX.toml")
            .exists(),
        "首个目标失败即短路 ⇒ INDEX 未写（不写半批文件）"
    );
}

/// 异常（AC-6 取消分派）：**渲染后、写盘前**置位 ⇒ `fault = Some(Stopped)` 且零写盘。
///
/// 生成臂的体是单次 poll 全同步推进，故取消只能由另一线程在体执行期间置位：夹具让渲染阶段
/// 足够长，置位落在渲染之后即命中「写盘前」那次判据；置位若落在渲染之前，产出与断言同形
/// （`Stopped` + 零写盘），判据位置的确定性证据由
/// `local_artifact_generate写盘前取消判据在渲染与写盘之间` 的源码锚承担。
#[test]
fn local_artifact_generate渲染后写盘前取消落stopped且零写盘() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    bulk_fixture(root);

    let cancel = CancelFlag::never();
    let handle = cancel.handle();
    let setter = std::thread::spawn(move || {
        // 置位窗口：晚于体的首次取消判据（纳秒级），早于 200 元素的渲染完成（毫秒级）
        std::thread::sleep(std::time::Duration::from_micros(200));
        handle.set();
    });
    let outcome = run_generate(root, cancel).expect("取消落 fault（不以 Err 表达）");
    setter.join().expect("置位线程正常结束");

    assert_eq!(
        outcome.fault,
        Some(RunFault::Stopped),
        "渲染后取消 ⇒ Stopped（MUST NOT 返回 Err）"
    );
    assert!(
        outcome.written.is_empty(),
        "零写盘（不写出半批文件）：{:?}",
        outcome.written
    );
    assert!(
        outcome.unchanged.is_empty(),
        "未进写盘面 ⇒ 零未变：{:?}",
        outcome.unchanged
    );
    assert!(
        outcome.diagnostics.is_empty(),
        "stopped 轮零诊断（不入反馈边）：{:?}",
        outcome.diagnostics
    );
    assert!(
        !root
            .join(".dev-team/architecture/graph/INDEX.toml")
            .exists(),
        "取消后零写盘：INDEX 未落盘"
    );
    assert!(
        !root.join("src/m000/src/lib.i.rs").exists(),
        "取消后零写盘：元素 `.i.rs` 未落盘"
    );
}

/// 边界（AC-6 取消分派）：写盘前的取消判据**位置**（渲染之后、写盘之前）与其提前返回载荷
/// ——「渲染后取消」分支的确定性证据（并发置位只证产出形态，位置由此锚钉住）。
#[test]
fn local_artifact_generate写盘前取消判据在渲染与写盘之间() {
    let source = include_str!("runner.rs");
    let render_at = source
        .find("archi::workspace_render(")
        .expect("渲染调用在案");
    let write_at = source
        .find("crate::api_artifacts::write_artifacts(")
        .expect("写盘调用在案");
    assert!(render_at < write_at, "渲染先于写盘");
    let between = &source[render_at..write_at];
    assert_eq!(
        between.matches("cancel.is_set()").count(),
        1,
        "渲染与写盘之间恰一次取消判据：{between}"
    );
    let guard = &between[between.find("cancel.is_set()").expect("判据在案")..];
    assert!(
        guard.contains("RunFault::Stopped"),
        "该判据的提前返回落 Stopped：{guard}"
    );
    assert!(
        guard.contains("written: Vec::new()"),
        "该判据零写入载荷：{guard}"
    );
    assert_eq!(
        source.matches("cancel.is_set()").count(),
        2,
        "生成臂恰两次取消判据（渲染前 / 写盘前）"
    );
}

/// 保留（AC-6 单点 / 导出面）：`lib.rs` 的 `mod runner` 仍私有、`runner` 的再导出面恰一名
/// （`LocalArtifactGenerate`），且该名经 crate 根可用；新类型零 `Serialize`（不出线——
/// 断言见 `local_artifact_generate_send_sync且不出线`）。
#[test]
fn lib导出面mod_runner私有且pub_use只增一名() {
    let lib = include_str!("lib.rs");
    assert!(lib.contains("mod runner;"), "模块声明在案：{lib}");
    assert!(
        !lib.contains("pub mod runner"),
        "`mod runner` 仍私有（子模块不外露）：{lib}"
    );
    let mut reexports: Vec<&str> = lib
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("pub use runner::"))
        .collect();
    reexports.sort_unstable();
    assert_eq!(
        reexports,
        vec!["pub use runner::LocalArtifactGenerate;"],
        "`runner` 的再导出面恰一名（只增 `LocalArtifactGenerate`）"
    );
    assert!(
        lib.contains("pub use api_gen::*;"),
        "生成物导出面未被 runner 面取代：{lib}"
    );

    // 再导出生效的编译见证：crate 根路径可直接装箱为 trait 对象（零字段 ZST）
    let boxed: Arc<dyn ArtifactGenerateRunner> = Arc::new(crate::LocalArtifactGenerate::new());
    assert_eq!(std::mem::size_of_val(&*boxed), 0, "零字段（ZST）");
}
