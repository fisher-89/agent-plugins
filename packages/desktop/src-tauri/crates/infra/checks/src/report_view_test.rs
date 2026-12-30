//! `report_view` 的读面单测：报告树 fixture 直驱（tempdir），零 spawn、零 Tauri。
//!
//! 覆盖面：summary + 两 suite 正常读取、覆盖绝对路径按**执行根**归一（suite root
//! 为子目录时不再剥成裸文件名）、suite 相对突变路径合并、归档形态（执行根 ≠
//! 报告树绝对路径 → `/<suite root>/` 子串回退，大小写不敏感）、单 suite 子报告
//! 缺失 / 非法的错误隔离、归并块非法降级、无 mutation 段的并集、无 summary 的
//! 空态、summary 非法的 Err；纯函数面（`normalize_path` / `find_substring_ignore_case`
//! / `merge_files` / `ChangeTestReport::annotate`）与 `report_view.rs` 的冻结面自证。

use std::fs;
use std::path::{Path, PathBuf};

use checks::model::{FileCoverageEntry, FileMutationEntry, MutationMeasured, SourceFileEntry};
use foundation::layout;

use super::{
    find_substring_ignore_case, merge_files, normalize_path, read_change_test_report,
    CaseCountsView, ChangeTestReport,
};

/// 写文件（自动建父目录）。
fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("建目录");
    }
    fs::write(path, content).expect("写文件");
}

/// 路径 POSIX 形态（JSON 串内使用：反斜杠会破坏 JSON 转义）。
fn posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// 报告树夹具：返回 (change_dir, exec_root)。
struct Fixture {
    temp: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        Self {
            temp: tempfile::TempDir::new().expect("tempdir"),
        }
    }

    fn change_dir(&self) -> PathBuf {
        self.temp.path().join("openspec/changes/demo")
    }

    fn exec_root(&self) -> PathBuf {
        self.temp.path().join("wt")
    }

    fn reports_dir(&self) -> PathBuf {
        layout::change_test_reports_in(&self.change_dir())
    }
}

/// 覆盖率条目夹具（分支 / 函数 / 原始计数全缺席）。
fn coverage_entry(lines: f64) -> FileCoverageEntry {
    FileCoverageEntry {
        lines,
        branches: None,
        functions: None,
        total_lines: None,
        covered_lines: None,
        total_branches: None,
        covered_branches: None,
        total_functions: None,
        covered_functions: None,
    }
}

/// 逐文件覆盖夹具。
fn source_entry(file: &str, lines: Option<f64>) -> SourceFileEntry {
    SourceFileEntry {
        file: file.to_owned(),
        coverage: lines.map(coverage_entry),
    }
}

/// 逐文件突变夹具（`killed` / `survived` / `ignored` 三档可调，其余计数为 0）。
fn mutation_entry(file: &str, killed: u64, survived: u64, ignored: u64) -> FileMutationEntry {
    FileMutationEntry {
        file: file.to_owned(),
        measured: MutationMeasured {
            killed,
            survived,
            timeout: 0,
            no_coverage: 0,
            compile_error: 0,
            runtime_error: 0,
            ignored,
            total: killed + survived + ignored,
            detected: killed,
            undetected: survived + ignored,
        },
    }
}

/// Stryker 段报告夹具：单文件 `mutants` 计数面（Killed / Survived / Timeout 序列）。
fn stryker_seg(file: &str, killed: usize, survived: usize, timeout: usize) -> String {
    let mut mutants: Vec<String> = Vec::new();
    for (status, count) in [
        ("Killed", killed),
        ("Survived", survived),
        ("Timeout", timeout),
    ] {
        for _ in 0..count {
            mutants.push(format!(r#"{{"status":"{status}"}}"#));
        }
    }
    format!(
        r#"{{"files":{{"{file}":{{"mutants":[{}]}}}}}}"#,
        mutants.join(",")
    )
}

const SUMMARY: &str = r#"{
  "phase": "test-execution",
  "command": "desktop change run: test-execution gate",
  "timestamp": "2026-12-11T07:49:32.8482803Z",
  "duration_seconds": 383.0,
  "total": 120,
  "passed": 120,
  "failed": 0,
  "skipped": 0,
  "conclusion": "pass",
  "problems": [],
  "plans": [
    { "id": "app_js", "framework": "vite-plus", "root": "app", "path": "reports/test/app_js" },
    { "id": "rust", "framework": "rust", "root": "src-tauri", "path": "reports/test/rust" }
  ],
  "findings": []
}"#;

/// suite root 为多级子目录的汇总夹具（AC-3 / delta 场景「两侧同键合并」）。
const SAMPLE_SUMMARY: &str = r#"{
  "phase": "test-execution",
  "command": "desktop change run: test-execution gate",
  "timestamp": "2026-12-11T07:49:32Z",
  "duration_seconds": 12.0,
  "total": 1,
  "passed": 1,
  "failed": 0,
  "skipped": 0,
  "conclusion": "pass",
  "problems": [],
  "plans": [
    { "id": "app_js", "framework": "vite-plus",
      "root": "applications/spreadsheet/core/app", "path": "reports/test/app_js" }
  ],
  "findings": []
}"#;

