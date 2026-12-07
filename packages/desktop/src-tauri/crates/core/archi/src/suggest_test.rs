//! `suggest` 的单元测试：五档可命名判据逐档正例、召回边界（零候选 / 父容器不霸榜 /
//! 复合错法 / 前缀段全等硬闸）、段序列归一（不拆驼峰 / 分隔符族 / 空段退化）、三键确定性序
//! 与上限、`block` 行形与摘要预算、`Candidate` 构造与两常量单点。
//!
//! 零 mock：`near` 只吃 `&Model`、`block` 只吃 `&[Candidate]`——语料在测试内以内存
//! `Model` 快照构造（真实 54 FQN + `summary` 原文，含仓库真实错拼元素
//! `Desktop.Components.Standard.Dailog` 与摘要恰 61 字符的 `Backend.Infra.ArchiRuntime`），
//! 零 fs / 零解析 / 零进程边界 / 零环境变量。

use std::collections::{BTreeMap, BTreeSet};

use crate::dto::{ApiStatus, ElementKind, GateTier};
use crate::model::{Element, Model};
use crate::suggest::{block, near, Candidate, MAX_CANDIDATES, SUMMARY_BUDGET};

// ---------------------------------------------------------------------------
// 语料夹具：真实 54 FQN + `summary` 原文（内存快照，不经读盘）
// ---------------------------------------------------------------------------

const CORPUS: [(&str, &str); 54] = [
    ("Backend", "Rust 后端分层：领域引擎、适配器、应用壳与构建工具"),
    ("Desktop", "React 前端：页壳、视图与共享组件"),
    ("Backend.Core", "与基础设施无关的领域与流程引擎层"),
    ("Backend.Core.Foundation", "工作区路径与目录布局派生的唯一来源"),
    ("Backend.Core.Config", "工作区配置的读取与校验边界"),
    ("Backend.Core.Workflow", "相位表、角色提示词与流程写面"),
    ("Backend.Core.Archi", "架构模型的解析、图投影与检索语料"),
    (
        "Backend.Core.Orchestration",
        "变更流程推进器：步骤循环、路由与归档",
    ),
    ("Backend.Core.Agent", "agent 会话的领域契约与词表"),
    ("Backend.Core.Checks", "测试报告语义与检查结论的领域规则"),
    (
        "Backend.Core.Notification",
        "通知词表与扇出点（渠道中立，零基础设施依赖）",
    ),
    (
        "Backend.Infra",
        "外部系统适配层：进程、本地库、版本控制、文件监视、agent 运行时与门禁执行体",
    ),
    (
        "Backend.Infra.AgentRuntime",
        "rig 驱动的 agent 会话运行时与工具沙箱",
    ),
    (
        "Backend.Infra.ArchiRuntime",
        "架构漂移门禁执行体 + 生成物写盘单点：取输入、调判定、落报告、派生结论，并承担生成物（及报告）两处 dumb IO 落盘",
    ),
    (
        "Backend.Infra.ChecksRuntime",
        "静态检查、测试执行与突变三类门禁的执行体：起子进程、收结果工件、落报告树并派生门禁载荷",
    ),
    ("Backend.Infra.Exec", "子进程执行边界：argv 直传与输出流"),
    ("Backend.Infra.Store", "native_db 本地库边界（按工作区分文件）"),
    ("Backend.Infra.VcsRuntime", "git 操作适配：工作树、提交与 rebase"),
    ("Backend.Infra.Watch", "文件系统变更监视（notify）适配器"),
    ("Backend.Shell", "Tauri 壳：IPC 命令面、端口装配与绑定导出"),
    ("Backend.Tools", "构建期工具 crate 容器"),
    (
        "Backend.Tools.ExportBindings",
        "把 IPC 类型导出为前端 TypeScript 绑定",
    ),
    ("Desktop.Shell", "页壳：入口、路由表与侧栏装配"),
    ("Desktop.Views", "路由挂载的页面集合"),
    ("Desktop.Views.AgentDebug", "agent 调试页：运行表单、历史与实况流"),
    ("Desktop.Views.Agents", "agent 实例与供应商配置页"),
    (
        "Desktop.Views.Architecture",
        "架构页：文件树 / 元素树 / 契约三视图、画布与元素信息面板",
    ),
    ("Desktop.Views.Changes", "变更页：列表、详情与编排容器"),
    (
        "Desktop.Views.Changes.Flow",
        "变更详情流程图：节点、运行控制与产物抽屉",
    ),
    (
        "Desktop.Views.Changes.Renderers",
        "产物渲染器注册表与兜底呈现",
    ),
    (
        "Desktop.Views.Changes.Agent",
        "变更详情右栏的 agent 对话面板",
    ),
    (
        "Desktop.Views.Config",
        "工作区配置页（基本项、测试与写保护）",
    ),
    (
        "Desktop.Views.DbInspector",
        "本地库检视页（表与记录浏览）",
    ),
    (
        "Desktop.Views.Explores",
        "探索页：列表、详情与对话编排",
    ),
    ("Desktop.Views.Info", "基础信息页：工作区概况与代码统计"),
    ("Desktop.Views.Welcome", "空工作区引导页"),
    ("Desktop.Components", "跨视图复用的组件集合"),
    ("Desktop.Components.Agent", "agent 会话组件的统一出口"),
    (
        "Desktop.Components.Agent.AgentBlocks",
        "消息块与工具块的呈现",
    ),
    (
        "Desktop.Components.Agent.AgentError",
        "会话错误行的呈现",
    ),
    (
        "Desktop.Components.Agent.AgentInput",
        "会话输入框与提交交互",
    ),
    (
        "Desktop.Components.Agent.AgentMessages",
        "消息列表组装与滚动",
    ),
    (
        "Desktop.Components.Agent.AgentSessionView",
        "整段会话视图（含命令面类型驱动的状态）",
    ),
    (
        "Desktop.Components.Agent.SessionPanel",
        "会话面板骨架（头区动作 / 状态行 / 历史清单 / 折叠窄条，两处会话面共用）",
    ),
    (
        "Desktop.Components.Agent.ToolCards",
        "工具调用卡片的专门呈现",
    ),
    (
        "Desktop.Components.Standard",
        "通用交互组件集合（对话框、抽屉、分页、选择、组合框）",
    ),
    (
        "Desktop.Components.Standard.Dailog",
        "模态对话框外壳",
    ),
    (
        "Desktop.Components.Standard.Drawer",
        "抽屉面板外壳",
    ),
    (
        "Desktop.Components.Standard.Pagination",
        "分页控件",
    ),
    ("Desktop.Components.Standard.Select", "下拉选择控件"),
    (
        "Desktop.Components.Standard.Combobox",
        "可选可填组合框（自由输入 + 建议清单）",
    ),
    (
        "Desktop.Components.Standard.Tooltip",
        "文本气泡（原语层 Tooltip 的业务封装）",
    ),
    ("Desktop.Components.Ui", "shadcn 原语层，恒为被依赖方"),
    (
        "Desktop.GeneratedBindings",
        "IPC 命令面与出线 DTO 的 TypeScript 投影（tauri-specta 生成，勿手改）",
    ),
];

