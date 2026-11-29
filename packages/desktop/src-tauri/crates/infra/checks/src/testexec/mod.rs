mod detect;
mod report;
mod runner;
mod scope;

#[cfg(test)]
mod mod_test;
#[cfg(test)]
mod report_test;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use checks::aggregate::{build_summary_report, coverage_meets_thresholds};
use checks::model::{
    CaseSummary, Conclusion, CoverageBlock, CoverageThresholds, SubReport, SummaryReport,
    TestCaseResult, TestCaseStatus,
};
use checks::{check_integrity, diagnose_findings, is_reusable};
use config::TestSuite;
use foundation::cancel::CancelFlag;
use foundation::layout::ReportSlot;
use orchestration::port::{
    BoxToolFuture, OutputRefSink, RunFault, TestExecutionConclusion, TestExecutionOutcome,
    TestExecutionRunner, ToolStepOutput,
};
use time::OffsetDateTime;

use self::detect::TestPlan;

/// summary `command` 字段的桌面固定串（design 待决定稿——桌面 run 内无 CLI
/// 子命令面）。
const DESKTOP_COMMAND_LABEL: &str = "desktop change run: test-execution gate";

/// 诊断摘要单条截断上限（walker `diagnose_brief` 同口径）。
const FINDING_BRIEF_LIMIT: usize = 200;

/// 诊断摘要条数上限。
const FINDING_BRIEF_MAX_ITEMS: usize = 10;

/// 修复边明细单条错误消息截断上限（exec `ProcessOutput` 末尾行口径同量级
/// ——报告面归因原料收口）。
const DETAIL_MESSAGE_LIMIT: usize = 500;

/// 修复边明细单条堆栈截断上限（定位帧通常在前几行）。
const DETAIL_STACK_LIMIT: usize = 800;

/// 修复边明细每 suite 失败用例条数上限（超出记余量指向报告）。
const DETAIL_CASES_PER_SUITE_LIMIT: usize = 20;

/// 修复边明细总字符预算（chars 口径；超限截断尾注指向报告目录）。
const DETAIL_TOTAL_LIMIT: usize = 12000;

/// **跨 plan 总预算**（自本次执行开始时刻起算）：单 plan 的单次尝试预算
/// （`SUITE_COMMAND_TIMEOUT = 1200 s`）的两倍有余，当前形态（1 rust + 1 vite）
/// 实测最坏 ≈ 1575 s（含瞬态重试退避），留约 1.5 倍余量。与既有超时预算同性质
/// 的**代码常量**，MUST NOT 进 config schema；suite 数量增长时复核本值。
const TESTEXEC_TOTAL_BUDGET: Duration = Duration::from_secs(2400);

/// test-execution 进程执行器（无状态，组合根按需构造）。
pub struct ProcessTestExecution;

impl ProcessTestExecution {
    /// 构造（组合根装配）。
    pub fn new() -> Self {
        Self
    }
}

impl Default for ProcessTestExecution {
    fn default() -> Self {
        Self::new()
    }
}

impl TestExecutionRunner for ProcessTestExecution {
    fn run(
        &self,
        root: &str,
        change: &str,
        slot: ReportSlot,
        cancel: CancelFlag,
        on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        let root = root.to_owned();
        let change = change.to_owned();
        Box::pin(async move {
            execute(
                &root,
                &change,
                slot,
                cancel,
                TESTEXEC_TOTAL_BUDGET,
                on_output_ref,
            )
            .await
        })
    }
}

