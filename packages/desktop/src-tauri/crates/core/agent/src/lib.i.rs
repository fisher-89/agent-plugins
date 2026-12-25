// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Core.Agent 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/core/agent/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 正文引用的一条（服务端在正文块上给出）。三字段是展示面、可缺省；`raw` 是回放面——反序列化再序列化会规范化原文，故 MUST 原值保全，展示字段 MUST NOT 参与重建。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AgentCitation {
    /// 来源地址
    pub url: Option<String>,
    /// 来源标题
    pub title: Option<String>,
    /// 被引用的原文片段
    pub cited_text: Option<String>,
    /// 该引用的原始 wire 值（任意 JSON，回放唯一事实源；不经类型往返）。
    pub raw: serde_json::Value,
}

/// 一条搜索来源（纯展示字段，不参与回放）：展示面错了只影响呈现，回放走原始 wire 值，故两者分离、互不代偿。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WebSearchSource {
    /// 来源地址
    pub url: String,
    /// 来源标题
    pub title: Option<String>,
    /// 页面时效（服务端给出的原样串，本模块不解析成时间）。
    pub page_age: Option<String>,
}

/// 消息角色三值：言语与回应的区分位。`tool` 一位承载「引擎侧工具结果回流」——工具结果在本词汇里是消息而非独立事件，故消费方按角色分派即已覆盖全部来源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum AgentMessageRole {
    /// 用户言语
    User,
    /// 模型回应
    Assistant,
    /// 引擎侧工具结果回流
    Tool,
}

/// 工具审批档位三档（wire 词 camelCase）：本模块只承载词汇与序，档位到具体工具准入的映射归执行侧——「跳过全部审批」这类决定 MUST NOT 在 core 侧二次判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AgentPermissionMode {
    /// 默认档（需审批的工具在无头会话下直接被拒）
    Default,
    /// 自动接受文件编辑，其余仍需审批
    AcceptEdits,
    /// 跳过全部审批（调试面用；风险由发起方承担）
    BypassPermissions,
}

/// 轮状态的落库 / 出线值域五档。它同时是持久层的编码值域，故**变体序冻结**：新增只能追加在末尾（旧行的变体索引因此不变、零迁移）；`interrupted` 是启动标定的客观终止，与用户主动停止（`stopped`）语义不同，运行期收口 MUST NOT 产出它。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum AgentRunStatus {
    /// 运行中（轮记录初值）
    Running,
    /// 正常收敛（收敛事件未标错）
    Completed,
    /// 失败收敛（引擎报错 / 无收敛事件异常终止 / 落库失败）
    Failed,
    /// 用户主动终止：与失败不同，不记失败原因
    Stopped,
    /// 进程中断后的客观终止：唯一写入点是启动标定，运行期收口 MUST NOT 产生。
    Interrupted,
}

/// 收口档位词汇（两个值）：core 只承载「这一步要收什么形状的东西」，不认识结论语义、也不校验内容——工具定义与判定归执行侧与编排侧。不出线：会话装配词不进前端绑定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum FinishSpec {
    /// 评估步：逐项 checklist 收口
    EvaluatorChecklist,
    /// 决策步：路由决策收口
    Decision,
}

/// ask 装配档位（两值）：`generic` 只阻塞等应答、零编排广播；`flow` 额外把「已开始 / 已解除」广播给编排侧。两值不可合档——合档会让编排面永远多收一份无用广播。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum AskMode {
    /// 只阻塞等应答（通用会话面，应答由聊天窗回流）
    Generic,
    /// 额外广播编排状态（流程会话面，停等态与行内卡据此驱动）
    Flow,
}

/// 收口前钩子档位（单值）：由装配层按会话来源置位，执行侧 MUST NOT 从提示词或工具名旁证推断该不该挂钩。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum BeforeDoneSpec {
    /// 架构域会话的收口自检
    ArchiPreclose,
}

/// 轮级模型档位（两值）：core 只承载「这一轮要哪一档」，档位到具体模型的映射归执行侧、档位语义归编排侧解释。缺省 high——旧形态（不带该字段）的反序列化与单模型时代行为对齐。
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type,
)]
#[serde(rename_all = "lowercase")]
pub enum ModelLevel {
    /// 高能力档（默认）
    #[default]
    High,
    /// 轻量档
    Low,
}

