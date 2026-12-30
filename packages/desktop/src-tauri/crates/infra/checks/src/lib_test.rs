//! `lib.rs` 的入口同级 sidecar：ChecksRuntime 公开面回归锚——三个零字段执行体类型
//! （`ProcessStaticCheck` / `ProcessTestExecution` / `ProcessMutation`）与 `report_view`
//! 八个出线视图类型的形状 / camelCase 序列化字段面（本变更零改动）。
//!
//! 零 mock：三类型为零字段结构体、八类型为纯数据视图，断言全为纯构造 + 序列化判据。
//!
//! 出线视图类型只 derive `Serialize`（入线面在 `checks::model`），故「缺失必填字段 /
//! 字段类型错的入线载荷返回 Err」的判据挂在模块协议文件 `lib.i.rs` 的 11 具名类型上
//! ——协议块逐字声明 `Serialize, Deserialize`，是本模块的契约真相；其接线属存量债
//! （`lib.rs` 未 `pub mod _api;`），测试内以 `#[path]` 单点引入，不碰产品代码。

use crate::report_view::{
    CaseCountsView, ChangeTestReport, FileCoverageView, FileTestReport, MutationCountsView,
    PlanCoverageView, PlanMutationView, PlanTestReport,
};
use crate::{ProcessMutation, ProcessStaticCheck, ProcessTestExecution};

/// 模块协议（`lib.i.rs`，手写真相）——入线反序列化异常判据的载体。
#[allow(dead_code)]
#[path = "lib.i.rs"]
mod protocol;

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

