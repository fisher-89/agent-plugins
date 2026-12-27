use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{App, Manager, State};

use ::agent::{
    AgentEventKind, AgentMessageRole, AgentPermissionMode, AgentRunStatus, AskRegistry,
    PromptQueue, SessionStreamRegistry, SteerMessage, SteerRegistry, StopRegistry,
};
use store::{
    AgentEngineKind, AgentInstanceRecord, AgentModelTiers, AgentProviderProtocol,
    AgentProviderRecord, AgentRunRecord, SessionConfigSnapshot, SessionRecord, WorkspaceStores,
};

use super::{agent_session_watch_with, agent_start, agent_start_with, agent_stop};

/// 命令 wrapper 的同步测试缝：async 化后语义由 `*_inner` 承载（首 poll 判据另测）。
fn agent_sessions(
    stores: State<'_, WorkspaceStores>,
    root: String,
    source: Option<String>,
    source_ref: Option<String>,
    offset: u32,
    limit: u32,
) -> Result<::agent::SessionPage, String> {
    super::agent_sessions_inner(
        stores.inner(),
        &root,
        source.as_deref(),
        source_ref.as_deref(),
        offset,
        limit,
    )
}

fn agent_session_transcript(
    stores: State<'_, WorkspaceStores>,
    root: String,
    session_id: String,
) -> Result<Vec<::agent::AgentEvent>, String> {
    super::agent_session_transcript_inner(stores.inner(), &root, &session_id)
}

fn session_detail(
    stores: State<'_, WorkspaceStores>,
    root: String,
    session_id: String,
) -> Result<Option<::agent::SessionSummary>, String> {
    super::session_detail_inner(stores.inner(), &root, &session_id)
}

fn list_change_chat_sessions(
    stores: State<'_, WorkspaceStores>,
    root: String,
    id: String,
    offset: u32,
    limit: u32,
) -> Result<::agent::SessionPage, String> {
    super::list_change_chat_sessions_inner(stores.inner(), &root, &id, offset, limit)
}

fn list_archi_chat_sessions(
    stores: State<'_, WorkspaceStores>,
    root: String,
    offset: u32,
    limit: u32,
) -> Result<::agent::SessionPage, String> {
    super::list_archi_chat_sessions_inner(stores.inner(), &root, offset, limit)
}

fn list_config_chat_sessions(
    stores: State<'_, WorkspaceStores>,
    root: String,
    offset: u32,
    limit: u32,
) -> Result<::agent::SessionPage, String> {
    super::list_config_chat_sessions_inner(stores.inner(), &root, offset, limit)
}

/// 工具面单查命令的同步测试缝（async 化后语义由 `*_inner` 承载；首 poll 判据另测）。
fn session_tool_surface(
    stores: State<'_, WorkspaceStores>,
    root: String,
    session_id: String,
) -> Result<Vec<::agent::SessionToolInfo>, String> {
    super::session_tool_surface_inner(stores.inner(), &root, &session_id)
}

// ---------------------------------------------------------------------------
// 装置：tempdir 真库 + mock app 托管态 + fixture 落库
// ---------------------------------------------------------------------------

/// 数据根 + workspace 根目录临时环境：tempfile RAII，测试结束自动清理。
struct Env {
    data_dir: tempfile::TempDir,
    ws_root: tempfile::TempDir,
}

impl Env {
    fn new(tag: &str) -> Self {
        let data_dir = tempfile::Builder::new()
            .prefix(&format!("exec-cmd-test-{tag}-data-"))
            .tempdir()
            .expect("创建数据根临时目录失败");
        let ws_root = tempfile::Builder::new()
            .prefix(&format!("exec-cmd-test-{tag}-root-"))
            .tempdir()
            .expect("创建 workspace 根临时目录失败");
        Self { data_dir, ws_root }
    }

    /// 在 workspace 根下创建真实目录并返回路径（for_root canonical 基准）。
    fn ws(&self, name: &str) -> PathBuf {
        let dir = self.ws_root.path().join(name);
        fs::create_dir_all(&dir).expect("创建 workspace 目录失败");
        dir
    }

    /// 目录路径转命令面 String root。
    fn root_of(&self, name: &str) -> String {
        self.ws(name).to_string_lossy().into_owned()
    }
}

/// 以 MockRuntime 建测用 app，并在其中 manage 真实 WorkspaceStores（打开 env
/// 数据根的全局库）与 `Arc<StopRegistry>`（内核治理面挂载，须先于 start 托管）。
fn app_with_stores(env: &Env) -> App<tauri::test::MockRuntime> {
    let app = tauri::test::mock_app();
    let stores = WorkspaceStores::open(env.data_dir.path()).expect("打开测试全局库失败");
    app.manage(stores);
    app.manage(Arc::new(StopRegistry::new()));
    // 会话实时流注册表：与 `src/main.rs` 同型空表托管（watch 命令取用面）
    app.manage(Arc::new(SessionStreamRegistry::new()));
    // ask 应答注册表：与 `src/main.rs` 同型空表托管（agent_answer 取用面）
    app.manage(Arc::new(AskRegistry::default()));
    // steer 注入注册表：与 `src/main.rs` 同址同型空表托管（agent_steer 取用面）
    app.manage(Arc::new(SteerRegistry::default()));
    // 排队 prompt 表：与 `src/main.rs` 同址同型空表托管（agent_queue_prompt 取用面）
    app.manage(Arc::new(PromptQueue::new()));
    app
}

/// 会话读命令首 poll 为 `Pending`：冷开落阻塞池（逐命令取样）。
#[test]
fn 会话读命令首次poll为pending() {
    let env = Env::new("offload-first-poll");
    let app = app_with_stores(&env);
    let root = env.root_of("offload");
    crate::commands::assert_offloaded(super::agent_sessions_with(
        app.handle().clone(),
        root.clone(),
        None,
        None,
        0,
        20,
    ));
    crate::commands::assert_offloaded(super::agent_session_transcript_with(
        app.handle().clone(),
        root.clone(),
        "ses-offload".to_owned(),
    ));
    crate::commands::assert_offloaded(super::session_detail_with(
        app.handle().clone(),
        root.clone(),
        "ses-offload".to_owned(),
    ));
    crate::commands::assert_offloaded(super::list_change_chat_sessions_with(
        app.handle().clone(),
        root.clone(),
        "chg-offload".to_owned(),
        0,
        20,
    ));
    crate::commands::assert_offloaded(super::list_archi_chat_sessions_with(
        app.handle().clone(),
        root.clone(),
        0,
        20,
    ));
    crate::commands::assert_offloaded(super::list_config_chat_sessions_with(
        app.handle().clone(),
        root,
        0,
        20,
    ));
    crate::commands::assert_offloaded(super::session_tool_surface_with(
        app.handle().clone(),
        env.root_of("offload"),
        "ses-offload".to_owned(),
    ));
}

/// 丢弃型 Channel（发送信封即弃；查询面用例不观测实时流）。
fn discarding_channel() -> Channel<super::agent::AgentRunMessage> {
    Channel::new(|_: InvokeResponseBody| Ok(()))
}

/// 捕获型 Channel：逐信封收下序列化 JSON（终态部件观测半边）。
fn capturing_channel() -> (
    Channel<super::agent::AgentRunMessage>,
    Arc<Mutex<Vec<serde_json::Value>>>,
) {
    let captured = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&captured);
    let channel = Channel::new(move |body: InvokeResponseBody| {
        if let InvokeResponseBody::Json(text) = body {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                sink.lock().expect("捕获锁不可中毒").push(value);
            }
        }
        Ok(())
    });
    (channel, captured)
}

fn seed_provider(
    stores: &WorkspaceStores,
    name: &str,
    api_key: &str,
    base_url: &str,
    high: &str,
) -> i64 {
    stores
        .global()
        .upsert_agent_provider(AgentProviderRecord::new(
            name.to_owned(),
            AgentProviderProtocol::Openai,
            base_url.to_owned(),
            api_key.to_owned(),
            AgentModelTiers {
                high: high.to_owned(),
                medium: "m-medium".to_owned(),
                low: "m-low".to_owned(),
            },
            None,
            None,
        ))
        .expect("落 provider fixture")
        .id
}

/// sdk 默认实例 fixture（返回实例 id；同时置 root 对应 workspace 默认）。
fn seed_sdk_default(stores: &WorkspaceStores, root: &str, name: &str, provider_id: i64) -> i64 {
    let id = stores
        .global()
        .upsert_agent_instance(AgentInstanceRecord::new(
            name.to_owned(),
            AgentEngineKind::Sdk,
            Some(provider_id),
        ))
        .expect("落 sdk 实例 fixture")
        .id;
    stores
        .set_default_agent_instance_for_root(root, id)
        .expect("置 workspace 默认实例 fixture");
    id
}

/// sdk 快照会话行 fixture（Continue 用例底座）。
fn seed_sdk_session(
    store: &store::Store,
    id: &str,
    remote: Option<&str>,
    source: &str,
    source_ref: Option<&str>,
) {
    store
        .create_session(&SessionRecord {
            id: id.to_owned(),
            engine_session_id: remote.map(str::to_owned),
            config_snapshot: SessionConfigSnapshot {
                engine: AgentEngineKind::Sdk,
                agent_instance_id: None,
                model: Some("m-high".to_owned()),
                permission_mode: AgentPermissionMode::BypassPermissions,
            },
            source: source.to_owned(),
            source_ref: source_ref.map(str::to_owned),
            created_at: 1727000000000,
            updated_at: 1727000000000,
        })
        .expect("落会话行 fixture");
}

/// 盖戳密封事件 fixture。
fn stamped(seq: u64, kind: AgentEventKind) -> ::agent::AgentEvent {
    ::agent::AgentEvent::stamp(None, seq, kind)
}

// ---------------------------------------------------------------------------
// agent_sessions / agent_session_transcript：root 寻址直查 DTO（AC-9 查询面）
// ---------------------------------------------------------------------------

#[test]
fn agent_sessions携root直查dto且source过滤透传() {
    let env = Env::new("sessions-query");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");

    // fixture：debug 会话（updated_at 大）+ explore 会话（过滤目标）
    seed_sdk_session(&store, "ses-cmd-debug", Some("sdk-1"), "debug", None);
    store
        .bind_session_remote("ses-cmd-debug", Some("sdk-1"), 1727000009000)
        .expect("bind 应成功");
    seed_sdk_session(&store, "ses-cmd-explore", None, "explore", Some("42"));

    let all = agent_sessions(state.clone(), root.clone(), None, None, 0, 20)
        .expect("清单应成功")
        .sessions;
    let ids: Vec<String> = all.iter().map(|summary| summary.row.id.clone()).collect();
    assert_eq!(
        ids,
        vec!["ses-cmd-debug", "ses-cmd-explore"],
        "updated_at 降序清单（SessionSummary 数组直查）"
    );
    assert_eq!(
        all[0].row.remote_session_id.as_deref(),
        Some("sdk-1"),
        "DTO 逐字段（SessionRow 形态）"
    );

    // source / source_ref 过滤透传
    let explores = agent_sessions(
        state.clone(),
        root.clone(),
        Some("explore".to_owned()),
        None,
        0,
        20,
    )
    .expect("过滤清单应成功")
    .sessions;
    assert_eq!(
        explores
            .iter()
            .map(|s| s.row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["ses-cmd-explore"],
        "source 过滤透传"
    );
    let ref42 = agent_sessions(
        state.clone(),
        root.clone(),
        Some("explore".to_owned()),
        Some("42".to_owned()),
        0,
        20,
    )
    .expect("过滤清单应成功")
    .sessions;
    assert_eq!(ref42.len(), 1);
    let none_match = agent_sessions(
        state.clone(),
        root.clone(),
        Some("explore".to_owned()),
        Some("99".to_owned()),
        0,
        20,
    )
    .expect("过滤清单应成功")
    .sessions;
    assert!(none_match.is_empty(), "source_ref 不匹配为空");
}

#[test]
fn agent_sessions分页offset_limit透传与total为过滤集全量() {
    let env = Env::new("sessions-paged");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    // 三个 debug 会话 + 一个 explore 会话（total 过滤口径对照）
    for id in ["ses-pg-1", "ses-pg-2", "ses-pg-3"] {
        seed_sdk_session(&store, id, None, "debug", None);
    }
    seed_sdk_session(&store, "ses-pg-x", None, "explore", Some("42"));

    // 第 2 页（offset=2, limit=2）：offset/limit 过命令面不加工，直落 store 切片
    let page =
        agent_sessions(state.clone(), root.clone(), None, None, 2, 2).expect("分页清单应成功");
    assert_eq!(page.total, 4, "total = 过滤集全量（非本页长度）");
    assert_eq!(
        page.sessions.len(),
        2,
        "offset/limit 透传（页宽 2 圈定本页）"
    );

    // 越界 offset：空页 + 满 total（与 db 检视同口径）
    let oob = agent_sessions(state.clone(), root.clone(), None, None, 99, 2)
        .expect("越界 offset 合法空页");
    assert!(oob.sessions.is_empty());
    assert_eq!(oob.total, 4, "越界 offset 空页恒携过滤集全量");

    // 过滤 + 分页：total 是过滤集计数（1），不是库内全量
    let filtered = agent_sessions(
        state.clone(),
        root.clone(),
        Some("explore".to_owned()),
        None,
        0,
        20,
    )
    .expect("过滤分页清单应成功");
    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.sessions[0].row.id, "ses-pg-x");
}

#[test]
fn agent_session_transcript落库转录后按seq序全史重放() {
    let env = Env::new("transcript-query");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");

    seed_sdk_session(&store, "ses-cmd-t", None, "debug", None);
    store
        .append_session_events(
            "ses-cmd-t",
            &[
                stamped(
                    0,
                    AgentEventKind::RunStarted {
                        model: Some("claude-opus".to_owned()),
                        session_id: Some("s-1".to_owned()),
                        tools: Vec::new(),
                        mcp_servers: Vec::new(),
                    },
                ),
                stamped(
                    2,
                    AgentEventKind::Message {
                        role: AgentMessageRole::Assistant,
                        blocks: Vec::new(),
                        parent_tool_use_id: None,
                    },
                ),
                stamped(
                    5,
                    AgentEventKind::TurnDone {
                        subtype: "success".to_owned(),
                        is_error: false,
                        num_turns: Some(1),
                        duration_ms: Some(10),
                        cost_usd: None,
                        usage: serde_json::Value::Null,
                        session_id: Some("s-1".to_owned()),
                    },
                ),
            ],
        )
        .expect("落转录");

    let transcript =
        agent_session_transcript(state, root, "ses-cmd-t".to_owned()).expect("转录应成功");
    let seqs: Vec<u64> = transcript.iter().map(|event| event.seq).collect();
    assert_eq!(seqs, vec![0, 2, 5], "全史密封事件按 seq 序返回（AC-9）");
    // 密封-only：转录不含 delta（store 防御半边的命令面投影）
    assert!(transcript.iter().all(|event| event.kind.is_sealed()));
}

#[test]
fn 不存在会话转录空数组且blank_root守卫空结果() {
    let env = Env::new("transcript-guard");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    // 不存在会话：空数组
    let root = env.root_of("alpha");
    let transcript = agent_session_transcript(state.clone(), root, "ses-404".to_owned())
        .expect("不存在会话返回空数组");
    assert!(transcript.is_empty());

    // blank root：守卫拦截返回空结果（root 寻址与 Result 模板保留）
    let blank = agent_session_transcript(state.clone(), String::new(), "ses-x".to_owned())
        .expect("blank root 返回空结果不报错");
    assert!(blank.is_empty());
    let blank_list =
        agent_sessions(state, String::new(), None, None, 0, 20).expect("blank root 清单返回空结果");
    assert!(blank_list.sessions.is_empty());
    assert_eq!(blank_list.total, 0, "blank root 空信封 total=0");
}

// ---------------------------------------------------------------------------
// session_detail：按 id 单查（row + stats + turns 三件套，AC-6 命令面投影）
// ---------------------------------------------------------------------------

/// seed 已收轮 + 密封转录的完整会话（单查三件套断言底座），返回轮 id。
fn seed_session_with_closed_turn(store: &store::Store, id: &str) -> i64 {
    seed_sdk_session(store, id, None, "debug", None);
    let turn = store
        .begin_agent_turn(id, 1727000000000)
        .expect("begin 轮行 fixture")
        .id;
    let record = AgentRunRecord {
        id: turn,
        session_id: Some(id.to_owned()),
        status: AgentRunStatus::Completed,
        started_at: 1727000000000,
        finished_at: Some(1727000005000),
        num_turns: Some(3),
        cost_usd: Some(0.2),
        duration_ms: Some(4000),
        error: None,
    };
    store
        .finish_agent_turn(turn, &record)
        .expect("finish 轮行 fixture");
    store
        .append_session_events(
            id,
            &[
                stamped(
                    0,
                    AgentEventKind::Message {
                        role: AgentMessageRole::Assistant,
                        blocks: Vec::new(),
                        parent_tool_use_id: None,
                    },
                ),
                stamped(
                    2,
                    AgentEventKind::TurnDone {
                        subtype: "success".to_owned(),
                        is_error: false,
                        num_turns: Some(3),
                        duration_ms: Some(4000),
                        cost_usd: None,
                        usage: serde_json::json!({ "input_tokens": 7, "output_tokens": 9 }),
                        session_id: Some("s-1".to_owned()),
                    },
                ),
            ],
        )
        .expect("落转录 fixture");
    turn
}

#[test]
fn session_detail直查返回三件套与清单面对应条目全等() {
    let env = Env::new("detail-hit");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_session_with_closed_turn(&store, "ses-detail-1");

    let found = session_detail(state.clone(), root.clone(), "ses-detail-1".to_owned())
        .expect("单查应成功")
        .expect("命中为 Some 包裹（查无此 id 才 Err）");

    // 与清单面对应条目逐字段全等（聚合形状单一来源）
    let listed = agent_sessions(state.clone(), root.clone(), None, None, 0, 20)
        .expect("清单应成功")
        .sessions;
    assert_eq!(listed.len(), 1);
    assert_eq!(found, listed[0], "命令面单查与清单面同形状");

    // 三件套逐面锚定：row + stats（轮数 / 墙钟 / token 现算）+ turns 全量
    assert_eq!(found.row.id, "ses-detail-1");
    assert_eq!(
        found.row.provenance.source, "debug",
        "row 面（id / provenance / 双时间戳）随行"
    );
    assert_eq!(found.stats.turn_count, 1, "轮数 = 轮统计行行数");
    assert_eq!(found.stats.total_duration_ms, Some(4000));
    assert_eq!(
        found.stats.input_tokens,
        Some(7),
        "token 自 TurnDone usage 求和"
    );
    assert_eq!(found.turns.len(), 1, "轮统计行全量随行");
    assert_eq!(found.turns[0].status, AgentRunStatus::Completed);
    assert_eq!(found.turns[0].duration_ms, Some(4000));
}

#[test]
fn session_detail运行中会话轮行呈running且应答不加状态字段() {
    let env = Env::new("detail-running");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_sdk_session(&store, "ses-running", None, "debug", None);
    store
        .begin_agent_turn("ses-running", 1727000000000)
        .expect("begin 轮行 fixture（未收轮）");

    let found = session_detail(state, root, "ses-running".to_owned())
        .expect("单查应成功")
        .expect("Some 包裹");

    assert_eq!(found.turns.len(), 1, "轮行清单为唯一状态事实源");
    assert_eq!(
        found.turns[0].status,
        AgentRunStatus::Running,
        "有 running 轮行即 running（消费方自轮行推导）"
    );
    // 命令面不加状态字段：出线键恒为 row / stats / turns 三件
    let value = serde_json::to_value(&found).expect("出线序列化应成功");
    assert!(
        value.get("status").is_none(),
        "命令面不加顶层状态字段，实际: {value}"
    );
    assert!(
        value.get("row").is_some() && value.get("stats").is_some() && value.get("turns").is_some()
    );
}

#[test]
fn session_detail查无此id_err透传不吞成none() {
    let env = Env::new("detail-miss");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");

    let error = session_detail(state, root, "ses-404".to_owned())
        .expect_err("查无此 id 必须 Err（悬挂 id 不伪装空态）");
    assert!(
        error.contains("会话不存在") && error.contains("ses-404"),
        "core Err 原样透传，实际: {error}"
    );
}

#[test]
fn session_detail_blank_root守卫none先行于库寻址() {
    let env = Env::new("detail-blank-root");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    // 空串
    let none = session_detail(state.clone(), String::new(), "ses-x".to_owned())
        .expect("blank root 返回空结果不报错");
    assert!(
        none.is_none(),
        "空串 → Ok(None)（与 agent_sessions 同口径）"
    );
    // 空白串
    let none = session_detail(state, "   ".to_owned(), "ses-x".to_owned())
        .expect("空白 root 返回空结果不报错");
    assert!(none.is_none(), "空白串 → Ok(None)");
}

#[test]
fn session_detail跨root隔离_会话落a库经b库单查err() {
    let env = Env::new("detail-iso");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root_a = env.root_of("alpha");
    let root_b = env.root_of("beta");
    let store_a = state.for_root(&root_a).expect("for_root 应成功");
    seed_session_with_closed_turn(&store_a, "ses-in-a");

    let found = session_detail(state.clone(), root_a, "ses-in-a".to_owned())
        .expect("A 库单查应成功")
        .expect("A 库命中");
    assert_eq!(found.row.id, "ses-in-a");

    let error = session_detail(state, root_b, "ses-in-a".to_owned())
        .expect_err("B 库单查必须 Err（for_root 按 root 寻址所属库）");
    assert!(
        error.contains("会话不存在"),
        "跨库 miss 显式 Err，实际: {error}"
    );
}

// ---------------------------------------------------------------------------
// agent_start：守卫 / 错误映射 / 提前 resolve / 参数转换（三件事纪律）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn agent_start_blank_root守卫err且零落库() {
    let env = Env::new("start-blank-root");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let provider = seed_provider(
        stores.inner(),
        "守卫供应",
        "sk-test",
        "https://api.example.com/v1",
        "m-high",
    );
    seed_sdk_default(stores.inner(), &env.root_of("seed"), "守卫实例", provider);

    let result = agent_start_with(
        app.handle().clone(),
        discarding_channel(),
        "   ".to_owned(),
        "提示词".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        None,
    )
    .await;

    let error = result.expect_err("blank root 必须 Err");
    assert!(
        error.contains("root"),
        "守卫 Err 文案（无 cwd 无从发起），实际: {error}"
    );
    assert!(
        stores
            .inner()
            .for_root(&env.root_of("alpha"))
            .expect("for_root 应成功")
            .list_sessions(None, None)
            .expect("清单应成功")
            .is_empty(),
        "守卫拦截零落库"
    );
}

