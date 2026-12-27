//! `archi` 的封闭词汇三面一致性（crate 级集成测试）：进程内诊断集 / DTO 投影串 /
//! 枚举全值词表三面相等，词汇值域封闭，以及「投影零改写」与「空态 vs 停摆态」的
//! 可区分性。
//!
//! 零 mock：真实临时目录 + 真实 `parse_dir` / `ModelGraph::build` / `dto::*` 组合
//! （三面同源即被测语义，任何一层替身都会抹掉判据）；不读 `bindings.ts` 产物、不
//! 依赖 IPC runtime。

#![allow(non_snake_case)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use archi::dto::{self, DiagnosticKind, EdgeMark, ElementKind, NodeMark, SearchScope};
use archi::graph::ModelGraph;
use archi::parse;
use serde_json::Value;

// ---------------------------------------------------------------------------
// 真实临时目录（crate 无 tempfile dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-vocabulary-test-{}-{}-{}",
            std::process::id(),
            unique,
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(".dev-team/architecture/models")).expect("建模型声明目录失败");
        TempDir(dir)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    /// 写一份模型声明：`relative` 取 `<FQN 段链去叶段>/<叶段>.toml`（每元素一份、
    /// 目录镜像 FQN），落 `<root>/.dev-team/architecture/models/` 之下。
    fn write_model(&self, relative: &str, content: &str) {
        let path = self.0.join(".dev-team/architecture/models").join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("建模型分段目录失败");
        }
        fs::write(&path, content).expect("写模型文件失败");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 封闭词汇全值清单（测试内字面量镜像：多一值或少一值即红）。
const ELEMENT_KINDS: [&str; 3] = ["package", "module", "composite"];
const DIAGNOSTIC_KINDS: [&str; 14] = [
    "syntaxError",
    "missingField",
    "invalidValue",
    "unknownField",
    "duplicateElement",
    "cycle",
    "dependsOnAncestor",
    "unknownReference",
    "orphanHierarchy",
    "outsidePath",
    "duplicatePath",
    "multipleElementsInFile",
    "misfiledElement",
    "relationNotOwned",
];
const EDGE_MARKS: [&str; 4] = ["none", "unfulfilled", "crossKind", "exempt"];
const NODE_MARKS: [&str; 2] = ["none", "unfulfilled"];
const SEARCH_SCOPES: [&str; 3] = ["elements", "doc", "all"];

/// 枚举线值（`serde_json` 单值序列化）。
fn line_of<T: serde::Serialize>(value: T) -> String {
    serde_json::to_value(value)
        .expect("序列化成功")
        .as_str()
        .expect("线值为字符串")
        .to_owned()
}

