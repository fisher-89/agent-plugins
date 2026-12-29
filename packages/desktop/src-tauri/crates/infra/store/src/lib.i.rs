// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Infra.Store 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/infra/store/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod _api;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::_api::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// user 维度注册表一行（落全局库）：主键即 `root`（canonical 完整路径）；`added_at` 为 UTC unix 毫秒。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct WorkspaceRecord {
    /// 工作区根（canonical 完整路径，即主键）。
    pub root: String,
    /// 展示名。
    pub name: String,
    /// 入库时刻（UTC unix 毫秒）。
    pub added_at: i64,
}

/// agent 轮统计行（workspace 维度，挂 core 会话外键的弱外键——同库但非级联）：每轮一行；同 session 的轮序列按 `started_at` 有序。孤儿行（`session_id` 为空）不出任何会话清单。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct AgentRunRecord {
    /// turn id：所属 workspace 库域内自增（写事务内 max+1），跨 workspace 不假定全局唯一。
    pub id: i64,
    /// 所属会话 id（孤儿行为 null）。
    pub session_id: Option<String>,
    /// 轮状态（core 的 AgentRunStatus 线值：running / completed / failed / stopped / interrupted）。
    pub status: String,
    /// 开始时刻（UTC unix 毫秒）。
    pub started_at: i64,
    /// 收口时刻；null = 未收口。
    pub finished_at: Option<i64>,
    /// 引擎侧轮数（可缺省）。
    pub num_turns: Option<u64>,
    /// 费用（USD，可缺省）。
    pub cost_usd: Option<f64>,
    /// 耗时毫秒（可缺省）。
    pub duration_ms: Option<u64>,
    /// 失败原因（可缺省）。
    pub error: Option<String>,
}

/// explore 清单记录（workspace 维度）：名称 kebab-case 唯一；`promoted_to` 非空 = 已转成 change（转出物），`session_id` 为预建空会话（首次发送前由会话侧升级为真实会话）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ExploreRecord {
    /// 自增主键。
    pub id: i64,
    /// 所属 workspace 根（归属键，与库绑定同源）。
    pub root: String,
    /// explore 名称（kebab-case，长度 ≤ 128）。
    pub name: String,
    /// 展示标题（未定名时取占位前缀 + 时间戳）。
    pub title: String,
    /// 目标工作流类型（requirement / test-only）。
    pub workflow_type: String,
    /// 转出的 change id；null = 未转。
    pub promoted_to: Option<String>,
    /// 预建空会话 id（尚未发送过消息的会话）。
    pub session_id: Option<String>,
    /// 创建时刻（UTC unix 毫秒）。
    pub created_at: i64,
    /// 最近更新时刻（UTC unix 毫秒）。
    pub updated_at: i64,
}

/// agent 会话记录（version 2：`config_snapshot` 增实例外键 `agent_instance_id`，经版本链自动升级——旧快照读出 null）。快照是记录自证：续会话引擎路由凭此比对。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct SessionRecord {
    /// 会话 id（稳定标识）。
    pub id: String,
    /// 引擎侧会话 id（绑定后回填）。
    pub engine_session_id: Option<String>,
    /// 装配配置快照（store 本地定型）。
    pub config_snapshot: SessionConfigSnapshot,
    /// 会话来源（受控字符串：explore / change / archi / config 等）。
    pub source: String,
    /// 来源引用（change 相位四段定式 / change id 等，来源自定）。
    pub source_ref: Option<String>,
    /// 创建时刻（UTC unix 毫秒）。
    pub created_at: i64,
    /// 最近更新时刻（UTC unix 毫秒）。
    pub updated_at: i64,
}

/// 装配配置快照（store 本地定型，嵌套 struct 不落独立模型）：engine / 实例外键 / model / permission 四面——续会话引擎路由与归属比对凭此读取。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct SessionConfigSnapshot {
    /// 引擎二值（快照定型与归属比对面）。
    pub engine: serde_json::Value,
    /// 解析目标实例 id（旧快照 null）。
    pub agent_instance_id: Option<i64>,
    /// 模型标识（可空）。
    pub model: Option<String>,
    /// 工具审批档位（core 的 AgentPermissionMode 线值，camelCase）。
    pub permission_mode: String,
}