#[tokio::test]
async fn agent_start无默认agent时err引导管理页() {
    let env = Env::new("start-no-default");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");

    let result = agent_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        "提示词".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        None,
    )
    .await;

    let error = result.expect_err("空库缺省必须 Err");
    assert!(
        error.contains("默认 agent") && error.contains("/agents"),
        "Err 文案含管理页引导语义（AC-9），实际: {error}"
    );
    // 零落库：解析失败不产任何记录
    let store = stores.inner().for_root(&root).expect("for_root 应成功");
    assert!(
        store
            .list_sessions(None, None)
            .expect("清单应成功")
            .is_empty(),
        "解析失败零落库"
    );
}

#[tokio::test]
async fn agent_start_sdk空配置时config_missing映射err直抵前端() {
    let env = Env::new("start-config-missing");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    // 空配置 provider（解析通过、open 段校验失败：错误映射半边的 SDK 臂）
    let provider = seed_provider(stores.inner(), "空配置供应", "", "", "");
    seed_sdk_default(stores.inner(), &root, "空配置实例", provider);

    let result = agent_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        "提示词".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        None,
    )
    .await;

    let error = result.expect_err("空配置必须 Err");
    assert!(
        error.contains("配置缺失") && error.contains("api_key"),
        "AgentStartError → Err(String) 映射直抵前端（三件事纪律的错误映射半边），实际: {error}"
    );
    // 启动失败不产生任何记录（open 失败不落库经真实组合验证）
    let store = stores.inner().for_root(&root).expect("for_root 应成功");
    assert!(
        store
            .list_sessions(None, None)
            .expect("清单应成功")
            .is_empty(),
        "启动失败零落库"
    );
}

#[tokio::test]
async fn agent_start成功链路提前resolve返回running轮行且会话行轮行已落库() {
    let env = Env::new("start-early-resolve");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    // 非法 base_url（URL 含空格）：open 段配置校验通过、请求编码段同步 Err →
    // 泵以 api_error 即时收敛，不落网络不进重试退避
    let provider = seed_provider(
        stores.inner(),
        "提前resolve供应",
        "sk-test",
        "http://bad host/v1",
        "m-high",
    );
    seed_sdk_default(stores.inner(), &root, "提前resolve实例", provider);

    let (channel, captured) = capturing_channel();
    let result = agent_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        "提前 resolve 一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        None,
    )
    .await;

    // 同步段已完成（begin_turn 落库先行于异步泵）：会话行 / 轮行已落库
    let store = stores.inner().for_root(&root).expect("for_root 应成功");
    let summaries = store.list_sessions(None, None).expect("清单应成功");

    let summary = result.expect("成功链路提前 resolve");
    assert_eq!(
        summary.status,
        ::agent::AgentRunStatus::Running,
        "返回 running 态轮行"
    );
    assert_eq!(
        summary.finished_at, None,
        "finishedAt null（提前 resolve 契约）"
    );
    assert!(summary.session_id.starts_with("ses-"), "core 铸会话 id");

    assert_eq!(summaries.len(), 1, "会话行已落库");
    assert_eq!(summaries[0].row.id, summary.session_id);
    assert_eq!(summaries[0].turns.len(), 1, "轮行已落库");
    assert_eq!(summaries[0].turns[0].turn_id, summary.turn_id);
    assert_eq!(
        summaries[0].turns[0].status,
        ::agent::AgentRunStatus::Running
    );
    assert_eq!(
        summaries[0].row.provenance.source, "debug",
        "来源缺省 debug"
    );

    // 等待后台泵收敛（非法 base_url 编码段同步 Err → api_error 即时收敛，
    // 不落网络不触真实 CLI）
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let terminal = captured
            .lock()
            .expect("捕获锁不可中毒")
            .iter()
            .any(|value| value["ipc"] == "record");
        if terminal {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "等待后台收敛超时");
        tokio::task::yield_now().await;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[tokio::test]
async fn agent_start参数转换_session引用与来源与agent透传() {
    let env = Env::new("start-params");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    // 显式 agent（sdk）+ Continue 底座会话（存量 cli 快照：跨引擎拒绝先行验证
    // Continue 寻址正确性——若 session_id 未透传则不会命中跨引擎拒绝）
    let provider = seed_provider(
        stores.inner(),
        "参数转换供应",
        "sk-test",
        "https://api.example.com/v1",
        "m-high",
    );
    let sdk_id = seed_sdk_default(stores.inner(), &root, "参数转换实例", provider);
    let store = stores.inner().for_root(&root).expect("for_root 应成功");
    store
        .create_session(&SessionRecord {
            id: "ses-param-continue".to_owned(),
            engine_session_id: Some("s-cli-1".to_owned()),
            config_snapshot: SessionConfigSnapshot {
                engine: AgentEngineKind::Cli,
                agent_instance_id: None,
                model: Some("m-high".to_owned()),
                permission_mode: AgentPermissionMode::BypassPermissions,
            },
            source: "explore".to_owned(),
            source_ref: Some("7".to_owned()),
            created_at: 1727000000000,
            updated_at: 1727000000000,
        })
        .expect("落 Continue 底座会话行");

    // Continue + source/sourceRef 透传：跨引擎拒绝（存量 cli 快照会话以 sdk agent 续）
    let result = agent_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        "续会话一轮".to_owned(),
        AgentPermissionMode::AcceptEdits,
        Some("ses-param-continue".to_owned()),
        Some("explore".to_owned()),
        Some("7".to_owned()),
        Some(sdk_id),
        None,
    )
    .await;

    let error = result.expect_err("存量 cli 快照会话以 sdk agent 续必须被拒");
    assert!(
        error.contains("非当前引擎产出") && error.contains("ses-param-continue"),
        "session_id 透传至 Continue 校验（参数转换半边），实际: {error}"
    );

    // New 缺省形态：source 缺省 debug 已由提前 resolve 用例断言
}

#[tokio::test]
async fn agent_start_kernelscoped_stopregistry托管的命中链经channel流出终态部件() {
    let env = Env::new("start-stop-channel");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    // 非法 base_url（URL 含空格）：open 段配置校验通过、请求编码段同步 Err——
    // 停止臂与泵收敛竞速收敛口径不变（终态部件观测半边）
    let provider = seed_provider(
        stores.inner(),
        "停止链供应",
        "sk-test",
        "http://bad host/v1",
        "m-high",
    );
    seed_sdk_default(stores.inner(), &root, "停止链实例", provider);

    let (channel, captured) = capturing_channel();

    let summary = agent_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        "停止链一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        None,
    )
    .await
    .expect("提前 resolve");

    // 停止置位（begin_turn 同步段已登记句柄；若后台泵已收敛除名则 miss 幂等
    // 无副作用——命中/miss 两态均不报错，注册表置位语义由 kernel_test 锁定）
    let registry = app.state::<Arc<StopRegistry>>();
    let _ = registry.request_stop(&summary.session_id);

    // 轮询捕获 Channel 直至终态 Record 信封（后台转发任务；停止截停收敛）
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let terminal = loop {
        let found = captured
            .lock()
            .expect("捕获锁不可中毒")
            .iter()
            .find(|value| value["ipc"] == "record")
            .cloned();
        if let Some(record) = found {
            break record;
        }
        assert!(std::time::Instant::now() < deadline, "等待终态 Record 超时");
        tokio::task::yield_now().await;
        std::thread::sleep(std::time::Duration::from_millis(5));
    };

    assert_eq!(
        terminal["record"]["sessionId"],
        serde_json::json!(summary.session_id),
        "终态部件与重放同构（running summary 同会话）"
    );
    assert_eq!(
        terminal["record"]["status"],
        serde_json::json!("stopped"),
        "stopregistry 命中截停 stopped 收敛经 Channel 流出（泵 select 停止臂先于编码段 Err 获胜）"
    );
}

// ---------------------------------------------------------------------------
// agent_stop：会话寻址（root 寻址保留）与幂等
// ---------------------------------------------------------------------------

#[test]
fn agent_stop命中登记句柄置位成功返回ok() {
    let env = Env::new("stop-hit");
    let app = app_with_stores(&env);
    let registry = app.state::<Arc<StopRegistry>>();
    let handle = ::agent::RunHandle::default();
    registry.register("ses-stoppable", handle.clone());

    let result = agent_stop(
        registry.clone(),
        env.root_of("alpha"),
        "ses-stoppable".to_owned(),
    );

    result.expect("命中停止返回 Ok");
    assert!(handle.stop_requested(), "停止信号已置位（AC-7 命令半边）");
}

#[test]
fn agent_stop对未运行会话与不存在session_id幂等ok() {
    let env = Env::new("stop-idempotent");
    let app = app_with_stores(&env);
    let registry = app.state::<Arc<StopRegistry>>();
    let handle = ::agent::RunHandle::default();
    registry.register("ses-live", handle.clone());

    // 未登记 session_id：Ok 不报错
    agent_stop(registry.clone(), env.root_of("alpha"), "ses-404".to_owned()).expect("miss 幂等 Ok");
    assert!(!handle.stop_requested(), "miss 不波及登记句柄");

    // 终态除名后（remove 由内核收敛路径调用）再 stop：幂等忽略
    registry.remove("ses-live");
    agent_stop(
        registry.clone(),
        env.root_of("alpha"),
        "ses-live".to_owned(),
    )
    .expect("除名后幂等 Ok");

    // blank root 天然 miss：Ok 不报错
    agent_stop(registry, String::new(), "ses-live".to_owned()).expect("blank root Ok");
}

// ---------------------------------------------------------------------------
// agent_interrupt：软停止（当前步收口即停）寻址与幂等
// ---------------------------------------------------------------------------

#[test]
fn agent_interrupt命中登记句柄置位软停止且不动硬停止() {
    let env = Env::new("interrupt-hit");
    let app = app_with_stores(&env);
    let registry = app.state::<Arc<StopRegistry>>();
    let handle = ::agent::RunHandle::default();
    registry.register("ses-soft", handle.clone());

    let result = super::agent_interrupt(
        registry.clone(),
        env.root_of("alpha"),
        "ses-soft".to_owned(),
    );

    result.expect("命中软停止返回 Ok");
    assert!(handle.soft_stop_requested(), "软停止信号已置位");
    assert!(!handle.stop_requested(), "不置位硬停止");
}

#[test]
fn agent_interrupt对未运行会话与blank_root幂等ok() {
    let env = Env::new("interrupt-idempotent");
    let app = app_with_stores(&env);
    let registry = app.state::<Arc<StopRegistry>>();
    let handle = ::agent::RunHandle::default();
    registry.register("ses-soft", handle.clone());

    super::agent_interrupt(registry.clone(), env.root_of("alpha"), "ses-404".to_owned())
        .expect("miss 幂等 Ok");
    assert!(!handle.soft_stop_requested(), "miss 不波及登记句柄");

    super::agent_interrupt(registry.clone(), String::new(), "ses-soft".to_owned())
        .expect("blank root Ok");
    assert!(!handle.soft_stop_requested(), "blank root 零触点");
}

/// 错误透传：root 不可寻址（`for_root` canonicalize 失败）→ 三查询命令显式
/// `Err` 记因（不 panic、不产半截结果——查询面错误同口径，blank root 早退
/// 空结果语义之外的显式失败面）。
#[test]
fn root不可寻址_三查询命令err透传不panic() {
    let env = Env::new("for-root-err");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let missing = env
        .data_dir
        .path()
        .join("absent-ws")
        .to_string_lossy()
        .into_owned();

    for err in [
        agent_sessions(state.clone(), missing.clone(), None, None, 0, 20).expect_err("清单应 Err"),
        agent_session_transcript(state.clone(), missing.clone(), "ses-x".to_owned())
            .expect_err("转录应 Err"),
        session_detail(state.clone(), missing.clone(), "ses-x".to_owned()).expect_err("详情应 Err"),
    ] {
        assert!(
            err.contains("canonicalize") && err.contains("absent-ws"),
            "Err 记因 canonicalize 失败与 root 线索，实际: {err}"
        );
    }
}
// ---------------------------------------------------------------------------
// agent_session_watch：会话实时流订阅命令（薄包装三段：blank root / 无运行轮
// 幂等立即结束 / `Event` 前向与末拍 `Record` 后返回；断流不投伪终态）。
// 广播订阅只收订阅后 live 事件（tokio broadcast 语义），故发布拍与命令并发
// 推进（join! 轮询序：命令先完成订阅并挂起，发布随后落拍）。
// ---------------------------------------------------------------------------

/// 发送即失败的 Channel（前向断流臂：命令仍 `Ok` 结束，不 panic 不悬挂）。
fn failing_channel() -> Channel<super::agent::AgentRunMessage> {
    Channel::new(|_: InvokeResponseBody| {
        Err(tauri::Error::AssetNotFound("注入发送失败".to_owned()))
    })
}

/// 注册表句柄（mock app 托管态取出）。
fn streams_of(app: &App<tauri::test::MockRuntime>) -> Arc<SessionStreamRegistry> {
    Arc::clone(app.state::<Arc<SessionStreamRegistry>>().inner())
}

fn sealed_watch_event(seq: u64) -> ::agent::AgentEvent {
    stamped(
        seq,
        AgentEventKind::Message {
            role: AgentMessageRole::Assistant,
            blocks: vec![::agent::AgentBlock::Text {
                text: format!("第 {seq} 段正文"),
                citations: None,
            }],
            parent_tool_use_id: None,
        },
    )
}

fn delta_watch_event(seq: u64, text: &str) -> ::agent::AgentEvent {
    stamped(
        seq,
        AgentEventKind::MessageDelta {
            parent_tool_use_id: None,
            delta: ::agent::AgentDelta::Text {
                text: text.to_owned(),
            },
        },
    )
}

fn watch_outcome(turn_id: i64, status: AgentRunStatus, started_at: i64) -> ::agent::TurnOutcome {
    ::agent::TurnOutcome {
        turn_id,
        status,
        started_at,
        finished_at: 1_727_000_005_000,
        num_turns: Some(2),
        duration_ms: Some(5_000),
        cost_usd: Some(0.25),
        usage: serde_json::json!({ "inputTokens": 10 }),
        error: None,
        remote_session_id: Some("sdk-9-1727000000009".to_owned()),
        soft_stopped: false,
    }
}

fn snapshot_of(captured: &Arc<Mutex<Vec<serde_json::Value>>>) -> Vec<serde_json::Value> {
    captured.lock().expect("捕获锁不可中毒").clone()
}

#[tokio::test]
async fn watch前向事件与末拍record后返回ok() {
    let env = Env::new("watch-forward");
    let app = app_with_stores(&env);
    let session_id = "ses-watch-1".to_owned();
    let streams = streams_of(&app);
    streams.begin(&session_id);
    let (channel, captured) = capturing_channel();

    let watch = agent_session_watch_with(
        app.handle().clone(),
        channel,
        env.root_of("alpha"),
        session_id.clone(),
        1,
    );
    let publish = async {
        tokio::task::yield_now().await;
        for seq in 1..=3 {
            streams.publish(&session_id, sealed_watch_event(seq));
        }
        tokio::task::yield_now().await;
        streams.publish(&session_id, sealed_watch_event(4));
        streams.finish(
            &session_id,
            watch_outcome(7, AgentRunStatus::Completed, 1_727_000_000_000),
        );
    };
    let (result, ()) = tokio::join!(watch, publish);
    result.expect("watch 应 Ok 结束");

    let envelopes = snapshot_of(&captured);
    let kinds: Vec<&serde_json::Value> = envelopes.iter().map(|value| &value["ipc"]).collect();
    assert_eq!(
        kinds,
        vec![
            &serde_json::json!("event"),
            &serde_json::json!("event"),
            &serde_json::json!("event"),
            &serde_json::json!("record"),
        ],
        "since_seq=1 过滤 seq 1，其后 2 / 3 / 4 与末拍 record，实际: {envelopes:?}"
    );
    assert_eq!(
        envelopes[0]["event"]["seq"],
        serde_json::json!(2),
        "事件载荷直投（seq 2 起）"
    );
    assert_eq!(envelopes[1]["event"]["seq"], serde_json::json!(3));
    assert_eq!(envelopes[2]["event"]["seq"], serde_json::json!(4));
    // 末拍 record：TurnSummary 字段与 outcome_summary 投影一致（含 startedAt）
    let record = &envelopes[3]["record"];
    assert_eq!(record["turnId"], serde_json::json!(7));
    assert_eq!(record["sessionId"], serde_json::json!(session_id));
    assert_eq!(record["status"], serde_json::json!("completed"));
    assert_eq!(
        record["startedAt"],
        serde_json::json!(1_727_000_000_000_i64),
        "startedAt 取自终态（D4 收口形状自足）"
    );
    assert_eq!(
        record["finishedAt"],
        serde_json::json!(1_727_000_005_000_i64)
    );
    assert_eq!(record["numTurns"], serde_json::json!(2));
    assert_eq!(record["costUsd"], serde_json::json!(0.25));
    assert_eq!(record["durationMs"], serde_json::json!(5_000));
    assert_eq!(record["error"], serde_json::Value::Null);
}

#[tokio::test]
async fn watch结束即订阅释放_同会话再invoke立即ok零事件() {
    let env = Env::new("watch-release");
    let app = app_with_stores(&env);
    let session_id = "ses-watch-release".to_owned();
    let streams = streams_of(&app);
    streams.begin(&session_id);
    let (channel, captured) = capturing_channel();

    let watch = agent_session_watch_with(
        app.handle().clone(),
        channel,
        env.root_of("alpha"),
        session_id.clone(),
        0,
    );
    let publish = async {
        tokio::task::yield_now().await;
        streams.finish(
            &session_id,
            watch_outcome(1, AgentRunStatus::Completed, 1_727_000_000_000),
        );
    };
    let (result, ()) = tokio::join!(watch, publish);
    result.expect("watch 应 Ok");
    assert_eq!(snapshot_of(&captured).len(), 1, "仅末拍 record");

    // 命令结束即订阅释放；条目已除名 → 再 invoke 立即 Ok 零事件
    let (again, captured_again) = capturing_channel();
    agent_session_watch_with(
        app.handle().clone(),
        again,
        env.root_of("alpha"),
        session_id,
        0,
    )
    .await
    .expect("已收口会话立即 Ok（幂等）");
    assert!(
        snapshot_of(&captured_again).is_empty(),
        "再 invoke 零事件（条目已除名，AC-4 / AC-6）"
    );
}

#[tokio::test]
async fn watch_since_seq取已发最大时零事件只投末拍record() {
    let env = Env::new("watch-filter-max");
    let app = app_with_stores(&env);
    let session_id = "ses-watch-max".to_owned();
    let streams = streams_of(&app);
    streams.begin(&session_id);
    let (channel, captured) = capturing_channel();

    let watch = agent_session_watch_with(
        app.handle().clone(),
        channel,
        env.root_of("alpha"),
        session_id.clone(),
        3,
    );
    let publish = async {
        tokio::task::yield_now().await;
        for seq in 1..=3 {
            streams.publish(&session_id, sealed_watch_event(seq));
        }
        tokio::task::yield_now().await;
        streams.finish(&session_id, watch_outcome(2, AgentRunStatus::Completed, 5));
    };
    let (result, ()) = tokio::join!(watch, publish);
    result.expect("watch 应 Ok");

    let envelopes = snapshot_of(&captured);
    assert_eq!(envelopes.len(), 1, "零事件、只投末拍 record");
    assert_eq!(envelopes[0]["ipc"], serde_json::json!("record"));
}

#[tokio::test]
async fn watch_since_seq零时全量实时事件直投() {
    let env = Env::new("watch-filter-zero");
    let app = app_with_stores(&env);
    let session_id = "ses-watch-zero".to_owned();
    let streams = streams_of(&app);
    streams.begin(&session_id);
    let (channel, captured) = capturing_channel();

    let watch = agent_session_watch_with(
        app.handle().clone(),
        channel,
        env.root_of("alpha"),
        session_id.clone(),
        0,
    );
    let publish = async {
        tokio::task::yield_now().await;
        for seq in 1..=3 {
            streams.publish(&session_id, sealed_watch_event(seq));
        }
        tokio::task::yield_now().await;
        streams.finish(&session_id, watch_outcome(3, AgentRunStatus::Completed, 5));
    };
    let (result, ()) = tokio::join!(watch, publish);
    result.expect("watch 应 Ok");

    let envelopes = snapshot_of(&captured);
    let seqs: Vec<serde_json::Value> = envelopes
        .iter()
        .filter(|value| value["ipc"] == serde_json::json!("event"))
        .map(|value| value["event"]["seq"].clone())
        .collect();
    assert_eq!(
        seqs,
        vec![
            serde_json::json!(1),
            serde_json::json!(2),
            serde_json::json!(3)
        ],
        "since_seq=0 全量实时事件（不重投语义单点在后端）"
    );
    assert_eq!(
        envelopes.last().map(|value| value["ipc"].clone()),
        Some(serde_json::json!("record"))
    );
}

#[tokio::test]
async fn watch_blank_root立即ok零事件零订阅副作用() {
    let env = Env::new("watch-blank-root");
    let app = app_with_stores(&env);
    let session_id = "ses-watch-blank".to_owned();
    let streams = streams_of(&app);
    streams.begin(&session_id);

    for blank in ["", "   ", "\t"] {
        let (channel, captured) = capturing_channel();
        agent_session_watch_with(
            app.handle().clone(),
            channel,
            blank.to_owned(),
            session_id.clone(),
            0,
        )
        .await
        .expect("blank root 立即 Ok");
        assert!(
            snapshot_of(&captured).is_empty(),
            "blank root 零事件（{blank:?}）"
        );
    }

    // 零订阅副作用：条目仍在，事件照常可发布并被后续订阅收取
    assert!(
        streams.subscribe(&session_id, 0).is_some(),
        "blank root 不消耗条目"
    );
}

