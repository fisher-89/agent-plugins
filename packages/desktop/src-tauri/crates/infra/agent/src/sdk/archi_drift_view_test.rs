//! `archi_drift_view`（引擎侧判据投影单点）的单元测试：`check_problems` 的键集齐备、
//! 分档两槽、范围圈定、预算常量与 `artifacts` 同源。
//!
//! 零 mock：`Report` 由真实 `archi::drift::check(…)` 在真实 tempdir 盘面上产出
//! ——直构 30+ 字段的替身会掩盖真实计数形态（本模块只裁剪，报告形态即被测事实）。

use std::path::Path;

use archi::drift::report::{
    severity, ApiFindingSeverity, ArchiApiFinding, ArchiApiFindingKind, ArchiDriftEntry,
    ArchiDriftKind, ArchiDriftOccurrence, ArchiDriftSuppressedEntry, ArchiSuppressVia,
};
use archi::drift::{check, CheckInput, Report};
use foundation::cancel::CancelFlag;
use serde_json::Value;

use crate::sdk::archi_drift_view::{check_problems, CheckScope, CHECK_BUDGET_BYTES};

// ---------------------------------------------------------------------------
// 装置：真实 tempdir 盘面 + 真实全量判定
// ---------------------------------------------------------------------------

/// 落一个 repo 相对文件（自动建父目录）。
fn write_file(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("创建父目录失败");
    }
    std::fs::write(path, content).expect("写文件失败");
}

/// 落模型声明（`<archi_graph_model_dir>/01-test.toml`）。
fn write_model(root: &Path, content: &str) {
    let dir = foundation::layout::archi_graph_model_dir(root);
    std::fs::create_dir_all(&dir).expect("创建模型声明目录失败");
    std::fs::write(dir.join("01-test.toml"), content).expect("写模型文件失败");
}

/// 全量判定（唯一入口，两消费面同源）。
fn report_of(root: &Path) -> Report {
    check(CheckInput {
        root,
        change: None,
        cancel: CancelFlag::never(),
    })
    .expect("健康盘面应判定成功")
}

/// 三类生成物差异（与 IPC `archi_api_check` 同源）。
fn artifacts_of(root: &Path) -> archi::ArchiApiCheck {
    archi::api::artifact_check(root).expect("生成物比对应成功")
}

/// 对象键集（`json!` 的插入序）。
fn keys(value: &Value) -> Vec<String> {
    value
        .as_object()
        .expect("投影恒为 JSON 对象")
        .keys()
        .cloned()
        .collect()
}

/// 契约判据夹具：`tier` 显式给定（进程内派生态，MUST NOT 落线），与 `kind` 的判据
/// 档位可以刻意相反——反证「按 `kind` 重算」的前提。
fn api_finding(kind: ArchiApiFindingKind, tier: ApiFindingSeverity) -> ArchiApiFinding {
    ArchiApiFinding {
        kind,
        category: kind.as_str().to_owned(),
        element: Some("App.Auth".to_owned()),
        target: None,
        message: format!("夹具条目 {}", kind.as_str()),
        occurrences: Vec::new(),
        tier,
    }
}

/// 健康盘面：一元素认领 `src/auth/`，另有一处无主源文件（常态 unmatched）。
fn healthy_root(tag: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix(&format!("sdk-archi-drift-view-{tag}-"))
        .tempdir()
        .expect("创建合成目录失败");
    write_model(
        dir.path(),
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "api = \"none\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "summary = \"认证模块\"\n",
        ),
    );
    write_file(dir.path(), "src/auth/lib.rs", "pub fn login() {}\n");
    write_file(dir.path(), "src/loose/orphan.ts", "export const x = 1;\n");
    dir
}

// ---------------------------------------------------------------------------
// 键集与分档两槽
// ---------------------------------------------------------------------------

