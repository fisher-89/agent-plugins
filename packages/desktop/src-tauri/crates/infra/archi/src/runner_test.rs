//! `runner`（架构漂移门禁执行体）的单元测试：`check`（恒全仓、`change = Some(name)`）→
//! `write_report` → `{ passed, diagnostics, fault, report_dir, report_ref }`；三态分派、
//! `skipped` / `noChanges` 逐字文案、写盘失败降级、取消落 `fault`、反馈文本有界与两句
//! 处置提示的取舍，以及「零第二套判定 / 零进程」的源码自证。
//!
//! 零 mock：真实 `archi::drift::check`（同源即被测语义，AC-10）+ 真实写盘 + 真实
//! `tempfile::TempDir`；失败面以「目录位置普通文件占位」注入（进程边界真实、零桩）。

use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

use archi::drift::{ArchiCheckStatus, ArchiDriftKind, ArchiDriftReport};
use foundation::cancel::CancelFlag;
use foundation::layout::{change_reports, ReportSlot};
use orchestration::port::{
    ArchiCheckOutcome, ArchiCheckRunner, ArtifactGenerateOutcome, ArtifactGenerateRunner, RunFault,
    ToolStepOutput,
};
use orchestration::protocol::verdict::MAX_REPORT_CHARS;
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

/// 跑一次 runner（`Err` 面原样返回，产出类型漂移即断言失败）。
fn run(root: &Path, name: &str, cancel: CancelFlag) -> Result<ArchiCheckOutcome, String> {
    let runner = LocalArchiCheck::new();
    let output = block_on(runner.run(&root.to_string_lossy(), name, cancel))?;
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

/// 架构域配置文件相对 `root` 的路径（落盘用；文件名只在 `foundation::layout` 一处持有）。
fn config_relative(root: &Path) -> String {
    foundation::layout::archi_config_path(root)
        .strip_prefix(root)
        .expect("repo 相对")
        .to_string_lossy()
        .replace('\\', "/")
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
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
    );
    write(root, "src/auth/token.ts", "export const token = 1;\n");
    write(
        root,
        "src/billing/x.ts",
        "import { token } from '../auth/token';\n",
    );
}

/// 模型文本里的元素 FQN（`[element."FQN"]` 头逐行抽取）。
fn element_fqns(model: &str) -> Vec<String> {
    model
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("[element.\"")
                .and_then(|rest| rest.strip_suffix("\"]"))
                .map(str::to_owned)
        })
        .collect()
}