#[tokio::test]
async fn watch未知session_id立即ok零事件不err() {
    let env = Env::new("watch-unknown");
    let app = app_with_stores(&env);
    let (channel, captured) = capturing_channel();

    agent_session_watch_with(
        app.handle().clone(),
        channel,
        env.root_of("alpha"),
        "ses-404".to_owned(),
        0,
    )
    .await
    .expect("未知会话立即 Ok（与 agent_stop miss 幂等同口径）");
    assert!(snapshot_of(&captured).is_empty(), "零事件");
}

#[tokio::test]
async fn watch已收口会话立即ok零副作用() {
    let env = Env::new("watch-closed");
    let app = app_with_stores(&env);
    let session_id = "ses-watch-closed".to_owned();
    let streams = streams_of(&app);
    streams.begin(&session_id);
    streams.finish(&session_id, watch_outcome(1, AgentRunStatus::Completed, 5));

    let (channel, captured) = capturing_channel();
    agent_session_watch_with(
        app.handle().clone(),
        channel,
        env.root_of("alpha"),
        session_id,
        0,
    )
    .await
    .expect("已收口会话立即 Ok（幂等）");
    assert!(snapshot_of(&captured).is_empty(), "零事件零副作用");
}

#[tokio::test]
async fn watch_channel发送失败时前向断流且命令ok结束() {
    let env = Env::new("watch-channel-fail");
    let app = app_with_stores(&env);
    let session_id = "ses-watch-fail".to_owned();
    let streams = streams_of(&app);
    streams.begin(&session_id);

    // 首条事件即发送失败 → 前向断流返回（不 panic 不悬挂）
    let watch = agent_session_watch_with(
        app.handle().clone(),
        failing_channel(),
        env.root_of("alpha"),
        session_id.clone(),
        0,
    );
    let publish = async {
        tokio::task::yield_now().await;
        streams.publish(&session_id, sealed_watch_event(1));
    };
    let (result, ()) = tokio::join!(watch, publish);
    result.expect("发送失败仍 Ok 结束（不 panic）");
}

#[tokio::test]
async fn watch_lagged断流结束时零伪record() {
    let env = Env::new("watch-lagged");
    let app = app_with_stores(&env);
    let session_id = "ses-watch-lagged".to_owned();
    let streams = streams_of(&app);
    streams.begin(&session_id);
    let (channel, captured) = capturing_channel();

    // 订阅后一次性涌入超容量事件（生产快于消费）→ lagged 断流收尾
    let watch = agent_session_watch_with(
        app.handle().clone(),
        channel,
        env.root_of("alpha"),
        session_id.clone(),
        0,
    );
    let publish = async {
        tokio::task::yield_now().await;
        for seq in 0..4097 {
            streams.publish(&session_id, delta_watch_event(seq, "溢出增量"));
        }
    };
    let (result, ()) = tokio::join!(watch, publish);
    result.expect("lagged 断流同样 Ok 结束");

    let envelopes = snapshot_of(&captured);
    assert!(
        envelopes
            .iter()
            .all(|value| value["ipc"] != serde_json::json!("record")),
        "断流不投伪终态（AC-6），实际: {envelopes:?}"
    );
}

#[tokio::test]
async fn watch信封线格式与since_seq极值承接() {
    let env = Env::new("watch-wire");
    let app = app_with_stores(&env);
    let session_id = "ses-watch-wire".to_owned();
    let streams = streams_of(&app);
    streams.begin(&session_id);
    let (channel, captured) = capturing_channel();

    // sinceSeq = Number.MAX_SAFE_INTEGER（JS 安全整数上界）逐字承接：事件全滤
    let watch = agent_session_watch_with(
        app.handle().clone(),
        channel,
        env.root_of("alpha"),
        session_id.clone(),
        9_007_199_254_740_991,
    );
    let publish = async {
        tokio::task::yield_now().await;
        streams.publish(&session_id, sealed_watch_event(1));
        tokio::task::yield_now().await;
        streams.finish(
            &session_id,
            watch_outcome(4, AgentRunStatus::Failed, 1_727_000_000_000),
        );
    };
    let (result, ()) = tokio::join!(watch, publish);
    result.expect("watch 应 Ok");

    let envelopes = snapshot_of(&captured);
    assert_eq!(envelopes.len(), 1, "极值 sinceSeq 下事件全滤、终态恒投");
    assert_eq!(envelopes[0]["ipc"], serde_json::json!("record"));
    // 线格式：camelCase 字段 + 判别键
    let record = &envelopes[0]["record"];
    assert!(record.get("turnId").is_some(), "record.turnId 在场");
    assert!(record.get("startedAt").is_some(), "record.startedAt 在场");
    assert!(record.get("finishedAt").is_some(), "record.finishedAt 在场");
    assert_eq!(record["status"], serde_json::json!("failed"));
}

#[tokio::test]
async fn watch期间delta直投而转录查询面零delta行() {
    let env = Env::new("watch-delta");
    let app = app_with_stores(&env);
    let root = env.root_of("alpha");
    let session_id = "ses-watch-delta".to_owned();
    // 真库种子：会话行在位（转录空）
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    seed_sdk_session(&store, &session_id, None, "debug", None);

    let streams = streams_of(&app);
    streams.begin(&session_id);
    let (channel, captured) = capturing_channel();

    let watch = agent_session_watch_with(
        app.handle().clone(),
        channel,
        root.clone(),
        session_id.clone(),
        0,
    );
    let publish = async {
        tokio::task::yield_now().await;
        // since_seq = 0 为「已观测最大 seq」上界：事件自 seq 1 起可投
        streams.publish(&session_id, delta_watch_event(1, "实时增量正文"));
        tokio::task::yield_now().await;
        streams.finish(
            &session_id,
            watch_outcome(1, AgentRunStatus::Completed, 1_727_000_000_000),
        );
    };
    let (result, ()) = tokio::join!(watch, publish);
    result.expect("watch 应 Ok");

    let envelopes = snapshot_of(&captured);
    assert_eq!(
        envelopes[0]["event"]["kind"],
        serde_json::json!("messageDelta"),
        "实时面可见 delta"
    );

    // 持久面零新增：转录查询面不含 delta 行
    let transcript = agent_session_transcript(app.state::<WorkspaceStores>(), root, session_id)
        .expect("转录查询应成功");
    assert!(
        transcript.is_empty(),
        "delta 零落库（实时面与持久面分流），实际: {transcript:?}"
    );
}

#[tokio::test]
async fn watch与agent_start终态同源_started_at逐字承接() {
    let env = Env::new("watch-vs-start");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    // 非法 base_url：请求编码段同步 Err → 泵以 api_error 即时收敛（不落网络）
    let provider = seed_provider(
        stores.inner(),
        "同源供应",
        "sk-test",
        "http://bad host/v1",
        "m-high",
    );
    seed_sdk_default(stores.inner(), &root, "同源实例", provider);

    let (start_channel, start_captured) = capturing_channel();
    let summary = agent_start_with(
        app.handle().clone(),
        start_channel,
        root.clone(),
        "同源一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        None,
    )
    .await
    .expect("提前 resolve");

    // 发起流末拍 record（后台驱动任务）与 running 轮行同源同起点
    let start_terminal = wait_for_record(&start_captured).await;
    assert_eq!(
        start_terminal["record"]["status"],
        serde_json::json!("failed"),
        "拒连端点失败收敛"
    );
    assert_eq!(
        start_terminal["record"]["turnId"],
        serde_json::json!(summary.turn_id),
        "发起流终态即本轮轮行"
    );
    assert_eq!(
        start_terminal["record"]["startedAt"],
        serde_json::json!(summary.started_at),
        "终态 startedAt 与 running 轮行同一起点（D4 单一来源）"
    );

    // 收口后订阅面幂等（条目已除名，AC-4 / AC-6 命令面）
    let (watch_channel, watch_captured) = capturing_channel();
    agent_session_watch_with(
        app.handle().clone(),
        watch_channel,
        root,
        summary.session_id.clone(),
        0,
    )
    .await
    .expect("已收口会话 watch 立即 Ok");
    assert!(snapshot_of(&watch_captured).is_empty(), "收口后订阅零事件");
}

/// 轮询捕获直至末拍 `record` 信封（后台驱动任务；不新增计时依赖）。
async fn wait_for_record(captured: &Arc<Mutex<Vec<serde_json::Value>>>) -> serde_json::Value {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let found = captured
            .lock()
            .expect("捕获锁不可中毒")
            .iter()
            .find(|value| value["ipc"] == serde_json::json!("record"))
            .cloned();
        if let Some(record) = found {
            return record;
        }
        assert!(std::time::Instant::now() < deadline, "等待终态 Record 超时");
        tokio::task::yield_now().await;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

// ---------------------------------------------------------------------------
// agent_start 的 cwd 面（双 root 拆分，AC-1 / AC-2）：执行根进 SessionCtx、store
// 半边恒 workspace root；cwd 缺省 / 空白回落 root；非目录显式 Err（不进引擎、
// 不推流、不落库）。复用既有装置（Env / app_with_stores / capturing_channel /
// seed_provider / seed_sdk_default），不新建装置。
// ---------------------------------------------------------------------------

/// chat 归属的 change id（`source_ref` 身份键；URL id 形态原样使用）。
const CHAT_CHANGE_ID: &str = "0199a2f0-chat-0001-000000000001";

/// `workspaces/` 子树下 db 文件计数（`for_root` 唯一的落盘观测面——不以
/// `for_root(&cwd)` 观测，避免断言自身铸库）。
fn workspace_db_count(env: &Env) -> usize {
    let dir = env.data_dir.path().join("workspaces");
    let Ok(entries) = fs::read_dir(&dir) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "redb"))
        .count()
}

/// sdk 默认实例 fixture（非法 base_url：泵即时收敛，不落网络不进重试退避）。
fn seed_fast_failing_default(stores: &WorkspaceStores, root: &str, tag: &str) {
    let provider = seed_provider(
        stores,
        &format!("{tag}供应"),
        "sk-test",
        "http://bad host/v1",
        "m-high",
    );
    seed_sdk_default(stores, root, &format!("{tag}实例"), provider);
}

/// 发起后 root 库内会话清单（断言落库半边的统一读取面）。
fn sessions_in_root(stores: &WorkspaceStores, root: &str) -> Vec<::agent::SessionSummary> {
    stores
        .for_root(root)
        .expect("for_root 应成功")
        .list_sessions(None, None)
        .expect("清单应成功")
}

#[test]
fn agent_start薄入口参数面形状_cwd末位十参同序() {
    // 形状锚：闭包体以 10 个位置实参同序转调命令薄入口（错位 / 缺位即编译失
    // 败）；闭包永不执行——行为断言归下方 `agent_start_with` 用例，生成绑定逐
    // 字断言归 `src/bindings/mod_test.rs`（双侧锁形）。
    let _shape = |app: tauri::AppHandle,
                  on_event: Channel<super::agent::AgentRunMessage>,
                  root: String,
                  prompt: String,
                  permission_mode: ::agent::AgentPermissionMode,
                  session_id: Option<String>,
                  source: Option<String>,
                  source_ref: Option<String>,
                  agent: Option<i64>,
                  cwd: Option<String>| {
        agent_start(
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
    };
}

#[tokio::test]
async fn agent_start_with_cwd真目录作执行根而会话行落root库() {
    let env = Env::new("cwd-exec-root");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    seed_fast_failing_default(stores.inner(), &root, "执行根");
    let worktree = env.ws("wt").to_string_lossy().into_owned();

    let (channel, captured) = capturing_channel();
    let summary = agent_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        "带执行根一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        Some(worktree.clone()),
    )
    .await
    .expect("cwd 为真目录时应成功发起");

    assert_eq!(
        summary.status,
        ::agent::AgentRunStatus::Running,
        "提前 resolve 的 running 态轮行"
    );
    assert!(summary.session_id.starts_with("ses-"), "core 铸会话 id");

    let summaries = sessions_in_root(stores.inner(), &root);
    assert_eq!(
        summaries.len(),
        1,
        "会话行落 workspace root 库（store 半边恒 root）"
    );
    assert_eq!(summaries[0].row.id, summary.session_id);
    assert_eq!(summaries[0].turns.len(), 1, "轮行随会话行落同一库");
    assert_eq!(
        summaries[0].turns[0].status,
        ::agent::AgentRunStatus::Running
    );

    // 后台泵以 api_error 收敛（不落网络）：终态经 Channel 收尾
    let record = wait_for_record(&captured).await;
    assert_eq!(
        record["record"]["sessionId"],
        serde_json::json!(summary.session_id),
        "终态部件同会话"
    );
}

#[tokio::test]
async fn agent_start_with_cwd不派生第二份workspace库() {
    let env = Env::new("cwd-double-root");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    seed_fast_failing_default(stores.inner(), &root, "双根");
    // 基线：先经 root 铸一次库，再计数（此后 cwd 不得再派生文件）
    stores.inner().for_root(&root).expect("for_root 应成功");
    let before = workspace_db_count(&env);
    assert_eq!(before, 1, "基线恰一份 workspace 库");

    // cwd 指向 ws_root 之外的现成目录（数据根自身）：若该值进 `for_root`，
    // workspaces/ 下会多出一份 db 文件
    let outside = env.data_dir.path().to_string_lossy().into_owned();
    agent_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        "双 root 一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        Some(outside),
    )
    .await
    .expect("执行根存在即可发起");

    assert_eq!(
        workspace_db_count(&env),
        before,
        "cwd 不进 for_root——不派生第二份 workspace 库（双 root 不变量）"
    );
    assert_eq!(
        sessions_in_root(stores.inner(), &root).len(),
        1,
        "会话行仍落 root 库"
    );
}

#[tokio::test]
async fn agent_start_with_cwd缺省回落root行为逐字不变() {
    let env = Env::new("cwd-none");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    seed_fast_failing_default(stores.inner(), &root, "缺省根");

    let (channel, captured) = capturing_channel();
    let summary = agent_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        "无执行根一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        None,
    )
    .await
    .expect("cwd 缺省零 Err（既有语义逐字不变）");

    assert_eq!(summary.status, ::agent::AgentRunStatus::Running);
    let summaries = sessions_in_root(stores.inner(), &root);
    assert_eq!(summaries.len(), 1, "会话行落 root 库");
    assert_eq!(summaries[0].turns.len(), 1, "轮行 running 落库");
    let record = wait_for_record(&captured).await;
    assert_eq!(
        record["record"]["turnId"],
        serde_json::json!(summary.turn_id),
        "Channel 收 record 收尾（终态不依赖 invoke 返回）"
    );
}

#[tokio::test]
async fn agent_start_with_空白cwd回落root不当不存在目录() {
    for blank in ["", "   ", "\t\n "] {
        let env = Env::new("cwd-blank");
        let app = app_with_stores(&env);
        let stores = app.state::<WorkspaceStores>();
        let root = env.root_of("alpha");
        seed_fast_failing_default(stores.inner(), &root, "空白根");

        let summary = agent_start_with(
            app.handle().clone(),
            discarding_channel(),
            root.clone(),
            "空白 cwd 一轮".to_owned(),
            AgentPermissionMode::BypassPermissions,
            None,
            None,
            None,
            None,
            Some(blank.to_owned()),
        )
        .await
        .unwrap_or_else(|error| panic!("空白 cwd {blank:?} 应回落 root 不报错，实际: {error}"));

        let summaries = sessions_in_root(stores.inner(), &root);
        assert_eq!(summaries.len(), 1, "空白 cwd {blank:?} 的会话行落 root 库");
        assert_eq!(summaries[0].row.id, summary.session_id);
    }
}

#[tokio::test]
async fn agent_start_with归属写侧source与source_ref原样落库() {
    let env = Env::new("cwd-provenance");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    seed_fast_failing_default(stores.inner(), &root, "归属");

    let summary = agent_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        "归属一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        Some("change".to_owned()),
        Some(CHAT_CHANGE_ID.to_owned()),
        None,
        Some(env.ws("wt").to_string_lossy().into_owned()),
    )
    .await
    .expect("归属字段不影响发起");

    let summaries = sessions_in_root(stores.inner(), &root);
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].row.id, summary.session_id);
    assert_eq!(
        summaries[0].row.provenance.source, "change",
        "source 写侧原样落库（AC-3 写侧前置）"
    );
    assert_eq!(
        summaries[0].row.provenance.source_ref.as_deref(),
        Some(CHAT_CHANGE_ID),
        "source_ref 即 change id（不 trim / 不规范化）"
    );
}

#[tokio::test]
async fn agent_start_with_cwd不存在时显式err且零落库零推流() {
    let env = Env::new("cwd-missing");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let missing = env
        .ws_root
        .path()
        .join("gone-wt")
        .to_string_lossy()
        .into_owned();

    let (channel, captured) = capturing_channel();
    let error = agent_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        "目录缺失一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        Some(missing.clone()),
    )
    .await
    .expect_err("cwd 非存在目录必须显式 Err");

    assert!(
        error.contains("worktree 目录不存在（可能已被手动删除）"),
        "Err 文案含缺失判据，实际: {error}"
    );
    assert!(
        error.contains(&missing),
        "Err 文案含路径原文，实际: {error}"
    );
    assert!(
        sessions_in_root(stores.inner(), &root).is_empty(),
        "未进引擎：零会话行（无会话即无轮行）"
    );
    assert!(
        snapshot_of(&captured).is_empty(),
        "未进引擎：零信封（不推流）"
    );
}

#[tokio::test]
async fn agent_start_with_cwd指向文件时按is_dir判据err() {
    let env = Env::new("cwd-file");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let file = env.ws_root.path().join("not-a-dir.txt");
    fs::write(&file, "不是目录").expect("落临时文件 fixture");
    assert!(file.is_file(), "fixture 确为文件而非目录");
    let as_dir = file.to_string_lossy().into_owned();

    let (channel, captured) = capturing_channel();
    let error = agent_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        "指向文件一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        Some(as_dir.clone()),
    )
    .await
    .expect_err("cwd 指向文件（存在但非目录）必须 Err");

    assert!(
        error.contains("worktree 目录不存在（可能已被手动删除）"),
        "判据是 is_dir 而非 exists，实际: {error}"
    );
    assert!(error.contains(&as_dir));
    assert!(sessions_in_root(stores.inner(), &root).is_empty(), "零落库");
    assert!(snapshot_of(&captured).is_empty(), "零推流");
}

#[tokio::test]
async fn agent_start_with_blank_root守卫先于cwd校验() {
    let env = Env::new("cwd-guard-order");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();

    for blank in ["", "   "] {
        let missing = env
            .ws_root
            .path()
            .join("gone-wt")
            .to_string_lossy()
            .into_owned();
        let error = agent_start_with(
            app.handle().clone(),
            discarding_channel(),
            blank.to_owned(),
            "守卫序一轮".to_owned(),
            AgentPermissionMode::BypassPermissions,
            None,
            None,
            None,
            None,
            Some(missing),
        )
        .await
        .expect_err("blank root 先行 Err");

        assert!(
            error.contains("非法 root: 不得为空白（无 cwd 无从发起）"),
            "root 校验先于 cwd 校验（错误面不串味），实际: {error}"
        );
        assert!(
            !error.contains("worktree 目录不存在"),
            "cwd 校验不得抢先，实际: {error}"
        );
    }
    assert!(
        stores
            .inner()
            .for_root(&env.root_of("alpha"))
            .expect("for_root 应成功")
            .list_sessions(None, None)
            .expect("清单应成功")
            .is_empty(),
        "守卫拦截零落库"
    );
}

#[tokio::test]
async fn agent_start_with_cwd超长字符串不截断() {
    let env = Env::new("cwd-long");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let long = "a".repeat(1200);
    let long_path = env
        .ws_root
        .path()
        .join(&long)
        .to_string_lossy()
        .into_owned();
    assert!(long_path.contains(&long), "fixture 路径含 1200 字符段");

    let error = agent_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        "超长 cwd 一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        Some(long_path.clone()),
    )
    .await
    .expect_err("超长非存在路径必须 Err");

    assert!(
        error.contains(&long_path),
        "文案含完整路径（不截断、不深埋进引擎错误），实际长度: {}",
        error.len()
    );
    assert!(sessions_in_root(stores.inner(), &root).is_empty(), "零落库");
}

#[tokio::test]
async fn agent_start_with_cwd特殊字符各自err不panic() {
    let env = Env::new("cwd-special");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");

    for special in ["wt\nwith\nnewline", "wt\0null", "工作树-🚀"] {
        let error = agent_start_with(
            app.handle().clone(),
            discarding_channel(),
            root.clone(),
            "特殊 cwd 一轮".to_owned(),
            AgentPermissionMode::BypassPermissions,
            None,
            None,
            None,
            None,
            Some(special.to_owned()),
        )
        .await
        .expect_err("非目录的特殊字符串 cwd 必须 Err");
        assert!(
            error.contains("worktree 目录不存在"),
            "特殊字符 cwd {special:?} 走同一 Err 面，实际: {error}"
        );
    }
    assert!(sessions_in_root(stores.inner(), &root).is_empty(), "零落库");

    // 含 emoji 的串若为真目录则接受（UTF-8 路径不作转义改写）
    seed_fast_failing_default(stores.inner(), &root, "emoji");
    let unicode_dir = env.ws("工作树-🚀").to_string_lossy().into_owned();
    let summary = agent_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        "emoji 目录一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        Some(unicode_dir),
    )
    .await
    .expect("emoji 目录存在即接受");

    let summaries = sessions_in_root(stores.inner(), &root);
    assert_eq!(summaries.len(), 1, "会话行落 root 库");
    assert_eq!(summaries[0].row.id, summary.session_id);
}

#[tokio::test]
async fn agent_start_with_cwd等于root时与缺省等价() {
    let env = Env::new("cwd-equals-root");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    seed_fast_failing_default(stores.inner(), &root, "同根");

    let summary = agent_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        "cwd 等于 root 一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        Some(root.clone()),
    )
    .await
    .expect("cwd 等于 root（真目录）零 Err");

    let summaries = sessions_in_root(stores.inner(), &root);
    assert_eq!(summaries.len(), 1, "会话行落同一库");
    assert_eq!(summaries[0].row.id, summary.session_id);
    assert_eq!(workspace_db_count(&env), 1, "不派生第二份库");
}

