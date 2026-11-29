use std::path::{Path, PathBuf};

use checks::model::{
    CaseSummary, CoverageBlock, CoverageMeasured, CoverageThresholds, FileCoverageEntry,
    SourceFileEntry, SubReport,
};
use checks::parser::CoverageFormat;

use crate::testexec::detect::{ResultsFormat, TestPlan};

use super::{apply, scoped_measured};

fn plan(root: &str, coverage_format: CoverageFormat) -> TestPlan {
    TestPlan {
        id: format!("{root}_jest"),
        framework: "jest".to_owned(),
        root: root.to_owned(),
        cwd: PathBuf::from(root),
        files: Vec::new(),
        config_args: None,
        shell_template: String::new(),
        cmd_template: String::new(),
        coverage_format,
        coverage_output: "coverage-summary.json",
        results_output: "results.json",
        results_format: ResultsFormat::Istanbul,
        omit_files_safe: true,
    }
}

fn entry(
    file: &str,
    lines: (u64, u64),
    branches: Option<(u64, u64)>,
    functions: Option<(u64, u64)>,
) -> SourceFileEntry {
    let pct = |(covered, total): (u64, u64)| {
        if total == 0 {
            0.0
        } else {
            (covered as f64 / total as f64 * 10000.0).round() / 100.0
        }
    };
    SourceFileEntry {
        file: file.to_owned(),
        coverage: Some(FileCoverageEntry {
            lines: pct(lines),
            branches: branches.map(pct),
            functions: functions.map(pct),
            total_lines: Some(lines.1),
            covered_lines: Some(lines.0),
            total_branches: branches.map(|(_, total)| total),
            covered_branches: branches.map(|(covered, _)| covered),
            total_functions: functions.map(|(_, total)| total),
            covered_functions: functions.map(|(covered, _)| covered),
        }),
    }
}

fn absolute(root: &Path, relative: &str) -> String {
    root.join(relative).to_string_lossy().replace('\\', "/")
}

#[test]
fn 范围收窄_按suite_root重算三维实测() {
    let root = Path::new("scope-test-root");
    let files = vec![
        entry(
            &absolute(root, "app/src/a.ts"),
            (8, 10),
            Some((3, 4)),
            Some((2, 2)),
        ),
        entry(
            &absolute(root, "app/src/b.ts"),
            (2, 10),
            Some((0, 4)),
            Some((0, 2)),
        ),
        entry(
            &absolute(root, "other/src/c.ts"),
            (0, 10),
            Some((0, 4)),
            Some((0, 2)),
        ),
    ];
    let plan = plan("app", CoverageFormat::Istanbul);

    let measured = scoped_measured(root, &plan, &files).expect("root 内命中 → 收窄实测");
    assert_eq!(
        measured,
        CoverageMeasured {
            lines: Some(50.0),
            branches: Some(37.5),
            functions: Some(50.0),
        },
        "只累加 suite root 下的文件，root 外条目（other/…）不参与"
    );
}

#[test]
fn 范围收窄_suite_root为点或空回落全域() {
    let root = Path::new("scope-test-root");
    let files = vec![entry(
        &absolute(root, "app/src/a.ts"),
        (8, 10),
        Some((3, 4)),
        Some((2, 2)),
    )];

    for global_root in [".", "", "/"] {
        let plan = plan(global_root, CoverageFormat::Istanbul);
        assert_eq!(
            scoped_measured(root, &plan, &files),
            None,
            "suite root {global_root:?} 锚定全工程 → 保留框架全域实测"
        );
    }
}

#[test]
fn 范围收窄_无命中回落全域() {
    let root = Path::new("scope-test-root");
    let files = vec![entry(
        &absolute(root, "other/src/a.ts"),
        (8, 10),
        Some((3, 4)),
        Some((2, 2)),
    )];
    let plan = plan("app", CoverageFormat::Istanbul);
    assert_eq!(
        scoped_measured(root, &plan, &files),
        None,
        "root 内无逐文件条目 → 调用方保留框架全域实测"
    );
}

#[test]
fn 范围收窄_非istanbul工件不生效() {
    let root = Path::new("scope-test-root");
    let files = vec![entry(
        &absolute(root, "app/src/a.ts"),
        (8, 10),
        None,
        None,
    )];
    let plan = plan("app", CoverageFormat::LlvmCov);
    assert_eq!(
        scoped_measured(root, &plan, &files),
        None,
        "llvm-cov 逐文件工件不携三维计数 → 保留全域口径"
    );
}