/// 一次 test-execution 执行全链。报告目录按槽位经 layout 单点派生（复用门
/// `read_existing_summary` / `load_disk_sub_reports` / `prune_roots` 消费本槽位
/// dir——跨树零复用与 baseline 树内 mtime 复用天然成立，判定逻辑零改动；仅上次
/// `conclusion = Pass` 且输入未变才复用，失败结果不缓存——下一轮必须重新执行）。
///
/// **`conclusion = Error` 的成因面收窄**为「结果工件解析失败 / harness 崩 / 框架
/// 探测失败」；超时与瞬态耗尽由 `fault`（`RunFault::Environment`）承载、取消由
/// `RunFault::Stopped` 承载，两者 MUST NOT 落 plan 级 `execution_error`（那会被
/// 当作被测代码问题而产生假失败归因），也不写 summary（半套报告不进复用门）。
///
/// **跨 plan 总预算**：进入每个 plan 之前判定一次 —— 超预算余下 plan MUST NOT
/// spawn，沿**既有** fault 路径收口（不写 summary、不跑诊断、不落报告文件，半套
/// 报告不进复用门；`report_dir` / `exec_id` 照旧回填）。已完成 plan 的结果随 fault
/// 收口一并丢弃（工件仍在报告树可人工回查）；既有 fault 不被预算文案覆盖
/// （`Stopped` 优先于 `Environment`）。
async fn execute(
    root: &str,
    change: &str,
    slot: ReportSlot,
    cancel: CancelFlag,
    total_budget: Duration,
    on_output_ref: Option<OutputRefSink>,
) -> Result<ToolStepOutput, String> {
    // `archi` 槽位归架构门禁 runner（checks 域零接受，文案与 static-check 同源）
    if slot == ReportSlot::Archi {
        return Err("archi 槽位归架构门禁 runner（checks 域不接受该槽位）".to_owned());
    }
    let started_at = OffsetDateTime::now_utc();
    // 跨 plan 总预算起点（与 `started_at` 同一次取时 / 同量级）
    let budget_started = Instant::now();
    let root_path = Path::new(root);
    let report = config::load(root_path);
    let suites = &report.config.tests;

    // ① detect（不支持框架显式 Err——不静默跳过不产部分结论）
    let plans = detect::detect_plans(root_path, suites)?;
    let reports_dir = foundation::layout::change_reports(root_path, change, slot);

    // 运行中记录链起点：**先建目录建空 .log，再上抛 exec_id**（父目录缺失会让前端
    // 订阅显式失败，运行中增量跟随因此失效）。位点选在 `detect` 成功之后——detect
    // 的显式 `Err`（不支持框架 / 声明冲突 / 空清单）零 spawn，不留孤儿空记录。
    //
    // 降级面：`begin` 失败（记录目录不可建）静默——记录面是**观测面**，MUST NOT
    // 因它阻断闸门主流程；缺席时 `outcome` / `fault_outcome` 以空串回填 `exec_id`
    //（与既有「落盘失败降级空串」口径零变）。故此处 `.ok()` 而非 `?`（design 口径
    //「记录面不阻断」；闸门结论与记录面可用性解耦）。
    let live = exec::LiveExec::begin(root_path, change, slot).ok();
    if let (Some(live), Some(on_ref)) = (live.as_ref(), on_output_ref.as_ref()) {
        on_ref.emit(live.exec_id());
    }

    // 覆盖率判定范围只服务 run 内 test-execution 相位（Test 槽位——
    // test-design 声明的被测模块）；initialize 基线检查（Baseline）与 archi
    // 槽位保持框架全域口径，基线语义不因 change 后期产物存在而改变。
    // 范围来源计入复用门输入新鲜度：改 test-design 必须重跑。
    let scope_path = (slot == ReportSlot::Test).then(|| scope::test_design_path(root_path, change));
    let coverage_scope = scope_path
        .as_deref()
        .map(scope::read_coverage_scope)
        .unwrap_or_default();

    // ② 完整性校验 + 复用门（既有 summary 在场、齐整、上次结论为 pass 且输入
    // 未变 → 复用零 spawn；fail / error 一律失效重跑——失败结果不缓存，下一轮
    // 必须重新执行；反馈边修复重入后 mtime 推进同样自动失效重跑）
    if let Some(existing) = read_existing_summary(&reports_dir) {
        let disk_reports = load_disk_sub_reports(&reports_dir, &existing);
        let plan_ids_match = plan_ids_match(&plans, &existing);
        let newest = newest_input_mtime_ms(
            &scan_roots(root_path, &plans, scope_path.as_deref()),
            &prune_roots(root_path, &reports_dir),
        );
        if plan_ids_match
            && check_integrity(&existing, &disk_reports).is_empty()
            && is_reusable(&existing, newest)
        {
            // 复用分支零 spawn：无本次捕获输出，record 落空 `.log`（引用每次新铸，
            // 记录单点面独立于复用门）
            return Ok(outcome(
                live.as_ref(),
                &existing,
                &disk_reports,
                &reports_dir,
                &[],
            ));
        }
    }

    // ③ 逐 suite 执行（模板展开 + spawn + 重试 + 归因 + 超时 + 工件解析；子报告
    // 随 suite 阈值组装）——各 suite 脚本真实输出按 plan 序（`plans` 迭代序，字典
    // 序稳定）聚合为单一合并流，经 `outcome` 落 record 单点。
    //
    // 执行面归因 fold（fault 先于结论）：`Stopped` 记因即 break（取消后 MUST NOT
    // 继续跑余下 plan）；`Environment` 记首个并继续余下 plan（混合栈里余下 plan
    // 可能正常，且 `Stopped` 优先于 `Environment` 的聚合规则需要可观测面）；
    // `None` 照常组子报告
    let mut sub_reports = Vec::new();
    let mut merged_output: Vec<u8> = Vec::new();
    let mut fault: Option<RunFault> = None;
    for (index, plan) in plans.iter().enumerate() {
        // 跨 plan 总预算：进 plan 之前判定一次（首个 plan 边界 `elapsed ≈ 0` 恒不
        // 触发）；超预算余下 plan MUST NOT spawn，沿既有 fault 收口。`fault.is_none()`
        // 守卫使既有 `Stopped` / `Environment` 不被覆盖（`Stopped` 优先）
        if budget_started.elapsed() >= total_budget {
            if fault.is_none() {
                fault = Some(RunFault::Environment(format!(
                    "测试执行总时长超预算（{} 秒）：余下 {} 个 suite 未执行",
                    total_budget.as_secs(),
                    plans.len() - index
                )));
            }
            break;
        }
        // 命令 sidecar：spawn 之前追加一段「plan 分隔头 + 展开后的命令」（纯文本，
        // 与 `.log` 同目录同 id 前缀）。段格式单点在本处——runner 只回吐命令文本，
        // 零格式化、零记录职责；写入失败静默降级（面板呈「命令未记录」）。
        let on_command = |command: &str| {
            if let Some(live) = live.as_ref() {
                let _ = live.write_command(&format!(
                    "\n=== plan {} · {} ===\n{command}\n",
                    plan.id, plan.framework
                ));
            }
        };
        // 逐 plan 多次 spawn：取消标志克隆共享同一原子（段间不失效）；同一 sink
        // 交给每个 plan（记录内按 plan 序累积，收口时同 id 覆盖为权威内容）
        let mut execution = runner::execute_plan(
            plan,
            &reports_dir.join(&plan.id),
            cancel.clone(),
            live.as_ref().map(exec::LiveExec::sink),
            Some(&on_command),
        )
        .await?;
        // 每个已执行 plan 恰一行分隔头（fault 在位亦写头——被拒绝 / 超时 / 取消的
        // 那次展开长度必须可回查），先头后正文
        push_plan_head(&mut merged_output, plan, &execution);
        merged_output.extend_from_slice(&execution.output);
        match execution.fault.take() {
            Some(RunFault::Stopped) => {
                fault = Some(RunFault::Stopped);
                break;
            }
            Some(environment_fault) => {
                fault = fault.or(Some(environment_fault));
            }
            None => {
                let mut sub = build_sub_report(plan, execution, suites);
                // 范围收窄在聚合之前单点施加：覆盖率判定与诊断都读子报告的
                // measured / pass（汇总层只做布尔归并，无第二判定面）
                scope::apply(root_path, plan, &mut sub, &coverage_scope);
                sub_reports.push(sub);
            }
        }
    }

    // 任一 plan 有 fault → 直接以 fault 收口：不写 summary、不跑诊断、不落报告
    // 文件（半套报告不进复用门——`is_reusable` / `check_integrity` 会把坏 plan 的
    // report 当权威而永久复用），`report_dir` + `exec_id` 照旧回填
    if let Some(fault) = fault {
        return Ok(fault_outcome(
            live.as_ref(),
            &reports_dir,
            &merged_output,
            fault,
        ));
    }

    // ④ 聚合 → 诊断 → 报告写盘（子报告批量落盘后 summary 写一次；findings
    // 随 summary 持久化——修复边 prompt 直嵌有界明细，全量以报告文件为权威）
    let mut summary = build_summary_report(&sub_reports, DESKTOP_COMMAND_LABEL, started_at);
    let findings = diagnose_findings(&summary);
    if !findings.is_empty() {
        summary.findings = Some(findings);
    }
    report::write_reports(&reports_dir, &sub_reports, &summary)?;

    Ok(outcome(
        live.as_ref(),
        &summary,
        &sub_reports,
        &reports_dir,
        &merged_output,
    ))
}

