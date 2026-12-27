//! `graph` 的单元测试：唯一建图点（`build` / `model`）、四类邻域查询（出边 /
//! 入边 / 直接子元素 / 顶层）、1-hop 组合，以及八类自实现结构诊断（文件身份错位 /
//! 出边归属错位 / 孤儿层级 / 成环 / 依赖祖先 / 未定义引用 / 入口越界 / 重复的根与入口）
//! 的一次列全、固定输出序与边界。
//!
//! 零 mock：`Model` / `Element` / `Relation` 结构体字面量直构（不经解析），
//! `petgraph` 真实 `DiGraph` + `tarjan_scc`（图算法即被测语义）。

use std::collections::BTreeMap;

use crate::dto::{DiagnosticKind, ElementKind};
use crate::model::{Element, Model, Relation};

use crate::graph::{subtree_rollup, subtree_slice, ModelGraph};

/// FQN 派生的模型文件路径（repo 相对 POSIX）：`<archi_models_rel_dir>/<段链去叶段>/<叶段>.toml`。
///
/// 夹具默认用**对位文件**（元素声明文件 == FQN 派生路径、出边住 `from` 自己的文件），
/// 故各组诊断断言不受文件身份判据干扰；错位形态由 `文件身份错位` 一组显式构造。
fn element_file(fqn: &str) -> String {
    let mut segments: Vec<&str> = fqn.split('.').collect();
    let leaf = segments.pop().unwrap_or(fqn);
    let mut path = foundation::layout::archi_models_rel_dir();
    for segment in segments {
        path.push('/');
        path.push_str(segment);
    }
    path.push('/');
    path.push_str(leaf);
    path.push_str(".toml");
    path
}

/// 元素构造器（缺省 `module` / 空集合；`file` 取 FQN 对位路径）。
fn element(fqn: &str) -> Element {
    Element {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        api: None,
        entry: None,
        path: Vec::new(),
        doc: None,
        summary: None,
        metadata: BTreeMap::new(),
        file: element_file(fqn),
        line: 1,
    }
}

/// 关系构造器（`file` 取 `from` 元素的对位文件、`line` 供诊断断言用）。
fn relation(from: &str, to: &str) -> Relation {
    Relation {
        from: from.to_owned(),
        to: to.to_owned(),
        description: None,
        apis: Vec::new(),
        types: Vec::new(),
        file: element_file(from),
        line: 20,
        span: None,
    }
}

/// 带说明的关系（`desc` 透传断言用）。
fn described(from: &str, to: &str, description: &str) -> Relation {
    Relation {
        description: Some(description.to_owned()),
        ..relation(from, to)
    }
}

/// 模型构造器：元素 FQN 清单 + 关系对清单。
fn model_of(fqns: &[&str], relations: &[(&str, &str)]) -> Model {
    Model {
        elements: fqns.iter().map(|fqn| element(fqn)).collect(),
        relations: relations
            .iter()
            .map(|(from, to)| relation(from, to))
            .collect(),
    }
}

/// 三元素两关系图（`App` / `App.Auth` / `App.Billing`）。
fn three_node_model() -> Model {
    model_of(
        &["App", "App.Auth", "App.Billing"],
        &[("App.Auth", "App"), ("App.Billing", "App")],
    )
}

// ---------------------------------------------------------------------------
// 正向：建图 / 模型只读 / 邻域
// ---------------------------------------------------------------------------

/// 正向：3 元素 2 关系的 `Model` → `model()` 逐字段等于入参（声明序保留）；
/// 节点数 = 元素数、边数 = 关系数（经邻接查询可观测）。
#[test]
fn 建图保留模型本体且邻接规模与入参一致() {
    let model = three_node_model();
    let graph = ModelGraph::build(model.clone());
    assert_eq!(
        graph.model(),
        &model,
        "model() 逐字段等于入参（声明序保留）"
    );

    let mut out_degree = 0;
    for fqn in ["App", "App.Auth", "App.Billing"] {
        out_degree += graph.depends_on(fqn).len();
        // 三个 FQN 皆可查（节点数 = 元素数 的可观测面）
        let _ = graph.children(fqn);
    }
    assert_eq!(out_degree, model.relations.len(), "边数 = 关系数");
    assert_eq!(
        graph.model().elements.len(),
        3,
        "节点数 = 元素数（无隐式节点）"
    );
}

/// 边界：空模型 → `model()` 为空、`children` / 邻域全空、`diagnostics()` 空；
/// 只声明一个顶层元素 → 元素表恰一项。
#[test]
fn 空模型与单顶层元素的空面() {
    let empty = ModelGraph::build(Model::empty());
    assert!(empty.model().elements.is_empty());
    assert!(empty.children("App").is_empty());
    assert!(empty.depends_on("App").is_empty());
    assert!(empty.depended_by("App").is_empty());
    assert!(empty.diagnostics().is_empty());

    let single = ModelGraph::build(model_of(&["App"], &[]));
    assert_eq!(single.model().elements.len(), 1, "单顶层元素恰一项");
    assert!(single.children("App").is_empty(), "无子元素");
    assert!(single.diagnostics().is_empty(), "单顶层零诊断");
}

/// 正向：出边 / 入边按 `(from, to)` 字典序、`description` 与声明一致；无出边 /
/// 无入边 → 空 `Vec`。
#[test]
fn 出边入边按from_to字典序且无邻接为空() {
    let model = Model {
        elements: vec![
            element("App"),
            element("App.Auth"),
            element("App.Billing"),
            element("App.Legacy"),
        ],
        relations: vec![
            described("App.Auth", "App.Legacy", "第三个声明"),
            described("App.Auth", "App", "第一个声明"),
            described("App.Billing", "App.Auth", "第二元素入边"),
        ],
    };
    let graph = ModelGraph::build(model);

    let out = graph.depends_on("App.Auth");
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].to, "App", "字典序：App 在 App.Legacy 之前");
    assert_eq!(out[0].description.as_deref(), Some("第一个声明"));
    assert_eq!(out[1].to, "App.Legacy");
    assert_eq!(out[1].description.as_deref(), Some("第三个声明"));

    let incoming = graph.depended_by("App.Auth");
    assert_eq!(incoming.len(), 1);
    assert_eq!(incoming[0].from, "App.Billing");
    assert_eq!(incoming[0].description.as_deref(), Some("第二元素入边"));

    assert!(graph.depends_on("App.Legacy").is_empty(), "无出边为空 Vec");
    assert!(
        graph.depended_by("App.Billing").is_empty(),
        "无入边为空 Vec（App.Billing 无入边；App / App.Legacy 各有入边，不适用）"
    );
    assert!(
        graph.depends_on("App.Unknown").is_empty(),
        "未知 FQN 为空 Vec"
    );
}

/// 正向：`children` 取**最长前缀一级**（非 TOML 嵌套）；`App.Auth` 子元素恰
/// `["App.Auth.Token"]`；`App` 子元素含 `App.Auth` 与 `App.Billing`（字典序）。
#[test]
fn children按fqn前缀一级且字典序() {
    let graph = ModelGraph::build(model_of(
        &[
            "App",
            "App.Auth",
            "App.Auth.Token",
            "App.Auth.Token.Sink",
            "App.Billing",
        ],
        &[],
    ));
    assert_eq!(
        graph.children("App.Auth"),
        vec!["App.Auth.Token"],
        "一级子元素（孙元素不入）"
    );
    assert_eq!(
        graph.children("App.Auth.Token"),
        vec!["App.Auth.Token.Sink"],
        "深链逐级下推"
    );
    assert_eq!(
        graph.children("App"),
        vec!["App.Auth", "App.Billing"],
        "App 子元素按字典序"
    );
}

/// 边界：`App.AuthLegacy` 不是 `App.Auth` 的子元素（按 `.` 边界切分，非字符串
/// 前缀）；未知 FQN / `""` / 超长 FQN → 空 `Vec`；无顶层元素时层级仍按前缀判定；
/// 500 子元素 → 全量返回有序。
#[test]
fn children前缀边界与无顶层元素与规模() {
    let graph = ModelGraph::build(model_of(
        &["App", "App.Auth", "App.AuthLegacy", "App.Auth.Token"],
        &[],
    ));
    assert_eq!(
        graph.children("App.Auth"),
        vec!["App.Auth.Token"],
        "App.AuthLegacy 是兄弟而非子元素（. 边界切分）"
    );
    assert_eq!(
        graph.children("App"),
        vec!["App.Auth", "App.AuthLegacy"],
        "两者同为 App 的子元素"
    );

    assert!(graph.children("App.Unknown").is_empty(), "未知 FQN 空");
    assert!(graph.children("").is_empty(), "空串空");
    let long = "A".repeat(1200);
    assert!(graph.children(&long).is_empty(), "超长 FQN 空且不 panic");

    // 无顶层元素：层级仍按最长前缀判定（父未声明亦不改判据）
    let nested = ModelGraph::build(model_of(&["App.Auth", "App.Auth.Token"], &[]));
    assert_eq!(
        nested.children("App"),
        vec!["App.Auth"],
        "无顶层元素时子元素仍按 `.` 边界一级切分"
    );

    // 500 子元素全量有序
    let mut fqns: Vec<String> = vec!["Root".to_owned()];
    for index in (0..500).rev() {
        fqns.push(format!("Root.Child{index:03}"));
    }
    let fqn_refs: Vec<&str> = fqns.iter().map(String::as_str).collect();
    let large = ModelGraph::build(model_of(&fqn_refs, &[]));
    let children = large.children("Root");
    assert_eq!(children.len(), 500, "500 子元素全量返回");
    let mut sorted = children.clone();
    sorted.sort_unstable();
    assert_eq!(children, sorted, "返回序为字典序");
}