/// 元素构造器（复用 `search_test.rs` 的形制）。
fn element(fqn: &str, summary: Option<&str>) -> Element {
    Element {
        fqn: fqn.to_owned(),
        kind: ElementKind::Module,
        gate: GateTier::Off,
        api: ApiStatus::None,
        entry: None,
        path: Vec::new(),
        doc: None,
        summary: summary.map(str::to_owned),
        metadata: BTreeMap::new(),
        file: ".dev-team/architecture/graph/model/01-core.toml".to_owned(),
        line: 1,
    }
}

/// 合成模型（零关系：候选面只吃元素表）。
fn model_of(pairs: &[(&str, &str)]) -> Model {
    Model {
        elements: pairs
            .iter()
            .map(|(fqn, summary)| element(fqn, Some(summary)))
            .collect(),
        relations: Vec::new(),
    }
}

/// 真实语料快照。
fn corpus() -> Model {
    model_of(&CORPUS)
}

/// 取语料里某元素的摘要原文（缺席即测试自身缺陷）。
fn summary_of<'a>(model: &'a Model, fqn: &str) -> &'a str {
    model
        .element(fqn)
        .and_then(|element| element.summary.as_deref())
        .unwrap_or_else(|| panic!("语料应含 {fqn} 的摘要"))
}

fn candidate(fqn: &str, summary: Option<&str>) -> Candidate {
    Candidate {
        fqn: fqn.to_owned(),
        summary: summary.map(str::to_owned),
    }
}

/// 候选 FQN 序列（断言只看 FQN：档号不进呈现面）。
fn fqns(candidates: &[Candidate]) -> Vec<String> {
    candidates
        .iter()
        .map(|candidate| candidate.fqn.clone())
        .collect()
}

/// 代码行（剔注释）：可见性与「不进线面」断言只看代码面，文档里的示例不算实现。
fn code_lines(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect()
}

/// 取候选行里的摘要段（`  <FQN> —— <summary>` 的第二段）。
fn rendered_summary(line: &str) -> &str {
    line.split_once(" —— ")
        .unwrap_or_else(|| panic!("摘要段应在场：{line:?}"))
        .1
}