/// 记录收口（同 id 覆盖为权威内容）：`live` 缺席（记录面降级）→ 空串。
fn commit_exec_id(live: Option<&exec::LiveExec>, merged_output: &[u8]) -> String {
    live.and_then(|live| live.commit(merged_output).ok())
        .unwrap_or_default()
}

/// checks 结论 → port 载荷映射（checks-runtime 装配点唯一映射面：摘要面
/// 服务步状态 detail，明细面服务反馈边修复 prompt——双面同源装配）。
///
/// 产出装配同时完成**输出记录收口**：各 suite 脚本真实输出（合并流）经
/// `live.commit(..)` 以**同一 exec_id** 覆盖落盘到 change 报告目录树
/// （`<report_dir>/exec-outputs/`，按槽位同锚派生）并回填 `exec_id` 回查引用——
/// 与 `report_dir` 同锚同口径（无私有捕获 / 落盘分支；落盘失败降级空串，
/// `report_dir` 报告仍为全量权威）。记录内容为**脚本真实输出**（非 summary JSON
/// 重序列化——后者非脚本输出、人工回查无价值）；记录正文各段前有该 plan 的分隔头
///（元数据面，非脚本输出）。命令文本只进 `<exec_id>.cmd` sidecar，**不进 `.log`**。
fn outcome(
    live: Option<&exec::LiveExec>,
    summary: &SummaryReport,
    sub_reports: &[SubReport],
    reports_dir: &Path,
    merged_output: &[u8],
) -> ToolStepOutput {
    let conclusion = match summary.conclusion {
        Conclusion::Pass => TestExecutionConclusion::Pass,
        Conclusion::Fail => TestExecutionConclusion::Fail,
        Conclusion::Error => TestExecutionConclusion::Error,
    };
    ToolStepOutput::TestExecution(TestExecutionOutcome {
        conclusion,
        total: summary.total,
        passed: summary.passed,
        failed: summary.failed,
        skipped: summary.skipped,
        findings_brief: findings_brief(summary),
        findings_detail: findings_detail(summary, sub_reports),
        report_dir: detect::to_posix(reports_dir),
        exec_id: commit_exec_id(live, merged_output),
        fault: None,
    })
}

