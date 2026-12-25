// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Workflow 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/workflow/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 运行中 phase 状态（线面）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ActivePhase {
    pub phase: String,
    pub attempt: u32,
    pub start_at: Option<String>,
}

/// 运行中 phase 状态（中性快照）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ActivePhaseState {
    pub phase: String,
    pub attempt: u32,
    /// 开相时刻（UTC unix 毫秒；写事务内铸出，恒在位）
    pub start_at: i64,
}

/// agent 步角色（`StepNode::role()` 派生；线格式 snake_case 词与 `WorkerRole` 同词面——归档步两会话的 source_ref 定式第三段直用本词）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum AgentRole {
    /// 实现 / 修复会话
    Executor,
    /// 评估会话
    Evaluator,
    /// 决策会话（重试上限分叉）
    Decision,
    /// spec 同步会话（归档相位 SpecSync 步）
    SpecSync,
    /// 合入冲突解算会话（归档相位 ResolveConflicts 步）
    ResolveConflicts,
}

/// archive 月份分组；`month` 为 `None` 即"未知时间"组，固定排组序列尾。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveGroup {
    pub month: Option<String>,
    pub changes: Vec<ChangeSummary>,
}

/// 产物寻址清单项：`source` 为 change 内相对 POSIX 路径； `phase` 为**清单归属**（清单声明的相位）——前端按本归属挂列，MUST NOT 重建 第二份静态映射表。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactDescriptor {
    pub kind: String,
    pub source: String,
    pub title: String,
    /// phase 归属（清单声明供给）
    pub phase: String,
}

/// 中间产物信封：所有产物以统一形状经 IPC 传递。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactEnvelope {
    /// 契约 ID（如 "tasks-progress"），前端据此路由 renderer
    pub kind: String,
    /// 产物格式版本
    pub version: u32,
    pub title: String,
    /// kind 自描述结构化负载
    pub payload: serde_json::Value,
    /// 渲染器缺席时的保底文本
    pub fallback_text: Option<String>,
}

/// matcher / parser 的入参。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ArtifactInput {
    pub change_dir: String,
    /// 候选相对路径（清单命中项；IPC 直查面按 source 重建）
    pub relative_path: String,
    /// 清单命中上下文（文件候选在位：声明 kind / 标题；IPC 直查面为 `None`—— matcher 据此判 kind，不靠扩展名猜测）
    pub spec: Option<ArtifactSpec>,
}

/// 一类产物的自包含插件：matcher 判定命中，parser 产出信封。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactPlugin;

/// 产物清单项（相对路径 → phase 归属的权威来源；产物发现按本清单枚举）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactSpec {
    /// 契约 ID（`markdown-doc` / `tasks-progress` 等）
    pub kind: String,
    /// 相对路径模式（精确路径，或 `<前缀>/**` 前缀 glob）
    pub path: String,
    /// 清单声明的人读标题（插件无名单标题时的兜底）
    pub title: String,
}

/// 单次尝试记录：backtrack 目标与原因随条目可查；会话槽位（executor / evaluator / decision）自 PhaseRecord 三槽位列直读透出，无槽位字段三值均 `null`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AttemptRecord {
    pub attempt: Option<u32>,
    pub verdict: Verdict,
    pub report: String,
    pub checklist: Vec<ChecklistItem>,
    pub skipped: bool,
    pub stale: bool,
    pub start_at: Option<String>,
    pub timestamp: Option<String>,
    pub backtrack_to: Option<String>,
    pub backtrack_reason: Option<String>,
    pub executor_session_id: Option<String>,
    pub evaluator_session_id: Option<String>,
    pub decision_session_id: Option<String>,
}

/// 回跳写命令（`backtrack` 持久化载荷）：白名单 / 双端表位 / reason 长度 校验全在写面前置；stale 闭包由 core 计算随行（store 只按相位名全条目置 stale，不自持依赖表）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct BacktrackCommand {
    /// 所属 change id（归属键——一切寻址以 id 为准）
    pub change_id: String,
    /// 回跳发起相位（最新条目落 backtrack_to / backtrack_reason 标记）
    pub phase: String,
    /// 回跳目标相位（其最新 pass 条目置 stale）
    pub to: String,
    pub reason: String,
    /// stale 传播闭包（`phase_table::dependents` BFS 全量，不含目标自身）
    pub stale_dependents: Vec<String>,
}

/// change 详情聚合。`id` 为身份锚（寻址入参同值）；`name` 自记录直读（恒裸名 ——归档 change 的日期前缀仅存在于磁盘目录名，MUST NOT 进入出线值）；db 无 该 id 记录 → 详情整体不可达（`None`，未知 id 语义）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeDetail {
    /// change 身份锚（uuid 形态）
    pub id: String,
    /// change 名（自记录直读，恒裸名）
    pub name: String,
    /// 人类可读标题，恒非空（自记录直读，见 desktop-change-state-store）
    pub title: String,
    pub source: ChangeSource,
    pub status: Option<ChangeStatus>,
    pub created: Option<String>,
    pub pipeline: Vec<PhaseEntry>,
    pub active_phase: Option<ActivePhase>,
    /// run 执行图全量读面（unify-run-state-persistence + run-workflow-by-step： 全史不截，runs 按 `started_at` 升序、nodes 按 emit 序、edges 按 emit 序； 未建档 / 未跑形态恒空数组）
    pub runs: Vec<ChangeRunEntry>,
    pub artifacts: Vec<ArtifactDescriptor>,
    /// 本 change 的 worktree 绝对路径（**落位目录 / host**：自建档记录直读 透出，None → null；legacy 记录不渲染——路径为刻意出线的执行锚， review / `git worktree list` 可达；归档翻转清零后出线 null）
    pub worktree: Option<String>,
    /// 执行根绝对路径（自建档记录**原始列**直读透出；`None` = 与 `worktree` 同值——根 workspace 与 legacy 记录同形，MUST NOT 在此回落成 `worktree` 的值，否则前端会渲出两条同值路径；归档翻转清零后出线 null）
    pub exec_root: Option<String>,
}

