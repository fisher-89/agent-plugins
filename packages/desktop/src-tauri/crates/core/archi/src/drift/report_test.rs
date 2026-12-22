//! `drift::report` 的单元测试：两组封闭词汇（`status` 五值 / 漂移十值）+ 接口判据
//! 十一值 + 豁免来源 / 判据档位二值的 `ALL` 长度与线形、档位派生（类别 × 元素事实）、
//! 完整报告 JSON 往返、camelCase 字段面、`Option` 字段的 `null` 形态与空报告确定性。
//!
//! 零 mock：真实 `serde_json` 序列化 / 反序列化（线形即被测对象）；零 IO、零
//! 判定（全内存构造）。

use crate::dto::{ArchiDiagnostic, DiagnosticKind};

use super::report::{
    api_fix_scope, drift_fix_scope, drift_severity, severity, ApiFindingSeverity, ArchiApiFinding,
    ArchiApiFindingKind, ArchiCheckStatus, ArchiDriftEntry, ArchiDriftKind, ArchiDriftModel,
    ArchiDriftOccurrence, ArchiDriftReport, ArchiDriftSuppressedEntry, ArchiExcludedFile,
    ArchiMatchedElement, ArchiScanReport, ArchiUnresolvedFile, FixScope, FixTarget, Report,
    REPORT_VERSION,
};

// ---------------------------------------------------------------------------
// 构造夹具
// ---------------------------------------------------------------------------

/// 单条命中点。
fn occurrence(file: &str, line: u32) -> ArchiDriftOccurrence {
    ArchiDriftOccurrence {
        file: file.to_owned(),
        line,
        specifier: Some("./x".to_owned()),
        type_only: false,
    }
}

/// 单条漂移条目（`undeclaredDependency`）。
fn entry(from: &str, to: &str) -> ArchiDriftEntry {
    ArchiDriftEntry {
        kind: ArchiDriftKind::UndeclaredDependency,
        from: Some(from.to_owned()),
        to: Some(to.to_owned()),
        message: "未声明依赖：App.A → App.B".to_owned(),
        occurrences: vec![occurrence("src/a/x.ts", 3)],
    }
}

/// 结构诊断（`dto::ArchiDiagnostic` 复用，D11）。
fn diagnostic() -> ArchiDiagnostic {
    ArchiDiagnostic {
        kind: DiagnosticKind::DependsOnAncestor,
        message: "下游依赖祖先".to_owned(),
        file: ".dev-team/architecture/graph/model/01.toml".to_owned(),
        line: 7,
        column: Some(3),
    }
}

/// 扫描面事实（全字段填一条）。
fn scan_report() -> ArchiScanReport {
    ArchiScanReport {
        scanned_files: 2,
        excluded: vec![ArchiExcludedFile {
            file: "src/a/x.test.ts".to_owned(),
            rule: "**/*.test.ts".to_owned(),
        }],
        unmatched_files: vec!["src/other/y.ts".to_owned()],
        matched: vec![ArchiMatchedElement {
            element: "App.A".to_owned(),
            files: vec!["src/a/x.ts".to_owned()],
        }],
        unresolved: vec![ArchiUnresolvedFile {
            file: "src/a/dyn.ts".to_owned(),
            specifier: None,
            message: "动态 import()".to_owned(),
        }],
    }
}

/// 全字段填充的报告。
fn full_report() -> ArchiDriftReport {
    ArchiDriftReport {
        version: REPORT_VERSION,
        timestamp: "2026-10-20T08:31:12Z".to_owned(),
        root: "/tmp/workspace".to_owned(),
        change: Some("archi-check-and-gate".to_owned()),
        model_hash: "sha256:00ff".to_owned(),
        model: ArchiDriftModel {
            elements: 2,
            relations: 1,
            structural_errors: vec![diagnostic()],
            warnings: vec![ArchiDriftEntry {
                kind: ArchiDriftKind::NoPath,
                from: Some("App.B".to_owned()),
                to: None,
                message: "元素 App.B 未声明 path".to_owned(),
                occurrences: Vec::new(),
            }],
        },
        scan: scan_report(),
        errors: vec![entry("App.A", "App.B")],
        warnings: vec![ArchiDriftEntry {
            kind: ArchiDriftKind::SiblingOverlap,
            from: Some("App.A".to_owned()),
            to: Some("App.B".to_owned()),
            message: "同级范围交叉".to_owned(),
            occurrences: Vec::new(),
        }],
        suppressed: vec![ArchiDriftSuppressedEntry {
            kind: "undeclaredDependency".to_owned(),
            element: None,
            from: Some("App.A".to_owned()),
            to: Some("App.B".to_owned()),
            reason: "迁移期".to_owned(),
        }],
        api_findings: Vec::new(),
        status: ArchiCheckStatus::Errors,
    }
}

/// 全空数组 + `clean` 的报告。
fn empty_report() -> ArchiDriftReport {
    ArchiDriftReport {
        version: REPORT_VERSION,
        timestamp: "2026-10-20T08:31:12Z".to_owned(),
        root: "/tmp/workspace".to_owned(),
        change: None,
        model_hash: "sha256:e3b0".to_owned(),
        model: ArchiDriftModel {
            elements: 0,
            relations: 0,
            structural_errors: Vec::new(),
            warnings: Vec::new(),
        },
        scan: ArchiScanReport {
            scanned_files: 0,
            excluded: Vec::new(),
            unmatched_files: Vec::new(),
            matched: Vec::new(),
            unresolved: Vec::new(),
        },
        errors: Vec::new(),
        warnings: Vec::new(),
        suppressed: Vec::new(),
        api_findings: Vec::new(),
        status: ArchiCheckStatus::Clean,
    }
}

// ---------------------------------------------------------------------------
// 正向：词汇封闭与线形
// ---------------------------------------------------------------------------

/// 正向（AC-8）：`ArchiCheckStatus` 五值——`ALL` 长度 5、`as_str` 与 serde 线词
/// 逐值一致（`noChanges` 为 camelCase 线形）、无重复。
#[test]
fn 状态词汇五值封闭() {
    assert_eq!(ArchiCheckStatus::ALL.len(), 5, "五值清单");
    let expected = [
        (ArchiCheckStatus::Clean, "clean"),
        (ArchiCheckStatus::Errors, "errors"),
        (ArchiCheckStatus::Warnings, "warnings"),
        (ArchiCheckStatus::NoChanges, "noChanges"),
        (ArchiCheckStatus::Skipped, "skipped"),
    ];
    for (status, word) in expected {
        assert_eq!(status.as_str(), word, "as_str 词面");
        let json = serde_json::to_string(&status).expect("序列化失败");
        assert_eq!(json, format!("\"{word}\""), "serde 线词与 as_str 一致");
        let back: ArchiCheckStatus = serde_json::from_str(&json).expect("反序列化失败");
        assert_eq!(back, status, "往返恒等");
    }
    let distinct: std::collections::BTreeSet<&str> =
        expected.iter().map(|(_, word)| *word).collect();
    assert_eq!(distinct.len(), 5, "五值线词互不相同");
}

/// 正向：`ArchiDriftKind` 十值 `ALL` 与 camelCase 线形往返（新值恒置末：
/// `apiWithoutPath` 与 `globImport` 追加在两条范围判据之后）。
#[test]
fn 漂移词汇十值() {
    assert_eq!(ArchiDriftKind::ALL.len(), 10, "十值清单");
    for (kind, word) in [
        (ArchiDriftKind::UndeclaredDependency, "undeclaredDependency"),
        (ArchiDriftKind::PathNotFound, "pathNotFound"),
        (ArchiDriftKind::NoPath, "noPath"),
        (ArchiDriftKind::UndeclaredApi, "undeclaredApi"),
        (
            ArchiDriftKind::UnfulfilledDeclaration,
            "unfulfilledDeclaration",
        ),
        (ArchiDriftKind::UnusedDeclaration, "unusedDeclaration"),
        (ArchiDriftKind::SiblingOverlap, "siblingOverlap"),
        (ArchiDriftKind::AncestorContainment, "ancestorContainment"),
        (ArchiDriftKind::ApiWithoutPath, "apiWithoutPath"),
        (ArchiDriftKind::GlobImport, "globImport"),
    ] {
        assert_eq!(kind.as_str(), word, "as_str 词面");
        let json = serde_json::to_string(&kind).expect("序列化失败");
        assert_eq!(json, format!("\"{word}\""), "camelCase 线形");
        assert_eq!(
            serde_json::from_str::<ArchiDriftKind>(&json).expect("反序列化失败"),
            kind,
            "往返恒等"
        );
    }
}

// ---------------------------------------------------------------------------
// 异常：词汇外反序列化
// ---------------------------------------------------------------------------

/// 异常：词汇外 `status` 值（带空格 / 未知词 / 大驼峰 / 下划线形态）→ 全 `Err`
/// （封闭词汇严格，零宽松归一）。
#[test]
fn 词汇外状态值反序列化报错() {
    for raw in ["\"clean \"", "\"unknown\"", "\"Clean\"", "\"no_changes\""] {
        let outcome: Result<ArchiCheckStatus, _> = serde_json::from_str(raw);
        assert!(outcome.is_err(), "{raw} 不在封闭词汇内必须 Err");
    }
}

// ---------------------------------------------------------------------------
// 边界：别名与完整往返
// ---------------------------------------------------------------------------

/// 边界：`Report` 与 `ArchiDriftReport` 是同一类型（编译期可互相赋值 + 同值序列化
/// 字节相等）。
#[test]
fn 短名别名同一类型() {
    let wide: ArchiDriftReport = full_report();
    let narrow: Report = wide.clone();
    let back: ArchiDriftReport = narrow;
    assert_eq!(
        serde_json::to_vec(&wide).expect("序列化失败"),
        serde_json::to_vec(&back).expect("序列化失败"),
        "别名两侧序列化字节相等"
    );
}

/// 正向：十四字段全填充报告 JSON 往返逐字段相等（嵌套 `occurrences` 亦逐项）。
#[test]
fn 完整报告往返() {
    let report = full_report();
    let text = serde_json::to_string(&report).expect("序列化失败");
    let back: ArchiDriftReport = serde_json::from_str(&text).expect("反序列化失败");
    assert_eq!(back, report, "逐字段往返相等");
    assert_eq!(
        back.errors[0].occurrences, report.errors[0].occurrences,
        "嵌套 occurrences 逐项相等"
    );
    assert_eq!(back.scan, report.scan, "扫描段逐字段相等");
}

/// 边界：字段线形为 camelCase——含 `modelHash` / `scannedFiles` / `structuralErrors` /
/// `typeOnly` / `unmatchedFiles`，不含 snake_case 形态。
#[test]
fn 字段线形camel_case() {
    let text = serde_json::to_string(&full_report()).expect("序列化失败");
    for needle in [
        "modelHash",
        "scannedFiles",
        "structuralErrors",
        "typeOnly",
        "unmatchedFiles",
    ] {
        assert!(text.contains(needle), "线面应含 camelCase 字段 {needle}");
    }
    for snake in [
        "model_hash",
        "structural_errors",
        "type_only",
        "unmatched_files",
    ] {
        assert!(
            !text.contains(snake),
            "线面 MUST NOT 出现 snake_case {snake}"
        );
    }
}

