use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use agent::{
    AgentBlock, AgentEventKind, AgentMessageRole, AgentPermissionMode, RunHandle, SteerMessage,
};
use futures::StreamExt;
use orchestration::state::AskPayload;
use orchestration::{ask as ask_tool, finish};
use rig::completion::{CompletionRequest, FinishReason, Usage};
use rig::driver::DynModel;
use rig::message::{Message, ToolCall, ToolResult, ToolResultContent};
use rig::operation::Completion;
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};

use crate::sdk::archi_tool::ArchiContext;
use crate::sdk::before_done::BeforeDoneHook;
use crate::sdk::blocks::project_choice;
use crate::sdk::config_propose::ConfigContext;
use crate::sdk::context::{ContextDefense, DefenseNotice};
use crate::sdk::db_tool::DbContext;
use crate::sdk::explore_note::ExploreNoteContext;
use crate::sdk::log::append_engine_log;
use crate::sdk::mount::{self, ToolExec};
use crate::sdk::protect::ProtectRules;
use crate::sdk::{compact, context, normalize, policy, sandbox, tools, web_search};

/// 正常收敛 / 失败收敛的 `TurnDone.subtype`（core 协议收敛事件口径）。
const SUBTYPE_SUCCESS: &str = "success";

/// **单轮**续跑上限（`pause_turn` 续跑计数轴；与
/// `web_search::WEB_SEARCH_MAX_USES`（单请求搜索次数上限）是两个概念——
/// 常量名 / 注释 / 日志字段 MUST NOT 混用）。
const PAUSE_TURN_MAX_CONTINUATIONS: u32 = 5;

/// `pause_turn` 的 rig 终局标记（`FinishReason::Other("pause_turn")` 的原值）。
const PAUSE_TURN_REASON: &str = "pause_turn";

/// Anthropic `model_context_window_exceeded` 的 rig 终局标记原值：输入 + 输出
/// 越过上下文窗时 4.5+ 模型以该 `stop_reason` 停止（更早代际是请求期 400）。
const CONTEXT_WINDOW_EXCEEDED_REASON: &str = "model_context_window_exceeded";

/// 截断留痕的 notice subtype（开放词典，与 `api_retry` / `context_pruned` 同列）。
const TRUNCATED_SUBTYPE: &str = "output_truncated";

/// 拒答失败成因的 TurnDone subtype / 记因通知 subtype（provider 安全分类器
/// 拦截，rig `FinishReason::ContentFilter`）。
const SUBTYPE_MODEL_REFUSED: &str = "model_refused";

/// 未识别终局的失败成因 subtype（provider 返回了本地词汇之外的 `stop_reason`，
/// 如第三方网关自造值——fail-closed，不静默当成功）。
const SUBTYPE_UNEXPECTED_FINISH: &str = "unexpected_finish";

/// 提供者 IO 活性护栏
const REQUEST_LIVENESS: Duration = Duration::from_secs(300);
/// 流帧空闲预算分档宽于请求相位
const FRAME_IDLE: Duration = Duration::from_secs(600);

/// 提供者 IO 重试护栏
const STREAM_RETRY_MAX: u32 = 3;
const STREAM_RETRY_BACKOFF: Duration = Duration::from_secs(2);
const STREAM_RETRY_BACKOFF_STEP: u32 = 4;

/// 提供者 IO 活性预算
#[derive(Debug, Clone, Copy)]
pub(crate) struct StreamLiveness {
    /// 请求相位预算（`model.stream` 发起 + 响应头）
    pub(crate) request: Duration,
    /// 流帧空闲预算（相邻 SSE 帧间隔）
    pub(crate) frame: Duration,
}

impl Default for StreamLiveness {
    fn default() -> Self {
        Self {
            request: REQUEST_LIVENESS,
            frame: FRAME_IDLE,
        }
    }
}

/// 提供者 IO 失败重试预算（泵装配缺省，测试注小值）。
#[derive(Debug, Clone, Copy)]
pub(crate) struct StreamRetry {
    /// 同轮重发上限（不含首发；耗尽以 api_error 失败收敛）
    pub(crate) max_attempts: u32,
    /// 退避基数（指数步进 ×4：2s → 8s → 32s）
    pub(crate) backoff_base: Duration,
}

impl Default for StreamRetry {
    fn default() -> Self {
        Self {
            max_attempts: STREAM_RETRY_MAX,
            backoff_base: STREAM_RETRY_BACKOFF,
        }
    }
}

impl StreamRetry {
    /// 第 n 次（1 起）重试的退避间隔（基数 × 4^(n-1)）。
    fn backoff(&self, attempt: u32) -> Duration {
        self.backoff_base * STREAM_RETRY_BACKOFF_STEP.saturating_pow(attempt - 1)
    }
}

/// ask 执行上下文（per-turn 铸造，按 `injections.ask` 位；`None` = 档位未装配，
/// 工具调用以 is_error 回灌）。
pub(crate) struct AskContext {
    /// 会话级应答注册表（壳层托管、组合根注入）
    pub(crate) registry: Arc<agent::AskRegistry>,
    /// 注册表键：core 铸会话 id（**不是** [`LoopTurn::session_id`]——后者是引擎侧
    /// `sdk-…` 标识，两者同名不同义，误用表现为「应答永远 miss」）
    pub(crate) core_session_id: String,
    /// 编排侧状态面（仅 `Flow` 档消费；`Generic` 档恒 `None`）
    pub(crate) port: Option<Arc<dyn orchestration::port::AskPort>>,
}