/// 会话级写入禁区规则（相位锁的会话来源载体）：纯数据，归一与顺序归装配层——core 只保管「哪些 glob 要拒、拒时说什么」，MUST NOT 解释路径语义。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionProtectRule {
    /// 保护 glob（装配层已归一：相对形态带 `**/` 前缀、绝对形态原样）。
    pub glob: String,
    /// 拒绝串模板（可携占位符，如路径与被改名的目标）；占位符替换由判定面完成，本模块只保管模板。
    pub reason: String,
}

/// 会话级注入六位（线面 snake_case，逐位可缺省）：会话建立时一次性定下的装配输入。每一位的「未设」都**不是**「按默认来」的同义语——六位各自缺省语义不同，且 ask 位的缺省是显式禁用（fail-closed）。工具定义与准入档的唯一真源在执行侧挂载清单，core 只承载名字与档位词汇。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct SessionInjections {
    /// 会话系统提示词快照正文；null = 本会话不注入 System 消息。合成与拍存归装配层，core 只作不透明承载。
    pub preamble: Option<String>,
    /// 本轮下发的工具名清单；null = 用执行侧内建集合，非 null = 按清单序过滤。非法名在装配期即失败，本模块不兜底。
    pub tools: Option<Vec<String>>,
    /// 收口档位；缺省 = 本步无收口工具。
    pub finish: Option<FinishSpec>,
    /// ask 装配档位；缺省 = **显式禁用**（该会话拿不到 ask 工具），不是「尚未实现」——装配层 MUST 逐臂显式置位，MUST NOT 把「忘了配」当成某种默认。
    pub ask: Option<AskMode>,
    /// 会话级写入禁区规则；null = 不追加。位次在内置规则之后、用户规则之前——先后即优先级，故顺序不是实现细节。
    pub protect: Option<Vec<SessionProtectRule>>,
    /// 收口前钩子档位；缺省 = 不装配。
    pub before_done: Option<BeforeDoneSpec>,
}

/// 会话来源归属（会话级而非轮级）：来源受控字符串 + 来源内定位。会话清单按它过滤，故它是「这条会话从哪来」的唯一依据——消费方 MUST NOT 用配置快照里的字段反推来源。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionProvenance {
    /// 来源受控字符串（如调试面 / 探索 / 流程步；受控集合由发起方约束，本模块不封闭枚举）。
    pub source: String,
    /// 来源内定位（指向来源侧记录的主键串）；null = 该来源没有内层定位（如调试会话）。
    pub source_ref: Option<String>,
}

/// 会话记录的契约形态：进程内的两半在这里合成一份可出线的记录。双 id 是**两个不同身份**——本模块铸的 id 是寻址与主键，引擎侧句柄只是可空的外部映射，两者 MUST NOT 互换或互相顶替。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    /// 本模块铸造的会话 id（寻址键与落库主键，进程内全局唯一）。
    pub id: String,
    /// 引擎侧句柄（引擎上报的会话标识，双 id 映射的落库半边）；null = 引擎未上报。MUST NOT 用它做本模块的寻址。
    pub remote_session_id: Option<String>,
    /// 建立该会话时的装配配置快照（任意 JSON，不透明）：存快照而非跨库引用，会话因此对配置改名免疫；本模块不解释其内容。
    pub config_snapshot: serde_json::Value,
    /// 来源归属（会话级）。
    pub provenance: SessionProvenance,
    /// 建档时刻（UTC unix 毫秒）
    pub created_at: i64,
    /// 最近更新时刻（UTC unix 毫秒）；引擎上报句柄时会刷新它。
    pub updated_at: i64,
}

/// 一轮的统计行（每轮一行，出线 DTO）：会话清单、历史重放与实时终态三处同型——发起时它是 running 行，收敛后同一行补上统计。故「一轮在界面上的样子」只有一个形状，实时与回放因此同构。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TurnSummary {
    /// 轮 id（持久层在工作区库域内分配）
    pub turn_id: i64,
    /// 所属会话 id
    pub session_id: String,
    /// 轮状态（阶段值域见该词表）。
    pub status: AgentRunStatus,
    /// 开始时刻（UTC unix 毫秒）
    pub started_at: i64,
    /// 结束时刻（UTC unix 毫秒）；null = 仍在运行。
    pub finished_at: Option<i64>,
    /// 引擎自报的收敛轮数；null = 引擎未上报（缺席合法，不是 0）。
    pub num_turns: Option<u64>,
    /// 该轮成本（美元）；null = 引擎未上报。
    pub cost_usd: Option<f64>,
    /// 运行时长（毫秒）；null = 引擎未上报。
    pub duration_ms: Option<u64>,
    /// 失败原因（失败收敛的根本原因：引擎失败 / 无收敛事件 / 落库失败）；非失败轮为 null。
    pub error: Option<String>,
}

