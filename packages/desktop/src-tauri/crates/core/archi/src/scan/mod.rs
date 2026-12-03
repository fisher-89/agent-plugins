//! 扫描编排：源文件枚举（gitignore 感知）→ 排除 → 归属 → 逐文件依赖抽取（两套
//! 解析器）→ 跨元素边聚合 → 报告事实成型。
//!
//! **只出事实，不出结论**：文件归属、按目标聚合的跨元素依赖、排除 / 未解析留痕
//! 与内联豁免标记都在这里；对账、定级、豁免裁决与 `status` 推导归
//! [`crate::drift`]（判定单源）。
//!
//! 边界：纯读盘、**零写盘**、**零 spawn**、**零工作区配置读取**。

pub mod exclude;
pub mod owner;
pub mod rust;
pub mod ts;

use std::collections::BTreeMap;
use std::path::Path;

use foundation::cancel::CancelFlag;
use ignore::WalkBuilder;

use crate::drift::report::{
    ArchiDriftEntry, ArchiDriftKind, ArchiDriftOccurrence, ArchiExcludedFile, ArchiMatchedElement,
    ArchiScanReport, ArchiUnresolvedFile,
};
use crate::drift::CheckError;
use crate::dto::ArchiElement;

use exclude::ExcludeSet;
use owner::{Owner, OwnerIndex};

/// 源文件扩展名（四种 TS/JS + `.rs`）。
const SOURCE_EXTENSIONS: [&str; 5] = ["ts", "tsx", "js", "jsx", "rs"];

/// 内联豁免注释前缀（`// archi-ignore-next-line: <reason>`）。
const INLINE_IGNORE_PREFIX: &str = "// archi-ignore-next-line:";

/// 每多少个文件轮询一次取消标志（检查本身毫秒级，取消只在扫描长尾时命中）。
const CANCEL_POLL_INTERVAL: usize = 16;

/// 两套解析器的共同产出形状（单条 import 事实）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFact {
    /// import 声明原文 specifier（Rust 为规范化后的 use 路径）
    pub specifier: String,
    /// 声明起始行（1 起始）
    pub line: u32,
    /// 是否 type-only（只标注，MUST NOT 因它豁免）
    pub type_only: bool,
    /// 被引入的符号名（去重 + 字典序；空 = 取不到名字——glob / `self` / default /
    /// namespace / `export *` 都不产名）
    pub names: Vec<String>,
}

impl ImportFact {
    /// 唯一构造点：名字的「去重 + 字典序」归一化在内（两套抽取器 MUST NOT 各写一份）。
    pub(crate) fn new(
        specifier: String,
        line: u32,
        type_only: bool,
        names: impl IntoIterator<Item = String>,
    ) -> ImportFact {
        ImportFact {
            specifier,
            line,
            type_only,
            names: normalize_names(names),
        }
    }
}

/// 名字并集归一（去重 + 字典序）：[`ImportFact::new`] 与 `drift::edge_names` 共用的
/// **唯一实现**。
pub(crate) fn normalize_names(names: impl IntoIterator<Item = String>) -> Vec<String> {
    names
        .into_iter()
        .collect::<std::collections::BTreeSet<String>>()
        .into_iter()
        .collect()
}

/// 跨元素依赖事实（已剔除同元素内边；目标不可归属的边不在此列）。
///
/// `from` 可以是任一 `path` 非空元素——归属不看元素 `gate` 档，定级在
/// [`crate::drift`] 侧按判据类别 × 元素事实处理。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyEdge {
    /// 引入方元素 FQN
    pub from: String,
    /// 被引入元素 FQN
    pub to: String,
    /// 命中文件（repo 相对 POSIX）
    pub file: String,
    /// 命中行（1 起始）
    pub line: u32,
    /// 原文 specifier
    pub specifier: String,
    /// 是否 type-only
    pub type_only: bool,
    /// 内联豁免理由（`// archi-ignore-next-line: <reason>`；空 reason 视为未标记）
    pub inline_ignore: Option<String>,
    /// 被引入的符号名（[`ImportFact::names`] 原样透传；空 = 取不到名字）
    pub names: Vec<String>,
}

