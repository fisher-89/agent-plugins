//! `.i.ts` 渲染：`export interface` / 字面量联合 / 别名 / union /
//! 透传 `export type { … } from` / 头注释。
//!
//! **封闭枚举 → 字面量联合**：`oneOf` / `anyOf` 的标量 `const` 分支产出标量字面量
//! （字符串经 [`ts_string_literal`] 转义、数字 / 布尔原样），与其余分支拼成 union。
//! **值位 `oneOf` / `anyOf` 与条目层同源**：[`value_type`] 在 `$ref` / 映射规则之后、
//! nullable 之前按 [`union_choices`] 展开 union——字段 / 参数 / 返回 / 元素位 / 字典值位
//! 的封闭枚举与多类型联合都产出 `A | B`（含 null 分支时自然得到 `| null`），不再落
//! `unknown`。
//! **名字恒取契约原文**：数据字段键是 wire 名，方法 / `x-static` / 参数是符号键——schema
//! 键即目标语言的源码标识符，渲染器零大小写转换。唯一的派生名是函数类型别名 `<F>`：
//! `.i.ts` 按函数键的 PascalCase 产出（伴生名，不进模型；导出值名仍是 schema 键）。
//! 不出 `enum` 关键字与值对象；逐值 JSDoc 归后续变更。
//!
//! **`x-class` 条目统一走 class 段**（[`class_blocks`]）：实例 interface（数据字段 + 方法）
//! 与构造器 interface（`new` + `x-static`）共用同一渲染器；顶层内联与 `$defs` x-class
//! 写法一致；值由手写 `.ts` 提供，本文件**零 `declare const` 值声明**。
//!
//! **数据属性即全公开**：schema 定义的字段在实例 interface 上可读可写（MUST NOT 标
//! `readonly`）；只读语义（若有）由方法面或调用约定承担。
//!
//! **ambient-free**：产物是普通模块（MUST NOT 用 `.d.ts`），实现侧用命名空间 type 导入
//! （`import type * as apiGen`）引用并标注返回类型——形状不符即 `tsc` 报 TS2322（TS 侧
//! 形状校验的唯一机制）。MUST NOT 教具名 type 导入：实现模块要导出与契约同名的值，
//! 具名 type 导入会与之声明合并（TS2395）。
//!
//! **两类降级显式留痕**（`x-common.degraded` 语义）：`x-class`（TS 结构化类型无法强制
//! 实现）与错误通道走 `Promise` reject（不在类型系统内）。标量别名是**按设计退化、
//! 不记 degraded**；MUST NOT 做品牌类型（`number & { __brand }` 会让 cast 传染）。
//!
//! **`x-class` 的判据不在本文件**：骨架（`type` / 无 `additionalProperties`）与
//! `required` 只列字段由 [`crate::api::schema::verify_defs`] 判、`properties` 全为函数
//! 却未标的提示由 [`super::render_target`]（语言分派处）发——本文件零 `eprintln!`
//! （同一条契约两侧各报一次即噪声）。字段与方法都按形状渲染：`x-function` 出函数属性，
//! 其余出数据属性。
//!
//! 边界：纯函数出 `String`，零写盘、零 `../` 手算（specifier 由
//! [`crate::api::paths`] 的 `ts_import_specifier` 单点产出）。

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::{declared_ops, local_defs, notice_lines, reexport_defs, EmitTarget, ModuleRef};
use crate::api::contract::{is_constructor, Contract, X_CONSTRUCTOR, X_STATIC};
use crate::api::extract::{nullable_breakdown, Position};
use crate::api::naming;
use crate::api::{protocol_key, reexport_target, ref_name, union_choices, ApiMeta, CommonRule};

/// TS 字符串字面量的唯一转义点（D45 闸二）：产出**单引号**串。
///
/// 一切来自契约的字符串（`enum` 成员、`const` 值）都经它——契约文本是任意的，值含
/// `'` / 反斜杠 / 换行即能注入出非法 TS。**MUST NOT 借 JSON 序列化器生成字面量**：它会
/// 产出双引号形态，破坏生成物「单引号」的格式化器不动点前提（`vp fmt` 的稳定态）。
pub fn ts_string_literal(text: &str) -> String {
    let mut out = String::from("'");
    for character in text.chars() {
        match character {
            '\\' => {
                out.push('\\');
                out.push('\\');
            }
            '\'' => {
                out.push('\\');
                out.push('\'');
            }
            '\n' => {
                out.push('\\');
                out.push('n');
            }
            '\r' => {
                out.push('\\');
                out.push('r');
            }
            '\t' => {
                out.push('\\');
                out.push('t');
            }
            '\u{2028}' => {
                out.push('\\');
                out.push_str("u2028");
            }
            '\u{2029}' => {
                out.push('\\');
                out.push_str("u2029");
            }
            other => out.push(other),
        }
    }
    out.push('\'');
    out
}