fn js_sub_report(exec_root: &Path) -> String {
    let abs = |rel: &str| {
        exec_root
            .join("app")
            .join(rel)
            .to_string_lossy()
            .replace('\\', "/")
    };
    format!(
        r#"{{
          "framework": "vite-plus",
          "root": "app",
          "timestamp": "2026-12-11T07:44:12.5904043Z",
          "exit_code": 0,
          "duration_ms": 5000.0,
          "summary": {{ "total": 10, "passed": 10, "failed": 0, "skipped": 0 }},
          "error_cases": [],
          "test_files": [],
          "source_files": [
            {{ "file": "{a}", "coverage": {{ "lines": 90.0, "branches": 80.0, "functions": 85.0,
               "total_lines": 10, "covered_lines": 9, "total_branches": 5, "covered_branches": 4,
               "total_functions": 2, "covered_functions": 2 }} }},
            {{ "file": "{b}", "coverage": {{ "lines": 100.0, "branches": 100.0, "functions": 100.0 }} }}
          ],
          "coverage": {{ "pass": false, "measured": {{ "lines": 95.0, "branches": 80.0, "functions": 92.5 }},
             "thresholds": {{ "lines": 99.0, "branches": 90.0, "functions": 95.0 }} }}
        }}"#,
        a = abs("src/a.ts"),
        b = abs("src/b.ts"),
    )
}

const RUST_SUB_REPORT: &str = r#"{
  "framework": "rust",
  "root": "src-tauri",
  "timestamp": "2026-12-11T07:49:32.847616Z",
  "exit_code": 0,
  "duration_ms": 320256.0,
  "summary": { "total": 110, "passed": 110, "failed": 0, "skipped": 0 },
  "error_cases": [],
  "test_files": [],
  "source_files": [
    { "file": "crates/core/src/x.rs", "coverage": { "lines": 96.8, "branches": null, "functions": 92.3 } }
  ],
  "coverage": { "pass": true, "measured": { "lines": 96.8, "branches": null, "functions": 92.3 },
    "thresholds": { "lines": 90.0, "branches": 85.0, "functions": 90.0 } }
}"#;

/// Stryker 段报告：键为执行根相对形态（与覆盖侧归一后同形）。
const STRYKER_SEG: &str = r#"{
  "files": {
    "app/src/a.ts": { "mutants": [ { "status": "Killed" }, { "status": "Killed" }, { "status": "Survived" } ] },
    "app/src/c.ts": { "mutants": [ { "status": "Killed" } ] }
  }
}"#;

const MERGED_BLOCK: &str = r#"{
  "pass": true, "score": 75.0, "threshold": 60.0,
  "measured": { "killed": 3, "survived": 1, "timeout": 0, "noCoverage": 0,
    "compileError": 0, "runtimeError": 0, "ignored": 0, "total": 4,
    "detected": 3, "undetected": 1 }
}"#;

const CARGO_SEG: &str = r#"{
  "outcomes": [
    { "scenario": { "Mutant": { "file": "crates/core/src/x.rs" } }, "summary": "CaughtMutant" },
    { "scenario": { "Mutant": { "file": "crates/core/src/x.rs" } }, "summary": "MissedMutant" }
  ]
}"#;

fn seed_full(fixture: &Fixture) {
    let reports = fixture.reports_dir();
    write(&reports.join("summary.json"), SUMMARY);
    write(
        &reports.join("app_js/report.json"),
        &js_sub_report(&fixture.exec_root()),
    );
    write(&reports.join("app_js/mutation/mutation.json"), MERGED_BLOCK);
    write(
        &reports.join("app_js/mutation/mutation-seg-0.json"),
        STRYKER_SEG,
    );
    write(&reports.join("rust/report.json"), RUST_SUB_REPORT);
    write(
        &reports.join("rust/mutation/mutation-seg-0.json"),
        CARGO_SEG,
    );
}

/// 正向：两 suite 读取，覆盖绝对路径按**执行根**归一到执行根相对、突变键同基准
/// 直接合并；`app/src/c.ts` 只有突变 → 覆盖列 `None`；`app/src/b.ts` 只有覆盖 →
/// 突变列 `None`。
#[test]
fn 读面_覆盖与突变按归一路径合并() {
    let fixture = Fixture::new();
    seed_full(&fixture);

    let report = read_change_test_report(&fixture.change_dir(), Some(&fixture.exec_root()))
        .expect("读取成功")
        .expect("报告在位");

    assert_eq!(report.conclusion.as_deref(), Some("pass"));
    assert_eq!(report.tests.total, 120);
    assert_eq!(report.plans.len(), 2);

    let js = &report.plans[0];
    assert_eq!(js.id, "app_js");
    assert_eq!(
        js.timestamp.as_deref(),
        Some("2026-12-11T07:44:12.5904043Z")
    );
    let coverage = js.coverage.as_ref().expect("覆盖块在场");
    assert!(!coverage.pass);
    assert_eq!(coverage.lines, Some(95.0));
    assert_eq!(
        (coverage.threshold_lines, coverage.threshold_branches),
        (99.0, 90.0)
    );
    let mutation = js.mutation.as_ref().expect("突变块在场");
    assert!(mutation.pass);
    assert_eq!((mutation.score, mutation.threshold), (75.0, 60.0));
    assert!(js.mutation_updated_at.is_some(), "突变文件 mtime 出线");

    let files: Vec<(&str, Option<f64>, Option<f64>)> = js
        .files
        .iter()
        .map(|file| {
            (
                file.file.as_str(),
                file.coverage.as_ref().and_then(|coverage| coverage.lines),
                file.mutation_score,
            )
        })
        .collect();
    assert_eq!(
        files,
        vec![
            ("app/src/a.ts", Some(90.0), Some(66.67)),
            ("app/src/b.ts", Some(100.0), None),
            ("app/src/c.ts", None, Some(100.0)),
        ],
        "绝对覆盖路径按执行根剥离后与 Stryker 键合并（不再剥成 suite 相对的 src/*.ts）"
    );

    let rust = &report.plans[1];
    let rust_coverage = rust.coverage.as_ref().expect("覆盖块");
    assert_eq!(rust_coverage.branches, None, "rust 无分支维度");
    assert!(rust.mutation.is_none(), "无 mutation.json → 无总分");
    assert_eq!(
        rust.files.len(),
        1,
        "rust 覆盖行与 cargo-mutants 行同键合并"
    );
    assert_eq!(
        rust.files[0].mutation_score,
        Some(50.0),
        "1 killed / (1k+1s)"
    );
}