/// 边界：`Option` 族字段的 `null` 形态与往返（`change` / 条目 `from`·`to` /
/// `suppressed` 的 `element`·`from`·`to` / `unresolved.specifier`）。
#[test]
fn option字段null往返() {
    let text = serde_json::to_string(&full_report()).expect("序列化失败");
    assert!(text.contains("\"change\":"), "change 字段在案");
    assert!(
        text.contains("\"element\":null") && text.contains("\"from\":\"App.A\""),
        "成对锚点留痕的 `element` 为 null（锚点另一形态字段照出）"
    );
    for banned in ["\"via\":", "\"file\":null", "\"line\":null"] {
        assert!(
            !text.contains(banned),
            "suppressed[] 零旧键 `{banned}`（五键换面）"
        );
    }

    let report = empty_report();
    let text = serde_json::to_string(&report).expect("序列化失败");
    assert!(text.contains("\"change\":null"), "无 change 上下文为 null");
    let back: ArchiDriftReport = serde_json::from_str(&text).expect("反序列化失败");
    assert_eq!(back.change, None, "null 往返为 None");

    let entry = ArchiDriftEntry {
        kind: ArchiDriftKind::NoPath,
        from: None,
        to: None,
        message: "无归因".to_owned(),
        occurrences: Vec::new(),
    };
    let text = serde_json::to_string(&entry).expect("序列化失败");
    let back: ArchiDriftEntry = serde_json::from_str(&text).expect("反序列化失败");
    assert_eq!(back, entry, "三 Option 字段全 None 往返成立");

    let suppressed = ArchiDriftSuppressedEntry {
        kind: "undeclaredDependency".to_owned(),
        element: None,
        from: Some("App.A".to_owned()),
        to: Some("App.B".to_owned()),
        reason: "迁移期".to_owned(),
    };
    let back: ArchiDriftSuppressedEntry =
        serde_json::from_str(&serde_json::to_string(&suppressed).expect("序列化失败"))
            .expect("反序列化失败");
    assert_eq!(back, suppressed, "成对锚点往返成立");

    let unresolved = ArchiUnresolvedFile {
        file: "src/a.ts".to_owned(),
        specifier: None,
        message: "不可判定".to_owned(),
    };
    let back: ArchiUnresolvedFile =
        serde_json::from_str(&serde_json::to_string(&unresolved).expect("序列化失败"))
            .expect("反序列化失败");
    assert_eq!(back, unresolved, "specifier None 往返成立");
}

/// 异常：报告 JSON 混入未知字段（顶层与嵌套各一处）→ 反序列化按 serde 缺省忽略，
/// 旧报告读取零破。
#[test]
fn 报告未知字段反序列化忽略() {
    let report = empty_report();
    let mut value = serde_json::to_value(&report).expect("序列化失败");
    value["futureSlot"] = serde_json::json!({ "nested": [1, 2] });
    value["scan"]["futureCount"] = serde_json::json!(7);
    let back: ArchiDriftReport = serde_json::from_value(value).expect("未知字段应被忽略");
    assert_eq!(back, report, "未知字段不进结构（零破读）");
}

/// 边界：全空数组的 `clean` 报告两次 `to_vec_pretty` 字节相等（无 HashMap 序漂移），
/// 且序列化文本不含 `"passed"`（结论由门禁侧派生，不双写）。
#[test]
fn 空报告确定性与契约面() {
    let report = empty_report();
    let first = serde_json::to_vec_pretty(&report).expect("序列化失败");
    let second = serde_json::to_vec_pretty(&report).expect("序列化失败");
    assert_eq!(first, second, "两次序列化字节相等（确定性）");
    let text = String::from_utf8(first).expect("UTF-8");
    assert!(text.contains("\"status\": \"clean\""), "空报告为 clean");
    assert!(
        !text.contains("\"passed\""),
        "报告不携带 passed（门禁侧派生）"
    );
    let back: ArchiDriftReport = serde_json::from_str(&text).expect("反序列化失败");
    assert_eq!(back, report, "空报告往返恒等");
}

// ---------------------------------------------------------------------------
// 边界：结构诊断复用与计数 / 数值边界
// ---------------------------------------------------------------------------

/// 边界（D11）：`model.structural_errors` 元素为 `dto::ArchiDiagnostic`，其 `kind`
/// 走 `DiagnosticKind` 词汇（模型面零新增词，封闭十一值）。
#[test]
fn 结构诊断复用dto词汇() {
    let report = full_report();
    let structural: &ArchiDiagnostic = &report.model.structural_errors[0];
    assert_eq!(
        structural.kind,
        DiagnosticKind::DependsOnAncestor,
        "结构诊断 kind 复用 dto 词汇"
    );
    assert_eq!(DiagnosticKind::ALL.len(), 11, "封闭十一值（+两停摆判据）");
    let back: ArchiDriftReport =
        serde_json::from_str(&serde_json::to_string(&report).expect("序列化失败"))
            .expect("反序列化失败");
    assert_eq!(back.model.structural_errors, report.model.structural_errors);
}

/// 边界：位置未知口径（`line = 0`）与 `u32::MAX` 越界值往返不溢出。
#[test]
fn 行号边界往返() {
    for line in [0u32, u32::MAX] {
        let item = occurrence("src/a/x.ts", line);
        let back: ArchiDriftOccurrence =
            serde_json::from_str(&serde_json::to_string(&item).expect("序列化失败"))
                .expect("反序列化失败");
        assert_eq!(back.line, line, "line = {line} 往返保持");
    }
}

/// 边界：1000 条 `errors`（各带 100 occurrence）序列化 / 反序列化成功且长度不变；
/// `message` >1000 chars 且含 emoji 与 NUL 的转义往返逐字相等。
#[test]
fn 超大与超长面() {
    let mut report = empty_report();
    report.status = ArchiCheckStatus::Errors;
    report.errors = (0..1000)
        .map(|index| ArchiDriftEntry {
            kind: ArchiDriftKind::UndeclaredDependency,
            from: Some(format!("App.F{index}")),
            to: Some(format!("App.T{index}")),
            message: format!("未声明依赖 {index}"),
            occurrences: (0..100).map(|_| occurrence("src/a/x.ts", 1)).collect(),
        })
        .collect();
    let text = serde_json::to_string(&report).expect("序列化失败");
    let back: ArchiDriftReport = serde_json::from_str(&text).expect("反序列化失败");
    assert_eq!(back.errors.len(), 1000, "千条 errors 长度不变");
    assert_eq!(back.errors[999].occurrences.len(), 100, "每条一百个命中点");

    let long_message = format!("{}🎯\u{0}", "长".repeat(1100));
    let entry = ArchiDriftEntry {
        kind: ArchiDriftKind::UndeclaredDependency,
        from: Some("App.A".to_owned()),
        to: Some("App.B".to_owned()),
        message: long_message.clone(),
        occurrences: Vec::new(),
    };
    let back: ArchiDriftEntry =
        serde_json::from_str(&serde_json::to_string(&entry).expect("序列化失败"))
            .expect("反序列化失败");
    assert_eq!(back.message, long_message, "超长 / 特殊字符文案逐字往返");
}

// ---------------------------------------------------------------------------
// 边界：模型面字段面
// ---------------------------------------------------------------------------

/// 边界：`ArchiDriftModel` 计数逐值往返；`metadata` 无关键不入报告
/// 结构（报告不引 `metadata`，防词汇扩散）。
#[test]
fn 模型面字段面往返() {
    let model = ArchiDriftModel {
        elements: 300,
        relations: 1000,
        structural_errors: Vec::new(),
        warnings: vec![entry("App.A", "App.B")],
    };
    let text = serde_json::to_string(&model).expect("序列化失败");
    assert!(!text.contains("metadata"), "报告模型段不含 metadata 键");
    let back: ArchiDriftModel = serde_json::from_str(&text).expect("反序列化失败");
    assert_eq!(back, model, "模型面逐字段往返相等");
}

// ===========================================================================
// 契约判据词汇与 `apiFindings` 槽位（`module-api-contract-format` / AC-8）
// ===========================================================================

/// 全字段填充的契约判据条目（`occurrences` 两条）。
fn api_finding() -> ArchiApiFinding {
    ArchiApiFinding {
        kind: ArchiApiFindingKind::ApiRelationMismatch,
        category: "relation".to_owned(),
        element: Some("App.Backend.Infra.ArchiRuntime".to_owned()),
        target: Some("file_stem".to_owned()),
        message: "关系 names 与目标导出面不一致".to_owned(),
        occurrences: vec![
            ArchiDriftOccurrence {
                file:
                    ".dev-team/architecture/models/Backend/Infra/App.Backend.Infra.ArchiRuntime.md"
                        .to_owned(),
                line: 31,
                specifier: Some("file_stem".to_owned()),
                type_only: false,
            },
            ArchiDriftOccurrence {
                file:
                    ".dev-team/architecture/models/Backend/Infra/App.Backend.Infra.ArchiRuntime.md"
                        .to_owned(),
                line: 32,
                specifier: Some("file_stem".to_owned()),
                type_only: false,
            },
        ],
        tier: ApiFindingSeverity::Warn,
    }
}

/// 正向（AC-5 / AC-6）：十一值 `ALL` 长度 11、`as_str` 逐值 camelCase、无重复；末位为
/// 本变更新增的 `schemaMissing`（前十字逐字与序不变）。
#[test]
fn 契约判据词汇十一值封闭() {
    assert_eq!(ArchiApiFindingKind::ALL.len(), 11, "十一值清单");
    let expected = [
        (ArchiApiFindingKind::ApiEntryMissing, "apiEntryMissing"),
        (ArchiApiFindingKind::ApiMissing, "apiMissing"),
        (ArchiApiFindingKind::ApiUndeclared, "apiUndeclared"),
        (ArchiApiFindingKind::ApiUnexpected, "apiUnexpected"),
        (ArchiApiFindingKind::ApiShadowing, "apiShadowing"),
        (ArchiApiFindingKind::ApiRefMissing, "apiRefMissing"),
        (
            ArchiApiFindingKind::ApiNestedCrossCrate,
            "apiNestedCrossCrate",
        ),
        (
            ArchiApiFindingKind::ApiConstructorDeclared,
            "apiConstructorDeclared",
        ),
        (
            ArchiApiFindingKind::ApiRelationMismatch,
            "apiRelationMismatch",
        ),
        (ArchiApiFindingKind::DocMissing, "docMissing"),
        (ArchiApiFindingKind::SchemaMissing, "schemaMissing"),
    ];
    assert_eq!(expected.len(), 11, "表驱动十一值");
    for (kind, word) in expected {
        assert_eq!(kind.as_str(), word, "{kind:?} 的线词");
        assert_eq!(
            serde_json::to_value(kind).expect("序列化失败"),
            serde_json::json!(word),
            "{kind:?} 的 serde 线形与 as_str 一致"
        );
        let back: ArchiApiFindingKind =
            serde_json::from_value(serde_json::json!(word)).expect("反序列化失败");
        assert_eq!(back, kind, "{word} 往返逐值相等");
    }
    let mut words: Vec<&str> = ArchiApiFindingKind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .collect();
    let all_words = words.clone();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), 11, "ALL 无重复值");
    assert_eq!(
        all_words,
        expected
            .iter()
            .map(|(_, word)| *word)
            .collect::<Vec<&str>>(),
        "ALL 顺序与 spec 表一致"
    );
    assert_eq!(
        ArchiApiFindingKind::ALL[10],
        ArchiApiFindingKind::SchemaMissing,
        "新值末位追加（前十字位置不变）"
    );
    assert_eq!(
        ArchiApiFindingKind::SchemaMissing.as_str(),
        "schemaMissing",
        "新值线词"
    );
}