/// 会话聚合统计（**现算不维护累计列**）：从轮行与转录当场算出，故任一项都可缺席（降级不违约）——消费方 MUST NOT 把 null 读成 0。合计值只在本形状里出现，MUST NOT 另立一份缓存形状。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionStats {
    /// 轮数（轮统计行行数）
    pub turn_count: u64,
    /// 累计墙钟毫秒（各轮时长求和）；全部缺席为 null。
    pub total_duration_ms: Option<u64>,
    /// 累计输入 token；缺席合法。
    pub input_tokens: Option<u64>,
    /// 累计输出 token；缺席合法。
    pub output_tokens: Option<u64>,
    /// 累计缓存命中读取 token（输入侧子集，缓存命中率 = 本值 / 输入 token）；缺席合法。
    pub cached_input_tokens: Option<u64>,
    /// 累计缓存写入 token（输入侧子集）；缺席合法。
    pub cache_creation_input_tokens: Option<u64>,
}

/// 会话系统提示词快照的**只读**出线面：只在单查路径携带，清单路径恒缺席——快照拍存后不可变，没有写命令也没有编辑面，故它只描述「当时注入了什么」，MUST NOT 被当作可变配置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionPreambleInfo {
    /// 拍存时刻（UTC unix 毫秒）
    pub saved_at: i64,
    /// 快照正文（可能为空串：快照成立但无正文，此时该会话零 System 消息）。
    pub content: String,
}

/// 会话工具面单查面的出线项，也是 `tool_surface` 投影的元素形状（同一事实单一形状）：三字段是工具定义的引擎抽象键名（`name` / `description` / `parameters`，不按 provider 协议改名）；`parameters` 为不透明 JSON（不裁剪、不改写）。不落库。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionToolInfo {
    /// 工具名
    pub name: String,
    /// 工具描述原文
    pub description: String,
    /// 参数 JSON Schema 原文（不透明 JSON：不裁剪、不改写、不按协议改名）。
    pub parameters: serde_json::Value,
}

/// 一条会话的完整呈现单位：记录 + 现算统计 + 轮行随行。三者同一次读取快照内产出，消费方 MUST NOT 跨来源拼装其中任一部件（拼装会造出彼此不一致的「一条会话」）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    /// 会话记录
    pub row: SessionRow,
    /// 现算聚合统计
    pub stats: SessionStats,
    /// 轮统计行（发起顺序）——历史展示与重放部件共用同一份。
    pub turns: Vec<TurnSummary>,
    /// 系统提示词快照；清单路径恒缺席（且实现不读快照表），单查路径在场。
    pub preamble: Option<SessionPreambleInfo>,
}

/// 会话清单分页信封：本页条目 + 过滤集全量计数。页界由 `total` 导出，MUST NOT 用「本页长度 === limit」猜下一页——最后一页可能恰好装满。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionPage {
    /// 本页会话（按最近更新降序的稳定序）
    pub sessions: Vec<SessionSummary>,
    /// 过滤集全量计数（分页前计数，非本页长度；越界 offset 返回空页而本值仍是全量）
    pub total: u64,
}

