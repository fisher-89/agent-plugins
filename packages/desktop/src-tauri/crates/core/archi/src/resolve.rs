//! 坐标层：文件 / 目录 / 元素集合 → 一份**坐标切片**（归属 · 区域 · 三资产在盘 · 缺口 ·
//! 邻居汇总组（整棵子树口径））。
//!
//! 它回答「手上这一把文件归谁管、这块目录里有哪些模块、三份资产在不在盘、缺什么、资产
//! 文件落在哪、邻居汇总组是谁」——是 proposal 锁范围与「文件 → 模块」的原语。
//!
//! 边界四条：
//! 1. **零解析、零扫代码、零 walk**：不读 schema 内容、不读 doc 正文、不遍历目录树
//!    （`region` 是纯前缀比较；`includeFiles` 才读 `path` 下的源文件清单）；
//! 2. **判据全部复用既有单点**：归属走 [`OwnerIndex::owner_match`]、`entry` 三态走
//!    [`crate::api::paths::entry_state`]、范围包含走 [`crate::api::paths::range_covers`]、
//!    `path` 基数走 [`ElementKind::requires_path`]——本模块只拼投影，MUST NOT 写第二份
//!    「什么算缺」；
//! 3. **只出事实不出政策**：`gaps` 是事实数组，零相位政策位；
//! 4. **响应类型由契约拥有**：`Resolve*` / `Region*` 一族是 `$defs` 生成的 struct（见
//!    `lib.i.rs`），本文件只填值，MUST NOT 另写同名类型；`entry` 走镜像 [`ResolveEntry`]
//!    （wire 与 `ArchiResolvedEntry` 逐字相同，映射在本文件）。
//!
//! 上限与截断单点在本文件：输入超限置 `truncated = true` 并保留计数位，MUST NOT 交给
//! 调用方的 JSON 结果截断（半截 JSON 不可读）。
//!
//! **在盘探测的边界**：`files` 入参先过 repo 相对形态闸（[`repo_relative`]）——`Path::join`
//! 对绝对路径是**替换** base、对 `..` 段是**上溯**，未校验的路径会让 `exists` 变成仓库外
//! 的任意文件存在性探测（八个 archi 工具无路径参数，`tools::input_path` 的沙箱改写面
//! 在这一层不介入）。`dirs` / `elements` 只参与前缀比较与模型查表，零读盘。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::api::paths::{self, EntryState};
use crate::dto::{self, ArchiElement, ElementKind};
use crate::graph::ModelGraph;
use crate::scan::exclude::ExcludeSet;
use crate::scan::owner::{OwnerIndex, OwnerMatch};
use crate::scan::posix;
use crate::{
    RegionEntry, RegionPartial, ResolveAsset, ResolveAssetFile, ResolveAssetFiles, ResolveAssets,
    ResolveCoverage, ResolveElement, ResolveEntry, ResolveGaps, ResolveInput, ResolveMatch,
    ResolveModel, ResolveNeighbor, ResolveNeighbors, ResolveRegion, ResolveReport,
};

/// 输入文件上限（超出即截断 + `truncated`，不 Err）。
const MAX_FILES: usize = 200;
/// 输入目录上限（同上）。
const MAX_DIRS: usize = 50;
/// 输入元素上限（同上：超限即截断 + `coverage.truncated`，不升格为 `Err`）。
const MAX_ELEMENTS: usize = 100;
/// 每元素每侧汇总组上限（整棵子树口径的邻域按对端归组后切组数）。
const MAX_NEIGHBORS: usize = 20;
/// `includeFiles` 每元素源文件上限。
const MAX_ELEMENT_FILES: usize = 40;
/// `region` 每类上限。
const MAX_REGION: usize = 50;