#[tokio::test]
async fn agent_start_with_cwd合法而root不可寻址时for_root错误透传() {
    let env = Env::new("cwd-root-unaddressable");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let missing_root = env
        .data_dir
        .path()
        .join("absent-ws")
        .to_string_lossy()
        .into_owned();

    let error = agent_start_with(
        app.handle().clone(),
        discarding_channel(),
        missing_root,
        "root 不可寻址一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        None,
        None,
        None,
        Some(env.ws("wt").to_string_lossy().into_owned()),
    )
    .await
    .expect_err("root 不可寻址必须 Err（store 半边不以 cwd 兜底寻址）");

    assert!(
        error.contains("canonicalize") && error.contains("absent-ws"),
        "for_root 的 Err 透传不 panic，实际: {error}"
    );
    assert_eq!(
        workspace_db_count(&env),
        0,
        "cwd 合法也不为 store 半边铸库（双 root 不变量反向锚）"
    );
    assert!(
        stores
            .inner()
            .for_root(&env.root_of("alpha"))
            .expect("for_root 应成功")
            .list_sessions(None, None)
            .expect("清单应成功")
            .is_empty(),
        "零落库"
    );
}

#[tokio::test]
async fn agent_start_with_相对路径cwd按is_dir实际结果执行() {
    let env = Env::new("cwd-relative");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    seed_fast_failing_default(stores.inner(), &root, "相对路径");

    for relative in [".", ".."] {
        let before = sessions_in_root(stores.inner(), &root).len();
        let summary = agent_start_with(
            app.handle().clone(),
            discarding_channel(),
            root.clone(),
            format!("相对路径 {relative} 一轮"),
            AgentPermissionMode::BypassPermissions,
            None,
            None,
            None,
            None,
            Some(relative.to_owned()),
        )
        .await
        .unwrap_or_else(|error| panic!("相对路径 {relative} 为目录应接受，实际: {error}"));

        let summaries = sessions_in_root(stores.inner(), &root);
        assert_eq!(
            summaries.len(),
            before + 1,
            "相对 cwd 不 panic 且会话行落 root 库"
        );
        assert!(
            summaries
                .iter()
                .any(|item| item.row.id == summary.session_id),
            "新会话行在 root 库"
        );
    }
}

// ---------------------------------------------------------------------------
// list_change_chat_sessions：某 change 的 chat 会话清单（探测语义薄包装，AC-3）
// ——`source` 词常量收在命令层、`source_ref` 即 change id 原样精确匹配（流程
// 四段 `{changeId}/{phase}/{role}/{attempt}` 与 `<id>x` 前缀混淆项零命中）；
// blank root / 未知 id / 空串 → 空页信封。
// ---------------------------------------------------------------------------

/// change chat 会话行 fixture（`source = "change"`；`updated_at` 显式给定以
/// 驱动分页序，非 mock 时钟——排序键即 fixture 数值）。
fn seed_chat_session(store: &store::Store, id: &str, source_ref: Option<&str>, updated_at: i64) {
    store
        .create_session(&SessionRecord {
            id: id.to_owned(),
            engine_session_id: None,
            config_snapshot: SessionConfigSnapshot {
                engine: AgentEngineKind::Sdk,
                agent_instance_id: None,
                model: Some("m-high".to_owned()),
                permission_mode: AgentPermissionMode::BypassPermissions,
            },
            source: "change".to_owned(),
            source_ref: source_ref.map(str::to_owned),
            created_at: updated_at,
            updated_at,
        })
        .expect("落 chat 会话行 fixture");
}

/// chat 归属 fixture 底座：2 条本 change 的 chat + 1 条流程四段 + 1 条他 change。
fn seed_chat_world(store: &store::Store) {
    seed_chat_session(store, "ses-chat-1", Some(CHAT_CHANGE_ID), 1_727_000_000_001);
    seed_chat_session(store, "ses-chat-2", Some(CHAT_CHANGE_ID), 1_727_000_000_002);
    let flow_ref = format!("{CHAT_CHANGE_ID}/implement/worker/1");
    seed_sdk_session(store, "ses-flow-1", None, "change", Some(flow_ref.as_str()));
    seed_chat_session(
        store,
        "ses-other-chat",
        Some("chg-other"),
        1_727_000_000_003,
    );
}

#[test]
fn list_change_chat_sessions只命中本change的chat归属会话() {
    let env = Env::new("chat-list-hit");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_chat_world(&store);

    let page = list_change_chat_sessions(
        state.clone(),
        root.clone(),
        CHAT_CHANGE_ID.to_owned(),
        0,
        20,
    )
    .expect("清单应成功");

    let ids: Vec<&str> = page
        .sessions
        .iter()
        .map(|item| item.row.id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec!["ses-chat-2", "ses-chat-1"],
        "updated_at 降序（本 change chat 两条）"
    );
    assert_eq!(
        page.total, 2,
        "total = 过滤集全量（流程四段与他 change 零命中）"
    );

    // 调试页 `change` 筛选照常可见（读面不被本命令影响）
    let debug_page = agent_sessions(state, root, Some("change".to_owned()), None, 0, 20)
        .expect("调试页清单应成功");
    assert_eq!(debug_page.total, 4, "同 source 的会话仍全部可见");
}

#[test]
fn list_change_chat_sessions与agent_sessions同参数信封逐字段全等() {
    let env = Env::new("chat-list-equiv");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_chat_world(&store);
    // 轮行随行：chat 会话带一条已收轮（stats.turnCount 对账面）
    let turn = store
        .begin_agent_turn("ses-chat-2", 1_727_000_000_500)
        .expect("begin 轮行 fixture")
        .id;
    store
        .finish_agent_turn(
            turn,
            &AgentRunRecord {
                id: turn,
                session_id: Some("ses-chat-2".to_owned()),
                status: AgentRunStatus::Completed,
                started_at: 1_727_000_000_500,
                finished_at: Some(1_727_000_001_500),
                num_turns: Some(1),
                cost_usd: Some(0.1),
                duration_ms: Some(1_000),
                error: None,
            },
        )
        .expect("finish 轮行 fixture");

    let via_chat = list_change_chat_sessions(
        state.clone(),
        root.clone(),
        CHAT_CHANGE_ID.to_owned(),
        0,
        20,
    )
    .expect("chat 清单应成功");
    let via_debug = agent_sessions(
        state,
        root,
        Some("change".to_owned()),
        Some(CHAT_CHANGE_ID.to_owned()),
        0,
        20,
    )
    .expect("通用清单应成功");

    assert_eq!(via_chat.total, via_debug.total, "total 逐字全等");
    assert_eq!(
        via_chat.sessions, via_debug.sessions,
        "sessions 序与逐字段全等（含轮行 / stats.turnCount）"
    );
    assert_eq!(
        via_chat.sessions[0].stats.turn_count, 1,
        "轮行与统计随行（聚合面不被薄包装改写）"
    );
}

#[test]
fn list_change_chat_sessions分页信封与updated_at降序() {
    let env = Env::new("chat-list-paged");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    for (id, updated_at) in [
        ("ses-pg-1", 1_727_000_000_001_i64),
        ("ses-pg-2", 1_727_000_000_002),
        ("ses-pg-3", 1_727_000_000_003),
    ] {
        seed_chat_session(&store, id, Some(CHAT_CHANGE_ID), updated_at);
    }

    let first =
        list_change_chat_sessions(state.clone(), root.clone(), CHAT_CHANGE_ID.to_owned(), 0, 1)
            .expect("首页应成功");
    assert_eq!(first.sessions.len(), 1);
    assert_eq!(
        first.sessions[0].row.id, "ses-pg-3",
        "offset 0 取 updated_at 最大者"
    );
    assert_eq!(first.total, 3, "total 为过滤集全量（非本页长度）");

    let second =
        list_change_chat_sessions(state.clone(), root.clone(), CHAT_CHANGE_ID.to_owned(), 1, 1)
            .expect("第二页应成功");
    assert_eq!(second.sessions[0].row.id, "ses-pg-2", "offset 1 取第二条");
    assert_eq!(second.total, 3);

    // 序为 updated_at 降序；并列按 id 降序（行层排定）
    seed_chat_session(&store, "ses-tie-b", Some(CHAT_CHANGE_ID), 1_727_000_000_009);
    seed_chat_session(&store, "ses-tie-a", Some(CHAT_CHANGE_ID), 1_727_000_000_009);
    let tied = list_change_chat_sessions(state, root, CHAT_CHANGE_ID.to_owned(), 0, 2)
        .expect("并列页应成功");
    let tied_ids: Vec<&str> = tied
        .sessions
        .iter()
        .map(|item| item.row.id.as_str())
        .collect();
    assert_eq!(
        tied_ids,
        vec!["ses-tie-b", "ses-tie-a"],
        "updated_at 并列按 id 降序"
    );
}

#[test]
fn list_change_chat_sessions流程四段与前缀混淆项零误入() {
    let env = Env::new("chat-list-exact");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    for (id, reference) in [
        (
            "ses-flow-a",
            format!("{CHAT_CHANGE_ID}/implement/executor/1"),
        ),
        ("ses-flow-b", format!("{CHAT_CHANGE_ID}/test-gen/worker/2")),
        ("ses-prefix", format!("{CHAT_CHANGE_ID}x")),
    ] {
        seed_sdk_session(&store, id, None, "change", Some(reference.as_str()));
    }

    let page = list_change_chat_sessions(state, root, CHAT_CHANGE_ID.to_owned(), 0, 20)
        .expect("清单应成功");
    assert!(
        page.sessions.is_empty(),
        "精确相等而非前缀匹配（流程四段与 `<id>x` 零命中），实际: {:?}",
        page.sessions
            .iter()
            .map(|item| item.row.id.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(page.total, 0, "total 同样零命中");
}

#[test]
fn list_change_chat_sessions_blank_root空页且不寻址库() {
    let env = Env::new("chat-list-blank");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    // 真实数据在位：blank root 守卫先行（不得命中）
    let store = state
        .for_root(&env.root_of("alpha"))
        .expect("for_root 应成功");
    seed_chat_world(&store);
    let before = workspace_db_count(&env);

    for blank in ["", "   "] {
        let page = list_change_chat_sessions(
            state.clone(),
            blank.to_owned(),
            CHAT_CHANGE_ID.to_owned(),
            0,
            20,
        )
        .expect("blank root 返回空页不报错");
        assert!(page.sessions.is_empty(), "blank root {blank:?} 零会话");
        assert_eq!(page.total, 0, "blank root 空页信封 total=0");
    }
    assert_eq!(
        workspace_db_count(&env),
        before,
        "守卫先行：不寻址库、不铸新库"
    );
}

#[test]
fn list_change_chat_sessions未知change_id返回空页信封() {
    let env = Env::new("chat-list-unknown");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_chat_world(&store);

    let page = list_change_chat_sessions(state, root, "chg-never-seen".to_owned(), 0, 20)
        .expect("探测语义选择空页而非 Err");
    assert!(page.sessions.is_empty());
    assert_eq!(page.total, 0, "未知 change id → 空页信封（不 Err）");
}

#[test]
fn list_change_chat_sessions_id空串只匹配空串source_ref不当全量() {
    let env = Env::new("chat-list-empty-id");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_chat_world(&store);
    // source_ref 恰为空串的 chat 会话（空串 ≠ 传 None，只命中该条）
    seed_chat_session(&store, "ses-blank-ref", Some(""), 1_727_000_000_004);

    let page =
        list_change_chat_sessions(state, root, String::new(), 0, 20).expect("id 空串不 panic");
    let ids: Vec<&str> = page
        .sessions
        .iter()
        .map(|item| item.row.id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec!["ses-blank-ref"],
        "空串作精确 source_ref，不回落全量"
    );
    assert_eq!(page.total, 1);
}

#[test]
fn list_change_chat_sessions_id特殊与超长原样精确匹配() {
    let env = Env::new("chat-list-special-id");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    let long_id = "chg-".to_owned() + &"0".repeat(1200);
    assert!(long_id.len() > 1000, "fixture 超长 id");
    seed_chat_session(&store, "ses-emoji-ref", Some("chg-🚀"), 1_727_000_000_001);
    seed_chat_session(
        &store,
        "ses-newline-ref",
        Some("chg\nid"),
        1_727_000_000_002,
    );
    seed_chat_session(
        &store,
        "ses-long-ref",
        Some(long_id.as_str()),
        1_727_000_000_003,
    );

    for (id, expected) in [
        ("chg-🚀", "ses-emoji-ref"),
        ("chg\nid", "ses-newline-ref"),
        (long_id.as_str(), "ses-long-ref"),
    ] {
        let page = list_change_chat_sessions(state.clone(), root.clone(), id.to_owned(), 0, 20)
            .expect("特殊 / 超长 id 不 panic");
        assert_eq!(page.total, 1, "原样精确匹配命中一条");
        assert_eq!(page.sessions[0].row.id, expected);
    }

    // 零命中的特殊形态同样空页不 panic
    let miss = list_change_chat_sessions(state, root, "chg-🚀-δ".to_owned(), 0, 20)
        .expect("零命中不 panic");
    assert!(miss.sessions.is_empty());
    assert_eq!(miss.total, 0);
}

#[test]
fn list_change_chat_sessions越界offset与极值offset空页且total全量() {
    let env = Env::new("chat-list-oob");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    for index in 1..=3 {
        seed_chat_session(
            &store,
            &format!("ses-oob-{index}"),
            Some(CHAT_CHANGE_ID),
            1_727_000_000_000 + index as i64,
        );
    }

    let oob = list_change_chat_sessions(
        state.clone(),
        root.clone(),
        CHAT_CHANGE_ID.to_owned(),
        4,
        20,
    )
    .expect("越界 offset 合法空页");
    assert!(oob.sessions.is_empty(), "offset = total + 1 空页");
    assert_eq!(oob.total, 3, "越界空页仍携过滤集全量");

    let extreme = list_change_chat_sessions(
        state.clone(),
        root.clone(),
        CHAT_CHANGE_ID.to_owned(),
        u32::MAX,
        20,
    )
    .expect("offset 极值不溢出 panic");
    assert!(extreme.sessions.is_empty(), "offset = u32::MAX 空页");
    assert_eq!(extreme.total, 3, "total 恒为过滤集全量");
}

#[test]
fn list_change_chat_sessions_limit零空页与超上限截断() {
    let env = Env::new("chat-list-limit");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    // 501 条 chat 会话（超大列表边界；limit 上限由 store 侧截断）
    for index in 0..501 {
        seed_chat_session(
            &store,
            &format!("ses-big-{index:03}"),
            Some(CHAT_CHANGE_ID),
            1_727_000_000_000 + index,
        );
    }

    let zero =
        list_change_chat_sessions(state.clone(), root.clone(), CHAT_CHANGE_ID.to_owned(), 0, 0)
            .expect("limit = 0 合法空页");
    assert!(zero.sessions.is_empty(), "limit = 0 → 空页");
    assert_eq!(zero.total, 501, "limit = 0 时 total 仍全量");

    let clamped = list_change_chat_sessions(state, root, CHAT_CHANGE_ID.to_owned(), 0, u32::MAX)
        .expect("limit 极值不 panic");
    assert_eq!(
        clamped.sessions.len(),
        500,
        "limit 超 MAX_SESSION_PAGE_LIMIT 截断为 500"
    );
    assert_eq!(clamped.total, 501, "total 不受 limit 截断影响");
}

#[test]
fn list_change_chat_sessions跨root隔离() {
    let env = Env::new("chat-list-iso");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root_a = env.root_of("alpha");
    let root_b = env.root_of("beta");
    let store_a = state.for_root(&root_a).expect("for_root 应成功");
    seed_chat_world(&store_a);

    let in_a = list_change_chat_sessions(state.clone(), root_a, CHAT_CHANGE_ID.to_owned(), 0, 20)
        .expect("A 库清单应成功");
    assert_eq!(in_a.total, 2, "A 库命中本 change 的两条 chat");

    let in_b = list_change_chat_sessions(state, root_b, CHAT_CHANGE_ID.to_owned(), 0, 20)
        .expect("B 库清单应成功");
    assert!(in_b.sessions.is_empty(), "跨 root 隔离：库位 = root 寻址");
    assert_eq!(in_b.total, 0);
}

#[test]
fn list_change_chat_sessions_root不可寻址err透传不panic() {
    let env = Env::new("chat-list-root-err");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let missing = env
        .data_dir
        .path()
        .join("absent-ws")
        .to_string_lossy()
        .into_owned();

    let error = list_change_chat_sessions(state, missing.clone(), CHAT_CHANGE_ID.to_owned(), 0, 20)
        .expect_err("root 不可寻址必须 Err");
    assert!(
        error.contains("canonicalize") && error.contains("absent-ws"),
        "for_root 的 Err 透传不 panic（与三查询命令同口径），实际: {error}"
    );
}

// ---------------------------------------------------------------------------
// list_archi_chat_sessions：架构页通用会话清单（薄包装，三段同
// `list_change_chat_sessions`）——`source` 词常量收在命令层、`source_ref`
// **不过滤**（架构页会话恒 `null`，一个 workspace 一份历史），故 change chat
// （两段）与流程会话（四段）一条不混；blank root → 空页信封。
// ---------------------------------------------------------------------------

/// archi 归属会话行 fixture（`source = "archi"`；`updated_at` 显式给定以驱动分页
/// 序——排序键即 fixture 数值，非 mock 时钟）。
fn seed_archi_session(store: &store::Store, id: &str, source_ref: Option<&str>, updated_at: i64) {
    store
        .create_session(&SessionRecord {
            id: id.to_owned(),
            engine_session_id: None,
            config_snapshot: SessionConfigSnapshot {
                engine: AgentEngineKind::Sdk,
                agent_instance_id: None,
                model: Some("m-high".to_owned()),
                permission_mode: AgentPermissionMode::BypassPermissions,
            },
            source: "archi".to_owned(),
            source_ref: source_ref.map(str::to_owned),
            created_at: updated_at,
            updated_at,
        })
        .expect("落 archi 会话行 fixture");
}

/// archi 归属世界：2 条 archi + 2 条 change chat（两段）+ 1 条流程四段 + 1 条
/// debug（归属混居的判据底座）。
fn seed_archi_world(store: &store::Store) {
    seed_archi_session(store, "ses-archi-1", None, 1_727_100_000_001);
    seed_archi_session(store, "ses-archi-2", None, 1_727_100_000_002);
    seed_chat_session(store, "ses-chat-a", Some("chg-1"), 1_727_100_000_003);
    seed_chat_session(store, "ses-chat-b", Some("chg-1"), 1_727_100_000_004);
    seed_sdk_session(
        store,
        "ses-flow-archi",
        None,
        "change",
        Some("chg-1/implement/executor/1"),
    );
    seed_sdk_session(store, "ses-debug-archi", None, "debug", None);
}
#[test]
fn list_archi_chat_sessions只命中archi归属且updated_at降序() {
    let env = Env::new("archi-list-hit");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_archi_world(&store);

    let page = list_archi_chat_sessions(state.clone(), root.clone(), 0, 20).expect("清单应成功");

    let ids: Vec<&str> = page
        .sessions
        .iter()
        .map(|item| item.row.id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec!["ses-archi-2", "ses-archi-1"],
        "updated_at 降序（只两条 archi 行）"
    );
    assert_eq!(
        page.total, 2,
        "total = 过滤集全量（change chat 两条 / 流程四段 / debug 一条不混）"
    );
    for session in &page.sessions {
        assert_eq!(
            session.row.provenance.source, "archi",
            "归属词逐字（source 过滤生效）"
        );
        assert!(
            session.row.provenance.source_ref.is_none(),
            "架构页会话 source_ref 恒 null"
        );
    }
}

#[test]
fn list_archi_chat_sessions不按source_ref过滤() {
    let env = Env::new("archi-list-ref");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    // 列是自由字符串（生产恒 null）：非 null 亦在清单内（None 过滤语义）
    seed_archi_session(&store, "ses-archi-plain", None, 1_727_100_000_001);
    seed_archi_session(
        &store,
        "ses-archi-ref",
        Some("legacy-任意串"),
        1_727_100_000_002,
    );

    let page = list_archi_chat_sessions(state, root, 0, 20).expect("清单应成功");

    assert_eq!(page.total, 2, "source_ref 不过滤（两行全在清单内）");
    assert_eq!(
        page.sessions[0].row.provenance.source_ref.as_deref(),
        Some("legacy-任意串"),
        "非 null 的 source_ref 原样出线（列自由字符串，不归一）"
    );
}
#[test]
fn list_archi_chat_sessions与agent_sessions同参信封逐字段全等() {
    let env = Env::new("archi-list-equiv");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_archi_world(&store);
    // 轮行随行：一条 archi 会话带已收轮（stats.turnCount 对账面）
    let turn = store
        .begin_agent_turn("ses-archi-2", 1_727_100_000_500)
        .expect("begin 轮行 fixture")
        .id;
    store
        .finish_agent_turn(
            turn,
            &AgentRunRecord {
                id: turn,
                session_id: Some("ses-archi-2".to_owned()),
                status: AgentRunStatus::Completed,
                started_at: 1_727_100_000_500,
                finished_at: Some(1_727_100_001_500),
                num_turns: Some(1),
                cost_usd: Some(0.1),
                duration_ms: Some(1_000),
                error: None,
            },
        )
        .expect("finish 轮行 fixture");

    let via_archi =
        list_archi_chat_sessions(state.clone(), root.clone(), 0, 20).expect("archi 清单应成功");
    let via_debug =
        agent_sessions(state, root, Some("archi".to_owned()), None, 0, 20).expect("通用清单应成功");

    assert_eq!(via_archi.total, via_debug.total, "total 逐字全等");
    assert_eq!(
        via_archi.sessions, via_debug.sessions,
        "sessions 逐字段全等（薄包装零改写聚合面，含 stats.turnCount）"
    );
    assert_eq!(
        via_archi.sessions[0].stats.turn_count, 1,
        "轮行聚合面随行（turnCount 由真实轮行现算）"
    );
}
#[test]
fn list_archi_chat_sessions分页信封四形态() {
    let env = Env::new("archi-list-page");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    // 三条 updated_at 递增：ses-a < ses-b < ses-c（降序清单为 c / b / a）
    seed_archi_session(&store, "ses-a", None, 1_727_100_000_001);
    seed_archi_session(&store, "ses-b", None, 1_727_100_000_002);
    seed_archi_session(&store, "ses-c", None, 1_727_100_000_003);

    let first =
        list_archi_chat_sessions(state.clone(), root.clone(), 0, 1).expect("首屏一页应成功");
    assert_eq!(first.sessions.len(), 1, "limit = 1 圈定本页");
    assert_eq!(first.sessions[0].row.id, "ses-c", "取最大 updated_at 者");
    assert_eq!(first.total, 3, "total 恒为过滤集全量");

    let second = list_archi_chat_sessions(state.clone(), root.clone(), 1, 1).expect("第二页应成功");
    assert_eq!(second.sessions[0].row.id, "ses-b", "offset = 1 取第二条");
    assert_eq!(second.total, 3);

    let zero =
        list_archi_chat_sessions(state.clone(), root.clone(), 0, 0).expect("limit = 0 合法空页");
    assert!(zero.sessions.is_empty(), "limit = 0 → 空 sessions");
    assert_eq!(zero.total, 3, "limit = 0 时 total 仍为过滤集全量");

    let beyond = list_archi_chat_sessions(state.clone(), root.clone(), 99, 20)
        .expect("越界 offset 合法空页");
    assert!(beyond.sessions.is_empty(), "offset 超出总量 → 空 sessions");
    assert_eq!(beyond.total, 3, "越界 offset 不改变 total");

    let extreme = list_archi_chat_sessions(state.clone(), root.clone(), u32::MAX, u32::MAX)
        .expect("offset / limit 极值不溢出 panic");
    assert!(extreme.sessions.is_empty(), "offset = u32::MAX 空页");
    assert_eq!(extreme.total, 3, "total 恒为过滤集全量");
}
#[test]
fn list_archi_chat_sessions并列updated_at按id降序() {
    let env = Env::new("archi-list-tie");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    let same = 1_727_100_000_000;
    seed_archi_session(&store, "ses-archi-b", None, same);
    seed_archi_session(&store, "ses-archi-a", None, same);

    let page = list_archi_chat_sessions(state, root, 0, 20).expect("清单应成功");

    let ids: Vec<&str> = page
        .sessions
        .iter()
        .map(|item| item.row.id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec!["ses-archi-b", "ses-archi-a"],
        "同 updated_at 时按 id 降序（稳定序，行层排定）"
    );
}

#[test]
fn list_archi_chat_sessions空库返回空页ok() {
    let env = Env::new("archi-list-empty");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("beta");

    let page = list_archi_chat_sessions(state, root, 0, 20).expect("空库应 Ok");

    assert!(page.sessions.is_empty(), "空库 → 空 sessions");
    assert_eq!(page.total, 0, "空库 → total = 0");
}

#[test]
fn list_archi_chat_sessions_blank_root空页且零库寻址() {
    let env = Env::new("archi-list-blank");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let before = workspace_db_count(&env);

    for blank in ["", "   "] {
        let page = list_archi_chat_sessions(state.clone(), blank.to_owned(), 0, 20)
            .expect("blank root 返回空页不报错");
        assert!(page.sessions.is_empty(), "blank root {blank:?} → 空页");
        assert_eq!(page.total, 0, "空页信封 total = 0");
    }
    assert_eq!(
        workspace_db_count(&env),
        before,
        "blank root 守卫先于库寻址（零铸新库）"
    );
}
#[test]
fn list_archi_chat_sessions_root不可寻址err透传不panic() {
    let env = Env::new("archi-list-root-err");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let missing = env
        .data_dir
        .path()
        .join("absent-ws")
        .to_string_lossy()
        .into_owned();

    let error = list_archi_chat_sessions(state, missing, 0, 20).expect_err("root 不可寻址必须 Err");
    assert!(
        error.contains("canonicalize") && error.contains("absent-ws"),
        "for_root 的 Err 透传不 panic，实际: {error}"
    );
}

#[test]
fn list_archi_chat_sessions跨root隔离() {
    let env = Env::new("archi-list-iso");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root_a = env.root_of("alpha");
    let root_b = env.root_of("beta");
    let store_a = state.for_root(&root_a).expect("for_root 应成功");
    seed_archi_world(&store_a);

    let in_a = list_archi_chat_sessions(state.clone(), root_a, 0, 20).expect("A 库清单应成功");
    assert_eq!(in_a.total, 2, "A 库命中两条 archi 会话");

    let in_b = list_archi_chat_sessions(state, root_b, 0, 20).expect("B 库清单应成功");
    assert!(in_b.sessions.is_empty(), "跨 root 隔离：库位 = root 寻址");
    assert_eq!(in_b.total, 0, "B 库不跨库泄漏");
}

#[test]
fn archi_chat_source词面与compose同值() {
    assert_eq!(
        super::ARCHI_CHAT_SOURCE,
        "archi",
        "命令层来源受控词（与 compose::ARCHI_SOURCE / 前端 use-archi-chat 三处同值）"
    );
    assert_eq!(
        super::ARCHI_CHAT_SOURCE.trim(),
        super::ARCHI_CHAT_SOURCE,
        "字面量无前后空白（受控词精确匹配）"
    );
}

/// 正向（AC-7）：archi 归属且 `cwd = null` → 执行根回落 workspace root（不经
/// `for_root` 二次寻址、不铸第二份库），会话行落 root 库且归属逐字。
#[tokio::test]
async fn agent_start_with_archi归属cwd_null回落root且单库() {
    let env = Env::new("archi-cwd-null");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    seed_fast_failing_default(stores.inner(), &root, "架构");
    // 基线：先经 root 铸一次库再计数（此后执行根回落不得再派生文件）
    stores.inner().for_root(&root).expect("for_root 应成功");
    let before = workspace_db_count(&env);
    assert_eq!(before, 1, "基线恰一份 workspace 库");

    let summary = agent_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        "架构页一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        Some(super::ARCHI_CHAT_SOURCE.to_owned()),
        None,
        None,
        None,
    )
    .await
    .expect("cwd = null 时执行根回落 root（不需 worktree 目录）");

    assert_eq!(
        summary.status,
        ::agent::AgentRunStatus::Running,
        "提前 resolve 的 running 态轮行"
    );
    let summaries = sessions_in_root(stores.inner(), &root);
    assert_eq!(summaries.len(), 1, "会话行落 root 库");
    assert_eq!(summaries[0].row.id, summary.session_id);
    assert_eq!(
        summaries[0].row.provenance.source, "archi",
        "归属词原样落库"
    );
    assert!(
        summaries[0].row.provenance.source_ref.is_none(),
        "架构页会话 source_ref 恒 null（一个 workspace 一份历史）"
    );
    assert_eq!(
        workspace_db_count(&env),
        before,
        "执行根回落不经 for_root 二次寻址（不铸第二份库）"
    );
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`agent_answer` 薄包装四态（blank root / blank session_id /
// 未登记 Err / 命中 Ok）+ 同 turn 单次回灌的组合行
// ---------------------------------------------------------------------------

/// 从测用 app 取托管注册表 `Arc`（与 `main.rs` 的 `app.manage` 同型）。
fn ask_registry_of(app: &App<tauri::test::MockRuntime>) -> Arc<AskRegistry> {
    Arc::clone(app.state::<Arc<AskRegistry>>().inner())
}

/// blank root（异常，AC-10）：`root` 空白 → `Err`，文案携「非法 root」；注册表
/// 零触点（登记槽仍在，其后非空白 root 应答可命中）。
#[test]
fn agent_answer_blank_root_err且零触点() {
    let env = Env::new("agent-answer-blank-root");
    let app = app_with_stores(&env);
    let registry = ask_registry_of(&app);
    let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
    assert!(registry.register("core-1", tx), "预置登记");

    for root in ["", "   ", "\t\n"] {
        let error = super::agent_answer(
            app.state::<Arc<AskRegistry>>(),
            root.to_owned(),
            "core-1".to_owned(),
            "应答".to_owned(),
        )
        .expect_err("blank root 应 Err");
        assert!(error.contains("非法 root"), "文案: {error}");
    }
    assert!(
        matches!(
            rx.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Empty)
        ),
        "注册表零触点（槽未被取走）"
    );

    // 非空白 root 后应答可命中（校验不误伤正常路径）
    super::agent_answer(
        app.state::<Arc<AskRegistry>>(),
        env.root_of("ws"),
        "core-1".to_owned(),
        "正常应答".to_owned(),
    )
    .expect("正常路径受理");
    assert_eq!(rx.try_recv().expect("收到"), "正常应答");
}

/// blank session_id（异常，AC-10）：`session_id` 空白 → `Err`，文案携
/// 「非法 session_id」；注册表零触点。
#[test]
fn agent_answer_blank_session_id_err且零触点() {
    let env = Env::new("agent-answer-blank-session");
    let app = app_with_stores(&env);
    let registry = ask_registry_of(&app);
    let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
    assert!(registry.register("core-1", tx), "预置登记");

    for session_id in ["", "   ", "\n"] {
        let error = super::agent_answer(
            app.state::<Arc<AskRegistry>>(),
            env.root_of("ws"),
            session_id.to_owned(),
            "应答".to_owned(),
        )
        .expect_err("blank session_id 应 Err");
        assert!(error.contains("非法 session_id"), "文案: {error}");
    }
    assert!(
        matches!(
            rx.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Empty)
        ),
        "注册表零触点"
    );
}

