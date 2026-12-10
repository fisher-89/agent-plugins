//! 规范名策略的**唯一派生点**（§13）：符号名的形态判据、语言派生（Rust 恒等 /
//! TS camelCase）、伴生名构造（`<F>` / `<C>Protocol` / `<C>Constructor`）与
//! 「语言标识符 → 规范名」映射表。
//!
//! **两类键**：符号键（类型 PascalCase、值 snake_case）由写闸校验；数据键是 wire 名，
//! 不参与本模块的规范名派生（[`field_ident`] 只做 wire → Rust 本地标识符的机械转换）。
//! 严格形态保证 snake ↔ camel 双射 ⇒ 派生不会把两个规范名合并成同一个 TS 标识符。
//!
//! **TS 保留字**：值位（function const 名 / 参数名）命中保留字时加 `_` 后缀；方法与静态
//! 是属性位，关键字合法，不转义。Rust 值位命中关键字出 `r#`（[`field_ident`] 单点）。
//!
//! 边界：纯函数、零读盘、零写盘；错误只经 [`ApiError::Contract`] 出。

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::contract::{
    is_class_definition, Contract, ExportKind, X_CONSTRUCTOR, X_FUNCTION, X_STATIC,
};
use super::paths::is_rust_keyword;
use super::ApiError;

/// 值符号规范名：严格 snake_case（`[a-z][a-z0-9]*(_[a-z0-9]+)*`）。
///
/// `self` / `super` / `crate` 与 `Self` 不可 raw 转义，结构上排除（与数据字段的四词
/// 拒收同源）；其余 Rust 关键字交给 [`field_ident`] 的 `r#`。
pub(crate) fn is_value_symbol(name: &str) -> bool {
    if matches!(name, "self" | "Self" | "super" | "crate") {
        return false;
    }
    let mut characters = name.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    if !first.is_ascii_lowercase() {
        return false;
    }
    let mut after_underscore = false;
    for character in characters {
        if character == '_' {
            if after_underscore {
                return false;
            }
            after_underscore = true;
        } else if character.is_ascii_lowercase() || character.is_ascii_digit() {
            after_underscore = false;
        } else {
            return false;
        }
    }
    !after_underscore
}

/// 类型符号规范名：PascalCase（`[A-Z][A-Za-z0-9]*`）；`Self` 是 Rust 保留字且不可 raw。
pub(crate) fn is_type_symbol(name: &str) -> bool {
    if name == "Self" {
        return false;
    }
    let mut characters = name.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    first.is_ascii_uppercase() && characters.all(|character| character.is_ascii_alphanumeric())
}

/// `snake_case` → `camelCase`（TS 值位）：按 `_` 分段，首段小写首字符、其余段大写
/// 首字符；无 `_` 的输入只小写首字符（渲染期对非规范输入的确定性兜底）。
pub(crate) fn camel_case(name: &str) -> String {
    let mut camel = String::new();
    for (index, segment) in name
        .split('_')
        .filter(|segment| !segment.is_empty())
        .enumerate()
    {
        let mut characters = segment.chars();
        let Some(first) = characters.next() else {
            continue;
        };
        let first = if index == 0 {
            first.to_ascii_lowercase()
        } else {
            first.to_ascii_uppercase()
        };
        camel.push(first);
        camel.push_str(characters.as_str());
    }
    camel
}

/// `snake_case` → `PascalCase`（`<F>` / 错误建议名）：每段大写首字符。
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

/// TS 值标识符：camelCase + 保留字 `_` 后缀。
///
/// 参数名在 TS 函数类型里只是展示名，`tsc` 不比较；函数 const 名是值绑定，命中保留字
/// 时作者按同一后缀写手写 `.ts`。属性位（方法 / 静态）不受影响。
pub(crate) fn ts_value_ident(name: &str) -> String {
    let ident = camel_case(name);
    if is_ts_reserved(&ident) {
        format!("{ident}_")
    } else {
        ident
    }
}

