mod agent;

#[cfg(test)]
mod mod_test;

use std::path::Path;
use std::sync::Arc;

use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

// `mod agent`（本地薄包装模块）与外部 `agent` 契约 crate 同名：外部 crate
// 以 `::agent::` 显式消歧
use ::agent::{
    AskRegistry, KernelOutput, ModelLevel, PromptQueue, SessionCtx, SessionPage, SessionProvenance,
    SessionRef, SessionStreamItem, SessionStreamRecvError, SessionStreamRegistry, SessionSummary,
    SessionToolInfo, SteerMessage, SteerRegistry, StopRegistry, TurnSummary,
};
use agent_runtime::compose_turn;
use orchestration::port::AskPort;
use orchestration::state::AskPayload;
use store::WorkspaceStores;

use agent::AgentRunMessage;

use crate::commands::archi::ArchiArtifactWriter;
use crate::commands::store_task;

/// change chat 会话清单的来源词（读侧词汇收在命令层，前端零来源词汇；写侧同
/// 词由面板的受控常量给出——`source` 是自由字符串，无枚举可耦合）
const CHANGE_CHAT_SOURCE: &str = "change";

/// 架构页通用会话清单的来源词（与 `compose::ARCHI_SOURCE`、前端
/// `use-archi-chat` 的 `ARCHI_CHAT_SOURCE` 三处同字面量，改动需同步）。一个
/// workspace 一份历史——`source_ref` 恒 `null`，不过滤。
const ARCHI_CHAT_SOURCE: &str = "archi";

/// 配置页常驻会话清单的来源词（与 `compose::CONFIG_SOURCE`、前端
/// `use-config-chat` 的 `CONFIG_CHAT_SOURCE` 三处同字面量，改动需同步）。一个
/// workspace 一份历史——`source_ref` 恒 `null`，不过滤。
const CONFIG_CHAT_SOURCE: &str = "config";

/// root 显式格式检查：空/空白串不进入库解析链路（同 explores 轨道口径）。
fn is_blank_root(root: &str) -> bool {
    root.trim().is_empty()
}

/// 执行根解析（双 root 拆分，与 `change_flow_start` 的 exec root 同构）：`cwd`
/// 非空白即会话执行根（工具沙箱根 / bash `current_dir` / 每轮 `AGENT.md` 读取
/// 根），目录缺失即显式 `Err`（深埋进引擎工具调用的失败无可归因）；`None` 与
/// 空白串一并回落 workspace root（既有 exec / explore 轨语义逐字不变）。store
/// 半边恒 workspace root——本值 MUST NOT 进 `for_root`，否则会静默铸出第二份
/// workspace 库。
fn resolve_exec_root(cwd: Option<&str>, root: &str) -> Result<String, String> {
    // `None` 与空白串同义（前端空串不诱发误报）：一并回落 workspace root
    let Some(dir) = cwd.map(str::trim).filter(|dir| !dir.is_empty()) else {
        return Ok(root.to_owned());
    };
    if Path::new(dir).is_dir() {
        return Ok(dir.to_owned());
    }
    Err(format!(
        "worktree 目录不存在（可能已被手动删除）: {dir}；\
         请恢复目录或手动清理后重建 change"
    ))
}

/// change-chat 会话的 ask 编排状态面（无 run 形态）：change 来源的 ask 位恒
/// `Some(Flow)`，而 chat 会话没有 `ChangeFlowControl` 条目——空实现把「本会话无
/// 编排停等面」这一事实类型化，使 `Flow` 档的两条广播成为显式无操作（而非
/// `port` 缺席触发的 is_error 防御臂）。
///
/// 反例辨析：拿真实 `ChangeFlowSink` 会 `publish` 到一个不存在的 run 条目（静默
/// 无操作，但多一层「以为有 run」的误解）；保留 `None` 则 change-chat 静默失去
/// ask。
struct ChatAskPort;

