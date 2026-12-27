//! `edit` 写回原语族的单元测试：4 × `apply_*`（源文本进、改写后的完整源文本出）与
//! 4 × `plan_*`（读盘定位 + 纯函数 + 待落盘产物）。覆盖三态语义（可清空位 / 封闭枚举
//! 位）、表头计数回填、自证链（渲染 → 重解析取计数 → 回填 → 重解析自证 → 回读）、
//! 删除 fail-closed、关系原语的落点（既有关系的声明文件 / 新增关系的 `from` 文件）与
//! 多处声明 fail-closed、`expect` 乐观锁，以及 crate 根出口面与「零写盘 / 零哈希拼装」
//! 两条源码锚。
//!
//! 零 mock：真实 `toml_edit`（排版与 decor 保留即被测能力）+ 真实 `TomlParser`（自证与
//! 回读判据与解析层同源）+ 真实 `ModelGraph`（层级 / 邻接判据单点，不自写前缀扫描）+
//! 真实 `drift::file_hash_of`；临时目录由 std 自建（`TempDir` RAII + `AtomicU64` 唯一
//! 命名，沿 `drift/mod_test.rs` 先例）。私有 helper（`backfill_header_counts` /
//! `finish` / `check_create` / `check_target` / `read_source` / `check_expect` /
//! `relation_hits` / `check_relation_unique`）经 `super::…` 直调（子模块可见父模块私有
//! 项），不为测试新增导出。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::layout::archi_models_dir;
use toml_edit::DocumentMut;

use crate::dto::ElementKind;
use crate::model::{Element, Model};
use crate::parse::{self, SourceParser, TomlParser};
use crate::{
    file_hash, file_hash_of, plan_element_delete, plan_element_upsert, plan_relation_delete,
    plan_relation_upsert, EditError, EditErrorKind, ElementSpec, ModelWrite,
};

use super::{
    check_create, check_expect, check_relation_unique, finish, messages, read_source, relation_hits,
};

// 既有断言的对象一律是**交付文本**：`apply_*` 的产出即 `Result<String, EditError>`
// （`Reorder` 元组已退役），下面三个同名包装保留为用例内的短名调用面。
fn apply_element_spec(source: &str, spec: &ElementSpec) -> Result<String, EditError> {
    super::apply_element_spec(source, spec)
}

fn apply_relation_upsert(
    source: &str,
    from: &str,
    to: &str,
    desc: Option<Option<&str>>,
    apis: Option<&[String]>,
    types: Option<&[String]>,
) -> Result<String, EditError> {
    super::apply_relation_upsert(source, from, to, desc, apis, types)
}

fn apply_relation_delete(source: &str, from: &str, to: &str) -> Result<String, EditError> {
    super::apply_relation_delete(source, from, to)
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
            "archi-edit-test-{}-{}-{}",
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
        let dir = archi_models_dir(&self.0);
        fs::create_dir_all(&dir).expect("创建模型声明目录失败");
        let path = dir.join(name);
        fs::write(&path, content).expect("写模型文件失败");
        path
    }

    /// 按 FQN 落一份单元素模型文件（`<archi_models_dir>/<段链去叶段>/<叶段>.toml`）并回其
    /// 绝对路径——「文件即身份」形态的常态落点。
    fn write_element(&self, fqn: &str, content: &str) -> PathBuf {
        let segments: Vec<&str> = fqn.split('.').collect();
        let leaf = segments.last().copied().unwrap_or(fqn);
        let mut dir = archi_models_dir(&self.0);
        for segment in &segments[..segments.len().saturating_sub(1)] {
            dir = dir.join(segment);
        }
        fs::create_dir_all(&dir).expect("创建模型分段目录失败");
        let path = dir.join(format!("{leaf}.toml"));
        fs::write(&path, content).expect("写模型文件失败");
        path
    }

    /// 全量字节快照（相对路径 → 字节；用于「零写盘」对拍）。
    fn snapshot(&self) -> Vec<(String, Vec<u8>)> {
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
        let mut frontier: Vec<PathBuf> = vec![self.0.clone()];
        while let Some(dir) = frontier.pop() {
            let Ok(read) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    frontier.push(path);
                    continue;
                }
                let relative = path
                    .strip_prefix(&self.0)
                    .expect("相对路径")
                    .to_string_lossy()
                    .replace('\\', "/");
                entries.push((relative, fs::read(&path).expect("读文件")));
            }
        }
        entries.sort();
        entries
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------
// 回读 / 断言 helper
// ---------------------------------------------------------------------------

/// 解析并断言零诊断（自证判据与解析层同源）。
///
/// 夹具里的多元素源是**手改残留形态**（写面已禁「一文件多元素」）：那条结构诊断与
/// 合成源无关，其余诊断仍必须为零（断言面不变）。
fn model_of(source: &str) -> Model {
    let outcome = TomlParser::parse(source);
    let blocking: Vec<&crate::dto::DiagnosticKind> = outcome
        .diagnostics
        .iter()
        .map(|diagnostic| &diagnostic.kind)
        .filter(|kind| **kind != crate::dto::DiagnosticKind::MultipleElementsInFile)
        .collect();
    assert!(blocking.is_empty(), "源应可解析：{blocking:?}");
    outcome.model
}

/// 回读某元素（缺席即测试自身缺陷）。
fn element_of(source: &str, fqn: &str) -> Element {
    model_of(source)
        .element(fqn)
        .cloned()
        .unwrap_or_else(|| panic!("回读应含元素 {fqn}：\n{source}"))
}

/// 回读某关系（缺席即测试自身缺陷）。
fn relation_of<'a>(model: &'a Model, from: &str, to: &str) -> &'a crate::model::Relation {
    model
        .relations
        .iter()
        .find(|relation| relation.from == from && relation.to == to)
        .unwrap_or_else(|| panic!("回读应含关系 {from} → {to}"))
}

/// 某键的整行（`key = …`，容忍键与 `=` 之间的空白；缺席即 `None`）。
fn key_line<'a>(source: &'a str, key: &str) -> Option<&'a str> {
    source.lines().find(|line| {
        line.trim_start()
            .strip_prefix(key)
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    })
}

/// 按行 diff 的变化行下标（行数必须不变）。
fn changed_lines(before: &str, after: &str) -> Vec<usize> {
    let left: Vec<&str> = before.lines().collect();
    let right: Vec<&str> = after.lines().collect();
    assert_eq!(left.len(), right.len(), "行数应不变（就地改值）");
    left.iter()
        .zip(right.iter())
        .enumerate()
        .filter(|(_, (old, new))| old != new)
        .map(|(index, _)| index)
        .collect()
}

/// 表头注释块内第一处 `（N 元素 / M 关系）` 的两个数字。
fn header_counts(source: &str) -> Option<(usize, usize)> {
    for line in source.lines() {
        let Some(open) = line.find('（') else {
            continue;
        };
        let body = &line[open + '（'.len_utf8()..];
        let Some(split) = body.find(" 元素 / ") else {
            continue;
        };
        let elements = body[..split].parse::<usize>().ok()?;
        let tail = &body[split + " 元素 / ".len()..];
        let Some(end) = tail.find(" 关系）") else {
            continue;
        };
        let relations = tail[..end].parse::<usize>().ok()?;
        return Some((elements, relations));
    }
    None
}

/// 判据 + 事实（两入口对拍用）。
fn verdict(failure: &EditError) -> (EditErrorKind, &str) {
    (failure.kind, failure.facts.as_str())
}

/// `summary` 退化调用（只改 summary 一次写回；与 `spec_summary` 同形，保留为用例内短名）。
fn summary_spec(fqn: &str, summary: &str) -> ElementSpec {
    ElementSpec {
        fqn: fqn.to_owned(),
        summary: Some(Some(summary.to_owned())),
        ..Default::default()
    }
}

/// `api` 退化调用（封闭枚举位改值 = `ElementSpec { api }` 的一次调用）。
fn api_spec(fqn: &str, api: &str) -> ElementSpec {
    ElementSpec {
        fqn: fqn.to_owned(),
        api: Some(Some(api.to_owned())),
        ..Default::default()
    }
}

fn spec_entry(fqn: &str, change: Option<Option<&str>>) -> ElementSpec {
    ElementSpec {
        fqn: fqn.to_owned(),
        entry: change.map(|value| value.map(str::to_owned)),
        ..Default::default()
    }
}

fn spec_doc(fqn: &str, change: Option<Option<&str>>) -> ElementSpec {
    ElementSpec {
        fqn: fqn.to_owned(),
        doc: change.map(|value| value.map(str::to_owned)),
        ..Default::default()
    }
}

fn spec_summary(fqn: &str, change: Option<Option<&str>>) -> ElementSpec {
    ElementSpec {
        fqn: fqn.to_owned(),
        summary: change.map(|value| value.map(str::to_owned)),
        ..Default::default()
    }
}

fn read_entry(element: &Element) -> Option<String> {
    element.entry.clone()
}

fn read_doc(element: &Element) -> Option<String> {
    element.doc.clone()
}

fn read_summary(element: &Element) -> Option<String> {
    element.summary.clone()
}

// ---------------------------------------------------------------------------
// 盘面 fixture
// ---------------------------------------------------------------------------

const CORE_SOURCE: &str = concat!(
    "# 核心包（注释须逐字保留）\n",
    "[element.\"App.Auth\"]\n",
    "kind = \"composite\"\n",
    "summary = \"认证\"\n",
);

/// 表头计数准确的源（3 元素 / 1 关系，两元素带摘要）：改成同值即零字节差异。
const HEADER_SOURCE: &str = concat!(
    "# 01 · 认证（1 元素 / 1 关系）\n",
    "[element.\"App.Auth\"]\n",
    "kind = \"composite\"\n",
    "summary = \"认证\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"App.Auth\"\n",
    "to = \"App.Billing\"\n",
);

/// 六个可清空位齐备（`entry` / `doc` / `summary`）。
const FIELDS_SOURCE: &str = concat!(
    "[element.\"App.Auth\"]\n",
    "kind = \"composite\"\n",
    "entry = \"src/auth/token.ts\"\n",
    "doc = \"docs/auth.md\"\n",
    "summary = \"认证\"\n",
);

/// 集合位齐备（`path` / `metadata`）。
const COLLECTION_SOURCE: &str = concat!(
    "[element.\"App.Auth\"]\n",
    "kind = \"composite\"\n",
    "path = [\"src/auth\"]\n",
    "metadata = { owner = \"core\" }\n",
);

/// 三条关系（含空行与一条 `desc`）：更新 / 删除只动命中条。
///
/// 关系序按 R1 合规（`A` 组两段相邻、组间按首现序），故「不动臂」与源逐字节相等。
const RELATIONS_SOURCE: &str = concat!(
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"B\"\n",
    "desc = \"旧说明\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"C\"\n",
);

/// 一条带 `apis` 的关系（三态判据面）。
const APIS_SOURCE: &str = concat!(
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"B\"\n",
    "apis = [\"open\", \"close\"]\n",
);

/// 两元素两关系 + 准确表头（关系删除计数随动面）。
const RELATION_PLAN_SOURCE: &str = concat!(
    "# 01 · 核心（1 元素 / 2 关系）\n",
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"B\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"C\"\n",
);

/// 简单两元素一关系模型（plan 面通用起点）。
const TWO_ELEMENTS_SOURCE: &str = concat!(
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"B\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"B\"\n",
);

/// parser 面结构诊断源（`package` 至多一条包根 ⇒ `invalidValue`）。
const DIAGNOSTIC_SOURCE: &str = "[element.\"App\"]\nkind = \"package\"\npath = [\"a\", \"b\"]\n";

/// 跨文件关系的 `from` 侧文件（复刻本仓 `Desktop → Desktop.Components.Ui` 的形态：
/// `from` 元素在 `01-app.toml`、该关系声明在 `06-frontend.toml`）。
const SPLIT_FROM_SOURCE: &str = concat!(
    "# 01 · app（1 元素 / 0 关系）\n",
    "[element.\"Desktop\"]\n",
    "kind = \"package\"\n",
);

/// 跨文件关系的声明侧文件（表头计数准确；两条关系都是祖先 → 后代，无结构诊断）。
const SPLIT_RELATION_SOURCE: &str = concat!(
    "# 06 · frontend（2 元素 / 2 关系）\n",
    "[element.\"Desktop.Components\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"Desktop.Components.Ui\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"Desktop\"\n",
    "to = \"Desktop.Components.Ui\"\n",
    "desc = \"旧说明\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"Desktop\"\n",
    "to = \"Desktop.Components\"\n",
);

/// 同一源内 `(from, to)` 两处声明（文件面 `RelationDuplicated` 的起点）。
const DUPLICATED_IN_SOURCE: &str = concat!(
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"B\"\n",
    "desc = \"第一处\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"B\"\n",
    "desc = \"第二处\"\n",
);

/// 模型面重复声明的元素侧文件（`01-app.toml`）。
const DUPLICATED_APP_SOURCE: &str = concat!(
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"B\"\n",
);

/// 模型面重复声明的第二处（`06-frontend.toml`：跨文件同一对再声明一次）。
const DUPLICATED_FRONTEND_SOURCE: &str = "[[relation]]\nfrom = \"A\"\nto = \"B\"\n";

/// 关系身份键的元素侧 + 同对第一处（`01-app.toml`）。
const IDENTITY_APP_SOURCE: &str = concat!(
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"B\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"C\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"B\"\n",
);

/// 关系身份键的跨文件第二处 + 两个近似形态（同 `from` 不同 `to` / 同 `to` 不同 `from`）。
const IDENTITY_FRONTEND_SOURCE: &str = concat!(
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"B\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"C\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"C\"\n",
    "to = \"B\"\n",
);

// ---------------------------------------------------------------------------
// `apply_element_spec`：正向
// ---------------------------------------------------------------------------

/// 正向：改一个字段只动目标行，其余元素 / 注释逐字保留、读回为新值。
#[test]
fn 改字段只动目标行且其余逐字保留() {
    let before = model_of(CORE_SOURCE);
    let cases = [("App.Auth", "认证域")];
    for (fqn, summary) in cases {
        let rendered = apply_element_spec(CORE_SOURCE, &summary_spec(fqn, summary))
            .unwrap_or_else(|failure| panic!("{fqn} 改到 {summary} 应成功：{failure:?}"));

        let changed = changed_lines(CORE_SOURCE, &rendered);
        assert_eq!(changed.len(), 1, "{fqn} 按行 diff 恰 1 行：{changed:?}");
        let target = rendered.lines().nth(changed[0]).expect("目标行");
        assert!(
            target.contains(&format!("summary = \"{summary}\"")),
            "目标行为新摘要：{target}"
        );
        assert!(
            rendered.contains("# 核心包（注释须逐字保留）"),
            "注释逐字保留：\n{rendered}"
        );

        for element in &before.elements {
            let reread = element_of(&rendered, &element.fqn);
            if element.fqn == fqn {
                assert_eq!(reread.summary.as_deref(), Some(summary), "{fqn} 读回新摘要");
            } else {
                assert_eq!(
                    reread.summary, element.summary,
                    "非目标元素摘要不变：{}",
                    element.fqn
                );
            }
        }
    }
}

/// 正向：把 `summary` 改成其当前值 ⇒ 与源逐字节相等（回填 no-op + decor 沿用）。
#[test]
fn 同值改字段产出零字节差异() {
    {
        let (fqn, summary) = ("App.Auth", "认证");
        let rendered = apply_element_spec(HEADER_SOURCE, &summary_spec(fqn, summary))
            .unwrap_or_else(|failure| panic!("{fqn} 改成当前值应成功：{failure:?}"));
        assert_eq!(rendered, HEADER_SOURCE, "{fqn} 改成当前值应与源逐字节相等");
    }
}

/// 可清空位的一臂：键名 + 「构造带该位三态的 spec」+ 「回读该位」+ 该位的合法写法样例。
type ClearableArm = (
    &'static str,
    fn(&str, Option<Option<&str>>) -> ElementSpec,
    fn(&Element) -> Option<String>,
    &'static str,
);

/// 正向（矩阵：3 位 × 3 态）：`entry` / `doc` / `summary` 的三态逐位可辨。
///
/// 设值样例按位分列：`entry` 的值面受解析期校验（repo 相对 + 源扩展名），写 "新值" 一类
/// 非路径文本会在自证重解析时得到 `invalidValue`，故只有 `doc` / `summary` 用自由文本。
#[test]
fn 三态逐位可辨() {
    let cases: [ClearableArm; 3] = [
        ("entry", spec_entry, read_entry, "src/auth/token.ts"),
        ("doc", spec_doc, read_doc, "新文档"),
        ("summary", spec_summary, read_summary, "新摘要"),
    ];
    for (key, build, read, sample) in cases {
        const FQN: &str = "App.Auth";

        let untouched = apply_element_spec(FIELDS_SOURCE, &build(FQN, None)).expect("不动臂应成功");
        assert_eq!(untouched, FIELDS_SOURCE, "{key} 的 None 臂整份零差异");
        assert_eq!(key_line(&untouched, key), key_line(FIELDS_SOURCE, key));

        let cleared =
            apply_element_spec(FIELDS_SOURCE, &build(FQN, Some(None))).expect("清空臂应成功");
        assert!(
            key_line(&cleared, key).is_none(),
            "{key} 清空臂删键：\n{cleared}"
        );
        assert_eq!(read(&element_of(&cleared, FQN)), None, "{key} 回读 None");

        let written = apply_element_spec(FIELDS_SOURCE, &build(FQN, Some(Some(sample))))
            .expect("设值臂应成功");
        assert_eq!(
            read(&element_of(&written, FQN)),
            Some(sample.to_owned()),
            "{key} 回读新值"
        );
    }
}

