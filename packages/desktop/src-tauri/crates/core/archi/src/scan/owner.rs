//! 归属单点（语言无关）：元素 `path` 条目归一后的**最长前缀匹配** + 生成物的
//! **入口派生路径恒等命中**。
//!
//! 归属是**纯事实**——不看 `path` 之外任何字段（归属与档位正交：所有 `path` 非空的元素都
//! 参与归属，`matched[]` 因此是全量），也不看判据面：
//! - 唯一最长 → [`Owner::Element`]；
//! - 无命中 → [`Owner::None`]。
//!
//! **归属无唯一答案的形态已在装载期停摆**：同名根（I7）与同入口（I8）是结构化诊断
//! （`duplicatePath`），那样的模型到不了本模块——故本模块只剩「有主 / 无主」两态，
//! MUST NOT 增设第三个「同长多命中」变体（它只会让前一句变成假话）。
//!
//! **`.i.<ext>` 生成物按入口派生路径的恒等命中判定**：生成物落**实现入口同级**
//! （`<入口目录>/<入口主干>.i.<ext>`），那条相对路径是 `entry` 的单值函数
//! （[`crate::api::paths::generated_rel`]），故归属查表即**归一路径 → FQN** 的
//! `BTreeMap` 命中——不经 `path`、不做候选并集、零启发式。查表未命中时按普通源文件走
//! 最长前缀（`normalize` / `prefix_matches` / `module_roots` / `contains_count` 语义逐字
//! 不变）。

use std::collections::{BTreeMap, BTreeSet};

use crate::api::paths::{generated_kind, generated_rel, language_of};
use crate::dto::ArchiElement;

/// 归属结果（封闭二值）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owner {
    /// 唯一命中（最长前缀或入口派生路径恒等命中）
    Element {
        /// 元素 FQN
        fqn: String,
    },
    /// 无元素认领
    None,
}

/// 归属命中的来源（封闭二值）：`Path` = 最长前缀命中某条 `path` 条目、
/// `Generated` = 生成物按入口派生路径的**恒等命中**（不经 `path`）。
///
/// **crate 内面**：实测无跨 crate 消费者（`infra/agent` 只吃 `resolve` 的 JSON），
/// 且 `&self` 接收器位契约表达不了——跨元素一律经 `ResolveMatch.via` 的 `string` 字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwnerVia {
    /// 最长前缀命中元素 `path` 条目
    Path,
    /// 生成物入口派生路径恒等命中
    Generated,
}

impl OwnerVia {
    /// 线格式 camelCase 词（agent 投影用；`owner_of` 的 `Owner` 面不带它）。
    pub fn as_str(self) -> &'static str {
        match self {
            OwnerVia::Path => "path",
            OwnerVia::Generated => "generated",
        }
    }
}

/// 归属的结构化结果（`resolve.matches` 直出的形态）：谁认领、命中哪一条、怎么命中。
///
/// **crate 内面**（同上）：它只是 `resolve` 的中间结构，不进线面。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OwnerMatch {
    /// 命中元素 FQN
    pub fqn: String,
    /// 命中的归一后 `path` 条目（`via = Generated` 时为 `None`——生成物不经 `path`）
    pub matched: Option<String>,
    /// 命中来源
    pub via: OwnerVia,
}

/// 归属索引（构建一次复用）：归一后的 `(元素 FQN, 前缀)` 条目表 + 生成物入口索引。
pub struct OwnerIndex {
    entries: Vec<OwnerEntry>,
    /// 生成物的 repo 相对路径 → 元素 FQN（入口派生路径的恒等命中表）
    generated: BTreeMap<String, String>,
}

/// 单条归属条目（归一后的前缀）。
struct OwnerEntry {
    fqn: String,
    prefix: String,
}

/// 路径归一：`\` → `/`、剥前导 `./`、去尾 `/`（元素 `path` 与磁盘相对路径同口径）。
fn normalize(path: &str) -> String {
    let unified = path.replace('\\', "/");
    let mut trimmed = unified.as_str();
    while let Some(rest) = trimmed.strip_prefix("./") {
        trimmed = rest;
    }
    trimmed.trim_end_matches('/').to_owned()
}