impl AskPort for ChatAskPort {
    fn ask_started(&self, _ask: AskPayload) {}
    fn ask_resolved(&self) {}
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
#[specta::specta]
pub async fn agent_start(
    app: AppHandle,
    on_event: Channel<AgentRunMessage>,
    root: String,
    prompt: String,
    permission_mode: ::agent::AgentPermissionMode,
    session_id: Option<String>,
    source: Option<String>,
    source_ref: Option<String>,
    agent: Option<i64>,
    cwd: Option<String>,
) -> Result<TurnSummary, String> {
    agent_start_with(
        app,
        on_event,
        root,
        prompt,
        permission_mode,
        session_id,
        source,
        source_ref,
        agent,
        cwd,
    )
    .await
}

/// 命令薄入口的泛型缝（对 runtime 泛型；生产经 [`agent_start`] 注入 Wry 句柄，
/// 测试经 `tauri::test::mock_app` 注入 MockRuntime 句柄——沿 start_agent_run_with
/// 泛型缝先例）：参数转换 → 组合根 + 内核调用 → 错误映射三件事与命令体同源。
#[allow(clippy::too_many_arguments)]
pub(crate) async fn agent_start_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    on_event: Channel<AgentRunMessage>,
    root: String,
    prompt: String,
    permission_mode: ::agent::AgentPermissionMode,
    session_id: Option<String>,
    source: Option<String>,
    source_ref: Option<String>,
    agent: Option<i64>,
    cwd: Option<String>,
) -> Result<TurnSummary, String> {
    if is_blank_root(&root) {
        return Err("非法 root: 不得为空白（无 cwd 无从发起）".to_owned());
    }
    // 前置校验：执行根解析（双 root 拆分，与 change_flow 的 exec / store 半边
    // 同构）——`cwd` 非空白即会话执行根，目录缺失显式 Err；None / 空白串回落
    // workspace root；store 半边恒 `root`（本值不进 `for_root`）
    let exec_root = resolve_exec_root(cwd.as_deref(), &root)?;
    // 参数转换段：会话引用（None 即 New、Some 即 Continue）+ 来源归属
    //（缺省 debug）+ 轮级上下文（执行根默认取 workspace root，来源侧可经尾部
    // `cwd` 覆盖——change 面板即 worktree）
    let session = match session_id {
        None => SessionRef::New,
        Some(id) => SessionRef::Continue { id },
    };
    let provenance = SessionProvenance {
        source: source.unwrap_or_else(|| "debug".to_owned()),
        source_ref,
    };
    let ctx = SessionCtx {
        workspace_root: Path::new(&exec_root).to_path_buf(),
        permission_mode,
        // exec / explore 轨道恒 High 档
        model_level: ModelLevel::High,
    };
    // 调用段：组合根 + 内核（解析/快照/编排全部下沉；命令体零解析残留）。
    // store 半边注入 workspace root 库实例（compose 拆参，design D8；双 root
    // 不变量——`cwd` 只进上方 SessionCtx.workspace_root，`for_root` 恒受
    // `root` 支配，worktree 路径不派生第二份 workspace 库）
    let stores = app.state::<WorkspaceStores>();
    let registry = app.state::<Arc<StopRegistry>>();
    let streams = app.state::<Arc<SessionStreamRegistry>>();
    // ask 注册表 `Arc` 先取出再进组合根（不跨 await 持 `State` 句柄）
    let ask_registry = Arc::clone(app.state::<Arc<AskRegistry>>().inner());
    // steer 注入注册表同址取出（与 ask 成组进组合根）
    let steer_registry = Arc::clone(app.state::<Arc<SteerRegistry>>().inner());
    let store = stores.for_root(&root).map_err(|e| e.to_string())?;
    // 当前运行版本（`tauri.conf.json` 经 `../package.json` 跟随，即真实运行版本）：
    // 随快照正文的运行版本段进会话系统提示词
    let app_version = app.package_info().version.to_string();
    let composed = compose_turn(
        stores.inner(),
        Arc::clone(registry.inner()),
        Arc::clone(streams.inner()),
        ask_registry,
        steer_registry,
        store,
        agent,
        // 写入保护规则装配根 = **主仓 root**（工作区配置权威所在）；
        // `exec_root` 仍只进上方 `SessionCtx.workspace_root`
        Path::new(&root),
        // 通用侧无编排停等面（change-chat 例外见 `ChatAskPort` doc）
        Some(Arc::new(ChatAskPort)),
        // 协议写盘端口：写盘单点的唯一实现，本处是通用会话（含 `/architecture`
        // 页内会话）的注入点
        Some(Arc::new(ArchiArtifactWriter) as Arc<dyn archi::ArtifactWriter>),
        &app_version,
    )?;
    let running = composed.begin(session, prompt, ctx, provenance)?;
    // 后台转发任务：内核泵输出 → Channel（事件与终态同构流出）；提前 resolve
    // 返回 running 态轮行（id 立即可知），终态 MUST NOT 依赖 invoke 返回
    let summary = agent::running_summary(&running);
    let session_id = running.session_id.clone();
    tauri::async_runtime::spawn(async move {
        let _ = running
            .drive(move |output| match output {
                KernelOutput::Observation(event) => {
                    let _ = on_event.send(AgentRunMessage::Event { event });
                }
                KernelOutput::TurnFinished(outcome) => {
                    let _ = on_event.send(AgentRunMessage::Record {
                        record: agent::outcome_summary(&outcome, &session_id),
                    });
                }
            })
            .await;
    });
    Ok(summary)
}

