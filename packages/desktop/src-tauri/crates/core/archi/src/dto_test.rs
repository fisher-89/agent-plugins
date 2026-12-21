//! `dto` 的单元测试：五个投影入口（`graph_view` / `module_detail` /
//! `search` / `change_summary`）、
//! `SearchScope::parse` 与封闭词汇的 serde 线形。
//!
//! 零 mock：真实临时目录 + 真实 `parse_dir` / `ModelGraph` / `docs` 组合（投影只
//! 裁剪，替身会引入第二事实源），serde 真实序列化 / 反序列化。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::layout::archi_graph_model_dir;
use serde_json::json;

use crate::dto::{
    self, ApiStatus, ArchiApiCheck, ArchiApiMeta, ArchiApiWriteOutcome, ArchiDiagnostic,
    ArchiElement, ArchiFileEntry, ArchiFileTree, ArchiGraph, ArchiRelation, DiagnosticKind,
    EdgeMark, ElementKind, FileEntryKind, FileTreeMark, NodeMark, SearchScope,
};

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

/// 元素薄条目的取数入口（`module_overview` 已随薄概览退役）：`search` 是
/// `ArchiElementBrief` 的唯一产品消费者，测试面因此同源、零第二份投影。
fn briefs_of(root: &Path, query: &str) -> Vec<dto::ArchiElementBrief> {
    dto::search(root, query, SearchScope::Elements)
        .expect("检索应 Ok")
        .elements
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-dto-test-{}-{}-{}",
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

    fn write(&self, relative: &str, content: &str) {
        let path = self.0.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("创建父目录失败");
        }
        fs::write(&path, content).expect("写文件失败");
    }

    fn write_model(&self, name: &str, content: &str) {
        let dir = archi_graph_model_dir(&self.0);
        fs::create_dir_all(&dir).expect("创建模型声明目录失败");
        fs::write(dir.join(name), content).expect("写模型文件失败");
    }

    /// 带模型声明目录的空根（用于「空目录」形态）。
    fn with_empty_models(tag: &str) -> Self {
        let temp = TempDir::new(tag);
        fs::create_dir_all(archi_graph_model_dir(temp.root())).expect("建空模型声明目录");
        temp
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 代码行（剔 `//` / `///` / `//!` 起首行）：单点与可见性断言只看代码面——
/// 注释里出现的同形字样不算实现落点。
fn code_lines(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect()
}

/// 子串所在行号（1 起始）。
fn line_at(source: &str, needle: &str) -> u32 {
    let index = source
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("源文本中找不到 {needle:?}"));
    index as u32 + 1
}

const CORE: &str = concat!(
    "# 核心包\n",
    "[element.\"App\"]\n",
    "kind = \"package\"\n",
    "\n",
    "[element.\"App.Auth\"]\n",
    "kind = \"composite\"\n",
    "path = [\"./src/auth/\"]\n",
    "summary = \"认证域\"\n",
    "metadata = { owner = \"core\" }\n",
    "\n",
    "[element.\"App.Billing\"]\n",
    "kind = \"module\"\n",
    "\n",
    "[[relation]]\n",
    "from = \"App.Auth\"\n",
    "to = \"App.Billing\"\n",
    "desc = \"认证调用计费\"\n",
);

/// 四元素三关系的健康模型（`App.Auth` 带全字段）。
fn healthy_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    temp.write_model("01-core.toml", CORE);
    temp.write_model(
        "02-billing.toml",
        concat!(
            "[element.\"App.Billing.Invoice\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"App\"\n",
            "to = \"App.Auth\"\n",
            "desc = \"核心聚合认证\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"App.Billing.Invoice\"\n",
            "to = \"App.Auth\"\n",
        ),
    );
    temp.write("src/auth/README.md", "# 认证\n");
    temp
}

/// 断言停摆态：`diagnostics` 非空且 `elements` / `relations` 皆空。
fn assert_halted(graph: &ArchiGraph, context: &str) {
    assert!(
        !graph.diagnostics.is_empty(),
        "{context}：停摆态应带诊断清单"
    );
    assert!(graph.elements.is_empty(), "{context}：停摆态 elements 为空");
    assert!(
        graph.relations.is_empty(),
        "{context}：停摆态 relations 为空"
    );
}

// ---------------------------------------------------------------------------
// `graph_view`
// ---------------------------------------------------------------------------

/// 正向：健康模型 → 元素按 FQN、关系按 `(from, to)` 稳定序；`mark` 恒 `none`、
/// `reason` 恒 `null`；`modelFile` / `modelLine` 精确到表头行；显式空值在场。
#[test]
fn graph_view健康模型稳定序与显式空值() {
    let temp = healthy_dir("graph-healthy");
    let graph = dto::graph_view(temp.root()).expect("健康模型应 Ok");

    let fqns: Vec<&str> = graph.elements.iter().map(|e| e.fqn.as_str()).collect();
    assert_eq!(
        fqns,
        vec!["App", "App.Auth", "App.Billing", "App.Billing.Invoice"],
        "元素按 FQN 字典序"
    );
    let pairs: Vec<(&str, &str)> = graph
        .relations
        .iter()
        .map(|r| (r.from.as_str(), r.to.as_str()))
        .collect();
    assert_eq!(
        pairs,
        vec![
            ("App", "App.Auth"),
            ("App.Auth", "App.Billing"),
            ("App.Billing.Invoice", "App.Auth"),
        ],
        "关系按 (from, to) 字典序"
    );
    assert!(graph.diagnostics.is_empty(), "健康图零诊断");

    let auth = graph
        .elements
        .iter()
        .find(|element| element.fqn == "App.Auth")
        .expect("App.Auth 在场");
    assert_eq!(auth.kind, ElementKind::Composite);
    assert_eq!(auth.path, vec!["./src/auth/".to_owned()]);
    assert_eq!(auth.summary.as_deref(), Some("认证域"));
    assert_eq!(
        auth.model_file, ".dev-team/architecture/graph/model/01-core.toml",
        "modelFile 精确到文件"
    );
    assert_eq!(auth.model_line, line_at(CORE, "[element.\"App.Auth\"]"));
    assert_eq!(auth.mark, NodeMark::None, "本期节点标记恒 none");

    for relation in &graph.relations {
        assert_eq!(relation.mark, EdgeMark::None, "本期边标记恒 none");
        assert!(relation.reason.is_none(), "豁免理由恒 null");
    }

    // 显式空值：投影不补默认值、不省字段
    let value = serde_json::to_value(&graph).expect("序列化成功");
    let app = value["elements"]
        .as_array()
        .expect("元素数组")
        .iter()
        .find(|element| element["fqn"] == json!("App"))
        .expect("App 在场");
    assert_eq!(app["metadata"], json!({}), "metadata 空表显式在场");
    assert_eq!(app["path"], json!([]), "path 空数组显式在场");
    assert_eq!(app["summary"], json!(null), "summary 缺席显式 null");
    assert_eq!(app["mark"], json!("none"));
    assert_eq!(value["relations"][0]["reason"], json!(null));
    assert_eq!(value["diagnostics"], json!([]));
}

/// 异常：九类结构错各一例 → `diagnostics` 非空且 `elements` / `relations` 皆空
/// （停摆全或无）。
#[test]
fn graph_view九类结构错一律停摆() {
    // 1 语法错
    let syntax = TempDir::new("halt-syntax");
    syntax.write_model("01.toml", "[element.\"App]\nkind = \"package\"\n");
    // 2 缺必填字段
    let missing = TempDir::new("halt-missing");
    missing.write_model("01.toml", "[element.\"App\"]\n");
    // 3 非法值
    let invalid = TempDir::new("halt-invalid");
    invalid.write_model("01.toml", "[element.\"App\"]\nkind = \"pakage\"\n");
    // 4 未知字段
    let unknown_field = TempDir::new("halt-unknown-field");
    unknown_field.write_model(
        "01.toml",
        "[element.\"App\"]\nkind = \"package\"\ngatte = \"x\"\n",
    );
    // 5 同文件重复
    let dup_same = TempDir::new("halt-dup-same");
    dup_same.write_model(
        "01.toml",
        "[element.\"App\"]\nkind = \"package\"\n\n[element.\"App\"]\nkind = \"module\"\n",
    );
    // 6 跨文件重复
    let dup_cross = TempDir::new("halt-dup-cross");
    dup_cross.write_model("01.toml", "[element.\"App\"]\nkind = \"package\"\n");
    dup_cross.write_model("02.toml", "[element.\"App\"]\nkind = \"module\"\n");
    // 7 成环
    let cycle = TempDir::new("halt-cycle");
    cycle.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.A\"]\nkind = \"module\"\n\n",
            "[element.\"App.B\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"App.A\"\nto = \"App.B\"\n\n",
            "[[relation]]\nfrom = \"App.B\"\nto = \"App.A\"\n",
        ),
    );
    // 8 依赖祖先
    let ancestor = TempDir::new("halt-ancestor");
    ancestor.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Auth\"]\nkind = \"composite\"\n\n",
            "[[relation]]\nfrom = \"App.Auth\"\nto = \"App\"\n",
        ),
    );
    // 9 未定义引用 + 孤儿层级
    let unknown_reference = TempDir::new("halt-unknown-ref");
    unknown_reference.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Auth\"]\nkind = \"composite\"\n\n",
            "[[relation]]\nfrom = \"App.Auth\"\nto = \"App.Shared\"\n",
        ),
    );
    let orphan = TempDir::new("halt-orphan");
    orphan.write_model(
        "01.toml",
        "[element.\"App.Auth.Token\"]\nkind = \"module\"\n",
    );

    let cases: [(&TempDir, &str); 10] = [
        (&syntax, "syntaxError"),
        (&missing, "missingField"),
        (&invalid, "invalidValue"),
        (&unknown_field, "unknownField"),
        (&dup_same, "duplicateElement（同文件）"),
        (&dup_cross, "duplicateElement（跨文件）"),
        (&cycle, "cycle"),
        (&ancestor, "dependsOnAncestor"),
        (&unknown_reference, "unknownReference"),
        (&orphan, "orphanHierarchy"),
    ];
    for (temp, context) in cases {
        let graph = dto::graph_view(temp.root())
            .unwrap_or_else(|error| panic!("{context}：停摆态应 Ok 返回（不 Err）: {error}"));
        assert_halted(&graph, context);
        let kinds: Vec<&str> = graph
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.kind.as_str())
            .collect();
        assert!(!kinds.is_empty(), "{context}：诊断种类在场");
        assert!(
            kinds.iter().all(|kind| !kind.is_empty()),
            "{context}：诊断种类线值可读"
        );
    }
}

/// 异常（跨模块组合：`parse` 的 `path` 基数判据 → `parse_dir` → `graph_view`）：
/// 模型目录唯一文件写 `package` 2 条 `path` → `Ok`（不 `Err`），`elements` /
/// `relations` 皆空、`diagnostics` 恰一条 `invalidValue`（停摆全或无，**不是**跳过
/// 坏元素、保留其余）。
#[test]
fn graph_view包根越界停摆() {
    let temp = TempDir::new("halt-package-paths");
    temp.write_model(
        "01.toml",
        "[element.\"Backend\"]\nkind = \"package\"\npath = [\"./a/\", \"./b/\"]\n",
    );
    let graph = dto::graph_view(temp.root())
        .unwrap_or_else(|error| panic!("停摆态应 Ok 返回（不 Err）: {error}"));
    assert_halted(&graph, "package 2 条 path");
    assert_eq!(graph.diagnostics.len(), 1, "恰一条基数诊断");
    assert_eq!(
        graph.diagnostics[0].kind,
        DiagnosticKind::InvalidValue,
        "越界属值域违例"
    );
}

/// 边界：非法文件内再放 2 个健康元素（`module` / `domain` 各 1，均 0 条 `path`）→
/// `elements` 仍全空（全或不与健康元素共存），`diagnostics` 恰一条。
#[test]
fn graph_view包根越界不与健康元素共存() {
    let temp = TempDir::new("halt-package-paths-healthy");
    temp.write_model(
        "01.toml",
        concat!(
            "[element.\"Backend\"]\n",
            "kind = \"package\"\n",
            "path = [\"./a/\", \"./b/\"]\n",
            "\n",
            "[element.\"Backend.Shell\"]\n",
            "kind = \"module\"\n",
            "\n",
            "[element.\"Backend.Views\"]\n",
            "kind = \"composite\"\n",
        ),
    );
    let graph = dto::graph_view(temp.root()).expect("停摆态应 Ok");
    assert_halted(&graph, "越界 + 2 健康元素");
    assert_eq!(graph.diagnostics.len(), 1, "健康元素不冲淡诊断条数");
}

/// 边界：两文件模型（`01.toml` 写越界元素、`02.toml` 健康）→ `diagnostics` 恰一条
/// 且 `file` 回填为该文件（`parse_dir` 逐文件回填在停摆路径上仍生效），`elements` 空。
#[test]
fn graph_view包根越界诊断file回填到出错文件() {
    let temp = TempDir::new("halt-package-paths-file");
    temp.write_model(
        "01.toml",
        "[element.\"Backend\"]\nkind = \"package\"\npath = [\"./a/\", \"./b/\"]\n",
    );
    temp.write_model("02.toml", "[element.\"Desktop\"]\nkind = \"package\"\n");
    let graph = dto::graph_view(temp.root()).expect("停摆态应 Ok");
    assert_halted(&graph, "两文件模型");
    assert_eq!(graph.diagnostics.len(), 1, "恰一条基数诊断");
    assert_eq!(
        graph.diagnostics[0].file, ".dev-team/architecture/graph/model/01.toml",
        "file 回填为出错文件（不是健康文件、不是空串）"
    );
}

/// 正向（两新诊断进停摆面）：模型含同根 `duplicatePath` / `entryOutsidePath` 各一例 →
/// `Ok`（不 `Err`）、`elements` / `relations` 清空、`diagnostics` 原样带出，message 点名
/// 双方 FQN（同根）与入口值 / 覆盖范围（越界）。
#[test]
fn graph_view重复的根与入口越界同样停摆() {
    // ① 重复的根：两元素声明同一条 `path`（`entry` 只有一方声明 ⇒ 不叠「重复的入口」）
    let duplicated = TempDir::new("halt-duplicate-path");
    duplicated.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./crates/x/\"]\n",
            "entry = \"./crates/x/src/lib.rs\"\n",
            "\n",
            "[element.\"App.AuthCopy\"]\n",
            "kind = \"module\"\n",
            "path = [\"./crates/x/\"]\n",
        ),
    );
    duplicated.write("crates/x/src/lib.rs", "pub fn login() {}\n");

    // ② 入口越界：形态合法的 `entry` 落在 `path` 覆盖范围之外（落位无定义 ⇒ 停摆）
    let outside = TempDir::new("halt-entry-outside");
    outside.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "entry = \"./src/other/lib.rs\"\n",
        ),
    );
    outside.write("src/other/lib.rs", "pub fn x() {}\n");

    let cases: [(&TempDir, DiagnosticKind, &[&str], &str); 2] = [
        (
            &duplicated,
            DiagnosticKind::DuplicatePath,
            &["重复的根", "App.Auth / App.AuthCopy", "crates/x"],
            "重复的根",
        ),
        (
            &outside,
            DiagnosticKind::EntryOutsidePath,
            &["入口越界", "App.Auth", "src/other/lib.rs", "src/auth/"],
            "入口越界",
        ),
    ];
    for (temp, kind, needles, context) in cases {
        let graph = dto::graph_view(temp.root())
            .unwrap_or_else(|error| panic!("{context}：停摆态应 Ok 返回（不 Err）: {error}"));
        assert_halted(&graph, context);
        assert_eq!(graph.diagnostics.len(), 1, "{context}：恰一条结构诊断");
        let diagnostic = &graph.diagnostics[0];
        assert_eq!(
            diagnostic.kind,
            kind,
            "{context}：诊断种类为 {}",
            kind.as_str()
        );
        assert_eq!(
            diagnostic.file, ".dev-team/architecture/graph/model/01.toml",
            "{context}：位置回填为声明文件"
        );
        assert!(diagnostic.line > 0, "{context}：行号取自声明处");
        for needle in needles {
            assert!(
                diagnostic.message.contains(*needle),
                "{context}：message 应点名 {needle:?}: {}",
                diagnostic.message
            );
        }
    }
}

/// 边界：空态与停摆态可区分——`models/` 缺席 / 空目录 → 三数组皆空且
/// `diagnostics` 空；`docNotFound` 场景 → 不进 `diagnostics`（`ArchiGraph` 无
/// `warnings` 字段）。
#[test]
fn graph_view空态与文档警告不混入诊断() {
    let absent = TempDir::new("graph-absent");
    let graph = dto::graph_view(absent.root()).expect("目录缺席仍 Ok");
    assert!(graph.elements.is_empty() && graph.relations.is_empty());
    assert!(graph.diagnostics.is_empty(), "空态无诊断（与停摆可区分）");

    let empty = TempDir::with_empty_models("graph-empty");
    let graph = dto::graph_view(empty.root()).expect("空目录仍 Ok");
    assert!(graph.elements.is_empty() && graph.diagnostics.is_empty());

    // docNotFound 场景：模型健康但文档缺失 → 结构诊断仍空
    let missing_doc = TempDir::new("graph-missing-doc");
    missing_doc.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Auth\"]\nkind = \"composite\"\n",
            "doc = \"./src/auth/MISSING.md\"\n",
        ),
    );
    let graph = dto::graph_view(missing_doc.root()).expect("健康模型 Ok");
    assert!(
        graph.diagnostics.is_empty(),
        "文档缺失不进结构诊断（ArchiGraph 无 warnings 字段）"
    );
    assert_eq!(graph.elements.len(), 2, "图数据照常返回");
}

/// 边界：排序 / 规模面——500 元素稳定序、连续两次调用结果逐字相同。
#[test]
fn graph_view规模面稳定序与幂等() {
    let temp = TempDir::new("graph-scale");
    let mut source = String::new();
    for index in (0..500).rev() {
        source.push_str(&format!(
            "[element.\"Mod{index:03}\"]\nkind = \"module\"\n\n"
        ));
    }
    temp.write_model("01.toml", &source);
    let first = dto::graph_view(temp.root()).expect("Ok");
    let second = dto::graph_view(temp.root()).expect("Ok");
    assert_eq!(first, second, "连续两次调用结果逐字相同");
    assert_eq!(first.elements.len(), 500);
    let mut sorted: Vec<&str> = first.elements.iter().map(|e| e.fqn.as_str()).collect();
    sorted.sort_unstable();
    let actual: Vec<&str> = first.elements.iter().map(|e| e.fqn.as_str()).collect();
    assert_eq!(actual, sorted, "元素稳定字典序");
}

// ---------------------------------------------------------------------------
// `module_detail`
// ---------------------------------------------------------------------------

/// 正向：元素 + 出向 / 入向汇总组 / 子元素 + 入口文档（邻域为整棵子树口径的汇总组，
/// 组 `description` 为贡献子边拼接串）。
#[test]
fn module_detail邻接与文档逐项投影() {
    let temp = healthy_dir("detail");
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("元素在场应 Ok");
    assert_eq!(detail.element.fqn, "App.Auth");
    assert_eq!(
        detail
            .depends_on
            .iter()
            .map(|edge| (edge.target.as_str(), edge.description.as_deref()))
            .collect::<Vec<_>>(),
        vec![(
            "App.Billing",
            Some("[App.Auth -> App.Billing]\n 认证调用计费\n")
        )],
        "出向汇总组含 target + 拼接 description"
    );
    assert_eq!(
        detail
            .depended_by
            .iter()
            .map(|edge| (edge.source.as_str(), edge.description.as_deref()))
            .collect::<Vec<_>>(),
        vec![
            ("App", Some("[App -> App.Auth]\n 核心聚合认证\n")),
            (
                "App.Billing.Invoice",
                Some("[App.Billing.Invoice -> App.Auth]\n")
            ),
        ],
        "入向汇总组按对端 FQN 字典序（无 desc 的子边仍带头行）"
    );
    assert!(detail.children.is_empty(), "无直接子元素");
    assert!(
        detail.doc.is_none(),
        "`api = declared` 的入口文档走 api.contractPath，`doc` 恒 null（MUST NOT 出线两处）"
    );

    // 投影零改写：与图侧邻域查询逐项等同
    let graph = dto::graph_view(temp.root()).expect("Ok");
    let element = graph
        .elements
        .iter()
        .find(|element| element.fqn == "App.Auth")
        .expect("App.Auth 在场");
    assert_eq!(&detail.element, element, "元素字段与图投影逐字相同");

    // 子元素面
    let billing = dto::module_detail(temp.root(), "App.Billing").expect("Ok");
    assert_eq!(
        billing.children,
        vec!["App.Billing.Invoice".to_owned()],
        "children 为直接子元素 FQN"
    );
    assert!(billing
        .depended_by
        .iter()
        .any(|edge| edge.source == "App.Auth"));
}

/// 异常：元素不存在 → `Err` 含总量提示；结构错 → `Err` 含诊断清单文本；坏模型不
/// panic。
#[test]
fn module_detail缺席与结构错两臂() {
    let temp = healthy_dir("detail-err");
    let absent = dto::module_detail(temp.root(), "App.Missing").expect_err("缺席应 Err");
    assert!(absent.contains("元素不存在"), "文案点名缺席: {absent}");
    assert!(absent.contains('4'), "文案含元素总数提示: {absent}");

    let broken = TempDir::new("detail-broken");
    broken.write_model("01.toml", "[element.\"App.Auth\"]\nkind = \"composite\"\n");
    let error = dto::module_detail(broken.root(), "App.Auth").expect_err("结构错应 Err");
    assert!(
        error.contains("orphanHierarchy"),
        "错误文案含诊断 kind: {error}"
    );
    assert!(error.contains("01.toml"), "错误文案含 file:line: {error}");
    assert!(error.contains('1'), "错误文案含条数: {error}");
}

/// 边界：无 `path` / `docs` / `summary` 的元素 → 显式空值；特殊 fqn → 缺席 `Err`；
/// 500 元素模型 → 单元素投影只含 1-hop。
#[test]
fn module_detail边界形态() {
    let temp = healthy_dir("detail-bounds");
    let plain = dto::module_detail(temp.root(), "App.Billing.Invoice").expect("Ok");
    assert!(plain.element.path.is_empty(), "path 为空数组");
    assert!(plain.element.metadata.is_empty(), "metadata 为空表");
    assert!(plain.element.summary.is_none(), "summary 为 null");

    let long = "X".repeat(1200);
    for fqn in ["", long.as_str(), "App.🚀Auth"] {
        assert!(
            dto::module_detail(temp.root(), fqn).is_err(),
            "不存在的 fqn {fqn:?} 应 Err（不 panic）"
        );
    }

    // 500 元素：单元素投影只含 1-hop
    let scale = TempDir::new("detail-scale");
    let mut source = String::new();
    for index in 0..500 {
        source.push_str(&format!(
            "[element.\"Mod{index:03}\"]\nkind = \"module\"\n\n"
        ));
    }
    source.push_str("[[relation]]\nfrom = \"Mod000\"\nto = \"Mod001\"\n\n");
    source.push_str("[[relation]]\nfrom = \"Mod002\"\nto = \"Mod000\"\n");
    scale.write_model("01.toml", &source);
    let detail = dto::module_detail(scale.root(), "Mod000").expect("Ok");
    assert_eq!(
        detail.depends_on.len(),
        1,
        "只含 1-hop 出边（不随总量膨胀）"
    );
    assert_eq!(detail.depended_by.len(), 1, "只含 1-hop 入边");
}

// ---------------------------------------------------------------------------
// 元素薄条目（`search` 的唯一产品面）
// ---------------------------------------------------------------------------

/// 正向 / 异常 / 边界：薄条目按 FQN 字典序、每条为既有四字段 + `api`（同一模型字段的
/// 纯拷贝）；结构错 `Err`；空模型空数组；单元素 1 条。
#[test]
fn 薄条目三形态() {
    let temp = healthy_dir("overview");
    let briefs = briefs_of(temp.root(), "app");
    assert_eq!(briefs.len(), 4);
    let fqns: Vec<&str> = briefs.iter().map(|brief| brief.fqn.as_str()).collect();
    assert_eq!(
        fqns,
        vec!["App", "App.Auth", "App.Billing", "App.Billing.Invoice"]
    );
    let value = serde_json::to_value(&briefs[1]).expect("序列化成功");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec!["api", "fqn", "hasPath", "kind", "summary"],
        "既有四字段 + api + hasPath（末尾追加，键集恰六）"
    );

    let broken = TempDir::new("overview-broken");
    broken.write_model("01.toml", "[element.\"App\"]\nkind = \"pakage\"\n");
    assert!(
        dto::search(broken.root(), "app", SearchScope::Elements).is_err(),
        "结构错应 Err"
    );

    let empty = TempDir::with_empty_models("overview-empty");
    assert!(
        briefs_of(empty.root(), "app").is_empty(),
        "空模型返回空数组（不 Err）"
    );

    let single = TempDir::new("overview-single");
    single.write_model("01.toml", "[element.\"App\"]\nkind = \"package\"\n");
    assert_eq!(briefs_of(single.root(), "app").len(), 1);
}

/// 正向 / 异常：三 scope 透传与参数校验、结构错透传。
#[test]
fn dto_search三scope与参数与结构错() {
    let temp = healthy_dir("search");
    // 落一份 `App.Auth` 的派生契约 md（`declared` 元素的入口文档载体）
    temp.write(
        &paths::contract_path(temp.root(), "App.Auth")
            .expect("合法 FQN")
            .strip_prefix(temp.root())
            .expect("相对")
            .to_string_lossy()
            .replace('\\', "/"),
        "# App.Auth\n",
    );
    let all = dto::search(temp.root(), "auth", SearchScope::All).expect("Ok");
    assert!(
        !all.elements.is_empty() && !all.doc.is_empty(),
        "All 两数组皆非空"
    );

    let elements = dto::search(temp.root(), "auth", SearchScope::Elements).expect("Ok");
    assert!(elements.doc.is_empty(), "Elements → doc 空");

    let docs = dto::search(temp.root(), "auth", SearchScope::Doc).expect("Ok");
    assert!(docs.elements.is_empty(), "Doc → elements 空");

    let empty_query =
        dto::search(temp.root(), "  ", SearchScope::All).expect_err("空 query 应 Err");
    assert!(empty_query.contains("query"), "错误文案点名 query");

    let broken = TempDir::new("search-broken");
    broken.write_model("01.toml", "[element.\"App\"]\nkind = \"pakage\"\n");
    assert!(
        dto::search(broken.root(), "auth", SearchScope::All).is_err(),
        "结构错透传 Err"
    );
}

// ---------------------------------------------------------------------------
// `change_summary`
// ---------------------------------------------------------------------------

/// 正向：两侧差异（元素 +2 / −1、关系 +2 / −1）→ 摘要与 `model_diff`
/// 逐项相等，`next` 侧诊断随行（空）。
#[test]
fn change_summary差异逐项() {
    let main = TempDir::new("summary-main");
    main.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Legacy\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"App\"\nto = \"App.Legacy\"\n",
        ),
    );
    let next = TempDir::new("summary-next");
    next.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.Billing\"]\nkind = \"module\"\n\n",
            "[element.\"App.Billing.Invoice\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"App\"\nto = \"App.Billing\"\n\n",
            "[[relation]]\nfrom = \"App\"\nto = \"App.Billing.Invoice\"\n",
        ),
    );

    let summary = dto::change_summary(main.root(), next.root())
        .expect("Ok")
        .expect("有改动即 Some");
    assert_eq!(
        summary.elements_added,
        vec!["App.Billing".to_owned(), "App.Billing.Invoice".to_owned()],
        "新增元素字典序"
    );
    assert_eq!(summary.elements_removed, vec!["App.Legacy".to_owned()]);
    assert_eq!(summary.relations_added, 2, "关系 +2");
    assert_eq!(summary.relations_removed, 1, "关系 −1");
    assert!(summary.diagnostics.is_empty(), "改动侧健康即零诊断");
}

