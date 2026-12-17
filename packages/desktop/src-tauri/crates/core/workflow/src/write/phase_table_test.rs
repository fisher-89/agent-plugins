use agent::ModelLevel;
use serde::{Deserialize, Serialize};

use super::phase_table::{
    allowed_backtrack_phases, backtrack_options, dependents, phase_table, PhaseAgentSpec,
    PhaseDefinition, MAX_BACKTRACK_WINDOWS, MAX_REASON_CHARS, MAX_REPORT_CHARS, MAX_RETRY_TIMES,
    MAX_ROUNDS,
};
use crate::state::{OnFail, StepDefinition, StepNode};
use crate::write::INITIALIZE_PHASE_ID;

/// requirement 相位表表序（相位机语义锚；prompt 静态化不触动相位序；initialize
/// 一次性表头——check-before-flow-start 10 相位扩位）。
const REQUIREMENT_PHASE_ORDER: [&str; 10] = [
    "initialize",
    "proposal",
    "dev-design",
    "test-design",
    "implement",
    "test-gen",
    "test-execution",
    "code-review",
    "acceptance",
    "archive",
];

/// test-only 相位表表序（7 相位：initialize 一次性表头 + 5 个 agent 相位 +
/// archive 确定性相位——check-before-flow-start 扩位）。
const TEST_ONLY_PHASE_ORDER: [&str; 7] = [
    "initialize",
    "proposal",
    "code-analyze",
    "test-design",
    "test-gen",
    "test-execution",
    "archive",
];

/// initialize 相位步序（两表表头共用同一 static；一次性基线检查相位——
/// `Clean → StaticCheck → ArchiCheck → TestExecution` 四步序，三检查步
/// `on_fail=Terminal`——check-before-flow-start D5/D7）。开相与相位收口不在
/// `steps` 内（`enter_phase` / `settle_phase` 承载相位机固定动作）。
const INITIALIZE_STEP_ORDER: [StepNode; 4] = [
    StepNode::Clean,
    StepNode::StaticCheck,
    StepNode::ArchiCheck,
    StepNode::TestExecution,
];

/// code-analyze 相位步序（契约作者 + 同一写权窗口内的架构检查；AC-2）：
/// `Executor → ApiGenerate → ArchiCheck → Evaluator`。
const CODE_ANALYZE_STEP_ORDER: [StepNode; 4] = [
    StepNode::Executor,
    StepNode::ApiGenerate,
    StepNode::ArchiCheck,
    StepNode::Evaluator,
];

/// 归档相位步序（design 数据模型表；AC-7 九步链序——Cleanup 介于 SpecSync 与
/// Seal）。开相 / 落账由 `enter_phase` / `settle_phase` 承载，不计入 `steps`。
const ARCHIVE_STEP_ORDER: [StepNode; 9] = [
    StepNode::Preflight,
    StepNode::Commit,
    StepNode::Rebase,
    StepNode::ResolveConflicts,
    StepNode::Merge,
    StepNode::SpecSync,
    StepNode::Cleanup,
    StepNode::Seal,
    StepNode::Finalize,
];

/// executor / evaluator 两角色齐备的相位（评估-only 与确定性相位除外）。
const DUAL_ROLE_PHASES: [&str; 5] = [
    "proposal",
    "dev-design",
    "test-design",
    "implement",
    "test-gen",
];

/// 评估-only 相位（executor 为 None）。
const EVAL_ONLY_PHASES: [&str; 2] = ["code-review", "acceptance"];

/// 确定性相位（executor / evaluator 双缺席；test-execution 与 archive / initialize
/// 同形——其门禁步 `OnFail::Escalate` 自描述「首败交决策」，不借角色 spec 表达）。
const DETERMINISTIC_PHASES: [&str; 3] = ["initialize", "test-execution", "archive"];

/// 按 id 取相位定义（缺表项即 panic——fixture 表漂移立即显形）。
fn phase_of(table: &'static [PhaseDefinition], id: &str) -> &'static PhaseDefinition {
    table
        .iter()
        .find(|def| def.id == id)
        .unwrap_or_else(|| panic!("相位 {id} 应在表内"))
}

#[test]
fn phase_table_requirement返回全表且相位序稳定() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");

    // 相位序稳定（prompt 静态化不漂移相位序 / 路由语义）
    let ids: Vec<&str> = table.iter().map(|def| def.id).collect();
    assert_eq!(ids, REQUIREMENT_PHASE_ORDER.to_vec(), "相位序稳定");

    // 前六相位 executor / evaluator 两角色 PhaseAgentSpec 齐备：
    // 结构锁 = 恰好 prompt / model_level 两字段（无 agent_type），prompt 为静态非空文本
    for def in table
        .iter()
        .filter(|def| DUAL_ROLE_PHASES.contains(&def.id))
    {
        let executor = def
            .executor
            .as_ref()
            .unwrap_or_else(|| panic!("相位 {} 应有 executor 定义", def.id));
        let evaluator = def
            .evaluator
            .as_ref()
            .unwrap_or_else(|| panic!("相位 {} 应有 evaluator 定义", def.id));
        let PhaseAgentSpec {
            prompt,
            model_level,
        } = executor;
        assert!(
            !prompt.is_empty(),
            "executor prompt 静态文本在场: {}",
            def.id
        );
        assert!(
            matches!(model_level, ModelLevel::High | ModelLevel::Low),
            "executor 档位在闭集内: {}",
            def.id
        );
        let PhaseAgentSpec {
            prompt,
            model_level,
        } = evaluator;
        assert!(
            !prompt.is_empty(),
            "evaluator prompt 静态文本在场: {}",
            def.id
        );
        assert!(
            matches!(model_level, ModelLevel::High | ModelLevel::Low),
            "evaluator 档位在闭集内: {}",
            def.id
        );
    }

    // 评估-only 相位（code-review / acceptance）：evaluator 在场、executor None
    //（不虚设 executor）
    for def in table
        .iter()
        .filter(|def| EVAL_ONLY_PHASES.contains(&def.id))
    {
        assert!(
            def.executor.is_none(),
            "评估-only 相位 {} executor 应为 None",
            def.id
        );
        assert!(
            def.evaluator.is_some(),
            "评估-only 相位 {} evaluator 应在场",
            def.id
        );
    }

    // 确定性相位（initialize / test-execution / archive）：双角色 spec 均 None
    //（test-execution 的「首败交决策」语义由步声明 `OnFail::Escalate` 承载）
    for def in table
        .iter()
        .filter(|def| DETERMINISTIC_PHASES.contains(&def.id))
    {
        assert!(
            def.executor.is_none() && def.evaluator.is_none(),
            "确定性相位 {} 双角色 spec 均应为 None",
            def.id
        );
    }
}

#[test]
fn phase_table_未知类型拒绝返回none() {
    // 两值分派：requirement / test-only 外的其余 workflow_type 一律 None（写面侧
    // 显式拒绝依据——不退化、不臆测、零兜底）
    for workflow_type in ["bug-fix", "refactor", "", " ", "requirement2", "test_only"] {
        assert!(
            phase_table(workflow_type).is_none(),
            "workflow_type {workflow_type:?} 应拒绝（None）"
        );
    }
}

/// 未知类型边界（边界 / 新增）：超长（>1000 字符）与特殊字符（NUL / 内嵌换行 /
/// emoji）类型值一律不命中——trim 后仍非两合法值 → `None`（不截断、不折叠、不
/// panic，零兜底）。
#[test]
fn phase_table超长与特殊字符类型值不命中() {
    let long_unknown = "x".repeat(1200);
    let long_known_prefix = format!("{}requirement", "y".repeat(1200));
    for workflow_type in [
        long_unknown.as_str(),
        long_known_prefix.as_str(),
        "requirement\u{0}",
        "test\u{0}-only",
        "require\nment",
        "test-only🚀",
        "\u{0}",
    ] {
        assert!(
            phase_table(workflow_type).is_none(),
            "超长 / 特殊字符类型值 {workflow_type:?} 应拒绝（None）"
        );
    }
    assert!(
        long_unknown.len() > 1000 && long_known_prefix.len() > 1000,
        "边界样本须越过 1000 字符刻度，实际 {} / {}",
        long_unknown.len(),
        long_known_prefix.len()
    );
}

#[test]
fn phase_table_test_only返回七相位且序稳定() {
    let table = phase_table("test-only").expect("test-only 应返回 Some");

    assert_eq!(
        table.len(),
        7,
        "test-only 七相位（initialize 表头 + 含 archive）"
    );
    let ids: Vec<&str> = table.iter().map(|def| def.id).collect();
    assert_eq!(ids, TEST_ONLY_PHASE_ORDER.to_vec(), "test-only 相位序稳定");

    // 首位 initialize 表头（一次性基线检查相位——check-before-flow-start）
    assert_eq!(
        table.first().expect("首位相位应在场").id,
        "initialize",
        "initialize 为表头（第 1）相位"
    );

    // 末位 archive 确定性相位（无 executor / evaluator、零清单）
    let archive = table.last().expect("末位相位应在场");
    assert_eq!(archive.id, "archive", "archive 为末位（第 7）相位");
    assert!(
        archive.executor.is_none(),
        "test-only archive executor 恒 None"
    );
    assert!(
        archive.evaluator.is_none(),
        "test-only archive evaluator 恒 None"
    );
    assert!(
        archive.artifact_manifest.is_empty(),
        "test-only archive 零清单"
    );

    // requirement 独有相位不在 test-only 表内（两表分派不串味）
    for absent in ["dev-design", "implement", "code-review", "acceptance"] {
        assert!(
            !ids.contains(&absent),
            "test-only 表不含 requirement 独有相位 {absent}"
        );
    }
    // code-analyze 唯 test-only 表独有（requirement 表零此相位）
    let requirement = phase_table("requirement").expect("requirement 应返回 Some");
    assert!(
        !requirement.iter().any(|def| def.id == "code-analyze"),
        "code-analyze 为 test-only 独有相位"
    );
}

/// 表间复用矩阵（正向）：test-only 的 proposal / test-design / test-gen /
/// test-execution 直接复用 requirement 同名 static（steps 与角色 prompt 同源），
/// archive 复用 `ARCHIVE_STEPS`，code-analyze 用新增 `CODE_ANALYZE_STEPS`
///（复用即单源——不复制步序列）。
#[test]
fn test_only表复用requirement同名steps与prompt() {
    let requirement = phase_table("requirement").expect("requirement 应返回 Some");
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");

    for id in ["proposal", "test-design", "test-gen", "test-execution"] {
        let lhs = phase_of(requirement, id);
        let rhs = phase_of(test_only, id);
        assert_eq!(
            lhs.description, rhs.description,
            "相位 {id} 复用 requirement 同名 description"
        );
        assert_eq!(
            lhs.steps, rhs.steps,
            "相位 {id} 复用 requirement 同名 steps（步序列逐位等值）"
        );
        assert_eq!(
            lhs.executor, rhs.executor,
            "相位 {id} 复用 requirement 同名 executor prompt spec"
        );
        assert_eq!(
            lhs.evaluator, rhs.evaluator,
            "相位 {id} 复用 requirement 同名 evaluator prompt spec"
        );
        assert_eq!(
            lhs.artifact_manifest, rhs.artifact_manifest,
            "相位 {id} 复用 requirement 同名产物清单"
        );
    }

    // archive 复用 ARCHIVE_STEPS（步序列逐位等值）
    let test_only_archive = phase_of(test_only, "archive");
    let archive_steps: Vec<StepNode> = test_only_archive
        .steps
        .iter()
        .map(|step| step.node)
        .collect();
    assert_eq!(
        archive_steps,
        ARCHIVE_STEP_ORDER.to_vec(),
        "test-only archive 复用 ARCHIVE_STEPS"
    );

    // code-analyze 用 CODE_ANALYZE_STEPS（Executor → ApiGenerate → ArchiCheck →
    // Evaluator；test-only 的契约作者，生成与自查都在 evaluator 之前）
    let code_analyze = phase_of(test_only, "code-analyze");
    let code_analyze_steps: Vec<StepNode> =
        code_analyze.steps.iter().map(|step| step.node).collect();
    assert_eq!(
        code_analyze_steps,
        CODE_ANALYZE_STEP_ORDER.to_vec(),
        "code-analyze 步序 = [Executor, ApiGenerate, ArchiCheck, Evaluator]（开相 / verdict / 落账已内化）"
    );
}

/// code-analyze 相位声明（正向 / AC-2 / AC-4）：步序 Executor → ApiGenerate →
/// ArchiCheck → Evaluator（契约作者；生成与自查在 evaluator 之前）、executor / evaluator 均
/// `ModelLevel::High`、产物清单声明 `markdown-doc·design.md`（源码分析文档）、
/// 两常量静态非空且模板槽位仅 `{{change}}`。
#[test]
fn code_analyze相位声明_契约作者形态与design清单与双高角色() {
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");
    let code_analyze = phase_of(test_only, "code-analyze");

    // 步序 Executor → ApiGenerate → ArchiCheck → Evaluator（test-only 的契约作者形态）
    let nodes: Vec<StepNode> = code_analyze.steps.iter().map(|step| step.node).collect();
    assert_eq!(nodes, CODE_ANALYZE_STEP_ORDER.to_vec());
    assert_eq!(
        code_analyze.steps.first().map(|step| step.node),
        Some(StepNode::Executor),
        "code-analyze 首步为 Executor（相位入口不再是 PhaseStart 节点）"
    );
    assert_eq!(
        code_analyze.steps.last().map(|step| step.node),
        Some(StepNode::Evaluator),
        "code-analyze 末步为 Evaluator（落账不再是 PhaseLog 节点）"
    );
    assert_eq!(
        code_analyze.steps.get(1).map(|step| step.node),
        Some(StepNode::ApiGenerate),
        "生成步位于 executor 之后、evaluator 之前"
    );

    // 辅助步退场后本相位不残留 VerdictGate；仅 ApiGenerate 携定向反馈边
    assert!(
        !code_analyze
            .steps
            .iter()
            .any(|step| step.node == StepNode::VerdictGate),
        "code-analyze 不得残留 VerdictGate 步"
    );
    for step in code_analyze.steps {
        let expected = if matches!(step.node, StepNode::ApiGenerate | StepNode::ArchiCheck) {
            Some(OnFail::FeedbackLoop { limit: 3 })
        } else {
            None
        };
        assert_eq!(
            step.on_fail, expected,
            "步 {:?} on_fail 声明（ApiGenerate / ArchiCheck 各携定向反馈边）",
            step.node
        );
    }

    // 双角色均 High 档、prompt 静态非空且模板槽位仅 `{{change}}`（`include_str!`
    // 编译期装配，渲染在写面）
    let executor = code_analyze
        .executor
        .as_ref()
        .expect("code-analyze 应有 executor");
    let evaluator = code_analyze
        .evaluator
        .as_ref()
        .expect("code-analyze 应有 evaluator");
    assert_eq!(
        executor.model_level,
        ModelLevel::High,
        "code-analyze executor 档位"
    );
    assert_eq!(
        evaluator.model_level,
        ModelLevel::High,
        "code-analyze evaluator 档位"
    );
    for spec in [executor, evaluator] {
        assert!(!spec.prompt.is_empty(), "code-analyze prompt 静态非空");
        assert!(
            !spec.prompt.contains("<role>")
                && !spec.prompt.contains("<change>")
                && !spec.prompt.contains("<phase>"),
            "code-analyze prompt 零旧占位符"
        );
        assert_eq!(
            spec.prompt.matches("{{change}}").count(),
            1,
            "code-analyze prompt 恰一处 {{{{change}}}} 模板槽位"
        );
        assert_eq!(
            spec.prompt.replace("{{change}}", "").matches("{{").count(),
            0,
            "code-analyze prompt 模板槽位仅 {{{{change}}}}"
        );
    }

    // 产物清单声明 design.md（分析相位铸源码分析文档，清单外文档零入列）
    let manifest: Vec<(&str, &str)> = code_analyze
        .artifact_manifest
        .iter()
        .map(|spec| (spec.kind, spec.path))
        .collect();
    assert_eq!(
        manifest,
        vec![("markdown-doc", "design.md")],
        "code-analyze 清单声明源码分析 design.md"
    );
    assert!(
        code_analyze.artifact_manifest[0].title == "源码分析",
        "清单标题随声明（源码分析）"
    );
}

/// 空白 / 大小写边界（边界）：`phase_table` 先 trim 再 `eq_ignore_ascii_case`
/// 命中——首尾空白与任意大小写不误判、不退化。
#[test]
fn phase_table_空白与大小写规范化命中() {
    let requirement = phase_table("requirement").expect("requirement 命中");
    let test_only = phase_table("test-only").expect("test-only 命中");

    // 大小写不敏感
    assert_eq!(
        phase_table("REQUIREMENT").map(|t| t.len()),
        Some(requirement.len())
    );
    assert_eq!(
        phase_table("Test-Only").map(|t| t.len()),
        Some(test_only.len())
    );
    assert_eq!(
        phase_table("test-ONLY").map(|t| t.len()),
        Some(test_only.len())
    );
    // 首尾空白 trim 后命中（" test-only " 不因空白误判为未知）
    assert_eq!(
        phase_table(" requirement ").map(|t| t.len()),
        Some(requirement.len())
    );
    assert_eq!(
        phase_table(" test-only ").map(|t| t.len()),
        Some(test_only.len())
    );
    assert_eq!(
        phase_table("\ttest-only\n").map(|t| t.len()),
        Some(test_only.len())
    );
    // 表序 / 表身同源（返回同一静态表）
    assert_eq!(
        phase_table("TEST-ONLY").map(|t| t.as_ptr()),
        Some(test_only.as_ptr())
    );
    // 空白+大小写混排仍不越集
    assert!(phase_table(" BUG-FIX ").is_none());
}

/// 表内自描述前置依赖（边界）：test-only 表 `prerequisites` 逐相位照表声明
///（initialize=[]、proposal=[]、code-analyze=[proposal]、test-design=[proposal,
/// code-analyze]、test-gen=[test-design]、test-execution=[test-gen]、archive=[]）；
/// requirement 表前置与既有 match 语义一致（集合语义对照，不依赖声明序）；任何
/// 相位前置不含 initialize（表头零入边——stale 传播 BFS 零波及的结构前提，AC-7）。
#[test]
fn 表内自描述prerequisites逐相位声明() {
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");
    let expect_test_only: &[(&str, &[&str])] = &[
        ("initialize", &[]),
        ("proposal", &[]),
        ("code-analyze", &["proposal"]),
        ("test-design", &["proposal", "code-analyze"]),
        ("test-gen", &["test-design"]),
        ("test-execution", &["test-gen"]),
        ("archive", &[]),
    ];
    for def in test_only {
        let (_, expected) = expect_test_only
            .iter()
            .find(|(id, _)| *id == def.id)
            .unwrap_or_else(|| panic!("对照表缺相位 {}", def.id));
        assert_eq!(
            def.prerequisites, *expected,
            "test-only 相位 {} 前置依赖",
            def.id
        );
    }

    let requirement = phase_table("requirement").expect("requirement 应返回 Some");
    let expect_requirement: &[(&str, &[&str])] = &[
        ("initialize", &[]),
        ("proposal", &[]),
        ("dev-design", &["proposal"]),
        ("test-design", &["proposal", "dev-design"]),
        ("implement", &["dev-design"]),
        ("test-gen", &["test-design", "implement"]),
        ("test-execution", &["test-gen", "implement"]),
        ("code-review", &["test-gen", "implement"]),
        ("acceptance", &["proposal", "dev-design", "implement"]),
        ("archive", &[]),
    ];
    for def in requirement {
        let (_, expected) = expect_requirement
            .iter()
            .find(|(id, _)| *id == def.id)
            .unwrap_or_else(|| panic!("对照表缺相位 {}", def.id));
        assert_eq!(
            def.prerequisites.len(),
            expected.len(),
            "相位 {} 前置个数",
            def.id
        );
        for prerequisite in *expected {
            assert!(
                def.prerequisites.contains(prerequisite),
                "相位 {} 前置应含 {prerequisite}",
                def.id
            );
        }
        // 前置恒为表内已知相位 id（零悬空引用）、且不含自身
        let ids: Vec<&str> = requirement.iter().map(|phase| phase.id).collect();
        for prerequisite in def.prerequisites {
            assert!(
                ids.contains(prerequisite),
                "相位 {} 前置 {prerequisite} 应在表内",
                def.id
            );
            assert_ne!(
                *prerequisite, def.id,
                "相位 {} 前置不含自身（无自环）",
                def.id
            );
        }
    }
}

/// initialize 零入边（边界，枚举遍历两表）：两表 initialize `prerequisites == []`
/// 且任何相位 `prerequisites` 不含 initialize——`dependents("initialize")` 空集
///（stale 传播 BFS 零波及的结构前提，AC-7 半边）。
#[test]
fn initialize_prerequisites空且零入边_dependents空集() {
    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");

        // initialize 自身前置空
        let initialize = phase_of(table, "initialize");
        assert!(
            initialize.prerequisites.is_empty(),
            "{workflow_type} initialize 无依赖前置（零入边）"
        );

        // 任何相位前置不含 initialize（枚举遍历）
        for def in table {
            assert!(
                !def.prerequisites.contains(&"initialize"),
                "{workflow_type} 相位 {} 前置不含 initialize（表头零入边）",
                def.id
            );
        }

        // dependents("initialize") 空集（stale 传播零波及）
        assert!(
            dependents(table, "initialize").is_empty(),
            "{workflow_type} initialize 无下游依赖（stale 传播零波及）"
        );
    }
}

/// `dependents` 表内遍历（正向）：下游 = 表内 `prerequisites` 含本相位者，两表
/// 各自类型感知（test-only 不多推 dev-design 等表外相位）。
#[test]
fn dependents下游遍历随表分派() {
    let requirement = phase_table("requirement").expect("requirement 应返回 Some");
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");

    assert_eq!(
        dependents(requirement, "proposal"),
        vec![
            "dev-design".to_owned(),
            "test-design".to_owned(),
            "acceptance".to_owned()
        ],
        "requirement 下 proposal 的下游按表序"
    );
    assert_eq!(
        dependents(requirement, "implement"),
        vec![
            "test-gen".to_owned(),
            "test-execution".to_owned(),
            "code-review".to_owned(),
            "acceptance".to_owned(),
        ],
        "requirement 下 implement 的下游按表序"
    );
    assert!(
        dependents(requirement, "archive").is_empty(),
        "archive 无下游（末相位不在任何相位前置集内）"
    );

    // test-only：code-analyze 下游 = test-design（其余相位前置不含 code-analyze）
    assert_eq!(
        dependents(test_only, "proposal"),
        vec!["code-analyze".to_owned(), "test-design".to_owned()],
        "test-only 下 proposal 的下游"
    );
    assert_eq!(
        dependents(test_only, "code-analyze"),
        vec!["test-design".to_owned()],
        "test-only 下 code-analyze 的下游仅 test-design"
    );
    assert_eq!(
        dependents(test_only, "test-gen"),
        vec!["test-execution".to_owned()],
        "test-only 下 test-gen 的下游仅 test-execution"
    );
    // 表外相位（requirement 独有 / 未知）→ 空集（不臆测）
    assert!(
        dependents(test_only, "implement").is_empty(),
        "test-only 表不含 implement"
    );
    assert!(dependents(test_only, "dev-design").is_empty());
}

/// `dependents` 边界（异常）：未知 phase / 空 phase / 空表 → 空 Vec，不 panic。
#[test]
fn dependents未知相位与空表返回空vec() {
    let requirement = phase_table("requirement").expect("requirement 应返回 Some");
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");

    for table in [requirement, test_only] {
        assert!(dependents(table, "不存在的相位").is_empty());
        assert!(dependents(table, "").is_empty());
        assert!(dependents(table, " ").is_empty());
    }
    assert!(dependents(&[], "proposal").is_empty(), "空表零下游");
}

/// 回溯白名单随表分派（正向）：两表下 `allowed_backtrack_phases` 各按本表表序
/// 取前缀集（test-only 下 code-analyze 回溯含 proposal、test-design 含
/// proposal + code-analyze）。
#[test]
fn 回溯白名单随表分派两表各按本表序() {
    let requirement = phase_table("requirement").expect("requirement 应返回 Some");
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");

    let expect = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();

    assert_eq!(
        allowed_backtrack_phases(test_only, "code-analyze"),
        expect(&["proposal", "code-analyze"]),
        "test-only code-analyze 回溯含 proposal（第 2 相位）"
    );
    assert_eq!(
        allowed_backtrack_phases(test_only, "test-design"),
        expect(&["proposal", "code-analyze", "test-design"]),
        "test-only test-design 回溯含 proposal + code-analyze"
    );
    assert_eq!(
        allowed_backtrack_phases(test_only, "archive"),
        expect(&TEST_ONLY_PHASE_ORDER[1..]),
        "test-only archive 白名单 = 除 initialize 外全表按表序（archive 含 agent 步 → 可重做自含）"
    );
    assert_eq!(
        allowed_backtrack_phases(test_only, "initialize"),
        Vec::<String>::new(),
        "test-only 表头 initialize 白名单为空（idx==0 早退）"
    );
    assert_eq!(
        allowed_backtrack_phases(test_only, "proposal"),
        vec!["proposal".to_owned()],
        "test-only proposal 白名单 = 恰自身（表头被属性过滤排除）"
    );
    assert!(
        !allowed_backtrack_phases(test_only, "test-gen")
            .iter()
            .any(|phase| phase == "implement"),
        "test-only 白名单不含表外相位 implement"
    );

    // requirement 表同语义（对照锚，防两表串味）：acceptance 白名单 = proposal …
    // acceptance 八相位（表头 initialize 被 backtrackable 过滤——非位置排除）
    assert_eq!(
        allowed_backtrack_phases(requirement, "acceptance"),
        expect(&REQUIREMENT_PHASE_ORDER[1..9]),
    );
}

/// 回溯白名单项携表内特性描述与声明产物（正向，两表对照）：`backtrack_options`
/// 与 `allowed_backtrack_phases` 同序同 id 投影；每项 description 取本表
/// `PhaseDefinition.description`、artifacts 取本表 `PhaseDefinition.artifact_manifest`
/// （不落第二份文案 / 清单映射）；评估 checklist 非声明产物故恒不在列。
#[test]
fn 回溯白名单项携表内特性描述与声明产物() {
    let requirement = phase_table("requirement").expect("requirement 应返回 Some");

    let options = backtrack_options(requirement, "acceptance");
    let option_ids: Vec<String> = options.iter().map(|option| option.phase.clone()).collect();
    assert_eq!(
        option_ids,
        allowed_backtrack_phases(requirement, "acceptance"),
        "选项 id 序与 id 投影逐项一致"
    );
    for option in &options {
        let def = requirement
            .iter()
            .find(|def| def.id == option.phase)
            .expect("选项 id 恒在表内");
        assert_eq!(
            option.description, def.description,
            "描述取表内自描述字段: {}",
            option.phase
        );
        assert_eq!(
            option.artifacts, def.artifact_manifest,
            "产物清单取表内声明字段: {}",
            option.phase
        );
    }
    assert_eq!(
        options[0].description, "需求提案与规格说明",
        "requirement 表 proposal 描述"
    );
    assert_eq!(
        options[0].artifacts,
        vec![
            crate::state::ArtifactSpec {
                kind: "markdown-doc",
                path: "proposal.md",
                title: "提案",
            },
            crate::state::ArtifactSpec {
                kind: "markdown-doc",
                path: "specs/**",
                title: "规格",
            },
        ],
        "requirement 表 proposal 声明产物（proposal.md + specs/**）"
    );
    // 零声明产物相位：清单为空（决策 prompt 侧渲染「无声明产物」）
    let test_gen = options
        .iter()
        .find(|option| option.phase == "test-gen")
        .expect("test-gen 在 acceptance 白名单内");
    assert!(test_gen.artifacts.is_empty(), "test-gen 零声明产物");

    // 空集面与 id 投影同语义
    assert!(backtrack_options(requirement, "initialize").is_empty());
    assert!(backtrack_options(&[], "proposal").is_empty());
}

#[test]
fn phase_table各相位模型档位分派对照() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");
    let expected: &[(&str, Option<ModelLevel>, Option<ModelLevel>)] = &[
        ("initialize", None, None),
        ("proposal", Some(ModelLevel::High), Some(ModelLevel::High)),
        ("dev-design", Some(ModelLevel::High), Some(ModelLevel::High)),
        (
            "test-design",
            Some(ModelLevel::High),
            Some(ModelLevel::High),
        ),
        ("implement", Some(ModelLevel::Low), Some(ModelLevel::Low)),
        ("test-gen", Some(ModelLevel::Low), Some(ModelLevel::Low)),
        ("test-execution", None, None),
        ("code-review", None, Some(ModelLevel::High)),
        ("acceptance", None, Some(ModelLevel::High)),
        ("archive", None, None),
    ];
    for def in table {
        let (_, executor_level, evaluator_level) = expected
            .iter()
            .find(|(phase, _, _)| *phase == def.id)
            .unwrap_or_else(|| panic!("对照表缺相位 {}", def.id));
        assert_eq!(
            def.executor.as_ref().map(|spec| spec.model_level),
            *executor_level,
            "相位 {} executor 档位",
            def.id
        );
        assert_eq!(
            def.evaluator.as_ref().map(|spec| spec.model_level),
            *evaluator_level,
            "相位 {} evaluator 档位",
            def.id
        );
    }
    // PhaseAgentSpec 档位字段随 Clone 派生保持（相位表驻留 'static 只读共享）
    let proposal = phase_of(table, "proposal");
    let spec = proposal
        .executor
        .clone()
        .unwrap_or_else(|| panic!("proposal 有 executor"));
    let PhaseAgentSpec {
        prompt: _,
        model_level,
    } = &spec;
    assert_eq!(*model_level, ModelLevel::High, "Clone 后档位保真");
}

/// PhaseAgentSpec 结构收敛（编译期锚）：穷尽解构恰 `prompt` / `model_level`
/// 两字段（无 `..` 兜底——`agent_type` 等字段回归即编译失败）；`prompt` 类型
/// 收窄为 `&'static str` 且静态非空。全表 12 条目（5 executor + 7 evaluator）
/// 逐条覆盖——prompt 为 `include_str!` 编译期装配的静态角色知识，不因相位缺席。
#[test]
fn phase_table_agent_spec结构收敛且全表prompt静态非空() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");

    let mut executor_count = 0usize;
    let mut evaluator_count = 0usize;
    for def in table {
        if let Some(spec) = &def.executor {
            let PhaseAgentSpec {
                prompt,
                model_level,
            } = spec;
            let _: &&'static str = prompt;
            assert!(!prompt.is_empty(), "executor prompt 静态非空: {}", def.id);
            assert!(
                matches!(model_level, ModelLevel::High | ModelLevel::Low),
                "executor 档位在闭集内: {}",
                def.id
            );
            executor_count += 1;
        }
        if let Some(spec) = &def.evaluator {
            let PhaseAgentSpec {
                prompt,
                model_level,
            } = spec;
            let _: &&'static str = prompt;
            assert!(!prompt.is_empty(), "evaluator prompt 静态非空: {}", def.id);
            assert!(
                matches!(model_level, ModelLevel::High | ModelLevel::Low),
                "evaluator 档位在闭集内: {}",
                def.id
            );
            evaluator_count += 1;
        }
    }
    assert_eq!(executor_count, 5, "5 executor 角色 prompt 齐备");
    assert_eq!(evaluator_count, 7, "7 evaluator 角色 prompt 齐备");
}

#[test]
fn 重试上限常量锚定为5与插件一致() {
    // 与插件 `MAX_RETRY_TIMES` 一致——重试上限语义的常量锚
    assert_eq!(MAX_RETRY_TIMES, 5);
}

