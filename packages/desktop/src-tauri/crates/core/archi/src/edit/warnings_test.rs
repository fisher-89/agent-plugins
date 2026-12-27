//! `edit::warnings` 的单元测试：写面反馈面六条判据（`noPath` / `pathNotFound` /
//! `duplicatePath` / `docMissing` / `apiUnexpected` / 删除后孤儿接口）逐条红绿、
//! `kind` 与 `severity` 逐值取自既有两个单点、降噪不变式（非诱发字段零 warning、
//! `created` 视为全字段、两类归因互不串门）、跨元素根冲突的写后视图双向取事实、
//! `message` 形态，以及「零 `drift::check` 零写盘」的源码锚。
//!
//! 真值面：`api::paths::{contract_path, api_rel}` 与真实盘上文件——「派生 md 在 / 不在」
//! 与「`path` 条目在 / 不在盘」正是被测判据，替身会把它抹掉；`Element` 由真实
//! `TomlParser::parse` 解析合成源取得（不手搓残形）。临时根由 std 自建（本 crate 零
//! dev-dependency），沿 `edit/mod_test.rs` 的 `TempDir` RAII + 计数器先例。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::api::paths::contract_path;
use crate::drift::report::{ApiFindingSeverity, ArchiApiFindingKind, ArchiDriftKind};
use crate::dto::ElementKind;
use crate::model::{Element, Model};
use crate::parse::{SourceParser, TomlParser};

use super::warnings::{delete_warnings, upsert_warnings, EditWarning};

/// 协议地址（测试用约定落点）：由 `entry` 派生 `<入口目录>/<入口主干>.i.<ext>`（`entry`
/// 须是源文件路径）。
fn protocol_path(root: &Path, entry: &str) -> PathBuf {
    let language = crate::api::paths::language_of(entry);
    let kind = crate::api::paths::generated_kind(language).expect("源文件入口可派生协议种类");
    root.join(crate::api::paths::generated_rel(entry, kind).expect("合法入口可派生协议地址"))
}

/// 删除面调用（按 FQN + `entry` 造元素后走 `delete_warnings`；协议地址由 `entry` 派生）。
fn delete_of(root: &Path, fqn: &str, entry: Option<&str>) -> Vec<EditWarning> {
    let element = Element {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        api: None,
        entry: entry.map(str::to_owned),
        path: Vec::new(),
        doc: None,
        summary: None,
        metadata: std::collections::BTreeMap::new(),
        file: "01-test.toml".to_owned(),
        line: 1,
    };
    delete_warnings(root, &element)
}

// ---------------------------------------------------------------------------
// 合成源与临时根
// ---------------------------------------------------------------------------

/// `package` 且 `path` 空（第 1 条 `noPath` 的标准触发形态）。
const PACKAGE_EMPTY_PATH: &str = concat!(
    "[element.\"App.Core\"]\n",
    "kind = \"package\"\n",
    "path = []\n",
);

/// `module` 且 `path` 空（第 1 条的另一触发形态）。
const MODULE_EMPTY_PATH: &str = concat!(
    "[element.\"App.Core\"]\n",
    "kind = \"module\"\n",
    "path = []\n",
);

/// `composite` 且 `path` 空（对照组：容器空 `path` 是合法形态）。
const COMPOSITE_EMPTY_PATH: &str = concat!(
    "[element.\"App.Core\"]\n",
    "kind = \"composite\"\n",
    "path = []\n",
);

/// `path` 两项都不在盘（第 2 条的矩阵形态）。
const PATH_MISSING: &str = concat!(
    "[element.\"App.Core\"]\n",
    "kind = \"module\"\n",
    "path = [\"src/absent-a\", \"src/absent-b\"]\n",
);

/// 三态省略 `api` 且派生契约 md 缺席（第 3 条形态）。
const OMITTED_API_NO_CONTRACT: &str =
    concat!("[element.\"App.Core\"]\n", "kind = \"composite\"\n",);

/// `api` 省略且 `entry` 可派生协议地址（对照组：协议在盘是常态）。
const DERIVED_API: &str = concat!(
    "[element.\"App.Core\"]\n",
    "kind = \"composite\"\n",
    "entry = \"src/core/core.rs\"\n",
);

/// `api = none` 且 `entry` 可派生协议地址（第 4 条 `apiUnexpected` 的触发形态）。
const NONE_WITHOUT_DOC: &str = concat!(
    "[element.\"App.Core\"]\n",
    "kind = \"composite\"\n",
    "api = \"none\"\n",
    "entry = \"src/core/core.rs\"\n",
);

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// 临时根（RAII 清理；本 crate 零 dev-dependency，故用 std 自建）。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-warnings-test-{}-{}-{}",
            std::process::id(),
            unique,
            tag
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("创建临时根失败");
        TempDir(dir)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    /// 落派生契约 md（`declared` 的入口文档载体）。
    fn contract(&self, fqn: &str) {
        let path = contract_path(self.root(), fqn).expect("契约路径应可派生");
        fs::create_dir_all(path.parent().expect("契约 md 有父目录")).expect("建契约目录失败");
        fs::write(&path, "# 契约\n").expect("写契约 md 失败");
    }

    /// 落一个 `path` 条目（目录形态）。
    fn dir_entry(&self, entry: &str) {
        fs::create_dir_all(self.root().join(entry)).expect("建 path 条目失败");
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 解析合成源并取目标元素（真实解析器，零手搓）。
fn element_of(source: &str, fqn: &str) -> Element {
    let outcome = TomlParser::parse(source);
    assert!(
        outcome.diagnostics.is_empty(),
        "合成源应零诊断：{:?}",
        outcome.diagnostics
    );
    outcome
        .model
        .element(fqn)
        .cloned()
        .unwrap_or_else(|| panic!("合成源应含元素 {fqn}"))
}

/// `changed` 参数面字段名切片。
fn changed(fields: &[&str]) -> Vec<String> {
    fields.iter().map(|field| (*field).to_owned()).collect()
}

/// 判据词清单（按产出序）。
fn kinds(warnings: &[EditWarning]) -> Vec<&'static str> {
    warnings.iter().map(|warning| warning.kind).collect()
}

/// 单条 warning 的 `(kind, severity)`。
fn pair(warning: &EditWarning) -> (&'static str, &'static str) {
    (warning.kind, warning.severity)
}

// ---------------------------------------------------------------------------
// 第 1、2 条：`noPath` / `pathNotFound`
// ---------------------------------------------------------------------------

/// 正向（矩阵 3 形态）：`package` / `module` 且 `path` 空 ⇒ 一条 `noPath` / `warn`；
/// `composite` 且 `path` 空 ⇒ 零条（纯分组容器外的空 `path` 就是缺陷）。
#[test]
#[allow(non_snake_case)]
fn 纯分组容器外的空path报noPath() {
    let temp = TempDir::new("no-path");
    temp.contract("App.Core");
    for (source, expected) in [
        (PACKAGE_EMPTY_PATH, 1usize),
        (MODULE_EMPTY_PATH, 1),
        (COMPOSITE_EMPTY_PATH, 0),
    ] {
        let element = element_of(source, "App.Core");
        let warnings = upsert_warnings(
            temp.root(),
            &Model::empty(),
            &element,
            &changed(&["path"]),
            false,
        );
        assert_eq!(
            warnings.len(),
            expected,
            "形态 {:?} 的 warning 条数",
            element.kind.as_str()
        );
        if expected == 1 {
            assert_eq!(pair(&warnings[0]), ("noPath", "warn"), "判据词与档位");
            assert!(
                warnings[0].message.contains("path 为空")
                    && warnings[0].message.contains("composite"),
                "判据句 + 下一步：{}",
                warnings[0].message
            );
        }
    }
}

