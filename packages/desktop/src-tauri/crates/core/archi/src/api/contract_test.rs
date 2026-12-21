//! `api::contract` 的单元测试：`verify` 三闸（七族名字 / `x-function` 落点封闭四处 /
//! `required ⊆ properties`）与构造器封闭集判据（`is_constructor`）。
//!
//! 零 mock：`verify` 吃「投影 + schema 值」两个纯值入参（零落盘、零读盘）；
//! `Contract` 由 `Contract::from_schema` 投影，schema 由手写 `json!` 给（`required` /
//! `$defs` / `x-function` 的反例直接注入）。

use serde_json::Value;

use super::contract::{is_constructor, verify, Contract, ExportKind, X_CONSTRUCTOR, X_STATIC};
use super::ApiError;
use crate::api::mod_test::mirrored_schema_text;

/// 契约文件（repo 相对 POSIX；错误文案的 `file:` 前缀来源）。
const FILE: &str = ".dev-team/architecture/models/App.Demo.Item.md";

/// 元素 FQN（= H1 标题 = 文件名去 `.md`）。
const FQN: &str = "App.Demo.Item";

/// 手写接口定义原文 → `Contract` 投影（夹具构造在 `emit/mod_test`，产品读面只认
/// `.schema.json`）。
fn parse(source: &str, fqn: &str, file: &str) -> Contract {
    crate::api::mod_test::prepare(source, fqn, file).0
}

/// 契约 → schema 值（判据面取 `$defs` / `properties` 两表；本测试的取值
/// 适配层，产品侧不存在同名函数）。
fn schema_of(contract: &Contract, _meta: &crate::api::ApiMeta) -> Result<Value, ApiError> {
    Ok(crate::api::mod_test::schema_of(contract))
}

/// 断言 `verify` 报契约错误并返回文案。
fn verify_error(contract: &Contract, schema: &Value) -> String {
    match verify(contract, schema) {
        Ok(()) => panic!("期望双向 gate 报错，实际 Ok"),
        Err(ApiError::Contract(message)) => message,
        Err(other) => panic!("期望 ApiError::Contract，实际：{other:?}"),
    }
}

// ---------------------------------------------------------------------------
// is_constructor：封闭集（精确六名 + 两前缀）
// ---------------------------------------------------------------------------

/// 正向（AC-13 / D11）：六个精确名 + `from_` / `with_` 前缀（含空前缀后无字符的
/// 边界）→ 全 `true`。
#[test]
fn is_constructor命中集() {
    let expected = [
        "new",
        "default",
        "build",
        "empty",
        "never",
        "open",
        "from_str",
        "from_",
        "with_capacity",
        "with_",
    ];
    for name in expected {
        assert!(is_constructor(name), "构造器封闭集应命中：{name:?}");
    }
    assert_eq!(expected.len(), 10, "六精确 + 两前缀（各两形态）");
}

/// 异常：`file_stem` / `compose_text` / `parse` / `run` / `fromage` / `newer` /
/// `without_x` / `default_impl` → 全 `false`（前缀判据须匹配 `from_` / `with_`
/// 字面量，不做词干启发）。
#[test]
fn is_constructor未命中集() {
    for name in [
        "file_stem",
        "compose_text",
        "parse",
        "run",
        "fromage",
        "newer",
        "without_x",
        "default_impl",
    ] {
        assert!(!is_constructor(name), "非构造器名：{name:?}");
    }
}

/// 边界：大小写与空白不归一（`NEW` / `New` / `"  new  "` / 空串 → `false`）；
/// 超长输入不 panic。
#[test]
fn is_constructor词形边界() {
    for name in ["", "NEW", "New", "  new  ", "New "] {
        assert!(!is_constructor(name), "封闭集精确匹配、零归一：{name:?}");
    }
    assert!(!is_constructor(&"n".repeat(1200)), "超长输入不 panic");
}

// ---------------------------------------------------------------------------
// 辅助
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// fence 内重复键在文本层判（D37）
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// 契约格式留白：模型 `entry` 字段不扩契约格式
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// 闸一：七族名字的 ASCII 标识符判据（D45 / AC-23 ①）
// ---------------------------------------------------------------------------

/// 取源码内顶层函数体（自 `signature` 起的花括号配对区段；未命中即断言失败）。
fn function_body<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("源码内应有 `{signature}`"));
    let open = start + source[start..].find('{').expect("函数体起手花括号");
    let mut depth = 0usize;
    for (offset, character) in source[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &source[open..open + offset + 1];
                }
            }
            _ => {}
        }
    }
    panic!("`{signature}` 的函数体未闭合");
}

/// 产出**落点错误文案**的顶层函数名清单（判据侧不绑死实现形态：实现可把守卫拆成多层、
/// 也可改名——只要「产落点文案的函数」都在 `verify` 体内被调用即合格）。
///
/// 判定形态：逐个**顶层**定义行（列 0 处的 `fn <name>(`）取其函数体，体内含定形族别串
/// `x-function 落点` 或 `JSON pointer` 即为守卫链成员；嵌套闭包 / 内联块不在扫描面。
fn position_guards(source: &str) -> Vec<String> {
    let mut guards: Vec<String> = Vec::new();
    for line in source.lines() {
        // 只认列 0 的顶层定义行（缩进行是体内语句，不在扫描面）
        if !line.starts_with("fn ") && !line.starts_with("pub fn ") {
            continue;
        }
        let Some(name) = fn_name_of(line) else {
            continue;
        };
        let signature = format!("fn {name}(");
        if source.find(&signature).is_none() {
            continue;
        }
        let body = function_body(source, &signature);
        if body.contains("x-function 落点") || body.contains("JSON pointer") {
            guards.push(name);
        }
    }
    guards
}

/// 从 `body` 出发的调用闭包（逐个标识符 + `(` 的调用形态，递归展开被调函数的函数体）。
fn reachable_calls(source: &str, body: &str) -> Vec<String> {
    let mut reached: Vec<String> = Vec::new();
    let mut queue: Vec<&str> = vec![body];
    while let Some(current) = queue.pop() {
        for (index, _) in current.match_indices('(') {
            let head: String = current[..index]
                .chars()
                .rev()
                .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
                .collect::<Vec<char>>()
                .into_iter()
                .rev()
                .collect();
            if head.is_empty() || reached.contains(&head) {
                continue;
            }
            let signature = format!("fn {head}(");
            if !source.contains(&signature) {
                continue;
            }
            reached.push(head);
            let callee = function_body(source, &signature);
            queue.push(callee);
        }
    }
    reached
}