/// 执行面归因收口（fault 在位时的产出装配）：结论取 `Fail` **占位**（MUST NOT 取
/// `Error`——后者成因面已收窄为工件解析 / harness 崩 / 框架探测失败，也 MUST NOT
/// 取 `Pass` 以免被误读为绿）；四项计数 0、诊断双双空串；`report_dir` 与本槽位
/// 派生同口径、`exec_id` 以**同一 id** `commit` 已收字节回填（**不写 summary /
/// 不跑 `diagnose_findings` / 不落报告文件**——半套报告不进复用门）。记录正文同样
/// 按已执行 plan 各带分隔头（元数据面，非脚本输出）；超时 / 取消击杀后面板仍可
/// 读到截断前的部分输出。
fn fault_outcome(
    live: Option<&exec::LiveExec>,
    reports_dir: &Path,
    merged_output: &[u8],
    fault: RunFault,
) -> ToolStepOutput {
    ToolStepOutput::TestExecution(TestExecutionOutcome {
        conclusion: TestExecutionConclusion::Fail,
        total: 0,
        passed: 0,
        failed: 0,
        skipped: 0,
        findings_brief: String::new(),
        findings_detail: String::new(),
        report_dir: detect::to_posix(reports_dir),
        exec_id: commit_exec_id(live, merged_output),
        fault: Some(fault),
    })
}

