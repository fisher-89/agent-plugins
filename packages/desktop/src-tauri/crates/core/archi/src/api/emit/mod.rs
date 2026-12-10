//! 生成物渲染的语言分派（单契约粒度）：`EmitTarget.kind` → [`rust`] / [`ts`]。
//!
//! **载元类型只有一个** [`super::ApiMeta`]（`schema` / `emit` / 索引三处共用）：本层
//! 只引用，MUST NOT 另立 `EmitMeta`。批量入口在 [`super::render_all`]（含索引与
//! `schema.json`），本层只管一个契约的一份生成物文本。
//!
//! **泛型零支持**：契约写泛型参数即契约错误——[`render_target`] 在分派前扫 `$defs`
//! 与类型名，命中即 `ApiError::Contract`，MUST NOT 产出 `<T>` 形态文本。
//!
//! **`x-class` 反向提示只在本处分派处发**：[`render_target`] 在分派前扫 `$defs` 本地
//! 条目，`properties` 非空且全为 `x-function` 却未标 `x-class` ⇒ 一行 `eprintln!` 警告
//! （每元素恰一次；两侧渲染器各报即双报，故 [`rust`] / [`ts`] 保持纯函数出 `String`、
//! 零 stderr）。正方向的 x-class 骨架 / `required` 判据由
//! [`super::schema::verify_defs`] 拦在装载期。两者都不进 `ArchiApiFindingKind` /
//! `apiFindings`，也不改 `--check` 退出码。
//!
//! **形态与透传命名由调用方给**（D40 / D41）：[`EmitTarget::form`] 来自
//! [`super::paths::entry_state`] 的 `Resolved` 形态位（判据是「入口与根的关系」），
//! [`EmitTarget::modules`] 是「目标元素 FQN → [`ModuleRef`]」的查表结果（两条值分别经
//! [`super::paths::module_name`] 与 [`super::paths::rust_module_path`] 产出）。渲染器只读
//! 这两个字段、零派生、零读模型——MUST NOT 出现第二套形态判据（如「末段是否含 `.`」）
//! 或第二套命名（如从 FQN 末段派生）。
//!
//! **解析表零拷贝、零读盘**：跨元素 `$ref` 的 facet 递归要能看见目标元素的 `$defs`，
//! 该读面就是 [`render_target`] 的第五参——直接借用 [`super::ApiSnapshot::schemas`]
//! （「FQN → 接口原文」），MUST NOT 新建 `$defs` 投影拷贝、MUST NOT 在渲染期读盘。
//! `$ref` 字符串 → 目标 `$defs` 条目的定位单点是 [`def_entry`]。
//!
//! 边界：纯函数出 `String`，**零写盘**（写盘单点在 `crates/infra/archi`）。

pub mod rust;
pub mod ts;

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::contract::{is_reexport_entry, Contract};
use super::paths::{EntryForm, GeneratedKind};
use super::{reexport_target, ref_name, short_digest, ApiError, ApiMeta};

/// 单份生成物的渲染目标（语言 + 入口形态 + 透传查表）。
///
/// **形态与透传路径由调用方给**（D40 / D41）：渲染器只读字段、零派生、零读模型。
/// 落点路径与元素根**不是渲染入参**（D58）：生成物落点由调用方直接写进
/// [`super::GeneratedFile`]，TS specifier 由 [`ModuleRef::ts_specifier`] 决定（入口到入口
/// 的相对路径由 [`super::paths::ts_import_specifier`] 单点产出）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmitTarget {
    /// 生成物语言（决定渲染器）
    pub kind: GeneratedKind,
    /// 入口形态（调用方经 [`super::paths::entry_state`] 的 `Resolved` 求出；保留为调用方
    /// 事实，渲染器零形态推导、零消费）
    pub form: EntryForm,
    /// 本元素是否为 `package`（公共边界）：决定实现文件的重导出形态
    /// （`pub use api_gen::{...}` vs `pub(crate) use api_gen::{...}`）
    pub is_public: bool,
    /// 透传目标查表（键 = 目标元素 FQN；调用方从元素表逐条解析）
    pub modules: BTreeMap<String, ModuleRef>,
}

