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

use foundation::layout::archi_graph_model_dir;
use toml_edit::DocumentMut;

use crate::dto::{ApiStatus, ElementKind};
use crate::model::{Element, Model};
use crate::parse::{self, SourceParser, TomlParser};
use crate::{
    file_hash, file_hash_of, plan_element_delete, plan_element_upsert, plan_relation_delete,
    plan_relation_upsert, DeleteSet, EditError, EditErrorKind, ElementSpec, ModelWrite, Reorder,
    WriteOutcome,
};

use super::{
    backfill_header_counts, check_create, check_expect, check_relation_unique, check_target,
    finish, messages, read_source, relation_hits,
};

/// 单元素删除集的退化形（`DeleteSet` 恰含一个 FQN，删除纯函数唯一形态）。
fn one(fqn: &str) -> DeleteSet {
    DeleteSet::of(fqn)
}

// 既有断言的对象一律是**交付文本**：`apply_*` 的产出是「交付文本 + [`Reorder`]」元组，
// 下面四个同名包装只取文本——搬迁块的口径与 cap 归 `layout_test` 与写面 `reordered` 断言。
fn apply_element_spec(source: &str, spec: &ElementSpec) -> Result<String, EditError> {
    super::apply_element_spec(source, spec).map(|(content, _)| content)
}

fn apply_element_delete(source: &str, set: &DeleteSet) -> Result<String, EditError> {
    super::apply_element_delete(source, set).map(|(content, _)| content)
}

fn apply_relation_upsert(
    source: &str,
    from: &str,
    to: &str,
    desc: Option<Option<&str>>,
    apis: Option<&[String]>,
    types: Option<&[String]>,
) -> Result<String, EditError> {
    super::apply_relation_upsert(source, from, to, desc, apis, types).map(|(content, _)| content)
}