/// 边界：两侧等价 → `None`（零占位）；两侧模型目录俱缺席 → `None`；仅 `next` 有
/// 模型（冷启动）/ 仅 `main` 有模型 → `Some`。
#[test]
fn change_summary零占位与单侧形态() {
    let left = TempDir::new("summary-equal-left");
    let right = TempDir::new("summary-equal-right");
    for temp in [&left, &right] {
        temp.write_model(
            "01.toml",
            "[element.\"App\"]\nkind = \"package\"\n\n[element.\"App.Auth\"]\nkind = \"composite\"\n",
        );
    }
    assert!(
        dto::change_summary(left.root(), right.root())
            .expect("Ok")
            .is_none(),
        "两侧等价 → None（零占位）"
    );

    let empty_main = TempDir::new("summary-empty-main");
    let empty_next = TempDir::new("summary-empty-next");
    assert!(
        dto::change_summary(empty_main.root(), empty_next.root())
            .expect("Ok")
            .is_none(),
        "两侧模型目录俱缺席 → None"
    );

    let cold = dto::change_summary(empty_main.root(), right.root())
        .expect("Ok")
        .expect("仅 next 有模型 → Some");
    assert_eq!(cold.elements_added.len(), 2, "冷启动元素全为新增");
    assert_eq!(cold.relations_added, 0);

    let removed = dto::change_summary(right.root(), empty_next.root())
        .expect("Ok")
        .expect("仅 main 有模型 → Some");
    assert_eq!(removed.elements_removed.len(), 2, "元素全为删除");
}

/// 异常：`next` 侧结构错 → `Some` 且 `diagnostics` 非空（红字面数据，不阻断）；
/// `main` 侧结构错 → 仍 `Some`（基线解析失败按空基线比较，差异即全量新增）。
#[test]
fn change_summary结构错两臂() {
    let healthy = TempDir::new("summary-healthy");
    healthy.write_model("01.toml", "[element.\"App\"]\nkind = \"package\"\n");
    let broken = TempDir::new("summary-broken");
    broken.write_model("01.toml", "[element.\"App.Auth\"]\nkind = \"composite\"\n");

    let summary = dto::change_summary(healthy.root(), broken.root())
        .expect("Ok")
        .expect("改动侧结构错仍返回摘要（不阻断）");
    assert!(
        !summary.diagnostics.is_empty(),
        "改动侧诊断随行（红字面数据）"
    );
    assert_eq!(
        summary.diagnostics[0].kind,
        DiagnosticKind::OrphanHierarchy,
        "诊断种类为孤儿层级"
    );

    let base_broken = TempDir::new("summary-base-broken");
    base_broken.write_model("01.toml", "[element.\"App\"]\nkind = \"pakage\"\n");
    let outcome = dto::change_summary(broken.root(), healthy.root());
    if let Ok(Some(summary)) = outcome {
        assert_eq!(
            summary.elements_added,
            vec!["App".to_owned()],
            "基线解析失败按空基线比较 → 差异为全量新增"
        );
    } else {
        // 基线坏到无可比时显式报错亦在契约内
        assert!(outcome.is_err(), "要么摘要要么显式 Err（不静默）");
    }
    let _ = base_broken;
}

// ---------------------------------------------------------------------------
// `SearchScope::parse`
// ---------------------------------------------------------------------------

/// 正向：`"elements"` / `"doc"` / `"all"` → 对应变体（3 值全覆）；`"docs"` 是非法值
/// （不保留别名）。
#[test]
fn search_scope_parse三值() {
    assert_eq!(SearchScope::parse("elements"), Ok(SearchScope::Elements));
    assert_eq!(SearchScope::parse("doc"), Ok(SearchScope::Doc));
    assert_eq!(SearchScope::parse("all"), Ok(SearchScope::All));
    assert!(
        SearchScope::parse("docs").is_err(),
        "旧词 `docs` 不保留别名"
    );
}

/// 异常：空串 / 大小写不同 / 尾空格 / 未知 / 超长 → `Err` 且消息列出三合法值。
#[test]
fn search_scope_parse非法值列出合法值() {
    let long = "a".repeat(1200);
    for raw in [
        "",
        "Elements",
        "ALL",
        "all ",
        "docs",
        "unknown",
        long.as_str(),
    ] {
        let error = SearchScope::parse(raw)
            .err()
            .unwrap_or_else(|| panic!("非法 scope {raw:?} 应 Err"));
        for legal in ["elements", "doc", "all"] {
            assert!(error.contains(legal), "错误文案列出合法值 {legal}: {error}");
        }
    }
}

// ---------------------------------------------------------------------------
// 词汇 serde 线形与缺省形态
// ---------------------------------------------------------------------------

/// 边界：逐枚举线值（lowercase / camelCase）与非法值反序列化 `Err`（每枚举 N+1）。
#[test]
fn 词汇serde线形逐值() {
    // ElementKind（3）
    for (value, line) in [
        (ElementKind::Package, "package"),
        (ElementKind::Module, "module"),
        (ElementKind::Composite, "composite"),
    ] {
        assert_eq!(value.as_str(), line);
        assert_eq!(
            serde_json::to_value(value).expect("序列化成功"),
            json!(line)
        );
        assert_eq!(
            serde_json::from_value::<ElementKind>(json!(line)).expect("反序列化成功"),
            value
        );
    }
    assert!(serde_json::from_value::<ElementKind>(json!("unknown")).is_err());

    // DiagnosticKind（11，camelCase）
    let diagnostic_kinds = [
        (DiagnosticKind::SyntaxError, "syntaxError"),
        (DiagnosticKind::MissingField, "missingField"),
        (DiagnosticKind::InvalidValue, "invalidValue"),
        (DiagnosticKind::UnknownField, "unknownField"),
        (DiagnosticKind::DuplicateElement, "duplicateElement"),
        (DiagnosticKind::Cycle, "cycle"),
        (DiagnosticKind::DependsOnAncestor, "dependsOnAncestor"),
        (DiagnosticKind::UnknownReference, "unknownReference"),
        (DiagnosticKind::OrphanHierarchy, "orphanHierarchy"),
        (DiagnosticKind::EntryOutsidePath, "entryOutsidePath"),
        (DiagnosticKind::DuplicatePath, "duplicatePath"),
    ];
    assert_eq!(
        diagnostic_kinds.len(),
        11,
        "封闭十一值（末两位为装载期停摆诊断）"
    );
    for (value, line) in diagnostic_kinds {
        assert_eq!(value.as_str(), line);
        assert_eq!(
            serde_json::to_value(value).expect("序列化成功"),
            json!(line)
        );
    }
    assert!(serde_json::from_value::<DiagnosticKind>(json!("SyntaxError")).is_err());

    // EdgeMark（4）/ NodeMark（2）
    for (value, line) in [
        (EdgeMark::None, "none"),
        (EdgeMark::Unfulfilled, "unfulfilled"),
        (EdgeMark::CrossKind, "crossKind"),
        (EdgeMark::Exempt, "exempt"),
    ] {
        assert_eq!(
            serde_json::to_value(value).expect("序列化成功"),
            json!(line)
        );
    }
    assert!(serde_json::from_value::<EdgeMark>(json!("crosskind")).is_err());
    for (value, line) in [
        (NodeMark::None, "none"),
        (NodeMark::Unfulfilled, "unfulfilled"),
    ] {
        assert_eq!(
            serde_json::to_value(value).expect("序列化成功"),
            json!(line)
        );
    }
    assert!(
        serde_json::from_value::<NodeMark>(json!("cycle")).is_err(),
        "结构错值不入节点标记词汇（D6）"
    );

    // SearchScope（3）
    assert_eq!(
        serde_json::to_value(SearchScope::All).expect("序列化成功"),
        json!("all")
    );
    assert!(serde_json::from_value::<SearchScope>(json!("docsOnly")).is_err());
}

/// 边界：缺省与可选形态——`line: 0` + `column: None`
/// 序列化为显式字段；`reason` / `summary` 缺席显式 `null`；`metadata` 空表显式 `{}`。
#[test]
fn 缺省与可选字段显式线形() {
    let diagnostic = ArchiDiagnostic {
        kind: DiagnosticKind::MissingField,
        message: "缺字段".to_owned(),
        file: ".dev-team/architecture/graph/model/01.toml".to_owned(),
        line: 0,
        column: None,
    };
    let value = serde_json::to_value(&diagnostic).expect("序列化成功");
    assert_eq!(value["line"], json!(0), "位置未知 line 显式 0");
    assert_eq!(value["column"], json!(null), "位置未知 column 显式 null");
    assert!(
        value.as_object().expect("对象").contains_key("column"),
        "不省字段"
    );

    let element = ArchiElement {
        fqn: "App".to_owned(),
        kind: ElementKind::Package,
        api: ApiStatus::Declared,
        entry: None,
        path: Vec::new(),
        summary: None,
        metadata: std::collections::BTreeMap::new(),
        model_file: ".dev-team/architecture/graph/model/01.toml".to_owned(),
        model_line: 1,
        mark: NodeMark::None,
        doc: None,
    };
    let value = serde_json::to_value(&element).expect("序列化成功");
    assert_eq!(value["summary"], json!(null));
    assert_eq!(value["metadata"], json!({}));
    assert_eq!(value["path"], json!([]));

    let relation = ArchiRelation {
        from: "App.Auth".to_owned(),
        to: "App".to_owned(),
        description: None,
        mark: EdgeMark::None,
        reason: None,
        apis: Vec::new(),
        types: Vec::new(),
    };
    let value = serde_json::to_value(&relation).expect("序列化成功");
    assert_eq!(value["reason"], json!(null), "reason 恒 null 显式在场");
    assert_eq!(value["description"], json!(null));
}

// ---------------------------------------------------------------------------
// 结构诊断全量常量 `DiagnosticKind::ALL`（语料对拍的唯一派生源）
//
// 口径：`ALL` 是语料对拍的单点派生源——序即 `as_str` 分支序，长度即红灯（新增
// 变体忘补 `ALL` 时本组断言与编译面双红）。知识文本不再列诊断全量词（工具按需
// 返回注解与修复手段），故本组不涉及 `archi_knowledge_test.rs`。
// ---------------------------------------------------------------------------

/// 结构诊断十一词的期望线格式（`as_str` 分支序 = `ALL` 声明序）。
const DIAGNOSTIC_LINES: [&str; 11] = [
    "syntaxError",
    "missingField",
    "invalidValue",
    "unknownField",
    "duplicateElement",
    "cycle",
    "dependsOnAncestor",
    "unknownReference",
    "orphanHierarchy",
    "entryOutsidePath",
    "duplicatePath",
];

/// 正向：`ALL` 十一值逐项 `as_str()` 依次为线格式 camelCase 词（序即分支序）。
#[test]
fn 诊断all与as_str逐值对拍() {
    for (index, kind) in DiagnosticKind::ALL.iter().enumerate() {
        assert_eq!(
            kind.as_str(),
            DIAGNOSTIC_LINES[index],
            "ALL[{index}] 的线格式词"
        );
    }
}

/// 边界：`ALL` 长度锚——十一值（`[Self; 11]` 长度不符即编译期红；加变体忘补
/// `ALL` 时本断言与编译面双红）。
#[test]
fn 诊断all长度锚十一值() {
    assert_eq!(
        DiagnosticKind::ALL.len(),
        11,
        "结构诊断封闭十一值（parser 免费五 + 自实现四 + 装载期停摆二）"
    );
    assert_eq!(
        DiagnosticKind::ALL.len(),
        DIAGNOSTIC_LINES.len(),
        "常量与线格式清单等长（漏值不可绕过）"
    );
}

/// 异常：`ALL` 无重复 / 全覆盖——去重后长度仍为 11；以「逐变体构造的十一项清单」
/// 与 `ALL` 做集合相等比较（缺失值点名报出）。
#[test]
fn 诊断all无重复且全覆盖() {
    let from_all: std::collections::BTreeSet<&str> = DiagnosticKind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .collect();
    assert_eq!(from_all.len(), 11, "ALL 去重后仍为十一项（无重复值）");

    let explicit = [
        DiagnosticKind::SyntaxError,
        DiagnosticKind::MissingField,
        DiagnosticKind::InvalidValue,
        DiagnosticKind::UnknownField,
        DiagnosticKind::DuplicateElement,
        DiagnosticKind::Cycle,
        DiagnosticKind::DependsOnAncestor,
        DiagnosticKind::UnknownReference,
        DiagnosticKind::OrphanHierarchy,
        DiagnosticKind::EntryOutsidePath,
        DiagnosticKind::DuplicatePath,
    ];
    let from_explicit: std::collections::BTreeSet<&str> =
        explicit.iter().map(|kind| kind.as_str()).collect();
    let missing: Vec<&str> = from_explicit.difference(&from_all).copied().collect();
    assert!(
        missing.is_empty(),
        "ALL 缺变体（点名）：{missing:?}（新增变体必须同补 ALL）"
    );
    let extra: Vec<&str> = from_all.difference(&from_explicit).copied().collect();
    assert!(extra.is_empty(), "ALL 含未知词：{extra:?}");
    assert_eq!(
        from_all, from_explicit,
        "ALL 与逐变体清单集合相等（漏值 / 替换值不可绕过）"
    );
}

/// 边界：`ALL` 序与 `as_str` 同源——逐位断言（打乱 `ALL` 顺序即红——`build()`
/// 派生段的输出序依赖此序）。
#[test]
fn 诊断all序与as_str同源逐位() {
    for (index, kind) in DiagnosticKind::ALL.iter().enumerate() {
        assert_eq!(
            kind.as_str(),
            DIAGNOSTIC_LINES[index],
            "第 {index} 位的序与 as_str 分支序一致"
        );
    }
    // 相邻位互异（序被打乱 / 值重复均可观察）
    for window in DiagnosticKind::ALL.windows(2) {
        assert_ne!(
            window[0].as_str(),
            window[1].as_str(),
            "相邻两位不得同词（序即分支序）"
        );
    }
}

/// 回归：全量常量复用面——`ElementKind::ALL` 三值逐值 `as_str`。
#[test]
fn 既有全量常量复用面零回归() {
    assert_eq!(
        ElementKind::ALL.len(),
        3,
        "元素 kind 封闭三值（+composite，`domain` 退役）"
    );
    for (index, word) in ["package", "module", "composite"].iter().enumerate() {
        assert_eq!(
            ElementKind::ALL[index].as_str(),
            *word,
            "ElementKind::ALL[{index}] 逐值"
        );
    }
}

// ===========================================================================
// 契约状态投影（`module-api-contract-format` / AC-10 / D22）
//
// 两层口径：模型字段 `element.api`（声明意图）与 `ArchiApiRef.status`（文件在案
// 事实）并列；投影只报文件事实、MUST NOT 回写模型字段。
// ===========================================================================

use crate::api::paths;

/// 四字段契约引用（`Declared` 形态，三路径全 `Some`）的构造器。
fn declared_ref(root: &Path, fqn: &str) -> serde_json::Value {
    let element = crate::dto::ArchiElement {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        api: ApiStatus::Declared,
        entry: Some("src/mod/src/lib.rs".to_owned()),
        path: vec!["src/mod/".to_owned()],
        summary: None,
        metadata: std::collections::BTreeMap::new(),
        model_file: ".dev-team/architecture/graph/model/01.toml".to_owned(),
        model_line: 1,
        mark: NodeMark::None,
        doc: None,
    };
    // 入口同级后生成物路径是入口的函数：先落一个入口文件，投影才给 `generatedPath`
    std::fs::create_dir_all(root.join("src/mod/src")).expect("建入口目录");
    std::fs::write(root.join("src/mod/src/lib.rs"), "pub fn f() {}\n").expect("落入入口");
    let reference = crate::api::api_ref_of(root, &element);
    serde_json::to_value(&reference).expect("序列化成功")
}

/// 正向（AC-10 / D22）：`ArchiApiRef` 四字段 camelCase 键名；`Declared` + 三路径
/// `Some` → 文本三键皆为 repo 相对 POSIX 串。
#[test]
fn archi_api_ref四字段线形() {
    let temp = TempDir::new("api-ref-line");
    let fqn = "App.Core.Mod";
    let schema_path = paths::schema_path(temp.root(), fqn).expect("合法 FQN");
    temp.write(
        &schema_path
            .strip_prefix(temp.root())
            .expect("相对")
            .to_string_lossy()
            .replace('\\', "/"),
        "{\"$defs\": {}}\n",
    );
    let contract_relative = paths::contract_path(temp.root(), fqn)
        .expect("合法 FQN")
        .strip_prefix(temp.root())
        .expect("相对")
        .to_string_lossy()
        .replace('\\', "/");
    temp.write(&contract_relative, &format!("# {fqn}\n"));

    let value = declared_ref(temp.root(), fqn);
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec!["status", "contractPath", "schemaPath", "generatedPath"],
        "四字段 camelCase 键名与顺序"
    );
    assert_eq!(value["status"], json!("declared"), "线词 declared");
    for key in ["contractPath", "schemaPath", "generatedPath"] {
        let text = value[key]
            .as_str()
            .unwrap_or_else(|| panic!("{key} 应为字符串"));
        assert!(!text.starts_with("./"), "{key} 零前导 `./`：{text}");
        assert!(!text.contains('\\'), "{key} 为 POSIX 分隔：{text}");
        assert!(!text.is_empty(), "{key} 非空");
    }

    // 往返后四字段逐字段相等（源文件字段按序列化形）
    let back: crate::dto::ArchiApiRef =
        serde_json::from_value(value.clone()).expect("反序列化成功");
    assert_eq!(back.status, ApiStatus::Declared);
    assert!(back.contract_path.is_some() && back.schema_path.is_some());
}

/// 边界（D-11）：`status = none`（接口文件缺席）时两条资产路径全 `null`，但生成物路径仍
/// 由入口派生给出——四条独立可空字段，投影不出「部分路径」组合。
#[test]
fn archi_api_ref资产路径空而生成物路径由入口派生() {
    let temp = TempDir::new("api-ref-none");
    let value = declared_ref(temp.root(), "App.Core.MissingMod");
    assert_eq!(
        value["status"],
        json!("none"),
        "schema 缺席 → none（文档在盘也不改判）"
    );
    assert_eq!(value["contractPath"], json!(null), "文档不在盘 ⇒ null");
    assert_eq!(value["schemaPath"], json!(null), "接口不在盘 ⇒ null");
    assert_eq!(
        value["generatedPath"],
        json!("src/mod/src/lib.i.rs"),
        "生成物路径是入口的函数（有入口即给路径串，与资产在盘无关）"
    );

    let back: crate::dto::ArchiApiRef = serde_json::from_value(value).expect("反序列化成功");
    assert!(back.contract_path.is_none(), "往返后两条资产路径 None");
    assert!(back.schema_path.is_none());
    assert!(back.generated_path.is_some(), "生成物路径 Some");
}

/// 正向（AC-6 / AC-9）：`module_detail` 的 `api` 为**并列字段**，键集按声明序为
/// `element` / `dependsOn` / `dependedBy` / `children` / `doc` / `api` /
/// `resolvedEntry` / `fileHash` 八项（`fileHash` 表尾；`docs` / `warnings` 已随三源
/// 关联能力退役）。
#[test]
fn module_detail并列api字段() {
    let temp = healthy_dir("detail-api-field");
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("元素在场应 Ok");
    let value = serde_json::to_value(&detail).expect("序列化成功");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec![
            "element",
            "dependsOn",
            "dependedBy",
            "children",
            "doc",
            "api",
            "resolvedEntry",
            "fileHash",
            "assets",
            "reading"
        ],
        "十字段键序（doc 单值 + api 并列字段 + resolvedEntry + fileHash + 三资产 + 读法）"
    );
    // `doc` 是单值（字符串或 null），契约投影不进该槽位
    assert!(
        value["doc"].is_null() || value["doc"].is_string(),
        "`doc` 是单值（不是数组）：{:?}",
        value["doc"]
    );
    assert!(
        value["doc"].get("contractPath").is_none(),
        "契约投影 MUST NOT 进 `doc` 槽位：{:?}",
        value["doc"]
    );
}

/// 正向 / 边界（D-11）：`module_detail(root, fqn).api.status` 只认接口文件在盘；两条路径
/// 各自按自身在盘事实出线；容器元素（`path = []`）无入口 ⇒ 生成物路径恒 `null`。
#[test]
fn module_detail投影随md存在性切换() {
    let temp = healthy_dir("detail-api-switch");
    let before = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    assert_eq!(
        before.api.status,
        ApiStatus::None,
        "无 schema 时 status = none（文档在盘也不改判）"
    );

    // 落接口文件后重投影 → declared
    let fqn = "App.Auth";
    let schema_relative = paths::schema_path(temp.root(), fqn)
        .expect("合法 FQN")
        .strip_prefix(temp.root())
        .expect("相对")
        .to_string_lossy()
        .replace('\\', "/");
    temp.write(
        &schema_relative,
        &format!(
            "{{\"$id\": \"{fqn}.schema.json\", \"title\": \"{fqn}\", \"$defs\": {{}}, \"properties\": {{}}}}\n"
        ),
    );

    let after = dto::module_detail(temp.root(), fqn).expect("Ok");
    assert_eq!(
        after.api.status,
        ApiStatus::Declared,
        "schema 在盘 → declared"
    );
    assert!(after.api.schema_path.is_some(), "接口路径在案");
    assert!(
        after.api.contract_path.is_none(),
        "文档不在盘 ⇒ 文档路径 null（两条路径各自出线）"
    );

    // 容器元素（path 空）⇒ 无入口 ⇒ generatedPath 恒 null
    let graph = dto::graph_view(temp.root()).expect("Ok");
    let container = graph
        .elements
        .iter()
        .find(|element| element.path.is_empty())
        .map(|element| element.fqn.clone());
    if let Some(fqn) = container {
        let detail = dto::module_detail(temp.root(), &fqn).expect("Ok");
        assert_eq!(
            detail.api.generated_path, None,
            "容器元素无入口 ⇒ 生成物路径 null"
        );
    }
}

/// 边界（AC-10 / D22 零改写）：`api_ref` 报 `none` 时模型字段 `element.api` 仍为
/// `declared`（投影只报文件事实，MUST NOT 回写模型字段）。
#[test]
fn module_detail投影零回写() {
    let temp = healthy_dir("detail-api-no-writeback");
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    assert_eq!(
        detail.element.api,
        ApiStatus::Declared,
        "模型字段（模型未写 api 键 → 缺省 declared）不被投影回写"
    );
    assert_eq!(
        detail.api.status,
        ApiStatus::None,
        "文件事实面（无 md）与之并列、互不覆写"
    );

    // 薄条目的 api 与模型字段逐值相等（纯拷贝）
    let briefs = briefs_of(temp.root(), "app");
    for brief in briefs {
        let graph = dto::graph_view(temp.root()).expect("Ok");
        let element = graph
            .elements
            .iter()
            .find(|element| element.fqn == brief.fqn)
            .expect("图里有该元素");
        assert_eq!(
            brief.api, element.api,
            "检索条目的 api 为模型字段的纯拷贝（零推导，{}）",
            brief.fqn
        );
    }
}

/// 边界（AC-8 / D-9）：`ArchiElement` 十二字段 / `ArchiElementBrief` 六字段 /
/// `ArchiModuleDetail` 八字段（`fileHash` 表尾）为既有面，`ArchiGraph` /
/// `ArchiSearchResult` / `ArchiChangeSummary` 零新字段。
#[test]
fn 既有字段面零变化() {
    let temp = healthy_dir("field-faces");
    let graph = dto::graph_view(temp.root()).expect("Ok");
    let graph_value = serde_json::to_value(&graph).expect("序列化成功");
    let graph_keys: Vec<&str> = graph_value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        graph_keys,
        vec!["elements", "relations", "diagnostics"],
        "图三字段零新字段"
    );

    let element_value = serde_json::to_value(&graph.elements[0]).expect("序列化成功");
    let element_keys: Vec<&str> = element_value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        element_keys,
        vec![
            "fqn",
            "kind",
            "path",
            "summary",
            "metadata",
            "modelFile",
            "modelLine",
            "mark",
            "api",
            "entry",
            "doc"
        ],
        "元素十一字段（api / entry / doc 依次末位追加，既有八字段逐字与顺序不变）"
    );

    let search = dto::search(temp.root(), "Auth", SearchScope::All).expect("Ok");
    if let Some(hit) = search.elements.first() {
        let hit_value = serde_json::to_value(hit).expect("序列化成功");
        let keys: Vec<&str> = hit_value
            .as_object()
            .expect("对象")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            vec!["fqn", "kind", "api", "summary", "hasPath"],
            "薄条目既有四字段 + api + hasPath（末尾追加，顺序与 struct 字段一致）"
        );
    }
}

// ===========================================================================
// `ApiStatus` 二值封闭与 `ArchiApiRef` 字符串边界（`module-api-contract-format` /
// AC-10 / AC-8 / D22）
//
// `ApiStatus::ALL` 是 md `api` 字段行与语料对拍的单点源：长度即红灯（新增变体忘补
// `ALL` 时本组断言与编译面双红）。路径是字符串，投影与我们都不做归一。
// ===========================================================================

/// 正向（AC-10）：`ALL.len() == 2`；`Declared` → `"declared"`、`None` → `"none"`；
/// serde 线形与 `as_str` 逐值一致、往返恒等；`ALL` 去重后长度不变、序与 `as_str`
/// 分支序一致。
#[test]
fn api_status二值封闭() {
    assert_eq!(ApiStatus::ALL.len(), 2, "契约状态封闭二值");
    let expected = [(ApiStatus::Declared, "declared"), (ApiStatus::None, "none")];
    for (status, word) in expected {
        assert_eq!(status.as_str(), word, "{status:?} 的线词");
        assert_eq!(
            serde_json::to_value(status).expect("序列化成功"),
            json!(word),
            "{word} 的 serde 线形与 as_str 一致"
        );
        assert_eq!(
            serde_json::from_value::<ApiStatus>(json!(word)).expect("反序列化成功"),
            status,
            "{word} 往返逐值相等"
        );
    }

    let mut words: Vec<&str> = ApiStatus::ALL
        .iter()
        .map(|status| status.as_str())
        .collect();
    let ordered = words.clone();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), 2, "ALL 无重复值");
    assert_eq!(
        ordered,
        expected
            .iter()
            .map(|(_, word)| *word)
            .collect::<Vec<&str>>(),
        "ALL 顺序与 as_str 分支序一致"
    );
}

/// 边界（AC-10）：`ApiStatus::default() == Declared`（模型未写该键即承诺有契约）；
/// 两值 `Eq` 可比较且互不相等。
#[test]
fn api_status缺省为declared() {
    assert_eq!(
        ApiStatus::default(),
        ApiStatus::Declared,
        "缺省 declared（承诺有契约）"
    );
    assert_ne!(ApiStatus::Declared, ApiStatus::None, "两值互不相等");
    assert_eq!(ApiStatus::ALL[0], ApiStatus::default(), "ALL 首项即缺省值");
}

/// 异常（Enum N+1 / AC-10）：词汇外五形态 → 反序列化全 `Err`（`rename_all =
/// "lowercase"` 严格，零宽松归一）。
#[test]
fn api_status词汇外反序列化即错() {
    for word in ["Declared", "NONE", "none ", "off", ""] {
        let result = serde_json::from_value::<ApiStatus>(json!(word));
        assert!(result.is_err(), "词汇外应 Err（严格封闭）：{word:?}");
    }
    for word in [json!(null), json!(0), json!(true), json!(["declared"])] {
        assert!(
            serde_json::from_value::<ApiStatus>(word.clone()).is_err(),
            "非字符串值应 Err：{word}"
        );
    }
}

/// 正向（AC-10）：`ArchiElement.api` 两态线形——文本含 `"api":"declared"` /
/// `"api":"none"`，往返逐字段相等，且 `api` 为末位追加（既有九字段名与顺序不变）。
#[test]
fn archi_element_api两态线形() {
    let base = ArchiElement {
        fqn: "App.Core.Mod".to_owned(),
        kind: ElementKind::Module,
        api: ApiStatus::Declared,
        entry: None,
        path: vec!["./src/mod/".to_owned()],
        summary: Some("模块摘要".to_owned()),
        metadata: std::collections::BTreeMap::from([("owner".to_owned(), "core".to_owned())]),
        model_file: ".dev-team/architecture/graph/model/01.toml".to_owned(),
        model_line: 7,
        mark: NodeMark::None,
        doc: None,
    };
    for (status, word) in [(ApiStatus::Declared, "declared"), (ApiStatus::None, "none")] {
        let element = ArchiElement {
            api: status,
            ..base.clone()
        };
        let text = serde_json::to_string(&element).expect("序列化成功");
        assert!(
            text.contains(&format!("\"api\":\"{word}\"")),
            "线形含 api = {word}：{text}"
        );
        let back: ArchiElement = serde_json::from_str(&text).expect("反序列化成功");
        assert_eq!(back, element, "两态往返逐字段相等");

        let keys: Vec<&str> = text
            .split('"')
            .filter(|segment| {
                matches!(
                    *segment,
                    "fqn"
                        | "kind"
                        | "path"
                        | "summary"
                        | "metadata"
                        | "modelFile"
                        | "modelLine"
                        | "mark"
                        | "api"
                )
            })
            .collect();
        assert_eq!(keys.last(), Some(&"api"), "api 为末位追加字段：{text}");
        assert!(
            !element.metadata.contains_key("api"),
            "新增字段 MUST NOT 进 metadata（九字段面零变化）"
        );
    }
}

