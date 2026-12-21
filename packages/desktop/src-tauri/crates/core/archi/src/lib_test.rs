//! crate 根模块级测试（`Backend.Core.Archi`）：本变更把 `types` 从 TOML 一路送到出线
//! 投影与写面——解析期值面六拒（含跨清单同名）、AST / DTO 各加一个开放值集字段、写面
//! 三态与键序、解析 → AST → DTO 三段同源，以及两条零改动回归锚（契约 op
//! `is_identifier` / `is_fqn` 与封闭词汇 / `ELEMENT_FIELD_NAMES` 八项）。
//!
//! 零 mock：`TomlParser::parse` 只吃 `&str`；`apply_relation_upsert` 是纯函数；
//! `plan_relation_upsert` 与 `graph_view` 走 std 自建的 `TempDir` RAII 夹具落真实临时
//! 工作区（写后重解析与盘上零残留断言都依赖真实 fs）。形态判据不注入替身——替身会抹掉
//! `toml::Spanned` 的逐项 span，而「报到列」正是六拒的判据。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::layout::archi_graph_model_dir;
use serde_json::json;

use crate::dto::{self, DiagnosticKind};
use crate::edit::{EditErrorKind, ElementSpec, RelationSpec, WriteAction};
use crate::model::{Model, ParseOutcome, Relation};
use crate::parse::{SourceParser, TomlParser, ELEMENT_FIELD_NAMES};
use crate::{
    apply_element_spec, apply_relation_upsert, is_fqn, is_identifier, plan_relation_upsert, Reorder,
};

// ---------------------------------------------------------------------------
// 解析 / 断言 helper
// ---------------------------------------------------------------------------

/// 解析入口（`SourceParser` 关联函数，无接收者）。
fn parse(source: &str) -> ParseOutcome {
    TomlParser::parse(source)
}

/// 单条关系源（`from` / `to` 固定，尾巴由 `tail` 给出）。
fn relation_source(tail: &str) -> String {
    format!("[[relation]]\nfrom = \"App.Auth\"\nto = \"App.Billing\"\n{tail}")
}

/// 子串所在行号（1 起始）。
fn line_at(source: &str, needle: &str) -> u32 {
    let index = source
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("源文本中找不到 {needle:?}"));
    index as u32 + 1
}

/// `anchor` 之前紧邻的 `///` 注释块（逐行原文；遇非 `///` 起首行即止）。
fn doc_block_before(source: &str, anchor: &str) -> String {
    let index = source
        .find(anchor)
        .unwrap_or_else(|| panic!("源码中找不到锚点：{anchor}"));
    let mut lines: Vec<&str> = source[..index]
        .lines()
        .rev()
        .take_while(|line| line.trim_start().starts_with("///"))
        .collect();
    lines.reverse();
    lines.join("\n")
}

/// 仅断言坏点只产出一条诊断并取回它。
fn single_diagnostic(source: &str) -> crate::model::Diagnostic {
    let outcome = parse(source);
    assert_eq!(
        outcome.diagnostics.len(),
        1,
        "单坏点源应只产出一条诊断：{:?}",
        outcome.diagnostics
    );
    outcome
        .diagnostics
        .into_iter()
        .next()
        .expect("已断言恰一条")
}

/// 解析并断言零诊断。
fn model_of(source: &str) -> Model {
    let outcome = parse(source);
    assert!(
        outcome.diagnostics.is_empty(),
        "源应可解析：{:?}",
        outcome.diagnostics
    );
    outcome.model
}

/// 回读某条关系（缺席即测试自身缺陷）。
fn relation_of<'a>(model: &'a Model, from: &str, to: &str) -> &'a Relation {
    model
        .relations
        .iter()
        .find(|relation| relation.from == from && relation.to == to)
        .unwrap_or_else(|| panic!("回读应含关系 {from} → {to}"))
}

/// 首个 `[[relation]]` 表头之后连续 `key = …` 行的键序。
fn relation_key_order(content: &str) -> Vec<String> {
    let mut lines = content
        .lines()
        .skip_while(|line| !line.trim_start().starts_with("[[relation]]"));
    lines.next();
    lines
        .take_while(|line| line.trim().contains(" = "))
        .filter_map(|line| {
            line.trim()
                .split_once('=')
                .map(|(key, _)| key.trim().to_owned())
        })
        .collect()
}

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 零 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-lib-test-{}-{}-{}",
            std::process::id(),
            unique,
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("创建临时目录失败");
        TempDir(dir)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    /// 落一个模型文件并返回其绝对路径。
    fn write_model(&self, name: &str, content: &str) -> PathBuf {
        let dir = archi_graph_model_dir(&self.0);
        fs::create_dir_all(&dir).expect("创建模型声明目录失败");
        let path = dir.join(name);
        fs::write(&path, content).expect("写模型文件失败");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 一条既有关系的单文件模型（`apis` / `types` 皆已声明）。
const RELATION_MODEL: &str = concat!(
    "[element.\"App.Auth\"]\nkind = \"module\"\npath = [\"./src/auth/\"]\n\n",
    "[element.\"App.Billing\"]\nkind = \"module\"\npath = [\"./src/billing/\"]\n\n",
    "[[relation]]\nfrom = \"App.Auth\"\nto = \"App.Billing\"\ndesc = \"认证调用计费\"\n",
    "apis = [\"Token\"]\ntypes = [\"TypeA\"]\n",
);

// ---------------------------------------------------------------------------
// 解析面：`types` 三态（省略 / 单名 / 多名；原文序；缺省空）
// ---------------------------------------------------------------------------

/// 正向：三种源分别得到 `[]` / 单名 / 多名，零诊断且**原文序**（不去重、不排序）。
#[test]
fn 解析types三态原文序零诊断() {
    for (tail, expected) in [
        ("", Vec::<String>::new()),
        ("types = [\"ArchiGraph\"]\n", vec!["ArchiGraph".to_owned()]),
        (
            "types = [\"TypeB\", \"TypeA\"]\n",
            vec!["TypeB".to_owned(), "TypeA".to_owned()],
        ),
    ] {
        let outcome = parse(&relation_source(tail));
        assert!(
            outcome.diagnostics.is_empty(),
            "{tail:?} 应零诊断：{:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.model.relations[0].types, expected,
            "{tail:?} 逐项入模型且保原文序"
        );
    }
}

/// 边界（`Option` 边界：省略 vs 显式 `[]`）：显式空数组 ⇒ 恰一条 `invalidValue`，
/// 位置取该关系 `from` 键行；删掉该行 ⇒ 零诊断。
#[test]
fn 解析types显式空数组判invalid_value取关系键行() {
    let source = relation_source("types = []\n");
    let diagnostic = single_diagnostic(&source);
    assert_eq!(
        diagnostic.kind,
        DiagnosticKind::InvalidValue,
        "空数组是值面违例"
    );
    assert!(
        diagnostic.message.contains("空数组与省略同义"),
        "文案点名纪律：{}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains("粒度：类型"),
        "第五拒的粒度词按清单名给出：{}",
        diagnostic.message
    );
    assert_eq!(
        diagnostic.line,
        line_at(&source, "from ="),
        "位置落在该关系声明的键行"
    );
    assert!(diagnostic.column.is_some(), "键 span 换算列");

    let omitted = relation_source("");
    assert!(
        parse(&omitted).diagnostics.is_empty(),
        "省略不是违例（与显式空数组可辨）"
    );
}

/// 边界：单元素清单 ⇒ 一项（无折叠、无默认补值）。
#[test]
fn 解析types单元素一项() {
    let outcome = parse(&relation_source("types = [\"ArchiGraph\"]\n"));
    assert!(outcome.diagnostics.is_empty());
    assert_eq!(
        outcome.model.relations[0].types,
        vec!["ArchiGraph".to_owned()],
        "单元素是一名"
    );
}

/// 边界：超大清单（400 项，远超工具面旧 32 上限）⇒ 解析零诊断——项数不设上限。
#[test]
fn 解析types超大清单不设上限() {
    let names: Vec<String> = (0..400).map(|index| format!("Type{index}")).collect();
    let body: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    let outcome = parse(&relation_source(&format!(
        "types = [{}]\n",
        body.join(", ")
    )));
    assert!(
        outcome.diagnostics.is_empty(),
        "解析期不设项数上限：{:?}",
        outcome.diagnostics
    );
    assert_eq!(outcome.model.relations[0].types.len(), 400, "逐项入模型");
}

/// 边界：超长字符串项（1001 字符，无空白无 `::`）⇒ 零诊断（128 字符上限只属工具面）。
#[test]
fn 解析types超长项零诊断() {
    let long = "N".repeat(1001);
    let outcome = parse(&relation_source(&format!("types = [\"{long}\"]\n")));
    assert!(
        outcome.diagnostics.is_empty(),
        "长度不是值面判据：{:?}",
        outcome.diagnostics
    );
    assert_eq!(outcome.model.relations[0].types, vec![long]);
}

// ---------------------------------------------------------------------------
// 解析面：值面六拒（逐项位置）
// ---------------------------------------------------------------------------

/// 异常：空串项 ⇒ 一条 `invalidValue`，位置取该项 span。
#[test]
fn 解析types空串项判invalid_value带位置() {
    let source = relation_source("types = [\"\"]\n");
    let diagnostic = single_diagnostic(&source);
    assert_eq!(diagnostic.kind, DiagnosticKind::InvalidValue);
    assert!(
        diagnostic.message.contains("只写名字") && diagnostic.message.contains("的 types"),
        "文案点名清单与纪律：{}",
        diagnostic.message
    );
    assert_eq!(diagnostic.line, line_at(&source, "types ="));
    assert!(diagnostic.column.is_some(), "逐项 span 换算列");
}

/// 异常：含空白三形态（空格 / 制表 / 换行）各一条 `invalidValue`。
#[test]
fn 解析types含空白三形态各一条() {
    for (probe, tuple) in [
        ("a b", "\"a b\""),
        ("a\tb", "\"a\\tb\""),
        ("A\\nB", "\"A\\nB\""),
    ] {
        let diagnostic = single_diagnostic(&relation_source(&format!("types = [{tuple}]\n")));
        assert_eq!(
            diagnostic.kind,
            DiagnosticKind::InvalidValue,
            "{probe:?} 是值面违例"
        );
        assert!(
            diagnostic.message.contains("含空白"),
            "{probe:?} 的文案点名空白纪律：{}",
            diagnostic.message
        );
    }
}

/// 边界：判据是「禁空白 + 禁 `::`」这一封闭两条，MUST NOT 收窄为名字形状白名单 ⇒
/// `Fn(x)` 这类无空白的裸名解析期零诊断（签名 / 形状的收窄不属值面判据）。
#[test]
fn 解析types含括号无名形状零诊断() {
    let outcome = parse(&relation_source("types = [\"Fn(x)\"]\n"));
    assert!(
        outcome.diagnostics.is_empty(),
        "无空白无 `::` 即合法（判据只有两条）：{:?}",
        outcome.diagnostics
    );
    assert_eq!(outcome.model.relations[0].types, vec!["Fn(x)".to_owned()]);
}

/// 边界：判据只禁空白与 `::`，MUST NOT 收窄为白名单——NUL / 中文 / emoji 名零诊断。
#[test]
fn 解析types非法定字符面零诊断() {
    for literal in ["A\\u0000B", "类型A", "🎉"] {
        let outcome = parse(&relation_source(&format!("types = [\"{literal}\"]\n")));
        assert!(
            outcome.diagnostics.is_empty(),
            "{literal:?} 不该被拒：{:?}",
            outcome.diagnostics
        );
        assert_eq!(
            outcome.model.relations[0].types.len(),
            1,
            "{literal:?} 入模型"
        );
    }
}

/// 异常：含 `::` 的限定路径 ⇒ `invalidValue`（取值域是导出名空间，不是路径空间）。
#[test]
fn 解析types含双冒号两形态各一条() {
    for name in ["std::fmt::Debug", "crate::model::Relation"] {
        let diagnostic = single_diagnostic(&relation_source(&format!("types = [\"{name}\"]\n")));
        assert_eq!(diagnostic.kind, DiagnosticKind::InvalidValue);
        assert!(
            diagnostic.message.contains("`::`"),
            "{name:?} 的文案点名 `::` 纪律：{}",
            diagnostic.message
        );
    }
}

/// 异常：同名重复 ⇒ 恰一条 `invalidValue`，模型侧两名原样保留（不静默去重）。
#[test]
fn 解析types同名重复恰一条() {
    let source = relation_source("types = [\"A\", \"A\"]\n");
    let diagnostic = single_diagnostic(&source);
    assert_eq!(diagnostic.kind, DiagnosticKind::InvalidValue);
    assert!(
        diagnostic.message.contains("重复"),
        "文案点名重复纪律：{}",
        diagnostic.message
    );
    assert_eq!(
        parse(&source).model.relations[0].types,
        vec!["A".to_owned(), "A".to_owned()],
        "值面不静默去重（模型原文保留）"
    );
}

/// 异常（第六拒）：`apis` 与 `types` 同名 ⇒ 一条 `invalidValue`，位置取 `types` 侧该项
/// span，文案点名两张清单互斥。
#[test]
fn 解析types跨清单同名判invalid_value() {
    let source = relation_source("apis = [\"A\"]\ntypes = [\"A\"]\n");
    let diagnostic = single_diagnostic(&source);
    assert_eq!(diagnostic.kind, DiagnosticKind::InvalidValue);
    for piece in [
        "同一个名字不能同时出现在 apis 与 types",
        "同名只能留在其中一张清单",
    ] {
        assert!(
            diagnostic.message.contains(piece),
            "文案含 `{piece}`：{}",
            diagnostic.message
        );
    }
    assert_eq!(
        diagnostic.line,
        line_at(&source, "types ="),
        "位置取 types 侧该项 span"
    );
    assert!(
        diagnostic.column.is_some_and(|column| column > 1),
        "列指向名字面（不是行首）：{:?}",
        diagnostic.column
    );
}

/// 边界：两张清单各写不同名字 ⇒ 零诊断，两清单各自入模型且原文序（允许同时非空）。
#[test]
fn 解析types跨清单不越界() {
    let outcome = parse(&relation_source("apis = [\"ApiA\"]\ntypes = [\"TypeB\"]\n"));
    assert!(
        outcome.diagnostics.is_empty(),
        "不同名不违例：{:?}",
        outcome.diagnostics
    );
    let relation = &outcome.model.relations[0];
    assert_eq!(relation.apis, vec!["ApiA".to_owned()]);
    assert_eq!(relation.types, vec!["TypeB".to_owned()]);
}

/// 异常：一次报全不短路——空串 + 跨清单同名 + `::` 三条同批出。
#[test]
fn 解析types一次报全不短路() {
    let source = relation_source("apis = [\"A\"]\ntypes = [\"\", \"A\", \"x::y\"]\n");
    let outcome = parse(&source);
    assert_eq!(
        outcome.diagnostics.len(),
        3,
        "三条违例同批出（零短路）：{:?}",
        outcome.diagnostics
    );
    assert!(
        outcome
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.kind == DiagnosticKind::InvalidValue),
        "三条都是值面违例"
    );
    let messages = outcome
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.as_str())
        .collect::<Vec<&str>>()
        .join("\n");
    for piece in ["含空串", "同名", "`::`"] {
        assert!(
            messages.contains(piece),
            "三条纪律各被点名 `{piece}`：{messages}"
        );
    }
}