/// change 列表：active 全量 + archive 按月分组。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeList {
    pub active: Vec<ChangeSummary>,
    pub archive_groups: Vec<ArchiveGroup>,
}

/// change 目录在 workspace 中的定位结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeLocation {
    pub dir: String,
    pub source: ChangeSource,
}

/// run 执行图边行线面（四 kind 封闭集直出；端点 = 节点身份串）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRunEdgeRecord {
    pub from_node_key: String,
    pub to_node_key: String,
    pub edge_kind: RunEdgeKind,
}

/// 单次 run 执行图条目（全史不截；在飞 run 的 start 行已在库——status= running、nodes / edges 恒空，run 清单面运行中可见）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRunEntry {
    pub run_id: String,
    pub status: RunStatus,
    pub reason: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    /// 执行图节点（全词汇零过滤，node_seq 升序 = emit 序）
    pub nodes: Vec<ChangeRunNodeRecord>,
    /// 执行图边（四 kind，edge_seq 升序 = emit 序）
    pub edges: Vec<ChangeRunEdgeRecord>,
}

/// run 执行图节点行线面（二十一值全词汇封闭集直出，词汇 = `state::RunStepKind` 单点；稳定身份键 `(phase, attempt, step, instanceNo)`，库读序 = node_seq 升序 = emit 序）。 时间出线两口径并存为有意裁定（desktop-step-running-snapshot D6）：节点级 `startedAt` / `endedAt` / token 四字段为**毫秒数**（与活面 `ChangeStepState` 同形——统一视图单一形状、走秒直减零 parse）；runs 级 `ChangeRunEntry.startedAt` / `finishedAt` 仍为 ISO 串（聚合时刻口径）。纯 derive 零字段属性——旧库行 `0` / `null` 原样出线，查询层零改写零回填。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRunNodeRecord {
    pub phase: String,
    pub attempt: u32,
    pub step: RunStepKind,
    /// 同 `(phase, attempt, step)` 内的执行实例号（feedback 重跑递增）
    pub instance_no: u32,
    pub status: RunStepStatus,
    pub session_id: Option<String>,
    pub detail: Option<String>,
    /// 全量输出引用（`ExecOutput::Recorded { exec_id }`；无记录恒 null）
    pub output_ref: Option<String>,
    /// 步开始时刻（UTC unix 毫秒；旧库行 0 = 步级时间缺席）
    pub started_at: i64,
    /// 步收口时刻（UTC unix 毫秒；running 收口在途步 null）
    pub ended_at: Option<i64>,
    /// 本步 turn token 增量（仅 WorkerAgent 步终态有值；缺席合法缺省）
    pub token_input: Option<u64>,
    /// 本步 turn token 增量（输出向；口径同 `tokenInput`）
    pub token_output: Option<u64>,
}

/// change 来源：进行中 / 已归档（自 db status 派生）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ChangeSource {
    Active,
    Archive,
}

/// change 建档中性快照（`ChangeRecord` 的 port 流量像）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeStateRecord {
    /// 建档铸出的稳定唯一身份锚（UUID 形态；主键，一切寻址键——终身恒定、 MUST NOT 复用）
    pub id: String,
    /// change 名（恒裸名；可变属性，无唯一约束，MUST NOT 作身份键）
    pub name: String,
    /// 人类可读标题，恒非空（创建与升级默认 = `name`，promote 路径继承 `explore.title`）
    pub title: String,
    pub workflow_type: String,
    /// 建档时间（UTC unix 毫秒）
    pub created_at: i64,
    pub status: ChangeStatus,
    /// 归档时间（UTC unix 毫秒；active 恒 None）
    pub archived_at: Option<i64>,
    /// 运行中 phase（开相在位、落账清位）
    pub active_phase: Option<ActivePhaseState>,
    /// 该 change 分配的 worktree 绝对路径（**落位目录 / host**：git worktree add/remove、基线恢复、快照、提交与合入的唯一锚）；`None` = legacy 主 root change。**执行锚引用**，MUST NOT 反向参与库身份派生（`for_root` 恒以 workspace root 为锚——双 root 不变量）。归档翻转即清零（执行面终结，见 [`ChangeStateStore::set_archived`]）。
    pub worktree: Option<String>,
    /// 执行根绝对路径（change 工作面：会话 cwd / Layout / 产物定位 / 检查器 / bootstrap 锚）；`None` = 与 `worktree` 同值（根 workspace 与 legacy 记录同形）。取路径请经 [`ChangeStateRecord::exec_root`] 单点，MUST NOT 在本类型之外自写 `exec_root.or(worktree)`。归档翻转即清零（与 `worktree` 同题）。
    pub exec_root: Option<String>,
    /// 创建基线 fork 点（主仓 HEAD，建域时铸出）；调试 / UI 价值。
    pub base_commit: Option<String>,
}

/// 落库 port 缝（读半边 + 写半边）：core/workflow 对 change 状态载体的唯一 依赖面。实现驻 infra/store（`impl ChangeStateStore for Store`，组合根装 配）；测试以进程内假件实现本 trait（写面 / 编排测试既有 fake port 先例）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeStateStore;

/// change 状态二值（线格式小写词；queries DTO 直接复用本类型）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ChangeStatus {
    /// 进行中（建档后默认态）
    Active,
    /// 已归档（写面 archive 翻转）
    Archived,
}

/// 列表条目摘要。`id` 为身份锚（行键 / 前端路由 / 一切后续寻址），`name` 恒 裸名、`title` 为人类可读标题（恒非空，渲染标题面）；条目集合 db 单源， 状态面恒在场（`Option` 形态保留——非档案缺位语义）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeSummary {
    /// change 身份锚（uuid 形态）
    pub id: String,
    /// change 名（恒裸名——归档日期前缀仅存在于磁盘目录名，MUST NOT 出线）
    pub name: String,
    /// 人类可读标题，恒非空（自记录直读，见 desktop-change-state-store）
    pub title: String,
    pub source: ChangeSource,
    pub status: Option<ChangeStatus>,
    pub active_phase: Option<ActivePhase>,
    pub created: String,
    pub archived_at: Option<String>,
}