// ---------------------------------------------------------------------------
// 回溯窗口上限常量（`MAX_BACKTRACK_WINDOWS`）：与 `MAX_RETRY_TIMES` /
// `MAX_REASON_CHARS` / `MAX_REPORT_CHARS` / `MAX_ROUNDS` 同址锚定——写面推导的
// 裁剪量由它驱动，prompt 文案与测试断言引用本常量、零写死数字。
// ---------------------------------------------------------------------------

/// 常量锚定（正向，单次，AC-4 / AC-9）：`MAX_BACKTRACK_WINDOWS == 2` 且类型为
/// `usize`（参与 `saturating_sub` / `skip` 算式，与切片长度同域）。
#[test]
fn 回溯窗口上限常量锚定为2() {
    let limit: usize = MAX_BACKTRACK_WINDOWS;
    assert_eq!(
        limit, 2,
        "回溯窗口层级上限锚定 2（≤ 上限全量、超限取末位两层）"
    );
    assert_eq!(
        std::mem::size_of_val(&MAX_BACKTRACK_WINDOWS),
        std::mem::size_of::<usize>(),
        "常量类型为 usize（与 saturating_sub / skip 的算式同域）"
    );
}

/// 新增常量零触碰既有常量（正向，参数化迭代 4 常量）：四个既有写面常量逐值不
/// 变——新增上限常量不挤占 / 不重定义既有语义。
#[test]
fn 回溯窗口上限常量零触碰既有常量() {
    let cases: [(&str, usize, usize); 3] = [
        ("MAX_REASON_CHARS", MAX_REASON_CHARS, 1000),
        ("MAX_REPORT_CHARS", MAX_REPORT_CHARS, 2000),
        ("MAX_ROUNDS", MAX_ROUNDS as usize, 20),
    ];
    for (name, actual, expected) in cases {
        assert_eq!(actual, expected, "{name} 逐值不变（新增常量零触碰）");
    }
    assert_eq!(MAX_RETRY_TIMES, 5, "MAX_RETRY_TIMES 逐值不变");
}

/// 新增常量零触碰表体（正向，参数化迭代 2 表）：两表的相位序逐条不变——上限
/// 常量属常量区，不参与相位表结构。
#[test]
fn 回溯窗口上限常量零触碰两表相位序() {
    let requirement = phase_table("requirement").expect("requirement 表可达");
    let ids: Vec<&str> = requirement.iter().map(|def| def.id).collect();
    assert_eq!(
        ids,
        REQUIREMENT_PHASE_ORDER.to_vec(),
        "requirement 相位序不变"
    );
    let test_only = phase_table("test-only").expect("test-only 表可达");
    let ids: Vec<&str> = test_only.iter().map(|def| def.id).collect();
    assert_eq!(ids, TEST_ONLY_PHASE_ORDER.to_vec(), "test-only 相位序不变");
}

/// 语义下界（边界，单次）：`MAX_BACKTRACK_WINDOWS >= 1`（取 0 会让窗口段恒
/// 空、上限语义退化）且 `< requirement 表长`（上限不越表内相位数，否则裁剪永不
/// 触发）。
#[test]
fn 回溯窗口上限常量语义下界() {
    let limit = MAX_BACKTRACK_WINDOWS;
    assert!(limit >= 1, "上限 >= 1（取 0 会让窗口段恒空、上限语义退化）");
    let table_len = phase_table("requirement")
        .expect("requirement 表可达")
        .len();
    assert!(
        MAX_BACKTRACK_WINDOWS < table_len,
        "上限 {MAX_BACKTRACK_WINDOWS} < 相位数 {table_len}（否则裁剪永不触发）"
    );
}

/// 体积界算式可用（边界，单次，AC-13）：`MAX_BACKTRACK_WINDOWS ×（标签与说明行
/// 上界 + MAX_REASON_CHARS）` ≤ 2400（≈2.1K 加余量）——用常量算式断言，零浮点
/// 面、零字面量 `2` 的业务语义。
#[test]
fn 回溯窗口上限常量体积界算式可用() {
    // 标签与说明行上界：标题行 + 说明段 + 每条两条定界行（与渲染单点的固定开销
    // 同量级；此处取值留足余量，判据是「算式可算出有界值」）
    const LABEL_AND_PREAMBLE_BOUND: usize = 192;
    let bound = MAX_BACKTRACK_WINDOWS * (LABEL_AND_PREAMBLE_BOUND + MAX_REASON_CHARS);
    assert!(
        bound <= 2400,
        "体积界算式 {bound} ≤ 2400（上限 ×（标签上界 + {MAX_REASON_CHARS}））"
    );
    assert!(
        bound > MAX_REASON_CHARS,
        "界恒大于单条原因上限（否则上限语义无增量）"
    );
}

#[test]
fn 白名单表头相位为空集无前置可回溯() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");

    // 表头 initialize → 空白名单（idx==0 早退——表首自身无前序语义，非排除机制）
    assert!(
        allowed_backtrack_phases(table, "initialize").is_empty(),
        "表头 initialize 白名单应为空（idx==0 早退）"
    );
    // 两表表头同构：test-only 的 initialize 亦空白名单
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");
    assert!(
        allowed_backtrack_phases(test_only, "initialize").is_empty(),
        "test-only 表头 initialize 白名单应为空"
    );
}

#[test]
fn 白名单返回表序前置集含自身且initialize恒排除() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");

    // 表中段相位 → 全部前置相位按表序返回（含自身——白名单下发的内容面；
    // initialize 表头不入任何相位的白名单——backtrackable 属性过滤）
    assert_eq!(
        allowed_backtrack_phases(table, "test-gen"),
        vec![
            "proposal".to_owned(),
            "dev-design".to_owned(),
            "test-design".to_owned(),
            "implement".to_owned(),
            "test-gen".to_owned(),
        ],
        "中段相位白名单 = 表序前置集（含自身；零 initialize 入选）"
    );
    // 末相位（archive）白名单 = 除 initialize 外全部前序相位按表序（archive 含
    // SpecSync / ResolveConflicts agent 步 → 可重做自含；表头被 backtrackable 过滤）
    assert_eq!(
        allowed_backtrack_phases(table, "archive"),
        REQUIREMENT_PHASE_ORDER[1..]
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>(),
        "archive 白名单 = 除 initialize 外全表按表序（自含可重做）"
    );
    // acceptance 白名单 = proposal … acceptance 八相位（表序前置集语义不因表头
    // 插入漂移——archive 不为前置）
    assert_eq!(
        allowed_backtrack_phases(table, "acceptance"),
        REQUIREMENT_PHASE_ORDER[1..9]
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>(),
        "acceptance 前置集不含 archive（末相位不在任何相位前置集内）且零 initialize"
    );
    assert!(
        !allowed_backtrack_phases(table, "acceptance")
            .iter()
            .any(|phase| phase == "archive"),
        "archive 仅前向：不在 acceptance 回溯白名单"
    );

    // proposal 白名单 = 恰含自身（第二位含自身语义；initialize 被 backtrackable
    // 过滤排除——排除由表内属性承载非位置推导的证明面）
    assert_eq!(
        allowed_backtrack_phases(table, "proposal"),
        vec!["proposal".to_owned()],
        "proposal 白名单 = 恰自身（initialize 被属性过滤排除）"
    );
}

#[test]
fn 白名单任意后续相位均不含initialize两表枚举遍历() {
    // 任意后续相位白名单不含 initialize（枚举遍历两表——AC-7 半边）
    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");
        for def in table.iter().skip(1) {
            assert!(
                !allowed_backtrack_phases(table, def.id)
                    .iter()
                    .any(|phase| phase == "initialize"),
                "{workflow_type} 相位 {} 白名单不含 initialize",
                def.id
            );
        }
    }
}

#[test]
fn 白名单未知相位返回空vec不臆测() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");

    // current_phase 不在表中 → 空 Vec（不崩、不臆测）
    assert!(allowed_backtrack_phases(table, "不存在的相位").is_empty());
    assert!(allowed_backtrack_phases(table, "").is_empty());
    // 空表 → 空 Vec（既有边界持衡）
    assert!(allowed_backtrack_phases(&[], "initialize").is_empty());
    // 超长 / 特殊字符相位名 → 空 Vec（扩表不改变分派拒绝面）
    assert!(allowed_backtrack_phases(table, &"x".repeat(1200)).is_empty());
    assert!(allowed_backtrack_phases(table, "🚀\n").is_empty());
}

// ---------------------------------------------------------------------------
// 计划图单源：steps / artifact_manifest 声明（AC-1 / AC-2 / AC-7）
// ---------------------------------------------------------------------------

/// 辅助步词族（`PhaseStart` / `VerdictGate` / `PhaseLog`）：辅助步退场后计划图
/// 声明面零出现（开相 → `enter_phase`、verdict 裁决 → evaluator 步内、落账 →
/// `settle_phase`）——本变更的唯一零声明判据源，`steps` 声明面任一命中即红。
const AUXILIARY_STEP_WORDS: [StepNode; 3] = [
    StepNode::PhaseStart,
    StepNode::VerdictGate,
    StepNode::PhaseLog,
];

/// 计划步序列期望表（design 数据模型表逐相位声明；`OnFail` 三态按步绑定；
/// initialize 表头四步序——`Clean` 基线恢复步 + 三检查步 Terminal；开相与相位
/// 收口不在 `steps` 内）。
fn expected_steps(phase: &str) -> Vec<StepNode> {
    match phase {
        "initialize" => INITIALIZE_STEP_ORDER.to_vec(),
        // dev-design 三步序：生成物是 evaluator 的输入，机械生成 MUST 落在 executor 之后、
        // evaluator 之前；实现面尚未改动，契约先行必然 apiMissing，故不挂 archi-check
        "dev-design" => vec![
            StepNode::Executor,
            StepNode::ApiGenerate,
            StepNode::Evaluator,
        ],
        // code-analyze 四步序：既有实现在盘，archi-check 紧随生成，在同一写权窗口内
        // 把「声明 vs 实现」的违例摆出来（末尾生成会让 evaluator 刚判过的清单失效）
        "code-analyze" => vec![
            StepNode::Executor,
            StepNode::ApiGenerate,
            StepNode::ArchiCheck,
            StepNode::Evaluator,
        ],
        "proposal" | "test-design" => {
            vec![StepNode::Executor, StepNode::Evaluator]
        }
        "implement" => vec![
            StepNode::Executor,
            StepNode::StaticCheck,
            StepNode::ArchiCheck,
            StepNode::Evaluator,
        ],
        "test-gen" => vec![
            StepNode::Executor,
            StepNode::StaticCheck,
            StepNode::Evaluator,
        ],
        "test-execution" => vec![StepNode::TestExecution, StepNode::MutationTest],
        "code-review" | "acceptance" => vec![StepNode::Evaluator],
        "archive" => ARCHIVE_STEP_ORDER.to_vec(),
        other => panic!("对照表缺相位 {other}"),
    }
}

/// 相位 → `on_fail` 声明期望（static-check 步 FeedbackLoop{5}——implement /
/// test-gen；test-execution 相位两确定性门禁步（TestExecution / MutationTest）
/// 为 Escalate——首败升格交决策、零 agent 修复；initialize 表头三检查步
/// （StaticCheck / ArchiCheck / TestExecution）为 Terminal——基线绿门失败即停零
/// 反馈边（check-before-flow-start D7）；archi-check 步 FeedbackLoop{3}
/// （implement / code-analyze）；
/// 其余 None。辅助步退场后 `VerdictGate` 的 FeedbackLoop / Terminal 声明不再存
/// 在——本表零 `VerdictGate` 臂）。
fn expected_on_fail(phase_id: &str, node: StepNode) -> Option<OnFail> {
    match node {
        StepNode::StaticCheck | StepNode::ArchiCheck | StepNode::TestExecution
            if phase_id == "initialize" =>
        {
            Some(OnFail::Terminal)
        }
        StepNode::TestExecution | StepNode::MutationTest if phase_id == "test-execution" => {
            Some(OnFail::Escalate)
        }
        // 架构检查挂两处写权窗口：写完代码（implement）/ 逆向测绘收口
        // （code-analyze）——同一判定、同一档位、同一反馈预算；dev-design 代码未改，
        // 契约先行必然 apiMissing，故不挂
        StepNode::ArchiCheck if matches!(phase_id, "implement" | "code-analyze") => {
            Some(OnFail::FeedbackLoop { limit: 3 })
        }
        // 生成失败 = 契约过不了写闸或 IO 失败 ⇒ 写权相位该修的东西（与 archi-check
        // 同源同预算 ARCHI_FEEDBACK_LIMIT = 3；dev-design 与 test-only 的 code-analyze
        // 都是契约作者，两处同式）
        StepNode::ApiGenerate if phase_id == "dev-design" || phase_id == "code-analyze" => {
            Some(OnFail::FeedbackLoop { limit: 3 })
        }
        StepNode::StaticCheck => Some(OnFail::FeedbackLoop { limit: 5 }),
        _ => None,
    }
}

/// 计划图单源 steps 声明：`phase_table("requirement")` 返回 10 相位（initialize
/// 一次性表头 + 8 路由相位 + archive 确定性相位），逐相位 `steps` 序列与设计数据
/// 模型表一致（门禁步由 step 声明、相位限定，AC-1 / AC-2；initialize 表头四步序
/// 含 Clean——check-before-flow-start）。首末步均为**真实步**（辅助步已退场：
/// 开相 / 落账是相位机固定动作，不是计划步）。
#[test]
fn 计划图steps声明逐相位与设计表一致() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");
    assert_eq!(
        table.len(),
        10,
        "requirement 十相位（initialize 表头 + 含 archive）"
    );

    for def in table {
        let actual: Vec<StepNode> = def.steps.iter().map(|step| step.node).collect();
        assert_eq!(
            actual,
            expected_steps(def.id),
            "相位 {} 的 steps 序列应与设计表一致",
            def.id
        );
        // steps 序列有序且非空（每相位首末步恒真实步，零辅助步词）
        assert!(!def.steps.is_empty(), "相位 {} 恒含至少一个真实步", def.id);
        for word in AUXILIARY_STEP_WORDS {
            assert!(
                !actual.contains(&word),
                "相位 {} 的 steps 不得含辅助步词 {:?}（开相 / verdict / 落账已内化）",
                def.id,
                word
            );
        }
    }
    // 首末步恒真实步（辅助步退场后相位入口由首个真实步承载）
    let initialize = phase_of(table, "initialize");
    assert_eq!(
        initialize.steps.first().map(|step| step.node),
        Some(StepNode::Clean),
        "initialize 首步为首个真实步 Clean（相位入口不再是节点）"
    );
    assert_eq!(
        initialize.steps.last().map(|step| step.node),
        Some(StepNode::TestExecution),
        "initialize 末步为末个真实步 TestExecution"
    );
}

/// 步声明边界：8 相位均无空 steps；**辅助步词零声明**（`PhaseStart` /
/// `VerdictGate` / `PhaseLog` 全表零命中——AC-1 的第二表守卫面）；code-review /
/// acceptance 无 StaticCheck / TestExecution（门禁由 step 声明、相位限定——
/// walker 零相位特判的声明面锚，AC-2）。
#[test]
fn 计划图steps边界_门禁相位限定() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");

    let mut auxiliary_hits = 0usize;
    for def in table {
        assert!(!def.steps.is_empty(), "相位 {} steps 非空", def.id);
        auxiliary_hits += def
            .steps
            .iter()
            .filter(|step| AUXILIARY_STEP_WORDS.contains(&step.node))
            .count();
        // 检查步与 executor / 评估面角色的绑定：initialize 表头（基线检查）与
        // implement / test-gen / test-execution 含门禁检查步
        let has_check = def.steps.iter().any(|step| {
            matches!(
                step.node,
                StepNode::StaticCheck | StepNode::ArchiCheck | StepNode::TestExecution
            )
        });
        let expect_check = matches!(
            def.id,
            "initialize" | "implement" | "test-gen" | "test-execution" | "code-analyze"
        );
        assert_eq!(has_check, expect_check, "相位 {} 门禁步声明面", def.id);
    }
    assert_eq!(
        auxiliary_hits, 0,
        "辅助步全退场：requirement 表 10 相位 steps 内零 PhaseStart / VerdictGate / PhaseLog"
    );

    // code-review / acceptance：无 executor 步、无检查步（评估-only 相位）
    for id in ["code-review", "acceptance"] {
        let def = table
            .iter()
            .find(|def| def.id == id)
            .unwrap_or_else(|| panic!("相位 {id} 应在表内"));
        assert!(
            !def.steps.iter().any(|step| step.node == StepNode::Executor),
            "评估-only 相位 {id} 不含 Executor 步"
        );
        assert!(
            !def.steps.iter().any(|step| matches!(
                step.node,
                StepNode::StaticCheck | StepNode::ArchiCheck | StepNode::TestExecution
            )),
            "评估-only 相位 {id} 不含检查门禁步"
        );
    }
}

/// 计划图单源 artifact_manifest 声明：proposal 含 `markdown-doc·proposal.md` /
/// `markdown-doc·specs/**`；dev-design 含 `markdown-doc·design.md` /
/// `markdown-doc·tasks.md`；test-design 含 `markdown-doc·test-design.md`；
/// implement 含 `tasks-progress·tasks.md`（下发面：实现期进度视图声明）；
/// test-execution 含 `markdown-doc·test-reports/**`（AC-1 / AC-7 归属权威源）。
#[test]
fn 计划图产物清单声明逐相位与设计表一致() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");

    let expect_manifest = |phase: &str| -> Vec<(&str, &str)> {
        match phase {
            "proposal" => vec![
                ("markdown-doc", "proposal.md"),
                ("markdown-doc", "specs/**"),
            ],
            "dev-design" => vec![("markdown-doc", "design.md"), ("markdown-doc", "tasks.md")],
            "test-design" => vec![("markdown-doc", "test-design.md")],
            "implement" => vec![("tasks-progress", "tasks.md")],
            "test-execution" => vec![("markdown-doc", "test-reports/**")],
            _ => Vec::new(),
        }
    };

    for def in table {
        let actual: Vec<(&str, &str)> = def
            .artifact_manifest
            .iter()
            .map(|spec| (spec.kind, spec.path))
            .collect();
        assert_eq!(
            actual,
            expect_manifest(def.id),
            "相位 {} 产物清单应与设计表一致",
            def.id
        );
        for spec in def.artifact_manifest {
            assert!(!spec.title.is_empty(), "清单标题非空（{}）", spec.path);
        }
    }

    // 无产物相位（test-gen / code-review / acceptance / archive 等）→ 空数组
    //（清单零占位不虚设；清单为唯一候选来源）
    for id in ["test-gen", "code-review", "acceptance", "archive"] {
        let def = table
            .iter()
            .find(|def| def.id == id)
            .unwrap_or_else(|| panic!("相位 {id} 应在表内"));
        assert!(
            def.artifact_manifest.is_empty(),
            "相位 {id} 清单应为空数组（不虚设占位项）"
        );
    }
}

/// 清单项边界：各 `path` 均为相对 POSIX 路径模式且无越界（绝对路径 / `../`
/// 前缀 / 空 `path` 均不出现）；kind 与清单绑定一致（kind 由清单声明，插件不
/// 靠扩展名 / 文件名猜测，AC-7 / R6 单源去重）。
#[test]
fn 计划图产物清单路径面与kind绑定() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");

    for def in table {
        for spec in def.artifact_manifest {
            assert!(!spec.path.is_empty(), "清单 path 非空：{}", def.id);
            assert!(
                !spec.path.starts_with('/') && !spec.path.starts_with('\\'),
                "清单 path 恒相对：{}",
                spec.path
            );
            assert!(!spec.path.contains('\\'), "清单 path 为 POSIX 形态");
            assert!(
                !spec.path.contains(':') && !spec.path.starts_with(".."),
                "清单 path 无盘符 / 无越界前缀：{}",
                spec.path
            );
            let glob = spec.path.strip_suffix("/**");
            if let Some(prefix) = glob {
                assert!(!prefix.is_empty(), "前缀 glob 的前缀非空：{}", spec.path);
                assert!(!prefix.contains('*'), "前缀 glob 仅后缀通配：{}", spec.path);
            }
            assert!(
                !spec.kind.is_empty(),
                "清单 kind 非空（清单为 kind 唯一来源）：{}",
                spec.path
            );
        }
        // proposal 清单不声明 tasks-progress kind（跨相位 kind 不串扰）
        if def.id == "proposal" {
            assert!(
                !def.artifact_manifest
                    .iter()
                    .any(|spec| spec.kind == "tasks-progress"),
                "proposal 清单不声明 tasks-progress kind"
            );
        }
    }
}

#[test]
fn 计划图on_fail语义与步绑定() {
    use super::phase_table::{ARCHI_FEEDBACK_LIMIT, FEEDBACK_LOOP_LIMIT};

    let table = phase_table("requirement").expect("requirement 应返回 Some");

    for def in table {
        for step in def.steps {
            assert_eq!(
                step.on_fail,
                expected_on_fail(def.id, step.node),
                "相位 {} 步 {:?} 的 on_fail 声明",
                def.id,
                step.node
            );
            if matches!(step.on_fail, Some(OnFail::FeedbackLoop { .. })) {
                let allowed = (matches!(def.id, "implement" | "test-gen")
                    && step.node == StepNode::StaticCheck)
                    || (matches!(def.id, "implement" | "code-analyze")
                        && step.node == StepNode::ArchiCheck)
                    || (def.id == "dev-design" && step.node == StepNode::ApiGenerate)
                    || step.node == StepNode::VerdictGate;
                assert!(
                    allowed,
                    "相位 {} 步 {:?} 不得携 FeedbackLoop",
                    def.id, step.node
                );
            }
            // 负向面：executor / evaluator 步不得携 Terminal
            if step.node.role().is_some() {
                assert!(
                    !matches!(step.on_fail, Some(OnFail::Terminal)),
                    "相位 {} agent 步 {:?} 不得携 Terminal",
                    def.id,
                    step.node
                );
            }
            // 负向面：Escalate 不得落到 agent 步（升格截断余下步依赖步序，agent
            // 步误声明会静默吞掉本相位评估链）
            if step.node.role().is_some() {
                assert!(
                    !matches!(step.on_fail, Some(OnFail::Escalate)),
                    "相位 {} agent 步 {:?} 不得携 Escalate",
                    def.id,
                    step.node
                );
            }
        }
    }

    // FeedbackLoop 计数上限两档：既有 static-check / verdict-gate 为 5，架构漂移
    // 门禁步与契约生成步为同源的 3（三段计数互不占用；limit 逐值可辨由 state_test
    // 承载）
    for def in table {
        for step in def.steps {
            if let Some(OnFail::FeedbackLoop { limit }) = step.on_fail {
                let expected = if matches!(step.node, StepNode::ArchiCheck | StepNode::ApiGenerate)
                {
                    ARCHI_FEEDBACK_LIMIT
                } else {
                    FEEDBACK_LOOP_LIMIT
                };
                assert_eq!(
                    limit, expected,
                    "相位 {} 步 {:?} 的反馈边计数上限",
                    def.id, step.node
                );
                assert!(limit > 0, "上限为正（零上限反馈无意义）");
            }
        }
    }
}

/// 正向（AC-11）：架构门禁反馈上限**单源直证**——`ARCHI_FEEDBACK_LIMIT == 3`
///（三次违例后升格），implement 的 `ArchiCheck` 步 `on_fail` 逐值取该常量（不是
/// 另一份重复字面量），且与 static-check / verdict-gate 的
/// `FEEDBACK_LOOP_LIMIT`（5）可辨（三段计数互不占用、互不顶替）。
#[test]
fn archi反馈上限常量直证且与implement步同源() {
    use super::phase_table::{ARCHI_FEEDBACK_LIMIT, FEEDBACK_LOOP_LIMIT};

    assert_eq!(
        ARCHI_FEEDBACK_LIMIT, 3,
        "架构门禁反馈上限 = 3（第 4 次违例升格，不无限回环）"
    );
    assert_ne!(
        ARCHI_FEEDBACK_LIMIT, FEEDBACK_LOOP_LIMIT,
        "与既有 static-check / verdict-gate 上限（5）分段独立"
    );
    const { assert!(ARCHI_FEEDBACK_LIMIT > 0, "上限为正（零上限反馈无意义）") };

    let table = phase_table("requirement").expect("requirement 应返回 Some");
    let implement = phase_of(table, "implement");
    let archi = implement
        .steps
        .iter()
        .find(|step| step.node == StepNode::ArchiCheck)
        .expect("implement 应含 ArchiCheck 步");
    assert_eq!(
        archi.on_fail,
        Some(OnFail::FeedbackLoop {
            limit: ARCHI_FEEDBACK_LIMIT
        }),
        "表内 limit 与常量同值（增删一处即错位即红）"
    );

    // 计数边界（0 / 1 / 3 / 4 超限）：上限语义即「第 limit+1 次升格」——常量
    // 本身可作计数比较端（walker 侧的升格行为由 walker_test 承载）
    let mut attempts: u32 = 0;
    for _ in 0..ARCHI_FEEDBACK_LIMIT {
        attempts += 1;
        assert!(
            attempts <= ARCHI_FEEDBACK_LIMIT,
            "第 {attempts} 次违例仍走反馈边（未升格）"
        );
    }
    attempts += 1;
    assert!(
        attempts > ARCHI_FEEDBACK_LIMIT,
        "第 {} 次违例越限 → 升格（代写 fail、不跑 evaluator）",
        ARCHI_FEEDBACK_LIMIT + 1
    );
}

/// 类型收敛：`PhaseDefinition` 穷尽解构含 `steps` / `artifact_manifest` 新字段
///（无 `..` 兜底——字段增删即编译失败）；`StepDefinition` 穷尽解构三字段；
/// 表项逐字段与本地期望表等值（防 const 表漂移，AC-1）。
#[test]
fn 计划图类型收敛与const表逐项等值() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");

    for def in table {
        let PhaseDefinition {
            id,
            description,
            steps,
            artifact_manifest,
            prerequisites,
            backtrackable,
            executor,
            evaluator,
        } = def;
        assert_eq!(*id, def.id, "id 字段解构等值");
        assert!(
            *backtrackable == (*id != "initialize"),
            "相位 {id} backtrackable 自描述（仅 initialize false）"
        );
        assert!(!description.is_empty(), "相位 {id} description 非空");
        // 前置依赖表内自描述（字段类型 `&'static [&'static str]`；无独立 match 兜底）
        let _: &&'static [&'static str] = prerequisites;
        assert_eq!(
            *prerequisites, def.prerequisites,
            "prerequisites 字段解构等值（表内自描述单源）"
        );
        assert_eq!(
            steps.len(),
            expected_steps(id).len(),
            "steps 长度与期望表一致"
        );
        assert_eq!(
            artifact_manifest
                .iter()
                .map(|spec| (spec.kind, spec.path))
                .collect::<Vec<_>>(),
            def.artifact_manifest
                .iter()
                .map(|spec| (spec.kind, spec.path))
                .collect::<Vec<_>>(),
            "清单逐项等值（防 const 表漂移）"
        );
        let StepDefinition {
            node: _,
            on_fail: _,
        } = steps[0];
        // 角色齐备性回归：executor / evaluator 与相位角色绑定一致
        let has_executor_step = steps.iter().any(|step| step.node == StepNode::Executor);
        if has_executor_step {
            assert!(
                executor.is_some(),
                "相位 {id} 含 Executor 步则 executor spec 齐备"
            );
        }
        let has_evaluator_step = steps.iter().any(|step| step.node == StepNode::Evaluator);
        if has_evaluator_step {
            assert!(
                evaluator.is_some(),
                "相位 {id} 含 Evaluator 步则 evaluator spec 齐备"
            );
        }
        // test-execution 相位无 agent 步且双角色 spec 缺席（确定性相位，与
        // archive 同形——「首败交决策」由门禁步 `OnFail::Escalate` 自描述）
        if *id == "test-execution" {
            assert!(
                executor.is_none(),
                "test-execution 确定性相位 executor spec 缺席"
            );
            assert!(!has_executor_step && !has_evaluator_step);
        }
    }
    // 全表 8 相位：executor 5 / evaluator 7（评估-only 两相位无 executor，
    // test-execution 双缺席）
    assert_eq!(table.iter().filter(|def| def.executor.is_some()).count(), 5);
    assert_eq!(
        table.iter().filter(|def| def.evaluator.is_some()).count(),
        7
    );
}

/// 计划步声明的线面镜像（`StepDefinition` 本体为 `&'static str` / const 表静态
/// 载体，无 serde 派生——往返以同词汇面镜像承载：`node` / `on_fail` 直用封闭
/// 集类型）。
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct StepDefinitionWire {
    node: StepNode,
    on_fail: Option<OnFail>,
}

/// 产物清单项的线面镜像（`ArtifactSpec` 三字段逐项出线）。
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct ArtifactSpecWire {
    kind: String,
    path: String,
    title: String,
}

/// 序列化往返逐字段可辨：相位表 `steps` / `artifact_manifest` 经线面镜像序列
/// 化 → 反序列化后与 const 表逐项等值（往返不失真即防 const 表漂移；步词
/// snake_case 线面与落库词汇同源，AC-1）。
#[test]
fn 计划图类型收敛_序列化往返与const表逐项等值() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");

    for def in table {
        // 序列化半边：const 表 → 线面镜像（节点词汇 / on_fail / prompt 内容）
        let steps: Vec<StepDefinitionWire> = def
            .steps
            .iter()
            .map(|step| StepDefinitionWire {
                node: step.node,
                on_fail: step.on_fail,
            })
            .collect();
        let manifest: Vec<ArtifactSpecWire> = def
            .artifact_manifest
            .iter()
            .map(|spec| ArtifactSpecWire {
                kind: spec.kind.to_owned(),
                path: spec.path.to_owned(),
                title: spec.title.to_owned(),
            })
            .collect();
        let steps_wire = serde_json::to_string(&steps).expect("steps 出线应成功");
        let manifest_wire = serde_json::to_string(&manifest).expect("清单出线应成功");

        // 反序列化半边：线面 → 与 const 表逐项等值（同序同长同字段）
        let steps_back: Vec<StepDefinitionWire> =
            serde_json::from_str(&steps_wire).expect("steps 往返应成功");
        let manifest_back: Vec<ArtifactSpecWire> =
            serde_json::from_str(&manifest_wire).expect("清单往返应成功");
        assert_eq!(
            steps_back, steps,
            "相位 {} steps 序列化往返逐项等值",
            def.id
        );
        assert_eq!(
            manifest_back, manifest,
            "相位 {} artifact_manifest 序列化往返逐项等值",
            def.id
        );
        assert_eq!(
            steps_back.len(),
            expected_steps(def.id).len(),
            "相位 {} 往返后步数与计划图一致",
            def.id
        );
        assert_eq!(
            steps_back.iter().map(|step| step.node).collect::<Vec<_>>(),
            expected_steps(def.id),
            "相位 {} 往返后步序列与计划图逐项一致",
            def.id
        );

        // 词面往返不失真：节点逐字为 snake_case 线词（与执行图落库词汇同源）
        for (step, line) in steps_back.iter().zip(&steps) {
            let word = serde_json::to_value(line.node).expect("节点出线应成功");
            assert_eq!(
                word,
                serde_json::json!(step.node.as_str()),
                "相位 {} 节点线词逐字往返（snake_case 词汇单点）",
                def.id
            );
        }

        // 清单项三字段逐项等值（kind 与 path 绑定一致；相对路径无越界、title
        // 非空不虚设——清单为唯一候选来源）
        assert_eq!(
            manifest_back
                .iter()
                .map(|spec| (spec.kind.as_str(), spec.path.as_str(), spec.title.as_str()))
                .collect::<Vec<_>>(),
            def.artifact_manifest
                .iter()
                .map(|spec| (spec.kind, spec.path, spec.title))
                .collect::<Vec<_>>(),
            "相位 {} 清单项三字段往返逐项等值（const 表为唯一事实源）",
            def.id
        );
        for spec in &manifest_back {
            assert!(!spec.title.is_empty(), "相位 {} 清单项人读标题非空", def.id);
            assert!(
                !spec.path.starts_with('/') && !spec.path.starts_with("../"),
                "相位 {} 清单相对路径无越界（绝对路径 / `../` 零形态）: {}",
                def.id,
                spec.path
            );
        }
    }
}