/// 正向：`neighborhood` 三项与 `depends_on` / `depended_by` / `children` 逐一相等；
/// 非邻域元素不出现。
#[test]
fn neighborhood三项与单项查询一致() {
    let graph = ModelGraph::build(Model {
        elements: vec![
            element("App"),
            element("App.Auth"),
            element("App.Auth.Token"),
            element("App.Billing"),
            element("App.Other"),
        ],
        relations: vec![
            relation("App.Auth", "App.Billing"),
            relation("App.Other", "App.Auth"),
        ],
    });
    let neighborhood = graph.neighborhood("App.Auth");
    assert_eq!(
        neighborhood.depends_on,
        graph.depends_on("App.Auth"),
        "出边与单项查询逐一相等"
    );
    assert_eq!(
        neighborhood.depended_by,
        graph.depended_by("App.Auth"),
        "入边与单项查询逐一相等"
    );
    assert_eq!(
        neighborhood.children,
        graph.children("App.Auth"),
        "子元素与单项查询逐一相等"
    );
    let targets: Vec<&str> = neighborhood
        .depends_on
        .iter()
        .map(|relation| relation.to.as_str())
        .collect();
    assert_eq!(targets, vec!["App.Billing"], "非邻域元素不出现");
    assert_eq!(neighborhood.children, vec!["App.Auth.Token"]);
}

// ---------------------------------------------------------------------------
// 正向 / 异常：四类自实现结构诊断
// ---------------------------------------------------------------------------

/// 正向：四类诊断各一例——环 / 依赖祖先 / 未定义引用 / 孤儿层级（各带 `file` +
/// `line`），且孤儿层级不补建隐式祖先。
#[test]
fn 四类结构诊断逐类命中且不补建隐式祖先() {
    // 环：App.A → App.B → App.A（祖先 App 显式声明，避免与孤儿层级混判）
    let cycle_graph = ModelGraph::build(model_of(
        &["App", "App.A", "App.B"],
        &[("App.A", "App.B"), ("App.B", "App.A")],
    ));
    let cycle = cycle_graph.diagnostics();
    assert_eq!(cycle.len(), 1, "一个环一条诊断");
    assert_eq!(cycle[0].kind, DiagnosticKind::Cycle);
    assert!(
        cycle[0].message.contains("App.A -> App.B -> App.A"),
        "含环路径: {}",
        cycle[0].message
    );
    assert_eq!(
        cycle[0].file,
        element_file("App.A"),
        "位置取环上首元素声明文件"
    );
    assert_eq!(cycle[0].line, 1, "诊断位置取环上首元素声明位置");

    // 依赖祖先：App.Auth → App
    let ancestor_graph = ModelGraph::build(model_of(&["App", "App.Auth"], &[("App.Auth", "App")]));
    let ancestor = ancestor_graph.diagnostics();
    assert_eq!(ancestor.len(), 1);
    assert_eq!(ancestor[0].kind, DiagnosticKind::DependsOnAncestor);
    assert!(
        ancestor[0].message.contains("App.Auth") && ancestor[0].message.contains("App"),
        "指明元素与祖先: {}",
        ancestor[0].message
    );
    assert_eq!(ancestor[0].line, 20, "诊断位置取关系声明位置（from 键行）");

    // 未定义引用：App.Auth → App.Shared（未声明）
    let unknown_graph = ModelGraph::build(model_of(
        &["App", "App.Auth"],
        &[("App.Auth", "App.Shared")],
    ));
    let unknown = unknown_graph.diagnostics();
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].kind, DiagnosticKind::UnknownReference);
    assert!(
        unknown[0].message.contains("App.Auth") && unknown[0].message.contains("App.Shared"),
        "指明引用方与缺失目标: {}",
        unknown[0].message
    );

    // 孤儿层级：只声明 App.Auth.Token，且不补建 App / App.Auth
    let orphan_graph = ModelGraph::build(model_of(&["App.Auth.Token"], &[]));
    let orphan = orphan_graph.diagnostics();
    assert_eq!(orphan.len(), 1);
    assert_eq!(orphan[0].kind, DiagnosticKind::OrphanHierarchy);
    assert!(
        orphan[0].message.contains("App.Auth.Token"),
        "指明孤儿元素: {}",
        orphan[0].message
    );
    assert_eq!(
        orphan[0].file,
        element_file("App.Auth.Token"),
        "位置取该元素声明文件"
    );
    assert_eq!(orphan[0].line, 1, "位置指向该元素声明");
    assert!(
        orphan_graph.model().element("App").is_none(),
        "不补建隐式祖先（模型内不出现 App）"
    );
    assert!(
        orphan_graph.children("App").is_empty(),
        "不补建隐式子元素（children 不出现 App.Auth）"
    );
}

/// 异常：三错并存（环 + 未定义引用 + 孤儿）→ 三类同时在场、诊断数 == 坏点数
/// （不首个短路，AC-2）。
#[test]
fn 三类坏点同时在场不短路() {
    // A ↔ B 成环 + C 引用未声明的 Missing + `Orphan.Child` 祖先未声明
    let graph = ModelGraph::build(model_of(
        &["A", "B", "C", "Orphan.Child"],
        &[("A", "B"), ("B", "A"), ("C", "Missing")],
    ));
    let diagnostics = graph.diagnostics();
    let kinds: Vec<DiagnosticKind> = diagnostics.iter().map(|d| d.kind).collect();
    assert_eq!(kinds.len(), 3, "三类坏点各一条: {diagnostics:?}");
    assert!(kinds.contains(&DiagnosticKind::OrphanHierarchy));
    assert!(kinds.contains(&DiagnosticKind::Cycle));
    assert!(kinds.contains(&DiagnosticKind::UnknownReference));
    assert_eq!(diagnostics.len(), kinds.len(), "诊断数 == 坏点数（不短路）");
}

/// 异常：自环 → 一条 `cycle`（单点 SCC 落法）；双向 `A ↔ B` → 一条 `cycle`
/// （每组 SCC 一条，非每边一条）；两组独立环 → 恰 2 条。
#[test]
fn 环诊断按scc计_自环与双向与多组() {
    let self_loop = ModelGraph::build(model_of(&["App", "App.A"], &[("App.A", "App.A")]));
    let diagnostics = self_loop.diagnostics();
    assert_eq!(diagnostics.len(), 1, "自环一条诊断");
    assert_eq!(diagnostics[0].kind, DiagnosticKind::Cycle);

    let bidirectional = ModelGraph::build(model_of(
        &["App", "App.A", "App.B"],
        &[("App.A", "App.B"), ("App.B", "App.A")],
    ));
    assert_eq!(
        bidirectional.diagnostics().len(),
        1,
        "双向为一组 SCC，非每边一条"
    );

    let two_groups = ModelGraph::build(model_of(
        &["App", "App.A", "App.B", "App.C", "App.D"],
        &[
            ("App.A", "App.B"),
            ("App.B", "App.A"),
            ("App.C", "App.D"),
            ("App.D", "App.C"),
        ],
    ));
    let diagnostics = two_groups.diagnostics();
    assert_eq!(diagnostics.len(), 2, "两组独立环各一条");
    assert!(diagnostics.iter().all(|d| d.kind == DiagnosticKind::Cycle));
}

/// 异常：依赖祖先边界——跨两级命中；兄弟不命中；名字相近非祖先不命中；自指归
/// `cycle` 而非 `dependsOnAncestor`。
#[test]
fn 依赖祖先判据边界_跨级命中与兄弟与自指() {
    let cross = ModelGraph::build(model_of(
        &["App", "App.Auth", "App.Auth.Token"],
        &[("App.Auth.Token", "App")],
    ));
    let kinds: Vec<DiagnosticKind> = cross.diagnostics().iter().map(|d| d.kind).collect();
    assert!(
        kinds.contains(&DiagnosticKind::DependsOnAncestor),
        "跨两级依赖祖先命中: {kinds:?}"
    );

    let sibling = ModelGraph::build(model_of(
        &["App", "App.Auth", "App.Billing"],
        &[("App.Auth", "App.Billing")],
    ));
    assert!(sibling.diagnostics().is_empty(), "兄弟依赖不命中（非祖先）");

    let similar = ModelGraph::build(model_of(
        &["App", "App.Auth", "App.AuthX"],
        &[("App.Auth", "App.AuthX")],
    ));
    assert!(similar.diagnostics().is_empty(), "名字相近非祖先不命中");

    let self_reference =
        ModelGraph::build(model_of(&["App", "App.Auth"], &[("App.Auth", "App.Auth")]));
    let kinds: Vec<DiagnosticKind> = self_reference
        .diagnostics()
        .iter()
        .map(|d| d.kind)
        .collect();
    assert_eq!(
        kinds,
        vec![DiagnosticKind::Cycle],
        "自指归 cycle，不重复计祖先"
    );
}

/// 边界：`unknownReference` 两端——`to` 未声明与 `from` 未声明各一条，均不静默
/// 建节点；引用方 / 缺失目标均在 `message` 内。
#[test]
fn 未定义引用两端各一条且不静默建节点() {
    let missing_target = ModelGraph::build(model_of(
        &["App", "App.Auth"],
        &[("App.Auth", "App.Shared")],
    ));
    let diagnostics = missing_target.diagnostics();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].kind, DiagnosticKind::UnknownReference);
    assert!(diagnostics[0].message.contains("App.Shared"));
    assert!(
        missing_target.depended_by("App.Shared").is_empty(),
        "缺失目标不静默建节点（两端未齐的边不入图）"
    );
    assert_eq!(
        missing_target.model().elements.len(),
        2,
        "元素表仍只由已声明元素决定（缺失目标不建节点，既不增也不减）"
    );

    let missing_source =
        ModelGraph::build(model_of(&["App", "App.Auth"], &[("App.Ghost", "App.Auth")]));
    let diagnostics = missing_source.diagnostics();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].kind, DiagnosticKind::UnknownReference);
    assert!(
        diagnostics[0].message.contains("App.Ghost"),
        "点名缺失引用方: {}",
        diagnostics[0].message
    );
    assert!(
        missing_source.depended_by("App.Auth").is_empty(),
        "两端未齐的边不入图（入边为空）"
    );
}

/// 边界：clean 图零诊断——5 元素 4 关系的完整层级（无环 / 无祖先依赖 / 无未定义
/// 引用）/ 空模型 / 只声明 `App`。
#[test]
fn 健康图零诊断三形态() {
    let clean = ModelGraph::build(model_of(
        &[
            "App",
            "App.Auth",
            "App.Auth.Token",
            "App.Billing",
            "App.Billing.Invoice",
        ],
        &[
            // 兄弟 / 跨子树依赖：均不指向自身祖先，也不成环（DAG）
            ("App.Auth", "App.Billing"),
            ("App.Auth.Token", "App.Billing"),
            ("App.Billing.Invoice", "App.Auth.Token"),
            ("App.Billing.Invoice", "App.Auth"),
        ],
    ));
    assert!(
        clean.diagnostics().is_empty(),
        "健康图零诊断: {:?}",
        clean.diagnostics()
    );

    assert!(ModelGraph::build(Model::empty()).diagnostics().is_empty());
    assert!(ModelGraph::build(model_of(&["App"], &[]))
        .diagnostics()
        .is_empty());
}

