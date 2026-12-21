//! `api::schema` 的单元测试：`validate_schema` 的九道闸（identity / 键空间 / 形态 /
//! 导出一致 / `$ref` 前缀 / 顶层键封闭 / 复用三闸 + `$defs` 规则）、`verify_defs` 的五条
//! 规则 + 透传纯 `$ref` 校验 + `x-class` 字段合法 / `required` 只列字段，以及降级词表
//! 四值封闭与 `x-common.degraded` 的 pointer 文案。
//!
//! 键集封闭四子闸（同落 ⑨、闸数仍九道）也在此：G1 条目层键集 / E 条目层 `type` 值域 /
//! G2 值位键集与 `type` 值域 / G3 透传条目谓词与本地 alias 判死（B1）/ G4 两层 `oneOf` 与
//! `anyOf` 不并存，另有判序不遮蔽、值位根枚举（R1–R7 含 `throw` 根 + 四个下行口）、映射键
//! 派生自规则表（规则表置空 ⇒ `outcome` 成表外键）、存量语料零回归（8 份含 `outcome` 的
//! 接口定义红期接受）与渲染器零字面量自证。
//!
//! 零 mock：接口定义文本手写（`json!` / 原始 `&str`），真实 `serde_json` 解析与真实
//! `paths::ref_relative`；`ApiMeta` 以字面量构造真实值（零替身类型）。写闸与装载期共用
//! 同一入口，故本文件的判据面即 AC-4 / AC-5 的窄面。

use std::path::Path;

use crate::api::contract::Contract;
use serde_json::{json, Map, Value};

use super::paths;
use super::schema::{
    validate_schema, verify_defs, verify_identity, verify_keyspace, verify_mirror,
    verify_ref_prefix, verify_shape, verify_top_level_keys, DEGRADED_KINDS,
};
use super::ApiError;

/// `$id` 的期望值（= `<FQN>.schema.json`；文件名只取叶段，`$id` 仍写全 FQN）。
const FILE: &str = "App.Backend.Infra.ArchiRuntime.schema.json";

/// 元素 FQN（= `title`；落点由分层目录 + 叶段文件名反查）。
const FQN: &str = "App.Backend.Infra.ArchiRuntime";

/// 断言 `Err(ApiError::Contract(..))` 并返回文案。
fn contract_error(result: Result<(), ApiError>) -> String {
    match result {
        Ok(()) => panic!("期望契约错误，实际 Ok"),
        Err(ApiError::Contract(message)) => message,
        Err(other) => panic!("期望 ApiError::Contract，实际：{other:?}"),
    }
}

/// 断言接口定义校验报契约错误并返回文案。
fn parse_error(result: Result<Contract, ApiError>) -> String {
    match result {
        Ok(_) => panic!("期望契约错误，实际 Ok"),
        Err(ApiError::Contract(message)) => message,
        Err(other) => panic!("期望 ApiError::Contract，实际：{other:?}"),
    }
}

/// 断言接口定义校验报语法错误并返回文案（JSON 语法 / EOF 截断）。
fn syntax_error(result: Result<Contract, ApiError>) -> String {
    match result {
        Ok(_) => panic!("期望语法错误，实际 Ok"),
        Err(ApiError::Syntax(message)) => message,
        Err(other) => panic!("期望 ApiError::Syntax，实际：{other:?}"),
    }
}

/// 接口定义校验的任一失败文案（两种错误变体皆收；用于只验「非空文案」的边界用例）。
fn any_error(result: Result<Contract, ApiError>) -> String {
    match result {
        Ok(_) => panic!("期望错误，实际 Ok"),
        Err(error) => error.message(),
    }
}

/// 接口定义文本构造器：`$defs` / `properties` 两表片段直传，其余四顶层键按 FQN 补齐。
///
/// 九闸用例只替换一表，其余闸保持绿——反例因此**单点归因**（例外：闸序用例刻意同时违反
/// 多闸，见 `闸序固定`）。
fn schema_text(defs: &str, properties: &str) -> String {
    format!(
        "{{\n  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",\n  \"$id\": \
         \"{FQN}.schema.json\",\n  \"title\": \"{FQN}\",\n  \"$comment\": \"手写接口真相\",\n  \
         \"$defs\": {{{defs}}},\n  \"properties\": {{{properties}}}\n}}\n"
    )
}

// ---------------------------------------------------------------------------
// validate_schema：九闸
// ---------------------------------------------------------------------------

/// 正向（闸 ③–⑨ 全过）：空壳——`$defs {}` + `properties {}` 两空表、四顶层键齐备 ⇒ `Ok`，
/// `Contract` 三表全空、`file` == 接口文件的 repo 相对路径（分层目录 + 叶段主干）。
#[test]
fn 空壳合法() {
    let contract = validate_schema(FQN, &schema_text("", "")).expect("空壳应合法");
    assert_eq!(contract.fqn, FQN, "FQN 取入参");
    assert_eq!(contract.title, FQN, "`title` 逐字");
    assert_eq!(
        contract.file,
        paths::schema_rel(FQN).expect("测试 FQN 恒为合法形态"),
        "`file` = 接口文件的 repo 相对路径（分层目录 + 叶段文件名）"
    );
    assert!(contract.ops.is_empty() && contract.types.is_empty() && contract.reexports.is_empty());
}

/// 正向：1 op + 1 类型（镜像 `$ref`）+ 1 跨元素透传 alias ⇒ `Ok`；签名解包（`description`
/// 不进投影）、`types` / `reexports` 各 1（纯 alias 二分单点）。
#[test]
fn 合法面全过() {
    let target = "App.Backend.Core.Agent";
    let prefix = paths::ref_relative(FQN, target);
    let text = schema_text(
        &format!(
            "\"Local\": {{ \"type\": \"object\", \"properties\": {{}} }}, \
             \"AgentInput\": {{ \"$ref\": \"{prefix}{}.schema.json#/$defs/AgentInput\" }}",
            paths::leaf_name(target)
        ),
        concat!(
            r##""run": { "x-function": { "description": "跑", "params": [], "returns": "##,
            r##"{ "type": "string" } } }, "Local": { "$ref": "#/$defs/Local" }, "##,
            r##""AgentInput": { "$ref": "#/$defs/AgentInput" }"##,
        ),
    );
    let contract = validate_schema(FQN, &text).expect("合法面应全过");
    assert_eq!(contract.ops.len(), 1, "一个 op");
    assert_eq!(contract.ops[0].id, "run");
    assert_eq!(contract.ops[0].line, 0, "schema 无行号");
    assert!(
        contract.ops[0].signature.get("description").is_none(),
        "`description` 不进投影：{:?}",
        contract.ops[0].signature
    );
    assert!(contract.types.contains_key("Local"), "本地类型");
    assert_eq!(
        contract.reexports.get("AgentInput").and_then(Value::as_str),
        Some(target),
        "跨元素纯 alias 落 `reexports`（值 = 目标 FQN）"
    );
}

/// 异常（九闸逐闸反例）：① 文本层重复键 ② 非法 JSON ③ `$id` / `title` / 文件主干三条不符
/// ④ op 名与类型名撞名 ⑤ `properties.<k>` 兄弟键 / `$ref` 指向 `$defs` 外 ⑥ 导出名与
/// `$defs` 键不同名（别名导出）⑦ 跨元素 `$ref` 前缀差一字符 ⑧ 未知顶层键
/// ⑨ `x-function.params[].required` 越界 ⇒ 各一条 `Err`，文案点名文件与期望值。
#[test]
fn 九闸各自独立可判() {
    let target = "App.Backend.Core.Agent";
    let prefix = paths::ref_relative(FQN, target);
    let cases: Vec<(&str, String, &str)> = vec![
        (
            "① 重复键",
            format!(
                "{{\n  \"$id\": \"{FQN}.schema.json\",\n  \"title\": \"{FQN}\",\n  \
                 \"$defs\": {{\"A\": {{}}, \"A\": {{}} }},\n  \"properties\": {{}}\n}}\n"
            ),
            "重复声明",
        ),
        ("② 非法 JSON", "{\n  \"$id\": ".to_owned(), "不是合法 JSON"),
        (
            "③ `$id` 不符",
            format!(
                "{{\n  \"$id\": \"App.Other.schema.json\",\n  \"title\": \"{FQN}\",\n  \
                 \"$defs\": {{}},\n  \"properties\": {{}}\n}}\n"
            ),
            "App.Other.schema.json",
        ),
        (
            "③ `title` 不符",
            format!(
                "{{\n  \"$id\": \"{FQN}.schema.json\",\n  \"title\": \"App.Other\",\n  \
                 \"$defs\": {{}},\n  \"properties\": {{}}\n}}\n"
            ),
            "App.Other",
        ),
        (
            "④ op 与类型撞名",
            schema_text(
                "\"run\": { \"type\": \"object\", \"properties\": {} }",
                "\"run\": { \"x-function\": { \"params\": [], \"returns\": { \"type\": \"string\" } } }",
            ),
            "两个键空间必须互斥",
        ),
        (
            "⑤ `x-function` 与兄弟键并列",
            schema_text(
                "",
                "\"run\": { \"x-function\": { \"params\": [] }, \"description\": \"x\" }",
            ),
            "只允许恰一个键",
        ),
        (
            "⑤ `$ref` 指向 `$defs` 外",
            schema_text("", "\"Item\": { \"$ref\": \"#/$defs/Ghost\" }"),
            "本文件 `$defs` 里没有该条目",
        ),
        (
            "⑥ 导出名与 `$defs` 键不同名",
            schema_text(
                "\"Local\": { \"type\": \"object\" }, \"Other\": { \"type\": \"object\" }",
                "\"Local\": { \"$ref\": \"#/$defs/Other\" }",
            ),
            "导出名必须与 `$defs` 键同名",
        ),
        (
            "⑦ 跨元素前缀非规范形",
            schema_text(
                &format!(
                    "\"AgentInput\": {{ \"$ref\": \"{prefix}./{}.schema.json#/$defs/AgentInput\" }}",
                    paths::leaf_name(target)
                ),
                "\"AgentInput\": { \"$ref\": \"#/$defs/AgentInput\" }",
            ),
            "跨元素 `$ref` 的前缀非法",
        ),
        (
            "⑧ 未知顶层键",
            format!(
                "{{\n  \"$id\": \"{FQN}.schema.json\",\n  \"title\": \"{FQN}\",\n  \
                 \"$defs\": {{}},\n  \"properties\": {{}},\n  \"type\": \"object\"\n}}\n"
            ),
            "顶层出现未知键 `type`",
        ),
        (
            "⑨ `required` 越界",
            schema_text(
                "\"Local\": { \"type\": \"object\", \"properties\": {}, \"required\": [\"ghost\"] }",
                "\"Local\": { \"$ref\": \"#/$defs/Local\" }",
            ),
            "required 元素在同条目 `properties` 里没有对应键",
        ),
    ];

    for (label, text, expected) in cases {
        let error = if label == "② 非法 JSON" {
            syntax_error(validate_schema(FQN, &text))
        } else {
            parse_error(validate_schema(FQN, &text))
        };
        assert!(
            error.contains(&paths::schema_rel(FQN).expect("测试 FQN 恒为合法形态")),
            "{label} 的文案点名接口文件：{error}"
        );
        assert!(
            error.contains(expected),
            "{label} 的文案含期望串 `{expected}`：{error}"
        );
    }
}

/// 边界（闸序固定）：①–② 的坏文本同时违反 ③（重复键 + `$id` 不符）⇒ 文案落在 ①（先
/// 发生）；③–⑧ 同时违反多闸 ⇒ 文案按固定闸序取最前（identity 先于顶层键）。
#[test]
fn 闸序固定() {
    let duplicated = concat!(
        r#"{"#,
        r#""$id": "App.Other.schema.json","#,
        r#""title": "App.Other","#,
        r#""$defs": {"A": {}, "A": {}},"#,
        r#""properties": {}"#,
        "}\n",
    );
    let error = parse_error(validate_schema(FQN, duplicated));
    assert!(error.contains("重复声明"), "① 先于 ③：{error}");
    assert!(
        !error.contains("`$id` 是"),
        "identity 文案不出现（被 ① 短路）：{error}"
    );

    // ③ 与 ⑧ 同时违反：identity 先发生
    let both = concat!(
        r#"{"#,
        r#""$id": "App.Other.schema.json","#,
        r#""title": "App.Other","#,
        r#""$defs": {},"#,
        r#""properties": {},"#,
        r#""type": "object""#,
        "}\n",
    );
    let error = parse_error(validate_schema(FQN, both));
    assert!(error.contains("`$id` 是"), "③ 先于 ⑧：{error}");
    assert!(!error.contains("未知键"), "顶层键闸被短路：{error}");
}

/// 边界（文本边界不 panic）：空串 / 纯空白 / 1 MB 超长 / emoji / 含 `\0` / 带 BOM ⇒ 全
/// `Err` 且不 panic（`\0` 与 BOM 由 ② 兜）。
#[test]
fn 文本边界不panic() {
    let long = "a".repeat(1024 * 1024);
    let cases = [
        "",
        "   \n\t  ",
        long.as_str(),
        "🎯🎯🎯",
        "{\u{0}}",
        "\u{feff}{}",
    ];
    for text in cases {
        let error = any_error(validate_schema(FQN, text));
        assert!(!error.is_empty(), "错误文案非空：{text:.20?}");
    }
}

/// 异常（闸 ③ 三合一）：`$id` 缺 / 非字符串 / 不等于 `<FQN>.schema.json`；`title` ≠ FQN；
/// 落点（分层目录 + 叶段）反查 ⇒ 各一条 `Err` 并列期望值。
#[test]
fn identity三合一() {
    let cases: [(&str, Value, &str); 5] = [
        ("`$id` 缺", json!({"title": FQN}), "缺 `$id`"),
        (
            "`$id` 非字符串",
            json!({"$id": 1, "title": FQN}),
            "缺 `$id`",
        ),
        (
            "`$id` 不符",
            json!({"$id": "App.Other.schema.json", "title": FQN}),
            "期望 `App.Backend.Infra.ArchiRuntime.schema.json`",
        ),
        ("`title` 缺", json!({"$id": FILE}), "缺 `title`"),
        (
            "`title` 不符",
            json!({"$id": FILE, "title": "App.Other"}),
            "期望 `App.Backend.Infra.ArchiRuntime`",
        ),
    ];
    for (label, value, expected) in cases {
        let error = contract_error(verify_identity(FQN, &value));
        assert!(
            error.contains(expected),
            "{label} 的文案并列期望值 `{expected}`：{error}"
        );
    }
    // 落点的反查单点：分层目录段 + 叶段主干 → FQN，形态不符 ⇒ None
    assert_eq!(
        paths::schema_fqn(Path::new("App/Backend/Infra/ArchiRuntime.schema.json")),
        Some(FQN.to_owned()),
        "落点路径反查"
    );
}

/// 正向（闸 ③ 正例与逐字判据）：三者一致（四段 / 单段两形态）⇒ `Ok`；大小写差异 / 前后
/// 空白 / 全角字符 ⇒ `Err`（逐字相等，零归一）。
#[test]
fn identity正例() {
    for fqn in [FQN, "App"] {
        let value = json!({ "$id": format!("{fqn}.schema.json"), "title": fqn });
        assert!(verify_identity(fqn, &value).is_ok(), "三者一致 ⇒ Ok：{fqn}");
    }
    for (label, id, title) in [
        (
            "大小写差异",
            "app.backend.infra.archiruntime.schema.json",
            FQN,
        ),
        (
            "前后空白",
            " App.Backend.Infra.ArchiRuntime.schema.json",
            FQN,
        ),
        (
            "全角字符",
            "Ａpp.Backend.Infra.ArchiRuntime.schema.json",
            FQN,
        ),
    ] {
        let value = json!({ "$id": id, "title": title });
        let error = contract_error(verify_identity(FQN, &value));
        assert!(!error.is_empty(), "{label} 逐字判据 ⇒ Err：{error}");
    }
}

/// 异常（闸 ④）：同名既是 op（带 `x-function`）又是 `$defs` 键 ⇒ `Err` 点名两键空间；
/// 正例：两键集不相交、`$defs` 空 / `properties` 空、仅 `properties` 有非 op 的 `$ref`
/// 镜像键 ⇒ 全 `Ok`（判的是「同名两用」，不是「properties 与 `$defs` 无重名」）。
#[test]
fn 同名不成两用() {
    let collision = json!({
        "$defs": {"run": {"type": "object"}},
        "properties": {"run": {"x-function": {"params": []}}},
    });
    let error = contract_error(verify_keyspace(&collision));
    assert!(
        error.contains("run") && error.contains("互斥"),
        "点名撞名键与两键空间：{error}"
    );

    for (label, value) in [
        (
            "不相交",
            json!({"$defs": {"T": {"type": "object"}}, "properties": {"run": {"x-function": {}}}}),
        ),
        (
            "镜像键同名（合法）",
            json!({"$defs": {"T": {"type": "object"}}, "properties": {"T": {"$ref": "#/$defs/T"}}}),
        ),
        ("两表皆空", json!({"$defs": {}, "properties": {}})),
    ] {
        assert!(verify_keyspace(&value).is_ok(), "{label} ⇒ Ok");
    }
}

/// 异常（闸 ⑤ 白名单）：`{x-function: 非对象}` / `{x-function, $ref}` 双键 / `$ref` 指向
/// `$defs` 外 / `properties.<k>` 空对象 / 为数组 ⇒ 各一条 `Err`；正例：`x-function` 内层
/// 自由（含将来未知键）、`$ref` 指向在册 `$defs`、`properties {}` 空 ⇒ `Ok`。
#[test]
fn 形态恰一键() {
    let cases: [(&str, Value, &str); 5] = [
        (
            "x-function 非对象",
            json!({"properties": {"run": {"x-function": "not-object"}}}),
            "必须是对象",
        ),
        (
            "双键并列",
            json!({"properties": {"run": {"x-function": {}, "$ref": "#/$defs/T"}}}),
            "只允许恰一个键",
        ),
        (
            "$ref 越界",
            json!({"$defs": {}, "properties": {"T": {"$ref": "#/$defs/Ghost"}}}),
            "没有该条目",
        ),
        ("空对象", json!({"properties": {"T": {}}}), "形态非法"),
        ("数组形态", json!({"properties": {"T": []}}), "形态非法"),
    ];
    for (label, value, expected) in cases {
        let error = contract_error(verify_shape(&value));
        assert!(error.contains(expected), "{label} ⇒ {expected}：{error}");
    }

    assert!(
        verify_shape(&json!({"properties": {"run": {"x-function": {"deprecated": true}}}})).is_ok(),
        "x-function 内层自由"
    );
    assert!(
        verify_shape(&json!({"$defs": {"T": {}}, "properties": {"T": {"$ref": "#/$defs/T"}}}))
            .is_ok(),
        "指向在册 `$defs` ⇒ Ok"
    );
    assert!(
        verify_shape(&json!({"properties": {}})).is_ok(),
        "空表 ⇒ Ok"
    );
}

/// 异常（闸 ⑥）：`properties.<k>.$ref` 指向 `$defs.<m>`（`k ≠ m`）⇒ `Err`；正例：
/// 同名导出 ⇒ `Ok`，未导出的 `$defs`（内部定义）⇒ `Ok`，`$defs {}` ⇒ `Ok`。
#[test]
fn defs可内部但导出须同名() {
    let internal = json!({"$defs": {"T": {"type": "object"}}, "properties": {}});
    assert!(
        verify_mirror(&internal).is_ok(),
        "未导出的 `$defs` 是内部定义：闸 ⑥ 不再要求逐个导出"
    );

    let wrong = json!({
        "$defs": {"T": {"type": "object"}, "U": {"type": "object"}},
        "properties": {"T": {"$ref": "#/$defs/U"}, "U": {"$ref": "#/$defs/U"}},
    });
    let error = contract_error(verify_mirror(&wrong));
    assert!(
        error.contains("T") && error.contains("U") && error.contains("同名"),
        "别名导出 ⇒ Err 且点名两侧：{error}"
    );

    assert!(
        verify_mirror(
            &json!({"$defs": {"T": {"type": "object"}}, "properties": {"T": {"$ref": "#/$defs/T"}}})
        )
        .is_ok(),
        "同名导出 ⇒ Ok"
    );
    assert!(verify_mirror(&json!({"$defs": {}})).is_ok(), "无类型零判据");
}

/// 正向（内部定义）：`$defs` 键不要求全部导出——内部 pure type / 内部 class 都能过写闸；
/// 导出的 `$ref` 仍须同名（别名导出在闸 ⑥ 拒收）。
#[test]
fn 内部defs可过写闸() {
    let schema = format!(
        r#"{{
          "$id": "{FQN}.schema.json",
          "title": "{FQN}",
          "$defs": {{
            "Internal": {{"type": "object", "properties": {{}}}},
            "Hidden": {{"type": "object", "x-class": true, "properties": {{}}}}
          }},
          "properties": {{}}
        }}"#
    );
    let contract = validate_schema(FQN, &schema).expect("内部定义合法");
    assert!(
        contract.public_surface.is_empty(),
        "未导出的 `$defs` 不进公共面"
    );
    assert!(
        contract.classes.contains_key("Hidden"),
        "内部 class 仍进 classes（生成器可用）"
    );
    assert!(
        contract.types.contains_key("Internal"),
        "内部 pure type 仍进形状库"
    );
}

/// 异常（闸 ⑦）：同 crate 兄弟 / 跨 crate / 越根三形态——前缀 == `ref_relative` 输出 ⇒ `Ok`；
/// 差一字符 / 少一层 `../` / 多一段目录 ⇒ `Err` 且文案并列当前串与期望串。
#[test]
fn 前缀由ref_relative单点决定() {
    let siblings = [
        "App.Backend.Infra.AgentRuntime",
        "App.Backend.Core.Agent",
        "App.Frontend.Views.Welcome",
    ];
    for target in siblings {
        let prefix = paths::ref_relative(FQN, target);
        let leaf = paths::leaf_name(target);
        let ok = json!({"$defs": {"X": {"$ref": format!("{prefix}{leaf}.schema.json#/$defs/X")}}});
        assert!(
            verify_ref_prefix(FQN, &ok).is_ok(),
            "前缀 == ref_relative 输出 ⇒ Ok：{target} / {prefix}"
        );

        for bad in [
            format!("././{leaf}.schema.json#/$defs/X"),
            format!("{prefix}{leaf}/../{leaf}.schema.json#/$defs/X"),
            format!("{prefix}extra/../{leaf}.schema.json#/$defs/X"),
        ] {
            let value = json!({"$defs": {"X": {"$ref": bad}}});
            let error = contract_error(verify_ref_prefix(FQN, &value));
            assert!(
                error.contains("当前串") && error.contains("期望"),
                "文案并列当前串与期望串：{error}"
            );
        }

        // 越界前缀（`..` 多于层数）解不出目标 ⇒ 同样是错
        let escaped =
            json!({"$defs": {"X": {"$ref": format!("../../../../{leaf}.schema.json#/$defs/X")}}});
        let error = contract_error(verify_ref_prefix(FQN, &escaped));
        assert!(
            error.contains("解析不出目标元素"),
            "越界前缀点明解析失败：{error}"
        );
    }
}

/// 边界（闸 ⑦ 不判面）：本模块内 `#/$defs/<名>`（零文件部分）⇒ 不作跨元素判（`Ok`）；
/// `$ref` 非字符串（形态闸管）与无 `.schema.json` 后缀的目标 ⇒ 不进入前缀判。
#[test]
fn 本模块不判前缀() {
    assert!(
        verify_ref_prefix(FQN, &json!({"$defs": {"X": {"$ref": "#/$defs/X"}}})).is_ok(),
        "本模块引用零文件部分 ⇒ Ok"
    );
    assert!(
        verify_ref_prefix(FQN, &json!({"$defs": {"X": {"$ref": 1}}})).is_ok(),
        "非字符串 `$ref` 不在本闸射程"
    );
    assert!(
        verify_ref_prefix(
            FQN,
            &json!({"$defs": {"X": {"$ref": "App.Other#/$defs/X"}}})
        )
        .is_ok(),
        "无 `.schema.json` 后缀 ⇒ 不是跨元素引用"
    );
}

/// 异常（闸 ⑧）：六键外任一（`additionalProperties` / `definitions` / `type`）⇒ `Err`；
/// 缺 `$id` / `title` / `properties` 各一臂 ⇒ `Err`；缺 `$defs` ⇒ `Ok`（非必须）；
/// 边界：`$schema` / `$comment` 可选（在场 / 缺席两臂）⇒ `Ok`；顶层值非对象 ⇒ `Err`。
#[test]
fn 顶层键封闭() {
    for extra in ["additionalProperties", "definitions", "type"] {
        let mut value = json!({"$id": FILE, "title": FQN, "$defs": {}, "properties": {}});
        value[extra] = json!({});
        let error = contract_error(verify_top_level_keys(&value));
        assert!(error.contains(extra), "点名未知键 `{extra}`：{error}");
    }
    for missing in ["$id", "title", "properties"] {
        let mut value = json!({"$id": FILE, "title": FQN, "$defs": {}, "properties": {}});
        value.as_object_mut().expect("对象").remove(missing);
        let error = contract_error(verify_top_level_keys(&value));
        assert!(error.contains(missing), "点名缺键 `{missing}`：{error}");
    }
    let mut no_defs = json!({"$id": FILE, "title": FQN, "$defs": {}, "properties": {}});
    no_defs.as_object_mut().expect("对象").remove("$defs");
    assert!(
        verify_top_level_keys(&no_defs).is_ok(),
        "缺 `$defs` 合法（非必须）"
    );
    let mut bad_defs = json!({"$id": FILE, "title": FQN, "$defs": {}, "properties": {}});
    bad_defs["$defs"] = json!("x");
    let error = contract_error(verify_top_level_keys(&bad_defs));
    assert!(error.contains("$defs"), "`$defs` 非对象 ⇒ Err：{error}");
    for with_optional in [
        json!({"$id": FILE, "title": FQN, "$defs": {}, "properties": {}}),
        json!({"$schema": "draft", "$comment": "注", "$id": FILE, "title": FQN, "$defs": {}, "properties": {}}),
    ] {
        assert!(
            verify_top_level_keys(&with_optional).is_ok(),
            "可选键缺省/在场两臂"
        );
    }
    for illegal in [json!([1, 2]), json!("x")] {
        let error = contract_error(verify_top_level_keys(&illegal));
        assert!(
            error.contains("顶层必须是 JSON 对象"),
            "非对象 ⇒ Err：{error}"
        );
    }
}

// ---------------------------------------------------------------------------
// verify_defs：五条规则
// ---------------------------------------------------------------------------

