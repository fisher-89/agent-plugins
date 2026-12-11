//! 单条关系的按需事实取样（`archi_relation` 命令的领域本体）。
//!
//! 三件事：**模型面**（在 [`crate::dto::load`] 的同一份装载里找关系与声明行）→
//! **事实面**（只扫 `from` 元素 `path` 下的源文件，目标归属走既有
//! [`OwnerIndex`]）→ **两桶**（对账清单取 [`crate::drift::declared_names`] 的
//! `apis ∪ types`，求差调 [`crate::drift::api_buckets`]，与漂移对账共用同一纯函数）。
//!
//! 边界：纯读盘、**零写盘**、**零缓存**、**零 `Report` 组装**——这是一次按需事实
//! 取样，不是一次检查（不产出 `status` / `passed`，`findings` / `unmatchedFiles` /
//! `unresolved` 都不进响应）。

use std::collections::BTreeSet;
use std::path::Path;

use foundation::cancel::CancelFlag;

use crate::drift::{self, report::ArchiDriftOccurrence};
use crate::dto::{self, ArchiElement, ArchiRelationDetail, EdgeMark};
use crate::scan::{self, owner::Owner, owner::OwnerIndex, ScanInput};

/// 单条关系的详情（声明 + 事实 + 两桶 + 命中点）。
///
/// 错误面（`String`，与命令面口径一致）：模型结构错（附诊断清单）/ 关系缺席 /
/// 起点元素缺席 / 看护配置非法 / 扫描硬失败——文案点名对象与规模提示。
pub fn relation_detail(root: &Path, from: &str, to: &str) -> Result<ArchiRelationDetail, String> {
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
    let relation = model
        .relations
        .iter()
        .find(|relation| relation.from == from && relation.to == to)
        .ok_or_else(|| {
            format!(
                "关系不存在：{from} → {to}（模型共 {} 条关系）",
                model.relations.len()
            )
        })?;
    let elements: Vec<ArchiElement> = model.elements.iter().map(dto::to_element).collect();

    // 看护配置与 drift 同源（MUST NOT 第二份配置解析）：排除面在取样前生效
    let known: BTreeSet<String> = elements.iter().map(|entry| entry.fqn.clone()).collect();
    let config = drift::config::load_config(root, &known)?;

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
    let buckets = drift::api_buckets_by_kind(
        &relation.apis,
        &relation.types,
        &used_kinds.apis,
        &used_kinds.types,
    );
    let used = scan::normalize_names(
        used_kinds
            .apis
            .iter()
            .chain(&used_kinds.types)
            .cloned()
            .collect::<Vec<String>>(),
    );
    // 详情面的两桶沿用「名字并集」呈现（判定面的 `globImport` / 分种类条目在报告里）；
    // 严格匹配的种类对账仍走 `api_buckets_by_kind`，MUST NOT 在详情面另造一套分类。
    let used_not_declared = scan::normalize_names(
        buckets
            .undeclared_apis
            .iter()
            .chain(&buckets.undeclared_types)
            .cloned()
            .collect::<Vec<String>>(),
    );
    let declared_not_used = scan::normalize_names(
        buckets
            .unused_apis
            .iter()
            .chain(&buckets.unused_types)
            .cloned()
            .collect::<Vec<String>>(),
    );
    let declared = drift::declared_names(&relation.apis, &relation.types);
    let occurrences: Vec<ArchiDriftOccurrence> = drift::occurrences_of(&edges);

    Ok(ArchiRelationDetail {
        from: relation.from.clone(),
        to: relation.to.clone(),
        description: relation.description.clone(),
        mark: EdgeMark::None,
        reason: None,
        model_file: relation.file.clone(),
        model_line: relation.line,
        declared,
        used,
        used_not_declared,
        declared_not_used,
        occurrences,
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
