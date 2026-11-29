//! 覆盖率判定范围收敛：test-execution 门禁只判定**本 suite 配置锚点**
//! （`tests[].root`）之下的文件，而不是测试框架配置的全域采集面（jest
//! `collectCoverageFrom` / vitest `coverage.include` 可能覆盖整个工程——
//! 「被测模块 39/40 分支、全域 7%」时门限结构性不可达）。
//!
//! 范围来源是工作区工程配置本身（suite root 已在 config 内、也是 detect 的
//! 锚点）：MUST NOT 依赖 `test-design.md` 等工作流文档，MUST NOT 为此新增
//! config 键、修改项目测试配置或改动框架命令模板——采集命令仍按框架配置执行，
//! 只在判定层按 root 收敛实测块。
//!
//! 回落纪律：suite root 为 `.` / 空（锚定全工程）、范围内无任何逐文件计数条目、
//! 或非 istanbul 族（llvm-cov 与 node-test 工件不携三维逐文件计数）→ 保留框架
//! 全域实测，既有工程零行为变化。

use std::path::Path;

use checks::aggregate::coverage_meets_thresholds;
use checks::model::{CoverageMeasured, FileCoverageEntry, SourceFileEntry, SubReport};
use checks::parser::CoverageFormat;

use super::detect::{to_posix, TestPlan};

/// 逐 suite 覆盖判定收窄：istanbul 族且 suite root 为工程子目录时，用 root
/// 内文件的逐文件计数重算实测块；任一前置不满足 → `None`（调用方保留全域
/// 实测）。
pub(crate) fn scoped_measured(
    root: &Path,
    plan: &TestPlan,
    source_files: &[SourceFileEntry],
) -> Option<CoverageMeasured> {
    if plan.coverage_format != CoverageFormat::Istanbul {
        return None;
    }
    let suite_root = suite_root(&plan.root)?;
    let mut totals = CoverageTotals::default();
    let mut matched = false;
    for entry in source_files {
        let Some(coverage) = entry.coverage.as_ref() else {
            continue;
        };
        let Some(relative) = project_relative(root, &entry.file) else {
            continue;
        };
        if relative != suite_root && !relative.starts_with(&format!("{suite_root}/")) {
            continue;
        }
        matched = true;
        totals.add(coverage);
    }
    if !matched {
        return None;
    }
    let measured = CoverageMeasured {
        lines: totals.lines_pct(),
        branches: totals.branches_pct(),
        functions: totals.functions_pct(),
    };
    (measured.lines.is_some() || measured.branches.is_some() || measured.functions.is_some())
        .then_some(measured)
}

/// 子报告覆盖块收窄 + 达阈重算（原地）：范围未命中 / 无覆盖块 → 零改动。
pub(crate) fn apply(root: &Path, plan: &TestPlan, sub: &mut SubReport) {
    let Some(measured) = scoped_measured(root, plan, &sub.source_files) else {
        return;
    };
    let Some(coverage) = sub.coverage.as_mut() else {
        return;
    };
    coverage.measured = measured;
    coverage.pass = coverage_meets_thresholds(&measured, &coverage.thresholds);
}

/// suite 锚点归一（POSIX、去尾分隔符）；`.` / 空 = 全工程锚，返回 `None`
/// （无边可收，保留框架全域实测）。
fn suite_root(root: &str) -> Option<String> {
    let normalized = root.replace('\\', "/");
    let normalized = normalized.trim_matches('/');
    if normalized.is_empty() || normalized == "." {
        return None;
    }
    Some(normalized.to_owned())
}

/// 覆盖条目文件路径 → 项目相对 POSIX：绝对路径须落在项目根下；相对路径原样
/// （llvm-cov 等工件形态）使用。工程外绝对路径 → `None`（不参与范围判定）。
fn project_relative(root: &Path, file: &str) -> Option<String> {
    let file = file.replace('\\', "/");
    let root = to_posix(root);
    let root = root.trim_end_matches('/');
    if root.is_empty() {
        return (!is_absolute_path(&file)).then(|| file.clone());
    }
    if let Some(rest) = strip_prefix_path(&file, root) {
        let rest = rest.trim_start_matches('/');
        return (!rest.is_empty()).then(|| rest.to_owned());
    }
    if is_absolute_path(&file) {
        return None;
    }
    let file = file.trim_start_matches("./");
    (!file.is_empty()).then(|| file.to_owned())
}

/// 绝对路径形态（POSIX 根 / UNC / Windows 盘符）。
fn is_absolute_path(path: &str) -> bool {
    if path.starts_with('/') {
        return true;
    }
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// 精确前缀剥离；Windows 盘符 / 目录大小写来自两套 API，比较忽略 ASCII 大小写
/// （非 Windows 精确比较）。前缀后必须是路径分隔或空串（`a/b` 不命中 `a/bc`）。
fn strip_prefix_path<'a>(path: &'a str, prefix: &str) -> Option<&'a str> {
    if path.len() < prefix.len() {
        return None;
    }
    let (head, rest) = path.split_at(prefix.len());
    let equal = if cfg!(windows) {
        head.eq_ignore_ascii_case(prefix)
    } else {
        head == prefix
    };
    (equal && (rest.is_empty() || rest.starts_with('/'))).then_some(rest)
}

/// root 范围内逐文件计数累加器（三维度各自独立：缺计数字段的维度保持缺席）。
#[derive(Default)]
struct CoverageTotals {
    lines_total: u64,
    lines_covered: u64,
    has_lines: bool,
    branches_total: u64,
    branches_covered: u64,
    has_branches: bool,
    functions_total: u64,
    functions_covered: u64,
    has_functions: bool,
}

impl CoverageTotals {
    fn add(&mut self, coverage: &FileCoverageEntry) {
        if let (Some(total), Some(covered)) = (coverage.total_lines, coverage.covered_lines) {
            self.lines_total += total;
            self.lines_covered += covered;
            self.has_lines = true;
        }
        if let (Some(total), Some(covered)) =
            (coverage.total_branches, coverage.covered_branches)
        {
            self.branches_total += total;
            self.branches_covered += covered;
            self.has_branches = true;
        }
        if let (Some(total), Some(covered)) =
            (coverage.total_functions, coverage.covered_functions)
        {
            self.functions_total += total;
            self.functions_covered += covered;
            self.has_functions = true;
        }
    }

    fn lines_pct(&self) -> Option<f64> {
        self.has_lines
            .then(|| percent(self.lines_covered, self.lines_total))
            .flatten()
    }

    fn branches_pct(&self) -> Option<f64> {
        self.has_branches
            .then(|| percent(self.branches_covered, self.branches_total))
            .flatten()
    }

    fn functions_pct(&self) -> Option<f64> {
        self.has_functions
            .then(|| percent(self.functions_covered, self.functions_total))
            .flatten()
    }
}

/// 覆盖百分点（两位小数，与解析器同口径）；分母为零 → `None`（该维度无数据）。
fn percent(covered: u64, total: u64) -> Option<f64> {
    (total > 0).then(|| (covered as f64 / total as f64 * 10000.0).round() / 100.0)
}

#[cfg(test)]
#[path = "scope_test.rs"]
mod scope_test;