/// 正向：键集恰十一个、`error` / `warn` 分槽两两在场，且零计数键（`counts` / `model` /
/// `modelHash` / `durationMs` 全部退役）；`truncated` 在预算内恒 `false`。
#[test]
fn 键集齐备且零计数键() {
    let temp = healthy_root("keys");
    let report = report_of(temp.path());
    let artifacts = artifacts_of(temp.path());
    let payload = check_problems(&report, &artifacts, None);
    assert_eq!(
        keys(&payload),
        vec![
            "status",
            "passed",
            "errors",
            "apiErrors",
            "warnings",
            "apiWarnings",
            "modelWarnings",
            "structuralErrors",
            "suppressed",
            "truncated",
            "artifacts",
        ],
        "键集恰十一个（结论 + 六条目槽 + suppressed + truncated + artifacts）"
    );
    for retired in [
        "counts",
        "model",
        "modelHash",
        "durationMs",
        "byGate",
        "unmatchedFiles",
    ] {
        assert!(
            !payload.as_object().expect("对象").contains_key(retired),
            "退役键零残留：{retired}"
        );
    }
    assert_eq!(payload["truncated"], false, "预算内 `truncated` 为 false");
    assert_eq!(
        keys(&payload["artifacts"]),
        vec!["mismatched", "orphaned", "missing"],
        "生成物三类差异三列恒在场"
    );
}

/// 正向：`passed` / `status` 取报告事实（模型警告是资产债、不进 `errors`）。
#[test]
fn 结论取报告事实() {
    let temp = healthy_root("status");
    let report = report_of(temp.path());
    let artifacts = artifacts_of(temp.path());
    let payload = check_problems(&report, &artifacts, None);
    assert_eq!(payload["status"], report.status.as_str(), "status 逐字透传");
    assert_eq!(
        payload["passed"],
        report.passed(),
        "passed 不另算一份门禁布尔"
    );
    assert!(payload["errors"].is_array(), "errors 恒为数组");
    assert!(payload["apiErrors"].is_array(), "apiErrors 恒为数组");
}

/// 边界：契约判据按内存态 `tier` 分槽（MUST NOT 按 `kind` 重算）——`apiMissing` 造
/// `warn` 档、`docMissing` 造 `error` 档即反证。
#[test]
fn 契约判据按tier分槽() {
    let mut report = report_of(healthy_root("tier").path());
    report.api_findings.clear();
    report.api_findings.push(api_finding(
        ArchiApiFindingKind::ApiMissing,
        ApiFindingSeverity::Warn,
    ));
    report.api_findings.push(api_finding(
        ArchiApiFindingKind::DocMissing,
        ApiFindingSeverity::Error,
    ));
    let artifacts = artifacts_of(healthy_root("tier-artifacts").path());
    let payload = check_problems(&report, &artifacts, None);
    let api_errors = payload["apiErrors"].as_array().expect("数组");
    let api_warnings = payload["apiWarnings"].as_array().expect("数组");
    assert_eq!(api_errors.len(), 1, "error 档一条");
    assert_eq!(
        api_errors[0]["kind"], "docMissing",
        "tier 决定槽位，不是 kind"
    );
    assert_eq!(api_warnings.len(), 1, "warn 档一条");
    assert_eq!(
        api_warnings[0]["kind"], "apiMissing",
        "tier = warn 的 apiMissing 落 warn 槽（kind 自带档位被忽略）"
    );
    // 判据面自证：这两条 kind 的「按 kind 算」档位与夹具相反
    assert_eq!(
        severity(ArchiApiFindingKind::ApiMissing, true),
        ApiFindingSeverity::Error,
        "apiMissing 元素有代码时按 kind 算为 error（夹具刻意相反）"
    );
}

// ---------------------------------------------------------------------------
// 范围圈定
// ---------------------------------------------------------------------------

/// 正向：传 `elements` 只保留命中条目，而 `passed` / `status` 仍按全量（判定恒全仓）。
#[test]
fn 范围圈定不改变判定() {
    let temp = healthy_root("scope");
    let report = report_of(temp.path());
    let artifacts = artifacts_of(temp.path());
    let full = check_problems(&report, &artifacts, None);
    let scoped = check_problems(
        &report,
        &artifacts,
        Some(&CheckScope {
            elements: vec!["App.Auth".to_owned()],
            files: Vec::new(),
        }),
    );
    assert_eq!(scoped["passed"], full["passed"], "passed 恒按全量");
    assert_eq!(scoped["status"], full["status"], "status 恒按全量");
    assert!(
        scoped["warnings"].as_array().expect("数组").len()
            <= full["warnings"].as_array().expect("数组").len(),
        "范围只减不增"
    );
}