// ---------------------------------------------------------------------------
// 解析面：`apis` 与元素字段面零改动（回归锚）
// ---------------------------------------------------------------------------

/// 回归：`apis` 五拒判据逐字保留，文案的清单名由 `field` 形参给出（说「apis」）。
#[test]
fn 解析apis五拒回归() {
    for tail in [
        "apis = [\"\"]\n",
        "apis = [\"a b\"]\n",
        "apis = [\"a::b\"]\n",
        "apis = [\"A\", \"A\"]\n",
        "apis = []\n",
    ] {
        let diagnostic = single_diagnostic(&relation_source(tail));
        assert_eq!(
            diagnostic.kind,
            DiagnosticKind::InvalidValue,
            "{tail:?} 是值面违例"
        );
        assert!(
            diagnostic.message.contains("的 apis"),
            "{tail:?} 的清单名取 `field` 形参：{}",
            diagnostic.message
        );
    }
    let diagnostic = single_diagnostic(&relation_source("apis = []\n"));
    assert!(
        diagnostic.message.contains("粒度：API"),
        "apis 侧粒度词说「API」：{}",
        diagnostic.message
    );
}

/// 回归：关系表内 `api = ["X"]`（单数拼错）仍 `unknownField`（`deny_unknown_fields`）。
#[test]
fn 解析关系拼错键api仍unknown_field() {
    let diagnostic = single_diagnostic(&relation_source("api = [\"X\"]\n"));
    assert_eq!(diagnostic.kind, DiagnosticKind::UnknownField);
    assert!(
        diagnostic.message.contains("unknown field"),
        "serde 原文在案：{}",
        diagnostic.message
    );
}

/// 回归：`ELEMENT_FIELD_NAMES` 仍七项且 `types` 不在其中（`types` 只属 `[[relation]]`）。
#[test]
fn 元素字段面仍七项且types不在其中() {
    assert_eq!(ELEMENT_FIELD_NAMES.len(), 7, "元素字段面仍七项");
    assert!(
        !ELEMENT_FIELD_NAMES.contains(&"types"),
        "`types` 不进元素字段面：{ELEMENT_FIELD_NAMES:?}"
    );
    let source = "[element.\"App\"]\nkind = \"package\"\ntypes = [\"A\"]\n";
    let diagnostic = single_diagnostic(source);
    assert_eq!(
        diagnostic.kind,
        DiagnosticKind::UnknownField,
        "元素表内写 types 即未知键"
    );
}

// ---------------------------------------------------------------------------
// AST：`Relation.types`（缺省空 / 原文序 / 参与结构比较）
// ---------------------------------------------------------------------------

/// 正向：缺省 `Vec::new()`、参与结构比较（仅 `types` 不同即不相等）。
#[test]
fn relation缺省types为空且参与结构比较() {
    let base = Relation {
        from: "App.Auth".to_owned(),
        to: "App.Billing".to_owned(),
        description: None,
        apis: Vec::new(),
        types: Vec::new(),
        file: String::new(),
        line: 0,
        span: None,
    };
    assert!(base.types.is_empty(), "缺省即空 = 不声明类型粒度");
    let declared = Relation {
        types: vec!["TypeA".to_owned()],
        ..base.clone()
    };
    assert_ne!(base, declared, "`types` 参与结构比较");

    let parsed = parse(&relation_source("")).model.relations[0].clone();
    assert!(parsed.types.is_empty(), "解析侧缺省同样为空");
    assert!(parsed.apis.is_empty(), "两张清单皆空 = 未声明任何粒度");
}

// ---------------------------------------------------------------------------
// 出线投影：`ArchiRelation.types` 末位第七字段、不省略、原文序零归一
// ---------------------------------------------------------------------------

/// 正向：键序 == 七字段（`types` 末位、其余六字段零位移）。
#[test]
fn 投影types末位第七字段() {
    let temp = TempDir::new("projection-order");
    temp.write_model(
        "01-core.toml",
        concat!(
            "[element.\"Auth\"]\nkind = \"composite\"\n\n",
            "[element.\"Billing\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"Auth\"\nto = \"Billing\"\ntypes = [\"TypeZ\", \"TypeA\"]\n",
        ),
    );
    let graph = dto::graph_view(temp.root()).expect("健康模型应 Ok");
    assert!(
        graph.diagnostics.is_empty(),
        "零结构诊断：{:?}",
        graph.diagnostics
    );
    assert_eq!(
        graph.relations[0].types,
        vec!["TypeZ".to_owned(), "TypeA".to_owned()],
        "零归一（不乱序、不去重）"
    );

    let value = serde_json::to_value(&graph.relations[0]).expect("序列化成功");
    let keys: Vec<&str> = value
        .as_object()
        .expect("关系为对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec![
            "from",
            "to",
            "description",
            "mark",
            "reason",
            "apis",
            "types"
        ],
        "`types` 为末尾第七字段"
    );
}