/// 一条透传目标的三项事实（D40 的唯一承载形态）：Rust 侧读
/// [`ModuleRef::module_path`] 与 [`ModuleRef::is_public`]、TS 侧读
/// [`ModuleRef::ts_specifier`]，互不派生。
///
/// **MUST NOT 合并为单字符串**：Rust 模块路径（目标根相对 crate `src/` 的逐段路径）与
/// TS import specifier（来源生成物到目标生成物的相对路径）是两个语言事实，`is_public`
/// （目标是否公共边界）是第三个——塞进一个字符串就得让渲染器再切一次，那正是 D40 要消灭
/// 的二次派生。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleRef {
    /// 目标元素根的 Rust 模块路径（由 [`super::paths::rust_module_path`] 产出；TS 渲染
    /// 不读，可为空串）
    pub module_path: String,
    /// TS 侧 import specifier（由 [`super::paths::ts_import_specifier`] 按来源 / 目标入口
    /// 产出；Rust 渲染不读，为 `None`）——目标无可用入口时也 `None`
    pub ts_specifier: Option<String>,
    /// 目标元素是否为 `package`（公共边界）：决定透传的
    /// `pub use` / `pub(crate) use`——内部 `module` 的类型不对外提升
    pub is_public: bool,
}

/// 按语言分派渲染（单契约粒度；出文本、零写盘）。
///
/// `schemas` 是「目标元素 FQN → 接口原文」的只读表（[`super::ApiSnapshot::schemas`]，
/// 唯一装配点是 [`super::render_all`]）：跨元素 `$ref` 的 facet 递归只读它，零新读盘。
pub fn render_target(
    target: &EmitTarget,
    contract: &Contract,
    schema: &Value,
    meta: &ApiMeta,
    schemas: &BTreeMap<String, Value>,
) -> Result<String, ApiError> {
    reject_generics(contract, schema)?;
    warn_missing_x_class(contract, schema);
    Ok(match target.kind {
        GeneratedKind::Rust => rust::render(contract, schema, meta, target, schemas),
        GeneratedKind::TypeScript => ts::render(contract, schema, meta, target, schemas),
    })
}

/// `$ref` 字符串 → 目标 `$defs` 条目（本文件与跨元素两种引用形态的**唯一定位点**）。
///
/// 同文件引用（`#/$defs/<名>`）走 `local`（本元素 `$defs`）；外部引用先经
/// [`reexport_target`] 求出目标元素 FQN，再取该元素 `$defs` 的 [`ref_name`] 条目。
/// 目标不在表 / 目标无 `$defs` / `$defs` 里没这个条目 ⇒ `None`——调用方（facet 推导）
/// 按「推不出来」保守处理，MUST NOT 报错：不可解析 `$ref` 是判据面（`apiRefMissing`）
/// 的事实，渲染期不是第二份判据。
fn def_entry<'a>(
    local: Option<&'a Map<String, Value>>,
    from: &str,
    reference: &str,
    schemas: &'a BTreeMap<String, Value>,
) -> Option<&'a Value> {
    match reexport_target(from, reference) {
        None => local?.get(&ref_name(reference)),
        Some(target) => schemas
            .get(&target)?
            .get("$defs")?
            .as_object()?
            .get(&ref_name(reference)),
    }
}