/// 未登记 Err（异常，AC-10）：非空白两参但注册表无该键 → `Err` 逐字
/// 「当前无等待中的 ask」；重复调用稳定同文案（不改写表项）。
#[test]
fn agent_answer_未登记err文案逐字() {
    let env = Env::new("agent-answer-miss");
    let app = app_with_stores(&env);
    let root = env.root_of("ws");

    for _ in 0..2 {
        let error = super::agent_answer(
            app.state::<Arc<AskRegistry>>(),
            root.clone(),
            "core-未知".to_owned(),
            "应答".to_owned(),
        )
        .expect_err("未登记应 Err");
        assert_eq!(error, "当前无等待中的 ask", "miss 文案逐字");
    }
    // 空串键与空白键同为未登记（命令面不 trim 归一，但 miss 语义一致）
    for session_id in [String::new(), "   ".to_owned()] {
        // 空白在命令面被拒（校验先行），空串亦被拒——此处断言两形态均 Err
        assert!(
            super::agent_answer(
                app.state::<Arc<AskRegistry>>(),
                root.clone(),
                session_id,
                "应答".to_owned(),
            )
            .is_err(),
            "空白 / 空串 session_id 应 Err"
        );
    }
}

/// 命中 Ok（正向，AC-10 / AC-13）：登记后应答命中 → `Ok`、接收方逐字收原文；
/// 二次应答 → `Err`（单次 take 语义）。
#[test]
fn agent_answer_命中ok且二次即err() {
    let env = Env::new("agent-answer-hit");
    let app = app_with_stores(&env);
    let registry = ask_registry_of(&app);
    let root = env.root_of("ws");
    let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
    assert!(registry.register("core-1", tx));

    super::agent_answer(
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        "core-1".to_owned(),
        "选项A".to_owned(),
    )
    .expect("命中受理");
    assert_eq!(rx.try_recv().expect("收到"), "选项A", "原文逐字");

    let error = super::agent_answer(
        app.state::<Arc<AskRegistry>>(),
        root,
        "core-1".to_owned(),
        "第二次".to_owned(),
    )
    .expect_err("二次应答 Err");
    assert_eq!(error, "当前无等待中的 ask");
}

/// `session_id` 边界（边界，参数化 4 形态）：特殊字符 / 超长串与注册表键**原样
/// 比对**（不 trim、不截断），近邻键互不命中。
#[test]
fn agent_answer_session_id边界原样比对() {
    let env = Env::new("agent-answer-session-key");
    let app = app_with_stores(&env);
    let registry = ask_registry_of(&app);
    let root = env.root_of("ws");

    // 纯空白键在命令面被 blank 守卫拒绝（上一行用例覆盖），本行取「非空白但
    // 带空白」的三类形态，证命令面不 trim 归一
    let keys = [
        "a\0b🚀".to_owned(),
        "字".repeat(1200),
        " 前后空格 ".to_owned(),
    ];
    for key in &keys {
        let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
        assert!(registry.register(key, tx), "按原串登记");
        // 近邻键（多一个空格）不命中，随后原串命中
        let near = format!("{key} ");
        super::agent_answer(
            app.state::<Arc<AskRegistry>>(),
            root.clone(),
            near,
            "错键应答".to_owned(),
        )
        .expect_err("近邻键不命中");
        super::agent_answer(
            app.state::<Arc<AskRegistry>>(),
            root.clone(),
            key.clone(),
            "原键应答".to_owned(),
        )
        .expect("原串命中");
        assert_eq!(rx.try_recv().expect("收到"), "原键应答", "正文逐字");
    }
}

/// 正文边界（边界，参数化 5 形态）：`text` 逐字透传（命令面不裁量应答内容；
/// 空白 / 空串亦原样投递，提交侧拦截在活卡）。
#[test]
fn agent_answer_正文边界逐字透传() {
    let env = Env::new("agent-answer-text");
    let app = app_with_stores(&env);
    let registry = ask_registry_of(&app);
    let root = env.root_of("ws");

    let texts = [
        String::new(),
        "   ".to_owned(),
        "a\nb".to_owned(),
        "a\0b🚀".to_owned(),
        "字".repeat(1200),
    ];
    for (index, text) in texts.into_iter().enumerate() {
        let session_id = format!("core-{index}");
        let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
        assert!(registry.register(&session_id, tx));
        super::agent_answer(
            app.state::<Arc<AskRegistry>>(),
            root.clone(),
            session_id,
            text.clone(),
        )
        .expect("受理");
        assert_eq!(rx.try_recv().expect("收到"), text, "正文逐字透传");
    }
}

/// 命令登记面（正向，AC-10）：`agent_answer` 在 `all_commands!` 内（生成物
/// `bindings.ts` 的 `agentAnswer` 包装与 IPC 名 `agent_answer` 同源）；与既有
/// 命令名集合不冲突（单次登记）。
#[test]
fn agent_answer登记于全部命令表且名字唯一() {
    let bindings = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands/mod.rs"),
    )
    .expect("读取 commands/mod.rs");
    assert!(
        bindings.contains("$crate::commands::exec::agent_answer"),
        "agent_answer 登记于 all_commands!"
    );
    assert_eq!(
        bindings.matches("commands::exec::agent_answer").count(),
        1,
        "单次登记（零重复）"
    );
    // 既有 agent 命令面零扰动
    for kept in [
        "$crate::commands::exec::agent_start",
        "$crate::commands::exec::agent_stop",
        "$crate::commands::exec::agent_session_watch",
    ] {
        assert!(bindings.contains(kept), "既有命令 {kept} 仍在位");
    }
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：通用侧应答链端到端（入口 = 命令面）与 DD15 的 chat 空 port
//
// 组合根以下的铸造 / 执行体已由 `sdk/runner_test` 与 `sdk/loop_test` 的章节
// 覆盖；本节补的是**最上层调用方**这一环：命令 → 组合根 → 泵 → 执行体 →
// 应答 → 回灌 → 终态，全部经真实链路（脚本化 SSE provider 桩作模型边界）。
// ---------------------------------------------------------------------------

/// 通用侧应答链端到端（组合，AC-1 / AC-13）：`agent_start_with(source="explore")`
/// 起一轮 → 模型调 `ask_user_question` 进入阻塞 → `agent_answer` 投递 → 同 turn
/// 内回灌并收口 `completed`；会话 id 与提前 resolve 的 `summary.session_id` 同一
/// （零新会话）。
#[tokio::test]
async fn explore轮ask阻塞经agent_answer回灌并同turn收口completed() {
    let env = Env::new("ask-chain-explore");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let provider = crate::commands::ask_test_support::AskScriptedProvider::new(
        "explore",
        "选哪个重试策略？",
        &["指数退避", "固定间隔"],
    );
    let provider_id = seed_provider(
        stores.inner(),
        "ask 链供应",
        "sk-test",
        &provider.base_url,
        "m-high",
    );
    seed_sdk_default(stores.inner(), &root, "ask 链实例", provider_id);

    let (channel, captured) = capturing_channel();
    let summary = agent_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        "explore 应答一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        Some("explore".to_owned()),
        None,
        None,
        None,
    )
    .await
    .expect("受理");

    crate::commands::ask_test_support::answer_until_registered(
        &app,
        &root,
        &summary.session_id,
        "指数退避",
    )
    .await;

    let terminal = wait_for_record(&captured).await;
    assert_eq!(
        terminal["record"]["status"],
        serde_json::json!("completed"),
        "同 turn 续跑收口（不是 failed / stopped）"
    );
    assert_eq!(
        terminal["record"]["sessionId"],
        serde_json::json!(summary.session_id.clone()),
        "零新会话（session_id 与提前 resolve 的轮行同值）"
    );

    let transcript = agent_session_transcript(
        app.state::<WorkspaceStores>(),
        root.clone(),
        summary.session_id.clone(),
    )
    .expect("转录查询应成功");
    // 该 tool_use 的配对 tool_result 为应答信封（is_error = false）
    let (paired, paired_error) =
        crate::commands::ask_test_support::tool_result_in(&transcript, "tu_cmd_ask")
            .expect("该调用有配对结果");
    assert!(!paired_error, "应答结果非错误面");
    let parsed: serde_json::Value = serde_json::from_str(&paired)
        .unwrap_or_else(|error| panic!("非 JSON 信封: {paired}（{error}）"));
    assert_eq!(
        parsed["status"],
        serde_json::json!("answered"),
        "信封 status"
    );
    assert_eq!(
        parsed["answers"]["q"].as_str(),
        Some("指数退避"),
        "应答原文进信封（同 turn 续跑）"
    );
    // 二次应答必 Err（注册表已被 take）
    let error = super::agent_answer(
        app.state::<Arc<AskRegistry>>(),
        root,
        summary.session_id.clone(),
        "第二次".to_owned(),
    )
    .expect_err("二次应答 Err");
    assert_eq!(error, "当前无等待中的 ask");
}

/// change-chat 的 `Flow` 档可 ask（组合，AC-13 / DD15）：`source="change"` +
/// `source_ref = <change id>`（无 run 形态）→ 装配层置 `ask=Some(Flow)`，
/// `ChatAskPort` 空实现使该轮 `ask_user_question` **不返回 is_error**（若 port 缺席
/// 则必为「ask 编排状态面未装配」），应答经 `agent_answer` 回灌成功。
#[tokio::test]
async fn change_chat轮ask经chat空port不误判且可应答() {
    let env = Env::new("ask-chain-chat");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let provider = crate::commands::ask_test_support::AskScriptedProvider::new(
        "chat",
        "采用哪个方案？",
        &["A", "B"],
    );
    let provider_id = seed_provider(
        stores.inner(),
        "chat 空 port 供应",
        "sk-test",
        &provider.base_url,
        "m-high",
    );
    seed_sdk_default(stores.inner(), &root, "chat 空 port 实例", provider_id);

    let (channel, captured) = capturing_channel();
    let summary = agent_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        "chat 应答一轮".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        Some("change".to_owned()),
        Some(CHAT_CHANGE_ID.to_owned()),
        None,
        None,
    )
    .await
    .expect("受理");

    crate::commands::ask_test_support::answer_until_registered(
        &app,
        &root,
        &summary.session_id,
        "B",
    )
    .await;
    let terminal = wait_for_record(&captured).await;
    assert_eq!(
        terminal["record"]["status"],
        serde_json::json!("completed"),
        "应答回灌后续跑收口"
    );

    let transcript = agent_session_transcript(
        app.state::<WorkspaceStores>(),
        root,
        summary.session_id.clone(),
    )
    .expect("转录查询应成功");
    let (paired, paired_error) =
        crate::commands::ask_test_support::tool_result_in(&transcript, "tu_cmd_ask")
            .expect("该调用有配对结果");
    assert!(
        !paired_error,
        "ChatAskPort 使 Flow 档不落「编排状态面未装配」防御臂（is_error = false）"
    );
    let parsed: serde_json::Value = serde_json::from_str(&paired)
        .unwrap_or_else(|error| panic!("非 JSON 信封: {paired}（{error}）"));
    assert_eq!(parsed["answers"]["q"].as_str(), Some("B"), "应答原文进信封");
}

/// 注册表未托管时的显式失败（异常，AC-10 的装配契约）：mock app 未
/// `manage(AskRegistry)` → 发起路径在 `State` 取用处即失败（与既有
/// `SessionStreamRegistry` / `StopRegistry` 的同型托管契约），且**会话表零新增**
/// （不产生半截会话行）。
///
/// 判据面：`agent_start_with` 的注册表取用先于 `begin_turn`（同步段），故失败
/// 发生时尚未落任何会话 / 轮行；panic 以 `catch_unwind` 收敛在本用例内。
#[test]
fn ask注册表未托管时发起即失败且零落库() {
    let env = Env::new("ask-unmanaged");
    let app = tauri::test::mock_app();
    let stores = WorkspaceStores::open(env.data_dir.path()).expect("打开测试全局库失败");
    app.manage(stores);
    app.manage(Arc::new(StopRegistry::new()));
    app.manage(Arc::new(SessionStreamRegistry::new()));
    // 刻意不 manage `Arc<AskRegistry>`
    let root = env.root_of("alpha");
    let provider = seed_provider(
        app.state::<WorkspaceStores>().inner(),
        "未托管供应",
        "sk-test",
        "http://bad host/v1",
        "m-high",
    );
    seed_sdk_default(
        app.state::<WorkspaceStores>().inner(),
        &root,
        "未托管实例",
        provider,
    );

    let handle = app.handle().clone();
    let root_for_call = root.clone();
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("建测试运行时");
        runtime.block_on(async move {
            agent_start_with(
                handle,
                discarding_channel(),
                root_for_call,
                "未托管一轮".to_owned(),
                AgentPermissionMode::BypassPermissions,
                None,
                None,
                None,
                None,
                None,
            )
            .await
        })
    }))
    .is_err();
    assert!(failed, "未托管注册表 → 发起路径显式失败（State 取用失败）");

    let summaries = sessions_in_root(app.state::<WorkspaceStores>().inner(), &root);
    assert!(summaries.is_empty(), "零落库（无半截会话行）");
    let store = app
        .state::<WorkspaceStores>()
        .inner()
        .for_root(&root)
        .expect("for_root 应成功");
    assert!(
        store
            .list_session_events("ses-any")
            .expect("转录查询")
            .is_empty(),
        "零转录行"
    );
}

