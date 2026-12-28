//! 变更详情「测试」页签的读面：把 change 报告树（`reports/test`）里**最近一次**
//! test-execution / mutation-test 的落盘结果读成一份逐 suite、逐文件的视图。
//!
//! 只读不写：报告树本身即最新一次执行的覆盖写快照（复用门命中时不重写，内容仍
//! 是上次真实结果）；本模块不聚合跨轮次历史，也不碰 `reports/baseline`。覆盖率取
//! 子报告的 `coverage` 块与 `source_files`，突变总分取 `mutation/mutation.json`，
//! 逐文件突变只能回到工具原始报告（`mutation-seg-*.json`）——归并块只有汇总。
//!
//! 路径归一：覆盖侧是绝对路径（可能指向已删除的 worktree），突变侧是工具报告
//! 基准下的相对路径；两侧都归一到「执行根相对 POSIX 路径」后按文件合并——
//! 与编辑集、突变键同基准，字符串直接可比。

use std::path::{Path, PathBuf};

use checks::aggregate::mutation_score;
use checks::model::{
    parse_cargo_mutants_seg_files, parse_stryker_seg_files, Conclusion, FileCoverageEntry,
    FileMutationEntry, MutationMeasured,
};
use foundation::layout::change_test_reports_in;
use serde::Serialize;

/// 逐文件覆盖视图（camelCase 出线；`None` = 该维度不受支持）。
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileCoverageView {
    pub lines: Option<f64>,
    pub branches: Option<f64>,
    pub functions: Option<f64>,
    pub total_lines: Option<u64>,
    pub covered_lines: Option<u64>,
    pub total_branches: Option<u64>,
    pub covered_branches: Option<u64>,
    pub total_functions: Option<u64>,
    pub covered_functions: Option<u64>,
}

impl From<&FileCoverageEntry> for FileCoverageView {
    fn from(entry: &FileCoverageEntry) -> Self {
        Self {
            lines: Some(entry.lines),
            branches: entry.branches,
            functions: entry.functions,
            total_lines: entry.total_lines,
            covered_lines: entry.covered_lines,
            total_branches: entry.total_branches,
            covered_branches: entry.covered_branches,
            total_functions: entry.total_functions,
            covered_functions: entry.covered_functions,
        }
    }
}

/// 突变计数视图（八类计数 + 总数；与 [`MutationMeasured`] 逐项同口径）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct MutationCountsView {
    pub killed: u64,
    pub survived: u64,
    pub timeout: u64,
    pub no_coverage: u64,
    pub compile_error: u64,
    pub runtime_error: u64,
    pub ignored: u64,
    pub total: u64,
}

impl From<&MutationMeasured> for MutationCountsView {
    fn from(measured: &MutationMeasured) -> Self {
        Self {
            killed: measured.killed,
            survived: measured.survived,
            timeout: measured.timeout,
            no_coverage: measured.no_coverage,
            compile_error: measured.compile_error,
            runtime_error: measured.runtime_error,
            ignored: measured.ignored,
            total: measured.total,
        }
    }
}

/// suite 覆盖率判定（scoped measured + 阈值 + 达阈）。
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanCoverageView {
    pub pass: bool,
    pub lines: Option<f64>,
    pub branches: Option<f64>,
    pub functions: Option<f64>,
    pub threshold_lines: f64,
    pub threshold_branches: f64,
    pub threshold_functions: f64,
}

/// suite 突变判定（总分 + 阈值 + 计数）。
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanMutationView {
    pub pass: bool,
    pub score: f64,
    pub threshold: f64,
    pub counts: MutationCountsView,
}

/// 单文件测试结果（覆盖与突变两侧都可能缺席；文件集合 = 两侧并集）。
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileTestReport {
    /// 工作区相对 POSIX 路径（归一失败时保留工具报告原样）
    pub file: String,
    pub coverage: Option<FileCoverageView>,
    /// 突变得分（`None` = 无可判突变体 / 该文件不在突变报告）
    pub mutation_score: Option<f64>,
    pub mutation_counts: Option<MutationCountsView>,
    /// 本 change 编辑集是否含该文件（命令层用 vcs 取数后回填；`None` = 无法判定，
    /// 例如归档 change 的主仓 diff 读不到基础提交）
    pub changed: Option<bool>,
    /// 归属模块 FQN（命令层用架构模型回填；无主 / 模型不可读为 `None`）
    pub module: Option<String>,
}