/// 正向（AC-3 / AC-4 · delta 场景「两侧同键合并」）：执行根为工作区根、suite root
/// 为多级子目录时，覆盖绝对路径按执行根前缀剥离得完整执行根相对串（不再剥成
/// `perfLog.ts`），与 Stryker 突变键逐字相等 → 合并为同一文件行（覆盖 + 突变同列）。
#[test]
fn 读面_suite_root为子目录时按执行根剥离并与突变键同键合并() {
    let fixture = Fixture::new();
    let exec_root = fixture.exec_root();
    let plan_root = "applications/spreadsheet/core/app";
    let perf_log = format!("{plan_root}/perfLog.ts");
    let perf_log_abs = format!("{}/{perf_log}", posix(&exec_root));
    let reports = fixture.reports_dir();
    write(&reports.join("summary.json"), SAMPLE_SUMMARY);
    write(
        &reports.join("app_js/report.json"),
        &format!(
            r#"{{
              "framework": "vite-plus", "root": "{plan_root}",
              "timestamp": "2026-12-11T07:44:12Z", "exit_code": 0, "duration_ms": 1.0,
              "summary": {{ "total": 1, "passed": 1, "failed": 0, "skipped": 0 }},
              "error_cases": [], "test_files": [],
              "source_files": [{{ "file": "{perf_log_abs}", "coverage": {{ "lines": 22.0 }} }}],
              "coverage": {{ "pass": false, "measured": {{ "lines": 22.0 }},
                "thresholds": {{ "lines": 90.0, "branches": 80.0, "functions": 85.0 }} }}
            }}"#
        ),
    );
    write(
        &reports.join("app_js/mutation/mutation.json"),
        r#"{"pass":true,"score":94.83,"threshold":60.0,"measured":{"killed":304,
            "survived":17,"timeout":8,"noCoverage":0,"compileError":0,"runtimeError":0,
            "ignored":0,"total":329,"detected":312,"undetected":17}}"#,
    );
    write(
        &reports.join("app_js/mutation/mutation-seg-0.json"),
        &stryker_seg(&perf_log, 304, 17, 8),
    );

    let report = read_change_test_report(&fixture.change_dir(), Some(&exec_root))
        .expect("读取成功")
        .expect("报告在位");
    let files = &report.plans[0].files;
    assert_eq!(files.len(), 1, "两侧同键合并为同一文件行");
    assert_eq!(
        files[0].file, "applications/spreadsheet/core/app/perfLog.ts",
        "按执行根前缀剥离，suite root 段保留（不再剥成 perfLog.ts）"
    );
    assert_eq!(
        files[0].coverage.as_ref().and_then(|block| block.lines),
        Some(22.0)
    );
    assert_eq!(files[0].mutation_score, Some(94.83));
    let counts = files[0].mutation_counts.as_ref().expect("突变计数在场");
    assert_eq!(
        (counts.killed, counts.survived, counts.timeout, counts.total),
        (304, 17, 8, 329)
    );
}

/// 边界：执行根缺席（归档形态）→ 绝对路径按 suite root 子串回退。
#[test]
fn 读面_执行根缺席时按suite根子串回退() {
    let fixture = Fixture::new();
    // 覆盖路径来自一个已删除的 worktree（与执行根无关）
    let archived = PathBuf::from("/gone/wt");
    write(&fixture.reports_dir().join("summary.json"), SUMMARY);
    write(
        &fixture.reports_dir().join("app_js/report.json"),
        &js_sub_report(&archived),
    );
    write(
        &fixture.reports_dir().join("rust/report.json"),
        RUST_SUB_REPORT,
    );

    let report = read_change_test_report(&fixture.change_dir(), None)
        .expect("读取成功")
        .expect("报告在位");
    let js = &report.plans[0];
    let names: Vec<&str> = js.files.iter().map(|file| file.file.as_str()).collect();
    assert_eq!(
        names,
        vec!["app/src/a.ts", "app/src/b.ts"],
        "按 /app/ 子串回退，保留 suite root 前缀"
    );
}

/// 异常：单 suite 子报告缺失 → 该 suite 带 error，其余 suite 照常；无 summary →
/// None；summary 非法 → Err。
#[test]
fn 读面_单suite错误隔离与空态() {
    let fixture = Fixture::new();
    write(&fixture.reports_dir().join("summary.json"), SUMMARY);
    write(
        &fixture.reports_dir().join("rust/report.json"),
        RUST_SUB_REPORT,
    );

    let report = read_change_test_report(&fixture.change_dir(), None)
        .expect("读取成功")
        .expect("报告在位");
    assert!(
        report.plans[0].error.is_some(),
        "缺 report.json → suite 错误"
    );
    assert!(report.plans[0].coverage.is_none());
    assert!(report.plans[1].error.is_none(), "另一 suite 照常");
    assert!(report.plans[1].coverage.is_some());

    let empty = Fixture::new();
    assert!(
        read_change_test_report(&empty.change_dir(), None)
            .expect("空态不报错")
            .is_none(),
        "无 summary.json → None"
    );

    let broken = Fixture::new();
    write(&broken.reports_dir().join("summary.json"), "{ not json");
    assert!(
        read_change_test_report(&broken.change_dir(), None).is_err(),
        "summary 非法 → Err（读失败不伪装空态）"
    );
}