/// 边界：规模面——500 节点链（无环）→ 零诊断；500 节点成环 → 一条 `cycle` 且
/// `message` 含环上 FQN 序列（超长消息不 panic）。
#[test]
fn 规模面五百节点链与五百节点环() {
    let chain_fqns: Vec<String> = (0..500).map(|index| format!("Node{index:03}")).collect();
    let chain_refs: Vec<&str> = chain_fqns.iter().map(String::as_str).collect();
    let mut chain_relations: Vec<(&str, &str)> = Vec::new();
    for index in 0..499 {
        chain_relations.push((chain_refs[index], chain_refs[index + 1]));
    }
    let chain = ModelGraph::build(model_of(&chain_refs, &chain_relations));
    assert!(chain.diagnostics().is_empty(), "链无环即零诊断");

    let mut ring_relations: Vec<(&str, &str)> = Vec::new();
    for index in 0..500 {
        ring_relations.push((chain_refs[index], chain_refs[(index + 1) % 500]));
    }
    let ring = ModelGraph::build(model_of(&chain_refs, &ring_relations));
    let diagnostics = ring.diagnostics();
    assert_eq!(diagnostics.len(), 1, "一个大环只一条诊断");
    assert_eq!(diagnostics[0].kind, DiagnosticKind::Cycle);
    assert!(
        diagnostics[0].message.contains("Node000") && diagnostics[0].message.contains("Node499"),
        "超长消息含环上 FQN 序列（不 panic）"
    );
    assert!(diagnostics[0].message.len() > 1000, "消息确实很长");
}

/// 边界：`str` 面——FQN 含 emoji / 全中文 / 超长（>1000 chars）→ 诊断消息逐字含
/// 该 FQN，不 panic。
#[test]
fn 特殊字符fqn在诊断消息中逐字保留() {
    let long = format!("Root.{}", "X".repeat(1100));
    let cases = ["App.🚀Auth", "应用.认证", long.as_str()];
    for fqn in cases {
        let orphan = ModelGraph::build(model_of(&[fqn], &[]));
        let diagnostics = orphan.diagnostics();
        assert_eq!(diagnostics.len(), 1, "{fqn:?} 应报孤儿层级");
        assert_eq!(diagnostics[0].kind, DiagnosticKind::OrphanHierarchy);
        assert!(
            diagnostics[0].message.contains(fqn),
            "消息逐字含 FQN（不 panic）: {}",
            diagnostics[0].message
        );
    }

    // 环路径中的 emoji FQN 亦逐字
    let graph = ModelGraph::build(model_of(
        &["App", "App.🚀A", "App.🚀B"],
        &[("App.🚀A", "App.🚀B"), ("App.🚀B", "App.🚀A")],
    ));
    let diagnostics = graph.diagnostics();
    assert_eq!(diagnostics.len(), 1);
    assert!(
        diagnostics[0].message.contains("App.🚀A"),
        "环路径逐字: {}",
        diagnostics[0].message
    );
}

/// 边界（`entry` 形态面零敏感）：仅当 `entry` 形态非法（[`paths::checked_root`] 为
/// `None`）时结构诊断集合逐值相同——形态面违例归检查期的 `apiEntryMissing`，装载期
/// 不为「值写错了」停摆；形态合法而落位越界则由 `outsidePath` 承担（见下节）。
#[test]
fn 结构诊断面对entry形态非法零敏感() {
    let render = |entry: Option<&str>| {
        let model = Model {
            elements: vec![
                element("App"),
                placed("App.Auth", &["src/auth/"], entry, "01-core.toml", 1),
            ],
            relations: Vec::new(),
        };
        ModelGraph::build(model).diagnostics()
    };

    let plain = render(None);
    assert!(plain.is_empty(), "健康模型零诊断：{plain:?}");
    for entry in ["/abs/x.rs", "", "../x.rs", "C:/x.rs", "~/x.rs"] {
        assert_eq!(
            render(Some(entry)),
            plain,
            "形态非法的 `entry` 值 {entry:?} 不进结构诊断（违反判据归 `apiFindings`）"
        );
    }
    // 形态合法且落在 `path` 覆盖范围内 → 同样零诊断
    assert_eq!(
        render(Some("src/auth/token.rs")),
        plain,
        "合法落位的 `entry` 不进结构诊断"
    );
}

// ---------------------------------------------------------------------------
// 正向 / 边界：入口越界（I4，装载期停摆）
// ---------------------------------------------------------------------------

/// 元素构造器（带 `path` / `entry` 与声明行）——入口与落位用例的直接夹具。
///
/// `file` 入参保留为调用点可读的备注（历史夹具传短文件名），实际 `file` 一律取 FQN
/// 对位路径：文件身份判据（`misfiledElement`）由「文件身份错位」一组显式构造，本文件
/// 其余各组只测各自判据、不受身份噪声干扰。
fn placed(fqn: &str, path: &[&str], entry: Option<&str>, _file: &str, line: u32) -> Element {
    let mut built = element(fqn);
    built.path = path.iter().map(|path| (*path).to_owned()).collect();
    built.entry = entry.map(str::to_owned);
    built.line = line;
    built
}

/// 模型构造器：自动补齐**祖先声明**（`App.Auth` ⇒ 补 `App`，与装载期
/// `declare_ancestors` 同形），使夹具只表达被测判据、不额外诱发孤儿层级诊断。
fn model_of_elements(elements: Vec<Element>) -> Model {
    let mut declared: Vec<Element> = Vec::new();
    for candidate in &elements {
        let segments: Vec<&str> = candidate.fqn.split('.').collect();
        for depth in 1..segments.len() {
            let ancestor = segments[..depth].join(".");
            if declared.iter().any(|existing| existing.fqn == ancestor) {
                continue;
            }
            declared.push(element(&ancestor));
        }
        if !declared
            .iter()
            .any(|existing| existing.fqn == candidate.fqn)
        {
            declared.push(candidate.clone());
        }
    }
    Model {
        elements: declared,
        relations: Vec::new(),
    }
}

/// 正向：`path = ["crates/x/"]` + `entry` 落在 `crates/y/` 之下 ⇒ 恰 1 条
/// `outsidePath`，`message` 同时点名 FQN、入口值与 `path` 集合。
#[test]
fn 入口越界点名元素入口与path集合() {
    let graph = ModelGraph::build(model_of_elements(vec![placed(
        "Backend.Core.Archi",
        &["crates/x/"],
        Some("crates/y/src/lib.rs"),
        "03-backend-infra.toml",
        42,
    )]));
    let diagnostics = graph.diagnostics();
    assert_eq!(diagnostics.len(), 1, "一处越界一条诊断：{diagnostics:?}");
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic.kind, DiagnosticKind::OutsidePath);
    for needle in ["Backend.Core.Archi", "crates/y/src/lib.rs", "crates/x/"] {
        assert!(
            diagnostic.message.contains(needle),
            "message 应点名 {needle:?}: {}",
            diagnostic.message
        );
    }
    assert_eq!(
        diagnostic.file,
        element_file("Backend.Core.Archi"),
        "位置取元素声明处"
    );
    assert_eq!(diagnostic.line, 42);
}

/// 正向：文件型 `path` 只判全等——同目录的兄弟文件不构成「在范围内」。
#[test]
fn 入口越界文件型根只判全等() {
    let graph = ModelGraph::build(model_of_elements(vec![placed(
        "App.Token",
        &["a/lib.rs"],
        Some("a/other.rs"),
        "01-core.toml",
        7,
    )]));
    let diagnostics = graph.diagnostics();
    assert_eq!(diagnostics.len(), 1, "同目录他文件仍越界：{diagnostics:?}");
    assert_eq!(diagnostics[0].kind, DiagnosticKind::OutsidePath);
}

/// 边界：三态跳过——`entry` 省略 / `entry = "none"` / 形态非法（`checked_root` 为
/// `None`）⇒ 零条。
///
/// 空 `path`（D-11）：`entry` / `api` 的落位判据以 `path` 非空为前置——`path` 空时元素
/// 不持有覆盖范围、无「声明在范围内」的矛盾可判 ⇒ 零 `OutsidePath`（装载放行，归漂移
/// 面 `noPath` / `apiWithoutPath` warn）。
#[test]
fn 入口越界跳过无入口与非法形态三类() {
    for entry in [None, Some("none"), Some("../x.rs")] {
        let graph = ModelGraph::build(model_of_elements(vec![placed(
            "App.Auth",
            &["src/auth/"],
            entry,
            "01-core.toml",
            3,
        )]));
        assert!(
            graph.diagnostics().is_empty(),
            "无入口 / 非法形态 {entry:?} 不产越界诊断：{:?}",
            graph.diagnostics()
        );
    }

    let bare_entry = ModelGraph::build(model_of_elements(vec![placed(
        "App.Bare",
        &[],
        Some("src/lib.rs"),
        "01-core.toml",
        4,
    )]));
    assert!(
        bare_entry.diagnostics().is_empty(),
        "空 `path` + `entry` ⇒ 零 `OutsidePath`（装载放行）：{:?}",
        bare_entry.diagnostics()
    );

    let mut bare_api_element = placed("App.BareApi", &[], None, "01-core.toml", 5);
    bare_api_element.api = Some("src/lib.i.rs".to_owned());
    let bare_api = ModelGraph::build(model_of_elements(vec![bare_api_element]));
    assert!(
        bare_api.diagnostics().is_empty(),
        "空 `path` + 显式 `api` ⇒ 零 `OutsidePath`（装载放行）：{:?}",
        bare_api.diagnostics()
    );
}