/// 边界（矩阵 2 形态）：`noPath` 只由 `changed ∋ path` / `kind` / `entry` / `api` 诱发
/// （后两者改的是协议地址，与路径类四条同批重算）；只改 `doc` / `summary` / `metadata`
/// 时零条。
#[test]
#[allow(non_snake_case)]
fn noPath只由path或kind诱发() {
    let temp = TempDir::new("no-path-induced");
    temp.contract("App.Core");
    let element = element_of(PACKAGE_EMPTY_PATH, "App.Core");

    for fields in [&["doc"][..], &["summary"][..], &["metadata"][..]] {
        let warnings = upsert_warnings(
            temp.root(),
            &Model::empty(),
            &element,
            &changed(fields),
            false,
        );
        assert!(
            !kinds(&warnings).contains(&"noPath"),
            "{fields:?} 不诱发 noPath：{warnings:?}"
        );
    }
    for fields in [&["path"][..], &["kind"][..], &["entry"][..], &["api"][..]] {
        let warnings = upsert_warnings(
            temp.root(),
            &Model::empty(),
            &element,
            &changed(fields),
            false,
        );
        assert_eq!(
            kinds(&warnings),
            vec!["noPath"],
            "{fields:?} 各诱发一条 noPath"
        );
    }
}

/// 异常（矩阵 3 形态）：`path` 缺席项**逐条**一条 `pathNotFound` / `warn`（与
/// `drift::check` 的「每条失效 path 各一条」同形），逐条 message 含该路径；全部在盘
/// ⇒ 零条。
#[test]
#[allow(non_snake_case)]
fn path缺席逐条报pathNotFound() {
    let temp = TempDir::new("path-missing");
    temp.contract("App.Core");
    let element = element_of(PATH_MISSING, "App.Core");

    let warnings = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element,
        &changed(&["path"]),
        false,
    );
    assert_eq!(warnings.len(), 2, "每条缺席项一条：{warnings:?}");
    assert_eq!(
        kinds(&warnings),
        vec!["pathNotFound", "pathNotFound"],
        "逐条同判据词、不合并成一条"
    );
    for (warning, entry) in warnings.iter().zip(["src/absent-a", "src/absent-b"]) {
        assert_eq!(pair(warning), ("pathNotFound", "warn"), "判据词与档位");
        assert!(
            warning.message.contains(entry),
            "逐条 message 含该路径 {entry}：{}",
            warning.message
        );
    }

    // 文件形态的缺席项同判（目录与文件都只问 `exists`）。
    let file_form = concat!(
        "[element.\"App.Core\"]\n",
        "kind = \"module\"\n",
        "path = [\"docs/absent.md\"]\n",
    );
    let warnings = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(file_form, "App.Core"),
        &changed(&["path"]),
        false,
    );
    assert_eq!(kinds(&warnings), vec!["pathNotFound"], "文件形态亦逐条");

    temp.dir_entry("src/absent-a");
    temp.dir_entry("src/absent-b");
    let warnings = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element,
        &changed(&["path"]),
        false,
    );
    assert!(warnings.is_empty(), "全部在盘 ⇒ 零条：{warnings:?}");
}

// ---------------------------------------------------------------------------
// 第 3–4 条：接口面判据
// ---------------------------------------------------------------------------

#[test]
#[allow(non_snake_case)]
/// 正向：`created` 且派生 `<叶段>.md` 缺席 ⇒ `docMissing` / `warn` 且尾句指向
/// `archi_contract` 的 `format`；文档在盘 ⇒ 零条；非 `created` 的 upsert 恒零条（存量债
/// 不在写面复读）。
fn declared缺契约报docMissing() {
    let temp = TempDir::new("declared-missing");
    let element = element_of(OMITTED_API_NO_CONTRACT, "App.Core");

    // `docMissing` 只由 `created` 诱发（派生 md 的存在性与字段值无关）
    let warnings = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element,
        &changed(&["api"]),
        true,
    );
    assert_eq!(warnings.len(), 1, "只此一条：{warnings:?}");
    assert_eq!(pair(&warnings[0]), ("docMissing", "warn"));
    assert!(
        warnings[0].message.contains("archi_contract") && warnings[0].message.contains("format"),
        "下一步指向 `archi_contract` 的 `format`：{}",
        warnings[0].message
    );

    temp.contract("App.Core");
    let warnings = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element,
        &changed(&["api"]),
        true,
    );
    assert!(warnings.is_empty(), "派生 md 在盘 ⇒ 零条：{warnings:?}");

    // 非 `created` 的 upsert 不复读存量文档债
    let existing = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element,
        &changed(&["api"]),
        false,
    );
    assert!(
        existing.is_empty(),
        "既有元素的 upsert 零文档债：{existing:?}"
    );
}

// ---------------------------------------------------------------------------
// 降噪不变式
// ---------------------------------------------------------------------------

/// 边界（矩阵 4 形态）：`changed` 只含 `summary` / `metadata` 或为空 ⇒
/// 事实面虽可触发判据，`warnings` 恒空。
#[test]
fn 非诱发字段零warning() {
    let temp = TempDir::new("quiet-fields");
    let element = element_of(PACKAGE_EMPTY_PATH, "App.Core");

    for fields in [&["summary"][..], &["metadata"][..], &[][..]] {
        let warnings = upsert_warnings(
            temp.root(),
            &Model::empty(),
            &element,
            &changed(fields),
            false,
        );
        assert!(
            warnings.is_empty(),
            "{fields:?} 不诱发任何判据：{warnings:?}"
        );
    }
}

/// 边界（矩阵 2 形态）：`created = true` 时 `changed` 视为全字段（该报的都在）；
/// `created = false` + 同条件按 `changed` 收窄。
#[test]
fn created放行全集() {
    let temp = TempDir::new("created-full");
    let element = element_of(PACKAGE_EMPTY_PATH, "App.Core");

    let created = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element,
        &changed(&["kind"]),
        true,
    );
    assert_eq!(
        kinds(&created),
        vec!["noPath", "docMissing"],
        "created 视为全字段（path 面 + 契约面各一条）"
    );

    let narrowed = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element,
        &changed(&["kind"]),
        false,
    );
    assert_eq!(
        kinds(&narrowed),
        vec!["noPath"],
        "按 changed 收窄（api 面零诱发）"
    );
}

/// 边界（降噪不变式）：只改 `path` ⇒ 只走 path 面；`doc` / `summary` /
/// `metadata` 零诱发（`doc` 字段零读者，旧 `docNotFound` 已随判据值删除）。
#[test]
fn 两类warning归因互不串门() {
    let temp = TempDir::new("attribution");
    let element = element_of(PACKAGE_EMPTY_PATH, "App.Core");

    let path_only = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element,
        &changed(&["path"]),
        false,
    );
    assert_eq!(kinds(&path_only), vec!["noPath"], "只走 path 面");

    // `doc` 字段零读者：任何取值都不产 warning（旧 `docNotFound` 已随判据值删除）
    let doc_only = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element,
        &changed(&["doc"]),
        false,
    );
    assert!(
        doc_only.is_empty(),
        "只改 `doc` ⇒ 零条（`doc` 是零判据读者）：{doc_only:?}"
    );

    // 其余非诱发字段同样零条
    for field in ["summary", "metadata"] {
        let warnings = upsert_warnings(
            temp.root(),
            &Model::empty(),
            &element,
            &changed(&[field]),
            false,
        );
        assert!(warnings.is_empty(), "只改 `{field}` ⇒ 零条：{warnings:?}");
    }
}

// ---------------------------------------------------------------------------
// 词汇 / 档位单点与 message 形态
// ---------------------------------------------------------------------------

