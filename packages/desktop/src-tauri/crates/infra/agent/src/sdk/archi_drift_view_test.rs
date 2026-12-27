//! `archi_drift_view`（引擎侧判据投影单点）的单元测试：`check_problems` 的键集齐备、
//! 分档两槽、范围圈定、预算常量与 `artifacts` 同源。
//!
//! 零 mock：`Report` 由真实 `archi::drift::check(…)` 在真实 tempdir 盘面上产出
//! ——直构 30+ 字段的替身会掩盖真实计数形态（本模块只裁剪，报告形态即被测事实）。

use std::path::Path;

use archi::drift::report::{
    severity, ApiFindingSeverity, ArchiApiFinding, ArchiApiFindingKind, ArchiDriftEntry,
    ArchiDriftKind, ArchiDriftOccurrence, ArchiDriftSuppressedEntry,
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

/// 落模型声明：把夹具源**按元素拆分**为每元素一份
/// `<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`（关系归其 `from` 元素的文件）——
/// 「文件即身份」形态；调用点的源文本形态零改。
fn write_model(root: &Path, content: &str) {
    for (fqn, body) in split_model_source(content) {
        let segments: Vec<&str> = fqn.split('.').collect();
        let leaf = segments.last().copied().unwrap_or(fqn.as_str());
        let mut path = foundation::layout::archi_models_dir(root);
        for segment in &segments[..segments.len().saturating_sub(1)] {
            path = path.join(segment);
        }
        std::fs::create_dir_all(&path).expect("创建模型分段目录失败");
        std::fs::write(path.join(format!("{leaf}.toml")), body).expect("写模型文件失败");
    }
}

/// 把一份（可能多元素、含 `[[relation]]`）的模型源拆成 `(FQN, 该元素文件全文)` 清单。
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
    archi::artifact_check(root).expect("生成物比对应成功")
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
        vec!["unformatted", "orphaned"],
        "协议面两列恒在场（unformatted / orphaned；旧三列 mismatched/missing 已随生成器退役）"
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
        ArchiApiFindingKind::ApiUnfulfilled,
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
        api_warnings[0]["kind"], "apiUnfulfilled",
        "tier = warn 的 apiUnfulfilled 落 warn 槽（kind 自带档位被忽略）"
    );
    // 判据面自证：这两条 kind 的「按 kind 算」档位与夹具相反
    assert_eq!(
        severity(ArchiApiFindingKind::ApiUnfulfilled, true),
        ApiFindingSeverity::Error,
        "apiUnfulfilled 元素有代码时按 kind 算为 error（夹具刻意相反）"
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
        payload["artifacts"]["unformatted"],
        serde_json::json!(second.unformatted),
        "unformatted 与既有比对逐条相等"
    );
    assert_eq!(
        payload["artifacts"]["orphaned"],
        serde_json::json!(second.orphaned),
        "orphaned 与既有比对逐条相等"
    );
    assert!(
        payload["artifacts"].get("mismatched").is_none()
            && payload["artifacts"].get("missing").is_none(),
        "旧三列键零残留"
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
        message,
        occurrences,
    }
}

