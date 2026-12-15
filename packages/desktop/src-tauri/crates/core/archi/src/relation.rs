//! 单条关系的按需事实取样（`archi_relation` 命令与 `archi_trace(edge)` 的领域本体）。
//!
//! 三件事：**模型面**（在 [`crate::dto::load`] 的同一份装载里找关系与声明行）→
//! **事实面**（只扫 `from` 元素 `path` 下的源文件，目标归属走既有
//! [`OwnerIndex`]）→ **两桶**（对账清单取 [`crate::drift::declared_names`] 的
//! `apis ∪ types`，求差调 [`crate::drift::api_buckets`]，与漂移对账共用同一纯函数）。
//!
//! **事实面单点在 [`edge_facts`]**：`relation_detail` 是它的薄包装（要求关系已声明），
//! `archi_trace(edge)` 直接用它的可空声明面（未声明的元素对也能查「代码用了什么」）——
//! MUST NOT 出现第二份扫描 / 求差 / 命中点判断。响应类型（[`PairFacts`] /
//! [`PairDeclared`]）由契约拥有，本文件只填值 + 一处镜像映射（`occurrences`）。
//!
//! 边界：纯读盘、**零写盘**、**零缓存**、**零 `Report` 组装**——这是一次按需事实
//! 取样，不是一次检查（不产出 `status` / `passed`，`findings` / `unmatchedFiles` /
//! `unresolved` 都不进响应）。

use std::path::Path;

use foundation::cancel::CancelFlag;

use crate::drift::{self, report::ArchiDriftOccurrence};
use crate::dto::{self, ArchiElement, ArchiRelationDetail, EdgeMark};
use crate::scan::{self, owner::Owner, owner::OwnerIndex, ScanInput};
use crate::{PairDeclared, PairFacts, TraceOccurrence};

/// 元素对的事实采样：声明可空、`from` 元素缺席仍 `Err`（那是打错了 FQN，不是「没依赖」）。
///
/// 名字是 `edge_facts` 而非 `pair_facts`：生成器给函数派生 `<F>` 的同名类型别名，
/// 与契约里的 `PairFacts` 类型相撞（`E0428`）。
pub fn edge_facts(root: &str, from: &str, to: &str) -> Result<PairFacts, String> {
    facts_at(Path::new(root), from, to)
}

/// [`edge_facts`] 的路径形态（`relation_detail` 已在手 `&Path`，避免一次字符串往返）。
fn facts_at(root: &Path, from: &str, to: &str) -> Result<PairFacts, String> {
    let loaded = dto::load(root);
    if !loaded.diagnostics.is_empty() {
        return Err(dto::diagnostics_error(&loaded.diagnostics));
    }
    let model = loaded.graph.model();
    if model.element(from).is_none() {
        return Err(format!(
            "元素不存在：{from}（模型共 {} 个元素）",
            model.elements.len()
        ));
    }
    let declared = model
        .relations
        .iter()
        .find(|relation| relation.from == from && relation.to == to)
        .map(|relation| PairDeclared {
            description: relation.description.clone(),
            apis: relation.apis.clone(),
            types: relation.types.clone(),
            model_file: relation.file.clone(),
            model_line: i64::from(relation.line),
        });
    let elements: Vec<ArchiElement> = model.elements.iter().map(dto::to_element).collect();

    // 看护配置与 drift 同源（MUST NOT 第二份配置解析）：排除面在取样前生效
    let known: Vec<String> = elements.iter().map(|entry| entry.fqn.clone()).collect();
    let root_str = root
        .to_str()
        .ok_or_else(|| "工作区根路径不是合法 UTF-8".to_owned())?;
    let config = drift::config::load_config(root_str, &known)?;

    // 定向取样：扫描范围白名单的字面语义就是「只扫清单内的源文件」（不进报告、不参与
    // 定级、不由 vcs 派生——判定面仍恒全仓）
    let files = from_side_sources(root, &elements, from);
    let outcome = scan::scan(ScanInput {
        root,
        files: Some(&files),
        exclude: &config.exclude,
        elements: &elements,
        cancel: CancelFlag::never(),
    })
    .map_err(|error| error.message())?;

    // 只取该元素对的命中边：名字并集与命中点都由 `drift` 的同一组口径给出
    let edges: Vec<&scan::DependencyEdge> = outcome
        .edges
        .iter()
        .filter(|edge| edge.from == from && edge.to == to)
        .collect();
    // 契约投影（可选）：伴生名映射（`<C>Protocol` → `<C>`）与 drift 对账同源；
    // 接口装载失败不阻断按需取样——该债由判定面报，本面退回未映射名字
    let contract = crate::api::load_contracts(root, &elements)
        .ok()
        .and_then(|snapshot| {
            snapshot
                .contracts
                .into_iter()
                .find(|contract| contract.fqn == to)
        });
    let used_kinds = drift::edge_used_for(&edges, contract.as_ref());
    let used = scan::normalize_names(
        used_kinds
            .apis
            .iter()
            .chain(&used_kinds.types)
            .cloned()
            .collect::<Vec<String>>(),
    );
    // 两桶按**严格种类**对账（调判定面的同一函数）：未声明 ⇒ 没有对账清单，事实名
    // 全在「用了没声明」桶里（`declared ∖ used` 为空）。名字不可枚举时 `declared ∖ used`
    // 不可判（glob 可能用到任一导出名），与判定面同口径留空——由 `nameBlind` 说明原因，
    // MUST NOT 让消费方把「看不见」读成「没用」。
    let (used_not_declared, declared_not_used) = match &declared {
        Some(declared) => {
            let buckets = drift::api_buckets_by_kind(
                &declared.apis,
                &declared.types,
                &used_kinds.apis,
                &used_kinds.types,
            );
            let undeclared = scan::normalize_names(
                buckets
                    .undeclared_apis
                    .iter()
                    .chain(&buckets.undeclared_types)
                    .cloned()
                    .collect::<Vec<String>>(),
            );
            let unused = if used_kinds.name_blind {
                Vec::new()
            } else {
                scan::normalize_names(
                    buckets
                        .unused_apis
                        .iter()
                        .chain(&buckets.unused_types)
                        .cloned()
                        .collect::<Vec<String>>(),
                )
            };
            (undeclared, unused)
        }
        None => (used.clone(), Vec::new()),
    };
    Ok(PairFacts {
        declared,
        used,
        used_not_declared,
        declared_not_used,
        name_blind: used_kinds.name_blind,
        occurrences: drift::occurrences_of(&edges)
            .into_iter()
            .map(|occurrence| TraceOccurrence {
                file: occurrence.file,
                line: i64::from(occurrence.line),
                specifier: occurrence.specifier,
                type_only: occurrence.type_only,
            })
            .collect(),
        scanned_files: files.len() as i64,
    })
}