/// 异常（穷举）：每条产出的 `kind` ∈ 两枚举 `as_str` 并集；`severity` 逐值取自既有档位
/// 单点（四个 upsert/删除判据全 `warn`）。
#[test]
fn kind与severity逐值取自既有单点() {
    let temp = TempDir::new("vocabulary");
    let mut produced: Vec<EditWarning> = Vec::new();

    // 四个 upsert 判据逐条触发（`created` 面单独覆盖 docMissing）
    produced.extend(upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(PACKAGE_EMPTY_PATH, "App.Core"),
        &changed(&["path"]),
        false,
    ));
    produced.extend(upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(PATH_MISSING, "App.Core"),
        &changed(&["path"]),
        false,
    ));
    produced.extend(upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(OMITTED_API_NO_CONTRACT, "App.Core"),
        &changed(&["api"]),
        true,
    ));
    // `api = none` + 接口文件在盘 ⇒ `apiUnexpected`
    let temp_none = TempDir::new("vocabulary-none");
    let protocol = protocol_path(temp_none.root(), "src/core/core.rs");
    fs::create_dir_all(protocol.parent().expect("协议有父目录")).expect("建协议目录失败");
    fs::write(&protocol, "pub trait Ops {}\n").expect("写协议失败");
    produced.extend(upsert_warnings(
        temp_none.root(),
        &Model::empty(),
        &element_of(NONE_WITHOUT_DOC, "App.Core"),
        &changed(&["api"]),
        false,
    ));
    // 删除后的孤儿协议文件同批纳入词汇面
    produced.extend(delete_of(
        temp_none.root(),
        "App.Core",
        Some("src/core/core.rs"),
    ));

    let vocabulary: Vec<&'static str> = ArchiDriftKind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .chain(ArchiApiFindingKind::ALL.iter().map(|kind| kind.as_str()))
        .collect();
    let produced_kinds: std::collections::BTreeSet<&str> =
        produced.iter().map(|warning| warning.kind).collect();
    assert_eq!(
        produced_kinds.len(),
        4,
        "四个判据词齐现（`noPath` / `pathNotFound` / `docMissing` / `apiUnexpected`）：{produced:?}"
    );
    for warning in &produced {
        assert!(
            vocabulary.contains(&warning.kind),
            "`kind` 取自既有单点词表（零新词）：{}",
            warning.kind
        );
        assert!(
            [
                ApiFindingSeverity::Warn.as_str(),
                ApiFindingSeverity::Error.as_str()
            ]
            .contains(&warning.severity),
            "`severity` 取自既有档位词：{}",
            warning.severity
        );
    }
    assert_eq!(
        produced
            .iter()
            .map(|warning| pair(warning))
            .collect::<std::collections::BTreeSet<_>>(),
        [
            ("noPath", "warn"),
            ("pathNotFound", "warn"),
            ("docMissing", "warn"),
            ("apiUnexpected", "error"),
        ]
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>(),
        "四档组合逐值对齐（`apiUnexpected` 属 P1 恒 error，其余三条 warn）"
    );
}

/// 边界：每条 message 非空、≤ 200 B、不含自身 kind 字面量、含元素 FQN、单行。
#[test]
fn message只写判据句事实与下一步() {
    let temp = TempDir::new("message-shape");
    let cases: [(&str, &[&str], bool); 3] = [
        (PACKAGE_EMPTY_PATH, &["path"], false),
        (PATH_MISSING, &["path"], false),
        (OMITTED_API_NO_CONTRACT, &["api"], true),
    ];
    for (source, fields, created) in cases {
        let element = element_of(source, "App.Core");
        let warnings = upsert_warnings(
            temp.root(),
            &Model::empty(),
            &element,
            &changed(fields),
            created,
        );
        assert!(!warnings.is_empty(), "{fields:?} 应有判据命中");
        for warning in &warnings {
            assert!(!warning.message.is_empty(), "message 非空");
            assert!(
                warning.message.len() <= 200,
                "message 应 ≤ 200 B，实际 {} B：{}",
                warning.message.len(),
                warning.message
            );
            assert!(
                !warning.message.contains(warning.kind),
                "message 不重复 kind 字面量（{}）：{}",
                warning.kind,
                warning.message
            );
            assert!(
                !warning.message.contains('\n'),
                "message 单行（判据句 + 事实 + 下一步）：{}",
                warning.message
            );
            assert!(
                warning.message.contains(&element.fqn),
                "message 含元素 FQN：{}",
                warning.message
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 删除面（第 7 条）与恒进场
// ---------------------------------------------------------------------------

/// 正向：元素删除后由其 `entry` 派生的协议 i 文件仍在盘 ⇒ 恰一条 `apiUnexpected` /
/// `error` 且尾句为「一并清理」；协议文件不在盘 ⇒ 零条（文档 `md` 不构成孤儿——它是理由
/// 资产）。
#[test]
fn 删除后孤儿契约报一条() {
    let temp = TempDir::new("delete-orphan");
    let protocol = protocol_path(temp.root(), "src/core/core.rs");
    fs::create_dir_all(protocol.parent().expect("协议有父目录")).expect("建协议目录失败");
    fs::write(&protocol, "pub trait Ops {}\n").expect("写协议失败");

    let warnings = delete_of(temp.root(), "App.Core", Some("src/core/core.rs"));
    assert_eq!(warnings.len(), 1, "只此一条：{warnings:?}");
    assert_eq!(
        pair(&warnings[0]),
        ("apiUnexpected", "error"),
        "P1「留白被违反」恒 error（档位来自 `report::severity` 单点）"
    );
    assert!(
        warnings[0].message.contains("一并清理"),
        "尾句为「一并清理」：{}",
        warnings[0].message
    );

    let empty = TempDir::new("delete-clean");
    assert!(
        delete_of(empty.root(), "App.Core", Some("src/core/core.rs")).is_empty(),
        "协议文件不在盘 ⇒ 零条"
    );
}

/// 异常（矩阵 2 形态）：元素已从模型消失（只传 FQN + `entry`）仍返回；`root` 不存在 /
/// 空模型目录 ⇒ 零条且不 panic（不读模型）。
#[test]
fn 不读模型恒可调用() {
    let temp = TempDir::new("delete-no-model");
    let absent_root = temp.root().join("no-such-root");
    assert!(
        delete_of(&absent_root, "App.Legacy", Some("src/legacy/lib.rs")).is_empty(),
        "root 不存在 ⇒ 零条"
    );
    let empty = TempDir::new("delete-empty-model");
    assert!(
        delete_of(empty.root(), "App.Legacy", Some("src/legacy/lib.rs")).is_empty(),
        "空模型目录 ⇒ 零条"
    );
    // 无协议地址（`entry` 缺席 / 形态非法）⇒ 按「不在盘」处理（零条，不 panic）。
    assert!(
        delete_of(temp.root(), "..", None).is_empty(),
        "无协议地址 ⇒ 零条"
    );
    assert!(
        delete_of(temp.root(), "..", Some("..")).is_empty(),
        "非法入口形态 ⇒ 派生不出协议地址 ⇒ 零条"
    );
}

#[test]
fn 删除动作只允许孤儿契约一条() {
    let temp = TempDir::new("delete-only-one");
    let protocol = protocol_path(temp.root(), "src/core/core.rs");
    fs::create_dir_all(protocol.parent().expect("协议有父目录")).expect("建协议目录失败");
    fs::write(&protocol, "pub trait Ops {}\n").expect("写协议失败");
    let warnings = delete_of(temp.root(), "App.Core", Some("src/core/core.rs"));
    assert_eq!(kinds(&warnings), vec!["apiUnexpected"], "只此一条");

    // 协议文件缺席而文档在盘 ⇒ 零条（删除面只解释协议文件这一条）
    let doc_only = TempDir::new("delete-only-one-doc");
    doc_only.contract("App.Legacy");
    assert!(
        delete_of(doc_only.root(), "App.Legacy", Some("src/legacy/lib.rs")).is_empty(),
        "只剩文档 ⇒ 零条"
    );
}

// ---------------------------------------------------------------------------
// 类型面与源码锚
// ---------------------------------------------------------------------------

/// 边界：`EditWarning` 的字段面封闭（`kind` / `severity` / `message` 三项解构即编译期
/// 判据），`kind` / `severity` 与两枚举 `as_str` / `severity().as_str()` 逐值相等
/// （同一字面量、非新拼串）。
#[test]
#[allow(non_snake_case)]
fn EditWarning零新词表() {
    let temp = TempDir::new("type-shape");
    temp.contract("App.Core");
    let warnings = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(PACKAGE_EMPTY_PATH, "App.Core"),
        &changed(&["path"]),
        false,
    );
    let EditWarning {
        kind,
        severity,
        message,
    } = warnings[0].clone();
    assert_eq!(kind, ArchiDriftKind::NoPath.as_str(), "kind 即枚举返回值");
    assert_eq!(
        severity,
        ApiFindingSeverity::Warn.as_str(),
        "drift 两值恒 warn"
    );
    assert!(message.contains("App.Core"), "message 为 String 事实串");
    assert_eq!(
        warnings[0],
        EditWarning {
            kind: ArchiDriftKind::NoPath.as_str(),
            severity: ApiFindingSeverity::Warn.as_str(),
            message: warnings[0].message.clone(),
        },
        "结构可比（PartialEq 三字段齐）"
    );
}

/// 异常（源码锚）：`warnings.rs` 内零 `drift::check` / `ArchiDriftMode` / `scan::` /
/// `parse_dir`、零 `fs::write` / `fs::rename`（写面 warning 只由零成本事实推导）。
#[test]
fn warnings零drift调用零写盘() {
    let own = include_str!("warnings.rs");
    let code = own
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let source = code.as_str();
    for forbidden in [
        "drift::check",
        "ArchiDriftMode",
        "scan::",
        "parse_dir",
        "fs::write",
        "fs::rename",
    ] {
        assert!(!source.contains(forbidden), "warnings.rs 内零 {forbidden}");
    }
    assert_eq!(
        source.matches("pub fn upsert_warnings(").count(),
        1,
        "upsert 判据组装恰一处"
    );
    assert_eq!(
        source.matches("pub fn delete_warnings(").count(),
        1,
        "删除面判据恰一处"
    );
}

// ---------------------------------------------------------------------------
// `doc` 字段零诱发与 `docNotFound` 的零残留
// ---------------------------------------------------------------------------

/// `api = none` + `doc` 写值（第 4 条 `apiUnexpected` 的正向形态的前提夹具）。
const NONE_WITH_DOC: &str = concat!(
    "[element.\"App.Core\"]\n",
    "kind = \"composite\"\n",
    "api = \"none\"\n",
    "doc = \"guides/alpha.md\"\n",
);

/// 边界（只改 `doc` 恒空，三形态）：写值 / 清键 / 指向不存在文件——事实面同时具备可触发
/// `docMissing`（派生 md 缺）与 `apiUnexpected`（`api = none` ∧ 协议文件在盘）的条件，
/// 但 `changed` 只含 `doc` ⇒ `warnings == []`（`doc` 是零判据读者）。
#[test]
fn 只改doc恒空() {
    let temp = TempDir::new("doc-only");
    // 接口文件在盘：若 `doc` 能诱发 api 面，这里必出 `apiUnexpected`
    let protocol = protocol_path(temp.root(), "src/core/core.rs");
    fs::create_dir_all(protocol.parent().expect("协议有父目录")).expect("建协议目录失败");
    fs::write(&protocol, "pub trait Ops {}\n").expect("写协议失败");

    // ① 写值（指向不存在的文件）
    let written = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(NONE_WITH_DOC, "App.Core"),
        &changed(&["doc"]),
        false,
    );
    assert!(
        written.is_empty(),
        "只写 `doc` 值 ⇒ 零条（写了不报）：{written:?}"
    );

    // ② 清键（`doc` 缺席）
    let cleared = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(NONE_WITHOUT_DOC, "App.Core"),
        &changed(&["doc"]),
        false,
    );
    assert!(
        cleared.is_empty(),
        "清 `doc` 键 ⇒ 零条（清键不报）：{cleared:?}"
    );

    // ③ 指向不存在文件（与 `summary` 同批改，仍零条）
    let dangling = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(NONE_WITH_DOC, "App.Core"),
        &changed(&["doc", "summary"]),
        false,
    );
    assert!(
        dangling.is_empty(),
        "`doc` 指不到盘 ⇒ 零条（指不到不报）：{dangling:?}"
    );
}

