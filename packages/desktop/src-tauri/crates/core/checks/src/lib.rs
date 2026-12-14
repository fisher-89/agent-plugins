#![cfg_attr(test, allow(non_snake_case))]

pub mod aggregate;
pub mod diagnose;
pub mod globmatch;
pub mod model;
pub mod parser;
pub mod reuse;

pub use aggregate::{
    build_mutation_block, build_summary_report, coverage_meets_thresholds, derive_plan_id,
    determine_conclusion, merge_mutation_blocks, mutation_score,
};
pub use diagnose::{check_integrity, diagnose_findings};
pub use model::{
    parse_cargo_mutants_seg, parse_cargo_mutants_seg_files, parse_stryker_seg,
    parse_stryker_seg_files, parse_sub_report, parse_summary_report, CaseSummary, Conclusion,
    CoverageBlock, CoverageMeasured, CoverageOverride, CoverageThresholds, FileCoverageEntry,
    FileMutationEntry, MutationBlock, MutationMeasured, MutationOverride, MutationSegReport,
    MutationTool, PlanIndexEntry, Problem, ProblemType, SourceFileEntry, SubReport, SummaryReport,
    TestCaseResult, TestCaseStatus,
};
pub use parser::{
    parse_coverage, parse_coverage_measured, parse_istanbul_results, parse_istanbul_summary,
    parse_junit, parse_llvm_cov, parse_spec_report, CoverageFormat, IstanbulResults,
};
pub use reuse::is_reusable;

#[cfg(test)]
mod aggregate_test;
#[cfg(test)]
mod diagnose_test;
#[cfg(test)]
mod globmatch_test;
#[cfg(test)]
mod model_test;
#[cfg(test)]
mod reuse_test;