/// 扫描入参（观察根 + 可选文件白名单 + 配置排除 + 取消标志 + 已建好的模型元素表）。
///
/// `elements` 由调用方（[`crate::drift::check`]）经 `dto::graph_view` 单点取来后
/// 传入——扫描面 MUST NOT 二次读模型、二次建图（图单点构建纪律）。
///
/// `files` 是**扫描范围白名单**（`None` = 全仓，判定面的唯一口径；`Some(list)` = 只扫
/// 清单内的源文件，供 `relation` 的按需事实取样）。它不是第二个模式轴：不进报告、不参与
/// 定级、不由版本控制派生。
pub struct ScanInput<'a> {
    /// 观察根（模型与源码同根）
    pub root: &'a Path,
    /// 扫描范围白名单（`None` = 全仓）
    pub files: Option<&'a [String]>,
    /// 架构域配置的 `exclude` 追加项（默认约定之外的追加，不替换）
    pub exclude: &'a [String],
    /// 模型元素表（归属索引构建源）
    pub elements: &'a [ArchiElement],
    /// 取消标志（枚举与解析循环内轮询）
    pub cancel: CancelFlag,
}

/// 扫描产出（事实面）。
pub struct ScanOutcome {
    /// 扫描面事实
    pub report: ArchiScanReport,
    /// 扫描侧留痕条目（`ambiguousOwner` 事实，**按候选集聚合成一条**；`drift` 只按档位
    /// 归置，不重算归属）
    pub findings: Vec<ArchiDriftEntry>,
    /// 跨元素依赖事实（已剔除同元素内边）
    pub edges: Vec<DependencyEdge>,
}

