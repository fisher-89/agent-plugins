#[path = "graph.i.rs"]
pub mod api_gen;
use std::collections::{BTreeMap, BTreeSet};

use petgraph::algo::tarjan_scc;
use petgraph::graph::{DiGraph, NodeIndex};

use foundation::layout::archi_models_rel_dir;

use crate::api::paths;
use crate::dto::DiagnosticKind;
use crate::model::{Diagnostic, Model, Relation};

/// 内存架构图（唯一构建点产物；非 `Clone`——单点持有语义）。
pub struct ModelGraph {
    /// 模型本体（图与模型同体：拿不到独立副本即无从再建一份图）
    model: Model,
    /// FQN → 节点下标
    node_of: BTreeMap<String, NodeIndex>,
    /// 节点下标 → FQN
    fqn_of: Vec<String>,
    /// 关系边（仅两端皆已声明者入图）
    graph: DiGraph<(), ()>,
    /// FQN → 出边在 `model.relations` 内的下标
    out_edges: BTreeMap<String, Vec<usize>>,
    /// FQN → 入边在 `model.relations` 内的下标
    in_edges: BTreeMap<String, Vec<usize>>,
}

/// 1-hop 邻域三项（出边 / 入边 / 直接子元素）。
pub struct Neighborhood<'a> {
    /// 出边（按 `(from, to)` 字典序）
    pub depends_on: Vec<&'a Relation>,
    /// 入边（按 `(from, to)` 字典序）
    pub depended_by: Vec<&'a Relation>,
    /// 直接子元素 FQN（字典序）
    pub children: Vec<&'a str>,
}

/// 汇总组的贡献叶子边（模型 `(from, to)` 序）。
pub struct RollupEdge {
    /// 实际起点元素 FQN（子树内）
    pub from: String,
    /// 实际终点元素 FQN（子树内）
    pub to: String,
}

/// 整棵子树口径的邻居汇总组：子树与一个外部对端之间的全部叶子边。
pub struct RollupGroup {
    /// 对端元素 FQN（出向 = `to`、入向 = `from`）
    pub target: String,
    /// 贡献子边拼接说明：每条子边一行 `[<实际from> -> <实际to>]\n <desc>\n`（按模型
    /// `(from, to)` 序；`desc` 缺省时头行仍在、正文行缺）
    pub description: String,
    /// 组内 `apis` 并集（去重 + 字典序）
    pub apis: Vec<String>,
    /// 组内 `types` 并集（去重 + 字典序）
    pub types: Vec<String>,
    /// 贡献叶子边（模型 `(from, to)` 序）
    pub edges: Vec<RollupEdge>,
}

/// 出 / 入向两组汇总组（组序按 `target` 字典序）。
pub struct SubtreeRollup {
    /// 出向汇总组（T 内指向 T 外按 `to` 归组）
    pub outgoing: Vec<RollupGroup>,
    /// 入向汇总组（T 外指向 T 内按 `from` 归组）
    pub incoming: Vec<RollupGroup>,
}

/// 整棵子树切片：T（`tree`）、T ∪ 跨界端点（`members`）与触及 T 的三桶叶子边。
pub struct SubtreeSlice<'a> {
    /// 子树 T 的 FQN（字典序）
    pub tree: Vec<&'a str>,
    /// 切片成员（T ∪ 跨界端点；FQN 字典序）
    pub members: Vec<&'a str>,
    /// 两端皆在 T 内的叶子边（`(from, to)` 字典序）
    pub internal: Vec<&'a Relation>,
    /// T 外 → T 内的叶子边（`(from, to)` 字典序）
    pub incoming: Vec<&'a Relation>,
    /// T 内 → T 外的叶子边（`(from, to)` 字典序）
    pub outgoing: Vec<&'a Relation>,
}