/// 静态清单表一行：ID 与第二列「检查项」权威正文。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistEntry {
    /// 表首列 ID（形如 `C1` / `CA8`，`[A-Z]+[0-9]+`）
    pub id: String,
    /// 表第二列「检查项」正文（落账 `ChecklistItem.item` 的唯一来源）
    pub item: String,
}

/// checklist 检查项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistItem {
    pub item: String,
    pub pass: bool,
    pub evidence: String,
}

/// 单篇 explore 笔记内容（纯文本 DTO，命令层直出，不套 change 域产物信封）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExploreDoc {
    /// 笔记名（= 文件 stem）
    pub name: String,
    /// UTF-8 文本内容
    pub content: String,
}

/// 导入扫描条目：stem 名称 + 可得的修改时间。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExploreScanEntry {
    /// 笔记名（= 文件 stem）
    pub name: String,
    /// 修改时间（UTC unix 毫秒）；metadata 不可得时为 `None`
    pub modified_at: Option<i64>,
}

/// `markdown-doc` 产物插件（KIND = `markdown-doc`，VERSION = 1）：把 markdown 文本包成统一信封。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkdownDocPlugin;

/// 步失败语义（`StepDefinition.on_fail`）：三变体 + 缺省 `None`（= 按步失败 收场，沿 `StepDefinition.on_fail` doc）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OnFail {
    /// 定向反馈边 反馈边独立计数上限
    FeedbackLoop,
    /// 终态失败停给用户。消费点仅 initialize 相位三检查步 StaticCheck / ArchiCheck / TestExecution（基线绿门——失败即停，无反馈边、零 agent 会话可注入，重试基线无意义）；verdict 裁决内化后不再有以终态收场 verdict 失败的门步。语义与缺省 `None` 等价。
    Terminal,
    /// 失败升格交决策：零 WorkerAgent 会话、代写一条 fail checklist 落账、 截断本相位余下步（`StepFlow::Upgraded`）回 `phase_next` 进决策分叉； 升格动作固定三段（代写 fail 落账 → 回 `phase_next` → 决策 backtrack / stop / ask 裁决），无载荷无可调项。消费点仅 TestExecution / MutationTest 步（归属守卫归表测试，四个执行体只按 `on_fail` 分派——误声明会静默 失效）；同一步词在 initialize 表项仍为 `Terminal`（语义由表项声明承载， MUST NOT 按相位名判断）。
    Escalate,
}

/// 一站流水线：该 phase 的全部 attempt 序列。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PhaseEntry {
    pub phase: String,
    pub attempts: Vec<AttemptRecord>,
}

/// 落账写命令（`phase_log` 持久化载荷）：verdict / report 长度 / 表位 / active_phase 匹配校验全在写面前置，本命令只携通过校验的落库载荷。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct PhaseLogCommand {
    /// 所属 change id（归属键——一切寻址以 id 为准）
    pub change_id: String,
    pub phase: String,
    pub verdict: Verdict,
    pub report: String,
    pub skipped: bool,
    pub checklist: Vec<ChecklistItem>,
    /// 会话槽位三列（缺省 None，显式在位纪律沿磁盘模型先例）
    pub executor_session_id: Option<String>,
    pub evaluator_session_id: Option<String>,
    pub decision_session_id: Option<String>,
    /// 开相时刻（来自 active_phase，随行落条目）
    pub start_at: Option<i64>,
    /// 落账时刻（UTC unix 毫秒，写面铸出）
    pub timestamp: i64,
}

/// 开相产出（attempt 写事务内推导）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PhaseStartState {
    pub attempt: u32,
    /// 开相时刻（UTC unix 毫秒，即调用方传入的 `now`）
    pub start_at: i64,
}

/// 相位评估条目中性快照（`PhaseRecord` 行 + checklist 子行内联重组的 port 流量像；checklist 已按打包键序 = evaluator 输出序）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PhaseStateRecord {
    /// 条目 id（写事务内 max+1 分配）
    pub id: i64,
    /// 所属 change id（归属键——一切寻址以 id 为准）
    pub change_id: String,
    pub phase: String,
    pub attempt: u32,
    pub verdict: Verdict,
    /// 评估报告（内联 ≤2000 字，写面校验）
    pub report: String,
    /// checklist（子表重组，打包键序）
    pub checklist: Vec<ChecklistItem>,
    pub skipped: bool,
    pub stale: bool,
    pub backtrack_to: Option<String>,
    pub backtrack_reason: Option<String>,
    /// 会话槽位三列（缺省落账恒 None）
    pub executor_session_id: Option<String>,
    pub evaluator_session_id: Option<String>,
    pub decision_session_id: Option<String>,
    /// 开相时刻（UTC unix 毫秒；缺省 None）
    pub start_at: Option<i64>,
    /// 落账时刻（UTC unix 毫秒）
    pub timestamp: i64,
}

/// run 边整包条目（finish 载荷内联）：端点恒为节点身份串。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct RunEdgeEntry {
    pub from_node_key: String,
    pub to_node_key: String,
    pub edge_kind: RunEdgeKind,
}

/// run 执行图边词汇封闭集（四值，线格式小写词）：`forward` 计划序推进 / `feedback` gate 失败回同 phase agent 步（phase 内回边）/ `retry` phase fail 后同相位重跑 / `backtrack` 跨相位回跳。词汇本体单点——编排侧 `ChangeStepEdge` 与落库命令（`RunEdgeEntry.edge_kind`）同本类型消费（零映射）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum RunEdgeKind {
    /// 计划序推进（相位内按 steps 序推进、相位间推进）
    Forward,
    /// gate 失败回到同 phase agent 步（phase 内回边）
    Feedback,
    /// phase fail 后同相位重跑
    Retry,
    /// 跨相位回跳
    Backtrack,
}

