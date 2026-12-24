//! TS / JS 声明抽取（`oxc`，与 `scan/ts.rs` 同 AST 家族、零新依赖）。
//!
//! **取数面 = 导出面**（与 Rust 侧同一条纪律）：声明自身带 `export` 关键字，或被无
//! `from` 的具名导出（`export { A }`）点名，才算 API 面。无 `export` 且未被点名的顶层
//! `function` / `class` / `const` / `type` / `interface` / `enum` 一律不产出符号——它们对
//! 元素外不可达，混进导出集会让判据（`apiMissing` / `apiUndeclared`）把私有符号当成
//! 公开承诺。
//!
//! **无 `from` 的具名导出按名字取回本文件声明**：元数据遍为全部顶层声明建符号索引
//! （含未导出声明），分派遍按名字取回并改名——class / interface 成员随 owner 同步改名，
//! `export type` / `{ type A }` 把面收窄为类型。名字指向 `import` 绑定时转成指向该来源
//! 的具名透传（specifier 解析仍归闭包）；两处都找不到的名字静默跳过（不猜）。
//! `export { X as default }` 不产出——对外名 `default` 与 `export default` 同归留白。
//!
//! 抽取面由导出形态的 AST 决定：函数值三形态（`export function`、`export const` 的箭头
//! 函数与函数表达式）都是操作；class（声明与 class 表达式）抽公共成员；**interface 抽
//! 方法签名与内联函数类型的属性签名**（`owner` = interface 名）。**导出类型全由 AST 形态
//! 判定**（`export_kind` / `MethodDefinitionKind` / `TSAccessibility` / `PropertyKey`），
//! 不做源码文本匹配。`export const = memo(...)` / `forwardRef(...)` / `lazy(...)` 与其余
//! 调用初始化式是值（组件留白，`face = Value` 不冒充类型）；对象字面量与
//! `new Proxy(...)` 是值、不是 API 面（排除）；`export type` / `export interface` 是
//! 类型，`export class` / `export enum` 是类型 + 值双含义。
//!
//! **继承元数据是只读元数据遍**：`exported_item` 仍是唯一的导出形态分派点；另一遍
//! 顶层语句扫描登记顶层 `import` 绑定、class / interface 声明（含未导出、`export default`
//! 与 `const X = class …`）与**全量顶层声明的符号索引**（未导出声明只在被具名导出点名时
//! 才进符号面），供 [`crate::api::extract`] 的闭包层沿 `extends` 链物化继承成员。
//! `implements` 不入祖先链——它只断言兼容性，不提供实现。继承成员的克隆与跨文件解析
//! **不下沉进本文件**（本文件仍零读盘、零 specifier 解析）。
//!
//! **透传（`export … from` / `export * from`）由 [`extract_surface`] 的 `named` / `star`
//! 两面交给闭包**：闭包（递归 + 读盘 + specifier 解析 + 环防）落在
//! [`crate::api::extract::extract_element`] 那一层，本文件仍零读盘、零 specifier 解析。
//! [`extract_file`] 只交声明面（含无 `from` 具名导出取回的声明），故它对 `export … from`
//! 仍**零符号**。
//!
//! **三类留白（MUST NOT 被伪装成已实现）**：① `export * as ns from './x'` 跳过——它产出
//! 命名空间对象而非符号，不猜；② 跨元素 / 仓外 re-export 由闭包按同元素约束静默跳过
//! （本文件只交原始 specifier，不判归属）；③ `export default` **本期不抽**：对外名字由
//! 导入方决定（`import X from` 可任意命名），契约的 op / 类型名须是稳定标识符——从文件名
//! 或表达式反推名字即造第二套命名规则。
//!
//! **`unused` 本期生产面不产出（未接线）**：降级接口 [`apply_knip_report`] 已实现但
//! **零产品调用者**（产品路径不读 knip，见待决 5 / 12）——
//! 这是**显式留白**，不是疏漏：`ts_test` 的五条用例测的是接口正确性，不是接线状态。
//! 接线是独立变更。降级判据只此一条来源，MUST NOT 为 TS 造第二套死代码扫描。
//!
//! **`visibility` 的本期值域与留白**：本文件只产出 `External`（有 `export`）；
//! `Unused` 由 [`apply_knip_report`] 单一来源降级。`crateOnly` / `testOnly` 两值在 TS
//! 侧**本期留白**——两者的判据都需要跨文件 import 反向事实（「谁引用了这个符号」），而
//! 本取数器只吃单文件 AST（`extract_file(file, source)`），结构上拿不到。将来补齐所需
//! 的输入是 `scan` 的 `ImportFact`（specifier + `typeOnly`）与 knip 报告的 files 条目。
//! **文件名族不得作 proxy**：`.test.` / `.spec.` / `__tests__` / `fixtures` 与引用关系
//! 无必然联系（`foo.test.ts` 可以只被生产代码 import，`foo.ts` 也可只被测试 import），
//! 用文件名冒充 `testOnly` 是伪判据，不是近似。
//!
//! 边界：纯读源文本 + AST，零读盘、零写盘、零 spawn。

use std::collections::BTreeMap;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingPattern, Class, ClassElement, Declaration, ExportDefaultDeclarationKind,
    ExportFromDeclaration, ExportNamedDeclaration, Expression, FormalParameters, Function,
    ImportDeclaration, ImportDeclarationSpecifier, ImportOrExportKind, MethodDefinition,
    MethodDefinitionKind, MethodDefinitionType, ModuleExportName, PropertyDefinition, PropertyKey,
    Statement, TSAccessibility, TSEnumDeclaration, TSInterfaceDeclaration, TSMethodSignatureKind,
    TSSignature, TSType, TSTypeAliasDeclaration, TSTypeAnnotation, TSTypeName, VariableDeclaration,
    VariableDeclarationKind, VariableDeclarator,
};
use oxc_parser::Parser;
use oxc_span::SourceType;
use serde_json::Value;

use super::{ApiParam, ApiSymbol, ApiSymbolKind, ApiType, SymbolFace, Visibility};

/// 一条具名 re-export（`export { A, B as C } from './x'` 里的一个 specifier）。
#[derive(Debug, Clone)]
pub struct NamedExport {
    /// 目标文件里的名字（取什么）
    pub local: String,
    /// 本文件对外的名字（怎么叫；`A as B` 时为 `B`）
    pub exported: String,
    /// 原文字面量（交给 specifier 解析单点，本模块不解释它）
    pub specifier: String,
    /// `export type {…}` / `{ type A }`：只导出类型含义
    pub type_only: bool,
}

/// 一条通配 re-export（`export * from './x'`）。
#[derive(Debug, Clone)]
pub struct StarExport {
    /// 原文字面量（交给 specifier 解析单点，本模块不解释它）
    pub specifier: String,
    /// `export type * from './x'`：只导出类型含义
    pub type_only: bool,
}

/// 一条继承边（`class extends` / `interface extends`；`ns.Base` 的 `ns` 进 `namespace`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ancestor {
    /// 命名空间限定词（`extends ns.Base` 的 `ns`；裸名祖先为 `None`）
    pub namespace: Option<String>,
    /// 祖先类型名（路径末段）
    pub name: String,
}