/// 扫描一次：枚举 → 排除 → 归属 → 抽取 → 聚合。
///
/// 取消置位 → `Err(CheckError::Stopped)`（遍历 / 解析循环内轮询）；配置排除非法
/// → `Err(CheckError::Scan)`。
pub fn scan(input: ScanInput<'_>) -> Result<ScanOutcome, CheckError> {
    let exclusions = ExcludeSet::build(input.exclude).map_err(CheckError::Scan)?;
    let allowed: Option<std::collections::BTreeSet<String>> = input
        .files
        .map(|files| files.iter().map(|entry| posix(entry)).collect());

    // ① 枚举（gitignore 感知；只收五种源文件扩展名）
    let mut candidates: Vec<String> = Vec::new();
    for (index, entry) in walk_source_files(input.root).into_iter().enumerate() {
        if index.is_multiple_of(CANCEL_POLL_INTERVAL) && input.cancel.is_set() {
            return Err(CheckError::Stopped);
        }
        let rel = match entry.strip_prefix(input.root) {
            Ok(rel) => posix(&rel.to_string_lossy()),
            Err(_) => continue,
        };
        if !is_source_file(&rel) {
            continue;
        }
        // ② 范围过滤（给了白名单就只留清单内的源文件；全仓口径恒 `None`）
        if allowed.as_ref().is_some_and(|files| !files.contains(&rel)) {
            continue;
        }
        candidates.push(rel);
    }
    candidates.sort();
    candidates.dedup();

    // ③ 排除矩阵（逐文件匹配 → 逐条留痕）
    let mut excluded: Vec<ArchiExcludedFile> = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    for rel in candidates {
        match exclusions.matched(&rel) {
            Some(rule) => excluded.push(ArchiExcludedFile { file: rel, rule }),
            None => kept.push(rel),
        }
    }

    // ④ 归属（唯一最长前缀）：命中即入 `matchedFiles[]`——归属是事实面，不读元素档位；
    //    `unmatchedFiles[]` 因此只剩「真无主」与「归属不确定」两类。
    //
    //    **`ambiguousOwner` 按候选集聚合成一条**（升档到 `errors[]` 之后，一次模型笔误
    //    不该产 N 条违例）：键直接用 `owner_of` 给出的候选集（`OwnerIndex` 内部是
    //    `BTreeMap`，已是字典序去重，故不重排、不再归一），值是命中该候选集的文件。
    //    `unmatchedFiles[]` 仍**逐文件**留痕——它是事实投影，MUST NOT 跟着聚合。
    let owners = OwnerIndex::build(input.elements);
    let mut unmatched_files: Vec<String> = Vec::new();
    let mut findings: Vec<ArchiDriftEntry> = Vec::new();
    let mut matched_files: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut ambiguous: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    let mut owned: Vec<(String, String)> = Vec::new();
    for rel in &kept {
        match owners.owner_of(rel) {
            Owner::Element { fqn } => {
                matched_files
                    .entry(fqn.clone())
                    .or_default()
                    .push(rel.clone());
                owned.push((rel.clone(), fqn));
            }
            Owner::Ambiguous(candidates) => {
                unmatched_files.push(rel.clone());
                ambiguous.entry(candidates).or_default().push(rel.clone());
            }
            Owner::None => unmatched_files.push(rel.clone()),
        }
    }
    // 组间序由键序（候选集字典序）决定、组内序由 `kept` 的既有字典序决定 ⇒ 报告字节确定。
    // 组内不截断（`clip` 兜底在反馈装配侧，事实面不丢文件）。
    for (candidates, files) in ambiguous {
        findings.push(ArchiDriftEntry {
            kind: ArchiDriftKind::AmbiguousOwner,
            from: None,
            to: None,
            gate: None,
            message: format!(
                "归属不确定：{} 个文件的路径同时命中 {} 个元素的同长 path 前缀（{}）——\
                 不任选，不参与判定",
                files.len(),
                candidates.len(),
                candidates.join(" / ")
            ),
            occurrences: files
                .into_iter()
                .map(|file| ArchiDriftOccurrence {
                    file,
                    line: 0,
                    specifier: None,
                    type_only: false,
                })
                .collect(),
        });
    }

    // ⑤ 逐文件抽取（按扩展名选解析器）→ specifier 落盘 → 目标归属 → 成边
    let mut ts = ts::TsResolver::new(input.root);
    let rust = rust::RustResolver::new(input.root).map_err(CheckError::Scan)?;
    let mut unresolved: Vec<ArchiUnresolvedFile> = rust.unresolved().to_vec();
    let mut edges: Vec<DependencyEdge> = Vec::new();
    for (position, (rel, from)) in owned.iter().enumerate() {
        if position % CANCEL_POLL_INTERVAL == 0 && input.cancel.is_set() {
            return Err(CheckError::Stopped);
        }
        let full = input.root.join(rel);
        let source = match std::fs::read_to_string(&full) {
            Ok(source) => source,
            Err(error) => {
                unresolved.push(ArchiUnresolvedFile {
                    file: rel.clone(),
                    specifier: None,
                    message: format!("源文件读取失败：{error}"),
                });
                continue;
            }
        };
        let (facts, mut file_unresolved) = if rel.ends_with(".rs") {
            rust.extract(rel, &source)
        } else {
            ts.extract(rel, &source)
        };
        unresolved.append(&mut file_unresolved);
        for fact in facts {
            let Some(target_rel) = resolve(&mut ts, &rust, rel, &fact.specifier) else {
                continue;
            };
            let to = match owners.owner_of(&target_rel) {
                // 目标归属：唯一命中即可作 `to`
                Owner::Element { fqn } => fqn,
                // 目标不可归属（不确定 / 无命中）→ 丢弃该边（看不见的依赖不该
                // 变成红点；来源文件面已在 unmatched 留痕）
                Owner::Ambiguous(_) | Owner::None => continue,
            };
            if &to == from {
                // 同元素内不报（跨元素边界才是判定对象）
                continue;
            }
            edges.push(DependencyEdge {
                from: from.clone(),
                to,
                file: rel.clone(),
                line: fact.line,
                specifier: fact.specifier.clone(),
                type_only: fact.type_only,
                inline_ignore: inline_ignore(&source, fact.line),
                names: fact.names,
            });
        }
    }

    // ⑥ 归属聚合（元素 FQN 字典序、`files` 路径字典序）
    let matched: Vec<ArchiMatchedElement> = matched_files
        .into_iter()
        .map(|(element, mut files)| {
            files.sort();
            files.dedup();
            ArchiMatchedElement { element, files }
        })
        .collect();
    unmatched_files.sort();
    unmatched_files.dedup();

    Ok(ScanOutcome {
        report: ArchiScanReport {
            scanned_files: kept.len() as u32,
            excluded,
            unmatched_files,
            matched,
            unresolved,
        },
        findings,
        edges,
    })
}

