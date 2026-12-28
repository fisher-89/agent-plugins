use crate::protocol::decision::{CandidateReport, DecisionInput};
use crate::protocol::prompt::{
    decision_prompt, evaluator_prompt, merge_conflict_prompt, spec_sync_prompt,
};
use workflow::model::{ChecklistItem, Verdict};
use workflow::write::{BacktrackOption, BacktrackWindowEntry};

#[test]
fn evaluator_prompt协议附录改指finish_step与红线() {
    let phase_prompt = "Evaluate implement phase for change \"c\".";
    let prompt = evaluator_prompt(phase_prompt);

    // 协议附录：落账归属红线（不写任何落账数据）+ 「调 finish_step 收口」；
    // 不再定义 JSON 形状
    assert!(prompt.contains("## 输出协议"), "附录段在场");
    assert!(
        prompt.contains("评估落账由桌面编排代写"),
        "落账归属红线在场"
    );
    assert!(
        prompt.contains("workflow.json"),
        "落账数据禁写面（workflow.json）显式点名"
    );
    assert!(
        prompt.contains("`finish_step`"),
        "收口方式为调用 finish_step 工具"
    );
    assert!(prompt.contains("2000"), "report 上限约定在场");
    assert!(
        !prompt.contains("\"checklist\"") && !prompt.contains("```json"),
        "MUST NOT 再定义 checklist JSON 形状（形状归工具 schema）"
    );
    assert!(
        !prompt.contains("\"phase\"")
            && !prompt.contains("\"attempt\"")
            && !prompt.contains("\"skipped\""),
        "MUST NOT 要求 phase / attempt / skipped 回声（walker 按 provenance 盖戳）"
    );
    // 静态角色知识主体逐字节保真：仅 append 协议附录（零重写 / 零插值）
    assert_eq!(
        prompt,
        format!("{phase_prompt}{}", evaluator_prompt("")),
        "phase_prompt 逐字节保真（仅追加协议附录）"
    );
}

/// 决策输入 fixture 构造器（逐用例按需覆写字段）。
fn decision_input(overrides: DecisionInput) -> DecisionInput {
    overrides
}

/// 回溯白名单项 fixture（id + 表内特性描述 + 真实声明产物清单；产物清单取
/// `phase_table` 同名相位的 `artifact_manifest`，与写面 `backtrack_options`
/// 下发形态同源——用例断言的是真实决策 prompt 的形状，不是退化占位）。
fn allowed_phase(phase: &str, description: &str) -> BacktrackOption {
    let table = workflow::write::phase_table("requirement").expect("requirement 表可达");
    let artifacts = table
        .iter()
        .find(|def| def.id == phase)
        .map(|def| def.artifact_manifest.to_vec())
        .unwrap_or_default();
    BacktrackOption {
        phase: phase.to_owned(),
        description: description.to_owned(),
        artifacts,
    }
}

/// 零声明产物的白名单项 fixture（`test-gen` / `code-review` 等相位形态；渲染为
/// 「无声明产物」）。
fn allowed_phase_without_artifacts(phase: &str, description: &str) -> BacktrackOption {
    BacktrackOption {
        phase: phase.to_owned(),
        description: description.to_owned(),
        artifacts: Vec::new(),
    }
}