/// 边界：`plans = []` → `plans` 空；`source_files = []` 且无 mutation 目录 → `files = []`；
/// 两种空态都不报错。
#[test]
fn 读面_空plans与空source_files不报错() {
    let no_plans = Fixture::new();
    write(
        &no_plans.reports_dir().join("summary.json"),
        r#"{"phase":"test-execution","command":"c","timestamp":"2026-12-11T07:49:32Z",
            "duration_seconds":1.0,"total":0,"passed":0,"failed":0,"skipped":0,
            "conclusion":"pass","problems":[],"plans":[],"findings":[]}"#,
    );
    let report = read_change_test_report(&no_plans.change_dir(), None)
        .expect("空 plans 不报错")
        .expect("报告在位");
    assert!(report.plans.is_empty(), "plans = [] → 空列表");

    let no_files = Fixture::new();
    write(&no_files.reports_dir().join("summary.json"), SUMMARY);
    write(
        &no_files.reports_dir().join("app_js/report.json"),
        r#"{"framework":"vite-plus","root":"app","timestamp":"2026-12-11T07:44:12Z",
            "exit_code":0,"duration_ms":1.0,
            "summary":{"total":0,"passed":0,"failed":0,"skipped":0},
            "error_cases":[],"test_files":[],"source_files":[]}"#,
    );
    write(
        &no_files.reports_dir().join("rust/report.json"),
        RUST_SUB_REPORT,
    );
    let report = read_change_test_report(&no_files.change_dir(), None)
        .expect("空 source_files 不报错")
        .expect("报告在位");
    let js = &report.plans[0];
    assert!(js.error.is_none(), "空 source_files 是合法空态，不是错误");
    assert!(
        js.files.is_empty(),
        "source_files 空且无 mutation 目录 → files 空"
    );
}

/// 异常：`report.json` 非法 → 本 suite `error` 带解析原因、其余 suite 照常；
/// `mutation.json` 非法 → `mutation = None`（不报错，总分缺席是合法空态）。
#[test]
fn 读面_子报告与归并块非法各自降级() {
    let fixture = Fixture::new();
    let reports = fixture.reports_dir();
    write(&reports.join("summary.json"), SUMMARY);
    write(
        &reports.join("app_js/report.json"),
        &js_sub_report(&fixture.exec_root()),
    );
    write(&reports.join("app_js/mutation/mutation.json"), "{ not json");
    write(&reports.join("rust/report.json"), "{ not json");

    let report = read_change_test_report(&fixture.change_dir(), Some(&fixture.exec_root()))
        .expect("读取成功")
        .expect("报告在位");

    let js = &report.plans[0];
    assert!(js.error.is_none(), "js suite 子报告正常");
    assert!(js.mutation.is_none(), "mutation.json 非法 → mutation 缺席");
    assert_eq!(js.files.len(), 2, "逐文件面不受归并块非法影响");

    let rust = &report.plans[1];
    let error = rust
        .error
        .as_deref()
        .expect("report.json 非法 → 本 suite 带 error");
    assert!(
        error.contains("子报告解析失败"),
        "错误携带解析原因，实际: {error}"
    );
    assert!(rust.coverage.is_none());
}

/// 边界：zig-zag 路径与大小写前缀（Windows 形态）归一 —— 按执行根剥离，
/// 剩余段大小写保持。
#[test]
fn 读面_路径归一大小写不敏与反斜杠() {
    let fixture = Fixture::new();
    write(&fixture.reports_dir().join("summary.json"), SUMMARY);
    let exec_root = fixture.exec_root();
    // JSON 串内反斜杠须转义：用 `\\` 在文本层表示一个反斜杠
    let backslash = format!(
        "{}\\\\App\\\\src\\\\a.ts",
        exec_root.to_string_lossy().replace('\\', "\\\\")
    );
    let sub = format!(
        r#"{{
          "framework": "vite-plus", "root": "app",
          "timestamp": "2026-12-11T07:44:12Z", "exit_code": 0, "duration_ms": 1.0,
          "summary": {{ "total": 1, "passed": 1, "failed": 0, "skipped": 0 }},
          "error_cases": [], "test_files": [],
          "source_files": [{{ "file": "{backslash}", "coverage": {{ "lines": 50.0 }} }}]
        }}"#
    );
    write(&fixture.reports_dir().join("app_js/report.json"), &sub);
    write(
        &fixture.reports_dir().join("rust/report.json"),
        RUST_SUB_REPORT,
    );

    let report = read_change_test_report(&fixture.change_dir(), Some(&exec_root))
        .expect("读取成功")
        .expect("报告在位");
    assert_eq!(
        report.plans[0].files[0].file, "App/src/a.ts",
        "反斜杠 POSIX 化 + 执行根前缀大小写不敏感（App 段大小写保持）"
    );
}

/// 正向：相对路径原样返回（不拼 base、不改写）。
#[test]
fn normalize_path_相对路径原样返回() {
    assert_eq!(
        normalize_path("crates/core/src/x.rs", None, "src-tauri"),
        "crates/core/src/x.rs",
        "相对路径不拼 base、不改写"
    );
    assert_eq!(
        normalize_path("crates/core/src/x.rs", Some(Path::new("/wt")), "src-tauri"),
        "crates/core/src/x.rs",
        "相对路径不以执行根起手 → 原样"
    );
}

/// 正向（AC-3）：绝对路径按执行根前缀剥离 —— base 由「执行根 + suite root」改
/// 执行根，root 为子目录时不再把 suite root 也剥掉。
#[test]
fn normalize_path_绝对路径按执行根前缀剥离且保留suite_root段() {
    assert_eq!(
        normalize_path(
            "/wt/applications/spreadsheet/core/app/perfLog.ts",
            Some(Path::new("/wt")),
            "applications/spreadsheet/core/app"
        ),
        "applications/spreadsheet/core/app/perfLog.ts",
        "按执行根剥离，suite root 段保留（不再剥成 perfLog.ts）"
    );
    assert_eq!(
        normalize_path("/wt/app/src/a.ts", Some(Path::new("/wt/")), "app"),
        "app/src/a.ts",
        "执行根尾分隔符不误判"
    );
}