/// agent 会话转录单表：一行一事件，`event_key` 为合成 u128（会话 id 打包 + 序号），按会话前缀连续读取成链。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct SessionEventRecord {
    /// 合成主键（u128 打包键：会话身份段 + 事件序号段；线面为整数）。
    pub event_key: i64,
    /// 所属会话 id（事件归属键）。
    pub session_id: String,
    /// 事件 JSON 原文（任意 JSON 值原样落库，不透解进模型）。
    pub event: serde_json::Value,
}

/// change 建档记录（workspace 维度）：流程状态主行——建档、归档时间、运行中 phase 快照与 worktree / 基线 / 执行根三锚。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ChangeRecord {
    /// change id（主键）。
    pub id: String,
    /// change 名称（kebab-case）。
    pub name: String,
    /// 展示标题。
    pub title: String,
    /// 工作流类型（requirement / test-only）。
    pub workflow_type: String,
    /// 建档时刻（UTC unix 毫秒）。
    pub created_at: i64,
    /// 变更状态（Core.Workflow 的 ChangeStatus 线值）。
    pub status: String,
    /// 归档时刻；null = 未归档。
    pub archived_at: Option<i64>,
    /// 运行中 phase 快照；null = 当前无运行中相位。
    pub active_phase: Option<ChangeActivePhase>,
    /// worktree 落位根；null = 未建。
    pub worktree: Option<String>,
    /// 基线提交 sha。
    pub base_commit: Option<String>,
    /// 执行根（worktree 内 workspace 相对落位）。
    pub exec_root: Option<String>,
}

/// 运行中 phase 快照（`ChangeRecord` 嵌套结构）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ChangeActivePhase {
    /// 相位标识。
    pub phase: String,
    /// 该相位第几次尝试。
    pub attempt: u32,
    /// 起始时刻（UTC unix 毫秒）。
    pub start_at: i64,
}

/// 相位评估条目记录：每次相位收口一行（verdict / 报告原文 / 跳过与过期标记 / 回溯目标 / 三类会话锚）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct PhaseRecord {
    /// 自增主键。
    pub id: i64,
    /// 所属 change id。
    pub change_id: String,
    /// 相位标识。
    pub phase: String,
    /// 尝试序号。
    pub attempt: u32,
    /// 评估结论（Core.Workflow 的 Verdict 线值）。
    pub verdict: String,
    /// 评估报告原文。
    pub report: String,
    /// 是否跳过（未执行）。
    pub skipped: bool,
    /// 是否因回溯而过期。
    pub stale: bool,
    /// 回溯目标相位；null = 无回溯。
    pub backtrack_to: Option<String>,
    /// 回溯原因。
    pub backtrack_reason: Option<String>,
    /// 执行会话锚。
    pub executor_session_id: Option<String>,
    /// 评估会话锚。
    pub evaluator_session_id: Option<String>,
    /// 决策会话锚。
    pub decision_session_id: Option<String>,
    /// 起始时刻（可缺省）。
    pub start_at: Option<i64>,
    /// 落行时刻（UTC unix 毫秒）。
    pub timestamp: i64,
}

/// checklist 检查项子行：评估步逐项判定（项名 + 通过位 + 证据）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct ChecklistItemRecord {
    /// 合成主键（u128 打包键：相位行号段 + 项序号段）。
    pub item_key: i64,
    /// 所属相位评估行 id。
    pub phase_id: i64,
    /// 检查项名称。
    pub item: String,
    /// 该项是否通过。
    pub pass: bool,
    /// 判定证据文本。
    pub evidence: String,
}