/// 边界：合法形态两路——`entry` 与文件型 `path` 逐字相等；两种写法（`./a/lib.rs` /
/// `a\lib.rs`）经归一后相等。
#[test]
fn 入口越界全等与归一写法均合法() {
    let equal = ModelGraph::build(model_of_elements(vec![placed(
        "App.Token",
        &["a/lib.rs"],
        Some("a/lib.rs"),
        "01-core.toml",
        1,
    )]));
    assert!(equal.diagnostics().is_empty(), "文件型根全等即合法");

    let normalized = ModelGraph::build(model_of_elements(vec![placed(
        "App.Token",
        &["./a/lib.rs"],
        Some("a\\lib.rs"),
        "01-core.toml",
        1,
    )]));
    assert!(
        normalized.diagnostics().is_empty(),
        "归一后全等即合法：{:?}",
        normalized.diagnostics()
    );
}

/// 边界：多 `path` 元素任一条覆盖即合法（落在第 2 条之内）。
#[test]
fn 入口越界多path任一条覆盖即合法() {
    let covered = ModelGraph::build(model_of_elements(vec![placed(
        "App.Multi",
        &["a/", "b/"],
        Some("b/x.rs"),
        "01-core.toml",
        1,
    )]));
    assert!(
        covered.diagnostics().is_empty(),
        "第 2 条 path 覆盖即合法：{:?}",
        covered.diagnostics()
    );

    let outside = ModelGraph::build(model_of_elements(vec![placed(
        "App.Multi",
        &["a/", "b/"],
        Some("c/x.rs"),
        "01-core.toml",
        1,
    )]));
    let diagnostics = outside.diagnostics();
    assert_eq!(diagnostics.len(), 1);
    assert!(
        diagnostics[0].message.contains("`a/`") && diagnostics[0].message.contains("`b/`"),
        "message 列出全部 path 条目: {}",
        diagnostics[0].message
    );
}

// ---------------------------------------------------------------------------
// 正向 / 异常 / 边界：重复的根与重复的入口（I7 / I8，同一个 `duplicatePath` 词）
// ---------------------------------------------------------------------------

/// 正向：两元素同归一 `path` ⇒ 恰 1 条 `duplicatePath`，message 含「重复的根」+ 双方
/// FQN + 归一路径。
#[test]
fn 重复的根点名双方fqn与归一路径() {
    let graph = ModelGraph::build(model_of_elements(vec![
        placed("App.Auth", &["crates/x/"], None, "01-core.toml", 1),
        placed("App.Billing", &["crates\\x"], None, "01-core.toml", 5),
    ]));
    let diagnostics = graph.diagnostics();
    assert_eq!(diagnostics.len(), 1, "同根一条：{diagnostics:?}");
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic.kind, DiagnosticKind::DuplicatePath);
    assert!(
        diagnostic.message.contains("重复的根"),
        "message 以「重复的根：」起首: {}",
        diagnostic.message
    );
    for needle in ["App.Auth", "App.Billing", "crates/x"] {
        assert!(
            diagnostic.message.contains(needle),
            "message 应点名 {needle:?}: {}",
            diagnostic.message
        );
    }
}

/// 正向：两元素同 `entry` 值 ⇒ 「重复的入口」一条 + 由 `entry` 派生出的协议地址撞车一条
/// （同一 `duplicatePath` 词，message 分指对象）。
#[test]
fn 重复的入口点名双方fqn与入口值() {
    let graph = ModelGraph::build(model_of_elements(vec![
        placed(
            "App.Auth",
            &["shared/"],
            Some("shared/src/lib.rs"),
            "01-core.toml",
            1,
        ),
        placed(
            "App.Billing",
            &["shared/src/"],
            Some("./shared/src/lib.rs"),
            "01-core.toml",
            9,
        ),
    ]));
    let diagnostics = graph.diagnostics();
    assert_eq!(
        diagnostics.len(),
        2,
        "同入口 + 派生协议地址撞车各一条：{diagnostics:?}"
    );
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.message.contains("重复的入口"))
        .unwrap_or_else(|| panic!("应有一条「重复的入口」：{diagnostics:?}"));
    assert_eq!(diagnostic.kind, DiagnosticKind::DuplicatePath);
    for needle in ["App.Auth", "App.Billing", "shared/src/lib.rs"] {
        assert!(
            diagnostic.message.contains(needle),
            "message 应点名 {needle:?}: {}",
            diagnostic.message
        );
    }
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("重复的协议地址")),
        "同入口 ⇒ 派生协议地址同值，另有一条协议地址句：{diagnostics:?}"
    );
}

/// 异常（组合）：同根 **且** 同入口 ⇒ 3 条——「重复的根」「重复的入口」「重复的协议地址」
/// 各一条。三者 `kind` 相同，只有 message 片段可区分（MUST NOT 按 `kind` 猜对象）。
#[test]
fn 同根且同入口两条消息分指对象() {
    let graph = ModelGraph::build(model_of_elements(vec![
        placed(
            "App.Auth",
            &["dup/"],
            Some("dup/src/lib.rs"),
            "01-core.toml",
            1,
        ),
        placed(
            "App.Billing",
            &["dup/"],
            Some("dup/src/lib.rs"),
            "01-core.toml",
            2,
        ),
    ]));
    let diagnostics = graph.diagnostics();
    assert_eq!(diagnostics.len(), 3, "三个对象各一条：{diagnostics:?}");
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.kind == DiagnosticKind::DuplicatePath),
        "三对象同词"
    );
    for needle in ["重复的根", "重复的入口", "重复的协议地址"] {
        assert_eq!(
            diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.message.contains(needle))
                .count(),
            1,
            "恰一条「{needle}」：{diagnostics:?}"
        );
    }
}

/// 边界：三方共根 / 三方同入口 ⇒ 各 1 条（按冲突值一条，不按对端展开），message 承载
/// 全部 FQN。
#[test]
fn 重复判据按冲突值一条不按对展开() {
    let roots = ModelGraph::build(model_of_elements(vec![
        placed("App.A", &["same/"], None, "01-core.toml", 1),
        placed("App.B", &["same/"], None, "01-core.toml", 2),
        placed("App.C", &["same/"], None, "01-core.toml", 3),
    ]));
    let diagnostics = roots.diagnostics();
    assert_eq!(diagnostics.len(), 1, "三方共根一条：{diagnostics:?}");
    for fqn in ["App.A", "App.B", "App.C"] {
        assert!(
            diagnostics[0].message.contains(fqn),
            "message 承载全部 FQN（缺 {fqn}）: {}",
            diagnostics[0].message
        );
    }

    let entries = ModelGraph::build(model_of_elements(vec![
        placed("App.A", &["s/"], Some("s/src/lib.rs"), "01-core.toml", 1),
        placed(
            "App.B",
            &["s/src/"],
            Some("s/src/lib.rs"),
            "01-core.toml",
            2,
        ),
        placed(
            "App.C",
            &["s/src/lib.rs"],
            Some("s/src/lib.rs"),
            "01-core.toml",
            3,
        ),
    ]));
    let diagnostics = entries.diagnostics();
    assert_eq!(
        diagnostics.len(),
        2,
        "三方同入口一条 + 派生协议地址撞车一条：{diagnostics:?}"
    );
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message.contains("重复的入口")));
    assert_eq!(
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.message.contains("重复的协议地址"))
            .count(),
        1,
        "协议地址按冲突值一条（三方不展开）"
    );
    for fqn in ["App.A", "App.B", "App.C"] {
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains(fqn)),
            "message 承载全部 FQN（缺 {fqn}）"
        );
    }
}

/// 边界：确定序——多冲突按归一路径 / 入口值字典序出线；`file` / `line` 取冲突组内
/// **字典序首个 FQN** 的声明位置（不随书写序）。
#[test]
fn 重复判据确定序与声明位置取组内首个fqn() {
    let graph = ModelGraph::build(model_of_elements(vec![
        // 书写序：Zeta 在前、Alpha 在后（字典序相反）
        placed("App.Zeta", &["zzz/"], None, "beta.toml", 90),
        placed("App.Alpha", &["zzz/"], None, "alpha.toml", 10),
        placed("App.Mid", &["aaa/"], None, "mid.toml", 50),
        placed("App.Mid2", &["aaa/"], None, "mid.toml", 60),
    ]));
    let diagnostics = graph.diagnostics();
    assert_eq!(diagnostics.len(), 2, "两处冲突各一条：{diagnostics:?}");
    assert!(
        diagnostics[0].message.contains("`aaa`"),
        "按归一根字典序出线（aaa 在前）: {}",
        diagnostics[0].message
    );
    assert!(
        diagnostics[1].message.contains("`zzz`"),
        "zzz 在后: {}",
        diagnostics[1].message
    );
    assert_eq!(
        diagnostics[0].file,
        element_file("App.Mid"),
        "位置取组内字典序首个 FQN"
    );
    assert_eq!(diagnostics[0].line, 50);
    assert_eq!(
        diagnostics[1].file,
        element_file("App.Alpha"),
        "位置取 App.Alpha（字典序首个）而非书写在前的 App.Zeta"
    );
    assert_eq!(diagnostics[1].line, 10);
}

/// 边界：静默形态——同元素重复声明同一条 `path` ⇒ 0 条；`entry = "none"` / 省略两形态
/// 不参与入口冲突；两侧都是 `"none"` 或一侧形态非法 ⇒ 0 条。
#[test]
fn 重复判据静默形态逐条不报() {
    let repeated = ModelGraph::build(model_of_elements(vec![placed(
        "App.Only",
        &["x/", "./x/", "x\\"],
        None,
        "01-core.toml",
        1,
    )]));
    assert!(
        repeated.diagnostics().is_empty(),
        "同元素三写法同一条 path 不报：{:?}",
        repeated.diagnostics()
    );

    let none_entries = ModelGraph::build(model_of_elements(vec![
        placed("App.A", &["a/"], Some("none"), "01-core.toml", 1),
        placed("App.B", &["b/"], Some("none"), "01-core.toml", 2),
        placed("App.C", &["c/"], None, "01-core.toml", 3),
    ]));
    assert!(
        none_entries.diagnostics().is_empty(),
        "`\"none\"` 与省略不参与入口冲突：{:?}",
        none_entries.diagnostics()
    );

    let illegal = ModelGraph::build(model_of_elements(vec![
        placed("App.A", &["a/"], Some("x"), "01-core.toml", 1),
        placed("App.B", &["b/"], Some("x"), "01-core.toml", 2),
    ]));
    assert_eq!(
        illegal
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.message.contains("重复的入口"))
            .count(),
        0,
        "形态非法的同值入口不参与冲突：{:?}",
        illegal.diagnostics()
    );
}