// ---------------------------------------------------------------------------
// 五档判据（逐档独立判定、取最低档）
// ---------------------------------------------------------------------------

/// 正向：归一后全等（大小写 / 路径分隔符 / 尾分隔符差异）⇒ 只出自身一条。
#[test]
fn near档0归一后全等只出自身一条() {
    let model = corpus();
    for (query, expected) in [
        ("backend.core.archi", "Backend.Core.Archi"),
        ("Backend/Infra/ArchiRuntime", "Backend.Infra.ArchiRuntime"),
        ("Backend.Core.Archi.", "Backend.Core.Archi"),
    ] {
        let found = near(&model, query);
        assert_eq!(found.len(), 1, "{query}：归一后全等只出自身一条：{found:?}");
        assert_eq!(found[0].fqn, expected, "{query}：首条候选");
    }
}

/// 边界：档 0 只认归一后全等，不认「看起来一样」——少 / 多一个尾字符落到档 2 / 档 3，
/// 输入本身永不进候选（零隐式解析）。
#[test]
fn near档0与非档0的界只认归一后全等() {
    let model = corpus();
    for query in ["Backend.Core.Arch", "Backend.Core.ArchiX"] {
        let found = near(&model, query);
        assert!(!found.is_empty(), "{query}：应命中最邻近元素");
        assert_eq!(
            found[0].fqn, "Backend.Core.Archi",
            "{query}：首条候选（真前缀 / 单字符替换）"
        );
        assert!(
            found.iter().all(|candidate| candidate.fqn != query),
            "{query}：输入本身不是模型元素，不进候选"
        );
    }
}

/// 正向：档 1 = 输入段序列是候选段序列的子序列；段链不成子序列 ⇒ 零候选。
#[test]
fn near档1输入段序列是候选子序列() {
    let model = corpus();
    let found = near(&model, "Backend.Archi");
    assert_eq!(
        fqns(&found),
        vec!["Backend.Core.Archi"],
        "多余段数 1 的唯一候选"
    );
    assert!(
        near(&model, "Backend.Infra.Archi.Agent").is_empty(),
        "archi / agent 段链不成子序列 ⇒ 零候选"
    );
}

/// 边界：单段输入的末段**全等**走档 1（最低档），档 4 不重复出线。
#[test]
fn near档1单段末段全等() {
    let model = corpus();
    assert_eq!(
        fqns(&near(&model, "ArchiRuntime")),
        vec!["Backend.Infra.ArchiRuntime"],
        "单段末段全等 ⇒ 恰一条"
    );
    assert_eq!(
        fqns(&near(&model, "Store")),
        vec!["Backend.Infra.Store"],
        "单段末段全等 ⇒ 恰一条"
    );
}

/// 边界：单段输入等于容器自身 ⇒ 容器以档 0 占首位，其余按「多余段数 → FQN 序」。
#[test]
fn near单段命中容器自身时容器居首() {
    let found = near(&corpus(), "Backend");
    assert_eq!(
        fqns(&found),
        vec!["Backend", "Backend.Core", "Backend.Infra"],
        "容器档 0 在前，余段 1 的两条按 FQN 字典序占满余下名额"
    );
}

/// 正向：档 2 = 段数相等 + 前缀段全等 + 末段真前缀；末段相等不属真前缀（走档 0）。
#[test]
fn near档2段数相等加末段真前缀() {
    let model = corpus();
    assert_eq!(
        fqns(&near(&model, "Backend.Inf")),
        vec!["Backend.Infra"],
        "末段真前缀 ⇒ 恰一条"
    );
    let equal = near(&model, "Backend.Infra");
    assert!(!equal.is_empty(), "容器自身应在候选内：{equal:?}");
    assert_eq!(
        equal[0].fqn, "Backend.Infra",
        "末段相等 ⇒ 档 0 出线（不是真前缀）"
    );
}

/// 正向：档 3 = 同前缀段 + 末段 Damerau ≤ 1（单字符替换 + 相邻换位各一例）。
#[test]
fn near档3单字符替换与相邻换位() {
    let model = corpus();
    assert_eq!(
        fqns(&near(&model, "Backend.Infa")),
        vec!["Backend.Infra"],
        "单字符替换 ⇒ 恰一条"
    );
    assert_eq!(
        fqns(&near(&model, "Desktop.Components.Standard.Dialog")),
        vec!["Desktop.Components.Standard.Dailog"],
        "仓库真实错拼：相邻换位计 1（Levenshtein 会判 2 而漏命中）"
    );
}

/// 正向：档 4 = 单段输入与候选末段相等或 Damerau ≤ 1。
#[test]
fn near档4单段末段拼写() {
    assert_eq!(
        fqns(&near(&corpus(), "ArchiRuntim")),
        vec!["Backend.Infra.ArchiRuntime"],
        "单段拼写错 ⇒ 唯一候选"
    );
}