/// 异常（写面不再有该值）：`api = none` + `doc` 指不到盘 + `changed ∋ doc` ⇒ 零条且
/// `kind = "docNotFound"` 零命中；`warnings.rs` 内零 `DocNotFound`，两枚举 `ALL` 里也不再有它。
#[test]
fn 写面不再有该值() {
    let temp = TempDir::new("doc-not-found-retired");
    let warnings = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(NONE_WITH_DOC, "App.Core"),
        &changed(&["doc"]),
        false,
    );
    assert_eq!(
        warnings
            .iter()
            .filter(|warning| warning.kind == "docNotFound")
            .count(),
        0,
        "写面零 `docNotFound`：{warnings:?}"
    );

    let source = include_str!("warnings.rs");
    // 源码锚：该值不得在**代码面**持有（只在注释里作「已退役」的说明）
    for line in source.lines() {
        if line.contains("DocNotFound") || line.contains("docNotFound") {
            assert!(
                line.trim_start().starts_with("//"),
                "`DocNotFound` / `docNotFound` 只出现在退役说明的注释里：{line}"
            );
        }
    }
    assert!(
        !source.contains("\"docNotFound\""),
        "`warnings.rs` 代码面零 `docNotFound` 字面（零新词表）"
    );

    let vocabulary: Vec<&str> = ArchiDriftKind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .chain(ArchiApiFindingKind::ALL.iter().map(|kind| kind.as_str()))
        .collect();
    assert!(
        !vocabulary.contains(&"docNotFound"),
        "两枚举词汇里零 `docNotFound`：{vocabulary:?}"
    );
}

/// 正向（第 4 条 `apiUnexpected`，三形态）：`api = none` ∧ `entry` 派生的协议文件在盘 +
/// `changed ∋ api` ⇒ 一条 `apiUnexpected` / `error`，尾句给「删协议文件 / 改 `api`」两条
/// 出路；`api` 省略（由 `entry` 派生）∧ 协议在盘 ⇒ 零条；`none` ∧ 协议缺（md 在盘）⇒ 零条。
#[test]
fn 留白不该有接口文件() {
    let fqn = "App.Core";
    let with_protocol = TempDir::new("api-unexpected-on");
    let protocol = protocol_path(with_protocol.root(), "src/core/core.rs");
    fs::create_dir_all(protocol.parent().expect("协议有父目录")).expect("建协议目录失败");
    fs::write(&protocol, "pub trait Ops {}\n").expect("写协议失败");
    with_protocol.contract(fqn);

    let warnings = upsert_warnings(
        with_protocol.root(),
        &Model::empty(),
        &element_of(NONE_WITHOUT_DOC, fqn),
        &changed(&["api"]),
        false,
    );
    assert_eq!(warnings.len(), 1, "只此一条：{warnings:?}");
    assert_eq!(
        pair(&warnings[0]),
        ("apiUnexpected", "error"),
        "P1 与元素事实无关（`api = none` 遇协议文件恒 error）"
    );
    assert!(
        warnings[0].message.contains("删该协议文件") && warnings[0].message.contains("改 `api`"),
        "尾句给两条出路：{}",
        warnings[0].message
    );

    // `api` 省略（由 `entry` 派生协议地址）∧ 协议在盘 ⇒ 合法形态，零条
    let derived = upsert_warnings(
        with_protocol.root(),
        &Model::empty(),
        &element_of(DERIVED_API, fqn),
        &changed(&["api"]),
        false,
    );
    assert!(derived.is_empty(), "派生地址有协议是常态：{derived:?}");

    // `none` ∧ 协议缺（md 在盘）⇒ 零条
    let clean = TempDir::new("api-unexpected-off");
    clean.contract(fqn);
    let quiet = upsert_warnings(
        clean.root(),
        &Model::empty(),
        &element_of(NONE_WITHOUT_DOC, fqn),
        &changed(&["api"]),
        false,
    );
    assert!(quiet.is_empty(), "留白且无协议 ⇒ 零条：{quiet:?}");
}