// ---------------------------------------------------------------------------
// steer-running-agent-step：`agent_steer` 四段薄包装（blank 三参校验 → ask 槽
// 判据 → 注册表投递 → ack 等待）+ 六条不可送达文案 + 零副作用组合行
//
// 命令体零编排：不新开会话 / 轮、零状态机操作、零广播、零排队。三条不可送达
// 文案各自独立（成因可辨），blank 三臂各携字段名。
// ---------------------------------------------------------------------------

/// 从测用 app 取托管 steer 注册表 `Arc`（与 `main.rs` 的 `app.manage` 同型）。
fn steer_registry_of(app: &App<tauri::test::MockRuntime>) -> Arc<SteerRegistry> {
    Arc::clone(app.state::<Arc<SteerRegistry>>().inner())
}

/// 命中（正向，AC-8）：预置登记 → 同任务 `tokio::join!` 驱动命令与接收端（收到
/// 消息即 ack）→ 命令返 `Ok(())`、接收端正文逐字。
#[tokio::test]
async fn agent_steer_命中ok且正文逐字() {
    let env = Env::new("agent-steer-hit");
    let app = app_with_stores(&env);
    let steers = steer_registry_of(&app);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-1", tx);

    let command = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        env.root_of("ws"),
        "core-1".to_owned(),
        "先跑 lint".to_owned(),
    );
    let receiver = async move {
        let delivered = rx.recv().await.expect("接收端收到该条");
        let text = delivered.text.clone();
        delivered.ack.send(()).expect("ack 回投");
        text
    };
    let (result, text) = tokio::join!(command, receiver);

    result.expect("命中受理");
    assert_eq!(text, "先跑 lint", "正文逐字（命令体零加工）");
}

/// blank root（异常，参数化 3 形态）：三形态空白 → `Err` 携「非法 root」；注册
/// 表零触点（其后合法 root 仍可命中）。
#[tokio::test]
async fn agent_steer_blank_root_err且零触点() {
    let env = Env::new("agent-steer-blank-root");
    let app = app_with_stores(&env);
    let steers = steer_registry_of(&app);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-1", tx);

    for root in ["", "   ", "\t\n"] {
        let error = super::agent_steer(
            app.state::<Arc<SteerRegistry>>(),
            app.state::<Arc<AskRegistry>>(),
            root.to_owned(),
            "core-1".to_owned(),
            "补充说明".to_owned(),
        )
        .await
        .expect_err("blank root 应 Err");
        assert!(error.contains("非法 root"), "文案携字段名，实际: {error}");
    }
    assert!(
        matches!(
            rx.try_recv(),
            Err(tokio::sync::mpsc::error::TryRecvError::Empty)
        ),
        "注册表零触点（零投递）"
    );

    // 校验不误伤正常路径：合法 root 仍可命中
    let command = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        env.root_of("ws"),
        "core-1".to_owned(),
        "合法 path".to_owned(),
    );
    let receiver = async move {
        let delivered = rx.recv().await.expect("合法 root 命中");
        delivered.ack.send(()).expect("ack 回投");
    };
    let (result, ()) = tokio::join!(command, receiver);
    result.expect("合法 root 受理");
}

/// blank session_id（异常，参数化 2 形态）：`Err` 携「非法 session_id」；注册表
/// 零触点。
#[tokio::test]
async fn agent_steer_blank_session_id_err且零触点() {
    let env = Env::new("agent-steer-blank-session");
    let app = app_with_stores(&env);
    let steers = steer_registry_of(&app);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-1", tx);
    let root = env.root_of("ws");

    for session_id in ["", "   "] {
        let error = super::agent_steer(
            app.state::<Arc<SteerRegistry>>(),
            app.state::<Arc<AskRegistry>>(),
            root.clone(),
            session_id.to_owned(),
            "补充说明".to_owned(),
        )
        .await
        .expect_err("blank session_id 应 Err");
        assert!(
            error.contains("非法 session_id"),
            "文案携字段名，实际: {error}"
        );
    }
    assert!(
        matches!(
            rx.try_recv(),
            Err(tokio::sync::mpsc::error::TryRecvError::Empty)
        ),
        "注册表零触点"
    );
}

/// blank text（异常，参数化 3 形态，DD9）：`Err` 携「非法 text」；该文本不入通道
/// （接收端 `Empty`）——空串进史等于给模型塞一条空消息，故命令面拒。
#[tokio::test]
async fn agent_steer_blank_text_err且不入通道() {
    let env = Env::new("agent-steer-blank-text");
    let app = app_with_stores(&env);
    let steers = steer_registry_of(&app);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-1", tx);
    let root = env.root_of("ws");

    for text in ["", "   ", "\n"] {
        let error = super::agent_steer(
            app.state::<Arc<SteerRegistry>>(),
            app.state::<Arc<AskRegistry>>(),
            root.clone(),
            "core-1".to_owned(),
            text.to_owned(),
        )
        .await
        .expect_err("blank text 应 Err");
        assert!(error.contains("非法 text"), "文案携字段名，实际: {error}");
    }
    assert!(
        matches!(
            rx.try_recv(),
            Err(tokio::sync::mpsc::error::TryRecvError::Empty)
        ),
        "该文本不入通道"
    );
}

/// 校验次序（异常，组合迭代 3 组合）：三参同时 blank → 报 root 臂；root 合法 +
/// 后两参 blank → 报 session_id 臂（先于 text）。
#[tokio::test]
async fn agent_steer_校验次序_root先于session_id先于text() {
    let env = Env::new("agent-steer-order");
    let app = app_with_stores(&env);
    let root = env.root_of("ws");

    let all_blank = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        "   ".to_owned(),
        String::new(),
        "\n".to_owned(),
    )
    .await
    .expect_err("三参全 blank 应 Err");
    assert!(all_blank.contains("非法 root"), "root 臂先行: {all_blank}");

    let session_before_text = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        "   ".to_owned(),
        String::new(),
    )
    .await
    .expect_err("后两参 blank 应 Err");
    assert!(
        session_before_text.contains("非法 session_id"),
        "session_id 臂先于 text: {session_before_text}"
    );

    let text_arm = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root,
        "core-1".to_owned(),
        "  ".to_owned(),
    )
    .await
    .expect_err("仅 text blank 应 Err");
    assert!(text_arm.contains("非法 text"), "text 臂: {text_arm}");
}

/// ask 优先（异常，AC-4）：同键 ask 槽在场 + steer 已登记 → `Err`「等待应答中，
/// 补充说明不可送达」；steer 通道零项，应答后仍 `Empty`（不补投、无排队）。
#[tokio::test]
async fn agent_steer_ask优先且应答后不补投() {
    let env = Env::new("agent-steer-ask");
    let app = app_with_stores(&env);
    let steers = steer_registry_of(&app);
    let asks = ask_registry_of(&app);
    let (steer_tx, mut steer_rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-1", steer_tx);
    let (ask_tx, mut ask_rx) = tokio::sync::oneshot::channel::<String>();
    assert!(asks.register("core-1", ask_tx), "ask 阻塞窗口形态");

    let error = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        env.root_of("ws"),
        "core-1".to_owned(),
        "阻塞期补充说明".to_owned(),
    )
    .await
    .expect_err("ask 阻塞期应 Err");
    assert_eq!(error, "等待应答中，补充说明不可送达");
    assert!(
        matches!(
            steer_rx.try_recv(),
            Err(tokio::sync::mpsc::error::TryRecvError::Empty)
        ),
        "判据先于投递（该文本不入通道）"
    );

    asks.answer("core-1", "选项A".to_owned()).expect("应答受理");
    assert_eq!(ask_rx.try_recv().expect("ask 收到"), "选项A");
    assert!(
        matches!(
            steer_rx.try_recv(),
            Err(tokio::sync::mpsc::error::TryRecvError::Empty)
        ),
        "应答后不补投、无排队"
    );
}

/// miss / 已收口（异常，参数化 2 形态）：从未登记键与 `remove` 后 → `Err`「会话
/// 已收口，补充说明不可送达」，与 `send` 失败臂文案逐字相同。
#[tokio::test]
async fn agent_steer_miss与send失败同文案() {
    let env = Env::new("agent-steer-miss");
    let app = app_with_stores(&env);
    let steers = steer_registry_of(&app);
    let root = env.root_of("ws");

    // 形态①：从未登记
    let never = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        "core-从未".to_owned(),
        "补充说明".to_owned(),
    )
    .await
    .expect_err("未登记应 Err");
    assert_eq!(never, "会话已收口，补充说明不可送达");

    // 形态②：登记后除名（轮已收口）
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-1", tx);
    steers.remove("core-1");
    let removed = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        "core-1".to_owned(),
        "补充说明".to_owned(),
    )
    .await
    .expect_err("除名后应 Err");
    assert_eq!(removed, never, "两成因同一文案");

    // 形态③：接收入端已 drop（send 失败臂）
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-2", tx);
    drop(rx);
    let send_failed = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root,
        "core-2".to_owned(),
        "补充说明".to_owned(),
    )
    .await
    .expect_err("send 失败应 Err");
    assert_eq!(send_failed, never, "send 失败与 miss 同臂");
}

/// ack 竞态诚实（异常，AC-5）：投递成功后接收侧 drop 该消息（不回 ack）→ 命令
/// 返 `Err`「未送达（会话在补充说明生效前结束）」；用例内零计时器。
#[tokio::test]
async fn agent_steer_ack竞态返未送达err() {
    let env = Env::new("agent-steer-ack-race");
    let app = app_with_stores(&env);
    let steers = steer_registry_of(&app);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-1", tx);

    let command = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        env.root_of("ws"),
        "core-1".to_owned(),
        "轮在生效前结束".to_owned(),
    );
    let receiver = async move {
        let delivered = rx.recv().await.expect("投递成功");
        drop(delivered); // 不回 ack：等价「会话在补充说明生效前结束」
    };
    let (result, ()) = tokio::join!(command, receiver);

    assert_eq!(
        result.expect_err("ack 未回 → Err"),
        "未送达（会话在补充说明生效前结束）"
    );
}

/// 六文案可辨（异常，参数化 6 形态对拍）：三态 + 三 blank 的错误串两两不等，且
/// 各含成因关键词。
#[tokio::test]
async fn agent_steer_六文案两两不等且各含成因() {
    let env = Env::new("agent-steer-copywriting");
    let app = app_with_stores(&env);
    let steers = steer_registry_of(&app);
    let asks = ask_registry_of(&app);
    let root = env.root_of("ws");

    // ① blank root
    let blank_root = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        String::new(),
        "core-1".to_owned(),
        "正文".to_owned(),
    )
    .await
    .expect_err("blank root");
    // ② blank session_id
    let blank_session = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        String::new(),
        "正文".to_owned(),
    )
    .await
    .expect_err("blank session_id");
    // ③ blank text
    let blank_text = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        "core-1".to_owned(),
        String::new(),
    )
    .await
    .expect_err("blank text");
    // ④ ask 阻塞
    let (ask_tx, _ask_rx) = tokio::sync::oneshot::channel::<String>();
    asks.register("core-ask", ask_tx);
    let waiting = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        "core-ask".to_owned(),
        "正文".to_owned(),
    )
    .await
    .expect_err("ask 阻塞");
    // ⑤ 会话已收口
    let closed = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        "core-never".to_owned(),
        "正文".to_owned(),
    )
    .await
    .expect_err("miss");
    // ⑥ ack 竞态
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-race", tx);
    let command = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root,
        "core-race".to_owned(),
        "正文".to_owned(),
    );
    let receiver = async move {
        let delivered = rx.recv().await.expect("投递成功");
        drop(delivered);
    };
    let (undelivered, ()) = tokio::join!(command, receiver);
    let undelivered = undelivered.expect_err("ack 未回");

    let all = [
        ("blank root", blank_root, "非法 root"),
        ("blank session_id", blank_session, "非法 session_id"),
        ("blank text", blank_text, "非法 text"),
        ("ask 阻塞", waiting, "等待应答中"),
        ("会话已收口", closed, "已收口"),
        ("ack 竞态", undelivered, "未送达"),
    ];
    for (label, error, keyword) in &all {
        assert!(
            error.contains(keyword),
            "{label} 文案须含成因关键词 {keyword}，实际: {error}"
        );
    }
    for left in 0..all.len() {
        for right in (left + 1)..all.len() {
            assert_ne!(
                all[left].1, all[right].1,
                "{} 与 {} 文案不应归一",
                all[left].0, all[right].0
            );
        }
    }
}

/// 零副作用（异常，组合迭代 2 路径 × 库面观测）：命中与三态失败均不落库（会话
/// 行计数不变），命令体零 agent_start / agent_stop / 零广播。
#[tokio::test]
async fn agent_steer_零副作用_库面无新增行() {
    let env = Env::new("agent-steer-no-side-effect");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let steers = steer_registry_of(&app);
    let root = env.root_of("ws");
    let before = sessions_in_root(stores.inner(), &root).len();

    // 路径①：命中
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-1", tx);
    let command = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        "core-1".to_owned(),
        "补充说明".to_owned(),
    );
    let receiver = async move {
        let delivered = rx.recv().await.expect("投递成功");
        delivered.ack.send(()).expect("ack 回投");
    };
    let (result, ()) = tokio::join!(command, receiver);
    result.expect("命中受理");

    // 路径②：三态失败
    for (session_id, text) in [
        ("core-未登记".to_owned(), "补充说明".to_owned()),
        ("core-1".to_owned(), String::new()),
        (String::new(), "补充说明".to_owned()),
    ] {
        let _ = super::agent_steer(
            app.state::<Arc<SteerRegistry>>(),
            app.state::<Arc<AskRegistry>>(),
            root.clone(),
            session_id,
            text,
        )
        .await
        .expect_err("失败路径");
    }

    assert_eq!(
        sessions_in_root(stores.inner(), &root).len(),
        before,
        "库面无新会话行 / 新轮行"
    );
}

/// 命中与失败都不触引擎（组合行，2 路径）：无 provider 配置 / 零网络即可完成
/// ——命令体是四段薄包装（不构造组合根、不开轮）。
#[tokio::test]
async fn agent_steer_两路径均零provider依赖() {
    let env = Env::new("agent-steer-no-engine");
    // 刻意不落任何 provider / 实例 fixture（库为空）
    let app = app_with_stores(&env);
    let steers = steer_registry_of(&app);
    let root = env.root_of("ws");

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-1", tx);
    let command = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        "core-1".to_owned(),
        "零引擎依赖".to_owned(),
    );
    let receiver = async move {
        let delivered = rx.recv().await.expect("投递成功");
        delivered.ack.send(()).expect("ack 回投");
    };
    let (hit, ()) = tokio::join!(command, receiver);
    hit.expect("命中路径零 provider 依赖");

    let failure = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root,
        "core-未登记".to_owned(),
        "零引擎依赖".to_owned(),
    )
    .await
    .expect_err("失败路径");
    assert_eq!(failure, "会话已收口，补充说明不可送达");
}

/// 多会话隔离（边界，组合迭代 2 会话 × 2 序）：对 A 投递只落 A 的接收端，B 仍
/// `Empty`；随后对 B 投递落 B。
#[tokio::test]
async fn agent_steer_多会话隔离() {
    let env = Env::new("agent-steer-isolation");
    let app = app_with_stores(&env);
    let steers = steer_registry_of(&app);
    let (tx_a, mut rx_a) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    let (tx_b, mut rx_b) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
    steers.register("core-a", tx_a);
    steers.register("core-b", tx_b);
    let root = env.root_of("ws");

    let command = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        "core-a".to_owned(),
        "给 A".to_owned(),
    );
    let receiver = async move {
        let delivered = rx_a.recv().await.expect("A 收到");
        assert_eq!(delivered.text, "给 A");
        delivered.ack.send(()).expect("ack 回投");
    };
    let (result, ()) = tokio::join!(command, receiver);
    result.expect("A 投递成功");
    assert!(
        matches!(
            rx_b.try_recv(),
            Err(tokio::sync::mpsc::error::TryRecvError::Empty)
        ),
        "B 未被误投"
    );

    let command = super::agent_steer(
        app.state::<Arc<SteerRegistry>>(),
        app.state::<Arc<AskRegistry>>(),
        root,
        "core-b".to_owned(),
        "给 B".to_owned(),
    );
    let receiver = async move {
        let delivered = rx_b.recv().await.expect("B 收到");
        assert_eq!(delivered.text, "给 B");
        delivered.ack.send(()).expect("ack 回投");
    };
    let (result, ()) = tokio::join!(command, receiver);
    result.expect("B 投递成功");
}

/// 正文零加工（边界，参数化 3 形态）：仅 blank 被拒；换行 / NUL 与 emoji / 超长
/// 逐字透传（命令体不 trim、不截断）。
#[tokio::test]
async fn agent_steer_正文零加工() {
    let env = Env::new("agent-steer-text");
    let app = app_with_stores(&env);
    let steers = steer_registry_of(&app);
    let root = env.root_of("ws");
    let texts = ["a\nb".to_owned(), "a\0b🚀".to_owned(), "字".repeat(1200)];

    for (index, text) in texts.iter().enumerate() {
        let session_id = format!("core-{index}");
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SteerMessage>();
        steers.register(&session_id, tx);
        let expected = text.clone();
        let command = super::agent_steer(
            app.state::<Arc<SteerRegistry>>(),
            app.state::<Arc<AskRegistry>>(),
            root.clone(),
            session_id,
            text.clone(),
        );
        let receiver = async move {
            let delivered = rx.recv().await.expect("投递成功");
            assert_eq!(delivered.text, expected, "正文逐字透传");
            delivered.ack.send(()).expect("ack 回投");
        };
        let (result, ()) = tokio::join!(command, receiver);
        result.expect("非空白正文受理");
    }
}

/// 装配面锚定（边界）：`app_with_stores` 的 `manage(Arc::new(SteerRegistry))` 与
/// `main.rs` 同址同型（缺托管即取 `State` panic，本文件全部用例即红）；命令登记
/// 面（`all_commands!`）由 `src/bindings/mod_test.rs` 徽准。
#[test]
fn agent_steer_注册表托管与main同型() {
    let env = Env::new("agent-steer-managed");
    let app = app_with_stores(&env);
    let managed = steer_registry_of(&app);
    managed.register(
        "core-1",
        tokio::sync::mpsc::unbounded_channel::<SteerMessage>().0,
    );
    assert!(!ask_registry_of(&app).is_pending("core-1"), "ask 表独立");
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs"),
    )
    .expect("读取 main.rs");
    assert!(
        source.contains("app.manage(Arc::new(SteerRegistry::default()))"),
        "生产托管与测试托管同址同型"
    );
}

// ---------------------------------------------------------------------------
// agent_queue_prompt：运行中排队入队 + 软停止（流程步抽屉 composer 用）
// ---------------------------------------------------------------------------

fn queue_of(app: &App<tauri::test::MockRuntime>) -> Arc<PromptQueue> {
    Arc::clone(app.state::<Arc<PromptQueue>>().inner())
}

#[test]
fn agent_queue_prompt入队并置位软停止() {
    let env = Env::new("queue-hit");
    let app = app_with_stores(&env);
    let queue = queue_of(&app);
    let registry = app.state::<Arc<StopRegistry>>();
    let handle = ::agent::RunHandle::default();
    registry.register("ses-q", handle.clone());
    queue.activate("ses-q");

    super::agent_queue_prompt(
        app.state::<Arc<PromptQueue>>(),
        registry.clone(),
        env.root_of("alpha"),
        "ses-q".to_owned(),
        "排队消息".to_owned(),
    )
    .expect("入队返回 Ok");

    assert_eq!(queue.next_or_close("ses-q").as_deref(), Some("排队消息"));
    assert!(handle.soft_stop_requested(), "软停止已置位");
    assert!(!handle.stop_requested(), "不置位硬停止");
}

#[test]
fn agent_queue_prompt未激活会话err且空白三参err() {
    let env = Env::new("queue-err");
    let app = app_with_stores(&env);
    let registry = app.state::<Arc<StopRegistry>>();

    let err = super::agent_queue_prompt(
        app.state::<Arc<PromptQueue>>(),
        registry.clone(),
        env.root_of("alpha"),
        "ses-404".to_owned(),
        "排队消息".to_owned(),
    )
    .expect_err("未激活会话入队 Err");
    assert!(err.contains("未在运行"), "Err 文案可辨，实际: {err}");

    for (root, session_id, text, field) in [
        ("  ".to_owned(), "ses-1".to_owned(), "x".to_owned(), "root"),
        (
            env.root_of("alpha"),
            " ".to_owned(),
            "x".to_owned(),
            "session_id",
        ),
        (
            env.root_of("alpha"),
            "ses-1".to_owned(),
            " ".to_owned(),
            "text",
        ),
    ] {
        let err = super::agent_queue_prompt(
            app.state::<Arc<PromptQueue>>(),
            registry.clone(),
            root,
            session_id,
            text,
        )
        .expect_err("blank 参数 Err");
        assert!(err.contains(field), "Err 携字段名 {field}，实际: {err}");
    }
}

#[test]
fn agent_queue_prompt_注册表托管与main同型() {
    let env = Env::new("queue-managed");
    let app = app_with_stores(&env);
    let queue = queue_of(&app);
    queue.activate("core-1");
    assert!(
        queue.enqueue("core-1", "x".to_owned()).is_ok(),
        "托管表可用"
    );
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs"),
    )
    .expect("读取 main.rs");
    assert!(
        source.contains("app.manage(Arc::new(PromptQueue::new()))"),
        "生产托管与测试托管同址同型"
    );
}

// ---------------------------------------------------------------------------
// store 标定 × 命令面（session-midturn-history-overwrite AC-4 / AC-11）：
// `calibrate_interrupted_agent_turns` → `session_detail` / `agent_sessions` /
// `agent_answer` / `agent_stop` 的组合行（命令面零新增 `interrupted` 分支）
// ---------------------------------------------------------------------------