/// 轮收口的中性形状：落库的轮行与出线的终态共用它（同一事实不设第二份形状）。统计字段与收敛事件同源，`usage` 是原值透传——转录里已有收敛事件，这里只随行携带，MUST NOT 另立一份用量模型。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TurnOutcome {
    /// 轮 id（持久层分配；与事件信封的轮归属同源）
    pub turn_id: i64,
    /// 收敛状态
    pub status: AgentRunStatus,
    /// 轮起点（UTC unix 毫秒）：终态行与订阅面投影共用，落库侧按轮 id 更新行、不重写该列。
    pub started_at: i64,
    /// 收敛时刻（UTC unix 毫秒）
    pub finished_at: i64,
    /// 收敛轮数；缺席合法。
    pub num_turns: Option<u64>,
    /// 运行时长（毫秒）；缺席合法。
    pub duration_ms: Option<u64>,
    /// 总成本（美元）；缺席合法。
    pub cost_usd: Option<f64>,
    /// 用量原值（收敛事件的用量对象原样透传，任意 JSON）：键面由引擎给出，本模块不封闭其键集。
    pub usage: serde_json::Value,
    /// 失败原因（仅失败收敛记因；用户主动终止不记因——那不是失败）。
    pub error: Option<String>,
    /// 引擎侧会话标识（双 id 映射的出线半边，与 `SessionRow.remoteSessionId` 同义）；缺席合法。
    pub remote_session_id: Option<String>,
    /// 本轮以软停止（排队消息打断）收敛：区别于用户硬停止，宿主（流程 worker）可据其续跑排队队列。
    #[serde(default)]
    pub soft_stopped: bool,
}

/// 消息内块：Text / Thinking / ToolUse / ToolResult / WebSearch 五变体 （tag `kind`，camelCase）。 词汇仍**协议中立**（core 不认识 anthropic / rig）：`WebSearch` 是 provider 服务端工具块的通用表达，`citations` 是其正文引用—— - `raw_use` / `raw_result` 为**回放唯一事实源**（`encrypted_content` 等不可 推导字段原样保全，展示字段 MUST NOT 参与重建）； - `citations` 与 `WebSearch` 均为新变体 / 带默认值字段，事件 payload 是自 描述 JSON，落库**无需 store schema 版本升级**；旧事件缺 `citations` 读出 `None`。 已知代价（边界条 15）：旧客户端读到含 `WebSearch` 块的事件会在**整条事件 解码**时失败（不是少显示一张卡），仓库不提供降级分支。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AgentBlock {
    /// 文本块（assistant 正文 / user 输入）：`citations` 为正文引用 （`None` = 无引用；**序列化落 `null`，键恒在**——旧 JSON 缺键仍读出 `None`）。属性面只标 `default`：`skip_serializing_if` 无法在 unified 相位模型下表达，加则 bindings 分裂为相位伴生类型。
    Text,
    /// 思考块：**一条 provider 推理载荷一块**（多块保原序，MUST NOT 拼接—— 文本与凭证逐块配对，拼成一条即与凭证失真）。 `thinking` 为**展示**字段（前端渲染；显示被省略时为空串）。`signature` / `redacted` 为**回放凭证**，两者互斥： - `signature`：text 块的签名（密文，装全量推理原文，provider 据此重建 思考）。**空 `thinking` 且带 signature 是正常形态**（显示省略 / adaptive thinking 只回凭证），故不可据此丢弃块； - `redacted`：安全过滤后的加密载荷（无可读文本，`thinking` 恒空串）。 两者皆 `None` 的块不可回放（无凭证的思考块发回即被拒），只作转录留痕。 属性面只标 `default`（沿 `Text.citations` 同款措辞：键恒在、值可 `null`， 旧 JSON 缺键读出 `None`）。
    Thinking,
    /// 工具调用块（`input` 为原 JSON，结构由具体工具自解释）
    ToolUse,
    /// 工具结果块（`content` 已扁平化为字符串；`is_error` 缺失视作 false）
    ToolResult,
    /// 云端 `web_search` 服务端工具块：一次 `server_tool_use` 与其配对 result 的**原子表达**（`id` 同两侧配对键）。 `query` / `results` / `error` 为展示字段（不参与回放重建）； `raw_use` / `raw_result` 为回放唯一事实源。use 与 result 被拆进两条 assistant 消息时投两块（use 侧 `raw_use` 有值、result 侧为 `None`）。 展示字段与 raw 字段**一律落键、值可 `null`**（`results` 缺省落 `[]`）： 属性面只标 `default`，`skip_serializing_if` 会令 bindings 分裂出相位 伴生类型（统一形态的前提，见 D1）。 服务端工具调用 id（= 配对 result 的 `tool_use_id`） 查询词（`server_tool_use.input.query`；孤儿 result 块为空串） 来源列表（展示字段；空数组落 `[]`，键恒在） 搜索错误码（`web_search_tool_result_error.error_code`） 原始 wire 值（`server_tool_use` 原文；回放源） 原始 wire 值（`web_search_tool_result` 原文；回放源）
    WebSearch,
}