/// plan 分隔头装配（记录元数据面，`exec-outputs` 单点正文的一段前缀）：以 `===`
/// 起手与收尾的单行头，内容为 `plan {id} ({framework}) · files={n} · argv={len}
/// 字符`（以换行起手与收尾、` · ` 分隔），该 plan 发生 `{files}` 省略降级时紧随
/// 一行 `[argv] {降级说明}`。
///
/// 头与 `[argv]` 行为**记录元数据**（MUST NOT 视为脚本输出）：去掉这些行后记录
/// 正文与脚本真实输出逐字节一致、按 plan 序保序。降级说明只走本通路
/// （`argv_note` 不进 `SubReport.findings` / `summary.findings`）。
fn push_plan_head(merged: &mut Vec<u8>, plan: &TestPlan, execution: &runner::PlanExecution) {
    merged.extend_from_slice(
        format!(
            "\n=== plan {} ({}) · files={} · argv={} 字符 ===\n",
            plan.id,
            plan.framework,
            plan.files.len(),
            execution.argv_len
        )
        .as_bytes(),
    );
    if let Some(note) = execution.argv_note.as_deref() {
        merged.extend_from_slice(format!("[argv] {note}\n").as_bytes());
    }
}

/// 诊断摘要装配：单条 200 字符截断、至多 10 条（walker `diagnose_brief`
/// 口径对齐）；findings 缺省回落 problems 消息面（CLI 产出的复用 summary
/// 无 findings 时诊断面不空转）。
fn findings_brief(summary: &SummaryReport) -> String {
    diagnose_source(summary)
        .iter()
        .take(FINDING_BRIEF_MAX_ITEMS)
        .map(|finding| clip_chars(finding, FINDING_BRIEF_LIMIT))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 诊断面来源：findings 全量，缺省回落 problems 消息面（摘要 / 明细双装配
/// 共用回落）。
fn diagnose_source(summary: &SummaryReport) -> Vec<String> {
    summary
        .findings
        .clone()
        .unwrap_or_else(|| summary.problems.iter().map(|p| p.message.clone()).collect())
}

/// chars 口径有界截断（≤limit 原样；超限取前 limit 字符 + 省略号——
/// `findings_brief` 单条截断同式抽公共）。
fn clip_chars(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        text.to_owned()
    } else {
        format!("{}…", text.chars().take(limit).collect::<String>())
    }
}