/// 全词汇语料：十四类结构诊断各一坏点（parser 免费五 + parse 自实现一 + graph
/// 自实现八）；每元素一份 `<FQN 段链去叶段>/<叶段>.toml`（对位文件零 `misfiledElement`，
/// 出边住 `from` 自己的文件）。
fn all_vocabulary_corpus(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    // ① syntaxError（parser 免费五之一）：非法 TOML（表头漏闭合）
    temp.write_model(
        "Broken.toml",
        "[element.\"App]
kind = \"package\"
",
    );
    // ② missingField：缺必填 `kind`
    temp.write_model(
        "App/Missing.toml",
        "[element.\"App.Missing\"]
",
    );
    // ③ invalidValue：`kind` 不在封闭三值内
    temp.write_model(
        "App/Invalid.toml",
        "[element.\"App.Invalid\"]
kind = \"pakage\"
",
    );
    // ④ unknownField：拼错的键
    temp.write_model(
        "App/Unknown.toml",
        "[element.\"App.Unknown\"]
kind = \"module\"
gatte = \"x\"
",
    );
    // ⑤ duplicateElement：跨文件重复声明同一 FQN（字典序靠后的一份被点名）
    temp.write_model(
        "App/Dup.toml",
        "[element.\"App.Dup\"]
kind = \"module\"
",
    );
    temp.write_model(
        "App/Dup2.toml",
        "[element.\"App.Dup\"]
kind = \"composite\"
",
    );
    // ⑥ outsidePath（I4）：入口越界
    temp.write_model(
        "App/Ranged.toml",
        concat!(
            "[element.\"App.Ranged\"]
kind = \"module\"
",
            "entry = \"crates/y/src/lib.rs\"
path = [\"crates/x/\"]
",
        ),
    );
    // ⑦ duplicatePath（I7）：同一归一路径被两个元素声明
    temp.write_model(
        "App/DupA.toml",
        "[element.\"App.DupA\"]
kind = \"module\"
path = [\"dup/\"]
",
    );
    temp.write_model(
        "App/DupB.toml",
        "[element.\"App.DupB\"]
kind = \"module\"
path = [\"dup/\"]
",
    );
    // ⑧ misfiledElement：文件身份错位（`App.Right` 声明在 `App/Wrong.toml`）
    temp.write_model(
        "App/Wrong.toml",
        "[element.\"App.Right\"]
kind = \"module\"
",
    );
    // ⑨ multipleElementsInFile（parse 自实现一）：单文件两个元素表
    temp.write_model(
        "App/Multi.toml",
        concat!(
            "[element.\"App.MultiA\"]
kind = \"module\"

",
            "[element.\"App.MultiB\"]
kind = \"module\"
",
        ),
    );
    // ⑩ relationNotOwned：出边不住 `from` 自己的文件（`App.Owner` 住在 `App/Owner.toml`）
    temp.write_model(
        "App/Owner.toml",
        "[element.\"App.Owner\"]
kind = \"module\"
",
    );
    temp.write_model(
        "App/Other.toml",
        concat!(
            "[element.\"App.Other\"]
kind = \"module\"

",
            "[[relation]]
from = \"App.Owner\"
to = \"App.Other\"
",
        ),
    );
    // ⑪-⑭ 图面四类：cycle / dependsOnAncestor / unknownReference / orphanHierarchy
    temp.write_model(
        "App.toml",
        "[element.\"App\"]
kind = \"package\"
",
    );
    temp.write_model(
        "App/Cycle1.toml",
        concat!(
            "[element.\"App.Cycle1\"]
kind = \"module\"

",
            "[[relation]]
from = \"App.Cycle1\"
to = \"App.Cycle2\"
",
        ),
    );
    temp.write_model(
        "App/Cycle2.toml",
        concat!(
            "[element.\"App.Cycle2\"]
kind = \"module\"

",
            "[[relation]]
from = \"App.Cycle2\"
to = \"App.Cycle1\"
",
        ),
    );
    temp.write_model(
        "App/Ancestor.toml",
        concat!(
            "[element.\"App.Ancestor\"]
kind = \"composite\"

",
            "[[relation]]
from = \"App.Ancestor\"
to = \"App\"
",
        ),
    );
    temp.write_model(
        "App/Ref.toml",
        concat!(
            "[element.\"App.Ref\"]
kind = \"module\"

",
            "[[relation]]
from = \"App.Ref\"
to = \"App.Ghost\"
",
        ),
    );
    temp.write_model(
        "App/Orphan/Child.toml",
        "[element.\"App.Orphan.Child\"]
kind = \"module\"
",
    );
    temp
}

/// 健康全值语料：三种元素种类 × 关系（边 / 节点标记）；每元素一份对位文件。
fn healthy_vocabulary_corpus(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    temp.write_model(
        "App.toml",
        "[element.\"App\"]
kind = \"package\"
",
    );
    temp.write_model(
        "App/Domain.toml",
        "[element.\"App.Domain\"]
kind = \"composite\"
",
    );
    temp.write_model(
        "App/Domain/Module.toml",
        concat!(
            "[element.\"App.Domain.Module\"]
kind = \"module\"

",
            "[[relation]]
from = \"App.Domain.Module\"
to = \"App.Billing\"
",
        ),
    );
    temp.write_model(
        "App/Domain/Module/Component.toml",
        "[element.\"App.Domain.Module.Component\"]
kind = \"module\"
",
    );
    temp.write_model(
        "App/Group.toml",
        "[element.\"App.Group\"]
kind = \"composite\"
",
    );
    temp.write_model(
        "App/Billing.toml",
        "[element.\"App.Billing\"]
kind = \"composite\"
",
    );
    temp
}

/// 进程内诊断面：解析诊断 ∪ 图自实现诊断 → 线值集合。
fn diagnostic_face(root: &Path) -> BTreeSet<String> {
    let outcome = parse::parse_dir(root);
    let mut kinds: BTreeSet<String> = outcome
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.kind.as_str().to_owned())
        .collect();
    let graph = ModelGraph::build(outcome.model.clone());
    kinds.extend(
        graph
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.kind.as_str().to_owned()),
    );
    kinds
}

/// 检索 JSON 串中出现的词汇字面量（值面：只收已知词汇表内的命中）。
fn vocabulary_in(value: &Value, vocabulary: &[&str]) -> BTreeSet<String> {
    let mut found: BTreeSet<String> = BTreeSet::new();
    fn walk(value: &Value, vocabulary: &[&str], found: &mut BTreeSet<String>) {
        match value {
            Value::String(text) if vocabulary.contains(&text.as_str()) => {
                found.insert(text.clone());
            }
            Value::String(_) => {}
            Value::Array(items) => {
                for item in items {
                    walk(item, vocabulary, found);
                }
            }
            Value::Object(map) => {
                for item in map.values() {
                    walk(item, vocabulary, found);
                }
            }
            _ => {}
        }
    }
    walk(value, vocabulary, &mut found);
    found
}

/// 缺失词汇点名（「新增 kind 而语料未加坏点」的可读失败面）。
fn missing_vocabulary(observed: &BTreeSet<String>, expected: &[&str]) -> Result<(), String> {
    let missing: Vec<&str> = expected
        .iter()
        .copied()
        .filter(|name| !observed.contains(*name))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("语料缺失词汇：{}", missing.join(" / ")))
    }
}

// ---------------------------------------------------------------------------
// 三面词汇集一致
// ---------------------------------------------------------------------------

/// 正向：三面（进程内诊断 / DTO 投影串 / 枚举全值词表）词汇集相等，失败时点名
/// 缺失词汇。
#[test]
fn 三面词汇集相等且缺失即点名() {
    let temp = all_vocabulary_corpus("three-face");
    let process_face = diagnostic_face(temp.root());
    let graph = dto::graph_view(temp.root()).expect("停摆态仍 Ok");
    let dto_face = vocabulary_in(
        &serde_json::to_value(&graph).expect("序列化成功"),
        &DIAGNOSTIC_KINDS,
    );
    let vocabulary_face: BTreeSet<String> = DiagnosticKind::ALL
        .iter()
        .map(|kind| kind.as_str().to_owned())
        .collect();

    assert_eq!(
        vocabulary_face.len(),
        DIAGNOSTIC_KINDS.len(),
        "枚举全值数 == 词表条目数"
    );
    assert_eq!(process_face, vocabulary_face, "进程内诊断面 == 枚举词表");
    assert_eq!(dto_face, vocabulary_face, "DTO 投影串面 == 枚举词表");
    assert_eq!(
        missing_vocabulary(&process_face, &DIAGNOSTIC_KINDS),
        Ok(()),
        "全词汇语料覆盖十四值"
    );
}