/// 正向（六类一次列全）：六类坏点共存 ⇒ 8 条（末三类共用 `duplicatePath` 词、各一条），
/// 序固定（末尾三条恒为 `outsidePath` / `duplicatePath`），不短路。
#[test]
fn 六类结构诊断一次列全且序固定() {
    let model = Model {
        elements: vec![
            // ① 孤儿层级：`Orphan` 未声明
            placed("Orphan.Child", &["a/"], None, "01-core.toml", 1),
            // ② 成环：Ring1 ↔ Ring2
            placed("Ring1", &["b/"], None, "01-core.toml", 2),
            placed("Ring2", &["c/"], None, "01-core.toml", 3),
            // ③ 依赖祖先：Anc.Leaf → Anc
            placed("Anc", &["d/"], None, "01-core.toml", 4),
            placed("Anc.Leaf", &["e/"], None, "01-core.toml", 5),
            // ④ 未定义引用：Ghoster → Missing
            placed("Ghoster", &["f/"], None, "01-core.toml", 6),
            // ⑤ 入口越界：path 在 x/，入口在 y/
            placed(
                "Ranged",
                &["crates/x/"],
                Some("crates/y/src/lib.rs"),
                "01-core.toml",
                7,
            ),
            // ⑥ 重复的根：Dup1 / Dup2 同根（各自入口也落在该根内，不另产越界）
            placed("Dup1", &["dup/"], Some("dup/src/lib.rs"), "01-core.toml", 8),
            placed("Dup2", &["dup/"], Some("dup/src/lib.rs"), "01-core.toml", 9),
        ],
        relations: vec![
            relation("Ring1", "Ring2"),
            relation("Ring2", "Ring1"),
            relation("Anc.Leaf", "Anc"),
            relation("Ghoster", "Missing"),
        ],
    };
    let diagnostics = ModelGraph::build(model).diagnostics();
    let kinds: Vec<DiagnosticKind> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.kind)
        .collect();
    assert_eq!(
        kinds,
        vec![
            DiagnosticKind::OrphanHierarchy,
            DiagnosticKind::Cycle,
            DiagnosticKind::DependsOnAncestor,
            DiagnosticKind::UnknownReference,
            DiagnosticKind::OutsidePath,
            DiagnosticKind::DuplicatePath,
            DiagnosticKind::DuplicatePath,
            DiagnosticKind::DuplicatePath,
        ],
        "六类一次列全且序固定（重复判据三对象各一条）：{diagnostics:?}"
    );
    assert!(
        diagnostics[4].message.contains("`entry`"),
        "倒数第四类为入口越界（message 点名 `entry`）"
    );
    assert!(
        diagnostics[5].message.contains("重复的根")
            && diagnostics[6].message.contains("重复的入口")
            && diagnostics[7].message.contains("重复的协议地址"),
        "末三类为重复的根 / 重复的入口 / 重复的协议地址"
    );
}

/// 异常（源码锚）：判据全部经 `api::paths` 的单点原语——本图零自写 `\` 归一、零自写尾
/// `/` 剥离、零前缀比较字面；词表副本亦零（`DiagnosticKind::ALL` 只在 `dto.rs`）。
#[test]
fn 结构诊断判据全部经paths原语() {
    let source = include_str!("graph.rs");
    for forbidden in ["replace('\\\\', \"/\")", "trim_end_matches('/')"] {
        assert!(
            !source.contains(forbidden),
            "graph.rs 不得自写判据片段 {forbidden:?}"
        );
    }
    for required in [
        "paths::within_path",
        "paths::duplicate_root",
        "paths::duplicate_entry",
        "paths::checked_root",
        "paths::ENTRY_NONE",
    ] {
        assert!(source.contains(required), "graph.rs 应经 {required} 取判据");
    }
    let dto = include_str!("dto.rs");
    assert!(
        dto.contains("pub const ALL: [DiagnosticKind; 14]"),
        "词表长度单一持有者仍是 dto.rs"
    );
}

// ---------------------------------------------------------------------------
// 邻域原语：`subtree_slice` / `subtree_rollup`（整棵子树口径的唯一实现）
// ---------------------------------------------------------------------------

/// 带清单与说明的关系（组内并集 / 拼接断言用）。
fn typed(
    from: &str,
    to: &str,
    description: Option<&str>,
    apis: &[&str],
    types: &[&str],
) -> Relation {
    Relation {
        description: description.map(str::to_owned),
        apis: apis.iter().map(|name| (*name).to_owned()).collect(),
        types: types.iter().map(|name| (*name).to_owned()).collect(),
        ..relation(from, to)
    }
}

/// 元素清单 + 关系字面量的模型构造器。
fn model_with(fqns: &[&str], relations: Vec<Relation>) -> Model {
    Model {
        elements: fqns.iter().map(|fqn| element(fqn)).collect(),
        relations,
    }
}

/// 关系桶 → `(from, to)` 对清单（分桶断言用）。
fn pairs(bucket: &[&Relation]) -> Vec<(String, String)> {
    bucket
        .iter()
        .map(|edge| (edge.from.clone(), edge.to.clone()))
        .collect()
}

/// 汇总组的可对拍三元组（`target` / `apis` / `types`）。
fn rollup_shape(groups: &[crate::graph::RollupGroup]) -> Vec<(String, Vec<String>, Vec<String>)> {
    groups
        .iter()
        .map(|group| {
            (
                group.target.clone(),
                group.apis.clone(),
                group.types.clone(),
            )
        })
        .collect()
}

/// 正向：T = focus ∪ 严格 `fqn.` 前缀后代——`App.Auth` 不命中同前缀兄弟 `App.AuthX`、也不命中
/// 祖先 `App`；`tree` 去重且 FQN 字典序。
#[test]
fn subtree_slice子树判定只收自身与严格前缀后代() {
    let model = model_of(
        &[
            "App",
            "App.Auth",
            "App.Auth.Token",
            "App.AuthX",
            "App.Billing",
        ],
        &[],
    );
    let slice = subtree_slice(&model, "App.Auth");
    assert_eq!(
        slice.tree,
        vec!["App.Auth", "App.Auth.Token"],
        "T = 自身 ∪ `App.Auth.` 前缀后代"
    );
    assert_eq!(slice.members, slice.tree, "无跨界边时 members 与 tree 相等");
    assert!(
        slice.internal.is_empty() && slice.incoming.is_empty() && slice.outgoing.is_empty(),
        "无关系时三桶皆空"
    );

    let sibling = subtree_slice(&model, "App.AuthX");
    assert_eq!(
        sibling.tree,
        vec!["App.AuthX"],
        "同前缀兄弟不互相命中（严格 `fqn.` 前缀）"
    );

    let top = subtree_slice(&model, "App");
    assert_eq!(
        top.tree,
        vec![
            "App",
            "App.Auth",
            "App.Auth.Token",
            "App.AuthX",
            "App.Billing"
        ],
        "顶层焦点吃掉整棵 `App.*`"
    );

    let leaf = subtree_slice(&model, "App.Auth.Token");
    assert_eq!(leaf.tree, vec!["App.Auth.Token"], "叶焦点 T 只有自身");
}

/// 正向：三桶只收触及 T 的叶子边（`(false, false)` 不入），各桶按 `(from, to)` 字典序；
/// `members` = T ∪ 跨界端点（去重 + FQN 字典序）。
#[test]
fn subtree_slice三桶分桶与成员跨界端点() {
    let model = model_with(
        &[
            "App",
            "App.Auth",
            "App.Auth.Token",
            "App.Billing",
            "App.Zed",
            "Other",
        ],
        vec![
            relation("Other", "App.Zed"),
            relation("App.Auth.Token", "App.Billing"),
            relation("App.Auth", "App.Billing"),
            relation("App.Billing", "App.Auth.Token"),
            relation("App", "App.Auth"),
            relation("App.Auth", "App.Auth.Token"),
        ],
    );
    let slice = subtree_slice(&model, "App.Auth");

    assert_eq!(
        pairs(&slice.internal),
        vec![("App.Auth".to_owned(), "App.Auth.Token".to_owned())],
        "internal = 两端皆在 T"
    );
    assert_eq!(
        pairs(&slice.incoming),
        vec![
            ("App".to_owned(), "App.Auth".to_owned()),
            ("App.Billing".to_owned(), "App.Auth.Token".to_owned()),
        ],
        "incoming 只收 T 外 → T 内且按 (from, to) 字典序"
    );
    assert_eq!(
        pairs(&slice.outgoing),
        vec![
            ("App.Auth".to_owned(), "App.Billing".to_owned()),
            ("App.Auth.Token".to_owned(), "App.Billing".to_owned()),
        ],
        "outgoing 只收 T 内 → T 外且按 (from, to) 字典序"
    );
    assert_eq!(
        slice.internal.len() + slice.incoming.len() + slice.outgoing.len(),
        5,
        "未触及 T 的边（Other -> App.Zed）不入任何一桶"
    );
    assert_eq!(
        slice.members,
        vec!["App", "App.Auth", "App.Auth.Token", "App.Billing"],
        "members = T ∪ 跨界端点（FQN 字典序去重）"
    );
    assert!(
        !slice.members.contains(&"Other") && !slice.members.contains(&"App.Zed"),
        "非跨界端点不入 members"
    );
}