/// 正向：模型侧省略 `types` ⇒ 出线仍出 `"types": []`（字段不省略）。
#[test]
fn 投影types空数组仍出线() {
    let temp = TempDir::new("projection-absent");
    temp.write_model(
        "01-core.toml",
        concat!(
            "[element.\"Auth\"]\nkind = \"composite\"\n\n",
            "[element.\"Billing\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"Auth\"\nto = \"Billing\"\n",
        ),
    );
    let graph = dto::graph_view(temp.root()).expect("健康模型应 Ok");
    let value = serde_json::to_value(&graph.relations[0]).expect("序列化成功");
    assert_eq!(value["types"], json!([]), "空数组仍出线（不省略字段）");
    assert_eq!(value["apis"], json!([]), "`apis` 既有行为零改动");
}

/// 正向：解析 → AST → DTO 三段同源（纯 `types` 边与 `apis`+`types` 混合边各一条）。
#[test]
fn graph_view三段同源() {
    let temp = TempDir::new("graph-end-to-end");
    temp.write_model(
        "01-core.toml",
        concat!(
            "[element.\"A\"]\nkind = \"composite\"\n\n",
            "[element.\"B\"]\nkind = \"module\"\n\n",
            "[element.\"C\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"A\"\nto = \"B\"\ntypes = [\"T2\", \"T1\"]\n\n",
            "[[relation]]\nfrom = \"A\"\nto = \"C\"\napis = [\"ApiX\"]\ntypes = [\"T3\"]\n",
        ),
    );
    let graph = dto::graph_view(temp.root()).expect("健康模型应 Ok");
    assert!(
        graph.diagnostics.is_empty(),
        "零结构诊断：{:?}",
        graph.diagnostics
    );
    assert_eq!(graph.relations.len(), 2, "两条关系在案");
    assert_eq!(
        graph.relations[0].types,
        vec!["T2".to_owned(), "T1".to_owned()],
        "纯 types 边原文序"
    );
    assert!(graph.relations[0].apis.is_empty(), "纯 types 边 apis 空");
    assert_eq!(graph.relations[1].apis, vec!["ApiX".to_owned()]);
    assert_eq!(
        graph.relations[1].types,
        vec!["T3".to_owned()],
        "混合边两清单并存"
    );
}

// ---------------------------------------------------------------------------
// 写面：`RelationSpec.types` 三态、键序、`changed` 子集与幂等
// ---------------------------------------------------------------------------

const WRITE_SOURCE: &str = concat!(
    "[element.\"App.Auth\"]\nkind = \"module\"\n\n",
    "[element.\"App.Billing\"]\nkind = \"module\"\n\n",
    "[[relation]]\nfrom = \"App.Auth\"\nto = \"App.Billing\"\napis = [\"Token\"]\n",
    "types = [\"TypeA\"]\n",
);

/// 正向：`types = None` ⇒ 既有键与值原地不动。
#[test]
fn 写面types为None时原地不动() {
    let (content, _) =
        apply_relation_upsert(WRITE_SOURCE, "App.Auth", "App.Billing", None, None, None)
            .expect("只读三态写应成功");
    assert!(
        content.contains("types = [\"TypeA\"]"),
        "None 不动该键：\n{content}"
    );
    let model = model_of(&content);
    assert_eq!(
        relation_of(&model, "App.Auth", "App.Billing").types,
        vec!["TypeA".to_owned()],
        "重解析逐项相等"
    );
}

/// 边界：`types = Some(vec![])` ⇒ 删键（MUST NOT 渲染 `types = []`）。
#[test]
fn 写面types空集合删键() {
    let empty: Vec<String> = Vec::new();
    let (content, _) = apply_relation_upsert(
        WRITE_SOURCE,
        "App.Auth",
        "App.Billing",
        None,
        None,
        Some(&empty),
    )
    .expect("删键应成功");
    assert!(!content.contains("types ="), "零 `types =` 行：\n{content}");
    assert!(
        !content.contains("types = []"),
        "MUST NOT 渲染空数组（那是 invalidValue 形态）：\n{content}"
    );
    let model = model_of(&content);
    assert!(
        relation_of(&model, "App.Auth", "App.Billing")
            .types
            .is_empty(),
        "重解析为空"
    );
    assert_eq!(
        relation_of(&model, "App.Auth", "App.Billing").apis,
        vec!["Token".to_owned()],
        "同批未触及的 `apis` 原地不动"
    );
}

/// 正向：`types = Some([...])` ⇒ 写入 / 覆盖该键，回读逐项相等且既有键序不重排。
#[test]
fn 写面types设值回读逐项相等() {
    let types = vec!["TypeB".to_owned(), "TypeC".to_owned()];
    let (content, _) = apply_relation_upsert(
        WRITE_SOURCE,
        "App.Auth",
        "App.Billing",
        None,
        None,
        Some(&types),
    )
    .expect("改值应成功");
    let model = model_of(&content);
    assert_eq!(
        relation_of(&model, "App.Auth", "App.Billing").types,
        types,
        "回读逐项相等（原文序）"
    );
    assert_eq!(
        relation_key_order(&content),
        vec!["from", "to", "apis", "types"],
        "既有键序不重排"
    );
}

/// 正向：新建关系的键序 == `from` / `to` / `desc` / `apis` / `types`。
#[test]
fn 写面新建关系键序五键() {
    let source = concat!(
        "[element.\"App.Auth\"]\nkind = \"module\"\n\n",
        "[element.\"App.Billing\"]\nkind = \"module\"\n",
    );
    let apis = vec!["ApiX".to_owned()];
    let types = vec!["TypeA".to_owned()];
    let (content, _) = apply_relation_upsert(
        source,
        "App.Auth",
        "App.Billing",
        Some(Some("为什么依赖")),
        Some(&apis),
        Some(&types),
    )
    .expect("新建应成功");
    assert_eq!(
        relation_key_order(&content),
        vec!["from", "to", "desc", "apis", "types"],
        "新建关系键序：\n{content}"
    );
    let model = model_of(&content);
    let relation = relation_of(&model, "App.Auth", "App.Billing");
    assert_eq!(relation.types, types, "types 落盘原文序");
    assert_eq!(relation.apis, apis);
    assert_eq!(relation.description.as_deref(), Some("为什么依赖"));
}

/// 异常：`action = delete` 带 `desc` / `apis` / `types` 三路皆拒（互斥扩到三字段）。
#[test]
fn 写面删边带字段三路皆拒() {
    let source = concat!(
        "[element.\"App.Auth\"]\nkind = \"module\"\n\n",
        "[element.\"App.Billing\"]\nkind = \"module\"\n\n",
        "[[relation]]\nfrom = \"App.Auth\"\nto = \"App.Billing\"\n",
    );
    let variants = [
        RelationSpec {
            to: "App.Billing".to_owned(),
            desc: Some(Some("说明".to_owned())),
            apis: None,
            types: None,
            action: WriteAction::Delete,
        },
        RelationSpec {
            to: "App.Billing".to_owned(),
            desc: None,
            apis: Some(vec!["ApiX".to_owned()]),
            types: None,
            action: WriteAction::Delete,
        },
        RelationSpec {
            to: "App.Billing".to_owned(),
            desc: None,
            apis: None,
            types: Some(vec!["TypeA".to_owned()]),
            action: WriteAction::Delete,
        },
    ];
    for spec in variants {
        let error = apply_element_spec(
            source,
            &ElementSpec {
                fqn: "App.Auth".to_owned(),
                relations: vec![spec],
                ..Default::default()
            },
        )
        .expect_err("删边带字段必须 Err");
        assert_eq!(
            error.kind,
            EditErrorKind::RelationDeleteHasFields,
            "判据不变：{}",
            error.message()
        );
        assert!(
            error.facts.contains("不得带 desc / apis / types"),
            "文案含三字段：{}",
            error.facts
        );
    }
}

/// 边界：`changed` 是 `desc` / `apis` / `types` 的子集——仅 types / 三字段同改 / 零变化。
#[test]
fn 写面changed子集只含三字段() {
    let temp = TempDir::new("relation-changed");
    temp.write_model("01-core.toml", RELATION_MODEL);
    let same_types = vec!["TypeA".to_owned()];
    let new_types = vec!["TypeB".to_owned()];
    let new_apis = vec!["ApiX".to_owned()];

    let only_types = plan_relation_upsert(
        temp.root(),
        "App.Auth",
        "App.Billing",
        None,
        None,
        Some(&new_types),
        None,
    )
    .expect("计划应成功");
    assert_eq!(
        only_types.changed,
        vec!["types".to_owned()],
        "仅 types 变化"
    );

    let all = plan_relation_upsert(
        temp.root(),
        "App.Auth",
        "App.Billing",
        Some(Some("新说明")),
        Some(&new_apis),
        Some(&new_types),
        None,
    )
    .expect("计划应成功");
    assert_eq!(
        all.changed,
        vec!["desc".to_owned(), "apis".to_owned(), "types".to_owned()],
        "三字段同改 ⇒ 恰三项"
    );

    let same_apis = vec!["Token".to_owned()];
    let unchanged = plan_relation_upsert(
        temp.root(),
        "App.Auth",
        "App.Billing",
        Some(Some("认证调用计费")),
        Some(&same_apis),
        Some(&same_types),
        None,
    )
    .expect("计划应成功");
    assert!(
        unchanged.changed.is_empty(),
        "零变化 ⇒ changed 空：{:?}",
        unchanged.changed
    );
    for field in &all.changed {
        assert!(
            ["desc", "apis", "types"].contains(&field.as_str()),
            "零越界项：{field}"
        );
    }
}

