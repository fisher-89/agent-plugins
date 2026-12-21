//! `api::emit::ts`（`.i.ts` 渲染）的单元测试：七种协议映射（`object` →
//! `export interface`、封闭枚举 → 字面量联合、`x-class` → `interface` +
//! 降级注释、标量 → 别名（不记 degraded）、`oneOf` / `anyOf` → union、`x-function` →
//! `(…) => R` / `Promise<R>`、非 `required` → `{field}?: T`、显式 null → `T | null`
//! 至多一次、数组元素位 → `(T | null)[]`）、透传 `export type { … } from`、
//! 头注释、ambient-free 与无品牌类型、幂等与格式化器不动点（一律单引号）。
//!
//! 本变更相关：封闭词表的唯一形态是字面量联合（`enum` 关键字 / `as const` / 逐值 JSDoc
//! 全部退役）、字段名原样不派生、第五参解析表在 TS 侧结构上不用。
//!
//! 零 mock：手写接口定义 JSON 经 `Contract::from_schema` 投影；`paths::ts_import_specifier`
//! 真实调用；本文件零 `eprintln!`（警告单点在 `emit/mod.rs`）——以源码自证表达。

use std::collections::BTreeMap;

use serde_json::Value;

use crate::api::contract::Contract;

use crate::api::mod_test::{
    empty_schema, generated_body, mirrored_schema_text, op_schema, prepare, reexport_def,
};

use super::ts::{render, ts_comment_text, ts_string_literal};
use super::{EmitTarget, ModuleRef};
use crate::api::paths::{self, EntryForm};
use crate::api::ApiMeta;

/// 契约文件（repo 相对 POSIX）。
const FILE: &str = ".dev-team/architecture/models/Backend/Infra/App.Backend.Infra.ArchiRuntime.md";

/// 元素 FQN。
const FQN: &str = "App.Backend.Infra.ArchiRuntime";

/// 载元（真实值；`tool_version` 取编译期常量）。
fn meta() -> ApiMeta {
    crate::api::meta()
}

/// 解析 + 投影（共用 `emit/mod_test` 的夹具投影，失败即断言失败）。
fn prepare_local(source: &str) -> (Contract, Value) {
    prepare(source, FQN, FILE)
}

/// 空解析表：本文件全部用例都在单元素内渲染（零跨元素 `$ref` 的 facet 递归）。
fn no_schemas() -> BTreeMap<String, Value> {
    BTreeMap::new()
}

/// 渲染（目录形态的 root；失败即断言失败）。
///
/// 「空 scope」由**入参**表达（D46）：空查表 + 目录形态的 `EmitTarget`。
fn render_source(source: &str) -> String {
    let (contract, schema) = prepare_local(source);
    render(&contract, &schema, &meta(), &empty_scope(), &no_schemas())
}

/// 空 scope 的 `EmitTarget`（空查表 + 目录形态；D46 的退化形态由入参表达）。
fn empty_scope() -> EmitTarget {
    EmitTarget {
        kind: crate::api::paths::GeneratedKind::TypeScript,
        form: EntryForm::SubdirModule,
        is_public: true,
        modules: BTreeMap::new(),
    }
}

/// 目标元素的入口夹具（产品侧由 `render_all` 从元素表经 `generation_entry` 取得）。
const INPUT_ENTRY: &str = "views/agent/input.ts";
const BLOCKS_ENTRY: &str = "views/agent/agent-blocks.ts";

/// 渲染装置（机械随动，D40 / D41）：把「来源入口 + 目标入口派生出的 specifier」装成
/// [`EmitTarget`]，查表在此**显式**给出——渲染器零路径派生、零 FQN 派生，故值只能由调用方
/// （本装置即调用方姿态）提供。
///
/// 这是**测试姿态**：产品侧的 specifier 由 `render_all` 经
/// `paths::ts_import_specifier(来源入口, 目标入口)` 算齐。
fn render_root(contract: &Contract, schema: &Value, meta: &ApiMeta, source_entry: &str) -> String {
    render(
        contract,
        schema,
        meta,
        &render_root_target_for(contract, source_entry),
        &no_schemas(),
    )
}

/// 渲染装置的目标构造面（同一查表口径；供「入参表达空 scope」的用例直接取 `EmitTarget`）。
fn render_root_target_for(contract: &Contract, source_entry: &str) -> EmitTarget {
    // 目标 FQN → 目标入口：产品侧由 `render_all` 从元素表取得，本装置用同形表复刻
    let targets = [
        ("App.Frontend.Components.Agent.Input", INPUT_ENTRY),
        ("App.Frontend.Components.Agent.AgentBlocks", BLOCKS_ENTRY),
    ];
    let mut modules = BTreeMap::new();
    for target in contract.reexports.values() {
        let Some(fqn) = target.as_str() else {
            continue;
        };
        let Some((_, target_entry)) = targets
            .iter()
            .find(|(candidate, _)| *candidate == fqn)
            .copied()
        else {
            continue;
        };
        modules.insert(
            fqn.to_owned(),
            ModuleRef {
                module_path: String::new(),
                ts_specifier: paths::ts_import_specifier(source_entry, target_entry),
                is_public: true,
            },
        );
    }
    EmitTarget {
        kind: crate::api::paths::GeneratedKind::TypeScript,
        form: EntryForm::SubdirModule,
        is_public: true,
        modules,
    }
}

/// 只含 `api-types` fence 的源文渲染。
fn render_types(types: &str) -> String {
    render_source(&mirrored_schema_text(FQN, types, ""))
}

// ---------------------------------------------------------------------------
// object / 非 required 字段
// ---------------------------------------------------------------------------

#[test]
fn render的object为interface() {
    let text = render_types(
        r#"{"Item": {"type": "object", "properties": {"a": {"type": "string"}}, "required": ["a"]}}"#,
    );
    assert!(
        text.contains("export interface Item {"),
        "object → export interface：\n{text}"
    );
    assert!(
        text.lines().any(|line| line.trim() == "a: string;"),
        "字段逐项（required → 裸类型）：\n{text}"
    );

    let zero_field = render_types(r#"{"Empty": {"type": "object", "properties": {}}}"#);
    assert!(
        zero_field.contains("export interface Empty {}"),
        "零字段 object → 空体形态：\n{zero_field}"
    );
}

/// 正向（AC-1 (b) / AC-2 / D6）：非 `required` 字段只出 `{field}?: T`（可选符号）；
/// `required = []` 与 `required` 缺省 → 全字段 `?`；`| null` 与 `?` 是两个独立事实
/// （前者只由显式 null 出）。
#[test]
fn render的非required字段为可选() {
    let partial = render_types(
        r#"{
  "Item": {
    "type": "object",
    "properties": {"a": {"type": "string"}, "b": {"type": "integer"}},
    "required": ["a"]
  }
}"#,
    );
    assert!(
        partial.lines().any(|line| line.trim() == "a: string;"),
        "required 字段为裸类型：\n{partial}"
    );
    assert!(
        partial.lines().any(|line| line.trim() == "b?: number;"),
        "未列字段只加 `?`（零 `| null`）：\n{partial}"
    );

    for required in [r#", "required": []"#, ""] {
        let none_required = render_types(&format!(
            r#"{{"Item": {{"type": "object", "properties": {{"a": {{"type": "string"}}}}{required}}}}}"#
        ));
        assert!(
            none_required
                .lines()
                .any(|line| line.trim() == "a?: string;"),
            "required = [] / 缺省 → 全可选：\n{none_required}"
        );
        assert!(
            !none_required.contains("| null"),
            "可选轴零 `| null`（旧口径 `T | null` 不再产出）：\n{none_required}"
        );
    }
}

/// 异常（AC-1 (b) 反例）：`interface_block` MUST NOT 自行拼 `| null`——非 `required`
/// 字段文本零 `| null`，该符号只由 `value_type` 的显式 null 分支产出。
#[test]
fn render的interface字段零null拼接() {
    let text = render_types(
        r##"{
  "Item": {
    "type": "object",
    "properties": {"a": {"type": "string"}, "b": {"$ref": "#/$defs/Inner"}, "c": {"type": ["string", "null"]}}
  }
}"##,
    );
    let interface_body = function_body(include_str!("ts.rs"), "fn interface_block(");
    assert!(
        !interface_body.contains("| null"),
        "`interface_block` 体内零 `| null` 字面量（追加点唯一在 `nullable_of`）：\n{interface_body}"
    );
    assert_eq!(
        text.matches("| null").count(),
        1,
        "全文本 `| null` 恰 1 处（只有显式 null 的 `c` 出）：\n{text}"
    );
    for field in ["a?:", "b?:"] {
        let line = text
            .lines()
            .find(|line| line.trim_start().starts_with(field))
            .unwrap_or_else(|| panic!("应有字段行 `{field}`：\n{text}"));
        assert!(
            !line.contains("| null"),
            "非 nullable 字段行零 `| null`（{line}）"
        );
    }
}

/// 边界（D6）：`x-function` 字段（即便非 `required`）→ `f: (…) => R;` 零 `?`（可选轴
/// 不套方法面）；`$ref` 非 `required` 字段 → `inner?: T;`（`$ref` 优先于 nullable）。
#[test]
fn render的函数指针与ref字段形态() {
    let text = render_types(
        r##"{"Wrapper": {"type": "object", "properties": {
  "f": {"x-function": {"params": [], "returns": {"type": "boolean"}}},
  "inner": {"$ref": "#/$defs/T"},
  "maybe": {"$ref": "#/$defs/T", "type": ["string", "null"]}
}}}"##,
    );
    assert!(
        text.lines().any(|line| line.trim() == "f: () => boolean;"),
        "`x-function` 字段零 `?`（方法面不参与可选轴）：\n{text}"
    );
    assert!(
        !text.lines().any(|line| line.trim() == "f?: () => boolean;"),
        "MUST NOT 出 `f?:` 形态：\n{text}"
    );
    assert!(
        text.lines().any(|line| line.trim() == "inner?: T;"),
        "`$ref` 非 required → `inner?: T;`：\n{text}"
    );
    assert!(
        text.lines().any(|line| line.trim() == "maybe?: T;"),
        "`$ref` 判在 nullable 之前（零 `| null`）：\n{text}"
    );
}

// ---------------------------------------------------------------------------
// enum / x-class / 标量 / oneOf
// ---------------------------------------------------------------------------

/// 正向（AC-3）：`oneOf` 全标量 `const` → **字面量联合**（单引号）；十分 `anyOf`
/// 同形；零 `enum` 关键字、零 `as const` 数组、零逐值注释。
#[test]
fn render的封闭枚举为字面量联合() {
    for key in ["oneOf", "anyOf"] {
        let text = render_types(&format!(
            r#"{{"Mode": {{"{key}": [{{"const": "a"}}, {{"const": "b"}}]}}}}"#
        ));
        assert!(
            text.contains("export type Mode = 'a' | 'b';"),
            "{key} 全 const → 字面量联合（单引号）：\n{text}"
        );
        for forbidden in ["enum ", "as const", "(typeof "] {
            assert!(
                !text.contains(forbidden),
                "MUST NOT 出 `{forbidden}`（旧形态已退役）：\n{text}"
            );
        }
        assert!(
            !text.contains("/*"),
            "TS 侧逐值 JSDoc 零产出（留白可断言）：\n{text}"
        );
    }

    // 混合分支：字面量与普通成员同拼一个 union
    let mixed = render_types(r#"{"Mode": {"oneOf": [{"const": "a"}, {"type": "string"}]}}"#);
    assert!(
        mixed.contains("export type Mode = 'a' | string;"),
        "混合分支拼 union：\n{mixed}"
    );

    // 空 union：`never`（既有 `union_of` 口径）
    let empty = render_types(r#"{"None": {"oneOf": []}}"#);
    assert!(
        empty.contains("export type None = never;"),
        "空 union 落 `never`：\n{empty}"
    );
}

/// 正向（AC-5 / R-5）：`x-class: true` → `export interface` + `degraded` 注释（结构化
/// 类型无法强制实现，MUST NOT 静默弱一档）；方法成员逐项。
#[test]
fn render的x_class为interface并记degraded() {
    let text = render_types(
        r#"{
  "Runner": {
    "type": "object",
    "x-class": true,
    "properties": {"run": {"x-function": {"params": [{"name": "input", "schema": {"type": "string"}}], "returns": {"type": "boolean"}}}}
  }
}"#,
    );
    assert!(
        text.contains("export interface Runner {"),
        "x-class → interface：\n{text}"
    );
    assert!(
        text.lines()
            .any(|line| line.trim() == "run: (input: string) => boolean;"),
        "方法成员逐项：\n{text}"
    );
    assert!(
        !text.lines().any(|line| line.contains(": number;")),
        "MUST NOT 有属性成员（值域判据在上游）：\n{text}"
    );
}

/// 正向：标量 → 类型别名（按设计退化、不记 `degraded`）。
#[test]
fn render的标量为别名() {
    let cases = [
        ("integer", "export type Count = number;"),
        ("string", "export type Label = string;"),
        ("boolean", "export type Flag = boolean;"),
    ];
    for (ty, expected) in cases {
        let text = render_types(&format!(
            r#"{{"{name}": {{"type": "{ty}"}}}}"#,
            name = match ty {
                "integer" => "Count",
                "string" => "Label",
                _ => "Flag",
            }
        ));
        assert!(
            text.contains(expected),
            "{ty} → 别名（{expected}）：\n{text}"
        );
        assert!(
            !text.contains("x-common.degraded"),
            "标量别名是按设计退化，不记 degraded：\n{text}"
        );
    }
}

/// 正向（AC-5）：`oneOf` / `anyOf` → union；单元素无悬垂 `|`。
#[test]
fn render的oneof为union() {
    for key in ["oneOf", "anyOf"] {
        let text = render_types(&format!(
            r##"{{
  "Choice": {{"{key}": [{{"$ref": "#/$defs/A"}}, {{"$ref": "#/$defs/B"}}]}},
  "A": {{"type": "object", "properties": {{}}}},
  "B": {{"type": "object", "properties": {{}}}}
}}"##
        ));
        assert!(
            text.contains("export type Choice = A | B;"),
            "{key} → union：\n{text}"
        );
    }

    let single = render_types(
        r##"{
  "Only": {"oneOf": [{"$ref": "#/$defs/A"}]},
  "A": {"type": "object", "properties": {}}
}"##,
    );
    assert!(
        single.contains("export type Only = A;"),
        "单元素 union 无悬垂 `|`：\n{single}"
    );
}

/// 正向（值位 union）：字段 / 参数 / 返回 / 元素位 / 字典值位上的 `oneOf` / `anyOf`
/// 与条目层同源展开——`const` 分支出字面量、`$ref` 出类型名、`null` 分支自然并入，
/// 不再落 `unknown`。
#[test]
fn render的值位oneof为union() {
    for key in ["oneOf", "anyOf"] {
        let field = render_types(&format!(
            r#"{{"Holder": {{"type": "object", "properties": {{"engine": {{"{key}": [{{"const": "cli"}}, {{"const": "sdk"}}]}}}}, "required": ["engine"]}}}}"#
        ));
        assert_eq!(
            field_line(&field, "engine").trim(),
            "engine: 'cli' | 'sdk';",
            "{key} 字段位 → 字面量联合：\n{field}"
        );

        let nullable = render_types(&format!(
            r##"{{"Holder": {{"type": "object", "properties": {{"f": {{"{key}": [{{"type": "string"}}, {{"type": "null"}}]}}}}, "required": ["f"]}}}}"##
        ));
        assert_eq!(
            field_line(&nullable, "f").trim(),
            "f: string | null;",
            "{key} 字段位含 null 分支 → union（`| null` 恰一次）：\n{nullable}"
        );

        let element = render_types(&format!(
            r#"{{"T": {{"type": "array", "items": {{"{key}": [{{"const": "a"}}, {{"const": "b"}}]}}}}}}"#
        ));
        assert!(
            element.contains("export type T = ('a' | 'b')[];"),
            "{key} 元素位 union 加括号：\n{element}"
        );

        let values = render_types(&format!(
            r#"{{"T": {{"type": "object", "additionalProperties": {{"{key}": [{{"const": "a"}}, {{"const": "b"}}]}}}}}}"#
        ));
        assert!(
            values.contains("export type T = Record<string, 'a' | 'b'>;"),
            "{key} 字典值位 union：\n{values}"
        );

        let op = render_source(&op_schema(
            FQN,
            "load",
            format!(
                r##"{{"params": [{{"name": "p", "schema": {{"{key}": [{{"const": "a"}}, {{"const": "b"}}]}}}}], "returns": {{"{key}": [{{"$ref": "#/$defs/A"}}, {{"$ref": "#/$defs/B"}}]}}}}"##
            ),
        ));
        assert!(
            op.contains("export type Load = (p: 'a' | 'b') => A | B;"),
            "{key} 参数位与返回位 union：\n{op}"
        );
    }

    let null_first = render_types(&holder_types(
        r##"{"oneOf": [{"type": "null"}, {"$ref": "#/$defs/A"}]}"##,
        true,
    ));
    assert_eq!(
        field_line(&null_first, "f").trim(),
        "f: null | A;",
        "null 在前按声明序展开：\n{null_first}"
    );
}

// ---------------------------------------------------------------------------
// x-function 同步 / 异步
// ---------------------------------------------------------------------------