/// 「`properties` 全为函数却未标 `x-class`」的提示（**警告，非错误**）。
///
/// `x-class` 消灭「形状推导误判 trait」的静默故障，但函数指针结构体是**合法意图**，
/// 不能一刀切拒绝——故按 spec 产警告：单点在语言分派处（每元素恰一次），不进报告面、
/// 不改 `--check` 退出码。
fn warn_missing_x_class(contract: &Contract, schema: &Value) {
    for (name, definition) in local_defs(schema) {
        let Some(object) = definition.as_object() else {
            continue;
        };
        if object.get("x-class").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let Some(properties) = object.get("properties").and_then(Value::as_object) else {
            continue;
        };
        if properties.is_empty()
            || !properties
                .values()
                .all(|property| property.get("x-function").is_some())
        {
            continue;
        }
        eprintln!(
            "警告：{}: 类型 {} 的 properties 全为函数却未标 x-class —— 若本意是 trait，请加 \"x-class\": true",
            contract.file, name
        );
    }
}

/// 泛型零支持判据：`$defs` 值含 `typeParameters` / `typeArguments`，或类型名带
/// `<`…`>` 形态，即契约错误并点名该类型。
fn reject_generics(contract: &Contract, schema: &Value) -> Result<(), ApiError> {
    let Some(defs) = schema.get("$defs").and_then(Value::as_object) else {
        return Ok(());
    };
    for (name, definition) in defs {
        if name.contains('<') || name.contains('>') {
            return Err(ApiError::Contract(format!(
                "{}: 类型名 `{name}` 含泛型参数——泛型零支持（契约 MUST NOT 声明泛型）",
                contract.file
            )));
        }
        if let Some(definition) = definition.as_object() {
            for marker in ["typeParameters", "typeArguments"] {
                if definition.contains_key(marker) {
                    return Err(ApiError::Contract(format!(
                        "{}: 类型 `{name}` 含 `{marker}`——泛型零支持（契约 MUST NOT 声明泛型）",
                        contract.file
                    )));
                }
            }
        }
    }
    Ok(())
}

/// 契约里的操作清单**剔除构造器**（构造器由 `$defs` 条目自动产出，MUST NOT 由契约
/// 声明，也不在本层的产物里重复输出）。
pub(crate) fn declared_ops(contract: &Contract) -> Vec<&super::contract::ContractOp> {
    contract
        .ops
        .iter()
        .filter(|op| !super::contract::is_constructor(&op.id))
        .collect()
}

/// `$defs` 的透传条目与本地定义分流：返回（名字，目标引用）。
///
/// 分类与 `Contract` / `dto` / `def_shape` 同源（[`is_reexport_entry`] 是唯一判据）；
/// 本函数只补「取 `$ref` 原文」这一步。
pub(crate) fn reexport_defs(schema: &Value) -> Vec<(String, String)> {
    let Some(defs) = schema.get("$defs").and_then(Value::as_object) else {
        return Vec::new();
    };
    defs.iter()
        .filter(|(_, definition)| is_reexport_entry(definition))
        .filter_map(|(name, definition)| {
            let reference = definition.get("$ref")?.as_str()?;
            Some((name.clone(), reference.to_owned()))
        })
        .collect()
}

/// 本地定义（非透传条目）的名字清单（`$defs` 声明序，零排序、零合并）。
///
/// 分类与 `Contract` / `dto` / `def_shape` 同源（[`is_reexport_entry`]）；非对象条目仍按本地
/// 定义放行（它们由装载期的「值必须是 JSON 对象」拒收，不在本层兜底）。
pub(crate) fn local_defs(schema: &Value) -> Vec<(String, Value)> {
    let Some(defs) = schema.get("$defs").and_then(Value::as_object) else {
        return Vec::new();
    };
    defs.iter()
        .filter(|(_, definition)| !is_reexport_entry(definition))
        .map(|(name, definition)| (name.clone(), definition.clone()))
        .collect()
}

/// 头注释块（`.i.rs` / `.i.ts` 共用文案；语言注释前缀由各渲染器给）。
pub(crate) fn notice_lines(meta: &ApiMeta) -> Vec<String> {
    vec![format!(
        "生成于 archi-api {} · common.json@{} —— 勿手改",
        meta.tool_version,
        short_digest(&meta.common_digest)
    )]
}

#[cfg(test)]
mod mod_test;
#[cfg(test)]
mod rust_test;
#[cfg(test)]
mod ts_test;