/// 坐标切片唯一入口：一次模型 load + 前缀比较 + 在盘判定。
///
/// 错误面（`String`，与 `dto` 同口径）：模型结构错 / 看护配置非法 / `files` 入参非
/// repo 相对 / 入参全空 / 元素不存在。空模型合法（全部 `matches[].element = null` +
/// `gaps.unowned`）；六处上限（含 `elements`）一律以 `truncated` 表达、零 `Err`。
pub fn resolve(root: &str, input: ResolveInput) -> Result<ResolveReport, String> {
    // 看护配置的契约签名收 `&str` 根（入口一次 `Path::new`，本函数内 `root` 随后
    // 遮蔽为 `&Path`）——先留住入口形态。
    let config_root = root;
    let root = Path::new(root);
    let loaded = dto::load(root);
    if !loaded.diagnostics.is_empty() {
        return Err(dto::diagnostics_error(&loaded.diagnostics));
    }
    let elements: Vec<ArchiElement> = loaded
        .graph
        .model()
        .elements
        .iter()
        .map(dto::to_element)
        .collect();
    let known: Vec<String> = elements.iter().map(|entry| entry.fqn.clone()).collect();
    let config = crate::drift::config::load_config(config_root, &known)?;
    let exclusions = ExcludeSet::build(&config.exclude)?;

    if input.dirs.is_empty() && input.files.is_empty() && input.elements.is_empty() {
        return Err(
            "入参缺失：files / dirs / elements 至少给一个（repo 相对文件路径 / 目录 / 元素 FQN）"
                .to_owned(),
        );
    }
    let elements_truncated = input.elements.len() > MAX_ELEMENTS;
    let mut truncated =
        input.files.len() > MAX_FILES || input.dirs.len() > MAX_DIRS || elements_truncated;

    let owners = OwnerIndex::build(&elements);
    let by_fqn: BTreeMap<&str, &ArchiElement> = elements
        .iter()
        .map(|element| (element.fqn.as_str(), element))
        .collect();

    let matches: Vec<ResolveMatch> = input
        .files
        .iter()
        .take(MAX_FILES)
        .map(|file| -> Result<ResolveMatch, String> {
            let rel = repo_relative(file)?;
            Ok(match_facts(root, &elements, &owners, &exclusions, &rel))
        })
        .collect::<Result<Vec<ResolveMatch>, String>>()?;

    let region = region_of(&elements, &loaded.graph, &input.dirs);
    let mut selected: BTreeSet<String> = matches
        .iter()
        .filter_map(|entry| entry.element.clone())
        .collect();
    for fqn in region
        .equal
        .iter()
        .map(|entry| &entry.fqn)
        .chain(region.inside.iter().map(|entry| &entry.fqn))
        .chain(region.partial.iter().map(|partial| &partial.fqn))
    {
        selected.insert(fqn.clone());
    }
    for fqn in input.elements.iter().take(MAX_ELEMENTS) {
        if !by_fqn.contains_key(fqn.as_str()) {
            return Err(format!(
                "元素不存在：{fqn}（模型共 {} 个元素）",
                elements.len()
            ));
        }
        selected.insert(fqn.clone());
    }

    let mut elements_out: Vec<ResolveElement> = Vec::with_capacity(selected.len());
    let mut gaps = ResolveGaps {
        unowned: Vec::new(),
        paths: Vec::new(),
        entries: Vec::new(),
        docs: Vec::new(),
        schemas: Vec::new(),
        generated: Vec::new(),
    };
    let mut asset_files = ResolveAssetFiles {
        model: Vec::new(),
        doc: Vec::new(),
        schema: Vec::new(),
        generated: Vec::new(),
    };
    for fqn in &selected {
        let Some(element) = by_fqn.get(fqn.as_str()) else {
            continue;
        };
        let (facts, files_truncated) =
            element_facts(root, &loaded.graph, &owners, element, input.include_files);
        truncated |= files_truncated;
        for gap in &facts.gaps {
            match gap.as_str() {
                "path" => gaps.paths.push(fqn.clone()),
                "entry" => gaps.entries.push(fqn.clone()),
                "doc" => gaps.docs.push(fqn.clone()),
                "schema" => gaps.schemas.push(fqn.clone()),
                "generated" => gaps.generated.push(fqn.clone()),
                _ => {}
            }
        }
        push_asset_files(&mut asset_files, &facts);
        elements_out.push(facts);
    }
    gaps.unowned = matches
        .iter()
        .filter(|entry| entry.element.is_none() && entry.source)
        .map(|entry| entry.file.clone())
        .collect();

    let coverage = ResolveCoverage {
        files: input.files.len() as i64,
        owned: matches
            .iter()
            .filter(|entry| entry.element.is_some())
            .count() as i64,
        unowned: matches
            .iter()
            .filter(|entry| entry.element.is_none())
            .count() as i64,
        excluded: matches
            .iter()
            .filter(|entry| entry.excluded.is_some())
            .count() as i64,
        elements: elements_out.len() as i64,
        truncated,
    };
    Ok(ResolveReport {
        model: ResolveModel {
            elements: elements.len() as i64,
            with_path: elements
                .iter()
                .filter(|element| !element.path.is_empty())
                .count() as i64,
            relations: loaded.graph.model().relations.len() as i64,
        },
        coverage,
        matches,
        elements: elements_out,
        asset_files,
        gaps,
        region,
    })
}

