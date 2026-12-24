use std::path::{Path, PathBuf};

use checks::model::MutationBlock;

/// Stryker 共享 sandbox 目录名（全段共用同一 `tempDirPath`；开始前清上一轮、
/// 完整收束后清本轮，段间零清理）。
pub(crate) const STRYKER_TMP_DIR_NAME: &str = "_stryker-tmp";

/// Stryker 增量结果文件名（突变体级复用状态文件——常驻 mutation 报告目录，
/// 不在清理面；`.git/info/exclude` 与仓库根 `.gitignore` 排除在归档外）。
pub(crate) const STRYKER_INCREMENTAL_NAME: &str = "stryker-incremental.json";

/// Stryker 增量结果文件路径（`<plan>/mutation/stryker-incremental.json`）。
pub(crate) fn stryker_incremental_path(mutation_dir: &Path) -> PathBuf {
    mutation_dir.join(STRYKER_INCREMENTAL_NAME)
}

/// 段级原始报告文件名（`<i>` 为段序号；工具原始输出全程留存）。
pub(crate) fn segment_report_name(index: usize) -> String {
    format!("mutation-seg-{index}.json")
}

/// 段级 `--in-diff` 补丁文件名（cargo-mutants 面；Stryker 面不产）。
pub(crate) fn segment_patch_name(index: usize) -> String {
    format!("mutation-seg-{index}.patch")
}

/// Stryker 临时 config 文件名（开始前清上一轮 / 完整收束后清本轮的清理面）。
pub(crate) fn stryker_config_name(index: usize) -> String {
    format!("mutation-stryker-seg-{index}.conf.json")
}

/// Stryker jest 实例钉文件名（test-runner worker 的 `--require` 预载；与临时
/// config 同属过程产物，清理 / 失败保留同口径）。
pub(crate) fn stryker_jest_pin_name(index: usize) -> String {
    format!("mutation-stryker-seg-{index}.pin.cjs")
}

/// Stryker jest 实例钉路径（`<plan>/mutation/mutation-stryker-seg-<i>.pin.cjs`）。
pub(crate) fn stryker_jest_pin_path(mutation_dir: &Path, index: usize) -> PathBuf {
    mutation_dir.join(stryker_jest_pin_name(index))
}

/// Stryker 过程产物文件名判定（临时 config / jest 实例钉文件；报告工件不在内）。
fn is_stryker_process_artifact(name: &str) -> bool {
    name.starts_with("mutation-stryker-seg-")
        && (name.ends_with(".conf.json") || name.ends_with(".pin.cjs"))
}

/// 段级原始报告路径（`<plan>/mutation/mutation-seg-<i>.json`）。
pub(crate) fn segment_report_path(mutation_dir: &Path, index: usize) -> PathBuf {
    mutation_dir.join(segment_report_name(index))
}

/// 段级补丁路径（`<plan>/mutation/mutation-seg-<i>.patch`）。
pub(crate) fn segment_patch_path(mutation_dir: &Path, index: usize) -> PathBuf {
    mutation_dir.join(segment_patch_name(index))
}

/// 归并块路径（`<plan>/mutation/mutation.json`，schema 零扩展）。
pub(crate) fn merged_block_path(mutation_dir: &Path) -> PathBuf {
    mutation_dir.join("mutation.json")
}

/// 段原始报告写盘（工具原始输出原样——不重排不丢字段；`<i>` 序号连续）。
pub(crate) fn write_segment_report(
    mutation_dir: &Path,
    index: usize,
    raw: &str,
) -> Result<PathBuf, String> {
    create_mutation_dir(mutation_dir)?;
    let path = segment_report_path(mutation_dir, index);
    std::fs::write(&path, raw)
        .map_err(|error| format!("段报告写盘失败 {}: {error}", to_posix(&path)))?;
    Ok(path)
}

/// 段级补丁写盘（`--in-diff` 段切片落位）。
pub(crate) fn write_segment_patch(
    mutation_dir: &Path,
    index: usize,
    patch: &str,
) -> Result<PathBuf, String> {
    create_mutation_dir(mutation_dir)?;
    let path = segment_patch_path(mutation_dir, index);
    std::fs::write(&path, patch)
        .map_err(|error| format!("段补丁写盘失败 {}: {error}", to_posix(&path)))?;
    Ok(path)
}