/// 正向（矩阵：2 位 × 3 态）：集合位清空即删键，MUST NOT 写出空数组 / 空表。
#[test]
fn 集合位清空即删键不写空集合() {
    const FQN: &str = "App.Auth";

    let untouched = apply_element_spec(
        COLLECTION_SOURCE,
        &ElementSpec {
            fqn: FQN.to_owned(),
            ..Default::default()
        },
    )
    .expect("不动臂应成功");
    assert_eq!(untouched, COLLECTION_SOURCE, "两位的 None 臂整份零差异");

    let cleared = apply_element_spec(
        COLLECTION_SOURCE,
        &ElementSpec {
            fqn: FQN.to_owned(),
            path: Some(Vec::new()),
            metadata: Some(BTreeMap::new()),
            ..Default::default()
        },
    )
    .expect("清空臂应成功");
    assert!(
        key_line(&cleared, "path").is_none(),
        "path 键删净：\n{cleared}"
    );
    assert!(
        key_line(&cleared, "metadata").is_none(),
        "metadata 键删净：\n{cleared}"
    );
    assert!(!cleared.contains("path = []"), "零空数组形态");
    assert!(!cleared.contains("metadata = {"), "零空表形态");
    let reread = element_of(&cleared, FQN);
    assert!(reread.path.is_empty() && reread.metadata.is_empty());

    let mut metadata = BTreeMap::new();
    metadata.insert("owner".to_owned(), "auth".to_owned());
    let written = apply_element_spec(
        COLLECTION_SOURCE,
        &ElementSpec {
            fqn: FQN.to_owned(),
            path: Some(vec!["src/auth".to_owned(), "src/token".to_owned()]),
            metadata: Some(metadata),
            ..Default::default()
        },
    )
    .expect("设值臂应成功");
    let reread = element_of(&written, FQN);
    assert_eq!(
        reread.path,
        vec!["src/auth".to_owned(), "src/token".to_owned()]
    );
    assert_eq!(
        reread.metadata.get("owner").map(String::as_str),
        Some("auth"),
        "内联表逐项回读"
    );
    assert!(written.contains("path = ["), "写内联数组：\n{written}");
}

/// 正向：`api` 三态（`"none"` / 显式地址）逐态写出；未给 `api` 即不动。
#[test]
fn 封闭枚举位显式化缺省不是清空() {
    let source = concat!("[element.\"App.Auth\"]\n", "kind = \"composite\"\n");

    let api_written = apply_element_spec(source, &api_spec("App.Auth", "src/auth/lib.rs"))
        .expect("写显式协议地址应成功");
    assert_eq!(
        key_line(&api_written, "api"),
        Some("api = \"src/auth/lib.rs\"")
    );
    assert_eq!(
        element_of(&api_written, "App.Auth").api.as_deref(),
        Some("src/auth/lib.rs")
    );

    let none_written =
        apply_element_spec(source, &api_spec("App.Auth", "none")).expect("写 api = none 应成功");
    assert_eq!(key_line(&none_written, "api"), Some("api = \"none\""));
    assert_eq!(
        element_of(&none_written, "App.Auth").api.as_deref(),
        Some("none")
    );

    let closed = apply_element_spec(
        &api_written,
        &ElementSpec {
            fqn: "App.Auth".to_owned(),
            ..Default::default()
        },
    )
    .expect("不动臂应成功");
    assert_eq!(closed, api_written, "未给 api 即不动");

    let strict = apply_element_spec(source, &api_spec("App.Auth", "none")).expect("设 none 应成功");
    let reverted = apply_element_spec(&strict, &api_spec("App.Auth", "src/auth/lib.rs"))
        .expect("改回显式地址应成功");
    assert_eq!(
        key_line(&reverted, "api"),
        Some("api = \"src/auth/lib.rs\""),
        "改回后写出目标值"
    );
}

/// 正向：新建元素按 `kind` / `api` / `entry` / `path` / `doc` / `summary` /
/// `metadata` 规范字段序整表写出，逐字段回读相符。
#[test]
fn 新建元素按规范字段序整表写出() {
    // 新建元素恒落自己的文件（`element_path` 派生）：空源是它的合法起点
    let source = "";
    let mut metadata = BTreeMap::new();
    metadata.insert("owner".to_owned(), "core".to_owned());
    let spec = ElementSpec {
        fqn: "App.New".to_owned(),
        kind: Some(ElementKind::Module),
        api: Some(Some("none".to_owned())),
        entry: Some(Some("src/new/index.ts".to_owned())),
        path: Some(vec!["src/new".to_owned()]),
        doc: Some(Some("docs/new.md".to_owned())),
        summary: Some(Some("新模块".to_owned())),
        metadata: Some(metadata),
        relations: Vec::new(),

        expect: None,
    };
    let rendered = apply_element_spec(source, &spec).expect("新建应成功");
    let header = rendered
        .find("[element.\"App.New\"]")
        .expect("新增单层表头");
    assert!(
        rendered.starts_with("[element.\"App.New\"]"),
        "空源起手 ⇒ 新表即全文首块：\n{rendered}"
    );

    let body = &rendered[header..];
    let order = ["kind", "api", "entry", "path", "doc", "summary", "metadata"];
    let mut previous = 0;
    for key in order {
        let index = body
            .find(&format!("\n{key} = "))
            .unwrap_or_else(|| panic!("{key} 应在新建表内：\n{body}"));
        assert!(index >= previous, "字段序固定，{key} 越位：\n{body}");
        previous = index;
    }

    let reread = element_of(&rendered, "App.New");
    assert_eq!(reread.kind, ElementKind::Module);
    assert_eq!(reread.api.as_deref(), Some("none"));
    assert_eq!(reread.entry.as_deref(), Some("src/new/index.ts"));
    assert_eq!(reread.path, vec!["src/new".to_owned()]);
    assert_eq!(reread.doc.as_deref(), Some("docs/new.md"));
    assert_eq!(reread.summary.as_deref(), Some("新模块"));
    assert_eq!(
        reread.metadata.get("owner").map(String::as_str),
        Some("core")
    );
}

/// 正向（矩阵：3 形态）：写面零重排——既有键沿用原 decor，新键追加表尾，
/// `entry` / `api` 的相对序逐字保留。
#[test]
fn 写面零重排且沿用原decor() {
    let decorated = concat!(
        "[element.\"App.Auth\"]\n",
        "kind = \"composite\"\n",
        "  summary   =   \"旧摘要\"   # 摘要说明\n",
    );
    let rendered =
        apply_element_spec(decorated, &summary_spec("App.Auth", "新摘要")).expect("改摘要应成功");
    assert_eq!(
        key_line(&rendered, "summary"),
        Some("  summary   =   \"新摘要\"   # 摘要说明"),
        "沿用原 decor（缩进 / 行内注释逐字）：\n{rendered}"
    );

    let appendable = concat!(
        "[element.\"App.Auth\"]\n",
        "kind = \"composite\"\n",
        "summary = \"认证\"\n",
        "path = [\"src/auth\"]\n",
    );
    let rendered = apply_element_spec(
        appendable,
        &ElementSpec {
            fqn: "App.Auth".to_owned(),
            doc: Some(Some("docs/auth.md".to_owned())),
            ..Default::default()
        },
    )
    .expect("追加新键应成功");
    let doc_index = rendered.find("doc = ").expect("新键在场");
    assert!(
        doc_index > rendered.find("path = ").expect("path 在案"),
        "新键追加到元素表尾（不按规范序插队）：\n{rendered}"
    );

    let before_api = concat!(
        "[element.\"App.Auth\"]\n",
        "kind = \"composite\"\n",
        "summary = \"认证\"\n",
        "entry = \"./packages/desktop/src/auth/token.ts\"\n",
        "api = \"none\"\n",
    );
    let after_api = concat!(
        "[element.\"App.Auth\"]\n",
        "kind = \"composite\"\n",
        "summary = \"认证\"\n",
        "api = \"none\"\n",
        "entry = \"./packages/desktop/src/auth/token.ts\"\n",
    );
    for source in [before_api, after_api] {
        let rendered =
            apply_element_spec(source, &summary_spec("App.Auth", "认证")).expect("同值写回应成功");
        assert!(
            rendered.contains("entry = \"./packages/desktop/src/auth/token.ts\""),
            "`entry` 行逐字保留（`./` 前缀不归一、不重排）：\n{rendered}"
        );
        let entry_line = rendered
            .lines()
            .position(|line| line.starts_with("entry = "))
            .expect("entry 行在案");
        let api_line = rendered
            .lines()
            .position(|line| line.starts_with("api = "))
            .expect("api 行在案");
        assert_eq!(
            entry_line < api_line,
            source.find("entry = ").expect("源含 entry") < source.find("api = ").expect("源含 api"),
            "相对序逐字保留（写面零重排）：\n{rendered}"
        );
        assert_eq!(
            element_of(&rendered, "App.Auth").entry.as_deref(),
            Some("./packages/desktop/src/auth/token.ts"),
            "读回 `entry` 逐字相等"
        );
    }

    let plain = concat!(
        "[element.\"App.Auth\"]\n",
        "kind = \"composite\"\n",
        "summary = \"认证\"\n",
        "path = [\"src/auth\"]\n",
    );
    let rendered =
        apply_element_spec(plain, &summary_spec("App.Auth", "认证2")).expect("改摘要应成功");
    assert!(
        !rendered.contains("entry"),
        "无 `entry` 的源改摘要后仍无该键（不臆造字段）：\n{rendered}"
    );
}

// ---------------------------------------------------------------------------
// `apply_element_spec`：异常（零文本产出即 `Err` 的返回类型保证）
// ---------------------------------------------------------------------------

/// 异常：元素在案且给了 `kind`（新建意图）⇒ `ElementAlreadyExists`。
#[test]
fn 在案元素给kind即拒() {
    let spec = ElementSpec {
        fqn: "App.Auth".to_owned(),
        kind: Some(ElementKind::Composite),
        ..Default::default()
    };
    let failure = apply_element_spec(CORE_SOURCE, &spec).expect_err("在案 + kind 应拒");
    assert_eq!(failure.kind, EditErrorKind::ElementAlreadyExists);
    assert!(
        failure.facts.contains("App.Auth"),
        "facts 点名元素：{}",
        failure.facts
    );
    assert!(
        failure.facts.contains("省去 kind"),
        "facts 给出路：{}",
        failure.facts
    );
    assert_eq!(failure.message(), format!("元素已在案：{}", failure.facts));
}

/// 异常：元素缺席且缺 `kind`（含全缺省 `ElementSpec`）⇒ `ElementKindMissing`。
#[test]
fn 缺席元素缺kind即拒() {
    let spec = ElementSpec {
        fqn: "App.Missing".to_owned(),
        ..Default::default()
    };
    let failure = apply_element_spec(CORE_SOURCE, &spec).expect_err("缺席 + 缺 kind 应拒");
    assert_eq!(failure.kind, EditErrorKind::ElementKindMissing);
    assert!(
        failure.facts.contains("App.Missing") && failure.facts.contains("不在案"),
        "facts 点名 FQN 不在案：{}",
        failure.facts
    );
}

/// 异常：元素声明非表形态 ⇒ `ElementNotTable`。
#[test]
fn 元素声明非表形态即拒() {
    let source = "element.\"App\" = \"x\"\n";
    let failure = apply_element_spec(
        source,
        &ElementSpec {
            fqn: "App".to_owned(),
            ..Default::default()
        },
    )
    .expect_err("非表形态应拒");
    assert_eq!(failure.kind, EditErrorKind::ElementNotTable);
    assert!(
        failure.facts.contains("App") && failure.facts.contains("无法写回"),
        "facts 含 FQN 与「无法写回」：{}",
        failure.facts
    );
}

/// 异常：源不可解析 ⇒ `SourceParseFailed`（facts 为 parser 原文，零加工）。
#[test]
fn 坏源解析失败零文本() {
    let failure = apply_element_spec(
        "[element.\"App]\nkind = \"package\"\n",
        &ElementSpec {
            fqn: "App".to_owned(),
            ..Default::default()
        },
    )
    .expect_err("坏源应 Err");
    assert_eq!(failure.kind, EditErrorKind::SourceParseFailed);
    assert!(!failure.facts.is_empty(), "facts 为 parser 原文");
}

/// 异常：越界值只由重解析自证拒绝（写面零第二份值域判据）。
#[test]
fn 越界值只由重解析自证拒绝() {
    let failure = apply_element_spec(
        "[element.\"App\"]\nkind = \"package\"\n",
        &ElementSpec {
            fqn: "App".to_owned(),
            path: Some(vec!["a".to_owned(), "b".to_owned()]),
            ..Default::default()
        },
    )
    .expect_err("package 两条 path 应被自证拒绝");
    assert_eq!(failure.kind, EditErrorKind::RenderSelfCheck);
    assert!(
        failure.facts.contains("重解析出 1 条诊断"),
        "facts 含诊断条数：{}",
        failure.facts
    );
    assert!(
        failure.facts.contains("invalidValue"),
        "拒绝理由是 parser 诊断（非写面自写规则）：{}",
        failure.facts
    );
}

/// 异常（矩阵：7 形态 + 1 对照）：新建 FQN 七形态皆拒；既有元素的同形态 FQN 不重做校验。
#[test]
fn 新建fqn七形态皆拒() {
    let rejects = [
        "",
        "App Auth",
        "App\"Auth",
        "App[",
        "App]",
        "App#x",
        "App\n.Auth",
    ];
    for fqn in rejects {
        let spec = ElementSpec {
            fqn: fqn.to_owned(),
            kind: Some(ElementKind::Module),
            ..Default::default()
        };
        let Err(failure) = apply_element_spec(CORE_SOURCE, &spec) else {
            panic!("{fqn:?} 应被拒（写面要把它渲染成键）")
        };
        assert_eq!(
            failure.kind,
            EditErrorKind::FqnInvalid,
            "{fqn:?} 应 FqnInvalid"
        );
        assert!(
            failure.facts.contains(&format!("{fqn:?}")),
            "facts 含形态：{}",
            failure.facts
        );
    }

    let existing = "[element.\"App.🚀Auth\"]\nkind = \"module\"\n";
    let rendered = apply_element_spec(existing, &summary_spec("App.🚀Auth", "摘要"))
        .expect("既有元素只由 parser 判形态（合法键即写回）");
    assert_eq!(
        element_of(&rendered, "App.🚀Auth").summary.as_deref(),
        Some("摘要")
    );
}

/// 边界（矩阵：空源 / 超长与 emoji FQN / 排版五形态 / 500 元素规模）。
#[test]
fn 特殊字符与排版与规模边界() {
    let minimal = apply_element_spec(
        "",
        &ElementSpec {
            fqn: "App".to_owned(),
            kind: Some(ElementKind::Package),
            ..Default::default()
        },
    )
    .expect("空源新建应成功");
    assert!(
        minimal.contains("[element.") && minimal.contains("kind = \"package\""),
        "最小文件：\n{minimal}"
    );
    assert_eq!(model_of(&minimal).elements.len(), 1);

    for fqn in ["X".repeat(1200), "App.🚀Auth".to_owned()] {
        let spec = ElementSpec {
            fqn: fqn.clone(),
            kind: Some(ElementKind::Module),
            ..Default::default()
        };
        let rendered = apply_element_spec("", &spec)
            .unwrap_or_else(|failure| panic!("特殊 FQN {fqn:?} 应可写回：{failure:?}"));
        assert_eq!(
            element_of(&rendered, &fqn).kind,
            ElementKind::Module,
            "读回 {fqn:?}"
        );
    }

    let spaced = concat!(
        "[element.\"App.Billing\"]\n",
        "  kind   =   \"module\"   # 缩进与行内注释\n",
        "\n",
        "\n",
        "summary = \"计费\"\n",
    );
    let rendered =
        apply_element_spec(spaced, &summary_spec("App.Billing", "计费")).expect("改摘要应成功");
    assert!(
        rendered.contains("  kind   =   \"module\"   # 缩进与行内注释"),
        "缩进与行内注释逐字保留：\n{rendered}"
    );
    assert_eq!(
        rendered.matches('\n').count(),
        spaced.matches('\n').count(),
        "空行不增删"
    );
    assert_eq!(
        element_of(&rendered, "App.Billing").summary.as_deref(),
        Some("计费")
    );

    let no_trailing = "[element.\"App\"]\nkind = \"package\"";
    let rendered =
        apply_element_spec(no_trailing, &summary_spec("App", "摘要")).expect("改摘要应成功");
    assert_eq!(
        element_of(&rendered, "App").summary.as_deref(),
        Some("摘要")
    );
    assert!(
        rendered.starts_with("[element.\"App\"]\nkind = \"package\"\n"),
        "无尾换行源的正文逐字保留：{rendered:?}"
    );

    let crlf = "[element.\"App\"]\r\nkind = \"package\"\r\n";
    let rendered =
        apply_element_spec(crlf, &summary_spec("App", "摘要")).expect("CRLF 源改摘要应成功");
    assert_eq!(
        element_of(&rendered, "App").summary.as_deref(),
        Some("摘要"),
        "CRLF 下值正确"
    );

    // 规模边界：单元素文件 + 500 条 `path`（每元素一份 toml ⇒ 规模在字段面而非元素数）
    let mut large = String::from("[element.\"App.Mod250\"]\nkind = \"module\"\npath = [\n");
    for index in 0..500 {
        large.push_str(&format!("  \"src/mod{index:03}\",\n"));
    }
    large.push_str("]\nsummary = \"旧\"\n");
    let rendered = apply_element_spec(&large, &summary_spec("App.Mod250", "摘要"))
        .expect("规模面改摘要应成功");
    assert_eq!(changed_lines(&large, &rendered).len(), 1, "只有目标行变化");
    assert_eq!(
        element_of(&rendered, "App.Mod250").path.len(),
        500,
        "集合位 500 条逐项保留"
    );
}

// ---------------------------------------------------------------------------
// `apply_element_delete`
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// `apply_relation_upsert`
// ---------------------------------------------------------------------------