/// 边界：`types` 连写两次即幂等——第二轮 `changed` 空、盘上字节不变、键序不重排。
#[test]
fn 写面types同值重放即幂等() {
    let temp = TempDir::new("relation-idempotent");
    let path = temp.write_model("01-core.toml", RELATION_MODEL);
    let types = vec!["TypeA".to_owned()];

    let first = plan_relation_upsert(
        temp.root(),
        "App.Auth",
        "App.Billing",
        None,
        None,
        Some(&types),
        None,
    )
    .expect("首轮应成功");
    assert!(first.changed.is_empty(), "同值 ⇒ changed 空");
    assert!(!first.created, "既有边不新建");
    assert_eq!(first.relations.unchanged, 1, "unchanged 计一条");
    assert_eq!(first.reordered, Reorder::default(), "零搬迁");
    fs::write(&path, &first.write.content).expect("落盘首轮结果");

    let second = plan_relation_upsert(
        temp.root(),
        "App.Auth",
        "App.Billing",
        None,
        None,
        Some(&types),
        None,
    )
    .expect("重放应成功");
    assert!(second.changed.is_empty(), "重放 ⇒ changed 仍空");
    assert_eq!(second.relations.unchanged, 1, "unchanged 仍一条");
    assert_eq!(second.reordered, Reorder::default(), "重放零搬迁");
    assert_eq!(
        second.write.content, first.write.content,
        "文本逐字节相等（键序不重排）"
    );
    assert_eq!(
        fs::read_to_string(&path).expect("读盘失败"),
        first.write.content,
        "盘上字节与首轮一致"
    );
    assert!(
        relation_key_order(&second.write.content)
            .iter()
            .position(|key| key == "types")
            .is_some_and(|index| index > 0),
        "`types` 仍在原键位：{:?}",
        relation_key_order(&second.write.content)
    );

    // 纯函数面同判：对首轮产出再喂同参 ⇒ 文本逐字节相等
    let (again, _) = apply_relation_upsert(
        &first.write.content,
        "App.Auth",
        "App.Billing",
        None,
        None,
        Some(&types),
    )
    .expect("同值纯函数面应成功");
    assert_eq!(again, first.write.content, "纯函数面幂等");
}

/// 异常：形态越界只由写后重解析自证（写面零第二份形态判据）。
#[test]
fn 写面形态越界由重解析自证() {
    let blank = vec!["a b".to_owned()];
    let error = apply_relation_upsert(
        WRITE_SOURCE,
        "App.Auth",
        "App.Billing",
        None,
        None,
        Some(&blank),
    )
    .expect_err("含空白应被写后重解析拒收");
    assert_eq!(
        error.kind,
        EditErrorKind::RenderSelfCheck,
        "自证判据：{}",
        error.message()
    );
    assert!(
        error.facts.contains("invalidValue"),
        "事实段列出诊断种类：{}",
        error.facts
    );

    // 跨清单同名同样只在重解析面被拒（写面不做跨字段判据）
    let duplicated = vec!["Token".to_owned()];
    let apis = vec!["Token".to_owned()];
    let error = apply_relation_upsert(
        WRITE_SOURCE,
        "App.Auth",
        "App.Billing",
        None,
        Some(&apis),
        Some(&duplicated),
    )
    .expect_err("跨清单同名应被写后重解析拒收");
    assert_eq!(error.kind, EditErrorKind::RenderSelfCheck);
    assert!(
        error.facts.contains("invalidValue"),
        "同类自证：{}",
        error.facts
    );
}

/// 回归：回读面逐字段比对（含 `types`）——单源锚，零第二份回读实现。
#[test]
fn 写面回读比对含types() {
    let source = include_str!("edit/mod.rs");
    assert!(
        source.contains("\"关系的 types\""),
        "回读事实段点名 types（单源锚）"
    );
    assert_eq!(
        source.matches("\"关系的 apis\"").count(),
        1,
        "两清单各自一条回读事实句"
    );
    assert_eq!(
        source.matches("\"关系的 types\"").count(),
        1,
        "两清单各自一条回读事实句"
    );
}

// ---------------------------------------------------------------------------
// 零改动回归锚：契约 op 与封闭词汇
// ---------------------------------------------------------------------------

/// 回归：`is_identifier` / `is_fqn` 判据逐字不变（`types` 不进两个 op 的签名）。
#[test]
fn 契约op回归() {
    for (token, expected) in [
        ("App", true),
        ("_a1", true),
        ("", false),
        ("1a", false),
        ("a-b", false),
        ("App.Auth", false),
        ("类型", false),
    ] {
        assert_eq!(is_identifier(token), expected, "is_identifier({token:?})");
    }
    for (fqn, expected) in [
        ("App", true),
        ("App.Auth", true),
        ("", false),
        ("App..Auth", false),
        ("src/auth", false),
        ("C:x", false),
        ("C:\\x", false),
    ] {
        assert_eq!(is_fqn(fqn), expected, "is_fqn({fqn:?})");
    }
}

/// 回归：封闭词汇计数（`ArchiDriftKind::ALL` 10、`FixScope::ALL` 9），两桶闸门仍在，
/// 求差按消费侧值 / 类型两张清单**严格匹配**。
#[test]
fn 封闭词汇计数零改动() {
    assert_eq!(crate::ArchiDriftKind::ALL.len(), 10, "漂移判据十值");
    assert_eq!(
        crate::drift::report::FixScope::ALL.len(),
        9,
        "处置落点仍九值"
    );
    let marks = serde_json::to_value([
        dto::EdgeMark::None,
        dto::EdgeMark::Unfulfilled,
        dto::EdgeMark::CrossKind,
        dto::EdgeMark::Exempt,
    ])
    .expect("序列化成功");
    assert_eq!(
        marks,
        json!(["none", "unfulfilled", "crossKind", "exempt"]),
        "边标记仍封闭四值（`types` 不进任何派生词表）"
    );

    let drift = include_str!("drift/mod.rs");
    assert!(
        drift.contains("if relation.apis.is_empty() && relation.types.is_empty()"),
        "⑦ᵃ 闸门在两清单皆空时跳过（纯 `types` 边照常对账）"
    );
    assert!(
        drift.contains("edge_used_for(edges, contract)"),
        "逐名种类取数单点"
    );
    assert!(
        drift.contains(
            "api_buckets_by_kind(&relation.apis, &relation.types, &used.apis, &used.types)"
        ),
        "求差按值 / 类型两张清单严格匹配（种类错位即两桶各出一条）"
    );
}

// ---------------------------------------------------------------------------
// 候选兜底接线与零随动：两契约 op 的形态越界、`lib.rs` 两行声明、其余三处文案
// ---------------------------------------------------------------------------

/// 边界（形态越界）：`is_identifier` 的判据只有「首字符 ASCII 字母或下划线 + 其余 ASCII
/// 字母数字或下划线」——无长度上限、零特征面校验，故越界形态一律不 panic，且按这条判据
/// 给值（1001 字符的合法形态仍为真，这不是长度闸）。
#[test]
fn is_identifier形态越界() {
    let long = "a".repeat(1001);
    for (token, expected) in [
        ("", false),
        ("\n", false),
        ("a\nb", false),
        ("\0", false),
        ("a\0b", false),
        ("🚀", false),
        ("全角Ａ", false),
        ("a-b", false),
        (long.as_str(), true),
    ] {
        assert_eq!(
            is_identifier(token),
            expected,
            "is_identifier({token:?})：判据是字符集而非长度"
        );
    }
}

/// 边界：`is_fqn` 的判据只有三条（非空 / 无路径分隔符与盘符前缀 / 无空段）——它不问
/// 「段内字符长什么样」也不设长度闸，故尾分隔符与空段一律为假，其余越界形态零 panic。
#[test]
fn is_fqn形态越界() {
    let long = "X".repeat(1200);
    for (fqn, expected) in [
        ("App.Auth.", false),
        (".", false),
        (" ", true),
        (long.as_str(), true),
        ("App.🚀", true),
    ] {
        assert_eq!(
            is_fqn(fqn),
            expected,
            "is_fqn({fqn:?})：三条判据（空串 / 路径分隔符与盘符 / 空段）"
        );
    }
}

/// 回归：其余三处「元素不存在」文案逐字在位，四文件零 `近似候选`（本轮零接线、零外溢）。
#[test]
fn 其余三处元素不存在文案零随动() {
    let relation = include_str!("relation.rs");
    assert!(
        relation.contains("元素不存在：{from}（模型共 {} 个元素）"),
        "`edge_facts` 文案逐字在位"
    );
    let api = include_str!("api/mod.rs");
    assert!(
        api.contains("元素不存在：{element}（模型共 {} 个元素）"),
        "`api::bootstrap` 文案逐字在位"
    );
    let messages = include_str!("edit/messages.rs");
    assert!(
        messages.contains("ElementNotFound => \"元素不存在\""),
        "写面反馈词条逐字在位"
    );
    let edit = include_str!("edit/mod.rs");
    assert!(
        edit.contains("（模型共 {} 个元素）"),
        "写面反馈的总数措辞逐字在位"
    );

    for (name, source) in [
        ("relation.rs", relation),
        ("api/mod.rs", api),
        ("edit/messages.rs", messages),
        ("edit/mod.rs", edit),
    ] {
        assert!(!source.contains("近似候选"), "{name}：候选面零外溢");
    }
}

/// 边界：候选面全 `pub(crate)`——`suggest.rs` 代码面零 `pub fn` / `pub struct` / `pub const`
/// / `pub use`，五个符号各恰一处 `pub(crate)` 声明（导出面零变化 ⇒ 接口定义无条目可写）。
#[test]
fn 候选面可见性全crate内() {
    let source = include_str!("suggest.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    for needle in ["pub fn ", "pub struct ", "pub const ", "pub use "] {
        assert!(
            code.iter()
                .all(|line| !line.trim_start().starts_with(needle)),
            "`suggest.rs` 代码面零 `{needle}`"
        );
    }
    for needle in [
        "pub(crate) fn near",
        "pub(crate) fn block",
        "pub(crate) struct Candidate",
        "pub(crate) const MAX_CANDIDATES",
        "pub(crate) const SUMMARY_BUDGET",
    ] {
        assert_eq!(
            source.matches(needle).count(),
            1,
            "`{needle}` 恰一处声明（可见性未放宽）"
        );
    }
    // 候选面零借用契约 op 与检索分词：段序列归一在 `suggest` 自持（D-9）
    for needle in ["is_identifier", "is_fqn", "search::", "tokenize"] {
        assert!(
            code.iter().all(|line| !line.contains(needle)),
            "`suggest.rs` 代码面零借用 `{needle}`（归一函数自持）"
        );
    }
}

