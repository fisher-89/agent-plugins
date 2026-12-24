//! 写面反馈判据：把既有判据面的六个词在写面重述为「已落盘、未阻断」的事实。
//!
//! 这组事实**不引入新判据、新词汇或新档位**：`kind` 取自 [`ArchiDriftKind::as_str`] /
//! [`ArchiApiFindingKind::as_str`] / [`DiagnosticKind::as_str`]，`severity` 取自
//! [`crate::drift::report::severity`]（契约侧）与本地 [`drift_severity`]（路径类三条恒
//! `warn`），路径取自 [`crate::api::paths::contract_path`]（文档）与
//! [`crate::api::paths::api_rel`] / `api_address_of`（协议）。
//!
//! **零 `drift::check`、零 scan、零第二套模型**：推导只用「写工具已持有的字段值 +
//! `Path::is_file` / `exists`」两类零成本事实（写是高频动作）；第 6 条另消费调用方**已
//! 装载**的 `&Model`（跨元素这件事只有模型能回答），零额外读盘。
//!
//! **降噪不变式**：`action = upsert` 时 `kind` 集合 ⊆ 由 `changed` 诱发的集合
//! （`created` 视为全字段）——`noPath` / `pathNotFound` / `duplicatePath` 只由 `path`
//! （或 `kind` / `entry` / `api`）诱发；`apiUnexpected` 只由 `api` 诱发；`docMissing` 只由
//! `created` 诱发（派生 md 的存在性与字段值无关）；**只改 `summary` /
//! `metadata` / `doc` ⇒ 恒空**。删除动作只允许孤儿协议文件一条（由动作本身解释）。
//!
//! **第 6 条与装载期共用同一个诊断词**（`duplicatePath`）：写面 `warn` 只提示，下一次
//! 装载 / 生成 / 门禁会因同一条判据停摆——两侧独立产出、互不引用。
//!
//! **`doc` 字段零读者**：它的任何取值都不产 warning（三条建在 `doc` 上的旧事实随
//! `DocNotFound` 判据值一并删除）。

use std::path::Path;

use serde::Serialize;

use crate::api::paths::{
    api_address_of, checked_root, contract_path, duplicate_api, duplicate_entry, duplicate_root,
};
use crate::drift::report::{ApiFindingSeverity, ArchiApiFindingKind, ArchiDriftKind};
use crate::dto::{DiagnosticKind, ElementKind};
use crate::model::{Element, Model};

/// `api` 的第二态字面量（与 `paths::ENTRY_NONE` 同值：`"none"`）。
const API_NONE: &str = "none";

/// 一条写面 warning：判据词 + 档位词 + 判据句与下一步。
///
/// `kind` / `severity` 存既有单点的 `as_str()` 返回值——字面量持有者仍是那两个枚举，
/// 档位规则归 [`crate::drift::report::severity`]，写面 MUST NOT 新增第三份词表。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EditWarning {
    /// 判据词（`ArchiDriftKind` / `ArchiApiFindingKind` 的线格式词）
    pub kind: &'static str,
    /// 档位词（`warn` / `error`）
    pub severity: &'static str,
    /// 判据句 + 事实 + 下一步（不重复 `kind` 字面量）
    pub message: String,
}

/// 元素写回后的 warnings（六条 upsert 判据 + 降噪过滤）。
///
/// `element` 取**写后文件的重解析结果**（写面事实的唯一来源）；`model` 是调用方已装载的
/// 全模型——「跨元素」这件事只有它能回答，但它**不是**第 6 条的唯一事实源（见
/// [`root_warnings`]）；`changed` 是该次写回的参数面字段名子集，`created` 为真时视为全
/// 字段变化。
pub fn upsert_warnings(
    root: &Path,
    model: &Model,
    element: &Element,
    changed: &[String],
    created: bool,
) -> Vec<EditWarning> {
    let path_induced = created
        || changed
            .iter()
            .any(|field| field == "path" || field == "kind" || field == "entry" || field == "api");
    let api_induced = created || changed.iter().any(|field| field == "api");
    let mut warnings: Vec<EditWarning> = Vec::new();
    if path_induced {
        path_warnings(root, element, &mut warnings);
        root_warnings(model, element, &mut warnings);
    }
    if created {
        doc_warnings(root, element, &mut warnings);
    }
    if api_induced {
        api_warnings(root, element, &mut warnings);
    }
    warnings
}