// ---------------------------------------------------------------------------
// 档位单点：写面与判据面同源（`report::severity(kind, true)`）
// ---------------------------------------------------------------------------

/// 正向（D-10 单源锚）：写面只报两条与元素事实无关的判据——`docMissing`（`created` 且派生
/// md 缺 → P4 `warn`）与 `apiUnexpected`（`api = none` 且协议文件在盘 → P1 `error`）的
/// `severity` 都取 `report::severity(kind, true)` 单点，与判据面两事实值下的档位逐字相等
/// （写面零第二张档位表）。
#[test]
fn 写面档位与判据面同源() {
    let doc = TempDir::new("severity-doc-missing");
    let warnings = upsert_warnings(
        doc.root(),
        &Model::empty(),
        &element_of(OMITTED_API_NO_CONTRACT, "App.Core"),
        &changed(&["path"]),
        true,
    );
    let missing = warnings
        .iter()
        .find(|warning| warning.kind == ArchiApiFindingKind::DocMissing.as_str())
        .unwrap_or_else(|| panic!("created 且 md 缺 ⇒ docMissing：{warnings:?}"));
    assert_eq!(
        missing.severity,
        ApiFindingSeverity::Warn.as_str(),
        "docMissing 的写面档位为 warn"
    );

    let api = TempDir::new("severity-api-unexpected");
    let protocol = protocol_path(api.root(), "src/core/core.rs");
    fs::create_dir_all(protocol.parent().expect("协议有父目录")).expect("建协议目录失败");
    fs::write(&protocol, "pub trait Ops {}\n").expect("写协议失败");
    let warnings = upsert_warnings(
        api.root(),
        &Model::empty(),
        &element_of(NONE_WITHOUT_DOC, "App.Core"),
        &changed(&["api"]),
        false,
    );
    let unexpected = warnings
        .iter()
        .find(|warning| warning.kind == ArchiApiFindingKind::ApiUnexpected.as_str())
        .unwrap_or_else(|| panic!("留白遇协议文件在盘 ⇒ apiUnexpected：{warnings:?}"));
    assert_eq!(
        unexpected.severity,
        ApiFindingSeverity::Error.as_str(),
        "apiUnexpected 属 P1 ⇒ 写面档位为 error"
    );

    // 与判据面单点对拍：两判据在两个元素事实值下同档（写面传 `true` 与事实无关）
    // `docMissing` 属 P4 恒 warn；`apiUnexpected` 属 P1 恒 error（两判据都不读元素事实）
    for (kind, expected) in [
        (ArchiApiFindingKind::DocMissing, "warn"),
        (ArchiApiFindingKind::ApiUnexpected, "error"),
    ] {
        for has_code in [true, false] {
            assert_eq!(
                crate::drift::report::severity(kind, has_code).as_str(),
                expected,
                "{kind:?} 在 has_code={has_code} 下恒为 {expected}（按类别定档）"
            );
        }
    }
}

/// 边界（单源源码锚）：`warnings.rs` 代码面 `report::severity(` 恰一处调用、第二实参固定
/// `true`，且零本地档位映射分支（`match kind` 产档位的形状不出现）。
#[test]
fn 写面档位单源源码锚() {
    let own = include_str!("warnings.rs");
    let code = own
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    assert_eq!(
        code.matches("report::severity(").count(),
        1,
        "档位单点恰一处调用"
    );
    assert!(
        code.contains("report::severity(kind, true)"),
        "第二实参固定 `true`（写面两条判据与元素事实无关）"
    );
    assert!(
        !code.contains("match kind"),
        "零本地档位映射分支（写面不自建第二张表）"
    );
}

/// 异常（跨族判据不得进写面）：写面只报四条与元素事实无关的判据——
/// ① 全量产出的 `kind` 集合 ⊆ `{noPath, pathNotFound, docMissing, apiUnexpected}`，
/// P3 族（`apiMissing` / `unfulfilledDeclaration` / `unusedDeclaration`）与
/// `apiMissing` / `apiUndeclared` 零命中；
/// ② 变异夹具：`api` 省略的元素其协议文件缺席（`api` 改动但非 `created`）⇒ 写面零
/// warning（缺协议归门禁步，不归写面）；关系面零判据（写面不读 import 事实）；
/// ③ 档位与元素事实无关：`severity(kind, false)` 与 `severity(kind, true)` 同值，
/// 而写面恒传 `true`（源码锚单处，`false` 零命中）。
#[test]
fn 跨族判据不得进写面() {
    use crate::drift::report::severity;

    let temp = TempDir::new("cross-family");
    let mut produced: Vec<EditWarning> = Vec::new();
    produced.extend(upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(PACKAGE_EMPTY_PATH, "App.Core"),
        &changed(&["path"]),
        false,
    ));
    produced.extend(upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(PATH_MISSING, "App.Core"),
        &changed(&["path"]),
        false,
    ));
    produced.extend(upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element_of(OMITTED_API_NO_CONTRACT, "App.Core"),
        &changed(&["api"]),
        true,
    ));
    // `api = none` + 接口文件在盘 ⇒ `apiUnexpected`（P1 的唯一写面触发形态）
    let none_root = TempDir::new("cross-family-api-unexpected");
    let protocol = protocol_path(none_root.root(), "src/core/core.rs");
    fs::create_dir_all(protocol.parent().expect("协议有父目录")).expect("建协议目录失败");
    fs::write(&protocol, "pub trait Ops {}\n").expect("写协议失败");
    produced.extend(upsert_warnings(
        none_root.root(),
        &Model::empty(),
        &element_of(NONE_WITHOUT_DOC, "App.Core"),
        &changed(&["api"]),
        false,
    ));

    // ① 写面词集封闭：恰四条，且跨族判据零命中
    let write_face = [
        ArchiDriftKind::NoPath.as_str(),
        ArchiDriftKind::PathNotFound.as_str(),
        ArchiApiFindingKind::DocMissing.as_str(),
        ArchiApiFindingKind::ApiUnexpected.as_str(),
    ];
    let produced_kinds: std::collections::BTreeSet<&str> = kinds(&produced).into_iter().collect();
    assert_eq!(
        produced_kinds,
        write_face
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        "写面恰四条判据：{produced:?}"
    );
    for forbidden in [
        ArchiApiFindingKind::ApiMissing.as_str(),
        ArchiApiFindingKind::ApiRelationMismatch.as_str(),
        ArchiApiFindingKind::ProtocolForeignDep.as_str(),
        ArchiApiFindingKind::ApiUndeclared.as_str(),
        ArchiDriftKind::UnfulfilledDeclaration.as_str(),
        ArchiDriftKind::UnusedDeclaration.as_str(),
    ] {
        assert!(
            !produced_kinds.contains(forbidden),
            "跨族判据 {forbidden} MUST NOT 出现在写面"
        );
    }

    // ② 变异夹具一：`api` 省略且协议文件不在盘（`api` 改动、非 `created`）
    let mutated = TempDir::new("cross-family-mutated");
    let element = element_of(OMITTED_API_NO_CONTRACT, "App.Core");
    assert!(
        !protocol_path(mutated.root(), "src/core/core.rs").is_file(),
        "前置：协议文件不在盘"
    );
    assert!(
        upsert_warnings(
            mutated.root(),
            &Model::empty(),
            &element,
            &changed(&["api"]),
            false
        )
        .is_empty(),
        "缺协议归门禁步：写面零 warning（不是 `created`，也不产 `apiMissing`）"
    );
    // 变异夹具二：关系面（零 import 事实）零判据——写面入口不吃关系，也不读 import
    let own = include_str!("warnings.rs");
    for forbidden in ["relation", "import"] {
        assert!(
            !own.contains(forbidden),
            "写面 MUST NOT 读关系 / import 事实（{forbidden} 零命中）"
        );
    }

    // ③ 档位与元素事实无关：两事实值下同值（P4 `docMissing` 恒 warn / P1 恒 error）
    for (kind, expected) in [
        (ArchiApiFindingKind::DocMissing, "warn"),
        (ArchiApiFindingKind::ApiUnexpected, "error"),
    ] {
        for has_code in [true, false] {
            assert_eq!(
                severity(kind, has_code).as_str(),
                expected,
                "{kind:?} 在 has_code={has_code} 下恒 {expected}（事实位不参与）"
            );
        }
    }

    // 源码锚：写面恒传 `true`（单处），`false` 实参零命中
    let code = own
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        code.matches("report::severity(kind, true)").count(),
        1,
        "档位单点唯一调用点固定传 `true`"
    );
    assert!(
        !code.contains("report::severity(kind, false)"),
        "写面 MUST NOT 传 `false`（两条判据与元素事实无关）"
    );
}

