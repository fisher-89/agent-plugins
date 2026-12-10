//! TS / JS 声明抽取（`oxc`，与 `scan/ts.rs` 同 AST 家族、零新依赖）。
//!
//! **取数面 = 导出面**（与 Rust 侧同一条纪律）：只有带 `export` 关键字的声明才是 API
//! 面。无 `export` 的顶层 `function` / `class` / `const` / `type` / `interface` / `enum`
//! 一律不产出符号——它们对元素外不可达，混进导出集会让判据（`apiMissing` /
//! `apiUndeclared`）把私有符号当成公开承诺。
//!
//! 抽取面由导出形态的 AST 决定：函数值三形态（`export function`、`export const` 的箭头
//! 函数与函数表达式）都是操作；class（声明与 class 表达式）抽公共成员。**导出类型全由
//! AST 形态判定**（`export_kind` / `MethodDefinitionKind` / `TSAccessibility` /
//! `PropertyKey`），不做源码文本匹配。`export const = memo(...)` / `forwardRef(...)` /
//! `lazy(...)` 与其余调用初始化式是值（组件留白，`face = Value` 不冒充类型）；对象字面量
//! 与 `new Proxy(...)` 是值、不是 API 面（排除）；`export type` / `export interface` 是
//! 类型，`export class` / `export enum` 是类型 + 值双含义。
//!
//! **透传（`export … from` / `export * from`）由 [`extract_surface`] 的 `named` / `star`
//! 两面交给闭包**：闭包（递归 + 读盘 + specifier 解析 + 环防）落在
//! [`crate::api::extract::extract_element`] 那一层，本文件仍零读盘、零 specifier 解析。
//! [`extract_file`] 只交声明面，故它对透传仍**零符号**（「单文件面 = 声明面」的既有语义，
//! 也是源码自证断言钉住的那一条）。
//!
//! **四类留白（MUST NOT 被伪装成已实现）**：① 无 `from` 的本文件具名导出（`export { a }`）
//! 不产出——需要「按名字取回本文件声明」的第二遍，与「取数面 = 导出面」的单遍纪律冲突；
//! ② `export * as ns from './x'` 跳过——它产出命名空间对象而非符号，不猜；③ 跨元素 /
//! 仓外 re-export 由闭包按同元素约束静默跳过（本文件只交原始 specifier，不判归属）；
//! ④ `export default` **本期不抽**：对外名字由导入方决定（`import X from` 可任意命名），
//! 契约的 op / 类型名须是稳定标识符——从文件名或表达式反推名字即造第二套命名规则。
//!
//! **`unused` 本期生产面不产出（未接线）**：降级接口 [`apply_knip_report`] 已实现但
//! **零产品调用者**（`api::bootstrap` 不读 knip，见待决 5 / 12）——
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

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingPattern, Class, ClassElement, Declaration, ExportFromDeclaration, Expression,
    FormalParameters, Function, ImportOrExportKind, MethodDefinition, MethodDefinitionKind,
    ModuleExportName, PropertyDefinition, PropertyKey, Statement, TSAccessibility, TSType,
    TSTypeAnnotation, TSTypeName, VariableDeclaration, VariableDeclarationKind,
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

/// 单文件的导出面三面（[`extract_surface`] 的一次遍历产物）。
#[derive(Debug, Clone)]
pub struct ExportSurface {
    /// 声明面（`export <声明>`，即 [`extract_file`] 的产出）
    pub symbols: Vec<ApiSymbol>,
    /// 具名透传面（`export … from` 的名单，语句序）
    pub named: Vec<NamedExport>,
    /// 通配透传面（`export * from` 的 specifier，语句序）
    pub star: Vec<StarExport>,
}

/// 单文件抽取（语法错 → 零符号；不猜测、不 panic）。
///
/// 只交 [`extract_surface`] 的声明面：非导出的顶层声明、透传与 `export default` 均不产出
/// 符号（「单文件面 = 声明面」，闭包在 [`crate::api::extract`] 那一层）。
pub fn extract_file(file: &str, source: &str) -> Vec<ApiSymbol> {
    extract_surface(file, source).symbols
}

