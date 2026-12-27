//! DSL 语料 golden（crate 级集成测试，入口 = `parse_dir`）：逐 case 驱动
//! 解析面 → 图面 → 元素 / 关系清单，与测试内**单点登记**的期望逐项对比。
//!
//! 期望登记面（[`CASES`]）是「case 目录名 → 期望形态」的唯一映射：新增 case 未登记
//! 即红，登记了但不存在的 case 目录亦红。`DESKTOP_GOLDEN_REWRITE=1` 时把实际形态
//! 渲染为 `<case>/render.txt` 快照（供人工核对与评审），断言仍按登记面执行——快照
//! 不参与判定，避免「自证自己」。
//!
//! 语料形态（每元素一份 toml + **目录镜像 FQN**）：`tests/corpus/dsl/<case>/**` 本身
//! 就是 `<archi_models_dir>` 的树形——`App.Auth` 声明在 `<case>/App/Auth.toml`，单段
//! FQN `App` 在 `<case>/App.toml`；出边住 `from` 自己的文件（`relationNotOwned`
//! 的判据）。

#![allow(non_snake_case)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use archi::dto::DiagnosticKind;
use archi::graph::ModelGraph;
use archi::parse;

/// 单 case 期望形态：解析面诊断 / 图面诊断 / 元素 FQN / 关系对。
struct Expectation {
    /// case 目录名
    case: &'static str,
    /// 解析面诊断 kind（`parse_dir` 直出，按文件字典序）
    parse_kinds: &'static [&'static str],
    /// 图面诊断 kind（`ModelGraph::diagnostics()` 八类自实现，输出序固定）
    graph_kinds: &'static [&'static str],
    /// 元素 FQN（聚合序 = 文件名字典序 × 文件内 FQN 序）
    elements: &'static [&'static str],
    /// 关系对（`(from, to)`，按声明序）
    relations: &'static [(&'static str, &'static str)],
}

/// 语料登记面（proposal 列出的 13 形态 + 成环 / 孤儿两类结构面 + 本变更三条新诊断
/// 坏点各一：`multipleElementsInFile` / `misfiledElement` / `relationNotOwned`）。
const CASES: &[Expectation] = &[
    Expectation {
        case: "comments",
        parse_kinds: &[],
        graph_kinds: &[],
        elements: &["App"],
        relations: &[],
    },
    Expectation {
        case: "multi-file",
        parse_kinds: &[],
        // 语料里 `App.Auth -> App` 是「下游依赖祖先」形态（关系行号与被引语义
        // 两处都有断言价值），图面照实报 dependsOnAncestor
        graph_kinds: &["dependsOnAncestor"],
        elements: &["App", "App.Auth"],
        relations: &[("App.Auth", "App")],
    },
    Expectation {
        case: "array-values",
        parse_kinds: &[],
        graph_kinds: &[],
        elements: &["App", "App.Auth"],
        relations: &[],
    },
    Expectation {
        case: "docs-metadata",
        parse_kinds: &[],
        graph_kinds: &[],
        elements: &["App", "App.Auth"],
        relations: &[],
    },
    Expectation {
        case: "empty-model",
        parse_kinds: &[],
        graph_kinds: &[],
        elements: &[],
        relations: &[],
    },
    Expectation {
        case: "missing-kind",
        parse_kinds: &["missingField"],
        graph_kinds: &[],
        elements: &[],
        relations: &[],
    },
    Expectation {
        case: "invalid-kind",
        parse_kinds: &["invalidValue"],
        graph_kinds: &[],
        elements: &[],
        relations: &[],
    },
    Expectation {
        case: "misspelled-key",
        parse_kinds: &["unknownField"],
        graph_kinds: &[],
        elements: &[],
        relations: &[],
    },
    Expectation {
        case: "unclosed-quote",
        parse_kinds: &["syntaxError"],
        graph_kinds: &[],
        elements: &[],
        relations: &[],
    },
    Expectation {
        case: "unclosed-bracket",
        parse_kinds: &["syntaxError"],
        graph_kinds: &[],
        elements: &[],
        relations: &[],
    },
    Expectation {
        case: "duplicate-key",
        parse_kinds: &["duplicateElement"],
        graph_kinds: &[],
        elements: &[],
        relations: &[],
    },
    Expectation {
        case: "dup-cross-file",
        parse_kinds: &["duplicateElement"],
        graph_kinds: &[],
        elements: &["App"],
        relations: &[],
    },
    Expectation {
        case: "orphan",
        parse_kinds: &[],
        graph_kinds: &["orphanHierarchy"],
        elements: &["App.Auth.Token"],
        relations: &[],
    },
    Expectation {
        case: "cycle",
        parse_kinds: &[],
        graph_kinds: &["cycle"],
        elements: &["App", "App.A", "App.B"],
        relations: &[("App.A", "App.B"), ("App.B", "App.A")],
    },
    // 本变更新增三条诊断（AC-2 / C1 / D-4）的坏点金样：`multipleElementsInFile`
    // 出自 parse 层，另两条出自 `ModelGraph::diagnostics()` 前两位。
    Expectation {
        // `App.toml` 同时声明 `App` 与 `App.Auth`：解析面报单文件两元素；第二个元素
        // 因此也算「文件身份错位」（期望 `models/App/Auth.toml`）——两条诊断同批产出，
        // 不首错短路。
        case: "multiple-elements-in-file",
        parse_kinds: &["multipleElementsInFile"],
        graph_kinds: &["misfiledElement"],
        elements: &["App", "App.Auth"],
        relations: &[],
    },
    Expectation {
        // `App.Auth` 声明在 `App/Wrong.toml`（期望 `App/Auth.toml`）⇒ 一条身份错位。
        case: "misfiled-element",
        parse_kinds: &[],
        graph_kinds: &["misfiledElement"],
        elements: &["App", "App.Auth"],
        relations: &[],
    },
    Expectation {
        // `App.A -> App.B` 的出边写在 `App/B.toml`（`from` 自己的文件是 `App/A.toml`）。
        case: "relation-not-owned",
        parse_kinds: &[],
        graph_kinds: &["relationNotOwned"],
        elements: &["App", "App.A", "App.B"],
        relations: &[("App.A", "App.B")],
    },
];

/// 语料根目录（`*_test.rs` 不受路径字面量禁令约束）。
fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("corpus")
        .join("dsl")
}

/// 语料目录内的 case 目录名（字典序）。
fn case_dirs() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(corpus_root())
        .expect("读取语料目录失败")
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// 实际形态（解析面 + 图面 + 元素 / 关系清单）。
struct Actual {
    parse_kinds: Vec<String>,
    graph_kinds: Vec<String>,
    elements: Vec<String>,
    relations: Vec<(String, String)>,
}

/// 语料暂存根：把 `<case>/**`（每元素一份 toml、目录镜像 FQN）整棵复制到
/// `<tmp>/<archi_models_dir>` 的仓库形态后驱动（`parse_dir` 的入口是 repo 根，模型
/// 声明目录经 `foundation::layout::archi_models_dir` 派生）。crate 无 dev-dependency，
/// 故以 std 自建 RAII 临时目录。
struct StagedRoot(PathBuf);