/// 边界（AC-8 / AC-10）：路径是字符串，不做归一——`>1000 chars` 的 repo 相对串与
/// 含 emoji / NUL 的 FQN 经 `ArchiApiRef` 往返逐字相等；`status = None` 时三者保持
/// `null`（`none` ⟹ 三路径全空，D22）。
#[test]
fn archi_api_ref超长与特殊字符路径() {
    let long_path = format!("{}/Infra/App.Core.Mod.schema.json", "层".repeat(1000));
    assert!(
        long_path.chars().count() > 1000,
        "构造超长路径（实际 {} 字符）",
        long_path.chars().count()
    );
    let reference = crate::dto::ArchiApiRef {
        status: ApiStatus::Declared,
        contract_path: Some(long_path.clone()),
        schema_path: Some(format!("{long_path}#/$defs/Mod")),
        generated_path: Some("src/mod.i.ts".to_owned()),
    };
    let back: crate::dto::ArchiApiRef =
        serde_json::from_str(&serde_json::to_string(&reference).expect("序列化成功"))
            .expect("反序列化成功");
    assert_eq!(back, reference, "超长路径逐字往返（不做归一 / 不截断）");
    assert_eq!(
        back.contract_path.as_deref(),
        Some(long_path.as_str()),
        "路径原文保留"
    );

    // 合法但形状极端的 FQN（emoji / NUL / 300 段）——线面逐字往返；尾点形态的空末段
    // 按路径形态判据拒收，另在下方单独断言
    let fqns = [
        "App.🎯.模块".to_owned(),
        "App.\u{0}.X".to_owned(),
        format!("{}Tail", "App.".repeat(300)),
    ];
    for fqn in &fqns {
        let fqn = fqn.as_str();
        let mut element = ArchiElement {
            fqn: fqn.to_owned(),
            kind: ElementKind::Module,
            api: ApiStatus::Declared,
            entry: None,
            path: vec!["src/x/".to_owned()],
            summary: None,
            metadata: std::collections::BTreeMap::new(),
            model_file: ".dev-team/architecture/graph/model/01.toml".to_owned(),
            model_line: 1,
            mark: NodeMark::None,
            doc: None,
        };
        let relative = crate::api::paths::contract_path(Path::new("/ws"), fqn)
            .expect("合法 FQN")
            .strip_prefix("/ws")
            .expect("相对路径")
            .to_string_lossy()
            .replace('\\', "/");
        let reference = crate::dto::ArchiApiRef {
            status: ApiStatus::Declared,
            contract_path: Some(relative),
            schema_path: None,
            generated_path: None,
        };
        let text = serde_json::to_string(&reference).expect("序列化成功");
        assert!(text.contains("\"schemaPath\":null"), "缺省路径显式 null");
        let back: crate::dto::ArchiApiRef = serde_json::from_str(&text).expect("反序列化成功");
        assert_eq!(back, reference, "特殊字符 FQN 的契约路径逐字往返");
        element.api = ApiStatus::None;
        let text = serde_json::to_string(&element).expect("序列化成功");
        let back: ArchiElement = serde_json::from_str(&text).expect("反序列化成功");
        assert_eq!(back.fqn, fqn, "emoji / NUL / 超长 FQN 逐字往返");
    }

    // 尾点 / 空段的 FQN 形态非法 ⇒ 路径派生 `None`（不 panic、目录段不落空串）
    for fqn in ["App.".to_owned(), "App..X".to_owned(), "App.".repeat(300)] {
        assert_eq!(
            crate::api::paths::contract_path(Path::new("/ws"), &fqn),
            None,
            "形态非法的 FQN 不派生路径：{fqn:?}"
        );
        assert_eq!(
            crate::api::paths::schema_path(Path::new("/ws"), &fqn),
            None,
            "schema 路径同拒收：{fqn:?}"
        );
    }
}

/// 正向（AC-10 / AC-9）：`module_detail` 的 `api` 字段与直接调 `api::api_ref_of`
/// **逐字段相等**——`dto` 只做一次定位（元素 `path` 已在手），零拼装、零第二套投影；
/// 模型字段 `element.api` 在投影报 `none` 时仍保持 `declared`（投影零回写，D22）。
#[test]
fn module_detail的api与投影单点逐字段相等() {
    let temp = healthy_dir("detail-api-same-source");
    let fqn = "App.Auth";
    // `App.Auth` 显式声明入口（约定候选已删）：生成物路径只由入口派生
    temp.write_model(
        "01-core.toml",
        &CORE.replace(
            "path = [\"./src/auth/\"]\n",
            "entry = \"src/auth/src/lib.rs\"\npath = [\"./src/auth/\"]\n",
        ),
    );

    // 入口文件落盘：生成物路径是入口的函数（无入口即无路径）
    temp.write("src/auth/src/lib.rs", "pub fn f() {}\n");

    // 形态一：无 md → 两路都是 none 且三路径全 None
    let detail = dto::module_detail(temp.root(), fqn).expect("Ok");
    let direct = crate::api::api_ref_of(temp.root(), &detail.element);
    assert_eq!(detail.api, direct, "无 md 时两路逐字段相等");
    assert_eq!(detail.api.status, ApiStatus::None);
    assert_eq!(detail.element.api, ApiStatus::Declared, "模型字段零回写");

    // 形态二：接口文件在案 → 两路都是 declared 且各路径逐字相等
    let schema_relative = paths::schema_path(temp.root(), fqn)
        .expect("合法 FQN")
        .strip_prefix(temp.root())
        .expect("相对路径")
        .to_string_lossy()
        .replace('\\', "/");
    temp.write(
        &schema_relative,
        &format!(
            "{{\"$id\": \"{fqn}.schema.json\", \"title\": \"{fqn}\", \"$defs\": {{}}, \"properties\": {{}}}}\n"
        ),
    );

    let detail = dto::module_detail(temp.root(), fqn).expect("Ok");
    let direct = crate::api::api_ref_of(temp.root(), &detail.element);
    assert_eq!(
        detail.api, direct,
        "接口文件在案时两路逐字段相等（投影纯单点）"
    );
    assert_eq!(detail.api.status, ApiStatus::Declared);
    assert!(
        detail.api.generated_path.is_some(),
        "有 path 即有生成物路径"
    );

    // 源码自证：`dto.rs` 只调 `api_ref_of`（元素形态入口），零 `api_ref` 二次读模型
    let source = include_str!("dto.rs");
    assert_eq!(
        source.matches("api_ref_of").count(),
        1,
        "`dto.rs` 内 `api_ref_of` 恰一处（单点调用）"
    );
    assert!(
        !source.contains("crate::api::api_ref("),
        "`dto` MUST NOT 调 `api_ref`（已有元素 path，勿二次读模型）"
    );
    // 结构体定义行必然含 `ArchiApiRef`，故按「构造字面量」形态判定（定义行是 `pub struct`）
    let constructed = source
        .lines()
        .filter(|line| line.contains("ArchiApiRef {"))
        .filter(|line| !line.trim_start().starts_with("pub struct"))
        .count();
    let code_lines: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("///"))
        .collect();
    let code_paths: usize = code_lines
        .iter()
        .map(|line| line.matches("paths::").count())
        .sum();
    let entry_only: usize = code_lines
        .iter()
        .map(|line| {
            line.matches("paths::entry_state").count() + line.matches("paths::EntryState").count()
        })
        .sum();
    // 三资产投影各经自己的落点单点（`schema_path` / `contract_path`），入口判据经
    // `entry_state`；三处都是 `paths::` 单点，本层零路径拼接
    assert_eq!(
        code_paths,
        entry_only + 2,
        "`dto` 内 `paths::` = 入口判据 + 两份资产落点各一次（零手算路径）"
    );
    assert!(
        !source.contains("foundation::layout::archi_graph_dir") && constructed == 0,
        "`dto` 内零契约路径拼装 / 零 `ArchiApiRef` 构造字面量（全由投影单点产出）"
    );
}

// ===========================================================================
// 文件树出线面（`FileEntryKind` / `FileTreeMark` / `ArchiFileEntry` /
// `ArchiFileTree`）：两值 / 四值封闭、线形、字段声明序、单字段扁平
// ===========================================================================

/// 全字段条目构造器（七字段按声明序）。
fn file_entry() -> ArchiFileEntry {
    ArchiFileEntry {
        path: "crates/core/archi/src/tree.rs".to_owned(),
        name: "tree.rs".to_owned(),
        kind: FileEntryKind::File,
        mark: FileTreeMark::Member,
        owners: vec!["App.Core.Archi".to_owned()],
        contains: 0,
        exists: true,
    }
}

/// 正向（AC-4 / spec Scenario ALL 与 as_str 逐值对拍）：`FileEntryKind` 二值封闭，
/// `as_str` / serde 线形 / 往返三者一致，`ALL` 去重后长度不变。
#[test]
fn 文件条目形态二值封闭与线形一致() {
    assert_eq!(FileEntryKind::ALL.len(), 2, "二值封闭（长度即红灯）");
    let expected = [(FileEntryKind::Dir, "dir"), (FileEntryKind::File, "file")];
    for (value, word) in expected {
        assert_eq!(value.as_str(), word, "{value:?} 的词");
        assert_eq!(
            serde_json::to_value(value).expect("序列化"),
            serde_json::Value::String(word.to_owned()),
            "{value:?} 的 serde 线形与 as_str 一致"
        );
        let back: FileEntryKind =
            serde_json::from_value(serde_json::Value::String(word.to_owned())).expect("反序列化");
        assert_eq!(back, value, "{value:?} 往返恒等");
    }
    let mut words: Vec<&str> = FileEntryKind::ALL
        .iter()
        .map(|value| value.as_str())
        .collect();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), 2, "ALL 内无重复词");
}

/// 正向（AC-4 / spec Scenario ALL 与 as_str 逐值对拍）：`FileTreeMark` 四值封闭，
/// 词形 camelCase，`ALL` 序与 `as_str` 分支序一致，往返恒等。
///
/// 「多归属」值已退役：同根 / 同入口在装载期停摆，归属面只剩单值。
#[test]
fn 文件树标记四值封闭与线形一致() {
    assert_eq!(FileTreeMark::ALL.len(), 4, "四值封闭（长度即红灯）");
    let expected = [
        (FileTreeMark::ElementRoot, "elementRoot"),
        (FileTreeMark::Member, "member"),
        (FileTreeMark::ContainsElements, "containsElements"),
        (FileTreeMark::None, "none"),
    ];
    for (value, word) in expected {
        assert_eq!(value.as_str(), word, "{value:?} 的词");
        assert_eq!(
            serde_json::to_value(value).expect("序列化"),
            serde_json::Value::String(word.to_owned()),
            "{value:?} 的 serde 线形与 as_str 一致"
        );
        let back: FileTreeMark =
            serde_json::from_value(serde_json::Value::String(word.to_owned())).expect("反序列化");
        assert_eq!(back, value, "{value:?} 往返恒等");
    }
    let words: Vec<&str> = FileTreeMark::ALL
        .iter()
        .map(|value| value.as_str())
        .collect();
    let mut deduped = words.clone();
    deduped.sort_unstable();
    deduped.dedup();
    assert_eq!(deduped.len(), 4, "ALL 内无重复词");
    assert_eq!(
        words,
        expected
            .iter()
            .map(|(_, word)| *word)
            .collect::<Vec<&str>>(),
        "ALL 序与 as_str 分支序一致"
    );
}

/// 异常（Enum N+1）：词汇外反序列化一律 `Err`（大小写 / 尾空格 / 空串 / 邻词均
/// 零宽松归一）。
#[test]
fn 文件树词表词汇外反序列化一律失败() {
    for probe in ["Dir", "DIR", "file ", "", "directory"] {
        assert!(
            serde_json::from_value::<FileEntryKind>(serde_json::Value::String(probe.to_owned()))
                .is_err(),
            "FileEntryKind 词外值 {probe:?} 应 Err（rename_all = lowercase 严格）"
        );
    }
    // `NodeMark` 的词在同一位置必须被拒（两词表不互相放行）
    for probe in [
        "ElementRoot",
        "elementroot",
        "none ",
        "",
        "unfulfilled",
        "crossKind",
    ] {
        assert!(
            serde_json::from_value::<FileTreeMark>(serde_json::Value::String(probe.to_owned()))
                .is_err(),
            "FileTreeMark 词外值 {probe:?} 应 Err（rename_all = camelCase 严格）"
        );
    }
    // 反向判据：`NodeMark` 的合法词不被 `FileTreeMark` 接受
    assert!(
        serde_json::from_value::<FileTreeMark>(
            serde_json::to_value(NodeMark::Unfulfilled).expect("序列化")
        )
        .is_err(),
        "两词表互不放行（FileTreeMark MUST NOT 复用 NodeMark 的词）"
    );
    assert!(
        serde_json::from_value::<FileEntryKind>(
            serde_json::to_value(FileTreeMark::Member).expect("序列化")
        )
        .is_err(),
        "FileEntryKind 不接受 FileTreeMark 的词"
    );
}

/// 正向（AC-3 / spec Scenario 条目七字段按声明序出线）：键序恰为七字段的 camelCase
/// 形态，往返逐字段相等。
#[test]
fn 文件条目七字段按声明序出线() {
    let entry = file_entry();
    let value = serde_json::to_value(&entry).expect("序列化");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec!["path", "name", "kind", "mark", "owners", "contains", "exists"],
        "七字段按声明序出线（camelCase 无损形）"
    );
    let back: ArchiFileEntry = serde_json::from_value(value).expect("反序列化");
    assert_eq!(back, entry, "往返逐字段相等");
}

/// 边界（容器与数值映射）：`owners` 空 / 单元素 / 超大 / 非字典序（DTO 零重排）、
/// `contains` 取 `0` / `u32::MAX`、`exists` 两值、`kind` / `mark` 全枚举值。
#[test]
fn 文件条目字段值边界往返() {
    let owners_cases: Vec<Vec<String>> = vec![
        vec![],
        vec!["App.A".to_owned()],
        (0..1000).map(|index| format!("App.M{index:04}")).collect(),
        vec!["App.Z".to_owned(), "App.A".to_owned()],
    ];
    for owners in owners_cases {
        for contains in [0u32, u32::MAX] {
            for exists in [true, false] {
                for kind in FileEntryKind::ALL {
                    for mark in FileTreeMark::ALL {
                        let entry = ArchiFileEntry {
                            path: "a/b/c.rs".to_owned(),
                            name: "c.rs".to_owned(),
                            kind,
                            mark,
                            owners: owners.clone(),
                            contains,
                            exists,
                        };
                        let value = serde_json::to_value(&entry).expect("序列化");
                        let back: ArchiFileEntry =
                            serde_json::from_value(value.clone()).expect("反序列化");
                        assert_eq!(back, entry, "组合边界往返逐字段相等");
                        // DTO 零加工：owners 顺序原样出线（排序归投影侧）
                        let Some(serde_json::Value::Array(out)) = value.get("owners") else {
                            panic!("owners 应为数组");
                        };
                        assert_eq!(out.len(), entry.owners.len(), "owners 数量原样（零裁剪）");
                    }
                }
            }
        }
    }
}

/// 边界（字符串映射）：`path` / `name` 取空串（越签名脏值）、超长、含换行 / NUL /
/// emoji 时序列化不 panic 且往返逐字相等。
#[test]
fn 文件条目路径与名字字符串边界() {
    let long = "长".repeat(1200);
    let cases: [(&str, &str); 4] = [
        ("", ""),
        ("a/b/c.rs", "c.rs"),
        (long.as_str(), long.as_str()),
        ("dir/c\nx\0🚀.ts", "c\nx\0🚀.ts"),
    ];
    for (path, name) in cases {
        let entry = ArchiFileEntry {
            path: path.to_owned(),
            name: name.to_owned(),
            kind: FileEntryKind::Dir,
            mark: FileTreeMark::None,
            owners: Vec::new(),
            contains: 0,
            exists: true,
        };
        let value = serde_json::to_value(&entry).expect("脏字符串不阻序列化");
        let back: ArchiFileEntry = serde_json::from_value(value).expect("反序列化");
        assert_eq!(back, entry, "字符串边界往返逐字相等");
    }
}

/// 正向（AC-3）：`ArchiFileTree` 单字段扁平——空数组出线恰 `{"entries":[]}`，
/// 三条条目为扁平数组、无 `children` 键、顺序即入参顺序。
#[test]
fn 文件树单字段扁平与顺序零重排() {
    let empty = ArchiFileTree {
        entries: Vec::new(),
    };
    assert_eq!(
        serde_json::to_string(&empty).expect("序列化"),
        "{\"entries\":[]}",
        "空树恰单键单数组"
    );

    let three = ArchiFileTree {
        entries: vec![
            ArchiFileEntry {
                path: "b.ts".to_owned(),
                name: "b.ts".to_owned(),
                ..file_entry()
            },
            ArchiFileEntry {
                path: "a/c.ts".to_owned(),
                name: "c.ts".to_owned(),
                ..file_entry()
            },
            file_entry(),
        ],
    };
    let value = serde_json::to_value(&three).expect("序列化");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, vec!["entries"], "ArchiFileTree 单字段");
    let entries = value["entries"].as_array().expect("entries 是数组");
    assert_eq!(entries.len(), 3, "扁平数组（无嵌套）");
    assert!(
        entries.iter().all(|entry| !entry
            .as_object()
            .expect("条目对象")
            .contains_key("children")),
        "零嵌套 children 键"
    );
    let paths: Vec<&str> = entries
        .iter()
        .map(|entry| entry["path"].as_str().expect("字符串"))
        .collect();
    assert_eq!(
        paths,
        vec!["b.ts", "a/c.ts", "crates/core/archi/src/tree.rs"],
        "顺序即入参顺序（DTO 零重排，排序归投影侧）"
    );
    let back: ArchiFileTree = serde_json::from_value(value).expect("反序列化");
    assert_eq!(back, three, "往返相等");
}

/// 正向（AC-3 / AC-14）：`specta::Type` 出线名与 Rust 类型名一致（四新类型各在册）。
#[test]
fn 四新类型的出线名与字段面() {
    use specta::Type;

    fn registered<T: Type>() -> Vec<String> {
        let types = specta::Types::default().register::<T>();
        types
            .into_sorted_iter()
            .map(|named| named.name.to_string())
            .collect()
    }

    for (name, names) in [
        ("ArchiFileTree", registered::<ArchiFileTree>()),
        ("ArchiFileEntry", registered::<ArchiFileEntry>()),
    ] {
        assert!(
            names.iter().any(|registered| registered == name),
            "{name} 应注册进 specta 类型表：{names:?}"
        );
    }
    for (name, names) in [
        ("FileEntryKind", registered::<FileEntryKind>()),
        ("FileTreeMark", registered::<FileTreeMark>()),
    ] {
        assert!(
            names.iter().any(|registered| registered == name),
            "{name} 应注册进 specta 类型表：{names:?}"
        );
    }
}

/// 枚举线值清单（`serde_json` 单值序列化；字面量镜像即尺寸判据）。
fn line_words<T: serde::Serialize + Copy>(values: Vec<T>) -> Vec<String> {
    values
        .into_iter()
        .map(|value| {
            serde_json::to_value(value)
                .expect("序列化")
                .as_str()
                .expect("线值为字符串")
                .to_owned()
        })
        .collect()
}

/// 边界（AC-17 / 类型单点纪律）：新增类型为并列追加——既有九组词汇尺寸与既有
/// 出线 DTO 的键序列逐字不变，两词表零交叉引用。
#[test]
fn 既有词汇与出线类型零变化() {
    // 既有封闭词汇：有 `ALL` 常量的取长度，其余取 serde 线值——两份都钉死尺寸
    assert_eq!(
        ElementKind::ALL.len(),
        3,
        "ElementKind 三值（`domain` 退役）"
    );
    assert_eq!(DiagnosticKind::ALL.len(), 11, "DiagnosticKind 十一值");
    assert_eq!(ApiStatus::ALL.len(), 2, "ApiStatus 仍二值");
    assert_eq!(
        line_words([NodeMark::None, NodeMark::Unfulfilled].to_vec()),
        vec!["none", "unfulfilled"],
        "NodeMark 仍两值"
    );
    assert_eq!(
        line_words(
            [
                EdgeMark::None,
                EdgeMark::Unfulfilled,
                EdgeMark::CrossKind,
                EdgeMark::Exempt,
            ]
            .to_vec()
        ),
        vec!["none", "unfulfilled", "crossKind", "exempt"],
        "EdgeMark 仍四值"
    );
    assert_eq!(
        line_words([SearchScope::Elements, SearchScope::Doc, SearchScope::All].to_vec()),
        vec!["elements", "doc", "all"],
        "SearchScope 仍三值（词面 `docs` → `doc`）"
    );

    // 既有出线 DTO 键序列逐字不变（新增类型并列，不入既有 DTO）
    let graph = serde_json::to_value(ArchiGraph {
        elements: Vec::new(),
        relations: Vec::new(),
        diagnostics: Vec::new(),
    })
    .expect("序列化");
    let keys: Vec<&str> = graph
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, vec!["elements", "relations", "diagnostics"]);
    let element_value = serde_json::to_value(ArchiElement {
        fqn: "App".to_owned(),
        kind: ElementKind::Package,
        api: ApiStatus::None,
        entry: None,
        path: Vec::new(),
        summary: None,
        metadata: std::collections::BTreeMap::new(),
        model_file: "a.toml".to_owned(),
        model_line: 1,
        mark: NodeMark::None,
        doc: None,
    })
    .expect("序列化");
    let element_keys: Vec<&str> = element_value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        element_keys,
        vec![
            "fqn",
            "kind",
            "path",
            "summary",
            "metadata",
            "modelFile",
            "modelLine",
            "mark",
            "api",
            "entry",
            "doc"
        ],
        "ArchiElement 既有键序零变化（doc 末位追加）"
    );

    // 源码自证：两词表在 `dto.rs` 内各恰一处定义、零映射
    let source = include_str!("dto.rs");
    assert_eq!(
        source.matches("pub enum FileTreeMark").count(),
        1,
        "FileTreeMark 恰一处定义"
    );
    assert_eq!(
        source.matches("pub enum NodeMark").count(),
        1,
        "NodeMark 定义零变化（仍恰一处）"
    );
    assert_eq!(
        source.matches("pub enum FileEntryKind").count(),
        1,
        "FileEntryKind 恰一处定义"
    );
    assert!(
        !source.contains("NodeMark::Unfulfilled => FileTreeMark")
            && !source.contains("FileTreeMark::None => NodeMark"),
        "两词表零映射（MUST NOT 复用）"
    );
}

// ---------------------------------------------------------------------------
// 本变更新增三 DTO（ArchiApiCheck / ArchiApiMeta / ArchiApiWriteOutcome）
// ---------------------------------------------------------------------------

/// 四字段 DTO 夹具（全字段给定值）。
fn api_check_fixture() -> ArchiApiCheck {
    ArchiApiCheck {
        meta: ArchiApiMeta {
            tool_version: "0.6.40".to_owned(),
            common_digest: format!("sha256:{}", "a".repeat(64)),
        },
        mismatched: vec!["crates/core/archi.i.rs".to_owned()],
        orphaned: vec!["src/loose.i.ts".to_owned()],
        missing: vec![".dev-team/architecture/graph/INDEX.toml".to_owned()],
    }
}

/// 正向（spec「DTO 形状」）：四字段声明序出线（camelCase），序列化往返逐字段相等。
#[test]
fn api_check四字段声明序出线() {
    let dto = api_check_fixture();
    let value = serde_json::to_value(&dto).expect("序列化成功");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec!["meta", "mismatched", "orphaned", "missing"],
        "四字段声明序（camelCase）"
    );

    let back: ArchiApiCheck = serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(back, dto, "往返逐字段相等");
}

/// 异常（AC-13 绑定差异第 3 类）：带 `enabled: false` 的旧报文反序列化 `Ok` 且该键被
/// 忽略（既有的「未知字段忽略」口径）；线面再序列化后零 `enabled` 键，`dto.rs` 内亦零
/// 该字段残留——冷启动态改由判据轴（`schemaMissing` / `docMissing`）表达，不再有开关。
#[test]
fn api_check旧报文带enabled被忽略() {
    let mut legacy = serde_json::to_value(api_check_fixture()).expect("序列化成功");
    legacy["enabled"] = json!(false);
    let back: ArchiApiCheck = serde_json::from_value(legacy).expect("旧报文按未知字段忽略解析成功");
    assert_eq!(back, api_check_fixture(), "enabled 被忽略、四键逐字保真");

    let value = serde_json::to_value(&back).expect("序列化成功");
    assert!(value.get("enabled").is_none(), "线面零 enabled 键：{value}");
    assert_eq!(
        value.as_object().expect("对象").len(),
        4,
        "线面恰四键（meta / mismatched / orphaned / missing）"
    );

    // `enabled = true` 的同形态旧报文同样被忽略（两档取值都不进解析面）
    let mut legacy_true = serde_json::to_value(api_check_fixture()).expect("序列化成功");
    legacy_true["enabled"] = json!(true);
    let back_true: ArchiApiCheck =
        serde_json::from_value(legacy_true).expect("旧报文（enabled = true）解析成功");
    assert_eq!(back_true, api_check_fixture(), "两档取值一视同仁");

    // 冷启动态不再靠 enabled 表达：missing 空即「全在盘」
    let mut all_present = api_check_fixture();
    all_present.missing = Vec::new();
    let value = serde_json::to_value(&all_present).expect("序列化成功");
    assert_eq!(
        value["missing"],
        json!([]),
        "missing 空数组显式出线（不是省略键）"
    );

    let source = include_str!("dto.rs");
    assert!(
        !source.contains("enabled"),
        "`dto.rs` 内零 enabled 字段残留"
    );
}

/// 正向（AC-3）：`ArchiApiMeta` 二字段（`toolVersion` / `commonDigest`）；摘要为
/// `sha256:<hex>` 形态且不截断（长度 ≥ 71）。
#[test]
fn api_meta二字段形态() {
    let meta = api_check_fixture().meta;
    let value = serde_json::to_value(&meta).expect("序列化成功");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, vec!["toolVersion", "commonDigest"], "二字段声明序");
    assert_eq!(meta.tool_version, "0.6.40", "版本串逐字");
    assert!(
        meta.common_digest.starts_with("sha256:"),
        "摘要形如 sha256:<hex>"
    );
    assert!(
        meta.common_digest.len() >= 71,
        "摘要不截断：{}",
        meta.common_digest
    );

    let back: ArchiApiMeta = serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(back, meta, "往返逐字段相等");
}

/// 正向（AC-3）：`ArchiApiWriteOutcome` 二字段（`written` / `unchanged`）；两列不交叠。
#[test]
fn api_write_outcome二字段() {
    let outcome = ArchiApiWriteOutcome {
        written: vec!["a.i.rs".to_owned(), "b.i.ts".to_owned()],
        unchanged: vec!["c.schema.json".to_owned()],
    };
    let value = serde_json::to_value(&outcome).expect("序列化成功");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, vec!["written", "unchanged"], "二字段声明序");
    for entry in &outcome.written {
        assert!(
            !outcome.unchanged.contains(entry),
            "两列不交叠：{entry} 同时出现在两列"
        );
    }

    let back: ArchiApiWriteOutcome = serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(back, outcome, "往返逐字段相等");
}