/// 再导出语句的 `from '<specifier>';` 子句（**唯一 specifier 转义点**，D45 闸二）：specifier 是
/// 路径文本，可能含引号 / 反斜杠 / 换行 ⇒ 拼进单引号串前必先经 [`ts_string_literal`]；
/// 语句终止 `;` 一并由本函数持有，两条再导出语句不各自拼尾。
fn from_clause(specifier: &str) -> String {
    format!("from {};", ts_string_literal(specifier))
}

/// 注释拼接的唯一转义点（D45 闸二）：`\n` / `\r` / `U+2028` / `U+2029` → 空格（防断行），
/// 其余原样。`// 透传自 <FQN>` 一类拼接都经它。
pub fn ts_comment_text(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            '\n' | '\r' | '\u{2028}' | '\u{2029}' => ' ',
            other => other,
        })
        .collect()
}

/// `.i.ts` 全文（幂等：同输入两次渲染逐字相等；类型段按 `$defs` 声明序）。
///
/// **唯一出口**（D46）：入口形态与透传查表由 [`EmitTarget`] 给定——本模块只有这一个
/// 模块级渲染导出，MUST NOT 另立「空 scope 的退化形态」孪生（退化关系由调用方传空
/// `modules` 的 `EmitTarget` 表达）。
///
/// **零形态推导**（D41）：specifier 取 [`ModuleRef::ts_specifier`]（调用方经
/// [`crate::api::paths::ts_import_specifier`] 按来源 / 目标入口求出），本函数 MUST NOT 自行拼
/// `../` 层数或判断入口形态——那是路径派生链的判据，两套判据必然漂移。
/// **零 FQN 派生**（D40）：查不到目标即只出注释、不产 specifier——MUST NOT 退化到 FQN
/// 末段。
///
/// **五参**：末位是「目标元素 FQN → 接口原文」的只读解析表（与 Rust 侧签名对齐，避免
/// 分派器长两套形态）——TS 侧结构上不用它（无 facet 递归、无 `$ref` 可解析性判定）。
pub fn render(
    contract: &Contract,
    schema: &Value,
    meta: &ApiMeta,
    target: &EmitTarget,
    _schemas: &BTreeMap<String, Value>,
) -> String {
    render_scope(contract, schema, meta, &target.modules)
}

/// 生成物的使用说明（头注释的后半段）：值归手写 `.ts`、按本文件的类型标注。
///
/// 只写实现方无法从产物推出的五条；成员签名由 interface 本身与 `tsc` 给出，MUST NOT
/// 在这里复述。
///
/// **命名空间导入不是风格偏好**：实现文件要在同一模块导出与契约同名的值
/// （`export const <C>`），而具名 type 导入（`import type { <C> }`）会与该值构成
/// 声明合并、`tsc` 报 TS2395；`import type * as apiGen` 让类型面挂在限定名下，本地
/// 同名声明因此合法。类型面要一并对外时写 `export type <T> = apiGen.<T>;`——同一模块
/// 里一个类型面一个值面互不冲突。
const USAGE_LINES: [&str; 5] = [
    "实现文件用 `import type * as apiGen from '<本模块>'` 引入类型",
    "导出类型 `export type <T> = apiGen.<T>;`",
    "定义class（有构造 / 静态） `export const <C>: apiGen.<C>Constructor = class { … };`",
    "定义class（无构造 / 静态） `export const <C> = class implements apiGen.<C> { … };`",
    "定义function `export const <f>: apiGen.<F> = …;`",
];