impl StagedRoot {
    fn new(case: &str) -> Self {
        // 序号保证并发用例（两个 test 函数同 case 各跑一遍）互不踩踏
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-golden-stage-{}-{seq}-{case}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建暂存根失败");
        let models = foundation::layout::archi_models_dir(&dir);
        copy_tree(&corpus_root().join(case), &models);
        StagedRoot(dir)
    }

    /// 一个空壳根（`models/` 目录缺席——「零模型」两态之一的对照面）。
    fn bare(case: &str) -> Self {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-golden-bare-{}-{seq}-{case}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建空壳根失败");
        StagedRoot(dir)
    }

    /// 一个空 `<archi_models_dir>`（目录在、零 `*.toml`——冷启动合法起点）。
    fn empty_models(case: &str) -> Self {
        let staged = StagedRoot::bare(case);
        fs::create_dir_all(foundation::layout::archi_models_dir(&staged.0))
            .expect("建空模型目录失败");
        staged
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for StagedRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 驱动单个 case。
fn run_case(case: &str) -> Actual {
    let staged = StagedRoot::new(case);
    let outcome = parse::parse_dir(staged.path());
    let parse_kinds: Vec<String> = outcome
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.kind.as_str().to_owned())
        .collect();
    let elements: Vec<String> = outcome
        .model
        .elements
        .iter()
        .map(|element| element.fqn.clone())
        .collect();
    let relations: Vec<(String, String)> = outcome
        .model
        .relations
        .iter()
        .map(|relation| (relation.from.clone(), relation.to.clone()))
        .collect();
    let graph_kinds: Vec<String> = ModelGraph::build(outcome.model)
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.kind.as_str().to_owned())
        .collect();
    Actual {
        parse_kinds,
        graph_kinds,
        elements,
        relations,
    }
}

/// 把实际形态渲染为快照文本（`DESKTOP_GOLDEN_REWRITE=1` 时落盘）。
fn render(case: &str, actual: &Actual) -> String {
    let mut text = format!("# case: {case}\n\n");
    text.push_str("## 解析面诊断\n\n");
    for kind in &actual.parse_kinds {
        text.push_str(&format!("- {kind}\n"));
    }
    text.push_str("\n## 图面诊断\n\n");
    for kind in &actual.graph_kinds {
        text.push_str(&format!("- {kind}\n"));
    }
    text.push_str("\n## 元素\n\n");
    for fqn in &actual.elements {
        text.push_str(&format!("- {fqn}\n"));
    }
    text.push_str("\n## 关系\n\n");
    for (from, to) in &actual.relations {
        text.push_str(&format!("- {from} -> {to}\n"));
    }
    text
}

// ---------------------------------------------------------------------------
// 用例
// ---------------------------------------------------------------------------

/// 正向：逐 case 驱动 `parse_dir` → `ModelGraph::build`，与登记面逐项对比。
#[test]
fn 语料逐case匹配登记面() {
    for expectation in CASES {
        let actual = run_case(expectation.case);
        assert_eq!(
            actual.parse_kinds, expectation.parse_kinds,
            "case {}：解析面诊断不符",
            expectation.case
        );
        assert_eq!(
            actual.graph_kinds, expectation.graph_kinds,
            "case {}：图面诊断不符",
            expectation.case
        );
        assert_eq!(
            actual.elements,
            expectation
                .elements
                .iter()
                .map(|fqn| (*fqn).to_owned())
                .collect::<Vec<String>>(),
            "case {}：元素清单不符",
            expectation.case
        );
        assert_eq!(
            actual.relations,
            expectation
                .relations
                .iter()
                .map(|(from, to)| ((*from).to_owned(), (*to).to_owned()))
                .collect::<Vec<(String, String)>>(),
            "case {}：关系清单不符",
            expectation.case
        );
    }
}

/// 正反向登记：语料目录与登记面互为镜像（新增 case 未登记即红，登记缺失即红）。
#[test]
fn 语料目录与登记面互为镜像() {
    let on_disk: BTreeSet<String> = case_dirs().into_iter().collect();
    let registered: BTreeSet<String> = CASES
        .iter()
        .map(|expectation| expectation.case.to_owned())
        .collect();

    let unregistered: Vec<&String> = on_disk.difference(&registered).collect();
    assert!(
        unregistered.is_empty(),
        "新增 case 未登记：{unregistered:?}（须在 CASES 单点登记）"
    );
    let dangling: Vec<&String> = registered.difference(&on_disk).collect();
    assert!(dangling.is_empty(), "登记了不存在的 case：{dangling:?}");
    assert!(!CASES.is_empty(), "登记面非空");
}

/// 异常：结构性 case 必在——`dup-cross-file` 与 `orphan` 两目录必须存在（explore
/// 低估两类，R-2 的机械锚）。
#[test]
fn 结构性case必在语料内() {
    let on_disk = case_dirs();
    for required in ["dup-cross-file", "orphan"] {
        assert!(
            on_disk.iter().any(|case| case == required),
            "结构性 case {required} 缺失（机械锚不可省）"
        );
    }
}

/// 边界：渲染面确定性与重写开关——同一 case 两次渲染逐字相同；`DESKTOP_GOLDEN_
/// REWRITE=1` 时把快照落到临时目录（供人工核对），判定输入不变（开关不改变断言）。
#[test]
fn 渲染面确定性与重写开关() {
    let rewrite = std::env::var("DESKTOP_GOLDEN_REWRITE").ok().as_deref() == Some("1");
    let snapshot_dir = std::env::temp_dir().join(format!("archi-golden-{}", std::process::id()));
    if rewrite {
        fs::create_dir_all(&snapshot_dir).expect("建快照目录失败");
    }
    for expectation in CASES {
        let first = render(expectation.case, &run_case(expectation.case));
        let second = render(expectation.case, &run_case(expectation.case));
        assert_eq!(
            first, second,
            "case {}：渲染面两次结果应逐字相同（纯确定性）",
            expectation.case
        );
        for kind in expectation
            .parse_kinds
            .iter()
            .chain(expectation.graph_kinds.iter())
        {
            assert!(
                first.contains(kind),
                "case {}：渲染面应含诊断 {kind}",
                expectation.case
            );
        }
        for fqn in expectation.elements {
            assert!(
                first.contains(fqn),
                "case {}：渲染面应含元素 {fqn}",
                expectation.case
            );
        }
        if rewrite {
            fs::write(
                snapshot_dir.join(format!("{}.txt", expectation.case)),
                &first,
            )
            .expect("写快照失败");
        }
    }
    if rewrite {
        let _ = fs::remove_dir_all(&snapshot_dir);
    }
}

/// 边界：语料文件面——每个 case 目录（**递归**，目录镜像 FQN 后树形）至少一个
/// `*.toml`，且无残留临时文件。
#[test]
fn 语料文件面收敛() {
    for case in case_dirs() {
        let dir = corpus_root().join(&case);
        let files = relative_files(&dir);
        assert!(
            files.iter().any(|name| name.ends_with(".toml")),
            "case {case} 至少一个 *.toml 语料: {files:?}"
        );
        assert!(
            !files.iter().any(|name| name.contains("archi-tmp")),
            "case {case} 无残留临时文件: {files:?}"
        );
    }
}

/// 目录下全部文件的相对路径（`/` 归一，字典序；递归——语料目录镜像 FQN）。
fn relative_files(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
                continue;
            }
            out.push(
                path.strip_prefix(base)
                    .expect("相对路径")
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
    let mut files = Vec::new();
    walk(dir, dir, &mut files);
    files.sort();
    files
}