/// 边界：前缀大小写不敏感 + 反斜杠形态（剩余段大小写保持）。
#[test]
fn normalize_path_前缀大小写不敏与反斜杠形态() {
    assert_eq!(
        normalize_path("/WT\\App\\src\\a.ts", Some(Path::new("/wt")), "app"),
        "App/src/a.ts",
        "反斜杠 POSIX 化后按执行根前缀大小写不敏感剥离"
    );
}

/// 边界：root 空串 / `.` 不触发 `/<suite root>/` 子串回退；`exec_root = Some` 仍按
/// 执行根前缀剥离；`exec_root = None` 保留 POSIX 原串（行为与改前一致）。
#[test]
fn normalize_path_root为空或点时不触发子串回退() {
    for plan_root in ["", "."] {
        assert_eq!(
            normalize_path("/wt/App/src/a.ts", Some(Path::new("/wt")), plan_root),
            "App/src/a.ts",
            "exec_root 在位仍按执行根前缀剥离（root={plan_root:?}）"
        );
        assert_eq!(
            normalize_path("/gone/App/src/a.ts", None, plan_root),
            "/gone/App/src/a.ts",
            "无执行根且 root 空 / . → 保留 POSIX 化原串（root={plan_root:?}）"
        );
    }
}

/// 边界（AC-3 / delta 场景「归档路径按 suite root 子串回退」）：绝对路径不以执行根
/// 起手（归档 / 旧 worktree）且含 `/<suite root>/` 段、大小写不一致 → 回退得执行根
/// 相对形态。
#[test]
fn normalize_path_归档路径按suite根子串回退且大小写不敏() {
    assert_eq!(
        normalize_path("/gone/wt/App/src/a.ts", None, "app"),
        "App/src/a.ts",
        "不以执行根起手 → 按 /<suite root>/ 子串回退（大小写不敏感）"
    );
}

/// 边界：多级 suite root 子串回退命中整段 → 与 Stryker 键同形（`applications/
/// spreadsheet/core/app/perfLog.ts`）。
#[test]
fn normalize_path_多级suite根子串回退与突变键同形() {
    assert_eq!(
        normalize_path(
            "/gone/wt/applications/spreadsheet/core/app/perfLog.ts",
            None,
            "applications/spreadsheet/core/app"
        ),
        "applications/spreadsheet/core/app/perfLog.ts",
        "多级 root 子串回退命中整段"
    );
}

/// 边界：均不中（`exec_root = None` 且不含 `/<suite root>/` 段，或 root 空 / `.`）→
/// 保留 POSIX 化原串（反斜杠换 `/`），不静默丢行。
#[test]
fn normalize_path_均不中保留POSIX化原串() {
    assert_eq!(
        normalize_path("C:\\gone\\misc\\x.ts", None, "app"),
        "C:/gone/misc/x.ts",
        "均不中 → 保留 POSIX 化原串"
    );
    assert_eq!(
        normalize_path("/gone/misc/x.ts", Some(Path::new("/wt")), "app"),
        "/gone/misc/x.ts",
        "执行根前缀不中且无 /app/ 段 → 原串"
    );
}

/// 边界：多字节路径（中文 / emoji 段）按 char 边界对齐不 panic、命中结果与 ASCII
/// 口径一致。
#[test]
fn normalize_path_多字节路径按char边界对齐() {
    assert_eq!(
        normalize_path("/gone/变更/App/源😀.ts", None, "变更/app"),
        "变更/App/源😀.ts",
        "多字节段 + 大小写折叠命中，命中点落在 char 边界"
    );
    assert_eq!(
        normalize_path("/gone/变更/App/源😀.ts", None, "变更/不存在的段"),
        "/gone/变更/App/源😀.ts",
        "多字节 haystack 未命中不 panic"
    );
}

/// 边界：超长路径（>1000 chars，含 root 段）归一结果正确、不截断。
#[test]
fn normalize_path_超长路径归一不截断() {
    let long_segment = "a".repeat(1200);
    let normalized = normalize_path(
        &format!("/wt/{long_segment}/app/src/long.ts"),
        Some(Path::new("/wt")),
        "app",
    );
    assert_eq!(
        normalized,
        format!("{long_segment}/app/src/long.ts"),
        "超长路径按执行根剥离后不截断"
    );
    assert!(normalized.len() > 1000, "结果长度保持");
    assert_eq!(
        normalize_path(&format!("/gone/{long_segment}/app/src/x.ts"), None, "app"),
        "app/src/x.ts",
        "超长路径子串回退同样正确"
    );
}

/// 正向：ASCII 大小写折叠命中并给出起始索引。
#[test]
fn find_substring_ignore_case_ASCII大小写折叠命中() {
    assert_eq!(
        find_substring_ignore_case("/GONE/APP/", "/app/"),
        Some(5),
        "第 6 字节起命中 /APP/（ASCII 折叠）"
    );
    assert_eq!(
        find_substring_ignore_case("/gone/app/src/a.ts", "/APP/"),
        Some(5),
        "needle 大小写与 haystack 相异同样命中"
    );
}