/// 渲染主体（本文件 [`render`] 的唯一实现）：形态与透传查表由调用方给。
fn render_scope(
    contract: &Contract,
    schema: &Value,
    meta: &ApiMeta,
    modules: &BTreeMap<String, ModuleRef>,
) -> String {
    let mut out = String::new();
    for line in notice_lines(meta) {
        out.push_str("// ");
        out.push_str(&ts_comment_text(&line));
        out.push('\n');
    }
    for line in USAGE_LINES {
        out.push_str("// ");
        out.push_str(&ts_comment_text(line));
        out.push('\n');
    }
    out.push('\n');

    let common = &meta.common;
    let locals = local_defs(schema);
    let reexports = reexport_defs(schema);
    // 无实例 interface 的类：`properties` 为空、只有 `x-constructor` / `x-static`。
    // 本元素内指向它们的 `$ref` 一并落 `unknown`（自引用工厂是常态写法，留着就是引用
    // 一个不存在的类型名）。
    let opaque: BTreeSet<String> = contract
        .classes
        .iter()
        .filter(|(_, definition)| definition.as_object().is_some_and(is_opaque_class))
        .map(|(name, _)| name.clone())
        .collect();
    let scope = Scope {
        common,
        opaque: &opaque,
    };

    // 类型段（`$defs` 声明序；零排序、零按结构合并；x-class 已由 class 段渲染）
    for (name, definition) in &locals {
        if is_class_definition(definition) {
            continue;
        }
        let block = type_block(name, definition, &scope);
        if !block.is_empty() {
            out.push_str(&block);
            out.push('\n');
        }
    }

    // class 导出（全部 x-class：顶层内联 + `$defs`）：实例 interface + 构造器 interface；
    // 值由手写 `.ts` 提供，本文件不产 `declare const`。
    for (name, definition) in &contract.classes {
        if let Some(object) = definition.as_object() {
            out.push_str(&class_blocks(name, object, &scope));
            out.push('\n');
        }
    }

    // 操作段：模块级函数 → `export type <Op> = (…) => R`；op reexport 键 → 目标元素
    // 生成物的再导出别名（specifier 缺 / 查表缺席只出 `// 透传自` 注释；同 element 退化
    // 常规函数类型别名）
    for op in declared_ops(contract) {
        if is_constructor(&op.id) {
            continue;
        }
        if let Some(reexport) = &op.reexport {
            if reexport.target_fqn != contract.fqn {
                let specifier = modules
                    .get(&reexport.target_fqn)
                    .and_then(|module| module.ts_specifier.as_deref());
                match specifier {
                    Some(specifier) => {
                        out.push_str(&format!(
                            "// 透传自 {}\nexport type {{ {} as {} }} {}\n\n",
                            ts_comment_text(&reexport.target_fqn),
                            naming::function_alias(&reexport.op),
                            naming::function_alias(&op.id),
                            from_clause(specifier),
                        ));
                    }
                    None => {
                        out.push_str(&format!(
                            "// 透传自 {}\n\n",
                            ts_comment_text(&reexport.target_fqn)
                        ));
                    }
                }
                continue;
            }
        }
        let function = function_of(&op.signature);
        out.push_str(&format!(
            "export type {} = {};\n\n",
            naming::function_alias(&op.id),
            function_type(function, &scope)
        ));
    }

    // 透传段（`isolatedModules` 下标 `export type`）：`<name>` 只来自调用方给的查表
    for (name, reference) in &reexports {
        let Some(target) = reexport_target(&contract.fqn, reference) else {
            continue;
        };
        let Some(module) = modules.get(&target) else {
            // 目标元素不在模型里 / 无可用入口 → 无生成物可 import（MUST NOT 退化到 FQN）
            out.push_str(&format!("// 透传自 {}\n\n", ts_comment_text(&target)));
            continue;
        };
        let Some(specifier) = module.ts_specifier.as_deref() else {
            // TS 侧 specifier 由入口到入口派生；缺失即不可 import（同一条注释降级通路）
            out.push_str(&format!("// 透传自 {}\n\n", ts_comment_text(&target)));
            continue;
        };
        out.push_str(&format!(
            "// 透传自 {}\nexport type {{ {name} }} {}\n\n",
            ts_comment_text(&target),
            from_clause(specifier)
        ));
    }
    out
}

/// 单次渲染的查表面：映射规则表 + **无实例 interface 的类名集**。
///
/// `opaque` 里的名字在产物中不存在实例 interface，故指向它们的 `$ref` 统一落 `unknown`
/// ——自引用工厂（`x-static` 返回 `#/$defs/<C>`）是常态写法，留着就是引用一个未定义的
/// 类型名（`tsc` 报 TS2304）。
struct Scope<'a> {
    common: &'a BTreeMap<String, CommonRule>,
    opaque: &'a BTreeSet<String>,
}