impl ModelGraph {
    /// 唯一建图点：元素建节点、关系建边（仅两端皆已声明者入图；未定义引用的边
    /// 不入图——留给 `unknownReference` 诊断）。
    pub fn build(model: Model) -> ModelGraph {
        let mut graph: DiGraph<(), ()> = DiGraph::new();
        let mut node_of: BTreeMap<String, NodeIndex> = BTreeMap::new();
        let mut fqn_of: Vec<String> = Vec::with_capacity(model.elements.len());
        for element in &model.elements {
            let index = graph.add_node(());
            node_of.insert(element.fqn.clone(), index);
            fqn_of.push(element.fqn.clone());
        }
        let mut out_edges: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut in_edges: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, relation) in model.relations.iter().enumerate() {
            let (Some(from), Some(to)) = (
                node_of.get(&relation.from).copied(),
                node_of.get(&relation.to).copied(),
            ) else {
                continue;
            };
            graph.add_edge(from, to, ());
            out_edges
                .entry(relation.from.clone())
                .or_default()
                .push(index);
            in_edges.entry(relation.to.clone()).or_default().push(index);
        }
        ModelGraph {
            model,
            node_of,
            fqn_of,
            graph,
            out_edges,
            in_edges,
        }
    }

    /// 模型只读访问（避免 `(model, graph)` 双参数形态）。
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// 出边（按 `(from, to)` 字典序）。
    pub fn depends_on(&self, fqn: &str) -> Vec<&Relation> {
        self.relations_of(&self.out_edges, fqn)
    }

    /// 入边（按 `(from, to)` 字典序）。
    pub fn depended_by(&self, fqn: &str) -> Vec<&Relation> {
        self.relations_of(&self.in_edges, fqn)
    }

    /// 下标表 → 关系引用清单（稳定序单点）。
    fn relations_of(&self, table: &BTreeMap<String, Vec<usize>>, fqn: &str) -> Vec<&Relation> {
        let mut relations: Vec<&Relation> = table
            .get(fqn)
            .map(|indices| {
                indices
                    .iter()
                    .filter_map(|index| self.model.relations.get(*index))
                    .collect()
            })
            .unwrap_or_default();
        relations.sort_by(|left, right| {
            left.from
                .cmp(&right.from)
                .then_with(|| left.to.cmp(&right.to))
        });
        relations
    }

    /// 直接子元素（FQN 前缀一级，字典序）。
    pub fn children(&self, fqn: &str) -> Vec<&str> {
        let prefix = format!("{fqn}.");
        let mut children: Vec<&str> = self
            .model
            .elements
            .iter()
            .filter(|element| {
                element
                    .fqn
                    .strip_prefix(&prefix)
                    .is_some_and(|rest| !rest.contains('.'))
            })
            .map(|element| element.fqn.as_str())
            .collect();
        children.sort_unstable();
        children
    }

    /// 1-hop 邻域（三项组合，零二次图遍历）。
    pub fn neighborhood(&self, fqn: &str) -> Neighborhood<'_> {
        Neighborhood {
            depends_on: self.depends_on(fqn),
            depended_by: self.depended_by(fqn),
            children: self.children(fqn),
        }
    }

    /// 八类自实现结构诊断（一次列全、顺序固定：文件身份错位 → 出边归属错位 → 孤儿
    /// 层级 → 成环 → 依赖祖先 → 未定义引用 → 越界（`path` / `entry` / `api`） → 重复的
    /// 根 / 入口 / 协议地址；各带 `file` + `line`）。
    ///
    /// 前两类是 O(n) 单趟的「声明位置」不变量（文件即身份：每元素一份 toml、出边住
    /// `from` 自己的文件）——图判据（成环 / 祖先）不在身份不可信的模型上判。
    ///
    /// 末两组是归属无定义判据（I4 / I7 / I8 / I9）：归属函数在那里没有唯一答案，
    /// 故模型整体停摆（`graph_view` 清空 `elements` / `relations`），检查期再也见不到那样
    /// 的图。归一与前缀比较一律经 [`paths`] 的单点原语，MUST NOT 在此自写 trim。
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        diagnostics.extend(self.misfiled_element());
        diagnostics.extend(self.relation_not_owned());
        diagnostics.extend(self.orphan_hierarchy());
        diagnostics.extend(self.cycles());
        diagnostics.extend(self.depends_on_ancestor());
        diagnostics.extend(self.unknown_reference());
        diagnostics.extend(self.outside_path());
        diagnostics.extend(self.duplicate_path());
        diagnostics
    }

    /// 文件身份错位：元素声明文件 ≠ FQN 派生路径
    /// （`<archi_models_rel_dir>/<FQN 段链去叶段>/<叶段>.toml`；单段 FQN 的期望为
    /// `models/<FQN>.toml`）。
    fn misfiled_element(&self) -> Vec<Diagnostic> {
        let base = archi_models_rel_dir();
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        for element in &self.model.elements {
            let expected = expected_element_file(&base, &element.fqn);
            if element.file == expected {
                continue;
            }
            diagnostics.push(Diagnostic {
                kind: DiagnosticKind::MisfiledElement,
                message: format!(
                    "文件身份错位：{} 声明于 {}，期望 {expected}（每元素一份 toml、路径由 FQN 派生）",
                    element.fqn, element.file
                ),
                file: element.file.clone(),
                line: element.line,
                column: None,
            });
        }
        diagnostics
    }

    /// 出边归属错位：`relation.file` ≠ `from` 元素声明文件（`from` 缺席归
    /// `unknownReference`，跳过）。
    fn relation_not_owned(&self) -> Vec<Diagnostic> {
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        for relation in &self.model.relations {
            let Some(from) = self.model.element(&relation.from) else {
                continue;
            };
            if relation.file == from.file {
                continue;
            }
            diagnostics.push(Diagnostic {
                kind: DiagnosticKind::RelationNotOwned,
                message: format!(
                    "出边归属错位：{} -> {} 声明于 {}，而 {} 声明于 {}——出边须住 from 自己的文件",
                    relation.from, relation.to, relation.file, relation.from, from.file
                ),
                file: relation.file.clone(),
                line: relation.line,
                column: None,
            });
        }
        diagnostics
    }

    /// 子元素已声明而祖先未声明（隐式祖先 MUST NOT 被自动创建）。
    fn orphan_hierarchy(&self) -> Vec<Diagnostic> {
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        for element in &self.model.elements {
            let mut segments: Vec<&str> = element.fqn.split('.').collect();
            while segments.len() > 1 {
                segments.pop();
                let ancestor = segments.join(".");
                if !self.node_of.contains_key(&ancestor) {
                    diagnostics.push(Diagnostic {
                        kind: DiagnosticKind::OrphanHierarchy,
                        message: format!(
                            "孤儿层级：{} 已声明，其祖先 {} 未声明（祖先须显式声明）",
                            element.fqn, ancestor
                        ),
                        file: element.file.clone(),
                        line: element.line,
                        column: None,
                    });
                    break;
                }
            }
        }
        diagnostics
    }

    /// 成环（SCC：多节点分量或单节点自环；`message` 含环上 FQN 路径）。
    fn cycles(&self) -> Vec<Diagnostic> {
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        for component in tarjan_scc(&self.graph) {
            let self_loop = component.len() == 1
                && self
                    .graph
                    .neighbors_directed(component[0], petgraph::Direction::Outgoing)
                    .any(|target| target == component[0]);
            if component.len() < 2 && !self_loop {
                continue;
            }
            let mut fqns: Vec<&str> = component
                .iter()
                .map(|index| self.fqn_of[index.index()].as_str())
                .collect();
            fqns.sort_unstable();
            let Some(first) = self.model.element(fqns[0]) else {
                continue;
            };
            diagnostics.push(Diagnostic {
                kind: DiagnosticKind::Cycle,
                message: format!("依赖成环：{} -> {}", fqns.join(" -> "), fqns[0]),
                file: first.file.clone(),
                line: first.line,
                column: None,
            });
        }
        diagnostics
    }

    /// 元素依赖自己的祖先。
    fn depends_on_ancestor(&self) -> Vec<Diagnostic> {
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        for relation in &self.model.relations {
            let ancestor_prefix = format!("{}.", relation.to);
            if relation.from.starts_with(&ancestor_prefix) {
                diagnostics.push(Diagnostic {
                    kind: DiagnosticKind::DependsOnAncestor,
                    message: format!(
                        "依赖祖先：{} 依赖其祖先 {}（祖先不参与实现依赖）",
                        relation.from, relation.to
                    ),
                    file: relation.file.clone(),
                    line: relation.line,
                    column: None,
                });
            }
        }
        diagnostics
    }
    /// 越界（I4）：`path` 自身 / `entry` / `api` 三字段的同一判据，`message` 必点名字段。
    ///
    /// 三跳过口径：未声明（`None`）与原文 `"none"` 都不是「有值」；形态非法
    /// （[`paths::checked_root`] 为 `None`）归检查期（`apiEntryMissing` / `invalidValue`）
    /// ——装载期只为「落位无定义」停摆，不为「值写错了」停摆（两者的处置出口不同）。
    ///
    /// **`entry` / `api` 两支以 `path` 非空为前置**（I4 落位判据的前置条件）：`path` 空时
    /// 元素不持有任何覆盖范围，「声明落在覆盖范围内」的矛盾不存在、能算出唯一答案
    /// （元素无归属）——故不产 `OutsidePath`，归漂移面的 `noPath` / `apiWithoutPath` warn。
    ///
    /// 字段之间 MUST NOT 靠 `kind` 区分（三字段同词 `outsidePath`，沿 `duplicatePath` 先例），
    /// 靠 `message` 里的字段名分指。
    fn outside_path(&self) -> Vec<Diagnostic> {
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        for element in &self.model.elements {
            let ranges = element
                .path
                .iter()
                .map(|path| format!("`{path}`"))
                .collect::<Vec<String>>()
                .join(" / ");
            let mut push = |field: &str, value: &str| {
                diagnostics.push(Diagnostic {
                    kind: DiagnosticKind::OutsidePath,
                    message: format!(
                        "越界：`{}` 的 `{field}` `{value}` 不在其 path 覆盖范围内（{ranges}）——`{field}` MUST 等于某条文件型 path，或落在某条目录型 path 之内",
                        element.fqn
                    ),
                    file: element.file.clone(),
                    line: element.line,
                    column: None,
                });
            };
            // ① `path` 自身越界（非 repo 相对 / 落在观察根外）
            for path in &element.path {
                let normalized = paths::normalize_root(path);
                if normalized.is_empty() || !paths::is_repo_relative(&normalized) {
                    push("path", path);
                }
            }
            // `path` 空 ⇒ 无覆盖范围可越：`entry` / `api` 不判落位（D-11）
            if element.path.is_empty() {
                continue;
            }
            // ② `entry` 越界
            if let Some(declared) = element.entry.as_deref() {
                if declared != paths::ENTRY_NONE {
                    if let Some(entry) = paths::checked_root(declared) {
                        if !paths::within_path(&element.path, &entry) {
                            push("entry", &entry);
                        }
                    }
                }
            }
            // ③ 显式 `api` 越界（派生地址由 `entry ∈ path` 自然保证，不判）
            if let Some(declared) = element.api.as_deref() {
                if declared != paths::ENTRY_NONE {
                    if let Some(api) = paths::checked_root(declared) {
                        if !paths::within_path(&element.path, &api) {
                            push("api", &api);
                        }
                    }
                }
            }
        }
        diagnostics
    }

    /// 重复的根 / 入口 / 协议地址（I7 + I8 + I9，同一个 `duplicatePath` 词、message 分指
    /// 三对象）。
    ///
    /// `file` / `line` 取冲突组内**字典序首个** FQN 的声明位置（组内已字典序去重，故确定
    /// 序）；出线序按归一值字典序（三份 `duplicate_*` 的 `BTreeMap` 键序）。
    fn duplicate_path(&self) -> Vec<Diagnostic> {
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        let roots = paths::duplicate_root(
            self.model
                .elements
                .iter()
                .map(|element| (element.fqn.as_str(), element.path.as_slice())),
        );
        for conflict in roots {
            let Some(element) = self.first_declared(&conflict.fqns) else {
                continue;
            };
            diagnostics.push(Diagnostic {
                kind: DiagnosticKind::DuplicatePath,
                message: format!(
                    "重复的根：`{}` 由 {} 同时声明——两个元素不得声明同一条 path；重复的根会让双方都拿不到协议地址",
                    conflict.path,
                    conflict.fqns.join(" / ")
                ),
                file: element.file.clone(),
                line: element.line,
                column: None,
            });
        }
        let entries = paths::duplicate_entry(
            self.model
                .elements
                .iter()
                .map(|element| (element.fqn.as_str(), element.entry.as_deref())),
        );
        for conflict in entries {
            let Some(element) = self.first_declared(&conflict.fqns) else {
                continue;
            };
            diagnostics.push(Diagnostic {
                kind: DiagnosticKind::DuplicatePath,
                message: format!(
                    "重复的入口：`{}` 由 {} 同时声明——一个入口只能属于一个模块；两方会写同一份实现",
                    conflict.entry,
                    conflict.fqns.join(" / ")
                ),
                file: element.file.clone(),
                line: element.line,
                column: None,
            });
        }
        let apis = paths::duplicate_api(self.model.elements.iter().map(|element| {
            (
                element.fqn.as_str(),
                element.api.as_deref(),
                element.entry.as_deref(),
            )
        }));
        for conflict in apis {
            let Some(element) = self.first_declared(&conflict.fqns) else {
                continue;
            };
            diagnostics.push(Diagnostic {
                kind: DiagnosticKind::DuplicatePath,
                message: format!(
                    "重复的协议地址（`api` 槽）：`{}` 由 {} 同时声明——两个元素不得共用一份协议文件；显式 `api` 与 `entry` 派生的地址撞车同判",
                    conflict.entry,
                    conflict.fqns.join(" / ")
                ),
                file: element.file.clone(),
                line: element.line,
                column: None,
            });
        }
        diagnostics
    }

    /// 冲突组内字典序首个 FQN 的声明位置来源（组内 FQN 已字典序去重）。
    fn first_declared<'a>(&'a self, fqns: &'a [String]) -> Option<&'a crate::model::Element> {
        self.model.element(fqns.first()?)
    }

    /// 关系引用不存在的元素（指明引用方与缺失 FQN）。
    fn unknown_reference(&self) -> Vec<Diagnostic> {
        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        for relation in &self.model.relations {
            let missing: Vec<&str> = [relation.from.as_str(), relation.to.as_str()]
                .into_iter()
                .filter(|fqn| !self.node_of.contains_key(*fqn))
                .collect();
            if missing.is_empty() {
                continue;
            }
            diagnostics.push(Diagnostic {
                kind: DiagnosticKind::UnknownReference,
                message: format!(
                    "未定义引用：{} -> {}（{} 未声明）",
                    relation.from,
                    relation.to,
                    missing.join(" / ")
                ),
                file: relation.file.clone(),
                line: relation.line,
                column: None,
            });
        }
        diagnostics
    }
}