/// 一个顶层 class / interface 声明的继承元数据（只供取数器解析祖先，不是 API 面）。
#[derive(Debug, Clone)]
pub struct TypeDecl {
    /// 声明名（class 绑定名 / interface 名；匿名 default class 用 `default`）
    pub name: String,
    /// 声明行（1 起始）
    pub line: u32,
    /// 是否为 interface（同名 interface 声明合并，class 不合并）
    pub is_interface: bool,
    /// class 自身是否声明了构造器（**任意可见性**：`private` / `protected` 也意味着语言
    /// 不再补隐式构造器；接口恒 `false`）
    pub declares_constructor: bool,
    /// 实现继承链（`extends`；`implements` 不入——它不提供实现）
    pub ancestors: Vec<Ancestor>,
    /// own 公共成员（函数形态；不含继承成员）
    pub members: Vec<ApiSymbol>,
    /// 该声明只经 `export type { … }` 具名导出对外（继承成员物化同批收窄面；
    /// own 符号已在取回时收窄）
    pub type_only: bool,
}

/// 一条顶层 import 绑定（本地名 → 来源；只供继承解析，不产 API 符号）。
#[derive(Debug, Clone)]
pub struct ImportBinding {
    /// 具名导入的目标名；`None` = default / namespace
    pub imported: Option<String>,
    /// `import * as ns` 的命名空间绑定
    pub namespace: bool,
    /// 原文字面量（交给 specifier 解析单点，本模块不解释）
    pub specifier: String,
}

/// 单文件的导出面（[`extract_surface`] 两遍语句遍历的产物）。
#[derive(Debug, Clone)]
pub struct ExportSurface {
    /// 声明面（`export <声明>`，以及无 `from` 具名导出按名字取回的声明）
    pub symbols: Vec<ApiSymbol>,
    /// 具名透传面（`export … from` 的名单 + import 绑定的本文件具名导出，语句序）
    pub named: Vec<NamedExport>,
    /// 通配透传面（`export * from` 的 specifier，语句序）
    pub star: Vec<StarExport>,
    /// 顶层 class / interface 声明元数据（含未导出；继承解析的取数面）
    pub declarations: Vec<TypeDecl>,
    /// 顶层 import 绑定（继承解析的取数面）
    pub imports: BTreeMap<String, ImportBinding>,
    /// `export default class|interface <名>` 的声明名（default import 的解析入口）
    pub default_declaration: Option<String>,
}

/// 单文件抽取（语法错 → 零符号；不猜测、不 panic）。
///
/// 只交 [`extract_surface`] 的声明面（含无 `from` 具名导出取回的声明；`export … from`、
/// `export *` 与 `export default` 均不产出符号）：闭包在 [`crate::api::extract`] 那一层。
pub fn extract_file(file: &str, source: &str) -> Vec<ApiSymbol> {
    extract_surface(file, source).symbols
}

/// 单文件的导出面抽取（元数据遍 + 导出分派遍，一次 AST 解析）：声明 / 具名 re-export /
/// 通配 re-export。
///
/// 元数据遍登记 `import` 绑定、class / interface 声明元数据与**全量顶层声明符号索引**
/// （无 `from` 具名导出的取数面）。分派遍按语句序产出声明面与两面包。语法错
/// （`panicked`）→ 全空（不 panic、不猜）。各产出面落在 [`ExportSurface`] 的字段上，由
/// 调用方决定消费哪一面：闭包消费全部面，[`extract_file`] 只消费 `symbols`。**本函数零
/// 读盘、零 specifier 解析**——目标文件定位与归属判定属闭包
/// （[`crate::api::extract::extract_element`]）。
pub fn extract_surface(file: &str, source: &str) -> ExportSurface {
    let mut surface = ExportSurface {
        symbols: Vec::new(),
        named: Vec::new(),
        star: Vec::new(),
        declarations: Vec::new(),
        imports: BTreeMap::new(),
        default_declaration: None,
    };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type_of(file)).parse();
    if parsed.panicked {
        return surface;
    }
    let mut index = DeclarationIndex::new();
    for statement in &parsed.program.body {
        collect_surface_meta(statement, source, file, &mut surface, &mut index);
    }
    for statement in &parsed.program.body {
        match exported_item(statement) {
            ExportedItem::Declaration(declaration) => {
                collect_declaration(declaration, source, file, &mut surface.symbols);
            }
            ExportedItem::Local(exports) => {
                for export in exports {
                    resolve_local_export(
                        export,
                        &index,
                        &surface.imports,
                        &mut surface.symbols,
                        &mut surface.named,
                        &mut surface.declarations,
                    );
                }
            }
            ExportedItem::Named(exports) => surface.named.extend(exports),
            ExportedItem::Star(specifier) => surface.star.push(specifier),
            ExportedItem::None => {}
        }
    }
    surface
}

/// 顶层语句的元数据遍（**只读**：import 绑定 + class / interface 声明元数据 + 全量顶层
/// 声明符号索引；不产出导出符号，导出形态仍只经 [`exported_item`] 分派）。
fn collect_surface_meta(
    statement: &Statement<'_>,
    source: &str,
    file: &str,
    surface: &mut ExportSurface,
    index: &mut DeclarationIndex,
) {
    if let Statement::ImportDeclaration(import) = statement {
        collect_import_bindings(import, &mut surface.imports);
    }
    if let Statement::FunctionDeclaration(function) = statement {
        index_function(function, false, source, file, index);
    }
    if let Statement::ClassDeclaration(class) = statement {
        if let Some(name) = class_name_opt(class) {
            push_declaration(surface, class_type_decl(class, name.clone(), source, file));
            index_class(class, false, source, file, index);
        }
    }
    if let Statement::TSInterfaceDeclaration(interface) = statement {
        let name = interface.id.name.to_string();
        push_declaration(surface, interface_type_decl(interface, name, source, file));
        index_interface(interface, false, source, file, index);
    }
    if let Statement::TSTypeAliasDeclaration(alias) = statement {
        index_type_alias(alias, false, source, file, index);
    }
    if let Statement::TSEnumDeclaration(item) = statement {
        index_enum(item, false, source, file, index);
    }
    if let Statement::VariableDeclaration(variable) = statement {
        collect_variable_meta(variable, source, file, surface);
        index_variable(variable, false, source, file, index);
    }
    if let Statement::ExportDeclaration(export) = statement {
        collect_declaration_meta(&export.declaration, source, file, surface, index);
    }
    if let Statement::ExportDefaultDeclaration(export) = statement {
        collect_default_meta(&export.declaration, source, file, surface);
        index_default(&export.declaration, source, file, index);
    }
}

/// 导出声明（`export <声明>`）的元数据遍（导出形态分派之外的一遍只读）。
fn collect_declaration_meta(
    declaration: &Declaration<'_>,
    source: &str,
    file: &str,
    surface: &mut ExportSurface,
    index: &mut DeclarationIndex,
) {
    match declaration {
        Declaration::FunctionDeclaration(function) => {
            index_function(function, true, source, file, index);
        }
        Declaration::ClassDeclaration(class) => {
            if let Some(name) = class_name_opt(class) {
                push_declaration(surface, class_type_decl(class, name.clone(), source, file));
                index_class(class, true, source, file, index);
            }
        }
        Declaration::TSInterfaceDeclaration(interface) => {
            let name = interface.id.name.to_string();
            push_declaration(surface, interface_type_decl(interface, name, source, file));
            index_interface(interface, true, source, file, index);
        }
        Declaration::VariableDeclaration(variable) => {
            collect_variable_meta(variable, source, file, surface);
            index_variable(variable, true, source, file, index);
        }
        Declaration::TSTypeAliasDeclaration(alias) => {
            index_type_alias(alias, true, source, file, index);
        }
        Declaration::TSEnumDeclaration(item) => {
            index_enum(item, true, source, file, index);
        }
        _ => {}
    }
}

/// 顶层声明符号索引里的一枚符号。
struct IndexedSymbol {
    symbol: ApiSymbol,
    /// 该符号来自自身带 `export` 的声明（`export { A }` 与声明面同名时不重复入集）
    exported_in_place: bool,
}

