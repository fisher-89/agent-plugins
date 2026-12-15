// 生成于 archi-api 0.1.0 · common.json@sha256:1f8f0ec14abb —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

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
}

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type NewSessionId = fn() -> String;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: NewSessionId = super::session::new_session_id;