#[tauri::command]
#[specta::specta]
pub fn agent_stop(
    registry: State<'_, Arc<StopRegistry>>,
    root: String,
    session_id: String,
) -> Result<(), String> {
    // miss 幂等：句柄不在注册表即已终态或不存在（含 blank root），无副作用
    // 直接成功、不改既有终态；root 寻址保留
    if is_blank_root(&root) {
        return Ok(());
    }
    registry.request_stop(&session_id);
    Ok(())
}

/// 软停止（排队消息打断）：当前步（一次模型响应 + 其工具调用）收口后以
/// `stopped` 收敛，不打断在途请求、不开启下一步；miss 幂等。
#[tauri::command]
#[specta::specta]
pub fn agent_interrupt(
    registry: State<'_, Arc<StopRegistry>>,
    root: String,
    session_id: String,
) -> Result<(), String> {
    if is_blank_root(&root) {
        return Ok(());
    }
    registry.request_soft_stop(&session_id);
    Ok(())
}

/// 排队 prompt 入队 + 软停止当前步（运行中发送）：入队一次登记 + 置位软停止。
/// blank root / blank session_id / blank text 显式 `Err`（文案携字段名）；会话
/// 未在运行（排队表无该会话）→ `Err`「会话未在运行，无法排队」。软停止寻址同
/// `agent_interrupt`（miss 幂等）。
#[tauri::command]
#[specta::specta]
pub fn agent_queue_prompt(
    queue: State<'_, Arc<PromptQueue>>,
    registry: State<'_, Arc<StopRegistry>>,
    root: String,
    session_id: String,
    text: String,
) -> Result<(), String> {
    if is_blank_root(&root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    if session_id.trim().is_empty() {
        return Err("非法 session_id: 不得为空白".to_owned());
    }
    if text.trim().is_empty() {
        return Err("非法 text: 不得为空白".to_owned());
    }
    queue.enqueue(&session_id, text)?;
    registry.request_soft_stop(&session_id);
    Ok(())
}

/// ask 应答（薄包装三段：参数校验 → 注册表投递 → 错误原样透出，零状态机 /
/// 零广播 / 零清理）。
///
/// 校验面只覆盖两个**寻址**参数（空白会让注册表查不到任何条目，是纯误用）；
/// `text` 原样透传（后端不替用户裁量应答内容）。miss 显式 `Err` 而非幂等 `Ok`：
/// 重复 / 迟到应答都是用户可感知的「卡已不在」事实，静默成功会掩盖双端不同步。
#[tauri::command]
#[specta::specta]
pub fn agent_answer(
    registry: State<'_, Arc<AskRegistry>>,
    root: String,
    session_id: String,
    text: String,
) -> Result<(), String> {
    if is_blank_root(&root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    if session_id.trim().is_empty() {
        return Err("非法 session_id: 不得为空白".to_owned());
    }
    registry.answer(&session_id, text)
}

/// 补充说明注入（薄包装四段：三参校验 → ask 槽判据 → 注册表投递 → ack 等待）：
/// 零新开会话 / 轮、零状态机操作、零通知广播、零排队续跑。判据次序是硬要求
/// （ask 阻塞期 `SteerRegistry` 条目仍在场，只看 miss 判不出来）；三条不可送达
/// 文案各自独立（成因可辨，MUST NOT 归一成一句「发送失败」）。
///
/// `text` 要校验空白：它会落成 `Message::user` 进史并成为下一次请求的输入，
/// 空串进去等于给模型塞一条空消息（应答是自由文本，故 `agent_answer` 不校验）。
/// 两个 `State` 的 `Arc` 先取出再 await（不跨 await 持借用）。
#[tauri::command]
#[specta::specta]
pub async fn agent_steer(
    steer: State<'_, Arc<SteerRegistry>>,
    ask: State<'_, Arc<AskRegistry>>,
    root: String,
    session_id: String,
    text: String,
) -> Result<(), String> {
    if is_blank_root(&root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    if session_id.trim().is_empty() {
        return Err("非法 session_id: 不得为空白".to_owned());
    }
    if text.trim().is_empty() {
        return Err("非法 text: 不得为空白".to_owned());
    }
    let steer_registry = Arc::clone(steer.inner());
    let ask_registry = Arc::clone(ask.inner());
    // ① ask 槽判据（取 ask 锁即释放）
    if ask_registry.is_pending(&session_id) {
        return Err("等待应答中，补充说明不可送达".to_owned());
    }
    // ② 注册表投递（取 steer 锁即释放；miss 与 send 失败同臂）
    let (ack, delivered) = tokio::sync::oneshot::channel::<()>();
    steer_registry.request(&session_id, SteerMessage { text, ack })?;
    // ③ ack 等待（零锁；对端 drop 即「生效前结束」）
    delivered
        .await
        .map_err(|_| "未送达（会话在补充说明生效前结束）".to_owned())
}

/// 会话级实时流订阅（薄包装三段：参数转换 → 注册表订阅 → `Channel` 前向，
/// 无编排无落库）：按轮收流，轮终态以 `Record` 收尾后命令返回（订阅流按轮划
/// 分，不长连接跨轮）；blank root / 无运行轮（会话未运行 / 已终态 / 未知 id）
/// 幂等立即 `Ok(())`；广播溢出（lagged）与条目除名（closed）均以断流收尾，
/// MUST NOT 投递伪终态。
#[tauri::command]
#[specta::specta]
pub async fn agent_session_watch(
    app: AppHandle,
    on_event: Channel<AgentRunMessage>,
    root: String,
    session_id: String,
    since_seq: u64,
) -> Result<(), String> {
    agent_session_watch_with(app, on_event, root, session_id, since_seq).await
}

/// [`agent_session_watch`] 的泛型测试缝（生产注入 Wry 句柄、测试注入
/// MockRuntime 句柄，沿 `agent_start_with` 先例）。
pub(crate) async fn agent_session_watch_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    on_event: Channel<AgentRunMessage>,
    root: String,
    session_id: String,
    since_seq: u64,
) -> Result<(), String> {
    if is_blank_root(&root) {
        return Ok(());
    }
    // 注册表 `Arc` 先取出（不跨 await 持 `State` 句柄）；无条目即无运行轮
    let streams = {
        let state = app.state::<Arc<SessionStreamRegistry>>();
        Arc::clone(state.inner())
    };
    let Some(mut subscription) = streams.subscribe(&session_id, since_seq) else {
        return Ok(());
    };
    loop {
        match subscription.recv().await {
            Ok(SessionStreamItem::Event(event)) => {
                if on_event.send(AgentRunMessage::Event { event }).is_err() {
                    break;
                }
            }
            Ok(SessionStreamItem::Finished(outcome)) => {
                // 末拍轮终态：投递失败不影响订阅释放（尽力语义）
                let _ = on_event.send(AgentRunMessage::Record {
                    record: agent::outcome_summary(&outcome, &session_id),
                });
                break;
            }
            // 断流兜底：滞后溢出与条目除名均结束命令（客户端据断流重放重订）
            Err(SessionStreamRecvError::Lagged(_) | SessionStreamRecvError::Closed) => break,
        }
    }
    Ok(())
}

/// 会话清单分页 + 聚合统计
#[tauri::command]
#[specta::specta]
pub async fn agent_sessions(
    app: AppHandle,
    root: String,
    source: Option<String>,
    source_ref: Option<String>,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    agent_sessions_with(app, root, source, source_ref, offset, limit).await
}

/// [`agent_sessions`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn agent_sessions_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    source: Option<String>,
    source_ref: Option<String>,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    store_task::run_store_task("会话清单读取任务失败", app, move |stores| {
        agent_sessions_inner(
            stores,
            &root,
            source.as_deref(),
            source_ref.as_deref(),
            offset,
            limit,
        )
    })
    .await
}

fn agent_sessions_inner(
    stores: &WorkspaceStores,
    root: &str,
    source: Option<&str>,
    source_ref: Option<&str>,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    if is_blank_root(root) {
        return Ok(SessionPage {
            sessions: Vec::new(),
            total: 0,
        });
    }
    let store = stores.for_root(root).map_err(|e| e.to_string())?;
    agent_runtime::session_query(store).list_sessions(source, source_ref, offset, limit)
}

/// 会话全史转录重放（密封事件 seq 序，不要求运行进程存活）；blank root →
/// 空结果。
#[tauri::command]
#[specta::specta]
pub async fn agent_session_transcript(
    app: AppHandle,
    root: String,
    session_id: String,
) -> Result<Vec<::agent::AgentEvent>, String> {
    agent_session_transcript_with(app, root, session_id).await
}

/// [`agent_session_transcript`] 的泛型测试缝（冷开 + 转录读取落阻塞池）。
pub(crate) async fn agent_session_transcript_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    session_id: String,
) -> Result<Vec<::agent::AgentEvent>, String> {
    store_task::run_store_task("会话转录读取任务失败", app, move |stores| {
        agent_session_transcript_inner(stores, &root, &session_id)
    })
    .await
}