/// 内联豁免判定：取该行与其上一行（1 起始），`trim` 后匹配前缀
/// `// archi-ignore-next-line:`，冒号后非空即 reason（空 reason 视为未标记）。
pub(crate) fn inline_ignore(source: &str, line: u32) -> Option<String> {
    if line == 0 {
        return None;
    }
    let lines: Vec<&str> = source.lines().collect();
    let index = line as usize - 1;
    // 该行与其上一行（顺序：上一行优先——注释写在 import 的上一行是主用法）
    for candidate in [index.checked_sub(1), Some(index)].into_iter().flatten() {
        let Some(text) = lines.get(candidate) else {
            continue;
        };
        let trimmed = text.trim();
        if let Some(rest) = trimmed.strip_prefix(INLINE_IGNORE_PREFIX) {
            let reason = rest.trim();
            if !reason.is_empty() {
                return Some(reason.to_owned());
            }
        }
    }
    None
}

/// gitignore 感知的目录遍历（跳过隐藏项与构建 / 依赖产物树）。MUST NOT 逐目录
/// `read_dir` 自建遍历。
///
/// 供文件树（[`crate::tree`]）复用：语义零变化，MUST NOT 复制第二份遍历。
pub(crate) fn walk_source_files(root: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let walker = WalkBuilder::new(root)
        .hidden(true)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .ignore(true)
        .parents(true)
        .filter_entry(|entry| {
            let name = entry.file_name().to_string_lossy();
            !matches!(
                name.as_ref(),
                "target" | "node_modules" | "dist" | "build" | ".git"
            )
        })
        .build();
    for entry in walker.flatten() {
        if entry.file_type().is_some_and(|kind| kind.is_file()) {
            files.push(entry.into_path());
        }
    }
    files
}

/// 扩展名是否属于扫描面（四种 TS/JS + `.rs`）。供文件树复用：语义零变化，
/// MUST NOT 另写扩展名清单。
pub(crate) fn is_source_file(rel: &str) -> bool {
    match rel.rsplit_once('.') {
        Some((_, extension)) => SOURCE_EXTENSIONS.contains(&extension),
        None => false,
    }
}

/// 路径归一为 repo 相对 POSIX 形态（`\` → `/`、剥前导 `./`）。供文件树复用：
/// 语义零变化，MUST NOT 复制第二份归一。
pub(crate) fn posix(path: &str) -> String {
    let unified = path.replace('\\', "/");
    let mut trimmed = unified.as_str();
    while let Some(rest) = trimmed.strip_prefix("./") {
        trimmed = rest;
    }
    trimmed.to_owned()
}

/// 按扩展名分派两套解析器的 specifier → **repo 相对 POSIX 路径**（不在观察根内
/// → `None`：越界依赖不进判定面）。
fn resolve(
    ts: &mut ts::TsResolver,
    rust: &rust::RustResolver,
    file_rel: &str,
    specifier: &str,
) -> Option<String> {
    if file_rel.ends_with(".rs") {
        rust.resolve(file_rel, specifier)
    } else {
        ts.resolve(file_rel, specifier)
    }
}

#[cfg(test)]
mod exclude_test;
#[cfg(test)]
mod mod_test;
#[cfg(test)]
mod owner_test;
#[cfg(test)]
mod rust_test;
#[cfg(test)]
mod ts_test;