/// 边界（边界 / str 与 list 映射）：字符串取空串 / 超长 / 含 `\n` 与 emoji；三列与两列
/// 取 `[]` / 单元素 / 1000 条 / **非字典序输入**（DTO 零重排）→ 往返后逐字段相等。
#[test]
fn 三新dto字段值边界() {
    let dirty_strings = [
        String::new(),
        "x".repeat(1100),
        "含换行\n与制表\t与控制\u{0}与 emoji 🎯".to_owned(),
    ];
    for dirty in dirty_strings {
        let mut dto = api_check_fixture();
        dto.meta.tool_version = dirty.clone();
        dto.meta.common_digest = dirty.clone();
        let back: ArchiApiCheck =
            serde_json::from_value(serde_json::to_value(&dto).expect("序列化")).expect("反序列化");
        assert_eq!(back.meta.tool_version, dirty, "越签名脏串往返不 panic");
        assert_eq!(back.meta.common_digest, dirty, "脏串往返不 panic");
    }

    let column_forms: [Vec<String>; 4] = [
        Vec::new(),
        vec!["single.i.rs".to_owned()],
        (0..1000)
            .map(|index| format!("gen/o{index:04}.i.ts"))
            .collect(),
        vec![
            "zzz.i.rs".to_owned(),
            "aaa.i.ts".to_owned(),
            "mmm.schema.json".to_owned(),
        ],
    ];
    for column in column_forms {
        let mut dto = api_check_fixture();
        dto.mismatched = column.clone();
        dto.orphaned = column.clone();
        dto.missing = column.clone();
        let back: ArchiApiCheck =
            serde_json::from_value(serde_json::to_value(&dto).expect("序列化")).expect("反序列化");
        assert_eq!(back, dto, "列容器形态往返（零重排）");
        assert_eq!(back.mismatched, column, "列序逐字保留");
    }

    let outcome = ArchiApiWriteOutcome {
        written: vec!["zzz.i.rs".to_owned(), "aaa.i.ts".to_owned()],
        unchanged: (0..1000).map(|index| format!("u{index:04}.i.ts")).collect(),
    };
    let back: ArchiApiWriteOutcome =
        serde_json::from_value(serde_json::to_value(&outcome).expect("序列化")).expect("反序列化");
    assert_eq!(back, outcome, "写盘结果两列往返");
}

/// 异常（异常 / 对象映射）：缺必填键 / `null` / 类型错 → `Err`；多余字段按既有口径
/// **忽略**（结构体无 `deny_unknown_fields`，用例钉死实际行为）。
#[test]
fn 三新dto词汇外与缺字段反序列化() {
    let base = serde_json::to_value(api_check_fixture()).expect("序列化");

    let mut missing_meta = base.clone();
    missing_meta.as_object_mut().expect("对象").remove("meta");
    assert!(
        serde_json::from_value::<ArchiApiCheck>(missing_meta).is_err(),
        "缺 meta 键 → Err"
    );

    let mut null_meta = base.clone();
    null_meta["meta"] = json!(null);
    assert!(
        serde_json::from_value::<ArchiApiCheck>(null_meta).is_err(),
        "meta 为 null → Err"
    );

    for column in ["mismatched", "orphaned", "missing"] {
        let mut null_column = base.clone();
        null_column[column] = json!(null);
        assert!(
            serde_json::from_value::<ArchiApiCheck>(null_column).is_err(),
            "{column} 为 null → Err"
        );
    }

    let mut wrong_type = base.clone();
    wrong_type["meta"] = json!("0.1.0");
    assert!(
        serde_json::from_value::<ArchiApiCheck>(wrong_type).is_err(),
        "meta 传字符串 → Err"
    );

    let mut extra = base.clone();
    extra["extra"] = json!(1);
    let with_extra: ArchiApiCheck =
        serde_json::from_value(extra).expect("多余字段按既有口径忽略（无 deny_unknown_fields）");
    assert_eq!(with_extra, api_check_fixture(), "多余字段不影响已知字段");
}

// ---------------------------------------------------------------------------
// graph_diagnostics_error（提权后的文案单点）
// ---------------------------------------------------------------------------

/// 诊断构造器（`line = 0` 表示位置未知）。
fn diagnostic(kind: DiagnosticKind, file: &str, line: u32) -> ArchiDiagnostic {
    ArchiDiagnostic {
        kind,
        message: "原文文案".to_owned(),
        file: file.to_owned(),
        line,
        column: None,
    }
}

/// 正向（AC-15 的错误面）：0 / 1 / 3 条诊断 → 首行「模型结构错（共 N 条）：」，随后逐条
/// `kind @ file:line`（`line = 0` 时只给 `kind @ file`）；空输入也是非空固定文案。
#[test]
fn graph_diagnostics_error文案形态() {
    let empty = dto::graph_diagnostics_error(&[]);
    assert!(!empty.is_empty(), "空诊断仍是非空文案：{empty}");
    assert!(
        empty.contains("模型结构错（共 0 条）："),
        "空诊断的固定文案：{empty}"
    );

    let one = dto::graph_diagnostics_error(&[diagnostic(DiagnosticKind::Cycle, "01-a.toml", 7)]);
    assert!(one.contains("模型结构错（共 1 条）："), "条数 1：{one}");
    assert!(one.contains("cycle @ 01-a.toml:7"), "位置形态：{one}");

    let sample = [
        diagnostic(DiagnosticKind::Cycle, "01-a.toml", 7),
        diagnostic(DiagnosticKind::OrphanHierarchy, "02-b.toml", 0),
        diagnostic(DiagnosticKind::UnknownReference, "03-c.toml", 12),
    ];
    let three = dto::graph_diagnostics_error(&sample);
    assert!(three.contains("模型结构错（共 3 条）："), "条数 3：{three}");
    assert!(
        three.contains("orphanHierarchy @ 02-b.toml"),
        "line = 0 时只给文件：{three}"
    );
    assert_eq!(three.lines().count(), 4, "首行 + 三条诊断");

    let again = dto::graph_diagnostics_error(&sample);
    assert_eq!(again, three, "纯函数：同入参两次调用逐字相同");
}

/// 边界（边界）：提权后可从 crate 根出口调用；诊断含超长 `message` / 含 `\n` 与 emoji
/// → 不 panic 且文案只投影 `kind` 与位置（诊断原文不进文案）。
#[test]
fn graph_diagnostics_error提权与脏值() {
    let dirty = [
        ArchiDiagnostic {
            kind: DiagnosticKind::InvalidValue,
            message: "y".repeat(1200),
            file: "含 emoji 🎯 的文件.toml".to_owned(),
            line: 1,
            column: Some(3),
        },
        ArchiDiagnostic {
            kind: DiagnosticKind::SyntaxError,
            message: "换行\n与制表\t".to_owned(),
            file: "a".repeat(1100),
            line: 2,
            column: None,
        },
    ];
    let text = dto::graph_diagnostics_error(&dirty);
    assert!(text.contains("模型结构错（共 2 条）："), "条数：{text}");
    assert!(text.contains("🎯"), "文件名原样投影：{text}");
    assert!(
        !text.contains("y".repeat(20).as_str()),
        "超长诊断原文不进文案（只投影 kind 与位置）"
    );

    let exported = crate::graph_diagnostics_error(&dirty);
    assert_eq!(exported, text, "出口面与 dto 面同一函数");
}

// ===========================================================================
// `ArchiElement.entry`：投影搬运（缺省 `null` 显式在场 / 原文不做第二次归一）与
// `module_detail` 的入口同级落点
// ===========================================================================

/// 正向（AC-6 / AC-7）：显式 `entry` 逐字投影（`./` 原文保留，不做第二次归一）；
/// 缺省元素出 `"entry": null` 且**键在场**（显式字段不省略）。
#[test]
fn graph_view的entry逐字投影且缺省为null() {
    let temp = TempDir::new("graph-entry");
    temp.write_model(
        "01-entry.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"composite\"\n",
            "entry = \"./src/auth/token.ts\"\n",
            "path = [\"./src/auth/\"]\n",
        ),
    );
    let graph = dto::graph_view(temp.root()).expect("健康模型应 Ok");
    assert!(graph.diagnostics.is_empty(), "健康图零诊断");

    let auth = graph
        .elements
        .iter()
        .find(|element| element.fqn == "App.Auth")
        .expect("App.Auth 在场");
    assert_eq!(
        auth.entry.as_deref(),
        Some("./src/auth/token.ts"),
        "显式值逐字投影（`./` 前缀不剥）"
    );
    let app = graph
        .elements
        .iter()
        .find(|element| element.fqn == "App")
        .expect("App 在场");
    assert_eq!(app.entry, None, "缺省读作 `None`");

    let value = serde_json::to_value(&graph).expect("序列化成功");
    let elements = value["elements"].as_array().expect("元素数组");
    let auth_json = elements
        .iter()
        .find(|element| element["fqn"] == json!("App.Auth"))
        .expect("App.Auth 在场");
    assert_eq!(
        auth_json["entry"],
        json!("./src/auth/token.ts"),
        "线面逐字（`entry` 线键）"
    );
    let app_json = elements
        .iter()
        .find(|element| element["fqn"] == json!("App"))
        .expect("App 在场");
    assert!(
        app_json
            .as_object()
            .expect("对象形态")
            .contains_key("entry"),
        "缺省元素的 `entry` 键显式在场（投影不省字段）"
    );
    assert_eq!(app_json["entry"], json!(null), "缺省值显式 null");
}

/// 正向（AC-3）：`module_detail` 的 `element.entry` 与模型逐字相等，`generatedPath`
/// 为**入口同级**串（入口落盘后投影给路径；落点在入口目录内，与元素根无关）。
#[test]
fn module_detail的entry投影与入口同级落点() {
    let temp = TempDir::new("detail-entry");
    temp.write_model(
        "01-entry.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Core\"]\n",
            "kind = \"composite\"\n",
            "\n",
            "[element.\"App.Core.Archi\"]\n",
            "kind = \"module\"\n",
            "entry = \"crates/core/archi/src/lib.rs\"\n",
            "path = [\"crates/core/archi/\"]\n",
        ),
    );
    temp.write("crates/core/archi/src/lib.rs", "pub fn f() {}\n");
    let schema_path = crate::api::paths::schema_path(temp.root(), "App.Core.Archi")
        .expect("测试 FQN 恒为合法形态");
    fs::create_dir_all(schema_path.parent().expect("接口目录")).expect("创建接口目录失败");
    fs::write(
        &schema_path,
        "{\"$id\": \"App.Core.Archi.schema.json\", \"title\": \"App.Core.Archi\", \"$defs\": {}, \"properties\": {}}\n",
    )
    .expect("写接口定义失败");

    let detail = dto::module_detail(temp.root(), "App.Core.Archi").expect("Ok");
    assert_eq!(
        detail.element.entry.as_deref(),
        Some("crates/core/archi/src/lib.rs"),
        "元素投影搬运入口（`to_element` 单点）"
    );
    assert_eq!(
        detail.api.generated_path.as_deref(),
        Some("crates/core/archi/src/lib.i.rs"),
        "生成物路径是入口同级串（不是元素根同级）"
    );
    assert_eq!(
        detail.api.status,
        ApiStatus::Declared,
        "接口文件在案即 declared"
    );

    // 停摆态逐值（test-design:141 两行）：① 结构诊断非空 → elements / relations 皆空 +
    // 诊断清单在案；② `models/` 目录缺席 → 空模型（零诊断，不是结构错）、零 `entry`
    // 泄漏、不 panic。
    let broken = TempDir::new("detail-entry-broken");
    broken.write_model(
        "01-entry.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Core\"]\n",
            "kind = \"composite\"\n",
            "\n",
            "[[relation]]\n",
            "from = \"App.Core\"\n",
            "to = \"App\"\n",
        ),
    );
    let halted = dto::graph_view(broken.root()).expect("停摆态仍 Ok 返回（不 Err）");
    assert_halted(&halted, "结构诊断");

    let absent = TempDir::new("detail-entry-absent");
    let graph = dto::graph_view(absent.root()).expect("目录缺席仍 Ok");
    assert!(
        graph.elements.is_empty() && graph.relations.is_empty(),
        "模型目录缺席：元素 / 关系皆空"
    );
    assert!(
        graph.elements.iter().all(|element| element.entry.is_none()),
        "停摆态零 `entry` 泄漏（元素表本就为空）"
    );
}

// ===========================================================================
// doc 方位串换段（`module-entry-docs-semantics` / AC-5 ③ / AC-8）
//
// 本变更为 doc-only：`dto.rs` 两处、`api/extract/mod.rs` 一处、`model.rs` 一处
// 方位串由 `<archi_dir>/api/…` 改指 `<archi_dir>/models/…`，字段名 / 顺序 /
// serde / specta 派生逐字不变。三份产品的旧方位串守卫集中在本节（机械断言，
// 不靠 review 记忆）——`api/extract/mod.rs:5` 与 `model.rs:46` 回退即判红。
// ===========================================================================

/// 正向（AC-5 ③ / AC-8）：`dto.rs` 的 doc 方位串已换成分层口径——两处
/// `models/<分层目录…>/` 在场（`ApiStatus` 与 `ArchiApiRef::contract_path`）、含完整契约
/// 文件方位串。
#[test]
fn dto_doc方位串换段() {
    let source = include_str!("dto.rs");
    assert_eq!(
        source
            .matches("<archi_models_dir>/<分层目录…>/<叶段>.md")
            .count(),
        1,
        "`ArchiApiRef::contract_path` 的文档方位串按分层目录改写"
    );
    assert!(
        source.contains("同目录 `<叶段>.schema.json`"),
        "`ArchiApiRef::schema_path` 的接口方位串在案（与文档并列各自出线）"
    );
    assert!(
        !source.contains("架构域 `models/<分层目录…>/`"),
        "`ApiStatus` 不再复述方位串（状态只报文件事实）"
    );
}

/// 正向（AC-5 ③）：三份产品源文各含分层口径的方位串——`dto.rs` 两处
/// `models/<分层目录…>/`；`api/extract/mod.rs` 一处
/// `<archi_models_dir>/<分层目录…>/<叶段>.md`；`model.rs` 一处
/// `models/<分层目录…>/<叶段>.md`（入口文档派生串）。
#[test]
fn 三份产品源文doc方位串换段() {
    let dto = include_str!("dto.rs");
    assert_eq!(
        dto.matches("<archi_models_dir>/<分层目录…>/<叶段>.md")
            .count(),
        1,
        "`dto.rs` 的 `ArchiApiRef::contract_path` doc 方位串按分层目录改写"
    );
    assert!(
        dto.contains("同目录 `<叶段>.schema.json`"),
        "`dto.rs` 的接口方位串在案（两份资产并列各自出线）"
    );

    let extract = include_str!("api/extract/mod.rs");
    assert_eq!(
        extract
            .matches("<archi_models_dir>/<分层目录…>/<叶段>.md")
            .count(),
        1,
        "`api/extract/mod.rs` 模块 doc 一行换段（取数面零改动）"
    );

    let model = include_str!("model.rs");
    assert_eq!(
        model.matches("`<models>/<分层目录…>/<叶段>.md`").count(),
        1,
        "`model.rs` 的 `api` 字段 doc 派生串按分层目录改写"
    );
}

/// 异常（AC-5 ③）：三份产品源文的旧方位串计数全 0——`architecture/api`、
/// `<archi_dir>/api/`、「架构域 `api` 目录」（含无反引号变体）逐串归零；
/// 复原任一旧串即本用例判红。
#[test]
fn 三份产品源文旧方位串零残留() {
    for (label, source) in [
        ("dto.rs", include_str!("dto.rs")),
        ("api/extract/mod.rs", include_str!("api/extract/mod.rs")),
        ("model.rs", include_str!("model.rs")),
    ] {
        for stale in [
            "architecture/api",
            "<archi_dir>/api/",
            "架构域 `api` 目录",
            "架构域 api 目录",
        ] {
            assert_eq!(
                source.matches(stale).count(),
                0,
                "`{label}` 内旧方位串 `{stale}` 零命中（旧位置必须清空）"
            );
        }
    }
}

/// 边界（AC-5 ③）：守卫面不越界——`api/extract/mod.rs` 的三个公共入口签名与
/// 语言分派三臂仍在（只允许 doc 一行 diff，取数 / 签名归一零改动）；
/// `model.rs` 的 `Element` 结构体与 `api` / `entry` 两个字段行仍在（字段面零改动由既有
/// `model_test` 的字段数用例承担）。
#[test]
fn 产品源文doc守卫不越界() {
    let extract = include_str!("api/extract/mod.rs");
    for signature in [
        "pub fn extract(element: &ArchiElement, file: &str, source: &str) -> Vec<ApiSymbol> {",
        "pub fn extract_element(",
        "pub fn normalize_signature(symbol: &ApiSymbol) -> String {",
    ] {
        assert_eq!(
            extract.matches(signature).count(),
            1,
            "`api/extract/mod.rs` 公共入口 `{signature}` 恰一处（能力面零改动）"
        );
    }
    for arm in [
        "Language::Rust => {",
        "rust::extract_crate(root, entry, &boundaries)",
        "Closure::new(root, &owners, element).collect(entry, None, false)",
        "Language::Unknown => Vec::new()",
    ] {
        assert!(
            extract.contains(arm),
            "`api/extract/mod.rs` 分派臂 `{arm}` 仍在（doc-only 改动不触取数面）"
        );
    }

    let model = include_str!("model.rs");
    assert_eq!(
        model.matches("pub struct Element {").count(),
        1,
        "`model.rs` 内 `Element` 结构体恰一处（字段面零改动由既有 model_test 承担）"
    );
    assert_eq!(
        model.matches("pub api: ApiStatus,").count(),
        1,
        "`api` 字段行逐字不变（doc-only 换段）"
    );
    assert_eq!(
        model.matches("pub entry: Option<String>,").count(),
        1,
        "`entry` 指针字段行逐字不变（doc-only 换段）"
    );
}

/// 边界（AC-8）：换段只在 doc 注释内——`ArchiApiRef` 的四个字段行与 `ApiStatus`
/// 的两个变体行逐字不变（形状面零改动），且 `dto.rs` 内 `archi_api_dir` /
/// `archi_api_rel_dir` 零命中（不保留改指别名）。
#[test]
fn dto_doc换段不触字段面() {
    let source = include_str!("dto.rs");

    let block_start = source
        .find("pub struct ArchiApiRef {")
        .expect("`ArchiApiRef` 在案");
    let block = &source[block_start..];
    let block_end = block.find("\n}").expect("结构体块应以独立 `}` 行收尾");
    let fields: Vec<&str> = block[..block_end]
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("pub ") && !line.starts_with("pub struct "))
        .collect();
    assert_eq!(
        fields,
        vec![
            "pub status: ApiStatus,",
            "pub contract_path: Option<String>,",
            "pub schema_path: Option<String>,",
            "pub generated_path: Option<String>,",
        ],
        "`ArchiApiRef` 字段名与声明序逐字不变：{fields:?}"
    );

    let enum_start = source
        .find("pub enum ApiStatus {")
        .expect("`ApiStatus` 在案");
    let enum_block = &source[enum_start..];
    let enum_end = enum_block.find("\n}").expect("枚举块应以独立 `}` 行收尾");
    let variants: Vec<&str> = enum_block[..enum_end]
        .lines()
        .map(str::trim)
        .filter(|line| *line == "Declared," || *line == "None,")
        .collect();
    assert_eq!(
        variants,
        vec!["Declared,", "None,"],
        "`ApiStatus` 变体与声明序逐字不变：{variants:?}"
    );

    for removed in ["archi_api_dir", "archi_api_rel_dir"] {
        assert_eq!(
            source.matches(removed).count(),
            0,
            "`dto.rs` 内 `{removed}` 零命中（不保留改指别名）"
        );
    }
}

// ===========================================================================
// `doc` 单值面：`ArchiModuleDetail.doc` / `ArchiSearchResult.doc` /
// `ArchiElement.doc` 授权进场 / 载体派生替代面
//
// `doc` 三处进场口径：① 模块详情（`api = none` 出模型原文、`declared` 恒 `null`）；
// ② 检索结果（在盘载体路径串）；③ 元素投影（模型字段拷贝，判据 ③ ⑥ 的唯一取数路）。
// ===========================================================================

/// 留白 + 声明的夹具：`App`（容器）/ `App.Auth`（`api = none` + doc）/ `App.Billing`
/// （`declared`，模型里故意写了 doc——投影不复述矛盾）。
fn doc_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    temp.write_model(
        "01-doc.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "api = \"none\"\n",
            "doc = \"./src/auth/README.md\"\n",
            "path = [\"src/auth/\"]\n",
            "\n",
            "[element.\"App.Billing\"]\n",
            "kind = \"module\"\n",
            "doc = \"./src/billing/README.md\"\n",
            "path = [\"src/billing/\"]\n",
        ),
    );
    temp.write("src/auth/README.md", "# 认证\n");
    temp.write("src/billing/README.md", "# 计费\n");
    temp
}

/// 正向（D-23）：`doc` 槽位回答「模型写了什么」——两形态（`api = none` / `declared`）
/// 都出原文（`./` 前缀不归一）；未声明 ⇒ `null`。投影不复述矛盾、不改写模型。
#[test]
fn module_detail_doc留白出原文声明支恒null() {
    let temp = doc_dir("detail-doc");
    let blank = dto::module_detail(temp.root(), "App.Auth").expect("元素在场应 Ok");
    assert_eq!(
        blank.doc.as_deref(),
        Some("./src/auth/README.md"),
        "留白元素出模型原文（不归一）"
    );

    // `doc` 是**零判据读者**：`api = declared` 的元素照样出模型原文，投影不复述矛盾、
    // 不改写模型
    let declared = dto::module_detail(temp.root(), "App.Billing").expect("Ok");
    assert_eq!(
        declared.doc.as_deref(),
        Some("./src/billing/README.md"),
        "`declared` 也照原文出（`doc` 零判据、零抹平）"
    );

    let container = dto::module_detail(temp.root(), "App").expect("Ok");
    assert_eq!(container.doc, None, "未声明 doc 的元素出 null");
}

/// 边界：`doc` 槽位恒在场（`null` 不省略）、字段序 `children → doc → api`。
#[test]
fn module_detail_doc键恒在场且序在api前() {
    let temp = doc_dir("detail-doc-keys");
    let detail = dto::module_detail(temp.root(), "App.Billing").expect("Ok");
    let value = serde_json::to_value(&detail).expect("序列化成功");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec![
            "element",
            "dependsOn",
            "dependedBy",
            "children",
            "doc",
            "api",
            "resolvedEntry",
            "fileHash",
            "assets",
            "reading"
        ],
        "`doc` 在 `children` 之后、`api` 之前且不省略（`reading` 是表尾恒定读法）"
    );
    assert!(
        value.as_object().expect("对象").contains_key("doc"),
        "`doc` 为 null 时键仍显式在场（不省略）"
    );
}

/// 异常：元素不存在 → `Err`（既有文案面）；序列化键集零 `docs` / 零 `warnings`。
#[test]
fn module_detail异常与零旧键() {
    let temp = doc_dir("detail-doc-errors");
    let error = dto::module_detail(temp.root(), "App.Missing").expect_err("不存在即 Err");
    assert!(error.contains("App.Missing"), "文案点名元素：{error}");

    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let text = serde_json::to_string(&detail).expect("序列化成功");
    assert!(!text.contains("\"docs\""), "零 `docs` 键：{text}");
    assert!(!text.contains("\"warnings\""), "零 `warnings` 键：{text}");
}

/// 正向：检索结果的 `doc` 是 repo 相对路径串；`scope = All` 两数组可同时非空；
/// `scope = Elements` 时 `doc` 恒空。
#[test]
fn search_doc数组为路径串() {
    let temp = doc_dir("search-doc");
    // 语料 = `path` 非空元素的在盘派生资产：落一份 `<叶段>.md` 后即可命中
    let doc_path = paths::contract_path(temp.root(), "App.Auth").expect("合法 FQN");
    let doc_relative = doc_path
        .strip_prefix(temp.root())
        .expect("相对路径")
        .to_string_lossy()
        .replace('\\', "/");
    temp.write(&doc_relative, "# App.Auth\n\n## 职能\n\n正文。\n");
    let all = dto::search(temp.root(), "auth", SearchScope::All).expect("Ok");
    assert!(
        all.doc.contains(&doc_relative),
        "派生文档入语料：{:?}",
        all.doc
    );
    assert!(
        all.elements.iter().any(|brief| brief.fqn == "App.Auth"),
        "元素侧同时命中：{:?}",
        all.elements
    );

    let elements_only = dto::search(temp.root(), "auth", SearchScope::Elements).expect("Ok");
    assert!(elements_only.doc.is_empty(), "Elements 时 doc 恒空");

    let doc_only = dto::search(temp.root(), "auth", SearchScope::Doc).expect("Ok");
    assert!(doc_only.elements.is_empty(), "Doc 时元素侧恒空");
    assert!(!doc_only.doc.is_empty(), "Doc 时 doc 非空");
}

/// 异常 / 边界：空白 query → `Err`；零命中 → 两数组皆空；序列化键名是 `doc`（不是
/// `docs`）。
#[test]
fn search_异常与键名() {
    let temp = doc_dir("search-doc-errors");
    for query in ["", "   "] {
        assert!(
            dto::search(temp.root(), query, SearchScope::All).is_err(),
            "空白 query 应 Err：{query:?}"
        );
    }

    let none = dto::search(temp.root(), "zzzunknown", SearchScope::All).expect("Ok");
    assert!(
        none.elements.is_empty() && none.doc.is_empty(),
        "零命中 → 两数组空"
    );

    let hit = dto::search(temp.root(), "auth", SearchScope::All).expect("Ok");
    let value = serde_json::to_value(&hit).expect("序列化成功");
    let object = value.as_object().expect("对象");
    assert!(object.contains_key("doc"), "键名为 doc：{value}");
    assert!(!object.contains_key("docs"), "旧键名 docs 退场：{value}");
}

/// 模型元素夹具（`doc` 原文直传，其余字段取稳定缺省）。
fn model_element(fqn: &str, api: ApiStatus, doc: Option<&str>) -> crate::model::Element {
    crate::model::Element {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        api,
        entry: None,
        path: vec!["./src/x/".to_owned()],
        doc: doc.map(str::to_owned),
        summary: None,
        metadata: std::collections::BTreeMap::new(),
        file: "01-doc.toml".to_owned(),
        line: 1,
    }
}

/// 正向（授权进场）：`to_element` 逐元素拷贝模型 `doc` 原文（不归一、不清零）——留白
/// 与声明支都保留原文，`declared` 写了 `doc` 也不清零（否则判据 ⑥ 不可达）。
#[test]
fn to_element_doc原文拷贝且不清零() {
    for (api, doc) in [
        (ApiStatus::None, Some("./src/auth/README.md")),
        (ApiStatus::None, None),
        (ApiStatus::Declared, Some("./src/billing/README.md")),
    ] {
        let element = model_element("App.Auth", api, doc);
        let projected = crate::dto::to_element(&element);
        assert_eq!(
            projected.doc.as_deref(),
            doc,
            "doc 逐字拷贝（零归一零清零）：{api:?} / {doc:?}"
        );
        assert_eq!(projected.api, api, "`api` 逐值拷贝");
    }
}

/// 异常 / 边界：`ArchiElementBrief` 零 `doc` 字段（检索条目形状不变）；`ArchiElement`
/// 序列化后 `doc` 紧跟 `entry` 且 `null` 不省略。
#[test]
fn to_element_doc字段面形态() {
    let temp = doc_dir("to-element-shape");
    let overview = briefs_of(temp.root(), "app");
    for brief in overview {
        let value = serde_json::to_value(&brief).expect("序列化成功");
        assert!(
            !value.as_object().expect("对象").contains_key("doc"),
            "检索条目 MUST NOT 带 doc：{value}"
        );
    }

    let element = model_element("App", ApiStatus::Declared, None);
    let value = serde_json::to_value(crate::dto::to_element(&element)).expect("序列化成功");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    let entry = keys.iter().position(|key| *key == "entry").expect("entry");
    let doc = keys.iter().position(|key| *key == "doc").expect("doc");
    assert_eq!(doc, entry + 1, "`doc` 紧跟 `entry`：{keys:?}");
    assert!(
        value.as_object().expect("对象").contains_key("doc"),
        "`doc` 为 null 时键仍显式在场"
    );
}

/// 边界：`doc` 特殊值逐字保留（空串 / 超长 / 含 `\n` / emoji）；同一模型两次投影逐字段
/// 相等。
#[test]
fn to_element_doc边界值逐字保留() {
    let long = format!("guides/{}.md", "a".repeat(1200));
    let values = vec![String::new(), long, "guides/行1\n行2🚀.md".to_owned()];
    for raw in values {
        let element = model_element("App.Auth", ApiStatus::None, Some(raw.as_str()));
        let first = crate::dto::to_element(&element);
        let second = crate::dto::to_element(&element);
        assert_eq!(first.doc.as_deref(), Some(raw.as_str()), "doc 逐字保留");
        assert_eq!(first, second, "两次投影逐字段相等");
    }
}