/// 正向（AC-5）：`x-function` 同步 → `(a: string) => string`；`async = true` → 返回位
/// `Promise<R>`（错误通道走 reject，记 degraded）。
///
/// **合法落点②**（D47）：`$defs` 条目第一层 `properties` 的**值**是 `x-function` 的
/// 第二个合法位置（落点①是 `api-op` 顶层签名）——两者都产出函数类型，故两种来源
/// 各一断言。
#[test]
fn render的x_function同步与异步() {
    // 落点①：`api-op` 顶层签名（`function_of` 读包裹形态）
    let sync_op = render_source(&op_schema(
        FQN,
        "load",
        r#"{"params": [{"name": "a", "schema": {"type": "string"}}], "returns": {"type": "string"}}"#,
    ));
    assert!(
        sync_op.contains("export type Load = (a: string) => string;"),
        "同步函数别名：\n{sync_op}"
    );

    let asynchronous = render_source(&op_schema(
        FQN,
        "load",
        r#"{"params": [], "returns": {"type": "string"}, "async": true}"#,
    ));
    assert!(
        asynchronous.contains("export type Load = () => Promise<string>;"),
        "异步函数 → Promise<R>：\n{asynchronous}"
    );

    // 落点②：`$defs` 条目第一层 `properties` 的值（`interface_block` 的方法分流）
    let field_function = render_types(
        r#"{"Hooks": {"type": "object", "properties": {"call": {"x-function": {"params": [{"name": "a", "schema": {"type": "string"}}], "returns": {"type": "string"}}}}}}"#,
    );
    assert!(
        field_function.contains("export interface Hooks {"),
        "带 `x-function` 字段的对象仍落 interface：\n{field_function}"
    );
    assert!(
        field_function
            .lines()
            .any(|line| line.trim() == "call: (a: string) => string;"),
        "`properties` 值的 `x-function` → 函数类型成员（合法落点②）：\n{field_function}"
    );
}

/// 正向（伴生名）：函数键按 schema 原文（TS 元素 camelCase），`.i.ts` 的类型别名派生成
/// PascalCase；参数名等符号仍是原文——导出值名不受影响。
#[test]
fn render的函数类型别名pascal_而参数名原样() {
    let text = render_source(&op_schema(
        FQN,
        "elementToString",
        r#"{"params": [{"name": "nextKind", "schema": {"type": "string"}}], "returns": {"type": "string"}}"#,
    ));
    assert!(
        text.contains("export type ElementToString = (nextKind: string) => string;"),
        "函数键 camelCase、别名 PascalCase、参数名原样：\n{text}"
    );
    assert!(
        !text.contains("export type elementToString"),
        "别名不是导出名原文：\n{text}"
    );
}

/// 正向（AC-4 / AC-11）：specifier 逐字等于 `paths::ts_import_specifier(来源入口, 目标入口)`
/// 的返回值（同目录 `./`、跨目录入口到入口；零手算 `../` 层数）。
#[test]
fn render目录形态specifier() {
    use crate::api::paths::ts_import_specifier;

    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        reexport_def(FQN, "AgentInput", "App.Frontend.Components.Agent.Input"),
        "",
    ));

    let directory = render_root(&contract, &schema, &meta(), "views/architecture/index.ts");
    let directory_specifier = ts_import_specifier("views/architecture/index.ts", INPUT_ENTRY)
        .expect("两端 TS 入口应派生 specifier");
    assert_eq!(
        directory_specifier, "../agent/input.i",
        "目录入口单点值（入口到入口相对路径）"
    );
    assert!(
        directory.contains(&format!("from '{directory_specifier}'")),
        "目录入口 specifier 逐字取自单点函数：\n{directory}"
    );

    let single = render_root(&contract, &schema, &meta(), "views/architecture.tsx");
    let single_specifier = ts_import_specifier("views/architecture.tsx", INPUT_ENTRY)
        .expect("两端 TS 入口应派生 specifier");
    assert_eq!(
        single_specifier, "./agent/input.i",
        "单文件入口单点值（同目录起手）"
    );
    assert!(
        single.contains(&format!("from '{single_specifier}'")),
        "单文件入口 specifier 逐字取自单点函数：\n{single}"
    );
    assert_ne!(
        directory_specifier, single_specifier,
        "来源目录不同 ⇒ specifier 不同（无硬编码层数）"
    );
}

/// 边界（D41 / D46）：「空 scope」由**入参**表达——空查表 + 目录形态的 `EmitTarget`
/// 传进五参 `render` 后与「有查表但零透传条目」形态**逐字相等**（MUST NOT 两套模板、
/// MUST NOT 第二个函数入口）；有透传条目而查表为空时只出注释、零 specifier。
#[test]
fn render的空scope由入参表达() {
    // ① 有透传条目 + 空查表 → 只出注释、不产 specifier（不 panic、不退化到 FQN 末段）
    let with_reexport = mirrored_schema_text(
        FQN,
        format!(
            "{}, {}",
            reexport_def(FQN, "AgentInput", "App.Frontend.Components.Agent.Input"),
            r#""Item": {"type": "object", "properties": {}}"#
        ),
        "",
    );
    let (contract, schema) = prepare_local(&with_reexport);
    let by_empty_table = render(&contract, &schema, &meta(), &empty_scope(), &no_schemas());
    assert!(
        by_empty_table.contains("// 透传自 App.Frontend.Components.Agent.Input"),
        "查不到目标只留注释：\n{by_empty_table}"
    );
    assert!(
        !generated_body(&by_empty_table).contains(" from '"),
        "查表为空即不产 specifier：\n{by_empty_table}"
    );

    // ② 零透传条目：空查表与「有查表」两形态逐字相等（无透传即不参与）
    let without_reexport =
        mirrored_schema_text(FQN, r#""Item": {"type": "object", "properties": {}}"#, "");
    let (plain_contract, plain_schema) = prepare_local(&without_reexport);
    let mut filled = empty_scope();
    filled.modules.insert(
        "App.Frontend.Components.Agent.Input".to_owned(),
        ModuleRef {
            module_path: String::new(),
            ts_specifier: Some("./input.i".to_owned()),
            is_public: true,
        },
    );
    assert_eq!(
        render(
            &plain_contract,
            &plain_schema,
            &meta(),
            &empty_scope(),
            &no_schemas()
        ),
        render(
            &plain_contract,
            &plain_schema,
            &meta(),
            &filled,
            &no_schemas()
        ),
        "无透传条目时查表不参与（空 scope 由入参表达、同一实现）"
    );
    let plain_rendered = render(
        &plain_contract,
        &plain_schema,
        &meta(),
        &filled,
        &no_schemas(),
    );
    assert!(
        !generated_body(&plain_rendered).contains(" from '"),
        "无透传条目零 import 语句"
    );
}

/// 异常（源码自证 + 行为对拍）：`render` 体内零 `"../"` / `"./"` 字面量、零入口形态推导
/// ——specifier 只从查表 [`ModuleRef::ts_specifier`] 读取（派生归 `paths`）；来源入口不同
/// ⇒ 输出随之改变且与单点函数一致（零硬编码）。
#[test]
fn render形态判定不含字面量层数() {
    use crate::api::paths::ts_import_specifier;

    let source = include_str!("ts.rs");
    assert!(
        !source.contains("\"../") && !source.contains("\"./"),
        "来源文件零 `../` / `./` 字面量（层数不手算）"
    );
    assert!(
        !source.contains("entry_form_of"),
        "零形态二次派生（D41：形态位已退出 specifier 派生）"
    );
    assert!(
        !source.contains("rsplit('.')"),
        "零 FQN 派生（D40：specifier 只来自调用方查表）"
    );
    assert!(
        source.contains("ts_specifier") && !source.contains("ts_import_specifier("),
        "specifier 只读查表值（派生归 `paths::ts_import_specifier`）"
    );

    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        reexport_def(FQN, "AgentInput", "App.Frontend.Components.Agent.Input"),
        "",
    ));
    let as_single = render_root(&contract, &schema, &meta(), "views/architecture.tsx");
    let as_directory = render_root(&contract, &schema, &meta(), "views/architecture/index.ts");
    assert_ne!(
        as_single, as_directory,
        "来源入口不同 ⇒ 输出随之改变（无硬编码层数）"
    );
    let single_specifier = ts_import_specifier("views/architecture.tsx", INPUT_ENTRY)
        .expect("两端 TS 入口应派生 specifier");
    assert!(
        as_single.contains(&format!("from '{single_specifier}'")),
        "单文件来源仍与单点函数一致：\n{as_single}"
    );
    let directory_specifier = ts_import_specifier("views/architecture/index.ts", INPUT_ENTRY)
        .expect("两端 TS 入口应派生 specifier");
    assert!(
        as_directory.contains(&format!("from '{directory_specifier}'")),
        "目录来源仍与单点函数一致：\n{as_directory}"
    );
}

/// 边界：来源入口含空格 / 非 ASCII / emoji / 超长（>1000 chars）→ 不 panic，specifier 仍是
/// 可判字符串并经 `ts_string_literal` 转义；前导 `./` / 尾斜杠 → 经归一后等价；空入口
/// 无 specifier（只出注释）。
#[test]
fn render特殊字符入口() {
    use crate::api::paths::ts_import_specifier;

    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        reexport_def(FQN, "AgentInput", "App.Frontend.Components.Agent.Input"),
        "",
    ));

    let long = format!("views/{}/index.ts", "a".repeat(1200));
    let cases = [
        "views/with space/architecture/index.ts",
        "views/模块/architecture/index.ts",
        "views/🎯/architecture/index.ts",
        long.as_str(),
    ];
    for source_entry in cases {
        let text = render_root(&contract, &schema, &meta(), source_entry);
        let specifier =
            ts_import_specifier(source_entry, INPUT_ENTRY).expect("两端 TS 入口应派生 specifier");
        let literal = crate::api::emit::ts::ts_string_literal(&specifier);
        assert!(
            text.contains(&format!("from {literal};")),
            "特殊字符入口的 specifier 仍可判（经字面量转义）：{source_entry:?}\n{text}"
        );
    }

    let plain = render_root(&contract, &schema, &meta(), "views/architecture/index.ts");
    for equivalent in [
        "./views/architecture/index.ts",
        "views/architecture/index.ts/",
    ] {
        assert_eq!(
            render_root(&contract, &schema, &meta(), equivalent),
            plain,
            "尾斜杠 / 前导 `./` 经归一后等价：{equivalent:?}"
        );
    }

    // 空入口仍可判（退化形态，不 panic）：无 specifier，只出透传注释
    let empty = render_root(&contract, &schema, &meta(), "");
    assert!(
        empty.contains("// 透传自 App.Frontend.Components.Agent.Input"),
        "空入口只留注释：\n{empty}"
    );
    assert!(
        !generated_body(&empty).contains(" from '"),
        "空入口零 specifier：\n{empty}"
    );
}

/// 正向（AC-5 / D9 位置分派）：容器类型在两侧逐位对等——`array` → `T[]`、`object` +
/// `additionalProperties` → `Record<string, V>`；缺 `additionalProperties` 与不可归类的
/// `type` 均退 `unknown`（零品牌类型，也不静默收窄成 `any`）。
#[test]
fn render的容器类型映射() {
    let array = render_source(&op_schema(
        FQN,
        "load",
        r#"{"params": [{"name": "items", "schema": {"type": "array", "items": {"type": "string"}}}], "returns": {"type": "array", "items": {"type": "number"}}}"#,
    ));
    assert!(
        array.contains("export type Load = (items: string[]) => number[];"),
        "array → T[]（两侧同位）：\n{array}"
    );

    let map = render_source(&op_schema(
        FQN,
        "load",
        r#"{"params": [{"name": "m", "schema": {"type": "object", "additionalProperties": {"type": "integer"}}}], "returns": {"type": "object"}}"#,
    ));
    assert!(
        map.contains("export type Load = (m: Record<string, number>) => Record<string, unknown>;"),
        "map → Record<string, V>、无 additionalProperties → Record<string, unknown>：\n{map}"
    );

    // 字段位 array 与操作位同形（同一 `value_type` 单点）
    let field = render_types(
        r#"{"Holder": {"type": "object", "properties": {"items": {"type": "array", "items": {"type": "boolean"}}}, "required": ["items"]}}"#,
    );
    assert!(
        field.contains("items: boolean[];"),
        "字段位 array → T[]：\n{field}"
    );
}

/// 修改（AC-6）：原「可选参数 + `outcome` 信封」夹具改写为 `throw` 两槽——`optional`
/// 参数的 `| null` 断言保留；op 带 `throw` ⇒ `{ ok: T } | { err: E }`；仅 `throw` 时 `T`
/// 缺省 `void`；`async: true` + `throw` ⇒ 外层 `Promise<…>` 既有规则保持。
#[test]
fn render的可选参数与outcome信封() {
    let optional = render_source(&op_schema(
        FQN,
        "load",
        r#"{"params": [{"name": "a", "schema": {"type": "string"}, "optional": true}], "returns": {"type": "string"}}"#,
    ));
    assert!(
        optional.contains("export type Load = (a: string | null) => string;"),
        "可选参数标 `| null`：\n{optional}"
    );

    let two_slots = render_source(&op_schema(
        FQN,
        "load",
        r#"{"params": [], "returns": {"type": "string"}, "throw": {"type": "string"}}"#,
    ));
    assert!(
        two_slots.contains("export type Load = () => { ok: string } | { err: string };"),
        "`throw` 两槽原生拼装：\n{two_slots}"
    );

    let void_ok = render_source(&op_schema(
        FQN,
        "load",
        r#"{"params": [], "throw": {"type": "string"}}"#,
    ));
    assert!(
        void_ok.contains("export type Load = () => { ok: void } | { err: string };"),
        "仅 `throw`（无 `returns`）⇒ `T` 缺省 `void`：\n{void_ok}"
    );

    let asynchronous = render_source(&op_schema(
        FQN,
        "load",
        r#"{"params": [], "returns": {"type": "string"}, "throw": {"type": "string"}, "async": true}"#,
    ));
    assert!(
        asynchronous
            .contains("export type Load = () => Promise<{ ok: string } | { err: string }>;"),
        "`async` 外层 `Promise<…>` 规则保持：\n{asynchronous}"
    );
}

// ---------------------------------------------------------------------------
// 显式 null / 数组元素位 / 可选参数幂等（AC-1 / AC-2 / D1）
// ---------------------------------------------------------------------------

/// interface 内某字段的整行（含缩进；缺席即断言失败）。
fn field_line<'a>(text: &'a str, field: &str) -> &'a str {
    text.lines()
        .find(|line| {
            let head = line.trim_start();
            head.starts_with(&format!("{field}:")) || head.starts_with(&format!("{field}?:"))
        })
        .unwrap_or_else(|| panic!("interface 内应有字段 `{field}`：\n{text}"))
}

