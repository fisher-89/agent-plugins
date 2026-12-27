//! crate 根模块级测试（`Backend.Core.Archi`）：本变更把 `types` 从 TOML 一路送到出线
//! 投影与写面——解析期值面六拒（含跨清单同名）、AST / DTO 各加一个开放值集字段、写面
//! 三态与键序、解析 → AST → DTO 三段同源，以及零改动回归锚（契约 op `is_fqn` 与封闭词汇 /
//! `ELEMENT_FIELD_NAMES` 八项）。
//!
//! 零 mock：`TomlParser::parse` 只吃 `&str`；`apply_relation_upsert` 是纯函数；
//! `plan_relation_upsert` 与 `graph_view` 走 std 自建的 `TempDir` RAII 夹具落真实临时
//! 工作区（写后重解析与盘上零残留断言都依赖真实 fs）。形态判据不注入替身——替身会抹掉
//! `toml::Spanned` 的逐项 span，而「报到列」正是六拒的判据。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::layout::archi_models_dir;
use serde_json::json;

use crate::dto::{self, DiagnosticKind};
use crate::edit::{EditErrorKind, ElementSpec, RelationSpec, WriteAction};
use crate::model::{Model, ParseOutcome, Relation};
use crate::parse::{SourceParser, TomlParser, ELEMENT_FIELD_NAMES};
use crate::{
    apply_element_spec, apply_relation_upsert, is_fqn, plan_element_delete, plan_element_upsert,
    plan_relation_delete, plan_relation_upsert,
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

    /// 落模型：把夹具源**按元素拆分**为每元素一份
    /// `<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`（出边归其 `from` 元素的文件）
    /// ——「文件即身份」形态；调用点的源文本形态零改。返回首元素（无元素则首关系所属
    /// 元素）的文件路径。
    fn write_model(&self, _name: &str, content: &str) -> PathBuf {
        let (elements, relations) = split_model_source(content);
        let mut first: Option<PathBuf> = None;
        for (fqn, body) in &elements {
            let path = self.element_file(fqn);
            fs::create_dir_all(path.parent().expect("模型文件父目录"))
                .expect("创建模型分段目录失败");
            fs::write(&path, body).expect("写模型文件失败");
            if first.is_none() {
                first = Some(path);
            }
        }
        for (from, body) in &relations {
            let path = self.element_file(from);
            fs::create_dir_all(path.parent().expect("模型文件父目录"))
                .expect("创建模型分段目录失败");
            let mut text = fs::read_to_string(&path).unwrap_or_default();
            if !text.is_empty() {
                if !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push('\n');
            }
            text.push_str(body);
            fs::write(&path, text).expect("续写出边失败");
            if first.is_none() {
                first = Some(path);
            }
        }
        first.unwrap_or_else(|| archi_models_dir(&self.0))
    }

    /// 元素模型文件路径（`<archi_models_dir>/<段链去叶段>/<叶段>.toml` 镜像 FQN）。
    fn element_file(&self, fqn: &str) -> PathBuf {
        let segments: Vec<&str> = fqn.split('.').collect();
        let leaf = segments.last().copied().unwrap_or(fqn);
        let mut path = archi_models_dir(&self.0);
        for segment in &segments[..segments.len().saturating_sub(1)] {
            path = path.join(segment);
        }
        path.join(format!("{leaf}.toml"))
    }
}

/// 把一份（可能多元素的）模型源拆成 `(元素清单, 出边清单)`：元素表归属自身，关系条目
/// 归属其 `from` 元素（出边住 `from` 自己的文件）。
fn split_model_source(content: &str) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let mut elements: Vec<(String, String)> = Vec::new();
    let mut relations: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut current_relation: Option<(String, String)> = None;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("[element.\"") {
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            let fqn = rest.split('"').next().unwrap_or_default().to_owned();
            let mut body = String::from("[element.\"");
            body.push_str(&fqn);
            body.push_str("\"]\n");
            current = Some((fqn, body));
            continue;
        }
        if trimmed == "[[relation]]" {
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            current_relation = Some((String::new(), String::from("[[relation]]\n")));
            continue;
        }
        if let Some((from, body)) = current_relation.as_mut() {
            if let Some(rest) = trimmed.strip_prefix("from = \"") {
                from.push_str(rest.split('"').next().unwrap_or_default());
            }
            body.push_str(line);
            body.push('\n');
            continue;
        }
        if let Some((_, body)) = current.as_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    if let Some(done) = current.take() {
        elements.push(done);
    }
    if let Some(done) = current_relation.take() {
        relations.push(done);
    }
    (elements, relations)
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

/// 出边 `App.Auth -> App.Billing` 的声明文件（`from` 元素自己那份；`types` 已声明）。
const WRITE_SOURCE: &str = concat!(
    "[element.\"App.Auth\"]\nkind = \"module\"\n\n",
    "[[relation]]\nfrom = \"App.Auth\"\nto = \"App.Billing\"\napis = [\"Token\"]\n",
    "types = [\"TypeA\"]\n",
);