/// 覆写产物清单的白名单项 fixture（产物段渲染用例面）。
fn allowed_phase_with_artifacts(
    phase: &str,
    description: &str,
    artifacts: &[(&'static str, &'static str, &'static str)],
) -> BacktrackOption {
    BacktrackOption {
        phase: phase.to_owned(),
        description: description.to_owned(),
        artifacts: artifacts
            .iter()
            .map(|(kind, path, title)| workflow::write::ArtifactSpec { kind, path, title })
            .collect(),
    }
}

fn base_input() -> DecisionInput {
    DecisionInput {
        phase: "test-gen".to_owned(),
        attempt: 3,
        change: "demo-change".to_owned(),
        fail_checklist: vec![ChecklistItem {
            item: "覆盖 test-design 全行".to_owned(),
            pass: false,
            evidence: "缺失废弃行承接".to_owned(),
        }],
        fail_report: "## 失败用例明细\n\nexpected '[]' to equal '[a]'".to_owned(),
        allowed: vec![
            allowed_phase("proposal", "需求提案与规格说明"),
            allowed_phase("dev-design", "详细设计与任务拆解"),
        ],
        candidates: vec![CandidateReport {
            phase: "dev-design".to_owned(),
            verdict: Some(Verdict::Pass),
            report: Some("设计与任务拆解齐备".to_owned()),
        }],
        backtrack_window: Vec::new(),
    }
}

/// `decision_prompt` 段落结构（正向，单值）：失败清单 / 可回溯白名单 / 候选
/// 报告 / 失败相位报告 / 报告文件五段在场；协议段恰列 backtrack / stop 两动作
/// + 一句 ask 工具指路，且不含 `{"action": "retry"}` 行（退役动作零泄漏）。
#[test]
fn decision_prompt五段在场与两动作协议() {
    let prompt = decision_prompt(&base_input());

    for section in [
        "## 失败清单",
        "## 可回溯白名单",
        "## 候选相位最近一次评估报告",
        "## 失败相位报告",
        "## 报告文件",
    ] {
        assert!(prompt.contains(section), "段 {section} 在场");
    }
    // 相位信封 + fail checklist 行 + 候选行
    assert!(
        prompt.contains("test-gen") && prompt.contains("3"),
        "失败相位信封（相位 id 与 attempt）在场"
    );
    assert!(
        prompt.contains("- 覆盖 test-design 全行：缺失废弃行承接"),
        "fail checklist 行（item + evidence）在场"
    );
    assert!(
        prompt.contains("设计与任务拆解齐备") && prompt.contains("pass"),
        "候选相位最近一次评估报告（verdict + report）在场"
    );
    // 两动作协议：工具协议形态（动作名逐条在案），退役 retry 行零残留
    for action in ["backtrack", "stop"] {
        assert!(
            prompt.contains(&format!("`{action}`")),
            "协议行含动作 {action}"
        );
    }
    assert!(
        prompt.contains("finish_step"),
        "协议段要求经 finish_step 提交动作"
    );
    assert!(
        !prompt.contains("\"action\": \"retry\""),
        "退役 retry 动作行零残留"
    );
    assert!(
        !prompt.contains("{\"action\": \"backtrack\"") && !prompt.contains("```json"),
        "MUST NOT 再定义决策 JSON 形状（形状归工具 schema）"
    );
    assert!(prompt.contains("500"), "reason ≤500 约定在场");
    assert!(
        prompt.contains("白名单"),
        "越权红线说明在场（目标须取白名单）"
    );
    assert!(
        prompt.contains("红线") && prompt.contains("拒绝"),
        "拒绝语义在场"
    );
}

/// `decision_prompt` 失败报告段（正向，单值）：「失败相位报告」段渲染
/// `input.fail_report` 原文（500 字符长文逐字在内）；「报告文件」段含 `read`
/// 与 `reports/test/summary.json`、突变段级 / 归并报告指引。
#[test]
fn decision_prompt失败报告段原文与读报告指引() {
    let fail_report = format!("## 失败明细\n\n{}", "明细行 abcdefghij\n".repeat(60));
    assert!(fail_report.chars().count() > 500);
    let prompt = decision_prompt(&decision_input(DecisionInput {
        fail_report: fail_report.clone(),
        ..base_input()
    }));

    assert!(
        prompt.contains(&fail_report),
        "fail_report 原文逐字渲染（不二次拼装）"
    );
    let section = prompt
        .split("## 失败相位报告")
        .nth(1)
        .expect("失败相位报告段在场");
    assert!(
        section.contains("明细行 abcdefghij"),
        "报告正文落在「失败相位报告」段内"
    );

    assert!(prompt.contains("`read`"), "读报告工具指引在场（read）");
    assert!(
        prompt.contains("reports/test/summary.json"),
        "test-execution 报告路径指引在场"
    );
    assert!(
        prompt.contains("段级") && prompt.contains("归并报告"),
        "突变段级 / 归并报告指引在场"
    );
    assert!(
        prompt.contains("有界") && prompt.contains("不得要求内联"),
        "决策输入有界声明在场"
    );
}

/// `decision_prompt` 白名单自注记（正向，表驱动两形态）：`allowed` 含 `phase`
/// 自身时该条目追加「（= 重做本相位）」，其余条目零注记（两两对照）。
#[test]
fn decision_prompt白名单自注记两形态() {
    // 形态一：白名单自含（可重做相位 → 重做本相位注记）
    let self_included = decision_prompt(&decision_input(DecisionInput {
        phase: "implement".to_owned(),
        allowed: vec![
            allowed_phase("proposal", "需求提案与规格说明"),
            allowed_phase("dev-design", "详细设计与任务拆解"),
            allowed_phase("implement", "代码实现"),
        ],
        ..base_input()
    }));
    assert!(
        self_included.contains("- implement（代码实现）（= 重做本相位）"),
        "自含条目在特性描述后追加注记: {self_included}"
    );
    assert!(
        self_included.contains(
            "- proposal（需求提案与规格说明）：`proposal.md`（提案）、`specs/**`（规格）\n"
        ) && self_included.contains(
            "- dev-design（详细设计与任务拆解）：`design.md`（开发设计）、`tasks.md`（任务拆分）\n"
        ),
        "其余条目携描述与真实声明产物且零注记"
    );
    assert!(
        !self_included.contains("- proposal（需求提案与规格说明）（= 重做本相位）"),
        "非自身条目不得误注记"
    );

    // 形态二：白名单不含自身（零 agent 步相位）→ 零注记
    let not_included = decision_prompt(&decision_input(DecisionInput {
        phase: "test-execution".to_owned(),
        allowed: vec![allowed_phase("test-gen", "测试代码生成")],
        ..base_input()
    }));
    assert!(
        !not_included.contains("（= 重做本相位）"),
        "白名单不含自身 → 零注记"
    );
    assert!(
        not_included.contains("- test-gen（测试代码生成）：无声明产物\n"),
        "test-gen 零声明产物（真实表项）：{not_included}"
    );
}

/// `decision_prompt` 白名单携相位特性描述与可操作产物（正向，表驱动 3 形态）：
/// 每条白名单行渲染 `- <id>（<description>）：<产物段>`，描述与产物取白名单项
/// 随行值；描述空串退化为 id-only 行（不渲染空括号）；零声明产物相位渲染
/// 「无声明产物」。
#[test]
fn decision_prompt白名单逐条携特性描述与可操作产物() {
    // 形态一：真实表项产物（proposal.md + specs/**）与零产物相位对照
    let described = decision_prompt(&decision_input(DecisionInput {
        allowed: vec![
            allowed_phase("proposal", "需求提案与规格说明"),
            allowed_phase("code-review", "代码审查"),
        ],
        ..base_input()
    }));
    assert!(
        described.contains(
            "- proposal（需求提案与规格说明）：`proposal.md`（提案）、`specs/**`（规格）\n"
        ),
        "白名单首条携特性描述与声明产物（路径 + 标题）: {described}"
    );
    assert!(
        described.contains("- code-review（代码审查）：无声明产物\n"),
        "零声明产物相位显式标注"
    );

    // 形态二：多产物逐项渲染（「、」分隔，顺序随清单）
    let multi = decision_prompt(&decision_input(DecisionInput {
        allowed: vec![
            allowed_phase("dev-design", "详细设计与任务拆解"),
            allowed_phase_with_artifacts(
                "test-design",
                "测试设计",
                &[
                    ("markdown-doc", "a.md", "甲"),
                    ("markdown-doc", "b.md", "乙"),
                ],
            ),
        ],
        ..base_input()
    }));
    assert!(
        multi.contains(
            "- dev-design（详细设计与任务拆解）：`design.md`（开发设计）、`tasks.md`（任务拆分）\n"
        ),
        "内置多产物逐项出线"
    );
    assert!(
        multi.contains("- test-design（测试设计）：`a.md`（甲）、`b.md`（乙）\n"),
        "覆写多产物逐项出线"
    );

    // 形态三：描述空串 → id-only 行，不渲染空括号
    let bare = decision_prompt(&decision_input(DecisionInput {
        allowed: vec![allowed_phase_without_artifacts("proposal", "")],
        ..base_input()
    }));
    assert!(
        bare.contains("- proposal：无声明产物\n"),
        "空描述退化为 id-only 行: {bare}"
    );
    assert!(!bare.contains("- proposal（）"), "空描述不得渲染空括号");
}

/// `decision_prompt` 空 / 超长报告（边界，参数化 3 形态）：`fail_report` 空串
/// → 「（无报告文本）」；恰 2000 字符原样；直构 3000 字符异常输入 → 原样插值
/// 不 panic（截断在 walker 侧单点）。
#[test]
fn decision_prompt空与超长报告三形态() {
    let empty = decision_prompt(&decision_input(DecisionInput {
        fail_report: String::new(),
        ..base_input()
    }));
    assert!(empty.contains("（无报告文本）"), "空报告占位形态");
    let section = empty
        .split("## 失败相位报告")
        .nth(1)
        .expect("失败相位报告段在场");
    assert!(section.contains("（无报告文本）"), "占位落在报告段内");

    let exact = "报".repeat(2000);
    let prompt = decision_prompt(&decision_input(DecisionInput {
        fail_report: exact.clone(),
        ..base_input()
    }));
    assert!(prompt.contains(&exact), "恰 2000 字符原样");

    let overlong = "超".repeat(3000);
    let prompt = decision_prompt(&decision_input(DecisionInput {
        fail_report: overlong.clone(),
        ..base_input()
    }));
    assert!(
        prompt.contains(&overlong),
        "3000 字符原样插值不 panic（截断在 walker）"
    );
    assert!(prompt.contains("## 报告文件"), "段结构不因超长报告破坏");
}

/// `decision_prompt` 集合面边界（边界，表驱动 5 形态）：`allowed` 空 / 单元素
/// / 50 项；`candidates` 空 / verdict 全 `None` → 段落结构稳定、占位形态一致。
#[test]
fn decision_prompt集合面边界五形态() {
    // allowed 空 + candidates 空
    let empty = decision_prompt(&decision_input(DecisionInput {
        allowed: Vec::new(),
        candidates: Vec::new(),
        ..base_input()
    }));
    for section in [
        "## 失败相位报告",
        "## 失败清单",
        "## 报告文件",
        "## 决策协议",
    ] {
        assert!(empty.contains(section), "空集形态段 {section} 仍在场");
    }

    // allowed 单元素
    let single = decision_prompt(&decision_input(DecisionInput {
        allowed: vec![allowed_phase("proposal", "需求提案与规格说明")],
        candidates: Vec::new(),
        ..base_input()
    }));
    assert!(
        single.contains("- proposal（需求提案与规格说明）"),
        "单元素白名单行在场"
    );

    // allowed 50 项（逐条出线；描述空串退化为 id-only 行）
    let many: Vec<BacktrackOption> = (0..50)
        .map(|index| allowed_phase(&format!("phase-{index}"), ""))
        .collect();
    let prompt = decision_prompt(&decision_input(DecisionInput {
        allowed: many.clone(),
        ..base_input()
    }));
    for option in &many {
        assert!(
            prompt.contains(&format!("- {}：无声明产物\n", option.phase)),
            "50 项逐条出线: {}",
            option.phase
        );
    }

    // candidates verdict 全 None（占位形态稳定）
    let none_candidates = decision_prompt(&decision_input(DecisionInput {
        candidates: vec![
            CandidateReport {
                phase: "proposal".to_owned(),
                verdict: None,
                report: None,
            },
            CandidateReport {
                phase: "dev-design".to_owned(),
                verdict: None,
                report: Some("报告正文".to_owned()),
            },
        ],
        ..base_input()
    }));
    assert!(
        none_candidates.contains("无记录") && none_candidates.contains("（无 eval report）"),
        "候选 verdict / report 缺省占位形态稳定"
    );
    assert!(
        none_candidates.contains("报告正文"),
        "单侧缺省（report 在场）逐条可辨"
    );
}

/// `decision_prompt` checklist 边界（边界，参数化 3 形态）：`fail_checklist`
/// 空 / 单条 / 含换行、emoji、`\0` 的 evidence → 段落不被破坏、条目逐条出线。
#[test]
fn decision_prompt_checklist边界三形态() {
    let empty = decision_prompt(&decision_input(DecisionInput {
        fail_checklist: Vec::new(),
        ..base_input()
    }));
    assert!(empty.contains("## 失败清单"), "空 checklist 段仍在场");
    assert!(
        !empty.contains("- 覆盖 test-design 全行"),
        "空 checklist 不虚增行"
    );

    let single = decision_prompt(&decision_input(DecisionInput {
        fail_checklist: vec![ChecklistItem {
            item: "单条".to_owned(),
            pass: false,
            evidence: "依据".to_owned(),
        }],
        ..base_input()
    }));
    assert!(single.contains("- 单条：依据"), "单条逐条出线");

    let special = decision_prompt(&decision_input(DecisionInput {
        fail_checklist: vec![
            ChecklistItem {
                item: "换行项".to_owned(),
                pass: false,
                evidence: "第一行\n第二行".to_owned(),
            },
            ChecklistItem {
                item: "emoji 项".to_owned(),
                pass: false,
                evidence: "🚀 findings: a\0b".to_owned(),
            },
        ],
        ..base_input()
    }));
    assert!(
        special.contains("第一行\n第二行") && special.contains("🚀 findings: a\0b"),
        "特殊字符 evidence 原样出线"
    );
    assert!(
        special.contains("## 可回溯白名单"),
        "后续段结构不被特殊字符破坏"
    );
}

/// `decision_prompt` 静态与确定性（异常）：组装结果零模板占位残留（`{phase}`
/// 等花括号不泄漏）；同输入重复组装逐字节一致。
#[test]
fn decision_prompt零占位残留与确定性() {
    let input = base_input();
    let prompt = decision_prompt(&input);

    for placeholder in ["{phase}", "{attempt}", "{fail_report}", "{allowed}", "{{"] {
        assert!(
            !prompt.contains(placeholder),
            "零模板占位残留: {placeholder}"
        );
    }
    assert_eq!(prompt, decision_prompt(&input), "同输入逐字节一致");
}

#[test]
fn prompt确定性_同输入重复组装逐字节一致() {
    let phase_prompt = "固定静态主体（零占位）";
    let input = DecisionInput {
        phase: "implement".to_owned(),
        attempt: 2,
        change: "demo-change".to_owned(),
        fail_checklist: vec![ChecklistItem {
            item: "项".to_owned(),
            pass: false,
            evidence: "据".to_owned(),
        }],
        fail_report: "失败明细".to_owned(),
        allowed: vec![allowed_phase("proposal", "需求提案与规格说明")],
        candidates: Vec::new(),
        backtrack_window: Vec::new(),
    };

    assert_eq!(
        evaluator_prompt(phase_prompt),
        evaluator_prompt(phase_prompt),
        "evaluator prompt 确定性"
    );
    assert!(
        evaluator_protocol_text().contains("`title`"),
        "空主体形态的协议段同样携带新字段枚举（title 在场）"
    );
    assert_eq!(
        decision_prompt(&input),
        decision_prompt(&input),
        "决策 prompt 确定性"
    );
}

// ---------------------------------------------------------------------------
// 归档 agent prompt 单点（自 archive_flow.rs 搬移：组装 / 边界 / 静态红线；
// AC-3。文本与搬移前逐字节一致的 diff 面归 code-review，行为面以组装与确定性锚定）
// ---------------------------------------------------------------------------

/// spec 同步 prompt 组装（正向）：change 名插值（name 化）+ 增量合并语义主体
///（ADDED / MODIFIED / REMOVED / RENAMED）+ 约束段（只编辑主 specs / 零 git）。
#[test]
fn spec_sync_prompt组装含change名与增量合并语义() {
    let prompt = spec_sync_prompt("demo-change");

    assert!(prompt.contains("demo-change"), "change 名插值在场");
    assert!(
        prompt.contains("openspec/changes/demo-change/specs/"),
        "delta specs 路径插值"
    );
    for semantic in [
        "## ADDED Requirements",
        "## MODIFIED Requirements",
        "## REMOVED Requirements",
        "## RENAMED Requirements",
    ] {
        assert!(prompt.contains(semantic), "增量合并语义段 {semantic} 在场");
    }
    assert!(prompt.contains("幂等"), "幂等约束在场");
    assert!(prompt.contains("## Purpose"), "capability 缺席创建指引在场");
    assert!(
        prompt.contains("只编辑 `openspec/specs/**`"),
        "主 specs 单点编辑约束在场（delta 原件零改写）"
    );
    assert!(
        prompt.contains("不执行任何 git 命令"),
        "git 面收缩（归档编排代执行收口）"
    );
}

/// spec 同步 prompt 边界（边界）：空串 / 超长（>1000 chars）/ 特殊字符
///（换行 / NUL / emoji）→ 不 panic，插值原样保留。
#[test]
fn spec_sync_prompt边界空串超长与特殊字符原样插值() {
    // 空串：静态模板照常产出（插值位为空）
    let empty = spec_sync_prompt("");
    assert!(
        empty.contains("openspec/changes//specs/"),
        "空 change 名原样插值"
    );
    assert!(
        empty.contains("## ADDED Requirements"),
        "静态主体不因空串缺席"
    );

    // 超长（>1000 chars）：原样插值不截断不 panic
    let long = "a".repeat(1200);
    let long_prompt = spec_sync_prompt(&long);
    assert!(
        long_prompt.contains(&format!("openspec/changes/{long}/specs/")),
        "超长 change 名原样插值"
    );

    // 特殊字符：换行 / NUL / emoji 原样保留
    for special in ["a\nb", "a\0b", "change-🚀-emoji", "  "] {
        let prompt = spec_sync_prompt(special);
        assert!(
            prompt.contains(&format!("openspec/changes/{special}/specs/")),
            "特殊字符 {special:?} 原样插值"
        );
    }
}

/// spec 同步 prompt 静态红线（异常）：零 `<role>` / `{{…}}` 占位、零 CLI skill
/// 溯源；MCP 面已随插件退役、不得再出现（工具面不存在，点名只会诱发幻觉调用）。
#[test]
fn spec_sync_prompt静态红线零占位零外部依赖() {
    let prompt = spec_sync_prompt("demo-change");

    assert!(
        !prompt.contains("MCP") && !prompt.contains("__TOOL_ASK_USER__"),
        "插件时代工具面已退役（零 MCP / 零 __TOOL_ASK_USER__ 字样）"
    );
    assert!(!prompt.contains("<role>"), "零 <role> 占位");
    assert!(!prompt.contains("{{"), "零 {{…}} 占位");
    assert!(!prompt.contains("skill"), "零 CLI skill 溯源");
    assert!(!prompt.contains("include_str"), "零编译期占位标记残留");
    assert!(
        prompt.contains("不读写 workflow.json"),
        "workflow.json 面为禁用声明（该路径真实可达，红线仍在）"
    );
}

/// 解冲突 prompt 组装（正向）：change 名与逐条冲突路径插值 + 解算纪律（标记
/// 裁决 / 逐文件精确 add / 清单外零改动 / 收口命令禁用）。
#[test]
fn merge_conflict_prompt组装含change名与逐条冲突路径() {
    let conflicts = vec![
        "specs/a.md".to_owned(),
        "openspec/changes/c/tasks.md".to_owned(),
    ];
    let prompt = merge_conflict_prompt("demo-change", &conflicts);

    assert!(prompt.contains("demo-change"), "change 名插值在场");
    assert!(
        prompt.contains("change/demo-change"),
        "归档分支名插值（change/<name>）"
    );
    for path in &conflicts {
        assert!(prompt.contains(path), "冲突路径逐条插值: {path}");
    }
    assert!(prompt.contains("<<<<<<<"), "冲突标记形态说明在场");
    assert!(prompt.contains("git add"), "逐文件精确 add 纪律在场");
    assert!(
        prompt.contains("禁止 `git add -A`") && prompt.contains("git commit"),
        "收口命令禁用纪律在场"
    );
    assert!(
        prompt.contains("清单外任何文件一律不动"),
        "清单外零改动约束在场"
    );
    assert!(
        !prompt.contains("MCP") && !prompt.contains("__TOOL_ASK_USER__"),
        "插件时代工具面已退役（零 MCP / 零 __TOOL_ASK_USER__ 字样）"
    );
}

/// 解冲突 prompt 边界（边界）：conflicts 空列表 / 单元素 / 超大列表；单条路径
/// 超长 / 含特殊字符 → 不 panic、逐条可辨。
#[test]
fn merge_conflict_prompt边界空列表单元素超大列表与特殊路径() {
    // 空列表：清单段为空，静态纪律照常（零 panic）
    let empty = merge_conflict_prompt("demo-change", &[]);
    assert!(empty.contains("demo-change"));
    assert!(
        empty.contains("约束（必须遵守）"),
        "静态纪律段不因空清单缺席"
    );

    // 单元素
    let single = merge_conflict_prompt("demo-change", &["a.md".to_owned()]);
    assert!(single.contains("a.md"));

    // 超大列表（128 条）：逐条透出、不截断
    let many: Vec<String> = (0..128)
        .map(|index| format!("specs/file-{index:03}.md"))
        .collect();
    let prompt = merge_conflict_prompt("demo-change", &many);
    for path in &many {
        assert!(prompt.contains(path), "超大列表逐条透出: {path}");
    }

    // 超长单条路径（>1000 chars）与特殊字符：原样保留
    let long_path = format!("{}/a.md", "d".repeat(1200));
    let special = vec![long_path.clone(), "a\nb.md".to_owned(), "🚀.md".to_owned()];
    let prompt = merge_conflict_prompt("demo-change", &special);
    assert!(prompt.contains(&long_path), "超长冲突路径原样保留");
    assert!(prompt.contains("a\nb.md"), "换行字符原样保留（逐条可辨）");
    assert!(prompt.contains("🚀.md"), "emoji 路径原样保留");
}

/// 两 prompt 确定性（回归）：同输入重复组装逐字节一致（搬移保真的行为面锚）。
#[test]
fn 归档两prompt确定性_同输入重复组装逐字节一致() {
    assert_eq!(
        spec_sync_prompt("demo-change"),
        spec_sync_prompt("demo-change")
    );
    let conflicts = vec!["specs/a.md".to_owned()];
    assert_eq!(
        merge_conflict_prompt("demo-change", &conflicts),
        merge_conflict_prompt("demo-change", &conflicts)
    );
}

// ---------------------------------------------------------------------------
// 决策 prompt 的回溯重做窗口段（AC-8 / AC-9 / AC-10）：文案与渲染只调写面单点
// （`workflow::write::backtrack_window_section`），本侧零第二份文案 / 零第二份
// 判据 / 零二次裁剪；空集整段省略。
// ---------------------------------------------------------------------------

/// 窗口记录 fixture：`from_phase` / `to_phase` 取与白名单 / 候选段任何相位 id
/// 均不重名的可辨合成串（使「零泄漏」成为可整篇断言的判据）。
fn window_entry(index: usize, reason: &str) -> BacktrackWindowEntry {
    BacktrackWindowEntry {
        from_phase: format!("phase-from-{index}"),
        from_index: 10 + index,
        to_phase: format!("phase-to-{index}"),
        to_index: index,
        reason: reason.to_owned(),
    }
}

/// 窗口条数（渲染块数的计数面）。
fn block_count(prompt: &str, needle: &str) -> usize {
    prompt.matches(needle).count()
}

/// 含指定窗口集合的决策输入（其余面取 `base_input()`）。
fn input_with_windows(windows: Vec<BacktrackWindowEntry>) -> DecisionInput {
    DecisionInput {
        backtrack_window: windows,
        ..base_input()
    }
}

/// 多条按创建序渲染（正向，单次，AC-10）：2 条窗口 → 段标题在场、两条原因按
/// 入参序各自被 `<backtrack reason>` / `</backtrack>` 定界、块间空行、渲染块数
/// == 2。
#[test]
fn decision_prompt窗口段多条按创建序渲染() {
    let windows = vec![
        window_entry(0, "设计返工：缺产物区组件"),
        window_entry(1, "需求返工：验收口径漂移"),
    ];
    let prompt = decision_prompt(&input_with_windows(windows.clone()));

    assert!(
        prompt.contains("## 回溯重做窗口"),
        "窗口段标题在场: {prompt}"
    );
    assert_eq!(
        block_count(&prompt, "<backtrack reason>"),
        2,
        "渲染块数 == 入参条数"
    );
    assert_eq!(
        block_count(&prompt, "</backtrack>"),
        2,
        "定界收尾行逐条在场"
    );
    for window in &windows {
        assert!(
            prompt.contains(&format!(
                "<backtrack reason>\n{}\n</backtrack>",
                window.reason
            )),
            "每条原因被定界块包裹: {}",
            window.reason
        );
    }
    let first = prompt.find(&windows[0].reason).expect("首条在场");
    let second = prompt.find(&windows[1].reason).expect("次条在场");
    assert!(first < second, "创建序（入参序）渲染，不重排");
    // 块间空行（两定界块以内为空行分隔，非同行拼接）
    assert!(
        !prompt.contains("</backtrack><backtrack reason>"),
        "块间不以零空白相接"
    );
}

/// 段位置断言（正向，单次，AC-10）：窗口段索引 <「失败相位报告」索引，且 >
/// 开头句索引（段序最前、紧跟开头句）。
#[test]
fn decision_prompt窗口段位置先于失败相位报告紧随开头句() {
    let prompt = decision_prompt(&input_with_windows(vec![window_entry(0, "设计返工")]));

    let opening = prompt.find("需要你做出路由决策").expect("开头句在场");
    let window_at = prompt.find("## 回溯重做窗口").expect("窗口段在场");
    let report_at = prompt.find("## 失败相位报告").expect("失败相位报告段在场");
    assert!(
        window_at < report_at,
        "窗口段在「失败相位报告」之前（{window_at} < {report_at}）"
    );
    assert!(
        opening < window_at,
        "窗口段紧跟开头句之后（{opening} < {window_at}）"
    );
    // 其余段序不变：失败清单 < 白名单 < 候选报告 < 报告文件 < 决策协议
    let order = [
        "## 失败相位报告",
        "## 失败清单",
        "## 可回溯白名单",
        "## 候选相位最近一次评估报告",
        "## 报告文件",
        "## 决策协议",
    ];
    let positions: Vec<usize> = order
        .iter()
        .map(|section| {
            prompt
                .find(section)
                .unwrap_or_else(|| panic!("段 {section} 在场"))
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "其余六段序逐条不变: {positions:?}"
    );
}

/// 文案单点跨 crate（正向，单次，AC-9）：prompt 中的窗口段片段与
/// `workflow::write::backtrack_window_section(&input.backtrack_window)` 逐字节
/// 相等（orchestration 侧零第二份文案的机械判据）。
#[test]
fn decision_prompt窗口段与写面渲染逐字节相等() {
    let input = input_with_windows(vec![
        window_entry(0, "设计返工：缺产物区组件"),
        window_entry(1, "需求返工：验收口径漂移"),
    ]);
    let prompt = decision_prompt(&input);
    let section = workflow::write::backtrack_window_section(&input.backtrack_window);

    assert!(!section.is_empty(), "非空窗口渲非空段");
    assert!(
        prompt.contains(&section),
        "prompt 内窗口段与写面渲染产物逐字节相等（零第二份文案）"
    );
    // 标题字面量在 orchestration 侧零副本：产物片段自写面取得，非本侧拼接
    assert_eq!(
        block_count(&prompt, "## 回溯重做窗口"),
        1,
        "prompt 恰有一处窗口段标题（非两处拼接）"
    );
    // 渲染确定性：同输入两次组装 + 片段位置稳定
    assert_eq!(prompt, decision_prompt(&input), "同输入逐字节一致");
    let at = prompt.find(&section).expect("片段可定位");
    assert_eq!(
        &prompt[at..at + section.len()],
        section.as_str(),
        "定位到的片段逐字节等于写面产物"
    );
}

/// 其余段零扰动（正向，参数化迭代既有 5 段 + 2 注记）：窗口段引入后失败清单 /
/// 白名单 / 候选报告 / 失败相位报告 / 报告文件五段仍在场，协议段仍恰列
/// backtrack / stop 两动作、零退役 `retry`；白名单自注记两形态照旧。
#[test]
fn decision_prompt窗口段引入后其余段零扰动() {
    let prompt = decision_prompt(&input_with_windows(vec![window_entry(0, "设计返工")]));

    for section in [
        "## 失败清单",
        "## 可回溯白名单",
        "## 候选相位最近一次评估报告",
        "## 失败相位报告",
        "## 报告文件",
        "## 决策协议",
    ] {
        assert!(prompt.contains(section), "段 {section} 仍在场");
    }
    // 两动作协议：工具协议形态（动作名逐条在案），退役 retry 行零残留
    for action in ["backtrack", "stop"] {
        assert!(
            prompt.contains(&format!("`{action}`")),
            "协议行含动作 {action}"
        );
    }
    assert!(
        prompt.contains("finish_step"),
        "协议段要求经 finish_step 提交动作"
    );
    assert!(
        !prompt.contains("\"action\": \"retry\""),
        "退役 retry 动作行零残留"
    );
    assert!(
        !prompt.contains("{\"action\": \"backtrack\"") && !prompt.contains("```json"),
        "MUST NOT 再定义决策 JSON 形状（形状归工具 schema）"
    );
    assert!(
        prompt.contains("- 覆盖 test-design 全行：缺失废弃行承接"),
        "fail checklist 行照旧"
    );
    assert!(
        prompt.contains("设计与任务拆解齐备"),
        "候选 eval report 照旧"
    );
    assert!(
        prompt.contains("## 失败用例明细\n\nexpected '[]' to equal '[a]'"),
        "fail_report 原文照旧"
    );

    // 白名单自注记两形态：自含追加注记、不含零注记
    let self_included = decision_prompt(&DecisionInput {
        phase: "implement".to_owned(),
        allowed: vec![
            allowed_phase("proposal", "需求提案与规格说明"),
            allowed_phase("implement", "代码实现"),
        ],
        backtrack_window: vec![window_entry(0, "设计返工")],
        ..base_input()
    });
    assert!(
        self_included.contains("- implement（代码实现）（= 重做本相位）"),
        "自含条目照旧注记"
    );
    let not_included = decision_prompt(&DecisionInput {
        phase: "test-execution".to_owned(),
        allowed: vec![allowed_phase("test-gen", "测试代码生成")],
        backtrack_window: vec![window_entry(0, "设计返工")],
        ..base_input()
    });
    assert!(
        !not_included.contains("（= 重做本相位）"),
        "白名单不含自身 → 零注记照旧"
    );
}

/// 空集整段省略（异常，单次，AC-10）：`backtrack_window == []` → prompt 零窗口段
/// 字样、零空标题残留；组装结果与「窗口段引入前」逐字节等同（以既有五段 / 协议
/// / 确定性用例零改动全绿为侧证，此处以「空集片段为空串 + 零标题」承载）。
#[test]
fn decision_prompt窗口段空集整段省略() {
    let empty_section = workflow::write::backtrack_window_section(&[]);
    assert_eq!(empty_section, "", "空集片段逐字节空串（插值即省略）");

    let prompt = decision_prompt(&input_with_windows(Vec::new()));
    assert!(
        !prompt.contains("## 回溯重做窗口"),
        "空集零窗口段标题: {prompt}"
    );
    assert!(!prompt.contains("<backtrack"), "空集零定界块残留: {prompt}");
    // 段序不因空集破坏：开头句与「失败相位报告」之间恰为「变更目录」一行 +
    // 空集窗口段（零残留块；窗口段仍是最前的**段**）
    let opening = prompt.find("需要你做出路由决策").expect("开头句在场");
    let report_at = prompt.find("## 失败相位报告").expect("报告段在场");
    assert_eq!(
        &prompt[opening..report_at],
        "需要你做出路由决策。\n\
变更目录：`openspec/changes/demo-change/`（提案与变更范围见其 `proposal.md`）。\n\n",
        "空集时开头句与报告段之间只有变更目录一行（窗口段零残留）"
    );
}

/// 零二次裁剪（异常，单次，AC-10 / spec「条目数与双分支一致」）：直接构造 3 条
/// 窗口的 `DecisionInput` → 三条原因全部逐条渲染（块数 == 3）、零「另有 N 条」/
/// 「仅显示最近」类元信息——上限裁剪唯一点在写面。
#[test]
fn decision_prompt窗口段零二次裁剪() {
    let windows: Vec<BacktrackWindowEntry> = (0..3)
        .map(|index| window_entry(index, &format!("R{index}")))
        .collect();
    let prompt = decision_prompt(&input_with_windows(windows.clone()));

    assert_eq!(
        block_count(&prompt, "<backtrack reason>"),
        3,
        "3 条入参 → 3 块（本侧零裁剪）"
    );
    for window in &windows {
        assert!(
            prompt.contains(&window.reason),
            "三条原因逐条渲染: {}",
            window.reason
        );
    }
    for meta in ["另有", "仅显示最近", "更多记录", "剩余"] {
        assert!(!prompt.contains(meta), "零裁剪元信息: {meta}");
    }
    // 与写面渲染逐字节相等（零二次裁剪的机械判据：条数与内容均由写面产物决定）
    assert!(
        prompt.contains(&workflow::write::backtrack_window_section(&windows)),
        "3 条形态与写面产物逐字节相等"
    );
}

/// 零相位 id 泄漏（异常，参数化迭代 2 形态，AC-8）：fixture 的 `from_phase` /
/// `to_phase` 取与白名单 / 候选段任何相位 id 均不重名的可辨合成串 → 二者在整篇
/// prompt 零命中（「零命中」因此可整篇断言）。
#[test]
fn decision_prompt窗口段零相位id泄漏() {
    for count in [1usize, 2] {
        let windows: Vec<BacktrackWindowEntry> = (0..count)
            .map(|index| window_entry(index, &format!("原因{index}")))
            .collect();
        let prompt = decision_prompt(&input_with_windows(windows.clone()));
        for window in &windows {
            assert!(
                !prompt.contains(&window.from_phase),
                "整篇 prompt 对 from_phase \"{}\" 零命中（{count} 条形态）",
                window.from_phase
            );
            assert!(
                !prompt.contains(&window.to_phase),
                "整篇 prompt 对 to_phase \"{}\" 零命中（{count} 条形态）",
                window.to_phase
            );
            // 两个 index 以独立数字形态零泄漏（窗口段只取 reason）
            assert!(
                !prompt.contains(&format!("from_index: {}", window.from_index)),
                "零 index 元信息"
            );
        }
        // 标签行零属性（逐行断言）
        for line in prompt.lines().filter(|line| line.starts_with("<backtrack")) {
            assert_eq!(line, "<backtrack reason>", "标签行逐字、零属性");
        }
    }
}

/// 入参条数四形态（边界，参数化迭代 0 / 1 / 2 / 3）：渲染块数恒等于入参长度
///（1 条不做「退化一行」短式、3 条不被裁），段标题在场性 = 入参是否非空。
#[test]
fn decision_prompt窗口段入参条数四形态() {
    for count in 0..=3usize {
        let windows: Vec<BacktrackWindowEntry> = (0..count)
            .map(|index| window_entry(index, &format!("R{index}")))
            .collect();
        let prompt = decision_prompt(&input_with_windows(windows));
        assert_eq!(
            block_count(&prompt, "<backtrack reason>"),
            count,
            "{count} 条 → 渲染块数 == 入参数"
        );
        assert_eq!(
            block_count(&prompt, "## 回溯重做窗口"),
            if count == 0 { 0 } else { 1 },
            "{count} 条 → 段标题在场性 = 入参是否非空"
        );
        assert_eq!(
            block_count(&prompt, "</backtrack>"),
            count,
            "{count} 条 → 定界收尾行数 == 入参数"
        );
    }
}

/// 原因原文保真（边界，参数化迭代 5 形态，AC-8）：`""` / `"  R  "`（首尾空白）
/// / `"a\nb"` / `"a\0b🚀"` / 恰写面上限 1000 字符（该常量 workflow 侧
/// `pub(crate)`，本侧取不到，故以字面 1000 构造）→ 逐字在 prompt 中，不 trim 不
/// 截断不压平。
#[test]
fn decision_prompt窗口段原因原文保真五形态() {
    let long = "字".repeat(1000);
    let shapes = [
        String::new(),
        "  R  ".to_owned(),
        "a\nb".to_owned(),
        "a\0b🚀".to_owned(),
        long.clone(),
    ];
    for reason in shapes {
        let prompt = decision_prompt(&input_with_windows(vec![window_entry(0, &reason)]));
        assert!(
            prompt.contains(&format!("<backtrack reason>\n{reason}\n</backtrack>")),
            "原因原文逐字定界（不 trim / 不截断 / 不压平）: {reason:?}"
        );
        if reason.chars().count() > 1 {
            assert!(prompt.contains(&reason), "原因本体逐字在场: {reason:?}");
        }
    }
    assert!(
        prompt_contains_exact_reason(&long, 1000),
        "恰 1000 字符原因全文承接（本侧零长度门）"
    );
}

/// 1000 字符原因全文承接（原文保真的长度面判据；避免在断言消息里展开长文）。
fn prompt_contains_exact_reason(reason: &str, expected_chars: usize) -> bool {
    let prompt = decision_prompt(&input_with_windows(vec![window_entry(0, reason)]));
    prompt.contains(reason) && reason.chars().count() == expected_chars
}

/// 信封插值与窗口段并存（边界，参数化迭代 4 形态）：`attempt` 取 `0` 与
/// `u32::MAX`、`phase` 取 `""` 与超长串 → 开头句插值不受窗口段影响、不 panic、
/// 段序稳定。
#[test]
fn decision_prompt信封插值与窗口段并存() {
    let long_phase = "p".repeat(1200);
    for attempt in [0u32, u32::MAX] {
        for phase in [String::new(), long_phase.clone()] {
            let input = DecisionInput {
                phase,
                attempt,
                backtrack_window: vec![window_entry(0, "设计返工")],
                ..base_input()
            };
            let prompt = decision_prompt(&input);
            assert!(
                prompt.contains(&format!("第 {attempt} 次 attempt")),
                "attempt = {attempt} 插值原样"
            );
            assert!(
                prompt.contains("## 回溯重做窗口"),
                "窗口段在场（attempt {attempt}）"
            );
            let window_at = prompt.find("## 回溯重做窗口").expect("窗口段在场");
            let report_at = prompt.find("## 失败相位报告").expect("报告段在场");
            assert!(window_at < report_at, "段序稳定（attempt {attempt}）");
        }
    }
    // 超长 phase 原样插值（不截断）
    assert!(
        prompt_contains_phase(&long_phase),
        "1200 字符 phase 名原样插值（不 panic 不截断）"
    );
}

/// 超长 phase 名原样插值（信封插值面判据）。
fn prompt_contains_phase(phase: &str) -> bool {
    let prompt = decision_prompt(&DecisionInput {
        phase: phase.to_owned(),
        attempt: 1,
        backtrack_window: vec![window_entry(0, "R")],
        ..base_input()
    });
    prompt.contains(&format!("相位「{phase}」"))
}

/// archive 两步零窗口段（异常，参数化迭代 2 形态，AC-14 行为侧证）：
/// `spec_sync_prompt` / `merge_conflict_prompt` 产物零窗口段字样。
#[test]
fn archive两步零窗口段() {
    let spec_sync = spec_sync_prompt("demo-change");
    let merge_conflict = merge_conflict_prompt("demo-change", &["specs/a.md".to_owned()]);
    for (label, prompt) in [
        ("spec_sync_prompt", &spec_sync),
        ("merge_conflict_prompt", &merge_conflict),
    ] {
        assert!(
            !prompt.contains("## 回溯重做窗口"),
            "{label} 零窗口段标题（archive 恒在窗口外）"
        );
        assert!(!prompt.contains("<backtrack reason>"), "{label} 零定界块");
        assert!(!prompt.contains("设计返工"), "{label} 零窗口原因原文泄漏");
    }
}

// ---------------------------------------------------------------------------
// `evaluator_protocol`：删 JSON 形状块与回声禁令（AC-12 反向面）
// ---------------------------------------------------------------------------

/// 产出文本内零 JSON 形状块要素 + 零 phase / attempt / skipped 措辞。
#[test]
fn evaluator_protocol删json形状与回声禁令() {
    let prompt = evaluator_prompt("主体");
    for absent in ["\"verdict\"", "\"checklist\"", "\"report\":", "```json"] {
        assert!(!prompt.contains(absent), "JSON 形状块要素 {absent} 零命中");
    }
    for word in ["phase /", "\"phase\"", "\"attempt\"", "\"skipped\""] {
        assert!(!prompt.contains(word), "回声禁令词 {word} 零命中");
    }
    assert!(
        prompt.contains("verdict") && prompt.contains("推导"),
        "verdict 由推导的说明仍在（不是静默省略）"
    );
    assert!(prompt.contains("evidence"), "逐项 evidence 语义在场");
}

/// 拼接契约（回归锚定）：主体开头 + `\n\n---\n\n` 分隔 + 空主体不 panic。
#[test]
fn evaluator_prompt拼接契约三断言() {
    let prompt = evaluator_prompt("主体");
    assert!(prompt.starts_with("主体"), "以 phase_prompt 开头");
    assert!(
        prompt.contains("\n\n---\n\n## 输出协议"),
        "协议段以分隔符唯一动态 append"
    );

    let empty = evaluator_prompt("");
    assert!(!empty.is_empty(), "空主体产出非空（不 panic）");
    assert!(
        empty.starts_with("---") || empty.starts_with('\n'),
        "空主体只余协议段"
    );
    assert_eq!(
        empty,
        format!("{}", evaluator_protocol_text()),
        "空主体 = 纯协议段"
    );
}

/// 协议段单取（`evaluator_prompt("")` 即纯协议段）。
fn evaluator_protocol_text() -> String {
    evaluator_prompt("")
}

/// `prompt.rs` 源码（`CARGO_MANIFEST_DIR` 相对；函数切片自证用）。
fn prompt_source() -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/protocol/prompt.rs"),
    )
    .expect("读取 prompt.rs")
}

// ---------------------------------------------------------------------------
// `evaluator_protocol`：逐项字段枚举扩为四值（title 只留字段指针）
// ---------------------------------------------------------------------------

/// 字段枚举四值（正向）：`checklist 逐项需` 所在行同时含 `id` / `title` /
/// `pass` / `evidence`，且偏移序为 `id` → `title` → `pass` → `evidence`。
#[test]
fn evaluator_protocol字段枚举四值且枚举序稳定() {
    let prompt = evaluator_prompt("主体");
    let line = prompt
        .lines()
        .find(|line| line.contains("checklist 逐项需"))
        .unwrap_or_else(|| panic!("逐项字段枚举行在场: {prompt}"));
    let mut offsets = Vec::new();
    for field in ["`id`", "`title`", "`pass`", "`evidence`"] {
        let offset = line
            .find(field)
            .unwrap_or_else(|| panic!("枚举行含字段 {field}: {line}"));
        offsets.push(offset);
    }
    assert!(
        offsets.windows(2).all(|pair| pair[0] < pair[1]),
        "枚举序 id → title → pass → evidence，实际偏移 {offsets:?}: {line}"
    );
}

/// `title` 的字段指针（正向）：`title` 邻域写「同表第二列「检查项」」——只给
/// 来源指针，与 `id` 的「表首列」同形可读（取值纪律不在本处）。
#[test]
fn evaluator_protocol_title邻域含第二列与检查项指针() {
    let prompt = evaluator_prompt("主体");
    let line = prompt
        .lines()
        .find(|line| line.contains("checklist 逐项需"))
        .expect("逐项字段枚举行在场");

    let title_at = line.find("`title`").expect("枚举行含 title");
    let pass_at = line.find("`pass`").expect("枚举行含 pass");
    let pointer = &line[title_at..pass_at];
    for needle in ["第二列", "检查项"] {
        assert!(
            pointer.contains(needle),
            "title 指向 Check List {needle}（字段指针）: {pointer}"
        );
    }
    // id 的来源说明同形（表首列），两字段指针形态一致
    let id_at = line.find("`id`").expect("枚举行含 id");
    assert!(
        line[id_at..title_at].contains("表首列"),
        "id 指针为「表首列」（与 title 的「第二列」同形）: {}",
        &line[id_at..title_at]
    );
}

/// 函数体切片自证（异常）：`fn evaluator_protocol` 体「逐字」零命中（取值纪律
/// 单点在 `title.description`），且零 JSON Schema 词（形状归工具 schema）。
#[test]
fn evaluator_protocol函数体逐字零命中且不复述schema() {
    let own = prompt_source();
    let start = own.find("fn evaluator_protocol").expect("函数在位");
    let rest = &own[start..];
    let end = rest.find("\n}\n").expect("函数体收口");
    let body = &rest[..end];

    assert!(
        body.contains("checklist 逐项需"),
        "切片覆盖字段枚举条（切片边界正确）"
    );
    assert_eq!(
        body.matches("逐字").count(),
        0,
        "取值纪律单点在 title.description（函数体零「逐字」）"
    );
    for absent in ["minItems", "properties", "required"] {
        assert!(
            !body.contains(absent),
            "函数体零 JSON Schema 词 {absent}（形状归工具 schema）"
        );
    }
}

/// 措辞不重复（异常）：产出文本不带 `title.description` 的取值纪律措辞——两处
/// 各写一份即单点判据失败。
#[test]
fn evaluator_protocol不复述description取值纪律() {
    let prompt = evaluator_prompt("主体");
    for absent in ["逐字", "逐字照抄", "改写 / 省字"] {
        assert!(
            !prompt.contains(absent),
            "协议附录零取值纪律措辞 {absent}（单点在 title.description）: {prompt}"
        );
    }
}

// ---------------------------------------------------------------------------
// `decision_prompt`：删 JSON 代码块（AC-12 反向面）
// ---------------------------------------------------------------------------

/// 产出文本内零围栏 / 零 `"action":` 键面，且 `MAX_REASON_CHARS` 以数值形态提示。
#[test]
fn decision_prompt删json代码块且上限数值在场() {
    let prompt = decision_prompt(&base_input());
    assert!(!prompt.contains("```json"), "围栏零命中");
    assert!(!prompt.contains("\"action\":"), "action 键面零命中");
    assert!(
        prompt.contains(&crate::protocol::decision::MAX_REASON_CHARS.to_string()),
        "reason 上限数值仍以 500 形态提示（不退化为字面占位）"
    );
    assert!(
        !prompt.contains("<MAX_REASON_CHARS>"),
        "上限不退化为字面占位"
    );
}

// ---------------------------------------------------------------------------
// 两个 `*_fix_prompt` 退役（AC-7 / AC-8 源码自证）
// ---------------------------------------------------------------------------

#[test]
fn 两个修正prompt退役且prompt源内零残留() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/protocol/prompt.rs"),
    )
    .expect("读取 prompt.rs");
    for retired in ["verdict_fix_prompt", "decision_fix_prompt"] {
        assert!(
            !own.contains(retired),
            "prompt.rs 内 {retired} 零命中（退役面）"
        );
    }
    assert!(
        !own.contains("decision_answer_prompt"),
        "ask 应答再提示面已退役（应答不再开新一轮）"
    );
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：决策协议段的两动作 + ask 工具指路（AC-12）
// ---------------------------------------------------------------------------

