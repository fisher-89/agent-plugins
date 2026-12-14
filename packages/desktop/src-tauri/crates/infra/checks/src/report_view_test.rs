//! `report_view` 的读面单测：报告树 fixture 直驱（tempdir），零 spawn、零 Tauri。
//!
//! 覆盖面：summary + 两 suite 正常读取、覆盖绝对路径归一、suite 相对突变路径合并、
//! 归档形态（执行根 ≠ 报告树绝对路径）、单 suite 子报告缺失的错误隔离、无突变
//! 报告的覆盖面照常、无 summary 的空态、summary 非法的 Err。

use std::fs;
use std::path::{Path, PathBuf};

use foundation::layout;

use super::read_change_test_report;

/// 写文件（自动建父目录）。
fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("建目录");
    }
    fs::write(path, content).expect("写文件");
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

const STRYKER_SEG: &str = r#"{
  "files": {
    "src/a.ts": { "mutants": [ { "status": "Killed" }, { "status": "Killed" }, { "status": "Survived" } ] },
    "src/c.ts": { "mutants": [ { "status": "Killed" } ] }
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

/// 正向：两 suite 读取，覆盖绝对路径归一到 suite 相对、突变路径直接合并；
/// `src/c.ts` 只有突变 → 覆盖列 `None`；`src/b.ts` 只有覆盖 → 突变列 `None`。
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
            ("src/a.ts", Some(90.0), Some(66.67)),
            ("src/b.ts", Some(100.0), None),
            ("src/c.ts", None, Some(100.0)),
        ],
        "绝对覆盖路径归一后与 suite 相对突变路径合并"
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

/// 边界：zig-zag 路径与大小写前缀（Windows 形态）归一。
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
        report.plans[0].files[0].file, "src/a.ts",
        "反斜杠 + 大小写差异（App vs app）仍归一到 suite 相对"
    );
}

/// annotate：变更集与模块归属按文件回填；变更集缺席时该列整列 `None`。
#[test]
fn annotate_回填变更范围与模块归属() {
    let fixture = Fixture::new();
    seed_full(&fixture);
    let mut report = read_change_test_report(&fixture.change_dir(), Some(&fixture.exec_root()))
        .expect("读取成功")
        .expect("报告在位");

    let changed = vec!["src/a.ts".to_owned(), "src/c.ts".to_owned()];
    report.annotate(Some(&changed), |file| {
        if file.starts_with("src/") {
            Some("App.Front".to_owned())
        } else {
            None
        }
    });

    let js = &report.plans[0];
    let rows: Vec<(&str, Option<bool>, Option<&str>)> = js
        .files
        .iter()
        .map(|file| (file.file.as_str(), file.changed, file.module.as_deref()))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("src/a.ts", Some(true), Some("App.Front")),
            ("src/b.ts", Some(false), Some("App.Front")),
            ("src/c.ts", Some(true), Some("App.Front")),
        ],
        "变更集按文件命中，模块按归属回填"
    );
    assert_eq!(
        report.plans[1].files[0].changed,
        Some(false),
        "rust suite 的文件不在变更集"
    );

    report.annotate(None, |_| None);
    assert!(
        report.plans[0]
            .files
            .iter()
            .all(|file| file.changed.is_none()),
        "变更集缺席 → 整列 null（不误判为未变更）"
    );
}