/// 相位机步骤审计行：编排命令包络逐条落行，`run_id` 串链同 run 步骤序列。审计 only——MUST NOT 作为 run 恢复依据。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct StepRecord {
    /// 自增主键。
    pub id: i64,
    /// 所属 change id。
    pub change_id: String,
    /// 所属 run id。
    pub run_id: String,
    /// 步骤类别（Core.Workflow 的 StepKind 线值）。
    pub step_kind: String,
    /// 步骤状态（完成 / 失败 / 跳过等线值）。
    pub status: String,
    /// 落行时刻（UTC unix 毫秒）。
    pub timestamp: i64,
    /// 摘要文本。
    pub summary: String,
    /// 关联引用（报告 / 产物路径等，可缺省）。
    pub reference: Option<String>,
}

/// run 运行史主行（workspace 维度）：一次流程 run 的起止、状态与结束原因。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct RunRecord {
    /// run id（主键）。
    pub run_id: String,
    /// 所属 change id。
    pub change_id: String,
    /// run 状态（Core.Workflow 的 RunStatus 线值）。
    pub status: String,
    /// 结束原因（可缺省）。
    pub reason: Option<String>,
    /// 开始时刻（UTC unix 毫秒）。
    pub started_at: i64,
    /// 收口时刻；null = 未收口。
    pub finished_at: Option<i64>,
}

/// run 执行图节点行（workspace 维度）：**落库编码 = native_model 默认 bincode（非自描述：按字段顺序 / 枚举下标编码）**——字段集演进 MUST 同时 bump `native_model` version（旧行更短时 serde 缺省不兼容）；枚举字段新增变体 MUST 仅尾部追加。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct RunNodeRecord {
    /// 合成主键（u128 打包键：run 身份段 + 节点序号段）。
    pub node_key: i64,
    /// 所属 run id。
    pub run_id: String,
    /// 所属 change id。
    pub change_id: String,
    /// 相位标识。
    pub phase: String,
    /// 相位尝试序号。
    pub attempt: u32,
    /// 步骤类别（Core.Workflow 的 RunStepKind 线值）。
    pub step: String,
    /// 同相位同步骤第几个实例。
    pub instance_no: u32,
    /// 节点状态（Core.Workflow 的 RunStepStatus 线值）。
    pub status: String,
    /// 该节点会话锚（可缺省）。
    pub session_id: Option<String>,
    /// 节点明细文本。
    pub detail: Option<String>,
    /// 执行输出引用（只存 exec_id 类引用，MUST NOT 存全文）。
    pub output_ref: Option<String>,
    /// 开始时刻（UTC unix 毫秒）。
    pub started_at: i64,
    /// 结束时刻；null = 未结束。
    pub ended_at: Option<i64>,
    /// 输入 token 计数（可缺省）。
    pub token_input: Option<u64>,
    /// 输出 token 计数（可缺省）。
    pub token_output: Option<u64>,
    /// 落行时刻（UTC unix 毫秒）。
    pub timestamp: i64,
}

/// run 执行图边行（workspace 维度）：`edge_kind` 四值封闭集（forward / feedback / retry / backtrack），端点恒为节点身份串；主键为合成 u128 打包键（run 身份段 + run 内 emit 序）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct RunEdgeRecord {
    /// 合成主键（u128 打包键）。
    pub edge_key: i64,
    /// 所属 run id（二级索引一）。
    pub run_id: String,
    /// 所属 change id。
    pub change_id: String,
    /// 源节点身份串（二级索引二：按源节点读后继）。
    pub from_node_key: String,
    /// 目标节点身份串。
    pub to_node_key: String,
    /// 边类别（Core.Workflow 的 RunEdgeKind 线值：forward / feedback / retry / backtrack）。
    pub edge_kind: String,
    /// 落行时刻（UTC unix 毫秒）。
    pub timestamp: i64,
}

/// provider 三档模型档位（纯嵌套 struct，不落独立模型）：运行发起解析取 high 档；`medium` 只存不选。三档均允许空串（= 未配置）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AgentModelTiers {
    /// 高能力档模型标识（空串 = 未配置）。
    pub high: String,
    /// 中档模型标识（只存不选；空串 = 未配置）。
    pub medium: String,
    /// 轻量档模型标识（空串 = 未配置）。
    pub low: String,
}