/// suite 用例计数视图。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type, Default)]
#[serde(rename_all = "camelCase")]
pub struct CaseCountsView {
    pub total: u64,
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
}

/// 单 suite 报告视图。
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PlanTestReport {
    /// plan 目录 id（报告树子目录名）
    pub id: String,
    pub framework: String,
    /// suite 锚点（相对工作区根）
    pub root: String,
    pub timestamp: Option<String>,
    pub tests: CaseCountsView,
    pub coverage: Option<PlanCoverageView>,
    pub mutation: Option<PlanMutationView>,
    /// 突变报告文件的更新时间（ISO；`None` = 无突变报告）
    pub mutation_updated_at: Option<String>,
    /// 逐文件行（覆盖 ∪ 突变，按路径排序）
    pub files: Vec<FileTestReport>,
    /// 本 suite 读取失败的原因（行内呈现，不阻断其余 suite）
    pub error: Option<String>,
}

/// change 测试报告视图（最近一次执行的快照）。
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeTestReport {
    /// `summary.json` 的生成时刻（ISO；报告缺失时为 `None`）
    pub generated_at: Option<String>,
    pub conclusion: Option<String>,
    pub duration_seconds: Option<f64>,
    pub tests: CaseCountsView,
    pub plans: Vec<PlanTestReport>,
}

/// 读 change 报告树；无报告目录 / 无 `summary.json` → `None`（「还没跑过」是
/// 正常空态，不是错误）。`summary.json` 非法 → `Err`（读失败不伪装成空态）。
///
/// `exec_root` 是 run 的执行根（worktree / 工作区根），用于把报告里的绝对路径
/// 归一到执行根相对路径。
pub fn read_change_test_report(
    change_dir: &Path,
    exec_root: Option<&Path>,
) -> Result<Option<ChangeTestReport>, String> {
    let reports_dir = change_test_reports_in(change_dir);
    let summary_path = reports_dir.join("summary.json");
    let Ok(raw) = std::fs::read_to_string(&summary_path) else {
        return Ok(None);
    };
    let summary: checks::model::SummaryReport = checks::model::parse_summary_report(&raw)?;
    let plans = summary
        .plans
        .iter()
        .map(|plan| {
            read_plan(
                &reports_dir,
                exec_root,
                &plan.id,
                &plan.framework,
                &plan.root,
            )
        })
        .collect();
    Ok(Some(ChangeTestReport {
        generated_at: Some(summary.timestamp),
        conclusion: Some(conclusion_word(summary.conclusion)),
        duration_seconds: Some(summary.duration_seconds),
        tests: CaseCountsView {
            total: summary.total,
            passed: summary.passed,
            failed: summary.failed,
            skipped: summary.skipped,
        },
        plans,
    }))
}

fn conclusion_word(conclusion: Conclusion) -> String {
    conclusion.as_str().to_owned()
}

impl ChangeTestReport {
    /// 回填「是否本次变更」与「归属模块」两列。
    ///
    /// `changed` 是变更编辑集（执行根相对 POSIX 路径）；缺席表示取不到（归档
    /// 短路 / 主仓 diff 读不到基础提交等），此时该列整列留空而非全判 false。
    /// `owner` 按文件路径给出模块 FQN；本函数只做映射，不重算归属。
    pub fn annotate(
        &mut self,
        changed: Option<&[String]>,
        mut owner: impl FnMut(&str) -> Option<String>,
    ) {
        let changed: Option<std::collections::BTreeSet<&str>> =
            changed.map(|files| files.iter().map(String::as_str).collect());
        for plan in &mut self.plans {
            for file in &mut plan.files {
                file.changed = changed.as_ref().map(|set| set.contains(file.file.as_str()));
                file.module = owner(&file.file);
            }
        }
    }
}