/// 函数类型别名 `<F>`（Rust / TS 同名；Rust 本轮仍 witness-only）。
pub(crate) fn function_alias(name: &str) -> String {
    pascal_case(name)
}

/// class 的 Rust trait 伴生名。
pub(crate) fn protocol_trait(class: &str) -> String {
    format!("{class}Protocol")
}

/// class 的 TS 构造器 interface 伴生名。
pub(crate) fn constructor_interface(class: &str) -> String {
    format!("{class}Constructor")
}

/// ES 模块（严格模式）下不可作绑定名的词；`eval` / `arguments` 同属严格模式禁绑名。
const TS_RESERVED: &[&str] = &[
    "arguments",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "eval",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// TS 保留字判据（[`TS_RESERVED`] 的唯一读者）。
fn is_ts_reserved(name: &str) -> bool {
    TS_RESERVED.contains(&name)
}

/// 「语言标识符 → 规范名」映射表（drift 与 `apiMissing` / `apiUndeclared` 共用）。
///
/// 由**已声明名显式派生**，不做大小写反推：函数导出覆盖 `<F>` / TS camel / Rust `r#`，
/// class 覆盖 `<C>Protocol` / `<C>Constructor`，公共 class 成员覆盖 camel / `r#`
/// （成员存在性检查用）。内部 class 与其伴生名不进表——它们不是公共关系名。
/// 严格规范名 + 伴生名写闸保证表无歧义（两个规范名不会派生同一个标识符）。
pub(crate) fn identifier_map(contract: &Contract) -> BTreeMap<String, String> {
    let mut identifiers: BTreeMap<String, String> = BTreeMap::new();
    for (name, kind) in &contract.public_surface {
        match kind {
            ExportKind::Function => {
                remember(&mut identifiers, name, name);
                remember(&mut identifiers, &field_ident(name), name);
                remember(&mut identifiers, &ts_value_ident(name), name);
                remember(&mut identifiers, &function_alias(name), name);
            }
            ExportKind::Class => {
                remember(&mut identifiers, name, name);
                remember(&mut identifiers, &protocol_trait(name), name);
                remember(&mut identifiers, &constructor_interface(name), name);
            }
            ExportKind::Type => remember(&mut identifiers, name, name),
        }
    }
    for class in &contract.public_classes {
        let Some(definition) = contract.classes.get(class) else {
            continue;
        };
        for member in class_members(definition) {
            remember(&mut identifiers, &member, &member);
            remember(&mut identifiers, &field_ident(&member), &member);
            remember(&mut identifiers, &ts_value_ident(&member), &member);
        }
    }
    identifiers
}

/// 映射表插入（先到先得；写闸保证无冲突，这里的 `or_insert` 只作确定性兜底）。
fn remember(identifiers: &mut BTreeMap<String, String>, ident: &str, canonical: &str) {
    identifiers
        .entry(ident.to_owned())
        .or_insert_with(|| canonical.to_owned());
}

/// class 条目的成员名（方法 + `x-static`；构造器 `new` 不参与存在性检查）。
fn class_members(definition: &Value) -> Vec<String> {
    let mut members: Vec<String> = definition
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(_, property)| property.get(X_FUNCTION).is_some())
        .map(|(member, _)| member.clone())
        .collect();
    members.extend(
        definition
            .get(X_STATIC)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(member, _)| member.clone()),
    );
    members
}

