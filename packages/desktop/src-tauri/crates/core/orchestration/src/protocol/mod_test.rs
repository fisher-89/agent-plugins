//! `mod.rs` 的入口同级 sidecar：协议模块（`decision` / `prompt` / `verdict` 公开子模块）
//! 的 7 op 与 4 具名类型回归锚（本变更零改动）。
//!
//! 零 mock：被测 op 均为纯函数（零 IO / 零子进程 / 零运行时状态），输入由结构体字面量
//! 与 `serde_json::json!` 构造。

use serde_json::json;

use crate::protocol::decision::{
    ensure_backtrack_allowed, validate_decision, CandidateReport, DecisionAction, DecisionInput,
};
use crate::protocol::prompt::{
    decision_prompt, evaluator_prompt, merge_conflict_prompt, spec_sync_prompt,
};
use crate::protocol::verdict::{validate_checklist, EvaluatorChecklist};
use workflow::model::{ChecklistItem, Verdict};
use workflow::write::BacktrackOption;

/// 决策输入夹具（逐用例按需覆写字段）。
fn base_input(phase: &str) -> DecisionInput {
    DecisionInput {
        phase: phase.to_owned(),
        attempt: 1,
        change: "demo".to_owned(),
        fail_checklist: vec![ChecklistItem {
            item: "用例设计".to_owned(),
            pass: false,
            evidence: "src/lib.rs:1".to_owned(),
        }],
        fail_report: "失败报告".to_owned(),
        allowed: vec![BacktrackOption {
            phase: "test-design".to_owned(),
            description: "测试设计".to_owned(),
            artifacts: Vec::new(),
        }],
        candidates: vec![CandidateReport {
            phase: "test-design".to_owned(),
            verdict: Some(Verdict::Pass),
            report: Some("齐备".to_owned()),
        }],
        backtrack_window: Vec::new(),
    }
}

#[test]
fn 越权回溯预校验非backtrack恒通过与白名单两类拒绝() {
    let allowed = vec![BacktrackOption {
        phase: "test-design".to_owned(),
        description: String::new(),
        artifacts: Vec::new(),
    }];

    let stop = DecisionAction::Stop {
        reason: "停".to_owned(),
    };
    assert!(
        ensure_backtrack_allowed(&stop, "test-execution", &allowed).is_ok(),
        "非 backtrack 动作恒通过"
    );

    let allowed_target = DecisionAction::Backtrack {
        to: "test-design".to_owned(),
        reason: "返工".to_owned(),
    };
    assert!(
        ensure_backtrack_allowed(&allowed_target, "test-execution", &allowed).is_ok(),
        "backtrack 目标在白名单内通过"
    );

    let self_target = DecisionAction::Backtrack {
        to: "test-execution".to_owned(),
        reason: "重做".to_owned(),
    };
    let error = ensure_backtrack_allowed(&self_target, "test-execution", &allowed)
        .expect_err("自环（目标 = 失败相位且不在白名单）拒绝");
    assert!(error.contains("不支持重做"), "自环拒绝文案：{error}");

    let foreign = DecisionAction::Backtrack {
        to: "implement".to_owned(),
        reason: "越权".to_owned(),
    };
    let error = ensure_backtrack_allowed(&foreign, "test-execution", &allowed)
        .expect_err("白名单外目标拒绝");
    assert!(
        error.contains("越权 backtrack"),
        "通用越权拒绝文案：{error}"
    );
}

#[test]
fn 决策提示词组装段面与两动作封闭集() {
    let prompt = decision_prompt(&base_input("test-execution"));
    for section in [
        "## 失败相位报告",
        "## 失败清单",
        "## 覆盖率不足的归因框架",
        "## 可回溯白名单",
        "## 候选相位最近一次评估报告",
        "## 报告文件",
        "## 决策协议",
    ] {
        assert!(prompt.contains(section), "段 {section} 在场");
    }
    for needle in ["`backtrack`", "`stop`", "finish_step", "ask_user_question"] {
        assert!(prompt.contains(needle), "协议段含 {needle}");
    }
}

#[test]
fn 评估者提示词仅追加输出协议附录() {
    let prompt = evaluator_prompt("基础主体");
    assert!(prompt.starts_with("基础主体"), "静态主体逐字节保真");
    assert_eq!(
        prompt,
        format!("基础主体{}", evaluator_prompt("")),
        "仅追加协议附录"
    );
    for needle in ["## 输出协议", "finish_step", "workflow.json", "2000"] {
        assert!(prompt.contains(needle), "附录含 {needle}");
    }
}

#[test]
fn 解冲突提示词含change名与冲突清单() {
    let prompt = merge_conflict_prompt("demo", &["src/a.rs".to_owned(), "src/b.rs".to_owned()]);
    for needle in [
        "demo",
        "src/a.rs",
        "src/b.rs",
        "只编辑上面清单内的文件",
        "<<<<<<< / ======= / >>>>>>>",
    ] {
        assert!(prompt.contains(needle), "解冲突提示词含 {needle}");
    }
}