/// 边界：封闭词汇值域逐组断言（多一值 / 少一值即红；`NodeMark` 不含结构错值）。
#[test]
fn 封闭词汇值域十组() {
    let element_kinds: Vec<&str> = [
        ElementKind::Package,
        ElementKind::Module,
        ElementKind::Composite,
    ]
    .into_iter()
    .map(ElementKind::as_str)
    .collect();
    assert_eq!(element_kinds, ELEMENT_KINDS.to_vec());

    let diagnostics: Vec<&str> = DiagnosticKind::ALL
        .iter()
        .map(|kind| DiagnosticKind::as_str(*kind))
        .collect();
    assert_eq!(diagnostics, DIAGNOSTIC_KINDS.to_vec());

    assert_eq!(
        vec![
            line_of(EdgeMark::None),
            line_of(EdgeMark::Unfulfilled),
            line_of(EdgeMark::CrossKind),
            line_of(EdgeMark::Exempt)
        ],
        EDGE_MARKS.to_vec()
    );
    assert_eq!(
        vec![line_of(NodeMark::None), line_of(NodeMark::Unfulfilled)],
        NODE_MARKS.to_vec(),
        "节点标记恰两值（结构错不入标记，D6）"
    );
    assert!(
        !NODE_MARKS.contains(&"cycle") && !NODE_MARKS.contains(&"orphanHierarchy"),
        "结构错值不在节点标记词汇内"
    );
    assert_eq!(
        vec![
            line_of(SearchScope::Elements),
            line_of(SearchScope::Doc),
            line_of(SearchScope::All)
        ],
        SEARCH_SCOPES.to_vec()
    );
}

/// 异常：语料少一类诊断而词表有 14 值 → 集合不等即红，错误消息列出缺失词汇。
#[test]
fn 新增词汇未同步即点名缺失() {
    let temp = all_vocabulary_corpus("missing-vocab");
    let process_face = diagnostic_face(temp.root());
    let mut observed = process_face.clone();
    observed.remove("orphanHierarchy");
    let error = missing_vocabulary(&observed, &DIAGNOSTIC_KINDS).expect_err("缺一值应红");
    assert!(
        error.contains("orphanHierarchy"),
        "错误消息列出缺失词汇: {error}"
    );
    assert_eq!(
        missing_vocabulary(&process_face, &DIAGNOSTIC_KINDS),
        Ok(()),
        "对照臂：全量语料无缺失"
    );
}

/// 正向：健康全值语料 → 元素种类三值、边 / 节点标记 `none` 均经 DTO
/// 投影串可观测（第三面在元素 / 关系维度的等价断言）。
#[test]
fn 投影串覆盖元素种类与标记词汇() {
    let temp = healthy_vocabulary_corpus("healthy-vocab");
    let graph = dto::graph_view(temp.root()).expect("健康模型 Ok");
    assert!(graph.diagnostics.is_empty(), "健康语料零诊断");
    let value = serde_json::to_value(&graph).expect("序列化成功");

    let kinds = vocabulary_in(&value, &ELEMENT_KINDS);
    assert_eq!(
        kinds,
        ELEMENT_KINDS.iter().map(|k| (*k).to_owned()).collect()
    );
    let marks = vocabulary_in(&value, &["none"]);
    assert_eq!(marks.len(), 1, "本期边 / 节点标记恒 none");
}

// ---------------------------------------------------------------------------
// 三面同源计数 + 投影零改写 + 空态可区分
// ---------------------------------------------------------------------------

/// 正向：同一语料下 DTO 元素字段与图查询逐一相同（单点构建 + 投影零改写）。
#[test]
fn 三面同源计数与声明位置逐字相同() {
    let temp = healthy_vocabulary_corpus("same-source");
    let detail = dto::module_detail(temp.root(), "App.Domain.Module").expect("元素在场");
    let outcome = parse::parse_dir(temp.root());
    let graph = ModelGraph::build(outcome.model.clone());
    let element = graph
        .model()
        .element("App.Domain.Module")
        .expect("模型侧元素在场");

    assert_eq!(
        detail.depends_on.len(),
        graph.depends_on("App.Domain.Module").len(),
        "出边条数同源"
    );
    assert_eq!(
        detail.depended_by.len(),
        graph.depended_by("App.Domain.Module").len(),
        "入边条数同源"
    );
    assert_eq!(
        detail.children.len(),
        graph.children("App.Domain.Module").len(),
        "子元素条数同源"
    );
    assert_eq!(
        detail.element.model_file, element.file,
        "modelFile 与 Model::element 字段逐字相同"
    );
    assert_eq!(
        detail.element.model_line, element.line,
        "modelLine 与 Model::element 字段逐字相同"
    );
    assert_eq!(detail.element.fqn, element.fqn);
}

/// 边界：元素无 `path` / `docs` / `summary` / `metadata` 时 DTO 串含显式
/// `[]` / `null` / `{}`（字段不省略、不填占位串）。
#[test]
fn 投影零改写显式空值四字段() {
    let temp = healthy_vocabulary_corpus("explicit-empty");
    let graph = dto::graph_view(temp.root()).expect("Ok");
    let value = serde_json::to_value(&graph).expect("序列化成功");
    let empty = value["elements"]
        .as_array()
        .expect("元素数组")
        .iter()
        .find(|element| element["fqn"] == serde_json::json!("App"))
        .expect("App 在场");
    assert_eq!(empty["path"], serde_json::json!([]), "path 显式空数组");
    assert_eq!(
        empty["metadata"],
        serde_json::json!({}),
        "metadata 显式空表"
    );
    assert_eq!(
        empty["summary"],
        serde_json::json!(null),
        "summary 显式 null"
    );
    assert!(
        empty.as_object().expect("对象").contains_key("summary"),
        "字段不省略"
    );

    // 元素侧无入口文档 → 详情里 doc 为显式 null
    let detail = dto::module_detail(temp.root(), "App").expect("Ok");
    assert!(detail.doc.is_none());
    let detail_value = serde_json::to_value(&detail).expect("序列化成功");
    assert_eq!(detail_value["doc"], serde_json::Value::Null);
}