/// token 级增量载荷（思考/回复可辨；serde 内部 tag camelCase，与块模型同式）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum AgentDelta {
    /// 文本增量
    Text,
    /// 思考增量
    Thinking,
}

/// 统一事件信封：每事件携带 `turn_id`（轮归属）、`seq`（单调序号，入库排序 键）与时间戳；`kind` 扁平进线格式（线格式 = 落库形态（密封） = 前端 DTO 基准）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AgentEvent {
    /// 轮归属：**持久层权威分配的轮 id**（内核 `begin_turn` 经 `sink.begin_turn` 取得，与轮统计行主键同源），一轮内全部事件（含 `MessageDelta`）同值；`None` 仅出现在无轮归属的构造面（测试夹具 / 手工构造）。 与该层 `TurnDone.session_id`（引擎侧会话标识，双 id 映射半边）语义 **完全不同**，MUST NOT 互相替代或混用命名。 属性面只标 `default`：`skip_serializing_if` 无法在 unified 相位模型下 表达，加则 bindings 分裂为相位伴生类型（沿 `Text.citations` 同款措辞）； 线格式键恒在、值可 `null`。
    pub turn_id: Option<i64>,
    /// 单调序号，会话级续排
    pub seq: u64,
    /// 事件盖戳时刻（UTC unix 毫秒）
    pub timestamp_ms: i64,
    /// 事件类别（serde 内部 tag 扁平）
    pub kind: AgentEventKind,
}

/// 轮内事件类别（serde 内部 tag `kind`，camelCase 线格式）：run 启动、token 增量、对话消息、system 通知、轮收敛与未识别透传六变体——轮收敛事件是唯一驱动状态机收敛的变体。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum AgentEventKind {
    /// run 启动（源自 system/init）：模型、会话、工具与 MCP 服务器清单
    RunStarted,
    /// token 级增量（ephemeral）：只上传输面，store 永不见；配对键沿用 `parent_tool_use_id` 词汇（子代理归因一处两用）
    MessageDelta,
    /// 对话消息（user 言语 / assistant 回应 / tool 结果管道）
    Message,
    /// system 通知（permission_denial / api_retry 等，subtype 不做封闭枚举）
    SystemNotice,
    /// 轮收敛事件：唯一驱动状态机收敛的变体，字段面 = 统计唯一口径（由内核 收口写轮行，引擎无第二口径）
    TurnDone,
    /// 未识别事件透传（未知 type / 非 JSON 行）：原文完整保留
    Raw,
}

/// run 生命周期状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum AgentRunState {
    /// 运行中（初态）
    Running,
    /// 正常收敛（result 事件 is_error=false）
    Completed,
    /// 失败收敛（result 事件 is_error=true）
    Failed,
    /// 用户主动终止收敛（agent_stop 显式请求，语义区别于 CLI 失败）
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AgentRunner;

/// 引擎会话句柄（进程内，字段私有）：驱动句柄 + 事件接收端 + 提问通道，不出线。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AgentSession {
    /// 观察回流：引擎产未盖戳事件种类，seq / 时间戳由内核统一盖戳 —— 形状留白（`tokio::sync::mpsc::Receiver<AgentEventKind>`）
    pub observations: serde_json::Value,
    /// 轮驱动：单问送达（一轮一命——引擎泵服务恰此一问后返回，观测通道随 之关闭） —— 形状留白（`tokio::sync::mpsc::Sender<TurnQuestion>`）
    pub questions: serde_json::Value,
    /// 运行句柄（逻辑终止信号，kill 机制归租户实现）
    pub handle: RunHandle,
    /// 用户 → turn 的单向注入（补充说明 / steer）：发送端交内核登记，接收入端 由引擎侧建通道时交给泵并随本轮 loop 生命周期存亡（一轮一命不破）。 —— 形状留白（`tokio::sync::mpsc::UnboundedSender<crate::steer::SteerMessage>`）
    pub steers: serde_json::Value,
}

/// 会话启动失败三类（CLI 不可发现 / 启动进程失败 / 配置缺失）：文案只区分成因，不解释配置从何而来。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum AgentStartError {
    /// CLI 不可发现
    CliMissing,
    /// 启动进程失败
    SpawnFailed,
    /// 启动所需配置缺失或非法（认证凭据未配 / 模型标识缺失 / 引用的会话 不存在或不属产出方等；消息区分成因）。中性命名：契约面不解释配置 从何而来，也不出现任何引擎字样。
    ConfigMissing,
}