/// 边界：`lib.rs` 两行声明在位——`pub mod suggest;` 落在 `search` 与 `tree` 之间、
/// `#[cfg(test)] mod suggest_test;` 落在 `search_test` 与 `tree_test` 之间；零
/// `pub use suggest`、模块头 doc 清单含「候选兜底」。
#[test]
fn lib接线两行声明在位() {
    let source = include_str!("lib.rs");
    let search = source
        .find("pub mod search;")
        .expect("`pub mod search;` 在位");
    let suggest = source
        .find("pub mod suggest;")
        .expect("`pub mod suggest;` 在位");
    let tree = source.find("pub mod tree;").expect("`pub mod tree;` 在位");
    assert!(
        search < suggest && suggest < tree,
        "`pub mod suggest;` 落在 `search` 与 `tree` 之间"
    );
    assert_eq!(
        source.matches("pub mod suggest;").count(),
        1,
        "模块声明恰一处"
    );

    let search_test = source
        .find("mod search_test;")
        .expect("`mod search_test;` 在位");
    let suggest_test = source
        .find("mod suggest_test;")
        .expect("`mod suggest_test;` 在位");
    let tree_test = source
        .find("mod tree_test;")
        .expect("`mod tree_test;` 在位");
    assert!(
        search_test < suggest_test && suggest_test < tree_test,
        "测试挂载行落在 `search_test` 与 `tree_test` 之间"
    );
    assert_eq!(
        source.matches("mod suggest_test;").count(),
        1,
        "挂载行恰一处"
    );
    assert!(
        source.contains("#[cfg(test)]\nmod suggest_test;"),
        "挂载行带 `#[cfg(test)]`（不参与生产编译）"
    );

    assert_eq!(
        source.matches("pub use suggest").count(),
        0,
        "零新增 `pub use`（导出面零变化）"
    );
    assert!(source.contains("候选兜底"), "模块头 doc 清单含「候选兜底」");
}

/// 边界：`lib.rs` 出口面——六个契约 op 的单点出口与两模块声明位逐字在位，类型**只经**
/// `api_gen` glob 出线（MUST NOT 逐个 `pub use` 生成类型）。
#[test]
fn lib出口面六op与类型glob() {
    let source = include_str!("lib.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    for line in [
        "pub mod resolve;",
        "pub mod trace;",
        "pub use relation::edge_facts;",
        "pub use resolve::resolve;",
        "pub use trace::{trace_edge, trace_expand, trace_path, trace_subtree};",
    ] {
        assert_eq!(
            code.iter().filter(|row| row.trim() == line).count(),
            1,
            "出口面逐字在位：{line}"
        );
    }
    assert_eq!(
        code.iter()
            .filter(|row| row.trim() == "#[path = \"lib.i.rs\"]")
            .count(),
        1,
        "生成类型入口声明在案"
    );
    assert_eq!(
        code.iter()
            .filter(|row| row.trim() == "pub use api_gen::*;")
            .count(),
        1,
        "类型只经 glob 出线（零逐个 pub use 生成类型）"
    );

    // 根导出面随动：`pub use dto::{…}` 含 `ArchiModulePage`、不含 `ArchiRollupGroup`
    let export_block = code
        .join(
            "
",
        )
        .split("pub use dto::{")
        .nth(1)
        .expect("dto 根导出块在场")
        .split("};")
        .next()
        .expect("dto 根导出块收口")
        .to_owned();
    assert!(
        export_block.contains("ArchiModulePage"),
        "`pub use dto` 含 `ArchiModulePage`：{export_block}"
    );
    assert!(
        !export_block.contains("ArchiRollupGroup"),
        "`ArchiRollupGroup` 不进根导出（只经 api_gen glob 出线）：{export_block}"
    );
}