/// 修复边明细文本装配（反馈边修复 prompt 直嵌面）：诊断面（findings 全量，
/// 缺省回落 problems 消息面）+ suite 执行概览 + 失败用例明细。pass 态恒
/// 空串（反馈边仅 fail / error 消费）；全量以报告文件为权威——本文本有界
///（单条消息 500 / 堆栈 800 / 每 suite 20 条 / 总预算 12000 字符），超限
/// 以尾注指向报告目录。
fn findings_detail(summary: &SummaryReport, sub_reports: &[SubReport]) -> String {
    if summary.conclusion == Conclusion::Pass {
        return String::new();
    }
    let mut sections: Vec<String> = Vec::new();

    // ① 诊断面（诊断树措辞全量——执行错误归因 / 聚类 / 覆盖缺口在此携带）
    let source = diagnose_source(summary);
    if !source.is_empty() {
        sections.push(format!("## 诊断\n\n{}", source.join("\n")));
    }

    // ② suite 执行概览（框架 / 锚点 / 退出码 / 计数 / 覆盖对照一行一 suite）
    if !sub_reports.is_empty() {
        let mut overview = String::from("## suite 执行概览\n");
        for report in sub_reports {
            let coverage = report
                .coverage
                .as_ref()
                .map(coverage_brief)
                .filter(|brief| !brief.is_empty())
                .map(|brief| format!(" {brief}"))
                .unwrap_or_default();
            overview.push_str(&format!(
                "- [{}] root={} exit={} total={} passed={} failed={} skipped={}{}\n",
                report.framework,
                report.root,
                report.exit_code,
                report.summary.total,
                report.summary.passed,
                report.summary.failed,
                report.summary.skipped,
                coverage,
            ));
        }
        sections.push(overview.trim_end().to_owned());
    }

    // ③ 失败用例明细（名称 / 文件行号 / 错误类型 / 消息 / 堆栈；每 suite
    // 至多 20 条，余量记数指向报告）
    let case_blocks: Vec<String> = sub_reports
        .iter()
        .filter(|report| !report.error_cases.is_empty())
        .map(|report| {
            let mut block = format!("[{}]", report.framework);
            for (index, case) in report
                .error_cases
                .iter()
                .take(DETAIL_CASES_PER_SUITE_LIMIT)
                .enumerate()
            {
                block.push_str(&format!("\n{}", case_detail(index + 1, case)));
            }
            let overflow = report
                .error_cases
                .len()
                .saturating_sub(DETAIL_CASES_PER_SUITE_LIMIT);
            if overflow > 0 {
                block.push_str(&format!("\n（另有 {overflow} 条见报告）"));
            }
            block
        })
        .collect();
    if !case_blocks.is_empty() {
        sections.push(format!("## 失败用例明细\n\n{}", case_blocks.join("\n\n")));
    }

    let joined = sections.join("\n\n");
    if joined.chars().count() <= DETAIL_TOTAL_LIMIT {
        return joined;
    }
    format!(
        "{}…\n（明细超预算截断，全量见报告目录）",
        joined.chars().take(DETAIL_TOTAL_LIMIT).collect::<String>()
    )
}

/// 覆盖三维度人读对照（null 维度跳过；全维度无数据 → 空串）。
fn coverage_brief(coverage: &CoverageBlock) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (name, value, threshold) in [
        ("行覆盖", coverage.measured.lines, coverage.thresholds.lines),
        (
            "分支覆盖",
            coverage.measured.branches,
            coverage.thresholds.branches,
        ),
        (
            "函数覆盖",
            coverage.measured.functions,
            coverage.thresholds.functions,
        ),
    ] {
        if let Some(value) = value {
            parts.push(format!("{name} {value:.1}%（阈值 {threshold}%）"));
        }
    }
    parts.join(" ")
}

/// 单条失败用例明细块：定位行（序号 + 名称 + 文件行号）+ 类型 / 消息 /
/// 堆栈行（空面字段跳过；消息 / 堆栈有界截断）。
fn case_detail(index: usize, case: &TestCaseResult) -> String {
    let mut location = case.name.clone();
    match (&case.file, case.line) {
        (Some(file), Some(line)) => location.push_str(&format!("（{file}:{}）", line_number(line))),
        (Some(file), None) => location.push_str(&format!("（{file}）")),
        _ => {}
    }
    let mut block = format!("{index}. {location}");
    if let Some(error_type) = case.error_type.as_deref().filter(|t| !t.is_empty()) {
        block.push_str(&format!("\n   类型: {error_type}"));
    }
    if let Some(message) = case
        .error_message
        .as_deref()
        .filter(|m| !m.trim().is_empty())
    {
        block.push_str(&format!(
            "\n   消息: {}",
            clip_chars(message, DETAIL_MESSAGE_LIMIT)
        ));
    }
    if let Some(stack) = case.stack_trace.as_deref().filter(|s| !s.trim().is_empty()) {
        block.push_str(&format!(
            "\n   堆栈: {}",
            clip_chars(stack.trim(), DETAIL_STACK_LIMIT)
        ));
    }
    block
}

