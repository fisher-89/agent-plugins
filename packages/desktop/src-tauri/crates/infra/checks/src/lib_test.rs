//! `lib.rs` 的入口同级 sidecar：ChecksRuntime 公开面回归锚——三个零字段执行体类型
//! （`ProcessStaticCheck` / `ProcessTestExecution` / `ProcessMutation`）与 `report_view`
//! 八个出线视图类型的形状 / camelCase 序列化字段面（本变更零改动）。
//!
//! 零 mock：三类型为零字段结构体、八类型为纯数据视图，断言全为纯构造 + 序列化判据。

use crate::report_view::{
    CaseCountsView, ChangeTestReport, FileCoverageView, FileTestReport, MutationCountsView,
    PlanCoverageView, PlanMutationView, PlanTestReport,
};
use crate::{ProcessMutation, ProcessStaticCheck, ProcessTestExecution};

#[test]
fn 执行体三类型零字段无状态() {
    assert_eq!(
        std::mem::size_of::<ProcessStaticCheck>(),
        0,
        "ProcessStaticCheck 零字段"
    );
    assert_eq!(
        std::mem::size_of::<ProcessTestExecution>(),
        0,
        "ProcessTestExecution 零字段"
    );
    assert_eq!(
        std::mem::size_of::<ProcessMutation>(),
        0,
        "ProcessMutation 零字段"
    );

    // 构造面无状态：`new()` / `Default` 两条构造入口均可直接产出实例
    let _static_check = ProcessStaticCheck::new();
    let _static_check_default = ProcessStaticCheck;
    let _test_execution = ProcessTestExecution::new();
    let _test_execution_default = ProcessTestExecution;
    let _mutation = ProcessMutation::new();
    let _mutation_default = ProcessMutation;
}

#[test]
fn CaseCountsView_camelCase序列化字段面逐字不变() {
    let view = CaseCountsView {
        total: 10,
        passed: 8,
        failed: 1,
        skipped: 1,
    };
    let value = serde_json::to_value(view).expect("CaseCountsView 序列化");
    assert_eq!(
        value,
        serde_json::json!({"total": 10, "passed": 8, "failed": 1, "skipped": 1}),
        "CaseCountsView camelCase 字段面逐字不变"
    );
}

#[test]
fn PlanCoverageView_camelCase序列化字段面逐字不变() {
    let view = PlanCoverageView {
        pass: true,
        lines: Some(85.0),
        branches: Some(75.0),
        functions: Some(80.0),
        threshold_lines: 70.0,
        threshold_branches: 60.0,
        threshold_functions: 65.0,
    };
    let value = serde_json::to_value(&view).expect("PlanCoverageView 序列化");
    assert_eq!(
        value,
        serde_json::json!({
            "pass": true,
            "lines": 85.0,
            "branches": 75.0,
            "functions": 80.0,
            "thresholdLines": 70.0,
            "thresholdBranches": 60.0,
            "thresholdFunctions": 65.0
        }),
        "PlanCoverageView camelCase 字段面逐字不变"
    );
}

#[test]
fn MutationCountsView_camelCase序列化字段面逐字不变() {
    let view = MutationCountsView {
        killed: 1,
        survived: 2,
        timeout: 3,
        no_coverage: 4,
        compile_error: 5,
        runtime_error: 6,
        ignored: 7,
        total: 28,
    };
    let value = serde_json::to_value(view).expect("MutationCountsView 序列化");
    assert_eq!(
        value,
        serde_json::json!({
            "killed": 1,
            "survived": 2,
            "timeout": 3,
            "noCoverage": 4,
            "compileError": 5,
            "runtimeError": 6,
            "ignored": 7,
            "total": 28
        }),
        "MutationCountsView camelCase 字段面逐字不变"
    );
}

