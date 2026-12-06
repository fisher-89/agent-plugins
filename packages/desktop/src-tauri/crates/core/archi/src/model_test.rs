//! `model` 的单元测试：`Model::element` 按 FQN 取元素的全字段契约、精确匹配
//! （前缀 / 大小写 / 特殊字符一律不命中）与派生 `PartialEq` / `Eq` 语义。
//!
//! 零 mock：纯数据结构字面量直构 + 真实 `TomlParser`（`api` 两值端到端对拍）；
//! 无 IO / 无 async / 无环境依赖，不经盘。

use std::collections::BTreeMap;

use crate::dto::{ApiStatus, ElementKind, GateTier};
use crate::model::{Element, Model, Relation, SourceSpan};
use crate::parse::{SourceParser, TomlParser};

/// 解析入口（`SourceParser` 关联函数，无接收者）：本文件既有用例为纯数据结构
/// 直构，新增的解析面用例（`api` 两值端到端对拍）复用同一真实 parser，零 mock。
fn parse_with_models(source: &str) -> crate::model::ParseOutcome {
    TomlParser::parse(source)
}

/// `declaration` 之前紧邻的连续 `///` doc 行（源码锚用：窗口按整段 doc 取，不按字节数截）。
fn doc_lines_before(source: &str, declaration: &str) -> String {
    let index = source.find(declaration).expect("字段声明在场");
    // 声明行本身带缩进（结构体字段）——`find` 命中的位置落在行中，故先丢掉「声明之前
    // 那一行的残段」（只有缩进空白），否则首个候选行不以 `///` 开头，窗口会被截成空串
    let head = source[..index]
        .rsplit_once('\n')
        .map_or("", |(head, _)| head);
    let mut collected: Vec<&str> = Vec::new();
    for line in head.lines().rev() {
        if !line.trim_start().starts_with("///") {
            break;
        }
        collected.push(line);
    }
    collected.reverse();
    collected.join("\n")
}

/// 元素构造器：缺省 `module` / `off` / `declared` / 空 path / 空 docs / 无摘要 / 空 metadata。
fn element(fqn: &str) -> Element {
    Element {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        gate: GateTier::Off,
        api: ApiStatus::Declared,
        entry: None,
        path: Vec::new(),
        doc: None,
        summary: None,
        metadata: BTreeMap::new(),
        file: ".dev-team/architecture/graph/model/01-core.toml".to_owned(),
        line: 1,
    }
}