/// `allowed_backtrack_phases` 边界：空表（`&[]`）+ 任意 current_phase → 空 Vec
///（无表不臆测，白名单语义零改动锚）。
#[test]
fn 白名单空表返回空vec() {
    assert!(allowed_backtrack_phases(&[], "proposal").is_empty());
    assert!(allowed_backtrack_phases(&[], "acceptance").is_empty());
    assert!(allowed_backtrack_phases(&[], "archive").is_empty());
    assert!(allowed_backtrack_phases(&[], "").is_empty());
    assert!(allowed_backtrack_phases(&[], "不存在的相位").is_empty());
}

// ---------------------------------------------------------------------------
// 归档相位声明（AC-1 / AC-2 / AC-8）
// ---------------------------------------------------------------------------

/// archive 相位声明（正向）：`phase_table("requirement")` 末位为 archive 确定性
/// 相位——`executor=None` / `evaluator=None`（无 agent 角色 spec）、
/// `artifact_manifest` 空数组、description 非空（AC-1）。
#[test]
fn archive相位声明_末位确定性相位无角色spec零清单() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");

    let archive = table.last().expect("末位相位应在场");
    assert_eq!(archive.id, "archive", "archive 为末位（第 9）路由相位");
    assert_eq!(
        table.iter().position(|def| def.id == "archive"),
        Some(table.len() - 1),
        "archive 相位序号 = 表尾"
    );
    assert_eq!(archive.id, "archive");
    assert!(
        !archive.description.is_empty(),
        "archive description 非空（人读相位说明）"
    );
    assert!(
        archive.executor.is_none(),
        "archive executor 恒 None（确定性相位）"
    );
    assert!(
        archive.evaluator.is_none(),
        "archive evaluator 恒 None（空 checklist 落账替代评估证据）"
    );
    assert!(
        archive.artifact_manifest.is_empty(),
        "archive 零产物清单（空数组，不虚设占位项）"
    );
}

/// archive 步序（正向）：archive `steps` 恰 9 步且与 design 数据模型表逐位一致
///（Preflight → Commit → Rebase → ResolveConflicts → Merge → SpecSync → Cleanup →
/// Seal → Finalize），首步 Preflight、末步 Finalize（AC-7 九步链序）。开相与相位
/// 收口是相位机固定动作（`enter_phase` / `settle_phase`），不在 `steps` 内。
#[test]
fn archive相位九步序列与设计表一致() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");
    let archive = table
        .iter()
        .find(|def| def.id == "archive")
        .expect("archive 相位应在表内");

    let actual: Vec<StepNode> = archive.steps.iter().map(|step| step.node).collect();
    assert_eq!(
        actual,
        ARCHIVE_STEP_ORDER.to_vec(),
        "archive 九步序列逐位一致"
    );
    assert_eq!(
        actual.len(),
        9,
        "archive 步数恰 9（ARCHIVE_STEP_ORDER 常量算式，零字面 9 散落）"
    );
    assert_eq!(
        archive.steps.first().map(|step| step.node),
        Some(StepNode::Preflight),
        "archive 首步为恒真实步 Preflight（开相已移出 steps）"
    );
    assert_eq!(
        archive.steps.last().map(|step| step.node),
        Some(StepNode::Finalize),
        "archive 末步为恒真实步 Finalize（落账已移出 steps）"
    );
    // 反向断言：首末步均非辅助步词（防「改表不改断言」）
    for word in AUXILIARY_STEP_WORDS {
        assert!(
            !actual.contains(&word),
            "archive steps 不得含辅助步词 {word:?}"
        );
    }
    // Cleanup 位次锚：介于 SpecSync 与 Seal（… Merge → SpecSync → Cleanup →
    // Seal → …）
    let cleanup_pos = actual
        .iter()
        .position(|node| *node == StepNode::Cleanup)
        .expect("Cleanup 步应在 archive 步序内");
    assert_eq!(
        actual.get(cleanup_pos - 1),
        Some(&StepNode::SpecSync),
        "Cleanup 紧随 SpecSync"
    );
    assert_eq!(
        actual.get(cleanup_pos + 1),
        Some(&StepNode::Seal),
        "Cleanup 后继为 Seal"
    );
    // 九步逐位无重复（关键步各恰一次）
    for node in [
        StepNode::Preflight,
        StepNode::Commit,
        StepNode::Rebase,
        StepNode::ResolveConflicts,
        StepNode::Merge,
        StepNode::SpecSync,
        StepNode::Cleanup,
        StepNode::Seal,
        StepNode::Finalize,
    ] {
        assert_eq!(
            actual
                .iter()
                .filter(|candidate| **candidate == node)
                .count(),
            1,
            "{node:?} 在 archive 步序中恰出现一次"
        );
    }
}

/// archive 步 `on_fail` 语义（正向）：九步 `on_fail` 恒 `None`——步失败即
/// Terminal 收口，不唤决策 agent、不进相位重试（AC-8 失败停链；Cleanup 尽力
/// 语义驻 walker 执行体，声明面 `None` 与其余步一致）。辅助步退场未带走任何
/// `on_fail` 声明的证明：`VerdictGate` 的 `FeedbackLoop` / `Terminal` 声明已在
/// 本相位之外一并消失，archive 侧零 `Escalate` / 零 `FeedbackLoop` 恒成立。
#[test]
fn archive步on_fail恒none_失败即终态() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");
    let archive = table
        .iter()
        .find(|def| def.id == "archive")
        .expect("archive 相位应在表内");

    assert_eq!(archive.steps.len(), 9);
    for step in archive.steps {
        assert_eq!(
            step.on_fail, None,
            "archive 步 {:?} on_fail 恒 None（失败停链，无反馈边 / 无决策分支）",
            step.node
        );
        assert!(
            !matches!(step.on_fail, Some(OnFail::FeedbackLoop { .. })),
            "archive 步 {:?} 不得携 FeedbackLoop（归档步不回流 agent）",
            step.node
        );
        assert!(
            !matches!(step.on_fail, Some(OnFail::Terminal)),
            "archive 步 {:?} 不显式声明 Terminal（缺省即按步失败收场）",
            step.node
        );
    }
}

/// archive 步分组可派生（正向）：archive 步经 `StepNode::group()` 分派
///（commit / rebase / merge / cleanup / finalize→Git、preflight / seal→Exec、
/// spec_sync / resolve_conflicts→Agent），与 orchestration 三分支执行缝分派前置
/// 一致（AC-7 / cleanup 归 Git 分组）。辅助步退场后本相位零 `PhaseStart` /
/// `PhaseLog` 项，分组分派面随之收缩。
#[test]
fn archive步分组可派生_三分支缝分派前置() {
    use crate::state::StepGroup;

    let expect_group = |node: StepNode| -> StepGroup {
        match node {
            StepNode::Preflight | StepNode::Seal => StepGroup::Exec,
            StepNode::Commit
            | StepNode::Rebase
            | StepNode::Merge
            | StepNode::Cleanup
            | StepNode::Finalize => StepGroup::Git,
            StepNode::SpecSync | StepNode::ResolveConflicts => StepGroup::Agent,
            other => panic!("archive 步序含越集节点 {other:?}"),
        }
    };

    for node in ARCHIVE_STEP_ORDER {
        assert_eq!(node.group(), expect_group(node), "{node:?} 分组派生一致");
    }
    // 四分类计数：Exec 2（preflight / seal）/ Git 5（含 cleanup）/ Agent 2（Gate
    // 零——归档无门禁步）；合计 9 = 归档步数
    let groups: Vec<StepGroup> = ARCHIVE_STEP_ORDER.iter().map(|node| node.group()).collect();
    assert_eq!(groups.iter().filter(|g| **g == StepGroup::Exec).count(), 2);
    assert_eq!(groups.iter().filter(|g| **g == StepGroup::Git).count(), 5);
    assert_eq!(groups.iter().filter(|g| **g == StepGroup::Agent).count(), 2);
    assert_eq!(
        groups.iter().filter(|g| **g == StepGroup::Gate).count(),
        0,
        "归档零门禁步（无 verdict 预算分支）"
    );
}

/// ARCHIVE_STEPS 类型收敛（异常）：archive 九步均为 `StepNode` 二十值封闭集
/// 成员（线画 snake_case 词与执行图落库同源、不引用退役 `ArchiveStage` 词汇），
/// 长度恰 9、无越集节点（AC-7）。
#[test]
fn archive_steps类型收敛_封闭集取值且长度九() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");
    let archive = table
        .iter()
        .find(|def| def.id == "archive")
        .expect("archive 相位应在表内");

    assert_eq!(archive.steps.len(), 9, "ARCHIVE_STEPS 长度恰 9");

    // 九步词面均在 StepNode 二十值封闭集内（逐词往返 = snake_case 线词）
    let closed_set: Vec<&'static str> = ARCHIVE_STEP_ORDER
        .iter()
        .map(|node| node.as_str())
        .collect();
    for step in archive.steps {
        let word = step.node.as_str();
        assert!(
            closed_set.contains(&word),
            "归档步词 {word:?} 应在归档九步闭集内"
        );
        // 线面往返（封闭集编码→解码无失真，越集词即败）
        let back: StepNode = serde_json::from_value(serde_json::json!(word))
            .unwrap_or_else(|_| panic!("归档步词 {word:?} 应可反序列化"));
        assert_eq!(back, step.node, "归档步词 {word:?} 往返逐词可辨");
        // 退役 ArchiveStage 词汇不在新步序内
        for retired in ["archive_stage", "stage", "prepare", "workflow", "archive"] {
            assert_ne!(word, retired, "archive 步序不沿用退役词汇 {retired:?}");
        }
    }
    // 归档步不得复用其它相位的执行图角色步（无 Executor / Evaluator / Decision /
    // 三门——归档无会话角色 spec 与门禁分支）
    for step in archive.steps {
        assert!(
            !matches!(
                step.node,
                StepNode::Executor
                    | StepNode::Evaluator
                    | StepNode::Decision
                    | StepNode::VerdictGate
                    | StepNode::RetryGate
                    | StepNode::WhitelistGate
                    | StepNode::StaticCheck
                    | StepNode::TestExecution
            ),
            "归档步 {:?} 不得为路由相位的角色 / 门禁步",
            step.node
        );
    }
}

// ---------------------------------------------------------------------------
// 归档 Cleanup 步声明（worktree-cleanup-and-active-cap / AC-4）：尽力步形态 /
// 两表同源 static / 词表与二十值封闭集对照
// ---------------------------------------------------------------------------

/// Cleanup 步 `StepDefinition` 声明形态（边界）：`node=StepNode::Cleanup`、
/// `on_fail=None`（尽力语义驻 walker 执行体，声明面与其余步一致——非 agent
/// 步零 prompt、无独立失败语义）；两表（requirement / test-only）archive
/// 相位同面在案。
#[test]
fn archive_cleanup步声明形态_node与on_fail() {
    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");
        let archive = table
            .iter()
            .find(|def| def.id == "archive")
            .expect("archive 相位应在表内");
        let cleanup = archive
            .steps
            .iter()
            .find(|step| step.node == StepNode::Cleanup)
            .unwrap_or_else(|| panic!("{workflow_type} 表 archive 应含 Cleanup 步"));
        assert_eq!(cleanup.node, StepNode::Cleanup, "{workflow_type} 表节点词");
        assert_eq!(
            cleanup.on_fail, None,
            "{workflow_type} 表 Cleanup on_fail 恒 None（尽力语义驻 walker）"
        );
        // 分组派生：Git 组（与 commit / rebase / merge / finalize 同族）
        assert_eq!(
            cleanup.node.group(),
            crate::state::StepGroup::Git,
            "{workflow_type} 表 Cleanup 归 Git 分组"
        );
        assert_eq!(cleanup.node.role(), None, "Cleanup 恒非 agent 步");
    }
}

/// 两 workflow_type 共用同一 static 单源（正向）：requirement 与 test-only 的
/// archive 步序逐位一致且 steps 切片指针等值（复用即单源——`ARCHIVE_STEPS`
/// 声明自然出线，零函数改动、零表复制）。
#[test]
fn archive两表共用同一static单源_步序逐位一致() {
    let requirement = phase_table("requirement").expect("requirement 应返回 Some");
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");
    let lhs = phase_of(requirement, "archive");
    let rhs = phase_of(test_only, "archive");

    assert_eq!(
        lhs.steps, rhs.steps,
        "两表 archive 步序逐位等值（同一 static 引用）"
    );
    assert!(
        std::ptr::eq(lhs.steps.as_ptr(), rhs.steps.as_ptr()),
        "两表 archive steps 共用同一 static（指针等值——扩步单源不漂移）"
    );
}

/// 九步词表与 `StepNode` 二十值封闭集对照（枚举遍历）：archive 步词无漂移、
/// 无重复、全在封闭集内——九词各恰出现一次且逐一经 serde 往返可辨（扩步不
/// 引入退役词 / 越集词）。
#[test]
fn archive九步词表与step_node二十值封闭集对照() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");
    let archive = table
        .iter()
        .find(|def| def.id == "archive")
        .expect("archive 相位应在表内");

    // 步词无重复：九词去重后仍 9（无重复插入）
    let mut words: Vec<&str> = archive
        .steps
        .iter()
        .map(|step| step.node.as_str())
        .collect();
    assert_eq!(words.len(), 9, "九步词表");
    let total = words.len();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), total, "步词无重复: {words:?}");

    // 全在 StepNode 二十值封闭集内：逐词 serde 往返可辨（越集词即败）+ 与
    // RunStepKind 同词面（落库零映射）
    for step in archive.steps {
        let word = step.node.as_str();
        let back: StepNode = serde_json::from_value(serde_json::json!(word))
            .unwrap_or_else(|_| panic!("归档步词 {word:?} 应在二十值封闭集内"));
        assert_eq!(back, step.node, "步词 {word:?} 往返逐词可辨");
        assert_eq!(
            serde_json::to_value(step.node).expect("出线应成功"),
            serde_json::json!(word),
            "wire 词面与 as_str 一致: {word}"
        );
    }
}

// ---------------------------------------------------------------------------
// test-only 表（AC-1 / AC-2 / AC-3）：步序 / 清单复用 / prompt 静态面 / 分派边界
// ---------------------------------------------------------------------------

/// test-only 表产物清单（正向）：proposal 复用 `PROPOSAL_MANIFEST`（proposal.md +
/// specs/**）、test-execution 复用 `TEST_EXECUTION_MANIFEST`（test-reports/**）、
/// code-analyze 声明 `markdown-doc·design.md`（源码分析）、test-design 声明
/// `markdown-doc·test-design.md`、其余无产物相位空数组。
#[test]
fn test_only表产物清单复用与code_analyze清单声明() {
    let table = phase_table("test-only").expect("test-only 应返回 Some");

    let expect: &[(&str, &[(&str, &str)])] = &[
        ("initialize", &[]),
        (
            "proposal",
            &[
                ("markdown-doc", "proposal.md"),
                ("markdown-doc", "specs/**"),
            ],
        ),
        ("code-analyze", &[("markdown-doc", "design.md")]),
        ("test-design", &[("markdown-doc", "test-design.md")]),
        ("test-gen", &[]),
        ("test-execution", &[("markdown-doc", "test-reports/**")]),
        ("archive", &[]),
    ];

    for def in table {
        let (_, expected) = expect
            .iter()
            .find(|(id, _)| *id == def.id)
            .unwrap_or_else(|| panic!("对照表缺相位 {}", def.id));
        let actual: Vec<(&str, &str)> = def
            .artifact_manifest
            .iter()
            .map(|spec| (spec.kind, spec.path))
            .collect();
        assert_eq!(
            actual,
            expected.to_vec(),
            "test-only 相位 {} 产物清单",
            def.id
        );
        for spec in def.artifact_manifest {
            assert!(!spec.title.is_empty(), "清单标题非空（{}）", spec.path);
            assert!(
                !spec.path.starts_with('/') && !spec.path.starts_with(".."),
                "清单路径恒相对且无越界：{}",
                spec.path
            );
        }
    }

    // code-analyze 清单声明 design.md（源码分析文档，分析相位铸产物在案）
    let code_analyze = phase_of(table, "code-analyze");
    assert_eq!(
        code_analyze.artifact_manifest[0].title, "源码分析",
        "code-analyze 清单标题随声明"
    );
}

#[test]
fn test_only表steps与on_fail全表扫描() {
    let table = phase_table("test-only").expect("test-only 应返回 Some");
    assert_eq!(table.len(), 7, "test-only 七相位（initialize 表头扩位）");

    for def in table {
        let actual: Vec<StepNode> = def.steps.iter().map(|step| step.node).collect();
        assert_eq!(
            actual,
            expected_steps(def.id),
            "test-only 相位 {} 步序",
            def.id
        );
        assert!(!def.steps.is_empty(), "相位 {} steps 非空", def.id);
        // 辅助步零声明守卫（test-only 表，与 requirement 表各跑一遍——漏改一表
        // 即红，R7 的守卫面）
        for word in AUXILIARY_STEP_WORDS {
            assert!(
                !actual.contains(&word),
                "test-only 相位 {} 的 steps 不得含辅助步词 {:?}",
                def.id,
                word
            );
        }

        for step in def.steps {
            assert_eq!(
                step.on_fail,
                expected_on_fail(def.id, step.node),
                "相位 {} 步 {:?} on_fail 声明",
                def.id,
                step.node
            );
            if matches!(step.on_fail, Some(OnFail::FeedbackLoop { .. })) {
                let allowed = (def.id == "test-gen" && step.node == StepNode::StaticCheck)
                    || (def.id == "code-analyze"
                        && matches!(step.node, StepNode::ApiGenerate | StepNode::ArchiCheck));
                assert!(
                    allowed,
                    "test-only 相位 {} 步 {:?} 不得携 FeedbackLoop",
                    def.id, step.node
                );
            }
        }
    }

    // 首末步均为真实步（辅助步退场后相位入口 / 收口不再是节点）
    let initialize = phase_of(table, "initialize");
    assert_eq!(
        initialize.steps.first().map(|step| step.node),
        Some(StepNode::Clean)
    );
    assert_eq!(
        initialize.steps.last().map(|step| step.node),
        Some(StepNode::TestExecution)
    );
}

/// 分派边界（异常 / 负向）：未知类型不落任一表——`phase_table` 返回 `None` 而非
/// 退化 requirement（写面 / 详情读面显式拒绝的依据）。
#[test]
fn phase_table未知类型不退化requirement() {
    let requirement = phase_table("requirement").expect("requirement 应返回 Some");
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");
    assert_ne!(
        requirement.as_ptr(),
        test_only.as_ptr(),
        "两表为不同静态表（两值分派不共用同一份表身）"
    );

    for unknown in [
        "bug-fix",
        "Bug-Fix",
        "",
        " ",
        "\t",
        "requirement-s",
        " test-only2",
    ] {
        assert!(
            phase_table(unknown).is_none(),
            "未知类型 {unknown:?} 恒 None（MUST NOT 静默当 requirement 跑）"
        );
    }
}

// ---------------------------------------------------------------------------
// test-execution 拆步（desktop-fix-mutation-test / AC-1）：四步序 + MutationTest
// on_fail 反馈边② + 两表同式 + 序列边界
// ---------------------------------------------------------------------------

/// 拆步两步序（正向 / AC-1）：`TEST_EXECUTION_STEPS` 恰 `[TestExecution,
/// MutationTest]`——测试 / 覆盖率修绿后才跑突变（walker 顺序执行天然保证）；
/// requirement 与 test-only 两表复用同一 static（`steps` 指针等值即天然同式）。
#[test]
fn test_execution拆步两步序且两表同式() {
    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");
        let def = phase_of(table, "test-execution");
        let nodes: Vec<StepNode> = def.steps.iter().map(|step| step.node).collect();
        assert_eq!(
            nodes,
            [StepNode::TestExecution, StepNode::MutationTest],
            "{workflow_type} 表 test-execution 拆步两步序（AC-1）"
        );
        assert_eq!(
            def.steps.len(),
            2,
            "步数 2（开相 / 落账移出 steps，MutationTest 拆步保留）"
        );
    }

    // 两表同式：同一 static 引用（`steps` 切片指针逐字等值——天然同式不漂移）
    let requirement = phase_table("requirement").expect("requirement 应返回 Some");
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");
    let lhs = phase_of(requirement, "test-execution");
    let rhs = phase_of(test_only, "test-execution");
    assert!(
        std::ptr::eq(lhs.steps.as_ptr(), rhs.steps.as_ptr()),
        "两表 test-execution steps 共用同一 static（指针等值）"
    );
    assert_eq!(lhs.steps, rhs.steps, "逐元素等值双断言（Copy 面）");
}

/// MutationTest `on_fail` 形态（正向 / AC-6）：`on_fail =
/// Some(OnFail::FeedbackLoop { limit: FEEDBACK_LOOP_LIMIT })`（独立反馈边②，
/// 与 test-execution 反馈边①分立计数）。
#[test]
fn mutation_test步on_fail升格() {
    use super::phase_table::FEEDBACK_LOOP_LIMIT;

    assert_eq!(
        FEEDBACK_LOOP_LIMIT, 5,
        "static-check / verdict-gate 反馈上限常量保留"
    );

    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");
        let def = phase_of(table, "test-execution");
        let mutation = def
            .steps
            .iter()
            .find(|step| step.node == StepNode::MutationTest)
            .unwrap_or_else(|| panic!("{workflow_type} 表应含 MutationTest 步"));
        assert_eq!(
            mutation.on_fail,
            Some(OnFail::Escalate),
            "{workflow_type} 表 MutationTest on_fail = Escalate（首败升格交决策）"
        );
    }
}

/// 序列边界（改写 / AC-1 / AC-7）：末位为真实步 `MutationTest`（落账已移出
/// `steps`）、`MutationTest` 恰一次（拆步不重复插入）、TestExecution 与
/// MutationTest 相邻且序保持（绿后才突变）。
#[test]
fn test_execution拆步序列边界_末位真实步且mutation恰一次() {
    let table = phase_table("requirement").expect("requirement 应返回 Some");
    let def = phase_of(table, "test-execution");
    let nodes: Vec<StepNode> = def.steps.iter().map(|step| step.node).collect();

    assert_eq!(
        nodes.last(),
        Some(&StepNode::MutationTest),
        "末位为末个真实步（PhaseLog 已移出 steps）"
    );
    assert!(
        !nodes.contains(&StepNode::PhaseLog) && !nodes.contains(&StepNode::PhaseStart),
        "开相 / 落账不在 steps 内"
    );
    assert_eq!(
        nodes
            .iter()
            .filter(|node| **node == StepNode::MutationTest)
            .count(),
        1,
        "MutationTest 恰一次（拆步不重复插入）"
    );
    let test_pos = nodes
        .iter()
        .position(|node| *node == StepNode::TestExecution)
        .expect("TestExecution 在场");
    let mutation_pos = nodes
        .iter()
        .position(|node| *node == StepNode::MutationTest)
        .expect("MutationTest 在场");
    assert_eq!(
        mutation_pos,
        test_pos + 1,
        "MutationTest 紧随 TestExecution（绿后才突变，顺序保证）"
    );

    // 其它相位零改动：MutationTest 仅出现于 test-execution 相位（拆步不影响
    // 静态检查 / 归档等相位）
    for def in table.iter().filter(|def| def.id != "test-execution") {
        assert!(
            !def.steps
                .iter()
                .any(|step| step.node == StepNode::MutationTest),
            "相位 {} 不含 MutationTest 步（拆步仅作用 test-execution）",
            def.id
        );
    }
}

// ---------------------------------------------------------------------------
// initialize 一次性表头（check-before-flow-start / AC-1 / AC-4 / AC-6 / AC-7）：
// 表头确定性相位全字段锚 + 两表同源 static + backtrackable 属性过滤 + 常量 /
// 再导出编译锚（Mock策略：无——编译期 const static 表直读断言，零 IO）
// ---------------------------------------------------------------------------

/// initialize 表项确定性声明全字段锚（正向，单次）：`description == "基线检查"`、
/// steps 四步序（Clean → StaticCheck → ArchiCheck → TestExecution；Clean 为
/// `on_fail=None`，三检查步均 `on_fail=Some(OnFail::Terminal)`）、
/// artifact_manifest 空、prerequisites=[]、executor=None、
/// evaluator=None、backtrackable=false。开相与相位收口不在 `steps` 内。
#[test]
fn initialize表项确定性声明全字段锚() {
    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");
        let initialize = phase_of(table, "initialize");

        assert_eq!(initialize.id, "initialize", "{workflow_type} 表头 id 逐字");
        assert_eq!(
            initialize.description, "检查变更环境和基线代码",
            "{workflow_type} initialize description 逐字（人读标签源）"
        );

        // steps 四步序逐位
        let nodes: Vec<StepNode> = initialize.steps.iter().map(|step| step.node).collect();
        assert_eq!(
            nodes,
            INITIALIZE_STEP_ORDER.to_vec(),
            "{workflow_type} initialize 四步序逐位（Clean → StaticCheck → ArchiCheck → TestExecution）"
        );
        assert_eq!(
            initialize.steps.len(),
            4,
            "{workflow_type} initialize 步数恰四（archi 基线检查插在 static 与 test 之间，恰 +1）"
        );

        // 步声明逐字段（on_fail 三态按步绑定）
        for step in initialize.steps {
            let expect_on_fail = match step.node {
                StepNode::StaticCheck | StepNode::ArchiCheck | StepNode::TestExecution => {
                    Some(OnFail::Terminal)
                }
                StepNode::Clean => None,
                other => panic!("initialize 不含步 {other:?}"),
            };
            assert_eq!(
                step.on_fail, expect_on_fail,
                "{workflow_type} initialize 步 {:?} on_fail 声明（三检查步 Terminal——基线绿门失败即停）",
                step.node
            );
        }

        // 确定性相位其余字段：零清单、零前置、双角色缺席、不可回溯
        assert!(
            initialize.artifact_manifest.is_empty(),
            "{workflow_type} initialize artifact_manifest 空"
        );
        assert!(
            initialize.prerequisites.is_empty(),
            "{workflow_type} initialize 零前置"
        );
        assert!(
            initialize.executor.is_none(),
            "{workflow_type} initialize executor None（确定性相位零 agent）"
        );
        assert!(
            initialize.evaluator.is_none(),
            "{workflow_type} initialize evaluator None"
        );
        assert!(
            !initialize.backtrackable,
            "{workflow_type} initialize backtrackable=false（基线检查不可回溯重做）"
        );
    }
}

/// 两表 initialize 同源（边界，单次）：requirement 与 test-only 的 initialize
/// steps 逐位等值且共用同一 static（`INITIALIZE_STEPS` 两表共享——沿
/// `PROPOSAL_STEPS` 复用先例断言形态：指针等值 + 逐元素等值双锚）；步序首
/// Clean / 末 TestExecution / Clean 相位内独占（initialize 之外相位零 Clean 步）。
#[test]
fn 两表initialize共用同一static单源且clean步独占() {
    let requirement = phase_table("requirement").expect("requirement 应返回 Some");
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");
    let lhs = phase_of(requirement, "initialize");
    let rhs = phase_of(test_only, "initialize");

    // 同一 static（指针等值）+ 逐元素等值双断言
    assert!(
        std::ptr::eq(lhs.steps.as_ptr(), rhs.steps.as_ptr()),
        "两表 initialize steps 共用同一 static（INITIALIZE_STEPS 单源）"
    );
    assert_eq!(lhs.steps, rhs.steps, "逐元素等值（Copy 面）");

    // Clean 相位内独占：initialize 之外任何相位零 Clean 步（枚举遍历两表）
    for table in [requirement, test_only] {
        for def in table.iter().filter(|def| def.id != "initialize") {
            assert!(
                !def.steps.iter().any(|step| step.node == StepNode::Clean),
                "相位 {} 不含 Clean 步（基线恢复步 initialize 独占）",
                def.id
            );
        }
    }
}

/// backtrackable 属性全表对拍（边界，枚举遍历）：既有 15 条目全部
/// `backtrackable: true`（两表逐条断言——requirement 8 路由 + archive、
/// test-only 5 agent + archive）；initialize 为唯一 `false` 条目（表内自描述
/// 属性全量对拍——两表合计 15 true + 2 false）。
#[test]
fn backtrackable全表对拍_initialize唯一false() {
    for (workflow_type, expect_true_count) in [("requirement", 9usize), ("test-only", 6usize)] {
        let table = phase_table(workflow_type).expect("相位表应可达");
        let true_count = table.iter().filter(|def| def.backtrackable).count();
        let false_count = table.iter().filter(|def| !def.backtrackable).count();
        assert_eq!(
            true_count, expect_true_count,
            "{workflow_type} backtrackable=true 条目数（既有条目全补 true）"
        );
        assert_eq!(
            false_count, 1,
            "{workflow_type} backtrackable=false 恰一条（initialize 唯一）"
        );
        for def in table {
            assert_eq!(
                def.backtrackable,
                def.id != "initialize",
                "{workflow_type} 相位 {} backtrackable 属性（仅 initialize false）",
                def.id
            );
        }
    }
}

/// INITIALIZE_PHASE_ID 常量锚（正向，单次）：逐字 `"initialize"` 且与两表表头
/// 相位 id 相等（单源同值断言）；write/mod.rs 再导出面编译锚——
/// `workflow::write::INITIALIZE_PHASE_ID` 路径引用与 `phase_table::INITIALIZE_
/// PHASE_ID` 同值（再导出零漂移——walker import 面出口存在性证明）。
#[test]
fn initialize_phase_id常量逐字且再导出同值() {
    use super::phase_table::INITIALIZE_PHASE_ID as TABLE_CONST;

    // 常量逐字
    assert_eq!(TABLE_CONST, "initialize", "phase_table 常量逐字");
    assert_eq!(INITIALIZE_PHASE_ID, "initialize", "write 再导出逐字");

    // 单源同值（再导出零漂移）
    assert_eq!(
        INITIALIZE_PHASE_ID, TABLE_CONST,
        "write::INITIALIZE_PHASE_ID 与 phase_table::INITIALIZE_PHASE_ID 同值"
    );

    // 与两表表头相位 id 相等
    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");
        assert_eq!(
            table.first().expect("表头应在场").id,
            INITIALIZE_PHASE_ID,
            "{workflow_type} 表头相位 id 与常量同值"
        );
    }
}

// ---------------------------------------------------------------------------
// 回溯白名单「可重做自排除」（test-execution-zero-agent-decision AC-1）
// ---------------------------------------------------------------------------