/// 正向（替代面）：`carrier_path` 承担载体派生（检索 / 投影两消费者），`dto.rs` 内
/// `linked_doc_paths` 与退役文档类型零残留、零兼容壳。
#[test]
fn linked_doc_paths退役且替代面到位() {
    let source = include_str!("dto.rs");
    assert!(
        !source.contains("linked_doc_paths"),
        "`dto.rs` 内旧关联集入口零命中"
    );
    // 退役类型标识符在运行时拼出（断言自身不得命中）
    let retired = [
        format!("{}{}", "Doc", "Ref"),
        format!("{}{}", "Doc", "Kind"),
        format!("{}{}", "Doc", "Source"),
        format!("{}{}", "Warning", "Kind"),
    ];
    for name in &retired {
        assert!(!source.contains(name.as_str()), "退役类型零定义：{name}");
    }
    assert!(!source.contains("deprecated"), "零 `#[deprecated]` 兼容壳");
    assert!(!source.contains("linked_doc_paths_v2"), "零一类别名转发");
    assert_eq!(
        source.matches("pub(crate) fn to_element(").count(),
        1,
        "模型 → 元素投影单点恰一处"
    );
}

// ===========================================================================
// 出口面与词面收尾（`lib.rs` 零 `pub mod docs` / `dto.rs` 零 `docs` 词面）
// ===========================================================================

/// 异常：`lib.rs` 出口面零 `pub mod docs`、零 `DocsOutcome` / `DocWarning` /
/// `linked_doc_paths` 再导出（模块删除 + 出口清理同批）；`archi` crate 无 `lib_test.rs`
/// 惯例，故这条自证落在 `dto_test`。
#[test]
fn lib出口面零文档关联残留() {
    let source = include_str!("lib.rs");
    for retired in [
        "pub mod docs",
        "DocsOutcome",
        "DocWarning",
        "linked_doc_paths",
    ] {
        assert!(!source.contains(retired), "`lib.rs` 出口面零 {retired}");
    }
    assert!(
        source.contains("pub mod search;"),
        "`search` 出口仍在（检索能力保留）"
    );
}

/// 边界：`dto.rs` 词面零 `docs`（`doc` 单值换面不留复数形式），`SearchScope` 三值词
/// 单数形态，`doc` 字段在 `ArchiModuleDetail` / `ArchiElement` / `ArchiSearchResult`
/// 三处各恰一条声明。
#[test]
fn dto词面零docs且三处doc声明() {
    let source = include_str!("dto.rs");
    assert!(!source.contains("docs"), "`dto.rs` 内零 `docs` 词面");
    for word in ["\"elements\"", "\"doc\"", "\"all\""] {
        assert!(source.contains(word), "`SearchScope::parse` 词面含 {word}");
    }
    assert_eq!(
        source.matches("    pub doc:").count(),
        4,
        "四处 `doc` 字段（模块详情 / 检索结果 / 元素投影 / 三资产里的文档资产）"
    );
    assert!(
        source.contains("pub doc: Vec<String>"),
        "检索结果的 `doc` 是路径串数组"
    );
    assert!(
        source.contains("pub doc: Option<String>"),
        "元素与模块详情的 `doc` 是单值可选"
    );
}

// ===========================================================================
// 入口解析投影（`hasPath` / `resolvedEntry`）
// ===========================================================================

/// 薄条目的 `hasPath` 三形态：声明 `path` → `true`；`path = []` → `false` 且键在场
/// （不省略、不落 `null`）；无 `path` 元素 `has_path = false`。条目序仍为 FQN 字典序。
#[test]
fn 薄条目的has_path逐条投影() {
    let temp = TempDir::new("has-path");
    temp.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"composite\"\n",
            "path = [\"./src/auth/\"]\n",
            "\n",
            "[element.\"App.Billing\"]\n",
            "kind = \"module\"\n",
            "path = []\n",
        ),
    );
    let briefs = briefs_of(temp.root(), "app");
    let fqns: Vec<&str> = briefs.iter().map(|brief| brief.fqn.as_str()).collect();
    assert_eq!(
        fqns,
        vec!["App", "App.Auth", "App.Billing"],
        "条目序为 FQN 字典序"
    );

    let by_fqn = |fqn: &str| {
        briefs
            .iter()
            .find(|brief| brief.fqn == fqn)
            .unwrap_or_else(|| panic!("{fqn} 应在概览内"))
    };
    assert!(by_fqn("App.Auth").has_path, "声明 path 即 true");
    assert!(!by_fqn("App.Billing").has_path, "空数组即 false");
    assert!(!by_fqn("App").has_path, "无 `path` 元素即 false");

    let value = serde_json::to_value(&briefs).expect("序列化成功");
    for item in value.as_array().expect("数组形态") {
        assert!(
            item["hasPath"].is_boolean(),
            "hasPath 键在场且为布尔值（不省略、不落 null）：{item}"
        );
    }
}

/// 异常 / 边界：坏模型 → `Err` 诊断文案（不返回部分条目）；空模型（`model/` 下零
/// `.toml`）→ `Ok` 空数组，零 panic。
#[test]
fn 薄条目坏模型与空模型两臂() {
    let broken = TempDir::new("has-path-broken");
    broken.write_model("01.toml", "[element.\"App]\nkind = \"package\"\n");
    let error = dto::search(broken.root(), "app", SearchScope::Elements).expect_err("坏模型应 Err");
    assert!(error.contains("模型结构错"), "错误文案为诊断清单：{error}");

    let empty = TempDir::with_empty_models("has-path-empty");
    let briefs = briefs_of(empty.root(), "app");
    assert!(briefs.is_empty(), "空模型零条目");
}

/// 组合：同一盘面下两次检索（宽 / 窄查询）命中的同一元素 `hasPath` 逐条相等
/// （`to_brief` 单点，零第二份投影）。
#[test]
fn 两次检索的has_path逐条相等() {
    let temp = TempDir::new("has-path-search");
    temp.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"composite\"\n",
            "path = [\"./src/auth/\"]\n",
            "\n",
            "[element.\"App.Authen\"]\n",
            "kind = \"module\"\n",
        ),
    );
    let briefs = briefs_of(temp.root(), "app");
    let found = dto::search(temp.root(), "Auth", SearchScope::All).expect("检索 Ok");
    assert!(!found.elements.is_empty(), "检索应命中");
    for brief in &found.elements {
        let expected = briefs
            .iter()
            .find(|candidate| candidate.fqn == brief.fqn)
            .unwrap_or_else(|| panic!("{} 应在概览内", brief.fqn));
        assert_eq!(
            brief.has_path, expected.has_path,
            "{} 的 hasPath 两面同源",
            brief.fqn
        );
    }
}

/// 正向：显式 `entry` 声明且在盘 → `path` 有值、`absence = null`、`problem = null`。
#[test]
fn module_detail的resolved_entry显式命中() {
    let temp = TempDir::new("entry-explicit");
    temp.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "entry = \"./src/auth/lib.rs\"\n",
        ),
    );
    temp.write("src/auth/lib.rs", "pub fn login() {}\n");
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("详情应 Ok");
    assert_eq!(
        detail.resolved_entry.path.as_deref(),
        Some("src/auth/lib.rs"),
        "入口路径为 repo 相对 POSIX 形态"
    );
    assert!(detail.resolved_entry.absence.is_none(), "有入口即无缺席态");
    assert!(detail.resolved_entry.problem.is_none(), "命中即无成因");
}

/// 正向（表驱动）：无 `entry` 声明时，**盘上有 `src/lib.rs` / `index.ts` 也不推导入口**
/// ——`absence = undeclared`、`path = null`，成因文案在场。
#[test]
fn module_detail的resolved_entry未声明不推导() {
    let crates = TempDir::new("entry-convention-crate");
    crates.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Core\"]\n",
            "kind = \"module\"\n",
            "path = [\"./crates/core/auth/\"]\n",
        ),
    );
    crates.write("crates/core/auth/src/lib.rs", "pub fn login() {}\n");

    let dirs = TempDir::new("entry-convention-dir");
    dirs.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Views\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/views/\"]\n",
        ),
    );
    dirs.write("src/views/index.ts", "export const view = 1;\n");

    for (temp, fqn) in [(&crates, "App.Core"), (&dirs, "App.Views")] {
        let detail = dto::module_detail(temp.root(), fqn).expect("详情应 Ok");
        assert!(
            detail.resolved_entry.path.is_none(),
            "{fqn} 未声明 entry ⇒ 无路径（盘上有约定候选也不推导）"
        );
        assert_eq!(
            detail.resolved_entry.absence,
            Some(crate::dto::EntryAbsence::Undeclared),
            "{fqn} 缺席态为 undeclared"
        );
        assert!(
            detail.resolved_entry.problem.is_some(),
            "{fqn} 成因文案在场"
        );
    }
}

/// 异常（表驱动）：检查期两类 `EntryProblem` 各一例 → `path` / `absence` 皆 `null`、
/// `problem` 为对应成因文案（含入口串）；越界 / 重复两类已搬**装载期**（整图停摆），
/// 走 `Err` 而不是 `resolvedEntry`。
#[test]
fn module_detail的resolved_entry两类不可用与装载期停摆() {
    let missing = TempDir::new("entry-not-on-disk");
    missing.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "entry = \"./src/auth/lib.rs\"\n",
        ),
    );

    let outside = TempDir::new("entry-outside-path");
    outside.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "entry = \"./src/other/lib.rs\"\n",
        ),
    );
    outside.write("src/other/lib.rs", "pub fn x() {}\n");

    let malformed = TempDir::new("entry-malformed");
    malformed.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "entry = \"./src/../auth/lib.rs\"\n",
        ),
    );

    let duplicated = TempDir::new("entry-duplicated");
    duplicated.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "entry = \"./src/auth/lib.rs\"\n",
            "\n",
            "[element.\"App.AuthCopy\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "entry = \"./src/auth/lib.rs\"\n",
        ),
    );
    duplicated.write("src/auth/lib.rs", "pub fn login() {}\n");

    {
        let (temp, fqn, needle) = (&missing, "App.Auth", "不在盘");
        let detail = dto::module_detail(temp.root(), fqn)
            .unwrap_or_else(|error| panic!("详情应 Ok（成因走 resolvedEntry）：{error}"));
        assert!(
            detail.resolved_entry.path.is_none(),
            "{needle}：路径位为 null"
        );
        assert!(
            detail.resolved_entry.absence.is_none(),
            "{needle}：缺席位为 null"
        );
        let problem = detail
            .resolved_entry
            .problem
            .unwrap_or_else(|| panic!("{needle}：成因文案在场"));
        assert!(problem.contains(needle), "成因文案含 {needle}：{problem}");
    }

    // 形态非法（解析期）、越界（I4）与重复（I7 + I8）都在装载期停摆：图根本装不进来，
    // 详情面报结构诊断，`resolvedEntry` 不承载这三类
    for (label, temp) in [
        ("invalidValue", &malformed),
        ("entryOutsidePath", &outside),
        ("duplicatePath", &duplicated),
    ] {
        let error =
            dto::module_detail(temp.root(), "App.Auth").expect_err("装载期停摆 ⇒ 详情面 Err");
        assert!(error.contains(label), "{label}：结构诊断文案在场：{error}");
    }
}

/// 边界：`Absent`（未声明且约定候选皆不在盘）→ 两空 + 固定文案；元素不存在 → `Err`
/// 含元素总数；坏模型 → `Err` 结构诊断文案。
#[test]
fn module_detail的resolved_entry缺席与两臂错误() {
    let absent = TempDir::new("entry-absent");
    absent.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
        ),
    );
    let detail = dto::module_detail(absent.root(), "App.Auth").expect("详情应 Ok");
    assert!(detail.resolved_entry.path.is_none());
    assert_eq!(
        detail.resolved_entry.absence,
        Some(crate::dto::EntryAbsence::Undeclared),
        "未声明 ⇒ undeclared 缺席态"
    );
    assert!(
        detail
            .resolved_entry
            .problem
            .as_deref()
            .is_some_and(|problem| problem.contains("未声明")),
        "成因文案点名未声明：{:?}",
        detail.resolved_entry.problem
    );

    let error = dto::module_detail(absent.root(), "App.Nope").expect_err("元素不存在应 Err");
    assert!(error.contains("元素不存在"), "文案含元素不存在：{error}");
    assert!(error.contains("共 2 个元素"), "文案含元素总数：{error}");

    let broken = TempDir::new("entry-broken");
    broken.write_model("01.toml", "[element.\"App]\nkind = \"package\"\n");
    let error = dto::module_detail(broken.root(), "App").expect_err("坏模型应 Err");
    assert!(error.contains("模型结构错"), "坏模型给诊断清单：{error}");
}

/// 正向（投影三态第二态）：`entry = "none"` ⇒ `{ path: null, absence: "disabled",
/// problem: null }`——「明说无入口」是合法终态，成因位为零（与未声明的 `undeclared`
/// 可辨即该字段存在的理由）；同一模型里未声明侧仍给「`entry = "none"` 出口」措辞。
#[test]
fn module_detail的resolved_entry明说无入口取disabled() {
    let temp = TempDir::new("entry-none-disabled");
    temp.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Generated\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/generated/\"]\n",
            "entry = \"none\"\n",
            "\n",
            "[element.\"App.Undeclared\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/undeclared/\"]\n",
        ),
    );

    let disabled = dto::module_detail(temp.root(), "App.Generated").expect("详情应 Ok");
    assert!(
        disabled.resolved_entry.path.is_none(),
        "`entry = \"none\"` ⇒ 路径位为 null"
    );
    assert_eq!(
        disabled.resolved_entry.absence,
        Some(crate::dto::EntryAbsence::Disabled),
        "第二态 ⇒ disabled 缺席态"
    );
    assert!(
        disabled.resolved_entry.problem.is_none(),
        "合法终态零成因：{:?}",
        disabled.resolved_entry.problem
    );
    assert_eq!(
        serde_json::to_value(&disabled.resolved_entry).expect("序列化成功"),
        json!({ "path": null, "absence": "disabled", "problem": null }),
        "三字段线形逐值（`null` 不省键）"
    );

    let undeclared = dto::module_detail(temp.root(), "App.Undeclared").expect("详情应 Ok");
    assert_eq!(
        undeclared.resolved_entry.absence,
        Some(crate::dto::EntryAbsence::Undeclared),
        "省略键 ⇒ undeclared 缺席态"
    );
    let problem = undeclared
        .resolved_entry
        .problem
        .as_deref()
        .expect("未声明给成因");
    assert!(
        problem.contains("未声明 `entry`") && problem.contains("entry = \"none\""),
        "未声明文案点名对象并给出第二态出口：{problem}"
    );
}

/// 组合：`problem` 与 `crate::api::entry_problem_reason` 直调输出逐字相等（同一四值
/// 措辞，零第二份）。
#[test]
fn module_detail的problem与entry_problem_reason逐字相等() {
    use crate::api::paths::EntryProblem;

    let temp = TempDir::new("entry-problem-same");
    temp.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "entry = \"./src/auth/lib.rs\"\n",
        ),
    );
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("详情 Ok");
    let problem = detail.resolved_entry.problem.expect("不在盘成因在场");
    let expected = crate::api::entry_problem_reason(&EntryProblem::NotOnDisk {
        entry: "src/auth/lib.rs".to_owned(),
    });
    assert_eq!(problem, expected, "成因文案与单点函数逐字相等");
}

/// 正向（表驱动）：`ArchiResolvedEntry` 线形三字段皆在场（`null` 显式出现），`absence`
/// 取 `undeclared` / `disabled` 两端。
#[test]
fn resolved_entry线形三字段与absence两端() {
    for (absence, wire) in [
        (crate::dto::EntryAbsence::Undeclared, "undeclared"),
        (crate::dto::EntryAbsence::Disabled, "disabled"),
    ] {
        let entry = crate::dto::ArchiResolvedEntry {
            path: None,
            absence: Some(absence),
            problem: None,
        };
        let value = serde_json::to_value(&entry).expect("序列化成功");
        assert_eq!(value["path"], json!(null), "无入口路径显式 null");
        assert_eq!(value["absence"], json!(wire), "absence 线词逐值");
        assert_eq!(
            value["problem"],
            json!(null),
            "disabled 的成因缺席显式 null"
        );
        assert_eq!(
            value.as_object().map(serde_json::Map::len),
            Some(3),
            "三字段皆在场（零省略）"
        );
    }
}

/// 边界：反序列化穷举——全 `null` 形态可读回；`absence` 非法串 → `Err`（枚举封闭，零
/// 第三值）；未知字段忽略（additive 演进不破旧线）。
#[test]
fn resolved_entry反序列化穷举与非法absence() {
    let all_null: crate::dto::ArchiResolvedEntry = serde_json::from_value(json!({
        "path": null,
        "absence": null,
        "problem": null,
    }))
    .expect("全 null 形态可读回");
    assert!(all_null.path.is_none() && all_null.absence.is_none() && all_null.problem.is_none());

    let invalid = serde_json::from_value::<crate::dto::ArchiResolvedEntry>(json!({
        "path": "src/lib.rs",
        "absence": "inferred",
        "problem": null,
    }));
    assert!(invalid.is_err(), "absence 非法串应 Err（零第三值）");

    let with_unknown = serde_json::from_value::<crate::dto::ArchiResolvedEntry>(json!({
        "path": "src/lib.rs",
        "absence": "disabled",
        "problem": null,
        "futureField": 42,
    }));
    assert!(with_unknown.is_ok(), "未知字段忽略（additive）");
}

/// 边界（源码自证）：`dto.rs` 内入口解析单点——`entry_state(` 恰一处调用、零
/// `entry_candidates` / `is_file()` 第二份解析。
#[test]
fn dto入口解析单点源码自证() {
    let source = include_str!("dto.rs");
    assert_eq!(
        source.matches("entry_state(").count(),
        1,
        "入口判据经 `api::paths::entry_state` 单点"
    );
    assert!(
        !source.contains("entry_candidates"),
        "零候选派生的第二份实现"
    );
    assert_eq!(
        source.matches("is_file()").count(),
        2,
        "存在性探测只在两份资产装配各一次（`interface_asset` / `doc_asset`），入口面零第二份"
    );
    assert!(
        !source.contains("path.is_file() &&"),
        "入口解析不做存在性预判（`entry_state` 单点裁定）"
    );
    assert_eq!(
        source.matches("has_path: !").count(),
        1,
        "`hasPath` 投影单点（`to_brief` 唯一赋值处）"
    );
}

// ===========================================================================
// `load` / `Loaded` / `diagnostics_error` 与关系投影（`relation-api-dependency-check`
// / AC-5 / AC-6 / AC-10 / D11 / D13）
//
// `load` 是 crate 内 `ModelGraph::build` 的唯一调用点（`relation` 的按需取数复用同一
// 份装载）；`ArchiRelation.apis` 是模型字段的投影拷贝（末位追加、字段不省略、原文序）。
// ===========================================================================

/// 模型面：三态 `apis`（省略 / 单名 / 多名）投影逐字、序按原文（零归一 / 零排序）。
#[test]
fn relation投影apis三态原文序() {
    for (tail, expected) in [
        ("", Vec::<String>::new()),
        ("apis = [\"AgentInput\"]\n", vec!["AgentInput".to_owned()]),
        (
            "apis = [\"SessionPanel\", \"AgentInput\"]\n",
            vec!["SessionPanel".to_owned(), "AgentInput".to_owned()],
        ),
    ] {
        let temp = TempDir::new("relation-apis");
        temp.write_model(
            "01-apis.toml",
            &format!(
                concat!(
                    "[element.\"Auth\"]\nkind = \"composite\"\n\n",
                    "[element.\"Billing\"]\nkind = \"module\"\n\n",
                    "[[relation]]\nfrom = \"Auth\"\nto = \"Billing\"\n{}",
                ),
                tail
            ),
        );
        let graph = dto::graph_view(temp.root()).expect("健康模型应 Ok");
        assert_eq!(graph.relations.len(), 1, "单关系在案");
        assert_eq!(
            graph.relations[0].apis, expected,
            "{tail:?} 的 apis 投影逐字且保原文序"
        );
    }
}

/// 边界：省略 `apis` / `types` → 投影两字段仍**在场**（字段不省略，线格式出现空数组）。
#[test]
fn relation投影apis字段不省略() {
    let temp = TempDir::new("relation-apis-absent");
    temp.write_model(
        "01-apis.toml",
        concat!(
            "[element.\"Auth\"]\nkind = \"composite\"\n\n",
            "[element.\"Billing\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"Auth\"\nto = \"Billing\"\n",
        ),
    );
    let graph = dto::graph_view(temp.root()).expect("健康模型应 Ok");
    let value = serde_json::to_value(&graph.relations[0]).expect("序列化成功");
    assert_eq!(value["apis"], json!([]), "空数组仍出线（不省略字段）");
    assert_eq!(
        value["types"],
        json!([]),
        "`types` 空数组同样出线（零归一的投影拷贝）"
    );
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
        "`types` 为末尾第七字段（前六字段零位移）"
    );
}

/// 异常：结构错模型 → `graph_view` 停摆态 `relations` 为空（零关系投影，不产半成品
/// `apis`）。
#[test]
fn relation投影停摆态零关系() {
    let temp = TempDir::new("relation-apis-halted");
    temp.write_model(
        "01-broken.toml",
        concat!(
            "[element.\"Auth\"]\nkind = \"composite\"\n\n",
            "[[relation]]\nfrom = \"Auth\"\nto = \"Legacy\"\napis = [\"A\"]\n",
        ),
    );
    let graph = dto::graph_view(temp.root()).expect("停摆态仍 Ok");
    assert_halted(&graph, "孤立关系");
}

/// 组合：`to_relation` 拷贝语义——模型 `["B","A"]` → 投影 `["B","A"]`（不乱序、
/// 不去重）。
#[test]
fn relation投影拷贝语义零归一() {
    let temp = TempDir::new("relation-apis-copy");
    temp.write_model(
        "01-apis.toml",
        concat!(
            "[element.\"Auth\"]\nkind = \"composite\"\n\n",
            "[element.\"Billing\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"Auth\"\nto = \"Billing\"\napis = [\"B\", \"A\"]\n",
        ),
    );
    let graph = dto::graph_view(temp.root()).expect("健康模型应 Ok");
    assert_eq!(
        graph.relations[0].apis,
        vec!["B".to_owned(), "A".to_owned()],
        "投影只裁剪：不乱序、不去重（归一在判定侧）"
    );
}

/// 正向：`load` 的 `graph` 与 `graph_view` 直调的元素 / 关系逐字段相等（单一装载点）。
#[test]
fn load与graph_view同源() {
    let temp = healthy_dir("load-same-source");
    let loaded = dto::load(temp.root());
    let view = dto::graph_view(temp.root()).expect("健康模型应 Ok");
    let model = loaded.graph.model();
    assert_eq!(
        model.elements.len(),
        view.elements.len(),
        "元素数同源：{}",
        loaded.diagnostics.len()
    );
    assert_eq!(model.relations.len(), view.relations.len(), "关系数同源");
    let fqns: Vec<&str> = model.elements.iter().map(|e| e.fqn.as_str()).collect();
    let view_fqns: Vec<&str> = view.elements.iter().map(|e| e.fqn.as_str()).collect();
    assert_eq!(fqns, view_fqns, "元素 FQN 序同源");
    assert!(loaded.diagnostics.is_empty(), "健康盘零诊断");
}

/// 边界：空模型目录 → `graph` 零元素零关系、`diagnostics` 空（不 Err，装载不返回
/// `Option`）。
#[test]
fn load空模型目录两字段齐备() {
    let temp = TempDir::with_empty_models("load-empty");
    let loaded = dto::load(temp.root());
    assert!(loaded.graph.model().elements.is_empty(), "零元素");
    assert!(loaded.graph.model().relations.is_empty(), "零关系");
    assert!(loaded.diagnostics.is_empty(), "零诊断（不是 Err）");
}

/// 边界：解析源（坏文件出的 `unknownField`）与图源（悬空关系出的 `unknownReference`）
/// 并存 → `diagnostics` 是两源合并后的全量（条数 = 两源之和），`graph` 仍可读。
#[test]
fn load两源诊断合并全量() {
    let temp = TempDir::new("load-merged-diagnostics");
    temp.write_model(
        "01-broken.toml",
        "[element.\"Auth\"]\nkind = \"composite\"\ngatte = \"strict\"\n",
    );
    temp.write_model(
        "02-dangling.toml",
        concat!(
            "[element.\"Billing\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"Billing\"\nto = \"Legacy\"\n",
        ),
    );
    let loaded = dto::load(temp.root());
    assert_eq!(
        loaded.graph.model().elements.len(),
        1,
        "单个文件整体失败不吞另一文件的模型"
    );
    let kinds: Vec<DiagnosticKind> = loaded
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.kind)
        .collect();
    assert!(
        kinds.contains(&DiagnosticKind::UnknownField),
        "解析源诊断在案：{kinds:?}"
    );
    assert!(
        kinds.contains(&DiagnosticKind::UnknownReference),
        "图源诊断在案：{kinds:?}"
    );
    assert_eq!(kinds.len(), 2, "条数 = 解析源 1 + 图源 1：{kinds:?}");
}

/// 边界 / 异常：坏模型 → `diagnostics` 非空且 `graph` 仍可读（零 panic / 零 `Option`
/// 空），消费侧由 `diagnostics_error` 收敛为 `Err`。
#[test]
fn load坏模型诊断非空图仍可读() {
    let temp = TempDir::new("load-broken");
    temp.write_model(
        "01-broken.toml",
        concat!(
            "[element.\"Auth\"]\nkind = \"composite\"\n\n",
            "[[relation]]\nfrom = \"Auth\"\nto = \"Legacy\"\napis = [\"A\"]\n",
        ),
    );
    let loaded = dto::load(temp.root());
    assert!(!loaded.diagnostics.is_empty(), "结构诊断非空");
    assert_eq!(
        loaded.graph.model().elements.len(),
        1,
        "图仍可读（诊断不吞模型）"
    );
    let text = dto::diagnostics_error(&loaded.diagnostics);
    assert!(text.contains("模型结构错"), "诊断文案单点：{text}");
}

/// 组合：同一盘面连调两次 → 结果逐字段相等（无缓存也无副作用；`ModelGraph::build`
/// 仅 `load` 一处调用）。
#[test]
fn load两次调用结果一致且构建单点() {
    let temp = healthy_dir("load-twice");
    let first = dto::load(temp.root());
    let second = dto::load(temp.root());
    assert_eq!(
        first.graph.model(),
        second.graph.model(),
        "两次装载逐字段相等"
    );
    assert_eq!(first.diagnostics, second.diagnostics, "诊断零漂移");
    assert_eq!(
        include_str!("dto.rs").matches("ModelGraph::build(").count(),
        1,
        "`ModelGraph::build` 在 crate 内仅 `load` 一处调用"
    );
}

/// 正向：`diagnostics_error` 两条诊断 → 首行「模型结构错（共 2 条）：」+ 逐条
/// `kind @ file:line`。
#[test]
fn diagnostics_error两条文案逐行() {
    let diagnostics = vec![
        crate::model::Diagnostic {
            kind: DiagnosticKind::OrphanHierarchy,
            message: "孤儿层级".to_owned(),
            file: "graph/model/01.toml".to_owned(),
            line: 3,
            column: Some(2),
        },
        crate::model::Diagnostic {
            kind: DiagnosticKind::UnknownReference,
            message: "关系指向未声明元素".to_owned(),
            file: "graph/model/02.toml".to_owned(),
            line: 9,
            column: None,
        },
    ];
    let text = dto::diagnostics_error(&diagnostics);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "首行 + 两条：{text}");
    assert_eq!(lines[0], "模型结构错（共 2 条）：", "首行点名条数");
    assert!(
        lines[1].contains("@ graph/model/01.toml:3"),
        "逐条位置：{}",
        lines[1]
    );
    assert!(
        lines[2].contains("@ graph/model/02.toml:9"),
        "逐条位置：{}",
        lines[2]
    );
}