/// 边界：空模型 / 焦点缺席 / 单元素模型三形态；同一输入两次调用逐字段相等。
#[test]
fn subtree_slice空模型与单元素边界与确定性() {
    let empty_model = Model::empty();
    let empty = subtree_slice(&empty_model, "App");
    assert!(
        empty.tree.is_empty()
            && empty.members.is_empty()
            && empty.internal.is_empty()
            && empty.incoming.is_empty()
            && empty.outgoing.is_empty(),
        "空模型：T / members / 三桶全空"
    );

    let absent = subtree_slice(&empty_model, "");
    assert!(absent.tree.is_empty(), "空 FQN 不构造出任何成员");

    let single = model_with(&["App.Auth"], vec![relation("App.Auth", "App.Billing")]);
    let slice = subtree_slice(&single, "App.Auth");
    assert_eq!(slice.tree, vec!["App.Auth"], "单元素模型 T 恰一项");
    assert_eq!(
        slice.members,
        vec!["App.Auth", "App.Billing"],
        "跨界端点进 members（即便它未声明）"
    );
    assert_eq!(slice.outgoing.len(), 1);

    let model = model_with(
        &["App", "App.Auth", "App.Billing"],
        vec![
            relation("App.Auth", "App.Billing"),
            relation("App", "App.Auth"),
        ],
    );
    let first = subtree_slice(&model, "App.Auth");
    let second = subtree_slice(&model, "App.Auth");
    assert_eq!(first.tree, second.tree, "连续两次调用 tree 逐字相等");
    assert_eq!(
        first.members, second.members,
        "连续两次调用 members 逐字相等"
    );
    assert_eq!(
        first.internal, second.internal,
        "边按借用比较：同一输入逐条相等"
    );
    assert_eq!(first.incoming, second.incoming);
    assert_eq!(first.outgoing, second.outgoing);
}