/// 单轮驱动入参（协议轮参数的 loop 投影；引擎侧会话标识每轮铸造）。
pub(crate) struct LoopTurn {
    /// 轮提问
    pub question: String,
    /// 工作目录
    pub cwd: PathBuf,
    /// permission-mode 档位
    pub permission_mode: AgentPermissionMode,
    /// 模型标识（RunStarted 上报口径）
    pub model_name: String,
    /// 引擎侧会话标识（每轮 `sdk-` 前缀铸造，经 RunStarted / TurnDone 上报，
    /// 内核写双 id 映射落库半边）
    pub session_id: String,
    /// 上下文窗防线（runner 侧解析缺省；引擎内部通道，core 契约零触）
    pub defense: ContextDefense,
    /// 提供者 IO 活性预算（缺省缺省常量；泵装配缺省，测试注小值）
    pub liveness: StreamLiveness,
    /// 提供者 IO 失败重试预算（泵装配缺省，测试注小值）
    pub retry: StreamRetry,
    /// 会话级注入（definitions 组装唯一源：收窄子集 + Explore 枚举追加专用
    /// 工具；`ask` 位按会话档位由装配层逐臂显式置位）
    pub injections: agent::SessionInjections,
    /// `create_explore_note` 专用工具执行上下文（per-turn 铸造随轮携带；
    /// `None` = 未装配——非 explore 会话恒 None，专用工具调用以 is_error 回灌）
    pub explore_note: Option<ExploreNoteContext>,
    /// 架构只读工具执行上下文（per-turn 铸造随轮携带；`None` = 未装配——非
    /// Archi 会话恒 None，工具调用以 is_error 回灌）
    pub archi: Option<ArchiContext>,
    /// ask 执行上下文（per-turn 铸造，按 `injections.ask` 位；`None` = 档位未
    /// 装配——工具调用以 is_error 回灌）
    pub ask: Option<AskContext>,
    /// 两只 DB 只读工具的执行上下文（per-turn 铸造随轮携带；`None` = 未装配——
    /// 非 explore / change 会话恒 None，工具调用以 is_error 回灌）
    pub db: Option<DbContext>,
    /// `propose_config` 执行上下文（per-turn 铸造随轮携带；`None` = 未装配——
    /// 非 config 会话恒 None，工具调用以 is_error 回灌）
    pub config: Option<ConfigContext>,
    /// 写入保护规则集（泵起播时装配一次、随轮携带；loop 纯消费——与
    /// `defense` / `retry` / `liveness` 同列的「装配点算好」载荷）
    pub protect: ProtectRules,
    /// Anthropic 云端 `web_search` 服务端工具开关（**已按协议门控**的最终
    /// 值——门控在组合根解析期完成，loop 零协议判定）；真才挂 provider tool
    pub web_search: bool,
    /// 思考强度旁路载荷（**已按协议 shaping** 的 wire 载荷——shaping 在
    /// `sdk/effort.rs` 单点完成，本模块零协议判定、零键名字面量）；留空即
    /// `None`（请求体零新增键）
    pub effort_params: Option<serde_json::Value>,
    /// 收口前钩子（装配层按会话注入面档位铸造；`None` = 不装配——loop 侧零开销）。
    /// 单 turn 一实例、状态不跨轮复用；loop 只按生命周期调用、不认识钩子语义
    pub before_done: Option<Arc<dyn BeforeDoneHook>>,
}

/// 请求边界 drain：把在途补充说明逐条落成「独立 user 密封事件 + 独立史消息 +
/// 独立 ack」。返回 `false` = 事件通道已关闭（调用方直接 `return history`），
/// 此时不补 ack——剩余项随接收入端 drop 收 `Err`（drop-Err 是送达语义的诚实面）。
///
/// 循环而非单次 `recv`：一次边界把全部在途项取走，后几条不滞留到下个边界。
/// 必须 push **新的** `Message::user`（不并入 `tool_results` 那条）：rig 0.43.0
/// 不合并相邻同角色消息，openai 侧展开会把 user 文本排到 tool 之前（provider 400）。
async fn drain_steers(
    steers: &mut mpsc::UnboundedReceiver<SteerMessage>,
    history: &mut Vec<Message>,
    sender: &mpsc::Sender<AgentEventKind>,
) -> bool {
    while let Ok(steer) = steers.try_recv() {
        let ok = sender
            .send(AgentEventKind::Message {
                role: AgentMessageRole::User,
                blocks: vec![AgentBlock::Text {
                    text: steer.text.clone(),
                    citations: None,
                }],
                parent_tool_use_id: None,
            })
            .await
            .is_ok();
        if !ok {
            return false;
        }
        history.push(Message::user(steer.text));
        let _ = steer.ack.send(());
    }
    true
}