/// provider 两档思考强度（纯嵌套 struct，不落独立模型）：与三档模型是 sibling 字段（MUST NOT 并入未版本化的三档模型 struct）。值域不封闭，保存期只 trim；空串 = 留空 = 不发。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AgentEffortTiers {
    /// 高能力档思考强度（空串 = 留空不发）。
    pub high: String,
    /// 轻量档思考强度（空串 = 留空不发）。
    pub low: String,
}

/// agent 实例引擎二值（store 本地枚举，serde camelCase）。持久化的是配置值域而非引擎实现；**变体集与 bincode 序号（cli=0 / sdk=1）为解码锚，MUST NOT 增删重排**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum AgentEngineKind {
    /// 本机 claude CLI 租户（退役态：仅存量行可读可删不可改）
    Cli,
    /// 进程内 sdk 租户（写入面唯一收此值）
    Sdk,
}

/// agent provider 模型协议（store 本地枚举，serde camelCase）。持久化的是 provider 的 wire 语义（决定 base_url 拼法、认证头与请求参数）；**变体声明序即 bincode 解码锚（openai=0 / anthropic=1），MUST NOT 增删重排**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum AgentProviderProtocol {
    /// openai-compatible 端点
    Openai,
    /// Anthropic Messages 端点及其兼容网关
    Anthropic,
}

/// agent provider 记录（user 维度落全局库）：连接配置与默认参数（模型三档 + 窗长 / 输出上限 / web_search / efforts 两档）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct AgentProviderRecord {
    /// 自增主键（实例引用键）。
    pub id: i64,
    /// 展示名。
    pub name: String,
    /// 模型协议。
    pub protocol: AgentProviderProtocol,
    /// 端点 base_url。
    pub base_url: String,
    /// 凭据（只在后端使用，MUST NOT 出线）。
    pub api_key: String,
    /// 三档模型名。
    pub models: AgentModelTiers,
    /// 上下文窗长（null = 未配置，不得读作 0）。
    pub context_length: Option<u64>,
    /// 输出上限（null = 未配置）。
    pub max_tokens: Option<u64>,
    /// 云端 web_search 开关（保存面，协议门控在应用侧）。
    pub web_search: bool,
    /// 两档思考强度。
    pub efforts: AgentEffortTiers,
}

/// agent 实例记录（user 维度落全局库，v2 形态）：引擎选择与 provider 引用。默认 agent 选择不在本记录上（见 workspace 库的默认 agent 治理记录）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct AgentInstanceRecord {
    /// 自增主键。
    pub id: i64,
    /// 展示名。
    pub name: String,
    /// 引擎二值（写入面只收 sdk）。
    pub engine: AgentEngineKind,
    /// 引用的 provider id（sdk 必填；存量 cli 行可空只读保留）。
    pub provider_id: Option<i64>,
}

/// 通知收件箱记录（user 维度落全局库）：载荷面 + 读状态。`kind` 两档共用一张表（事件进列表与未读，反馈只落库不展示）；`read_at` 属记录面、不出现在投递载荷里。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct NotificationRecord {
    /// 稳定标识（事件为幂等串，反馈为前端铸造 UUID）。
    pub id: String,
    /// 用途二值（event / feedback）。
    pub kind: String,
    /// 呈现级别四档（info / success / warning / error）。
    pub level: String,
    /// 主文案。
    pub message: String,
    /// 副文案。
    pub body: Option<String>,
    /// 工作区归属串（记录自带归属，MUST NOT 依赖跨库 join）。
    pub root: Option<String>,
    /// 触发源引用（事件为 change id）。
    pub source_ref: Option<String>,
    /// 产生时刻（UTC unix 毫秒）。
    pub created_at: i64,
    /// 已读时刻；null = 未读。
    pub read_at: Option<i64>,
}