/// 顶层声明符号索引：绑定名 → 符号（含未导出声明；无 `from` 具名导出的取数面）。
type DeclarationIndex = BTreeMap<String, Vec<IndexedSymbol>>;

/// 索引入表（同名 interface 声明合并：条目累加）。
fn insert_index(
    index: &mut DeclarationIndex,
    name: String,
    symbols: Vec<ApiSymbol>,
    exported_in_place: bool,
) {
    index
        .entry(name)
        .or_default()
        .extend(symbols.into_iter().map(|symbol| IndexedSymbol {
            symbol,
            exported_in_place,
        }));
}

/// 顶层函数的索引（匿名 default 函数不猜名字，`declare` / 无 body 不产符号）。
fn index_function(
    function: &Function<'_>,
    exported_in_place: bool,
    source: &str,
    file: &str,
    index: &mut DeclarationIndex,
) {
    let Some(identifier) = &function.id else {
        return;
    };
    let mut symbols = Vec::new();
    push_function(function, source, file, &mut symbols);
    insert_index(
        index,
        identifier.name.to_string(),
        symbols,
        exported_in_place,
    );
}

/// 顶层 class（声明 / class 表达式 / 具名 default）的索引。
fn index_class(
    class: &Class<'_>,
    exported_in_place: bool,
    source: &str,
    file: &str,
    index: &mut DeclarationIndex,
) {
    let Some(name) = class_name_opt(class) else {
        return;
    };
    let mut symbols = Vec::new();
    push_class(class, name.clone(), source, file, &mut symbols);
    insert_index(index, name, symbols, exported_in_place);
}

/// 顶层 `const` 声明符的索引（逐绑定名；非 const 与不可判初始化式零符号）。
fn index_variable(
    variable: &VariableDeclaration<'_>,
    exported_in_place: bool,
    source: &str,
    file: &str,
    index: &mut DeclarationIndex,
) {
    if variable.kind != VariableDeclarationKind::Const {
        return;
    }
    for declarator in &variable.declarations {
        let Some(name) = binding_name(&declarator.id) else {
            continue;
        };
        let mut symbols = Vec::new();
        push_const_declarator(declarator, source, file, &mut symbols);
        insert_index(index, name, symbols, exported_in_place);
    }
}

/// 顶层类型别名的索引。
fn index_type_alias(
    alias: &TSTypeAliasDeclaration<'_>,
    exported_in_place: bool,
    source: &str,
    file: &str,
    index: &mut DeclarationIndex,
) {
    let name = alias.id.name.to_string();
    let mut symbols = Vec::new();
    push_type(
        name.clone(),
        ApiSymbolKind::Type,
        SymbolFace::Type,
        line_of(source, alias.span.start as usize),
        file,
        &mut symbols,
    );
    insert_index(index, name, symbols, exported_in_place);
}

/// 顶层 interface 的索引（类型符号 + 方法成员；声明合并由条目累加承担）。
fn index_interface(
    interface: &TSInterfaceDeclaration<'_>,
    exported_in_place: bool,
    source: &str,
    file: &str,
    index: &mut DeclarationIndex,
) {
    let name = interface.id.name.to_string();
    let mut symbols = Vec::new();
    push_type(
        name.clone(),
        ApiSymbolKind::Type,
        SymbolFace::Type,
        line_of(source, interface.span.start as usize),
        file,
        &mut symbols,
    );
    symbols.extend(interface_members(interface, &name, source, file));
    insert_index(index, name, symbols, exported_in_place);
}

/// 顶层 enum 的索引。
fn index_enum(
    item: &TSEnumDeclaration<'_>,
    exported_in_place: bool,
    source: &str,
    file: &str,
    index: &mut DeclarationIndex,
) {
    let name = item.id.name.to_string();
    let mut symbols = Vec::new();
    push_type(
        name.clone(),
        ApiSymbolKind::Enum,
        SymbolFace::Both,
        line_of(source, item.span.start as usize),
        file,
        &mut symbols,
    );
    insert_index(index, name, symbols, exported_in_place);
}

/// 具名 `export default class|function|interface` 也入索引：`export default` 本身不抽
/// （留白 ③），但后续 `export { Name }` 有稳定对外名，按名字取回。
fn index_default(
    declaration: &ExportDefaultDeclarationKind<'_>,
    source: &str,
    file: &str,
    index: &mut DeclarationIndex,
) {
    match declaration {
        ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
            index_function(function, false, source, file, index);
        }
        ExportDefaultDeclarationKind::ClassDeclaration(class) => {
            index_class(class, false, source, file, index);
        }
        ExportDefaultDeclarationKind::TSInterfaceDeclaration(interface) => {
            index_interface(interface, false, source, file, index);
        }
        _ => {}
    }
}

/// `const <名> = class …` 的声明元数据（与 [`extract_const`] 的 class 表达式分支同口径）。
fn collect_variable_meta(
    variable: &VariableDeclaration<'_>,
    source: &str,
    file: &str,
    surface: &mut ExportSurface,
) {
    if variable.kind != VariableDeclarationKind::Const {
        return;
    }
    for declarator in &variable.declarations {
        let Some(name) = binding_name(&declarator.id) else {
            continue;
        };
        let Some(Expression::ClassExpression(class)) = &declarator.init else {
            continue;
        };
        push_declaration(surface, class_type_decl(class, name, source, file));
    }
}

/// `export default class|interface` 的声明元数据（default import 解析用；不产 API 符号）。
fn collect_default_meta(
    declaration: &ExportDefaultDeclarationKind<'_>,
    source: &str,
    file: &str,
    surface: &mut ExportSurface,
) {
    match declaration {
        ExportDefaultDeclarationKind::ClassDeclaration(class) => {
            let name = class_name_opt(class).unwrap_or_else(|| "default".to_owned());
            push_declaration(surface, class_type_decl(class, name.clone(), source, file));
            surface.default_declaration = Some(name);
        }
        ExportDefaultDeclarationKind::TSInterfaceDeclaration(interface) => {
            let name = interface.id.name.to_string();
            push_declaration(
                surface,
                interface_type_decl(interface, name.clone(), source, file),
            );
            surface.default_declaration = Some(name);
        }
        _ => {}
    }
}

/// 声明元数据入表：同名 interface 声明合并（TS declaration merging），class 不合并。
fn push_declaration(surface: &mut ExportSurface, declaration: TypeDecl) {
    if let Some(existing) = surface
        .declarations
        .iter_mut()
        .find(|existing| existing.name == declaration.name)
    {
        if existing.is_interface && declaration.is_interface {
            existing.ancestors.extend(declaration.ancestors);
            existing.members.extend(declaration.members);
        }
        return;
    }
    surface.declarations.push(declaration);
}

/// class 声明的继承元数据（own 成员 + `extends`；`implements` 不入——它不提供实现）。
fn class_type_decl(class: &Class<'_>, name: String, source: &str, file: &str) -> TypeDecl {
    TypeDecl {
        line: class_line(class, source),
        ancestors: class_ancestors(class),
        members: class_members(class, &name, source, file),
        name,
        is_interface: false,
        type_only: false,
        declares_constructor: class.body.body.iter().any(|element| {
            matches!(
                element,
                ClassElement::MethodDefinition(method)
                    if method.kind == MethodDefinitionKind::Constructor
            )
        }),
    }
}

/// interface 声明的继承元数据（own 成员 + `extends` 链）。
fn interface_type_decl(
    interface: &TSInterfaceDeclaration<'_>,
    name: String,
    source: &str,
    file: &str,
) -> TypeDecl {
    TypeDecl {
        line: line_of(source, interface.span.start as usize),
        ancestors: interface
            .extends
            .iter()
            .filter_map(|heritage| ancestor_from_type_name(&heritage.type_name))
            .collect(),
        members: interface_members(interface, &name, source, file),
        name,
        is_interface: true,
        type_only: false,
        declares_constructor: false,
    }
}