/// 正向（AC-1 / AC-2）：语料形态收敛——**每元素一份 toml + 目录镜像 FQN**。
///
/// 判据：dsl / drift 两侧语料的每个 `.toml` 至多声明一个元素（`multiple-elements-in-file`
/// 坏点本体除外），且元素 FQN 的段链就是文件所在目录链、叶段就是文件名主干（dsl 语料的
/// 树根是 case 目录本身，drift 语料的树根是 `models/`）。既有 36 份 toml 中的 23 份多元素
/// 文件按本形拆开；解析零 `multipleElementsInFile`（坏点 case 除外）与零 `misfiledElement`。
#[test]
fn 语料每元素一文且目录镜像FQN() {
    // dsl 侧
    for case in case_dirs() {
        let dir = corpus_root().join(&case);
        for relative in relative_files(&dir) {
            if !relative.ends_with(".toml") {
                continue;
            }
            let text = fs::read_to_string(dir.join(&relative)).expect("读语料失败");
            let fqns = declared_fqns(&text);
            assert!(
                fqns.len() <= 1 || MULTI_ELEMENT_CASES.contains(&case.as_str()),
                "case {case} 的 {relative} 声明了 {} 个元素（每元素一份 toml）: {fqns:?}",
                fqns.len()
            );
            let Some(fqn) = fqns.first() else {
                continue;
            };
            if case == "multiple-elements-in-file" {
                // 坏点本体：第 2 个元素的身份错位正是用例要证的
                assert_eq!(
                    relative,
                    mirror_of(fqn),
                    "case {case}：第 1 个元素仍按镜像路径落位"
                );
                continue;
            }
            if INTENTIONALLY_MISPLACED.contains(&format!("{case}/{relative}").as_str()) {
                continue;
            }
            assert_eq!(
                relative,
                mirror_of(fqn),
                "case {case}：语料路径须镜像 FQN（{fqn}）"
            );
        }
    }
    // drift 侧（`models/` 即树根）
    for case in drift_case_dirs() {
        let models = drift_corpus_root().join(&case).join("models");
        for relative in relative_files(&models) {
            if !relative.ends_with(".toml") {
                continue;
            }
            let text = fs::read_to_string(models.join(&relative)).expect("读语料失败");
            let fqns = declared_fqns(&text);
            assert!(
                fqns.len() <= 1,
                "drift case {case} 的 {relative} 声明了 {} 个元素（每元素一份 toml）: {fqns:?}",
                fqns.len()
            );
            let Some(fqn) = fqns.first() else {
                continue;
            };
            assert_eq!(
                relative,
                mirror_of(fqn),
                "drift case {case}：语料路径须镜像 FQN（{fqn}）"
            );
        }
    }
}

/// 语料里唯一允许「单文件多个元素表」的两个坏点 case：`duplicate-key` 是同一 FQN
/// 写两遍（toml 重复键 ⇒ `duplicateElement`），`multiple-elements-in-file` 正是
/// 本变更新增的 `multipleElementsInFile` 坏点。
const MULTI_ELEMENT_CASES: &[&str] = &["duplicate-key", "multiple-elements-in-file"];

/// 刻意不镜像 FQN 的语料文件（`case/相对路径`）：身份错位与跨文件重复声明的坏点本体。
const INTENTIONALLY_MISPLACED: &[&str] = &[
    "dup-cross-file/App/Dup.toml",
    "misfiled-element/App/Wrong.toml",
];

/// 语料文本里声明的元素 FQN（`[element."…"]` 表头，源码序）。
fn declared_fqns(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("[element.\"")?;
            Some(rest.strip_suffix("\"]")?.to_owned())
        })
        .collect()
}

/// FQN 派生的模型文件相对路径（`<段链去叶段>/<叶段>.toml`；单段 FQN 即 `<FQN>.toml`）。
fn mirror_of(fqn: &str) -> String {
    format!("{}.toml", fqn.replace('.', "/"))
}

/// 回归：`DiagnosticKind` 线值覆盖登记面（语料覆盖的 kind 均属封闭十四值）。
#[test]
fn 登记面kind均属封闭词汇() {
    let known: BTreeSet<&str> = DiagnosticKind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .collect();
    for expectation in CASES {
        for kind in expectation
            .parse_kinds
            .iter()
            .chain(expectation.graph_kinds.iter())
        {
            assert!(
                known.contains(*kind),
                "case {} 的期望 kind {kind} 不在封闭词汇内",
                expectation.case
            );
        }
    }
}

/// 正向（AC-2 / C1）：三条新诊断的金样落点——`multipleElementsInFile`（parse 层）与
/// `misfiledElement` / `relationNotOwned`（graph 层前两位）各登记一个坏点 case，且
/// 驱动面真产出对应 kind（不只登记字面量）；渲染快照在 `DESKTOP_GOLDEN_REWRITE=1`
/// 时落盘（与既有九类坏点同批，开关不改变断言）。
#[test]
fn 新诊断金样在案() {
    for (case, expected) in [
        ("multiple-elements-in-file", "multipleElementsInFile"),
        ("misfiled-element", "misfiledElement"),
        ("relation-not-owned", "relationNotOwned"),
    ] {
        let expectation = CASES
            .iter()
            .find(|expectation| expectation.case == case)
            .unwrap_or_else(|| panic!("新诊断坏点 {case} 未在 CASES 单点登记"));
        let kinds: Vec<&str> = expectation
            .parse_kinds
            .iter()
            .chain(expectation.graph_kinds.iter())
            .copied()
            .collect();
        assert!(
            kinds.contains(&expected),
            "case {case} 的登记面须含 {expected}：{kinds:?}"
        );
        let actual = run_case(case);
        let produced: Vec<String> = actual
            .parse_kinds
            .iter()
            .chain(actual.graph_kinds.iter())
            .cloned()
            .collect();
        assert!(
            produced.iter().any(|kind| kind == expected),
            "case {case} 的实际驱动面须产出 {expected}：{produced:?}"
        );
        let rendered = render(case, &actual);
        assert!(
            rendered.contains(expected),
            "case {case} 的渲染快照须含 {expected}：\n{rendered}"
        );
    }
}