/// 正向：档位派生 `severity(kind, has_code)`——P1 五项恒 `error`、P2 恒 `warn`、
/// P3 两项随元素事实两档、P4 两项恒 `warn`、`apiEntryMissing`（判不了）恒 `warn`；
/// `ApiFindingSeverity` 二值 `ALL` 与线词。
#[test]
fn 契约判据档位由类别与元素事实派生() {
    let with_code = |kind: ArchiApiFindingKind| severity(kind, true);
    let without_code = |kind: ArchiApiFindingKind| severity(kind, false);

    let error_all: Vec<ArchiApiFindingKind> = ArchiApiFindingKind::ALL
        .iter()
        .copied()
        .filter(|kind| with_code(*kind) == ApiFindingSeverity::Error)
        .collect();
    assert_eq!(
        error_all,
        vec![
            ArchiApiFindingKind::ApiMissing,
            ArchiApiFindingKind::ApiUnexpected,
            ArchiApiFindingKind::ApiShadowing,
            ArchiApiFindingKind::ApiRefMissing,
            ArchiApiFindingKind::ApiNestedCrossCrate,
            ArchiApiFindingKind::ApiConstructorDeclared,
            ArchiApiFindingKind::ApiRelationMismatch,
        ],
        "元素有代码时 error 档 = P3 一项 + P1 六项（按 ALL 序；P4 与判不了的档位不在此列）"
    );

    // P1 五项恒 error（与元素事实无关）
    for kind in [
        ArchiApiFindingKind::ApiShadowing,
        ArchiApiFindingKind::ApiRefMissing,
        ArchiApiFindingKind::ApiNestedCrossCrate,
        ArchiApiFindingKind::ApiConstructorDeclared,
        ArchiApiFindingKind::ApiUnexpected,
    ] {
        assert_eq!(with_code(kind), ApiFindingSeverity::Error, "{kind:?} 恒拦");
        assert_eq!(
            without_code(kind),
            ApiFindingSeverity::Error,
            "{kind:?} 与元素事实无关"
        );
    }

    // P2 / P4 / 判不了恒 warn（两档事实同值）
    for kind in [
        ArchiApiFindingKind::ApiUndeclared,
        ArchiApiFindingKind::DocMissing,
        ArchiApiFindingKind::SchemaMissing,
        ArchiApiFindingKind::ApiEntryMissing,
    ] {
        assert_eq!(with_code(kind), ApiFindingSeverity::Warn, "{kind:?} 恒提示");
        assert_eq!(
            without_code(kind),
            ApiFindingSeverity::Warn,
            "{kind:?} 恒提示"
        );
    }

    // P3 两档：有代码 ⇒ error、无代码 ⇒ warn
    {
        let kind = ArchiApiFindingKind::ApiMissing;
        assert_eq!(
            with_code(kind),
            ApiFindingSeverity::Error,
            "{kind:?} 有代码即拦"
        );
        assert_eq!(
            without_code(kind),
            ApiFindingSeverity::Warn,
            "{kind:?} 无代码即未激活"
        );
    }

    assert_eq!(ApiFindingSeverity::ALL.len(), 2, "档位二值（off 已退役）");
    assert_eq!(ApiFindingSeverity::Warn.as_str(), "warn");
    assert_eq!(ApiFindingSeverity::Error.as_str(), "error");

    let from_severity = match ApiFindingSeverity::Warn {
        ApiFindingSeverity::Warn => "warn",
        ApiFindingSeverity::Error => "error",
    };
    assert_eq!(from_severity, "warn");
}

/// 正向（AC-4 前列）：漂移判据的 P2 只剩两值——`undeclaredDependency` / `undeclaredApi` ×
/// 两元素事实 ⇒ 恒 `warn`（「有实现无声明」不拦门禁，元素事实零影响）。
#[test]
fn 漂移判据档位p2二值恒提示() {
    for kind in [
        ArchiDriftKind::UndeclaredDependency,
        ArchiDriftKind::UndeclaredApi,
    ] {
        assert_eq!(
            drift_severity(kind, true),
            ApiFindingSeverity::Warn,
            "{kind:?} 元素有代码仍为提示档"
        );
        assert_eq!(
            drift_severity(kind, false),
            ApiFindingSeverity::Warn,
            "{kind:?} 元素无代码亦为提示档（两档事实同值）"
        );
        assert_eq!(
            drift_severity(kind, true).as_str(),
            "warn",
            "{kind:?} 有代码线词"
        );
        assert_eq!(
            drift_severity(kind, false).as_str(),
            "warn",
            "{kind:?} 无代码线词"
        );
    }
}

/// 边界（AC-1 / AC-4）：P3 两值随元素事实两档——`unfulfilledDeclaration` /
/// `unusedDeclaration`：`true ⇒ error`、`false ⇒ warn`；两值同档（同一 `Principle`），
/// 且与契约侧 `apiMissing` 共一张 `tier` 规则（不各写一份）。
#[test]
fn 漂移判据档位p3两值随元素事实() {
    for kind in [
        ArchiDriftKind::UnfulfilledDeclaration,
        ArchiDriftKind::UnusedDeclaration,
    ] {
        assert_eq!(
            drift_severity(kind, true),
            ApiFindingSeverity::Error,
            "{kind:?} 元素有代码即拦门禁"
        );
        assert_eq!(
            drift_severity(kind, false),
            ApiFindingSeverity::Warn,
            "{kind:?} 元素无代码降为「未激活」提示档"
        );
        assert_eq!(
            drift_severity(kind, true).as_str(),
            "error",
            "{kind:?} 有代码线词"
        );
        assert_eq!(
            drift_severity(kind, false).as_str(),
            "warn",
            "{kind:?} 无代码线词"
        );
    }

    assert_eq!(
        drift_severity(ArchiDriftKind::UnfulfilledDeclaration, true),
        severity(ArchiApiFindingKind::ApiMissing, true),
        "漂移侧与契约侧的 P3「有代码」同档（同一张 tier 规则）"
    );
    assert_eq!(
        drift_severity(ArchiDriftKind::UnusedDeclaration, false),
        severity(ArchiApiFindingKind::ApiMissing, false),
        "两族的「未激活」同档"
    );
    assert_eq!(
        drift_severity(ArchiDriftKind::UnfulfilledDeclaration, true),
        drift_severity(ArchiDriftKind::UnusedDeclaration, true),
        "P3 两值同档（同一 `Principle`，不因子类分叉）"
    );
}

/// 边界（AC-1）：P4 `pathNotFound` 与「判不了」`noPath` × 两元素事实 ⇒ 恒 `warn`
/// （声明不完整不是「声明有实现无」，有代码也不升 `error`）。
#[test]
fn 漂移判据档位p4与判不了恒提示() {
    for kind in [ArchiDriftKind::PathNotFound, ArchiDriftKind::NoPath] {
        assert_eq!(
            drift_severity(kind, true),
            ApiFindingSeverity::Warn,
            "{kind:?} 元素有代码仍为提示档"
        );
        assert_eq!(
            drift_severity(kind, false),
            ApiFindingSeverity::Warn,
            "{kind:?} 元素无代码亦为提示档"
        );
    }
    assert_eq!(
        drift_severity(ArchiDriftKind::PathNotFound, true).as_str(),
        "warn",
        "`pathNotFound` 落 P4（资产缺失提示档）"
    );
    assert_ne!(
        drift_severity(ArchiDriftKind::NoPath, true),
        ApiFindingSeverity::Error,
        "「判不了」档 MUST NOT 因元素有代码升为 error"
    );
}

/// 异常（AC-1）：十值全覆盖对拍（新增值必须显式决定档位——`drift_severity` 的 `match`
/// 无 `_` 兜底臂，少一臂即编译红）+ 档位单点源码锚（`tier()` 定义恰一处、两张薄壳各
/// 调用一次、两面零 `gate` 读取）。
#[test]
fn 漂移判据档位全覆盖与单点() {
    let expected = [
        (
            ArchiDriftKind::UndeclaredDependency,
            ApiFindingSeverity::Warn,
            ApiFindingSeverity::Warn,
        ),
        (
            ArchiDriftKind::PathNotFound,
            ApiFindingSeverity::Warn,
            ApiFindingSeverity::Warn,
        ),
        (
            ArchiDriftKind::SiblingOverlap,
            ApiFindingSeverity::Warn,
            ApiFindingSeverity::Warn,
        ),
        (
            ArchiDriftKind::AncestorContainment,
            ApiFindingSeverity::Warn,
            ApiFindingSeverity::Warn,
        ),
        (
            ArchiDriftKind::NoPath,
            ApiFindingSeverity::Warn,
            ApiFindingSeverity::Warn,
        ),
        (
            ArchiDriftKind::UndeclaredApi,
            ApiFindingSeverity::Warn,
            ApiFindingSeverity::Warn,
        ),
        (
            ArchiDriftKind::UnfulfilledDeclaration,
            ApiFindingSeverity::Error,
            ApiFindingSeverity::Warn,
        ),
        (
            ArchiDriftKind::UnusedDeclaration,
            ApiFindingSeverity::Error,
            ApiFindingSeverity::Warn,
        ),
        (
            ArchiDriftKind::ApiWithoutPath,
            ApiFindingSeverity::Warn,
            ApiFindingSeverity::Warn,
        ),
        (
            ArchiDriftKind::GlobImport,
            ApiFindingSeverity::Warn,
            ApiFindingSeverity::Warn,
        ),
    ];
    assert_eq!(
        expected.len(),
        ArchiDriftKind::ALL.len(),
        "十值逐条在案（长度即红灯）"
    );
    for (kind, with_code, without_code) in expected {
        assert_eq!(drift_severity(kind, true), with_code, "{kind:?} 有代码档位");
        assert_eq!(
            drift_severity(kind, false),
            without_code,
            "{kind:?} 无代码档位"
        );
    }
    let mut error_count = 0_usize;
    for (_, with_code, _) in expected {
        if with_code == ApiFindingSeverity::Error {
            error_count += 1;
        }
    }
    assert_eq!(
        error_count, 2,
        "有代码时 error 档恰两支（P3 两值；两条范围判据恒 warn、P1 已随归属面退役）"
    );

    let source = include_str!("report.rs");
    assert_eq!(
        source
            .matches("fn tier(principle: Principle, element_has_code: bool)")
            .count(),
        1,
        "档位规则 `tier()` 恰一处定义（两面共用单点）"
    );
    assert_eq!(
        source.matches("tier(principle, element_has_code)").count(),
        2,
        "两张薄壳各调用一次 `tier()`（`severity` / `drift_severity`）"
    );
    for (start_marker, end_marker) in [
        ("pub fn severity(", "pub fn drift_severity("),
        ("pub fn drift_severity(", "/// 处置对象的进程内面"),
    ] {
        let start = source
            .find(start_marker)
            .unwrap_or_else(|| panic!("{start_marker} 在案"));
        let body = &source[start..];
        let body = &body[..body
            .find(end_marker)
            .unwrap_or_else(|| panic!("{end_marker} 在案"))];
        assert!(
            !body.to_lowercase().contains("gate"),
            "{start_marker} 体零 `gate` 读取（档位不读元素档）"
        );
    }
}

/// 异常（Enum N+1）：词汇外十形态 → 反序列化全 `Err`（封闭词汇严格，零宽松归一）。
#[test]
fn 契约判据词汇外反序列化即错() {
    for word in [
        "apiEntryMissing ",
        "unknown",
        "ApiEntryMissing",
        "api_entry_missing",
        "",
        "APIMISSING",
        "apiMissing\n",
        "apiFinding",
        "off",
        "\u{0}",
    ] {
        let result = serde_json::from_value::<ArchiApiFindingKind>(serde_json::json!(word));
        assert!(result.is_err(), "词汇外应 Err：{word:?}");
    }
}

/// 正向（AC-8）：`ArchiApiFinding` 六字段往返逐字段相等（`occurrences` 亦逐项）；
/// 文本含六键名。
#[test]
fn 契约判据条目六字段往返() {
    let finding = api_finding();
    let text = serde_json::to_string(&finding).expect("序列化失败");
    for key in [
        "kind",
        "category",
        "element",
        "target",
        "message",
        "occurrences",
    ] {
        assert!(
            text.contains(&format!("\"{key}\"")),
            "文本含键 `{key}`：{text}"
        );
    }
    let back: ArchiApiFinding = serde_json::from_str(&text).expect("反序列化失败");
    assert_eq!(back, finding, "逐字段往返相等");
    assert_eq!(back.occurrences.len(), 2, "occurrences 逐项保留");
    assert_eq!(back.occurrences[1].line, 32, "occurrences 的 line 保留");
}