/// 回归：**命令面零改**——`dto.rs` 内作为 IPC 命令名的 `archi_module` / `archi_drift`
/// 与 `api/mod.rs` 的 `archi_api_check` 逐字保留（旧名终检的射程外条目，注释面同样计数）。
#[test]
fn IPC命令名逐字保留() {
    let dto = include_str!("dto.rs");
    for needle in ["archi_module", "archi_drift"] {
        assert!(dto.contains(needle), "IPC 命令名 {needle} 逐字保留");
    }
    assert!(
        dto.contains("与 IPC `archi_module` 同一投影"),
        "命令名上下文逐字在案"
    );
    let api = include_str!("api/mod.rs");
    for needle in ["archi_api_check", "archi_api_generate"] {
        assert!(
            api.contains(needle) || dto.contains(needle),
            "IPC 命令名 {needle} 逐字保留"
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更（AC-1 / AC-2 / AC-3）：crate 根出口面与删除名零命中
// ---------------------------------------------------------------------------

/// 回归（AC-1 / AC-3）：`lib.rs` 的 `pub use drift::config::{load_config, CheckConfig,
/// IgnoreRule};` 逐字在位；`ArchiSuppressVia` / 范围开关三件套 / 内联豁免面在根出口与
/// 生成物零命中；其余 `pub` 面（`api::check` / `drift_severity` / `severity` /
/// `drift_fix_scope` / `api_fix_scope`）签名与行为零改动。
#[test]
fn 根出口面与删除名零命中() {
    let source = include_str!("lib.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert_eq!(
        code.iter()
            .filter(|row| row.trim()
                == "pub use drift::config::{load_config, CheckConfig, IgnoreRule};")
            .count(),
        1,
        "config 三名字根出口逐字在位"
    );

    let retired = [
        format!("Archi{}Via", "Suppress"),
        format!("{}Rules", "Path"),
        format!("{}Rule", "Path"),
        format!("{}_PREFIX", "INLINE_IGNORE"),
        "inline_ignore".to_owned(),
        format!("Ignore{}", "Anchor"),
        format!("{}_detail", "relation"),
        format!("Archi{}Detail", "Relation"),
    ];
    for (label, text) in [
        ("src/lib.rs", source),
        ("src/lib.i.rs", include_str!("lib.i.rs")),
        ("src/dto.rs", include_str!("dto.rs")),
        ("src/relation.rs", include_str!("relation.rs")),
        ("src/trace.rs", include_str!("trace.rs")),
        ("src/drift/config.rs", include_str!("drift/config.rs")),
        ("src/drift/report.rs", include_str!("drift/report.rs")),
        ("src/scan/mod.rs", include_str!("scan/mod.rs")),
    ] {
        for name in &retired {
            assert!(!text.contains(name.as_str()), "{label} 零命中：{name}");
        }
    }

    // 反证：其余 pub 面仍可命名且行为不变
    let severity = crate::drift_severity(crate::ArchiDriftKind::NoPath, false);
    assert_eq!(
        severity,
        crate::drift::report::ApiFindingSeverity::Warn,
        "drift_severity 根出口可用（`noPath` 恒 warn）"
    );
    assert_eq!(
        crate::drift::report::drift_fix_scope(crate::ArchiDriftKind::GlobImport),
        crate::drift::report::FixScope::Relation,
        "drift_fix_scope 十行零改动"
    );
    assert_eq!(
        crate::drift::report::api_fix_scope(crate::ArchiApiFindingKind::ApiMissing),
        crate::drift::report::FixScope::Schema,
        "api_fix_scope 十一行零改动"
    );
}

/// 边界（AC-2 · 源码自证）：`api/check.rs` 与 `api` 模块零配置读取（剔注释后零
/// `CheckConfig` / `load_config` / `ignore`）；`api::check` 签名与调用入参形态零改动
/// （产出由 `drift::check` 逐条消费并过滤，`api::check` 自身零配置）。
#[test]
fn api_check零配置读取() {
    for (label, source) in [
        ("api/check.rs", include_str!("api/check.rs")),
        ("api/mod.rs", include_str!("api/mod.rs")),
    ] {
        let code = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for banned in ["CheckConfig", "load_config", "ignore"] {
            assert!(
                !code.contains(banned),
                "{label} 零 `{banned}` 读取（契约判据面保持零配置）"
            );
        }
    }
    let api_mod = include_str!("api/mod.rs");
    assert!(
        api_mod.contains(
            "pub fn check(input: ApiCheckInput<'_>) -> Vec<crate::drift::report::ArchiApiFinding>"
        ),
        "api::check 签名零改动"
    );
    let drift = include_str!("drift/mod.rs");
    assert_eq!(
        drift
            .matches("for finding in crate::api::check(crate::api::ApiCheckInput {")
            .count(),
        1,
        "调用点单点且入参形态零改动（`api::check` 产出后逐条过滤）"
    );
}

// ---------------------------------------------------------------------------
// 契约同源（`Archi.schema.json` ↔ `edit/messages.rs` doc ↔ `lib.i.rs` 生成物）
// ---------------------------------------------------------------------------

/// 仓库根（`crates/core/archi` 上溯六层）——契约资产的读面基准。
fn repo_root() -> PathBuf {
    let mut root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for _ in 0..6 {
        root = root.parent().expect("archi crate 应位于仓库内的六层深处");
    }
    root.to_path_buf()
}

/// 边界（AC-1 / DD3 / DD4 · 契约同源）：`Archi.schema.json` 两处 description 与
/// `edit/messages.rs` doc / `lib.i.rs` 生成物逐字同句；`properties` 45 键（9 op + 36
/// 类型导出）与 `$defs` 154 项**零增删**（本批不得为 `plan_element_upsert` 新增键）。
#[test]
fn 契约同源两处description与键面零增删() {
    let path = foundation::layout::archi_models_dir(&repo_root())
        .join("Backend")
        .join("Core")
        .join("Archi.schema.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!("读接口定义失败（{}）：{error}", path.display());
    });
    let schema: serde_json::Value =
        serde_json::from_str(&text).expect("`Archi.schema.json` 应可解析");

    let properties = schema["properties"]
        .as_object()
        .expect("`properties` 为对象");
    assert_eq!(properties.len(), 45, "`properties` 45 键零增删");
    assert_eq!(
        properties
            .values()
            .filter(|value| value.get("x-function").is_some())
            .count(),
        9,
        "`x-function` 恰 9 个 op"
    );
    let defs = schema["$defs"].as_object().expect("`$defs` 为对象");
    assert_eq!(
        defs.len(),
        157,
        "`$defs` 157 项零增删（本批 +`ArchiModulePage` / `ArchiRollupGroup` 删旧关系详情类型一项）"
    );

    let criterion_text =
        "落点非法（缺 `file` / 逃出模型声明目录一级 / 目录缺席且 `create = false` / 改既有元素落点）";
    let target_invalid = defs["EditErrorKind"]["oneOf"]
        .as_array()
        .expect("`EditErrorKind.oneOf` 为数组")
        .iter()
        .find(|entry| entry["const"] == json!("TargetInvalid"))
        .expect("`TargetInvalid` 项在案");
    assert_eq!(
        target_invalid["description"],
        json!(criterion_text),
        "`EditErrorKind.TargetInvalid` description 与 DD3 逐字一致"
    );

    let create_text = "新建文件的显式许可（目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`；目录缺席时写盘消费面建出目录）";
    assert_eq!(
        defs["ElementSpec"]["properties"]["create"]["description"],
        json!(create_text),
        "`ElementSpec.create` description 与 DD4 逐字一致"
    );

    let messages = include_str!("edit/messages.rs");
    assert!(
        messages.contains(criterion_text),
        "`edit/messages.rs` 的 `TargetInvalid` doc 与 schema description 同句"
    );
    let generated = include_str!("lib.i.rs");
    assert!(
        generated.contains(criterion_text) && generated.contains(create_text),
        "`lib.i.rs` 生成物两行 doc 与 schema / messages.rs 同句"
    );
}

/// 边界（AC-5 / AC-8 · 契约同源）：本变更五处新增 / 修改条目在盘且与 `dto.rs` /
/// `contract.rs` / `lib.i.rs` 声明副本同名同句；`properties` 45 键 / `$defs` 157 项零增删；
/// `ArchiApiFindingKind.apiRefMissing` 描述句与 `drift/report.rs` doc 同文。
#[test]
fn 契约同源reexport五处与apiRefMissing描述句() {
    let path = foundation::layout::archi_models_dir(&repo_root())
        .join("Backend")
        .join("Core")
        .join("Archi.schema.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!("读接口定义失败（{}）：{error}", path.display());
    });
    let schema: serde_json::Value =
        serde_json::from_str(&text).expect("`Archi.schema.json` 应可解析");
    let properties = schema["properties"]
        .as_object()
        .expect("`properties` 为对象");
    let defs = schema["$defs"].as_object().expect("`$defs` 为对象");
    assert_eq!(properties.len(), 45, "`properties` 45 键零增删");
    assert_eq!(defs.len(), 157, "`$defs` 157 项零增删");

    // ① `ArchiReexportAlias`：三字段 + required
    assert_eq!(
        defs["ArchiReexportAlias"]["required"],
        json!(["name", "element", "alias"]),
        "`ArchiReexportAlias` 三字段皆 required"
    );
    // ② `OpReexport`：两字段 + required
    assert_eq!(
        defs["OpReexport"]["required"],
        json!(["target_fqn", "op"]),
        "`OpReexport` 两字段皆 required"
    );
    // ③ `ArchiInterfaceAsset.reexportedAs` + required（声明序收尾）
    let interface = &defs["ArchiInterfaceAsset"];
    assert_eq!(
        interface["properties"]["reexportedAs"]["items"]["$ref"],
        json!("#/$defs/ArchiReexportAlias"),
        "`reexportedAs` 是 `ArchiReexportAlias` 数组"
    );
    assert!(
        interface["required"]
            .as_array()
            .expect("required 为数组")
            .contains(&json!("reexportedAs")),
        "`reexportedAs` 进 required"
    );
    let interface_keys: Vec<&str> = interface["properties"]
        .as_object()
        .expect("`ArchiInterfaceAsset.properties` 为对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        interface_keys.last().copied(),
        Some("reexportedAs"),
        "声明序收尾（在 `abstract` 之后）：{interface_keys:?}"
    );
    // ④ `Contract.op_reexports` + required（尾部追加）
    let contract = &defs["Contract"];
    assert_eq!(
        contract["properties"]["op_reexports"]["additionalProperties"]["$ref"],
        json!("#/$defs/OpReexport"),
        "`op_reexports` 的值是 `OpReexport`"
    );
    assert!(
        contract["required"]
            .as_array()
            .expect("required 为数组")
            .contains(&json!("op_reexports")),
        "`op_reexports` 进 required"
    );
    // ⑤ `ContractOp.reexport`：`anyOf [OpReexport, null]`，非 required
    let contract_op = &defs["ContractOp"];
    assert_eq!(
        contract_op["properties"]["reexport"]["anyOf"],
        json!([{"$ref": "#/$defs/OpReexport"}, {"type": "null"}]),
        "`reexport` 是 `OpReexport | null`"
    );
    assert!(
        !contract_op["required"]
            .as_array()
            .expect("required 为数组")
            .contains(&json!("reexport")),
        "`reexport` 不进 required（非 reexport op 为 None）"
    );

    // 声明副本同源（手写体 `dto.rs` / `contract.rs` 与生成物 `lib.i.rs`）
    let dto_source = include_str!("dto.rs");
    for needle in [
        "pub struct ArchiReexportAlias",
        "pub reexported_as: Vec<ArchiReexportAlias>",
    ] {
        assert!(dto_source.contains(needle), "`dto.rs` 手写体在案：{needle}");
    }
    let contract_source = include_str!("api/contract.rs");
    for needle in [
        "pub struct OpReexport",
        "pub op_reexports: BTreeMap<String, OpReexport>",
        "pub reexport: Option<OpReexport>",
    ] {
        assert!(
            contract_source.contains(needle),
            "`contract.rs` 手写体在案：{needle}"
        );
    }
    let generated = include_str!("lib.i.rs");
    for needle in [
        "pub struct ArchiReexportAlias",
        "pub struct OpReexport",
        "pub reexported_as: Vec<ArchiReexportAlias>",
        "pub op_reexports: BTreeMap<String, OpReexport>",
        "pub reexport: Option<OpReexport>",
    ] {
        assert!(
            generated.contains(needle),
            "`lib.i.rs` 生成物与手写体同名同句：{needle}"
        );
    }

    // `apiRefMissing` 描述句：schema ⇄ `drift/report.rs` doc 同文
    let finding_kind = &defs["ArchiApiFindingKind"]["oneOf"];
    let api_ref_missing = finding_kind
        .as_array()
        .expect("oneOf 为数组")
        .iter()
        .find(|entry| entry["const"] == json!("apiRefMissing"))
        .expect("`apiRefMissing` 项在案");
    let description = api_ref_missing["description"]
        .as_str()
        .expect("description 为字符串");
    assert!(
        description.contains("射程含 `properties` 层外部 op 指针且目标类别须 Function"),
        "`apiRefMissing` 描述句含射程句：{description}"
    );
    let report_source = include_str!("drift/report.rs");
    assert!(
        report_source.contains(description),
        "`drift/report.rs` 的 doc 与 schema description 同文：{description}"
    );
}

/// 边界（AC-5 / AC-6 / AC-7 · 契约资产同源）：本批新增 / 删除条目在盘——`ArchiModulePage`
/// 在 `$defs` 与 `properties`、`ArchiRollupGroup` 只在 `$defs`（不进类型导出）、
/// `ArchiRelationDetail` 两面零命中；`lib.i.rs` 声明副本同形；schema / `Archi.md` 面地图 /
/// `resolve.rs` 零「一跳邻居」残留且改述汇总组语义；`properties` 45 / `$defs` 157 不变。
/// C14（回溯修补 · 第二轮）：`Archi.md` 的「名字级两桶」不变量按严格种类对账现状改口，
/// 全文零 `declared_names` 提及与零旧表述。
#[test]
fn 契约资产同源_模块页与汇总组在案且零一跳邻居残留() {
    let path = foundation::layout::archi_models_dir(&repo_root())
        .join("Backend")
        .join("Core")
        .join("Archi.schema.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!("读接口定义失败（{}）：{error}", path.display());
    });
    let schema: serde_json::Value =
        serde_json::from_str(&text).expect("`Archi.schema.json` 应可解析");
    let properties = schema["properties"]
        .as_object()
        .expect("`properties` 为对象");
    let defs = schema["$defs"].as_object().expect("`$defs` 为对象");
    assert_eq!(
        properties.len(),
        45,
        "`properties` 45 键不变（9 op + 36 类型导出）"
    );
    assert_eq!(defs.len(), 157, "`$defs` 157 项（删一增二）");

    assert!(
        defs.contains_key("ArchiModulePage"),
        "`ArchiModulePage` 进 `$defs`"
    );
    assert!(
        properties.contains_key("ArchiModulePage"),
        "`ArchiModulePage` 进 `properties`（类型导出 `$ref`）"
    );
    assert!(
        defs.contains_key("ArchiRollupGroup"),
        "`ArchiRollupGroup` 进 `$defs`"
    );
    assert!(
        !properties.contains_key("ArchiRollupGroup"),
        "`ArchiRollupGroup` 只在 `$defs`（不进 `properties` 类型导出）"
    );
    assert!(
        !defs.contains_key("ArchiRelationDetail")
            && !properties.contains_key("ArchiRelationDetail"),
        "`ArchiRelationDetail` 在 `$defs` / `properties` 两面零命中"
    );

    // 措辞改口：schema 三处 description 与 resolve op description 零「一跳邻居」残留
    let schema_text = serde_json::to_string(&schema).expect("序列化应成功");
    assert!(
        !schema_text.contains("一跳邻居"),
        "接口定义零「一跳邻居」残留"
    );
    for key in ["ResolveNeighbors", "ResolveNeighbor"] {
        let description = defs[key]["description"].as_str().unwrap_or_default();
        assert!(
            description.contains("汇总组"),
            "`{key}` 描述改述汇总组语义：{description}"
        );
    }
    let neighbors_description = defs["ResolveElement"]["properties"]["neighbors"]["description"]
        .as_str()
        .expect("`ResolveElement.neighbors` description 为字符串");
    assert!(
        neighbors_description.contains("汇总组"),
        "`ResolveElement.neighbors` 描述改述汇总组语义：{neighbors_description}"
    );
    let resolve_op = properties["resolve"]["x-function"]["description"]
        .as_str()
        .expect("`resolve` op description 为字符串");
    assert!(
        resolve_op.contains("汇总组"),
        "`resolve` op 描述改述汇总组：{resolve_op}"
    );

    // `Archi.md` 面地图：零「一跳邻居」残留，三行改口在位
    let doc_path = foundation::layout::archi_models_dir(&repo_root())
        .join("Backend")
        .join("Core")
        .join("Archi.md");
    let doc = fs::read_to_string(&doc_path)
        .unwrap_or_else(|error| panic!("读模块文档失败（{}）：{error}", doc_path.display()));
    assert!(!doc.contains("一跳邻居"), "`Archi.md` 零「一跳邻居」残留");
    assert!(
        doc.contains("subtree_slice") && doc.contains("subtree_rollup"),
        "面地图「图」行补邻域原语"
    );
    assert!(doc.contains("邻居汇总组"), "面地图「坐标」行改 rollup 措辞");

    // C14（回溯修补 · 第二轮）：「名字级两桶」不变量按严格种类对账现状改口——全文零
    // `declared_names` 提及、零「两桶与 drift 共用 / 求差入参是 apis ∪ types」旧表述；
    // 严格种类装配（`edge_used_for` + `api_buckets_by_kind` 四桶 / 两消费面同一装配）在位。
    assert!(
        !doc.contains("declared_names"),
        "`Archi.md` 全文零 `declared_names` 提及（并集单点零生产调用点）"
    );
    for retired in [
        "两桶与 drift 共用",
        "求差入参是 `apis ∪ types`",
        "求差入参是",
    ] {
        assert!(!doc.contains(retired), "`Archi.md` 旧表述零残留：{retired}");
    }
    let invariant_start = doc
        .find("名字级两桶")
        .expect("`Archi.md` 应含「名字级两桶」不变量");
    let invariant_end = doc[invariant_start..]
        .find("\n- ")
        .map(|offset| invariant_start + offset)
        .unwrap_or(doc.len());
    let invariant = &doc[invariant_start..invariant_end];
    for present in [
        "严格对账",
        "edge_used_for",
        "api_buckets_by_kind",
        "四桶",
        "两消费面",
        "共用同一装配",
        "按来源清单分组",
        "archi_trace(edge)",
    ] {
        assert!(
            invariant.contains(present),
            "「名字级两桶」不变量现状口径在位：{present}\n实际：{invariant}"
        );
    }

    // `resolve.rs`：模块头 / `MAX_NEIGHBORS` doc 零旧措辞，值仍 20
    let resolve_source = include_str!("resolve.rs");
    assert!(
        !resolve_source.contains("一跳邻居"),
        "`resolve.rs` 零「一跳邻居」残留"
    );
    assert!(
        resolve_source.contains("pub(crate) const MAX_NEIGHBORS: usize = 20;")
            || resolve_source.contains("const MAX_NEIGHBORS: usize = 20;"),
        "`MAX_NEIGHBORS = 20` 值不变"
    );

    // `lib.i.rs` 生成物声明副本：含新类型、零旧类型
    let generated = include_str!("lib.i.rs");
    assert!(
        generated.contains("pub struct ArchiModulePage")
            && generated.contains("pub struct ArchiRollupGroup"),
        "`lib.i.rs` 声明副本含两新类型"
    );
    assert!(
        !generated.contains("pub struct ArchiRelationDetail"),
        "`lib.i.rs` 零 `ArchiRelationDetail` 声明"
    );
}