/// 写闸的规范名校验（`contract::verify` 的末趟）：符号形态 → 伴生名碰撞 → TS 实例面碰撞。
///
/// 排在 ASCII 七族闸与类预留名闸之后：名字不可表达时先报既有族别错误；本趟只判
/// 「ASCII 合法但不符合规范名 / 派生碰撞」的形态。
pub(crate) fn verify(contract: &Contract, schema: &Value) -> Result<(), ApiError> {
    for (name, kind) in &contract.public_surface {
        match kind {
            ExportKind::Function => require_value(contract, "函数导出名", name)?,
            ExportKind::Class => require_type(contract, "class 导出名", name)?,
            ExportKind::Type => require_type(contract, "类型导出名", name)?,
        }
    }
    for op in &contract.ops {
        for param in param_names(&op.signature) {
            require_value(contract, "参数名", &param)?;
        }
    }
    if let Some(defs) = schema.get("$defs").and_then(Value::as_object) {
        for (name, definition) in defs {
            require_type(contract, "$defs 键名", name)?;
            verify_members(contract, definition)?;
        }
    }
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        // 顶层导出名已由 `public_surface` 按 kind 判过（Function / Class / Type）；
        // 这里只补顶层 class 的成员面。
        for (_, property) in properties {
            if is_class_definition(property) {
                verify_members(contract, property)?;
            }
        }
    }
    verify_companions(contract, schema)?;
    verify_ts_instance_collisions(contract)
}

/// 条目成员的方法 / `x-static` 名与参数（数据字段键是 wire 名，不参与规范名校验）。
fn verify_members(contract: &Contract, definition: &Value) -> Result<(), ApiError> {
    if let Some(properties) = definition.get("properties").and_then(Value::as_object) {
        for (member, property) in properties {
            let Some(function) = property.get(X_FUNCTION) else {
                continue;
            };
            require_value(contract, "方法名", member)?;
            for param in param_names(function) {
                require_value(contract, "参数名", &param)?;
            }
        }
    }
    if !is_class_definition(definition) {
        return Ok(());
    }
    if let Some(constructor) = definition
        .get(X_CONSTRUCTOR)
        .and_then(|constructor| constructor.get(X_FUNCTION))
    {
        for param in param_names(constructor) {
            require_value(contract, "参数名", &param)?;
        }
    }
    if let Some(statics) = definition.get(X_STATIC).and_then(Value::as_object) {
        for (member, value) in statics {
            require_value(contract, "x-static 名", member)?;
            if let Some(function) = value.get(X_FUNCTION) {
                for param in param_names(function) {
                    require_value(contract, "参数名", &param)?;
                }
            }
        }
    }
    Ok(())
}