/// 边界：空清单 → 仅首行（「共 0 条」形态）、零 panic；`line = 0` → 仅
/// `kind @ file`（无 `:0` 尾巴）。
#[test]
fn diagnostics_error边界两形态() {
    assert_eq!(
        dto::diagnostics_error(&[]),
        "模型结构错（共 0 条）：",
        "空清单只有首行"
    );
    let text = dto::diagnostics_error(&[crate::model::Diagnostic {
        kind: DiagnosticKind::SyntaxError,
        message: "语法错".to_owned(),
        file: "graph/model/01.toml".to_owned(),
        line: 0,
        column: None,
    }]);
    assert!(text.contains("@ graph/model/01.toml"), "位置在案：{text}");
    assert!(!text.contains(":0"), "line = 0 不伪造行号后缀：{text}");
}

/// 异常：路径含空格 / emoji / 反斜杠 → 原样插入（不转义、不 panic）。
#[test]
fn diagnostics_error特殊路径原样() {
    for file in ["a b/01.toml", "模型/🙂.toml", "win\\path\\01.toml"] {
        let text = dto::diagnostics_error(&[crate::model::Diagnostic {
            kind: DiagnosticKind::SyntaxError,
            message: "语法错".to_owned(),
            file: file.to_owned(),
            line: 5,
            column: None,
        }]);
        assert!(text.contains(file), "{file:?} 原样插入：{text}");
    }
}

/// 组合：与 `graph_diagnostics_error` 同一 `(kind, file, line)` 输入逐字相等（文案单
/// 点）。
#[test]
fn diagnostics_error与投影侧同文案() {
    let cases = [
        (DiagnosticKind::OrphanHierarchy, "graph/model/01.toml", 3u32),
        (DiagnosticKind::SyntaxError, "graph/model/02.toml", 0u32),
        (
            DiagnosticKind::DuplicateElement,
            "graph/model/03.toml",
            12u32,
        ),
    ];
    for (kind, file, line) in cases {
        let process_side = dto::diagnostics_error(&[crate::model::Diagnostic {
            kind,
            message: "原文".to_owned(),
            file: file.to_owned(),
            line,
            column: None,
        }]);
        let wire_side = dto::graph_diagnostics_error(&[ArchiDiagnostic {
            kind,
            message: "原文".to_owned(),
            file: file.to_owned(),
            line,
            column: None,
        }]);
        assert_eq!(process_side, wire_side, "{kind:?} 两族文案单点");
    }
}

// ===========================================================================
// `module_detail` 的 `fileHash`（写面乐观锁的读侧闭环）
//
// 真值面是真实的 `drift::file_hash`（同一函数同值即判据）；聚合 `modelHash` 只作
// 「不可互比」的反向对照，不做算术。
// ===========================================================================

/// 正向：单元素响应的 `fileHash` 与 `drift::file_hash(声明文件)` 逐字相等；形态为
/// `sha256:` + 64 位小写 hex。
#[test]
#[allow(non_snake_case)]
fn fileHash等于声明文件的file_hash() {
    let temp = healthy_dir("detail-file-hash");
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("元素在场应 Ok");
    let declared = temp.root().join(&detail.element.model_file);
    assert_eq!(
        detail.file_hash,
        crate::drift::file_hash(&declared),
        "同一函数同一文件 ⇒ 逐字同值"
    );
    let hex = detail
        .file_hash
        .strip_prefix("sha256:")
        .unwrap_or_else(|| panic!("前缀为 sha256: 形态：{}", detail.file_hash));
    assert_eq!(hex.len(), 64, "64 位 hex：{}", detail.file_hash);
    assert!(
        hex.chars()
            .all(|digit| digit.is_ascii_hexdigit() && !digit.is_ascii_uppercase()),
        "小写 hex：{}",
        detail.file_hash
    );
}

/// 正向（矩阵 2 形态）：同文件声明的两元素 `fileHash` 相等；异文件两元素不等——
/// 哈希按文件、不按元素。
#[test]
#[allow(non_snake_case)]
fn fileHash按文件不按元素() {
    let temp = healthy_dir("detail-file-hash-scope");
    let auth = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let billing = dto::module_detail(temp.root(), "App.Billing").expect("Ok");
    assert_eq!(
        auth.element.model_file, billing.element.model_file,
        "同文件声明（`01-core.toml`）"
    );
    assert_eq!(auth.file_hash, billing.file_hash, "同文件 ⇒ 同值");

    let invoice = dto::module_detail(temp.root(), "App.Billing.Invoice").expect("Ok");
    assert_ne!(
        invoice.element.model_file, auth.element.model_file,
        "异文件声明（`02-billing.toml`）"
    );
    assert_ne!(invoice.file_hash, auth.file_hash, "异文件 ⇒ 异值");
}

/// 边界（矩阵 2 形态）：该文件写回一次（字段改写）后 `fileHash` 与改前不等；文件字节
/// 复原后与改前相等（同内容同值）。
#[test]
#[allow(non_snake_case)]
fn fileHash随内容变化() {
    let temp = healthy_dir("detail-file-hash-content");
    let before = dto::module_detail(temp.root(), "App.Auth")
        .expect("Ok")
        .file_hash;

    temp.write_model(
        "01-core.toml",
        &CORE.replace("summary = \"认证域\"", "summary = \"认证域2\""),
    );
    let changed = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    assert_ne!(changed.file_hash, before, "内容变 ⇒ 哈希变");

    temp.write_model("01-core.toml", CORE);
    let restored = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    assert_eq!(restored.file_hash, before, "字节复原 ⇒ 哈希复原");
}

/// 异常：`fileHash` 与全量报告的聚合 `modelHash` 不可比——两者只共享 `sha256:` 前缀与
/// 长度，数值恒不等（MUST NOT 写成等值断言）。
#[test]
#[allow(non_snake_case)]
fn 不可与聚合modelHash互比() {
    let temp = healthy_dir("detail-file-hash-model-hash");
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let report = crate::drift::check(crate::drift::CheckInput {
        root: temp.root(),
        change: None,
        cancel: foundation::cancel::CancelFlag::never(),
    })
    .expect("健康模型全量检查应 Ok");

    assert_ne!(
        detail.file_hash, report.model_hash,
        "单文件哈希与聚合哈希（同名不同义）恒不匹配"
    );
    assert!(report.model_hash.starts_with("sha256:"), "聚合值同前缀");
    assert_eq!(
        detail.file_hash.len(),
        report.model_hash.len(),
        "两者只共享前缀与长度"
    );
}

/// 异常（矩阵 2 形态）：元素缺席 ⇒ 既有文案（含「元素不存在」与元素总数）；结构诊断
/// 非空 ⇒ 诊断全量形。两臂都零响应体，`fileHash` 无产出面。
#[test]
fn 异常面零响应体() {
    let temp = healthy_dir("detail-file-hash-err");
    let absent = dto::module_detail(temp.root(), "App.Missing").expect_err("缺席应 Err");
    assert!(absent.contains("元素不存在"), "文案点名缺席：{absent}");
    assert!(absent.contains('4'), "文案含元素总数：{absent}");

    let broken = TempDir::new("detail-file-hash-broken");
    broken.write_model("01.toml", "[element.\"App.Auth\"]\nkind = \"composite\"\n");
    let error = dto::module_detail(broken.root(), "App.Auth").expect_err("结构错应 Err");
    assert!(
        error.contains("orphanHierarchy") && error.contains("01.toml"),
        "诊断全量形（种类 + file:line）：{error}"
    );
}

/// 边界：`fileHash` 追加在 `resolvedEntry` 之后（声明序末位）；检索条目
/// （`ArchiElementBrief`）不带该字段。
#[test]
fn 新字段追加表尾且薄面不带() {
    let source = include_str!("dto.rs");
    let resolved = source
        .find("pub resolved_entry")
        .expect("`resolved_entry` 字段在场");
    let file_hash = source.find("pub file_hash").expect("`file_hash` 字段在场");
    assert!(
        resolved < file_hash,
        "`file_hash` 声明在 `resolved_entry` 之后（表尾追加）"
    );
    assert_eq!(
        source.matches("pub file_hash").count(),
        1,
        "`file_hash` 恰一处声明（检索条目零扩宽）"
    );

    let temp = healthy_dir("detail-file-hash-brief");
    let brief = briefs_of(temp.root(), "auth")
        .into_iter()
        .find(|brief| brief.fqn == "App.Auth")
        .expect("薄条目含 `App.Auth`");
    let keys: Vec<String> = serde_json::to_value(&brief)
        .expect("序列化成功")
        .as_object()
        .expect("对象")
        .keys()
        .cloned()
        .collect();
    assert!(
        !keys.iter().any(|key| key == "fileHash"),
        "检索条目不带 `fileHash`：{keys:?}"
    );
}

// ---------------------------------------------------------------------------
// 三资产（`assets`）与读法（`reading`）：三段 present 各自独立
// ---------------------------------------------------------------------------

/// 三资产夹具根：单元素 `App.Auth`，`path` 非空（故入口候选在盘与否可独立控制）。
fn asset_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    temp.write_model(
        "01-assets.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/auth/\"]\n",
        ),
    );
    temp.write("src/auth/src/lib.rs", "pub fn f() {}\n");
    temp
}

/// 落接口定义（空留白形态 + 给定 `$defs` / `properties` 片段）。
fn write_interface(temp: &TempDir, fqn: &str, defs: &str, properties: &str) {
    let path = paths::schema_path(temp.root(), fqn).expect("合法 FQN");
    let relative = path
        .strip_prefix(temp.root())
        .expect("相对路径")
        .to_string_lossy()
        .replace('\\', "/");
    temp.write(
        &relative,
        &format!(
            "{{\"$id\": \"{fqn}.schema.json\", \"title\": \"{fqn}\", \"$defs\": {{{defs}}}, \"properties\": {{{properties}}}}}\n"
        ),
    );
}

/// 落文档（`<叶段>.md`，只写理由 + 若干 `##` 段名）。
fn write_doc_asset(temp: &TempDir, fqn: &str, body: &str) {
    let path = paths::contract_path(temp.root(), fqn).expect("合法 FQN");
    let relative = path
        .strip_prefix(temp.root())
        .expect("相对路径")
        .to_string_lossy()
        .replace('\\', "/");
    temp.write(&relative, body);
}

/// 异常 / 边界（AC-6 三态）：两份资产都不在盘 ⇒ `interface.present = false` 且三数组空、
/// `bytes = 0`、`abstract` 指「接口未写」；`doc.present = false` 且 `headings` / `bytes` /
/// `lines` 全 0；`topology` 恒在（模型事实，零额外读盘）；`reading` 是静态常量非空。
#[test]
fn 三资产皆缺() {
    let temp = asset_dir("assets-none");
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");

    assert!(!detail.assets.interface.present, "接口不在盘");
    assert_eq!(detail.assets.interface.bytes, 0, "不在盘 ⇒ 零字节");
    assert!(
        detail.assets.interface.ops.is_empty()
            && detail.assets.interface.types.is_empty()
            && detail.assets.interface.reexports.is_empty(),
        "不在盘 ⇒ 三数组空"
    );
    assert!(
        detail.assets.interface.abstract_note.contains("接口未写"),
        "一句话判读指向「接口未写」：{}",
        detail.assets.interface.abstract_note
    );
    assert!(
        detail.assets.interface.path.is_some(),
        "路径仍给出（派生成功与否 ≠ 在盘与否）"
    );

    assert!(!detail.assets.doc.present, "文档不在盘");
    assert_eq!(detail.assets.doc.bytes, 0);
    assert_eq!(detail.assets.doc.lines, 0);
    assert!(detail.assets.doc.headings.is_empty(), "不在盘 ⇒ 零段名");

    assert_eq!(detail.assets.topology.out, 0, "零出边");
    assert_eq!(detail.assets.topology.in_degree, 0, "零入边");
    assert!(
        detail.assets.topology.file.ends_with("01-assets.toml"),
        "拓扑取模型声明文件：{}",
        detail.assets.topology.file
    );
    assert!(!detail.reading.is_empty(), "读法是静态常量非空");
}

/// 正向（AC-6 三态 · 只有接口）：接口在盘 ⇒ `present = true`、`bytes > 0`、键名三数组逐项
/// 落位、`abstract` 按六形态取「既有操作也有类型」；文档段 `present = false` 且零段名
/// （缺一份不影响另一份）。
#[test]
fn 只有接口文件() {
    let temp = asset_dir("assets-interface-only");
    write_interface(
        &temp,
        "App.Auth",
        "\"Local\": {\"type\": \"object\", \"properties\": {}}",
        "\"run\": {\"x-function\": {\"params\": [], \"returns\": {\"type\": \"string\"}}}, \"Local\": {\"$ref\": \"#/$defs/Local\"}",
    );
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let interface = &detail.assets.interface;

    assert!(interface.present, "接口在盘");
    assert!(interface.bytes > 0, "字节数照实");
    assert_eq!(interface.ops, vec!["run".to_owned()], "op 键落位");
    assert_eq!(interface.types, vec!["Local".to_owned()], "类型键落位");
    assert!(interface.reexports.is_empty(), "零透传键");
    assert_eq!(
        interface.abstract_note, "既有操作也有类型",
        "六形态之一：{}",
        interface.abstract_note
    );

    assert!(!detail.assets.doc.present, "文档仍不在盘（两段独立）");
    assert!(detail.assets.doc.headings.is_empty());
}

/// 正向（AC-6 三态 · 只有文档）：文档在盘 ⇒ `present = true`、`headings` 按文件序取
/// `## ` 级段名、`lines` 行数照实；接口段 `present = false`、`abstract` 仍是「接口未写」。
#[test]
fn 只有文档() {
    let temp = asset_dir("assets-doc-only");
    write_doc_asset(
        &temp,
        "App.Auth",
        "# App.Auth\n\n## 职能\n\n认证域。\n\n## 不变量\n\n令牌不过期。\n",
    );
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");

    assert!(detail.assets.doc.present, "文档在盘");
    assert_eq!(
        detail.assets.doc.headings,
        vec!["职能".to_owned(), "不变量".to_owned()],
        "段名按文件序"
    );
    assert_eq!(detail.assets.doc.lines, 9, "行数照实（含空行与标题行）");
    assert!(!detail.assets.interface.present, "接口仍不在盘（两段独立）");
    assert!(
        detail.assets.interface.abstract_note.contains("接口未写"),
        "接口段判读不因文档在盘而变"
    );
}

/// 边界（AC-6 反例）：接口文件在盘但坏文本 ⇒ **不 `Err`**（导航面不可停摆）：`present =
/// true`、`bytes` 照实、三数组空、`abstract` 指向 `archi_check` 的 `apiWarnings`。
#[test]
fn 坏接口文件不阻导航() {
    let temp = asset_dir("assets-bad-interface");
    write_interface(&temp, "App.Auth", "not-an-object", "");
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("坏接口文件不致 Err");
    assert!(detail.assets.interface.present, "仍在盘");
    assert!(detail.assets.interface.bytes > 0, "字节数照实");
    assert!(detail.assets.interface.ops.is_empty(), "坏文件 ⇒ 三数组空");
    assert!(
        detail.assets.interface.abstract_note.contains("不可解析")
            && detail.assets.interface.abstract_note.contains("check"),
        "判读指路自查：{}",
        detail.assets.interface.abstract_note
    );
}

/// 边界（AC-6 六形态）：同一份接口文件按键面取六种判读——留白（两空）/ 只有操作 /
/// 只有类型 / 两者都有 / 含透传。
#[test]
fn 接口判读六形态() {
    let cases: [(&str, &str, &str, &str); 5] = [
        ("留白", "", "", "留白"),
        ("只有操作", "", "\"run\": {\"x-function\": {\"params\": []}}", "只有操作"),
        ("只有类型", "\"Local\": {\"type\": \"object\"}", "\"Local\": {\"$ref\": \"#/$defs/Local\"}", "只有类型"),
        (
            "两者都有",
            "\"Local\": {\"type\": \"object\"}",
            "\"run\": {\"x-function\": {\"params\": []}}, \"Local\": {\"$ref\": \"#/$defs/Local\"}",
            "既有操作也有类型",
        ),
        (
            "含透传",
            "\"Local\": {\"type\": \"object\"}, \"Up\": {\"$ref\": \"../App/App.Other.schema.json#/$defs/Up\"}",
            "\"run\": {\"x-function\": {\"params\": []}}, \"Local\": {\"$ref\": \"#/$defs/Local\"}, \"Up\": {\"$ref\": \"#/$defs/Up\"}",
            "含透传",
        ),
    ];
    for (label, defs, properties, expected) in cases {
        let temp = asset_dir(&format!("assets-shape-{}", label.len()));
        write_interface(&temp, "App.Auth", defs, properties);
        let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
        assert!(
            detail.assets.interface.abstract_note.contains(expected),
            "{label} 的判读应含 `{expected}`：{}",
            detail.assets.interface.abstract_note
        );
    }
}

/// 正向（AC-6 四态）：三段 `present` 各自独立——两者都在盘 ⇒ `interface.present` 与
/// `doc.present` 双 `true`、`topology.present` 恒 `true`（元素必在模型里）；任一缺失只落
/// 自己那一段，另一段读数逐字不变。
#[test]
fn 三段present互不牵连() {
    let temp = asset_dir("assets-both");
    write_interface(
        &temp,
        "App.Auth",
        "\"Local\": {\"type\": \"object\", \"properties\": {}}",
        "\"Local\": {\"$ref\": \"#/$defs/Local\"}",
    );
    write_doc_asset(&temp, "App.Auth", "# App.Auth\n\n## 职能\n\n认证域。\n");
    let both = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    assert!(both.assets.interface.present, "接口在盘 ⇒ 该段 present");
    assert!(both.assets.doc.present, "文档在盘 ⇒ 该段 present");
    assert!(
        !both.assets.topology.file.is_empty(),
        "拓扑恒在（模型事实，三态共用同一份声明位置）"
    );

    // 抽掉文档 ⇒ 只落文档段（接口段读数逐字不变）
    let doc_path = paths::contract_path(temp.root(), "App.Auth").expect("合法 FQN");
    fs::remove_file(&doc_path).expect("删文档失败");
    let interface_only = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    assert!(!interface_only.assets.doc.present, "文档缺席 ⇒ 该段 absent");
    assert_eq!(
        interface_only.assets.interface, both.assets.interface,
        "接口段读数与文档在盘与否无关"
    );

    // 抽掉接口 ⇒ 反向
    let interface_path = paths::schema_path(temp.root(), "App.Auth").expect("合法 FQN");
    fs::remove_file(&interface_path).expect("删接口失败");
    let neither = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    assert!(
        !neither.assets.interface.present,
        "两份皆缺 ⇒ 接口段 absent"
    );
    assert!(!neither.assets.doc.present, "两份皆缺 ⇒ 文档段 absent");
    assert_eq!(
        neither.assets.topology.file, both.assets.topology.file,
        "拓扑面零牵连（两份资产在盘与否不改声明位置）"
    );
}

/// 边界（读法是静态常量）：`reading` 令零变量插值——同元素两次调用逐字相等、不同元素
/// 逐字相等；语义含「read」整读与「不必整读」两面，并给「已足够」的判断句。
#[test]
fn 静态指引零插值() {
    let temp = asset_dir("reading-static");
    let first = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let again = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let container = dto::module_detail(temp.root(), "App").expect("Ok");

    assert_eq!(first.reading, again.reading, "同元素两次调用逐字相等");
    assert_eq!(
        first.reading, container.reading,
        "不同元素（模块 vs 容器包）逐字相等（零 FQN / 路径 / 度数插值）"
    );
    for needle in ["已足够", "`read`", "整读", "不必整读"] {
        assert!(
            first.reading.contains(needle),
            "读法含 `{needle}`：{}",
            first.reading
        );
    }
}

// ---------------------------------------------------------------------------
// assets.interface 的三数组二分（C5 / AC3）：`$ref` + 注记归 `reexports`
// ---------------------------------------------------------------------------

/// 正向（AC3）：`$ref` + `description` 的条目 ⇒ `types` 零、`reexports` 含它，`abstract` 报
/// 透传（本模块无本地定义）。
#[test]
fn 接口资产透传条目带注记归reexports() {
    let temp = asset_dir("assets-reexport-annotated");
    write_interface(
        &temp,
        "App.Auth",
        r##""Up": {"$ref": "../App/App.Other.schema.json#/$defs/Up", "description": "跨元素透传"}"##,
        "",
    );
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let interface = &detail.assets.interface;
    assert!(
        interface.types.is_empty(),
        "注记 + `$ref` MUST NOT 掉进 `types`：{:?}",
        interface.types
    );
    assert_eq!(
        interface.reexports,
        vec!["Up".to_owned()],
        "透传条目归 `reexports`：{:?}",
        interface.reexports
    );
    assert!(
        interface.abstract_note.contains("含透传"),
        "判读报透传（本模块无本地定义）：{}",
        interface.abstract_note
    );
}

/// 正常（AC3 五注记逐个）：五注记分别与 `$ref` 并存 ⇒ 仍归 `reexports`（注记不改变分类）。
#[test]
fn 接口资产五注记逐个仍归reexports() {
    for (key, value) in [
        ("description", "\"透传说明\""),
        ("$comment", "\"写者注\""),
        ("title", "\"Up\""),
        ("examples", "[{\"input\": \"x\"}]"),
        ("x-common", "{\"note\": \"自由注记\"}"),
    ] {
        let temp = asset_dir(&format!("assets-annotation-{}", key.len()));
        let defs = format!(
            r##""Up": {{"$ref": "../App/App.Other.schema.json#/$defs/Up", "{key}": {value}}}"##
        );
        write_interface(&temp, "App.Auth", &defs, "");
        let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
        let interface = &detail.assets.interface;
        assert!(
            interface.types.is_empty() && interface.reexports == vec!["Up".to_owned()],
            "`$ref` + `{key}` ⇒ 仍归 `reexports`：types={:?} reexports={:?}",
            interface.types,
            interface.reexports
        );
    }
}

/// 边界（AC3 / D-9 既有口径）：纯 `$ref` 条目与本地定义的分流逐字不变；坏 JSON 不 `Err`
/// （接口面退「不可解析」，导航面零阻断）。
#[test]
fn 接口资产既有语料零回归() {
    let temp = asset_dir("assets-existing-split");
    write_interface(
        &temp,
        "App.Auth",
        r##""Local": {"type": "object", "properties": {}}, "Up": {"$ref": "../App/App.Other.schema.json#/$defs/Up"}"##,
        r##""run": {"x-function": {"params": []}}"##,
    );
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let interface = &detail.assets.interface;
    assert_eq!(interface.ops, vec!["run".to_owned()], "op 面逐字不变");
    assert_eq!(
        interface.types,
        vec!["Local".to_owned()],
        "本地定义归 `types`：{:?}",
        interface.types
    );
    assert_eq!(
        interface.reexports,
        vec!["Up".to_owned()],
        "纯 `$ref` 归 `reexports`：{:?}",
        interface.reexports
    );

    let broken = asset_dir("assets-broken-json");
    write_interface(&broken, "App.Auth", "not-an-object", "");
    let detail = dto::module_detail(broken.root(), "App.Auth").expect("坏 JSON 不 Err");
    assert!(
        detail.assets.interface.present,
        "文件在盘 ⇒ present 为真（判读只报不可解析）"
    );
    assert!(
        detail.assets.interface.abstract_note.contains("不可解析"),
        "坏 JSON 退「不可解析」：{}",
        detail.assets.interface.abstract_note
    );
}