/// ask 工具指路（正向，AC-12）：全文含 `ask_user_question` 字面 + 「无法裁决」
/// 语义；指路句位于协议段内（`find("决策协议") < find("ask_user_question")`）。
#[test]
fn decision_prompt含ask工具指路且落在协议段内() {
    let prompt = decision_prompt(&base_input());

    assert!(
        prompt.contains("ask_user_question"),
        "全文含工具名字面: {prompt}"
    );
    assert!(
        prompt.contains("无法裁决"),
        "含「无法裁决」语义（何时改用工具的判据）: {prompt}"
    );
    let protocol_at = prompt.find("决策协议").expect("协议段在场");
    let pointer_at = prompt.find("ask_user_question").expect("指路句在场");
    assert!(
        protocol_at < pointer_at,
        "指路句位于协议段内（协议段偏移 {protocol_at} < 指路偏移 {pointer_at}）"
    );
}

/// 形状不复述（正向，参数化）：指路句不复制 schema 形状——全文零
/// `minItems` / `properties` / `required` 一类 JSON Schema 词。
#[test]
fn decision_prompt不复述ask工具schema形状() {
    let prompt = decision_prompt(&base_input());
    for forbidden in ["minItems", "properties", "required"] {
        assert!(
            !prompt.contains(forbidden),
            "决策 prompt 零 JSON Schema 词 {forbidden}（形状归工具 schema）"
        );
    }
    // 形状由工具 schema 给出的显式说明在场
    assert!(
        prompt.contains("形状由工具 schema 给出"),
        "显式声明形状归工具 schema"
    );
}

