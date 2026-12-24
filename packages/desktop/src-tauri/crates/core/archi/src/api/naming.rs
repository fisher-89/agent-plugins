//! 协议命名闸（**语法 + 命名，单文件、零模型**）：写闸（`write` / `edit`）与抽取 / 装载
//! 的**同一判据**。
//!
//! 射程 = 文件名 `<主干>.i.rs` / `<主干>.i.ts`（命名判据在
//! [`crate::scan::is_generated_file_name`]）；判据只吃「本文件」——跨元素的一切
//! （`protocolForeignDep` / `protocolUndeclaredDep` / `protocolUnlinked` / 与代码对账）
//! 留到轮末 `archi_check` / `archi_api_check`。
//!
//! **命名四判据**（照 `desktop-archi-api` 的协议约定）：① trait 名必须 `Ops`；② **顶层自由
//! fn 一律拒**（协议文件只声明不实现：op 写进 `pub trait Ops`、见证写 `impl Ops for ()`；
//! 顶层无体 `fn f();` 在 Rust 语法非法，归 [`ApiError::Syntax`]）；③ Rust 类型 `PascalCase` /
//! 方法 `snake_case`、TS 成员写 `public` 且 constructor 不写 `public`；④ 文件内不得重名。
//!
//! **语法错与命名错可辨**：语法失败 ⇒ [`ApiError::Syntax`]，命名 / 重名失败 ⇒
//! [`ApiError::Contract`]（`drift::check` 据此映射 `CheckError::Syntax`）。
//!
//! 边界：纯函数、零读盘、零写盘、零 spawn。

use std::collections::BTreeSet;

use oxc_allocator::Allocator;
use oxc_ast::ast::{ClassElement, Declaration, MethodDefinitionKind, Statement, TSAccessibility};
use oxc_parser::Parser;
use oxc_span::SourceType;

use syn::spanned::Spanned;

use super::paths::Language;
use super::ApiError;

/// 协议文件的语法 + 命名闸（**唯一实现**：写闸与装载消费共用本函数）。
///
/// 语法：Rust `syn::parse_file` / TS oxc `Parser`（与 `api/extract/{rust,ts}.rs` 同一份
/// parser）⇒ 失败即 [`ApiError::Syntax`]（带行号）。
/// 命名：四判据 ⇒ 失败即 [`ApiError::Contract`]（带行号 + 期望 + 出路）。
pub fn verify_protocol(language: Language, source: &str) -> Result<(), ApiError> {
    match language {
        Language::Rust => verify_rust(source),
        Language::TypeScript => verify_ts(source),
        Language::Unknown => Err(ApiError::Contract(
            "协议文件语言不可判（扩展名须为 `.i.rs` / `.i.ts`）".to_owned(),
        )),
    }
}