#[test]
fn 范围收窄_相对路径条目同样命中() {
    let root = Path::new("scope-test-root");
    let files = vec![entry(
        "app/src/a.ts",
        (8, 10),
        Some((3, 4)),
        Some((2, 2)),
    )];
    let plan = plan("app", CoverageFormat::Istanbul);
    let measured = scoped_measured(root, &plan, &files).expect("相对条目命中");
    assert_eq!(measured.lines, Some(80.0));
}

#[test]
fn 范围收窄_root按路径段边界匹配() {
    let root = Path::new("scope-test-root");
    let plan = plan("app", CoverageFormat::Istanbul);
    let files = vec![entry(
        &absolute(root, "app2/src/a.ts"),
        (0, 10),
        Some((0, 4)),
        Some((0, 2)),
    )];
    assert_eq!(
        scoped_measured(root, &plan, &files),
        None,
        "`app2` 不是 `app` 的子路径（按路径段边界，不做裸前缀匹配）"
    );
}

#[test]
fn 范围收窄_suite_root反斜杠归一() {
    let root = Path::new("scope-test-root");
    let files = vec![entry(
        &absolute(root, "app/src/a.ts"),
        (8, 10),
        Some((3, 4)),
        Some((2, 2)),
    )];
    let plan = plan("app\\src", CoverageFormat::Istanbul);
    let measured = scoped_measured(root, &plan, &files).expect("反斜杠 root 归一后命中");
    assert_eq!(measured.lines, Some(80.0));
}

fn sub_report(source_files: Vec<SourceFileEntry>, coverage: Option<CoverageBlock>) -> SubReport {
    SubReport {
        framework: "jest".to_owned(),
        root: "app".to_owned(),
        timestamp: String::new(),
        exit_code: 0,
        duration_ms: 0.0,
        summary: CaseSummary::default(),
        error_cases: Vec::new(),
        test_files: Vec::new(),
        source_files,
        coverage,
        mutation: None,
        findings: None,
    }
}

#[test]
fn 范围应用_替换实测并按新值重算达阈() {
    let root = Path::new("scope-test-root");
    let files = vec![entry(
        &absolute(root, "app/src/a.ts"),
        (8, 10),
        Some((3, 4)),
        Some((2, 2)),
    )];
    let mut sub = sub_report(
        files,
        Some(CoverageBlock {
            pass: true,
            measured: CoverageMeasured {
                lines: Some(99.0),
                branches: Some(99.0),
                functions: Some(99.0),
            },
            thresholds: CoverageThresholds {
                lines: 85.0,
                branches: 75.0,
                functions: 80.0,
            },
            overrides: None,
        }),
    );
    let plan = plan("app", CoverageFormat::Istanbul);

    apply(root, &plan, &mut sub);
    let coverage = sub.coverage.expect("覆盖块在位");
    assert_eq!(
        coverage.measured,
        CoverageMeasured {
            lines: Some(80.0),
            branches: Some(75.0),
            functions: Some(100.0),
        },
        "判定改读 suite root 内的实测值"
    );
    assert!(!coverage.pass, "lines 80 < 85 → 未达阈重算");
}

#[test]
fn 范围应用_无覆盖块或全工程锚零改动() {
    let root = Path::new("scope-test-root");
    let files = vec![entry(
        &absolute(root, "app/src/a.ts"),
        (8, 10),
        Some((3, 4)),
        Some((2, 2)),
    )];

    let mut missing_block = sub_report(files.clone(), None);
    apply(
        root,
        &plan("app", CoverageFormat::Istanbul),
        &mut missing_block,
    );
    assert!(missing_block.coverage.is_none(), "采集缺席不造覆盖块");

    let original = CoverageBlock {
        pass: false,
        measured: CoverageMeasured {
            lines: Some(10.0),
            branches: Some(10.0),
            functions: Some(10.0),
        },
        thresholds: CoverageThresholds {
            lines: 85.0,
            branches: 75.0,
            functions: 80.0,
        },
        overrides: None,
    };
    let mut global = sub_report(files, Some(original.clone()));
    apply(root, &plan(".", CoverageFormat::Istanbul), &mut global);
    assert_eq!(
        global.coverage,
        Some(original),
        "全工程锚 → 实测/判定逐字保留"
    );
}