/// 三动作残留零命中（异常，AC-12）：全文零决策动作枚举式表述、零「三选一」/
/// 「三动作」字样。
#[test]
fn decision_prompt零三动作残留() {
    let prompt = decision_prompt(&base_input());
    for forbidden in ["三动作", "三选一", "`ask`（`question`"] {
        assert!(
            !prompt.contains(forbidden),
            "决策 prompt 零三动作表述 {forbidden}"
        );
    }
    // 「两选一」表述在场（改写不是删文案）
    assert!(prompt.contains("两选一"), "协议段标题声明两选一: {prompt}");
}

/// 信封插值边界（边界，组合迭代）：`attempt` 取 `0` / `u32::MAX`、`phase` 取
/// `""` / 超长串、`fail_report` 取 `""` / 超长 → 不 panic、协议段与指路句仍逐字
/// 在场。
#[test]
fn decision_prompt信封插值边界下协议段与指路句仍在场() {
    let attempts = [0, u32::MAX];
    let phases = [String::new(), "相位".repeat(600)];
    let reports = [String::new(), "报告".repeat(600)];
    for attempt in attempts {
        for phase in &phases {
            for report in &reports {
                let mut input = base_input();
                input.attempt = attempt;
                input.phase = phase.clone();
                input.fail_report = report.clone();
                let prompt = decision_prompt(&input);
                assert!(prompt.contains("决策协议"), "协议段在场");
                assert!(prompt.contains("ask_user_question"), "指路句在场");
                assert!(prompt.contains("`backtrack`"), "backtrack 条目在场");
                assert!(prompt.contains("`stop`"), "stop 条目在场");
                assert!(
                    prompt.contains(&attempt.to_string()),
                    "attempt 逐字插值（{attempt}）"
                );
            }
        }
    }
}