/// 单字段 `api-types` 源文（`$defs.Holder.properties.f` 取给定片段）。
fn holder_types(fragment: &str, required: bool) -> String {
    let required = if required {
        ", \"required\": [\"f\"]"
    } else {
        ""
    };
    format!(r#"{{"Holder": {{"type": "object", "properties": {{"f": {fragment}}}{required}}}}}"#)
}

/// `api-op` 单操作源文（`params` / `returns` 原文直传）。
fn op_source(params: &str, returns: &str) -> String {
    op_schema(
        FQN,
        "load",
        format!(r#"{{"params": {params}, "returns": {returns}}}"#),
    )
}

/// 正向（AC-1 (a) / AC-2，表驱动）：显式 null 有非空分支 → `T | null`；必填位
/// `a: string | null;`、可选位 `c?: string | null;`，每字段 `| null` 恰 1 次。
#[test]
fn render的显式null落nullable() {
    let text = render_types(
        r#"{
  "Item": {
    "type": "object",
    "properties": {
      "a": {"type": ["string", "null"]},
      "c": {"type": ["integer", "null"]}
    },
    "required": ["a"]
  }
}"#,
    );
    assert_eq!(
        field_line(&text, "a").trim(),
        "a: string | null;",
        "必填 + 显式 null → `T | null`：\n{text}"
    );
    assert_eq!(
        field_line(&text, "c").trim(),
        "c?: number | null;",
        "可选 + 显式 null → `c?: T | null`：\n{text}"
    );
    for field in ["a", "c"] {
        assert_eq!(
            field_line(&text, field).matches("| null").count(),
            1,
            "字段 `{field}` 的 `| null` 恰 1 次（幂等追加点 `nullable_of`）：\n{text}"
        );
    }
}

/// 异常（逐组）：`anyOf` / `oneOf` 含 null 分支同判出 `| null`；三元素
/// `["string","integer","null"]` 只出首个非空分支（零 `number` 泄漏、零 `unknown`）。
#[test]
fn render的nullable分支数组与多元素() {
    let branch_cases = [
        (
            "anyOf",
            r#"{"anyOf": [{"type": "string"}, {"type": "null"}]}"#,
            "string | null",
        ),
        (
            "oneOf",
            r#"{"oneOf": [{"type": "integer"}, {"type": "null"}]}"#,
            "number | null",
        ),
    ];
    for (label, fragment, expected) in branch_cases {
        let text = render_types(&format!(
            r#"{{"Holder": {{"type": "object", "properties": {{"f": {fragment}}}, "required": ["f"]}}}}"#
        ));
        assert_eq!(
            field_line(&text, "f").trim(),
            format!("f: {expected};"),
            "{label} 的 null 分支 → `{expected}`：\n{text}"
        );
    }

    let three = render_types(&holder_types(
        r#"{"type": ["string", "integer", "null"]}"#,
        true,
    ));
    assert_eq!(
        field_line(&three, "f").trim(),
        "f: string | null;",
        "三元素只出首个非空分支（`integer` 静默丢弃）：\n{three}"
    );
    assert!(
        !three.contains("number"),
        "多分支不得泄漏第二分支的文本形：\n{three}"
    );
    assert!(
        !three.contains("unknown"),
        "多分支不得退化为 `unknown`：\n{three}"
    );
}

/// 边界（AC-1 (c)，表驱动）：纯 `null` 档——`required` 字段位 → `null`（MUST NOT
/// `unknown`），非 `required` 位 → `{field}?: null`（可选符号与纯 null 档各落一处）；
/// `$ref` / 映射规则判在 nullable 之前（判序与 `schema_type` 同序）。
#[test]
fn render的映射规则先于nullable改写() {
    let required = render_types(&holder_types(r#"{"type": "null"}"#, true));
    assert_eq!(
        field_line(&required, "f").trim(),
        "f: null;",
        "纯 null 档必填位 → `null`：\n{required}"
    );
    assert!(
        !required.contains("unknown"),
        "纯 null 档 MUST NOT 落 `unknown`：\n{required}"
    );

    let optional = render_types(&holder_types(r#"{"type": "null"}"#, false));
    assert_eq!(
        field_line(&optional, "f").trim(),
        "f?: null;",
        "纯 null 档可选位 → `f?: null`：\n{optional}"
    );

    let ref_first = render_types(&holder_types(
        r##"{"$ref": "#/$defs/T", "type": "null"}"##,
        true,
    ));
    assert_eq!(
        field_line(&ref_first, "f").trim(),
        "f: T;",
        "`$ref` 判在 nullable 之前：\n{ref_first}"
    );

    let union_nullable = render_types(&holder_types(
        r#"{"anyOf": [{"type": "string"}, {"type": "null"}]}"#,
        true,
    ));
    assert_eq!(
        field_line(&union_nullable, "f").trim(),
        "f: string | null;",
        "union 分支的可空仍在值位正确展开（映射规则表空）：\n{union_nullable}"
    );
}

/// 正向（AC-2）：`{"type":"array","items":{"type":["string","null"]}}` →
/// `(string | null)[]`（元素位加括号）。
#[test]
fn render的数组元素位可空加括号() {
    let text = render_types(&holder_types(
        r#"{"type": "array", "items": {"type": ["string", "null"]}}"#,
        true,
    ));
    assert_eq!(
        field_line(&text, "f").trim(),
        "f: (string | null)[];",
        "元素位可空 → `(T | null)[]`：\n{text}"
    );
    assert!(
        !text.contains("string | null[]"),
        "MUST NOT 出优先级错误形态 `T | null[]`：\n{text}"
    );
}

/// 异常（表驱动）：优先级错误形态 `string | null[]` 零命中；元素非 nullable →
/// `string[]`（零多余括号）。
#[test]
fn render的数组元素位优先级() {
    for fragment in [
        r#"{"type": "array", "items": {"type": ["string", "null"]}}"#,
        r#"{"type": "array", "items": {"anyOf": [{"type": "string"}, {"type": "null"}]}}"#,
    ] {
        let text = render_types(&holder_types(fragment, true));
        assert!(
            !text.contains("| null[]"),
            "优先级错误形态零命中（{fragment}）：\n{text}"
        );
        assert!(
            text.contains("| null)[]"),
            "括号形态在案（{fragment}）：\n{text}"
        );
    }

    let plain = render_types(&holder_types(
        r#"{"type": "array", "items": {"type": "string"}}"#,
        true,
    ));
    assert_eq!(
        field_line(&plain, "f").trim(),
        "f: string[];",
        "元素非 nullable → `string[]`（零多余括号）：\n{plain}"
    );
}

/// 边界（表驱动）：元素位为映射规则 union（`Outcome`）→
/// `({ ok: string } | { err: string })[]`（D7）；嵌套数组元素 nullable →
/// `((string | null)[])[]`。
#[test]
fn render的数组元素位映射规则与嵌套() {
    let referenced = render_types(&holder_types(
        r##"{"type": "array", "items": {"$ref": "#/$defs/Row"}}"##,
        true,
    ));
    assert_eq!(
        field_line(&referenced, "f").trim(),
        "f: Row[];",
        "元素位 `$ref` 直出（规则表空，映射规则分支已退役）：\n{referenced}"
    );

    let nested = render_types(&holder_types(
        r#"{"type": "array", "items": {"type": "array", "items": {"type": ["string", "null"]}}}"#,
        true,
    ));
    assert_eq!(
        field_line(&nested, "f").trim(),
        "f: ((string | null)[])[];",
        "嵌套数组元素 nullable → 逐层括号：\n{nested}"
    );
}

/// 正向 / 异常 / 边界（AC-1 (a) 与 AC-2 的可选参数面）：`optional: true` 参数 →
/// `a: string | null`（`nullable_of` 幂等）；`optional: true` 且 schema 自带显式 null →
/// `| null` 恰一次（零 `| null | null`）；非 `optional` 参数零 `| null`；无 `returns` →
/// `void`。
#[test]
fn render的可选参数幂等() {
    let optional = render_source(&op_source(
        r#"[{"name": "a", "schema": {"type": "string"}, "optional": true}]"#,
        r#"{"type": "string"}"#,
    ));
    assert!(
        optional.contains("export type Load = (a: string | null) => string;"),
        "可选参数只标一次 `| null`：\n{optional}"
    );

    let overlay = render_source(&op_source(
        r#"[{"name": "a", "schema": {"type": ["string", "null"]}, "optional": true}]"#,
        r#"{"type": "string"}"#,
    ));
    assert_eq!(
        overlay.matches("| null").count(),
        1,
        "可选 + 显式 null 叠加 → `| null` 恰一次（零 `| null | null`）：\n{overlay}"
    );
    assert!(
        overlay.contains("export type Load = (a: string | null) => string;"),
        "叠加后仍是单层 `T | null`：\n{overlay}"
    );

    let plain = render_source(&op_source(
        r#"[{"name": "a", "schema": {"type": "string"}}]"#,
        r#"{"type": "string"}"#,
    ));
    assert!(
        !plain.contains("| null"),
        "非 optional 参数零 `| null`：\n{plain}"
    );

    let no_return = render_source(&op_schema(FQN, "load", r#"{"params": []}"#));
    assert!(
        no_return.contains("export type Load = () => void;"),
        "无 `returns` → `void`（既有形态零回归）：\n{no_return}"
    );
}

// ---------------------------------------------------------------------------
// 透传 / 头注释
// ---------------------------------------------------------------------------

/// 正向（AC-11 / AC-6）：纯 `$ref` alias 两项 → `export type { X } from '<specifier>'`
/// （`isolatedModules` 下用 `export type`），specifier 按入口到入口派生（零手算 `../`）。
#[test]
fn render的透传export_type() {
    use crate::api::paths::ts_import_specifier;

    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        format!(
            "{}, {}",
            reexport_def(FQN, "AgentInput", "App.Frontend.Components.Agent.Input"),
            reexport_def(
                FQN,
                "AgentBlocks",
                "App.Frontend.Components.Agent.AgentBlocks"
            )
        ),
        "",
    ));

    let directory = render_root(&contract, &schema, &meta(), "views/architecture/index.ts");
    let input = ts_import_specifier("views/architecture/index.ts", INPUT_ENTRY)
        .expect("两端 TS 入口应派生 specifier");
    let blocks = ts_import_specifier("views/architecture/index.ts", BLOCKS_ENTRY)
        .expect("两端 TS 入口应派生 specifier");
    assert!(
        directory.contains(&format!("export type {{ AgentInput }} from '{input}';")),
        "第一项透传按入口到入口派生：\n{directory}"
    );
    assert!(
        directory.contains(&format!("export type {{ AgentBlocks }} from '{blocks}';")),
        "第二项透传在案：\n{directory}"
    );

    let single = render_root(&contract, &schema, &meta(), "views/architecture.tsx");
    let single_input = ts_import_specifier("views/architecture.tsx", INPUT_ENTRY)
        .expect("两端 TS 入口应派生 specifier");
    assert!(
        single.contains(&format!(
            "export type {{ AgentInput }} from '{single_input}';"
        )),
        "单文件来源 specifier 同点派生：\n{single}"
    );
}

/// 正向（D13）：文本首部是注释块——首行「生成于 archi-api … —— 勿手改」，其后是实现方
/// 使用说明（命名空间 type 导入 `import type * as apiGen`、有构造 / 无构造两种手写形态），
/// 含工具版本 + `common.json` 摘要前 12 位；注释块之外是可编译的 TS 语句形态。
///
/// **具名 type 导入必须零命中**：实现文件导出与契约同名的值，具名 type 导入与之声明合并
/// 即 `tsc` TS2395——头注释如果教具名形态，就是在教一个必然编译失败的写法。
#[test]
fn render的头注释() {
    let text = render_source(&mirrored_schema_text(
        FQN,
        r#""Item": {"type": "object", "properties": {"a": {"type": "string"}}}"#,
        "",
    ));
    let header: Vec<&str> = text
        .lines()
        .take_while(|line| line.starts_with("//"))
        .collect();
    assert!(
        header.len() >= 2,
        "头注释 = 生成标识 + 使用说明：{header:?}"
    );
    assert!(header[0].contains("勿手改"), "首行是生成标识：{header:?}");
    let joined = header.join("\n");
    for guidance in [
        "import type * as apiGen",
        "apiGen.<C>Constructor",
        "apiGen.<C>",
        "apiGen.<F>",
        "export type <T> = apiGen.<T>",
    ] {
        assert!(
            joined.contains(guidance),
            "使用说明含实现指引 `{guidance}`：\n{joined}"
        );
    }
    assert!(
        !joined.contains("import type {"),
        "头注释 MUST NOT 教具名 type 导入（与同名 `export const` 合并即 TS2395）：\n{joined}"
    );
    {
        let phrase = "勿手改";
        assert!(joined.contains(phrase), "头注释含 `{phrase}`：\n{joined}");
    }
    for command in ["api:check", "api:export", "pnpm"] {
        assert!(
            !joined.contains(command),
            "头注释零本仓脚本名 `{command}`：\n{joined}"
        );
    }
    assert!(
        joined.contains(&format!("archi-api {}", env!("CARGO_PKG_VERSION"))),
        "头注释含工具版本：\n{joined}"
    );
    let digest = meta().common_digest;
    let (algorithm, hex) = digest.split_once(':').expect("摘要含算法前缀");
    assert!(
        joined.contains(&format!("{algorithm}:{}", &hex[..12])),
        "摘要取前 12 位：\n{joined}"
    );

    let body: Vec<&str> = text
        .lines()
        .skip_while(|line| line.starts_with("//"))
        .collect();
    assert!(
        body.iter()
            .any(|line| line.starts_with("export interface Item")),
        "注释块之外是正常 TS 语句：\n{text}"
    );
}

// ---------------------------------------------------------------------------
// 反例：ambient-free / 无品牌类型 / 零 eprintln!
// ---------------------------------------------------------------------------

/// 异常（AC-6 反例在案 + AC-3 收窄）：产物全文零 ambient 声明（零 `declare` /
/// `declare module` / `.d.ts` 形态）；class 的构造器 interface 是类型级可调用成员的载体，
/// 不属于 ambient 面——模块级 ambient 声明仍零命中。
#[test]
fn render的ambient_free() {
    let text = render_source(&mirrored_schema_text(
        FQN,
        r#""Item": {"type": "object", "properties": {}}"#,
        "",
    ));
    assert!(
        !text.contains("declare"),
        "非类条目产物 MUST NOT 含 ambient 声明：
{text}"
    );
    assert!(
        !text.contains("declare module") && !text.contains(".d.ts"),
        "产物 MUST NOT 是模块级 ambient / .d.ts 形态：
{text}"
    );

    let class_text = render_source(&mirrored_schema_text(
        FQN,
        r#""Store": {"type": "object", "x-class": true, "x-constructor": {"x-function": {}}}"#,
        "",
    ));
    assert!(
        !class_text.contains("declare"),
        "class 值由手写 `.ts` 提供，本文件零 `declare` 值声明：
{class_text}"
    );
    assert!(
        class_text.contains("export interface StoreConstructor {"),
        "构造器 interface 是类型级可调用成员的载体：
{class_text}"
    );

    // 来源文件自证：零模块级 ambient 声明（文档注释里的禁令措辞不算）
    let source = include_str!("ts.rs");
    assert!(
        !source.contains("declare module"),
        "来源文件零模块级 ambient 声明语句"
    );
    assert!(
        source.contains("ambient-free"),
        "来源文件显式声明 ambient-free 纪律"
    );
}

/// 边界（proposal §5）：标量别名不产品牌类型（`number & { __brand: … }` 会让 cast
/// 传染）——文本零 `__brand` 字面量。
#[test]
fn render无品牌类型() {
    let text = render_types(r#"{"Count": {"type": "integer"}}"#);
    assert!(
        text.contains("export type Count = number;"),
        "标量别名是裸基础类型：
{text}"
    );
    assert!(
        !text.contains("__brand"),
        "MUST NOT 产品牌类型：
{text}"
    );
    assert!(
        !text.contains(" & {"),
        "MUST NOT 产交叉类型品牌形态：
{text}"
    );
}

/// 边界（D27）：本渲染器零 `eprintln!`（`x-class` 警告单点在 `emit/mod.rs`），故同一
/// 契约不会「rust 侧警告 + ts 侧再警告」双报；`x-class` 的 interface 同时承载方法与字段。
#[test]
fn render零eprintln且x_class字段与方法并存() {
    assert!(
        !include_str!("ts.rs").contains("eprintln!("),
        "本渲染器零 eprintln!（警告单点在 emit/mod.rs）"
    );

    let text = render_types(
        r#"{
  "Runner": {
    "type": "object",
    "x-class": true,
    "properties": {
      "count": {"type": "integer"},
      "run": {"x-function": {"params": [], "returns": {"type": "boolean"}}}
    },
    "required": ["count"]
  }
}"#,
    );
    assert!(
        text.contains("  count: number;\n"),
        "数据字段按 required 出必填属性（零 `readonly`）：\n{text}"
    );
    assert!(
        text.contains("  run: () => boolean;\n"),
        "方法仍出函数属性：\n{text}"
    );
}

// ---------------------------------------------------------------------------
// 泛型 / 幂等 / 空契约 / 规模
// ---------------------------------------------------------------------------

/// 异常（AC-5 反例 / AC-1 (b) 边界）：本渲染器不处理泛型——`$ref` 名字原样落位、MUST
/// NOT 自创 `Array<T>` / `<T>` 形态（拦截在 `emit::render_target` 的 `reject_generics`），
/// 且 `$ref` 非 `required` 字段只出 `inner?: T;`（可选符号，零 `| null`）。
#[test]
fn render不猜泛型语法() {
    let text = render_types(
        r##"{"Wrapper": {"type": "object", "properties": {"inner": {"$ref": "#/$defs/T"}}}}"##,
    );
    assert!(
        text.contains("inner?: T;"),
        "`$ref` 名字原样进字段类型（可选位只加 `?`）：\n{text}"
    );
    assert!(
        !text.contains("inner: T | null;"),
        "MUST NOT 回退到旧口径 `inner: T | null;`：\n{text}"
    );
    let body = generated_body(&text);
    assert!(
        !body.contains("Array<"),
        "MUST NOT 自创 `Array<T>` 形态：\n{text}"
    );
    assert!(
        !body.contains("<T>"),
        "正文 MUST NOT 产 `<T>` 形态（头注释的 `apiGen.<T>` 是限定名，不是泛型）：\n{text}"
    );
}

/// 边界：同输入两次渲染逐字相等；类型段按 `$defs` 声明序（不排序、不合并）。
#[test]
fn render幂等与键序() {
    let source = mirrored_schema_text(
        FQN,
        r#""Zeta": {"type": "object", "properties": {}}, "Alpha": {"type": "object", "properties": {}}"#,
        "",
    );
    let first = render_source(&source);
    let second = render_source(&source);
    assert_eq!(first, second, "两次渲染逐字相等");
    let zeta = first.find("export interface Zeta").expect("Zeta 在案");
    let alpha = first.find("export interface Alpha").expect("Alpha 在案");
    assert!(zeta < alpha, "类型段按声明序：\n{first}");
}

/// 边界（AC-12 / D29）：输出为 `vp fmt` 语义的不动点——零尾随空白、无 tab 缩进、数组
/// 字面量一律单引号、文件以换行收束；渲染路径零子进程（不 spawn prettier / vp）。
#[test]
fn render形态为格式化器不动点() {
    let text = render_source(&mirrored_schema_text(
        FQN,
        r#""Mode": {"oneOf": [{"const": "a"}, {"const": "b"}]}, "Item": {"type": "object", "properties": {"a": {"type": "string"}}}"#,
        "",
    ));
    for line in text.lines() {
        assert_eq!(line, line.trim_end(), "零尾随空白：{line:?}");
        assert!(!line.contains('\t'), "零 tab 缩进：{line:?}");
    }
    assert!(text.ends_with('\n'), "末尾以换行收束");
    assert!(
        !text.contains("[\"a\", \"b\"]"),
        "数组字面量一律单引号：\n{text}"
    );
    assert!(
        !include_str!("ts.rs").contains("std::process"),
        "渲染路径零子进程（格式化器不 spawn）"
    );
}

/// 边界：零类型零 op → 仅头注释或空串，正文不含 `export`。
///
/// 比对面是 [`generated_body`] 而非全文：头注释的使用说明本身教 `export const` /
/// `export type <T> = apiGen.<T>` 形态，拿全文判会把「说明」误读成「产物」。
#[test]
fn render空契约() {
    let text = render_source(&empty_schema(FQN));
    assert!(
        !generated_body(&text).contains("export "),
        "零内容正文不出 export：\n{text}"
    );
    assert!(
        text.lines()
            .all(|line| line.is_empty() || line.starts_with("//")),
        "只余头注释：\n{text}"
    );
}

/// 边界：1000 类型 → 不 panic、条数相等；类型名含 emoji / 超长 `description`
/// （>1000 chars）不破坏 TS 形态（不含裸 NUL）。
#[test]
fn render特殊字符与规模() {
    let long = "描".repeat(1200);
    let mut types = String::from("{");
    for index in 0..1000 {
        if index > 0 {
            types.push(',');
        }
        types.push_str(&format!(
            "\"T{index}\": {{\"type\": \"object\", \"properties\": {{}}}}"
        ));
    }
    types.push_str(&format!(
        ",\"长🎯\": {{\"type\": \"object\", \"properties\": {{}}, \"description\": \"{long}\"}}}}"
    ));

    let text = render_types(&types);
    assert_eq!(
        text.matches("export interface T").count(),
        1000,
        "1000 类型逐条渲染"
    );
    assert!(
        text.contains("export interface 长🎯"),
        "非 ASCII 类型名原样：\n{}",
        &text[..200.min(text.len())]
    );
    assert!(!text.contains('\0'), "MUST NOT 含裸 NUL");
}

/// 异常（D40 反例在案）：specifier 只取查表值，不从 FQN 派生——查表给 `../archi.i` 即产物
/// 该串，且**不含**目标 FQN 末段 `ArchiRuntime`；`emit/ts.rs` 内零 `rsplit('.')`；
/// `modules` 查不到该 FQN → 只出注释、不产 specifier。
#[test]
fn render的specifier取查表值而非fqn末段() {
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        reexport_def(FQN, "Archived", FQN),
        "",
    ));
    let mut modules = BTreeMap::new();
    modules.insert(
        FQN.to_owned(),
        ModuleRef {
            module_path: paths::rust_module_path("crates/infra/archi").unwrap_or_default(),
            ts_specifier: Some("../archi.i".to_owned()),
            is_public: true,
        },
    );
    let target = EmitTarget {
        kind: paths::GeneratedKind::TypeScript,
        form: EntryForm::SubdirModule,
        is_public: true,
        modules,
    };
    let text = render(&contract, &schema, &meta(), &target, &no_schemas());
    assert!(
        text.contains("from '../archi.i'"),
        "specifier 逐字取查表值：\n{text}"
    );
    assert!(
        !text.contains("ArchiRuntime.i"),
        "MUST NOT 取目标 FQN 末段：\n{text}"
    );

    let source = include_str!("ts.rs");
    assert!(
        !source.contains("rsplit('.')"),
        "`emit/ts.rs` 内零 `rsplit('.')`（在案反例的形态）"
    );

    // 查不到该 FQN → 只出注释、不产 specifier
    let mut empty = BTreeMap::new();
    let target_without = EmitTarget {
        kind: paths::GeneratedKind::TypeScript,
        form: EntryForm::SubdirModule,
        is_public: true,
        modules: std::mem::take(&mut empty),
    };
    let degraded = render(&contract, &schema, &meta(), &target_without, &no_schemas());
    assert!(
        degraded.contains(&format!("// 透传自 {FQN}")),
        "查不到目标即只出注释：\n{degraded}"
    );
    assert!(
        !generated_body(&degraded).contains("from '"),
        "不产 specifier（不退化到 FQN 末段）：\n{degraded}"
    );
}

/// 边界（D40 边界）：查表 specifier 含空格 / 非 ASCII / emoji / 超长（>1000 chars）→
/// 不 panic，生成的字符串经 `ts_string_literal` 转义（不断言 TS 语义，只断言形态契约不破）。
#[test]
fn render的查表值特殊字符() {
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        reexport_def(FQN, "Archived", FQN),
        "",
    ));
    let long = "a".repeat(1200);
    let cases = ["with space", "模块", "🎯", long.as_str()];
    for name in cases {
        let mut modules = BTreeMap::new();
        modules.insert(
            FQN.to_owned(),
            ModuleRef {
                module_path: String::new(),
                ts_specifier: Some(name.to_owned()),
                is_public: true,
            },
        );
        let target = EmitTarget {
            kind: paths::GeneratedKind::TypeScript,
            form: EntryForm::SubdirModule,
            is_public: true,
            modules,
        };
        let text = render(&contract, &schema, &meta(), &target, &no_schemas());
        let expected = ts_string_literal(name);
        assert!(
            text.contains(&format!("from {expected}")),
            "specifier 经字面量转义（name = {name:?}）：\n{text}"
        );
    }
}

// ---------------------------------------------------------------------------
// 闸二：TS 字符串字面量与注释拼接的单点（D45 / AC-23 ②③④）
// ---------------------------------------------------------------------------

/// 正向（AC-23 ② / D45 闸二）：`ts_string_literal` 产出**单引号**串并转义七个面。
#[test]
fn ts_string_literal单引号与转义() {
    assert_eq!(ts_string_literal("a"), "'a'", "单引号串（不是双引号）");
    assert_eq!(ts_string_literal("it's"), "'it\\'s'", "`'` 转义");
    assert_eq!(ts_string_literal("a\\b"), "'a\\\\b'", "`\\` → `\\\\`");
    assert_eq!(ts_string_literal("a\nb"), "'a\\nb'", "换行 → 转义序列");
    assert_eq!(ts_string_literal("a\rb"), "'a\\rb'", "回车 → 转义序列");
    assert_eq!(ts_string_literal("a\tb"), "'a\\tb'", "制表 → 转义序列");
    assert_eq!(
        ts_string_literal("a\u{2028}b"),
        "'a\\u2028b'",
        "U+2028 → `\\u2028`（不产裸行分隔符）"
    );
    assert_eq!(
        ts_string_literal("a\u{2029}b"),
        "'a\\u2029b'",
        "U+2029 → `\\u2029`"
    );

    // 每个产出都以单引号起止（合法 TS 字符串字面量形态）
    for text in ["a", "it's", "a\\b", "a\nb", "", "🚀"] {
        let literal = ts_string_literal(text);
        assert!(literal.starts_with('\''), "首字符是单引号：{literal:?}");
        assert!(
            literal.ends_with('\'') && literal.len() >= 2,
            "末字符是单引号：{literal:?}"
        );
        assert!(
            !literal.starts_with('"'),
            "MUST NOT 双引号形态：{literal:?}"
        );
    }
}

/// 边界（D45）：空串 → `''`；emoji 原样；超长不 panic；`\0` 与连续 `'''` 不破串。
#[test]
fn ts_string_literal边界() {
    assert_eq!(ts_string_literal(""), "''", "空串合法");
    assert_eq!(ts_string_literal("🚀"), "'🚀'", "emoji 非转义目标（原样）");

    let long = "a".repeat(1200);
    let literal = ts_string_literal(&long);
    assert_eq!(literal.len(), long.len() + 2, "超长不 panic 且长度可判");
    assert!(literal.starts_with('\'') && literal.ends_with('\''));

    // NUL 不在转义目标集内（单引号串内的裸 NUL 仍是合法 TS 字面量）——断言形态不破
    let nul = ts_string_literal("a\u{0}b");
    assert!(
        nul.starts_with('\'') && nul.ends_with('\''),
        "含 NUL 仍是单引号包裹的合法字面量形态：{nul:?}"
    );

    assert_eq!(
        ts_string_literal("'''"),
        "'\\'\\'\\''",
        "每个 `'` 各自转义（不断串）"
    );

    // 双引号无需转义（单引号串内原样保留）
    assert_eq!(
        ts_string_literal("it's a \"quote\""),
        "'it\\'s a \"quote\"'",
        "双引号值原样保留"
    );
}

/// 异常（AC-23 ③ 关键行为 / D45）：`const` 值经 `ts_string_literal` 后产出**合法 TS**；
/// 源码自证零 `format!("'{text}'")` 形态的裸插值。
#[test]
fn render的const值经ts_string_literal() {
    let text =
        render_types(r#"{"Mode": {"oneOf": [{"const": "it's a \"quote\""}, {"const": "a\nb"}]}}"#);
    assert!(
        text.contains(r#"export type Mode = 'it\'s a "quote"' | 'a\nb';"#),
        "两成员各自经转义单点（合法 TS）：\n{text}"
    );

    // 反例：源码内零裸插值形态、`ts_string_literal(` 调用在案
    let source = include_str!("ts.rs");
    assert!(
        !source.contains("format!(\"'{"),
        "零 `format!(\"'{{...}}'\")` 形态的裸插值"
    );
    assert!(
        source.matches("ts_string_literal(").count() >= 2,
        "`ts_string_literal(` 至少两处（定义 + 消费）"
    );

    // 文本内零双引号数组字面量（除契约原文在单引号串内的 `\"`）
    assert!(
        !text.contains("[\""),
        "数组字面量 MUST NOT 用双引号（D29 不动点）：\n{text}"
    );
}

/// 正向（AC-23 ② / D45）：`ts_comment_text` 断行防护。
#[test]
fn ts_comment_text断行防护() {
    assert_eq!(ts_comment_text("a\nb"), "a b", "换行 → 空格");
    assert_eq!(ts_comment_text("a\rb"), "a b", "回车 → 空格");
    assert_eq!(ts_comment_text("a\u{2028}b"), "a b", "U+2028 → 空格");
    assert_eq!(ts_comment_text("a\u{2029}b"), "a b", "U+2029 → 空格");
    assert_eq!(ts_comment_text("a'b"), "a'b", "注释内 `'` 无需转义");
    assert_eq!(ts_comment_text(""), "", "空串不 panic");

    let output = ts_comment_text("x\ny\rz\u{2028}w\u{2029}v");
    for banned in ['\n', '\r', '\u{2028}', '\u{2029}'] {
        assert!(
            !output.contains(banned),
            "输出内零断行字符 {banned:?}：{output:?}"
        );
    }
}

/// 边界（D45）：`modules` 查不到目标时产出的 `// 透传自 <FQN>` 注释经 `ts_comment_text`
/// ——单行、零新增语句；零 `eprintln!`。
#[test]
fn render的透传注释经ts_comment_text() {
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        reexport_def(FQN, "AgentInput", "App.Frontend.Components.Agent.Input"),
        "",
    ));
    let target = EmitTarget {
        kind: crate::api::paths::GeneratedKind::TypeScript,
        form: EntryForm::SingleFile,
        is_public: true,
        modules: BTreeMap::new(),
    };
    let text = render(&contract, &schema, &meta(), &target, &no_schemas());
    let comments: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("// 透传自 "))
        .collect();
    assert_eq!(comments.len(), 1, "透传注释恰一行：\n{text}");
    assert!(
        !comments[0].contains("from '"),
        "查不到目标不产 specifier：{}",
        comments[0]
    );
    assert!(
        !text.contains(&format!("from '{}", "./Agent.Input.i")),
        "MUST NOT 退化到 FQN 末段：\n{text}"
    );

    let source = include_str!("ts.rs");
    assert!(
        !source.contains("eprintln!("),
        "本渲染器零 `eprintln!`（警告单点在 emit/mod.rs；doc 注释里的词面不算）"
    );
    assert!(
        source.matches("ts_comment_text(").count() >= 3,
        "注释拼接均经该单点（头注释循环 + 透传两分支）；实际 {} 处",
        source.matches("ts_comment_text(").count()
    );
}