/// loop 主体
pub(crate) async fn run(
    model: &DynModel<Completion>,
    turn: &LoopTurn,
    mut history: Vec<Message>,
    mut steers: mpsc::UnboundedReceiver<SteerMessage>,
    sender: mpsc::Sender<AgentEventKind>,
    handle: RunHandle,
) -> Vec<Message> {
    let started = Instant::now();
    let mut usage = TurnUsage::default();
    // 下发面单源：挂载清单按会话注入面组装，RunStarted.tools 与成员校验自同一
    // 清单派生（零第二份名单——定义 / 上报 / 校验三者天然一致）。非法名 `Err`
    // 不静默降级为空工具面（降级会让模型「什么都不能用」而非可归因报错）
    let mounts = match mount::definitions(&turn.injections, &turn.question) {
        Ok(mounts) => mounts,
        Err(error) => {
            append_engine_log(&format!(
                "loop 工具面装配失败 session={} cause={error}",
                turn.session_id
            ));
            finish_error(&sender, 1, started, &usage, turn, "tool_mount_error", error).await;
            return history;
        }
    };
    let dispatched: Vec<String> = mounts
        .iter()
        .map(|mount| mount.definition.name.clone())
        .collect();

    // run 启动事件（core 协议 RunStarted 的 model / session / tools 口径；MCP 恒空）
    let started_ok = sender
        .send(AgentEventKind::RunStarted {
            model: Some(turn.model_name.clone()),
            session_id: Some(turn.session_id.clone()),
            tools: dispatched.clone(),
            mcp_servers: Vec::new(),
        })
        .await
        .is_ok();
    if !started_ok {
        append_engine_log(&format!(
            "loop 事件通道关闭退出（RunStarted 发送）session={}",
            turn.session_id
        ));
        return history; // 消费端关闭：泵自行退出
    }
    // 用户提示词：密封入史（时间线事件 + 入史；重建史尾追加新轮提示）
    let prompt_ok = sender
        .send(AgentEventKind::Message {
            role: AgentMessageRole::User,
            blocks: vec![AgentBlock::Text {
                text: turn.question.clone(),
                citations: None,
            }],
            parent_tool_use_id: None,
        })
        .await
        .is_ok();
    if !prompt_ok {
        append_engine_log(&format!(
            "loop 事件通道关闭退出（user 提示词发送）session={}",
            turn.session_id
        ));
        return history;
    }
    history.push(Message::user(turn.question.clone()));

    // 收口前钩子起手（装配层注入；`None` = 零开销）。T1 的「本 turn 写过架构域」
    // 标记由钩子在 `observe_tool` 内跨轮累积——写入常发生在收口前的另一轮
    if let Some(hook) = &turn.before_done {
        hook.start(turn).await;
    }
    // 轮驱动主循环：不设轮数上限（change 任务重型 phase agent 的工具轮数
    // 远超手数启发，熔断误伤正常收敛）；失控防护交停止信号、活性护栏与
    // 空轮收敛三线。每轮内含**续跑循环**（`pause_turn` 独立计数轴：续跑不
    // 计轮数、不发第二条 RunStarted、不吃流重试预算）
    let mut turn_index: u64 = 1;
    loop {
        // 轮间空档停止检查（泵 select 之外的快速路径）
        if handle.stop_requested() || handle.soft_stop_requested() {
            append_engine_log(&format!(
                "loop 停止截停（轮间快速路径）session={} turn_index={turn_index}",
                turn.session_id
            ));
            return history;
        }
        // 请求边界 drain：补充说明在下一个请求可见（位置在 defend 之前、
        // 尾部追加）
        if !drain_steers(&mut steers, &mut history, &sender).await {
            append_engine_log(&format!(
                "loop 事件通道关闭退出（补充说明 drain）session={} turn_index={turn_index}",
                turn.session_id
            ));
            return history;
        }
        // 续跑计数轴（与流重试轴 `attempt` 分名独立：每次续跑前 attempt 归零）
        let mut continuation: u32 = 0;
        // 续跑循环：同一 turn_index 内一发再发，直到收口或转为工具执行
        let tool_calls: Vec<ToolCall> = 'continuation: loop {
            // 上下文防线（每次发请求前，第二调用点）
            let (defended, defense_action) =
                defend(model, history, &turn.defense, &turn.liveness, &sender).await;
            history = defended;
            // 系统提示词 = 会话快照正文，逐字进恰一条 System；本模块零文件读取
            let mut chat_history = Vec::with_capacity(history.len() + 1);
            if let Some(preamble) = turn.injections.preamble.as_deref() {
                chat_history.push(Message::system(preamble));
            }
            chat_history.extend(history.iter().cloned());
            // 同轮重发装置（每次续跑前归零：续跑不继承重试预算）
            let mut attempt: u32 = 0;
            let (choice, turn_usage, finish_reason) = 'attempt: loop {
                let mut request = CompletionRequest {
                    model: None,
                    chat_history: chat_history.clone(),
                    documents: Vec::new(),
                    tools: mounts
                        .iter()
                        .map(|mount| mount.definition.clone())
                        .collect(),
                    temperature: None,
                    max_tokens: None,
                    tool_choice: None,
                    // effort 先落位；`provider_tool(..)` 在同一
                    // `additional_params` 上按 `tools` 键合并（rig
                    // `merge_params`），两键互不覆盖、次序无关
                    additional_params: turn.effort_params.clone(),
                    output_schema: None,
                    record_telemetry_content: false,
                };
                // 服务端工具按需挂载（开关=组合根已门控的最终值；客户端工具面
                // `tools` 与 `RunStarted.tools` 不受影响——server tool 不进
                // 客户端工具面）
                if turn.web_search {
                    request = request.provider_tool(web_search::provider_tool());
                }
                let mut response = match model.stream(request) {
                    Ok(response) => response,
                    Err(error) => {
                        finish_error(
                            &sender,
                            turn_index,
                            started,
                            &usage,
                            turn,
                            "api_error",
                            format!("API 请求失败: {error}"),
                        )
                        .await;
                        return history;
                    }
                };

                let mut failure: Option<String> = None;
                let mut first_frame = true;
                loop {
                    let budget = if first_frame {
                        turn.liveness.request
                    } else {
                        turn.liveness.frame
                    };
                    let item = match tokio::time::timeout(budget, response.next()).await {
                        Ok(item) => item,
                        Err(_) => {
                            failure = Some(if first_frame {
                                format!(
                                    "API 请求超时（{} s 无响应帧）",
                                    turn.liveness.request.as_secs()
                                )
                            } else {
                                format!(
                                    "API 流空闲超时（{} s 无新帧）",
                                    turn.liveness.frame.as_secs()
                                )
                            });
                            break;
                        }
                    };
                    first_frame = false;
                    let Some(item) = item else {
                        break;
                    };
                    match item {
                        Ok(item) => {
                            if let Some(kind) = normalize::stream_item(&item) {
                                if sender.send(kind).await.is_err() {
                                    append_engine_log(&format!(
                                        "loop 事件通道关闭退出（流帧发送）session={}",
                                        turn.session_id
                                    ));
                                    return history; // 消费端关闭：泵自行退出，不合成 TurnDone
                                }
                            }
                        }
                        Err(error) => {
                            // 0.43 契约：Err 即流尾；已读帧不足以收口，按 IO 失败进重试
                            failure = Some(format!("API 流失败: {error}"));
                            break;
                        }
                    }
                }
                if failure.is_none() {
                    // 轮末收口：`finish` 把已读帧折叠为完整响应（choice 与 usage
                    // 单口径；0.43 起终局记录不再以独立流帧出现）；EOF 而折叠失
                    // 败同按 IO 失败进重试
                    match response.finish().await {
                        Ok(response) => {
                            // 终局原因须在解构前读（`finish_reason(&self)` 借用整体；
                            // 解构后 `choice` 已移出）
                            let finish_reason = response.finish_reason();
                            let rig::completion::CompletionResponse {
                                choice,
                                usage: attempt_usage,
                                ..
                            } = response;
                            break 'attempt (choice, attempt_usage, finish_reason);
                        }
                        Err(error) => {
                            failure = Some(format!("API 流失败: {error}"));
                        }
                    }
                }
                // 重试决策：预算内退避重发（同一轮、同一史；api_retry 留痕），
                // 耗尽以 api_error 失败收敛
                let cause = failure.expect("重试路径必有失败成因");
                if attempt >= turn.retry.max_attempts {
                    finish_error(
                        &sender,
                        turn_index,
                        started,
                        &usage,
                        turn,
                        "api_error",
                        cause,
                    )
                    .await;
                    return history;
                }
                attempt += 1;
                let delay = turn.retry.backoff(attempt);
                append_engine_log(&format!(
                    "loop 流重试 session={} turn_index={turn_index} attempt={attempt}/{} delay={}ms cause={cause}",
                    turn.session_id,
                    turn.retry.max_attempts,
                    delay.as_millis()
                ));
                // 重试留痕尽力流出（消费端关闭时外层续 attempt 的下一发自然退出）
                let _ = sender
                    .send(AgentEventKind::SystemNotice {
                        subtype: "api_retry".to_owned(),
                        payload: serde_json::json!({
                            "attempt": attempt,
                            "max_attempts": turn.retry.max_attempts,
                            "delay_ms": delay.as_millis() as u64,
                            "error": cause,
                        }),
                    })
                    .await;
                tokio::time::sleep(delay).await;
            };
            usage.total += turn_usage;
            if turn_usage.is_reported() {
                usage.requests.push(request_usage_sample(
                    turn_index,
                    &turn_usage,
                    defense_action,
                ));
            }
            if choice.is_empty() {
                // 空 choice 仍是异常终局（纯拒答 / 网关自造值常回零内容）→
                // 先于「空轮收敛」处理，否则拒答被当成无话可说的自然结束
                if fail_on_abnormal_finish(
                    &sender,
                    turn,
                    finish_reason.as_ref(),
                    turn_index,
                    started,
                    &usage,
                )
                .await
                {
                    return history;
                }
                // 空轮（无文本无工具调用）：以正常收敛防死循环；空 choice 不续跑
                finish_success(&sender, turn_index, started, &usage, turn).await;
                return history;
            }
            // 密封收口：choice 全部块收进恰一条密封 Message（role=assistant，
            // 增量层在传输面的 provisional 让位即同键替换）。块语义单点：
            // `blocks::project_choice`（密封层双向分派，与增量层 `normalize` 对称）。
            // 入史用 **choice 原值**：思考凭证（signature / redacted）只在 rig
            // 的 sealed reasoning 里，投影块是有损展示面，回放不能经它往返。
            // 本轮内每次请求都整段重发本史 ⇒ 当前 tool loop 的思考天然回放
            // （回放范围 = 本轮，见 `reasoning` 模块）；跨轮剔除由
            // `runner::open_session` 在重建史入口单点执行
            let (blocks, tool_calls) = project_choice(&choice);
            history.push(Message::Assistant {
                id: None,
                content: choice,
            });
            if sender
                .send(AgentEventKind::Message {
                    role: AgentMessageRole::Assistant,
                    blocks,
                    parent_tool_use_id: None,
                })
                .await
                .is_err()
            {
                append_engine_log(&format!(
                    "loop 事件通道关闭退出（assistant 密封发送）session={} turn_index={turn_index}",
                    turn.session_id
                ));
                return history; // 消费端关闭：泵自行退出
            }
            // 截断终局：输出不完整 → 本轮声明的工具调用不可信（tool input 可能
            // 是半截 JSON），MUST NOT 执行、MUST NOT 续跑、MUST NOT 进重试链
            // （请求体一字不改的重发必然再撞同一堵墙）。以正常收敛 + 显式留痕
            // 收口：产物是否够用由相位 evaluator 判定，引擎只报「被截断了」。
            if let Some(kind) = truncation_kind(finish_reason.as_ref()) {
                emit_truncated(&sender, turn, kind, turn_index, &turn_usage).await;
                finish_success(&sender, turn_index, started, &usage, turn).await;
                return history;
            }
            // 异常终局（fail-closed）：拒答 / 未知终局 → run 级失败收敛。白名单
            // 之外的 `stop_reason` 一律不静默当成功；与截断不同，这类终局没有
            // 「产物不完整」可交给相位 evaluator 判——模型直接拒绝执行，重试
            // 必然同判，故直接失败终止并留痕（session 横幅 / step detail 同文）。
            if fail_on_abnormal_finish(
                &sender,
                turn,
                finish_reason.as_ref(),
                turn_index,
                started,
                &usage,
            )
            .await
            {
                return history;
            }
            // 工具执行优先收口（含客户端 tool_calls 时不续跑，续跑计数不增）
            if !tool_calls.is_empty() {
                if handle.soft_stop_requested() {
                    // 排队消息打断：本响应新声明的工具调用不再开启，逐条补假结果
                    // 闭合配对（与 finish_step 收口同形：is_error=false 且经
                    // sender 发出，否则 resume::rebuild 补 INTERRUPTED_RESULT）
                    let mut results: Vec<ToolResult> = Vec::with_capacity(tool_calls.len());
                    for tool_call in tool_calls {
                        let id = tool_call.id.to_string();
                        let reason = "已有新消息排队，该调用未执行".to_owned();
                        if sender
                            .send(AgentEventKind::Message {
                                role: AgentMessageRole::Tool,
                                blocks: vec![AgentBlock::ToolResult {
                                    id,
                                    content: reason.clone(),
                                    is_error: false,
                                }],
                                parent_tool_use_id: None,
                            })
                            .await
                            .is_err()
                        {
                            return history;
                        }
                        results.push(outcome_result(tool_call, reason));
                    }
                    if !results.is_empty() {
                        history.push(Message::tool_results(results));
                    }
                    append_engine_log(&format!(
                        "loop 软停止截停（不开启新工具调用）session={} turn_index={turn_index}",
                        turn.session_id
                    ));
                    return history;
                }
                break 'continuation tool_calls;
            }
            // 非 `pause_turn` 终局：本轮自然收敛。收口前钩子先于 `finish_success`
            // （`TurnDone`）——事件序是可视面的唯一保证；钩子零请求增量、零历史
            // 追加（只发 notice + 引擎日志）
            if !is_pause_turn(finish_reason.as_ref()) {
                if let Some(hook) = &turn.before_done {
                    hook.before_done(&sender, turn).await;
                }
                finish_success(&sender, turn_index, started, &usage, turn).await;
                return history;
            }
            // 续跑上限到顶：按 `stop` 语义正常收口（非 api_error）并留痕
            if continuation >= PAUSE_TURN_MAX_CONTINUATIONS {
                append_engine_log(&format!(
                    "loop pause_turn 续跑到顶 session={} turn_index={turn_index} continuations={PAUSE_TURN_MAX_CONTINUATIONS}",
                    turn.session_id
                ));
                let _ = sender
                    .send(AgentEventKind::SystemNotice {
                        subtype: "pause_turn_capped".to_owned(),
                        payload: serde_json::json!({
                            "continuations": PAUSE_TURN_MAX_CONTINUATIONS,
                        }),
                    })
                    .await;
                finish_success(&sender, turn_index, started, &usage, turn).await;
                return history;
            }
            // 续跑间隙停止检查（停后不留孤儿续跑）
            if handle.stop_requested() || handle.soft_stop_requested() {
                append_engine_log(&format!(
                    "loop 停止截停（续跑间隙）session={} turn_index={turn_index}",
                    turn.session_id
                ));
                return history;
            }
            continuation += 1;
            // 过程唯一可观测点：每次续跑一条 notice（无搜索实时 delta）
            append_engine_log(&format!(
                "loop pause_turn 续跑 session={} turn_index={turn_index} continuations={continuation}",
                turn.session_id
            ));
            let _ = sender
                .send(AgentEventKind::SystemNotice {
                    subtype: "pause_turn_continued".to_owned(),
                    payload: serde_json::json!({ "continuations": continuation }),
                })
                .await;
        };
        // 工具调用逐个：成员校验 → policy 档位门 → 路径沙箱 → 写入保护闸 →
        // 执行 → 回灌（run 不中断）；0.43 起 tool_result 以 CallId / ToolName
        // 构造（与 tool_use 同源配对）。同一 assistant 的全部结果收进一条 user
        // 消息——provider 要求 tool_use 的下一条消息覆盖全部 tool_result。
        // 路径沙箱只拦写面（write / edit）与 glob pattern 预检；只读四工具
        // （read / grep / glob / ls）不限制工作区，仅经 `sandbox::resolve` 解析
        // 绝对路径后直通执行体。
        // 写入保护闸在沙箱**之后**：canonical 路径已在手（判定零 IO），且逃逸
        // 路径先按沙箱成因报错、不被保护闸抢报；保护闸在任何 permission_mode
        // 下均生效（档位门只做「档位是否放行该工具」，保护闸只做「档位已放行
        // 之后的追加拒绝」，三档决策表零改写）。`create_explore_note` 与两个
        // archi 工具均不在射程——专用工具由各自工具名分派表达，不做 loop 侧
        // 特判；两 archi 工具为读面：`input_path` 的显式 None 臂使沙箱原样返回，
        // `protect::evaluate` 分派表 `_ => None`，二者零介入
        let mut results: Vec<ToolResult> = Vec::with_capacity(tool_calls.len());
        // 收口载荷槽（本 turn 内被 `finish_step` 置位；置位后同批后续调用一律
        // 出假结果，循环尾部零额外请求直接收口）
        let mut finalized: Option<finish::FinishPayload> = None;
        for tool_call in tool_calls {
            let id = tool_call.id.to_string();
            let name = tool_call.function.name.as_str().to_owned();
            let input = tool_call.function.arguments.clone();
            // 收口后的同批调用：假结果必须 `is_error: false`（协议收口不是失
            // 败，`resume::append_tool_results` 对 is_error 会拼「工具执行失
            // 败」）且必须真的经 `sender` 发出（否则 `resume::rebuild` 补
            // `INTERRUPTED_RESULT`，语义变差）
            if finalized.is_some() {
                let reason = "本步已 finish_step 收口，该调用未执行".to_owned();
                if sender
                    .send(AgentEventKind::Message {
                        role: AgentMessageRole::Tool,
                        blocks: vec![AgentBlock::ToolResult {
                            id: id.clone(),
                            content: reason.clone(),
                            is_error: false,
                        }],
                        parent_tool_use_id: None,
                    })
                    .await
                    .is_err()
                {
                    append_engine_log(&format!(
                        "loop 事件通道关闭退出（收口假结果发送）session={} turn_index={turn_index}",
                        turn.session_id
                    ));
                    return history;
                }
                results.push(outcome_result(tool_call, reason));
                continue;
            }
            // 成员校验（先于 tier 准入）：调用名 ∉ 本轮实际下发面即拒绝——「从
            // 清单移除」自此等于硬禁用，幻觉调用不直通执行、不触执行体
            let Some(mount) = mounts
                .iter()
                .find(|mount| mount.definition.name == name)
                .cloned()
            else {
                let reason = format!("工具不在本轮下发面: {name}");
                deny(&sender, "tool_unavailable", &name, &reason, &id).await;
                results.push(outcome_result(tool_call, reason));
                continue;
            };
            if !policy::allows(turn.permission_mode, mount.tier) {
                let reason = format!("权限档位不允许该工具: {name}");
                deny(&sender, "permission_denied", &name, &reason, &id).await;
                results.push(outcome_result(tool_call, reason));
                continue;
            }
            let sandboxed = match sandbox_rewrite(&turn.cwd, &name, &input) {
                Ok(rewritten) => rewritten,
                Err(reason) => {
                    deny(&sender, "sandbox_denied", &name, &reason, &id).await;
                    results.push(outcome_result(tool_call, reason));
                    continue;
                }
            };
            // 写入保护闸（守卫链第四段）：受保护文件的 write / edit / bash 写入
            // 面命中即拒。拒绝串单变量同时进 notice 载荷与 is_error ToolResult
            // （模型可见——`deny` 不中断 run，靠文案掐断换路重试链）
            if let Some(reason) = turn.protect.evaluate(&name, &sandboxed, &turn.cwd) {
                deny(&sender, "permission_denied", &name, &reason, &id).await;
                results.push(outcome_result(tool_call, reason));
                continue;
            }
            // 收口前钩子的工具观察点（沙箱通过 ∧ 保护闸放行 ∧ 执行之前——此时
            // `sandboxed` 在手，零额外 IO）
            if let Some(hook) = &turn.before_done {
                hook.observe_tool(&name, &sandboxed, &turn.cwd);
            }
            // 执行臂路由（按挂载项的 exec 分派，零按工具名的条件链）：专用工具走
            // `LoopTurn` 携带的执行上下文（per-turn 铸造——store 句柄 / 轮 root +
            // 会话指针，`tools::execute` 纯函数签名零侵入）；七通用工具走纯函数
            // 分发；收口工具走编排校验。上下文缺席以 is_error 回灌（生产不可达
            //——对应会话恒装配）
            let (content, is_error) = match mount.exec {
                ToolExec::ExploreNote => match &turn.explore_note {
                    Some(ctx) => match ctx.execute(&input).await {
                        Ok(text) => (text, false),
                        Err(error) => (error, true),
                    },
                    None => ("专用工具执行上下文未装配".to_owned(), true),
                },
                ToolExec::Archi => match &turn.archi {
                    Some(ctx) => match ctx.execute(&name, &input).await {
                        Ok(text) => (text, false),
                        Err(error) => (error, true),
                    },
                    None => ("专用工具执行上下文未装配".to_owned(), true),
                },
                ToolExec::Db => match &turn.db {
                    Some(ctx) => match ctx.execute(&name, &input).await {
                        Ok(text) => (text, false),
                        Err(error) => (error, true),
                    },
                    None => ("专用工具执行上下文未装配".to_owned(), true),
                },
                ToolExec::Config => match &turn.config {
                    Some(ctx) => match ctx.execute(&input) {
                        Ok(text) => (text, false),
                        Err(error) => (error, true),
                    },
                    None => ("专用工具执行上下文未装配".to_owned(), true),
                },
                ToolExec::FinishStep(spec) => {
                    match finish::validate(spec, &input, &turn.question) {
                        Ok(payload) => {
                            finalized = Some(payload);
                            ("已收口".to_owned(), false)
                        }
                        // 校验 Err 当场回灌（同一 turn 内可立即重试；文案自足）
                        Err(message) => (message, true),
                    }
                }
                ToolExec::Ask(mode) => {
                    execute_ask(turn.ask.as_ref(), mode, &input, &id, &handle).await
                }
                ToolExec::Pure => match tools::execute(&turn.cwd, &name, &sandboxed).await {
                    Ok(text) => (text, false),
                    Err(error) => (error, true),
                },
            };
            if sender
                .send(AgentEventKind::Message {
                    // 工具结果管道以 tool role 密封（引擎归一：rig 以 user 位
                    // 承载 result，进 core 前重标，core+ 不做引擎特判）
                    role: AgentMessageRole::Tool,
                    blocks: vec![AgentBlock::ToolResult {
                        id: id.clone(),
                        content: content.clone(),
                        is_error,
                    }],
                    parent_tool_use_id: None,
                })
                .await
                .is_err()
            {
                append_engine_log(&format!(
                    "loop 事件通道关闭退出（tool 结果发送）session={} turn_index={turn_index}",
                    turn.session_id
                ));
                return history; // 消费端关闭：泵自行退出
            }
            results.push(outcome_result(tool_call, content));
        }
        // 配对收口：全部结果收进**恰一条** user 消息（tool_use 的下一条消息必须
        // 覆盖全部 tool_result，逐条消息会被 provider 判 400）——本步 MUST 先于
        // 下面的收口 return
        if !results.is_empty() {
            history.push(Message::tool_results(results));
        }
        // 收口在 loop 内闭合：载荷经 `SystemNotice` 出 loop（密封事件进转录与
        // 时间线），随后走既有成功链（`TurnDone{is_error:false}`）并零额外请求
        // 返回。MUST NOT 用 `RunHandle::request_stop()`——其语义链是
        // `Stopped → Terminal::stopped → UI「已停止」`
        if let Some(payload) = finalized {
            match serde_json::to_value(&payload) {
                Ok(notice) => {
                    let _ = sender
                        .send(AgentEventKind::SystemNotice {
                            subtype: finish::TOOL_NAME.to_owned(),
                            payload: notice,
                        })
                        .await;
                }
                Err(error) => {
                    finish_error(
                        &sender,
                        turn_index,
                        started,
                        &usage,
                        turn,
                        "finish_step_error",
                        format!("收口载荷序列化失败: {error}"),
                    )
                    .await;
                    return history;
                }
            }
            finish_success(&sender, turn_index, started, &usage, turn).await;
            return history;
        }
        // 软停止（排队消息打断）：当前步（一次模型响应 + 其工具调用）收口后
        // 停止，不开启下一次思考 / 工具调用；不发 TurnDone，由内核以 stopped 收敛
        if handle.soft_stop_requested() {
            append_engine_log(&format!(
                "loop 软停止截停（步收口）session={} turn_index={turn_index}",
                turn.session_id
            ));
            return history;
        }
        turn_index += 1;
    }
}