/// 正向：既有 `(from, to)` 改 `desc` ⇒ 条数不变，其余条目（含空行与注释）逐字保留。
#[test]
fn 关系命中走更新条数不变() {
    let rendered =
        apply_relation_upsert(RELATIONS_SOURCE, "A", "B", Some(Some("新说明")), None, None)
            .expect("更新应成功");
    let model = model_of(&rendered);
    assert_eq!(model.relations.len(), 2, "条数不变");
    assert_eq!(
        relation_of(&model, "A", "B").description.as_deref(),
        Some("新说明")
    );
    assert_eq!(
        relation_of(&model, "A", "C").description,
        None,
        "其余条目不动"
    );
    assert!(
        rendered.contains("[[relation]]\nfrom = \"A\"\nto = \"C\"\n"),
        "其余条目逐字保留：\n{rendered}"
    );
}

/// 正向（矩阵：4 形态）：`desc` 三态逐位可辨，空串仍可解析。
#[test]
fn 关系desc三态逐位可辨() {
    let untouched =
        apply_relation_upsert(RELATIONS_SOURCE, "A", "B", None, None, None).expect("不动臂应成功");
    assert_eq!(untouched, RELATIONS_SOURCE, "desc None 即整份零差异");

    let cleared = apply_relation_upsert(RELATIONS_SOURCE, "A", "B", Some(None), None, None)
        .expect("清空臂应成功");
    assert!(
        key_line(&cleared, "desc").is_none(),
        "desc 键消失：\n{cleared}"
    );
    assert_eq!(
        relation_of(&model_of(&cleared), "A", "B").description,
        None,
        "回读 None"
    );

    let written = apply_relation_upsert(RELATIONS_SOURCE, "A", "B", Some(Some("说明")), None, None)
        .expect("设值臂应成功");
    assert_eq!(
        relation_of(&model_of(&written), "A", "B")
            .description
            .as_deref(),
        Some("说明")
    );

    let empty = apply_relation_upsert(RELATIONS_SOURCE, "A", "B", Some(Some("")), None, None)
        .expect("空串应可写回");
    assert_eq!(
        relation_of(&model_of(&empty), "A", "B")
            .description
            .as_deref(),
        Some("")
    );
}

/// 正向（矩阵：3 态）：`apis` 清空即删键（MUST NOT 写空数组），设值逐项回读。
#[test]
fn 关系apis清空即删键() {
    let untouched =
        apply_relation_upsert(APIS_SOURCE, "A", "B", None, None, None).expect("不动臂应成功");
    assert_eq!(untouched, APIS_SOURCE, "apis None 即整份零差异");

    let empty: Vec<String> = Vec::new();
    let cleared = apply_relation_upsert(APIS_SOURCE, "A", "B", None, Some(empty.as_slice()), None)
        .expect("清空臂应成功");
    assert!(!cleared.contains("apis"), "apis 键消失：\n{cleared}");
    assert!(
        relation_of(&model_of(&cleared), "A", "B").apis.is_empty(),
        "回读为空"
    );

    let names = vec!["open".to_owned(), "close".to_owned()];
    let written = apply_relation_upsert(APIS_SOURCE, "A", "B", None, Some(names.as_slice()), None)
        .expect("设值臂应成功");
    assert_eq!(
        relation_of(&model_of(&written), "A", "B").apis,
        names,
        "原文序逐项回读"
    );
}

/// 正向（矩阵：追加 / 零关系文件）：缺席即追加条目，并回其 `from` 组组尾（不是条目数组
/// 尾——组后还有别人的条目）；`relation` 键缺席即新建条目数组。
#[test]
fn 关系缺席追加且缺键即建数组() {
    let rendered =
        apply_relation_upsert(RELATIONS_SOURCE, "A", "A", Some(Some("自述")), None, None)
            .expect("追加应成功");
    let model = model_of(&rendered);
    assert_eq!(model.relations.len(), 3, "追加一条");
    assert_eq!(
        relation_of(&model, "A", "A").description.as_deref(),
        Some("自述")
    );
    assert_eq!(
        rendered.matches("[[relation]]").count(),
        3,
        "每条一个表头（不合并）"
    );

    let anchor = rendered
        .find("from = \"A\"\nto = \"A\"")
        .expect("新条目在案");
    let block_start = rendered[..anchor].rfind("[[relation]]").expect("表头在案");
    let block = &rendered[block_start..];
    let from_index = block.find("from = ").expect("from 在场");
    let to_index = block.find("to = ").expect("to 在场");
    let desc_index = block.find("desc = ").expect("desc 在场");
    assert!(
        from_index < to_index && to_index < desc_index,
        "键序 from / to / desc：\n{block}"
    );
    assert!(
        block_start > rendered.find("to = \"C\"").expect("既有条目在案"),
        "新条目追加在既有条目之后：\n{rendered}"
    );

    let zero_relation = concat!("[element.\"A\"]\n", "kind = \"module\"\n");
    let rendered = apply_relation_upsert(zero_relation, "A", "B", None, None, None)
        .expect("缺 relation 键即建数组");
    assert!(
        rendered.contains("[[relation]]"),
        "新建条目数组：\n{rendered}"
    );
    assert_eq!(model_of(&rendered).relations.len(), 1);
}

/// 异常（矩阵：3 值）：越界 `apis` 值只由重解析自证拒绝。
#[test]
fn apis越界值只由自证拒绝() {
    let cases = [
        vec!["A".to_owned(), "A".to_owned()],
        vec![String::new()],
        vec!["a::b".to_owned()],
    ];
    for names in cases {
        let failure =
            apply_relation_upsert(APIS_SOURCE, "A", "B", None, Some(names.as_slice()), None)
                .expect_err("越界 apis 应被自证拒绝");
        assert_eq!(failure.kind, EditErrorKind::RenderSelfCheck);
        assert!(
            failure.facts.contains("invalidValue"),
            "拒绝理由来自 parser 诊断：{}",
            failure.facts
        );
    }
}

/// 异常：源不可解析 ⇒ `SourceParseFailed`（零文本）。
#[test]
fn 关系写入坏源零文本() {
    let failure = apply_relation_upsert(
        "[element.\"A\"\nkind = \"module\"\n",
        "A",
        "B",
        None,
        None,
        None,
    )
    .expect_err("坏源应 Err");
    assert_eq!(failure.kind, EditErrorKind::SourceParseFailed);
}

/// 边界（矩阵：多条中间条 / 特殊字符端点）：更新只动命中条。
#[test]
fn 多条目更新只动命中条() {
    let rendered =
        apply_relation_upsert(RELATIONS_SOURCE, "A", "C", Some(Some("中间条")), None, None)
            .expect("更新中间条应成功");
    let model = model_of(&rendered);
    assert_eq!(model.relations.len(), 2);
    assert_eq!(
        relation_of(&model, "A", "C").description.as_deref(),
        Some("中间条")
    );
    assert_eq!(
        relation_of(&model, "A", "B").description.as_deref(),
        Some("旧说明"),
        "其余条目保持原值"
    );

    let emoji = "App.🚀Auth";
    let long = "Y".repeat(1200);
    let source = format!(
        "[element.\"{emoji}\"]\nkind = \"module\"\n\n\
         [[relation]]\nfrom = \"{emoji}\"\nto = \"{long}\"\n"
    );
    let rendered = apply_relation_upsert(&source, emoji, &long, Some(Some("跨语言")), None, None)
        .expect("特殊端点应可写回");
    assert_eq!(
        relation_of(&model_of(&rendered), emoji, &long)
            .description
            .as_deref(),
        Some("跨语言")
    );
}

// ---------------------------------------------------------------------------
// `apply_relation_delete`
// ---------------------------------------------------------------------------

/// 正向：三条关系中删中间一条 ⇒ 该条目离场，其余条目与元素逐字保留。
#[test]
fn 关系删除只动命中条() {
    let rendered = apply_relation_delete(RELATIONS_SOURCE, "A", "C").expect("删除应成功");
    let model = model_of(&rendered);
    assert_eq!(model.relations.len(), 1, "关系回读条数 −1");
    assert!(
        !model
            .relations
            .iter()
            .any(|relation| relation.from == "A" && relation.to == "C"),
        "命中条离场"
    );
    assert_eq!(model.elements.len(), 1, "元素逐字保留");
    assert!(
        rendered.contains("[element.\"A\"]\nkind = \"module\""),
        "元素表不重排：\n{rendered}"
    );
}

/// 异常：关系缺席 ⇒ `RelationNotFound`，facts 列该文件现有 `from → to` 对。
#[test]
fn 关系缺席列出该文件现有对() {
    let failure = apply_relation_delete(RELATIONS_SOURCE, "C", "A").expect_err("关系缺席应 Err");
    assert_eq!(failure.kind, EditErrorKind::RelationNotFound);
    assert!(
        failure.facts.contains("C → A"),
        "facts 点名目标对：{}",
        failure.facts
    );
    for pair in ["A → B", "A → C"] {
        assert!(
            failure.facts.contains(pair),
            "facts 列现有对 {pair}：{}",
            failure.facts
        );
    }
}

/// 边界（矩阵：删净 / 同 from 不同 to / 同 to 不同 from）：`(from, to)` 双等是唯一口径。
#[test]
fn 关系删除双等匹配与删净() {
    let only = concat!(
        "[element.\"A\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[[relation]]\n",
        "from = \"A\"\n",
        "to = \"B\"\n",
    );
    let rendered = apply_relation_delete(only, "A", "B").expect("删净应成功");
    assert_eq!(model_of(&rendered).relations.len(), 0, "关系数归零且可解析");

    let rendered = apply_relation_delete(RELATIONS_SOURCE, "A", "B").expect("删命中条应成功");
    let model = model_of(&rendered);
    assert_eq!(model.relations.len(), 1);
    assert!(
        model
            .relations
            .iter()
            .any(|relation| relation.from == "A" && relation.to == "C"),
        "同 from 的另一条保留"
    );

    let rendered = apply_relation_delete(RELATIONS_SOURCE, "A", "C").expect("删命中条应成功");
    let model = model_of(&rendered);
    assert!(
        model
            .relations
            .iter()
            .any(|relation| relation.from == "A" && relation.to == "B"),
        "同 from 的另一条保留（`to` 不同的近似形态）"
    );
    assert_eq!(model.relations.len(), 1);
}

/// 异常（矩阵：2 入口）：同一源内 `(from, to)` 两处声明 ⇒ 两函数均
/// `RelationDuplicated`（文件面 facts 点名处数与「同一源内多处声明」），零文本产出。
#[test]
fn 同源重复声明fail_closed() {
    let upsert_failure =
        apply_relation_upsert(DUPLICATED_IN_SOURCE, "A", "B", Some(Some("改")), None, None)
            .expect_err("同源两处 upsert 应拒");
    let delete_failure =
        apply_relation_delete(DUPLICATED_IN_SOURCE, "A", "B").expect_err("同源两处 delete 应拒");

    for failure in [&upsert_failure, &delete_failure] {
        assert_eq!(failure.kind, EditErrorKind::RelationDuplicated);
        assert!(
            failure.facts.contains("A → B 在同一源内多处声明（2 处）"),
            "文件面 facts 点名目标对与处数：{}",
            failure.facts
        );
        assert!(
            failure.facts.contains("先删除重复条目"),
            "facts 给出下一步：{}",
            failure.facts
        );
        let message = failure.message();
        assert!(
            message.starts_with("关系多处声明："),
            "判据句与文案族同源：{message}"
        );
        assert!(!message.contains("改档"), "判据句操作中立：{message}");
    }

    // 对照臂：同一源内该对只有一处 ⇒ 走各自规则（不报 RelationDuplicated）。
    let rendered = apply_relation_delete(RELATIONS_SOURCE, "A", "B").expect("唯一命中应删成功");
    assert_eq!(model_of(&rendered).relations.len(), 1, "只删该条");
}

/// 边界（矩阵：既有 / 新增 / 删除三臂）：重解析的关系条数分别不变 / +1 / −1——
/// 「更新而非追加副本」与「只删一条」的结构性判据（不符即 `ReadBackMismatch`）。
#[test]
fn 关系回读条数三臂各成立() {
    let base = concat!(
        "# 01 · 核心（1 元素 / 2 关系）\n",
        "[element.\"A\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[[relation]]\n",
        "from = \"A\"\n",
        "to = \"B\"\n",
        "\n",
        "[[relation]]\n",
        "from = \"A\"\n",
        "to = \"C\"\n",
    );
    let before = model_of(base).relations.len();
    assert_eq!(before, 2);

    let updated =
        apply_relation_upsert(base, "A", "B", Some(Some("改")), None, None).expect("更新应成功");
    assert_eq!(
        model_of(&updated).relations.len(),
        before,
        "既有 ⇒ 条数不变（更新而非追加副本）"
    );

    let appended = apply_relation_upsert(base, "B", "C", None, None, None).expect("追加应成功");
    assert_eq!(
        model_of(&appended).relations.len(),
        before + 1,
        "新增 ⇒ 条数 +1"
    );

    let deleted = apply_relation_delete(base, "A", "C").expect("删除应成功");
    assert_eq!(
        model_of(&deleted).relations.len(),
        before - 1,
        "删除 ⇒ 条数 −1"
    );
}

/// 异常（回读面逐字段比对）：磁盘 `types` 与请求不等 ⇒ `ReadBackMismatch`，事实段并列
/// 两侧清单（零静默通过）；顺序不同也算不等（比对不做归一），同值才通过。
#[test]
fn 关系回读types不等即mismatch() {
    let source = concat!(
        "[element.\"A\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[[relation]]\n",
        "from = \"A\"\n",
        "to = \"B\"\n",
        "types = [\"TypeA\", \"TypeB\"]\n",
    );
    let model = model_of(source);

    let reordered = vec!["TypeB".to_owned(), "TypeA".to_owned()];
    let failure = super::verify_relation_upsert(&model, "A", "B", None, None, Some(&reordered))
        .expect_err("顺序不同即不等（回读零归一）");
    assert_eq!(failure.kind, EditErrorKind::ReadBackMismatch);
    assert!(
        failure.facts.contains("关系的 types"),
        "事实段点名字段：{}",
        failure.facts
    );
    assert!(
        failure.facts.contains("[\"TypeA\", \"TypeB\"]")
            && failure.facts.contains("[\"TypeB\", \"TypeA\"]"),
        "事实段并列实际与目标两张清单：{}",
        failure.facts
    );

    let same = vec!["TypeA".to_owned(), "TypeB".to_owned()];
    super::verify_relation_upsert(&model, "A", "B", None, None, Some(&same)).expect("同值即通过");

    let without = model_of(&source.replacen("types = [\"TypeA\", \"TypeB\"]\n", "", 1));
    let failure = super::verify_relation_upsert(&without, "A", "B", None, None, Some(&same))
        .expect_err("磁盘空而请求非空同样是不等");
    assert_eq!(failure.kind, EditErrorKind::ReadBackMismatch);
    assert!(
        failure.facts.contains("[]"),
        "实际侧清单为空数组：{}",
        failure.facts
    );
}

// ---------------------------------------------------------------------------
// `plan_element_upsert`
// ---------------------------------------------------------------------------

/// 正向：两文件模型（目标元素在 `02-auth.toml`）⇒ 定位该文件、待落盘全文含新字段、
/// 调用前后盘面字节全等（`plan_*` 零写盘）。
#[test]
fn 定位目标文件并零写盘() {
    let temp = TempDir::new("plan-locate");
    temp.write_model("01-core.toml", "[element.\"App\"]\nkind = \"package\"\n");
    let auth_path = temp.write_model(
        "02-auth.toml",
        "[element.\"App.Auth\"]\nkind = \"composite\"\n",
    );
    let before = temp.snapshot();

    let plan =
        plan_element_upsert(temp.root(), &summary_spec("App.Auth", "认证域")).expect("定位应成功");
    assert_eq!(
        plan.write.as_ref().expect("写回").file,
        auth_path,
        "定位到声明所在文件的绝对路径"
    );
    assert!(
        plan.write
            .as_ref()
            .expect("写回")
            .content
            .contains("summary = \"认证域\""),
        "待落盘全文含新摘要：\n{}",
        plan.write.as_ref().expect("写回").content
    );
    assert!(
        plan.write
            .as_ref()
            .expect("写回")
            .hash
            .starts_with("sha256:"),
        "hash 形态：{}",
        plan.write.as_ref().expect("写回").hash
    );
    assert_eq!(temp.snapshot(), before, "plan 零写盘");
}

/// 正向（组合：plan → apply → drift::file_hash_of / file_hash）：写后哈希可作下一次
/// `expect`。
#[test]
fn 写后哈希可作下一次expect() {
    let temp = TempDir::new("hash-chain");
    temp.write_model("01-core.toml", "[element.\"App\"]\nkind = \"package\"\n");
    let plan = plan_element_upsert(temp.root(), &summary_spec("App", "摘要")).expect("计划应成功");
    assert_eq!(
        plan.write.as_ref().expect("写回").hash,
        file_hash_of(
            &plan.write.as_ref().expect("写回").file,
            &plan.write.as_ref().expect("写回").content
        ),
        "hash 为写后内容哈希"
    );

    fs::write(
        &plan.write.as_ref().expect("写回").file,
        &plan.write.as_ref().expect("写回").content,
    )
    .expect("模拟壳层落盘");
    assert_eq!(
        plan.write.as_ref().expect("写回").hash,
        file_hash(&plan.write.as_ref().expect("写回").file),
        "落盘后 file_hash 逐字相等"
    );

    let next = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App".to_owned(),
            summary: Some(Some("摘要2".to_owned())),
            expect: Some(plan.write.as_ref().expect("写回").hash.clone()),
            ..Default::default()
        },
    )
    .expect("写后哈希作 expect 应 Ok");
    assert!(next
        .write
        .as_ref()
        .expect("写回")
        .content
        .contains("summary = \"摘要2\""));
}

