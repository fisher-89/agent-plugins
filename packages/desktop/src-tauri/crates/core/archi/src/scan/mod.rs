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
    ArchiExcludedFile, ArchiMatchedElement, ArchiScanReport, ArchiUnresolvedFile,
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
    /// import 声明原文 specifier（Rust 为规范化后的 use 路径；显式 crate 引用保留
    /// 前导 `::`）
    pub specifier: String,
    /// 声明起始行（1 起始）
    pub line: u32,
    /// 语句级 type-only 标注（`import type` / 全部 specifier 带 `type`；只标注，
    /// MUST NOT 因它豁免——逐名种类读 [`Self::type_names`]）
    pub type_only: bool,
    /// 被引入的符号名（去重 + 字典序；空 = 取不到名字——glob / `self` / default /
    /// namespace / `export *` 都不产名）
    pub names: Vec<String>,
    /// [`Self::names`] 中按**消费侧形态**判为类型依赖的子集（去重 + 字典序）：
    /// TS 读逐名 `type` 标记；Rust 是「未出现值引用」的名字。`names ∖ type_names`
    /// 即值依赖。
    pub type_names: Vec<String>,
    /// 名字不可枚举（Rust glob / TS namespace import / `export *`）：对账时按
    /// 「粒度不可判」处理——该元素对抑制 `declared ∖ used` 并产一条 `globImport`。
    pub name_blind: bool,
    /// 可见性重导出（Rust `pub use` / `pub(crate) use`；TS `export … from`）。Rust
    /// 重导出默认按值依赖归档（伴生类型名由 drift 侧按 `companion_map` 翻成类型）。
    pub reexport: bool,
}

impl ImportFact {
    /// 唯一构造点：名字的「去重 + 字典序」归一化在内（两套抽取器 MUST NOT 各写一份）。
    pub(crate) fn new(
        specifier: String,
        line: u32,
        type_only: bool,
        names: impl IntoIterator<Item = String>,
        type_names: impl IntoIterator<Item = String>,
        name_blind: bool,
        reexport: bool,
    ) -> ImportFact {
        let names = normalize_names(names);
        let type_names: Vec<String> = normalize_names(type_names)
            .into_iter()
            .filter(|name| names.contains(name))
            .collect();
        ImportFact {
            specifier,
            line,
            type_only,
            names,
            type_names,
            name_blind,
            reexport,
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
/// `from` 可以是任一 `path` 非空元素——归属不看 `path` 之外任何字段，定级在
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
    /// 名字中按消费侧形态判为类型依赖的子集（[`ImportFact::type_names`] 原样透传）
    pub type_names: Vec<String>,
    /// 名字不可枚举（[`ImportFact::name_blind`] 原样透传）
    pub name_blind: bool,
    /// 可见性重导出（[`ImportFact::reexport`] 原样透传）
    pub reexport: bool,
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
        // 生成物 `.i.*` 只作转写、不是手写消费：不从它们生产依赖事实（文件树照常
        // 展示；谓词单点见 `is_generated_file_name`）。
        if is_generated_file_name(&rel) {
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

    // ④ 归属（入口派生路径恒等命中 → 唯一最长前缀）：命中即入 `matchedFiles[]`——归属是
    //    事实面，不读元素档位；`unmatchedFiles[]` 因此只剩「真无主」一类（同根 / 同入口的
    //    模型在装载期已停摆，归属无唯一答案的形态到不了这里）。
    let owners = OwnerIndex::build(input.elements);
    let mut unmatched_files: Vec<String> = Vec::new();
    let mut matched_files: BTreeMap<String, Vec<String>> = BTreeMap::new();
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
            Owner::None => unmatched_files.push(rel.clone()),
        }
    }

    // ⑤ 逐文件抽取（按扩展名选解析器）→ specifier 落盘 → 目标归属 → 成边
    let mut ts = ts::TsResolver::new(input.root);
    let rust = rust::RustResolver::new(input.root).map_err(|error| match error {
        rust::RustError::Syntax(message) => CheckError::Syntax(message),
        rust::RustError::Invalid(message) => CheckError::Scan(message),
    })?;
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
                // 目标无主 → 丢弃该边（看不见的依赖不该变成红点；来源文件面已在
                // unmatched 留痕）
                Owner::None => continue,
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
                type_names: fact.type_names,
                name_blind: fact.name_blind,
                reexport: fact.reexport,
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

/// 文件名是否**形如生成物**（末段 `<主干>.i.<ext>`、`ext ∈ {rs, ts, tsx, js, jsx}`、
/// 主干非空）——生成物命名判据的**单点**（scan 的源文件枚举与孤儿扫描共用）。
///
/// **刻意比 [`crate::api::paths::generated_rel`] 宽**：落点只产 `.rs` / `.ts`，本判据
/// 要**发现**历史遗留的 `.i.tsx` / `.i.js`——它们是应当清理的旧生成物。
///
/// **扫描面 MUST NOT 从生成物生产依赖事实**：`.i.*` 的 `pub use` / `export type` 是
/// 生成器对 `$defs` 的转写，不是手写消费；把它当事实会让每个透明条目变成一条值边，
/// 也会与消费方自己的 import 重复计数。文件树仍可展示它们（遍历入口不变）。
pub(crate) fn is_generated_file_name(name: &str) -> bool {
    if !is_source_file(name) {
        return false;
    }
    let Some((stem, _)) = name.rsplit_once('.') else {
        return false;
    };
    stem.rsplit_once('.')
        .is_some_and(|(module, marker)| marker == "i" && !module.is_empty())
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