/// 边界（AC-23 ④ / D45）：`emit/` 内零 `serde_json::to_string` 生成字面量（双引号形态
/// 会破 D29 的 `vp fmt` 不动点）。
#[test]
fn 零serde_json_to_string生成字面量() {
    for (path, source) in [
        ("emit/mod.rs", include_str!("mod.rs")),
        ("emit/rust.rs", include_str!("rust.rs")),
        ("emit/ts.rs", include_str!("ts.rs")),
    ] {
        assert!(
            !source.contains("serde_json::to_string"),
            "`{path}` 内零 `serde_json::to_string`（字面量一律经三个转义单点）"
        );
    }
    // 三个转义单点各恰 1 处 `pub fn`
    let rust_source = include_str!("rust.rs");
    assert_eq!(
        rust_source.matches("pub fn rust_comment_text").count(),
        1,
        "`rust_comment_text` 恰 1 处"
    );
    let ts_source = include_str!("ts.rs");
    assert_eq!(
        ts_source.matches("pub fn ts_string_literal").count(),
        1,
        "`ts_string_literal` 恰 1 处"
    );
    assert_eq!(
        ts_source.matches("pub fn ts_comment_text").count(),
        1,
        "`ts_comment_text` 恰 1 处"
    );
}

// ---------------------------------------------------------------------------
// 出口单形（D46 / AC-24）：五参带签名恰一、零异名孪生、render_scope 私有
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

/// 递归收集产品 `.rs`（排除 `*_test.rs` 与构建产物目录）的（路径，行）二元组。
fn scan_product_rs(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let skip = path
                .file_name()
                .map(|name| name == "target" || name == "node_modules")
                .unwrap_or(false);
            if !skip {
                scan_product_rs(&path, out);
            }
            continue;
        }
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        if !name.ends_with(".rs") || name.ends_with("_test.rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let display = path.to_string_lossy().replace('\\', "/");
        for line in text.lines() {
            out.push((display.clone(), line.to_owned()));
        }
    }
}

/// 正向（AC-24 ① / D46）：`emit/ts.rs` 内**带完整五参签名**的 `pub fn render` **恰 1**
/// 命中（同时钉住「恰一个导出」「五参」「解析表末位」「返回 `String`」；第五
/// 参使签名超 100 字符 ⇒ rustfmt 折成多行，此处按多行形态钉；MUST NOT 只数
/// `^pub fn render\(`）；行为面：同一契约 + 同一 `EmitTarget` 经 `render(..)` 与经
/// `emit::render_target(..)` 分派产出逐字相等（分派零额外语义）。
#[test]
fn render出口单形五参签名恰一() {
    let source = include_str!("ts.rs");
    const SIGNATURE: &str = "pub fn render(\n    contract: &Contract,\n    schema: &Value,\n    meta: &ApiMeta,\n    target: &EmitTarget,\n    _schemas: &BTreeMap<String, Value>,\n) -> String {";
    assert_eq!(
        source.matches(SIGNATURE).count(),
        1,
        "五参单形（解析表末位、返回 `String`）恰 1 处（D46）"
    );
    // 返回 `String`（纯函数、零错误面）：本渲染器不构造 `ApiError`
    assert!(
        !source.contains("ApiError::Contract"),
        "本渲染器不构造契约错误（拦截在上游）"
    );

    // 行为面：直接调用与经 `emit::render_target` 分派逐字相等
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        r#""Item": {"type": "object", "properties": {"a": {"type": "string"}}}"#,
        "",
    ));
    let target = empty_scope();
    let direct = render(&contract, &schema, &meta(), &target, &no_schemas());
    let dispatched =
        crate::api::emit::render_target(&target, &contract, &schema, &meta(), &no_schemas())
            .expect("分派应成功");
    assert_eq!(direct, dispatched, "分派零额外语义（两路逐字相等）");
}

/// 异常（AC-24 ② / D46）：逐产品文件（`rust.rs` / `ts.rs` / `mod.rs` 各一条命令，
/// **MUST NOT 用目录级判据**——目录级会把本文件的用例名与调用面命中算进来）——
/// `fn render_with_root` / `fn render_with_target` **各 0 命中**；「空 scope」由
/// `EmitTarget { modules: BTreeMap::new(), .. }` 表达，MUST NOT 靠第二个函数表达。
#[test]
fn render零异名孪生() {
    for (path, source) in [
        ("emit/rust.rs", include_str!("rust.rs")),
        ("emit/ts.rs", include_str!("ts.rs")),
        ("emit/mod.rs", include_str!("mod.rs")),
    ] {
        for twin in ["fn render_with_root", "fn render_with_target"] {
            assert_eq!(
                source.matches(twin).count(),
                0,
                "`{path}` 内零 `{twin}`（两个异名孪生一并删除，D46）"
            );
        }
    }
}

/// 边界（AC-24 ③ / D46）：`^fn render_scope` 在 `emit/ts.rs` **恰 1** 命中、
/// `pub fn render_scope` **零命中**；唯一消费方是同文件的 `render`（升格即「仅测试
/// 可见的导出」，与 D43 对 `extract::render` 的裁定同款）。
#[test]
fn render_scope保持私有() {
    let source = include_str!("ts.rs");
    assert_eq!(
        source.matches("\nfn render_scope(").count(),
        1,
        "`fn render_scope` 恰 1 处定义"
    );
    assert_eq!(
        source.matches("pub fn render_scope").count(),
        0,
        "MUST NOT 为可测性升格 `render_scope` 的可见性"
    );

    // 唯一消费方是同文件的 `render`：`render_scope(` 的调用点只出现一次且在 `render` 体内
    let render_body = function_body(source, "pub fn render(");
    assert_eq!(
        render_body.matches("render_scope(").count(),
        1,
        "`render` 体内恰一处 `render_scope(` 调用（唯一消费方）"
    );
    let total_calls = source.matches("render_scope(").count();
    assert_eq!(
        total_calls, 2,
        "全文件 `render_scope(` 共 2 处：定义行 + `render` 体内唯一调用"
    );
}

/// 边界（AC-24 ④ / D46）：产品 `.rs`（滤 `*_test.rs`）内 `ts::render(` 的直连面**恰为
/// 分派器一处**（「没有第二个入口」的正面证据；`MUST NOT 用「零命中」作判据`——分派器
/// 本身必然调该函数）。
#[test]
fn 产品侧零直连ts渲染器() {
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut src_tauri = manifest.clone();
    for _ in 0..3 {
        src_tauri.pop();
    }
    let mut hits: Vec<(String, String)> = Vec::new();
    scan_product_rs(&src_tauri.join("crates"), &mut hits);
    scan_product_rs(&src_tauri.join("src"), &mut hits);
    let direct: Vec<&(String, String)> = hits
        .iter()
        .filter(|(_, line)| !line.trim_start().starts_with("//") && line.contains("ts::render("))
        .collect();
    assert_eq!(
        direct.len(),
        1,
        "产品面 `ts::render(` 恰 1 处直连（分派器该分支）：{direct:?}"
    );
    assert!(
        direct[0].0.ends_with("api/emit/mod.rs"),
        "唯一调用点在分派器（实际：{}）",
        direct[0].0
    );

    // 分派面恰两路（`Rust` / `TypeScript` 各一），无第三条分派路径
    let dispatch = include_str!("mod.rs");
    assert_eq!(
        dispatch.matches("rust::render(").count(),
        1,
        "`Rust` 分支恰一路"
    );
    assert_eq!(
        dispatch.matches("ts::render(").count(),
        1,
        "`TypeScript` 分支恰一路"
    );
}

// ---------------------------------------------------------------------------
// value_type 零 x-function 分支（AC-25 ② / D47）
// ---------------------------------------------------------------------------