/// 异常（矩阵：4 形态）：`expect` 乐观锁四形态逐条成立。
#[test]
fn expect四形态逐条成立() {
    let temp = TempDir::new("plan-expect");
    let path = temp.write_model("01-core.toml", "[element.\"App\"]\nkind = \"package\"\n");
    let current = file_hash(&path);

    plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App".to_owned(),
            summary: Some(Some("摘要".to_owned())),
            expect: Some(current),
            ..Default::default()
        },
    )
    .expect("当前值匹配应 Ok");

    let failure = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App".to_owned(),
            summary: Some(Some("摘要".to_owned())),
            expect: Some("sha256:错值".to_owned()),
            ..Default::default()
        },
    )
    .expect_err("错值应 Err");
    assert_eq!(failure.kind, EditErrorKind::ExpectMismatch);
    assert!(
        failure.facts.contains("期望 sha256:错值")
            && failure.facts.contains("实际 sha256:")
            && failure.facts.contains("重读后再试"),
        "facts 含期望与实际：{}",
        failure.facts
    );

    let failure = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App.New".to_owned(),
            kind: Some(ElementKind::Module),

            expect: Some("sha256:任意".to_owned()),
            ..Default::default()
        },
    )
    .expect_err("文件缺席 + expect 应 Err");
    assert_eq!(failure.kind, EditErrorKind::ExpectMismatch);
    assert!(
        failure.facts.contains("不存在") && failure.facts.contains("期望 sha256:任意"),
        "facts 点名文件缺席：{}",
        failure.facts
    );

    let plan = plan_element_upsert(temp.root(), &summary_spec("App", "摘要"))
        .expect("None 不校验且照常产出");
    assert!(plan
        .write
        .as_ref()
        .expect("写回")
        .content
        .contains("summary = \"摘要\""));
}

/// 异常（矩阵：2 形态）：新建与在案的判据次序固定。
#[test]
fn 新建与在案的判据次序固定() {
    let temp = TempDir::new("plan-order");
    temp.write_model("01-core.toml", "[element.\"App\"]\nkind = \"package\"\n");

    let failure = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App.New".to_owned(),

            ..Default::default()
        },
    )
    .expect_err("缺 kind 应早于落点判据");
    assert_eq!(
        failure.kind,
        EditErrorKind::ElementKindMissing,
        "判据句为新建缺 kind：{}",
        failure.message()
    );

    let failure = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App".to_owned(),
            kind: Some(ElementKind::Package),

            ..Default::default()
        },
    )
    .expect_err("在案应早于落点判据");
    assert_eq!(failure.kind, EditErrorKind::ElementAlreadyExists);
}

/// 异常：目标文件读不出（目录形态占位）⇒ `SourceReadFailed`，facts 为
/// `{path}（{error}）` 语序落位形态。
#[test]
fn 源读取失败点名路径() {
    let temp = TempDir::new("plan-read-fail");
    let dir = archi_models_dir(temp.root());
    fs::create_dir_all(dir.join("App.toml")).expect("建同名目录（读不出的目标文件）");

    let failure = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App".to_owned(),
            kind: Some(ElementKind::Package),

            ..Default::default()
        },
    )
    .expect_err("读源失败应 Err");
    assert_eq!(failure.kind, EditErrorKind::SourceReadFailed);
    assert!(
        failure.facts.contains("App.toml"),
        "facts 点名路径：{}",
        failure.facts
    );
    assert!(
        failure.facts.contains("（") && failure.facts.ends_with('）'),
        "语序落位 `{{path}}（{{error}}）`：{}",
        failure.facts
    );
}

/// 异常（矩阵：3 形态）：两入口共用同一判据措辞（`kind` 与 facts 同源）。
#[test]
fn 两入口共用同一判据措辞() {
    let temp = TempDir::new("plan-same-wording");
    temp.write_model("01-core.toml", CORE_SOURCE);

    let invalid_fqn = ElementSpec {
        fqn: "App Bad".to_owned(),
        kind: Some(ElementKind::Module),
        ..Default::default()
    };
    let from_plan = plan_element_upsert(temp.root(), &invalid_fqn).expect_err("plan 应拒");
    let from_apply = apply_element_spec(CORE_SOURCE, &invalid_fqn).expect_err("apply 应拒");
    assert_eq!(
        verdict(&from_plan),
        verdict(&from_apply),
        "FQN 形态一份措辞"
    );

    let missing_kind = ElementSpec {
        fqn: "App.Missing".to_owned(),
        ..Default::default()
    };
    let from_plan = plan_element_upsert(temp.root(), &missing_kind).expect_err("plan 应拒");
    let from_apply = apply_element_spec(CORE_SOURCE, &missing_kind).expect_err("apply 应拒");
    assert_eq!(
        verdict(&from_plan),
        verdict(&from_apply),
        "缺 kind 一份措辞"
    );

    let declared = ElementSpec {
        fqn: "App.Auth".to_owned(),
        kind: Some(ElementKind::Composite),
        ..Default::default()
    };
    let from_plan = plan_element_upsert(temp.root(), &declared).expect_err("plan 应拒");
    let from_apply = apply_element_spec(CORE_SOURCE, &declared).expect_err("apply 应拒");
    assert_eq!(from_plan.kind, from_apply.kind, "在案判据同一变体");
    assert!(
        from_plan.facts.contains("已声明于") && from_plan.facts.contains("省去 kind"),
        "plan 额外带声明文件事实：{}",
        from_plan.facts
    );
    assert!(
        from_apply.facts.contains("省去 kind"),
        "两入口同一出路措辞：{}",
        from_apply.facts
    );
}

// ---------------------------------------------------------------------------
// `plan_element_delete`
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// `plan_relation_upsert` / `plan_relation_delete`
// ---------------------------------------------------------------------------

/// 正向：跨文件模型新增关系 ⇒ 落点 = `from` 元素声明文件，落盘后该关系的 `file` 命中它。
#[test]
fn 新关系落from元素所在文件() {
    let temp = TempDir::new("plan-relation-target");
    let core = temp.write_element("App", "[element.\"App\"]\nkind = \"package\"\n");
    let auth = temp.write_element("App.Auth", "[element.\"App.Auth\"]\nkind = \"composite\"\n");
    let core_before = fs::read(&core).expect("读 core");

    let plan = plan_relation_upsert(
        temp.root(),
        "App.Auth",
        "App",
        Some(Some("入口")),
        None,
        None,
        None,
    )
    .expect("新增关系应 Ok");
    assert_eq!(
        plan.write.as_ref().expect("写回").file,
        auth,
        "落点 = from 元素声明文件"
    );
    fs::write(
        &plan.write.as_ref().expect("写回").file,
        &plan.write.as_ref().expect("写回").content,
    )
    .expect("模拟壳层落盘");

    let outcome = parse::parse_dir(temp.root());
    assert!(
        outcome.diagnostics.is_empty(),
        "落盘后零诊断：{:?}",
        outcome.diagnostics
    );
    let relation = outcome
        .model
        .relations
        .iter()
        .find(|relation| relation.from == "App.Auth" && relation.to == "App")
        .expect("关系在案");
    assert_eq!(
        relation.file, ".dev-team/architecture/models/App/Auth.toml",
        "modelFile 命中 from 所在文件"
    );
    assert_eq!(
        fs::read(&core).expect("读 core"),
        core_before,
        "非落点文件零变化"
    );
}

/// 正向：既有 `(from, to)` 改 `desc` ⇒ `Ok`、条数不变、`description` 为新值。
#[test]
fn 既有关系对走更新() {
    let temp = TempDir::new("plan-relation-update");
    temp.write_element("A", RELATION_PLAN_SOURCE);
    temp.write_element("B", "[element.\"B\"]\nkind = \"module\"\n");
    temp.write_element("C", "[element.\"C\"]\nkind = \"module\"\n");
    let plan = plan_relation_upsert(temp.root(), "A", "B", Some(Some("新")), None, None, None)
        .expect("更新应 Ok");
    let model = model_of(&plan.write.as_ref().expect("写回").content);
    assert_eq!(model.relations.len(), 2, "条数不变");
    assert_eq!(
        relation_of(&model, "A", "B").description.as_deref(),
        Some("新")
    );
}

/// 异常（矩阵：3 形态）：端点缺席点名缺失端。
#[test]
fn 端点缺席点名缺失端() {
    let temp = TempDir::new("plan-relation-endpoints");
    temp.write_element("A", "[element.\"A\"]\nkind = \"module\"\n");
    temp.write_element("B", "[element.\"B\"]\nkind = \"module\"\n");

    for (from, to) in [("A", "Missing"), ("Missing", "B")] {
        let failure = plan_relation_upsert(temp.root(), from, to, None, None, None, None)
            .expect_err("端点缺席应拒");
        assert_eq!(failure.kind, EditErrorKind::RelationEndpointMissing);
        assert!(
            failure.facts.contains(&format!("{from} → {to}")) && failure.facts.contains("未声明"),
            "facts 点名目标对与缺失端：{}",
            failure.facts
        );
        assert!(
            failure.facts.contains("Missing"),
            "facts 点名缺失端 FQN：{}",
            failure.facts
        );
    }

    let failure = plan_relation_upsert(temp.root(), "Missing", "Also", None, None, None, None)
        .expect_err("双端点缺席应拒");
    assert!(
        failure.facts.contains("Missing") && failure.facts.contains("Also"),
        "facts 点名两端：{}",
        failure.facts
    );
}

/// 异常（矩阵：2 臂）：关系 upsert 的两道前置（`expect` / 结构诊断）均 `Err`。
#[test]
fn 关系upsert两前置均err() {
    let temp = TempDir::new("plan-relation-expect");
    temp.write_element("A", "[element.\"A\"]\nkind = \"module\"\n");
    temp.write_element("B", "[element.\"B\"]\nkind = \"module\"\n");
    let failure =
        plan_relation_upsert(temp.root(), "A", "B", None, None, None, Some("sha256:错值"))
            .expect_err("expect 不匹配应拒");
    assert_eq!(failure.kind, EditErrorKind::ExpectMismatch);

    let diagnostic = TempDir::new("plan-relation-diagnostic");
    diagnostic.write_model("01-bad.toml", DIAGNOSTIC_SOURCE);
    let failure = plan_relation_upsert(diagnostic.root(), "A", "B", None, None, None, None)
        .expect_err("结构诊断应拒");
    assert_eq!(failure.kind, EditErrorKind::ModelHasDiagnostics);
}

/// 边界（矩阵：2 臂）：零关系文件新建条目数组；`apis = Some(&[])` ⇒ 落盘文本零该键。
#[test]
fn 零关系文件新建数组与apis清空() {
    let temp = TempDir::new("plan-relation-zero");
    temp.write_element("A", "[element.\"A\"]\nkind = \"module\"\n");
    temp.write_element("B", "[element.\"B\"]\nkind = \"module\"\n");

    let plan = plan_relation_upsert(temp.root(), "B", "A", None, None, None, None)
        .expect("零关系文件新建数组应 Ok");
    assert!(
        plan.write
            .as_ref()
            .expect("写回")
            .content
            .contains("[[relation]]"),
        "新建条目数组：\n{}",
        plan.write.as_ref().expect("写回").content
    );

    let empty: Vec<String> = Vec::new();
    let plan = plan_relation_upsert(
        temp.root(),
        "B",
        "A",
        None,
        Some(empty.as_slice()),
        None,
        None,
    )
    .expect("apis 清空臂应 Ok");
    assert!(
        !plan.write.as_ref().expect("写回").content.contains("apis"),
        "apis 键不落盘（零空数组）：\n{}",
        plan.write.as_ref().expect("写回").content
    );
}

/// 正向：在场关系删除 ⇒ 回读关系数 −1、表头计数随动、其余条目逐字。
#[test]
fn 关系删除成功计数随动() {
    let temp = TempDir::new("plan-relation-delete");
    temp.write_element("A", RELATION_PLAN_SOURCE);
    temp.write_element("B", "[element.\"B\"]\nkind = \"module\"\n");
    temp.write_element("C", "[element.\"C\"]\nkind = \"module\"\n");
    let plan = plan_relation_delete(temp.root(), "A", "B", None).expect("删除应 Ok");
    let model = model_of(&plan.write.as_ref().expect("写回").content);
    assert_eq!(model.relations.len(), 1, "关系数 −1");
    assert!(
        model
            .relations
            .iter()
            .any(|relation| relation.from == "A" && relation.to == "C"),
        "其余条目逐字保留"
    );
    assert_eq!(
        plan.counts,
        WriteCounts {
            elements: 1,
            relations: 1,
        },
        "本文件写后计数随动"
    );
}

/// 异常（矩阵：2 形态）：关系缺席 ⇒ `RelationNotFound`；端点缺席先于关系缺席。
#[test]
fn 关系删除的双前置() {
    let temp = TempDir::new("plan-relation-delete-pre");
    temp.write_element(
        "A",
        concat!(
            "[element.\"A\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"A\"\n",
            "to = \"B\"\n",
        ),
    );
    temp.write_element("B", "[element.\"B\"]\nkind = \"module\"\n");

    let failure = plan_relation_delete(temp.root(), "A", "A", None).expect_err("关系缺席应拒");
    assert_eq!(failure.kind, EditErrorKind::RelationNotFound);
    assert!(
        failure.facts.contains("A → A") && failure.facts.contains("现有关系：A → B"),
        "模型面 facts 列该 from 元素的出边对（不读 from 文件后由 apply 报「该文件没有关系」）：{}",
        failure.facts
    );

    let failure =
        plan_relation_delete(temp.root(), "A", "Missing", None).expect_err("端点缺席应拒");
    assert_eq!(
        failure.kind,
        EditErrorKind::RelationEndpointMissing,
        "端点判据先于关系判据：{}",
        failure.message()
    );
}

/// 异常（矩阵：2 入口 + 1 对照）：同一 `(from, to)` 在 `01-app.toml` / `06-frontend.toml`
/// 各声明一次 ⇒ 两函数均 `RelationDuplicated`（模型面 facts 点名两文件与处数）、零文本
/// 产出；单处声明不报该错（走各自落点规则）。
#[test]
fn 模型面重复声明fail_closed() {
    let temp = TempDir::new("plan-relation-duplicated");
    temp.write_element("A", DUPLICATED_APP_SOURCE);
    // 第二处声明落在 `B` 的元素文件里（端点 B 须在案）
    temp.write_element(
        "B",
        concat!(
            "[element.\"B\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"A\"\n",
            "to = \"B\"\n",
        ),
    );
    let before = temp.snapshot();

    let upsert_failure =
        plan_relation_upsert(temp.root(), "A", "B", Some(Some("改")), None, None, None)
            .expect_err("模型面两处 upsert 应拒");
    let delete_failure =
        plan_relation_delete(temp.root(), "A", "B", None).expect_err("模型面两处 delete 应拒");

    for failure in [&upsert_failure, &delete_failure] {
        assert_eq!(failure.kind, EditErrorKind::RelationDuplicated);
        assert!(
            failure.facts.contains("A → B 在 "),
            "facts 点名目标对：{}",
            failure.facts
        );
        for file in ["models/A.toml", "models/B.toml"] {
            assert!(
                failure.facts.contains(file),
                "facts 点名声明文件 {file}：{}",
                failure.facts
            );
        }
        assert!(
            failure.facts.contains("多处声明（2 处）"),
            "facts 点名处数：{}",
            failure.facts
        );
        assert!(
            failure.facts.contains("先删除重复条目"),
            "facts 给出下一步：{}",
            failure.facts
        );
    }
    assert_eq!(temp.snapshot(), before, "两臂均零写盘（零文本产出）");

    let single = TempDir::new("plan-relation-single");
    single.write_element("B", "[element.\"B\"]\nkind = \"module\"\n");
    let app = single.write_element("A", DUPLICATED_APP_SOURCE);
    let plan = plan_relation_upsert(
        single.root(),
        "A",
        "B",
        Some(Some("唯一")),
        None,
        None,
        None,
    )
    .expect("单处声明应 Ok");
    assert_eq!(
        plan.write.as_ref().expect("写回").file,
        app,
        "走落点规则（= 关系声明文件）"
    );
    assert_eq!(
        relation_of(
            &model_of(&plan.write.as_ref().expect("写回").content),
            "A",
            "B"
        )
        .description
        .as_deref(),
        Some("唯一")
    );
}

/// 边界（矩阵：4 形态）：关系身份键 = `from` / `to` **双等**（与 `diff::model_diff` /
/// `edge_facts` 同口径），各命中条目携带其声明文件。
#[test]
fn 关系身份键双等且带落点() {
    let temp = TempDir::new("relation-hits");
    temp.write_model("01-app.toml", IDENTITY_APP_SOURCE);
    temp.write_model("06-frontend.toml", IDENTITY_FRONTEND_SOURCE);
    let model = parse::parse_dir(temp.root()).model;

    let pair = relation_hits(&model, "A", "B");
    assert_eq!(pair.len(), 2, "同一对跨两文件各成一命");
    let mut files: Vec<&str> = pair.iter().map(|relation| relation.file.as_str()).collect();
    files.sort_unstable();
    assert!(
        files[0].ends_with("01-app.toml"),
        "命中条目带各自声明文件：{files:?}"
    );
    assert!(
        files[1].ends_with("06-frontend.toml"),
        "命中条目带各自声明文件：{files:?}"
    );

    let same_from = relation_hits(&model, "A", "C");
    assert_eq!(same_from.len(), 1, "同 from 不同 to 只命中目标对");
    assert!(same_from[0].file.ends_with("06-frontend.toml"));

    let same_to = relation_hits(&model, "C", "B");
    assert_eq!(same_to.len(), 1, "同 to 不同 from 只命中目标对");

    assert!(relation_hits(&model, "B", "C").is_empty(), "零命中");
}