/// run 执行图边史行中性快照（`RunEdgeRecord` 的 port 流量像）：`edge_kind` 四值 封闭集，`from_node_key` / `to_node_key` 指向节点身份串。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunEdgeStateRecord {
    pub run_id: String,
    /// 所属 change id（归属键——一切寻址以 id 为准）
    pub change_id: String,
    /// 源节点身份串
    pub from_node_key: String,
    /// 目标节点身份串
    pub to_node_key: String,
    pub edge_kind: RunEdgeKind,
    /// 落包时刻（UTC unix 毫秒，= finish 的 finished_at）
    pub timestamp: i64,
}

/// run 收口写命令（终态更新 + 节点整包 + 边整包 + active_phase 清位单事务载 荷）。`status` 为终态三值（completed / stopped / failed），`interrupted` 写面 拒绝——运行期写路径不产生，仅启动标定写入。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct RunFinishCommand {
    pub run_id: String,
    /// 所属 change id（归属键——一切寻址以 id 为准）
    pub change_id: String,
    pub status: RunStatus,
    pub reason: Option<String>,
    /// 收口时刻（UTC unix 毫秒，命令携带；corpus 确定性）
    pub finished_at: i64,
    /// 节点整包（全词汇零过滤，序 = emit 序）
    pub nodes: Vec<RunNodeEntry>,
    /// 边整包（四 kind，序 = emit 序）
    pub edges: Vec<RunEdgeEntry>,
}

/// run 节点整包条目（finish 载荷内联；词汇 = [`RunStepKind`] 二十二值全词汇，零 过滤）。`node_seq` 由整包下标盖戳（store 侧组装打包主键）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct RunNodeEntry {
    pub phase: String,
    pub attempt: u32,
    pub step: RunStepKind,
    /// 同 `(phase, attempt, step)` 内的执行实例号
    pub instance_no: u32,
    pub status: RunStepStatus,
    pub session_id: Option<String>,
    pub detail: Option<String>,
    /// 全量输出引用（`exec_id`）
    pub output_ref: Option<String>,
    /// 步开始时刻（UTC unix 毫秒）
    pub started_at: i64,
    /// 步收口时刻（UTC unix 毫秒；running 收口在途步 None）
    pub ended_at: Option<i64>,
    /// 本步 turn token 增量（`TurnDone.usage` 求和；仅 WorkerAgent 步终态有值）
    pub token_input: Option<u64>,
    /// 本步 turn token 增量（输出向；口径同 `token_input`）
    pub token_output: Option<u64>,
}

/// run 执行图节点史行中性快照（`RunNodeRecord` 的 port 流量像；图史面，与 `StepRecord` 审计职责分立）。 稳定身份键 = `(run_id, phase, attempt, step, instance_no)`（`instance_no` 每 次执行递增，feedback 重跑为独立新节点）；身份串 `"{phase}:{attempt}:{step}:{instance_no}"` 为边表端点口径（store 侧 `RunNodeRecord::node_id()` 同式组装）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunNodeStateRecord {
    pub run_id: String,
    /// 所属 change id（归属键——一切寻址以 id 为准）
    pub change_id: String,
    pub phase: String,
    pub attempt: u32,
    pub step: RunStepKind,
    /// 同 `(phase, attempt, step)` 内的执行实例号（每次执行递增）
    pub instance_no: u32,
    pub status: RunStepStatus,
    /// WorkerAgent 步所属会话 id（工具步为 None）
    pub session_id: Option<String>,
    /// 人读记因 / 摘要（有界，写面截断同 diagnose_brief 口径）
    pub detail: Option<String>,
    /// 全量输出引用（`ExecOutput::Recorded { exec_id }`；无记录模式为 None）
    pub output_ref: Option<String>,
    /// 步开始时刻（UTC unix 毫秒；旧库行缺省 0 = 步级时间缺席）
    pub started_at: i64,
    /// 步收口时刻（UTC unix 毫秒；running 收口在途步 None）
    pub ended_at: Option<i64>,
    /// 本步 turn token 增量（`TurnDone.usage` 求和；仅 WorkerAgent 步终态有值）
    pub token_input: Option<u64>,
    /// 本步 turn token 增量（输出向；口径同 `token_input`）
    pub token_output: Option<u64>,
    /// 落包时刻（UTC unix 毫秒，= finish 的 finished_at）
    pub timestamp: i64,
}

/// run 发起写命令（walker 起点第一写载荷）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct RunStartCommand {
    pub run_id: String,
    /// 所属 change id（归属键——一切寻址以 id 为准）
    pub change_id: String,
    /// 发起时刻（UTC unix 毫秒，命令层发起时铸造，corpus 确定性）
    pub started_at: i64,
}

/// run 运行史主行中性快照（`RunRecord` 的 port 流量像）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunStateRecord {
    /// run id（walker `run-<millis>` 铸造标识，主键）
    pub run_id: String,
    /// 所属 change id（归属键——一切寻址以 id 为准）
    pub change_id: String,
    pub status: RunStatus,
    /// 终态记因 / 标定记因（running 恒 None）
    pub reason: Option<String>,
    /// 发起时刻（UTC unix 毫秒）
    pub started_at: i64,
    /// 收口 / 标定时刻（UTC unix 毫秒；running 恒 None）
    pub finished_at: Option<i64>,
}

/// run 状态五值（线格式小写词；queries DTO 直接复用本类型）。`interrupted` 仅启动标定产生（重启后 run 客观已死），运行期写路径不产生该值；停等两态 （waitingAsk / waitingConfirm）不落库——应答通道活在进程内。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum RunStatus {
    /// 运行中（发起建档起步）
    Running,
    /// 全相位 pass 走完
    Completed,
    /// 受控终止（用户停止 / confirm=false / 决策 stop 动作）
    Stopped,
    /// 失败终止
    Failed,
    /// 中断（仅启动标定产生）
    Interrupted,
}

