// 生成于 archi-api 0.1.0 · common.json@sha256:ca3d163bab05 —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};

/// 取消标志读端：克隆共享同一底层原子（非值拷贝），只读不可置位。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CancelFlag;

/// 取消标志写端：只能由 [`CancelFlag::handle`] 铸造（构造面收口在读端）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CancelHandle;

/// workspace 磁盘布局：进行中 / 已归档两棵变更目录树与探索笔记目录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct Layout {
    /// 进行中 change 目录树
    pub changes_root: String,
    /// 已归档 change 目录树
    pub archive_root: String,
    /// 探索笔记目录树
    pub explores_root: String,
}

/// 报告槽位（封闭三值，纯进程内枚举——零 serde / specta，不进 IPC）：`Test` 为缺省槽位（`reports/test`——run 内门禁与 test-execution 相位语义零改动）， `Baseline` 为 initialize 基线检查槽位（`reports/baseline`——两报告树分树 隔离，零混居），`Archi` 为架构漂移门禁槽位（`reports/archi`——漂移报告 JSON 与 checks 报告 schema 分树隔离，消费者为 `desktop-archi-gate` 的 runner；`Archi` 由 initialize 基线检查与 implement 门禁两挂载点共用， `crates/infra/checks` 两 runner MUST NOT 接受该槽位）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum ReportSlot {
    /// 缺省槽位：`reports/test`（既有语义）
    Test,
    /// 基线检查槽位：`reports/baseline`（initialize 相位 static-check / test-execution 两步；archi 基线检查走 `Archi` 槽位）
    Baseline,
    /// 架构漂移门禁槽位：`reports/archi`（架构漂移门禁 runner 单点取用）
    Archi,
}

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type IsArchiRelPath = fn(&str) -> bool;
pub type ArchiRelDir = fn() -> String;
pub type ArchiModelsRelDir = fn() -> String;
pub type ArchiGraphRelDir = fn() -> String;
pub type ArchiGraphModelRelDir = fn() -> String;
pub type WorkspaceIdentitySegment = fn(&str) -> String;
pub type IsPrunedDirName = fn(&str) -> bool;
pub type IsReservedPath = fn(&str) -> bool;
pub type IsSet = fn() -> bool;
pub type ArchiGraphModelDir = fn(&str) -> String;
pub type ArchiModelsDir = fn(&str) -> String;
pub type ChangeReports = fn(&str, &str, ReportSlot) -> String;
pub type ConfigPath = fn(&str) -> String;
pub type DomainDirName = fn() -> String;
pub type Resolve = fn(&str) -> Layout;
pub type ChangeTestReportsIn = fn(&str) -> String;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: IsArchiRelPath = super::layout::is_archi_rel_path;
const _: ArchiRelDir = super::layout::archi_rel_dir;
const _: ArchiModelsRelDir = super::layout::archi_models_rel_dir;
const _: ArchiGraphRelDir = super::layout::archi_graph_rel_dir;
const _: ArchiGraphModelRelDir = super::layout::archi_graph_model_rel_dir;
const _: WorkspaceIdentitySegment = super::identity::workspace_identity_segment;
const _: IsPrunedDirName = super::prune::is_pruned_dir_name;
const _: IsReservedPath = super::windows_name::is_reserved_path;
const _: IsSet = super::CancelFlag::is_set;
const _: ArchiGraphModelDir = super::layout::archi_graph_model_dir;
const _: ArchiModelsDir = super::layout::archi_models_dir;
const _: ChangeReports = super::layout::change_reports;
const _: ConfigPath = super::layout::config_path;
const _: DomainDirName = super::layout::domain_dir_name;
const _: Resolve = super::layout::resolve;
const _: ChangeTestReportsIn = super::layout::change_test_reports_in;