fn apply_relation_delete(source: &str, from: &str, to: &str) -> Result<String, EditError> {
    super::apply_relation_delete(source, from, to).map(|(content, _)| content)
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
        let dir = archi_graph_model_dir(&self.0);
        fs::create_dir_all(&dir).expect("创建模型声明目录失败");
        let path = dir.join(name);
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
fn model_of(source: &str) -> Model {
    let outcome = TomlParser::parse(source);
    assert!(
        outcome.diagnostics.is_empty(),
        "源应可解析：{:?}",
        outcome.diagnostics
    );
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
fn api_spec(fqn: &str, api: ApiStatus) -> ElementSpec {
    ElementSpec {
        fqn: fqn.to_owned(),
        api: Some(api),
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
    "[element.\"App\"]\n",
    "kind = \"package\"\n",
    "\n",
    "# 计费域\n",
    "[element.\"App.Billing\"]\n",
    "kind = \"module\"\n",
    "summary = \"计费\"\n",
    "\n",
    "[element.\"App.Auth\"]\n",
    "kind = \"composite\"\n",
    "summary = \"认证\"\n",
);

/// 表头计数准确的源（3 元素 / 1 关系，两元素带摘要）：改成同值即零字节差异。
const HEADER_SOURCE: &str = concat!(
    "# 01 · 核心（3 元素 / 1 关系）\n",
    "[element.\"App\"]\n",
    "kind = \"package\"\n",
    "\n",
    "[element.\"App.Auth\"]\n",
    "kind = \"composite\"\n",
    "summary = \"认证\"\n",
    "\n",
    "[element.\"App.Billing\"]\n",
    "kind = \"module\"\n",
    "summary = \"计费\"\n",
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

/// 三元素一关系（关系不碰被删元素，删除面可成功）。
const DELETE_SOURCE: &str = concat!(
    "# 01 · 核心（3 元素 / 1 关系）\n",
    "[element.\"App\"]\n",
    "kind = \"package\"\n",
    "\n",
    "[element.\"App.Auth\"]\n",
    "kind = \"composite\"\n",
    "\n",
    "[element.\"App.Billing\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"App.Billing\"\n",
    "to = \"App\"\n",
);

/// 三条关系（含空行与一条 `desc`）：更新 / 删除只动命中条。
///
/// 关系序按 R1 合规（`A` 组两段相邻、组间按首现序），故「不动臂」与源逐字节相等。
const RELATIONS_SOURCE: &str = concat!(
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
    "desc = \"旧说明\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"C\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"B\"\n",
    "to = \"C\"\n",
);

/// 一条带 `apis` 的关系（三态判据面）。
const APIS_SOURCE: &str = concat!(
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"B\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"B\"\n",
    "apis = [\"open\", \"close\"]\n",
);

/// 两元素两关系 + 准确表头（关系删除计数随动面）。
const RELATION_PLAN_SOURCE: &str = concat!(
    "# 01 · 核心（2 元素 / 2 关系）\n",
    "[element.\"A\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"B\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"A\"\n",
    "to = \"B\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"B\"\n",
    "to = \"A\"\n",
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
    "[element.\"B\"]\n",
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
    "[element.\"B\"]\n",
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
    let cases = [("App.Auth", "认证域"), ("App.Billing", "计费域")];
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
            rendered.contains("# 核心包（注释须逐字保留）") && rendered.contains("# 计费域"),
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
    for (fqn, summary) in [("App.Auth", "认证"), ("App.Billing", "计费")] {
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

/// 正向（矩阵：`api` 封闭枚举位）：显式化缺省不是清空——插入键、无删键路径。
#[test]
fn 封闭枚举位显式化缺省不是清空() {
    let source = concat!("[element.\"App.Auth\"]\n", "kind = \"composite\"\n");

    let api_written = apply_element_spec(source, &api_spec("App.Auth", ApiStatus::Declared))
        .expect("显式化缺省应成功");
    assert_eq!(
        key_line(&api_written, "api"),
        Some("api = \"declared\""),
        "显式化缺省即插入该行：\n{api_written}"
    );
    assert_eq!(
        element_of(&api_written, "App.Auth").api,
        ApiStatus::Declared
    );

    let none_written = apply_element_spec(source, &api_spec("App.Auth", ApiStatus::None))
        .expect("写 api = none 应成功");
    assert_eq!(key_line(&none_written, "api"), Some("api = \"none\""));
    assert_eq!(element_of(&none_written, "App.Auth").api, ApiStatus::None);

    let closed = apply_element_spec(
        &api_written,
        &ElementSpec {
            fqn: "App.Auth".to_owned(),
            ..Default::default()
        },
    )
    .expect("封闭枚举位不动臂应成功");
    assert_eq!(closed, api_written, "封闭枚举位无清空臂：None 即不动");

    let strict =
        apply_element_spec(source, &api_spec("App.Auth", ApiStatus::None)).expect("设 none 应成功");
    let reverted = apply_element_spec(&strict, &api_spec("App.Auth", ApiStatus::Declared))
        .expect("改回 declared 应成功");
    assert_eq!(
        key_line(&reverted, "api"),
        Some("api = \"declared\""),
        "改回缺省后行仍在（幂等可逆）"
    );
}

/// 正向：新建元素按 `kind` / `api` / `entry` / `path` / `doc` / `summary` /
/// `metadata` 规范字段序整表写出，逐字段回读相符。
#[test]
fn 新建元素按规范字段序整表写出() {
    let source = concat!("# 核心包\n", "[element.\"App\"]\n", "kind = \"package\"\n");
    let mut metadata = BTreeMap::new();
    metadata.insert("owner".to_owned(), "core".to_owned());
    let spec = ElementSpec {
        fqn: "App.New".to_owned(),
        kind: Some(ElementKind::Module),
        api: Some(ApiStatus::Declared),
        entry: Some(Some("src/new/index.ts".to_owned())),
        path: Some(vec!["src/new".to_owned()]),
        doc: Some(Some("docs/new.md".to_owned())),
        summary: Some(Some("新模块".to_owned())),
        metadata: Some(metadata),
        relations: Vec::new(),
        file: None,
        create: false,
        expect: None,
    };
    let rendered = apply_element_spec(source, &spec).expect("新建应成功");
    let header = rendered
        .find("[element.\"App.New\"]")
        .expect("新增单层表头");
    assert!(header > 0, "新表追加在既有元素之后：\n{rendered}");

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
    assert_eq!(reread.api, ApiStatus::Declared);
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
        "api = \"declared\"\n",
    );
    let after_api = concat!(
        "[element.\"App.Auth\"]\n",
        "kind = \"composite\"\n",
        "summary = \"认证\"\n",
        "api = \"declared\"\n",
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

/// 边界：`apply_*` 不读 `file` 与 `expect`（两者是 plan 层旋钮）。
#[test]
fn apply不读file与expect() {
    let plain = summary_spec("App.Auth", "认证");
    let with_knobs = ElementSpec {
        file: Some("99-other.toml".to_owned()),
        expect: Some("sha256:错值".to_owned()),
        ..plain.clone()
    };
    assert_eq!(
        apply_element_spec(CORE_SOURCE, &plain).expect("plain 臂应成功"),
        apply_element_spec(CORE_SOURCE, &with_knobs).expect("带旋钮臂应成功"),
        "两臂产出逐字节相等（apply 不读落点与锁）"
    );
    assert_eq!(with_knobs.expect.as_deref(), Some("sha256:错值"));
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
        let rendered = apply_element_spec(CORE_SOURCE, &spec)
            .unwrap_or_else(|failure| panic!("特殊 FQN {fqn:?} 应可写回：{failure:?}"));
        assert_eq!(
            element_of(&rendered, &fqn).kind,
            ElementKind::Module,
            "读回 {fqn:?}"
        );
    }

    let spaced = concat!(
        "[element.\"App\"]\n",
        "  kind   =   \"package\"   # 缩进与行内注释\n",
        "\n",
        "\n",
        "[element.\"App.Billing\"]\n",
        "kind = \"module\"\n",
        "summary = \"计费\"\n",
    );
    let rendered =
        apply_element_spec(spaced, &summary_spec("App.Billing", "计费")).expect("改摘要应成功");
    assert!(
        rendered.contains("  kind   =   \"package\"   # 缩进与行内注释"),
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

    let mut large = String::new();
    for index in 0..500 {
        large.push_str(&format!(
            "[element.\"App.Mod{index:03}\"]\nkind = \"module\"\nsummary = \"旧\"\n\n"
        ));
    }
    let rendered = apply_element_spec(&large, &summary_spec("App.Mod250", "摘要"))
        .expect("规模面改摘要应成功");
    assert_eq!(changed_lines(&large, &rendered).len(), 1, "只有目标行变化");
    assert_eq!(
        element_of(&rendered, "App.Mod249").summary.as_deref(),
        Some("旧"),
        "邻行不变"
    );
}

// ---------------------------------------------------------------------------
// `apply_element_delete`
// ---------------------------------------------------------------------------

/// 正向：删中间元素 ⇒ 该表离场、其余元素逐字、表头计数随动下降。
#[test]
fn 删除叶元素其余逐字且计数随动() {
    let rendered = apply_element_delete(DELETE_SOURCE, &one("App.Auth")).expect("删除应成功");
    assert!(
        !rendered.contains("[element.\"App.Auth\"]"),
        "目标元素离场：\n{rendered}"
    );
    assert!(
        rendered.contains("[element.\"App\"]\nkind = \"package\""),
        "首元素逐字保留：\n{rendered}"
    );
    assert!(
        rendered.contains("[element.\"App.Billing\"]\nkind = \"module\""),
        "尾元素逐字保留：\n{rendered}"
    );
    assert_eq!(header_counts(&rendered), Some((2, 1)), "表头计数随动下降");
    let model = model_of(&rendered);
    assert_eq!(model.elements.len(), 2);
    assert_eq!(model.relations.len(), 1);
}

/// 异常（矩阵：空源 / 只有关系）⇒ `ElementTableMissing`。
#[test]
fn 无element表无从定位() {
    for source in ["", "[[relation]]\nfrom = \"A\"\nto = \"B\"\n"] {
        let failure = apply_element_delete(source, &one("A")).expect_err("无 element 表应 Err");
        assert_eq!(failure.kind, EditErrorKind::ElementTableMissing);
        assert!(
            failure.facts.contains("无从定位元素"),
            "facts 说明逻辑落点缺席：{}",
            failure.facts
        );
    }
}

/// 异常：元素缺席 ⇒ `ElementNotFound`，facts 列该文件现有元素。
#[test]
fn 元素缺席列出该文件现有元素() {
    let failure =
        apply_element_delete(CORE_SOURCE, &one("App.Missing")).expect_err("元素缺席应 Err");
    assert_eq!(failure.kind, EditErrorKind::ElementNotFound);
    for existing in ["App", "App.Billing", "App.Auth"] {
        assert!(
            failure.facts.contains(existing),
            "facts 附现有元素 {existing}：{}",
            failure.facts
        );
    }
    assert!(
        failure.facts.contains(" / "),
        "现有元素以 ` / ` 连接：{}",
        failure.facts
    );
}

/// 边界（矩阵：删 `App.A` / 删 `App` 两臂）：删除按完整 FQN 精确匹配，前缀近似不误删。
#[test]
fn 删除按完整fqn精确匹配() {
    let source = concat!(
        "[element.\"App\"]\n",
        "kind = \"package\"\n",
        "\n",
        "[element.\"App.AB\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[element.\"App.A\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[element.\"App.A.B\"]\n",
        "kind = \"module\"\n",
    );

    let rendered = apply_element_delete(source, &one("App.A")).expect("删 App.A 应成功");
    assert!(!rendered.contains("[element.\"App.A\"]"), "命中条离场");
    assert!(rendered.contains("[element.\"App.AB\"]"), "前缀近似不误删");
    assert!(rendered.contains("[element.\"App.A.B\"]"), "后代元素不误删");

    let rendered = apply_element_delete(source, &one("App")).expect("删 App 应成功");
    assert!(!rendered.contains("[element.\"App\"]"));
    assert!(
        rendered.contains("[element.\"App.A.B\"]"),
        "删祖先不连带后代"
    );
}

/// 边界（矩阵：唯一元素 / emoji / 超长 FQN）：删净后产出仍可解析。
#[test]
fn 删净唯一元素仍可解析() {
    let long = "X".repeat(1200);
    let cases = [
        (
            "App".to_owned(),
            "[element.\"App\"]\nkind = \"package\"\n".to_owned(),
        ),
        (
            "App.🚀Auth".to_owned(),
            "[element.\"App.🚀Auth\"]\nkind = \"module\"\n".to_owned(),
        ),
        (
            long.clone(),
            format!("[element.\"{long}\"]\nkind = \"module\"\n"),
        ),
    ];
    for (fqn, source) in cases {
        let rendered = apply_element_delete(&source, &one(&fqn))
            .unwrap_or_else(|failure| panic!("删除 {fqn:?} 应成功：{failure:?}"));
        assert_eq!(model_of(&rendered).elements.len(), 0, "元素数 0 且可解析");
    }
}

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
    assert_eq!(model.relations.len(), 3, "条数不变");
    assert_eq!(
        relation_of(&model, "A", "B").description.as_deref(),
        Some("新说明")
    );
    assert_eq!(
        relation_of(&model, "B", "C").description,
        None,
        "其余条目不动"
    );
    assert!(
        rendered.contains("[[relation]]\nfrom = \"B\"\nto = \"C\"\n"),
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
    assert_eq!(model.relations.len(), 4, "追加一条");
    assert_eq!(
        relation_of(&model, "A", "A").description.as_deref(),
        Some("自述")
    );
    assert_eq!(
        rendered.matches("[[relation]]").count(),
        4,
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
        block_start < rendered.find("from = \"B\"").expect("B 组在案"),
        "新条目并回 A 组组尾而非条目数组尾：\n{rendered}"
    );

    let zero_relation = concat!(
        "[element.\"A\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[element.\"B\"]\n",
        "kind = \"module\"\n",
    );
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
    assert_eq!(model.relations.len(), 3);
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
         [element.\"{long}\"]\nkind = \"module\"\n\n\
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
    let rendered = apply_relation_delete(RELATIONS_SOURCE, "B", "C").expect("删除应成功");
    let model = model_of(&rendered);
    assert_eq!(model.relations.len(), 2, "关系回读条数 −1");
    assert!(
        !model
            .relations
            .iter()
            .any(|relation| relation.from == "B" && relation.to == "C"),
        "命中条离场"
    );
    assert_eq!(model.elements.len(), 3, "元素逐字保留");
    assert!(
        rendered.contains("[element.\"C\"]\nkind = \"module\""),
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
    for pair in ["A → B", "B → C", "A → C"] {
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
        "[element.\"B\"]\n",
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
    assert_eq!(model.relations.len(), 2);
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
            .any(|relation| relation.from == "B" && relation.to == "C"),
        "同 to 的另一条保留"
    );
    assert_eq!(model.relations.len(), 2);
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
    assert_eq!(model_of(&rendered).relations.len(), 2, "只删该条");
}

/// 边界（矩阵：既有 / 新增 / 删除三臂）：重解析的关系条数分别不变 / +1 / −1——
/// 「更新而非追加副本」与「只删一条」的结构性判据（不符即 `ReadBackMismatch`）。
#[test]
fn 关系回读条数三臂各成立() {
    let base = concat!(
        "# 01 · 核心（3 元素 / 2 关系）\n",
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
        "[element.\"B\"]\n",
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
    assert_eq!(plan.write.file, auth_path, "定位到声明所在文件的绝对路径");
    assert!(
        plan.write.content.contains("summary = \"认证域\""),
        "待落盘全文含新摘要：\n{}",
        plan.write.content
    );
    assert!(
        plan.write.hash.starts_with("sha256:"),
        "hash 形态：{}",
        plan.write.hash
    );
    assert_eq!(temp.snapshot(), before, "plan 零写盘");
}

/// 正向：主题元素缺席 + 显式 `file`（目标文件尚不存在）⇒ 可落新文件且不落盘。
#[test]
fn 新建可落新文件且不落盘() {
    let temp = TempDir::new("plan-new-file");
    temp.write_model("01-core.toml", "[element.\"App\"]\nkind = \"package\"\n");
    let spec = ElementSpec {
        fqn: "App.New".to_owned(),
        kind: Some(ElementKind::Module),
        file: Some("07-new.toml".to_owned()),
        create: true,
        ..Default::default()
    };
    let plan = plan_element_upsert(temp.root(), &spec).expect("新建应成功");
    assert_eq!(
        plan.write.file,
        archi_graph_model_dir(temp.root()).join("07-new.toml"),
        "落点为模型声明目录下该文件"
    );
    assert!(
        plan.write.content.contains("[element.\"App.New\"]"),
        "待落盘全文含新表：\n{}",
        plan.write.content
    );
    assert!(!plan.write.file.exists(), "plan 零写盘（新文件仍不存在）");
}

/// 正向（组合：plan → apply → drift::file_hash_of / file_hash）：写后哈希可作下一次
/// `expect`。
#[test]
fn 写后哈希可作下一次expect() {
    let temp = TempDir::new("hash-chain");
    temp.write_model("01-core.toml", "[element.\"App\"]\nkind = \"package\"\n");
    let plan = plan_element_upsert(temp.root(), &summary_spec("App", "摘要")).expect("计划应成功");
    assert_eq!(
        plan.write.hash,
        file_hash_of(&plan.write.file, &plan.write.content),
        "hash 为写后内容哈希"
    );

    fs::write(&plan.write.file, &plan.write.content).expect("模拟壳层落盘");
    assert_eq!(
        plan.write.hash,
        file_hash(&plan.write.file),
        "落盘后 file_hash 逐字相等"
    );

    let next = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App".to_owned(),
            summary: Some(Some("摘要2".to_owned())),
            expect: Some(plan.write.hash.clone()),
            ..Default::default()
        },
    )
    .expect("写后哈希作 expect 应 Ok");
    assert!(next.write.content.contains("summary = \"摘要2\""));
}

/// 异常：既有元素给不同 `file` ⇒ `TargetInvalid`（迁文件属独立语义）。
#[test]
fn 既有元素不接受改落点() {
    let temp = TempDir::new("plan-move");
    temp.write_model("01-core.toml", "[element.\"App\"]\nkind = \"package\"\n");
    let spec = ElementSpec {
        fqn: "App".to_owned(),
        summary: Some(Some("摘要".to_owned())),
        file: Some("02-other.toml".to_owned()),
        ..Default::default()
    };
    let failure = plan_element_upsert(temp.root(), &spec).expect_err("改落点应拒");
    assert_eq!(failure.kind, EditErrorKind::TargetInvalid);
    assert!(
        failure.facts.contains("01-core.toml")
            && failure.facts.contains("02-other.toml")
            && failure.facts.contains("迁文件属独立语义"),
        "facts 点名现声明文件与给定值：{}",
        failure.facts
    );
}

/// 正向 + 异常（矩阵：5 臂）：落点四情形各点名成因。
#[test]
fn 落点四情形各点名成因() {
    let temp = TempDir::new("plan-target-arms");
    temp.write_model(
        "01-core.toml",
        "[element.\"App\"]
kind = \"package\"
",
    );

    let landed = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App.New".to_owned(),
            kind: Some(ElementKind::Module),
            ..Default::default()
        },
    )
    .expect("省略 file 落父元素文件");
    assert_eq!(
        landed.write.file,
        temp.root()
            .join(".dev-team/architecture/graph/model/01-core.toml"),
        "新建省略 file ⇒ 落父元素声明文件"
    );

    let failure = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "Store".to_owned(),
            kind: Some(ElementKind::Package),
            ..Default::default()
        },
    )
    .expect_err("单段 FQN 省略 file 应拒");
    assert_eq!(failure.kind, EditErrorKind::TargetInvalid);
    assert!(
        failure.facts.contains("单段 FQN"),
        "facts 点名需给 file：{}",
        failure.facts
    );

    for file in ["a/b.toml", "/abs.toml", "x.json"] {
        let failure = plan_element_upsert(
            temp.root(),
            &ElementSpec {
                fqn: "App.New".to_owned(),
                kind: Some(ElementKind::Module),
                file: Some(file.to_owned()),
                ..Default::default()
            },
        )
        .expect_err("非模型声明目录一级应拒");
        assert_eq!(failure.kind, EditErrorKind::TargetInvalid);
        assert!(
            failure.facts.contains("不在模型声明目录一级"),
            "{file} 的 facts：{}",
            failure.facts
        );
    }

    let bare = TempDir::new("plan-target-bare");
    let landed = plan_element_upsert(
        bare.root(),
        &ElementSpec {
            fqn: "App".to_owned(),
            kind: Some(ElementKind::Package),
            file: Some("01-x.toml".to_owned()),
            create: true,
            ..Default::default()
        },
    )
    .expect("模型声明目录缺席 + create = true ⇒ 冷启动放行");
    assert!(landed.created, "目录缺席 ⇒ 首个元素是新建");
    assert_eq!(
        landed.changed,
        vec!["kind".to_owned()],
        "changed 覆盖给予的字段"
    );
    for field in &landed.changed {
        assert!(
            ["kind", "api", "entry", "path", "doc", "summary", "metadata"]
                .contains(&field.as_str()),
            "changed 是参数面字段名子集：{field}"
        );
    }
    assert_eq!(
        landed.write.file,
        bare.root()
            .join(".dev-team/architecture/graph/model/01-x.toml"),
        "落点是模型声明目录一级的显式 file"
    );
    assert_eq!(
        landed.write.content.lines().next(),
        Some("# 01-x（1 元素 / 0 关系）"),
        "首行为表头（stem 去 .toml + 写后重解析计数）：{}",
        landed.write.content
    );
    assert!(
        (landed.write.content.contains("[element.App]")
            || landed.write.content.contains("[element.\"App\"]"))
            && landed.write.content.contains("kind = \"package\""),
        "新元素表与 kind 逐字在文本内：{}",
        landed.write.content
    );
    assert!(
        landed.write.hash.starts_with("sha256:"),
        "写后内容哈希为 sha256: 形态：{}",
        landed.write.hash
    );
    assert!(
        !bare
            .root()
            .join(".dev-team/architecture/graph/model")
            .exists(),
        "plan 层零文件系统写（目录建出归写盘消费面）"
    );
    assert!(
        !landed.write.file.exists(),
        "目标文件未被建出（plan 层零写盘）"
    );
}

/// 异常（矩阵：create 两形态）：模型声明目录缺席 + 单段 FQN + 显式 `file`，而
/// `create` 省略（缺省 `false`）或显式 `false` ⇒ 一律 `Err` `TargetInvalid`、零文本产出、
/// 零落盘（delta 场景「模型声明目录缺席按 create 分叉」的拒半）。
#[test]
fn 目录缺席缺省create两形态均拒且零落盘() {
    for explicit in [None, Some(false)] {
        let bare = TempDir::new("plan-target-bare-no-create");
        let before = bare.snapshot();
        let failure = plan_element_upsert(
            bare.root(),
            &ElementSpec {
                fqn: "App".to_owned(),
                kind: Some(ElementKind::Package),
                file: Some("01-x.toml".to_owned()),
                create: explicit.unwrap_or(false),
                ..Default::default()
            },
        )
        .expect_err("模型声明目录缺席且未给 create ⇒ 拒");
        assert_eq!(
            failure.kind,
            EditErrorKind::TargetInvalid,
            "create = {explicit:?} 仍判落点非法"
        );
        assert_eq!(failure.kind.criterion(), "落点非法", "判据句零改动");
        assert!(
            failure.facts.contains("不存在")
                && failure.facts.contains("create = true")
                && failure.facts.contains("自动建出模型声明目录"),
            "facts 点名目录缺席并指路 create = true：{}",
            failure.facts
        );
        assert!(
            !failure.facts.contains("不代建目录"),
            "旧串「不代建目录」绝迹：{}",
            failure.facts
        );
        assert!(
            !archi_graph_model_dir(bare.root()).exists(),
            "拒时零落盘（目录未被建出）"
        );
        assert_eq!(bare.snapshot(), before, "拒时零文件系统写");
    }
}

/// 异常（矩阵：多段无父 / 单段省略 file）：模型声明目录缺席 + `create = true` 时
/// 既有两道前置判据不变——多段 FQN 无父报 `ParentMissing`（父判据先于落点判据）、
/// 单段 FQN 省略 `file` 报 `TargetInvalid`；两例目录均未被建出。
#[test]
fn 目录缺席create为真仍守父与file前置() {
    let bare = TempDir::new("plan-target-bare-precheck");

    let failure = plan_element_upsert(
        bare.root(),
        &ElementSpec {
            fqn: "App.Core".to_owned(),
            kind: Some(ElementKind::Module),
            file: Some("01-x.toml".to_owned()),
            create: true,
            ..Default::default()
        },
    )
    .expect_err("多段 FQN 无父 ⇒ ParentMissing（不先报目录缺席）");
    assert_eq!(failure.kind, EditErrorKind::ParentMissing);
    assert!(
        failure.facts.contains("App") && failure.facts.contains("祖先须显式声明"),
        "facts 点名父 FQN 并指路先声明父：{}",
        failure.facts
    );
    assert!(
        !archi_graph_model_dir(bare.root()).exists(),
        "父判据先于落点判据 ⇒ 目录未被建出"
    );

    let failure = plan_element_upsert(
        bare.root(),
        &ElementSpec {
            fqn: "App".to_owned(),
            kind: Some(ElementKind::Package),
            file: None,
            create: true,
            ..Default::default()
        },
    )
    .expect_err("单段 FQN 省略 file ⇒ TargetInvalid");
    assert_eq!(failure.kind, EditErrorKind::TargetInvalid);
    assert!(
        failure.facts.contains("单段 FQN") && failure.facts.contains("必须给出 file"),
        "facts 逐字点名需给 file：{}",
        failure.facts
    );
    assert!(
        !archi_graph_model_dir(bare.root()).exists(),
        "create = true 不放行单段 FQN 省略 file ⇒ 目录未被建出"
    );
}

/// 异常（表驱动 · 5 形态）：非一级 `file` 的判据先于目录缺席判据，两入口逐字同句
/// （`check_target` 与 `plan_element_upsert` 各调一次），五形态一律零落盘。
#[test]
fn 目录缺席非一级file五形态先拒() {
    let bare = TempDir::new("plan-target-bare-bad-file");
    let empty_model = Model::empty();
    for file in ["a/b.toml", "/abs.toml", "x.json", "../x.toml", ""] {
        let failure = check_target(bare.root(), "App", Some(file), true, None, &empty_model)
            .expect_err("非模型声明目录一级应拒（判据先于目录缺席）");
        assert_eq!(failure.kind, EditErrorKind::TargetInvalid, "{file:?} 判据");
        assert!(
            failure.facts.contains("不在模型声明目录一级"),
            "{file:?} 的 facts 逐字不变：{}",
            failure.facts
        );

        let failure = plan_element_upsert(
            bare.root(),
            &ElementSpec {
                fqn: "App".to_owned(),
                kind: Some(ElementKind::Package),
                file: Some(file.to_owned()),
                create: true,
                ..Default::default()
            },
        )
        .expect_err("非模型声明目录一级应拒（判据先于目录缺席）");
        assert_eq!(failure.kind, EditErrorKind::TargetInvalid, "{file:?} 判据");
        assert!(
            failure.facts.contains("不在模型声明目录一级"),
            "{file:?} 的 facts 逐字不变：{}",
            failure.facts
        );
        assert!(
            !archi_graph_model_dir(bare.root()).exists(),
            "{file:?} 拒时零落盘（目录未被建出）"
        );
    }
}

/// 异常（矩阵：父缺席 / 单段跳过）：新建查直接父元素，单段 FQN 跳过父判据。
#[test]
fn 新建查直接父且单段跳过() {
    let temp = TempDir::new("plan-parent");
    temp.write_model("01-core.toml", "[element.\"App\"]\nkind = \"package\"\n");

    let failure = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App.A.B".to_owned(),
            kind: Some(ElementKind::Module),
            file: Some("02-more.toml".to_owned()),
            ..Default::default()
        },
    )
    .expect_err("父缺席应拒");
    assert_eq!(failure.kind, EditErrorKind::ParentMissing);
    assert!(
        failure.facts.contains("App.A") && failure.facts.contains("祖先须显式声明"),
        "facts 点名父 FQN：{}",
        failure.facts
    );

    let plan = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "Store".to_owned(),
            kind: Some(ElementKind::Package),
            file: Some("02-more.toml".to_owned()),
            create: true,
            ..Default::default()
        },
    )
    .expect("单段 FQN 跳过父判据");
    assert!(
        model_of(&plan.write.content).element("Store").is_some(),
        "新表写回该文件：
{}",
        plan.write.content
    );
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
            file: Some("07-new.toml".to_owned()),
            create: true,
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
    assert!(plan.write.content.contains("summary = \"摘要\""));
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
            file: Some("a/b.toml".to_owned()),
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
            file: Some("02-other.toml".to_owned()),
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
    let dir = archi_graph_model_dir(temp.root());
    fs::create_dir_all(dir.join("02-dir.toml")).expect("建同名目录（读不出的目标文件）");

    let failure = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App".to_owned(),
            kind: Some(ElementKind::Package),
            file: Some("02-dir.toml".to_owned()),
            create: true,
            ..Default::default()
        },
    )
    .expect_err("读源失败应 Err");
    assert_eq!(failure.kind, EditErrorKind::SourceReadFailed);
    assert!(
        failure.facts.contains("02-dir.toml"),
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

/// 边界：空白 / 不存在的 `root` 在未给 `create` 时一律 `Err` 不 panic（模型声明目录缺席
/// 判据）；空模型目录 + 单段 FQN 新建 ⇒ `Ok`；既有 emoji 元素 ⇒ `Ok`。
#[test]
fn 空白与不存在root均err() {
    let spec = ElementSpec {
        fqn: "App".to_owned(),
        kind: Some(ElementKind::Package),
        file: Some("01-core.toml".to_owned()),
        create: true,
        ..Default::default()
    };
    let no_create = ElementSpec {
        create: false,
        ..spec.clone()
    };
    assert!(
        plan_element_upsert(Path::new(""), &no_create).is_err(),
        "空白 root 应 Err"
    );
    assert!(
        plan_element_upsert(Path::new("/nonexistent/archi/root"), &no_create).is_err(),
        "不存在 root 应 Err"
    );
    assert!(
        plan_element_delete(Path::new(""), "App", false, None).is_err(),
        "删除面空白 root 应 Err"
    );

    let empty = TempDir::new("plan-empty-models");
    fs::create_dir_all(archi_graph_model_dir(empty.root())).expect("建空模型目录");
    let plan = plan_element_upsert(empty.root(), &spec).expect("空模型目录 + 单段 FQN 应 Ok");
    assert!(
        model_of(&plan.write.content).element("App").is_some(),
        "空模型目录下新建成功：
{}",
        plan.write.content
    );

    let emoji = TempDir::new("plan-emoji");
    emoji.write_model(
        "01-core.toml",
        "[element.\"App.🚀Auth\"]\nkind = \"module\"\n",
    );
    let plan = plan_element_upsert(emoji.root(), &summary_spec("App.🚀Auth", "摘要"))
        .expect("既有 emoji 元素应 Ok");
    assert!(plan.write.content.contains("summary = \"摘要\""));
}

/// 异常（矩阵：4 入口）：结构诊断前置——四个 `plan_*` 全 `Err(ModelHasDiagnostics)`。
#[test]
fn 结构错模型四拒() {
    let temp = TempDir::new("plan-diagnostics");
    temp.write_model("01-bad.toml", DIAGNOSTIC_SOURCE);

    let failures = [
        plan_element_upsert(temp.root(), &summary_spec("App", "摘要"))
            .expect_err("元素 upsert 应拒"),
        plan_element_delete(temp.root(), "App", false, None).expect_err("元素删除应拒"),
        plan_relation_upsert(temp.root(), "App", "App", None, None, None, None)
            .expect_err("关系 upsert 应拒"),
        plan_relation_delete(temp.root(), "App", "App", None).expect_err("关系删除应拒"),
    ];
    for failure in &failures {
        assert_eq!(failure.kind, EditErrorKind::ModelHasDiagnostics);
        assert_eq!(
            failure.kind.criterion(),
            "模型存在结构诊断，拒绝写回",
            "判据句操作中立"
        );
        assert!(
            failure.facts.contains("invalidValue"),
            "facts 含诊断种类：{}",
            failure.facts
        );
        assert!(
            failure.facts.contains("先修好模型"),
            "facts 给出路：{}",
            failure.facts
        );
    }
}

// ---------------------------------------------------------------------------
// `plan_element_delete`
// ---------------------------------------------------------------------------

/// 正向：无从属叶元素 ⇒ `Ok`，content 不含该元素、其余逐字、表头计数下降、hash 自洽。
#[test]
fn 删除叶元素成功且计数随动() {
    let temp = TempDir::new("plan-delete-leaf");
    temp.write_model("01-core.toml", DELETE_SOURCE);
    let plan = plan_element_delete(temp.root(), "App.Auth", false, None).expect("叶元素删除应 Ok");
    assert!(
        !plan.write.content.contains("[element.\"App.Auth\"]"),
        "目标元素离场：\n{}",
        plan.write.content
    );
    assert!(
        plan.write
            .content
            .contains("[element.\"App.Billing\"]\nkind = \"module\""),
        "其余元素逐字保留"
    );
    assert_eq!(
        header_counts(&plan.write.content),
        Some((2, 1)),
        "表头计数随动下降"
    );
    assert_eq!(
        plan.write.hash,
        file_hash_of(&plan.write.file, &plan.write.content),
        "hash 与 content 自洽"
    );
}

/// 异常：元素有已声明的直接子元素 ⇒ `DeleteHasChildren`，facts 列出子元素 FQN。
#[test]
fn 有子元素拒绝删除() {
    let temp = TempDir::new("plan-delete-children");
    temp.write_model(
        "01-core.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"composite\"\n",
            "\n",
            "[element.\"App.Auth.Token\"]\n",
            "kind = \"module\"\n",
        ),
    );
    let failure = plan_element_delete(temp.root(), "App", false, None).expect_err("有子元素应拒");
    assert_eq!(failure.kind, EditErrorKind::DeleteHasChildren);
    assert!(
        failure.facts.contains("App.Auth"),
        "facts 点名列出子元素：{}",
        failure.facts
    );
}