/// 单条关系的详情（声明 + 事实 + 两桶 + 命中点）。
///
/// 错误面（`String`，与命令面口径一致）：模型结构错（附诊断清单）/ 关系缺席 /
/// 起点元素缺席 / 看护配置非法 / 扫描硬失败——文案点名对象与规模提示。
pub fn relation_detail(root: &Path, from: &str, to: &str) -> Result<ArchiRelationDetail, String> {
    let facts = facts_at(root, from, to)?;
    let Some(declared) = facts.declared else {
        // 关系缺席的文案与判定面历史形逐字相同（规模提示要关系总数，只在错误路径回读一次）
        let loaded = dto::load(root);
        let total = loaded.graph.model().relations.len();
        return Err(format!(
            "关系不存在：{from} → {to}（模型共 {total} 条关系）"
        ));
    };
    Ok(ArchiRelationDetail {
        from: from.to_owned(),
        to: to.to_owned(),
        description: declared.description,
        mark: EdgeMark::None,
        reason: None,
        model_file: declared.model_file,
        model_line: declared.model_line as u32,
        declared: drift::declared_names(&declared.apis, &declared.types),
        used: facts.used,
        used_not_declared: facts.used_not_declared,
        declared_not_used: facts.declared_not_used,
        occurrences: facts
            .occurrences
            .into_iter()
            .map(|occurrence| ArchiDriftOccurrence {
                file: occurrence.file,
                line: occurrence.line as u32,
                specifier: occurrence.specifier,
                type_only: occurrence.type_only,
            })
            .collect(),
    })
}

/// `from` 元素 `path` 下的源文件白名单（repo 相对 POSIX、字典序）。
///
/// 归属规则复用 [`OwnerIndex`]（MUST NOT 第二份前缀归一）：单次
/// [`scan::walk_source_files`] 遍历 + 扩展名过滤 + 归属为 `from` 者入白名单。
fn from_side_sources(root: &Path, elements: &[ArchiElement], from: &str) -> Vec<String> {
    let owners = OwnerIndex::build(elements);
    let mut sources: Vec<String> = Vec::new();
    for file in scan::walk_source_files(root) {
        let Ok(rel) = file.strip_prefix(root) else {
            continue;
        };
        let rel = scan::posix(&rel.to_string_lossy());
        if !scan::is_source_file(&rel) {
            continue;
        }
        if let Owner::Element { fqn, .. } = owners.owner_of(&rel) {
            if fqn == from {
                sources.push(rel);
            }
        }
    }
    sources.sort();
    sources.dedup();
    sources
}
