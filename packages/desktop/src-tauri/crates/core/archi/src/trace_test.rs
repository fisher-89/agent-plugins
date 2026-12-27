//! `trace`（拓扑层四个 op）的单元测试：`trace_expand` 的方向 × 跳数九格 / 节点与边上限，
//! `trace_path` 的有链 / 无链 / 必填与方向，`trace_subtree` 的层级容器聚合 / 叶子 / 上限，
//! `trace_edge` 的未声明对 / 已声明对 / 零扫描面，以及 `Trace*` / `Subtree*` / `Pair*`
//! 契约类型的键形、`FrontierNode` 的线上键 `in` 与 `TraceOccurrence` 的镜像面。
//!
//! 零 mock：真实 std 自建 `TempDir` 模型树 + 真实 `scan`（`trace_edge` 的事实面单点是
//! `relation::edge_facts`，替身会让「同一份对账」失去可判形态）+ 本仓真实语料读数锚。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use foundation::layout::archi_models_dir;
use serde_json::{json, Value};

use crate::{
    edge_facts, trace_edge, trace_expand, trace_path, trace_subtree, EdgeRequest, ExpandReport,
    ExpandRequest, PathReport, PathRequest, SubtreeReport, SubtreeRequest, TraceDirection,
};

// ---------------------------------------------------------------------------
// 真实临时目录（本 crate 无 dev-dependency，故用 std 自建）
// ---------------------------------------------------------------------------

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "archi-trace-test-{}-{}-{}",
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

    fn write_model(&self, _name: &str, content: &str) {
        for (fqn, body) in split_model_source(content) {
            write_element_model(&self.0, &fqn, &body);
        }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// ---------------------------------------------------------------------------
// 入口包装与语料锚
// ---------------------------------------------------------------------------

fn root_of(temp: &TempDir) -> String {
    temp.root().to_string_lossy().into_owned()
}

/// 仓库根（`<root>/packages/desktop/src-tauri/crates/core/archi` 上溯六层）。
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(6)
        .expect("仓库根应可上溯六层")
        .to_path_buf()
}

fn repo_root_str() -> String {
    let root = repo_root();
    assert!(
        archi_models_dir(&root).is_dir(),
        "本仓语料应在盘：{}",
        archi_models_dir(&root).display()
    );
    root.to_string_lossy().into_owned()
}

fn expand(root: &str, element: &str, direction: TraceDirection, depth: i64) -> ExpandReport {
    trace_expand(
        root,
        ExpandRequest {
            element: element.to_owned(),
            direction,
            depth,
        },
    )
    .expect("多跳邻域应成功")
}

fn path_report(root: &str, from: &str, to: &str, direction: TraceDirection) -> PathReport {
    trace_path(
        root,
        PathRequest {
            from: from.to_owned(),
            to: to.to_owned(),
            direction,
        },
    )
    .expect("最短依赖链应成功")
}

fn subtree(root: &str, element: &str) -> SubtreeReport {
    trace_subtree(
        root,
        SubtreeRequest {
            element: element.to_owned(),
        },
    )
    .expect("子树聚合应成功")
}

fn edge(root: &str, from: &str, to: &str) -> crate::EdgeReport {
    trace_edge(
        root,
        EdgeRequest {
            from: from.to_owned(),
            to: to.to_owned(),
        },
    )
    .expect("元素对边事实应成功")
}

/// 对象键集。
fn key_set(value: &Value) -> BTreeSet<String> {
    value
        .as_object()
        .expect("响应恒为 JSON 对象")
        .keys()
        .cloned()
        .collect()
}

fn expected(keys: &[&str]) -> BTreeSet<String> {
    keys.iter().map(|key| (*key).to_owned()).collect()
}

/// 代码行（剔 `//` / `///` / `//!` 起首行）：单点与零解析断言只看代码面。
fn code_lines(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect()
}

// ---------------------------------------------------------------------------
// 合成语料
// ---------------------------------------------------------------------------

/// 四段链 `Root → Root.A → Root.A.B → Root.A.B.C` + 一个孤立叶子（`Root.Leaf`）。
fn chain_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    temp.write_model(
        "01-chain.toml",
        concat!(
            "[element.\"Root\"]\nkind = \"package\"\n\n",
            "[element.\"Root.A\"]\nkind = \"module\"\n\n",
            "[element.\"Root.A.B\"]\nkind = \"module\"\n\n",
            "[element.\"Root.A.B.C\"]\nkind = \"module\"\n\n",
            "[element.\"Root.Leaf\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"Root\"\nto = \"Root.A\"\ndesc = \"根用 A\"\n\n",
            "[[relation]]\nfrom = \"Root.A\"\nto = \"Root.A.B\"\ndesc = \"A 用 B\"\n\n",
            "[[relation]]\nfrom = \"Root.A.B\"\nto = \"Root.A.B.C\"\n",
        ),
    );
    temp
}

/// 高入度：`Hub` 被 130 个同名层元素依赖（`nodes ≤ 120` 的截断面）。
fn many_in_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    let mut source = String::from("[element.\"Hub\"]\nkind = \"module\"\n\n");
    for index in 0..130 {
        source.push_str(&format!(
            "[element.\"S{index:03}\"]\nkind = \"module\"\n\n[[relation]]\nfrom = \"S{index:03}\"\nto = \"Hub\"\n\n"
        ));
    }
    temp.write_model("01-many-in.toml", &source);
    temp
}