/// 异常：档 4 只接单段输入，多段输入 MUST NOT 退化成「跟任何末段比」。
#[test]
fn near档4只接单段输入() {
    assert!(
        near(&corpus(), "Backend.Inf.ArchiRuntim").is_empty(),
        "多段 + 前缀段不匹配 ⇒ 零候选（档 4 不接手）"
    );
}

/// 边界：档 2 / 档 3 并存时取最低档、同元素只出一次；档号不进呈现面，故只钉首条与条数。
#[test]
fn near多档并存取最低档只出一次() {
    let found = near(&corpus(), "Backend.Infra.ArchiRuntim");
    assert_eq!(found.len(), 1, "同一元素只出一次：{found:?}");
    assert_eq!(found[0].fqn, "Backend.Infra.ArchiRuntime", "首条候选");
}

// ---------------------------------------------------------------------------
// 召回边界（有意不收，交给 `archi_search` 与薄概览兜底）
// ---------------------------------------------------------------------------

/// 异常：零候选四例——`Runtime` 与 `agentruntime` 相距 5，不因「包含该词」命中。
#[test]
fn near召回边界零候选四例() {
    let model = corpus();
    for query in ["Nonexistent", "xyzzy", "Foo", "Runtime"] {
        assert!(
            near(&model, query).is_empty(),
            "{query}：零候选（不按包含关系硬凑）"
        );
    }
}

/// 异常：父容器不霸榜——候选段少 ⇒ 档 1 不成立、段数不等 ⇒ 档 2 / 3 不成立、
/// 输入多段 ⇒ 档 4 不成立。
#[test]
fn near父容器不霸榜() {
    let query = "Backend.Infra.ArchiRuntim";
    let found = near(&corpus(), query);
    assert_eq!(found.len(), 1, "只出真正邻近的一条：{found:?}");
    assert_eq!(found[0].fqn, "Backend.Infra.ArchiRuntime");
    assert!(
        found
            .iter()
            .all(|candidate| candidate.fqn != "Backend.Infra"),
        "父容器不因段少霸榜"
    );
    assert!(
        found.iter().all(|candidate| candidate.fqn != query),
        "输入自身不进候选"
    );
}

/// 异常：复合错法四例零候选（放开「段数相等」才能接住，代价是父容器重新霸榜）。
#[test]
fn near复合错法四例零候选() {
    let model = corpus();
    for query in [
        "Backend.Infra.Archi.Runtme",
        "Desktop.Components.Agent.Message",
        "Backend.Inf.AgentRuntime",
        "ArchiRun",
    ] {
        assert!(
            near(&model, query).is_empty(),
            "{query}：有意的召回边界 ⇒ 零候选"
        );
    }
}

/// 异常：前缀段全等是硬闸——末段全等也不硬凑；同层真拼写错仍命中。
#[test]
fn near前缀段全等硬闸() {
    let model = corpus();
    assert!(
        near(&model, "Backend.Inf.AgentRuntime").is_empty(),
        "前缀段 backend/inf ≠ backend/infra ⇒ 零候选（末段全等也不硬凑）"
    );
    assert_eq!(
        fqns(&near(&model, "Backend.Infra.AgentRuntim")),
        vec!["Backend.Infra.AgentRuntime"],
        "同层真拼写错 ⇒ 命中"
    );
}

// ---------------------------------------------------------------------------
// 段序列归一与退化守卫
// ---------------------------------------------------------------------------

/// 正向：不拆驼峰（`ArchiRuntime` 是一段）——拆驼峰才会让 `runtime` 命中。
#[test]
fn near归一化不拆驼峰() {
    let model = corpus();
    assert_eq!(
        fqns(&near(&model, "archi")),
        vec!["Backend.Core.Archi"],
        "小写单段命中（不拆驼峰也不缺档）"
    );
    assert!(
        near(&model, "runtime").is_empty(),
        "拆驼峰才会命中 ArchiRuntime ⇒ 零候选"
    );
}

/// 边界：ASCII 小写 + 非字母数字一律作分隔（含 `\0` / 制表 / emoji 零特殊处理）。
#[test]
fn near归一化分隔符族与特殊字符() {
    let model = corpus();
    for query in [
        "BACKEND-INFRA-ARCHIRUNTIME",
        "Backend_Infra_ArchiRuntime",
        "Backend.Infra.\0ArchiRuntim",
        "Backend\tInfra\tArchiRuntim",
        "Backend🚀Infra🚀ArchiRuntim",
    ] {
        let found = near(&model, query);
        assert!(!found.is_empty(), "{query:?}：应有候选");
        assert_eq!(
            found[0].fqn, "Backend.Infra.ArchiRuntime",
            "{query:?}：首条候选（非字母数字一律作分隔）"
        );
    }
}

