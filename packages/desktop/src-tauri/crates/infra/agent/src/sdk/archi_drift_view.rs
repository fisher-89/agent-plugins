//! 引擎侧判据投影单点：`archi_check` 工具响应与收口 notice 共用 [`check_problems`]，
//! 零第二份装配。本模块零判定、零 IO——报告由 `archi::drift::check` 产出，这里只裁剪。
//!
//! **响应只给「问题 + 位置 + 原因」**：每条都带 `message` 与 `occurrences`，零 `counts` /
//! `model` / `modelHash` / `durationMs` 计数键——「有多少条」由调用方数 items 得出。
//!
//! **档位分槽 + 预算策略（B 方案）**：`error` 档（`errors` / `apiErrors`）恒全量、永不被裁剪
//! （能阻断归档，必须完整可见）；`warn` 档（`warnings` / `apiWarnings`）在预算内全量、超预算
//! 时按 `kind` 聚合为 `{ kind, count, message, hint }`（原因不因裁剪而丢）并置
//! `truncated = true`。档位是进程内派生态（`tier` 是 `#[serde(skip)]`），只能在投影层读——
//! 故分槽在这里做，零新 DTO 字段。
//!
//! **`artifacts` 是非可空入参**：本层不做 fail-open——`artifact_check` 的失败由调用方处置
//! （`check_payload` → `Err`、`preclose` → skipped 臂），MUST NOT 退化成空三列。

use std::collections::BTreeMap;

use archi::drift::report::{ApiFindingSeverity, FixTarget};
use archi::drift::ArchiDriftReport;
use serde_json::{json, Value};

/// warn 档的预算（唯一数字单点；`error` 档不参与）。
pub(crate) const CHECK_BUDGET_BYTES: usize = 24 * 1024;

/// 范围圈定（`elements` / `files` 皆空即不过滤——恒全仓是权威读数）。
pub(crate) struct CheckScope {
    /// 元素 FQN 清单（条目的 `element` / `from` / `to` / `target` 任一命中即保留）
    pub(crate) elements: Vec<String>,
    /// 路径清单（`occurrences[].file` 命中任一路径前缀即保留）
    pub(crate) files: Vec<String>,
}

impl CheckScope {
    /// 条目是否落在范围内（元素名命中或命中点路径命中）。
    fn keeps(&self, subjects: &[Option<&str>], files: &[String]) -> bool {
        let element_hit = subjects.iter().flatten().any(|subject| {
            self.elements.iter().any(|element| {
                element == subject
                    || element.starts_with(&format!("{subject}."))
                    || subject.starts_with(&format!("{element}."))
            })
        });
        if element_hit {
            return true;
        }
        files.iter().any(|file| {
            self.files.iter().any(|prefix| {
                file.starts_with(prefix.as_str()) || prefix.starts_with(format!("{file}/").as_str())
            })
        })
    }
}

/// 判据投影单点：结论 + 六条目槽 + `suppressed` + `artifacts` + `truncated`。
///
/// `scope = None` 即全仓（收口 notice 用）；`Some` 时**判定后过滤**——`passed` / `status`
/// 恒按全量取值，范围只影响条目。
pub(crate) fn check_problems(
    report: &ArchiDriftReport,
    artifacts: &archi::ArchiApiCheck,
    scope: Option<&CheckScope>,
) -> Value {
    let kept = |entry: &archi::ArchiDriftEntry| -> bool {
        scope.is_none_or(|scope| {
            scope.keeps(
                &[entry.from.as_deref(), entry.to.as_deref()],
                &entry
                    .occurrences
                    .iter()
                    .map(|occurrence| occurrence.file.clone())
                    .collect::<Vec<String>>(),
            )
        })
    };
    let errors: Vec<&archi::ArchiDriftEntry> =
        report.errors.iter().filter(|entry| kept(entry)).collect();
    let warnings: Vec<&archi::ArchiDriftEntry> =
        report.warnings.iter().filter(|entry| kept(entry)).collect();
    let model_warnings: Vec<&archi::ArchiDriftEntry> = report
        .model
        .warnings
        .iter()
        .filter(|entry| kept(entry))
        .collect();
    let api_errors: Vec<&archi::ArchiApiFinding> = report
        .api_findings
        .iter()
        .filter(|finding| finding.tier == ApiFindingSeverity::Error)
        .filter(|finding| api_kept(finding, scope))
        .collect();
    let api_warnings: Vec<&archi::ArchiApiFinding> = report
        .api_findings
        .iter()
        .filter(|finding| finding.tier == ApiFindingSeverity::Warn)
        .filter(|finding| api_kept(finding, scope))
        .collect();
    let suppressed: Vec<&archi::drift::report::ArchiDriftSuppressedEntry> = report
        .suppressed
        .iter()
        .filter(|entry| {
            scope.is_none_or(|scope| {
                scope.keeps(
                    &[
                        entry.from.as_deref(),
                        entry.to.as_deref(),
                        entry.element.as_deref(),
                    ],
                    &[],
                )
            })
        })
        .collect();

    let (warnings_value, api_warnings_value, truncated) = budgeted(&warnings, &api_warnings);
    json!({
        "status": report.status.as_str(),
        "passed": report.passed(),
        "errors": errors,
        "apiErrors": api_errors,
        "warnings": warnings_value,
        "apiWarnings": api_warnings_value,
        "modelWarnings": model_warnings,
        "structuralErrors": report.model.structural_errors,
        "suppressed": suppressed,
        "truncated": truncated,
        "artifacts": {
            "mismatched": artifacts.mismatched,
            "orphaned": artifacts.orphaned,
            "missing": artifacts.missing,
        },
    })
}