/// run 步词汇封闭集（**二十三值全词汇**，线格式 snake_case 词）：agent 阶段 （executor / evaluator / decision）、脚本阶段（static_check / test_execution / mutation_test / archi_check / api_generate）、initialize 基线步（clean）、流程面 步骤（phase_start / phase_log）、三门 gate（verdict_gate、retry_gate、 whitelist_gate）与归档 9 步（preflight / commit / rebase / resolve_conflicts / merge / spec_sync / cleanup / seal / finalize）。词汇本体单点——落库命令 （`RunNodeEntry.step`）与查询投影（`detail.rs`）同本类型消费，落库零过滤 （旧 5 值词表的过滤谓词已退役）。 **落库编码为 bincode 枚举下标**（`RunNodeRecord.step`）：新增变体 MUST 仅 尾部追加，MUST NOT 中间插入 / 重排（会令存量节点行步词整体错位）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum RunStepKind {
    /// executor 会话
    Executor,
    /// evaluator 会话
    Evaluator,
    /// 决策会话
    Decision,
    /// static-check 工具步
    StaticCheck,
    /// test-execution 门禁工具步
    TestExecution,
    /// mutation-test 门禁工具步
    MutationTest,
    /// initialize 基线恢复步（vcs.restore_baseline）
    Clean,
    /// 归档前置只读校验步（内联步）
    Preflight,
    /// 归档 worktree 提交步（vcs）
    Commit,
    /// 归档分支重放步（vcs）
    Rebase,
    /// 归档合入冲突解算步（agent 会话；条件执行）
    ResolveConflicts,
    /// 归档主仓快进步（vcs）
    Merge,
    /// 归档 delta specs 同步步（agent 会话）
    SpecSync,
    /// 归档 worktree 清理步（vcs.remove_worktree 尽力步）
    Cleanup,
    /// 归档双写收口步（内联步）
    Seal,
    /// 归档落盘提交步（vcs）
    Finalize,
    /// archi-check 门禁工具步（架构漂移判定；尾部追加——bincode 下标纪律）
    ArchiCheck,
    /// 契约生成步（dev-design 相位确定性生成一轮；尾部追加——bincode 下标纪律）
    ApiGenerate,
}

/// run 步状态四值（线格式 camelCase 词）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum RunStepStatus {
    /// 步进行中（收口在途步可留 running）
    Running,
    /// 步通过
    Passed,
    /// 步失败
    Failed,
    /// 步因停止 / 终止收敛
    Stopped,
}

/// 步骤审计写命令（`StepCommand`）：编排八臂命令包络逐条落行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct StepCommand {
    pub run_id: String,
    /// 所属 change id（归属键——一切寻址以 id 为准）
    pub change_id: String,
    pub step_kind: StepKind,
    /// 步终态（线格式词：ok | error）
    pub status: String,
    /// 有界输出摘要（调用方截断至 ≤500 字）
    pub summary: String,
    /// 全量输出引用（checks 报告目录 / 会话 id）
    pub reference: Option<String>,
    /// 落行时刻（UTC unix 毫秒）
    pub timestamp: i64,
}

/// 计划步定义（相位内有序序列项；全静态 const 表内联）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct StepDefinition {
    /// 步节点词汇（kind / role 经 [`StepNode::group`] / [`StepNode::role`] 派生）
    pub node: StepNode,
    /// 步失败语义（缺省 `None` = 按步失败收场）
    pub on_fail: Option<OnFail>,
}

/// 计划步分组四分类（`StepNode::group()` 派生；walker 按本值分派 exec / agent / git / gate 步执行，MUST NOT 以 step 类型特判实现）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum StepGroup {
    /// 脚本步（检查域 spawn 步 + 归档内联步 preflight / seal）
    Exec,
    /// agent 会话步（executor / evaluator / decision / spec-sync / resolve-conflicts）
    Agent,
    /// vcs 步（clean / commit / rebase / merge / cleanup / finalize——独立 vcs 缝进程 spawn；clean 为 initialize 基线恢复步）
    Git,
    /// 纯 Rust 分支门（verdict / retry / whitelist 三门）。辅助步退场后无任何 `StepNode` 归属本分组（存量执行图节点行的 `group()` 仍需可算），故枚举值 与 `group()` 的三词分支一并冻结保留、不删。
    Gate,
}

/// 相位机步骤种类封闭集（九臂命令包络；线格式 snake_case 词）。`PhaseStart` / `PhaseLog` 两词为 `decode-only`：命令变体与写面直调仍在（相位机固定动作经它们 走写通道），但两分支不再产审计行——词面为存量行解码而保留，MUST NOT 删变体。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    PhaseNext,
    /// 开相命令（decode-only 审计词：新写面零审计行）
    PhaseStart,
    /// 落账命令（decode-only 审计词：新写面零审计行）
    PhaseLog,
    Backtrack,
    DecisionLog,
    StaticCheck,
    TestExecution,
    MutationTest,
    /// 架构漂移门禁步（定向反馈边）
    ArchiCheck,
}