/// 异常：元素仍被出边引用 ⇒ `DeleteHasRelations`，facts 点名关系对。
#[test]
fn 出边引用拒绝删除() {
    let temp = TempDir::new("plan-delete-out-edge");
    temp.write_model("01-core.toml", TWO_ELEMENTS_SOURCE);
    let failure = plan_element_delete(temp.root(), "A", false, None).expect_err("出边引用应拒");
    assert_eq!(failure.kind, EditErrorKind::DeleteHasRelations);
    assert!(
        failure.facts.contains("A → B"),
        "facts 点名关系对：{}",
        failure.facts
    );
}

/// 异常：元素仍被入边引用 ⇒ `DeleteHasRelations`（出 / 入两臂同源）。
#[test]
fn 入边引用拒绝删除() {
    let temp = TempDir::new("plan-delete-in-edge");
    temp.write_model("01-core.toml", TWO_ELEMENTS_SOURCE);
    let failure = plan_element_delete(temp.root(), "B", false, None).expect_err("入边引用应拒");
    assert_eq!(failure.kind, EditErrorKind::DeleteHasRelations);
    assert!(
        failure.facts.contains("A → B"),
        "facts 点名关系对：{}",
        failure.facts
    );
}

/// 异常：元素缺席 ⇒ `ElementNotFound`，facts 为「`{fqn}（模型共 N 个元素）`」。
#[test]
fn 模型面缺席报元素总数() {
    let temp = TempDir::new("plan-delete-absent");
    temp.write_model("01-core.toml", TWO_ELEMENTS_SOURCE);
    let failure =
        plan_element_delete(temp.root(), "App.Missing", false, None).expect_err("元素缺席应拒");
    assert_eq!(failure.kind, EditErrorKind::ElementNotFound);
    assert!(
        failure.facts.contains("App.Missing（模型共 2 个元素）"),
        "facts 为模型面形态：{}",
        failure.facts
    );
}

/// 异常：删除面同样受乐观锁保护（零文本产出）。
#[test]
fn 删除面同样受乐观锁保护() {
    let temp = TempDir::new("plan-delete-expect");
    temp.write_model("01-core.toml", DELETE_SOURCE);
    let failure = plan_element_delete(temp.root(), "App.Auth", false, Some("sha256:错值"))
        .expect_err("expect 不匹配应拒");
    assert_eq!(failure.kind, EditErrorKind::ExpectMismatch);
    assert!(
        failure.facts.contains("期望 sha256:错值"),
        "{}",
        failure.facts
    );
}

/// 边界（矩阵：2 形态）：删除判据次序固定——结构诊断先于一切，子元素先于关系。
#[test]
fn 删除判据次序固定() {
    let diagnostic = TempDir::new("plan-delete-order-diagnostic");
    diagnostic.write_model(
        "01-bad.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "path = [\"a\", \"b\"]\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"composite\"\n",
        ),
    );
    let failure =
        plan_element_delete(diagnostic.root(), "App", false, None).expect_err("结构诊断先行");
    assert_eq!(failure.kind, EditErrorKind::ModelHasDiagnostics);

    let both = TempDir::new("plan-delete-order-both");
    both.write_model(
        "01-core.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"composite\"\n",
            "\n",
            "[element.\"Other\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"Other\"\n",
            "to = \"App\"\n",
        ),
    );
    let failure = plan_element_delete(both.root(), "App", false, None).expect_err("子元素判据先");
    assert_eq!(failure.kind, EditErrorKind::DeleteHasChildren);
}

/// 边界：删除模型唯一元素 ⇒ `Ok`、回读元素数 0；其余文件字节零变化。
#[test]
fn 删除唯一元素后模型可解析() {
    let temp = TempDir::new("plan-delete-only");
    temp.write_model("01-only.toml", "[element.\"App\"]\nkind = \"package\"\n");
    let keep = temp.write_model("02-note.toml", "# 本文件暂无声明\n");
    let keep_before = fs::read(&keep).expect("读旁文件");

    let plan = plan_element_delete(temp.root(), "App", false, None).expect("删唯一元素应 Ok");
    assert_eq!(
        model_of(&plan.write.content).elements.len(),
        0,
        "回读元素数 0"
    );
    assert_eq!(
        fs::read(&keep).expect("读旁文件"),
        keep_before,
        "其余文件零变化"
    );
}

// ---------------------------------------------------------------------------
// `plan_relation_upsert` / `plan_relation_delete`
// ---------------------------------------------------------------------------

/// 正向：跨文件模型新增关系 ⇒ 落点 = `from` 元素声明文件，落盘后该关系的 `file` 命中它。
#[test]
fn 新关系落from元素所在文件() {
    let temp = TempDir::new("plan-relation-target");
    let core = temp.write_model("01-core.toml", "[element.\"App\"]\nkind = \"package\"\n");
    let auth = temp.write_model(
        "02-auth.toml",
        concat!(
            "[element.\"App.Auth\"]\n",
            "kind = \"composite\"\n",
            "\n",
            "[element.\"App.Token\"]\n",
            "kind = \"module\"\n",
        ),
    );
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
    assert_eq!(plan.write.file, auth, "落点 = from 元素声明文件");
    fs::write(&plan.write.file, &plan.write.content).expect("模拟壳层落盘");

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
        relation.file, ".dev-team/architecture/graph/model/02-auth.toml",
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
    temp.write_model("01-core.toml", RELATION_PLAN_SOURCE);
    let plan = plan_relation_upsert(temp.root(), "A", "B", Some(Some("新")), None, None, None)
        .expect("更新应 Ok");
    let model = model_of(&plan.write.content);
    assert_eq!(model.relations.len(), 2, "条数不变");
    assert_eq!(
        relation_of(&model, "A", "B").description.as_deref(),
        Some("新")
    );
}

/// 正向（组合：`relation_hits` 的 `file` → `apply_relation_upsert`）：`from` 元素声明在
/// `01-app.toml`、`(from, to)` 声明在 `06-frontend.toml`（`from` 元素文件 ≠ 关系文件）⇒
/// 落点 = 关系的声明文件，只改该条 `desc`，`from` 元素文件零变化、回读条数不变。
#[test]
fn 既有关系声明于非from文件时原地更新() {
    let temp = TempDir::new("plan-relation-split-upsert");
    let app = temp.write_model("01-app.toml", SPLIT_FROM_SOURCE);
    let frontend = temp.write_model("06-frontend.toml", SPLIT_RELATION_SOURCE);
    let app_before = fs::read(&app).expect("读 01-app");

    let plan = plan_relation_upsert(
        temp.root(),
        "Desktop",
        "Desktop.Components.Ui",
        Some(Some("新说明")),
        None,
        None,
        None,
    )
    .expect("既有关系更新应 Ok");

    assert_eq!(
        plan.write.file, frontend,
        "落点 = 关系声明文件（不是 from 元素文件）"
    );
    assert_eq!(
        plan.write.content,
        SPLIT_RELATION_SOURCE.replace("旧说明", "新说明"),
        "只改该条 desc，其余逐字"
    );
    assert_eq!(
        fs::read(&app).expect("读 01-app"),
        app_before,
        "from 元素文件零变化"
    );

    let model = model_of(&plan.write.content);
    assert_eq!(
        model.relations.len(),
        2,
        "回读关系条数不变（更新而非追加副本）"
    );
    assert_eq!(
        relation_of(&model, "Desktop", "Desktop.Components.Ui")
            .description
            .as_deref(),
        Some("新说明")
    );

    fs::write(&plan.write.file, &plan.write.content).expect("模拟壳层落盘");
    let outcome = parse::parse_dir(temp.root());
    assert!(
        outcome.diagnostics.is_empty(),
        "落盘后零诊断：{:?}",
        outcome.diagnostics
    );
    let relation = relation_of(&outcome.model, "Desktop", "Desktop.Components.Ui");
    assert!(
        relation.file.ends_with("06-frontend.toml"),
        "modelFile 仍是关系声明文件：{}",
        relation.file
    );
}

/// 异常（矩阵：3 形态）：端点缺席点名缺失端。
#[test]
fn 端点缺席点名缺失端() {
    let temp = TempDir::new("plan-relation-endpoints");
    temp.write_model("01-core.toml", TWO_ELEMENTS_SOURCE);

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
    temp.write_model("01-core.toml", TWO_ELEMENTS_SOURCE);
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
    temp.write_model("01-core.toml", TWO_ELEMENTS_SOURCE);

    let plan = plan_relation_upsert(temp.root(), "B", "A", None, None, None, None)
        .expect("零关系文件新建数组应 Ok");
    assert!(
        plan.write.content.contains("[[relation]]"),
        "新建条目数组：\n{}",
        plan.write.content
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
        !plan.write.content.contains("apis"),
        "apis 键不落盘（零空数组）：\n{}",
        plan.write.content
    );
}