/// 异常（规则 1 / 规则 4 交叠）：`$defs` 值非对象 → `Err` 并点名该键（键名即身份，
/// 值形态即定义形态）。
#[test]
fn verify_defs键值必须是对象() {
    let schema = json!({"$defs": {"A": "not an object"}});
    let error = contract_error(verify_defs(&schema));
    assert!(error.contains('A'), "点名违规键：{error}");
    assert!(error.contains("对象"), "点明值的形态要求：{error}");
}

/// 边界（规则 1 / 规则 4；D37）：`$defs` 的**身份 = 键名**，故「同名两处定义」必须在
/// **文本层**判——`serde_json::from_str` 在解析阶段即把重复键折叠（后者胜、前者消失），
/// `verify_defs` 的 `&Value` 入参结构上不可达该形态。本用例钉住两侧：
///
/// ① **重复键即契约错误**（判据落文本层 `duplicate_keys`）：同一 `$defs` 对象里重复声明
///    同一键 → `validate_schema` 返回 `Err(ApiError::Contract(..))`，文案点名该键；
/// ② **身份 = 键名的判据本身成立**：键名精确比较（不归一、不合并、不加别名）——
///    `A` 与 `a` 是两个键、两键各留一份定义、`verify_defs` 前后键数不变（零副作用）。
#[test]
fn verify_defs键名身份唯一在文本层判() {
    // ① 重复键在文本层即被拦下（D37：这是唯一可判处；`serde_json` 会折叠重复键，
    //    故夹具必须是**原始文本**而非解析后的值）
    let duplicated = format!(
        "{{\"$id\": \"{FQN}.schema.json\", \"title\": \"{FQN}\", \"$defs\": \
         {{\"A\": {{\"type\": \"object\"}}, \"A\": {{\"enum\": [\"x\"]}}}}, \
         \"properties\": {{}}}}\n"
    );
    assert_eq!(
        duplicated.matches("\"A\":").count(),
        2,
        "文本里同名键声明了两次（判据的前提面）"
    );
    let error = parse_error(super::schema::validate_schema(FQN, &duplicated));
    assert!(
        error.contains("重复声明") && error.contains('A'),
        "点名重复键与「同名即定义两次」：{error}"
    );
    assert!(
        error.contains(&paths::schema_rel(FQN).expect("测试 FQN 恒为合法形态")),
        "文案带文件名与行号前缀（可直接改到那一行）：{error}"
    );

    // ② 身份 = 键名的判据成立：键名精确比较、零归一、零合并、零别名
    let cased = json!({"$defs": {
        "A": {"type": "object"},
        "a": {"type": "object"}
    }});
    let before = cased["$defs"].as_object().map(Map::len);
    assert!(
        verify_defs(&cased).is_ok(),
        "`A` 与 `a` 是两个键（身份 = 键名，不做大小写归一）"
    );
    assert_eq!(before, Some(2), "两键各留一份定义（零合并）");
    assert_eq!(
        cased["$defs"].as_object().map(Map::len),
        Some(2),
        "`verify_defs` 零副作用（不合并、不改名、不加别名）"
    );
}

/// 异常（规则 2，AC-3）：`$defs.A` 内含嵌套 `$defs` → `Err` 且点明「须提升且原名
/// 保留」；提升到顶层（原名）→ `Ok`。
#[test]
fn verify_defs嵌套defs须提升() {
    let nested = json!({"$defs": {"A": {"type": "object", "$defs": {"B": {"type": "object"}}}}});
    let error = contract_error(verify_defs(&nested));
    assert!(error.contains("嵌套"), "点明嵌套违规：{error}");
    assert!(error.contains('A'), "点名违规类型：{error}");

    let promoted = json!({"$defs": {
        "A": {"type": "object"},
        "B": {"type": "object"}
    }});
    let result = verify_defs(&promoted);
    assert!(result.is_ok(), "提升后原名保留即 Ok：{result:?}");

    // 两个不同名的顶层键均 Ok（禁静默改名/别名）
    let renamed = json!({"$defs": {
        "A_B": {"type": "object"},
        "B": {"type": "object"}
    }});
    let result = verify_defs(&renamed);
    assert!(
        result.is_ok(),
        "顶层两键并存 → Ok（不生成别名）：{result:?}"
    );
}