/// `allowed_backtrack_phases` 自排除（正向）：零 agent 步相位（test-execution）
/// 自身不入白名单——决策上下文里不存在「重做本相位」选项；可重做相位（步序列
/// 含 agent 步：implement / test-gen）自含。两表同式（表驱动两表）。「自含 ⟺
/// 可重做」由步序列 `role()` 派生，零相位名硬编码。
#[test]
fn 白名单零agent步相位自排除_可重做相位自含() {
    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");

        let allowed = allowed_backtrack_phases(table, "test-execution");
        assert!(
            !allowed.iter().any(|phase| phase == "test-execution"),
            "{workflow_type} test-execution 白名单不含自身（零 agent 步不可重做）: {allowed:?}"
        );
        assert!(
            allowed.iter().any(|phase| phase == "test-gen"),
            "{workflow_type} test-execution 白名单含前序 test-gen（对照行）"
        );

        // archive：「自含 ⟺ 可重做」由步序列派生（零相位名硬编码）——含 agent 步
        // 则自含、零 agent 步则自排除；其白名单仍含前序 test-execution（零 agent 步
        // 相位可作为目标，只是不可重做自身——自排除只作用于 current_phase）
        let archive = phase_of(table, "archive");
        let archive_redoable = archive.steps.iter().any(|step| step.node.role().is_some());
        let allowed = allowed_backtrack_phases(table, "archive");
        assert_eq!(
            allowed.iter().any(|phase| phase == "archive"),
            archive_redoable,
            "{workflow_type} archive 白名单自含 ⟺ 步序列含 agent 步: {allowed:?}"
        );
        assert!(
            allowed.iter().any(|phase| phase == "test-execution"),
            "{workflow_type} archive 白名单含前序 test-execution（目标可选）: {allowed:?}"
        );

        // 可重做 agent 步相位自含（test-only 无 implement，按其表内相位对照）
        for phase in ["proposal", "test-design", "test-gen"] {
            let allowed = allowed_backtrack_phases(table, phase);
            assert!(
                allowed.iter().any(|id| id == phase),
                "{workflow_type} 相位 {phase} 白名单含自身（agent 步相位可重做）: {allowed:?}"
            );
        }
    }
}

/// 边界：`archive` 零 agent 步形态自排除（白名单自含 ⟺ 可重做，两表同式，3 例
/// 对照）——把真实表内 `archive` 的步序列替换为确定性门禁序列（`Preflight` /
/// `TestExecution` / `Finalize`，`role()` 全 `None`）后 `backtrackable` 仍为真，
/// 自身照旧不入白名单（决策上下文里不存在「重做本相位」选项）；同表 `test-gen`
/// （含 `Executor` 步）自含、`test-execution`（零 agent 步）自排除形成对照。
///
/// 口径说明：判定按步序列 `role()` 派生、不认相位名——真实相位表的 archive 复用
/// `ARCHIVE_STEPS`（含 SpecSync / ResolveConflicts agent 步）故落「可重做 → 自含」
/// 一侧；本用例以两表各自的 archive 表项零 agent 步化锁定「零 agent 步 → 自排除」
/// 一侧的边界，防按相位名硬编码回潮（spec「白名单自含即重做、零 agent 步自排除」
/// 的判定面本身）。
#[test]
fn 白名单archive零agent步自排除边界() {
    // archive 零 agent 步形态：两表同式——真实表项仅替换步序列，`backtrackable`
    // 仍 `true`（自排除不得靠资格位实现，只能由步序列派生）
    static ZERO_AGENT_ARCHIVE_STEPS: &[StepDefinition] = &[
        StepDefinition {
            node: StepNode::Preflight,

            on_fail: None,
        },
        StepDefinition {
            node: StepNode::TestExecution,

            on_fail: None,
        },
        StepDefinition {
            node: StepNode::Finalize,

            on_fail: None,
        },
    ];

    for workflow_type in ["requirement", "test-only"] {
        let table: Vec<PhaseDefinition> = phase_table(workflow_type)
            .expect("相位表应可达")
            .iter()
            .map(|def| {
                if def.id == "archive" {
                    PhaseDefinition {
                        steps: ZERO_AGENT_ARCHIVE_STEPS,
                        ..def.clone()
                    }
                } else {
                    def.clone()
                }
            })
            .collect();

        // 例一：archive（零 agent 步）白名单不含自身
        let allowed = allowed_backtrack_phases(&table, "archive");
        assert!(
            !allowed.iter().any(|phase| phase == "archive"),
            "{workflow_type} archive（零 agent 步）白名单不含自身（不可重做本相位）: {allowed:?}"
        );
        // 例二：可重做相位仍作为回溯目标在列（自排除只作用于 current_phase）
        assert!(
            allowed.iter().any(|phase| phase == "test-gen"),
            "{workflow_type} archive 白名单含前序 test-gen（可重做相位作为目标）: {allowed:?}"
        );
        // 例三：同表 test-execution（零 agent 步）同样不含自身
        assert!(
            !allowed_backtrack_phases(&table, "test-execution")
                .iter()
                .any(|phase| phase == "test-execution"),
            "{workflow_type} test-execution 白名单不含自身（零 agent 步）"
        );

        // 对照：同表 test-gen 含 Executor 步 → 自含（自含 ⟺ 可重做）
        let allowed = allowed_backtrack_phases(&table, "test-gen");
        assert!(
            allowed.iter().any(|phase| phase == "test-gen"),
            "{workflow_type} test-gen 白名单含自身（可重做本相位）: {allowed:?}"
        );
    }
}

/// 可重做相位全枚举（正向，遍历枚举）：agent 步相位在各自表中均含自身——
/// 自含 ⟺ 可重做（自步序列派生，零相位名硬编码）；同式全表全枚举：零 agent 步
/// 相位（test-execution）落自排除侧。
#[test]
fn 白名单可重做相位全枚举自含() {
    let cases: [(&str, &[&str]); 2] = [
        (
            "requirement",
            &[
                "proposal",
                "dev-design",
                "test-design",
                "implement",
                "test-gen",
            ],
        ),
        (
            "test-only",
            &["proposal", "code-analyze", "test-design", "test-gen"],
        ),
    ];
    for (workflow_type, phases) in cases {
        let table = phase_table(workflow_type).expect("相位表应可达");
        for phase in phases {
            let def = phase_of(table, phase);
            let redoable = def.steps.iter().any(|step| step.node.role().is_some());
            assert!(
                redoable,
                "{workflow_type} 相位 {phase} 应为可重做（含 agent 步）"
            );
            let allowed = allowed_backtrack_phases(table, phase);
            assert!(
                allowed.iter().any(|id| id == phase),
                "{workflow_type} 可重做相位 {phase} 白名单自含: {allowed:?}"
            );
        }
    }
    // 全表属性（遍历枚举）：白名单自含 ⟺ 该相位可重做（步序列含 agent 步）——
    // 评估-only 相位（code-review / acceptance）与 archive（含 SpecSync /
    // ResolveConflicts agent 步）同属可重做侧，零 agent 步相位（test-execution）
    // 落自排除侧；判定零相位名硬编码
    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");
        for def in table.iter().skip(1) {
            let redoable = def.steps.iter().any(|step| step.node.role().is_some());
            let allowed = allowed_backtrack_phases(table, def.id);
            assert_eq!(
                allowed.iter().any(|id| id == def.id),
                redoable,
                "{workflow_type} 相位 {} 白名单自含 ⟺ 可重做: {allowed:?}",
                def.id
            );
        }
    }
}

/// 未知 / 非法 `current_phase`（异常，参数化 5 值）：空 Vec 不臆测——不自相位
/// 表推导近似匹配、不做 trim / 大小写折叠。
#[test]
fn 白名单非法current_phase五形态空vec() {
    let table = phase_table("requirement").expect("相位表应可达");
    for illegal in ["不存在的相位", "", &"x".repeat(1200), "🚀\n", " implement "] {
        assert!(
            allowed_backtrack_phases(table, illegal).is_empty(),
            "非法 current_phase {illegal:?} 应得空 Vec 不臆测"
        );
    }
    // 大小写差异不折叠（"Implement" ≠ "implement"）
    assert!(allowed_backtrack_phases(table, "Implement").is_empty());
}

/// 表形态边界（边界，表驱动 3 形态）：空表 → 空 Vec；单元素表（仅 initialize）
/// 任意相位 → 空；`backtrackable = false` 的相位不进任何白名单。
#[test]
fn 白名单表形态边界三态() {
    // 形态一：空表
    assert!(allowed_backtrack_phases(&[], "initialize").is_empty());
    assert!(allowed_backtrack_phases(&[], "implement").is_empty());

    // 形态二：单元素表（仅 initialize）——表头早退
    let single: &[PhaseDefinition] = &[PhaseDefinition {
        id: "initialize",
        description: "表头",
        steps: &[],
        artifact_manifest: &[],
        prerequisites: &[],
        backtrackable: false,
        executor: None,
        evaluator: None,
    }];
    assert!(allowed_backtrack_phases(single, "initialize").is_empty());
    assert!(allowed_backtrack_phases(single, "implement").is_empty());

    // 形态三：backtrackable = false 的相位不进任何白名单（属性承载而非位置）
    let non_backtrackable: &[PhaseDefinition] = &[
        PhaseDefinition {
            id: "initialize",
            description: "表头",
            steps: &[],
            artifact_manifest: &[],
            prerequisites: &[],
            backtrackable: false,
            executor: None,
            evaluator: None,
        },
        PhaseDefinition {
            id: "frozen",
            description: "不可回溯相位",
            steps: &[],
            artifact_manifest: &[],
            prerequisites: &[],
            backtrackable: false,
            executor: None,
            evaluator: None,
        },
        PhaseDefinition {
            id: "tail",
            description: "表尾（含 agent 步 → 可重做）",
            steps: &[StepDefinition {
                node: StepNode::Executor,

                on_fail: None,
            }],
            artifact_manifest: &[],
            prerequisites: &[],
            backtrackable: true,
            executor: None,
            evaluator: None,
        },
    ];
    assert!(
        !allowed_backtrack_phases(non_backtrackable, "tail")
            .iter()
            .any(|phase| phase == "frozen"),
        "backtrackable=false 相位不进白名单"
    );
    assert_eq!(
        allowed_backtrack_phases(non_backtrackable, "tail"),
        vec!["tail".to_owned()],
        "可重做且 == 自身项留存（frozen / initialize 被过滤）"
    );

    // 零 agent 步的 current_phase 自排除（表内最后一格只余自身时 → 空 Vec）
    let tool_only: &[PhaseDefinition] = &[
        PhaseDefinition {
            id: "initialize",
            description: "表头",
            steps: &[],
            artifact_manifest: &[],
            prerequisites: &[],
            backtrackable: false,
            executor: None,
            evaluator: None,
        },
        PhaseDefinition {
            id: "gate-only",
            description: "零 agent 步相位",
            steps: &[StepDefinition {
                node: StepNode::TestExecution,

                on_fail: Some(OnFail::Escalate),
            }],
            artifact_manifest: &[],
            prerequisites: &[],
            backtrackable: true,
            executor: None,
            evaluator: None,
        },
    ];
    assert!(
        allowed_backtrack_phases(tool_only, "gate-only").is_empty(),
        "零 agent 步 current_phase 自排除后无剩余项"
    );
}

/// `TEST_EXECUTION_STEPS` 两步声明（正向，表驱动两步）：TestExecution /
/// MutationTest 两步 `on_fail == Some(OnFail::Escalate)`（首败升格交决策的声明面
/// 单点，零会话修复；开相 / 落账已退场故不再有 `None` 的辅助步项）。
#[test]
fn test_execution步序列两步on_fail声明() {
    let table = phase_table("requirement").expect("相位表应可达");
    let def = phase_of(table, "test-execution");
    let steps: Vec<(StepNode, Option<OnFail>)> = def
        .steps
        .iter()
        .map(|step| (step.node, step.on_fail))
        .collect();
    assert_eq!(
        steps,
        vec![
            (StepNode::TestExecution, Some(OnFail::Escalate)),
            (StepNode::MutationTest, Some(OnFail::Escalate)),
        ],
        "test-execution 两步序与 on_fail 声明"
    );
}

/// `Escalate` 归属守卫（正向，遍历枚举全表所有步）：`Escalate` 仅允许出现在
/// test-execution 相位的 TestExecution / MutationTest 步——四个执行体只按
/// `on_fail` 分派，误声明会静默失效（断言即守卫）。
#[test]
fn escalate归属守卫全表遍历() {
    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");
        for def in table {
            for step in def.steps {
                if step.on_fail == Some(OnFail::Escalate) {
                    assert_eq!(
                        def.id, "test-execution",
                        "{workflow_type} Escalate 仅允许 test-execution 相位，实际相位 {}",
                        def.id
                    );
                    assert!(
                        matches!(step.node, StepNode::TestExecution | StepNode::MutationTest),
                        "{workflow_type} Escalate 仅允许 TestExecution / MutationTest 步，实际 {:?}",
                        step.node
                    );
                }
            }
        }
    }
}

/// `on_fail` 回归锚（AC-9，边界，表驱动 4 组）：initialize 三检查步仍
/// `Terminal`；implement / test-gen 的 StaticCheck 仍 `FeedbackLoop { 5 }`；
/// archive 9 步全 `None`（零 `Escalate` / 零 `FeedbackLoop`）；`FEEDBACK_LOOP_LIMIT
/// == 5`。
#[test]
fn on_fail回归锚_ac10() {
    use super::phase_table::FEEDBACK_LOOP_LIMIT;

    let table = phase_table("requirement").expect("相位表应可达");

    // 组一：initialize 基线三检查步仍 Terminal
    let initialize = phase_of(table, "initialize");
    for node in [
        StepNode::StaticCheck,
        StepNode::ArchiCheck,
        StepNode::TestExecution,
    ] {
        let step = initialize
            .steps
            .iter()
            .find(|step| step.node == node)
            .unwrap_or_else(|| panic!("initialize 应有 {node:?} 步"));
        assert_eq!(
            step.on_fail,
            Some(OnFail::Terminal),
            "initialize {node:?} 仍 Terminal（基线绿门失败即停）"
        );
    }

    // 组二 / 组三：implement / test-gen 的 static-check 反馈边仍 5 次循环
    for phase in ["implement", "test-gen"] {
        let def = phase_of(table, phase);
        let step = def
            .steps
            .iter()
            .find(|step| step.node == StepNode::StaticCheck)
            .unwrap_or_else(|| panic!("{phase} 应有 StaticCheck 步"));
        assert_eq!(
            step.on_fail,
            Some(OnFail::FeedbackLoop {
                limit: FEEDBACK_LOOP_LIMIT
            }),
            "{phase} static-check 反馈边上限 5 不变"
        );
    }

    // 组四：archive 9 步 on_fail 全 None
    let archive = phase_of(table, "archive");
    assert_eq!(archive.steps.len(), 9, "archive 9 步");
    for step in archive.steps {
        assert_eq!(
            step.on_fail, None,
            "archive 步 {:?} 零升格 / 零反馈声明",
            step.node
        );
    }

    assert_eq!(FEEDBACK_LOOP_LIMIT, 5, "反馈循环常量锚定 5");
}

/// `Terminal` 白名单守卫（异常，全表遍历）：`Some(OnFail::Terminal)` 只允许落在
/// initialize 表头的三检查步（`StaticCheck` / `ArchiCheck` / `TestExecution`）——
/// 其它相位任一步携 `Terminal` 即红；agent 步零 `Terminal`、零 `Escalate`（终端
/// 停 / 升格截断都依赖步序，agent 步误声明会静默吞掉相位评估链）。
#[test]
fn terminal白名单守卫全表遍历() {
    const TERMINAL_ALLOWED: [StepNode; 3] = [
        StepNode::StaticCheck,
        StepNode::ArchiCheck,
        StepNode::TestExecution,
    ];

    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");
        for def in table {
            for step in def.steps {
                if step.on_fail == Some(OnFail::Terminal) {
                    assert_eq!(
                        def.id, "initialize",
                        "{workflow_type} Terminal 仅允许 initialize 相位，实际相位 {}",
                        def.id
                    );
                    assert!(
                        TERMINAL_ALLOWED.contains(&step.node),
                        "{workflow_type} Terminal 仅允许三检查步，实际 {:?}",
                        step.node
                    );
                }
                if step.node.role().is_some() {
                    assert_ne!(
                        step.on_fail,
                        Some(OnFail::Terminal),
                        "{workflow_type} agent 步 {:?} 不得携 Terminal",
                        step.node
                    );
                    assert_ne!(
                        step.on_fail,
                        Some(OnFail::Escalate),
                        "{workflow_type} agent 步 {:?} 不得携 Escalate",
                        step.node
                    );
                }
            }
        }
    }
}

/// `archi_check` 反馈上限与 static-check 互不占用（正向 / 异常并列）：implement 的
/// `ArchiCheck` 仍 `FeedbackLoop { limit: ARCHI_FEEDBACK_LIMIT }` 且该常量为 3（与
/// `FEEDBACK_LOOP_LIMIT == 5` 可辨）；三档非法上限（0 / 5 / `u32::MAX`）一律不等于
/// 实际声明（零上限反馈无意义、5 与 static 混档、`u32::MAX` 永不升格）。
#[test]
fn archi_check反馈上限与static互不占用() {
    use super::phase_table::{ARCHI_FEEDBACK_LIMIT, FEEDBACK_LOOP_LIMIT};

    let table = phase_table("requirement").expect("相位表应可达");
    let implement = phase_of(table, "implement");
    let archi = implement
        .steps
        .iter()
        .find(|step| step.node == StepNode::ArchiCheck)
        .expect("implement 应有 ArchiCheck 步");

    assert_eq!(ARCHI_FEEDBACK_LIMIT, 3, "架构反馈上限锚定 3");
    assert_eq!(FEEDBACK_LOOP_LIMIT, 5, "static 反馈上限锚定 5");
    assert_ne!(
        ARCHI_FEEDBACK_LIMIT, FEEDBACK_LOOP_LIMIT,
        "两档上限互不占用（同一 limit 值即判据互串）"
    );
    assert_eq!(
        archi.on_fail,
        Some(OnFail::FeedbackLoop {
            limit: ARCHI_FEEDBACK_LIMIT
        }),
        "implement archi-check 反馈边上限 = ARCHI_FEEDBACK_LIMIT"
    );

    for illegal in [0u32, ARCHI_FEEDBACK_LIMIT + 2, u32::MAX] {
        assert_ne!(
            archi.on_fail,
            Some(OnFail::FeedbackLoop { limit: illegal }),
            "archi-check 上限不得为 {illegal}"
        );
    }
}

/// initialize 之外的 `ArchiCheck` 恒非 `Terminal`（边界，反向断言）：全表遍历
/// `phase_id != "initialize"` 的 archi 步，期望值恒 `FeedbackLoop { 3 }`——防把
/// `Terminal` 白名单放松成全相位。
#[test]
fn initialize外archi_check恒反馈边() {
    for workflow_type in ["requirement", "test-only"] {
        let table = phase_table(workflow_type).expect("相位表应可达");
        for def in table.iter().filter(|def| def.id != "initialize") {
            for step in def
                .steps
                .iter()
                .filter(|step| step.node == StepNode::ArchiCheck)
            {
                assert_eq!(
                    step.on_fail,
                    expected_on_fail(def.id, step.node),
                    "{workflow_type} 相位 {} 的 archi 步期望值",
                    def.id
                );
                assert_ne!(
                    step.on_fail,
                    Some(OnFail::Terminal),
                    "{workflow_type} 相位 {} 的 archi 步不得为 Terminal（终端停只属 initialize）",
                    def.id
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// archi 章节：7 份矩阵命中 md 的工具引用纪律（逐文件扫描）
// ---------------------------------------------------------------------------

/// prompts 目录（`include_str!` 的源目录；`*_test.rs` 不受路径字面量禁令约束）。
fn prompts_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("prompts")
}

/// 读一份 prompt md（缺失即红——装配面 `include_str!` 的编译期守卫之外的人工锚）。
fn prompt_text(name: &str) -> String {
    let path = prompts_dir().join(format!("{name}.md"));
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("读取 prompt {} 失败: {error}", path.display()))
}

/// 14 份 prompt md 的文件名（去扩展名，字典序）。
fn prompt_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(prompts_dir())
        .expect("读取 prompts 目录失败")
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "md"))
        .map(|entry| {
            entry
                .path()
                .file_stem()
                .expect("文件名")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// 旧立场的禁止短语（按片段拼接：产品源码面对三个整串零字面命中——AC-12a 的
/// 测试夹具面；断言语义不变，禁的是「字面持有」而非「判据」）。
fn stale_stances() -> Vec<String> {
    vec![
        ["无专用", "写工具"].concat(),
        ["不设专用", "写工具"].concat(),
        ["MUST NOT 存在", "专用写"].concat(),
    ]
}

/// 矩阵命中面（8 份 md × 八维勾选：`archi_detail` / `archi_search` / `archi_resolve` /
/// `archi_trace` / `archi_check` / `archi_contract` / `archi_element` / `archi_relation`——
/// 矩阵单源逐文件对拍）。`acceptance-evaluator` 重写后不点名任何 archi 工具（矩阵行仍由
/// 注入矩阵下发，prompt 侧不承诺；其只读规则行只禁写架构模型）。`proposal-planner` 零
/// `archi_trace` / `archi_contract`（影响面分析与契约起草不属该相位）；两 evaluator 与
/// `test-design-planner` 取三只只读（`trace` 不跟铺：多跳分析属职责蔓延）；
/// `code-analyze-planner` 是 test-only 的契约作者，八维全开。
const ARCHI_PROMPT_MATRIX: [(&str, [bool; 8]); 8] = [
    (
        "proposal-planner",
        [true, true, true, false, true, false, true, true],
    ),
    (
        "dev-design-planner",
        [true, true, true, true, true, true, true, true],
    ),
    (
        "code-analyze-planner",
        [true, true, true, true, true, true, true, true],
    ),
    (
        "dev-design-evaluator",
        [true, true, true, false, false, false, false, false],
    ),
    (
        "code-analyze-evaluator",
        [true, true, true, false, false, false, false, false],
    ),
    (
        "test-design-planner",
        [true, true, true, false, false, false, false, false],
    ),
    (
        "implementation-generator",
        [true, false, true, false, true, false, false, false],
    ),
    (
        "code-review-evaluator",
        [true, false, true, false, false, false, false, false],
    ),
];

/// 八维工具名（序即矩阵列序）。
const ARCHI_TOOLS: [&str; 8] = [
    "archi_detail",
    "archi_search",
    "archi_resolve",
    "archi_trace",
    "archi_check",
    "archi_contract",
    "archi_element",
    "archi_relation",
];

/// 已下线 / 已改名的 archi 工具名（按片段拼接：产品源码面对每个整串零字面命中；
/// 断言语义不变，禁的是「字面持有」而非「判据」）。
fn retired_archi_tools() -> Vec<String> {
    ["module", "api", "drift", "scaffold", "generate"]
        .into_iter()
        .map(|tail| ["archi_", tail].concat())
        .collect()
}

/// 正向（8 行 × 8 列）：8 份命中 md 逐文件含其勾选工具名、且不含未勾选工具名。
#[test]
fn archi工具引用与注入矩阵逐文件一致() {
    for (name, bits) in ARCHI_PROMPT_MATRIX {
        let text = prompt_text(name);
        for (tool, expected) in ARCHI_TOOLS.iter().zip(bits) {
            assert_eq!(
                text.contains(tool),
                expected,
                "{name} 的 {tool} 勾选状态应一致"
            );
        }
    }
}

/// 正向（AC-16 / D21）：`implementation-generator` 的只读工具行含 `archi_check`（判定），
/// 并说明「改完代码自查未声明依赖与生成物三类差异」；同句含 `archi_detail`（定位）与
/// `archi_resolve`（坐标），不含未下发的 `archi_search` / `archi_contract`。
#[test]
fn implementation_generator含archi_check自检句() {
    let text = prompt_text("implementation-generator");
    assert!(text.contains("archi_check"), "只读工具行含 archi_check");
    assert!(
        text.contains("生成物新鲜度") || text.contains("生成物"),
        "说明自查生成物新鲜度：{text}"
    );
    assert!(
        text.contains("未声明依赖"),
        "说明自查未声明依赖（判定的第二轴）"
    );
    assert!(text.contains("archi_detail"), "既有 archi_detail 仍在");
    assert!(text.contains("archi_resolve"), "坐标原语与 detail 配对下发");
    assert!(!text.contains("archi_search"), "不含未下发的 archi_search");
    assert!(
        !text.contains("archi_contract"),
        "契约产物工具不下发（生成物只经 check 的 artifacts 指路）"
    );
    assert!(
        text.contains("MUST NOT 手改"),
        "含生成物禁手改硬线（本相位口径不带「生成物」后缀，硬线仍在）"
    );
}

/// 异常（AC-16 / spec「其余相位 prompt 零 diff」）：未命中 `archi_contract` 的 md 逐份零
/// 该工具名；矩阵 `contract` 维度恰两份为真（两份契约作者相位）。
#[test]
fn 其余md零archi_contract() {
    for name in prompt_names() {
        if name == "dev-design-planner" || name == "code-analyze-planner" {
            continue;
        }
        let text = prompt_text(&name);
        assert!(
            !text.contains("archi_contract"),
            "{name} 不应出现 archi_contract"
        );
    }
    let contract_rows: Vec<&str> = ARCHI_PROMPT_MATRIX
        .iter()
        .filter(|(_, bits)| bits[5])
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(
        contract_rows,
        vec!["dev-design-planner", "code-analyze-planner"],
        "矩阵 contract 维度两份命中（起草与落盘不被档位切开，只有契约作者需要）"
    );
}

/// 正向（回归）：命中 md 只给工具名与「何时用」（发现 / 定位 / 坐标 / 拓扑 / 判定 /
/// 契约产物 / 元素写 / 关系写）；MUST NOT 复述工具响应字段或参数结构（形态归工具定义
/// 与返回值，prompt 不重复披露）。`assets.interface` 是唯一例外——它是 C11 的判读依据，
/// 只由 `code-review-evaluator` 引用。
#[test]
fn archi工具表述只给用法不复述响应字段() {
    for (name, _) in ARCHI_PROMPT_MATRIX {
        let text = prompt_text(name);
        assert!(
            text.contains("（发现") || text.contains("（定位"),
            "{name} 应说明何时用该工具（发现 / 定位语义标注）"
        );
        for repeated in [
            "modelFile",
            "modelLine",
            "contractPath",
            "schemaPath",
            "generatedPath",
            "x-function",
            "$defs",
            "$ref",
            "薄条目",
        ] {
            assert!(
                !text.contains(repeated),
                "{name} 不复述工具响应字段 `{repeated}`"
            );
        }
        assert_eq!(
            text.contains("assets.interface"),
            name == "code-review-evaluator",
            "{name} 的 `assets.interface` 引用位（仅评审相位按 C11 判读）"
        );
    }
}

/// 异常：其余 6 份 md 零 `archi` 字样（不许诺未下发工具面）。
#[test]
fn 非命中md零archi字样() {
    let non_matching = [
        "proposal-evaluator",
        "test-design-evaluator",
        "implementation-evaluator",
        "test-gen-generator",
        "test-gen-evaluator",
        "acceptance-evaluator",
    ];
    for name in non_matching {
        let text = prompt_text(name);
        assert!(
            !text.contains("archi"),
            "{name} 不应出现 archi 字样（未下发该工具面）"
        );
    }
}

/// 正向：八工具名的并集恰为 8 份命中文件；已下线 / 已改名的旧名与矩阵之外的编造名零命中。
#[test]
fn 三工具名并集与矩阵一致() {
    let hit: Vec<String> = prompt_names()
        .into_iter()
        .filter(|name| {
            let text = prompt_text(name);
            ARCHI_TOOLS.iter().any(|tool| text.contains(tool))
        })
        .collect();
    let mut expected: Vec<String> = ARCHI_PROMPT_MATRIX
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .collect();
    expected.sort();
    assert_eq!(hit, expected, "命中面恰为矩阵八份（无遗漏 / 无越权）");

    // 越权扫描：`archi_` 系列只出现矩阵内的八名（旧名与编造名一律零命中）
    let mut candidates: Vec<String> = retired_archi_tools();
    candidates.extend(
        [
            "write",
            "set_gate",
            "graph",
            "read_doc",
            "api_write",
            "digest",
        ]
        .into_iter()
        .map(|tail| ["archi_", tail].concat()),
    );
    for name in prompt_names() {
        let text = prompt_text(&name);
        for candidate in &candidates {
            assert!(
                !text.contains(candidate),
                "{name} 不应出现矩阵外的 archi 工具名 {candidate}"
            );
        }
    }
}

/// 异常：7 份命中 md 不含架构域路径字面量、不含「用专用工具写模型」指令（路径
/// 知识归工具返回值）。
#[test]
fn 命中md零路径模板() {
    for (name, _) in ARCHI_PROMPT_MATRIX {
        let text = prompt_text(name);
        assert!(
            !text.contains(".dev-team/architecture"),
            "{name} 不应含架构域路径字面量"
        );
        assert!(
            !text.contains("architecture/graph/model"),
            "{name} 不应含模型目录路径模板"
        );
        assert!(
            !text.contains("archi_write") && !text.contains("写入模型"),
            "{name} 不应指示用专用工具写模型"
        );
    }
}

/// 边界：14 份 md 模板槽位仅 `{{change}}` / 零 `__MCP:*` 片段（既有扫描随动），
/// 且逐份经 Tera 以样例 change 名渲染成功、零占位残留（`build_phase_response`
/// 渲染路径不 panic 的前置守卫）。
#[test]
fn 十四份md模板槽位仅change与零mcp() {
    let names = prompt_names();
    assert_eq!(names.len(), 14, "prompt md 恰 14 份");
    for name in names {
        let text = prompt_text(&name);
        for placeholder in [
            "<change>",
            "<phase>",
            "{%",
            "{#",
            "__INCLUDE:",
            "__MODEL_",
            "__DEV_TEAM_ROOT__",
            "__MCP:",
        ] {
            assert!(
                !text.contains(placeholder),
                "{name} 不应含占位片段 {placeholder}"
            );
        }
        assert!(
            text.contains("{{change}}"),
            "{name} 至少一处 {{{{change}}}} 模板槽位"
        );
        let stripped = text.replace("{{change}}", "");
        assert!(
            !stripped.contains("{{") && !stripped.contains("}}"),
            "{name} 模板槽位仅允许 {{{{change}}}}"
        );

        let mut context = tera::Context::new();
        context.insert("change", "demo-change");
        let rendered = tera::Tera::one_off(&text, &context, false)
            .unwrap_or_else(|error| panic!("{name} 模板渲染失败: {error}"));
        assert!(
            !rendered.contains("{{") && !rendered.contains("}}"),
            "{name} 渲染后零占位残留"
        );
        assert!(
            rendered.contains("demo-change"),
            "{name} 渲染后 change 名在场"
        );
        assert!(!text.trim().is_empty(), "{name} 静态非空");
    }
}

/// 回归：装配面逐字不变——14 条 `include_str!` 常量与盘面 md **逐字一致**
/// （工具名属 prompt 正文的既定事实，工具**清单 / schema** 仍不落 prompt：真源为
/// infra 挂载清单注入）。
#[test]
fn 装配面include_str逐字不变且工具面不落prompt() {
    let mut table_prompts: Vec<&'static str> = Vec::new();
    let table = phase_table("requirement").expect("requirement 应返回 Some");
    for phase in table {
        for agent in [&phase.executor, &phase.evaluator].into_iter().flatten() {
            let PhaseAgentSpec { prompt, .. } = agent;
            assert!(!prompt.trim().is_empty(), "{} 的 prompt 非空", phase.id);
            assert!(
                !prompt.contains("\"type\": \"object\"") && !prompt.contains("\"required\": ["),
                "{} 的 prompt 不承载工具 schema（清单真源在 infra 挂载清单）",
                phase.id
            );
            table_prompts.push(prompt);
        }
    }
    // requirement 表 agent 槽位 = 5 执行 + 7 评估 = 12（initialize /
    // test-execution / archive 为确定性相位、零 agent；code-analyze 两 prompt
    // 属 test-only 表与代码分析步骤，不在本表 agent 面）
    assert_eq!(
        table_prompts.len(),
        12,
        "requirement 表 12 条 agent 装配常量（5 执行 + 7 评估）"
    );
    let unique: std::collections::BTreeSet<&str> = table_prompts.iter().copied().collect();
    assert_eq!(
        unique.len(),
        table_prompts.len(),
        "各相位独立装配（无重复 include_str! 引用）"
    );

    // 逐字不变：每条装配常量都能在盘面 md 中逐字命中（`include_str!` 未漂移）
    let disk: Vec<String> = prompt_names()
        .iter()
        .map(|name| prompt_text(name))
        .collect();
    for prompt in table_prompts {
        assert!(
            disk.iter().any(|text| text == prompt),
            "装配常量与盘面 md 逐字一致（14 条 include_str! 零漂移）"
        );
    }
}

// ---------------------------------------------------------------------------
// 8 份 evaluator 语料的解析器双层守卫 + 输出面改写（agent-finalize-tool
// AC-11 / AC-12）：语料自 `phase_table()` 的 `include_str!` 内嵌文本取得，
// 零 `fs::read`（单源口径——盘面布局不参与判据）。
// ---------------------------------------------------------------------------

/// 两表去重后的 evaluator prompt（proposal / test-design / test-gen 两表共用同一
/// `include_str!` 常量，按文本去重后恰 8 份）。
fn evaluator_prompts() -> Vec<&'static str> {
    let mut prompts: Vec<&'static str> = Vec::new();
    for table_key in ["requirement", "test-only"] {
        let table = phase_table(table_key).expect("相位表键合法");
        for definition in table {
            if let Some(spec) = &definition.evaluator {
                if !prompts.contains(&spec.prompt) {
                    prompts.push(spec.prompt);
                }
            }
        }
    }
    prompts
}

/// 两表去重后的 executor prompt（6 份 planner / generator）。
fn executor_prompts() -> Vec<&'static str> {
    let mut prompts: Vec<&'static str> = Vec::new();
    for table_key in ["requirement", "test-only"] {
        let table = phase_table(table_key).expect("相位表键合法");
        for definition in table {
            if let Some(spec) = &definition.executor {
                if !prompts.contains(&spec.prompt) {
                    prompts.push(spec.prompt);
                }
            }
        }
    }
    prompts
}

/// 按相位 id 取 evaluator prompt（逐份断言用）。
fn evaluator_prompt_of(phase: &str) -> &'static str {
    for table_key in ["requirement", "test-only"] {
        let table = phase_table(table_key).expect("相位表键合法");
        if let Some(definition) = table.iter().find(|definition| definition.id == phase) {
            return definition
                .evaluator
                .as_ref()
                .map(|spec| spec.prompt)
                .unwrap_or_else(|| panic!("相位 {phase} 应有 evaluator prompt"));
        }
    }
    panic!("相位 {phase} 在两表中缺席");
}