/// 边界（AC-1 / Q-3 的落盘语义）：`tier` 是进程内派生态——序列化键集恰六键、零
/// `tier` 键；缺 `tier` 的 JSON 反序列化回落缺省 `warn`（MUST NOT 从落盘报告重算
/// 结论）；派生面 `#[serde(skip)]` 属性行恰一处（同时管住线面与 specta 类型图；
/// 按属性行计数，文档注释里以反引号引用的同字面量不计入）。
#[test]
fn 契约判据档位不落线() {
    // 档位设为 `error` 再序列化：线面若漏出 `tier`，反序列化就会读回 `error` 而不是缺省值
    let finding = ArchiApiFinding {
        tier: ApiFindingSeverity::Error,
        ..api_finding()
    };
    let value = serde_json::to_value(&finding).expect("序列化失败");
    let object = value.as_object().expect("对象");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "category",
            "element",
            "kind",
            "message",
            "occurrences",
            "target"
        ],
        "键集恰六键（`tier` 不在其中）：{value}"
    );
    assert!(
        !object.contains_key("tier"),
        "零 `tier` 键（进程内派生态不进线面）：{value}"
    );

    let back: ArchiApiFinding = serde_json::from_value(value).expect("反序列化失败");
    assert_eq!(
        back.tier,
        ApiFindingSeverity::Warn,
        "缺 `tier` 的落盘条目反序列化后回落缺省 `warn`"
    );
    assert_eq!(
        ApiFindingSeverity::default(),
        ApiFindingSeverity::Warn,
        "缺省档位是 `warn`（回落值不得是 `error`）"
    );

    let source = include_str!("report.rs");
    let skip_attr_lines = source
        .lines()
        .filter(|line| line.trim_start().starts_with("#[serde(skip)]"))
        .count();
    assert_eq!(
        skip_attr_lines, 1,
        "派生面 `#[serde(skip)]` 属性行恰一处（`///` 注释里的同字面量不计）"
    );
    assert!(
        source.contains("#[serde(skip)]\n    pub tier: ApiFindingSeverity,"),
        "`skip` 落在 `tier` 字段上（唯一进程内字段）"
    );
}

/// 边界（AC-8）：`element` / `target` 为 `None` → 文本含 `null` 且往返回 `None`；
/// `occurrences = []` → 文本含 `[]`（不是省略字段）；`category` 为开放值集（六值 +
/// 域外字符串均可往返）。
#[test]
fn 契约判据条目空字段与开放分类() {
    let bare = ArchiApiFinding {
        kind: ArchiApiFindingKind::ApiEntryMissing,
        category: "entry".to_owned(),
        element: None,
        target: None,
        message: "元素无入口".to_owned(),
        occurrences: Vec::new(),
        tier: ApiFindingSeverity::Warn,
    };
    let text = serde_json::to_string(&bare).expect("序列化失败");
    assert!(
        text.contains("\"element\":null"),
        "element 显式 null：{text}"
    );
    assert!(text.contains("\"target\":null"), "target 显式 null：{text}");
    assert!(
        text.contains("\"occurrences\":[]"),
        "空 occurrences 为 []：{text}"
    );
    let back: ArchiApiFinding = serde_json::from_str(&text).expect("反序列化失败");
    assert_eq!(back.element, None, "element 往返回 None");
    assert_eq!(back.target, None, "target 往返回 None");

    for category in [
        "entry",
        "contract",
        "signature",
        "reexport",
        "nesting",
        "constructor",
        "未来新分类",
    ] {
        let finding = ArchiApiFinding {
            category: category.to_owned(),
            ..api_finding()
        };
        let back: ArchiApiFinding =
            serde_json::from_str(&serde_json::to_string(&finding).expect("序列化失败"))
                .expect("反序列化失败");
        assert_eq!(back.category, category, "开放值集往返：{category}");
    }
}

/// 边界（AC-6 / AC-8）：`api_findings = []` → 文本含 `"apiFindings":[]`；字段面为收缩后的
/// 12 键（`mode` / `base` / `observations` 三键离场）；`status` 恒为末字段、`apiFindings`
/// 紧邻其前。
#[test]
fn 报告api_findings槽位与字段面() {
    let bare = empty_report();
    let text = serde_json::to_string(&bare).expect("序列化失败");
    assert!(text.contains("\"apiFindings\":[]"), "空槽位显式 []：{text}");
    let back: ArchiDriftReport = serde_json::from_str(&text).expect("反序列化失败");
    assert!(back.api_findings.is_empty(), "空槽位往返为空");

    let keys: Vec<String> = serde_json::to_value(&bare)
        .expect("序列化失败")
        .as_object()
        .expect("对象")
        .keys()
        .cloned()
        .collect();
    assert_eq!(
        keys.len(),
        12,
        "顶层键集 12 键（三键离场：`mode` / `base` / `observations`）"
    );
    let api_position = keys
        .iter()
        .position(|key| key == "apiFindings")
        .expect("apiFindings 在案");
    let status_position = keys
        .iter()
        .position(|key| key == "status")
        .expect("status 在案");
    assert_eq!(
        status_position,
        keys.len() - 1,
        "status 恒为末字段（结论面收口）"
    );
    assert_eq!(
        api_position + 1,
        status_position,
        "apiFindings 紧邻 status（末位追加的槽位）"
    );
    for key in [
        "version",
        "timestamp",
        "root",
        "change",
        "modelHash",
        "model",
        "scan",
        "errors",
        "warnings",
        "suppressed",
        "apiFindings",
        "status",
    ] {
        assert!(keys.iter().any(|item| item == key), "既有键在案：{key}");
    }
}

/// 边界（AC-8）：`version` 可写 `3` / `2` / `0` / `u32::MAX` 四态往返；`version = 1` 的报告
/// 缺 `apiFindings` 时**反序列化失败**（零 `serde(default)`——消费方按版本分支，
/// MUST NOT 补默认值）。
#[test]
fn 报告版本档面与旧报告不兼容() {
    for version in [3_u32, 2, 0, u32::MAX] {
        let report = ArchiDriftReport {
            version,
            ..empty_report()
        };
        let back: ArchiDriftReport =
            serde_json::from_str(&serde_json::to_string(&report).expect("序列化失败"))
                .expect("反序列化失败");
        assert_eq!(back.version, version, "版本三态往返：{version}");
    }

    let mut value = serde_json::to_value(empty_report()).expect("序列化失败");
    value.as_object_mut().expect("对象").remove("apiFindings");
    value["version"] = serde_json::json!(1);
    let result = serde_json::from_value::<ArchiDriftReport>(value);
    assert!(
        result.is_err(),
        "version = 1 且缺 apiFindings 的报告 MUST 反序列化失败（零默认值补全）"
    );
}

/// 边界（D18）：`occurrences` 复用 `ArchiDriftOccurrence`（与 `ArchiDriftEntry.occurrences`
/// 同一类型，可互相赋值）；`line = 0` / `u32::MAX` 往返不溢出；1000 条 occurrence 往返
/// 长度不变。
#[test]
fn 契约判据occurrences复用既有形状() {
    let occurrence = ArchiDriftOccurrence {
        file: "src/a.ts".to_owned(),
        line: 0,
        specifier: None,
        type_only: true,
    };
    let as_entry: ArchiDriftEntry = ArchiDriftEntry {
        kind: ArchiDriftKind::UndeclaredDependency,
        from: None,
        to: None,
        message: "同形状".to_owned(),
        occurrences: vec![occurrence.clone()],
    };
    let as_finding: ArchiApiFinding = ArchiApiFinding {
        occurrences: vec![occurrence],
        ..api_finding()
    };
    assert_eq!(
        as_entry.occurrences[0], as_finding.occurrences[0],
        "两结构共用同一 occurrence 类型"
    );

    for line in [0_u32, u32::MAX] {
        let finding = ArchiApiFinding {
            occurrences: vec![ArchiDriftOccurrence {
                line,
                ..api_finding().occurrences[0].clone()
            }],
            ..api_finding()
        };
        let back: ArchiApiFinding =
            serde_json::from_str(&serde_json::to_string(&finding).expect("序列化失败"))
                .expect("反序列化失败");
        assert_eq!(back.occurrences[0].line, line, "line 边界往返：{line}");
    }

    let many = ArchiApiFinding {
        occurrences: (0..1000)
            .map(|index| ArchiDriftOccurrence {
                file: format!("src/f{index}.ts"),
                line: index,
                specifier: None,
                type_only: false,
            })
            .collect(),
        ..api_finding()
    };
    let back: ArchiApiFinding =
        serde_json::from_str(&serde_json::to_string(&many).expect("序列化失败"))
            .expect("反序列化失败");
    assert_eq!(back.occurrences.len(), 1000, "1000 条 occurrence 完整往返");
}

/// 边界（AC-8）：1000 条 `api_findings`（各 100 occurrence）往返长度不变；`message`
/// 超 1000 chars 且含 emoji / 换行 / NUL 转义 → 往返逐字相等；两次 `to_vec_pretty` 字节
/// 相等（无映射序漂移）。
#[test]
fn 契约判据规模与特殊字符() {
    let findings: Vec<ArchiApiFinding> = (0..1000)
        .map(|index| ArchiApiFinding {
            target: Some(format!("op{index}")),
            occurrences: (0..100)
                .map(|line| ArchiDriftOccurrence {
                    file: format!("src/f{index}.ts"),
                    line,
                    specifier: Some(format!("op{index}")),
                    type_only: line % 2 == 0,
                })
                .collect(),
            ..api_finding()
        })
        .collect();
    let report = ArchiDriftReport {
        api_findings: findings,
        ..empty_report()
    };
    let back: ArchiDriftReport =
        serde_json::from_str(&serde_json::to_string(&report).expect("序列化失败"))
            .expect("反序列化失败");
    assert_eq!(back.api_findings.len(), 1000, "1000 条条目完整往返");
    assert_eq!(
        back.api_findings[999].occurrences.len(),
        100,
        "末端条目的 100 项 occurrence 完整"
    );

    let long = format!("{}\u{1F3AF}\n\u{0}", "长".repeat(1200));
    let finding = ArchiApiFinding {
        message: long.clone(),
        ..api_finding()
    };
    let back: ArchiApiFinding =
        serde_json::from_str(&serde_json::to_string(&finding).expect("序列化失败"))
            .expect("反序列化失败");
    assert_eq!(back.message, long, "超长 / 特殊字符文案逐字往返");

    let first = serde_json::to_vec_pretty(&report).expect("序列化失败");
    let second = serde_json::to_vec_pretty(&report).expect("序列化失败");
    assert_eq!(first, second, "两次 pretty 序列化字节相等");
}

/// 边界（源码自证）：`api_findings` 在结构体内位于 `suppressed` 与 `status` 之间、无 `#[serde(default)]`（旧报告不补默认值）、`category` 是开放值集
/// 字符串（无 `ALL`）、档位唯一来源是本文件的 `tier()`（`severity` / `drift_severity` 为
/// 两张薄壳）。
#[test]
fn 报告结构源码自证槽位形态() {
    let source = include_str!("report.rs");
    let struct_start = source
        .find("pub struct ArchiDriftReport {")
        .expect("报告结构在案");
    let body = &source[struct_start..];
    let body = &body[..body.find("\n}").expect("结构体收口")];

    let suppressed = body
        .find("pub suppressed:")
        .expect("suppressed 字段（api_findings 之前）");
    let slot = body.find("pub api_findings:").expect("api_findings 字段");
    let status = body.find("pub status:").expect("status 字段");
    assert!(
        suppressed < slot && slot < status,
        "api_findings 位于 suppressed 与 status 之间（status 收口）"
    );
    let field_count = body
        .lines()
        .filter(|line| line.trim_start().starts_with("pub ") && line.trim_end().ends_with(','))
        .count();
    assert_eq!(
        field_count, 12,
        "报告字段面 = 12 键（`mode` / `base` / `observations` 离场后：version / timestamp /          root / change / modelHash / model / scan / errors / warnings / suppressed /          apiFindings / status）"
    );

    let slot_block = &body[slot..status];
    assert!(
        !slot_block.contains("serde(default)"),
        "api_findings MUST NOT 带 serde(default)（旧报告按 version 分支，不补默认值）"
    );

    let category = source
        .find("pub category: String")
        .expect("category 为开放字符串");
    assert!(category > 0);
    assert!(
        !source.contains("impl ArchiApiFindingCategory"),
        "category 无封闭枚举（开放值集，无 ALL 常量）"
    );

    assert!(
        source.contains("fn tier(principle: Principle, element_has_code: bool)"),
        "档位唯一来源是 report.rs 的私有 tier()（两面各一张类别映射）"
    );
    assert!(
        !source.contains("GateTier::Strict => ApiFindingSeverity"),
        "判据档位与元素 gate 解耦（MUST NOT 由 GateTier 派生）"
    );
}