/// 正向：`outgoing` 按 `to` / `incoming` 按 `from` 归组、组序按 `target` 字典序；组内 `apis` /
/// `types` 为贡献子边并集（去重 + 字典序）、`edges` 组内 `(from, to)` 唯一且有序。
#[test]
fn subtree_rollup归组与组内并集去重字典序() {
    let model = model_with(
        &[
            "App",
            "App.Auth",
            "App.Auth.Token",
            "App.Billing",
            "App.Core",
            "Zpkg",
        ],
        vec![
            typed(
                "App.Auth.Token",
                "App.Billing",
                None,
                &["Load"],
                &["Session", "AgentInput"],
            ),
            typed(
                "App.Auth",
                "App.Billing",
                None,
                &["Load", "Auth"],
                &["Session"],
            ),
            typed("App.Auth", "App.Core", None, &["Core"], &[]),
            typed("Zpkg", "App.Auth", None, &["Zpkg"], &[]),
            typed("App.Billing", "App.Auth.Token", None, &[], &["Invoice"]),
        ],
    );
    let rollup = subtree_rollup(&model, "App.Auth");

    assert_eq!(
        rollup_shape(&rollup.outgoing),
        vec![
            (
                "App.Billing".to_owned(),
                vec!["Auth".to_owned(), "Load".to_owned()],
                vec!["AgentInput".to_owned(), "Session".to_owned()],
            ),
            ("App.Core".to_owned(), vec!["Core".to_owned()], Vec::new(),),
        ],
        "出向按 to 归组、组序按 target 字典序；组内 apis / types 并集去重字典序"
    );
    assert_eq!(
        rollup_shape(&rollup.incoming),
        vec![
            (
                "App.Billing".to_owned(),
                Vec::new(),
                vec!["Invoice".to_owned()],
            ),
            ("Zpkg".to_owned(), vec!["Zpkg".to_owned()], Vec::new()),
        ],
        "入向按 from 归组、组序按 target 字典序"
    );

    let billing = &rollup.outgoing[0];
    assert_eq!(
        billing
            .edges
            .iter()
            .map(|edge| (edge.from.as_str(), edge.to.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("App.Auth", "App.Billing"),
            ("App.Auth.Token", "App.Billing"),
        ],
        "组内 edges 按 (from, to) 序且唯一"
    );
    assert_eq!(billing.target, "App.Billing", "组身份即对端 FQN");
}

/// 正向：`description` 单边组与多边组统一 `[<实际from> -> <实际to>]\n <desc>\n`，多边按模型
/// `(from, to)` 序；`desc` 缺省只留头行（无正文行）。
#[test]
fn subtree_rollup描述拼接多边有序与desc缺省头行仍在() {
    let model = model_with(
        &["App.Auth", "App.Auth.Token", "App.Billing", "App.Wide"],
        vec![
            typed("App.Auth.Token", "App.Billing", None, &[], &[]),
            typed("App.Auth", "App.Billing", Some("认证调用计费"), &[], &[]),
            typed("App.Wide", "App.Billing", Some("外包"), &[], &[]),
        ],
    );

    let multi = subtree_rollup(&model, "App.Auth");
    assert_eq!(
        multi.outgoing.len(),
        1,
        "两条子边贡献一组（不按子边数计组）"
    );
    assert_eq!(
        multi.outgoing[0].description,
        "[App.Auth -> App.Billing]\n 认证调用计费\n[App.Auth.Token -> App.Billing]\n",
        "多边按模型 (from, to) 序拼接，desc 缺省的子边只出头行"
    );

    let single = subtree_rollup(&model, "App.Wide");
    assert_eq!(
        single.outgoing[0].description, "[App.Wide -> App.Billing]\n 外包\n",
        "单边组同样带头行"
    );

    let header_only = subtree_rollup(&model, "App.Auth.Token");
    assert_eq!(
        header_only.outgoing[0].description, "[App.Auth.Token -> App.Billing]\n",
        "desc 缺省只有头行、无正文行"
    );
}

/// 边界：空模型 / 一侧无跨界边 → 空数组；同一输入两次调用逐字节相等。
#[test]
fn subtree_rollup空侧空模型与确定性边界() {
    let empty = subtree_rollup(&Model::empty(), "App");
    assert!(
        empty.outgoing.is_empty() && empty.incoming.is_empty(),
        "空模型：两侧皆空数组"
    );

    let model = model_with(
        &["App", "App.Auth", "App.Billing"],
        vec![
            typed(
                "App.Auth",
                "App.Billing",
                Some("跨域"),
                &["Load"],
                &["Session"],
            ),
            typed("App", "App.Billing", None, &["Init"], &[]),
        ],
    );
    let auth = subtree_rollup(&model, "App.Auth");
    assert!(auth.incoming.is_empty(), "无入向边 → incoming 为空数组");
    assert_eq!(auth.outgoing.len(), 1);

    let top = subtree_rollup(&model, "App");
    assert!(
        top.outgoing.is_empty() && top.incoming.is_empty(),
        "两端皆在子树内 ⇔ internal，不计入任何一侧的组"
    );

    let first = subtree_rollup(&model, "App.Auth");
    let second = subtree_rollup(&model, "App.Auth");
    assert_eq!(
        rollup_shape(&first.outgoing),
        rollup_shape(&second.outgoing)
    );
    for (left, right) in first.outgoing.iter().zip(&second.outgoing) {
        assert_eq!(
            left.description, right.description,
            "连续两次调用逐字节相等"
        );
        assert_eq!(
            left.edges
                .iter()
                .map(|edge| (edge.from.as_str(), edge.to.as_str()))
                .collect::<Vec<_>>(),
            right
                .edges
                .iter()
                .map(|edge| (edge.from.as_str(), edge.to.as_str()))
                .collect::<Vec<_>>(),
            "edges 逐条相等"
        );
    }
}

/// 异常（源码锚）：全仓只有这一份成员判定 / 分桶 / 归组 / 拼接实现——`graph.rs` 里
/// `subtree_slice` / `subtree_rollup` 各一函数，`[{} -> {}]` 拼接字面只在 `graph.rs`；
/// 消费面（`dto` / `resolve` / `trace`）只调原语不重写。
#[test]
fn 邻域原语单一实现源码自证() {
    let code_of = |source: &str| -> String {
        source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let graph_code = code_of(include_str!("graph.rs"));
    assert_eq!(
        graph_code.matches("fn subtree_slice").count(),
        1,
        "成员判定与分桶的实现恰一份"
    );
    assert_eq!(
        graph_code.matches("fn subtree_rollup").count(),
        1,
        "归组原语的实现恰一份"
    );
    assert!(
        graph_code.contains("[{} -> {}]"),
        "拼接格式的唯一定义点在 graph.rs"
    );

    for (name, source) in [
        ("dto.rs", include_str!("dto.rs")),
        ("resolve.rs", include_str!("resolve.rs")),
        ("trace.rs", include_str!("trace.rs")),
        ("search.rs", include_str!("search.rs")),
        ("edit/mod.rs", include_str!("edit/mod.rs")),
        ("drift/mod.rs", include_str!("drift/mod.rs")),
    ] {
        let code = code_of(source);
        for forbidden in ["fn subtree_slice", "fn subtree_rollup", "[{} -> {}]"] {
            assert!(
                !code.contains(forbidden),
                "{name} 不得出第二套成员判定 / 分桶 / 拼接实现：{forbidden}"
            );
        }
    }

    for (name, source) in [
        ("dto.rs", include_str!("dto.rs")),
        ("resolve.rs", include_str!("resolve.rs")),
        ("trace.rs", include_str!("trace.rs")),
    ] {
        assert!(
            source.contains("subtree_slice(") || source.contains("subtree_rollup("),
            "{name} 消费同一组原语（不另建邻域）"
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更：`outsidePath` 三字段同词分指（`path` / `entry` / `api`）与协议地址重复
// ---------------------------------------------------------------------------

/// 正向 / 异常（三字段同词）：显式 `api` 越界与 `path` 落在观察根外各一条
/// `DiagnosticKind::OutsidePath`，`message` 分别点名 `api` / `path` 字段与越界值。
#[test]
fn api越界与path越界同词分指字段() {
    let mut api_out = placed("App.Auth", &["crates/auth/"], None, "01-core.toml", 3);
    api_out.api = Some("crates/other/x.i.rs".to_owned());
    let graph = ModelGraph::build(model_of_elements(vec![api_out]));
    let diagnostics = graph.diagnostics();
    assert_eq!(diagnostics.len(), 1, "api 越界一条：{diagnostics:?}");
    assert_eq!(
        diagnostics[0].kind,
        DiagnosticKind::OutsidePath,
        "三字段同词 `outsidePath`"
    );
    for needle in ["`api`", "crates/other/x.i.rs"] {
        assert!(
            diagnostics[0].message.contains(needle),
            "message 点名 {needle:?}: {}",
            diagnostics[0].message
        );
    }

    let path_out = placed("App.Token", &["../escape/"], None, "01-core.toml", 5);
    let graph = ModelGraph::build(model_of_elements(vec![path_out]));
    let diagnostics = graph.diagnostics();
    assert_eq!(diagnostics.len(), 1, "path 越界一条：{diagnostics:?}");
    assert_eq!(diagnostics[0].kind, DiagnosticKind::OutsidePath);
    for needle in ["`path`", "../escape/"] {
        assert!(
            diagnostics[0].message.contains(needle),
            "message 点名 {needle:?}: {}",
            diagnostics[0].message
        );
    }
}

/// 正向：显式 `api` 与 `entry` 派生的协议地址撞车 ⇒ 一条 `duplicatePath`（「重复的协议
/// 地址」句），`message` 点名双方 FQN 与协议地址。
#[test]
fn 显式api与entry派生撞车同判协议地址重复() {
    let mut explicit = placed("App.Auth", &["src/"], None, "01-core.toml", 1);
    explicit.api = Some("src/x/lib.i.rs".to_owned());
    let derived = placed(
        "App.Billing",
        &["src/x/"],
        Some("src/x/lib.rs"),
        "01-core.toml",
        2,
    );
    let graph = ModelGraph::build(model_of_elements(vec![explicit, derived]));
    let diagnostics = graph.diagnostics();
    assert_eq!(diagnostics.len(), 1, "协议地址撞车一条：{diagnostics:?}");
    assert_eq!(
        diagnostics[0].kind,
        DiagnosticKind::DuplicatePath,
        "同一 `duplicatePath` 词"
    );
    assert!(
        diagnostics[0].message.contains("重复的协议地址"),
        "message 分指协议地址：{}",
        diagnostics[0].message
    );
    for needle in ["App.Auth", "App.Billing", "src/x/lib.i.rs"] {
        assert!(
            diagnostics[0].message.contains(needle),
            "message 点名 {needle:?}: {}",
            diagnostics[0].message
        );
    }
}

// ===========================================================================
// 文件身份两条新判据（C1 / D-4 / AC-2）：`misfiledElement` / `relationNotOwned`
// ===========================================================================

/// 元素构造器：指定 `kind`（同一 `element()` 的 kind 变体）。
fn element_of_kind(fqn: &str, kind: ElementKind) -> Element {
    let mut built = element(fqn);
    built.kind = kind;
    built
}

/// 真实临时根（本 crate 无 dev-dependency，故用 std 自建）。
fn temp_root(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("archi-graph-test-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("建临时根失败");
    dir
}

/// 正向：`diagnostics()` 的八类输出序固定——`misfiledElement` → `relationNotOwned` →
/// `orphanHierarchy` → `cycle` → `dependsOnAncestor` → `unknownReference` →
/// `outsidePath` → `duplicatePath`。
#[test]
fn 诊断输出序八类固定() {
    let mut misfiled = element("App.Misfiled");
    misfiled.file = element_file("App.B");
    let mut not_owned = relation("App.Owner", "App.B");
    not_owned.file = element_file("App.Ref");
    let elements = vec![
        element("App"),
        element("App.A"),
        element("App.B"),
        element("App.Anc"),
        element("App.Ref"),
        element("App.Owner"),
        element("App.Orphan.Child"),
        placed(
            "App.Ranged",
            &["crates/x/"],
            Some("crates/y/src/lib.rs"),
            "x",
            1,
        ),
        placed("App.DupA", &["dup/"], None, "x", 2),
        placed("App.DupB", &["dup/"], None, "x", 3),
        misfiled,
    ];
    let relations = vec![
        relation("App.A", "App.B"),
        relation("App.B", "App.A"),
        relation("App.Anc", "App"),
        relation("App.Ref", "App.Ghost"),
        not_owned,
    ];
    let graph = ModelGraph::build(Model {
        elements,
        relations,
    });
    let diagnostics = graph.diagnostics();

    let kinds: Vec<DiagnosticKind> = diagnostics.iter().map(|d| d.kind).collect();
    let order = [
        DiagnosticKind::MisfiledElement,
        DiagnosticKind::RelationNotOwned,
        DiagnosticKind::OrphanHierarchy,
        DiagnosticKind::Cycle,
        DiagnosticKind::DependsOnAncestor,
        DiagnosticKind::UnknownReference,
        DiagnosticKind::OutsidePath,
        DiagnosticKind::DuplicatePath,
    ];
    let mut cursor = 0usize;
    for kind in order {
        let position = kinds
            .iter()
            .position(|candidate| *candidate == kind)
            .unwrap_or_else(|| panic!("八类应逐类在场，缺 {kind:?}：{kinds:?}"));
        assert!(position >= cursor, "{kind:?} 相对前一类不得更早：{kinds:?}");
        cursor = position;
    }
    assert_eq!(
        kinds.first().copied(),
        Some(DiagnosticKind::MisfiledElement),
        "输出序首项为 misfiledElement：{kinds:?}"
    );
}

/// 异常：`models/Backend/Core/Archi.toml` 写 `[element."Backend.Core.X"]` → 一条
/// `misfiledElement`，`file` = 该声明文件、`line` = 元素表头行、`message` 点名实际
/// 文件与期望路径 `models/Backend/Core/X.toml`。
#[test]
fn 文件身份错位点名实际与期望路径() {
    let mut misfiled = element("Backend.Core.X");
    misfiled.file = ".dev-team/architecture/models/Backend/Core/Archi.toml".to_owned();
    misfiled.line = 7;
    let mut root = element_of_kind("Backend", ElementKind::Package);
    root.file = ".dev-team/architecture/models/Backend.toml".to_owned();
    root.line = 1;
    let mut core = element_of_kind("Backend.Core", ElementKind::Composite);
    core.file = ".dev-team/architecture/models/Backend/Core.toml".to_owned();
    core.line = 1;

    let graph = ModelGraph::build(Model {
        elements: vec![root, core, misfiled],
        relations: Vec::new(),
    });
    let diagnostics: Vec<_> = graph
        .diagnostics()
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::MisfiledElement)
        .collect();
    assert_eq!(diagnostics.len(), 1, "一处错位一条：{diagnostics:?}");
    let diagnostic = &diagnostics[0];
    assert_eq!(
        diagnostic.file, ".dev-team/architecture/models/Backend/Core/Archi.toml",
        "file = 该声明文件"
    );
    assert_eq!(diagnostic.line, 7, "line = 元素表头行");
    assert!(
        diagnostic
            .message
            .contains(".dev-team/architecture/models/Backend/Core/X.toml"),
        "message 点名期望路径：{}",
        diagnostic.message
    );
    assert!(
        diagnostic.message.contains("Backend.Core.X"),
        "message 点名元素：{}",
        diagnostic.message
    );
}

/// 边界：单段 FQN 期望 `models/<FQN>.toml`（`dir_segments` 为空）；嵌套 FQN 期望逐段。
#[test]
fn 文件身份错位单段与嵌套期望路径形态() {
    // ① 单段 FQN 声明在嵌套目录：期望 models/Backend.toml
    let mut single = element("Backend");
    single.file = ".dev-team/architecture/models/Other/Backend.toml".to_owned();
    let graph = ModelGraph::build(Model {
        elements: vec![single],
        relations: Vec::new(),
    });
    let diagnostics: Vec<_> = graph
        .diagnostics()
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::MisfiledElement)
        .collect();
    assert_eq!(diagnostics.len(), 1, "恰一条：{diagnostics:?}");
    assert!(
        diagnostics[0]
            .message
            .contains(".dev-team/architecture/models/Backend.toml"),
        "单段期望 models/<FQN>.toml（目录段为空）：{}",
        diagnostics[0].message
    );

    // ② 嵌套 FQN 声明在 models/ 根下
    let mut nested = element("Backend.Core.Y");
    nested.file = ".dev-team/architecture/models/Backend.toml".to_owned();
    let mut core = element_of_kind("Backend.Core", ElementKind::Composite);
    core.file = ".dev-team/architecture/models/Backend/Core.toml".to_owned();
    let graph = ModelGraph::build(Model {
        elements: vec![element("Backend"), core, nested],
        relations: Vec::new(),
    });
    let diagnostics: Vec<_> = graph
        .diagnostics()
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::MisfiledElement)
        .collect();
    assert_eq!(diagnostics.len(), 1, "恰一条：{diagnostics:?}");
    assert!(
        diagnostics[0]
            .message
            .contains(".dev-team/architecture/models/Backend/Core/Y.toml"),
        "嵌套期望逐段映射：{}",
        diagnostics[0].message
    );
}

/// 边界：对位零诊断——元素声明文件 == FQN 派生路径（嵌套 / 单段）→ 零 `misfiledElement`。
#[test]
fn 文件身份对位零诊断() {
    let graph = ModelGraph::build(model_of(
        &["Backend", "Backend.Core", "Backend.Core.Y"],
        &[],
    ));
    assert!(
        graph
            .diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.kind != DiagnosticKind::MisfiledElement),
        "对位文件零 misfiledElement：{:?}",
        graph.diagnostics()
    );
    assert!(graph.diagnostics().is_empty(), "健康模型零诊断");
}

/// 回归：期望路径经布局单点派生——`graph.rs` 含 `use foundation::layout::archi_models_rel_dir`
/// （兑现 `Graph → Foundation` 新边），零 `graph/model` 字面量、零行内 `models` 段拼接。
#[test]
fn 期望路径经布局单点派生() {
    let source = include_str!("graph.rs");
    assert!(
        source.contains("use foundation::layout::archi_models_rel_dir;"),
        "graph.rs 从 foundation::layout 取目录名（Graph → Foundation 边）"
    );
    assert!(
        !source.contains("graph/model"),
        "graph.rs 零 `graph/model` 字面量"
    );
    assert!(
        !source.contains("\"models\""),
        "graph.rs 零行内 `models` 段拼接"
    );
}

/// 异常：出边不住 `from` 元素的文件 → 一条 `relationNotOwned`，`file` = 出边声明文件、
/// `line` = `from` 键行、`message` 点名 `from` 元素文件。
#[test]
fn 出边归属错位点名from元素文件() {
    let mut misplaced = relation("App.Owner", "App.Other");
    misplaced.file = element_file("App.Other");
    misplaced.line = 33;

    let graph = ModelGraph::build(Model {
        elements: vec![element("App"), element("App.Owner"), element("App.Other")],
        relations: vec![misplaced],
    });
    let diagnostics = graph.diagnostics();
    assert_eq!(diagnostics.len(), 1, "恰一条：{diagnostics:?}");
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic.kind, DiagnosticKind::RelationNotOwned);
    assert_eq!(
        diagnostic.file,
        element_file("App.Other"),
        "file = 出边声明文件"
    );
    assert_eq!(diagnostic.line, 33, "line = from 键行");
    assert!(
        diagnostic.message.contains(&element_file("App.Owner")),
        "message 点名 from 元素文件：{}",
        diagnostic.message
    );
}

/// 边界：`from` 缺席归 `unknownReference`，不另报 `relationNotOwned`。
#[test]
fn 出边归属from缺席只报unknown_reference() {
    let mut orphan_edge = relation("App.Ghost", "App.Other");
    orphan_edge.file = element_file("App.Other");
    let graph = ModelGraph::build(Model {
        elements: vec![element("App"), element("App.Other")],
        relations: vec![orphan_edge],
    });
    let kinds: Vec<DiagnosticKind> = graph.diagnostics().iter().map(|d| d.kind).collect();
    assert!(
        kinds.contains(&DiagnosticKind::UnknownReference),
        "归 unknownReference：{kinds:?}"
    );
    assert!(
        !kinds.contains(&DiagnosticKind::RelationNotOwned),
        "不另报 relationNotOwned：{kinds:?}"
    );
}

/// 边界：对位零诊断——`relation.file == element(from).file` → 零 `relationNotOwned`；
/// 自环 `A → A` 住 `A` 自己的文件 → 零 `relationNotOwned`。
#[test]
fn 出边归属对位与自环零诊断() {
    let graph = ModelGraph::build(model_of(
        &["App.A", "App.B"],
        &[("App.A", "App.B"), ("App.A", "App.A")],
    ));
    assert!(
        graph
            .diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.kind != DiagnosticKind::RelationNotOwned),
        "对位与自环零 relationNotOwned：{:?}",
        graph.diagnostics()
    );
}