#[test]
fn evaluator语料取得面恰八份且非空() {
    let requirement = phase_table("requirement").expect("requirement 表");
    let evaluator_count = requirement
        .iter()
        .filter(|definition| definition.evaluator.is_some())
        .count();
    assert_eq!(evaluator_count, 7, "requirement 表 evaluator 恰 7 份");

    let test_only = phase_table("test-only").expect("test-only 表");
    for terminal in ["test-execution", "archive"] {
        let definition = test_only
            .iter()
            .find(|definition| definition.id == terminal)
            .unwrap_or_else(|| panic!("test-only 表应含 {terminal}"));
        assert!(
            definition.evaluator.is_none(),
            "{terminal} 相位 evaluator 恒 None（确定性相位）"
        );
    }
    let code_analyze = test_only
        .iter()
        .find(|definition| definition.id == "code-analyze")
        .expect("code-analyze 在 test-only 表内");
    assert!(
        code_analyze.evaluator.is_some(),
        "code-analyze 是 requirement 表缺席的那一份 evaluator"
    );

    let prompts = evaluator_prompts();
    assert_eq!(prompts.len(), 8, "两表去重后恰 8 份不同文本");
    for prompt in prompts {
        assert!(!prompt.is_empty(), "逐份 prompt 非空");
    }
}

#[test]
fn evaluator语料逐份项数与id序列守卫() {
    // (相位 id, 期望项数, 期望 ID 序列)
    let cases: [(&str, usize, &[&str]); 8] = [
        (
            "proposal",
            11,
            &[
                "R1", "R2", "R3", "R4", "R5", "R6", "R7", "R8", "R9", "R10", "R11",
            ],
        ),
        (
            "dev-design",
            10,
            &["D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8", "D9", "D10"],
        ),
        (
            "test-design",
            14,
            &[
                "T1", "T2", "T3", "T4", "T5", "T6", "T7", "T8", "T9", "T10", "T11", "T12", "T13",
                "T14",
            ],
        ),
        ("implement", 7, &["I1", "I2", "I3", "I4", "I5", "I6", "I7"]),
        (
            "test-gen",
            9,
            &["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8", "G9"],
        ),
        (
            "code-review",
            11,
            &[
                "C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9", "C10", "C11",
            ],
        ),
        (
            "code-analyze",
            9,
            &[
                "CA1", "CA2", "CA3", "CA4", "CA5", "CA6", "CA7", "CA8", "CA9",
            ],
        ),
        ("acceptance", 2, &["A1", "A2"]),
    ];

    let mut total = 0;
    for (phase, expected_len, expected_ids) in cases {
        let prompt = evaluator_prompt_of(phase);
        let entries = crate::model::checklist_entries(prompt);
        assert_eq!(
            entries.len(),
            expected_len,
            "相位 {phase} 静态清单项数（表结构被改坏即刻红）"
        );
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.id.as_str())
                .collect::<Vec<_>>(),
            expected_ids,
            "相位 {phase} ID 序列逐值且有序"
        );
        total += entries.len();
    }
    assert_eq!(
        total, 73,
        "8 份合计 73 项（test-design 随 T12 / T13 / T14 由 11 增到 14；test-gen 随 G9 由 8 增到 9）"
    );
}

#[test]
fn evaluator语料段落集合等于全文边界集合() {
    for prompt in evaluator_prompts() {
        let section_ids: std::collections::BTreeSet<String> =
            crate::model::checklist_entries(prompt)
                .into_iter()
                .map(|entry| entry.id)
                .collect();
        // 全文行首 `| <ID> |` 形态扫描（与解析器同形态，去掉段落边界约束）
        let whole_ids: std::collections::BTreeSet<String> = prompt
            .lines()
            .filter_map(|line| {
                let rest = line.strip_prefix("| ")?;
                let letters: String = rest.chars().take_while(char::is_ascii_uppercase).collect();
                if letters.is_empty() {
                    return None;
                }
                let after = &rest[letters.len()..];
                let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
                if digits.is_empty() || !after[digits.len()..].starts_with(" |") {
                    return None;
                }
                Some(format!("{letters}{digits}"))
            })
            .collect();
        assert_eq!(
            section_ids, whole_ids,
            "段落内 ID 集合 == 全文边界 ID 集合（无多无少）"
        );
        // 连字符子项在两集合中均零命中
        for sub_item in ["T8-U1", "T8-G1", "T8-U2"] {
            assert!(
                !section_ids.contains(sub_item) && !whole_ids.contains(sub_item),
                "连字符子项 {sub_item} 两集合均零命中"
            );
        }
    }
}

#[test]
fn evaluator语料静态清单表结构三断言() {
    for prompt in evaluator_prompts() {
        let headings = prompt
            .lines()
            .filter(|line| line.trim_end() == "## Check List")
            .count();
        assert_eq!(headings, 1, "`## Check List` 段标题在场恰 1 行");
        assert!(
            prompt.contains("| ID | 检查项 | 判断依据 |"),
            "三列表头逐字在场"
        );
        for entry in crate::model::checklist_entries(prompt) {
            assert!(
                !entry.item.trim().is_empty(),
                "ID {} 的第二列非空",
                entry.id
            );
        }
    }
}

/// 输出面（正向 / 异常）：8 份 evaluator 语料各含一行 `finish_step` 收口指引
/// （措辞逐角色自持：既有「工具收口」句与改写后的「工具上传 Check List」句并存），
/// 旧「最终消息输出 checklist JSON」零命中。
#[test]
fn evaluator语料输出面经finish_step且旧串零命中() {
    const OLD_SENTENCE: &str = "最终消息输出一个 checklist JSON";
    let prompts = evaluator_prompts();

    for prompt in &prompts {
        assert_eq!(
            prompt.matches("finish_step").count(),
            1,
            "finish_step 收口指引恰一处"
        );
        let line = prompt
            .lines()
            .find(|line| line.contains("finish_step"))
            .expect("收口指引成行");
        assert!(
            line.contains("收口") || line.contains("上传"),
            "收口指引应表达 finish_step 的收口 / 上传语义: {line}"
        );
        assert!(!prompt.contains(OLD_SENTENCE), "旧串零命中（改写彻底）");
    }
}

#[test]
fn executor语料零finish_step字样与零静态清单段() {
    let prompts = executor_prompts();
    assert_eq!(prompts.len(), 6, "6 份 planner / generator");
    for prompt in prompts {
        assert!(
            !prompt.contains("finish_step"),
            "executor 语料零 finish_step 字样（不设收口工具）"
        );
        assert!(
            !prompt.contains("## Check List"),
            "executor 语料零静态清单段（不设 ID 契约面）"
        );
    }
}

// ---------------------------------------------------------------------------
// 辅助步退场守卫（slim-flow-aux-steps / AC-1 / AC-7）：步数逐表 / 两表零声明 /
// doc 注释口径串源自证
// ---------------------------------------------------------------------------

/// 读 `phase_table.rs` 产品源原文（doc 注释口径判据的读面；`env!` 与既有
/// `prompt_text` 装置同式——读产品文件而非替身）。
fn phase_table_source() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("write")
        .join("phase_table.rs");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("读取 {} 失败: {error}", path.display()))
}

/// 步数逐表（正向 / AC-1）：requirement 表 10 相位步数 = `[4,2,3,2,4,3,2,1,1,9]`
/// （合计 31）；test-only 表 7 相位 = `[4,2,4,2,3,2,9]`（合计 26）；两表
/// initialize 共用同一 static（四步）。
#[test]
fn 辅助步退场_两表步数逐项收敛() {
    const REQUIREMENT_STEP_COUNTS: [usize; 10] = [4, 2, 3, 2, 4, 3, 2, 1, 1, 9];
    const TEST_ONLY_STEP_COUNTS: [usize; 7] = [4, 2, 4, 2, 3, 2, 9];

    let requirement = phase_table("requirement").expect("requirement 应返回 Some");
    let test_only = phase_table("test-only").expect("test-only 应返回 Some");

    let requirement_counts: Vec<usize> = requirement.iter().map(|def| def.steps.len()).collect();
    assert_eq!(
        requirement_counts, REQUIREMENT_STEP_COUNTS,
        "requirement 表步数逐相位（相位序 initialize…archive）"
    );
    assert_eq!(
        requirement_counts.iter().sum::<usize>(),
        31,
        "requirement 表步数合计 31（30 + dev-design 的契约生成一步）"
    );

    let test_only_counts: Vec<usize> = test_only.iter().map(|def| def.steps.len()).collect();
    assert_eq!(
        test_only_counts, TEST_ONLY_STEP_COUNTS,
        "test-only 表步数逐相位"
    );
    assert_eq!(
        test_only_counts.iter().sum::<usize>(),
        26,
        "test-only 表步数合计 26（23 + initialize 的 archi 基线检查一步 + code-analyze 的契约生成与架构检查两步）"
    );

    // initialize 两表共用同一 static（4 步）：指针等值即证
    let lhs = phase_of(requirement, "initialize");
    let rhs = phase_of(test_only, "initialize");
    assert!(
        std::ptr::eq(lhs.steps.as_ptr(), rhs.steps.as_ptr()),
        "两表 initialize 共用同一 static（4 步）"
    );
    assert_eq!(lhs.steps.len(), 4);
}

/// doc 注释步序串在场（正向 / AC-1 第二判据面）：`INITIALIZE_STEPS` 注释含
/// 「开相与相位收口不在 `steps` 内（`enter_phase` / `settle_phase` 承载…）」、
/// `ARCHIVE_STEPS` 注释含九步与开相 / 落账移出、`TEST_EXECUTION_STEPS` 注释含
/// `TestExecution → MutationTest`；`ARCHI_FEEDBACK_LIMIT` 注释仍含「与
/// static-check 的 5 次互不占用」。
#[test]
fn doc注释步序口径串在场() {
    let source = phase_table_source();

    assert!(
        source.contains("开相与相位收口不在 `steps` 内")
            && source.contains("`enter_phase` / `settle_phase`"),
        "initialize 步序 doc 注明开相 / 收口由相位机固定动作承载"
    );
    assert!(
        source.contains("archive 相位步序列（9 步"),
        "ARCHIVE_STEPS doc 标注九步"
    );
    assert!(
        source.contains("开相归 `enter_phase`、落账归 `settle_phase`"),
        "ARCHIVE_STEPS doc 注明开相 / 落账移出 steps"
    );
    assert!(
        source.contains("`TestExecution → MutationTest`"),
        "TEST_EXECUTION_STEPS doc 保留两步序串"
    );
    assert!(
        source.contains("与 static-check 的 5 次互不占用"),
        "ARCHI_FEEDBACK_LIMIT doc 保留互不占用表述"
    );
}

/// doc 注释旧口径零残留（异常 / 源自证）：`PhaseStart →` / `→ PhaseLog` 的步序串
/// 零命中（只允许出现在 `decode-only` 说明句内，本文件零 `decode-only` 段落即
/// 零容忍）、`verdict 的 5 次` 零命中、`十一步` / `五步序` / `四步序` 类旧口径串
/// 零残留。
#[test]
fn doc注释旧步序口径零残留() {
    let source = phase_table_source();

    for stale in [
        "PhaseStart →",
        "→ PhaseLog",
        "verdict 的 5 次",
        "十一步",
        "五步序",
        "四步序",
        "PhaseStart / Clean",
    ] {
        assert!(
            !source.contains(stale),
            "phase_table.rs 注释不得残留旧口径串 {stale:?}"
        );
    }
}

/// doc 注释四步序与新口径在场（正向，AC-10 源自证）：`phase_table.rs` 原文含四步
/// 序串、三检查步 `on_fail=Terminal` 表述、插入理由（代价升序）与「四步两表共享」；
/// 「开相与相位收口不在 `steps` 内」及 `enter_phase` / `settle_phase` 仍在场。
#[test]
fn doc注释四步序与新口径在场() {
    let source = phase_table_source();

    for (needle, label) in [
        (
            "`Clean → StaticCheck → ArchiCheck → TestExecution`",
            "initialize 四步序串",
        ),
        ("三检查步 `on_fail=Terminal`", "三检查步 Terminal 表述"),
        ("代价升序", "插在 static 与 test 之间的理由（代价升序）"),
        ("`INITIALIZE_STEPS` 四步两表共享", "两步表共享的四步口径"),
        ("开相与相位收口不在 `steps` 内", "开相 / 收口归属表述"),
    ] {
        assert!(source.contains(needle), "phase_table.rs 原文应含{label}");
    }
    assert!(
        source.contains("`enter_phase` / `settle_phase`"),
        "开相 / 收口函数仍在场"
    );
}