/// class 的 `extends` 表达式（裸标识符 / `ns.Base`；mixin 调用一类复杂表达式不猜）。
fn class_ancestors(class: &Class<'_>) -> Vec<Ancestor> {
    class
        .heritage
        .as_ref()
        .and_then(|heritage| ancestor_from_expression(&heritage.expression))
        .into_iter()
        .collect()
}

/// 继承表达式 → 祖先（裸标识符或静态成员访问的末段；括号 / 非空断言透传）。
fn ancestor_from_expression(expression: &Expression<'_>) -> Option<Ancestor> {
    match expression {
        Expression::Identifier(identifier) => Some(Ancestor {
            namespace: None,
            name: identifier.name.to_string(),
        }),
        Expression::StaticMemberExpression(member) => Some(Ancestor {
            namespace: expression_name(&member.object),
            name: member.property.name.to_string(),
        }),
        Expression::ParenthesizedExpression(parenthesized) => {
            ancestor_from_expression(&parenthesized.expression)
        }
        Expression::TSNonNullExpression(non_null) => ancestor_from_expression(&non_null.expression),
        _ => None,
    }
}

/// 表达式 → 单段名字（命名空间限定词的来源）。
fn expression_name(expression: &Expression<'_>) -> Option<String> {
    match expression {
        Expression::Identifier(identifier) => Some(identifier.name.to_string()),
        Expression::StaticMemberExpression(member) => Some(member.property.name.to_string()),
        _ => None,
    }
}

/// `TSTypeName` → 祖先（限定名取右段作名字、左段作命名空间）。
fn ancestor_from_type_name(name: &TSTypeName<'_>) -> Option<Ancestor> {
    match name {
        TSTypeName::IdentifierReference(identifier) => Some(Ancestor {
            namespace: None,
            name: identifier.name.to_string(),
        }),
        TSTypeName::QualifiedName(qualified) => Some(Ancestor {
            namespace: Some(type_name(&qualified.left)),
            name: qualified.right.name.to_string(),
        }),
        TSTypeName::ThisExpression(_) => None,
    }
}