/// 正向：`files` 清单按命中点前缀圈定（无命中 ⇒ 条目被滤空，结论不变）。
#[test]
fn 文件范围圈定() {
    let temp = healthy_root("scope-files");
    let report = report_of(temp.path());
    let artifacts = artifacts_of(temp.path());
    let payload = check_problems(
        &report,
        &artifacts,
        Some(&CheckScope {
            elements: Vec::new(),
            files: vec!["src/auth/".to_owned()],
        }),
    );
    for bucket in ["errors", "apiErrors", "warnings", "apiWarnings"] {
        assert!(payload[bucket].is_array(), "{bucket} 恒为数组");
    }
    assert_eq!(payload["passed"], report.passed(), "结论不随范围变");
}

// ---------------------------------------------------------------------------
// 预算常量与 artifacts 同源
// ---------------------------------------------------------------------------

/// 边界：预算常量单点 = 24 KiB（`error` 档从不参与裁剪）。
#[test]
fn 预算常量单点() {
    assert_eq!(CHECK_BUDGET_BYTES, 24 * 1024, "warn 档预算 24 KB");
}

/// 正向：`artifacts` 三列与既有比对实现逐条相等（无第二份比对）。
#[test]
fn artifacts与既有比对同源() {
    let temp = healthy_root("artifacts");
    let report = report_of(temp.path());
    let first = artifacts_of(temp.path());
    let second = artifacts_of(temp.path());
    let payload = check_problems(&report, &first, None);
    assert_eq!(
        payload["artifacts"]["mismatched"],
        serde_json::json!(second.mismatched),
        "mismatched 三列与既有比对逐条相等"
    );
    assert_eq!(
        payload["artifacts"]["orphaned"],
        serde_json::json!(second.orphaned),
        "orphaned 与既有比对逐条相等"
    );
    assert_eq!(
        payload["artifacts"]["missing"],
        serde_json::json!(second.missing),
        "missing 与既有比对逐条相等"
    );
    assert!(
        !payload.as_object().expect("对象").contains_key("remedy"),
        "remedy 政策位已退役"
    );
}

// ---------------------------------------------------------------------------
// 逐条给原因 / 预算裁剪 / 空报告 / 范围圈定语义
// ---------------------------------------------------------------------------

/// 漂移条目夹具（`occurrences` 由用例给：位置是条目自带的事实）。
fn drift_entry(
    kind: ArchiDriftKind,
    from: Option<&str>,
    message: String,
    occurrences: Vec<ArchiDriftOccurrence>,
) -> ArchiDriftEntry {
    ArchiDriftEntry {
        kind,
        from: from.map(str::to_owned),
        to: None,
        gate: None,
        message,
        occurrences,
    }
}

/// 正向（AC-5 预算内口径）：五类条目槽位每项均带 `kind` + 主体 + `message`；漂移条目
/// 另带 `occurrences`（`file` + `line`）；`suppressed` 每条带
/// `from` / `to` / `via` / `reason` / `file` / `line`（不得退化为计数）。
#[test]
fn 逐条给原因且抑制面带六字段() {
    let temp = healthy_root("per-item");
    let mut report = report_of(temp.path());
    report.warnings.push(drift_entry(
        ArchiDriftKind::PathNotFound,
        Some("App.Auth"),
        "path 指向不存在的目录".to_owned(),
        vec![ArchiDriftOccurrence {
            file: "src/missing/".to_owned(),
            line: 0,
            specifier: None,
            type_only: false,
        }],
    ));
    report.suppressed.push(ArchiDriftSuppressedEntry {
        from: "App.Auth".to_owned(),
        to: "App".to_owned(),
        via: ArchiSuppressVia::Config,
        reason: "夹具豁免理由".to_owned(),
        file: None,
        line: None,
    });
    let artifacts = artifacts_of(temp.path());
    let payload = check_problems(&report, &artifacts, None);

    for bucket in ["warnings", "modelWarnings"] {
        for entry in payload[bucket].as_array().expect("数组") {
            let object = entry.as_object().expect("条目是对象");
            assert!(object.contains_key("kind"), "{bucket} 每条带 kind");
            assert!(object.contains_key("message"), "{bucket} 每条带 message");
            assert!(
                entry["message"]
                    .as_str()
                    .is_some_and(|text| !text.is_empty()),
                "{bucket} 条目的 message 非空"
            );
            assert!(
                object.contains_key("from") && object.contains_key("to"),
                "{bucket} 每条带主体字段"
            );
            assert!(
                entry.get("occurrences").is_some(),
                "{bucket} 漂移条目另带 occurrences"
            );
        }
    }
    let located = payload["warnings"]
        .as_array()
        .expect("数组")
        .iter()
        .find(|entry| entry["kind"] == "pathNotFound")
        .expect("pathNotFound 条目在案");
    assert_eq!(located["occurrences"][0]["file"], "src/missing/");
    assert_eq!(located["occurrences"][0]["line"], 0);

    let suppressed = payload["suppressed"].as_array().expect("数组");
    assert_eq!(suppressed.len(), 1, "抑制面逐条保留（MUST NOT 退化为计数）");
    let entry = suppressed[0].as_object().expect("对象");
    for key in ["from", "to", "via", "reason", "file", "line"] {
        assert!(entry.contains_key(key), "suppressed 每条带 {key}");
    }
    assert_eq!(suppressed[0]["via"], "config", "豁免来源是线格式词");
    assert_eq!(suppressed[0]["reason"], "夹具豁免理由", "理由逐字保留");
}