/// doc 注释旧三节点口径零残留（异常，AC-10 源自证）：三检查步式旧串（三节点
/// 步序 / 两检查步 / `Clean → StaticCheck → TestExecution`）在 `phase_table.rs`
/// 内零命中——新旧口径不得并存。
#[test]
fn doc注释旧三节点口径零残留() {
    let source = phase_table_source();

    for stale in [
        "三步序",
        "两检查步",
        "`Clean → StaticCheck → TestExecution`",
        "`INITIALIZE_STEPS` 三步",
    ] {
        assert!(
            !source.contains(stale),
            "phase_table.rs 注释不得残留旧口径串 {stale:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更：写权相位句 / 锁定侧一句 / 新工具分布（AC-9）
// ---------------------------------------------------------------------------

/// 三块写权相位（`proposal-planner` / `dev-design-planner` / `code-analyze-planner`）：
/// 各含写面句三要素——写面表述为两写工具 + 手改出口、**只为已确定元素落笔**、写完自查。
#[test]
fn 写权相位三处含写面与自查() {
    for name in [
        "proposal-planner",
        "dev-design-planner",
        "code-analyze-planner",
    ] {
        let text = prompt_text(name);
        assert!(
            text.contains("archi_element") && text.contains("archi_relation"),
            "{name} 的写面句应点明两写工具：{text}"
        );
        assert!(
            text.contains("工具表达不了的才手改"),
            "{name} 应给手改出口（工具表达不了的才手改）：{text}"
        );
        for stale in stale_stances() {
            assert!(
                !text.contains(stale.as_str()),
                "{name} 零旧立场句 `{stale}`：{text}"
            );
        }
        assert!(
            text.contains("只为已确定的元素"),
            "{name} 应含「只为已确定元素落笔」：{text}"
        );
        assert!(text.contains("写完"), "{name} 应含写完自查句：{text}");
        assert!(
            text.contains("架构模型可写") || text.contains("架构写面 ="),
            "{name} 应显式声明写面（与锁定侧措辞区分）：{text}"
        );
    }
}

/// 锁定侧 11 份（14 份去掉三块写权相位）：写入约束按产物风险分档——8 份
/// evaluator 各含只读声明（「只读评估：不得修改 …」或只读规则行「MUST NOT
/// 修改源码、变更文档、配置、架构模型」）；产出代码 / 测试的生成相位
/// （`implementation-generator` / `test-gen-generator`）另含「架构模型已锁」句。
/// 设计相位（proposal / code-analyze / test-design）的修改范围已由产物清单
/// 明确，锁定句若在场只述禁令（不携带任何相位落地指路）、零 ASCII `archi`、
/// 不指示路由 / 落账工具调用。
#[test]
fn 锁定侧十一份写入约束按产物分档() {
    let write_phases = [
        "proposal-planner",
        "dev-design-planner",
        "code-analyze-planner",
    ];
    for name in ["implementation-generator", "test-gen-generator"] {
        let text = prompt_text(name);
        assert!(
            text.lines().any(|line| line.contains("架构模型已锁")),
            "{name} 应含「架构模型已锁」句"
        );
    }
    let mut locked = 0;
    for name in prompt_names() {
        if write_phases.contains(&name.as_str()) {
            continue;
        }
        locked += 1;
        let text = prompt_text(&name);
        assert!(
            !text.contains("架构模型可写"),
            "{name} 在锁定侧，MUST NOT 声明可写"
        );
        if name.ends_with("-evaluator") {
            let line = text
                .lines()
                .find(|line| {
                    (line.contains("只读评估") && line.contains("不得修改"))
                        || (line.contains("只读")
                            && line.contains("MUST NOT")
                            && line.contains("修改"))
                })
                .unwrap_or_else(|| panic!("{name} 为 evaluator，应含只读声明"));
            assert!(
                !line.contains("archi"),
                "{name} 的只读声明零 ASCII archi 字样：{line}"
            );
            for forbidden in ["backtrack", "finish_step", "落账"] {
                assert!(
                    !line.contains(forbidden),
                    "{name} 的只读声明不指示路由 / 落账工具（{forbidden}）：{line}"
                );
            }
        }
        if let Some(line) = text.lines().find(|line| line.contains("架构模型已锁")) {
            for phase in [
                "proposal",
                "dev-design",
                "test-design",
                "implement",
                "test-gen",
                "test-execution",
                "code-review",
                "acceptance",
                "code-analyze",
                "archive",
            ] {
                assert!(
                    !line.contains(phase),
                    "{name} 的锁定句 MUST NOT 携带其它相位指路（{phase}）：{line}"
                );
            }
            assert!(
                !line.contains("相位落地"),
                "{name} 的锁定句只述禁令、零跨相位落地指路：{line}"
            );
            assert!(
                !line.contains("archi"),
                "{name} 的锁定句零 ASCII archi 字样：{line}"
            );
            for forbidden in ["backtrack", "finish_step", "落账"] {
                assert!(
                    !line.contains(forbidden),
                    "{name} 的锁定句不指示路由 / 落账工具（{forbidden}）：{line}"
                );
            }
        }
    }
    assert_eq!(locked, 11, "锁定侧恰 11 份（14 − 3 写权相位）");
}

/// 边界（AC-9 / evaluator 纪律）：8 份 evaluator md 整篇零 `backtrack` 字样——evaluator
/// 只做评估，回溯落账由编排侧按白名单分派，角色知识里不得自述回溯指令。
#[test]
fn 八份evaluator_md零backtrack() {
    let evaluators: Vec<String> = prompt_names()
        .into_iter()
        .filter(|name| name.ends_with("-evaluator"))
        .collect();
    assert_eq!(evaluators.len(), 8, "evaluator md 恰 8 份");
    for name in evaluators {
        let text = prompt_text(&name);
        assert!(
            !text.contains("backtrack"),
            "{name} 为 evaluator 角色知识，MUST NOT 含 backtrack 字样"
        );
    }
}

/// 正向：`archi_check` 命中恰 4 份（`code-analyze-planner` / `dev-design-planner` /
/// `implementation-generator` / `proposal-planner`）——只给「直接产出判据偏差」的四处相位
/// （proposal 写完拓扑后用判定自查，但只能处理拓扑类欠账）。
#[test]
fn archi_check分布恰四份() {
    let hits: Vec<String> = prompt_names()
        .into_iter()
        .filter(|name| prompt_text(name).contains("archi_check"))
        .collect();
    assert_eq!(
        hits,
        vec![
            "code-analyze-planner".to_owned(),
            "dev-design-planner".to_owned(),
            "implementation-generator".to_owned(),
            "proposal-planner".to_owned(),
        ],
        "archi_check 分布恰四份（proposal 自查读数；序按文件名字典序）"
    );
}

/// 正向：`archi_contract` 命中恰 2 份（`dev-design-planner` / `code-analyze-planner`）——
/// 只在契约作者相位下发（起草与落盘不被档位切开，同工具两动作）。
#[test]
fn archi_contract分布恰两份() {
    let hits: Vec<String> = prompt_names()
        .into_iter()
        .filter(|name| prompt_text(name).contains("archi_contract"))
        .collect();
    assert_eq!(
        hits,
        vec![
            "code-analyze-planner".to_owned(),
            "dev-design-planner".to_owned()
        ],
        "archi_contract 分布恰两份（序按文件名字典序）"
    );
}

/// 边界：未命中矩阵的 6 份整篇零 archi 工具名（新矩阵下仍成立）。
#[test]
fn 矩阵外六份整篇零archi工具名() {
    let matrix: Vec<&str> = ARCHI_PROMPT_MATRIX.iter().map(|(name, _)| *name).collect();
    let mut outside = 0;
    for name in prompt_names() {
        if matrix.contains(&name.as_str()) {
            continue;
        }
        outside += 1;
        let text = prompt_text(&name);
        for tool in ARCHI_TOOLS {
            assert!(!text.contains(tool), "{name} 未命中矩阵却含 {tool}");
        }
    }
    assert_eq!(outside, 6, "矩阵外恰 6 份（14 − 8 命中）");
}

// ---------------------------------------------------------------------------
// 本变更：两份写权 prompt 的工具行改「读 N 件 + 写两件」（AC-12b）
// ---------------------------------------------------------------------------

/// 正向（相位责任重划）：`proposal-planner` 的工具行读四写两——读件为 `archi_search` /
/// `archi_detail` / `archi_resolve` / `archi_check`，**不含** `archi_trace` / `archi_contract`
/// （影响面分析与契约起草不由本相位做）。
#[test]
fn 提案planner工具行读四写两() {
    let text = prompt_text("proposal-planner");
    let line = text
        .lines()
        .find(|line| line.contains("额外可用 archi 工具"))
        .expect("工具行在场");
    for read in [
        "archi_search",
        "archi_detail",
        "archi_resolve",
        "archi_check",
    ] {
        assert!(line.contains(read), "读件 `{read}` 在工具行：{line}");
    }
    for write in ["archi_element", "archi_relation"] {
        assert!(line.contains(write), "写件 `{write}` 在工具行：{line}");
    }
    assert!(line.contains("读四件"), "工具行点明读四件：{line}");
    assert!(line.contains("写两件"), "工具行点明写两件：{line}");
    for absent in ["archi_trace", "archi_contract"] {
        assert!(
            !line.contains(absent),
            "本相位不下发 `{absent}` ⇒ 工具行零该名：{line}"
        );
    }
    assert!(
        !text.contains("额外可用只读工具"),
        "旧「额外可用只读工具」措辞零命中"
    );
}

/// 正向：`dev-design-planner` 的工具行读五写两 + 契约产物写一件——含五只读名、两写名与
/// `archi_contract`；自查句仍 `archi_check` + `archi_detail` 双工具。
#[test]
fn 设计planner工具行读四写两() {
    let text = prompt_text("dev-design-planner");
    let line = text
        .lines()
        .find(|line| line.contains("额外可用 archi 工具"))
        .expect("工具行在场");
    for read in [
        "archi_search",
        "archi_detail",
        "archi_resolve",
        "archi_trace",
        "archi_check",
    ] {
        assert!(line.contains(read), "读件 `{read}` 在工具行：{line}");
    }
    for write in ["archi_element", "archi_relation"] {
        assert!(line.contains(write), "写件 `{write}` 在工具行：{line}");
    }
    assert!(line.contains("读五件"), "工具行点明读五件：{line}");
    assert!(line.contains("写两件"), "工具行点明写两件：{line}");
    assert!(
        line.contains("契约产物写一件") && line.contains("archi_contract"),
        "契约产物一件单列（不并入模型写名单）：{line}"
    );
    assert!(
        !text.contains("四个只读工具"),
        "旧「四个只读工具」措辞零命中"
    );

    let check_line = text
        .lines()
        .find(|line| line.contains("写完用"))
        .expect("自查句在场");
    assert!(
        check_line.contains("archi_check") && check_line.contains("archi_detail"),
        "自查句含双工具：{check_line}"
    );
}

/// 异常（矩阵 2 面）：锁定侧 11 份既不含两写工具名，也不含旧立场句（写权相位专属）。
#[test]
fn 锁定侧prompt零写工具名且零旧立场() {
    let write_phases = [
        "proposal-planner",
        "dev-design-planner",
        "code-analyze-planner",
    ];
    let mut locked = 0;
    for name in prompt_names() {
        if write_phases.contains(&name.as_str()) {
            continue;
        }
        locked += 1;
        let text = prompt_text(&name);
        for write in ["archi_element", "archi_relation"] {
            assert!(
                !text.contains(write),
                "锁定侧 {name} 不得点名写工具 `{write}`"
            );
        }
        for stale in stale_stances() {
            assert!(
                !text.contains(stale.as_str()),
                "锁定侧 {name} 零旧立场句 `{stale}`"
            );
        }
    }
    assert_eq!(locked, 11, "锁定侧恰十一份（14 − 3 写权相位）");
}

// ---------------------------------------------------------------------------
// 本变更：两份写权 prompt 的落笔顺序句与接口面留白纪律（AC-10 / D-18）
// ---------------------------------------------------------------------------

/// 正向（AC-10）：三份写权相位的接口面留白纪律句在场——「空 schema」与「不编造导出」
/// 的否定句；同句指向 `archi_contract` 取草稿，但不复述 schema 字段形态。零路径模板。
#[test]
fn 两份写权相位留白纪律句在场() {
    for name in ["dev-design-planner", "code-analyze-planner"] {
        let text = prompt_text(name);
        let line = text
            .lines()
            .find(|line| line.contains("接口面纪律"))
            .unwrap_or_else(|| panic!("{name} 缺接口面纪律句"));
        assert!(
            line.contains("空 schema"),
            "{name} 留白形态点明空 schema：{line}"
        );
        assert!(
            line.contains("编造"),
            "{name} 含「不编造导出」的否定句：{line}"
        );
        assert!(
            line.contains("archi_contract"),
            "{name} 同句指向 `archi_contract` 取草稿：{line}"
        );
        for repeated in ["$defs", "properties", "link"] {
            assert!(
                !line.contains(repeated),
                "{name} 不复述工具字段 / 动作 `{repeated}`：{line}"
            );
        }
        assert!(
            !line.contains(".dev-team") && !line.contains("openspec/"),
            "{name} 零路径模板（目录字面不进 prompt）：{line}"
        );
    }
    // 零字段形态长表：两份均不以「- 」起头的字段值行（值域词典不复制进 prompt）
    for name in ["dev-design-planner", "code-analyze-planner"] {
        let text = prompt_text(name);
        let dictionary_lines: Vec<&str> = text
            .lines()
            .filter(|line| {
                let trimmed = line.trim_start();
                (trimmed.starts_with("- kind") || trimmed.starts_with("- gate"))
                    && trimmed.contains('=')
            })
            .collect();
        assert!(
            dictionary_lines.is_empty(),
            "{name} 零字段形态长表：{dictionary_lines:?}"
        );
    }
}

/// 正向（AC-10 第三份）：`implementation-generator` 的契约纪律句——「不改契约」+
/// 接口定义 / 模块文档 + 相位锁保护 + `archi_check` 的 `artifacts` 指路齐备，且句内
/// 不复述工具字段 / 路径模板。
#[test]
fn implementation_generator契约纪律句在场() {
    let text = prompt_text("implementation-generator");
    let line = text
        .lines()
        .find(|line| line.contains("**不改契约**") && line.contains("相位锁保护"))
        .expect("契约纪律句在场");
    for piece in [
        "不改契约",
        "接口定义",
        "模块文档",
        "相位锁保护",
        "写入会被拒",
        "只实现契约",
        "archi_check",
    ] {
        assert!(line.contains(piece), "契约纪律句含 `{piece}`：{line}");
    }
    assert!(
        !line.contains(".dev-team") && !line.contains("openspec/"),
        "句内零路径模板：{line}"
    );
    assert!(
        line.trim_start_matches("- ").chars().count() <= 160,
        "句长上界防止把知识段全文复制进 prompt：{}",
        line.chars().count()
    );
    for repeated in [".schema.json", "remedy", "唯一凭据", "三资产"] {
        assert!(
            !line.contains(repeated),
            "不复述工具字段 / 知识段全文 `{repeated}`：{line}"
        );
    }

    // 无写权相位纪律：本份零两写工具名与零写权声明
    for forbidden in ["archi_element", "archi_relation", "架构模型可写"] {
        assert!(
            !text.contains(forbidden),
            "implementation-generator 无写权，零 `{forbidden}`"
        );
    }
}

/// 正向（回归）：`proposal-planner` 的工具行只点名工具与用途，不复述动作名或返回结构
/// （形态归工具定义）；契约产物禁令随句在场。
#[test]
fn 提案planner工具行只点名工具与用途() {
    let line = prompt_text("proposal-planner")
        .lines()
        .find(|line| line.contains("额外可用 archi 工具"))
        .expect("工具行在场")
        .to_owned();
    for piece in [
        "archi_search",
        "archi_detail",
        "archi_resolve",
        "archi_check",
    ] {
        assert!(line.contains(piece), "工具行含 `{piece}`：{line}");
    }
    for repeated in [
        "bootstrap",
        "generate",
        "link",
        "$ref",
        "modelFile",
        "contractPath",
    ] {
        assert!(
            !line.contains(repeated),
            "工具行不复述工具动作 / 响应字段 `{repeated}`：{line}"
        );
    }
    assert!(
        prompt_text("proposal-planner").contains("MUST NOT 调契约产物工具"),
        "生成面禁令仍在（本相位不下发契约产物工具，禁令显式化）"
    );
}

// ===========================================================================
// 三份 prompt 的新句（三资产纪律 / 读五件 / 接口同步）
// ===========================================================================

/// 正向（留白不用编）：三份起草 prompt 的接口面纪律句含「空 schema」与「不编造」
/// 的否定句；零路径模板、零字段形态长表、零 schema 字段复述。
#[test]
fn 留白不用编() {
    for name in ["dev-design-planner", "code-analyze-planner"] {
        let text = prompt_text(name);
        // 锚取「接口面纪律」行：工具清单行也含「接口面留白」四字（零产出说明），按
        // 「接口面留白」定位会落到工具行而非纪律句
        let line = text
            .lines()
            .find(|line| line.contains("接口面纪律"))
            .unwrap_or_else(|| panic!("{name} 应含接口面纪律句"));
        assert!(
            line.contains("空 schema"),
            "{name} 含空 schema 纪律：{line}"
        );
        assert!(
            line.contains("MUST NOT 编造") || line.contains("不编造"),
            "{name} 含「不编造」否定句：{line}"
        );
        for repeated in ["$defs", "properties", "link"] {
            assert!(
                !line.contains(repeated),
                "{name} 不复述 schema / 工具字段 `{repeated}`：{line}"
            );
        }
        assert!(
            !line.contains(".dev-team/architecture/models"),
            "{name} 零路径模板：{line}"
        );
        assert!(
            !text.lines().any(|line| {
                let trimmed = line.trim_start();
                trimmed.starts_with("- ")
                    && [
                        "kind = ",
                        "api = ",
                        "path = ",
                        "entry = ",
                        "doc = ",
                        "summary = ",
                    ]
                    .iter()
                    .any(|field| trimmed.contains(field))
            }),
            "{name} 零字段值长表（`- ` 起首的 `键 = 值` 行）"
        );
    }
}

/// 边界（test-design:686 / :709 / :735）：三份写权 planner md **零字段形态长表**（`kind = "`
/// / `api = "` 一类「键 = 值」形态行零命中——值域词典归工具定义）与**零路径模板**
/// （`.dev-team/architecture/` 字面量零命中——落点经 `archi_detail` / layout 派生）；
/// `dev-design-planner` 的写面四要素按词在案（与 `code-analyze-planner` 同口径）。
#[test]
fn 三份写权planner零形态长表与零路径模板() {
    for name in [
        "proposal-planner",
        "dev-design-planner",
        "code-analyze-planner",
    ] {
        let text = prompt_text(name);
        for shape in [
            "kind = \"",
            "api = \"",
            "path = [",
            "entry = \"",
            "doc = \"",
            "summary = \"",
            "metadata = {",
        ] {
            assert!(
                !text.contains(shape),
                "{name} 零字段形态长表：`{shape}` 零命中"
            );
        }
        for template in [".dev-team/architecture/", ".dev-team"] {
            assert!(
                !text.contains(template),
                "{name} 零路径模板：`{template}` 零命中"
            );
        }
    }

    let design = prompt_text("dev-design-planner");
    assert!(
        design.contains("登记定稿 + 接口定义 + 模块文档 + 生成物"),
        "写面四要素与 `code-analyze-planner` 同口径"
    );
    for piece in ["缺元素", "缺边", "回 `proposal`"] {
        assert!(design.contains(piece), "回退对象「{piece}」在场");
    }
}

/// 正向（读五件）：`dev-design-planner` 的只读工具行含五名（`archi_search` /
/// `archi_detail` / `archi_resolve` / `archi_trace` / `archi_check`）；`proposal-planner`
/// 的只读面**不含** `archi_trace`（两侧只读面差异逐名成立，互不复制）。
#[test]
fn 读五件() {
    let design = prompt_text("dev-design-planner");
    let line = design
        .lines()
        .find(|line| line.contains("额外可用 archi 工具"))
        .unwrap_or_else(|| panic!("dev-design-planner 应含工具行"));
    for tool in [
        "archi_search",
        "archi_detail",
        "archi_resolve",
        "archi_trace",
        "archi_check",
    ] {
        assert!(line.contains(tool), "读五件应含 {tool}：{line}");
    }
    assert!(
        !design.contains("读四件"),
        "旧措辞「读四件」零残留（工具面已扩为五件）"
    );

    let proposal = prompt_text("proposal-planner");
    assert!(
        proposal.contains("archi_check"),
        "`proposal-planner` 的只读面含 `archi_check`（写完拓扑用判定自查）"
    );
    assert!(
        !proposal.contains("archi_trace"),
        "影响面分析不属 proposal ⇒ 只读面零 `archi_trace`"
    );
}

/// 异常（AC-10 反转）：`implementation-generator` 的旧正句全部零命中——「同批同步接口定义」
/// 「改了导出面就同批同步」「生成物过期用既有命令重生成」「本仓的生成命令」，以及把改契约
/// 写成纪律的「必须能同步契约」类表述；反转为「不改契约 + 两条出路」后工具面仍无写权名。
#[test]
fn 实现相位零旧契约正句() {
    let text = prompt_text("implementation-generator");
    for stale in [
        "同批同步接口定义",
        "改了导出面就同批同步",
        "生成物过期用既有命令重生成",
        "既有命令",
        "本仓的生成命令",
        "必须能同步契约",
        "导出面就同批",
    ] {
        assert!(!text.contains(stale), "旧正句零命中 `{stale}`：{text}");
    }
    // 反转后的两个正句在场（契约纪律三要素的落脚点）
    assert!(text.contains("**不改契约**"), "「不改契约」句在场");
    assert!(text.contains("**两条出路**"), "「两条出路」句在场");
    assert!(
        !text.contains("archi_element") && !text.contains("archi_relation"),
        "无写权相位零写工具字面"
    );
    assert!(
        !text.contains("本相位可改契约"),
        "零「本相位可改契约」越权表述"
    );
}

// ---------------------------------------------------------------------------
// 本变更：四份 prompt 的相位角色改写（生成权限与自检面按相位分配）
// ---------------------------------------------------------------------------

/// 生成物写工具在 prompt 面的三个边界读点（两份起草相位共用同一组字面）。
const GENERATE_BOUNDARY_PIECES: [&str; 2] = ["生成物刷新", "MUST NOT 手改生成物"];

/// 正向（AC-13）：`code-analyze-planner` 的工具清单行含契约产物写一件（`archi_contract`）
/// 与其边界句；接口面纪律句改口径为「本相位是契约作者」。
#[test]
fn 起草相位含生成权限与契约作者口径() {
    let text = prompt_text("code-analyze-planner");
    assert!(
        text.contains("契约产物写一件——`archi_contract`"),
        "工具清单行含契约产物写一件：{text}"
    );
    for piece in GENERATE_BOUNDARY_PIECES {
        assert!(text.contains(piece), "工具行含边界句 `{piece}`");
    }
    assert!(
        text.contains("本相位是 test-only 工作流的契约作者"),
        "接口面纪律改口径为契约作者"
    );
    assert!(
        !text.contains("实现相位同一条纪律"),
        "旧「实现相位同一条纪律」零命中（两侧纪律已分岔）"
    );
    // 写面口径：两模型写 + 一生成物写（写面名单不扩成三个模型写工具）
    assert!(text.contains("写两件——`archi_element`"), "模型写仍两件");
    assert!(
        !text.contains("写三件"),
        "MUST NOT 把生成物写并入模型写名单"
    );
}

/// 边界：`proposal-planner` 的工具行与 `dev-design-planner` 的三句边界**逐字同源**（同一组
/// 字面，不各写一份）；理由文档落点句只引 `archi_detail` 与「勿手拼目录」，不复述路径字段。
#[test]
fn 两起草相位生成三句同源() {
    let proposal = prompt_text("dev-design-planner");
    let design = prompt_text("code-analyze-planner");
    for piece in GENERATE_BOUNDARY_PIECES {
        assert!(
            proposal.contains(piece) && design.contains(piece),
            "两句共用同一组边界字面 `{piece}`"
        );
    }
    assert!(
        proposal.contains("`archi_detail`"),
        "起草相位的定位工具仍在"
    );
    assert!(
        design.contains("理由文档的落点"),
        "理由文档落点句在场（test-only 契约作者）"
    );
    assert!(
        design.contains("路径经 `archi_detail` 取") && design.contains("勿手拼目录"),
        "落点路径经工具取得（勿手拼目录）"
    );
    assert!(
        !proposal.contains("contractPath"),
        "不复述工具响应字段 contractPath"
    );
    assert!(
        design.contains("MUST NOT 列接口"),
        "文档不列接口的禁令随句在场（test-only 契约作者）"
    );
}

/// 异常：两份起草相位零「删除孤儿」「清理生成物」类承诺（生成器只增只改，删除权不在会话），
/// 也零「可改契约」的自相矛盾（契约写入禁令与生成权限并存）。
#[test]
fn 起草相位零删除与自相矛盾承诺() {
    for name in [
        "proposal-planner",
        "dev-design-planner",
        "code-analyze-planner",
    ] {
        let text = prompt_text(name);
        for stale in [
            "删除孤儿",
            "清理生成物",
            "移除生成物",
            "可改契约（写入不受限）",
        ] {
            assert!(
                !text.contains(stale),
                "{name} 零删除 / 零越权承诺 `{stale}`"
            );
        }
        assert!(
            text.contains("MUST NOT 手改生成物") || text.contains("MUST NOT 调契约产物工具"),
            "{name} 生成面禁令仍在"
        );
    }
}

/// 正向：`implementation-generator` 的契约纪律改写——只读判定（`check` 两轴：「未声明依赖」
/// 与生成物三类差异）、「不改契约」（相位锁保护、写入会被拒）、「两条出路」（改代码追上
/// 契约 / 停下来说明冲突由用户裁决）；工具清单行仍只有 `archi_detail` 与 `archi_check`
/// 及 `archi_resolve`。
#[test]
fn 实现相位契约纪律三句齐备() {
    let text = prompt_text("implementation-generator");
    for piece in [
        "改完代码自查未声明依赖与生成物三类差异",
        "据响应指路转告用户",
        "**不改契约**",
        "相位锁保护",
        "写入会被拒",
        "本相位只实现契约、不改契约",
        "**两条出路**",
        "契约对就改代码追上它",
        "就停下来说明冲突，由用户裁决",
        "架构页会话维护",
        "MUST NOT 手改",
    ] {
        assert!(text.contains(piece), "实现相位缺 `{piece}`：{text}");
    }
    for tool in ["`archi_detail`", "`archi_check`", "`archi_resolve`"] {
        assert!(text.contains(tool), "工具清单行仍含 {tool}");
    }
    assert!(
        !text.contains("archi_search"),
        "仍不含未下发的 archi_search"
    );
}

/// 边界：实现相位的 `archi_check` 只以只读判定语义出现（`（判定）` 标注在位）；旧句
/// 「生成物过期用既有命令重生成」零命中；零 `archi_contract` 承诺（该相位不下发契约产物工具）。
#[test]
fn 实现相位只读自检且零生成权限() {
    let text = prompt_text("implementation-generator");
    assert!(
        text.contains("`archi_check`（判定）"),
        "只读判定标注在位：{text}"
    );
    assert!(!text.contains("生成物过期用既有命令重生成"), "旧句零命中");
    assert!(
        !text.contains("archi_contract"),
        "不下发即不承诺（零 archi_contract 字样）"
    );
    for write_tool in ["`archi_element`", "`archi_relation`"] {
        assert!(
            !text.contains(write_tool),
            "实现相位零模型写工具承诺：{write_tool}"
        );
    }
}

/// 异常：实现相位零「本相位可改契约 / 有写工具可用」类表述；两条出路句 MUST 同时点明
/// 「停下来说明冲突」与用户裁决（不得自行改契约绕过）。
#[test]
fn 实现相位零越权表述且出路交用户裁决() {
    let text = prompt_text("implementation-generator");
    for stale in [
        "本相位可改契约",
        "可直接改 `.schema.json`",
        "自行改契约",
        "绕过相位锁",
    ] {
        assert!(!text.contains(stale), "零越权表述 `{stale}`：{text}");
    }
    let sentence = text
        .split('。')
        .find(|sentence| sentence.contains("两条出路"))
        .unwrap_or_else(|| panic!("两条出路句在案：{text}"));
    assert!(
        sentence.contains("停下来说明冲突"),
        "出路句要求停下来说明冲突：{sentence}"
    );
    assert!(
        sentence.contains("由用户裁决"),
        "出路句交用户裁决：{sentence}"
    );
}

/// 正向（AC-14 / 回归）：`test-design-planner` 的只读工具行含 `archi_detail`（接口面是
/// 用例派生的唯一来源），并明写「接口定义是手写真相」；不复述接口字段名；`archi_search`
/// 原句仍在（只增一句、不改既有句）。
#[test]
fn 测试设计相位取接口面而非字段名() {
    let text = prompt_text("test-design-planner");
    assert!(
        text.contains("另一只只读工具 `archi_detail`（定位）")
            || text.contains("`archi_detail`（定位）"),
        "工具行新增句形态：{text}"
    );
    for piece in ["接口面", "每个操作与每个具名类型", "接口定义是手写真相"] {
        assert!(text.contains(piece), "含 `{piece}`：{text}");
    }
    for repeated in ["assets.interface", "x-function", "$defs", "$ref"] {
        assert!(
            !text.contains(repeated),
            "不复述接口字段 `{repeated}`：{text}"
        );
    }
    assert!(
        text.contains("额外可用只读工具 `archi_search`（发现）"),
        "archi_search 原句仍在（只增一句）"
    );
}

/// 边界：过程 4b 的「不得 grep 源文件导出声明或虚构条目」条款仍在，且新增句显式说明两者不
/// 冲突（禁令管「凭空虚构」、读接口定义属正路）。
#[test]
fn 测试设计相位两禁令不冲突显式化() {
    let text = prompt_text("test-design-planner");
    assert!(
        text.contains("不得 grep 源文件导出声明或虚构条目"),
        "4b 禁令仍在"
    );
    assert!(text.contains("与读接口定义不冲突"), "冲突面显式说明在案");
    assert!(
        text.contains("MUST NOT 用 grep 源码导出的方式替代"),
        "以接口定义替代 grep 导出的禁令在案"
    );
}

/// 异常：该相位零模型写工具 / 零契约产物工具承诺（只读面不越权）；工具行不出现
/// `archi_element` / `archi_relation` / `archi_contract`。
#[test]
fn 测试设计相位零写工具承诺() {
    let text = prompt_text("test-design-planner");
    for write_tool in ["`archi_element`", "`archi_relation`", "archi_contract"] {
        assert!(
            !text.contains(write_tool),
            "只读面零写工具承诺 `{write_tool}`"
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更：工具行与纪律句的逐份核对（八名集合 / 死指代 / 路径模板）
// ---------------------------------------------------------------------------

/// 一份 md 中「含 needle 的那一行」（prompt 的工具行是单行长文本）。
fn line_with(name: &str, needle: &str) -> String {
    prompt_text(name)
        .lines()
        .find(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("{name} 缺含 `{needle}` 的行"))
        .to_owned()
}

/// 边界（AC-10）：两份起草相位的工具行恰含五只读 + 两模型写 + 一契约产物写（`dev-design`
/// 八名全量、`proposal` 无 `archi_trace` / `archi_contract`），零矩阵外工具名，且工具行
/// 不是字段形态长表。
#[test]
fn 起草相位工具行名字集合逐份一致() {
    let design = line_with("dev-design-planner", "`archi_contract`");
    for name in [
        "`archi_search`",
        "`archi_detail`",
        "`archi_resolve`",
        "`archi_trace`",
        "`archi_check`",
        "`archi_element`",
        "`archi_relation`",
        "`archi_contract`",
    ] {
        assert!(design.contains(name), "dev-design 工具行含 {name}");
    }
    assert!(
        !design.contains("`archi_elementx`") && !design.contains("`archi_searchx`"),
        "零编造工具名"
    );
    assert!(
        !design.contains('|') && !design.contains("maxLength"),
        "工具行不是字段形态长表"
    );

    let proposal = line_with("proposal-planner", "额外可用 archi 工具");
    for name in [
        "`archi_search`",
        "`archi_detail`",
        "`archi_resolve`",
        "`archi_check`",
        "`archi_element`",
        "`archi_relation`",
    ] {
        assert!(proposal.contains(name), "proposal 工具行含 {name}");
    }
    for absent in ["`archi_trace`", "`archi_contract`"] {
        assert!(
            !proposal.contains(absent),
            "proposal 工具行零 {absent}（影响面分析与契约产物归下游相位）"
        );
    }
}

/// 异常（AC-9 / AC-10）：两份起草相位的工具行零「本仓的生成命令」/「既有命令重生成」死指代、
/// 零架构域路径模板（不以字面路径教模型定位生成物）；契约产物禁令句同口径。
#[test]
fn 起草相位工具行零死指代与路径模板() {
    for name in [
        "proposal-planner",
        "dev-design-planner",
        "code-analyze-planner",
    ] {
        let line = line_with(name, "额外可用 archi 工具");
        for stale in ["本仓的生成命令", "既有命令", "生成命令"] {
            assert!(!line.contains(stale), "{name} 工具行零死指代 `{stale}`");
        }
        for template in [".dev-team", "architecture/models", "graph/model"] {
            assert!(
                !line.contains(template),
                "{name} 工具行零路径模板 `{template}`"
            );
        }
    }

    let ban = line_with("proposal-planner", "MUST NOT 调契约产物工具");
    for stale in ["本仓的生成命令", "既有命令", "生成命令"] {
        assert!(
            !ban.contains(stale),
            "proposal 契约产物禁令句零死指代 `{stale}`：{ban}"
        );
    }
}

/// 正向（AC-10）：`dev-design-planner` 的错纪律括注整串「（实现相位同一条纪律）」零命中，
/// 接口面纪律句仅保留本相位口径。
#[test]
fn 起草相位错纪律括注已删() {
    let text = prompt_text("dev-design-planner");
    assert!(
        !text.contains("（实现相位同一条纪律）"),
        "错纪律括注整串零命中"
    );
    assert!(
        text.contains("登记定稿 + 接口定义 + 模块文档 + 生成物"),
        "接口面纪律句保留本相位口径（架构写面四件）"
    );
    assert!(
        text.contains("改完导出面就同批改接口定义"),
        "同批改接口定义的纪律仍在"
    );
}

/// 边界（回归）：`dev-design-planner` 的写面与自查句仍齐备（两写工具名 + 手改出口 +
/// 两自查口）；不复述写工具参数结构。
#[test]
fn 起草相位写面与自查句齐备() {
    let text = prompt_text("dev-design-planner");
    for piece in [
        "`archi_element`",
        "`archi_relation`",
        "工具表达不了的才手改",
        "`archi_check` 与 `archi_detail` 自查",
    ] {
        assert!(text.contains(piece), "写面 / 自查句仍在：`{piece}`");
    }
    for repeated in ["upsert", "cascade", "expect", "fileHash"] {
        assert!(
            !text.contains(repeated),
            "不复述写工具参数 `{repeated}`：{text}"
        );
    }
}

/// 异常（回归）：两份起草相位零「无专用写工具」一类失效绝对表述、零「重排文件」类表述。
#[test]
fn 起草相位零失效绝对表述() {
    let stale = ["无专用", "写工具"].concat();
    for name in [
        "proposal-planner",
        "dev-design-planner",
        "code-analyze-planner",
    ] {
        let text = prompt_text(name);
        assert!(!text.contains(&stale), "{name} 零「{stale}」");
        assert!(!text.contains("重排文件"), "{name} 零「重排文件」");
        assert!(
            !text.contains("把整份文件排序"),
            "{name} 零「把整份文件排序」"
        );
    }
}

/// 边界（AC-10 / 回归）：`proposal-planner` 的 md 责任句只引 `archi_detail` 与「勿手拼
/// 目录」，不复述工具响应字段；零路径模板。
#[test]
fn 起草相位md责任句零手拼路径() {
    let text = prompt_text("proposal-planner");
    let sentence = text
        .split('。')
        .find(|sentence| sentence.contains("理由文档的落点"))
        .unwrap_or_else(|| panic!("md 责任句在案：{text}"));
    assert!(
        sentence.contains("路径经 `archi_detail` 取"),
        "落点路径经工具取得：{sentence}"
    );
    assert!(
        !sentence.contains("contractPath") && !sentence.contains("contract_path"),
        "不复述工具响应字段 contractPath：{sentence}"
    );
    for template in [".dev-team", "architecture/models", "models/"] {
        assert!(
            !sentence.contains(template),
            "零手拼路径模板 `{template}`：{sentence}"
        );
    }
    assert!(
        sentence.contains("勿手拼"),
        "同句点明勿手拼目录：{sentence}"
    );
    assert!(
        sentence.contains("MUST NOT 列接口"),
        "同句保留文档不列接口的禁令：{sentence}"
    );
}

/// 异常（AC-10）：md 责任句只属本相位——零「implement 同步文档」类表述，零「（实现相位
/// 同一条纪律）」。
#[test]
fn 起草相位md责任句不越相位() {
    let text = prompt_text("proposal-planner");
    for stale in [
        "implement 同步文档",
        "实现相位同步文档",
        "（实现相位同一条纪律）",
    ] {
        assert!(!text.contains(stale), "零越相位表述 `{stale}`");
    }
}

/// 边界（AC-10）：`test-design-planner` 的 archi 工具名集合恰 `archi_search` 与
/// `archi_detail` 及 `archi_resolve` 三名（矩阵该格逐名一致），零 `archi_trace` /
/// `archi_check` / `archi_contract` / 写工具。
#[test]
fn 测试设计相位archi名集合恰三名() {
    let text = prompt_text("test-design-planner");
    for present in ["`archi_search`", "`archi_detail`", "`archi_resolve`"] {
        assert!(text.contains(present), "含 {present}");
    }
    for absent in [
        "archi_trace",
        "archi_check",
        "archi_contract",
        "`archi_element`",
        "`archi_relation`",
    ] {
        assert!(!text.contains(absent), "零 {absent}（矩阵该格无该名）");
    }
}

/// 异常（AC-10）：`test-design-planner` 零路径模板、零字段形态长表（键名归
/// `assets.interface` 返回值，不进 prompt）。
#[test]
fn 测试设计相位零路径模板与字段长表() {
    let text = prompt_text("test-design-planner");
    for template in [".dev-team", "architecture/models", "graph/model"] {
        assert!(!text.contains(template), "零路径模板 `{template}`");
    }
    for table in ["| ops |", "maxLength", "INTEGER"] {
        assert!(!text.contains(table), "零字段形态长表 `{table}`");
    }
    assert!(
        !text.contains("接口还没写也可以从源码导出反推"),
        "零把侧门写正的表述"
    );
}

// ---------------------------------------------------------------------------
// AC-8 / AC-9 / AC-11：四份角色 prompt md 的契约面条款（静态文本判据）
// ---------------------------------------------------------------------------

/// 读 `ARCHI_PROMPT_MATRIX` 里某份 prompt 的 archi 工具勾选位（矩阵单源对拍）。
fn prompt_matrix_bits(name: &str) -> [bool; 8] {
    ARCHI_PROMPT_MATRIX
        .iter()
        .find(|(prompt_name, _)| *prompt_name == name)
        .map(|(_, bits)| *bits)
        .unwrap_or_else(|| panic!("`{name}` 应在 ARCHI_PROMPT_MATRIX 内"))
}

/// 正向（AC-3 planner 侧）：4a 含「有契约面 ⇒ 左侧写模块 FQN」与「无契约面 / 入口
/// 未声明 ⇒ 降级写源文件路径」；4b 含「每个操作与每个具名类型（纯引用除外）」派生句；
/// 4c 含契约声明场景 + 场景异常 + 边界；不复述接口字段名。
#[test]
fn 测试设计规划者契约面优先与派生来源() {
    let text = prompt_text("test-design-planner");
    for needle in [
        "有入口 ⇒ 左侧写模块 FQN",
        "入口未声明或明说无入口 ⇒ 降级写源文件路径",
        "每个操作与每个具名类型",
        "纯引用除外",
        "接口定义是手写真相",
        "契约声明的场景",
        "场景异常",
        "边界",
    ] {
        assert!(text.contains(needle), "4a / 4b / 4c 条款缺「{needle}」");
    }
    for repeated in ["assets.interface", "x-function", "$defs", "$ref"] {
        assert!(
            !text.contains(repeated),
            "不复述接口字段 `{repeated}`：{text}"
        );
    }
    assert_eq!(
        text.matches("### <左侧> -> <测试文件>").count(),
        1,
        "标题形态句恰一处（模块 FQN / 源文件两形态）"
    );
}

/// 异常（AC-9 planner 侧）：自检「契约面每个操作 / 具名类型至少一行用例」在位；「覆盖率
/// 归因 MUST NOT 写进 `test-design.md`」在位；旧「左侧只许源文件」的单一形态句零命中。
#[test]
fn 测试设计规划者自检与归因禁令与旧单一形态零残留() {
    let text = prompt_text("test-design-planner");
    assert!(
        text.contains("契约面每个操作 / 具名类型至少有一行用例"),
        "自检条款在位"
    );
    assert!(
        text.contains("覆盖率归因 MUST NOT 写进 `test-design.md`"),
        "覆盖率归因禁令在位（设计期零执行数据）"
    );
    for retired in [
        "给出每个源文件到测试文件的映射对（源文件 -> 测试文件）",
        "### 源文件 -> 测试文件",
        "在 `## 单元测试` 下建独立 `### 源文件 -> 测试文件` 章节",
    ] {
        assert!(
            !text.contains(retired),
            "旧「左侧只许源文件」的单一形态句零命中：{retired}"
        );
    }
}

/// 边界（AC-9 planner 侧）：两句纪律逐字保留；`ARCHI_PROMPT_MATRIX` 的
/// `test-design-planner` 行仍 `[detail, search, resolve]`（零新增 archi 工具名）。
#[test]
fn 测试设计规划者纪律句保留且工具位不变() {
    let text = prompt_text("test-design-planner");
    for kept in [
        "不得 grep 源文件导出声明或虚构条目",
        "接口定义是手写真相",
        "MUST NOT 用 grep 源码导出的方式替代它",
    ] {
        assert!(text.contains(kept), "纪律句逐字保留：{kept}");
    }
    assert_eq!(
        prompt_matrix_bits("test-design-planner"),
        [true, true, true, false, false, false, false, false],
        "`test-design-planner` 行仍 `archi_detail` + `archi_search` + `archi_resolve`（零新增工具名）"
    );
    assert!(
        !text.contains("archi_check") && !text.contains("archi_contract"),
        "该行零 archi_check / archi_contract（判定与契约产物不属本相位）"
    );
}

/// 正向（AC-5 evaluator 侧）：T8-U1 改**按粒度判**（模块级 = 模块 FQN / 文件级 = 文件
/// 路径）；T2 含「被测文件或模块」列与 heading 左侧双向一致，两分支措辞同源括注。
#[test]
fn 测试设计评估者按粒度判与双向一致() {
    let text = prompt_text("test-design-evaluator");
    for needle in [
        "左侧按粒度判（模块级 = 模块 FQN / 文件级 = 文件路径）",
        "`被测文件或模块`",
        "双向没有缺失",
        "**左侧按粒度判**",
    ] {
        assert!(text.contains(needle), "T8-U1 / T2 条款缺「{needle}」");
    }
    assert!(
        !text.contains("两者同判"),
        "「两者同判」旧口径零残留（粒度判据取消了同判）"
    );
    assert!(
        text.contains("T1–T14"),
        "清单项数口径随 T12 / T13 / T14 扩位：{text}"
    );
}

/// 异常（AC-9 evaluator 侧）：T10 在场且判据锚 schema 字面词汇——`x-function` 键与
/// 非纯 `$ref` 的 `$defs` 类型都有 `#### 待测功能` 条目与 `#### 用例`；T1–T9 各行逐字保留。
#[test]
fn 测试设计评估者清单第十项在场且前九项保留() {
    let text = prompt_text("test-design-evaluator");
    assert!(text.contains("| T10 | 契约面覆盖 |"), "T10 行在位");
    for needle in [
        "schema 的每个 `x-function` 键",
        "每个非纯 `$ref` 的 `$defs` 类型",
        "在 `#### 待测功能` 里有条目",
        "在 `#### 用例` 里有用例",
        "判据取引擎的接口面读数",
    ] {
        assert!(text.contains(needle), "T10 判据缺「{needle}」");
    }
    for id in ["T1", "T2", "T3", "T4", "T5", "T6", "T7", "T8", "T9"] {
        assert!(
            text.contains(&format!("| {id} |")),
            "T1–T9 逐行保留：缺 {id}"
        );
    }
}

/// 正向（回归 / T11）：契约资产落盘判据在场——覆盖 `design.md` 变更清单三类资产、
/// 模型声明目标状态（以 `api = none → declared` 为示例）、AC 接口协议与
/// 「检查工具承接不构成落地证据」；生成物（索引与 `.i.*`）与源码不归本条。
#[test]
fn 测试设计评估者清单第十一项契约资产落盘判据() {
    let text = prompt_text("test-design-evaluator");
    assert!(text.contains("| T11 | 架构契约资产已落盘 |"), "T11 行在位");
    for needle in [
        "`design.md` 变更清单",
        "模块文档",
        "接口定义",
        "架构模型声明",
        "路径在盘",
        "`api = none → declared`",
        "旧值零残留",
        "对应接口定义在盘且模型条目已声明接口面",
        "生成物（索引与 `.i.*`）与源码文件不归本条",
        "由桌面端检查工具承接",
        "不构成落地证据",
    ] {
        assert!(text.contains(needle), "T11 判据缺「{needle}」");
    }
}

/// 正向（回归 / 契约资产核对）：planner 在 proposal 契约资产未落盘时如实记录、
/// 不以检查工具承接转交；AC 要求接口协议时不得降级当作「无契约面」。
#[test]
fn 测试设计规划者契约资产核对与检查工具承接禁令() {
    let text = prompt_text("test-design-planner");
    for needle in [
        "契约资产核对",
        "必须先在盘",
        "由桌面端检查工具承接",
        "检查工具不产出资产",
        "该模块不属于「无契约面」",
    ] {
        assert!(text.contains(needle), "契约资产核对条款缺「{needle}」");
    }
}

/// 正向（相位责任重划）：`proposal-planner` **只**写拓扑——接口定义与生成物的落盘责任
/// 归下游契约相位（`dev-design` / `code-analyze`），故本相位两条禁令齐备、零跨相位指路。
#[test]
fn 提案规划者只写拓扑且两条禁令在场() {
    let text = prompt_text("proposal-planner");
    for needle in [
        "MUST NOT 写接口定义",
        "MUST NOT 调契约产物工具",
        "拓扑定稿 + 登记预测 + 文档初稿",
        "自查边界",
    ] {
        assert!(text.contains(needle), "拓扑纪律句缺「{needle}」");
    }
    for retired in [
        "契约落盘责任",
        "本相位 MUST 完成落盘",
        "`archi_contract` 起草",
        "`archi_contract` 刷新生成物",
    ] {
        assert!(
            !text.contains(retired),
            "旧契约落盘责任句已随责任重划撤线：`{retired}` 零命中"
        );
    }
    assert!(
        !text.contains("dev-design") && !text.contains("测试向工作流没有"),
        "角色 prompt 零跨相位指路：{text}"
    );
}

/// 边界（回归）：14 份角色 md 不携带跨相位落地指路与编排知识——写权归属只在
/// 决策 prompt 承载；`backtrack` 等路由工具名零命中。
#[test]
fn 角色md零跨相位落地指路() {
    for name in prompt_names() {
        let text = prompt_text(&name);
        for stale in ["相位落地", "后续相位", "测试向工作流没有", "backtrack"] {
            assert!(
                !text.contains(stale),
                "{name} 零跨相位指路 `{stale}`：{text}"
            );
        }
    }
}

/// 边界（AC-5 evaluator 侧）：旧 T8-U1 的强约束措辞全零残留（`左右两侧为文件路径` /
/// `左侧为文件路径或模块根路径` / `有契约面的模块写模块根，两者同判`）；按粒度判的
/// 措辞逐字在案；`test-design-evaluator` 仍是矩阵外 md（整篇零 archi 工具名）。
#[test]
fn 测试设计评估者旧强约束零残留且工具位不变() {
    let text = prompt_text("test-design-evaluator");
    for retired in [
        "左右两侧为文件路径",
        "左侧为文件路径或模块根路径",
        "有契约面的模块写模块根，两者同判",
    ] {
        assert!(
            !text.contains(retired),
            "旧 T8-U1 强约束措辞零残留：{retired}"
        );
    }
    assert!(
        text.contains("左侧按粒度判（模块级 = 模块 FQN / 文件级 = 文件路径）"),
        "按粒度判的措辞逐字在案"
    );
    // `test-design-evaluator` 不在 `ARCHI_PROMPT_MATRIX` 内（矩阵外的「零 archi 工具」行）
    // ⇒ 逐名对拍退化为「整篇零 archi 工具名」。
    assert!(
        !ARCHI_PROMPT_MATRIX
            .iter()
            .any(|(name, _)| *name == "test-design-evaluator"),
        "`test-design-evaluator` 是矩阵外 md（evaluator 零 archi 工具）"
    );
    for tool in ARCHI_TOOLS {
        assert!(
            !text.contains(tool),
            "`test-design-evaluator` 零 {tool}（矩阵外 md 整篇零 archi 工具名）"
        );
    }
}

/// 正向（AC-8）：`implementation-generator.md` 契约纪律第 ④ 条三句俱在——先整读生成物 /
/// 类型以它为准不重复声明（`E0428`）/ `impl` 写在本模块手写文件。
#[test]
fn 实现生成器继承生成物类型三句俱在() {
    let text = prompt_text("implementation-generator");
    for needle in [
        "**继承生成物类型**",
        "先整读它",
        "本模块若已有生成物",
        "类型定义以它为准",
        "MUST NOT 在别的文件重复声明同名类型",
        "编译期会 `E0428` 重复定义",
        "`impl` 块写在本模块任意手写文件",
    ] {
        assert!(text.contains(needle), "第 ④ 条缺「{needle}」");
    }
    for repeated in ["<入口主干>", ".i.rs", ".i.ts"] {
        assert!(
            !text.contains(repeated),
            "不复述生成物路径模式 `{repeated}`：{text}"
        );
    }
}

/// 异常（AC-8）：archi 工具集合仍三名且零 `archi_contract`（矩阵行不动）。
#[test]
fn 实现生成器工具集合三名零生成工具() {
    let text = prompt_text("implementation-generator");
    for present in ["`archi_detail`", "`archi_check`", "`archi_resolve`"] {
        assert!(text.contains(present), "工具名在位：{present}");
    }
    assert!(
        !text.contains("archi_contract"),
        "MUST NOT 下发 `archi_contract`（实现相位无契约产物写权）"
    );
    assert_eq!(
        prompt_matrix_bits("implementation-generator"),
        [true, false, true, false, true, false, false, false],
        "矩阵行不变（detail / resolve / check 三位在位）"
    );
}

/// 边界（AC-8）：①②③（不改契约 / `check` 判定 / 两条出路）逐字保留。
#[test]
fn 实现生成器既有三条纪律保留() {
    let text = prompt_text("implementation-generator");
    for kept in [
        "**不改契约**",
        "**两条出路**",
        "改完代码自查未声明依赖与生成物三类差异",
        "生成物同理 MUST NOT 手改",
        "架构模型已锁",
    ] {
        assert!(text.contains(kept), "既有纪律句逐字保留：{kept}");
    }
}

/// 正向（AC-11）：`code-review-evaluator.md` 工具行含 `archi_detail` 与 `archi_resolve`；
/// Check List 含 C11 且判据只锚「契约声明的行为在代码中是否落实」。
#[test]
fn 代码评审评估者第十一项与接口只读工具在位() {
    let text = prompt_text("code-review-evaluator");
    for needle in [
        "`archi_detail`",
        "`archi_resolve`",
        "| C11 |",
        "契约声明的行为在代码中已实现",
        "实现与模块文档的描述一致",
        "只锚**语义一致性**",
    ] {
        assert!(text.contains(needle), "C11 / 工具行缺「{needle}」");
    }
    assert_eq!(
        prompt_matrix_bits("code-review-evaluator"),
        [true, false, true, false, false, false, false, false],
        "矩阵行为 `[detail, resolve]`（只读档，零判定 / 零契约产物）"
    );
}

/// 异常（AC-11）：C11 三条边界写死——名字存在性归 `apiMissing` / 无契约面按
/// `assets.interface` 记 pass 并注明 / 覆盖面只到本次变更涉及的模块；零「与 C3
/// 的分工」类元规则句。
#[test]
fn 代码评审评估者第十一项三条边界与零元规则() {
    let text = prompt_text("code-review-evaluator");
    for needle in [
        "名字存在性不归本条",
        "「无契约面」不等于 fail",
        "按 `archi_detail` 的 `assets.interface` 判读",
        "接口文件不可解析",
        "覆盖面只到本次变更涉及的模块",
        "不做全仓契约巡检",
    ] {
        assert!(text.contains(needle), "C11 边界缺「{needle}」");
    }
    for repeated in ["apiMissing", "x-function", "$defs"] {
        assert!(
            !text.contains(repeated),
            "C11 不复述接口字段 `{repeated}`：{text}"
        );
    }
    for forbidden in ["与 C3 的分工", "与 C1 的分工", "本条与 C3"] {
        assert!(
            !text.contains(forbidden),
            "零「{forbidden}」类元规则句（判据自足）"
        );
    }
}

/// 边界（AC-11）：C1–C10 逐行保留；`acceptance-evaluator.md` 仍零 archi 工具字样、判据仍
/// A1 / A2（跨文件零外溢）。
#[test]
fn 代码评审评估者前十项保留且验收面零外溢() {
    let text = prompt_text("code-review-evaluator");
    for id in ["C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9", "C10"] {
        assert!(
            text.contains(&format!("| {id} |")),
            "C1–C10 逐行保留：缺 {id}"
        );
    }

    let acceptance = prompt_text("acceptance-evaluator");
    for absent in ["archi_detail", "archi_resolve", "C11"] {
        assert!(
            !acceptance.contains(absent),
            "`acceptance-evaluator` 零 {absent}（跨文件零外溢）"
        );
    }
    for id in ["A1", "A2"] {
        assert!(acceptance.contains(&format!("| {id} |")), "验收判据仍 {id}");
    }
}

// ---------------------------------------------------------------------------
// 本变更：三份写权 prompt 的契约资产责任 / 拓扑禁令 / 执行前提（AC-11）
// ---------------------------------------------------------------------------

/// 正向（AC-11）：`proposal-planner` 的范围单形态——只列 `涉及模块` / `禁止修改模块`，
/// 契约资产清单归 design（不在本相位列）。
#[test]
fn 提案规划者契约资产清单责任() {
    let text = prompt_text("proposal-planner");
    let scope = text
        .lines()
        .find(|line| line.contains("### 涉及模块") && line.contains("禁止修改模块"))
        .unwrap_or_else(|| panic!("范围单形态句应在位：{text}"));
    for piece in ["涉及模块", "禁止修改模块", "不在本相位列"] {
        assert!(scope.contains(piece), "范围责任缺「{piece}」：{scope}");
    }
}

/// 边界（AC-11）：`proposal-planner` 的自查边界只到**拓扑类**欠账（缺元素 / 缺边 /
/// `kind` 错）；`entry` / `apis` 写错、接口定义与文档缺失都不在本相位处理，MUST NOT 在此补写。
#[test]
fn 提案规划者自查边界只到拓扑类() {
    let text = prompt_text("proposal-planner");
    let line = text
        .lines()
        .find(|line| line.contains("自查边界"))
        .unwrap_or_else(|| panic!("自查边界句应在位：{text}"));
    for piece in [
        "拓扑类",
        "缺元素",
        "缺边",
        "`kind` 错",
        "`entry` / `apis`",
        "不在本相位处理",
        "MUST NOT 在此处补写",
    ] {
        assert!(line.contains(piece), "自查边界句缺「{piece}」：{line}");
    }
}

/// 正向（本变更）：`proposal-planner` 的范围单形态——只列 `### 涉及模块` 与可选的
/// `### 禁止修改模块`；测试文件不在本相位列（test-design 章节定义）。
#[test]
fn 提案规划者范围单形态与测试文件归属() {
    let text = prompt_text("proposal-planner");
    for needle in ["### 涉及模块", "禁止修改模块", "不在本相位列测试文件"] {
        assert!(text.contains(needle), "范围单形态条款缺「{needle}」");
    }
}

/// 正向（本变更）：`proposal-planner` 先做架构盘点——锚点收敛 + 一跳切片 + graph /
/// doc / api 三面表；无归属锚点是候选新模块、未定拓扑才进风险；全局视角不展开全模型。
#[test]
fn 提案规划者架构盘点与三面表() {
    let text = prompt_text("proposal-planner");
    for needle in [
        "架构盘点（",
        "从 explore 提代码锚点",
        "`archi_search` 找候选",
        "`archi_detail` 核对覆盖",
        "一跳邻域",
        "graph / doc / api 关联",
        "`graph`：元素 / 边的新增、沿用、移动、删除与方向",
        "`doc`：初稿 / 无",
        "`api`：受影响的操作或类型键名 / 接口面留白 / 无",
        "无归属锚点视为候选新模块",
        "未定拓扑才写入「风险」",
        "全局视角 = `archi_resolve` 的 `coverage` / `gaps` 事实 + 锚点收敛的一跳切片 + 切片内模块的三资产摘要",
        "MUST NOT 全量读取或逐元素取详情",
        "模块集合 MUST 与各能力 spec 的 `## Module Contract` 模块集合一致",
    ] {
        assert!(text.contains(needle), "架构盘点 / 三面表缺「{needle}」");
    }
}

/// 正向（本变更）：三份写权 planner 的登记字段同时点名关系名字的两张清单
/// （`relation.apis` / `relation.types`）；proposal 的 graph 图例说明名字清单只预测。
#[test]
fn 三份写权planner登记关系名字含apis与types() {
    for name in [
        "proposal-planner",
        "dev-design-planner",
        "code-analyze-planner",
    ] {
        let text = prompt_text(name);
        assert!(
            text.contains("`relation.apis` / `relation.types`"),
            "{name} 的登记字段应同时点名 apis / types：{text}"
        );
    }
    let proposal = prompt_text("proposal-planner");
    assert!(
        proposal.contains("名字清单（`apis` / `types`）本相位只做预测"),
        "proposal 的 graph 图例应说明名字清单只预测：{proposal}"
    );
}

/// 异常（AC-11）：`dev-design-planner` 的拓扑禁令——「MUST NOT 改拓扑」+ 三类回退对象
/// （缺元素 / 缺边 / `kind` 错）逐字点名回 `proposal`（由用户裁决），零「本相位是拓扑
/// 作者」旧表述残留。
#[test]
fn 设计规划者拓扑禁令与三回退对象() {
    let text = prompt_text("dev-design-planner");
    let line = text
        .lines()
        .find(|line| line.contains("MUST NOT 改拓扑"))
        .unwrap_or_else(|| panic!("拓扑禁令句应在位：{text}"));
    for piece in [
        "缺元素",
        "缺边",
        "`kind` 错",
        "回 `proposal`",
        "由用户裁决",
        "MUST NOT 用改登记字段",
    ] {
        assert!(line.contains(piece), "拓扑禁令句缺「{piece}」：{line}");
    }
    assert!(
        !text.contains("本相位是拓扑作者"),
        "旧拓扑立场句零残留（拓扑作者是行首的 proposal 相位）"
    );
}

/// 正向（AC-11）：`code-analyze-planner` 的执行前提段——待分析模块**实现已就位**是本
/// 相位成立的前提；不成立就**停在本相位之前**（缺口写进待决问题并报告），零实现扩写权。
#[test]
fn 代码分析规划者执行前提句() {
    let text = prompt_text("code-analyze-planner");
    let line = text
        .lines()
        .find(|line| line.contains("实现已就位"))
        .unwrap_or_else(|| panic!("执行前提句应在位：{text}"));
    for piece in [
        "逆向测绘已实现的代码",
        "实现已就位",
        "停在本相位之前",
        "待决问题",
        "MUST NOT 顺手把它写出来",
    ] {
        assert!(line.contains(piece), "执行前提句缺「{piece}」：{line}");
    }
    for stale in ["可先补实现", "先补实现再测绘", "顺手补实现"] {
        assert!(!text.contains(stale), "零实现扩权措辞：`{stale}`");
    }
}

/// 边界（AC-11 / P3）：`code-analyze-planner` 的判据读数边界——`error` 档指向「声明有、
/// 实现无」（`apiMissing` / 签名不一致），先确认实现在盘再改契约，MUST NOT 为了让检查
/// 变绿而删掉已声明的导出；写面四要素与拓扑禁令与 `dev-design-planner` 同口径。
#[test]
#[allow(non_snake_case)]
fn 代码分析规划者P3边界与写面同口径() {
    let text = prompt_text("code-analyze-planner");
    let line = text
        .lines()
        .find(|line| line.contains("声明有、实现无"))
        .unwrap_or_else(|| panic!("P3 判据读数边界句应在位：{text}"));
    for piece in [
        "`apiMissing`",
        "签名不一致",
        "`error` 档",
        "尚未到位",
        "MUST NOT 为了让检查变绿而删掉已声明的导出",
    ] {
        assert!(line.contains(piece), "P3 边界句缺「{piece}」：{line}");
    }

    assert!(
        text.contains("登记定稿 + 接口定义 + 模块文档 + 生成物"),
        "写面四要素与 `dev-design-planner` 同口径"
    );
    assert!(text.contains("MUST NOT 改拓扑"), "拓扑禁令在场");
    for piece in ["缺元素", "缺边", "回 `proposal`"] {
        assert!(text.contains(piece), "回退对象「{piece}」在场");
    }
}

// ---------------------------------------------------------------------------
// module-definition-test-unit-alignment：模块分组 / 粒度映射 / 落点派生的 prompt
// 静态断言（design.md 的 needle 表：正文 needle 在场 / 旧 needle 零命中 / 行数与
// ID 序列对拍；六份 md 的判据在内存里对拍，零 mock）。
// ---------------------------------------------------------------------------

/// 模块分组共享块（自 `### 模块 <FQN>` 起至 `### 无归属` 段末行）：`code-analyze-planner`
/// 以 `dev-design-planner` 为逐字抄写源，AC-2 的「同形」判据即两块的字节比较。缺任一端
/// 即 panic——避免两头切空后「两空串相等」的假绿。
fn module_group_block(name: &str) -> String {
    let text = prompt_text(name);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.contains("### 模块 <FQN>"))
        .unwrap_or_else(|| panic!("{name} 缺共享块起点 `### 模块 <FQN>`"));
    let end = lines
        .iter()
        .position(|line| line.trim_start().starts_with("- **无归属**"))
        .unwrap_or_else(|| panic!("{name} 缺共享块终点 `- **无归属**`"));
    assert!(
        start < end,
        "{name} 共享块起止序单调（起点 {start} 应在终点 {end} 之前）"
    );
    lines[start..=end].join("\n")
}

/// 模块分组归属的四条判据：`dev-design-evaluator` 的 D10 与 `code-analyze-evaluator` 的
/// CA2 共用同一组字面（同源断言按它逐串对拍）。
const OWNERSHIP_CRITERIA: [&str; 4] = [
    "每个变更文件恰在一个模块分组或无归属",
    "分组与归属读数一致",
    "无归属逐条写原因",
    "模型已声明入口的模块必须写出该入口",
];

/// 判据二的读写双向两句（只写单向即红）。
const OWNERSHIP_DIRECTIONS: [&str; 2] = [
    "覆盖内的文件 MUST NOT 进无归属",
    "覆盖外的文件 MUST NOT 挂进模块",
];

/// 边界（AC-1）：`dev-design-planner` 的模块分组标题与三字段在场，且 `入口` → `覆盖` →
/// `修改意图` 的首次出现索引严格单调（字段顺序被换即红）。
#[test]
fn 设计规划者模块分组三字段在场且顺序单调() {
    let text = prompt_text("dev-design-planner");
    for needle in [
        "### 模块 <FQN>",
        "模块 FQN",
        "`入口`",
        "`覆盖`",
        "`修改意图`",
    ] {
        assert!(text.contains(needle), "模块分组条款缺「{needle}」");
    }
    let entry = text.find("`入口`").expect("`入口` 在场");
    let coverage = text.find("`覆盖`").expect("`覆盖` 在场");
    let intent = text.find("`修改意图`").expect("`修改意图` 在场");
    assert!(entry < coverage, "字段序：`入口` 应在 `覆盖` 之前");
    assert!(coverage < intent, "字段序：`覆盖` 应在 `修改意图` 之前");
}

/// 正向 + 异常（AC-1）：修改意图四值封闭——四值按封闭枚举形态列出、各值只在该行出现
/// （别的章节不得再列一份取值表），行内零「待确定」类开放取值。
#[test]
fn 设计规划者修改意图四值封闭且零第五值() {
    let line = line_with("dev-design-planner", "`修改意图`");
    assert!(
        line.contains("`新增行为` / `修改行为` / `纯重构` / `内部实现`"),
        "四值按封闭枚举形态列出：{line}"
    );
    assert!(line.contains("四值封闭"), "同句声明四值封闭：{line}");
    assert!(
        line.contains("公开面不变"),
        "后两值的语义（公开面不变）同句点明：{line}"
    );
    for open_value in ["待确定", "待定", "补测试", "其他"] {
        assert!(
            !line.contains(open_value),
            "修改意图零开放取值「{open_value}」：{line}"
        );
    }
    let text = prompt_text("dev-design-planner");
    for value in ["`新增行为`", "`修改行为`", "`纯重构`", "`内部实现`"] {
        assert_eq!(
            text.matches(value).count(),
            line.matches(value).count(),
            "取值「{value}」只在意图行内出现（复用 / 追加即成第五值来源）"
        );
    }
}

/// 正向 + 异常（AC-1）：无归属段两类允许（覆盖范围外 / 范围重叠）与两类禁止（覆盖范围
/// 内的实现文件 / 为图省事拆出）齐备，且逐条写原因的硬线在段内——零放行句。
#[test]
fn 设计规划者无归属两类允许与两类禁止() {
    let text = prompt_text("dev-design-planner");
    for needle in ["### 无归属", "不在任何模块的覆盖范围内", "范围重叠"] {
        assert!(text.contains(needle), "无归属允许面缺「{needle}」");
    }
    for needle in ["模块覆盖范围之内的实现文件", "为图省事"] {
        assert!(text.contains(needle), "无归属禁止面缺「{needle}」");
    }
    let line = line_with("dev-design-planner", "### 无归属");
    for piece in [
        "每条 MUST 写原因",
        "允许两类",
        "禁止两类",
        "应留在模块分组内",
    ] {
        assert!(line.contains(piece), "无归属段缺「{piece}」：{line}");
    }
    for lenient in ["可以省略原因", "不必写原因", "无需写原因", "原因可省"] {
        assert!(!text.contains(lenient), "无归属段零放行句「{lenient}」");
    }
}

/// 正向 + 异常（AC-1）：子表禁「测试单元」列整串在位，且 `测试单元` 全文只在禁令句内
/// 出现一次（把粒度判据写进 design 条款即红）。
#[test]
fn 设计规划者子表禁测试单元列且全文唯一() {
    let text = prompt_text("dev-design-planner");
    assert!(
        text.contains("子表 MUST NOT 新增「测试单元」列"),
        "子表禁「测试单元」列的整串在位"
    );
    assert_eq!(
        text.matches("测试单元").count(),
        1,
        "`测试单元` 全文只在禁令句内出现一次（粒度由测试设计判）"
    );
    assert!(
        text.contains("粒度由测试设计判"),
        "禁令给出归处（粒度由测试设计判）"
    );
}

/// 异常 + 边界（AC-1）：入口不编造的硬线整串在位、同句点名禁止的补法；零 `entry = `
/// 形态行与零 `- ` 起首的 `键 = 值` 行（读数不进 prompt 长表）。
#[test]
fn 设计规划者入口不编造且零字段形态行() {
    let text = prompt_text("dev-design-planner");
    assert!(
        text.contains("已声明入口的模块必须写出该字段，未声明 MUST NOT 编造"),
        "入口不编造的硬线整串在位"
    );
    assert!(
        text.contains("按语言约定推定默认入口"),
        "同句点名被禁的补法（按语言约定推定默认入口）"
    );
    let line = line_with("dev-design-planner", "`入口`");
    assert!(line.contains("模型声明的入口"), "入口取自模型声明：{line}");
    assert!(
        !text.contains("entry = "),
        "零 `entry = ` 形态行（读数不是形态长表的素材）"
    );
    for raw_line in text.lines() {
        let trimmed = raw_line.trim_start();
        let is_field_row = trimmed.starts_with("- ")
            && [
                "kind = ",
                "api = ",
                "path = ",
                "entry = ",
                "doc = ",
                "summary = ",
            ]
            .iter()
            .any(|field| trimmed.contains(field));
        assert!(!is_field_row, "零 `- ` 起首的 `键 = 值` 行：{raw_line}");
    }
}

/// 回归（AC-1 / AC-6）：既有文件子表语义（新增文件 / 修改文件 / 覆盖 proposal 模块）
/// 与拓扑禁令三回退对象逐字保留。
#[test]
fn 设计规划者既有文件子表语义保留() {
    let text = prompt_text("dev-design-planner");
    for needle in [
        "**新增文件**",
        "**修改文件**",
        "清单必须覆盖 proposal 模块对应的实现面与 AC",
    ] {
        assert!(
            text.contains(needle),
            "既有文件子表语义保留：缺「{needle}」"
        );
    }
    let line = line_with("dev-design-planner", "MUST NOT 改拓扑");
    for piece in ["缺元素", "缺边", "`kind` 错", "回 `proposal`", "由用户裁决"] {
        assert!(
            line.contains(piece),
            "拓扑禁令回退对象缺「{piece}」：{line}"
        );
    }
}

/// 边界（AC-1 / AC-2）：共享块零路径模板、零写 / 契约产物工具名，只读面只点名
/// `archi_detail`；工具行独立于共享块（`line_with(..., "archi_contract")` 的首行定位不被
/// 共享块抢占）。
#[test]
fn 设计规划者共享块零路径模板与零生成工具名() {
    let block = module_group_block("dev-design-planner");
    assert!(
        block.lines().count() >= 5,
        "共享块至少五行（分组首行 + 三字段 + 文件子表 + 无归属）：{block}"
    );
    for template in [".dev-team", "architecture/models", "graph/model"] {
        assert!(!block.contains(template), "共享块零路径模板「{template}」");
    }
    assert!(
        !block.contains("archi_contract"),
        "共享块零契约产物工具名（工具行首行定位不被抢占）"
    );
    for write_tool in ["archi_element", "archi_relation"] {
        assert!(
            !block.contains(write_tool),
            "共享块零写工具名「{write_tool}」"
        );
    }
    assert_eq!(
        block.matches("archi_detail").count(),
        2,
        "共享块只读面只点名 `archi_detail`（入口读数 + 覆盖读数）"
    );
    assert!(!block.contains("额外可用 archi 工具"), "工具行独立于共享块");
}

/// 正向 + 边界（AC-2）：两份写权 planner 的模块分组共享块逐字相等；相等失败时给出首个
/// 差异行（缺端 marker 由 helper panic 兜住），且两块行数非零下界防「两空串相等」。
#[test]
fn 两份写权规划者模块分组共享块逐字一致() {
    let design = module_group_block("dev-design-planner");
    let analyze = module_group_block("code-analyze-planner");
    assert!(
        !design.is_empty() && !analyze.is_empty(),
        "共享块非空（缺端 marker 已在 helper 内 panic）"
    );
    assert!(
        design.lines().count() >= 5 && analyze.lines().count() >= 5,
        "共享块行数下界：dev-design {} 行 / code-analyze {} 行",
        design.lines().count(),
        analyze.lines().count()
    );
    if design != analyze {
        let difference = design
            .lines()
            .zip(analyze.lines())
            .find(|(left, right)| left != right)
            .map(|(left, right)| {
                format!("首个差异行：\n  dev-design   : {left}\n  code-analyze : {right}")
            })
            .unwrap_or_else(|| {
                format!(
                    "行数不同：{} vs {}",
                    design.lines().count(),
                    analyze.lines().count()
                )
            });
        panic!("两份 planner 的模块分组共享块应逐字一致\n{difference}");
    }
}

/// 异常（AC-2）：共享块内零文件子表语义——`新增文件` / `修改文件` / `被测文件` 三串
/// 零命中（子表语义留在各自文件，抄进共享块即破坏「同形」的可审计性）。
#[test]
fn 共享块零文件子表语义() {
    for name in ["dev-design-planner", "code-analyze-planner"] {
        let block = module_group_block(name);
        for semantics in ["新增文件", "修改文件", "被测文件"] {
            assert!(
                !block.contains(semantics),
                "{name} 共享块零子表语义「{semantics}」"
            );
        }
    }
}

/// 正向（AC-2）：`code-analyze-planner` 保留「被测文件」子表语义，`**新增文件**` /
/// `**修改文件**` 子表零命中（与 `dev-design-planner` 的差异面单向成立；`### 禁止修改文件`
/// 是禁止清单，不是文件子表，不计入本差异面）。
#[test]
fn 代码分析规划者被测文件子表语义() {
    let text = prompt_text("code-analyze-planner");
    assert!(text.contains("被测文件"), "本文件保留「被测文件」子表语义");
    for absent in ["**新增文件**", "**修改文件**"] {
        assert!(
            !text.contains(absent),
            "差异面：`{absent}` 子表零命中（新增 / 修改文件子表属 dev-design）"
        );
    }
}

/// 正向（AC-2）：共享块的三字段与四值在本文件同形兜底，两条禁令逐字同源，`测试单元`
/// 仍只在禁令句内出现一次。
#[test]
fn 代码分析规划者三字段四值与两条禁令兜底() {
    let text = prompt_text("code-analyze-planner");
    for needle in [
        "### 模块 <FQN>",
        "模块 FQN",
        "`入口`",
        "`覆盖`",
        "`修改意图`",
        "`新增行为`",
        "`修改行为`",
        "`纯重构`",
        "`内部实现`",
    ] {
        assert!(text.contains(needle), "共享块兜底 needle 缺「{needle}」");
    }
    for ban in [
        "子表 MUST NOT 新增「测试单元」列",
        "已声明入口的模块必须写出该字段，未声明 MUST NOT 编造",
    ] {
        assert!(text.contains(ban), "两条禁令同源在位：缺「{ban}」");
    }
    assert_eq!(
        text.matches("测试单元").count(),
        1,
        "`测试单元` 全文只在禁令句内出现一次"
    );
}

/// 回归（AC-2）：执行前提句（实现已就位）、拓扑禁令与生成物纪律逐字保留。
#[test]
fn 代码分析规划者执行前提与拓扑禁令与生成物纪律保留() {
    let text = prompt_text("code-analyze-planner");
    let line = line_with("code-analyze-planner", "实现已就位");
    for piece in [
        "逆向测绘已实现的代码",
        "停在本相位之前",
        "待决问题",
        "MUST NOT 顺手把它写出来",
    ] {
        assert!(line.contains(piece), "执行前提句缺「{piece}」：{line}");
    }
    for needle in [
        "MUST NOT 改拓扑",
        "登记定稿 + 接口定义 + 模块文档 + 生成物",
        "生成物刷新",
        "MUST NOT 手改生成物",
    ] {
        assert!(text.contains(needle), "回归面缺「{needle}」");
    }
}

/// 边界（AC-2）：工具行（`额外可用 archi 工具` 行）点明契约产物写一件，且不在共享块内
/// ——`archi_contract` 的首行定位不落在共享块。
#[test]
fn 代码分析规划者工具行不被共享块抢占() {
    let tool_line = line_with("code-analyze-planner", "额外可用 archi 工具");
    assert!(
        tool_line.contains("archi_contract"),
        "工具行仍承载契约产物写一件：{tool_line}"
    );
    let block = module_group_block("code-analyze-planner");
    assert!(
        !block.contains("额外可用 archi 工具") && !block.contains("archi_contract"),
        "工具行不在共享块内"
    );
}

/// 正向 + 边界 + 回归（AC-1 / AC-2）：`dev-design-evaluator` 的 D10 行内追加四条归属判据
/// 与双向读写面，D10 既有语义（范围单形态 / tasks.md）保留；D1–D9 逐行在位。
#[test]
fn 设计评估者第十项四条归属判据与既有语义保留() {
    let prompt = evaluator_prompt_of("dev-design");
    let line = line_with("dev-design-evaluator", "| D10 |");
    for needle in OWNERSHIP_CRITERIA {
        assert!(line.contains(needle), "D10 行内缺判据「{needle}」：{line}");
    }
    for needle in OWNERSHIP_DIRECTIONS {
        assert!(
            line.contains(needle),
            "判据二的读写双向面缺「{needle}」（只写单向即红）：{line}"
        );
    }
    for needle in ["变更清单覆盖 proposal 的 `### 涉及模块` 与 AC", "tasks.md"] {
        assert!(line.contains(needle), "D10 既有语义保留：缺「{needle}」");
    }
    for id in ["D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8", "D9"] {
        assert!(
            prompt.contains(&format!("| {id} |")),
            "D1–D9 逐行保留：缺 {id}"
        );
    }
}

/// 边界 + 回归（AC-1 / AC-6）：四条判据落在 D10 行内而不新增表行——`checklist_entries`
/// 对 dev-design 仍取 10 项、ID 序列 D1…D10；清单表结构与工具面不变。
#[test]
fn 设计评估者清单十项与工具面不变() {
    let prompt = evaluator_prompt_of("dev-design");
    let entries = crate::model::checklist_entries(prompt);
    assert_eq!(
        entries.len(),
        10,
        "四条判据写在 D10 行内（新增表行会让 dev-design 的 10 项失守）"
    );
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>(),
        vec!["D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8", "D9", "D10"],
        "ID 序列逐值且有序（D1…D10）"
    );
    assert_eq!(
        prompt
            .lines()
            .filter(|line| line.trim_end() == "## Check List")
            .count(),
        1,
        "`## Check List` 段标题在场恰 1 行"
    );
    assert!(
        prompt.contains("| ID | 检查项 | 判断依据 |"),
        "三列表头逐字在场"
    );
    for tool in ARCHI_TOOLS {
        let expected = matches!(tool, "archi_detail" | "archi_search" | "archi_resolve");
        assert_eq!(
            prompt.contains(tool),
            expected,
            "`{tool}` 的引用状态应与矩阵行 `[true, true, true, false, false, false, false, false]` 一致"
        );
    }
    for write_tool in ["archi_element", "archi_relation", "archi_contract"] {
        assert!(
            !prompt.contains(write_tool),
            "评估者零写工具越权「{write_tool}」"
        );
    }
}

/// 异常 + 边界（AC-1）：`dev-design-evaluator` 零 ASCII 字段名复述（`entry` /
/// `resolvedEntry` / `path`）与零路径模板——语义由中文「入口」「覆盖」承载。
#[test]
fn 设计评估者字段名零复述与零路径模板() {
    let text = prompt_text("dev-design-evaluator");
    for repeated in ["entry", "resolvedEntry", "path"] {
        assert!(
            !text.contains(repeated),
            "零 ASCII 字段名复述「{repeated}」（模型字段名不进评估语料）"
        );
    }
    for template in [".dev-team", "architecture/models", "graph/model"] {
        assert!(!text.contains(template), "零路径模板「{template}」");
    }
    for chinese in ["入口", "覆盖"] {
        assert!(text.contains(chinese), "中文「{chinese}」承载归属判据语义");
    }
}

/// 正向 + 边界（AC-2）：`code-analyze-evaluator` 的 CA2 行内是与 D10 **同一组**四条判据
/// （逐串相同）与双向读写面，CA2 既有语义（被测文件 / 签名 / 类型与配置）保留。
#[test]
fn 代码分析评估者第二项四条判据与设计评估者同源() {
    let text = prompt_text("code-analyze-evaluator");
    let line = line_with("code-analyze-evaluator", "| CA2 |");
    let design_line = line_with("dev-design-evaluator", "| D10 |");
    for needle in OWNERSHIP_CRITERIA {
        assert!(line.contains(needle), "CA2 行内缺判据「{needle}」：{line}");
        assert!(
            design_line.contains(needle),
            "同源判据在 D10 行内亦在位：{needle}"
        );
    }
    for needle in OWNERSHIP_DIRECTIONS {
        assert!(
            line.contains(needle),
            "CA2 双向读写面缺「{needle}」：{line}"
        );
    }
    for piece in ["被测文件", "签名", "类型 / 配置"] {
        assert!(line.contains(piece), "CA2 既有语义保留：缺「{piece}」");
    }
    assert!(
        text.contains("每个变更文件恰在一个模块分组或无归属") && !text.contains("| CA10 |"),
        "判据追加在 CA2 行内，不新增第十行"
    );
}

/// 回归 + 边界（AC-2 / AC-6）：CA1 / CA3–CA9 逐行保留，`checklist_entries` 对
/// code-analyze 仍取 9 项（CA1…CA9），CA9 的接口协议落盘判据逐字不变。
#[test]
fn 代码分析评估者清单九项与前项逐行保留() {
    let prompt = evaluator_prompt_of("code-analyze");
    for id in [
        "CA1", "CA2", "CA3", "CA4", "CA5", "CA6", "CA7", "CA8", "CA9",
    ] {
        assert!(
            prompt.contains(&format!("| {id} |")),
            "CA1 / CA3–CA9 逐行保留：缺 {id}"
        );
    }
    let entries = crate::model::checklist_entries(prompt);
    assert_eq!(
        entries.len(),
        9,
        "CA2 行内追加判据不产新行（code-analyze 仍 9 项）"
    );
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>(),
        vec!["CA1", "CA2", "CA3", "CA4", "CA5", "CA6", "CA7", "CA8", "CA9"],
        "ID 序列逐值且有序（CA1…CA9）"
    );
    for needle in ["接口定义在盘", "模型已声明接口面"] {
        assert!(prompt.contains(needle), "CA9 既有判据保留：缺「{needle}」");
    }
}

/// 异常 + 边界（AC-2）：`code-analyze-evaluator` 零字段名复述、零路径模板，工具面仍只
/// 点名三只只读工具（矩阵行不动）。
#[test]
fn 代码分析评估者字段名零复述与工具面零越权() {
    let text = prompt_text("code-analyze-evaluator");
    for repeated in ["entry", "resolvedEntry", "path"] {
        assert!(!text.contains(repeated), "零字段名复述「{repeated}」");
    }
    for template in [".dev-team", "architecture/models", "graph/model"] {
        assert!(!text.contains(template), "零路径模板「{template}」");
    }
    for tool in ARCHI_TOOLS {
        let expected = matches!(tool, "archi_detail" | "archi_search" | "archi_resolve");
        assert_eq!(text.contains(tool), expected, "工具面仍只三名：{tool}");
    }
    for write_tool in ["archi_element", "archi_relation", "archi_contract"] {
        assert!(!text.contains(write_tool), "零写工具越权「{write_tool}」");
    }
    assert_eq!(
        prompt_matrix_bits("code-analyze-evaluator"),
        [true, true, true, false, false, false, false, false],
        "矩阵行不变"
    );
}

/// 正向（AC-3）：两句正交判据与「只看其一」否定句在场，七行映射的五条语义锚逐句在位。
#[test]
fn 测试设计规划者两正交判据与七行映射() {
    let text = prompt_text("test-design-planner");
    for needle in [
        "契约面决定「测什么」",
        "入口决定「测试单元、测试文件放哪、能不能做模块级」",
        "只看其一 MUST NOT 判出完整的模块级测试",
    ] {
        assert!(text.contains(needle), "两正交判据缺「{needle}」");
    }
    for anchor in [
        "有效契约",
        "模块级",
        "文件级",
        "无测试变更",
        "入口已声明",
        "入口未声明",
    ] {
        assert!(text.contains(anchor), "七行映射语义锚缺「{anchor}」");
    }
    for summary in [
        "入口已声明 ⇒ 模块级",
        "入口未声明或明说无入口 ⇒ 文件级（被迫降级）",
        "纯重构 / 内部实现 ⇒ 无测试变更",
    ] {
        assert!(text.contains(summary), "摘要句缺「{summary}」");
    }
}

/// 边界（AC-3）：映射表五列表头与七行数据在场，测试单元列三值齐备、落点格含「入口同级」。
#[test]
fn 测试设计规划者映射表结构五列七行() {
    let text = prompt_text("test-design-planner");
    let lines: Vec<&str> = text.lines().collect();
    let header = lines
        .iter()
        .position(|line| line.trim_start().starts_with("| `design.md` 分组 |"))
        .unwrap_or_else(|| panic!("映射表表头应在位：{text}"));
    for column in ["契约面 / 意图", "测试单元", "测试面", "测试文件落点"] {
        assert!(
            lines[header].contains(column),
            "映射表表头缺列「{column}」：{}",
            lines[header]
        );
    }
    let rows: Vec<&str> = lines[header + 2..]
        .iter()
        .copied()
        .take_while(|line| line.trim_start().starts_with('|'))
        .collect();
    assert_eq!(
        rows.len(),
        7,
        "映射表七行数据（模块 × 契约 / 意图 + 无归属）：{rows:?}"
    );
    assert!(
        rows.iter().any(|row| row.contains("入口同级")),
        "落点格含「入口同级」"
    );
    for unit in ["模块级", "文件级", "无测试变更"] {
        assert!(
            rows.iter().any(|row| row.contains(unit)),
            "测试单元列含「{unit}」"
        );
    }
}

/// 异常（AC-3）：有效契约的定义与不可测试项出口在位——`unreadable` 或 AC 要求接口协议
/// 而契约缺失时记 `## 不可测试项`，MUST NOT 静默降级。
#[test]
fn 测试设计规划者有效契约定义与不可测试项() {
    let text = prompt_text("test-design-planner");
    for needle in [
        "接口定义可解析且有 op 或具名类型",
        "`unreadable`",
        "## 不可测试项",
        "MUST NOT 静默降级",
    ] {
        assert!(
            text.contains(needle),
            "有效契约定义 / 不可测试项缺「{needle}」"
        );
    }
}

/// 正向 + 边界（AC-4）：入口取数句只认模型已声明的入口（未声明不推定），且两份
/// test-design prompt 零 `entry` / `resolvedEntry` 字段名复述。
#[test]
fn 测试设计规划者入口取数句不推定() {
    let text = prompt_text("test-design-planner");
    let line = line_with("test-design-planner", "入口从入口读数取");
    for piece in [
        "覆盖从覆盖读数取",
        "`archi_detail`",
        "只认模型已声明的值",
        "未声明不推定",
        "按语言约定补默认入口",
    ] {
        assert!(line.contains(piece), "入口取数句缺「{piece}」：{line}");
    }
    for repeated in ["entry", "resolvedEntry"] {
        assert!(
            !text.contains(repeated),
            "零字段名复述「{repeated}」（读数经中文「入口」承载）"
        );
    }
}

/// 正向（AC-3 / AC-4）：左侧按粒度判三串在位（旧「模块根路径」措辞已由零残留用例承接），
/// 落点派生含「测试文件与入口同级」与三例。
#[test]
fn 测试设计规划者左侧按粒度与落点派生() {
    let text = prompt_text("test-design-planner");
    for needle in [
        "有入口 ⇒ 左侧写模块 FQN",
        "入口未声明或明说无入口 ⇒ 降级写源文件路径",
        "模块内文件 MUST NOT 另立文件级章节",
    ] {
        assert!(text.contains(needle), "左侧按粒度缺「{needle}」");
    }
    for needle in [
        "测试文件与入口同级",
        "lib.rs → lib_test.rs",
        "index.ts → index.test.ts",
        "app.tsx → app.test.tsx",
    ] {
        assert!(text.contains(needle), "落点派生缺「{needle}」");
    }
}

/// 正向 + 边界（AC-4）：`main.rs` 例外二选一（内联 `#[cfg(test)]` 或 `## 不可测试项`）且
/// 不新建库目标；被迫降级三句与显式「无入口」同判表述在位。
#[test]
fn 测试设计规划者main例外与被迫降级建议补入口() {
    let text = prompt_text("test-design-planner");
    let line = line_with("test-design-planner", "main.rs");
    assert!(
        line.contains("#[cfg(test)]") || line.contains("## 不可测试项"),
        "main.rs 例外给出内联或不可测试项二选一：{line}"
    );
    assert!(
        line.contains("MUST NOT 为凑落点新建库目标"),
        "main.rs 例外零新建库目标：{line}"
    );
    for needle in [
        "入口未声明 ⇒ 文件级",
        "MUST NOT 出模块级章节",
        "建议补入口",
        "显式声明「无入口」",
    ] {
        assert!(text.contains(needle), "被迫降级三句缺「{needle}」");
    }
}

/// 正向（AC-3）：模块级章节唯一——有效契约且入口已声明的模块恰一个模块级章节，
/// MUST NOT 按源文件拆章。
#[test]
fn 测试设计规划者模块级章节唯一() {
    let text = prompt_text("test-design-planner");
    for needle in [
        "入口已声明的模块恰一个模块级章节",
        "MUST NOT 按源文件拆章",
        "模块内文件 MUST NOT 另立文件级章节",
    ] {
        assert!(text.contains(needle), "模块级章节唯一缺「{needle}」");
    }
}

/// 边界（AC-3）：无测试变更三件套（修改意图 / 公开面未变的证据 / 保留的既有测试）在位，
/// 公开面实际变化时仍 MUST 更新测试；取数面只到接口定义与源公开导出。
#[test]
fn 测试设计规划者无测试变更三件套与取数面边界() {
    let text = prompt_text("test-design-planner");
    for needle in [
        "无测试变更",
        "公开面不变",
        "`design.md` 的修改意图",
        "公开面未变的证据",
        "保留的既有测试",
        "公开面实际变化时仍 MUST 更新测试",
    ] {
        assert!(text.contains(needle), "无测试变更三件套缺「{needle}」");
    }
    let line = line_with("test-design-planner", "取数面只到接口定义");
    assert!(
        line.contains("生成物") && line.contains("MUST NOT 进入本相位的取数面"),
        "取数面边界句在位：{line}"
    );
    assert!(
        !text.contains("archi_contract"),
        "零契约产物工具承诺（生成物归测试生成相位）"
    );
}

/// 异常（AC-3 / AC-4）：旧「模块根」形态三串零残留；标题形态句恰一处（模块 FQN / 源文件
/// 两形态，只改口径不拆标题）。
#[test]
fn 测试设计规划者旧形态零残留与标题唯一() {
    let text = prompt_text("test-design-planner");
    for retired in ["同一模块根可出现多次", "左侧写模块根路径", "模块根"] {
        assert!(!text.contains(retired), "旧形态零残留「{retired}」");
    }
    assert_eq!(
        text.matches("### <左侧> -> <测试文件>").count(),
        1,
        "标题形态句恰一处（模块 FQN / 源文件两形态）"
    );
}

/// 边界（AC-4）：工具行按词保留两句只读工具句，矩阵位不变，字段名零复述。
#[test]
fn 测试设计规划者工具行与字段名纪律() {
    let text = prompt_text("test-design-planner");
    for piece in [
        "额外可用只读工具 `archi_search`（发现）",
        "`archi_detail`（定位）",
    ] {
        assert!(text.contains(piece), "工具行按词保留：「{piece}」");
    }
    assert_eq!(
        prompt_matrix_bits("test-design-planner"),
        [true, true, true, false, false, false, false, false],
        "矩阵位不变（`archi_detail` + `archi_search` + `archi_resolve`）"
    );
    for repeated in ["entry", "resolvedEntry"] {
        assert!(!text.contains(repeated), "零字段名复述「{repeated}」");
    }
}

/// 正向（AC-5）：T2 与 T8-U1 同源改按粒度判——T2 两分支措辞、T8-U1 括注逐字在位，
/// 「两者同判」旧口径零残留。
#[test]
fn 测试设计评估者按粒度判同源() {
    let text = prompt_text("test-design-evaluator");
    let t2 = line_with("test-design-evaluator", "| T2 |");
    for needle in ["`被测文件或模块`", "双向没有缺失", "**左侧按粒度判**"] {
        assert!(t2.contains(needle), "T2 判据缺「{needle}」：{t2}");
    }
    for branch in ["模块级章节的左侧为模块 FQN", "文件级章节的左侧为文件路径"]
    {
        assert!(t2.contains(branch), "T2 两分支缺「{branch}」：{t2}");
    }
    let t8 = line_with("test-design-evaluator", "| T8-U1 |");
    for needle in [
        "左侧按粒度判（模块级 = 模块 FQN / 文件级 = 文件路径）",
        "模块级 = 模块 FQN",
        "文件级 = 文件路径",
    ] {
        assert!(t8.contains(needle), "T8-U1 判据缺「{needle}」：{t8}");
    }
    assert!(!t8.contains("两者同判"), "T8-U1 零「两者同判」旧口径");
    assert!(
        text.contains("**左侧按粒度判**")
            && text.contains("左侧按粒度判（模块级 = 模块 FQN / 文件级 = 文件路径）"),
        "T2 与 T8-U1 的按粒度判同源"
    );
}

/// 正向 + 异常（AC-5）：T12 / T13 / T14 三行与判据在场，且各恰一行、都落在 `## Check List` 段内
/// （写进 `### T8 格式检查详细项` 子表会让段落集合与全文边界集合的相等失守）。
#[test]
fn 测试设计评估者新增三项在场且只落清单段() {
    let text = prompt_text("test-design-evaluator");
    let t12 = line_with("test-design-evaluator", "| T12 |");
    for needle in [
        "模块级章节唯一",
        "入口已声明的模块恰一个模块级章节",
        "MUST NOT 按源文件拆章",
        "模块内文件",
        "无测试变更",
    ] {
        assert!(t12.contains(needle), "T12 判据缺「{needle}」：{t12}");
    }
    let t13 = line_with("test-design-evaluator", "| T13 |");
    for needle in [
        "测试文件与入口同级",
        "lib.rs → lib_test.rs",
        "入口未声明",
        "MUST NOT 出模块级章节",
        "main.rs",
    ] {
        assert!(t13.contains(needle), "T13 判据缺「{needle}」：{t13}");
    }
    let t14 = line_with("test-design-evaluator", "| T14 |");
    for needle in [
        "`design.md` 与接口协议一致",
        "公共函数 / API",
        "新增 / 修改",
        "为空 / 缺失时本条 pass",
    ] {
        assert!(t14.contains(needle), "T14 判据缺「{needle}」：{t14}");
    }
    let check_list = text
        .split("## Check List")
        .nth(1)
        .unwrap_or_else(|| panic!("`## Check List` 段应在位"));
    for id in ["| T12 |", "| T13 |", "| T14 |"] {
        assert_eq!(
            text.lines()
                .filter(|line| line.trim_start().starts_with(id))
                .count(),
            1,
            "{id} 起首的行恰 1 行"
        );
        assert!(
            check_list
                .lines()
                .any(|line| line.trim_start().starts_with(id)),
            "{id} 落在 `## Check List` 段内"
        );
    }
}

/// 修改 + 回归（AC-5）：清单口径换为 `T1–T14`、旧口径 `T1–T11` 零命中；T1 / T3–T11 逐行
/// 保留、T10 / T11 既有判据在位，`checklist_entries` 随之取 14 项、ID 序列 T1…T14。
#[test]
fn 测试设计评估者清单口径换面与项数随动() {
    let prompt = evaluator_prompt_of("test-design");
    assert!(
        prompt.matches("T1–T14").count() >= 1,
        "过程 4 的清单项数口径随 T12 / T13 / T14 扩位"
    );
    assert!(!prompt.contains("T1–T11"), "旧口径 T1–T11 零残留");
    for id in ["T1", "T3", "T4", "T5", "T6", "T7", "T8", "T9", "T10", "T11"] {
        assert!(
            prompt.contains(&format!("| {id} |")),
            "T1 / T3–T11 逐行保留：缺 {id}"
        );
    }
    for needle in [
        "schema 的每个 `x-function` 键",
        "每个非纯 `$ref` 的 `$defs` 类型",
        "判据取引擎的接口面读数",
    ] {
        assert!(prompt.contains(needle), "T10 既有判据保留：缺「{needle}」");
    }
    for needle in [
        "`design.md` 变更清单",
        "由桌面端检查工具承接",
        "不构成落地证据",
    ] {
        assert!(prompt.contains(needle), "T11 既有判据保留：缺「{needle}」");
    }
    let entries = crate::model::checklist_entries(prompt);
    assert_eq!(
        entries.len(),
        14,
        "语料取数从 11 项变 14 项（T12 / T13 / T14 进入 Check List 的必然连带）"
    );
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>(),
        vec![
            "T1", "T2", "T3", "T4", "T5", "T6", "T7", "T8", "T9", "T10", "T11", "T12", "T13",
            "T14",
        ],
        "ID 序列逐值且有序（T1…T14）"
    );
}

/// 异常（AC-5）：旧强约束四串零残留——`模块根` 一词已从 test-design evaluator 语料退场。
#[test]
fn 测试设计评估者旧强约束四串零残留() {
    let text = prompt_text("test-design-evaluator");
    for retired in [
        "左侧为文件路径或模块根路径",
        "有契约面的模块写模块根，两者同判",
        "左右两侧为文件路径",
        "模块根",
    ] {
        assert!(!text.contains(retired), "旧强约束零残留「{retired}」");
    }
}

/// 边界 + 回归（AC-5 / AC-6）：`test-design-evaluator` 仍是矩阵外 md（整篇零 archi 工具
/// 名）、零字段名复述，收口与旧输出面纪律不变。
#[test]
fn 测试设计评估者工具面零archi与收口纪律() {
    let text = prompt_text("test-design-evaluator");
    assert!(!text.contains("archi"), "矩阵外 md 整篇零 archi 字样");
    for tool in ARCHI_TOOLS {
        assert!(!text.contains(tool), "零 archi 工具名 {tool}");
    }
    assert!(
        !ARCHI_PROMPT_MATRIX
            .iter()
            .any(|(name, _)| *name == "test-design-evaluator"),
        "`test-design-evaluator` 在矩阵外（工具面由注入矩阵外置）"
    );
    assert_eq!(
        text.matches("finish_step").count(),
        1,
        "finish_step 收口指引恰一处"
    );
    assert!(
        !text.contains("最终消息输出一个 checklist JSON"),
        "旧输出面句子零命中"
    );
    for repeated in ["entry", "resolvedEntry"] {
        assert!(!text.contains(repeated), "零字段名复述「{repeated}」");
    }
}

// ===========================================================================
// 引用纪律（8 份命中 md 合计 · 只给工具名与何时用）
// ===========================================================================

/// 异常（引用纪律）：8 份命中 md 合计**零工具响应字段复述**（`modelFile` / `modelLine` /
/// `contractPath` / `schemaPath` / `generatedPath` / `fileHash` / `region` / `frontier`）、
/// **零 schema 字面词**（`$defs` / `x-function` / `$ref`——`test-design-evaluator` 的既有
/// 例外不在本批 8 份内）、**零装配占位符**（`__MCP:*` / `__DEV_TEAM_ROOT__` /
/// `__INCLUDE:*` / `__MODEL_*__`）。archi 工具只给名字与何时用，不教模型读响应形状。
///
/// `coverage` 不在本禁令面：它是 `proposal-planner` 全局视角的**设计指定读数**
/// （见该份的盘点句用例），与「复述响应字段」是两件事。
#[test]
fn 八份命中md引用纪律零字段复述() {
    let mut scanned = 0;
    for (name, _) in ARCHI_PROMPT_MATRIX {
        let text = prompt_text(name);
        scanned += 1;
        for repeated in [
            "modelFile",
            "modelLine",
            "contractPath",
            "schemaPath",
            "generatedPath",
            "fileHash",
            "region",
            "frontier",
        ] {
            assert!(
                !text.contains(repeated),
                "{name} 不复述工具响应字段 `{repeated}`"
            );
        }
        for word in ["$defs", "x-function", "$ref"] {
            assert!(!text.contains(word), "{name} 不复述 schema 字面词 `{word}`");
        }
        for token in [
            "__MCP",
            "__DEV_TEAM_ROOT__",
            "__INCLUDE",
            "__MODEL_",
            "SCAFFOLD_TEMPLATE",
        ] {
            assert!(
                !text.contains(token),
                "{name} 零装配占位符 `{token}`（工具面由注入矩阵外置）"
            );
        }
    }
    assert_eq!(scanned, 8, "命中面恰 8 份（矩阵单源）");
}

// ---------------------------------------------------------------------------
// 批二 · legacy 分支下线（9 份 prompt 单形态 / 残留零命中）
// ---------------------------------------------------------------------------

/// 清单表里以 `id` 起首的那一行（`| R2 |` 形态；缺席即红）。
fn checklist_row<'a>(text: &'a str, id: &str) -> &'a str {
    let prefix = format!("| {id} |");
    text.lines()
        .find(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("清单行 `{id}` 应在场"))
}