/// 异常（**AC-25 ②** / D47）：**逐函数体、锚函数**判（**MUST NOT 用文件级 `grep -c`**——
/// `ts.rs` 删前 **3**、删后 **2**（剩 `interface_block` 与 `function_of`），而 `rust.rs`
/// 恒 **3**，两侧合法命中点个数本就不同，任何「相等 / 恰 N」的文件级断言都无区分能力）：
/// `value_type` 体内 `"x-function"` 字面量 **恰 0**（删前 1）；行为面：
/// `{"type":"array","items":{"x-function":…}}` 形态**不再**产出 `((…) => R)[]`——该形态
/// 在 D47 之后装载期即中止、渲染器结构上收不到；`interface_block` 与 `function_of` 两处
/// `x-function` 读取点**仍在**（删的是 `value_type` 体内那一处，不是全部）。
#[test]
fn value_type零x_function分支() {
    let source = include_str!("ts.rs");
    let value_type_body = function_body(source, "fn value_type(");
    assert_eq!(
        value_type_body.matches("\"x-function\"").count(),
        0,
        "`value_type` 体内零 `\"x-function\"` 分支（D47 ②；删前 1）"
    );
    // 两处合法读取点仍在：`properties` 值（interface）与 `api-op` 包裹形态（function_of）
    let interface_body = function_body(source, "fn interface_block(");
    assert!(
        interface_body.contains("\"x-function\""),
        "`interface_block` 的 `x-function` 读取点在案（properties 值分流）"
    );
    let function_of_body = function_body(source, "fn function_of(");
    assert!(
        function_of_body.contains("\"x-function\""),
        "`function_of` 的 `x-function` 读取点在案（`api-op` 包裹形态）"
    );
    // 文件级命中点恰 2（不是判据，只作留痕：两侧个数本就不同 ⇒ MUST NOT 与 rust.rs 比）
    assert_eq!(
        source.matches("get(\"x-function\")").count(),
        2,
        "`ts.rs` 的合法读取点恰 2 处（`interface_block` / `function_of`）"
    );

    // 行为面：字段位 `items` 内的 `x-function` 不产出函数类型
    let text = render_types(
        r#"{"Holder": {"type": "object", "properties": {"boxed": {"type": "array", "items": {"x-function": {"params": [], "returns": {"type": "string"}}}}}}}"#,
    );
    assert!(
        !text.contains("=>"),
        "深层 `x-function` 不给兜底形态（装载期即中止，MUST NOT 出 `((…) => R)[]`）：\n{text}"
    );
    assert!(text.contains("unknown[]"), "`items` 走常规值映射：\n{text}");
}

// ---------------------------------------------------------------------------
// TS 侧 specifier 转义零筛选（D48 / AC-27）
// ---------------------------------------------------------------------------

/// 边界（**D48 / AC-27**）：specifier 是路径文本，可能含空格 / 引号 / 反斜杠 / 换行——
/// 经 `ts_string_literal` 引用后仍是合法 TS；TS 侧**零字符集筛选**（MUST NOT 用
/// `is_module_segment` 判据筛 TS）。
#[test]
fn ts侧specifier转义零筛选() {
    // ① 单文件来源入口：specifier 由入口到入口派生，照常入表
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        reexport_def(FQN, "Archived", FQN),
        "",
    ));
    let expected = paths::ts_import_specifier("views/architecture.tsx", INPUT_ENTRY)
        .expect("两端 TS 入口应派生 specifier");
    let dotted_target = render(
        &contract,
        &schema,
        &meta(),
        &EmitTarget {
            kind: paths::GeneratedKind::TypeScript,
            form: EntryForm::SingleFile,
            is_public: true,
            modules: BTreeMap::from([(
                FQN.to_owned(),
                ModuleRef {
                    module_path: String::new(),
                    ts_specifier: Some(expected.clone()),
                    is_public: true,
                },
            )]),
        },
        &no_schemas(),
    );
    assert_eq!(expected, "./agent/input.i", "单文件来源的 specifier 形态");
    assert!(
        dotted_target.contains(&format!("from '{expected}'")),
        "TS 侧零筛选：specifier 照常入表并按单点产出：\n{dotted_target}"
    );

    // ② 含特殊字符的 specifier：转义后可判、不破 TS 形态（零筛选的必然推论）
    for name in ["it's.tsx", "a\\b.tsx", "a\nb.tsx"] {
        let (contract, schema) = prepare_local(&mirrored_schema_text(
            FQN,
            reexport_def(FQN, "Archived", FQN),
            "",
        ));
        let target = EmitTarget {
            kind: paths::GeneratedKind::TypeScript,
            form: EntryForm::SubdirModule,
            is_public: true,
            modules: BTreeMap::from([(
                FQN.to_owned(),
                ModuleRef {
                    module_path: String::new(),
                    ts_specifier: Some(name.to_owned()),
                    is_public: true,
                },
            )]),
        };
        let text = render(&contract, &schema, &meta(), &target, &no_schemas());
        let literal = ts_string_literal(name);
        assert!(
            text.contains(&format!("from {literal}")),
            "特殊字符经 `ts_string_literal` 转义（name = {name:?}）：\n{text}"
        );
        assert!(
            literal.starts_with('\'') && literal.ends_with('\''),
            "字面量首末单引号：{literal:?}"
        );
    }

    // ③ 源码自证：本文件零 `is_module_segment`（Rust 判据 MUST NOT 筛 TS）
    let source = include_str!("ts.rs");
    assert!(
        !source.contains("is_module_segment"),
        "`emit/ts.rs` 内零 `is_module_segment`（TS 侧字面量可转义，零筛选）"
    );
}

// ---------------------------------------------------------------------------
// 同一 schema 两侧形态收敛（D47 行为面）
// ---------------------------------------------------------------------------

/// 边界（**D47** 行为面）：含 `x-function` 的合法二处（`api-op` 顶层签名 / `$defs` 条目
/// 第一层 `properties` 值）经两侧渲染：TS 出函数类型 `(…) => R`、Rust 出 `pub fn`
/// ——两侧**都**按各自语言的函数形态产出，零「一侧出函数、另一侧出 `serde_json::Value`」
/// 的静默分叉；越界位置（`items` / `additionalProperties` / `oneOf` 分支）在装载期即中
/// 止（本文件结构上收不到）。
#[test]
fn 同一schema两侧形态收敛() {
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        r#""Runner": {"type": "object", "x-class": true, "properties": {"run": {"x-function": {"params": [{"name": "input", "schema": {"type": "string"}}], "returns": {"type": "boolean"}}}}}"#,
        "",
    ));
    let target = EmitTarget {
        kind: paths::GeneratedKind::TypeScript,
        form: EntryForm::SingleFile,
        is_public: true,
        modules: BTreeMap::new(),
    };
    let ts_text = render(&contract, &schema, &meta(), &target, &no_schemas());
    assert!(
        ts_text.contains("run: (input: string) => boolean")
            || ts_text.contains("run(input: string)"),
        "TS 侧按函数形态产出（`x-function` → `(…) => R`）：\n{ts_text}"
    );

    // Rust 侧同源契约：出 `pub fn`（两侧都按函数形态，零静默分叉）
    let rust_target = EmitTarget {
        kind: paths::GeneratedKind::Rust,
        form: EntryForm::Crate,
        is_public: true,
        modules: BTreeMap::new(),
    };
    let rust_text =
        crate::api::emit::rust::render(&contract, &schema, &meta(), &rust_target, &no_schemas());
    assert!(
        rust_text.contains("fn run(&self, input: &str) -> bool;"),
        "Rust 侧同一 schema 出函数签名（class 内为 Protocol trait 方法，零「一侧出函数、另一侧出 Value」）：\n{rust_text}"
    );

    // 越界位置在装载期即中止：本渲染器无位置判据（结构上收不到该输入）
    let source = include_str!("ts.rs");
    for marker in ["x-function 落点", "JSON pointer"] {
        assert!(
            !source.contains(marker),
            "`emit/ts.rs` 内零 `{marker}`（落点闸在装载期）"
        );
    }
}

// ---------------------------------------------------------------------------
// 映射规则查表（D54 ③ / AC-32）：产物文本由资产驱动，非渲染器硬编码
// ---------------------------------------------------------------------------

/// 修改（AC-6）：注入自定义规则表（`Outcome` → `Mapped<{}>`）后渲染 `throw` 两槽 ⇒ 产物仍
/// 为 `{ ok: T } | { err: E }`（不随表变；模板原生硬编码）；`common_type` 保留且产品空表
/// 恒 `None`。
#[test]
fn common_type按表展开且随表变化() {
    use std::collections::BTreeMap;

    use crate::api::CommonRule;

    let source = op_schema(
        FQN,
        "load",
        r#"{"params": [], "returns": {"type": "string"}, "throw": {"type": "string"}}"#,
    );
    let (contract, schema) = prepare_local(&source);

    let mut custom: BTreeMap<String, CommonRule> = BTreeMap::new();
    custom.insert(
        "Outcome".to_owned(),
        CommonRule {
            rust: "Mapped<{}>".to_owned(),
            typescript: "Mapped<{}>".to_owned(),
            degraded: None,
            note: None,
        },
    );
    let mut meta = meta();
    meta.common = custom;
    let text = render(&contract, &schema, &meta, &empty_scope(), &no_schemas());
    assert!(
        text.contains("export type Load = () => { ok: string } | { err: string };"),
        "两槽模板原生硬编码（不随规则表变）：\n{text}"
    );
    assert!(
        !text.contains("Mapped<"),
        "注入的规则表 MUST NOT 渗进两槽模板：\n{text}"
    );
    assert!(
        crate::api::meta().common.is_empty(),
        "`common_type` 仍从 `meta.common` 派生（产品空表恒 `None`）"
    );
}

/// 修改（AC-6）：`meta.common` 空表渲染普通 op / 字段 ⇒ 普通 `type` 分派
/// （`Record<string, unknown>` 兜底、`$ref` 直出）；`throw` 两槽由原生硬编码产生；不 panic；
/// `common_type` 单点在案。
#[test]
fn common_type空表回落普通分派() {
    use std::collections::BTreeMap;

    let source = op_schema(
        FQN,
        "load",
        r##"{"params": [], "returns": {"type": "object"}, "throw": {"$ref": "#/$defs/Err"}}"##,
    );
    let (contract, schema) = prepare_local(&source);
    let mut meta = meta();
    meta.common = BTreeMap::new();
    let text = render(&contract, &schema, &meta, &empty_scope(), &no_schemas());
    assert!(
        text.contains("export type Load = () => { ok: Record<string, unknown> } | { err: Err };"),
        "空表 ⇒ 普通分派 + 原生两槽（不 panic）：\n{text}"
    );
    assert!(
        include_str!("ts.rs").contains("fn common_type"),
        "`common_type` 查表单点在案（空表恒 `None`）"
    );
}

/// 边界（**D58 / AC-34 ①**）：「三字段只读一项」——`ts.rs` 内 `target.path` /
/// `target.element_root` / `target.form` 各 0 命中（前两字段已删，form 已退出 specifier
/// 派生）；specifier 只读 `ModuleRef::ts_specifier`（查表）；来源入口不同 ⇒ specifier 随变。
#[test]
fn 三字段只读一项() {
    let source = include_str!("ts.rs");
    for removed in ["target.path", "target.element_root", "target.form"] {
        assert_eq!(
            source.matches(removed).count(),
            0,
            "`{removed}` 零命中（渲染器不派生形态 / 落点）"
        );
    }
    assert!(
        source.matches("target.modules").count() >= 1,
        "`target.modules` 是本层读取面（≥ 1）"
    );
    assert!(
        source.contains("ts_specifier") && !source.contains("ts_import_specifier("),
        "specifier 只读查表值（派生归 `paths::ts_import_specifier`）"
    );

    // 行为面：同一契约、不同来源入口 ⇒ specifier 随变（派生归单点函数）
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        reexport_def(FQN, "AgentInput", "App.Frontend.Components.Agent.Input"),
        "",
    ));
    let directory = render_root(&contract, &schema, &meta(), "views/architecture/index.ts");
    let single = render_root(&contract, &schema, &meta(), "views/architecture.tsx");
    let directory_specifier =
        paths::ts_import_specifier("views/architecture/index.ts", INPUT_ENTRY)
            .expect("两端 TS 入口应派生 specifier");
    let single_specifier = paths::ts_import_specifier("views/architecture.tsx", INPUT_ENTRY)
        .expect("两端 TS 入口应派生 specifier");
    assert!(
        directory.contains(&format!("from '{directory_specifier}'")),
        "目录来源：
{directory}"
    );
    assert!(
        single.contains(&format!("from '{single_specifier}'")),
        "单文件来源：
{single}"
    );
    assert_ne!(directory, single, "来源入口是 specifier 的唯一输入");
}

/// 修改（AC-6）：渲染器产品面自证——`emit/ts.rs` 代码面含原生两槽 `{ ok:` / `{ err:`
/// 拼装（`return_text` 单点）；零 `Outcome` / 旧模板串 `{ ok: {} } | { err: string }`；
/// `function_type` 经 `return_text`；`common_type` 查表单点在案。
#[test]
fn 渲染器产品面零硬编码映射串() {
    let source = include_str!("ts.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();

    assert_eq!(
        code.iter().filter(|line| line.contains("{ ok:")).count(),
        1,
        "两槽模板原生硬编码在 `return_text` 一处"
    );
    for forbidden in ["Outcome", "{ ok: {} } | { err: string }"] {
        assert_eq!(
            code.iter().filter(|line| line.contains(forbidden)).count(),
            0,
            "渲染器产品面零 `{forbidden}` 残留"
        );
    }
    assert_eq!(
        source.matches("Outcome").count(),
        0,
        "整文件（含 doc）零 `Outcome` 指称"
    );
    assert!(source.contains("fn common_type"), "查表单点在案（D54 ③）");

    let function_type = source
        .split_once("fn function_type(function: &Value, scope: &Scope<'_>) -> String {")
        .expect("`function_type` 在案")
        .1
        .split_once("\n}\n")
        .expect("`function_type` 体收口")
        .0;
    assert!(
        function_type.contains("return_text(function, scope)"),
        "`function_type` 经 `return_text`（不做第二份拼装）：\n{function_type}"
    );
}

// ---------------------------------------------------------------------------
// 演练草案金样与泄漏面（AC-2 / AC-1 泄漏面 / AC-4）
// ---------------------------------------------------------------------------

/// 演练草案金样（explore D.1 改写为降级词表形态）：三处 `x-common.degraded` 落在
/// `send` 参数位 / `session` 属性位 / `sessions.items`，nullable 与可选两轴同时在场。
fn golden_types() -> &'static str {
    r##"{
  "AskAnswerActions": {
    "type": "object",
    "properties": {
      "onAnswer": {
        "x-function": {
          "params": [{ "name": "text", "schema": { "type": "string" } }],
          "returns": { "type": "boolean" }
        }
      },
      "pendingToolCallId": { "$ref": "#/$defs/SessionSummary" }
    },
    "required": ["onAnswer"]
  },
  "AgentSessionActions": {
    "type": "object",
    "properties": {
      "running": { "type": "boolean" },
      "loading": { "type": "boolean" },
      "steering": { "type": "boolean" },
      "send": {
        "x-function": {
          "params": [
            {
              "name": "input",
              "schema": { "type": ["string", "null"], "x-common": { "degraded": "crossLanguage" } }
            }
          ],
          "returns": { "type": "boolean" }
        }
      },
      "stop": { "x-function": { "params": [], "returns": { "type": "boolean" } } },
      "steer": {
        "x-function": {
          "params": [{ "name": "text", "schema": { "type": "string" } }],
          "returns": { "type": "boolean" }
        }
      }
    },
    "required": ["running", "loading", "steering", "send", "stop", "steer"]
  },
  "AgentSessionViewProps": {
    "type": "object",
    "properties": {
      "root": { "type": "string" },
      "sessionId": { "type": "string" },
      "refreshKey": { "type": "integer" },
      "session": {
        "anyOf": [{ "$ref": "#/$defs/SessionSummary" }, { "type": "null" }],
        "x-common": { "degraded": "noElement" }
      },
      "onDismiss": { "x-function": { "params": [], "returns": { "type": "boolean" } } }
    }
  },
  "SessionPanelState": {
    "type": "object",
    "properties": {
      "sessions": {
        "type": "array",
        "items": {
          "anyOf": [{ "$ref": "#/$defs/SessionSummary" }, { "type": "null" }],
          "x-common": { "degraded": "noElement" }
        }
      },
      "total": { "type": "integer" },
      "listOpen": { "type": "boolean" },
      "canStart": { "type": "boolean" },
      "note": { "type": "string" }
    },
    "required": ["sessions", "total", "listOpen", "canStart"]
  },
  "SessionSummary": {
    "type": "object",
    "properties": { "id": { "type": "string" }, "total": { "type": "integer" } },
    "required": ["id"]
  }
}"##
}

/// 正向（AC-2 金样）：演练草案 fixture 的 nullable 字段全部落 `| null`、可选字段只落
/// `?`，interface 文本 `unknown` 零命中（九组语料的泄漏面在此 fixture 上复验一次）。
#[test]
fn render的演练草案金样() {
    let text = render_types(golden_types());

    // 显式 null（数组元素位 / anyOf-null）全部落 `| null`，且元素位加括号
    assert!(
        text.contains("sessions: (SessionSummary | null)[];"),
        "数组元素位可空 → `(T | null)[]`：\n{text}"
    );
    assert!(
        text.contains("session?: SessionSummary | null;"),
        "anyOf-null 属性位 → `session?: T | null`：\n{text}"
    );
    assert!(
        text.contains("send: (input: string | null) => boolean;"),
        "`x-function` 参数位的显式 null → `| null`，字段零 `?`：\n{text}"
    );
    // 可选轴只落 `?`
    for line in [
        "pendingToolCallId?: SessionSummary;",
        "note?: string;",
        "total?: number;",
    ] {
        assert!(text.contains(line), "可选字段只落 `?`（{line}）：\n{text}");
    }
    // 必填位裸类型
    assert!(
        text.contains("onAnswer: (text: string) => boolean;"),
        "必填方法字段零 `?`：\n{text}"
    );

    assert!(
        !text.contains("unknown"),
        "金样 interface 文本 `unknown` 零命中：\n{text}"
    );
    assert!(
        !text.contains("| null | null"),
        "叠加后 `| null` 至多一次：\n{text}"
    );
    // 纯 `null` 档（TS `null`）由 `render的纯null档` 钉住：本金样与 Rust 侧共用同一
    // fixture，而 Rust 的纯 null 兜底是 `serde_json::Value`（金样要求零泄漏），故不混入
}