// ---------------------------------------------------------------------------
// 第 6 条：跨元素根冲突（写面只提示不阻断）
// ---------------------------------------------------------------------------

/// 自身元素的写后形态（`path` 与模型里另一元素同根）。
const SELF_SHARED_ROOT: &str = concat!(
    "[element.\"App.Core\"]\n",
    "kind = \"module\"\n",
    "path = [\"crates/shared/\"]\n",
);

/// 模型里另一元素同根（`\` 写法，归一后同一条根）。
const OTHER_SHARED_ROOT: &str = concat!(
    "[element.\"App.Core\"]\n",
    "kind = \"module\"\n",
    "path = [\"crates/solo/\"]\n",
    "\n",
    "[element.\"App.Other\"]\n",
    "kind = \"module\"\n",
    "path = [\"crates\\\\shared\"]\n",
);

/// 由合成源构建全模型（真实解析器，零手搓）。
fn model_of(source: &str) -> Model {
    let outcome = TomlParser::parse(source);
    // 夹具是手改多元素残留形态（写面已禁）；「文件即身份」的结构诊断与合成源无关，
    // 其余诊断仍必须为零（断言面不变）。
    let blocking: Vec<&crate::dto::DiagnosticKind> = outcome
        .diagnostics
        .iter()
        .map(|diagnostic| &diagnostic.kind)
        .filter(|kind| **kind != crate::dto::DiagnosticKind::MultipleElementsInFile)
        .collect();
    assert!(blocking.is_empty(), "合成源应零诊断：{blocking:?}");
    outcome.model
}

/// 正向（AC-3）：本元素 `path` 与模型里另一元素归一后同根（且 `changed` 含 `path`）⇒ 恰一条
/// `duplicatePath` / `warn`，`message` 点名两侧 FQN 与归一根 + 处置出口。
///
/// 词取 `DiagnosticKind::DuplicatePath`：同一条判据在写面与装载期共用同一个诊断词（装载期
/// 那份让整图停摆，写面这份只是即时提示）。
#[test]
#[allow(non_snake_case)]
fn 跨元素同根报一条duplicatePath() {
    let temp = TempDir::new("root-ambiguous");
    temp.contract("App.Core");
    temp.dir_entry("crates/shared");
    let element = element_of(SELF_SHARED_ROOT, "App.Core");
    let model = model_of(OTHER_SHARED_ROOT);

    let warnings = upsert_warnings(temp.root(), &model, &element, &changed(&["path"]), false);
    assert_eq!(warnings.len(), 1, "恰一条（其余判据不触发）：{warnings:?}");
    assert_eq!(
        pair(&warnings[0]),
        ("duplicatePath", "warn"),
        "判据词与档位"
    );
    let message = &warnings[0].message;
    assert!(message.contains("App.Core"), "点名本元素 FQN：{message}");
    assert!(message.contains("App.Other"), "点名对端 FQN：{message}");
    assert!(
        message.contains("crates/shared"),
        "给出归一根（非原文）：{message}"
    );
    assert!(
        message.contains("改模型"),
        "给出处置出口（改模型，不改实现）：{message}"
    );
    assert_eq!(
        warnings[0].kind,
        crate::dto::DiagnosticKind::DuplicatePath.as_str(),
        "`kind` 取自既有诊断词表（与装载期同一个词）"
    );
}

/// 正向（同入口）：本元素写后 `entry` 与模型里另一元素同值（`changed` 含 `entry`）⇒ 恰一条
/// `duplicatePath`，`message` 为「重复的入口」口径（与「重复的根」句可分）。
#[test]
#[allow(non_snake_case)]
fn 跨元素同入口报一条duplicatePath() {
    let temp = TempDir::new("entry-duplicated");
    temp.contract("App.Core");
    temp.dir_entry("shared/src");
    let element = element_of(
        concat!(
            "[element.\"App.Core\"]\n",
            "kind = \"module\"\n",
            "entry = \"shared/src/lib.rs\"\n",
            "path = [\"shared/\"]\n",
        ),
        "App.Core",
    );
    let model = model_of(concat!(
        "[element.\"App.Core\"]\nkind = \"module\"\npath = [\"shared/\"]\n\n",
        "[element.\"App.Other\"]\n",
        "kind = \"module\"\n",
        "entry = \"./shared/src/lib.rs\"\n",
        "path = [\"shared/src/\"]\n",
    ));

    let warnings = upsert_warnings(temp.root(), &model, &element, &changed(&["entry"]), false);
    let duplicated: Vec<&EditWarning> = warnings
        .iter()
        .filter(|warning| warning.kind == "duplicatePath")
        .collect();
    assert_eq!(
        duplicated.len(),
        2,
        "同入口一条 + 由 `entry` 派生的协议地址撞车一条：{warnings:?}"
    );
    let same_entry = duplicated
        .iter()
        .find(|warning| warning.message.contains("entry 同值"))
        .unwrap_or_else(|| panic!("应有「entry 同值」一条：{warnings:?}"));
    assert_eq!(same_entry.severity, "warn", "写面只提示不阻断");
    let message = &same_entry.message;
    assert!(
        !message.contains("重复的根"),
        "入口冲突不借用同根措辞：{message}"
    );
    assert!(
        message.contains("一个入口只能属于一个模块"),
        "给出处置理由：{message}"
    );
    assert!(
        message.contains("App.Core") && message.contains("App.Other"),
        "点名双方 FQN：{message}"
    );
    assert!(
        message.contains("shared/src/lib.rs"),
        "给出归一后入口值：{message}"
    );
}