/// 白名单空集（边界）：`allowed == []` → 白名单段仍渲染（空清单占位），协议段
/// 与指路句不受影响；`backtrack` 条目仍在（白名单由词表派生，不由条目数派生）。
#[test]
fn decision_prompt空白名单下协议段与指路句不受影响() {
    let mut input = base_input();
    input.allowed = Vec::new();
    let prompt = decision_prompt(&input);

    assert!(prompt.contains("可回溯白名单"), "白名单段标题仍在");
    assert!(prompt.contains("决策协议"), "协议段仍在");
    assert!(prompt.contains("ask_user_question"), "指路句仍在");
    assert!(prompt.contains("`backtrack`"), "backtrack 条目仍在");
}

/// archive 两步零 `ask_user_question`（边界，零改动回归）：归档产物不消费 ask。
#[test]
fn archive两步产物零ask工具字样() {
    let spec_sync = spec_sync_prompt("demo-change");
    let merge_conflict = merge_conflict_prompt("demo-change", &["specs/a.md".to_owned()]);
    for (label, prompt) in [
        ("spec_sync_prompt", &spec_sync),
        ("merge_conflict_prompt", &merge_conflict),
    ] {
        assert!(
            !prompt.contains("ask_user_question"),
            "{label} 不消费 ask 工具（归档面零 ask 字样）"
        );
        assert!(!prompt.contains("决策协议"), "{label} 零决策协议段");
    }
}

/// 退役面零残留（异常，源码自证，AC-12）：`prompt.rs` 全文零
/// `fn decision_answer_prompt`；反向在场：`fn decision_prompt` /
/// `fn evaluator_protocol` 仍在位。
#[test]
fn prompt_rs零decision_answer_prompt且两个既有函数在位() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/protocol/prompt.rs"),
    )
    .expect("读取 prompt.rs");
    assert!(
        !own.contains("decision_answer_prompt"),
        "prompt.rs 零 decision_answer_prompt（应答不再开新一轮）"
    );
    for kept in ["fn decision_prompt", "fn evaluator_protocol"] {
        assert!(own.contains(kept), "既有函数 {kept} 仍在位");
    }
}

// ---------------------------------------------------------------------------
// AC-10：决策 prompt 的「变更目录」一行 + 「覆盖率不足的归因框架」段
// ---------------------------------------------------------------------------

/// 含指定 change 名的决策输入（其余面取 `base_input()`）。
fn input_with_change(change: &str) -> DecisionInput {
    DecisionInput {
        change: change.to_owned(),
        ..base_input()
    }
}