/// 输出被截断的终局分类（非 IO 失败、不可退避重试）。
///
/// 两者的本地语义相同——本轮输出不完整、产物可能残缺；区别只在成因与用户
/// 可调性：`OutputCap` 是 provider 输出上限撞顶（调 `max_tokens` 可解），
/// `ContextWindow` 是输入 + 输出越过上下文窗（上限再大也会撞，属防线失守）。
/// 统一走「正常收敛 + `output_truncated` 留痕」，**MUST NOT** 进 `api_error`
/// 重试链——请求体一字不改的重发必然再撞同一堵墙。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TruncationKind {
    /// `max_tokens` 撞顶（rig `FinishReason::Length`）
    OutputCap,
    /// 输入 + 输出越过上下文窗（rig `FinishReason::Other(..)`）
    ContextWindow,
}

impl TruncationKind {
    /// 留痕线值（notice 载荷 `kind` 字段 / 引擎日志）。
    fn as_str(self) -> &'static str {
        match self {
            Self::OutputCap => "max_tokens",
            Self::ContextWindow => "context_window_exceeded",
        }
    }
}

/// 截断终局判据（精确等值，与 [`is_pause_turn`] 同型：不做字符串包含匹配）。
/// `None` / 其余终局一律 `None`（不误判）。
fn truncation_kind(finish_reason: Option<&FinishReason>) -> Option<TruncationKind> {
    match finish_reason {
        Some(FinishReason::Length) => Some(TruncationKind::OutputCap),
        Some(FinishReason::Other(reason)) if reason == CONTEXT_WINDOW_EXCEEDED_REASON => {
            Some(TruncationKind::ContextWindow)
        }
        _ => None,
    }
}

