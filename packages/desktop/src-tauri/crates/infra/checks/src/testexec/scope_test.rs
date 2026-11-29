use std::fs;
use std::path::{Path, PathBuf};

use checks::model::{
    CaseSummary, CoverageBlock, CoverageMeasured, CoverageThresholds, FileCoverageEntry,
    SourceFileEntry, SubReport,
};
use checks::parser::CoverageFormat;

use crate::testexec::detect::{ResultsFormat, TestPlan};

use super::{apply, parse_coverage_scope, read_coverage_scope, scoped_measured, test_design_path};

/// 范围解析装置：test-design 文本（`## 单元测试` 外 heading 不参与）。
fn design_with_section(outside: &str, inside: &str) -> String {
    format!("## 验收范围\n\n{outside}\n\n## 单元测试\n\n{inside}\n\n## 不可测试项\n\n## 测试文件 -> 测试文件\n")
}

#[test]
fn 范围解析_仅取单元测试章节映射左侧() {
    let text = design_with_section(
        "### outside/head.ts -> outside/head.test.ts",
        "### src/a.ts -> src/a.test.ts\n\
         ### `src/b.ts` → `src/b.test.ts`\n\
         ### src/a.ts -> src/duplicate.test.ts\n\
         ### 没有箭头\n\
         #### 待测功能",
    );
    assert_eq!(
        parse_coverage_scope(&text),
        vec!["src/a.ts".to_owned(), "src/b.ts".to_owned()],
        "只取单元测试章节 heading 左侧，双箭头/反引号/重复项归一"
    );
}

#[test]
fn 范围解析_反斜杠与前导点归一() {
    let text = design_with_section("", "### .\\src\\nested\\a.ts -> .\\src\\nested\\a.test.ts");
    assert_eq!(
        parse_coverage_scope(&text),
        vec!["src/nested/a.ts".to_owned()]
    );
}

#[test]
fn 范围解析_绝对路径与父段丢弃() {
    let text = design_with_section(
        "",
        "### /abs/a.ts -> /abs/a.test.ts\n\
         ### ../outside/b.ts -> ../outside/b.test.ts\n\
         ### C:\\abs\\c.ts -> C:\\abs\\c.test.ts\n\
         ### src/ok.ts -> src/ok.test.ts",
    );
    assert_eq!(
        parse_coverage_scope(&text),
        vec!["src/ok.ts".to_owned()],
        "范围必须是项目内相对路径（绝对路径 / `..` 段不参与判定）"
    );
}

#[test]
fn 范围读取_缺失产物为空集() {
    let temp = tempfile::tempdir().expect("临时目录");
    let missing = test_design_path(temp.path(), "demo");
    assert!(read_coverage_scope(&missing).is_empty(), "缺失 → 空集回落");

    let path = test_design_path(temp.path(), "demo");
    fs::create_dir_all(path.parent().expect("change 目录")).expect("创建 change 目录");
    fs::write(
        &path,
        "## 单元测试\n\n### app/src/a.ts -> app/src/a.test.ts\n",
    )
    .expect("写 test-design");
    assert_eq!(read_coverage_scope(&path), vec!["app/src/a.ts".to_owned()]);
}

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
fn 范围收窄_按声明文件重算三维实测() {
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
            &absolute(root, "app/src/ignored.ts"),
            (0, 10),
            Some((0, 4)),
            Some((0, 2)),
        ),
    ];
    let plan = plan("app", CoverageFormat::Istanbul);

    let measured = scoped_measured(root, &plan, &files, &["app/src/a.ts".to_owned()])
        .expect("范围内命中 → 收窄实测");
    assert_eq!(
        measured,
        CoverageMeasured {
            lines: Some(80.0),
            branches: Some(75.0),
            functions: Some(100.0),
        }
    );
}

#[test]
fn 范围收窄_目录前缀命中() {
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
    ];
    let plan = plan("app", CoverageFormat::Istanbul);

    let measured =
        scoped_measured(root, &plan, &files, &["app/src".to_owned()]).expect("目录范围命中");
    assert_eq!(
        measured,
        CoverageMeasured {
            lines: Some(50.0),
            branches: Some(37.5),
            functions: Some(50.0),
        }
    );
}

#[test]
fn 范围收窄_无命中回落全域() {
    let root = Path::new("scope-test-root");
    let files = vec![entry(
        &absolute(root, "app/src/a.ts"),
        (8, 10),
        Some((3, 4)),
        Some((2, 2)),
    )];
    let plan = plan("app", CoverageFormat::Istanbul);

    assert_eq!(
        scoped_measured(root, &plan, &files, &["app/src/other.ts".to_owned()]),
        None,
        "范围无命中 → 调用方保留框架全域实测"
    );
    assert_eq!(
        scoped_measured(root, &plan, &files, &["another-suite/src/a.ts".to_owned()]),
        None,
        "范围不落本 suite root → 不参与本 suite 判定"
    );
    assert_eq!(
        scoped_measured(root, &plan, &files, &[]),
        None,
        "空范围 → 全域口径"
    );
}

#[test]
fn 范围收窄_非istanbul工件不生效() {
    let root = Path::new("scope-test-root");
    let files = vec![entry(&absolute(root, "app/src/a.ts"), (8, 10), None, None)];
    let plan = plan("app", CoverageFormat::LlvmCov);
    assert_eq!(
        scoped_measured(root, &plan, &files, &["app/src/a.ts".to_owned()]),
        None,
        "llvm-cov 逐文件工件不携三维计数 → 保留全域口径"
    );
}

#[test]
fn 范围收窄_相对路径条目同样命中() {
    let root = Path::new("scope-test-root");
    let files = vec![entry("app/src/a.ts", (8, 10), Some((3, 4)), Some((2, 2)))];
    let plan = plan("app", CoverageFormat::Istanbul);
    let measured =
        scoped_measured(root, &plan, &files, &["app/src/a.ts".to_owned()]).expect("相对条目命中");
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

    apply(root, &plan, &mut sub, &["app/src/a.ts".to_owned()]);
    let coverage = sub.coverage.expect("覆盖块在位");
    assert_eq!(
        coverage.measured,
        CoverageMeasured {
            lines: Some(80.0),
            branches: Some(75.0),
            functions: Some(100.0),
        },
        "判定改读声明范围的实测值"
    );
    assert!(!coverage.pass, "lines 80 < 85 → 未达阈重算");
}

#[test]
fn 范围应用_无覆盖块或无命中零改动() {
    let root = Path::new("scope-test-root");
    let plan = plan("app", CoverageFormat::Istanbul);
    let files = vec![entry(
        &absolute(root, "app/src/a.ts"),
        (8, 10),
        Some((3, 4)),
        Some((2, 2)),
    )];

    let mut missing_block = sub_report(files.clone(), None);
    apply(
        root,
        &plan,
        &mut missing_block,
        &["app/src/a.ts".to_owned()],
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
    let mut unmatched = sub_report(files, Some(original.clone()));
    apply(
        root,
        &plan,
        &mut unmatched,
        &["app/src/not-found.ts".to_owned()],
    );
    assert_eq!(
        unmatched.coverage,
        Some(original),
        "范围无命中 → 实测/判定逐字保留"
    );
}