/// `files` 入参的形态闸：repo 相对 POSIX 路径才进在盘探测面。
///
/// `root.join(绝对路径)` 会**替换** base、`..` 段会**上溯**——放行即让 `exists` 退化成
/// 「仓库外任意文件存在性探测」。八个 archi 工具无路径参数（`tools::input_path` 恒
/// `None`），沙箱改写面在这一层不介入，故判据落在这里，且复用
/// [`paths::is_repo_relative`] 的唯一实现（MUST NOT 另写一份）。
fn repo_relative(file: &str) -> Result<String, String> {
    let rel = posix(file);
    if paths::is_repo_relative(&rel) {
        Ok(rel)
    } else {
        Err(format!(
            "files 入参非法：{file}（MUST 为 repo 相对 POSIX 路径：`/` 分隔、无绝对前缀 / 盘符 / `~`、无 `.` / `..` / 空段）"
        ))
    }
}

/// 单文件事实（归属 / 在盘 / 源码 / 排除 / 覆盖它的元素数）。`rel` 已过
/// [`repo_relative`] 的形态闸，`exists` 的拼路径因此不会越出仓库。
fn match_facts(
    root: &Path,
    elements: &[ArchiElement],
    owners: &OwnerIndex,
    exclusions: &ExcludeSet,
    rel: &str,
) -> ResolveMatch {
    let found: Option<OwnerMatch> = owners.owner_match(rel);
    ResolveMatch {
        exists: root.join(rel).exists(),
        source: crate::scan::is_source_file(rel),
        excluded: exclusions.matched(rel),
        contains_elements: elements
            .iter()
            .filter(|element| {
                element
                    .path
                    .iter()
                    .any(|path| paths::range_covers(path, rel))
            })
            .map(|element| element.fqn.as_str())
            .collect::<BTreeSet<&str>>()
            .len() as i64,
        element: found.as_ref().map(|found| found.fqn.clone()),
        via: found.as_ref().map(|found| found.via.as_str().to_owned()),
        matched: found.and_then(|found| found.matched),
        file: rel.to_owned(),
    }
}

/// 单元素事实（三资产在盘 + 自身缺口 + 邻居汇总组 + 可选源文件清单）。
///
/// 第二个返回值是「`files` 是否被截断」——与其余五处上限一样，留痕落
/// `ResolveCoverage.truncated`（见 [`owned_files`]）。
fn element_facts(
    root: &Path,
    graph: &ModelGraph,
    owners: &OwnerIndex,
    element: &ArchiElement,
    include_files: bool,
) -> (ResolveElement, bool) {
    let entry = entry_of(root, element);
    let assets = asset_facts(root, element);
    let mut element_gaps: Vec<String> = Vec::new();
    if element.kind.requires_path() && element.path.is_empty() {
        element_gaps.push("path".to_owned());
    }
    let entry_state = paths::entry_state(root, element);
    let entry_usable = matches!(entry_state, EntryState::Resolved { .. });
    let entry_ok = entry_usable
        || matches!(
            entry_state,
            EntryState::Absent(crate::dto::EntryAbsence::Disabled)
        );
    if !entry_ok {
        element_gaps.push("entry".to_owned());
    }
    if assets.applicable && !assets.doc.present {
        element_gaps.push("doc".to_owned());
    }
    if assets.applicable
        && matches!(element.api, crate::dto::ApiStatus::Declared)
        && !assets.schema.present
    {
        element_gaps.push("schema".to_owned());
    }
    if entry_usable && !assets.generated.present {
        element_gaps.push("generated".to_owned());
    }
    // 邻域走整棵子树的汇总组（与 `archi_detail` / IPC `rollup` 同源）；上限切的是组数
    let rollup = crate::graph::subtree_rollup(graph.model(), &element.fqn);
    let truncated = rollup.outgoing.len() > MAX_NEIGHBORS || rollup.incoming.len() > MAX_NEIGHBORS;
    let neighbor = |target: &str, description: &str| ResolveNeighbor {
        target: target.to_owned(),
        description: Some(description.to_owned()),
    };
    let neighbors = ResolveNeighbors {
        depends_on: rollup
            .outgoing
            .iter()
            .take(MAX_NEIGHBORS)
            .map(|group| neighbor(&group.target, &group.description))
            .collect(),
        depended_by: rollup
            .incoming
            .iter()
            .take(MAX_NEIGHBORS)
            .map(|group| neighbor(&group.target, &group.description))
            .collect(),
        truncated,
    };
    let prefix = format!("{}.", element.fqn);
    let owned = include_files.then(|| owned_files(root, owners, &element.fqn));
    let files_truncated = owned.as_ref().is_some_and(|(_, truncated)| *truncated);
    let facts = ResolveElement {
        fqn: element.fqn.clone(),
        kind: element.kind.as_str().to_owned(),
        summary: element.summary.clone(),
        model_file: element.model_file.clone(),
        model_line: i64::from(element.model_line),
        path: element.path.clone(),
        entry,
        children: graph
            .children(&element.fqn)
            .into_iter()
            .map(str::to_owned)
            .collect(),
        descendants: graph
            .model()
            .elements
            .iter()
            .filter(|candidate| candidate.fqn.starts_with(&prefix))
            .count() as i64,
        assets,
        gaps: element_gaps,
        neighbors,
        files: owned.map(|(files, _)| files),
    };
    (facts, files_truncated)
}

