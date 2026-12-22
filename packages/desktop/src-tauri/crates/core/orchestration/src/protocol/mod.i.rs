// 生成于 archi-api 0.1.0 · common.json@sha256:ca3d163bab05 —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub(crate) use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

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

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type EnsureBacktrackAllowed = fn(DecisionAction, &str, &[serde_json::Value]) -> Option<String>;
pub type DecisionPrompt = fn(DecisionInput) -> String;
pub type EvaluatorPrompt = fn(&str) -> String;
pub type MergeConflictPrompt = fn(&str, &[String]) -> String;
pub type SpecSyncPrompt = fn(&str) -> String;
pub type ValidateDecision = fn(serde_json::Value) -> serde_json::Value;
pub type ValidateChecklist = fn(serde_json::Value, &str) -> serde_json::Value;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: EnsureBacktrackAllowed = super::decision::ensure_backtrack_allowed;
const _: DecisionPrompt = super::prompt::decision_prompt;
const _: EvaluatorPrompt = super::prompt::evaluator_prompt;
const _: MergeConflictPrompt = super::prompt::merge_conflict_prompt;
const _: SpecSyncPrompt = super::prompt::spec_sync_prompt;
const _: ValidateDecision = super::decision::validate_decision;
const _: ValidateChecklist = super::verdict::validate_checklist;