/// FQN 的期望声明文件（repo 相对）：`<base>/<FQN 段链去叶段>/<叶段>.toml`（单段 FQN
/// 目录段为空 ⇒ `<base>/<FQN>.toml`）。目录段 / 叶段共用 [`paths`] 的子件（与
/// `api::paths::element_path` 同一条派生）。
fn expected_element_file(base: &str, fqn: &str) -> String {
    let mut expected = base.to_owned();
    for segment in paths::dir_segments(fqn).unwrap_or_default() {
        expected.push('/');
        expected.push_str(&segment);
    }
    expected.push('/');
    expected.push_str(paths::leaf_name(fqn));
    expected.push_str(".toml");
    expected
}

/// 整棵子树切片（邻域原语的唯一实现）：T = `fqn` ∪ 以 `fqn.` 开头的元素；触及 T 的
/// 叶子边按「两端皆在 T / T 外指向 T 内 / T 内指向 T 外」分三桶，每桶按 `(from, to)`
/// 字典序；`members` = T ∪ 跨界端点。
///
/// 消费面：IPC `archi_module` 的 `slice` 与 [`crate::trace::trace_subtree`] 共用本切片
/// （节点 / 边上限与 `truncated` 留 trace 层）。
pub(crate) fn subtree_slice<'a>(model: &'a Model, fqn: &str) -> SubtreeSlice<'a> {
    let prefix = format!("{fqn}.");
    let mut tree: Vec<&'a str> = model
        .elements
        .iter()
        .filter(|candidate| candidate.fqn == fqn || candidate.fqn.starts_with(&prefix))
        .map(|candidate| candidate.fqn.as_str())
        .collect();
    tree.sort_unstable();
    tree.dedup();
    let in_tree: BTreeSet<&str> = tree.iter().copied().collect();
    let mut members: BTreeSet<&'a str> = tree.iter().copied().collect();
    let mut internal: Vec<&'a Relation> = Vec::new();
    let mut incoming: Vec<&'a Relation> = Vec::new();
    let mut outgoing: Vec<&'a Relation> = Vec::new();
    for relation in &model.relations {
        let from_in = in_tree.contains(relation.from.as_str());
        let to_in = in_tree.contains(relation.to.as_str());
        match (from_in, to_in) {
            (true, true) => internal.push(relation),
            (false, true) => {
                members.insert(relation.from.as_str());
                incoming.push(relation);
            }
            (true, false) => {
                members.insert(relation.to.as_str());
                outgoing.push(relation);
            }
            (false, false) => {}
        }
    }
    for bucket in [&mut internal, &mut incoming, &mut outgoing] {
        bucket.sort_by(|left, right| {
            left.from
                .cmp(&right.from)
                .then_with(|| left.to.cmp(&right.to))
        });
    }
    SubtreeSlice {
        tree,
        members: members.into_iter().collect(),
        internal,
        incoming,
        outgoing,
    }
}