/// 通知渠道配置记录（user 维度落全局库）：外部 IM 渠道（WPS 协作）的启用开关与接收人。单行单键（`id` 恒 `wpsCollaboration`）；无凭证字段（应用凭证为构建期内置，不落库）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationChannelRecord {
    /// 稳定标识（主键）：恒 `wpsCollaboration`。
    pub id: String,
    /// 渠道类别：`wpsCollaboration`。
    pub kind: String,
    /// 启用开关。
    pub enabled: bool,
    /// 接收人类型：`user`（open_id）。
    pub receiver_type: String,
    /// 接收人 open_id（空串 = 未配置）。
    pub receiver_id: String,
    /// 接收人姓名（授权回显；可空）。
    pub receiver_name: Option<String>,
    /// 最近更新时间（UTC unix 毫秒）。
    pub updated_at: i64,
}

/// 会话系统提示词快照记录（workspace 维度）：会话首轮拍存一次、此后逐字复用。写一次不可变——无行 = 未快照；空串 `content` = 快照成立但无正文（该会话零 System 消息）——两态 MUST NOT 混用。与 `SessionRecord` 是逻辑一对一而非外键（不引申级联）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct SessionPreambleRecord {
    /// 会话 id（主键，与 `SessionRecord` 一对一逻辑关联）。
    pub session_id: String,
    /// 冻结的系统提示词正文（空串 = 快照成立且无正文）。
    pub content: String,
    /// 拍存时刻（UTC unix 毫秒）。
    pub saved_at: i64,
}

/// 一次查询的声明（db_query 工具入参形状；`scope` 由执行体取出、不参与本结构）。缺省：条件空 = 全量、排序空 = 主键自然序、投影空 = 全字段、offset 0、limit 20。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct QuerySpec {
    /// 表名（记录信封注册表成员之一）。
    pub table: String,
    /// 条件数组（多项 AND；缺省 / null / 空数组合法等价 = 全量）。
    pub r#where: Option<Vec<QueryCond>>,
    /// 排序（缺省 = 主键自然序）。
    pub order: Option<QueryOrder>,
    /// 投影路径集（`key` 恒在、不占名额）。
    pub select: Option<Vec<String>>,
    /// 深翻偏移（缺省 0）。
    pub offset: Option<u32>,
    /// 本页行数上限（缺省 20、上限 1000；越界显式失败）。
    pub limit: Option<u32>,
}

/// 单条查询条件：`field` 为落库线名（支持点号下钻）；比较符是封闭词表（= / != / > / >= / < / <= / LIKE / IN / IS NULL / IS NOT NULL）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct QueryCond {
    /// 字段路径（顶层段静态校验；点号下钻不静态深校验）。
    pub field: String,
    /// 比较符（封闭词表成员）。
    pub op: String,
    /// 比较值（任意 JSON；IS NULL / IS NOT NULL 不接，IN 须为数组）。
    pub value: Option<serde_json::Value>,
}

/// 排序声明。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct QueryOrder {
    /// 排序字段路径。
    pub field: String,
    /// 降序（缺省升序）；null 恒排末位。
    pub desc: Option<bool>,
}

/// 查询结果页：`total` / `matched` / `records` 取同一读事务快照；两计数恒精确。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct QueryPage {
    /// 该表全量计数。
    pub total: u64,
    /// 过 where 后的行数（精确）。
    pub matched: u64,
    /// 本页记录。
    pub records: Vec<RecordEnvelope>,
}

/// 查询面错误：`Invalid` = 模型可自纠的入参问题（未知表 / 字段 / op / 类型不符 / 越界——文案即自纠通道）；`Db` = 库层失败。与 `StoreError` 分立（后者是 change 域故障分类面，塞进查询只会给出误导性前缀）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct QueryError;

/// 模型清单一行：模型名 + 记录计数（计数 0 也列出）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    /// 模型（表）名。
    pub name: String,
    /// 记录计数。
    pub count: u64,
}