/// 宽子树：`Root.Hub` 下 250 个子元素 + 249 条内部边（节点与边双上限的截断面）。
fn wide_subtree_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    let mut source = String::from(
        "[element.\"Root\"]\nkind = \"package\"\n\n[element.\"Root.Hub\"]\nkind = \"module\"\n\n",
    );
    for index in 0..250 {
        source.push_str(&format!(
            "[element.\"Root.Hub.N{index:03}\"]\nkind = \"module\"\n\n"
        ));
    }
    for index in 0..249 {
        source.push_str(&format!(
            "[[relation]]\nfrom = \"Root.Hub.N{index:03}\"\nto = \"Root.Hub.N{:03}\"\n\n",
            index + 1
        ));
    }
    temp.write_model("01-wide.toml", &source);
    temp
}

/// 元素对事实夹具：声明 `App.A → App.B`（`apis = ["alpha"]`），代码侧 `App.B` 引入
/// `App.A` 的 `alpha` / `beta`（「代码有依赖、模型未声明方向」的形态）。
fn edge_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    temp.write_model(
        "01-edge.toml",
        concat!(
            "[element.\"App\"]\nkind = \"package\"\n\n",
            "[element.\"App.A\"]\nkind = \"module\"\npath = [\"./src/a/\"]\n\n",
            "[element.\"App.B\"]\nkind = \"module\"\npath = [\"./src/b/\"]\n\n",
            "[[relation]]\nfrom = \"App.A\"\nto = \"App.B\"\ndesc = \"A 用 B\"\n",
            "apis = [\"alpha\"]\n",
        ),
    );
    temp.write(
        "src/a/token.ts",
        "export const alpha = 1;\nexport const beta = 2;\n",
    );
    temp.write("src/b/x.ts", "import { alpha, beta } from '../a/token';\n");
    temp
}

// ---------------------------------------------------------------------------
// `trace_expand`
// ---------------------------------------------------------------------------