/// 异常（矩阵：2 / 1 / 0 三形态）：模型面唯一性判据与 `apply_*` 的文件面判据同一
/// `EditErrorKind`（不引第三处）。
#[test]
fn 模型面唯一性两臂() {
    let temp = TempDir::new("check-relation-unique");
    temp.write_model("01-app.toml", IDENTITY_APP_SOURCE);
    temp.write_model("06-frontend.toml", IDENTITY_FRONTEND_SOURCE);
    let model = parse::parse_dir(temp.root()).model;

    let duplicated =
        check_relation_unique(&relation_hits(&model, "A", "B")).expect_err("跨两文件两处应拒");
    assert_eq!(duplicated.kind, EditErrorKind::RelationDuplicated);
    assert!(
        duplicated.facts.contains("多处声明（2 处）"),
        "facts 点名处数：{}",
        duplicated.facts
    );

    let file_face = apply_relation_upsert(DUPLICATED_IN_SOURCE, "A", "B", None, None, None)
        .expect_err("同源两处");
    assert_eq!(
        file_face.kind, duplicated.kind,
        "模型面与文件面同一判据（不引第三处）"
    );

    assert!(
        check_relation_unique(&relation_hits(&model, "A", "C")).is_ok(),
        "唯一命中不报"
    );
    assert!(
        check_relation_unique(&relation_hits(&model, "C", "B")).is_ok(),
        "唯一命中不报"
    );
    assert!(
        check_relation_unique(&relation_hits(&model, "B", "C")).is_ok(),
        "零命中不报"
    );
}

// ---------------------------------------------------------------------------
// 类型面
// ---------------------------------------------------------------------------

/// 正向：`ModelWrite` 三元组逐字段可读，`PartialEq` / `Eq` 按三字段成立。
#[test]
#[allow(non_snake_case)]
fn ModelWrite三元组可比() {
    let base = ModelWrite {
        file: PathBuf::from("/root/01-core.toml"),
        content: "a = 1\n".to_owned(),
        hash: "sha256:aa".to_owned(),
    };
    assert_eq!(base, base.clone(), "同三元组相等");
    assert!(!format!("{base:?}").is_empty(), "Debug 可用");

    let other_content = ModelWrite {
        content: "a = 2\n".to_owned(),
        ..base.clone()
    };
    assert_ne!(base, other_content, "content 差一字节即不等");
    let other_hash = ModelWrite {
        hash: "sha256:bb".to_owned(),
        ..base.clone()
    };
    assert_ne!(base, other_hash, "hash 差一即不等");
    let other_file = ModelWrite {
        file: PathBuf::from("/root/02-core.toml"),
        ..base.clone()
    };
    assert_ne!(base, other_file, "file 差一即不等");
}

/// 边界：`ElementSpec::default()` 全字段缺省且不 panic；`..Default::default()` 简写可
/// 构造壳层同形 spec。
#[test]
#[allow(non_snake_case)]
fn ElementSpec缺省可构造且不panic() {
    let spec = ElementSpec::default();
    assert!(spec.fqn.is_empty(), "fqn 缺省空串");
    assert!(spec.kind.is_none());
    assert!(spec.api.is_none());
    assert!(spec.entry.is_none());
    assert!(spec.path.is_none());
    assert!(spec.doc.is_none());
    assert!(spec.summary.is_none());
    assert!(spec.metadata.is_none());
    assert!(spec.expect.is_none());

    let failure = apply_element_spec(CORE_SOURCE, &spec).expect_err("缺省 spec 应 Err");
    assert_eq!(
        failure.kind,
        EditErrorKind::FqnInvalid,
        "按判据次序先判 FQN 形态：{}",
        failure.message()
    );

    let shell_shaped = ElementSpec {
        fqn: "App.Auth".to_owned(),
        summary: Some(Some("摘要".to_owned())),
        ..Default::default()
    };
    assert_eq!(shell_shaped.summary, Some(Some("摘要".to_owned())));
    assert!(shell_shaped.entry.is_none(), "其余位沿用缺省");
}

// ---------------------------------------------------------------------------
// 表头回填（私有 helper）
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// 自证链（私有 helper）
// ---------------------------------------------------------------------------

/// 异常（矩阵：2 臂）：自证失败与回读失败均零文本产出。
#[test]
fn 自证与回读失败均零文本() {
    let failure = apply_element_spec(
        "[element.\"App\"]\nkind = \"package\"\n",
        &ElementSpec {
            fqn: "App".to_owned(),
            path: Some(vec!["a".to_owned(), "b".to_owned()]),
            ..Default::default()
        },
    )
    .expect_err("越界值应自证失败");
    assert_eq!(failure.kind, EditErrorKind::RenderSelfCheck);
    assert!(
        failure.facts.contains("未产出文本"),
        "facts 明写零文本：{}",
        failure.facts
    );

    let document = "[element.\"App\"]\nkind = \"package\"\n"
        .parse::<DocumentMut>()
        .expect("fixture 应可解析");
    let failure = finish(document, |_| {
        Err(messages::error(
            EditErrorKind::ReadBackMismatch,
            "注入回读不一致",
        ))
    })
    .expect_err("回读失败应原样传出");
    assert_eq!(failure.kind, EditErrorKind::ReadBackMismatch);
    assert_eq!(failure.facts, "注入回读不一致", "无降级路径");
}

// ---------------------------------------------------------------------------
// 私有判据 helper
// ---------------------------------------------------------------------------

/// 异常（矩阵：7 拒 + 缺 kind + 合法臂）：新建判据的形态七拒与 `kind` 必填。
#[test]
fn 新建判据七拒与缺kind() {
    let rejects = [
        "",
        "App Auth",
        "App\"Auth",
        "App[",
        "App]",
        "App#x",
        "App\n.Auth",
    ];
    for fqn in rejects {
        let Err(failure) = check_create(fqn, Some(ElementKind::Module)) else {
            panic!("{fqn:?} 应被拒（写面要把它渲染成键）")
        };
        assert_eq!(failure.kind, EditErrorKind::FqnInvalid, "{fqn:?}");
        assert!(
            failure.facts.contains(&format!("{fqn:?}")),
            "facts 含形态：{}",
            failure.facts
        );
        assert!(
            failure.facts.contains("空白 / 引号 / 方括号 / # / 换行"),
            "facts 含字符清单：{}",
            failure.facts
        );
    }

    let failure = check_create("App.New", None).expect_err("缺 kind 应拒");
    assert_eq!(failure.kind, EditErrorKind::ElementKindMissing);
    assert!(
        failure.facts.contains("App.New") && failure.facts.contains("新建必须给出 kind"),
        "facts 点名 FQN 与缺 kind：{}",
        failure.facts
    );
    assert!(
        check_create("App.New", Some(ElementKind::Package)).is_ok(),
        "合法形态 + kind ⇒ Ok"
    );
}

/// 边界（矩阵：3 形态）：读源单点两态——允许缺席 ⇒ 空源；其余读失败 ⇒ `SourceReadFailed`。
#[test]
fn 读源单点两态() {
    let temp = TempDir::new("read-source");
    let missing = temp.root().join("no-such.toml");
    assert_eq!(
        read_source(&missing, true).expect("允许缺席 ⇒ 空源"),
        String::new()
    );

    let failure = read_source(&missing, false).expect_err("不允许缺席 ⇒ Err");
    assert_eq!(failure.kind, EditErrorKind::SourceReadFailed);
    assert!(
        failure.facts.contains("no-such.toml"),
        "facts 点名路径：{}",
        failure.facts
    );

    let bad = temp.root().join("bad.toml");
    fs::write(&bad, [0xff_u8, 0xfe, 0x80]).expect("写非 UTF-8 文件");
    let failure = read_source(&bad, true).expect_err("非 UTF-8 ⇒ Err");
    assert_eq!(failure.kind, EditErrorKind::SourceReadFailed);
    assert!(
        failure.facts.contains("bad.toml"),
        "facts 点名路径：{}",
        failure.facts
    );
}

/// 边界（矩阵：4 形态）：`expect` 校验四形态。
#[test]
fn expect校验四形态() {
    let temp = TempDir::new("check-expect");
    let path = temp.root().join("01-core.toml");
    fs::write(&path, CORE_SOURCE).expect("落源");
    let current = file_hash(&path);

    assert!(
        check_expect(&path, CORE_SOURCE, None).is_ok(),
        "None 不校验"
    );
    assert!(
        check_expect(&path, CORE_SOURCE, Some(&current)).is_ok(),
        "当前值匹配"
    );

    let failure = check_expect(&path, CORE_SOURCE, Some("sha256:错值")).expect_err("错值应 Err");
    assert_eq!(failure.kind, EditErrorKind::ExpectMismatch);
    assert!(
        failure.facts.contains("期望 sha256:错值")
            && failure.facts.contains("实际 sha256:")
            && failure.facts.contains("重读后再试"),
        "facts 含期望 / 实际 / 出路：{}",
        failure.facts
    );

    let absent = temp.root().join("no-such.toml");
    let failure = check_expect(&absent, "", Some("sha256:任意")).expect_err("文件缺席应 Err");
    assert_eq!(failure.kind, EditErrorKind::ExpectMismatch);
    assert!(
        failure.facts.contains("不存在") && failure.facts.contains("sha256:任意"),
        "facts 点名文件缺席：{}",
        failure.facts
    );
}

// ---------------------------------------------------------------------------
// 公开面 / 出口面 / 纪律锚
// ---------------------------------------------------------------------------

/// 异常（源码锚）：`edit/` 零写盘、零子进程、零哈希拼装（写盘单点在壳层，哈希口径在
/// `drift`）。
#[test]
fn edit零写盘零哈希拼装() {
    for source in [include_str!("mod.rs"), include_str!("messages.rs")] {
        for forbidden in ["fs::write", "write_atomic", "spawn", "Sha256", "sha2"] {
            assert!(!source.contains(forbidden), "edit/ 内零 {forbidden}");
        }
    }
}

/// 异常（源码锚）：`TargetPlan` 形状零变化（恰 `file` / `fresh` 两字段，零 `make_dir`），
/// 写面路径零建目录调用（`create_dir_all` 在 `edit/mod.rs` 零命中）。
#[test]
fn TargetPlan形状零变化且写面零建目录() {
    let source = include_str!("mod.rs");
    let start = source
        .find("struct TargetPlan {")
        .expect("TargetPlan 声明在案");
    let block = &source[start..];
    let body = &block[..block.find("\n}").expect("TargetPlan 结构体闭合")];
    let fields: Vec<&str> = body
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    assert_eq!(fields.len(), 2, "`TargetPlan` 恰两字段：{fields:?}");
    assert!(
        fields[0].starts_with("file:") && fields[1].starts_with("fresh:"),
        "字段面仍是 `file` / `fresh`：{fields:?}"
    );
    assert!(
        !body.contains("make_dir"),
        "无 `make_dir` 字段（目录建出归写盘消费面）"
    );
    assert!(
        !source.contains("create_dir_all("),
        "`edit/mod.rs` 零 `create_dir_all` 调用（`archi` crate 零写盘）"
    );
}

/// 正向（源码锚 + 编译期守卫）：crate 根 `edit` 出口含写回原语族全部名字（退役名
/// `apply_element_delete` / `DeleteSet` / `Reorder` 零命中）；本文件的 `use` 面经
/// crate 根导入，任一名字离场即编译失败。
#[test]
fn crate根出口含edit原语族() {
    let source = include_str!("../lib.rs");
    assert!(source.contains("pub use edit::{"), "edit 出口分组块在案");
    for name in [
        "apply_element_spec",
        "apply_relation_upsert",
        "apply_relation_delete",
        "plan_element_upsert",
        "plan_element_delete",
        "plan_relation_upsert",
        "plan_relation_delete",
        "upsert_warnings",
        "delete_warnings",
        "EditError",
        "EditErrorKind",
        "EditWarning",
        "ElementSpec",
        "ModelWrite",
        "RelationSpec",
        "RelationTally",
        "WriteAction",
        "WriteCounts",
        "WriteOutcome",
    ] {
        assert!(source.contains(name), "crate 根出口含 {name}");
    }
    for retired in [
        "apply_element_delete",
        "DeleteSet",
        "Reorder",
        "REORDER_BLOCKS_CAP",
    ] {
        assert!(!source.contains(retired), "crate 根出口零退役名 {retired}");
    }
    assert_eq!(
        EditErrorKind::ALL.len(),
        20,
        "经 crate 根可达的判据族完整（20 值）"
    );
}

/// 正向（源码锚）：crate 根 `drift` 出口三个既有名未丢 + 两个新名在场。
#[test]
fn crate根出口drift五名齐() {
    let source = include_str!("../lib.rs");
    assert!(source.contains("pub use drift::{"), "drift 出口分组块在案");
    for name in [
        "check",
        "CheckError",
        "CheckInput",
        "file_hash",
        "file_hash_of",
    ] {
        assert!(source.contains(name), "crate 根出口含 {name}");
    }
}

/// 异常（源码锚）：退役测试声明已离场，`edit` 模块登记仍在。
#[test]
fn edit_test声明已离场() {
    let source = include_str!("../lib.rs");
    assert!(!source.contains("mod edit_test"), "退役测试声明零命中");
    assert!(
        source.lines().any(|line| line == "pub mod edit;"),
        "edit 模块仍登记"
    );
}

/// 边界（源码锚）：crate 头注释改「写回原语族」，旧「`gate` 写回纯函数」表述零命中。
#[test]
fn crate头注释改原语族() {
    let source = include_str!("../lib.rs");
    assert!(
        source.contains("写回原语族（元素与关系的 upsert / delete）"),
        "头注释指向原语族"
    );
    assert!(!source.contains("`gate` 写回纯函数"), "旧表述零命中");
}

// ===========================================================================
// 本变更：内联出边（`ElementSpec::relations`）
// ===========================================================================

use crate::{upsert_warnings, RelationSpec, RelationTally, WriteAction, WriteCounts};

/// 内联出边的唯一构造形态（缺省动作 = upsert、三态字段不动）。
fn edge(to: &str) -> RelationSpec {
    RelationSpec {
        to: to.to_owned(),
        desc: None,
        apis: None,
        types: None,
        action: WriteAction::Upsert,
    }
}

/// 带动作的内联边。
fn edge_with(to: &str, action: WriteAction) -> RelationSpec {
    RelationSpec { action, ..edge(to) }
}

/// 正向：元素既有 + 该对已在同文件 ⇒ 更新 `desc`，关系条数不变、其余条目逐字保留。
#[test]
fn 内联边命中走更新() {
    let spec = ElementSpec {
        fqn: "A".to_owned(),
        relations: vec![RelationSpec {
            to: "B".to_owned(),
            desc: Some(Some("新说明".to_owned())),
            apis: None,
            types: None,
            action: WriteAction::Upsert,
        }],
        ..Default::default()
    };
    let written = apply_element_spec(RELATIONS_SOURCE, &spec).expect("内联更新应成功");
    let model = model_of(&written);
    assert_eq!(model.relations.len(), 2, "关系条数不变");
    assert_eq!(
        relation_of(&model, "A", "B").description.as_deref(),
        Some("新说明"),
        "命中条走更新"
    );
    assert_eq!(
        relation_of(&model, "A", "C").description,
        None,
        "其余条目逐字保留"
    );
    assert!(
        written.contains("desc = \"新说明\""),
        "文本内该条已改：\n{written}"
    );
}

/// 正向：该对缺席 ⇒ 追加一条 `[[relation]]`（键序 `from` / `to` / `desc`）、条数 +1、
/// 回读该对存在。
#[test]
fn 内联边缺席即建() {
    let source = concat!("[element.\"A\"]\n", "kind = \"module\"\n");
    let spec = ElementSpec {
        fqn: "A".to_owned(),
        relations: vec![RelationSpec {
            desc: Some(Some("新边".to_owned())),
            ..edge("B")
        }],
        ..Default::default()
    };
    let written = apply_element_spec(source, &spec).expect("内联新建应成功");
    let model = model_of(&written);
    assert_eq!(model.relations.len(), 1, "缺席即建一条");
    assert_eq!(
        relation_of(&model, "A", "B").description.as_deref(),
        Some("新边")
    );
    let block = written.split("[[relation]]").nth(1).expect("关系块在场");
    let from_at = block.find("from = \"A\"").expect("from 键");
    let to_at = block.find("to = \"B\"").expect("to 键");
    let desc_at = block.find("desc = \"新边\"").expect("desc 键");
    assert!(
        from_at < to_at && to_at < desc_at,
        "键序 from / to / desc：\n{written}"
    );
}

/// 正向：`action = delete` 项命中源内该对 ⇒ 条目离场、条数 −1、回读缺席、其余逐字。
#[test]
fn 内联删边只动命中条() {
    let spec = ElementSpec {
        fqn: "A".to_owned(),
        relations: vec![edge_with("C", WriteAction::Delete)],
        ..Default::default()
    };
    let written = apply_element_spec(RELATIONS_SOURCE, &spec).expect("内联删边应成功");
    let model = model_of(&written);
    assert_eq!(model.relations.len(), 1, "条数 −2");
    assert!(
        !model
            .relations
            .iter()
            .any(|relation| relation.from == "A" && relation.to == "C"),
        "该对已离场"
    );
    assert_eq!(
        relation_of(&model, "A", "B").description.as_deref(),
        Some("旧说明"),
        "其余条目逐字"
    );
}