/// 边界（AC-7 · B 方案）：超 24 KB ⇒ `error` 档逐条全量、`warn` 档按 `kind` 聚合为
/// `{kind, count, message, hint}`（每条聚合项仍带 `message`）、`count` 为真实条数、
/// `truncated = true`；`passed` / `status` 不受裁剪影响。
#[test]
fn 预算超限warn档按kind聚合() {
    let temp = healthy_root("budget-aggregate");
    let mut report = report_of(temp.path());
    report.warnings.clear();
    let kinds = [ArchiDriftKind::NoPath, ArchiDriftKind::PathNotFound];
    for index in 0..100 {
        report.warnings.push(drift_entry(
            kinds[index % 2],
            Some("App.Auth"),
            format!("{} 第 {index} 条", "x".repeat(300)),
            Vec::new(),
        ));
    }
    report.errors = vec![drift_entry(
        ArchiDriftKind::UndeclaredDependency,
        Some("App.Auth"),
        "阻断条目（error 档恒全量）".to_owned(),
        Vec::new(),
    )];
    let artifacts = artifacts_of(temp.path());
    let payload = check_problems(&report, &artifacts, None);

    assert_eq!(payload["truncated"], true, "超预算即置 truncated");
    let warnings = payload["warnings"].as_array().expect("数组");
    assert_eq!(warnings.len(), 2, "warn 档按 kind 聚合为两条");
    let mut total = 0i64;
    for entry in warnings {
        let object = entry.as_object().expect("聚合项是对象");
        for key in ["kind", "count", "message", "hint"] {
            assert!(object.contains_key(key), "聚合项带 {key}");
        }
        let kind = entry["kind"].as_str().expect("kind 是词");
        assert!(
            entry["message"]
                .as_str()
                .is_some_and(|text| text.contains(kind)),
            "聚合项的 message 点明该类问题（不是空壳）"
        );
        assert!(
            entry["hint"]
                .as_str()
                .is_some_and(|text| text.contains("elements") && text.contains("files")),
            "hint 指向「用 elements / files 缩小范围」"
        );
        total += entry["count"].as_i64().expect("count 是整数");
    }
    assert_eq!(total, 100, "count 是该类的真实条数");
    assert_eq!(
        payload["errors"].as_array().expect("数组").len(),
        1,
        "error 档一条不丢"
    );
    assert_eq!(payload["passed"], report.passed(), "裁剪不影响判定");
    assert_eq!(payload["status"], report.status.as_str(), "裁剪不影响结论");
}

/// 边界：预算内 ⇒ 五槽位全量、`truncated = false`、零计数位（计数只出现在被裁剪的
/// warn 槽）；`CHECK_BUDGET_BYTES` 是唯一数字单点（源码自证 `24 * 1024` 恰一处）。
#[test]
fn 预算内零聚合与预算常量单点() {
    let temp = healthy_root("budget-inside");
    let report = report_of(temp.path());
    let artifacts = artifacts_of(temp.path());
    let payload = check_problems(&report, &artifacts, None);
    assert_eq!(payload["truncated"], false, "预算内不聚合");
    for entry in payload["warnings"].as_array().expect("数组") {
        assert!(
            entry
                .as_object()
                .is_some_and(|object| !object.contains_key("count")),
            "预算内条目零 count 键（计数只属被裁剪的 warn 槽）"
        );
    }
    let source = include_str!("archi_drift_view.rs");
    assert_eq!(
        source.matches("24 * 1024").count(),
        1,
        "`CHECK_BUDGET_BYTES` 是唯一数字单点"
    );
}