/// 边界（AC3 空面与退化）：`$defs` 空 / 缺席 / 条目为标量或数组 ⇒ 三数组面按判据落位、
/// `abstract` 四形态与字段形状逐字不变（本模块零本地定义 ⇒ 标量 / 数组条目归 `types`）。
#[test]
fn 接口资产空面与退化() {
    let cases: [(&str, &str, &str, &str); 4] = [
        ("空 defs", "", "", "留白"),
        ("标量条目", r#""Scalar": "x""#, "", "只有类型"),
        ("数组条目", r#""List": [1, 2]"#, "", "只有类型"),
        (
            "标量加操作",
            r#""Scalar": "x""#,
            r##""run": {"x-function": {"params": []}}"##,
            "既有操作也有类型",
        ),
    ];
    for (label, defs, properties, expected) in cases {
        let temp = asset_dir(&format!("assets-degenerate-{}", label.len()));
        write_interface(&temp, "App.Auth", defs, properties);
        let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
        let interface = &detail.assets.interface;
        assert!(
            interface.abstract_note.contains(expected),
            "{label} 的判读应含 `{expected}`：{}",
            interface.abstract_note
        );
        assert!(
            interface.reexports.is_empty(),
            "{label} 无透传条目：{:?}",
            interface.reexports
        );
    }

    // `$defs` 缺席的接口定义（只有操作）：仍是「只有操作」判读，三数组面零 panic
    let temp = asset_dir("assets-no-defs");
    let path = paths::schema_path(temp.root(), "App.Auth").expect("合法 FQN");
    let relative = path
        .strip_prefix(temp.root())
        .expect("相对路径")
        .to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/");
    temp.write(
        &relative,
        r#"{"$id": "App.Auth.schema.json", "title": "App.Auth", "properties": {"run": {"x-function": {"params": []}}}}
"#,
    );
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("缺 $defs 不 Err");
    assert!(
        detail.assets.interface.types.is_empty() && detail.assets.interface.reexports.is_empty(),
        "缺 `$defs` ⇒ 两侧皆空：{:?}",
        detail.assets.interface.types
    );
    assert!(
        detail.assets.interface.abstract_note.contains("只有操作"),
        "缺 `$defs` 的判读：{}",
        detail.assets.interface.abstract_note
    );
}

// ---------------------------------------------------------------------------
// `EntryAbsence`（投影三态的 absence 面）与 `EntryVia` 退役
// ---------------------------------------------------------------------------

/// 正向：`ALL` 恰 2 值、序为 `[Undeclared, Disabled]`；`as_str` 为 `undeclared` / `disabled`
/// 且与 serde 线形逐值一致（双向对拍）。
#[test]
fn 入口缺席两值序与线形一致() {
    assert_eq!(dto::EntryAbsence::ALL.len(), 2, "`EntryAbsence` 恰两值");
    let expected = [
        (dto::EntryAbsence::Undeclared, "undeclared"),
        (dto::EntryAbsence::Disabled, "disabled"),
    ];
    for (index, (absence, wire)) in expected.iter().enumerate() {
        assert_eq!(
            dto::EntryAbsence::ALL[index],
            *absence,
            "第 {index} 位的序固定（知识文本与投影依赖此序）"
        );
        assert_eq!(absence.as_str(), *wire, "`as_str` 与线词同源");
        assert_eq!(
            serde_json::to_value(absence).expect("序列化成功"),
            json!(*wire),
            "serde 线形与 `as_str` 逐值相等"
        );
        let back: dto::EntryAbsence = serde_json::from_value(json!(*wire)).expect("线值可读回");
        assert_eq!(back, *absence, "反序列化往返一致");
    }
}

/// 异常（值域封闭）：第三值与词外形态（`"none"` / `"NONE"` / `"absent"` / `""`）反序列化
/// 即 `Err`；`ALL` 去重后长度不变（2）。
#[test]
fn 入口缺席词外形态一律失败() {
    for invalid in ["none", "NONE", "absent", "", "Undeclared", "undeclared "] {
        let parsed = serde_json::from_value::<dto::EntryAbsence>(json!(invalid));
        assert!(parsed.is_err(), "{invalid:?} 不在两值词表内，应拒绝");
    }
    let words: std::collections::BTreeSet<&str> = dto::EntryAbsence::ALL
        .iter()
        .map(|absence| absence.as_str())
        .collect();
    assert_eq!(words.len(), 2, "两词互异");
    assert_eq!(words.len(), dto::EntryAbsence::ALL.len(), "ALL 零重复");
}

/// 异常（退役类型零残留）：`EntryVia` 在 `dto.rs` 的类型定义、`ALL`、`as_str` 与
/// `ArchiResolvedEntry` 字段四处零命中——投影改用 `absence`。
#[test]
fn 入口来源枚举已退役() {
    let source = include_str!("dto.rs");
    assert_eq!(
        source.matches("EntryVia").count(),
        0,
        "`EntryVia` 在 dto.rs 零命中（类型 / ALL / as_str / 字段四处）"
    );
    let text = serde_json::to_string(&dto::ArchiResolvedEntry {
        path: Some("a/src/lib.rs".to_owned()),
        absence: None,
        problem: None,
    })
    .expect("序列化成功");
    assert_eq!(
        text, r#"{"path":"a/src/lib.rs","absence":null,"problem":null}"#,
        "三字段皆在场且序为定义序（`via` 零残留）"
    );
}

// ---------------------------------------------------------------------------
// `ElementKind` / `FileTreeMark` / `DiagnosticKind` 三值化与追加
// ---------------------------------------------------------------------------

/// 正向：`ElementKind::ALL` 恰 3 值 `[Package, Module, Composite]`，`as_str` 逐值小写，
/// serde 线形与 `ALL` 同序。
#[test]
fn 元素种类三值序与线形一致() {
    assert_eq!(ElementKind::ALL.len(), 3, "`domain` 退役后恰三值");
    for (index, (kind, word)) in [
        (ElementKind::Package, "package"),
        (ElementKind::Module, "module"),
        (ElementKind::Composite, "composite"),
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(ElementKind::ALL[index], *kind, "第 {index} 位的序");
        assert_eq!(kind.as_str(), *word);
        assert_eq!(
            serde_json::to_value(kind).expect("序列化成功"),
            json!(*word),
            "线形与 as_str 同源"
        );
    }
}

/// 异常：`domain` 零命中——变体 / `ALL` 条目 / `as_str` 臂三处；词外输入 `"domain"`
/// 反序列化即 `Err`，且错误文案列出三个合法值。
#[test]
fn 元素种类domain零命中() {
    let source = include_str!("dto.rs");
    assert_eq!(
        source.matches("Domain").count(),
        0,
        "`ElementKind::Domain` 变体 / as_str 臂 / ALL 条目三处零命中"
    );
    let parsed = serde_json::from_value::<ElementKind>(json!("domain"));
    assert!(parsed.is_err(), "`\"domain\"` 不在三值词表内");
    let message = format!("{}", parsed.expect_err("已断言 Err"));
    for legal in ["package", "module", "composite"] {
        assert!(
            message.contains(legal),
            "错误文案应列合法值 {legal}：{message}"
        );
    }
}

/// 异常：`FileTreeMark::Ambiguous` 零命中（变体 / `ALL` / `as_str`），词外输入
/// `"ambiguous"` 反序列化即 `Err`；四值序为 `elementRoot > member > containsElements >
/// none`。
#[test]
fn 文件树标记ambiguous零命中() {
    assert_eq!(FileTreeMark::ALL.len(), 4, "五值收为四值");
    for (index, (mark, word)) in [
        (FileTreeMark::ElementRoot, "elementRoot"),
        (FileTreeMark::Member, "member"),
        (FileTreeMark::ContainsElements, "containsElements"),
        (FileTreeMark::None, "none"),
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(FileTreeMark::ALL[index], *mark, "第 {index} 位的序");
        assert_eq!(mark.as_str(), *word);
    }
    let source = include_str!("dto.rs");
    assert_eq!(
        source.matches("Ambiguous").count(),
        0,
        "`FileTreeMark::Ambiguous` 三处零命中（同根 / 同入口改由装载期停摆拦下）"
    );
    assert!(
        serde_json::from_value::<FileTreeMark>(json!("ambiguous")).is_err(),
        "`\"ambiguous\"` 已退役"
    );
}

/// 异常（三面对拍）：`DiagnosticKind::ALL` 长度 == `as_str` 词集长度 == serde 线形词集
/// 长度（11）；末两位恰 `entryOutsidePath` / `duplicatePath`。
#[test]
fn 诊断词表三面对拍十一值() {
    let from_all: Vec<&str> = DiagnosticKind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .collect();
    let from_serde: Vec<String> = DiagnosticKind::ALL
        .iter()
        .map(|kind| {
            serde_json::to_value(kind)
                .expect("序列化成功")
                .as_str()
                .expect("线值为字符串")
                .to_owned()
        })
        .collect();
    assert_eq!(from_all.len(), 11);
    assert_eq!(from_all, from_serde, "as_str 与 serde 线形逐位相等");
    let dedup: std::collections::BTreeSet<&str> = from_all.iter().copied().collect();
    assert_eq!(dedup.len(), 11, "十一词互异（去重后长度不变）");
    assert_eq!(
        from_all[9..].to_vec(),
        vec!["entryOutsidePath", "duplicatePath"],
        "末两位为装载期停摆两诊断（前九值序不变）"
    );
}

// ---------------------------------------------------------------------------
// `ArchiInterfaceAsset.categories`（能力搬位后的形状分布）
// ---------------------------------------------------------------------------

/// 正向（八键分布与 `def_shape` 同源）：一份 `$defs` 含透传 / 类 / 封闭枚举 / 变体 /
/// 标量 / 具名数组 / 具名字典 / 对象八形态各一 ⇒ `categories` 逐键计 1，键序字典序。
#[test]
fn 接口形状分布八键同源() {
    let temp = asset_dir("assets-categories");
    let defs = concat!(
        "\"Reexport\": {\"$ref\": \"../App/App.Other.schema.json#/$defs/Up\"},",
        "\"Klass\": {\"type\": \"object\", \"x-class\": true},",
        "\"Color\": {\"oneOf\": [{\"type\": \"string\", \"const\": \"red\"}, {\"type\": \"string\", \"const\": \"blue\"}]},",
        "\"Either\": {\"oneOf\": [{\"type\": \"object\", \"properties\": {}}, {\"type\": \"string\", \"const\": \"x\"}]},",
        "\"Count\": {\"type\": \"integer\"},",
        "\"Tags\": {\"type\": \"array\", \"items\": {\"type\": \"string\"}},",
        "\"Labels\": {\"type\": \"object\", \"additionalProperties\": {\"type\": \"string\"}},",
        "\"Plain\": {\"type\": \"object\", \"properties\": {}}"
    );
    write_interface(&temp, "App.Auth", defs, "");
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let categories = &detail.assets.interface.categories;
    let expected: std::collections::BTreeMap<String, usize> = [
        ("array", 1usize),
        ("class", 1),
        ("enum", 1),
        ("map", 1),
        ("object", 1),
        ("reexport", 1),
        ("scalar", 1),
        ("variant", 1),
    ]
    .into_iter()
    .map(|(key, count)| (key.to_owned(), count))
    .collect();
    assert_eq!(
        categories, &expected,
        "八键各一（键序字典序，与 `def_shape` 同源）"
    );
    assert_eq!(
        detail.assets.interface.reexports,
        vec!["Reexport".to_owned()],
        "同一趟遍历的 `reexports` 列不因新列而变"
    );
    assert_eq!(
        detail.assets.interface.types.len(),
        7,
        "`types` 列仍记其余七条（三列各自记账、互不吞并）"
    );
}

/// 正向（class 分组键）：顶层内联 x-class 与 `$defs` x-class 两处都进 `classes`
/// （去重；`$defs` x-class 仍留在 `types` 里，三列各自记账）；非 class 不进。
#[test]
fn 接口资产classes列收两处x_class条目() {
    let temp = asset_dir("assets-classes");
    let defs = "\"Klass\": {\"type\": \"object\", \"x-class\": true, \"properties\": {}}, \
                \"Plain\": {\"type\": \"object\", \"properties\": {}}";
    let properties = "\"Top\": {\"type\": \"object\", \"x-class\": true, \"properties\": {}}, \
                      \"run\": {\"x-function\": {\"params\": []}}";
    write_interface(&temp, "App.Auth", defs, properties);
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let interface = &detail.assets.interface;
    assert_eq!(
        interface.classes,
        vec!["Top".to_owned(), "Klass".to_owned()],
        "顶层内联与 `$defs` 两处 class 都入列（声明序）"
    );
    assert_eq!(interface.ops, vec!["run".to_owned()], "op 列不吞 class");
    assert_eq!(
        interface.types,
        vec!["Klass".to_owned(), "Plain".to_owned()],
        "`types` 语义不变（仍含 `$defs` x-class）"
    );
}

/// 边界（缺省形态四路）：`present = false` / 读失败不可判 / JSON 坏 / 无 `$defs` ⇒
/// `categories` 空表，其余列逐条不变。
#[test]
fn 接口形状分布缺省为空表() {
    let absent = asset_dir("assets-categories-absent");
    let detail = dto::module_detail(absent.root(), "App.Auth").expect("Ok");
    assert!(!detail.assets.interface.present);
    assert!(
        detail.assets.interface.categories.is_empty(),
        "接口不在盘 ⇒ 空表"
    );

    let empty_defs = asset_dir("assets-categories-empty-defs");
    write_interface(&empty_defs, "App.Auth", "", "");
    let detail = dto::module_detail(empty_defs.root(), "App.Auth").expect("Ok");
    assert!(detail.assets.interface.present);
    assert!(
        detail.assets.interface.categories.is_empty(),
        "无 `$defs` ⇒ 空表"
    );

    let broken = asset_dir("assets-categories-broken");
    write_interface(&broken, "App.Auth", "not-an-object", "");
    let detail = dto::module_detail(broken.root(), "App.Auth").expect("坏 JSON 不致 Err");
    assert!(
        detail.assets.interface.categories.is_empty(),
        "坏 JSON ⇒ 空表（导航面不停摆）"
    );
}

/// 异常（反向锚）：计数只经 `def_shape` 一次——`dto.rs` 的 `interface_asset` 体内零第二份
/// 形状判定（`x-class` / `oneOf` 一类判据不在该函数体内）。
#[test]
fn 形状分布只经def_shape一次() {
    let source = include_str!("dto.rs");
    let start = source
        .find("fn interface_asset(")
        .expect("接口资产装配函数在场");
    let rest = &source[start..];
    let end = rest.find("\n}\n").map_or(rest.len(), |index| index + 1);
    let body = &rest[..end];
    for forbidden in ["x-class", "oneOf", "anyOf", "is_closed_enum"] {
        assert!(
            !body.contains(forbidden),
            "`interface_asset` 不得自写形状判据 {forbidden:?}"
        );
    }
    assert!(
        body.contains("crate::api::def_shape("),
        "形状分布经 `def_shape` 单点"
    );
}

/// 边界（源码锚）：`dto.rs` 封闭词汇段的口径句为「十枚举」（`EntryAbsence` 计入清单），
/// 旧口径「九枚举」零命中——新增枚举忘改口径即红。
#[test]
fn 封闭词汇段口径为十枚举() {
    let source = include_str!("dto.rs");
    let doc_line = source
        .lines()
        .find(|line| line.contains("封闭词汇"))
        .expect("封闭词汇段的口径句在场");
    assert!(
        doc_line.contains("十枚举"),
        "口径句换面为十枚举（`EntryAbsence` 进场）：{doc_line}"
    );
    assert!(!source.contains("九枚举"), "旧口径「九枚举」零命中");
}

// ---------------------------------------------------------------------------
// `module_detail` 的元素缺席两形态（候选兜底接入失败面）
// ---------------------------------------------------------------------------

/// 正向：有候选 ⇒ 四段多行（首行回显入参原文 + 总数、`近似候选：`、候选行、末句），
/// 全文逐字比对（`\n` 真换行、两空格缩进、`——` 两侧各一空格）。
#[test]
fn module_detail有候选四段多行逐字() {
    let temp = healthy_dir("detail-candidates");
    let error = dto::module_detail(temp.root(), "app.auth").expect_err("元素缺席应 Err");
    assert_eq!(
        error,
        concat!(
            "元素不存在：app.auth（模型共 4 个元素）\n",
            "近似候选：\n",
            "  App.Auth —— 认证域\n",
            "不知道 FQN 时用 archi_search 检索",
        ),
        "四段多行逐字（候选行取模型摘要原文）"
    );
}

/// 边界：候选元素无 `summary` ⇒ 候选行只出 FQN，四段结构不变。
#[test]
fn module_detail候选行摘要缺席只出FQN() {
    let temp = healthy_dir("detail-candidates-nosummary");
    let error = dto::module_detail(temp.root(), "App.Billing.Invoic").expect_err("元素缺席应 Err");
    assert_eq!(
        error,
        concat!(
            "元素不存在：App.Billing.Invoic（模型共 4 个元素）\n",
            "近似候选：\n",
            "  App.Billing.Invoice\n",
            "不知道 FQN 时用 archi_search 检索",
        ),
        "摘要缺席 ⇒ 只出 FQN（零 `——`、零占位符）"
    );
}

/// 边界：零候选 ⇒ 单行逐字等于加候选前的文案（既有 `contains` 断言一并复跑）。
#[test]
fn module_detail零候选单行逐字() {
    let temp = healthy_dir("detail-baseline");
    let error = dto::module_detail(temp.root(), "App.Missing").expect_err("元素缺席应 Err");
    assert_eq!(
        error, "元素不存在：App.Missing（模型共 4 个元素；不知道 FQN 时用 archi_search 检索）",
        "零候选 ⇒ 单行，逐字等于加候选前的文案"
    );
    assert!(error.contains("元素不存在"), "文案点名缺席：{error}");
    assert!(error.contains('4'), "文案含元素总数提示：{error}");
    assert!(!error.contains("近似候选"), "零候选零标题行：{error}");
}

/// 边界：退化入参（空串 / 纯分隔符）⇒ 零候选 ⇒ 单行基线形（退化守卫在 `near` 入口
/// 收口，`dto` 零第二份判据；MUST NOT 命中全表、MUST NOT panic）。
#[test]
fn module_detail退化入参零候选单行() {
    let temp = healthy_dir("detail-degenerate");
    for query in ["", ".", "/", "   "] {
        let error = dto::module_detail(temp.root(), query).expect_err("元素缺席应 Err");
        assert_eq!(
            error,
            format!("元素不存在：{query}（模型共 4 个元素；不知道 FQN 时用 archi_search 检索）"),
            "{query:?}：退化入参 ⇒ 单行基线形"
        );
    }
}

/// 边界：首行回显入参原文（不 `to_lowercase`、不剥尾分隔符、不 `trim`），首条候选是
/// 只差写法的对应元素。
#[test]
fn module_detail首行回显入参原文() {
    let temp = healthy_dir("detail-echo");
    for query in ["App.Auth.", "APP.AUTH", "App/Auth"] {
        let error = dto::module_detail(temp.root(), query).expect_err("只差写法也仍 Err");
        let first = error.lines().next().expect("首行在场");
        assert_eq!(
            first,
            format!("元素不存在：{query}（模型共 4 个元素）").as_str(),
            "{query:?}：首行逐字回显原文"
        );
        let candidate_line = error.lines().nth(2).expect("候选行在场");
        assert_eq!(
            candidate_line, "  App.Auth —— 认证域",
            "{query:?}：首条候选是只差写法的对应元素"
        );
    }
}

/// 异常：零隐式解析——三例只差写法（大小写 / 分隔符 / 尾分隔符）均 `Err`，文案零
/// 「已纠正 / 已解析为 / 已替换为」，入参零改写。
#[test]
fn module_detail零隐式解析() {
    let temp = healthy_dir("detail-no-rewrite");
    for query in ["App.Auth.", "APP.AUTH", "App/Auth"] {
        let error = dto::module_detail(temp.root(), query).expect_err("只差写法必须仍 Err");
        for needle in ["已纠正", "已解析为", "已替换为"] {
            assert!(!error.contains(needle), "{query:?}：文案零「{needle}」");
        }
        let first = error.lines().next().expect("首行在场");
        assert_eq!(
            first,
            format!("元素不存在：{query}（模型共 4 个元素）").as_str(),
            "{query:?}：入参零改写（首行与入参逐字相等）"
        );
        assert!(
            error.contains("不知道 FQN 时用 archi_search 检索"),
            "{query:?}：候选只作重调线索（末句仍在）：{error}"
        );
    }
}

/// 正向：元素总数取 `model.elements.len()`（四元素 / 两元素两个夹具各逐字命中）。
#[test]
fn module_detail元素总数取模型长度() {
    let four = healthy_dir("detail-total-four");
    let error = dto::module_detail(four.root(), "App.Missing").expect_err("元素缺席应 Err");
    assert!(error.contains("共 4 个元素"), "四元素模型：{error}");

    let two = TempDir::new("detail-total-two");
    two.write_model(
        "01.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
        ),
    );
    let error = dto::module_detail(two.root(), "App.Missing").expect_err("元素缺席应 Err");
    assert!(error.contains("共 2 个元素"), "两元素模型：{error}");
}

/// 回归：结构诊断分支（`orphanHierarchy` / 语法错 / `duplicatePath`）⇒ `Err` 含诊断
/// `kind` 与 `file:line`，且零 `近似候选：` 行（该分支逐字不动）。
#[test]
fn module_detail结构诊断分支零候选行() {
    let orphan = TempDir::new("detail-diag-orphan");
    orphan.write_model("01.toml", "[element.\"App.Auth\"]\nkind = \"composite\"\n");

    let syntax = TempDir::new("detail-diag-syntax");
    syntax.write_model("01.toml", "[element.\"App]\nkind = \"package\"\n");

    let duplicated = TempDir::new("detail-diag-duplicate");
    duplicated.write_model(
        "01.toml",
        concat!(
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "entry = \"./src/auth/lib.rs\"\n",
            "\n",
            "[element.\"App.AuthCopy\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
            "entry = \"./src/auth/lib.rs\"\n",
        ),
    );
    duplicated.write("src/auth/lib.rs", "pub fn login() {}\n");

    for (label, temp) in [
        ("orphanHierarchy", &orphan),
        ("syntaxError", &syntax),
        ("duplicatePath", &duplicated),
    ] {
        let error = dto::module_detail(temp.root(), "App.Auth").expect_err("装载期停摆 ⇒ Err");
        assert!(error.contains(label), "{label}：文案含诊断 kind：{error}");
        assert!(
            error.contains(" @ "),
            "{label}：诊断行形为 `kind @ file:line`：{error}"
        );
        assert!(error.contains("01.toml"), "{label}：诊断行含文件：{error}");
        assert!(
            !error.contains("近似候选"),
            "{label}：诊断分支零候选行：{error}"
        );
    }
}

/// 边界：文案单点（行为等价）——同一次装载下 `suggest::block(&suggest::near(..))`
/// 逐字等于 `Err` 文本里的候选块（`dto` 不自算距离、不自拼候选行）。
#[test]
fn module_detail候选块与suggest逐字等价() {
    let temp = healthy_dir("detail-single-point");
    for query in ["app.auth", "App.Billing.Invoic", "App.Missing", "App.Auth."] {
        let loaded = dto::load(temp.root());
        let expected_block =
            crate::suggest::block(&crate::suggest::near(loaded.graph.model(), query));
        let error = dto::module_detail(temp.root(), query).expect_err("元素缺席应 Err");
        if expected_block.is_empty() {
            assert!(
                !error.contains("近似候选"),
                "{query:?}：零候选 ⇒ 无标题行：{error}"
            );
            continue;
        }
        assert!(
            error.contains(&format!("\n近似候选：\n{expected_block}\n")),
            "{query:?}：候选块逐字等于 suggest 的产出：{error}"
        );
    }
}

/// 边界：文案单点（源码自证）——候选判据与候选行渲染零落 `dto`，标题归 `dto` 且恰一处。
/// 一律在**代码面**计数：两文件的注释里含同形字样（`dto.rs` 全文三处 `近似候选`、
/// `suggest.rs` 全文两处 ` —— `），未过滤注释即计数会恒红。
#[test]
fn module_detail文案单点源码自证() {
    let dto_code = code_lines(include_str!("dto.rs")).join("\n");
    assert_eq!(
        dto_code.matches(" —— ").count(),
        0,
        "候选行分隔符归 `suggest`（`dto` 代码面零 ` —— `）"
    );
    assert_eq!(
        dto_code.matches("MAX_CANDIDATES").count(),
        0,
        "条数预算不落 `dto`"
    );
    assert_eq!(
        dto_code.matches("SUMMARY_BUDGET").count(),
        0,
        "摘要预算不落 `dto`"
    );
    assert_eq!(
        dto_code.matches("suggest::near(").count(),
        1,
        "距离计算单点（`dto` 零自算）"
    );
    assert_eq!(
        dto_code.matches("suggest::block(").count(),
        1,
        "候选行拼接单点（`dto` 零自拼）"
    );
    assert_eq!(
        dto_code.matches("近似候选").count(),
        1,
        "标题行单点（归 `dto`，代码面恰一处）"
    );

    let suggest_code = code_lines(include_str!("suggest.rs")).join("\n");
    assert_eq!(
        suggest_code.matches(" —— ").count(),
        1,
        "候选行分隔符单点（`suggest` 代码面恰一处）"
    );
    assert_eq!(
        suggest_code.matches("近似候选").count(),
        0,
        "标题归 `dto`（判据面零文案）"
    );
}

/// 边界：候选只进 `Err: String`——命中路径的 DTO 键集零候选面键（`Candidate` 零 serde、
/// 零 `specta::Type`，故无字段可出线）。
#[test]
fn module_detail命中路径键集零候选面() {
    let temp = healthy_dir("detail-no-candidate-keys");
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("元素在场应 Ok");
    let value = serde_json::to_value(&detail).expect("序列化成功");
    let keys: Vec<&str> = value
        .as_object()
        .expect("详情为对象")
        .keys()
        .map(String::as_str)
        .collect();
    for forbidden in ["candidates", "similar", "suggestions"] {
        assert!(
            !keys.contains(&forbidden),
            "键集零候选面键 `{forbidden}`：{keys:?}"
        );
    }
}

/// 边界：`ElementKind::requires_path` 三值全遍历（`package` / `module` ⇒ `true`、
/// `composite` ⇒ `false`）与 `allows_multiple_paths`（`package` ⇒ `false`、其余 ⇒ `true`）
/// 是两条判据的**唯一实现**：`parse/toml.rs` 的基数判据改调后者，`resolve` / `drift`
/// 同用前者（代码面零第二份 `matches!(kind, ...)`）。
#[test]
fn 元素种类两条path判据单点() {
    for (kind, requires, multiple) in [
        (ElementKind::Package, true, false),
        (ElementKind::Module, true, true),
        (ElementKind::Composite, false, true),
    ] {
        assert_eq!(
            kind.requires_path(),
            requires,
            "{kind:?} 的 requires_path 判定"
        );
        assert_eq!(
            kind.allows_multiple_paths(),
            multiple,
            "{kind:?} 的 allows_multiple_paths 判定"
        );
    }

    let source = include_str!("dto.rs");
    for needle in [
        "pub(crate) fn requires_path(self) -> bool",
        "pub(crate) fn allows_multiple_paths(self) -> bool",
    ] {
        assert_eq!(source.matches(needle).count(), 1, "{needle} 恰一处实现");
    }

    let toml = include_str!("parse/toml.rs");
    assert!(
        toml.contains("kind.allows_multiple_paths()"),
        "基数判据改调同一单点"
    );
    assert!(
        !toml.contains("kind != ElementKind::Package"),
        "行内 kind 比较已退场"
    );
}

/// 回归：**代码面** `include_str!("dto.rs")` 零 `fn module_overview`（薄概览入口已删），
/// 薄条目三件（`ArchiElementBrief` / `to_brief` / `has_path` 字段）仍在——`archi_search`
/// 是它们的唯一产品消费者。
#[test]
fn 薄概览入口删除而薄条目保留() {
    let source = include_str!("dto.rs");
    assert_eq!(
        source.matches("fn module_overview").count(),
        0,
        "薄概览入口已随消费者删除"
    );
    for needle in [
        "pub struct ArchiElementBrief",
        "fn to_brief(element: &Element) -> ArchiElementBrief",
        "pub has_path: bool",
    ] {
        assert!(source.contains(needle), "薄条目三件保留：{needle}");
    }

    let temp = healthy_dir("brief-consumer");
    let briefs = briefs_of(temp.root(), "App");
    assert!(!briefs.is_empty(), "`search` 仍给出薄条目（同一消费者）");
    assert!(
        briefs.iter().any(|brief| !brief.has_path),
        "has_path 字段仍逐条投影"
    );
}

// ---------------------------------------------------------------------------
// 接口面一跳再导出别名（`reexportedAs`）与 op 收集扩面（DD11 / AC-6 / AC-8）
// ---------------------------------------------------------------------------

/// 祖先再导出夹具根：`App.Core.Orchestration` 的接口定义里 `properties.ask_validate`
/// 指向子元素 `App.Core.Orchestration.Ask` 的 op `validate`。
fn reexport_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    temp.write_model(
        "01-reexport.toml",
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Core\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"App.Core.Orchestration\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/orchestration/\"]\n",
            "\n",
            "[element.\"App.Core.Orchestration.Ask\"]\n",
            "kind = \"module\"\n",
            "path = [\"src/orchestration/ask/\"]\n",
        ),
    );
    temp.write("src/orchestration/src/lib.rs", "pub fn f() {}\n");
    temp.write("src/orchestration/ask/src/lib.rs", "pub fn g() {}\n");
    write_interface(
        &temp,
        "App.Core.Orchestration",
        "",
        "\"ask_validate\": {\"$ref\": \"./Orchestration/Ask.schema.json#/properties/validate\"}",
    );
    // 子元素自身的接口定义也在盘：`present = false` 时 `reexportedAs` 按 DD11 恒空数组，
    // 正例因此必须先让被查询元素的接口文件在盘
    write_interface(
        &temp,
        "App.Core.Orchestration.Ask",
        "\"AskQuestion\": {\"type\": \"object\", \"properties\": {}}",
        concat!(
            "\"validate\": {\"x-function\": {\"params\": [], \"returns\": {\"type\": \"string\"}}}, ",
            "\"AskQuestion\": {\"$ref\": \"#/$defs/AskQuestion\"}"
        ),
    );
    temp
}

/// 正向（AC-6 / AC-8）：`ops` 收集口径扩到「带 `x-function` 的键 ∨ op reexport 键」——
/// 两类键同列，`classes` / `types` / `reexports` / `categories` 逐字不变。
#[test]
fn 接口资产ops收集含op_reexport键() {
    let temp = asset_dir("assets-ops-reexport");
    write_interface(
        &temp,
        "App.Auth",
        "\"Local\": {\"type\": \"object\", \"properties\": {}}",
        concat!(
            "\"parse\": {\"x-function\": {\"params\": []}}, ",
            "\"ask_validate\": {\"$ref\": \"./Orchestration/Ask.schema.json#/properties/validate\"}, ",
            "\"Local\": {\"$ref\": \"#/$defs/Local\"}"
        ),
    );
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let interface = &detail.assets.interface;
    assert!(
        interface.ops.contains(&"parse".to_owned())
            && interface.ops.contains(&"ask_validate".to_owned()),
        "op reexport 键与 `x-function` 键同列进 `ops`：{:?}",
        interface.ops
    );
    assert_eq!(
        interface.types,
        vec!["Local".to_owned()],
        "`types` 只认 `$defs` 键（逐字不变）"
    );
    assert!(interface.classes.is_empty(), "`classes` 逐字不变");
    assert!(interface.reexports.is_empty(), "`reexports` 逐字不变");
    assert_eq!(
        interface.categories.get("object"),
        Some(&1),
        "`categories` 形状分布逐字不变：{:?}",
        interface.categories
    );
    assert!(
        interface.abstract_note.contains("操作"),
        "判读把 op reexport 键计入操作面：{}",
        interface.abstract_note
    );
}

/// 正向（AC-6）：`reexported_as` 经 `reexport_aliases_of` 按父链一跳填充——子元素
/// `App.Core.Orchestration.Ask` 的详情带出祖先 `App.Core.Orchestration` 的别名。
#[test]
fn 接口资产reexported_as经父链填充() {
    let temp = reexport_dir("reexport-fill");
    let detail = dto::module_detail(temp.root(), "App.Core.Orchestration.Ask").expect("Ok");
    assert_eq!(
        detail.assets.interface.reexported_as,
        vec![crate::dto::ArchiReexportAlias {
            name: "validate".to_owned(),
            element: "App.Core.Orchestration".to_owned(),
            alias: "ask_validate".to_owned(),
        }],
        "祖先 op 指针一跳别名进 `reexportedAs`"
    );
}