/// 正向：源含 3 条关系而 `relations` 只列 1 条 ⇒ 另 2 条逐字保留（零全量替换、零静默删）。
#[test]
fn 未列出的边保持不动() {
    let spec = ElementSpec {
        fqn: "A".to_owned(),
        relations: vec![edge("B")],
        ..Default::default()
    };
    let written = apply_element_spec(RELATIONS_SOURCE, &spec).expect("单条列出应成功");
    let model = model_of(&written);
    assert_eq!(model.relations.len(), 2, "零静默删");
    assert_eq!(
        relation_of(&model, "A", "C").description,
        None,
        "未列出的边零改动"
    );
    assert!(
        written.contains("desc = \"旧说明\""),
        "命中条同值亦零改动：\n{written}"
    );
}

/// 正向：新建元素带两条出边 ⇒ 同一次产出里元素表与两条关系并现、逐对回读、自证零诊断。
#[test]
fn 新建与出边同批写出() {
    let source = "";
    let spec = ElementSpec {
        fqn: "A".to_owned(),
        kind: Some(ElementKind::Module),
        relations: vec![edge("B"), edge("C")],
        ..Default::default()
    };
    let written = apply_element_spec(source, &spec).expect("新建 + 出边应成功");
    let model = model_of(&written);
    assert_eq!(model.elements.len(), 1, "元素表已建");
    assert_eq!(model.relations.len(), 2, "两条出边并现");
    relation_of(&model, "A", "B");
    relation_of(&model, "A", "C");
}

/// 异常（矩阵 2 形态）：`action = delete` 项带 `desc` / `apis` ⇒ 各
/// `RelationDeleteHasFields`、零文本产出。
#[test]
fn delete项带字段即拒() {
    for relations in [
        vec![RelationSpec {
            desc: Some(Some("x".to_owned())),
            ..edge_with("C", WriteAction::Delete)
        }],
        vec![RelationSpec {
            apis: Some(vec!["open".to_owned()]),
            ..edge_with("C", WriteAction::Delete)
        }],
    ] {
        let spec = ElementSpec {
            fqn: "A".to_owned(),
            relations,
            ..Default::default()
        };
        let failure = apply_element_spec(RELATIONS_SOURCE, &spec).expect_err("delete 带字段应拒");
        assert_eq!(failure.kind, EditErrorKind::RelationDeleteHasFields);
        assert!(
            failure.facts.contains("action = delete") && failure.facts.contains("desc / apis"),
            "facts 点明互斥：{}",
            failure.facts
        );
    }
}

/// 异常（矩阵 2 形态）：同批重复 `to` ⇒ `RelationDuplicateInBatch`，facts 含 **1 基
/// 下标** + `action` + `to`。
#[test]
fn 同批重复to即拒且定位到项() {
    for relations in [
        vec![edge("B"), edge("B")],
        vec![
            edge_with("B", WriteAction::Upsert),
            edge_with("B", WriteAction::Delete),
        ],
    ] {
        let spec = ElementSpec {
            fqn: "A".to_owned(),
            relations,
            ..Default::default()
        };
        let failure = apply_element_spec(RELATIONS_SOURCE, &spec).expect_err("重复 to 应拒");
        assert_eq!(failure.kind, EditErrorKind::RelationDuplicateInBatch);
        assert!(
            failure.facts.contains("relations[2]")
                && failure.facts.contains("action =")
                && failure.facts.contains("to = \"B\""),
            "facts 含 1 基下标 / action / to：{}",
            failure.facts
        );
    }
}

// ===========================================================================
// 本变更：删除纯函数的唯一形态（`DeleteSet` = 元素集 + 关系对集）
// ===========================================================================

// ===========================================================================
// 本变更：落点 / 批量四条 / 计数与反馈面
// ===========================================================================

/// 正向（矩阵 3 形态）：四计数守恒（混合批次 1 新建 + 1 改 + 1 删）；不带 `relations`
/// 与 `relations: []` 两形态皆四项归零（不是省略）。
#[test]
fn 四计数守恒且空批次归零() {
    let temp = TempDir::new("plan-tally");
    temp.write_element(
        "A",
        concat!(
            "[element.\"A\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"A\"\n",
            "to = \"B\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"A\"\n",
            "to = \"C\"\n",
        ),
    );
    for fqn in ["B", "C", "D"] {
        temp.write_element(fqn, &format!("[element.\"{fqn}\"]\nkind = \"module\"\n"));
    }

    let outcome = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "A".to_owned(),
            relations: vec![
                edge("D"),
                RelationSpec {
                    desc: Some(Some("改".to_owned())),
                    ..edge("B")
                },
                edge_with("C", WriteAction::Delete),
            ],
            ..Default::default()
        },
    )
    .expect("混合批次应成功");
    assert_eq!(
        outcome.relations.created
            + outcome.relations.updated
            + outcome.relations.deleted
            + outcome.relations.unchanged,
        3,
        "四计数之和 == relations.len()（3 条）"
    );
    assert_eq!(outcome.relations.created, 1, "1 新建");
    assert_eq!(outcome.relations.updated, 1, "1 改值");
    assert_eq!(outcome.relations.deleted, 1, "1 删除");
    assert_eq!(outcome.relations.unchanged, 0);

    fs::write(
        &outcome.write.as_ref().expect("写回").file,
        &outcome.write.as_ref().expect("写回").content,
    )
    .expect("落盘混合批次");
    let same = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "A".to_owned(),
            relations: vec![RelationSpec {
                desc: Some(Some("改".to_owned())),
                ..edge("B")
            }],
            ..Default::default()
        },
    )
    .expect("同值批次应成功");
    assert_eq!(same.relations.unchanged, 1, "同值 ⇒ unchanged = 1");
    assert_eq!(
        same.relations.created
            + same.relations.updated
            + same.relations.deleted
            + same.relations.unchanged,
        1,
        "四计数守恒（len = 1）"
    );

    for spec in [
        ElementSpec {
            fqn: "A".to_owned(),
            summary: Some(Some("摘要".to_owned())),
            ..Default::default()
        },
        ElementSpec {
            fqn: "A".to_owned(),
            summary: Some(Some("摘要".to_owned())),
            relations: Vec::new(),
            ..Default::default()
        },
    ] {
        let outcome = plan_element_upsert(temp.root(), &spec).expect("空批次应成功");
        assert_eq!(
            outcome.relations,
            RelationTally::default(),
            "不带 / 空数组两形态四项皆 0（不是省略）"
        );
    }
}

/// 正向（矩阵 3 形态）：同值重复 upsert ⇒ `created = false`、`changed = []`、`content`
/// 与盘上逐字节相等；首次新建 ⇒ `created = true`；只改 `summary` ⇒
/// `changed == ["summary"]`。
#[test]
fn changed空即幂等() {
    let temp = TempDir::new("plan-changed");
    let path = temp.write_model("01-core.toml", "[element.\"A\"]\nkind = \"module\"\n");

    let first = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "A".to_owned(),
            summary: Some(Some("摘要".to_owned())),
            ..Default::default()
        },
    )
    .expect("首次改值应成功");
    assert!(!first.created, "在案元素不新建");
    assert_eq!(first.changed, vec!["summary".to_owned()], "只改 summary");
    fs::write(&path, &first.write.as_ref().expect("写回").content).expect("落盘首次结果");

    let second = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "A".to_owned(),
            summary: Some(Some("摘要".to_owned())),
            ..Default::default()
        },
    )
    .expect("同值重放应成功");
    assert_eq!(second.changed, Vec::<String>::new(), "同值 ⇒ changed 空");
    assert_eq!(
        fs::read_to_string(&path).expect("读盘失败"),
        second.write.as_ref().expect("写回").content,
        "幂等重放零字节变化"
    );

    let created = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "A.B".to_owned(),
            kind: Some(ElementKind::Module),
            summary: Some(Some("新".to_owned())),
            ..Default::default()
        },
    )
    .expect("新建应成功");
    assert!(created.created, "首次新建");
    assert!(
        created
            .changed
            .iter()
            .all(|field| ["kind", "summary"].contains(&field.as_str())),
        "changed ⊆ 实际给出的字段名：{:?}",
        created.changed
    );
}

/// 正向：`counts` == 写后 `TomlParser::parse(&content)` 的计数 == 表头括号内两数字；
/// `model` == 写后 `parse::parse_dir(root)` 的全模型计数。
#[test]
fn counts与表头与model三处同值() {
    let temp = TempDir::new("plan-counts");
    temp.write_element(
        "A",
        "# 01 · 核心（1 元素 / 0 关系）\n[element.\"A\"]\nkind = \"module\"\n",
    );
    let outcome =
        plan_element_upsert(temp.root(), &summary_spec("A", "摘要")).expect("改摘要应成功");

    let counted = model_of(&outcome.write.as_ref().expect("写回").content);
    assert_eq!(
        outcome.counts,
        WriteCounts {
            elements: counted.elements.len(),
            relations: counted.relations.len(),
        },
        "counts == 写后本文件重解析计数"
    );
    assert_eq!(
        header_counts(&outcome.write.as_ref().expect("写回").content),
        Some((outcome.counts.elements, outcome.counts.relations)),
        "表头两数字与 counts 同值"
    );
    fs::write(
        &outcome.write.as_ref().expect("写回").file,
        &outcome.write.as_ref().expect("写回").content,
    )
    .expect("模拟壳层落盘");
    let full = parse::parse_dir(temp.root());
    assert!(
        full.diagnostics.is_empty(),
        "写后模型零诊断：{:?}",
        full.diagnostics
    );
    assert_eq!(
        outcome.model,
        WriteCounts {
            elements: full.model.elements.len(),
            relations: full.model.relations.len(),
        },
        "model == parse_dir 的全模型计数"
    );
}

/// 正向：`outcome.warnings` 与 `upsert_warnings(root, 写后元素, &changed, created)` 逐条
/// 相等（`kind` / `severity` / `message` 三维）；plan 层零自拼 warning。
#[test]
fn warnings由模块单点产出() {
    let temp = TempDir::new("plan-warnings");
    temp.write_model("01-core.toml", "[element.\"App\"]\nkind = \"package\"\n");
    let outcome = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App.Core".to_owned(),
            kind: Some(ElementKind::Module),
            ..Default::default()
        },
    )
    .expect("新建应成功");

    let written = model_of(&outcome.write.as_ref().expect("写回").content);
    let element = written.element("App.Core").expect("写后元素在场");
    let expected = upsert_warnings(
        temp.root(),
        &written,
        element,
        &outcome.changed,
        outcome.created,
    );
    assert_eq!(outcome.warnings, expected, "warnings 由模块单点产出");
    assert!(
        !outcome.warnings.is_empty(),
        "空 path 的 module ⇒ 判据真实生效：{:?}",
        outcome.warnings
    );
    assert!(
        outcome
            .warnings
            .iter()
            .any(|warning| warning.kind == "noPath"),
        "noPath 计入反馈面：{:?}",
        outcome.warnings
    );
}

// ===========================================================================
// 本变更：级联删除（`cascade` 只作用同一模型文件内）
// ===========================================================================

// ===========================================================================
// 本变更：关系写的薄形反馈面与类型面
// ===========================================================================

/// 正向（矩阵 4 形态）：两关系入口返回薄形 `WriteOutcome`——`warnings` 恒空、
/// `relations` 计一条（created / unchanged / updated / deleted 各一）、`changed`
/// ⊆ {`desc`, `apis`}（delete 为 `[]`）。
#[test]
fn 关系写薄形四计数取一() {
    let temp = TempDir::new("relation-thin");
    temp.write_element("A", "[element.\"A\"]\nkind = \"module\"\n");
    temp.write_element("B", "[element.\"B\"]\nkind = \"module\"\n");

    let created =
        plan_relation_upsert(temp.root(), "A", "B", None, None, None, None).expect("新建关系");
    assert!(created.warnings.is_empty(), "warnings 恒空");
    assert_eq!(
        created.relations,
        RelationTally {
            created: 1,
            ..Default::default()
        },
        "新增 ⇒ created = 1"
    );
    assert_eq!(created.changed, Vec::<String>::new(), "无字段 ⇒ changed 空");
    fs::write(
        &created.write.as_ref().expect("写回").file,
        &created.write.as_ref().expect("写回").content,
    )
    .expect("落盘新关系");

    let unchanged =
        plan_relation_upsert(temp.root(), "A", "B", None, None, None, None).expect("同值重放");
    assert_eq!(
        unchanged.relations,
        RelationTally {
            unchanged: 1,
            ..Default::default()
        },
        "同值 ⇒ unchanged = 1"
    );

    let updated = plan_relation_upsert(temp.root(), "A", "B", Some(Some("改")), None, None, None)
        .expect("改值");
    assert_eq!(
        updated.relations,
        RelationTally {
            updated: 1,
            ..Default::default()
        },
        "改值 ⇒ updated = 1"
    );
    assert_eq!(
        updated.changed,
        vec!["desc".to_owned()],
        "changed ⊆ {{desc, apis}}"
    );
    fs::write(
        &updated.write.as_ref().expect("写回").file,
        &updated.write.as_ref().expect("写回").content,
    )
    .expect("落盘改值");

    let deleted = plan_relation_delete(temp.root(), "A", "B", None).expect("删除关系");
    assert!(deleted.warnings.is_empty(), "warnings 恒空");
    assert_eq!(
        deleted.relations,
        RelationTally {
            deleted: 1,
            ..Default::default()
        },
        "删除 ⇒ deleted = 1"
    );
    assert_eq!(
        deleted.changed,
        Vec::<String>::new(),
        "delete 的 changed 为 []"
    );
}

/// 边界（表驱动）：`WriteAction` 二值词表闭合——`ALL.len() == 2`、`as_str` 逐值、
/// `parse` 往返与词表外值、`Default = Upsert`。
#[test]
fn 动作二值词表闭合() {
    assert_eq!(WriteAction::ALL.len(), 2, "二值");
    assert_eq!(
        WriteAction::ALL
            .iter()
            .map(|action| action.as_str())
            .collect::<Vec<_>>(),
        vec!["upsert", "delete"],
        "线格式词逐值"
    );
    for action in WriteAction::ALL {
        assert_eq!(
            WriteAction::parse(action.as_str()),
            Some(action),
            "{} 往返",
            action.as_str()
        );
    }
    for invalid in ["Upsert", "DELETE", " upsert", "", "replace"] {
        assert_eq!(
            WriteAction::parse(invalid),
            None,
            "词表外值 {invalid:?} 不认（E1 据此拒）"
        );
    }
    assert_eq!(WriteAction::default(), WriteAction::Upsert, "缺省 upsert");
}

/// 边界：`ElementSpec` 的 `Default` 扩展不破既有简写——两新字段缺省分别 `[]` / `false`，
/// `ElementSpec { fqn, ..Default::default() }` 仍成立；字段面封闭（全字面构造不含级联
/// 开关，D-17）。
#[test]
#[allow(non_snake_case)]
fn ElementSpec缺省扩展不破既有简写() {
    let spec = ElementSpec {
        fqn: "App".to_owned(),
        ..Default::default()
    };
    assert!(spec.relations.is_empty(), "relations 缺省空数组");
    assert!(spec.expect.is_none(), "expect 缺省不校验");
    assert!(spec.kind.is_none() && spec.api.is_none());

    // 字段面封闭：全字面构造（不带 `..Default`）只能写既有字段——把级联开关加回
    // spec 面（D-17）或扩出新字段即在此编译失败。
    let full = ElementSpec {
        fqn: "App.Full".to_owned(),
        kind: Some(ElementKind::Module),
        api: Some(Some("none".to_owned())),
        entry: Some(Some("./src/full/index.ts".to_owned())),
        path: Some(vec!["./src/full/".to_owned()]),
        doc: Some(None),
        summary: Some(Some("一行摘要".to_owned())),
        metadata: Some(BTreeMap::from([("k".to_owned(), "v".to_owned())])),
        relations: Vec::new(),

        expect: None,
    };
    assert_eq!(full.fqn, "App.Full");
    assert!(full.relations.is_empty(), "relations 空数组即出边不动");
}

// ===========================================================================
// 本变更：源码锚与 crate 根出口面
// ===========================================================================

/// 异常（源码锚）：`edit` 零 drift 判定调用——`drift::check` / `ArchiDriftMode` /
/// `scan::` 零命中（`file_hash_of` 是唯一 drift 依赖面）。
#[test]
fn edit零drift判定调用() {
    let source = include_str!("mod.rs");
    for forbidden in ["drift::check", "ArchiDriftMode", "scan::"] {
        assert!(!source.contains(forbidden), "edit/mod.rs 内零 {forbidden}");
    }
    assert!(
        source.contains("file_hash_of"),
        "file_hash_of 是唯一 drift 依赖面"
    );
}

/// 边界（源码锚）：crate 根 doc 的**五条机械纪律**逐句在场、恰五条（本变更不引入新的
/// 组织性约束），且旧立场句零命中（AC-12a 的窄面）——钉句口径沿 `crate头注释改原语族`。
#[test]
fn 头注释纪律零改动() {
    let source = include_str!("../lib.rs");
    assert!(
        source.contains("五条机械纪律："),
        "头注释的纪律段起手句在案"
    );
    for needle in [
        "**单点构建**：`ModelGraph` 只在 [`graph`] 建一次",
        "消费面 MUST NOT 各自再建图",
        "**投影零改写**：投影只裁剪（1-hop / 字段子集）",
        "推导、MUST NOT 补默认值",
        "**词汇全量对拍**：封闭词汇（元素种类 / 结构诊断 / 边标记 / 节点",
        "标记）只有一份定义（[`dto`]），三面覆盖同一词汇集",
        "**判定单源**：架构漂移对账 / 定级 / 豁免 / `status` 推导只有一处实现",
        "（[`drift::check`]）——命令面与门禁面都调它，MUST NOT 各写一份",
        "**协议面纯读**：模块协议面（[`api`] 全族）零写盘零 spawn",
        "不得反向持写盘能力",
    ] {
        assert!(source.contains(needle), "crate 根 doc 逐句在场：{needle}");
    }

    let disciplines: Vec<&str> = source
        .lines()
        .filter(|line| {
            line.strip_prefix("//! ")
                .and_then(|rest| rest.strip_prefix(|c: char| c.is_ascii_digit()))
                .is_some_and(|rest| rest.starts_with(". **"))
        })
        .collect();
    assert_eq!(
        disciplines.len(),
        5,
        "机械纪律恰五条（本变更不引入新的组织性约束）：{disciplines:?}"
    );

    // 旧立场禁止短语按片段拼接：产品源码面对三个整串零字面命中（AC-12a 含测试夹具
    // 面），断言语义不变——禁的是「字面持有」而非「判据」
    for stale in [
        ["无专用", "写工具"].concat(),
        ["不设专用", "写工具"].concat(),
        ["MUST NOT 存在", "专用写"].concat(),
    ] {
        assert!(!source.contains(&stale), "旧立场句零命中：{stale}");
    }
}

