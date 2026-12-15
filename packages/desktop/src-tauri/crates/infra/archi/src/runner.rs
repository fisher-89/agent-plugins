//! 执行体两条：[`ArchiCheckRunner`]（门禁判定——调判定 → 落盘 → 派生 outcome）与
//! [`ArtifactGenerateRunner`]（契约生成——渲染 → 写盘的薄委托，两个既有单点零副本）。
//!
//! `passed` / 摘要 / 违例明细 / 固定处置提示**全部在本 runner 侧装配**（walker 只
//! 认 `passed` / `diagnostics` / `fault`，不引入任何 `archi` 词汇）；文本上限复用
//! `orchestration::verdict::MAX_REPORT_CHARS`（零新常量）。
//!
//! **零进程** ⇒ 生产路径 `fault` 恒 `None`（字段保留以与既有三 outcome 同形）；
//! 报告写盘失败 MUST NOT 返回 `Err`（降级 `report_ref = None` 并保留结论）。

use std::path::Path;

use archi::drift::report::{api_fix_scope, drift_fix_scope, FixTarget};
use archi::drift::{check, ArchiCheckStatus, ArchiDriftReport, CheckError};
use foundation::cancel::CancelFlag;
use foundation::layout::{change_reports, ReportSlot};
use orchestration::port::{
    ArchiCheckOutcome, ArchiCheckRunner, ArtifactGenerateOutcome, ArtifactGenerateRunner,
    BoxToolFuture, RunFault, ToolStepOutput,
};
use orchestration::verdict::MAX_REPORT_CHARS;

use crate::report::write_report;
use crate::LocalArchiCheck;

/// 失败态处置提示（**单常量两段可选句**，各占一行；取舍见 [`fix_hint`]）。
///
/// 两段的段名与 `archi::drift::report` 的**两层**对齐（拓扑层在前、登记层在后）：拓扑层
/// （`elementExists` / `kind` / `hierarchy` / `relation`）只有 `proposal` 能补；登记层
/// （`relationApis` / `path` / `entry` / `schema` / `doc`）改登记字段或补资产。MUST NOT
/// 拆成两个常量、MUST NOT 在 `prompts/` 静态角色 md 里另存第二份副本。
const FIX_HINT: &str = "拓扑类（缺元素 / 缺边 / kind 错）：先按模型改代码；若真实设计如此，应回 proposal 补拓扑声明，MUST NOT 在此处硬改代码消违例\n登记类（entry / path / apis / types / schema / doc）：改登记字段或补资产（本相位可写）；MUST NOT 改拓扑来迁就实现";

/// 截断留痕尾注。
const TRUNCATED: &str = "…（已截断，全量见报告文件）";

impl LocalArchiCheck {
    /// 时间戳 → 文件名主干：只保留 ASCII 数字与 `T` / `Z`（`2026-10-20T08:31:12Z` →
    /// `20261020T083112Z`；冒号在 Windows 文件名上非法）。空输入退化为 `report`。
    pub fn file_stem(timestamp: &str) -> String {
        let stem: String = timestamp
            .chars()
            .filter(|character| {
                character.is_ascii_digit() || *character == 'T' || *character == 'Z'
            })
            .collect();
        if stem.is_empty() {
            "report".to_owned()
        } else {
            stem
        }
    }
}

impl Default for LocalArchiCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl ArchiCheckRunner for LocalArchiCheck {
    fn run(&self, root: &str, name: &str, cancel: CancelFlag) -> BoxToolFuture {
        let root = root.to_owned();
        let name = name.to_owned();
        Box::pin(async move {
            let root_path = Path::new(&root);
            let report_dir = change_reports(root_path, &name, ReportSlot::Archi)
                .to_string_lossy()
                .into_owned();
            // 判定恒全仓、零 vcs：入参只有根 / 变更名 / 取消信号
            let outcome = check(archi::drift::CheckInput {
                root: root_path,
                change: Some(&name),
                cancel,
            });
            let report = match outcome {
                Ok(report) => report,
                // 取消 MUST NOT 以 `Err` 表达（检查本身毫秒级，取消只在扫描长尾
                // 命中）——正常返回并落 `fault`
                Err(CheckError::Stopped) => {
                    return Ok(ToolStepOutput::ArchiCheck(ArchiCheckOutcome {
                        passed: false,
                        diagnostics: CheckError::Stopped.message(),
                        fault: Some(RunFault::Stopped),
                        report_dir,
                        report_ref: None,
                    }));
                }
                // 输入资产语法错：转成失败结论（可进反馈边修复，MUST NOT 以 `Err`
                // 中断步骤）；不落报告（报告结构无承载位）
                Err(CheckError::Syntax(message)) => {
                    return Ok(ToolStepOutput::ArchiCheck(ArchiCheckOutcome {
                        passed: false,
                        diagnostics: message,
                        fault: None,
                        report_dir,
                        report_ref: None,
                    }));
                }
                // 配置语义非法 / 扫描硬失败：停给用户（不产出部分结论）
                Err(error) => return Err(error.message()),
            };
            // 报告落盘失败降级 `None`（审计面失败不阻断结论，主流程不中断）
            let report_ref = write_report(root_path, &name, &report).ok();
            let passed = report.passed();
            let diagnostics = compose_text(&report, report_ref.as_deref());
            Ok(ToolStepOutput::ArchiCheck(ArchiCheckOutcome {
                passed,
                diagnostics,
                fault: None,
                report_dir,
                report_ref,
            }))
        })
    }
}

