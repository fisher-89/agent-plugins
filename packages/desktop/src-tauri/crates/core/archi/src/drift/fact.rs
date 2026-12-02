//! 元素事实单点：判据档位的**第二入参**（「元素是否有代码」与「该元素的依赖事实取不
//! 取得到」）。
//!
//! 三个查询同源供两侧消费：`drift`（①/①ᵃ 的 P3 家族）与 `api`（`apiMissing` /
//! `apiSignatureMismatch` 的 P3 家族）。`api` MUST NOT 依赖 `drift` 的判定内部，故本模块
//! 与 [`super::mod`] 同级、只依赖 `scan` / `dto` / [`super::report`] 的类型。
//!
//! **判据是「`path` 下存在至少一个源文件」**（与扫描面同源：`walk_source_files` + 既有
//! 归属逻辑）。两条 MUST NOT 逐字沿用契约：**不读 `entry`**（`entry_state` 的 `Resolved`
//! 只说明生成面信任声明，文件可能不在盘）、**不含「能编过」**（编译错归静态检查，两个
//! 检查各管一段）。本模块零 `entry_state` 调用、零 `cargo`、零进程。
//!
//! 边界：纯读盘、零写盘、零 spawn。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::dto::ArchiElement;
use crate::scan::owner::{Owner, OwnerIndex};
use crate::scan::{is_source_file, posix, walk_source_files, DependencyEdge};

use super::report::ArchiUnresolvedFile;

/// 一次判定所需的元素级事实（构建后只读）。
///
/// `with_code` / `unresolved` 是 FQN 集合；`unresolved_notes` 保留命中成因（`file：
/// message`），供判据的降级文案点名——契约要求「`message` SHALL 点名命中的 file /
/// message」，而集合本身写不出这句。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ElementFacts {
    with_code: BTreeSet<String>,
    unresolved: BTreeMap<String, Vec<String>>,
}

impl ElementFacts {
    /// 批量构建（`element_has_code` 的批量形态）：**一次** [`walk_source_files`] + **一次**
    /// [`OwnerIndex::build`]。
    ///
    /// **排除约定不参与**：`exclude` / `.gitignore` 之外的排除矩阵是判据面的排除，不是
    /// 「代码在不在」的权威；`scan.matched[]` 更是归属结果（含排除），MUST NOT 拿它反推。
    pub fn build(
        root: &Path,
        elements: &[ArchiElement],
        unresolved_files: &[ArchiUnresolvedFile],
    ) -> ElementFacts {
        let owners = OwnerIndex::build(elements);
        let mut with_code: BTreeSet<String> = BTreeSet::new();
        for file in walk_source_files(root) {
            let Ok(rel) = file.strip_prefix(root) else {
                continue;
            };
            let rel = posix(&rel.to_string_lossy());
            if !is_source_file(&rel) {
                continue;
            }
            if let Owner::Element { fqn } = owners.owner_of(&rel) {
                with_code.insert(fqn);
            }
        }
        let mut unresolved: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for entry in unresolved_files {
            let Owner::Element { fqn } = owners.owner_of(&posix(&entry.file)) else {
                continue;
            };
            let note = format!("{}：{}", entry.file, entry.message);
            let notes = unresolved.entry(fqn).or_default();
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        ElementFacts {
            with_code,
            unresolved,
        }
    }

    /// `path` 下是否有代码（P3 两档的入参）。
    pub fn has_code(&self, fqn: &str) -> bool {
        self.with_code.contains(fqn)
    }

    /// 该元素是否命中本次扫描的 `unresolved[]`（P3 的「不可判」降级入参）。
    pub fn unresolved(&self, fqn: &str) -> bool {
        self.unresolved.contains_key(fqn)
    }

    /// 「不可判」降级的成因清单（`file：message`，字典序去重）。
    pub fn unresolved_notes(&self, fqn: &str) -> &[String] {
        self.unresolved.get(fqn).map_or(&[], Vec::as_slice)
    }
}

/// 单元素形态（[`ElementFacts::build`] 的单元素包装）：判据语义的单点。
pub fn element_has_code(root: &Path, element: &ArchiElement) -> bool {
    ElementFacts::build(root, std::slice::from_ref(element), &[]).has_code(&element.fqn)
}

/// 该元素作为**引入方**在本次扫描里是否有 ≥1 条跨元素事实。
///
/// 第三降级（「依赖事实取不到」）的机械判据：只读扫描事实，零语言 / 目录 / `kind` /
/// 模型来源启发式——由 Cargo 清单派生边的后端元素在这条判据上天然零事实，缺证据 MUST
/// NOT 被读成缺实现。
pub fn has_import_facts(edges: &[DependencyEdge], fqn: &str) -> bool {
    edges.iter().any(|edge| edge.from == fqn)
}