/// 边界（源码锚）：`warnings_test` 模块登记恰一处（`edit/mod.rs` 末尾），既有
/// `messages_test` 登记未动。
#[test]
fn warnings测试登记在册() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("mod warnings_test;").count(),
        1,
        "warnings_test 登记恰一处"
    );
    assert!(
        source.contains("mod messages_test;"),
        "既有 messages_test 登记未动"
    );
}

// ===========================================================================
// 本变更：写入序规范化（`apply_*` 产出 `Reorder`、`plan_*` 直供、AC-4 等价形态）
// ===========================================================================

/// R1 违例夹具：`A` 组被 `B → Y` 切成两段（并回后组内源序原样保留）。
const SPLIT_GROUP_SOURCE: &str = concat!(
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"B\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"X\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"Y\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"Z\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"X\"\n",
    "desc = \"旧说明\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"B\"\n",
    "to = \"Y\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"Z\"\n",
);

/// 两组 `from` 各自被切开（删一条后剩余序仍违例）。
const SPLIT_BOTH_GROUPS_SOURCE: &str = concat!(
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"B\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"W\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"X\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"Y\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"X\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"B\"\n",
    "to = \"Y\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"Y\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"B\"\n",
    "to = \"X\"\n",
);

/// 未搬迁 `06` 形态的合成副本：`Views` 组末尾追加三个 `Changes.*` 子块
///（`summary` 显式写出同值，使「同值重放」只剩位置面在变）。
fn six_copy_source() -> String {
    // 每元素一份 toml：规模面落在「同一元素带多条出边」，元素表只有一个
    let mut source = String::from(
        "# Desktop.Views.Changes.Flow\n\n[element.\"Desktop.Views.Changes.Flow\"]\nkind = \"module\"\nsummary = \"视图\"\n",
    );
    for name in ["Agents", "Architecture", "Config", "Info", "Welcome"] {
        source.push_str(&format!(
            "\n[[relation]]\nfrom = \"Desktop.Views.Changes.Flow\"\nto = \"Desktop.Views.{name}\"\n"
        ));
    }
    source
}

/// 交付文本中的关系序（`[[relation]]` 条目出现序 → `(from, to)`）。
fn relation_order(content: &str) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;
    for line in content.lines() {
        if line.trim() == "[[relation]]" {
            if let Some(pair) = current.take() {
                pairs.push(pair);
            }
            current = Some((String::new(), String::new()));
            continue;
        }
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("from = ") {
            if let Some((from, _)) = current.as_mut() {
                *from = rest.trim_matches('"').to_owned();
            }
        } else if let Some(rest) = trimmed.strip_prefix("to = ") {
            if let Some((_, to)) = current.as_mut() {
                *to = rest.trim_matches('"').to_owned();
            }
        }
    }
    if let Some(pair) = current.take() {
        pairs.push(pair);
    }
    pairs
}

/// 正向（AC-5 / D-7）：关系面两处同源——写后渲染文本中的关系序 == `TomlParser`
/// 重解析出的关系序（Vec 序与文本序同批修改）。
#[test]
fn 关系写后文本序与回读序同源() {
    for (source, from, to) in [
        (RELATIONS_SOURCE, "A", "A"),
        (RELATIONS_SOURCE, "A", "B"),
        (APIS_SOURCE, "A", "C"),
    ] {
        let content =
            super::apply_relation_upsert(source, from, to, Some(Some("同源")), None, None)
                .expect("写应成功");
        let textual = relation_order(&content);
        let parsed: Vec<(String, String)> = model_of(&content)
            .relations
            .iter()
            .map(|relation| (relation.from.clone(), relation.to.clone()))
            .collect();
        assert_eq!(textual, parsed, "文本序 == 重解析序（{from} → {to}）");
    }
}

/// 异常（AC-4）：脏副本 + 过期 `expect` ⇒ `Err(ExpectMismatch)` 且零 `write` 产出
///（规范化不得先于乐观锁；盘面字节零变化）。
#[test]
fn plan_element_upsert_expect先于规范化() {
    let temp = TempDir::new("expect-before-normalize");
    temp.write_element("Desktop.Views.Changes.Flow", &six_copy_source());
    let before = temp.snapshot();
    let mut spec = summary_spec("Desktop.Views.Changes.Flow", "视图");
    spec.expect = Some("sha256:过期哈希".to_owned());
    let failure = plan_element_upsert(temp.root(), &spec).expect_err("过期 expect 应拒");
    assert_eq!(failure.kind, EditErrorKind::ExpectMismatch);
    assert_eq!(temp.snapshot(), before, "零落盘（规范化未先于乐观锁）");
}

/// 回归（AC-6 / AC-9）：搬迁不产诊断、不改计数——写后重解析的诊断集合、元素 / 关系
/// 计数与写前逐项一致，`warnings` 不因搬迁新增。
#[test]
fn 搬迁不产诊断且计数逐项不变() {
    let temp = TempDir::new("normalize-warnings");
    let source = six_copy_source();
    temp.write_element("Desktop.Views.Changes.Flow", &source);
    let before = model_of(&source);
    let outcome = plan_element_upsert(
        temp.root(),
        &summary_spec("Desktop.Views.Changes.Flow", "视图"),
    )
    .expect("同值改档应成功");

    let parsed = TomlParser::parse(&outcome.write.as_ref().expect("写回").content);
    assert!(parsed.diagnostics.is_empty(), "搬迁后零诊断");
    assert_eq!(
        parsed.model.elements.len(),
        before.elements.len(),
        "元素计数不变"
    );
    assert_eq!(
        parsed.model.relations.len(),
        before.relations.len(),
        "关系计数不变"
    );
    assert_eq!(outcome.counts.elements, before.elements.len());
    assert_eq!(outcome.counts.relations, before.relations.len());
    let mut written: Vec<&str> = parsed
        .model
        .elements
        .iter()
        .map(|element| element.fqn.as_str())
        .collect();
    let mut prior: Vec<&str> = before
        .elements
        .iter()
        .map(|element| element.fqn.as_str())
        .collect();
    written.sort_unstable();
    prior.sort_unstable();
    assert_eq!(written, prior, "元素集零增减");
    assert!(
        outcome.warnings.is_empty(),
        "搬迁不新增 warnings：{:?}",
        outcome.warnings
    );
}

// ---------------------------------------------------------------------------
// 元素根重复在写面的投影（AC-3 的消费面：`plan_element_upsert` 补 `model` 实参）
// ---------------------------------------------------------------------------

/// 两元素不同根（`App.Auth` / `App.Billing`）：写回一侧后可与另一侧同根。
const ROOT_PLAN_SOURCE: &str = concat!(
    "[element.\"App\"]\n",
    "kind = \"package\"\n",
    "\n",
    "[element.\"App.Auth\"]\n",
    "kind = \"module\"\n",
    "path = [\"src/auth\"]\n",
    "\n",
    "[element.\"App.Billing\"]\n",
    "kind = \"module\"\n",
    "path = [\"src/billing\"]\n",
);

/// 正向：模型含跨元素同根、写回该元素 ⇒ `WriteOutcome.warnings` 含一条 `duplicatePath`
/// （写面走通用例的 `warnings` 集合按新判据复核；装订期同一个诊断词让整图停摆）。
#[test]
#[allow(non_snake_case)]
fn plan_element_upsert写回后报根冲突() {
    let temp = TempDir::new("plan-root-conflict");
    temp.write_element("App", "[element.\"App\"]\nkind = \"package\"\n");
    temp.write_element(
        "App.Auth",
        "[element.\"App.Auth\"]\nkind = \"module\"\npath = [\"src/auth\"]\n",
    );
    temp.write_element(
        "App.Billing",
        "[element.\"App.Billing\"]\nkind = \"module\"\npath = [\"src/billing\"]\n",
    );
    let spec = ElementSpec {
        fqn: "App.Billing".to_owned(),
        path: Some(vec!["src/auth".to_owned()]),
        ..Default::default()
    };

    let plan = plan_element_upsert(temp.root(), &spec).expect("改 path 应成功");
    assert_eq!(plan.changed, vec!["path".to_owned()], "只 `path` 一项变化");
    assert!(
        plan.write
            .as_ref()
            .expect("写回")
            .content
            .contains("src/auth"),
        "待落盘全文含新 path：\n{}",
        plan.write.as_ref().expect("写回").content
    );
    let ambiguous = plan
        .warnings
        .iter()
        .filter(|warning| warning.kind == "duplicatePath")
        .count();
    assert_eq!(ambiguous, 1, "写面复核第 6 条判据：{:?}", plan.warnings);
    let severity = plan
        .warnings
        .iter()
        .find(|warning| warning.kind == "duplicatePath")
        .map(|warning| warning.severity)
        .expect("重复根条目在案");
    assert_eq!(severity, "warn", "写面只提示不阻断");
}

/// 边界：同模型下只改 `summary`（`path_induced` 假）⇒ `warnings` 零条——第 6 条不被非路径
/// 字段诱发。
#[test]
#[allow(non_snake_case)]
fn plan_element_upsert非路径字段零warning() {
    let temp = TempDir::new("plan-root-non-path");
    temp.write_element("App", "[element.\"App\"]\nkind = \"package\"\n");
    temp.write_element(
        "App.Auth",
        "[element.\"App.Auth\"]\nkind = \"module\"\npath = [\"src/auth\"]\n",
    );
    temp.write_element(
        "App.Billing",
        "[element.\"App.Billing\"]\nkind = \"module\"\npath = [\"src/billing\"]\n",
    );
    let spec = spec_summary("App.Billing", Some(Some("计费域")));

    let plan = plan_element_upsert(temp.root(), &spec).expect("改摘要应成功");
    assert_eq!(
        plan.changed,
        vec!["summary".to_owned()],
        "只 `summary` 变化"
    );
    assert!(
        plan.warnings.is_empty(),
        "非路径字段不诱发任何 warning：{:?}",
        plan.warnings
    );
}

/// 异常（源码锚）：`plan_element_upsert` 复用开头已装载的 `model`——函数体内 `load_model`
/// 恰调用一次（零额外读盘）。
#[test]
#[allow(non_snake_case)]
fn plan_element_upsert零第二次读盘() {
    let source = include_str!("mod.rs");
    let start = source
        .find("pub fn plan_element_upsert(")
        .expect("函数在案");
    let rest = &source[start..];
    let end = rest.find("\n}\n").map_or(rest.len(), |index| index + 1);
    let body = &rest[..end];
    assert_eq!(
        body.matches("load_model(").count(),
        1,
        "模型装载恰一次（第 6 条复用该 `model`，零新读盘）"
    );
    assert_eq!(
        body.matches("upsert_warnings(root, model, element, &changed, creating)")
            .count(),
        1,
        "调用实参含 `model`（机械补参的唯一调用点）"
    );
    for retired in ["ambiguousOwner", "DuplicatePath"] {
        assert_eq!(
            source.matches(retired).count(),
            0,
            "`edit/mod.rs` 零 `{retired}` 字面量（第 6 条的判据与词表在 `warnings.rs` 单点）"
        );
    }
}

// ===========================================================================
// 本变更（C3 / D-6 / D-7 / AC-3 / AC-4 / AC-5）：自动寻址 + 真删文件 + 表头 `# <FQN>`
// ===========================================================================

/// 在 `<root>/.dev-team/architecture/models/<relative>` 落一份模型声明（`relative` 取
/// `<FQN 段链去叶段>/<叶段>.toml`）。新建组与删除组共用——每元素一份对位文件。
fn write_at(temp: &TempDir, relative: &str, content: &str) {
    a_write(temp.root(), relative, content);
}

fn a_write(root: &Path, relative: &str, content: &str) {
    let path = archi_models_dir(root).join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("创建模型分段目录失败");
    }
    fs::write(&path, content).expect("写模型文件失败");
}

/// 单元素源（新建 / 改写的正常形态）。
fn single_source(fqn: &str, kind: &str) -> String {
    format!("# {fqn}\n\n[element.\"{fqn}\"]\nkind = \"{kind}\"\n")
}

/// 新建规格（带 `kind`，可选祖先；其余字段缺省）。
fn new_spec(fqn: &str, kind: ElementKind) -> ElementSpec {
    ElementSpec {
        fqn: fqn.to_owned(),
        kind: Some(kind),
        ..Default::default()
    }
}

/// 正向（AC-3）：缺席 FQN（父已声明）→ 落 `element_path(root, fqn)`
/// （`models/<段链>/<叶段>.toml`）、表头 `# <FQN>`、`created = true`、plan 零写盘。
#[test]
fn 新建元素自动寻址落派生路径() {
    let temp = TempDir::new("auto-address");
    write_at(&temp, "App.toml", &single_source("App", "package"));
    let before = temp.snapshot();

    let spec = ElementSpec {
        fqn: "App.Billing".to_owned(),
        kind: Some(ElementKind::Module),
        summary: Some(Some("计费".to_owned())),
        ..Default::default()
    };
    let plan = plan_element_upsert(temp.root(), &spec).expect("新建应成功");

    let expected = crate::element_path(temp.root(), "App.Billing").expect("派生路径");
    assert_eq!(
        plan.file, expected,
        "落点 = element_path(root, fqn)（自动寻址单点）"
    );
    assert!(
        plan.file.ends_with(Path::new("App").join("Billing.toml")),
        "落 `models/App/Billing.toml`：{}",
        plan.file.display()
    );
    assert!(plan.created, "created = true");
    assert!(!plan.removed, "非删除臂");
    let write = plan.write.as_ref().expect("新建产出待落盘文本");
    assert!(
        write.content.starts_with("# App.Billing\n\n"),
        "新文件表头恒 `# <FQN>` 一行：\n{}",
        write.content
    );
    assert!(
        write.content.contains("[element.\"App.Billing\"]"),
        "元素表按 FQN 落表头：\n{}",
        write.content
    );
    assert!(
        write.content.contains("kind = \"module\""),
        "字段按规范序写出：\n{}",
        write.content
    );
    assert_eq!(temp.snapshot(), before, "plan 零写盘（文件不在盘仍可产出）");
}

/// 边界（AC-3）：既有元素改写落 `element.file`（声明处是真相），不挪文件。
#[test]
fn 既有元素改写落声明文件不挪文件() {
    let temp = TempDir::new("existing-file");
    write_at(&temp, "App.toml", &single_source("App", "package"));
    write_at(
        &temp,
        "App/Auth.toml",
        &single_source("App.Auth", "composite"),
    );
    let before = temp.snapshot();

    let plan = plan_element_upsert(temp.root(), &summary_spec("App.Auth", "认证域"))
        .expect("既有元素改写应成功");
    let declared = archi_models_dir(temp.root()).join("App").join("Auth.toml");
    assert_eq!(
        plan.write.as_ref().expect("写回").file,
        declared,
        "落点 = element.file"
    );
    assert!(!plan.created, "既有元素不是新建");
    assert_eq!(temp.snapshot(), before, "plan 零写盘");
}

/// 边界（AC-3）：`models/` 不存在根上对单段 FQN 新建 → `Ok`（`created = true`、
/// `file` = `element_path`）；plan 层零 fs 写（目录由消费面 `commit` 建出）。
#[test]
fn 冷启动模型目录缺席仍自动寻址() {
    let temp = TempDir::new("cold-start");
    let models = archi_models_dir(temp.root());
    assert!(!models.exists(), "前置：models 目录不存在");

    let plan = plan_element_upsert(temp.root(), &new_spec("Backend", ElementKind::Package))
        .expect("冷启动新建应成功");
    assert!(plan.created, "created = true");
    assert_eq!(
        plan.file,
        crate::element_path(temp.root(), "Backend").expect("派生"),
        "单段 FQN 落 models/Backend.toml"
    );
    assert!(
        !models.exists(),
        "plan 层零 fs 写（目录由消费面 create_dir_all 建出）"
    );
    assert!(
        plan.write
            .as_ref()
            .expect("待落盘文本")
            .content
            .starts_with("# Backend\n\n"),
        "新文件表头 `# Backend`"
    );
}

/// 正向（AC-5）：新建文件首行为 `# <FQN>`（无括号无计数）；带存量计数括号的旧文件
/// 做一次「`summary` 改成当前值」写回 → 产出与源逐字节相等（括号原样保留）。
#[test]
fn 新文件表头与存量计数括号保留() {
    let fresh = TempDir::new("header-new");
    let plan = plan_element_upsert(fresh.root(), &new_spec("Backend", ElementKind::Package))
        .expect("新建应成功");
    let content = &plan.write.as_ref().expect("待落盘文本").content;
    let first_line = content.lines().next().expect("首行在位");
    assert_eq!(
        first_line, "# Backend",
        "首行恒 `# <FQN>`（无括号、无计数）"
    );
    assert!(!first_line.contains('（'), "零计数括号：{first_line}");

    // 存量括号保留：首部注释 `（1 元素 / 0 关系）` 不改不删
    let legacy = TempDir::new("header-legacy");
    let source = concat!(
        "# 01 · 核心（1 元素 / 0 关系）\n",
        "[element.\"App\"]\n",
        "kind = \"package\"\n",
        "summary = \"摘要\"\n",
    );
    write_at(&legacy, "App.toml", source);
    let plan =
        plan_element_upsert(legacy.root(), &summary_spec("App", "摘要")).expect("同值写回应成功");
    assert_eq!(
        plan.write.as_ref().expect("写回").content,
        source,
        "产出与源逐字节相等（存量括号原样保留、不回填不删除）"
    );
    assert!(plan.changed.is_empty(), "同值重放 changed 为空");
}