/// ask 应答注册表（内存态，进程生命周期，应用重启即清空）：会话级阻塞应答 通道，键 = core 铸会话 id（进程内唯一，与 [`crate::StopRegistry`] 同型）。 **零编排域类型**：不认识 workspace root 与 change——流程侧的两段寻址由壳层 翻译为会话 id 后投递；编排状态广播不在本表内（见 `AskPort`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AskRegistry;

/// 内核泵输出：盖戳后的全量观察（传输面）与轮终态（与实时同构）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum KernelOutput {
    /// 盖戳后观察事件（增量与密封全量流出；落库归 sink 半边）
    Observation,
    /// 轮终态（与实时事件同构流出）
    TurnFinished,
}

/// 建行入参形态：id 由内核铸造后传入；时间戳由 sink 落库侧取值（core 契约 不携带时钟语义）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct NewSessionRow {
    /// core 铸会话 id
    pub id: String,
    /// 装配配置快照（JSON 形态）
    pub config_snapshot: serde_json::Value,
    /// 来源归属
    pub provenance: SessionProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunHandle;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RunStateMachine;

/// 提前 resolve 产物：会话建立与轮注册的同步段完成后的运行中轮句柄。三件 公开字段即命令面装配 running 态轮行所需的全部信息；驱动经 [`Self::drive`]。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct RunningTurn {
    /// 所属会话 id
    pub session_id: String,
    /// 轮 id（sink 分配）
    pub turn_id: i64,
    /// 开始时间（UTC unix 毫秒）
    pub started_at: i64,
}

/// 轮级上下文：workspace root + permission-mode + 模型等级。serde 不加 `deny_unknown_fields`（未知字段忽略）——additive 演进不破线格式。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionCtx {
    /// 工作目录（隐含当前 workspace root，无用户输入）
    pub workspace_root: String,
    /// permission-mode 档位
    pub permission_mode: AgentPermissionMode,
    /// 模型等级（缺省 High，旧形态 JSON 反序列化承接）
    pub model_level: ModelLevel,
}

/// 会话内核：治理面 + 运行面驱动（组合根装配；内核自身零引擎 / 零持久化 技术知识）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionKernel;

/// 会话建立参数（协议唯一入口的入参）：注入面 + 上下文 + 会话引用 + core 铸 会话 id + 引擎侧先行句柄（Continue 时由编排侧自会话记录提取回供；New 恒 None）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct SessionOpen {
    /// 会话级注入（injections/轮分离不变量的会话级半边）
    pub injections: SessionInjections,
    /// 轮级上下文
    pub ctx: SessionCtx,
    /// 会话引用
    pub session: SessionRef,
    /// core 铸的会话 id（ask 注册表登记键；引擎侧另持自己的 `sdk-…` 标识，两者 不同义，MUST NOT 互换）
    pub session_id: String,
    /// 引擎侧先行句柄（引擎自译为传输层形态；None 即全新会话）
    pub prior_handle: Option<String>,
}

/// 查询契约（core 定接口、infra 实现）：会话清单聚合 / 转录重放 / 对账重导。 查询面不要求运行进程存活；统计与附带字段缺席合法缺省（降级不违约）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionQuery;

/// 会话引用（协议寻址单位）：`New` 建立新会话；`Continue { id }` 以既有会话 续发新一轮。`--continue` 类隐式续会话不进参数面。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum SessionRef {
    /// 新建会话
    New,
    /// 以既有会话续发
    Continue,
}

/// write-through 持久面（core 定契约、infra 实现）：内核收到密封事件 / 轮 收口即经本契约原子落盘；增量（`MessageDelta`）永不见于本契约——实现方 仍应防御性忽略（纵深，与内核泵分类互补）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionSink;

/// 会话实时流条目（core 中性载体）：事件（含 ephemeral delta）与轮终态两变体。 非 IPC 信封、不序列化——信封投影归命令层（core MUST NOT 认识 IPC 形态）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum SessionStreamItem {
    /// 盖戳后的观察事件（增量与密封同源）
    Event,
    /// 轮终态（末条，投递后条目除名）
    Finished,
}