impl OwnerIndex {
    /// 构建归属索引：只收 `path` 非空元素（条目归一，空条目丢弃），并按入口建生成物索引。
    ///
    /// 生成物索引的同值后写覆盖**不可达**：同一入口被两元素声明由装载期停摆判据
    /// （`duplicatePath`）拦下，那样的模型到不了本函数。
    pub fn build(elements: &[ArchiElement]) -> OwnerIndex {
        let mut entries = Vec::new();
        let mut generated: BTreeMap<String, String> = BTreeMap::new();
        for element in elements {
            for path in &element.path {
                let prefix = normalize(path);
                if prefix.is_empty() {
                    continue;
                }
                entries.push(OwnerEntry {
                    fqn: element.fqn.clone(),
                    prefix,
                });
            }
            let Some(entry) = element.entry.as_deref() else {
                continue;
            };
            // `"none"` / 非法形态都在 `generated_rel` 与 `generated_kind` 内被挡下
            // （语言不可判 ⇒ 无生成物种类 ⇒ 无落点），本层零重复判据
            let Some(kind) = generated_kind(language_of(entry)) else {
                continue;
            };
            let Some(rel) = generated_rel(entry, kind) else {
                continue;
            };
            generated.insert(rel, element.fqn.clone());
        }
        OwnerIndex { entries, generated }
    }

    /// 归属：先按生成物入口索引**恒等命中**（`.i.<ext>` 不经 `path`），否则走最长前缀。
    ///
    /// 前缀判据 = `rel == prefix` 或 `rel.starts_with(prefix + "/")`（目录形态），或
    /// `rel == prefix`（文件型 `path`）。最长档按归一前缀的字符数取最大。
    ///
    /// **同长多命中不可达**：两条等长的归一前缀同时覆盖同一路径只可能因二者相等（前缀
    /// 相等即同根），而同根在装载期已停摆（`duplicatePath`）。故这里没有「不任选」的
    /// 候选集——`debug_assert` 抓违例，`MUST NOT` 增设第三态。
    pub fn owner_of(&self, rel_path: &str) -> Owner {
        match self.owner_match(rel_path) {
            Some(found) => Owner::Element { fqn: found.fqn },
            None => Owner::None,
        }
    }

    /// 归属的结构面：命中元素的 FQN + 命中的那条 `path` 条目 + 命中来源。
    ///
    /// 判据与 [`Self::owner_of`] **逐字同源**（后者是本函数的薄包装）：先生成物恒等
    /// 命中（`matched = None`），否则走最长前缀（`matched` = 该前缀条目）。
    pub(crate) fn owner_match(&self, rel_path: &str) -> Option<OwnerMatch> {
        let rel = normalize(rel_path);
        if let Some(fqn) = self.generated.get(&rel) {
            return Some(OwnerMatch {
                fqn: fqn.clone(),
                matched: None,
                via: OwnerVia::Generated,
            });
        }
        let mut best: Option<(usize, &OwnerEntry)> = None;
        for entry in &self.entries {
            if !prefix_matches(&rel, &entry.prefix) {
                continue;
            }
            let length = entry.prefix.chars().count();
            match best {
                Some((current, _)) if length < current => {}
                Some((current, keeper)) if length == current => {
                    debug_assert_eq!(
                        keeper.fqn, entry.fqn,
                        "同长多命中只可能来自同根，应在装载期停摆"
                    );
                }
                _ => best = Some((length, entry)),
            }
        }
        best.map(|(_, entry)| OwnerMatch {
            fqn: entry.fqn.clone(),
            matched: Some(entry.prefix.clone()),
            via: OwnerVia::Path,
        })
    }

    /// 模块根表：归一路径 → FQN 列表（每表项字典序去重）。`len == 1` 判
    /// `elementRoot`；文件树构造模块根节点的唯一来源。
    ///
    /// `len >= 2` 不可达（同根由装载期停摆拦下），调用方的守卫见
    /// [`crate::tree::mark_of`]。
    pub(crate) fn module_roots(&self) -> BTreeMap<&str, Vec<&str>> {
        let mut roots: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for entry in &self.entries {
            let fqns = roots.entry(entry.prefix.as_str()).or_default();
            if !fqns.contains(&entry.fqn.as_str()) {
                fqns.push(entry.fqn.as_str());
            }
        }
        for fqns in roots.values_mut() {
            fqns.sort_unstable();
        }
        roots
    }

    /// 后代模块数：模块根表中路径严格以 `"{path}/"` 开头的元素数（按 FQN 去重、
    /// 不含自身——自身 `prefix` 恰为 `path`，不满足严格前缀）。与 `mark` 正交。
    pub(crate) fn contains_count(&self, path: &str) -> u32 {
        let target = normalize(path);
        if target.is_empty() {
            return 0;
        }
        let prefix = format!("{target}/");
        let descendants: BTreeSet<&str> = self
            .entries
            .iter()
            .filter(|entry| entry.prefix.starts_with(&prefix))
            .map(|entry| entry.fqn.as_str())
            .collect();
        descendants.len() as u32
    }
}

/// 前缀判据（目录形态 `prefix + "/"` 与文件级 `path` 的全等形态）。
fn prefix_matches(rel: &str, prefix: &str) -> bool {
    rel == prefix
        || (rel.len() > prefix.len()
            && rel.starts_with(prefix)
            && rel.as_bytes().get(prefix.len()) == Some(&b'/'))
}