/// 单个 `$defs` 条目的 TS 形态（七种协议映射）。
fn type_block(name: &str, definition: &Value, scope: &Scope<'_>) -> String {
    let Some(object) = definition.as_object() else {
        return format!("export type {name} = unknown;\n");
    };
    if object.contains_key("$ref") {
        // 透传条目由透传段接管（本文不重复定义）。分类与判据在装载期
        // （`contract::is_reexport_entry` ⇒ `emit::reexport_defs` / `local_defs`），渲染期
        // 结构上收不到本地 alias 与「`$ref` + 结构关键字」——本分支保留为直连渲染的稳健性，
        // MUST NOT 在此长出形态
        return String::new();
    }
    if is_class_definition(definition) {
        // `x-class` 由 class 段（[`class_blocks`]）渲染；本函数结构上收不到（调用方已跳过）。
        // 保留空块只为直连渲染的稳健性，MUST NOT 在此长出第二形态。
        return String::new();
    }
    if let Some(choices) = union_choices(definition) {
        let members: Vec<String> = choices
            .iter()
            .map(|choice| union_member(choice, scope))
            .collect();
        return format!("export type {name} = {};\n", union_of(&members));
    }
    if is_scalar(object) {
        // 标量 → 别名（按设计退化、不记 degraded；MUST NOT 品牌类型）
        return format!("export type {name} = {};\n", scalar_type(object));
    }
    if crate::api::container_shape(definition).is_some() {
        // 具名容器 → 类型别名（`string[]` / `Record<string, string>`）；元素位 / 值位走既有
        // `value_type` / `array_of`（`(T | null)[]` 的括号处理同源）
        return format!(
            "export type {name} = {};\n",
            value_type(definition, Position::Field, scope)
        );
    }
    interface_block(name, object, scope)
}

/// `object` → `export interface`（非 `required` 字段 → `{field}?:`，
/// 零 `| null` 拼接——两个事实各只落自己的符号）。
///
/// 数据字段**不标 `readonly`**：schema 里定义的属性即全公开、可修改；只读语义（若有）
/// 由方法面或调用约定承担，MUST NOT 在生成物上单方面加锁。
fn interface_block(name: &str, object: &Map<String, Value>, scope: &Scope<'_>) -> String {
    let required = required_of(object);
    let mut body = String::new();
    if let Some(properties) = object.get("properties").and_then(Value::as_object) {
        for (field, schema) in properties {
            if let Some(function) = schema.get("x-function") {
                // 函数指针字段不参与可选轴（`x-class` 方法面 MUST NOT 变可选）
                body.push_str(&format!("  {field}: {};\n", function_type(function, scope)));
                continue;
            }
            let base = value_type(schema, Position::Field, scope);
            let line = if required.iter().any(|item| item == field) {
                format!("  {field}: {base};\n")
            } else {
                format!("  {field}?: {base};\n")
            };
            body.push_str(&line);
        }
    }
    let mut out = String::new();
    if body.is_empty() {
        out.push_str(&format!("export interface {name} {{}}\n"));
    } else {
        out.push_str(&format!("export interface {name} {{\n{body}}}\n"));
    }
    out
}