/// 计划步节点全词汇（22 值封闭集，线格式 snake_case 词）：agent 阶段三角色、 脚本阶段四检查步（static-check / test-execution / mutation-test / archi-check）、initialize 基线恢复步（clean）、流程面两步、三门 gate 与 归档 9 步。词汇本体单点——计划图声明（[`StepDefinition::node`]）与执行图 落库（[`RunStepKind`]）同词面 1:1 全映射。 **22 值冻结**：`phase_start` / `phase_log` / `verdict_gate` 三词为 `decode-only` （计划图新表零引用、存量执行图节点行解码必需），MUST NOT 删除变体、MUST NOT 重排变体序（`RunNodeRecord.step` 经 bincode 按下标编码）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum StepNode {
    /// executor 会话
    Executor,
    /// evaluator 会话
    Evaluator,
    /// 决策会话
    Decision,
    /// phase-start 相位机步（decode-only：开相改相位机固定动作，计划图零引用）
    PhaseStart,
    /// static-check 门禁工具步（定向反馈边）
    StaticCheck,
    /// test-execution 门禁工具步（确定性测试执行链）
    TestExecution,
    /// mutation-test 门禁工具步（确定性突变执行链，失败升格交决策、零会话）
    MutationTest,
    /// initialize 基线恢复步（vcs.restore_baseline）
    Clean,
    /// phase-log 相位机步（decode-only：落账改相位机固定动作，计划图零引用）
    PhaseLog,
    /// verdict 解析门（decode-only：裁决内化进 evaluator 步，计划图零引用）
    VerdictGate,
    /// retry 预算门（decode-only：节点写面已归零，变体沿 [`StepNode::PhaseStart`] 先例冻结）
    RetryGate,
    /// backtrack 白名单门（decode-only：动作裁决写 decision 节点 detail，节点写面 已归零）
    WhitelistGate,
    /// 归档前置只读校验步（store 读 + vcs 探测；内联步）
    Preflight,
    /// 归档 worktree 提交步（vcs.commit_all；干净则跳过）
    Commit,
    /// 归档分支重放步（vcs.rebase_branch；冲突清单入跨步产物）
    Rebase,
    /// 归档合入冲突解算步（条件执行：无冲突 passed；有冲突 agent 解算）
    ResolveConflicts,
    /// 归档主仓快进步（vcs.ff_merge）
    Merge,
    /// 归档 delta specs 同步步（agent 会话）
    SpecSync,
    /// 归档 worktree 清理步（vcs.remove_worktree 尽力步）
    Cleanup,
    /// 归档双写收口步（写面 `archive`；内联步）
    Seal,
    /// 归档落盘提交步（vcs.commit_paths；已落盘则跳过）
    Finalize,
    /// archi-check 门禁工具步（架构漂移判定；按 `on_fail` 两态声明： `FeedbackLoop` = implement 相位定向反馈边、`Terminal` = initialize 相位 单发终态，零进程）
    ArchiCheck,
    /// 契约生成步（确定性渲染 + 写盘；`dev-design` 相位在 evaluator 之前机械生成 一轮，失败走定向反馈边。尾部追加——bincode 下标纪律）
    ApiGenerate,
}

/// 步骤审计行中性快照（`StepRecord` 的 port 流量像；审计 only，不做 run 恢复 依据）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StepStateRecord {
    /// 行 id（写事务内 max+1 分配）
    pub id: i64,
    /// 所属 run（`run-<millis>` 铸造标识，同 run 步骤串链键）
    pub run_id: String,
    /// 所属 change id（归属键——一切寻址以 id 为准）
    pub change_id: String,
    pub step_kind: StepKind,
    /// 步终态（线格式词：ok | error）
    pub status: String,
    /// 落行时刻（UTC unix 毫秒）
    pub timestamp: i64,
    /// 有界输出摘要（≤500 字截断留痕，design D10）
    pub summary: String,
    /// 全量输出引用（checks 报告目录 / 会话 id）
    pub reference: Option<String>,
}

/// port 错误面（`StoreFault`）：读 / 写半边统一错误收敛；命令层以 `.to_string()` 呈现，`Display` 恒带语境前缀。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum StoreFault {
    /// db 打开 / 事务 / 读写失败
    Db,
    /// 主键冲突
    Conflict,
    /// 目标记录不存在（miss 非幂等写面）
    NotFound,
}

/// `tasks-progress` 产物插件（KIND = `tasks-progress`，VERSION = 1）：把任务清单进度包成统一信封。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TasksProgressPlugin;

/// 评估 verdict。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Pass,
    Fail,
}

/// 归档产出（IPC DTO）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveOutcome {
    pub name: String,
    /// 归档日期 UTC `YYYY-MM-DD`（本日；续半边命中带前缀目录时取前缀日期）
    pub archived_date: String,
}

/// 归档忽略面搬运产出（进程内，不出线）：`copied` = 是否发生复制，`detail` = 步 detail 摘要（跳过因 / 复制结果）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveStageOutcome {
    pub copied: bool,
    pub detail: String,
}

/// 回溯输入（allowed 随行走带——`phase_next` 缓存白名单，写面二次校验兜底）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BacktrackInput {
    pub phase: String,
    pub to: String,
    pub reason: String,
    pub allowed: Vec<String>,
}

/// 回溯白名单项：相位 id + 表内自描述的特性文案 + 该相位声明产物清单（决策 agent 判断回溯目标的上下文；描述与产物各只有一个来源，调用方零第二份文案 / 清单映射）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BacktrackOption {
    pub phase: String,
    pub description: String,
    pub artifacts: Vec<ArtifactSpec>,
}

/// 回溯产出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BacktrackOutcome {
    pub phase: String,
    pub target: String,
}

/// 一次未闭环回溯 = 一个窗口。`reason` 是唯一进 prompt 的字段（相位 id 与两个下标只服务判据 / 堆叠 / 裁剪 / 断言）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct BacktrackWindowEntry {
    /// 发起相位（泳道位置靠后）——区间上界；不进 prompt
    pub from_phase: String,
    /// 发起相位的相位表下标（与详情流水线下标同源）；不进 prompt
    pub from_index: i64,
    /// 目标相位（泳道位置靠前）——区间下界；不进 prompt
    pub to_phase: String,
    /// 目标相位的相位表下标；不进 prompt
    pub to_index: i64,
    /// 标记行 `backtrack_reason` 原文逐字（不 trim / 不截断 / 不压平）；prompt 唯一渲染字段
    pub reason: String,
}

/// 依赖引导的单个项目锚点（写面内部纯数据：不进 IPC、不落盘、不区分「未设」与「空」）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct BootstrapProject {
    /// 项目目录（相对执行根——主仓与 worktree 两侧同解；`.` 等价执行根）
    pub root: String,
    /// 依赖的项目根（零引用校验；仅用于推导安装序）
    pub depends_on: Vec<String>,
    /// 安装命令覆盖（非空；配置时替代该项目的 lockfile 扫描）
    pub install: Option<String>,
}