/// 顶层 import 绑定（具名 / 默认 / 命名空间；只供继承解析）。
fn collect_import_bindings(
    import: &ImportDeclaration<'_>,
    imports: &mut BTreeMap<String, ImportBinding>,
) {
    let specifier = import.source.value.to_string();
    let Some(specifiers) = &import.specifiers else {
        return;
    };
    for item in specifiers {
        match item {
            ImportDeclarationSpecifier::ImportSpecifier(item) => {
                let Some(imported) = module_export_name(&item.imported) else {
                    continue;
                };
                imports.insert(
                    item.local.name.to_string(),
                    ImportBinding {
                        imported: Some(imported),
                        namespace: false,
                        specifier: specifier.clone(),
                    },
                );
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(item) => {
                imports.insert(
                    item.local.name.to_string(),
                    ImportBinding {
                        imported: None,
                        namespace: false,
                        specifier: specifier.clone(),
                    },
                );
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(item) => {
                imports.insert(
                    item.local.name.to_string(),
                    ImportBinding {
                        imported: None,
                        namespace: true,
                        specifier: specifier.clone(),
                    },
                );
            }
        }
    }
}

/// 导出形态分派的结果（**导出形态单一分派点的结果类型**）。
///
/// 五变体封闭：四臂对应本文件认的四种导出形态（`Declaration` / `Named` / `Star` /
/// `Local`），`None` 是显式留白（`export * as ns`、`export default` 与其余语句全落在
/// 这里）——新形态 MUST NOT 在别处另开第二处 `match`，只能在此处显式登记。
enum ExportedItem<'a, 'b> {
    /// `export function` / `class` / `const` / `type` / `interface` / `enum`
    Declaration(&'b Declaration<'a>),
    /// `export { A, B as C }`（无 `from`：按名字取回本文件声明或 import 绑定）
    Local(Vec<LocalExport>),
    /// `export { A, B as C } from './x'`
    Named(Vec<NamedExport>),
    /// `export * from './y'`
    Star(StarExport),
    /// 其余（含两类留白形态）
    None,
}

/// 顶层语句 → 导出形态（**导出形态的唯一分派点**：本文件的 `match` 表达式只此一处）。
fn exported_item<'a, 'b>(statement: &'b Statement<'a>) -> ExportedItem<'a, 'b> {
    match statement {
        Statement::ExportDeclaration(export) => ExportedItem::Declaration(&export.declaration),
        Statement::ExportNamedDeclaration(export) => ExportedItem::Local(local_exports(export)),
        Statement::ExportFromDeclaration(export) => ExportedItem::Named(named_exports(export)),
        Statement::ExportAllDeclaration(export) => match &export.exported {
            // `export * as ns from './x'`：产出命名空间对象而非符号，不猜
            Some(_) => ExportedItem::None,
            None => ExportedItem::Star(StarExport {
                specifier: export.source.value.to_string(),
                type_only: export.export_kind == ImportOrExportKind::Type,
            }),
        },
        _ => ExportedItem::None,
    }
}

/// 一条无 `from` 的具名导出（`export { A, B as C }` 里的一个 specifier）。
#[derive(Debug, Clone)]
struct LocalExport {
    /// 本文件里的绑定名（顶层声明名或 import 本地名）
    local: String,
    /// 对外名（`A as B` 时为 `B`）
    exported: String,
    /// `export type {…}` / `{ type A }`：只导出类型含义
    type_only: bool,
}

/// `export { A, B as C }`（无 `from`）→ 本文件具名导出名单。
///
/// 字符串字面量名字跳过（它不是合法契约标识符）；对外名 `default` 跳过（与
/// `export default` 同一留白口径：对外名字不是稳定标识符）。
fn local_exports(export: &ExportNamedDeclaration<'_>) -> Vec<LocalExport> {
    let statement_type_only = export.export_kind == ImportOrExportKind::Type;
    export
        .specifiers
        .iter()
        .filter_map(|item| {
            let exported = module_export_name(&item.exported)?;
            if exported == "default" {
                return None;
            }
            Some(LocalExport {
                local: module_export_name(&item.local)?,
                exported,
                type_only: statement_type_only || item.export_kind == ImportOrExportKind::Type,
            })
        })
        .collect()
}

/// 无 `from` 具名导出的取回：本文件声明索引 → import 绑定（转指向来源的具名透传）→
/// 静默跳过。
///
/// 本文件声明按 `local` 取回符号并改名（class / interface 成员 `owner` 同步改名）；
/// type-only 收窄面。别名指向 class / interface 时同批登记一份改名声明元数据，供闭包
/// 的继承物化按对外名展开（`export { Base as B }` 的继承成员 owner = `B`）。
fn resolve_local_export(
    export: LocalExport,
    index: &DeclarationIndex,
    imports: &BTreeMap<String, ImportBinding>,
    symbols: &mut Vec<ApiSymbol>,
    named: &mut Vec<NamedExport>,
    declarations: &mut Vec<TypeDecl>,
) {
    if let Some(entries) = index.get(&export.local) {
        for entry in entries {
            if entry.exported_in_place && export.local == export.exported {
                continue;
            }
            let mut symbol = entry.symbol.clone();
            if symbol.name == export.local {
                symbol.name = export.exported.clone();
            }
            if symbol.owner.as_deref() == Some(export.local.as_str()) {
                symbol.owner = Some(export.exported.clone());
            }
            if export.type_only {
                symbol.face = symbol.face.type_only();
                symbol.type_only = true;
            }
            symbols.push(symbol);
        }
        if export.local != export.exported {
            let renamed = declarations
                .iter()
                .find(|declaration| declaration.name == export.local)
                .cloned()
                .map(|mut declaration| {
                    declaration.name = export.exported.clone();
                    declaration.type_only = export.type_only;
                    declaration
                });
            if let Some(renamed) = renamed {
                declarations.push(renamed);
            }
        } else if export.type_only {
            if let Some(declaration) = declarations
                .iter_mut()
                .find(|declaration| declaration.name == export.local)
            {
                declaration.type_only = true;
            }
        }
        return;
    }
    let Some(binding) = imports.get(&export.local) else {
        return;
    };
    // default / namespace 绑定没有稳定导出名（与 `export default` / `export * as ns`
    // 同一留白口径）
    if binding.namespace {
        return;
    }
    let Some(imported) = &binding.imported else {
        return;
    };
    named.push(NamedExport {
        local: imported.clone(),
        exported: export.exported,
        specifier: binding.specifier.clone(),
        type_only: export.type_only,
    });
}

/// `export { A, B as C } from './x'` → 具名名单（字符串字面量名字的条目跳过：它不是
/// 合法契约标识符）。type-only 由语句级 `export type` 或 specifier 级 `type` 任一处
/// 给出（AST `export_kind`，不做文本匹配）。
fn named_exports(export: &ExportFromDeclaration<'_>) -> Vec<NamedExport> {
    let specifier = export.source.value.to_string();
    let statement_type_only = export.export_kind == ImportOrExportKind::Type;
    export
        .specifiers
        .iter()
        .filter_map(|item| {
            Some(NamedExport {
                local: module_export_name(&item.local)?,
                exported: module_export_name(&item.exported)?,
                specifier: specifier.clone(),
                type_only: statement_type_only || item.export_kind == ImportOrExportKind::Type,
            })
        })
        .collect()
}

/// `ModuleExportName` → 名字（标识符两形态取名字；字符串字面量形态 → `None`）。
fn module_export_name(name: &ModuleExportName<'_>) -> Option<String> {
    match name {
        ModuleExportName::IdentifierName(identifier) => Some(identifier.name.to_string()),
        ModuleExportName::IdentifierReference(identifier) => Some(identifier.name.to_string()),
        ModuleExportName::StringLiteral(_) => None,
    }
}

/// 把 knip 报的未使用导出降级为 [`Visibility::Unused`]（`None` 即不降级——不造第二套
/// 死代码扫描）。
pub fn apply_knip_report(symbols: &mut [ApiSymbol], report: Option<&Value>) {
    let Some(report) = report else {
        return;
    };
    let unused = collect_unused(report);
    if unused.is_empty() {
        return;
    }
    for symbol in symbols.iter_mut() {
        if unused.iter().any(|name| name == &symbol.name) {
            symbol.visibility = Visibility::Unused;
        }
    }
}

/// knip JSON → 未使用导出名清单（`files.<path>.exports[].name` 形态；字段名兼容性留给
/// 首个 TS knip 接线落地的变更确认）。
fn collect_unused(report: &Value) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let Some(files) = report.get("files").and_then(Value::as_object) else {
        return names;
    };
    for file in files.values() {
        let Some(exports) = file.get("exports").and_then(Value::as_array) else {
            continue;
        };
        for entry in exports {
            let name = entry
                .get("name")
                .and_then(Value::as_str)
                .or_else(|| entry.as_str());
            if let Some(name) = name {
                if !names.iter().any(|existing| existing == name) {
                    names.push(name.to_owned());
                }
            }
        }
    }
    names
}

/// `export <声明>` 的内部形态分派（声明面内部：`exported_item` 已认过这是「导出的声明」）。
fn collect_declaration(
    declaration: &Declaration<'_>,
    source: &str,
    file: &str,
    out: &mut Vec<ApiSymbol>,
) {
    match declaration {
        Declaration::FunctionDeclaration(function) => push_function(function, source, file, out),
        Declaration::ClassDeclaration(class) => {
            push_class(class, class_name(class), source, file, out)
        }
        Declaration::VariableDeclaration(variable) => extract_const(variable, source, file, out),
        Declaration::TSTypeAliasDeclaration(alias) => push_type(
            alias.id.name.to_string(),
            ApiSymbolKind::Type,
            SymbolFace::Type,
            line_of(source, alias.span.start as usize),
            file,
            out,
        ),
        Declaration::TSInterfaceDeclaration(interface) => {
            let name = interface.id.name.to_string();
            push_type(
                name.clone(),
                ApiSymbolKind::Type,
                SymbolFace::Type,
                line_of(source, interface.span.start as usize),
                file,
                out,
            );
            out.extend(interface_members(interface, &name, source, file));
        }
        Declaration::TSEnumDeclaration(item) => push_type(
            item.id.name.to_string(),
            ApiSymbolKind::Enum,
            SymbolFace::Both,
            line_of(source, item.span.start as usize),
            file,
            out,
        ),
        _ => {}
    }
}

/// `export const` 按初始化表达式的 **AST 形态**分类：箭头 / 函数表达式 → 操作（`Function`），
/// class 表达式 → 类型 + 公共成员（`Both` + `owner`），其余调用形态 → 值（`Type` 形态供
/// 取值名单，`face = Value` 不冒充类型）；对象字面量与 `new Proxy(...)` 是值、不是
/// API 面（排除）。名字恒取绑定名（`export const f = function inner() {}` 的 `inner` 不外露）。
fn extract_const(
    declaration: &VariableDeclaration<'_>,
    source: &str,
    file: &str,
    out: &mut Vec<ApiSymbol>,
) {
    if declaration.kind != VariableDeclarationKind::Const {
        return;
    }
    for declarator in &declaration.declarations {
        push_const_declarator(declarator, source, file, out);
    }
}

/// 单个 `const` 声明符按初始化表达式的 **AST 形态**分类（声明面与局部导出索引共用）。
fn push_const_declarator(
    declarator: &VariableDeclarator<'_>,
    source: &str,
    file: &str,
    out: &mut Vec<ApiSymbol>,
) {
    let Some(name) = binding_name(&declarator.id) else {
        return;
    };
    let Some(init) = &declarator.init else {
        return;
    };
    let line = line_of(source, declarator.span.start as usize);
    match init {
        Expression::ArrowFunctionExpression(arrow) => push_signature(
            name,
            &arrow.params,
            arrow.return_type.as_deref(),
            arrow.r#async,
            line,
            None,
            file,
            out,
        ),
        Expression::FunctionExpression(function) => {
            if function.declare || function.body.is_none() {
                return;
            }
            push_signature(
                name,
                &function.params,
                function.return_type.as_deref(),
                function.r#async,
                line,
                None,
                file,
                out,
            );
        }
        Expression::ClassExpression(class) => push_class(class, name, source, file, out),
        Expression::CallExpression(_) => push_type(
            name,
            ApiSymbolKind::Type,
            SymbolFace::Value,
            line,
            file,
            out,
        ),
        // 对象字面量 / 构造调用：不是 API 面符号（排除）
        Expression::ObjectExpression(_) | Expression::NewExpression(_) => {}
        _ => {}
    }
}

/// `export function` → 函数符号（**值面**；无 body 的 ambient / overload 签名不算实现）。
fn push_function(function: &Function<'_>, source: &str, file: &str, out: &mut Vec<ApiSymbol>) {
    let Some(identifier) = &function.id else {
        return;
    };
    if function.declare || function.body.is_none() {
        return;
    }
    push_signature(
        identifier.name.to_string(),
        &function.params,
        function.return_type.as_deref(),
        function.r#async,
        line_of(source, function.span.start as usize),
        None,
        file,
        out,
    );
}

/// 一条函数签名入表（`export function` / 箭头 / 函数表达式 / class 成员共用）。
///
/// class 成员经 `owner` 表达归属；自由函数为 `None`。签名不在此过滤——判据只判存在性，
/// 签名由生成的类型别名 / interface 交给 `tsc`。
// 参数面 = 名字 / 形参 / 返回注解 / 异步位 / 行号 / owner / 文件 / 累加面：每一维都是
// 独立事实，包成结构体只会把同一批字段再拆一次（与 `rust::push_type` 同一条纪律）。
#[allow(clippy::too_many_arguments)]
fn push_signature(
    name: String,
    params: &FormalParameters<'_>,
    return_type: Option<&TSTypeAnnotation<'_>>,
    is_async: bool,
    line: u32,
    owner: Option<&str>,
    file: &str,
    out: &mut Vec<ApiSymbol>,
) {
    let params = params
        .items
        .iter()
        .map(|item| ApiParam {
            name: binding_name(&item.pattern).unwrap_or_else(|| "arg".to_owned()),
            ty: item
                .type_annotation
                .as_deref()
                .map(convert_annotation)
                .unwrap_or_else(|| ApiType::Unknown(String::new())),
            optional: item.optional || item.initializer.is_some(),
        })
        .collect();
    out.push(ApiSymbol {
        name,
        owner: owner.map(str::to_owned),
        kind: ApiSymbolKind::Function,
        face: SymbolFace::Value,
        type_only: false,
        params,
        returns: return_type
            .map(convert_annotation)
            .unwrap_or_else(|| ApiType::Unknown(String::new())),
        throw: None,
        is_async,
        line,
        file: file.to_owned(),
        visibility: Visibility::External,
    });
}

/// class（声明与 class 表达式共用）→ 类型符号 + 公共成员（方法 / 静态 / 构造器）。
///
/// 构造器名恒 `new`（契约侧 `<C>Constructor` 的 `new`）；成员名取 `PropertyKey` 的
/// 静态标识符形态；`private` / `protected` / `#name` / getter / setter / computed /
/// `declare` 字段不进公共面。**抽象类的声明成员照常入集**：`abstract` 方法、可选方法
/// （`foo?(): T`）、函数类型属性（`abstract foo: () => T` / 可选 `foo?: () => T`）是公共
/// 类型面，子类实现与否不改变本类型的对外承诺；非 `abstract` 的非可选无 body 方法签名
/// （重载 / ambient）仍不算实现。AST 判定，不做文本匹配。
fn push_class(class: &Class<'_>, name: String, source: &str, file: &str, out: &mut Vec<ApiSymbol>) {
    push_type(
        name.clone(),
        ApiSymbolKind::Type,
        SymbolFace::Both,
        class_line(class, source),
        file,
        out,
    );
    out.extend(class_members(class, &name, source, file));
}

/// class 的公共成员函数（own；继承展开在闭包层以派生 owner 克隆，见
/// [`crate::api::extract`]）。
fn class_members(class: &Class<'_>, name: &str, source: &str, file: &str) -> Vec<ApiSymbol> {
    let mut members = Vec::new();
    for element in &class.body.body {
        match element {
            ClassElement::MethodDefinition(method) => {
                push_method(method, name, source, file, &mut members)
            }
            ClassElement::PropertyDefinition(property) => {
                push_function_field(property, name, source, file, &mut members)
            }
            _ => {}
        }
    }
    members
}

/// 隐式默认构造器 → 代码侧的 `new` 成员（class 未声明构造器时语言自动提供）。
///
/// 仅由闭包在「class 自身未声明构造器（任意可见性）且可解析继承链没有公共构造器
/// （`new`）」时补齐：派生类的默认构造把参数转发给 `super`，链上已有公共构造器时由继承
/// 物化承担，MUST NOT 再补一条。参数面按无参落——判据只判存在性，签名由生成的
/// `<C>Constructor` interface 交给 `tsc`；解析不到的祖先（外部包 / mixin）跳过，
/// 「存在一个构造器」是语言保证，参数面不猜。
pub(crate) fn implicit_constructor(declaration: &TypeDecl, file: &str) -> ApiSymbol {
    ApiSymbol {
        name: "new".to_owned(),
        owner: Some(declaration.name.clone()),
        kind: ApiSymbolKind::Function,
        face: SymbolFace::Value,
        type_only: false,
        params: Vec::new(),
        returns: ApiType::Unknown(String::new()),
        throw: None,
        is_async: false,
        line: declaration.line,
        file: file.to_owned(),
        visibility: Visibility::External,
    }
}

/// interface 的公共成员函数：方法签名 + 内联函数类型的属性签名。
///
/// interface 方法天然无 body（与 class 的 `abstract` / 可选方法同一「声明即成员」口径）；
/// getter / setter / computed / 数据属性不进成员面（与 class 的口径一致）。
fn interface_members(
    interface: &TSInterfaceDeclaration<'_>,
    name: &str,
    source: &str,
    file: &str,
) -> Vec<ApiSymbol> {
    let mut members = Vec::new();
    for signature in &interface.body.body {
        match signature {
            TSSignature::TSMethodSignature(method) => {
                if method.computed || method.kind != TSMethodSignatureKind::Method {
                    continue;
                }
                let Some(member) = member_name(&method.key) else {
                    continue;
                };
                push_signature(
                    member,
                    &method.params,
                    method.return_type.as_deref(),
                    false,
                    line_of(source, method.span.start as usize),
                    Some(name),
                    file,
                    &mut members,
                );
            }
            TSSignature::TSPropertySignature(property) => {
                if property.computed {
                    continue;
                }
                let Some(member) = member_name(&property.key) else {
                    continue;
                };
                let Some(annotation) = &property.type_annotation else {
                    continue;
                };
                let TSType::TSFunctionType(function) = &annotation.type_annotation else {
                    continue;
                };
                push_signature(
                    member,
                    &function.params,
                    Some(&function.return_type),
                    false,
                    line_of(source, property.span.start as usize),
                    Some(name),
                    file,
                    &mut members,
                );
            }
            _ => {}
        }
    }
    members
}

/// class 实例 / 静态方法（含构造器）→ 成员函数符号。
///
/// 无 body 的签名只在两类**声明成员**上算公共面：`abstract` 方法与可选方法（`foo?(): T`
/// ——它们声明的是类型面，实现归子类 / 使用者）；普通重载签名与 ambient 方法仍不算实现。
fn push_method(
    method: &MethodDefinition<'_>,
    owner: &str,
    source: &str,
    file: &str,
    out: &mut Vec<ApiSymbol>,
) {
    if method.computed || !is_public_member(method.accessibility) {
        return;
    }
    let name = match method.kind {
        MethodDefinitionKind::Constructor => "new".to_owned(),
        MethodDefinitionKind::Method => match member_name(&method.key) {
            Some(name) => name,
            None => return,
        },
        // getter / setter 是属性访问器，不是协议的操作成员
        MethodDefinitionKind::Get | MethodDefinitionKind::Set => return,
    };
    let declared = method.r#type == MethodDefinitionType::TSAbstractMethodDefinition
        || (method.optional && method.kind == MethodDefinitionKind::Method);
    if method.value.body.is_none() && !declared {
        return;
    }
    push_signature(
        name,
        &method.value.params,
        method.value.return_type.as_deref(),
        method.value.r#async,
        line_of(source, method.span.start as usize),
        Some(owner),
        file,
        out,
    );
}

/// class 字段的函数成员：函数字面量初始化式（`handler = () => {}`）或函数类型的
/// **声明**（`abstract handler: () => T` / 可选 `handler?: () => T`）→ 成员函数符号；
/// 其余字段是数据面、不产生函数符号（状态归 class 成员，判据不判数据字段）。
///
/// 有函数字面量初始化式时优先取它的参数面（更精确）；只有类型注解时按 `TSFunctionType`
/// 取签名。`declare` 字段是 ambient 声明，不进公共面。
fn push_function_field(
    property: &PropertyDefinition<'_>,
    owner: &str,
    source: &str,
    file: &str,
    out: &mut Vec<ApiSymbol>,
) {
    if property.computed || property.declare || !is_public_member(property.accessibility) {
        return;
    }
    let Some(name) = member_name(&property.key) else {
        return;
    };
    let line = line_of(source, property.span.start as usize);
    if let Some(init) = &property.value {
        match init {
            Expression::ArrowFunctionExpression(arrow) => {
                push_signature(
                    name,
                    &arrow.params,
                    arrow.return_type.as_deref(),
                    arrow.r#async,
                    line,
                    Some(owner),
                    file,
                    out,
                );
                return;
            }
            Expression::FunctionExpression(function) => {
                if function.declare || function.body.is_none() {
                    return;
                }
                push_signature(
                    name,
                    &function.params,
                    function.return_type.as_deref(),
                    function.r#async,
                    line,
                    Some(owner),
                    file,
                    out,
                );
                return;
            }
            _ => {}
        }
    }
    let Some(annotation) = &property.type_annotation else {
        return;
    };
    let TSType::TSFunctionType(function) = &annotation.type_annotation else {
        return;
    };
    push_signature(
        name,
        &function.params,
        Some(&function.return_type),
        false,
        line,
        Some(owner),
        file,
        out,
    );
}

/// 成员键 → 名字（只认静态标识符态；`#private` / computed / 字符串键不猜）。
fn member_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        _ => None,
    }
}

