// 生成于 archi-api 0.1.0 · common.json@sha256:ca3d163bab05 —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub(crate) use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};

/// [`RunHistoryPort`] 的 store 适配器（组合根装配）：写面校验与落库全归 `workflow::write` 单点（run_start / run_finish），本适配器零业务逻辑。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreRunHistory;

/// db 快照源：绑定 workspace 根与 store 缝（组合根装配）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreSnapshot {
    /// 绑定的 workspace 根
    pub root: String,
}

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type WalkRun = fn(WorkerAgentPort, ToolStepPort, ArchiveVcsPort, WorkflowSnapshotPort, RunHistoryPort, ChangeFlowControl, RunGuard, RunRequest, Option<RunNotifier>) -> ChangeRunStatus;
pub type NewRunId = fn() -> String;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: WalkRun = super::walker::walk_run;
const _: NewRunId = super::walker::new_run_id;