/// 异常（AC-7 / AC-10 · 三串精确残留校验）：14 份 prompt md 对 AC-10 的三串全零命中
/// （串面按片段拼接持有，见断言体），`legacy` 一词亦零命中（不泛搜粗词——change 记录语义
/// 的 legacy 不在 prompts）；禁写句语义仍在（`proposal-planner` 的范围段与
/// `proposal-evaluator` R2 以「一类文件级清单」承载）；`phase_table_test.rs` 自身零旧
/// legacy needle 残留（AC-9 / C5）。
#[test]
fn 九份prompt三串残留零命中() {
    let names = prompt_names();
    assert_eq!(names.len(), 14, "14 份角色 md 全量受检");
    for name in &names {
        let text = prompt_text(name);
        for banned in [
            ["legacy ", "文件模式"].concat(),
            ["### ", "实现文件"].concat(),
            ["无架构", "资产"].concat(),
            "legacy".to_owned(),
        ] {
            assert!(
                !text.contains(banned.as_str()),
                "{name} 零残留 `{banned}`（legacy 判据分支已下线）"
            );
        }
    }

    let planner = prompt_text("proposal-planner");
    for needle in ["一类文件级清单", "`### 测试文件`", "`### 不要修改`"] {
        assert!(
            planner.contains(needle),
            "`proposal-planner` 的禁写句语义仍在（缺「{needle}」）"
        );
    }
    let evaluator = prompt_text("proposal-evaluator");
    for needle in ["不得含", "`### 测试文件`", "`### 不要修改`", "混写即 fail"] {
        assert!(
            evaluator.contains(needle),
            "`proposal-evaluator` R2 的禁写判据仍在（缺「{needle}」）"
        );
    }

    let self_source = include_str!("phase_table_test.rs");
    assert!(
        !self_source.contains(&["legacy ", "文件模式"].concat()),
        "本测试文件零旧 legacy needle 残留"
    );
}