/// 正向（AC-4）：无子且无入边（只有出边）→ 真删文件：`removed = true`、`write = None`、
/// `file` = `element_path(fqn)`、`counts = {0,0}`、`model` = 前值 −1 元素 −该文件关系数；
/// 其余文件逐字不变。
#[test]
fn 删除放行即真删文件() {
    let temp = TempDir::new("delete-leaf");
    write_at(&temp, "App.toml", &single_source("App", "package"));
    write_at(
        &temp,
        "App/Billing.toml",
        concat!(
            "# App.Billing\n\n",
            "[element.\"App.Billing\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"App.Billing\"\n",
            "to = \"App\"\n",
        ),
    );
    let before = temp.snapshot();

    let plan = plan_element_delete(temp.root(), "App.Billing", None).expect("删除应成功");
    assert!(plan.removed, "removed = true（真删文件）");
    assert!(plan.write.is_none(), "写回臂为 None（不留待落盘文本）");
    assert_eq!(
        plan.file,
        crate::element_path(temp.root(), "App.Billing").expect("派生"),
        "file = 目标元素文件"
    );
    assert_eq!(plan.counts.elements, 0, "本文件写后计数为 0 元素");
    assert_eq!(plan.counts.relations, 0, "本文件写后计数为 0 关系");
    assert_eq!(plan.model.elements, 1, "模型面元素数 −1（2 → 1）");
    assert_eq!(plan.model.relations, 0, "出边随文件消失（1 → 0）");
    assert!(!plan.created, "非新建臂");
    assert!(plan.changed.is_empty(), "删除臂 changed 为空");
    assert_eq!(
        temp.snapshot(),
        before,
        "plan 零写盘（真删由消费面 commit 执行）"
    );
}

/// 异常（AC-4）：有已声明子元素 → `DeleteHasChildren`；有入边 → `DeleteHasRelations`
/// （判据句「元素仍被入边引用，拒绝删除」、事实段点名入边对）；出边不构成阻塞。
#[test]
fn 删除阻塞只看子元素与入边() {
    // ① 子元素阻塞
    let child = TempDir::new("delete-children");
    write_at(&child, "App.toml", &single_source("App", "package"));
    write_at(
        &child,
        "App/Auth.toml",
        &single_source("App.Auth", "composite"),
    );
    let before = child.snapshot();
    let failure = plan_element_delete(child.root(), "App", None).expect_err("有子元素应拒");
    assert_eq!(
        failure.kind,
        EditErrorKind::DeleteHasChildren,
        "判据 = DeleteHasChildren"
    );
    assert!(
        failure.facts.contains("App.Auth"),
        "事实段点名子元素 FQN：{}",
        failure.facts
    );
    assert_eq!(child.snapshot(), before, "零文本产出");

    // ② 入边阻塞（别文件 B → A）
    let incoming = TempDir::new("delete-incoming");
    write_at(
        &incoming,
        "App/Billing.toml",
        &single_source("App.Billing", "module"),
    );
    write_at(
        &incoming,
        "App/Order.toml",
        concat!(
            "# App.Order\n\n",
            "[element.\"App.Order\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"App.Order\"\n",
            "to = \"App.Billing\"\n",
        ),
    );
    let before = incoming.snapshot();
    let failure =
        plan_element_delete(incoming.root(), "App.Billing", None).expect_err("有入边应拒");
    assert_eq!(
        failure.kind,
        EditErrorKind::DeleteHasRelations,
        "判据 = DeleteHasRelations"
    );
    assert_eq!(
        failure.kind.criterion(),
        "元素仍被入边引用，拒绝删除",
        "判据句换面为「被入边引用」"
    );
    assert!(
        failure.facts.contains("App.Order → App.Billing"),
        "事实段点名入边关系对：{}",
        failure.facts
    );
    assert_eq!(incoming.snapshot(), before, "零文本产出");

    // ③ 出边不构成阻塞：App.Order 只有出边 → 放行
    let outgoing = plan_element_delete(incoming.root(), "App.Order", None).expect("只有出边应放行");
    assert!(outgoing.removed, "出边不构成阻塞（真删文件）");
}

/// 边界（AC-4）：被删元素与别的元素同文件（手改多元素残留）→ 回落「重写文件删块」；
/// 写后重解析 `elements.len() != 0` ⇒ `removed = false` + `write = Some`。
#[test]
fn 删除残留多元素文件被停摆判据拦住() {
    let temp = TempDir::new("delete-residual");
    write_at(&temp, "App.toml", &single_source("App", "package"));
    // 残留：`App.Auth` 与其子 `App.Auth.Token` 同住一个（错位）文件
    write_at(
        &temp,
        "App/Auth.toml",
        concat!(
            "# App.Auth\n\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"composite\"\n",
            "\n",
            "[element.\"App.Auth.Token\"]\n",
            "kind = \"module\"\n",
        ),
    );
    // 前置：该模型含停摆诊断（Token 声明在 Auth 文件里 ⇒ misfiled）
    let failure = plan_element_delete(temp.root(), "App.Auth", None).expect_err("停摆模型应拒");
    assert_eq!(
        failure.kind,
        EditErrorKind::ModelHasDiagnostics,
        "结构诊断非空时四个 plan_* 全拒"
    );
    assert!(
        failure.facts.contains("multipleElementsInFile"),
        "事实段列诊断种类：{}",
        failure.facts
    );
}

/// 异常（AC-4）：元素缺席 → `ElementNotFound`（附元素总数）；`expect` 不匹配 →
/// `ExpectMismatch`；签名已去 `cascade`（三参形态）。
#[test]
fn 删除元素缺席与expect四态() {
    let temp = TempDir::new("delete-expect");
    write_at(&temp, "App.toml", &single_source("App", "package"));
    write_at(
        &temp,
        "App/Billing.toml",
        &single_source("App.Billing", "module"),
    );
    let before = temp.snapshot();

    // 缺席 FQN / 空 FQN
    for missing in ["App.Ghost", ""] {
        let failure = plan_element_delete(temp.root(), missing, None).expect_err("缺席应拒");
        assert_eq!(
            failure.kind,
            EditErrorKind::ElementNotFound,
            "缺席归 ElementNotFound"
        );
        assert!(
            failure.facts.contains("元素"),
            "事实段附元素总数：{}",
            failure.facts
        );
    }

    // expect 四态：None 不校验 / Some(当前值) 通过 / Some("") 与错值均拒
    let current = file_hash(
        &archi_models_dir(temp.root())
            .join("App")
            .join("Billing.toml"),
    );
    assert!(
        plan_element_delete(temp.root(), "App.Billing", Some(&current)).is_ok(),
        "当前摘要放行"
    );
    for wrong in ["", "sha256:错值"] {
        let failure =
            plan_element_delete(temp.root(), "App.Billing", Some(wrong)).expect_err("错摘要应拒");
        assert_eq!(
            failure.kind,
            EditErrorKind::ExpectMismatch,
            "归 ExpectMismatch"
        );
        assert_eq!(temp.snapshot(), before, "零文本产出");
    }
    assert!(
        plan_element_delete(temp.root(), "App.Billing", None).is_ok(),
        "None 不校验"
    );
}

/// 异常（AC-4）：多条阻塞——多个子元素 → 事实段列出全部；多条入边 → 逐条点名；
/// 子元素与入边并存 → 先判子元素。
#[test]
fn 删除多条阻塞逐条点名() {
    let temp = TempDir::new("delete-multi");
    write_at(&temp, "App.toml", &single_source("App", "package"));
    write_at(
        &temp,
        "App/Auth.toml",
        &single_source("App.Auth", "composite"),
    );
    write_at(
        &temp,
        "App/Billing.toml",
        &single_source("App.Billing", "module"),
    );
    for (child, to) in [("App.Order", "App"), ("App.Pay", "App")] {
        write_at(
            &temp,
            &format!("{}.toml", child.replace('.', "/")),
            &format!(
                "# {child}\n\n[element.\"{child}\"]\nkind = \"module\"\n\n[[relation]]\nfrom = \"{child}\"\nto = \"{to}\"\n"
            ),
        );
    }

    let failure = plan_element_delete(temp.root(), "App", None).expect_err("应拒");
    assert_eq!(failure.kind, EditErrorKind::DeleteHasChildren, "先判子元素");
    for child in ["App.Auth", "App.Billing", "App.Order", "App.Pay"] {
        assert!(
            failure.facts.contains(child),
            "事实段列出全部子元素（缺 {child}）：{}",
            failure.facts
        );
    }

    // 多条入边：App.Billing 被 App.Order / App.Pay 同时引用
    for (child, to) in [("App.Order2", "App.Billing"), ("App.Pay2", "App.Billing")] {
        write_at(
            &temp,
            &format!("{}.toml", child.replace('.', "/")),
            &format!(
                "# {child}\n\n[element.\"{child}\"]\nkind = \"module\"\n\n[[relation]]\nfrom = \"{child}\"\nto = \"{to}\"\n"
            ),
        );
    }
    let failure = plan_element_delete(temp.root(), "App.Billing", None).expect_err("应拒");
    assert_eq!(failure.kind, EditErrorKind::DeleteHasRelations, "入边阻塞");
    for pair in ["App.Order2 → App.Billing", "App.Pay2 → App.Billing"] {
        assert!(
            failure.facts.contains(pair),
            "事实段逐条点名入边（缺 {pair}）：{}",
            failure.facts
        );
    }
}

/// 边界（AC-4）：被自环 `A → A` 引用 → 入边含自身 ⇒ `DeleteHasRelations`；删唯一
/// 元素文件后父目录链保留（不删空目录）。
#[test]
fn 删除自环入边与空目录保留() {
    let temp = TempDir::new("delete-self-loop");
    // 先声明祖先，避免孤儿层级；再放自环关系
    write_at(&temp, "App.toml", &single_source("App", "package"));
    write_at(
        &temp,
        "App/Loop.toml",
        concat!(
            "# App.Loop\n\n",
            "[element.\"App.Loop\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"App.Loop\"\n",
            "to = \"App.Loop\"\n",
        ),
    );
    let failure = plan_element_delete(temp.root(), "App.Loop", None).expect_err("自环入边应拒");
    assert_eq!(
        failure.kind,
        EditErrorKind::DeleteHasRelations,
        "入边含自身（自环）⇒ 拒绝删除"
    );

    // 空目录保留：删除叶元素后其分段目录仍在（真删由消费面执行）
    let leaf = TempDir::new("delete-keep-dir");
    write_at(&leaf, "App.toml", &single_source("App", "package"));
    write_at(&leaf, "App/Lone.toml", &single_source("App.Lone", "module"));
    let plan = plan_element_delete(leaf.root(), "App.Lone", None).expect("放行");
    assert!(plan.removed, "真删文件");
    assert!(
        archi_models_dir(leaf.root()).join("App").is_dir(),
        "空目录不删（分段目录保留）"
    );
}

/// 异常（AC-3）：新建 FQN 形态闸——含 `/`、`\`、空段、空白、引号、方括号、`#`、换行
/// 各 `FqnInvalid`；合法 FQN 放行；非新建臂不跑该闸。
#[test]
fn 新建fqn形态闸与合法放行() {
    let temp = TempDir::new("fqn-gate");
    write_at(&temp, "App.toml", &single_source("App", "package"));

    for bad in [
        "App/Billing",
        "App\\Billing",
        "App..Billing",
        "App.Billing.",
        "App .Auth",
        "App.\"Auth",
        "App.[Auth]",
        "App.#Auth",
        "App.Auth\nX",
        "",
    ] {
        let spec = ElementSpec {
            fqn: bad.to_owned(),
            kind: Some(ElementKind::Module),
            ..Default::default()
        };
        let failure = plan_element_upsert(temp.root(), &spec)
            .err()
            .unwrap_or_else(|| panic!("非法 FQN {bad:?} 应拒"));
        assert_eq!(
            failure.kind,
            EditErrorKind::FqnInvalid,
            "非法 FQN {bad:?} 归 FqnInvalid（事实段：{}）",
            failure.facts
        );
    }

    // 合法 FQN 放行（含 emoji / 空格形态按 is_fqn 三条判据）
    for good in ["App.Billing", "App.🚀Pay"] {
        let spec = ElementSpec {
            fqn: good.to_owned(),
            kind: Some(ElementKind::Module),
            ..Default::default()
        };
        let plan = plan_element_upsert(temp.root(), &spec)
            .unwrap_or_else(|error| panic!("合法 FQN {good:?} 应放行：{error:?}"));
        assert_eq!(
            plan.file,
            crate::element_path(temp.root(), good).expect("派生"),
            "合法 FQN 落派生路径"
        );
    }
}

/// 异常（AC-3）：新建元素其余前置——缺 `kind` → `ElementKindMissing`；FQN 已在案且给
/// `kind` → `ElementAlreadyExists`；多段 FQN 无父 → `ParentMissing`。
#[test]
fn 新建前置三判据() {
    let temp = TempDir::new("create-preconditions");
    write_at(&temp, "App.toml", &single_source("App", "package"));

    let missing_kind = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App.New".to_owned(),
            ..Default::default()
        },
    )
    .expect_err("缺 kind 应拒");
    assert_eq!(
        missing_kind.kind,
        EditErrorKind::ElementKindMissing,
        "缺 kind"
    );

    let exists = plan_element_upsert(temp.root(), &new_spec("App", ElementKind::Package))
        .expect_err("已在案给 kind 应拒");
    assert_eq!(exists.kind, EditErrorKind::ElementAlreadyExists, "已在案");

    let no_parent = plan_element_upsert(
        temp.root(),
        &new_spec("App.Missing.Child", ElementKind::Module),
    )
    .expect_err("父未声明应拒");
    assert_eq!(no_parent.kind, EditErrorKind::ParentMissing, "父元素不在案");
    assert!(
        no_parent.facts.contains("App.Missing"),
        "事实段点名缺失父：{}",
        no_parent.facts
    );
}

/// 异常（AC-5）：退役布局 / 删除件零命中——`edit/mod.rs` 与 `edit/layout.rs` 零
/// `DeleteSet` / `Reorder` / `REORDER_BLOCKS_CAP` / `apply_element_delete` /
/// `cascade_set` / `collect_subtree` / `backfill_header_counts` / `header_block_end` /
/// `digit_end` / `is_single_model_file_name` / `cascade` 参数。
#[test]
fn 退役写面件零命中() {
    let retired = [
        format!("{}Set", "Delete"),
        "Reorder".to_owned(),
        "REORDER_BLOCKS_CAP".to_owned(),
        "reordered".to_owned(),
        "minimal_moved".to_owned(),
        "blocks_of".to_owned(),
        "moved_root".to_owned(),
        "apply_element_delete".to_owned(),
        "cascade_set".to_owned(),
        "collect_subtree".to_owned(),
        "backfill_header_counts".to_owned(),
        "header_block_end".to_owned(),
        "digit_end".to_owned(),
        "is_single_model_file_name".to_owned(),
        "cascade".to_owned(),
    ];
    for (label, source) in [
        ("edit/mod.rs", include_str!("mod.rs")),
        ("edit/layout.rs", include_str!("layout.rs")),
        ("edit/messages.rs", include_str!("messages.rs")),
    ] {
        let code: Vec<&str> = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect();
        let joined = code.join("\n");
        for name in &retired {
            assert!(!joined.contains(name.as_str()), "{label} 零 `{name}`");
        }
    }

    // `Slot` 原属最小移动族；实现保留同名枚举作 **section 序位置槽**（序由它算，非
    // 搬迁块），故退役断言收在「最小移动块的 Slot 形态零命中 + 枚举恰余两变体」。
    let layout = include_str!("layout.rs");
    for name in ["Slot::Block", "Slot::Segment", "Slot::Reorder"] {
        assert!(
            !layout.contains(name),
            "layout.rs 零最小移动块槽 `{name}`（blocks_of / minimal_moved 已退役）"
        );
    }
    let slot_enum = layout
        .split("enum Slot {")
        .nth(1)
        .expect("section 序位置槽枚举在位")
        .split("\n}")
        .next()
        .unwrap_or_default();
    let variants: Vec<&str> = slot_enum
        .lines()
        .map(str::trim)
        .filter(|line| line.ends_with(',') && !line.starts_with("//"))
        .collect();
    assert_eq!(
        variants,
        vec!["Element(String),", "Relation(usize),"],
        "Slot 只余 section 序两变体（元素槽 / 关系槽）"
    );
}

/// 异常（AC-5）：`layout::normalize` 只留 section 序——零 `Err` 臂、零诊断构造；
/// `normalize` 返回 `()`。
#[test]
fn 布局规范化只留section序() {
    let source = include_str!("layout.rs");
    let body = source
        .split("pub(super) fn normalize(")
        .nth(1)
        .expect("normalize 定义在位")
        .split("\n}")
        .next()
        .unwrap_or_default();
    assert!(
        body.trim_end().ends_with("}") || body.contains("apply_target("),
        "normalize 体为纯函数面：{body}"
    );
    assert!(
        !body.contains("Result") && !body.contains("Err("),
        "zero Err 臂（序由测试守，不由运行时守）：{body}"
    );
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let joined = code.join("\n");
    for banned in ["Diagnostic", "EditWarning", "warning", "std::fs"] {
        assert!(
            !joined.contains(banned),
            "layout.rs 零 `{banned}`（零诊断零 fs）"
        );
    }
}