/// 异常：归一后零段 ⇒ 空表（空序列在数学上是任何序列的子序列，不设门会占满预算）。
#[test]
fn near空段序列退化守卫() {
    let model = corpus();
    for query in ["", "   ", ".", "/", "🚀", "\0"] {
        assert!(
            near(&model, query).is_empty(),
            "{query:?}：归一后零段 ⇒ 空表"
        );
    }
}

/// 边界：空模型是合法起点（零 panic）；超大模型线性现算、截到上限。
#[test]
fn near空模型与超大模型() {
    assert!(
        near(&Model::empty(), "Backend").is_empty(),
        "空模型 ⇒ 零候选、零 panic"
    );
    // 500 条末段全等（远超上限）——命中数必须超上限，否则本行断言不到截断
    let elements: Vec<Element> = (0..500)
        .map(|index| element(&format!("Mod{index:03}.Store"), None))
        .collect();
    let model = Model {
        elements,
        relations: Vec::new(),
    };
    assert_eq!(
        near(&model, "Store").len(),
        MAX_CANDIDATES,
        "500 元素模型 ⇒ 只出上限条"
    );
}

/// 边界：超长查询串不越界、不切字符；换行与点同权作分隔。
#[test]
fn near超长查询串不越界() {
    let model = corpus();
    let long = "a".repeat(1200);
    assert!(
        near(&model, &long).is_empty(),
        "1200 字符单段 ⇒ 零候选（不 panic、不越界切字符、不做短串对齐长串）"
    );
    let found = near(&model, "Backend\nInfra\nArchiRuntim");
    assert!(!found.is_empty(), "换行分隔 + 拼写错 ⇒ 应有候选");
    assert_eq!(
        found[0].fqn, "Backend.Infra.ArchiRuntime",
        "`\\n` 与 `.` 同权"
    );
}

// ---------------------------------------------------------------------------
// 三键确定性序、上限与纯函数性
// ---------------------------------------------------------------------------

/// 正向：次键「档 1 内多余段数」先于第三键「FQN 字典序」。
#[test]
fn near排序三键档1多余段数优先() {
    let found = near(&corpus(), "Core");
    assert_eq!(
        fqns(&found),
        vec!["Backend.Core", "Backend.Core.Agent", "Backend.Core.Archi"],
        "余段 1 先于 2，同余段按 FQN 字典序"
    );
}

/// 边界：同余段按 FQN 字节序——容器只因档 0 全等占首位，不因「段少」恒占首。
#[test]
fn near排序三键同余段按FQN字典序() {
    let found = near(&corpus(), "Backend.Infra");
    assert_eq!(
        fqns(&found),
        vec![
            "Backend.Infra",
            "Backend.Infra.AgentRuntime",
            "Backend.Infra.ArchiRuntime"
        ],
        "容器档 0 在前；同余段 1 的两条按 FQN 字节序"
    );
}

/// 边界：先排序后截断——第四条（同余段字典序第二名）缺席。
#[test]
fn near先排序后截断() {
    let found = near(&corpus(), "Agent");
    assert_eq!(found.len(), MAX_CANDIDATES, "截到上限条");
    assert_eq!(
        fqns(&found),
        vec![
            "Backend.Core.Agent",
            "Desktop.Components.Agent",
            "Desktop.Components.Agent.AgentBlocks"
        ],
        "余段 2 先于余段 3"
    );
    assert!(
        found
            .iter()
            .all(|candidate| candidate.fqn != "Desktop.Components.Agent.AgentError"),
        "第四条被截掉（不是「截完再排序」）"
    );
}

/// 边界：上限用常量表达——`MAX_CANDIDATES + 1` 个同名末段 ⇒ 恰上限条（零 `3` 字面量）。
#[test]
fn near上限锚常量不写字面量() {
    let elements: Vec<Element> = (0..=MAX_CANDIDATES)
        .map(|index| element(&format!("Mod{index}.Store"), None))
        .collect();
    let model = Model {
        elements,
        relations: Vec::new(),
    };
    assert_eq!(
        near(&model, "Store").len(),
        MAX_CANDIDATES,
        "改常量即改行为，逻辑零字面量"
    );
}

/// 边界：全序排序——逆声明序构造的同一批元素，输出逐字相等（零声明序 / 哈希序渗入）。
#[test]
fn near声明序无泄漏() {
    let mut reversed: Vec<(&str, &str)> = CORPUS.to_vec();
    reversed.reverse();
    assert_eq!(
        near(&model_of(&CORPUS), "Backend.Infra"),
        near(&model_of(&reversed), "Backend.Infra"),
        "正序 / 逆序构造的模型输出逐字相等"
    );
}