/// 入口三态的镜像映射：`ArchiResolvedEntry` → 契约的 `ResolveEntry`（wire 逐字相同，
/// `absence` 落线格式词）。
fn entry_of(root: &Path, element: &ArchiElement) -> ResolveEntry {
    let entry = dto::resolve_entry(root, element);
    ResolveEntry {
        path: entry.path,
        absence: entry.absence.map(|absence| absence.as_str().to_owned()),
        problem: entry.problem,
    }
}

/// 三资产在盘（`composite` / 无 `path` ⇒ `applicable = false`）。
fn asset_facts(root: &Path, element: &ArchiElement) -> ResolveAssets {
    let applicable = !element.path.is_empty() && !matches!(element.kind, ElementKind::Composite);
    if !applicable {
        return ResolveAssets {
            applicable: false,
            doc: ResolveAsset {
                path: None,
                present: false,
            },
            schema: ResolveAsset {
                path: None,
                present: false,
            },
            generated: ResolveAsset {
                path: None,
                present: false,
            },
        };
    }
    let doc = asset_of(paths::contract_path(root, &element.fqn), root);
    let schema = asset_of(paths::schema_path(root, &element.fqn), root);
    let generated = match paths::entry_state(root, element) {
        EntryState::Resolved { entry, .. } => {
            let kind = paths::generated_kind(paths::language_of(&entry));
            match kind.and_then(|kind| paths::generated_path(root, &entry, kind)) {
                Some(path) => asset_of(Some(path), root),
                None => ResolveAsset {
                    path: None,
                    present: false,
                },
            }
        }
        _ => ResolveAsset {
            path: None,
            present: false,
        },
    };
    ResolveAssets {
        applicable: true,
        doc,
        schema,
        generated,
    }
}

/// 单份资产的路径与在盘事实（`path` 派生不出 ⇒ 双空）。
fn asset_of(path: Option<std::path::PathBuf>, root: &Path) -> ResolveAsset {
    match path {
        Some(path) => ResolveAsset {
            present: path.is_file(),
            path: Some(crate::api::display(root, &path)),
        },
        None => ResolveAsset {
            path: None,
            present: false,
        },
    }
}

/// 元素拥有的源文件清单（`OwnerIndex` 同一归属判据；上限内字典序）。
///
/// 第二个返回值是「是否被 [`MAX_ELEMENT_FILES`] 截断」：`ResolveElement` 无该位，留痕
/// 统一落 `ResolveCoverage.truncated`（与其余五处上限同一个载体）。
fn owned_files(root: &Path, owners: &OwnerIndex, fqn: &str) -> (Vec<String>, bool) {
    let mut files: Vec<String> = crate::scan::walk_source_files(root)
        .into_iter()
        .filter_map(|file| {
            file.strip_prefix(root)
                .ok()
                .map(|rel| posix(&rel.to_string_lossy()))
        })
        .filter(|rel| crate::scan::is_source_file(rel))
        .filter(|rel| {
            owners
                .owner_match(rel)
                .is_some_and(|found| found.fqn == fqn)
        })
        .collect();
    files.sort();
    files.dedup();
    let truncated = files.len() > MAX_ELEMENT_FILES;
    files.truncate(MAX_ELEMENT_FILES);
    (files, truncated)
}