/// Rust 协议闸（`syn`）。
fn verify_rust(source: &str) -> Result<(), ApiError> {
    let parsed = syn::parse_file(source).map_err(|error| {
        ApiError::Syntax(format!(
            "第 {} 行：协议文件语法错：{error}",
            error.span().start().line
        ))
    })?;
    let mut names: BTreeSet<String> = BTreeSet::new();
    for item in &parsed.items {
        match item {
            syn::Item::Trait(item_trait) => {
                let name = item_trait.ident.to_string();
                if !matches!(&item_trait.vis, syn::Visibility::Public(_)) {
                    return Err(ApiError::Contract(format!(
                        "第 {} 行：协议 trait MUST 是 `pub trait Ops`（期望 `pub`）——把第 {} 行的 `trait {name}` 改成 `pub trait Ops`",
                        item_trait.ident.span().start().line,
                        item_trait.ident.span().start().line
                    )));
                }
                if name != "Ops" {
                    return Err(ApiError::Contract(format!(
                        "第 {} 行：协议 trait 名必须 `Ops`（读到 `{name}`）——重命名为 `pub trait Ops`",
                        item_trait.ident.span().start().line
                    )));
                }
                if !names.insert(name) {
                    return Err(ApiError::Contract(format!(
                        "第 {} 行：文件内重名（`Ops` 已声明）——一个协议文件只许一个 `pub trait Ops`",
                        item_trait.ident.span().start().line
                    )));
                }
                for trait_item in &item_trait.items {
                    let syn::TraitItem::Fn(method) = trait_item else {
                        continue;
                    };
                    let method_name = method.sig.ident.to_string();
                    let line = method.sig.ident.span().start().line;
                    if !is_snake_case(&method_name) {
                        return Err(ApiError::Contract(format!(
                            "第 {line} 行：方法名 `{method_name}` 不是 `snake_case`——Rust 方法按语言习惯写 `snake_case`"
                        )));
                    }
                    if !names.insert(format!("Ops::{method_name}")) {
                        return Err(ApiError::Contract(format!(
                            "第 {line} 行：文件内重名（`{method_name}` 已声明）——`pub trait Ops` 内不得有同名方法"
                        )));
                    }
                }
            }
            syn::Item::Struct(item_struct) => {
                check_rust_type(&item_struct.ident, &mut names)?;
            }
            syn::Item::Enum(item_enum) => {
                check_rust_type(&item_enum.ident, &mut names)?;
            }
            syn::Item::Type(item_type) => {
                check_rust_type(&item_type.ident, &mut names)?;
            }
            syn::Item::Fn(item_fn) => {
                let name = item_fn.sig.ident.to_string();
                let line = item_fn.sig.ident.span().start().line;
                return Err(ApiError::Contract(format!(
                    "第 {line} 行：顶层自由 fn `{name}` 非法——协议文件只声明不实现：op 写进 `pub trait Ops`；见证写 `impl Ops for ()`"
                )));
            }
            // 顶层无体 `fn f();`：`syn` 解成 `Item::Verbatim`（无函数体不是合法模块项），
            // 语法层面即非法 ⇒ [`ApiError::Syntax`]。
            syn::Item::Verbatim(tokens) if is_bodyless_fn(tokens) => {
                let line = tokens.span().start().line;
                return Err(ApiError::Syntax(format!(
                    "第 {line} 行：协议顶层无体自由 fn 非法（无函数体的 `fn` 不是合法模块项）——op 写进 `pub trait Ops`；见证写 `impl Ops for ()`"
                )));
            }
            _ => {}
        }
    }
    Ok(())
}

/// `Item::Verbatim` 的 token 流是否是无体自由 `fn`（可选 `pub` / `pub(...)` 可见性前缀）。
fn is_bodyless_fn(tokens: &proc_macro2::TokenStream) -> bool {
    let mut iter = tokens.clone().into_iter().peekable();
    while let Some(token) = iter.next() {
        match token {
            proc_macro2::TokenTree::Ident(ident) if ident == "pub" => {
                if matches!(iter.peek(), Some(proc_macro2::TokenTree::Group(_))) {
                    iter.next();
                }
            }
            proc_macro2::TokenTree::Ident(ident) => return ident == "fn",
            _ => return false,
        }
    }
    false
}

/// 一个 Rust 协议类型声明的命名 + 重名判据。
fn check_rust_type(ident: &syn::Ident, names: &mut BTreeSet<String>) -> Result<(), ApiError> {
    let name = ident.to_string();
    let line = ident.span().start().line;
    if !is_pascal_case(&name) {
        return Err(ApiError::Contract(format!(
            "第 {line} 行：类型名 `{name}` 不是 `PascalCase`——Rust 类型按语言习惯写 `PascalCase`"
        )));
    }
    if !names.insert(name.clone()) {
        return Err(ApiError::Contract(format!(
            "第 {line} 行：文件内重名（`{name}` 已声明）——同名两项会把协议声明集变成二义"
        )));
    }
    Ok(())
}