/// 边界（AC-5 / AC-7 · 源码自证）：`api/naming.rs` / `drift/mod.rs` 两消费面措辞改口——
/// 剔注释起首行后旧符号（`archi_relation` / `relation_detail`）零命中；全文旧措辞
/// 「`archi_relation` 详情」与 `relation::relation_detail` 零命中；新措辞「漂移对账与
/// `archi_trace(edge)` 的 `edge_facts`」两文件在位；函数签名与判据代码零改动。
/// C14（回溯修补 · 第二轮）：`declared_names` doc 为单一现状口径（并集单点零生产调用点 /
/// `edge_used_for` + `api_buckets_by_kind` 严格种类装配 / `#[allow(dead_code)]` 保留），
/// 旧的自相矛盾两段零命中，属性与函数体逐字不动。
#[test]
fn 两消费面措辞_旧措辞零命中且新措辞在位() {
    let new_wording = "漂移对账与 `archi_trace(edge)` 的 `edge_facts`";
    for (label, source) in [
        ("api/naming.rs", include_str!("api/naming.rs")),
        ("drift/mod.rs", include_str!("drift/mod.rs")),
    ] {
        let code = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for banned in ["archi_relation", "relation_detail"] {
            assert!(
                !code.contains(banned),
                "{label} 判据代码零 `{banned}`（退役面只在注释里留说明）"
            );
        }
        for banned in [
            "`archi_relation` 详情",
            "archi_relation 详情",
            "relation::relation_detail",
        ] {
            assert!(!source.contains(banned), "{label} 旧措辞零命中：{banned}");
        }
        assert!(
            source.contains(new_wording),
            "{label} 新措辞在位：{new_wording}"
        );
    }

    let naming = include_str!("api/naming.rs");
    for signature in [
        "pub(crate) fn companion_map(contract: &Contract) -> BTreeMap<String, String> {",
        "pub(crate) fn verify_companions(contract: &Contract, schema: &Value) -> Result<(), ApiError> {",
    ] {
        assert_eq!(
            naming.matches(signature).count(),
            1,
            "`api/naming.rs` 函数签名零改动：{signature}"
        );
    }

    let drift = include_str!("drift/mod.rs");
    for signature in [
        "pub(crate) fn declared_names(apis: &[String], types: &[String]) -> Vec<String> {",
        "pub(crate) fn api_buckets_by_kind(\n    declared_apis: &[String],\n    declared_types: &[String],\n    used_apis: &[String],\n    used_types: &[String],\n) -> KindBuckets {",
    ] {
        assert_eq!(
            drift.matches(signature).count(),
            1,
            "`drift/mod.rs` 判据签名零改动：{signature}"
        );
    }

    // C14（回溯修补 · 第二轮）：`declared_names` doc 收成单一现状口径——并集单点
    // `apis ∪ types` 零生产调用点，两消费面走严格种类装配，`#[allow(dead_code)]` 保留为
    // 并集的单一定义点；旧的自相矛盾两段零命中，函数签名 / 函数体 / 属性逐字不动。
    let declared_doc = doc_block_before(drift, "#[allow(dead_code)]\npub(crate) fn declared_names");
    for present in [
        "零生产调用点",
        "edge_used_for",
        "api_buckets_by_kind",
        "#[allow(dead_code)]",
        "apis ∪ types",
        "apis` 在前、`types` 在后，各自原文序",
        "单一定义点",
        "跨清单同名在解析期已拒收",
    ] {
        assert!(
            declared_doc.contains(present),
            "`declared_names` doc 现状口径在位：{present}\n实际：{declared_doc}"
        );
    }
    for retired in ["共用本函数", "kind-blind", "属后续轮", "两桶只能按并集求差"]
    {
        assert!(
            !declared_doc.contains(retired),
            "`declared_names` doc 旧表述零命中：{retired}"
        );
    }
    assert_eq!(
        drift
            .matches(
                "#[allow(dead_code)]\npub(crate) fn declared_names(apis: &[String], types: &[String]) -> Vec<String> {\n    apis.iter().chain(types).cloned().collect()\n}"
            )
            .count(),
        1,
        "`declared_names` 属性与函数体逐字不动"
    );
    assert_eq!(
        drift.matches("declared_names").count(),
        1,
        "`declared_names` 零生产调用点（源码只在定义处出现一次）"
    );
}

// ---------------------------------------------------------------------------
// 契约面逐条在案（9 op + 157 具名类型）与契约资产同源（AC-8 / AC-9 / Q2）
// ---------------------------------------------------------------------------

/// 契约 `properties` 的 9 个 `x-function` op（声明序）。
const CONTRACT_OPS: [&str; 9] = [
    "is_identifier",
    "is_fqn",
    "resolve",
    "edge_facts",
    "trace_expand",
    "trace_path",
    "trace_subtree",
    "trace_edge",
    "load_config",
];