/// 边界（AC-1 / AC-8）：空模型两态与 `modelHash` 确定性——`<archi_models_dir>` 缺席
/// 与「目录在但零 `*.toml`」都是冷启动合法起点：`parse_dir` 产出空模型零诊断、
/// `ModelGraph::diagnostics()` 零诊断、`drift::check` 早退为 `skipped` 且两跑
/// `modelHash` 逐字相同（同盘面确定摘要）。
#[test]
fn 空模型两态零诊断且金样确定() {
    for staged in [
        StagedRoot::bare("absent-models"),
        StagedRoot::empty_models("zero-toml"),
    ] {
        let outcome = parse::parse_dir(staged.path());
        assert!(
            outcome.diagnostics.is_empty(),
            "空模型零解析诊断：{:?}",
            outcome.diagnostics.first().map(|d| d.kind.as_str())
        );
        assert!(
            outcome.model.elements.is_empty() && outcome.model.relations.is_empty(),
            "空模型零元素零关系"
        );
        assert!(
            ModelGraph::build(outcome.model).diagnostics().is_empty(),
            "空模型零图面诊断"
        );

        let report = check(CheckInput {
            root: staged.path(),
            change: None,
            cancel: CancelFlag::never(),
        })
        .expect("空模型不报错（skipped 早退）");
        assert_eq!(
            report.status.as_str(),
            "skipped",
            "零模型文件 ⇒ skipped（与空模型的 clean 语义相反）"
        );
        assert_eq!(report.model.elements, 0, "空模型零元素");
        assert_eq!(report.model.relations, 0, "空模型零关系");
        assert!(report.model.structural_errors.is_empty(), "空模型零结构错");
        let again = check(CheckInput {
            root: staged.path(),
            change: None,
            cancel: CancelFlag::never(),
        })
        .expect("复跑仍成功");
        assert_eq!(
            report.model_hash, again.model_hash,
            "空模型 modelHash 两跑逐字相同（确定摘要）"
        );
        assert!(
            report.model_hash.starts_with("sha256:"),
            "modelHash 形态：{}",
            report.model_hash
        );
    }
}

// ===========================================================================
// 判定面语料 golden（`desktop-archi-drift`「运行期预算与语料」/ AC-7 / AC-8 /
// AC-13）：`tests/corpus/drift/<case>/` 逐 case 驱动
// `scan → drift::check → report` 链路，与**单点登记面**（[`DRIFT_CASES`]）逐字段
// 对比；快照落 `tests/corpus/drift/expected/<case>.<mode>.json`，
// `DESKTOP_GOLDEN_REWRITE=1` 时显式重写（断言仍按登记面执行，快照不参与判定）。
//
// 语料形态（一 case 一目录）：
//   `models/**`      → 暂存到 `<tmp>/<archi_models_dir>/**`（每元素一份 toml，目录镜像 FQN）
//   `config.json`    → 暂存到 `<tmp>/.dev-team/architecture/config.json`（可选）
//   `contracts/**`   → 暂存到 `<tmp>/<archi_models_dir>/**`（可选；契约面与模型同目录伴生）
//   `repo/**`        → 暂存到 `<tmp>/**`（源码观察面）
// ===========================================================================

use archi::drift::{check, ArchiDriftKind, ArchiDriftReport, CheckError, CheckInput};
use foundation::cancel::CancelFlag;

/// 单 case 期望形态（判定面：`status` / 计数 / 元素对级条目 / 留痕面）。
struct DriftExpectation {
    /// case 目录名（`expected/` 之外）
    case: &'static str,
    /// 快照变体标签（**只作** `expected/<case>.<variant>.json` 的文件名分量：判定恒
    /// 全仓、没有模式轴，同 case 两行驱动的是同一份原始语料）
    variant: &'static str,
    /// `status` 线词（`clean` / `errors` / `warnings` / `noChanges` / `skipped`）
    status: &'static str,
    /// `scan.scannedFiles`
    scanned_files: u32,
    /// `scan.excluded[]`（file → 命中的具体 glob）
    excluded: &'static [(&'static str, &'static str)],
    /// `scan.unmatchedFiles[]`
    unmatched: &'static [&'static str],
    /// `scan.unresolved[]` 条数
    unresolved: u32,
    /// `model.structuralErrors[]` 条数
    structural_errors: u32,
    /// `errors[]`（from → to，occurrences 条数）
    errors: &'static [(&'static str, &'static str, u32)],
    /// `warnings[]`（from → to）
    warnings: &'static [(&'static str, &'static str)],
    /// `suppressed[]`（kind → from → to）
    suppressed: &'static [(&'static str, &'static str, &'static str)],
    /// 声明侧条目（`unfulfilledDeclaration` / `unusedDeclaration`，from → to）——
    /// 观察桶退役后它们分居 `errors[]`（元素有代码）与 `warnings[]`（未激活 / 不可判 /
    /// 依赖事实取不到），本列按 `kind` 从两桶合并取数
    observations: &'static [(&'static str, &'static str)],
    /// `errors[]` 中 `typeOnly = true` 的 occurrence 总数
    type_only_occurrences: u32,
    /// `apiFindings[]` 条数（契约判据面；这些语料均无 `<archi_models_dir>`，
    /// 除 `api-class-missing` / `api-internal-def` 外恒 0——协议在案元素的判据才纳管进 `status`）
    api_findings: u32,
}

/// 判定语料登记面（20 个 case 目录 / 23 行驱动；两个 case 各以两个 `variant` 标签驱动
/// 同一目录——标签只决定快照文件名，判定恒全仓、没有模式轴）。
const DRIFT_CASES: &[DriftExpectation] = &[
    DriftExpectation {
        case: "api-absent",
        variant: "full",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "api-declared-exact",
        variant: "full",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "api-declared-not-used",
        variant: "full",
        status: "errors",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[("App.Consumer", "App.Api", 0)],
        warnings: &[],
        suppressed: &[],
        observations: &[("App.Consumer", "App.Api")],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "api-class-missing",
        variant: "full",
        status: "errors",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 1,
    },
    DriftExpectation {
        case: "api-class-ref",
        variant: "full",
        status: "clean",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 0,
    },
    DriftExpectation {
        case: "api-internal-def",
        variant: "full",
        status: "errors",
        scanned_files: 3,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[("App.Consumer", "App.Mod"), ("App.Consumer", "App.Mod")],
        suppressed: &[],
        observations: &[("App.Consumer", "App.Mod"), ("App.Consumer", "App.Mod")],
        type_only_occurrences: 0,
        api_findings: 2,
    },
    DriftExpectation {
        case: "api-protocol-map",
        variant: "full",
        status: "clean",
        scanned_files: 3,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 0,
    },
    DriftExpectation {
        case: "api-used-not-declared",
        variant: "full",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[("App.Consumer", "App.Api")],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "config-suppressed",
        variant: "full",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[],
        suppressed: &[("undeclaredDependency", "App.Billing", "App.Auth")],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "empty-model",
        variant: "full",
        status: "clean",
        scanned_files: 1,
        excluded: &[],
        unmatched: &["src/a.ts"],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 0,
    },
    DriftExpectation {
        case: "import-type",
        variant: "full",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[("App.Billing", "App.Auth")],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "no-changes",
        variant: "incremental",
        status: "warnings",
        scanned_files: 1,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 3,
    },
    DriftExpectation {
        case: "occurrences-aggregated",
        variant: "full",
        status: "warnings",
        scanned_files: 4,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[("App.Billing", "App.Auth")],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "structural-error",
        variant: "full",
        status: "errors",
        scanned_files: 1,
        excluded: &[],
        unmatched: &["src/auth/token.ts"],
        unresolved: 0,
        structural_errors: 1,
        errors: &[],
        warnings: &[],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 0,
    },
    DriftExpectation {
        case: "target-unowned",
        variant: "full",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &["src/shared/token.ts"],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 2,
    },
    DriftExpectation {
        case: "test-file-excluded",
        variant: "full",
        status: "warnings",
        scanned_files: 2,
        excluded: &[("src/auth/auth.test.ts", "**/*.test.ts")],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "two-modes-consistent",
        variant: "full",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[("App.Billing", "App.Auth")],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "two-modes-consistent",
        variant: "incremental",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[("App.Billing", "App.Auth")],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "types-reconciliation",
        variant: "full",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[("App.Consumer", "App.Api")],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "unfulfilled-declaration",
        variant: "full",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[("App.Billing", "App.Auth")],
        suppressed: &[],
        observations: &[("App.Billing", "App.Auth")],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "unfulfilled-declaration",
        variant: "incremental",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 0,
        structural_errors: 0,
        errors: &[],
        warnings: &[("App.Billing", "App.Auth")],
        suppressed: &[],
        observations: &[("App.Billing", "App.Auth")],
        type_only_occurrences: 0,
        api_findings: 5,
    },
    DriftExpectation {
        case: "unresolved-dynamic",
        variant: "full",
        status: "warnings",
        scanned_files: 2,
        excluded: &[],
        unmatched: &[],
        unresolved: 1,
        structural_errors: 0,
        errors: &[],
        warnings: &[],
        suppressed: &[],
        observations: &[],
        type_only_occurrences: 0,
        api_findings: 5,
    },
];