/// 正向（AC-5 预算内口径）：五类条目槽位每项均带 `kind` + 主体 + `message`；漂移条目
/// 另带 `occurrences`（`file` + `line`）；`suppressed` 每条带
/// `kind` / `element` / `from` / `to` / `reason`（不得退化为计数）。
#[test]
fn 逐条给原因且抑制面带五字段() {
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
        kind: "undeclaredDependency".to_owned(),
        element: None,
        from: Some("App.Auth".to_owned()),
        to: Some("App".to_owned()),
        reason: "夹具豁免理由".to_owned(),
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
    for key in ["kind", "element", "from", "to", "reason"] {
        assert!(entry.contains_key(key), "suppressed 每条带 {key}");
    }
    for key in ["via", "file", "line"] {
        assert!(!entry.contains_key(key), "suppressed 零旧字段 {key}");
    }
    assert_eq!(
        suppressed[0]["kind"], "undeclaredDependency",
        "被抑制的检查项是线格式词"
    );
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
        2,
        "artifacts 两列恒在场"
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

// ---------------------------------------------------------------------------
// 本变更（AC-6 / C9）：`suppressed` 范围过滤改三锚点（`from` / `to` / `element`）
// ---------------------------------------------------------------------------

/// 正向（AC-6 · 单元素锚点）：`suppressed` 只含单元素条目（`element = "App.Ghost"`、
/// `from` / `to` 为 null）；`scope.elements` 命中即保留、不命中即剔除、`scope = None`
/// 全量保留；范围过滤不改 `passed` / `status`（恒按全量判定）。
#[test]
fn 抑制面范围过滤单元素锚点() {
    let temp = healthy_root("suppressed-scope-element");
    let mut report = report_of(temp.path());
    report.suppressed.push(ArchiDriftSuppressedEntry {
        kind: "apiWithoutPath".to_owned(),
        element: Some("App.Ghost".to_owned()),
        from: None,
        to: None,
        reason: "存量".to_owned(),
    });
    let artifacts = artifacts_of(temp.path());

    let full = check_problems(&report, &artifacts, None);
    assert_eq!(
        full["suppressed"].as_array().expect("数组").len(),
        1,
        "scope = None ⇒ 全量保留"
    );

    let hit = check_problems(
        &report,
        &artifacts,
        Some(&CheckScope {
            elements: vec!["App.Ghost".to_owned()],
            files: Vec::new(),
        }),
    );
    assert_eq!(
        hit["suppressed"].as_array().expect("数组").len(),
        1,
        "elements 命中单元素锚点 ⇒ 保留"
    );
    assert_eq!(
        hit["suppressed"][0]["element"], "App.Ghost",
        "单元素锚点逐字"
    );
    assert_eq!(hit["passed"], full["passed"], "过滤不改 passed（恒按全量）");
    assert_eq!(hit["status"], full["status"], "过滤不改 status（恒按全量）");

    let miss = check_problems(
        &report,
        &artifacts,
        Some(&CheckScope {
            elements: vec!["Other.X".to_owned()],
            files: Vec::new(),
        }),
    );
    assert!(
        miss["suppressed"].as_array().expect("数组").is_empty(),
        "elements 不命中 ⇒ 剔除"
    );
    assert_eq!(miss["passed"], full["passed"], "剔除条目也不改 passed");
}

/// 正向（AC-6 · 成对锚点）：成对条目（`from` / `to` 有值、`element` 为 null）——
/// `elements` 命中 `from` 或 `to`、含父前缀式匹配即保留；`files` 单独命中**不**保留
/// suppressed（files 入参传空数组，`file` 字段已删）；三锚点皆 `Option`，null 不 panic。
#[test]
fn 抑制面范围过滤成对锚点() {
    let temp = healthy_root("suppressed-scope-pair");
    let mut report = report_of(temp.path());
    report.suppressed.push(ArchiDriftSuppressedEntry {
        kind: "undeclaredDependency".to_owned(),
        element: None,
        from: Some("App.Auth".to_owned()),
        to: Some("App.Billing".to_owned()),
        reason: "迁移期".to_owned(),
    });
    let artifacts = artifacts_of(temp.path());

    for elements in [
        vec!["App.Auth".to_owned()],
        vec!["App.Billing".to_owned()],
        vec!["App".to_owned()],
    ] {
        let payload = check_problems(
            &report,
            &artifacts,
            Some(&CheckScope {
                elements: elements.clone(),
                files: Vec::new(),
            }),
        );
        assert_eq!(
            payload["suppressed"].as_array().expect("数组").len(),
            1,
            "elements = {elements:?} 命中 from / to / 父前缀 ⇒ 保留"
        );
    }

    let by_files = check_problems(
        &report,
        &artifacts,
        Some(&CheckScope {
            elements: Vec::new(),
            files: vec!["src/auth/".to_owned()],
        }),
    );
    assert!(
        by_files["suppressed"].as_array().expect("数组").is_empty(),
        "`files` 单独命中不保留 suppressed（files 入参传空数组）"
    );

    let miss = check_problems(
        &report,
        &artifacts,
        Some(&CheckScope {
            elements: vec!["Other.X".to_owned()],
            files: Vec::new(),
        }),
    );
    assert!(
        miss["suppressed"].as_array().expect("数组").is_empty(),
        "三锚点皆不命中 ⇒ 剔除"
    );
    assert_eq!(miss["passed"], report.passed(), "结论恒按全量");

    // 三锚点皆 None 的畸形条目：null 不 panic、不误命中
    let mut nulls = report_of(temp.path());
    nulls.suppressed.push(ArchiDriftSuppressedEntry {
        kind: "globImport".to_owned(),
        element: None,
        from: None,
        to: None,
        reason: "畸形夹具".to_owned(),
    });
    let payload = check_problems(
        &nulls,
        &artifacts,
        Some(&CheckScope {
            elements: vec!["App.Auth".to_owned()],
            files: Vec::new(),
        }),
    );
    assert!(
        payload["suppressed"].as_array().expect("数组").is_empty(),
        "三锚点皆 null 不 panic 且不命中"
    );
}

/// 回归（AC-6）：零留痕报告 ⇒ `suppressed: []`（键在场、零裁剪）；范围过滤不改条目档位
/// ——分槽只按 `tier`（`apiUnfulfilled` 落 `apiErrors`、`docMissing` 落 `apiWarnings`），
/// `severity` 与预算常量单点零改动。
#[test]
fn 零留痕报告空数组与分槽档位零改动() {
    let temp = healthy_root("suppressed-empty");
    let report = report_of(temp.path());
    let artifacts = artifacts_of(temp.path());
    let payload = check_problems(&report, &artifacts, None);
    assert_eq!(
        payload["suppressed"],
        serde_json::json!([]),
        "零留痕报告 ⇒ suppressed 为空数组（键在场）"
    );

    let mut with_api = report.clone();
    with_api.api_findings.push(api_finding(
        ArchiApiFindingKind::DocMissing,
        ApiFindingSeverity::Warn,
    ));
    with_api.api_findings.push(api_finding(
        ArchiApiFindingKind::ApiUnfulfilled,
        ApiFindingSeverity::Error,
    ));
    let scoped = check_problems(
        &with_api,
        &artifacts,
        Some(&CheckScope {
            elements: vec!["App.Auth".to_owned()],
            files: Vec::new(),
        }),
    );
    let kinds_in = |slot: &str| -> Vec<String> {
        scoped[slot]
            .as_array()
            .expect("数组")
            .iter()
            .map(|entry| entry["kind"].as_str().unwrap_or_default().to_owned())
            .collect()
    };
    assert!(
        kinds_in("apiErrors")
            .iter()
            .any(|kind| kind == "apiUnfulfilled"),
        "error 档条目进 apiErrors：{:?}",
        kinds_in("apiErrors")
    );
    assert!(
        kinds_in("apiWarnings")
            .iter()
            .any(|kind| kind == "docMissing"),
        "warn 档条目进 apiWarnings：{:?}",
        kinds_in("apiWarnings")
    );
    assert!(
        !kinds_in("apiWarnings")
            .iter()
            .any(|kind| kind == "apiUnfulfilled"),
        "error 档不进 apiWarnings（分槽只按 tier）"
    );
    assert_eq!(
        severity(ArchiApiFindingKind::ApiUnfulfilled, true),
        ApiFindingSeverity::Error,
        "severity 单点读数不变"
    );
    assert_eq!(CHECK_BUDGET_BYTES, 24 * 1024, "预算常量单点不变");
}

// ---------------------------------------------------------------------------
// 契约判据两闸与接线段：tier 分槽与 passed 派生（本变更）
// ---------------------------------------------------------------------------

/// 正向 / 边界：两闸（`protocolForeignDep` / `protocolUndeclaredDep`）恒 error 档进
/// `apiErrors`；`protocolUnlinked` 恒 warn 档进 `apiWarnings` 且不拉低 `passed`；
/// 分槽按内存态 `tier`、`passed` 取 `has_error_tier`。
#[test]
fn 协议两闸与未接线分槽且passed随tier() {
    let healthy = healthy_root("gates");
    let mut report = report_of(healthy.path());
    let artifacts = artifacts_of(healthy.path());
    report.api_findings.clear();
    for kind in [
        ArchiApiFindingKind::ProtocolForeignDep,
        ArchiApiFindingKind::ProtocolUndeclaredDep,
        ArchiApiFindingKind::ProtocolUnlinked,
    ] {
        report
            .api_findings
            .push(api_finding(kind, severity(kind, true)));
    }
    assert_eq!(
        severity(ArchiApiFindingKind::ProtocolForeignDep, false),
        ApiFindingSeverity::Error,
        "protocolForeignDep 恒 error"
    );
    assert_eq!(
        severity(ArchiApiFindingKind::ProtocolUndeclaredDep, false),
        ApiFindingSeverity::Error,
        "protocolUndeclaredDep 恒 error"
    );
    assert_eq!(
        severity(ArchiApiFindingKind::ProtocolUnlinked, true),
        ApiFindingSeverity::Warn,
        "protocolUnlinked 恒 warn"
    );

    let payload = check_problems(&report, &artifacts, None);
    let errors = payload["apiErrors"].as_array().expect("apiErrors 为数组");
    let warnings = payload["apiWarnings"]
        .as_array()
        .expect("apiWarnings 为数组");
    assert_eq!(errors.len(), 2, "两闸 error 档进 apiErrors：{errors:?}");
    assert!(
        errors
            .iter()
            .any(|item| item["kind"] == "protocolForeignDep"),
        "`protocolForeignDep` 在 error 槽：{errors:?}"
    );
    assert!(
        errors
            .iter()
            .any(|item| item["kind"] == "protocolUndeclaredDep"),
        "`protocolUndeclaredDep` 在 error 槽：{errors:?}"
    );
    assert_eq!(
        warnings.len(),
        1,
        "protocolUnlinked 落 warn 槽：{warnings:?}"
    );
    assert_eq!(
        warnings[0]["kind"], "protocolUnlinked",
        "warn 槽条目为 protocolUnlinked"
    );
    assert!(!report.passed(), "含 error 档判据 ⇒ passed = false");
    assert!(
        archi::drift::report::has_error_tier(&report.api_findings),
        "has_error_tier 与 passed 同源为真"
    );
    assert_eq!(payload["passed"], false, "投影 passed 同源");

    report
        .api_findings
        .retain(|finding| finding.kind == ArchiApiFindingKind::ProtocolUnlinked);
    let payload = check_problems(&report, &artifacts, None);
    assert!(
        payload["apiErrors"]
            .as_array()
            .expect("apiErrors 为数组")
            .is_empty(),
        "只留 protocolUnlinked ⇒ error 槽空"
    );
    assert_eq!(
        payload["apiWarnings"]
            .as_array()
            .expect("apiWarnings 为数组")
            .len(),
        1,
        "protocolUnlinked 仍在 warn 槽"
    );
    assert!(
        report.passed(),
        "protocolUnlinked 恒 warn ⇒ 不进 passed（passed 保持 true）"
    );
    assert_eq!(payload["passed"], true, "投影 passed 同源为 true");
}