/// `pause_turn` 终局判据（精确等值：不做字符串包含匹配，防
/// `Other("pause_turn_x")` 误判；`None` 一律视为非 `pause_turn`）。
fn is_pause_turn(finish_reason: Option<&FinishReason>) -> bool {
    matches!(finish_reason, Some(FinishReason::Other(reason)) if reason == PAUSE_TURN_REASON)
}

/// 非正常终局的失败成因（fail-closed）：已知正常终局之外一律返回 `Some`。
///
/// 白名单而非黑名单——**新增 / 未知的 `stop_reason` 值默认报错**，不静默当
/// 成功（`ContentFilter` 与第三方网关自造值此前都落在 `finish_success`，run
/// 报绿但模型可能一个字都没干）。正常终局三态：
///
/// - `Stop`：自然结束
/// - `ToolCalls`：模型要调工具
/// - `Other("pause_turn")`：服务端工具未完待续（由续跑循环消费）
///
/// **`None` 放行**：provider 未声明终局（rig `Finish::default()` 即 `None`；
/// 部分网关不填 `finish_reason`），视作正常收敛——否则这类网关全线误报失败。
/// `Length` / `Other("model_context_window_exceeded")` 不在此判据内（走
/// [`truncation_kind`] 的截断路径，语义是「产物不完整」而非「模型拒绝」）。
fn abnormal_finish(finish_reason: Option<&FinishReason>) -> Option<(String, String)> {
    match finish_reason {
        // 正常三态
        None | Some(FinishReason::Stop) | Some(FinishReason::ToolCalls) => None,
        Some(FinishReason::Other(reason)) if reason == PAUSE_TURN_REASON => None,
        // 截断两态由 `truncation_kind` 先行消费（到达此处即表示未命中，
        // 理论不可达；显式返回 `None` 保持判据局部自洽，不靠调用顺序保证）
        Some(FinishReason::Length) => None,
        Some(FinishReason::Other(reason)) if reason == CONTEXT_WINDOW_EXCEEDED_REASON => None,
        // 拒答：provider 安全分类器拦截（rig 已把 `refusal` 归一为 ContentFilter；
        // 原始 `stop_details.category` rig 0.43 解析层丢弃，故成因文案不含分类）
        Some(FinishReason::ContentFilter) => Some((
            SUBTYPE_MODEL_REFUSED.to_owned(),
            "模型拒答：provider 安全分类器拦截了本次请求（不可重试；请调整输入或更换模型）"
                .to_owned(),
        )),
        // 未知终局：fail-closed（不静默当成功）
        Some(FinishReason::Other(reason)) => Some((
            SUBTYPE_UNEXPECTED_FINISH.to_owned(),
            format!("模型返回未识别的终局原因: {reason}（本地无对应处置，按失败收敛）"),
        )),
    }
}