/// 判定语料根目录（`tests/corpus/drift`）。
fn drift_corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("corpus")
        .join("drift")
}

/// 判定语料 case 目录名（字典序，排除 `expected/` 快照目录）。
fn drift_case_dirs() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(drift_corpus_root())
        .expect("读取判定语料目录失败")
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != "expected")
        .collect();
    names.sort();
    names
}

/// 递归复制目录（std 自建：本 crate 无 dev-dependency）。
fn copy_tree(source: &Path, target: &Path) {
    fs::create_dir_all(target).expect("建目标目录失败");
    for entry in fs::read_dir(source).expect("读源目录失败").flatten() {
        let from = entry.path();
        let to = target.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to);
        } else {
            fs::copy(&from, &to).expect("复制语料文件失败");
        }
    }
}

/// 语料暂存根（模型 / 配置 / 源码按仓库形态落位；RAII 清理）。
struct DriftStage(PathBuf);

impl DriftStage {
    fn new(case: &str) -> Self {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-drift-golden-{}-{seq}-{case}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("建暂存根失败");
        let source = drift_corpus_root().join(case);
        // 模型（每元素一份 toml）→ <tmp>/<archi_models_dir>/**（与契约 md 同目录伴生）
        let models = dir.join(foundation::layout::archi_models_rel_dir());
        let source_models = source.join("models");
        if source_models.is_dir() {
            copy_tree(&source_models, &models);
        }
        // 架构域配置 → <tmp>/.dev-team/architecture/config.json
        let config = source.join("config.json");
        if config.is_file() {
            fs::copy(
                &config,
                dir.join(".dev-team")
                    .join("architecture")
                    .join("config.json"),
            )
            .expect("复制架构域配置失败");
        }
        // 契约 md → <tmp>/.dev-team/architecture/models/**（可选；契约判据面）
        let contracts = source.join("contracts");
        if contracts.is_dir() {
            copy_tree(
                &contracts,
                &dir.join(foundation::layout::archi_models_rel_dir()),
            );
        }
        // 源码 → <tmp>/**
        let repo = source.join("repo");
        if repo.is_dir() {
            copy_tree(&repo, &dir);
        }
        DriftStage(dir)
    }

    fn root(&self) -> &Path {
        &self.0
    }

    /// 全量字节快照（判定面零写盘对拍）。
    fn snapshot(&self) -> Vec<(String, Vec<u8>)> {
        fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
            let Ok(read) = fs::read_dir(dir) else {
                return;
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(base, &path, out);
                    continue;
                }
                let relative = path
                    .strip_prefix(base)
                    .expect("相对路径")
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((relative, fs::read(&path).expect("读文件失败")));
            }
        }
        let mut entries = Vec::new();
        walk(&self.0, &self.0, &mut entries);
        entries.sort();
        entries
    }
}

impl Drop for DriftStage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 驱动单个 case（暂存 → `drift::check`）。
fn run_drift_case(expectation: &DriftExpectation) -> (DriftStage, ArchiDriftReport) {
    let stage = DriftStage::new(expectation.case);
    let report = check(CheckInput {
        root: stage.root(),
        change: Some(expectation.case),
        cancel: CancelFlag::never(),
    })
    .unwrap_or_else(|error: CheckError| {
        panic!(
            "case {}：判定应成功，实际 Err：{}",
            expectation.case,
            error.message()
        )
    });
    (stage, report)
}

/// 声明侧元素对（`unfulfilledDeclaration` / `unusedDeclaration` 两 kind，从 `errors[]`
/// 与 `warnings[]` 合并取数——观察桶退役后它们分居两桶，一条判据不再有独立槽位）。
fn declaration_pairs(report: &ArchiDriftReport) -> Vec<(String, String)> {
    report
        .errors
        .iter()
        .chain(report.warnings.iter())
        .filter(|entry| {
            matches!(
                entry.kind,
                ArchiDriftKind::UnfulfilledDeclaration | ArchiDriftKind::UnusedDeclaration
            )
        })
        .filter_map(|entry| match (&entry.from, &entry.to) {
            (Some(from), Some(to)) => Some((from.clone(), to.clone())),
            _ => None,
        })
        .collect()
}

/// 元素对（`errors[]` / `warnings[]` 共用形态）。
fn entry_pairs(entries: &[archi::drift::ArchiDriftEntry]) -> Vec<(String, String)> {
    entries
        .iter()
        .filter_map(|entry| match (&entry.from, &entry.to) {
            (Some(from), Some(to)) => Some((from.clone(), to.clone())),
            _ => None,
        })
        .collect()
}

/// 快照相对路径（`expected/<case>.<mode>.json`）。
fn drift_expected_path(expectation: &DriftExpectation) -> PathBuf {
    drift_corpus_root()
        .join("expected")
        .join(format!("{}.{}.json", expectation.case, expectation.variant))
}

/// 报告快照文本（易变字段归一：`root` / `timestamp` 与绝对路径无关）。
fn drift_snapshot(report: &ArchiDriftReport) -> String {
    let mut value = serde_json::to_value(report).expect("报告应可序列化");
    if let Some(object) = value.as_object_mut() {
        object.insert("root".to_owned(), serde_json::json!("<root>"));
        object.insert("timestamp".to_owned(), serde_json::json!("<timestamp>"));
    }
    let mut text = serde_json::to_string_pretty(&value).expect("快照应可序列化");
    text.push('\n');
    text
}

/// 读取已登记快照（缺失 / 非法 JSON 均以明确文案失败——不静默新建、不以空期望
/// 放过）。
fn read_expected_snapshot(path: &Path) -> Result<serde_json::Value, String> {
    let text = fs::read_to_string(path).map_err(|_| {
        format!(
            "golden {} 缺失（先以 DESKTOP_GOLDEN_REWRITE=1 生成）",
            path.display()
        )
    })?;
    serde_json::from_str::<serde_json::Value>(&text)
        .map_err(|error| format!("golden {} 非法 JSON：{error}", path.display()))
}