#[test]
fn PlanMutationView_camelCase序列化字段面逐字不变() {
    let view = PlanMutationView {
        pass: false,
        score: 52.0,
        threshold: 60.0,
        counts: MutationCountsView {
            killed: 1,
            survived: 2,
            timeout: 0,
            no_coverage: 0,
            compile_error: 0,
            runtime_error: 0,
            ignored: 1,
            total: 4,
        },
    };
    let value = serde_json::to_value(&view).expect("PlanMutationView 序列化");
    assert_eq!(
        value,
        serde_json::json!({
            "pass": false,
            "score": 52.0,
            "threshold": 60.0,
            "counts": {
                "killed": 1,
                "survived": 2,
                "timeout": 0,
                "noCoverage": 0,
                "compileError": 0,
                "runtimeError": 0,
                "ignored": 1,
                "total": 4
            }
        }),
        "PlanMutationView camelCase 字段面逐字不变"
    );
}

#[test]
fn FileCoverageView_camelCase序列化字段面逐字不变() {
    let view = FileCoverageView {
        lines: Some(90.0),
        branches: None,
        functions: Some(80.0),
        total_lines: Some(20),
        covered_lines: Some(18),
        total_branches: None,
        covered_branches: None,
        total_functions: Some(10),
        covered_functions: Some(8),
    };
    let value = serde_json::to_value(&view).expect("FileCoverageView 序列化");
    assert_eq!(
        value,
        serde_json::json!({
            "lines": 90.0,
            "branches": null,
            "functions": 80.0,
            "totalLines": 20,
            "coveredLines": 18,
            "totalBranches": null,
            "coveredBranches": null,
            "totalFunctions": 10,
            "coveredFunctions": 8
        }),
        "FileCoverageView camelCase 字段面逐字不变"
    );
}

#[test]
fn FileTestReport_camelCase序列化字段面逐字不变() {
    let view = FileTestReport {
        file: "src/a.ts".to_owned(),
        coverage: None,
        mutation_score: Some(52.0),
        mutation_counts: None,
        changed: Some(true),
        module: Some("Backend.Core.Workflow".to_owned()),
    };
    let value = serde_json::to_value(&view).expect("FileTestReport 序列化");
    assert_eq!(
        value,
        serde_json::json!({
            "file": "src/a.ts",
            "coverage": null,
            "mutationScore": 52.0,
            "mutationCounts": null,
            "changed": true,
            "module": "Backend.Core.Workflow"
        }),
        "FileTestReport camelCase 字段面逐字不变"
    );
}

#[test]
fn PlanTestReport_camelCase序列化字段面逐字不变() {
    let view = PlanTestReport {
        id: "app".to_owned(),
        framework: "vite-plus".to_owned(),
        root: "app".to_owned(),
        timestamp: Some("2026-12-11T07:49:32Z".to_owned()),
        tests: CaseCountsView {
            total: 1,
            passed: 1,
            failed: 0,
            skipped: 0,
        },
        coverage: None,
        mutation: None,
        mutation_updated_at: None,
        files: Vec::new(),
        error: None,
    };
    let value = serde_json::to_value(&view).expect("PlanTestReport 序列化");
    assert_eq!(
        value,
        serde_json::json!({
            "id": "app",
            "framework": "vite-plus",
            "root": "app",
            "timestamp": "2026-12-11T07:49:32Z",
            "tests": {"total": 1, "passed": 1, "failed": 0, "skipped": 0},
            "coverage": null,
            "mutation": null,
            "mutationUpdatedAt": null,
            "files": [],
            "error": null
        }),
        "PlanTestReport camelCase 字段面逐字不变"
    );
}

#[test]
fn ChangeTestReport_camelCase序列化字段面逐字不变() {
    let view = ChangeTestReport {
        generated_at: Some("2026-12-11T07:49:32Z".to_owned()),
        conclusion: Some("pass".to_owned()),
        duration_seconds: Some(1.5),
        tests: CaseCountsView {
            total: 1,
            passed: 1,
            failed: 0,
            skipped: 0,
        },
        plans: Vec::new(),
    };
    let value = serde_json::to_value(&view).expect("ChangeTestReport 序列化");
    assert_eq!(
        value,
        serde_json::json!({
            "generatedAt": "2026-12-11T07:49:32Z",
            "conclusion": "pass",
            "durationSeconds": 1.5,
            "tests": {"total": 1, "passed": 1, "failed": 0, "skipped": 0},
            "plans": []
        }),
        "ChangeTestReport camelCase 字段面逐字不变"
    );
}