/// TS 协议闸（oxc）。
fn verify_ts(source: &str) -> Result<(), ApiError> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    if let Some(error) = parsed.diagnostics.first() {
        let offset = error
            .labels
            .first()
            .map(|label| label.offset() as usize)
            .unwrap_or(0);
        let line = line_of(source, offset);
        return Err(ApiError::Syntax(format!(
            "第 {line} 行：协议文件语法错：{}",
            error.message
        )));
    }
    let mut names: BTreeSet<String> = BTreeSet::new();
    for statement in &parsed.program.body {
        let Statement::ExportDeclaration(export) = statement else {
            continue;
        };
        let line = line_of(source, export.span.start as usize);
        match &export.declaration {
            Declaration::FunctionDeclaration(function) if function.declare => {
                if function.r#async {
                    return Err(ApiError::Contract(format!(
                        "第 {line} 行：`declare async function` 语法非法（TS1040）——async 写返回类型 `Promise<T>`"
                    )));
                }
                if let Some(id) = &function.id {
                    let name = id.name.to_string();
                    if !names.insert(name.clone()) {
                        return Err(ApiError::Contract(format!(
                            "第 {line} 行：文件内重名（`{name}` 已声明）"
                        )));
                    }
                }
            }
            Declaration::ClassDeclaration(class) if class.declare => {
                if let Some(id) = &class.id {
                    let name = id.name.to_string();
                    if !names.insert(name.clone()) {
                        return Err(ApiError::Contract(format!(
                            "第 {line} 行：文件内重名（`{name}` 已声明）"
                        )));
                    }
                }
                for element in &class.body.body {
                    let (accessibility, is_constructor, member_line) = match element {
                        ClassElement::MethodDefinition(method) => (
                            method.accessibility,
                            method.kind == MethodDefinitionKind::Constructor,
                            line_of(source, method.span.start as usize),
                        ),
                        ClassElement::PropertyDefinition(property) => (
                            property.accessibility,
                            false,
                            line_of(source, property.span.start as usize),
                        ),
                        _ => continue,
                    };
                    if is_constructor {
                        if accessibility == Some(TSAccessibility::Public) {
                            return Err(ApiError::Contract(format!(
                                "第 {member_line} 行：constructor 不写 `public`——去掉 `public`"
                            )));
                        }
                        continue;
                    }
                    if accessibility != Some(TSAccessibility::Public) {
                        return Err(ApiError::Contract(format!(
                            "第 {member_line} 行：协议 class 成员必须显式 `public`——补 `public`"
                        )));
                    }
                }
            }
            Declaration::VariableDeclaration(variable) if variable.declare => {
                for declarator in &variable.declarations {
                    if let oxc_ast::ast::BindingPattern::BindingIdentifier(identifier) =
                        &declarator.id
                    {
                        let name = identifier.name.to_string();
                        if !names.insert(name.clone()) {
                            return Err(ApiError::Contract(format!(
                                "第 {line} 行：文件内重名（`{name}` 已声明）"
                            )));
                        }
                    }
                }
            }
            Declaration::TSInterfaceDeclaration(interface) => {
                let name = interface.id.name.to_string();
                if !names.insert(name.clone()) {
                    return Err(ApiError::Contract(format!(
                        "第 {line} 行：文件内重名（`{name}` 已声明）"
                    )));
                }
            }
            Declaration::TSTypeAliasDeclaration(alias) => {
                let name = alias.id.name.to_string();
                if !names.insert(name.clone()) {
                    return Err(ApiError::Contract(format!(
                        "第 {line} 行：文件内重名（`{name}` 已声明）"
                    )));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// 字节偏移 → 行号（1 起始；`char` 边界安全回退）。
fn line_of(source: &str, byte: usize) -> u32 {
    let mut end = byte.min(source.len());
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    1 + source[..end].matches('\n').count() as u32
}

/// `PascalCase` 判据（首字符大写、不含 `_`、其余为字母数字）。
fn is_pascal_case(name: &str) -> bool {
    let mut characters = name.chars();
    match characters.next() {
        Some(first) if first.is_ascii_uppercase() => {}
        _ => return false,
    }
    name.chars()
        .all(|character| character.is_ascii_alphanumeric())
}

/// `snake_case` 判据（全小写字母 / 数字 / `_`，首字符非数字）。
fn is_snake_case(name: &str) -> bool {
    let mut characters = name.chars();
    match characters.next() {
        Some(first) if first.is_ascii_lowercase() || first == '_' => {}
        _ => return false,
    }
    name.chars().all(|character| {
        character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
    })
}