/// 边界：needle 长于 haystack / 空 haystack / 多字节 haystack 不 panic；未命中返回
/// `None`；命中索引落在 char 边界。
#[test]
fn find_substring_ignore_case_边界不panic与未命中() {
    assert_eq!(
        find_substring_ignore_case("/app/", "/app/more/"),
        None,
        "needle 长于 haystack → None"
    );
    assert_eq!(find_substring_ignore_case("", "/app/"), None, "空 haystack");
    assert_eq!(
        find_substring_ignore_case("/gone/wt/x.ts", "/app/"),
        None,
        "未命中返回 None"
    );
    assert_eq!(
        find_substring_ignore_case("/gone/变更/", "/变更/"),
        Some(5),
        "多字节命中点落在 char 边界"
    );
    let haystack = "/源😀/App/x";
    let index = find_substring_ignore_case(haystack, "/app/").expect("多字节 haystack 应命中");
    assert!(
        haystack.is_char_boundary(index),
        "命中索引必须落在 char 边界，实际 {index}"
    );
    assert_eq!(&haystack[index..], "/App/x", "命中切片完整");
}

/// 正向：同键合并（覆盖 + 突变同列）；不同键各自成行；结果按路径字典序。
#[test]
fn merge_files_同键合并并按路径字典序排序() {
    let sources = vec![
        source_entry("/wt/app/src/b.ts", Some(100.0)),
        source_entry("/wt/app/src/a.ts", Some(90.0)),
    ];
    let mutations = vec![
        mutation_entry("app/src/c.ts", 1, 0, 0),
        mutation_entry("app/src/a.ts", 2, 1, 0),
    ];
    let files = merge_files(Some(Path::new("/wt")), "app", &sources, &mutations);
    let rows: Vec<(&str, Option<f64>, Option<f64>)> = files
        .iter()
        .map(|file| {
            (
                file.file.as_str(),
                file.coverage.as_ref().and_then(|block| block.lines),
                file.mutation_score,
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            ("app/src/a.ts", Some(90.0), Some(66.67)),
            ("app/src/b.ts", Some(100.0), None),
            ("app/src/c.ts", None, Some(100.0)),
        ],
        "同键合并单行同时含覆盖与突变；不同键各自成行；按路径字典序"
    );
}

/// 边界（AC-4）：同键不重复计行 —— 样本 1579 行 `source_files` + 突变键已在
/// `source_files` 内（`perfLog.ts`）→ `files.len() == 1579`（不是 1580）。
#[test]
fn merge_files_同键不重复计行_样本1579行() {
    let plan_root = "applications/spreadsheet/core/app";
    let mut sources: Vec<SourceFileEntry> = (0..1578)
        .map(|index| source_entry(&format!("/gone/wt/{plan_root}/f{index:04}.ts"), Some(100.0)))
        .collect();
    sources.push(source_entry(
        &format!("/gone/wt/{plan_root}/perfLog.ts"),
        Some(22.0),
    ));
    assert_eq!(sources.len(), 1579);

    let mutations = vec![mutation_entry(
        "applications/spreadsheet/core/app/perfLog.ts",
        304,
        17,
        0,
    )];
    let files = merge_files(None, plan_root, &sources, &mutations);
    assert_eq!(
        files.len(),
        1579,
        "突变键已在 source_files 内 → 不重复计行（不是 1580）"
    );
    let perf_log = files
        .iter()
        .find(|file| file.file == "applications/spreadsheet/core/app/perfLog.ts")
        .expect("perfLog.ts 行在位");
    assert_eq!(
        perf_log.coverage.as_ref().and_then(|block| block.lines),
        Some(22.0)
    );
    let counts = perf_log
        .mutation_counts
        .as_ref()
        .expect("突变计数并到同一行");
    assert_eq!(
        (counts.killed, counts.survived, counts.total),
        (304, 17, 321)
    );
}

/// 边界（delta 场景「单侧缺席留空」）：只在覆盖报告出现 → 突变列 `None`；只在突变
/// 报告出现 → 覆盖列 `None`；两侧行都保留不丢。
#[test]
fn merge_files_单侧缺席留空() {
    let sources = vec![source_entry("app/src/only_cov.ts", Some(80.0))];
    let mutations = vec![mutation_entry("app/src/only_mut.ts", 1, 1, 0)];
    let files = merge_files(None, "app", &sources, &mutations);
    assert_eq!(files.len(), 2, "两侧并集，行保留不丢");
    assert_eq!(files[0].file, "app/src/only_cov.ts");
    assert!(
        files[0].mutation_score.is_none() && files[0].mutation_counts.is_none(),
        "只在覆盖侧 → 突变列缺席"
    );
    assert_eq!(files[1].file, "app/src/only_mut.ts");
    assert!(files[1].coverage.is_none(), "只在突变侧 → 覆盖列缺席");
    assert_eq!(files[1].mutation_score, Some(50.0));
}

/// 边界：空 / 单元素 / 超大列表 —— 两侧俱空 → `files = []`；单元素保持；1579 行
/// 超大列表顺序稳定（字典序、零重复）。
#[test]
fn merge_files_空与单元素与超大列表() {
    assert!(
        merge_files(None, "app", &[], &[]).is_empty(),
        "两侧俱空 → 空并集"
    );

    let single = merge_files(None, "app", &[source_entry("src/x.rs", Some(1.0))], &[]);
    assert_eq!(single.len(), 1, "单元素保持");
    assert_eq!(single[0].file, "src/x.rs");

    let sources: Vec<SourceFileEntry> = (0..1579)
        .rev()
        .map(|index| source_entry(&format!("app/src/f{index:04}.ts"), Some(50.0)))
        .collect();
    let files = merge_files(None, "app", &sources, &[]);
    assert_eq!(files.len(), 1579);
    let names: Vec<&str> = files.iter().map(|file| file.file.as_str()).collect();
    let mut expected: Vec<&str> = names.clone();
    expected.sort_unstable();
    expected.dedup();
    assert_eq!(names, expected, "1579 行按路径字典序且零重复");
}

/// 边界（AC-4）：无 `mutation-seg-*.json` → 并集 = 仅 `source_files` 全量、
/// `mutation_score` 全 `None`。
#[test]
fn merge_files_无突变段时并集仅覆盖侧() {
    let sources = vec![
        source_entry("src/a.ts", Some(10.0)),
        source_entry("src/b.ts", None),
    ];
    let files = merge_files(None, "app", &sources, &[]);
    assert_eq!(files.len(), 2, "无 mutation-seg → 并集 = 仅 source_files");
    assert!(
        files.iter().all(|file| file.mutation_score.is_none()),
        "突变得分全 None"
    );
    assert!(
        files.iter().all(|file| file.mutation_counts.is_none()),
        "突变计数全 None"
    );
    assert!(
        files
            .iter()
            .any(|file| file.file == "src/b.ts" && file.coverage.is_none()),
        "覆盖缺席的 source_files 行仍成行"
    );
}

/// 异常：某段 `mutation-seg-*.json` 非法 → 跳过该段，其余段与 `source_files` 并集
/// 照常（不整 suite 报错；总分仍取 `mutation.json`）。
#[test]
fn merge_files_非法突变段跳过其余段与并集照常() {
    let fixture = Fixture::new();
    let reports = fixture.reports_dir();
    write(&reports.join("summary.json"), SUMMARY);
    write(
        &reports.join("app_js/report.json"),
        &js_sub_report(&fixture.exec_root()),
    );
    write(&reports.join("rust/report.json"), RUST_SUB_REPORT);
    write(&reports.join("app_js/mutation/mutation.json"), MERGED_BLOCK);
    write(
        &reports.join("app_js/mutation/mutation-seg-0.json"),
        "{ not json",
    );
    write(
        &reports.join("app_js/mutation/mutation-seg-1.json"),
        r#"{"files": { "app/src/a.ts": { "mutants": [ { "status": "Killed" } ] } }}"#,
    );

    let report = read_change_test_report(&fixture.change_dir(), Some(&fixture.exec_root()))
        .expect("读取成功")
        .expect("报告在位");
    let js = &report.plans[0];
    assert!(js.error.is_none(), "坏段不整 suite 报错");
    let a = js
        .files
        .iter()
        .find(|file| file.file == "app/src/a.ts")
        .expect("a.ts 行在位");
    assert_eq!(a.mutation_score, Some(100.0), "坏段跳过，好段照常合并");
    assert!(js.mutation.is_some(), "总分仍取 mutation.json");
    assert!(
        js.files.iter().all(|file| file.file != "app/src/c.ts"),
        "坏段的键不入并集"
    );
}

/// 边界（delta 场景「无可判突变体不显示满分」）：计数全落 ignored / compileError /
/// runtimeError → `mutation_score = None`，`mutation_counts` 仍输出八项计数。
#[test]
fn merge_files_无可判突变体得分为None计数仍在() {
    let fixture = Fixture::new();
    let reports = fixture.reports_dir();
    write(&reports.join("summary.json"), SUMMARY);
    write(
        &reports.join("app_js/report.json"),
        &js_sub_report(&fixture.exec_root()),
    );
    write(&reports.join("rust/report.json"), RUST_SUB_REPORT);
    write(&reports.join("app_js/mutation/mutation.json"), MERGED_BLOCK);
    write(
        &reports.join("app_js/mutation/mutation-seg-0.json"),
        r#"{"files": { "app/src/a.ts": { "mutants": [
            { "status": "Ignored" }, { "status": "CompileError" }, { "status": "RuntimeError" }
        ] } }}"#,
    );

    let report = read_change_test_report(&fixture.change_dir(), Some(&fixture.exec_root()))
        .expect("读取成功")
        .expect("报告在位");
    let a = report.plans[0]
        .files
        .iter()
        .find(|file| file.file == "app/src/a.ts")
        .expect("a.ts 行在位");
    assert!(
        a.mutation_score.is_none(),
        "无可判突变体 → None（页面 `—`，不显示 100）"
    );
    let counts = a.mutation_counts.as_ref().expect("八项计数仍输出");
    assert_eq!(
        (
            counts.killed,
            counts.survived,
            counts.timeout,
            counts.no_coverage,
            counts.compile_error,
            counts.runtime_error,
            counts.ignored,
            counts.total
        ),
        (0, 0, 0, 0, 1, 1, 1, 3)
    );
}

