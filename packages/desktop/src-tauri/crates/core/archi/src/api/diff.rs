//! 三类差异的比对单点：应生成集 vs 盘上实况。
//!
//! **纯读盘、零写盘**。仓库级遍历一律经 [`crate::scan::walk_source_files`]（gitignore
//! 感知 + 剪构建产物树；MUST NOT 自建递归、MUST NOT 复制第二份遍历），命名判据经
//! [`super::paths::is_generated_file_name`]（MUST NOT 另写后缀清单）。
//! 路径串一律经 [`super::display`]（跨 crate 唯一归一单点）。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::render::workspace_render;
use super::{display, ApiError};

/// 三类差异（进程内类型；出线由 [`super::artifact_check`] 投影为 `ArchiApiCheck`）。
///
/// 三列均为 repo 相对 POSIX 串；`mismatched` / `missing` 按 [`workspace_render`] 的
/// 输出序（契约 FQN 序 → 各元素 `.i.*`），`orphaned` 按路径字节序——同一稳定序是
/// 「CLI / IPC 两驱动面逐条相等」的可验形态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactDiff {
    /// 内容不符（文件在盘但字节与渲染结果不同）
    pub mismatched: Vec<String>,
    /// 应删未删（盘上存在、命名符合生成物判据、不在应生成集）
    pub orphaned: Vec<String>,
    /// 应生成未生成
    pub missing: Vec<String>,
}

/// 比对（零写入）：`mismatched` / `missing` 由应生成集逐份读盘分流，
/// `orphaned` 由盘上生成物集与应生成集的差集得出。
pub fn compare(root: &Path) -> Result<ArtifactDiff, ApiError> {
    let expected = workspace_render(root)?;
    let mut mismatched: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut expected_paths: BTreeSet<PathBuf> = BTreeSet::new();
    for file in &expected {
        expected_paths.insert(file.path.clone());
        match fs::read_to_string(&file.path) {
            Ok(actual) if actual == file.content => {}
            Ok(_) => mismatched.push(display(root, &file.path)),
            Err(_) => missing.push(display(root, &file.path)),
        }
    }
    let orphaned: Vec<String> = generated_files_on_disk(root)
        .into_iter()
        .filter(|path| !expected_paths.contains(path))
        .map(|path| display(root, &path))
        .collect();
    Ok(ArtifactDiff {
        mismatched,
        orphaned,
        missing,
    })
}

/// 盘上现有的**两类**生成物（`sorted` + `dedup` 前的原始集合）。
///
/// 生成物落**实现入口同级**，故可在仓库任意深度（`crates/infra/archi/src/lib.rs` →
/// `crates/infra/archi/src/lib.i.rs`、`views/welcome-view.tsx` → `views/welcome-view.i.ts`），
/// 枚举因而经 [`crate::scan::walk_source_files`]（与文件树同源，gitignore 感知）；命名
/// 判据只在 [`super::paths::is_generated_file_name`] 一处（含历史 `.i.tsx` / `.i.js` 形态
/// 的发现，它们同样该进孤儿扫描）。
///
/// **`<叶段>.schema.json` 不在枚举面**：它是手写真相（第二份资产），进孤儿扫描就会让每份
/// 手写接口文件全进 `orphaned`——症状是「全红」而不是「少一条」。
fn generated_files_on_disk(root: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = crate::scan::walk_source_files(root)
        .into_iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(super::paths::is_generated_file_name)
        })
        .collect();
    found.sort();
    found.dedup();
    found
}