/// 编译期签名锚（AC-8）：`MutationRunner::run` 六参面与 `BoxToolFuture` 返回类型
/// 逐字不变（`root` / `name` / `files` / `patch` / `cancel` / `on_output_ref`）。
#[test]
fn MutationRunner_run签名与端口面锚定() {
    use foundation::cancel::CancelFlag;
    use orchestration::port::{BoxToolFuture, MutationRunner, OutputRefSink};

    fn anchor(
        runner: &dyn MutationRunner,
        root: &str,
        name: &str,
        files: &[String],
        patch: &str,
        cancel: CancelFlag,
        on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        runner.run(root, name, files, patch, cancel, on_output_ref)
    }

    let runner = ProcessMutation::new();
    assert_eq!(
        std::mem::size_of_val(&anchor),
        0,
        "签名锚零字节（仅编译期判据）"
    );
    let _: &dyn MutationRunner = &runner;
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

    // 边界：全 0（空 suite）与 u64::MAX——字段不丢、不 panic
    let zero = serde_json::to_value(CaseCountsView {
        total: 0,
        passed: 0,
        failed: 0,
        skipped: 0,
    })
    .expect("全 0 序列化");
    assert_eq!(
        zero,
        serde_json::json!({"total": 0, "passed": 0, "failed": 0, "skipped": 0}),
        "全 0 边界四字段齐全"
    );
    let max = serde_json::to_value(CaseCountsView {
        total: u64::MAX,
        passed: u64::MAX,
        failed: 0,
        skipped: u64::MAX,
    })
    .expect("u64::MAX 序列化");
    assert_eq!(
        max,
        serde_json::json!({
            "total": u64::MAX,
            "passed": u64::MAX,
            "failed": 0,
            "skipped": u64::MAX
        }),
        "u64::MAX 边界字段不丢"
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

    // 边界：`pass = false` + 三维全 None（null 出线）+ 阈值 0.0
    let absent = PlanCoverageView {
        pass: false,
        lines: None,
        branches: None,
        functions: None,
        threshold_lines: 0.0,
        threshold_branches: 0.0,
        threshold_functions: 0.0,
    };
    assert_eq!(
        serde_json::to_value(&absent).expect("全 None 序列化"),
        serde_json::json!({
            "pass": false,
            "lines": null,
            "branches": null,
            "functions": null,
            "thresholdLines": 0.0,
            "thresholdBranches": 0.0,
            "thresholdFunctions": 0.0
        }),
        "pass 两态可辨、None 出线为 null、阈值 0.0 边界"
    );

    // 边界：三维 `Some(0.0)` / `Some(100.0)` 两态齐全
    let extremes = PlanCoverageView {
        pass: true,
        lines: Some(0.0),
        branches: Some(100.0),
        functions: Some(0.0),
        threshold_lines: 0.0,
        threshold_branches: 100.0,
        threshold_functions: 0.0,
    };
    assert_eq!(
        serde_json::to_value(&extremes).expect("极值序列化"),
        serde_json::json!({
            "pass": true,
            "lines": 0.0,
            "branches": 100.0,
            "functions": 0.0,
            "thresholdLines": 0.0,
            "thresholdBranches": 100.0,
            "thresholdFunctions": 0.0
        }),
        "Some(0.0) / Some(100.0) 两态与 None 态三者可辨"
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

    // 边界：全 0（`Default`）与 u64::MAX
    assert_eq!(
        serde_json::to_value(MutationCountsView::default()).expect("全 0 序列化"),
        serde_json::json!({
            "killed": 0,
            "survived": 0,
            "timeout": 0,
            "noCoverage": 0,
            "compileError": 0,
            "runtimeError": 0,
            "ignored": 0,
            "total": 0
        }),
        "全 0 边界八字段齐全"
    );
    let max = MutationCountsView {
        killed: u64::MAX,
        survived: u64::MAX,
        timeout: u64::MAX,
        no_coverage: u64::MAX,
        compile_error: u64::MAX,
        runtime_error: u64::MAX,
        ignored: u64::MAX,
        total: u64::MAX,
    };
    assert_eq!(
        serde_json::to_value(max).expect("u64::MAX 序列化"),
        serde_json::json!({
            "killed": u64::MAX,
            "survived": u64::MAX,
            "timeout": u64::MAX,
            "noCoverage": u64::MAX,
            "compileError": u64::MAX,
            "runtimeError": u64::MAX,
            "ignored": u64::MAX,
            "total": u64::MAX
        }),
        "u64::MAX 边界字段不丢"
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

    // 边界：`pass = true`、score 100.0、threshold 0.0、内嵌 counts 全 0
    let full = PlanMutationView {
        pass: true,
        score: 100.0,
        threshold: 0.0,
        counts: MutationCountsView::default(),
    };
    assert_eq!(
        serde_json::to_value(&full).expect("满分为 100 序列化"),
        serde_json::json!({
            "pass": true,
            "score": 100.0,
            "threshold": 0.0,
            "counts": {
                "killed": 0,
                "survived": 0,
                "timeout": 0,
                "noCoverage": 0,
                "compileError": 0,
                "runtimeError": 0,
                "ignored": 0,
                "total": 0
            }
        }),
        "pass 两态 / score 0.0 与 100.0 / threshold 0.0 与 60.0 / counts 全 0"
    );
    let floor = PlanMutationView {
        pass: false,
        score: 0.0,
        threshold: 60.0,
        counts: MutationCountsView::default(),
    };
    assert_eq!(
        serde_json::to_value(&floor).expect("零分序列化"),
        serde_json::json!({
            "pass": false,
            "score": 0.0,
            "threshold": 60.0,
            "counts": {
                "killed": 0,
                "survived": 0,
                "timeout": 0,
                "noCoverage": 0,
                "compileError": 0,
                "runtimeError": 0,
                "ignored": 0,
                "total": 0
            }
        }),
        "score 0.0 与 threshold 60.0 边界"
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

    // 边界：九个 Option 全 None（全 null 出线）
    let absent = FileCoverageView {
        lines: None,
        branches: None,
        functions: None,
        total_lines: None,
        covered_lines: None,
        total_branches: None,
        covered_branches: None,
        total_functions: None,
        covered_functions: None,
    };
    assert_eq!(
        serde_json::to_value(&absent).expect("全 None 序列化"),
        serde_json::json!({
            "lines": null,
            "branches": null,
            "functions": null,
            "totalLines": null,
            "coveredLines": null,
            "totalBranches": null,
            "coveredBranches": null,
            "totalFunctions": null,
            "coveredFunctions": null
        }),
        "全 None 出线为 null（九字段不丢）"
    );

    // 边界：九个 Option 全 Some（含 0 / u64::MAX）
    let full = FileCoverageView {
        lines: Some(0.0),
        branches: Some(100.0),
        functions: Some(50.5),
        total_lines: Some(0),
        covered_lines: Some(u64::MAX),
        total_branches: Some(u64::MAX),
        covered_branches: Some(0),
        total_functions: Some(1),
        covered_functions: Some(1),
    };
    assert_eq!(
        serde_json::to_value(&full).expect("全 Some 序列化"),
        serde_json::json!({
            "lines": 0.0,
            "branches": 100.0,
            "functions": 50.5,
            "totalLines": 0,
            "coveredLines": u64::MAX,
            "totalBranches": u64::MAX,
            "coveredBranches": 0,
            "totalFunctions": 1,
            "coveredFunctions": 1
        }),
        "全 Some 两态与 None 态可辨"
    );
}

#[test]
fn FileTestReport_camelCase序列化字段面逐字不变() {
    let view = FileTestReport {
        file: "src/a.ts".to_owned(),
        coverage: None,
        mutation_score: Some(52.0),
        mutation_counts: None,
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
            "module": "Backend.Core.Workflow"
        }),
        "FileTestReport camelCase 字段面逐字不变"
    );

    // 边界：其余 Option 全 None（覆盖 / 突变得分 / 突变计数 / 模块归属皆缺席）
    let bare = FileTestReport {
        file: String::new(),
        coverage: None,
        mutation_score: None,
        mutation_counts: None,
        module: None,
    };
    assert_eq!(
        serde_json::to_value(&bare).expect("全 None 序列化"),
        serde_json::json!({
            "file": "",
            "coverage": null,
            "mutationScore": null,
            "mutationCounts": null,
            "module": null
        }),
        "五字段齐全、空串与 null 出线（changed 列已退役）"
    );
}

/// 边界（str 参数类型映射 · AC-3）：`file` 空串 / 超长（>1000 字符）/ 特殊字符
/// （`\n`、`\0`、emoji）→ 序列化原样出线、不 panic、不截断、字段不丢。
#[test]
fn FileTestReport_file字符串边界原样出线() {
    let cases: Vec<String> = vec![
        String::new(),
        "长".repeat(1500),
        "src/行\n换行\0空字节🎯.ts".to_owned(),
    ];
    for file in cases {
        let view = FileTestReport {
            file: file.clone(),
            coverage: None,
            mutation_score: None,
            mutation_counts: None,
            module: None,
        };
        let value = serde_json::to_value(&view).expect("FileTestReport 序列化");
        assert_eq!(
            value["file"],
            serde_json::json!(file),
            "file 原样出线（不截断）"
        );
        assert_eq!(
            value.as_object().expect("对象面").len(),
            5,
            "边界字符串不丢字段（恰五键）"
        );
    }
}

/// 边界（f64 参数类型映射 · AC-3）：`mutationScore` 取 `Some(0.0)` / `Some(-0.0)` /
/// `Some(100.0)` / `None` 与非有限值（`NaN` / `±Infinity`）→ 有限值逐位出线、
/// `None` 与非有限值出线 `null`、全程不 panic。
#[test]
fn FileTestReport_mutationScore数值边界() {
    let with_score = |score: Option<f64>| FileTestReport {
        file: "src/a.ts".to_owned(),
        coverage: None,
        mutation_score: score,
        mutation_counts: None,
        module: None,
    };

    for finite in [0.0_f64, 100.0_f64] {
        let value = serde_json::to_value(with_score(Some(finite))).expect("有限值序列化");
        assert_eq!(
            value["mutationScore"],
            serde_json::json!(finite),
            "有限值逐位出线: {finite}"
        );
    }

    let negative_zero = serde_json::to_value(with_score(Some(-0.0))).expect("-0.0 序列化");
    assert!(
        negative_zero["mutationScore"]
            .as_f64()
            .expect("数值面在位")
            .is_sign_negative(),
        "-0.0 符号位保留"
    );

    let absent = serde_json::to_value(with_score(None)).expect("None 序列化");
    assert_eq!(
        absent["mutationScore"],
        serde_json::json!(null),
        "None → null"
    );

    for non_finite in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let value = serde_json::to_value(with_score(Some(non_finite))).expect("非有限值不 panic");
        assert_eq!(
            value["mutationScore"],
            serde_json::json!(null),
            "非有限 f64 经 serde_json 出线为 null 不 panic: {non_finite}"
        );
    }
}

/// 夹具：单 suite 报告视图（`files` 与各 Option 由调用点覆盖）。
fn plan(id: &str) -> PlanTestReport {
    PlanTestReport {
        id: id.to_owned(),
        framework: "vitest".to_owned(),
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
    }
}

/// 夹具：单文件测试结果（`file` 之外全缺席）。
fn file_report(file: &str) -> FileTestReport {
    FileTestReport {
        file: file.to_owned(),
        coverage: None,
        mutation_score: None,
        mutation_counts: None,
        module: None,
    }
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

    // 边界：`files` 三态（空 / 单 / 多）与五个 Option 的 None 态
    assert_eq!(
        value["files"],
        serde_json::json!([]),
        "files 空态出线为空数组"
    );

    let mut single = plan("app");
    single.timestamp = None;
    single.files = vec![file_report("src/a.ts")];
    let single_value = serde_json::to_value(&single).expect("单文件序列化");
    assert_eq!(
        single_value["files"],
        serde_json::json!([{
            "file": "src/a.ts",
            "coverage": null,
            "mutationScore": null,
            "mutationCounts": null,
            "module": null
        }]),
        "files 单元素态"
    );
    assert_eq!(
        single_value["timestamp"],
        serde_json::json!(null),
        "timestamp None → null"
    );

    let mut multi = plan("app");
    multi.files = vec![file_report("src/a.ts"), file_report("src/b.tsx")];
    let multi_value = serde_json::to_value(&multi).expect("多文件序列化");
    assert_eq!(
        multi_value["files"].as_array().expect("files 数组").len(),
        2,
        "files 多元素态"
    );
    assert_eq!(
        multi_value["files"][1]["file"],
        serde_json::json!("src/b.tsx"),
        "files 序保留（行序 = 并集排序）"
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

    // 边界：`plans` 三态（空 / 单 / 多）+ 三个 Option 的 None 态
    let mut single = view.clone();
    single.generated_at = None;
    single.conclusion = None;
    single.duration_seconds = None;
    single.plans = vec![plan("app")];
    let single_value = serde_json::to_value(&single).expect("单 plan 序列化");
    assert_eq!(
        single_value["plans"].as_array().expect("plans 数组").len(),
        1,
        "plans 单元素态"
    );
    assert_eq!(single_value["generatedAt"], serde_json::json!(null));
    assert_eq!(single_value["conclusion"], serde_json::json!(null));
    assert_eq!(single_value["durationSeconds"], serde_json::json!(null));

    let mut multi = single.clone();
    multi.plans = vec![plan("app"), plan("src-tauri")];
    assert_eq!(
        serde_json::to_value(&multi).expect("多 plan 序列化")["plans"]
            .as_array()
            .expect("plans 数组")
            .len(),
        2,
        "plans 多元素态"
    );
}

// ---------------------------------------------------------------------------
// 协议面异常行（`lib.i.rs` 11 具名类型）：缺失必填字段 / 字段类型错 → Err
// ---------------------------------------------------------------------------

#[test]
fn CaseCountsView_反序列化缺失必填字段返回错误() {
    let payload = serde_json::json!({"passed": 1, "failed": 0, "skipped": 0});
    let snapshot = payload.clone();
    let result = serde_json::from_value::<protocol::CaseCountsView>(payload);
    assert!(
        result.is_err(),
        "缺 total 必填字段 → Err（不静默补 0、不 panic）: {result:?}"
    );
    assert_eq!(
        snapshot,
        serde_json::json!({"passed": 1, "failed": 0, "skipped": 0}),
        "输入 JSON 零副作用"
    );
}

#[test]
fn CaseCountsView_反序列化字段类型错返回错误() {
    let payload = serde_json::json!({"total": "x", "passed": 1, "failed": 0, "skipped": 0});
    let result = serde_json::from_value::<protocol::CaseCountsView>(payload);
    assert!(
        result.is_err(),
        "total 类型错（字符串）→ Err（不静默补 0、不 panic）: {result:?}"
    );
}

#[test]
fn PlanCoverageView_反序列化缺失必填字段返回错误() {
    let payload = serde_json::json!({
        "lines": 85.0,
        "branches": 75.0,
        "functions": 80.0,
        "thresholdLines": 70.0,
        "thresholdBranches": 60.0,
        "thresholdFunctions": 65.0
    });
    let result = serde_json::from_value::<protocol::PlanCoverageView>(payload);
    assert!(result.is_err(), "缺 pass 必填字段 → Err: {result:?}");
}

#[test]
fn MutationCountsView_反序列化缺失必填字段返回错误() {
    let payload = serde_json::json!({
        "killed": 1,
        "survived": 2,
        "timeout": 0,
        "noCoverage": 0,
        "compileError": 0,
        "runtimeError": 0,
        "ignored": 0
    });
    let result = serde_json::from_value::<protocol::MutationCountsView>(payload);
    assert!(result.is_err(), "缺 total 必填字段 → Err: {result:?}");
}

#[test]
fn PlanMutationView_反序列化缺失必填字段返回错误() {
    let payload = serde_json::json!({"pass": true, "score": 90.0, "threshold": 80.0});
    let result = serde_json::from_value::<protocol::PlanMutationView>(payload);
    assert!(result.is_err(), "缺 counts 必填字段 → Err: {result:?}");
}

#[test]
fn FileCoverageView_反序列化字段类型错返回错误() {
    let payload = serde_json::json!({
        "lines": "x",
        "branches": null,
        "functions": null,
        "totalLines": null,
        "coveredLines": null,
        "totalBranches": null,
        "coveredBranches": null,
        "totalFunctions": null,
        "coveredFunctions": null
    });
    let result = serde_json::from_value::<protocol::FileCoverageView>(payload);
    assert!(result.is_err(), "lines 类型错（字符串）→ Err: {result:?}");
}

#[test]
fn FileTestReport_反序列化缺失必填字段返回错误() {
    let payload = serde_json::json!({
        "coverage": null,
        "mutationScore": null,
        "mutationCounts": null,
        "module": null
    });
    let result = serde_json::from_value::<protocol::FileTestReport>(payload);
    assert!(result.is_err(), "缺 file 必填字段 → Err: {result:?}");
}

#[test]
fn PlanTestReport_单suite读取失败态出线面() {
    let view = PlanTestReport {
        id: "app_vitest".to_owned(),
        framework: "vitest".to_owned(),
        root: "app".to_owned(),
        timestamp: None,
        tests: CaseCountsView::default(),
        coverage: None,
        mutation: None,
        mutation_updated_at: None,
        files: Vec::new(),
        error: Some("子报告缺失或不可读".to_owned()),
    };
    let value = serde_json::to_value(&view).expect("读取失败态序列化");
    assert_eq!(
        value["error"],
        serde_json::json!("子报告缺失或不可读"),
        "error 出线为原因串"
    );
    assert_eq!(
        value["coverage"],
        serde_json::json!(null),
        "coverage 缺席 null"
    );
    assert_eq!(
        value["mutation"],
        serde_json::json!(null),
        "mutation 缺席 null"
    );
    assert_eq!(value["files"], serde_json::json!([]), "files 缺席空数组");
    assert_eq!(
        value["tests"],
        serde_json::json!({"total": 0, "passed": 0, "failed": 0, "skipped": 0}),
        "读取失败态计数归零占位"
    );
}

#[test]
fn PlanTestReport_反序列化缺失必填字段返回错误() {
    let payload = serde_json::json!({
        "id": "app",
        "framework": "vitest",
        "root": "app",
        "timestamp": null,
        "coverage": null,
        "mutation": null,
        "mutationUpdatedAt": null,
        "files": [],
        "error": null
    });
    let result = serde_json::from_value::<protocol::PlanTestReport>(payload);
    assert!(result.is_err(), "缺 tests 必填字段 → Err: {result:?}");
}

#[test]
fn ChangeTestReport_无报告空态出线面() {
    let view = ChangeTestReport {
        generated_at: None,
        conclusion: None,
        duration_seconds: None,
        tests: CaseCountsView::default(),
        plans: Vec::new(),
    };
    let value = serde_json::to_value(&view).expect("无报告空态序列化");
    assert_eq!(
        value,
        serde_json::json!({
            "generatedAt": null,
            "conclusion": null,
            "durationSeconds": null,
            "tests": {"total": 0, "passed": 0, "failed": 0, "skipped": 0},
            "plans": []
        }),
        "无报告空态全 null / 0 / []，不 panic、不误填默认结论"
    );
}

#[test]
fn ChangeTestReport_反序列化缺失必填字段返回错误() {
    let payload = serde_json::json!({
        "generatedAt": null,
        "conclusion": null,
        "durationSeconds": null,
        "plans": []
    });
    let result = serde_json::from_value::<protocol::ChangeTestReport>(payload);
    assert!(result.is_err(), "缺 tests 必填字段 → Err: {result:?}");
}

#[test]
fn FileTestReport_反序列化file类型错为数字返回错误() {
    let payload = serde_json::json!({
        "file": 123,
        "coverage": null,
        "mutationScore": null,
        "mutationCounts": null,
        "module": null
    });
    let result = serde_json::from_value::<protocol::FileTestReport>(payload);
    assert!(
        result.is_err(),
        "file 类型错（数字）→ Err（不静默补空串、不 panic）: {result:?}"
    );
}

#[test]
fn FileTestReport_反序列化file类型错为null返回错误() {
    let payload = serde_json::json!({
        "file": null,
        "coverage": null,
        "mutationScore": null,
        "mutationCounts": null,
        "module": null
    });
    let result = serde_json::from_value::<protocol::FileTestReport>(payload);
    assert!(
        result.is_err(),
        "file 类型错（null）→ Err（不静默补空串、不 panic）: {result:?}"
    );
}

/// 边界（AC-3）：协议 `lib.i.rs` 的 `FileTestReport` 块与 `report_view` 的 DTO 同源
/// ——协议块零 `changed`、`file` 注释为新口径、字段集恰五键；DTO 序列化键集与协议
/// 字段集（camelCase 化后）逐字一致。
#[test]
fn FileTestReport_协议与DTO字段面同源() {
    fn camel_case(name: &str) -> String {
        let mut out = String::new();
        let mut upper_next = false;
        for ch in name.chars() {
            if ch == '_' {
                upper_next = true;
                continue;
            }
            if upper_next {
                out.extend(ch.to_uppercase());
                upper_next = false;
            } else {
                out.push(ch);
            }
        }
        out
    }

    let source = include_str!("lib.i.rs");
    let start = source
        .find("pub struct FileTestReport {")
        .expect("协议 FileTestReport 块在位");
    let rest = &source[start..];
    let end = rest.find("\n}").expect("协议 FileTestReport 块收尾");
    let block = &rest[..end];

    assert_eq!(
        block.matches("changed").count(),
        0,
        "协议 FileTestReport 块零 changed: {block}"
    );
    assert!(
        block.contains("/// 执行根相对 POSIX 路径（归一不中时保留报告原样）。"),
        "协议 file 注释新口径逐字在位: {block}"
    );

    let protocol_fields: Vec<&str> = block
        .lines()
        .filter(|line| line.trim().starts_with("pub ") && line.contains(':'))
        .filter_map(|line| line.trim().strip_prefix("pub "))
        .filter_map(|line| line.split(':').next())
        .collect();
    assert_eq!(
        protocol_fields,
        vec![
            "file",
            "coverage",
            "mutation_score",
            "mutation_counts",
            "module"
        ],
        "协议字段集恰五键（changed 退役）"
    );

    let dto = FileTestReport {
        file: "src/a.ts".to_owned(),
        coverage: None,
        mutation_score: Some(52.0),
        mutation_counts: None,
        module: Some("Backend.Core.Workflow".to_owned()),
    };
    let value = serde_json::to_value(&dto).expect("FileTestReport 序列化");
    let object = value.as_object().expect("对象面");
    let mut actual: Vec<String> = object.keys().cloned().collect();
    actual.sort();
    let mut expected: Vec<String> = protocol_fields
        .iter()
        .map(|field| camel_case(field))
        .collect();
    expected.sort();
    assert_eq!(actual, expected, "DTO 序列化键集与协议字段集逐字一致");
    assert_eq!(object.len(), 5, "出线恰五键（changed 零命中）");
}