/// 创建产出（IPC DTO）：本次铸出的 change id（身份锚）、名称、创建日期、worktree 绝对路径（执行锚）与警告清单（脏仓 / bootstrap 注记，随 DTO 直达前端行内呈现）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateOutcome {
    /// 本次铸出的 change id（uuid v7 形态；库内记录同值逐字一致）
    pub id: String,
    pub name: String,
    /// UTC 日历日期 `YYYY-MM-DD`（取 db 建档 `created_at`，写面铸出后随 DTO 直达命令返回）
    pub created: String,
    /// 本 change 分配的 worktree 绝对路径（落位目录 / host：git 步与回收的唯一锚；db 记录同源）
    pub worktree: String,
    /// 执行根绝对路径（change 工作面 = 落位目录 + workspace 相对偏移）；根 workspace 与 legacy 形态为空（= 与 `worktree` 同值）
    pub exec_root: Option<String>,
    /// 警告清单（脏仓引导 / 依赖引导注记与失败；干净仓且顺利 → 空清单）
    pub warnings: Vec<String>,
}

/// 挂账产出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DecisionLogOutcome {
    pub phase: String,
}

/// 删除产出（IPC DTO）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DeleteOutcome {
    pub name: String,
    /// 本次是否实际移除了 worktree 目录（未勾选清空 / legacy 记录 / 目录缺席均 `false`）
    pub removed_worktree: bool,
    /// 非阻断注记（worktree 保留告知等）；空清单 = 无注记
    pub warnings: Vec<String>,
}

/// 依赖引导安装产出：退出态 + 输出尾部摘要（≤300 字，vcs 铸出）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct InstallRun {
    /// 安装命令退出态（true = 退出 0）
    pub success: bool,
    /// stdout + stderr 尾部摘要（失败语境所在）
    pub summary: String,
}

/// 最近一次落账结果（路由 / 决策输入取此处）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LastResult {
    pub phase: String,
    pub verdict: Verdict,
    pub report: String,
    /// 落账时刻（UTC unix 毫秒；条目恒在位，位保留消费方可空语义）
    pub timestamp: Option<i64>,
}

/// 落账输入（checklist 用领域类型）。会话槽位由调用方从会话产出取值传入，写面不解释不改写；decision 槽位不走本输入（归挂账单点），恒空。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct PhaseLogInput {
    pub phase: String,
    pub report: String,
    pub checklist: Vec<ChecklistItem>,
    pub skipped: bool,
    pub executor_session_id: Option<String>,
    pub evaluator_session_id: Option<String>,
    pub decision_session_id: Option<String>,
}

/// 落账产出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PhaseLogOutcome {
    pub phase: String,
    pub attempt: u32,
}

/// 路由错误封闭集：verdict fail（未决）与重试上限标注是决策 agent 的两个唤起触发点（其余失败路径一律错误串走显式失败）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum PhaseNextError {
    /// 本相位已连续失败 N 次（窗口 fail 数达重试上限）——决策分叉标注变体之一（与 `VerdictFail` 同一路径，仅标注不同）
    MaxRetriesExceeded,
    /// verdict fail（未决）——唤起决策 agent 的标注变体
    VerdictFail,
}

/// 路由产出（executor / evaluator prompt 已组装；白名单与 next 相位计划步序列 / 产物清单随行下发）。路由权威不变：本响应只为消费方供给「本相位该走哪些 step」与「本相位声明哪些产物」，walker 不自持步序。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct PhaseNextOutcome {
    /// 全相位 pass 走完（run 收口，不触发归档）
    pub done: bool,
    pub next_phase: Option<String>,
    /// 会话窗口轮次（窗口条目数 + 1）
    pub round: u32,
    /// next 相位的计划步序列（有序克隆；`done` / error 响应为空）
    pub steps: Vec<StepDefinition>,
    /// next 相位的产物清单（`done` / error 响应为空）
    pub artifact_manifest: Vec<ArtifactSpec>,
    pub executor: Option<ResolvedPhaseSpec>,
    pub evaluator: Option<ResolvedPhaseSpec>,
    /// 覆盖本响应对应相位的开放回溯窗口（创建序升序，最早在前）：正常响应对 `next_phase`、error 响应对失败相位（决策输入取此处）
    pub backtrack_window: Vec<BacktrackWindowEntry>,
    /// 回溯白名单（相位 id + 表内特性描述；决策 prompt 逐条渲染供判断）
    pub allowed_backtrack_phases: Vec<BacktrackOption>,
    pub last_result: Option<LastResult>,
    pub error: Option<PhaseNextError>,
}

/// 开启阶段产出。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct PhaseStartOutcome {
    pub phase: String,
    pub attempt: u32,
    /// 开相时刻（UTC unix 毫秒，写事务内铸出）
    pub start_at: i64,
}

/// 单相位角色会话规格：编译期提示词主体 + 模型档位。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct PhaseAgentSpec {
    /// 角色提示词（`include_str!` 编译期内嵌，恒 `&'static str`）
    pub prompt: String,
    pub model_level: String,
}

/// 单相位定义（相位表静态项）：计划图节点（有序 step 序列 + 产物清单）、角色规格与直接前置依赖的单源载体。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct PhaseDefinition {
    pub id: String,
    pub description: String,
    /// 相位内有序 step 序列（计划图；walker 迭代本序列执行，MUST NOT 自持步序）
    pub steps: Vec<StepDefinition>,
    /// 相位声明产物清单（相对路径 → phase 归属的权威来源）
    pub artifact_manifest: Vec<ArtifactSpec>,
    /// 相位直接前置依赖（表内自描述；stale 传播与下游推导的唯一事实源）
    pub prerequisites: Vec<String>,
    /// 相位回溯资格（表内自描述；`false` 者不得出现在任何相位的回溯白名单）
    pub backtrackable: bool,
    pub executor: Option<PhaseAgentSpec>,
    pub evaluator: Option<PhaseAgentSpec>,
}

/// promote 产出（IPC DTO）：本次铸出的 change 身份锚、change 名（= explore name，promote 免转换语义的显式呈现）与 create 警告清单。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PromoteOutcome {
    /// 本次铸出的 change id（uuid v7 形态；库内记录同值逐字一致）
    pub change_id: String,
    /// change 名（= explore 记录 name，恒裸名）
    pub change_name: String,
    /// create 产出的警告清单（清空即空列表）
    pub warnings: Vec<String>,
}