/// 正向：在场关系删除 ⇒ 回读关系数 −1、表头计数随动、其余条目逐字。
#[test]
fn 关系删除成功计数随动() {
    let temp = TempDir::new("plan-relation-delete");
    temp.write_model("01-core.toml", RELATION_PLAN_SOURCE);
    let plan = plan_relation_delete(temp.root(), "A", "B", None).expect("删除应 Ok");
    let model = model_of(&plan.write.content);
    assert_eq!(model.relations.len(), 1, "关系数 −1");
    assert!(
        model
            .relations
            .iter()
            .any(|relation| relation.from == "B" && relation.to == "A"),
        "其余条目逐字保留"
    );
    assert_eq!(
        header_counts(&plan.write.content),
        Some((2, 1)),
        "表头计数随动"
    );
}

/// 异常（矩阵：2 形态）：关系缺席 ⇒ `RelationNotFound`；端点缺席先于关系缺席。
#[test]
fn 关系删除的双前置() {
    let temp = TempDir::new("plan-relation-delete-pre");
    temp.write_model("01-core.toml", TWO_ELEMENTS_SOURCE);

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
    temp.write_model("01-app.toml", DUPLICATED_APP_SOURCE);
    temp.write_model("06-frontend.toml", DUPLICATED_FRONTEND_SOURCE);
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
        for file in ["01-app.toml", "06-frontend.toml"] {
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
    let app = single.write_model("01-app.toml", DUPLICATED_APP_SOURCE);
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
    assert_eq!(plan.write.file, app, "走落点规则（= 关系声明文件）");
    assert_eq!(
        relation_of(&model_of(&plan.write.content), "A", "B")
            .description
            .as_deref(),
        Some("唯一")
    );
}

/// 边界（矩阵：2 形态）：删除落在**关系声明文件**（可以不是 `from` 元素文件），表头
/// 计数随动、其余条目逐字；对照臂——关系声明在 `from` 元素文件内时落点仍是该文件。
#[test]
fn 既有关系声明于非from文件时删除落声明文件() {
    let temp = TempDir::new("plan-relation-split-delete");
    let app = temp.write_model("01-app.toml", SPLIT_FROM_SOURCE);
    let frontend = temp.write_model("06-frontend.toml", SPLIT_RELATION_SOURCE);
    let app_before = fs::read(&app).expect("读 01-app");

    let plan = plan_relation_delete(temp.root(), "Desktop", "Desktop.Components.Ui", None)
        .expect("既有关系删除应 Ok");
    assert_eq!(plan.write.file, frontend, "落点 = 关系声明文件");
    assert_eq!(
        fs::read(&app).expect("读 01-app"),
        app_before,
        "from 元素文件零变化"
    );

    let model = model_of(&plan.write.content);
    assert_eq!(model.relations.len(), 1, "关系数 −1");
    assert!(
        !model
            .relations
            .iter()
            .any(|relation| relation.from == "Desktop" && relation.to == "Desktop.Components.Ui"),
        "命中条目离场"
    );
    assert!(
        model
            .relations
            .iter()
            .any(|relation| relation.from == "Desktop" && relation.to == "Desktop.Components"),
        "其余条目逐字保留"
    );
    assert_eq!(
        header_counts(&plan.write.content),
        Some((2, 1)),
        "表头计数随动"
    );
    assert!(
        model.element("Desktop.Components.Ui").is_some(),
        "元素表零改动"
    );

    let local = TempDir::new("plan-relation-same-file-delete");
    let core = local.write_model("01-core.toml", RELATION_PLAN_SOURCE);
    let plan = plan_relation_delete(local.root(), "A", "B", None).expect("同文件删除应 Ok");
    assert_eq!(
        plan.write.file, core,
        "落点 = 声明文件（与 from 元素同文件）"
    );
    assert_eq!(model_of(&plan.write.content).relations.len(), 1);
}

/// 边界（矩阵：4 形态）：关系身份键 = `from` / `to` **双等**（与 `diff::model_diff` /
/// `relation::relation_detail` 同口径），各命中条目携带其声明文件。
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
    assert!(spec.file.is_none());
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

/// 正向：表头两个数字按重解析结果回填，括号外整行逐字（含全角 `）` 与人工标题）。
#[test]
fn 表头两数按重解析回填() {
    let source = concat!(
        "# 01 · 核心（9 元素 / 10 关系）\n",
        "[element.\"App\"]\n",
        "kind = \"package\"\n",
    );
    let backfilled = backfill_header_counts(source, 8, 10);
    assert_eq!(
        backfilled.lines().next().expect("首行"),
        "# 01 · 核心（8 元素 / 10 关系）",
        "括号外整行逐字"
    );
    assert!(
        backfilled.ends_with("[element.\"App\"]\nkind = \"package\"\n"),
        "正文零改动：\n{backfilled}"
    );
}

/// 边界（回归臂）：表头被回填后，首部注释块之后的正文**逐字保留**——回填的拼接域是整份
/// 渲染文本，只收窄到首部块会把 `[element."…"]` / `[[relation]]` 全部截掉且自证仍是零诊断。
#[test]
fn 回填只替换两段数字且正文逐字保留() {
    let source = concat!(
        "# 06 · frontend（9 元素 / 10 关系）\n",
        "\n",
        "[element.\"Desktop.Components\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[element.\"Desktop.Components.Ui\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[[relation]]\n",
        "from = \"Desktop\"\n",
        "to = \"Desktop.Components.Ui\"\n",
    );
    let before = model_of(source);
    let backfilled = backfill_header_counts(source, before.elements.len(), before.relations.len());

    assert_eq!(
        backfilled,
        source.replace("（9 元素 / 10 关系）", "（2 元素 / 1 关系）"),
        "只替换两段数字"
    );
    assert_eq!(
        changed_lines(source, &backfilled),
        vec![0],
        "按行 diff 恰首行"
    );

    let body = |text: &str| text[text.find('[').expect("首部块之后有正文")..].to_owned();
    assert_eq!(body(&backfilled), body(source), "正文逐字保留（不截断）");

    let after = model_of(&backfilled);
    let fqns = |model: &Model| {
        model
            .elements
            .iter()
            .map(|element| element.fqn.clone())
            .collect::<Vec<String>>()
    };
    assert_eq!(fqns(&after), fqns(&before), "元素集合与改前相同");
    assert_eq!(
        after.relations.len(),
        before.relations.len(),
        "关系集合与改前相同"
    );
    assert_eq!(
        after.relations[0].to, "Desktop.Components.Ui",
        "关系条目逐字保留"
    );
}

/// 正向：计数准确 ⇒ 原样返回（与输入逐字节相等）。
#[test]
fn 计数准确即零差异() {
    let source = "# 02 · core 分层（3 元素 / 1 关系）\n[element.\"App\"]\n";
    assert_eq!(backfill_header_counts(source, 3, 1), source);
}

/// 异常（矩阵：3 形态）：无该括号不新增；块外同形文本与块内第二处同形文本零改动。
#[test]
fn 无括号不新增且块外零改动() {
    let plain = "# 01 · 核心\n[element.\"App\"]\nkind = \"package\"\n";
    assert_eq!(backfill_header_counts(plain, 7, 9), plain, "不新增括号");

    let outside = concat!(
        "# 01 · 核心\n",
        "[element.\"App\"]\n",
        "kind = \"package\"\n",
        "summary = \"（9 元素 / 10 关系）\"\n",
    );
    assert_eq!(
        backfill_header_counts(outside, 1, 0),
        outside,
        "首部注释块之外的同形文本零改动"
    );

    let second = concat!(
        "# 01 · 核心（9 元素 / 10 关系）\n",
        "# 附注（9 元素 / 10 关系）\n",
        "[element.\"App\"]\n",
        "kind = \"package\"\n",
    );
    let backfilled = backfill_header_counts(second, 1, 0);
    assert!(
        backfilled.contains("# 01 · 核心（1 元素 / 0 关系）"),
        "第一处回填：\n{backfilled}"
    );
    assert!(
        backfilled.contains("# 附注（9 元素 / 10 关系）"),
        "块内第二处零改动：\n{backfilled}"
    );
}

/// 边界（矩阵：位数 / CRLF / 首部形态 / 无尾换行）：各形态只替换两段数字。
#[test]
fn 表头数字位数与换行边界() {
    let grown = "# 01 · 核心（9 元素 / 9 关系）\n[element.\"App\"]\n";
    assert!(
        backfill_header_counts(grown, 10, 10).contains("（10 元素 / 10 关系）"),
        "位数增加"
    );

    let shrunk = "# 01 · 核心（100 元素 / 100 关系）\n[element.\"App\"]\n";
    assert!(
        backfill_header_counts(shrunk, 99, 99).contains("（99 元素 / 99 关系）"),
        "位数减少"
    );

    let crlf = "# 01 · 核心（3 元素 / 1 关系）\r\n[element.\"App\"]\r\nkind = \"package\"\r\n";
    let backfilled = backfill_header_counts(crlf, 4, 2);
    assert!(
        backfilled.contains("（4 元素 / 2 关系）\r\n"),
        "CRLF 首部只换两段数字：{backfilled:?}"
    );
    assert!(
        backfilled.contains("[element.\"App\"]\r\nkind = \"package\"\r\n"),
        "CRLF 正文零改动"
    );

    let mixed = "\n# 01 · 核心（3 元素 / 1 关系）\n\n[element.\"App\"]\n";
    let backfilled = backfill_header_counts(mixed, 5, 6);
    assert!(
        backfilled.contains("（5 元素 / 6 关系）"),
        "空行 + 注释混合首部"
    );
    assert_eq!(
        backfilled.matches("\n\n[element.").count(),
        1,
        "空行与正文零改动：{backfilled:?}"
    );

    let no_newline = "# 01 · 核心（3 元素 / 1 关系）";
    assert_eq!(
        backfill_header_counts(no_newline, 4, 0),
        "# 01 · 核心（4 元素 / 0 关系）",
        "无尾换行形态"
    );
}

// ---------------------------------------------------------------------------
// 自证链（私有 helper）
// ---------------------------------------------------------------------------

/// 正向（源码锚）：先渲染取计数 → 回填 → 对交付文本自证；三个私有件各恰一处且非 `pub`。
#[test]
fn 自证链步骤序固定() {
    let source = include_str!("mod.rs");
    let first = source
        .find("TomlParser::parse(&rendered)")
        .expect("首次重解析取计数");
    let second = source
        .find("TomlParser::parse(&content)")
        .expect("交付文本自证");
    let backfill = source
        .find("backfill_header_counts(")
        .expect("回填调用在案");
    assert!(
        first < backfill && backfill < second,
        "回填夹在两次重解析之间（先取计数 → 回填 → 对交付文本自证）"
    );
    assert_eq!(
        source.matches("TomlParser::parse").count(),
        5,
        "五处重解析：自证两处 + 写后计数一处 + 新文件表头两处"
    );
    for private in ["fn parse_source", "fn finish(", "fn backfill_header_counts"] {
        assert_eq!(source.matches(private).count(), 1, "{private} 恰一处");
        assert!(
            !source.contains(&format!("pub {private}")),
            "{private} 非 pub"
        );
    }
}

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

/// 边界：陈旧表头 + 删除 ⇒ 交付文本的表头两数 == 对交付文本重解析的计数。
#[test]
fn 回填后计数等于回读计数() {
    let stale = concat!(
        "# 01 · 核心（9 元素 / 0 关系）\n",
        "[element.\"App\"]\n",
        "kind = \"package\"\n",
        "\n",
        "[element.\"App.Auth\"]\n",
        "kind = \"composite\"\n",
        "\n",
        "[[relation]]\n",
        "from = \"App.Auth\"\n",
        "to = \"App\"\n",
    );
    let content = apply_element_delete(stale, &one("App.Auth")).expect("删除应成功");
    let model = model_of(&content);
    assert_eq!(
        header_counts(&content),
        Some((model.elements.len(), model.relations.len())),
        "回填后计数 == 回读计数：\n{content}"
    );
    assert_eq!(header_counts(&content), Some((1, 1)));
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

/// 异常（矩阵：5 臂）：落点四情形 facts 逐条对齐。
#[test]
fn 落点四情形文案逐条对齐() {
    let temp = TempDir::new("check-target");
    fs::create_dir_all(archi_graph_model_dir(temp.root())).expect("建模型声明目录");
    let empty_model = Model::empty();
    let existing = Element {
        fqn: "App".to_owned(),
        kind: ElementKind::Package,
        api: ApiStatus::Declared,
        entry: None,
        path: Vec::new(),
        doc: None,
        summary: None,
        metadata: BTreeMap::new(),
        file: ".dev-team/architecture/graph/model/01-core.toml".to_owned(),
        line: 1,
    };
    let mut with_parent = Model::empty();
    with_parent.elements.push(existing.clone());

    let failure = check_target(temp.root(), "Single", None, false, None, &empty_model)
        .expect_err("单段 FQN 省略 file 应拒");
    assert_eq!(failure.kind, EditErrorKind::TargetInvalid);
    assert!(failure.facts.contains("单段 FQN"), "{}", failure.facts);

    let failure = check_target(temp.root(), "App.New", None, false, None, &empty_model)
        .expect_err("父元素不在案应拒");
    assert_eq!(failure.kind, EditErrorKind::ParentMissing);
    assert!(failure.facts.contains("App"), "{}", failure.facts);

    for file in ["a/b.toml", "/abs.toml", "x.json"] {
        let failure = check_target(
            temp.root(),
            "App.New",
            Some(file),
            false,
            None,
            &with_parent,
        )
        .expect_err("非一级应拒");
        assert_eq!(failure.kind, EditErrorKind::TargetInvalid);
        assert!(
            failure.facts.contains("不在模型声明目录一级"),
            "{file} 的 facts：{}",
            failure.facts
        );
    }

    let bare = TempDir::new("check-target-bare");
    let landed = check_target(
        bare.root(),
        "App.New",
        Some("01-x.toml"),
        true,
        None,
        &with_parent,
    )
    .expect("模型声明目录缺席 + create = true ⇒ 放行");
    assert!(landed.fresh, "目录缺席 ⇒ 目标文件必缺席（fresh = true）");
    assert_eq!(
        landed.file,
        bare.root()
            .join(".dev-team/architecture/graph/model/01-x.toml"),
        "落点是模型声明目录一级的显式 file"
    );
    assert!(
        !archi_graph_model_dir(bare.root()).exists(),
        "check_target 是 plan 层 ⇒ 零文件系统写（目录建出归写盘消费面）"
    );

    let failure = check_target(
        bare.root(),
        "App.New",
        Some("01-x.toml"),
        false,
        None,
        &with_parent,
    )
    .expect_err("目录缺席且 create = false 应拒");
    assert_eq!(failure.kind, EditErrorKind::TargetInvalid);
    assert_eq!(failure.kind.criterion(), "落点非法", "判据句零改动");
    assert!(
        failure.facts.contains("不存在")
            && failure.facts.contains("create = true")
            && failure.facts.contains("自动建出模型声明目录"),
        "facts 点名目录缺席并指路 create = true：{}",
        failure.facts
    );
    assert!(
        !failure.facts.contains("不代建目录"),
        "旧串「不代建目录」绝迹：{}",
        failure.facts
    );
    assert!(
        !archi_graph_model_dir(bare.root()).exists(),
        "拒时零落盘（目录未被建出）"
    );

    let failure = check_target(
        temp.root(),
        "App",
        Some("02-other.toml"),
        false,
        Some(&existing),
        &with_parent,
    )
    .expect_err("改落点应拒");
    assert_eq!(failure.kind, EditErrorKind::TargetInvalid);
    assert!(
        failure.facts.contains("01-core.toml") && failure.facts.contains("迁文件属独立语义"),
        "{}",
        failure.facts
    );

    assert_eq!(
        check_target(
            temp.root(),
            "App",
            Some(&existing.file),
            false,
            Some(&existing),
            &with_parent,
        )
        .expect("既有元素同值落点应 Ok")
        .file,
        temp.root().join(&existing.file),
        "既有元素落其声明文件（repo 相对路径直挂 root）"
    );

    let failure = check_target(
        temp.root(),
        "App.New",
        Some("07-new.toml"),
        false,
        None,
        &with_parent,
    )
    .expect_err("目标文件缺席且无 create 应拒");
    assert_eq!(failure.kind, EditErrorKind::TargetInvalid);
    assert!(failure.facts.contains("create = true"), "{}", failure.facts);

    let fresh = check_target(
        temp.root(),
        "App.New",
        Some("07-new.toml"),
        true,
        None,
        &with_parent,
    )
    .expect("给 create ⇒ 新建落点 Ok");
    assert!(fresh.fresh, "目标文件缺席 ⇒ 新建文件（表头由计划层前置）");
    assert_eq!(
        fresh.file,
        archi_graph_model_dir(temp.root()).join("07-new.toml")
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

/// 异常（源码锚）：公开面恰 8 函数 + 2 类型，`messages` 为私有子模块（无第五路径）。
#[test]
fn 公开面恰八函数两类型且messages私有() {
    let source = include_str!("mod.rs");

    let public_functions: Vec<&str> = source
        .lines()
        .filter(|line| line.starts_with("pub fn "))
        .collect();
    assert_eq!(public_functions.len(), 8, "公开函数恰 8 个");
    for name in [
        "apply_element_spec",
        "apply_element_delete",
        "apply_relation_upsert",
        "apply_relation_delete",
        "plan_element_upsert",
        "plan_element_delete",
        "plan_relation_upsert",
        "plan_relation_delete",
    ] {
        assert!(
            source.contains(&format!("pub fn {name}(")),
            "{name} 在公开面"
        );
    }

    let public_types = source
        .lines()
        .filter(|line| line.starts_with("pub struct ") || line.starts_with("pub enum "))
        .count();
    assert_eq!(
        public_types, 8,
        "公开类型恰 8 个（ModelWrite / ElementSpec / WriteAction / RelationSpec / DeleteSet / WriteCounts / RelationTally / WriteOutcome）"
    );

    let public_uses: Vec<&str> = source
        .lines()
        .filter(|line| line.starts_with("pub use "))
        .collect();
    assert_eq!(
        public_uses,
        vec![
            "pub use layout::{Reorder, REORDER_BLOCKS_CAP};",
            "pub use messages::{EditError, EditErrorKind};",
            "pub use warnings::{delete_warnings, upsert_warnings, EditWarning};",
        ],
        "出口三块（规范化 / 判据族 / 反馈面）且形态固定"
    );
    assert!(
        source.lines().any(|line| line == "mod messages;"),
        "messages 为私有子模块"
    );
    assert!(
        !source.contains("pub mod messages"),
        "无 edit::messages::… 第五路径"
    );
    assert!(
        !source.contains("pub mod layout"),
        "规范化子模块私有（出口只经 crate 根的两个名字）"
    );
}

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

/// doc 注释正文（`//!` / `///` 前缀去掉后顺次拼接）——跨行断句的整句断言用。
fn doc_text(source: &str) -> String {
    source
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim_start();
            trimmed
                .strip_prefix("//!")
                .or_else(|| trimmed.strip_prefix("///"))
        })
        .map(str::trim_start)
        .collect::<Vec<_>>()
        .join("")
}

/// 异常（源码锚）：旧串「不代建目录」在三层（`edit/mod.rs` 含 `check_target` 的 doc、
/// `edit/messages.rs`、`lib.i.rs` 生成物）绝迹；新判据句与类型 doc 三层逐字同源
/// （`Archi.schema.json` 一侧由 `lib_test.rs` 的契约同源用例对拍）。
#[test]
fn 旧串不代建目录绝迹且三层同源() {
    let mod_source = include_str!("mod.rs");
    let messages = include_str!("messages.rs");
    let generated = include_str!("../lib.i.rs");
    for (label, source) in [
        ("edit/mod.rs", mod_source),
        ("edit/messages.rs", messages),
        ("lib.i.rs", generated),
    ] {
        assert!(
            !source.contains("不代建目录"),
            "{label} 零旧串「不代建目录」"
        );
    }

    let criterion_text =
        "落点非法（缺 `file` / 逃出模型声明目录一级 / 目录缺席且 `create = false` / 改既有元素落点）";
    assert!(
        doc_text(messages).contains(criterion_text),
        "`TargetInvalid` doc 收窄为「目录缺席且 `create = false`」"
    );
    assert!(
        generated.contains(&format!("/// {criterion_text}")),
        "`lib.i.rs` 生成物与 `messages.rs` doc 同句"
    );

    let create_text = "新建文件的显式许可（目标文件缺席或模型声明目录缺席而给了 `file` 时必须为 `true`；目录缺席时写盘消费面建出目录）";
    assert!(
        doc_text(mod_source).contains(create_text),
        "`ElementSpec.create` 字段 doc 补句（DD4）"
    );
    assert!(
        generated.contains(&format!("/// {create_text}")),
        "`lib.i.rs` 生成物的 `create` doc 同句"
    );
    assert!(
        doc_text(mod_source)
            .contains("模型声明目录缺席且 `create = true` ⇒ 放行（目录建出归写盘消费面）"),
        "模块 doc「落点四情形」段补句"
    );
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
        !source.contains("create_dir_all"),
        "`edit/mod.rs` 零 `create_dir_all` 调用（`archi` crate 零写盘）"
    );
}

/// 正向（源码锚 + 编译期守卫）：crate 根 `edit` 出口含 12 个名字；本文件的 `use` 面
/// 经 crate 根导入，任一名字离场即编译失败。
#[test]
fn crate根出口含十二个edit名字() {
    let source = include_str!("../lib.rs");
    assert!(source.contains("pub use edit::{"), "edit 出口分组块在案");
    for name in [
        "apply_element_spec",
        "apply_element_delete",
        "apply_relation_upsert",
        "apply_relation_delete",
        "plan_element_upsert",
        "plan_element_delete",
        "plan_relation_upsert",
        "plan_relation_delete",
        "EditError",
        "EditErrorKind",
        "ElementSpec",
        "ModelWrite",
    ] {
        assert!(source.contains(name), "crate 根出口含 {name}");
    }
    assert_eq!(EditErrorKind::ALL.len(), 23, "经 crate 根可达的判据族完整");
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

/// 正向：12 个 `edit` 名字经 **crate 根**可达——本文件顶部的 `use crate::{…}` 即编译期
/// 判据（任一名字离场即编译失败），此处再经每个原语各一次调用与四类型的使用钉住运行期
/// 可用性，并复核 19 值判据集合与两哈希函数形态。
#[test]
fn 十二名经crate根可达() {
    let spec = ElementSpec {
        fqn: "App".to_owned(),
        ..Default::default()
    };
    assert_eq!(
        apply_element_spec("", &spec)
            .expect_err("空源 + 缺 kind")
            .kind,
        EditErrorKind::ElementKindMissing,
        "apply_element_spec 经 crate 根可达"
    );
    assert_eq!(
        apply_element_delete("", &one("App"))
            .expect_err("无 element 表")
            .kind,
        EditErrorKind::ElementTableMissing,
        "apply_element_delete 经 crate 根可达"
    );
    for failure in [
        apply_relation_upsert("坏源 = [", "A", "B", None, None, None).expect_err("坏源"),
        apply_relation_delete("坏源 = [", "A", "B").expect_err("坏源"),
    ] {
        assert_eq!(
            failure.kind,
            EditErrorKind::SourceParseFailed,
            "关系原语两函数经 crate 根可达"
        );
    }

    let blank = Path::new("  ");
    assert!(
        plan_element_upsert(blank, &summary_spec("App", "摘要")).is_err(),
        "plan_element_upsert 经 crate 根可达"
    );
    assert!(
        plan_element_delete(blank, "App", false, None).is_err(),
        "plan_element_delete 经 crate 根可达"
    );
    assert!(
        plan_relation_upsert(blank, "A", "B", None, None, None, None).is_err(),
        "plan_relation_upsert 经 crate 根可达"
    );
    assert!(
        plan_relation_delete(blank, "A", "B", None).is_err(),
        "plan_relation_delete 经 crate 根可达"
    );

    assert_eq!(EditErrorKind::ALL.len(), 23, "四类型之一：判据集合 23 值");
    let error: EditError = messages::error(EditErrorKind::RelationDuplicated, "出口面");
    assert!(
        error.message().starts_with("关系多处声明："),
        "EditError::message 经 crate 根可用：{}",
        error.message()
    );
    let write = ModelWrite {
        file: PathBuf::from("01-app.toml"),
        content: String::new(),
        hash: file_hash_of(Path::new("01-app.toml"), ""),
    };
    assert_eq!(
        write.hash,
        file_hash_of(Path::new("01-app.toml"), ""),
        "ModelWrite.hash 与 file_hash_of 同源"
    );

    assert!(
        file_hash(Path::new("不存在的单文件.toml")).starts_with("sha256:"),
        "drift 两个新名经 crate 根可达"
    );
}

// ===========================================================================
// 本变更：内联出边（`ElementSpec::relations`）
// ===========================================================================

use crate::{
    delete_warnings, upsert_warnings, EditWarning, RelationSpec, RelationTally, WriteAction,
    WriteCounts,
};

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
    assert_eq!(model.relations.len(), 3, "关系条数不变");
    assert_eq!(
        relation_of(&model, "A", "B").description.as_deref(),
        Some("新说明"),
        "命中条走更新"
    );
    assert_eq!(
        relation_of(&model, "B", "C").description,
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
    let source = concat!(
        "[element.\"A\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[element.\"B\"]\n",
        "kind = \"module\"\n",
    );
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
    assert_eq!(model.relations.len(), 2, "条数 −1");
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
    assert_eq!(model.relations.len(), 3, "零静默删");
    assert_eq!(
        relation_of(&model, "B", "C").description,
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
    let source = concat!(
        "[element.\"B\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[element.\"C\"]\n",
        "kind = \"module\"\n",
    );
    let spec = ElementSpec {
        fqn: "A".to_owned(),
        kind: Some(ElementKind::Module),
        relations: vec![edge("B"), edge("C")],
        ..Default::default()
    };
    let written = apply_element_spec(source, &spec).expect("新建 + 出边应成功");
    let model = model_of(&written);
    assert_eq!(model.elements.len(), 3, "元素表已建");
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

/// 正向：元素集 {父, 子1, 子2} + 关系对集 {(a, b)} ⇒ 三张元素表与一条关系同批离场、
/// 其余内容与注释逐字、表头计数随动下降。
///
/// 表头注释是**首张表的 prefix decor**（删首表会连注释一并离场，属渲染层既有语义）——
/// 故把表头挂在保留的表上，才能观察「回填只改括号内两数字」。
#[test]
fn 集合删除一把落净且计数随动() {
    let source = concat!(
        "# 01 · 集合（5 元素 / 2 关系）\n",
        "[element.\"B\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[element.\"A\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[element.\"A.X\"]\n",
        "kind = \"composite\"\n",
        "\n",
        "[element.\"A.X.Y\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[element.\"C\"]\n",
        "kind = \"module\"\n",
        "\n",
        "[[relation]]\n",
        "from = \"A.X\"\n",
        "to = \"B\"\n",
        "\n",
        "[[relation]]\n",
        "from = \"B\"\n",
        "to = \"C\"\n",
    );
    let mut set = DeleteSet::default();
    for fqn in ["A", "A.X", "A.X.Y"] {
        set.elements.insert(fqn.to_owned());
    }
    set.relations.insert(("A.X".to_owned(), "B".to_owned()));

    let written = apply_element_delete(source, &set).expect("集合删除应成功");
    let model = model_of(&written);
    assert_eq!(
        model
            .elements
            .iter()
            .map(|element| element.fqn.as_str())
            .collect::<Vec<_>>(),
        vec!["B", "C"],
        "三张元素表离场"
    );
    assert_eq!(model.relations.len(), 1, "一条关系同批离场");
    assert_eq!(header_counts(&written), Some((2, 1)), "表头计数随动下降");
    assert!(written.contains("# 01 · 集合"), "注释逐字保留");
}

/// 异常：`relations` 含文件中不存在的对 ⇒ `RelationNotFound`，facts 列该文件现有对、
/// 零文本产出。
#[test]
fn 关系对缺席列现有对() {
    let mut set = DeleteSet::default();
    set.relations.insert(("A".to_owned(), "Z".to_owned()));
    let failure = apply_element_delete(RELATIONS_SOURCE, &set).expect_err("关系对缺席应拒");
    assert_eq!(failure.kind, EditErrorKind::RelationNotFound);
    assert!(
        failure.facts.contains("A → Z") && failure.facts.contains("A → B"),
        "facts 列现有对：{}",
        failure.facts
    );
}

/// 异常（矩阵 2 形态）：`elements` 含不在案的 FQN ⇒ `ElementNotFound`（facts 列现有
/// 元素）；缺 `element` 表 ⇒ `ElementTableMissing`。
#[test]
fn 元素缺席列现有元素() {
    let mut set = DeleteSet::default();
    set.elements.insert("App.Legacy".to_owned());
    let failure = apply_element_delete(CORE_SOURCE, &set).expect_err("元素缺席应拒");
    assert_eq!(failure.kind, EditErrorKind::ElementNotFound);
    assert!(
        failure.facts.contains("App.Legacy") && failure.facts.contains("现有元素"),
        "facts 列现有元素：{}",
        failure.facts
    );

    let mut set = DeleteSet::default();
    set.elements.insert("App".to_owned());
    let failure = apply_element_delete("[[relation]]\nfrom = \"A\"\nto = \"B\"\n", &set)
        .expect_err("缺 element 表应拒");
    assert_eq!(failure.kind, EditErrorKind::ElementTableMissing);
}

/// 边界（矩阵 2 形态）：`DeleteSet::of(fqn)` ≡ 单元素 + 零关系；公开字段判空两臂——
/// `default()` 两集合皆空、`of(fqn)` 非空（类型面零 `is_empty`）。
#[test]
fn 单元素删除是集合退化形() {
    let set = DeleteSet::of("App.Auth");
    assert_eq!(set.elements.len(), 1, "恰一个元素");
    assert!(set.relations.is_empty(), "零关系对");
    let empty = DeleteSet::default();
    assert!(
        empty.elements.is_empty() && empty.relations.is_empty(),
        "空集可辨"
    );

    let written = apply_element_delete(CORE_SOURCE, &set).expect("退化形删除应成功");
    assert_eq!(model_of(&written).elements.len(), 2, "恰删一个元素");
}

// ===========================================================================
// 本变更：落点 / 批量四条 / 计数与反馈面
// ===========================================================================

/// 正向 + 异常（矩阵 2 形态）：新文件表头 `# <file 去 .toml>（1 元素 / 0 关系）` 由写后
/// 重解析计数生成；目标文件缺席且无 `create` ⇒ `Err` 提示 `create = true`。
#[test]
fn 新文件表头按写后计数生成() {
    let temp = TempDir::new("plan-new-file-header");
    temp.write_model("01-core.toml", "[element.\"App\"]\nkind = \"package\"\n");
    let outcome = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App.Fresh".to_owned(),
            kind: Some(ElementKind::Module),
            file: Some("07-fresh.toml".to_owned()),
            create: true,
            ..Default::default()
        },
    )
    .expect("新建文件应成功");
    assert_eq!(
        outcome.write.file,
        temp.root()
            .join(".dev-team/architecture/graph/model/07-fresh.toml"),
        "落点 = 模型声明目录一级"
    );
    assert_eq!(
        outcome.write.content.lines().next(),
        Some("# 07-fresh（1 元素 / 0 关系）"),
        "首行为表头（文件名去 .toml + 写后计数）"
    );

    let failure = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "App.Another".to_owned(),
            kind: Some(ElementKind::Module),
            file: Some("08-another.toml".to_owned()),
            ..Default::default()
        },
    )
    .expect_err("文件缺席且无 create 应拒");
    assert_eq!(failure.kind, EditErrorKind::TargetInvalid);
    assert!(
        failure.facts.contains("create = true"),
        "facts 提示 create = true：{}",
        failure.facts
    );
}