/// 整棵子树口径的邻居汇总组（邻域原语的唯一实现）：出向按 `relation.to` 归组、入向按
/// `relation.from` 归组（组序按 `target` 字典序）；组内 `apis` / `types` 为贡献子边并集
/// （去重 + 字典序），`edges` 与 `description` 按模型 `(from, to)` 序。
///
/// 消费面：IPC `archi_module` 的 `rollup`、[`crate::dto::module_detail`] 的
/// `dependsOn` / `dependedBy`、`topology` 的 `out` / `in`、[`crate::resolve`] 的
/// `neighbors`——MUST NOT 存在第二份归组 / 并集 / 拼接实现。
pub(crate) fn subtree_rollup(model: &Model, fqn: &str) -> SubtreeRollup {
    let slice = subtree_slice(model, fqn);
    SubtreeRollup {
        outgoing: rollup_groups(&slice.outgoing, |relation| relation.to.as_str()),
        incoming: rollup_groups(&slice.incoming, |relation| relation.from.as_str()),
    }
}

/// 一侧桶 → 汇总组（`key` 定组身份；桶已按 `(from, to)` 排序 ⇒ 组内序与组序皆确定）。
fn rollup_groups(relations: &[&Relation], key: impl Fn(&Relation) -> &str) -> Vec<RollupGroup> {
    let mut groups: BTreeMap<&str, Vec<&Relation>> = BTreeMap::new();
    for relation in relations {
        groups.entry(key(relation)).or_default().push(relation);
    }
    groups
        .into_iter()
        .map(|(target, members)| {
            let mut apis: BTreeSet<&str> = BTreeSet::new();
            let mut types: BTreeSet<&str> = BTreeSet::new();
            let mut edges: Vec<RollupEdge> = Vec::with_capacity(members.len());
            let mut description = String::new();
            for relation in members {
                apis.extend(relation.apis.iter().map(String::as_str));
                types.extend(relation.types.iter().map(String::as_str));
                edges.push(RollupEdge {
                    from: relation.from.clone(),
                    to: relation.to.clone(),
                });
                description.push_str(&format!("[{} -> {}]\n", relation.from, relation.to));
                if let Some(desc) = &relation.description {
                    description.push_str(&format!(" {desc}\n"));
                }
            }
            RollupGroup {
                target: target.to_owned(),
                description,
                apis: apis.into_iter().map(str::to_owned).collect(),
                types: types.into_iter().map(str::to_owned).collect(),
                edges,
            }
        })
        .collect()
}