/// 边界：零 findings / 零 warnings 的报告 ⇒ 十一键恒在场且条目槽为空数组
/// （`truncated = false`）、`passed` / `status` 按全量取值。
#[test]
fn 空报告十一键恒在场() {
    let temp = healthy_root("empty-report");
    let mut report = report_of(temp.path());
    report.errors.clear();
    report.warnings.clear();
    report.suppressed.clear();
    report.api_findings.clear();
    report.model.warnings.clear();
    report.model.structural_errors.clear();
    let artifacts = artifacts_of(temp.path());
    let payload = check_problems(&report, &artifacts, None);

    for bucket in [
        "errors",
        "apiErrors",
        "warnings",
        "apiWarnings",
        "modelWarnings",
        "suppressed",
        "structuralErrors",
    ] {
        assert_eq!(
            payload[bucket],
            serde_json::json!([]),
            "{bucket} 空数组恒在场"
        );
    }
    assert_eq!(payload["truncated"], false, "空报告不聚合");
    assert_eq!(payload["passed"], true, "全空即 passed");
    assert_eq!(
        payload["status"],
        report.status.as_str(),
        "status 取报告事实"
    );
    assert_eq!(
        payload["artifacts"].as_object().expect("对象").len(),
        3,
        "artifacts 三列恒在场"
    );
}

/// 边界：`CheckScope` 两键并集语义与「空即不过滤」；严格等值 / 段前缀比较（大小写与
/// 短名都不命中）。
#[test]
fn 范围圈定并集语义与严格比较() {
    let temp = healthy_root("scope-union");
    let mut report = report_of(temp.path());
    report.warnings.clear();
    report.warnings.push(drift_entry(
        ArchiDriftKind::NoPath,
        Some("App.Auth"),
        "元素未声明 path".to_owned(),
        Vec::new(),
    ));
    report.warnings.push(drift_entry(
        ArchiDriftKind::PathNotFound,
        Some("App.Other"),
        "path 指向不存在的目录".to_owned(),
        vec![ArchiDriftOccurrence {
            file: "src/core/x.rs".to_owned(),
            line: 0,
            specifier: None,
            type_only: false,
        }],
    ));
    let artifacts = artifacts_of(temp.path());

    let full = check_problems(&report, &artifacts, None);
    // 「两键皆空 = 不过滤」的语义由调用点保证：生产路径只在至少一键非空时才构造
    // `Some(CheckScope)`（见 `check_payload`），故投影面不会被传空范围。
    let caller = include_str!("archi_tool.rs");
    assert!(
        caller.contains("(!elements.is_empty() || !files.is_empty()).then_some(CheckScope"),
        "`check_payload` 只在至少一键非空时圈定范围"
    );

    let union = check_problems(
        &report,
        &artifacts,
        Some(&CheckScope {
            elements: vec!["App.Auth".to_owned()],
            files: vec!["src/core".to_owned()],
        }),
    );
    assert_eq!(
        union["warnings"].as_array().expect("数组").len(),
        2,
        "元素命中与命中点命中并集保留"
    );

    let lowercase = check_problems(
        &report,
        &artifacts,
        Some(&CheckScope {
            elements: vec!["app.auth".to_owned()],
            files: Vec::new(),
        }),
    );
    assert!(
        lowercase["warnings"].as_array().expect("数组").is_empty(),
        "大小写变体不命中（严格等值 / 前缀比较）"
    );

    let short = check_problems(
        &report,
        &artifacts,
        Some(&CheckScope {
            elements: vec!["App.Aut".to_owned()],
            files: Vec::new(),
        }),
    );
    assert!(
        short["warnings"].as_array().expect("数组").is_empty(),
        "短名不命中（前缀比较带段分隔符）"
    );
    assert_eq!(union["passed"], full["passed"], "范围不改判定");
}