/// 边界：纯函数性——同输入连续两次逐字相等、独立构造的同内容模型亦相等（零缓存 / 零 `static`）。
#[test]
fn near纯函数性无缓存() {
    let model = corpus();
    let first = near(&model, "Backend.Infra");
    assert_eq!(
        first,
        near(&model, "Backend.Infra"),
        "同一 (model, query) 连续两次逐字相等"
    );
    assert_eq!(
        first,
        near(&corpus(), "Backend.Infra"),
        "内容相同而独立构造的模型输出亦相等"
    );
}

/// 边界：多档并存与档 1 / 档 4 语义重合的两样本，结果表内每个 FQN 至多出现一次。
#[test]
fn near同元素只出一次() {
    let model = corpus();
    for query in ["Backend.Infra.ArchiRuntim", "archi"] {
        let found = near(&model, query);
        let distinct: BTreeSet<&str> = found
            .iter()
            .map(|candidate| candidate.fqn.as_str())
            .collect();
        assert_eq!(
            distinct.len(),
            found.len(),
            "{query}：每 FQN 至多出现一次（取最低档出线）"
        );
    }
}

// ---------------------------------------------------------------------------
// `block`：行形、缩进与摘要预算
// ---------------------------------------------------------------------------

/// 正向：单条带摘要的行形逐字（两空格缩进、`——` 两侧各一空格、零尾随换行）。
#[test]
fn block单条带摘要逐字() {
    let line = block(&[candidate("App.Auth", Some("认证域"))]);
    assert_eq!(line, "  App.Auth —— 认证域", "候选行逐字");
    assert!(!line.ends_with('\n'), "零尾随换行");
}

/// 边界：摘要缺席 ⇒ 只出 FQN（零 `——`、零占位符）。
#[test]
fn block摘要缺席只出FQN() {
    let line = block(&[candidate("App.Auth", None)]);
    assert_eq!(line, "  App.Auth", "缺席 ⇒ 只出缩进 + FQN");
    assert!(!line.contains("——"), "零分隔符");
}

/// 异常：摘要为空串 / 纯空白 ⇒ 归入「缺席」（只判 `is_none` 会渲染出悬挂 `——`）。
#[test]
fn block摘要空白归入缺席() {
    for summary in ["", "   "] {
        let line = block(&[candidate("App.Auth", Some(summary))]);
        assert_eq!(line, "  App.Auth", "{summary:?}：空白等同缺席");
        assert!(!line.contains("——"), "{summary:?}：零悬挂分隔符");
    }
}

/// 边界：摘要渲染前 `trim()`，行内零双空格。
#[test]
fn block摘要首尾空白被裁剪() {
    let line = block(&[candidate("App.Auth", Some("  认证域  "))]);
    assert_eq!(line, "  App.Auth —— 认证域", "摘要取 trim 后的值");
    assert!(!line.trim_start().contains("  "), "行内零双空格：{line:?}");
}

/// 正向：多条 ⇒ 逐行、`\n` 连接、零尾随换行。
#[test]
fn block多条以换行连接() {
    let text = block(&[
        candidate("A", Some("甲")),
        candidate("B", None),
        candidate("C", Some("丙")),
    ]);
    assert_eq!(text.split('\n').count(), 3, "三条 ⇒ 三行：{text:?}");
    assert_eq!(text.lines().count(), 3, "行数 3");
    assert!(!text.ends_with('\n'), "零尾随换行");
}

/// 边界：空输入 ⇒ 空串（标题归 `dto`）；渲染面不改写条数。
#[test]
fn block空输入与条数不截断() {
    let empty: Vec<Candidate> = Vec::new();
    assert_eq!(block(&empty), "", "空输入 ⇒ 空串，零空标题段");
    let many: Vec<Candidate> = (0..10)
        .map(|index| candidate(&format!("Mod{index}"), Some("摘要")))
        .collect();
    assert_eq!(
        block(&many).lines().count(),
        10,
        "截断只属 `near`，渲染面不改写条数"
    );
}

/// 边界：FQN 不截断（截断只作用于摘要；FQN 必须可复制重调）。
#[test]
fn block不截断FQN() {
    let fqn = "Desktop.Components.Agent.AgentSessionView";
    assert_eq!(fqn.chars().count(), 41, "模型最长 FQN 为 41 字符");
    let long_summary = "x".repeat(200);
    let line = block(&[candidate(fqn, Some(long_summary.as_str()))]);
    assert!(
        line.starts_with(&format!("  {fqn} —— ")),
        "行首是缩进 + 完整 FQN：{line}"
    );
}