/// 正向（AC-8）：非空 `api_findings`（三判据 / 三种分类 / occurrences 逐项）经
/// `ArchiDriftReport` 序列化 → 反序列化逐字段相等；文本含 `"apiFindings":[` 且 `kind`
/// 与 `category` 双在（槽位进出线一致）。
#[test]
fn 报告非空api_findings往返() {
    let findings = vec![
        ArchiApiFinding {
            kind: ArchiApiFindingKind::ApiEntryMissing,
            category: "entry".to_owned(),
            element: Some("App.Backend.Infra.ArchiRuntime".to_owned()),
            target: None,
            message: "元素无实现入口".to_owned(),
            occurrences: Vec::new(),
            tier: ApiFindingSeverity::Warn,
        },
        ArchiApiFinding {
            kind: ArchiApiFindingKind::ApiRefMissing,
            category: "reexport".to_owned(),
            element: Some("App.Backend.Infra.ArchiRuntime".to_owned()),
            target: Some("App.Backend.Infra.ArchiRuntime".to_owned()),
            message: "透传键集不一致".to_owned(),
            occurrences: Vec::new(),
            tier: ApiFindingSeverity::Warn,
        },
        ArchiApiFinding {
            kind: ArchiApiFindingKind::ApiConstructorDeclared,
            category: "constructor".to_owned(),
            element: Some("App.Backend.Infra.ArchiRuntime".to_owned()),
            target: Some("new".to_owned()),
            message: "契约声明了构造器".to_owned(),
            occurrences: vec![ArchiDriftOccurrence {
                file: "Infra/App.Backend.Infra.ArchiRuntime.md".to_owned(),
                line: 3,
                specifier: Some("new".to_owned()),
                type_only: false,
            }],
            tier: ApiFindingSeverity::Warn,
        },
    ];
    let report = ArchiDriftReport {
        api_findings: findings,
        ..empty_report()
    };
    let text = serde_json::to_string(&report).expect("序列化失败");
    assert!(text.contains("\"apiFindings\":["), "非空槽位线形：{text}");
    assert!(
        text.contains("\"kind\":\"apiConstructorDeclared\"")
            && text.contains("\"category\":\"constructor\""),
        "非空条目 kind 与 category 双在：{text}"
    );
    let back: ArchiDriftReport = serde_json::from_str(&text).expect("反序列化失败");
    assert_eq!(back, report, "非空槽位逐字段往返相等");
    assert_eq!(back.api_findings.len(), 3, "三条条目完整往返");
    assert_eq!(
        back.api_findings[2].occurrences.len(),
        1,
        "op 级条目的 occurrences 逐项保留"
    );

    // 逐条两种线面：`element` / `target` 的 Some / None 两态均不省略字段
    for finding in &back.api_findings {
        let value = serde_json::to_value(finding).expect("序列化失败");
        let object = value.as_object().expect("对象");
        assert_eq!(object.len(), 6, "六字段面：{value}");
        for key in [
            "kind",
            "category",
            "element",
            "target",
            "message",
            "occurrences",
        ] {
            assert!(object.contains_key(key), "键 {key} 不被省略：{value}");
        }
    }
}

/// 边界：报告顶层字段序（`version` 起、`status` 收口）与嵌套键面——同形态报告序列化后
/// 逐键对读结构体声明序（`mode` / `base` / `observations` 三键已在 `version = 4` 净删除，
/// MUST NOT 复活）。
#[test]
fn 报告顶层字段序与嵌套键面() {
    let value = serde_json::to_value(empty_report()).expect("序列化失败");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();

    let expected = [
        "version",
        "timestamp",
        "root",
        "change",
        "modelHash",
        "model",
        "scan",
        "errors",
        "warnings",
        "suppressed",
        "apiFindings",
        "status",
    ];
    for (index, key) in expected.iter().enumerate() {
        assert_eq!(keys[index], *key, "顶层字段第 {index} 位逐字不变");
    }
    assert_eq!(keys.len(), expected.len(), "顶层恰十二键");
    assert_eq!(
        keys[keys.len() - 1],
        "status",
        "status 收口于末位（结论面单点）"
    );
    assert_eq!(
        value["version"],
        serde_json::json!(REPORT_VERSION),
        "线面版本随 REPORT_VERSION"
    );
    assert_eq!(
        value["apiFindings"],
        serde_json::json!([]),
        "无契约面 ⇒ 空数组（不是省略字段）"
    );
    for gone in ["mode", "base", "observations"] {
        assert!(
            !value.as_object().expect("对象").contains_key(gone),
            "退役键 MUST NOT 复活：{gone}"
        );
    }

    // 嵌套字段面：扫描段逐键在案（`mode` / `changedFiles` 已净删除）
    let scan_keys: Vec<&str> = value["scan"]
        .as_object()
        .expect("扫描段对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        scan_keys,
        vec![
            "scannedFiles",
            "excluded",
            "unmatchedFiles",
            "matched",
            "unresolved"
        ],
        "扫描段五键"
    );
    for key in ["errors", "warnings", "suppressed"] {
        assert_eq!(value[key], serde_json::json!([]), "{key} 为空数组");
    }
}

// ---------------------------------------------------------------------------
// 本变更：`version = 5` 的线形与 `status` 五值（回归登记 + 新增口径）
// ---------------------------------------------------------------------------

/// 正向：`version = 5` 的报告往返后仍 5，且为 `number` 类型（非字符串）；`api_findings`
/// 槽位形状不变（空数组恰 `[]`、非空逐项六字段 camelCase）。
#[test]
fn 版本4线形与api_findings槽位() {
    let report = empty_report();
    assert_eq!(report.version, 5, "夹具版本 = REPORT_VERSION（version 5）");
    let value = serde_json::to_value(&report).expect("序列化失败");
    assert!(
        value["version"].is_number(),
        "version 为 number（非字符串）：{:?}",
        value["version"]
    );
    assert_eq!(
        value["version"],
        serde_json::json!(REPORT_VERSION),
        "版本随 REPORT_VERSION"
    );
    assert_eq!(
        value["apiFindings"],
        serde_json::json!([]),
        "空槽位恰 []（非 null）"
    );

    let filled = ArchiDriftReport {
        api_findings: vec![ArchiApiFinding {
            kind: ArchiApiFindingKind::ApiRelationMismatch,
            category: "relation".to_owned(),
            element: Some("App.Core.Alpha".to_owned()),
            target: None,
            message: "关系名字与目标导出面不一致".to_owned(),
            occurrences: Vec::new(),
            tier: ApiFindingSeverity::Warn,
        }],
        ..empty_report()
    };
    let filled_value = serde_json::to_value(&filled).expect("序列化失败");
    let entry = &filled_value["apiFindings"][0];
    let keys: Vec<&str> = entry
        .as_object()
        .expect("条目为对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec![
            "kind",
            "category",
            "element",
            "target",
            "message",
            "occurrences"
        ],
        "六字段声明序（camelCase）"
    );
    assert_eq!(entry["target"], serde_json::json!(null), "target 可为 null");
    assert_eq!(entry["element"], serde_json::json!("App.Core.Alpha"));

    let back: ArchiDriftReport = serde_json::from_value(filled_value).expect("反序列化失败");
    assert_eq!(back, filled, "往返逐字段相等");
}

/// 边界（AC-6 / 回归登记）：`ArchiCheckStatus::ALL` 长度 5、`as_str` 逐值不变；词汇外
/// 单数形态 `"warning"` → `Err`（零宽松归一）。
#[test]
fn 状态词五值线形不变() {
    let values: Vec<&str> = ArchiCheckStatus::ALL
        .iter()
        .map(|status| status.as_str())
        .collect();
    assert_eq!(values.len(), 5, "五值");
    assert_eq!(
        values,
        vec!["clean", "errors", "warnings", "noChanges", "skipped"],
        "词序与词形逐字不变（ALL 声明序）"
    );
    for status in ArchiCheckStatus::ALL {
        let back: ArchiCheckStatus =
            serde_json::from_value(serde_json::json!(status.as_str())).expect("往返失败");
        assert_eq!(back, status, "逐值往返");
    }
    assert!(
        serde_json::from_value::<ArchiCheckStatus>(serde_json::json!("warning")).is_err(),
        "词汇外单数形态 → Err（零宽松归一）"
    );
}

// ===========================================================================
// 门禁布尔：`has_error_tier` 与 `ArchiDriftReport::passed`
//
// 分工单点：`has_error_tier` 只看档位（把「纳管筛选」留给 `api::gating_findings`），
// `passed` 是门禁布尔的唯一来源（errors 空 ∧ structuralErrors 空 ∧ 无 error 档）。
// ===========================================================================

use super::report::has_error_tier;

/// 构造一条指定 kind 的判据（`element` 可选）：`tier` 由
/// [`super::report::severity`] 在构造期算出（与 `api::check` 同一条路径——夹具不得手搓
/// 档位，否则门禁布尔用例会与实现分叉）。
fn finding_of(kind: ArchiApiFindingKind, element: Option<&str>) -> ArchiApiFinding {
    ArchiApiFinding {
        kind,
        category: crate::api::check::category_of(kind).to_owned(),
        element: element.map(str::to_owned),
        target: None,
        message: "门禁布尔夹具".to_owned(),
        occurrences: Vec::new(),
        tier: super::report::severity(kind, true),
    }
}

/// 正向 / 边界：含任一 `error` 档 → `true`；仅 `warn` / 仅 `off` / 空切片 → `false`；
/// 重复条目与混合切片不改变结论。
#[test]
fn has_error_tier只看档位() {
    assert!(
        has_error_tier(&[finding_of(ArchiApiFindingKind::ApiMissing, Some("App.A"))]),
        "error 档一条即真"
    );
    assert!(
        !has_error_tier(&[
            finding_of(ArchiApiFindingKind::DocMissing, Some("App.A")),
            finding_of(ArchiApiFindingKind::ApiEntryMissing, Some("App.B")),
        ]),
        "仅 warn 档 ⇒ 假"
    );
    assert!(
        !has_error_tier(&[finding_of(ArchiApiFindingKind::ApiUndeclared, None)]),
        "P2 恒 warn ⇒ 假"
    );
    // 反证「按 kind 重算」：kind 是 P3 但进程内档位为 `warn` ⇒ 念 `tier` 而非 `kind`
    let mut downgraded = finding_of(ArchiApiFindingKind::ApiMissing, Some("App.A"));
    downgraded.tier = ApiFindingSeverity::Warn;
    assert!(
        !has_error_tier(&[downgraded]),
        "kind = apiMissing 但 tier = warn ⇒ 假（读字段不读 kind）"
    );
    let mut escalated = finding_of(ArchiApiFindingKind::DocMissing, Some("App.A"));
    escalated.tier = ApiFindingSeverity::Error;
    assert!(
        has_error_tier(&[escalated]),
        "kind = docMissing 但 tier = error ⇒ 真（读字段不读 kind）"
    );
    assert!(!has_error_tier(&[]), "空切片 ⇒ 假");
    assert!(
        has_error_tier(&[
            finding_of(ArchiApiFindingKind::DocMissing, Some("App.A")),
            finding_of(ArchiApiFindingKind::ApiMissing, Some("App.B")),
        ]),
        "warn + error 混合 ⇒ 真"
    );
    assert!(
        has_error_tier(&[
            finding_of(ArchiApiFindingKind::ApiMissing, Some("App.B")),
            finding_of(ArchiApiFindingKind::ApiMissing, Some("App.B")),
        ]),
        "重复条目仍为真且零 panic"
    );
    assert!(
        has_error_tier(&[finding_of(ArchiApiFindingKind::ApiRelationMismatch, None)]),
        "`element = None` 的 error 条目也算真（只看档位）"
    );
}

/// 正向：零 `errors` / 零 `structuralErrors` / 零 error 档 → `passed == true`（`warnings`
/// 非空、`apiFindings` 全 `warn` 仍为真）。
#[test]
fn passed零error即真() {
    let mut report = empty_report();
    assert!(report.passed(), "全空报告 ⇒ passed");

    report.warnings = vec![entry("App.A", "App.B")];
    report.api_findings = vec![
        finding_of(ArchiApiFindingKind::DocMissing, Some("App.A")),
        finding_of(ArchiApiFindingKind::ApiEntryMissing, Some("App.B")),
        finding_of(ArchiApiFindingKind::SchemaMissing, Some("App.C")),
    ];
    assert!(
        report.passed(),
        "warnings 非空 + apiFindings 全 warn ⇒ passed 仍真"
    );
}