/// 契约 `$defs` 的 157 个具名类型（声明序；零纯引用别名）。
const CONTRACT_DEFS: [&str; 157] = [
    "ResolveInput",
    "ResolveReport",
    "ResolveModel",
    "ResolveCoverage",
    "ResolveMatch",
    "ResolveElement",
    "ResolveEntry",
    "ResolveAssets",
    "ResolveAsset",
    "ResolveAssetFiles",
    "ResolveAssetFile",
    "ResolveGaps",
    "ResolveNeighbors",
    "ResolveNeighbor",
    "ResolveRegion",
    "RegionEntry",
    "RegionPartial",
    "ExpandRequest",
    "PathRequest",
    "SubtreeRequest",
    "EdgeRequest",
    "TraceNode",
    "TopologyEdge",
    "FrontierNode",
    "TraceCounts",
    "ExpandReport",
    "PathReport",
    "SubtreeEdges",
    "SubtreeCounts",
    "SubtreeReport",
    "EdgeReport",
    "TraceOccurrence",
    "PairFacts",
    "PairDeclared",
    "TraceDirection",
    "ArchiDriftKind",
    "CheckConfig",
    "IgnoreRule",
    "ArchiDriftSuppressedEntry",
    "Ancestor",
    "ApiCheckInput",
    "ApiError",
    "ApiFindingSeverity",
    "ApiMeta",
    "ApiParam",
    "ApiSnapshot",
    "ApiStatus",
    "ApiSymbol",
    "ApiSymbolKind",
    "ApiType",
    "ArchiApiCheck",
    "ArchiApiFinding",
    "ArchiApiFindingKind",
    "ArchiApiMeta",
    "ArchiApiRef",
    "ArchiApiWriteOutcome",
    "ArchiAssetSet",
    "ArchiChangeSummary",
    "ArchiCheckStatus",
    "ArchiDependedBy",
    "ArchiDependsOn",
    "ArchiDiagnostic",
    "ArchiDiagnosticKind",
    "ArchiDocAsset",
    "ArchiDriftEntry",
    "ArchiDriftModel",
    "ArchiDriftOccurrence",
    "ArchiDriftReport",
    "ArchiElement",
    "ArchiElementBrief",
    "ArchiExcludedFile",
    "ArchiFileEntry",
    "ArchiFileTree",
    "ArchiGraph",
    "ArchiInterfaceAsset",
    "ArchiReexportAlias",
    "ArchiMatchedElement",
    "ArchiModuleDetail",
    "ArchiModulePage",
    "ArchiRollupGroup",
    "ArchiRelation",
    "ArchiResolvedEntry",
    "ArchiScanReport",
    "ArchiSearchResult",
    "ArchiTopologyAsset",
    "ArchiUnresolvedFile",
    "ArtifactDiff",
    "ArtifactWriter",
    "BootstrapDrafts",
    "CheckError",
    "CheckInput",
    "CommonRule",
    "ConfigError",
    "Contract",
    "ContractOp",
    "DeleteSet",
    "DependencyEdge",
    "Diagnostic",
    "EdgeMark",
    "EditError",
    "EditErrorKind",
    "EditWarning",
    "Element",
    "ElementFacts",
    "ElementKind",
    "ElementSpec",
    "EmitTarget",
    "EntryAbsence",
    "EntryForm",
    "EntryProblem",
    "EntryState",
    "ExcludeSet",
    "ExportKind",
    "ExportSurface",
    "FileEntryKind",
    "FileTreeMark",
    "FixScope",
    "FixTarget",
    "GeneratedFile",
    "GeneratedKind",
    "ImportBinding",
    "ImportFact",
    "Language",
    "Model",
    "ModelDiff",
    "ModelGraph",
    "ModelWrite",
    "ModuleRef",
    "NamedExport",
    "Neighborhood",
    "NodeMark",
    "OpReexport",
    "Owner",
    "OwnerIndex",
    "ParseOutcome",
    "Position",
    "Relation",
    "RelationSpec",
    "RelationTally",
    "Reorder",
    "RustError",
    "RustResolver",
    "ScanInput",
    "ScanOutcome",
    "SearchOutcome",
    "SearchScope",
    "SourceParser",
    "SourceSpan",
    "StarExport",
    "SymbolFace",
    "TomlParser",
    "TsResolver",
    "TypeDecl",
    "Visibility",
    "WriteAction",
    "WriteCounts",
    "WriteOutcome",
];

/// 读 `Archi.schema.json` 全文（路径经 `foundation::layout` 派生，零手拼 `.dev-team`）。
fn contract_text() -> String {
    let path = foundation::layout::archi_models_dir(&repo_root())
        .join("Backend")
        .join("Core")
        .join("Archi.schema.json");
    fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("读接口定义失败（{}）：{error}", path.display()))
}

/// 回归（AC-8 契约面逐条在案）：`Archi.schema.json` 的 9 个 `x-function` 键名与 157 个
/// `$defs` 键名逐条在案（声明序一致、零增删零改名）；整份契约文本过 `validate_schema`
/// ⇒ `Ok`（157 个条目在新适用性表与 R6 / R7 值位根下全数放行）；`reexports = []`；
/// `lib.i.rs` 生成物声明副本零新类型（源未变 ⇒ 零重生成）。
#[test]
fn 契约面九op与157具名类型逐条在案() {
    let text = contract_text();
    let schema: serde_json::Value =
        serde_json::from_str(&text).expect("`Archi.schema.json` 应可解析");

    let properties = schema["properties"]
        .as_object()
        .expect("`properties` 为对象");
    let mut sorted_declared: Vec<String> = properties
        .iter()
        .filter(|(_, value)| value.get("x-function").is_some())
        .map(|(name, _)| name.clone())
        .collect();
    sorted_declared.sort();
    let mut sorted_expected: Vec<String> =
        CONTRACT_OPS.iter().map(|name| (*name).to_owned()).collect();
    sorted_expected.sort();
    assert_eq!(
        sorted_declared, sorted_expected,
        "9 个 op 逐条在案（零增删零改名）"
    );

    let defs = schema["$defs"].as_object().expect("`$defs` 为对象");
    let mut sorted_declared_defs: Vec<String> = defs.keys().cloned().collect();
    sorted_declared_defs.sort();
    let mut sorted_expected_defs: Vec<String> = CONTRACT_DEFS
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    sorted_expected_defs.sort();
    assert_eq!(
        sorted_declared_defs, sorted_expected_defs,
        "157 个具名类型逐条在案（零增删零改名）"
    );

    // 声明序：JSON 文本里的出现序与清单逐条一致（`$defs` 段在前，`properties` 段在后）
    let mut cursor = 0usize;
    for name in CONTRACT_DEFS {
        let needle = format!("\"{name}\":");
        let offset = text[cursor..]
            .find(&needle)
            .unwrap_or_else(|| panic!("`$defs.{name}` 应在声明序的 {cursor} 字节之后出现"));
        cursor += offset + needle.len();
    }
    let defs_end = cursor;
    let mut op_cursor = defs_end;
    for name in CONTRACT_OPS {
        let needle = format!("\"{name}\":");
        let offset = text[op_cursor..]
            .find(&needle)
            .unwrap_or_else(|| panic!("op `{name}` 应在 `$defs` 段之后出现"));
        op_cursor += offset + needle.len();
    }

    let contract = crate::api::schema::validate_schema("Backend.Core.Archi", &text)
        .expect("整份契约文本过 `validate_schema` ⇒ Ok（157 条目全数放行）");
    assert_eq!(contract.ops.len(), 9, "9 个 op 全数解包");
    assert!(
        contract.reexports.is_empty() && contract.op_reexports.is_empty(),
        "`reexports = []`（零纯引用条目）"
    );
    assert_eq!(contract.types.len(), 157, "157 个具名类型落 `types` 面");

    let generated = include_str!("lib.i.rs");
    assert!(
        generated.contains("pub struct ArchiInterfaceAsset"),
        "`lib.i.rs` 生成物声明副本在案（源未变 ⇒ 零重生成）"
    );
    assert!(
        !generated.contains("pub struct Tags"),
        "容器条目是测试夹具概念，契约 `$defs` 里没有它（生成物零新类型）"
    );
}

/// 回归（AC-7 / AC-9 / Q2）：契约资产同源——`$defs.ArchiInterfaceAsset.description` 仍列
/// 六形状（后续债，本批 MUST NOT 顺手改契约）；`Archi.md` 的 C7 改口在盘（具名容器落点 +
/// 适用性两层同判 + 值形状只在条目层），旧句「数组与 map 没有具名落点」零命中；
/// `properties` 45 / `$defs` 157 零增删；crate 根出口面零随动。
#[test]
fn 契约资产同源容器口径与ArchiInterfaceAsset描述() {
    let text = contract_text();
    let schema: serde_json::Value =
        serde_json::from_str(&text).expect("`Archi.schema.json` 应可解析");
    let properties = schema["properties"]
        .as_object()
        .expect("`properties` 为对象");
    let defs = schema["$defs"].as_object().expect("`$defs` 为对象");
    assert_eq!(
        properties.len(),
        45,
        "`properties` 45 键（9 op + 36 类型导出）零增删"
    );
    assert_eq!(defs.len(), 157, "`$defs` 157 项零增删");

    let description = defs["ArchiInterfaceAsset"]["description"]
        .as_str()
        .expect("`ArchiInterfaceAsset.description` 为字符串");
    assert!(
        description.contains("`reexport` / `class` / `enum` / `variant` / `scalar` / `object`"),
        "契约 description 仍列六形状（Q2 后续债，本批零改动）：{description}"
    );
    assert!(
        !description.contains("`array` / `map`"),
        "本批 MUST NOT 顺手改契约 description：{description}"
    );
    let generated = include_str!("lib.i.rs");
    assert!(
        generated.contains("`reexport` / `class` / `enum` / `variant` / `scalar` / `object`"),
        "`lib.i.rs` 的声明副本 doc 与契约同文（零 diff 观察面）"
    );

    let doc_path = foundation::layout::archi_models_dir(&repo_root())
        .join("Backend")
        .join("Core")
        .join("Archi.md");
    let doc = fs::read_to_string(&doc_path)
        .unwrap_or_else(|error| panic!("读模块文档失败（{}）：{error}", doc_path.display()));
    for needle in [
        "具名落点是条目层容器",
        "`items`（必填）",
        "对象型 `additionalProperties`",
        "结构键适用性两层同判",
        "只在条目层",
    ] {
        assert!(
            doc.contains(needle),
            "`Archi.md` 的 C7 改口在盘：`{needle}`"
        );
    }
    for retired in ["没有具名落点", "只出现在值位"] {
        assert!(!doc.contains(retired), "`Archi.md` 旧句零命中：`{retired}`");
    }

    let lib_source = include_str!("lib.rs");
    for needle in [
        "pub mod api;",
        "pub use api::contract::is_identifier;",
        "pub use api::schema::validate_schema;",
    ] {
        assert!(
            lib_source.contains(needle),
            "crate 根出口面零随动：`{needle}`"
        );
    }
}