/// 单 suite 读取：`report.json` 失败只让本 suite 带 `error`，其余照常。
fn read_plan(
    reports_dir: &Path,
    exec_root: Option<&Path>,
    id: &str,
    framework: &str,
    root: &str,
) -> PlanTestReport {
    let plan_dir = reports_dir.join(id);
    let mut timestamp = None;
    let (coverage, tests, source_files, error) = match read_sub_report(&plan_dir) {
        Ok(report) => {
            timestamp = Some(report.timestamp.clone());
            (
                coverage_view(report.coverage.as_ref()),
                CaseCountsView {
                    total: report.summary.total,
                    passed: report.summary.passed,
                    failed: report.summary.failed,
                    skipped: report.summary.skipped,
                },
                report.source_files,
                None,
            )
        }
        Err(error) => (None, CaseCountsView::default(), Vec::new(), Some(error)),
    };
    let mutation_dir = plan_dir.join("mutation");
    let (mutation, mutation_updated_at) = read_merged_mutation(&mutation_dir);
    let file_mutations = read_file_mutations(&mutation_dir);
    let files = merge_files(exec_root, root, &source_files, &file_mutations);
    PlanTestReport {
        id: id.to_owned(),
        framework: framework.to_owned(),
        root: root.to_owned(),
        timestamp,
        tests,
        coverage,
        mutation,
        mutation_updated_at,
        files,
        error,
    }
}

/// 子报告读取。
fn read_sub_report(plan_dir: &Path) -> Result<checks::model::SubReport, String> {
    let path = plan_dir.join("report.json");
    let raw = std::fs::read_to_string(&path)
        .map_err(|error| format!("子报告缺失或不可读（{}）: {error}", to_posix(&path)))?;
    checks::model::parse_sub_report(&raw)
}

fn coverage_view(block: Option<&checks::model::CoverageBlock>) -> Option<PlanCoverageView> {
    let block = block?;
    Some(PlanCoverageView {
        pass: block.pass,
        lines: block.measured.lines,
        branches: block.measured.branches,
        functions: block.measured.functions,
        threshold_lines: block.thresholds.lines,
        threshold_branches: block.thresholds.branches,
        threshold_functions: block.thresholds.functions,
    })
}

/// 归并块读取（`mutation/mutation.json`；缺席 / 不可解析 → `None`，不报错——
/// 未跑突变是合法空态）。更新时间取该文件 mtime。
fn read_merged_mutation(mutation_dir: &Path) -> (Option<PlanMutationView>, Option<String>) {
    let path = mutation_dir.join("mutation.json");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return (None, None);
    };
    let Ok(block) = serde_json::from_str::<checks::model::MutationBlock>(&raw) else {
        return (None, None);
    };
    let view = PlanMutationView {
        pass: block.pass,
        score: block.score,
        threshold: block.threshold,
        counts: MutationCountsView::from(&block.measured),
    };
    (Some(view), mtime_iso(&path))
}

/// 逐文件突变读取：枚举 `mutation-seg-*.json`（兼容旧多段），按工具原始报告
/// 解析后按文件合并。任一段不可解析 → 跳过该段（逐文件面是展示面，不因此让
/// suite 整体报错——总分仍由归并块承担）。
fn read_file_mutations(mutation_dir: &Path) -> Vec<FileMutationEntry> {
    let Ok(entries) = std::fs::read_dir(mutation_dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.starts_with("mutation-seg-") && name.ends_with(".json"))
                .unwrap_or(false)
        })
        .collect();
    paths.sort();
    let mut merged: std::collections::BTreeMap<String, MutationMeasured> =
        std::collections::BTreeMap::new();
    for path in paths {
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue;
        };
        let file_entries = parse_stryker_seg_files(&raw)
            .or_else(|_| parse_cargo_mutants_seg_files(&raw))
            .unwrap_or_default();
        for entry in file_entries {
            let slot = merged.entry(entry.file).or_default();
            accumulate(slot, &entry.measured);
        }
    }
    merged
        .into_iter()
        .map(|(file, measured)| FileMutationEntry { file, measured })
        .collect()
}