/// annotate：模块归属按文件回填（键为执行根相对形态）。
#[test]
fn annotate_回填模块归属() {
    let fixture = Fixture::new();
    seed_full(&fixture);
    let mut report = read_change_test_report(&fixture.change_dir(), Some(&fixture.exec_root()))
        .expect("读取成功")
        .expect("报告在位");

    report.annotate(|file| {
        if file.starts_with("app/src/") {
            Some("App.Front".to_owned())
        } else {
            None
        }
    });

    let js = &report.plans[0];
    let rows: Vec<(&str, Option<&str>)> = js
        .files
        .iter()
        .map(|file| (file.file.as_str(), file.module.as_deref()))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("app/src/a.ts", Some("App.Front")),
            ("app/src/b.ts", Some("App.Front")),
            ("app/src/c.ts", Some("App.Front")),
        ],
        "模块按归属回填"
    );
    assert_eq!(report.plans[1].files[0].module, None);
}

/// 边界：`owner` 闭包返回 `None`（无主文件 / 模型未覆盖）→ `module = None`，
/// 文件行保留。
#[test]
fn annotate_无主文件module为None行保留() {
    let fixture = Fixture::new();
    seed_full(&fixture);
    let mut report = read_change_test_report(&fixture.change_dir(), Some(&fixture.exec_root()))
        .expect("读取成功")
        .expect("报告在位");

    report.annotate(|_| None);
    let js = &report.plans[0];
    assert_eq!(js.files.len(), 3, "无主文件不丢行");
    assert!(
        js.files.iter().all(|file| file.module.is_none()),
        "无主 → module 全 None"
    );
}