/// 公共成员判据：缺省（无修饰符）与 `public` 是公共面；`private` / `protected` 不是。
fn is_public_member(accessibility: Option<TSAccessibility>) -> bool {
    !matches!(
        accessibility,
        Some(TSAccessibility::Private | TSAccessibility::Protected)
    )
}

/// 类型类符号入表（零参数零返回，供判据区分类型与操作）。
fn push_type(
    name: String,
    kind: ApiSymbolKind,
    face: SymbolFace,
    line: u32,
    file: &str,
    out: &mut Vec<ApiSymbol>,
) {
    out.push(ApiSymbol {
        name,
        owner: None,
        kind,
        face,
        type_only: false,
        params: Vec::new(),
        returns: ApiType::Unknown(String::new()),
        throw: None,
        is_async: false,
        line,
        file: file.to_owned(),
        visibility: Visibility::External,
    });
}

/// 类名（匿名类退化为空串——仍如实入表，不猜名字）。
fn class_name(class: &Class<'_>) -> String {
    class_name_opt(class).unwrap_or_default()
}

/// 类名（匿名类 → `None`；继承元数据不猜名字）。
fn class_name_opt(class: &Class<'_>) -> Option<String> {
    class
        .id
        .as_ref()
        .map(|identifier| identifier.name.to_string())
}