/// 用例行号显示形式（整数值去小数尾——JSON 整数经 f64 载运的显示面归一）。
fn line_number(line: f64) -> String {
    if line.fract() == 0.0 {
        format!("{}", line as i64)
    } else {
        line.to_string()
    }
}

/// 子报告组装：suite 阈值（findSuite 语义——framework + root 精确命中 →
/// 框架命中 → 首个 suite → 缺省档）与覆盖块、用例计数、失败用例集、错误
/// findings 随行。
fn build_sub_report(
    plan: &TestPlan,
    execution: runner::PlanExecution,
    suites: &[TestSuite],
) -> SubReport {
    let thresholds = suite_thresholds(plan, suites);
    let coverage = execution.measured.map(|measured| CoverageBlock {
        pass: coverage_meets_thresholds(&measured, &thresholds),
        measured,
        thresholds,
        overrides: None,
    });
    let summary = CaseSummary {
        total: execution.cases.len() as u64,
        passed: count_status(&execution.cases, TestCaseStatus::Passed),
        failed: count_status(&execution.cases, TestCaseStatus::Failed),
        skipped: count_status(&execution.cases, TestCaseStatus::Skipped),
    };
    let error_cases = execution
        .cases
        .iter()
        .filter(|case| case.status != TestCaseStatus::Passed)
        .cloned()
        .collect();
    SubReport {
        framework: plan.framework.clone(),
        root: plan.root.clone(),
        timestamp: OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap_or_default(),
        exit_code: execution.exit_code,
        duration_ms: execution.duration_ms,
        summary,
        error_cases,
        // V1 支持面解析器不产测试文件清单（文本引擎与 JUnit 均无文件
        // 清单输出面——CLI text-parser 同形恒空）
        test_files: Vec::new(),
        source_files: execution.source_files,
        coverage,
        // 突变面由独立 MutationTest 步承载并回填 summary mutation 位；本链不产
        // 突变结果（拆步语义——测试 / 覆盖率修绿后才跑突变）
        mutation: None,
        // 归因面双通道合并：`error`（工件级失败）+ `notes`（报告可用但有问题的
        // 逐条留痕）。两者皆空 → `None`（不产空 findings 数组，避免「绿跑因
        // Some(vec![]) 被判成 findings 在场」的口径歧义）
        findings: {
            let mut all = execution.error.into_iter().collect::<Vec<_>>();
            all.extend(execution.notes);
            (!all.is_empty()).then_some(all)
        },
    }
}

/// suite 覆盖阈值解析（CLI `readCoverageThresholds` 同语义）：framework +
/// root 精确 → 框架 → 首个 suite → 缺省档。
fn suite_thresholds(plan: &TestPlan, suites: &[TestSuite]) -> CoverageThresholds {
    let plan_root = plan
        .root
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_owned();
    let matches_plan = |suite: &TestSuite| {
        detect::framework_name(&suite.framework) == Some(plan.framework.as_str())
            && suite.root.replace('\\', "/").trim_end_matches('/') == plan_root
    };
    let suite = suites
        .iter()
        .find(|suite| matches_plan(suite))
        .or_else(|| {
            suites.iter().find(|suite| {
                detect::framework_name(&suite.framework) == Some(plan.framework.as_str())
            })
        })
        .or_else(|| suites.first());
    let (lines, branches, functions) = suite
        .map(|suite| {
            (
                suite.coverage.lines,
                suite.coverage.branches,
                suite.coverage.functions,
            )
        })
        .unwrap_or((80.0, 70.0, 75.0));
    CoverageThresholds {
        lines,
        branches,
        functions,
    }
}

/// 用例状态计数。
fn count_status(cases: &[TestCaseResult], status: TestCaseStatus) -> u64 {
    cases.iter().filter(|case| case.status == status).count() as u64
}

/// 既有 summary 读取（缺失 / 不可解析 → `None`，交全量跑）。
fn read_existing_summary(reports_dir: &Path) -> Option<SummaryReport> {
    let text = std::fs::read_to_string(reports_dir.join("summary.json")).ok()?;
    checks::parse_summary_report(&text).ok()
}