/// 标定记因定式（与 store.rs 同文，逐字断言用）。
const TURN_CALIBRATION_REASON: &str = "重启标定：桌面进程中断，会话轮客观已终止";

/// seed 一条未收口轮（`running`）+ 含未配对 `toolUse` 的密封转录（中断轮停在
/// 工具停等态的实况形态），返回轮 id。
fn seed_running_turn_with_unpaired_tool(store: &store::Store, id: &str) -> i64 {
    seed_sdk_session(store, id, None, "debug", None);
    let turn = store
        .begin_agent_turn(id, 1727000000000)
        .expect("begin 轮行 fixture")
        .id;
    store
        .append_session_events(
            id,
            &[stamped(
                0,
                AgentEventKind::Message {
                    role: AgentMessageRole::Assistant,
                    blocks: vec![::agent::AgentBlock::ToolUse {
                        id: "tool-unpaired".to_owned(),
                        name: "bash".to_owned(),
                        input: serde_json::json!({ "command": "cargo test" }),
                    }],
                    parent_tool_use_id: None,
                },
            )],
        )
        .expect("落转录 fixture");
    turn
}

/// 标定后单查直返 `interrupted` 轮行（正向，AC-4 命令面投影）：状态 / 标定时刻 /
/// 记因逐字，出线键恒 `row` / `stats` / `turns` 三件（无顶层 `status`）。
#[test]
fn session_detail标定后直返interrupted轮行且出线键仍三件() {
    let env = Env::new("detail-interrupted");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    let turn = seed_running_turn_with_unpaired_tool(&store, "ses-int");

    let calibrated = store
        .calibrate_interrupted_agent_turns(9000)
        .expect("标定应成功");
    assert_eq!(calibrated, vec![turn], "标定命中该残留轮");

    let found = session_detail(state, root, "ses-int".to_owned())
        .expect("单查应成功")
        .expect("Some 包裹（会话在场）");
    assert_eq!(found.turns.len(), 1, "行与转录分离（转录不产轮行）");
    let row = &found.turns[0];
    assert_eq!(row.status, AgentRunStatus::Interrupted, "直返 interrupted");
    assert_eq!(row.finished_at, Some(9000), "finishedAt = 标定时刻");
    assert_eq!(row.error.as_deref(), Some(TURN_CALIBRATION_REASON));
    assert_eq!(row.started_at, 1727000000000, "轮起点不重写");

    let value = serde_json::to_value(&found).expect("出线序列化应成功");
    assert!(
        value.get("status").is_none(),
        "无顶层状态字段（三件套形状零改动），实际: {value}"
    );
    for key in ["row", "stats", "turns"] {
        assert!(value.get(key).is_some(), "出线键 {key} 恒在");
    }
    assert_eq!(
        value["turns"][0]["status"],
        serde_json::json!("interrupted")
    );
}

/// 清单面与单查面同口径（正向）：标定后 `agent_sessions` 与 `session_detail`
/// 对同一会话逐字段全等，末轮状态同为 `interrupted`。
#[test]
fn 标定后清单面与单查面对同一会话逐字段全等() {
    let env = Env::new("detail-interrupted-consistency");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_running_turn_with_unpaired_tool(&store, "ses-consistency");
    store
        .calibrate_interrupted_agent_turns(9000)
        .expect("标定应成功");

    let detailed = session_detail(state.clone(), root.clone(), "ses-consistency".to_owned())
        .expect("单查应成功")
        .expect("Some 包裹");
    let listed = agent_sessions(state, root, None, None, 0, 20)
        .expect("清单应成功")
        .sessions;
    assert_eq!(listed.len(), 1);
    assert_eq!(detailed, listed[0], "两读面聚合形状单一来源");
    assert_eq!(
        listed[0].turns.last().expect("末轮在场").status,
        AgentRunStatus::Interrupted,
        "末轮状态同为 interrupted"
    );
}

/// 应答 / 停止两命令并列表述（异常，AC-11）：标定后的会话 `agent_answer` 走既有
/// miss 臂逐字 `Err`（零新分支、注册表零触点），`agent_stop` miss 仍幂等 `Ok`。
#[test]
fn 标定后agent_answer走既有miss臂且agent_stop仍幂等ok() {
    let env = Env::new("calibrated-answer-stop");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_running_turn_with_unpaired_tool(&store, "ses-answer");
    store
        .calibrate_interrupted_agent_turns(9000)
        .expect("标定应成功");

    let error = super::agent_answer(
        app.state::<Arc<AskRegistry>>(),
        root.clone(),
        "ses-answer".to_owned(),
        "应答".to_owned(),
    )
    .expect_err("标定后无等待中的 ask");
    assert_eq!(error, "当前无等待中的 ask", "既有 miss 文案逐字");
    assert!(
        !ask_registry_of(&app).is_pending("ses-answer"),
        "注册表零触点（不因 interrupted 新增表项）"
    );

    super::agent_stop(
        app.state::<Arc<StopRegistry>>(),
        root,
        "ses-answer".to_owned(),
    )
    .expect("stop miss 仍幂等 Ok");
}

/// 未标定的残留轮（边界）：`session_detail` 仍返 `Running`（`interrupted` 只有
/// 标定一个写入点），`agent_answer` 同样 miss `Err`——命令面零新增分支。
#[test]
fn 未标定残留轮仍呈running且应答同miss() {
    let env = Env::new("detail-uncalibrated");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_running_turn_with_unpaired_tool(&store, "ses-uncal");

    let found = session_detail(state, root.clone(), "ses-uncal".to_owned())
        .expect("单查应成功")
        .expect("Some 包裹");
    assert_eq!(
        found.turns[0].status,
        AgentRunStatus::Running,
        "未标定不自行推断中断"
    );

    let error = super::agent_answer(
        app.state::<Arc<AskRegistry>>(),
        root,
        "ses-uncal".to_owned(),
        "应答".to_owned(),
    )
    .expect_err("未登记 ask 仍 miss");
    assert_eq!(error, "当前无等待中的 ask");
}

/// 多轮混排（边界）：`completed` 轮 + 标定的 `interrupted` 轮 → `turns` 按发起
/// 顺序、状态逐值（既有轮零改写），`stats.turnCount` 不受标定影响。
#[test]
fn session_detail多轮混排按发起序且轮数不受标定影响() {
    let env = Env::new("detail-interrupted-mixed");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    let closed = seed_session_with_closed_turn(&store, "ses-mix");
    let residual = store
        .begin_agent_turn("ses-mix", 1727000001000)
        .expect("begin 残留轮 fixture")
        .id;
    let before = session_detail(state.clone(), root.clone(), "ses-mix".to_owned())
        .expect("单查应成功")
        .expect("Some 包裹");

    store
        .calibrate_interrupted_agent_turns(9000)
        .expect("标定应成功");

    let after = session_detail(state, root, "ses-mix".to_owned())
        .expect("单查应成功")
        .expect("Some 包裹");
    assert_eq!(
        after
            .turns
            .iter()
            .map(|row| (row.turn_id, row.status))
            .collect::<Vec<_>>(),
        vec![
            (closed, AgentRunStatus::Completed),
            (residual, AgentRunStatus::Interrupted)
        ],
        "按发起顺序、状态逐值（既有轮零改写）"
    );
    assert_eq!(after.turns[0], before.turns[0], "已终态轮逐字段零改写");
    assert_eq!(
        after.stats.turn_count, before.stats.turn_count,
        "stats.turnCount 不受标定影响"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`list_config_chat_sessions`（配置页常驻会话清单薄包装）
//
// 装置复用 `Env` / `app_with_stores` / `seed_sdk_session`：`source` 词常量收在命令层、
// `source_ref` **不过滤**（config 会话恒 null，一个 workspace 一份历史），blank root
// → 空页信封（读面语义，不触库）。
// ---------------------------------------------------------------------------

/// config 归属会话行 fixture（`source = "config"`）。
fn seed_config_session(store: &store::Store, id: &str, source_ref: Option<&str>, updated_at: i64) {
    store
        .create_session(&SessionRecord {
            id: id.to_owned(),
            engine_session_id: None,
            config_snapshot: SessionConfigSnapshot {
                engine: AgentEngineKind::Sdk,
                agent_instance_id: None,
                model: Some("m-high".to_owned()),
                permission_mode: AgentPermissionMode::BypassPermissions,
            },
            source: "config".to_owned(),
            source_ref: source_ref.map(str::to_owned),
            created_at: updated_at,
            updated_at,
        })
        .expect("落 config 会话行 fixture");
}

/// 归属混居世界：3 条 config + 1 条 archi + 2 条 change chat（两段）+ 1 条流程四段。
fn seed_config_world(store: &store::Store) {
    seed_config_session(store, "ses-config-1", None, 1_727_300_000_001);
    seed_config_session(store, "ses-config-2", None, 1_727_300_000_002);
    seed_config_session(store, "ses-config-3", None, 1_727_300_000_003);
    seed_archi_session(store, "ses-archi-x", None, 1_727_300_000_004);
    seed_chat_session(store, "ses-chat-x", Some("chg-1"), 1_727_300_000_005);
    seed_sdk_session(
        store,
        "ses-flow-x",
        None,
        "change",
        Some("chg-1/implement/executor/1"),
    );
}

/// 正向：只命中 config 三条、`updated_at` 降序（其余来源一条不混）。
#[test]
fn list_config_chat_sessions只命中config归属且updated_at降序() {
    let env = Env::new("config-list-hit");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_config_world(&store);

    let page = list_config_chat_sessions(state.clone(), root.clone(), 0, 20).expect("清单应成功");

    let ids: Vec<&str> = page
        .sessions
        .iter()
        .map(|item| item.row.id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec!["ses-config-3", "ses-config-2", "ses-config-1"],
        "updated_at 降序（只三条 config 行）"
    );
    assert_eq!(page.total, 3, "total = 过滤集全量");
    for session in &page.sessions {
        assert_eq!(
            session.row.provenance.source, "config",
            "归属词逐字（source 过滤生效）"
        );
        assert!(
            session.row.provenance.source_ref.is_none(),
            "配置页会话 source_ref 恒 null"
        );
    }
}

/// 正向：与 `agent_sessions` 同参（`Some("config")` + `None`）信封逐字段全等。
#[test]
fn list_config_chat_sessions与agent_sessions同参信封逐字段全等() {
    let env = Env::new("config-list-equiv");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_config_world(&store);

    let via_config =
        list_config_chat_sessions(state.clone(), root.clone(), 0, 20).expect("config 清单应成功");
    let via_generic = agent_sessions(state, root, Some("config".to_owned()), None, 0, 20)
        .expect("通用清单应成功");

    assert_eq!(via_config.total, via_generic.total, "total 逐字全等");
    assert_eq!(
        via_config.sessions, via_generic.sessions,
        "sessions 逐字段全等（薄包装零改写聚合面）"
    );
}

/// 边界（矩阵 3 形态）：blank root → 空页信封且零库寻址。
#[test]
fn list_config_chat_sessions_blank_root空页且零库寻址() {
    let env = Env::new("config-list-blank");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let before = workspace_db_count(&env);

    for blank in ["", "   ", "\t\n "] {
        let page = list_config_chat_sessions(state.clone(), blank.to_owned(), 0, 20)
            .expect("blank root 返回空页不报错");
        assert!(page.sessions.is_empty(), "blank root {blank:?} → 空页");
        assert_eq!(page.total, 0, "空页信封 total = 0");
    }
    assert_eq!(
        workspace_db_count(&env),
        before,
        "blank root 守卫先于库寻址（零铸新库）"
    );
}

/// 边界（矩阵 5 形态）：分页信封 —— `offset 0 limit 1` / `offset 1 limit 1` /
/// `limit 0` / offset 越界 / 双参 `u32::MAX`。
#[test]
fn list_config_chat_sessions分页信封五形态() {
    let env = Env::new("config-list-page");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_config_session(&store, "ses-a", None, 1_727_300_000_001);
    seed_config_session(&store, "ses-b", None, 1_727_300_000_002);
    seed_config_session(&store, "ses-c", None, 1_727_300_000_003);

    let first =
        list_config_chat_sessions(state.clone(), root.clone(), 0, 1).expect("首屏一页应成功");
    assert_eq!(first.sessions.len(), 1, "limit = 1 圈定本页");
    assert_eq!(first.sessions[0].row.id, "ses-c", "取最大 updated_at 者");
    assert_eq!(first.total, 3, "total 恒为过滤集全量");

    let second =
        list_config_chat_sessions(state.clone(), root.clone(), 1, 1).expect("第二页应成功");
    assert_eq!(second.sessions[0].row.id, "ses-b", "offset = 1 取第二条");
    assert_eq!(second.total, 3);

    let zero =
        list_config_chat_sessions(state.clone(), root.clone(), 0, 0).expect("limit = 0 合法空页");
    assert!(zero.sessions.is_empty(), "limit = 0 → 空 sessions");
    assert_eq!(zero.total, 3, "total 仍为过滤集全量");

    let beyond = list_config_chat_sessions(state.clone(), root.clone(), 99, 20)
        .expect("越界 offset 合法空页");
    assert!(beyond.sessions.is_empty(), "offset 超出总量 → 空 sessions");
    assert_eq!(beyond.total, 3, "越界 offset 不改变 total");

    let extreme = list_config_chat_sessions(state.clone(), root.clone(), u32::MAX, u32::MAX)
        .expect("极值不溢出 panic");
    assert!(extreme.sessions.is_empty(), "offset = u32::MAX 空页");
    assert_eq!(extreme.total, 3, "total 恒为过滤集全量");
}

/// 边界（矩阵 2 形态）：精确 `source` 过滤 —— `source_ref = Some("")` 仍命中；
/// `source = "configx"` 不命中。
#[test]
fn list_config_chat_sessions精确source过滤且不按source_ref过滤() {
    let env = Env::new("config-list-source");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_config_session(&store, "ses-config-empty-ref", Some(""), 1_727_300_000_001);
    seed_sdk_session(&store, "ses-configx", None, "configx", None);

    let page = list_config_chat_sessions(state, root, 0, 20).expect("清单应成功");

    assert_eq!(page.total, 1, "`configx` 不命中（来源词精确相等）");
    assert_eq!(
        page.sessions[0].row.id, "ses-config-empty-ref",
        "`source_ref = Some(\"\")` 仍命中（None 不过滤 source_ref）"
    );
}

/// 边界：并列 `updated_at` → 按 id 降序（与 archi 清单同排序口径）。
#[test]
fn list_config_chat_sessions并列updated_at按id降序() {
    let env = Env::new("config-list-tie");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    let same = 1_727_300_000_000;
    seed_config_session(&store, "ses-config-b", None, same);
    seed_config_session(&store, "ses-config-a", None, same);

    let page = list_config_chat_sessions(state, root, 0, 20).expect("清单应成功");

    let ids: Vec<&str> = page
        .sessions
        .iter()
        .map(|item| item.row.id.as_str())
        .collect();
    assert_eq!(
        ids,
        vec!["ses-config-b", "ses-config-a"],
        "同 updated_at 时按 id 降序（稳定序）"
    );
}

/// 边界（矩阵 2 形态）：空库 → `Ok` 空页；跨 root 隔离（A 库只见 A 的 config 会话）。
#[test]
fn list_config_chat_sessions空库空页与跨root隔离() {
    let env = Env::new("config-list-iso");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root_a = env.root_of("alpha");
    let root_b = env.root_of("beta");

    let empty = list_config_chat_sessions(state.clone(), root_a.clone(), 0, 20).expect("空库应 Ok");
    assert!(empty.sessions.is_empty(), "空库 → 空 sessions");
    assert_eq!(empty.total, 0, "空库 → total = 0");

    let store_a = state.for_root(&root_a).expect("for_root 应成功");
    seed_config_world(&store_a);

    let in_a = list_config_chat_sessions(state.clone(), root_a, 0, 20).expect("A 库清单应成功");
    assert_eq!(in_a.total, 3, "A 库命中三条 config 会话");

    let in_b = list_config_chat_sessions(state, root_b, 0, 20).expect("B 库清单应成功");
    assert!(in_b.sessions.is_empty(), "跨 root 隔离：库位 = root 寻址");
    assert_eq!(in_b.total, 0, "B 库不跨库泄漏");
}

/// 异常：root 不可寻址（不存在路径）→ `Err` 透传不 panic。
#[test]
fn list_config_chat_sessions_root不可寻址err透传() {
    let env = Env::new("config-list-root-err");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let missing = env
        .data_dir
        .path()
        .join("absent-ws")
        .to_string_lossy()
        .into_owned();

    let error =
        list_config_chat_sessions(state, missing, 0, 20).expect_err("root 不可寻址必须 Err");
    assert!(
        error.contains("canonicalize") && error.contains("absent-ws"),
        "for_root 的 Err 透传不 panic，实际: {error}"
    );
}

/// 正向：来源受控词与 compose / 前端三处同字面量（命令层常量面）。
#[test]
fn config_chat_source词面与compose同值() {
    assert_eq!(
        super::CONFIG_CHAT_SOURCE,
        "config",
        "命令层来源受控词（与 compose::CONFIG_SOURCE / 前端 use-config-chat 三处同值）"
    );
    assert_eq!(
        super::CONFIG_CHAT_SOURCE.trim(),
        super::CONFIG_CHAT_SOURCE,
        "字面量无前后空白（受控词精确匹配）"
    );
}

// ===========================================================================
// 本变更：组合根的生成物写盘端口注入点（`exec` 会话 = 通用 / `/architecture` 页内会话）
// ===========================================================================

/// 正向（AC-4）：`compose_turn(…, artifact_writer)` 的实参表末位为
/// `Some(Arc::new(ArchiArtifactWriter) as Arc<dyn archi::ArtifactWriter>)`（恰一处）；
/// 该端口是写盘单点的唯一实现（`archi_runtime::api_artifacts::write_artifacts` 的唯一
/// 驱动面之一），本处零第二份写盘实现。
#[test]
fn 组合根注入生成物写盘端口恰一处() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source
            .matches("Some(Arc::new(ArchiArtifactWriter) as Arc<dyn archi::ArtifactWriter>)")
            .count(),
        1,
        "端口注入恰一处"
    );
    assert_eq!(
        source
            .matches("use crate::commands::archi::ArchiArtifactWriter;")
            .count(),
        1,
        "导入单点"
    );
    assert_eq!(
        source.matches("let composed = compose_turn(").count(),
        1,
        "本文件恰一处 compose_turn 调用（零重复构造）"
    );
    for forbidden in [
        "fs::write",
        "create_dir_all",
        "write_artifacts(",
        "toml::",
        "impl archi::ArtifactWriter",
    ] {
        assert!(
            !source.contains(forbidden),
            "组合根零第二份写盘实现 / 零直接写盘：`{forbidden}`"
        );
    }
}

/// 边界：该实参严格位于 `compose_turn(` 实参表**末位**——在 `Some(Arc::new(ChatAskPort))`
/// 之后、`)?` 收口之前；零新增运行时开关（无 `cfg!` / 环境变量分支）。
#[test]
fn 端口实参在组合根实参表末位() {
    let source = include_str!("mod.rs");
    let call_start = source
        .find("let composed = compose_turn(")
        .expect("组合调用在案");
    let call = &source[call_start..];
    let call = &call[..call.find(")?;").expect("实参表收口")];

    let ask_at = call
        .find("Some(Arc::new(ChatAskPort))")
        .expect("ask 端口实参在案");
    let writer_at = call
        .find("Some(Arc::new(ArchiArtifactWriter)")
        .expect("写盘端口实参在案");
    assert!(writer_at > ask_at, "写盘端口在 ask 端口之后");
    assert_eq!(
        call[writer_at..].matches("ArchiArtifactWriter").count(),
        1,
        "末位恰一次（零重复形参）"
    );
    for switch in ["cfg!(", "std::env::var", "option_env!"] {
        assert!(
            !call.contains(switch),
            "实参表零运行时开关 `{switch}`：{call}"
        );
    }
}