/// 修改（AC-7 / C4 · 9 份 md 语义随句删改）：逐份断言单形态改写后的句面——规划者三份的
/// legacy bullet 零命中且单形态句在场；评估者四份的 legacy 分支删空、既有判据逐字保留。
#[test]
fn 九份prompt单形态语义逐份在场() {
    let planner = prompt_text("proposal-planner");
    for needle in [
        "架构盘点（先于「变更范围」执行）",
        "「变更范围」按下述形态写",
        "### 涉及模块",
        "禁止修改模块",
        "不在本相位列测试文件（测试由 test-design 章节定义）",
        "待补登记",
        "MUST NOT 手拼路径",
    ] {
        assert!(
            planner.contains(needle),
            "`proposal-planner` 缺「{needle}」"
        );
    }
    for banned in [
        "架构盘点（模块模式",
        "二选一",
        "MUST NOT 混写",
        "模块模式（有架构资产）",
        "模块模式下，",
    ] {
        assert!(
            !planner.contains(banned),
            "`proposal-planner` 的 legacy 双形态句已删：`{banned}`"
        );
    }

    for name in ["dev-design-planner", "code-analyze-planner"] {
        let text = prompt_text(name);
        assert!(
            !text.contains(&["变更清单必须覆盖 proposal「变更范围 - ", "实现文件"].concat()),
            "{name} 的 legacy bullet 零命中"
        );
        assert!(
            text.contains("覆盖 proposal 的 `### 涉及模块` 与 AC。"),
            "{name} 的单形态范围句在场"
        );
    }

    let design_evaluator = prompt_text("dev-design-evaluator");
    let design_banned: Vec<String> = vec![
        "模块模式（proposal 有 `### 涉及模块`）".to_owned(),
        "两种模式下".to_owned(),
        ["legacy ", "文件模式"].concat(),
    ];
    for banned in &design_banned {
        assert!(
            !design_evaluator.contains(banned.as_str()),
            "`dev-design-evaluator` D10 的 legacy 分支已删：`{banned}`"
        );
    }
    let d10 = checklist_row(&design_evaluator, "D10");
    for needle in [
        "变更清单覆盖 proposal 的 `### 涉及模块` 与 AC",
        "`### 禁止修改模块` 翻译出的文件记录在 `### 禁止修改文件`",
        "tasks.md 引用的文件在变更清单中存在",
        "无归属逐条写原因",
    ] {
        assert!(d10.contains(needle), "D10 既有判据逐字保留：缺「{needle}」");
    }

    let analyze_evaluator = prompt_text("code-analyze-evaluator");
    assert!(
        !analyze_evaluator.contains(&["（legacy 为 proposal 覆盖范围）"].concat()),
        "`code-analyze-evaluator` CA9 的 legacy 分支已删"
    );
    for id in ["CA2", "CA9"] {
        let row = checklist_row(&analyze_evaluator, id);
        assert!(
            row.contains("变更清单") && row.contains("契约资产"),
            "{id} 既有判据逐字保留：{row}"
        );
    }

    let test_design_planner = prompt_text("test-design-planner");
    for needle in [
        "以 proposal 的 `### 涉及模块` 为上限",
        "契约资产核对：读 `design.md` 变更清单中的架构契约资产",
    ] {
        assert!(
            test_design_planner.contains(needle),
            "`test-design-planner` 缺「{needle}」"
        );
    }

    let test_design_evaluator = prompt_text("test-design-evaluator");
    assert!(
        test_design_evaluator.contains("in_scope = proposal `### 涉及模块` + AC。"),
        "`test-design-evaluator` T6 单形态 in_scope 句在场"
    );

    let review_evaluator = prompt_text("code-review-evaluator");
    let review_banned: Vec<String> = vec![
        ["legacy 文件", "模式的范围权威"].concat(),
        ["legacy ", "模式"].concat(),
        ["legacy", "："].concat(),
    ];
    for banned in &review_banned {
        assert!(
            !review_evaluator.contains(banned.as_str()),
            "`code-review-evaluator` 的 legacy 范围权威句已删：`{banned}`"
        );
    }
    let c8 = checklist_row(&review_evaluator, "C8");
    assert!(
        c8.contains("实际源码 diff ⊆ `design.md` 变更清单"),
        "C8 只对 `design.md` 变更清单：{c8}"
    );
    let c9 = checklist_row(&review_evaluator, "C9");
    assert!(
        c9.contains("`design.md` 的「禁止修改文件」零改动"),
        "C9 只对 `design.md`「禁止修改文件」：{c9}"
    );
}

/// 修改（AC-7 / D4）：`proposal-planner` 的模式判定判据句整句删空——`先判模式` /
/// `model.elements` / `withPath` / 旧判据串 / `模式判定读` 全零命中；全局视角句
/// （`coverage` / `gaps` 事实 + 一跳切片 + 三资产摘要）与「不展开全模型」逐字不动，且
/// `coverage` 不被误判为字段复述。
#[test]
fn 提案规划者判据句删空且全局视角不动() {
    let text = prompt_text("proposal-planner");
    for banned in [
        "先判模式".to_owned(),
        [
            "`archi_resolve` 的 `model.elements` 为 0 或 `withPath` 为 0 即 ",
            "legacy",
        ]
        .concat(),
        "model.elements".to_owned(),
        "withPath".to_owned(),
        "模式判定读".to_owned(),
    ] {
        assert!(
            !text.contains(&banned),
            "`proposal-planner` 的模式判定判据句已整句删空：`{banned}`"
        );
    }
    for needle in [
        "全局视角 = `archi_resolve` 的 `coverage` / `gaps` 事实 + 锚点收敛的一跳切片 + 切片内模块的三资产摘要",
        "MUST NOT 全量读取或逐元素取详情",
    ] {
        assert!(
            text.contains(needle),
            "全局视角句逐字不动（缺「{needle}」）"
        );
    }
}

/// 修改（AC-7 · 场景「无归属锚点是候选新模块」）：无归属锚点改判为候选新模块、只有未定
/// 拓扑进风险；新句（显式标为新增 + `kind` + 预期 `path` + 嵌套 / 顶层新增两形态 +
/// 空模型 / 已有模型两臂）逐条在场；旧句零命中。
#[test]
fn 提案规划者无归属锚点改候选新模块() {
    let text = prompt_text("proposal-planner");
    for needle in [
        "无归属锚点视为候选新模块",
        "未定拓扑才写入「风险」",
        "显式标为新增",
        "`kind`",
        "预期 path",
        "嵌套新增另给父元素 FQN",
        "顶层新增无父",
        "模型为空时全部锚点都是候选新模块",
        "模型已有元素时",
        "落在既有模块 `path` 内即沿用",
        "MUST NOT 为其新建元素",
        "`coverage` / `gaps`",
    ] {
        assert!(text.contains(needle), "`proposal-planner` 缺「{needle}」");
    }
    assert!(
        !text.contains("无归属锚点、未定拓扑写入「风险」"),
        "旧句「无归属锚点、未定拓扑写入「风险」」零命中"
    );
    assert!(
        text.contains("每个 explore 锚点 MUST 映射到既有模块、显式标为新增模块，或记入风险"),
        "锚点去向改为「既有模块 / 显式标为新增 / 风险」三态"
    );
}

/// 修改（AC-7 · 场景 proposal 范围单形态）：`proposal-evaluator` R2 改判为「变更范围单
/// 形态」（必须含 / 可含 / 不得含 / 混写即 fail 四要素），R11 收敛到 `### 涉及模块` 与
/// scenarios 无矛盾；两行都不再提 legacy 或双模式。
#[test]
fn 提案评估者R2改判与R11收敛() {
    let text = prompt_text("proposal-evaluator");
    let r2 = checklist_row(&text, "R2");
    for needle in [
        "变更范围单形态",
        "必须含 `### 涉及模块`",
        "可含 `### 禁止修改模块`",
        "不得含",
        "`### 测试文件`",
        "`### 不要修改`",
        "混写即 fail",
    ] {
        assert!(r2.contains(needle), "R2 改判缺「{needle}」：{r2}");
    }
    let r11 = checklist_row(&text, "R11");
    assert!(
        r11.contains("`### 涉及模块` 与 spec 的 scenarios 无矛盾"),
        "R11 收敛到单形态范围核对：{r11}"
    );
    let banned_set: Vec<String> = vec![
        "模块模式的".to_owned(),
        ["legacy 的", "文件范围"].concat(),
        ["legacy ", "文件模式"].concat(),
    ];
    for banned in &banned_set {
        assert!(
            !text.contains(banned.as_str()),
            "`proposal-evaluator` 不再提双模式：`{banned}`"
        );
    }
}