/// `x-function` 形态值里的 `params[].name`（包裹 / 解包同判；缺名不产出条目）。
fn param_names(function: &Value) -> Vec<String> {
    let function = function.get(X_FUNCTION).unwrap_or(function);
    function
        .get("params")
        .and_then(Value::as_array)
        .map(|params| {
            params
                .iter()
                .filter_map(|param| param.get("name").and_then(Value::as_str))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// 伴生名碰撞：`<F>` / `<C>Protocol` / `<C>Constructor`（按语言实际产出，统一按类型
/// 命名空间预留）MUST NOT 与同元素已声明的类型 / class 名重名，也 MUST NOT 彼此重名。
fn verify_companions(contract: &Contract, schema: &Value) -> Result<(), ApiError> {
    let mut declared: BTreeSet<String> = BTreeSet::new();
    if let Some(defs) = schema.get("$defs").and_then(Value::as_object) {
        declared.extend(defs.keys().cloned());
    }
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        for (name, property) in properties {
            if property.get(X_FUNCTION).is_none() {
                declared.insert(name.clone());
            }
        }
    }
    let mut companions: BTreeMap<String, String> = BTreeMap::new();
    for (name, kind) in &contract.public_surface {
        if *kind == ExportKind::Function {
            verify_companion(
                contract,
                &declared,
                &mut companions,
                &function_alias(name),
                &format!("function `{name}` 的类型别名 `<F>`"),
            )?;
        }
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

/// TS 实例 interface 的重复成员：方法 / `x-static` 派生出的 camelCase 名 MUST NOT 与
/// 同 class 数据字段的 wire 名重名。
fn verify_ts_instance_collisions(contract: &Contract) -> Result<(), ApiError> {
    for (class, definition) in &contract.classes {
        let Some(properties) = definition.get("properties").and_then(Value::as_object) else {
            continue;
        };
        let fields: BTreeSet<&str> = properties
            .iter()
            .filter(|(_, property)| property.get(X_FUNCTION).is_none())
            .map(|(field, _)| field.as_str())
            .collect();
        for (member, property) in properties {
            if property.get(X_FUNCTION).is_none() {
                continue;
            }
            let derived = ts_value_ident(member);
            if fields.contains(derived.as_str()) {
                return Err(instance_collision_error(
                    contract, class, member, &derived, false,
                ));
            }
        }
        let Some(statics) = definition.get(X_STATIC).and_then(Value::as_object) else {
            continue;
        };
        for member in statics.keys() {
            let derived = ts_value_ident(member);
            if fields.contains(derived.as_str()) {
                return Err(instance_collision_error(
                    contract, class, member, &derived, true,
                ));
            }
        }
    }
    Ok(())
}

/// TS 实例面碰撞的错误面（`static_member` 只影响族别措辞）。
fn instance_collision_error(
    contract: &Contract,
    class: &str,
    member: &str,
    derived: &str,
    static_member: bool,
) -> ApiError {
    let family = if static_member { "x-static" } else { "方法" };
    ApiError::Contract(format!(
        "{}: class `{class}` 的 {family} `{member}` 派生为 TS `{derived}`，与该 class 的数据\
         字段同名（实例 interface 重复成员）；请改字段 wire 名或该成员名",
        contract.file
    ))
}

/// 值符号形态闸（错误带族别、约束与一个可执行的改名建议）。
fn require_value(contract: &Contract, family: &str, name: &str) -> Result<(), ApiError> {
    if is_value_symbol(name) {
        return Ok(());
    }
    Err(ApiError::Contract(format!(
        "{}: {family} `{name}` 不符合规范名——值符号 MUST 是 snake_case（\
         `[a-z][a-z0-9]*(_[a-z0-9]+)*`；`self` / `super` / `crate` 不可 raw 转义）。\
         语言侧按 kind 机械派生（Rust 同名 / 关键字 `r#`，TS camelCase），非规范名会让\
         派生歧义或碰撞；请改名为 `{}` 形态",
        contract.file,
        value_suggestion(name)
    )))
}

/// 类型符号形态闸。
fn require_type(contract: &Contract, family: &str, name: &str) -> Result<(), ApiError> {
    if is_type_symbol(name) {
        return Ok(());
    }
    Err(ApiError::Contract(format!(
        "{}: {family} `{name}` 不符合规范名——类型符号 MUST 是 PascalCase（\
         `[A-Z][A-Za-z0-9]*`，且不得为 `Self`）。类型名在两侧语言恒等，非规范名无法机械\
         避开伴生名（`<F>` / `<C>Protocol` / `<C>Constructor`）；请改名为 `{}` 形态",
        contract.file,
        type_suggestion(name)
    )))
}

/// 值符号的改名建议：剥 `r#` 后的 snake 形态；四不可 raw 词补 `_value` 后缀。
fn value_suggestion(name: &str) -> String {
    let snake = field_ident(name);
    let snake = snake.strip_prefix(RAW_PREFIX).unwrap_or(&snake);
    if matches!(snake, "self" | "Self" | "super" | "crate") {
        format!("{snake}_value")
    } else {
        snake.to_owned()
    }
}

/// 类型符号的改名建议（`Self` 无 raw 形态，补 `Type` 后缀）。
fn type_suggestion(name: &str) -> String {
    if name == "Self" {
        return "SelfType".to_owned();
    }
    let pascal = pascal_case(name);
    if pascal.is_empty() {
        "Type".to_owned()
    } else {
        pascal
    }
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