/// 边界：CJK 摘要按字符截到预算、以 `…` 结尾、前缀与原文逐字相等。
#[test]
fn block摘要预算按字符计CJK() {
    let model = corpus();
    let summary = summary_of(&model, "Backend.Infra.ArchiRuntime");
    assert_eq!(summary.chars().count(), 61, "模型原文摘要恰 61 字符");
    assert_eq!(
        summary.len(),
        159,
        "原文 159 字节（远超预算，按字节切必碎）"
    );
    let line = block(&[candidate("Backend.Infra.ArchiRuntime", Some(summary))]);
    let rendered = rendered_summary(&line);
    assert_eq!(rendered.chars().count(), SUMMARY_BUDGET, "截到预算字符数");
    assert!(rendered.ends_with('…'), "以省略号结尾：{rendered}");
    let prefix: String = summary.chars().take(SUMMARY_BUDGET - 1).collect();
    assert_eq!(
        rendered.strip_suffix('…').expect("末尾应是省略号"),
        prefix.as_str(),
        "前 `SUMMARY_BUDGET - 1` 个字符与原文同前缀逐字相等"
    );
}

/// 边界：ASCII 摘要同口径（70 个 `a` ⇒ 预算内 59 个 + `…`）。
#[test]
fn block摘要预算按字符计ASCII() {
    let summary = "a".repeat(70);
    let line = block(&[candidate("App.Auth", Some(summary.as_str()))]);
    let rendered = rendered_summary(&line);
    assert_eq!(
        rendered,
        format!("{}…", "a".repeat(SUMMARY_BUDGET - 1)),
        "ASCII 同口径截断"
    );
}

/// 边界：预算含 `…`——恰等预算照出原文、差一字符零截断（用例零 `60` 字面量）。
#[test]
fn block摘要预算边界() {
    let exact = "b".repeat(SUMMARY_BUDGET);
    let rendered = block(&[candidate("App.Auth", Some(exact.as_str()))]);
    assert!(
        rendered.ends_with(&exact),
        "恰等预算 ⇒ 原文照出：{rendered}"
    );
    assert!(!rendered.contains('…'), "恰等预算零截断标记");

    let under = "c".repeat(SUMMARY_BUDGET - 1);
    let rendered = block(&[candidate("App.Auth", Some(under.as_str()))]);
    assert!(rendered.ends_with(&under), "预算内 ⇒ 原文照出");
    assert!(!rendered.contains('…'), "预算内零截断标记");
}

/// 边界：摘要含换行 ⇒ 原样照抄、零归一（换行不在本轮的判据面）。
#[test]
fn block摘要含换行原样照抄() {
    let text = block(&[candidate("App.Auth", Some("第一行\n第二行"))]);
    assert_eq!(text, "  App.Auth —— 第一行\n第二行", "换行原样照抄");
    assert_eq!(text.lines().count(), 2, "渲染面不做换行归一");
}

/// 边界（`按字符计` 的判别式）：多字节摘要**字节超预算而字符在预算内** ⇒ 原文照出、
/// 零 `…`。按字节实现会在此处误截并切碎字符（panic 或替换符）。
#[test]
fn block摘要多字节字节超而字符未超不截断() {
    let summary = "🚀".repeat(40);
    assert_eq!(summary.chars().count(), 40, "字符数 40（在预算内）");
    assert_eq!(summary.len(), 160, "字节数 160（远超预算）");
    let line = block(&[candidate("App.Auth", Some(summary.as_str()))]);
    let rendered = rendered_summary(&line);
    assert_eq!(rendered.chars().count(), 40, "摘要段字符数 == 40（未截断）");
    assert_eq!(rendered, summary.as_str(), "原文照出、逐字相等");
    assert!(!rendered.contains('…'), "零截断标记：{rendered}");
}

/// 边界：多字节摘要**字符超预算** ⇒ 截到 `SUMMARY_BUDGET - 1` 个字符再补 `…`，
/// 截断点只落字符边界（零 panic、零替换符）。
#[test]
fn block摘要多字节超字符预算只落字符边界() {
    let summary = "🚀".repeat(70);
    assert_eq!(summary.chars().count(), 70, "字符数 70（超预算）");
    assert_eq!(summary.len(), 280, "字节数 280");
    let line = block(&[candidate("App.Auth", Some(summary.as_str()))]);
    let rendered = rendered_summary(&line);
    assert_eq!(
        rendered.chars().count(),
        SUMMARY_BUDGET,
        "摘要段恰为预算字符数"
    );
    assert!(rendered.ends_with('…'), "以省略号结尾：{rendered}");
    let body = rendered.strip_suffix('…').expect("末尾应是省略号");
    assert_eq!(
        body.chars().count(),
        SUMMARY_BUDGET - 1,
        "前缀为预算 - 1 个字符"
    );
    assert_eq!(
        body,
        "🚀".repeat(SUMMARY_BUDGET - 1).as_str(),
        "前缀逐字等于原文前缀（只落字符边界）"
    );
    assert!(
        body.chars().all(|character| character == '🚀'),
        "零替换符 / 半个 emoji：{body}"
    );
}