/// 异常：`errors` 非空 / `structuralErrors` 非空 / error 档判据单独触发 → `passed == false`
/// （旧「`apiFindings` MUST NOT 影响 `passed`」语义反转）。
#[test]
fn passed三面各可阻断() {
    let mut errored = empty_report();
    errored.errors = vec![entry("App.A", "App.B")];
    assert!(!errored.passed(), "errors 非空 ⇒ false");

    let mut structural = empty_report();
    structural.model.structural_errors = vec![diagnostic()];
    assert!(!structural.passed(), "structuralErrors 非空 ⇒ false");

    let mut gated = empty_report();
    gated.api_findings = vec![finding_of(
        ArchiApiFindingKind::ApiRelationMismatch,
        Some("App.A"),
    )];
    gated.status = ArchiCheckStatus::Errors;
    assert!(
        !gated.passed(),
        "error 档判据单独触发 ⇒ false（旧语义反转）"
    );
}

/// 边界：43 条 `docMissing`（全 warn）在场 → `passed == true`；`api_findings` 空数组 →
/// `true`；`status` 与 `passed` 一致性锚（error 档单独触发 `errors` 态 ⇒ `passed == false`）。
#[test]
fn passed与status一致性锚() {
    let mut many_warn = empty_report();
    many_warn.api_findings = (0..43)
        .map(|index| {
            finding_of(
                ArchiApiFindingKind::DocMissing,
                Some(&format!("App.Core.E{index:02}")),
            )
        })
        .collect();
    many_warn.status = ArchiCheckStatus::Clean;
    assert!(
        many_warn.passed(),
        "43 条 warn 档判据不阻断门禁（存量入口文档债）"
    );

    let mut empty_findings = empty_report();
    empty_findings.api_findings = Vec::new();
    assert!(empty_findings.passed(), "空数组 ⇒ true");

    for (kind, expected_status) in [
        (ArchiApiFindingKind::ApiMissing, ArchiCheckStatus::Errors),
        (ArchiApiFindingKind::DocMissing, ArchiCheckStatus::Clean),
    ] {
        let mut report = empty_report();
        report.status = if expected_status == ArchiCheckStatus::Errors {
            ArchiCheckStatus::Errors
        } else {
            ArchiCheckStatus::Clean
        };
        report.api_findings = vec![finding_of(kind, Some("App.A"))];
        assert_eq!(report.status, expected_status, "{kind:?} 的 status 锚点");
        assert_eq!(
            report.status == ArchiCheckStatus::Errors,
            !report.passed(),
            "`status == errors ⟺ passed == false`（{kind:?}）"
        );
    }
}

/// 正向：本变更收缩后的十词线面（`doc` 组只剩 `docMissing`）两两不等、零驼峰外大小写
/// 变体。
#[test]
fn 三新词线面与唯一性() {
    let new_words = [(ArchiApiFindingKind::DocMissing, "docMissing")];
    for (kind, word) in new_words {
        assert_eq!(kind.as_str(), word, "{kind:?} 的线词");
        assert_eq!(
            serde_json::to_value(kind).expect("序列化失败"),
            serde_json::json!(word),
            "{word} 的 serde 线形与 as_str 一致"
        );
    }

    let mut words: Vec<&str> = ArchiApiFindingKind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .collect();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), 11, "十一词两两不等");

    for (severity, word) in [
        (ApiFindingSeverity::Warn, "warn"),
        (ApiFindingSeverity::Error, "error"),
    ] {
        assert_eq!(severity.as_str(), word, "{severity:?} 的线词");
        assert_eq!(word, word.to_lowercase(), "档位词全小写（零大小写变体）");
    }
    assert_eq!(ApiFindingSeverity::ALL.len(), 2, "档位二值（off 已退役）");
}

/// 边界：`REPORT_VERSION == 5`，`api_findings` 序列化键名仍为 `apiFindings`，报告字段面
/// 按新版本收口（三键净删除）。
#[test]
fn 报告版本与槽位键名() {
    assert_eq!(REPORT_VERSION, 5, "本变更报告版本 5");
    let text = serde_json::to_string(&empty_report()).expect("序列化失败");
    assert!(
        text.contains("\"apiFindings\":[]"),
        "槽位键名仍为 apiFindings：{text}"
    );
    let value: serde_json::Value = serde_json::from_str(&text).expect("反序列化失败");
    let keys: Vec<&str> = value
        .as_object()
        .expect("报告为对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec![
            "version",
            "timestamp",
            "root",
            "change",
            "modelHash",
            "model",
            "scan",
            "errors",
            "warnings",
            "suppressed",
            "apiFindings",
            "status",
        ],
        "报告字段面与序（version = 5）：{keys:?}"
    );
}

// ===========================================================================
// 名字级两桶的词汇面（`relation-api-dependency-check` / AC-4 / AC-6 / D8 / D18）
//
// 新增的只有「取值」：`undeclaredApi` 进漂移五值（置末），`unusedDeclaration` 是观察
// 二值里的既有位（本期开始产出）。条目 / 观察项 / 报告的字段集**零扩张**。
// ===========================================================================

/// 异常：漂移词汇封闭五值——近似串 / 大小写变体 / 空串 / 词表外 → 反序列化即错（零
/// 第六值）。
#[test]
fn 漂移词汇外反序列化即错() {
    for probe in ["undeclaredAPI", "UndeclaredApi", "", "other"] {
        let text = format!("\"{probe}\"");
        assert!(
            serde_json::from_str::<ArchiDriftKind>(&text).is_err(),
            "{probe:?} 不是合法漂移种类"
        );
    }
}

/// 正向：`undeclaredApi` 的条目键集与既有条目逐键相同（新增取值不扩字段，AC-6）。
#[test]
fn undeclared_api条目键集零扩张() {
    let subject = ArchiDriftEntry {
        kind: ArchiDriftKind::UndeclaredApi,
        from: Some("App.A".to_owned()),
        to: Some("App.B".to_owned()),
        message: "用了没声明".to_owned(),
        occurrences: vec![occurrence("src/a/x.ts", 3)],
    };
    let json = serde_json::to_value(&subject).expect("序列化失败");
    let mut keys: Vec<&str> = json
        .as_object()
        .expect("条目为对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        vec!["from", "kind", "message", "occurrences", "to"],
        "五字段逐键在案"
    );
    assert_eq!(json["kind"], "undeclaredApi", "线格式 camelCase");
    let back: ArchiDriftEntry = serde_json::from_value(json).expect("反序列化失败");
    assert_eq!(back, subject, "往返恒等");
}

/// 边界：`unusedDeclaration` 并进漂移组后线形往返一致、条目键集与既有条目逐键相同
/// （并入不扩字段）；并入值位置前移而新值仍置末——`ALL` 末四位是新增的四类判据。
#[test]
fn unused_declaration并入漂移组键集零扩张() {
    assert_eq!(
        ArchiDriftKind::ALL.len(),
        10,
        "漂移十值（观察桶并入两值 + 范围两判据 + 接口面无 path + 名字不可判）"
    );
    assert_eq!(
        ArchiDriftKind::ALL[6],
        ArchiDriftKind::SiblingOverlap,
        "第七位为同级范围重叠"
    );
    assert_eq!(
        ArchiDriftKind::ALL[7],
        ArchiDriftKind::AncestorContainment,
        "第八位为祖先范围不持有"
    );
    assert_eq!(
        ArchiDriftKind::ALL[8],
        ArchiDriftKind::ApiWithoutPath,
        "第九位为接口面无 path"
    );
    assert_eq!(
        ArchiDriftKind::ALL[9],
        ArchiDriftKind::GlobImport,
        "末位为名字不可判"
    );
    assert!(
        ArchiDriftKind::ALL.contains(&ArchiDriftKind::UnusedDeclaration),
        "并入值仍在册（位置前移不改变键集）"
    );
    let subject = ArchiDriftEntry {
        kind: ArchiDriftKind::UnusedDeclaration,
        from: Some("App.A".to_owned()),
        to: Some("App.B".to_owned()),
        message: "声明没用".to_owned(),
        occurrences: Vec::new(),
    };
    let json = serde_json::to_value(&subject).expect("序列化失败");
    let mut keys: Vec<&str> = json
        .as_object()
        .expect("条目为对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        vec!["from", "kind", "message", "occurrences", "to"],
        "五字段（与既有条目同形）"
    );
    assert_eq!(json["kind"], "unusedDeclaration");
    let back: ArchiDriftEntry = serde_json::from_value(json).expect("反序列化失败");
    assert_eq!(back, subject, "往返恒等");
}

/// 边界：报告版本常量与顶层字段序（`REPORT_VERSION == 5`）。
#[test]
fn 报告版本常量与字段序() {
    assert_eq!(REPORT_VERSION, 5, "本变更报告版本 5");
    assert_eq!(
        serde_json::to_value(full_report()).expect("序列化失败")["version"],
        5,
        "线面版本随常量"
    );
}

/// 组合（产出面源码自证）：`unusedDeclaration` 的装配只在 `drift::check` 一处产出，
/// 报告侧本模块零第二处。
#[test]
fn unused_declaration产出面单点() {
    let report_source = include_str!("report.rs");
    assert!(
        !report_source.contains("warnings.push"),
        "报告模块只定义词汇与报告结构，不装配产出"
    );
    let drift_source = include_str!("mod.rs");
    assert_eq!(
        drift_source
            .matches("ArchiDriftKind::UnusedDeclaration")
            .count(),
        4,
        "装配侧只在 drift::check 的 ①ᵃ 一段产出（查表 + 留痕 kind + 定级 + 落桶各一次提及）"
    );
}

// ===========================================================================
// 处置层（本变更）：`FixScope` / `FixTarget` / 两张薄壳 / 零线面锚
//
// 这三组的共同纪律：**处置层也是函数**——`FixScope` / `FixTarget` 是进程内派生态（零
// `Serialize` / 零 `specta::Type` / 零绑定 / 零报告 JSON 键），`as_str` 只服务人读与对拍，
// 取段判据在 `crates/infra/archi` 由 `layer()` 单点回答。
// ===========================================================================

/// 九值处置对象的线格式词清单（逐值对拍的期望表；长度即红灯）。
const FIX_SCOPE_WORDS: [&str; 9] = [
    "elementExists",
    "kind",
    "hierarchy",
    "relation",
    "relationApis",
    "path",
    "entry",
    "schema",
    "doc",
];

/// 取 `signature` 起的函数体原文（到首个行首 `}` 为止）。
fn body_of<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("缺少函数签名 `{signature}`"));
    let rest = &source[start..];
    let end = rest.find("\n}\n").map_or(rest.len(), |index| index + 1);
    &rest[..end]
}

/// 取 `header` 起的 impl 块原文（到首个行首 `}` 为止）——`impl FixScope` / `impl FixTarget`。
fn impl_slice<'a>(source: &'a str, header: &str) -> &'a str {
    let start = source
        .find(header)
        .unwrap_or_else(|| panic!("缺少 `{header}`"));
    let rest = &source[start..];
    let end = rest.find("\n}").map_or(rest.len(), |index| index);
    &rest[..end]
}

/// 递归收集 JSON 的键面（对象键入集，数组逐个下钻）。
fn json_keys(value: &serde_json::Value, out: &mut std::collections::BTreeSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, nested) in map {
                out.insert(key.clone());
                json_keys(nested, out);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                json_keys(item, out);
            }
        }
        _ => {}
    }
}