/// 正向（AC-7 / AC-8 / AC-13）：逐 case 逐字段对拍登记面——`status` / 两模式计数 /
/// `excluded` / `unmatched` / `unresolved` / 结构错 / 元素对级 `errors` / `warnings`
/// / `suppressed` / `observations` / `typeOnly`。
#[test]
fn 判定语料逐case匹配登记面() {
    for expectation in DRIFT_CASES {
        let (stage, report) = run_drift_case(expectation);
        let label = format!("case {}（{}）", expectation.case, expectation.variant);

        assert_eq!(
            report.status.as_str(),
            expectation.status,
            "{label}：status 不符"
        );
        assert_eq!(
            report.scan.scanned_files, expectation.scanned_files,
            "{label}：scannedFiles"
        );

        // excluded 逐条（file + 命中规则原文）
        let excluded: Vec<(String, String)> = report
            .scan
            .excluded
            .iter()
            .map(|entry| (entry.file.clone(), entry.rule.clone()))
            .collect();
        assert_eq!(
            excluded,
            expectation
                .excluded
                .iter()
                .map(|(file, rule)| ((*file).to_owned(), (*rule).to_owned()))
                .collect::<Vec<(String, String)>>(),
            "{label}：excluded 留痕"
        );
        assert_eq!(
            report.scan.unmatched_files,
            expectation
                .unmatched
                .iter()
                .map(|file| (*file).to_owned())
                .collect::<Vec<String>>(),
            "{label}：unmatchedFiles"
        );
        assert_eq!(
            report.scan.unresolved.len() as u32,
            expectation.unresolved,
            "{label}：unresolved 条数"
        );
        assert_eq!(
            report.model.structural_errors.len() as u32,
            expectation.structural_errors,
            "{label}：结构错条数"
        );

        // errors：元素对 + occurrences 条数（聚合不铺开）
        let errors: Vec<(String, String, usize)> = report
            .errors
            .iter()
            .filter_map(|entry| match (&entry.from, &entry.to) {
                (Some(from), Some(to)) => Some((from.clone(), to.clone(), entry.occurrences.len())),
                _ => None,
            })
            .collect();
        assert_eq!(
            errors,
            expectation
                .errors
                .iter()
                .map(|(from, to, count)| ((*from).to_owned(), (*to).to_owned(), *count as usize))
                .collect::<Vec<(String, String, usize)>>(),
            "{label}：errors 元素对与聚合条数"
        );
        assert_eq!(
            entry_pairs(&report.warnings),
            expectation
                .warnings
                .iter()
                .map(|(from, to)| ((*from).to_owned(), (*to).to_owned()))
                .collect::<Vec<(String, String)>>(),
            "{label}：warnings 元素对"
        );
        let suppressed: Vec<(String, String, String)> = report
            .suppressed
            .iter()
            .map(|entry| {
                (
                    entry.kind.clone(),
                    entry.from.clone().unwrap_or_default(),
                    entry.to.clone().unwrap_or_default(),
                )
            })
            .collect();
        assert_eq!(
            suppressed,
            expectation
                .suppressed
                .iter()
                .map(|(kind, from, to)| {
                    ((*kind).to_owned(), (*from).to_owned(), (*to).to_owned())
                })
                .collect::<Vec<(String, String, String)>>(),
            "{label}：suppressed 留痕（kind / from / to）"
        );
        let observations: Vec<(String, String)> = declaration_pairs(&report);
        assert_eq!(
            observations,
            expectation
                .observations
                .iter()
                .map(|(from, to)| ((*from).to_owned(), (*to).to_owned()))
                .collect::<Vec<(String, String)>>(),
            "{label}：observations 元素对"
        );
        // typeOnly 同权（只标注，不豁免）
        let type_only: u32 = report
            .errors
            .iter()
            .flat_map(|entry| entry.occurrences.iter())
            .filter(|occurrence| occurrence.type_only)
            .count() as u32;
        assert_eq!(
            type_only, expectation.type_only_occurrences,
            "{label}：typeOnly occurrence 计数"
        );
        assert_eq!(
            report.api_findings.len() as u32,
            expectation.api_findings,
            "{label}：apiFindings 条数（契约面不进 status 推导）"
        );
        assert_eq!(
            report.status.as_str(),
            expectation.status,
            "{label}：status 与登记面一致（error 档判据可抬档）"
        );

        // 零写盘：判定纯读盘（同一暂存树字节快照前后相等）
        let before = stage.snapshot();
        check(CheckInput {
            root: stage.root(),
            change: Some(expectation.case),
            cancel: CancelFlag::never(),
        })
        .expect("复跑判定应成功");
        assert_eq!(stage.snapshot(), before, "{label}：判定 MUST NOT 写盘");
    }
}

/// 正反向登记：语料目录与登记面互为镜像——新增 case 未登记即红、登记了不存在的
/// case 亦红（`expected/` 为快照目录，不入登记面）。
#[test]
fn 判定语料目录与登记面互为镜像() {
    let on_disk: BTreeSet<String> = drift_case_dirs().into_iter().collect();
    let registered: BTreeSet<String> = DRIFT_CASES
        .iter()
        .map(|expectation| expectation.case.to_owned())
        .collect();

    let unregistered: Vec<&String> = on_disk.difference(&registered).collect();
    assert!(
        unregistered.is_empty(),
        "新增判定 case 未登记：{unregistered:?}（须在 DRIFT_CASES 单点登记）"
    );
    let dangling: Vec<&String> = registered.difference(&on_disk).collect();
    assert!(dangling.is_empty(), "登记了不存在的 case：{dangling:?}");
    assert_eq!(registered.len(), 20, "判定语料 20 个 case（语料维度封闭）");
}

/// 边界（快照对拍 + 显式重写闸）：未置位 `DESKTOP_GOLDEN_REWRITE=1` 时只读比对
/// （字节零变化），置位时把归一化快照写盘且断言仍按登记面执行（快照不参与判定）。
#[test]
fn 判定语料快照对拍与显式重写闸() {
    let rewrite = std::env::var("DESKTOP_GOLDEN_REWRITE").ok().as_deref() == Some("1");
    for expectation in DRIFT_CASES {
        let (_stage, report) = run_drift_case(expectation);
        let actual = drift_snapshot(&report);
        let path = drift_expected_path(expectation);
        let label = format!("case {}（{}）", expectation.case, expectation.variant);

        if rewrite {
            fs::create_dir_all(path.parent().expect("快照目录")).expect("建快照目录失败");
            fs::write(&path, &actual).expect("写快照失败");
            // 重写轮同样按登记面复核（快照不参与判定）
            assert_eq!(
                report.status.as_str(),
                expectation.status,
                "{label}：重写轮仍按登记面断言"
            );
            continue;
        }

        let before = fs::read(&path).ok();
        let expected =
            read_expected_snapshot(&path).unwrap_or_else(|error| panic!("{label}：{error}"));
        let actual_value: serde_json::Value =
            serde_json::from_str(&actual).expect("实际快照应可解析");
        assert_eq!(
            actual_value, expected,
            "{label}：快照不符（差异须以 DESKTOP_GOLDEN_REWRITE=1 重写并 review diff）"
        );
        assert_eq!(
            fs::read(&path).ok(),
            before,
            "{label}：未置位重写开关时快照字节零变化"
        );
    }
}