/// 正向（AC-10）：`change` 为目录名 ⇒ prompt 含 `openspec/changes/<change>/` 与
/// `proposal.md` 指路；位置在开头句之后、窗口段之前（窗口仍是最前的**段**）。
#[test]
fn decision_prompt变更目录行正向() {
    let change = "archi-contract-in-change-flow";
    let prompt = decision_prompt(&DecisionInput {
        change: change.to_owned(),
        backtrack_window: vec![window_entry(0, "设计返工")],
        ..base_input()
    });
    let dir_line = format!("变更目录：`openspec/changes/{change}/`");
    assert!(prompt.contains(&dir_line), "变更目录行逐字在案：{prompt}");
    assert!(
        prompt.contains("（提案与变更范围见其 `proposal.md`）"),
        "变更目录行给出 `proposal.md` 指路：{prompt}"
    );
    assert_eq!(
        block_count(&prompt, "变更目录："),
        1,
        "变更目录行恰一处（不是段，不被重复渲染）"
    );

    let opening = prompt.find("需要你做出路由决策").expect("开头句在场");
    let dir_at = prompt.find(&dir_line).expect("变更目录行在场");
    let window_at = prompt.find("## 回溯重做窗口").expect("窗口段在场");
    assert!(
        opening < dir_at && dir_at < window_at,
        "位置：开头句 → 变更目录行 → 窗口段（{opening} / {dir_at} / {window_at}）"
    );
}

/// 异常（AC-10）：`change` 空串 ⇒ 渲染 `openspec/changes//`（原值插入、零兜底推断、零
/// panic）；UUID 形态值不被特判（不做「像 id 就换名」的猜测）。
#[test]
fn decision_prompt变更目录行空串与uuid形态不特判() {
    let empty = decision_prompt(&input_with_change(""));
    assert!(
        empty.contains("变更目录：`openspec/changes//`"),
        "空 change 原值插入（零兜底推断）：{empty}"
    );

    let uuid_like = "5c7a2e91-4b38-4d6f-a052-9e1c8b3d7f24";
    let prompt = decision_prompt(&input_with_change(uuid_like));
    assert!(
        prompt.contains(&format!("openspec/changes/{uuid_like}/")),
        "UUID 形态值原样插入（不做「像 id 就换名」的猜测）：{prompt}"
    );
    assert_eq!(
        block_count(&prompt, "openspec/changes/"),
        1,
        "只有一个目录路径（零第二份推断路径）"
    );
}

/// 边界（AC-10）：`change` 含 `\n` / emoji / `../` / 空格 / 超长 ⇒ 原样插值零清洗；
/// 窗口段仍紧随变更目录行（既有位置断言零改动）。
#[test]
fn decision_prompt变更目录行取值原样插值() {
    let long = "c".repeat(1200);
    for change in [
        "a\nb",
        "🙂-change",
        "../escape",
        "with space",
        long.as_str(),
    ] {
        let prompt = decision_prompt(&DecisionInput {
            change: change.to_owned(),
            backtrack_window: vec![window_entry(0, "R")],
            ..base_input()
        });
        assert!(
            prompt.contains(&format!("openspec/changes/{change}/")),
            "change {change:?} 原样插值（零清洗、零转义）"
        );
        let dir_at = prompt
            .find(&format!("openspec/changes/{change}/"))
            .expect("目录行在场");
        let window_at = prompt.find("## 回溯重做窗口").expect("窗口段在场");
        assert!(
            dir_at < window_at,
            "change {change:?}：窗口段仍在变更目录行之后"
        );
    }
}

/// 正向（AC-10）：`phase == "test-execution"` ⇒ 段题 `## 覆盖率不足的归因框架` 恰一处，
/// 含 ①`test-design` / ②契约写权相位（dev-design / code-analyze / proposal）/
/// ③ 同一写权相位三行与 ③ 的止损（范围外 ⇒ `stop` 且 reason 写清根因 / 影响面 / 建议）。
#[test]
fn decision_prompt归因段仅test_execution且三行俱在() {
    let prompt = decision_prompt(&DecisionInput {
        phase: "test-execution".to_owned(),
        ..base_input()
    });
    assert_eq!(
        block_count(&prompt, "## 覆盖率不足的归因框架"),
        1,
        "归因段恰一处：{prompt}"
    );
    for needle in [
        "① **用例设计遗漏**",
        "回溯 `test-design`",
        "② **文档落后于代码**",
        "③ **模块间依赖 / 接口设计不合理**",
        "回溯 **契约写权相位**",
        "test-only 的 `code-analyze`",
        "`proposal` 亦可承接",
        "`stop`，`reason` 写清根因 / 影响面 / 建议",
        "`ask_user_question`",
    ] {
        assert!(prompt.contains(needle), "归因段缺 {needle}：{prompt}");
    }
    assert!(
        prompt.contains("MUST NOT 擅自动范围外的代码"),
        "③ 的止损纪律在案：{prompt}"
    );
}

/// 异常（AC-10）：`phase` 取其它值（`implement` / `dev-design` / `code-review` /
/// `test-gen` / 空串）⇒ 零该段、零残留标题；归因段关键词零泄漏。
#[test]
fn decision_prompt归因段其它相位零注入() {
    for phase in [
        "implement",
        "dev-design",
        "code-review",
        "test-gen",
        "",
        "test-execution ",
    ] {
        let prompt = decision_prompt(&DecisionInput {
            phase: phase.to_owned(),
            ..base_input()
        });
        assert_eq!(
            block_count(&prompt, "覆盖率不足的归因框架"),
            0,
            "phase {phase:?} 零归因段标题：{prompt}"
        );
        for leak in ["用例设计遗漏", "文档落后于代码", "擅自动范围外的代码"] {
            assert!(
                !prompt.contains(leak),
                "phase {phase:?} 归因段关键词零泄漏（{leak}）：{prompt}"
            );
        }
    }
}

/// 正向（回归）：`phase == "test-design"` / `"code-analyze"` ⇒ 契约资产归因段恰一处；
/// test-design 指出责任相位是 `proposal` / `dev-design` 且重做本相位不能补落盘，
/// code-analyze 指出本相位即写权相位（重做可补落盘）；其它相位零注入。
#[test]
fn decision_prompt契约资产归因段仅test_design与code_analyze() {
    let prompt = decision_prompt(&DecisionInput {
        phase: "test-design".to_owned(),
        ..base_input()
    });
    assert_eq!(
        block_count(&prompt, "## 架构契约资产缺失的归因"),
        1,
        "契约资产归因段恰一处：{prompt}"
    );
    for needle in [
        "T11",
        "回溯白名单内的契约写权相位",
        "`proposal` / `dev-design` / `code-analyze`",
        "测试向工作流没有 `dev-design`，由 `code-analyze` 承接",
        "重做 `test-design` 不能补落盘",
        "白名单不含写权相位时 `stop`",
    ] {
        assert!(
            prompt.contains(needle),
            "契约资产归因段缺 {needle}：{prompt}"
        );
    }

    let code_analyze = decision_prompt(&DecisionInput {
        phase: "code-analyze".to_owned(),
        ..base_input()
    });
    assert_eq!(
        block_count(&code_analyze, "## 架构契约资产缺失的归因"),
        1,
        "code-analyze 契约资产归因段恰一处：{code_analyze}"
    );
    for needle in [
        "CA9",
        "本相位是 test-only 的契约写权相位",
        "回溯本相位（重做）",
        "白名单含 `proposal` 时也可回溯 `proposal`",
        "其它非写权相位不能补落盘",
    ] {
        assert!(
            code_analyze.contains(needle),
            "code-analyze 契约资产归因段缺 {needle}：{code_analyze}"
        );
    }

    for phase in [
        "test-execution",
        "implement",
        "dev-design",
        "code-review",
        "test-gen",
        "",
    ] {
        let other = decision_prompt(&DecisionInput {
            phase: phase.to_owned(),
            ..base_input()
        });
        assert_eq!(
            block_count(&other, "架构契约资产缺失的归因"),
            0,
            "phase {phase:?} 零契约资产归因段：{other}"
        );
    }
}

/// 边界（AC-10 段序）：失败相位报告 < 失败清单 < 归因段 < 可回溯白名单；段块数恰 1；
/// 既有段（窗口 / 失败清单 / 失败相位报告 / 候选 / 报告文件）内容逐字不变。
#[test]
fn decision_prompt归因段段序与既有段零扰动() {
    let prompt = decision_prompt(&DecisionInput {
        phase: "test-execution".to_owned(),
        backtrack_window: vec![window_entry(0, "设计返工")],
        ..base_input()
    });
    let window_at = prompt.find("## 回溯重做窗口").expect("窗口段在案");
    let report_at = prompt.find("## 失败相位报告").expect("报告段在案");
    let checklist_at = prompt.find("## 失败清单").expect("失败清单段在案");
    let attribution_at = prompt.find("## 覆盖率不足的归因框架").expect("归因段在案");
    let allowed_at = prompt.find("## 可回溯白名单").expect("白名单段在案");
    let candidates_at = prompt
        .find("## 候选相位最近一次评估报告")
        .expect("候选段在案");
    let report_file_at = prompt.find("## 报告文件").expect("报告文件段在案");
    assert!(
        window_at < report_at
            && report_at < checklist_at
            && checklist_at < attribution_at
            && attribution_at < allowed_at
            && allowed_at < candidates_at
            && candidates_at < report_file_at,
        "段序：窗口 → 报告 → 清单 → 归因 → 白名单 → 候选 → 报告文件（{window_at} / {report_at} / {checklist_at} / {attribution_at} / {allowed_at} / {candidates_at} / {report_file_at}）"
    );

    // 既有段内容逐字不变（取 base_input 的确定性渲染做对照；归因段只插在清单之后）
    let baseline = decision_prompt(&base_input());
    let slice = |text: &str, from: &str, to: &str| -> String {
        let start = text.find(from).expect("段首在案");
        let end = text.find(to).expect("段尾在案");
        text[start..end].to_owned()
    };
    for (from, to) in [
        ("## 失败相位报告", "## 失败清单"),
        ("## 可回溯白名单", "## 候选相位最近一次评估报告"),
        ("## 候选相位最近一次评估报告", "## 报告文件"),
        ("## 报告文件", "## 决策协议"),
    ] {
        assert_eq!(
            slice(&prompt, from, to),
            slice(&baseline, from, to),
            "既有段「{from}」内容逐字不变（归因段只插在清单之后）"
        );
    }
    // 失败清单条目（段尾被归因段顶替，故单独比对条目文本）
    for needle in ["覆盖 test-design 全行", "缺失废弃行承接"] {
        assert!(
            prompt.contains(needle) && baseline.contains(needle),
            "失败清单条目「{needle}」逐字在案"
        );
    }
}

/// 正向（AC-19）：写权分工两行对照**恒在场**——三个相位各取一次，两行逐字在案、段题
/// 恰一处；候选报告与失败清单的内容不影响该段（`allowed` / `candidates` /
/// `fail_checklist` 清空后仍在场）。
#[test]
fn decision_prompt写权分工两行恒在场() {
    for phase in ["proposal", "dev-design", "code-analyze"] {
        let prompt = decision_prompt(&DecisionInput {
            phase: phase.to_owned(),
            ..base_input()
        });
        assert_eq!(
            block_count(&prompt, "## 写权分工（缺陷类型 → 回哪个相位）"),
            1,
            "phase {phase} 的写权分工段恰一处：{prompt}"
        );
        for needle in [
            "拓扑类（缺元素 / 缺边 / kind 错）⇒ 回 proposal 补拓扑声明",
            "登记类（entry / path / apis / types / schema / doc）⇒ 回 dev-design / code-analyze",
        ] {
            assert_eq!(
                block_count(&prompt, needle),
                1,
                "phase {phase} 的两行对照各恰一次：{needle}"
            );
        }
    }

    // 内容无关：失败清单 / 候选 / 白名单皆空时两行仍在场
    let bare = decision_prompt(&DecisionInput {
        phase: "implement".to_owned(),
        fail_checklist: Vec::new(),
        candidates: Vec::new(),
        allowed: Vec::new(),
        fail_report: String::new(),
        ..base_input()
    });
    assert_eq!(
        block_count(&bare, "## 写权分工（缺陷类型 → 回哪个相位）"),
        1,
        "空输入下段仍在场：{bare}"
    );
    for needle in [
        "拓扑类（缺元素 / 缺边 / kind 错）⇒ 回 proposal 补拓扑声明",
        "登记类（entry / path / apis / types / schema / doc）⇒ 回 dev-design / code-analyze",
    ] {
        assert_eq!(
            block_count(&bare, needle),
            1,
            "空输入下两行对照各恰一次：{needle}"
        );
    }
}