/// 枚举声明体里的变体数（跳过 `enum X {` 自身、doc 行与注释行）——`ALL` 长度断言的第二面。
fn enum_variant_count(source: &str, signature: &str) -> usize {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("缺少枚举 `{signature}`"));
    let rest = &source[start..];
    let end = rest.find("\n}").map_or(rest.len(), |index| index);
    rest[..end]
        .lines()
        .skip(1)
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.is_empty() && !trimmed.starts_with("//")
        })
        .count()
}
/// 正向（AC-5）：`FixScope::ALL` 恰九值、无重复，`as_str()` 逐值等于线格式词（`elementExists`
/// … `doc`）。
#[test]
fn 处置对象九值封闭与词面() {
    assert_eq!(FixScope::ALL.len(), 9, "恰九值");
    let words: Vec<&str> = FixScope::ALL.iter().map(|scope| scope.as_str()).collect();
    assert_eq!(words, FIX_SCOPE_WORDS.to_vec(), "逐值词面与声明序一致");

    let mut sorted = words.clone();
    sorted.sort();
    let mut deduped = sorted.clone();
    deduped.dedup();
    assert_eq!(deduped, sorted, "九值词两两不等（无重复值绕过长度断言）");
    assert!(
        words.iter().all(|word| !word.is_empty()),
        "九值词全非空：{words:?}"
    );
}

/// 异常（满员红灯）：`ALL.len()` 与枚举声明体的变体数相等——新增 / 删除变体而未同步 `ALL`
/// 即红。
#[test]
fn 处置对象满员红灯按声明体变体数() {
    let source = include_str!("../lib.i.rs");
    let declared = enum_variant_count(source, "pub enum FixScope {");
    assert_eq!(
        declared,
        FixScope::ALL.len(),
        "`ALL` 长度 == 枚举声明体变体数（新增变体未同步清单即红）"
    );
    assert_eq!(declared, 9, "九值封闭");
}

/// 边界（`FixTarget`）：恰二值、顺序 `[Topology, Registry]`（固定序即 `FIX_HINT` 的行序），
/// 两值线词为 `topology` / `registry` 且与九值词集零重名。
#[test]
fn 处置层二值固定序与词面() {
    assert_eq!(
        FixTarget::ALL,
        [FixTarget::Topology, FixTarget::Registry],
        "顺序即提示段的固定序（拓扑段在前）"
    );
    assert_eq!(FixTarget::ALL.len(), 2, "恰二值（无第三层、无退役 off 档）");
    let words: Vec<&str> = FixTarget::ALL
        .iter()
        .map(|target| target.as_str())
        .collect();
    assert_eq!(words, vec!["topology", "registry"], "二值线词");

    let scope_words: std::collections::BTreeSet<&str> =
        FixScope::ALL.iter().map(|scope| scope.as_str()).collect();
    for word in &words {
        assert!(!word.is_empty(), "层词非空");
        assert!(
            !scope_words.contains(word),
            "两层词面不混用（`{word}` 不出现在九值词集里）"
        );
    }

    let source = include_str!("report.rs");
    assert_eq!(
        enum_variant_count(source, "pub enum FixTarget {"),
        2,
        "声明体变体数与 `ALL` 同长"
    );
}

/// 正向（AC-5 两层）：`layer()` 四拓扑（`elementExists` / `kind` / `hierarchy` / `relation`）
/// × 五登记（`relationApis` / `path` / `entry` / `schema` / `doc`）；两层并集恰 `ALL`、交集空。
#[test]
fn 处置对象两层划分完备() {
    let topology = [
        FixScope::ElementExists,
        FixScope::Kind,
        FixScope::Hierarchy,
        FixScope::Relation,
    ];
    let registry = [
        FixScope::RelationApis,
        FixScope::Path,
        FixScope::Entry,
        FixScope::Schema,
        FixScope::Doc,
    ];
    for scope in topology {
        assert_eq!(
            scope.layer(),
            FixTarget::Topology,
            "拓扑层：{}",
            scope.as_str()
        );
    }
    for scope in registry {
        assert_eq!(
            scope.layer(),
            FixTarget::Registry,
            "登记层：{}",
            scope.as_str()
        );
    }
    assert_eq!(
        topology.len() + registry.len(),
        FixScope::ALL.len(),
        "9 = 4 + 5"
    );

    let mut union: Vec<FixScope> = topology.iter().chain(registry.iter()).copied().collect();
    union.sort_by(|left, right| left.as_str().cmp(right.as_str()));
    let mut all: Vec<FixScope> = FixScope::ALL.to_vec();
    all.sort_by(|left, right| left.as_str().cmp(right.as_str()));
    assert_eq!(union, all, "两层并集恰 `ALL`（划分完备）");

    let mut deduped = union.clone();
    deduped.dedup();
    assert_eq!(deduped.len(), union.len(), "两层交集为空（无值同时属两层）");
}

/// 正向（九行映射）：漂移判据 → `FixScope` 逐行对表。
#[test]
fn 漂移判据九行对表() {
    let table = [
        (ArchiDriftKind::UndeclaredDependency, FixScope::Relation),
        (ArchiDriftKind::UnfulfilledDeclaration, FixScope::Relation),
        (ArchiDriftKind::UnusedDeclaration, FixScope::RelationApis),
        (ArchiDriftKind::UndeclaredApi, FixScope::RelationApis),
        (ArchiDriftKind::PathNotFound, FixScope::Path),
        (ArchiDriftKind::NoPath, FixScope::Path),
        (ArchiDriftKind::SiblingOverlap, FixScope::Path),
        (ArchiDriftKind::AncestorContainment, FixScope::Path),
        (ArchiDriftKind::ApiWithoutPath, FixScope::Path),
        (ArchiDriftKind::GlobImport, FixScope::Relation),
    ];
    for (kind, scope) in table {
        assert_eq!(drift_fix_scope(kind), scope, "{kind:?} 的处置对象");
    }
    let covered: std::collections::BTreeSet<&str> =
        table.iter().map(|(kind, _)| kind.as_str()).collect();
    let all: std::collections::BTreeSet<&str> = ArchiDriftKind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .collect();
    assert_eq!(covered, all, "九行逐值在案（无遗漏 / 无多余）");
}

/// 正向（十一行映射）：契约判据 → `FixScope` 逐行对表。
#[test]
fn 契约判据十一行对表() {
    let table = [
        (ArchiApiFindingKind::ApiEntryMissing, FixScope::Entry),
        (ArchiApiFindingKind::ApiMissing, FixScope::Schema),
        (ArchiApiFindingKind::ApiUndeclared, FixScope::Schema),
        (
            ArchiApiFindingKind::ApiRelationMismatch,
            FixScope::RelationApis,
        ),
        (ArchiApiFindingKind::ApiUnexpected, FixScope::Schema),
        (ArchiApiFindingKind::ApiShadowing, FixScope::Schema),
        (ArchiApiFindingKind::ApiRefMissing, FixScope::Schema),
        (
            ArchiApiFindingKind::ApiConstructorDeclared,
            FixScope::Schema,
        ),
        (ArchiApiFindingKind::SchemaMissing, FixScope::Schema),
        (
            ArchiApiFindingKind::ApiNestedCrossCrate,
            FixScope::Hierarchy,
        ),
        (ArchiApiFindingKind::DocMissing, FixScope::Doc),
    ];
    for (kind, scope) in table {
        assert_eq!(api_fix_scope(kind), scope, "{kind:?} 的处置对象");
    }
    let covered: std::collections::BTreeSet<&str> =
        table.iter().map(|(kind, _)| kind.as_str()).collect();
    let all: std::collections::BTreeSet<&str> = ArchiApiFindingKind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .collect();
    assert_eq!(covered, all, "十一行逐值在案（无遗漏 / 无多余）");
}

/// 边界（按字段归属定档的两处对偶）：`unfulfilledDeclaration`（拓扑）与
/// `unusedDeclaration`（登记）是 P3 对偶却分属两层；`siblingOverlap`（登记 `path`）与
/// `apiEntryMissing`（登记 `entry`）同层。
#[test]
fn 处置对象按字段归属不按桶() {
    assert_eq!(
        drift_fix_scope(ArchiDriftKind::UnfulfilledDeclaration).layer(),
        FixTarget::Topology,
        "关系边本身只有拓扑能改"
    );
    assert_eq!(
        drift_fix_scope(ArchiDriftKind::UnusedDeclaration).layer(),
        FixTarget::Registry,
        "`apis` 名字集是登记字段"
    );
    assert_eq!(
        drift_fix_scope(ArchiDriftKind::SiblingOverlap).layer(),
        api_fix_scope(ArchiApiFindingKind::ApiEntryMissing).layer(),
        "`siblingOverlap` 与 `apiEntryMissing` 同属登记层（不因档位 / 桶不同而分叉）"
    );
    assert_eq!(
        drift_fix_scope(ArchiDriftKind::AncestorContainment),
        FixScope::Path,
        "子范围越界改的是 `path` 条目"
    );
    assert_eq!(
        api_fix_scope(ArchiApiFindingKind::ApiEntryMissing),
        FixScope::Entry,
        "缺入口改的是 `entry`"
    );
}

/// 异常（`match` 穷尽、零兜底臂）：两张映射与两张 `as_str` / `layer` 体内零 `_ =>`；
/// 臂数与枚举值数一致（新增 `kind` 即编译期红，删值即此断言红）。
#[test]
fn 处置层零兜底臂与臂数() {
    let source = include_str!("report.rs");

    let scope_impl = impl_slice(source, "impl FixScope {");
    assert!(
        !scope_impl.contains("_ =>"),
        "`as_str` / `layer` 零 `_ =>` 兜底臂"
    );
    assert_eq!(
        scope_impl.matches("=> \"").count(),
        9,
        "`as_str` 九臂各返回一个字面量"
    );
    for forbidden in ["format!", "to_owned", "String::from"] {
        assert!(
            !scope_impl.contains(forbidden),
            "`as_str` 零 `{forbidden}`（`&'static str` 字面量）"
        );
    }
    assert_eq!(
        scope_impl.matches("FixTarget::Topology").count(),
        1,
        "`layer` 的拓扑臂恰一处（四值合取）"
    );
    assert_eq!(
        scope_impl.matches("FixTarget::Registry").count(),
        1,
        "`layer` 的登记臂恰一处（五值合取）"
    );

    let target_impl = impl_slice(source, "impl FixTarget {");
    assert!(
        !target_impl.contains("_ =>"),
        "`FixTarget::as_str` 零 `_ =>` 兜底臂"
    );
    assert_eq!(
        target_impl.matches("=> \"").count(),
        2,
        "二臂各返回一个字面量"
    );

    let drift_map = body_of(source, "pub fn drift_fix_scope(");
    assert!(!drift_map.contains("_ =>"), "漂移映射零兜底臂");
    assert_eq!(
        drift_map.matches("ArchiDriftKind::").count(),
        ArchiDriftKind::ALL.len(),
        "八臂逐值（臂数 == 枚举值数）"
    );

    let api_map = body_of(source, "pub fn api_fix_scope(");
    assert!(!api_map.contains("_ =>"), "契约映射零兜底臂");
    assert_eq!(
        api_map.matches("ArchiApiFindingKind::").count(),
        ArchiApiFindingKind::ALL.len(),
        "十一臂逐值（臂数 == 枚举值数）"
    );
}