/// 异常（矩阵 4 形态）：批量四条各点名去向——同批重复 `to` / `delete` 带字段 / 内联边
/// 已声明在别的模型文件 / 端点不在案。
#[test]
fn 批量四条各点名去向() {
    let temp = TempDir::new("plan-batch-four");
    temp.write_model(
        "01-app.toml",
        "[element.\"A\"]\nkind = \"module\"\n\n[element.\"B\"]\nkind = \"module\"\n",
    );
    temp.write_model(
        "02-edges.toml",
        "# 02 · 边\n[element.\"C\"]\nkind = \"module\"\n\n[[relation]]\nfrom = \"A\"\nto = \"C\"\n",
    );

    let duplicate = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "A".to_owned(),
            summary: Some(Some("摘要".to_owned())),
            relations: vec![edge("B"), edge("B")],
            ..Default::default()
        },
    )
    .expect_err("同批重复应拒");
    assert_eq!(duplicate.kind, EditErrorKind::RelationDuplicateInBatch);

    let has_fields = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "A".to_owned(),
            relations: vec![RelationSpec {
                desc: Some(Some("x".to_owned())),
                ..edge_with("B", WriteAction::Delete)
            }],
            ..Default::default()
        },
    )
    .expect_err("delete 带字段应拒");
    assert_eq!(has_fields.kind, EditErrorKind::RelationDeleteHasFields);

    let elsewhere = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "A".to_owned(),
            relations: vec![edge("C")],
            ..Default::default()
        },
    )
    .expect_err("内联边在他处应拒");
    assert_eq!(elsewhere.kind, EditErrorKind::RelationOwnedElsewhere);
    assert!(
        elsewhere.facts.contains("02-edges.toml") && elsewhere.facts.contains("archi_relation"),
        "facts 点名文件并指向 archi_relation：{}",
        elsewhere.facts
    );

    let missing = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "A".to_owned(),
            relations: vec![edge("Z")],
            ..Default::default()
        },
    )
    .expect_err("端点不在案应拒");
    assert_eq!(missing.kind, EditErrorKind::RelationEndpointMissing);
    assert!(
        missing.facts.contains('Z'),
        "facts 点名缺失端点：{}",
        missing.facts
    );
}