/// 异常终局的统一收口（空 choice 与有内容两条路径共用）：命中即以失败收敛
/// 并返回 `true`（调用方直接 `return history`）。
async fn fail_on_abnormal_finish(
    sender: &mpsc::Sender<AgentEventKind>,
    turn: &LoopTurn,
    finish_reason: Option<&FinishReason>,
    turn_index: u64,
    started: Instant,
    usage: &TurnUsage,
) -> bool {
    let Some((subtype, cause)) = abnormal_finish(finish_reason) else {
        return false;
    };
    finish_error(sender, turn_index, started, usage, turn, &subtype, cause).await;
    true
}

/// 截断留痕：`SystemNotice{output_truncated}` + 引擎日志（事件面与日志面
/// 双写——消费端关闭时事件面失声，日志面保观测）。载荷只带可核事实，不带
/// 处置建议：本轮未执行的工具调用与已入史的半截内容由转录天然可考。
async fn emit_truncated(
    sender: &mpsc::Sender<AgentEventKind>,
    turn: &LoopTurn,
    kind: TruncationKind,
    turn_index: u64,
    turn_usage: &Usage,
) {
    append_engine_log(&format!(
        "loop 输出截断 session={} turn_index={turn_index} kind={} output_tokens={:?}",
        turn.session_id,
        kind.as_str(),
        turn_usage.output_tokens
    ));
    let _ = sender
        .send(AgentEventKind::SystemNotice {
            subtype: TRUNCATED_SUBTYPE.to_owned(),
            payload: serde_json::json!({
                "kind": kind.as_str(),
                "turn_index": turn_index,
                "output_tokens": turn_usage.output_tokens,
            }),
        })
        .await;
}