/// 契约判据条目的范围判据（元素 / 涉及对象 / 命中点文件三条任一命中）。
fn api_kept(finding: &archi::ArchiApiFinding, scope: Option<&CheckScope>) -> bool {
    scope.is_none_or(|scope| {
        scope.keeps(
            &[finding.element.as_deref(), finding.target.as_deref()],
            &finding
                .occurrences
                .iter()
                .map(|occurrence| occurrence.file.clone())
                .collect::<Vec<String>>(),
        )
    })
}

/// warn 档预算裁剪：预算内全量、超预算按 `kind` 聚合为 `{ kind, count, message, hint }`。
///
/// `error` 档从不经过本函数（恒全量）；计数只允许出现在被裁剪的 warn 档上（`count` 是
/// 该 `kind` 的真实条数），作为指路而非常态返回。
fn budgeted(
    warnings: &[&archi::ArchiDriftEntry],
    api_warnings: &[&archi::ArchiApiFinding],
) -> (Value, Value, bool) {
    let drift_bytes = serde_json::to_vec(warnings).map_or(0, |bytes| bytes.len());
    let api_bytes = serde_json::to_vec(api_warnings).map_or(0, |bytes| bytes.len());
    if drift_bytes + api_bytes <= CHECK_BUDGET_BYTES {
        return (json!(warnings), json!(api_warnings), false);
    }
    let mut drift_counts: BTreeMap<&'static str, (archi::ArchiDriftKind, usize)> = BTreeMap::new();
    for entry in warnings {
        let slot = drift_counts
            .entry(entry.kind.as_str())
            .or_insert((entry.kind, 0));
        slot.1 += 1;
    }
    let drift_aggregated: Vec<Value> = drift_counts
        .into_values()
        .map(|(kind, count)| {
            let scope = archi::drift::report::drift_fix_scope(kind);
            json!({
                "kind": kind.as_str(),
                "count": count,
                "message": aggregate_message(kind.as_str(), cause_of(scope.layer()), scope.as_str()),
                "hint": hint_of(kind.as_str(), count),
            })
        })
        .collect();
    let mut api_counts: BTreeMap<&'static str, (archi::ArchiApiFindingKind, usize)> =
        BTreeMap::new();
    for finding in api_warnings {
        let slot = api_counts
            .entry(finding.kind.as_str())
            .or_insert((finding.kind, 0));
        slot.1 += 1;
    }
    let api_aggregated: Vec<Value> = api_counts
        .into_values()
        .map(|(kind, count)| {
            let scope = archi::drift::report::api_fix_scope(kind);
            json!({
                "kind": kind.as_str(),
                "count": count,
                "message": aggregate_message(kind.as_str(), cause_of(scope.layer()), scope.as_str()),
                "hint": hint_of(kind.as_str(), count),
            })
        })
        .collect();
    (json!(drift_aggregated), json!(api_aggregated), true)
}

/// 聚合条目的成因面：按处置对象的层说清「这一类为什么会出」（处置对象由
/// `drift_fix_scope` / `api_fix_scope` 逐 `kind` 给出，与逐条 `message` 同源）。
fn cause_of(layer: FixTarget) -> &'static str {
    match layer {
        FixTarget::Topology => "模型的元素 / 层级 / 关系声明与目录事实不一致",
        FixTarget::Registry => {
            "模型的登记字段（`apis` / `path` / `entry`）或三份资产与代码事实不一致"
        }
    }
}

/// 聚合条目的 `message`（该类问题的成因与处置方向；`hint` 只给指路句）。
fn aggregate_message(kind: &str, cause: &str, scope: &str) -> String {
    format!("{kind}：{cause}——处置对象是 {scope}，按同类条目的逐条 message 补齐该对象或收窄声明")
}

/// 聚合条目的指路句（`count` 是该类的真实条数）。
fn hint_of(kind: &str, count: usize) -> String {
    format!("{kind} 共 {count} 条（warn 档超预算已聚合）：用 elements / files 缩小范围逐条查看")
}