// ---------------------------------------------------------------------------
// `Candidate` 与两常量（单点）
// ---------------------------------------------------------------------------

/// 正向：两字段构造可用；`PartialEq` / `Eq` 逐字段比较、`Clone` 相等、`Debug` 含 `fqn`；
/// `summary` 的 `None` / `Some` 两态可辨。
#[test]
fn candidate构造与派生() {
    let left = candidate("App.Auth", Some("认证域"));
    let right = Candidate {
        fqn: "App.Auth".to_owned(),
        summary: Some("认证域".to_owned()),
    };
    assert_eq!(left, right, "逐字段相等");
    assert_eq!(left.clone(), left, "Clone 相等");
    assert!(
        format!("{left:?}").contains("fqn"),
        "Debug 输出含字段名：{left:?}"
    );
    assert_ne!(
        candidate("App.Auth", None),
        candidate("App.Auth", Some("认证域")),
        "summary 的 None / Some 两态可辨"
    );
    assert_eq!(left.fqn, "App.Auth");
    assert_eq!(left.summary.as_deref(), Some("认证域"));
}

/// 边界：`Candidate` 不进线面——零 serde / 零 `specta`，DTO 零候选字段。
#[test]
fn candidate不进线面() {
    let source = include_str!("suggest.rs");
    let code = code_lines(source);
    for needle in ["serde", "specta", "Serialize", "Deserialize"] {
        assert!(
            code.iter().all(|line| !line.contains(needle)),
            "`suggest.rs` 代码面零 {needle}"
        );
    }
    let dto_source = include_str!("dto.rs");
    assert!(
        !dto_source.contains("pub candidates"),
        "DTO 零候选字段（候选只进 `Err: String`）"
    );
    assert!(
        !dto_source.contains("pub similar"),
        "DTO 零相似度字段（零连续量）"
    );
}

/// 边界：条数上限常量单点——值锚 spec 数字、三样本不越界、`dto` 零引用。
#[test]
fn MAX_CANDIDATES值锚与用法锚() {
    assert_eq!(MAX_CANDIDATES, 3, "spec 承诺的候选条数上限");
    let model = corpus();
    for query in ["Agent", "Core", "Backend.Infra"] {
        assert!(
            near(&model, query).len() <= MAX_CANDIDATES,
            "{query}：结果条数超不出上限"
        );
    }
    assert_eq!(
        include_str!("suggest.rs")
            .matches("pub(crate) const MAX_CANDIDATES")
            .count(),
        1,
        "常量在 `suggest.rs` 恰一处定义"
    );
    assert_eq!(
        include_str!("dto.rs").matches("MAX_CANDIDATES").count(),
        0,
        "`dto.rs` 零引用（不写第二份预算）"
    );
}

/// 边界：摘要预算常量单点——值锚 spec 数字、六样本（CJK / ASCII / 恰等 / 超一 /
/// 多字节两例）逐条不越界、`dto` 零引用。
#[test]
fn SUMMARY_BUDGET值锚与用法锚() {
    assert_eq!(SUMMARY_BUDGET, 60, "spec 承诺的摘要字符预算");
    let model = corpus();
    let samples = [
        summary_of(&model, "Backend.Infra.ArchiRuntime").to_owned(),
        "a".repeat(70),
        "b".repeat(SUMMARY_BUDGET),
        "c".repeat(SUMMARY_BUDGET + 1),
        "🚀".repeat(40),
        "🚀".repeat(70),
    ];
    for summary in samples {
        let text = block(&[candidate("App.Auth", Some(summary.as_str()))]);
        let rendered = rendered_summary(&text);
        assert!(
            rendered.chars().count() <= SUMMARY_BUDGET,
            "摘要段不超预算（{} 字符）：{rendered}",
            rendered.chars().count()
        );
    }
    assert_eq!(
        include_str!("suggest.rs")
            .matches("pub(crate) const SUMMARY_BUDGET")
            .count(),
        1,
        "常量在 `suggest.rs` 恰一处定义"
    );
    assert_eq!(
        include_str!("dto.rs").matches("SUMMARY_BUDGET").count(),
        0,
        "`dto.rs` 零引用（不写第二份预算）"
    );
}