/// 正向（三方共根）：本元素 + 两元素同根 ⇒ 仍恰一条（按冲突根一条，不按对端 FQN 展开）。
#[test]
#[allow(non_snake_case)]
fn 三方共根仍一条() {
    let temp = TempDir::new("root-ambiguous-three");
    temp.contract("App.Core");
    temp.dir_entry("crates/shared");
    let element = element_of(SELF_SHARED_ROOT, "App.Core");
    let model = model_of(concat!(
        "[element.\"App.Core\"]\nkind = \"module\"\npath = [\"crates/solo/\"]\n\n",
        "[element.\"App.Other\"]\nkind = \"module\"\npath = [\"crates/shared\"]\n\n",
        "[element.\"App.Third\"]\nkind = \"module\"\npath = [\"./crates/shared/\"]\n",
    ));

    let warnings = upsert_warnings(temp.root(), &model, &element, &changed(&["path"]), false);
    assert_eq!(
        kinds(&warnings),
        vec!["duplicatePath"],
        "按根一条（不按对端展开）：{warnings:?}"
    );
    let message = &warnings[0].message;
    assert!(
        message.contains("App.Other") && message.contains("App.Third"),
        "两个对端 FQN 同条点名：{message}"
    );
}

/// 边界（零冲突）：模型里另一元素的根不同 ⇒ 零条（其余既有判据亦不触发）。
#[test]
#[allow(non_snake_case)]
fn 零冲突模型零duplicatePath() {
    let temp = TempDir::new("root-ambiguous-none");
    temp.contract("App.Core");
    temp.dir_entry("crates/shared");
    let element = element_of(SELF_SHARED_ROOT, "App.Core");
    let model = model_of(concat!(
        "[element.\"App.Core\"]\nkind = \"module\"\npath = [\"crates/solo/\"]\n\n",
        "[element.\"App.Other\"]\nkind = \"module\"\npath = [\"crates/other/\"]\n",
    ));

    let warnings = upsert_warnings(temp.root(), &model, &element, &changed(&["path"]), false);
    assert!(
        !kinds(&warnings).contains(&"duplicatePath"),
        "不同根不报：{warnings:?}"
    );
}

/// 边界（降噪不变式）：只改 `summary` / `metadata` / `doc` / `api`（`changed` 不含 `path` /
/// `kind`、`created = false`）⇒ 零条——`duplicatePath` 只由 `path`（或 `kind`）诱发。
#[test]
#[allow(non_snake_case)]
fn 非path字段不诱发duplicatePath() {
    let temp = TempDir::new("root-ambiguous-induced");
    temp.contract("App.Core");
    temp.dir_entry("crates/shared");
    let element = element_of(SELF_SHARED_ROOT, "App.Core");
    let model = model_of(OTHER_SHARED_ROOT);

    for fields in [&["summary"][..], &["metadata"][..], &["doc"][..]] {
        let warnings = upsert_warnings(temp.root(), &model, &element, &changed(fields), false);
        assert!(
            !kinds(&warnings).contains(&"duplicatePath"),
            "{fields:?} 不诱发 duplicatePath：{warnings:?}"
        );
    }
    // `api` / `entry` 改的是协议地址：与 `path` / `kind` 同批重算（第 6 条含协议地址槽）
    for fields in [&["api"][..], &["entry"][..]] {
        let warnings = upsert_warnings(temp.root(), &model, &element, &changed(fields), false);
        assert!(
            kinds(&warnings).contains(&"duplicatePath"),
            "{fields:?} 诱发 duplicatePath（同根槽）：{warnings:?}"
        );
    }
}

/// 边界：本元素自身多条 `path` 且其中一条重复声明 ⇒ 零条（同元素重复不误报）。
#[test]
#[allow(non_snake_case)]
fn 同元素重复声明不误报() {
    let temp = TempDir::new("root-ambiguous-self-dup");
    temp.contract("App.Core");
    temp.dir_entry("crates/shared");
    let element = element_of(
        concat!(
            "[element.\"App.Core\"]\n",
            "kind = \"module\"\n",
            "path = [\"crates/shared/\", \"./crates/shared\"]\n",
        ),
        "App.Core",
    );
    let warnings = upsert_warnings(
        temp.root(),
        // 模型里另一元素的根不同：唯一候选根只有本元素自己
        &model_of(concat!(
            "[element.\"App.Core\"]\nkind = \"module\"\npath = [\"crates/solo/\"]\n\n",
            "[element.\"App.Other\"]\nkind = \"module\"\npath = [\"crates/other/\"]\n",
        )),
        &element,
        &changed(&["path"]),
        false,
    );
    assert!(
        !kinds(&warnings).contains(&"duplicatePath"),
        "同元素重复声明不误报：{warnings:?}"
    );
}

/// 边界（`created` 视为全字段）：`created = true` 且存在跨元素同根 ⇒ 冲突仍产一条。
#[test]
#[allow(non_snake_case)]
fn created视为全字段仍报() {
    let temp = TempDir::new("root-ambiguous-created");
    temp.contract("App.Core");
    temp.dir_entry("crates/shared");
    let element = element_of(SELF_SHARED_ROOT, "App.Core");
    let warnings = upsert_warnings(
        temp.root(),
        &model_of(OTHER_SHARED_ROOT),
        &element,
        &changed(&[]),
        true,
    );
    assert!(
        kinds(&warnings).contains(&"duplicatePath"),
        "`created = true` 视为 `path` 变化 ⇒ 仍报：{warnings:?}"
    );
}

/// 异常（写后视图双向，D-2）：①模型旧 `path` 无冲突、写后新 `path` 有冲突 ⇒ 报；
/// ②模型旧 `path` 有冲突、写后 `path` 已改开 ⇒ 不报。
#[test]
#[allow(non_snake_case)]
fn 写后视图双向取事实() {
    let temp = TempDir::new("root-ambiguous-after-write");
    temp.contract("App.Core");
    temp.dir_entry("crates/shared");
    temp.dir_entry("crates/solo");

    // ① 写后才冲突（模型里本元素的旧路径是 crates/solo）
    let reported = upsert_warnings(
        temp.root(),
        &model_of(OTHER_SHARED_ROOT),
        &element_of(SELF_SHARED_ROOT, "App.Core"),
        &changed(&["path"]),
        false,
    );
    assert!(
        kinds(&reported).contains(&"duplicatePath"),
        "①写后新 path 与对端同根 ⇒ 报：{reported:?}"
    );

    // ② 写后已改开（模型里本元素的旧路径与对端同根）
    let resolved = upsert_warnings(
        temp.root(),
        &model_of(concat!(
            "[element.\"App.Core\"]\nkind = \"module\"\npath = [\"crates/shared/\"]\n\n",
            "[element.\"App.Other\"]\nkind = \"module\"\npath = [\"crates/shared\"]\n",
        )),
        &element_of(
            concat!(
                "[element.\"App.Core\"]\n",
                "kind = \"module\"\n",
                "path = [\"crates/solo/\"]\n",
            ),
            "App.Core",
        ),
        &changed(&["path"]),
        false,
    );
    assert!(
        !kinds(&resolved).contains(&"duplicatePath"),
        "②写后已改开 ⇒ 不报（读的是写后视图）：{resolved:?}"
    );
}

/// 边界（空容器 / 非法值）：`model` 为空模型（仅本元素）⇒ 零条；`model` 含非法形态 `path`
/// （`/abs` / `..`）⇒ 跳过不 panic。
#[test]
#[allow(non_snake_case)]
fn 空模型与非法形态零panic() {
    let temp = TempDir::new("root-ambiguous-edge");
    temp.contract("App.Core");
    temp.dir_entry("crates/shared");
    let element = element_of(SELF_SHARED_ROOT, "App.Core");

    let solo = upsert_warnings(
        temp.root(),
        &Model::empty(),
        &element,
        &changed(&["path"]),
        false,
    );
    assert!(
        !kinds(&solo).contains(&"duplicatePath"),
        "空模型零冲突：{solo:?}"
    );

    let illegal = upsert_warnings(
        temp.root(),
        &model_of(concat!(
            "[element.\"App.Abs\"]\nkind = \"module\"\npath = [\"/abs\"]\n\n",
            "[element.\"App.DotDot\"]\nkind = \"module\"\npath = [\"..\"]\n",
        )),
        &element,
        &changed(&["path"]),
        false,
    );
    assert!(
        !kinds(&illegal).contains(&"duplicatePath"),
        "非法形态跳过（派生不出根即不产歧义）：{illegal:?}"
    );
}