/// 删除成功后的 warnings：只剩「孤儿协议文件」一条（由动作本身解释，不要求 `changed`）。
pub fn delete_warnings(root: &Path, element: &Element) -> Vec<EditWarning> {
    let Some(rel) = api_address_of(element.api.as_deref(), element.entry.as_deref()) else {
        return Vec::new();
    };
    if !root.join(&rel).is_file() {
        return Vec::new();
    }
    vec![warning(
        ArchiApiFindingKind::ApiUnexpected.as_str(),
        contract_severity(ArchiApiFindingKind::ApiUnexpected),
        format!(
            "{} 已删除但协议 i 文件仍在盘：{rel}——一并清理（否则无人看管）",
            element.fqn
        ),
    )]
}

/// 第 1、2 条：`noPath`（纯分组容器误当 `package` / `module`）与 `pathNotFound`
/// （逐缺席项一条，与 `drift::check` 的「每条失效 path 各一条」同形）。
fn path_warnings(root: &Path, element: &Element, warnings: &mut Vec<EditWarning>) {
    let container = matches!(element.kind, ElementKind::Package | ElementKind::Module);
    if container && element.path.is_empty() {
        warnings.push(warning(
            ArchiDriftKind::NoPath.as_str(),
            drift_severity(),
            format!(
                "{} 是 {} 但 path 为空——纯分组容器请改 composite",
                element.fqn,
                element.kind.as_str()
            ),
        ));
    }
    for path in &element.path {
        if path_on_disk(root, path) {
            continue;
        }
        warnings.push(warning(
            ArchiDriftKind::PathNotFound.as_str(),
            drift_severity(),
            format!("{} 的 path 不在盘：{path}——先行声明可忽略", element.fqn),
        ));
    }
}

/// 第 6 条：本元素的某条 `path` 与**另一元素**的某条 `path` 归一后同根，**或**本元素的
/// `entry` 与另一元素的 `entry` 同值，**或**本元素的 `api` 与另一元素的协议地址同值。
///
/// **事实源是「写后视图」**，不是任一份单份快照：`recount` 产出的 `element` 是**写后**的
/// 本元素（跨文件冲突看不见），`model` 是**写前**的全模型（刚写进去的 `path` 看不见）。
/// 故投影 = 「`model` 里除本元素外的全部元素」∪「`element`」——零额外读盘、零元素表副本。
///
/// 判据与归组全部复用 [`duplicate_root`] / [`duplicate_entry`]（MUST NOT 在写面另写归一或
/// 前缀比较）；**每个冲突值一条**（不按对端 FQN 展开，否则三方冲突会产三条同义提示）。
///
/// `kind` 取 [`DiagnosticKind::DuplicatePath`]——同一条判据在写面与装载期共用一个诊断词
/// （装载期那份让模型整体停摆，写面这份只是即时提示；两侧独立产出、互不引用）。
fn root_warnings(model: &Model, element: &Element, warnings: &mut Vec<EditWarning>) {
    let mut candidates: Vec<&Element> = model
        .elements
        .iter()
        .filter(|candidate| candidate.fqn != element.fqn)
        .collect();
    candidates.push(element);
    let roots = duplicate_root(
        candidates
            .iter()
            .map(|candidate| (candidate.fqn.as_str(), candidate.path.as_slice())),
    );
    for conflict in roots {
        if !conflict.fqns.contains(&element.fqn) {
            continue;
        }
        let others = others_of(&conflict.fqns, &element.fqn);
        warnings.push(warning(
            DiagnosticKind::DuplicatePath.as_str(),
            drift_severity(),
            format!(
                "{} 与 {} 的 path 归一后同根：`{}`——两个元素不得声明同一条 path；重复的根会让双方都拿不到协议地址；改模型，不要改实现",
                element.fqn, others, conflict.path
            ),
        ));
    }
    let entries = duplicate_entry(
        candidates
            .iter()
            .map(|candidate| (candidate.fqn.as_str(), candidate.entry.as_deref())),
    );
    for conflict in entries {
        if !conflict.fqns.contains(&element.fqn) {
            continue;
        }
        let others = others_of(&conflict.fqns, &element.fqn);
        warnings.push(warning(
            DiagnosticKind::DuplicatePath.as_str(),
            drift_severity(),
            format!(
                "{} 与 {} 的 entry 同值：`{}`——一个入口只能属于一个模块；两方会写同一份实现；改模型，不要改实现",
                element.fqn, others, conflict.entry
            ),
        ));
    }
    let apis = duplicate_api(candidates.iter().map(|candidate| {
        (
            candidate.fqn.as_str(),
            candidate.api.as_deref(),
            candidate.entry.as_deref(),
        )
    }));
    for conflict in apis {
        if !conflict.fqns.contains(&element.fqn) {
            continue;
        }
        let others = others_of(&conflict.fqns, &element.fqn);
        warnings.push(warning(
            DiagnosticKind::DuplicatePath.as_str(),
            drift_severity(),
            format!(
                "{} 与 {} 的协议地址同值：`{}`——两个元素不得共用一份协议文件（重复的协议地址）；改模型，不要改实现",
                element.fqn, others, conflict.entry
            ),
        ));
    }
}

