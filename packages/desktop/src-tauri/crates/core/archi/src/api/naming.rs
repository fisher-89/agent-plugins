//! Rust 本地标识符与语言伴生名的**唯一派生点**：数据字段 wire 名 → 本地
//! `snake_case`（关键字 `r#`）、函数类型别名 `<F>` 与 `<C>Protocol` / `<C>Constructor`
//! 构造。
//!
//! **不做跨语言大小写转换**：schema 的符号键（`properties` 导出名 / `$defs` 键 /
//! 方法 / `x-static` / 参数）就是元素实现语言里的源码标识符，渲染器原样使用；作者按
//! 语言习惯书写（Rust `snake_case`、TS `camelCase`）。本模块只持有语言内派生：数据键
//! （wire 名）→ Rust 本地字段名（[`field_ident`]），以及语言伴生名——`<F>` 是 `.i.ts`
//! 的类型别名（函数键的 PascalCase 派生），导出值名仍是 schema 键。
//!
//! 边界：纯函数、零读盘、零写盘。

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::contract::{is_constructor, is_op_reexport, Contract, X_FUNCTION};
use super::paths::is_rust_keyword;
use super::ApiError;

/// class 的 Rust trait 伴生名。
pub(crate) fn protocol_trait(class: &str) -> String {
    format!("{class}Protocol")
}

/// class 的 TS 构造器 interface 伴生名。
pub(crate) fn constructor_interface(class: &str) -> String {
    format!("{class}Constructor")
}

/// `snake_case` / `camelCase` → `PascalCase`（函数类型别名 `<F>`）：按 `_` 分段、每段大写
/// 首字符；无 `_` 的输入只大写首字符。`<F>` 是 `.i.ts` 的伴生名，不占导出名、不进模型。
pub(crate) fn pascal_case(name: &str) -> String {
    let mut pascal = String::new();
    for segment in name.split('_').filter(|segment| !segment.is_empty()) {
        let mut characters = segment.chars();
        let Some(first) = characters.next() else {
            continue;
        };
        pascal.push(first.to_ascii_uppercase());
        pascal.push_str(characters.as_str());
    }
    pascal
}

/// 函数类型别名 `<F>`（`.i.ts` 产物；导出值名仍是 schema 键）。
pub(crate) fn function_alias(name: &str) -> String {
    pascal_case(name)
}

/// 伴生名 → 声明名（漂移对账与 `archi_trace(edge)` 的 `edge_facts` 共用）：`<C>Protocol` /
/// `<C>Constructor` → 公共 class 名，`<F>` → 函数键。由声明名**显式派生**，不做大小写
/// 反推；写闸保证表无歧义。
pub(crate) fn companion_map(contract: &Contract) -> BTreeMap<String, String> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for class in &contract.public_classes {
        map.insert(protocol_trait(class), class.clone());
        map.insert(constructor_interface(class), class.clone());
    }
    for op in &contract.ops {
        if !is_constructor(&op.id) {
            map.insert(function_alias(&op.id), op.id.clone());
        }
    }
    map
}

/// 伴生名碰撞（窄闸）：`<F>` / `<C>Protocol` / `<C>Constructor` 由生成器派生，MUST NOT 与
/// 同元素已声明的类型 / class 名重名，也 MUST NOT 彼此重名。只约束生成物名字，不限制
/// 作者选用的符号键形态。
pub(crate) fn verify_companions(contract: &Contract, schema: &Value) -> Result<(), ApiError> {
    let mut declared: BTreeSet<String> = BTreeSet::new();
    if let Some(defs) = schema.get("$defs").and_then(Value::as_object) {
        declared.extend(defs.keys().cloned());
    }
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        for (name, property) in properties {
            // op reexport 键是 op 别名（占 `properties` 一侧），不进已声明类型名收集
            if property.get(X_FUNCTION).is_none() && !is_op_reexport(property) {
                declared.insert(name.clone());
            }
        }
    }
    let mut companions: BTreeMap<String, String> = BTreeMap::new();
    for op in &contract.ops {
        if is_constructor(&op.id) {
            continue;
        }
        verify_companion(
            contract,
            &declared,
            &mut companions,
            &function_alias(&op.id),
            &format!("function `{}` 的类型别名 `<F>`", op.id),
        )?;
    }
    for class in contract.classes.keys() {
        verify_companion(
            contract,
            &declared,
            &mut companions,
            &protocol_trait(class),
            &format!("class `{class}` 的 `<C>Protocol`"),
        )?;
        verify_companion(
            contract,
            &declared,
            &mut companions,
            &constructor_interface(class),
            &format!("class `{class}` 的 `<C>Constructor`"),
        )?;
    }
    Ok(())
}