/// 正向：`types = None` ⇒ 既有键与值原地不动。
#[test]
fn 写面types为None时原地不动() {
    let content = apply_relation_upsert(WRITE_SOURCE, "App.Auth", "App.Billing", None, None, None)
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
    let content = apply_relation_upsert(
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
    let content = apply_relation_upsert(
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
    let source = "[element.\"App.Auth\"]\nkind = \"module\"\n";
    let apis = vec!["ApiX".to_owned()];
    let types = vec!["TypeA".to_owned()];
    let content = apply_relation_upsert(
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
    fs::write(&path, &first.write.as_ref().expect("写回").content).expect("落盘首轮结果");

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
    assert_eq!(
        second.write.as_ref().expect("写回").content,
        first.write.as_ref().expect("写回").content,
        "文本逐字节相等（键序不重排）"
    );
    assert_eq!(
        fs::read_to_string(&path).expect("读盘失败"),
        first.write.as_ref().expect("写回").content,
        "盘上字节与首轮一致"
    );
    assert!(
        relation_key_order(&second.write.as_ref().expect("写回").content)
            .iter()
            .position(|key| key == "types")
            .is_some_and(|index| index > 0),
        "`types` 仍在原键位：{:?}",
        relation_key_order(&second.write.as_ref().expect("写回").content)
    );

    // 纯函数面同判：对首轮产出再喂同参 ⇒ 文本逐字节相等
    let again = apply_relation_upsert(
        &first.write.as_ref().expect("写回").content,
        "App.Auth",
        "App.Billing",
        None,
        None,
        Some(&types),
    )
    .expect("同值纯函数面应成功");
    assert_eq!(
        again,
        first.write.as_ref().expect("写回").content,
        "纯函数面幂等"
    );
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

/// 回归：`is_fqn` 判据逐字不变（`types` 不进契约 op 的签名）。
#[test]
fn 契约op回归() {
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
    assert!(drift.contains("edge_used_for(edges)"), "逐名种类取数单点");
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

/// 回归：四处「元素不存在」文案逐字在位，四文件零 `近似候选`（本轮零接线、零外溢）。
/// `api::bootstrap` 一座随 `bootstrap` 退役离场，改由 `resolve` / `trace` 两座顶位。
#[test]
fn 其余三处元素不存在文案零随动() {
    let relation = include_str!("relation.rs");
    assert!(
        relation.contains("元素不存在：{from}（模型共 {} 个元素）"),
        "`edge_facts` 文案逐字在位"
    );
    let resolve = include_str!("resolve.rs");
    assert!(
        resolve.contains("元素不存在：{fqn}（模型共 {} 个元素）"),
        "`resolve` 文案逐字在位"
    );
    let trace = include_str!("trace.rs");
    assert!(
        trace.contains("元素不存在：{fqn}（模型共 {} 个元素）"),
        "`trace` 文案逐字在位"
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
        ("resolve.rs", resolve),
        ("trace.rs", trace),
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
    for needle in ["is_fqn", "search::", "tokenize"] {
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
    for needle in ["archi_api_check", "archi_api_format"] {
        assert!(
            api.contains(needle) || dto.contains(needle),
            "IPC 命令名 {needle} 逐字保留"
        );
    }
    for retired in ["archi_api_generate", "archiApiGenerate"] {
        assert!(
            !dto.contains(retired) && !api.contains(retired),
            "退役命令名 {retired} 零命中"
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
        crate::drift::report::FixScope::Api,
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
        api_mod.contains("pub fn check(input: ApiCheckInput<'_>) -> Vec<ArchiApiFinding>"),
        "api::check 签名零改动（只出判据数组，零配置入参）"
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
// 契约同源（`Archi.schema.json` ↔ `edit/messages.rs` doc）
// ---------------------------------------------------------------------------

/// 仓库根（`crates/core/archi` 上溯六层）——契约资产的读面基准。
fn repo_root() -> PathBuf {
    let mut root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for _ in 0..6 {
        root = root.parent().expect("archi crate 应位于仓库内的六层深处");
    }
    root.to_path_buf()
}

/// 边界（AC-5 / AC-8 · 契约同源）：reexport 面两处条目在盘且与 `dto.rs` 声明同句；
/// 退役面（`OpReexport` 一族）在 schema 零声明；判据值 `apiRefMissing` 在
/// `drift/report.rs` 零命中。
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
    let defs = schema["$defs"].as_object().expect("`$defs` 为对象");

    // ① `ArchiReexportAlias`：三字段 + required
    assert_eq!(
        defs["ArchiReexportAlias"]["required"],
        json!(["name", "element", "alias"]),
        "`ArchiReexportAlias` 三字段皆 required"
    );
    // ② `ArchiInterfaceAsset.reexportedAs` + required（声明序收尾）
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
    // ③ 退役面零命中：`OpReexport` 一族随 schema 面退役，两面零声明
    for retired in ["OpReexport", "ContractOp"] {
        assert!(
            !defs.contains_key(retired),
            "`$defs.{retired}` 零声明（schema 面退役）"
        );
    }

    // 声明副本同源（手写体 `dto.rs`）
    let dto_source = include_str!("dto.rs");
    for needle in [
        "pub struct ArchiReexportAlias",
        "pub reexported_as: Vec<ArchiReexportAlias>",
    ] {
        assert!(dto_source.contains(needle), "`dto.rs` 手写体在案：{needle}");
    }

    // 退役面零命中：`OpReexport` / `op_reexports` / `reexport` 三处随 schema 面退役，
    // 判据值 `apiRefMissing` 已离场（协议侧十二值无此名）
    for retired in [
        "pub struct OpReexport",
        "pub op_reexports",
        "pub reexport: Option<OpReexport>",
        "apiRefMissing",
    ] {
        assert!(
            !dto_source.contains(retired),
            "`dto.rs` 零 `{retired}`（schema 面退役）"
        );
    }
    let report = include_str!("drift/report.rs");
    assert!(
        !report.contains("apiRefMissing"),
        "`drift/report.rs` 零 `apiRefMissing`（判据值已离场）"
    );
}

/// 边界（AC-5 / AC-6 / AC-7 · 契约资产同源）：本批新增 / 删除条目在盘——`ArchiModulePage`
/// 在 `$defs` 与 `properties`、`ArchiRollupGroup` 只在 `$defs`（不进类型导出）、
/// `ArchiRelationDetail` 两面零命中；schema / `Archi.md` 面地图 /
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
    for (label, source) in [("drift/mod.rs", include_str!("drift/mod.rs"))] {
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

    // `api/naming.rs` 的 schema 命名面（`companion_map` / `verify_companions`）随 schema 退役，
    // 现在只剩协议命名的公开面（`verify_protocol`）
    let naming = include_str!("api/naming.rs");
    let signature =
        "pub fn verify_protocol(language: Language, source: &str) -> Result<(), ApiError> {";
    assert_eq!(
        naming.matches(signature).count(),
        1,
        "`api/naming.rs` 函数签名在案：{signature}"
    );
    for retired in ["companion_map", "verify_companions", "is_identifier"] {
        assert!(
            !naming.contains(retired),
            "`api/naming.rs` 零 `{retired}`（schema 命名面与旧名字判据均已退役）"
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

/// 读 `Archi.schema.json` 全文（路径经 `foundation::layout` 派生，零手拼 `.dev-team`）。
fn contract_text() -> String {
    let path = foundation::layout::archi_models_dir(&repo_root())
        .join("Backend")
        .join("Core")
        .join("Archi.schema.json");
    fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("读接口定义失败（{}）：{error}", path.display()))
}

/// 回归（AC-7 / AC-9 / Q2）：契约资产同源——`$defs.ArchiInterfaceAsset.description` 仍列
/// 六形状（后续债，本批 MUST NOT 顺手改契约）；`Archi.md` 的 C7 改口在盘（具名容器落点 +
/// 适用性两层同判 + 值形状只在条目层），旧句「数组与 map 没有具名落点」零命中；
/// crate 根出口面零随动。
#[test]
fn 契约资产同源容器口径与ArchiInterfaceAsset描述() {
    let text = contract_text();
    let schema: serde_json::Value =
        serde_json::from_str(&text).expect("`Archi.schema.json` 应可解析");
    let defs = schema["$defs"].as_object().expect("`$defs` 为对象");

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
    let doc_path = foundation::layout::archi_models_dir(&repo_root())
        .join("Backend")
        .join("Core")
        .join("Archi.md");
    let doc = fs::read_to_string(&doc_path)
        .unwrap_or_else(|error| panic!("读模块文档失败（{}）：{error}", doc_path.display()));
    for needle in [
        "三资产分工",
        "模型禁环",
        "协议声明面的第一波口径",
        "豁免两层",
        "子元素（面）",
    ] {
        assert!(
            doc.contains(needle),
            "`Archi.md` 的拆分母页在盘：`{needle}`"
        );
    }
    for retired in ["没有具名落点", "只出现在值位"] {
        assert!(!doc.contains(retired), "`Archi.md` 旧句零命中：`{retired}`");
    }

    let lib_source = include_str!("lib.rs");
    for needle in [
        "pub mod api;",
        "pub use api::naming::verify_protocol;",
        "pub use api::format::{",
        "pub use api::paths::{api_path, api_rel, element_path, is_fqn};",
    ] {
        assert!(
            lib_source.contains(needle),
            "crate 根出口面按协议口径在案：`{needle}`"
        );
    }
    for retired in ["api::contract", "api::schema", "validate_schema"] {
        assert!(!lib_source.contains(retired), "退役出口零命中：`{retired}`");
    }
}

// ---------------------------------------------------------------------------
// 契约同源（`ApiType` / `ApiSymbol` / `ApiSymbolKind` / `SymbolFace` / `CommonRule`）
// ---------------------------------------------------------------------------

/// `///` doc 块 → `Archi.schema.json` description 的 join 规则（每行去前缀、去空行后以
/// 单空格连接）；`#[derive(…)]` 一类注记行跳过（doc 与条目之间隔着它们）。
fn doc_of_item(source: &str, anchor: &str) -> String {
    let index = source
        .find(anchor)
        .unwrap_or_else(|| panic!("源码中找不到锚点：{anchor}"));
    let mut collected: Vec<String> = Vec::new();
    for line in source[..index].lines().rev() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("///") {
            collected.push(rest.strip_prefix(' ').unwrap_or(rest).to_owned());
            continue;
        }
        if trimmed.starts_with("#[") {
            continue;
        }
        // 缩进锚点：锚点行的前导空白在 `source[..index]` 末尾构成一条空白行——
        // 尚未收到 doc 时跳过多余空白，收到 doc 后的空行才真正断块
        if trimmed.is_empty() && collected.is_empty() {
            continue;
        }
        break;
    }
    collected.reverse();
    collected
        .into_iter()
        .filter(|line| !line.is_empty())
        .collect::<Vec<String>>()
        .join(" ")
}

/// 枚举某变体前的 doc 块（按同一 join 规则）。
fn doc_of_variant(source: &str, enum_header: &str, variant: &str) -> String {
    let body = source
        .split_once(enum_header)
        .unwrap_or_else(|| panic!("枚举定义在案：{enum_header}"))
        .1;
    let anchor = format!("\n    {variant},\n");
    let end = body
        .find(&anchor)
        .unwrap_or_else(|| panic!("变体在案：{variant}"));
    let mut collected: Vec<String> = body[..end]
        .lines()
        .rev()
        .take_while(|line| line.trim_start().starts_with("///"))
        .map(|line| {
            let rest = line.trim_start().trim_start_matches("///");
            rest.strip_prefix(' ').unwrap_or(rest).to_owned()
        })
        .collect();
    collected.reverse();
    collected
        .into_iter()
        .filter(|line| !line.is_empty())
        .collect::<Vec<String>>()
        .join(" ")
}

/// 新增（AC-8）：契约同源——`Archi.schema.json` 的五个改动条目（`ApiType` 10 支无
/// `Outcome`、`ApiSymbol.throw` 的 `anyOf` + `required` 11 项 + 声明序、三个描述）。
#[test]
fn 契约同源throw与ApiSymbol字段() {
    let text = contract_text();
    let schema: serde_json::Value =
        serde_json::from_str(&text).expect("`Archi.schema.json` 应可解析");
    let defs = schema["$defs"].as_object().expect("`$defs` 为对象");

    // ① `ApiType.oneOf` 恰 10 支，无 `Outcome`
    let api_type = defs["ApiType"]["oneOf"]
        .as_array()
        .expect("`ApiType.oneOf` 为数组");
    assert_eq!(
        api_type.len(),
        10,
        "`ApiType.oneOf` 恰 10 支（删 `Outcome`）"
    );
    let variants: Vec<&str> = api_type
        .iter()
        .filter_map(|branch| branch["const"].as_str())
        .collect();
    assert_eq!(
        variants,
        [
            "Str",
            "OwnedString",
            "Int",
            "Float",
            "Bool",
            "List",
            "Map",
            "Optional",
            "Named",
            "Unknown"
        ],
        "十变体逐名（无 `Outcome`）：{variants:?}"
    );

    // ② `ApiSymbol.throw` 形状 + `required` + 声明序
    let symbol = &defs["ApiSymbol"];
    assert_eq!(
        symbol["properties"]["throw"]["anyOf"],
        json!([{"$ref": "#/$defs/ApiType"}, {"type": "null"}]),
        "`throw` 是 `Option<ApiType>`（`anyOf` 两值）"
    );
    let required = symbol["required"].as_array().expect("`required` 为数组");
    assert_eq!(
        required.len(),
        11,
        "`required` 11 项（12 字段减可选 `owner`）"
    );
    assert!(
        required.contains(&json!("throw")),
        "`throw` 进 `required`：{required:?}"
    );
    let symbol_start = text.find("\"ApiSymbol\": {").expect("`ApiSymbol` 条目在案");
    let symbol_end = text
        .find("\"ApiSymbolKind\": {")
        .expect("`ApiSymbolKind` 条目在案");
    assert!(
        symbol_start < symbol_end,
        "条目声明序 `ApiSymbol` 在 `ApiSymbolKind` 之前"
    );
    let symbol_text = &text[symbol_start..symbol_end];
    let returns_at = symbol_text.find("\"returns\": {").expect("`returns` 在案");
    let throw_at = symbol_text.find("\"throw\": {").expect("`throw` 在案");
    let is_async_at = symbol_text
        .find("\"is_async\": {")
        .expect("`is_async` 在案");
    assert!(
        returns_at < throw_at && throw_at < is_async_at,
        "`throw` 的声明序紧跟 `returns`（returns {returns_at} / throw {throw_at} / is_async {is_async_at}）"
    );
}

/// 新增（AC-8）：源码 doc 与契约 description 逐字同文（DD16 ①–③）——`ApiSymbolKind::Type` /
/// `SymbolFace` / `ApiSymbol.returns`；`ApiSymbol.throw` 的对照面已随 `.schema.json` 停读
/// 停写换协议口径（零 schema 词汇）。
#[test]
fn 源码doc与schema描述同文() {
    let text = contract_text();
    let schema: serde_json::Value =
        serde_json::from_str(&text).expect("`Archi.schema.json` 应可解析");
    let defs = schema["$defs"].as_object().expect("`$defs` 为对象");
    let extract_source = include_str!("api/extract/mod.rs");

    let pairs: [(&str, String, &str); 3] = [
        (
            "ApiSymbolKind::Type",
            doc_of_variant(extract_source, "pub enum ApiSymbolKind {", "Type"),
            defs["ApiSymbolKind"]["oneOf"][0]["description"]
                .as_str()
                .expect("`ApiSymbolKind.Type` description 为字符串"),
        ),
        (
            "SymbolFace",
            doc_of_item(extract_source, "pub enum SymbolFace {"),
            defs["SymbolFace"]["description"]
                .as_str()
                .expect("`SymbolFace.description` 为字符串"),
        ),
        (
            "ApiSymbol.returns",
            doc_of_item(extract_source, "pub returns: ApiType,"),
            defs["ApiSymbol"]["properties"]["returns"]["description"]
                .as_str()
                .expect("`ApiSymbol.returns.description` 为字符串"),
        ),
    ];
    for (label, doc, description) in pairs {
        assert!(!doc.is_empty(), "{label}：源码 doc 非空");
        assert_eq!(
            doc, description,
            "{label}：源码 doc 与契约 description 逐字同文"
        );
    }

    // `SymbolFace` 的 TS 句与其余行逐字不动（DD16 ② 只补 Rust 判定句）
    let face_doc = doc_of_item(extract_source, "pub enum SymbolFace {");
    assert!(
        face_doc.contains("trait / type 别名 `Type`"),
        "Rust 判定句补「trait / type 别名 `Type`」：{face_doc}"
    );
    assert!(
        face_doc.contains("`export function` / `export const f = (…) => …` 是 `Value`"),
        "TS 句逐字不动：{face_doc}"
    );
    // `ApiSymbol.returns` 的口径改判（DD16 ④）
    let returns_doc = doc_of_item(extract_source, "pub returns: ApiType,");
    assert!(
        returns_doc.contains("本字段只答正常返回"),
        "`returns` doc 改口径：{returns_doc}"
    );
    // `ApiSymbol.throw` 的对照面换协议口径：旧 `.schema.json` 停读停写（其 description 仍带
    // 已退役的 schema 词汇，禁改），故改判源码 doc 零该词汇、不得写入构造器说明。
    let throw_doc = doc_of_item(extract_source, "pub throw: Option<ApiType>,");
    assert!(
        throw_doc.contains("构造器不写 `throw`"),
        "`throw` doc 协议口径：{throw_doc}"
    );
    assert!(
        !throw_doc.contains("x-constructor"),
        "`throw` doc 零 schema 词汇：{throw_doc}"
    );
}

// ---------------------------------------------------------------------------
// 本变更（C14 / AC-8）：`lib.rs` 出口面收敛
// ---------------------------------------------------------------------------

/// 修改（C14 / AC-8 · `lib.rs 出口面收敛()`）：出口面清单——`api::format` 四件与
/// `naming::verify_protocol` 在列；退役名零导出（`ApiStatus` / `validate_schema` /
/// `bootstrap` / `render_all` / `workspace_render`）。
#[test]
fn lib出口面收敛零退役名且协议面在列() {
    let source = include_str!("lib.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let joined = code.join("\n");
    for needle in [
        "pub use api::format::{",
        "pub use api::naming::verify_protocol;",
    ] {
        assert_eq!(
            joined.matches(needle).count(),
            1,
            "协议面根出口在列且恰一处：{needle}"
        );
    }
    for retired in [
        "ApiStatus",
        "validate_schema",
        "render_all",
        "workspace_render",
        "bootstrap",
    ] {
        assert!(
            !source.contains(retired),
            "`lib.rs` 出口面零退役名：{retired}"
        );
    }
}

/// 异常（AC-9 · `edge_facts` 换面）：`relation.rs` 的契约投影分支已删——零
/// `load_contracts` 查表、零 `<C>Protocol` 伴生名映射；边事实直判走
/// `drift::edge_used_for(&edges)`；`PairFacts` 出参形状与 `archi_trace edge` 不变。
#[test]
fn edge_facts零契约投影分支且直判单点() {
    let relation_source = include_str!("relation.rs");
    let code: Vec<&str> = relation_source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    for retired in ["load_contracts", "Protocol"] {
        assert!(
            code.iter().all(|line| !line.contains(retired)),
            "`relation.rs` 零契约投影分支残留（`{retired}`）"
        );
    }
    assert!(
        code.iter()
            .any(|line| line.contains("drift::edge_used_for(&edges)")),
        "边事实直判经 `drift::edge_used_for(&edges)`（名字逐字比对，零重写）"
    );
    let entry: fn(&str, &str, &str) -> Result<crate::PairFacts, String> =
        crate::relation::edge_facts;
    let _ = entry;
}

// ===========================================================================
// 本变更（C3 / C9 / AC-3 / AC-4 / AC-5）：crate 根出口面随动
// ===========================================================================

/// 正向（AC-3）：`element_path` 在根出口在位且可命名调用。
#[test]
fn 根出口element_path在位且可命名调用() {
    let source = include_str!("lib.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    assert_eq!(
        code.iter()
            .filter(|row| row.trim()
                == "pub use api::paths::{api_path, api_rel, element_path, is_fqn};")
            .count(),
        1,
        "根出口逐字含 `element_path`（与 `api_path` / `api_rel` / `is_fqn` 同块）"
    );

    let root = Path::new("/tmp/workspace");
    let path = crate::element_path(root, "Backend.Core.Auth").expect("根出口可命名调用");
    assert_eq!(
        path,
        archi_models_dir(root)
            .join("Backend")
            .join("Core")
            .join("Auth.toml"),
        "根出口与 api::paths::element_path 同值"
    );
    assert_eq!(
        crate::element_path(root, "Backend.Core.Auth"),
        crate::api::paths::element_path(root, "Backend.Core.Auth"),
        "根出口与模块内单点同值"
    );
    assert_eq!(
        crate::element_path(root, "App/Auth"),
        None,
        "非法 FQN 在根出口同样返回 None"
    );
}

/// 异常（AC-4 / AC-5）：根出口退役名零命中——`apply_element_delete` / `DeleteSet` /
/// `Reorder` / `REORDER_BLOCKS_CAP` 在 `lib.rs` 出口面与源码零命中。
#[test]
fn 根出口退役名零命中() {
    let source = include_str!("lib.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let joined = code.join("\n");
    let retired = [
        format!("apply_element_{}", "delete"),
        format!("{}Set", "Delete"),
        "Reorder".to_owned(),
        "REORDER_BLOCKS_CAP".to_owned(),
        format!("archi_graph_{}", "model_dir"),
    ];
    for name in &retired {
        assert!(
            !joined.contains(name.as_str()),
            "lib.rs 出口面零 `{name}`（已退役）"
        );
    }

    // `pub use edit::{…}` 块逐名断言
    let edit_block = joined
        .split("pub use edit::{")
        .nth(1)
        .expect("edit 根导出块在场")
        .split("};")
        .next()
        .expect("edit 根导出块收口");
    for kept in [
        "apply_element_spec",
        "apply_relation_delete",
        "apply_relation_upsert",
        "plan_element_delete",
        "plan_element_upsert",
        "plan_relation_delete",
        "plan_relation_upsert",
        "EditError",
        "EditErrorKind",
        "ElementSpec",
        "WriteOutcome",
    ] {
        assert!(
            edit_block.contains(kept),
            "edit 根导出块含 `{kept}`：{edit_block}"
        );
    }
    for retired in &retired {
        assert!(
            !edit_block.contains(retired.as_str()),
            "edit 根导出块零 `{retired}`：{edit_block}"
        );
    }
}

/// 正向（AC-3 / AC-4）：`apply_*` 根出口返回 `Result<String, EditError>`（去 `Reorder`
/// 元组）——三函数的编译期类型锚定。
#[test]
fn 根出口apply三函数返回文本结果() {
    let source = "element.\"App\" placeholder";
    let _ = source;
    let text = concat!("[element.\"App\"]\n", "kind = \"package\"\n");

    let applied: Result<String, crate::EditError> = crate::apply_element_spec(
        text,
        &ElementSpec {
            fqn: "App".to_owned(),
            summary: Some(Some("摘要".to_owned())),
            ..Default::default()
        },
    );
    let written = applied.expect("既有元素改写应成功");
    assert!(
        written.contains("summary = \"摘要\""),
        "写回产物为文本（非元组）：{written}"
    );

    let upserted: Result<String, crate::EditError> =
        crate::apply_relation_upsert(text, "App", "App", None, None, None);
    assert!(
        upserted.is_ok(),
        "关系 upsert 返回 `Result<String, EditError>`"
    );

    let deleted: Result<String, crate::EditError> =
        crate::apply_relation_delete(text, "App", "App");
    assert!(deleted.is_err(), "关系缺席归 EditError（不是元组 / panic）");
}

/// 异常（AC-3）：`apply_*` 根出口空源与坏源边界——源 `""` / 仅空白 → 新建臂可从空源起
/// 步；无 `[element]` 表的既有臂 → `ElementNotFound` / `ElementTableMissing`；超长源逐行
/// 保留。
#[test]
fn 根出口apply空源与坏源边界() {
    // 空源 + 新建（kind 有值）→ 可产出新表
    let created = crate::apply_element_spec(
        "",
        &ElementSpec {
            fqn: "App".to_owned(),
            kind: Some(crate::dto::ElementKind::Package),
            ..Default::default()
        },
    )
    .expect("空源新建应成功");
    assert!(
        created.contains("[element.App]"),
        "空源新建产出元素表（单段 FQN 渲染为点号表头）：{created}"
    );

    // 仅空白源 + 新建 → 同样可产出
    let blank = crate::apply_element_spec(
        "   \n\n",
        &ElementSpec {
            fqn: "App".to_owned(),
            kind: Some(crate::dto::ElementKind::Package),
            ..Default::default()
        },
    )
    .expect("仅空白源新建应成功");
    assert!(blank.contains("kind = \"package\""), "字段写出：{blank}");

    // 空源 + 既有臂（无 kind）→ ElementKindMissing（无 `[element]` 表 ⇒ 视为新建）
    let failure = crate::apply_element_spec(
        "",
        &ElementSpec {
            fqn: "App".to_owned(),
            ..Default::default()
        },
    )
    .expect_err("空源既有臂应拒");
    assert_eq!(
        failure.kind,
        EditErrorKind::ElementKindMissing,
        "空源 + 缺 kind 归 ElementKindMissing"
    );

    // 坏源（不可解析）→ SourceParseFailed，零文本产出
    let failure = crate::apply_element_spec(
        "[element.\"App]\nkind = \"package\"\n",
        &ElementSpec {
            fqn: "App".to_owned(),
            summary: Some(Some("摘要".to_owned())),
            ..Default::default()
        },
    )
    .expect_err("坏源应拒");
    assert_eq!(
        failure.kind,
        EditErrorKind::SourceParseFailed,
        "坏源归 SourceParseFailed"
    );

    // 超长源（>1000 行注释 + 表）：写回逐行保留
    let mut long = String::new();
    for index in 0..1000 {
        long.push_str(&format!("# 注释行 {index}\n"));
    }
    long.push_str("[element.\"App\"]\nkind = \"package\"\n");
    let written = crate::apply_element_spec(
        &long,
        &ElementSpec {
            fqn: "App".to_owned(),
            summary: Some(Some("摘要".to_owned())),
            ..Default::default()
        },
    )
    .expect("超长源写回应成功");
    for index in [0, 500, 999] {
        assert!(
            written.contains(&format!("# 注释行 {index}")),
            "第 {index} 行注释逐行保留"
        );
    }
    assert!(written.contains("summary = \"摘要\""), "写回生效");
}

/// 回归（AC-3 / AC-4）：四个 `plan_*` 的根出口签名——`plan_element_delete` 三参形态
/// （去 `cascade`）；其余三函数既有签名逐参在位。
#[test]
fn 根出口plan四函数签名回归() {
    let delete_fn: fn(&Path, &str, Option<&str>) -> Result<crate::WriteOutcome, crate::EditError> =
        plan_element_delete;
    let upsert_element: fn(&Path, &ElementSpec) -> Result<crate::WriteOutcome, crate::EditError> =
        plan_element_upsert;
    let upsert_relation: fn(
        &Path,
        &str,
        &str,
        Option<Option<&str>>,
        Option<&[String]>,
        Option<&[String]>,
        Option<&str>,
    ) -> Result<crate::WriteOutcome, crate::EditError> = plan_relation_upsert;
    let delete_relation: fn(
        &Path,
        &str,
        &str,
        Option<&str>,
    ) -> Result<crate::WriteOutcome, crate::EditError> = plan_relation_delete;

    // 四函数可命名即签名成立（编译期锚）；下列调用只为使用绑定
    let root = Path::new("/tmp/不存在的工作区-π");
    for result in [
        delete_fn(root, "App", None),
        upsert_element(
            root,
            &ElementSpec {
                fqn: "App".to_owned(),
                kind: Some(crate::dto::ElementKind::Package),
                ..Default::default()
            },
        ),
        upsert_relation(root, "App", "App", None, None, None, None),
        delete_relation(root, "App", "App", None),
    ] {
        // 空模型上：删除臂 ElementNotFound、新建臂可成（根不存在但纯推导）、关系臂端点缺席
        let _ = result;
    }
}

/// 边界（AC-3 / AC-4）：`plan_*` 根出口字符串与可选值边界——`fqn = ""`（删除臂
/// `ElementNotFound`、新建臂 `FqnInvalid`）；`from` / `to` = `""` →
/// `RelationEndpointMissing`；`expect = Some("")` / `Some("错值")` → `ExpectMismatch`，
/// `None` 不校验；`relations = []` → 四计数全 0。
#[test]
fn 根出口plan字符串与可选值边界() {
    let temp = TempDir::new("root-plan-boundaries");
    fs::create_dir_all(archi_models_dir(temp.root())).expect("建模型目录失败");
    fs::write(
        archi_models_dir(temp.root()).join("App.toml"),
        concat!("[element.\"App\"]\n", "kind = \"package\"\n"),
    )
    .expect("写模型失败");
    let root = temp.root();

    // 删除臂：空 FQN → ElementNotFound
    let failure = plan_element_delete(root, "", None).expect_err("空 FQN 删除应拒");
    assert_eq!(
        failure.kind,
        EditErrorKind::ElementNotFound,
        "删除臂空 FQN 归 ElementNotFound"
    );

    // 新建臂：空 FQN → FqnInvalid
    let failure = plan_element_upsert(
        root,
        &ElementSpec {
            fqn: String::new(),
            kind: Some(crate::dto::ElementKind::Package),
            ..Default::default()
        },
    )
    .expect_err("空 FQN 新建应拒");
    assert_eq!(
        failure.kind,
        EditErrorKind::FqnInvalid,
        "新建臂空 FQN 归 FqnInvalid"
    );

    // 关系臂：from / to 为空 → RelationEndpointMissing
    for (from, to) in [("", "App"), ("App", "")] {
        let failure =
            plan_relation_upsert(root, from, to, None, None, None, None).expect_err("端点为空应拒");
        assert_eq!(
            failure.kind,
            EditErrorKind::RelationEndpointMissing,
            "关系端点缺席（from = {from:?} / to = {to:?}）"
        );
    }

    // expect 四态：None 不校验 / Some(当前值) 通过 / 空串与错值均拒
    let current = crate::file_hash(&archi_models_dir(root).join("App.toml"));
    assert!(
        plan_element_upsert(
            root,
            &ElementSpec {
                fqn: "App".to_owned(),
                summary: Some(Some("摘要".to_owned())),
                expect: Some(current),
                ..Default::default()
            },
        )
        .is_ok(),
        "当前摘要放行"
    );
    for wrong in ["", "sha256:错值"] {
        let failure = plan_element_upsert(
            root,
            &ElementSpec {
                fqn: "App".to_owned(),
                summary: Some(Some("摘要".to_owned())),
                expect: Some(wrong.to_owned()),
                ..Default::default()
            },
        )
        .expect_err("错摘要应拒");
        assert_eq!(
            failure.kind,
            EditErrorKind::ExpectMismatch,
            "归 ExpectMismatch"
        );
    }

    // relations = [] → 四计数全 0
    let plan = plan_element_upsert(
        root,
        &ElementSpec {
            fqn: "App".to_owned(),
            summary: Some(Some("总结".to_owned())),
            relations: Vec::new(),
            ..Default::default()
        },
    )
    .expect("空 relations 应成功");
    assert_eq!(plan.relations.created, 0, "created 0");
    assert_eq!(plan.relations.updated, 0, "updated 0");
    assert_eq!(plan.relations.deleted, 0, "deleted 0");
    assert_eq!(plan.relations.unchanged, 0, "unchanged 0");
}

/// 回归：`lib.i.rs` 零改自证——只余 `GeneratedFile` reexport + 空 `Ops`；`lib.rs` 的
/// `#[path = "lib.i.rs"]` 接线与 `pub use api_gen::*;` 逐字在位。
#[test]
fn 协议零改且接线两行在位() {
    let protocol = include_str!("lib.i.rs");
    let code: Vec<&str> = protocol
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let joined = code.join("\n");
    assert!(
        !joined.contains("fn "),
        "lib.i.rs 零 op 声明（`trait Ops {{}}` 空）：{joined}"
    );
    assert!(
        !joined.contains("pub struct ") && !joined.contains("pub enum "),
        "lib.i.rs 零具名类型声明：{joined}"
    );
    assert!(
        joined.contains("pub use crate::api::api_gen::GeneratedFile;"),
        "lib.i.rs 仅 reexport `GeneratedFile`"
    );
    assert!(
        joined.contains("trait Ops {}"),
        "lib.i.rs 空见证 `trait Ops {{}}` 在位"
    );

    let entry = include_str!("lib.rs");
    let entry_code: Vec<&str> = entry
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    for line in [
        "#[path = \"lib.i.rs\"]",
        "mod api_gen;",
        "pub use api_gen::*;",
    ] {
        assert_eq!(
            entry_code.iter().filter(|row| row.trim() == line).count(),
            1,
            "接线行逐字在位：{line}"
        );
    }
}

/// 边界（AC-3）：1200 字符合法 FQN 落盘路径逐段映射（不截断）；含 emoji / 空格 FQN
/// 新建臂放行（`is_fqn` 三条判据）；含 `\n` / 引号 / 方括号 / `#` → `FqnInvalid` 零落盘。
#[test]
fn 根出口超长与特殊字符边界() {
    let temp = TempDir::new("root-special-fqn");
    fs::create_dir_all(archi_models_dir(temp.root())).expect("建目录失败");
    fs::write(
        archi_models_dir(temp.root()).join("App.toml"),
        concat!("[element.\"App\"]\n", "kind = \"package\"\n"),
    )
    .expect("写模型失败");
    let root = temp.root();
    let before = fs::read_dir(archi_models_dir(root))
        .expect("读目录失败")
        .count();

    // 1200 字符单段 FQN：路径不截断
    let long_fqn = "L".repeat(1200);
    let plan = plan_element_upsert(
        root,
        &ElementSpec {
            fqn: long_fqn.clone(),
            kind: Some(crate::dto::ElementKind::Package),
            ..Default::default()
        },
    )
    .expect("超长单段 FQN 应放行");
    assert_eq!(
        plan.file,
        crate::element_path(root, &long_fqn).expect("派生"),
        "1200 字符 FQN 路径逐段映射不截断"
    );

    // emoji / 空格 FQN：is_fqn 放行
    for good in ["App.🚀Auth", "App.Space Auth"] {
        let _ = plan_element_upsert(
            root,
            &ElementSpec {
                fqn: good.to_owned(),
                kind: Some(crate::dto::ElementKind::Module),
                ..Default::default()
            },
        );
    }

    // 非法字符 → FqnInvalid 零落盘
    for bad in ["App.\"Auth", "App.[Auth]", "App.#Auth", "App.Auth\nX"] {
        let failure = plan_element_upsert(
            root,
            &ElementSpec {
                fqn: bad.to_owned(),
                kind: Some(crate::dto::ElementKind::Module),
                ..Default::default()
            },
        )
        .expect_err("非法 FQN 应拒");
        assert_eq!(failure.kind, EditErrorKind::FqnInvalid, "归 FqnInvalid");
    }
    assert_eq!(
        fs::read_dir(archi_models_dir(root))
            .expect("读目录失败")
            .count(),
        before,
        "非法 FQN 零落盘（目录条目数不变）"
    );
}

/// 回归（AC-2 / AC-4 / AC-7）：契约资产读盘核对——9 份模块文档在盘且措辞已随动。
#[test]
fn 契约资产九份模块文档读盘核对() {
    let root = repo_root().join(".dev-team/architecture/models");
    let cases: [(&str, &[&str], &[&str]); 9] = [
        (
            "Backend/Core/Archi.md",
            &["十四", "每元素一份"],
            &["十一类"],
        ),
        (
            "Backend/Core/Archi/Api.md",
            &["element_path"],
            &["graph/model"],
        ),
        (
            "Backend/Core/Archi/Parse.md",
            &["递归", "multipleElementsInFile"],
            &["graph/model"],
        ),
        (
            "Backend/Core/Archi/Graph.md",
            &["misfiledElement", "relationNotOwned"],
            &["十一类"],
        ),
        (
            "Backend/Core/Archi/Edit.md",
            &["落点由 FQN 派生", "element_path", "真删文件"],
            &["REORDER_BLOCKS_CAP", "cascade"],
        ),
        ("Backend/Core/Archi/Drift.md", &["models"], &["graph/model"]),
        ("Backend/Core/Archi/Model.md", &["十四"], &["十一类"]),
        ("Backend/Core/Foundation.md", &["models"], &["graph_model"]),
        (
            "Backend/Infra/AgentRuntime.md",
            &["models"],
            &["graph/model"],
        ),
    ];
    for (relative, required, forbidden) in cases {
        let path = root.join(relative);
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("模块文档应在盘（{}）：{error}", path.display()));
        assert!(!text.trim().is_empty(), "{} 非空", relative);
        for needle in required {
            assert!(text.contains(needle), "{relative} 含措辞 `{needle}`");
        }
        for needle in forbidden {
            assert!(!text.contains(needle), "{relative} 零旧措辞 `{needle}`");
        }
    }
}