/// 边界（AC-19 段序）：写权分工段落在失败清单之后、白名单之前；决策协议两动作与
/// 白名单集合逐字不变（本段只追加、不重排）。
#[test]
fn decision_prompt写权分工段序与协议零扰动() {
    let prompt = decision_prompt(&base_input());
    let checklist_at = prompt.find("## 失败清单").expect("失败清单段在案");
    let scope_at = prompt
        .find("## 写权分工（缺陷类型 → 回哪个相位）")
        .expect("写权分工段在案");
    let allowed_at = prompt.find("## 可回溯白名单").expect("白名单段在案");
    let protocol_at = prompt.find("## 决策协议").expect("协议段在案");
    assert!(
        checklist_at < scope_at && scope_at < allowed_at && allowed_at < protocol_at,
        "段序：清单 → 写权分工 → 白名单 → 协议（{checklist_at} / {scope_at} / {allowed_at} / {protocol_at}）"
    );
    for needle in ["- `backtrack`", "- `stop`"] {
        assert!(prompt.contains(needle), "两动作封闭集逐字在案：{needle}");
    }
}

/// 异常（其余 prompt 零扰动）：零 Tera / 零外部模板——`prompt.rs` 内 `tera` 零命中，
/// 动态面只剩 `format!` 插值位。
#[test]
fn decision_prompt零tera源码自证() {
    let source = include_str!("prompt.rs");
    assert!(
        !source.to_lowercase().contains("tera"),
        "MUST NOT 引入 Tera / 外部模板（动态面只有 `format!` 插值）"
    );
    assert!(
        source.contains("fn phase_attribution_section("),
        "归因段经单点函数产出（零第二份文案）"
    );
    assert_eq!(
        source.matches("## 覆盖率不足的归因框架").count(),
        1,
        "归因段文案单点（恰一处字面量）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：写权分工对照段的「与内容无关」/「单源」/「字段面零增删」（AC-19）
// ---------------------------------------------------------------------------

/// 两行对照（拓扑类 / 登记类）逐字原文——单源锚的判据常量（与 `prompt.rs` 内
/// `write_scope_attribution_section` 的同一份措辞对齐）。
const TOPOLOGY_LINE: &str = "拓扑类（缺元素 / 缺边 / kind 错）⇒ 回 proposal 补拓扑声明";
const REGISTRATION_LINE: &str =
    "登记类（entry / path / apis / types / schema / doc）⇒ 回 dev-design / code-analyze";

/// 段切片：`from`（含）到 `to`（不含）之间的字节（段序断言与逐字节比对用）。
fn section_slice(text: &str, from: &str, to: &str) -> String {
    let start = text
        .find(from)
        .unwrap_or_else(|| panic!("段头 `{from}` 应在位：{text}"));
    let end = text
        .find(to)
        .unwrap_or_else(|| panic!("段尾 `{to}` 应在位：{text}"));
    assert!(start < end, "段序：`{from}` 应在 `{to}` 之前");
    text[start..end].to_owned()
}

/// crate 内非测试源文件文本（`*_test.rs` 之外——测试侧引用字面量不算第二份副本）。
fn crate_sources() -> Vec<(String, String)> {
    fn walk(dir: &std::path::Path, prefix: &str, sources: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir)
            .expect("读取 crate src 目录失败")
            .flatten()
        {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                walk(&path, &format!("{prefix}{name}/"), sources);
                continue;
            }
            if !name.ends_with(".rs") || name.ends_with("_test.rs") || name.ends_with(".i.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("读取源文件 {} 失败：{error}", path.display()));
            sources.push((format!("{prefix}{name}"), text));
        }
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut sources: Vec<(String, String)> = Vec::new();
    walk(&dir, "", &mut sources);
    sources
}

/// 异常（AC-19 与内容无关）：候选 eval report 超长（> `MAX_REPORT_CHARS`）与多项失败清单
/// 下，两行对照仍各恰一次、段题恰一处——对照段是静态措辞，MUST NOT 依赖候选报告或失败
/// 清单的内容，段字节也不随输入伸缩。
#[test]
fn decision_prompt超长报告与多项清单下两行各一次() {
    let limit = crate::protocol::verdict::MAX_REPORT_CHARS;
    let long_report = format!(
        "## 失败用例明细\n\n{}",
        "expected '[]' to equal '[a]'\n".repeat(200)
    );
    assert!(
        long_report.chars().count() > limit,
        "夹具报告超长（> {limit} 字符，实际 {}）",
        long_report.chars().count()
    );

    let prompt = decision_prompt(&DecisionInput {
        phase: "dev-design".to_owned(),
        fail_checklist: (0..8)
            .map(|index| ChecklistItem {
                item: format!("检查项 {index}"),
                pass: false,
                evidence: format!("证据 {index}：src/alpha/lib.rs:{index}"),
            })
            .collect(),
        fail_report: long_report,
        candidates: vec![
            CandidateReport {
                phase: "test-design".to_owned(),
                verdict: Some(Verdict::Fail),
                report: Some("长".repeat(limit + 200)),
            },
            CandidateReport {
                phase: "code-analyze".to_owned(),
                verdict: None,
                report: None,
            },
        ],
        ..base_input()
    });

    assert_eq!(
        block_count(&prompt, "## 写权分工（缺陷类型 → 回哪个相位）"),
        1,
        "超长输入下对照段题仍恰一处"
    );
    for needle in [TOPOLOGY_LINE, REGISTRATION_LINE] {
        assert_eq!(
            block_count(&prompt, needle),
            1,
            "超长输入下两行对照各恰一次：{needle}"
        );
    }

    let short = decision_prompt(&base_input());
    assert_eq!(
        section_slice(
            &prompt,
            "## 写权分工（缺陷类型 → 回哪个相位）",
            "## 可回溯白名单"
        ),
        section_slice(
            &short,
            "## 写权分工（缺陷类型 → 回哪个相位）",
            "## 可回溯白名单"
        ),
        "对照段字节与短输入逐字相同（不随报告 / 清单内容伸缩）"
    );
}

/// 异常（AC-19 单源锚）：`write_scope_attribution_section` 在 `prompt.rs` 内恰一处定义 +
/// `decision_prompt` 内恰一处调用；两行字面量在 crate 内非测试文件中各恰一次（MUST NOT
/// 第二份副本 / 第二常量），零入参（不经新字段注入）。
#[test]
fn decision_prompt写权分工单源锚() {
    let source = include_str!("prompt.rs");
    assert_eq!(
        source.matches("write_scope_attribution_section(").count(),
        2,
        "一处定义 + 一处调用（零第二份副本）"
    );
    assert!(
        source.contains("fn write_scope_attribution_section() -> &'static str {"),
        "对照段是零入参纯函数（不读 `DecisionInput` 任何字段）"
    );
    assert!(
        source.contains("写权分工对照段（**与 `phase` 无关、恒注入**）"),
        "单源锚：段头 doc 点明与相位无关、恒注入"
    );

    let sources = crate_sources();
    assert!(
        sources.len() > 10,
        "非测试源文件清单非空（实际 {} 份）",
        sources.len()
    );
    for needle in [TOPOLOGY_LINE, REGISTRATION_LINE] {
        let hits: Vec<String> = sources
            .iter()
            .filter(|(_, text)| text.contains(needle))
            .map(|(name, _)| name.clone())
            .collect();
        assert_eq!(
            hits,
            vec!["protocol/prompt.rs".to_owned()],
            "两行字面量只在 `prompt.rs` 内出现一次（`{needle}` 的实际落点：{hits:?}）"
        );
        assert_eq!(
            source.matches(needle).count(),
            1,
            "单源锚：`{needle}` 在 `prompt.rs` 内恰一次"
        );
    }
    assert!(
        !source.contains("const TOPOLOGY_LINE") && !source.contains("const REGISTRATION_LINE"),
        "MUST NOT 把两行拆成第二份常量副本"
    );
    assert_eq!(
        source
            .matches("## 写权分工（缺陷类型 → 回哪个相位）")
            .count(),
        1,
        "段题字面量单点（第二份副本会在上文的两行计数里露头）"
    );
}

/// 边界（AC-19 字段面）：`DecisionInput` 八字段逐名显式构造即编译通过（零增删、零新字段
/// 注入路径）；对照段仍恒在场，`allowed_backtrack_phases` 语义不经该段扩集。
#[test]
fn decision_prompt字段面零增删() {
    let input = DecisionInput {
        phase: "code-analyze".to_owned(),
        attempt: 1,
        change: "demo-change".to_owned(),
        fail_checklist: Vec::new(),
        fail_report: String::new(),
        allowed: vec![allowed_phase("proposal", "需求提案与规格说明")],
        candidates: Vec::new(),
        backtrack_window: Vec::new(),
    };
    let prompt = decision_prompt(&input);
    for needle in [TOPOLOGY_LINE, REGISTRATION_LINE] {
        assert_eq!(
            block_count(&prompt, needle),
            1,
            "零覆写字段下两行对照仍各恰一次：{needle}"
        );
    }
    assert_eq!(
        input.allowed.len(),
        1,
        "白名单仍只由 `allowed_backtrack_phases` 决定（对照段不扩集）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：登记类清单补 `types`（六项）；拓扑类行与其余段面逐字不变
// ---------------------------------------------------------------------------

/// 旧清单串（五项）：本变更后必须零命中——漏改一处即红（R9 的同族风险）。
const STALE_REGISTRATION_LIST: &str = "登记类（entry / path / apis / schema / doc）";

/// 正向：写权分工的登记类清单为六项（`entry / path / apis / types / schema / doc`），
/// 旧五项串零命中。
#[test]
fn decision_prompt登记类清单补types() {
    let prompt = decision_prompt(&base_input());
    assert_eq!(
        block_count(
            &prompt,
            "登记类（entry / path / apis / types / schema / doc）"
        ),
        1,
        "六项清单全串恰一次：{prompt}"
    );
    assert!(
        !prompt.contains(STALE_REGISTRATION_LIST),
        "旧五项清单串零命中：{prompt}"
    );
    // `types` 只作登记字段全集的一项出现，MUST NOT 被读成已有判据
    assert!(
        !prompt.to_lowercase().contains("types finding") && !prompt.contains("types 判据"),
        "清单只是登记字段全集，零 types 判据措辞：{prompt}"
    );
}

/// 边界（同批三处）：`prompt.rs` 内登记类清单字面量恰一处，且拓扑类行仍逐字保留
/// ——两行仍是一个零入参纯函数产出的静态措辞。
#[test]
fn decision_prompt六项清单单源锚() {
    let source = include_str!("prompt.rs");
    assert_eq!(
        source.matches(REGISTRATION_LINE).count(),
        1,
        "六项清单在 `prompt.rs` 内恰一处（零第二份副本）"
    );
    assert_eq!(
        source.matches(TOPOLOGY_LINE).count(),
        1,
        "拓扑类行逐字保留且恰一处"
    );
    assert!(
        !source.contains(STALE_REGISTRATION_LIST),
        "`prompt.rs` 内旧五项清单串零命中"
    );
}

// ---------------------------------------------------------------------------
// code-review 的「变更清单遗漏」归因段（C6 / C8 复议的唯一合法出路）
// ---------------------------------------------------------------------------

/// 归因段仅 code-review 注入：本相位恰一处且在失败清单之后、白名单之前；其它相位零该段。
#[test]
fn decision_prompt清单遗漏归因段仅code_review注入() {
    const SECTION: &str = "## 变更清单遗漏的归因";
    let prompt = decision_prompt(&DecisionInput {
        phase: "code-review".to_owned(),
        ..base_input()
    });
    assert_eq!(
        block_count(&prompt, SECTION),
        1,
        "code-review 恰一处：{prompt}"
    );
    let checklist_at = prompt.find("## 失败清单").expect("失败清单段在案");
    let section_at = prompt.find(SECTION).expect("清单遗漏归因段在案");
    let allowed_at = prompt.find("## 可回溯白名单").expect("白名单段在案");
    assert!(
        checklist_at < section_at && section_at < allowed_at,
        "段序：失败清单 → 清单遗漏归因 → 白名单"
    );

    for phase in ["proposal", "dev-design", "implement", "test-execution", ""] {
        let other = decision_prompt(&DecisionInput {
            phase: phase.to_owned(),
            ..base_input()
        });
        assert_eq!(
            block_count(&other, SECTION),
            0,
            "phase {phase:?} 零清单遗漏归因段：{other}"
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更：`test-execution` 归因段的 F1–F6 归因序（A4）
// ---------------------------------------------------------------------------

/// F1–F6 归因序首行（渲染后的完整行）。
const F_ORDER_LINE: &str = "**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）→ 再疑**产码违约**（F5）→ 再疑**测试期望笔误**（F4）→ 最后是规范存疑（F6）。";

/// F5 动作约束与「不许改断言迁就实现」红线行。
const F5_RULE_LINE: &str =
    "F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`；**MUST NOT 改断言迁就实现**。";

/// 正向：`phase = "test-execution"` ⇒ prompt 含 F1–F6 四句归因序（先测试代码自身缺陷 →
/// 产码违约 → 测试期望笔误 → 规范存疑）与 F5 只允许两条动作 / 不许改断言迁就实现；
/// 既有 9 条 needle 与 `MUST NOT 擅自动范围外的代码` 逐字在场。
#[test]
fn 决策提示词测试执行F1至F6正向文本() {
    let prompt = decision_prompt(&DecisionInput {
        phase: "test-execution".to_owned(),
        ..base_input()
    });

    for needle in [
        "**先排除测试代码自身缺陷**（F1 编译 → F2 夹具 / 前置 → F3 时序）",
        "再疑**产码违约**（F5）",
        "再疑**测试期望笔误**（F4）",
        "最后是规范存疑（F6）",
        "F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`",
        "**MUST NOT 改断言迁就实现**",
        F_ORDER_LINE,
        F5_RULE_LINE,
    ] {
        assert!(
            prompt.contains(needle),
            "F1–F6 归因段缺「{needle}」：{prompt}"
        );
    }

    // 既有 9 条 needle 与止损尾句逐字在场（回归）
    for needle in [
        "① **用例设计遗漏**",
        "回溯 `test-design`",
        "② **文档落后于代码**",
        "③ **模块间依赖 / 接口设计不合理**",
        "回溯 **契约写权相位**",
        "test-only 的 `code-analyze`",
        "`proposal` 亦可承接",
        "`stop`，`reason` 写清根因 / 影响面 / 建议",
        "`ask_user_question`",
        "MUST NOT 擅自动范围外的代码",
    ] {
        assert!(
            prompt.contains(needle),
            "既有守卫 needle 逐字在场（缺「{needle}」）"
        );
    }

    // ① / ② / ③ 三根因行逐字不变
    for needle in [
        "① **用例设计遗漏** —— 契约 / 文档已描述的场景、场景异常、边界没有对应用例",
        "② **文档落后于代码** —— 契约没跟上实现",
        "③ **模块间依赖 / 接口设计不合理** —— 模块里出现了与它职责不符的判定",
    ] {
        assert!(
            prompt.contains(needle),
            "三根因行逐字不变（缺「{needle}」）"
        );
    }
}

/// 边界：字面序 F1 → F2 → F3 → F5 → F4 → F6（六 token 的 `find` 索引严格递增、F5 索引
/// < F4 索引、首括号不含 F4 且 F4 只在「再疑**测试期望笔误**（F4）」出现）；新段落在
/// ③ 止损句之后、`MUST NOT 擅自动范围外的代码。` 之前。
#[test]
fn 决策提示词测试执行F1至F6字面序与插入位置() {
    let prompt = decision_prompt(&DecisionInput {
        phase: "test-execution".to_owned(),
        ..base_input()
    });

    let mut previous = 0usize;
    for (index, token) in ["F1", "F2", "F3", "F5", "F4", "F6"].iter().enumerate() {
        let at = prompt
            .find(token)
            .unwrap_or_else(|| panic!("F 归因 token {token} 应在场：{prompt}"));
        if index > 0 {
            assert!(
                at > previous,
                "字面序应严格递增：{token} 出现在前序 token 之前"
            );
        }
        previous = at;
    }

    let f5_at = prompt.find("（F5）").expect("（F5）在案");
    let f4_at = prompt.find("（F4）").expect("（F4）在案");
    assert!(f5_at < f4_at, "F5 索引应小于 F4 索引");
    assert_eq!(prompt.matches("F4").count(), 1, "F4 只出现一次");
    let first_bracket = "（F1 编译 → F2 夹具 / 前置 → F3 时序）";
    let first_bracket_at = prompt.find(first_bracket).expect("F1–F3 首括号在案");
    assert!(
        !prompt[first_bracket_at..first_bracket_at + first_bracket.len()].contains("F4"),
        "首括号不含 F4"
    );

    // 插入位置：③ 止损句之后、`MUST NOT 擅自动范围外的代码。` 之前
    let stop_loss_at = prompt
        .find("或先经 `ask_user_question` 征询用户。")
        .expect("③ 止损句在案");
    let section_at = prompt
        .find("**先排除测试代码自身缺陷**")
        .expect("F1–F6 段首在案");
    let tail_at = prompt
        .find("MUST NOT 擅自动范围外的代码。")
        .expect("止损尾句在案");
    assert!(
        stop_loss_at < section_at && section_at < tail_at,
        "F1–F6 段落在 ③ 止损句之后、`MUST NOT 擅自动范围外的代码。` 之前（{stop_loss_at} / {section_at} / {tail_at}）"
    );
}

/// 边界：`block_count(prompt, "## 覆盖率不足的归因框架") == 1`（不新增段题）；`## ` 段题
/// 集合不新增标题；空 `fail_report` / 空 checklist / 空 allowed / 空 candidates 输入下
/// F1–F6 段落仍在场（段内容与输入内容无关）。
#[test]
fn 决策提示词测试执行段题不新增且空输入仍在场() {
    let prompt = decision_prompt(&DecisionInput {
        phase: "test-execution".to_owned(),
        fail_report: "失败报告".to_owned(),
        ..base_input()
    });
    assert_eq!(
        block_count(&prompt, "## 覆盖率不足的归因框架"),
        1,
        "归因段题恰一处"
    );
    let headings: Vec<&str> = prompt
        .lines()
        .filter(|line| line.starts_with("## "))
        .collect();
    assert_eq!(
        headings,
        vec![
            "## 失败相位报告",
            "## 失败清单",
            "## 覆盖率不足的归因框架",
            "## 写权分工（缺陷类型 → 回哪个相位）",
            "## 可回溯白名单（仅可从中选择 backtrack 目标；每项括注该相位可操作的声明产物）",
            "## 候选相位最近一次评估报告",
            "## 报告文件",
            "## 决策协议（调用 finish_step 提交两选一动作，形状由工具 schema 给出）",
        ],
        "`## ` 段题集合不新增标题"
    );

    let bare = decision_prompt(&DecisionInput {
        phase: "test-execution".to_owned(),
        fail_report: String::new(),
        fail_checklist: Vec::new(),
        allowed: Vec::new(),
        candidates: Vec::new(),
        ..base_input()
    });
    for needle in [F_ORDER_LINE, F5_RULE_LINE] {
        assert!(
            bare.contains(needle),
            "空输入下 F1–F6 仍在场（缺「{needle}」）"
        );
    }
}

/// 异常：新增段切片内 leak 三串零命中（新增文本自身不引入泄漏）；其它相位零归因段
/// 标题、零 leak 三串、零新文案泄漏。
#[test]
fn 决策提示词测试执行新增段leak三串零命中() {
    let prompt = decision_prompt(&DecisionInput {
        phase: "test-execution".to_owned(),
        ..base_input()
    });
    let start = prompt
        .find("**先排除测试代码自身缺陷**")
        .expect("F1–F6 段首在案");
    let end = prompt
        .find("MUST NOT 擅自动范围外的代码。")
        .expect("止损尾句在案");
    let slice = &prompt[start..end];
    for leak in ["用例设计遗漏", "文档落后于代码", "擅自动范围外的代码"] {
        assert!(
            !slice.contains(leak),
            "新增段切片内 leak 三串零命中（{leak}）：{slice}"
        );
    }

    for phase in [
        "implement",
        "dev-design",
        "code-review",
        "test-gen",
        "",
        "test-execution ",
    ] {
        let other = decision_prompt(&DecisionInput {
            phase: phase.to_owned(),
            ..base_input()
        });
        assert_eq!(
            block_count(&other, "覆盖率不足的归因框架"),
            0,
            "phase {phase:?} 零归因段标题"
        );
        for leak in [
            "用例设计遗漏",
            "文档落后于代码",
            "擅自动范围外的代码",
            "先排除测试代码自身缺陷",
            "MUST NOT 改断言迁就实现",
        ] {
            assert!(!other.contains(leak), "phase {phase:?} 零泄漏（{leak}）");
        }
    }
}

/// 边界（源码自证）：`include_str!("prompt.rs")` 内 `## 覆盖率不足的归因框架` 字面量恰
/// 一处、`fn phase_attribution_section(` 在场、`tera` 零命中；F1–F6 两行落在
/// `"test-execution" =>` 臂的同一 `&'static str` 字面量内（`\n\` 续行；不新增 `format!` /
/// 第二份文案 / 新段题）。
#[test]
fn prompt源F1至F6段文本单点自证() {
    let source = include_str!("prompt.rs");
    assert_eq!(
        source.matches("## 覆盖率不足的归因框架").count(),
        1,
        "归因段文案单点（恰一处字面量）"
    );
    assert!(
        source.contains("fn phase_attribution_section("),
        "归因段经单点函数产出"
    );
    assert!(!source.to_lowercase().contains("tera"), "零 Tera 外部模板");

    let arm_start = source
        .find("\"test-execution\" =>")
        .expect("test-execution 臂在场");
    let arm_end = source[arm_start..]
        .find("\"code-analyze\" =>")
        .map(|offset| arm_start + offset)
        .expect("code-analyze 臂紧随其后");
    let arm = &source[arm_start..arm_end];

    let expected_source = r#"（F1 编译 → F2 夹具 / 前置 → F3 时序）→ 再疑**产码违约**（F5）→ \
再疑**测试期望笔误**（F4）→ 最后是规范存疑（F6）。\n\
F5 只允许「按正确契约修产码」或 `stop` / `ask_user_question`；**MUST NOT 改断言迁就实现**。\n\
MUST NOT 擅自动范围外的代码。""#;
    assert!(
        arm.contains(expected_source),
        "F1–F6 两行落在同一 `&'static str` 字面量内（续行）：{arm}"
    );
    assert!(
        arm.matches("## ").count() == 1,
        "test-execution 臂内不新增段题：{arm}"
    );
    assert!(
        !arm.contains("format!("),
        "test-execution 臂内不新增 format! / 第二份文案"
    );
}