/// 记录信封：key / value 均为 JSON 值（native_db 类型不越信封，无二进制）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RecordEnvelope {
    /// 记录主键（JSON 值）。
    pub key: serde_json::Value,
    /// 记录内容（JSON 对象）。
    pub value: serde_json::Value,
}

/// 分页信封：offset / limit 区间记录 + 该模型全量计数（二者同一读事务快照——并发写下页界与行集自洽，`total` 是页界唯一事实源）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RecordsPage {
    /// 本页记录。
    pub records: Vec<RecordEnvelope>,
    /// 该模型全量计数。
    pub total: u64,
}

/// 表清单一行（db_tables 无参形态的元素）：表名 + 维度 + 记录计数 + 表介绍（介绍由模型类型的 doc 自动派生）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelDoc {
    /// 表（模型）名。
    pub table: String,
    /// 所属库维度。
    pub dimension: DbDimension,
    /// 记录计数。
    pub count: u64,
    /// 表介绍（由模型 doc 派生）。
    pub summary: String,
}

/// 单表字段说明（db_tables 下钻形态）：表级信息 + 字段清单。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct TableDoc {
    /// 表（模型）名。
    pub table: String,
    /// 所属库维度。
    pub dimension: DbDimension,
    /// 表介绍（由模型 doc 派生）。
    pub summary: String,
    /// 主键 / 索引字段线名清单。
    pub key_fields: Vec<String>,
    /// 字段说明清单。
    pub fields: Vec<FieldDoc>,
}

/// 字段说明一行：字段线名 + 类型描述 + 字段 doc。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FieldDoc {
    /// 字段线名（与查询校验同一线名口径）。
    pub name: String,
    /// 类型描述（由类型图派生）。
    pub ty: String,
    /// 字段说明（由字段 doc 派生）。
    pub doc: String,
}

/// 数据维度（信封维度标签 + db 查看命令 scope 入参双职）：`user` 全局库 / `workspace` 每 workspace 库。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum DbDimension {
    /// user 维度（全局库：workspace 注册表 + agent 管理两模型 + 通知收件箱 + 通知渠道配置）
    User,
    /// workspace 维度（每 workspace 一个库文件：会话 / 转录 / explore / change 流程状态 / run 执行图等）
    Workspace,
}

/// store 错误面（命令层以 `.to_string()` 转 `Err(String)`，本类型不进入命令签名）：`Db`（含迁移语境前缀）/ `Canonicalize` / `Conflict`（唯一性查重）/ `NotFound`（miss 非幂等写面）/ `Closed`（关库后的可辨识拒绝面）。`Display` 恒带 `db:` / `canonicalize:` / `conflict:` / `not_found:` / `closed:` 前缀。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreError;

/// native_db 本地库句柄：单文件句柄语义（注入式路径打开，模型组在打开点锁定），私有持有数据库句柄与实例维度，可安全挂 Tauri State，同步调用无需 async。全局库经 `open_global`（workspace 注册表 + agent 管理 + 通知收件箱），workspace 库经 `open_workspace`（轮统计行 / 会话 / 转录 / explore / 会话系统提示词快照 / change 流程状态 / run 执行图 / 默认 agent 治理记录）。单进程约束：同一 db 文件双开不保证安全。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Store;

/// 两级库注册表（挂 Tauri State）：`global` → 全局库（user 维度操作面），`for_root` → workspace 库（per-root 实例缓存复用）。缓存策略为进程生命周期常开（不引入 LRU）；`remove_workspace` 不驱逐缓存实例。另承载跨全局 / workspace 两库的 agent 实例删除与默认 agent 解析面。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceStores;

/// 落库 sink：通知域 `Sink` 的持久化实现——投递先落库（扇出顺序的第一位），落库失败静默降级（不上抛）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreNotificationSink;

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 表名 → 所属数据维度（封闭表注册清单的唯一查询入口）；未知表返回 null。
    fn dimension_of(table: &str) -> Option<DbDimension>;
}

impl Ops for () {
    fn dimension_of(table: &str) -> Option<DbDimension> {
        super::dimension_of(table)
    }
}