/// 边界（AC-4 否决项 / 格式化器不动点）：interface 字段行不以 `'` 开头（零引号键）；
/// 同一输入两次渲染逐字相等；文本为格式化器不动点（零尾随空白、无 tab、单引号
/// 字面量）。
#[test]
fn render的interface字段零引号键与不动点() {
    let first = render_types(golden_types());
    let second = render_types(golden_types());
    assert_eq!(first, second, "同一输入两次渲染逐字相等");

    let fields: Vec<&str> = first
        .lines()
        .filter(|line| line.starts_with("  ") && line.trim_end().ends_with(';'))
        .collect();
    assert!(!fields.is_empty(), "interface 字段行在案：\n{first}");
    for line in fields {
        assert!(
            !line.trim_start().starts_with('\''),
            "字段行 MUST NOT 以引号键起手（`'data-testid'` 类形态零产出）：{line:?}"
        );
        assert!(!line.contains("':"), "字段行零引号键形态：{line:?}");
    }

    for line in first.lines() {
        assert_eq!(line, line.trim_end(), "零尾随空白：{line:?}");
        assert!(!line.contains('\t'), "零 tab 缩进：{line:?}");
    }
    assert!(first.ends_with('\n'), "末尾以换行收束");
    assert!(!first.contains("[\""), "数组字面量一律单引号：\n{first}");
}

/// 异常（AC-1 泄漏面，逐组 9 组）：九组 nullable 语料逐组取渲染文本，`unknown` 零命中
/// ——判据认得而渲染不认得即在此暴露。
#[test]
fn render的九组nullable语料零unknown() {
    let corpus = [
        ("类型数组含 null", r#"{"type": ["string", "null"]}"#, true),
        (
            "三元素类型数组",
            r#"{"type": ["string", "integer", "null"]}"#,
            true,
        ),
        (
            "anyOf 含 null",
            r#"{"anyOf": [{"type": "string"}, {"type": "null"}]}"#,
            true,
        ),
        (
            "oneOf 含 null",
            r#"{"oneOf": [{"type": "integer"}, {"type": "null"}]}"#,
            true,
        ),
        (
            "非 required 叠加显式 null",
            r#"{"type": ["string", "null"]}"#,
            false,
        ),
        (
            "数组元素位可空",
            r#"{"type": "array", "items": {"type": ["string", "null"]}}"#,
            true,
        ),
        ("必填字段（可选轴）", r#"{"type": "string"}"#, true),
        ("可选字段（可选轴）", r#"{"type": "string"}"#, false),
        ("纯 null 档", r#"{"type": "null"}"#, true),
    ];
    assert_eq!(corpus.len(), 9, "语料九组（6 可空 + 2 可选 + 1 纯 null）");
    for (label, fragment, required) in corpus {
        let text = render_types(&holder_types(fragment, required));
        assert!(
            !text.contains("unknown"),
            "{label}：渲染文本 `unknown` 零命中（泄漏面即失败）：\n{text}"
        );
    }
}

/// 边界（D41 / 接线后 doc 面）：`ts.rs` 的 specifier 只读查表 `ts_specifier`，派生归
/// `paths::ts_import_specifier`；「待接线」留白字样已随接线退役。
#[test]
fn ts渲染器doc接线specifier() {
    let source = include_str!("ts.rs");
    assert!(
        source.contains("ts_specifier"),
        "specifier 读取面是 `ModuleRef.ts_specifier`"
    );
    assert!(
        !source.contains("entry_form"),
        "旧词形 `entry_form` 零命中（含注释）"
    );
    assert!(
        !source.contains("待接线") && !source.contains("MUST NOT 当既有真值"),
        "接线后零「待接线 / 非真值」留白字样"
    );

    // 行为面：入口到入口逐值
    for (from, to, expected) in [
        ("src/api/mod.ts", "src/api/drift/mod.ts", "./drift/mod.i"),
        ("src/api/mod.ts", "src/api/input.ts", "./input.i"),
        ("src/api/mod.ts", "src/other/index.ts", "../other/index.i"),
    ] {
        assert_eq!(
            paths::ts_import_specifier(from, to).as_deref(),
            Some(expected),
            "入口到入口 specifier（{from} → {to}）"
        );
    }
}

// ---------------------------------------------------------------------------
// class 的实例 interface 与构造器 interface（统一导出模型）
// ---------------------------------------------------------------------------

/// 正向（class 渲染正例）：`Store` 条目（`count` 方法 + `x-constructor` + 两 static）⇒
/// 实例 interface 之后紧跟构造器 interface，成员行序 `new` → static 声明序；两块之间恰
/// 一空行；整块逐字。
#[test]
fn render构造器interface正例() {
    let text = render_types(
        r##"{
  "Store": {
    "type": "object",
    "x-class": true,
    "properties": {"count": {"x-function": {}}},
    "x-constructor": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}]}},
    "x-static": {
      "open": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}], "returns": {"$ref": "#/$defs/Store"}}},
      "default_path": {"x-function": {"returns": {"type": "string"}}}
    }
  }
}"##,
    );
    assert!(
        text.contains(
            "export interface Store {\n  count: () => void;\n}\n\nexport interface StoreConstructor {\n  \
             new (path: string): Store;\n  open (path: string): Store;\n  default_path (): string;\n}\n"
        ),
        "实例 interface 与构造器 interface 逐字（一空行、2 空格缩进、new 在前）：\n{text}"
    );
}

/// 正向（class 渲染单项产出）：仅 `x-constructor` ⇒ 构造器 interface 只有 `new` 一行、
/// **零实例 interface**（空 `properties` 的类没有实例形状，`new` 返回位落 `unknown`）；
/// 仅 `x-static` ⇒ 补隐式零参 `new`（TS 未声明构造器时语言自动提供零参构造）再逐成员
/// 一行，自引用工厂的返回位同样落 `unknown`；`properties` 有成员时实例 interface 在先。
#[test]
fn render构造器interface单项产出() {
    let constructor_only = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-constructor": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}]}}}}"#,
    );
    assert!(
        constructor_only
            .contains("export interface StoreConstructor {\n  new (path: string): unknown;\n}\n"),
        "仅 ctor ⇒ 构造器 interface 只有 new、返回 unknown：\n{constructor_only}"
    );
    assert!(
        !constructor_only.contains("export interface Store {"),
        "空 properties ⇒ 零实例 interface：\n{constructor_only}"
    );

    let statics_only = render_types(
        r##"{"Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"returns": {"$ref": "#/$defs/Store"}}}, "default_path": {"x-function": {"returns": {"type": "string"}}}}}}"##,
    );
    assert!(
        statics_only.contains(
            "export interface StoreConstructor {\n  new (): unknown;\n  open (): unknown;\n  default_path (): string;\n}\n"
        ),
        "仅 static ⇒ 隐式零参 new 在首、自引用工厂落 unknown：\n{statics_only}"
    );
    assert_eq!(
        statics_only.matches("  new (").count(),
        1,
        "零参 new 恰一行（显式构造缺省时补隐式）：\n{statics_only}"
    );
    assert!(
        !statics_only.contains("export interface Store {"),
        "空 properties ⇒ 零实例 interface：\n{statics_only}"
    );

    let with_members = render_types(
        r##"{"Store": {"type": "object", "x-class": true, "properties": {"count": {"type": "integer"}}, "x-static": {"open": {"x-function": {"returns": {"$ref": "#/$defs/Store"}}}}}}"##,
    );
    assert!(
        with_members.contains(
            "export interface Store {\n  count?: number;\n}\n\nexport interface StoreConstructor {\n  new (): Store;\n  open (): Store;\n}\n"
        ),
        "properties 有成员 ⇒ 实例 interface 在先、返回本类型：\n{with_members}"
    );

    let explicit = render_types(
        r##"{"Store": {"type": "object", "x-class": true, "properties": {"count": {"type": "integer"}}, "x-constructor": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}]}}, "x-static": {"open": {"x-function": {"params": [], "returns": {"$ref": "#/$defs/Store"}}}}}}"##,
    );
    assert!(
        explicit.contains("  new (path: string): Store;\n  open (): Store;\n"),
        "显式构造在场 ⇒ 不补隐式零参 new：\n{explicit}"
    );
    assert_eq!(
        explicit.matches("  new (").count(),
        1,
        "显式与隐式不同时出现：\n{explicit}"
    );
}

/// 边界（class 渲染的零成员面）：无 ctor / static 的 `x-class` ⇒ **零**构造器 interface
/// （空 interface 是幽灵类型；隐式零参 `new` 只随 `x-static` 在场补齐）；非 class 的
/// object 条目同样零 `<名>Constructor`。
#[test]
fn render零成员class零构造器interface() {
    for definition in [
        r#"{"Marker": {"type": "object", "x-class": true, "properties": {}}}"#,
        r#"{"Marker": {"type": "object", "x-class": true, "properties": {}, "x-static": {}}}"#,
    ] {
        let text = render_types(definition);
        assert!(
            text.contains("export interface Marker {}\n") && !text.contains("MarkerConstructor"),
            "零成员 class ⇒ 空实例、零构造器 interface：\n{text}"
        );
    }
    for definition in [
        r#"{"Item": {"type": "object", "properties": {"a": {"type": "string"}}}}"#,
        r#"{"Unit": {"type": "object", "properties": {}}}"#,
        r#"{"Dict": {"type": "object", "additionalProperties": {"type": "string"}}}"#,
    ] {
        let text = render_types(definition);
        assert!(
            !generated_body(&text).contains("Constructor"),
            "非 class 条目零构造器 interface（{definition}）：\n{text}"
        );
    }
}

/// 边界（值声明成员签名）：ctor `params` 缺省 ⇒ `new (): unknown;`（空 `properties` 的类
/// 无实例 interface，返回位落 `unknown`）；100 参 ⇒ 一行内逗号连接、零尾逗号；成员名
/// 1200 字符 ⇒ 行内含该名；`returns` 缺省 ⇒ `: void`。
#[test]
fn render值声明成员签名边界() {
    let bare = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-constructor": {"x-function": {}}}}"#,
    );
    assert!(bare.contains("  new (): unknown;\n"), "ctor 零参：\n{bare}");

    let params: Vec<serde_json::Value> = (0..100)
        .map(|index| serde_json::json!({"name": format!("p{index}"), "schema": {"type": "string"}}))
        .collect();
    let definition = serde_json::json!({
        "Store": {"type": "object", "x-class": true, "x-constructor": {"x-function": {"params": params}}}
    });
    let wide = render_types(&definition.to_string());
    let line = wide
        .lines()
        .find(|line| line.contains("  new ("))
        .unwrap_or_else(|| panic!("应产值声明 new 行：\n{wide}"));
    assert_eq!(line.matches(", ").count(), 99, "100 参逗号连接：{line}");
    assert!(line.ends_with("): unknown;"), "零尾逗号且闭合：{line}");

    let long = "a".repeat(1200);
    let mut statics = serde_json::Map::new();
    statics.insert(long.clone(), serde_json::json!({"x-function": {}}));
    let definition = serde_json::json!({
        "Store": {
            "type": "object",
            "x-class": true,
            "x-static": serde_json::Value::Object(statics),
        }
    });
    let text = render_types(&definition.to_string());
    assert!(
        text.contains(&format!("  {long} (): void;")),
        "超长成员名在行内且 returns 缺省 ⇒ void"
    );
}

/// 异常（渲染期零判据）：`params` 值非数组 ⇒ 空串、零 panic；参数项缺 `schema` 且缺
/// `type` ⇒ `unknown` 兜底。
#[test]
fn render值声明参数兜底() {
    for declaration in [
        r#"{"x-function": {"params": "oops"}}"#,
        r#"{"x-function": {"params": {"a": 1}}}"#,
        r#"{"x-function": {"params": null}}"#,
    ] {
        let text = render_types(&format!(
            r#"{{"Store": {{"type": "object", "x-class": true, "x-constructor": {declaration}}}}}"#
        ));
        assert!(
            text.contains("  new (): unknown;\n"),
            "非法 params ⇒ 空串（{declaration}）：\n{text}"
        );
    }

    let unknown = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-constructor": {"x-function": {"params": [{"name": "raw"}]}}}}"#,
    );
    assert!(
        unknown.contains("  new (raw: unknown): unknown;\n"),
        "缺 schema / type ⇒ unknown 兜底：\n{unknown}"
    );
}

/// 正向（参数面）：`optional: true` ⇒ `path: string | null`（`nullable_of` 单点包装，与字段面 `?` 分立）；
/// `params[].name` 缺省回退 `arg`；参数 `schema` 缺省回退 param 自身。
#[test]
fn render值声明参数面() {
    let optional = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}, "optional": true}]}}}}}"#,
    );
    assert!(
        optional.contains("  open (path: string | null): void;\n"),
        "可选参经 `| null` 单点包装（与字段面 `?` 分立）：\n{optional}"
    );

    let fallback = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"params": [{"type": "integer"}]}}}}}"#,
    );
    assert!(
        fallback.contains("  open (arg: number): void;\n"),
        "缺 name ⇒ arg；schema 缺省回退 param 自身：\n{fallback}"
    );
}

/// 边界（params 四臂）：缺省 / `[]` ⇒ 空串；单元素 ⇒ `path: string`；100 元素 ⇒ 逗号连接。
#[test]
fn render值声明params四臂() {
    let bare = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {}}}}}"#,
    );
    assert!(bare.contains("  open (): void;\n"), "params 缺省：\n{bare}");

    let empty = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"params": []}}}}}"#,
    );
    assert!(
        empty.contains("  open (): void;\n"),
        "params 为空：\n{empty}"
    );

    let single = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}]}}}}}"#,
    );
    assert!(
        single.contains("  open (path: string): void;\n"),
        "单参：\n{single}"
    );

    let params: Vec<serde_json::Value> = (0..100)
        .map(|index| serde_json::json!({"name": format!("p{index}"), "schema": {"type": "string"}}))
        .collect();
    let definition = serde_json::json!({
        "Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"params": params}}}}
    });
    let wide = render_types(&definition.to_string());
    let line = wide
        .lines()
        .find(|line| line.contains("  open ("))
        .unwrap_or_else(|| panic!("应产值声明成员行：\n{wide}"));
    assert_eq!(line.matches(", ").count(), 99, "100 参逗号连接：{line}");
    assert!(line.ends_with("): void;"), "零尾逗号且闭合：{line}");
}

/// 异常（返回位兜底）：`returns` 为非法值（标量 / `null`）⇒ `unknown` 兜底、零 panic；
/// `async` 值非布尔 ⇒ 不算异步（只认 `true`）。
#[test]
fn render值声明返回位兜底() {
    for returns in ["42", "null"] {
        let text = render_types(&format!(
            r#"{{"Store": {{"type": "object", "x-class": true, "x-static": {{"open": {{"x-function": {{"returns": {returns}}}}}}}}}}}"#
        ));
        assert!(
            text.contains("  open (): unknown;\n"),
            "非法 returns ⇒ unknown（{returns}）：\n{text}"
        );
    }

    let async_string = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"async": "true", "returns": {"type": "string"}}}}}}"#,
    );
    assert!(
        async_string.contains("  open (): string;\n"),
        "非布尔 async 不算异步：\n{async_string}"
    );
}

/// 正向（返回面）：`async: true` ⇒ `Promise<R>`；`returns` 缺省 ⇒ `void`；`returns` 为
/// `$ref` ⇒ 末段名（无实例 interface 的类自引用 ⇒ `unknown`）；显式 null ⇒ `T | null`
/// 至多一次。
#[test]
fn render值声明返回面() {
    let asynchronous = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"async": true, "returns": {"type": "string"}}}}}}"#,
    );
    assert!(
        asynchronous.contains("  open (): Promise<string>;\n"),
        "async ⇒ Promise<R>：\n{asynchronous}"
    );

    let reference = render_types(
        r##"{"Point": {"type": "object", "x-class": true, "properties": {"x": {"type": "integer"}}, "x-static": {"origin": {"x-function": {"returns": {"$ref": "#/$defs/Point"}}}}}}"##,
    );
    assert!(
        reference.contains("  origin (): Point;\n"),
        "`$ref` ⇒ 末段名（有实例 interface 时）：\n{reference}"
    );

    let opaque_reference = render_types(
        r##"{"Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"returns": {"$ref": "#/$defs/Store"}}}}}}"##,
    );
    assert!(
        opaque_reference.contains("  open (): unknown;\n"),
        "无实例 interface 的类自引用 ⇒ `unknown`：\n{opaque_reference}"
    );

    let nullable = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"returns": {"type": ["string", "null"]}}}}}}"#,
    );
    assert!(
        nullable.contains("  open (): string | null;\n"),
        "显式 null ⇒ `T | null` 一次：\n{nullable}"
    );
    assert!(
        !nullable.contains("| null | null"),
        "`| null` 至多一次：\n{nullable}"
    );
}

/// 修改（AC-6）：interface 成员位与 `x-static` 值声明位都读 `throw` 出两槽
/// （`common_type(function, …)` 的整签名包装空转不影响）。
#[test]
fn render值声明不套整签名包装() {
    let text = render_types(
        r#"{"Store": {
  "type": "object",
  "x-class": true,
  "properties": {"load": {"x-function": {"params": [], "returns": {"type": "string"}, "throw": {"type": "string"}}}},
  "x-static": {"load": {"x-function": {"params": [], "returns": {"type": "string"}, "throw": {"type": "string"}}}}
}}"#,
    );
    assert!(
        text.contains("  load: () => { ok: string } | { err: string };\n"),
        "interface 成员位（`function_type`）出两槽：\n{text}"
    );
    assert!(
        text.contains("  load (): { ok: string } | { err: string };\n"),
        "值声明位（`return_text` 直出）同形：\n{text}"
    );
    assert!(!text.contains("outcome"), "产物零 `outcome` 指称：\n{text}");
}