/// 单个伴生名的两向碰撞判据（声明名 / 另一伴生名）。
fn verify_companion(
    contract: &Contract,
    declared: &BTreeSet<String>,
    companions: &mut BTreeMap<String, String>,
    name: &str,
    source: &str,
) -> Result<(), ApiError> {
    if declared.contains(name) {
        return Err(ApiError::Contract(format!(
            "{}: 伴生名 `{name}`（{source}）与同元素已声明的类型 / class 名重名——`<F>` / \
             `<C>Protocol` / `<C>Constructor` 由生成器派生，MUST NOT 与声明名冲突；请重命名\
             该声明或对应符号",
            contract.file
        )));
    }
    if let Some(previous) = companions.insert(name.to_owned(), source.to_owned()) {
        return Err(ApiError::Contract(format!(
            "{}: 伴生名 `{name}`（{source}）与另一个伴生名（{previous}）重名——三个伴生名共享\
             同一类型命名空间；请重命名对应符号",
            contract.file
        )));
    }
    Ok(())
}

/// 契约键 → Rust 本地字段名的**唯一派生点**（wire 名 → 本地标识符）：按词边界（小写 /
/// 数字 → 大写、连续大写 → 小写）切词后 `snake_case`；命中 [`is_rust_keyword`]（仓库唯一
/// 那张 51 词表）⇒ 原始标识符形态。
///
/// 词表只有一份（经 [`is_rust_keyword`] 读取）：`emit` 侧自抄一份会让模块段与字段位的
/// 判定分叉。四个**不可 raw** 的词（`self` / `Self` / `super` / `crate`）由装载期写闸
/// 拒收，故本函数结构上收不到它们。
pub(crate) fn field_ident(wire: &str) -> String {
    let characters: Vec<char> = wire.chars().collect();
    let mut name = String::new();
    for (index, character) in characters.iter().copied().enumerate() {
        if !character.is_ascii_alphanumeric() && character != '_' {
            if !name.is_empty() && !name.ends_with('_') {
                name.push('_');
            }
            continue;
        }
        if character.is_ascii_uppercase() {
            let previous = index.checked_sub(1).map(|at| characters[at]);
            let boundary = match previous {
                Some(previous) if previous.is_ascii_lowercase() || previous.is_ascii_digit() => {
                    true
                }
                Some(previous) if previous.is_ascii_uppercase() => characters
                    .get(index + 1)
                    .is_some_and(|next| next.is_ascii_lowercase()),
                _ => false,
            };
            if boundary && !name.is_empty() && !name.ends_with('_') {
                name.push('_');
            }
            name.push(character.to_ascii_lowercase());
            continue;
        }
        name.push(character.to_ascii_lowercase());
    }
    let name = name.trim_end_matches('_');
    if name.is_empty() {
        // 装载期已把契约名约束成 ASCII 标识符；本兜底只为直连渲染保住合法语法
        return "field".to_owned();
    }
    if is_rust_keyword(name) {
        return format!("r#{name}");
    }
    name.to_owned()
}

/// 本地字段名剥 `r#` 前缀后的串：serde 先剥 `r#` 再套 `rename_all`，故 round-trip 的
/// 比对必须用剥前缀后的名字（`r#type` 在 `camelCase` 下仍是 `type`）。
pub(crate) fn serde_name(wire: &str) -> String {
    let local = field_ident(wire);
    match local.strip_prefix(RAW_PREFIX) {
        Some(stripped) => stripped.to_owned(),
        None => local,
    }
}

/// 原始标识符前缀（本模块是唯一持有者：`field_ident` 是 `r#` 的唯一产出点）。
pub(crate) const RAW_PREFIX: &str = "r#";