/// 边界（golden 缺失 / 非法即红）：`read_expected_snapshot` 对缺失与非法 JSON
/// 均以明确文案失败——不静默新建 golden、不以空期望放过。
#[test]
fn golden缺失或非法即以明确文案失败() {
    let missing = std::env::temp_dir().join(format!(
        "archi-drift-golden-missing-{}.json",
        std::process::id()
    ));
    let _ = fs::remove_file(&missing);
    let error = read_expected_snapshot(&missing).expect_err("缺失即 Err");
    assert!(error.contains("缺失"), "缺失文案：{error}");
    assert!(
        error.contains("DESKTOP_GOLDEN_REWRITE=1"),
        "缺失文案须提示重写开关：{error}"
    );

    let broken = std::env::temp_dir().join(format!(
        "archi-drift-golden-broken-{}.json",
        std::process::id()
    ));
    fs::write(&broken, "{ not json").expect("写非法快照失败");
    let error = read_expected_snapshot(&broken).expect_err("非法 JSON 即 Err");
    assert!(error.contains("非法 JSON"), "非法文案：{error}");
    let _ = fs::remove_file(&broken);
}

/// 边界（AC-10）：同一语料的两次判定逐字段相同（除 `timestamp`）——判据面是位置无关的
/// 幂等快照，没有模式轴。
#[test]
fn 二次判定幂等() {
    let subject = DRIFT_CASES
        .iter()
        .find(|expectation| expectation.case == "two-modes-consistent")
        .expect("该 case 在册");

    let (_first_stage, first) = run_drift_case(subject);
    let (_second_stage, second) = run_drift_case(subject);

    let fields = |report: &ArchiDriftReport| {
        (
            report.status,
            entry_pairs(&report.errors),
            entry_pairs(&report.warnings),
            report.scan.scanned_files,
            report.model_hash.clone(),
        )
    };
    assert_eq!(fields(&first), fields(&second), "两次判定逐字段相同");
    assert!(
        !entry_pairs(&first.errors).is_empty() || !entry_pairs(&first.warnings).is_empty(),
        "该语料命中同一元素对（级别稳定）"
    );
}

/// 边界：每份已登记快照都含 `apiFindings` 键且 `version == 5`——旧金样未重写即在此点名
/// （不静默补默认值，与报告 `version` 兼容说明同口径）。
#[test]
#[allow(non_snake_case)]
fn 判定语料快照均含apiFindings键且版本为五() {
    for expectation in DRIFT_CASES {
        let path = drift_expected_path(expectation);
        let label = format!("case {}（{}）", expectation.case, expectation.variant);
        let snapshot =
            read_expected_snapshot(&path).unwrap_or_else(|error| panic!("{label}：{error}"));
        let object = snapshot.as_object().expect("快照为对象");
        assert!(
            object.contains_key("apiFindings"),
            "{label}：快照缺 `apiFindings` 键（旧金样未以 DESKTOP_GOLDEN_REWRITE=1 重写）"
        );
        assert_eq!(
            snapshot["version"],
            serde_json::json!(5),
            "{label}：快照 version 随 REPORT_VERSION = 5"
        );
        // 除 `api-class-missing` / `api-internal-def` 外恒空数组（这些语料均无契约判据）
        let expected_len = expectation.api_findings as usize;
        assert_eq!(
            snapshot["apiFindings"]
                .as_array()
                .unwrap_or_else(|| panic!("{label}：apiFindings 应为数组"))
                .len(),
            expected_len,
            "{label}：金样 apiFindings 条数与登记面一致"
        );
    }
}

/// 正向（AC-3 / AC-10）：非空 `apiFindings` 金样在案——`api-class-missing` 快照含一条
/// `apiMissing`（`category = contract`），`occurrences` 逐项且 `status` 为 `errors`
/// （error 档判据纳管进门禁）。签名比对已退役，class 成员 / 签名归编译器。
#[test]
#[allow(non_snake_case)]
fn 非空apiFindings金样在案() {
    let expectation = DRIFT_CASES
        .iter()
        .find(|expectation| expectation.case == "api-class-missing")
        .expect("api-class-missing 的 full 行在册");
    assert_eq!(expectation.api_findings, 1, "登记面：恰一条判据");

    let path = drift_expected_path(expectation);
    let snapshot = read_expected_snapshot(&path).expect("快照可读");
    let findings = snapshot["apiFindings"]
        .as_array()
        .expect("apiFindings 为数组");
    assert_eq!(findings.len(), 1, "金样恰一条判据：{findings:?}");

    let finding = &findings[0];
    assert_eq!(
        finding["kind"],
        serde_json::json!("apiUnfulfilled"),
        "kind 为「协议声明有、实现无」"
    );
    assert_eq!(
        finding["category"],
        serde_json::json!("contract"),
        "category = contract"
    );
    assert_eq!(
        finding["target"],
        serde_json::json!("build"),
        "target 点名未实现的 op"
    );
    assert!(
        finding["occurrences"]
            .as_array()
            .is_some_and(|occurrences| !occurrences.is_empty()),
        "occurrences 逐项在案：{finding:?}"
    );
    assert_eq!(
        finding["occurrences"][0]["file"].as_str(),
        Some("src/mod/mod.i.rs"),
        "金样 occurrence 指向协议文件（真相所在）：{finding:?}"
    );
    assert_eq!(
        finding["occurrences"][0]["specifier"].as_str(),
        Some("build"),
        "occurrence 点名该 op"
    );
    assert!(
        finding["occurrences"][0]["line"]
            .as_u64()
            .is_some_and(|line| line > 0),
        "协议文件有行号（`build` 的声明行）：{finding:?}"
    );
    assert_eq!(
        snapshot["status"],
        serde_json::json!("errors"),
        "error 档判据把 status 抬到 errors（passed == false）"
    );
}

/// 边界：既有金样重写面——全部快照的键集**逐字一致**（顶层恰 `version` + 十一个字段，
/// 含 `apiFindings`；`mode` / `base` / `observations` 三键随 `version = 4` 净删除），
/// 且 `version == 5`；`apiFindings` 的条数由登记面逐 case 约束。
#[test]
fn 既有金样重写面键集一致() {
    let expected_keys: BTreeSet<&str> = [
        "apiFindings",
        "change",
        "errors",
        "model",
        "modelHash",
        "root",
        "scan",
        "status",
        "suppressed",
        "timestamp",
        "version",
        "warnings",
    ]
    .into_iter()
    .collect();

    let mut files: Vec<PathBuf> = fs::read_dir(drift_corpus_root().join("expected"))
        .expect("读快照目录失败")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    assert_eq!(files.len(), 22, "快照总数 22（20 个 case，两 case 各双行）");

    for path in files {
        let label = path.file_name().unwrap_or_default().to_string_lossy();
        let snapshot =
            read_expected_snapshot(&path).unwrap_or_else(|error| panic!("{label}：{error}"));
        let object = snapshot.as_object().expect("快照为对象");
        let keys: BTreeSet<&str> = object.keys().map(String::as_str).collect();
        assert_eq!(
            keys, expected_keys,
            "{label}：顶层键集逐字一致（version + 十一字段）"
        );
        assert_eq!(
            snapshot["version"],
            serde_json::json!(5),
            "{label}：version = 5"
        );
        assert!(
            !path.to_string_lossy().is_empty(),
            "快照路径非空（文件事实）"
        );
    }
}