/// 异常（反向锚）：该端口与 `ChatAskPort` 严格分列（不合并为一个「会话端口」参数）；
/// `compose_turn` 十参实参个数不被压成九参（末位缺席即编译期发现，零默认值兜底）。
#[test]
fn 端口实参不与ask端口合并() {
    let source = include_str!("mod.rs");
    let call_start = source
        .find("let composed = compose_turn(")
        .expect("组合调用在案");
    let call = &source[call_start..];
    let call = &call[..call.find(")?;").expect("实参表收口")];
    assert_eq!(
        call.matches("Some(Arc::new(").count(),
        2,
        "两个可选缝对象各一处（ask 端口 + 写盘端口）：{call}"
    );
    assert!(
        !source.contains("None,\n    )?;"),
        "末位不得省略（编译期强制，零默认值兜底）"
    );
    assert!(
        !source.contains("Some(Arc::new(SessionPorts"),
        "不新增合并型端口包装"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`session_tool_surface`（会话工具面只读单查面，AC-4 / AC-6 / AC-7 / AC-8）
// ---------------------------------------------------------------------------

/// 投影名字序列（项数 / 项序观测面）。
fn tool_names(tools: &[::agent::SessionToolInfo]) -> Vec<String> {
    tools.iter().map(|tool| tool.name.clone()).collect()
}

/// 直调 `agent_runtime::tool_surface(provenance, "")` 的同源对照面（命令零二次
/// 映射的判据）。
fn direct_projection(source: &str, source_ref: Option<&str>) -> Vec<::agent::SessionToolInfo> {
    agent_runtime::tool_surface(
        &::agent::SessionProvenance {
            source: source.to_owned(),
            source_ref: source_ref.map(str::to_owned),
        },
        "",
    )
    .expect("直调投影应成功")
}

/// `commands/exec/mod.rs` 的 `fn session_tool_surface_inner` 函数体切片（剔注释行）。
fn tool_surface_inner_body() -> String {
    let source = include_str!("mod.rs");
    let start = source
        .find("fn session_tool_surface_inner(")
        .expect("fn session_tool_surface_inner 在场");
    let rest = &source[start..];
    let end = rest.find("\n}").expect("函数体收口");
    rest[..end]
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `commands/exec/mod.rs` 中自含 `needle` 的行起连续 `count` 行（签名观测面）。
fn source_window(needle: &str, count: usize) -> String {
    let source = include_str!("mod.rs");
    let lines: Vec<&str> = source.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("`{needle}` 在场"));
    lines[at..(at + count).min(lines.len())].join("\n")
}

/// 正向：正常单查——每项恰三字段，与直调 `tool_surface` 逐项逐字段相等（命令零
/// 二次映射）；调用前后会话 / 轮 / 转录零变化。
#[test]
fn session_tool_surface正常单查_与直调投影逐项逐字段相等且库零变化() {
    let env = Env::new("tool-surface-normal");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_sdk_session(&store, "ses-tools-1", None, "explore", None);
    seed_session_with_closed_turn(&store, "ses-tools-closed");

    let sessions_before = store.list_sessions(None, None).expect("清单应成功").len();
    let events_before = store
        .list_session_events("ses-tools-1")
        .expect("转录应成功")
        .len();

    let tools = session_tool_surface(state.clone(), root.clone(), "ses-tools-1".to_owned())
        .expect("工具面单查应成功");

    let expected = direct_projection("explore", None);
    assert_eq!(
        tools.len(),
        expected.len(),
        "项数与直调一致（explore 臂十项）"
    );
    for (tool, want) in tools.iter().zip(expected.iter()) {
        assert_eq!(tool.name, want.name, "name 逐字段相等（命令零二次映射）");
        assert_eq!(
            tool.description, want.description,
            "description 原文逐字节相等（{}）",
            tool.name
        );
        assert_eq!(
            tool.parameters, want.parameters,
            "parameters 全文深等一致（{}）",
            tool.name
        );
    }
    for tool in &tools {
        let value = serde_json::to_value(tool).expect("序列化成功");
        assert_eq!(
            value.as_object().expect("对象").len(),
            3,
            "每项恰三字段（{}）",
            tool.name
        );
    }

    assert_eq!(
        store.list_sessions(None, None).expect("清单应成功").len(),
        sessions_before,
        "会话行计数不变（零新会话）"
    );
    assert_eq!(
        store
            .list_session_events("ses-tools-1")
            .expect("转录应成功")
            .len(),
        events_before,
        "转录事件数不变（零新事件 / 无新轮行）"
    );
    let record = store
        .find_session("ses-tools-1")
        .expect("查会话应成功")
        .expect("会话行在场");
    assert_eq!(record.updated_at, 1727000000000, "会话行 updated_at 不变");
}

/// 边界（参数化 3 形态）：blank root → `Ok(vec![])`，不进库解析（workspace root
/// 未建目录也不报错、不要求会话存在）。
#[test]
fn session_tool_surface_blank_root三形态守卫返回空结果() {
    let env = Env::new("tool-surface-blank-root");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();

    for root in ["", "   ", "\t"] {
        let tools = session_tool_surface(state.clone(), root.to_owned(), "ses-x".to_owned())
            .unwrap_or_else(|error| panic!("blank root {root:?} 应返回空结果，实际 Err: {error}"));
        assert!(
            tools.is_empty(),
            "blank root {root:?} → Ok(vec![])（不进库解析）"
        );
    }

    // 不存在的会话 id 也不报错（早退先于库寻址）
    let tools = session_tool_surface(state, "   ".to_owned(), "ses-missing".to_owned())
        .expect("blank root 不要求会话存在");
    assert!(tools.is_empty(), "blank root 优先于查会话");
}

/// 异常（参数化 3 形态）：有效 root 库 + 不存在的 id → 显式 `Err`，文案逐字含
/// `会话不存在: id={session_id}`（与 `session_detail` 同模板）。
#[test]
fn session_tool_surface查无会话三形态显式err含id() {
    let env = Env::new("tool-surface-missing");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let _store = state.for_root(&root).expect("for_root 应成功");
    let long_id = "s".repeat(1100);

    for session_id in ["ses-404", "", long_id.as_str()] {
        let error = session_tool_surface(state.clone(), root.clone(), session_id.to_owned())
            .expect_err("查无会话必须显式 Err（不返回空列表）");
        assert_eq!(
            error,
            format!("会话不存在: id={session_id}"),
            "Err 文案逐字含 id（与 session_detail 同模板）"
        );
    }
}

/// 异常：跨 root 隔离——会话仅落 A 库，以 B root 调用同一 id → 显式 `Err`；
/// B 库零新增行（`for_root(root)` 寻址所属库，不泄漏 A 库数据）。
#[test]
fn session_tool_surface跨root隔离_b库查a库会话显式err() {
    let env = Env::new("tool-surface-isolation");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root_a = env.root_of("alpha");
    let root_b = env.root_of("beta");
    let store_a = state.for_root(&root_a).expect("for_root A 应成功");
    seed_sdk_session(&store_a, "ses-in-a", None, "archi", None);

    let tools = session_tool_surface(state.clone(), root_a, "ses-in-a".to_owned())
        .expect("A 的 root 查得到自己的会话");
    assert!(!tools.is_empty(), "A 库命中且投影非空");

    let store_b = state.for_root(&root_b).expect("for_root B 应成功");
    let before = store_b.list_sessions(None, None).expect("清单应成功").len();
    let error = session_tool_surface(state.clone(), root_b, "ses-in-a".to_owned())
        .expect_err("B 的 root 查不到 A 的会话");
    assert_eq!(
        error, "会话不存在: id=ses-in-a",
        "跨 root 隔离：显式 Err 携 id"
    );
    assert_eq!(
        store_b.list_sessions(None, None).expect("清单应成功").len(),
        before,
        "B 库零新增行（不泄漏 A 库数据）"
    );
}

/// 正向（参数化 4 形态）：provenance 取字段 + prompt 恒空串——返回投影与
/// `tool_surface(&provenance, "")` 逐字节相等；evaluator 的 `finish_step` 无
/// `items[].id.enum`；debug 兜底七内建 + ask。
#[test]
fn session_tool_surface_provenance取字段且prompt恒空串四形态() {
    let env = Env::new("tool-surface-provenance");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");

    let cases: [(&str, &str, Option<&str>); 4] = [
        ("ses-p-change", "change", Some("chg/dev-design/evaluator/1")),
        ("ses-p-debug", "debug", None),
        ("ses-p-archi", "archi", None),
        ("ses-p-config", "config", None),
    ];
    for (session_id, source, source_ref) in cases {
        seed_sdk_session(&store, session_id, None, source, source_ref);
        let tools = session_tool_surface(state.clone(), root.clone(), session_id.to_owned())
            .expect("单查应成功");
        let expected = direct_projection(source, source_ref);
        assert_eq!(
            tool_names(&tools),
            tool_names(&expected),
            "{source} 臂名字序与直调一致"
        );
        assert_eq!(
            serde_json::to_string(&tools).expect("序列化成功"),
            serde_json::to_string(&expected).expect("序列化成功"),
            "{source} 臂与 tool_surface(&provenance, \"\") 逐字节相等（prompt 恒空串）"
        );
    }

    let tools = session_tool_surface(state.clone(), root.clone(), "ses-p-change".to_owned())
        .expect("单查应成功");
    let finish = tools
        .iter()
        .find(|tool| tool.name == "finish_step")
        .expect("evaluator 的 finish_step 在场");
    assert!(
        finish.parameters["properties"]["items"]["items"]["properties"]["id"]
            .get("enum")
            .is_none(),
        "prompt 恒空串：items[].id 零 enum 键"
    );

    let debug_tools =
        session_tool_surface(state, root, "ses-p-debug".to_owned()).expect("单查应成功");
    let debug_names = tool_names(&debug_tools);
    assert_eq!(debug_names.len(), 8, "debug 兜底恰八项（七内建 + ask）");
    assert_eq!(
        debug_names.last().map(String::as_str),
        Some("ask_user_question"),
        "ask 位尾追加"
    );
}

/// 边界（AC-7）：幂等——同一 `(root, sessionId)` 连续两次调用两次 `Result` 逐字节
/// 相同。
#[test]
fn session_tool_surface幂等_同入参两次调用逐字节相同() {
    let env = Env::new("tool-surface-idempotent");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_sdk_session(&store, "ses-idem", None, "archi", None);

    let first = session_tool_surface(state.clone(), root.clone(), "ses-idem".to_owned())
        .expect("首次应成功");
    let second = session_tool_surface(state.clone(), root.clone(), "ses-idem".to_owned())
        .expect("再次应成功");

    assert_eq!(
        serde_json::to_string(&first).expect("序列化成功"),
        serde_json::to_string(&second).expect("序列化成功"),
        "两次调用逐字节相同"
    );
    assert_eq!(first, second, "逐字段相等");
    assert_eq!(
        store.list_sessions(None, None).expect("清单应成功").len(),
        1,
        "期间会话行零变化"
    );
    assert!(
        store
            .list_session_events("ses-idem")
            .expect("转录应成功")
            .is_empty(),
        "期间转录零变化（无事件写入）"
    );
}

/// 边界（AC-7 + 源码自证）：只读零副作用——`agent_sessions` / `session_detail`
/// 载荷逐字节不变（无工具面字段）、转录事件数不变、无 running 轮行；命令体内零
/// 写调用与零订阅。
#[test]
fn session_tool_surface只读零副作用_载荷不变且源码零写零订阅() {
    let env = Env::new("tool-surface-readonly");
    let app = app_with_stores(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let store = state.for_root(&root).expect("for_root 应成功");
    seed_session_with_closed_turn(&store, "ses-readonly");

    let list_before = serde_json::to_string(
        &agent_sessions(state.clone(), root.clone(), None, None, 0, 20).expect("清单应成功"),
    )
    .expect("序列化成功");
    let detail_before = serde_json::to_string(
        &session_detail(state.clone(), root.clone(), "ses-readonly".to_owned())
            .expect("单查应成功"),
    )
    .expect("序列化成功");
    let events_before = store
        .list_session_events("ses-readonly")
        .expect("转录应成功")
        .len();

    let tools = session_tool_surface(state.clone(), root.clone(), "ses-readonly".to_owned())
        .expect("工具面单查应成功");
    assert!(!tools.is_empty(), "debug 兜底投影非空");

    let list_after = serde_json::to_string(
        &agent_sessions(state.clone(), root.clone(), None, None, 0, 20).expect("清单应成功"),
    )
    .expect("序列化成功");
    let detail_after = serde_json::to_string(
        &session_detail(state.clone(), root.clone(), "ses-readonly".to_owned())
            .expect("单查应成功"),
    )
    .expect("序列化成功");
    assert_eq!(
        list_after, list_before,
        "agent_sessions 载荷逐字节不变（SessionSummary 字段面零增长）"
    );
    assert_eq!(
        detail_after, detail_before,
        "session_detail 载荷逐字节不变（零工具面字段渗入）"
    );
    assert!(
        !list_after.contains("toolSurface")
            && !list_after.contains("sessionToolSurface")
            && !detail_after.contains("toolSurface")
            && !detail_after.contains("sessionToolSurface"),
        "载荷零工具面字段"
    );
    assert_eq!(
        store
            .list_session_events("ses-readonly")
            .expect("转录应成功")
            .len(),
        events_before,
        "转录事件数不变"
    );
    assert_eq!(
        store.list_sessions(None, None).expect("清单应成功").len(),
        1,
        "零新会话行"
    );
    let detail_value: serde_json::Value = serde_json::from_str(&detail_after).expect("解析成功");
    assert!(
        detail_value["turns"]
            .as_array()
            .expect("turns 数组在场")
            .iter()
            .all(|turn| turn["status"] != serde_json::json!("running")),
        "无 running 轮行产生"
    );

    // 源码自证：函数体零写库 / 零会话发起 / 零订阅 / 零广播
    let body = tool_surface_inner_body();
    for forbidden in [
        "begin_turn",
        "finish_agent_turn",
        "stamp_",
        "append_",
        "create_session",
        ".set(",
        ".remove(",
        "subscribe",
        "Channel",
    ] {
        assert!(
            !body.contains(forbidden),
            "命令体内零写库 / 零订阅 / 零广播：{forbidden}"
        );
    }
}

/// 边界（源码自证）：`session_tool_surface_inner` 路径单点——blank root 早退先于
/// `for_root`、按行直查、provenance 组装、prompt 恒空串恰一处、两调 `?` 直透。
#[test]
fn session_tool_surface_inner路径单点_源码自证() {
    let body = tool_surface_inner_body();

    let blank_at = body
        .find("is_blank_root(root)")
        .expect("blank root 早退在场");
    let root_at = body.find("for_root(").expect("for_root 寻址在场");
    assert!(
        blank_at < root_at,
        "blank root 早退在 for_root 之前（不进库解析）"
    );
    assert!(
        body.contains("return Ok(Vec::new());"),
        "blank root 返回空结果"
    );

    assert_eq!(
        body.matches(".find_session(session_id)").count(),
        1,
        "按 session id 直查会话行"
    );
    for forbidden in [
        "find_session_detail",
        "find_session_summary",
        "list_session_events",
        "transcript(",
    ] {
        assert!(
            !body.contains(forbidden),
            "不读转录 / 轮行 / 快照表：{forbidden}"
        );
    }

    assert!(body.contains("SessionProvenance {"), "provenance 组装在场");
    assert!(body.contains("source: record.source"), "source 取锁存字段");
    assert!(
        body.contains("source_ref: record.source_ref"),
        "source_ref 取锁存字段"
    );
    assert_eq!(
        body.matches("tool_surface(&provenance, \"\")").count(),
        1,
        "prompt 恒字面空串恰一处（非变量 / 非 &prompt）"
    );
    assert!(
        !body.contains("prompt"),
        "命令不接 prompt 形参（展示侧恒空串口径）"
    );

    assert_eq!(
        body.matches(".map_err(|e| e.to_string())?").count(),
        2,
        "for_root 与 find_session 两调 `?` 直透"
    );
    for swallow in ["unwrap_or", ".ok()", ".unwrap(", ".expect("] {
        assert!(!body.contains(swallow), "零静默回退 / 零吞错：{swallow}");
    }
    assert!(
        body.contains("format!(\"会话不存在: id={session_id}\")"),
        "查无会话显式 Err 携 id"
    );
}

/// 正向：命令签名与出线类型——`pub async fn`（`#[tauri::command]` +
/// `#[specta::specta]`）三参 + `Result<Vec<SessionToolInfo>, String>`；测试缝为
/// `pub(crate) async fn<R: tauri::Runtime>`；出线类型来自 `::agent` 根导出。
#[test]
fn session_tool_surface命令签名与出线类型() {
    let source = include_str!("mod.rs");

    assert_eq!(
        source
            .matches("#[tauri::command]\n#[specta::specta]\npub async fn session_tool_surface(")
            .count(),
        1,
        "命令带 `#[tauri::command]` + `#[specta::specta]` + `pub async fn`（恰一处）"
    );
    let header = source_window("pub async fn session_tool_surface(", 6);
    assert!(
        header.contains("app: AppHandle,"),
        "首参 AppHandle：{header}"
    );
    assert!(
        header.contains("root: String,"),
        "次参 root: String：{header}"
    );
    assert!(
        header.contains("session_id: String,"),
        "三参 session_id: String：{header}"
    );
    assert!(
        header.contains("Result<Vec<SessionToolInfo>, String>"),
        "返回类型 Result<Vec<SessionToolInfo>, String>：{header}"
    );

    let with_header = source_window("pub(crate) async fn session_tool_surface_with", 6);
    assert!(
        with_header.contains("<R: tauri::Runtime>"),
        "泛型测试缝 `<R: tauri::Runtime>`：{with_header}"
    );
    assert!(
        with_header.contains("app: AppHandle<R>,"),
        "泛型测试缝 AppHandle<R>：{with_header}"
    );
    assert!(
        with_header.contains("Result<Vec<SessionToolInfo>, String>"),
        "泛型测试缝同返回类型：{with_header}"
    );

    assert!(
        source.contains("SessionToolInfo, SteerMessage,"),
        "`use ::agent::{{…}}` 名单插入 SessionToolInfo（根导出取用）"
    );

    // 编译锚：出线类型为 `::agent::SessionToolInfo`
    fn assert_surface_type(
        tools: Result<Vec<::agent::SessionToolInfo>, String>,
    ) -> Result<Vec<::agent::SessionToolInfo>, String> {
        tools
    }
    let _ = assert_surface_type;
}

// ---------------------------------------------------------------------------
// change 通用会话读写 archi：落点 = 会话 cwd（worktree 执行根），不触主仓基线
// ---------------------------------------------------------------------------

/// 写一份工作区模型声明（每元素一份 toml：`models/App.toml` + `models/App/Auth.toml`）。
fn write_archi_model(root: &std::path::Path, summary: &str) {
    let dir = foundation::layout::archi_models_dir(root);
    fs::create_dir_all(dir.join("App")).expect("创建模型目录失败");
    fs::write(
        dir.join("App.toml"),
        "# core\n[element.\"App\"]\nkind = \"package\"\n",
    )
    .expect("写模型文件失败");
    fs::write(
        dir.join("App").join("Auth.toml"),
        format!("# App.Auth\n[element.\"App.Auth\"]\nkind = \"module\"\nsummary = \"{summary}\"\n"),
    )
    .expect("写模型文件失败");
}

fn read_archi_model(root: &std::path::Path) -> String {
    let path = foundation::layout::archi_models_dir(root)
        .join("App")
        .join("Auth.toml");
    fs::read_to_string(&path).expect("读模型文件失败")
}

/// 正向（写半边）：change 通用会话（`source = "change"` + 单段 change id，`cwd` =
/// worktree）调用 `archi_element` 改模型 → 落点 = 会话 cwd（worktree）内模型文件；
/// 主仓基线同路径文件逐字节不变。
#[tokio::test]
async fn change通用会话archi_element写入落worktree不触主仓基线() {
    let env = Env::new("change-chat-archi-write");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let main_root = std::path::Path::new(&root);
    let worktree = env.ws("worktree");
    write_archi_model(main_root, "主仓基线摘要");
    write_archi_model(&worktree, "worktree 旧摘要");
    let main_before = read_archi_model(main_root);

    let provider = crate::commands::ask_test_support::AskScriptedProvider::tool_call(
        "chat-archi-write",
        "tu_chat_archi_write",
        "archi_element",
        serde_json::json!({
            "action": "upsert",
            "element": "App.Auth",
            "summary": "worktree 新摘要"
        }),
    );
    let provider_id = seed_provider(
        stores.inner(),
        "chat archi 写供应",
        "sk-test",
        &provider.base_url,
        "m-high",
    );
    seed_sdk_default(stores.inner(), &root, "chat archi 写实例", provider_id);

    let (channel, captured) = capturing_channel();
    let summary = agent_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        "改一下 App.Auth 摘要".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        Some("change".to_owned()),
        Some(CHAT_CHANGE_ID.to_owned()),
        None,
        Some(worktree.to_string_lossy().into_owned()),
    )
    .await
    .expect("受理");

    let terminal = wait_for_record(&captured).await;
    assert_eq!(
        terminal["record"]["status"],
        serde_json::json!("completed"),
        "工具调用后同 turn 收口"
    );

    let transcript = agent_session_transcript(
        app.state::<WorkspaceStores>(),
        root.clone(),
        summary.session_id.clone(),
    )
    .expect("转录查询应成功");
    let (content, is_error) =
        crate::commands::ask_test_support::tool_result_in(&transcript, "tu_chat_archi_write")
            .expect("该调用有配对结果");
    assert!(!is_error, "change 通用会话 archi_element 应成功: {content}");
    let payload: serde_json::Value = serde_json::from_str(&content).expect("结果为 JSON 串");
    assert_eq!(payload["action"], serde_json::json!("upsert"));

    assert!(
        read_archi_model(&worktree).contains("worktree 新摘要"),
        "写入落在 worktree 内模型文件"
    );
    assert_eq!(
        read_archi_model(main_root),
        main_before,
        "主仓基线模型文件逐字节不变"
    );
}

/// 正向（读半边）：同一 `source = "change"` + 单段 change id + `cwd = worktree` 调用
/// `archi_detail` → 读到的是 worktree 内模型摘要，不是主仓基线。
#[tokio::test]
async fn change通用会话archi_detail读worktree模型而非主仓基线() {
    let env = Env::new("change-chat-archi-read");
    let app = app_with_stores(&env);
    let stores = app.state::<WorkspaceStores>();
    let root = env.root_of("alpha");
    let main_root = std::path::Path::new(&root);
    let worktree = env.ws("worktree");
    write_archi_model(main_root, "主仓基线摘要");
    write_archi_model(&worktree, "worktree 在读摘要");

    let provider = crate::commands::ask_test_support::AskScriptedProvider::tool_call(
        "chat-archi-read",
        "tu_chat_archi_read",
        "archi_detail",
        serde_json::json!({ "element": "App.Auth" }),
    );
    let provider_id = seed_provider(
        stores.inner(),
        "chat archi 读供应",
        "sk-test",
        &provider.base_url,
        "m-high",
    );
    seed_sdk_default(stores.inner(), &root, "chat archi 读实例", provider_id);

    let (channel, captured) = capturing_channel();
    let summary = agent_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        "看一下 App.Auth".to_owned(),
        AgentPermissionMode::BypassPermissions,
        None,
        Some("change".to_owned()),
        Some(CHAT_CHANGE_ID.to_owned()),
        None,
        Some(worktree.to_string_lossy().into_owned()),
    )
    .await
    .expect("受理");

    let terminal = wait_for_record(&captured).await;
    assert_eq!(terminal["record"]["status"], serde_json::json!("completed"));

    let transcript = agent_session_transcript(
        app.state::<WorkspaceStores>(),
        root,
        summary.session_id.clone(),
    )
    .expect("转录查询应成功");
    let (content, is_error) =
        crate::commands::ask_test_support::tool_result_in(&transcript, "tu_chat_archi_read")
            .expect("该调用有配对结果");
    assert!(!is_error, "change 通用会话 archi_detail 应成功: {content}");
    assert!(
        content.contains("worktree 在读摘要"),
        "读到 worktree 内模型摘要: {content}"
    );
    assert!(
        !content.contains("主仓基线摘要"),
        "不读主仓基线模型: {content}"
    );
}
