//! `api::naming` 的单元测试：规范名形态、语言派生、伴生名构造、映射表与写闸正反例。

use serde_json::json;

use super::contract::Contract;
use super::naming::{
    camel_case, constructor_interface, function_alias, identifier_map, is_type_symbol,
    is_value_symbol, pascal_case, protocol_trait, ts_value_ident, verify,
};

/// 正向：严格 snake_case 的值符号形态（含数字段）；下划线边界 / 大写 / 四不可 raw 词拒收。
#[test]
fn 值符号形态() {
    for valid in ["run", "set_kind", "is_2d", "utf8_decode"] {
        assert!(is_value_symbol(valid), "合法值符号：{valid}");
    }
    assert!(!is_value_symbol("r#match"), "`r#` 不属于契约规范名");
    for invalid in [
        "setKind",
        "SetKind",
        "_private",
        "trailing_",
        "double__underscore",
        "1st",
        "",
        "带 空格",
        "self",
        "Self",
        "super",
        "crate",
    ] {
        assert!(!is_value_symbol(invalid), "非法值符号：{invalid:?}");
    }
}

/// 正向：PascalCase 类型符号；`Self` 拒收（Rust 保留且不可 raw）。
#[test]
fn 类型符号形态() {
    for valid in ["T", "ElementKind", "HTTPClient", "Api2Finding"] {
        assert!(is_type_symbol(valid), "合法类型符号：{valid}");
    }
    for invalid in [
        "elementKind",
        "element_kind",
        "_T",
        "1T",
        "",
        "带 空格",
        "Self",
    ] {
        assert!(!is_type_symbol(invalid), "非法类型符号：{invalid:?}");
    }
}

/// 正向：snake → camel / Pascal；TS 保留字加 `_` 后缀，属性位不受影响（由调用方只对
/// 值位调用 [`ts_value_ident`]）。
#[test]
fn 语言派生与TS保留字() {
    assert_eq!(camel_case("element_to_string"), "elementToString");
    assert_eq!(camel_case("set_kind"), "setKind");
    assert_eq!(camel_case("kind"), "kind");
    assert_eq!(
        camel_case("ElementKind"),
        "elementKind",
        "非规范输入确定兜底"
    );
    assert_eq!(pascal_case("element_to_string"), "ElementToString");
    assert_eq!(pascal_case("to_json_pretty"), "ToJsonPretty");
    assert_eq!(pascal_case("kind"), "Kind");
    assert_eq!(ts_value_ident("new"), "new_", "TS 保留字后缀");
    assert_eq!(ts_value_ident("default"), "default_");
    assert_eq!(ts_value_ident("match"), "match", "`match` 不是 TS 保留字");
    assert_eq!(ts_value_ident("set_kind"), "setKind");
    assert_eq!(ts_value_ident("type"), "type");
}

/// 正向：三个伴生名的构造形（`<F>` / `<C>Protocol` / `<C>Constructor`）。
#[test]
fn 伴生名构造() {
    assert_eq!(function_alias("element_to_string"), "ElementToString");
    assert_eq!(protocol_trait("Widget"), "WidgetProtocol");
    assert_eq!(constructor_interface("Widget"), "WidgetConstructor");
}

/// 夹具：一份合法契约（class + function + pure type）。
fn sample_schema() -> (Contract, serde_json::Value) {
    let schema = json!({
        "$defs": {
            "Payload": {"type": "object"}
        },
        "properties": {
            "Widget": {
                "type": "object",
                "x-class": true,
                "x-constructor": {"x-function": {"params": []}},
                "properties": {
                    "kind": {"type": "string"},
                    "set_kind": {
                        "x-function": {
                            "params": [{"name": "next_kind", "schema": {"type": "string"}}]
                        }
                    }
                },
                "required": ["kind"]
            },
            "element_to_string": {"x-function": {"params": []}},
            "Payload": {"$ref": "#/$defs/Payload"}
        }
    });
    let contract = Contract::from_schema("App.Mod", "App/Mod.schema.json", &schema);
    (contract, schema)
}