fn accumulate(target: &mut MutationMeasured, source: &MutationMeasured) {
    target.killed += source.killed;
    target.survived += source.survived;
    target.timeout += source.timeout;
    target.no_coverage += source.no_coverage;
    target.compile_error += source.compile_error;
    target.runtime_error += source.runtime_error;
    target.ignored += source.ignored;
    target.total += source.total;
    target.detected += source.detected;
    target.undetected += source.undetected;
}

/// 覆盖与突变两侧按归一后的执行根相对路径合并（并集、按路径排序）。
fn merge_files(
    base: Option<&Path>,
    plan_root: &str,
    source_files: &[checks::model::SourceFileEntry],
    mutations: &[FileMutationEntry],
) -> Vec<FileTestReport> {
    let plan_root_posix = plan_root.replace('\\', "/");
    let plan_root_posix = plan_root_posix.trim_matches('/');
    let normalize = |raw: &str| normalize_path(raw, base, plan_root_posix);
    let mut merged: std::collections::BTreeMap<String, FileTestReport> =
        std::collections::BTreeMap::new();
    for entry in source_files {
        let key = normalize(&entry.file);
        let slot = merged.entry(key.clone()).or_insert_with(|| FileTestReport {
            file: key,
            coverage: None,
            mutation_score: None,
            mutation_counts: None,
            changed: None,
            module: None,
        });
        slot.coverage = entry.coverage.as_ref().map(FileCoverageView::from);
    }
    for entry in mutations {
        let key = normalize(&entry.file);
        let slot = merged.entry(key.clone()).or_insert_with(|| FileTestReport {
            file: key,
            coverage: None,
            mutation_score: None,
            mutation_counts: None,
            changed: None,
            module: None,
        });
        slot.mutation_score = mutation_score(&entry.measured);
        slot.mutation_counts = Some(MutationCountsView::from(&entry.measured));
    }
    merged.into_values().collect()
}

/// 路径归一到执行根相对 POSIX 串：
///
/// 1. 已是相对路径且没有前缀 → 原样（突变侧常见）；
/// 2. 绝对路径以 `base`（执行根）起手 → 去掉该前缀；
/// 3. 否则按 `/<suite root>/` 子串回退（归档 / 旧 worktree 的绝对路径，大小写不敏感）；
/// 4. 都不命中 → 保留 POSIX 化原串（宁可露出真实路径，也不静默丢行）。
fn normalize_path(raw: &str, base: Option<&Path>, plan_root: &str) -> String {
    let posix = raw.replace('\\', "/");
    if let Some(base) = base {
        let base_posix = to_posix(base);
        let base_trimmed = base_posix.trim_end_matches('/');
        if let Some(rest) = strip_prefix_ignore_case(&posix, base_trimmed) {
            return rest.trim_start_matches('/').to_owned();
        }
    }
    if !plan_root.is_empty() && plan_root != "." {
        let needle = format!("/{plan_root}/");
        if let Some(index) = find_substring_ignore_case(&posix, &needle) {
            return posix[index + 1..].to_owned();
        }
    }
    posix
}

/// 大小写不敏感前缀剥离（Windows 路径常见大小写差异）。
fn strip_prefix_ignore_case<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    path.get(..prefix.len())
        .filter(|head| head.eq_ignore_ascii_case(prefix))
        .map(|_| &path[prefix.len()..])
}

/// 大小写不敏感子串定位（返回首个命中的字节下标；窗口经 `str::get` 对齐 char
/// 边界，避免切进多字节字符中间）。
fn find_substring_ignore_case(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack.char_indices().find_map(|(index, _)| {
        haystack
            .get(index..index + needle.len())
            .filter(|window| window.eq_ignore_ascii_case(needle))
            .map(|_| index)
    })
}

fn mtime_iso(path: &Path) -> Option<String> {
    let modified = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()?;
    let timestamp: time::OffsetDateTime = modified.into();
    timestamp
        .format(&time::format_description::well_known::Rfc3339)
        .ok()
}

fn to_posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
#[path = "report_view_test.rs"]
mod report_view_test;