/// 冲突组里除本元素外的 FQN 串（`/` 分隔；三方冲突时点名全部对端）。
fn others_of(fqns: &[String], mine: &str) -> String {
    fqns.iter()
        .filter(|fqn| fqn.as_str() != mine)
        .map(String::as_str)
        .collect::<Vec<&str>>()
        .join(" / ")
}

/// 第 3 条：`created` 且派生 `<叶段>.md` 不在盘（**只由 `created` 诱发**，与 `api` 无关）。
///
/// 与判据面的 `docMissing` 同义（单成因：派生 md 不在盘）；只由 `created` 诱发是为了避免
/// 既有元素的每次 upsert 都复读一条存量债（写面是高频动作）。
fn doc_warnings(root: &Path, element: &Element, warnings: &mut Vec<EditWarning>) {
    if contract_on_disk(root, &element.fqn) {
        return;
    }
    warnings.push(warning(
        ArchiApiFindingKind::DocMissing.as_str(),
        contract_severity(ArchiApiFindingKind::DocMissing),
        format!(
            "{} 已创建但派生文档 {} 不在盘——补 `.md` 写理由；协议写 `<入口主干>.i.<ext>`（`archi_contract` 的 `format`）",
            element.fqn,
            contract_relative(root, &element.fqn)
        ),
    ));
}

/// 第 4 条：`api = "none"` 但协议 i 文件已在盘（留白被违反）。
fn api_warnings(root: &Path, element: &Element, warnings: &mut Vec<EditWarning>) {
    if element.api.as_deref() != Some(API_NONE) {
        return;
    }
    // `api = "none"` 时协议地址由 `entry` 派生（模型改了 `api` 但文件仍在盘）
    let Some(rel) = api_address_of(None, element.entry.as_deref()) else {
        return;
    };
    if !root.join(&rel).is_file() {
        return;
    }
    warnings.push(warning(
        ArchiApiFindingKind::ApiUnexpected.as_str(),
        contract_severity(ArchiApiFindingKind::ApiUnexpected),
        format!(
            "{} 声明 `api = \"none\"` 但协议 i 文件在盘：{rel}——删该协议文件或改 `api`（去掉 `\"none\"`）",
            element.fqn
        ),
    ));
}

/// 一条 warning 的装配：`kind` / `severity` 由调用方从既有两个单点取来（写面零新词表）。
fn warning(kind: &'static str, severity: &'static str, message: String) -> EditWarning {
    EditWarning {
        kind,
        severity,
        message,
    }
}

/// 路径类三条（`noPath` / `pathNotFound` / `duplicatePath`）在写面恒 `warn`。
///
/// **这是设计选择，不是报告档位的投影**：`duplicatePath` 在报告面是模型结构错
/// （`model.structuralErrors`，整图停摆），在写面是 `warn`（只提示）。理由按「此刻能不能
/// 改模型」：写面正是能改的那一刻，提示即够；报告面是结论面，它必须停摆。档位词仍复用
/// [`ApiFindingSeverity`] 一处，不另立档位表。
fn drift_severity() -> &'static str {
    ApiFindingSeverity::Warn.as_str()
}

/// 接口侧档位（取 [`crate::drift::report::severity`] 单点）。
///
/// 写面只报两条与元素事实无关的判据（P4 `docMissing` / P1 `apiUnexpected`），任一事实值
/// 都得同一档——传 `true` 不是为了「假定有代码」，而是这两条按类别定档，事实位不参与。
fn contract_severity(kind: ArchiApiFindingKind) -> &'static str {
    crate::drift::report::severity(kind, true).as_str()
}

/// 路径类字段（模型 `path` 条目）是否在盘：归一与越根判据归
/// [`checked_root`]（同一单点，写面 MUST NOT 自拼路径）。
fn path_on_disk(root: &Path, path: &str) -> bool {
    checked_root(path).is_some_and(|relative| root.join(relative).exists())
}

/// 派生 `<叶段>.md` 是否在盘（形态非法的 FQN 一律按「不在盘」处理——它派生不出路径）。
fn contract_on_disk(root: &Path, fqn: &str) -> bool {
    contract_path(root, fqn).is_some_and(|path| path.is_file())
}

/// 文档的 repo 相对展示串（派生不出路径时给一句成因，不静默留空）。
fn contract_relative(root: &Path, fqn: &str) -> String {
    contract_path(root, fqn)
        .map(|path| crate::api::display(root, &path))
        .unwrap_or_else(|| "（文档路径不可派生）".to_owned())
}