fn agent_session_transcript_inner(
    stores: &WorkspaceStores,
    root: &str,
    session_id: &str,
) -> Result<Vec<::agent::AgentEvent>, String> {
    if is_blank_root(root) {
        return Ok(Vec::new());
    }
    let store = stores.for_root(root).map_err(|e| e.to_string())?;
    agent_runtime::session_query(store).transcript(session_id)
}

/// 按 id 单查会话（行 + 聚合统计 + 轮行）：root 寻址所属 workspace 库直查
/// DTO，跨库隔离与既有查询命令一致；blank root → 空结果（`None`）；查无此
/// id 显式 `Err`（单查语义与清单空态区分）。
#[tauri::command]
#[specta::specta]
pub async fn session_detail(
    app: AppHandle,
    root: String,
    session_id: String,
) -> Result<Option<SessionSummary>, String> {
    session_detail_with(app, root, session_id).await
}

/// [`session_detail`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn session_detail_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    session_id: String,
) -> Result<Option<SessionSummary>, String> {
    store_task::run_store_task("会话详情读取任务失败", app, move |stores| {
        session_detail_inner(stores, &root, &session_id)
    })
    .await
}

fn session_detail_inner(
    stores: &WorkspaceStores,
    root: &str,
    session_id: &str,
) -> Result<Option<SessionSummary>, String> {
    if is_blank_root(root) {
        return Ok(None);
    }
    let store = stores.for_root(root).map_err(|e| e.to_string())?;
    agent_runtime::session_query(store)
        .find_session_detail(session_id)
        .map(Some)
}

