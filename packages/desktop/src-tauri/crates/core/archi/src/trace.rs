//! 拓扑层：多跳邻域（`trace_expand`）、最短依赖链（`trace_path`）、子树聚合
//! （`trace_subtree`）、元素对边事实（`trace_edge`）。
//!
//! 它替代两件昂贵的事：「逐个邻居调详情」与「agent 自己 BFS」。层级容器（`composite`）
//! 的直接出入边常为 0，`trace_subtree` 的聚合读数是它唯一能回答影响面的形态。
//!
//! 边界四条：
//! 1. **一次 `load` 建邻接表**（出 / 入各一张，条目按对端 FQN 排序）⇒ 同输入逐字节相同；
//!    **零跨调用缓存**、零进程内索引；
//! 2. **零解析**：不读 schema 内容、不读 doc 正文；`edge` 的源文件扫描与 `relation_detail`
//!    同成本（同一 [`crate::relation::edge_facts`] 单点，MUST NOT 第二份对账）；
//! 3. **事实缺席用值表达**：找不到链 ⇒ `found = false`；关系未声明 ⇒ `declared = null`；
//!    只有模型结构错才 `Err`；
//! 4. **响应类型由契约拥有**：`*Request` / `*Report` 一族是 `$defs` 生成的 struct（见
//!    `lib.i.rs`），本文件只填值，MUST NOT 另写同名类型；动作词表归工具参数面（本层
//!    不再类型化「四个动作之一」，四臂各是一个 op）。

use std::cmp::Ordering;
use std::collections::{BTreeMap, VecDeque};
use std::path::Path;

use crate::dto;
use crate::model::{Model, Relation};
use crate::relation;
use crate::{
    EdgeReport, EdgeRequest, ExpandReport, ExpandRequest, FrontierNode, PathReport, PathRequest,
    SubtreeCounts, SubtreeEdges, SubtreeReport, SubtreeRequest, TopologyEdge, TraceCounts,
    TraceDirection, TraceNode,
};

/// `expand` 的节点上限。
const MAX_NODES: usize = 120;
/// `expand` 的边上限。
const MAX_EDGES: usize = 240;
/// `subtree` 的节点上限。
const MAX_SUBTREE_NODES: usize = 120;
/// `subtree` 的每类边清单上限（计数恒为真值）。
const MAX_SUBTREE_EDGES: usize = 240;

/// 方向枚举 → 线格式词（报告侧的 `direction` 字段是词不是枚举）。
fn direction_str(direction: TraceDirection) -> String {
    match direction {
        TraceDirection::In => "in",
        TraceDirection::Out => "out",
        TraceDirection::Both => "both",
    }
    .to_owned()
}

/// 邻接表（出 / 入各一张；条目按对端 FQN 排序——确定性的唯一来源）。
struct Adjacency {
    /// 出边：FQN → (对端 FQN, 关系下标)
    out: BTreeMap<String, Vec<(String, usize)>>,
    /// 入边：FQN → (对端 FQN, 关系下标)
    into: BTreeMap<String, Vec<(String, usize)>>,
}

/// 建邻接表（一次 `load`；两端皆有声明的边才入表）。
fn adjacency(model: &Model) -> Adjacency {
    let mut out: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
    let mut into: BTreeMap<String, Vec<(String, usize)>> = BTreeMap::new();
    let known: BTreeMap<&str, ()> = model
        .elements
        .iter()
        .map(|element| (element.fqn.as_str(), ()))
        .collect();
    for (index, relation) in model.relations.iter().enumerate() {
        if !known.contains_key(relation.from.as_str()) || !known.contains_key(relation.to.as_str())
        {
            continue;
        }
        out.entry(relation.from.clone())
            .or_default()
            .push((relation.to.clone(), index));
        into.entry(relation.to.clone())
            .or_default()
            .push((relation.from.clone(), index));
    }
    for edges in out.values_mut() {
        edges.sort();
    }
    for edges in into.values_mut() {
        edges.sort();
    }
    Adjacency { out, into }
}