/// 单行内的 `fn <name>` 定义名（无定义即 `None`）。
fn fn_name_of(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let rest = trimmed
        .strip_prefix("pub fn ")
        .or_else(|| trimmed.strip_prefix("fn "))?;
    let name: String = rest
        .chars()
        .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
        .collect();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

// ---------------------------------------------------------------------------
// 落点闸：`x-function` 的合法落点封闭四处（D47 / AC-25）
// ---------------------------------------------------------------------------

/// 边界（**AC-25 ①** / D47）：实现形态二选一、判据不绑死——**硬判据只取三条**：
/// ① 定形族别串 `x-function 落点` 在产品侧 `contract.rs` 内 ≥1；
/// ② pointer 文案 `JSON pointer` ≥1；③ **守卫函数的调用点在 `verify` 函数体内**
/// （落点闸与七族闸一同时机、MUST NOT 拆第二个公开入口）。
/// 容器词（`items` / `additionalProperties` / `oneOf` / `anyOf`）只作**留痕面**，
/// **MUST NOT** 作硬判据——父级白名单式实现下它恒 0、实现正确也恒红。
#[test]
fn verify落点闸判据不绑死实现形态() {
    let source = include_str!("contract.rs");
    assert!(
        source.matches("x-function 落点").count() >= 1,
        "定形族别串 `x-function 落点` 在场（判据锚它，MUST NOT 靠散文近似措辞）"
    );
    assert!(
        source.matches("JSON pointer").count() >= 1,
        "pointer 文案在场"
    );

    // ③ 守卫的调用点在 `verify` 体内（**唯一硬判据**，且不绑死函数名——凡产出落点错误
    // 文案的函数（守卫链）都必须在 `verify` 体内被调用；实现可改名 / 拆分，行为面不变）
    let verify_body = function_body(source, "pub fn verify(");
    let guards = position_guards(source);
    assert!(
        !guards.is_empty(),
        "落点闸的守卫链在案（产 `x-function 落点` 文案的函数 ≥ 1）"
    );
    // 可达性判据（不绑死分层）：从 `verify` 体内出发求调用闭包，每个产落点文案的函数都
    // 必须**可达**——实现可把守卫拆成多层（`verify` → 守卫 → 扫描 → 错误构造），只要整条
    // 链从 `verify` 体内起手即合格；不可达即意味着另立了第二个入口。
    let reachable = reachable_calls(source, verify_body);
    for guard in &guards {
        assert!(
            reachable.contains(guard),
            "守卫 `{guard}` 自 `verify` 体内可达（同函数、同趟收口）：已触及 {reachable:?}"
        );
    }
    // 公开面未因此扩张（`pub fn` 仍为三）：落点闸并入既有 `verify`、零新增导出
    assert_eq!(
        source.matches("\npub fn ").count(),
        3,
        "`contract.rs` 的公开面仍三处（`parse` / `verify` / `is_constructor`；落点闸零新增导出）"
    );
    // 树内零守卫函数定义在 `verify` 之外被调用（`schema.rs` 看不到 `api-op` 顶层签名）
    let schema_source = include_str!("schema.rs");
    assert!(
        !schema_source.contains("verify_x_function_positions"),
        "落点闸 MUST NOT 落 `schema::verify_defs`（它看不到 `api-op` 顶层签名）"
    );

    // 留痕面（不作硬判据）：容器黑名单式实现下四容器词应在场
    // 留痕面（**刻意不写成硬判据**）：容器黑名单式实现下四容器词应在场；父级白名单式
    // 实现下它们可为 0——两条路径行为面等价，任一形态都不得判红，故此处只核一条共同的
    // 事实：守卫的判据是「父容器是否合法」而非「容器词是否出现」。
    let container_words = ["items", "additionalProperties", "oneOf", "anyOf"];
    let present: usize = container_words
        .iter()
        .filter(|word| source.contains(**word))
        .count();
    assert!(
        source.contains("只许出现在") || source.contains("MUST NOT"),
        "守卫的文案点明「合法落点封闭」而非容器词枚举（容器词计数仅作留痕，实际 {present} 个）"
    );
}

/// 边界（**AC-25 ③** / D47）：收集面不扩、零递归——`fn function_param_names` 恰 1 处定义、
/// 调用点恰 2 处（`op.signature` 与 `methods_of` 的顶层 `properties` 值）⇒ 带括号计数
/// 恰 **3**；`methods_of(` 恰 **2**（定义 + `verify` 内唯一调用点）。**增至 3 处调用即
/// 红**——那意味着改成递归遍历任意深度，与 D47「把射程降成可穷举的四处」相反。
#[test]
fn verify落点闸收集面不扩零递归() {
    let source = include_str!("contract.rs");
    assert_eq!(
        source.matches("fn function_param_names").count(),
        1,
        "`function_param_names` 恰 1 处定义"
    );
    assert_eq!(
        source.matches("function_param_names(").count(),
        4,
        "带括号计数 4 = 定义 1 + 调用 3（`op.signature`、`$defs` 条目的 `methods_of`、\
         顶层 class 条目的 `methods_of`）"
    );
    assert_eq!(
        source.matches("methods_of(").count(),
        3,
        "`methods_of(` 3 处 = 定义 1 + `verify` 内两处调用（`$defs` 条目 + 顶层 class 条目）"
    );

    // 两处调用点都在 `verify` 函数体内（不散落到别处）：
    // ① `op.signature`（`api-op` 顶层签名）② `methods_of` 的顶层 `properties` 值
    // ③ 顶层 class 条目的 `properties` 值（统一导出模型新增的合法落点）
    let verify_body = function_body(source, "pub fn verify(");
    assert_eq!(
        verify_body.matches("function_param_names(").count(),
        3,
        "收集点的三处调用都在 `verify` 体内（`op.signature` + `$defs` / 顶层 class 的 \
         `methods_of` 的顶层 `properties` 值）"
    );
    assert_eq!(
        verify_body.matches("methods_of(").count(),
        2,
        "`methods_of` 在 `verify` 体内 2 处调用（`$defs` 条目与顶层 class 条目各一）"
    );
}

// ---------------------------------------------------------------------------
// Contract 字段面（D51 / AC-28）与闸一合法面补充（D45 边界）
// ---------------------------------------------------------------------------

/// 边界（**D59** 与本文件的交汇）：`contract.rs` 内 `choice_payload` **零命中**（该私有
/// 函数已整条删除，⑦ `$ref` 末段名族的注释改指 `super::ref_name`）；`contract_test.rs` 的同一
/// 处注释词面同批改指（归测试相位，D53 第四类归属二分）；七族族别串本身**逐字不变**
/// （判据面不动，只改注释里的函数名）。
#[test]
fn choice_payload词面零残留() {
    let source = include_str!("contract.rs");
    assert_eq!(
        source.matches("choice_payload").count(),
        0,
        "`contract.rs` 内零 `choice_payload`（D59 已删该函数，注释改指 `value_type`）"
    );
    assert!(
        source.contains("super::ref_name"),
        "注释词面改指 `super::ref_name`（同一映射单点）"
    );
    // 七族族别串逐字不变（判据面不动）
    for family in [
        "$defs 键名",
        "透传导出名",
        "参数名",
        "properties 数据字段键",
        "owner 键",
        "$ref 末段名",
    ] {
        assert!(
            source.contains(family),
            "族别串 `{family}` 逐字不变（判据面不动）"
        );
    }
}

// ---------------------------------------------------------------------------
// 自洽闸：`required` ⊆ `properties`（AC-4 / D2）
// ---------------------------------------------------------------------------

/// 单条目 `api-types` 契约（`$defs.Widget` 取给定 JSON 原文）。
fn widget_contract(definition: &str) -> Contract {
    let source = mirrored_schema_text(FQN, format!("\"Widget\": {definition}"), "");
    parse(&source, FQN, FILE)
}

/// `$defs.Widget` 取给定原文的契约经 `schema_of` 投影后的 `verify` 结果。
fn verify_definition(definition: &str) -> Result<(), ApiError> {
    let contract = widget_contract(definition);
    let schema = schema_of(&contract, &super::meta()).expect("schema 应装配成功");
    verify(&contract, &schema)
}

/// 断言 `verify_definition` 报契约错误并返回文案。
fn verify_definition_error(definition: &str) -> String {
    match verify_definition(definition) {
        Ok(()) => panic!("期望自洽闸报错，实际 Ok：{definition}"),
        Err(ApiError::Contract(message)) => message,
        Err(other) => panic!("期望 ApiError::Contract，实际：{other:?}"),
    }
}

/// 顶层 `$defs` / `properties` 原文契约经 `verify` 的结果（伴生名碰撞闸的测试面）。
fn verify_schema(defs: &str, properties: &str) -> Result<(), ApiError> {
    let source = mirrored_schema_text(FQN, defs, properties);
    let contract = parse(&source, FQN, FILE);
    let schema = schema_of(&contract, &super::meta()).expect("schema 应装配成功");
    verify(&contract, &schema)
}

/// 断言 [`verify_schema`] 报契约错误并返回文案。
fn verify_schema_error(defs: &str, properties: &str) -> String {
    match verify_schema(defs, properties) {
        Ok(()) => panic!("期望伴生名闸报错，实际 Ok：$defs={defs} properties={properties}"),
        Err(ApiError::Contract(message)) => message,
        Err(other) => panic!("期望 ApiError::Contract，实际：{other:?}"),
    }
}

/// 正向（AC-4，表驱动）：`required ⊆ properties` 四形态——全字段必填 / 部分必填 /
/// `required = []` / 无 `required` → 全 `Ok`。
#[test]
fn verify自洽闸四种required形态全过() {
    let cases = [
        (
            "全字段必填",
            r#"{"type": "object", "properties": {"name": {"type": "string"}, "total": {"type": "integer"}}, "required": ["name", "total"]}"#,
        ),
        (
            "部分必填",
            r#"{"type": "object", "properties": {"name": {"type": "string"}, "total": {"type": "integer"}}, "required": ["name"]}"#,
        ),
        (
            "required 为空的数组",
            r#"{"type": "object", "properties": {"name": {"type": "string"}}, "required": []}"#,
        ),
        (
            "无 required 键",
            r#"{"type": "object", "properties": {"name": {"type": "string"}}}"#,
        ),
    ];
    for (label, definition) in cases {
        assert_eq!(
            verify_definition(definition),
            Ok(()),
            "{label}：自洽契约应通过"
        );
    }
}

/// 正向（AC-6 判据面侧）：现网契约形态（`properties: {}` 且零 `required`）→ `Ok`，
/// 零误伤。
#[test]
fn verify自洽闸不误伤现网空属性形态() {
    assert_eq!(
        verify_definition(r#"{"type": "object", "properties": {}}"#),
        Ok(()),
        "`properties` 为空对象且零 `required` → Ok（现网契约形态）"
    );
    assert_eq!(
        verify_definition(r#"{"type": "object"}"#),
        Ok(()),
        "无 `properties` 且无 `required` → Ok（零键可判）"
    );
}

/// 异常（AC-4 关键反例）：`properties` 有 `name` 而 `required: ["nmae"]` → `Err`，文案
/// 含 `$defs.Widget.required[0]` 与悬垂名 `nmae`。
#[test]
fn verify自洽闸点名悬垂required的pointer() {
    let message = verify_definition_error(
        r#"{"type": "object", "properties": {"name": {"type": "string"}}, "required": ["nmae"]}"#,
    );
    assert!(
        message.contains("$defs.Widget.required[0]"),
        "文案点名 JSON pointer：{message}"
    );
    assert!(message.contains("nmae"), "文案点名悬垂元素：{message}");
    assert!(message.contains(FILE), "文案带文件定位：{message}");
    assert!(
        message.contains("required") && message.contains("properties"),
        "文案点明 `required` 与 `properties` 的闭合关系：{message}"
    );
    assert!(
        !message.contains("ASCII 标识符"),
        "集合关系错与名字形态错是两类错误面（MUST NOT 借用闸一措辞）：{message}"
    );
}

/// 异常（表驱动）：`required` 元素非字符串（`[42]` / `[true]` / `[null]`）→ `Err`，
/// 文案点名 `required[<i>]` 并经 `kind_of` 报形态（数字 / 布尔 / null）。
#[test]
fn verify自洽闸的required元素非字符串() {
    let cases = [
        (r#"[42]"#, "数字"),
        (r#"[true]"#, "布尔"),
        (r#"[null]"#, "null"),
    ];
    for (required, kind) in cases {
        let message = verify_definition_error(&format!(
            r#"{{"type": "object", "properties": {{"name": {{"type": "string"}}}}, "required": {required}}}"#
        ));
        assert!(
            message.contains("$defs.Widget.required[0]"),
            "{required}：文案点名 pointer：{message}"
        );
        assert!(
            message.contains(kind),
            "{required}：文案经 `kind_of` 报形态 `{kind}`：{message}"
        );
    }
}

/// 异常（表驱动）：条目缺 `properties` 而 `required` 非空 → `Err` 且文案含
/// `required[0]`；首层属性键 `data-testid` → `Err` 且文案含
/// `$defs.Widget.properties.data-testid` 与「`data-testid` 一类键不进契约」出路句。
#[test]
fn verify自洽闸缺属性与非法属性键() {
    let missing = verify_definition_error(r#"{"type": "object", "required": ["name"]}"#);
    assert!(
        missing.contains("$defs.Widget.required[0]"),
        "缺 `properties` 时仍点名 pointer：{missing}"
    );

    let dotted = verify_definition_error(
        r#"{"type": "object", "properties": {"data-testid": {"type": "string"}}}"#,
    );
    assert!(
        dotted.contains("$defs.Widget.properties.data-testid"),
        "非法属性键点名 pointer：{dotted}"
    );
    assert!(
        dotted.contains("`data-testid` 一类键不进接口定义"),
        "文案带可执行出路句：{dotted}"
    );
    assert!(
        dotted.contains("properties 数据字段键"),
        "族别串在案（⑤ 族）：{dotted}"
    );
}

/// 异常（AC-4 边界）：同一 `$defs` 条目同时含非法属性键与悬垂 `required` → 报 ⑤ 族
/// （同趟先判名字、后判闭合性，错误面稳定不漂移）。
#[test]
fn verify非法属性键先于悬垂required() {
    let message = verify_definition_error(
        r#"{"type": "object", "properties": {"data-testid": {"type": "string"}}, "required": ["nmae"]}"#,
    );
    assert!(
        message.contains("properties 数据字段键"),
        "同趟先判名字（⑤ 族）：{message}"
    );
    assert!(
        message.contains("$defs.Widget.properties.data-testid"),
        "⑤ 族的 pointer 在案：{message}"
    );
    assert!(
        !message.contains("required[0]"),
        "后判的闭合性不抢先报（错误面稳定）：{message}"
    );
}

/// 边界（design 待决问题 1 的显式留白）：`required` 整体非数组（`"required": "name"`）
/// → 维持既有静默（`Ok`）——本期不加判据。
#[test]
fn verify自洽闸的required非数组维持静默() {
    assert_eq!(
        verify_definition(
            r#"{"type": "object", "properties": {"name": {"type": "string"}}, "required": "name"}"#
        ),
        Ok(()),
        "`required` 非数组不在本期判据面（显式留白，零误报）"
    );
}

/// 边界：`required` 指向 `x-function` 方法名（键在同条目 `properties` 全集内）→ `Ok`
/// （闭合性按 `properties` 键集判，与 ① 族方法名判据互不吞并）。
#[test]
fn verify自洽闸的方法名闭合() {
    assert_eq!(
        verify_definition(
            r#"{"type": "object", "properties": {"onAnswer": {"x-function": {"params": [], "returns": {"type": "boolean"}}}}, "required": ["onAnswer"]}"#
        ),
        Ok(()),
        "函数指针字段名在 `properties` 全集内即闭合"
    );

    let missing = verify_definition_error(
        r#"{"type": "object", "properties": {"onAnswer": {"x-function": {"params": [], "returns": {"type": "boolean"}}}}, "required": ["onAnswr"]}"#,
    );
    assert!(
        missing.contains("$defs.Widget.required[0]") && missing.contains("onAnswr"),
        "拼错的方法名仍报悬垂：{missing}"
    );
}

/// 正向（伴生名）：class `Widget` + function `element_to_string` ⇒ 三个伴生名互不撞声明名。
#[test]
fn verify伴生名正例() {
    assert_eq!(
        verify_schema(
            "",
            r#""Widget": {"type": "object", "x-class": true, "properties": {}}, "element_to_string": {"x-function": {"params": []}}"#
        ),
        Ok(()),
        "class + function 的伴生名互不碰撞"
    );
}

/// 异常（伴生名碰撞）：`<F>` 撞 `$defs` 类型名 / 另一函数的 `<F>` / class 的
/// `<C>Constructor` ⇒ `ApiError` 点名伴生名与来源。
#[test]
fn verify伴生名碰撞() {
    let type_collision = verify_schema_error(
        r#""ElementToString": {"type": "object", "properties": {}}"#,
        r#""element_to_string": {"x-function": {"params": []}}"#,
    );
    assert!(
        type_collision.contains("伴生名") && type_collision.contains("ElementToString"),
        "`<F>` 撞声明类型名：{type_collision}"
    );

    let alias_collision = verify_schema_error(
        "",
        r#""element_to_string": {"x-function": {"params": []}}, "elementToString": {"x-function": {"params": []}}"#,
    );
    assert!(
        alias_collision.contains("伴生名") && alias_collision.contains("另一个伴生名"),
        "两个函数派生同一 `<F>`：{alias_collision}"
    );

    let companion_collision = verify_schema_error(
        "",
        r#""Element": {"type": "object", "x-class": true, "properties": {}}, "element_constructor": {"x-function": {"params": []}}"#,
    );
    assert!(
        companion_collision.contains("伴生名")
            && companion_collision.contains("ElementConstructor")
            && companion_collision.contains("Constructor"),
        "`<F>` 撞 class 构造器 interface 名：{companion_collision}"
    );
}

/// 边界（AC-4 零回归）：七族判据仍逐族在案（族别串齐备）、公开面仍恰 3 个 `pub fn`
/// （不新增族编号、不拆第二个公开入口）。
#[test]
fn verify七族与公开面零回归() {
    let source = include_str!("contract.rs");
    for family in [
        "op id",
        "$defs 键名",
        "透传导出名",
        "参数名",
        "properties 数据字段键",
        "owner 键",
        "$ref 末段名",
    ] {
        assert!(
            source.contains(family),
            "族别串 `{family}` 在案（七族不因自洽闸而增删）"
        );
    }
    assert_eq!(
        source.matches("\npub fn ").count(),
        3,
        "公开面仍恰 3 个 `pub fn`（parse / verify / is_constructor）"
    );
    assert_eq!(
        source.matches("pub fn verify(").count(),
        1,
        "自洽闸与七族闸、落点闸同函数（MUST NOT 拆第二个公开入口）"
    );
}
// ---------------------------------------------------------------------------
// Contract::from_schema：schema → 投影（R2 回归锚）
// ---------------------------------------------------------------------------

/// 正向（AC-1 / R2 回归锚）：夹具 schema 1 op（`x-function` 带 `owner` / `params` /
/// `returns`）⇒ `signature` 与 `x-function` 逐键相等（包裹态已解）、`line` 恒 `0`。
#[test]
fn 签名即x_function解包值() {
    let schema = serde_json::json!({
        "$defs": {},
        "properties": {
            "run": {
                "x-function": {
                    "description": "跑一次",
                    "owner": "Runner",
                    "params": [{"name": "input", "schema": {"type": "string"}}],
                    "returns": {"type": "boolean"}
                }
            }
        }
    });
    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert_eq!(contract.ops.len(), 1, "一个 op");
    assert_eq!(contract.ops[0].id, "run");
    assert_eq!(contract.ops[0].line, 0, "schema 无行号 ⇒ 恒 0");
    let declared = &schema["properties"]["run"]["x-function"];
    assert_eq!(
        contract.ops[0].signature["owner"], declared["owner"],
        "`owner` 逐键相等"
    );
    assert_eq!(
        contract.ops[0].signature["params"], declared["params"],
        "`params` 逐键相等"
    );
    assert_eq!(
        contract.ops[0].signature["returns"], declared["returns"],
        "`returns` 逐键相等（包裹态已解）"
    );
    assert_eq!(contract.fqn, FQN);
    assert_eq!(contract.file, FILE, "`file` 取入参");
}

/// 正向：`x-function.description` 在场 / 缺席两臂 ⇒ `signature` 均无 `description` 键，
/// 其余键（`owner` / `params` / `returns` / `async`）逐字保留。
#[test]
fn 描述不进签名() {
    for with_description in [true, false] {
        let mut function = serde_json::json!({
            "owner": "Runner",
            "params": [],
            "returns": {"type": "string"},
            "async": true
        });
        if with_description {
            function["description"] = serde_json::json!("调用方要知道的语义");
        }
        let schema = serde_json::json!({ "properties": { "run": { "x-function": function } } });
        let contract = Contract::from_schema(FQN, FILE, &schema);
        let signature = contract.ops[0].signature.as_object().expect("对象");
        assert!(
            !signature.contains_key("description"),
            "`description` 不进签名（在场臂 = {with_description}）：{signature:?}"
        );
        for key in ["owner", "params", "returns", "async"] {
            assert_eq!(
                signature.get(key),
                function.get(key),
                "`{key}` 逐字保留（在场臂 = {with_description}）"
            );
        }
    }
}

/// 正向：`$defs` 三形态——跨元素纯 `$ref` alias（带目标文件主干）⇒ `reexports` 值 ==
/// 目标 FQN；本地 alias `#/$defs/<名>` ⇒ `types`；带 `properties` 的定义 ⇒ `types`。
#[test]
fn 透传与类型按纯alias二分() {
    let target = "App.Demo.Input";
    let prefix = super::paths::ref_relative(FQN, target);
    let schema = serde_json::json!({
        "$defs": {
            "AgentInput": {"$ref": format!("{prefix}{}.schema.json#/$defs/AgentInput", super::paths::leaf_name(target))},
            "Local": {"$ref": "#/$defs/Widget"},
            "Widget": {"type": "object", "properties": {}}
        }
    });
    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert_eq!(
        contract.reexports.get("AgentInput").and_then(Value::as_str),
        Some(target),
        "跨元素纯 alias ⇒ `reexports`（值 = 目标 FQN）"
    );
    assert!(
        !contract.types.contains_key("Local"),
        "本地纯 alias 不是透传也不是自有类型（`types` 只收非纯 alias）"
    );
    assert!(
        contract.types.contains_key("Widget"),
        "带 `properties` 的定义归 `types`"
    );
    assert_eq!(contract.reexports.len(), 1, "透传恰一条");
}

/// 边界：`$defs {}` + `properties {}` ⇒ 三表全空；`fqn` / `title` / `file` 取入参逐字。
#[test]
fn 空schema投影为零() {
    let schema = serde_json::json!({"$defs": {}, "properties": {}});
    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert!(contract.ops.is_empty(), "零 op");
    assert!(contract.types.is_empty(), "零类型");
    assert!(contract.reexports.is_empty(), "零透传");
    assert_eq!(contract.fqn, FQN);
    assert_eq!(
        contract.title, FQN,
        "`title` 缺席时退化为入参 FQN（投影不做身份判）"
    );
    assert_eq!(contract.file, FILE);
}

/// 边界（投影零过滤）：`properties` 含非 op 键（无 `x-function` 的纯 `$ref` 镜像）⇒ 不进
/// `ops`；1000 键规模稳定；`$defs` 名含 Unicode ⇒ 原样保留（八族闸在 `verify`，不在投影）。
#[test]
fn 投影零过滤() {
    let mut properties = serde_json::Map::new();
    for index in 0..1000 {
        properties.insert(
            format!("op{index:04}"),
            serde_json::json!({"x-function": {"params": [], "returns": {"type": "string"}}}),
        );
    }
    properties.insert(
        "Mirror".to_owned(),
        serde_json::json!({"$ref": "#/$defs/Mirror"}),
    );
    let schema = serde_json::json!({
        "$defs": {"Mirror": {"type": "object"}, "带 空格": {"type": "object"}},
        "properties": properties
    });
    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert_eq!(contract.ops.len(), 1000, "非 op 键不进 `ops`");
    assert!(
        contract.ops.iter().all(|op| op.id.starts_with("op")),
        "`ops` 只含带 `x-function` 的键"
    );
    assert!(
        contract.types.contains_key("带 空格"),
        "Unicode 名原样保留（名字闸在 `verify`，不在投影）"
    );
    assert_eq!(contract.types.len(), 2, "两类型逐项落位");
}

// ---------------------------------------------------------------------------
// 退役面与可见性（源码锚）
// ---------------------------------------------------------------------------

/// 异常（AC-1）：md 解析器整体退场——`parse` / `FENCE_OP` / `FENCE_TYPES` /
/// `collect_reexport_prose` / `collect_surface_table` / `ContractSection` /
/// `reexport_prose` 零命中；文件体量在设计要约内（≤ 840 行；统一导出模型的 class /
/// public_surface 投影把上限从 640 行抬高，md 解析器仍零残留）。
#[test]
fn md解析器整体退场() {
    let source = include_str!("contract.rs");
    for retired in [
        "pub fn parse",
        "FENCE_OP",
        "FENCE_TYPES",
        "FENCE_REEXPORT",
        "collect_reexport_prose",
        "collect_surface_table",
        "struct ContractSection",
        "reexport_prose",
        "sections",
    ] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "`{retired}` 已随 md 解析器退役"
        );
    }
    assert!(
        source.lines().count() <= 840,
        "`contract.rs` 体量在设计要约内（≤ 840 行，实际 {}）",
        source.lines().count()
    );
    assert!(
        source.contains("pub fn from_schema("),
        "投影入口 `from_schema` 在案"
    );
}

/// 边界（死闸零残留）：`verify` 体内零 `reexport_prose` / `sections` / 散文表格闸；三闸
/// （七族名字 / 落点 / `required ⊆ properties`）各恰一处调用。
#[test]
fn 三闸保留其余退场() {
    let source = include_str!("contract.rs");
    let body = function_body(source, "pub fn verify(contract: &Contract, schema: &Value)");
    for retired in ["reexport_prose", "sections", "surface_table"] {
        assert!(
            !body.contains(retired),
            "`verify` 体内零 `{retired}`（死闸已退场）"
        );
    }
    assert!(
        body.contains("verify_x_function_positions("),
        "落点闸在 `verify` 同趟调用"
    );
    assert_eq!(
        body.matches("fn verify_x_function_positions(").count(),
        0,
        "落点闸是独立函数（体内不内联第二份）"
    );
    assert!(
        body.contains("identifier_error("),
        "七族名字闸在 `verify` 体内"
    );
}

/// 边界（可见性供写闸与 link 复用）：`duplicate_keys` / `is_identifier` 经
/// `super::contract::{…}` 直调成功（编译期即判）；`duplicate_keys` 对重复键文本返回首个
/// 重复键与行偏移、无重复 ⇒ `None`；`is_identifier` 六形态逐值。
#[test]
fn 可见性供写闸与link复用() {
    use super::contract::{duplicate_keys, is_identifier};

    let duplicated = "{\n  \"A\": 1,\n  \"A\": 2\n}";
    assert_eq!(
        duplicate_keys(duplicated),
        Some(("A".to_owned(), 2)),
        "首个重复键与其 0 起始行偏移"
    );
    assert_eq!(duplicate_keys("{\n  \"A\": 1\n}"), None, "无重复 ⇒ None");

    for valid in ["a", "_x", "A1", "run_2"] {
        assert!(is_identifier(valid), "合法标识符：{valid}");
    }
    for invalid in ["a-b", "1a", "", "🎯", "带 空格"] {
        assert!(!is_identifier(invalid), "非法标识符：{invalid:.10?}");
    }
    let long = "a".repeat(1200);
    assert!(
        is_identifier(&long),
        "超长纯 ASCII 仍是合法标识符（无长度上限）"
    );
}

/// 异常（七族名字闸唯一判据）：非法 op 名四形态（中划线 / 空格 / emoji / 空串）⇒
/// `verify` 各一条 `Err` 点名该 token 与族别；合法 ASCII 标识符（含超长）⇒ `Ok`。
#[test]
fn 七族名字闸唯一判据() {
    for name in ["带-连字符", "带 空格", "🎯", ""] {
        let mut properties = serde_json::Map::new();
        properties.insert(
            name.to_owned(),
            serde_json::json!({"x-function": {"params": [], "returns": {"type": "string"}}}),
        );
        let schema = serde_json::json!({ "properties": properties });
        let contract = Contract::from_schema(FQN, FILE, &schema);
        let message = verify_error(&contract, &schema);
        assert!(
            message.contains("op id") && message.contains("ASCII 标识符"),
            "非法 op 名 `{name:.10?}` ⇒ 点名族别与判据：{message}"
        );
    }

    let schema = serde_json::json!({
        "properties": {"run": {"x-function": {"params": [], "returns": {"type": "string"}}}}
    });
    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert_eq!(verify(&contract, &schema), Ok(()), "合法 ASCII 标识符 ⇒ Ok");
}

// ---------------------------------------------------------------------------
// x-class 的构造入口与静态方法（AC-4 / AC-6）：名字族、预留名、落点封闭四处
// ---------------------------------------------------------------------------

/// 单条目 `$defs.<名>` 取给定 JSON 原值的（契约, schema）对（镜像 `$ref` 自动补齐）。
fn class_pair(name: &str, definition: Value) -> (Contract, Value) {
    let mut defs = serde_json::Map::new();
    defs.insert(name.to_owned(), definition);
    let mut properties = serde_json::Map::new();
    properties.insert(
        name.to_owned(),
        serde_json::json!({ "$ref": format!("#/$defs/{name}") }),
    );
    let schema = serde_json::json!({
        "$id": format!("{FQN}.schema.json"),
        "title": FQN,
        "$defs": Value::Object(defs),
        "properties": Value::Object(properties),
    });
    let contract = Contract::from_schema(FQN, FILE, &schema);
    (contract, schema)
}

/// 单条目契约经 `verify` 的结果。
fn class_verify(name: &str, definition: Value) -> Result<(), ApiError> {
    let (contract, schema) = class_pair(name, definition);
    verify(&contract, &schema)
}

/// 断言单条目契约报契约错误并返回文案。
fn class_error(name: &str, definition: Value) -> String {
    match class_verify(name, definition.clone()) {
        Ok(()) => panic!("期望契约错误，实际 Ok：{definition}"),
        Err(ApiError::Contract(message)) => message,
        Err(other) => panic!("期望 ApiError::Contract，实际：{other:?}"),
    }
}

/// 断言 `verify_defs` 报契约错误并返回文案（跨函数的落点分工用）。
fn defs_error(schema: &Value) -> String {
    match crate::api::schema::verify_defs(schema) {
        Ok(()) => panic!("期望 `verify_defs` 报错，实际 Ok"),
        Err(ApiError::Contract(message)) => message,
        Err(other) => panic!("期望 ApiError::Contract，实际：{other:?}"),
    }
}

/// 正向（AC-4 正例面）：四处合法落点——模块 op 顶层签名 + 类条目的 `properties` 方法 +
/// `x-constructor.x-function` + `x-static.<名>.x-function` ⇒ 全 `Ok`；`x-static` 成员
/// `returns` 指向本类型（工厂）⇒ `Ok`；三种 pointer 形态下零错误文案。
#[test]
fn verify类条目四处落点合法() {
    let definition = serde_json::json!({
        "type": "object",
        "x-class": true,
        "properties": {"run": {"x-function": {"params": []}}},
        "x-constructor": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}]}},
        "x-static": {
            "open": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}], "returns": {"$ref": "#/$defs/Ship"}}},
            "default_path": {"x-function": {"returns": {"type": "string"}}},
        },
    });
    assert_eq!(class_verify("Ship", definition), Ok(()), "四处落点全合法");

    let mut defs = serde_json::Map::new();
    defs.insert(
        "Ship".to_owned(),
        serde_json::json!({"type": "object", "x-class": true, "properties": {"run": {"x-function": {}}}}),
    );
    let mut properties = serde_json::Map::new();
    properties.insert(
        "run".to_owned(),
        serde_json::json!({"x-function": {"params": [{"name": "input", "schema": {"type": "string"}}], "returns": {"type": "boolean"}}}),
    );
    properties.insert(
        "Ship".to_owned(),
        serde_json::json!({"$ref": "#/$defs/Ship"}),
    );
    let schema =
        serde_json::json!({"$defs": Value::Object(defs), "properties": Value::Object(properties)});
    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert_eq!(
        verify(&contract, &schema),
        Ok(()),
        "模块 op + 类条目同场合法"
    );
}