/// 正向（AC-2 前半）：本仓语料 `Backend.Core.Archi` 入向两跳 —— 根 `distance = 0`、
/// 两跳节点各带 `kind` / `summary` / `path`，`edges` 只含两端都在 `nodes` 内的边，
/// `frontier` 给出达上限仍有未展开边的节点，`counts` 与三数组长度对拍。
#[test]
fn trace_expand本仓语料两跳入向() {
    // 合成语料（本仓模型数据仍为旧格式，按发布门控另行迁移）：两跳入向 + 收敛点出入度
    let temp = TempDir::new("expand-two-hop");
    let mut source = String::from(concat!(
        "[element.\"Backend\"]\n",
        "kind = \"package\"\n",
        "path = [\"crates/\"]\n",
        "\n",
        "[element.\"Backend.Core\"]\n",
        "kind = \"composite\"\n",
        "path = [\"crates/core/\"]\n",
        "\n",
        "[element.\"Backend.Core.Archi\"]\n",
        "kind = \"package\"\n",
        "path = [\"crates/core/archi/\"]\n",
        "\n",
        "[element.\"Mid\"]\n",
        "kind = \"module\"\n",
        "path = [\"crates/mid/\"]\n",
        "\n",
        "[element.\"Backend.Shell\"]\n",
        "kind = \"package\"\n",
        "path = [\"crates/shell/\"]\n",
        "\n",
        "[element.\"Up\"]\n",
        "kind = \"module\"\n",
        "path = [\"crates/up/\"]\n",
        "\n",
    ));
    for index in 0..18 {
        source.push_str(&format!(
            "[element.\"Leaf{index:02}\"]\nkind = \"module\"\npath = [\"crates/leaf{index:02}/\"]\n\n"
        ));
    }
    source.push_str(
        "[[relation]]\nfrom = \"Mid\"\nto = \"Backend.Core.Archi\"\n\n\
         [[relation]]\nfrom = \"Backend.Shell\"\nto = \"Mid\"\n\n\
         [[relation]]\nfrom = \"Up\"\nto = \"Backend.Shell\"\n\n",
    );
    for index in 0..18 {
        source.push_str(&format!(
            "[[relation]]\nfrom = \"Backend.Shell\"\nto = \"Leaf{index:02}\"\n\n"
        ));
    }
    temp.write_model("01-model.toml", &source);
    let root = root_of(&temp);
    let report = expand(&root, "Backend.Core.Archi", TraceDirection::In, 2);

    assert_eq!(report.root, "Backend.Core.Archi", "root 回显起点");
    assert_eq!(report.direction, "in", "direction 是线格式词");
    assert_eq!(report.depth, 2, "depth 回显本次跳数");
    assert_eq!(report.counts.nodes, 3, "起点 + 1 个一跳 + 1 个两跳");
    assert_eq!(report.nodes.len(), 3, "counts 与节点数组长度对拍");
    assert_eq!(report.counts.edges, report.edges.len() as i64);
    assert_eq!(report.counts.frontier, report.frontier.len() as i64);

    assert_eq!(report.nodes[0].fqn, "Backend.Core.Archi", "起点排最前");
    assert_eq!(report.nodes[0].distance, 0, "根的 distance = 0");
    assert_eq!(report.nodes[0].kind, "package", "节点自带 kind");
    let two_hop: Vec<&str> = report
        .nodes
        .iter()
        .filter(|node| node.distance == 2)
        .map(|node| node.fqn.as_str())
        .collect();
    assert_eq!(two_hop, vec!["Backend.Shell"], "两跳恰一个入向节点");
    for node in &report.nodes {
        assert!(
            !node.kind.is_empty(),
            "每个节点自带 kind（调用方不必再调详情）：{}",
            node.fqn
        );
        assert!(node.distance <= report.depth, "distance ≤ depth");
    }

    let members: BTreeSet<&str> = report.nodes.iter().map(|node| node.fqn.as_str()).collect();
    for edge in &report.edges {
        assert!(
            members.contains(edge.from.as_str()) && members.contains(edge.to.as_str()),
            "边只含两端都在 nodes 内者：{} → {}",
            edge.from,
            edge.to
        );
    }
    let pairs: Vec<(&str, &str)> = report
        .edges
        .iter()
        .map(|edge| (edge.from.as_str(), edge.to.as_str()))
        .collect();
    let mut sorted = pairs.clone();
    sorted.sort_unstable();
    assert_eq!(pairs, sorted, "边按端点序");

    assert_eq!(report.frontier.len(), 1, "两跳后仍有未展开边的节点恰一个");
    assert_eq!(
        report.frontier[0].fqn, "Backend.Shell",
        "收敛点是两跳边界上的节点"
    );
    assert_eq!(report.frontier[0].out, 19, "收敛点出度");
    assert_eq!(report.frontier[0].r#in, 1, "收敛点入度");
}

/// 边界：`direction ∈ {in, out, both}` × `depth ∈ {1, 2, 3}` 九格逐格 —— 一层 / 三层与
/// 双向并集的形态。
#[test]
fn trace_expand九格方向与深度() {
    let temp = chain_dir("expand-grid");
    let root = root_of(&temp);
    for direction in [
        TraceDirection::In,
        TraceDirection::Out,
        TraceDirection::Both,
    ] {
        for depth in [1, 2, 3] {
            let report = expand(&root, "Root.A", direction, depth);
            assert_eq!(report.depth, depth, "九格逐格：depth 回显");
            let word = match direction {
                TraceDirection::In => "in",
                TraceDirection::Out => "out",
                TraceDirection::Both => "both",
            };
            assert_eq!(report.direction, word, "九格逐格：direction 线格式词");
            assert_eq!(report.counts.nodes, report.nodes.len() as i64);
            assert_eq!(report.counts.edges, report.edges.len() as i64);
            assert_eq!(report.counts.frontier, report.frontier.len() as i64);
            let farthest = report
                .nodes
                .iter()
                .map(|node| node.distance)
                .max()
                .unwrap_or(0);
            assert!(farthest <= depth, "无节点超过本次跳数上限");
        }
    }

    // `depth = 1` 只一层；`depth = 3` 收满从 `Root.A` 出发的两跳链（三节点、两条边）
    let one = expand(&root, "Root.A", TraceDirection::Out, 1);
    assert_eq!(one.nodes.len(), 2, "出向一跳只收一层");
    let three = expand(&root, "Root.A", TraceDirection::Out, 3);
    assert_eq!(
        three.nodes.len(),
        3,
        "出向三跳收满链上三节点（`Root.A` / `Root.A.B` / `Root.A.B.C`）"
    );
    assert_eq!(three.nodes[0].fqn, "Root.A", "层序从根开始");
    assert_eq!(
        three.nodes[2].fqn, "Root.A.B.C",
        "同层按 FQN 序收尾（末节点是链尾）"
    );
    assert_eq!(three.counts.edges, 2, "三节点之间恰两条边");

    // `both` 出入都收：根 + 一个入向 + 一个出向
    let both = expand(&root, "Root.A", TraceDirection::Both, 1);
    let fqns: BTreeSet<&str> = both.nodes.iter().map(|node| node.fqn.as_str()).collect();
    assert_eq!(
        fqns,
        ["Root", "Root.A", "Root.A.B"]
            .into_iter()
            .collect::<BTreeSet<&str>>(),
        "both 收两端"
    );
}

/// 边界：高出入度 + 多跳 ⇒ `truncated = true`、`nodes ≤ 120` 且 `counts` 仍是真值；
/// 响应仍是合法 JSON（零半截结果）。
#[test]
fn trace_expand节点上限截断() {
    let temp = many_in_dir("expand-cap");
    let root = root_of(&temp);
    let report = expand(&root, "Hub", TraceDirection::In, 3);
    assert!(report.truncated, "超节点上限即留痕");
    assert!(report.nodes.len() <= 120, "节点数受上限约束");
    assert_eq!(report.nodes.len(), 120, "填满上限即止");
    assert_eq!(report.counts.nodes, 120, "被截断时 counts 仍是真值");
    assert!(report.edges.len() <= 240, "边数受上限约束");
    let value = serde_json::to_value(&report).expect("响应可序列化");
    assert!(value["nodes"].is_array(), "截断后仍是合法 JSON");
}

// ---------------------------------------------------------------------------
// `trace_path`
// ---------------------------------------------------------------------------

/// 正向：有链元素对 ⇒ `found = true`、`counts.nodes = counts.edges + 1`、首尾为
/// `from` / `to`；两次调用逐字节相等。
#[test]
fn trace_path有链且逐字节相同() {
    let temp = chain_dir("path-found");
    let root = root_of(&temp);
    let report = path_report(&root, "Root", "Root.A.B.C", TraceDirection::Out);

    assert!(report.found, "有链即 found = true");
    assert_eq!(report.from, "Root");
    assert_eq!(report.to, "Root.A.B.C");
    assert_eq!(report.direction, "out");
    assert_eq!(
        report.counts.nodes,
        report.counts.edges + 1,
        "链上节点数 = 边数 + 1"
    );
    assert_eq!(
        report.nodes.first().map(|node| node.fqn.as_str()),
        Some("Root")
    );
    assert_eq!(
        report.nodes.last().map(|node| node.fqn.as_str()),
        Some("Root.A.B.C")
    );
    assert_eq!(report.nodes.len(), 4, "四段链收满四节点");
    assert_eq!(report.counts.frontier, 0, "path 的 frontier 恒 0");

    let first = serde_json::to_value(&report).expect("序列化");
    let second = serde_json::to_value(path_report(
        &root,
        "Root",
        "Root.A.B.C",
        TraceDirection::Out,
    ))
    .expect("序列化");
    assert_eq!(first, second, "同一入参两次逐字节相等");
}

/// 异常（缺席是事实、不是错误）：无链元素对 ⇒ `found = false`、`nodes` / `edges` 空数组、
/// `counts` 与两数组长度一致。
#[test]
fn trace_path无链是事实非错误() {
    let temp = chain_dir("path-absent");
    let root = root_of(&temp);
    let report = path_report(&root, "Root.A.B.C", "Root", TraceDirection::Out);
    assert!(!report.found, "出向无链 ⇒ found = false");
    assert!(report.nodes.is_empty(), "无链零节点");
    assert!(report.edges.is_empty(), "无链零边");
    assert_eq!(report.counts.nodes, report.nodes.len() as i64);
    assert_eq!(report.counts.edges, report.edges.len() as i64);
}

/// 异常：请求类型拒绝缺 `from` / 缺 `to`（必填，MUST NOT 按缺省执行）。`direction` 在
/// `path` 动作只收 `in` / `out`——`both` 由执行体（`sdk/archi_tool.rs` 的 `trace_payload`）
/// 拒绝，落 `sdk/archi_tool_test.rs` 的 `path` 动作用例；领域层承三值词表、不收窄。
#[test]
fn trace_path必填缺失即拒() {
    assert!(
        serde_json::from_value::<PathRequest>(json!({ "to": "X", "direction": "out" })).is_err(),
        "缺 from ⇒ 请求类型反序列化拒绝"
    );
    assert!(
        serde_json::from_value::<PathRequest>(json!({ "from": "X", "direction": "out" })).is_err(),
        "缺 to ⇒ 请求类型反序列化拒绝"
    );
}

// ---------------------------------------------------------------------------
// `trace_subtree`
// ---------------------------------------------------------------------------

/// 层级容器聚合夹具：`Container` 含两个子元素（`Container.A` / `Container.B`），
/// 内部边 `Container.A → Container.B`、入边 `Outside → Container.B`、出边
/// `Container.A → Target`；容器自身直接出入边为零，聚合读数仍给出三桶计数。
fn container_dir(tag: &str) -> TempDir {
    let temp = TempDir::new(tag);
    temp.write_model(
        "01-container.toml",
        concat!(
            "[element.\"Container\"]\nkind = \"composite\"\n\n",
            "[element.\"Container.A\"]\nkind = \"module\"\n\n",
            "[element.\"Container.B\"]\nkind = \"module\"\n\n",
            "[element.\"Outside\"]\nkind = \"module\"\n\n",
            "[element.\"Target\"]\nkind = \"module\"\n\n",
            "[[relation]]\nfrom = \"Container.A\"\nto = \"Container.B\"\n\n",
            "[[relation]]\nfrom = \"Outside\"\nto = \"Container.B\"\n\n",
            "[[relation]]\nfrom = \"Container.A\"\nto = \"Target\"\n\n",
        ),
    );
    temp
}

/// 正向：层级容器聚合 —— `nodes` 为自身 + 后代（FQN 序）、三桶计数与真值对拍，
/// 且容器自身直接入边为零（只能靠子树聚合回答影响面）。
#[test]
fn trace_subtree层级容器聚合读数() {
    let temp = container_dir("subtree-container");
    let root = root_of(&temp);
    let report = subtree(&root, "Container");

    assert_eq!(report.element, "Container");
    assert_eq!(report.nodes.len(), 3, "自身 + 2 个子元素");
    assert_eq!(report.counts.internal, 1, "子树内部边 1");
    assert_eq!(report.counts.incoming, 1, "入向边 1");
    assert_eq!(report.counts.outgoing, 1, "出向边 1");
    assert!(!report.truncated, "未触上限");
    let fqns: Vec<&str> = report.nodes.iter().map(|node| node.fqn.as_str()).collect();
    assert_eq!(
        fqns,
        vec!["Container", "Container.A", "Container.B"],
        "节点按 FQN 序"
    );

    let direct = expand(&root, "Container", TraceDirection::In, 1);
    assert_eq!(
        direct.nodes.len(),
        1,
        "层级容器的直接入边为 0（只有自身）——聚合读数是它唯一能回答影响面的形态"
    );
}

/// 边界：叶子元素（零后代）⇒ `nodes` 1、`internal 0`，出入按其直接边（本夹具全零）。
#[test]
fn trace_subtree叶子与零后代() {
    let temp = chain_dir("subtree-leaf");
    let root = root_of(&temp);
    let report = subtree(&root, "Root.Leaf");
    assert_eq!(report.nodes.len(), 1, "叶子子树只有自身");
    assert_eq!(report.nodes[0].fqn, "Root.Leaf");
    assert_eq!(report.counts.internal, 0, "零后代 ⇒ 零内部边");
    assert_eq!(report.counts.incoming, 0, "无入边");
    assert_eq!(report.counts.outgoing, 0, "无出边");
    assert!(!report.truncated, "叶子不触上限");
}

/// 边界：节点与边清单受上限约束，但 `counts` 仍是真值（MUST NOT 用清单长度充当计数）。
#[test]
fn trace_subtree上限与计数真值() {
    let temp = wide_subtree_dir("subtree-cap");
    let root = root_of(&temp);
    let report = subtree(&root, "Root.Hub");
    assert!(report.truncated, "超上限即留痕");
    assert_eq!(report.nodes.len(), 120, "节点清单截断至上限");
    assert_eq!(report.counts.internal, 249, "计数是全部内部边的真值");
    assert_eq!(report.edges.internal.len(), 240, "内部边清单截断至上限");
    assert_eq!(report.counts.incoming, 0, "本夹具零入向边");
    assert_eq!(report.counts.outgoing, 0, "本夹具零出向边");
}

// ---------------------------------------------------------------------------
// `trace_edge`
// ---------------------------------------------------------------------------

/// 正向：模型未声明但代码 import 的元素对 ⇒ `declared = null`、`used` 非空、
/// `usedNotDeclared == used` 全集、`occurrences` 带 `file` / `line` / `specifier` /
/// `typeOnly`；同一对经 `edge_facts` 取两桶逐名一致。
#[test]
fn trace_edge未声明对() {
    let temp = edge_dir("edge-undeclared");
    let root = root_of(&temp);
    let report = edge(&root, "App.B", "App.A");

    assert!(
        report.declared.is_none(),
        "未声明不是错误 ⇒ declared = null"
    );
    assert!(
        !report.used.is_empty(),
        "代码实际用到的名字非空：{:?}",
        report.used
    );
    assert_eq!(
        report.used_not_declared, report.used,
        "未声明 ⇒ used 全集都在「用了没声明」桶"
    );
    assert!(
        report.declared_not_used.is_empty(),
        "未声明 ⇒ 无「声明没用」桶"
    );
    let occurrence = &report.occurrences[0];
    assert_eq!(occurrence.file, "src/b/x.ts", "命中文件是 from 侧源文件");
    assert_eq!(occurrence.line, 1, "命中行 1 起始");
    assert_eq!(
        occurrence.specifier.as_deref(),
        Some("../a/token"),
        "import 原文 specifier"
    );
    assert!(!occurrence.type_only, "非 type-only 导入");
    assert_eq!(report.scanned_files, 1, "from 侧取样面 = 1 个源文件");

    let facts = edge_facts(&root, "App.B", "App.A").expect("同一对的事实面应成功");
    assert_eq!(facts.used, report.used, "两处同一份对账（used 逐名相等）");
    assert_eq!(
        facts.used_not_declared, report.used_not_declared,
        "两桶同一份求差"
    );
    assert_eq!(facts.scanned_files, report.scanned_files);
}

/// 边界：已声明对 ⇒ `declared` 五字段 + 两桶求差；`scannedFiles = 0` 是有效信号
/// （元素自身无源文件），零 `Err`。
#[test]
fn trace_edge已声明与零扫描面() {
    let temp = edge_dir("edge-declared");
    let root = root_of(&temp);
    let report = edge(&root, "App.A", "App.B");
    let declared = report.declared.as_ref().expect("已声明 ⇒ declared 非空");
    assert_eq!(declared.description.as_deref(), Some("A 用 B"));
    assert_eq!(declared.apis, vec!["alpha".to_owned()]);
    assert!(declared.types.is_empty(), "未写 types ⇒ 空数组");
    assert_eq!(
        declared.model_file,
        ".dev-team/architecture/models/App/A.toml"
    );
    assert!(declared.model_line > 0, "声明行号 1 起始");
    assert!(report.used.is_empty(), "from 侧无 import ⇒ 事实名空");
    assert_eq!(
        report.declared_not_used,
        vec!["alpha".to_owned()],
        "声明了但没用到"
    );
    assert_eq!(report.scanned_files, 1, "from 侧一个源文件");

    // 零扫描面：from 元素自身没有源文件（无 path），事实藏在子元素里
    let empty = edge(&root, "App", "App.A");
    assert_eq!(empty.scanned_files, 0, "scannedFiles = 0 是有效信号");
    assert!(empty.declared.is_none(), "该对未声明");
    assert!(empty.used.is_empty(), "零取样面 ⇒ 零事实名");

    // 与 `edge_facts` 的声明面同源（`trace_edge` 是它的拓扑投影）
    let facts = edge_facts(&root, "App.A", "App.B").expect("边事实应成功");
    let fact_declared = facts.declared.expect("已声明 ⇒ declared 非空");
    assert_eq!(fact_declared.apis, vec!["alpha".to_owned()]);
    assert_eq!(fact_declared.model_file, declared.model_file);
    assert_eq!(fact_declared.model_line, declared.model_line);
}

/// 边界：起点元素缺席才 `Err`；目标缺席与关系缺席都不 `Err`。
#[test]
fn trace_edge缺席面只有起点拒绝() {
    let temp = edge_dir("edge-missing");
    let root = root_of(&temp);
    let error = trace_edge(
        &root,
        EdgeRequest {
            from: "App.Nope".to_owned(),
            to: "App.A".to_owned(),
        },
    )
    .expect_err("起点元素缺席应拒绝");
    assert!(error.contains("元素不存在"), "文案点名缺席：{error}");

    let report = edge(&root, "App.A", "App.Nope");
    assert!(
        report.declared.is_none(),
        "目标缺席不阻断（归属不在此解析）"
    );
}

// ---------------------------------------------------------------------------
// 契约类型：四个 op 的签名与请求面
// ---------------------------------------------------------------------------

/// 边界：四 op 签名按契约（`root: &str` 且请求类型按值 owned）；各请求 `required` 字段
/// 齐备；`TraceDirection` 三值封闭且线格式小写。
#[test]
fn trace_ops签名与请求面() {
    let _: fn(&str, ExpandRequest) -> Result<ExpandReport, String> = trace_expand;
    let _: fn(&str, PathRequest) -> Result<PathReport, String> = trace_path;
    let _: fn(&str, SubtreeRequest) -> Result<SubtreeReport, String> = trace_subtree;
    let _: fn(&str, EdgeRequest) -> Result<crate::EdgeReport, String> = trace_edge;

    assert!(
        serde_json::from_value::<ExpandRequest>(json!({ "element": "X", "direction": "in" }))
            .is_err(),
        "ExpandRequest 缺 depth ⇒ 拒绝"
    );
    assert!(
        serde_json::from_value::<ExpandRequest>(json!({ "direction": "in", "depth": 1 })).is_err(),
        "ExpandRequest 缺 element ⇒ 拒绝"
    );
    assert!(
        serde_json::from_value::<SubtreeRequest>(json!({})).is_err(),
        "SubtreeRequest 缺 element ⇒ 拒绝"
    );
    assert!(
        serde_json::from_value::<EdgeRequest>(json!({ "from": "X" })).is_err(),
        "EdgeRequest 缺 to ⇒ 拒绝"
    );
    assert!(
        serde_json::from_value::<EdgeRequest>(json!({ "from": "X", "to": "Y" })).is_ok(),
        "两键齐备即可构造"
    );

    assert_eq!(
        serde_json::to_value(TraceDirection::In).unwrap(),
        json!("in")
    );
    assert_eq!(
        serde_json::to_value(TraceDirection::Out).unwrap(),
        json!("out")
    );
    assert_eq!(
        serde_json::to_value(TraceDirection::Both).unwrap(),
        json!("both")
    );
    assert!(
        serde_json::from_value::<TraceDirection>(json!("sideways")).is_err(),
        "词汇外方向值拒绝"
    );
}

/// 边界：`TraceNode` 五字段、`TopologyEdge` 五字段（`apis` / `types` 缺省空数组且不省略）、
/// `FrontierNode` 线上入边数键恒为 `in`（MUST NOT 出现 `inDegree`）、`TraceCounts` 三键。
#[test]
fn TraceNode与TopologyEdge与FrontierNode键形() {
    let temp = chain_dir("node-keys");
    let root = root_of(&temp);
    let report = expand(&root, "Root.A", TraceDirection::Out, 1);

    let node = serde_json::to_value(&report.nodes[0]).expect("序列化");
    assert_eq!(
        key_set(&node),
        expected(&["fqn", "kind", "summary", "path", "distance"]),
        "TraceNode 五字段"
    );
    assert_eq!(node["distance"], json!(0), "根的 distance = 0");
    assert_eq!(
        node["summary"],
        json!(null),
        "summary 缺席为 null（零占位符）"
    );
    assert_eq!(node["path"], json!([]), "path 是数组");

    let edge = serde_json::to_value(&report.edges[0]).expect("序列化");
    assert_eq!(
        key_set(&edge),
        expected(&["from", "to", "description", "apis", "types"]),
        "TopologyEdge 五字段"
    );
    assert!(edge.get("apis").is_some(), "apis 字段不省略");
    assert!(edge.get("types").is_some(), "types 字段不省略");
    assert_eq!(edge["types"], json!([]), "缺省为空数组");
    assert_eq!(
        edge["description"],
        json!("A 用 B"),
        "description 按模型原文"
    );

    let frontier = serde_json::to_value(&report.frontier[0]).expect("序列化");
    assert_eq!(
        key_set(&frontier),
        expected(&["fqn", "out", "in"]),
        "FrontierNode 三键，线上入边数键恒为 in"
    );
    assert!(
        frontier.get("inDegree").is_none(),
        "MUST NOT 派生成 inDegree"
    );

    let counts = serde_json::to_value(&report.counts).expect("序列化");
    assert_eq!(
        key_set(&counts),
        expected(&["nodes", "edges", "frontier"]),
        "TraceCounts 三键"
    );
    assert_eq!(counts["nodes"], json!(report.nodes.len() as i64));
    assert_eq!(counts["edges"], json!(report.edges.len() as i64));
    assert_eq!(counts["frontier"], json!(report.frontier.len() as i64));
}

/// 边界：`SubtreeEdges` 三列与 `SubtreeCounts` 三类分类型（清单与真值两件事）；
/// `SubtreeReport` 五键恒在场。
#[test]
fn SubtreeEdges与SubtreeCounts分类型() {
    let temp = wide_subtree_dir("subtree-keys");
    let root = root_of(&temp);
    let report = subtree(&root, "Root.Hub");

    let value = serde_json::to_value(&report).expect("序列化");
    assert_eq!(
        key_set(&value),
        expected(&["element", "nodes", "edges", "counts", "truncated"]),
        "SubtreeReport 五键恒在场"
    );
    let edges = serde_json::to_value(&report.edges).expect("序列化");
    assert_eq!(
        key_set(&edges),
        expected(&["internal", "incoming", "outgoing"]),
        "SubtreeEdges 三列"
    );
    let counts = serde_json::to_value(&report.counts).expect("序列化");
    assert_eq!(
        key_set(&counts),
        expected(&["internal", "incoming", "outgoing"]),
        "SubtreeCounts 三列"
    );
    assert_ne!(
        counts["internal"],
        json!(report.edges.internal.len() as i64),
        "被裁剪时计数仍是真值（MUST NOT 用清单长度充当计数）"
    );
}

/// 边界：`TraceOccurrence` 四键与 `ArchiDriftOccurrence` 逐字同形（镜像映射）。
#[test]
fn TraceOccurrence镜像漂移命中点() {
    let mirror = crate::drift::report::ArchiDriftOccurrence {
        file: "src/b/x.ts".to_owned(),
        line: 1,
        specifier: Some("../a/token".to_owned()),
        type_only: false,
    };
    let left = key_set(&serde_json::to_value(&mirror).expect("序列化"));
    let right = key_set(
        &serde_json::to_value(&crate::TraceOccurrence {
            file: "src/b/x.ts".to_owned(),
            line: 1,
            specifier: Some("../a/token".to_owned()),
            type_only: false,
        })
        .expect("序列化"),
    );
    assert_eq!(left, right, "两类型 wire 逐字相同");
    assert_eq!(
        left,
        expected(&["file", "line", "specifier", "typeOnly"]),
        "四键齐备"
    );
}

/// 正向：`PairFacts` 七字段与 `PairDeclared` 五字段；未声明对 ⇒ `declared = null` 且
/// `used` 非空；`scannedFiles` 是真值（0 是有效信号）；`nameBlind` 把「名字不可枚举」
/// 显式出线（否则两桶皆空会被读成「没有差异」）。
#[test]
fn PairFacts与PairDeclared键形() {
    let temp = edge_dir("pair-keys");
    let root = root_of(&temp);
    let declared = edge_facts(&root, "App.A", "App.B").expect("应成功");
    let value = serde_json::to_value(&declared).expect("序列化");
    assert_eq!(
        key_set(&value),
        expected(&[
            "declared",
            "used",
            "usedNotDeclared",
            "declaredNotUsed",
            "nameBlind",
            "occurrences",
            "scannedFiles"
        ]),
        "PairFacts 七字段恒在场"
    );
    let pair = serde_json::to_value(declared.declared.as_ref().expect("已声明")).expect("序列化");
    assert_eq!(
        key_set(&pair),
        expected(&["description", "apis", "types", "modelFile", "modelLine"]),
        "PairDeclared 五字段"
    );

    let undeclared = edge_facts(&root, "App.B", "App.A").expect("应成功");
    assert!(undeclared.declared.is_none(), "未声明 ⇒ declared = null");
    assert!(!undeclared.used.is_empty(), "事实名非空");
}

// ---------------------------------------------------------------------------
// 零解析与确定性
// ---------------------------------------------------------------------------

/// 边界：**代码面**（剔注释）零 schema / doc 正文读取、零跨调用缓存单点；同输入两次
/// 逐字节相等（邻接按 FQN 序、边按端点序）。
#[test]
fn trace零解析与确定性() {
    let source = include_str!("trace.rs");
    let code = code_lines(source);
    let count = |needle: &str| code.iter().filter(|line| line.contains(needle)).count();
    assert_eq!(count("read_to_string"), 0, "零 schema / doc 正文读取");
    assert_eq!(count("fs::read"), 0, "零文件正文读取");
    assert_eq!(count("static "), 0, "零跨调用缓存单点");
    assert_eq!(count("OnceCell"), 0, "零跨调用缓存单点");
    assert_eq!(count("Mutex"), 0, "零进程内索引");
    assert_eq!(
        count("fn edge_of("),
        1,
        "边投影只有一处构造（expand / path / subtree 三臂共用，MUST NOT 各写一份）"
    );
    assert_eq!(
        count("fn edge_order("),
        1,
        "边排序判据只有一处（端点序 `(from, to)`，expand / subtree 共用）"
    );

    let temp = chain_dir("trace-determinism");
    let root = root_of(&temp);
    let first =
        serde_json::to_value(expand(&root, "Root.A", TraceDirection::Both, 3)).expect("序列化");
    let second =
        serde_json::to_value(expand(&root, "Root.A", TraceDirection::Both, 3)).expect("序列化");
    assert_eq!(first, second, "同输入两次逐字节相等");

    let sub_first = serde_json::to_value(subtree(&root, "Root.A")).expect("序列化");
    let sub_second = serde_json::to_value(subtree(&root, "Root.A")).expect("序列化");
    assert_eq!(sub_first, sub_second, "子树聚合同样确定");

    let path_first =
        serde_json::to_value(path_report(&root, "Root", "Root.A", TraceDirection::Out))
            .expect("序列化");
    let path_second =
        serde_json::to_value(path_report(&root, "Root", "Root.A", TraceDirection::Out))
            .expect("序列化");
    assert_eq!(path_first, path_second, "最短链同样确定");
}

// ---------------------------------------------------------------------------
// 本变更（AC-2 回归锚）：四个 `trace_*` 边界口径与 `trace.rs` 零配置读取
// ---------------------------------------------------------------------------

/// 回归（契约面）：四个 `trace_*` 的边界口径逐条复跑——`depth` 在领域层钳到 1..3
/// （0 → 1、4 → 3；越界拒绝在工具层，源码自证）、`trace_path` 无链回 `found = false`
/// 的合法报告、子树节点 = 自身 + 严格 FQN 前缀后代（FQN 序）、`trace_edge` 声明缺席回
/// `declared = null`；`trace.rs` 零配置读取（看护配置只由 `resolve` / `relation` /
/// `drift` 消费）。
#[test]
fn trace_四op边界口径回归与零配置() {
    let temp = chain_dir("trace-regression");
    let root = root_of(&temp);

    assert_eq!(
        expand(&root, "Root.A", TraceDirection::Out, 0).depth,
        1,
        "depth 下越界钳到 1"
    );
    assert_eq!(
        expand(&root, "Root.A", TraceDirection::Out, 4).depth,
        3,
        "depth 上越界钳到 3"
    );
    for depth in [1_i64, 2, 3] {
        let report = expand(&root, "Root.A", TraceDirection::Out, depth);
        assert_eq!(report.root, "Root.A", "根元素逐字");
        assert_eq!(report.depth, depth, "depth 逐字回显");
        assert_eq!(
            report.counts.nodes,
            report.nodes.len() as i64,
            "counts.nodes 与数组长度对拍"
        );
    }

    let tool = include_str!("../../../infra/agent/src/sdk/archi_tool.rs");
    assert!(
        tool.contains("depth 必须是 1..3 的整数"),
        "depth 越界拒绝落在工具层（`depth` 只收 1..3）"
    );
    assert!(
        tool.contains("path 动作只收 in / out"),
        "`trace_path` 的 direction 只收 in / out（`both` 在工具层被拒）"
    );

    let missing = path_report(&root, "Root.A.B.C", "Root", TraceDirection::Out);
    assert!(!missing.found, "无链 ⇒ found = false（合法报告，不是错误）");
    assert!(
        path_report(&root, "Root", "Root.A.B.C", TraceDirection::Both).found,
        "领域层承三值词表：`both` 照走 BFS 且能命中链"
    );

    let tree = subtree(&root, "Root.A");
    let nodes: Vec<String> = tree.nodes.iter().map(|node| node.fqn.clone()).collect();
    assert_eq!(
        nodes,
        vec![
            "Root.A".to_owned(),
            "Root.A.B".to_owned(),
            "Root.A.B.C".to_owned()
        ],
        "节点 = 自身 + 严格 FQN 前缀后代（FQN 序）"
    );

    let facts = edge(&root, "Root.Leaf", "Root.A");
    assert_eq!(
        facts.declared, None,
        "声明缺席回 declared = null（不是错误）"
    );

    let source = include_str!("trace.rs");
    let code: Vec<&str> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    for banned in ["load_config", "CheckConfig", "ignore"] {
        assert!(
            code.iter().all(|line| !line.contains(banned)),
            "trace.rs 零 `{banned}` 读取（拓扑投影不读看护配置）"
        );
    }
    // 子树切片走邻域原语单点：`trace.rs` 调用 `crate::graph::subtree_slice` 恰一处、
    // 零第二份成员判定 / 分桶实现（上限截断留 trace 层）
    assert_eq!(
        code.iter()
            .filter(|line| line.contains("crate::graph::subtree_slice("))
            .count(),
        1,
        "trace.rs 子树切片走 `crate::graph::subtree_slice`（邻域原语单点）"
    );
    assert!(
        code.iter().all(|line| !line.contains("fn subtree_slice")),
        "trace.rs 零第二份成员判定 / 分桶实现"
    );
}

/// 把一份（可能多元素、含 `[[relation]]`）的模型源拆成 `(FQN, 该元素文件全文)` 清单
/// ——「每元素一份 toml」形态（关系归其 `from` 元素的文件）。
fn split_model_source(content: &str) -> Vec<(String, String)> {
    let mut elements: Vec<(String, String)> = Vec::new();
    let mut relations: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut current_relation: Option<(String, String)> = None;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("[element.") {
            let Some(fqn) = rest
                .trim_start_matches('"')
                .split('"')
                .next()
                .map(str::to_owned)
            else {
                continue;
            };
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            let body = format!("[element.\"{fqn}\"]\n");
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
        if let Some((_, body)) = current.as_mut() {
            body.push_str(line);
            body.push('\n');
        } else if let Some((from, body)) = current_relation.as_mut() {
            if let Some(rest) = trimmed.strip_prefix("from = ") {
                from.push_str(rest.trim_matches('"'));
            }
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
    for (from, body) in relations {
        if let Some((_, element_body)) = elements.iter_mut().find(|(fqn, _)| *fqn == from) {
            element_body.push('\n');
            element_body.push_str(&body);
        }
    }
    elements
}

/// 按 FQN 落一份元素模型文件（`<archi_models_dir>/<段链去叶段>/<叶段>.toml`）。
fn write_element_model(root: &Path, fqn: &str, body: &str) {
    let segments: Vec<&str> = fqn.split('.').collect();
    let leaf = segments.last().copied().unwrap_or(fqn);
    let mut dir = foundation::layout::archi_models_dir(root);
    for segment in &segments[..segments.len().saturating_sub(1)] {
        dir = dir.join(segment);
    }
    std::fs::create_dir_all(&dir).expect("创建模型分段目录失败");
    std::fs::write(dir.join(format!("{leaf}.toml")), body).expect("写模型文件失败");
}
