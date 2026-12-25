// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Orchestration.Protocol 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/orchestration/src/protocol/mod.rs 写 `#[path = "mod.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 候选相位最近一次 eval report（决策有界输入的第三面）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CandidateReport {
    pub phase: String,
    /// 形状留白（`Option<Verdict>`）
    pub verdict: Option<serde_json::Value>,
    pub report: Option<String>,
}

/// 决策动作封闭集（线形态见 `finish.rs` 的 decision 形态 parameters）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum DecisionAction {
    /// 白名单内自主回溯
    Backtrack,
    /// 受控终止 run
    Stop,
}

/// 决策有界输入。 字段面是**有界契约**（零增删）：prompt 侧恒注入的「写权分工（缺陷类型 → 回哪个 相位）」对照段在 [`crate::prompt::decision_prompt`] 装配，不读本结构之外的事实、 MUST NOT 成为白名单来源（回溯目标仍只由 `allowed` 决定）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct DecisionInput {
    /// 失败相位 id
    pub phase: String,
    /// 失败 attempt 号
    pub attempt: u32,
    /// change **目录名**（`openspec/changes/<change>/` 的 `<change>`；取值链单处 = `build_decision_input` 取 `ChangeDetail.name`）。**MUST NOT 用 `change_id`**—— 那是 UUID 形态的身份锚，拼出的路径不存在。用途只补路径、不预抽内容。
    pub change: String,
    /// fail checklist（fail 项 + evidence）
    pub fail_checklist: Vec<serde_json::Value>,
    /// 失败条目 `report` 原文（升格落账写入的完整明细，有界 ≤ [`MAX_REPORT_CHARS`](crate::verdict::MAX_REPORT_CHARS)）——决策 prompt 「失败相位报告」段的唯一来源
    pub fail_report: String,
    /// phase-next 白名单（随 error 响应下发，walker 不自相位表推导——守住路由 红线）；每项携相位特性描述（路由层自相位表下发），决策 prompt 逐条渲染 供判断
    pub allowed: Vec<serde_json::Value>,
    /// 候选相位最近 eval report
    pub candidates: Vec<CandidateReport>,
    /// 回溯重做窗口集合（透传自写面 error 响应；walker MUST NOT 自读 store、 MUST NOT 自相位表二次推导——判据与渲染单源 = 写面「回溯重做窗口推导 与 prompt 携带」）
    pub backtrack_window: Vec<serde_json::Value>,
}

/// verdict 封闭结构（收口载荷的 evaluator 臂）：`verdict` 恒由 [`derive_verdict`] 从 `checklist` 推导（模型不可提交），`report` 与 `checklist` 来自 `finish_step` 参数；phase / attempt / skipped 由 walker 按 provenance 盖戳落账（evaluator 不回声，故本类型不含三字段）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EvaluatorChecklist {
    /// 形状留白（`Verdict`）
    pub verdict: serde_json::Value,
    pub report: String,
    pub checklist: Vec<serde_json::Value>,
}

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 越权 backtrack 预校验（决策会话内每轮软拒环的一道）：非 backtrack 动作恒通过；backtrack 目标不在白名单即 Err（写面二次校验兜底，不执行回溯）。拒绝文案两类：自环（目标 = 失败相位且该相位不在白名单，零 agent 步相位不可重做）与通用越权（携 allowed 列表）。
    fn ensure_backtrack_allowed(action: DecisionAction, failed_phase: &str, allowed: &[serde_json::Value]) -> Option<String>;

    /// 决策 prompt 的有界输入组装（变更目录一行 + 回溯重做窗口 + 失败报告 + fail checklist + 覆盖率归因 + 契约资产缺失归因 + 变更清单遗漏归因 + 写权分工对照 + 白名单 + 候选 eval report）与两动作封闭集说明；不读输入之外的事实、不解析任何产物。
    fn decision_prompt(input: DecisionInput) -> String;

    /// evaluator prompt：静态角色知识主体 + 输出协议附录（落账归属红线 + 调 `finish_step` 收口 + 字数上限），附录是唯一动态 append。
    fn evaluator_prompt(phase_prompt: &str) -> String;

    /// 归档链解冲突 prompt（入参为 change name）：冲突清单内文件为唯一可编辑范围，逐文件精确 add、git 动作由编排侧代行。
    fn merge_conflict_prompt(change: &str, conflicts: &[String]) -> String;

    /// 归档链 delta specs 同步 prompt（入参为 change name）：每个 capability 按 ADDED / MODIFIED / REMOVED / RENAMED 增量语义合并进主基线（缺失即创建、合并幂等），只编辑 `openspec/specs/**`、不执行 git。
    fn spec_sync_prompt(change: &str) -> String;

    /// `finish_step` 的 decision 形态参数校验：`action` tag ∈ 封闭集 → 各动作必填字段（backtrack：to + reason；stop：reason）→ reason 长度上限。Err 文案自足（字段名 + 期望 + 当前值），由工具体当场回灌同一 turn。
    fn validate_decision(args: serde_json::Value) -> serde_json::Value;

    /// `finish_step` 的 evaluator 形态参数校验：形状 → ID 三分类比对（`prompt` 里的清单 ID 集权威）→ report 上限 → title 与权威正文比对 → id → item 映射 → verdict 推导；模型传入的 verdict 字段忽略。
    fn validate_checklist(args: serde_json::Value, prompt: &str) -> serde_json::Value;
}

impl Ops for () {
    fn ensure_backtrack_allowed(action: DecisionAction, failed_phase: &str, allowed: &[serde_json::Value]) -> Option<String> {
        super::decision::ensure_backtrack_allowed(action, failed_phase, allowed)
    }

    fn decision_prompt(input: DecisionInput) -> String {
        super::prompt::decision_prompt(input)
    }

    fn evaluator_prompt(phase_prompt: &str) -> String {
        super::prompt::evaluator_prompt(phase_prompt)
    }

    fn merge_conflict_prompt(change: &str, conflicts: &[String]) -> String {
        super::prompt::merge_conflict_prompt(change, conflicts)
    }

    fn spec_sync_prompt(change: &str) -> String {
        super::prompt::spec_sync_prompt(change)
    }

    fn validate_decision(args: serde_json::Value) -> serde_json::Value {
        super::decision::validate_decision(args)
    }

    fn validate_checklist(args: serde_json::Value, prompt: &str) -> serde_json::Value {
        super::verdict::validate_checklist(args, prompt)
    }
}