/// 模型装载的唯一入口（诊断非空即 `Err`，与 `dto` 同口径）。
fn with_model<T>(root: &str, run: impl FnOnce(&Model) -> Result<T, String>) -> Result<T, String> {
    let loaded = dto::load(Path::new(root));
    if !loaded.diagnostics.is_empty() {
        return Err(dto::diagnostics_error(&loaded.diagnostics));
    }
    run(loaded.graph.model())
}

/// 多跳邻域：BFS（方向 × 跳数）→ 节点 / 两端皆在的边 / 收敛点。
pub fn trace_expand(root: &str, request: ExpandRequest) -> Result<ExpandReport, String> {
    with_model(root, |model| expand(model, &request))
}

/// 最短依赖链：BFS（缺省 `out`；找不到 ⇒ `found = false`）。
pub fn trace_path(root: &str, request: PathRequest) -> Result<PathReport, String> {
    with_model(root, |model| path_report(model, &request))
}

/// 子树聚合：自身 + 全部后代（严格 FQN 前缀）+ 三类边聚合。
pub fn trace_subtree(root: &str, request: SubtreeRequest) -> Result<SubtreeReport, String> {
    with_model(root, |model| subtree(model, &request))
}

/// 元素对边事实的拓扑投影（全走 [`relation::edge_facts`]，MUST NOT 第二份对账）。
pub fn trace_edge(root: &str, request: EdgeRequest) -> Result<EdgeReport, String> {
    let facts = relation::edge_facts(root, &request.from, &request.to)?;
    Ok(EdgeReport {
        from: request.from,
        to: request.to,
        declared: facts.declared,
        used: facts.used,
        used_not_declared: facts.used_not_declared,
        declared_not_used: facts.declared_not_used,
        name_blind: facts.name_blind,
        occurrences: facts.occurrences,
        scanned_files: facts.scanned_files,
    })
}

/// 元素缺席的统一错误面（拓扑面只收已存在的 FQN）。
fn require_element<'a>(model: &'a Model, fqn: &str) -> Result<&'a crate::model::Element, String> {
    model.element(fqn).ok_or_else(|| {
        format!(
            "元素不存在：{fqn}（模型共 {} 个元素）",
            model.elements.len()
        )
    })
}

/// 拓扑节点投影（`distance` 由调用方给）。
fn node_of(model: &Model, fqn: &str, distance: i64) -> Option<TraceNode> {
    model.element(fqn).map(|element| TraceNode {
        fqn: element.fqn.clone(),
        kind: element.kind.as_str().to_owned(),
        summary: element.summary.clone(),
        path: element.path.clone(),
        distance,
    })
}

/// 边投影（关系条目 → 线面边）：`expand` / `path` / `subtree` 三臂共用同一份构造。
fn edge_of(relation: &Relation) -> TopologyEdge {
    TopologyEdge {
        from: relation.from.clone(),
        to: relation.to.clone(),
        description: relation.description.clone(),
        apis: relation.apis.clone(),
        types: relation.types.clone(),
    }
}

/// 边排序判据（端点序：先 `from` 后 `to`）——`expand` 与 `subtree` 两个排序点的唯一实现。
fn edge_order(left: &TopologyEdge, right: &TopologyEdge) -> Ordering {
    left.from
        .cmp(&right.from)
        .then_with(|| left.to.cmp(&right.to))
}