/// 正向：映射表覆盖 `<F>` / `<C>Protocol` / `<C>Constructor>` / TS camel / 成员与方法。
#[test]
fn 映射表覆盖伴生名与语言标识符() {
    let (contract, _) = sample_schema();
    let identifiers = identifier_map(&contract);
    for (ident, canonical) in [
        ("element_to_string", "element_to_string"),
        ("elementToString", "element_to_string"),
        ("ElementToString", "element_to_string"),
        ("Widget", "Widget"),
        ("WidgetProtocol", "Widget"),
        ("WidgetConstructor", "Widget"),
        ("set_kind", "set_kind"),
        ("setKind", "set_kind"),
        ("Payload", "Payload"),
    ] {
        assert_eq!(
            identifiers.get(ident).map(String::as_str),
            Some(canonical),
            "`{ident}` 归到 `{canonical}`：{identifiers:?}"
        );
    }
    assert!(
        !identifiers.contains_key("HiddenProtocol"),
        "内部 class 的伴生名不进映射表"
    );
}

/// 正向：规范契约过命名闸；反例覆盖值 / 类型形态、`Self`、伴生名碰撞与 TS 实例面碰撞。
#[test]
fn 写闸正反例() {
    let (contract, schema) = sample_schema();
    verify(&contract, &schema).expect("规范契约应通过");

    let non_canonical_method = json!({
        "$defs": {},
        "properties": {
            "Widget": {
                "type": "object", "x-class": true,
                "properties": {"setKind": {"x-function": {"params": []}}}
            }
        }
    });
    let contract = Contract::from_schema("App.Mod", "App/Mod.schema.json", &non_canonical_method);
    let error = verify(&contract, &non_canonical_method).expect_err("camelCase 方法应拒收");
    assert!(
        error.message().contains("不符合规范名") && error.message().contains("方法名"),
        "错误点名族别与规范名：{}",
        error.message()
    );

    let lower_type = json!({
        "$defs": {"payload": {"type": "object"}},
        "properties": {"payload": {"$ref": "#/$defs/payload"}}
    });
    let contract = Contract::from_schema("App.Mod", "App/Mod.schema.json", &lower_type);
    let error = verify(&contract, &lower_type).expect_err("snake_case 类型应拒收");
    assert!(
        error.message().contains("类型符号") && error.message().contains("PascalCase"),
        "错误点名类型符号：{}",
        error.message()
    );

    let self_type = json!({
        "$defs": {"Self": {"type": "object"}},
        "properties": {"Self": {"$ref": "#/$defs/Self"}}
    });
    let contract = Contract::from_schema("App.Mod", "App/Mod.schema.json", &self_type);
    let error = verify(&contract, &self_type).expect_err("`Self` 应拒收");
    assert!(
        error.message().contains("Self"),
        "错误点名 `Self`：{}",
        error.message()
    );

    let alias_collision = json!({
        "$defs": {"ElementToString": {"type": "object"}},
        "properties": {"element_to_string": {"x-function": {"params": []}}}
    });
    let contract = Contract::from_schema("App.Mod", "App/Mod.schema.json", &alias_collision);
    let error = verify(&contract, &alias_collision).expect_err("`<F>` 撞内部类型名应拒收");
    assert!(
        error.message().contains("伴生名") && error.message().contains("ElementToString"),
        "错误点名伴生名与声明名：{}",
        error.message()
    );

    let companion_collision = json!({
        "$defs": {},
        "properties": {
            "Foo": {"type": "object", "x-class": true, "properties": {}},
            "foo_protocol": {"x-function": {"params": []}}
        }
    });
    let contract = Contract::from_schema("App.Mod", "App/Mod.schema.json", &companion_collision);
    let error = verify(&contract, &companion_collision).expect_err("两个伴生名相撞应拒收");
    assert!(
        error.message().contains("伴生名") && error.message().contains("FooProtocol"),
        "错误点名伴生名：{}",
        error.message()
    );

    let ts_collision = json!({
        "$defs": {},
        "properties": {
            "Widget": {
                "type": "object", "x-class": true,
                "properties": {
                    "setKind": {"type": "string"},
                    "set_kind": {"x-function": {"params": []}}
                },
                "required": ["setKind"]
            }
        }
    });
    let contract = Contract::from_schema("App.Mod", "App/Mod.schema.json", &ts_collision);
    let error = verify(&contract, &ts_collision).expect_err("method ↔ field 撞名应拒收");
    assert!(
        error.message().contains("setKind") && error.message().contains("数据字段"),
        "错误点名派生名与字段：{}",
        error.message()
    );
}