/// 既有子报告装载（逐 plan 读 `<planId>/report.json`；缺失 / 不可解析跳过
/// ——完整性 checklist 对缺失条目记因）。
fn load_disk_sub_reports(reports_dir: &Path, summary: &SummaryReport) -> Vec<SubReport> {
    summary
        .plans
        .iter()
        .filter_map(|plan| {
            let text =
                std::fs::read_to_string(reports_dir.join(&plan.id).join("report.json")).ok()?;
            checks::parse_sub_report(&text).ok()
        })
        .collect()
}

/// plan 集一致判定（CLI `summaryMatchesScope` 同语义）：detected plan id 集
/// 与既有 summary.plans id 集相等（scope 变了 → 概不复用）。
fn plan_ids_match(plans: &[TestPlan], summary: &SummaryReport) -> bool {
    let expected: BTreeSet<&str> = plans.iter().map(|plan| plan.id.as_str()).collect();
    let recorded: BTreeSet<&str> = summary.plans.iter().map(|plan| plan.id.as_str()).collect();
    expected == recorded
}

/// 复用门扫描根：各 plan 绝对 root（去重）+ 配置文件（阈值 / suite 映射
/// 变更即输入变化）+ 覆盖率范围来源（test-design 映射变更即判定口径变化，
/// 旧 summary 不得复用）。
fn scan_roots(root_path: &Path, plans: &[TestPlan], scope_source: Option<&Path>) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = plans
        .iter()
        .map(|plan| root_path.join(&plan.root))
        .collect();
    roots.push(foundation::layout::config_path(root_path));
    if let Some(scope_source) = scope_source {
        roots.push(scope_source.to_path_buf());
    }
    roots
}

/// 复用门剪枝目录：change 目录树（workflow 状态与报告同树）与报告目录
/// ——两者都不是执行输入。
fn prune_roots(root_path: &Path, reports_dir: &Path) -> Vec<PathBuf> {
    let layout = foundation::layout::resolve(root_path);
    vec![
        layout.changes_root,
        layout.explores_root,
        reports_dir.to_path_buf(),
    ]
}

/// 输入最新 mtime 递归扫描（CLI `computeNewestInputMtime` 同口径）：扫描根
/// 为文件时直接计、为目录时递归遍历——dot 目录、依赖 / 工具产物目录名与
/// 剪枝目录树内文件不计；不可读文件忽略。空输入集 → `None`（视为新鲜）。
pub(crate) fn newest_input_mtime_ms(scan_roots: &[PathBuf], prune: &[PathBuf]) -> Option<u64> {
    let mut newest: Option<u64> = None;
    for scan_root in scan_roots {
        if scan_root.is_file() {
            newest = consider(scan_root, newest);
        } else if scan_root.is_dir() {
            newest = scan_dir(scan_root, prune, newest);
        }
    }
    newest
}

/// 依赖与工具产物目录名（CLI `REUSE_SCAN_EXCLUDED_DIRS` 同集——永不属于
/// 执行输入）。
const EXCLUDED_DIR_NAMES: [&str; 6] = [
    "node_modules",
    "dist",
    "build",
    "target",
    "coverage",
    "_stryker-tmp",
];

/// 目录递归扫描（迭代栈；dot 目录 / 排除目录名 / 剪枝目录树内路径剪枝）。
fn scan_dir(dir: &Path, prune: &[PathBuf], mut newest: Option<u64>) -> Option<u64> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || EXCLUDED_DIR_NAMES.contains(&name.as_str()) {
                    continue;
                }
                if prune.iter().any(|prune_dir| path.starts_with(prune_dir)) {
                    continue;
                }
                stack.push(path);
            } else if file_type.is_file() {
                newest = consider(&path, newest);
            }
        }
    }
    newest
}

/// 单文件 mtime 折入最新值追踪（不可读忽略）。
fn consider(path: &Path, newest: Option<u64>) -> Option<u64> {
    let mtime = std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    Some(newest.map_or(mtime, |current| current.max(mtime)))
}