/// `expand` 的执行体。
fn expand(model: &Model, request: &ExpandRequest) -> Result<ExpandReport, String> {
    let root = request.element.as_str();
    require_element(model, root)?;
    let depth = request.depth.clamp(1, 3);
    let adjacency = adjacency(model);
    let mut distance: BTreeMap<String, i64> = BTreeMap::new();
    distance.insert(root.to_owned(), 0);
    let mut queue: VecDeque<(String, i64)> = VecDeque::new();
    queue.push_back((root.to_owned(), 0));
    let mut edge_indices: BTreeMap<usize, ()> = BTreeMap::new();
    let mut truncated = false;
    while let Some((current, at)) = queue.pop_front() {
        for (neighbor, index) in neighbors(&adjacency, &current, request.direction) {
            edge_indices.insert(index, ());
            if at >= depth {
                continue;
            }
            if distance.contains_key(&neighbor) {
                continue;
            }
            if distance.len() >= MAX_NODES {
                truncated = true;
                continue;
            }
            distance.insert(neighbor.clone(), at + 1);
            queue.push_back((neighbor, at + 1));
        }
    }
    let mut nodes: Vec<TraceNode> = distance
        .iter()
        .filter_map(|(fqn, hop)| node_of(model, fqn, *hop))
        .collect();
    nodes.sort_by(|left, right| {
        left.distance
            .cmp(&right.distance)
            .then_with(|| left.fqn.cmp(&right.fqn))
    });
    let member: BTreeMap<&str, ()> = nodes.iter().map(|node| (node.fqn.as_str(), ())).collect();
    let mut edges: Vec<TopologyEdge> = edge_indices
        .keys()
        .filter(|index| {
            model.relations.get(**index).is_some_and(|relation| {
                member.contains_key(relation.from.as_str())
                    && member.contains_key(relation.to.as_str())
            })
        })
        .filter_map(|index| model.relations.get(*index).map(edge_of))
        .collect();
    edges.sort_by(edge_order);
    if edges.len() > MAX_EDGES {
        edges.truncate(MAX_EDGES);
        truncated = true;
    }
    let frontier = frontier_of(model, &adjacency, &distance, depth);
    Ok(ExpandReport {
        root: root.to_owned(),
        direction: direction_str(request.direction),
        depth,
        counts: TraceCounts {
            nodes: nodes.len() as i64,
            edges: edges.len() as i64,
            frontier: frontier.len() as i64,
        },
        nodes,
        edges,
        frontier,
        truncated,
    })
}

/// 单节点的邻居（按方向过滤；已按对端 FQN 排序）。
fn neighbors(adjacency: &Adjacency, fqn: &str, direction: TraceDirection) -> Vec<(String, usize)> {
    let mut found: Vec<(String, usize)> = Vec::new();
    if !matches!(direction, TraceDirection::In) {
        found.extend(adjacency.out.get(fqn).cloned().unwrap_or_default());
    }
    if !matches!(direction, TraceDirection::Out) {
        found.extend(adjacency.into.get(fqn).cloned().unwrap_or_default());
    }
    found.sort();
    found.dedup();
    found
}

/// 收敛点：达到 `depth` 仍有未展开边的节点 + 出入度数。
fn frontier_of(
    model: &Model,
    adjacency: &Adjacency,
    distance: &BTreeMap<String, i64>,
    depth: i64,
) -> Vec<FrontierNode> {
    distance
        .iter()
        .filter(|(_, hop)| **hop == depth)
        .filter_map(|(fqn, _)| {
            let out = adjacency.out.get(fqn).map_or(0, Vec::len);
            let into = adjacency.into.get(fqn).map_or(0, Vec::len);
            if out == 0 && into == 0 {
                return None;
            }
            model.element(fqn)?;
            Some(FrontierNode {
                fqn: fqn.clone(),
                out: out as i64,
                r#in: into as i64,
            })
        })
        .collect()
}