/// 边界：空模型（零元素零关系零诊断）→ 三数组皆空且 `diagnostics` 空；含一个坏点
/// → 三数组皆空但 `diagnostics` 非空（判据 = `diagnostics` 非空，无布尔位）。
#[test]
fn 空模型与停摆态可区分() {
    let empty = TempDir::new("empty-model");
    let graph = dto::graph_view(empty.root()).expect("Ok");
    assert!(graph.elements.is_empty() && graph.relations.is_empty());
    assert!(graph.diagnostics.is_empty(), "空模型零诊断");

    let halted = TempDir::new("halted-model");
    // 落点镜像 FQN（`models/App/Auth.toml`）：只触发 `orphanHierarchy`（`App` 未声明），
    // 不因文件身份错位再叠一条 `misfiledElement`（它排在输出序首位）。
    halted.write_model(
        "App/Auth.toml",
        "[element.\"App.Auth\"]\nkind = \"composite\"\n",
    );
    let graph = dto::graph_view(halted.root()).expect("Ok");
    assert!(graph.elements.is_empty() && graph.relations.is_empty());
    assert!(!graph.diagnostics.is_empty(), "停摆判据 = diagnostics 非空");

    let value = serde_json::to_value(&graph).expect("序列化成功");
    assert_eq!(
        value["diagnostics"]
            .as_array()
            .expect("诊断数组")
            .first()
            .expect("首条诊断")["kind"],
        serde_json::json!("orphanHierarchy"),
        "线面 kind 为 camelCase 词"
    );
    assert!(
        value.get("halted").is_none(),
        "无布尔停摆位（判据只有 diagnostics）"
    );
}

// ===========================================================================
// `doc` 面词汇三面（枚举 / `ALL` / 线格式词）与退役词汇组
//
// `ArchiApiFindingKind` 十二值、`ApiFindingSeverity` 二值、`ArchiDriftKind` 十值：线格式词
// 与 `ALL` 逐值对拍（金样与 IPC 面都只认这一份词表）；文档种类 / 文档来源 / 警告种类三组
// 词汇随文档关联能力退役，观察项词汇（`ArchiObservationKind` 一族）随观察桶退役，
// 零引用零定义。
// ===========================================================================

/// 正向：`ArchiApiFindingKind` 十二值——`ALL` 逐值 `as_str` 两两不等，序列化值与 `as_str`
/// 逐值相等（`doc` 组只剩 `docMissing` 一词，`schema` 组单成员 `schemaMissing`；
/// `apiSignatureMismatch` 退役、`apiRelationMismatch` 补位）。
#[test]
fn 契约判据十二值三面对拍() {
    use archi::drift::report::ArchiApiFindingKind;

    assert_eq!(
        ArchiApiFindingKind::ALL.len(),
        12,
        "十二值清单（新增 `protocolUnlinked`；`apiMissing` 换面、`apiUnfulfilled` 同名换义）"
    );
    let mut words = Vec::new();
    for kind in ArchiApiFindingKind::ALL {
        let word = kind.as_str();
        assert_eq!(
            serde_json::to_value(kind).expect("序列化成功"),
            serde_json::json!(word),
            "{word} 的 serde 线形与 as_str 一致"
        );
        let back: ArchiApiFindingKind =
            serde_json::from_value(serde_json::json!(word)).expect("反序列化成功");
        assert_eq!(back, kind, "{word} 往返逐值相等");
        words.push(word);
    }
    assert!(
        words.contains(&"docMissing"),
        "`docMissing` 在案：{words:?}"
    );
    assert!(
        words.contains(&"apiRelationMismatch"),
        "`apiRelationMismatch` 补位（关系名字 / 类别）：{words:?}"
    );
    for retired in [
        "docNotFound",
        "apiDocMissing",
        "apiReexportDrift",
        "apiSignatureMismatch",
        "apiConstructorDeclared",
        "apiRefMissing",
        "schemaMissing",
    ] {
        assert!(
            !words.contains(&retired),
            "退役词零残留：{retired} / {words:?}"
        );
        for (label, source) in [
            ("report.rs", include_str!("../src/drift/report.rs")),
            ("config.rs", include_str!("../src/drift/config.rs")),
        ] {
            assert!(
                !source.contains(retired),
                "{label} 零退役判据词 `{retired}`（枚举 / ALL / as_str / 豁免键表）"
            );
        }
    }
    let mut unique = words.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 12, "十二词两两不等：{words:?}");
    assert_eq!(
        ArchiApiFindingKind::ALL[0],
        ArchiApiFindingKind::ApiEntryMissing,
        "既有词序零漂移（首项不变）"
    );
}

/// 正向 / 异常：`ApiFindingSeverity` 二值——`ALL` 逐值线词 `warn` / `error`，
/// `severity()` 的返回值 ∈ `ALL`（十二值逐值验证），零 `off` 档残留。
#[test]
fn 档位二值封闭且severity落在其上() {
    use archi::drift::report::{severity, ApiFindingSeverity, ArchiApiFindingKind};

    assert_eq!(ApiFindingSeverity::ALL.len(), 2, "档位二值（off 已退役）");
    let words: Vec<&str> = ApiFindingSeverity::ALL
        .iter()
        .map(|severity| severity.as_str())
        .collect();
    assert_eq!(words, vec!["warn", "error"], "二值线词");

    // 档位是「类别 × 元素事实」的函数：两档事实下都必须落在封闭二值内
    for kind in ArchiApiFindingKind::ALL {
        for has_code in [true, false] {
            let tier = severity(kind, has_code);
            assert!(
                ApiFindingSeverity::ALL.contains(&tier),
                "{kind:?}（has_code = {has_code}）的档位落二值内：{tier:?}"
            );
        }
    }
    for word in ["off", "info", "fatal", "silent"] {
        assert!(!words.contains(&word), "无第三档残留：{word}");
    }
}