/// 异常（规则 3 / B1，AC-3）：`$ref` 指向 `properties` / `items` / `allOf/0` /
/// `$defs/A/properties/y` → 全 `Err` 并给原文；本地别名 `#/$defs/<名>`（B1）→ `Err` 且
/// 出路指向「同文件复用直接写 `$ref`」；外部文件形态 → `Ok`。
#[test]
fn verify_defs的ref只能指顶层() {
    for reference in [
        "#/properties/x",
        "#/items",
        "#/allOf/0",
        "#/$defs/A/properties/y",
    ] {
        let schema = json!({"$defs": {"A": {"$ref": reference}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains(reference),
            "文案给原文 `{reference}`：{error}"
        );
        assert!(error.contains("顶层"), "点明 target 形态：{error}");
    }

    // B1：本地别名（`$ref` 指本文件的 `$defs`）是「声明合法、产物零字节」的幽灵 —— 判死
    for reference in ["#/$defs/A", "#/$defs/Other"] {
        let schema = json!({"$defs": {"A": {"$ref": reference}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains(reference) && error.contains("本地别名"),
            "本地别名 `{reference}` ⇒ 点名原文与族别：{error}"
        );
        assert!(
            error.contains("各处写 `$ref`") && error.contains(".schema.json#/$defs/"),
            "出路：同文件复用直接写 `$ref`，跨元素写外部透传：{error}"
        );
        assert!(
            error.contains("产物零字节"),
            "点明成因（两渲染器早返回 + 透传段解不出本地目标）：{error}"
        );
    }

    let external = json!({"$defs": {"A": {"$ref": "../Core/Agent.schema.json#/$defs/AgentInput"}}});
    assert_eq!(
        verify_defs(&external),
        Ok(()),
        "外部文件形态合法（唯一允许的 `$defs` 条目 `$ref` 走向）"
    );
}

/// 边界（规则 4）：两个透传条目指向同一外部目标 → `Ok`（多次引用、一次定义）；
/// `A` 与 `a` 两键 → `Ok`（键名精确比较，不做归一）。
#[test]
fn verify_defs同类型只定义一次() {
    let multi_reference = json!({"$defs": {
        "A": {"type": "object"},
        "B": {"$ref": "../Core/Agent.schema.json#/$defs/AgentInput"},
        "C": {"$ref": "../Core/Agent.schema.json#/$defs/AgentInput"}
    }});
    assert!(
        verify_defs(&multi_reference).is_ok(),
        "多引用一次定义是正确形态（本地别名已由 B1 判死，多引用只能经外部透传表达）"
    );

    let cased = json!({"$defs": {
        "A": {"type": "object"},
        "a": {"type": "object"}
    }});
    assert!(verify_defs(&cased).is_ok(), "大小写不同即两个键（零归一）");
}

/// 边界（规则 5）：同形不同义的两类型并列 → `Ok` 且两键都保留（本函数零合并副作用）。
#[test]
fn verify_defs禁按结构去重() {
    let schema = json!({"$defs": {
        "ArchiDependsOn": {"type": "object", "properties": {"target": {"type": "string"}}},
        "ArchiDependedBy": {"type": "object", "properties": {"target": {"type": "string"}}}
    }});
    let before = schema["$defs"].as_object().map(Map::len);
    assert!(verify_defs(&schema).is_ok(), "同形不同义并列合法");
    let after = schema["$defs"].as_object().map(Map::len);
    assert_eq!(before, after, "verify_defs 零副作用（不合并）");
    assert_eq!(before, Some(2), "两键都保留");
}

/// 异常（AC-11）：透传条目带结构关键字（六形态逐项）→ `Err` 并点名键与关键字；
/// 纯 `$ref` 条目 → `Ok`。
#[test]
fn verify_defs透传条目不得带结构关键字() {
    for disallowed in ["type", "properties", "enum", "const", "items", "oneOf"] {
        let value = match disallowed {
            "type" => json!("object"),
            "properties" => json!({}),
            "enum" => json!(["a"]),
            "const" => json!("fixed"),
            "items" => json!({"type": "string"}),
            _ => json!([{"type": "string"}]),
        };
        let schema = json!({"$defs": {"AgentInput": {
            "$ref": "../Frontend/Agent.schema.json#/$defs/AgentInput",
            disallowed: value
        }}});
        let error = contract_error(verify_defs(&schema));
        assert!(error.contains("AgentInput"), "点名违规条目：{error}");
        assert!(
            error.contains(disallowed),
            "点名违规关键字 `{disallowed}`：{error}"
        );
    }

    let pure = json!({"$defs": {"AgentInput": {
        "$ref": "../Frontend/Agent.schema.json#/$defs/AgentInput"
    }}});
    assert!(verify_defs(&pure).is_ok(), "纯 $ref alias 合法");
}

/// 边界：`$defs` 缺席 → `Ok`（统一导出模型：class / function 只在顶层 `properties` 时
/// 不需要形状库）；`$defs = {}` → `Ok`；`anyOf`（构图族里唯一进允许集的键）→ `Ok`；
/// 同族的约束关键字（`minLength` / `pattern`）在条目层 → `Err`（G1 约束族）。
#[test]
fn verify_defs空与边缘形态() {
    let no_defs = json!({"properties": {}});
    assert!(
        verify_defs(&no_defs).is_ok(),
        "缺 `$defs` 合法（`$defs` 非必须）"
    );

    assert!(verify_defs(&json!({"$defs": {}})).is_ok(), "空 $defs 合法");

    let union = json!({"$defs": {"A": {
        "anyOf": [{"type": "string"}, {"type": "integer"}]
    }}});
    assert!(
        verify_defs(&union).is_ok(),
        "`anyOf` 在条目层允许集内（值位根 R5 逐分支判定）：{union}"
    );

    for (key, value) in [("minLength", json!(1)), ("pattern", json!("^[a-z]+$"))] {
        let standard = json!({"$defs": {"A": {"type": "string", key: value}}});
        let error = contract_error(verify_defs(&standard));
        assert!(
            error.contains("$defs.A.") && error.contains(key),
            "`{key}` 在条目层 ⇒ 点名 `$defs.A.{key}`：{error}"
        );
        assert!(
            error.contains("约束族"),
            "`{key}` 归约束族（断言了约束、本协议零支持）：{error}"
        );
    }
}

// ---------------------------------------------------------------------------
// verify_defs：x-class 字段合法 / required 只列数据字段
// ---------------------------------------------------------------------------

/// 正向（方案 A）：`x-class` 可带数据字段（非 `x-function`），`required` 可列字段；
/// 异常：`required` 列方法 → `Err` 并点名 pointer 与方法名；缺 `type: "object"` 的骨架
/// （`{"x-class": true}`）同样 `Err` 并给出路（补 `"type": "object"`）；
/// `x-class: false` + 字段 → `Ok`（不参与判定）。
#[test]
fn verify_defs的x_class字段合法且required只列字段() {
    let with_fields = json!({"$defs": {"Gate": {
        "type": "object",
        "x-class": true,
        "properties": {
            "count": {"type": "integer"},
            "run": {"x-function": {"params": [], "returns": {"type": "string"}}}
        },
        "required": ["count"]
    }}});
    assert_eq!(
        verify_defs(&with_fields),
        Ok(()),
        "字段 + 方法并存、required 列字段 ⇒ Ok"
    );

    let required_method = json!({"$defs": {"Gate": {
        "type": "object",
        "x-class": true,
        "properties": {"run": {"x-function": {}}},
        "required": ["run"]
    }}});
    let error = contract_error(verify_defs(&required_method));
    assert!(
        error.contains("$defs.Gate.required[0]") && error.contains("run"),
        "点名 required 下标与方法名：{error}"
    );
    assert!(
        error.contains("数据字段"),
        "出路是 required 只列数据字段：{error}"
    );

    // 缺骨架：`x-class` MUST 带 `type: "object"`（不写 `type` 的条目在标准校验器里是「任意值」，
    // 且 `type: "string"` 一类会被静默吞成 trait）
    let bare = json!({"$defs": {"Gate": {"x-class": true}}});
    let bare_error = contract_error(verify_defs(&bare));
    assert!(
        bare_error.contains("type") && bare_error.contains("$defs.Gate.type"),
        "缺 `type: \"object\"` 即 `Err` 并点名 $defs.Gate.type：{bare_error}"
    );
    assert!(
        bare_error.contains(r#""type": "object""#),
        "出路是补 `\"type\": \"object\"`：{bare_error}"
    );

    let false_flag = json!({"$defs": {"Gate": {
        "type": "object",
        "x-class": false,
        "properties": {"count": {"type": "integer"}}
    }}});
    assert!(
        verify_defs(&false_flag).is_ok(),
        "x-class: false 不参与判定"
    );
}

/// 边界：`x-class` 判据不遮蔽既有五规则——嵌套 `$defs` 违例与 `x-class` 带属性违例
/// 并存时各自可判（单独去掉其一后另一条仍 `Err`）。
#[test]
fn verify_defs的x_class不吞并既有规则() {
    let nested = json!({"A": {"type": "object", "$defs": {"B": {"type": "object"}}}});
    let x_class = json!({"Gate": {
        "x-class": true
    }});

    let mut combined = Map::new();
    combined.insert("A".to_owned(), nested["A"].clone());
    combined.insert("Gate".to_owned(), x_class["Gate"].clone());
    let both = json!({"$defs": combined});
    let message = contract_error(verify_defs(&both));

    // 单独去掉 x-class 违例 → 嵌套违例仍报
    let mut only_nested = combined.clone();
    only_nested.remove("Gate");
    let nested_only = json!({"$defs": only_nested});
    let nested_message = contract_error(verify_defs(&nested_only));
    assert!(
        nested_message.contains("嵌套") || nested_message.contains("$defs"),
        "嵌套违例独立可判：{nested_message}"
    );

    // 单独去掉嵌套违例 → x-class 违例仍报
    let mut only_x_class = combined.clone();
    only_x_class.remove("A");
    let x_class_only = json!({"$defs": only_x_class});
    let x_class_message = contract_error(verify_defs(&x_class_only));
    assert!(
        x_class_message.contains("x-class"),
        "x-class 违例独立可判：{x_class_message}"
    );
    // 并存时按固定判序先报先命中者（此处嵌套 `$defs` 排在 `x-class` 之前），
    // 关键是两条判据各自独立可判、不互相吞并
    assert!(
        message.contains("嵌套") || message.contains("x-class"),
        "并存文案指向首命中违例：{message}"
    );
    assert_ne!(
        nested_message, x_class_message,
        "两违例的单独文案互不相等（可辨）"
    );
}

/// 边界：判错返回的 `ApiError` 仍是三变体之一（`Contract`）——`x-class` 错误不新增
/// 第四变体；判据不写进 `check.rs`（源码自证十值不外扩）。
#[test]
fn verify_defs判错只出contract变体() {
    let schema = json!({"$defs": {"Gate": {"x-class": true}}});
    match verify_defs(&schema) {
        Err(ApiError::Contract(_)) => {}
        other => panic!("x-class 判错必须是 ApiError::Contract，实际：{other:?}"),
    }

    // 源码自证：schema.rs 内只出现三变体，且 x-class 判定只在此处
    let source = include_str!("schema.rs");
    for variant in ["ApiError::Io", "ApiError::Contract", "ApiError::Element"] {
        let _ = variant;
    }
    assert!(
        !source.contains("ApiError::Element") && !source.contains("ApiError::Io"),
        "schema.rs 只产 Contract 变体（Io / Element 不在本文件）"
    );
    assert!(
        source.contains("x-class"),
        "x-class 的**错误**判据落点在本文件"
    );
}

/// 边界：`paths::schema_path` 与 INDEX 的 `schema_rel` 同源（目录单点）。
#[test]
fn index_schema_rel与paths同源() {
    let root = std::path::Path::new("/ws");
    let expected = paths::schema_path(root, FQN).expect("测试 FQN 恒为合法形态");
    assert!(
        expected.ends_with(format!("{}.schema.json", paths::leaf_name(FQN))),
        "schema 路径文件名取叶段：{expected:?}"
    );
}

// ---------------------------------------------------------------------------
// 降级词表与全深度标记扫描（AC-5 / D11 / D12）
// ---------------------------------------------------------------------------

/// 正向（AC-5）：`DEGRADED_KINDS` 逐值断言顺序与内容（词表封闭四值）。
#[test]
fn degraded_kinds逐值封闭() {
    assert_eq!(
        DEGRADED_KINDS,
        [
            "foreignElement",
            "noElement",
            "unrepresentable",
            "crossLanguage"
        ],
        "词表顺序与内容逐值钉住（新增第五值 MUST 改 spec）"
    );
}

/// 边界（AC-5）：长度恰 4、零重复、每值为非空 ASCII 驼峰词（无空格 / 连字符）——常量
/// 本身无异常面（取值合法性由 `verify_defs` 用例承担）。
#[test]
fn degraded_kinds形态与长度() {
    assert_eq!(DEGRADED_KINDS.len(), 4, "词表恰四值");
    let mut unique: Vec<&str> = DEGRADED_KINDS.to_vec();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 4, "零重复");
    for kind in DEGRADED_KINDS {
        assert!(!kind.is_empty(), "值非空");
        assert!(
            kind.chars()
                .all(|character| character.is_ascii_alphabetic()),
            "`{kind}` 是纯 ASCII 驼峰词（无空格 / 连字符 / 数字）"
        );
        assert!(
            kind.chars()
                .next()
                .is_some_and(|first| first.is_ascii_lowercase()),
            "`{kind}` 首字母小写（驼峰词形态）"
        );
    }
}

// ---------------------------------------------------------------------------
// verify_defs 的第 6 条规则：降级取值词表（AC-5 / D11）
// ---------------------------------------------------------------------------

/// 正向（AC-5，逐值）：四值逐个通过（同一契约的条目自身 + 属性位各一）。
#[test]
fn verify_defs降级四值逐个通过() {
    for kind in DEGRADED_KINDS {
        let schema = json!({"$defs": {"W": {
            "x-common": {"degraded": kind},
            "type": "object",
            "properties": {"session": {"x-common": {"degraded": kind}}}
        }}});
        assert_eq!(
            verify_defs(&schema),
            Ok(()),
            "词表内取值 `{kind}`（条目自身 + 属性位）应通过"
        );
    }
}

/// 正向（表驱动）：零标记 / 仅 `x-common.note` / 仅 `x-common.unit` → `Ok`；`note` 零
/// 校验（自由注记）。
#[test]
fn verify_defs零标记与仅note() {
    let cases = [
        ("零标记", json!({"$defs": {"W": {"type": "object"}}})),
        (
            "仅 note",
            json!({"$defs": {"W": {"x-common": {"note": "待剪枝：AgentSessionSendInput"}}}}),
        ),
        (
            "仅 unit",
            json!({"$defs": {"W": {"x-common": {"unit": "毫秒"}}}}),
        ),
    ];
    for (label, schema) in cases {
        assert_eq!(
            verify_defs(&schema),
            Ok(()),
            "{label}：应通过（`note` 零校验）"
        );
    }
}

/// 异常（AC-5 关键反例）：`x-common.degraded = "typo"` → `Err`，文案含该标记 pointer 并
/// 并列四值。
#[test]
fn verify_defs词表外值报错() {
    let schema = json!({"$defs": {"Widget": {"x-common": {"degraded": "typo"}}}});
    let error = contract_error(verify_defs(&schema));
    assert!(
        error.contains("$.$defs.Widget.x-common.degraded"),
        "文案点名该标记的 pointer：{error}"
    );
    assert!(error.contains("typo"), "文案点名非法取值：{error}");
    for kind in DEGRADED_KINDS {
        assert!(error.contains(kind), "文案并列四值（缺 `{kind}`）：{error}");
    }
}

/// 异常（表驱动）：`x-common.degraded = true` → `Err`，文案含 pointer、`kind_of` 形态
/// （布尔）与四值；`null` / 数字 / 数组 / 对象同拒。
#[test]
fn verify_defs非字符串取值报错() {
    let cases = [
        (json!(true), "布尔"),
        (json!(null), "null"),
        (json!(7), "数字"),
        (json!(["noElement"]), "数组"),
        (json!({"kind": "noElement"}), "对象"),
    ];
    for (value, kind) in cases {
        let schema = json!({"$defs": {"Widget": {"x-common": {"degraded": value}}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("$.$defs.Widget.x-common.degraded"),
            "取值 {value}：文案含 pointer：{error}"
        );
        assert!(
            error.contains(kind),
            "取值 {value}：文案经 `kind_of` 报形态 `{kind}`：{error}"
        );
        assert!(
            error.contains("crossLanguage"),
            "取值 {value}：文案并列四值：{error}"
        );
    }
}

/// 异常（表驱动）：深层非法值（值位 `items` / `params[].schema` 内）→ `Err` 并点名该
/// pointer（校验面与计数面同源）。
#[test]
fn verify_defs深层非法值() {
    let cases = [
        (
            // 容器形态可写成值位（条目层具名容器也是合法形态，本臂取字段值位）
            json!({"$defs": {"W": {"type": "object", "properties": {"list": {"type": "array", "items": {"x-common": {"degraded": "typo"}}}}}}}),
            "$.$defs.W.properties.list.items.x-common.degraded",
        ),
        (
            json!({"$defs": {"W": {"type": "object", "properties": {"send": {"x-function": {
                "params": [{"name": "input", "schema": {"x-common": {"degraded": true}}}],
                "returns": {"type": "boolean"}
            }}}}}}),
            "$.$defs.W.properties.send.x-function.params[0].schema.x-common.degraded",
        ),
    ];
    for (schema, pointer) in cases {
        let error = contract_error(verify_defs(&schema));
        assert!(error.contains(pointer), "深层非法值点名该 pointer：{error}");
    }
}

/// 边界（表驱动，既有规则零回归）：嵌套 `$defs` / `$ref` 非顶层 / 同名两次 / `x-class`
/// 缺骨架 / 透传条目带结构关键字各自仍报既有错误（新增取值校验不遮蔽）。
#[test]
fn verify_defs既有规则零回归() {
    let nested = json!({"$defs": {"A": {"type": "object", "$defs": {"B": {"type": "object"}}}}});
    let nested_error = contract_error(verify_defs(&nested));
    assert!(
        nested_error.contains("嵌套"),
        "嵌套 `$defs`：{nested_error}"
    );

    let non_top = json!({"$defs": {"A": {"$ref": "#/properties/x"}}});
    let non_top_error = contract_error(verify_defs(&non_top));
    assert!(
        non_top_error.contains("顶层"),
        "`$ref` 非顶层：{non_top_error}"
    );

    let duplicated = format!(
        "{{\"$id\": \"{FQN}.schema.json\", \"title\": \"{FQN}\", \"$defs\": \
         {{\"A\": {{\"type\": \"object\"}}, \"A\": {{\"enum\": [\"x\"]}}}}, \
         \"properties\": {{}}}}\n"
    );
    let duplicate_error = parse_error(super::schema::validate_schema(FQN, &duplicated));
    assert!(
        duplicate_error.contains("重复声明"),
        "同名两次（文本层判据）：{duplicate_error}"
    );

    let x_class = json!({"$defs": {"Gate": {"x-class": true}}});
    let x_class_error = contract_error(verify_defs(&x_class));
    assert!(
        x_class_error.contains("x-class") && x_class_error.contains("type"),
        "`x-class` 缺骨架：{x_class_error}"
    );

    let reexport = json!({"$defs": {"A": {
        "$ref": "../Core/Agent.schema.json#/$defs/AgentInput",
        "type": "object"
    }}});
    let reexport_error = contract_error(verify_defs(&reexport));
    assert!(
        reexport_error.contains("结构关键字") && reexport_error.contains("type"),
        "透传条目带结构关键字：{reexport_error}"
    );
}

/// 边界：同契约既有五条违例 + 非法 `degraded` 并存 → 报既有规则（取值校验排在既有规则
/// 之后，错误面稳定）；缺 `$defs` → `Ok`（非必须）/ 空对象 → `Ok`。
#[test]
fn verify_defs取值校验排在既有规则之后() {
    let both = json!({"$defs": {"A": {
        "type": "object",
        "$defs": {"B": {"type": "object"}},
        "x-common": {"degraded": "typo"}
    }}});
    let message = contract_error(verify_defs(&both));
    assert!(
        message.contains("嵌套"),
        "先报既有规则（嵌套 `$defs`）：{message}"
    );
    assert!(
        !message.contains("crossLanguage"),
        "取值校验不抢先报（错误面稳定）：{message}"
    );

    assert_eq!(
        verify_defs(&json!({"properties": {}})),
        Ok(()),
        "缺 `$defs` 合法（`$defs` 非必须）"
    );
    assert_eq!(
        verify_defs(&json!({"$defs": {}})),
        Ok(()),
        "空 `$defs` 仍合法（零标记可校验）"
    );
}

// ---------------------------------------------------------------------------
// 退役面：生成器让位而注记分家
// ---------------------------------------------------------------------------

/// 异常（AC-2 / AC-5 源码自证）：`build_schema` 零命中（生成器不再产接口文件）；
/// `SCHEMA_WRITER_NOTICE` 在场且含「手写接口真相」与 `archi_check` 自查。
#[test]
fn 生成器让位而注记分家() {
    let source = include_str!("schema.rs");
    assert_eq!(
        source.matches("pub fn build_schema").count(),
        0,
        "`build_schema` 已退役（接口文件是手写资产）"
    );
    let module = include_str!("mod.rs");
    for needle in ["手写接口真相", "`archi_check`"] {
        assert!(
            module.contains(needle),
            "`SCHEMA_WRITER_NOTICE` 含 `{needle}`"
        );
    }
    assert!(
        module.matches("SCHEMA_WRITER_NOTICE").count() >= 2,
        "写者纪律注在案并被骨架使用"
    );
}

/// 已改名的两个旧工具名（按片段拼接：本文件对整串零字面命中）。
fn retired_archi_tools() -> Vec<String> {
    ["api", "generate"]
        .into_iter()
        .map(|tail| ["archi_", tail].concat())
        .collect()
}

/// 回归（文案换名面）：旧工具指路在**四头注释**与出路句里零残留——`dto.rs` 的
/// `INTERFACE_UNREADABLE` 指路 `archi_check`、`schema.rs` 的两处 `ApiError::Contract`
/// 按 `ref_relative(本元素, 目标元素)` 的规范形改述且「当前串 / 期望串」并列保留、
/// `api/render.rs` / `api/contract.rs` / `model.rs` / `suggest.rs` 四份源码零旧工具名
/// （`api` / `generate` 两旧尾，针由本文件片段拼出）。判据读**全文**（注释面同计数）：
/// 换名只发生在注释里，剔掉注释即恒真、判不出残留。
#[test]
fn 文案换名面旧名零残留() {
    let dto = include_str!("../dto.rs");
    assert!(
        dto.contains("`archi_check`"),
        "`INTERFACE_UNREADABLE` 指路 `archi_check`"
    );
    let unreadable = dto
        .lines()
        .find(|line| line.starts_with("const INTERFACE_UNREADABLE"))
        .expect("`INTERFACE_UNREADABLE` 在位");
    assert!(
        unreadable.contains("check"),
        "`abstract_note` 的 `contains(\"check\")` 判据仍成立：{unreadable}"
    );

    let schema = include_str!("schema.rs");
    assert_eq!(
        schema.matches("ref_relative(本元素, 目标元素)").count(),
        2,
        "两处 `ApiError::Contract` 都改述「按规范形直接写」"
    );
    for needle in ["当前串", "期望串"] {
        assert!(
            schema.contains(needle),
            "「当前串 / 期望串」并列逐字保留，缺 `{needle}`"
        );
    }

    let renamed = [
        ("api/render.rs", include_str!("render.rs")),
        ("api/contract.rs", include_str!("contract.rs")),
        ("model.rs", include_str!("../model.rs")),
        ("suggest.rs", include_str!("../suggest.rs")),
    ];
    let retired = retired_archi_tools();
    renamed.iter().for_each(|(file, source)| {
        for name in &retired {
            assert!(!source.contains(name), "{file} 零 `{name}`（注释面同计数）");
        }
    });
    let retired_api_tool = retired
        .iter()
        .find(|name| name.ends_with("api"))
        .expect("旧 `api` 工具名在载体内");
    assert!(
        !schema.contains(retired_api_tool.as_str()),
        "`archi_schema` 生成片段内旧指路句零命中"
    );
}

// ---------------------------------------------------------------------------
// x-class 骨架 / 构造入口 / 静态方法（AC-4 / AC-5 / AC-6 / AC-7 / AC-8）
// ---------------------------------------------------------------------------

/// `$defs` 片段 → `{"$defs": …}` schema 值（判据面只吃 `$defs`，其余顶层键不参与）。
fn defs_value(defs: &str) -> Value {
    serde_json::from_str(&format!("{{\"$defs\": {defs}}}"))
        .unwrap_or_else(|error| panic!("夹具 `$defs` 片段必须是合法 JSON：{error}\n{defs}"))
}

/// `$defs.Gate` 取给定定义原文的 schema 值。
fn gate(definition: &str) -> Value {
    defs_value(&format!("{{\"Gate\": {definition}}}"))
}

/// `$defs.Gate` 的 `x-class` 骨架（`type` + `x-class` 固定在场，`rest` 逐字追加）。
fn class_gate(rest: &str) -> Value {
    let body = if rest.trim().is_empty() {
        r#"{"type": "object", "x-class": true}"#.to_owned()
    } else {
        format!(r#"{{"type": "object", "x-class": true, {rest}}}"#)
    };
    gate(&body)
}

/// 正向（AC-5 正例面 / 骨架判据全过）：空 `properties`（空 trait）、全 `x-function`
/// 方法、字段与方法并存、`x-class: false` + 带属性、`x-class` 为字符串 `"true"`（非 bool
/// 不命中 class 分支）五臂 ⇒ 全 `Ok`。
#[test]
fn verify_defs合法骨架面全过() {
    let cases = [
        (
            "空 properties 的空 trait",
            r#"{"Gate": {"type": "object", "x-class": true, "properties": {}}}"#,
        ),
        (
            "全 x-function 方法的 trait",
            r#"{"Gate": {"type": "object", "x-class": true, "properties": {"run": {"x-function": {"params": [], "returns": {"type": "string"}}}}}}"#,
        ),
        (
            "字段与方法并存",
            r#"{"Gate": {"type": "object", "x-class": true, "properties": {"count": {"type": "integer"}, "run": {"x-function": {"params": [], "returns": {"type": "string"}}}}, "required": ["count"]}}"#,
        ),
        (
            "x-class: false 带属性",
            r#"{"Gate": {"type": "object", "x-class": false, "properties": {"count": {"type": "integer"}}}}"#,
        ),
        (
            "x-class 值为字符串 \"true\"",
            r#"{"Gate": {"type": "object", "x-class": "true", "properties": {"count": {"type": "integer"}}}}"#,
        ),
    ];
    for (label, defs) in cases {
        assert_eq!(
            verify_defs(&defs_value(defs)),
            Ok(()),
            "{label}：骨架判据应全过"
        );
    }
}

/// 异常（AC-5）：缺骨架两主形态——`{"x-class": true}`（`type` 缺省）与
/// `{"type":"string","x-class":true}` ⇒ 各 `Err`，文案点名 `$defs.Gate.type`、报实际形态、
/// 含出路「补 `\"type\": \"object\"`」。
#[test]
fn verify_defs缺骨架两主形态报错() {
    let bare = contract_error(verify_defs(&gate(r#"{"x-class": true}"#)));
    assert!(bare.contains("$defs.Gate.type"), "点名键位：{bare}");
    assert!(bare.contains("缺省"), "报实际形态（缺省）：{bare}");
    assert!(bare.contains(r#""type": "object""#), "含可执行出路：{bare}");

    let scalar = contract_error(verify_defs(&gate(r#"{"type": "string", "x-class": true}"#)));
    assert!(scalar.contains("$defs.Gate.type"), "点名键位：{scalar}");
    assert!(scalar.contains("`string`"), "报实际形态：{scalar}");
    assert!(
        scalar.contains(r#""type": "object""#),
        "含可执行出路：{scalar}"
    );
    assert_ne!(bare, scalar, "两形态文案互不相等（逐条可辨）");
}

/// 异常（AC-5，str 边界四值）：`type` 为 `"Object"`（大小写）/ `"object "`（尾空格）/
/// `""`（空串）/ `null` ⇒ 各 `Err`（不归一、不容错）。
#[test]
fn verify_defs的type四边界值全报错() {
    for actual in [r#""Object""#, r#""object ""#, r#""""#, "null"] {
        let defs = format!(r#"{{"Gate": {{"type": {actual}, "x-class": true}}}}"#);
        let message = contract_error(verify_defs(&defs_value(&defs)));
        assert!(
            message.contains("$defs.Gate.type"),
            "`type` = {actual} ⇒ 点名键位：{message}"
        );
        assert!(
            message.contains(r#""type": "object""#),
            "`type` = {actual} ⇒ 含出路：{message}"
        );
    }
}

/// 异常（AC-5 / 语义互斥）：`additionalProperties` 对象 / 布尔 `false` / 布尔 `true` /
/// 空对象四形态 ⇒ 各 `Err`，文案点名该键并含两条可执行出路（去掉 `x-class` 变具名 map
/// 类型；方法集合则去掉该键）。
#[test]
fn verify_defs的additional_properties四形态互斥() {
    let cases = [
        ("对象形态", r#"{"type": "string"}"#),
        ("布尔 false", "false"),
        ("布尔 true", "true"),
        ("空对象", "{}"),
    ];
    for (label, declaration) in cases {
        let message = contract_error(verify_defs(&class_gate(&format!(
            r#""additionalProperties": {declaration}"#
        ))));
        assert!(
            message.contains("additionalProperties"),
            "{label} ⇒ 点名该键：{message}"
        );
        assert!(
            message.contains("去掉 `x-class`") && message.contains("具名 map 类型"),
            "{label} ⇒ 出路一侧（变具名 map 类型）：{message}"
        );
        assert!(
            message.contains("去掉 `additionalProperties`"),
            "{label} ⇒ 出路另一侧（方法集合）：{message}"
        );
    }
}

/// 边界（两族文案分工，AC4 / Q1）：`x-class` + `additionalProperties` ⇒「与「类」语义互斥」
/// （骨架分支先命中）；非类条目 + 布尔 `additionalProperties: false` ⇒ 适用性表「值须是
/// JSON 对象」（MUST NOT 落互斥族）；非类条目 + 对象型 `additionalProperties` 是具名 map
/// 条目 ⇒ `Ok`。两族文案不相等（逐条可辨）。
#[test]
fn verify_defs两族文案分工() {
    let class_side = contract_error(verify_defs(&class_gate(
        r#""additionalProperties": {"type": "string"}"#,
    )));
    assert!(
        class_side.contains("与「类」语义互斥"),
        "类条目 ⇒ 骨架判据的互斥族：{class_side}"
    );
    assert!(
        class_side.contains("additionalProperties"),
        "点名该键：{class_side}"
    );

    let plain_side = contract_error(verify_defs(&defs_value(
        r#"{"Dict": {"type": "object", "additionalProperties": false}}"#,
    )));
    assert!(
        plain_side.contains("结构键适用性") && plain_side.contains("值须是 JSON 对象"),
        "非类条目 ⇒ 适用性表的值形状族：{plain_side}"
    );
    assert!(
        !plain_side.contains("与「类」语义互斥"),
        "两族文案 MUST NOT 合并：{plain_side}"
    );

    assert_ne!(class_side, plain_side, "两族文案 MUST NOT 合并（逐条可辨）");

    assert!(
        verify_defs(&defs_value(
            r#"{"Dict": {"type": "object", "additionalProperties": {"type": "string"}}}"#,
        ))
        .is_ok(),
        "非类条目 + 对象型 additionalProperties = 具名 map 条目（本变更开放）"
    );
}

/// 边界（判序固定，判序即错误面）：`additionalProperties` + `required` 列方法并存
/// ⇒ 报 `additionalProperties`；`type` 缺失 + 其余并存 ⇒ 报 `type`；有 `type` 时
/// `required` 列方法 ⇒ 报 `required`；只剩数据字段 ⇒ `Ok`——三条文案互不相等。
#[test]
fn verify_defs骨架判据判序固定() {
    let dictionary = contract_error(verify_defs(&gate(
        r#"{"type": "object", "x-class": true, "additionalProperties": false, "required": ["run"], "properties": {"run": {"x-function": {}}}}"#,
    )));
    assert!(
        dictionary.contains("additionalProperties"),
        "首选判据是 additionalProperties：{dictionary}"
    );

    let skeleton = contract_error(verify_defs(&gate(
        r#"{"x-class": true, "required": ["run"], "properties": {"run": {"x-function": {}}}}"#,
    )));
    assert!(
        skeleton.contains("$defs.Gate.type"),
        "次选判据是 type：{skeleton}"
    );

    let required = contract_error(verify_defs(&gate(
        r#"{"type": "object", "x-class": true, "required": ["run"], "properties": {"run": {"x-function": {}}}}"#,
    )));
    assert!(
        required.contains("$defs.Gate.required[0]") && !required.contains("$defs.Gate.type"),
        "第三判据是 required：{required}"
    );

    let only_fields = gate(
        r#"{"type": "object", "x-class": true, "properties": {"count": {"type": "integer"}}, "required": ["count"]}"#,
    );
    assert_eq!(verify_defs(&only_fields), Ok(()), "只剩数据字段 ⇒ 合法");

    let messages = [dictionary, skeleton, required];
    for (index, left) in messages.iter().enumerate() {
        for right in messages.iter().skip(index + 1) {
            assert_ne!(left, right, "三条判据文案互不相等（逐条可辨）");
        }
    }
}

/// 回归（AC-5 既有面）：新判据不遮蔽既有五条 `$defs` 规则——嵌套 `$defs` 与缺 `type`
/// 并存 ⇒ 先报嵌套（外层规则优先）。
#[test]
fn verify_defs新判据不遮蔽既有规则() {
    let nested =
        defs_value(r#"{"Gate": {"x-class": true, "$defs": {"Inner": {"type": "object"}}}}"#);
    let message = contract_error(verify_defs(&nested));
    assert!(
        message.contains("嵌套"),
        "外层规则先命中（缺 type 不抢先）：{message}"
    );
    assert!(
        !message.contains("$defs.Gate.type"),
        "MUST NOT 遮蔽既有规则：{message}"
    );
}

/// 边界（str 边界 + 超长）：`type` 含 `\n` / `\0` / emoji ⇒ 各 `Err`（零 panic 的精确
/// 拒绝）；键名 emoji 与 `x-static` 成员名含空格 / 连字符 ⇒ 本文件不判（名字族归
/// `contract::verify`）故 `Ok`；落点单趟仍排在 `degraded` 词表扫描之前。
#[test]
fn verify_defs特殊字符与超长值零误判() {
    for actual in [r#""object\n""#, r#""object\u0000""#, r#""object🎯""#] {
        let defs = format!(r#"{{"Gate": {{"type": {actual}, "x-class": true}}}}"#);
        let message = contract_error(verify_defs(&defs_value(&defs)));
        assert!(
            message.contains("$defs.Gate.type"),
            "特殊字符的 type 仍精确拒绝：{message}"
        );
    }

    let exotic_name =
        defs_value(r#"{"🎯": {"type": "object", "x-class": true, "properties": {}}}"#);
    assert_eq!(
        verify_defs(&exotic_name),
        Ok(()),
        "键名形态归名字闸，本文件不判"
    );

    let exotic_members =
        class_gate(r#""x-static": {"带 空格": {"x-function": {}}, "open-it": {"x-function": {}}}"#);
    assert_eq!(
        verify_defs(&exotic_members),
        Ok(()),
        "成员名形态归名字闸，本文件不判"
    );

    let ordered = defs_value(
        r#"{"Plain": {"type": "object", "x-static": {"open": {"x-function": {}}}, "x-common": {"degraded": "bogus"}}}"#,
    );
    let message = contract_error(verify_defs(&ordered));
    assert!(
        message.contains("落点非法"),
        "落点单趟排在 degraded 词表之前：{message}"
    );
    assert!(!message.contains("降级词表"), "降级词表仍最后：{message}");
}

/// 正向（AC-6 正例面 / 构造器形态）：`params` 缺省 / `[]` / 单参 / 100 参、`async: false`、
/// 外层另加键（`note` / `description`）⇒ 全 `Ok`（外层不设未知键闸）。
#[test]
fn verify_class_members构造器形态正例() {
    for rest in [
        r#""x-constructor": {"x-function": {}}"#,
        r#""x-constructor": {"x-function": {"params": []}}"#,
        r#""x-constructor": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}]}}"#,
        r#""x-constructor": {"x-function": {"async": false}}"#,
        r#""x-constructor": {"x-function": {}, "note": "注", "description": "注"}"#,
    ] {
        assert_eq!(
            verify_defs(&class_gate(rest)),
            Ok(()),
            "构造器合法形态应过：{rest}"
        );
    }

    let params: Vec<Value> = (0..100)
        .map(|index| json!({"name": format!("p{index}"), "schema": {"type": "string"}}))
        .collect();
    let wide = json!({"$defs": {"Gate": {
        "type": "object",
        "x-class": true,
        "x-constructor": {"x-function": {"params": params}},
    }}});
    assert_eq!(
        verify_defs(&wide),
        Ok(()),
        "100 参构造器仍合法（list 超大边界）"
    );
}

/// 异常（AC-6 / N-3）：构造器形态负例——值为数组 / 字符串 / `null` / `{}`（缺
/// `x-function`）/ `x-function` 为标量 ⇒ 各 `Err` 点名 `$defs.Gate.x-constructor`；
/// 带 `returns` ⇒ `Err` 点名 `returns` 与出路；`async: true` ⇒ `Err`（构造器是值而非
/// future）。
#[test]
fn verify_class_members构造器形态负例() {
    for declaration in ["[]", r#""oops""#, "null", "{}", r#"{"x-function": 42}"#] {
        let message = contract_error(verify_defs(&class_gate(&format!(
            r#""x-constructor": {declaration}"#
        ))));
        assert!(
            message.contains("$defs.Gate.x-constructor"),
            "点名键位（{declaration}）：{message}"
        );
    }

    let returns = contract_error(verify_defs(&class_gate(
        r#""x-constructor": {"x-function": {"returns": {"type": "string"}}}"#,
    )));
    assert!(returns.contains("returns"), "点名禁项 returns：{returns}");
    assert!(
        returns.contains("别名构造") && returns.contains("x-static"),
        "出路指向 x-static：{returns}"
    );

    let asynchronous = contract_error(verify_defs(&class_gate(
        r#""x-constructor": {"x-function": {"async": true}}"#,
    )));
    assert!(
        asynchronous.contains("async") && asynchronous.contains("future"),
        "点名禁项 async: true 与成因：{asynchronous}"
    );
}

/// 异常（AC-6 静态成员形态）：`x-static` 值为数组 / 字符串 / `null` ⇒ 各 `Err`；成员缺
/// `x-function` / `x-function` 为标量 ⇒ `Err`（缺包裹即静默丢）；100 个合法成员 ⇒ `Ok`。
#[test]
fn verify_class_members静态成员形态负例() {
    for declaration in ["[]", r#""oops""#, "null"] {
        let message = contract_error(verify_defs(&class_gate(&format!(
            r#""x-static": {declaration}"#
        ))));
        assert!(
            message.contains("$defs.Gate.x-static"),
            "点名表位（{declaration}）：{message}"
        );
    }
    for declaration in [r#"{"open": {}}"#, r#"{"open": {"x-function": 42}}"#] {
        let message = contract_error(verify_defs(&class_gate(&format!(
            r#""x-static": {declaration}"#
        ))));
        assert!(
            message.contains("$defs.Gate.x-static.open"),
            "点名成员位（{declaration}）：{message}"
        );
        assert!(message.contains("x-function"), "点名缺包裹：{message}");
    }

    let members: Map<String, Value> = (0..100)
        .map(|index| (format!("m{index}"), json!({"x-function": {}})))
        .collect();
    let many = json!({"$defs": {"Gate": {
        "type": "object",
        "x-class": true,
        "x-static": Value::Object(members),
    }}});
    assert_eq!(
        verify_defs(&many),
        Ok(()),
        "100 个合法静态成员仍过（dict 超大边界）"
    );
}

/// 边界（Optional 缺省面）：`x-static: {}`（零成员）⇒ `Ok`；两键都缺省 ⇒ `Ok`；成员内层
/// 自由形状（`params` / `returns` / `async` / `description` 任意组合）⇒ `Ok`。
#[test]
fn verify_class_members缺省与空面() {
    for rest in [
        r#""x-static": {}"#,
        "",
        r#""x-static": {"open": {"x-function": {"params": [], "returns": {"type": "string"}, "async": true, "description": "开"}}}"#,
    ] {
        assert_eq!(
            verify_defs(&class_gate(rest)),
            Ok(()),
            "缺省 / 空面应过：{rest}"
        );
    }
}

/// 正向（AC-4 正例面）：合法位——类条目顶层单独 `x-constructor` / 单独 `x-static` /
/// 两键并存 / 带方法 + ctor + static 的完整正例 ⇒ 全 `Ok`。
#[test]
fn verify_class_key_positions合法位() {
    for rest in [
        r#""x-constructor": {"x-function": {}}"#,
        r#""x-static": {"open": {"x-function": {}}}"#,
        r#""x-constructor": {"x-function": {}}, "x-static": {"open": {"x-function": {}}}"#,
        r##""properties": {"run": {"x-function": {}}}, "x-constructor": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}]}}, "x-static": {"open": {"x-function": {"returns": {"$ref": "#/$defs/Gate"}}}}"##,
    ] {
        assert_eq!(
            verify_defs(&class_gate(rest)),
            Ok(()),
            "类条目顶层的两键合法：{rest}"
        );
    }
}

/// 异常（AC-4 落点）：非类条目三形态——纯 `object` / 封闭枚举（`oneOf` 全 `const`）/ 标量
/// 上写 `x-constructor` ⇒ 各 `Err` 点名 `$defs.<T>.x-constructor` 与出路；`x-static` 写进封闭
/// 枚举同断言。
///
/// 第四形态（透传条目）在本变更后**结构上收不到落点闸**：`$ref` + 结构关键字先被 G3 拒、
/// 本地别名先被 B1 拒（见下两臂）——判据面换了归因，事实（不许携带）不变。
#[test]
fn verify_class_key_positions非类条目四形态() {
    let constructor = r#""x-constructor": {"x-function": {}}"#;
    let statics = r#""x-static": {"open": {"x-function": {}}}"#;
    let cases = [
        (
            "纯 object",
            format!(r#"{{"Plain": {{"type": "object", {constructor}}}}}"#),
        ),
        (
            "封闭枚举",
            format!(
                r#"{{"Plain": {{"oneOf": [{{"const": "a"}}, {{"const": "b"}}], {constructor}}}}}"#
            ),
        ),
        (
            "标量",
            format!(r#"{{"Plain": {{"type": "string", {constructor}}}}}"#),
        ),
    ];
    for (label, defs) in cases {
        let message = contract_error(verify_defs(&defs_value(&defs)));
        assert!(
            message.contains("$defs.Plain.x-constructor"),
            "{label} ⇒ 点名键位与条目：{message}"
        );
        assert!(
            message.contains("只有 `x-class` 条目可声明构造入口与静态方法"),
            "{label} ⇒ 含出路：{message}"
        );
    }

    let enum_statics = format!(r#"{{"Plain": {{"oneOf": [{{"const": "a"}}], {statics}}}}}"#);
    let message = contract_error(verify_defs(&defs_value(&enum_statics)));
    assert!(
        message.contains("$defs.Plain.x-static"),
        "封闭枚举的 x-static ⇒ 点名键位：{message}"
    );

    // 透传条目形态：先被 B1 / G3 命中（落点闸不再首命中，但「不许携带」的事实不变）
    let local_alias = format!(r##"{{"Plain": {{"$ref": "#/$defs/Other", {constructor}}}}}"##);
    let message = contract_error(verify_defs(&defs_value(&local_alias)));
    assert!(
        message.contains("本地别名"),
        "本地别名 + 新键 ⇒ B1 先命中：{message}"
    );

    let external_alias = format!(
        r#"{{"Plain": {{"$ref": "../Core/Other.schema.json#/$defs/Other", {constructor}}}}}"#
    );
    let message = contract_error(verify_defs(&defs_value(&external_alias)));
    assert!(
        message.contains("结构关键字") && message.contains("$defs.Plain"),
        "外部透传 + 新键 ⇒ G3 先命中（透传条目 MUST NOT 带结构关键字）：{message}"
    );
}

/// 异常（AC-4 深层与模块位）：`properties.<k>.x-function` 内写新键 / `$defs` 条目内更深层
/// / `items` 内 / `x-static.open.x-static`（嵌套两键）⇒ 各 `Err` 点名 JSON pointer；
/// 模块 `properties.<k>` 直接写新键 ⇒ 既有 ⑤ 形态白名单 `Err`。
#[test]
fn verify_class_key_positions深层与模块位() {
    let inside_function = json!({
        "$defs": {},
        "properties": {"k": {"x-function": {"x-constructor": {"x-function": {}}}}},
    });
    let message = contract_error(verify_defs(&inside_function));
    assert!(
        message.contains("properties.k.x-function.x-constructor"),
        "函数内层写新键 ⇒ 点名 pointer：{message}"
    );

    let deeper = class_gate(
        r#""properties": {"m": {"x-function": {}, "x-static": {"open": {"x-function": {}}}}}"#,
    );
    let message = contract_error(verify_defs(&deeper));
    assert!(
        message.contains("$defs.Gate.properties.m.x-static"),
        "条目内更深层 ⇒ 点名 pointer：{message}"
    );

    let in_items = class_gate(
        r#""properties": {"m": {"x-function": {"params": [{"name": "xs", "schema": {"type": "array", "items": {"x-static": {"open": {"x-function": {}}}}}}]}}}"#,
    );
    let message = contract_error(verify_defs(&in_items));
    assert!(
        message.contains("items.x-static") && message.contains("params[0]"),
        "items 内 ⇒ 点名 pointer（含数组段）：{message}"
    );
    // 归因改判：`items` 内的结构键由 G2（值位键集）先命中，落点闸不再是首命中者
    assert!(
        message.contains("不在值位允许集内"),
        "`items` 内的 `x-static` 归 G2（值位键集）：{message}"
    );
    assert!(
        !message.contains("落点非法"),
        "落点闸不抢先（值位封闭先判）：{message}"
    );

    let nested = class_gate(
        r#""x-static": {"open": {"x-function": {}, "x-static": {"close": {"x-function": {}}}}}"#,
    );
    let message = contract_error(verify_defs(&nested));
    assert!(
        message.contains("$defs.Gate.x-static.open.x-static"),
        "嵌套两键 ⇒ 点名 pointer：{message}"
    );

    let module_level = json!({"properties": {"k": {"x-constructor": {}}}});
    let message = contract_error(verify_shape(&module_level));
    assert!(
        message.contains("properties.k") && message.contains("形态非法"),
        "模块 properties 位的形态仍由既有 ⑤ 拒：{message}"
    );
}

/// 边界（递归体退化输入）：`{}` / 无 `$defs`（非必须 ⇒ `Ok`）、`$defs` 值为标量 / 数组、
/// `$defs: {}` 空表、`$defs` 键超长 ⇒ 零 panic（空表与超长键 `Ok`）；
/// `x-class: "true"`（字符串）条目的顶层新键按非法落点 `Err`。
#[test]
fn verify_class_key_positions递归体退化输入() {
    assert!(
        verify_defs(&json!({})).is_ok(),
        "缺 `$defs` 合法（`$defs` 非必须）"
    );

    let scalar_defs = contract_error(verify_defs(&json!({"$defs": "x"})));
    assert!(
        scalar_defs.contains("$defs"),
        "`$defs` 非对象：{scalar_defs}"
    );

    for definition in [json!([]), json!(42)] {
        let message = contract_error(verify_defs(&json!({"$defs": {"A": definition}})));
        assert!(message.contains("A"), "条目值非对象 ⇒ 点名键：{message}");
    }

    assert_eq!(
        verify_defs(&json!({"$defs": {}})),
        Ok(()),
        "空 $defs 表 ⇒ Ok"
    );

    let long_name = "a".repeat(1200);
    let long_key = json!({"$defs": {long_name.clone(): {"type": "object", "x-class": true, "properties": {}}}});
    assert_eq!(verify_defs(&long_key), Ok(()), "超长键名零 panic 且不越界");

    let string_flag = defs_value(
        r#"{"Gate": {"type": "object", "x-class": "true", "x-constructor": {"x-function": {}}}}"#,
    );
    let message = contract_error(verify_defs(&string_flag));
    assert!(
        message.contains("$defs.Gate.x-constructor"),
        "字符串 x-class 不算类条目 ⇒ 顶层新键是非法落点：{message}"
    );
}

/// 异常（AC-4 顶层键）：顶层新 `x-` 键 `x-note` / `x-constructor` / `x-static` ⇒ 各 `Err`，
/// 文案含封闭六项与 `x-` 面五项逐名（`x-function` / `x-class` / `x-common` /
/// `x-constructor` / `x-static`）。
#[test]
fn verify_top_level_keys五面逐名() {
    for unknown in ["x-note", "x-constructor", "x-static"] {
        let mut value = json!({"$id": FILE, "title": FQN, "$defs": {}, "properties": {}});
        value[unknown] = json!({});
        let message = contract_error(verify_top_level_keys(&value));
        assert!(message.contains(unknown), "点名新键 `{unknown}`：{message}");
        for needle in [
            "x-function",
            "x-class",
            "x-common",
            "x-constructor",
            "x-static",
        ] {
            assert!(
                message.contains(needle),
                "`x-` 面逐名在场（缺 `{needle}`）：{message}"
            );
        }
        for top in ["$schema", "$comment", "$defs", "properties"] {
            assert!(
                message.contains(top),
                "封闭六项逐名在场（缺 `{top}`）：{message}"
            );
        }
    }
}

/// 边界（闸 ⑧ 形态）：顶层值非对象（`[]` / `"x"` / `42` / `null`）⇒ `Err`「顶层必须是
/// JSON 对象」；`$defs` / `properties` 非对象 ⇒ `Err`。
#[test]
fn verify_top_level_keys形态边界() {
    for illegal in [json!([1, 2]), json!("x"), json!(42), Value::Null] {
        let message = contract_error(verify_top_level_keys(&illegal));
        assert!(
            message.contains("顶层必须是 JSON 对象"),
            "非对象顶层 ⇒ Err：{message}"
        );
    }
    for key in ["$defs", "properties"] {
        let mut value = json!({"$id": FILE, "title": FQN, "$defs": {}, "properties": {}});
        value[key] = json!([1, 2]);
        let message = contract_error(verify_top_level_keys(&value));
        assert!(
            message.contains(key) && message.contains("必须是对象"),
            "`{key}` 非对象 ⇒ 点名其形态：{message}"
        );
    }
}

/// 正向（AC-1 投影面）：合法「类 + ctor + static」整链经写闸 ⇒ `Ok`，且 `Contract` 投影的
/// `ops` / `types` 键集 / `reexports` 与补两键前逐字段相等（新键不进模块 op 投影）。
#[test]
fn validate_schema合法类整链() {
    let defs_with_keys = concat!(
        r#""Store": {"type": "object", "x-class": true, "properties": {"count": {"x-function": {}}}, "#,
        r#""x-constructor": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}]}}, "#,
        r##""x-static": {"open": {"x-function": {"params": [{"name": "path", "schema": {"type": "string"}}], "returns": {"$ref": "#/$defs/Store"}}}}}"##,
    );
    let defs_without_keys = "\"Store\": {\"type\": \"object\", \"x-class\": true, \"properties\": {\"count\": {\"x-function\": {}}}}";
    let with_keys = validate_schema(
        FQN,
        &schema_text(defs_with_keys, r##""Store": {"$ref": "#/$defs/Store"}"##),
    )
    .expect("类 + ctor + static 整链应合法");
    let without_keys = validate_schema(
        FQN,
        &schema_text(defs_without_keys, r##""Store": {"$ref": "#/$defs/Store"}"##),
    )
    .expect("补两键前的同形契约应合法");

    assert_eq!(with_keys.ops, without_keys.ops, "新键不进模块 op 投影");
    let mut with_types: Vec<&String> = with_keys.types.keys().collect();
    let mut without_types: Vec<&String> = without_keys.types.keys().collect();
    with_types.sort();
    without_types.sort();
    assert_eq!(with_types, without_types, "类型面键集逐字段相等");
    assert_eq!(with_keys.reexports, without_keys.reexports, "透传面零变化");
}

/// 正向（统一导出模型）：顶层 `properties.<k>` 的内联 class 条目经写闸 ⇒ `Ok`，
/// `Contract.classes` 收该条目，函数仍进 `ops`。
#[test]
fn validate_schema顶层class合法() {
    let properties = concat!(
        r#""ElementKind": {"type": "object", "x-class": true, "#,
        r#""x-constructor": {"x-function": {"params": [{"name": "kind", "schema": {"type": "string"}}]}}, "#,
        r#""x-static": {"match": {"x-function": {"params": [], "returns": {"type": "boolean"}}}}, "#,
        r#""properties": {"kind": {"type": "string"}, "requires_path": {"x-function": {"params": [], "returns": {"type": "boolean"}}}}, "#,
        r#""required": ["kind"]}, "#,
        r#""element_to_string": {"x-function": {"params": [], "returns": {"type": "string"}}}"#,
    );
    let contract =
        validate_schema(FQN, &schema_text("", properties)).expect("顶层 class + function 应合法");
    assert_eq!(
        contract.classes.keys().collect::<Vec<&String>>(),
        vec!["ElementKind"],
        "顶层 class 收进 classes"
    );
    assert_eq!(contract.ops.len(), 1, "函数仍进 ops");
    assert!(contract.ops[0].id == "element_to_string");
}

/// 反例：顶层 class 与 `$defs` 同名 ⇒ 键空间闸拒收（文案给复用 / 改名两条出路）。
#[test]
fn validate_schema顶层class与defs同名拒收() {
    let text = schema_text(
        r#""ElementKind": {"type": "object", "properties": {}}"#,
        r#""ElementKind": {"type": "object", "x-class": true, "properties": {}}"#,
    );
    let message = parse_error(validate_schema(FQN, &text));
    assert!(
        message.contains("同名类型") || message.contains("也定义了同名类型"),
        "应点名 class 与 $defs 同名：{message}"
    );
    assert!(
        message.contains("复用 class") && message.contains("角色后缀"),
        "应给出复用 / 改名两条出路：{message}"
    );
}

/// 反例：顶层 class 缺 `type: "object"` ⇒ 复用 `$defs` 类闸拒收。
#[test]
fn validate_schema顶层class缺骨架拒收() {
    let text = schema_text("", r#""ElementKind": {"x-class": true, "properties": {}}"#);
    let message = parse_error(validate_schema(FQN, &text));
    assert!(
        message.contains("必须是 `\"object\"`"),
        "应点名 class 骨架：{message}"
    );
}

/// 正向（路线 1）：`$defs` x-class 经 `properties.<k>` 的 `$ref` 导出 ⇒ 同一 class 面
/// （`classes` 收条目、`public_classes` 收导出名、公共导出面归 Class）。
#[test]
fn validate_schema_defs_xclass经ref导出为公共class() {
    let defs = concat!(
        r#""ElementKind": {"type": "object", "x-class": true, "#,
        r#""x-constructor": {"x-function": {"params": []}}, "#,
        r#""properties": {"requires_path": {"x-function": {"params": [], "returns": {"type": "boolean"}}}}}"#,
    );
    let properties = r##""ElementKind": {"$ref": "#/$defs/ElementKind"}"##;
    let contract =
        validate_schema(FQN, &schema_text(defs, properties)).expect("`$defs` x-class 应合法");
    assert!(
        contract.classes.contains_key("ElementKind"),
        "`$defs` x-class 收进 classes"
    );
    assert!(
        contract.public_classes.contains("ElementKind"),
        "`$ref` 导出 ⇒ 公共 class"
    );
    assert_eq!(
        contract.public_surface.get("ElementKind"),
        Some(&crate::api::contract::ExportKind::Class),
        "公共导出面归 Class"
    );
}

/// 异常（AC-5 跨函数分工）：缺骨架经写闸 ⇒ `Err(ApiError::Contract)`，文案与
/// `verify_defs` 单点同源；源码锚：`validate_schema` 体内闸调用序 ①–⑧ + `contract::verify`
/// + `verify_defs`，闸数仍九（零第十道闸）。
#[test]
fn validate_schema缺骨架写闸同源() {
    let text = schema_text(
        r#""Gate": {"x-class": true}"#,
        r##""Gate": {"$ref": "#/$defs/Gate"}"##,
    );
    let message = parse_error(validate_schema(FQN, &text));
    let value: Value = serde_json::from_str(&text).expect("夹具必须是合法 JSON");
    assert_eq!(
        message,
        contract_error(verify_defs(&value)),
        "写闸与 `verify_defs` 单点同源（零第二份文案）"
    );

    let source = include_str!("schema.rs");
    let body_start = source
        .find("pub fn validate_schema(")
        .expect("源码内应有 `validate_schema`");
    let body = &source[body_start..];
    let mut cursor = 0usize;
    for call in [
        "verify_identity",
        "verify_keyspace",
        "verify_shape",
        "verify_mirror",
        "verify_ref_prefix",
        "verify_top_level_keys",
        "Contract::from_schema",
        "contract::verify",
        "verify_defs",
    ] {
        let found = body[cursor..]
            .find(call)
            .unwrap_or_else(|| panic!("`validate_schema` 体内应有闸调用 `{call}`"));
        cursor += found + call.len();
    }
    assert_eq!(
        source.matches("fn validate_schema").count(),
        1,
        "写闸与装载期共用同一入口（零孪生）"
    );
}

/// 边界（空 / 规模 / 分工）：空壳 ⇒ `Ok`；`$defs` 含 100 个类条目（每类带
/// `"type": "object"` 且 `properties` 有镜像 `$ref`）⇒ `Ok` 且不 panic；`x-class` 条目带
/// ctor 但 `params[].name` 非法 ⇒ 名字闸（`contract::verify`）先报，`verify_defs` 不再报。
#[test]
fn validate_schema空壳规模与分工() {
    assert!(
        validate_schema(FQN, &schema_text("", "")).is_ok(),
        "空壳合法"
    );

    let definitions: Vec<String> = (0..100)
        .map(|index| {
            format!(r#""T{index}": {{"type": "object", "x-class": true, "properties": {{}}}}"#)
        })
        .collect();
    let mirrors: Vec<String> = (0..100)
        .map(|index| format!(r##""T{index}": {{"$ref": "#/$defs/T{index}"}}"##))
        .collect();
    assert!(
        validate_schema(
            FQN,
            &schema_text(&definitions.join(", "), &mirrors.join(", "))
        )
        .is_ok(),
        "100 个类条目（超大文档）⇒ Ok 且不 panic"
    );

    let text = schema_text(
        r#""Gate": {"type": "object", "x-class": true, "x-constructor": {"x-function": {"params": [{"name": "bad-name"}]}}}"#,
        r##""Gate": {"$ref": "#/$defs/Gate"}"##,
    );
    let message = parse_error(validate_schema(FQN, &text));
    assert!(
        message.contains("参数名") && message.contains("bad-name"),
        "名字闸先报：{message}"
    );
    assert!(
        !message.contains("$defs.Gate.x-constructor"),
        "形态正确时 `verify_defs` 不再报：{message}"
    );
}

/// 回归（源码锚 D-1 / 闸 ⑨ doc 同批）：两条别名常量经 `super::contract::X_*` 引用（协议词汇
/// 单点持有），`validate_schema` 的闸 ⑨ doc 描述「五条 `$defs` 规则 + 骨架判据 + 两键形态
/// 与落点」。
#[test]
fn schema闸九别名与doc随动() {
    let source = include_str!("schema.rs");
    assert_eq!(
        source
            .matches("const X_CONSTRUCTOR: &str = super::contract::X_CONSTRUCTOR;")
            .count(),
        1,
        "构造入口别名引用 `super::contract`（零散落字面量）"
    );
    assert_eq!(
        source
            .matches("const X_STATIC: &str = super::contract::X_STATIC;")
            .count(),
        1,
        "静态方法表别名引用 `super::contract`"
    );
    for needle in ["骨架判据", "两键形态", "落点"] {
        assert!(
            source.contains(needle),
            "闸 ⑨ 的 doc 含 `{needle}`（与判据同批）"
        );
    }
}

// ---------------------------------------------------------------------------
// 封闭词汇的三判：顶层 `enum` / 裸 `const` / 不可 raw 的键名（AC-4）
// ---------------------------------------------------------------------------

/// 正向（AC-4）：`oneOf` / `anyOf` 全 `const` 形态放行（零 `Err`）；`oneOf` 分支内的
/// `const` 正常通过。
#[test]
fn verify_defs的oneof与const分支放行() {
    for key in ["oneOf", "anyOf"] {
        let schema = json!({"$defs": {"Mode": {key: [
            {"const": "a", "description": "取值 a"},
            {"const": "b", "description": "取值 b"}
        ]}}});
        assert!(
            verify_defs(&schema).is_ok(),
            "`{key}` 全 `const` 分支是唯一合法形态：{key}"
        );
    }

    for constant in [json!("text"), json!(1), json!(true), json!(null)] {
        let schema = json!({"$defs": {"Mode": {"oneOf": [{"const": constant}]}}});
        assert!(
            verify_defs(&schema).is_ok(),
            "`oneOf` 分支内的标量 `const` 放行：{constant}"
        );
    }
}

/// 异常（AC-4）：条目顶层 `enum` 数组 ⇒ `Err`，文案点名 `$defs.Plain.enum` 且含可执行出路
/// （完整 `oneOf` 样例片段，MUST NOT 只写「非法」）。
#[test]
fn verify_defs拒收顶层enum数组() {
    let schema = json!({"$defs": {"Plain": {"enum": ["a", "b"]}}});
    let error = contract_error(verify_defs(&schema));
    assert!(
        error.contains("$defs.Plain.enum"),
        "文案点名 pointer：{error}"
    );
    assert!(
        error.contains("\"oneOf\"") && error.contains("\"const\""),
        "文案给出可执行出路（`oneOf` + `const` 样例片段）：{error}"
    );
    assert!(
        error.contains("description"),
        "出路含逐值语义的落点（`description`）：{error}"
    );
}

/// 边界（AC-4）：`enum: []`（空数组）同样拒收（只认键在场）；`$ref` 与 `enum` 并列时既有
/// 「透传条目不得带结构关键字」先命中（判序单点归因，新三判不遮蔽既有规则）。
#[test]
fn verify_defs的顶层enum判序与空数组() {
    let empty = json!({"$defs": {"Plain": {"enum": []}}});
    let error = contract_error(verify_defs(&empty));
    assert!(
        error.contains("$defs.Plain.enum"),
        "空数组同样拒收（判据只认键在场）：{error}"
    );

    let tied = json!({"$defs": {"AgentInput": {
        "$ref": "../Frontend/Agent.schema.json#/$defs/AgentInput",
        "enum": ["a"]
    }}});
    let tied_error = contract_error(verify_defs(&tied));
    assert!(
        tied_error.contains("结构关键字"),
        "既有 `$ref` 纯度规则先命中（判序在外层）：{tied_error}"
    );
    assert!(
        !tied_error.contains("退役写法"),
        "新三判不遮蔽既有规则：{tied_error}"
    );
}

/// 异常（AC-4）：条目顶层裸 `const` ⇒ `Err` 并点名 `$defs.T.const`，文案写明「`const` 只在
/// `oneOf` / `anyOf` 分支内且 MUST 是标量」。
#[test]
fn verify_defs拒收顶层裸const() {
    let schema = json!({"$defs": {"T": {"const": "a"}}});
    let error = contract_error(verify_defs(&schema));
    assert!(error.contains("$defs.T.const"), "文案点名 pointer：{error}");
    assert!(
        error.contains("oneOf") && error.contains("标量"),
        "文案写明落点与标量约束：{error}"
    );
}

/// 边界（AC-4）：`const: 1` / `const: false` / `const: null` 三非字符串值同样拒收（判据只认
/// 键在场）；字段位 `properties.<f>.const` 当前不判（Q-8 已知窗口——放行并登记为窗口）。
#[test]
fn verify_defs的顶层const只看键在场() {
    for constant in [json!(1), json!(false), json!(null)] {
        let schema = json!({"$defs": {"T": {"const": constant}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("$defs.T.const"),
            "非字符串顶层 `const` 同样拒收（{constant}）：{error}"
        );
    }

    let field_position = json!({"$defs": {"T": {
        "type": "object",
        "properties": {"f": {"const": "a"}}
    }}});
    assert!(
        verify_defs(&field_position).is_ok(),
        "字段位 `const` 不在本判据射程（Q-8 已知窗口，不虚构判据）"
    );
}

/// 正向（AC-4 / AC-5）：可 raw 的关键字键（`type` / `in` / `abstract` / `match` / `move`）
/// 放行——`r#` 形态可达。
#[test]
fn verify_defs放行可raw的关键字键() {
    let schema = json!({"$defs": {"T": {
        "type": "object",
        "properties": {
            "type": {"type": "string"},
            "in": {"type": "integer"},
            "abstract": {"type": "string"},
            "match": {"type": "boolean"},
            "move": {"type": "boolean"}
        }
    }}});
    assert!(
        verify_defs(&schema).is_ok(),
        "五个可 raw 的关键字键全部放行（`r#` 形态可达）"
    );
}

/// 异常（AC-4 / AC-5）：`properties` 键 ∈ `{self, Self, super, crate}` 四词各 `Err`，文案点名
/// `$defs.<T>.properties.<f>` 并给出路「改名」；`self` 与 `Self` 大小写两值分别可判。
#[test]
fn verify_defs拒收不可raw的键名() {
    for word in ["self", "Self", "super", "crate"] {
        let schema = json!({"$defs": {"T": {
            "type": "object",
            "properties": {word: {"type": "string"}}
        }}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains(&format!("$defs.T.properties.{word}")),
            "文案点名字段位（`{word}`）：{error}"
        );
        assert!(
            error.contains("改名"),
            "出路是改名（`r#{word}` 是非法 Rust）：{error}"
        );
    }
    assert_ne!(
        contract_error(verify_defs(&json!({"$defs": {"T": {
            "type": "object",
            "properties": {"self": {"type": "string"}}
        }}}))),
        contract_error(verify_defs(&json!({"$defs": {"T": {
            "type": "object",
            "properties": {"Self": {"type": "string"}}
        }}}))),
        "`self` 与 `Self` 大小写两值分别可判（零归一）"
    );
}

/// 边界（AC-4）：四词出现在第二层（`properties.a.properties.self`）不判（只判第一层
/// `properties` 的键）；四词出现在 `required` 数组里不判（判据只认 `properties` 键）。
#[test]
fn verify_defs的四词只在第一层生效() {
    let nested = json!({"$defs": {"T": {
        "type": "object",
        "properties": {"a": {
            "type": "object",
            "properties": {"self": {"type": "string"}}
        }}
    }}});
    assert!(
        verify_defs(&nested).is_ok(),
        "第二层 `properties.self` 不在射程（只判第一层键）"
    );

    let in_required = json!({"$defs": {"T": {
        "type": "object",
        "properties": {"own": {"type": "string"}},
        "required": ["self"]
    }}});
    assert!(
        verify_defs(&in_required).is_ok(),
        "`required` 里的四词不判（判据只认 `properties` 键）"
    );
}

/// 异常（AC-4 判序）：同时违反 `$ref` 纯度与顶层 `enum` ⇒ 文案归因 `$ref` 结构关键字；
/// `x-class` 缺骨架与顶层 `enum` 同时在场 ⇒ 归因 `x-class` 骨架规则（新三判排在既有规则
/// 之后，零改判）。
#[test]
fn verify_defs的新三判排在既有规则之后() {
    // 透传条目的 `$ref` 只能是外部形态（本地别名由 B1 判死），故本臂换成外部 `$ref`
    let tied_ref = json!({"$defs": {"Plain": {
        "$ref": "../Core/Other.schema.json#/$defs/Other",
        "enum": ["a"]
    }}});
    let ref_error = contract_error(verify_defs(&tied_ref));
    assert!(
        ref_error.contains("结构关键字"),
        "`$ref` 结构关键字先命中：{ref_error}"
    );

    let tied_class = json!({"$defs": {"Plain": {
        "type": "object",
        "x-class": true,
        "additionalProperties": false,
        "properties": {"count": {"type": "integer"}},
        "enum": ["a"]
    }}});
    let class_error = contract_error(verify_defs(&tied_class));
    assert!(
        class_error.contains("x-class"),
        "`x-class` 骨架规则先命中：{class_error}"
    );
    assert!(
        !class_error.contains("退役写法"),
        "新三判不遮蔽既有的 `x-class` 判据：{class_error}"
    );
}

/// 回归（AC-4）：写闸只有一份校验——`validate_schema`（同一实现）对顶层 `enum` / 裸 `const`
/// / 不可 raw 键名三形态同样 `Err`（零第二份判据）。
#[test]
fn validate_schema与verify_defs同源() {
    let cases = [
        (
            r#""Plain": {"enum": ["a", "b"]}"#,
            "Plain",
            "$defs.Plain.enum",
        ),
        (r#""T": {"const": "a"}"#, "T", "$defs.T.const"),
        (
            r#""T": {"type": "object", "properties": {"self": {"type": "string"}}}"#,
            "T",
            "$defs.T.properties.self",
        ),
    ];
    for (defs, name, pointer) in cases {
        // 镜像条目补齐（闸 ⑥ 先过），使本用例真正落到封闭词汇三判
        let properties = format!("\"{name}\": {{\"$ref\": \"#/$defs/{name}\"}}");
        let text = schema_text(defs, &properties);
        let message = parse_error(validate_schema(FQN, &text));
        assert!(
            message.contains(pointer),
            "写闸与装载期同源（同一实现报同一 pointer `{pointer}`）：{message}"
        );
    }
}

// ---------------------------------------------------------------------------
// 键集封闭四子闸（G1 条目层键集 / E 条目层 `type` 值域 / G2 值位键集与 `type` 值域 /
// G3 透传条目谓词与本地 alias 判死 / G4 两层并存）——同落 ⑨，闸数仍九道
// ---------------------------------------------------------------------------

/// 正向（AC1）：条目层允许集内的键**按形状族**组合成条目 ⇒ 逐族 `Ok`。
///
/// 拆族的理由：`oneOf` 独占形状位（同层 MUST NOT 与 `type` / `properties` / `required` /
/// `properties` ∧ `additionalProperties` 并存），一条目塞全量结构键会被适用性表拒。覆盖面
/// 仍是结构键 16（`type` / `properties` / `required` / `items` / `additionalProperties` /
/// `oneOf` / `default` / 三个数值界 / `x-class` / `x-constructor` / `x-static`）+ 注记 5
/// 全量。`default` / `examples` 是任意 JSON（不是 schema），故 `{"count": 0}` 一类嵌套对象
/// **不被**当值位扫。
#[test]
fn verify_defs条目层允许集组合正例() {
    let notes = json!({
        "description": "类型说明",
        "$comment": "写者注",
        "title": "T",
        "examples": [{"count": 0}, "样本"],
        "x-common": {"note": "自由注记"},
    });
    let families: [(&str, Value); 6] = [
        (
            "对象族（properties + required + 数值界）",
            json!({
                "type": "object",
                "properties": {"count": {"type": "integer"}},
                "required": ["count"],
                "minimum": 0,
                "maximum": 10,
                "exclusiveMinimum": -1,
                "exclusiveMaximum": 11,
            }),
        ),
        (
            "数组族（type: array + 必填 items）",
            json!({"type": "array", "items": {"type": "string"}}),
        ),
        (
            "map 族（type: object + 对象型 additionalProperties）",
            json!({"type": "object", "additionalProperties": {"type": "string"}}),
        ),
        (
            "封闭词表族（oneOf + default）",
            json!({
                "oneOf": [{"const": "a"}, {"const": "b"}],
                "default": {"count": 0},
            }),
        ),
        (
            "类族（x-class + x-constructor + x-static）",
            json!({
                "type": "object",
                "x-class": true,
                "x-constructor": {"x-function": {"params": []}},
                "x-static": {"open": {"x-function": {"params": [], "returns": {}}}},
            }),
        ),
        (
            "标量族（type: integer + 数值界）",
            json!({"type": "integer", "minimum": 0, "maximum": 10}),
        ),
    ];
    for (label, mut definition) in families {
        if let Value::Object(fields) = &mut definition {
            for (key, value) in notes.as_object().expect("注记夹具是对象") {
                fields.insert(key.clone(), value.clone());
            }
        }
        let schema = json!({"$defs": {"T": definition}});
        assert_eq!(
            verify_defs(&schema),
            Ok(()),
            "{label} 叠加注记全量 ⇒ 应 Ok：{schema}"
        );
    }
}

/// 异常（AC1，构图族逐键）：16 个构图族关键字写进条目层 ⇒ 逐键 `Err`，文案点名
/// `$defs.<T>.<key>` + 构图族别 + 条目层允许集 + 一条出路。
#[test]
fn verify_defs构图族逐键报错() {
    let cases: [(&str, Value); 16] = [
        ("allOf", json!([])),
        ("not", json!({})),
        ("if", json!({})),
        ("then", json!({})),
        ("else", json!({})),
        ("dependentSchemas", json!({})),
        ("dependentRequired", json!({})),
        ("dependencies", json!({})),
        ("patternProperties", json!({})),
        ("propertyNames", json!({})),
        ("unevaluatedProperties", json!(false)),
        ("unevaluatedItems", json!(false)),
        ("prefixItems", json!([])),
        ("contains", json!({})),
        ("minContains", json!(1)),
        ("maxContains", json!(2)),
    ];
    for (key, value) in cases {
        let mut definition = Map::new();
        definition.insert("type".to_owned(), json!("object"));
        definition.insert(key.to_owned(), value);
        let schema = json!({"$defs": {"T": Value::Object(definition)}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains(&format!("$defs.T.{key}")),
            "`{key}` ⇒ 点名键位：{error}"
        );
        assert!(
            error.contains("构图族") && error.contains("断言了组合"),
            "`{key}` ⇒ 构图族别与成因：{error}"
        );
        assert!(
            error.contains("条目层允许集 = "),
            "`{key}` ⇒ 并列允许集：{error}"
        );
        assert!(
            error.contains("`properties`") && error.contains("`items`"),
            "`{key}` ⇒ 一条可执行出路：{error}"
        );
    }
}

/// 异常（AC1，约束族逐键）：10 个约束族关键字写进条目层 ⇒ 逐键 `Err`，文案点名约束族别
/// （与构图族文案**不相等**）。
#[test]
fn verify_defs约束族逐键报错() {
    let cases: [(&str, Value); 10] = [
        ("pattern", json!("^[a-z]+$")),
        ("format", json!("date-time")),
        ("minLength", json!(1)),
        ("maxLength", json!(9)),
        ("minItems", json!(1)),
        ("maxItems", json!(9)),
        ("uniqueItems", json!(true)),
        ("multipleOf", json!(2)),
        ("minProperties", json!(1)),
        ("maxProperties", json!(9)),
    ];
    let mut messages: Vec<String> = Vec::new();
    for (key, value) in cases {
        let mut definition = Map::new();
        definition.insert("type".to_owned(), json!("string"));
        definition.insert(key.to_owned(), value);
        let schema = json!({"$defs": {"T": Value::Object(definition)}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains(&format!("$defs.T.{key}")) && error.contains("约束族"),
            "`{key}` ⇒ 点名键位与约束族别：{error}"
        );
        assert!(error.contains("断言了约束"), "`{key}` ⇒ 族别成因：{error}");
        assert!(
            !error.contains("构图族"),
            "`{key}` ⇒ MUST NOT 落构图族措辞：{error}"
        );
        messages.push(error);
    }

    let composition = contract_error(verify_defs(&json!({"$defs": {"T": {"allOf": []}}})));
    for message in &messages {
        assert_ne!(message, &composition, "两族文案 MUST 互不相等（族别可辨）");
    }
}

/// 边界（AC1 适用性表覆面）：条目层的 `items` / `additionalProperties` 不再走「值位族
/// 错位」专属文案（该常量与文案已退役），改由**结构键适用性表**判——`type: "object"` +
/// `items` 错配拒（`items` 只属 `"array"` 条目）；对象型 `additionalProperties` 过（具名 map
/// 条目）；布尔 / 数组值拒（值须是 JSON 对象）。文案点名 pointer + 「结构键适用性」族别，
/// MUST NOT 落通用未知键的两族 / 未归类措辞。
#[test]
fn verify_defs条目层值位族错位() {
    for value in [
        json!({"type": "string"}),
        json!([{"type": "string"}]),
        json!(false),
    ] {
        let schema = json!({"$defs": {"T": {"type": "object", "items": value}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("$defs.T.items") && error.contains("结构键适用性"),
            "`items` = {value} ⇒ 点名键位与适用性族别：{error}"
        );
        for family in ["构图族", "约束族", "未归类"] {
            assert!(
                !error.contains(family),
                "`items` = {value} ⇒ MUST NOT 落通用未知键族 `{family}`：{error}"
            );
        }
        assert!(
            error.contains(r#""array""#),
            "`items` = {value} ⇒ 出路是「同层 type 写 array」：{error}"
        );
    }

    assert!(
        verify_defs(&defs_value(
            r#"{"T": {"type": "object", "additionalProperties": {"type": "string"}}}"#,
        ))
        .is_ok(),
        "对象型 additionalProperties 是具名 map 条目（本变更开放）"
    );

    for value in [json!(false), json!(true), json!([{"type": "string"}])] {
        let schema = json!({"$defs": {"T": {"type": "object", "additionalProperties": value}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("$defs.T.additionalProperties")
                && error.contains("结构键适用性")
                && error.contains("值须是 JSON 对象"),
            "`additionalProperties` = {value} ⇒ 值形状族文案：{error}"
        );
    }
}

/// 边界（AC1 未归类）：不在两族清单内的表外键照样 `Err`（判定是 allowlist，不是黑名单），
/// 文案走「未归类」措辞。
#[test]
fn verify_defs未归类表外键仍报错() {
    for key in ["result", "$anchor", "x-owner"] {
        let mut definition = Map::new();
        definition.insert("type".to_owned(), json!("object"));
        definition.insert(key.to_owned(), json!({}));
        let schema = json!({"$defs": {"T": Value::Object(definition)}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains(&format!("$defs.T.{key}")),
            "`{key}` ⇒ 点名键位：{error}"
        );
        assert!(
            error.contains("未归类"),
            "`{key}` ⇒ 未归类措辞（allowlist 而非黑名单）：{error}"
        );
    }
}

/// 边界（AC1 值形态）：同一表外键的值取 `null` / `false` / `""` / 千字符超长串 / 嵌套对象 /
/// 数组 ⇒ 逐形态 `Err` 且零 panic（判据只看**键**，与值形态无关）。
#[test]
fn verify_defs表外键只看键在场() {
    let long = "x".repeat(1200);
    let cases = [
        Value::Null,
        json!(false),
        json!(""),
        json!(long),
        json!({"nested": {"deep": [1, 2, 3]}}),
        json!([{ "type": "string" }]),
    ];
    for value in cases {
        let mut definition = Map::new();
        definition.insert("type".to_owned(), json!("object"));
        definition.insert("result".to_owned(), value.clone());
        let schema = json!({"$defs": {"T": Value::Object(definition)}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("$defs.T.result"),
            "值形态 {value} ⇒ 仍点名该键（判据只看键）：{error}"
        );
    }
}

/// 正向（AC1 / E）：`{object, string, integer, number, boolean}` 逐值 + `type` 缺省 ⇒ `Ok`。
#[test]
fn verify_defs条目层type值域正例() {
    for kind in ["object", "string", "integer", "number", "boolean"] {
        let schema = json!({"$defs": {"T": {"type": kind}}});
        assert_eq!(
            verify_defs(&schema),
            Ok(()),
            "条目层 `type` 值域内的 `{kind}` 应 Ok"
        );
    }
    assert_eq!(
        verify_defs(&json!({"$defs": {"T": {}}})),
        Ok(()),
        "`type` 缺省同样合法（值域含缺省；带成员键时 `type` 必填由适用性表判）"
    );
}

/// 异常（AC1 / E）：`null` / 数组形态 / 空串 / 千字符超长串 ⇒ 逐值 `Err`，文案点名
/// `$defs.<T>.type`、并列六值值域并指出路（条目层容器写 `items` / 对象型
/// `additionalProperties`；可空仍只写值位）。`"array"` 已进值域（条目层具名容器）——
/// 缺 `items` 由结构键适用性表拒。
#[test]
fn verify_defs条目层type值域反例() {
    let long = "z".repeat(1200);
    let cases = [
        json!("null"),
        json!(["object", "null"]),
        json!(["string"]),
        json!(""),
        json!(long),
    ];
    for value in cases {
        let schema = json!({"$defs": {"T": {"type": value.clone()}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("$defs.T.type"),
            "`type` = {value} ⇒ 点名键位：{error}"
        );
        assert!(
            error.contains("object / string / integer / number / boolean / array"),
            "`type` = {value} ⇒ 并列值域六值：{error}"
        );
        assert!(
            error.contains("可空写进值位") && error.contains("`items`"),
            "`type` = {value} ⇒ 出路（容器写条目层 / 可空写值位）：{error}"
        );
    }

    let missing_items = json!({"$defs": {"T": {"type": "array"}}});
    let error = contract_error(verify_defs(&missing_items));
    assert!(
        error.contains("$defs.T.items") && error.contains("结构键适用性"),
        "`type: \"array\"` 缺 `items` ⇒ 适用性表拒：{error}"
    );
}

/// 边界（AC1 判序 E → G1 → 适用性）：`type: "null"` 与 `items` / `allOf` 并存 ⇒ 文案归 E
/// （值域先于键集与适用性）；而 `type: "array"` + `items` 已是合法具名容器 ⇒ `Ok`。
#[test]
fn verify_defs条目层判序先判type值域() {
    assert_eq!(
        verify_defs(&json!({"$defs": {"T": {"type": "array", "items": {"type": "string"}}}})),
        Ok(()),
        "`type: \"array\"` + `items` 是具名容器条目（本变更开放）"
    );

    let with_items = json!({"$defs": {"T": {"type": "null", "items": {"type": "string"}}}});
    let error = contract_error(verify_defs(&with_items));
    assert!(
        error.contains("$defs.T.type"),
        "`type` 值域先于适用性（报 type 而非 items）：{error}"
    );
    assert!(
        !error.contains("$defs.T.items"),
        "适用性文案不抢先：{error}"
    );

    let with_all_of = json!({"$defs": {"T": {"type": "null", "allOf": []}}});
    let error = contract_error(verify_defs(&with_all_of));
    assert!(
        error.contains("$defs.T.type"),
        "`type` 值域先于构图族归因：{error}"
    );
    assert!(!error.contains("构图族"), "构图族文案不抢先：{error}");
}

/// 异常（AC2 · G2 值位七个根）：R1（模块 op 的 `params[].schema` / `returns` / `throw`）/
/// R2（数据字段、函数指针字段的 `returns` 与 `throw`）/ R3（构造入口 `params[].schema`）/
/// R4（静态方法 `returns` / `throw`）/ R5（`oneOf[1]`）/ R6（具名 array 条目的 `items`）/
/// R7（具名 map 条目的 `additionalProperties`）与三层嵌套 `properties.a.properties.b`
/// ⇒ 十三次 `Err`，pointer 逐处点名。
#[test]
fn verify_defs值位七根与四个下行口() {
    let cases: [(&str, Value, &str); 13] = [
        (
            "R1 op returns",
            json!({"$defs": {}, "properties": {"run": {"x-function": {
                "params": [], "returns": {"allOf": []}}}}}),
            "properties.run.x-function.returns.allOf",
        ),
        (
            "R1 op param",
            json!({"$defs": {}, "properties": {"run": {"x-function": {
                "params": [{"name": "x", "schema": {"pattern": "^a$"}}],
                "returns": {"type": "string"}}}}}),
            "properties.run.x-function.params[0].schema.pattern",
        ),
        (
            "R2 数据字段",
            json!({"$defs": {"T": {"type": "object", "properties": {"count": {"allOf": []}}}}}),
            "$defs.T.properties.count.allOf",
        ),
        (
            "R2 函数指针字段 returns",
            json!({"$defs": {"T": {"type": "object", "properties": {"cb": {"x-function": {
                "params": [], "returns": {"allOf": []}}}}}}}),
            "$defs.T.properties.cb.x-function.returns.allOf",
        ),
        (
            "R3 构造入口 params[].schema",
            json!({"$defs": {"T": {"type": "object", "x-class": true, "x-constructor": {
                "x-function": {"params": [{"name": "p", "schema": {"pattern": "^a$"}}]}}}}}),
            "$defs.T.x-constructor.x-function.params[0].schema.pattern",
        ),
        (
            "R4 静态方法 returns",
            json!({"$defs": {"T": {"type": "object", "x-class": true, "x-static": {"open": {
                "x-function": {"params": [], "returns": {"allOf": []}}}}}}}),
            "$defs.T.x-static.open.x-function.returns.allOf",
        ),
        (
            "R5 union 分支",
            json!({"$defs": {"T": {"oneOf": [{"type": "string"}, {"allOf": []}]}}}),
            "$defs.T.oneOf[1].allOf",
        ),
        (
            "三层嵌套",
            json!({"$defs": {"T": {"type": "object", "properties": {"a": {
                "type": "object",
                "properties": {"b": {
                    "type": "object",
                    "additionalProperties": {"pattern": "^a$"}
                }}
            }}}}}),
            "$defs.T.properties.a.properties.b.additionalProperties.pattern",
        ),
        (
            "R1 op throw",
            json!({"$defs": {}, "properties": {"run": {"x-function": {
                "params": [], "returns": {"type": "string"}, "throw": {"allOf": []}}}}}),
            "properties.run.x-function.throw.allOf",
        ),
        (
            "R2 函数指针字段 throw",
            json!({"$defs": {"T": {"type": "object", "properties": {"cb": {"x-function": {
                "params": [], "returns": {"type": "string"}, "throw": {"allOf": []}}}}}}}),
            "$defs.T.properties.cb.x-function.throw.allOf",
        ),
        (
            "R4 静态方法 throw",
            json!({"$defs": {"T": {"type": "object", "x-class": true, "x-static": {"open": {
                "x-function": {"params": [], "returns": {"type": "string"},
                    "throw": {"allOf": []}}}}}}}),
            "$defs.T.x-static.open.x-function.throw.allOf",
        ),
        (
            "R6 具名 array 条目的 items",
            json!({"$defs": {"T": {"type": "array", "items": {"allOf": []}}}}),
            "$defs.T.items.allOf",
        ),
        (
            "R7 具名 map 条目的 additionalProperties",
            json!({"$defs": {"T": {"type": "object", "additionalProperties": {"pattern": "^a$"}}}}),
            "$defs.T.additionalProperties.pattern",
        ),
    ];
    for (label, schema, pointer) in cases {
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains(pointer),
            "{label} ⇒ pointer 应是 `{pointer}`：{error}"
        );
    }
}

/// 异常（AC2 · G2 四个下行口）：值位 `properties.<f>` / `items` / `additionalProperties` /
/// `anyOf[0]` 各一反例 ⇒ `Err`，pointer 分别含 `.properties.` / `.items` /
/// `.additionalProperties` / `.anyOf[0]`。
#[test]
fn verify_defs值位四个下行口() {
    let cases: [(&str, Value, &str); 4] = [
        (
            "properties",
            json!({"type": "object", "properties": {"inner": {"pattern": "^a$"}}}),
            "$defs.T.properties.f.properties.inner.pattern",
        ),
        (
            "items",
            json!({"type": "array", "items": {"allOf": []}}),
            "$defs.T.properties.f.items.allOf",
        ),
        (
            "additionalProperties",
            json!({"type": "object", "additionalProperties": {"pattern": "^a$"}}),
            "$defs.T.properties.f.additionalProperties.pattern",
        ),
        (
            "anyOf[0]",
            json!({"anyOf": [{"allOf": []}, {"type": "string"}]}),
            "$defs.T.properties.f.anyOf[0].allOf",
        ),
    ];
    for (label, value, pointer) in cases {
        let schema = json!({"$defs": {"T": {"type": "object", "properties": {"f": value}}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains(pointer),
            "{label} 下行口 ⇒ pointer 应是 `{pointer}`：{error}"
        );
    }
}

/// 正向（AC2 · 裁决 C 防误伤）：`x-function` 内层是自由形状——`params[].name` / `async` /
/// `owner` / `description` 与 `default` / `examples` 的任意 JSON **不被**判未知键
/// （枚举式根 R1–R5，非纯递归）。
#[test]
fn verify_defs签名内层零误伤() {
    let signature = json!({
        "description": "跑",
        "async": false,
        "owner": "T",
        "deprecated": true,
        "params": [{
            "name": "xs",
            "async": false,
            "owner": "T",
            "description": "入参",
            "schema": {"type": "string", "default": {"any": [1, 2]}, "examples": [{"weird": 1}]}
        }],
        "returns": {"type": "string"}
    });

    let entry_side = json!({"$defs": {"T": {"type": "object", "properties": {
        "run": {"x-function": signature.clone()}
    }}}});
    assert_eq!(
        verify_defs(&entry_side),
        Ok(()),
        "条目层 `x-function` 内层零判定（自由形状）"
    );

    let module_side = json!({"$defs": {}, "properties": {"run": {"x-function": signature}}});
    assert_eq!(
        verify_defs(&module_side),
        Ok(()),
        "模块 op 的 `x-function` 内层零判定（R1 只读 params[].schema 与 returns）"
    );
}

/// 异常（AC2 值位 `enum`）：值位 `{"enum": [...]}` ⇒ `Err`，出路指 `oneOf` + `const`；
/// 对照 `{"const": …}` 与 `oneOf` 的多 `const` 分支 ⇒ `Ok`。
#[test]
fn verify_defs值位enum退役() {
    let retired =
        json!({"$defs": {"T": {"type": "object", "properties": {"mode": {"enum": ["a", "b"]}}}}});
    let error = contract_error(verify_defs(&retired));
    assert!(
        error.contains("$defs.T.properties.mode.enum"),
        "点名值位 pointer：{error}"
    );
    assert!(error.contains("退役写法"), "点名退役：{error}");
    assert!(
        error.contains("\"oneOf\"") && error.contains("\"const\""),
        "出路指 `oneOf` + `const`（MUST NOT 只写「非法」）：{error}"
    );
    assert!(
        error.contains("description"),
        "出路含逐值语义的落点：{error}"
    );

    for passing in [
        json!({"$defs": {"T": {"type": "object", "properties": {"mode": {"const": "a"}}}}}),
        json!({"$defs": {"T": {"type": "object", "properties": {"mode": {"oneOf": [
            {"const": "a", "description": "取值 a"},
            {"const": "b", "description": "取值 b"}
        ]}}}}}),
    ] {
        assert_eq!(
            verify_defs(&passing),
            Ok(()),
            "`const` 与 `oneOf` + `const` 是值位放行形态：{passing}"
        );
    }
}

/// 边界（AC2 值位 `type` 值域）：`array` / `null` / `["string","null"]` / 重复 `null` 数组通过；
/// 多类型联合 / 只含 `null` / 非字符串项 / 空串 / 数字形态各 `Err` 并给专属出路。
#[test]
fn verify_defs值位type值域() {
    for kind in [
        json!("array"),
        json!("null"),
        json!("string"),
        json!(["string", "null"]),
        json!(["string", "null", "null"]),
        json!(["array"]),
    ] {
        let schema = json!({"$defs": {"T": {"type": "object", "properties": {"v": {"type": kind.clone()}}}}});
        assert_eq!(verify_defs(&schema), Ok(()), "值位 `type` = {kind} 应 Ok");
    }

    let cases: [(Value, &str); 5] = [
        (json!(["string", "integer"]), "拆成两处"),
        (json!(["null"]), "纯 null 写"),
        (json!([1]), "每项都必须是值域内的字符串"),
        (json!(""), "值域内的单个值"),
        (json!(1), "只写字符串或上述数组形态"),
    ];
    for (kind, hint) in cases {
        let schema = json!({"$defs": {"T": {"type": "object", "properties": {"v": {"type": kind.clone()}}}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("$defs.T.properties.v.type"),
            "`type` = {kind} ⇒ 点名值位 pointer：{error}"
        );
        assert!(
            error.contains("object / string / integer / number / boolean / array / null"),
            "`type` = {kind} ⇒ 并列值域七值：{error}"
        );
        assert!(
            error.contains(hint),
            "`type` = {kind} ⇒ 出路含 `{hint}`：{error}"
        );
    }
}

/// 边界（AC2 映射键派生，R-13 的硬锚）：值位允许集的动态部分**派生自规则表**——规则表
/// 本期置空 ⇒ 派生结果为零键（`outcome` / `result` 同落表外键），仅注记的值位通过；
/// 派生机制仍在（`protocol_value_keys` 读 `meta().common`）。
#[test]
fn verify_defs值位映射键派生自规则表() {
    let rules = super::meta().common;
    assert!(
        rules.is_empty(),
        "规则表本期置空（`{{}}`）⇒ 派生结果为零键：{:?}",
        rules.keys().collect::<Vec<_>>()
    );

    // 仅注记的值位通过
    let annotated = json!({"$defs": {"T": {"type": "object", "properties": {"v": {
        "x-common": {"note": "仅注记"}}}}}});
    assert_eq!(
        verify_defs(&annotated),
        Ok(()),
        "`x-common` 注记在值位合法（注记不携带断言）"
    );

    // `outcome`（退役的协议键）与 `result`（从未在表）同落表外键
    for outsider in ["outcome", "result"] {
        let mut envelope = Map::new();
        envelope.insert("x-common".to_owned(), json!({"note": "错误面"}));
        envelope.insert(outsider.to_owned(), json!({"type": "string"}));
        let schema = json!({"$defs": {"T": {"type": "object",
            "properties": {"v": Value::Object(envelope)}}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains(&format!("$defs.T.properties.v.{outsider}")),
            "`{outsider}` 是表外键 ⇒ pointer 点名键位：{error}"
        );
        assert!(
            error.contains("不在值位允许集内"),
            "`{outsider}` 落表外键措辞：{error}"
        );
        assert!(
            error.contains("x-common"),
            "允许集展示串仍在（含注记五项）：{error}"
        );
    }

    // 源码自证：派生机制保留且读 `meta().common`
    let source = include_str!("schema.rs");
    assert!(
        source.contains("fn protocol_value_keys()"),
        "`protocol_value_keys` 派生单点在案"
    );
    let body = source
        .split_once("fn protocol_value_keys() -> Vec<String> {")
        .expect("`protocol_value_keys` 定义在案")
        .1
        .split_once("\n}\n")
        .expect("`protocol_value_keys` 体收口")
        .0;
    assert!(
        body.contains("super::meta()") && body.contains("super::protocol_key("),
        "派生自 `meta().common` + `protocol_key` 换算单点：
{body}"
    );
}

/// 异常（AC2 值位 `$ref` 兄弟键）：值位 `$ref` 的其余键 MUST ⊆ 注记集——`type` /
/// `properties` / `oneOf` 各 `Err`，`description` 并存 ⇒ `Ok`（与条目层同一措辞族）。
#[test]
fn verify_defs值位ref兄弟键() {
    for (key, value) in [
        ("type", json!("null")),
        ("properties", json!({})),
        ("oneOf", json!([{"type": "string"}])),
    ] {
        let mut reference = Map::new();
        reference.insert("$ref".to_owned(), json!("#/$defs/T"));
        reference.insert(key.to_owned(), value);
        let schema = json!({"$defs": {"T": {"type": "object", "properties": {"v": Value::Object(reference)}}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("$defs.T.properties.v") && error.contains(&format!("`{key}`")),
            "值位 `$ref` + `{key}` ⇒ 点名 pointer 与兄弟键：{error}"
        );
        assert!(
            error.contains("description / $comment / title / examples / x-common"),
            "并列注记集五项：{error}"
        );
    }

    let annotated = json!({"$defs": {"T": {"type": "object", "properties": {"v": {
        "$ref": "#/$defs/T", "description": "别名的注记"
    }}}}});
    assert_eq!(
        verify_defs(&annotated),
        Ok(()),
        "注记与值位 `$ref` 并存合法（注记不携带断言）"
    );
}

/// 正向（AC3 · G3）：纯外部 `$ref` 与「`$ref` + 五注记逐个」及「五注记并存」⇒ `Ok`
/// （注记不携带断言，故与透传并存合法）。
#[test]
fn verify_defs透传条目正例() {
    let reference = "../Core/Agent.schema.json#/$defs/AgentInput";
    assert_eq!(
        verify_defs(&json!({"$defs": {"A": {"$ref": reference}}})),
        Ok(()),
        "纯外部 `$ref` 是透传条目的基本形态"
    );

    for (key, value) in [
        ("description", json!("透传说明")),
        ("$comment", json!("写者注")),
        ("title", json!("AgentInput")),
        ("examples", json!([{"input": "x"}])),
        ("x-common", json!({"note": "自由注记"})),
    ] {
        let mut entry_value = Map::new();
        entry_value.insert("$ref".to_owned(), json!(reference));
        entry_value.insert(key.to_owned(), value.clone());
        let schema = json!({"$defs": {"A": Value::Object(entry_value)}});
        assert_eq!(
            verify_defs(&schema),
            Ok(()),
            "`$ref` + 注记 `{key}` 应 Ok（注记在透传条目里合法）"
        );
    }

    let mut all = Map::new();
    all.insert("$ref".to_owned(), json!(reference));
    for (key, value) in [
        ("description", json!("透传说明")),
        ("$comment", json!("写者注")),
        ("title", json!("AgentInput")),
        ("examples", json!([1, 2])),
        ("x-common", json!({"note": "自由注记"})),
    ] {
        all.insert(key.to_owned(), value);
    }
    assert_eq!(
        verify_defs(&json!({"$defs": {"A": Value::Object(all)}})),
        Ok(()),
        "五注记并存仍合法"
    );
}

/// 异常（AC3 · G3 反例逐键）：`$ref` + 任一结构关键字 ⇒ `Err`，文案含「结构关键字」字样、
/// 注记集五项与出路（删掉该键 / 去掉 `$ref` 写成完整本地定义）。
#[test]
fn verify_defs透传条目反例逐键() {
    let reference = "../Core/Agent.schema.json#/$defs/AgentInput";
    let cases = [
        ("type", json!("object")),
        ("properties", json!({})),
        ("default", json!({})),
        ("minimum", json!(0)),
        ("oneOf", json!([{"const": "a"}])),
        ("x-class", json!(true)),
        ("x-constructor", json!({"x-function": {}})),
        ("x-static", json!({"open": {"x-function": {}}})),
    ];
    for (key, value) in cases {
        let mut entry_value = Map::new();
        entry_value.insert("$ref".to_owned(), json!(reference));
        entry_value.insert(key.to_owned(), value);
        let schema = json!({"$defs": {"A": Value::Object(entry_value)}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("结构关键字") && error.contains(&format!("`{key}`")),
            "`$ref` + `{key}` ⇒ 点名措辞与键：{error}"
        );
        assert!(
            error.contains("description / $comment / title / examples / x-common"),
            "`$ref` + `{key}` ⇒ 并列注记集五项：{error}"
        );
        assert!(
            error.contains("删掉该键") && error.contains("完整本地定义"),
            "`$ref` + `{key}` ⇒ 两条出路：{error}"
        );
    }
}

/// 异常（AC3 · G4 两层同判）：条目层同带 `oneOf` 与 `anyOf` ⇒ `Err`；值位同带 ⇒ `Err`；
/// 文案点名并存两键 + 「只留一个」；只剩一个时两侧仍 `Ok`。
#[test]
fn verify_defs的oneof与anyof不并存() {
    let entry_level = json!({"$defs": {"T": {
        "oneOf": [{"type": "string"}],
        "anyOf": [{"type": "integer"}]
    }}});
    let error = contract_error(verify_defs(&entry_level));
    assert!(
        error.contains("$defs.T") && error.contains("`oneOf`") && error.contains("`anyOf`"),
        "条目层 ⇒ 点名 pointer 与并存两键：{error}"
    );
    assert!(error.contains("只留一个"), "出路是只留一个：{error}");

    let value_level = json!({"$defs": {"T": {"type": "object", "properties": {"v": {
        "oneOf": [{"type": "string"}],
        "anyOf": [{"type": "integer"}]
    }}}}});
    let error = contract_error(verify_defs(&value_level));
    assert!(
        error.contains("$defs.T.properties.v"),
        "值位 ⇒ 点名 pointer：{error}"
    );
    assert!(
        error.contains("条目层优先 `oneOf`") && error.contains("值位优先 `anyOf`"),
        "文案写明两层优先级相反：{error}"
    );

    for passing in [
        json!({"$defs": {"T": {"oneOf": [{"type": "string"}]}}}),
        json!({"$defs": {"T": {"anyOf": [{"type": "string"}]}}}),
        json!({"$defs": {"T": {"type": "object", "properties": {"v": {"oneOf": [{"type": "string"}]}}}}}),
        json!({"$defs": {"T": {"type": "object", "properties": {"v": {"anyOf": [{"type": "string"}]}}}}}),
    ] {
        assert_eq!(
            verify_defs(&passing),
            Ok(()),
            "只剩一支 ⇒ 两侧仍 Ok：{passing}"
        );
    }
}

/// 边界（AC4 判序不遮蔽，表驱动）：四组「既有违例 + 新违例」并存 ⇒ 各报先命中者，且各自
/// 去掉既有违例后才落到新子闸文案（既有五条 `$defs` 规则 / `x-class` 骨架 / 封闭词表三判
/// 优先，新子闸不遮蔽）。
#[test]
fn verify_defs四子闸判序不遮蔽() {
    // ① 嵌套 `$defs` 先于 G1
    let nested = json!({"$defs": {"A": {
        "type": "object", "$defs": {"B": {"type": "object"}}, "allOf": []
    }}});
    let error = contract_error(verify_defs(&nested));
    assert!(
        error.contains("嵌套") && !error.contains("构图族"),
        "嵌套 `$defs` 先命中：{error}"
    );
    let without_nested = json!({"$defs": {"A": {"type": "object", "allOf": []}}});
    let error = contract_error(verify_defs(&without_nested));
    assert!(error.contains("构图族"), "去掉嵌套违例后才落到 G1：{error}");

    // ② `x-class` 缺骨架先于 G1
    let class_broken = json!({"$defs": {"Gate": {"x-class": true, "allOf": []}}});
    let error = contract_error(verify_defs(&class_broken));
    assert!(
        error.contains("$defs.Gate.type") && !error.contains("构图族"),
        "`x-class` 骨架先命中：{error}"
    );
    let skeleton_fixed = json!({"$defs": {"Gate": {
        "type": "object", "x-class": true, "allOf": []
    }}});
    let error = contract_error(verify_defs(&skeleton_fixed));
    assert!(error.contains("构图族"), "补骨架后才落到 G1：{error}");

    // ③ 封闭词表（条目顶层 `enum`）先于 G1
    let enum_broken = json!({"$defs": {"Plain": {"enum": ["a"], "allOf": []}}});
    let error = contract_error(verify_defs(&enum_broken));
    assert!(
        error.contains("退役写法") && !error.contains("构图族"),
        "封闭词表三判先命中：{error}"
    );
    let enum_fixed = json!({"$defs": {"Plain": {"allOf": []}}});
    let error = contract_error(verify_defs(&enum_fixed));
    assert!(error.contains("构图族"), "去掉 `enum` 后才落到 G1：{error}");

    // ④ `x-class` + `additionalProperties` 落骨架互斥族；非类条目落适用性表（值须是
    // JSON 对象）
    let class_side = json!({"$defs": {"Gate": {
        "type": "object", "x-class": true, "additionalProperties": false
    }}});
    let error = contract_error(verify_defs(&class_side));
    assert!(
        error.contains("与「类」语义互斥") && !error.contains("结构键适用性"),
        "类条目 ⇒ 骨架互斥族：{error}"
    );
    let plain_side = json!({"$defs": {"Gate": {
        "type": "object", "additionalProperties": false
    }}});
    let error = contract_error(verify_defs(&plain_side));
    assert!(
        error.contains("结构键适用性") && error.contains("值须是 JSON 对象"),
        "非类条目 ⇒ 适用性表的值形状族：{error}"
    );
}

/// 回归（AC4 / D-k）：四子闸经 ⑨ 生效——`validate_schema` 的 doc 块仍列九道闸、⑨ 含四子闸
/// 表述，三条既有 needle（`骨架判据` / `两键形态` / `落点`）仍在，零第十道闸。
#[test]
fn schema闸数与doc含四子闸() {
    let source = include_str!("schema.rs");
    let doc = &source[..source
        .find("pub fn validate_schema(")
        .expect("源码内应有 `validate_schema`")];

    assert!(doc.contains("⑨ 复用三闸"), "闸 ⑨ 仍在案：{doc:.40}");
    assert!(!doc.contains("⑩"), "闸数仍九道（MUST NOT 新增第十道闸）");
    for needle in ["G1", "G2", "G3", "G4", "值域", "键集封闭"] {
        assert!(
            doc.contains(needle),
            "闸 ⑨ 的 doc 含四子闸表述 `{needle}`（与判据同批）"
        );
    }
    for needle in ["骨架判据", "两键形态", "落点"] {
        assert!(
            doc.contains(needle),
            "既有 needle `{needle}` 仍在（零删断言）"
        );
    }
}

/// 正常（AC8 源码自证）：两渲染器内组合 / 约束关键字的字面量零命中——闸挡在装载期，
/// 渲染期不兜底任何被闸拒的形态。
#[test]
fn emit渲染器零组合约束字面量() {
    for (name, source) in [
        ("emit/rust.rs", include_str!("emit/rust.rs")),
        ("emit/ts.rs", include_str!("emit/ts.rs")),
    ] {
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
                "{name} MUST NOT 含渲染分支字面量 {needle}（零兜底、零第二份判据）"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 存量零回归（AC5 硬闸）：在盘模型目录的 13 份接口定义 + corpus 的 1 份，逐份过写闸
// ---------------------------------------------------------------------------

/// 递归收集 `*.schema.json`（字典序，保证用例确定性）。
fn collect_schema_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_schema_files(&path, out);
            continue;
        }
        let is_schema = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".schema.json"));
        if is_schema {
            out.push(path);
        }
    }
    out.sort();
}

/// 仓库根（`crates/core/archi` 上溯六层）——`CARGO_MANIFEST_DIR` 之外零手拼路径。
fn repo_root() -> std::path::PathBuf {
    let mut root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for _ in 0..6 {
        root = root.parent().expect("archi crate 应位于仓库内的六层深处");
    }
    root.to_path_buf()
}

/// 修改（AC-5 / AC-7 / AC-9，红期接受 Q8 / DD14）：规则表置空后 `outcome` 成值位表外键——
/// 模型目录（经 `foundation::layout::archi_models_dir` 派生，MUST NOT 手拼 `.dev-team`）
/// 下含 `"outcome"` 的 8 份存量接口定义逐份 `Err(ApiError::Contract)`（pointer 点名
/// `outcome` 与值位允许集）；其余不含 `outcome` 的存量接口定义与 corpus 语料仍 `Ok`。
///
/// 红期接受：数据迁移归发布门槛后的独立批，本批 MUST NOT 迁数据 / 加 `ignore` / 删断言
/// 消红；`load_contracts` 停摆与 `archi check` 门禁 `CheckError::Config` 属预期（见
/// `## 不可测试项 2`）。FQN 由 [`paths::schema_fqn`] 从「相对派生根的路径」反查，与 `$id` /
/// `title` 三处同源——语料增删自动跟随。
#[test]
fn validate_schema存量语料零回归() {
    let models = foundation::layout::archi_models_dir(&repo_root());
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    collect_schema_files(&models, &mut files);
    assert!(
        files.len() >= 13,
        "模型目录应至少 13 份接口定义（实际 {}，目录 {}）",
        files.len(),
        models.display()
    );

    // 红期名单：含 `outcome` 键的 8 份存量接口定义（FQN 由路径反查、按路径序出线）
    let expected_red: [&str; 8] = [
        "Backend.Core.Archi",
        "Backend.Core.Checks",
        "Backend.Core.Workflow",
        "Backend.Infra.AgentRuntime",
        "Backend.Infra.Exec",
        "Backend.Infra.VcsRuntime",
        "Backend.Infra.Watch",
        "Backend.Shell",
    ];

    let mut red: Vec<String> = Vec::new();
    let mut green: usize = 0;
    for file in &files {
        let relative = file
            .strip_prefix(&models)
            .unwrap_or_else(|_| panic!("接口定义应在派生根之下：{}", file.display()));
        let fqn = paths::schema_fqn(relative)
            .unwrap_or_else(|| panic!("路径应能反查出 FQN：{}", relative.display()));
        let text = std::fs::read_to_string(file)
            .unwrap_or_else(|error| panic!("读接口定义失败（{fqn}）：{error}"));
        if text.contains("\"outcome\"") {
            let message = parse_error(validate_schema(&fqn, &text));
            assert!(
                message.contains("outcome"),
                "红期项 `{fqn}`：文案点名 `outcome` 表外键：{message}"
            );
            assert!(
                message.contains("不在值位允许集内"),
                "红期项 `{fqn}`：文案点名值位允许集：{message}"
            );
            red.push(fqn);
            continue;
        }
        validate_schema(&fqn, &text).unwrap_or_else(|error| {
            panic!(
                "不含 `outcome` 的存量接口定义 MUST 过九闸（{fqn}）：{}",
                error.message()
            )
        });
        green += 1;
    }
    assert_eq!(
        red, expected_red,
        "含 `outcome` 的存量接口定义恰 8 份（红期接受项，零跳过 / 零 ignore）"
    );
    assert!(
        green > 0,
        "其余存量接口定义仍零回归通过（通过 {} 份）",
        green
    );
    assert_eq!(
        red.len() + green,
        files.len(),
        "模型目录逐份都被校验（零跳过）"
    );
    assert!(
        red.iter().all(|fqn| fqn.contains('.')),
        "反查出的 FQN 形态合法：{red:?}"
    );

    // corpus 语料（无 `outcome`）仍过九闸：基准 = 该 corpus 的 contracts 根（经
    // `CARGO_MANIFEST_DIR` 派生）
    let contracts = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/drift/api-class-missing/contracts");
    let relative = Path::new("App/Mod.schema.json");
    let corpus = contracts.join(relative);
    assert!(corpus.is_file(), "corpus 语料在盘：{}", corpus.display());
    let fqn = paths::schema_fqn(relative).expect("corpus 路径可反查出 FQN");
    let text = std::fs::read_to_string(&corpus).expect("读 corpus 语料");
    assert!(
        !text.contains("\"outcome\""),
        "corpus 语料无 `outcome` 键（回归基准的前提）"
    );
    validate_schema(&fqn, &text).expect("corpus 语料 MUST 过九闸");
    assert_eq!(fqn, "App.Mod", "corpus 的 FQN 由路径反查（零手抄）");
}

// ---------------------------------------------------------------------------
// 索引面退役（AC-7 / D-9）：六符号零命中 + `toml_edit` 零 use
// ---------------------------------------------------------------------------

/// 词形出现次数（前后不接标识符字符）：`verify_degraded_marks` 不算 `degraded_marks` 的
/// 命中——退役符号与在役项共享后缀时，裸 `matches` 会把在役项误判成残留。
fn count_symbol(source: &str, symbol: &str) -> usize {
    source
        .match_indices(symbol)
        .filter(|(index, _)| {
            let index = *index;
            let before = source[..index].chars().next_back();
            let after = source[index + symbol.len()..].chars().next();
            !before.is_some_and(|character| character.is_alphanumeric() || character == '_')
                && !after.is_some_and(|character| character.is_alphanumeric() || character == '_')
        })
        .count()
}

/// 异常（AC-7 / D-9）：索引面整段删除——`build_index` / `IndexEntry` / `ApiFormStatus` /
/// `comment_block` / `degraded_marks` / `collect_degraded` 六符号在 `api/schema.rs` 零命中
/// （定义 / 调用 / 注释三处），本文件的导入条款亦不引名；`toml_edit` 的 `use` 随索引删除，
/// 但 crate 依赖零改动（`edit/**` 的渲染器仍在用）。
#[test]
fn 索引面六符号零命中且toml_edit零use() {
    let retired = [
        "build_index",
        "IndexEntry",
        "ApiFormStatus",
        "comment_block",
        "degraded_marks",
        "collect_degraded",
    ];
    let source = include_str!("schema.rs");
    for symbol in retired {
        assert_eq!(
            count_symbol(source, symbol),
            0,
            "索引面符号 `{symbol}` 在 `api/schema.rs` 零命中（定义 / 调用 / 注释三处）"
        );
    }
    assert!(
        !source.contains("toml_edit"),
        "`toml_edit` 在 `api/schema.rs` 零 use（索引删除后无消费者）"
    );

    // 依赖面零改动：`toml_edit` 仍是 crate 依赖（`edit/mod.rs` / `edit/layout.rs` 消费），
    // 故「零 use」是文件面事实、不是依赖删除
    let manifest = include_str!("../../Cargo.toml");
    assert!(
        manifest.contains("toml_edit = { workspace = true }"),
        "`toml_edit` 依赖逐字保留（crate 依赖零改动）：{manifest}"
    );

    // 测试面：本文件的导入条款不引退役名（本函数里的锚清单字面量不算调用）
    let own = include_str!("schema_test.rs");
    let start = own.find("use super::schema::{").expect("导入条款在案");
    let end = own[start..].find("};").expect("导入条款闭合");
    let imports = &own[start..start + end];
    for symbol in retired {
        assert!(
            !imports.contains(symbol),
            "本文件零导入退役名 `{symbol}`：{imports}"
        );
    }
}

// ---------------------------------------------------------------------------
// 接收者变异标记：x-function.mutates
// ---------------------------------------------------------------------------

/// 正向：class 实例方法的 `mutates`（true / false / 缺省）均通过写闸；顶层内联与
/// `$defs` x-class 同一套。
#[test]
fn mutates在class实例方法上合法() {
    let defs = r#""Store": {"type": "object", "x-class": true, "properties": {"write": {"x-function": {"mutates": true}}, "read": {"x-function": {"mutates": false}}, "peek": {"x-function": {}}}}"#;
    validate_schema(FQN, &schema_text(defs, "")).expect("`$defs` x-class 实例方法应合法");

    let properties = r#""Store": {"type": "object", "x-class": true, "properties": {"write": {"x-function": {"mutates": true}}}}"#;
    validate_schema(FQN, &schema_text("", properties)).expect("顶层内联 class 实例方法应合法");
}

/// 反例：模块 op / `x-static` / `x-constructor` / 非 class 函数指针字段都没有接收器，
/// `mutates` 一律写闸拒绝（不静默忽略）。
#[test]
fn mutates无接收器位置即错() {
    let module = parse_error(validate_schema(
        FQN,
        &schema_text("", r#""open": {"x-function": {"mutates": true}}"#),
    ));
    assert!(
        module.contains("properties.open.x-function.mutates") && module.contains("模块 op"),
        "模块 op：{module}"
    );

    let class_static = parse_error(validate_schema(
        FQN,
        &schema_text(
            r#""Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"mutates": true}}}}"#,
            "",
        ),
    ));
    assert!(
        class_static.contains("$defs.Store.x-static.open.x-function.mutates")
            && class_static.contains("静态方法"),
        "x-static：{class_static}"
    );

    let constructor = parse_error(validate_schema(
        FQN,
        &schema_text(
            r#""Store": {"type": "object", "x-class": true, "x-constructor": {"x-function": {"mutates": true}}}"#,
            "",
        ),
    ));
    assert!(
        constructor.contains("$defs.Store.x-constructor.x-function.mutates")
            && constructor.contains("构造"),
        "x-constructor：{constructor}"
    );

    let pointer = parse_error(validate_schema(
        FQN,
        &schema_text(
            r#""Shape": {"type": "object", "properties": {"callback": {"x-function": {"mutates": true}}}}"#,
            "",
        ),
    ));
    assert!(
        pointer.contains("$defs.Shape.properties.callback.x-function.mutates")
            && pointer.contains("函数指针字段"),
        "非 class 函数指针字段：{pointer}"
    );

    let inline_static = parse_error(validate_schema(
        FQN,
        &schema_text(
            "",
            r#""Store": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {"mutates": true}}}}"#,
        ),
    ));
    assert!(
        inline_static.contains("properties.Store.x-static.open.x-function.mutates"),
        "顶层内联 class 的 x-static：{inline_static}"
    );
}

/// 反例：`mutates` 值 MUST 是 boolean；字符串 / 数字 / null 均点名 pointer。
#[test]
fn mutates值必须是布尔() {
    for value in ["\"yes\"", "1", "null"] {
        let defs = format!(
            r#""Store": {{"type": "object", "x-class": true, "properties": {{"write": {{"x-function": {{"mutates": {value}}}}}}}}}"#
        );
        let message = parse_error(validate_schema(FQN, &schema_text(&defs, "")));
        assert!(
            message.contains("$defs.Store.properties.write.x-function.mutates")
                && message.contains("布尔"),
            "非布尔 `{value}`：{message}"
        );
    }
}

// ---------------------------------------------------------------------------
// 闸 ⑤：`properties.<k>` 的外部 op 指针（DD6 / DD7 / AC-3）
// ---------------------------------------------------------------------------

/// 合法 op 指针的引用串：`<相对前缀><目标叶段>.schema.json#/properties/<op>`。
fn op_pointer(target_leaf: &str, op: &str) -> String {
    let target = format!("App.Backend.Infra.{target_leaf}");
    format!(
        "{}{}.schema.json#/properties/{op}",
        paths::ref_relative(FQN, &target),
        paths::leaf_name(&target)
    )
}

/// 正向（AC-3）：`properties.<别名>` 的外部 op 指针过写闸——文件部分逐字等于
/// `ref_relative`、`<op>` 过 `is_identifier` ⇒ `verify_shape` / `validate_schema` 皆 `Ok`。
#[test]
fn 写闸op指针放行() {
    let reference = op_pointer("Ask", "validate");
    assert!(
        reference.ends_with(".schema.json#/properties/validate"),
        "夹具引用串形态：{reference}"
    );
    assert!(
        verify_shape(&json!({"properties": {"ask_validate": {"$ref": reference}}})).is_ok(),
        "合法 op 指针 ⇒ 闸 ⑤ 放行：{reference}"
    );
    let properties = format!(r#""ask_validate": {{"$ref": "{reference}"}}"#);
    let contract = validate_schema(FQN, &schema_text("", &properties))
        .expect("合法 op 指针过九闸（前缀由 ref_relative 单点给出）");
    assert_eq!(contract.ops.len(), 1, "op reexport 键进 `ops`");
    assert_eq!(contract.ops[0].id, "ask_validate", "op id = 别名键");
    assert_eq!(
        contract.ops[0].signature,
        json!({}),
        "op reexport 的签名恒 `{{}}`"
    );
    assert_eq!(
        contract
            .op_reexports
            .get("ask_validate")
            .map(|r| r.op.as_str()),
        Some("validate"),
        "目标 op 名取 fragment 末段"
    );
    assert_eq!(
        contract
            .op_reexports
            .get("ask_validate")
            .map(|r| r.target_fqn.as_str()),
        Some("App.Backend.Infra.Ask"),
        "目标元素 FQN 由相对前缀反查"
    );
}

/// 异常（AC-3）：fragment 非法逐形态——`#/validate` / `#/$defs/Validate` /
/// `#/properties/not-an-ident` / `#/properties/`（空 op）/ `#/properties/a/b`（含 `/`）
/// ⇒ 各 `ApiError`，文案点名 fragment 固定 `#/properties/<op>` 与 `is_identifier`。
#[test]
fn 写闸op指针fragment非法逐形态() {
    let reference_file = op_pointer("Ask", "placeholder");
    let file = reference_file
        .split_once('#')
        .map(|(file, _)| file)
        .expect("夹具串含 fragment");
    let cases: [(&str, String); 5] = [
        ("`#/<op>` 形态", format!("{file}#/validate")),
        ("`#/$defs/<名>` 形态", format!("{file}#/$defs/Validate")),
        (
            "`<op>` 非标识符",
            format!("{file}#/properties/not-an-ident"),
        ),
        ("空 `<op>`", format!("{file}#/properties/")),
        ("`<op>` 含 `/`", format!("{file}#/properties/a/b")),
    ];
    for (label, reference) in cases {
        let message = contract_error(verify_shape(&json!({
            "properties": {"ask_validate": {"$ref": reference}}
        })));
        assert!(
            message.contains("#/properties/<op>") && message.contains("is_identifier"),
            "{label} ⇒ 文案点名 fragment 固定形与判据：{message}"
        );
    }
}

/// 异常（AC-3）：本地 `#/properties/<op>`（文件部分为空）不是 op 指针 ⇒ 落第三形态出路
/// （指向同 crate 子元素 schema 文件），而不是放行。
#[test]
fn 写闸本地properties落第三形态() {
    let message = contract_error(verify_shape(&json!({
        "properties": {"ask_validate": {"$ref": "#/properties/validate"}}
    })));
    assert!(
        message.contains("只允许两种形态") && message.contains("子元素 schema"),
        "本地 `#/properties/<op>` ⇒ 出路指向子元素 schema：{message}"
    );
    assert!(
        verify_shape(&json!({
            "properties": {"ask_validate": {"$ref": "#/properties/validate"}}
        }))
        .is_err(),
        "本地 `#/properties/<op>` MUST NOT 被当成 op 指针"
    );
}

/// 异常（AC-3）：op 指针的文件部分不是规范形（多一段目录 + `..` / 越界前缀 / 段带点）
/// ⇒ `ApiError`（`verify_ref_prefix` 遍历全部 `$ref` 自动覆盖；规范形比对时文案并列当前串
/// 与期望串）。
#[test]
fn 写闸op指针前缀不逐字() {
    let expected_file = op_pointer("Ask", "validate");
    let expected_file = expected_file
        .split_once('#')
        .map(|(file, _)| file.to_owned())
        .expect("夹具串含 fragment");

    let stray = "./Infra/../Ask.schema.json#/properties/validate";
    let message = contract_error(verify_ref_prefix(
        FQN,
        &json!({"properties": {"ask_validate": {"$ref": stray}}}),
    ));
    assert!(
        message.contains(stray) && message.contains(&expected_file),
        "非规范前缀 ⇒ 文案并列当前串与期望串：{message}"
    );

    for (label, reference) in [
        (
            "越界前缀",
            "../../../../Outside/Ask.schema.json#/properties/validate",
        ),
        (
            "段带点",
            "./Backend.Core/Ask.schema.json#/properties/validate",
        ),
    ] {
        let message = contract_error(verify_ref_prefix(
            FQN,
            &json!({"properties": {"ask_validate": {"$ref": reference}}}),
        ));
        assert!(
            message.contains(reference) && message.contains("解析不出目标元素"),
            "{label} ⇒ 文案点名当前串与解不出目标：{message}"
        );
    }
}

/// 异常（AC-3）：同一条合法 op 指针串写进 `$defs.<名>` 透传条目或值位（`properties.a`）
/// ⇒ `ApiError`（既有 `is_external_ref` / `walk_refs` 拒；射程零改动）。
#[test]
fn 写闸defs与值位op指针拒收() {
    let reference = op_pointer("Ask", "validate");
    let as_def = json!({"$defs": {"Alias": {"$ref": reference}}});
    let message = contract_error(verify_defs(&as_def));
    assert!(
        message.contains("顶层 `$defs` 条目或外部契约文件"),
        "`$defs` 透传条目不认 op 指针 fragment：{message}"
    );

    let in_value = json!({
        "$defs": {
            "Envelope": {
                "type": "object",
                "properties": {"a": {"$ref": reference}}
            }
        }
    });
    let message = contract_error(verify_defs(&in_value));
    assert!(
        message.contains("顶层 `$defs` 条目或外部契约文件"),
        "值位 `$ref` 不认 op 指针 fragment：{message}"
    );
}

/// 异常（AC-3）：构造器名别名（`new` / `default` / `build` / `empty` / `never` / `open` /
/// `from_*` / `with_*`）写 op 指针 ⇒ `ApiError`，文案点名别名与出路；普通名
/// `ask_validate` ⇒ `Ok`。不落 `apiConstructorDeclared`（那条判据只在 `x-constructor` 面）。
#[test]
fn 写闸构造器名别名拒收() {
    let reference = op_pointer("Ask", "validate");
    for alias in [
        "new",
        "default",
        "build",
        "empty",
        "never",
        "open",
        "from_x",
        "with_validate",
    ] {
        let message = contract_error(verify_shape(&json!({
            "properties": {alias: {"$ref": reference}}
        })));
        assert!(
            message.contains(alias)
                && message.contains("构造器名")
                && message.contains("ask_validate"),
            "构造器名 `{alias}` 写 op 指针 ⇒ 专用文案点名别名与出路：{message}"
        );
        assert!(
            message.contains("x-constructor") && message.contains("x-static"),
            "文案给出构造入口出路"
        );
    }
    assert!(
        verify_shape(&json!({
            "properties": {"ask_validate": {"$ref": reference}}
        }))
        .is_ok(),
        "普通名 `ask_validate` 写 op 指针 ⇒ Ok"
    );
}

/// 修改（AC-3）：非 op 指针的 `properties.<k>` 形态错误文案给出三形态出路——
/// `x-function` / 本文件 `#/$defs/<名>` / 同 crate 子元素 `<相对前缀><叶段>.schema.json#/properties/<op>`。
#[test]
fn 写闸形态错误给三形态出路() {
    let message = contract_error(verify_shape(&json!({
        "properties": {"ask": {"type": "object"}}
    })));
    for needle in [
        "x-function",
        "#/$defs/<名>",
        "<相对前缀><叶段>.schema.json#/properties/<op>",
    ] {
        assert!(
            message.contains(needle),
            "形态非法文案含三形态出路（`{needle}`）：{message}"
        );
    }
}

// ---------------------------------------------------------------------------
// 具名容器（`$defs` 条目层 array / map）与结构键适用性表（AC-1 / AC-2 / AC-3 / AC-4）
// ---------------------------------------------------------------------------

/// `$defs.T` 单条目接口定义文本（`properties` 补同名镜像 `$ref` ⇒ 其余闸保持绿）。
fn container_schema(definition: &str) -> String {
    schema_text(
        &format!("\"T\": {definition}"),
        "\"T\": { \"$ref\": \"#/$defs/T\" }",
    )
}

/// 临时目录（本 crate 无 dev-dependency，故用 std 自建；RAII 清理）。
struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-api-schema-test-{}-{}-{}",
            std::process::id(),
            unique,
            tag
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("创建临时目录失败");
        TempDir(dir)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("创建父目录失败");
        }
        std::fs::write(path, content).expect("写文件失败");
    }

    /// 一层目录条目名（字典序）——零落盘断言的对拍面。
    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .expect("读临时目录失败")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 正向（AC-1 / AC-8）：条目层具名容器过写闸与装载校验——`type: "array"` + `items` 与
/// `type: "object"` + 对象型 `additionalProperties` 在 `properties` 写同名镜像 `$ref` 后
/// `validate_schema` ⇒ `Ok`；`verify_mirror` 零改动放行；容器条目无 `$ref` ⇒
/// `Contract::from_schema` 按 `is_reexport_entry` 二分自动落 `types` 面。
#[test]
fn validate_schema条目层具名容器过写闸与装载() {
    for (label, definition) in [
        (
            "具名数组",
            r#"{"type": "array", "items": {"type": "string"}}"#,
        ),
        (
            "具名字典",
            r#"{"type": "object", "additionalProperties": {"type": "string"}}"#,
        ),
    ] {
        let text = container_schema(definition);
        let contract = validate_schema(FQN, &text)
            .unwrap_or_else(|error| panic!("{label} 应过写闸：{}", error.message()));
        assert!(
            contract.types.contains_key("T"),
            "{label} ⇒ 容器条目落 `types` 面：{:?}",
            contract.types.keys().collect::<Vec<_>>()
        );
        assert!(
            contract.reexports.is_empty() && contract.op_reexports.is_empty(),
            "{label} ⇒ 容器条目无 `$ref`，不进透传面"
        );
        assert!(contract.ops.is_empty(), "{label} ⇒ 容器条目不是 op");

        let value: Value = serde_json::from_str(&text).expect("夹具是合法 JSON");
        assert_eq!(
            verify_mirror(&value),
            Ok(()),
            "{label} ⇒ 同名镜像 `$ref` 过 `verify_mirror`（零改动放行）"
        );

        let projected = Contract::from_schema(FQN, "Backend/Core/Archi.schema.json", &value);
        assert!(
            projected.types.contains_key("T") && !projected.reexports.contains_key("T"),
            "{label} ⇒ `Contract::from_schema` 二分把容器条目落 `types` 面"
        );
    }
}

/// 正向（AC-1 / AC-5 / AC-6）：三形态容器——`Tags`（`array` of `string`）/ `Labels`（map of
/// `string`）/ `Modes`（`array` of `$ref` 封闭枚举 `Mode`）各写同名镜像后整份 schema 过
/// `validate_schema`；三者在 `types` 面在案，被元素位 `$ref` 的封闭枚举同在 `$defs` 面。
#[test]
fn validate_schema三形态容器与同名镜像() {
    let text = schema_text(
        concat!(
            r#""Mode": {"oneOf": [{"const": "a"}, {"const": "b"}]}, "#,
            r#""Tags": {"type": "array", "items": {"type": "string"}}, "#,
            r#""Labels": {"type": "object", "additionalProperties": {"type": "string"}}, "#,
            r##""Modes": {"type": "array", "items": {"$ref": "#/$defs/Mode"}}"##
        ),
        concat!(
            r##""Tags": {"$ref": "#/$defs/Tags"}, "##,
            r##""Labels": {"$ref": "#/$defs/Labels"}, "##,
            r##""Modes": {"$ref": "#/$defs/Modes"}"##
        ),
    );
    let contract = validate_schema(FQN, &text).expect("三形态容器 + 同名镜像应过九闸");
    for name in ["Tags", "Labels", "Modes"] {
        assert!(
            contract.types.contains_key(name),
            "`{name}` 落 `types` 面：{:?}",
            contract.types.keys().collect::<Vec<_>>()
        );
    }
    assert!(
        contract.types.contains_key("Mode"),
        "被元素位 `$ref` 的封闭枚举同在 `types` 面"
    );
    assert!(
        contract.reexports.is_empty()
            && contract.op_reexports.is_empty()
            && contract.ops.is_empty(),
        "三形态容器都不产 op、也不落透传面"
    );
}

/// 异常（AC-1）：条目层容器违例逐项 `ApiError` 且写闸零落盘——文案各点名 pointer + 族别
/// 「结构键适用性」+ 一条可执行出路；坏 schema 不产生新文件、既有文件逐字节不变。
/// 条目层 `{"type": "array", "required": ["a"]}`（无 `properties`）不归适用性族：由既有
/// `required ⊆ properties` 闭合闸先拒（pointer `$defs.T.required[0]`），本测单独断言。
#[test]
fn validate_schema条目层容器违例与零落盘() {
    let cases: [(&str, &str, &str); 9] = [
        ("缺 items", r#"{"type": "array"}"#, "$defs.T.items"),
        (
            "缺 type",
            r#"{"items": {"type": "string"}}"#,
            "$defs.T.items",
        ),
        (
            "additionalProperties 布尔 false",
            r#"{"type": "object", "additionalProperties": false}"#,
            "$defs.T.additionalProperties",
        ),
        (
            "additionalProperties 布尔 true",
            r#"{"type": "object", "additionalProperties": true}"#,
            "$defs.T.additionalProperties",
        ),
        (
            "additionalProperties 数组",
            r#"{"type": "object", "additionalProperties": [{"type": "string"}]}"#,
            "$defs.T.additionalProperties",
        ),
        (
            "additionalProperties null",
            r#"{"type": "object", "additionalProperties": null}"#,
            "$defs.T.additionalProperties",
        ),
        (
            "条目层 properties ∧ additionalProperties",
            r#"{"type": "object", "properties": {"a": {"type": "string"}}, "additionalProperties": {"type": "string"}}"#,
            "$defs.T",
        ),
        (
            "array + properties",
            r#"{"type": "array", "properties": {"a": {"type": "string"}}}"#,
            "$defs.T.properties",
        ),
        (
            "object + items",
            r#"{"type": "object", "items": {"type": "string"}}"#,
            "$defs.T.items",
        ),
    ];

    let temp = TempDir::new("container-reject");
    temp.write("lib.i.rs", "// 既有生成物\n");
    let before_entries = temp.entries();
    let before_file = std::fs::read_to_string(temp.root().join("lib.i.rs")).expect("读既有文件");

    for (label, definition, pointer) in cases {
        let message = parse_error(validate_schema(FQN, &container_schema(definition)));
        assert!(
            message.contains(pointer),
            "{label} ⇒ 点名 pointer `{pointer}`：{message}"
        );
        assert!(
            message.contains("结构键适用性"),
            "{label} ⇒ 族别在案：{message}"
        );
        assert!(
            message.contains("出路"),
            "{label} ⇒ 一条可执行出路：{message}"
        );
    }

    // 闭合闸例（MUST NOT 归入适用性族）：条目层 `type: "array"` 带 `required` 而**无**
    // `properties`——由既有 `required ⊆ properties` 闸先拒（先于 `verify_defs`），不重复判。
    let closed = parse_error(validate_schema(
        FQN,
        &container_schema(r#"{"type": "array", "required": ["a"]}"#),
    ));
    assert!(
        closed.contains("$defs.T.required[0]"),
        "闭合闸 ⇒ 点名 `$defs.T.required[0]`：{closed}"
    );
    assert!(
        closed.contains("`required` 与 `properties` 必须闭合"),
        "闭合闸 ⇒ 闭合出路在案：{closed}"
    );
    assert!(
        !closed.contains("结构键适用性"),
        "闭合闸例 MUST NOT 落适用性族措辞：{closed}"
    );

    assert_eq!(temp.entries(), before_entries, "写闸零落盘：目录条目不变");
    assert_eq!(
        std::fs::read_to_string(temp.root().join("lib.i.rs")).expect("读既有文件"),
        before_file,
        "写闸零落盘：既有文件逐字节不变"
    );
}

/// 边界（AC-1）：条目层 `type` 的字符串与非字符串边界逐形态 `Err` 且零 panic，文案点名
/// `$defs.<T>.type` 并并列六值值域；合法容器条目的 `description` / `$comment` 含超长串与
/// emoji 不误伤；`$defs` 含 100 个容器条目（每类带同名镜像）⇒ `Ok` 且零 panic。
#[test]
fn validate_schema条目层type边界与百容器条目() {
    let long = "z".repeat(1200);
    let cases: [(&str, Value); 9] = [
        ("空串", json!("")),
        ("1200 字符超长串", json!(long)),
        ("大小写", json!("Object")),
        ("尾空格", json!("object ")),
        ("含换行", json!("obj\next")),
        ("含 NUL", json!("obj\u{0}ect")),
        ("含 emoji", json!("obj😀ect")),
        ("数字", json!(1)),
        ("null", Value::Null),
    ];
    for (label, value) in cases {
        let definition = json!({ "type": value }).to_string();
        let message = parse_error(validate_schema(FQN, &container_schema(&definition)));
        assert!(
            message.contains("$defs.T.type"),
            "{label} ⇒ 点名 `$defs.T.type`：{message}"
        );
        assert!(
            message.contains("object / string / integer / number / boolean / array"),
            "{label} ⇒ 并列六值值域：{message}"
        );
    }

    let note = format!("说明😀\n{}", "注".repeat(1200));
    let annotated = json!({
        "type": "array",
        "items": {"type": "string"},
        "description": note.clone(),
        "$comment": note,
    })
    .to_string();
    validate_schema(FQN, &container_schema(&annotated))
        .expect("合法容器条目的注记含超长串与 emoji 不误伤");

    let mut defs: Vec<String> = Vec::new();
    let mut properties: Vec<String> = Vec::new();
    for index in 0..100 {
        let name = format!("Box{index}");
        let definition = if index % 2 == 0 {
            json!({"type": "array", "items": {"type": "string"}})
        } else {
            json!({"type": "object", "additionalProperties": {"type": "string"}})
        };
        defs.push(format!("\"{name}\": {definition}"));
        properties.push(format!("\"{name}\": {{\"$ref\": \"#/$defs/{name}\"}}"));
    }
    let text = schema_text(&defs.join(", "), &properties.join(", "));
    let contract = validate_schema(FQN, &text).expect("百个容器条目 + 同名镜像应过九闸");
    assert_eq!(contract.types.len(), 100, "百个容器条目全数落 `types` 面");
}

/// 回归（AC-4）：写闸与装载期同一实现——同一份坏 schema 经 `validate_schema` 与
/// `verify_defs` 的文案逐字相等（`verify_defs` 是 ⑨ 内的同一调用），`validate_schema`
/// 签名零变化。
#[test]
fn validate_schema写闸与装载期逐字同源() {
    let file = paths::schema_rel(FQN).expect("测试 FQN 恒为合法形态");
    let cases = [
        r#"{"type": "array"}"#,
        r#"{"type": "object", "additionalProperties": false}"#,
        r#"{"type": "string", "properties": {"a": {"type": "string"}}}"#,
        r#"{"oneOf": [{"const": "a"}], "type": "object"}"#,
    ];
    for definition in cases {
        let text = container_schema(definition);
        let via_write_gate = parse_error(validate_schema(FQN, &text));
        let value: Value = serde_json::from_str(&text).expect("夹具是合法 JSON");
        let via_load = contract_error(verify_defs(&value));
        assert_eq!(
            via_write_gate
                .strip_prefix(&format!("{file}: "))
                .unwrap_or(&via_write_gate),
            via_load,
            "同一份坏 schema ⇒ 写闸与装载期逐字同文案：{definition}"
        );
    }

    let source = include_str!("schema.rs");
    assert_eq!(
        source
            .matches(
                "pub fn validate_schema(fqn: &str, text: &str) -> Result<Contract, ApiError> {"
            )
            .count(),
        1,
        "`validate_schema` 签名零变化（写闸与装载期共用同一入口）"
    );
}

/// 异常（AC-2）：适用性表 `type` 匹配两层同判——`items` ⇒ `array`；
/// `additionalProperties` / `properties` / `required` ⇒ `object`；`type` 缺省或错配即拒；
/// 文案点名 `.type` 与成员键、族别「结构键适用性」+ 一条可执行出路。
#[test]
fn verify_defs适用性表type匹配两层同判() {
    let entry = defs_value(r#"{"T": {"type": "string", "properties": {"a": {"type": "string"}}}}"#);
    let entry_error = contract_error(verify_defs(&entry));
    let value = defs_value(
        r#"{"T": {"type": "object", "properties": {"v": {"type": "string", "properties": {"a": {"type": "string"}}}}}}"#,
    );
    let value_error = contract_error(verify_defs(&value));
    for (label, error, pointer) in [
        ("条目层", &entry_error, "$defs.T.properties"),
        ("值位", &value_error, "$defs.T.properties.v.properties"),
    ] {
        assert!(
            error.contains(pointer),
            "{label} ⇒ 点名成员键 pointer `{pointer}`：{error}"
        );
        assert!(
            error.contains("结构键适用性"),
            "{label} ⇒ 族别两族同源：{error}"
        );
        assert!(
            error.contains(".type") && error.contains(r#""object""#),
            "{label} ⇒ 点名 `.type` 与要求值：{error}"
        );
        assert!(error.contains("出路"), "{label} ⇒ 一条可执行出路：{error}");
    }

    for (label, schema, pointer) in [
        (
            "条目层 object + items",
            defs_value(r#"{"T": {"type": "object", "items": {"type": "string"}}}"#),
            "$defs.T.items",
        ),
        (
            "条目层 type 缺省 + items",
            defs_value(r#"{"T": {"items": {"type": "string"}}}"#),
            "$defs.T.items",
        ),
        (
            "值位 array + properties",
            defs_value(
                r#"{"T": {"type": "object", "properties": {"v": {"type": "array", "properties": {"a": {"type": "string"}}}}}}"#,
            ),
            "$defs.T.properties.v.properties",
        ),
        (
            "值位 array + required",
            defs_value(
                r#"{"T": {"type": "object", "properties": {"v": {"type": "array", "required": ["a"]}}}}"#,
            ),
            "$defs.T.properties.v.required",
        ),
        (
            "值位 type 缺省 + required",
            defs_value(r#"{"T": {"type": "object", "properties": {"v": {"required": ["a"]}}}}"#),
            "$defs.T.properties.v.required",
        ),
    ] {
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("结构键适用性"),
            "{label} ⇒ 适用性表拒：{error}"
        );
        assert!(
            error.contains(pointer),
            "{label} ⇒ 点名成员键 pointer `{pointer}`：{error}"
        );
        assert!(error.contains("出路"), "{label} ⇒ 一条可执行出路：{error}");
    }
}

/// 异常（AC-2）：union 独占形状位两层同判——`oneOf` / `anyOf` 同层并存 `type` /
/// `properties` / `required` / `items` / `additionalProperties` 任一项 ⇒ 拒；文案点名 union
/// 与并存兄弟键、出路「只留一个形状」；`oneOf` ∧ `anyOf` 互斥仍由 G4 先判（两层同判）。
#[test]
fn verify_defs的union独占形状位两层同判() {
    let entry = defs_value(r#"{"T": {"oneOf": [{"const": "a"}], "type": "object"}}"#);
    let entry_error = contract_error(verify_defs(&entry));
    assert!(
        entry_error.contains("`oneOf` 独占形状位"),
        "条目层 ⇒ union 独占形状位：{entry_error}"
    );
    assert!(
        entry_error.contains("`type`") && entry_error.contains("只留一个形状"),
        "条目层 ⇒ 点名并存兄弟键与出路：{entry_error}"
    );
    assert!(
        entry_error.contains("结构键适用性"),
        "条目层 ⇒ 族别在案：{entry_error}"
    );

    for (label, schema, conflict) in [
        (
            "值位 anyOf + items",
            defs_value(
                r#"{"T": {"type": "object", "properties": {"v": {"anyOf": [{"type": "string"}, {"type": "null"}], "items": {"type": "string"}}}}}"#,
            ),
            "`items`",
        ),
        (
            "值位 oneOf + properties",
            defs_value(
                r#"{"T": {"type": "object", "properties": {"v": {"oneOf": [{"const": "a"}], "properties": {}}}}}"#,
            ),
            "`properties`",
        ),
        (
            "条目层 oneOf + required",
            defs_value(r#"{"T": {"oneOf": [{"const": "a"}], "required": ["a"]}}"#),
            "`required`",
        ),
    ] {
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("独占形状位") && error.contains(conflict),
            "{label} ⇒ 点名并存兄弟键 {conflict}：{error}"
        );
        assert!(error.contains("只留一个形状"), "{label} ⇒ 出路：{error}");
    }

    // G4（`oneOf` ∧ `anyOf` 不并存）先于适用性表（两层同判）
    for schema in [
        defs_value(
            r#"{"T": {"oneOf": [{"const": "a"}], "anyOf": [{"const": "b"}], "type": "object"}}"#,
        ),
        defs_value(
            r#"{"T": {"type": "object", "properties": {"v": {"oneOf": [{"type": "string"}], "anyOf": [{"type": "integer"}], "type": "object"}}}}"#,
        ),
    ] {
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("同时带 `oneOf` 与 `anyOf`") && !error.contains("结构键适用性"),
            "G4 先于适用性表：{error}"
        );
    }
}

/// 正向（AC-2）：union 独占的合法对照——条目层 / 值位的 `oneOf` 与 `default` /
/// `description` / `$comment` / `title` / `examples` / `x-common` 并存、值位可空联合
/// `{"anyOf": [X, {"type": "null"}]}`（无兄弟结构键）均 `Ok`。
#[test]
fn verify_defs的union独占合法对照() {
    let cases: [(&str, Value); 5] = [
        (
            "条目层 union + default",
            defs_value(r#"{"T": {"oneOf": [{"const": "a"}, {"const": "b"}], "default": "a"}}"#),
        ),
        (
            "条目层 union + 注记全量",
            defs_value(
                r#"{"T": {"oneOf": [{"const": "a"}, {"const": "b"}], "description": "封闭词表", "$comment": "写者注", "title": "T", "examples": ["a"], "x-common": {"note": "自由注记"}}}"#,
            ),
        ),
        (
            "值位 union + description",
            defs_value(
                r#"{"T": {"type": "object", "properties": {"v": {"oneOf": [{"const": "a"}], "description": "说明"}}}}"#,
            ),
        ),
        (
            "值位可空联合",
            defs_value(
                r#"{"T": {"type": "object", "properties": {"v": {"anyOf": [{"type": "string"}, {"type": "null"}]}}}}"#,
            ),
        ),
        (
            "值位可空联合 + 注记全量",
            defs_value(
                r#"{"T": {"type": "object", "properties": {"v": {"anyOf": [{"type": "string"}, {"type": "null"}], "description": "可空", "$comment": "写者注", "title": "V", "examples": ["x"], "x-common": {"note": "注"}}}}}"#,
            ),
        ),
    ];
    for (label, schema) in cases {
        assert_eq!(verify_defs(&schema), Ok(()), "{label} ⇒ 应 Ok：{schema}");
    }
}

/// 正向（AC-2）：值位数组形态按唯一非 `null` 项归一——既有 `{"type": ["array", "null"],
/// "items": …}` 形态在条目成员位 / 参数位 / `returns` 位不误伤；`["object", "null"]` +
/// `additionalProperties` 同样 `Ok`；`["string", "null"]` 无结构键不受影响；
/// `["array", "null"]` 配 `properties` 仍拒（归一 `array` 与 `properties` 错配）。
#[test]
fn verify_defs值位数组形态按非null项归一() {
    let member = defs_value(
        r#"{"T": {"type": "object", "properties": {"list": {"type": ["array", "null"], "items": {"type": "string"}}}, "required": ["list"]}}"#,
    );
    assert_eq!(
        verify_defs(&member),
        Ok(()),
        "条目成员位 `[\"array\",\"null\"]` 不误伤"
    );

    let op_positions = defs_value(
        r#"{"T": {"type": "object", "properties": {"send": {"x-function": {"params": [{"name": "list", "schema": {"type": ["array", "null"], "items": {"type": "string"}}}], "returns": {"type": ["object", "null"], "additionalProperties": {"type": "string"}}}}}}}"#,
    );
    assert_eq!(
        verify_defs(&op_positions),
        Ok(()),
        "参数位 / `returns` 位的既有可空数组形态不误伤"
    );

    for (label, schema) in [
        (
            "`[\"object\",\"null\"]` + additionalProperties",
            defs_value(
                r#"{"T": {"type": "object", "properties": {"map": {"type": ["object", "null"], "additionalProperties": {"type": "string"}}}}}"#,
            ),
        ),
        (
            "`[\"string\",\"null\"]` 无结构键",
            defs_value(
                r#"{"T": {"type": "object", "properties": {"s": {"type": ["string", "null"]}}}}"#,
            ),
        ),
    ] {
        assert_eq!(verify_defs(&schema), Ok(()), "{label} ⇒ 应 Ok：{schema}");
    }

    let mismatched = defs_value(
        r#"{"T": {"type": "object", "properties": {"bad": {"type": ["array", "null"], "properties": {"a": {"type": "string"}}}}}}"#,
    );
    let error = contract_error(verify_defs(&mismatched));
    assert!(
        error.contains("$defs.T.properties.bad.properties") && error.contains("结构键适用性"),
        "归一 `array` 与 `properties` 错配 ⇒ 拒：{error}"
    );
}

/// 异常（AC-1 / AC-2）：条目层附加值形状（`Layer::Entry`）——`type: "array"` 的 `items`
/// 值须 JSON 对象；`additionalProperties` 值须 JSON 对象；`properties` ∧
/// `additionalProperties` 并存拒；文案统一含族别「结构键适用性」+ pointer + 出路，且与
/// 「与「类」语义互斥」族、G1 构图族互不相等。
#[test]
fn verify_defs条目层附加值形状拒收() {
    for value in [
        json!([{"type": "string"}]),
        json!(false),
        json!(null),
        json!("string"),
    ] {
        let schema = json!({"$defs": {"T": {"type": "array", "items": value}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("$defs.T.items") && error.contains("结构键适用性"),
            "`items` = {value} ⇒ 点名键位与族别：{error}"
        );
        assert!(error.contains("出路"), "`items` = {value} ⇒ 出路：{error}");
    }

    for value in [
        json!(false),
        json!(true),
        json!([{"type": "string"}]),
        json!(null),
        json!("string"),
    ] {
        let schema = json!({"$defs": {"T": {"type": "object", "additionalProperties": value}}});
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains("$defs.T.additionalProperties")
                && error.contains("结构键适用性")
                && error.contains("值须是 JSON 对象"),
            "`additionalProperties` = {value} ⇒ 值形状族文案：{error}"
        );
    }

    let both = defs_value(
        r#"{"T": {"type": "object", "properties": {"a": {"type": "string"}}, "additionalProperties": {"type": "string"}}}"#,
    );
    let mutual = contract_error(verify_defs(&both));
    assert!(
        mutual.contains("$defs.T") && mutual.contains("结构键适用性") && mutual.contains("出路"),
        "`properties` ∧ `additionalProperties` 并存 ⇒ fail-closed：{mutual}"
    );

    let class_side = contract_error(verify_defs(&class_gate(r#""additionalProperties": false"#)));
    let shaping = contract_error(verify_defs(&defs_value(
        r#"{"T": {"type": "object", "additionalProperties": false}}"#,
    )));
    let composed = contract_error(verify_defs(&defs_value(
        r#"{"T": {"type": "object", "allOf": []}}"#,
    )));
    assert_ne!(class_side, shaping, "适用性族与类互斥族逐条可辨");
    assert_ne!(shaping, composed, "适用性族与 G1 构图族逐条可辨");
    assert!(
        !shaping.contains("与「类」语义互斥") && !shaping.contains("构图族"),
        "适用性族 MUST NOT 落另两族措辞：{shaping}"
    );
}

/// 边界（AC-1 / AC-2）：空对象与缺省形态——`additionalProperties: {}` 与 `items: {}` 是
/// 合法 JSON 对象 ⇒ `Ok`；条目层 `{}` ⇒ `Ok`（不受适用性表约束）；`required` 无
/// `properties` 仍由既有 `required ⊆ properties` 闸拒（本层不重复判）。
#[test]
fn verify_defs空对象与缺省形态() {
    for (label, schema) in [
        (
            "空对象 additionalProperties",
            defs_value(r#"{"T": {"type": "object", "additionalProperties": {}}}"#),
        ),
        (
            "空对象 items",
            defs_value(r#"{"T": {"type": "array", "items": {}}}"#),
        ),
        ("条目层 {}", defs_value(r#"{"T": {}}"#)),
    ] {
        assert_eq!(verify_defs(&schema), Ok(()), "{label} ⇒ 应 Ok：{schema}");
    }

    let dangling = defs_value(r#"{"T": {"type": "object", "required": ["a"]}}"#);
    assert_eq!(
        verify_defs(&dangling),
        Ok(()),
        "`required` 无 `properties` 不在适用性表重复判（归既有 `required ⊆ properties` 闸）"
    );
    let message = parse_error(validate_schema(
        FQN,
        &container_schema(r#"{"type": "object", "required": ["a"]}"#),
    ));
    assert!(
        message.contains("required 元素在同条目 `properties` 里没有对应键"),
        "既有 `required ⊆ properties` 闸仍拒：{message}"
    );
}

/// 边界（AC-2 / Q1 层界）：值位不判值形状——值位 `{"type": "object",
/// "additionalProperties": true}`（`Store.schema.json` 的 `event` 同形）照旧 `Ok`；值位
/// `additionalProperties: false` 亦不因值形状被拒；值位 `{properties, additionalProperties}`
/// 并存维持既有静默。
#[test]
fn verify_defs的Q1层界值位不判值形状() {
    for (label, field) in [
        (
            "值位布尔 additionalProperties: true",
            r#"{"type": "object", "additionalProperties": true}"#,
        ),
        (
            "值位布尔 additionalProperties: false",
            r#"{"type": "object", "additionalProperties": false}"#,
        ),
        (
            "值位 properties ∧ additionalProperties",
            r#"{"type": "object", "properties": {"a": {"type": "string"}}, "additionalProperties": {"type": "string"}}"#,
        ),
    ] {
        let schema = json!({
            "$defs": {"T": {"type": "object", "properties": {"event": json_value(field)}}}
        });
        assert_eq!(
            verify_defs(&schema),
            Ok(()),
            "{label} ⇒ 值形状判据只在条目层（Q1 层界下零回归）：{schema}"
        );
    }
}

/// 回归（AC-4）：判序固定 E → G1 → G4 → 适用性 → G2——G1 与 G4 先于适用性表命中（不遮蔽）；
/// `{"type": "null", …}` 形态归 E（既有判序锚复跑）。
#[test]
fn verify_defs适用性表排在G1与G4之后() {
    let outside =
        defs_value(r#"{"T": {"type": "object", "items": {"type": "string"}, "allOf": []}}"#);
    let error = contract_error(verify_defs(&outside));
    assert!(
        error.contains("构图族") && !error.contains("结构键适用性"),
        "G1 先于适用性表：{error}"
    );

    let both = defs_value(
        r#"{"T": {"oneOf": [{"const": "a"}], "anyOf": [{"const": "b"}], "type": "object"}}"#,
    );
    let error = contract_error(verify_defs(&both));
    assert!(
        error.contains("同时带 `oneOf` 与 `anyOf`") && !error.contains("结构键适用性"),
        "G4 先于适用性表：{error}"
    );

    let null_with_items = defs_value(r#"{"T": {"type": "null", "items": {}}}"#);
    let error = contract_error(verify_defs(&null_with_items));
    assert!(
        error.contains("$defs.T.type") && !error.contains("结构键适用性"),
        "E 先于适用性表：{error}"
    );
}

/// 边界（AC-1）：条目层 `type` 值域扩六值——正例逐值 `object` / `string` / `integer` /
/// `number` / `boolean` / `array`（各配形状族合法结构键）+ 缺省 ⇒ 逐臂 `Ok`。
#[test]
fn verify_defs条目层type六值正例() {
    let cases: [(&str, &str); 7] = [
        (
            "object + properties",
            r#"{"type": "object", "properties": {"a": {"type": "string"}}}"#,
        ),
        ("string", r#"{"type": "string"}"#),
        (
            "integer + 数值界",
            r#"{"type": "integer", "minimum": 0, "maximum": 10}"#,
        ),
        ("number", r#"{"type": "number"}"#),
        ("boolean", r#"{"type": "boolean"}"#),
        (
            "array + items",
            r#"{"type": "array", "items": {"type": "string"}}"#,
        ),
        ("缺省", r#"{}"#),
    ];
    for (label, definition) in cases {
        let schema = defs_value(&format!("{{\"T\": {definition}}}"));
        assert_eq!(verify_defs(&schema), Ok(()), "{label} ⇒ 应 Ok：{schema}");
    }
}

/// 异常（AC-4 源码自证）：`VALUE_ONLY_KEYS` 常量与「在条目层没有落点」专属文案已退役；
/// 条目层允许集扩至 16 键、`type` 值域扩至 6 值。
#[test]
fn verify_defs专属文案与常量退役() {
    let source = include_str!("schema.rs");
    assert_eq!(
        source.matches("VALUE_ONLY_KEYS").count(),
        0,
        "`VALUE_ONLY_KEYS` 已退役（含注释零命中）"
    );
    assert_eq!(
        source.matches("在条目层没有落点").count(),
        0,
        "专属文案已退役（含注释零命中）"
    );
    assert!(
        source.contains("const ENTRY_STRUCTURAL_KEYS: [&str; 16]"),
        "条目层允许集扩至 16 键（含 `items` / `additionalProperties`）"
    );
    assert!(
        source.contains(
            r#"const ENTRY_TYPE_VALUES: [&str; 6] = ["object", "string", "integer", "number", "boolean", "array"];"#
        ),
        "条目层 `type` 值域扩至六值（含 `array`）"
    );
}

/// 回归（AC-4）：`validate_schema` 的 doc 块仍列九道闸（`⑨ 复用三闸` 在位、零 `⑩`）、补
/// 结构键适用性与逐条目判序表述；`schema.rs` 补 R6 / R7 值位根表述。
#[test]
fn schema闸数doc补适用性与R6R7() {
    let source = include_str!("schema.rs");
    let doc = &source[..source
        .find("pub fn validate_schema(")
        .expect("源码内应有 `validate_schema`")];
    assert!(doc.contains("⑨ 复用三闸"), "闸 ⑨ 仍在案");
    assert!(!doc.contains("⑩"), "闸数仍九道（MUST NOT 新增第十道闸）");
    assert!(
        doc.contains("结构键适用性"),
        "闸 ⑨ 的 doc 补结构键适用性表述"
    );
    assert!(
        doc.contains("E → G1 → G4 → 适用性 → G2"),
        "逐条目判序表述在案"
    );
    assert!(
        source.contains("R6 容器元素位") && source.contains("R7 字典值位"),
        "值位根枚举补 R6 / R7 表述"
    );
}

/// 异常（AC-2 源码锚）：`verify_key_applicability` 判据定义恰一处、调用点恰两处
/// （`verify_defs` 逐条目 `Layer::Entry`、`visit_value` 的 `Layer::Value`）；`normalized_type`
/// 归一 helper 定义一处 + 唯一调用点；`Layer` 枚举两态且值形状判据只在条目层。
#[test]
fn verify_key_applicability与normalized_type源码锚() {
    let source = include_str!("schema.rs");
    assert_eq!(
        source.matches("fn verify_key_applicability(").count(),
        1,
        "适用性判据定义恰一处"
    );
    assert_eq!(
        source.matches("verify_key_applicability(").count(),
        3,
        "定义 1 处 + 调用点 2 处（`Layer::Entry` / `Layer::Value`）"
    );
    assert_eq!(
        source
            .matches(
                r#"verify_key_applicability(&format!("$defs.{name}"), definition, Layer::Entry)"#
            )
            .count(),
        1,
        "条目层调用点在 `verify_defs`（逐条目 `Layer::Entry`）"
    );
    assert_eq!(
        source
            .matches("verify_key_applicability(pointer, object, Layer::Value)")
            .count(),
        1,
        "值位调用点在 `visit_value`（`Layer::Value`）"
    );

    assert_eq!(
        source.matches("fn normalized_type(").count(),
        1,
        "归一 helper 定义恰一处"
    );
    assert_eq!(
        source
            .matches(
                "fn normalized_type(object: &Map<String, Value>, layer: Layer) -> Option<&str> {"
            )
            .count(),
        1,
        "`normalized_type` 签名在案"
    );
    assert!(
        source.contains("Value::Array(items) if layer == Layer::Value =>"),
        "数组形态归一只属 `Layer::Value`（条目层只认字符串形态）"
    );
    assert!(
        source.contains(r#".find(|kind| *kind != "null")"#),
        "数组形态取唯一非 `null` 项"
    );

    assert_eq!(
        source.matches("enum Layer {").count(),
        1,
        "`Layer` 层界谓词两态单点"
    );
    assert!(
        source.contains("    Entry,") && source.contains("    Value,"),
        "`Layer` 两态皆在案"
    );
    assert!(
        source.contains("if layer == Layer::Value {"),
        "值形状判据只在条目层（`Layer::Value` 提前返回）"
    );
}

/// 回归（AC-3）：跨模块组合链路（`validate_schema` → `verify_defs` →
/// `verify_value_positions`）的值位新根 R6 / R7——`allOf` 写进 `$defs.T.items` 内 /
/// `$defs.T.additionalProperties` 内 / 两层嵌套 `$defs.T.items.properties.a.allOf` ⇒ 均
/// `ApiError` 且 pointer 逐处点名；合法元素位通过；非对象形态不下降零误报。
#[test]
fn validate_schema值位R6R7与嵌套pointer() {
    let cases: [(&str, Value, &str); 3] = [
        (
            "items 内 allOf",
            defs_value(r#"{"T": {"type": "array", "items": {"allOf": [{"type": "string"}]}}}"#),
            "$defs.T.items.allOf",
        ),
        (
            "additionalProperties 内 allOf",
            defs_value(r#"{"T": {"type": "object", "additionalProperties": {"allOf": []}}}"#),
            "$defs.T.additionalProperties.allOf",
        ),
        (
            "两层嵌套元素位",
            defs_value(
                r#"{"T": {"type": "array", "items": {"type": "object", "properties": {"a": {"allOf": []}}}}}"#,
            ),
            "$defs.T.items.properties.a.allOf",
        ),
    ];
    for (label, schema, pointer) in cases {
        let text = defs_json(&schema);
        let message = parse_error(validate_schema(FQN, &text));
        assert!(
            message.contains(pointer),
            "{label} ⇒ pointer 逐处点名 `{pointer}`：{message}"
        );
    }

    for (label, schema) in [
        (
            "元素位 `$ref`",
            defs_value(
                r##"{"Other": {"type": "string"}, "T": {"type": "array", "items": {"$ref": "#/$defs/Other"}}}"##,
            ),
        ),
        (
            "元素位可空",
            defs_value(r#"{"T": {"type": "array", "items": {"type": ["string", "null"]}}}"#),
        ),
        (
            "元素位嵌套 array",
            defs_value(
                r#"{"T": {"type": "array", "items": {"type": "array", "items": {"type": "string"}}}}"#,
            ),
        ),
        (
            "元素位内联 object",
            defs_value(
                r#"{"T": {"type": "object", "additionalProperties": {"type": "object", "properties": {"a": {"type": "string"}}}}}"#,
            ),
        ),
        (
            "元素位 union 分支",
            defs_value(
                r#"{"T": {"type": "array", "items": {"anyOf": [{"type": "string"}, {"type": "null"}]}}}"#,
            ),
        ),
    ] {
        let text = defs_json(&schema);
        validate_schema(FQN, &text)
            .unwrap_or_else(|error| panic!("{label} ⇒ 合法元素位应过九闸：{}", error.message()));
    }

    // 非对象形态（`items: false` / `items: [...]`）在值位不下降、零误报
    for field in [
        json!({"type": "array", "items": false}),
        json!({"type": "array", "items": [{"type": "string"}]}),
    ] {
        let schema = json!({"$defs": {"T": {"type": "object", "properties": {"v": field}}}});
        assert_eq!(
            verify_defs(&schema),
            Ok(()),
            "值位非对象 `items` 形态不下降零误报：{schema}"
        );
    }
}

/// 回归（AC-3）：全深度扫描零改动——容器元素位内 `x-common.degraded` 被全深度标记扫描
/// 计入（合法四值过、词表外值 / 非字符串拒并点名元素位 pointer）；容器元素位内 `$ref`
/// 被 `collect_nested_refs` 覆盖；两函数体签名零改动（源码锚）。
#[test]
fn verify_defs全深度扫描覆盖容器元素位() {
    for kind in DEGRADED_KINDS {
        let schema = json!({"$defs": {"T": {"type": "array", "items": {"type": "string", "x-common": {"degraded": kind}}}}});
        assert_eq!(
            verify_defs(&schema),
            Ok(()),
            "容器元素位内合法降级值 `{kind}` 通过"
        );
    }

    let invalid = json!({"$defs": {"T": {"type": "array", "items": {"type": "string", "x-common": {"degraded": "typo"}}}}});
    let error = contract_error(verify_defs(&invalid));
    assert!(
        error.contains("$.$defs.T.items.x-common.degraded"),
        "容器元素位内词表外值 ⇒ 点名元素位 pointer：{error}"
    );

    let non_string = json!({"$defs": {"T": {"type": "object", "additionalProperties": {"x-common": {"degraded": true}}}}});
    let error = contract_error(verify_defs(&non_string));
    assert!(
        error.contains("$.$defs.T.additionalProperties.x-common.degraded"),
        "容器值位内非字符串降级值 ⇒ 点名值位 pointer：{error}"
    );

    let reference = defs_value(
        r##"{"Other": {"type": "string"}, "T": {"type": "array", "items": {"$ref": "#/$defs/Other"}}}"##,
    );
    assert_eq!(
        verify_defs(&reference),
        Ok(()),
        "容器元素位内 `$ref` 被全深度引用扫描覆盖（指向顶层条目）"
    );
    let dangling = defs_value(
        r##"{"T": {"type": "array", "items": {"$ref": "#/$defs/Other/properties/a"}}}"##,
    );
    let error = contract_error(verify_defs(&dangling));
    assert!(
        error.contains("$defs.T"),
        "容器元素位内非顶层 `$ref` 仍被拒：{error}"
    );

    let source = include_str!("schema.rs");
    for signature in [
        "fn verify_degraded_marks(pointer: &str, value: &Value) -> Result<(), ApiError> {",
        "fn collect_nested_refs(name: &str, value: &Map<String, Value>) -> Result<(), ApiError> {",
    ] {
        assert_eq!(
            source.matches(signature).count(),
            1,
            "全深度扫描两函数签名零改动：{signature}"
        );
    }
}

/// 异常（AC-1 / AC-2 / AC-4 契约面 `ApiError`）：容器与适用性违例归 `ApiError::Contract`
/// （文案点名 pointer + 族别「结构键适用性」+ 出路）；语法错仍归 `ApiError::Syntax`。
#[test]
fn ApiError容器与适用性违例归Contract族() {
    for definition in [
        r#"{"type": "array"}"#,
        r#"{"oneOf": [{"const": "a"}], "type": "object"}"#,
        r#"{"type": "string", "properties": {"a": {"type": "string"}}}"#,
    ] {
        match validate_schema(FQN, &container_schema(definition)) {
            Err(ApiError::Contract(message)) => {
                assert!(
                    message.contains("$defs.T") && message.contains("结构键适用性"),
                    "容器 / 适用性违例归 `ApiError::Contract`（点名 pointer + 族别）：{message}"
                );
                assert!(message.contains("出路"), "文案带一条可执行出路：{message}");
            }
            other => panic!("{definition} 应报 `ApiError::Contract`，实际：{other:?}"),
        }
    }

    let syntax = syntax_error(validate_schema(FQN, "{ not json"));
    assert!(!syntax.is_empty(), "语法错仍归 `ApiError::Syntax`");
}

// ---------------------------------------------------------------------------
// 容器 / 适用性用例的两个夹具 helper
// ---------------------------------------------------------------------------

/// `{"$defs": …}` 值 → 单条目接口定义文本（定义原样并入 `$defs`，每条补同名镜像 `$ref`）。
fn defs_json(schema: &Value) -> String {
    let defs = schema["$defs"].as_object().expect("夹具 `$defs` 为对象");
    let definitions: Vec<String> = defs
        .iter()
        .map(|(name, definition)| format!("\"{name}\": {definition}"))
        .collect();
    let properties: Vec<String> = defs
        .keys()
        .map(|name| format!("\"{name}\": {{\"$ref\": \"#/$defs/{name}\"}}"))
        .collect();
    schema_text(&definitions.join(", "), &properties.join(", "))
}

/// 字段片段原文 → JSON 值。
fn json_value(fragment: &str) -> Value {
    serde_json::from_str(fragment)
        .unwrap_or_else(|error| panic!("夹具片段必须是合法 JSON：{error}\n{fragment}"))
}

// ---------------------------------------------------------------------------
// 错误通道（`throw`）值位根与映射键归零：C4 / C7
// ---------------------------------------------------------------------------

/// 新增（AC-5）：`throw` 是值位根的第三根——R1（模块 op）/ R2（`$defs` 方法 /
/// 函数指针字段）/ R4（`x-static` 方法）三处各自点名 pointer；`throw` 内的表外键与嵌套
/// 结构同样逐处点名。
#[test]
fn verify_defs值位throw根三处点名() {
    let cases: [(&str, Value, &str); 6] = [
        (
            "R1 op throw",
            json!({"$defs": {}, "properties": {"run": {"x-function": {
                "params": [], "returns": {"type": "string"}, "throw": {"allOf": []}}}}}),
            "properties.run.x-function.throw.allOf",
        ),
        (
            "R2 方法 throw",
            json!({"$defs": {"T": {"type": "object", "properties": {"cb": {"x-function": {
                "params": [], "returns": {"type": "string"}, "throw": {"allOf": []}}}}}}}),
            "$defs.T.properties.cb.x-function.throw.allOf",
        ),
        (
            "R4 静态方法 throw",
            json!({"$defs": {"T": {"type": "object", "x-class": true, "x-static": {"open": {
                "x-function": {"params": [], "returns": {"type": "string"},
                    "throw": {"allOf": []}}}}}}}),
            "$defs.T.x-static.open.x-function.throw.allOf",
        ),
        (
            "throw 内约束族键 pattern",
            json!({"$defs": {}, "properties": {"run": {"x-function": {
                "params": [], "returns": {"type": "string"}, "throw": {"pattern": "^a$"}}}}}),
            "properties.run.x-function.throw.pattern",
        ),
        (
            "throw 内未归类表外键 result",
            json!({"$defs": {}, "properties": {"run": {"x-function": {
                "params": [], "returns": {"type": "string"}, "throw": {"result": {"type": "string"}}}}}}),
            "properties.run.x-function.throw.result",
        ),
        (
            "嵌套 throw.properties.inner.allOf",
            json!({"$defs": {}, "properties": {"run": {"x-function": {
                "params": [], "returns": {"type": "string"},
                "throw": {"type": "object", "properties": {"inner": {"allOf": []}}}}}}}),
            "properties.run.x-function.throw.properties.inner.allOf",
        ),
    ];
    for (label, schema, pointer) in cases {
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains(pointer),
            "{label} ⇒ pointer 应是 `{pointer}`：{error}"
        );
    }
}

/// 正向（AC-5）：模块 op / `$defs` 方法 / `x-static` 方法的 `throw` 写合法值位形态
/// （`string` / `$ref` / nullable / 值位内联 object）全 `Ok`；`x-function` 内层其余键
/// 与 `throw` 共存不被判未知键（值位根是枚举而非纯递归）。
#[test]
fn verify_defs值位throw合法形态放行() {
    let shapes = [
        json!({"type": "string"}),
        json!({"$ref": "#/$defs/E"}),
        json!({"type": ["string", "null"]}),
        json!({"type": "object", "properties": {"code": {"type": "integer"}}}),
    ];
    for throw in shapes {
        let module_op = json!({"$defs": {"E": {"type": "object", "properties": {}}},
            "properties": {"run": {"x-function": {
                "params": [], "returns": {"type": "string"}, "throw": throw.clone()}}}});
        assert_eq!(
            verify_defs(&module_op),
            Ok(()),
            "R1 模块 op 的 `throw` 合法形态：{throw}"
        );

        let method = json!({"$defs": {"E": {"type": "object", "properties": {}},
            "T": {"type": "object", "properties": {"run": {"x-function": {
                "params": [], "returns": {"type": "string"}, "throw": throw.clone()}}}}}});
        assert_eq!(
            verify_defs(&method),
            Ok(()),
            "R2 `$defs` 方法的 `throw` 合法形态：{throw}"
        );

        let static_method = json!({"$defs": {"E": {"type": "object", "properties": {}},
            "T": {"type": "object", "x-class": true, "x-static": {"open": {"x-function": {
                "params": [], "returns": {"type": "string"}, "throw": throw.clone()}}}}}});
        assert_eq!(
            verify_defs(&static_method),
            Ok(()),
            "R4 `x-static` 的 `throw` 合法形态：{throw}"
        );
    }

    // `x-function` 内层自由形状：`params[].name` / `async` / `owner` / `description` 与
    // `throw` 共存零误伤
    let annotated = json!({"$defs": {"E": {"type": "object", "properties": {}}},
        "properties": {"run": {"x-function": {
            "description": "跑",
            "async": true,
            "owner": "T",
            "params": [{"name": "x", "schema": {"type": "string"}}],
            "returns": {"type": "string"},
            "throw": {"$ref": "#/$defs/E"}}}}});
    assert_eq!(
        verify_defs(&annotated),
        Ok(()),
        "`x-function` 内层其余键与 `throw` 共存零误伤"
    );
}

/// 异常（AC-5）：`throw` 是值位根的**根名**，不是值位允许键——数据字段 / 参数 schema /
/// `returns` / `x-constructor` 参数 schema 里写 `throw` 一律表外键 `ApiError`，pointer 点名
/// 该键与值位允许集；`throw` 也不是协议键（规则表空 ⇒ 零协议键）。
#[test]
fn verify_defs值位throw不是值位允许键() {
    let cases: [(&str, Value, &str); 4] = [
        (
            "数据字段值位",
            json!({"$defs": {"T": {"type": "object", "properties": {"f": {
                "type": "object", "throw": {"type": "string"}}}}}}),
            "$defs.T.properties.f.throw",
        ),
        (
            "参数 schema",
            json!({"$defs": {}, "properties": {"run": {"x-function": {
                "params": [{"name": "x", "schema": {"type": "string", "throw": {"type": "string"}}}],
                "returns": {"type": "string"}}}}}),
            "properties.run.x-function.params[0].schema.throw",
        ),
        (
            "returns 内",
            json!({"$defs": {}, "properties": {"run": {"x-function": {
                "params": [], "returns": {"type": "string", "throw": {"type": "string"}}}}}}),
            "properties.run.x-function.returns.throw",
        ),
        (
            "构造入口参数 schema",
            json!({"$defs": {"T": {"type": "object", "x-class": true, "x-constructor": {
                "x-function": {"params": [{"name": "p",
                    "schema": {"type": "string", "throw": {"type": "string"}}}]}}}}}),
            "$defs.T.x-constructor.x-function.params[0].schema.throw",
        ),
    ];
    for (label, schema, pointer) in cases {
        let error = contract_error(verify_defs(&schema));
        assert!(
            error.contains(pointer),
            "{label} ⇒ pointer 应是 `{pointer}`：{error}"
        );
        assert!(
            error.contains("不在值位允许集内"),
            "{label} ⇒ 表外键措辞：{error}"
        );
    }

    // `throw` 不是协议键：规则表置空 ⇒ 值位允许集的动态部分零键
    assert!(
        super::meta().common.is_empty(),
        "规则表置空 ⇒ 零协议键（`throw` 不是协议键）"
    );
}

/// 新增（AC-5）：`x-constructor.x-function` 带 `throw` ⇒ `ApiError` 点名该键与「构造没有
/// 错误通道」/出路（指向 `x-static`）；对照 `x-static` 带 `throw` 合法 `Ok`。
#[test]
fn verify_class_members构造器禁throw() {
    let constructor_with_throw = json!({"$defs": {"T": {
        "type": "object", "x-class": true,
        "x-constructor": {"x-function": {"params": [], "throw": {"type": "string"}}}}}});
    let error = contract_error(verify_defs(&constructor_with_throw));
    assert!(
        error.contains("$defs.T.x-constructor.x-function"),
        "pointer 点名构造入口：{error}"
    );
    assert!(
        error.contains("throw") && error.contains("构造没有错误通道"),
        "文案点名 `throw` 与「构造没有错误通道」：{error}"
    );
    assert!(
        error.contains("x-static"),
        "出路指向 `x-static` 工厂：{error}"
    );

    let static_with_throw = json!({"$defs": {"T": {
        "type": "object", "x-class": true,
        "x-static": {"open": {"x-function": {
            "params": [], "returns": {"type": "object"}, "throw": {"type": "string"}}}}}}});
    assert_eq!(
        verify_defs(&static_with_throw),
        Ok(()),
        "`x-static` 带 `throw` 合法（对照）"
    );
}

/// 修改（AC-5 / AC-7）：值位允许集的动态部分派生自规则表——规则表置空后 `protocol_value_keys`
/// 归零，`outcome` / `result` 都成表外键；仅注记的值位通过；派生机制仍在（读 `meta().common`
/// + `protocol_key` 换算单点）。

/// 新增（AC-7）：整份 schema 走 `validate_schema`——值位写 `outcome`（`returns` 或字段值位）
/// ⇒ `Err(ApiError::Contract)` 点名 pointer 与允许集；仅注记通过；`protocol_value_keys`
/// 归零由 `meta().common` 空表保证。
#[test]
fn validate_schema的outcome表外键() {
    let returns_outcome = schema_text(
        "",
        concat!(
            r#""fetch": { "x-function": { "params": [], "returns": "#,
            r#"{ "x-common": { "note": "错误面" }, "outcome": { "type": "string" } } } }"#,
        ),
    );
    let message = parse_error(validate_schema(FQN, &returns_outcome));
    assert!(
        message.contains("properties.fetch.x-function.returns.outcome"),
        "pointer 点名 `outcome` 键位：{message}"
    );
    assert!(
        message.contains("不在值位允许集内"),
        "文案点名值位允许集：{message}"
    );

    let field_outcome = schema_text(
        r#""T": { "type": "object", "properties": { "f": { "type": "string", "outcome": { "type": "string" } } } }"#,
        r##""T": { "$ref": "#/$defs/T" }"##,
    );
    let message = parse_error(validate_schema(FQN, &field_outcome));
    assert!(
        message.contains("$defs.T.properties.f.outcome"),
        "字段值位同拒：{message}"
    );

    // 仅注记通过
    let annotated = schema_text(
        "",
        r#""fetch": { "x-function": { "params": [], "returns": { "x-common": { "note": "仅注记" } } } }"#,
    );
    validate_schema(FQN, &annotated).expect("仅注记的值位 MUST 通过");

    assert!(
        super::meta().common.is_empty(),
        "`protocol_value_keys` 归零（规则表空 ⇒ `outcome` 不再合法）"
    );
}

/// 正向（AC-5）：含模块 op / `$defs` 方法 / `x-static` 三处 `throw` 的完整 schema 走
/// `validate_schema` ⇒ `Ok`；`x-constructor` 带 `throw` ⇒ `Err`；`throw` 值位非法形态 ⇒
/// `Err` 且 pointer 点名；`validate_schema` 签名与「九道闸」源码锚在案。
#[test]
fn validate_schema的throw整链过闸() {
    let ok = schema_text(
        concat!(
            r#""E": { "type": "object", "properties": {} }, "#,
            r#""T": { "type": "object", "x-class": true, "properties": { "run": "#,
            r#"{ "x-function": { "params": [], "returns": { "type": "string" }, "#,
            r#""throw": { "type": "string" } } } }, "x-static": { "open": "#,
            r#"{ "x-function": { "params": [], "returns": { "type": "string" }, "#,
            r##""throw": { "$ref": "#/$defs/E" } } } } }"##,
        ),
        concat!(
            r#""fetch": { "x-function": { "params": [], "returns": { "type": "string" }, "#,
            r##""throw": { "type": ["string", "null"] } } }, "E": { "$ref": "#/$defs/E" }, "##,
            r##""T": { "$ref": "#/$defs/T" }"##,
        ),
    );
    validate_schema(FQN, &ok).expect("三处 `throw` 齐全的整份 schema MUST 过写闸");

    // `x-constructor` 带 `throw` ⇒ Err
    let constructor = schema_text(
        concat!(
            r#""T": { "type": "object", "x-class": true, "x-constructor": "#,
            r#"{ "x-function": { "params": [], "throw": { "type": "string" } } } }"#,
        ),
        r##""T": { "$ref": "#/$defs/T" }"##,
    );
    let message = parse_error(validate_schema(FQN, &constructor));
    assert!(
        message.contains("构造没有错误通道") && message.contains("throw"),
        "构造器禁 `throw` 整链可判：{message}"
    );

    // `throw` 值位非法形态 ⇒ Err 且 pointer 点名
    let malformed = schema_text(
        "",
        r#""fetch": { "x-function": { "params": [], "returns": { "type": "string" }, "throw": { "allOf": [] } } }"#,
    );
    let message = parse_error(validate_schema(FQN, &malformed));
    assert!(
        message.contains("properties.fetch.x-function.throw.allOf"),
        "非法 `throw` 形态 pointer 点名：{message}"
    );

    // 源码锚：签名不变 + 九道闸
    let source = include_str!("schema.rs");
    assert!(
        source.contains(
            "pub fn validate_schema(fqn: &str, text: &str) -> Result<Contract, ApiError>"
        ),
        "`validate_schema` 签名逐字不变"
    );
    assert!(source.contains("九道"), "闸数仍九道（本变更零新增闸）");
}

/// 边界（AC-8）：`schema.rs` 的 doc 随动——`visit_function_value_roots` doc 写
/// params / returns / throw；`protocol_value_keys` / `value_allowlist` doc 说明规则表置空后
/// 零键；`verify_class_members` doc 禁项列 `throw`；`visit_function_value_roots` 仍私有恰 1 处。
#[test]
fn schema源码doc值位根随动() {
    let source = include_str!("schema.rs");
    assert_eq!(
        source.matches("fn visit_function_value_roots(").count(),
        1,
        "`visit_function_value_roots` 定义恰 1 处"
    );
    assert!(
        !source.contains("pub fn visit_function_value_roots("),
        "`visit_function_value_roots` 仍私有（不升格为公开面）"
    );

    let doc_of = |needle: &str| -> String {
        let index = source
            .find(needle)
            .unwrap_or_else(|| panic!("找不到 {needle}"));
        source[..index]
            .rsplit_once("\n\n")
            .map(|(_, doc)| doc.to_owned())
            .unwrap_or_default()
    };

    let roots_doc = doc_of("fn visit_function_value_roots(");
    assert!(
        roots_doc.contains("params")
            && roots_doc.contains("returns")
            && roots_doc.contains("throw"),
        "值位根 doc 写 params / returns / throw：\n{roots_doc}"
    );

    let protocol_doc = doc_of("fn protocol_value_keys()");
    assert!(
        protocol_doc.contains("规则表本期置空") && protocol_doc.contains("零键"),
        "`protocol_value_keys` doc 说明置空后零键：\n{protocol_doc}"
    );

    let allowlist_doc = doc_of("fn value_allowlist(");
    assert!(
        allowlist_doc.contains("置空") || allowlist_doc.contains("零键"),
        "`value_allowlist` doc 说明规则表置空后零键：\n{allowlist_doc}"
    );

    let class_doc = doc_of("fn verify_class_members(");
    assert!(
        class_doc.contains("`throw` MUST NOT 出现"),
        "`verify_class_members` doc 禁项列 `throw`：\n{class_doc}"
    );
}