/// 资产落点入列（`model` 类与三资产各自一行；`present` 照实）。
fn push_asset_files(asset_files: &mut ResolveAssetFiles, element: &ResolveElement) {
    asset_files.model.push(ResolveAssetFile {
        element: element.fqn.clone(),
        path: element.model_file.clone(),
        present: true,
    });
    for (bucket, asset) in [
        (&mut asset_files.doc, &element.assets.doc),
        (&mut asset_files.schema, &element.assets.schema),
        (&mut asset_files.generated, &element.assets.generated),
    ] {
        let Some(path) = asset.path.clone() else {
            continue;
        };
        bucket.push(ResolveAssetFile {
            element: element.fqn.clone(),
            path,
            present: asset.present,
        });
    }
}

/// 区域四类（纯前缀比较，零 walk）。
///
/// 两侧一律先经 [`paths::normalize_root`] 归一（`\` → `/`、剥前导 `./`、**去尾 `/`**）再
/// 比较——`equal` 的判据是「归一后相等」，只用不剥尾 `/` 的 `posix` 会让 `./src/q/` 与
/// `src/q` 永不相等、`equal` 恒空。出线的 `paths` / `insidePaths` / `outsidePaths` 仍是
/// 模型 `path` 条目**原文**（`RegionEntry` 的读面口径），归一只在比较面用。
fn region_of(elements: &[ArchiElement], graph: &ModelGraph, query: &[String]) -> ResolveRegion {
    let mut region = ResolveRegion {
        query: query
            .iter()
            .take(MAX_DIRS)
            .map(|entry| paths::normalize_root(entry))
            .collect(),
        equal: Vec::new(),
        inside: Vec::new(),
        partial: Vec::new(),
        containing: Vec::new(),
        truncated: false,
    };
    if region.query.is_empty() {
        return region;
    }
    let mut ordered: Vec<&ArchiElement> = elements.iter().collect();
    ordered.sort_by(|left, right| left.fqn.cmp(&right.fqn));
    for element in ordered {
        if element.path.is_empty() {
            continue;
        }
        let mut equal_paths: Vec<String> = Vec::new();
        let mut inside_paths: Vec<String> = Vec::new();
        let mut containing_paths: Vec<String> = Vec::new();
        let mut outside_paths: Vec<String> = Vec::new();
        for path in &element.path {
            let normalized = paths::normalize_root(path);
            let mut classified = false;
            for target in &region.query {
                if &normalized == target {
                    equal_paths.push(path.clone());
                    classified = true;
                    break;
                }
                if paths::range_covers(target, &normalized) {
                    inside_paths.push(path.clone());
                    classified = true;
                    break;
                }
                if paths::range_covers(&normalized, target) {
                    containing_paths.push(path.clone());
                    classified = true;
                    break;
                }
            }
            if !classified {
                outside_paths.push(path.clone());
            }
        }
        let entry = |paths: Vec<String>| RegionEntry {
            fqn: element.fqn.clone(),
            paths,
            children: graph.children(&element.fqn).len() as i64,
        };
        if !equal_paths.is_empty() {
            region.equal.push(entry(equal_paths));
        } else if !inside_paths.is_empty() && outside_paths.is_empty() {
            region.inside.push(entry(inside_paths));
        } else if !inside_paths.is_empty() {
            region.partial.push(RegionPartial {
                fqn: element.fqn.clone(),
                inside_paths,
                outside_paths,
            });
        } else if !containing_paths.is_empty() {
            region.containing.push(entry(containing_paths));
        }
    }
    region.truncated = [
        region.equal.len(),
        region.inside.len(),
        region.partial.len(),
        region.containing.len(),
    ]
    .iter()
    .any(|count| *count > MAX_REGION);
    region.equal.truncate(MAX_REGION);
    region.inside.truncate(MAX_REGION);
    region.partial.truncate(MAX_REGION);
    region.containing.truncate(MAX_REGION);
    region
}