/// 正向：`ArchiDriftKind` 十值——长度、序与逐词逐字不变（既有值零漂移，`apiWithoutPath`
/// 与 `globImport` 末位追加），线格式词与 `serde_json` 线形逐值对拍且往返相等。
/// crate 外视角：经 crate 根再导出面读同一份词表（长度即红灯）。
#[test]
fn 漂移判据十值序与词零漂移() {
    use archi::drift::report::ArchiDriftKind;

    let expected = [
        (ArchiDriftKind::UndeclaredDependency, "undeclaredDependency"),
        (ArchiDriftKind::PathNotFound, "pathNotFound"),
        (ArchiDriftKind::NoPath, "noPath"),
        (ArchiDriftKind::UndeclaredApi, "undeclaredApi"),
        (
            ArchiDriftKind::UnfulfilledDeclaration,
            "unfulfilledDeclaration",
        ),
        (ArchiDriftKind::UnusedDeclaration, "unusedDeclaration"),
        (ArchiDriftKind::SiblingOverlap, "siblingOverlap"),
        (ArchiDriftKind::AncestorContainment, "ancestorContainment"),
        (ArchiDriftKind::ApiWithoutPath, "apiWithoutPath"),
        (ArchiDriftKind::GlobImport, "globImport"),
    ];
    assert_eq!(ArchiDriftKind::ALL.len(), 10, "十值清单（新值恒末位追加）");
    assert_eq!(
        ArchiDriftKind::ALL.to_vec(),
        expected.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
        "逐位序与值不变（既有值零漂移、新值末位）"
    );

    let mut words: Vec<&str> = Vec::new();
    for (index, (kind, word)) in expected.iter().enumerate() {
        assert_eq!(kind.as_str(), *word, "第 {index} 位线词逐字不变");
        assert_eq!(
            serde_json::to_value(kind).expect("序列化成功"),
            serde_json::json!(word),
            "{word} 的 serde 线形与 as_str 一致"
        );
        let back: ArchiDriftKind =
            serde_json::from_value(serde_json::json!(*word)).expect("反序列化成功");
        assert_eq!(back, *kind, "{word} 往返逐值相等");
        words.push(*word);
    }

    let mut unique = words.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 10, "十词两两不等：{words:?}");
    for word in &words {
        assert!(
            word.chars()
                .next()
                .is_some_and(|first| first.is_ascii_lowercase())
                && word.chars().all(|ch| ch.is_ascii_alphanumeric()),
            "camelCase 线词（首字符小写、零分隔符）：{word}"
        );
    }
    assert_eq!(
        archi::ArchiDriftKind::ALL.len(),
        10,
        "crate 根再导出面同源（词表只有一份）"
    );
}

/// 异常（观察项退役）：`ArchiObservationKind` 与观察项条目类型在 crate 内零定义、crate
/// 根 `pub use` 面零命中——「编译期不可达」在测试里写不出来（写出来即编译失败），故以
/// 源码锚双向断言（定义面 + 再导出面）；并以漂移十值仍可达反证是**净删除**而非改名。
#[test]
fn 观察项词汇零定义且再导出面零命中() {
    // 标识符由片段拼出：避免断言面自身命中造成的假阴性
    let retired = [
        format!("Archi{}Kind", "Observation"),
        format!("Archi{}Observation", "Drift"),
    ];
    let sources = [
        (include_str!("../src/drift/report.rs"), "报告词汇定义面"),
        (include_str!("../src/lib.rs"), "crate 根再导出面"),
        (include_str!("../src/drift/mod.rs"), "判定装配面"),
    ];
    for (source, face) in sources {
        for name in &retired {
            assert!(
                !source.contains(name.as_str()),
                "{face}零命中退役标识符：{name}"
            );
        }
    }

    // 反证：收缩是净删除——漂移十值仍从 crate 根可达
    assert_eq!(
        archi::ArchiDriftKind::ALL.len(),
        10,
        "漂移判据十值仍可达（观察项不是改名迁入）"
    );
}

/// 异常（退役词汇组）：本文件与产品源码内三个退役类型标识符零引用；
/// `ArchiModuleDetail` 无 `docs` / `warnings` 字段。
#[test]
fn 退役词汇组零引用() {
    // 标识符在运行时拼出，避免断言自身命中（自证面必须零引用）
    let retired = [
        format!("{}{}", "Doc", "Kind"),
        format!("{}{}", "Doc", "Source"),
        format!("{}{}", "Warning", "Kind"),
    ];
    let this_file = include_str!("vocabulary_test.rs");
    let dto_source = include_str!("../src/dto.rs");
    for name in &retired {
        assert!(!this_file.contains(name.as_str()), "测试面零引用：{name}");
        assert!(
            !dto_source.contains(name.as_str()),
            "产品源码零定义：{name}"
        );
    }
    assert!(
        !dto_source.contains("pub docs:"),
        "`ArchiModuleDetail` 无 `docs` 字段"
    );
    assert!(
        !dto_source.contains("pub warnings:"),
        "`ArchiModuleDetail` 无 `warnings` 字段"
    );
}

// ---------------------------------------------------------------------------
// 五组封闭词表的长度与序（`ALL` 是知识文本与投影的单一派生源）
// ---------------------------------------------------------------------------

/// 正向（五组词表）：`ElementKind::ALL` 3 / `DiagnosticKind::ALL` 14 /
/// `ArchiDriftKind::ALL` 10 / `FileTreeMark::ALL` 4 / `EntryAbsence::ALL` 2——长度与
/// `as_str` 词集长度、serde 线形词集长度三面对拍。
#[test]
fn 五组封闭词表长度与三面对拍() {
    use archi::drift::report::ArchiDriftKind;
    use archi::dto::{EntryAbsence, FileTreeMark};

    fn three_faces<T>(all: &[T], words: &[&str], tag: &str)
    where
        T: Copy + serde::Serialize + std::fmt::Debug,
    {
        assert_eq!(all.len(), words.len(), "{tag}：ALL 长度 == 词表长度");
        let from_serde: Vec<String> = all
            .iter()
            .map(|value| {
                serde_json::to_value(value)
                    .expect("序列化成功")
                    .as_str()
                    .expect("线值为字符串")
                    .to_owned()
            })
            .collect();
        let expected: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        assert_eq!(from_serde, expected, "{tag}：serde 线形逐位相等");
        let dedup: BTreeSet<String> = from_serde.iter().cloned().collect();
        assert_eq!(dedup.len(), all.len(), "{tag}：去重后长度不变（零重复）");
    }

    three_faces(&ElementKind::ALL, &ELEMENT_KINDS, "ElementKind");
    three_faces(&DiagnosticKind::ALL, &DIAGNOSTIC_KINDS, "DiagnosticKind");
    three_faces(
        &ArchiDriftKind::ALL,
        &[
            "undeclaredDependency",
            "pathNotFound",
            "noPath",
            "undeclaredApi",
            "unfulfilledDeclaration",
            "unusedDeclaration",
            "siblingOverlap",
            "ancestorContainment",
            "apiWithoutPath",
            "globImport",
        ],
        "ArchiDriftKind",
    );
    three_faces(
        &FileTreeMark::ALL,
        &["elementRoot", "member", "containsElements", "none"],
        "FileTreeMark",
    );
    three_faces(
        &EntryAbsence::ALL,
        &["undeclared", "disabled"],
        "EntryAbsence",
    );

    assert_eq!(ElementKind::ALL.len(), 3, "`domain` 退役后三值");
    assert_eq!(
        DiagnosticKind::ALL.len(),
        14,
        "三新诊断（multipleElementsInFile / misfiledElement / relationNotOwned）末位追加"
    );
    assert_eq!(
        ArchiDriftKind::ALL.len(),
        10,
        "两范围判据 + 接口面无 path + 名字不可判末位追加"
    );
    assert_eq!(FileTreeMark::ALL.len(), 4, "`ambiguous` 退役后四值");
    assert_eq!(EntryAbsence::ALL.len(), 2, "缺席两态");
}