/// class 导出（顶层内联与 `$defs` x-class 共用）：实例 interface（数据字段 + 方法）+
/// 构造器 interface（仅当有 `new` 或 `x-static` 时产出）。值由手写 `.ts` 提供，故不产同名
/// `declare const`。
///
/// **空 `properties` 的类不产实例 interface**（[`is_opaque_class`]）：只有构造 / 静态的
/// 类没有实例形状可定型，其 `new` 返回位落 `unknown`。
///
/// **隐式零参构造**：`x-constructor` 缺省而 `x-static` 在场时，构造器 interface 仍补
/// `new (): <C>`——TS class 未声明构造器时语言自动提供零参构造，这条隐式形态不写进
/// interface 就约束不到手写值（`export const <C>: apiGen.<C>Constructor = class { … }` 可声明
/// 带参构造而绕开契约）。`<C>` 不存在的（opaque）落 `unknown`。两者皆无 ⇒ 零构造器
/// interface（空 interface 是幽灵类型）。
///
/// 数据字段键恒为 wire 名、原样出现；方法 / `x-static` 键是符号键，同样原样出现——
/// schema 键即目标语言的源码标识符，渲染器不做跨语言大小写转换。函数类型别名 `<F>`
/// 是唯一派生名（PascalCase，伴生名），由操作段产出。
fn class_blocks(name: &str, object: &Map<String, Value>, scope: &Scope<'_>) -> String {
    let opaque = is_opaque_class(object);
    let constructor_type = if opaque { "unknown" } else { name };
    let instance_block = if opaque {
        String::new()
    } else {
        interface_block(name, object, scope)
    };
    let mut constructor = String::new();
    if let Some(function) = object.get(X_CONSTRUCTOR).map(function_of) {
        constructor.push_str(&format!(
            "  new ({}): {constructor_type};\n",
            parameter_list(function, scope)
        ));
    }
    let statics: Vec<(&String, &Value)> = object
        .get(X_STATIC)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .collect();
    if constructor.is_empty() && !statics.is_empty() {
        constructor.push_str(&format!("  new (): {constructor_type};\n"));
    }
    for (member, value) in statics {
        let function = function_of(value);
        constructor.push_str(&format!(
            "  {member} ({}): {};\n",
            parameter_list(function, scope),
            return_text(function, scope)
        ));
    }
    // 两者皆无 ⇒ 零构造器 interface（空 interface 是幽灵类型：没有 `new` / 静态可定型，
    // 手写值也无从标注）。
    if constructor.is_empty() {
        return instance_block;
    }
    let constructor_block = format!("export interface {name}Constructor {{\n{constructor}}}\n");
    if instance_block.is_empty() {
        constructor_block
    } else {
        format!("{instance_block}\n{constructor_block}")
    }
}

/// union 单分支 → TS 成员：标量 `const` ⇒ 字面量（字符串经 [`ts_string_literal`] 转义，
/// 数字 / 布尔 `to_string()` 原样），其余分支照旧交 [`value_type`]。
///
/// 封闭枚举的唯一产出点就是这里——`enum` 关键字与 `as const` 数组已退役（`enum` 数组
/// 在装载期被拒收；函数保留即第二份形态）。
fn union_member(choice: &Value, scope: &Scope<'_>) -> String {
    match choice.get("const") {
        Some(Value::String(text)) => ts_string_literal(text),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Null) => "null".to_owned(),
        _ => value_type(choice, Position::Field, scope),
    }
}

/// `x-function` 对象（`api-op` fence 原文或 `$defs` 内嵌项同形）。
fn function_of(signature: &Value) -> &Value {
    signature.get("x-function").unwrap_or(signature)
}

/// `x-function` → `(<入参序列>) => <返回>`（`async` → `Promise<R>`）。
///
/// 两段文本各由 [`parameter_list`] / [`return_text`] 单点拼装；**整签名包装**
/// （`common_type` 的 `x-function.<承载键>` 形态）**只在本函数**——值声明成员不套它。
fn function_type(function: &Value, scope: &Scope<'_>) -> String {
    // 协议级包装（如异步信封）经**同一查表出口**（D54 ③）：命中即整条签名交回资产
    // 的 `typescript` 槽位，MUST NOT 在本函数另硬编码语言侧包装形。
    if let Some(mapped) = common_type(function, Position::Return, scope) {
        return mapped;
    }
    format!(
        "({}) => {}",
        parameter_list(function, scope),
        return_text(function, scope)
    )
}

/// 入参序列（`name: T` 以 `, ` 连接；`optional` → `T | undefined`）——**入参拼装的唯一单点**：
/// `function_type` 与值声明成员两处共用（与字段面的 `{field}?:` 分立：可选参靠类型、可选字段
/// 靠标记）。
fn parameter_list(function: &Value, scope: &Scope<'_>) -> String {
    function
        .get("params")
        .and_then(Value::as_array)
        .map(|params| {
            params
                .iter()
                .map(|param| {
                    let name = param.get("name").and_then(Value::as_str).unwrap_or("arg");
                    let schema = param.get("schema").unwrap_or(param);
                    let mut ty = value_type(schema, Position::Param, scope);
                    if param.get("optional").and_then(Value::as_bool) == Some(true) {
                        ty = nullable_of(ty);
                    }
                    format!("{name}: {ty}")
                })
                .collect::<Vec<String>>()
                .join(", ")
        })
        .unwrap_or_default()
}