#[test]
fn 同步提示词含change名与增量合并语义() {
    let prompt = spec_sync_prompt("demo");
    for needle in [
        "demo",
        "ADDED Requirements",
        "MODIFIED Requirements",
        "REMOVED Requirements",
        "RENAMED Requirements",
        "只编辑 `openspec/specs/**`",
    ] {
        assert!(prompt.contains(needle), "同步提示词含 {needle}");
    }
}

#[test]
fn 决策参数校验动作封闭集与必填与长度门() {
    let error = validate_decision(&json!({"action": "retry"})).expect_err("非法 action 拒绝");
    assert!(error.contains("action"), "文案含字段 action：{error}");

    let error = validate_decision(&json!({"action": "backtrack", "reason": "r"}))
        .expect_err("backtrack 缺 to 拒绝");
    assert!(error.contains("to"), "文案含字段 to：{error}");

    let long = "x".repeat(501);
    let error =
        validate_decision(&json!({"action": "stop", "reason": long})).expect_err("reason 超长拒绝");
    assert!(error.contains("超长"), "文案含超长：{error}");

    let ok = validate_decision(&json!({
        "action": "backtrack",
        "to": "test-design",
        "reason": "返工"
    }))
    .expect("合法 backtrack 通过");
    assert_eq!(
        ok,
        DecisionAction::Backtrack {
            to: "test-design".to_owned(),
            reason: "返工".to_owned(),
        },
        "backtrack 动作解析形状逐字"
    );
}

#[test]
fn 评估清单校验形状与推导verdict() {
    let prompt =
        "## Check List\n\n| ID | 检查项 | 判断依据 |\n|---|---|---|\n| T1 | 要求一 | 依据 |\n";
    let args = json!({
        "report": "结论",
        "verdict": "fail",
        "items": [{"id": "T1", "title": "要求一", "pass": true, "evidence": "a.rs:1"}]
    });
    let value = validate_checklist(&args, prompt).expect("合法清单通过");
    assert_eq!(
        value.verdict,
        Verdict::Pass,
        "verdict 由 checklist 推导（模型传入 verdict 忽略）"
    );
    assert_eq!(value.checklist.len(), 1, "清单映射一项");
    assert_eq!(value.checklist[0].item, "要求一", "item 取静态清单权威正文");

    let error = validate_checklist(&json!({"report": "结论"}), prompt).expect_err("缺 items 拒绝");
    assert!(error.contains("items"), "文案含字段 items：{error}");
}

#[test]
fn CandidateReport类型形状回归() {
    let candidate = CandidateReport {
        phase: "dev-design".to_owned(),
        verdict: Some(Verdict::Fail),
        report: None,
    };
    assert_eq!(candidate.phase, "dev-design", "phase 字段在");
    assert_eq!(candidate.verdict, Some(Verdict::Fail), "verdict 字段在");
    assert_eq!(candidate.report, None, "report 字段在");
}

#[test]
fn DecisionAction枚举两值线格式回归() {
    let stop = serde_json::to_value(DecisionAction::Stop {
        reason: "停".to_owned(),
    })
    .expect("stop 序列化");
    assert_eq!(
        stop,
        json!({"action": "stop", "reason": "停"}),
        "Stop 线形式为 action=stop"
    );

    let backtrack = serde_json::to_value(DecisionAction::Backtrack {
        to: "test-design".to_owned(),
        reason: "返工".to_owned(),
    })
    .expect("backtrack 序列化");
    assert_eq!(
        backtrack,
        json!({"action": "backtrack", "to": "test-design", "reason": "返工"}),
        "Backtrack 线形式为 action=backtrack"
    );
}

#[test]
fn DecisionInput八字段有界输入回归() {
    let input = base_input("test-execution");
    assert_eq!(input.phase, "test-execution", "phase 字段");
    assert_eq!(input.attempt, 1, "attempt 字段");
    assert_eq!(input.change, "demo", "change 字段");
    assert_eq!(input.fail_checklist.len(), 1, "fail_checklist 字段");
    assert_eq!(input.fail_report, "失败报告", "fail_report 字段");
    assert_eq!(input.allowed.len(), 1, "allowed 字段");
    assert_eq!(input.candidates.len(), 1, "candidates 字段");
    assert!(input.backtrack_window.is_empty(), "backtrack_window 字段");
}

#[test]
fn EvaluatorChecklist三字段闭合结构回归() {
    let structure = EvaluatorChecklist {
        verdict: Verdict::Fail,
        report: "结论".to_owned(),
        checklist: vec![ChecklistItem {
            item: "要求一".to_owned(),
            pass: false,
            evidence: "a.rs:1".to_owned(),
        }],
    };
    assert_eq!(structure.verdict, Verdict::Fail, "verdict 字段");
    assert_eq!(structure.report, "结论", "report 字段");
    assert_eq!(structure.checklist.len(), 1, "checklist 字段");
}