/// 边界（AC-1 / AC-3）：回调调用面 —— 每个文件行恰被调用一次，入参逐字等于行键
/// （`annotate` 只做映射、不重算归属）。
#[test]
fn annotate_每个文件恰被回调一次且入参为归一后键() {
    let fixture = Fixture::new();
    seed_full(&fixture);
    let mut report = read_change_test_report(&fixture.change_dir(), Some(&fixture.exec_root()))
        .expect("读取成功")
        .expect("报告在位");

    let expected: Vec<String> = report
        .plans
        .iter()
        .flat_map(|plan| plan.files.iter().map(|file| file.file.clone()))
        .collect();
    let mut seen: Vec<String> = Vec::new();
    report.annotate(|file| {
        seen.push(file.to_owned());
        Some("App.Front".to_owned())
    });

    assert_eq!(seen.len(), 4, "两 suite 共四行（js 三 + rust 一）");
    assert_eq!(seen, expected, "每行恰被调用一次、入参逐字等于行键");
    assert!(
        report
            .plans
            .iter()
            .flat_map(|plan| plan.files.iter())
            .all(|file| file.module.as_deref() == Some("App.Front")),
        "回调返回值即回填值（不重算归属）"
    );
}

/// 边界：空报告（`plans = []`）→ 零回调、零副作用、不 panic。
#[test]
fn annotate_空报告不触发回调() {
    let mut report = ChangeTestReport {
        generated_at: None,
        conclusion: None,
        duration_seconds: None,
        tests: CaseCountsView::default(),
        plans: Vec::new(),
    };
    let mut calls = 0;
    report.annotate(|_| {
        calls += 1;
        Some("App".to_owned())
    });
    assert_eq!(calls, 0, "空报告零回调");
    assert!(report.plans.is_empty(), "plans 仍为空");
}

/// 边界：suite 空文件（`plans[0].files = []`）→ 空 suite 零回调，其余 suite 照常。
#[test]
fn annotate_suite空文件列表不触发回调() {
    let fixture = Fixture::new();
    seed_full(&fixture);
    let mut report = read_change_test_report(&fixture.change_dir(), Some(&fixture.exec_root()))
        .expect("读取成功")
        .expect("报告在位");
    report.plans[0].files.clear();

    let mut calls = 0;
    report.annotate(|_| {
        calls += 1;
        Some("App".to_owned())
    });

    assert!(report.plans[0].files.is_empty(), "空文件列表仍为空");
    assert_eq!(calls, 1, "仅 rust suite 的一行触发回调");
    assert_eq!(report.plans[1].files[0].module.as_deref(), Some("App"));
}

/// 边界（AC-5 · D-4 / D-5）：源码自证 —— 私有 `join_plan_root` 已删（零命中）、
/// `find_substring_ignore_case` 在场、`FileTestReport.file` 的 specta 字段注释为
/// 新口径（执行根相对）、`changed` 列与初始化/旧注释零命中、`annotate` 为单回调
/// 签名（旧双参形态零命中）、协议 `lib.i.rs` 的 `FileTestReport` 块同源零 `changed`。
#[test]
fn report_view冻结面与死代码清理() {
    let source = include_str!("report_view.rs");
    assert_eq!(
        source.matches("fn join_plan_root").count(),
        0,
        "D-4：私有 join_plan_root 已删（零命中）"
    );
    assert_eq!(
        source.matches("join_plan_root").count(),
        0,
        "D-4：零残留引用"
    );
    assert_eq!(
        source.matches("fn find_substring_ignore_case").count(),
        1,
        "D-3：大小写不敏感子串定位在场"
    );
    assert!(
        source.contains(
            "    /// 执行根相对 POSIX 路径（归一失败时保留工具报告原样）\n    pub file: String,"
        ),
        "D-5：FileTestReport.file 的 specta 字段注释逐字保留（改它会推出 bindings diff）"
    );
    assert_eq!(
        source.matches("pub changed").count(),
        0,
        "AC-3：FileTestReport.changed 列已退役（零命中）"
    );
    assert_eq!(
        source.matches("changed: Option<bool>").count(),
        0,
        "AC-3：changed 字段声明零命中"
    );
    assert_eq!(
        source.matches("changed: None").count(),
        0,
        "AC-3：并集初始化处 changed: None 零命中"
    );
    assert_eq!(
        source.matches("本 change 编辑集是否含该文件").count(),
        0,
        "AC-3：changed 的 specta 旧注释零命中"
    );
    assert!(
        source
            .contains("pub fn annotate(&mut self, mut owner: impl FnMut(&str) -> Option<String>)"),
        "AC-3：annotate 为单回调签名"
    );
    assert_eq!(
        source.matches("changed: Option<&[String]>").count(),
        0,
        "AC-3：旧双参形态（changed + owner）零命中"
    );

    let protocol = include_str!("lib.i.rs");
    let start = protocol
        .find("pub struct FileTestReport {")
        .expect("协议 FileTestReport 块在位");
    let rest = &protocol[start..];
    let end = rest.find("\n}").expect("协议 FileTestReport 块收尾");
    let block = &rest[..end];
    assert_eq!(
        block.matches("changed").count(),
        0,
        "AC-3：协议 FileTestReport 块零 changed: {block}"
    );
    assert!(
        block.contains("/// 执行根相对 POSIX 路径（归一不中时保留报告原样）。"),
        "协议 file 注释口径逐字在位: {block}"
    );
}