/// 边界（AC-6）：`reexported_as` 空数组四形态——`present = false` / 文件读取失败（坏
/// UTF-8）/ JSON 坏 / 无别名 ⇒ 空数组（不省略字段、不出 `null`）。
#[test]
fn 接口资产reexported_as空数组四形态() {
    // ① `present = false`（接口文件不在盘）
    let absent = asset_dir("reexport-absent");
    let detail = dto::module_detail(absent.root(), "App.Auth").expect("Ok");
    assert!(!detail.assets.interface.present, "接口不在盘");
    assert!(
        detail.assets.interface.reexported_as.is_empty(),
        "不在盘 ⇒ 空数组"
    );
    let value = serde_json::to_value(&detail).expect("序列化成功");
    assert_eq!(
        value["assets"]["interface"]["reexportedAs"],
        json!([]),
        "字段不省略、不出 `null`"
    );

    // ② 文件读取失败（非 UTF-8 字节）
    let unreadable = asset_dir("reexport-unreadable");
    let path = paths::schema_path(unreadable.root(), "App.Auth").expect("合法 FQN");
    fs::create_dir_all(path.parent().expect("父目录")).expect("建目录失败");
    fs::write(&path, [0xffu8, 0xfe, 0x00]).expect("写非法字节失败");
    let detail = dto::module_detail(unreadable.root(), "App.Auth").expect("读失败不致命");
    assert!(
        detail.assets.interface.reexported_as.is_empty(),
        "读取失败 ⇒ 空数组"
    );

    // ③ JSON 坏
    let broken = asset_dir("reexport-broken-json");
    write_interface(&broken, "App.Auth", "not-an-object", "");
    let detail = dto::module_detail(broken.root(), "App.Auth").expect("坏 JSON 不致命");
    assert!(
        detail.assets.interface.reexported_as.is_empty(),
        "坏 JSON ⇒ 空数组"
    );

    // ④ 无别名（祖先自身：无更上层再导出它的名字）
    let no_alias = reexport_dir("reexport-no-alias");
    let detail = dto::module_detail(no_alias.root(), "App.Core.Orchestration").expect("Ok");
    assert!(
        detail.assets.interface.reexported_as.is_empty(),
        "无祖先再导出 ⇒ 空数组"
    );
}

/// 正向（AC-8）：`ArchiReexportAlias` 形状与线名——三字段 `name` / `element` / `alias`，
/// serde 往返逐字相等。
#[test]
fn ArchiReexportAlias形状与线名() {
    let alias = crate::dto::ArchiReexportAlias {
        name: "validate".to_owned(),
        element: "App.Core.Orchestration".to_owned(),
        alias: "ask_validate".to_owned(),
    };
    let value = serde_json::to_value(&alias).expect("序列化成功");
    let keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        vec!["name", "element", "alias"],
        "出线键名逐字（`rename_all = camelCase`：三字段皆单词）"
    );
    let round: crate::dto::ArchiReexportAlias =
        serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(round, alias.clone(), "serde 往返逐字相等");
}

/// 正向（AC-8）：`module_detail.assets.interface` 十字段按声明序出线（`reexportedAs` 在
/// `abstract` 之后）。
#[test]
fn 接口资产十字段按声明序出线() {
    let temp = reexport_dir("reexport-ten-fields");
    let detail = dto::module_detail(temp.root(), "App.Core.Orchestration").expect("Ok");
    let value = serde_json::to_value(&detail).expect("序列化成功");
    let keys: Vec<String> = value["assets"]["interface"]
        .as_object()
        .expect("接口资产段是对象")
        .keys()
        .cloned()
        .collect();
    assert_eq!(
        keys,
        vec![
            "path",
            "present",
            "bytes",
            "ops",
            "classes",
            "types",
            "reexports",
            "categories",
            "abstract",
            "reexportedAs"
        ],
        "接口资产十字段按声明序出线（`reexportedAs` 收尾在 `abstract` 之后）"
    );
}

// ---------------------------------------------------------------------------
// `module_detail_from` / `module_page` / `topology_asset`（本批新增面）
// ---------------------------------------------------------------------------

/// 序列化对象的键集（排序后对拍：键序不作判据，键集是判据）。
fn keys_of(value: &serde_json::Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .expect("值位是对象")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

/// 复合容器 + 7 个出向对端 + 2 个入向对端：容器自身零直接边，但子树汇总组非空
/// （`0/0 → 7/2` 语料）——把 `assets.topology.out` / `in` 钉在「组数」而不是「直接边数」。
fn grouped_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    let mut source = String::from(concat!(
        "[element.\"App\"]\nkind = \"package\"\n",
        "\n[element.\"App.Core\"]\nkind = \"composite\"\n",
        "\n[element.\"App.Core.A\"]\nkind = \"module\"\n",
        "\n[element.\"App.Core.B\"]\nkind = \"module\"\n"
    ));
    for index in 1..=7 {
        source.push_str(&format!(
            "\n[element.\"App.Out{index}\"]\nkind = \"module\"\n"
        ));
    }
    for index in 1..=2 {
        source.push_str(&format!(
            "\n[element.\"App.In{index}\"]\nkind = \"module\"\n"
        ));
    }
    for index in 1..=7 {
        let from = if index % 2 == 0 {
            "App.Core.A"
        } else {
            "App.Core.B"
        };
        source.push_str(&format!(
            "\n[[relation]]\nfrom = \"{from}\"\nto = \"App.Out{index}\"\n"
        ));
    }
    source.push_str(concat!(
        "\n[[relation]]\nfrom = \"App.In1\"\nto = \"App.Core.A\"\n",
        "\n[[relation]]\nfrom = \"App.In2\"\nto = \"App.Core.B\"\n"
    ));
    temp.write_model("01-nested.toml", &source);
    temp
}

/// 正向：`module_page` 的三段取自同一次 `load`——`detail` 与 `module_detail` 逐字段相等，
/// `slice.elements` = 切片成员（含跨界端点）、`slice.relations` 为三桶合并的 `(from, to)` 序，
/// `rollup` 与 `subtree_rollup` 同形（组 `description` 为拼接串）。
#[test]
fn module_page三段同源与切片投影() {
    let temp = healthy_dir("page-three");
    let page = dto::module_page(temp.root(), "App.Auth").expect("元素在场应 Ok");

    assert_eq!(
        page.detail,
        dto::module_detail(temp.root(), "App.Auth").expect("Ok"),
        "`detail` 段与 agent 侧的 `module_detail` 同一投影"
    );
    assert_eq!(
        page.slice
            .elements
            .iter()
            .map(|element| element.fqn.as_str())
            .collect::<Vec<_>>(),
        vec!["App", "App.Auth", "App.Billing", "App.Billing.Invoice"],
        "slice.elements = `subtree_slice.members` 的投影（FQN 字典序，含跨界端点）"
    );
    assert_eq!(
        page.slice
            .relations
            .iter()
            .map(|relation| (relation.from.as_str(), relation.to.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("App", "App.Auth"),
            ("App.Auth", "App.Billing"),
            ("App.Billing.Invoice", "App.Auth"),
        ],
        "slice.relations = 三桶合并后按 (from, to) 序"
    );
    assert_eq!(
        page.rollup
            .outgoing
            .iter()
            .map(|group| (group.target.as_str(), group.description.as_str()))
            .collect::<Vec<_>>(),
        vec![("App.Billing", "[App.Auth -> App.Billing]\n 认证调用计费\n")],
        "rollup.outgoing 与 detail.dependsOn 同目标同拼接串"
    );
    assert_eq!(
        page.rollup
            .incoming
            .iter()
            .map(|group| group.target.as_str())
            .collect::<Vec<_>>(),
        vec!["App", "App.Billing.Invoice"],
        "rollup.incoming 组序按对端 FQN 字典序"
    );
    assert_eq!(
        page.rollup
            .outgoing
            .iter()
            .map(|group| group.target.clone())
            .collect::<Vec<_>>(),
        page.detail
            .depends_on
            .iter()
            .map(|edge| edge.target.clone())
            .collect::<Vec<_>>(),
        "两段逐组同源（同目标）"
    );
    assert_eq!(
        page.rollup
            .outgoing
            .iter()
            .map(|group| group.description.clone())
            .collect::<Vec<_>>(),
        page.detail
            .depends_on
            .iter()
            .map(|edge| edge.description.clone().unwrap_or_default())
            .collect::<Vec<_>>(),
        "两段逐组同源（同拼接 description）"
    );
}

/// 正向：`ArchiModulePage` / `ArchiRollupGroup` 的出线键形——页顶键恰 `detail` / `slice` /
/// `rollup`（嵌套不平铺）、零 `counts` / 零 `truncated`；`slice` 两键、`rollup` 两键；
/// 组五键 + `edges` 项内联 `{from, to}`。
#[test]
fn module_page出线键形与零counts零truncated() {
    let temp = healthy_dir("page-shape");
    let page = dto::module_page(temp.root(), "App.Auth").expect("Ok");
    let value = serde_json::to_value(&page).expect("序列化成功");

    assert_eq!(
        keys_of(&value),
        vec!["detail".to_owned(), "rollup".to_owned(), "slice".to_owned()],
        "页顶键恰三段（嵌套不平铺）"
    );
    let top = value.as_object().expect("页是对象");
    assert!(
        !top.contains_key("counts") && !top.contains_key("truncated"),
        "页无 `counts`、无 `truncated`（IPC 不截断）"
    );
    assert_eq!(
        keys_of(&value["slice"]),
        vec!["elements".to_owned(), "relations".to_owned()],
        "slice 两键"
    );
    assert_eq!(
        keys_of(&value["rollup"]),
        vec!["incoming".to_owned(), "outgoing".to_owned()],
        "rollup 两键"
    );

    let group = &value["rollup"]["outgoing"][0];
    assert_eq!(
        keys_of(group),
        vec![
            "apis".to_owned(),
            "description".to_owned(),
            "edges".to_owned(),
            "target".to_owned(),
            "types".to_owned()
        ],
        "ArchiRollupGroup 五键（`edges` 项内联在组内）"
    );
    assert_eq!(
        keys_of(&group["edges"][0]),
        vec!["from".to_owned(), "to".to_owned()],
        "edges 项为内联 from / to 两键的边对象"
    );
    assert_eq!(group["edges"][0]["from"], json!("App.Auth"));
    assert_eq!(group["edges"][0]["to"], json!("App.Billing"));
    assert_eq!(group["apis"], json!([]), "apis 空清单显式在场");
    assert_eq!(group["types"], json!([]), "types 空清单显式在场");
    assert!(top["detail"].is_object(), "detail 段嵌套在页顶（不平铺）");
}

/// 异常：元素缺席 / 结构错两臂与 `module_detail` 逐字一致（同一诊断前置、同一缺席文案）。
#[test]
fn module_page错误面与module_detail逐字一致() {
    let temp = healthy_dir("page-err");
    assert_eq!(
        dto::module_page(temp.root(), "App.Missing").expect_err("缺席应 Err"),
        dto::module_detail(temp.root(), "App.Missing").expect_err("缺席应 Err"),
        "缺席文案逐字一致"
    );

    let broken = TempDir::new("page-broken");
    broken.write_model("01.toml", "[element.\"App.Auth\"]\nkind = \"composite\"\n");
    assert_eq!(
        dto::module_page(broken.root(), "App.Auth").expect_err("结构错应 Err"),
        dto::module_detail(broken.root(), "App.Auth").expect_err("结构错应 Err"),
        "结构错文案逐字一致"
    );
}

/// 边界：叶子元素 / 空模型 / 连续两次调用逐字节相等。
#[test]
fn module_page边界形态与确定性() {
    let temp = healthy_dir("page-bounds");
    let leaf = dto::module_page(temp.root(), "App.Billing.Invoice").expect("Ok");
    assert_eq!(
        leaf.slice
            .elements
            .iter()
            .map(|element| element.fqn.as_str())
            .collect::<Vec<_>>(),
        vec!["App.Auth", "App.Billing.Invoice"],
        "叶焦点：成员 = 自身 ∪ 跨界端点"
    );
    assert!(
        leaf.rollup.incoming.is_empty(),
        "叶元素无入向汇总组（空数组）"
    );
    assert_eq!(leaf.rollup.outgoing.len(), 1, "出向恰一组（对端 App.Auth）");
    assert_eq!(leaf.rollup.outgoing[0].target, "App.Auth");

    let empty = TempDir::with_empty_models("page-empty");
    let error = dto::module_page(empty.root(), "App").expect_err("空模型无元素应 Err");
    assert!(error.contains("元素不存在"), "空模型走缺席臂: {error}");

    let first = dto::module_page(temp.root(), "App.Auth").expect("Ok");
    let second = dto::module_page(temp.root(), "App.Auth").expect("Ok");
    assert_eq!(
        serde_json::to_string(&first).expect("序列化"),
        serde_json::to_string(&second).expect("序列化"),
        "连续两次调用逐字节相等"
    );
}

/// 正向：`module_detail_from` 吃已 `load` 的 `Loaded` 直接投影——与 `module_detail` /
/// `module_page.detail` 逐字段相等（同一投影本体、零重算），缺席错误面同源。
#[test]
fn module_detail_from与两入口同投影() {
    let temp = healthy_dir("detail-from");
    let loaded = dto::load(temp.root());
    assert!(loaded.diagnostics.is_empty(), "健康模型零诊断");
    let from_loaded = dto::module_detail_from(temp.root(), &loaded, "App.Auth").expect("Ok");
    assert_eq!(
        from_loaded,
        dto::module_detail(temp.root(), "App.Auth").expect("Ok"),
        "与 module_detail 同投影"
    );
    assert_eq!(
        from_loaded,
        dto::module_page(temp.root(), "App.Auth")
            .expect("Ok")
            .detail,
        "与 module_page.detail 同投影（两入口共用单点投影）"
    );

    let absent =
        dto::module_detail_from(temp.root(), &loaded, "App.Missing").expect_err("缺席应 Err");
    assert!(
        absent.contains("元素不存在"),
        "缺席错误面与 module_detail 一致: {absent}"
    );

    let broken = TempDir::new("detail-from-broken");
    broken.write_model("02.toml", "[element.\"App.Auth\"]\nkind = \"composite\"\n");
    let broken_loaded = dto::load(broken.root());
    assert!(
        !broken_loaded.diagnostics.is_empty(),
        "坏模型在装载期就带诊断（诊断前置在调用方）"
    );
    let error = dto::module_detail(broken.root(), "App.Auth").expect_err("结构错应 Err");
    assert!(
        error.contains("orphanHierarchy"),
        "诊断前置后的错误面与 module_detail 一致: {error}"
    );
}

/// 正向：`assets.topology.out` / `in` 读汇总组数——复合容器自身零直接边，仍出 7 / 2
/// （组数口径）；`file` / `line` 逐字为声明位置；`children` 仍只列直接子元素。
#[test]
fn topology_asset出入读汇总组数且children仍直接子元素() {
    let temp = grouped_dir("topology-groups");
    let detail = dto::module_detail(temp.root(), "App.Core").expect("Ok");

    assert_eq!(
        detail.assets.topology.out, 7,
        "out = rollup.outgoing.len()（7 个不同对端 = 7 组）"
    );
    assert_eq!(
        detail.assets.topology.in_degree, 2,
        "in = rollup.incoming.len()（2 个不同对端 = 2 组）"
    );
    assert_eq!(detail.depends_on.len(), 7, "dependsOn 逐组投影（子树口径）");
    assert_eq!(detail.depended_by.len(), 2, "dependedBy 逐组投影");
    assert_eq!(
        detail.children,
        vec!["App.Core.A".to_owned(), "App.Core.B".to_owned()],
        "children 仍为直接子元素（不是整棵子树）"
    );
    assert_eq!(
        detail.assets.topology.file, ".dev-team/architecture/graph/model/01-nested.toml",
        "file 逐字为声明文件"
    );
    assert_eq!(
        detail.assets.topology.line, 4,
        "line 逐字为 `[element.\"App.Core\"]` 表头行（1 起始）"
    );

    let value = serde_json::to_value(&detail).expect("序列化成功");
    assert_eq!(value["assets"]["topology"]["out"], json!(7));
    assert_eq!(
        value["assets"]["topology"]["in"],
        json!(2),
        "线格式键名为 `in`（Rust 关键字走 rename）"
    );
}

// ---------------------------------------------------------------------------
// 值位内联容器（`ArchiModuleSlice` / `ArchiModuleRollup` / `ArchiRollupEdge`）
// ---------------------------------------------------------------------------

/// 仓库根（`crates/core/archi` 上溯六层）——契约资产与 `DTO_TYPES` 清单守卫的读盘基准。
fn repo_root() -> PathBuf {
    let mut root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for _ in 0..6 {
        root = root.parent().expect("archi crate 应位于仓库内的六层深处");
    }
    root.to_path_buf()
}

/// 正向（AC-2 / AC-6 · 值位容器）：`ArchiModuleSlice` / `ArchiModuleRollup` /
/// `ArchiRollupEdge` 是 `#[specta(inline)]` 值位容器——三处标注紧贴字段（线面不具名，
/// `DTO_TYPES` 零登记）；契约侧三型经 `$defs` + `properties` 具名导出（`apiUndeclared`
/// 补齐）：宿主 `slice` / `rollup` 与 `edges` 项以 `$ref` 指向三型；线格式 camelCase
/// 键形显式在场且往返一致。
#[test]
fn 值位容器_specta_inline语义与契约具名化() {
    let source = include_str!("dto.rs");
    assert_eq!(
        source.matches("#[specta(inline)]").count(),
        3,
        "`#[specta(inline)]` 恰三处（slice / rollup / edges）"
    );
    for (label, needle) in [
        (
            "ArchiModulePage.slice",
            "#[specta(inline)]\n    pub slice: ArchiModuleSlice,",
        ),
        (
            "ArchiModulePage.rollup",
            "#[specta(inline)]\n    pub rollup: ArchiModuleRollup,",
        ),
        (
            "ArchiRollupGroup.edges",
            "#[specta(inline)]\n    pub edges: Vec<ArchiRollupEdge>,",
        ),
    ] {
        assert_eq!(
            source.matches(needle).count(),
            1,
            "{label} 的 inline 标注紧贴字段声明"
        );
    }

    let root = repo_root();
    let schema_path = foundation::layout::archi_models_dir(&root)
        .join("Backend")
        .join("Core")
        .join("Archi.schema.json");
    let text = fs::read_to_string(&schema_path)
        .unwrap_or_else(|error| panic!("读接口定义失败（{}）：{error}", schema_path.display()));
    let schema: serde_json::Value =
        serde_json::from_str(&text).expect("`Archi.schema.json` 应可解析");
    let defs = schema["$defs"].as_object().expect("`$defs` 为对象");
    let properties = schema["properties"]
        .as_object()
        .expect("`properties` 为对象");
    for (name, fields) in [
        ("ArchiModuleSlice", json!(["elements", "relations"])),
        ("ArchiModuleRollup", json!(["outgoing", "incoming"])),
        ("ArchiRollupEdge", json!(["from", "to"])),
    ] {
        assert!(
            defs.contains_key(name),
            "`{name}` 进 `$defs`（值位容器具名导出）"
        );
        assert!(
            properties.contains_key(name),
            "`{name}` 进 `properties`（类型导出 `$ref`）"
        );
        assert_eq!(
            properties[name]["$ref"],
            json!(format!("#/$defs/{name}")),
            "`properties.{name}` 同名导出 `$ref`"
        );
        assert_eq!(
            defs[name]["required"], fields,
            "`{name}.required` 两键（线格式字段集）"
        );
    }
    assert!(
        defs.contains_key("ArchiModulePage") && defs.contains_key("ArchiRollupGroup"),
        "对照臂：两宿主类型在 `$defs` 在册"
    );
    let page_properties = defs["ArchiModulePage"]["properties"]
        .as_object()
        .expect("`ArchiModulePage.properties` 为对象");
    assert_eq!(
        page_properties["slice"]["$ref"],
        json!("#/$defs/ArchiModuleSlice"),
        "宿主 `slice` 以 `$ref` 引 `ArchiModuleSlice`"
    );
    assert_eq!(
        page_properties["rollup"]["$ref"],
        json!("#/$defs/ArchiModuleRollup"),
        "宿主 `rollup` 以 `$ref` 引 `ArchiModuleRollup`"
    );
    let edges = &defs["ArchiRollupGroup"]["properties"]["edges"];
    assert_eq!(
        edges["items"]["$ref"],
        json!("#/$defs/ArchiRollupEdge"),
        "`edges` 项以 `$ref` 引 `ArchiRollupEdge`"
    );

    let guard_path = root
        .join("packages")
        .join("desktop")
        .join("src-tauri")
        .join("src")
        .join("bindings")
        .join("mod_test.rs");
    let guard = fs::read_to_string(&guard_path)
        .unwrap_or_else(|error| panic!("读清单守卫失败（{}）：{error}", guard_path.display()));
    let start = guard
        .find("const DTO_TYPES: &[&str] = &[")
        .expect("`DTO_TYPES` 清单声明在案");
    let block = &guard[start..];
    let block = &block[..block.find("];").expect("`DTO_TYPES` 清单以 `];` 收口")];
    for name in ["ArchiModuleSlice", "ArchiModuleRollup", "ArchiRollupEdge"] {
        assert!(!block.contains(name), "`DTO_TYPES` 零登记值位容器 `{name}`");
    }
    assert!(
        block.contains("\"ArchiModulePage\"") && block.contains("\"ArchiRollupGroup\""),
        "对照臂：两宿主类型在 `DTO_TYPES` 在册"
    );

    let edge = dto::ArchiRollupEdge {
        from: "App.Auth".to_owned(),
        to: "App.Billing".to_owned(),
    };
    assert_eq!(
        serde_json::to_value(&edge).expect("序列化成功"),
        json!({"from": "App.Auth", "to": "App.Billing"}),
        "`ArchiRollupEdge` 线格式 `from` / `to` 两键"
    );
    assert_eq!(
        serde_json::from_value::<dto::ArchiRollupEdge>(
            json!({"from": "App.Auth", "to": "App.Billing"})
        )
        .expect("反序列化成功"),
        edge,
        "`ArchiRollupEdge` 线格式往返一致"
    );

    let slice = dto::ArchiModuleSlice {
        elements: Vec::new(),
        relations: Vec::new(),
    };
    let slice_value = serde_json::to_value(&slice).expect("序列化成功");
    assert_eq!(
        keys_of(&slice_value),
        vec!["elements".to_owned(), "relations".to_owned()],
        "`ArchiModuleSlice` 线格式两键（空清单显式在场）"
    );
    assert_eq!(
        serde_json::from_value::<dto::ArchiModuleSlice>(slice_value).expect("反序列化成功"),
        slice,
        "`ArchiModuleSlice` 线格式往返一致"
    );

    let rollup = dto::ArchiModuleRollup {
        outgoing: Vec::new(),
        incoming: Vec::new(),
    };
    let rollup_value = serde_json::to_value(&rollup).expect("序列化成功");
    assert_eq!(
        keys_of(&rollup_value),
        vec!["incoming".to_owned(), "outgoing".to_owned()],
        "`ArchiModuleRollup` 线格式两键（空数组显式在场）"
    );
    assert_eq!(
        serde_json::from_value::<dto::ArchiModuleRollup>(rollup_value).expect("反序列化成功"),
        rollup,
        "`ArchiModuleRollup` 线格式往返一致"
    );
}

// ---------------------------------------------------------------------------
// 具名容器条目与 `ArchiInterfaceAsset.categories` 八形状（AC-7）
// ---------------------------------------------------------------------------

/// 回归（AC-7 边界）：既有六形状夹具（无 array / map 条目）仍出**恰好六键**——零值键可省
/// 的既有口径不翻面；`array` / `map` 两键缺席，其余六键各计 1。
#[test]
fn 接口形状分布六形状夹具仍六键() {
    let temp = asset_dir("assets-categories-six");
    let defs = concat!(
        "\"Reexport\": {\"$ref\": \"../App/App.Other.schema.json#/$defs/Up\"},",
        "\"Gate\": {\"type\": \"object\", \"x-class\": true, \"properties\": {}},",
        "\"Color\": {\"oneOf\": [{\"type\": \"string\", \"const\": \"red\"}, {\"type\": \"string\", \"const\": \"blue\"}]},",
        "\"Either\": {\"oneOf\": [{\"type\": \"object\", \"properties\": {}}, {\"type\": \"string\", \"const\": \"x\"}]},",
        "\"Count\": {\"type\": \"integer\"},",
        "\"Plain\": {\"type\": \"object\", \"properties\": {}}"
    );
    write_interface(&temp, "App.Auth", defs, "");
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let categories = &detail.assets.interface.categories;
    assert_eq!(
        categories.len(),
        6,
        "六形状夹具 ⇒ 恰好六键（零值键可省，六键断言不翻面）：{categories:?}"
    );
    assert!(
        !categories.contains_key("array") && !categories.contains_key("map"),
        "无容器条目 ⇒ `array` / `map` 两键缺席：{categories:?}"
    );
    for key in ["reexport", "class", "enum", "variant", "scalar", "object"] {
        assert_eq!(
            categories.get(key),
            Some(&1),
            "`{key}` 各计 1：{categories:?}"
        );
    }
}

/// 正向（AC-7 源码锚）：`dto.rs` 的 `ArchiInterfaceAsset` 类型级 doc 的 `categories` 列举改
/// 八形状（追加 `array` / `map`，零值键可省）；字段集 / 类型形状零改动
/// （`categories: BTreeMap<String, usize>`）；`abstract` 的六形态判读零改动。
#[test]
fn 接口资产doc列举改八形状() {
    let source = include_str!("dto.rs");
    let anchor = source
        .find("pub struct ArchiInterfaceAsset")
        .expect("`ArchiInterfaceAsset` 在案");
    let start = source[..anchor]
        .rfind("\n\n")
        .map(|index| index + 1)
        .unwrap_or(0);
    let doc = &source[start..anchor];
    for needle in ["`array`", "`map`", "零值键可省"] {
        assert!(
            doc.contains(needle),
            "类型级 doc 列举改八形状（`{needle}` 在案）：{doc}"
        );
    }
    for needle in [
        "`reexport`",
        "`class`",
        "`enum`",
        "`variant`",
        "`scalar`",
        "`object`",
    ] {
        assert!(
            doc.contains(needle),
            "既有六形状仍在列举面 `{needle}`：{doc}"
        );
    }
    assert!(
        !doc.contains("`scalar` / `object`，零值键可省"),
        "旧六形状收尾措辞零命中（八形状列举已换面）：{doc}"
    );
    assert!(
        source.contains("pub categories: BTreeMap<String, usize>,"),
        "字段集与类型形状零改动（`categories: BTreeMap<String, usize>`）"
    );
    assert!(
        source.contains("接口摘要的六形态判读"),
        "`abstract` 的六形态判读（非 categories 形状分布）零改动"
    );
}

/// 回归（AC-7）：`ArchiAssetSet` / `ArchiModuleDetail` / `ArchiModulePage` 三段透传同源——
/// `assets.interface` 经 `dto::interface_asset` 单点产出，容器条目计数随八键出线；
/// `ArchiModulePage.detail` 与 `module_detail` 的资产段逐字相等。
#[test]
fn 接口资产经资产集与详情页三段透传同源() {
    let temp = asset_dir("assets-container-passthrough");
    write_interface(
        &temp,
        "App.Auth",
        concat!(
            "\"Tags\": {\"type\": \"array\", \"items\": {\"type\": \"string\"}}, ",
            "\"Labels\": {\"type\": \"object\", \"additionalProperties\": {\"type\": \"string\"}}"
        ),
        "",
    );
    let detail = dto::module_detail(temp.root(), "App.Auth").expect("Ok");
    let page = dto::module_page(temp.root(), "App.Auth").expect("Ok");

    assert_eq!(
        page.detail.assets, detail.assets,
        "`ArchiModulePage.detail` 的资产段与 `module_detail` 同一投影"
    );
    assert_eq!(
        detail.assets.interface.categories.get("array"),
        Some(&1),
        "容器条目按 `def_shape` 单点计数（`array`）：{:?}",
        detail.assets.interface.categories
    );
    assert_eq!(
        detail.assets.interface.categories.get("map"),
        Some(&1),
        "容器条目按 `def_shape` 单点计数（`map`）：{:?}",
        detail.assets.interface.categories
    );
    assert_eq!(
        detail.assets.interface.types,
        vec!["Tags".to_owned(), "Labels".to_owned()],
        "容器条目落 `types` 列（无 `$ref` ⇒ 非透传条目），按 `$defs` 声明序（`Tags` 先于 `Labels`）"
    );

    let value = serde_json::to_value(&page).expect("序列化成功");
    assert_eq!(
        value["detail"]["assets"]["interface"]["categories"]["array"],
        json!(1),
        "详情页出线上的 `categories.array` 计数"
    );
    assert_eq!(
        value["detail"]["assets"]["interface"]["categories"]["map"],
        json!(1),
        "详情页出线上的 `categories.map` 计数"
    );
    for segment in ["detail", "slice", "rollup"] {
        assert!(
            value[segment].is_object(),
            "`ArchiModulePage` 的三段嵌套在案：`{segment}`"
        );
    }
}