/// 边界（**AC-7 ④ / 唯一驱动面**）：十判据的正反例一律落在 `crates/core/archi/src/api/**`
/// 的 sidecar 用例内（直驱 `check::check`），**MUST NOT 另建 `tests/corpus/api/`**——
/// 该目录在全仓零存在；判定语料只承载报告面金样。
#[test]
fn 零第二套判据语料目录() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let sidecar_corpus = manifest.join("tests").join("corpus").join("api");
    assert!(
        !sidecar_corpus.exists(),
        "MUST NOT 另建 `tests/corpus/api/`（判据语料唯一驱动面是 sidecar 用例）：{}",
        sidecar_corpus.display()
    );

    // 六个 api/** sidecar 用例文件在案（schema / emit / render 面随退役删除）
    let api_dir = manifest.join("src").join("api");
    let mut sidecars: Vec<String> = Vec::new();
    collect_sidecars(&api_dir, &mut sidecars);
    sidecars.sort();
    assert_eq!(
        sidecars.len(),
        6,
        "`api/**` sidecar 用例恰 6 份（`check` / `mod` ×2 / `paths` / `extract::rust` / `extract::ts`）：{sidecars:?}"
    );
}

/// 递归收集 `*_test.rs`（`api/**` sidecar 用例面）。
fn collect_sidecars(dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_sidecars(&path, out);
            continue;
        }
        let Some(name) = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
        else {
            continue;
        };
        if name.ends_with("_test.rs") {
            out.push(name);
        }
    }
}

// ---------------------------------------------------------------------------
// 本变更：纳管口径的语料注释自洽与判据条数不变
// ---------------------------------------------------------------------------

/// 异常（AC-7 / R-2）：`api-class-missing/models/**` 的文件头注释与金样 `status`
/// 自洽——口径为「公共 class 缺实现 ⇒ `apiMissing` ⇒ error 档 ⇒ `status = errors`」；
/// 旧口径「签名不符」MUST NOT 残留；模型条目（元素 / 关系 / 元数据）逐字保留。
/// 每元素一份 toml 后，口径注释与元素条目分居 `App.toml` / `App/Mod.toml`——判据读
/// 整棵 `models/` 树的合并文本。
#[test]
fn 契约判据语料注释与金样自洽() {
    let models = drift_corpus_root().join("api-class-missing").join("models");
    let mut model_text = String::new();
    for relative in relative_files(&models) {
        if !relative.ends_with(".toml") {
            continue;
        }
        model_text.push_str(
            &fs::read_to_string(models.join(&relative))
                .unwrap_or_else(|_| panic!("语料模型 {relative} 可读")),
        );
    }

    assert!(
        model_text.contains("apiUnfulfilled"),
        "注释口径为「协议声明有、实现无」：\n{model_text}"
    );
    assert!(
        model_text.contains("errors"),
        "注释点名 errors：\n{model_text}"
    );
    assert!(
        model_text.contains("protocolUnlinked"),
        "注释点名 `protocolUnlinked` 零条（S1 接线 + S2 见证齐备）：\n{model_text}"
    );
    assert!(
        !model_text.contains("apiSignatureMismatch"),
        "退役判据（签名不符）MUST NOT 残留：\n{model_text}"
    );
    // 模型条目逐字保留（注释之外零改动）
    for entry in [
        "[element.\"App\"]",
        "[element.\"App.Mod\"]",
        "path = [\"./src/mod/\"]",
    ] {
        assert!(model_text.contains(entry), "模型条目在案：{entry}");
    }
}

/// 边界（AC-3 / AC-10）：`api-class-missing` 的判据条数与 `kind` / `category`——登记面
/// `api_findings == 1`、`status = errors`；金样逐字为 `apiMissing` / `contract`。
#[test]
fn api_class_missing判据条数与类别() {
    let expectation = DRIFT_CASES
        .iter()
        .find(|expectation| expectation.case == "api-class-missing")
        .expect("api-class-missing 的 full 行在册");
    assert_eq!(expectation.api_findings, 1, "登记面恰一条");
    assert_eq!(
        expectation.status, "errors",
        "登记面 status 为纳管口径（error 档）"
    );

    let snapshot = read_expected_snapshot(&drift_expected_path(expectation)).expect("快照可读");
    let findings = snapshot["apiFindings"].as_array().expect("数组");
    assert_eq!(findings.len(), 1, "快照只一条判据");
    assert_eq!(
        findings[0]["kind"],
        serde_json::json!("apiUnfulfilled"),
        "kind 为「协议声明有、实现无」"
    );
    assert_eq!(
        findings[0]["category"],
        serde_json::json!("contract"),
        "category = contract"
    );
}

// ---------------------------------------------------------------------------
// 本变更（AC-4）：`inline-suppressed` 摘除面与 `config-suppressed` 新形态
// ---------------------------------------------------------------------------

/// 修改（AC-4）：`inline-suppressed` 的语料目录与金样已整份摘除（登记面零该 case、
/// 目录不在盘、快照不在盘）；`config-suppressed` 的 `ignore[0]` 补 `checks`、金样
/// `version = 5`、`suppressed[]` 恰一条五键（成对锚点的 `element` 为 null）、
/// `warnings[]` 仍为空。
#[test]
fn 内联抑制语料摘除与配置抑制新形态() {
    let root = drift_corpus_root();
    assert!(
        !root.join("inline-suppressed").exists(),
        "`inline-suppressed` 语料目录已随内联下线摘除"
    );
    assert!(
        !root
            .join("expected")
            .join("inline-suppressed.full.json")
            .exists(),
        "`inline-suppressed.full.json` 金样已摘除"
    );
    assert!(
        DRIFT_CASES
            .iter()
            .all(|expectation| expectation.case != "inline-suppressed"),
        "DRIFT_CASES 登记面零该 case"
    );

    let config = fs::read_to_string(root.join("config-suppressed").join("config.json"))
        .expect("读取 config-suppressed 配置");
    assert!(
        config.contains("\"checks\"") && config.contains("undeclaredDependency"),
        "`ignore[0]` 补 `checks: [\"undeclaredDependency\"]`：{config}"
    );

    let text = fs::read_to_string(root.join("expected").join("config-suppressed.full.json"))
        .expect("读取 config-suppressed 金样");
    let snapshot: serde_json::Value = serde_json::from_str(&text).expect("金样应为合法 JSON");
    assert_eq!(
        snapshot["version"],
        serde_json::json!(5),
        "金样 version 随 REPORT_VERSION = 5"
    );
    assert_eq!(
        snapshot["warnings"],
        serde_json::json!([]),
        "warnings[] 仍为空（语义逐字等价）"
    );
    let suppressed = snapshot["suppressed"]
        .as_array()
        .expect("suppressed 为数组");
    assert_eq!(suppressed.len(), 1, "suppressed[] 恰一条");
    let entry = suppressed[0].as_object().expect("留痕条目为对象");
    let mut keys: Vec<&str> = entry.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec!["element", "from", "kind", "reason", "to"],
        "留痕五键形状（null 照出）"
    );
    assert_eq!(
        entry["kind"],
        serde_json::json!("undeclaredDependency"),
        "kind"
    );
    assert_eq!(
        entry["element"],
        serde_json::json!(null),
        "成对条目 element 为 null"
    );
    assert_eq!(entry["from"], serde_json::json!("App.Billing"), "from");
    assert_eq!(entry["to"], serde_json::json!("App.Auth"), "to");
    assert!(
        !entry["reason"].as_str().unwrap_or_default().is_empty(),
        "reason 非空"
    );
}