/// 正向（矩阵 3 形态）：四计数守恒（混合批次 1 新建 + 1 改 + 1 删）；不带 `relations`
/// 与 `relations: []` 两形态皆四项归零（不是省略）。
#[test]
fn 四计数守恒且空批次归零() {
    let temp = TempDir::new("plan-tally");
    temp.write_model(
        "01-core.toml",
        concat!(
            "[element.\"A\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[element.\"B\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[element.\"C\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[element.\"D\"]\n",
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

    fs::write(&outcome.write.file, &outcome.write.content).expect("落盘混合批次");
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
    fs::write(&path, &first.write.content).expect("落盘首次结果");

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
        second.write.content,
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
    temp.write_model(
        "01-core.toml",
        "# 01 · 核心（1 元素 / 0 关系）\n[element.\"A\"]\nkind = \"module\"\n",
    );
    let outcome = plan_element_upsert(
        temp.root(),
        &ElementSpec {
            fqn: "A.B".to_owned(),
            kind: Some(ElementKind::Module),
            ..Default::default()
        },
    )
    .expect("新建应成功");

    let counted = model_of(&outcome.write.content);
    assert_eq!(
        outcome.counts,
        WriteCounts {
            elements: counted.elements.len(),
            relations: counted.relations.len(),
        },
        "counts == 写后本文件重解析计数"
    );
    assert_eq!(
        header_counts(&outcome.write.content),
        Some((outcome.counts.elements, outcome.counts.relations)),
        "表头两数字与 counts 同值"
    );
    fs::write(&outcome.write.file, &outcome.write.content).expect("模拟壳层落盘");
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

    let written = model_of(&outcome.write.content);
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

/// 正向：目标元素有 2 层子树 + 出入边全在同一文件 ⇒ 闭包内元素与关系全删净、`content`
/// 无闭包内 FQN、表头计数随动；`changed = []` / `created = false` / `relations` 四项皆 0。
#[test]
fn 单文件闭包删净() {
    let temp = TempDir::new("cascade-same-file");
    temp.write_model(
        "01-core.toml",
        concat!(
            "# 01 · 闭包（4 元素 / 2 关系）\n",
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Core\"]\n",
            "kind = \"composite\"\n",
            "\n",
            "[element.\"App.Core.Store\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[element.\"App.Other\"]\n",
            "kind = \"composite\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"App.Core.Store\"\n",
            "to = \"App.Other\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"App.Other\"\n",
            "to = \"App.Core\"\n",
        ),
    );
    let outcome =
        plan_element_delete(temp.root(), "App.Core", true, None).expect("同文件闭包应成功");
    let remaining = model_of(&outcome.write.content);
    assert_eq!(
        remaining
            .elements
            .iter()
            .map(|element| element.fqn.as_str())
            .collect::<Vec<_>>(),
        vec!["App", "App.Other"],
        "闭包内元素全删净"
    );
    assert!(remaining.relations.is_empty(), "出入边全删净");
    assert_eq!(
        header_counts(&outcome.write.content),
        Some((2, 0)),
        "表头计数随动"
    );
    assert_eq!(outcome.changed, Vec::<String>::new(), "changed 空");
    assert!(!outcome.created, "created 假");
    assert_eq!(
        outcome.relations,
        RelationTally::default(),
        "关系四项皆 0（内联面无参与）"
    );
}

/// 异常：闭包含另一模型文件声明的子元素 ⇒ `CascadeCrossFile` 点名各文件与阻塞项、
/// 零文本产出。
#[test]
fn 跨文件闭包拒并点名() {
    let temp = TempDir::new("cascade-cross-file");
    temp.write_model(
        "01-core.toml",
        "[element.\"App\"]\nkind = \"package\"\n\n[element.\"App.Core\"]\nkind = \"composite\"\n",
    );
    temp.write_model(
        "02-more.toml",
        "# 02 · 更多\n[element.\"App.Core.Store\"]\nkind = \"module\"\n",
    );
    let failure =
        plan_element_delete(temp.root(), "App.Core", true, None).expect_err("跨文件闭包应拒");
    assert_eq!(failure.kind, EditErrorKind::CascadeCrossFile);
    assert!(
        failure.facts.contains("02-more.toml") && failure.facts.contains("App.Core.Store"),
        "facts 点名文件与阻塞项：{}",
        failure.facts
    );
}

/// 边界（矩阵 2 形态）：叶元素（无子无边）`cascade = true` 与 `false` 的 `content` 逐字节
/// 相同；元素缺席时 `cascade = true` 仍 `ElementNotFound`。
#[test]
fn 无子无边时cascade与缺省同文本() {
    let temp = TempDir::new("cascade-leaf");
    temp.write_model(
        "01-core.toml",
        "[element.\"App\"]\nkind = \"package\"\n\n[element.\"App.Leaf\"]\nkind = \"module\"\n",
    );
    let plain = plan_element_delete(temp.root(), "App.Leaf", false, None).expect("缺省删除");
    let cascaded = plan_element_delete(temp.root(), "App.Leaf", true, None).expect("级联删除");
    assert_eq!(
        plain.write.content, cascaded.write.content,
        "叶元素两形态同文本"
    );

    let failure =
        plan_element_delete(temp.root(), "App.Ghost", true, None).expect_err("缺席元素应拒");
    assert_eq!(failure.kind, EditErrorKind::ElementNotFound);
}

// ===========================================================================
// 本变更：关系写的薄形反馈面与类型面
// ===========================================================================

/// 正向（矩阵 4 形态）：两关系入口返回薄形 `WriteOutcome`——`warnings` 恒空、
/// `relations` 计一条（created / unchanged / updated / deleted 各一）、`changed`
/// ⊆ {`desc`, `apis`}（delete 为 `[]`）。
#[test]
fn 关系写薄形四计数取一() {
    let temp = TempDir::new("relation-thin");
    temp.write_model(
        "01-core.toml",
        "[element.\"A\"]\nkind = \"module\"\n\n[element.\"B\"]\nkind = \"module\"\n",
    );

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
    fs::write(&created.write.file, &created.write.content).expect("落盘新关系");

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
    fs::write(&updated.write.file, &updated.write.content).expect("落盘改值");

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

/// 边界（表驱动）：新增类型形状齐备——`RelationSpec` 三态可构造、`DeleteSet` 两集合按
/// `BTree` 序、`WriteCounts` / `RelationTally` 全 0 可构造。
#[test]
fn 新增类型形状齐备() {
    for desc in [None, Some(None), Some(Some("说明".to_owned()))] {
        let spec = RelationSpec {
            to: "B".to_owned(),
            desc: desc.clone(),
            apis: None,
            types: None,
            action: WriteAction::Upsert,
        };
        assert_eq!(spec.desc, desc, "三态可构造");
    }

    let mut set = DeleteSet::default();
    set.elements.insert("B".to_owned());
    set.elements.insert("A".to_owned());
    set.relations.insert(("B".to_owned(), "C".to_owned()));
    set.relations.insert(("A".to_owned(), "C".to_owned()));
    assert_eq!(
        set.elements.iter().cloned().collect::<Vec<_>>(),
        vec!["A".to_owned(), "B".to_owned()],
        "元素集按 BTree 序"
    );
    assert_eq!(
        set.relations.iter().cloned().collect::<Vec<_>>(),
        vec![
            ("A".to_owned(), "C".to_owned()),
            ("B".to_owned(), "C".to_owned())
        ],
        "关系对集按 BTree 序"
    );

    assert_eq!(
        WriteCounts::default(),
        WriteCounts {
            elements: 0,
            relations: 0
        }
    );
    assert_eq!(RelationTally::default().created, 0);
}

/// 边界：`WriteOutcome` 八字段可构造且内嵌 `ModelWrite` 三字段与既有三元组逐字同义。
#[test]
#[allow(non_snake_case)]
fn WriteOutcome内嵌ModelWrite不变() {
    let write = ModelWrite {
        file: PathBuf::from("01-app.toml"),
        content: "# 01 · app\n".to_owned(),
        hash: file_hash_of(Path::new("01-app.toml"), "# 01 · app\n"),
    };
    let outcome = WriteOutcome {
        write: write.clone(),
        warnings: Vec::new(),
        changed: Vec::new(),
        created: false,
        relations: RelationTally::default(),
        counts: WriteCounts::default(),
        model: WriteCounts::default(),
        reordered: Reorder::default(),
    };
    assert_eq!(outcome.write, write, "八字段之一内嵌 ModelWrite 原样");
    assert_eq!(
        outcome.reordered,
        Reorder {
            moved: 0,
            blocks: Vec::new()
        },
        "reordered 缺省即零值形态（恒在场）"
    );
    assert_eq!(outcome.write.file, PathBuf::from("01-app.toml"));
    assert_eq!(outcome.write.content, "# 01 · app\n");
    assert_eq!(
        outcome.write.hash,
        file_hash_of(Path::new("01-app.toml"), "# 01 · app\n"),
        "hash 口径不变"
    );
    let cloned = outcome.clone();
    assert_eq!(cloned, outcome, "PartialEq 与 Clone 可对拍");
    assert!(!format!("{outcome:?}").is_empty(), "Debug 可用");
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
    assert!(!spec.create, "create 缺省 false");
    assert!(spec.expect.is_none(), "expect 缺省不校验");
    assert!(spec.kind.is_none() && spec.api.is_none());

    // 字段面封闭：全字面构造（不带 `..Default`）只能写既有字段——把级联开关加回
    // spec 面（D-17）或扩出新字段即在此编译失败。
    let full = ElementSpec {
        fqn: "App.Full".to_owned(),
        kind: Some(ElementKind::Module),
        api: Some(ApiStatus::Declared),
        entry: Some(Some("./src/full/index.ts".to_owned())),
        path: Some(vec!["./src/full/".to_owned()]),
        doc: Some(None),
        summary: Some(Some("一行摘要".to_owned())),
        metadata: Some(BTreeMap::from([("k".to_owned(), "v".to_owned())])),
        relations: Vec::new(),
        file: Some("01-app.toml".to_owned()),
        create: false,
        expect: None,
    };
    assert_eq!(full.fqn, "App.Full");
    assert!(full.relations.is_empty(), "relations 空数组即出边不动");
}

// ===========================================================================
// 本变更：源码锚与 crate 根出口面
// ===========================================================================

/// 异常（源码锚）：删除纯函数恰一个形态、删元素表的 `remove` 只一处、`Sha256` /
/// `fs::write` 零命中（零哈希拼装、零写盘）。
#[test]
fn 删除实现恰一个且零写盘() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("fn apply_element_delete").count(),
        1,
        "删除纯函数恰一处"
    );
    assert!(
        !source.contains("apply_element_delete_one"),
        "零第二份单元素删除路径"
    );
    assert_eq!(
        source.matches("table.remove(fqn)").count(),
        1,
        "删元素表的调用只一处（集合删除唯一形态）"
    );
    assert!(
        !source.contains("fn is_empty"),
        "DeleteSet 零测试专用方法（集合判空由公开字段直接判，D-18）"
    );
    for forbidden in ["Sha256", "sha2", "fs::write"] {
        assert!(!source.contains(forbidden), "edit/mod.rs 内零 {forbidden}");
    }
}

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

/// 正向（出口面）：crate 根 `edit` 分组含六个新写面类型与 warnings 三名；既有 12 名未丢。
#[test]
fn crate根出口含六个写面类型与warnings三名() {
    let source = include_str!("../lib.rs");
    for name in [
        "WriteAction",
        "RelationSpec",
        "DeleteSet",
        "WriteOutcome",
        "WriteCounts",
        "RelationTally",
        "EditWarning",
        "upsert_warnings",
        "delete_warnings",
    ] {
        assert!(source.contains(name), "crate 根出口含 `{name}`");
    }
    for name in [
        "apply_element_spec",
        "apply_element_delete",
        "apply_relation_upsert",
        "apply_relation_delete",
        "plan_element_upsert",
        "plan_element_delete",
        "plan_relation_upsert",
        "plan_relation_delete",
        "EditError",
        "EditErrorKind",
        "ElementSpec",
        "ModelWrite",
    ] {
        assert!(source.contains(name), "既有出口 `{name}` 未丢");
    }
    let _: fn(&Path, &Model, &crate::Element, &[String], bool) -> Vec<EditWarning> =
        upsert_warnings;
    let _: fn(&Path, &str) -> Vec<EditWarning> = delete_warnings;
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
        "**契约面纯读**：模块 API 契约面（[`api`] 全族）零写盘零 spawn",
        "判定域不得反向持写盘能力",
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

use super::layout::normalize;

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

/// 健康子树夹具（合规 DFS 序：`App` → `App.Auth` → `App.Auth.Session` → `App.Billing`）：
/// `App.Auth` 的子树区间已在位，新建 `App.Auth.*` 子元素会落进中段、触发一次搬迁。
const SUBTREE_SOURCE: &str = concat!(
    "[element.\"App\"]\n",
    "kind = \"package\"\n",
    "\n",
    "[element.\"App.Auth\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"App.Auth.Session\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"App.Billing\"]\n",
    "kind = \"module\"\n",
);

/// E2 违例夹具（E1 仍成立）：`App.Billing` 插进 `App.Auth` 的子树区间，把
/// `App.Auth.Session` 挤到兄弟之后——规范化只搬一块（`App.Auth.Session`），
/// 平局保留源序更早的 `App.Billing` 不动。
const E2_VIOLATION_SOURCE: &str = concat!(
    "[element.\"App\"]\n",
    "kind = \"package\"\n",
    "\n",
    "[element.\"App.Auth\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"App.Billing\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[element.\"App.Auth.Session\"]\n",
    "kind = \"module\"\n",
);

/// 未搬迁 `06` 形态的合成副本：`Views` 组末尾追加三个 `Changes.*` 子块
///（`summary` 显式写出同值，使「同值重放」只剩位置面在变）。
fn six_copy_source() -> String {
    let mut source = String::from(
        "# 06 · frontend（12 元素 / 0 关系）\n\n[element.\"Desktop.Views\"]\nkind = \"module\"\nsummary = \"视图\"\n\n",
    );
    for name in [
        "Agents",
        "Architecture",
        "Changes",
        "Config",
        "DbInspector",
        "Explores",
        "Info",
        "Welcome",
    ] {
        source.push_str(&format!(
            "[element.\"Desktop.Views.{name}\"]\nkind = \"module\"\nsummary = \"视图\"\n\n"
        ));
    }
    for name in ["Flow", "Renderers", "Agent"] {
        source.push_str(&format!(
            "[element.\"Desktop.Views.Changes.{name}\"]\nkind = \"module\"\nsummary = \"视图\"\n\n"
        ));
    }
    source
}

/// 九块错位的模型（子块在前、父块在后）：删除一个叶元素后剩余序仍违例。
fn nine_block_source() -> String {
    let mut source = String::new();
    for index in 0..9 {
        source.push_str(&format!("[element.\"P{index}.C\"]\nkind = \"module\"\n\n"));
    }
    for index in 0..9 {
        source.push_str(&format!("[element.\"P{index}\"]\nkind = \"module\"\n\n"));
    }
    source
}

/// 交付文本中的表形态元素表头序（序断言的观测面）。
fn header_order(content: &str) -> Vec<String> {
    content
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("[element.\"")?;
            Some(rest.strip_suffix("\"]")?.to_owned())
        })
        .collect()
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

/// 正向（AC-1 / D-5）：健康夹具上把 `summary` 写成其**当前值** ⇒ 交付文本与源逐字节
/// 相等且 `reordered == Reorder::default()`。
#[test]
fn apply_element_spec健康夹具同值即零搬迁零字节差异() {
    for (source, fqn, summary) in [
        (HEADER_SOURCE, "App.Auth", "认证"),
        (HEADER_SOURCE, "App.Billing", "计费"),
    ] {
        let (content, reorder) =
            super::apply_element_spec(source, &summary_spec(fqn, summary)).expect("同值写回应成功");
        assert_eq!(content, source, "{fqn} 同值 ⇒ 与源逐字节相等");
        assert_eq!(reorder, Reorder::default(), "{fqn} 同值 ⇒ 零搬迁");
    }
}

/// 正向（AC-1 / spec「新建元素」分情形）：新建子元素落在父子树中段 ⇒ 文本收成子树
/// 连续、`moved = 1` 且块名为该 FQN；子树区间已是文件尾 ⇒ `moved = 0`。
#[test]
fn apply_element_spec新建按落位分两臂() {
    let middle = ElementSpec {
        fqn: "App.Auth.Token".to_owned(),
        kind: Some(ElementKind::Module),
        ..Default::default()
    };
    let (content, reorder) =
        super::apply_element_spec(SUBTREE_SOURCE, &middle).expect("新建应成功");
    assert_eq!(reorder.moved, 1, "父子树中段新建 ⇒ 一块");
    assert_eq!(reorder.blocks, vec!["App.Auth.Token".to_owned()]);
    assert_eq!(
        header_order(&content),
        vec![
            "App",
            "App.Auth",
            "App.Auth.Session",
            "App.Auth.Token",
            "App.Billing"
        ],
        "新元素收进父的子树区间"
    );

    let tail_source = concat!(
        "[element.\"App\"]\n",
        "kind = \"package\"\n",
        "\n",
        "[element.\"App.Billing\"]\n",
        "kind = \"module\"\n",
    );
    let tail = ElementSpec {
        fqn: "App.Billing.Invoice".to_owned(),
        kind: Some(ElementKind::Module),
        ..Default::default()
    };
    let (_, reorder) = super::apply_element_spec(tail_source, &tail).expect("新建应成功");
    assert_eq!(reorder, Reorder::default(), "落文件尾 ⇒ 零搬迁");
}

/// 正向：删除后剩余序仍合规 ⇒ `moved = 0`，删除块外字节逐字保留（含空行与注释）。
#[test]
fn apply_element_delete删除后剩余序合规零搬迁() {
    let mut set = DeleteSet::default();
    set.elements.insert("App.Billing".to_owned());
    set.relations
        .insert(("App.Billing".to_owned(), "App".to_owned()));
    let (content, reorder) = super::apply_element_delete(DELETE_SOURCE, &set).expect("删除应成功");
    assert_eq!(reorder, Reorder::default(), "删除不引入错位");
    assert!(!content.contains("[element.\"App.Billing\"]"), "元素表离场");
    assert!(content.contains("# 01 · 核心"), "首部注释逐字保留");
    assert_eq!(header_order(&content), vec!["App", "App.Auth"]);

    // 删一条造成组分裂的关系：剩余 A 组与 B 组各自连续
    let mut relations = DeleteSet::default();
    relations.relations.insert(("A".to_owned(), "B".to_owned()));
    let (content, reorder) =
        super::apply_element_delete(RELATIONS_SOURCE, &relations).expect("删关系应成功");
    assert_eq!(reorder, Reorder::default());
    assert_eq!(
        relation_order(&content),
        vec![
            ("A".to_owned(), "C".to_owned()),
            ("B".to_owned(), "C".to_owned()),
        ]
    );
}

/// 正向（AC-5）：关系 upsert 的两臂——追加的新边并回 `from` 组**组尾**（一块）；
/// R1 违例源上改 `desc` ⇒ 组并回（一块、块名 `A`），其余条目字节逐字保留。
#[test]
fn apply_relation_upsert并回组尾与组分裂两臂() {
    let (content, reorder) =
        super::apply_relation_upsert(RELATIONS_SOURCE, "A", "A", None, None, None)
            .expect("追加应成功");
    assert_eq!(reorder.moved, 1, "新边并回即一块");
    assert_eq!(reorder.blocks, vec!["A".to_owned()]);
    assert_eq!(
        relation_order(&content),
        vec![
            ("A".to_owned(), "B".to_owned()),
            ("A".to_owned(), "C".to_owned()),
            ("A".to_owned(), "A".to_owned()),
            ("B".to_owned(), "C".to_owned()),
        ],
        "新边落在 A 组组尾（不是条目数组尾）"
    );
    assert!(content.contains("desc = \"旧说明\""), "命中条字节逐字保留");

    let (content, reorder) = super::apply_relation_upsert(
        SPLIT_GROUP_SOURCE,
        "A",
        "X",
        Some(Some("新说明")),
        None,
        None,
    )
    .expect("改值应成功");
    assert_eq!(reorder.moved, 1);
    assert_eq!(reorder.blocks, vec!["A".to_owned()]);
    assert_eq!(
        relation_order(&content),
        vec![
            ("A".to_owned(), "X".to_owned()),
            ("A".to_owned(), "Z".to_owned()),
            ("B".to_owned(), "Y".to_owned()),
        ],
        "同 from 组连续、组内源序原样"
    );
    assert!(content.contains("desc = \"新说明\""), "命中条按新值写出");
}

/// 正向（AC-5）：关系删除命中条后剩余组仍连续 ⇒ `moved = 0`，其余条目（含 `desc` /
/// `apis`）逐字保留。
#[test]
fn apply_relation_delete命中条后组连续零搬迁() {
    let (content, reorder) =
        super::apply_relation_delete(RELATIONS_SOURCE, "A", "B").expect("删除应成功");
    assert_eq!(reorder, Reorder::default());
    assert_eq!(
        relation_order(&content),
        vec![
            ("A".to_owned(), "C".to_owned()),
            ("B".to_owned(), "C".to_owned()),
        ]
    );

    let (content, reorder) =
        super::apply_relation_delete(APIS_SOURCE, "A", "B").expect("删除应成功");
    assert_eq!(reorder, Reorder::default());
    assert!(!content.contains("apis = "), "被删条目的 apis 一并离场");
}

/// 正向（AC-5 / D-7）：关系面两处同源——写后渲染文本中的关系序 == `TomlParser`
/// 重解析出的关系序（Vec 序与文本序同批修改）。
#[test]
fn 关系写后文本序与回读序同源() {
    for (source, from, to) in [
        (RELATIONS_SOURCE, "A", "A"),
        (SPLIT_GROUP_SOURCE, "A", "X"),
        (SPLIT_BOTH_GROUPS_SOURCE, "W", "X"),
    ] {
        let (content, _) =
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

/// 正向（AC-8）：`WriteOutcome.reordered` 由 `apply_*` **直供**——四个计划函数逐字段
/// 对拍同源 `apply_*` 的返回（自行比对前后文本重算即第二事实源，本断言即违约检出面）。
#[test]
fn plan_四函数reordered直供对拍() {
    // 元素 upsert：健康臂（moved = 0）+ 脏臂（moved > 0）
    let healthy = TempDir::new("reorder-supply-element-ok");
    healthy.write_model("01-core.toml", HEADER_SOURCE);
    let same = summary_spec("App.Auth", "认证");
    let (_, expected) = super::apply_element_spec(HEADER_SOURCE, &same).expect("同值应成功");
    let outcome = plan_element_upsert(healthy.root(), &same).expect("计划应成功");
    assert_eq!(outcome.reordered, expected, "健康臂逐字段相等");
    assert_eq!(outcome.reordered, Reorder::default());

    let dirty = TempDir::new("reorder-supply-element-dirty");
    let file = dirty.write_model("01-core.toml", SUBTREE_SOURCE);
    let create = ElementSpec {
        fqn: "App.Auth.Token".to_owned(),
        kind: Some(ElementKind::Module),
        ..Default::default()
    };
    let source = fs::read_to_string(&file).expect("读模型失败");
    let (text, expected) = super::apply_element_spec(&source, &create).expect("新建应成功");
    let outcome = plan_element_upsert(dirty.root(), &create).expect("计划应成功");
    assert_eq!(outcome.reordered, expected, "脏臂逐字段相等");
    assert!(outcome.reordered.moved >= 1, "脏臂有搬迁");
    assert_eq!(outcome.write.content, text, "交付文本同源");

    // 元素删除：脏臂 + 健康臂
    let deleted = TempDir::new("reorder-supply-delete");
    let file = deleted.write_model("01-core.toml", &nine_block_source());
    let set = DeleteSet::of("P8.C");
    let source = fs::read_to_string(&file).expect("读模型失败");
    let (text, expected) = super::apply_element_delete(&source, &set).expect("删除应成功");
    let outcome = plan_element_delete(deleted.root(), "P8.C", false, None).expect("计划应成功");
    assert_eq!(outcome.reordered, expected, "删除面逐字段相等");
    assert!(outcome.reordered.moved >= 1, "脏模型删除后仍有搬迁");
    assert_eq!(outcome.write.content, text);

    let leaf = TempDir::new("reorder-supply-delete-leaf");
    leaf.write_model("01-core.toml", CORE_SOURCE);
    let outcome = plan_element_delete(leaf.root(), "App.Auth", false, None).expect("计划应成功");
    assert_eq!(outcome.reordered, Reorder::default(), "健康模型删除零搬迁");

    // 关系 upsert：健康臂 + 脏臂
    let relation = TempDir::new("reorder-supply-relation");
    relation.write_model("01-core.toml", RELATIONS_SOURCE);
    let (_, expected) =
        super::apply_relation_upsert(RELATIONS_SOURCE, "A", "B", Some(Some("改")), None, None)
            .expect("改值应成功");
    let outcome = plan_relation_upsert(
        relation.root(),
        "A",
        "B",
        Some(Some("改")),
        None,
        None,
        None,
    )
    .expect("计划应成功");
    assert_eq!(outcome.reordered, expected, "健康臂逐字段相等");
    assert_eq!(outcome.reordered, Reorder::default());

    let split = TempDir::new("reorder-supply-relation-dirty");
    split.write_model("01-core.toml", SPLIT_GROUP_SOURCE);
    let (_, expected) =
        super::apply_relation_upsert(SPLIT_GROUP_SOURCE, "A", "X", Some(Some("改")), None, None)
            .expect("改值应成功");
    let outcome = plan_relation_upsert(split.root(), "A", "X", Some(Some("改")), None, None, None)
        .expect("计划应成功");
    assert_eq!(outcome.reordered, expected, "脏臂逐字段相等");
    assert!(outcome.reordered.moved >= 1);

    // 关系删除：健康臂 + 脏臂
    let relation_delete = TempDir::new("reorder-supply-relation-delete");
    relation_delete.write_model("01-core.toml", RELATIONS_SOURCE);
    let (_, expected) =
        super::apply_relation_delete(RELATIONS_SOURCE, "B", "C").expect("删除应成功");
    let outcome = plan_relation_delete(relation_delete.root(), "B", "C", None).expect("计划应成功");
    assert_eq!(outcome.reordered, expected);
    assert_eq!(outcome.reordered, Reorder::default());

    let dirty_delete = TempDir::new("reorder-supply-relation-delete-dirty");
    dirty_delete.write_model("01-core.toml", SPLIT_BOTH_GROUPS_SOURCE);
    let (_, expected) =
        super::apply_relation_delete(SPLIT_BOTH_GROUPS_SOURCE, "B", "X").expect("删除应成功");
    let outcome = plan_relation_delete(dirty_delete.root(), "B", "X", None).expect("计划应成功");
    assert_eq!(outcome.reordered, expected);
    assert!(outcome.reordered.moved >= 1, "脏源删一条后仍需并回");
}

/// 正向（AC-1 / AC-3）：未搬迁 `06` 合成副本上改一档成当前值 ⇒ `reordered.moved = 3`、
/// 块清单恰三个 FQN，`write.content` 收成子树连续。
#[test]
fn plan_element_upsert未搬迁06副本报三块() {
    let temp = TempDir::new("reorder-six-copy");
    temp.write_model("01-core.toml", &six_copy_source());
    let outcome = plan_element_upsert(
        temp.root(),
        &summary_spec("Desktop.Views.Changes.Flow", "视图"),
    )
    .expect("同值改档应成功");

    assert_eq!(outcome.reordered.moved, 3, "三个子块各计一块");
    assert_eq!(
        outcome.reordered.blocks,
        vec![
            "Desktop.Views.Changes.Flow".to_owned(),
            "Desktop.Views.Changes.Renderers".to_owned(),
            "Desktop.Views.Changes.Agent".to_owned(),
        ]
    );
    let headers = header_order(&outcome.write.content);
    let changes = headers
        .iter()
        .position(|fqn| fqn == "Desktop.Views.Changes")
        .expect("Changes 在案");
    assert_eq!(
        &headers[changes + 1..changes + 4],
        &[
            "Desktop.Views.Changes.Flow".to_owned(),
            "Desktop.Views.Changes.Renderers".to_owned(),
            "Desktop.Views.Changes.Agent".to_owned(),
        ],
        "三个子块紧随 Changes（子树连续）：{headers:?}"
    );
}

/// 正向（AC-3 / AC-4）：对写后文本再写一次同值 ⇒ `changed = []` ∧ `reordered.moved = 0`
/// ∧ `write.content` 与盘上文本逐字节相等。
#[test]
fn plan_element_upsert幂等重放零搬迁零字节变化() {
    let temp = TempDir::new("reorder-idempotent");
    temp.write_model("01-core.toml", &six_copy_source());
    let spec = summary_spec("Desktop.Views.Changes.Flow", "视图");

    let first = plan_element_upsert(temp.root(), &spec).expect("首次计划应成功");
    assert_eq!(first.reordered.moved, 3);
    fs::write(&first.write.file, &first.write.content).expect("落盘首次结果");

    let second = plan_element_upsert(temp.root(), &spec).expect("重放计划应成功");
    assert_eq!(
        second.changed,
        Vec::<String>::new(),
        "同值重放 ⇒ changed 空"
    );
    assert_eq!(second.reordered, Reorder::default(), "重放 ⇒ 零搬迁");
    assert_eq!(
        second.write.content,
        fs::read_to_string(&first.write.file).expect("读盘失败"),
        "重放内容与盘上文本逐字节相等"
    );
    assert_eq!(
        second.write.content, first.write.content,
        "两次交付文本一致"
    );
}

/// 正向（AC-4 等价形态）：首次规范化时字段零变化 ⇒ `changed = []` ∧ `moved = 3` ∧
/// `write.content != source`（文本必变而 `changed` 仍空）。
#[test]
#[allow(non_snake_case)]
fn AC4首次规范化字段零变化文本仍变() {
    let temp = TempDir::new("reorder-ac4");
    let source = six_copy_source();
    let file = temp.write_model("01-core.toml", &source);
    let outcome = plan_element_upsert(
        temp.root(),
        &summary_spec("Desktop.Views.Changes.Flow", "视图"),
    )
    .expect("同值改档应成功");

    assert_eq!(outcome.changed, Vec::<String>::new(), "字段零变化");
    assert_eq!(outcome.reordered.moved, 3, "搬迁独立于字段面");
    assert_ne!(outcome.write.content, source, "首次规范化文本必变");
    assert_eq!(
        fs::read_to_string(&file).expect("读盘失败"),
        source,
        "plan 零写盘"
    );
}

/// 边界（AC-8）：新建文件分支 ⇒ `reordered == Reorder::default()`（新文件无历史错位）、
/// `write.content` 含表头计数行、`created = true`。
#[test]
fn plan_element_upsert新建文件分支零搬迁() {
    let temp = TempDir::new("reorder-fresh-file");
    temp.write_model("01-core.toml", CORE_SOURCE);
    let spec = ElementSpec {
        fqn: "App.Auth.Session".to_owned(),
        kind: Some(ElementKind::Module),
        file: Some("07-session.toml".to_owned()),
        create: true,
        ..Default::default()
    };
    let outcome = plan_element_upsert(temp.root(), &spec).expect("新建文件应成功");
    assert!(outcome.created, "新建分支");
    assert_eq!(outcome.reordered, Reorder::default(), "新文件无历史错位");
    assert!(
        outcome
            .write
            .content
            .starts_with("# 07-session（1 元素 / 0 关系）"),
        "新文件表头按写后重解析计数生成：{}",
        outcome.write.content
    );
}

/// 异常（AC-4）：脏副本 + 过期 `expect` ⇒ `Err(ExpectMismatch)` 且零 `write` 产出
///（规范化不得先于乐观锁；盘面字节零变化）。
#[test]
fn plan_element_upsert_expect先于规范化() {
    let temp = TempDir::new("reorder-expect-first");
    temp.write_model("01-core.toml", &six_copy_source());
    let before = temp.snapshot();
    let mut spec = summary_spec("Desktop.Views.Changes.Flow", "视图");
    spec.expect = Some("sha256:过期哈希".to_owned());
    let failure = plan_element_upsert(temp.root(), &spec).expect_err("过期 expect 应拒");
    assert_eq!(failure.kind, EditErrorKind::ExpectMismatch);
    assert_eq!(temp.snapshot(), before, "零落盘（规范化未先于乐观锁）");
}

/// 异常（AC-7）：源有子树错位（E2 违例：`App.Auth.Session` 被挤到 `App.Billing` 之后）
/// 时，一次合法元素 upsert 仍 `Ok`（美观问题 MUST NOT 升级为写入失败）；搬迁只报一块
/// `App.Auth.Session`、交付文本回规范序。
#[test]
#[allow(non_snake_case)]
fn 含E2违例源合法upsert仍Ok() {
    let temp = TempDir::new("reorder-e2-ok");
    temp.write_model("01-core.toml", E2_VIOLATION_SOURCE);
    let outcome = plan_element_upsert(temp.root(), &summary_spec("App.Billing", "计费"))
        .expect("错位源的合法写应 Ok");
    assert_eq!(outcome.changed, vec!["summary".to_owned()]);
    assert_eq!(outcome.reordered.moved, 1, "顺带搬迁照报（只搬一块）");
    assert_eq!(
        outcome.reordered.blocks,
        vec!["App.Auth.Session".to_owned()],
        "块名为被搬的后代（平局保留源序更早的 App.Billing）"
    );
    assert_eq!(
        header_order(&outcome.write.content),
        vec!["App", "App.Auth", "App.Auth.Session", "App.Billing"],
        "交付文本已成规范序"
    );
}

/// 异常（AC-7 源码锚）：自证链体内零 `normalize` 引用；`layout::normalize` 调用点恰 4
/// 处（4 × `apply_*`）；`mod.rs` / `layout.rs` 零 `assert!` / `debug_assert!` 序断言
///（机械断言只在测试侧）；`WriteOutcome` 声明序末位为 `reordered`。
#[test]
fn 源码锚自证链零触点且调用点恰四() {
    let source = include_str!("mod.rs");
    for signature in [
        "fn finish(",
        "fn verify_element(",
        "fn verify_inline_relations(",
        "fn verify_relation_count(",
        "fn verify_relation_absent(",
        "fn backfill_header_counts(",
    ] {
        let body = body_of(source, signature);
        assert!(
            !body.contains("normalize"),
            "{signature} 体内零 normalize 引用（不进自证链）"
        );
    }

    assert_eq!(
        source.matches("layout::normalize(").count(),
        4,
        "4 × `apply_*` 各调一次（plan 层不另调）"
    );
    for text in [source, include_str!("layout.rs")] {
        for forbidden in ["assert!", "debug_assert"] {
            assert!(
                !text.contains(forbidden),
                "序断言只在测试侧（零 `{forbidden}`）"
            );
        }
    }

    let counts = source
        .find("pub model: WriteCounts,")
        .expect("模型计数字段在案");
    let reordered = source
        .find("pub reordered: Reorder,")
        .expect("reordered 字段在案");
    assert!(counts < reordered, "WriteOutcome 末位为 reordered");
}

/// 产品源码的一段函数体（`signature` 起至其后首个行首 `}`）。
fn body_of<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("{signature} 应在产品源码内"));
    let rest = &source[start..];
    let end = rest.find("\n}\n").unwrap_or(rest.len());
    &rest[..end]
}

/// 回归（AC-6 / AC-9）：搬迁不产诊断、不改计数——写后重解析的诊断集合、元素 / 关系
/// 计数与写前逐项一致，`warnings` 不因搬迁新增。
#[test]
fn 搬迁不产诊断且计数逐项不变() {
    let temp = TempDir::new("reorder-diagnostics");
    let source = six_copy_source();
    temp.write_model("01-core.toml", &source);
    let before = model_of(&source);
    let outcome = plan_element_upsert(
        temp.root(),
        &summary_spec("Desktop.Views.Changes.Flow", "视图"),
    )
    .expect("同值改档应成功");

    let parsed = TomlParser::parse(&outcome.write.content);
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

/// 回归（D-10 / R-2）：既有夹具按序归类——合规夹具一律 no-op（`untouched == source`）；
/// `SPLIT_GROUP_SOURCE` 判为 R1 违例（并回一块）；`E2_VIOLATION_SOURCE` 判为 E2 违例
///（子树错位一块）。
#[test]
fn 既有夹具按序归类() {
    for (tag, source) in [
        ("CORE_SOURCE", CORE_SOURCE),
        ("HEADER_SOURCE", HEADER_SOURCE),
        ("FIELDS_SOURCE", FIELDS_SOURCE),
        ("COLLECTION_SOURCE", COLLECTION_SOURCE),
        ("DELETE_SOURCE", DELETE_SOURCE),
        ("APIS_SOURCE", APIS_SOURCE),
        ("RELATION_PLAN_SOURCE", RELATION_PLAN_SOURCE),
        ("TWO_ELEMENTS_SOURCE", TWO_ELEMENTS_SOURCE),
        ("SUBTREE_SOURCE", SUBTREE_SOURCE),
        ("SPLIT_FROM_SOURCE", SPLIT_FROM_SOURCE),
        ("SPLIT_RELATION_SOURCE", SPLIT_RELATION_SOURCE),
        ("DUPLICATED_IN_SOURCE", DUPLICATED_IN_SOURCE),
        ("DUPLICATED_APP_SOURCE", DUPLICATED_APP_SOURCE),
        ("DUPLICATED_FRONTEND_SOURCE", DUPLICATED_FRONTEND_SOURCE),
        ("IDENTITY_APP_SOURCE", IDENTITY_APP_SOURCE),
        ("IDENTITY_FRONTEND_SOURCE", IDENTITY_FRONTEND_SOURCE),
    ] {
        let mut document: DocumentMut = source.parse().expect("夹具应可解析");
        assert_eq!(
            normalize(&mut document),
            Reorder::default(),
            "{tag} 应判为合规序"
        );
        assert_eq!(document.to_string(), source, "{tag} 零字节差异");
    }

    let mut document: DocumentMut = SPLIT_GROUP_SOURCE.parse().expect("夹具应可解析");
    assert_eq!(
        normalize(&mut document),
        Reorder {
            moved: 1,
            blocks: vec!["A".to_owned()],
        },
        "SPLIT_GROUP_SOURCE 判为 R1 违例（并回一块）"
    );

    let mut document: DocumentMut = E2_VIOLATION_SOURCE.parse().expect("夹具应可解析");
    assert_eq!(
        normalize(&mut document),
        Reorder {
            moved: 1,
            blocks: vec!["App.Auth.Session".to_owned()],
        },
        "E2_VIOLATION_SOURCE 判为 E2 违例（子树错位一块）"
    );
    assert_eq!(
        header_order(&document.to_string()),
        vec!["App", "App.Auth", "App.Auth.Session", "App.Billing"],
        "规范化后收成子树连续"
    );
}

/// 边界（AC-8）：`Reorder` / `REORDER_BLOCKS_CAP` 经 **crate 根**可达（编译期即判据，
/// 任一名字离场即编译失败）；crate 根 `edit` 出口分组块含这两项。
#[test]
fn crate根出口补两项且编译面可达() {
    let source = include_str!("../lib.rs");
    assert!(source.contains("pub use edit::{"), "edit 出口分组块在案");
    for name in ["Reorder", "REORDER_BLOCKS_CAP"] {
        assert!(source.contains(name), "crate 根出口含 `{name}`");
    }
    assert_eq!(crate::REORDER_BLOCKS_CAP, 8, "上限单点经 crate 根可达");
    let construct: fn(usize, Vec<String>) -> Reorder = crate::Reorder::of;
    assert_eq!(
        construct(9, vec!["A".to_owned()]).moved,
        9,
        "`Reorder::of` 经 crate 根可达且 moved 保真"
    );
    assert_eq!(
        EditErrorKind::ALL.len(),
        23,
        "判据族值集逐字不变（零新增变体）"
    );
}

/// 边界（源码锚）：`layout_test` 与 `mod_test` 同级登记且位序在前；`WriteOutcome` 的
/// `reordered` 字段在案。
#[test]
fn layout测试登记在册且与mod平级() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("mod layout_test;").count(),
        1,
        "layout_test 登记恰一处"
    );
    let layout = source.find("mod layout_test;").expect("登记在案");
    let module_test = source.find("mod mod_test;").expect("既有登记在案");
    assert!(layout < module_test, "layout_test 位序在 mod_test 之前");
    assert!(
        source.contains("pub reordered: Reorder,"),
        "WriteOutcome 末位字段在案"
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
    temp.write_model("01-core.toml", ROOT_PLAN_SOURCE);
    let spec = ElementSpec {
        fqn: "App.Billing".to_owned(),
        path: Some(vec!["src/auth".to_owned()]),
        ..Default::default()
    };

    let plan = plan_element_upsert(temp.root(), &spec).expect("改 path 应成功");
    assert_eq!(plan.changed, vec!["path".to_owned()], "只 `path` 一项变化");
    assert!(
        plan.write.content.contains("src/auth"),
        "待落盘全文含新 path：\n{}",
        plan.write.content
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
    temp.write_model("01-core.toml", ROOT_PLAN_SOURCE);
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