/// 某会话的现算工具面（只读单查面）：按 `root` 寻址所属 workspace 库、按
/// `session_id` 查会话行取其 provenance，现算 `tool_surface(provenance, "")`
/// （`prompt` 恒空串）。只读、单次、无副作用（无写库、无会话发起 / 续轮 /
/// 停止、无订阅 / 广播）；同一入参重复调用逐字节相同；跨 root 隔离（只读
/// `root` 所属库）；blank root → 空结果（不进库解析）；查无该 session id 显式
/// `Err`（与 `session_detail` 同口径）；按行直查（不读转录 / 轮行 / 快照表）。
#[tauri::command]
#[specta::specta]
pub async fn session_tool_surface(
    app: AppHandle,
    root: String,
    session_id: String,
) -> Result<Vec<SessionToolInfo>, String> {
    session_tool_surface_with(app, root, session_id).await
}

/// [`session_tool_surface`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn session_tool_surface_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    session_id: String,
) -> Result<Vec<SessionToolInfo>, String> {
    store_task::run_store_task("会话工具面读取任务失败", app, move |stores| {
        session_tool_surface_inner(stores, &root, &session_id)
    })
    .await
}

fn session_tool_surface_inner(
    stores: &WorkspaceStores,
    root: &str,
    session_id: &str,
) -> Result<Vec<SessionToolInfo>, String> {
    if is_blank_root(root) {
        return Ok(Vec::new());
    }
    let store = stores.for_root(root).map_err(|e| e.to_string())?;
    let record = store
        .find_session(session_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("会话不存在: id={session_id}"))?;
    let provenance = SessionProvenance {
        source: record.source,
        source_ref: record.source_ref,
    };
    agent_runtime::tool_surface(&provenance, "")
}