/// git 探测产出：基线（主仓 HEAD）+ 脏仓判定。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RepoProbe {
    /// 主仓 HEAD commit sha（worktree 建域基线 / `base_commit` 记录源）
    pub head: String,
    /// 主仓是否含未提交改动（脏仓警告触发位；基线恒 HEAD 不受影响）
    pub dirty: bool,
}

/// 已组装的角色会话规格：静态角色知识主体（`{{change}}` 已渲染）+ 失败反馈段 / 回溯重做窗口段；跨 crate 消费方只消费本类型。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ResolvedPhaseSpec {
    pub prompt: String,
    pub model_level: String,
}

/// 进程内会话锚点：(change_id, run_id) → 首见时相位记录行数基线。每 run 一个实例（组合根创建后注入工具步缝；run_id 键隔离，跨 run / 跨实例不共享，无进程级全局可变状态）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionAnchors;

/// 落位 / 执行根派生产出：落位与「workspace root 在仓库内的位置」两值一次给出（落位恒与 workspace 位置无关，`rel` 只参与执行根派生与准入判据）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorktreePlacement {
    /// worktree 落位父锚（`<git 根父目录>/_worktrees/<git 根目录名>`，本机分隔符；该串直接持久化并出线给用户）
    pub root: String,
    /// workspace root 相对 git 根的偏移（`/` 分隔、无尾分隔符；git 根 workspace 为空串）
    pub rel: String,
}

/// git 工作面 port：落位派生 / HEAD 在案判据 / 仓库探测 / 分支在案 / worktree 建域与补偿移除 / 分支补偿删除 / 依赖引导安装执行体。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorktreePort;

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 回溯重做窗口段的文案与渲染单点（经 `write` 再导出供编排复用，零第二份副本）：空集返回空串；非空时以说明段起首 + 逐条定界的原因原文，前导换行归段内、尾随零换行。只取 `reason` 一个字段：标签行零属性、零相位 id，原因原文不截断、不压平、不 trim。
    fn backtrack_window_section(windows: &[BacktrackWindowEntry]) -> String;

    /// 从 prompt 文本解析静态清单 `(id, 检查项)` 二元组（出现序去重）。
    fn checklist_entries(prompt: &str) -> Vec<ChecklistEntry>;

    /// verdict 推导全局单点：checklist 全 pass → pass，否则 fail（空 checklist → pass，与插件 `resolveVerdict` 的 every 语义一致）。落账路径与编排侧校验器共用本实现——MUST NOT 出现第二份。
    fn derive_verdict(checklist: &[ChecklistItem]) -> Verdict;

    /// 时间戳出线转换单点：UTC unix 毫秒 → ISO 8601 串（Rfc3339；格式失败降级空串）。命令层统一视图投影复用本函数，格式单点始终收于此。
    fn iso_from_millis(millis: i64) -> String;

    /// 按名称定位 change 目录（消费语义：`worktree` / `name` 恒自 change 记录直供——磁盘面零 name 查询）：先探 worktree 树、再探进行中树，命中即返回目录与来源；名字不是合法单分量名即空。
    fn locate_change(layout: serde_json::Value, worktree: Option<&str>, name: &str) -> Option<ChangeLocation>;

    /// 按工作流类型取相位表：`requirement` 与 `test-only` 两张表各 10 / 7 个相位（initialize 表头）；其余（含空白 / 未知类型）→ 空（不退化——写面 / 发起前置校验依据，显式拒绝优于相位机半途报错）。
    fn phase_table(workflow_type: &str) -> Option<Vec<PhaseDefinition>>;

    /// 按 kind 定位插件、按 source 重建候选后解析出单个信封。`kind` / `source` 均先过显式格式与包含性校验（不信任入参）：source 的相对路径分量限制在 change 目录内，再以 canonical 路径兜底确认包含（防符号链接逃逸）；任一校验不过 → 空。无清单上下文（spec 缺位）：插件 parse 只读文件本体，标题名退回文件名主干。
    fn read_artifact(change_dir: &str, kind: &str, source: &str) -> Option<ArtifactEnvelope>;

    /// run 收口落库（按 change id 寻址）：校验（change 建档在案 + 命令 status 为终态三值且非 interrupted）后经状态缝单事务落（终态 + 节点整包 + 边整包 + active phase 清位）。`interrupted` 显式拒绝——该值仅启动标定产生，运行期写路径不产生。
    fn run_finish(store: ChangeStateStore, command: RunFinishCommand) -> Result<(), String>;

    /// run 发起落库（按 change id 寻址）：校验（run_id 非空 + change 建档在案）后经状态缝落 running 行。run_id 空白显式拒绝（身份段缺失无从串链步史）；change 未建档显式拒绝——run 编排不可达，运行史更无从落。
    fn run_start(store: ChangeStateStore, command: RunStartCommand) -> Result<(), String>;
}

impl Ops for () {
    fn backtrack_window_section(windows: &[BacktrackWindowEntry]) -> String {
        super::write::backtrack_window_section(windows)
    }

    fn checklist_entries(prompt: &str) -> Vec<ChecklistEntry> {
        super::model::checklist_entries(prompt)
    }

    fn derive_verdict(checklist: &[ChecklistItem]) -> Verdict {
        super::model::derive_verdict(checklist)
    }

    fn iso_from_millis(millis: i64) -> String {
        super::queries::iso_from_millis(millis)
    }

    fn locate_change(layout: serde_json::Value, worktree: Option<&str>, name: &str) -> Option<ChangeLocation> {
        super::queries::locate_change(layout, worktree, name)
    }

    fn phase_table(workflow_type: &str) -> Option<Vec<PhaseDefinition>> {
        super::write::phase_table(workflow_type)
    }

    fn read_artifact(change_dir: &str, kind: &str, source: &str) -> Option<ArtifactEnvelope> {
        super::artifacts::read_artifact(change_dir, kind, source)
    }

    fn run_finish(store: ChangeStateStore, command: RunFinishCommand) -> Result<(), String> {
        super::write::run_finish(store, command)
    }

    fn run_start(store: ChangeStateStore, command: RunStartCommand) -> Result<(), String> {
        super::write::run_start(store, command)
    }
}