/// 异常（AC-4）：合法位之外的落点——`items` 内 / `additionalProperties` 内 / `oneOf`
/// 分支内 / `x-function` 自身子树 / 构造器 `returns` 内 ⇒ 各 `Err` 点名 JSON pointer 与
/// 定形族别串 `x-function 落点`。
#[test]
fn verify落点四处之外各报错() {
    let cases = [
        (
            "items 内",
            serde_json::json!({"type": "object", "properties": {"m": {"x-function": {"params": [{"name": "xs", "schema": {"type": "array", "items": {"x-function": {}}}}]}}}}),
        ),
        (
            "additionalProperties 内",
            serde_json::json!({"type": "object", "additionalProperties": {"x-function": {}}}),
        ),
        (
            "oneOf 分支内",
            serde_json::json!({"oneOf": [{"x-function": {}}]}),
        ),
        (
            "x-function 自身子树",
            serde_json::json!({"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"params": [{"name": "p", "schema": {"x-function": {}}}]}}}}),
        ),
        (
            "构造器 x-function 的 returns 内",
            serde_json::json!({"type": "object", "x-class": true, "x-constructor": {"x-function": {"params": [], "returns": {"x-function": {}}}}}),
        ),
    ];
    for (label, definition) in cases {
        let message = class_error("Widget", definition);
        assert!(
            message.contains("x-function 落点"),
            "{label} ⇒ 定形族别串：{message}"
        );
        assert!(
            message.contains("JSON pointer"),
            "{label} ⇒ 点名 pointer：{message}"
        );
        assert!(
            !message.contains("ASCII 标识符"),
            "{label} ⇒ 落点错与名字错是两类错误面：{message}"
        );
    }
}

/// 边界（跨函数分工）：非类条目上的 `x-constructor` 经 `verify` ⇒ `Ok`（落点错不抢先、
/// `verify` 内零骨架复核）；同一 schema 经 `verify_defs` ⇒ `Err`——两函数分工可红绿。
#[test]
fn verify非类条目落点错不抢先() {
    let definition = serde_json::json!({"type": "object", "x-constructor": {"x-function": {}}});
    assert_eq!(
        class_verify("Plain", definition.clone()),
        Ok(()),
        "`verify` 内零骨架复核（落点归 `verify_defs`）"
    );
    let (_, schema) = class_pair("Plain", definition);
    let message = defs_error(&schema);
    assert!(
        message.contains("$defs.Plain.x-constructor"),
        "`verify_defs` 报落点：{message}"
    );
}

/// 异常（AC-6 / ③ 族并入）：`x-static` 名族——`open-it` / `""` / `🎯` / `带 空格` /
/// `带\n换行` ⇒ 各 `Err` 点名「方法名」族与该名字；1200 字符合法 ASCII ⇒ `Ok`（族别数
/// 仍七）。
#[test]
fn verify的x_static名字族() {
    for name in ["open-it", "", "🎯", "带 空格", "带\n换行"] {
        let mut statics = serde_json::Map::new();
        statics.insert(name.to_owned(), serde_json::json!({"x-function": {}}));
        let definition = serde_json::json!({
            "type": "object",
            "x-class": true,
            "x-static": Value::Object(statics),
        });
        let message = class_error("Ship", definition);
        assert!(message.contains("方法名"), "点名族别：{message}");
        assert!(message.contains("ASCII 标识符"), "点名判据：{message}");
    }

    let long = "a".repeat(1200);
    let mut statics = serde_json::Map::new();
    statics.insert(long.clone(), serde_json::json!({"x-function": {}}));
    let definition = serde_json::json!({
        "type": "object",
        "x-class": true,
        "x-static": Value::Object(statics),
    });
    assert_eq!(
        class_verify("Ship", definition),
        Ok(()),
        "超长合法 ASCII 名仍是标识符"
    );
}

/// 异常（AC-6 签名族）：`x-static` 成员的 `params[].name` 非法 ⇒ `Err`（③ 族的参数面）；
/// `owner` 非法 ⇒ `Err`（⑤ 族）；`description` 任意文本 ⇒ `Ok`（自由形状）。
#[test]
fn verify的x_static签名族() {
    let illegal_param = serde_json::json!({
        "type": "object",
        "x-class": true,
        "x-static": {"open": {"x-function": {"params": [{"name": "bad-name"}]}}},
    });
    let message = class_error("Ship", illegal_param);
    assert!(message.contains("参数名"), "点名参数族：{message}");
    assert!(message.contains("bad-name"), "点名非法名：{message}");

    let illegal_owner = serde_json::json!({
        "type": "object",
        "x-class": true,
        "x-static": {"open": {"x-function": {"owner": "not-an-owner"}}},
    });
    let message = class_error("Ship", illegal_owner);
    assert!(message.contains("owner 键"), "点名 owner 族：{message}");

    let free_form = serde_json::json!({
        "type": "object",
        "x-class": true,
        "x-static": {"open": {"x-function": {"description": "随便写的 描述 🎯", "params": [], "returns": {"type": "string"}}}},
    });
    assert_eq!(
        class_verify("Ship", free_form),
        Ok(()),
        "`description` 是自由文本"
    );
}

/// 正向（内部接线的收集面）：`x-class` 条目含 `properties.m` + `x-constructor` +
/// `x-static.{open, default_path}` ⇒ 四个名字全入 ③ 族——逐个把该面弄非法即各报一条，
/// 证明收集面确实覆盖三处。
#[test]
fn methods_of收集面覆盖四名字() {
    let full = serde_json::json!({
        "type": "object",
        "x-class": true,
        "properties": {"m": {"x-function": {}}},
        "x-constructor": {"x-function": {"params": []}},
        "x-static": {"open": {"x-function": {}}, "default_path": {"x-function": {}}},
    });
    assert_eq!(class_verify("Ship", full), Ok(()), "四名字全合法 ⇒ Ok");

    let illegal_method = serde_json::json!({
        "type": "object",
        "x-class": true,
        "properties": {"m-1": {"x-function": {}}},
    });
    assert!(
        class_error("Ship", illegal_method).contains("方法名"),
        "properties 方法名入族"
    );

    let illegal_new_param = serde_json::json!({
        "type": "object",
        "x-class": true,
        "x-constructor": {"x-function": {"params": [{"name": "bad-name"}]}},
    });
    assert!(
        class_error("Ship", illegal_new_param).contains("参数名"),
        "构造器入族（名字固定 new、参数面同判）"
    );

    let illegal_static = serde_json::json!({
        "type": "object",
        "x-class": true,
        "x-static": {"open-it": {"x-function": {}}},
    });
    assert!(
        class_error("Ship", illegal_static).contains("方法名"),
        "x-static 成员名入族"
    );

    let illegal_static_param = serde_json::json!({
        "type": "object",
        "x-class": true,
        "x-static": {"open": {"x-function": {"params": [{"name": "bad-name"}]}}},
    });
    assert!(
        class_error("Ship", illegal_static_param).contains("参数名"),
        "x-static 成员参数入族"
    );
}

/// 异常（超大与非类）：`x-static` 100 个成员 + 1 个非法名 ⇒ 恰报那一个；非类条目带
/// `x-static`（落点非法）⇒ `verify` 零收集、零名字错（不抢先）。
#[test]
fn methods_of超大与非类() {
    let mut statics = serde_json::Map::new();
    for index in 0..100 {
        statics.insert(format!("m{index}"), serde_json::json!({"x-function": {}}));
    }
    statics.insert("bad-name".to_owned(), serde_json::json!({"x-function": {}}));
    let definition = serde_json::json!({
        "type": "object",
        "x-class": true,
        "x-static": Value::Object(statics),
    });
    let message = class_error("Ship", definition);
    assert!(message.contains("bad-name"), "点名那一个非法名：{message}");
    assert!(!message.contains("m0"), "合法成员零误报：{message}");

    let non_class = serde_json::json!({
        "type": "object",
        "x-static": {"open": {"x-function": {}}},
    });
    assert_eq!(
        class_verify("Plain", non_class),
        Ok(()),
        "非类条目的新键整条跳过（落点归 `verify_defs`）"
    );
}

/// 边界（收集面三臂）：空面（无 ctor / 无 `x-static` / `x-static: {}` / `x-class: false`）
/// ⇒ 收集面零新增、`Ok`；1200 字符合法名仍入 ③ 族（其参数面同判即证明该成员被收集到）；
/// `properties` 键与 `x-static` 名同名 ⇒ 两路收集都可见（N-2 文案同时点名两张表）。
#[test]
fn methods_of收集面边界() {
    for definition in [
        serde_json::json!({"type": "object", "x-class": true, "properties": {"run": {"x-function": {}}}}),
        serde_json::json!({"type": "object", "x-class": true, "properties": {"run": {"x-function": {}}}, "x-static": {}}),
        serde_json::json!({
            "type": "object",
            "x-class": false,
            "properties": {"run": {"x-function": {}}},
            "x-static": {"open": {"x-function": {}}},
        }),
    ] {
        assert_eq!(
            class_verify("Ship", definition.clone()),
            Ok(()),
            "空面零新增、非类条目零收集：{definition}"
        );
    }

    let long = "a".repeat(1200);
    let mut statics = serde_json::Map::new();
    statics.insert(
        long.clone(),
        serde_json::json!({"x-function": {"params": [{"name": "bad-name"}]}}),
    );
    let definition = serde_json::json!({
        "type": "object",
        "x-class": true,
        "x-static": Value::Object(statics),
    });
    let message = class_error("Ship", definition);
    assert!(
        message.contains("参数名"),
        "1200 字符合法名仍入 ③ 族（参数面同判）：{message}"
    );
    assert!(message.contains("bad-name"), "点名非法参数：{message}");

    let same_name = serde_json::json!({
        "type": "object",
        "x-class": true,
        "properties": {"open": {"x-function": {}}},
        "x-static": {"open": {"x-function": {}}},
    });
    let message = class_error("Ship", same_name);
    assert!(
        message.contains("$defs.Ship.x-static.open"),
        "两路收集都可见（static 侧 pointer）：{message}"
    );
    assert!(
        message.contains("properties.open"),
        "两路收集都可见（properties 侧键位）：{message}"
    );
}

/// 边界（空面）：`$defs: {}` / 条目无 ctor / 无 `x-static` / `x-static: {}` ⇒ `Ok`；
/// `x-class: "true"`（字符串）条目 ⇒ 不触发三条预留名判据；`properties` / `$defs` 缺省
/// ⇒ `Ok`（投影为零）。
#[test]
fn verify空面与投影为零() {
    for definition in [
        serde_json::json!({"type": "object", "x-class": true, "properties": {}}),
        serde_json::json!({"type": "object", "x-class": true, "x-static": {}}),
        serde_json::json!({"type": "object", "x-class": true}),
    ] {
        assert_eq!(class_verify("Ship", definition), Ok(()), "缺省面应过");
    }

    let string_flag = serde_json::json!({
        "type": "object",
        "x-class": "true",
        "properties": {"new": {"x-function": {}}},
    });
    assert_eq!(
        class_verify("Ship", string_flag),
        Ok(()),
        "字符串 x-class 不算类条目 ⇒ 不触发预留名判据"
    );

    let schema = serde_json::json!({});
    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert_eq!(verify(&contract, &schema), Ok(()), "零投影 ⇒ Ok");
}

/// 异常（AC-6 预留名 N-3 / N-1 / N-2）：`x-static` 名 = `new` ⇒ `Err` 点名保留名与出路；
/// 与 `x-constructor` 并存时仍报该错；`properties` 键 = `new` ⇒ `Err`；两表重名 ⇒ `Err`
/// 点名重名方法与「改名或合并」出路。
#[test]
fn verify类条目三条预留名() {
    let static_new = serde_json::json!({
        "type": "object",
        "x-class": true,
        "x-static": {"new": {"x-function": {}}},
    });
    let message = class_error("Ship", static_new.clone());
    assert!(message.contains("保留名"), "点名保留名：{message}");
    assert!(
        message.contains("x-constructor"),
        "出路指向构造入口：{message}"
    );

    let with_constructor = serde_json::json!({
        "type": "object",
        "x-class": true,
        "x-constructor": {"x-function": {}},
        "x-static": {"new": {"x-function": {}}},
    });
    assert!(
        class_error("Ship", with_constructor).contains("保留名"),
        "构造器在场不豁免 x-static 侧的保留名判据"
    );

    let field_new = serde_json::json!({
        "type": "object",
        "x-class": true,
        "properties": {"new": {"x-function": {}}},
    });
    let message = class_error("Ship", field_new);
    assert!(
        message.contains("properties.new"),
        "点名 properties 侧键位：{message}"
    );
    assert!(message.contains("保留名"), "点名保留名：{message}");

    let data_field_new = serde_json::json!({
        "type": "object",
        "x-class": true,
        "properties": {"new": {"type": "string"}},
    });
    let message = class_error("Ship", data_field_new);
    assert!(
        message.contains("properties.new"),
        "数据字段同名保留名同样拦：{message}"
    );

    let shared = serde_json::json!({
        "type": "object",
        "x-class": true,
        "properties": {"open": {"x-function": {}}},
        "x-static": {"open": {"x-function": {}}},
    });
    let message = class_error("Ship", shared);
    assert!(message.contains("重名"), "点名重名：{message}");
    assert!(
        message.contains("改名或把两者合并"),
        "含可执行出路：{message}"
    );
}

/// 边界（射程边界）：非 `x-class` 条目的 `properties.new`（函数指针字段）⇒ `verify` `Ok`
/// ——条目面判据与模块面判据分立；另一条目的 `x-static.open` 与本条目 `properties.open`
/// ⇒ `Ok`（文件级自洽、零跨元素）。
#[test]
fn verify预留名射程边界() {
    let plain = serde_json::json!({
        "type": "object",
        "properties": {"new": {"x-function": {}}},
    });
    assert_eq!(
        class_verify("Plain", plain),
        Ok(()),
        "非类条目的 properties.new 不触发预留名判据"
    );

    let mut defs = serde_json::Map::new();
    defs.insert(
        "Ship".to_owned(),
        serde_json::json!({"type": "object", "x-class": true, "properties": {"open": {"x-function": {}}}}),
    );
    defs.insert(
        "Other".to_owned(),
        serde_json::json!({"type": "object", "x-class": true, "x-static": {"open": {"x-function": {}}}}),
    );
    let mut properties = serde_json::Map::new();
    for name in ["Ship", "Other"] {
        properties.insert(
            name.to_owned(),
            serde_json::json!({"$ref": format!("#/$defs/{name}")}),
        );
    }
    let schema =
        serde_json::json!({"$defs": Value::Object(defs), "properties": Value::Object(properties)});
    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert_eq!(
        verify(&contract, &schema),
        Ok(()),
        "跨条目的同名不算重名（文件级自洽、零跨元素）"
    );

    let false_flag = serde_json::json!({
        "type": "object",
        "x-class": false,
        "properties": {"new": {"x-function": {}}},
        "x-static": {"open": {"x-function": {}}},
    });
    assert_eq!(
        class_verify("Plain", false_flag.clone()),
        Ok(()),
        "非类条目不触发三条预留名判据"
    );
    let (_, schema) = class_pair("Plain", false_flag);
    assert!(
        defs_error(&schema).contains("$defs.Plain.x-static"),
        "非类条目的新键由落点闸报"
    );
}

/// 正向（D-1 单点持有）：`X_CONSTRUCTOR` / `X_STATIC` 两常量逐字取值；`contract.rs` 内各
/// 恰一处定义；`schema.rs` / 两渲染器内零**带引号字面量**（经常量名引用）。
#[test]
fn x_constructor与x_static常量单点() {
    assert_eq!(X_CONSTRUCTOR, "x-constructor", "构造入口关键字逐字");
    assert_eq!(X_STATIC, "x-static", "静态方法表关键字逐字");

    let contract = include_str!("contract.rs");
    assert_eq!(
        contract.matches("pub(crate) const X_CONSTRUCTOR").count(),
        1,
        "`X_CONSTRUCTOR` 单点定义"
    );
    assert_eq!(
        contract.matches("pub(crate) const X_STATIC").count(),
        1,
        "`X_STATIC` 单点定义"
    );

    for (label, source) in [
        ("schema.rs", include_str!("schema.rs")),
        ("emit/rust.rs", include_str!("emit/rust.rs")),
        ("emit/ts.rs", include_str!("emit/ts.rs")),
    ] {
        for literal in ["\"x-constructor\"", "\"x-static\""] {
            assert!(
                !source.contains(literal),
                "{label} 内零散落字面量 {literal}（经常量名引用）"
            );
        }
    }
}

/// 异常（近形键）：`$defs` 条目顶层写 `x-construct` / `x-Statics` / `x_constructor` ⇒ 不命中
/// 新键（`x-constructor` / `x-static`）的落点判据与形态判据，但**仍被条目层封闭允许集拒收**
/// ——判定是 allowlist 而非黑名单，近形写法的归宿是「未归类的表外键」，不是放行。
#[test]
fn 近形键不误判() {
    for key in ["x-construct", "x-Statics", "x_constructor"] {
        let mut definition = serde_json::Map::new();
        definition.insert("type".to_owned(), serde_json::json!("object"));
        definition.insert(key.to_owned(), serde_json::json!({"params": []}));
        let definition = Value::Object(definition);
        assert_eq!(
            class_verify("Plain", definition.clone()),
            Ok(()),
            "近形键 `{key}` 不被当新键（落点闸不误判）"
        );
        let (_, schema) = class_pair("Plain", definition);
        let message = defs_error(&schema);
        assert!(
            message.contains(&format!("$defs.Plain.{key}")),
            "近形键 `{key}` ⇒ 条目层封闭允许集点名该键：{message}"
        );
        assert!(
            message.contains("未归类"),
            "近形键 `{key}` 归「未归类」措辞（不是新键族、也不是黑名单放行）：{message}"
        );
    }
}

/// 异常（AC-4 文案面）：定形族别串 `x-function 落点` + `JSON pointer` + 「封闭四处」+
/// 四条 pointer 形态 + 出路「去掉标记层，或把该形状提升为具名 `$defs` 条目」。
#[test]
fn x_function_position_error文案面() {
    let definition = serde_json::json!({
        "type": "object",
        "properties": {"m": {"x-function": {"params": [{"name": "xs", "schema": {"type": "array", "items": {"x-function": {}}}}]}}},
    });
    let message = class_error("Widget", definition);
    assert!(message.contains("x-function 落点"), "定形族别串：{message}");
    assert!(message.contains("JSON pointer"), "点名 pointer：{message}");
    for pointer_form in [
        "properties.<k>",
        "$defs.<T>.properties.<k>",
        "x-constructor",
        "x-static.<名>",
    ] {
        assert!(
            message.contains(pointer_form),
            "四条 pointer 形态在内（缺 `{pointer_form}`）：{message}"
        );
    }
    assert!(
        message.contains("去掉标记层，或把该形状提升为具名 `$defs` 条目"),
        "含可执行出路：{message}"
    );
}

/// 边界（四种 pointer 形态可读）：`properties.<k>` / `$defs.<T>.properties.<k>` /
/// `$defs.<T>.x-constructor` / `$defs.<T>.x-static.<名>` 各产出可读 pointer（数组下标
/// `[0]` 形态亦在案）；全部经 `verify` 的错误文案观测（私有函数零直调、零新增导出）。
#[test]
fn x_function_position_error四种pointer形态() {
    let cases = [
        (
            "properties.<k>",
            "properties.run.params[0].schema",
            serde_json::json!({"properties": {"run": {"x-function": {"params": [{"name": "p", "schema": {"x-function": {}}}]}}}}),
            false,
        ),
        (
            "$defs.<T>.properties.<k>",
            "$defs.Widget.properties.m.x-function.params[0].schema",
            serde_json::json!({"type": "object", "properties": {"m": {"x-function": {"params": [{"name": "p", "schema": {"x-function": {}}}]}}}}),
            true,
        ),
        (
            "$defs.<T>.x-constructor",
            "$defs.Widget.x-constructor.x-function.params[0].schema",
            serde_json::json!({"type": "object", "x-class": true, "x-constructor": {"x-function": {"params": [{"name": "p", "schema": {"x-function": {}}}]}}}),
            true,
        ),
        (
            "$defs.<T>.x-static.<名>",
            "$defs.Widget.x-static.open.x-function.params[0].schema",
            serde_json::json!({"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"params": [{"name": "p", "schema": {"x-function": {}}}]}}}}),
            true,
        ),
    ];
    for (label, pointer, definition, single) in cases {
        let message = if single {
            class_error("Widget", definition)
        } else {
            let contract = Contract::from_schema(FQN, FILE, &definition);
            verify_error(&contract, &definition)
        };
        assert!(
            message.contains(pointer),
            "{label} ⇒ pointer 可读（期望 `{pointer}`）：{message}"
        );
        assert!(
            message.contains("[0]"),
            "{label} ⇒ 数组下标形态在案：{message}"
        );
    }
}

// ---------------------------------------------------------------------------
// 注记集切片与透传条目谓词（C1 / AC3 / AC7）：单一真值来源
// ---------------------------------------------------------------------------

/// 正常（AC3 注记集五项）：`ANNOTATION_KEYS` 五项逐个真——注记不携带断言，故既进两张
/// 允许集、又能与透传的 `$ref` 并存。
#[test]
fn is_annotation_key五项为真() {
    use super::contract::{is_annotation_key, ANNOTATION_KEYS};

    assert_eq!(
        ANNOTATION_KEYS.len(),
        5,
        "注记集恰五项（多一项即第二份允许集）：{ANNOTATION_KEYS:?}"
    );
    for key in ["description", "$comment", "title", "examples", "x-common"] {
        assert!(is_annotation_key(key), "注记键 `{key}` 应判真");
    }
}

/// 边界（AC3 表外键逐项假）：结构键 / 值位专属键 / 空串 / 大小写不同的近形键逐个假
/// （判据是精确比较，零归一）。
#[test]
fn is_annotation_key表外键为假() {
    use super::contract::is_annotation_key;

    for key in [
        "type",
        "properties",
        "oneOf",
        "anyOf",
        "default",
        "minimum",
        "x-class",
        "x-constructor",
        "x-static",
        "items",
        "additionalProperties",
        "$ref",
        "",
        "Description",
        "description ",
        "x_common",
    ] {
        assert!(!is_annotation_key(key), "表外键 `{key}` 应判假");
    }
}

/// 正常（AC3 真臂）：单键外部 `$ref`、`$ref` + 五注记逐个、五注记并存 ⇒ 全 `true`。
#[test]
fn is_reexport_entry真臂() {
    use super::contract::is_reexport_entry;

    let reference = "../Core/Agent.schema.json#/$defs/AgentInput";
    for definition in [
        serde_json::json!({"$ref": reference}),
        serde_json::json!({"$ref": reference, "description": "透传说明"}),
        serde_json::json!({"$ref": reference, "$comment": "写者注"}),
        serde_json::json!({"$ref": reference, "title": "AgentInput"}),
        serde_json::json!({"$ref": reference, "examples": [{"input": "x"}]}),
        serde_json::json!({"$ref": reference, "x-common": {"note": "自由注记"}}),
        serde_json::json!({
            "$ref": reference,
            "description": "透传说明",
            "$comment": "写者注",
            "title": "AgentInput",
            "examples": [1],
            "x-common": {"note": "自由注记"}
        }),
    ] {
        assert!(
            is_reexport_entry(&definition),
            "含 `$ref` ∧ 其余键 ⊆ 注记集 ⇒ 透传条目：{definition}"
        );
    }
}

/// 边界（AC3 值类型不参与）：`{"$ref": null}` / `{"$ref": 0}` / `{"$ref": true}` ⇒ 仍 `true`
/// ——本谓词只答「透传还是本地定义」，名字合法性归写闸（D-l）。
#[test]
fn is_reexport_entry不看值类型() {
    use super::contract::is_reexport_entry;

    for definition in [
        serde_json::json!({"$ref": null}),
        serde_json::json!({"$ref": 0}),
        serde_json::json!({"$ref": true}),
        serde_json::json!({"$ref": ["#/$defs/A"]}),
    ] {
        assert!(
            is_reexport_entry(&definition),
            "分类不看值类型（`{definition}`）"
        );
    }
}

/// 异常（AC3 结构键假臂）：`$ref` + 任一结构关键字 ⇒ `false`——该形态不构成透传条目，
/// 且在装载期由 G3 拒（两处判据各自成立、不互相代替）。
#[test]
fn is_reexport_entry结构键为假() {
    use super::contract::is_reexport_entry;

    let reference = "../Core/Agent.schema.json#/$defs/AgentInput";
    for (key, value) in [
        ("type", serde_json::json!("object")),
        ("properties", serde_json::json!({})),
        ("oneOf", serde_json::json!([{"const": "a"}])),
        ("default", serde_json::json!({})),
        ("minimum", serde_json::json!(0)),
        ("x-class", serde_json::json!(true)),
        ("items", serde_json::json!({"type": "string"})),
    ] {
        let mut definition = serde_json::Map::new();
        definition.insert("$ref".to_owned(), serde_json::json!(reference));
        definition.insert(key.to_owned(), value);
        let definition = Value::Object(definition);
        assert!(
            !is_reexport_entry(&definition),
            "`$ref` + 结构键 `{key}` 不是透传条目：{definition}"
        );
    }
}

/// 边界（AC3 非对象与无 `$ref`）：`""` / `1` / `[]` / `null` / `{}` / 无 `$ref` 的定义 ⇒ `false`
/// （非对象与 `local_defs` 的「按本地定义放行」口径相容）。
#[test]
fn is_reexport_entry非对象与无ref为假() {
    use super::contract::is_reexport_entry;

    for definition in [
        serde_json::json!(""),
        serde_json::json!(1),
        serde_json::json!([]),
        Value::Null,
        serde_json::json!({}),
        serde_json::json!({"type": "object"}),
        serde_json::json!({"properties": {}}),
        serde_json::json!({"description": "只有注记、没有 `$ref`"}),
    ] {
        assert!(
            !is_reexport_entry(&definition),
            "非对象 / 无 `$ref` 都不是透传条目：{definition}"
        );
    }
}

/// 表驱动（AC3 / C1）：`Contract::from_schema` 的 `types` / `reexports` 二分改读同一谓词——
/// `$ref` + `description` ⇒ `types` 零且 `reexports` 有它；纯外部 `$ref` ⇒ `reexports`；
/// 带 `properties` 的定义 ⇒ `types`（既有「纯 alias 二分」三臂逐字保留）。
#[test]
fn from_schema按透传条目二分() {
    let target = "App.Demo.Input";
    let prefix = super::paths::ref_relative(FQN, target);
    let leaf = super::paths::leaf_name(target);
    let reference = format!("{prefix}{leaf}.schema.json#/$defs/AgentInput");
    let schema = serde_json::json!({
        "$defs": {
            "AgentInput": {"$ref": reference},
            "Annotated": {"$ref": reference, "description": "带注记的透传"},
            "Widget": {"type": "object", "properties": {}}
        }
    });

    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert_eq!(
        contract.reexports.get("AgentInput").and_then(Value::as_str),
        Some(target),
        "纯外部 `$ref` ⇒ `reexports`（值 = 目标 FQN）"
    );
    assert_eq!(
        contract.reexports.get("Annotated").and_then(Value::as_str),
        Some(target),
        "`$ref` + 注记 ⇒ 仍归 `reexports`（注记不改变归类）"
    );
    assert!(
        !contract.types.contains_key("Annotated"),
        "注记 + `$ref` 的条目 MUST NOT 掉回 `types`：{:?}",
        contract.types.keys().collect::<Vec<_>>()
    );
    assert!(
        contract.types.contains_key("Widget"),
        "带 `properties` 的定义归 `types`"
    );
    assert_eq!(contract.reexports.len(), 2, "透传恰两条");
    assert_eq!(contract.types.len(), 1, "自有定义恰一条");
}

/// 边界（AC3 / C1）：本地 `#/$defs/<名>` 条目 ⇒ 两表皆无（`reexport_target` 的第二道门槛
/// 逐字不变——本地 `$ref` 不是透传，也不构成自有定义）。
#[test]
fn from_schema本地别名不入两表() {
    let schema = serde_json::json!({
        "$defs": {
            "Local": {"$ref": "#/$defs/Widget"},
            "Widget": {"type": "object", "properties": {}}
        }
    });
    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert!(
        !contract.types.contains_key("Local"),
        "本地别名不是自有定义（`types` 只收非透传条目）"
    );
    assert!(
        !contract.reexports.contains_key("Local"),
        "本地别名不是透传（第二道门槛：目标反查不出外部 FQN）"
    );
    assert!(
        contract.types.contains_key("Widget"),
        "同文件的真实定义仍在"
    );
}

/// 边界（AC3 退化输入）：`$defs {}` / 缺 `$defs` ⇒ 三表空；条目为标量 / 数组 ⇒ 零 panic 且
/// 按「非透传条目」落 `types`（分类不看值形态，装载期另有对象闸）。
#[test]
fn from_schema退化输入() {
    for schema in [
        serde_json::json!({"$defs": {}, "properties": {}}),
        serde_json::json!({"properties": {}}),
    ] {
        let contract = Contract::from_schema(FQN, FILE, &schema);
        assert!(contract.ops.is_empty(), "零 op：{schema}");
        assert!(contract.types.is_empty(), "零类型：{schema}");
        assert!(contract.reexports.is_empty(), "零透传：{schema}");
    }

    let odd = serde_json::json!({"$defs": {"Scalar": "x", "List": [1, 2]}, "properties": {}});
    let contract = Contract::from_schema(FQN, FILE, &odd);
    assert_eq!(
        contract.types.len(),
        2,
        "非对象条目按非透传条目放行（零 panic）"
    );
    assert!(contract.reexports.is_empty(), "非对象条目不是透传条目");
}

/// 正向（统一导出模型）：`classes` 收**全部** x-class（顶层内联 + `$defs`）；
/// `public_surface` 按 `properties` 键分类（`$ref` 目标是否 x-class 决定 Class / Type），
/// `public_classes` 恰为 Class 一类的导出名。
#[test]
fn from_schema收全部xclass与公共导出面() {
    let schema = serde_json::json!({
        "$defs": {
            "ElementKind": {"type": "object", "x-class": true, "properties": {}},
            "ElementKindValue": {"oneOf": [{"const": "package"}]},
            "Widget": {"type": "object", "properties": {}}
        },
        "properties": {
            "ElementKind": {"$ref": "#/$defs/ElementKind"},
            "ElementKindValue": {"$ref": "#/$defs/ElementKindValue"},
            "Widget": {"$ref": "#/$defs/Widget"},
            "InlineKind": {"type": "object", "x-class": true, "properties": {}},
            "run": {"x-function": {"params": [], "returns": {"type": "string"}}}
        }
    });
    let contract = Contract::from_schema(FQN, FILE, &schema);

    assert_eq!(
        contract
            .classes
            .keys()
            .map(String::as_str)
            .collect::<Vec<&str>>(),
        ["InlineKind", "ElementKind"],
        "classes = 全部 x-class（`$defs` + 顶层内联；Map 按键序）"
    );
    assert_eq!(
        contract.public_surface.get("ElementKind"),
        Some(&ExportKind::Class),
        "`$ref` 指向 `$defs` x-class ⇒ Class"
    );
    assert_eq!(
        contract.public_surface.get("InlineKind"),
        Some(&ExportKind::Class),
        "顶层内联 x-class ⇒ Class"
    );
    assert_eq!(
        contract.public_surface.get("ElementKindValue"),
        Some(&ExportKind::Type),
        "`$ref` 指向非 x-class ⇒ Type"
    );
    assert_eq!(
        contract.public_surface.get("Widget"),
        Some(&ExportKind::Type),
        "纯数据 `$defs` ⇒ Type"
    );
    assert_eq!(
        contract.public_surface.get("run"),
        Some(&ExportKind::Function),
        "`x-function` ⇒ Function"
    );
    assert_eq!(
        contract
            .public_classes
            .iter()
            .cloned()
            .collect::<Vec<String>>(),
        ["ElementKind", "InlineKind"],
        "public_classes 只收 Class 一类"
    );
    assert!(
        contract.types.contains_key("ElementKind"),
        "`$defs` 自有定义面不变（x-class 仍在 types 里）"
    );
}

/// 边界：无 x-class 的契约 ⇒ `classes` / `public_classes` 为空；纯 `$defs` 只产生
/// `ExportKind::Type`（class 判定不误伤数据形状）。
#[test]
fn from_schema无class时公共导出面纯类型() {
    let schema = serde_json::json!({
        "$defs": {"Widget": {"type": "object", "properties": {}}},
        "properties": {"Widget": {"$ref": "#/$defs/Widget"}}
    });
    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert!(contract.classes.is_empty(), "零 x-class");
    assert!(contract.public_classes.is_empty(), "零公共 class");
    assert_eq!(
        contract.public_surface.get("Widget"),
        Some(&ExportKind::Type),
        "数据形状只归 Type"
    );
}

/// 边界（内部定义）：`$defs` 里的 x-class 未在 `properties` 导出 ⇒ **内部 class**——
/// `classes` 收录（生成器仍产 struct + trait），`public_surface` / `public_classes` 不收录
/// （不可作关系名、不跑公共实现检查）。
#[test]
fn from_schema内部class不进公共面() {
    let schema = serde_json::json!({
        "$defs": {
            "Hidden": {"type": "object", "x-class": true, "properties": {}},
        },
        "properties": {}
    });
    let contract = Contract::from_schema(FQN, FILE, &schema);
    assert!(
        contract.classes.contains_key("Hidden"),
        "内部 class 仍在 `classes`（生成器可用）"
    );
    assert!(
        contract.types.contains_key("Hidden"),
        "内部 class 仍进 `$defs` 形状库"
    );
    assert!(contract.public_surface.is_empty(), "未导出 ⇒ 公共面空");
    assert!(contract.public_classes.is_empty(), "未导出 ⇒ 非公共 class");
}

/// 正常（AC7 常量单点，源码锚）：`ANNOTATION_KEYS` 定义恰 1 处、`is_annotation_key` 是切片的
/// 唯一读者、别处不另抄一份注记字面量表。
#[test]
fn 注记集常量单点() {
    let contract = include_str!("contract.rs");
    assert_eq!(
        contract.matches("const ANNOTATION_KEYS").count(),
        1,
        "注记集切片全仓唯一定义"
    );
    assert_eq!(
        contract.matches("fn is_annotation_key").count(),
        1,
        "注记键判据唯一定义"
    );
    assert_eq!(
        contract.matches("ANNOTATION_KEYS.contains").count(),
        1,
        "`is_annotation_key` 是切片的唯一读者"
    );

    for (name, source) in [
        ("schema.rs", include_str!("schema.rs")),
        ("check.rs", include_str!("check.rs")),
        ("../dto.rs", include_str!("../dto.rs")),
        ("emit/mod.rs", include_str!("emit/mod.rs")),
        ("mod.rs", include_str!("mod.rs")),
    ] {
        assert!(
            !source.contains("[\"description\", \"$comment\""),
            "{name} MUST NOT 另抄一份注记字面量表（单点持有）"
        );
    }
    assert_eq!(
        super::contract::ANNOTATION_KEYS,
        ["description", "$comment", "title", "examples", "x-common"],
        "五项内容与声明序逐字不变"
    );
}

// ---------------------------------------------------------------------------
// 本变更（AC-1 回归锚）：`is_identifier` 判据与共用面零改动
// ---------------------------------------------------------------------------

/// 回归（契约 op）：`is_identifier` 的接口面描述所述行为复跑——`[A-Za-z_][A-Za-z0-9_]*`
/// 全串匹配（`"abc"` / `"_x1"` 真；`""` / `"1a"` / `"a-b"` / 非 ASCII 假），且
/// `properties` / `$defs` 键、操作名、参数名、`owner`、`$ref` 末段名共用这同一条实现。
#[test]
fn is_identifier判据与共用面回归() {
    use super::contract::is_identifier;

    for valid in ["abc", "_x1", "A", "_", "ApiV1"] {
        assert!(is_identifier(valid), "合法标识符：{valid}");
    }
    for invalid in ["", "1a", "a-b", "a.b", "a b", "Ａ", "🎯", "a\n"] {
        assert!(!is_identifier(invalid), "非法标识符：{invalid:?}");
    }

    let source = include_str!("contract.rs");
    assert_eq!(
        source.matches("pub fn is_identifier(").count(),
        1,
        "判据单点（`pub fn is_identifier` 恰一处）"
    );
    let shared = [
        ("properties", "`properties` 键"),
        ("$defs", "`$defs` 键"),
        ("owner", "`owner`"),
        ("op", "操作名"),
        ("param", "参数名"),
    ];
    for (needle, face) in shared {
        assert!(source.contains(needle), "共用面在案：{face}（{needle}）");
    }
    assert!(
        source.matches("is_identifier(").count() > 3,
        "多处共用同一条实现（MUST NOT 第二份字符集判据）"
    );
}

// ---------------------------------------------------------------------------
// op reexport 单点判据与投影（DD6 / DD8 / AC-3）
// ---------------------------------------------------------------------------

/// 正向（AC-3 / DD6）：`op_reexport_fragment` 字符串层单点——合法串 → `Some(<op>)`；
/// 非 `.schema.json` 收尾 / fragment 不是 `#/properties/` / `<op>` 空 / 含 `/` / 非
/// `is_identifier`（含非 ASCII）⇒ `None`；超长 ASCII 标识符仍成立。
#[test]
fn op_reexport_fragment字符串层单点() {
    let valid = "./Orchestration/Ask.schema.json#/properties/validate";
    assert_eq!(
        super::contract::op_reexport_fragment(valid),
        Some("validate"),
        "合法 op 指针 → fragment 末段"
    );
    for (label, reference) in [
        ("非 `.schema.json` 收尾", "./Ask.md#/properties/validate"),
        (
            "fragment 不是 `#/properties/`",
            "./Ask.schema.json#/$defs/Validate",
        ),
        ("空 `<op>`", "./Ask.schema.json#/properties/"),
        ("`<op>` 含 `/`", "./Ask.schema.json#/properties/validate/x"),
        (
            "非 `is_identifier`",
            "./Ask.schema.json#/properties/1nvalid",
        ),
        ("非 ASCII", "./Ask.schema.json#/properties/验证"),
        ("本地 fragment（文件部分为空）", "#/properties/validate"),
    ] {
        assert_eq!(
            super::contract::op_reexport_fragment(reference),
            None,
            "{label} ⇒ None：{reference}"
        );
    }
    let long_op = "a".repeat(1200);
    let long = format!("./Ask.schema.json#/properties/{long_op}");
    assert_eq!(
        super::contract::op_reexport_fragment(&long),
        Some(long_op.as_str()),
        "超长 ASCII 标识符仍成立（不设长度上限）"
    );
}

/// 边界（AC-3 / DD6）：`is_op_reexport` 对象层单点——恰一键 `$ref` 且串过 fragment ⇒
/// `true`；`$ref` + 兄弟键 / 空对象 / 数组 / `x-function` 对象 / `$ref` 非字符串 ⇒ `false`。
#[test]
fn is_op_reexport对象层单点() {
    let ok = serde_json::json!({"$ref": "./Orchestration/Ask.schema.json#/properties/validate"});
    assert!(
        super::contract::is_op_reexport(&ok),
        "恰一键 `$ref` 且串过 fragment ⇒ true"
    );
    let cases = [
        (
            "`$ref` + 兄弟键",
            serde_json::json!({"$ref": "./Ask.schema.json#/properties/validate", "description": "别名"}),
        ),
        ("空对象", serde_json::json!({})),
        (
            "数组",
            serde_json::json!(["./Ask.schema.json#/properties/validate"]),
        ),
        ("`x-function` 对象", serde_json::json!({"x-function": {}})),
        ("`$ref` 非字符串", serde_json::json!({"$ref": 42})),
        (
            "`$ref` 为本地 `$defs`",
            serde_json::json!({"$ref": "#/$defs/T"}),
        ),
    ];
    for (label, value) in cases {
        assert!(
            !super::contract::is_op_reexport(&value),
            "{label} ⇒ false：{value}"
        );
    }
}

/// 正向（AC-3 / DD8）：`properties.ask_validate` 的外部 op 指针进 `op_reexports`
/// （目标 FQN + 目标 op）、`public_surface` 为 `Function`、`ops` 尾含
/// `ContractOp { signature: {}, reexport: Some(..) }`；`x-function` 键支 `reexport == None`。
#[test]
fn from_schema的op指针分流() {
    let fqn = "App.Backend.Core.Orchestration";
    let schema = serde_json::json!({
        "$defs": {},
        "properties": {
            "run": {"x-function": {"params": [], "returns": {"type": "string"}}},
            "ask_validate": {"$ref": "./Orchestration/Ask.schema.json#/properties/validate"}
        }
    });
    let contract = Contract::from_schema(fqn, FILE, &schema);
    let reexport = contract
        .op_reexports
        .get("ask_validate")
        .expect("op reexport 入 `op_reexports`");
    assert_eq!(
        reexport.target_fqn, "App.Backend.Core.Orchestration.Ask",
        "目标元素 FQN 由相对前缀反查"
    );
    assert_eq!(reexport.op, "validate", "目标 op 名取 fragment 末段");
    assert_eq!(
        contract.public_surface.get("ask_validate"),
        Some(&ExportKind::Function),
        "op reexport 的导出类别为 Function"
    );
    let op = contract
        .ops
        .iter()
        .find(|op| op.id == "ask_validate")
        .expect("op reexport 键进 `ops`");
    assert_eq!(op.line, 0, "schema 无行号 ⇒ 位置未知");
    assert_eq!(
        op.signature,
        serde_json::json!({}),
        "reexport op 的签名恒 `{{}}`"
    );
    assert_eq!(
        op.reexport.as_ref(),
        Some(reexport),
        "载荷即 `op_reexports` 的值"
    );

    let run = contract
        .ops
        .iter()
        .find(|op| op.id == "run")
        .expect("x-function 键照常入 `ops`");
    assert_eq!(run.reexport, None, "`x-function` 支 `reexport == None`");
}

/// 异常（AC-3 / DD8）：op 指针前缀解不出目标元素 FQN ⇒ 该键跳过（不进 `op_reexports`
/// / 不进 `ops` / 不进 `public_surface`、零 panic，与透传分支同口径）。
#[test]
fn from_schema的op指针反查失败即跳过() {
    let fqn = "App.Backend.Core.Orchestration";
    let schema = serde_json::json!({
        "$defs": {},
        "properties": {
            "ask_validate": {
                "$ref": "../../../../Outside/Ask.schema.json#/properties/validate"
            },
            "keep": {"x-function": {"params": [], "returns": {"type": "string"}}}
        }
    });
    let contract = Contract::from_schema(fqn, FILE, &schema);
    assert!(
        contract.op_reexports.is_empty(),
        "前缀解不出目标 FQN ⇒ 不进 `op_reexports`：{:?}",
        contract.op_reexports
    );
    assert!(
        contract.ops.iter().all(|op| op.id != "ask_validate"),
        "不进 `ops`：{:?}",
        contract.ops.iter().map(|op| &op.id).collect::<Vec<_>>()
    );
    assert!(
        !contract.public_surface.contains_key("ask_validate"),
        "不进 `public_surface`"
    );
    assert_eq!(contract.ops.len(), 1, "其余投影不受影响（`keep` 在案）");
}

/// 边界（AC-3 / DD8）：链式 op reexport 只记一跳——A 的 `properties.x` 指向 B 的 op、
/// B 的 `properties.y` 指向 C 的 op ⇒ A 的 `op_reexports["x"].target_fqn == B`（直接目标，
/// 不是 C），`signature == {}` 走 `verify` 空转不崩。
#[test]
fn 链式op_reexport只记一跳() {
    let schema = serde_json::json!({
        "$defs": {},
        "properties": {
            "x": {"$ref": "./Orchestration/Ask.schema.json#/properties/y"}
        }
    });
    let contract = Contract::from_schema("App.Backend.Core.Orchestration", FILE, &schema);
    assert_eq!(
        contract
            .op_reexports
            .get("x")
            .map(|r| r.target_fqn.as_str()),
        Some("App.Backend.Core.Orchestration.Ask"),
        "只记直接目标（一跳），不穿透到 C"
    );
    assert_eq!(
        contract.op_reexports.get("x").map(|r| r.op.as_str()),
        Some("y"),
        "目标 op 名逐字"
    );
    assert!(
        verify(&contract, &schema).is_ok(),
        "`signature == {{}}` 的 reexport op 走双向 gate 空转不崩"
    );
}

/// 边界（AC-3 / DD6）：op reexport 键不进 `verify_companions` 的已声明类型名集合——
/// 别名恰为 PascalCase（`AskValidate`）时伴生名 `AskValidate` 不与之撞名；反过来，
/// 同名**本地类型**仍照常撞名（反证：排除只针对 op reexport 键）。
#[test]
fn verify_companions不把op_reexport键当已声明类型名() {
    let fqn = "App.Backend.Core.Orchestration";
    let schema = serde_json::json!({
        "$defs": {},
        "properties": {
            "AskValidate": {"$ref": "./Orchestration/Ask.schema.json#/properties/validate"}
        }
    });
    let contract = Contract::from_schema(fqn, FILE, &schema);
    assert!(
        super::naming::verify_companions(&contract, &schema).is_ok(),
        "op reexport 键不当已声明类型名（伴生名不与之撞）"
    );

    let collided = serde_json::json!({
        "$defs": {"AskValidate": {"type": "object", "properties": {}}},
        "properties": {
            "AskValidate": {"$ref": "#/$defs/AskValidate"},
            "ask_validate": {"x-function": {"params": [], "returns": {"type": "string"}}}
        }
    });
    let collided_contract = Contract::from_schema(fqn, FILE, &collided);
    let message = match super::naming::verify_companions(&collided_contract, &collided) {
        Ok(()) => panic!("期望伴生名撞名报错，实际 Ok"),
        Err(ApiError::Contract(message)) => message,
        Err(other) => panic!("期望 ApiError::Contract，实际：{other:?}"),
    };
    assert!(
        message.contains("伴生名 `AskValidate`"),
        "同名本地类型仍照常撞伴生名（反证）：{message}"
    );
}

// ---------------------------------------------------------------------------
// `ContractOp.signature` 透传 `throw`（AC-5 / AC-7）
// ---------------------------------------------------------------------------

/// 新增（AC-5 / AC-7）：`Contract::from_schema` 解包 `x-function` 时 `throw` 原样保留
/// （`description` 仍被丢弃）；无 `throw` 的 op 无该键；`signature_of` 可消费（短形
/// `result<T, E>`）；`verify_companions` 等零改动。
#[test]
fn ContractOp签名透传throw() {
    use crate::api::extract::signature_of;

    let contract = parse(
        &mirrored_schema_text(
            FQN,
            "",
            concat!(
                r#""load": { "x-function": { "description": "读", "params": [], "#,
                r#""returns": {"type": "integer"}, "throw": {"type": "string"} } }, "#,
                r#""plain": { "x-function": { "params": [], "returns": {"type": "integer"} } }"#,
            ),
        ),
        FQN,
        FILE,
    );

    let load = contract
        .ops
        .iter()
        .find(|op| op.id == "load")
        .expect("op `load` 在案");
    assert_eq!(
        load.signature["throw"],
        serde_json::json!({"type": "string"}),
        "`throw` 原样保留在 `ContractOp.signature`：{:?}",
        load.signature
    );
    assert!(
        load.signature.get("description").is_none(),
        "`description` 仍被丢弃：{:?}",
        load.signature
    );
    assert_eq!(
        signature_of(&load.signature),
        "fn() -> result<int, String>",
        "`signature_of` 可消费透传的 `throw`（短形 `result<T, E>`）"
    );

    let plain = contract
        .ops
        .iter()
        .find(|op| op.id == "plain")
        .expect("op `plain` 在案");
    assert!(
        plain.signature.get("throw").is_none(),
        "无 `throw` 的 op 无该键：{:?}",
        plain.signature
    );
    assert_eq!(
        signature_of(&plain.signature),
        "fn() -> int",
        "无 `throw` 的 op 出原形"
    );
}