/// 类声明行号。
fn class_line(class: &Class<'_>, source: &str) -> u32 {
    line_of(source, class.span.start as usize)
}

/// 绑定模式的标识符名（解构 / 复杂模式 → `None`，调用方给占位名）。
fn binding_name(pattern: &BindingPattern<'_>) -> Option<String> {
    match pattern {
        BindingPattern::BindingIdentifier(identifier) => Some(identifier.name.to_string()),
        _ => None,
    }
}

/// TS 类型注解 → 逻辑类型。
fn convert_annotation(annotation: &TSTypeAnnotation<'_>) -> ApiType {
    convert_type(&annotation.type_annotation)
}

/// TS 类型 → 逻辑类型（无法归类即 `Unknown`）。
fn convert_type(ty: &TSType<'_>) -> ApiType {
    match ty {
        TSType::TSStringKeyword(_) => ApiType::Str,
        TSType::TSNumberKeyword(_) => ApiType::Float,
        TSType::TSBooleanKeyword(_) => ApiType::Bool,
        TSType::TSArrayType(array) => ApiType::List(Box::new(convert_type(&array.element_type))),
        TSType::TSTypeReference(reference) => {
            let name = type_name(&reference.type_name);
            match name.as_str() {
                "Array" | "ReadonlyArray" => {
                    ApiType::List(Box::new(generic_argument(reference, 0)))
                }
                "Record" => ApiType::Map(Box::new(generic_argument(reference, 1))),
                "Promise" => generic_argument(reference, 0),
                _ => ApiType::Named(name),
            }
        }
        TSType::TSUnionType(union) => {
            let has_null = union.types.iter().any(|member| {
                matches!(
                    member,
                    TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_)
                )
            });
            let inner = union
                .types
                .iter()
                .find(|member| {
                    !matches!(
                        member,
                        TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_)
                    )
                })
                .map(convert_type)
                .unwrap_or_else(|| ApiType::Unknown(String::new()));
            if has_null {
                ApiType::Optional(Box::new(inner))
            } else {
                inner
            }
        }
        _ => ApiType::Unknown(String::new()),
    }
}

/// `TSTypeName` → 类型名（限定名取末段）。
fn type_name(name: &TSTypeName<'_>) -> String {
    match name {
        TSTypeName::IdentifierReference(identifier) => identifier.name.to_string(),
        TSTypeName::QualifiedName(qualified) => qualified.right.name.to_string(),
        TSTypeName::ThisExpression(_) => "this".to_owned(),
    }
}

/// 泛型实参里第 `index` 个类型（不可判 → `Unknown`）。
fn generic_argument(reference: &oxc_ast::ast::TSTypeReference<'_>, index: usize) -> ApiType {
    reference
        .type_arguments
        .as_ref()
        .and_then(|arguments| arguments.params.get(index))
        .map(convert_type)
        .unwrap_or_else(|| ApiType::Unknown(String::new()))
}

/// 源文件扩展名 → `SourceType`（`.tsx` / `.jsx` 开 JSX）。
fn source_type_of(file: &str) -> SourceType {
    let extension = file.rsplit_once('.').map(|(_, tail)| tail).unwrap_or("ts");
    match extension {
        "tsx" => SourceType::tsx(),
        "jsx" => SourceType::jsx(),
        "js" | "mjs" => SourceType::mjs(),
        _ => SourceType::ts(),
    }
}

/// 字节偏移 → 行号（1 起始；`char` 边界安全回退）。
fn line_of(source: &str, byte: usize) -> u32 {
    let mut end = byte.min(source.len());
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    1 + source[..end].matches('\n').count() as u32
}