/// 异常（退役词汇零命中）：`domain` / `ambiguousOwner` / `ambiguous` / `convention` /
/// `explicit` 五词在五组词表中零命中；`EntryVia` 在 `dto.rs` 与投影类型零命中。
#[test]
fn 退役词汇五词零命中() {
    use archi::drift::report::ArchiDriftKind;
    use archi::dto::{EntryAbsence, FileTreeMark};

    let mut words: BTreeSet<String> = BTreeSet::new();
    for kind in ElementKind::ALL {
        words.insert(kind.as_str().to_owned());
    }
    for kind in DiagnosticKind::ALL {
        words.insert(kind.as_str().to_owned());
    }
    for kind in ArchiDriftKind::ALL {
        words.insert(kind.as_str().to_owned());
    }
    for mark in FileTreeMark::ALL {
        words.insert(mark.as_str().to_owned());
    }
    for absence in EntryAbsence::ALL {
        words.insert(absence.as_str().to_owned());
    }
    for retired in [
        "domain",
        "ambiguousOwner",
        "ambiguous",
        "convention",
        "explicit",
    ] {
        assert!(
            !words.contains(retired),
            "退役词 {retired:?} 仍在词表内：{words:?}"
        );
    }
    let dto_source = include_str!("../src/dto.rs");
    assert_eq!(
        dto_source.matches("EntryVia").count(),
        0,
        "`EntryVia` 已退役（投影改 `absence`）"
    );
    assert!(
        !words.contains("entryOutsidePath"),
        "退役诊断线词 `entryOutsidePath` 零命中：{words:?}"
    );
    assert!(
        !dto_source.contains("entryOutsidePath"),
        "`dto.rs` 零 `entryOutsidePath`（换名后线词 only `outsidePath`）"
    );
}

/// 异常（`domain` 零命中）：产品源码（本 crate 非测试文件）与知识文本逐文件零 `"domain"`
/// 词形——词汇三值化的自证面。
#[test]
fn 产品源码与知识文本零domain() {
    let sources = [
        (include_str!("../src/dto.rs"), "dto.rs"),
        (include_str!("../src/graph.rs"), "graph.rs"),
        (include_str!("../src/model.rs"), "model.rs"),
        (include_str!("../src/tree.rs"), "tree.rs"),
        (include_str!("../src/api/paths.rs"), "api/paths.rs"),
        (include_str!("../src/api/check.rs"), "api/check.rs"),
        (include_str!("../src/drift/report.rs"), "drift/report.rs"),
        (include_str!("../src/scan/owner.rs"), "scan/owner.rs"),
        (include_str!("../src/edit/warnings.rs"), "edit/warnings.rs"),
        (
            include_str!("../../../infra/agent/src/archi-knowledge.md"),
            "archi-knowledge.md",
        ),
    ];
    for (source, name) in sources {
        assert_eq!(
            source.matches("domain").count(),
            0,
            "{name} 零 `domain` 词形（三值化已收口）"
        );
    }
}

/// 边界（命名面 / 拆分后拓扑）：`EntryAbsence` 不进 `lib.rs` 手写定义面——定义在
/// `dto.rs`，crate 根只经 `dto::api_gen` 协议声明一跳再导出（拆分后各面协议落在
/// 实现入口同级，根面保持拆分前名字全集）。
#[test]
fn 根面经协议声明再导出入口缺席类型() {
    let source = include_str!("../src/lib.rs");
    assert!(
        !source.contains("pub enum EntryAbsence"),
        "`lib.rs` 不定义 `EntryAbsence`（定义在 dto.rs）"
    );
    let reexport = source
        .split("pub use dto::api_gen::{")
        .nth(1)
        .expect("dto 协议一跳再导出块在场")
        .split("};")
        .next()
        .expect("dto 协议一跳再导出块收口");
    assert!(
        reexport.contains("EntryAbsence"),
        "`EntryAbsence` 经 `dto::api_gen` 一跳再导出：{reexport}"
    );
    // 反证：该类型的模块路径可用（两值封闭）
    assert_eq!(
        archi::dto::EntryAbsence::ALL.len(),
        2,
        "`EntryAbsence` 经 `dto` 可命名且两值封闭"
    );
}

// ---------------------------------------------------------------------------
// 本变更（AC-1 / AC-3）：22 值 checks 词表与范围开关类型退役
// ---------------------------------------------------------------------------