/// 拒绝合成：`SystemNotice{subtype}` + is_error ToolResult 密封 tool 消息
/// （与 tool_use 同 id，成对回灌；run 不中断）。
async fn deny(
    sender: &mpsc::Sender<AgentEventKind>,
    subtype: &str,
    name: &str,
    reason: &str,
    id: &str,
) {
    let notice = AgentEventKind::SystemNotice {
        subtype: subtype.to_owned(),
        payload: serde_json::json!({ "tool": name, "reason": reason }),
    };
    if sender.send(notice).await.is_err() {
        return; // 消费端关闭：外层续轮的下一发自然退出
    }
    let result = AgentEventKind::Message {
        role: AgentMessageRole::Tool,
        blocks: vec![AgentBlock::ToolResult {
            id: id.to_owned(),
            content: reason.to_owned(),
            is_error: true,
        }],
        parent_tool_use_id: None,
    };
    let _ = sender.send(result).await;
}

/// 历史面结果条目：与 tool_use 同源（CallId / ToolName）配对，由调用点聚成
/// 单条 user 消息。
fn outcome_result(call: ToolCall, content: String) -> ToolResult {
    ToolResult {
        call: call.id,
        name: call.function.name,
        content: vec![ToolResultContent::text(content)],
    }
}

/// 上下文防线编排（loop 请求前调用点）：L2 prune → notice 转发 → 水位过
/// L3 触发比则 `compact::summarize`（成功发 `context_compacted`，失败/超时
/// 降级 `hard_prune` 并以 `fallback:true` 留痕），run 不失败收敛。notice
/// 消费端关闭时尽力流出（外层续轮的下一发自然退出）。摘要调用带请求相位
/// 活性预算（悬挂的摘要请求同样会挂起整轮）。
///
/// 返回本次防线动作（[`DefenseAction`]）：随下一请求的 usage 样本落库，
/// 命中率断崖可直接归因到历史改写，不必靠轮级聚合反推。
async fn defend(
    model: &DynModel<Completion>,
    history: Vec<Message>,
    defense: &ContextDefense,
    liveness: &StreamLiveness,
    sender: &mpsc::Sender<AgentEventKind>,
) -> (Vec<Message>, DefenseAction) {
    let (pruned, notices) = context::prune(history, defense);
    let mut action = if notices.is_empty() {
        DefenseAction::None
    } else {
        DefenseAction::Pruned
    };
    for notice in &notices {
        forward_notice(sender, notice).await;
    }
    let current = pruned;
    if !defense.over_l3(&current) {
        return (current, action);
    }
    let before = context::estimate_history(&current);
    match tokio::time::timeout(
        liveness.request,
        compact::summarize(model, &current, defense),
    )
    .await
    {
        Ok(Ok(compacted)) => {
            let after = context::estimate_history(&compacted);
            forward_notice(
                sender,
                &DefenseNotice {
                    subtype: "context_compacted".to_owned(),
                    payload: serde_json::json!({
                        "before": before,
                        "after": after,
                        "layer": "l3"
                    }),
                },
            )
            .await;
            action = DefenseAction::Compacted;
            (compacted, action)
        }
        Ok(Err(error)) => {
            append_engine_log(&format!("L3 摘要失败降级硬裁: {error}"));
            // 降级路径：摘要失败不打断 run，L2 硬裁收口（fallback 留痕在
            // hard_prune 的 notice 载荷内）
            let (hard, notice) = context::hard_prune(current, defense);
            forward_notice(sender, &notice).await;
            (hard, DefenseAction::Compacted)
        }
        Err(_) => {
            append_engine_log(&format!(
                "L3 摘要超时（{} s）降级硬裁",
                liveness.request.as_secs()
            ));
            let (hard, notice) = context::hard_prune(current, defense);
            forward_notice(sender, &notice).await;
            (hard, DefenseAction::Compacted)
        }
    }
}

/// 防线 notice 转发：`SystemNotice{subtype, payload}` 经密封通道流出落库
/// （开放词典 subtype，非 delta 事件）。
async fn forward_notice(sender: &mpsc::Sender<AgentEventKind>, notice: &DefenseNotice) {
    let _ = sender
        .send(AgentEventKind::SystemNotice {
            subtype: notice.subtype.clone(),
            payload: notice.payload.clone(),
        })
        .await;
}

/// ask 执行体（两档共用 validate 与阻塞骨架，档位只决定是否经 `AskPort` 广播）：
/// `Generic` = 登记 + 阻塞等应答（通用会话面，应答由聊天窗活卡回流）；`Flow` =
/// 先 `ask_started` → 登记 → 阻塞 → **两臂返回后都** `ask_resolved`（流程停等态
/// 清理单点在此——外层泵的 `select!` 只 drop future，不执行清理代码，故显式
/// 停止臂是唯一落点）。
///
/// 应答成功臂的正文是**信封**（形状单点在此，前端两入口恒上行原文）：`status`
/// 为封闭枚举、本版仅 `answered`（`declined` 预留——工具当前要求必答，取消通路
/// 未开），`answers` 为 `{问题名: 应答原文}`；多问扩展只让 `answers` 多键，信封
/// 不动。校验失败 / 上下文缺席 / 停止臂**不进信封**（仍是 is_error + 原文，模型
/// 读「工具执行失败: …」）。
///
/// 阻塞期间不收敛、不发新请求（ask 是本 loop 唯一可阻塞数十秒的执行臂）。
async fn execute_ask(
    ctx: Option<&AskContext>,
    mode: agent::AskMode,
    args: &Value,
    tool_call_id: &str,
    handle: &RunHandle,
) -> (String, bool) {
    let question = match ask_tool::validate(args) {
        Ok(question) => question,
        Err(message) => return (message, true),
    };
    let Some(ctx) = ctx else {
        return ("ask 执行上下文未装配".to_owned(), true);
    };
    if mode == agent::AskMode::Flow && ctx.port.is_none() {
        // 装配漂移防御臂（生产不可达）：两条生产轨道恒传 `Some(port)`
        return ("ask 编排状态面未装配".to_owned(), true);
    }
    if mode == agent::AskMode::Flow {
        if let Some(port) = &ctx.port {
            port.ask_started(AskPayload {
                question: question.question.clone(),
                options: question.options.clone(),
                tool_call_id: Some(tool_call_id.to_owned()),
                session_id: Some(ctx.core_session_id.clone()),
            });
        }
    }
    let (tx, rx) = oneshot::channel::<String>();
    // 返回值是诊断值（`false` = 顶替了上一问的等待方），不是失败面
    let replaced = ctx.registry.register(&ctx.core_session_id, tx);
    if !replaced {
        append_engine_log(&format!(
            "ask 同键覆盖（上一问的等待方已被放弃）tool_call={} core_session={}",
            tool_call_id, ctx.core_session_id
        ));
    }
    let outcome = tokio::select! {
        answer = rx => match answer {
            Ok(text) => (answer_envelope(&question.name, text), false),
            Err(_) => ("ask 等待通道已关闭（会话已终止）".to_owned(), true),
        },
        _ = handle.wait_requested() => ("用户未应答（会话被终止）".to_owned(), true),
    };
    if mode == agent::AskMode::Flow {
        if let Some(port) = &ctx.port {
            port.ask_resolved();
        }
    }
    outcome
}