/// 返回位文本（`returns` 缺省即 `void`；`async` → `Promise<R>`；带错误通道 →
/// `{ ok: T } | { err: E }`）——**返回位拼装的唯一单点**。
///
/// 错误通道的两槽模板由渲染器原生硬编码（不经 `common.json`），`T` 缺省 `void`；`async`
/// 的外层 `Promise<…>` 规约不变（错误面在 Promise reject 里，类型系统内只答信封）。
fn return_text(function: &Value, scope: &Scope<'_>) -> String {
    let returns = match function.get("returns") {
        Some(schema) => value_type(schema, Position::Return, scope),
        None => "void".to_owned(),
    };
    let text = match function.get("throw") {
        Some(schema) => {
            let error = value_type(schema, Position::Return, scope);
            format!("{{ ok: {returns} }} | {{ err: {error} }}")
        }
        None => returns,
    };
    // 异步函数：错误通道走 Promise reject（不在类型系统内 → 记 degraded）
    if function.get("async").and_then(Value::as_bool) == Some(true) {
        return format!("Promise<{text}>");
    }
    text
}

/// 映射规则查表（D54 ③ 的唯一查表面）：承载键经 [`protocol_key`] 求出，命中即取
/// 本语言槽位并把 `{}` 换成本 schema 的内容位类型；未命中 / 无内容位 ⇒ 交回普通
/// `type` 分派。**渲染器零 IO、五参：多一份只读解析表，形状面不扩**（规则表已进
/// [`ApiMeta`]；解析表 TS 侧结构上不用）。规则表本期置空 ⇒ 空表恒 `None`（空转保留）；
/// 错误通道的两槽模板已是渲染器原生硬编码，不经本表。
fn common_type(schema: &Value, position: Position, scope: &Scope<'_>) -> Option<String> {
    for (name, rule) in scope.common {
        let key = protocol_key(name);
        if let Some(inner) = schema.get(&key).filter(|_| !rule.typescript.is_empty()) {
            return Some(
                rule.typescript
                    .replace("{}", &value_type(inner, position, scope)),
            );
        }
    }
    None
}

/// 值 → TS 类型（TS 侧字符串不区分入参 / 返回位：`position` 只作语义留痕；位置词汇本身
/// 取自 [`Position`]，本文件只 `use` 不自建——D43）。
///
/// **`value_type` 零 `x-function` 分支**（D47 ② 的不变量）：`x-function` 的合法落点被
/// [`crate::api::contract::verify`] 的落点闸封闭在二处（`api-op` 顶层签名与 `$defs`
/// 条目第一层 `properties` 的值），故本函数结构上收不到「函数作为值」的形态——深层
/// `x-function` 在装载期即契约错误。留一个分支即「同一 schema 两侧产物形态不同」的静默
/// 源（Rust 侧 `value_type` 零该分支，出 `serde_json::Value`；TS 侧出 `(…) => R`），
/// 且它会让「闸一 ④ 族已判 `params[].name`」这句断言在深层路径上失效。MUST NOT 在此
/// 再判一次位置（那是二次派生，D40 / D41 / D45 同款）。
fn value_type(schema: &Value, position: Position, scope: &Scope<'_>) -> String {
    // `position` 在 TS 侧不影响产物形状（结构化类型的 `string` 两位置同形），保留参数
    // 以与 Rust 侧的调用形态对齐
    let _ = position;
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let name = ref_name(reference);
        // 无实例 interface 的类在产物里不存在 ⇒ 引用落 `unknown`（自引用工厂的常态写法）
        if scope.opaque.contains(&name) {
            return "unknown".to_owned();
        }
        return name;
    }
    if let Some(mapped) = common_type(schema, position, scope) {
        // 跨语言映射规则的唯一展开点（D54）：TS 侧映射文本形来自 `common.json`
        // 的 `typescript` 槽位，MUST NOT 在此硬编码（改表即变产物）。
        return mapped;
    }
    if let Some(choices) = union_choices(schema) {
        // 值位 union（字段 / 参数 / 返回 / 元素位 / 字典值位）与条目层同源：分支逐个经
        // [`union_member`] 展开（`const` → 字面量，其余交 `value_type`），按声明序拼 union。
        let members: Vec<String> = choices
            .iter()
            .map(|choice| union_member(choice, scope))
            .collect();
        return union_of(&members);
    }
    if let Some(breakdown) = nullable_breakdown(schema) {
        // 与 `schema_type` 同序（`$ref` → 映射规则 → union → nullable → `type` 分派）：
        // 形状识别单点在 `nullable_breakdown`，本文件 MUST NOT 二次判 null。纯 null 档落
        // `null`（MUST NOT 是 `unknown`）；`| null` 只经 `nullable_of` 追一次。
        return match breakdown.non_null {
            None => "null".to_owned(),
            Some(inner) => {
                let inner = value_type(inner.as_ref(), position, scope);
                if breakdown.explicit_null {
                    nullable_of(inner)
                } else {
                    inner
                }
            }
        };
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("string") => "string".to_owned(),
        Some("integer") | Some("number") => "number".to_owned(),
        Some("boolean") => "boolean".to_owned(),
        Some("array") => {
            let items = schema
                .get("items")
                .map(|items| value_type(items, Position::Field, scope))
                .unwrap_or_else(|| "unknown".to_owned());
            array_of(items)
        }
        Some("object") => match schema
            .get("additionalProperties")
            .filter(|value| value.is_object())
        {
            Some(values) => format!(
                "Record<string, {}>",
                value_type(values, Position::Field, scope)
            ),
            None => "Record<string, unknown>".to_owned(),
        },
        Some(_) | None => "unknown".to_owned(),
    }
}