/// 异常（零线面四处）：`FixTarget` 的派生面恰 `Debug / Clone / Copy / PartialEq / Eq`；
/// `FixScope` 类型本体由契约 `$defs.FixScope` 生成（`report.rs` 只再导出并补进程内面、
/// 零手写 `pub enum`）；序列化报告后 JSON 文本里九值词与两层词零命中；
/// `src/types/generated/**` 零对应键。
#[test]
fn 处置层零线面四处() {
    let source = include_str!("report.rs");
    assert!(
        source.contains("#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum FixTarget {"),
        "FixTarget 的派生面恰五项（零 `Serialize` / 零 `Deserialize` / 零 `specta::Type`）"
    );
    assert!(
        !source.contains("pub enum FixScope {"),
        "FixScope 本体由契约 `$defs.FixScope` 生成（report.rs 只再导出 + 补进程内面）"
    );

    // 报告 JSON 的**键面**零扩张：`elementExists` / `relationApis` / `hierarchy` / `schema` /
    // `entry` / `doc` 与两层词都不得成为键。`kind` / `path` 是报告既有键（条目判据词、扫描面
    // 路径字段），不算泄漏证据，故不在此列
    let value = serde_json::to_value(full_report()).expect("序列化失败");
    let mut keys: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    json_keys(&value, &mut keys);
    for forbidden in [
        "elementExists",
        "relationApis",
        "hierarchy",
        "schema",
        "entry",
        "doc",
        "topology",
        "registry",
        "fixScope",
        "fixTarget",
    ] {
        assert!(
            !keys.contains(forbidden),
            "报告 JSON 键面零处置层词：{forbidden}"
        );
    }

    let generated = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(4)
        .expect("archi crate 应位于 packages/desktop 之下四层")
        .join("src/types/generated");
    let mut checked = 0_usize;
    for name in ["bindings.ts", "bindings.zod.ts", "bindings.zod.check.ts"] {
        let path = generated.join(name);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("读生成绑定失败：{}（{error}）", path.display()));
        for forbidden in ["FixScope", "FixTarget", "elementExists", "relationApis"] {
            assert!(
                !text.contains(forbidden),
                "{name} 零 {forbidden}（线面零新增）"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 3, "三份生成绑定逐份核对");
}

/// 边界（导出面）：两薄壳 `api_fix_scope` / `drift_fix_scope` 作为契约 op 的签名见证经
/// `lib.rs` 再导出（`super::…` 可解析）；`FixTarget` 仍不经 crate 根再导出、消费方按
/// `archi::drift::report` 路径导入；`FixTarget` 手写派生面逐字不变。
#[test]
fn 处置层导出面零新增() {
    let lib = include_str!("../lib.rs");
    let code: Vec<&str> = lib
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert!(
        code.iter()
            .any(|row| row.contains("api_fix_scope") && row.contains("drift_fix_scope")),
        "两薄壳经 `lib.rs` 再导出（生成签名见证 `super::drift_fix_scope` / `super::api_fix_scope` 的出口）"
    );
    assert!(
        !lib.contains("FixTarget"),
        "`FixTarget` 仍不经 crate 根再导出（消费方按 `archi::drift::report` 路径导入）"
    );
    let source = include_str!("report.rs");
    assert!(
        source.contains("#[derive(Debug, Clone, Copy, PartialEq, Eq)]\npub enum FixTarget {"),
        "`FixTarget` 的 `pub` + 五项派生逐字不变"
    );
    let runner = include_str!("../../../../infra/archi/src/runner.rs");
    assert!(
        runner.contains("use archi::drift::report::{api_fix_scope, drift_fix_scope, FixTarget}"),
        "消费方按 `archi::drift::report` 路径导入"
    );
}

/// 异常（零相位名）：两层词面与相位名集合（`plan` / `propose` / `apply` / `design` /
/// `implement` / `review`）零交集——处置层不回答「哪个相位能改」。
#[test]
fn 处置层零相位名() {
    let phases = ["plan", "propose", "apply", "design", "implement", "review"];
    let mut words: Vec<&str> = FixScope::ALL.iter().map(|scope| scope.as_str()).collect();
    words.extend(FixTarget::ALL.iter().map(|target| target.as_str()));
    for phase in phases {
        assert!(!words.contains(&phase), "处置层词面零相位名：{phase}");
    }
}

/// 异常（防回退）：两范围判据落 P2（`ImplementationUndeclared`）恒 `warn`，退役的
/// `AmbiguousOwner` 在档位函数体内零残留；档位仍只经 `tier(principle, fact)` 一处派生。
#[test]
fn 处置档位单点与范围判据同臂() {
    let source = include_str!("report.rs");
    let body = body_of(
        source,
        "pub fn drift_severity(kind: ArchiDriftKind, element_has_code: bool) -> ApiFindingSeverity {",
    );
    assert_eq!(
        body.matches("AmbiguousOwner").count(),
        0,
        "退役判据零残留（净删除，不是改名迁入）"
    );
    let p2_arm = body
        .lines()
        .position(|line| line.contains("Principle::ImplementationUndeclared"))
        .expect("P2 臂在案");
    let arm: Vec<&str> = body.lines().collect();
    let window = arm[p2_arm.saturating_sub(4)..=p2_arm].join(
        "
",
    );
    for needle in ["SiblingOverlap", "AncestorContainment"] {
        assert!(
            window.contains(needle),
            "`{needle}` 落 P2 臂（与 `UndeclaredDependency` 同族）：{window}"
        );
    }
    assert_eq!(
        source.matches("tier(principle, element_has_code)").count(),
        2,
        "档位仍只经 `tier()` 一处派生（两张薄壳各一次）"
    );
}

// ---------------------------------------------------------------------------
// 本变更（AC-4）：`suppressed[]` 五键换面 · 报告版本 5 · 删除面
// ---------------------------------------------------------------------------

/// 修改（AC-4）：`suppressed[]` 两形态往返——单元素锚点（`from` / `to` 为 `null`）与
/// 成对锚点（`element` 为 `null`）；JSON 键集恰五键（`Option` 不 `skip_serializing_if`，
/// `null` 照出），零 `via` / `file` / `line` 键。
#[test]
fn 抑制条目五键形状与两形态往返() {
    let single = ArchiDriftSuppressedEntry {
        kind: "apiWithoutPath".to_owned(),
        element: Some("App.Ghost".to_owned()),
        from: None,
        to: None,
        reason: "存量".to_owned(),
    };
    let pair = ArchiDriftSuppressedEntry {
        kind: "undeclaredDependency".to_owned(),
        element: None,
        from: Some("App.Auth".to_owned()),
        to: Some("App.Billing".to_owned()),
        reason: "迁移期".to_owned(),
    };

    for (entry, expected) in [
        (&single, ["apiWithoutPath", "App.Ghost", "", "", "存量"]),
        (
            &pair,
            [
                "undeclaredDependency",
                "",
                "App.Auth",
                "App.Billing",
                "迁移期",
            ],
        ),
    ] {
        let text = serde_json::to_string(entry).expect("序列化失败");
        let value: serde_json::Value = serde_json::from_str(&text).expect("反序列化失败");
        let object = value.as_object().expect("条目为对象");
        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec!["element", "from", "kind", "reason", "to"],
            "键集恰五键：{text}"
        );
        assert_eq!(object["kind"], serde_json::json!(expected[0]), "kind 值");
        assert_eq!(
            object["element"],
            if expected[1].is_empty() {
                serde_json::json!(null)
            } else {
                serde_json::json!(expected[1])
            },
            "element 值（缺失即 null 照出）"
        );
        assert_eq!(
            object["from"],
            if expected[2].is_empty() {
                serde_json::json!(null)
            } else {
                serde_json::json!(expected[2])
            },
            "from 值"
        );
        assert_eq!(
            object["to"],
            if expected[3].is_empty() {
                serde_json::json!(null)
            } else {
                serde_json::json!(expected[3])
            },
            "to 值"
        );
        assert_eq!(
            object["reason"],
            serde_json::json!(expected[4]),
            "reason 值"
        );
        for banned in ["via", "file", "line"] {
            assert!(!object.contains_key(banned), "零 `{banned}` 键：{text}");
        }

        let back: ArchiDriftSuppressedEntry = serde_json::from_str(&text).expect("反序列化失败");
        assert_eq!(&back, entry, "五键往返恒等");
    }
}

/// 修改（AC-4）：报告侧删除面与再导出锚——`ArchiDriftSuppressedEntry` 由契约 `$defs`
/// 生成（`report.rs` 只 `pub use`，手写 struct 删除）；`ArchiSuppressVia` 与内联豁免三
/// 件套在 core crate 源码零命中。
#[test]
fn 报告侧删除面与契约再导出锚() {
    let source = include_str!("report.rs");
    assert!(
        source.contains("ArchiApiFindingKind, ArchiDriftKind, ArchiDriftSuppressedEntry, FixScope"),
        "四型由契约生成物再导出（`pub use crate::{{…}}` 块）"
    );
    assert!(
        !source.contains("pub struct ArchiDriftSuppressedEntry"),
        "手写 suppressed 条目 struct 已删除"
    );
    for banned in [
        "ArchiSuppressVia",
        "INLINE_IGNORE_PREFIX",
        "inline_ignore",
        "PathRule",
        "PathRules",
    ] {
        assert!(!source.contains(banned), "report.rs 零命中：{banned}");
    }
    for (label, text) in [
        ("core/archi/src/lib.rs", include_str!("../lib.rs")),
        ("core/archi/src/lib.i.rs", include_str!("../lib.i.rs")),
        ("drift/mod.rs", include_str!("mod.rs")),
    ] {
        assert!(
            !text.contains("ArchiSuppressVia"),
            "{label} 零命中 ArchiSuppressVia"
        );
    }
}

/// 修改（AC-4）：`REPORT_VERSION = 5` 单点与 doc 兼容说明——`version = 5` 兼容句在案、
/// 常量恰一处、零按版本分支的 `match`。
#[test]
fn 版本五源码与兼容说明() {
    assert_eq!(REPORT_VERSION, 5, "报告结构版本号 = 5");
    let source = include_str!("report.rs");
    assert_eq!(
        source
            .matches("pub(crate) const REPORT_VERSION: u32 = 5;")
            .count(),
        1,
        "版本常量单点恰一处且为 5"
    );
    assert!(
        source.contains("**`version = 5`**"),
        "版本 doc 写出 version = 5 的兼容说明"
    );
    assert!(
        source.contains("MUST NOT 回放") && source.contains("MUST NOT 补默认值"),
        "兼容说明写明旧报告不回放、不补默认值"
    );
    assert!(
        !source.contains("match self.version") && !source.contains("match version"),
        "零 match on version 分支（消费方只读本次报告）"
    );
}

/// 回归（AC-4）：21 值 = 两组 `ALL` 之并（10 + 11）、无重名；`DiagnosticKind` 十一值
/// 不进 `checks` 词表；两组词汇类型本体（`lib.i.rs` 生成枚举）零改动。
#[test]
fn 二十一词表并集与两ALL零改动() {
    let drift: Vec<String> = ArchiDriftKind::ALL
        .iter()
        .map(|kind| kind.as_str().to_owned())
        .collect();
    let api: Vec<String> = ArchiApiFindingKind::ALL
        .iter()
        .map(|kind| kind.as_str().to_owned())
        .collect();
    assert_eq!(drift.len(), 10, "漂移词表十值");
    assert_eq!(api.len(), 11, "契约词表十一值");
    let mut union: Vec<String> = drift.clone();
    union.extend(api.clone());
    let unique: std::collections::BTreeSet<&str> = union.iter().map(String::as_str).collect();
    assert_eq!(unique.len(), 21, "21 = 10 + 11，无重名");

    for kind in DiagnosticKind::ALL {
        let word = kind.as_str();
        assert!(
            !unique.contains(word),
            "DiagnosticKind 值 {word} 不进 checks 词表"
        );
    }
    assert_eq!(DiagnosticKind::ALL.len(), 11, "结构诊断词表十一值零改动");
}

/// 修改（AC-5）：`ArchiApiFindingKind::ApiRefMissing` 的 doc 句补射程句（`properties`
/// 层外部 op 指针 + 目标类别须 Function）；词面 `as_str`、档位 `severity`、桶、
/// `ALL: [Self; 11]` 逐字不变。
#[test]
fn ApiRefMissing文档句补射程句词面零改动() {
    let source = include_str!("report.rs");
    let generated = include_str!("../lib.i.rs");
    let sentence = "跨模块 `$ref` 目标缺失 / 未 declared / 跨 crate / 指向祖先 / 未导出；\
                    射程含 `properties` 层外部 op 指针且目标类别须 Function";
    assert!(
        generated.contains(sentence),
        "`lib.i.rs` 的 `ApiRefMissing` doc 句含射程句（与 schema description 同文）：{sentence}"
    );

    assert_eq!(
        ArchiApiFindingKind::ApiRefMissing.as_str(),
        "apiRefMissing",
        "线词逐字不变"
    );
    assert_eq!(
        severity(ArchiApiFindingKind::ApiRefMissing, true),
        ApiFindingSeverity::Error,
        "档位不变（P1 恒 error）"
    );
    assert_eq!(
        ArchiApiFindingKind::ALL.len(),
        11,
        "`ALL: [Self; 11]` 逐字不变"
    );
    assert!(
        source.contains("pub const ALL: [ArchiApiFindingKind; 11]"),
        "`ALL` 声明仍写死十一项（长度锚逐字不变）"
    );
}