/// 边界（超长 / 特殊字符）：>1000 字符与特殊字符的根 ⇒ `message` 可装配、不 panic。
#[test]
#[allow(non_snake_case)]
fn 超长与特殊字符根可装配() {
    let temp = TempDir::new("root-ambiguous-long");
    let long_root = format!("crates/{}", "a".repeat(1200));
    let element = element_of(
        &format!("[element.\"App.Core\"]\nkind = \"module\"\npath = [\"{long_root}\"]\n"),
        "App.Core",
    );
    let model = model_of(&format!(
        "[element.\"App.Core\"]\nkind = \"module\"\npath = [\"crates/solo\"]\n\n\
         [element.\"App.Other\"]\nkind = \"module\"\npath = [\"{long_root}/\"]\n"
    ));
    let warnings = upsert_warnings(temp.root(), &model, &element, &changed(&["path"]), false);
    let ambiguous: Vec<&EditWarning> = warnings
        .iter()
        .filter(|warning| warning.kind == "duplicatePath")
        .collect();
    assert_eq!(ambiguous.len(), 1, "超长根仍可配对：{warnings:?}");
    assert!(!ambiguous[0].message.is_empty(), "message 非空（可装配）");

    // TOML 侧一律写转义形态（真换行会破坏 basic string）：`\n` / emoji / 空格各一
    for toml_path in ["crates/a\\nb", "crates/🎯", "crates/a b"] {
        let temp = TempDir::new("root-ambiguous-special");
        let element = element_of(
            &format!("[element.\"App.Core\"]\nkind = \"module\"\npath = [\"{toml_path}\"]\n"),
            "App.Core",
        );
        let model = model_of(&format!(
            "[element.\"App.Core\"]\nkind = \"module\"\npath = [\"crates/solo\"]\n\n\
             [element.\"App.Other\"]\nkind = \"module\"\npath = [\"{toml_path}/\"]\n"
        ));
        let warnings = upsert_warnings(temp.root(), &model, &element, &changed(&["path"]), false);
        assert!(
            kinds(&warnings).contains(&"duplicatePath"),
            "特殊字符根（{toml_path:?}）可配对且不 panic：{warnings:?}"
        );
    }
}

/// 回归锚（删除面）：第 6 条不覆盖 `delete` 动作——删掉一侧根即解法，`delete_warnings` 的
/// 签名与判据逐字不变；只有孤儿协议文件一条，三形态各零 `duplicatePath`。
#[test]
#[allow(non_snake_case)]
fn 删除面零duplicatePath() {
    let temp = TempDir::new("root-ambiguous-delete");
    let protocol = protocol_path(temp.root(), "src/core/core.rs");
    fs::create_dir_all(protocol.parent().expect("协议有父目录")).expect("建协议目录失败");
    fs::write(&protocol, "pub trait Ops {}\n").expect("写协议失败");

    let warnings = delete_of(temp.root(), "App.Core", Some("src/core/core.rs"));
    assert_eq!(
        kinds(&warnings),
        vec!["apiUnexpected"],
        "只此一条孤儿协议文件"
    );
    for fqn in ["App.NoProtocol", "", ".."] {
        let empty = delete_of(temp.root(), fqn, Some("src/other/mod.rs"));
        assert!(
            empty.is_empty(),
            "{fqn:?}：无在盘协议 ⇒ 零条且零 panic（含空串 / 非法形态）"
        );
    }
}

/// 异常（形状锚）：第 6 条走同一 `EditWarning` 形状（`kind` / `severity` 仍 `&'static str`、
/// `message` 仍 `String`），零第四字段；序列化后条目键集恰三键。
#[test]
#[allow(non_snake_case)]
fn 第6条不追加字段() {
    let temp = TempDir::new("root-ambiguous-shape");
    temp.contract("App.Core");
    temp.dir_entry("crates/shared");
    let warnings = upsert_warnings(
        temp.root(),
        &model_of(OTHER_SHARED_ROOT),
        &element_of(SELF_SHARED_ROOT, "App.Core"),
        &changed(&["path"]),
        false,
    );
    let warning = warnings
        .iter()
        .find(|warning| warning.kind == "duplicatePath")
        .unwrap_or_else(|| panic!("应有 duplicatePath 条目：{warnings:?}"));
    let EditWarning {
        kind,
        severity,
        message,
    } = warning.clone();
    let kind: &'static str = kind;
    let severity: &'static str = severity;
    assert_eq!(
        kind,
        crate::dto::DiagnosticKind::DuplicatePath.as_str(),
        "`kind` 取自枚举单点（与装载期同一个诊断词）"
    );
    assert_eq!(
        severity,
        ApiFindingSeverity::Warn.as_str(),
        "`severity` 取自档位单点"
    );
    assert!(message.contains("App.Core"), "`message` 为 String 事实串");

    let json = serde_json::to_value(warning).expect("序列化失败");
    let mut keys: Vec<&str> = json
        .as_object()
        .expect("线面为对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec!["kind", "message", "severity"],
        "恰三键（零新增字段）"
    );
}

/// 源码锚：文档头由「五条」改为六条口径；本地 `drift_severity()` 仍返回 `warn` 且注释改为
/// 「写面只提示不阻断是设计选择」（不再声称「因为报告也 warn」）。
#[test]
#[allow(non_snake_case)]
fn 第6条源码锚与档位口径() {
    let own = include_str!("warnings.rs");
    assert!(
        own.contains("六个词"),
        "文档头改为六条口径（「六个词」在案）"
    );
    assert!(
        !own.contains("五条 upsert 判据"),
        "旧「五条 upsert 判据」表述零残留"
    );
    assert!(
        own.contains("写面只提示不阻断是设计选择")
            || own.contains("这是设计选择，不是报告档位的投影"),
        "档位注释改为设计选择口径"
    );
    assert!(
        !own.contains("drift 侧两值恒落报告的 `warnings` 桶"),
        "旧「因为报告也 warn」的理由句零残留"
    );
    let code = own
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<&str>>()
        .join("\n");
    assert_eq!(
        code.matches("ApiFindingSeverity::Warn.as_str()").count(),
        1,
        "本地档位单点恰一处（仍 `warn`）"
    );
    assert!(
        code.contains("fn drift_severity() -> &'static str"),
        "本地档位函数形态不变"
    );
}

/// 异常（AC-3 反向锚）：`edit/` 目录零 `drift::check` 引用、零 `scan::` 引用；`warnings.rs`
/// 零第二套 `load_model` 读盘（模型由入参注入）。
#[test]
#[allow(non_snake_case)]
fn 写面不读判定面() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/edit");
    let mut checked: Vec<String> = Vec::new();
    for entry in fs::read_dir(&dir).expect("读 edit 目录失败") {
        let path = entry.expect("目录项可读").path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if name.ends_with("_test.rs") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("读源文件失败");
        // doc 述及不算引用：只在非注释行里查
        let code = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<&str>>()
            .join("\n");
        for forbidden in ["drift::check", "scan::"] {
            assert!(
                !code.contains(forbidden),
                "{name} 内零 {forbidden}（写面不读判定面）"
            );
        }
        checked.push(name);
    }
    assert!(
        checked.len() >= 4,
        "edit/ 目录的四个产品文件全部核对：{checked:?}"
    );

    let own = include_str!("warnings.rs");
    assert!(
        !own.contains("load_model"),
        "第 6 条不引入第二套读盘（模型由入参注入）"
    );
    assert!(
        own.contains("duplicate_root"),
        "判据复用根唯一判据单点（不另写归一 / 前缀比较）"
    );
}