/// 正向（方法成员形态）：`(input: string) => boolean`（整签名包装未命中）；零参零返回 ⇒
/// `() => void`。
#[test]
fn render方法成员形态() {
    let method = render_types(
        r#"{"Runner": {"type": "object", "x-class": true, "properties": {"run": {"x-function": {"params": [{"name": "input", "schema": {"type": "string"}}], "returns": {"type": "boolean"}}}}}}"#,
    );
    assert!(
        method.contains("  run: (input: string) => boolean;\n"),
        "方法成员签名逐字：\n{method}"
    );

    let bare = render_types(
        r#"{"Runner": {"type": "object", "x-class": true, "properties": {"run": {"x-function": {}}}}}"#,
    );
    assert!(
        bare.contains("  run: () => void;\n"),
        "零参零返回：\n{bare}"
    );
}

/// 异常（`function_type` 兜底）：函数对象为标量 / `null`（绕过写闸直喂）⇒ `() => void`
/// 兜底、零 panic；`common_type` 命中但本语言槽位为空 ⇒ 回退普通签名。
#[test]
fn render方法成员兜底() {
    for function in ["42", "null"] {
        let text = render_types(&format!(
            r#"{{"Runner": {{"type": "object", "x-class": true, "properties": {{"run": {{"x-function": {function}}}}}}}}}"#
        ));
        assert!(
            text.contains("  run: () => void;\n"),
            "非法函数对象 ⇒ `() => void` 兜底（{function}）：\n{text}"
        );
    }
}

/// 正向（统一导出模型）：`x-class` 条目的数据字段按字段面渲染（`required` →
/// `{field}: T`，否则 `{field}?: T`；属性可变、零 `readonly`）；`x-constructor` 带
/// `returns` / `async: true` 仍不被构造器 interface 读取，空 `properties` 的类 `new`
/// 返回位落 `unknown`。
#[test]
fn render界面块字段与方法并存() {
    let optional = render_types(
        r#"{"Gate": {"type": "object", "x-class": true, "properties": {"count": {"type": "integer"}, "run": {"x-function": {}}}}}"#,
    );
    assert!(
        optional.contains("  count?: number;\n") && optional.contains("  run: () => void;\n"),
        "非 required 字段按可选字段面渲染：\n{optional}"
    );

    let required = render_types(
        r#"{"Gate": {"type": "object", "x-class": true, "properties": {"count": {"type": "integer"}}, "required": ["count"]}}"#,
    );
    assert!(
        required.contains("  count: number;\n"),
        "required 字段出必填属性：\n{required}"
    );

    let illegal_constructor = render_types(
        r#"{"Store": {"type": "object", "x-class": true, "x-constructor": {"x-function": {"returns": {"type": "string"}, "async": true}}}}"#,
    );
    assert!(
        illegal_constructor.contains("  new (): unknown;\n"),
        "构造器的 returns / async 不被值声明读取：\n{illegal_constructor}"
    );
}