/// 归并块写盘（`MutationBlock` schema 零扩展；段级报告不被覆盖——各归各文件）。
pub(crate) fn write_merged_block(
    mutation_dir: &Path,
    block: &MutationBlock,
) -> Result<PathBuf, String> {
    create_mutation_dir(mutation_dir)?;
    let json = serde_json::to_string_pretty(block)
        .map_err(|error| format!("归并块序列化失败: {error}"))?;
    let path = merged_block_path(mutation_dir);
    std::fs::write(&path, &json)
        .map_err(|error| format!("归并块写盘失败 {}: {error}", to_posix(&path)))?;
    Ok(path)
}

/// 段级复用门（E6；判据借段报告自身 mtime，零旁置状态文件）：段报告在位 &&
/// 可解析（非 JSON 视为损坏失效）&& 段报告 mtime ≥ 段输入最新 mtime（**相等即
/// 复用**）→ 文件面可复用；否则失效重跑（断点续跑只重跑未完 / 失效段，不 panic
/// 不 Err）。
///
/// 本函数只判**文件面**（在位 / 可解析 / 新鲜）；「仅成功结果可复用」的另一半
/// （完整性 + 语义解析 + 本次阈值达标）在 `mod.rs` 的 `reusable_report` 组合——
/// 未达标 / 部分成果 / 不可解析的报告即使文件面新鲜也 MUST NOT 复用。
pub(crate) fn segment_reusable(report_path: &Path, newest_input_ms: Option<u64>) -> bool {
    let Ok(raw) = std::fs::read_to_string(report_path) else {
        return false;
    };
    if serde_json::from_str::<serde_json::Value>(&raw).is_err() {
        return false;
    }
    let Some(report_mtime) = mtime_ms(report_path) else {
        return false;
    };
    match newest_input_ms {
        Some(newest) => report_mtime >= newest,
        None => true,
    }
}

/// 段报告完整性：顶层 `partial == true`（中断回读合成载荷）→ `false`；缺键 /
/// 非 true 值 → `true`；非法 JSON → `false`（fail-closed：不可判完整即不复用）。
///
/// 与 [`segment_reusable`] 分工：新鲜度（mtime）与 JSON 可解析归前者，完整性归
/// 本函数；复用候选还须经语义解析与本次阈值达标判定（见 `mod.rs` 的
/// `reusable_report`）。部分成果报告照常留痕，但 MUST NOT 进入复用门——下一轮
/// 必须重新执行，不能被中断的半成品顶替。
pub(crate) fn is_complete_report(raw: &str) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else {
        return false;
    };
    value.get("partial").and_then(serde_json::Value::as_bool) != Some(true)
}

/// 文件 mtime（UTC unix 毫秒；不可读 / 无 mtime → `None`）。
pub(crate) fn mtime_ms(path: &Path) -> Option<u64> {
    let millis = std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    Some(millis)
}

/// Stryker sandbox / 临时 config / jest 实例钉文件清理（复用未命中、本轮将真实
/// 执行时清上一轮；完整收束后清本轮）：只清 `_stryker-tmp/` 与
/// `mutation-stryker-seg-*.conf.json` / `mutation-stryker-seg-*.pin.cjs`；段级 /
/// 归并报告等报告工件 MUST NOT 被清理（best-effort——单项清理失败不阻断执行）。
pub(crate) fn cleanup_stryker_artifacts(mutation_dir: &Path) {
    let _ = std::fs::remove_dir_all(mutation_dir.join(STRYKER_TMP_DIR_NAME));
    let Ok(entries) = std::fs::read_dir(mutation_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_stryker_process_artifact(&name) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// 失败桶保留的调试产物清单（POSIX；sandbox 目录在前 + 过程产物文件（临时
/// config / jest 实例钉）字典序，仅列在盘项——Fatal 可能发生在段 config 写盘
/// 前，此时清单为空）。
pub(crate) fn stryker_retained_artifacts(mutation_dir: &Path) -> Vec<String> {
    let mut paths = Vec::new();
    let sandbox = mutation_dir.join(STRYKER_TMP_DIR_NAME);
    if sandbox.is_dir() {
        paths.push(to_posix(&sandbox));
    }
    let Ok(entries) = std::fs::read_dir(mutation_dir) else {
        return paths;
    };
    let mut artifacts: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| is_stryker_process_artifact(&name.to_string_lossy()))
        })
        .collect();
    artifacts.sort();
    paths.extend(artifacts.iter().map(|path| to_posix(path)));
    paths
}

/// 突变报告目录创建（写盘失败显式 Err——E5）。
fn create_mutation_dir(mutation_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(mutation_dir)
        .map_err(|error| format!("突变报告目录创建失败 {}: {error}", to_posix(mutation_dir)))
}

/// 路径 POSIX 化（报告路径清单面——反斜杠不出线）。
pub(crate) fn to_posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
#[path = "report_test.rs"]
mod report_test;