/// TS 侧 `| null` 的**唯一追加点**（幂等）：字段面的可空经 [`value_type`]、参数面的
/// 可选经 [`function_type`]，两处都调它，故 `| null` 至多一次；`interface_block`
/// MUST NOT 自行拼接。
fn nullable_of(ty: String) -> String {
    if ty.trim_end().ends_with("| null") {
        return ty;
    }
    format!("{ty} | null")
}

/// 数组元素位的唯一拼装点：元素类型含顶层 `|` 时必须加括号（`(T | null)[]`），
/// MUST NOT 出 `T | null[]` 这一优先级错误形态（映射规则的内容位同理）。
fn array_of(items: String) -> String {
    if items.contains(" | ") {
        return format!("({items})[]");
    }
    format!("{items}[]")
}

/// union 成员连接（单元素无悬垂 `|`）。
fn union_of(members: &[String]) -> String {
    match members {
        [] => "never".to_owned(),
        [only] => only.clone(),
        many => many.join(" | "),
    }
}

/// `x-class: true` 条目判据（类型段跳过的唯一入口：class 段已按同一渲染器产出）。
fn is_class_definition(definition: &Value) -> bool {
    definition.get("x-class").and_then(Value::as_bool) == Some(true)
}

/// 无实例 interface 的类判据：`properties` 完全为空且至少有一条构造通路
/// （`x-constructor` 或 `x-static`）。
///
/// 这类类只有类型级成员，没有实例形状可定型——产出空 `interface <C> {}` 会假装实例
/// 存在，而 `new` / 静态的返回位又指向它。判据只读本条目，零跨元素事实。`properties`
/// 有数据字段 **或** 方法的类不算（前者实例面真实存在，后者方法本身定义了实例面）。
fn is_opaque_class(object: &Map<String, Value>) -> bool {
    if object
        .get("properties")
        .and_then(Value::as_object)
        .is_some_and(|properties| !properties.is_empty())
    {
        return false;
    }
    object.contains_key(X_CONSTRUCTOR)
        || object
            .get(X_STATIC)
            .and_then(Value::as_object)
            .is_some_and(|statics| !statics.is_empty())
}

/// 标量判据（`type` 为标量且无 `enum`）。
fn is_scalar(object: &Map<String, Value>) -> bool {
    matches!(
        object.get("type").and_then(Value::as_str),
        Some("string" | "integer" | "number" | "boolean")
    ) && !object.contains_key("enum")
}

/// 标量 → TS 基础类型（别名，无品牌类型）。
fn scalar_type(object: &Map<String, Value>) -> &'static str {
    match object.get("type").and_then(Value::as_str) {
        Some("string") => "string",
        Some("integer") | Some("number") => "number",
        Some("boolean") => "boolean",
        _ => "unknown",
    }
}

/// `required` 数组（缺省空）。
fn required_of(object: &Map<String, Value>) -> Vec<&str> {
    object
        .get("required")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}