/// 契约生成 runner 的载体（写盘动作的执行体；零字段名义类型，`LocalArchiCheck`
/// 同形制）。实现只用既有单点，本类型不持任何状态。
pub struct LocalArtifactGenerate;

impl LocalArtifactGenerate {
    /// 构造器（零字段）。
    pub fn new() -> Self {
        Self
    }
}

impl Default for LocalArtifactGenerate {
    fn default() -> Self {
        Self::new()
    }
}

/// 契约生成 runner：渲染 → 写盘的**薄委托**（两个既有单点，零第二份实现）。
///
/// 失败面折叠：渲染 `Err`（坏模型 / 读盘失败）与写盘 `Err`（写闸越根 / IO 失败）各
/// 折叠成一条 `diagnostics` 串——非空即走定向反馈边（该相位能自修的事 MUST NOT 表达
/// 成 `Err`，那会直达 `Terminal` 判成环境不可达）。`fault` 只由取消置位产生。
impl ArtifactGenerateRunner for LocalArtifactGenerate {
    fn run(&self, root: &str, cancel: CancelFlag) -> BoxToolFuture {
        let root = root.to_owned();
        Box::pin(async move {
            let root_path = Path::new(&root);
            // 渲染前先判一次取消：整轮生成可能覆盖大量文件，没人看结果时不必写盘
            if cancel.is_set() {
                return Ok(ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome {
                    written: Vec::new(),
                    unchanged: Vec::new(),
                    diagnostics: Vec::new(),
                    fault: Some(RunFault::Stopped),
                }));
            }
            let files = match archi::workspace_render(root_path) {
                Ok(files) => files,
                Err(error) => {
                    return Ok(ToolStepOutput::ApiGenerate(failed(vec![error.message()])))
                }
            };
            // 写盘前再判一次：渲染是纯读、可能耗时（模型 + 契约装载）
            if cancel.is_set() {
                return Ok(ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome {
                    written: Vec::new(),
                    unchanged: Vec::new(),
                    diagnostics: Vec::new(),
                    fault: Some(RunFault::Stopped),
                }));
            }
            match crate::api_artifacts::write_artifacts(root_path, &files) {
                Ok(outcome) => Ok(ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome {
                    written: outcome.written,
                    unchanged: outcome.unchanged,
                    diagnostics: Vec::new(),
                    fault: None,
                })),
                Err(error) => Ok(ToolStepOutput::ApiGenerate(failed(vec![error]))),
            }
        })
    }
}

/// 失败载荷（诊断非空即走反馈边；零产出是成功，不是失败）。
fn failed(diagnostics: Vec<String>) -> ArtifactGenerateOutcome {
    ArtifactGenerateOutcome {
        written: Vec::new(),
        unchanged: Vec::new(),
        diagnostics,
        fault: None,
    }
}

/// 诊断文本装配（有界：整体不超过 [`MAX_REPORT_CHARS`] 字符）：
///
/// - `skipped` → `未检查（无模型）`（逐字，**不附路径**——「没检查」MUST NOT 被读成
///   「检查过了没问题」）；
/// - `noChanges` → `未检查（无可判文件）`（逐字，不附路径）；
/// - `clean` → 通过摘要（状态 / 扫描文件数）+ 报告路径；
/// - `warnings` → 通过摘要 + 逐条提示 + 报告路径 + 按命中类别取舍的处置提示；
/// - `errors` → 逐条违例（`from → to`、档位、出现次数、至多两处 `file:line`）+
///   单列结构错 + 按命中类别取舍的处置提示。
fn compose_text(report: &ArchiDriftReport, report_ref: Option<&str>) -> String {
    match report.status {
        ArchiCheckStatus::Skipped => "未检查（无模型）".to_owned(),
        ArchiCheckStatus::NoChanges => "未检查（无可判文件）".to_owned(),
        ArchiCheckStatus::Clean => {
            let mut text = format!(
                "架构检查通过（status=clean，零违例，扫描 {} 文件）",
                report.scan.scanned_files
            );
            text.push_str(&report_suffix(report_ref));
            clip(text)
        }
        ArchiCheckStatus::Warnings => {
            let mut text = format!(
                "架构检查通过（status=warnings，{} 条提示，扫描 {} 文件）",
                report.warnings.len(),
                report.scan.scanned_files
            );
            for warning in &report.warnings {
                text.push('\n');
                text.push_str(&entry_line(warning));
            }
            text.push_str(&report_suffix(report_ref));
            append_fix_hint(&mut text, report);
            clip(text)
        }
        ArchiCheckStatus::Errors => {
            let mut text = format!(
                "架构漂移门禁未通过（status=errors，{} 条违例，扫描 {} 文件）",
                report.errors.len(),
                report.scan.scanned_files
            );
            for error in &report.errors {
                text.push('\n');
                text.push_str(&entry_line(error));
            }
            if !report.model.structural_errors.is_empty() {
                text.push_str(&format!(
                    "\n模型结构错（共 {} 条，按模型修好模型文件本身）：",
                    report.model.structural_errors.len()
                ));
                for diagnostic in &report.model.structural_errors {
                    let mut line = format!(
                        "\n- {} @ {}",
                        diagnostic.kind.as_str(),
                        location(&diagnostic.file, diagnostic.line)
                    );
                    if diagnostic.kind == archi::DiagnosticKind::SyntaxError
                        && !diagnostic.message.is_empty()
                    {
                        line.push_str(&format!("：{}", diagnostic.message));
                    }
                    text.push_str(&line);
                }
            }
            text.push_str(&report_suffix(report_ref));
            append_fix_hint(&mut text, report);
            clip(text)
        }
    }
}