/// 修改（AC-1 / AC-3）：`checks` 词表 22 值 = 漂移 `ALL`（10）+ 契约 `ALL`（12）之并、
/// 无重名、顺序固定；`load_config` 与两型从 crate 根可达（契约见证签名一致）；旧范围
/// 开关类型 `PathRule` / `PathRules` 与 `parse_path_rules` 在产品源码零命中（不再可从
/// config 模块命名）。
#[test]
fn checks词表二十二律与范围开关类型退役() {
    use archi::drift::report::{ArchiApiFindingKind, ArchiDriftKind};

    let drift: Vec<String> = ArchiDriftKind::ALL
        .iter()
        .map(|kind| kind.as_str().to_owned())
        .collect();
    let api: Vec<String> = ArchiApiFindingKind::ALL
        .iter()
        .map(|kind| kind.as_str().to_owned())
        .collect();
    assert_eq!(drift.len(), 10, "漂移词表十值不变");
    assert_eq!(api.len(), 12, "契约词表十二值");
    let mut union: Vec<String> = drift.clone();
    union.extend(api.clone());
    let unique: BTreeSet<&str> = union.iter().map(String::as_str).collect();
    assert_eq!(unique.len(), 22, "22 = 10 + 12，无重名");
    assert_eq!(&union[..10], drift.as_slice(), "前 10 值即漂移 ALL 序");
    assert_eq!(&union[10..], api.as_slice(), "后 12 值即契约 ALL 序");

    // 根出口面：`load_config` 的公开签名与两型均可命名
    let loader: fn(&str, &[String]) -> Result<archi::CheckConfig, String> = archi::load_config;
    let absent = std::env::temp_dir().join("archi-vocab-no-such-workspace");
    let empty = loader(absent.to_str().expect("UTF-8"), &[]).expect("无配置文件即空配置");
    assert_eq!(empty, archi::CheckConfig::default(), "空配置形态");
    let rule = archi::IgnoreRule {
        element: None,
        from: Some("App.A".to_owned()),
        to: Some("App.B".to_owned()),
        checks: vec!["undeclaredDependency".to_owned()],
        reason: "迁移期".to_owned(),
    };
    assert_eq!(rule.checks.len(), 1, "扁平五字段可构造");

    let retired = [
        format!("{}Rule", "Path"),
        format!("{}Rules", "Path"),
        format!("{}_{}", "parse", "path_rules"),
    ];
    for (label, source) in [
        ("src/lib.rs", include_str!("../src/lib.rs")),
        (
            "src/drift/config.rs",
            include_str!("../src/drift/config.rs"),
        ),
        ("src/drift/mod.rs", include_str!("../src/drift/mod.rs")),
        (
            "src/drift/report.rs",
            include_str!("../src/drift/report.rs"),
        ),
    ] {
        for name in &retired {
            assert!(!source.contains(name.as_str()), "{label} 零命中：{name}");
        }
    }
}

/// 正向 / 异常（本变更）：`category` 八组无空组（12 值逐值落组）；`ApiStatus` 第四面删除——
/// 源码 / 本文件零 `ApiStatus` 引用。
#[test]
fn 契约判据类别八组与ApiStatus退役() {
    use archi::api::check::category_of;
    use archi::drift::report::ArchiApiFindingKind;
    use std::collections::BTreeSet;

    let mut groups: BTreeSet<&str> = BTreeSet::new();
    for kind in ArchiApiFindingKind::ALL {
        groups.insert(category_of(kind));
    }
    let observed: Vec<&str> = groups.into_iter().collect();
    assert_eq!(observed.len(), 8, "category 恰八组：{observed:?}");
    for group in [
        "entry", "contract", "relation", "reexport", "nesting", "protocol", "doc", "api",
    ] {
        assert!(observed.contains(&group), "八组含 `{group}`：{observed:?}");
    }
    for retired_group in ["constructor", "schema"] {
        assert!(
            !observed.contains(&retired_group),
            "旧组名 `{retired_group}` 零命中：{observed:?}"
        );
    }

    for (label, source) in [
        ("src/lib.rs", include_str!("../src/lib.rs")),
        ("src/dto.rs", include_str!("../src/dto.rs")),
        (
            "src/drift/report.rs",
            include_str!("../src/drift/report.rs"),
        ),
    ] {
        assert!(
            !source.contains("ApiStatus"),
            "{label} 零 `ApiStatus`（二值枚举已随 `api` 三态退役）"
        );
    }
}

// ---------------------------------------------------------------------------
// 退役判据词在语料零命中（本变更）
// ---------------------------------------------------------------------------

/// 递归读文本语料（判据金样 / 模型 / 协议语料）。
fn collect_corpus_texts(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).expect("读语料目录失败").flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_corpus_texts(&path, out);
            continue;
        }
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("读语料文件失败（{}）：{error}", path.display()));
        out.push((path.display().to_string(), text));
    }
}

/// 异常：`apiConstructorDeclared` / `apiRefMissing` / `schemaMissing` /
/// `entryOutsidePath` 四退役词在判据与漂移语料全文零命中。
#[test]
fn 退役判据词在语料零命中() {
    let corpus = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("corpus");
    let mut texts: Vec<(String, String)> = Vec::new();
    collect_corpus_texts(&corpus, &mut texts);
    assert!(
        !texts.is_empty(),
        "语料非空（对照臂）：{}",
        corpus.display()
    );
    for (file, text) in &texts {
        for retired in [
            "apiConstructorDeclared",
            "apiRefMissing",
            "schemaMissing",
            "entryOutsidePath",
        ] {
            assert!(!text.contains(retired), "语料 {file} 零退役词 `{retired}`");
        }
    }
}

// ===========================================================================
// 本变更（AC-2 / AC-6）：结构诊断十四值差、EditErrorKind 二十值差、
// 非法词汇拒绝与知识文本只承载 kind / api
// ===========================================================================