/// 三元素模型（`App` / `App.Auth` / `App.Auth.Token`），中间元素带全字段。
fn three_elements() -> Model {
    let mut auth = element("App.Auth");
    auth.kind = ElementKind::Composite;
    auth.gate = GateTier::Strict;
    auth.path = vec!["./src/auth/".to_owned(), "./src/token/".to_owned()];
    auth.doc = Some("./src/auth/README.md".to_owned());
    auth.summary = Some("认证域".to_owned());
    auth.metadata = BTreeMap::from([
        ("owner".to_owned(), "core".to_owned()),
        ("tier".to_owned(), "1".to_owned()),
    ]);
    auth.line = 7;
    Model {
        elements: vec![element("App"), auth, element("App.Auth.Token")],
        relations: Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// 正向：全字段相等 + 命中与声明序无关
// ---------------------------------------------------------------------------

/// 正向：三元素模型查 `App.Auth` → `Some`，九个字段逐字段等于构造值。
#[test]
fn element按fqn取元素且九字段逐项相等() {
    let model = three_elements();
    let found = model.element("App.Auth").expect("App.Auth 应命中");
    assert_eq!(found.fqn, "App.Auth");
    assert_eq!(found.kind, ElementKind::Composite);
    assert_eq!(found.gate, GateTier::Strict);
    assert_eq!(
        found.path,
        vec!["./src/auth/".to_owned(), "./src/token/".to_owned()],
        "path 逐项保留（不归一、不折叠）"
    );
    assert_eq!(found.doc.as_deref(), Some("./src/auth/README.md"));
    assert_eq!(found.summary.as_deref(), Some("认证域"));
    assert_eq!(found.metadata.len(), 2, "metadata 多键逐项保留");
    assert_eq!(
        found.metadata.get("owner").map(String::as_str),
        Some("core")
    );
    assert_eq!(
        found.file, ".dev-team/architecture/graph/model/01-core.toml",
        "声明文件逐字"
    );
    assert_eq!(found.line, 7, "声明行逐字");
}

/// 正向：命中与声明序无关——首个 / 中间 / 末个元素均命中。
#[test]
fn element命中与声明序无关_首中末三位置() {
    let model = three_elements();
    for (index, fqn) in ["App", "App.Auth", "App.Auth.Token"]
        .into_iter()
        .enumerate()
    {
        let found = model
            .element(fqn)
            .unwrap_or_else(|| panic!("第 {index} 位置的 {fqn} 应命中"));
        assert_eq!(found.fqn, fqn, "命中的元素 FQN 逐字");
    }
}

// ---------------------------------------------------------------------------
// 异常 / 边界：精确匹配面
// ---------------------------------------------------------------------------

/// 异常：空模型任意 FQN → `None`，不 panic。
#[test]
fn element空模型任意fqn返回none() {
    let model = Model::empty();
    assert!(model.elements.is_empty());
    for fqn in ["", "App", "App.Auth"] {
        assert!(
            model.element(fqn).is_none(),
            "空模型不应命中 {fqn:?}（不 panic）"
        );
    }
}

/// 边界：FQN 精确匹配——空串 / 前缀 / 超长路径 / 大小写不同均 `None`。
#[test]
fn element仅精确匹配_前缀与超长与大小写均不命中() {
    let model = three_elements();
    // 注：「App」在 fixture 中本身就是元素（顶层），故前缀样本取「App.Aut」——
    // 精确匹配语义以「非完整 FQN 不命中」为判据
    let misses = [
        "",
        "App.Aut",
        "App.Auth.",
        "App.Auth.Token.Extra",
        "app.auth",
        "App.Auth ",
        " App.Auth",
    ];
    for fqn in misses {
        assert!(
            model.element(fqn).is_none(),
            "{fqn:?} 不应命中（精确匹配，不做前缀 / 大小写 / 空白归一）"
        );
    }
    // 对照臂：精确串仍命中
    assert!(model.element("App.Auth").is_some(), "精确串仍命中");
}

/// 边界：`str` 特殊形态——超长（>1000 chars） / 含 `\n` / 含 `\0` / emoji → `None`
/// 且不 panic。
#[test]
fn element特殊字符fqn均不命中且不panic() {
    let model = three_elements();
    let long = "A".repeat(1200);
    let exotic = [
        long.clone(),
        "App\n.Auth".to_owned(),
        "App.Auth\0".to_owned(),
        "App.🚀Auth".to_owned(),
        "🚀".to_owned(),
    ];
    for fqn in &exotic {
        assert!(model.element(fqn).is_none(), "特殊字符 FQN 不命中: {fqn:?}");
    }
    // 同时确认特殊字符元素本身可被精确命中（查找语义不排斥特殊字符）
    let mut special = element("App.🚀Auth");
    special.summary = Some("emoji 元素".to_owned());
    let model = Model {
        elements: vec![special],
        relations: Vec::new(),
    };
    assert!(
        model.element("App.🚀Auth").is_some(),
        "特殊字符 FQN 精确命中"
    );
}

/// 边界：500 元素模型查末个元素 → `Some`（线性扫描不因规模改变语义）。
#[test]
fn element五百元素模型命中末个元素() {
    let elements: Vec<Element> = (0..500)
        .map(|index| element(&format!("App.Mod{index:03}")))
        .collect();
    let model = Model {
        elements,
        relations: Vec::new(),
    };
    let found = model.element("App.Mod499").expect("末个元素应命中");
    assert_eq!(found.fqn, "App.Mod499");
    assert!(model.element("App.Mod500").is_none(), "末个之后不命中");
}

// ---------------------------------------------------------------------------
// 派生语义（`PartialEq` / `Eq`）
// ---------------------------------------------------------------------------

/// 边界：同内容两 `Model` 相等；仅 `file` 或 `line` 不同即不等；`metadata: {}`
/// 与缺省同值相等；`Relation.span == None` 占位可比较。
#[test]
fn 派生相等语义_文件行参与比较与空表同值() {
    // 同内容相等
    assert_eq!(three_elements(), three_elements(), "同内容两模型相等");

    // 仅 file 不同即不等
    let mut moved = three_elements();
    moved.elements[1].file = ".dev-team/architecture/graph/model/02-auth.toml".to_owned();
    assert_ne!(moved, three_elements(), "仅 file 不同即不等");

    // 仅 line 不同即不等
    let mut shifted = three_elements();
    shifted.elements[1].line = 8;
    assert_ne!(shifted, three_elements(), "仅 line 不同即不等");

    // metadata: {} 与缺省同值相等
    let mut empty_metadata = element("App");
    empty_metadata.metadata = BTreeMap::new();
    assert_eq!(empty_metadata, element("App"), "空 metadata 与缺省同值");

    // Relation.span == None 占位可比较
    let without_span = Relation {
        from: "App.Auth".to_owned(),
        to: "App".to_owned(),
        description: None,
        apis: Vec::new(),
        types: Vec::new(),
        file: ".dev-team/architecture/graph/model/01-core.toml".to_owned(),
        line: 12,
        span: None,
    };
    assert_eq!(
        without_span,
        Relation {
            from: "App.Auth".to_owned(),
            to: "App".to_owned(),
            description: None,
            apis: Vec::new(),
            types: Vec::new(),
            file: ".dev-team/architecture/graph/model/01-core.toml".to_owned(),
            line: 12,
            span: None,
        },
        "span 占位 None 可比较相等"
    );
    assert_ne!(
        without_span,
        Relation {
            from: "App.Auth".to_owned(),
            to: "App".to_owned(),
            description: None,
            apis: Vec::new(),
            types: Vec::new(),
            file: ".dev-team/architecture/graph/model/01-core.toml".to_owned(),
            line: 12,
            span: Some(SourceSpan { start: 10, end: 20 }),
        },
        "span 在场与缺席不等"
    );
}

// ===========================================================================
// `Element.api`（`module-api-contract-format` / AC-10 / AC-16）
//
// 契约状态指针：缺省 `declared`（模型未写该键即承诺有契约）；协议正文 MUST NOT 进模型
// ——签名 / 导出符号 / 接口定义写在架构域 `api` 目录的契约资产里。
//
// 本文件是纯数据结构测试（零 IO）：解析面的缺省 / 线形 / 非法值归 `parse/toml_test.rs`。
// ===========================================================================

/// 正向（AC-10）：`Element` 的 `api` 字段缺省值由构造器给出 `Declared`，两态逐值
/// 相等（`Eq` 可比较），且与其余十字段互不干扰。
#[test]
fn element_api两态与其余字段独立() {
    let declared = element("App.Auth");
    assert_eq!(
        declared.api,
        ApiStatus::Declared,
        "缺省 declared（承诺有契约）"
    );

    let mut blank = declared.clone();
    blank.api = ApiStatus::None;
    assert_eq!(blank.api, ApiStatus::None, "none 态可写");
    assert_ne!(blank, declared, "两态不等（Eq 可比较）");
    // 除 api 外全部字段相等（字段面正交）
    assert_eq!(blank.fqn, declared.fqn);
    assert_eq!(blank.kind, declared.kind);
    assert_eq!(blank.gate, declared.gate);
    assert_eq!(blank.path, declared.path);
    assert_eq!(blank.doc, declared.doc);
    assert_eq!(blank.summary, declared.summary);
    assert_eq!(blank.metadata, declared.metadata);
    assert_eq!(blank.file, declared.file);
    assert_eq!(blank.line, declared.line);

    // 值域封闭：两臂穷尽 match，无 `_` 兜底臂
    let words: Vec<&str> = ApiStatus::ALL
        .iter()
        .map(|status| match status {
            ApiStatus::Declared => "declared",
            ApiStatus::None => "none",
        })
        .collect();
    assert_eq!(words, vec!["declared", "none"], "二值穷尽");
}

/// 边界（AC-10 / AC-16）：`metadata` **不**承载 `api`（同名字符串键与字段互不影响）；
/// `path` 原文写法逐字保留（`./` 前缀 + 尾 `/` 不归一）。
#[test]
fn element_api与metadata路径互不干扰() {
    let mut subject = element("App.Auth");
    subject.path = vec!["./src/auth/".to_owned()];
    subject.metadata.insert("api".to_owned(), "non".to_owned());

    assert_eq!(
        subject.api,
        ApiStatus::Declared,
        "metadata 的同名键不改变 Element.api（职责边界）"
    );
    assert_eq!(
        subject.metadata.get("api").map(String::as_str),
        Some("non"),
        "metadata 原样承载该键（不当状态指针）"
    );
    assert_eq!(
        subject.path,
        vec!["./src/auth/".to_owned()],
        "path 原文写法逐字保留"
    );
}

/// 边界（AC-17）：`model.rs` 上不存在任何签名 / `$defs` / operations 类字段（源码自证）
/// ——`api` 只承载二值，协议正文不进模型。
#[test]
fn element_api协议正文不进模型() {
    let source = include_str!("model.rs");
    for forbidden in ["defs", "signature", "operations", "api_op", "api-types"] {
        assert!(
            !source.contains(forbidden),
            "模型面 MUST NOT 承载协议正文（出现 `{forbidden}`）"
        );
    }
    assert!(
        source.contains("api: ApiStatus"),
        "api 字段类型为封闭二值 ApiStatus"
    );
    assert!(
        source.contains("协议正文 MUST NOT 进模型"),
        "doc 明示协议正文不进模型"
    );
}

/// 边界（AC-10）：300 元素（各带 `api` 值）→ 逐元素字段可读、`Eq` 比较不 panic。
#[test]
fn element_api大模型逐元素可读() {
    let mut model = Model::empty();
    for index in 0..300 {
        let mut item = element(&format!("App.E{index:03}"));
        item.api = if index % 2 == 0 {
            ApiStatus::Declared
        } else {
            ApiStatus::None
        };
        model.elements.push(item);
    }
    assert_eq!(model.elements.len(), 300, "300 元素全部可读");

    let mut declared = 0;
    let mut blank = 0;
    for item in &model.elements {
        match item.api {
            ApiStatus::Declared => declared += 1,
            ApiStatus::None => blank += 1,
        }
        assert_eq!(item.clone(), item.clone(), "Eq 自反不 panic");
        assert!(!item.api.as_str().is_empty(), "线词非空");
    }
    assert_eq!(declared, 150, "declared 半量");
    assert_eq!(blank, 150, "none 半量");
}

// ===========================================================================
// `Element` 字段面（AC-1 / AC-6）
//
// `Element` 字段数 = 11（`api` 与 `entry` 已进场，`docs` 改名 `doc` 后不再是数组）。
// 字段数以源码自证（`pub struct Element { … }` 块内的 `pub ` 行数）表达：结构体字段
// 面无 serde 反射可得，`include_str!` 自证是唯一零新增依赖的机械判据。
// ===========================================================================

/// 边界（AC-1 / AC-6）：`Element` 字段面恰 11 项（`fqn` / `kind` / `gate` / `api` /
/// `entry` / `path` / `doc` / `summary` / `metadata` / `file` / `line`），`docs` 不在清单
/// 内；`doc` 是单值可选指针（与 `entry` 同型）。
#[test]
fn element字段数恰十一个且两个指针各一处() {
    let source = include_str!("model.rs");
    let block_start = source
        .find("pub struct Element {")
        .expect("model.rs 内应有 `pub struct Element {`");
    let block = &source[block_start..];
    let block_end = block.find("\n}").expect("结构体块应以独立 `}` 行收尾");
    let body = &block[..block_end];

    let fields: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("pub ") && line.ends_with(','))
        .collect();
    assert_eq!(
        fields.len(),
        11,
        "Element 字段数 = 11（`api` / `entry` / `doc` 三个指针位），实际 {fields:?}"
    );
    for expected in [
        "fqn", "kind", "gate", "api", "entry", "path", "doc", "summary", "metadata", "file", "line",
    ] {
        assert!(
            fields.iter().any(|field| field.contains(expected)),
            "字段面应含 {expected}: {fields:?}"
        );
    }
    assert!(
        body.contains("pub api: ApiStatus"),
        "api 字段类型为封闭二值 ApiStatus"
    );
    assert_eq!(
        fields
            .iter()
            .filter(|field| field.contains("api: ApiStatus"))
            .count(),
        1,
        "`api` 字段只此一处（MUST NOT 顺手扩面）"
    );
    assert_eq!(
        fields
            .iter()
            .filter(|field| field.contains("entry: Option<String>"))
            .count(),
        1,
        "`entry` 是单值可选指针（MUST NOT 顺手扩面为数组）"
    );

    // 源码序：`entry` 插在 `api` 之后、`path` 之前（两指针相邻，`path` 仍紧随其后）
    let position_of = |needle: &str| {
        fields
            .iter()
            .position(|field| field.contains(needle))
            .unwrap_or_else(|| panic!("字段面缺 {needle}"))
    };
    assert!(
        position_of("api: ApiStatus") < position_of("entry: Option<String>"),
        "`entry` 在 `api` 之后：{fields:?}"
    );
    assert!(
        position_of("entry: Option<String>") < position_of("path: Vec<String>"),
        "`entry` 在 `path` 之前：{fields:?}"
    );
    assert_eq!(
        fields
            .iter()
            .filter(|field| field.contains("doc: Option<String>"))
            .count(),
        1,
        "`doc` 是单值可选指针（MUST NOT 退回数组形态）"
    );
    assert!(
        !fields.iter().any(|field| field.contains("docs")),
        "旧的多值文档字段不在字段面：{fields:?}"
    );
}

// ===========================================================================
// `Element.entry`：缺省 `None` / 显式值逐字保留 / 与 `api` `path` 正交 /
// 派生相等语义参与（单值实现入口指针）
// ===========================================================================

/// 正向（AC-6 字段面）：省略键 → `None`；显式值逐字保留（`./` 前导不剥——归一归
/// `api::paths`，模型层零归一）。
#[test]
fn element_entry缺省与显式逐字保留() {
    let omitted = parse_with_models(
        "[element.\"App.Auth\"]
kind = \"composite\"
gate = \"warn\"
path = [\"src/auth/\"]
",
    );
    assert!(
        omitted.diagnostics.is_empty(),
        "健康源零诊断：{:?}",
        omitted.diagnostics
    );
    let auth = omitted.model.element("App.Auth").expect("元素在案");
    assert_eq!(auth.entry, None, "缺省读作 `None`（不是空串）");

    for raw in ["./src/auth/token.ts", "src/auth/token.ts"] {
        let source = format!(
            "[element.\"App.Auth\"]
kind = \"composite\"
gate = \"warn\"
             entry = \"{raw}\"
path = [\"src/auth/\"]
"
        );
        let outcome = parse_with_models(&source);
        assert!(
            outcome.diagnostics.is_empty(),
            "健康源零诊断：{:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.model.element("App.Auth").expect("元素在案").entry,
            Some(raw.to_owned()),
            "显式值逐字保留（模型层零归一）：{raw:?}"
        );
    }
}

/// 边界（正交四组合）：`entry` 有值 ↔ 缺省，`api = none` ↔ `declared` 四组合逐项可读，
/// 两指针互不吞并。
#[test]
fn element_entry与api四组合正交() {
    let cases = [
        ("declared", None),
        ("declared", Some("src/a/lib.rs")),
        ("none", None),
        ("none", Some("src/a/main.rs")),
    ];
    for (api, entry) in cases {
        let entry_line = entry
            .map(|value| {
                format!(
                    "entry = \"{value}\"
"
                )
            })
            .unwrap_or_default();
        let source = format!(
            "[element.\"App.Core.X\"]
kind = \"module\"
gate = \"warn\"
             api = \"{api}\"
{entry_line}path = [\"src/a/\"]
"
        );
        let outcome = parse_with_models(&source);
        assert!(
            outcome.diagnostics.is_empty(),
            "健康源零诊断（{api} / {entry:?}）：{:?}",
            outcome.diagnostics
        );
        let element = outcome.model.element("App.Core.X").expect("元素在案");
        assert_eq!(
            element.api,
            if api == "none" {
                ApiStatus::None
            } else {
                ApiStatus::Declared
            },
            "`api` 逐值可读（{api} / {entry:?}）"
        );
        assert_eq!(element.entry, entry.map(str::to_owned), "`entry` 逐值可读");
    }
}

/// 异常（派生相等语义）：两元素仅 `entry` 不同 → 不相等；`Model::element` 的 FQN 查表
/// 不受影响（相等语义只影响整模型对拍，不参与身份判据）。
#[test]
fn element_entry参与派生相等语义() {
    let plain = element("App.Auth");
    let mut declared = element("App.Auth");
    declared.entry = Some("src/auth/src/lib.rs".to_owned());
    assert_ne!(plain, declared, "仅 `entry` 不同即不相等（PartialEq 参与）");

    let mut same = plain.clone();
    same.entry = Some("src/auth/src/lib.rs".to_owned());
    assert_eq!(same, declared, "同 `entry` 值相等");

    let model = Model {
        elements: vec![element("App"), declared.clone()],
        relations: Vec::new(),
    };
    assert_eq!(
        model.element("App.Auth").map(|element| &element.entry),
        Some(&Some("src/auth/src/lib.rs".to_owned())),
        "`Model::element` 按 FQN 查表，不受相等语义影响"
    );
}

// ===========================================================================
// `Element.api` 显式两值（AC-10 正向补面）
//
// 既有 `element_api两态与其余字段独立` 用直构字面量表达；本组补「解析面 → 模型面」
// 的端到端两值对拍，并断言省略 `gate` / `path` / `docs` / `summary` 的零值缺省不因
// 新增字段而变（AC-16 既有字段面零变化）。
// ===========================================================================

/// 正向（AC-10）：`api = "declared"` / `api = "none"` 两态经解析进入模型面，逐值相等；
/// 省略键即缺省 `Declared`。
#[test]
fn element_api两值经解析面逐值相等() {
    for (fragment, expected) in [
        ("api = \"declared\"\n", ApiStatus::Declared),
        ("api = \"none\"\n", ApiStatus::None),
        ("", ApiStatus::Declared),
    ] {
        let outcome = parse_with_models(&format!(
            "[element.\"App.Auth\"]\nkind = \"composite\"\n{fragment}"
        ));
        assert!(
            outcome.diagnostics.is_empty(),
            "合法源零诊断（{fragment:?}）: {:?}",
            outcome.diagnostics
        );
        let found = outcome.model.element("App.Auth").expect("元素在案");
        assert_eq!(found.api, expected, "api 值逐值相等（{fragment:?}）");
        assert_eq!(found.kind, ElementKind::Composite, "kind 逐值相等");
        assert_eq!(found.gate, GateTier::Off, "省略 gate 即缺省 off");
        assert!(found.path.is_empty(), "省略 path 即空数组");
        assert_eq!(found.doc, None, "省略 doc 即 None");
        assert_eq!(found.summary, None, "省略 summary 即 None");
    }
}

/// 正向（AC-16）：`path` 原文写法逐字保留（`./` 前缀 + 尾 `/` 不归一），且与 `api`
/// 字段正交——新增字段不改变既有键的解析结果。
#[test]
fn element_path原文在api字段新增后逐字保留() {
    let outcome = parse_with_models(
        "[element.\"App.Auth\"]\n\
         kind = \"composite\"\n\
         api = \"none\"\n\
         path = [\"./src/auth/\", \"src/token\"]\n\
         doc = \"./src/auth/README.md\"\n",
    );
    assert!(
        outcome.diagnostics.is_empty(),
        "合法源零诊断: {:?}",
        outcome.diagnostics
    );
    let found = outcome.model.element("App.Auth").expect("元素在案");
    assert_eq!(
        found.path,
        vec!["./src/auth/".to_owned(), "src/token".to_owned()],
        "path 原文写法逐字保留（不归一）"
    );
    assert_eq!(
        found.doc.as_deref(),
        Some("./src/auth/README.md"),
        "doc 原文写法逐字保留"
    );
    assert_eq!(found.api, ApiStatus::None, "api 与 path 正交");
}

/// 边界（AC-10）：`metadata` 与 `api` 同名字符串键 —— 解析面**不报错**、`Element.api`
/// 仍为缺省 `Declared`（`metadata` 是自由字符串表），该键原样停留在 metadata。
#[test]
fn element_api不被metadata同名键改变() {
    let outcome = parse_with_models(
        "[element.\"App\"]\n\
         kind = \"package\"\n\
         metadata = { api = \"non\" }\n",
    );
    assert!(
        outcome.diagnostics.is_empty(),
        "metadata 内同名键零校验零诊断: {:?}",
        outcome.diagnostics
    );
    let found = outcome.model.element("App").expect("元素在案");
    assert_eq!(
        found.api,
        ApiStatus::Declared,
        "metadata 的同名键不改变 Element.api（想留白须写顶层 api = \"none\"）"
    );
    assert_eq!(
        found.metadata.get("api").map(String::as_str),
        Some("non"),
        "该键原样停在 metadata（静默无效的在案反例）"
    );
}

// ===========================================================================
// `Element.api` / `Element.doc`（接口承诺开关 / 零判据读者的约定）
//
// 字段面只承载原文：形态判据（repo 相对 / 越根拒绝）归 `api::paths`，模型层零归一、
// 零校验、零交叉判定。`api` 是**接口承诺开关**（`declared` = 断言应有一份
// `<叶段>.schema.json`，`none` = 显式无接口面），它**不再兼任入口文档载体的开关**——
// 文档的落点恒为派生的 `<叶段>.md`。`doc` 是约定（只有 `api = none` 会写）且**零判据读者**，
// 矛盾不在本层拒绝。
// ===========================================================================

/// 正向（AC-9 / C9）：两字段的文档注释换面——`api` 含「接口承诺」且显式否认旧「入口文档
/// 载体的开关」语义；`doc` 含「约定」与「零判据读者」且保留「单值、repo 相对 POSIX」的形态
/// 口径。注释只改述语义，零新增判据。
#[test]
fn element字段注释语义随三资产改写() {
    let source = include_str!("model.rs");
    assert!(
        source.contains("接口承诺开关"),
        "`api` 字段 = 接口承诺开关（不再是文档载体开关）"
    );
    assert!(
        source.contains("不再兼任入口文档载体"),
        "显式否认旧的兼任语义：{source}"
    );
    assert!(
        !source.contains("`api` 是「入口文档载体"),
        "旧的肯定式断言零残留"
    );
    assert!(
        source.contains("约定，非机械判据"),
        "`doc` 字段 = 约定（非机械判据）"
    );
    assert!(source.contains("零判据读者"), "`doc` 的读者面为零");
    assert!(
        source.contains("单值、repo 相对 POSIX"),
        "`doc` 的形态口径（单值 / repo 相对 POSIX）保留"
    );
    assert!(
        source.contains("`declared` = 断言本模块应有一份"),
        "`api` 的两值语义照原样写在字段文档里"
    );
}

/// 正向：缺省构造 `doc: None`；显式 `Some("./src/auth/README.md")` 逐字保留（前导 `./`
/// 不剥离，归一归 `api::paths`）。
#[test]
fn element_doc缺省none与显式原文逐字保留() {
    let default = element("App.Auth");
    assert_eq!(default.doc, None, "缺省即 `None`（不是空串）");

    let mut explicit = element("App.Auth");
    explicit.doc = Some("./src/auth/README.md".to_owned());
    assert_eq!(
        explicit.doc.as_deref(),
        Some("./src/auth/README.md"),
        "模型层零归一：前导 `./` 逐字保留"
    );
    assert_ne!(explicit.doc, default.doc, "缺省与显式两态可区分");
}

/// 异常：`model.rs` 内旧的多值文档词汇零残留（本文件射程内自证）——`docs` 标识符、
/// 文档关联三类型与警告类型全部离场，且零「显式文档路径数组」类散文。
#[test]
fn element_doc旧多值词汇零残留() {
    let source = include_str!("model.rs");
    assert!(
        !source.contains("docs"),
        "`model.rs` 内 `docs` 标识符零命中（字段面与散文同步换面）"
    );
    for retired in ["DocKind", "DocSource", "DocRef", "WarningKind"] {
        assert!(!source.contains(retired), "退役文档词汇零命中：{retired}");
    }
    for prose in ["显式文档路径", "关联文档"] {
        assert!(!source.contains(prose), "旧 doc 散文零残留：{prose}");
    }
    assert!(
        source.contains("pub doc: Option<String>"),
        "`doc` 是单值可选字段"
    );
}

/// 边界：空串 / 超长值 / 含 `\n` 与 emoji 的路径串在模型层原样保留（形态判据不在本层）；
/// `None` 与 `Some("")` 是两个可区分状态。
#[test]
fn element_doc边界值原样保留() {
    let long = format!("guides/{}.md", "a".repeat(1200));
    let cases = [
        String::new(),
        long.clone(),
        "docs/a\nb.md".to_owned(),
        "文档/入口🚀.md".to_owned(),
    ];
    for raw in cases {
        let mut subject = element("App.Auth");
        subject.doc = Some(raw.clone());
        assert_eq!(
            subject.doc.as_deref(),
            Some(raw.as_str()),
            "模型层零校验零清洗：{raw:?}"
        );
    }

    let mut empty = element("App.Auth");
    empty.doc = Some(String::new());
    assert_ne!(empty, element("App.Auth"), "`Some(\"\")` 与 `None` 可区分");
    assert_eq!(empty.doc.as_deref(), Some(""), "空串逐字保留");
}

/// 正向：`api` 两态与 `doc` 的两组合法组合（`declared` + `None` / `none` + `Some`）
/// 均被模型层接受，且 `Model::element` 的查找结果与 `doc` 值无关。
#[test]
fn element_api开关语义_两组合法与查找无关() {
    let mut declared = element("App.Auth");
    declared.doc = None;
    assert_eq!(declared.api, ApiStatus::Declared, "declared + 无 doc 合法");

    let mut blank = element("App.Auth");
    blank.api = ApiStatus::None;
    blank.doc = Some("./src/auth/README.md".to_owned());
    assert_eq!(blank.api, ApiStatus::None, "none + doc 合法");

    for subject in [declared, blank] {
        let model = Model {
            elements: vec![subject.clone()],
            relations: Vec::new(),
        };
        let found = model.element("App.Auth").expect("FQN 命中");
        assert_eq!(found.doc, subject.doc, "查找结果原样带回 `doc`");
        assert_eq!(found.api, subject.api, "查找不改变 `api`");
    }
}

/// 异常：`declared` + `doc = Some(…)` 的矛盾组合也被模型层接受——既不静默拒绝，也不
/// 清零（矛盾由 `api::check` 报 `apiUnexpected`，模型层 MUST NOT 抢先改写）。
#[test]
fn element_api开关语义_矛盾组合模型层不拒绝不清零() {
    let mut contradictory = element("App.Auth");
    contradictory.api = ApiStatus::Declared;
    contradictory.doc = Some("./src/auth/README.md".to_owned());

    assert_eq!(
        contradictory.doc.as_deref(),
        Some("./src/auth/README.md"),
        "模型层不清零（否则判据面无法复述原文）"
    );
    assert_eq!(contradictory.api, ApiStatus::Declared, "模型层不改写 `api`");
    assert_eq!(
        contradictory.clone(),
        contradictory,
        "矛盾组合仍是可构造、可比较的合法值"
    );
}

/// 边界：`api = none` + `doc = None` 合法（留白无入口文档是合法态）；`path` 空 + `doc`
/// 非空合法（载体派生不依赖 `path`）。
#[test]
fn element_api开关语义_两种合法边界态() {
    let mut blank = element("App.Auth");
    blank.api = ApiStatus::None;
    assert_eq!(blank.doc, None, "留白无入口文档是合法态");

    let mut pathless = element("App");
    pathless.doc = Some("guides/entry.md".to_owned());
    assert!(pathless.path.is_empty(), "path 为空");
    assert!(
        pathless.doc.is_some(),
        "载体派生只读 `api` / `doc` / `fqn`，与 `path` 无关"
    );
}

/// 辅助：`path` 显式传入的元素（本节的 `path` 空 / 非空对照臂）。
#[test]
fn element_doc与path正交() {
    let mut subject = element("App.Auth");
    subject.path = vec!["./src/auth/".to_owned()];
    subject.doc = Some("guides/auth.md".to_owned());
    assert_eq!(
        subject.path,
        vec!["./src/auth/".to_owned()],
        "path 原文逐字保留"
    );
    assert_eq!(
        subject.doc.as_deref(),
        Some("guides/auth.md"),
        "doc 原文逐字保留"
    );
}

// ===========================================================================
// `Relation.apis`（`relation-api-dependency-check` / AC-3 / D3）
//
// 模型层只承载原文：去重 / 排序 / 大小写归一全在判定侧 `drift::api_buckets`，故直构
// 含重复名 / 乱序名都原样保留（本文件零值面校验，那是 `parse/toml` 的面）。
// ===========================================================================

/// 关系构造器（`apis` 显式传入；其余字段固定）。
fn relation(from: &str, to: &str, apis: &[&str]) -> Relation {
    Relation {
        from: from.to_owned(),
        to: to.to_owned(),
        description: None,
        apis: apis.iter().map(|name| (*name).to_owned()).collect(),
        types: Vec::new(),
        file: ".dev-team/architecture/graph/model/01-core.toml".to_owned(),
        line: 12,
        span: Some(SourceSpan { start: 10, end: 20 }),
    }
}

/// 正向：直构两名字 → 逐字段可读，序 = 声明序（零归一）。
#[test]
fn relation_apis按声明序可读() {
    let subject = relation("App.Auth", "App.Billing", &["B", "A"]);
    assert_eq!(
        subject.apis,
        vec!["B".to_owned(), "A".to_owned()],
        "模型层零排序、零去重（原文序）"
    );
    assert_eq!(subject.from, "App.Auth", "其余六字段不受影响");
    assert_eq!(subject.to, "App.Billing");
    assert_eq!(subject.description, None);
    assert_eq!(subject.line, 12);
    assert!(subject.span.is_some(), "span 仍为可选占位");
}

/// 边界：`apis: Vec::new()`（= 省略）→ 空向量且其余六字段零变化。
#[test]
fn relation_apis空即未声明() {
    let subject = relation("App.Auth", "App.Billing", &[]);
    assert!(subject.apis.is_empty(), "空 = 不声明 API 粒度");
    assert_eq!(
        subject.file,
        ".dev-team/architecture/graph/model/01-core.toml"
    );
    assert_eq!(subject.line, 12);
}

/// 边界：直构含重复名（绕过 parse 值面）→ 原样保留（归一在 `drift::api_buckets`）。
#[test]
fn relation_apis重复名模型层不去重() {
    let subject = relation("App.Auth", "App.Billing", &["A", "A"]);
    assert_eq!(
        subject.apis,
        vec!["A".to_owned(), "A".to_owned()],
        "模型层零去重"
    );
}

/// 异常：同其余字段、仅 `apis` 不同 → `!=`（结构比较语义随字段扩展）；六字段全等
/// → `==`。
#[test]
fn relation_apis参与结构比较() {
    let base = relation("App.Auth", "App.Billing", &["A"]);
    assert_eq!(
        base,
        relation("App.Auth", "App.Billing", &["A"]),
        "全等 ⇒ =="
    );
    assert_ne!(
        base,
        relation("App.Auth", "App.Billing", &["A", "B"]),
        "仅 apis 不同 ⇒ !="
    );
    assert_ne!(
        base,
        relation("App.Auth", "App.Billing", &[]),
        "apis 清空同样不等"
    );
}

/// 组合：`TomlParser::parse` 产物与本文件直构产物逐字段相等（`file` 留空、`line` =
/// `from` 键行、`span` 由 span 换算）。
#[test]
fn relation_apis解析产物与直构一致() {
    let source = "[[relation]]\nfrom = \"App.Auth\"\nto = \"App.Billing\"\napis = [\"A\", \"B\"]\n";
    let outcome = parse_with_models(source);
    assert!(outcome.diagnostics.is_empty(), "健康源零诊断");
    let parsed = &outcome.model.relations[0];
    let mut expected = relation("App.Auth", "App.Billing", &["A", "B"]);
    expected.file = String::new();
    expected.line = 2;
    assert_eq!(parsed.from, expected.from);
    assert_eq!(parsed.to, expected.to);
    assert_eq!(parsed.description, expected.description);
    assert_eq!(parsed.apis, expected.apis, "apis 与源文本同值");
    assert_eq!(parsed.file, expected.file, "file 由聚合层回填");
    assert_eq!(parsed.line, expected.line, "line = from 键行");
    assert!(parsed.span.is_some(), "span 由解析 span 换算");
}

/// 正向：`Model::element` 命中 / 未命中两态与 `Model::empty()` 语义不变（扩展字段不
/// 改查找面）。
#[test]
fn relation扩展字段不改查找面() {
    let mut model = three_elements();
    model.relations = vec![relation("App.Auth", "App", &["A", "B"])];
    assert!(model.element("App.Auth").is_some(), "命中");
    assert!(model.element("app.auth").is_none(), "大小写不同即不命中");
    assert!(Model::empty().element("App").is_none(), "空模型零命中");
    assert_eq!(model.relations.len(), 1, "关系面不受查找影响");
}

/// 异常：`apis` 为 `Vec::new()` 而其余字段任意 → 结构比较零 panic、诊断面零变化。
#[test]
fn relation_apis空向量结构比较零panic() {
    let mut model = Model::empty();
    model.relations = vec![relation("App.Auth", "App.Billing", &[])];
    let outcome = parse_with_models("[[relation]]\nfrom = \"A\"\nto = \"B\"\n");
    assert!(outcome.diagnostics.is_empty(), "缺省 apis 零诊断");
    assert_eq!(model.relations[0].apis, outcome.model.relations[0].apis);
}

// ===========================================================================
// 字段 doc 换面（三态 / 覆盖范围）：字段与类型零变化
// ===========================================================================

/// 边界（源码锚）：`Element.entry` 的 doc 含「三态」与 `"none"` 两要素、`Element.path` 的
/// doc 含「覆盖范围」；两字段声明行逐字不变（本变更只改 doc，零类型变化）。
#[test]
fn 元素入口与范围字段doc换面且类型零变化() {
    let source = include_str!("model.rs");
    let entry_doc = doc_lines_before(source, "pub entry: Option<String>");
    assert!(
        entry_doc.contains("三态"),
        "`entry` 的 doc 含「三态」：{entry_doc}"
    );
    assert!(
        entry_doc.contains("\"none\""),
        "`entry` 的 doc 含第二态字面量：{entry_doc}"
    );

    let path_doc = doc_lines_before(source, "pub path: Vec<String>");
    assert!(
        path_doc.contains("覆盖范围"),
        "`path` 的 doc 含「覆盖范围」：{path_doc}"
    );

    assert_eq!(
        source.matches("pub entry: Option<String>").count(),
        1,
        "`entry` 仍是单值可选字段"
    );
    assert_eq!(
        source.matches("pub path: Vec<String>").count(),
        1,
        "`path` 仍是多值清单"
    );
}

// ---------------------------------------------------------------------------
// 入口三态与覆盖范围的模型层事实（`entry` 零归一、`path` 原文序）
// ---------------------------------------------------------------------------

/// 正常 / 边界（三态第二态与范围容器）：`entry = "none"` 逐字为 `Some("none")`（模型层不
/// 解释「明说无入口」的语义）；单元素五条 `path` 顺序逐字保留（`main_root` 取首条的主根
/// 事实不被重排）；空 `path` 表逐字为 `[]`（`composite` 容器的标准形态，模型层不补默认）。
#[test]
fn element_entry第二态与path五条与空表逐字保留() {
    let second_state = parse_with_models(
        "[element.\"Desktop.GeneratedBindings\"]\n\
         kind = \"composite\"\n\
         entry = \"none\"\n",
    );
    assert!(
        second_state.diagnostics.is_empty(),
        "第二态零诊断：{:?}",
        second_state.diagnostics
    );
    assert_eq!(
        second_state
            .model
            .element("Desktop.GeneratedBindings")
            .expect("元素在案")
            .entry,
        Some("none".to_owned()),
        "`\"none\"` 逐字入模型（语义归检查面 / 投影面）"
    );

    let many = parse_with_models(
        "[element.\"App.Wide\"]\n\
         kind = \"module\"\n\
         path = [\"a/\", \"./b/\", \"c/d/\", \"e/lib.rs\", \"f\\\\g\"]\n",
    );
    assert!(
        many.diagnostics.is_empty(),
        "多条 path 对 module 合法：{:?}",
        many.diagnostics
    );
    assert_eq!(
        many.model.element("App.Wide").expect("元素在案").path,
        vec![
            "a/".to_owned(),
            "./b/".to_owned(),
            "c/d/".to_owned(),
            "e/lib.rs".to_owned(),
            "f\\g".to_owned(),
        ],
        "五条 path 顺序与原文逐字保留（零归一 / 零排序）"
    );

    let empty = parse_with_models(
        "[element.\"App.Container\"]\n\
         kind = \"composite\"\n",
    );
    assert!(
        empty.diagnostics.is_empty(),
        "空 path 表零诊断：{:?}",
        empty.diagnostics
    );
    assert!(
        empty
            .model
            .element("App.Container")
            .expect("元素在案")
            .path
            .is_empty(),
        "空 `path` 表逐字为 `[]`（模型层不补默认根）"
    );
}

/// 异常（模型层零兜底）：三形态非法 `entry`（`"a"` 无扩展名 / `"../x.rs"` 非 repo 相对 /
/// `""` 空串）经真实 `parse_with_models` 装载 ⇒ 各一条 `invalidValue`，且模型内该元素的
/// `entry` 仍是**原文**（MUST NOT 静默降级成 `None`，也 MUST NOT 被纠正成合法路径）。
#[test]
fn element_entry非法形态不降级也不纠正() {
    for written in ["a", "../x.rs", ""] {
        let source = format!("[element.\"App.Bad\"]\nkind = \"module\"\nentry = \"{written}\"\n");
        let outcome = parse_with_models(&source);
        assert_eq!(
            outcome.diagnostics.len(),
            1,
            "非法形态 {written:?} 恰一条诊断：{:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.diagnostics[0].kind,
            crate::dto::DiagnosticKind::InvalidValue,
            "非法形态 {written:?} 归 invalidValue：{:?}",
            outcome.diagnostics[0]
        );
        let kept = outcome.model.element("App.Bad").expect("元素仍在案");
        assert_eq!(
            kept.entry.as_deref(),
            Some(written),
            "模型层零兜底：`entry` 原文保留（不降级成 None、不纠正）"
        );
    }
}