/// 末行处置提示的**取舍判据**：按报告里命中的判据**类别**派生的落点层取段（映射表单源
/// 在 `archi::drift::report`，本层零类别词表、零逐条分类）。
///
/// `FIX_HINT` 按行切段、按 [`FixTarget::ALL`] 的**固定序**（拓扑段在前、登记段在后）逐段
/// 判命中——两句皆缺（典型：仅模型结构错）即一条都不出现，结构错按既有「单列」形态呈现。
///
/// **MUST NOT 按报告的桶推断**：`pathNotFound` 只落 `warnings[]` 却属登记层，
/// `unfulfilledDeclaration` 与 `unusedDeclaration` 是 P3 对偶却分属两段——按桶取段会把
/// 「改 `path` / 改 `apis`」指成「回 proposal 补拓扑声明」。
fn fix_hint(report: &ArchiDriftReport) -> String {
    let segments: Vec<&str> = FIX_HINT.split('\n').collect();
    let mut lines: Vec<&str> = Vec::new();
    for (index, target) in FixTarget::ALL.into_iter().enumerate() {
        if !layer_hit(target, report) {
            continue;
        }
        if let Some(segment) = segments.get(index) {
            lines.push(segment);
        }
    }
    lines.join("\n")
}

/// 该落点层是否被报告里任一判据点名（三层条目各按自身的 `kind` 取 scope，任一等即命中）。
fn layer_hit(target: FixTarget, report: &ArchiDriftReport) -> bool {
    report
        .errors
        .iter()
        .chain(report.warnings.iter())
        .any(|entry| drift_fix_scope(entry.kind).layer() == target)
        || report
            .api_findings
            .iter()
            .any(|finding| api_fix_scope(finding.kind).layer() == target)
}

/// 追加末行提示（取舍后为空即不追加）。
fn append_fix_hint(text: &mut String, report: &ArchiDriftReport) {
    let hint = fix_hint(report);
    if hint.is_empty() {
        return;
    }
    text.push('\n');
    text.push_str(&hint);
}

/// 单条目摘要行（元素对 + 出现次数 + 至多两处 `file:line`）。
fn entry_line(entry: &archi::drift::ArchiDriftEntry) -> String {
    let pair = match (&entry.from, &entry.to) {
        (Some(from), Some(to)) => format!("{from} → {to}"),
        (Some(from), None) => from.clone(),
        _ => entry.kind.as_str().to_owned(),
    };
    let count = entry.occurrences.len();
    let mut line = format!(
        "- {} [{}] 命中 {} 处：{}",
        pair,
        entry.kind.as_str(),
        count,
        entry.message
    );
    for occurrence in entry.occurrences.iter().take(2) {
        line.push_str(&format!(
            " @ {}",
            location(&occurrence.file, occurrence.line)
        ));
    }
    if count > 2 {
        line.push_str(&format!(" … 另 {} 处", count - 2));
    }
    line
}

/// `file` / `file:line`（`line == 0` 表示位置未知）。
fn location(file: &str, line: u32) -> String {
    if line == 0 {
        file.to_owned()
    } else {
        format!("{file}:{line}")
    }
}

/// 报告路径尾注（`report_ref` 在位时追加；`skipped` / `noChanges` 不调用）。
fn report_suffix(report_ref: Option<&str>) -> String {
    match report_ref {
        Some(reference) => format!("；报告 {reference}"),
        None => String::new(),
    }
}

/// 文本截断至 [`MAX_REPORT_CHARS`] 字符（尾部留截断痕迹）。
fn clip(text: String) -> String {
    if text.chars().count() <= MAX_REPORT_CHARS {
        return text;
    }
    let keep = MAX_REPORT_CHARS.saturating_sub(TRUNCATED.chars().count());
    format!(
        "{}{}",
        text.chars().take(keep).collect::<String>(),
        TRUNCATED
    )
}
