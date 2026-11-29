//! 覆盖率判定范围收敛：test-execution 门禁只判定**本次 change 声明**的被测
//! 模块，而不是测试框架配置的全域采集面（jest `collectCoverageFrom` /
//! vitest `coverage.include` 可能覆盖整个工程——「被测模块 39/40 分支、全域
//! 7%」时门限结构性不可达）。
//!
//! 范围来源是工作流自身的 `test-design.md` 产物：`## 单元测试` 下每个
//! `### 源文件 -> 测试文件` heading 的左侧（test-design-planner 的映射格式，
//! test-design-evaluator T8-U1 强制）。MUST NOT 为此新增 config 键、修改项目
//! 测试配置或改动框架命令模板——采集命令仍按框架配置执行，只在判定层按范围
//! 重算实测块。
//!
//! 回落纪律：test-design.md 缺失 / 无映射 / 范围内无任何逐文件计数条目 /
//! 非 istanbul 族（llvm-cov 与 node-test 工件不携三维逐文件计数）→ 保留框架
//! 全域实测，基线与无测试设计变更零行为变化。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use checks::aggregate::coverage_meets_thresholds;
use checks::model::{CoverageMeasured, FileCoverageEntry, SourceFileEntry, SubReport};
use checks::parser::CoverageFormat;

use super::detect::{to_posix, TestPlan};

/// test-design 产物名（工作流 test-design 相位唯一产物）。
const TEST_DESIGN_FILE: &str = "test-design.md";

/// 单元测试章节标题（范围只从该章节的 per-file heading 取——验收范围表为
/// 人读摘要，格式自由度更高）。
const UNIT_TEST_HEADING: &str = "## 单元测试";

/// change 目录下的 test-design 产物路径（复用门把本文件计入输入新鲜度：范围
/// 来源变了，旧 summary 不可复用）。
pub(crate) fn test_design_path(root: &Path, change: &str) -> PathBuf {
    foundation::layout::change_dir(root, change).join(TEST_DESIGN_FILE)
}

/// 读取覆盖率判定范围：项目相对 POSIX 源文件/目录清单（排序去重）。
///
/// 缺失 / 不可读 / 无合法映射 → 空集（消费侧保留框架全域口径）。
pub(crate) fn read_coverage_scope(path: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_coverage_scope(&text)
}

/// test-design 文本 → 范围条目：仅取 `## 单元测试` 章节内 `### 左侧 -> 右侧`
/// 的左侧；`->` 与 `→` 双形态兼容（既有产物可能携 Unicode 箭头）。
fn parse_coverage_scope(text: &str) -> Vec<String> {
    let mut scope: BTreeSet<String> = BTreeSet::new();
    let mut in_unit_tests = false;
    for line in text.lines() {
        let trimmed = line.trim();
        // 二级标题切换章节（`###` 以 `#` 起手，不命中 `## ` 前缀）
        if trimmed.starts_with("## ") {
            in_unit_tests = trimmed == UNIT_TEST_HEADING;
            continue;
        }
        if !in_unit_tests {
            continue;
        }
        let Some(heading) = trimmed.strip_prefix("### ") else {
            continue;
        };
        let source = heading
            .split_once("->")
            .map(|(left, _)| left)
            .or_else(|| heading.split_once('→').map(|(left, _)| left));
        let Some(source) = source.and_then(normalize_scope_path) else {
            continue;
        };
        scope.insert(source);
    }
    scope.into_iter().collect()
}

/// 单个范围路径归一：去反引号 / 反斜杠转 POSIX / 去 `./` 与尾分隔符；
/// 绝对路径与含 `..` 段的条目丢弃（范围必须是项目内相对路径）。
fn normalize_scope_path(raw: &str) -> Option<String> {
    let mut value = raw.trim().trim_matches('`').trim().replace('\\', "/");
    while let Some(rest) = value.strip_prefix("./") {
        value = rest.to_owned();
    }
    let value = value.trim_end_matches('/');
    if value.is_empty() || is_absolute_path(value) || has_parent_segment(value) {
        return None;
    }
    Some(value.to_owned())
}

/// 绝对路径形态（POSIX 根 / UNC / Windows 盘符）。
fn is_absolute_path(path: &str) -> bool {
    if path.starts_with('/') {
        return true;
    }
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// 含 `..` 段（归一后仍可能指向项目外）。
fn has_parent_segment(path: &str) -> bool {
    path.split('/').any(|segment| segment == "..")
}

/// 逐 suite 覆盖判定收窄：范围非空且覆盖工件为 istanbul 族时，用范围内文件
/// 的逐文件计数重算实测块；任一前置不满足 → `None`（调用方保留全域实测）。
pub(crate) fn scoped_measured(
    root: &Path,
    plan: &TestPlan,
    source_files: &[SourceFileEntry],
    scope: &[String],
) -> Option<CoverageMeasured> {
    if plan.coverage_format != CoverageFormat::Istanbul || scope.is_empty() {
        return None;
    }
    let suite_scope: Vec<&str> = scope
        .iter()
        .map(String::as_str)
        .filter(|item| in_suite(item, &plan.root))
        .collect();
    if suite_scope.is_empty() {
        return None;
    }
    let mut totals = CoverageTotals::default();
    let mut matched = false;
    for entry in source_files {
        let Some(coverage) = entry.coverage.as_ref() else {
            continue;
        };
        let Some(relative) = project_relative(root, &entry.file) else {
            continue;
        };
        if !suite_scope
            .iter()
            .any(|item| relative == *item || relative.starts_with(&format!("{item}/")))
        {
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
pub(crate) fn apply(root: &Path, plan: &TestPlan, sub: &mut SubReport, scope: &[String]) {
    let Some(measured) = scoped_measured(root, plan, &sub.source_files, scope) else {
        return;
    };
    let Some(coverage) = sub.coverage.as_mut() else {
        return;
    };
    coverage.measured = measured;
    coverage.pass = coverage_meets_thresholds(&measured, &coverage.thresholds);
}

/// 范围条目是否落于 suite 锚点（`.` / 空 = 全匹配）。
fn in_suite(item: &str, root: &str) -> bool {
    let root = root.replace('\\', "/");
    let root = root.trim_matches('/');
    root.is_empty() || root == "." || item == root || item.starts_with(&format!("{root}/"))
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

/// 范围内逐文件计数累加器（三维度各自独立：缺计数字段的维度保持缺席）。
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
        if let (Some(total), Some(covered)) = (coverage.total_branches, coverage.covered_branches) {
            self.branches_total += total;
            self.branches_covered += covered;
            self.has_branches = true;
        }
        if let (Some(total), Some(covered)) = (coverage.total_functions, coverage.covered_functions)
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