/// 边界（`interface_block` 超大 body）：100 成员 ⇒ 逐行 2 空格缩进；实例 interface 的 `}`
/// 与构造器 interface 之间恰一空行；零字段类 ⇒ `export interface T {}` 单行形态。
#[test]
fn render界面块百成员body() {
    let mut properties = serde_json::Map::new();
    for index in 0..100 {
        properties.insert(format!("m{index}"), serde_json::json!({"x-function": {}}));
    }
    let definition = serde_json::json!({
        "Wide": {
            "type": "object",
            "x-class": true,
            "properties": serde_json::Value::Object(properties),
            "x-constructor": {"x-function": {"params": []}},
        }
    });
    let text = render_types(&definition.to_string());
    let start = text
        .find("export interface Wide {")
        .unwrap_or_else(|| panic!("应产 interface 头：\n{text}"));
    let end = text
        .find("export interface WideConstructor {")
        .unwrap_or_else(|| panic!("应产构造器 interface 头：\n{text}"));
    let body = &text[start..end];
    assert!(
        body.ends_with("}\n\n"),
        "实例 interface 与构造器 interface 之间恰一空行：\n{body}"
    );
    let body = body.trim_end();

    let lines: Vec<&str> = body.lines().collect();
    assert_eq!(
        lines.first().copied(),
        Some("export interface Wide {"),
        "头行"
    );
    assert_eq!(lines.last().copied(), Some("}"), "尾行为闭合括号");
    assert_eq!(
        lines.len() - 2,
        100,
        "100 成员逐行在 body（实际 {} 行）",
        lines.len()
    );
    for line in &lines[1..lines.len() - 1] {
        assert!(
            line.starts_with("  ") && !line.starts_with("   "),
            "成员缩进 2 空格：{line:?}"
        );
        assert!(line.ends_with(';'), "成员行以分号收束：{line:?}");
    }

    let empty = render_types(r#"{"Gate": {"type": "object", "x-class": true, "properties": {}}}"#);
    assert!(
        empty.contains("export interface Gate {}\n"),
        "零字段类 ⇒ 单行 interface：\n{empty}"
    );
}

/// 回归（精确计数）：`ts.rs` 内 `get("x-function")` 文本出现次数恒 **2**
/// （`interface_block` + `function_of`），值声明成员读取只走 `function_of`；三函数入口形态
/// 不变。
#[test]
fn ts的x_function读取点恒二() {
    let source = include_str!("ts.rs");
    assert_eq!(
        source.matches("get(\"x-function\")").count(),
        2,
        "`x-function` 读取点恒 2（interface 成员 + `function_of`）"
    );
    for signature in [
        "fn interface_block(",
        "fn function_type(",
        "fn function_of(",
    ] {
        assert_eq!(
            source.matches(signature).count(),
            1,
            "`{signature}` 单点定义且在案"
        );
    }
    assert!(
        !source.contains("eprintln!("),
        "本文件零 `eprintln!`（警告单点在 `emit/mod.rs`）"
    );
}

/// 回归（AC-3 零产出侧 + 幂等）：object 条目与无新键的 `x-class` 条目 ⇒ 全文零
/// `export declare const`；`x-static` 值写成非对象（绕过写闸直喂）⇒ 不产该成员、零 panic；
/// 同一 schema 两次渲染逐字相等。
#[test]
fn render零产出与幂等() {
    let source = mirrored_schema_text(
        FQN,
        r##""Item": {"type": "object", "properties": {"a": {"type": "string"}}},
            "Unit": {"type": "object", "properties": {}},
            "Marker": {"type": "object", "x-class": true, "properties": {}},
            "Scalar": {"type": "integer"},
            "Choice": {"oneOf": [{"const": "a"}, {"const": "b"}]},
            "Variant": {"oneOf": [{"type": "string"}, {"type": "integer"}]}"##,
        "",
    );
    let first = render_source(&source);
    let second = render_source(&source);
    assert_eq!(first, second, "同一 schema 两次渲染逐字相等");
    assert!(
        !first.contains("export declare const"),
        "非类 / 无构造通路的条目零值声明：\n{first}"
    );

    let illegal =
        render_types(r#"{"Store": {"type": "object", "x-class": true, "x-static": "oops"}}"#);
    assert!(
        !illegal.contains("export declare const"),
        "`x-static` 非对象 ⇒ 零值声明、零 panic：\n{illegal}"
    );
}

// ---------------------------------------------------------------------------
// 契约词汇的「类型出生能力」：字面量联合、旧形态退役、键名不派生（AC-3 / AC-4）
// ---------------------------------------------------------------------------

/// 异常（AC-3）：非字符串 `const`（数字 / 布尔）⇒ `to_string()` 原样（TS 字面量类型都不必
/// 加引号）；字符串 `const` 的控制字符仍逐字符经 `ts_string_literal`。
#[test]
fn render的const标量字面量原样() {
    let numbers = render_types(r#"{"Rank": {"oneOf": [{"const": 1}, {"const": 2}]}}"#);
    assert!(
        numbers.contains("export type Rank = 1 | 2;"),
        "数字 `const` 原样（不加引号）：\n{numbers}"
    );

    let flags = render_types(r#"{"Flag": {"oneOf": [{"const": true}, {"const": false}]}}"#);
    assert!(
        flags.contains("export type Flag = true | false;"),
        "布尔 `const` 原样：\n{flags}"
    );

    let controls =
        render_types("{\"Tick\": {\"oneOf\": [{\"const\": \"a\\rb\"}, {\"const\": \"a\\tb\"}, {\"const\": \"a\\u2028b\"}]}}");
    assert!(
        controls.contains("export type Tick = 'a\\rb' | 'a\\tb' | 'a\\u2028b';"),
        "控制字符逐字符经 `ts_string_literal`（合法 TS）：\n{controls}"
    );
}

/// 边界（AC-3）：单 `const` 分支 ⇒ 无悬垂 `|`；`>1000` 字符的 `const` 文本 ⇒ 单行产出不
/// panic；空 union 落 `never`（既有 `union_of` 口径）。
#[test]
fn render的字面量联合单分支与超长值() {
    let single = render_types(r#"{"Only": {"oneOf": [{"const": "a"}]}}"#);
    assert!(
        single.contains("export type Only = 'a';"),
        "单分支零悬垂 `|`：\n{single}"
    );
    assert!(
        !single.contains("'a' |"),
        "单分支 MUST NOT 出悬垂竖线：\n{single}"
    );

    let long = "长".repeat(1001);
    let text = render_types(&format!(
        r#"{{"Wide": {{"oneOf": [{{"const": "{long}"}}]}}}}"#
    ));
    let line = text
        .lines()
        .find(|line| line.starts_with("export type Wide"))
        .unwrap_or_else(|| panic!("超长值仍产出单条声明：\n{text}"));
    assert!(
        line.chars().count() > 1000 && line.trim_end() == line,
        "超长 `const` 单行产出（不折行、零尾随空白）：{}",
        line.chars().count()
    );
}

/// 正向（AC-4 / AC-3 旧形态退役）：封闭枚举**正文**零 `enum` 关键字、零 `as const` 数组、
/// 零同名值对象（`export const`）、零逐值 JSDoc；源码面 `enum_block` 零命中、`type_block`
/// 内零 `"enum"` 数组触发支。
///
/// 比对面是 [`generated_body`]：头注释现在教 `export const` 实现形态，全文判会把使用说明
/// 误读成产物。
#[test]
fn render的旧枚举形态已整体退役() {
    let text = render_types(
        r#"{"Mode": {"oneOf": [{"const": "off", "description": "关"}, {"const": "on", "description": "开"}]}}"#,
    );
    let body = generated_body(&text);
    for forbidden in [
        "enum ",
        "as const",
        "(typeof ",
        "export const",
        "/**",
        "// 关",
    ] {
        assert!(
            !body.contains(forbidden),
            "正文零 `{forbidden}`（旧形态与逐值注释一并退役）：\n{text}"
        );
    }
    assert!(
        text.contains("export type Mode = 'off' | 'on';"),
        "唯一形态是字面量联合：\n{text}"
    );

    let source = include_str!("ts.rs");
    assert_eq!(
        source.matches("enum_block").count(),
        0,
        "`enum_block` 零命中（函数已删）"
    );
    let code_lines: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert!(
        !code_lines.iter().any(|line| line.contains("as const")),
        "源码代码面零 `as const` 产出点（仅注释可提旧形态）"
    );
    let type_body = function_body(source, "fn type_block(");
    assert!(
        !type_body.contains("\"enum\""),
        "`type_block` 内零 `\"enum\"` 数组触发支：\n{type_body}"
    );
}

/// 正向（AC-5 对照面）：TS 侧**不派生字段名**——camelCase 键与关键字键在 interface 中原样
/// 出现（契约键即 wire 名），零 `r#` 形态、零 `#[serde` 形态。
#[test]
fn render的字段名原样不派生() {
    let text = render_types(
        r#"{"Item": {"type": "object", "properties": {"typeOnly": {"type": "boolean"}, "in": {"type": "integer"}, "abstract": {"type": "string"}}, "required": ["typeOnly"]}}"#,
    );
    assert!(
        text.contains("typeOnly: boolean;"),
        "camelCase 键原样：\n{text}"
    );
    assert!(
        text.contains("in?: number;"),
        "关键字键 `in` 原样（TS 不派生 `r#`）：\n{text}"
    );
    assert!(
        text.contains("abstract?: string;"),
        "关键字键 `abstract` 原样：\n{text}"
    );
    for forbidden in ["r#", "#[serde", "rename_all"] {
        assert!(
            !text.contains(forbidden),
            "TS 侧零 `{forbidden}`（键名不派生）：\n{text}"
        );
    }
    assert!(
        !text.contains("typeOnly?: boolean;"),
        "`required` 内的字段不带 `?`（可选轴只落自己的符号）：\n{text}"
    );
}

/// 异常（AC-3 / 解析表零使用）：传入**非空**解析表与空表的产物逐字相同——TS 侧零 facet
/// 递归、零 `$ref` 可解析性判定（解析表在签名里，结构上不用）。
#[test]
fn render的解析表不参与ts产物() {
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        r##""Item": {"type": "object", "properties": {"f": {"$ref": "#/$defs/Ghost"}}},
            "Mode": {"oneOf": [{"const": "a"}]}"##,
        "",
    ));
    let mut filled: BTreeMap<String, Value> = BTreeMap::new();
    filled.insert(
        "App.Backend.Infra.Agent".to_owned(),
        serde_json::json!({"$defs": {"Ghost": {"type": "object", "x-function": {}}}}),
    );
    let with_table = render(&contract, &schema, &meta(), &empty_scope(), &filled);
    let without_table = render(&contract, &schema, &meta(), &empty_scope(), &no_schemas());
    assert_eq!(
        with_table, without_table,
        "解析表非空 / 空两形态产物逐字相同（TS 侧零 facet 递归）"
    );
    assert!(
        with_table.contains("f?: Ghost;"),
        "`$ref` 只按名字投影（零可解析性判定）：\n{with_table}"
    );
}

/// 边界（AC-1 存量零 diff 锚）：`$defs` 为空 ⇒ 仅头注释（与今天逐字相同）；`properties: {}`
/// ⇒ `export interface T {}` 逐字持衡。
#[test]
fn render的空defs与空属性表持衡() {
    let empty = render_source(&empty_schema(FQN));
    assert!(
        empty
            .lines()
            .all(|line| line.is_empty() || line.starts_with("//")),
        "`$defs` 为空 ⇒ 仅头注释：\n{empty}"
    );

    let zero_field = render_types(r#"{"Unit": {"type": "object", "properties": {}}}"#);
    assert!(
        zero_field.contains("export interface Unit {}"),
        "`properties: {{}}` ⇒ 空 interface（逐字持衡）：\n{zero_field}"
    );
}

// ---------------------------------------------------------------------------
// type_block：透传早返回与零组合分支（C6 / AC7 第二半 / AC8）
// ---------------------------------------------------------------------------

/// 渲染给定 `$defs` 表（整对象直传——`fragment` 接受带外层大括号的对象）。
fn render_defs(defs: serde_json::Value) -> String {
    render_types(&serde_json::to_string(&defs).expect("夹具 $defs 可序列化"))
}

/// 边界（AC7 第二半 + AC8）：`type_block` 内的「含 `$ref` 早返回」仍在函数体内（源码锚，
/// MUST NOT 删）；注记 + `$ref` 的条目零本地定义文本。
#[test]
fn type_block的ref早返回仍在() {
    let source = include_str!("ts.rs");
    let body = function_body(source, "fn type_block(");
    assert!(
        body.contains("contains_key(\"$ref\")"),
        "早返回的判据仍在 `type_block` 体内：\n{body}"
    );
    assert!(
        body.contains("String::new()"),
        "早返回零文本（渲染期不兜底）：\n{body}"
    );

    let reference = "../Core/Agent.schema.json#/$defs/Up";
    for (key, value) in [
        ("", Value::Null),
        ("description", serde_json::json!("透传说明")),
        ("$comment", serde_json::json!("写者注")),
        ("title", serde_json::json!("Up")),
        ("examples", serde_json::json!([1, 2])),
        ("x-common", serde_json::json!({"note": "注"})),
    ] {
        let mut entry = serde_json::Map::new();
        entry.insert("$ref".to_owned(), serde_json::json!(reference));
        if !key.is_empty() {
            entry.insert(key.to_owned(), value);
        }
        let text = render_defs(serde_json::json!({"Item": Value::Object(entry)}));
        assert!(
            !text.contains("interface Item") && !text.contains("type Item"),
            "`$ref` + `{key}` 仍零本地定义文本：\n{text}"
        );
    }

    // 结构键形态（装载期已拒）：直调渲染走早返回，零本地定义文本
    let text = render_defs(serde_json::json!({
        "Item": {"$ref": reference, "type": "object"}
    }));
    assert!(
        !text.contains("interface Item") && !text.contains("type Item"),
        "含 `$ref` 的条目早返回（MUST NOT 在渲染期兜底）：\n{text}"
    );
}

/// 边界（AC8 零分支）：组合 / 约束关键字直调渲染 ⇒ 兜底 `interface` 形态、零报错、零专属
/// 分支（交叉类型 / `as const` 一类零命中）。
#[test]
fn type_block组合关键字零分支() {
    for (label, definition) in [
        ("allOf", serde_json::json!({"allOf": [{"type": "string"}]})),
        (
            "patternProperties",
            serde_json::json!({"patternProperties": {}}),
        ),
        (
            "if/then",
            serde_json::json!({"if": {"type": "string"}, "then": {"type": "integer"}}),
        ),
        (
            "unevaluatedProperties",
            serde_json::json!({"unevaluatedProperties": false}),
        ),
    ] {
        let text = render_defs(serde_json::json!({"Mix": definition}));
        assert!(
            text.contains("export interface Mix"),
            "{label} ⇒ 兜底 interface 形态（零报错）：\n{text}"
        );
        assert!(
            !text.contains(" & ") && !text.contains("as const"),
            "{label} ⇒ 零专属渲染分支（MUST NOT 在渲染期兜底）：\n{text}"
        );
    }

    let source = include_str!("ts.rs");
    for needle in [
        "\"allOf\"",
        "\"patternProperties\"",
        "\"if\"",
        "\"then\"",
        "\"pattern\"",
        "\"unevaluatedProperties\"",
    ] {
        assert!(
            !source.contains(needle),
            "ts.rs MUST NOT 含渲染分支字面量 {needle}"
        );
    }
}

/// 正向（统一导出模型）：顶层 class ⇒ 实例 interface（可变数据字段 + 方法）+
/// 构造器 interface（`new` + 静态）；不产同名 `declare const`。
#[test]
fn 顶层class渲染实例与构造器interface() {
    let properties = concat!(
        r#""ElementKind": {"type": "object", "x-class": true, "#,
        r#""x-constructor": {"x-function": {"params": [{"name": "kind", "schema": {"type": "string"}}]}}, "#,
        r#""x-static": {"match": {"x-function": {"params": [], "returns": {"type": "boolean"}}}}, "#,
        r#""properties": {"kind": {"type": "string"}, "requires_path": {"x-function": {"params": [], "returns": {"type": "boolean"}}}}, "#,
        r#""required": ["kind"]}, "#,
        r#""element_to_string": {"x-function": {"params": [], "returns": {"type": "string"}}}"#,
    );
    let rendered = render_source(&mirrored_schema_text(FQN, "", properties));
    for needle in [
        "export interface ElementKind {",
        "kind: string;",
        "requires_path: () => boolean;",
        "export interface ElementKindConstructor {",
        "new (kind: string): ElementKind;",
        "match (): boolean;",
    ] {
        assert!(rendered.contains(needle), "缺少 `{needle}`：\n{rendered}");
    }
    assert!(
        !rendered.contains("export declare const ElementKind"),
        "class 值由手写 .ts 提供，不得产 declare const：\n{rendered}"
    );
}

/// 正向（路线 1）：`$defs` x-class + `properties.<k>` 的 `$ref` 导出 ⇒ 与顶层 class
/// 同一渲染器（实例 interface + 构造器 interface）；class 只渲染一次、零值声明。
#[test]
fn defs的xclass与顶层class同一渲染器() {
    let defs = concat!(
        r#""ElementKind": {"type": "object", "x-class": true, "#,
        r#""x-constructor": {"x-function": {"params": [{"name": "kind", "schema": {"type": "string"}}]}}, "#,
        r#""properties": {"kind": {"type": "string"}, "requires_path": {"x-function": {"params": [], "returns": {"type": "boolean"}}}}, "#,
        r#""required": ["kind"]}"#,
    );
    let rendered = render_source(&mirrored_schema_text(FQN, defs, ""));
    for needle in [
        "export interface ElementKind {",
        "kind: string;",
        "requires_path: () => boolean;",
        "export interface ElementKindConstructor {",
        "new (kind: string): ElementKind;",
    ] {
        assert!(rendered.contains(needle), "缺少 `{needle}`：\n{rendered}");
    }
    assert_eq!(
        rendered.matches("export interface ElementKind {").count(),
        1,
        "class 只渲染一次（类型段已跳过）：\n{rendered}"
    );
    assert!(
        !rendered.contains("export declare const"),
        "零值声明（值由手写 .ts 提供）：\n{rendered}"
    );
}

/// 正向（接收者变异标记）：TS 无接收器可变性，`mutates` 不编码、不改变实例 interface。
#[test]
fn class方法忽略mutates() {
    let defs = r#""Store": {"type": "object", "x-class": true, "properties": {"write": {"x-function": {"params": [], "mutates": true}}, "read": {"x-function": {"params": [], "returns": {"type": "boolean"}}}}}"#;
    let rendered = render_source(&mirrored_schema_text(FQN, defs, ""));
    for needle in ["write: () => void;", "read: () => boolean;"] {
        assert!(rendered.contains(needle), "缺少 `{needle}`：\n{rendered}");
    }
    assert!(
        !rendered.contains("mutates"),
        "TS MUST NOT 编码 `mutates`：\n{rendered}"
    );
}

// ---------------------------------------------------------------------------
// op 段 reexport 分支（DD9 / AC-4）
// ---------------------------------------------------------------------------

/// 目标子元素的 op 指针（`properties.<别名>` 的外部指针）。
fn op_pointer(from_fqn: &str, target: &str, op: &str) -> String {
    format!(
        "{}{}.schema.json#/properties/{op}",
        paths::ref_relative(from_fqn, target),
        paths::leaf_name(target)
    )
}

/// 正向（AC-4 / DD9）：reexport op 且 `ts_specifier` 在场 ⇒
/// `export type { <目标 op PascalCase> as <F> } from '<specifier>';`。
#[test]
fn render的op_reexport再导出别名() {
    let target = "App.Backend.Infra.ArchiRuntime.Ask";
    let reference = op_pointer(FQN, target, "validate");
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        "",
        format!(r#""ask_validate": {{ "$ref": "{reference}" }}"#),
    ));
    let mut scope = empty_scope();
    scope.modules.insert(
        target.to_owned(),
        ModuleRef {
            module_path: String::new(),
            ts_specifier: Some("./ask.i".to_owned()),
            is_public: true,
        },
    );
    let text = render(&contract, &schema, &meta(), &scope, &no_schemas());
    assert!(
        text.contains("export type { Validate as AskValidate } from './ask.i';"),
        "TS 侧 op reexport 出再导出别名：\n{text}"
    );
    assert!(
        text.contains(&format!("// 透传自 {target}")),
        "再导出别名前带透传来源注释：\n{text}"
    );
}

/// 边界（AC-4 / DD9）：同 element（`target_fqn == contract.fqn`）⇒ 既有
/// `export type <F> = (…) => …;`；`ts_specifier` 缺失 ⇒ `// 透传自 <目标 FQN>` 一行注释
/// （不 panic、不产半截语句）。
#[test]
fn render的op_reexport同element退化与specifier缺失降级() {
    let same = op_pointer(FQN, FQN, "validate");
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        "",
        format!(r#""ask_validate": {{ "$ref": "{same}" }}"#),
    ));
    let text = render(&contract, &schema, &meta(), &empty_scope(), &no_schemas());
    assert!(
        text.contains("export type AskValidate = () => void;"),
        "同 element ⇒ 常规函数类型别名：\n{text}"
    );

    let target = "App.Backend.Infra.ArchiRuntime.Ask";
    let reference = op_pointer(FQN, target, "validate");
    let (contract, schema) = prepare_local(&mirrored_schema_text(
        FQN,
        "",
        format!(r#""ask_validate": {{ "$ref": "{reference}" }}"#),
    ));
    let mut without_specifier = empty_scope();
    without_specifier.modules.insert(
        target.to_owned(),
        ModuleRef {
            module_path: String::new(),
            ts_specifier: None,
            is_public: true,
        },
    );
    let text = render(
        &contract,
        &schema,
        &meta(),
        &without_specifier,
        &no_schemas(),
    );
    assert!(
        text.contains(&format!("// 透传自 {target}")),
        "specifier 缺失 ⇒ 注释降级点名目标 FQN：\n{text}"
    );
    assert!(
        !text.contains("export type AskValidate"),
        "MUST NOT 产半截类型别名：\n{text}"
    );
}

// ---------------------------------------------------------------------------
// 具名容器产物（AC-6）：`$defs` 条目层 array / map → 类型别名
// ---------------------------------------------------------------------------

/// 正向（AC-6）：三形态容器出类型别名——`export type Tags = string[];` /
/// `export type Labels = Record<string, string>;` / `export type Modes = Mode[];`。
#[test]
fn render的三形态容器类型别名() {
    let tags = render_types(r#"{"Tags": {"type": "array", "items": {"type": "string"}}}"#);
    assert!(
        tags.contains("export type Tags = string[];"),
        "array 条目 ⇒ `string[]` 别名：\n{tags}"
    );
    let labels = render_types(
        r#"{"Labels": {"type": "object", "additionalProperties": {"type": "string"}}}"#,
    );
    assert!(
        labels.contains("export type Labels = Record<string, string>;"),
        "map 条目 ⇒ `Record<string, string>` 别名：\n{labels}"
    );
    let modes = render_types(
        r##"{"Mode": {"oneOf": [{"const": "a"}, {"const": "b"}]}, "Modes": {"type": "array", "items": {"$ref": "#/$defs/Mode"}}}"##,
    );
    assert!(
        modes.contains("export type Modes = Mode[];"),
        "元素位 `$ref` ⇒ `Mode[]` 别名：\n{modes}"
    );
}

/// 边界（AC-6）：容器元素位可空与嵌套——`["string", "null"]` 元素位 ⇒ 括号包裹的
/// `(string | null)[]`（括号不可省）；嵌套 array / map / 元素位 `$ref` / 元素位内联 object /
/// 元素位 union 逐形态正确。
#[test]
fn render的容器元素位可空与嵌套() {
    let cases: [(&str, &str, &str); 7] = [
        (
            "元素位可空",
            r#"{"T": {"type": "array", "items": {"type": ["string", "null"]}}}"#,
            "export type T = (string | null)[];",
        ),
        (
            "嵌套 array",
            r#"{"T": {"type": "array", "items": {"type": "array", "items": {"type": "string"}}}}"#,
            "export type T = string[][];",
        ),
        (
            "map of array",
            r#"{"T": {"type": "object", "additionalProperties": {"type": "array", "items": {"type": "string"}}}}"#,
            "export type T = Record<string, string[]>;",
        ),
        (
            "array of map",
            r#"{"T": {"type": "array", "items": {"type": "object", "additionalProperties": {"type": "string"}}}}"#,
            "export type T = Record<string, string>[];",
        ),
        (
            "元素位 $ref",
            r##"{"Other": {"type": "string"}, "T": {"type": "array", "items": {"$ref": "#/$defs/Other"}}}"##,
            "export type T = Other[];",
        ),
        (
            "元素位内联 object",
            r#"{"T": {"type": "array", "items": {"type": "object", "properties": {"a": {"type": "string"}}}}}"#,
            "export type T = Record<string, unknown>[];",
        ),
        (
            "元素位 union",
            r#"{"T": {"type": "array", "items": {"oneOf": [{"const": "a"}, {"const": "b"}]}}}"#,
            "export type T = ('a' | 'b')[];",
        ),
    ];
    for (label, definition, expected) in cases {
        let text = render_types(definition);
        assert!(
            text.contains(expected),
            "{label} ⇒ 期望 `{expected}`：\n{text}"
        );
    }

    let nullable =
        render_types(r#"{"T": {"type": "array", "items": {"type": ["string", "null"]}}}"#);
    assert!(
        !nullable.contains("string | null[]") && !nullable.contains("string | null [];"),
        "元素位可空 MUST NOT 出优先级错误形态：\n{nullable}"
    );
}

/// 回归（AC-6）：非容器形态零随动——标量别名、零字段 object 的 `export interface Unit {}`、
/// 带字段 object 的 interface（零 `readonly`）、union 分支、布尔 `additionalProperties` 非容器
/// 仍走 interface 兜底。
#[test]
fn render的ts非容器形态零随动() {
    let scalar = render_types(r#"{"Count": {"type": "integer"}}"#);
    assert!(
        scalar.contains("export type Count = number;"),
        "标量别名零随动：\n{scalar}"
    );

    let unit = render_types(r#"{"Unit": {"type": "object", "properties": {}}}"#);
    assert!(
        unit.contains("export interface Unit {}"),
        "零字段 object ⇒ 空 interface：\n{unit}"
    );

    let fields = render_types(
        r#"{"Item": {"type": "object", "properties": {"a": {"type": "string"}}, "required": ["a"]}}"#,
    );
    assert!(
        fields.contains("export interface Item {") && fields.contains("  a: string;"),
        "带字段 object ⇒ interface：\n{fields}"
    );
    assert!(
        !fields.contains("readonly"),
        "interface 字段零 `readonly`：\n{fields}"
    );

    let union = render_types(r#"{"Mode": {"oneOf": [{"const": "a"}, {"const": "b"}]}}"#);
    assert!(
        union.contains("export type Mode = 'a' | 'b';"),
        "union 分支零随动：\n{union}"
    );

    let boolean_map = render_types(r#"{"Bag": {"type": "object", "additionalProperties": false}}"#);
    assert!(
        boolean_map.contains("export interface Bag {}"),
        "布尔 `additionalProperties` 非容器 ⇒ 仍走 `interface_block` 兜底：\n{boolean_map}"
    );
}

/// 回归（AC-6 源码锚）：`type_block` 的容器分支消费 `container_shape`、置
/// `interface_block` 之前、经既有 `value_type` 一次产出；`array_of` 的括号处理零改动。
#[test]
fn render的ts容器分支源码锚() {
    let source = include_str!("ts.rs");
    let body = function_body(source, "fn type_block(");
    assert!(
        body.contains("crate::api::container_shape("),
        "`type_block` 容器分支消费 `container_shape`：\n{body}"
    );
    let container_at = body
        .find("crate::api::container_shape(")
        .expect("容器分支在案");
    let interface_at = body.find("interface_block(").expect("interface 分支在案");
    assert!(
        container_at < interface_at,
        "容器分支置 `interface_block` 之前：\n{body}"
    );
    assert!(
        body.contains("value_type(definition, Position::Field, scope)"),
        "容器分支走既有 `value_type` 一次产出：\n{body}"
    );

    assert_eq!(
        source.matches("fn array_of(").count(),
        1,
        "`array_of` 拼装单点在案"
    );
    assert!(
        source.contains(r#"format!("({items})[]")"#),
        "元素位可空括号处理零改动"
    );
    for signature in ["fn interface_block(", "fn class_blocks(", "fn nullable_of("] {
        assert_eq!(
            source.matches(signature).count(),
            1,
            "既有 helper 零改动：{signature}"
        );
    }
}

/// 新增（AC-6）：两处读 `throw`——`return_text`（module op / `x-static`）与
/// `function_type`（interface 成员 / 函数指针字段）均出 `{ ok: T } | { err: E }`；
/// `E` 经 `value_type(throw, Return, scope)`（`$ref` / `string[]` / `string | null` 各一）；
/// `function_type` 不做第二份拼装（经 `return_text`）。
#[test]
fn render的throw两处() {
    // ① `return_text`：module op
    let cases: [(&str, &str); 3] = [
        (r##"{"$ref": "#/$defs/Err"}"##, "Err"),
        (
            r#"{"type": "array", "items": {"type": "string"}}"#,
            "string[]",
        ),
        (r#"{"type": ["string", "null"]}"#, "string | null"),
    ];
    for (throw, expected) in cases {
        let text = render_source(&op_schema(
            FQN,
            "load",
            format!(r#"{{"params": [], "returns": {{"type": "string"}}, "throw": {throw}}}"#),
        ));
        assert!(
            text.contains(&format!(
                "export type Load = () => {{ ok: string }} | {{ err: {expected} }};"
            )),
            "`E` 走值位映射（期望 `{expected}`）：\n{text}"
        );
    }

    // ② `return_text`：x-static 成员（值声明位直出）
    let static_member = render_types(
        r#"{"Store": {
  "type": "object",
  "x-class": true,
  "properties": {"a": {"type": "string"}},
  "x-static": {"load": {"x-function": {"params": [], "returns": {"type": "string"}, "throw": {"type": "string"}}}}
}}"#,
    );
    assert!(
        static_member.contains("  load (): { ok: string } | { err: string };\n"),
        "`x-static` 经 `return_text` 出两槽：\n{static_member}"
    );

    // ③ `function_type`：class 方法成员与 interface 函数指针字段
    let class_method = render_types(
        r#"{"Runner": {"type": "object", "x-class": true, "properties": {"m": {"x-function": {"params": [], "returns": {"type": "string"}, "throw": {"type": "string"}}}}}}"#,
    );
    assert!(
        class_method.contains("  m: () => { ok: string } | { err: string };\n"),
        "class 方法成员经 `function_type` 出两槽（不另拼一份）：\n{class_method}"
    );

    let field_function = render_types(
        r#"{"Hooks": {"type": "object", "properties": {"cb": {"x-function": {"params": [], "returns": {"type": "string"}, "throw": {"type": "string"}}}}}}"#,
    );
    assert!(
        field_function.contains("  cb: () => { ok: string } | { err: string };\n"),
        "interface 函数指针字段同形：\n{field_function}"
    );
}

/// 边界（AC-6）：仅 `throw`（无 `returns`）⇒ `{ ok: void } | { err: E }`；`E` 为
/// array / `$ref` / nullable 时文本逐项正确；`async: true` + 仅缺省返回 ⇒
/// `Promise<{ ok: void } | { err: E }>`。
#[test]
fn render的throw缺省返回() {
    let cases: [(&str, &str); 3] = [
        (r#"{"type": "string"}"#, "string"),
        (r##"{"$ref": "#/$defs/Err"}"##, "Err"),
        (r#"{"type": ["string", "null"]}"#, "string | null"),
    ];
    for (throw, expected) in cases {
        let text = render_source(&op_schema(
            FQN,
            "load",
            format!(r#"{{"params": [], "throw": {throw}}}"#),
        ));
        assert!(
            text.contains(&format!(
                "export type Load = () => {{ ok: void }} | {{ err: {expected} }};"
            )),
            "仅 `throw` 的 op（`T` 缺省 `void`，`E` = `{expected}`）：\n{text}"
        );

        let asynchronous = render_source(&op_schema(
            FQN,
            "load",
            format!(r#"{{"params": [], "throw": {throw}, "async": true}}"#),
        ));
        assert!(
            asynchronous.contains(&format!(
                "export type Load = () => Promise<{{ ok: void }} | {{ err: {expected} }}>;"
            )),
            "`async` + 仅缺省返回（`E` = `{expected}`）：\n{asynchronous}"
        );
    }

    let method = render_types(
        r#"{"Hooks": {"type": "object", "properties": {"cb": {"x-function": {"params": [], "throw": {"type": "string"}}}}}}"#,
    );
    assert!(
        method.contains("  cb: () => { ok: void } | { err: string };\n"),
        "`function_type` 的缺省返回同形：\n{method}"
    );
}