/// 把每个元素块的契约面静音（`api = "none"` + `entry = "none"`，缺省时各补一行）。
///
/// 两道声明缺一不可：`api` 与 `entry` 正交，**留白不再豁免入口判据**（`apiEntryMissing`
/// 只看 `entry_state`）——只补 `api` 的夹具会把入口债混进被测的反馈文本。
fn quiet_api(model: &str) -> String {
    let mut out = String::new();
    let mut in_element = false;
    for line in model.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("[element.\"") {
            in_element = true;
            out.push_str(line);
            out.push('\n');
            out.push_str("api = \"none\"");
            out.push('\n');
            out.push_str("entry = \"none\"");
            out.push('\n');
            continue;
        }
        if trimmed.starts_with('[') || trimmed.is_empty() {
            in_element = false;
        }
        if in_element && (trimmed.starts_with("api =") || trimmed.starts_with("entry =")) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// 落模型并把每个元素置为**契约面静音**（`api = "none"` + `entry = "none"`）+ 落派生 md：
/// 契约判据面零命中，`status` 只由漂移侧决定（本文件的被测面是判定编排与反馈文本，
/// 不是资产债——入口债同样属资产债，故 `entry` 必须显式 `"none"`）。
fn write_model_quiet(root: &Path, content: &str) {
    write_model(root, &quiet_api(content));
    for fqn in element_fqns(content) {
        let path = archi::api::paths::contract_path(root, &fqn).expect("测试 FQN 恒合法");
        let relative = path
            .strip_prefix(root)
            .expect("repo 相对")
            .to_string_lossy()
            .replace('\\', "/");
        write(
            root,
            &relative,
            "# 模块文档（占位）
",
        );
    }
}

/// 落「声明未兑现」error 档夹具：模型声明 `Billing → Auth`，`Billing` 有代码且另有
/// 一条真实跨元素 import（否则降级为「依赖事实取不到」的 warn）——故声明的那条边落
/// `errors[]`，真实的那条落 `warnings[]`。
fn error_fixture(root: &Path) {
    write_model_quiet(
        root,
        "[element.\"Auth\"]
kind = \"module\"
path = [\"./src/auth/\"]

         [element.\"Util\"]
kind = \"module\"
path = [\"./src/util/\"]

         [element.\"Billing\"]
kind = \"module\"
path = [\"./src/billing/\"]

         [[relation]]
from = \"Billing\"
to = \"Auth\"
",
    );
    write(
        root,
        "src/auth/token.ts",
        "export const token = 1;
",
    );
    write(
        root,
        "src/util/h.ts",
        "export const helper = 1;
",
    );
    write(
        root,
        "src/billing/x.ts",
        "import { helper } from '../util/h';
",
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
    write_model_quiet(
        temp.path(),
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n",
    );
    write(
        temp.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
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
    // AC-18 ④：`clean` 臂恒零两句处置提示，且未截断 ⇒ 零截断尾注
    assert_eq!(
        outcome
            .diagnostics
            .matches("拓扑类（缺元素 / 缺边 / kind 错）")
            .count(),
        0,
        "clean ⇒ 拓扑段零命中：{}",
        outcome.diagnostics
    );
    assert_eq!(
        outcome
            .diagnostics
            .matches("登记类（entry / path / apis / types / schema / doc）")
            .count(),
        0,
        "clean ⇒ 登记段零命中：{}",
        outcome.diagnostics
    );
    assert!(
        !outcome.diagnostics.contains("已截断，全量见报告文件"),
        "未截断 ⇒ 零截断尾注：{}",
        outcome.diagnostics
    );
}

/// 正向（AC-12 三态分派）：`warn` 档 → `passed`，摘要含「N 条提示」量词且不含
/// 固定处置提示。
#[test]
fn warnings档通过() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        temp.path(),
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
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

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    assert!(outcome.passed, "warnings ⇒ passed");
    assert!(
        outcome.diagnostics.contains("1 条提示"),
        "摘要含量词：{}",
        outcome.diagnostics
    );
    // AC-18 ④：`warnings` 臂按同一判据追加——`warnings` 非空 ⇒ 拓扑段在场一次；
    // `apiFindings` 空（`api = none` + 派生 md 在盘）⇒ 登记段零命中；未截断 ⇒ 零尾注
    assert_eq!(
        outcome
            .diagnostics
            .matches("拓扑类（缺元素 / 缺边 / kind 错）")
            .count(),
        1,
        "提示非空 ⇒ 拓扑段恰一次：{}",
        outcome.diagnostics
    );
    assert_eq!(
        outcome
            .diagnostics
            .matches("登记类（entry / path / apis / types / schema / doc）")
            .count(),
        0,
        "判据条目为空 ⇒ 登记段零命中：{}",
        outcome.diagnostics
    );
    assert!(
        !outcome.diagnostics.contains("已截断，全量见报告文件"),
        "未截断 ⇒ 零截断尾注：{}",
        outcome.diagnostics
    );
    assert!(
        outcome.diagnostics.chars().count() < MAX_REPORT_CHARS,
        "两臂都未触顶（实际 {} 字符 < 上限 {MAX_REPORT_CHARS}）",
        outcome.diagnostics.chars().count()
    );
}

/// 正向（AC-12 三态分派）：`strict` 违例 → `passed = false`，摘要含元素对 / 档位 /
/// 出现次数 / `file:line` / 固定处置提示。
#[test]
fn errors档失败() {
    let temp = TempDir::new().expect("建临时目录失败");
    error_fixture(temp.path());
    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    assert!(!outcome.passed, "errors ⇒ passed = false");
    let text = &outcome.diagnostics;
    assert!(text.contains("Billing → Auth"), "含元素对：{text}");
    assert!(text.contains("unfulfilledDeclaration"), "含判据词：{text}");
    assert!(
        text.contains("命中 0 处"),
        "含出现次数（声明侧零命中点）：{text}"
    );
    assert!(
        text.contains("[unfulfilledDeclaration]"),
        "明细行含判据词与元素对（声明侧零命中点 ⇒ 无 file:line）：{text}"
    );
    assert!(
        text.contains("拓扑类（缺元素 / 缺边 / kind 错）：先按模型改代码"),
        "失败态含拓扑段处置提示：{text}"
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
    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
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
    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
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
    write_model_quiet(
        temp.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(temp.path(), "src/a.test.ts", "// 测试文件（默认排除）\n");
    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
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

/// 正向：落盘报告与同输入 `drift::check` 直出逐字段相等（仅 `timestamp` 允许不同），
/// 且 `change` 逐值。
#[test]
fn 报告与判定同源() {
    let temp = TempDir::new().expect("建临时目录失败");
    strict_fixture(temp.path());
    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let reference = outcome.report_ref.expect("报告应落盘");
    let mut written = read_report(&reference);

    let direct = archi::drift::check(archi::drift::CheckInput {
        root: temp.path(),
        change: Some("demo"),
        cancel: CancelFlag::never(),
    })
    .expect("直出判定应成功");

    assert_eq!(written.change.as_deref(), Some("demo"), "change 为磁盘名");

    written.timestamp = direct.timestamp.clone();
    assert_eq!(
        written, direct,
        "除 timestamp 外逐字段相等（判定单源，无第二份实现）"
    );
}

/// 边界：全仓口径——扫描全根、违例照报；零可判文件的根 ⇒ `noChanges`。
#[test]
fn 全仓判定口径() {
    let temp = TempDir::new().expect("建临时目录失败");
    error_fixture(temp.path());
    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let report = read_report(&outcome.report_ref.expect("报告应落盘"));
    assert_eq!(report.scan.scanned_files, 3, "恒全仓口径（不再有变更集）");
    assert_eq!(report.errors.len(), 1, "违例照报");

    let no_change = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        no_change.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(
        no_change.path(),
        "src/a.test.ts",
        "// 测试文件（默认排除）\n",
    );
    let outcome = run(no_change.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let report = read_report(&outcome.report_ref.expect("报告应落盘"));
    assert_eq!(
        report.status,
        ArchiCheckStatus::NoChanges,
        "零可判文件 ⇒ noChanges（不降级为假通过）"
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
            "[element.\"Source{index}\"]\nkind = \"module\"\npath = [\"./src/s{index}/\"]\n\n"
        ));
        model.push_str(&format!(
            "[element.\"Target{index}\"]\nkind = \"module\"\npath = [\"./src/t{index}/\"]\n\n"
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
    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    assert!(outcome.passed, "12 条 P2 提示 ⇒ 门禁不失败（文本仍须有界）");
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
    assert_eq!(
        report.warnings.len(),
        12,
        "报告保留全量条目（P2 全进 warnings）"
    );
    assert_eq!(
        report.warnings[0].occurrences.len(),
        40,
        "聚合条目的 40 处命中点全量在报告内"
    );
}

// ---------------------------------------------------------------------------
// 边界：末行两句处置提示的取舍（AC-18）
// ---------------------------------------------------------------------------

/// 正向（AC-18 ①）：`errors[]` 非空且 `apiFindings` 非空 ⇒ `FIX_HINT` 的拓扑段与登记段
/// 各出现一次；摘要行零 `mode=`（模式轴已撤线）。
#[test]
fn 末行两句提示各一次() {
    let temp = TempDir::new().expect("建临时目录失败");
    // 声明 `Billing → Auth` 未见 import（拓扑段）；`Auth` / `Billing` / `Pilot` 三元素
    // `api` 取缺省 `declared` 而载体与接口定义皆不在盘（登记段）
    write_model(
        temp.path(),
        concat!(
            "[element.\"Auth\"]
kind = \"module\"
path = [\"./src/auth/\"]

",
            "[element.\"Util\"]
kind = \"module\"
path = [\"./src/util/\"]

",
            "[element.\"Billing\"]
kind = \"module\"
path = [\"./src/billing/\"]

",
            "[[relation]]
from = \"Billing\"
to = \"Auth\"
",
        ),
    );
    write(
        temp.path(),
        "src/auth/token.ts",
        "export const token = 1;
",
    );
    write(
        temp.path(),
        "src/util/h.ts",
        "export const helper = 1;
",
    );
    write(
        temp.path(),
        "src/billing/x.ts",
        "import { helper } from '../util/h';
",
    );

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let text = &outcome.diagnostics;
    assert!(!outcome.passed, "声明未兑现（error 档）⇒ 门禁失败");
    assert_eq!(
        text.matches("拓扑类（缺元素 / 缺边 / kind 错）").count(),
        1,
        "拓扑段恰一次：{text}"
    );
    assert_eq!(
        text.matches("登记类（entry / path / apis / types / schema / doc）")
            .count(),
        1,
        "登记段恰一次：{text}"
    );
    assert!(
        !text.contains("mode="),
        "摘要行零 mode=（模式轴撤线）：{text}"
    );
}

/// 边界（AC-18 ②）：只含登记类欠账（`apiFindings` 非空、漂移两桶皆空）⇒ 只出登记段。
#[test]
fn 末行只出登记段() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model(
        temp.path(),
        "[element.\"App\"]
kind = \"package\"
api = \"none\"
path = [\"./src/\"]

         [element.\"Pilot\"]
kind = \"module\"
path = [\"./src/pilot/\"]
",
    );
    write_contract(
        temp.path(),
        "App",
        "# App

导航壳。
",
    );
    write(
        temp.path(),
        "src/pilot/x.ts",
        "export const x = 1;
",
    );

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let text = &outcome.diagnostics;
    assert!(
        text.contains("登记类（entry / path / apis / types / schema / doc）"),
        "登记段在案：{text}"
    );
    assert!(
        !text.contains("拓扑类（缺元素 / 缺边 / kind 错）"),
        "拓扑段零命中（漂移两桶皆空）：{text}"
    );
    assert!(outcome.passed, "P4 提示不打假门禁");
}

/// 边界（AC-18 ③）：仅 P1 结构错 ⇒ 两句皆不出现，结构错仍单列呈现。
#[test]
fn 末行仅结构错时两句皆无() {
    let temp = TempDir::new().expect("建临时目录失败");
    // 缺祖先声明 ⇒ `orphanHierarchy` 结构错；唯一源文件归 `App.Auth`
    write_model(
        temp.path(),
        "[element.\"App.Auth\"]
kind = \"module\"
api = \"none\"
path = [\"./src/auth/\"]
",
    );
    write(
        temp.path(),
        "src/auth/token.ts",
        "export const token = 1;
",
    );

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let text = &outcome.diagnostics;
    let report = read_report(&outcome.report_ref.expect("报告应落盘"));
    assert!(
        !report.model.structural_errors.is_empty(),
        "夹具应产结构性错误：{text}"
    );
    assert_eq!(report.errors.len(), 0, "零漂移违例");
    assert_eq!(report.api_findings.len(), 0, "零契约判据");
    assert!(
        !text.contains("拓扑类（缺元素 / 缺边 / kind 错）")
            && !text.contains("登记类（entry / path / apis / types / schema / doc）"),
        "两句皆不出现：{text}"
    );
    assert!(text.contains("模型结构错"), "结构错仍单列呈现：{text}");
}

/// 边界（AC-18 ④ / test-design:497）：四臂取舍——`clean` / `skipped` / `noChanges` 三臂
/// 恒零两句处置提示；`warnings` 臂按同一判据追加（`warnings` 非空 ⇒ 拓扑段、`apiFindings`
/// 非空 ⇒ 登记段）。`TRUNCATED` 尾注只在截断时出现：三臂短文本零尾注，超长条目必带尾注
/// 且恰一次。
#[test]
fn 末行四臂取舍与截断两态() {
    let topology = "拓扑类（缺元素 / 缺边 / kind 错）";
    let registry = "登记类（entry / path / apis / types / schema / doc）";
    let truncated = "已截断，全量见报告文件";

    // ① clean 臂：零违例 ⇒ 两句皆无
    let clean = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        clean.path(),
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n",
    );
    write(
        clean.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );
    let clean_outcome = run(clean.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    assert_eq!(
        read_report(&clean_outcome.report_ref.clone().expect("报告应落盘")).status,
        ArchiCheckStatus::Clean,
        "夹具应为 clean 臂"
    );
    for sentence in [topology, registry] {
        assert_eq!(
            clean_outcome.diagnostics.matches(sentence).count(),
            0,
            "clean ⇒ 零 `{sentence}`：{}",
            clean_outcome.diagnostics
        );
    }
    assert!(
        !clean_outcome.diagnostics.contains(truncated),
        "clean 短文本 ⇒ 零截断尾注：{}",
        clean_outcome.diagnostics
    );

    // ② skipped 臂：无模型 ⇒ 逐字「未检查（无模型）」，两句皆无
    let skipped = TempDir::new().expect("建临时目录失败");
    write(skipped.path(), "src/a.ts", "export const a = 1;\n");
    let skipped_outcome = run(skipped.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    assert_eq!(
        read_report(&skipped_outcome.report_ref.clone().expect("报告应落盘")).status,
        ArchiCheckStatus::Skipped,
        "夹具应为 skipped 臂"
    );
    assert_eq!(
        skipped_outcome.diagnostics, "未检查（无模型）",
        "skipped 逐字文案（两句皆无）"
    );

    // ③ noChanges 臂：只有被排除的测试文件 ⇒ 逐字「未检查（无可判文件）」
    let no_changes = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        no_changes.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(
        no_changes.path(),
        "src/a.test.ts",
        "// 测试文件（默认排除）\n",
    );
    let no_changes_outcome =
        run(no_changes.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    assert_eq!(
        read_report(&no_changes_outcome.report_ref.clone().expect("报告应落盘")).status,
        ArchiCheckStatus::NoChanges,
        "夹具应为 noChanges 臂"
    );
    assert_eq!(
        no_changes_outcome.diagnostics, "未检查（无可判文件）",
        "noChanges 逐字文案（两句皆无）"
    );

    // ④ warnings 臂：`warnings` 非空、`apiFindings` 空 ⇒ 只出拓扑段
    let warnings = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        warnings.path(),
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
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
    let warnings_outcome =
        run(warnings.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    assert_eq!(
        read_report(&warnings_outcome.report_ref.clone().expect("报告应落盘")).status,
        ArchiCheckStatus::Warnings,
        "夹具应为 warnings 臂"
    );
    assert_eq!(
        warnings_outcome.diagnostics.matches(topology).count(),
        1,
        "提示非空 ⇒ 拓扑段恰一次：{}",
        warnings_outcome.diagnostics
    );
    assert_eq!(
        warnings_outcome.diagnostics.matches(registry).count(),
        0,
        "判据条目为空 ⇒ 登记段零命中：{}",
        warnings_outcome.diagnostics
    );
    assert!(
        !warnings_outcome.diagnostics.contains(truncated),
        "warnings 短文本 ⇒ 零截断尾注：{}",
        warnings_outcome.diagnostics
    );

    // ⑤ 截断态：单条超长 ⇒ 必带尾注且恰一次（与上面三处「零尾注」构成两态）
    let overflow = TempDir::new().expect("建临时目录失败");
    // 元素对与文案各带一次超长 FQN ⇒ 文本必然触顶（`MAX_REPORT_CHARS` 的两位数量级余量）
    let long_fqn = "长".repeat(2000);
    write_model(
        overflow.path(),
        &format!(
            "[element.\"Auth\"]\nkind = \"module\"\napi = \"none\"\npath = [\"./src/auth/\"]\n\n[element.\"{long_fqn}\"]\nkind = \"module\"\napi = \"none\"\npath = [\"./src/long/\"]\n"
        ),
    );
    write(
        overflow.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );
    write(
        overflow.path(),
        "src/long/x.ts",
        "import { token } from '../auth/token';\n",
    );
    let overflow_outcome =
        run(overflow.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    assert_eq!(
        overflow_outcome.diagnostics.matches(truncated).count(),
        1,
        "截断 ⇒ 尾注恰一次：{}",
        overflow_outcome.diagnostics
    );
    assert!(
        overflow_outcome.diagnostics.chars().count() <= MAX_REPORT_CHARS,
        "截断后仍在上限内（实际 {} 字符）",
        overflow_outcome.diagnostics.chars().count()
    );
}

/// 异常（AC-18 单源锚）：`const FIX_HINT` 恰一处、两句首句各恰一次；零第二份提示常量。
#[test]
fn 两句提示单源锚() {
    let source = include_str!("runner.rs");
    assert_eq!(
        source.matches("const FIX_HINT").count(),
        1,
        "`FIX_HINT` 常量单点定义"
    );
    for needle in [
        "拓扑类（缺元素 / 缺边 / kind 错）",
        "登记类（entry / path / apis / types / schema / doc）",
    ] {
        assert_eq!(
            source.matches(needle).count(),
            1,
            "两句首句各恰一次：{needle}"
        );
    }
    assert!(
        !source.contains("const FIX_HINT_TOPOLOGY") && !source.contains("const FIX_HINT_REGISTRY"),
        "MUST NOT 拆两常量（单源锚）"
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
            "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"{long_fqn}\"]\nkind = \"module\"\npath = [\"./src/long/\"]\n"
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

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    assert!(
        outcome.passed,
        "未声明依赖是 P2 提示 ⇒ 门禁不失败（文本仍须有界）"
    );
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
    error_fixture(temp.path());
    let blocking = report_dir(temp.path(), "demo");
    fs::create_dir_all(blocking.parent().expect("父目录")).expect("建父目录失败");
    fs::write(&blocking, "占位普通文件\n").expect("写占位文件失败");

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("降级不返回 Err");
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
    let outcome = run(temp.path(), "demo", cancel).expect("取消不返回 Err");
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
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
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

    for (tag, root) in [
        ("clean", clean.path()),
        ("warnings", warnings.path()),
        ("errors", errors.path()),
        ("skipped", skipped.path()),
    ] {
        let outcome = run(root, "demo", CancelFlag::never())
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
        CancelFlag::never(),
    ))
    .expect("new 不 Err");
    let by_default = block_on(<LocalArchiCheck as Default>::default().run(
        &temp.path().to_string_lossy(),
        "demo",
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
    let outcome = run(&missing, "demo", CancelFlag::never()).expect("不 panic");
    assert!(outcome.passed, "无模型 ⇒ skipped ⇒ 不失败");
    assert_eq!(outcome.diagnostics, "未检查（无模型）", "skipped 逐字文案");

    let named = TempDir::new().expect("建临时目录失败");
    write_model(
        named.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(named.path(), "src/a.ts", "export const a = 1;\n");
    let outcome = run(named.path(), "", CancelFlag::never()).expect("不 panic");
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
    let _ = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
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

/// 与 [`pilot_contract`] 一致的接口定义（`file_stem(string) -> string` + `LocalArchiCheck`
/// 类型声明）：判据面的事实源是 schema，md 与 schema 必须成对、口径一致。
fn write_pilot_schema(root: &Path, fqn: &str) {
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
            "{{
  \"$id\": \"{fqn}.schema.json\",
  \"title\": \"{fqn}\",
               \"$defs\": {{ \"LocalArchiCheck\": {{ \"type\": \"object\", \"properties\": {{}} }} }},
               \"properties\": {{
    \"LocalArchiCheck\": {{ \"$ref\": \"#/$defs/LocalArchiCheck\" }},
    \"file_stem\": {{
      \"x-function\": {{
                     \"owner\": \"LocalArchiCheck\",
                     \"params\": [{{ \"name\": \"timestamp\", \"schema\": {{ \"type\": \"string\" }} }}],
                     \"returns\": {{ \"type\": \"string\" }}
      }}
    }}
  }}
}}
"
        ),
    );
}

/// 与代码导出集**不一致**的接口定义（声明 `ghost_op`，代码没有实现）。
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
             \"$defs\": {{}},\n  \"properties\": {{\n    \"ghost_op\": {{\n      \
             \"x-function\": {{\n        \"params\": [],\n        \
             \"returns\": {{ \"type\": \"string\" }}\n      }}\n    }}\n  }}\n}}\n"
        ),
    );
}

/// 单元素模型（含祖先链声明，避免 `orphanHierarchy` 结构错；叶元素同时显式声明入口
/// `{element_root}src/lib.rs`——候选兜底已退役，调用方须在盘落该文件）。
fn declared_chain_model(fqn: &str, element_root: &str, api: &str) -> String {
    let segments: Vec<&str> = fqn.split('.').collect();
    let mut model = String::new();
    for (index, _segment) in segments.iter().enumerate() {
        let prefix = segments[..=index].join(".");
        let last = index + 1 == segments.len();
        let (kind, path, api_line, entry_line) = if last {
            (
                "module",
                format!("[\"{element_root}\"]"),
                format!("api = \"{api}\"\n"),
                format!("entry = \"{element_root}src/lib.rs\"\n"),
            )
        } else if index == 0 {
            ("package", "[]".to_owned(), String::new(), String::new())
        } else {
            ("composite", "[]".to_owned(), String::new(), String::new())
        };
        model.push_str(&format!(
            "[element.\"{prefix}\"]\nkind = \"{kind}\"\n{api_line}{entry_line}path = {path}\n\n"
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

/// 与代码导出集**不一致**的契约（声明 `ghost_op`，代码没有实现）。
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
    write_pilot_schema(temp.path(), fqn);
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
        generated.contains("pub type FileStem = fn(&str) -> String;"),
        "生成物内为该函数派生了类型别名（`.i.ts` 的 `export type <F>` 同构）：{generated}"
    );
    assert!(
        generated.contains("const _: FileStem = super::LocalArchiCheck::file_stem;"),
        "生成物内的签名见证经别名指向 file_stem：{generated}"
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

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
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
    assert_eq!(report.version, 5, "报告版本 5（REPORT_VERSION）");
}

/// 正向（AC-6 / AC-13）：`run` 产出的报告 `api_findings` 只把 `status` 抬到 `warnings`
/// （契约在案元素的判据纳管），**不影响** `passed` / `diagnostics` 的结论面——契约不一致
/// 时槽位非空，`errors` 面与无契约形态逐值相等。
/// 正向 / 异常（AC-6 语义反转）：契约判据的 `error` 档**参与**门禁布尔——同一棵树上
/// 契约齐备（零判据）⇒ `status = clean`、`passed = true`；把接口定义换成声明未实现 op 的版本 ⇒
/// `apiMissing`（P3，元素有代码 ⇒ `error`）⇒ `status = errors`、`passed = false`；
/// 漂移侧 `errors[]` 两侧逐字相等（抬档由契约判据单独触发）。
#[test]
fn api_findings参与passed的error档() {
    let fqn = "App.Backend.Infra.ArchiRuntime";

    // 树一：契约齐备（md + 与代码一致的 schema）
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
    write_contract(baseline.path(), fqn, &pilot_contract(fqn));
    write_schema(baseline.path(), fqn);
    let before = run(baseline.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let before_report = read_report(&before.report_ref.clone().expect("报告应落盘"));

    // 树二：同一代码 + 声明了未实现 op 的接口定义
    let mismatched = TempDir::new().expect("建临时目录失败");
    write_model(
        mismatched.path(),
        &declared_chain_model(fqn, "crates/infra/archi/", "declared"),
    );
    write(
        mismatched.path(),
        "crates/infra/archi/src/lib.rs",
        "pub fn file_stem(timestamp: &str) -> String { String::new() }\n",
    );
    write_contract(mismatched.path(), fqn, &mismatched_contract(fqn));
    write_mismatched_schema(mismatched.path(), fqn);
    let after = run(mismatched.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let after_report = read_report(&after.report_ref.clone().expect("报告应落盘"));

    assert!(before_report.api_findings.is_empty(), "契约齐备 ⇒ 空槽位");
    assert!(
        !after_report.api_findings.is_empty(),
        "实现缺失 ⇒ 非空槽位：{:?}",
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
            .any(|finding| finding.kind == ArchiApiFindingKind::ApiMissing),
        "非空槽位由实现缺失构成：{:?}",
        after_report
            .api_findings
            .iter()
            .map(|f| f.kind)
            .collect::<Vec<_>>()
    );
    assert!(before.passed, "零判据 ⇒ 门禁布尔为真");
    assert!(
        !after.passed,
        "error 档判据（实现缺失）参与门禁 ⇒ 门禁布尔为假（既有「不影响 passed」语义反转）"
    );
    // 文本面：通过态走通过摘要；error 档走门禁未通过摘要，且不逐条展开契约判据
    assert!(
        before.diagnostics.contains("架构检查通过（status=clean"),
        "零判据 ⇒ clean 摘要：{}",
        before.diagnostics
    );
    assert!(
        after
            .diagnostics
            .contains("架构漂移门禁未通过（status=errors"),
        "error 档判据走门禁未通过摘要：{}",
        after.diagnostics
    );
    assert!(
        !after.diagnostics.contains("apiMissing"),
        "反馈文本零契约词汇（判据不逐条进 diagnostics）：{}",
        after.diagnostics
    );
    assert_eq!(
        before_report.status,
        ArchiCheckStatus::Clean,
        "零判据 ⇒ clean"
    );
    assert_eq!(
        after_report.status,
        ArchiCheckStatus::Errors,
        "error 档判据 ⇒ errors"
    );
    assert_eq!(before_report.errors, after_report.errors, "errors 面零变化");
}

/// 边界（AC-4 / AC-6）：`ArchiCheckOutcome` 的五字段面（`passed` / `diagnostics` / `fault` /
/// `report_dir` / `report_ref`）不含契约槽位——槽位只在报告文件里；`passed` 的派生
/// 单点只读 `report.passed()`（源码自证，零第二份双判）。
///
/// 第三锚随取段判据退役而改写：旧锚 `report.api_findings.is_empty()` 钉的是「按槽位空否
/// 推断取段」的改前形态，改后按每条判据的落点层逐条取层已成唯一口径。现锚为可执行的
/// 形态化锚——`layer_hit` 内逐条 `report.api_findings.iter()` 经 `api_fix_scope(kind)
/// .layer()` 取层，漂移三层条目经 `drift_fix_scope(kind).layer()` 取层；取段链 `fix_hint`
/// 只经 `FixTarget::ALL` + `layer_hit` 派段。两处皆零 `is_empty()` 槽位推断。
#[test]
fn 槽位不进outcome且passed派生单点() {
    fn body<'a>(source: &'a str, signature: &str) -> &'a str {
        let rest = &source[source
            .find(signature)
            .unwrap_or_else(|| panic!("缺少函数签名 `{signature}`"))..];
        &rest[..rest.find("\n}\n").expect("函数体以 `}` 收尾") + 1]
    }

    let source = include_str!("runner.rs");
    assert!(
        !source.contains("api_findings["),
        "runner.rs 零逐条索引读契约判据（逐条只取层 `api_fix_scope(kind).layer()`，\
         不做第二套判定）"
    );
    assert!(
        source.contains("let passed = report.passed();"),
        "passed 只经报告门禁布尔单点"
    );

    let layer_hit = body(source, "fn layer_hit(");
    let compact: String = layer_hit.split_whitespace().collect();
    for needle in [
        "report.api_findings.iter()",
        "api_fix_scope(finding.kind).layer()",
        "drift_fix_scope(entry.kind).layer()",
    ] {
        assert!(
            compact.contains(needle),
            "取段按层：`layer_hit` 内逐条取层形态在案（{needle} 命中）：{compact}"
        );
    }

    let fix_hint = body(source, "fn fix_hint(");
    for needle in ["FixTarget::ALL", "layer_hit("] {
        assert!(
            fix_hint.contains(needle),
            "取段链只经 `FixTarget::ALL` + `layer_hit`（{needle} 命中）：{fix_hint}"
        );
    }

    for (label, text) in [("layer_hit", layer_hit), ("fix_hint", fix_hint)] {
        assert!(
            !text.contains("is_empty()"),
            "{label} 内零 `is_empty()` 槽位推断（取段只看判据的落点层，不看槽位空否）"
        );
    }
}

/// 边界（AC-16 零债务消解）：`ArchiCheckRunner` 实现体、`FIX_HINT` / `TRUNCATED` 常量
/// 与报告装配逻辑逐字未变——源码自证零新增判定分支、零第二套文本装配。
#[test]
fn 实现体与常量零新增分支() {
    let source = include_str!("runner.rs");
    for needle in [
        "const FIX_HINT: &str = \"拓扑类（缺元素 / 缺边 / kind 错）：先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例",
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
        !source.contains("ArchiApiFinding"),
        "runner.rs 零契约判据类型引用（零新增分支：槽位只判空否）"
    );
    assert_eq!(
        source.matches("api_findings").count(),
        1,
        "`api_findings` 只在一处出现（末行提示的登记段取舍）：{source}"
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
    use archi::api::paths::{rust_module_path, ts_import_specifier};

    // ① 两值单点的逐字形态（真值源在本 crate 外，本 crate 只消费）
    assert_eq!(
        rust_module_path("crates/infra/archi"),
        Some("crate::archi".to_owned()),
        "Rust 透传模块路径：crate 目录形态取末段（MUST NOT 用 FQN 点分段）"
    );
    assert_eq!(
        rust_module_path("crates/core/archi"),
        Some("crate::archi".to_owned()),
        "两个同名末段的不同 crate 给同一模块路径（跨 crate 父子另由 `apiNestedCrossCrate` 判）"
    );
    assert_eq!(
        rust_module_path("crates/core/archi/src/api/drift"),
        Some("crate::api::drift".to_owned()),
        "深层模块按相对 crate `src/` 的路径段派生"
    );
    assert_eq!(
        ts_import_specifier("src/api/mod.ts", "src/api/drift/mod.ts"),
        Some("./drift/mod.i".to_owned()),
        "TS 入口到入口 specifier（深度 2）"
    );
    assert_eq!(
        ts_import_specifier("views/mod.ts", "views/architecture.tsx"),
        Some("./architecture.i".to_owned()),
        "TS 单文件目标取入口主干（无 `.tsx` 扩展）"
    );

    // ② 试点元素的生成物零透传条目（契约无 `api-reexport`）；头注释里的接线示例不参与
    // 产物判定（首个空行之后才是正文）
    let pilot = include_str!("lib.i.rs");
    let pilot_body = pilot.split_once("\n\n").map_or("", |(_, body)| body);
    assert!(
        !pilot_body.contains("pub use "),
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
            "{}\n[element.\"{pending}\"]\nkind = \"module\"\nentry = \"none\"\npath = [\"crates/infra/pending/\"]\n",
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

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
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
            .contains("架构检查通过（status=warnings"),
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
kind = \"composite\"
path = []

",
    );
    for index in 0..44 {
        model.push_str(&format!(
            "[element.\"App.Core.E{index:02}\"]\nkind = \"module\"\npath = [\"src/e{index:02}/\"]\n\n"
        ));
        write(
            temp.path(),
            &format!("src/e{index:02}/src/lib.rs"),
            "pub struct LocalArchiCheck;\nimpl LocalArchiCheck {\n    pub fn file_stem(timestamp: &str) -> String { String::new() }\n}\n",
        );
    }
    model.push_str(
        "[element.\"App.Core.Pilot\"]\nkind = \"module\"\n\
         entry = \"src/pilot/src/lib.rs\"\npath = [\"src/pilot/\"]\n\n",
    );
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

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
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
        ArchiCheckStatus::Warnings,
        "`docMissing` 是 P4 提示 ⇒ status 抬到 warnings"
    );
    assert!(outcome.passed, "存量入口文档债不阻断归档");
}

// ---------------------------------------------------------------------------
// 全量观察口径（init-check-archi / AC-4）：`mode: Full` 的落盘 / 判定同源 /
// 变更集忽略 / 两态降级 / 两模式共存 / 映射单点（源自证）
// ---------------------------------------------------------------------------

/// 正向（AC-4 主判据）：真实模型 + `changed = []` + `Full` → 报告落
/// `reports/archi/<stem>.json`（`report_ref` 在盘）、报告 `mode = full`、
/// `base = None`、`change = Some(name)`、`scan.changed_files = 0`、
/// `scan.scanned_files` = 全根可判文件数（> 0）。
#[test]
fn 全量模式落盘与报告字段() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        temp.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(temp.path(), "src/a.ts", "export const a = 1;\n");
    write(temp.path(), "src/b.ts", "export const b = 2;\n");

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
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
    assert_eq!(report.change.as_deref(), Some("demo"), "change = change 名");
    assert_eq!(report.scan.scanned_files, 2, "扫描全根可判文件数");
    assert_eq!(report.status, ArchiCheckStatus::Clean, "全量 clean");
}

/// 正向（AC-4 passed 派生）：全量三态 × `passed`——`clean` / `warnings` 通过，
/// `errors`（strict 违例）失败（与增量同一 `passed` 派生面）。
#[test]
fn 全量模式三态passed派生() {
    // clean
    let clean = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        clean.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(clean.path(), "src/a.ts", "export const a = 1;\n");
    let outcome = run(clean.path(), "demo", CancelFlag::never()).expect("clean 不 Err");
    assert!(outcome.passed, "clean ⇒ passed");
    assert_eq!(
        read_report(&outcome.report_ref.expect("落盘")).status,
        ArchiCheckStatus::Clean
    );

    // warnings
    let warnings = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        warnings.path(),
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n[element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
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
    let outcome = run(warnings.path(), "demo", CancelFlag::never()).expect("warnings 不 Err");
    assert!(outcome.passed, "warnings ⇒ passed = true");
    assert_eq!(
        read_report(&outcome.report_ref.expect("落盘")).status,
        ArchiCheckStatus::Warnings
    );

    // errors
    let errors = TempDir::new().expect("建临时目录失败");
    error_fixture(errors.path());
    let outcome = run(errors.path(), "demo", CancelFlag::never()).expect("errors 不 Err");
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

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let reference = outcome.report_ref.expect("报告应落盘");
    let mut written = read_report(&reference);

    let direct = archi::drift::check(archi::drift::CheckInput {
        root: temp.path(),
        change: Some("demo"),
        cancel: CancelFlag::never(),
    })
    .expect("直出判定应成功");

    written.timestamp = direct.timestamp.clone();
    assert_eq!(
        written, direct,
        "除 timestamp 外逐字段相等（全量 = 同一判定 + 另一口径）"
    );
}

/// 异常（AC-4 两态）：`Full` + 无模型 → `skipped`（passed、逐字「未检查（无
/// 模型）」、报告 `status = skipped` 且 `mode = full`）；`Full` + 有模型但零可判
/// 文件 → `noChanges`（逐字「未检查（无可判文件）」、`scanned_files = 0`）。
#[test]
fn 全量模式skip两态() {
    let skipped = TempDir::new().expect("建临时目录失败");
    write(skipped.path(), "src/a.ts", "export const a = 1;\n");
    let outcome = run(skipped.path(), "demo", CancelFlag::never()).expect("不 Err");
    assert!(outcome.passed, "skipped 不失败");
    assert_eq!(outcome.diagnostics, "未检查（无模型）", "逐字文案");
    let report = read_report(&outcome.report_ref.expect("skipped 也落报告"));
    assert_eq!(report.status, ArchiCheckStatus::Skipped);

    let no_changes = TempDir::new().expect("建临时目录失败");
    write_model(
        no_changes.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    let outcome = run(no_changes.path(), "demo", CancelFlag::never()).expect("不 Err");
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
    let outcome = run(cancel.path(), "demo", flag).expect("取消不以 Err 表达");
    assert_eq!(outcome.fault, Some(RunFault::Stopped), "取消落 fault");
    assert_eq!(outcome.report_ref, None, "取消不产报告");
    assert!(!outcome.passed, "取消不冒充通过");

    let degraded = TempDir::new().expect("建临时目录失败");
    error_fixture(degraded.path());
    let blocking = report_dir(degraded.path(), "demo");
    fs::create_dir_all(blocking.parent().expect("父目录")).expect("建父目录失败");
    fs::write(&blocking, "占位普通文件\n").expect("写占位文件失败");
    let outcome = run(degraded.path(), "demo", CancelFlag::never()).expect("降级不返回 Err");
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
        let outcome = run(temp.path(), name, CancelFlag::never())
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
    let _ = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");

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

/// 入口声明即在盘、但**接口面留白**的工作区（`App` 包 + 单模块 + 显式 `entry`，无
/// `.schema.json` ⇒ 应生成集为空）：零产出源自接口面而非入口缺失——委托面的「零产出成功」
/// 形态因此有确定依据（`entry` 缺省也零产出，断言会恒真而失去意义）。
fn renderable_fixture(root: &Path) {
    write_model(
        root,
        "[element.\"App\"]\nkind = \"package\"\npath = []\n\n\
[element.\"App.Widget\"]\nkind = \"module\"\napi = \"declared\"\n\
entry = \"src/widget/src/lib.rs\"\npath = [\"src/widget/\"]\n",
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

/// 可产出 `.i.*` 的最小工作区（`App` 包 + 单模块 + 显式在盘 `entry` + 有内容的接口定义 ⇒
/// `render_all` 产 `src/widget/src/lib.i.rs` 一份，即两类生成物（`.i.rs` / `.i.ts`）之一）。
fn generated_fixture(root: &Path) {
    write_model(
        root,
        "[element.\"App\"]\nkind = \"package\"\npath = []\n\n\
[element.\"App.Widget\"]\nkind = \"module\"\napi = \"declared\"\n\
entry = \"src/widget/src/lib.rs\"\npath = [\"src/widget/\"]\n",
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
        "[element.\"App\"]\nkind = \"package\"\npath = []\n\n\
[element.\"App.Widget\"]\nkind = \"module\"\napi = \"declared\"\n\
entry = \"src/widget/src/lib.rs\"\npath = [\"src/widget/\"]\n",
    );
    write_typed_schema(root, "App.Widget");
    entry
}

/// 重渲染工作区（200 个元素，各自入口在盘 + 有内容的接口定义）：渲染阶段的耗时足以让并发
/// 的取消置位落在渲染之后（即「写盘前」那次判据的观测窗口）。
fn bulk_fixture(root: &Path) {
    let mut model = String::from("[element.\"App\"]\nkind = \"package\"\npath = []\n\n");
    for index in 0..200 {
        let fqn = format!("App.M{index:03}");
        model.push_str(&format!(
            "[element.\"{fqn}\"]\nkind = \"module\"\napi = \"declared\"\n\
entry = \"src/m{index:03}/src/lib.rs\"\npath = [\"src/m{index:03}/\"]\n\n"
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
///
/// 类型声明只来自生成物（`lib.i.rs` 的 `$defs` 条目），手写侧零第二份（与
/// `LocalArchiCheck` 同形制）。
#[test]
fn local_artifact_generate_send_sync且不出线() {
    fn assert_send_sync<T: Send + Sync + ?Sized>() {}
    assert_send_sync::<LocalArtifactGenerate>();
    assert_send_sync::<dyn ArtifactGenerateRunner>();

    let generated = include_str!("lib.i.rs");
    assert!(
        generated.contains("pub struct LocalArtifactGenerate;"),
        "零字段名义类型（无字段即无出线面）"
    );
    let at = generated
        .find("pub struct LocalArtifactGenerate;")
        .expect("定义在案");
    let derives_start = generated[..at].rfind("#[derive(").unwrap_or(at);
    let derives = &generated[derives_start..at];
    assert!(
        !derives.contains("Serialize") && !derives.contains("specta"),
        "MUST NOT 派生 `Serialize` / `specta::Type`（零字段常量不进 bindings）：{derives}"
    );

    let runner = include_str!("runner.rs");
    assert!(
        !runner.contains("pub struct LocalArtifactGenerate"),
        "手写侧零 `pub struct LocalArtifactGenerate` 定义（否则 E0255）"
    );
    assert!(
        runner.contains("use crate::LocalArtifactGenerate;"),
        "正面锚在案：该名以普通 `use` 引入供本文件 `impl` 块解析"
    );
}

/// 正向（AC-6 委托面）：成功委托 ⇒ `written` 含该元素的 `.i.rs`（两类生成物之一），且与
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
        written
            .iter()
            .all(|path| path.ends_with(".i.rs") || path.ends_with(".i.ts")),
        "应生成集只含两类生成物（`.i.rs` / `.i.ts`）：{written:?}"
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
/// 两类生成物（本夹具为一份 `.i.rs`）的落盘内容与 `workspace_render` 直调产物的
/// `GeneratedFile.content` 逐字相等。
#[test]
fn local_artifact_generate落盘内容与直调产物逐字相等() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    generated_fixture(root);
    let expected = archi::workspace_render(root).expect("渲染应成功");
    assert_eq!(expected.len(), 1, "一份 `.i.rs`（两类生成物之一）");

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
        "[element.\"App.Core.Widget\"]\nkind = \"module\"\npath = [\"src/widget/\"]\n",
    );

    let outcome = run_generate(root, CancelFlag::never()).expect("runner 恒 Ok（诊断折叠）");
    assert_eq!(outcome.diagnostics.len(), 1, "渲染 Err 折叠成恰一条诊断");
    assert!(!outcome.diagnostics[0].is_empty(), "诊断文本非空");
    assert!(outcome.written.is_empty(), "失败轮零写入");
    assert!(outcome.unchanged.is_empty(), "失败轮零未变");
    assert_eq!(outcome.fault, None, "内容失败不落 fault（走反馈边）");
    assert!(
        !root.join("src/widget/src/lib.i.rs").exists(),
        "失败轮零写盘（渲染在写盘之前）"
    );
}

/// 边界（AC-6）：有非空产出的两跑幂等——首跑 `written` 非空，第二次全 `unchanged`、
/// `written` 空、`unchanged == 首跑 written`、目标文件字节不变；接口面留白 ⇒ 三空 +
/// `fault = None`（零产出是成功，不是失败）。
#[test]
fn local_artifact_generate两跑幂等且零产出成功() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    generated_fixture(root);

    let first = run_generate(root, CancelFlag::never()).expect("首跑应 Ok");
    assert!(!first.written.is_empty(), "首跑有写入");
    let target = root.join("src/widget/src/lib.i.rs");
    let bytes_first = fs::read(&target).expect("读回首轮生成物失败");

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
        fs::read(&target).expect("读回次轮生成物失败"),
        bytes_first,
        "目标文件字节不变（幂等）"
    );

    // 零产出成功形态（接口面留白 ⇒ 应生成集为空）：三空 + 不造 Stopped
    let empty = TempDir::new().expect("建临时目录失败");
    renderable_fixture(empty.path());
    assert_eq!(
        run_generate(empty.path(), CancelFlag::never()).expect("零产出轮应 Ok"),
        ArtifactGenerateOutcome {
            written: Vec::new(),
            unchanged: Vec::new(),
            diagnostics: Vec::new(),
            fault: None,
        },
        "零产出是成功（零写入 / 零诊断 / 不造 Stopped）"
    );
}

/// 正向（AC-6 取消分派）：渲染前 cancel 置位 ⇒ `fault = Some(Stopped)`、零写盘、零生成物。
#[test]
fn local_artifact_generate渲染前取消落stopped且零写盘() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    generated_fixture(root);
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
        !root.join("src/widget/src/lib.i.rs").exists(),
        "渲染前取消 ⇒ 零写盘、零生成物（`.i.rs` 未落盘）"
    );
}

/// 边界（AC-6 取消面联动）：cancel 未置位 ⇒ `fault = None`（不得凭空造 Stopped）；stopped
/// 时诊断为空（诊断不入反馈边）。
#[test]
fn local_artifact_generate未取消不造stopped且停止轮零诊断() {
    let temp = TempDir::new().expect("建临时目录失败");
    let root = temp.path();
    generated_fixture(root);

    let outcome = run_generate(root, CancelFlag::never()).expect("应 Ok");
    assert_eq!(outcome.fault, None, "未取消 ⇒ fault 恒 None");
    assert!(
        !outcome.written.is_empty(),
        "成功轮有产出（`.i.rs` 已落盘）"
    );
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
        outcome.diagnostics[0].contains("此前已写入 0 份"),
        "首个目标失败即短路 ⇒ 零半批写盘：{:?}",
        outcome.diagnostics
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
        !root.join("src/m000/src/lib.i.rs").exists(),
        "取消后零写盘：元素 `.i.rs` 未落盘"
    );
    assert!(
        !root.join("src/m199/src/lib.i.rs").exists(),
        "取消后零写盘：末个元素 `.i.rs` 亦未落盘（零半批）"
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

/// 保留（AC-6 单点 / 导出面）：`lib.rs` 的 `mod runner` 仍私有、`runner` 零再导出（
/// `LocalArtifactGenerate` 与 `LocalArchiCheck` 同由 `pub use api_gen::*;` 单点提供），
/// 且该名经 crate 根可用；新类型零 `Serialize`（不出线——断言见
/// `local_artifact_generate_send_sync且不出线`）。
#[test]
fn lib导出面mod_runner私有且零再导出() {
    let lib = include_str!("lib.rs");
    assert!(lib.contains("mod runner;"), "模块声明在案：{lib}");
    assert!(
        !lib.contains("pub mod runner"),
        "`mod runner` 仍私有（子模块不外露）：{lib}"
    );
    let reexports: Vec<&str> = lib
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("pub use runner::"))
        .collect();
    assert!(
        reexports.is_empty(),
        "`runner` 零再导出（类型声明由生成物单点提供）：{reexports:?}"
    );
    assert!(
        lib.contains("pub use api_gen::*;"),
        "生成物导出面未被 runner 面取代：{lib}"
    );

    // 再导出生效的编译见证：crate 根路径可直接装箱为 trait 对象（零字段 ZST）
    let boxed: Arc<dyn ArtifactGenerateRunner> = Arc::new(crate::LocalArtifactGenerate::new());
    assert_eq!(std::mem::size_of_val(&*boxed), 0, "零字段（ZST）");
}

// ---------------------------------------------------------------------------
// 取段判据的换面（AC-6）：按判据的处置层取段，不按报告的桶推断
// ---------------------------------------------------------------------------

/// 段名常量（与 `FIX_HINT` 逐字对齐；若常量改口，此处三处断言同时红）。
const TOPOLOGY_SEGMENT: &str = "拓扑类（缺元素 / 缺边 / kind 错）";
const REGISTRY_SEGMENT: &str = "登记类（entry / path / apis / types / schema / doc）";

/// 正向（AC-6 ①，改前会红即缺陷证据）：报告只含 `pathNotFound`（`warn`、`Path` → 登记层）
/// ⇒ **只出登记段**，拓扑段零命中。
#[test]
#[allow(non_snake_case)]
fn 末行pathNotFound只出登记段() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        temp.path(),
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n\
         [element.\"Ghost\"]\nkind = \"module\"\npath = [\"./src/ghost/\"]\n",
    );
    write(
        temp.path(),
        "src/auth/token.ts",
        "export const token = 1;\n",
    );

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let report = read_report(&outcome.report_ref.clone().expect("报告应落盘"));
    assert_eq!(
        report.status,
        ArchiCheckStatus::Warnings,
        "夹具应为 warnings"
    );
    assert_eq!(
        report
            .warnings
            .iter()
            .map(|entry| entry.kind.as_str())
            .collect::<Vec<&str>>(),
        vec!["pathNotFound"],
        "夹具只含 `pathNotFound`：{:?}",
        report.warnings
    );
    assert_eq!(
        outcome.diagnostics.matches(REGISTRY_SEGMENT).count(),
        1,
        "登记段恰一次：{}",
        outcome.diagnostics
    );
    assert_eq!(
        outcome.diagnostics.matches(TOPOLOGY_SEGMENT).count(),
        0,
        "拓扑段零命中（按桶推断会错出）：{}",
        outcome.diagnostics
    );
}

/// 正向（AC-6 ②）：报告只含 `undeclaredDependency`（`Relation` → 拓扑层）⇒ 只出拓扑段。
#[test]
#[allow(non_snake_case)]
fn 末行undeclaredDependency只出拓扑段() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        temp.path(),
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n\
         [element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n",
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

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let report = read_report(&outcome.report_ref.clone().expect("报告应落盘"));
    assert_eq!(
        report
            .warnings
            .iter()
            .map(|entry| entry.kind.as_str())
            .collect::<Vec<&str>>(),
        vec!["undeclaredDependency"],
        "夹具只含 `undeclaredDependency`"
    );
    assert_eq!(
        outcome.diagnostics.matches(TOPOLOGY_SEGMENT).count(),
        1,
        "拓扑段恰一次：{}",
        outcome.diagnostics
    );
    assert_eq!(
        outcome.diagnostics.matches(REGISTRY_SEGMENT).count(),
        0,
        "登记段零命中（契约面零判据）：{}",
        outcome.diagnostics
    );
}

/// 正向（AC-6 ③ + ⑧）：只有 `siblingOverlap`（`Path` → 登记层、恒 `warn`）⇒ 只出登记段；
/// `apiFindings` 空时拓扑段仍缺席。
#[test]
#[allow(non_snake_case)]
fn 末行siblingOverlap只出登记段() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        temp.path(),
        "[element.\"Group\"]\nkind = \"composite\"\n\n\
         [element.\"Group.Zeta\"]\nkind = \"module\"\npath = [\"./src/aa/\"]\n\n\
         [element.\"Group.Alpha\"]\nkind = \"module\"\npath = [\"./src/aa/inner/\"]\n",
    );
    write(
        temp.path(),
        "src/aa/inner/x.ts",
        "export const token = 1;\n",
    );

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let report = read_report(&outcome.report_ref.clone().expect("报告应落盘"));
    assert_eq!(
        report.status,
        ArchiCheckStatus::Warnings,
        "夹具应为 warnings"
    );
    assert_eq!(
        report
            .warnings
            .iter()
            .map(|entry| entry.kind.as_str())
            .collect::<Vec<&str>>(),
        vec!["siblingOverlap"],
        "`warnings[]` 只含 siblingOverlap（`errors[]` 空）"
    );
    assert!(report.errors.is_empty(), "范围判据恒 warn");
    assert!(report.api_findings.is_empty(), "夹具契约面零判据");
    assert_eq!(
        outcome.diagnostics.matches(REGISTRY_SEGMENT).count(),
        1,
        "登记段恰一次：{}",
        outcome.diagnostics
    );
    assert_eq!(
        outcome.diagnostics.matches(TOPOLOGY_SEGMENT).count(),
        0,
        "拓扑段缺席（桶不是取段判据）：{}",
        outcome.diagnostics
    );
    assert!(outcome.passed, "warn 档不打假门禁");
}

/// 正向（AC-6 ④ 混合）：`pathNotFound`（登记）+ `undeclaredDependency`（拓扑）+
/// `docMissing`（登记）⇒ 两段各恰一次。
#[test]
fn 末行混合两段各一次() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model(
        temp.path(),
        "[element.\"Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n\
         [element.\"Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n\
         [element.\"Ghost\"]\nkind = \"module\"\npath = [\"./src/ghost/\"]\n",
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

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let report = read_report(&outcome.report_ref.clone().expect("报告应落盘"));
    let kinds: Vec<&str> = report
        .warnings
        .iter()
        .map(|entry| entry.kind.as_str())
        .collect();
    assert!(
        kinds.contains(&"undeclaredDependency") && kinds.contains(&"pathNotFound"),
        "漂移两桶齐备：{kinds:?}"
    );
    assert!(
        report
            .api_findings
            .iter()
            .any(|finding| finding.kind == ArchiApiFindingKind::DocMissing),
        "契约面 docMissing 在案：{:?}",
        report.api_findings
    );
    assert_eq!(
        outcome.diagnostics.matches(TOPOLOGY_SEGMENT).count(),
        1,
        "拓扑段恰一次：{}",
        outcome.diagnostics
    );
    assert_eq!(
        outcome.diagnostics.matches(REGISTRY_SEGMENT).count(),
        1,
        "登记段恰一次：{}",
        outcome.diagnostics
    );
}

/// 边界（判据的自然结果，不作 spec 承诺）：契约面只含 `apiNestedCrossCrate`
/// （`Hierarchy` → 拓扑层、P1 恒 `error`）而漂移两桶皆空 ⇒ 只出拓扑段、登记段零命中。
///
/// 该判据是唯一落在**拓扑层**的 `apiFindings`：漂移两桶为空时桶推断会把「非空
/// `apiFindings`」读成登记类，故本条与 `siblingOverlap`（漂移 `warnings` 桶却是登记层）
/// 互为反证——取段只看判据的落点层，不看它落在哪个桶。
#[test]
#[allow(non_snake_case)]
fn 末行apiNestedCrossCrate只出拓扑段() {
    let temp = TempDir::new().expect("建临时目录失败");
    // 父 `App` 与子 `App.Inner` 的根分属两个 crate（`crates/infra/archi` vs
    // `crates/core/archi`）⇒ 跨包嵌套；两侧皆有源文件、零 import ⇒ 漂移侧零条目。
    // 跨 crate 的父子范围天然不可能被祖先严格持有，故本夹具按检查项屏蔽 I6
    // （成对锚点：`from` = 子元素、`to` = 最近持 path 祖先，只关报告、不改归属）
    write(
        temp.path(),
        &config_relative(temp.path()),
        "{\"ignore\": [{\"from\": \"App.Inner\", \"to\": \"App\", \"checks\": [\"ancestorContainment\"], \"reason\": \"跨 crate 嵌套语料\"}]}
",
    );
    write_model_quiet(
        temp.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"crates/infra/archi/\"]\n\n\
         [element.\"App.Inner\"]\nkind = \"module\"\npath = [\"crates/core/archi/\"]\n",
    );
    write(
        temp.path(),
        "crates/infra/archi/src/lib.rs",
        "pub fn run() {}\n",
    );
    write(
        temp.path(),
        "crates/core/archi/src/lib.rs",
        "pub fn inner() {}\n",
    );

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let report = read_report(&outcome.report_ref.clone().expect("报告应落盘"));
    assert!(
        report.errors.is_empty(),
        "漂移 `errors` 桶空（取段不得按桶推断）：{:?}",
        report.errors
    );
    assert!(
        report.warnings.is_empty(),
        "漂移 `warnings` 桶空：{:?}",
        report.warnings
    );
    assert_eq!(
        report
            .api_findings
            .iter()
            .map(|finding| finding.kind.as_str())
            .collect::<Vec<&str>>(),
        vec!["apiNestedCrossCrate"],
        "夹具契约面只含跨包嵌套一条：{:?}",
        report.api_findings
    );
    assert_eq!(
        report.status,
        ArchiCheckStatus::Errors,
        "P1 判据把 `status` 抬到 errors（两桶仍空）"
    );
    assert_eq!(
        outcome.diagnostics.matches(TOPOLOGY_SEGMENT).count(),
        1,
        "拓扑段恰一次：{}",
        outcome.diagnostics
    );
    assert_eq!(
        outcome.diagnostics.matches(REGISTRY_SEGMENT).count(),
        0,
        "登记段零命中（按桶推断会错出）：{}",
        outcome.diagnostics
    );
}

/// 边界（`FIX_HINT` 文档注释）：段名对齐 `FixScope` 的两层（拓扑层 / 登记层）且零相位名；
/// 常量仍一个、行序 = `FixTarget::ALL`（拓扑段在前）。
#[test]
fn 处置提示段名对齐两层() {
    let source = include_str!("runner.rs");
    let start = source
        .find("/// 失败态处置提示")
        .expect("`FIX_HINT` 的 doc 在案");
    let end = source.find("const FIX_HINT").expect("常量声明在案");
    let doc = &source[start..end];
    for layer in ["拓扑层", "登记层"] {
        assert!(doc.contains(layer), "doc 点名层名：{layer}");
    }
    for phase in ["plan", "propose", "design", "apply", "implement", "review"] {
        assert!(!doc.to_lowercase().contains(phase), "doc 零相位名：{phase}");
    }

    let constant_start = end;
    let constant_end = source[constant_start..]
        .find(';')
        .map(|index| constant_start + index)
        .expect("常量声明以 `;` 收尾");
    let constant = &source[constant_start..constant_end];
    let topology = constant.find(TOPOLOGY_SEGMENT).expect("拓扑段在常量内");
    let registry = constant.find(REGISTRY_SEGMENT).expect("登记段在常量内");
    assert!(topology < registry, "行序 = `FixTarget::ALL`（拓扑段在前）");
    assert_eq!(
        source.matches("const FIX_HINT").count(),
        1,
        "常量仍一个（零第二份）"
    );
}

/// 全量字节快照（相对路径 → 字节；零写盘对拍用）。
fn snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut frontier: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = frontier.pop() {
        let Ok(read) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.is_dir() {
                frontier.push(path);
                continue;
            }
            let relative = path
                .strip_prefix(root)
                .expect("相对路径")
                .to_string_lossy()
                .replace('\\', "/");
            entries.push((relative, fs::read(&path).expect("读文件")));
        }
    }
    entries.sort();
    entries
}

// ---------------------------------------------------------------------------
// 生成 runner 的失败折叠：元素根重复照走定向反馈边（AC-10）
// ---------------------------------------------------------------------------

/// 正向 / 异常（AC-10）：重复根模型 ⇒ `ArtifactGenerateOutcome.diagnostics` 恰 1 条且含
/// 「元素根重复」、`written` / `unchanged` 空、`fault = None`（非 `Terminal`），且生成物
/// 目录字节快照与运行前相等（零写盘）。
#[test]
fn 生成runner重复根折叠一条诊断() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model(
        temp.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = []\n\n\
         [element.\"App.Widget\"]\nkind = \"module\"\npath = [\"src/shared/\"]\n\n\
         [element.\"App.Gadget\"]\nkind = \"module\"\npath = [\"./src/shared/\"]\n",
    );
    write(temp.path(), "src/shared/src/lib.rs", "pub fn run() {}\n");

    let before = snapshot(temp.path());
    let outcome = run_generate(temp.path(), CancelFlag::never()).expect("渲染 Err 折叠成诊断");
    assert_eq!(
        outcome.diagnostics.len(),
        1,
        "恰一条诊断：{:?}",
        outcome.diagnostics
    );
    assert!(
        outcome.diagnostics[0].contains("duplicatePath"),
        "诊断点名 `duplicatePath`（重复的根，产品源码 → 线值 + 位置）：{}",
        outcome.diagnostics[0]
    );
    assert!(outcome.written.is_empty(), "零写出：{:?}", outcome.written);
    assert!(
        outcome.unchanged.is_empty(),
        "零未变：{:?}",
        outcome.unchanged
    );
    assert!(
        outcome.fault.is_none(),
        "非 `Terminal`（fault 为 None）：{:?}",
        outcome.fault
    );
    assert_eq!(
        before,
        snapshot(temp.path()),
        "运行前后盘面字节相等（零写盘）"
    );
}

// ---------------------------------------------------------------------------
// `file_stem` 边界补充（契约面：时间戳 → 报告文件名主干）
// ---------------------------------------------------------------------------

/// 异常（边界逐形态）：过滤后为空即退化 `report`；路径穿越文本不可越出报告目录；非 ASCII
/// 退化；`\` 分隔同样被剔除。
#[test]
fn file_stem过滤后为空即退化() {
    assert_eq!(
        LocalArchiCheck::file_stem("::::"),
        "report",
        "全非法字符退化"
    );
    assert_eq!(
        LocalArchiCheck::file_stem("../../etc/passwd"),
        "report",
        "零数字 / T / Z ⇒ 退化（不可越出报告目录）"
    );
    assert_eq!(
        LocalArchiCheck::file_stem("2026-10-20\\08:31:12"),
        "20261020083112",
        "反斜杠分隔同样剔除"
    );
    assert_eq!(
        LocalArchiCheck::file_stem("二〇二六"),
        "report",
        "Unicode 数字不在 ASCII 字符集内"
    );
    let long = format!("{}:{}", "9".repeat(600), "8".repeat(600));
    assert_eq!(
        LocalArchiCheck::file_stem(&long).len(),
        1200,
        "超长串不 panic 且不截断"
    );
}

// ---------------------------------------------------------------------------
// 取段异常面（`errors` 桶即拓扑段的推断在此互斥）
// ---------------------------------------------------------------------------

/// 异常（AC-6 取段只按落点层、不按桶）：报告只含 `apiUnexpected`（`Schema` → 登记层）——
/// `errors` / `warnings` 两桶皆空，故「`errors` 桶即拓扑段」的推断在此互斥；登记段恰一次、
/// 拓扑段零命中。
#[test]
#[allow(non_snake_case)]
fn 末行apiUnexpected只出登记段() {
    let temp = TempDir::new().expect("建临时目录失败");
    // `api = "none"`（`write_model_quiet` 补齐；`entry = "none"` 免入口债）+ 派生 md 在盘
    write_model_quiet(
        temp.path(),
        "[element.\"App\"]\nkind = \"module\"\nentry = \"none\"\npath = [\"./src/app/\"]\n",
    );
    write(temp.path(), "src/app/index.ts", "export const app = 1;\n");
    // 留白被违反：`api = "none"` 而派生 `.schema.json` 在盘 ⇒ 唯一一条 `apiUnexpected`
    write_schema(temp.path(), "App");

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    let report = read_report(&outcome.report_ref.clone().expect("报告应落盘"));
    assert!(
        report.errors.is_empty(),
        "漂移 `errors` 桶空（取段不得按桶推断）：{:?}",
        report.errors
    );
    assert!(
        report.warnings.is_empty(),
        "漂移 `warnings` 桶空：{:?}",
        report.warnings
    );
    let kinds: Vec<&str> = report
        .api_findings
        .iter()
        .map(|finding| finding.kind.as_str())
        .collect();
    assert_eq!(
        kinds,
        vec!["apiUnexpected"],
        "夹具契约面只含一条 `apiUnexpected`：{:?}",
        report.api_findings
    );
    assert_eq!(
        outcome.diagnostics.matches(REGISTRY_SEGMENT).count(),
        1,
        "登记段恰一次：{}",
        outcome.diagnostics
    );
    assert_eq!(
        outcome.diagnostics.matches(TOPOLOGY_SEGMENT).count(),
        0,
        "拓扑段零命中（按桶推断会错出）：{}",
        outcome.diagnostics
    );
}

// ---------------------------------------------------------------------------
// 零代码 diff 锚（AC-6 / D-8）：`runner.rs` 三词零命中
// ---------------------------------------------------------------------------

/// 边界（AC-6 / D-8）：`runner.rs` 的 `ambiguousOwner` / `INDEX` / `domain` 三词零命中
/// （本变更零代码 diff）；`FIX_HINT` 仍是**单源常量**、按换行切段只此一处（行序 =
/// `FixTarget::ALL` 的固定序）。
#[test]
#[allow(non_snake_case)]
fn runner三词零命中且FIX_HINT单源() {
    let source = include_str!("runner.rs");
    for word in ["ambiguousOwner", "INDEX", "domain"] {
        assert_eq!(
            source.matches(word).count(),
            0,
            "`runner.rs` 内 `{word}` 零命中（本变更零代码 diff）"
        );
    }
    assert_eq!(
        source.matches("const FIX_HINT").count(),
        1,
        "`FIX_HINT` 单源常量（零第二份提示常量）"
    );
    assert_eq!(
        source.matches("FIX_HINT.split").count(),
        1,
        "切段只此一处（`fix_hint` 内按换行切、按 `FixTarget::ALL` 序取段）"
    );
}

/// 正向（AC-18 ② 换面）：只有 `siblingOverlap`（漂移 `warnings[]`、`drift_fix_scope` 落
/// `Path` ⇒ 登记层）⇒ 末行只出登记段、拓扑段零命中；判据条数与报告同源。
#[test]
fn 末行同级范围越界只出登记段() {
    let temp = TempDir::new().expect("建临时目录失败");
    // 同级两元素（父级同为 `App`）的 `path` 互相包含；`App` 自身范围严格持有两侧，
    // 故 I6 零命中——本语料只产一条 `siblingOverlap`。
    write_model_quiet(
        temp.path(),
        "[element.\"App\"]\nkind = \"composite\"\npath = [\"./src/\"]\n\n\
         [element.\"App.A\"]\nkind = \"module\"\npath = [\"./src/a/\"]\n\n\
         [element.\"App.B\"]\nkind = \"module\"\npath = [\"./src/a/b/\"]\n",
    );
    write(temp.path(), "src/a/x.ts", "export const x = 1;\n");
    write(temp.path(), "src/a/b/y.ts", "export const y = 1;\n");

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("runner 不 Err");
    assert!(outcome.passed, "warn 档 ⇒ 门禁通过");
    let reference = outcome.report_ref.clone().expect("warnings 应回填报告路径");
    let report = read_report(&reference);
    let kinds: Vec<ArchiDriftKind> = report.warnings.iter().map(|entry| entry.kind).collect();
    assert_eq!(
        kinds,
        vec![ArchiDriftKind::SiblingOverlap],
        "语料只产一条 `siblingOverlap`（I6 零命中、无依赖事实）"
    );

    let text = &outcome.diagnostics;
    assert_eq!(
        text.matches("登记类（entry / path / apis / types / schema / doc）")
            .count(),
        1,
        "`Path` 落点 ⇒ 登记段恰一次：{text}"
    );
    assert_eq!(
        text.matches("拓扑类（缺元素 / 缺边 / kind 错）").count(),
        0,
        "桶位不决定取段（`warnings[]` 非空但落点在登记层）：{text}"
    );
}

// ---------------------------------------------------------------------------
// 异常：输入资产语法错 → 失败结论（passed=false、不 Err）
// ---------------------------------------------------------------------------

/// 异常：三类输入文件语法错（看护配置 JSON / 契约 schema JSON / `Cargo.toml` TOML）
/// ⇒ runner 返回 `Ok(outcome)` 且 `passed = false`、`fault = None`、`report_ref = None`、
/// `diagnostics` 含文件与解析位置（MUST NOT 以 `Err` 中断步骤）。
#[test]
fn 输入资产语法错转失败结论() {
    // ① 看护配置非法 JSON
    let config_bad = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        config_bad.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(config_bad.path(), "src/a.ts", "export const a = 1;\n");
    write(
        config_bad.path(),
        &config_relative(config_bad.path()),
        "{ \"ignore\": [",
    );
    let outcome = run(config_bad.path(), "demo", CancelFlag::never())
        .expect("配置语法错 MUST NOT Err（转失败结论）");
    assert!(!outcome.passed, "配置语法错 ⇒ passed = false");
    assert_eq!(outcome.fault, None, "语法错非执行面故障");
    assert_eq!(outcome.report_ref, None, "语法错不落报告");
    assert!(
        outcome.diagnostics.contains("语法错误") && outcome.diagnostics.contains("config.json"),
        "诊断含语法错误与文件路径：{}",
        outcome.diagnostics
    );

    // ② 契约 schema 非法 JSON
    let schema_bad = TempDir::new().expect("建临时目录失败");
    let fqn = "App.Auth";
    write_model(
        schema_bad.path(),
        &declared_chain_model(fqn, "src/auth/", "declared"),
    );
    write(
        schema_bad.path(),
        "src/auth/src/lib.rs",
        "pub fn token() {}\n",
    );
    write_contract(schema_bad.path(), fqn, "# 占位\n");
    let schema_path = archi::api::paths::schema_path(schema_bad.path(), fqn).expect("合法 FQN");
    let relative = schema_path
        .strip_prefix(schema_bad.path())
        .expect("repo 相对")
        .to_string_lossy()
        .replace('\\', "/");
    write(schema_bad.path(), &relative, "{ \"$defs\": ");
    let outcome = run(schema_bad.path(), "demo", CancelFlag::never())
        .expect("契约语法错 MUST NOT Err（转失败结论）");
    assert!(!outcome.passed, "契约语法错 ⇒ passed = false");
    assert_eq!(outcome.fault, None, "语法错非执行面故障");
    assert_eq!(outcome.report_ref, None, "语法错不落报告");
    assert!(
        outcome.diagnostics.contains("不是合法 JSON")
            && outcome.diagnostics.contains("Auth.schema.json"),
        "诊断含 JSON 语法与接口路径：{}",
        outcome.diagnostics
    );

    // ③ Cargo.toml 非法 TOML
    let manifest_bad = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        manifest_bad.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(manifest_bad.path(), "src/a.ts", "export const a = 1;\n");
    write(
        manifest_bad.path(),
        "Cargo.toml",
        "[workspace\nmembers = []\n",
    );
    write(manifest_bad.path(), "src/main.rs", "fn main() {}\n");
    let outcome = run(manifest_bad.path(), "demo", CancelFlag::never())
        .expect("清单语法错 MUST NOT Err（转失败结论）");
    assert!(!outcome.passed, "清单语法错 ⇒ passed = false");
    assert_eq!(outcome.fault, None, "语法错非执行面故障");
    assert_eq!(outcome.report_ref, None, "语法错不落报告");
    assert!(
        outcome.diagnostics.contains("语法错误") && outcome.diagnostics.contains("Cargo.toml"),
        "诊断含语法错误与清单路径：{}",
        outcome.diagnostics
    );
}

/// 边界：语义配置非法（未知键）仍以 `Err` 走既有错误臂（不转失败结论）。
#[test]
fn 语义配置非法仍Err() {
    let temp = TempDir::new().expect("建临时目录失败");
    write_model_quiet(
        temp.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
    );
    write(temp.path(), "src/a.ts", "export const a = 1;\n");
    write(
        temp.path(),
        &config_relative(temp.path()),
        "{ \"rules\": [] }",
    );
    let error = run(temp.path(), "demo", CancelFlag::never()).expect_err("语义配置非法仍 Err");
    assert!(
        error.contains("unknown field"),
        "文案含 serde 原文：{error}"
    );
}

// ---------------------------------------------------------------------------
// 本变更（AC-7 / C11）：看护配置新形态 · 配置非法走 `Err` 臂 · 报告版本 5
// ---------------------------------------------------------------------------

/// 修改（AC-7）：跨 crate 嵌套夹具改新形态 `ignore` 条目——`ancestorContainment` 按
/// 成对锚点屏蔽：`warnings[]` 零该条、`suppressed[]` 恰一条五键、报告 `version == 5`、
/// `passed` / `status` 仍由 `drift::check` 单点传导（P1 的 `apiNestedCrossCrate` 抬
/// `status = errors`）。
#[test]
#[allow(non_snake_case)]
fn 嵌套夹具新形态留痕五键与版本五() {
    let temp = TempDir::new().expect("建临时目录失败");
    write(
        temp.path(),
        &config_relative(temp.path()),
        "{\"ignore\": [{\"from\": \"App.Inner\", \"to\": \"App\", \"checks\": [\"ancestorContainment\"], \"reason\": \"跨 crate 嵌套语料\"}]}\n",
    );
    write_model_quiet(
        temp.path(),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"crates/infra/archi/\"]\n\n\
         [element.\"App.Inner\"]\nkind = \"module\"\npath = [\"crates/core/archi/\"]\n",
    );
    write(
        temp.path(),
        "crates/infra/archi/src/lib.rs",
        "pub fn run() {}\n",
    );
    write(
        temp.path(),
        "crates/core/archi/src/lib.rs",
        "pub fn inner() {}\n",
    );

    let outcome = run(temp.path(), "demo", CancelFlag::never()).expect("配置合法 ⇒ 不 Err");
    let report = read_report(&outcome.report_ref.clone().expect("报告应落盘"));
    assert_eq!(report.version, 5, "报告 version 随 REPORT_VERSION = 5");
    assert!(
        report
            .warnings
            .iter()
            .all(|entry| entry.kind != ArchiDriftKind::AncestorContainment),
        "被抑的 ancestorContainment 不进 warnings：{:?}",
        report.warnings
    );
    assert_eq!(report.suppressed.len(), 1, "suppressed[] 恰一条");
    let entry = &report.suppressed[0];
    assert_eq!(entry.kind, "ancestorContainment", "kind");
    assert_eq!(entry.element, None, "成对条目 element 为 null");
    assert_eq!(entry.from.as_deref(), Some("App.Inner"), "from 为子元素");
    assert_eq!(entry.to.as_deref(), Some("App"), "to 为最近持 path 祖先");
    assert_eq!(entry.reason, "跨 crate 嵌套语料", "reason 逐字");
    assert!(!outcome.passed, "P1 判据仍把 passed 打假（单点传导不变）");
}

/// 异常（AC-7 / gate spec 的 `Err` 臂）：观察根下的看护配置非法（缺 `checks` /
/// `checks: []` / 未知检查项 / 锚点混写 / 写旧 `pathRules` 第三键）⇒ runner 返回
/// `Err(CheckError::Config)`（内层文案点名第 N 条与成因），不产出报告、不落盘、零 panic。
#[test]
fn 看护配置非法走Err臂不落盘() {
    let cases: [(&str, &str); 5] = [
        (
            "{\"ignore\": [{\"from\": \"Billing\", \"to\": \"Auth\", \"reason\": \"缺 checks\"}]}\n",
            "缺 `checks`",
        ),
        (
            "{\"ignore\": [{\"from\": \"Billing\", \"to\": \"Auth\", \"checks\": [], \"reason\": \"空 checks\"}]}\n",
            "不得为空",
        ),
        (
            "{\"ignore\": [{\"from\": \"Billing\", \"to\": \"Auth\", \"checks\": [\"noSuchCheck\"], \"reason\": \"未知检查项\"}]}\n",
            "未知检查项",
        ),
        (
            "{\"ignore\": [{\"element\": \"Billing\", \"from\": \"Billing\", \"checks\": [\"noPath\"], \"reason\": \"混写\"}]}\n",
            "同时写了",
        ),
        (
            "{\"pathRules\": {\"disabled\": []}}\n",
            "unknown field",
        ),
    ];

    for (config, needle) in cases {
        let temp = TempDir::new().expect("建临时目录失败");
        strict_fixture(temp.path());
        write(temp.path(), &config_relative(temp.path()), config);

        let error = run(temp.path(), "demo", CancelFlag::never())
            .expect_err("配置非法 ⇒ runner 走 Err 臂（不产出部分结论）");
        assert!(
            error.contains(needle),
            "内层文案点名成因（{needle}）：{error}"
        );
        assert!(
            !report_dir(temp.path(), "demo").exists(),
            "配置非法不落盘（报告目录不建）"
        );
    }
}