/// `path` 的执行体。
fn path_report(model: &Model, request: &PathRequest) -> Result<PathReport, String> {
    let from = request.from.as_str();
    let to = request.to.as_str();
    require_element(model, from)?;
    require_element(model, to)?;
    // 三值词表原样承接、本层不收窄：「`path` 只收 `in` / `out`」是工具参数面的判据
    // （`sdk/archi_tool.rs` 的 `trace_payload` 点名 `both` 并 `Err`），领域层只照方向走 BFS。
    let direction = request.direction;
    let adjacency = adjacency(model);
    let mut parent: BTreeMap<String, (String, usize)> = BTreeMap::new();
    let mut visited: BTreeMap<String, ()> = BTreeMap::new();
    visited.insert(from.to_owned(), ());
    let mut queue: VecDeque<String> = VecDeque::new();
    queue.push_back(from.to_owned());
    let mut found = from == to;
    while let Some(current) = queue.pop_front() {
        if found {
            break;
        }
        for (neighbor, index) in neighbors(&adjacency, &current, direction) {
            if visited.contains_key(&neighbor) {
                continue;
            }
            visited.insert(neighbor.clone(), ());
            parent.insert(neighbor.clone(), (current.clone(), index));
            if neighbor == to {
                found = true;
                break;
            }
            queue.push_back(neighbor);
        }
    }
    if !found {
        return Ok(PathReport {
            from: from.to_owned(),
            to: to.to_owned(),
            direction: direction_str(direction),
            found: false,
            nodes: Vec::new(),
            edges: Vec::new(),
            counts: TraceCounts {
                nodes: 0,
                edges: 0,
                frontier: 0,
            },
        });
    }
    // 回溯：链上节点（起点在前）+ 边
    let mut chain: Vec<String> = vec![to.to_owned()];
    let mut edge_indices: Vec<usize> = Vec::new();
    let mut cursor = to.to_owned();
    while cursor != from {
        let Some((previous, index)) = parent.get(&cursor).cloned() else {
            break;
        };
        edge_indices.push(index);
        chain.push(previous.clone());
        cursor = previous;
    }
    chain.reverse();
    edge_indices.reverse();
    let nodes: Vec<TraceNode> = chain
        .iter()
        .enumerate()
        .filter_map(|(hop, fqn)| node_of(model, fqn, hop as i64))
        .collect();
    let edges: Vec<TopologyEdge> = edge_indices
        .into_iter()
        .filter_map(|index| model.relations.get(index).map(edge_of))
        .collect();
    Ok(PathReport {
        from: from.to_owned(),
        to: to.to_owned(),
        direction: direction_str(direction),
        found: true,
        counts: TraceCounts {
            nodes: nodes.len() as i64,
            edges: edges.len() as i64,
            frontier: 0,
        },
        nodes,
        edges,
    })
}

/// `subtree` 的执行体。
fn subtree(model: &Model, request: &SubtreeRequest) -> Result<SubtreeReport, String> {
    let element = request.element.as_str();
    require_element(model, element)?;
    let prefix = format!("{element}.");
    let mut members: Vec<String> = model
        .elements
        .iter()
        .filter(|candidate| candidate.fqn == element || candidate.fqn.starts_with(&prefix))
        .map(|candidate| candidate.fqn.clone())
        .collect();
    members.sort();
    members.dedup();
    let member: BTreeMap<&str, ()> = members.iter().map(|fqn| (fqn.as_str(), ())).collect();
    let mut edges = SubtreeEdges {
        internal: Vec::new(),
        incoming: Vec::new(),
        outgoing: Vec::new(),
    };
    let mut counts = SubtreeCounts {
        internal: 0,
        incoming: 0,
        outgoing: 0,
    };
    let mut truncated = members.len() > MAX_SUBTREE_NODES;
    for relation in &model.relations {
        let from_in = member.contains_key(relation.from.as_str());
        let to_in = member.contains_key(relation.to.as_str());
        if !from_in && !to_in {
            continue;
        }
        let bucket = match (from_in, to_in) {
            (true, true) => {
                counts.internal += 1;
                &mut edges.internal
            }
            (false, true) => {
                counts.incoming += 1;
                &mut edges.incoming
            }
            (true, false) => {
                counts.outgoing += 1;
                &mut edges.outgoing
            }
            (false, false) => continue,
        };
        if bucket.len() < MAX_SUBTREE_EDGES {
            bucket.push(edge_of(relation));
        } else {
            truncated = true;
        }
    }
    for list in [
        &mut edges.internal,
        &mut edges.incoming,
        &mut edges.outgoing,
    ] {
        list.sort_by(edge_order);
    }
    let nodes: Vec<TraceNode> = members
        .iter()
        .take(MAX_SUBTREE_NODES)
        .filter_map(|fqn| node_of(model, fqn, 0))
        .collect();
    Ok(SubtreeReport {
        element: element.to_owned(),
        nodes,
        edges,
        counts,
        truncated,
    })
}