/// 单文件的导出面三面抽取（一次 AST 遍历）：声明 / 具名 re-export / 通配 re-export。
///
/// 语法错（`panicked`）→ 三面全空（不 panic、不猜）。三个产出面各自落在
/// [`ExportSurface`] 的字段上，由调用方决定消费哪一面：闭包消费全部三面，[`extract_file`]
/// 只消费 `symbols`。**本函数零读盘、零 specifier 解析**——目标文件定位与归属判定属闭包
/// （[`crate::api::extract::extract_element`]）。
pub fn extract_surface(file: &str, source: &str) -> ExportSurface {
    let mut surface = ExportSurface {
        symbols: Vec::new(),
        named: Vec::new(),
        star: Vec::new(),
    };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type_of(file)).parse();
    if parsed.panicked {
        return surface;
    }
    for statement in &parsed.program.body {
        match exported_item(statement) {
            ExportedItem::Declaration(declaration) => {
                collect_declaration(declaration, source, file, &mut surface.symbols);
            }
            ExportedItem::Named(exports) => surface.named.extend(exports),
            ExportedItem::Star(specifier) => surface.star.push(specifier),
            ExportedItem::None => {}
        }
    }
    surface
}

/// 导出形态分派的三态产出（**导出形态单一分派点的结果类型**）。
///
/// 四变体封闭：三臂（`Declaration` / `Named` / `Star`）对应本文件认的三种导出形态，
/// `None` 是显式留白（无 `from` 的本文件具名导出、`export * as ns`、`export default` 与
/// 其余语句全落在这里）——新形态 MUST NOT 在别处另开第二处 `match`，只能在此处显式登记。
enum ExportedItem<'a, 'b> {
    /// `export function` / `class` / `const` / `type` / `interface` / `enum`
    Declaration(&'b Declaration<'a>),
    /// `export { A, B as C } from './x'`
    Named(Vec<NamedExport>),
    /// `export * from './y'`
    Star(StarExport),
    /// 其余（含三类留白形态）
    None,
}

/// 顶层语句 → 导出形态（**导出形态的唯一分派点**：本文件的 `match` 表达式只此一处）。
fn exported_item<'a, 'b>(statement: &'b Statement<'a>) -> ExportedItem<'a, 'b> {
    match statement {
        Statement::ExportDeclaration(export) => ExportedItem::Declaration(&export.declaration),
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
/// 首个 TS bootstrap 落地的变更确认）。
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
        Declaration::TSInterfaceDeclaration(interface) => push_type(
            interface.id.name.to_string(),
            ApiSymbolKind::Type,
            SymbolFace::Type,
            line_of(source, interface.span.start as usize),
            file,
            out,
        ),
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
/// bootstrap 名单，`face = Value` 不冒充类型）；对象字面量与 `new Proxy(...)` 是值、不是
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
        let Some(name) = binding_name(&declarator.id) else {
            continue;
        };
        let Some(init) = &declarator.init else {
            continue;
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
                    continue;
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
        params,
        returns: return_type
            .map(convert_annotation)
            .unwrap_or_else(|| ApiType::Unknown(String::new())),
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
/// 无 body 的抽象与重载签名不进公共面。AST 判定，不做文本匹配。
fn push_class(class: &Class<'_>, name: String, source: &str, file: &str, out: &mut Vec<ApiSymbol>) {
    push_type(
        name.clone(),
        ApiSymbolKind::Type,
        SymbolFace::Both,
        class_line(class, source),
        file,
        out,
    );
    for element in &class.body.body {
        match element {
            ClassElement::MethodDefinition(method) => push_method(method, &name, source, file, out),
            ClassElement::PropertyDefinition(property) => {
                push_function_field(property, &name, source, file, out)
            }
            _ => {}
        }
    }
}

/// class 实例 / 静态方法（含构造器）→ 成员函数符号。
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
        // getter / setter 是属性访问器，不是契约里的 `x-function` 成员
        MethodDefinitionKind::Get | MethodDefinitionKind::Set => return,
    };
    if method.value.body.is_none() {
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

/// class 字段的函数初始化式（`handler = () => {}`）→ 成员函数符号；其余字段是数据面、
/// 不产生函数符号（状态由生成物 / 手写 class 承担，判据不判数据字段）。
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
    let Some(init) = &property.value else {
        return;
    };
    let line = line_of(source, property.span.start as usize);
    match init {
        Expression::ArrowFunctionExpression(arrow) => push_signature(
            name,
            &arrow.params,
            arrow.return_type.as_deref(),
            arrow.r#async,
            line,
            Some(owner),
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
                Some(owner),
                file,
                out,
            );
        }
        _ => {}
    }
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

/// 类型类符号入表（零参数零返回，供 bootstrap 起草时区分类型与操作）。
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
        params: Vec::new(),
        returns: ApiType::Unknown(String::new()),
        is_async: false,
        line,
        file: file.to_owned(),
        visibility: Visibility::External,
    });
}

/// 类名（匿名类退化为空串——仍如实入表，不猜名字）。
fn class_name(class: &Class<'_>) -> String {
    class
        .id
        .as_ref()
        .map(|identifier| identifier.name.to_string())
        .unwrap_or_default()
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
                "Promise" => ApiType::Outcome(Box::new(generic_argument(reference, 0))),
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