/// 边界：多错位不短路——3 个错位元素 → 3 条 `misfiledElement`（各带 `file` + `line` +
/// 期望路径）；多条错位关系 → 逐条报。
#[test]
fn 文件身份与出边归属多错位不短路() {
    let mut elements = vec![element("App")];
    for (index, fqn) in ["App.UnitA", "App.UnitB", "App.UnitC"].iter().enumerate() {
        let mut misfiled = element(fqn);
        misfiled.file = element_file("App");
        misfiled.line = index as u32 + 5;
        elements.push(misfiled);
    }
    elements.push(element("App.Owner"));
    let mut relations = Vec::new();
    for (index, to) in ["App.UnitA", "App.UnitB", "App.UnitC"].iter().enumerate() {
        let mut misplaced = relation("App.Owner", to);
        misplaced.file = element_file("App");
        misplaced.line = index as u32 + 40;
        relations.push(misplaced);
    }
    let graph = ModelGraph::build(Model {
        elements,
        relations,
    });
    let diagnostics = graph.diagnostics();
    let misfiled: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::MisfiledElement)
        .collect();
    assert_eq!(misfiled.len(), 3, "3 个错位元素各一条（不短路）");
    for diagnostic in &misfiled {
        assert!(diagnostic.line >= 5, "各带 line：{}", diagnostic.line);
        assert!(
            diagnostic
                .message
                .contains(".dev-team/architecture/models/"),
            "各带期望路径：{}",
            diagnostic.message
        );
    }
    let not_owned: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::RelationNotOwned)
        .collect();
    assert_eq!(not_owned.len(), 3, "3 条错位关系逐条报（不短路）");
}

/// 边界：深段与超长 FQN——10 段深 FQN 期望路径逐段映射；1200 字符超长 FQN 期望路径
/// 不截断。
#[test]
fn 期望路径深段与超长fqn不截断() {
    let deep = "A.B.C.D.E.F.G.H.I.J";
    let mut deep_element = element(deep);
    deep_element.file = element_file("A");
    let long_fqn = "L".repeat(1200);
    let mut long_element = element(&long_fqn);
    long_element.file = element_file("A");
    let mut elements: Vec<Element> = vec![element("A")];
    for fqn in [
        "A.B",
        "A.B.C",
        "A.B.C.D",
        "A.B.C.D.E",
        "A.B.C.D.E.F",
        "A.B.C.D.E.F.G",
        "A.B.C.D.E.F.G.H",
        "A.B.C.D.E.F.G.H.I",
    ] {
        elements.push(element(fqn));
    }
    elements.push(deep_element);
    elements.push(long_element);
    let graph = ModelGraph::build(Model {
        elements,
        relations: Vec::new(),
    });
    let diagnostics = graph.diagnostics();
    let misfiled: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::MisfiledElement)
        .collect();
    assert_eq!(misfiled.len(), 2, "深段与超长各一条：{diagnostics:?}");
    assert!(
        misfiled[0]
            .message
            .contains(".dev-team/architecture/models/A/B/C/D/E/F/G/H/I/J.toml"),
        "10 段逐段映射：{}",
        misfiled[0].message
    );
    assert!(
        misfiled[1]
            .message
            .contains(&format!(".dev-team/architecture/models/{long_fqn}.toml")),
        "1200 字符 FQN 不截断"
    );
}

/// 边界：空模型零诊断；单元素单段 FQN 对位零诊断；单元素错位恰一条 `misfiledElement`。
#[test]
fn 诊断空模型与单元素边界() {
    let empty = ModelGraph::build(Model::empty());
    assert!(empty.diagnostics().is_empty(), "空模型零诊断");

    let aligned = ModelGraph::build(model_of(&["App"], &[]));
    assert!(aligned.diagnostics().is_empty(), "单元素对位零诊断");

    let mut misfiled = element("App");
    misfiled.file = ".dev-team/architecture/models/Other.toml".to_owned();
    let graph = ModelGraph::build(Model {
        elements: vec![misfiled],
        relations: Vec::new(),
    });
    let diagnostics = graph.diagnostics();
    assert_eq!(diagnostics.len(), 1, "恰一条：{diagnostics:?}");
    assert_eq!(diagnostics[0].kind, DiagnosticKind::MisfiledElement);
}

/// 回归：同一 `ModelGraph` 连调两次 `diagnostics()` 逐字段相等（确定序、不依赖
/// HashMap 迭代序）。
#[test]
fn 诊断幂等且确定性() {
    let mut misfiled = element("App.Misfiled");
    misfiled.file = element_file("App");
    let graph = ModelGraph::build(Model {
        elements: vec![element("App"), element("App.A"), element("App.B"), misfiled],
        relations: vec![relation("App.A", "App.B"), relation("App.B", "App.A")],
    });
    let first = graph.diagnostics();
    let second = graph.diagnostics();
    assert_eq!(first, second, "两次调用逐字段相等（确定序）");
    assert!(!first.is_empty(), "反证：确实有诊断可比");
}

/// 回归：期望路径派生边界——单段 FQN 期望 `models/<FQN>.toml`；嵌套段链 `/` 分隔
/// （零 `\` 混入）；期望路径与 `api::paths::element_path` 同源同形。
#[test]
fn 期望路径与element_path同源同形() {
    let root = std::path::Path::new("/tmp/workspace");
    for fqn in ["App", "App.Auth", "Backend.Core.Archi.Edit", "单段"] {
        let derived = crate::element_path(root, fqn).expect("合法 FQN 可派生");
        let expected = element_file(fqn);
        assert!(!expected.contains('\\'), "期望路径零反斜杠：{expected}");
        assert!(
            derived.ends_with(std::path::Path::new(&expected)),
            "element_path({fqn}) 与 expected_element_file 同形：{} vs {expected}",
            derived.display()
        );
    }
}

// ---------------------------------------------------------------------------
// 端到端：结构诊断非空即停摆（新诊断不降档）
// ---------------------------------------------------------------------------

/// 回归：任一结构诊断非空 → `dto::graph_view` 的 `elements` / `relations` 清空（三条
/// 新诊断均 halt 级，不得降档 warn）；健康模型零诊断。
#[test]
fn 新诊断同属停摆级() {
    use crate::dto;

    let temp = temp_root("halt");
    std::fs::create_dir_all(temp.join(".dev-team/architecture/models/App")).expect("建目录失败");
    std::fs::write(
        temp.join(".dev-team/architecture/models/App.toml"),
        "[element.\"App\"]\nkind = \"package\"\n",
    )
    .expect("写模型失败");
    let healthy = dto::graph_view(&temp).expect("健康模型 Ok");
    assert!(healthy.diagnostics.is_empty(), "健康模型零诊断");
    assert_eq!(healthy.elements.len(), 1, "健康模型投影元素");

    // 单文件两元素（parse 层 multipleElementsInFile）→ 停摆
    std::fs::write(
        temp.join(".dev-team/architecture/models/App/Both.toml"),
        concat!(
            "[element.\"App.A\"]\nkind = \"module\"\n\n",
            "[element.\"App.B\"]\nkind = \"module\"\n",
        ),
    )
    .expect("写模型失败");
    let halted = dto::graph_view(&temp).expect("停摆态仍 Ok");
    assert!(!halted.diagnostics.is_empty(), "结构诊断非空");
    assert!(halted.elements.is_empty(), "停摆：elements 清空");
    assert!(halted.relations.is_empty(), "停摆：relations 清空");

    // 换成错位文件（misfiledElement）→ 同样停摆
    std::fs::remove_file(temp.join(".dev-team/architecture/models/App/Both.toml"))
        .expect("删除失败");
    std::fs::write(
        temp.join(".dev-team/architecture/models/App/Wrong.toml"),
        "[element.\"App.Misfiled\"]\nkind = \"module\"\n",
    )
    .expect("写模型失败");
    let halted = dto::graph_view(&temp).expect("停摆态仍 Ok");
    assert!(
        halted
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.kind == DiagnosticKind::MisfiledElement),
        "含 misfiledElement：{:?}",
        halted.diagnostics
    );
    assert!(halted.elements.is_empty(), "misfiledElement 同属停摆级");

    let _ = std::fs::remove_dir_all(&temp);
}