/// 应答信封（形状唯一落点）：`{"status":"answered","answers":{"<name>":"<原文>"}}`。
///
/// 键走 `Map::insert` 而非 `json!` 宏插值——宏把 `name` 当**字面量键**渲染，
/// 模型给的标识符会被写成固定字符串。`status` 为封闭枚举、本版仅 `answered`
/// （取消通路未开时 `declined` 保留位，读侧已按缺 `answers` 判别）。
fn answer_envelope(name: &str, text: String) -> String {
    let mut answers = serde_json::Map::new();
    answers.insert(name.to_owned(), Value::String(text));
    serde_json::json!({ "status": "answered", "answers": answers }).to_string()
}

/// sandbox 校验与入参改写：写面路径工具（write / edit 的 path 字段）经
/// [`sandbox::check`] 做 workspace root 前缀校验后回写 `path`；glob 无 path
/// 字段、pattern 原样交执行体（绝对模式直查、相对基于 root）；只读四工具
/// （read / grep / ls）经 [`sandbox::resolve`] 解析为绝对路径但不做前缀校验
/// ——不限制工作区。其余工具无路径面，原样放行（成员校验已先行拒绝下发面外
/// 的调用名）。
fn sandbox_rewrite(root: &std::path::Path, name: &str, input: &Value) -> Result<Value, String> {
    let Some(raw) = tools::input_path(name, input) else {
        return Ok(input.clone());
    };
    if name == "glob" {
        return Ok(input.clone());
    }
    let resolved = if matches!(name, "read" | "grep" | "ls") {
        sandbox::resolve(root, raw)
    } else {
        sandbox::check(root, raw)?
    };
    let mut rewritten = input.clone();
    if let Some(object) = rewritten.as_object_mut() {
        object.insert(
            "path".to_owned(),
            Value::String(resolved.to_string_lossy().into_owned()),
        );
    }
    Ok(rewritten)
}

/// 本次请求前防线对历史做过的动作（逐请求 usage 样本的归因标记）：历史被
/// 改写 ⇒ 缓存前缀自改写点起断崖，该请求必然整段未命中；标记为 `none` 的
/// 请求若也未命中，成因在别处（缓存 TTL 过期 / 新会话首请求）。resume 重建
/// 后的首请求由 `context_pruned` notice 先于 `RunStarted` 留痕（轮内零动作，
/// 样本不重复标记）。
#[derive(Clone, Copy)]
enum DefenseAction {
    None,
    Pruned,
    Compacted,
}

impl DefenseAction {
    fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Pruned => "pruned",
            Self::Compacted => "compacted",
        }
    }
}

/// 轮级 usage 累计 + 逐请求样本（`TurnDone.usage` 载荷的唯一装配源）。
///
/// 累计字段面不变（仍是轮级求和，会话统计按顶层键鸭子求和）；`requests` 为
/// 观测附加样本，空时不挂键——无用量报告的轮与会话统计口径逐字同形。
#[derive(Default)]
struct TurnUsage {
    total: Usage,
    requests: Vec<Value>,
}

/// 逐请求 usage 样本：provider 报告的全部计数字段原样 + 轮序号 + 防线动作。
fn request_usage_sample(turn_index: u64, usage: &Usage, defense: DefenseAction) -> Value {
    let mut sample =
        serde_json::to_value(usage).unwrap_or_else(|_| Value::Object(Default::default()));
    if let Value::Object(map) = &mut sample {
        map.insert("turn_index".to_owned(), Value::from(turn_index));
        map.insert("defense".to_owned(), Value::from(defense.as_str()));
    }
    sample
}

/// `TurnDone.usage` 载荷：轮级累计字段原样 + 非空的逐请求样本数组。
fn usage_payload(total: &Usage, requests: &[Value]) -> Value {
    let mut payload = serde_json::to_value(total).unwrap_or(Value::Null);
    if !requests.is_empty() {
        if let Value::Object(map) = &mut payload {
            map.insert("requests".to_owned(), Value::Array(requests.to_vec()));
        }
    }
    payload
}

/// 正常收敛：发送 `TurnDone{is_error:false}`（usage 有值才填，缺失置 null）。
async fn finish_success(
    sender: &mpsc::Sender<AgentEventKind>,
    turns: u64,
    started: Instant,
    usage: &TurnUsage,
    turn: &LoopTurn,
) {
    finish(
        sender,
        false,
        SUBTYPE_SUCCESS,
        Some(turns),
        started,
        usage,
        turn,
    )
    .await;
}

/// 失败收敛：`SystemNotice{api_error}` 记因 + `TurnDone{is_error:true}`
/// （`result_subtype` 记成因，现行唯一成因 `api_error`——core 协议收敛事件
/// 的命名口径）。记因同落引擎异常日志（消费端已关时事件面失声，日志面保
/// 观测）。
async fn finish_error(
    sender: &mpsc::Sender<AgentEventKind>,
    turns: u64,
    started: Instant,
    usage: &TurnUsage,
    turn: &LoopTurn,
    result_subtype: &str,
    cause: String,
) {
    append_engine_log(&format!(
        "loop 失败收敛 session={} subtype={result_subtype} turns={turns} cause={cause}",
        turn.session_id
    ));
    let notice = AgentEventKind::SystemNotice {
        subtype: "api_error".to_owned(),
        payload: serde_json::json!({ "error": cause }),
    };
    // 记因通知尽力流出（消费端关闭时收敛事件仍组装，发送失败静默退出）
    let _ = sender.send(notice).await;
    finish(
        sender,
        true,
        result_subtype,
        Some(turns),
        started,
        usage,
        turn,
    )
    .await;
}

/// `TurnDone` 组装与发送（统计字段面唯一出口、cost 恒 None——无价格表，缺席
/// 合法缺省；收敛事件恒为最后一事件；消费端关闭静默退出）。
async fn finish(
    sender: &mpsc::Sender<AgentEventKind>,
    is_error: bool,
    subtype: &str,
    turns: Option<u64>,
    started: Instant,
    usage: &TurnUsage,
    turn: &LoopTurn,
) {
    let kind = AgentEventKind::TurnDone {
        subtype: subtype.to_owned(),
        is_error,
        num_turns: turns,
        duration_ms: Some(started.elapsed().as_millis() as u64),
        cost_usd: None,
        usage: if usage.total.is_reported() {
            usage_payload(&usage.total, &usage.requests)
        } else {
            Value::Null
        },
        session_id: Some(turn.session_id.clone()),
    };
    let _ = sender.send(kind).await;
}