/// TS 协议声明集读取（**只读 `.i.ts` 协议文件**）：反向只认 `export declare`——
/// `export declare function/const` = op、`export declare class` = class、
/// `export interface` / `export type` = type、`export type { X } from './y.i'` = reexport；
/// `import type … from './x.i'` = 依赖事实；`satisfies typeof apiGen.x` = S2 见证、
/// `export const X: typeof apiGen.X = class { … }` = S3 构造面认领。
///
/// 有体实现函数 MUST NOT 进协议声明集（它属实现导出集）。语法错 ⇒ `ApiError::Syntax`。
pub fn extract_protocol(
    file: &str,
    source: &str,
) -> Result<super::ProtocolSet, crate::api::ApiError> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type_of(file)).parse();
    if let Some(error) = parsed.diagnostics.first() {
        let offset = error
            .labels
            .first()
            .map(|label| label.offset() as usize)
            .unwrap_or(0);
        return Err(crate::api::ApiError::Syntax(format!(
            "{file}:{}: 协议文件语法错：{}",
            line_of(source, offset),
            error.message
        )));
    }
    let mut set = super::ProtocolSet::default();
    for statement in &parsed.program.body {
        match statement {
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) if function.declare => {
                    set.symbols.push(super::ApiSymbol {
                        name: function
                            .id
                            .as_ref()
                            .map(|id| id.name.to_string())
                            .unwrap_or_default(),
                        owner: None,
                        kind: super::ApiSymbolKind::Function,
                        face: super::SymbolFace::Value,
                        type_only: false,
                        params: protocol_params(function),
                        returns: protocol_return(function),
                        throw: None,
                        is_async: protocol_is_async(function),
                        line: line_of(source, function.span.start as usize),
                        file: file.to_owned(),
                        visibility: super::Visibility::External,
                    });
                }
                Declaration::ClassDeclaration(class) if class.declare => {
                    if let Some(name) = class_name_opt(class) {
                        set.symbols.push(super::ApiSymbol {
                            name,
                            owner: None,
                            kind: super::ApiSymbolKind::Type,
                            face: super::SymbolFace::Both,
                            type_only: false,
                            params: Vec::new(),
                            returns: super::ApiType::Unknown(String::new()),
                            throw: None,
                            is_async: false,
                            line: class_line(class, source),
                            file: file.to_owned(),
                            visibility: super::Visibility::External,
                        });
                    }
                }
                Declaration::VariableDeclaration(variable) if variable.declare => {
                    for declarator in &variable.declarations {
                        let name = binding_name(&declarator.id).unwrap_or_default();
                        if name.is_empty() {
                            continue;
                        }
                        set.symbols.push(super::ApiSymbol {
                            name,
                            owner: None,
                            kind: super::ApiSymbolKind::Function,
                            face: super::SymbolFace::Value,
                            type_only: false,
                            params: Vec::new(),
                            returns: super::ApiType::Unknown(String::new()),
                            throw: None,
                            is_async: false,
                            line: line_of(source, declarator.span.start as usize),
                            file: file.to_owned(),
                            visibility: super::Visibility::External,
                        });
                    }
                }
                Declaration::VariableDeclaration(_) => {
                    // S3 构造面认领：`export const X: typeof apiGen.X = class { … }`
                    // （`export declare` 已走上面的声明分支；此处是值侧的类认领）
                    if let Some(text) =
                        source.get(export.span.start as usize..export.span.end as usize)
                    {
                        if text.contains("typeof")
                            && text.contains("apiGen")
                            && text.contains("class")
                        {
                            set.constructor_claimed = true;
                        }
                    }
                }
                Declaration::TSInterfaceDeclaration(interface) => {
                    set.symbols.push(protocol_type_symbol(
                        file,
                        interface.id.name.to_string(),
                        line_of(source, interface.span.start as usize),
                    ));
                }
                Declaration::TSTypeAliasDeclaration(alias) => {
                    set.symbols.push(protocol_type_symbol(
                        file,
                        alias.id.name.to_string(),
                        line_of(source, alias.span.start as usize),
                    ));
                }
                Declaration::TSEnumDeclaration(item) => {
                    set.symbols.push(protocol_type_symbol(
                        file,
                        item.id.name.to_string(),
                        line_of(source, item.span.start as usize),
                    ));
                }
                _ => {}
            },
            Statement::ExportFromDeclaration(export) => {
                let specifier = export.source.value.to_string();
                let protocol = is_protocol_specifier(&specifier);
                let line = line_of(source, export.span.start as usize);
                let mut names: Vec<String> = Vec::new();
                for item in &export.specifiers {
                    let Some(local) = module_export_name(&item.local) else {
                        continue;
                    };
                    names.push(local.clone());
                    let exported = module_export_name(&item.exported);
                    set.reexports.push(super::ProtocolReexport {
                        name: local.clone(),
                        alias: exported.filter(|alias| alias != &local),
                        target: specifier.clone(),
                        line,
                    });
                }
                set.imports.push(super::ProtocolImport {
                    path: specifier.clone(),
                    names,
                    protocol,
                    line,
                });
            }
            Statement::ImportDeclaration(import) => {
                let specifier = import.source.value.to_string();
                let mut names: Vec<String> = Vec::new();
                if let Some(specifiers) = &import.specifiers {
                    for entry in specifiers {
                        match entry {
                            ImportDeclarationSpecifier::ImportSpecifier(named) => {
                                names.push(named.imported.name().to_string());
                            }
                            ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                                names.push(default.local.name.to_string());
                            }
                            ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                                names.push(format!("* as {}", namespace.local.name));
                            }
                        }
                    }
                }
                set.imports.push(super::ProtocolImport {
                    path: specifier.clone(),
                    names,
                    protocol: is_protocol_specifier(&specifier),
                    line: line_of(source, import.span.start as usize),
                });
            }
            Statement::ExpressionStatement(statement) => {
                // 见证：`<名> satisfies typeof apiGen.<名>`（表达式语句，编译零输出）
                if let Some(text) =
                    source.get(statement.span.start as usize..statement.span.end as usize)
                {
                    if text.contains("satisfies") && text.contains("typeof") {
                        set.witnessed = true;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(set)
}

/// 协议声明项（`interface` / `type` / `enum`）的符号形。
fn protocol_type_symbol(file: &str, name: String, line: u32) -> super::ApiSymbol {
    super::ApiSymbol {
        name,
        owner: None,
        kind: super::ApiSymbolKind::Type,
        face: super::SymbolFace::Type,
        type_only: false,
        params: Vec::new(),
        returns: super::ApiType::Unknown(String::new()),
        throw: None,
        is_async: false,
        line,
        file: file.to_owned(),
        visibility: super::Visibility::External,
    }
}

/// 函数形参（`export declare function` 的参数面）。
fn protocol_params(function: &Function<'_>) -> Vec<super::ApiParam> {
    function
        .params
        .items
        .iter()
        .filter_map(|item| match &item.pattern {
            BindingPattern::BindingIdentifier(identifier) => Some(super::ApiParam {
                name: identifier.name.to_string(),
                ty: item
                    .type_annotation
                    .as_ref()
                    .map(|annotation| convert_annotation(annotation))
                    .unwrap_or(super::ApiType::Unknown(String::new())),
                optional: item.optional,
            }),
            _ => None,
        })
        .collect()
}

/// 函数返回类型（`Promise<T>` 由 [`convert_annotation`] 取内层 `T`；async 判据在
/// [`protocol_is_async`]）。
fn protocol_return(function: &Function<'_>) -> super::ApiType {
    function
        .return_type
        .as_ref()
        .map(|annotation| convert_annotation(annotation))
        .unwrap_or_else(|| super::ApiType::Unknown("()".to_owned()))
}

/// 协议的 async 判据：协议约定 async 写 `Promise<T>` 返回类型（`declare async` 语法非法、
/// TS1040）；本函数认任意类型引用——`Promise<T>` 与具名类型引用同形，不比对 `Promise`
/// 字面（角括号内的 `T` 由 [`protocol_return`] 取内层）。
fn protocol_is_async(function: &Function<'_>) -> bool {
    function
        .return_type
        .as_ref()
        .is_some_and(|annotation| matches!(annotation.type_annotation, TSType::TSTypeReference(_)))
}

/// 协议 specifier 是否指向**别的元素的协议文件**（`./x.i` / `./x.i.ts`）。
fn is_protocol_specifier(specifier: &str) -> bool {
    if !specifier.starts_with('.') {
        return false;
    }
    let trimmed = specifier.trim_end_matches(".ts").trim_end_matches(".js");
    trimmed.ends_with(".i")
}