/// 正向（AC-2）：`DiagnosticKind::ALL` 恰 14 值；`as_str` 逐值唯一且与语料词一致；
/// 旧 11 值相对序不变，三新词置末；`entryOutsidePath` 零命中。
#[test]
fn 结构诊断十四值差其末位追加() {
    let all = DiagnosticKind::ALL;
    assert_eq!(all.len(), 14, "封闭十四值（11 → 14）");

    let words: Vec<&str> = all.iter().map(|kind| kind.as_str()).collect();
    assert_eq!(
        words,
        DIAGNOSTIC_KINDS.to_vec(),
        "as_str 逐值 == 测试内词表"
    );

    let unique: BTreeSet<&str> = words.iter().copied().collect();
    assert_eq!(unique.len(), 14, "十四词两两不等：{words:?}");

    assert_eq!(
        &words[..11],
        &DIAGNOSTIC_KINDS[..11],
        "既有 11 值相对序不变"
    );
    assert_eq!(
        &words[11..],
        &[
            "multipleElementsInFile",
            "misfiledElement",
            "relationNotOwned"
        ],
        "三新词置末（D-4）"
    );
    assert!(
        words.contains(&"outsidePath"),
        "`outsidePath` 在案：{words:?}"
    );
    assert!(
        !words.contains(&"entryOutsidePath"),
        "旧词 `entryOutsidePath` 零命中：{words:?}"
    );
    // 逐值 serde 线形与 as_str 一致（线面词汇唯一派生源）
    for kind in all {
        assert_eq!(
            line_of(kind),
            kind.as_str(),
            "`{}` 的 serde 线形与 as_str 一致",
            kind.as_str()
        );
    }
}

/// 异常（AC-2）：非法词汇与数字型 JSON 值反序列化一律拒绝（不静默回落缺省）。
#[test]
fn 非法词汇与非法枚举值拒绝() {
    for bad in [
        "",
        "unknownKind",
        "Misfiledelement",
        "entryOutsidePath",
        "ambiguousOwner",
    ] {
        let parsed: Result<DiagnosticKind, _> = serde_json::from_value(serde_json::json!(bad));
        assert!(parsed.is_err(), "非法诊断线词拒绝：{bad}");
    }
    let numeric: Result<DiagnosticKind, _> = serde_json::from_value(serde_json::json!(3));
    assert!(numeric.is_err(), "数字型 JSON 值拒绝");

    for bad in ["", "unknown", "Package", "domain"] {
        let kind: Result<ElementKind, _> = serde_json::from_value(serde_json::json!(bad));
        assert!(kind.is_err(), "非法元素种类线词拒绝：{bad}");
    }
    for bad in ["", "unknown", "None", "ambiguousOwner"] {
        let mark: Result<EdgeMark, _> = serde_json::from_value(serde_json::json!(bad));
        assert!(mark.is_err(), "非法边标记线词拒绝：{bad}");
    }
    // 反证：合法线词可往返
    for kind in DiagnosticKind::ALL {
        let back: DiagnosticKind =
            serde_json::from_value(serde_json::json!(kind.as_str())).expect("合法线词可反序列化");
        assert_eq!(back, kind, "十四值往返逐值相等");
    }
}

/// 正向（AC-6）：`EditErrorKind::ALL` 恰 20 值、无重复、`criterion()` 逐值非空互异；
/// 三旧值（`CascadeCrossFile` / `RelationOwnedElsewhere` / `TargetInvalid`）零命中。
#[test]
fn 编辑判据二十值差与三旧词零命中() {
    use archi::edit::EditErrorKind;

    assert_eq!(
        EditErrorKind::ALL.len(),
        20,
        "写面判据封闭二十值（23 → 20）"
    );

    let unique: BTreeSet<&str> = EditErrorKind::ALL
        .iter()
        .map(|kind| kind.criterion())
        .collect();
    assert_eq!(unique.len(), 20, "二十条判据句两两不等");
    for kind in EditErrorKind::ALL {
        let criterion = kind.criterion();
        assert!(!criterion.trim().is_empty(), "判据句非空：{criterion}");
        assert_eq!(criterion, criterion.trim(), "判据句首尾无空白：{criterion}");
    }
    assert_eq!(
        EditErrorKind::DeleteHasRelations.criterion(),
        "元素仍被入边引用，拒绝删除",
        "删除阻塞判据句换面为「被入边引用」"
    );

    // 标识符由片段拼出：断言面自身零命中
    let retired = [
        format!("{}CrossFile", "Cascade"),
        format!("{}OwnedElsewhere", "Relation"),
        format!("{}Invalid", "Target"),
    ];
    for (label, source) in [
        (
            "src/edit/messages.rs",
            include_str!("../src/edit/messages.rs"),
        ),
        ("src/edit/mod.rs", include_str!("../src/edit/mod.rs")),
        ("source_ref 语料", include_str!("../src/lib.rs")),
    ] {
        for name in &retired {
            assert!(!source.contains(name.as_str()), "{label} 零 `{name}`");
        }
    }
}

/// 异常（AC-2 / AC-9）：架构会话知识文本只承载 `kind` 三值与 `api` 三态语义——
/// 十四结构诊断线词零命中；`domain` / `INDEX.toml` 零命中。
#[test]
fn 知识文本只承载kind与api() {
    let knowledge = include_str!("../../../infra/agent/src/archi-knowledge.md");
    for word in DIAGNOSTIC_KINDS {
        assert!(
            !knowledge.contains(word),
            "知识文本零结构诊断线词 `{word}`（结构诊断不进模型可见文本）"
        );
    }
    for word in ["domain", "INDEX.toml"] {
        assert!(!knowledge.contains(word), "知识文本零 `{word}`");
    }
    for kind in ELEMENT_KINDS {
        assert!(knowledge.contains(kind), "知识文本承载 `kind` 值 `{kind}`");
    }
    assert!(
        knowledge.contains("trait Ops {}") && knowledge.contains("export {}"),
        "知识文本承载 `api` 两态（空协议留白的两语言写法）"
    );
    assert!(
        knowledge.contains("`api` 三态") || knowledge.contains("`api` 是**协议地址指针**（三态）"),
        "知识文本承载 `api` 三态语义"
    );
    assert!(
        knowledge.contains(".dev-team/architecture/models") || knowledge.contains("models/"),
        "知识文本的目录方位指向 models/（模型与契约同目录）"
    );
    assert!(
        !knowledge.contains("graph/model"),
        "知识文本零 `graph/model` 措辞"
    );
}