/// 订阅端收尾原因（两态均由订阅端断流收尾，不投伪终态）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "PascalCase")]
pub enum SessionStreamRecvError {
    /// 广播窗口溢出（携丢弃条数）：消费慢于生产，客户端据断流重放重订
    Lagged,
    /// 条目已除名且缓冲排空（轮终态已投递）
    Closed,
}

/// 会话级实时流注册表（内存态，进程生命周期，应用重启即清空）：键 = core session id（core 铸 id 进程内全局唯一，免复合键），与 [`crate::StopRegistry`] 同型托管为壳层 `Arc` 单例。条目生命周期 = 一轮：`begin` 登记、`publish` 投递、`finish` 投终态即除名。零 store 依赖（订阅面纯实时，不补发库内快照）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionStreamRegistry;

/// 订阅句柄：`since_seq` 过滤与 lagged 判别在此内聚（core 单点，命令层零过滤）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SessionStreamSubscription;

/// 补充说明载荷：`text` 为原样文本，`ack` 是「已入本轮史」的逐条确认。 每条消息自带一个 ack，是「不合并」在类型上的载体——三条在途 = 三个 ack。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SteerMessage {
    pub text: String,
    /// 形状留白（`oneshot::Sender<()>`）
    pub ack: serde_json::Value,
}

/// 运行中会话的排队 prompt 表（内存态，进程生命周期，应用重启即清空）：键 = core 铸会话 id —— 激活 / 入队 / 取队首 / 关闭。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PromptQueue;

/// steer 注入注册表（内存态，进程生命周期，应用重启即清空）：会话级单向 通道，键 = core 铸会话 id（与 [`crate::StopRegistry`] / [`crate::AskRegistry`] 同址同键空间）。 **零编排域类型**：不认识 workspace root 与 change——两段寻址由壳层翻译为 会话 id 后投递；编排状态广播不在本表内。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SteerRegistry;

/// 停止注册表（内存态，进程生命周期，应用重启即清空）：运行中会话的停止 句柄登记，键 = core session id（core 铸 id 进程内全局唯一，免复合键）。 会话为逻辑寻址单位——CLI 每轮进程、SDK 每轮泵任务，actor 统一为逻辑层。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StopRegistry;

/// 轮级驱动词汇：一次提问。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TurnQuestion {
    /// 提示词（必填，空串交由上层参数面禁用）
    pub prompt: String,
}

/// 内核轮请求：命令 / 组合根侧的一轮发起入参（快照由组合根组装、内核不 解释）。`prior_handle` 为引擎侧先行句柄（Continue 时组合根自会话记录 提取，经 [`SessionOpen`] 回供引擎）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct TurnRequest {
    /// 会话引用（New 建会话行；Continue 沿用既有行）
    pub session: SessionRef,
    /// 轮提问
    pub question: String,
    /// 会话级注入
    pub injections: SessionInjections,
    /// 轮级上下文
    pub ctx: SessionCtx,
    /// 来源归属（缺省 debug）
    pub provenance: SessionProvenance,
    /// 装配配置快照（JSON 形态，内核不解释）
    pub config_snapshot: serde_json::Value,
    /// 引擎侧先行句柄（New 恒 None）
    pub prior_handle: Option<String>,
}

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 铸造一个新会话 id（`ses-<进程内计数>-<毫秒时戳>`）：铸 id 是核心域的单点，MUST NOT 由调用方或引擎侧另铸——id 同时是寻址键与落库主键，两个铸造点就会撞键。进程内全局唯一（计数 + 毫秒双保险），故注册表可以用裸 id 作键、免复合键。
    fn new_session_id() -> String;

    /// 转录里 `TurnDone.usage` 按给定键求和（`input_tokens` / `output_tokens`）：全缺席返回空（缺席是合法缺省、不是 0），部分在场则饱和求和。会话统计与编排步级 token 消耗共用这一份实现，调用方 MUST NOT 另算。
    fn sum_usage_tokens(events: &[AgentEvent], key: &str) -> Option<i64>;
}

impl Ops for () {
    fn new_session_id() -> String {
        super::session::new_session_id()
    }

    fn sum_usage_tokens(events: &[AgentEvent], key: &str) -> Option<i64> {
        super::usage::sum_usage_tokens(events, key)
    }
}