/// 某 change 的 chat 会话清单（探测语义薄包装，三段：参数转换 → 内核分页查询
/// → 错误映射）：`source` 词常量收在本层（前端零来源词汇），`source_ref` 即
/// change id 原样（不 trim / 不规范化——URL id 即身份键）；同 change 的流程
/// 会话为四段 `{changeId}/{phase}/{role}/{attempt}`，精确相等过滤下不撞。
/// blank root → 空页信封（读面语义，与 `agent_sessions` 同口径）。
#[tauri::command]
#[specta::specta]
pub async fn list_change_chat_sessions(
    app: AppHandle,
    root: String,
    id: String,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    list_change_chat_sessions_with(app, root, id, offset, limit).await
}

/// [`list_change_chat_sessions`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn list_change_chat_sessions_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    id: String,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    store_task::run_store_task("change 会话清单读取任务失败", app, move |stores| {
        list_change_chat_sessions_inner(stores, &root, &id, offset, limit)
    })
    .await
}

fn list_change_chat_sessions_inner(
    stores: &WorkspaceStores,
    root: &str,
    id: &str,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    if is_blank_root(root) {
        return Ok(SessionPage {
            sessions: Vec::new(),
            total: 0,
        });
    }
    let store = stores.for_root(root).map_err(|e| e.to_string())?;
    agent_runtime::session_query(store).list_sessions(
        Some(CHANGE_CHAT_SOURCE),
        Some(id),
        offset,
        limit,
    )
}

/// 架构页通用会话清单（薄包装，三段同 `list_change_chat_sessions`：参数转换 →
/// 内核分页查询 → 错误映射）：`source` 词常量收在本层（前端零来源词汇），
/// `source_ref` **不过滤**（`None`——架构页会话恒 `null`，一个 workspace 一份
/// 历史）；与 change chat 的两段 `source_ref`、流程会话的四段
/// `{changeId}/{phase}/{role}/{attempt}` 因 `source` 词不同精确不相撞。
/// blank root → 空页信封（读面语义，与 `agent_sessions` 同口径）。
#[tauri::command]
#[specta::specta]
pub async fn list_archi_chat_sessions(
    app: AppHandle,
    root: String,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    list_archi_chat_sessions_with(app, root, offset, limit).await
}

/// [`list_archi_chat_sessions`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn list_archi_chat_sessions_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    store_task::run_store_task("archi 会话清单读取任务失败", app, move |stores| {
        list_archi_chat_sessions_inner(stores, &root, offset, limit)
    })
    .await
}

fn list_archi_chat_sessions_inner(
    stores: &WorkspaceStores,
    root: &str,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    if is_blank_root(root) {
        return Ok(SessionPage {
            sessions: Vec::new(),
            total: 0,
        });
    }
    let store = stores.for_root(root).map_err(|e| e.to_string())?;
    agent_runtime::session_query(store).list_sessions(Some(ARCHI_CHAT_SOURCE), None, offset, limit)
}

/// 配置页常驻会话清单（薄包装，逐段同 `list_archi_chat_sessions`：参数转换 →
/// 内核分页查询 → 错误映射）：`source` 词常量收在本层（前端零来源词汇），
/// `source_ref` **不过滤**（`None`——config 会话恒 `null`，一个 workspace 一份
/// 历史）；与 archi 会话、change chat 的两段 `source_ref`、流程会话的四段
/// `{changeId}/{phase}/{role}/{attempt}` 因 `source` 词不同精确不相撞。
/// blank root → 空页信封（读面语义，不触库）。
#[tauri::command]
#[specta::specta]
pub async fn list_config_chat_sessions(
    app: AppHandle,
    root: String,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    list_config_chat_sessions_with(app, root, offset, limit).await
}

/// [`list_config_chat_sessions`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn list_config_chat_sessions_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    store_task::run_store_task("config 会话清单读取任务失败", app, move |stores| {
        list_config_chat_sessions_inner(stores, &root, offset, limit)
    })
    .await
}

fn list_config_chat_sessions_inner(
    stores: &WorkspaceStores,
    root: &str,
    offset: u32,
    limit: u32,
) -> Result<SessionPage, String> {
    if is_blank_root(root) {
        return Ok(SessionPage {
            sessions: Vec::new(),
            total: 0,
        });
    }
    let store = stores.for_root(root).map_err(|e| e.to_string())?;
    agent_runtime::session_query(store).list_sessions(Some(CONFIG_CHAT_SOURCE), None, offset, limit)
}
