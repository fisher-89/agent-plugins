use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use native_db::{Builder, Models};
use tokio::sync::mpsc;

use agent::{
    AgentMessageRole, AgentPermissionMode, AgentRunner, AgentSession, AgentStartError, ModelLevel,
    RunHandle, SessionCtx, SessionKernel, SessionOpen, SessionProvenance, SessionQuery, SessionRef,
    SessionStreamRegistry, StopRegistry,
};

use crate::store_port::StoreQuery;
use crate::{compose_turn, ComposedTurn};
use store::{
    AgentEngineKind, AgentInstanceRecord, AgentModelTiers, AgentProviderProtocol,
    AgentProviderRecord, SessionConfigSnapshot, SessionRecord, WorkspaceStores, CLI_TENANT_RETIRED,
};

/// 组合根用例的运行版本入参（形态无关断言用；版本段语义由专门用例覆盖）。
const TEST_APP_VERSION: &str = "0.0.0-test";

/// sdk provider fixture 的可指定窗长变体（AC-9 组合根接线用）。
fn seed_provider_with_context_length(
    stores: &WorkspaceStores,
    name: &str,
    context_length: Option<u64>,
) -> i64 {
    let provider = AgentProviderRecord::new(
        name.to_owned(),
        AgentProviderProtocol::Openai,
        "http://127.0.0.1:9/v1".to_owned(),
        "sk-compose".to_owned(),
        AgentModelTiers {
            high: "m-high".to_owned(),
            medium: "m-medium".to_owned(),
            low: "m-low".to_owned(),
        },
        context_length,
        None,
    );
    stores
        .global()
        .upsert_agent_provider(provider)
        .expect("落 provider fixture")
        .id
}

/// Err 半边摘取（ComposedTurn / RunningTurn 不实现 Debug，expect_err 不可用）。
fn err_of<T>(result: Result<T, String>) -> String {
    match result {
        Err(error) => error,
        Ok(_) => panic!("必须 Err"),
    }
}

// ---------------------------------------------------------------------------
// 装置：tempdir 真库 WorkspaceStores + fixture 落库
// ---------------------------------------------------------------------------

/// 数据根 + workspace 根双临时目录装置（stores 以 OnceLock 缓存——redb 单
/// 进程单句柄，重复 open 同一 db 文件不安全）。
struct DualEnv {
    data_root: tempfile::TempDir,
    ws_root: tempfile::TempDir,
    stores: std::sync::OnceLock<WorkspaceStores>,
}

impl DualEnv {
    fn new(tag: &str) -> Self {
        let data_root = tempfile::Builder::new()
            .prefix(&format!("compose-test-{tag}-data-"))
            .tempdir()
            .expect("创建数据根临时目录失败");
        let ws_root = tempfile::Builder::new()
            .prefix(&format!("compose-test-{tag}-root-"))
            .tempdir()
            .expect("创建 workspace 根临时目录失败");
        Self {
            data_root,
            ws_root,
            stores: std::sync::OnceLock::new(),
        }
    }

    fn root(&self) -> String {
        self.ws_root.path().to_string_lossy().into_owned()
    }

    fn stores(&self) -> &WorkspaceStores {
        self.stores.get_or_init(|| {
            WorkspaceStores::open(self.data_root.path())
                .unwrap_or_else(|e| panic!("WorkspaceStores::open 应成功: {e}"))
        })
    }

    /// 预解析 workspace root 库实例（compose 拆参后的命令层注入面同构）。
    fn store(&self) -> std::sync::Arc<store::Store> {
        self.stores()
            .for_root(&self.root())
            .expect("for_root 应成功")
    }
}

/// sdk provider fixture（端点指向本机 discard 端口，解析仅组装不触网络）。
fn seed_provider(stores: &WorkspaceStores, name: &str) -> i64 {
    seed_provider_at(stores, name, "http://127.0.0.1:9/v1")
}

/// 端点可指定的 sdk provider fixture（脚本化桩端点注入面）。
fn seed_provider_at(stores: &WorkspaceStores, name: &str, base_url: &str) -> i64 {
    let provider = AgentProviderRecord::new(
        name.to_owned(),
        AgentProviderProtocol::Openai,
        base_url.to_owned(),
        "sk-compose".to_owned(),
        AgentModelTiers {
            high: "m-high".to_owned(),
            medium: "m-medium".to_owned(),
            low: "m-low".to_owned(),
        },
        None,
        None,
    );
    stores
        .global()
        .upsert_agent_provider(provider)
        .expect("落 provider fixture")
        .id
}

/// sdk 实例 fixture（可指定 provider_id；同时置当前 workspace 默认——缺省
/// 解析路径的前提数据形态）。
fn seed_sdk_instance(env: &DualEnv, name: &str, provider_id: Option<i64>) -> i64 {
    let stores = env.stores();
    let id = stores
        .global()
        .upsert_agent_instance(AgentInstanceRecord::new(
            name.to_owned(),
            AgentEngineKind::Sdk,
            provider_id,
        ))
        .expect("落 sdk 实例 fixture")
        .id;
    env.store()
        .set_default_agent_instance_id(id)
        .expect("置 workspace 默认实例 fixture");
    id
}

/// 预置存量全局库并写入 cli 实例行（native_db 裸构造绕过 store 写入口拒面
/// ——「存量 cli 行」为 AC-4 / AC-5 拒收行为的被测前提数据形态；须在
/// `WorkspaceStores::open` 之前落盘，返回记录 id）。`is_default` 为真时在
/// 打开两级库后写入当前 workspace 默认选择。
fn preset_cli_instance(env: &DualEnv, id: i64, name: &str, is_default: bool) -> i64 {
    let path = env.data_root.path().join("desktop-global.redb");
    let mut models = Models::new();
    models
        .define::<store::AgentInstanceRecord>()
        .expect("定义 AgentInstanceRecord 失败");
    let db = Builder::new()
        .create(&models, &path)
        .expect("预置存量全局库失败");
    let rw = db.rw_transaction().expect("开启写事务失败");
    let mut instance = store::AgentInstanceRecord::new(name.to_owned(), AgentEngineKind::Cli, None);
    instance.id = id;
    rw.insert(instance).expect("写入存量 cli 实例失败");
    rw.commit().expect("提交预置事务失败");
    // 释放预置库句柄后方可经 WorkspaceStores 二次打开同一文件
    drop(db);
    if is_default {
        env.store()
            .set_default_agent_instance_id(id)
            .expect("置 workspace 默认 cli 实例 fixture");
    }
    id
}

/// sdk 快照的会话行 fixture（Continue 校验通过形态）。
fn seed_sdk_session(store: &store::Store, id: &str, remote: Option<&str>) {
    let record = SessionRecord {
        id: id.to_owned(),
        engine_session_id: remote.map(str::to_owned),
        config_snapshot: SessionConfigSnapshot {
            engine: AgentEngineKind::Sdk,
            agent_instance_id: None,
            model: Some("m-high".to_owned()),
            permission_mode: AgentPermissionMode::BypassPermissions,
        },
        source: "debug".to_owned(),
        source_ref: None,
        created_at: 1727000000000,
        updated_at: 1727000000000,
    };
    store.create_session(&record).expect("落会话行 fixture");
}

/// 最小密封转录 fixture（Continue 全史重建非空的前提）。
fn seed_transcript(store: &store::Store, session_id: &str) {
    use agent::{AgentBlock, AgentEvent, AgentEventKind};
    let transcript = vec![
        AgentEvent::stamp(
            None,
            0,
            AgentEventKind::Message {
                role: AgentMessageRole::User,
                blocks: vec![AgentBlock::Text {
                    text: "上一轮问".to_owned(),
                    citations: None,
                }],
                parent_tool_use_id: None,
            },
        ),
        AgentEvent::stamp(
            None,
            1,
            AgentEventKind::Message {
                role: AgentMessageRole::Assistant,
                blocks: vec![AgentBlock::Text {
                    text: "上一轮答".to_owned(),
                    citations: None,
                }],
                parent_tool_use_id: None,
            },
        ),
    ];
    store
        .append_session_events(session_id, &transcript)
        .expect("落转录 fixture");
}

fn ctx(root: &str) -> SessionCtx {
    SessionCtx {
        workspace_root: PathBuf::from(root),
        permission_mode: AgentPermissionMode::BypassPermissions,
        model_level: ModelLevel::High,
    }
}

fn debug_provenance() -> SessionProvenance {
    SessionProvenance {
        source: "debug".to_owned(),
        source_ref: None,
    }
}

// ---------------------------------------------------------------------------
// 解析单点：缺省 / 显式 / 无默认 / 不存在 / provider 两成因（AC-9 下沉半边）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 缺省解析默认sdk实例_快照承接provider组装与high档模型() {
    let env = DualEnv::new("default-sdk");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "解析供应");
    seed_sdk_instance(&env, "解析实例", Some(provider_id));

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("缺省解析应成功");

    // 快照定型双面（解析产物的可观测投影）：sdk 引擎 + provider high 档模型
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let running = composed
        .begin(
            SessionRef::New,
            "解析快照一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session_id = running.session_id.clone();
    drop(running);
    let session = store
        .find_session(&session_id)
        .expect("find_session 应成功")
        .expect("New 建会话行");
    assert_eq!(
        session.config_snapshot.engine,
        AgentEngineKind::Sdk,
        "EngineKind::Sdk 快照承接"
    );
    assert_eq!(
        session.config_snapshot.model,
        Some("m-high".to_owned()),
        "sdk 由引用 provider 组装取 high 档"
    );
}

#[tokio::test]
async fn 快照模型按轮级档位定型_low轮取低档high轮取高档() {
    let env = DualEnv::new("model-level");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "双档供应");
    seed_sdk_instance(&env, "双档实例", Some(provider_id));
    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let store = stores.for_root(&env.root()).expect("for_root 应成功");

    let running = composed
        .begin(
            SessionRef::New,
            "低档快照一轮".to_owned(),
            SessionCtx {
                model_level: ModelLevel::Low,
                ..ctx(&env.root())
            },
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session = store
        .find_session(&running.session_id)
        .expect("find_session 应成功")
        .expect("New 建会话行");
    assert_eq!(
        session.config_snapshot.model,
        Some("m-low".to_owned()),
        "Low 档轮快照取 provider low 档（该轮实际选型定型）"
    );

    let running = composed
        .begin(
            SessionRef::New,
            "高档快照一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session = store
        .find_session(&running.session_id)
        .expect("find_session 应成功")
        .expect("New 建会话行");
    assert_eq!(
        session.config_snapshot.model,
        Some("m-high".to_owned()),
        "High 档轮（缺省档位）快照取 provider high 档"
    );
}

#[tokio::test]
async fn 显式cli实例解析_逐字拒收退役文案且零落库() {
    let env = DualEnv::new("explicit-cli");
    let cli_id = preset_cli_instance(&env, 41, "命令行实例", false);
    let stores = env.stores();

    let error = err_of(compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        Some(cli_id),
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    ));

    assert_eq!(
        error, CLI_TENANT_RETIRED,
        "显式路径对 engine: Cli 实例逐字拒收（AC-4），实际: {error}"
    );
    // 拒收不落库不静默回退（不构造引擎）
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    assert!(
        store
            .list_sessions(None, None,)
            .expect("清单应成功")
            .is_empty(),
        "拒收零落库"
    );
}

#[test]
fn 缺省发起默认实例为存量cli_同臂同文案拒且不清默认标记零落库() {
    let env = DualEnv::new("default-cli");
    let cli_id = preset_cli_instance(&env, 42, "默认命令行实例", true);
    let stores = env.stores();

    let error = err_of(compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    ));

    assert_eq!(
        error, CLI_TENANT_RETIRED,
        "缺省路径同臂同文案（AC-5 缺省发起半边），实际: {error}"
    );
    // 不清 workspace 默认选择、零数据写入（拒收先于任何写面）
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    assert_eq!(
        store.default_agent_instance_id().expect("默认解析应成功"),
        Some(cli_id),
        "存量默认 cli 选择原样在库（拒收不清）"
    );
    assert!(
        store
            .list_sessions(None, None,)
            .expect("清单应成功")
            .is_empty(),
        "拒收零落库"
    );
}

#[test]
fn 空库缺省解析err引导管理页且零落库() {
    let env = DualEnv::new("no-default");
    let stores = env.stores();

    let error = err_of(compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    ));

    assert!(
        error.contains("默认 agent") && error.contains("/agents"),
        "Err 文案含管理页引导语义（显式 Err 不静默），实际: {error}"
    );
    // 解析失败不落库：workspace 库无会话行（组合根先解析后建行）
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    assert!(
        store
            .list_sessions(None, None,)
            .expect("清单应成功")
            .is_empty(),
        "解析失败零落库"
    );
}

#[test]
fn 显式不存在agent的id解析err携id记因() {
    let env = DualEnv::new("agent-404");
    let stores = env.stores();

    let error = err_of(compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        Some(404),
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    ));
    assert!(error.contains("404"), "Err 携 id 记因，实际: {error}");
}

#[tokio::test]
async fn provider引用完整性守卫使悬空成因不可达_解析照常成功() {
    let env = DualEnv::new("provider-causes");
    let stores = env.stores();

    // resolve 单点的「引用 provider 不存在」分支为存量数据兜底：store 写入口
    // 以引用完整性守卫（provider 被引用禁止删除）使悬空状态经真库 API 不可达
    let provider_id = seed_provider(stores, "被引用供应");
    seed_sdk_instance(&env, "引用实例", Some(provider_id));

    let removed = stores.global().remove_agent_provider(provider_id);
    let error = match removed {
        Err(error) => error,
        Ok(_) => panic!("被引用 provider 删除必须被守卫拦截"),
    };
    assert!(
        error.to_string().contains("禁止删除"),
        "引用完整性守卫记因（悬空成因不可达的不变式半边），实际: {error}"
    );

    // provider 完好在库：解析照常成功（默认实例可发起）
    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("provider 完好时缺省解析应成功");
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let running = composed
        .begin(
            SessionRef::New,
            "引用完好一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session = store
        .find_session(&running.session_id)
        .expect("find_session 应成功")
        .expect("New 建会话行");
    assert_eq!(
        session.config_snapshot.model,
        Some("m-high".to_owned()),
        "provider 完好时 high 档模型组装照常"
    );
}

// ---------------------------------------------------------------------------
// Continue 快照校验三形态 + 通过形态
// ---------------------------------------------------------------------------

#[tokio::test]
async fn continue快照校验通过时begin成功且会话行不重复建() {
    let env = DualEnv::new("continue-ok");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "续话供应");
    seed_sdk_instance(&env, "续话实例", Some(provider_id));
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    seed_sdk_session(&store, "ses-continue-ok", Some("sdk-11-1727000000001"));
    seed_transcript(&store, "ses-continue-ok");

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::Continue {
                id: "ses-continue-ok".to_owned(),
            },
            "续会话一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("快照一致且 remote 在场 → 校验通过");

    // 双 id 回供：沿用既有会话行（begin 同步段不再 create_session）
    assert_eq!(running.session_id, "ses-continue-ok");
    // 轮行照开（begin_turn 落 running 初值行）
    let summaries = store.list_sessions(None, None).expect("清单应成功");
    assert_eq!(summaries.len(), 1, "不重复建会话行");
    assert_eq!(summaries[0].turns.len(), 1, "轮行已开");
    assert_eq!(
        summaries[0].turns[0].status,
        agent::AgentRunStatus::Running,
        "running 初值"
    );
}

#[test]
fn continue会话不存在时显式失败() {
    let env = DualEnv::new("continue-404");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "续话404供应");
    seed_sdk_instance(&env, "续话404实例", Some(provider_id));

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let error = err_of(composed.begin(
        SessionRef::Continue {
            id: "ses-404".to_owned(),
        },
        "续一轮".to_owned(),
        ctx(&env.root()),
        debug_provenance(),
    ));
    assert!(
        error.contains("会话不存在") && error.contains("ses-404"),
        "会话缺失成因显式失败（AC-3 显式半边），实际: {error}"
    );
}

#[test]
fn continue跨引擎续会话被快照比对拒绝() {
    let env = DualEnv::new("cross-engine");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "跨引擎供应");
    seed_sdk_instance(&env, "跨引擎实例", Some(provider_id));
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    // cli 产出的会话以 sdk 解析 Continue：快照 engine ≠ 解析 kind
    let cli_session = SessionRecord {
        id: "ses-cli-made".to_owned(),
        engine_session_id: Some("s-cli-1".to_owned()),
        config_snapshot: SessionConfigSnapshot {
            engine: AgentEngineKind::Cli,
            agent_instance_id: None,
            model: None,
            permission_mode: AgentPermissionMode::BypassPermissions,
        },
        source: "debug".to_owned(),
        source_ref: None,
        created_at: 1727000000000,
        updated_at: 1727000000000,
    };
    store
        .create_session(&cli_session)
        .expect("落 cli 快照会话行");

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let error = err_of(composed.begin(
        SessionRef::Continue {
            id: "ses-cli-made".to_owned(),
        },
        "跨引擎续一轮".to_owned(),
        ctx(&env.root()),
        debug_provenance(),
    ));
    assert!(
        error.contains("非当前引擎产出"),
        "跨引擎拒绝显式（本期一律拒绝），实际: {error}"
    );
}

#[tokio::test]
async fn continue未开轮会话首轮放行并定型快照() {
    let env = DualEnv::new("unstarted-first-turn");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "首轮供应");
    seed_sdk_instance(&env, "首轮实例", Some(provider_id));
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    // 未开轮：无引擎句柄（建档预建空会话形态）
    seed_sdk_session(&store, "ses-fresh", None);

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::Continue {
                id: "ses-fresh".to_owned(),
            },
            "首轮提问".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("未开轮会话首轮应放行");
    assert_eq!(running.session_id, "ses-fresh", "沿用预建会话 id（非新铸）");

    // 快照定型：占位快照被本轮真实装配覆写（engine / permission 两面）
    let stamped = store
        .find_session("ses-fresh")
        .expect("读会话")
        .expect("会话在库");
    assert_eq!(
        stamped.config_snapshot.engine,
        store::AgentEngineKind::Sdk,
        "快照定型为本轮解析引擎"
    );
}

/// 未开轮判定收紧：**开过轮但句柄未上报**的会话不算未开轮——不走未开轮
/// 首轮放行（快照不重定型），续会话治理照走且 `prior_handle` 以 None 透传
/// 照常续接（DD2 硬门槛退役，句柄缺失不再显式 Err）。
#[tokio::test]
async fn continue已开轮但句柄未上报仍走续会话治理() {
    let env = DualEnv::new("ran-no-handle");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "缺柄供应");
    seed_sdk_instance(&env, "缺柄实例", Some(provider_id));
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    // 无引擎句柄，但已有轮行（开过轮）
    seed_sdk_session(&store, "ses-ran", None);
    store
        .begin_agent_turn("ses-ran", 1727000000000)
        .expect("开轮行");

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::Continue {
                id: "ses-ran".to_owned(),
            },
            "续一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("缺句柄不再硬拒（DD2）：prior_handle 透传 None 照常续接");

    // 已开轮 → 不走未开轮首轮放行：既有快照原样保留（不重定型）
    let session = store
        .find_session("ses-ran")
        .expect("find_session 应成功")
        .expect("续接沿用既有会话行");
    assert_eq!(
        session.engine_session_id, None,
        "留痕列不被回写（prior_handle 透传不加工）"
    );
    assert_eq!(
        session.config_snapshot.agent_instance_id, None,
        "已开轮不走未开轮放行：快照不被本轮装配覆写"
    );
    let summaries = store.list_sessions(None, None).expect("清单应成功");
    assert_eq!(summaries.len(), 1, "不重复建会话行");
    assert_eq!(summaries[0].turns.len(), 2, "既有轮行之上续轮行照开");
    drop(running);
}

#[tokio::test]
async fn 续会话缺引擎句柄不再硬拒_prior_handle透传none照常续接() {
    // AC-6 主锚：`engine_session_id` 缺失不再触发「会话缺少引擎句柄」硬门槛
    // ——`prior_handle` 以 Option 原样透传（None），续会话照常发起
    let env = DualEnv::new("remote-missing");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "句柄缺失供应");
    seed_sdk_instance(&env, "句柄缺失实例", Some(provider_id));
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    seed_sdk_session(&store, "ses-no-remote", None);
    seed_transcript(&store, "ses-no-remote");

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::Continue {
                id: "ses-no-remote".to_owned(),
            },
            "续一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("缺引擎句柄不再硬拒（AC-6）：prior_handle 透传 None 照常续接");

    // 留痕保留：engine_session_id 不被 begin 回写（透传不加工不校验）
    let session = store
        .find_session("ses-no-remote")
        .expect("find_session 应成功")
        .expect("续接沿用既有会话行");
    assert_eq!(
        session.engine_session_id, None,
        "prior_handle None 透传，留痕列不被回写"
    );
    let summaries = store.list_sessions(None, None).expect("清单应成功");
    assert_eq!(summaries.len(), 1, "不重复建会话行");
    assert_eq!(summaries[0].turns.len(), 1, "续轮行照开");
    drop(running);
}

// ---------------------------------------------------------------------------
// 装配产物组合（sink/query/门面/内核真实装配：begin_turn/drive 可直接驱动）
// ---------------------------------------------------------------------------

#[tokio::test(start_paused = true)]
async fn 装配产物真实驱动_sdk轮失败收敛且会话行轮行转录齐落库() {
    let env = DualEnv::new("drive-real");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "驱动供应");
    seed_sdk_instance(&env, "驱动实例", Some(provider_id));

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");

    let running = composed
        .begin(
            SessionRef::New,
            "装配产物驱动一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: "debug".to_owned(), // provenance source 缺省 debug 承接
                source_ref: None,
            },
        )
        .expect("begin 应成功");
    let session_id = running.session_id.clone();

    // 拒连端点一轮一命：重试护栏逐次留痕后耗尽失败收敛（paused 时钟快进）
    let outcome = running.drive(|_output| {}).await;

    assert_eq!(
        outcome.status,
        agent::AgentRunStatus::Failed,
        "sdk 轮拒连端点以 api_error 失败收敛"
    );
    // sink 真实装配：会话行 + 轮行 + 转录齐落库；provenance debug 承接
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let summaries = store.list_sessions(None, None).expect("清单应成功");
    assert_eq!(summaries.len(), 1);
    assert_eq!(
        summaries[0].row.provenance.source, "debug",
        "debug 缺省承接"
    );
    assert_eq!(summaries[0].turns.len(), 1);
    assert_eq!(summaries[0].turns[0].status, agent::AgentRunStatus::Failed);
    // query 真实装配：转录重放含 api_error 收敛事件
    let transcript = store.list_session_events(&session_id).expect("转录应成功");
    assert!(
        matches!(
            &transcript.last().expect("非空").kind,
            agent::AgentEventKind::TurnDone { subtype, is_error: true, .. } if subtype == "api_error"
        ),
        "转录末条为失败收敛事件，实际: {:?}",
        transcript.last()
    );
}

#[tokio::test]
async fn 装配产物含查询面_continue校验经真实库行成立() {
    let env = DualEnv::new("query-assemble");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "查询面供应");
    seed_sdk_instance(&env, "查询面实例", Some(provider_id));
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    seed_sdk_session(&store, "ses-query", Some("sdk-77"));
    seed_transcript(&store, "ses-query");

    // ComposedTurn 产物即真实装配（query 直查 store 行 → 校验通过形态复用）
    let composed: ComposedTurn = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    composed
        .begin(
            SessionRef::Continue {
                id: "ses-query".to_owned(),
            },
            "查询面续一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("真实查询面装配的 Continue 校验应通过");
}

/// 预置仅注册 AgentInstanceRecord 的存量全局库并写入「engine=sdk 且
/// provider_id=None」实例（native_db 裸构造绕过 store 写入口守卫——该形态为
/// 存量数据兜底，resolve 单点缺 provider 分支的唯一可达面）。
fn preset_global_with_providerless_sdk_instance(path: &Path, name: &str) {
    let mut models = Models::new();
    models
        .define::<store::AgentInstanceRecord>()
        .expect("定义 AgentInstanceRecord 失败");
    let db = Builder::new()
        .create(&models, path)
        .expect("预置存量全局库失败");
    let rw = db.rw_transaction().expect("开启写事务失败");
    let instance = store::AgentInstanceRecord::new(name.to_owned(), AgentEngineKind::Sdk, None);
    rw.insert(instance)
        .expect("写入缺 provider 的 sdk 实例失败");
    rw.commit().expect("提交预置事务失败");
}

#[test]
fn sdk实例缺provider_id的存量形态解析err引导管理页() {
    let env = DualEnv::new("provider-missing");
    // 存量全局库直接落打开点路径（WorkspaceStores::open 即读该文件）
    preset_global_with_providerless_sdk_instance(
        &env.data_root.path().join("desktop-global.redb"),
        "存量实例",
    );
    let stores = env.stores();
    // 该存量实例（id=0）即当前 workspace 默认
    env.store()
        .set_default_agent_instance_id(0)
        .expect("置默认实例 fixture");

    let error = err_of(compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    ));

    assert!(
        error.contains("未配置 provider") && error.contains("/agents"),
        "缺 provider_id 成因显式 Err 引导管理页修正，实际: {error}"
    );
    // 解析失败零落库（不静默回退 CLI）
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    assert!(
        store
            .list_sessions(None, None,)
            .expect("清单应成功")
            .is_empty(),
        "解析失败零落库"
    );
}

// ---------------------------------------------------------------------------
// resolve Sdk 臂 context_length 透传（AC-9 组合根接线唯一触点）
// ---------------------------------------------------------------------------

#[test]
fn resolve_sdk臂透传provider的context_length() {
    let env = DualEnv::new("ctx-window");
    let stores = env.stores();
    let provider_id = seed_provider_with_context_length(stores, "窗长供应", Some(200_000));
    let instance_id = seed_sdk_instance(&env, "窗长实例", Some(provider_id));

    // 解析单点产物（compose_test 为 compose 子模块，可考私有解析产物）：
    // context_window == Some(200_000)，其余装配面不变
    let resolved =
        match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
            Ok(resolved) => resolved,
            Err(error) => panic!("解析应成功: {error}"),
        };
    assert_eq!(
        resolved.context_window,
        Some(200_000),
        "provider context_length 原样旁路（不落缺省字面）"
    );
    assert!(
        matches!(resolved.kind, crate::EngineKind::Sdk),
        "kind 装配面不变"
    );
    assert_eq!(resolved.config.model_high, "m-high", "high 档模型装配不变");
    assert_eq!(resolved.config.model_low, "m-low", "low 档模型装配不变");
    assert_eq!(resolved.config.base_url, "http://127.0.0.1:9/v1");
    assert_eq!(resolved.config.api_key, "sk-compose");
}

#[test]
fn resolve_provider缺列时透传none不落128k字面() {
    let env = DualEnv::new("ctx-none");
    let stores = env.stores();
    // seed_provider 固定 context_length = None（含 V1 升级读入的旧记录形态）
    let provider_id = seed_provider(stores, "缺列供应");
    let instance_id = seed_sdk_instance(&env, "缺列实例", Some(provider_id));

    let resolved =
        match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
            Ok(resolved) => resolved,
            Err(error) => panic!("解析应成功: {error}"),
        };
    assert_eq!(
        resolved.context_window, None,
        "缺列透传 None（缺省启发式归 ContextDefense::resolve，组合根不落 128_000 字面）"
    );
}

#[test]
fn resolve_cli臂逐字拒收退役文案() {
    let env = DualEnv::new("ctx-cli");
    let cli_id = preset_cli_instance(&env, 43, "cli窗长实例", false);
    let stores = env.stores();

    let error = err_of(super::resolve_agent_engine(
        stores,
        env.store().as_ref(),
        Some(cli_id),
    ));

    assert_eq!(
        error, CLI_TENANT_RETIRED,
        "解析单点对 engine: Cli 实例显式拒收（不构造引擎、不静默回退），实际: {error}"
    );
}

// ---------------------------------------------------------------------------
// store 注入化拆参（design D8 / AC-6）：store 半边唯一入口 = 注入参
// ---------------------------------------------------------------------------

/// 注入实例消费：以 `for_root(rootA)` 预解析实例注入 → `composed.begin(...)`
/// 落会话行 / 轮行于**注入实例**（注入 store 的 list_sessions 可查）；异根
/// rootB 库零行——store 半边唯一入口是注入参（cwd / rootB 不触发第二处库解
/// 析；worktree 路径在类型上不可能进入库解析）。
#[tokio::test(start_paused = true)]
async fn 注入实例消费_会话行轮行落注入库且异根库零行() {
    let env = DualEnv::new("inject-isolation");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "注入消费供应");
    let sdk_id = seed_sdk_instance(&env, "注入消费实例", Some(provider_id));
    let root_b = tempfile::Builder::new()
        .prefix("compose-test-inject-other-root-")
        .tempdir()
        .expect("创建异根临时目录失败");
    let root_b_str = root_b.path().to_string_lossy().into_owned();

    // 注入实例 = for_root(rootA) 预解析（命令层装配同构）
    let injected = env.store();
    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        std::sync::Arc::clone(&injected),
        Some(sdk_id),
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");

    let running = composed
        .begin(
            SessionRef::New,
            "注入实例消费验证".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let outcome = running.drive(|_output| {}).await;

    assert_eq!(
        outcome.status,
        agent::AgentRunStatus::Failed,
        "sdk 拒连端点失败收敛（落库面不受收敛形态影响）"
    );

    // 注入实例：会话行 + 轮行在场（begin 即落库，逐字段可查）
    let summaries = injected
        .list_sessions(None, None)
        .expect("注入库清单应成功");
    assert_eq!(summaries.len(), 1, "会话行落注入实例");
    let row = &summaries[0].row;
    assert_eq!(
        row.provenance.source, "debug",
        "provenance source 逐字段一致"
    );
    assert_eq!(summaries[0].turns.len(), 1, "轮行落注入实例");
    assert_eq!(
        summaries[0].turns[0].status,
        agent::AgentRunStatus::Failed,
        "轮行状态逐字段一致"
    );

    // 异根 rootB 库零行（注入参是 store 半边唯一入口——cwd / 其他 root 不产
    // 生第二处落库；for_root(rootB) 实例化亦零行）
    let other = stores
        .for_root(&root_b_str)
        .expect("异根 for_root 应成功（实例化本身合法）");
    let other_summaries = other.list_sessions(None, None).expect("异根库清单应成功");
    assert!(
        other_summaries.is_empty(),
        "异根库零行（store 半边唯一入口 = 注入参）"
    );
}

// ---------------------------------------------------------------------------
// begin() 载荷断言装置：kernel 端口（sink）与 runner 端口均以记录型假件注入
// （trait 假件为显式注入依赖的测试侧替身）——prior_handle / config_snapshot
// 载荷与「跨引擎 Err 时 kernel 零调用」经假件调用面直读；store 半边仍为
// 真库实例（Continue 校验寻址）。
// ---------------------------------------------------------------------------

/// 记录型假 runner：捕获 `open_session` 的 `prior_handle` 与 `injections` 载荷
/// （注入面装配断言缝），返回最小 `AgentSession`（观测 / 提问通道即弃——本节
/// 用例只走 begin 同步段）。
struct RecordingRunner {
    prior_handles: Mutex<Vec<Option<String>>>,
    injections_captured: Mutex<Vec<agent::SessionInjections>>,
}

impl RecordingRunner {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            prior_handles: Mutex::new(Vec::new()),
            injections_captured: Mutex::new(Vec::new()),
        })
    }

    /// 已捕获的 prior_handle 序列（按调用序）。
    fn captured(&self) -> Vec<Option<String>> {
        self.prior_handles.lock().expect("捕获锁不可中毒").clone()
    }

    /// 已捕获的 injections 序列（按调用序）。
    fn captured_injections(&self) -> Vec<agent::SessionInjections> {
        self.injections_captured
            .lock()
            .expect("捕获锁不可中毒")
            .clone()
    }
}

impl AgentRunner for RecordingRunner {
    fn open_session(&self, open: SessionOpen) -> Result<AgentSession, AgentStartError> {
        self.prior_handles
            .lock()
            .expect("捕获锁不可中毒")
            .push(open.prior_handle);
        self.injections_captured
            .lock()
            .expect("捕获锁不可中毒")
            .push(open.injections.clone());
        let (observation_tx, observation_rx) = mpsc::channel(4);
        let (question_tx, question_rx) = mpsc::channel(4);
        drop(observation_tx);
        drop(question_rx);
        let (steer_tx, _steer_rx) = tokio::sync::mpsc::unbounded_channel();
        Ok(AgentSession {
            observations: observation_rx,
            questions: question_tx,
            steers: steer_tx,
            handle: RunHandle::default(),
        })
    }
}

/// 记录型假 sink：`SessionSink` 端口调用计数 + `create_session` 载荷捕获。
struct RecordingSink {
    created: Mutex<Vec<agent::NewSessionRow>>,
    begin_turns: AtomicUsize,
}

impl RecordingSink {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            created: Mutex::new(Vec::new()),
            begin_turns: AtomicUsize::new(0),
        })
    }

    /// 已捕获的建行载荷（按调用序）。
    fn created_rows(&self) -> Vec<agent::NewSessionRow> {
        self.created.lock().expect("捕获锁不可中毒").clone()
    }
}

impl agent::SessionSink for RecordingSink {
    fn create_session(&self, session: &agent::NewSessionRow) -> Result<(), String> {
        self.created
            .lock()
            .expect("捕获锁不可中毒")
            .push(session.clone());
        Ok(())
    }

    fn begin_turn(&self, _session_id: &str, _started_at: i64) -> Result<i64, String> {
        Ok(self.begin_turns.fetch_add(1, Ordering::Relaxed) as i64 + 1)
    }

    fn next_seq(&self, _session_id: &str) -> Result<u64, String> {
        Ok(0)
    }

    fn append_sealed(&self, _session_id: &str, _event: &agent::AgentEvent) -> Result<(), String> {
        Ok(())
    }

    fn finish_turn(&self, _turn_id: i64, _outcome: &agent::TurnOutcome) -> Result<(), String> {
        Ok(())
    }

    fn bind_remote_session(
        &self,
        _session_id: &str,
        _remote: &str,
        _updated_at: i64,
    ) -> Result<(), String> {
        Ok(())
    }
}

/// 以假件装配 `ComposedTurn`（compose 子模块可直触私有字段——测试侧装配缝；
/// store 半边仍为真库实例）。
fn composed_with_fakes(
    store: std::sync::Arc<store::Store>,
    runner: Arc<RecordingRunner>,
    sink: Arc<RecordingSink>,
    models: Option<(String, String)>,
    agent_instance_id: i64,
) -> ComposedTurn {
    ComposedTurn {
        kernel: SessionKernel::new(
            sink,
            Arc::new(StopRegistry::new()),
            Arc::new(SessionStreamRegistry::new()),
            Arc::new(agent::AskRegistry::default()),
            Arc::new(agent::SteerRegistry::default()),
        ),
        runner,
        query: Arc::new(StoreQuery::new(store)),
        store_kind: AgentEngineKind::Sdk,
        models,
        agent_instance_id,
        app_version: TEST_APP_VERSION.to_owned(),
    }
}

#[tokio::test]
async fn prior_handle透传四形态_句柄原样与none缺省与new恒none() {
    let env = DualEnv::new("prior-handle");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let long_handle = format!("sdk-{}", "句".repeat(1100));
    seed_sdk_session(&store, "ses-handle-empty", Some(""));
    seed_sdk_session(&store, "ses-handle-long", Some(&long_handle));
    seed_sdk_session(&store, "ses-handle-weird", Some("句柄\n零\u{0}字符😀"));
    seed_sdk_session(&store, "ses-handle-none", None);

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = composed_with_fakes(
        store,
        Arc::clone(&runner),
        Arc::clone(&sink),
        Some(("m-high".to_owned(), "m-low".to_owned())),
        71,
    );

    // 续会话句柄四形态：Some("") / 超长 / 特殊字符原样透传（Option 透传不
    // 校验不加工），None 缺省透传（AC-6 硬门槛退役的载荷面）
    for id in [
        "ses-handle-empty",
        "ses-handle-long",
        "ses-handle-weird",
        "ses-handle-none",
    ] {
        composed
            .begin(
                SessionRef::Continue { id: id.to_owned() },
                "续一轮".to_owned(),
                ctx(&env.root()),
                debug_provenance(),
            )
            .unwrap_or_else(|e| panic!("续会话 {id} 应成功: {e}"));
    }
    // New：prior_handle 恒 None
    composed
        .begin(
            SessionRef::New,
            "新会话一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("New 应成功");

    assert_eq!(
        runner.captured(),
        vec![
            Some(String::new()),
            Some(long_handle),
            Some("句柄\n零\u{0}字符😀".to_owned()),
            None,
            None,
        ],
        "prior_handle 四形态原样透传（Some 三边界不加工 / None 缺省 / New 恒 None）"
    );
    assert_eq!(
        sink.begin_turns.load(Ordering::Relaxed),
        5,
        "五次 begin 均开轮（透传不拦截）"
    );
}

#[tokio::test]
#[allow(non_snake_case)]
async fn 快照组装携agentInstanceId与定型双面_json线键camel_case() {
    let env = DualEnv::new("snapshot-key");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = composed_with_fakes(
        store,
        Arc::clone(&runner),
        Arc::clone(&sink),
        Some(("m-high".to_owned(), "m-low".to_owned())),
        i64::MAX,
    );

    composed
        .begin(
            SessionRef::New,
            "高档一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    composed
        .begin(
            SessionRef::New,
            "低档一轮".to_owned(),
            SessionCtx {
                model_level: ModelLevel::Low,
                ..ctx(&env.root())
            },
            debug_provenance(),
        )
        .expect("begin 应成功");

    let created = sink.created_rows();
    assert_eq!(created.len(), 2, "恰两轮 create_session");
    let high = &created[0].config_snapshot;
    assert_eq!(
        high["engine"],
        serde_json::json!("sdk"),
        "快照 engine 定型双面保留（DD9）"
    );
    assert_eq!(
        high["agentInstanceId"],
        serde_json::json!(i64::MAX),
        "实例外键恒在（DD8 / AC-7）——i64::MAX 经 serde 数值不失真"
    );
    assert_eq!(high["model"], serde_json::json!("m-high"), "High 档取 high");
    assert_eq!(
        high["permissionMode"],
        serde_json::json!("bypassPermissions"),
        "permissionMode 零变化"
    );
    let low = &created[1].config_snapshot;
    assert_eq!(low["model"], serde_json::json!("m-low"), "Low 档取 low");
    assert_eq!(
        low["agentInstanceId"],
        serde_json::json!(i64::MAX),
        "档位定型不影响实例外键"
    );
}

#[tokio::test]
async fn models装配为none时快照model为null且实例外键int边界serde不失真() {
    // DD9 死臂载荷：models: None（Cli 死臂映射形态）经假件装配直驱——快照
    // model: null 照常、agentInstanceId 恒 Some（不因无模型装配而漏键）；实例
    // id int 边界（0 / -1 / i64::MAX）经 serde 数值不失真（DD8 / AC-7 边界行）
    let env = DualEnv::new("models-none");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();

    for instance_id in [0_i64, -1, i64::MAX] {
        let composed = composed_with_fakes(
            std::sync::Arc::clone(&store),
            Arc::clone(&runner),
            Arc::clone(&sink),
            None,
            instance_id,
        );
        composed
            .begin(
                SessionRef::New,
                "无模型装配一轮".to_owned(),
                ctx(&env.root()),
                debug_provenance(),
            )
            .expect("begin 应成功");
    }

    let created = sink.created_rows();
    assert_eq!(created.len(), 3, "三边界实例 id 各恰一轮 create_session");
    for (index, instance_id) in [0_i64, -1, i64::MAX].into_iter().enumerate() {
        let snapshot = &created[index].config_snapshot;
        assert_eq!(
            snapshot["model"],
            serde_json::Value::Null,
            "model: null 照常出线"
        );
        assert_eq!(
            snapshot["agentInstanceId"],
            serde_json::json!(instance_id),
            "agentInstanceId 恒 Some 且 {instance_id} 经 serde 数值不失真"
        );
    }
}

#[tokio::test]
async fn 跨引擎续会话前置拒_零sink调用零runner开面() {
    // AC-4「存量 cli 会话续接显式失败」+ DD10 门序：跨引擎校验先于 prior_handle
    // 透传与 kernel.begin_turn——前置 Err 不落库不推流（kernel 假件零调用计数）
    let env = DualEnv::new("cross-engine-fake");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    store
        .create_session(&SessionRecord {
            id: "ses-cli-made-fake".to_owned(),
            engine_session_id: Some("s-cli-1".to_owned()),
            config_snapshot: SessionConfigSnapshot {
                engine: AgentEngineKind::Cli,
                agent_instance_id: None,
                model: None,
                permission_mode: AgentPermissionMode::BypassPermissions,
            },
            source: "debug".to_owned(),
            source_ref: None,
            created_at: 1727000000000,
            updated_at: 1727000000000,
        })
        .expect("落存量 cli 会话行");
    seed_transcript(&store, "ses-cli-made-fake");

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = composed_with_fakes(
        store,
        Arc::clone(&runner),
        Arc::clone(&sink),
        Some(("m-high".to_owned(), "m-low".to_owned())),
        74,
    );

    let error = err_of(composed.begin(
        SessionRef::Continue {
            id: "ses-cli-made-fake".to_owned(),
        },
        "跨引擎续一轮".to_owned(),
        ctx(&env.root()),
        debug_provenance(),
    ));
    assert!(
        error.contains("非当前引擎产出"),
        "存量 cli 会话续接显式失败（AC-4 落点），实际: {error}"
    );
    assert_eq!(
        runner.captured(),
        Vec::<Option<String>>::new(),
        "门序保持：跨引擎校验先于 prior_handle 透传（runner 零开面）"
    );
    assert_eq!(
        sink.begin_turns.load(Ordering::Relaxed),
        0,
        "kernel 零调用：不开轮行"
    );
    assert!(sink.created_rows().is_empty(), "kernel 零调用：不建会话行");

    // AC-4「会话列表 / 转录照常可读」（R5 呈现兜底）：拒收零落库不推流之外，
    // 存量 cli 会话的读面零改动——session_query 侧单查与转录重放照常可读
    let detail = composed
        .query
        .find_session_detail("ses-cli-made-fake")
        .expect("存量 cli 会话单查照常可读");
    assert_eq!(
        detail.row.id, "ses-cli-made-fake",
        "存量 cli 会话行读面零改动"
    );
    let transcript = composed
        .query
        .transcript("ses-cli-made-fake")
        .expect("存量 cli 会话转录重放照常可读");
    assert_eq!(
        transcript.len(),
        2,
        "密封转录原样可读（呈现兜底不受拒收影响）"
    );
}

#[tokio::test]
async fn question为str边界三形态透传不加工不panic() {
    let env = DualEnv::new("question-edge");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = composed_with_fakes(
        store,
        Arc::clone(&runner),
        Arc::clone(&sink),
        Some(("m-high".to_owned(), "m-low".to_owned())),
        75,
    );

    for question in [
        String::new(),
        format!("超长一轮{}", "长".repeat(1100)),
        "多行\n提问\u{0}含零宽😀".to_owned(),
    ] {
        composed
            .begin(
                SessionRef::New,
                question,
                ctx(&env.root()),
                debug_provenance(),
            )
            .expect("question str 边界透传不加工（begin 成立即受理）");
    }
    assert_eq!(
        sink.begin_turns.load(Ordering::Relaxed),
        3,
        "三形态均开轮（透传不拦截不 panic）"
    );
}

#[test]
fn 显式agent_id边界零与负数与i64max均miss记因() {
    let env = DualEnv::new("agent-edge");
    let stores = env.stores();
    for id in [0_i64, -1, i64::MAX] {
        let error = err_of(compose_turn(
            stores,
            Arc::new(StopRegistry::new()),
            Arc::new(SessionStreamRegistry::new()),
            Arc::new(agent::AskRegistry::default()),
            Arc::new(agent::SteerRegistry::default()),
            env.store(),
            Some(id),
            Path::new(&env.root()),
            None,
            None,
            TEST_APP_VERSION,
        ));
        assert!(
            error.contains("agent 不存在") && error.contains(&id.to_string()),
            "miss 走既有「agent 不存在」分支携 id 记因，实际: {error}"
        );
    }
}

#[test]
fn 续会话id边界空串与超长与特殊字符均走会话不存在分支不panic() {
    let env = DualEnv::new("session-id-edge");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "边界供应");
    seed_sdk_instance(&env, "边界实例", Some(provider_id));
    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    for id in [
        "".to_owned(),
        format!("ses-{}", "超".repeat(1100)),
        "特殊\u{0}字符😀\n会话".to_owned(),
    ] {
        let error = err_of(composed.begin(
            SessionRef::Continue { id: id.clone() },
            "边界续一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        ));
        assert!(
            error.contains("会话不存在"),
            "miss 走「会话不存在」分支不 panic，实际: {error}"
        );
    }
}

#[tokio::test]
async fn 新会话快照携实例id_缺省与显式路径同填some() {
    let env = DualEnv::new("snapshot-instance");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "快照供应");
    let sdk_id = seed_sdk_instance(&env, "快照实例", Some(provider_id));
    let store = stores.for_root(&env.root()).expect("for_root 应成功");

    // 显式路径：快照携实例 id（DD8）
    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        Some(sdk_id),
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("显式解析应成功");
    let running = composed
        .begin(
            SessionRef::New,
            "显式路径一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session = store
        .find_session(&running.session_id)
        .expect("find_session 应成功")
        .expect("New 建会话行");
    assert_eq!(
        session.config_snapshot.agent_instance_id,
        Some(sdk_id),
        "显式路径快照携实例 id"
    );
    let json = serde_json::to_value(&session.config_snapshot).expect("快照序列化应成功");
    assert_eq!(
        json["agentInstanceId"],
        serde_json::json!(sdk_id),
        "serde 线键 agentInstanceId camelCase 出线"
    );
    drop(running);

    // 缺省路径：同经 resolve 取实例、同填 Some
    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("缺省解析应成功");
    let running = composed
        .begin(
            SessionRef::New,
            "缺省路径一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session = store
        .find_session(&running.session_id)
        .expect("find_session 应成功")
        .expect("New 建会话行");
    assert_eq!(
        session.config_snapshot.agent_instance_id,
        Some(sdk_id),
        "缺省路径同填 Some（同经 resolve 单点取实例）"
    );
    drop(running);
}

// ---------------------------------------------------------------------------
// auto-named-explore：begin 按 provenance.source 装配注入（explore 六工具 +
// Explore 枚举，其余 default）
// ---------------------------------------------------------------------------

use crate::sdk::mount::{DB_QUERY_TOOL, DB_TABLES_TOOL, EXPLORE_NOTE_TOOL, TOOL_NAMES};

/// explore 来源装配（正向）：`begin(source = "explore")` → 捕获的
/// `TurnRequest.injections.tools` = 六名（无 `write`、序同 `TOOL_NAMES`）+
/// 名字清单含 `create_explore_note`。
#[tokio::test]
async fn explore来源begin装配六工具收窄加explore枚举() {
    let env = DualEnv::new("explore-assemble");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = composed_with_fakes(
        store,
        Arc::clone(&runner),
        Arc::clone(&sink),
        Some(("m-high".to_owned(), "m-low".to_owned())),
        81,
    );

    composed
        .begin(
            SessionRef::New,
            "explore 装配一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: "explore".to_owned(),
                source_ref: None,
            },
        )
        .expect("explore 来源 begin 应成功");

    let captured = runner.captured_injections();
    assert_eq!(captured.len(), 1, "恰一轮捕获");
    let injections = &captured[0];
    assert_eq!(
        injections.tools.as_ref().expect("tools 在场").as_slice(),
        &[
            "read".to_owned(),
            "grep".to_owned(),
            "glob".to_owned(),
            "ls".to_owned(),
            "edit".to_owned(),
            "bash".to_owned(),
            EXPLORE_NOTE_TOOL.to_owned(),
            DB_TABLES_TOOL.to_owned(),
            DB_QUERY_TOOL.to_owned(),
        ],
        "六名收窄子集 + 专用名 + 两 DB 名（无 write，序同 TOOL_NAMES 保序、专用名与 DB 名尾追加）"
    );
    assert!(
        !injections
            .tools
            .as_ref()
            .expect("tools 在场")
            .iter()
            .any(|name| name == "write"),
        "explore 装配面不含 write（AC-5）"
    );
    assert!(
        injections
            .tools
            .as_ref()
            .expect("tools 在场")
            .iter()
            .any(|name| name == EXPLORE_NOTE_TOOL),
        "名字清单含 create_explore_note（专用工具以名字进清单）"
    );
    assert_eq!(injections.finish, None, "explore 臂无收口档位");
    assert_eq!(
        injections.preamble.as_deref(),
        Some(expected_body(None, &env.root()).as_str()),
        "explore 臂无知识段：快照正文 = 运行版本段（无 AGENT.md）"
    );
}

/// 六名子集校验等价断言：explore 装配产物逐名 ∈ `sdk::tools::TOOL_NAMES`
/// （装配层校验的可达面收窄断言——非法名 `Err` 臂生产不可达的等价收窄）。
#[tokio::test]
async fn explore装配产物逐名都在七通用封闭清单内() {
    let env = DualEnv::new("explore-subset");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = composed_with_fakes(
        store,
        Arc::clone(&runner),
        Arc::clone(&sink),
        Some(("m-high".to_owned(), "m-low".to_owned())),
        82,
    );

    composed
        .begin(
            SessionRef::New,
            "子集校验一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: "explore".to_owned(),
                source_ref: None,
            },
        )
        .expect("begin 应成功");

    let captured = runner.captured_injections();
    let tools = captured[0].tools.as_ref().expect("tools 在场");
    assert_eq!(tools.len(), 9, "六名收窄子集 + 专用名 + 两 DB 名");
    for name in tools {
        assert!(
            TOOL_NAMES.contains(&name.as_str())
                || name == EXPLORE_NOTE_TOOL
                || name == DB_TABLES_TOOL
                || name == DB_QUERY_TOOL,
            "装配名 {name} ∈ 挂载清单（内建七件 ∪ 专用名 ∪ 两 DB 名）"
        );
    }
}

/// 非 explore 来源零变化（AC-7，参数化）：debug / change 系字面量 / 空串 /
/// 未知来源 → injections 恒 default（`None` / `None`）。
#[tokio::test]
async fn 非explore来源begin恒default注入() {
    let env = DualEnv::new("default-sources");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = composed_with_fakes(
        store,
        Arc::clone(&runner),
        Arc::clone(&sink),
        Some(("m-high".to_owned(), "m-low".to_owned())),
        83,
    );

    for source in [
        "debug",
        "change-flow",
        "change",
        "apply-change",
        "",
        "unknown-source",
    ] {
        composed
            .begin(
                SessionRef::New,
                format!("default 来源一轮: {source}"),
                ctx(&env.root()),
                SessionProvenance {
                    source: source.to_owned(),
                    source_ref: None,
                },
            )
            .unwrap_or_else(|e| panic!("来源 {source:?} begin 应成功: {e}"));
        let captured = runner.captured_injections();
        let last = captured.last().expect("本轮捕获");
        // `change` 来源按 role 产名字清单（缺省 role 不影响七内建底座）；
        // 其余来源三字段全 None（ask 位恒显式 Generic）
        let expected_tools = if source == "change" {
            Some(change_arm())
        } else {
            None
        };
        assert_eq!(last.tools, expected_tools, "来源 {source:?} tools 面");
        assert_eq!(last.finish, None, "来源 {source:?} finish = None");
        // 六来源均无知识段：快照正文只剩运行版本段（本环境无 AGENT.md）
        assert_eq!(
            last.preamble.as_deref(),
            Some(expected_body(None, &env.root()).as_str()),
            "来源 {source:?} preamble = 快照正文（无知识段时仅运行版本段）"
        );
        // ask 位逐臂显式置位：change 恒 Flow，其余恒 Generic（任何来源都不落 None）
        let expected_ask = if source == "change" {
            agent::AskMode::Flow
        } else {
            agent::AskMode::Generic
        };
        assert_eq!(
            last.ask,
            Some(expected_ask),
            "来源 {source:?} 的 ask 位（D13：首期无禁用场景）"
        );
    }
    assert_eq!(runner.captured_injections().len(), 6, "六来源各捕获一次");
}

/// 三处字面量同源（compose 与 store 跨 crate 双源断言）：以 store 侧探索
/// 记录会话行的 `source` 字段（`EXPLORE_RUN_SOURCE` 私有字面量的可读投影）
/// 发起 → 命中 explore 装配臂。
#[tokio::test]
async fn store侧explore来源字面量发起命中装配臂() {
    let env = DualEnv::new("dual-source");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");

    // store 侧铸造：占位建档预建的会话行 source 即 EXPLORE_RUN_SOURCE 投影
    let record = store
        .create_explore_record(&env.root(), None)
        .expect("占位建档应成功");
    let session_id = record.session_id.clone().expect("建档回写会话指针");
    let explore_source = store
        .find_session(&session_id)
        .expect("find_session 应成功")
        .expect("会话行在库")
        .source;
    assert_eq!(
        explore_source, "explore",
        "store 侧同源字面量（双源互链锚点）"
    );

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = composed_with_fakes(
        store,
        Arc::clone(&runner),
        Arc::clone(&sink),
        Some(("m-high".to_owned(), "m-low".to_owned())),
        84,
    );

    // 以 store 投影字面量发起 → 命中 explore 装配臂（六名 + Explore）
    composed
        .begin(
            SessionRef::Continue { id: session_id },
            "同源字面量一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: explore_source,
                source_ref: None,
            },
        )
        .expect("同源字面量 begin 应成功");

    let captured = runner.captured_injections();
    assert_eq!(captured.len(), 1);
    assert_eq!(
        captured[0].tools.as_ref().expect("tools 在场").len(),
        9,
        "命中 explore 装配臂（六名收窄 + 专用名 + 两 DB 名）"
    );
    assert!(
        captured[0]
            .tools
            .as_ref()
            .expect("tools 在场")
            .iter()
            .any(|name| name == EXPLORE_NOTE_TOOL),
        "命中 explore 装配臂（名字清单含 create_explore_note）"
    );
}

/// 装配产物真实驱动 explore（组合：compose → pump → loop 下发面，AC-5 端到
/// 端）：compose_turn 带 store 句柄 + explore 来源 + Continue 预建空会话 →
/// 转录首事件 RunStarted.tools 报六工具 + `create_explore_note`。
#[tokio::test(start_paused = true)]
async fn 装配产物真实驱动_explore来源runstarted报六工具加专用工具() {
    let env = DualEnv::new("drive-explore");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "驱动供应explore");
    seed_sdk_instance(&env, "驱动实例explore", Some(provider_id));
    let store = stores.for_root(&env.root()).expect("for_root 应成功");

    // 预建空会话（占位建档同事务回写）→ Continue 首轮
    let record = store
        .create_explore_record(&env.root(), None)
        .expect("占位建档应成功");
    let session_id = record.session_id.clone().expect("建档回写会话指针");

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::Continue {
                id: session_id.clone(),
            },
            "explore 首轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: "explore".to_owned(),
                source_ref: None,
            },
        )
        .expect("begin 应成功");
    drop(running.drive(|_output| {}).await);

    // 转录首事件 RunStarted.tools = 六工具保序 + 专用工具 + ask 工具（下发面单源；
    // ask 为按位追加的基线工具，恒在名单末位）
    let transcript = store.list_session_events(&session_id).expect("转录应成功");
    let agent::AgentEventKind::RunStarted { tools, .. } = &transcript.first().expect("非空").kind
    else {
        panic!("转录首事件应为 RunStarted，实际: {:?}", transcript.first());
    };
    assert_eq!(
        tools,
        &[
            "read".to_owned(),
            "grep".to_owned(),
            "glob".to_owned(),
            "ls".to_owned(),
            "edit".to_owned(),
            "bash".to_owned(),
            EXPLORE_NOTE_TOOL.to_owned(),
            DB_TABLES_TOOL.to_owned(),
            DB_QUERY_TOOL.to_owned(),
            "ask_user_question".to_owned(),
        ],
        "注入经泵铸造与下发链端到端（AC-5 + 两 DB 名 + ask 位 Generic 追加）"
    );
    assert!(!tools.contains(&"write".to_owned()), "explore 面不含 write");
}

/// 装配产物真实驱动 default（组合端到端）：debug 来源 → RunStarted.tools 报
/// 七名 + ask 工具（AC-7 端到端；ask 位恒 Generic 显式置位）。
#[tokio::test(start_paused = true)]
async fn 装配产物真实驱动_debug来源runstarted报七名() {
    let env = DualEnv::new("drive-debug");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "驱动供应debug");
    seed_sdk_instance(&env, "驱动实例debug", Some(provider_id));
    let store = stores.for_root(&env.root()).expect("for_root 应成功");

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::New,
            "debug 驱动一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session_id = running.session_id.clone();
    drop(running.drive(|_output| {}).await);

    let transcript = store.list_session_events(&session_id).expect("转录应成功");
    let agent::AgentEventKind::RunStarted { tools, .. } = &transcript.first().expect("非空").kind
    else {
        panic!("转录首事件应为 RunStarted，实际: {:?}", transcript.first());
    };
    let mut expected: Vec<String> = TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect();
    expected.push("ask_user_question".to_owned());
    assert_eq!(
        tools, &expected,
        "debug 轮七名 + ask 工具（AC-7 端到端；ask 位恒显式置位）"
    );
}

/// 注入面不破坏失败语义：explore 装配 + discard 端点（模型 IO 恒拒连）→
/// `api_error` 失败收敛形态与既有一致（回归）。
#[tokio::test(start_paused = true)]
async fn explore装配不破坏失败收敛语义() {
    let env = DualEnv::new("explore-failure");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "驱动供应失败面");
    seed_sdk_instance(&env, "驱动实例失败面", Some(provider_id));
    let store = stores.for_root(&env.root()).expect("for_root 应成功");

    let record = store
        .create_explore_record(&env.root(), None)
        .expect("占位建档应成功");
    let session_id = record.session_id.clone().expect("建档回写会话指针");

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::Continue {
                id: session_id.clone(),
            },
            "explore 失败面一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: "explore".to_owned(),
                source_ref: None,
            },
        )
        .expect("begin 应成功");
    let outcome = running.drive(|_output| {}).await;

    // 失败收敛形态与既有 debug 轮一致：Failed + 转录末条 TurnDone api_error
    assert_eq!(
        outcome.status,
        agent::AgentRunStatus::Failed,
        "explore 装配轮拒连端点同以 api_error 失败收敛"
    );
    let transcript = store.list_session_events(&session_id).expect("转录应成功");
    assert!(
        matches!(
            &transcript.last().expect("非空").kind,
            agent::AgentEventKind::TurnDone { subtype, is_error: true, .. } if subtype == "api_error"
        ),
        "失败收敛形态零漂移，实际: {:?}",
        transcript.last()
    );
}
// ---------------------------------------------------------------------------
// 会话实时流注册表注入缝（compose_turn 第三参）：exec 轨 / change 轨同源进入
// 同一注册表；两表互不串台；解析失败零条目
// ---------------------------------------------------------------------------

use orchestration::port::{RunEventSink, WorkerAgentPort, WorkerRole, WorkerTurnRequest};
use orchestration::state::RunUpdate;

/// 订阅句柄排空：事件序列与终态（断流即用例失败）。
async fn drain_stream(
    mut subscription: agent::SessionStreamSubscription,
) -> (Vec<agent::AgentEvent>, agent::TurnOutcome) {
    let mut events = Vec::new();
    loop {
        match subscription.recv().await {
            Ok(agent::SessionStreamItem::Event(event)) => events.push(event),
            Ok(agent::SessionStreamItem::Finished(outcome)) => return (events, outcome),
            Err(error) => panic!("不应断流（事件与终态齐备）：{error:?}"),
        }
    }
}

/// change 轨观察 sink：首个会话事件即订阅（会话 id 运行期才可知；订阅窗口
/// 落在 `begin` 之后、驱动完成之前），兼记 `SessionEvent` 出口条数。
struct WatchSink {
    streams: Arc<SessionStreamRegistry>,
    subscription: Mutex<Option<agent::SessionStreamSubscription>>,
    updates: Mutex<Vec<RunUpdate>>,
}

impl RunEventSink for WatchSink {
    fn emit(&self, update: RunUpdate) {
        if let RunUpdate::SessionEvent { session_id, .. } = &update {
            let mut slot = self.subscription.lock().expect("订阅槽锁不可中毒");
            if slot.is_none() {
                *slot = self.streams.subscribe(session_id, 0);
            }
        }
        self.updates
            .lock()
            .expect("事件捕获锁不可中毒")
            .push(update);
    }
}

/// 注入面 + 观察面同实例装配（`KernelWorkerPort` 持注入面，测试持观察面）。
struct WatchProbe {
    sink: Arc<WatchSink>,
}

impl WatchProbe {
    fn new(streams: Arc<SessionStreamRegistry>) -> Self {
        Self {
            sink: Arc::new(WatchSink {
                streams,
                subscription: Mutex::new(None),
                updates: Mutex::new(Vec::new()),
            }),
        }
    }

    fn sink(&self) -> Arc<dyn RunEventSink> {
        Arc::clone(&self.sink) as Arc<dyn RunEventSink>
    }

    fn take_subscription(&self) -> Option<agent::SessionStreamSubscription> {
        self.sink
            .subscription
            .lock()
            .expect("订阅槽锁不可中毒")
            .take()
    }

    fn session_event_count(&self) -> usize {
        self.sink
            .updates
            .lock()
            .expect("事件捕获锁不可中毒")
            .iter()
            .filter(|update| matches!(update, RunUpdate::SessionEvent { .. }))
            .count()
    }

    /// 只读快照：`RunUpdate::SessionEvent` 出口捕获的事件（按投递序）。
    fn session_events(&self) -> Vec<agent::AgentEvent> {
        self.sink
            .updates
            .lock()
            .expect("事件捕获锁不可中毒")
            .iter()
            .filter_map(|update| match update {
                RunUpdate::SessionEvent { event, .. } => Some(event.clone()),
                _ => None,
            })
            .collect()
    }
}

/// change 轨轮请求 fixture（sourceRef 按 `<change>/<phase>/<role>/<attempt>`）。
fn change_turn_request(root: &str) -> WorkerTurnRequest {
    WorkerTurnRequest {
        root: root.to_owned(),
        prompt: "change 轨一轮".to_owned(),
        provenance: SessionProvenance {
            source: "change".to_owned(),
            source_ref: Some("chg-flow/implement/executor/1".to_owned()),
        },
        permission: AgentPermissionMode::BypassPermissions,
        model_level: ModelLevel::High,
        continue_session: None,
        agent: None,
        role: WorkerRole::Executor,
    }
}

/// 注入缝生效：`compose_turn(..., streams)` 产物的 `begin` 使该会话 id 在传入
/// 的 `streams` 中可订阅（`subscribe` → `Some`）。
#[tokio::test]
async fn compose_turn注入缝生效_begin后会话在传入streams中可订阅() {
    let env = DualEnv::new("streams-inject");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "注入缝供应");
    seed_sdk_instance(&env, "注入缝实例", Some(provider_id));
    let streams = Arc::new(SessionStreamRegistry::new());

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::clone(&streams),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::New,
            "注入缝一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");

    assert!(
        streams.subscribe(&running.session_id, 0).is_some(),
        "传入的注册表命中该会话（注入缝生效，非内部临时表）"
    );
}

/// exec 轨真实驱动（拒连端点即时失败收敛）→ 注册表订阅端收该轮 `Finished`，
/// 其 `started_at` 与 running 轮行一致；驱动结束条目除名。
#[tokio::test(start_paused = true)]
async fn exec轨真实驱动_注册表订阅端收failed终态且started_at与轮行一致() {
    let env = DualEnv::new("streams-exec-drive");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "exec 轨供应");
    seed_sdk_instance(&env, "exec 轨实例", Some(provider_id));
    let streams = Arc::new(SessionStreamRegistry::new());

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::clone(&streams),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::New,
            "exec 轨一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session_id = running.session_id.clone();
    let started_at = running.started_at;
    let subscription = streams.subscribe(&session_id, 0).expect("订阅方可即刻接入");

    let outcome = running.drive(|_output| {}).await;
    let (_events, terminal) = drain_stream(subscription).await;

    assert_eq!(
        terminal.status,
        agent::AgentRunStatus::Failed,
        "拒连端点以 api_error 失败收敛"
    );
    assert_eq!(terminal, outcome, "注册表终态与驱动返回同构");
    assert_eq!(
        terminal.started_at, started_at,
        "终态 started_at 与 running 轮行一致（收口形状自足）"
    );
    assert!(
        streams.subscribe(&session_id, 0).is_none(),
        "驱动结束条目除名"
    );

    // 库面同源：轮行 started_at 与终态一致
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let summaries = store.list_sessions(None, None).expect("清单应成功");
    assert_eq!(summaries.len(), 1);
    assert_eq!(
        summaries[0].turns[0].started_at, started_at,
        "库面轮行与注册表终态同一起点"
    );
}

/// change 轨形态（`KernelWorkerPort::run` 零改动）：同一 `streams` 上该会话条目
/// 可被订阅并收 `Finished`；`RunUpdate::SessionEvent` 出口照常（两出口同源），
/// 且两出口的事件逐条轮归属相等（跨层同值，见 design D3 的同一枚 `event.clone()`）。
#[tokio::test(start_paused = true)]
async fn change轨真实驱动_同一streams收终态且run_update出口照常() {
    let env = DualEnv::new("streams-change-drive");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "change 轨供应");
    seed_sdk_instance(&env, "change 轨实例", Some(provider_id));
    let streams = Arc::new(SessionStreamRegistry::new());

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::clone(&streams),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let probe = WatchProbe::new(Arc::clone(&streams));
    let port = crate::KernelWorkerPort::new(composed, probe.sink());

    let root = env.root();
    let outcome = port
        .run(change_turn_request(&root))
        .await
        .expect("change 轨一轮应发起");

    let subscription = probe
        .take_subscription()
        .expect("首个会话事件时已完成订阅（begin 先于驱动）");
    let (events, terminal) = drain_stream(subscription).await;

    assert_eq!(
        terminal.status,
        agent::AgentRunStatus::Failed,
        "拒连端点失败收敛"
    );
    assert_eq!(terminal.status, outcome.status, "两出口状态同源");
    assert!(terminal.turn_id > 0, "终态携轮 id");
    assert!(
        probe.session_event_count() > 0,
        "RunUpdate::SessionEvent 出口照常（两出口同源）"
    );

    // 跨层轮归属：RunUpdate 出口与订阅流投递同一枚事件（内核盖戳单点），
    // 故两出口的事件逐条 `turn_id` 相等，且全部等于终态轮 id。
    let emitted_all = probe.session_events();
    let emitted: Vec<Option<i64>> = emitted_all.iter().map(|event| event.turn_id).collect();
    let streamed: Vec<Option<i64>> = events.iter().map(|event| event.turn_id).collect();

    assert!(
        emitted
            .iter()
            .all(|turn_id| *turn_id == Some(terminal.turn_id)),
        "RunUpdate 出口的事件全部携终态轮 id，实际: {emitted:?}"
    );
    assert!(
        !streamed.is_empty(),
        "订阅流在首枚 SessionEvent 之后仍收到实时事件（fail-fast 前已有事件流出）"
    );
    assert_eq!(
        emitted.len(),
        streamed.len() + 1,
        "订阅在首枚 SessionEvent 广播后才建立，恰漏首枚（订阅端从次枚起同源），条数: RunUpdate={} 订阅流={}",
        emitted.len(),
        streamed.len()
    );
    assert_eq!(
        events.as_slice(),
        &emitted_all[emitted_all.len() - events.len()..],
        "两实时出口投递同一枚事件（逐字段相等，含 turn_id；跨层同源同值）"
    );
    assert!(
        streamed
            .iter()
            .all(|turn_id| *turn_id == Some(terminal.turn_id)),
        "订阅流的事件全部携终态轮 id，实际: {streamed:?}"
    );
    assert!(
        streams.subscribe(&outcome.session_id, 0).is_none(),
        "驱动结束条目除名"
    );
}

/// 增量（`MessageDelta`）不进 run 变更通知：token 级事件只走会话订阅面。
/// 通知是失效信号——前端收一条即重查整个统一视图（含全部产物），逐 token
/// 广播会把重查放大到事件粒度；转录累积面同口径只收密封事件。
#[tokio::test]
async fn change轨增量不进run通知_仅密封事件透传() {
    use agent::AgentDelta;

    let env = DualEnv::new("delta-filtered");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let composed = ComposedTurn {
        kernel: SessionKernel::new(
            RecordingSink::new(),
            Arc::new(StopRegistry::new()),
            Arc::new(SessionStreamRegistry::new()),
            Arc::new(agent::AskRegistry::default()),
            Arc::new(agent::SteerRegistry::default()),
        ),
        runner: Arc::new(ScriptedRunner::new(vec![
            agent::AgentEventKind::MessageDelta {
                parent_tool_use_id: None,
                delta: AgentDelta::Text {
                    text: "逐 token".to_owned(),
                },
            },
            agent::AgentEventKind::SystemNotice {
                subtype: "probe".to_owned(),
                payload: serde_json::json!({}),
            },
            agent::AgentEventKind::TurnDone {
                subtype: "success".to_owned(),
                is_error: false,
                num_turns: Some(1),
                duration_ms: Some(1),
                cost_usd: None,
                usage: serde_json::json!({}),
                session_id: None,
            },
        ])),
        query: Arc::new(StoreQuery::new(store)),
        store_kind: AgentEngineKind::Sdk,
        models: Some(("m-high".to_owned(), "m-low".to_owned())),
        agent_instance_id: 71,
        app_version: TEST_APP_VERSION.to_owned(),
    };
    let watch = WatchProbe::new(Arc::new(SessionStreamRegistry::new()));
    let port = crate::KernelWorkerPort::new(composed, watch.sink());

    let outcome = port
        .run(change_turn_request(&env.root()))
        .await
        .expect("一轮应发起");

    let emitted = watch.session_events();
    assert_eq!(
        emitted.iter().filter(|event| event.kind.is_delta()).count(),
        0,
        "增量零透传（密封以外不出 run 通知）"
    );
    assert_eq!(
        emitted.len(),
        2,
        "SystemNotice + TurnDone 两枚密封事件照常透传"
    );
    assert_eq!(outcome.transcript.len(), 2, "转录累积面同口径只收密封事件");
}

/// 脚本化假 runner：按给定序列投递观察事件后关闭通道（内核盖戳 / 落库 /
/// 收口全走真实链路；测试只替换引擎侧事件来源）。
struct ScriptedRunner {
    script: Mutex<Vec<agent::AgentEventKind>>,
}

impl ScriptedRunner {
    fn new(script: Vec<agent::AgentEventKind>) -> Self {
        Self {
            script: Mutex::new(script),
        }
    }
}

impl AgentRunner for ScriptedRunner {
    fn open_session(&self, _open: SessionOpen) -> Result<AgentSession, AgentStartError> {
        let mut script = std::mem::take(&mut *self.script.lock().expect("脚本锁不可中毒"));
        let (observation_tx, observation_rx) = mpsc::channel(script.len().max(1) + 4);
        let (question_tx, mut question_rx) = mpsc::channel(4);
        // 轮提问送达后按序投递脚本事件并关闭观察通道（驱动循环据此收口）
        tokio::spawn(async move {
            let _ = question_rx.recv().await;
            for kind in script.drain(..) {
                if observation_tx.send(kind).await.is_err() {
                    break;
                }
            }
            drop(observation_tx);
        });
        let (steer_tx, _steer_rx) = tokio::sync::mpsc::unbounded_channel();
        Ok(AgentSession {
            observations: observation_rx,
            questions: question_tx,
            steers: steer_tx,
            handle: RunHandle::default(),
        })
    }
}

/// 解析失败（无默认 agent / 显式不存在 id）→ `Err` 且注册表零条目。
#[test]
fn 解析失败不构造内核且零注册表条目() {
    let env = DualEnv::new("streams-resolve-err");
    let stores = env.stores();
    let streams = Arc::new(SessionStreamRegistry::new());

    let error = err_of(compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::clone(&streams),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    ));
    assert!(
        error.contains("默认 agent"),
        "缺省解析 Err 文案既有逐字，实际: {error}"
    );

    let error = err_of(compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::clone(&streams),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        Some(404),
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    ));
    assert!(error.contains("404"), "显式不存在 id Err，实际: {error}");

    for session_id in ["ses-1", "", "ses-any"] {
        assert!(
            streams.subscribe(session_id, 0).is_none(),
            "解析失败不产生注册表条目（{session_id:?}）"
        );
    }
}

/// 两表互不串台：`begin` 后 stop 命中不影响 streams 条目；驱动收口（两表均
/// 除名）后 `request_stop` miss 幂等 `false` 且 `subscribe` 为 `None`。
#[tokio::test(start_paused = true)]
async fn stop与streams两表互不串台_收口后两表同时除名() {
    let env = DualEnv::new("streams-vs-stop");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "两表供应");
    seed_sdk_instance(&env, "两表实例", Some(provider_id));
    let registry = Arc::new(StopRegistry::new());
    let streams = Arc::new(SessionStreamRegistry::new());

    let composed = compose_turn(
        stores,
        Arc::clone(&registry),
        Arc::clone(&streams),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::New,
            "两表一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session_id = running.session_id.clone();

    assert!(registry.request_stop(&session_id), "stop 命中");
    assert!(
        streams.subscribe(&session_id, 0).is_some(),
        "stop 命中不影响 streams 条目（两表互不替代）"
    );

    let outcome = running.drive(|_output| {}).await;
    assert_eq!(outcome.status, agent::AgentRunStatus::Stopped, "停止收敛");
    assert!(
        streams.subscribe(&session_id, 0).is_none(),
        "收口后 streams 除名"
    );
    assert!(
        !registry.request_stop(&session_id),
        "收口后 stop 寻址 miss 幂等 false"
    );
}

/// 两次 `compose_turn` 共享同一 `Arc<SessionStreamRegistry>`：各自 `begin` 的
/// 条目并存、互不覆盖（exec / change 双轨同源多轨共存形态）。
#[tokio::test]
async fn 两次compose_turn共享同一streams_条目并存互不覆盖() {
    let env = DualEnv::new("streams-shared");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "共享供应");
    seed_sdk_instance(&env, "共享实例", Some(provider_id));
    let streams = Arc::new(SessionStreamRegistry::new());

    let exec_track = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::clone(&streams),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("exec 轨解析应成功");
    let change_track = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::clone(&streams),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("change 轨解析应成功");

    let first = exec_track
        .begin(
            SessionRef::New,
            "exec 轨一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("exec 轨 begin 应成功");
    let second = change_track
        .begin(
            SessionRef::New,
            "change 轨一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: "change".to_owned(),
                source_ref: Some("chg-flow/implement/executor/1".to_owned()),
            },
        )
        .expect("change 轨 begin 应成功");

    assert_ne!(first.session_id, second.session_id, "两会话各自铸 id");
    assert!(
        streams.subscribe(&first.session_id, 0).is_some(),
        "exec 轨条目不被后者覆盖"
    );
    assert!(
        streams.subscribe(&second.session_id, 0).is_some(),
        "change 轨条目并存"
    );
}

// ---------------------------------------------------------------------------
// 协议 / 上限旁路（AC-4 / AC-8 组合根接线）：store 协议枚举 → 门面 Protocol
// 单点映射，max_tokens 与 context_length 同型旁路
// ---------------------------------------------------------------------------

use crate::sdk::config::Protocol;

/// 协议 / 上限 / 窗长可指定的 provider fixture（组合根解析面用例底座）。
fn seed_full_provider(
    stores: &WorkspaceStores,
    name: &str,
    protocol: AgentProviderProtocol,
    high: &str,
    low: &str,
    context_length: Option<u64>,
    max_tokens: Option<u64>,
) -> i64 {
    let provider = AgentProviderRecord::new(
        name.to_owned(),
        protocol,
        "http://127.0.0.1:9/v1".to_owned(),
        "sk-compose".to_owned(),
        AgentModelTiers {
            high: high.to_owned(),
            medium: "m-medium".to_owned(),
            low: low.to_owned(),
        },
        context_length,
        max_tokens,
    );
    stores
        .global()
        .upsert_agent_provider(provider)
        .expect("落 provider fixture")
        .id
}

#[test]
fn map_protocol两臂一对一映射且无第三分支() {
    // 私有单点映射：两变体各一行，映射不全即失败
    assert_eq!(
        super::map_protocol(AgentProviderProtocol::Openai),
        Protocol::Openai
    );
    assert_eq!(
        super::map_protocol(AgentProviderProtocol::Anthropic),
        Protocol::Anthropic
    );
    // 无兜底缺省：两变体映射结果互异（错映射即协议选臂错）
    assert_ne!(
        super::map_protocol(AgentProviderProtocol::Openai),
        super::map_protocol(AgentProviderProtocol::Anthropic)
    );
}

#[test]
fn resolve_sdk臂透传provider协议且其余字段逐字段保真() {
    for (protocol, expected) in [
        (AgentProviderProtocol::Anthropic, Protocol::Anthropic),
        (AgentProviderProtocol::Openai, Protocol::Openai),
    ] {
        let env = DualEnv::new("protocol-passthrough");
        let stores = env.stores();
        let provider_id = seed_full_provider(
            stores,
            "协议供应",
            protocol,
            "claude-x[1m]",
            "claude-y",
            Some(200_000),
            None,
        );
        let instance_id = seed_sdk_instance(&env, "协议实例", Some(provider_id));

        let resolved =
            match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
                Ok(resolved) => resolved,
                Err(error) => panic!("解析应成功: {error}"),
            };
        assert_eq!(
            resolved.config.protocol, expected,
            "provider 协议 {protocol:?} 经 map_protocol 一对一抵达连接配置"
        );
        // 其余连接字段逐字段保真（映射不污染其它面）
        assert_eq!(resolved.config.api_key, "sk-compose");
        assert_eq!(resolved.config.base_url, "http://127.0.0.1:9/v1");
        assert_eq!(
            resolved.config.model_high, "claude-x[1m]",
            "模型原文透传（后缀不归一化）"
        );
        assert_eq!(resolved.config.model_low, "claude-y");
        assert!(matches!(resolved.kind, crate::EngineKind::Sdk));
        assert_eq!(resolved.agent_instance_id, instance_id);
    }
}

#[test]
fn resolve_sdk臂透传provider的max_tokens旁路() {
    let env = DualEnv::new("max-tokens-passthrough");
    let stores = env.stores();
    let provider_id = seed_full_provider(
        stores,
        "上限供应",
        AgentProviderProtocol::Anthropic,
        "claude-x",
        "claude-y",
        Some(200_000),
        Some(8192),
    );
    let instance_id = seed_sdk_instance(&env, "上限实例", Some(provider_id));

    let resolved =
        match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
            Ok(resolved) => resolved,
            Err(error) => panic!("解析应成功: {error}"),
        };
    assert_eq!(
        resolved.max_tokens,
        Some(8192),
        "provider max_tokens 原样旁路（与 context_window 并列）"
    );
    assert_eq!(resolved.context_window, Some(200_000), "窗长旁路互不覆盖");
}

#[test]
fn resolve_sdk臂双可空列四组合独立携带且不落缺省字面() {
    // context_length × max_tokens 四组合：两字段各自独立携带、互不覆盖
    for (context_length, max_tokens) in [
        (None, None),
        (Some(200_000), None),
        (None, Some(8192)),
        (Some(131_072), Some(32_000)),
    ] {
        let env = DualEnv::new("dual-nullable");
        let stores = env.stores();
        let provider_id = seed_full_provider(
            stores,
            "双空列供应",
            AgentProviderProtocol::Anthropic,
            "claude-x",
            "claude-y",
            context_length,
            max_tokens,
        );
        let instance_id = seed_sdk_instance(&env, "双空列实例", Some(provider_id));

        let resolved =
            match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
                Ok(resolved) => resolved,
                Err(error) => panic!("解析应成功: {error}"),
            };
        assert_eq!(
            resolved.context_window, context_length,
            "窗长列原样携带（组合 {context_length:?} / {max_tokens:?}）"
        );
        assert_eq!(
            resolved.max_tokens, max_tokens,
            "上限列原样携带（组合 {context_length:?} / {max_tokens:?}）"
        );
    }

    // max_tokens = Some(0) 原样携带（解析层不做下限校验，拒面在命令层）
    let env = DualEnv::new("max-tokens-zero");
    let stores = env.stores();
    let provider_id = seed_full_provider(
        stores,
        "零上限供应",
        AgentProviderProtocol::Anthropic,
        "claude-x",
        "claude-y",
        None,
        Some(0),
    );
    let instance_id = seed_sdk_instance(&env, "零上限实例", Some(provider_id));
    let resolved =
        match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
            Ok(resolved) => resolved,
            Err(error) => panic!("解析应成功: {error}"),
        };
    assert_eq!(
        resolved.max_tokens,
        Some(0),
        "Some(0) 原样携带（组合根不夹取不拒收）"
    );
}

/// 组合：provider（anthropic + `max_tokens` + `[1m]` 后缀）→ 组合根解析 →
/// 门面 builder → `runner_for(Sdk)` → `open_session` 首轮：裸名上报、配置原文
/// 留快照面、协议抵达引擎（三面同源，discard 端点点零触网）。
#[tokio::test]
async fn 组合根全链_provider协议与上限与后缀抵达引擎且裸名上报() {
    let env = DualEnv::new("full-chain");
    let stores = env.stores();
    let provider_id = seed_full_provider(
        stores,
        "全链供应",
        AgentProviderProtocol::Anthropic,
        "claude-x[1m]",
        "claude-y",
        Some(64),
        Some(8192),
    );
    let instance_id = seed_sdk_instance(&env, "全链实例", Some(provider_id));

    let resolved =
        match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
            Ok(resolved) => resolved,
            Err(error) => panic!("解析应成功: {error}"),
        };
    // 协议与上限抵达解析产物（组合根半边）
    assert_eq!(resolved.config.protocol, Protocol::Anthropic);
    assert_eq!(resolved.max_tokens, Some(8192));
    assert_eq!(resolved.context_window, Some(64));

    // 门面 builder 链（与 compose_turn 内同序）→ 引擎 open 首轮
    let runner = crate::EngineFacade::new()
        .with_context_window(resolved.context_window)
        .with_max_tokens(resolved.max_tokens)
        .runner_for(resolved.kind, resolved.config.clone())
        .expect("Sdk 臂构造成功");
    let mut session = runner
        .open_session(SessionOpen {
            injections: agent::SessionInjections::default(),
            ctx: ctx(&env.root()),
            session: SessionRef::New,
            session_id: "core-session-1".to_owned(),
            prior_handle: None,
        })
        .expect("协议配置 open 应成功（组装不触网）");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "全链一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    let started = session.observations.recv().await.expect("RunStarted");
    let agent::AgentEventKind::RunStarted { model, .. } = &started else {
        panic!("首事件应为 RunStarted，实际: {started:?}");
    };
    assert_eq!(
        model.as_deref(),
        Some("claude-x"),
        "裸名上报（后缀在引擎侧剥离，配置原文留快照面）"
    );
    // R9 双面裁定：配置原文（快照 model 载荷）不随上报归一化
    assert_eq!(
        resolved.config.model_high, "claude-x[1m]",
        "SessionConfigSnapshot.model 仍为配置原文"
    );
    drop(session);
}

// ---------------------------------------------------------------------------
// compose_turn 尾参（主仓 workspace_root）
//
// 门面只做 `EngineFacade::with_workspace_root(workspace_root.to_path_buf())`
// 透传：不解析、不校验；store 半边仍由注入的 `Arc<store::Store>` 决定（双
// root 不变量）。载荷在门面内不可读回，故断言面收敛为「尾参在场装配照常」
// 与「根形态不校验」「与 store 不同源」。
// ---------------------------------------------------------------------------

#[tokio::test]
async fn compose_turn尾参在场装配照常_引擎快照与既有口径一致() {
    let env = DualEnv::new("tail-arg");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "尾参供应");
    seed_sdk_instance(&env, "尾参实例", Some(provider_id));

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("尾参在场解析应成功");

    let running = composed
        .begin(
            SessionRef::New,
            "尾参装配一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session_id = running.session_id.clone();
    drop(running);

    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let session = store
        .find_session(&session_id)
        .expect("find_session 应成功")
        .expect("会话行已落库");
    assert_eq!(
        session.config_snapshot.engine,
        AgentEngineKind::Sdk,
        "尾参不改装配产物（引擎选型与快照与既有用例一致）"
    );
    assert_eq!(
        session.config_snapshot.model,
        Some("m-high".to_owned()),
        "快照模型仍取 provider high 档"
    );
}

#[tokio::test]
async fn compose_turn尾参root形态不校验() {
    let env = DualEnv::new("tail-root-shape");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "根形态供应");
    seed_sdk_instance(&env, "根形态实例", Some(provider_id));

    let emoji = tempfile::Builder::new()
        .prefix("compose-test-根-🚀-")
        .tempdir()
        .expect("创建含 emoji 前缀的临时目录失败");
    let roots = [
        std::path::PathBuf::new(),
        std::path::PathBuf::from("D:/__not_exists__/compose-root"),
        emoji.path().to_path_buf(),
    ];
    for root in roots {
        let composed = compose_turn(
            stores,
            Arc::new(StopRegistry::new()),
            Arc::new(SessionStreamRegistry::new()),
            Arc::new(agent::AskRegistry::default()),
            Arc::new(agent::SteerRegistry::default()),
            env.store(),
            None,
            &root,
            None,
            None,
            TEST_APP_VERSION,
        )
        .unwrap_or_else(|error| panic!("root 形态 {root:?} 只透传不校验（仍 Ok）: {error}"));
        drop(composed);
    }
}

#[tokio::test]
async fn compose_turn尾参与store的root不同源_双root不变量成立() {
    let env = DualEnv::new("dual-root");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "双根供应");
    seed_sdk_instance(&env, "双根实例", Some(provider_id));
    // 尾参 = 主仓 root（worktree 形态下与执行根不同源）
    let main_root = tempfile::Builder::new()
        .prefix("compose-test-main-root-")
        .tempdir()
        .expect("创建主仓 root 临时目录失败");
    let main_root_str = main_root.path().to_string_lossy().into_owned();

    let injected = env.store();
    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        std::sync::Arc::clone(&injected),
        None,
        main_root.path(),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("尾参与 store 不同源仍应成功");

    let running = composed
        .begin(
            SessionRef::New,
            "双根一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session_id = running.session_id.clone();
    drop(running);

    assert!(
        injected
            .find_session(&session_id)
            .expect("find_session 应成功")
            .is_some(),
        "会话行落 store 半边（执行根库）"
    );
    let other = stores
        .for_root(&main_root_str)
        .expect("主仓 root 异根实例化合法");
    assert!(
        other
            .list_sessions(None, None)
            .expect("异根库清单应成功")
            .is_empty(),
        "尾参 root 不触发第二处库解析（store 半边唯一入口 = 注入参）"
    );
}

// ---------------------------------------------------------------------------
// web_search 门控单点（AC-8 / D8）：`provider.web_search && protocol == Anthropic`
// ---------------------------------------------------------------------------

/// 携协议与开关的 provider fixture（解析仅组装不触网络）。
fn seed_provider_with_switch(
    stores: &WorkspaceStores,
    name: &str,
    protocol: AgentProviderProtocol,
    web_search: bool,
) -> i64 {
    let provider = AgentProviderRecord::new(
        name.to_owned(),
        protocol,
        "http://127.0.0.1:9/v1".to_owned(),
        "sk-compose".to_owned(),
        AgentModelTiers {
            high: "m-high".to_owned(),
            medium: "m-medium".to_owned(),
            low: "m-low".to_owned(),
        },
        None,
        None,
    )
    .with_web_search(web_search);
    stores
        .global()
        .upsert_agent_provider(provider)
        .expect("落 provider fixture")
        .id
}

#[test]
fn web_search门控四格映射_仅anthropic且开为真() {
    let cases = [
        (AgentProviderProtocol::Anthropic, true, true),
        (AgentProviderProtocol::Openai, true, false),
        (AgentProviderProtocol::Anthropic, false, false),
        (AgentProviderProtocol::Openai, false, false),
    ];

    for (protocol, provider_switch, expected) in cases {
        let env = DualEnv::new("ws-gate");
        let stores = env.stores();
        let provider_id = seed_provider_with_switch(stores, "门控供应", protocol, provider_switch);
        let instance_id = seed_sdk_instance(&env, "门控实例", Some(provider_id));

        let resolved =
            match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
                Ok(resolved) => resolved,
                Err(error) => panic!("解析应成功: {error}"),
            };

        assert_eq!(
            resolved.web_search, expected,
            "({protocol:?}, {provider_switch}) → web_search = {expected}"
        );
        // 记录值不被解析期清零（保存期无条件接受、解析期只做最终值判定）
        let stored = stores
            .global()
            .find_agent_provider(provider_id)
            .expect("读 provider 成功")
            .expect("provider 行在场");
        assert_eq!(
            stored.web_search, provider_switch,
            "provider 记录的 web_search 原值不被解析期改写"
        );
    }
}

#[test]
fn 先开开关后改协议_解析为假但记录值保留且改回后恢复为真() {
    let env = DualEnv::new("ws-gate-switch");
    let stores = env.stores();
    // 「先开开关」：记录 web_search = true（openai 下保存期无条件接受）
    let provider_id =
        seed_provider_with_switch(stores, "切换供应", AgentProviderProtocol::Openai, true);
    let instance_id = seed_sdk_instance(&env, "切换实例", Some(provider_id));

    let resolved =
        match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
            Ok(resolved) => resolved,
            Err(error) => panic!("解析应成功: {error}"),
        };
    assert!(!resolved.web_search, "openai 协议下不生效（门控单点）");
    let stored = stores
        .global()
        .find_agent_provider(provider_id)
        .expect("读 provider 成功")
        .expect("provider 行在场");
    assert!(stored.web_search, "记录值不被清零（他端仍为 true）");

    // 「再改回 anthropic」：同一记录重新解析即恢复为真（零静默清零）
    let mut updated = stored;
    updated.protocol = AgentProviderProtocol::Anthropic;
    stores
        .global()
        .upsert_agent_provider(updated)
        .expect("改协议落库成功");
    let resolved =
        match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
            Ok(resolved) => resolved,
            Err(error) => panic!("改协议后解析应成功: {error}"),
        };
    assert!(resolved.web_search, "改回 anthropic → 解析为真");
}

#[test]
fn 解析失败面不被开关改写_agent缺失与cli两形态同一err且不完整配置在同一点失败() {
    // 1) agent 不存在：解析层同一 Err 文案，开关不改变失败面
    for web_search in [true, false] {
        let env = DualEnv::new("ws-gate-missing-agent");
        let stores = env.stores();
        // 先落一个带开关的 provider（记录形态与失败面无关，仅保证库内形态一致）
        let _provider_id = seed_provider_with_switch(
            stores,
            "失败面供应",
            AgentProviderProtocol::Anthropic,
            web_search,
        );
        let error = err_of(super::resolve_agent_engine(
            stores,
            env.store().as_ref(),
            Some(999),
        ));
        assert!(
            error.contains("agent 不存在: id=999"),
            "开关 {web_search}：agent 缺失错误面不变，实际: {error}"
        );
    }

    // 2) cli 臂：解析单点即拒，逐字退役文案（与开关无关）
    for web_search in [true, false] {
        let env = DualEnv::new("ws-gate-cli");
        let cli_id = preset_cli_instance(&env, 71, "cli开关实例", false);
        let stores = env.stores();
        assert_eq!(
            err_of(super::resolve_agent_engine(
                stores,
                env.store().as_ref(),
                Some(cli_id)
            )),
            CLI_TENANT_RETIRED,
            "开关 {web_search}：cli 臂逐字拒收文案不变"
        );
    }

    // 3) 记录不完整：解析层不做完整性判定（web_search 不参与 is_complete），
    //    失败面后移到 runner 启动期，且开关不改变该失败文案
    for web_search in [true, false] {
        let env = DualEnv::new("ws-gate-incomplete");
        let stores = env.stores();
        let provider_id = stores
            .global()
            .upsert_agent_provider(
                AgentProviderRecord::new(
                    "残缺供应".to_owned(),
                    AgentProviderProtocol::Anthropic,
                    String::new(),
                    "sk-compose".to_owned(),
                    AgentModelTiers {
                        high: "m-high".to_owned(),
                        medium: "m-medium".to_owned(),
                        low: "m-low".to_owned(),
                    },
                    None,
                    None,
                )
                .with_web_search(web_search),
            )
            .expect("落残缺 fixture")
            .id;
        let instance_id = seed_sdk_instance(&env, "残缺实例", Some(provider_id));

        let resolved =
            match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
                Ok(resolved) => resolved,
                Err(error) => panic!("解析层不做完整性判定（失败面在 runner 启动期）: {error}"),
            };
        assert_eq!(
            resolved.web_search, web_search,
            "残缺配置不改变开关产物（开关不参与完整性判定）"
        );
        assert!(resolved.config.base_url.is_empty(), "残缺配置原样透传");

        // 开关不改变启动期失败文案
        let with_switch = crate::EngineFacade::new()
            .with_web_search(resolved.web_search)
            .runner_for(crate::EngineKind::Sdk, resolved.config.clone())
            .expect("Sdk 臂构造成功");
        let without_switch = crate::EngineFacade::new()
            .runner_for(crate::EngineKind::Sdk, resolved.config.clone())
            .expect("Sdk 臂构造成功");
        let open = SessionOpen {
            injections: agent::SessionInjections::default(),
            ctx: ctx(r"D:\工作区"),
            session: SessionRef::Continue {
                id: "ses-incomplete".to_owned(),
            },
            session_id: "core-session-1".to_owned(),
            prior_handle: Some("ses-incomplete".to_owned()),
        };
        assert_eq!(
            with_switch
                .open_session(open.clone())
                .expect_err("残缺配置续会话必须显式失败")
                .to_string(),
            without_switch
                .open_session(open)
                .expect_err("同口径失败")
                .to_string(),
            "开关 {web_search}：启动期失败文案一致"
        );
    }
}

#[test]
fn 门面链传递可考_解析产物经门面装配后与直构runner同值等价() {
    use crate::sdk::runner::SdkRunner;
    use crate::EngineFacade;

    let env = DualEnv::new("ws-gate-facade");
    let stores = env.stores();
    let provider_id =
        seed_provider_with_switch(stores, "门面供应", AgentProviderProtocol::Anthropic, true);
    let instance_id = seed_sdk_instance(&env, "门面实例", Some(provider_id));

    let resolved =
        match super::resolve_agent_engine(stores, env.store().as_ref(), Some(instance_id)) {
            Ok(resolved) => resolved,
            Err(error) => panic!("解析应成功: {error}"),
        };
    assert!(
        resolved.web_search,
        "门控产物为真（bool 全链非 Option<bool>）"
    );

    // 门面装配（与 compose_turn 同链）vs 直构 runner + 同值开关：行为等价
    let via_facade = EngineFacade::new()
        .with_web_search(resolved.web_search)
        .runner_for(crate::EngineKind::Sdk, resolved.config.clone())
        .expect("Sdk 臂构造成功");
    let via_direct =
        SdkRunner::new(resolved.config.clone(), None, None, None).with_web_search(true);

    let open = SessionOpen {
        injections: agent::SessionInjections::default(),
        ctx: ctx(r"D:\工作区"),
        session: SessionRef::Continue {
            id: "ses-facade-web-search".to_owned(),
        },
        session_id: "core-session-1".to_owned(),
        prior_handle: Some("ses-facade-web-search".to_owned()),
    };
    assert_eq!(
        via_facade
            .open_session(open.clone())
            .expect_err("无装载缝续会话必须显式失败")
            .to_string(),
        via_direct
            .open_session(open)
            .expect_err("直构同口径失败")
            .to_string(),
        "门面链传递与直构 runner 同值等价"
    );
}

// ---------------------------------------------------------------------------
// 注入矩阵（archi 章节）：`(phase, role)` 七行单源 + fail-closed 面
// ---------------------------------------------------------------------------

/// 观察流内某 `tool_use` 的配对 `tool_result`（应答回灌判据）。
fn tool_result_in(events: &[agent::AgentEventKind], tool_call_id: &str) -> Option<(String, bool)> {
    events.iter().find_map(|event| match event {
        agent::AgentEventKind::Message { blocks, .. } => {
            blocks.iter().find_map(|block| match block {
                agent::AgentBlock::ToolResult {
                    id,
                    content,
                    is_error,
                } if id == tool_call_id => Some((content.clone(), *is_error)),
                _ => None,
            })
        }
        _ => None,
    })
}

/// 装配入口（模块私有，本子模块直读——矩阵单源即被测语义）。
fn injections_of(source: &str, source_ref: Option<&str>) -> agent::SessionInjections {
    use super::assemble_injections;

    assemble_injections(&SessionProvenance {
        source: source.to_owned(),
        source_ref: source_ref.map(str::to_owned),
    })
    .expect("装配不得因 source_ref 形态报错（fail-closed 回落 default）")
}

/// 七内建工具名（名字清单底座）。
fn seven() -> Vec<String> {
    TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect()
}

/// change 臂名字清单底座：七内建 + 两 DB 名（矩阵之后恒 push，不分 phase / 不分
/// 矩阵命中）。
fn change_arm() -> Vec<String> {
    let mut names = seven();
    names.push(DB_TABLES_TOOL.to_owned());
    names.push(DB_QUERY_TOOL.to_owned());
    names
}

/// 取 archi 工具面的两位（名字清单里两名的在场形态；均缺席即 `None`）。
fn archi_bits(injections: &agent::SessionInjections) -> Option<(bool, bool)> {
    let names = injections.tools.as_deref().unwrap_or_default();
    let module = names
        .iter()
        .any(|name| name == crate::sdk::mount::ARCHI_DETAIL_TOOL);
    let search = names
        .iter()
        .any(|name| name == crate::sdk::mount::ARCHI_SEARCH_TOOL);
    match (module, search) {
        (false, false) => None,
        (module, search) => Some((module, search)),
    }
}

/// `archi_resolve` 名的在场形态（坐标层；`detail ⇒ resolve` 不变量使它常与首位同步）。
fn resolve_bit(injections: &agent::SessionInjections) -> bool {
    injections
        .tools
        .as_deref()
        .unwrap_or_default()
        .iter()
        .any(|name| name == crate::sdk::mount::ARCHI_RESOLVE_TOOL)
}

/// 异常：矩阵外相位 / role → `SessionInjections::default()`（零 archi 工具），不 Err。
#[test]
fn 矩阵外相位回落default() {
    for source_ref in [
        "add-feature/test-gen/executor/1",
        "add-feature/test-execution/executor/1",
        "add-feature/archive/spec_sync/1",
        "add-feature/code-analyze/decision/1",
        "add-feature/initialize/executor/1",
        "add-feature/proposal/evaluator/1",
    ] {
        let injections = injections_of("change", Some(source_ref));
        assert_eq!(
            injections.tools,
            Some(change_arm()),
            "矩阵外相位零 archi 工具（名字清单为七工具 + 两 DB 名）: {source_ref}"
        );
        assert_eq!(archi_bits(&injections), None, "零 archi 工具: {source_ref}");
    }
}

/// 异常：畸形 `source_ref` → 恒 `default()`，不抛装配错误、不回退全量 archi 工具。
#[test]
fn 畸形source_ref恒default() {
    for source_ref in [
        "",
        "add-feature/implement/executor",
        "add-feature/implement/1",
        "add-feature/implement/executor/x",
        "add-feature/implement/executor/1/extra",
        "///",
    ] {
        let injections = injections_of("change", Some(source_ref));
        assert_eq!(
            injections.tools,
            Some(change_arm()),
            "畸形 source_ref {source_ref:?} 恒零 archi 工具（七工具名 + 两 DB 名）"
        );
        assert_eq!(archi_bits(&injections), None);
    }
    // source_ref 缺席亦零 archi 工具
    let absent = injections_of("change", None);
    assert_eq!(absent.tools, Some(change_arm()));
    assert_eq!(archi_bits(&absent), None);
}

/// 边界：`attempt` 段边界（判据只校验可解析性、不校验范围、不做符号黑名单）——
/// `0` / `1` / `u32::MAX` / `+1`（`u32::from_str` 接受前导 `+`）均命中；`-1` /
/// 前导空格 / `1.0` / 非数字 / 溢出 `u32` → 解析失败回落 default。
#[test]
fn attempt段解析边界() {
    for attempt in ["0", "1", "4294967295"] {
        let source_ref = format!("add-feature/implement/executor/{attempt}");
        assert_eq!(
            archi_bits(&injections_of("change", Some(&source_ref))),
            Some((true, false)),
            "可解析的 attempt {attempt} 命中（不校验范围）"
        );
    }
    // `u32::from_str` 接受前导 `+`：`"+1"` 属可解析形态（判据只校验可解析性，
    // 不做正负号黑名单）→ 与 `0` / `1` / `u32::MAX` 同属命中面
    let plus_one = injections_of("change", Some("add-feature/implement/executor/+1"));
    assert_eq!(
        archi_bits(&plus_one),
        Some((true, false)),
        "前导 + 的 attempt 「+1」可解析（u32 FromStr 语义）→ 命中"
    );
    // 不可解析面：负号 / 前导空格 / 小数 / 非数字 / 超出 u32 的溢出值 → default
    for attempt in ["-1", " 1", "1.0", "u32", "4294967296"] {
        let source_ref = format!("add-feature/implement/executor/{attempt}");
        assert_eq!(
            archi_bits(&injections_of("change", Some(&source_ref))),
            None,
            "不可解析的 attempt {attempt:?} 零 archi 工具"
        );
    }
}

/// 回归：explore 臂名字清单（六工具 + `create_explore_note` 专用名、
/// `preamble = None`、零收口档位）。
#[test]
fn explore臂零回归() {
    let injections = injections_of("explore", Some("任何定位串"));
    assert_eq!(
        injections.tools,
        Some(vec![
            "read".to_owned(),
            "grep".to_owned(),
            "glob".to_owned(),
            "ls".to_owned(),
            "edit".to_owned(),
            "bash".to_owned(),
            EXPLORE_NOTE_TOOL.to_owned(),
            DB_TABLES_TOOL.to_owned(),
            DB_QUERY_TOOL.to_owned(),
        ]),
        "explore 臂名字清单 = 六工具 + 专用名 + 两 DB 名（write 移除、序同 TOOL_NAMES + 尾追加）"
    );
    assert!(injections.preamble.is_none());
    assert_eq!(injections.finish, None, "explore 臂零收口档位");
}

/// 回归：其余来源（`debug` / 未知 / explore 之外）→ `default()`。
#[test]
fn 其余来源恒显式generic且零archi与零收口() {
    for source in ["debug", "unknown-source", ""] {
        let injections = injections_of(source, Some("add-feature/implement/executor/1"));
        assert_eq!(
            injections.tools, None,
            "来源 {source:?} 不注入 archi 工具面（tools 位 None = 内建七件）"
        );
        assert!(injections.preamble.is_none(), "其余来源零 preamble");
        assert!(injections.finish.is_none(), "其余来源零收口档位");
        assert_eq!(
            injections.ask,
            Some(agent::AskMode::Generic),
            "来源 {source:?} 的 ask 位为显式 Generic（R8：MUST NOT default()）"
        );
        assert_ne!(
            injections,
            agent::SessionInjections::default(),
            "来源 {source:?} 不是 default（其 ask = None 即静默禁用）"
        );
    }
}

// ---------------------------------------------------------------------------
// 注入矩阵（archi 会话章节）：`source = "archi"` 臂——七工具全量 + 三 archi 工具
// （module / search / api）+ 架构会话知识 preamble；该臂以 `source` 短路
// 命中，零 `source_ref` 读取（不碰相位解析、不 fail-closed）。
// ---------------------------------------------------------------------------

/// 正向：archi 臂全字段——`preamble` 与 `knowledge()` 逐字相等、名字清单为七
/// 工具名 + 八 archi 名、`finish = None`，返回 `Ok`（零 `Err` 路径）。
#[test]
fn archi臂全字段() {
    let injections = injections_of("archi", None);

    let expected = crate::archi_knowledge::knowledge();
    assert!(expected.is_some(), "真实骨架应拼装成功（前置）");
    assert_eq!(
        injections.preamble, expected,
        "preamble 即 knowledge() 同一调用结果（逐字相等）"
    );
    let mut expected_names = seven();
    expected_names.extend(archi_names().iter().map(|name| (*name).to_owned()));
    assert_eq!(
        injections.tools,
        Some(expected_names),
        "archi 臂名字清单 = 七工具名 + 八 archi 名（五只读 + 三写）"
    );
    assert_eq!(injections.finish, None, "archi 臂无收口档位");
    assert_eq!(
        injections.before_done,
        Some(agent::BeforeDoneSpec::ArchiPreclose),
        "archi 臂装配收口前自检钩子（档位 = 来源判据，不读 preamble）"
    );
}

/// 正向 / 边界（表驱动）：`before_done` 档位只由 archi 臂置位，其余来源一律
/// `None`——判据是**来源**，与 `preamble`（知识）和工具名清单一律解耦；change
/// 相位即便下发 archi 工具也不得装配。
#[test]
fn before_done档位只由archi臂置位() {
    for source_ref in [None, Some("chg-1/implement/executor/1")] {
        assert_eq!(
            injections_of("archi", source_ref).before_done,
            Some(agent::BeforeDoneSpec::ArchiPreclose),
            "archi 臂恒装配（source_ref = {source_ref:?} 不改变判据）"
        );
    }
    for (source, source_ref) in [
        ("explore", None),
        ("config", None),
        ("change", Some("chg-1/implement/executor/1")),
        ("change", Some("chg-1/dev-design/executor/1")),
        ("debug", None),
    ] {
        assert_eq!(
            injections_of(source, source_ref).before_done,
            None,
            "来源 {source:?}（{source_ref:?}）不装配收口前钩子"
        );
    }
}

/// 边界：`source_ref` 七形态一律落 archi 臂（不碰相位解析）——含合法四段
/// `{changeId}/implement/executor/1`（change 臂会命中 `{module: true, search:
/// false}`）与畸形四段 / 五段等，与 change 臂的可观察差异逐形态锁死。
#[test]
fn archi臂source_ref形态无关() {
    const FORMS: [Option<&str>; 7] = [
        None,
        Some(""),
        Some("anything"),
        Some("chg-1"),
        Some("chg-1/implement/executor/1"),
        Some("chg-1/implement/executor/not-a-number"),
        Some("a/b/c/1/2"),
    ];
    for source_ref in FORMS {
        let injections = injections_of("archi", source_ref);
        assert!(
            injections.preamble.is_some(),
            "source_ref = {source_ref:?} 时 preamble 仍取 knowledge()（不因形态缺席）"
        );
        assert_eq!(
            archi_bits(&injections),
            Some((true, true)),
            "source_ref = {source_ref:?} 恒落 archi 臂双开"
        );
        assert_eq!(
            injections.tools.as_ref().map(Vec::len),
            Some(15),
            "工具面十五名（七内建 + 八 archi 名）"
        );
    }

    // 差异锁死：同一 source_ref 在 change 臂命中 `{true, false}`，archi 臂恒
    // `{true, true}`、且 change 臂 preamble 恒 None
    let same_ref = "chg-1/implement/executor/1";
    assert_eq!(
        archi_bits(&injections_of("change", Some(same_ref))),
        Some((true, false)),
        "change 臂 implement/executor 行（对照臂）"
    );
    assert!(
        injections_of("change", Some(same_ref)).preamble.is_none(),
        "change 臂不注入知识 preamble（对照臂）"
    );
    assert!(
        injections_of("archi", Some(same_ref)).preamble.is_some(),
        "archi 臂不读 source_ref 相位，preamble 恒在"
    );
}

/// 边界：臂序——`source = "explore"` 且 `source_ref` 取两形态仍为 explore 臂
/// （六工具 + `Explore` + `preamble = None`），archi 臂不抢占。
#[test]
fn 臂序explore在前() {
    for source_ref in [None, Some("chg-1/implement/executor/1")] {
        let injections = injections_of("explore", source_ref);
        assert_eq!(
            injections.tools,
            Some(vec![
                "read".to_owned(),
                "grep".to_owned(),
                "glob".to_owned(),
                "ls".to_owned(),
                "edit".to_owned(),
                "bash".to_owned(),
                EXPLORE_NOTE_TOOL.to_owned(),
                DB_TABLES_TOOL.to_owned(),
                DB_QUERY_TOOL.to_owned(),
            ]),
            "source_ref = {source_ref:?} 仍为 explore 名字清单（六名 + 专用名 + 两 DB 名）"
        );
        assert!(
            injections
                .tools
                .as_ref()
                .expect("tools 在场")
                .iter()
                .any(|name| name == EXPLORE_NOTE_TOOL),
            "explore 臂名字清单含 create_explore_note"
        );
        assert!(injections.preamble.is_none(), "explore 臂不注入 archi 知识");
    }
}

/// 异常：archi 臂在 change 短路之前——三种变形 `source_ref` 不得落到
/// `SessionInjections::default()`（fail-closed 分支），否则即「`source_ref` 变形
/// 丢工具」。
#[test]
fn 臂序archi在change短路之前三变形不落default() {
    for source_ref in ["chg-1/implement/executor/x", "chg-1/implement", "a/b"] {
        let injections = injections_of("archi", Some(source_ref));
        assert_eq!(
            archi_bits(&injections),
            Some((true, true)),
            "archi 臂先于 change 短路：{source_ref:?} 不得 fail-closed"
        );
        assert_ne!(
            injections,
            agent::SessionInjections::default(),
            "变形 source_ref 下注入面仍为 archi 臂（非 default）"
        );
    }
}

/// 异常：`source` 词面精确——大小写变体 / 前后空格 / 近词 / 空串均非 archi 臂
/// （走 change 短路 → `default()`）；受控词大小写敏感、零 trim 归一。
#[test]
fn source词面精确零归一() {
    for source in ["Archi", "ARCHI", " archi", "archi ", "archi-chat", ""] {
        let injections = injections_of(source, None);
        assert_eq!(
            injections.tools, None,
            "来源 {source:?} 不命中 archi 臂（大小写敏感 + 零 trim）"
        );
        assert!(injections.preamble.is_none());
        assert!(injections.finish.is_none());
        assert_eq!(
            injections.ask,
            Some(agent::AskMode::Generic),
            "来源 {source:?} 落其余来源臂（ask 位显式 Generic）"
        );
    }
}

/// 边界：降级范围单字段（D15）——`preamble` 位独立取 `knowledge()`，`tools` 与
/// `toolset` 恒定；不得出现「preamble 无 ⇒ 整注入 default」的连带失效。
#[test]
fn 降级范围单字段preamble独立() {
    let injections = injections_of("archi", None);
    let default = agent::SessionInjections::default();

    // 逐字段：知识与工具面同拍在场，且工具面与 default 明确不同（连带失效的
    // 唯一可观察形态就是「整注入 = default」）
    assert_eq!(
        injections.preamble,
        crate::archi_knowledge::knowledge(),
        "preamble 位是唯一的可选位（与 knowledge() 同源）"
    );
    assert_eq!(
        injections.tools.as_ref().map(Vec::len),
        Some(TOOL_NAMES.len() + archi_names().len()),
        "七内建 + 八 archi 名（五只读 + 三写）"
    );
    assert_eq!(
        archi_bits(&injections),
        Some((true, true)),
        "工具面不因 preamble 位缺席而降级"
    );
    assert_ne!(
        injections, default,
        "知识拼不出时只剩 preamble 缺席，注入面仍非 default"
    );
    assert_eq!(
        injections.before_done,
        Some(agent::BeforeDoneSpec::ArchiPreclose),
        "收口前自检的装配与 preamble（知识）解耦：知识降级不影响档位"
    );
    assert!(
        archi_bits(&default).is_none(),
        "default 形态零 archi 工具（对照：archi 臂工具面恒定）"
    );
}

/// 单例：`ARCHI_SOURCE` 字面量与命令层 `ARCHI_CHAT_SOURCE`、前端
/// `use-archi-chat` 三处同值（跨语言一侧由前端用例的 invoke 参数承载）。
#[test]
fn archi_source字面量单点() {
    assert_eq!(
        super::ARCHI_SOURCE,
        "archi",
        "archi 来源受控字符串单点（与 ARCHI_CHAT_SOURCE / 前端同值）"
    );
    assert_eq!(
        super::ARCHI_SOURCE.trim(),
        super::ARCHI_SOURCE,
        "字面量无前后空白（受控词精确匹配、零 trim 归一）"
    );
    assert_ne!(
        super::ARCHI_SOURCE,
        "Archi",
        "大小写敏感：首字母大写形态不命中"
    );
}

/// 正向：调用点链路——`composed.begin` 以 `SessionProvenance { source: "archi",
/// source_ref: None }` 发起，记录型假 runner 捕获的 `injections` = 装配面
/// （`assemble_injections` 直调结果）**加**首轮快照对 `preamble` 注入位的覆盖；
/// 其余注入位逐字段不变（组合根零二次改写）。
#[tokio::test]
async fn archi臂调用点链路捕获与直调全等() {
    let env = DualEnv::new("archi-arm-chain");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = composed_with_fakes(
        store,
        Arc::clone(&runner),
        Arc::clone(&sink),
        Some(("m-high".to_owned(), "m-low".to_owned())),
        81,
    );

    composed
        .begin(
            SessionRef::New,
            "架构页一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: super::ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("archi 来源发起应成功");

    // 装配面（知识段来源）→ 首轮快照合成体（本用例环境无 AGENT.md ⇒ 知识段 + 运行版本段）
    let assembled = injections_of("archi", None);
    let knowledge = assembled.preamble.clone().expect("archi 臂知识段在位");
    let snapshot = expected_body(Some(&knowledge), &env.root());
    let version = crate::sdk::preamble::version_segment(TEST_APP_VERSION).expect("版本段在场");
    assert_eq!(
        snapshot,
        format!("{knowledge}\n\n{version}"),
        "无 AGENT.md 时快照正文 = 知识段 + 运行版本段"
    );

    let captured = runner.captured_injections();
    assert_eq!(captured.len(), 1, "恰一次 open_session 捕获");
    assert_eq!(
        captured[0],
        agent::SessionInjections {
            preamble: Some(snapshot),
            ..assembled
        },
        "捕获面 = 装配面 + 首轮快照覆盖注入位（其余位逐字段不变）"
    );
    assert_eq!(
        archi_bits(&captured[0]),
        Some((true, true)),
        "链路上仍是 archi 臂双开"
    );
    assert_eq!(sink.begin_turns.load(Ordering::Relaxed), 1, "一轮已开");
}

/// 零 `toolset` 概念（异常，源码自证 AC-15 / spec「零 toolset 概念」）：注入面
/// 只有「工具名字清单」一个位——`compose.rs` 全文 `SessionToolset` / `toolset`
/// **零命中**（零计数断言，非「某处未提及」的口径）；矩阵来源仍是名字常量直接
/// `push`、`archi_matrix` 返回 `Vec<&'static str>`（零枚举 / 零 toolset 中间态）。
#[test]
fn 零toolset概念且矩阵来源为名字清单() {
    const OWN: &str = include_str!("compose.rs");

    for retired in ["SessionToolset", "toolset"] {
        assert_eq!(
            OWN.matches(retired).count(),
            0,
            "compose.rs 内 {retired} 零命中（注入面无 toolset 概念）"
        );
    }
    assert_eq!(
        OWN.matches("fn archi_matrix(phase: &str, role: &str) -> Option<Vec<&'static str>>")
            .count(),
        1,
        "矩阵单源返回工具名字清单（零枚举 / 零 toolset 中间态）"
    );
    for constant in [
        "ARCHI_DETAIL_TOOL",
        "ARCHI_SEARCH_TOOL",
        "ARCHI_RESOLVE_TOOL",
        "ARCHI_TRACE_TOOL",
        "ARCHI_CHECK_TOOL",
        "ARCHI_CONTRACT_TOOL",
        "ARCHI_ELEMENT_TOOL",
        "ARCHI_RELATION_TOOL",
    ] {
        assert_eq!(
            OWN.matches(&format!("names.push(mount::{constant});"))
                .count(),
            1,
            "archi 臂以 mount::{constant} 直接进入名字清单（恰一处）"
        );
    }
    assert_eq!(
        OWN.matches("fn assemble_injections").count(),
        1,
        "装配单点恰一处（注入面装配不分散）"
    );
}

// ---------------------------------------------------------------------------
// `finish` 位按 role 置位 + 与矩阵解耦（agent-finalize-tool AC-4 / D5）
// ---------------------------------------------------------------------------

/// 三档 role 的 `finish` 位（正向）：evaluator → EvaluatorChecklist、
/// decision → Decision、executor → None（6 份 executor md 无 finish_step 字样
/// 的一致性面）。
#[test]
fn finish位按role置位三形态() {
    let cases = [
        ("evaluator", Some(agent::FinishSpec::EvaluatorChecklist)),
        ("decision", Some(agent::FinishSpec::Decision)),
        ("executor", None),
    ];
    for (role, expected) in cases {
        let source_ref = format!("c/implement/{role}/1");
        let injections = injections_of("change", Some(&source_ref));
        assert_eq!(injections.finish, expected, "role {role} 的 finish 位");
    }
}

/// `finish` 位与 archi 矩阵解耦（关键判据，AC-4 / D5）：决策会话落
/// `(fail_phase, "decision")` 恒不命中 7 行矩阵 → `tools == 七内建`，但
/// `finish` 位 MUST NOT 随矩阵 `None` 一并丢失（否则决策会话拿不到
/// `finish_step`）。
#[test]
fn finish位与矩阵解耦_决策会话恒持收口档位() {
    let injections = injections_of("change", Some("c/implement/decision/2"));
    assert_eq!(
        injections.finish,
        Some(agent::FinishSpec::Decision),
        "决策会话收口档位在位（finish 位不随矩阵 None 丢失）"
    );
    assert_eq!(
        injections.tools,
        Some(change_arm()),
        "矩阵未命中 → 工具面为七内建 + 两 DB 名（零 archi 名）"
    );

    // 对照臂：evaluator 命中矩阵（code-review）→ 七内建 + archi_detail + archi_resolve，
    // finish 位同为 EvaluatorChecklist（两判据独立）
    let injections = injections_of("change", Some("c/code-review/evaluator/1"));
    assert_eq!(
        injections.finish,
        Some(agent::FinishSpec::EvaluatorChecklist)
    );
    assert_eq!(
        archi_bits(&injections),
        Some((true, false)),
        "对照：矩阵命中 archi_detail（无 archi_search）"
    );
    assert!(
        resolve_bit(&injections),
        "同轮另命中 archi_resolve（detail ⇒ resolve 不变量）"
    );
}

/// explore / archi 两臂 `finish: None`（边界）：专用会话与架构页通用会话不挂
/// 收口工具。
#[test]
fn 专用会话两臂零收口档位() {
    for (source, source_ref) in [
        ("explore", None),
        ("explore", Some("any/source/ref/1")),
        ("archi", None),
        ("archi", Some("c/implement/evaluator/1")),
    ] {
        let injections = injections_of(source, source_ref);
        assert_eq!(
            injections.finish, None,
            "来源 {source}（source_ref {source_ref:?}）零收口档位"
        );
    }
}

/// 未命中来源恒 default（边界）：`source` 非三者 / 未知串 → 三字段全 None。
#[test]
fn 未命中来源三字段全none且ask位显式generic() {
    for source in ["chat", "", "CHANGE", "Explore"] {
        let injections = injections_of(source, Some("c/implement/evaluator/1"));
        assert_eq!(injections.preamble, None, "来源 {source} 零 preamble");
        assert_eq!(injections.tools, None, "来源 {source} 零名字清单");
        assert_eq!(injections.finish, None, "来源 {source} 零收口档位");
        assert_eq!(
            injections.ask,
            Some(agent::AskMode::Generic),
            "来源 {source} 的 ask 位显式置位（不落 None）"
        );
    }
}

/// 非法名 `Err` 携名与来源（异常）：装配层成员校验经 `mount::lookup` 判定，
/// `Err` 面 MUST NOT 返回部分注入面。
#[test]
fn 装配层非法名err携名与来源() {
    use super::injected;
    let provenance = SessionProvenance {
        source: "change".to_owned(),
        source_ref: None,
    };
    let error = injected(
        &["read", "no_such_tool"],
        None,
        None,
        Some(agent::AskMode::Generic),
        None,
        &provenance,
    )
    .expect_err("清单外名字应 Err");
    assert!(
        error.contains("no_such_tool"),
        "文案携非法名（可归因）: {error}"
    );
    assert!(
        error.contains("change"),
        "文案携来源（装配面唯一可归因处）: {error}"
    );
    assert!(
        error.starts_with("注入面非法工具名"),
        "文案前缀与 mount 侧统一: {error}"
    );
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`assemble_injections` 四臂显式置位 ask 位（装配链入口）
// ---------------------------------------------------------------------------

/// explore 臂（正向，AC-1）：`ask == Some(Generic)`；`tools` 清单逐名不变（七件
/// 含 `create_explore_note`）；名字清单内不含 `ask_user_question`（ask 不占清单）。
#[test]
fn 装配explore臂ask位generic且清单零ask工具名() {
    let injections = injections_of("explore", None);
    assert_eq!(
        injections.ask,
        Some(agent::AskMode::Generic),
        "explore 臂 = Generic（只阻塞，零编排广播）"
    );
    assert_eq!(injections.finish, None, "explore 臂无收口工具");
    let names = injections.tools.as_deref().expect("explore 臂下发名字清单");
    assert_eq!(names.len(), 9, "六件 + create_explore_note + 两 DB 名");
    assert!(
        names
            .iter()
            .any(|name| name == crate::sdk::mount::EXPLORE_NOTE_TOOL),
        "清单含 explore 专用工具"
    );
    assert!(
        !names.iter().any(|name| name == "ask_user_question"),
        "ask 不占名字清单（按位追加的基线工具）"
    );
}

/// archi 臂（正向，参数化 2 形态 source_ref）：`ask == Some(Generic)`；十五名（七内建 +
/// 八 archi 工具）+ `preamble` 在场；`source_ref` 取任意值不改变该臂。
#[test]
fn 装配archi臂ask位generic且十五名与preamble在场() {
    for source_ref in [None, Some("add-feature/dev-design/executor/1")] {
        let injections = injections_of("archi", source_ref);
        assert_eq!(
            injections.ask,
            Some(agent::AskMode::Generic),
            "archi 臂 = Generic（source_ref={source_ref:?} 不改变该臂）"
        );
        assert!(injections.preamble.is_some(), "archi 臂 preamble 在场");
        let names = injections.tools.as_deref().expect("archi 臂下发名字清单");
        assert_eq!(names.len(), 15, "七件 + 八 archi 名（五只读 + 三写）");
        assert_eq!(
            archi_bits(&injections),
            Some((true, true)),
            "detail / search 双开"
        );
        assert!(resolve_bit(&injections), "archi 臂含 archi_resolve");
        assert!(
            names
                .iter()
                .any(|name| name == crate::sdk::mount::ARCHI_CHECK_TOOL),
            "archi 臂含 archi_check"
        );
        assert!(
            names
                .iter()
                .any(|name| name == crate::sdk::mount::ARCHI_TRACE_TOOL),
            "archi 臂含 archi_trace"
        );
    }
}

/// change 臂（正向，组合 4 源形态 × 3 role，AC-2）：全部 `ask == Some(Flow)`
///（**不分 role / 不分矩阵命中**）；`finish` 位按 role 各自置位。
#[test]
fn 装配change臂ask位恒flow且finish按role置位() {
    let source_refs = [
        "add-feature/implement/executor/1",
        "add-feature/code-review/evaluator/2",
        "add-feature/implement/decision/1",
        // 畸形源（段数不足 / 空串）：role 解析失败但 ask 位不变
        "add-feature",
        "",
    ];
    for source_ref in source_refs {
        let injections = injections_of("change", Some(source_ref));
        assert_eq!(
            injections.ask,
            Some(agent::AskMode::Flow),
            "change 臂恒 Flow（source_ref={source_ref:?}）"
        );
        let role = source_ref.split('/').nth(2).unwrap_or("");
        let expect_finish = match role {
            "evaluator" => Some(agent::FinishSpec::EvaluatorChecklist),
            "decision" => Some(agent::FinishSpec::Decision),
            _ => None,
        };
        assert_eq!(
            injections.finish, expect_finish,
            "finish 位按 role 置位（source_ref={source_ref:?}）"
        );
    }
}

/// 其余来源臂显式 Generic（正向，参数化 2 形态，AC-1 / R8）：`debug` 与「不传
/// 来源」→ `ask == Some(Generic)`、其余三位全 None；**不是**
/// `SessionInjections::default()`（`default().ask == None`）。
#[test]
fn 装配其余来源臂显式generic而非default() {
    for source in ["debug", ""] {
        let injections = injections_of(source, None);
        assert_eq!(
            injections.ask,
            Some(agent::AskMode::Generic),
            "source={source:?} 臂 = Generic（显式置位）"
        );
        assert_eq!(injections.preamble, None);
        assert_eq!(injections.tools, None);
        assert_eq!(injections.finish, None);
        assert_ne!(
            injections,
            agent::SessionInjections::default(),
            "MUST NOT default()（其 ask = None 即静默禁用）"
        );
    }
}

/// 逐臂 `ask` 位穷举（边界，参数化 6 形态）：任何来源都不落 `None`（首期无禁用
/// 场景，D13）。
#[test]
fn 装配逐臂ask位穷举恒some() {
    let cases: [(&str, agent::AskMode); 6] = [
        ("explore", agent::AskMode::Generic),
        ("archi", agent::AskMode::Generic),
        ("change", agent::AskMode::Flow),
        ("debug", agent::AskMode::Generic),
        ("", agent::AskMode::Generic),
        ("未知来源", agent::AskMode::Generic),
    ];
    for (source, expect) in cases {
        let injections = injections_of(source, Some("add-feature/implement/executor/1"));
        assert_eq!(
            injections.ask,
            Some(expect),
            "source={source:?} 的 ask 位 = {expect:?}（任何来源都不落 None）"
        );
    }
}

/// 零 `default()` 兜底自证（异常，源码自证，R8）：`compose.rs` 的
/// `assemble_injections` 函数体零 `SessionInjections::default()` 命中，其余来源臂
/// 为显式结构字面量。
#[test]
fn 装配函数体零default兜底() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/compose.rs"),
    )
    .expect("读取 compose.rs");
    let start = own
        .find("fn assemble_injections(")
        .expect("assemble_injections 在场");
    let rest = &own[start..];
    let end = rest
        .find("\nfn ")
        .filter(|offset| *offset > 0)
        .unwrap_or(rest.len());
    let body = &rest[..end];
    assert!(
        !body.contains("SessionInjections::default()"),
        "assemble_injections 体内零 default() 命中（逐臂显式置位）"
    );
    assert!(
        body.contains("ask: Some(agent::AskMode::Generic)"),
        "其余来源臂为显式结构字面量（四字段全给）"
    );
}

/// 非法名 `Err` 语义零改（异常）：注册表含非法名 → 既有 `Err`（文案携非法名与
/// 来源），零 ask 相关新增分支干扰。
#[test]
fn 装配非法名err语义零改() {
    // `injected` 单点的 Err 文案由未知来源的合成名字清单触发——经 mount 校验
    let error = crate::sdk::mount::definitions(
        &agent::SessionInjections {
            preamble: None,
            tools: Some(vec!["no_such_tool".to_owned()]),
            finish: None,
            ask: Some(agent::AskMode::Generic),
            protect: None,
            before_done: None,
        },
        "",
    )
    .expect_err("非法名应 Err");
    assert!(error.contains("no_such_tool"), "文案携非法名: {error}");
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`compose_turn` 两实参（注册表 + ask port）贯通
// ---------------------------------------------------------------------------

/// 记录式假 `AskPort`（组合面用具：把「组合根 → 执行体」的广播拍记成序）。
#[derive(Default)]
struct RecordingAskPort {
    calls: Mutex<Vec<&'static str>>,
    payloads: Mutex<Vec<orchestration::state::AskPayload>>,
}

impl RecordingAskPort {
    fn labels(&self) -> Vec<&'static str> {
        self.calls.lock().expect("调用记录锁不可中毒").clone()
    }

    fn payloads(&self) -> Vec<orchestration::state::AskPayload> {
        self.payloads.lock().expect("载荷记录锁不可中毒").clone()
    }
}

impl orchestration::port::AskPort for RecordingAskPort {
    fn ask_started(&self, ask: orchestration::state::AskPayload) {
        self.calls
            .lock()
            .expect("调用记录锁不可中毒")
            .push("started");
        self.payloads.lock().expect("载荷记录锁不可中毒").push(ask);
    }

    fn ask_resolved(&self) {
        self.calls
            .lock()
            .expect("调用记录锁不可中毒")
            .push("resolved");
    }
}

/// 注册表单表共享（正向，DD3 的机械判据）：`compose_turn(…, Arc::clone(&reg), …)`
/// 后组合根内的内核与门面指的是**同一张表**——外部 `reg.answer` 能命中引擎侧
/// 登记（登记 → 外部应答 → 接收方收到）。
#[tokio::test]
async fn compose_turn的注册表经双通道注入为同一张表() {
    let env = DualEnv::new("ask-shared-registry");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "ask 供应");
    seed_sdk_instance(&env, "ask 实例", Some(provider_id));
    let registry = Arc::new(agent::AskRegistry::default());

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::clone(&registry),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        Some(Arc::new(RecordingAskPort::default())),
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");

    // 引擎侧登记的槽（模拟执行体进入阻塞前）经外部同一张表被应答
    let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
    assert!(
        registry.register("core-session-shared", tx),
        "外部登记（与组合根同一张表）"
    );
    assert!(
        registry
            .answer("core-session-shared", "共享表应答".to_owned())
            .is_ok(),
        "外部应答命中引擎侧登记"
    );
    assert_eq!(rx.try_recv().expect("收到"), "共享表应答");
    drop(composed);
}

/// 应答轮询：起轮后由测试侧等待注册表登记（登记点由执行体异步抵达）。
async fn answer_until_registered(registry: &Arc<agent::AskRegistry>, key: &str, text: &str) {
    for _ in 0..3000 {
        match registry.answer(key, text.to_owned()) {
            Ok(()) => return,
            Err(error) => {
                assert_eq!(error, "当前无等待中的 ask", "仅登记未完成时重试: {error}");
                tokio::task::yield_now().await;
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
        }
    }
    panic!("等待 ask 登记超时（key={key}）");
}

/// `ask_port` 两形态（边界，参数化 2 形态，AC-2）：模型真的调用
/// `ask_user_question` →
/// - `Some(port)`：假 port 观测到 `["started","resolved"]` 两拍且载荷 `session_id`
///   等于组合根铸的 core 会话 id（组合根 → 门面 → 泵 → 执行体的贯通判据）；
/// - `None`：该调用以 `is_error` 回灌（DD2 防御臂），轮不中断。
///
/// 两形态都以脚本化 SSE 桩作模型边界——「组合成功」由此升级为「组合根注入的
/// 端口真的被执行体吃到」。
#[tokio::test]
async fn compose_turn的ask_port两形态均贯通执行体() {
    // Some 形态：广播两拍 + 载荷键为 core 会话 id
    let env = DualEnv::new("ask-port-shape-Some");
    let stores = env.stores();
    let stub = crate::ask_scripted_provider::AskScriptedProvider::new(
        "compose-flow",
        "tu_compose_ask",
        "选哪个？",
        &["甲", "乙"],
    );
    let provider_id = seed_provider_at(stores, "ask port 供应", &stub.base_url);
    seed_sdk_instance(&env, "ask port 实例", Some(provider_id));
    let registry = Arc::new(agent::AskRegistry::default());
    let port = Arc::new(RecordingAskPort::default());
    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::clone(&registry),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        Some(Arc::clone(&port) as Arc<dyn orchestration::port::AskPort>),
        None,
        TEST_APP_VERSION,
    )
    .expect("Some 形态组合成功");
    let running = composed
        .begin(
            SessionRef::New,
            "组合根 ask 一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: "change".to_owned(),
                source_ref: Some("chg-ask/implement/executor/1".to_owned()),
            },
        )
        .expect("begin 应成功");
    let session_id = running.session_id.clone();
    let answerer = {
        let registry = Arc::clone(&registry);
        let key = session_id.clone();
        tokio::spawn(async move { answer_until_registered(&registry, &key, "甲").await })
    };
    let outcome = running.drive(|_output| {}).await;
    answerer.await.expect("应答任务结束");

    assert_eq!(
        outcome.status,
        agent::AgentRunStatus::Completed,
        "应答后同 turn 收口"
    );
    assert_eq!(port.labels(), vec!["started", "resolved"], "两拍各一次");
    let payloads = port.payloads();
    assert_eq!(payloads.len(), 1, "started 载荷一条");
    assert_eq!(
        payloads[0].session_id.as_deref(),
        Some(session_id.as_str()),
        "载荷 session_id = 组合根铸的 core 会话 id"
    );
    assert_eq!(
        payloads[0].tool_call_id.as_deref(),
        Some("tu_compose_ask"),
        "载荷 tool_call_id = 本次 tool_use id"
    );

    // None 形态：Flow 档无 port → is_error 防御臂（不悬挂）
    let env_none = DualEnv::new("ask-port-shape-None");
    let stores_none = env_none.stores();
    let stub_none = crate::ask_scripted_provider::AskScriptedProvider::new(
        "compose-flow-none",
        "tu_compose_no_port",
        "无编排面",
        &["x"],
    );
    let provider_none = seed_provider_at(stores_none, "ask 无 port 供应", &stub_none.base_url);
    seed_sdk_instance(&env_none, "ask 无 port 实例", Some(provider_none));
    let composed_none = compose_turn(
        stores_none,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env_none.store(),
        None,
        Path::new(&env_none.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("None 形态组合成功");
    let running_none = composed_none
        .begin(
            SessionRef::New,
            "无 port 一轮".to_owned(),
            ctx(&env_none.root()),
            SessionProvenance {
                source: "change".to_owned(),
                source_ref: Some("chg-ask/implement/executor/1".to_owned()),
            },
        )
        .expect("begin 应成功");
    let mut observed: Vec<agent::AgentEventKind> = Vec::new();
    let outcome_none = running_none
        .drive(|output| {
            if let agent::KernelOutput::Observation(event) = output {
                observed.push(event.kind);
            }
        })
        .await;
    assert_eq!(
        outcome_none.status,
        agent::AgentRunStatus::Completed,
        "防御臂不中断 run"
    );
    assert_eq!(
        tool_result_in(&observed, "tu_compose_no_port"),
        Some(("ask 编排状态面未装配".to_owned(), true)),
        "None 形态以 is_error 回灌 DD2 防御文案"
    );
}

/// change 来源端到端（组合，AC-2 的装配链侧证）：`source="change"` +
/// `source_ref = <change>/implement/executor/1` → `RunStarted.tools` 同样含
/// `ask_user_question`（同名覆盖不因来源而变），且 ask 项排在名字清单末位
/// （按位追加、不占名字清单）。
#[tokio::test(start_paused = true)]
async fn 装配产物真实驱动_change来源runstarted含ask工具() {
    use crate::sdk::mount::{ARCHI_CHECK_TOOL, ARCHI_DETAIL_TOOL, ARCHI_RESOLVE_TOOL};

    let env = DualEnv::new("drive-change-ask");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "驱动供应change");
    seed_sdk_instance(&env, "驱动实例change", Some(provider_id));
    let store = stores.for_root(&env.root()).expect("for_root 应成功");

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::New,
            "change 驱动一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: "change".to_owned(),
                source_ref: Some("chg-ask/implement/executor/1".to_owned()),
            },
        )
        .expect("begin 应成功");
    let session_id = running.session_id.clone();
    drop(running.drive(|_output| {}).await);

    let transcript = store.list_session_events(&session_id).expect("转录应成功");
    let agent::AgentEventKind::RunStarted { tools, .. } = &transcript.first().expect("非空").kind
    else {
        panic!("转录首事件应为 RunStarted，实际: {:?}", transcript.first());
    };
    let expected: Vec<String> = TOOL_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .chain(std::iter::once(ARCHI_DETAIL_TOOL.to_owned()))
        .chain(std::iter::once(ARCHI_RESOLVE_TOOL.to_owned()))
        .chain(std::iter::once(ARCHI_CHECK_TOOL.to_owned()))
        .chain(std::iter::once(DB_TABLES_TOOL.to_owned()))
        .chain(std::iter::once(DB_QUERY_TOOL.to_owned()))
        .chain(std::iter::once("ask_user_question".to_owned()))
        .collect();
    assert_eq!(
        tools, &expected,
        "change 来源的 RunStarted.tools = 七内建 + 矩阵命中的 archi 工具 + 两 DB 名 + ask（末位）"
    );
    assert!(
        !tools[..tools.len() - 1].contains(&"ask_user_question".to_owned()),
        "ask 不占名字清单（仅末位按位追加）"
    );
}

/// 手工构造 `ask: None` 的注入面（不经 `assemble_injections`，异常 / AC-3）：
/// 名单投影不含 `ask_user_question`——`RunStarted.tools` 随该名单派生，故「显式
/// 禁用」在组合根下游等价于硬禁用。
#[test]
fn 手工构造ask位none的注入面零ask名单项() {
    use crate::sdk::mount;

    let injections = agent::SessionInjections {
        preamble: None,
        tools: None,
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    };
    let mounts = mount::definitions(&injections, "").expect("内建名单装配应成功");
    let names: Vec<String> = mounts
        .iter()
        .map(|mount| mount.definition.name.clone())
        .collect();
    assert_eq!(
        names,
        seven(),
        "ask: None → 名单恰七内建（零 ask 项、零 finish 项）"
    );
    assert!(
        !names.iter().any(|name| name == "ask_user_question"),
        "显式禁用面: 名单零 ask 工具"
    );
    // 对照臂：装配链产出的注入面（任何来源）都带 ask 位，故上面形态只能手工构造
    for source in ["explore", "archi", "change", "debug"] {
        assert!(
            injections_of(source, Some("chg/implement/executor/1"))
                .ask
                .is_some(),
            "来源 {source} 的装配面 ask 位恒 Some（禁用形态不经装配链）"
        );
    }
}

// ---------------------------------------------------------------------------
// steer 注册表注入缝：组合根只透传（第 5 实参紧跟 ask_registry），引擎门面不
// 参与；登记 / 除名的行为面归 `kernel_test.rs`，本节锁「注入的实例即内核登记的
// 那张表」这一组合事实。
// ---------------------------------------------------------------------------

/// 透传同一实例（正向，AC-1 的组合行）：以测试持有的 `Arc<SteerRegistry>` 传入
/// → `begin` 返 `RunningTurn` → 同一实例 `request(&running.session_id)` → `Ok`
/// （非自铸的第二张表）。
#[tokio::test(start_paused = true)]
async fn compose_turn透传steer实例_begin后同一实例可请求() {
    let env = DualEnv::new("steer-inject");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "steer 注入供应");
    seed_sdk_instance(&env, "steer 注入实例", Some(provider_id));
    let steers = Arc::new(agent::SteerRegistry::default());

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::clone(&steers),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::New,
            "steer 注入一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");

    steers
        .request(
            &running.session_id,
            agent::SteerMessage {
                text: "组合根注入的那张表".to_owned(),
                ack: tokio::sync::oneshot::channel().0,
            },
        )
        .expect("同一实例命中（非自铸的第二张表）");
    let _ = running.drive(|_output| {}).await;
}

/// 生命周期闭合（正向，AC-3 的组合行）：`begin` 后驱动至收敛 → 同一实例
/// `request` → `Err`（`converge` 除名经注入表生效）。
#[tokio::test(start_paused = true)]
async fn compose_turn注入实例随轮收口除名() {
    let env = DualEnv::new("steer-lifecycle");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "steer 生命周期供应");
    seed_sdk_instance(&env, "steer 生命周期实例", Some(provider_id));
    let steers = Arc::new(agent::SteerRegistry::default());

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::clone(&steers),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("解析应成功");
    let running = composed
        .begin(
            SessionRef::New,
            "steer 生命周期一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功");
    let session_id = running.session_id.clone();
    let outcome = running.drive(|_output| {}).await;
    assert!(
        matches!(
            outcome.status,
            agent::AgentRunStatus::Failed | agent::AgentRunStatus::Stopped
        ),
        "不可达 provider 快失败收敛，实际: {:?}",
        outcome.status
    );

    let error = steers
        .request(
            &session_id,
            agent::SteerMessage {
                text: "收口后到达".to_owned(),
                ack: tokio::sync::oneshot::channel().0,
            },
        )
        .expect_err("收口后同一实例 miss");
    assert_eq!(error, "会话已收口，补充说明不可送达");
}

/// 实例隔离（边界）：两次 `compose_turn` 各传不同 `Arc` → 各自 `begin` 后只命中
/// 本表（互不串表）。
#[tokio::test(start_paused = true)]
async fn 两次compose_turn各自的steer实例互不串表() {
    let env = DualEnv::new("steer-isolated");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "steer 隔离供应");
    seed_sdk_instance(&env, "steer 隔离实例", Some(provider_id));
    let left = Arc::new(agent::SteerRegistry::default());
    let right = Arc::new(agent::SteerRegistry::default());

    let left_turn = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::clone(&left),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("左表解析应成功");
    let right_turn = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::clone(&right),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("右表解析应成功");

    let left_running = left_turn
        .begin(
            SessionRef::New,
            "左表一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("左表 begin 应成功");
    let right_running = right_turn
        .begin(
            SessionRef::New,
            "右表一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("右表 begin 应成功");

    left.request(
        &left_running.session_id,
        agent::SteerMessage {
            text: "左表".to_owned(),
            ack: tokio::sync::oneshot::channel().0,
        },
    )
    .expect("左表命中本会话");
    assert!(
        left.request(
            &right_running.session_id,
            agent::SteerMessage {
                text: "串表".to_owned(),
                ack: tokio::sync::oneshot::channel().0,
            }
        )
        .is_err(),
        "左表不命中右表会话"
    );
    right
        .request(
            &right_running.session_id,
            agent::SteerMessage {
                text: "右表".to_owned(),
                ack: tokio::sync::oneshot::channel().0,
            },
        )
        .expect("右表命中本会话");
    let _ = left_running.drive(|_output| {}).await;
    let _ = right_running.drive(|_output| {}).await;
}

/// 解析失败零接线（异常，参数化 2 成因）：无默认 agent / 显式不存在 id 两 `Err`
/// → steer 表零触点（`request` 仍 `Err`），`Err` 文案零改动。
#[test]
fn 解析失败时steer表零触点() {
    let env = DualEnv::new("steer-resolve-err");
    let stores = env.stores();
    let steers = Arc::new(agent::SteerRegistry::default());

    for agent in [None, Some(404)] {
        let error = err_of(compose_turn(
            stores,
            Arc::new(StopRegistry::new()),
            Arc::new(SessionStreamRegistry::new()),
            Arc::new(agent::AskRegistry::default()),
            Arc::clone(&steers),
            env.store(),
            agent,
            Path::new(&env.root()),
            None,
            None,
            TEST_APP_VERSION,
        ));
        assert!(
            error.contains("默认 agent") || error.contains("404"),
            "既有解析 Err 文案零改动，实际: {error}"
        );
        assert!(
            steers
                .request(
                    "ses-any",
                    agent::SteerMessage {
                        text: "无主".to_owned(),
                        ack: tokio::sync::oneshot::channel().0,
                    }
                )
                .is_err(),
            "解析失败零接线（表内零条目）"
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更：两 DB 只读工具在会话可见性两臂（compose 单源）与装配原料
//
// 观测口径：assembled 名字清单是「可见性单源」；`compose_turn` 侧只断真实构造链
// 可达（双库原料齐备 → begin 成功 → 会话行落 workspace 库），库身份锚的实例面
// 归 `store_test.rs` / `runner_test.rs`。
// ---------------------------------------------------------------------------

/// 两 DB 工具名在名单中的出现次数（「各恰一次」断言缝）。
fn db_name_counts(names: &[String]) -> (usize, usize) {
    (
        names.iter().filter(|name| *name == DB_TABLES_TOOL).count(),
        names.iter().filter(|name| *name == DB_QUERY_TOOL).count(),
    )
}

/// 正向（AC-9）：change 臂全矩阵 7 行 + 3 畸形 + 缺席 → 每条名单**恒**含两 DB
/// 名各恰一次（不分 phase / 不分矩阵命中）；且两名排在 archi 名之后（尾段）。
#[test]
fn change臂全矩阵每行恒含两db名各恰一次() {
    let mut source_refs: Vec<String> = Vec::new();
    for (phase, role) in [
        ("implement", "executor"),
        ("implement", "evaluator"),
        ("dev-design", "executor"),
        ("code-review", "evaluator"),
        ("acceptance", "evaluator"),
        ("test-gen", "executor"),
        ("archive", "spec_sync"),
    ] {
        source_refs.push(format!("add-feature/{phase}/{role}/1"));
    }
    source_refs.extend([
        "add-feature/implement/executor".to_owned(),
        "add-feature/implement/executor/x".to_owned(),
        String::new(),
    ]);
    for source_ref in &source_refs {
        let injections = injections_of("change", Some(source_ref));
        let names = injections.tools.as_ref().expect("change 臂 tools 恒 Some");
        assert_eq!(
            db_name_counts(names),
            (1, 1),
            "source_ref {source_ref:?}: 两 DB 名各恰一次"
        );
        assert_eq!(
            names[names.len() - 1],
            DB_QUERY_TOOL,
            "source_ref {source_ref:?}: db_query 收尾（矩阵之后恒 push）"
        );
        assert_eq!(
            names[names.len() - 2],
            DB_TABLES_TOOL,
            "source_ref {source_ref:?}: db_tables 次末位"
        );
        assert_eq!(
            injections.ask,
            Some(agent::AskMode::Flow),
            "source_ref {source_ref:?}: ask 档位恒 Flow"
        );
    }
    // 缺席 source_ref 同样恒含两名
    let absent = injections_of("change", None);
    let names = absent.tools.as_ref().expect("tools 恒 Some");
    assert_eq!(db_name_counts(names), (1, 1), "source_ref 缺席亦含两名");
}

/// 异常（AC-9 / AC-11）：archi 臂十五名与 debug 臂（`tools = None`）**都不含**两 DB
/// 名（archi / debug 会话调 db_query 走成员校验拒绝臂）。
#[test]
fn archi臂与debug臂均不含两db名() {
    let archi = injections_of("archi", None);
    let archi_names = archi.tools.as_ref().expect("archi 臂 tools 在场");
    assert_eq!(archi_names.len(), 15, "archi 臂十五名（七内建 + 八 archi）");
    assert_eq!(db_name_counts(archi_names), (0, 0), "archi 臂不含两 DB 名");
    assert!(
        archi.preamble.is_some(),
        "archi 臂 preamble 在场（臂语义零改动）"
    );

    for source in ["debug", "unknown-source", ""] {
        let injections = injections_of(source, Some("add-feature/implement/executor/1"));
        assert_eq!(
            injections.tools, None,
            "来源 {source:?}: tools = None（内建七件底座，不含 DB 名）"
        );
        assert_eq!(
            injections.ask,
            Some(agent::AskMode::Generic),
            "来源 {source:?}: ask 恒显式 Generic"
        );
    }
}

/// 正向 / 异常（AC-9 成员校验）：`injected` 对两 DB 名命中 `mount::lookup`（不
/// `Err`），未知名仍 `Err` 且文案携名与来源。
#[test]
fn injected成员校验_db名命中且未知名err() {
    use super::injected;

    let provenance = SessionProvenance {
        source: "change".to_owned(),
        source_ref: Some("add-feature/implement/executor/1".to_owned()),
    };
    let ok = injected(
        &[DB_TABLES_TOOL, DB_QUERY_TOOL],
        None,
        None,
        Some(agent::AskMode::Flow),
        None,
        &provenance,
    )
    .expect("两 DB 名在挂载清单内");
    assert_eq!(
        ok.tools,
        Some(vec![DB_TABLES_TOOL.to_owned(), DB_QUERY_TOOL.to_owned()]),
        "名字清单原样落地"
    );
    assert_eq!(ok.ask, Some(agent::AskMode::Flow));

    let error = injected(&["fly", DB_QUERY_TOOL], None, None, None, None, &provenance)
        .expect_err("未知名应 Err");
    assert!(error.contains("fly"), "文案携非法名: {error}");
    assert!(error.contains("change"), "文案携来源: {error}");
}

/// 组合行（AC-10）：`compose_turn` 真实构造链（双库原料 = `stores.global_shared()`
/// + 会话 workspace 库实例）→ `begin` 成功、会话行落 workspace 库、库文件无二次
/// open 冲突（不 panic）。
#[tokio::test(start_paused = true)]
async fn compose_turn双库原料齐备后begin成功且会话行落workspace库() {
    let env = DualEnv::new("db-stores");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "双库原料供应");
    seed_sdk_instance(&env, "双库原料实例", Some(provider_id));

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("双库原料齐备 → 解析应成功");

    let running = composed
        .begin(
            SessionRef::New,
            "双库原料一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: "change".to_owned(),
                source_ref: Some("add-feature/implement/executor/1".to_owned()),
            },
        )
        .expect("双库装配后 begin 应成功");
    drop(running);

    // 会话行落 workspace 库（同一实例，无二次 open / 无锁冲突）
    let models = env.store().list_models().expect("workspace 库读面应成功");
    let session_count = models
        .iter()
        .find(|model| model.name == "session")
        .expect("session 模型行在清单")
        .count;
    assert_eq!(session_count, 1, "begin 落一行会话到 workspace 库");
    assert_eq!(
        models
            .iter()
            .find(|model| model.name == "phase")
            .expect("phase 模型行在清单")
            .count,
        0,
        "零相位写入（装配不改数据面）"
    );
}

/// 正向（AC-9 组合行：两臂下发面）：explore 与 change 两 provenance 各 `begin`
/// 一轮 → 捕获的 `TurnRequest.injections.tools` 均含两 DB 名，且与
/// `assemble_injections` 单源一致（装配链无第二份名字清单）。
#[tokio::test]
async fn compose_turn两臂下发面均含两db名且与装配单源一致() {
    let env = DualEnv::new("db-arms");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = composed_with_fakes(
        store,
        Arc::clone(&runner),
        Arc::clone(&sink),
        Some(("m-high".to_owned(), "m-low".to_owned())),
        85,
    );

    let arms: [(&str, Option<&str>); 2] = [
        ("explore", None),
        ("change", Some("add-feature/implement/executor/1")),
    ];
    for (source, source_ref) in arms {
        composed
            .begin(
                SessionRef::New,
                format!("下发面一轮: {source}"),
                ctx(&env.root()),
                SessionProvenance {
                    source: source.to_owned(),
                    source_ref: source_ref.map(str::to_owned),
                },
            )
            .unwrap_or_else(|error| panic!("来源 {source:?} begin 应成功: {error}"));
    }

    let captured = runner.captured_injections();
    assert_eq!(captured.len(), 2, "两臂各捕获一次");
    for ((source, source_ref), injections) in arms.into_iter().zip(captured) {
        let names = injections.tools.as_ref().expect("两臂 tools 均在场");
        assert_eq!(
            db_name_counts(names),
            (1, 1),
            "来源 {source:?}: 两 DB 名各恰一次"
        );
        assert_eq!(
            injections.tools,
            injections_of(source, source_ref).tools,
            "来源 {source:?}: 下发面与 assemble_injections 单源一致（无第二份清单）"
        );
    }
}

/// 边界（AC-10 组合行：身份锚）：会话 `cwd` 取 worktree（与主仓 root 不同路径）→
/// 装配的 workspace 库句柄仍是 root 对应实例（`Arc::ptr_eq`），库身份不经 `cwd`
/// 派生——worktree 路径上不产生第二个库句柄、不留第二份会话行。
#[tokio::test(start_paused = true)]
async fn compose_turn身份锚恒主仓root不随会话cwd的worktree派生() {
    let env = DualEnv::new("db-anchor");
    let stores = env.stores();
    let provider_id = seed_provider(stores, "身份锚供应");
    seed_sdk_instance(&env, "身份锚实例", Some(provider_id));

    let worktree = tempfile::Builder::new()
        .prefix("compose-test-db-anchor-worktree-")
        .tempdir()
        .expect("创建 worktree 临时目录失败");
    let worktree_path = worktree.path().to_string_lossy().into_owned();
    assert_ne!(worktree_path, env.root(), "worktree 与主仓 root 是两条路径");

    let store = env.store();
    let root_store = stores.for_root(&env.root()).expect("for_root 应成功");
    assert!(
        Arc::ptr_eq(&store, &root_store),
        "命令层注入的 workspace 库实例即 root 对应实例（无二次 open）"
    );

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        Arc::clone(&store),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("双库原料齐备 → 解析应成功");

    // 会话 cwd 取 worktree：DB 句柄不经 cwd 派生（库身份锚恒主仓 root）
    let running = composed
        .begin(
            SessionRef::New,
            "身份锚一轮".to_owned(),
            ctx(&worktree_path),
            SessionProvenance {
                source: "change".to_owned(),
                source_ref: Some("add-feature/implement/executor/1".to_owned()),
            },
        )
        .expect("会话 cwd 为 worktree 时 begin 应成功");
    drop(running);

    let root_sessions = env
        .store()
        .list_sessions(None, None)
        .expect("root 库清单应成功");
    assert_eq!(root_sessions.len(), 1, "会话行落主仓 root 库");

    let worktree_store = stores
        .for_root(&worktree_path)
        .expect("for_root(worktree) 应成功");
    assert!(
        !Arc::ptr_eq(&worktree_store, &root_store),
        "worktree 路径不共享 root 库句柄（两条不同库）"
    );
    let worktree_sessions = worktree_store
        .list_sessions(None, None)
        .expect("worktree 库清单应成功");
    assert!(
        worktree_sessions.is_empty(),
        "worktree 路径零会话行（库身份锚不经 cwd 派生）"
    );
}

// ---------------------------------------------------------------------------
// efforts 原值带出（AC-6 组合根半边 / AC-8 取值链零回归）：provider 的
// `efforts` 原样下行、零协议门控、零校验；`web_search` 的门控单点不受影响。
// ---------------------------------------------------------------------------

/// 两档 effort fixture。
fn efforts_of(high: &str, low: &str) -> store::AgentEffortTiers {
    store::AgentEffortTiers {
        high: high.to_owned(),
        low: low.to_owned(),
    }
}

/// 可指定 effort / 开关 / 可空列的 sdk provider fixture（端点 discard，解析仅
/// 组装不触网络）。
fn seed_provider_with_efforts(
    stores: &WorkspaceStores,
    name: &str,
    protocol: AgentProviderProtocol,
    efforts: store::AgentEffortTiers,
    web_search: bool,
    context_length: Option<u64>,
    max_tokens: Option<u64>,
) -> i64 {
    let provider = AgentProviderRecord::new(
        name.to_owned(),
        protocol,
        "http://127.0.0.1:9/v1".to_owned(),
        "sk-compose".to_owned(),
        AgentModelTiers {
            high: "m-high".to_owned(),
            medium: "m-medium".to_owned(),
            low: "m-low".to_owned(),
        },
        context_length,
        max_tokens,
    )
    .with_web_search(web_search)
    .with_efforts(efforts);
    stores
        .global()
        .upsert_agent_provider(provider)
        .expect("落 provider fixture")
        .id
}

/// 解析产物摘取（`ResolvedEngine` 不实现 Debug，`expect` 不可用）。
fn resolve_of(env: &DualEnv, instance_id: i64) -> super::ResolvedEngine {
    match super::resolve_agent_engine(env.stores(), env.store().as_ref(), Some(instance_id)) {
        Ok(resolved) => resolved,
        Err(error) => panic!("解析应成功: {error}"),
    }
}

#[test]
fn resolve_sdk臂原样带出efforts且两协议同形零门控() {
    for protocol in [
        AgentProviderProtocol::Openai,
        AgentProviderProtocol::Anthropic,
    ] {
        let env = DualEnv::new("efforts-protocol");
        let stores = env.stores();
        let provider_id = seed_provider_with_efforts(
            stores,
            "协议供应",
            protocol,
            efforts_of("max", "low"),
            false,
            None,
            None,
        );
        let instance_id = seed_sdk_instance(&env, "协议实例", Some(provider_id));

        let resolved = resolve_of(&env, instance_id);

        assert_eq!(
            resolved.efforts,
            efforts_of("max", "low"),
            "{protocol:?} 臂原样带出（零门控：两协议结果同形）"
        );
    }
}

#[test]
fn resolve_sdk臂两档皆空时带出空串不落缺省字面() {
    let env = DualEnv::new("efforts-empty");
    let stores = env.stores();
    let provider_id = seed_provider_with_efforts(
        stores,
        "空档供应",
        AgentProviderProtocol::Openai,
        store::AgentEffortTiers::default(),
        false,
        None,
        None,
    );
    let instance_id = seed_sdk_instance(&env, "空档实例", Some(provider_id));

    let resolved = resolve_of(&env, instance_id);

    assert_eq!(
        resolved.efforts.high, "",
        "两档空串原样带出（不落 None / 缺省字面）"
    );
    assert_eq!(resolved.efforts.low, "");
}

#[test]
fn resolve_sdk臂目录外自定义值原样带出组合根零校验() {
    for (high, low) in [("ultra-thinking", "none"), ("MAX", "a b")] {
        let env = DualEnv::new("efforts-custom");
        let stores = env.stores();
        let provider_id = seed_provider_with_efforts(
            stores,
            "自定义供应",
            AgentProviderProtocol::Anthropic,
            efforts_of(high, low),
            false,
            None,
            None,
        );
        let instance_id = seed_sdk_instance(&env, "自定义实例", Some(provider_id));

        let resolved = resolve_of(&env, instance_id);

        assert_eq!(
            resolved.efforts,
            efforts_of(high, low),
            "目录外取值 ({high:?}, {low:?}) 原样带出（组合根零校验）"
        );
    }
}

/// 解析期取值链观察面（窗长 / 上限 / 三档模型名）。
type ResolvedChainView = (Option<u64>, Option<u64>, String, String, String);

#[test]
fn efforts三态不改变解析期取值链与连接配置() {
    let mut baseline: Option<ResolvedChainView> = None;
    for efforts in [
        store::AgentEffortTiers::default(),
        efforts_of("max", ""),
        efforts_of("max", "low"),
    ] {
        let env = DualEnv::new("efforts-chain");
        let stores = env.stores();
        let provider_id = seed_provider_with_efforts(
            stores,
            "取值链供应",
            AgentProviderProtocol::Anthropic,
            efforts.clone(),
            false,
            Some(200_000),
            Some(8_192),
        );
        let instance_id = seed_sdk_instance(&env, "取值链实例", Some(provider_id));

        let resolved = resolve_of(&env, instance_id);
        let observed = (
            resolved.context_window,
            resolved.max_tokens,
            resolved.config.model_high.clone(),
            resolved.config.model_low.clone(),
            resolved.config.base_url.clone(),
        );

        match &baseline {
            None => baseline = Some(observed),
            Some(expected) => assert_eq!(
                &observed, expected,
                "efforts={efforts:?}：窗长 / 上限 / 连接配置与无 efforts 情形逐字一致（AC-8）"
            ),
        }
        assert_eq!(resolved.efforts, efforts, "仅有 efforts 列随入参变化");
    }
}

#[test]
fn efforts非空不影响web_search协议门控单点() {
    for (protocol, web_search) in [
        (AgentProviderProtocol::Anthropic, true),
        (AgentProviderProtocol::Anthropic, false),
        (AgentProviderProtocol::Openai, true),
        (AgentProviderProtocol::Openai, false),
    ] {
        let env = DualEnv::new("efforts-gate");
        let stores = env.stores();
        let provider_id = seed_provider_with_efforts(
            stores,
            "门控供应",
            protocol,
            efforts_of("max", "low"),
            web_search,
            None,
            None,
        );
        let instance_id = seed_sdk_instance(&env, "门控实例", Some(provider_id));

        let resolved = resolve_of(&env, instance_id);

        let expected = web_search && matches!(protocol, AgentProviderProtocol::Anthropic);
        assert_eq!(
            resolved.web_search, expected,
            "{protocol:?} + web_search={web_search}：判定仍为 provider.web_search && anthropic（不受 efforts 影响）"
        );
        assert_eq!(
            resolved.efforts,
            efforts_of("max", "low"),
            "门控判定不吞 efforts（两列正交）"
        );
    }
}

#[tokio::test]
async fn compose_turn门面链接入efforts后_new会话open照常成功() {
    let env = DualEnv::new("efforts-compose");
    let stores = env.stores();
    let provider_id = seed_provider_with_efforts(
        stores,
        "装配供应",
        AgentProviderProtocol::Anthropic,
        efforts_of("max", "low"),
        false,
        None,
        None,
    );
    seed_sdk_instance(&env, "装配实例", Some(provider_id));

    let composed = compose_turn(
        stores,
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        None,
        TEST_APP_VERSION,
    )
    .expect("装配应成功（.with_efforts 链接入不塌 runner_for）");

    let running = composed
        .begin(
            SessionRef::New,
            "efforts 装配一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功（effort 非空是合法装配态）");
    drop(running);
}

// ===========================================================================
// 本变更：五 archi 工具面（矩阵扩维 / 相位锁 / 第五位 protect）
// ===========================================================================

/// archi 工具名的完整清单（八值 = 五只读 + 三写：两模型写 + 一生成物写，序即 archi 臂
/// 下发序）。
fn archi_names() -> [&'static str; 8] {
    [
        crate::sdk::mount::ARCHI_DETAIL_TOOL,
        crate::sdk::mount::ARCHI_SEARCH_TOOL,
        crate::sdk::mount::ARCHI_RESOLVE_TOOL,
        crate::sdk::mount::ARCHI_TRACE_TOOL,
        crate::sdk::mount::ARCHI_CHECK_TOOL,
        crate::sdk::mount::ARCHI_CONTRACT_TOOL,
        crate::sdk::mount::ARCHI_ELEMENT_TOOL,
        crate::sdk::mount::ARCHI_RELATION_TOOL,
    ]
}

/// 两写工具名（矩阵与写权锁的**同集不变式**判定面）。
fn write_names() -> [&'static str; 2] {
    [
        crate::sdk::mount::ARCHI_ELEMENT_TOOL,
        crate::sdk::mount::ARCHI_RELATION_TOOL,
    ]
}

/// 名字清单内出现的 archi 工具（按出现序）。
fn archi_of(injections: &agent::SessionInjections) -> Vec<String> {
    let names = injections.tools.as_deref().unwrap_or_default();
    names
        .iter()
        .filter(|name| archi_names().contains(&name.as_str()))
        .cloned()
        .collect()
}

/// 正向：9 行注入矩阵逐格（每行 = 七内建 + 该行下发的 archi 名 + 两 DB 名）。
#[test]
fn 注入矩阵九行逐行命中() {
    // `(phase, role, 下发的 archi 名序)`——序即 `compose::archi_matrix` 的向量序
    let rows: [(&str, &str, &[&str]); 9] = [
        (
            "proposal",
            "executor",
            &[
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
                crate::sdk::mount::ARCHI_CHECK_TOOL,
                crate::sdk::mount::ARCHI_ELEMENT_TOOL,
                crate::sdk::mount::ARCHI_RELATION_TOOL,
            ],
        ),
        (
            "dev-design",
            "executor",
            &[
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
                crate::sdk::mount::ARCHI_TRACE_TOOL,
                crate::sdk::mount::ARCHI_CHECK_TOOL,
                crate::sdk::mount::ARCHI_CONTRACT_TOOL,
                crate::sdk::mount::ARCHI_ELEMENT_TOOL,
                crate::sdk::mount::ARCHI_RELATION_TOOL,
            ],
        ),
        (
            "dev-design",
            "evaluator",
            &[
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
        (
            "code-analyze",
            "executor",
            &[
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
                crate::sdk::mount::ARCHI_TRACE_TOOL,
                crate::sdk::mount::ARCHI_CHECK_TOOL,
                crate::sdk::mount::ARCHI_CONTRACT_TOOL,
                crate::sdk::mount::ARCHI_ELEMENT_TOOL,
                crate::sdk::mount::ARCHI_RELATION_TOOL,
            ],
        ),
        (
            "code-analyze",
            "evaluator",
            &[
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
        (
            "test-design",
            "executor",
            &[
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
        (
            "implement",
            "executor",
            &[
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
                crate::sdk::mount::ARCHI_CHECK_TOOL,
            ],
        ),
        (
            "code-review",
            "evaluator",
            &[
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
        (
            "acceptance",
            "evaluator",
            &[
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
    ];
    for (phase, role, expected_archi) in rows {
        let source_ref = format!("add-feature/{phase}/{role}/1");
        let injections = injections_of("change", Some(&source_ref));
        assert_eq!(
            archi_of(&injections),
            expected_archi
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<String>>(),
            "矩阵行 {phase}/{role} 的 archi 工具面"
        );
        let mut expected_names = seven();
        expected_names.extend(expected_archi.iter().map(|name| (*name).to_owned()));
        expected_names.push(DB_TABLES_TOOL.to_owned());
        expected_names.push(DB_QUERY_TOOL.to_owned());
        assert_eq!(
            injections.tools,
            Some(expected_names),
            "命中行名字清单 = 七内建 + 矩阵命中 + 两 DB 名: {phase}/{role}"
        );
        // 知识段与写权同源：三处契约写权相位的 executor 不挂锁 ⇒ 注入知识；
        // 其余行恒不消费
        let write_phase = (phase == "proposal" || phase == "dev-design" || phase == "code-analyze")
            && role == "executor";
        assert_eq!(
            injections.preamble.is_some(),
            write_phase,
            "preamble 与写权同源（{phase}/{role}）"
        );
    }
}

/// 回归（AC-12 计数面）：archi 臂 15 名与 `dev-design/executor` 总名数 **17** 逐项不变
/// ——臂 = 七内建 + 八 archi 名；执行者行 = 七内建 + 八 archi 名 + 两 DB 名。
#[test]
fn archi臂十五名与dev_design执行者十七名() {
    let arm = injections_of("archi", None);
    let arm_names = arm.tools.clone().expect("archi 臂下发名字清单");
    assert_eq!(
        arm_names.len(),
        15,
        "archi 臂恰 15 名（七内建 + 八 archi 名）"
    );
    assert_eq!(
        arm_names
            .iter()
            .filter(|name| archi_names().contains(&name.as_str()))
            .count(),
        8,
        "archi 臂内含八 archi 名（五只读 + 三写）"
    );
    assert_eq!(
        arm_names
            .iter()
            .filter(|name| TOOL_NAMES.contains(&name.as_str()))
            .count(),
        TOOL_NAMES.len(),
        "archi 臂七内建全量在位"
    );

    for phase in ["dev-design", "code-analyze"] {
        let source_ref = format!("chg-1/{phase}/executor/1");
        let injections = injections_of("change", Some(&source_ref));
        let names = injections
            .tools
            .clone()
            .expect("命中的执行者行下发名字清单");
        assert_eq!(
            names.len(),
            17,
            "{phase}/executor 总名数 17（七内建 + 八 archi 名 + 两 DB 名）"
        );
        assert_eq!(
            archi_of(&injections).len(),
            8,
            "{phase}/executor 的 archi 名恰八项"
        );
        assert_eq!(
            db_name_counts(&names),
            (1, 1),
            "{phase}/executor 两 DB 名各恰一条（尾追加）"
        );
    }
}

/// 边界（AC-10）：`detail ⇒ resolve` 单向不变量——遍历**全部** `(phase, role)` 组合与
/// archi 臂：凡清单含 `archi_detail` 必含 `archi_resolve`。反向**不**断言（本批为 0 例，
/// 断言写成单向而非等价）；同时锁死遍历非空转（命中 archi 工具面的格恰 9 个）。
#[test]
fn detail蕴含resolve单向不变量遍历全部相位与臂() {
    const PHASES: [&str; 11] = [
        "initialize",
        "proposal",
        "dev-design",
        "code-analyze",
        "test-design",
        "implement",
        "test-gen",
        "test-execution",
        "code-review",
        "acceptance",
        "archive",
    ];
    const ROLES: [&str; 5] = ["planner", "executor", "evaluator", "decision", "spec_sync"];

    let mut hit_cells = 0usize;
    let mut detail_cells = 0usize;
    for phase in PHASES {
        for role in ROLES {
            let source_ref = format!("chg-1/{phase}/{role}/1");
            let injections = injections_of("change", Some(&source_ref));
            let names = injections.tools.clone().unwrap_or_default();
            if names
                .iter()
                .any(|name| archi_names().contains(&name.as_str()))
            {
                hit_cells += 1;
            }
            let has_detail = names
                .iter()
                .any(|name| name == crate::sdk::mount::ARCHI_DETAIL_TOOL);
            if has_detail {
                detail_cells += 1;
            }
            assert!(
                !has_detail || resolve_bit(&injections),
                "{phase}/{role} 下发 archi_detail 却缺 archi_resolve（detail ⇒ resolve 单向）"
            );
        }
    }
    assert_eq!(hit_cells, 9, "遍历覆盖矩阵九格（不变量非空转）");
    assert_eq!(detail_cells, 9, "九格均下发 archi_detail");

    for source_ref in [None, Some("chg-1/dev-design/executor/1")] {
        let injections = injections_of("archi", source_ref);
        let names = injections.tools.clone().unwrap_or_default();
        let has_detail = names
            .iter()
            .any(|name| name == crate::sdk::mount::ARCHI_DETAIL_TOOL);
        assert!(
            has_detail,
            "archi 臂含 archi_detail（source_ref={source_ref:?}）"
        );
        assert!(
            resolve_bit(&injections),
            "archi 臂含 archi_resolve（detail ⇒ resolve 单向，source_ref={source_ref:?}）"
        );
    }
}

/// 正向（表驱动）：archi 臂 = 七内建 + 八 archi 名（15 名，序 = search / detail / resolve /
/// trace / check / element / relation / contract）；不含 `create_explore_note` 与两 DB 工具。
#[test]
fn archi臂七内建加八archi名() {
    for source_ref in [None, Some(""), Some("chg-1/implement/executor/1")] {
        let injections = injections_of("archi", source_ref);
        let mut expected = seven();
        expected.extend(archi_names().iter().map(|name| (*name).to_owned()));
        assert_eq!(
            injections.tools,
            Some(expected),
            "archi 臂名字清单 = 七内建 + 八 archi 名（五只读 + 三写；source_ref = {source_ref:?}）"
        );
        let names = injections.tools.clone().unwrap_or_default();
        assert!(
            !names.iter().any(|name| name == EXPLORE_NOTE_TOOL),
            "archi 臂不含 create_explore_note"
        );
        for db in [DB_TABLES_TOOL, DB_QUERY_TOOL] {
            assert!(!names.iter().any(|name| name == db), "archi 臂不含 {db}");
        }
    }
}

/// 正向（表驱动）：`model_write_lock` 无锁格——`source = "archi"`（任意
/// `source_ref`）、`change` + `proposal/executor`、`change` + `dev-design/executor`
/// → `protect = None`。
#[test]
fn 模型写权无锁格() {
    for (source, source_ref) in [
        ("archi", None),
        ("archi", Some("anything")),
        ("archi", Some("chg-1/implement/executor/1")),
        ("change", Some("chg-1/proposal/executor/1")),
        ("change", Some("chg-1/dev-design/executor/1")),
        ("change", Some("chg-1/code-analyze/executor/1")),
    ] {
        let injections = injections_of(source, source_ref);
        assert!(
            injections.protect.is_none(),
            "无锁格 {source} / {source_ref:?} 应 protect = None"
        );
    }
}

/// 异常（表驱动）：挂锁格——`dev-design/evaluator`、`implement/executor`、
/// `test-design/executor`、`code-review/evaluator`、`acceptance/evaluator`、
/// `explore`、`debug`、未知 source → `Some(恰两条：模型 + 契约)。
#[test]
fn 模型写权挂锁格() {
    let mut cases: Vec<(&str, Option<String>)> =
        vec![("explore", None), ("debug", None), ("unknown-source", None)];
    for source_ref in [
        "chg-1/dev-design/evaluator/1",
        "chg-1/code-analyze/evaluator/1",
        "chg-1/implement/executor/1",
        "chg-1/test-design/executor/1",
        "chg-1/code-review/evaluator/1",
        "chg-1/acceptance/evaluator/1",
    ] {
        cases.push(("change", Some(source_ref.to_owned())));
    }
    for (source, source_ref) in cases {
        let injections = injections_of(source, source_ref.as_deref());
        let protect = injections
            .protect
            .unwrap_or_else(|| panic!("挂锁格 {source} / {source_ref:?} 应 protect = Some"));
        assert_eq!(protect.len(), 2, "恰两条会话规则（模型 + 契约）");
    }
}

/// 异常（表驱动）：畸形 / 缺失 `source_ref`（`""` / `"a/b"` / `"a/implement"` /
/// `"a/weird/executor/1"` / `None`）→ fail-closed 一律挂锁。
#[test]
fn 模型写权畸形source_ref即挂锁() {
    for source_ref in [
        None,
        Some(""),
        Some("a/b"),
        Some("a/implement"),
        Some("a/weird/executor/1"),
    ] {
        let injections = injections_of("change", source_ref);
        assert!(
            injections.protect.is_some(),
            "畸形 source_ref {source_ref:?} 应 fail-closed 挂锁"
        );
    }
}

/// 正向（AC-7）：锁规则内容恰**两条**——`glob` 分别由 `archi_graph_model_rel_dir()` /
/// `archi_models_rel_dir()` 派生（`**/<dir>/**`，序 = 规则优先级，模型目录在前），`reason`
/// 分别取 `session_lock_template()` / `contract_lock_template()`（两条文案各自单点）。
#[test]
fn 模型写权锁规则内容() {
    let injections = injections_of("explore", None);
    let protect = injections.protect.expect("explore 恒挂锁");
    assert_eq!(protect.len(), 2, "锁面恰两条（模型 + 契约）");
    assert_eq!(
        protect[0].glob,
        format!("**/{}/**", foundation::layout::archi_graph_model_rel_dir()),
        "模型目录 glob 由 layout 派生"
    );
    assert_eq!(
        protect[0].reason,
        crate::sdk::protect::session_lock_template().to_owned(),
        "模型串取文案单点"
    );
    assert_eq!(
        protect[1].glob,
        format!("**/{}/**", foundation::layout::archi_models_rel_dir()),
        "契约资产目录 glob 由 layout 派生"
    );
    assert_eq!(
        protect[1].reason,
        crate::sdk::protect::contract_lock_template().to_owned(),
        "契约串取文案单点"
    );
    assert_ne!(
        protect[0].reason, protect[1].reason,
        "两串逐字不同（不互换、不拼接）"
    );
}

/// 边界（AC-7 / AC-8）：生成物与模型锁面分离——模型声明目录与契约资产目录（`.schema.json` /
/// `.md`）被拒；`<archi_dir>/config.json` 与两类生成物 `.i.rs` / `.i.ts` 仍放行（经真实
/// glob 匹配面判定）。索引已整批退役，不再作为生成物样本。
#[test]
fn 锁面覆盖模型与契约且生成物放行() {
    let injections = injections_of("explore", None);
    let protect = injections.protect.expect("explore 恒挂锁");
    let rules = crate::sdk::protect::ProtectRules::load(None)
        .with_session(Some(protect))
        .clone();
    let root = std::path::Path::new("/repo");

    let blocked = rules.evaluate(
        "write",
        &serde_json::json!({
            "path": format!(
                "/repo/{}/01-core.toml",
                foundation::layout::archi_graph_model_rel_dir()
            )
        }),
        root,
    );
    assert!(blocked.is_some(), "模型声明文件被拒");

    // 契约资产面（模块文档与遗留 schema 文件）皆在锁面——锁面按目录、不按文件名
    for relative in [
        format!(
            "{}/App/Auth.schema.json",
            foundation::layout::archi_models_rel_dir()
        ),
        format!("{}/App/Auth.md", foundation::layout::archi_models_rel_dir()),
    ] {
        let verdict = rules.evaluate(
            "write",
            &serde_json::json!({ "path": format!("/repo/{relative}") }),
            root,
        );
        assert!(verdict.is_some(), "契约资产在锁面：{relative}");
    }

    // 两类生成物与架构域看护配置不在锁面（索引已退役，样本只余 `.i.rs` / `.i.ts`）
    for relative in [
        format!("{}/config.json", foundation::layout::archi_rel_dir()),
        "crates/api/src/lib.i.rs".to_owned(),
        "crates/api/src/lib.i.ts".to_owned(),
    ] {
        let verdict = rules.evaluate(
            "write",
            &serde_json::json!({ "path": format!("/repo/{relative}") }),
            root,
        );
        assert!(verdict.is_none(), "锁面不覆盖 {relative}");
    }
}

/// 位间解耦：矩阵未命中但锁在位（`implement/evaluator`）；archi 臂零锁但七工具全在。
#[test]
fn 工具面与写权两位解耦() {
    let locked = injections_of("change", Some("chg-1/implement/evaluator/1"));
    assert!(archi_of(&locked).is_empty(), "矩阵未命中即零 archi 工具");
    assert!(locked.protect.is_some(), "锁仍在位");

    let archi_arm = injections_of("archi", None);
    assert_eq!(
        archi_of(&archi_arm).len(),
        archi_names().len(),
        "archi 臂七工具全在"
    );
    assert!(archi_arm.protect.is_none(), "archi 臂零锁");
}

/// 端到端写权（AC-5）：装配面产出 → `ProtectRules::load().with_session()` → 写入模型
/// 目录被拒，拒绝串含本会话禁令与「不要改用其他命令或工具尝试绕过」。
#[test]
fn 端到端写权拒绝串含禁令与禁止绕过() {
    let injections = injections_of("change", Some("chg-1/implement/executor/1"));
    let rules =
        crate::sdk::protect::ProtectRules::load(None).with_session(injections.protect.clone());
    let root = std::path::Path::new("/repo");
    let reason = rules
        .evaluate(
            "write",
            &serde_json::json!({
                "path": format!(
                    "/repo/{}/01-core.toml",
                    foundation::layout::archi_graph_model_rel_dir()
                )
            }),
            root,
        )
        .expect("implement 相位写模型应被拒");
    for piece in [
        "架构模型在本会话相位不可写",
        "不要改用其他命令或工具尝试绕过",
    ] {
        assert!(reason.contains(piece), "拒绝串含 `{piece}`：{reason}");
    }
}

/// 边界（源码自证，AC-5 / AC-7）：三个单点骨架——`archi_graph_model_rel_dir` 在
/// `compose.rs` 恰一处；`"proposal"` / `"dev-design"` 两个写权相位字面量只落在
/// `archi_matrix` 与 `model_write_lock` 两区；会话规则构造（`agent::SessionProtectRule {`）
/// 恰两份且只在 `model_write_lock` 内（`vec![` 与结构名分行书写，故锚取结构名而非
/// `Some(vec![agent::SessionProtectRule` 的单行形态）。
#[test]
fn 写权与矩阵单点源码骨架() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/compose.rs"),
    )
    .expect("读取 compose.rs");

    // ① 模型目录相对路径只在锁规则处派生一次（目录名不散落）。
    assert_eq!(
        source.matches("archi_graph_model_rel_dir").count(),
        1,
        "archi_graph_model_rel_dir 恰一处"
    );

    // ② 两处写权相位字面量只落在矩阵与 model_write_lock 两区（不散落到别处）。
    let matrix_start = source.find("fn archi_matrix").expect("archi_matrix 在场");
    let lock_start = source
        .find("fn model_write_lock")
        .expect("model_write_lock 在场");
    let lock_end = source[lock_start..]
        .find("struct ResolvedEngine")
        .map(|offset| lock_start + offset)
        .unwrap_or(source.len());
    for literal in ["\"proposal\"", "\"dev-design\""] {
        let mut from = 0;
        while let Some(offset) = source[from..].find(literal) {
            let at = from + offset;
            assert!(
                (matrix_start..lock_start).contains(&at) || (lock_start..lock_end).contains(&at),
                "{literal} 只允许出现在矩阵与 model_write_lock 内，实际偏移 {at}"
            );
            from = at + literal.len();
        }
    }

    // ③ 会话规则构造只在 model_write_lock 内（锁规则单点，矩阵不造规则）：函数体里
    //    `Some(vec![` 与 `agent::SessionProtectRule {` 分行书写，故按结构名逐处定位——
    //    模型串与契约串两份构造，逐处都须落在锁函数区间内。
    assert_eq!(
        source.matches("agent::SessionProtectRule {").count(),
        2,
        "会话规则构造恰两份（模型串 + 契约串）"
    );
    let mut rule_at = Vec::new();
    let mut from = 0;
    while let Some(offset) = source[from..].find("agent::SessionProtectRule {") {
        let at = from + offset;
        rule_at.push(at);
        from = at + 1;
    }
    for at in rule_at {
        assert!(
            at >= lock_start && at < lock_end,
            "会话规则构造只允许出现在 model_write_lock 内，实际偏移 {at}"
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更：config 第四臂（`source = "config"`）
//
// 观测口径：`assemble_injections` 为进程内纯函数，既有 `injections_of(source,
// source_ref)` 装置直读；`preamble` 取真实 `config_knowledge::knowledge()`（替身会
// 掩盖「词表漂移 / 骨架写坏」在装配面的传导）。
// ---------------------------------------------------------------------------

/// config 臂的六名清单（名字与序即契约）。
const CONFIG_ARM_NAMES: [&str; 6] = [
    "read",
    "grep",
    "glob",
    "ls",
    "bash",
    crate::sdk::mount::PROPOSE_CONFIG_TOOL,
];

/// 正向：六名恰为 `[read, grep, glob, ls, bash, propose_config]`（序即契约）。
#[test]
fn config臂六名清单名字与序逐值对位() {
    let injections = injections_of(super::CONFIG_SOURCE, None);
    let names = injections.tools.expect("config 臂 tools 恒 Some");
    assert_eq!(names.len(), 6, "六名封闭");
    assert_eq!(names, CONFIG_ARM_NAMES.to_vec(), "名字与序逐值对位");
}

/// 正向：零写面 / 零 DB 工具；`ask = Generic`；`finish = None`；`preamble` 取真实知识。
#[test]
fn config臂零写面零db且ask_generic与真实preamble逐字相等() {
    let injections = injections_of(super::CONFIG_SOURCE, None);
    let names = injections.tools.as_ref().expect("tools 在场");
    for absent in ["write", "edit", "db_tables", "db_query"] {
        assert!(
            !names.iter().any(|name| name == absent),
            "config 臂不得下发 {absent}"
        );
    }
    assert_eq!(
        injections.ask,
        Some(agent::AskMode::Generic),
        "ask = Generic"
    );
    assert_eq!(injections.finish, None, "finish = None（无收口工具）");
    let expected = crate::config_knowledge::knowledge().expect("真实知识应拼装成功");
    assert_eq!(
        injections.preamble.as_deref(),
        Some(expected.as_str()),
        "preamble 与 knowledge() 逐字相等（装配面零二次改写）"
    );
}

/// 边界（矩阵 3 形态）：`source_ref` 任意形态 → 该臂逐字段不变（config 臂不消费它）。
#[test]
fn config臂不消费source_ref三形态逐字段不变() {
    let arms = [
        injections_of(super::CONFIG_SOURCE, None),
        injections_of(super::CONFIG_SOURCE, Some("")),
        injections_of(super::CONFIG_SOURCE, Some("chg-1/implement/executor/1")),
    ];
    for pair in arms.windows(2) {
        assert_eq!(pair[0].tools, pair[1].tools, "tools 逐字段不变");
        assert_eq!(pair[0].preamble, pair[1].preamble, "preamble 逐字段不变");
        assert_eq!(pair[0].ask, pair[1].ask, "ask 逐字段不变");
        assert_eq!(pair[0].finish, pair[1].finish, "finish 逐字段不变");
    }
}

/// 边界（矩阵 4 形态）：近似来源名落兜底臂（判据是精确相等，不是前缀 / 大小写嗅探）。
#[test]
fn 近似来源名落兜底臂无提案工具() {
    for source in ["Config", "config ", "configx", "config-chat"] {
        let injections = injections_of(source, Some("chg-1/implement/executor/1"));
        assert!(
            injections.tools.is_none(),
            "来源 {source:?} 落兜底臂（tools: None = 七内建语义，无第二份清单）"
        );
        let names: Vec<String> = crate::sdk::mount::definitions(&injections, "")
            .expect("兜底名单装配应成功")
            .iter()
            .map(|mount| mount.definition.name.clone())
            .collect();
        assert!(
            !names
                .iter()
                .any(|name| name == crate::sdk::mount::PROPOSE_CONFIG_TOOL),
            "来源 {source:?} 不得下发 propose_config（实际 {names:?}）"
        );
        assert_eq!(injections.preamble, None, "来源 {source:?} 无知识 preamble");
    }
}

/// 异常：装配面成员校验仍单源——以含非法名的清单驱动 `injected` → `Err` 文案
/// 前缀「注入面非法工具名」且携非法名（config 臂复用既有实现，判据零改）。
#[test]
fn config臂复用成员校验单源() {
    let provenance = SessionProvenance {
        source: super::CONFIG_SOURCE.to_owned(),
        source_ref: None,
    };
    let error = super::injected(
        &["read", "config_write"],
        None,
        None,
        Some(agent::AskMode::Generic),
        None,
        &provenance,
    )
    .expect_err("非法名必须 Err");
    assert!(
        error.starts_with("注入面非法工具名"),
        "文案前缀逐字不变，实际 {error}"
    );
    assert!(error.contains("config_write"), "文案携非法名，实际 {error}");
}

/// 正向：`CONFIG_SOURCE` 三处同字面量（源码结构锚 + 常量值）。
#[test]
fn config_source常量三处同字面量() {
    assert_eq!(super::CONFIG_SOURCE, "config", "常量线值");
    let own = include_str!("compose.rs");
    assert_eq!(
        own.matches("const CONFIG_SOURCE: &str = \"config\";")
            .count(),
        1,
        "常量声明恰一处"
    );
    // 与命令层 `CONFIG_CHAT_SOURCE` 同字面量（三处口径的前两处机械对拍）
    let commands = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src/commands/exec/mod.rs"),
    )
    .expect("读取 exec 命令源失败");
    assert!(
        commands.contains("const CONFIG_CHAT_SOURCE: &str = \"config\";"),
        "命令层来源词与 compose 常量同字面量"
    );
}

/// 边界（矩阵 2 断言）：装配单点恰一处、函数体内零 `SessionInjections::default()`。
#[test]
fn 装配单点结构锚零default构造() {
    let own = include_str!("compose.rs");
    assert_eq!(
        own.matches("fn assemble_injections").count(),
        1,
        "装配单点恰一处"
    );
    let body = own
        .split("fn assemble_injections")
        .nth(1)
        .expect("函数体在案");
    let body = body.split("\nfn ").next().expect("函数体到下一个 fn 为止");
    assert!(
        !body.contains("SessionInjections::default()"),
        "函数体内逐臂显式置位（零 default 构造）"
    );
}

/// 正向：config 臂的下发面与装配单源一致（`RunStarted.tools` 上报面 ==
/// `assemble_injections` 产出面 + ask 位追加）。
#[test]
fn config臂下发面与装配单源一致() {
    let injections = injections_of(super::CONFIG_SOURCE, None);
    let mounts = crate::sdk::mount::definitions(&injections, "").expect("config 面装配应成功");
    let names: Vec<String> = mounts
        .iter()
        .map(|mount| mount.definition.name.clone())
        .collect();
    let mut expected: Vec<String> = CONFIG_ARM_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    expected.push("ask_user_question".to_owned());
    assert_eq!(
        names, expected,
        "六名逐值有序（= assemble_injections 产出面）+ ask 位追加"
    );
    assert_eq!(
        names[5].as_str(),
        crate::sdk::mount::PROPOSE_CONFIG_TOOL,
        "提案工具在六名清单末位（挂载清单序）"
    );
}

/// 异常：`preamble` 降级传导——`knowledge()` 恒 `Some`（真骨架）即装配臂逐字相等；
/// `build` 的 `Err` 面不进装配层（只取 `Option`）。
#[test]
fn config臂preamble只取option不消费err() {
    assert!(
        crate::config_knowledge::build("<>").is_err(),
        "坏骨架 build 必须 Err（降级触发面）"
    );
    let injections = injections_of(super::CONFIG_SOURCE, None);
    assert!(
        injections.preamble.is_some(),
        "装配层只取 Option：真骨架 → Some（run 不因坏骨架中断）"
    );
}

// ---------------------------------------------------------------------------
// session-preamble-snapshot：会话系统提示词快照的拍存 / 续轮读库 / 存量补拍
// ---------------------------------------------------------------------------

const ARCHI_SOURCE: &str = "archi";
const CONFIG_SOURCE_NAME: &str = "config";
const CHANGE_SOURCE: &str = "change";

/// 在 workspace 根下写 `AGENT.md`（真实盘上操作）。
fn write_agent_md(root: &str, content: &str) {
    std::fs::write(Path::new(root).join("AGENT.md"), content).expect("写 AGENT.md 失败");
}

/// 快照正文的期望值：合成单点（`freeze`）与读取单点（`load`）的直接组合——被测
/// 面是「拍存体 == 现算体」，不是合成算法本身（算法归 `preamble_test`）。
fn expected_body(knowledge: Option<&str>, root: &str) -> String {
    let agent_md = crate::sdk::preamble::load(Path::new(root));
    crate::sdk::preamble::freeze(knowledge, agent_md.as_deref(), TEST_APP_VERSION)
}

/// 装配底座：真 tempdir 双库 + 假 runner / 假 sink 的组合根。
fn fake_composed(
    store: std::sync::Arc<store::Store>,
    runner: &Arc<RecordingRunner>,
    sink: &Arc<RecordingSink>,
) -> ComposedTurn {
    composed_with_fakes(
        store,
        Arc::clone(runner),
        Arc::clone(sink),
        Some(("m-high".to_owned(), "m-low".to_owned())),
        7,
    )
}

#[test]
fn begin首轮拍存new_注入位与库行同源且时刻为正() {
    let env = DualEnv::new("preamble-first-new");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    write_agent_md(&env.root(), "项目约定 🎉");
    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = fake_composed(Arc::clone(&store), &runner, &sink);

    let running = composed
        .begin(
            SessionRef::New,
            "首轮提问".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("New 首轮应成功");

    let captured = runner.captured_injections();
    assert_eq!(captured.len(), 1, "恰一次注入捕获");
    let knowledge = crate::archi_knowledge::knowledge();
    let body = expected_body(knowledge.as_deref(), &env.root());
    assert_eq!(
        captured[0].preamble.as_deref(),
        Some(body.as_str()),
        "本轮注入位 = 冻结正文（含知识段 + AGENT.md 段）"
    );

    let record = store
        .find_session_preamble(&running.session_id)
        .expect("回读应成功")
        .expect("首轮拍存应落库");
    assert_eq!(record.content, body, "库行正文与注入位逐字同源");
    assert!(record.saved_at > 0, "拍存时刻为正毫秒值");
}

#[test]
fn begin首轮拍存四来源臂正文口径与有无知识段一致() {
    let env = DualEnv::new("preamble-sources");
    write_agent_md(&env.root(), "来源臂约定");
    let cases = [
        (ARCHI_SOURCE, crate::archi_knowledge::knowledge()),
        (CONFIG_SOURCE_NAME, crate::config_knowledge::knowledge()),
        (CHANGE_SOURCE, None),
        ("debug", None),
    ];
    for (source, knowledge) in cases {
        let stores = env.stores();
        let store = stores.for_root(&env.root()).expect("for_root 应成功");
        let runner = RecordingRunner::new();
        let sink = RecordingSink::new();
        let composed = fake_composed(Arc::clone(&store), &runner, &sink);

        let running = composed
            .begin(
                SessionRef::New,
                "来源臂提问".to_owned(),
                ctx(&env.root()),
                SessionProvenance {
                    source: source.to_owned(),
                    source_ref: None,
                },
            )
            .unwrap_or_else(|e| panic!("来源 {source} 首轮应成功: {e}"));

        let body = expected_body(knowledge.as_deref(), &env.root());
        let captured = runner.captured_injections();
        assert_eq!(
            captured[0].preamble.as_deref(),
            Some(body.as_str()),
            "来源 {source} 的冻结正文口径"
        );
        if knowledge.is_none() {
            assert!(
                body.starts_with("<agent_md path="),
                "来源 {source} 无知识段 → 正文首位即 AGENT.md 段（无空前导）: {body}"
            );
        } else {
            assert!(
                !body.starts_with('\n') && !body.starts_with("<agent_md"),
                "来源 {source} 有知识段 → 知识在首位"
            );
        }
        let record = store
            .find_session_preamble(&running.session_id)
            .unwrap()
            .expect("落库在场");
        assert_eq!(record.content, body, "来源 {source}：库行与注入位同源");
    }
}

#[test]
fn begin落库失败不中断_降级为日志且本轮注入位仍为内存体() {
    let env = DualEnv::new("preamble-stamp-fail");
    let stores = env.stores();
    write_agent_md(&env.root(), "失败注入约定");
    // user 维度库：`stamp_session_preamble` 必 Err（跨维度不可达）
    let user_store = stores.global_shared();
    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = fake_composed(Arc::clone(&user_store), &runner, &sink);

    let running = composed
        .begin(
            SessionRef::New,
            "落库失败一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("落库失败 MUST NOT 上抛（尽力语义）");

    let knowledge = crate::archi_knowledge::knowledge();
    let body = expected_body(knowledge.as_deref(), &env.root());
    let captured = runner.captured_injections();
    assert_eq!(
        captured[0].preamble.as_deref(),
        Some(body.as_str()),
        "注入位不因落库失败而降级（本轮用内存体）"
    );
    assert!(
        !running.session_id.is_empty(),
        "会话 id 可用（本轮驱动不受影响）"
    );
    assert!(
        user_store
            .find_session_preamble(&running.session_id)
            .is_err(),
        "对照：用户维度库上写面确实不可达"
    );
}

#[test]
fn begin落库位置源码自证_stamp晚于begin_turn且判据只查一次() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/compose.rs"),
    )
    .expect("读取 compose.rs");

    let begin_body = {
        let start = own.find("pub fn begin(").expect("fn begin 在场");
        let rest = &own[start..];
        let end = rest.find("\n    }\n").expect("函数体收口");
        &rest[..end]
    };

    let stamp_at = begin_body
        .find("stamp_session_preamble(")
        .expect("落库调用点在 begin 内");
    let begin_turn_at = begin_body
        .find("begin_turn(")
        .expect("begin_turn 调用点在 begin 内");
    assert!(
        stamp_at > begin_turn_at,
        "落库 MUST 晚于 begin_turn（New 路径只有此刻才知会话 id）"
    );
    assert_eq!(
        begin_body.matches("stamp_session_preamble(").count(),
        1,
        "落库调用点恰一处（重试口唯一）"
    );
    assert_eq!(
        begin_body.matches("is_unstarted_session").count(),
        1,
        "首轮判据只查一次（begin_turn 之后查恒假）"
    );
    assert_eq!(
        begin_body.matches("find_session_preamble").count(),
        1,
        "补拍入口唯一（一次读库判定行是否缺席）"
    );
    assert!(
        begin_body.contains("append_engine_log"),
        "落库失败仅日志留痕（不上抛）"
    );
}

#[test]
fn begin首轮拍存continue未开轮_正文与new同口径且配置快照仍定型() {
    let env = DualEnv::new("preamble-first-continue");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    write_agent_md(&env.root(), "未开轮约定");
    seed_sdk_session(&store, "ses-unstarted", None);
    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = fake_composed(Arc::clone(&store), &runner, &sink);

    let running = composed
        .begin(
            SessionRef::Continue {
                id: "ses-unstarted".to_owned(),
            },
            "首轮提问".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("未开轮会话首轮应放行");

    let knowledge = crate::archi_knowledge::knowledge();
    let body = expected_body(knowledge.as_deref(), &env.root());
    assert_eq!(
        runner.captured_injections()[0].preamble.as_deref(),
        Some(body.as_str()),
        "未开轮首轮臂的快照正文与 New 同口径"
    );
    assert_eq!(
        store
            .find_session_preamble(&running.session_id)
            .unwrap()
            .expect("落库在场")
            .content,
        body,
        "库行逐字同源"
    );

    // 既有 restamp_session_config 仍生效（快照定型为本轮引擎）
    let session = store.find_session("ses-unstarted").unwrap().unwrap();
    assert_eq!(
        session.config_snapshot.engine,
        store::AgentEngineKind::Sdk,
        "未开轮臂的既有配置定型零改动"
    );
}

#[test]
fn begin续轮读库_注入位取快照且文件改写不生效() {
    let env = DualEnv::new("preamble-continue-read");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    write_agent_md(&env.root(), "第一版约定");
    seed_sdk_session(&store, "ses-cont", Some("sdk-1"));
    // 已开轮：有轮行 ⇒ is_unstarted 为假 ⇒ 续轮分支
    store
        .begin_agent_turn("ses-cont", 1727000000000)
        .expect("开轮行 fixture");
    assert!(
        store
            .stamp_session_preamble("ses-cont", "冻结体 v1")
            .expect("拍存 fixture"),
        "首写生效"
    );

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = fake_composed(Arc::clone(&store), &runner, &sink);
    let running = composed
        .begin(
            SessionRef::Continue {
                id: "ses-cont".to_owned(),
            },
            "续一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("续轮应成功");

    assert_eq!(
        runner.captured_injections()[0].preamble.as_deref(),
        Some("冻结体 v1"),
        "续轮注入位 = 库内快照（覆盖 assemble_injections 产出的知识段）"
    );

    // 改写 AGENT.md 后再续一轮：注入位仍为快照正文，库行不变
    write_agent_md(&env.root(), "第二版约定 🚀");
    store
        .begin_agent_turn("ses-cont", 1727000001000)
        .expect("再开一轮行");
    let before = store.find_session_preamble("ses-cont").unwrap().unwrap();
    composed
        .begin(
            SessionRef::Continue {
                id: "ses-cont".to_owned(),
            },
            "续二轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("续二轮应成功");
    let captured = runner.captured_injections();
    assert_eq!(
        captured[1].preamble.as_deref(),
        Some("冻结体 v1"),
        "文件改写后注入位仍为快照正文（AC-3）"
    );
    assert_eq!(
        store.find_session_preamble("ses-cont").unwrap().unwrap(),
        before,
        "库行内容与时刻均不变"
    );
    assert_eq!(running.session_id, "ses-cont");
}

#[test]
fn begin存量补拍一次性_首轮补拍后改写文件不改注入位() {
    let env = DualEnv::new("preamble-backfill");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    write_agent_md(&env.root(), "补拍当轮约定");
    seed_sdk_session(&store, "ses-old", Some("sdk-old"));
    store
        .begin_agent_turn("ses-old", 1727000000000)
        .expect("开轮行 fixture");
    assert!(
        store.find_session_preamble("ses-old").unwrap().is_none(),
        "存量形态：已开轮而快照行缺席"
    );

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = fake_composed(Arc::clone(&store), &runner, &sink);
    composed
        .begin(
            SessionRef::Continue {
                id: "ses-old".to_owned(),
            },
            "首次续轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("存量会话首次续轮应成功");

    let knowledge = crate::archi_knowledge::knowledge();
    let backfilled = expected_body(knowledge.as_deref(), &env.root());
    assert_eq!(
        runner.captured_injections()[0].preamble.as_deref(),
        Some(backfilled.as_str()),
        "首次续轮注入位 = 现算体（补拍当轮的知识）"
    );
    let row = store
        .find_session_preamble("ses-old")
        .unwrap()
        .expect("补拍行落库");
    assert_eq!(row.content, backfilled, "库行与现算体逐字相等");

    // 补拍一次性：改写文件后第二次续轮仍用首次补拍体，时刻不变
    write_agent_md(&env.root(), "改后约定 🚀");
    store
        .begin_agent_turn("ses-old", 1727000002000)
        .expect("再开一轮行");
    composed
        .begin(
            SessionRef::Continue {
                id: "ses-old".to_owned(),
            },
            "第二次续轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("第二次续轮应成功");
    assert_eq!(
        runner.captured_injections()[1].preamble.as_deref(),
        Some(backfilled.as_str()),
        "补拍一次性：第二次续轮仍用首次补拍体"
    );
    let after = store.find_session_preamble("ses-old").unwrap().unwrap();
    assert_eq!(after, row, "库行 content / saved_at 均不变（写一次）");
}

#[test]
fn begin存量补拍取补拍当轮知识_文件缺席时仅知识() {
    let env = DualEnv::new("preamble-backfill-nofile");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    seed_sdk_session(&store, "ses-nofile", Some("sdk-nofile"));
    store
        .begin_agent_turn("ses-nofile", 1727000000000)
        .expect("开轮行 fixture");

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = fake_composed(Arc::clone(&store), &runner, &sink);
    composed
        .begin(
            SessionRef::Continue {
                id: "ses-nofile".to_owned(),
            },
            "首次续轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("补拍应成功");

    let knowledge = crate::archi_knowledge::knowledge().expect("archi 知识恒 Some");
    let body = expected_body(Some(&knowledge), &env.root());
    assert_eq!(
        runner.captured_injections()[0].preamble.as_deref(),
        Some(body.as_str()),
        "AGENT.md 缺席 → 快照 = 知识 + 运行版本段（无 AGENT.md 段、无空段占位）"
    );

    // 补拍后再写文件：本会话快照不随之改变
    write_agent_md(&env.root(), "补拍后才出现 🎉");
    store
        .begin_agent_turn("ses-nofile", 1727000003000)
        .expect("再开一轮行");
    composed
        .begin(
            SessionRef::Continue {
                id: "ses-nofile".to_owned(),
            },
            "第二次续轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("第二次续轮应成功");
    assert_eq!(
        runner.captured_injections()[1].preamble.as_deref(),
        Some(body.as_str()),
        "补拍后出现的文件不改本会话快照（AC-7）"
    );
}

#[test]
fn begin空正文快照时注入位归零为none() {
    let env = DualEnv::new("preamble-empty-body");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    seed_sdk_session(&store, "ses-empty", Some("sdk-empty"));
    store
        .begin_agent_turn("ses-empty", 1727000000000)
        .expect("开轮行 fixture");
    assert!(
        store
            .stamp_session_preamble("ses-empty", "")
            .expect("空串拍存"),
        "空串正文可拍存（快照成立但无正文）"
    );

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = fake_composed(Arc::clone(&store), &runner, &sink);
    composed
        .begin(
            SessionRef::Continue {
                id: "ses-empty".to_owned(),
            },
            "续一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("续轮应成功");
    assert_eq!(
        runner.captured_injections()[0].preamble,
        None,
        "空正文 → 注入位 None（`injectable` 把空串归零 ⇒ 零 System 消息）"
    );

    // 此后 AGENT.md 出现也不改本会话
    write_agent_md(&env.root(), "后来出现的约定");
    store
        .begin_agent_turn("ses-empty", 1727000004000)
        .expect("再开一轮行");
    composed
        .begin(
            SessionRef::Continue {
                id: "ses-empty".to_owned(),
            },
            "续二轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("续二轮应成功");
    assert_eq!(
        runner.captured_injections()[1].preamble,
        None,
        "文件后来出现也不改本会话（仍 None）"
    );
}

#[test]
fn begin跨引擎守卫与未知会话文案不因快照分支改变() {
    let env = DualEnv::new("preamble-guards");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let cli_session = SessionRecord {
        id: "ses-cli-made".to_owned(),
        engine_session_id: Some("s-cli-1".to_owned()),
        config_snapshot: SessionConfigSnapshot {
            engine: AgentEngineKind::Cli,
            agent_instance_id: None,
            model: None,
            permission_mode: AgentPermissionMode::BypassPermissions,
        },
        source: "debug".to_owned(),
        source_ref: None,
        created_at: 1727000000000,
        updated_at: 1727000000000,
    };
    store
        .create_session(&cli_session)
        .expect("落 cli 会话 fixture");

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = fake_composed(Arc::clone(&store), &runner, &sink);

    let cross_engine = composed
        .begin(
            SessionRef::Continue {
                id: "ses-cli-made".to_owned(),
            },
            "跨引擎续一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .map(|_| ());
    let error = err_of(cross_engine);
    assert!(
        error.contains("非当前引擎产出"),
        "跨引擎守卫文案不变，实际: {error}"
    );
    assert!(
        store
            .find_session_preamble("ses-cli-made")
            .unwrap()
            .is_none(),
        "守卫拒绝路径零快照写入"
    );

    let missing = composed
        .begin(
            SessionRef::Continue {
                id: "ses-404".to_owned(),
            },
            "未知会话".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .map(|_| ());
    let error = err_of(missing);
    assert!(
        error.contains("会话不存在") && error.contains("ses-404"),
        "未知会话文案为既有契约（不被 is_unstarted 的内部 Err 顶替），实际: {error}"
    );
    assert!(
        runner.captured_injections().is_empty(),
        "两次失败均零注入捕获"
    );
}

#[test]
fn begin畸形库形态两形态均走续轮分支且补拍一次() {
    for (label, seed_turn, seed_transcript_rows) in
        [("有轮行", true, false), ("有转录", false, true)]
    {
        let env = DualEnv::new(&format!("preamble-malformed-{label}"));
        let stores = env.stores();
        let store = stores.for_root(&env.root()).expect("for_root 应成功");
        seed_sdk_session(&store, "ses-mal", Some("sdk-mal"));
        if seed_turn {
            store
                .begin_agent_turn("ses-mal", 1727000000000)
                .expect("开轮行 fixture");
        }
        if seed_transcript_rows {
            seed_transcript(&store, "ses-mal");
        }

        let runner = RecordingRunner::new();
        let sink = RecordingSink::new();
        let composed = fake_composed(Arc::clone(&store), &runner, &sink);
        composed
            .begin(
                SessionRef::Continue {
                    id: "ses-mal".to_owned(),
                },
                "续一轮".to_owned(),
                ctx(&env.root()),
                debug_provenance(),
            )
            .unwrap_or_else(|e| panic!("形态「{label}」续轮应成功: {e}"));

        assert_eq!(
            runner.captured(),
            vec![Some("sdk-mal".to_owned())],
            "形态「{label}」：is_unstarted 为假 ⇒ 走续轮分支（prior_handle 取自既有行）"
        );
        assert!(
            store.find_session_preamble("ses-mal").unwrap().is_some(),
            "形态「{label}」：行缺席即补拍一次"
        );
    }
}

#[test]
fn begin读取根取session_ctx的workspace_root而非组合根实例() {
    let env = DualEnv::new("preamble-read-root");
    let other_root = tempfile::Builder::new()
        .prefix("compose-test-preamble-other-root-")
        .tempdir()
        .expect("创建另一根目录失败");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    write_agent_md(&env.root(), "实例根的约定");
    write_agent_md(
        other_root.path().to_str().expect("临时路径 UTF-8"),
        "会话执行根的约定",
    );

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = fake_composed(Arc::clone(&store), &runner, &sink);
    let running = composed
        .begin(
            SessionRef::New,
            "读取根一测".to_owned(),
            ctx(other_root.path().to_str().expect("临时路径 UTF-8")),
            debug_provenance(),
        )
        .expect("New 应成功");

    let body = expected_body(None, other_root.path().to_str().expect("临时路径 UTF-8"));
    assert_eq!(
        runner.captured_injections()[0].preamble.as_deref(),
        Some(body.as_str()),
        "读取根 = SessionCtx.workspace_root（worktree 即分支版）"
    );
    assert!(
        body.contains("会话执行根的约定"),
        "快照取会话执行根的 AGENT.md 内容"
    );
    assert!(
        !body.contains("实例根的约定"),
        "组合根 / 仓库根的 AGENT.md 不参与（读取根与实例解耦）"
    );
    assert_eq!(
        store
            .find_session_preamble(&running.session_id)
            .unwrap()
            .expect("落库在场")
            .content,
        body,
        "库行与注入位同源"
    );
}

#[test]
fn begin快照体量超32kb原样落库_只有agent_md段被截断() {
    let env = DualEnv::new("preamble-truncate");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let huge = "中".repeat(14000); // 42KB 中文
    write_agent_md(&env.root(), &huge);

    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let composed = fake_composed(Arc::clone(&store), &runner, &sink);
    let running = composed
        .begin(
            SessionRef::New,
            "截断一轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("超长 AGENT.md 不报错");

    let body = store
        .find_session_preamble(&running.session_id)
        .unwrap()
        .expect("落库在场")
        .content;
    assert!(
        body.len() > 32 * 1024,
        "总量可超 32KB（32KB 只作用于 AGENT.md 段），实际 {} 字节",
        body.len()
    );
    let agent_md_segment = body
        .split("\n\n")
        .find(|segment| segment.starts_with("<agent_md path="))
        .expect("AGENT.md 段在场");
    let inner = agent_md_segment
        .strip_prefix("<agent_md path=\"")
        .and_then(|rest| rest.split_once("\">\n"))
        .and_then(|(_, rest)| rest.strip_suffix("\n</agent_md>"))
        .expect("包装形态可解析");
    let expected_prefix_len = {
        let mut end = 32 * 1024;
        while !huge.is_char_boundary(end) {
            end -= 1;
        }
        end
    };
    assert_eq!(
        inner.len(),
        expected_prefix_len,
        "AGENT.md 段恰截到 32KB 内的最长 char 边界（中文 3 字节不劈半）"
    );
    assert!(
        huge.starts_with(inner),
        "截断产物恒为原文前缀（不包装改写）"
    );
    let knowledge = crate::archi_knowledge::knowledge().expect("archi 知识恒 Some");
    assert!(body.starts_with(&knowledge), "知识段完整在首位");
}

#[test]
fn begin快照正文末段携当前运行版本_全来源臂一致且落库逐字同源() {
    let env = DualEnv::new("preamble-app-version");
    let stores = env.stores();
    let store = stores.for_root(&env.root()).expect("for_root 应成功");
    let runner = RecordingRunner::new();
    let sink = RecordingSink::new();
    let mut composed = fake_composed(Arc::clone(&store), &runner, &sink);
    composed.app_version = "1.2.3".to_owned();

    // debug 来源无知识段、环境无 AGENT.md ⇒ 快照正文仅运行版本段
    let running = composed
        .begin(
            SessionRef::New,
            "版本段一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("debug 来源首轮应成功");
    let version = crate::sdk::preamble::version_segment("1.2.3").expect("版本段在场");
    let captured = runner.captured_injections();
    assert_eq!(
        captured[0].preamble.as_deref(),
        Some(version.as_str()),
        "无知识、无 AGENT.md 时快照正文 = 运行版本段（版本段可单独成文）"
    );
    assert_eq!(
        store
            .find_session_preamble(&running.session_id)
            .expect("回读应成功")
            .expect("首轮拍存应落库")
            .content,
        version,
        "库行正文与注入位逐字同源"
    );

    // 有知识段来源：版本段作为末段追加（知识 → 版本段，本环境无 AGENT.md）
    let knowledge = crate::archi_knowledge::knowledge().expect("archi 知识恒 Some");
    let expected = format!("{knowledge}\n\n{version}");
    composed
        .begin(
            SessionRef::New,
            "版本段二轮".to_owned(),
            ctx(&env.root()),
            SessionProvenance {
                source: ARCHI_SOURCE.to_owned(),
                source_ref: None,
            },
        )
        .expect("archi 来源首轮应成功");
    let captured = runner.captured_injections();
    assert_eq!(
        captured[1].preamble.as_deref(),
        Some(expected.as_str()),
        "archi 来源：知识段 + 运行版本段（版本段居末）"
    );
}

// ===========================================================================
// 本变更：两写工具的矩阵面与写权锁同集不变式
// ===========================================================================

/// 异常（穷举全组合）：矩阵含两写工具的 `(phase, role)` 集合 == `model_write_lock`
/// 判 `None` 的集合，逐格相等（「有工具但锁着」与「锁开了却没工具」都是错配）。
#[test]
fn 矩阵与写权锁同集() {
    use super::{archi_matrix, model_write_lock};

    let phases = [
        "proposal",
        "dev-design",
        "test-design",
        "implement",
        "code-review",
        "acceptance",
        "test-gen",
        "test-execution",
        "archive",
        "initialize",
        "code-analyze",
        "unknown-phase",
    ];
    for phase in phases {
        for role in ["executor", "evaluator"] {
            let has_write = archi_matrix(phase, role)
                .map(|names| write_names().iter().any(|write| names.contains(write)))
                .unwrap_or(false);
            let unlocked = model_write_lock(&SessionProvenance {
                source: "change".to_owned(),
                source_ref: Some(format!("chg-1/{phase}/{role}/1")),
            })
            .is_none();
            assert_eq!(
                has_write, unlocked,
                "{phase}/{role}：矩阵下发两写工具 = {has_write}，写权锁无锁 = {unlocked}"
            );
        }
    }

    // archi 臂：恒无锁且八 archi 名全在（含两模型写与生成物写）——同一判据的另一半。
    let injections = injections_of("archi", None);
    assert!(injections.protect.is_none(), "archi 臂恒无锁");
    assert_eq!(
        archi_of(&injections),
        archi_names()
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>(),
        "archi 臂下发八 archi 名（含两模型写与生成物写）"
    );
}

/// 异常（矩阵 3 形态）：未命中写权相位不下发两**模型**写名（也不下发生成物写名）——
/// `test-design/executor` 恰 `search` + `detail` + `resolve`、`code-review/evaluator`
/// 恰 `detail` + `resolve`、`explore` / `debug` 来源零 archi 名；未下发即 loop 侧成员
/// 校验必拒（机制由既有 `sdk/loop_test.rs` 背书）。
#[test]
fn 未命中相位零下发写工具() {
    for (source, source_ref, expected) in [
        (
            "change",
            Some("chg-1/test-design/executor/1"),
            vec![
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
        (
            "change",
            Some("chg-1/code-review/evaluator/1"),
            vec![
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
        ("explore", None, Vec::new()),
        ("debug", None, Vec::new()),
    ] {
        let injections = injections_of(source, source_ref);
        assert_eq!(
            archi_of(&injections),
            expected,
            "{source} / {source_ref:?} 的 archi 面"
        );
        let names = injections.tools.unwrap_or_default();
        for write in write_names() {
            assert!(
                !names.iter().any(|name| name == write),
                "{source} / {source_ref:?} 不得下发 {write}"
            );
        }
    }
}

/// 边界（源码锚）：`archi_matrix` 签名逐字不变；`model_write_lock` 函数体的会话规则
/// 构造仍只在该函数内（锁面零改动）。
#[test]
fn 矩阵形状不变且锁面零改动() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/compose.rs"),
    )
    .expect("读取 compose.rs");
    assert!(
        source.contains("fn archi_matrix(phase: &str, role: &str) -> Option<Vec<&'static str>>"),
        "矩阵签名逐字不变"
    );
    let lock_start = source
        .find("fn model_write_lock")
        .expect("model_write_lock 在场");
    let lock_end = source[lock_start..]
        .find("struct ResolvedEngine")
        .map(|offset| lock_start + offset)
        .unwrap_or(source.len());
    assert_eq!(
        source[lock_start..lock_end]
            .matches("agent::SessionProtectRule {")
            .count(),
        2,
        "会话规则构造只在 model_write_lock 内两处（模型串 + 契约串）"
    );
    assert_eq!(
        source.matches("fn model_write_lock").count(),
        1,
        "写权锁实现恰一处"
    );
}

// ===========================================================================
// 本变更：`compose_turn` 末位新增参数（生成物写盘端口，注入链第 1 跳）
// ===========================================================================

/// 桩写盘端口：零字段计数（组合根只做透传与注入，替身不触盘）。
#[derive(Default)]
struct NullArtifactWriter;

impl archi::ArtifactWriter for NullArtifactWriter {
    fn write(
        &self,
        root: &std::path::Path,
        files: &[archi::GeneratedFile],
    ) -> Result<archi::ArchiApiWriteOutcome, String> {
        Ok(archi::ArchiApiWriteOutcome {
            written: files
                .iter()
                .map(|file| archi::display(root, &file.path))
                .collect(),
            unchanged: Vec::new(),
        })
    }
}

/// 装配底座（一份 provider + 一份 sdk 实例 + 双库句柄）。
fn compose_env(tag: &str) -> DualEnv {
    let env = DualEnv::new(tag);
    let stores = env.stores();
    let provider_id = seed_provider_with_efforts(
        stores,
        "端口装配供应",
        AgentProviderProtocol::Anthropic,
        efforts_of("max", "low"),
        false,
        None,
        None,
    );
    seed_sdk_instance(&env, "端口装配实例", Some(provider_id));
    env
}

/// 以给定末位实参组装一轮（其余九参形态固定）。
fn compose_with_writer(
    env: &DualEnv,
    writer: Option<Arc<dyn archi::ArtifactWriter>>,
) -> Result<ComposedTurn, String> {
    compose_turn(
        env.stores(),
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(agent::AskRegistry::default()),
        Arc::new(agent::SteerRegistry::default()),
        env.store(),
        None,
        Path::new(&env.root()),
        None,
        writer,
        TEST_APP_VERSION,
    )
}

/// 正向：末位传 `Some(替身)` 组装成功，`ComposedTurn` 四件（`kernel` / `runner` / `query` /
/// `model` 双档）与既有九参语义不变；`begin` 后本轮工具面与写权位不受新参数影响。
#[tokio::test]
async fn compose_turn末位传端口组装成功() {
    let env = compose_env("compose-writer-some");
    let composed = compose_with_writer(
        &env,
        Some(Arc::new(NullArtifactWriter) as Arc<dyn archi::ArtifactWriter>),
    )
    .expect("末位传 Some 应组装成功");

    // 四件照旧可用：begin 走通（内核 + runner + query + 模型双档全部参与）
    let running = composed
        .begin(
            SessionRef::New,
            "端口装配一轮".to_owned(),
            ctx(&env.root()),
            debug_provenance(),
        )
        .expect("begin 应成功（新参数不改变既有九参语义）");
    drop(running);

    // 对照：None 形态同口径可用
    let env_none = compose_env("compose-writer-none");
    let composed = compose_with_writer(&env_none, None).expect("末位传 None 应组装成功");
    let running = composed
        .begin(
            SessionRef::New,
            "端口装配一轮".to_owned(),
            ctx(&env_none.root()),
            debug_provenance(),
        )
        .expect("None 形态 begin 应成功");
    drop(running);

    // 工具面与写权位与该参数无关：装配单点的入参表里没有它（只有 provenance）
    let source = include_str!("compose.rs");
    assert!(
        source.contains("fn assemble_injections(provenance: &SessionProvenance)"),
        "装配单点入参仍只有 provenance（端口不进注入面）"
    );
    assert!(
        !source.contains("fn assemble_injections(provenance: &SessionProvenance, artifact"),
        "装配单点不得吞下端口实参"
    );
}

/// 异常（源码锚）：签名末位类型逐字为 `Option<Arc<dyn archi::ArtifactWriter>>`；门面链上
/// `.with_artifact_writer(artifact_writer)` 恰一处；零 `Some(Arc::new(` 具体实现出现在
/// `compose.rs`（实现归壳层组合根）。
#[test]
fn compose_turn末位参数源码锚() {
    let source = include_str!("compose.rs");
    let signature_start = source
        .find("pub fn compose_turn(")
        .expect("compose_turn 在案");
    let signature = source[signature_start..]
        .split('\n')
        .take(16)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        signature.contains("    artifact_writer: Option<Arc<dyn archi::ArtifactWriter>>,"),
        "末位形参类型逐字：{signature}"
    );
    assert_eq!(
        source
            .matches(".with_artifact_writer(artifact_writer)")
            .count(),
        1,
        "门面链上该载荷恰一处"
    );
    assert!(
        !source.contains("Some(Arc::new("),
        "compose.rs 零具体实现构造（实现归壳层组合根）"
    );
    assert!(
        !source.contains("ArchiArtifactWriter"),
        "compose.rs 零实现类型字面（只持 trait object）"
    );
}

// ===========================================================================
// 本变更：矩阵与写权锁的同集不变式（收窄为两**模型**写工具）
// ===========================================================================

/// 边界：`archi_contract` 不在对拍集——显式断言比对集合与该名无交集，且两起草相位「有
/// contract」与「不挂锁」互不作为对方的判据（不因 contract 凑同集）。
#[test]
fn 写权对拍集不含生成物写() {
    use super::archi_matrix;

    for write in write_names() {
        assert_ne!(
            write,
            crate::sdk::mount::ARCHI_CONTRACT_TOOL,
            "对拍集不含生成物写"
        );
    }
    // 两起草相位各自独立成立：generate 在 ✓ 且不挂锁 ✓，但 generate 的存在不出现在任何
    // 对拍判据的计算里（matrices 全组合上「含 generate」≠「不挂锁」的充要关系不成立）
    let generate = crate::sdk::mount::ARCHI_CONTRACT_TOOL;
    let mut generate_and_locked = Vec::new();
    for phase in ["proposal", "dev-design", "implement", "test-design"] {
        for role in ["executor", "evaluator"] {
            let names = archi_matrix(phase, role).unwrap_or_default();
            if names.contains(&generate) {
                let locked = super::model_write_lock(&SessionProvenance {
                    source: "change".to_owned(),
                    source_ref: Some(format!("chg-1/{phase}/{role}/1")),
                })
                .is_some();
                if locked {
                    generate_and_locked.push(format!("{phase}/{role}"));
                }
            }
        }
    }
    assert!(
        generate_and_locked.is_empty(),
        "生成物写只落在不挂锁的两起草相位（不是对拍关系的产物）：{generate_and_locked:?}"
    );
}

/// 异常（反向两方向）：① 无「矩阵给模型写工具但挂锁」；② 无「不挂锁但零模型写工具」。
/// MUST NOT 通过把 generate 下发给 implement 或从起草相位撤掉来凑对拍。
#[test]
fn 同集不变式双向断言() {
    use super::{archi_matrix, model_write_lock};

    for phase in [
        "proposal",
        "dev-design",
        "test-design",
        "implement",
        "code-review",
        "acceptance",
        "test-gen",
        "test-execution",
        "archive",
        "initialize",
        "code-analyze",
        "unknown-phase",
    ] {
        for role in ["executor", "evaluator"] {
            let names = archi_matrix(phase, role).unwrap_or_default();
            let has_model_write = write_names().iter().any(|write| names.contains(write));
            let unlocked = model_write_lock(&SessionProvenance {
                source: "change".to_owned(),
                source_ref: Some(format!("chg-1/{phase}/{role}/1")),
            })
            .is_none();
            assert!(
                !has_model_write || unlocked,
                "{phase}/{role}：矩阵给模型写工具但挂锁（错配一）"
            );
            assert!(
                !unlocked || has_model_write,
                "{phase}/{role}：不挂锁但零模型写工具（错配二）"
            );
        }
    }

    // 生成物写的下发面不因对拍被挪动：implement 仍零 generate，两登记相位仍在，
    // `proposal` 已撤（预测阶段没有真值可对）
    assert!(
        !archi_matrix("implement", "executor")
            .unwrap_or_default()
            .contains(&crate::sdk::mount::ARCHI_CONTRACT_TOOL),
        "implement 仍零生成物写（不为凑对拍而扩面）"
    );
    for phase in ["dev-design", "code-analyze"] {
        assert!(
            archi_matrix(phase, "executor")
                .unwrap_or_default()
                .contains(&crate::sdk::mount::ARCHI_CONTRACT_TOOL),
            "{phase}/executor 仍有生成物写（登记相位不因对拍而撤掉）"
        );
    }
    for phase in ["proposal", "test-design"] {
        for tool in [
            crate::sdk::mount::ARCHI_CONTRACT_TOOL,
            crate::sdk::mount::ARCHI_TRACE_TOOL,
        ] {
            assert!(
                !archi_matrix(phase, "executor")
                    .unwrap_or_default()
                    .contains(&tool),
                "{phase}/executor 不再下发 {tool}（可下发格收为两处登记相位）"
            );
        }
    }
}

// ===========================================================================
// 本变更：写面判定行为（相位锁端到端，模型串 / 契约串各司其职）
// ===========================================================================

/// 相位锁端到端底座：`ProtectRules::load(None)` + 装配面产出的会话规则。
fn phase_lock_rules(provenance: &SessionProvenance) -> crate::sdk::protect::ProtectRules {
    let injections = super::assemble_injections(provenance).expect("装配应成功");
    crate::sdk::protect::ProtectRules::load(None).with_session(injections.protect)
}

/// 正向（AC-7）：`<id>/implement/executor/1` 会话以 `write` / `edit` 落
/// `<archi_dir>/models/<分层…>/<叶段>.schema.json` 与同名 `.md` ⇒ 一律拒，拒串取**契约串**
/// （含路径、`%t`、本会话相位不可写、三条出路、不得绕过）；archi 臂与两起草
/// 相位 ⇒ `evaluate` 返回 `None` 放行。
#[test]
fn 相位锁端到端拒契约写且起草相位放行() {
    let root = std::path::Path::new("/repo");
    let models = foundation::layout::archi_models_rel_dir();
    let schema = format!("/repo/{models}/App/Auth.schema.json");
    let doc = format!("/repo/{models}/App/Auth.md");

    let rules = phase_lock_rules(&SessionProvenance {
        source: "change".to_owned(),
        source_ref: Some("chg-1/implement/executor/1".to_owned()),
    });
    for tool in ["write", "edit"] {
        for path in [&schema, &doc] {
            let reason = rules
                .evaluate(tool, &serde_json::json!({ "path": path }), root)
                .unwrap_or_else(|| panic!("{tool} 落 {path} 应被拒"));
            for piece in [
                path.as_str(),
                "架构契约资产（模块文档 .md）",
                "在本会话相位不可写",
                "契约对就改代码追上它",
                "等待后续裁决",
                "或请用户改用架构页会话直接维护",
                "不要改用其他命令或工具尝试绕过",
                tool,
            ] {
                assert!(reason.contains(piece), "拒串含 `{piece}`：{reason}");
            }
            assert!(
                !reason.contains("%s") && !reason.contains("%t"),
                "占位已替换：{reason}"
            );
        }
    }

    // 放行格：archi 臂与两起草相位
    for (source, source_ref) in [
        ("archi", None),
        ("change", Some("chg-1/proposal/executor/1")),
        ("change", Some("chg-1/dev-design/executor/1")),
        ("change", Some("chg-1/code-analyze/executor/1")),
    ] {
        let rules = phase_lock_rules(&SessionProvenance {
            source: source.to_owned(),
            source_ref: source_ref.map(str::to_owned),
        });
        for path in [&schema, &doc] {
            assert!(
                rules
                    .evaluate("write", &serde_json::json!({ "path": path }), root)
                    .is_none(),
                "{source} / {source_ref:?} 应放行 {path}"
            );
        }
    }
}

/// 边界（AC-8 分离面）：同轮写 `<archi_dir>/config.json` 与两类生成物 `.i.rs` / `.i.ts`
/// ⇒ 全部放行；模型目录同轮仍被拒且取**模型串**（两串不互换、不拼接）。索引已退役，
/// 不再是放行样本。
#[test]
fn 相位锁分离生成物与模型面() {
    let root = std::path::Path::new("/repo");
    let rules = phase_lock_rules(&SessionProvenance {
        source: "change".to_owned(),
        source_ref: Some("chg-1/implement/executor/1".to_owned()),
    });

    for relative in [
        format!("{}/config.json", foundation::layout::archi_rel_dir()),
        "crates/api/src/lib.i.rs".to_owned(),
        "crates/api/src/lib.i.ts".to_owned(),
    ] {
        assert!(
            rules
                .evaluate(
                    "write",
                    &serde_json::json!({ "path": format!("/repo/{relative}") }),
                    root
                )
                .is_none(),
            "生成物 / 配置放行：{relative}"
        );
    }

    let model_reason = rules
        .evaluate(
            "write",
            &serde_json::json!({
                "path": format!(
                    "/repo/{}/01-core.toml",
                    foundation::layout::archi_graph_model_rel_dir()
                )
            }),
            root,
        )
        .expect("模型目录仍被拒");
    assert!(
        model_reason.contains("架构模型") && model_reason.contains("元素与关系"),
        "模型面取模型串：{model_reason}"
    );
    assert!(
        !model_reason.contains(".schema.json"),
        "模型串不掺契约措辞：{model_reason}"
    );
}

/// 异常：两串彻底不同（逐字 `assert_ne!`），且 `%s` / `%t` 全量替换后无占位符残留；系统通知
/// 载荷与 `is_error` 内容为同一串（单串双面：`evaluate` 的返回值即两者来源）。
#[test]
fn 两串逐字不同且单串双面() {
    let model = crate::sdk::protect::session_lock_template();
    let contract = crate::sdk::protect::contract_lock_template();
    assert_ne!(model, contract, "两串逐字不同");

    let root = std::path::Path::new("/repo");
    let rules = phase_lock_rules(&SessionProvenance {
        source: "change".to_owned(),
        source_ref: Some("chg-1/implement/executor/1".to_owned()),
    });
    let model_reason = rules
        .evaluate(
            "write",
            &serde_json::json!({
                "path": format!(
                    "/repo/{}/01-core.toml",
                    foundation::layout::archi_graph_model_rel_dir()
                )
            }),
            root,
        )
        .expect("模型面拒串");
    let contract_reason = rules
        .evaluate(
            "write",
            &serde_json::json!({
                "path": format!(
                    "/repo/{}/App/Auth.schema.json",
                    foundation::layout::archi_models_rel_dir()
                )
            }),
            root,
        )
        .expect("契约面拒串");
    assert_ne!(model_reason, contract_reason, "两路拒串不互换、不拼接");
    for reason in [&model_reason, &contract_reason] {
        assert!(
            !reason.contains("%s") && !reason.contains("%t"),
            "全量替换后零占位残留：{reason}"
        );
    }
    // 单串双面：同一 `evaluate` 返回值即通知与 is_error 的共同来源（此处以两次同参调用
    // 逐字相等取证，零第二份文案拼装）
    let again = rules
        .evaluate(
            "write",
            &serde_json::json!({
                "path": format!(
                    "/repo/{}/App/Auth.schema.json",
                    foundation::layout::archi_models_rel_dir()
                )
            }),
            root,
        )
        .expect("契约面拒串");
    assert_eq!(again, contract_reason, "同一入参两次调用逐字相等（单串）");
}

// ===========================================================================
// 本变更：成因注释与 doc 改写（源码锚）
// ===========================================================================

/// 正向：`model_write_lock` 成因注释含「判据在 `implement` 内不再可自愈 / 唯一出路是
/// backtrack」的代价句；旧句「契约资产 md 不锁（`implement/executor` 持有契约自检工具，改
/// 代码相位必须能同步契约）」零命中。
#[test]
fn 锁函数成因注释记账代价() {
    let source = include_str!("compose.rs");
    for piece in ["不再可自愈", "唯一出路", "backtrack"] {
        assert!(source.contains(piece), "成因注释含代价句 `{piece}`");
    }
    assert!(
        !source.contains("契约资产 md 不锁"),
        "旧句「契约资产 md 不锁」零命中"
    );
    assert!(
        !source.contains("改代码相位必须能同步契约"),
        "旧句「改代码相位必须能同步契约」零命中"
    );
}

/// 边界：模块头 doc 的 archi 臂「七 archi 名」→「八」、`protect` 位「`Some(一条)`」→
/// 「`Some(两条)`」与实现一致；矩阵 doc 与向量序一致。
#[test]
fn 模块头doc与实现一致() {
    let source = include_str!("compose.rs");
    assert!(
        source.contains("七工具名 + 八 archi 名"),
        "模块头 archi 臂口径为八名"
    );
    assert!(!source.contains("七 archi 名"), "零旧口径「七 archi 名」");
    assert!(
        source.contains("`Some(两条：模型 + 契约)`"),
        "protect 位口径随动为两条"
    );
    assert!(!source.contains("`Some(一条)`"), "旧 protect 位口径零命中");
}

/// 边界（AC-8）：两条会话规则的 glob 零新路径字面量——`compose.rs` 内零 `.dev-team` 字面、
/// 零 `"models` 形态的裸路径串（全经 `foundation::layout` 派生，与 `TEST_ONLY` 路径口径一致）。
#[test]
fn 锁面glob零路径字面量() {
    let source = include_str!("compose.rs");
    for literal in [".dev-team", "\"models", "\"graph/model", "architecture/"] {
        assert!(
            !source.contains(literal),
            "锁面 glob 零路径字面量 `{literal}`（全经 layout 派生）"
        );
    }
    assert!(
        source.contains("foundation::layout::archi_graph_model_rel_dir()")
            && source.contains("foundation::layout::archi_models_rel_dir()"),
        "两条 glob 分别经 layout 两派生入口"
    );
}

/// 异常（反向）：`model_write_lock` 函数体仍只有一种规则构造表达式形态（
/// `reason: <template>()` 两处），零第二份文案字面（拒串全取模板出口）。
#[test]
fn 锁函数零文案副本() {
    let source = include_str!("compose.rs");
    let start = source
        .find("fn model_write_lock")
        .expect("model_write_lock 在场");
    let body = source[start..]
        .split("\nstruct ResolvedEngine")
        .next()
        .expect("函数体收口");
    assert_eq!(
        body.matches("reason: crate::sdk::protect::").count(),
        2,
        "两处 reason 皆取模板出口：{body}"
    );
    for stray in [
        "该路径受相位锁保护",
        "架构契约资产（模块文档",
        "架构模型只允许",
    ] {
        assert!(!body.contains(stray), "零第二份文案字面 `{stray}`");
    }
}

// ---------------------------------------------------------------------------
// AC-11：`("code-review","evaluator")` 行的两工具（detail + resolve）与写权对拍集不变
// ---------------------------------------------------------------------------

/// 正向（AC-11）：`code-review/evaluator` 的工具面含 `archi_detail` 与 `archi_resolve`，
/// 顺序即 spec 所列（detail 在前、resolve 在后）；`archi_bits` / `resolve_bit` 两断言同批。
#[test]
fn 代码评审评估者行下发detail与resolve两名且顺序固定() {
    let injections = injections_of("change", Some("x/code-review/evaluator/1"));
    let names = archi_of(&injections);
    assert_eq!(
        names,
        vec![
            crate::sdk::mount::ARCHI_DETAIL_TOOL.to_owned(),
            crate::sdk::mount::ARCHI_RESOLVE_TOOL.to_owned(),
        ],
        "恰两名且顺序为 spec 所列（detail → resolve，按 archi 出现序）"
    );
    assert_eq!(
        archi_bits(&injections),
        Some((true, false)),
        "`archi_detail` 在位、零 `archi_search`"
    );
    assert!(resolve_bit(&injections), "`archi_resolve` 在位（坐标层）");
    assert!(
        !names
            .iter()
            .any(|name| name == crate::sdk::mount::ARCHI_CHECK_TOOL),
        "只读档不扩到 `archi_check`"
    );
}

/// 异常（AC-11）：写权对拍集仍恰 `{archi_element, archi_relation}`——`archi_contract` 不参与
/// 对拍（生成物写与模型写是两件事）；`model_write_lock` 的挂锁格逐格不变。
#[test]
fn 代码评审评估者行不触写权对拍集() {
    use super::{archi_matrix, model_write_lock};

    let write_names = write_names();
    assert_eq!(
        write_names,
        [
            crate::sdk::mount::ARCHI_ELEMENT_TOOL,
            crate::sdk::mount::ARCHI_RELATION_TOOL,
        ],
        "写名集合仍恰两个模型写工具"
    );
    let injections = injections_of("change", Some("x/code-review/evaluator/1"));
    for write in write_names {
        assert!(
            !injections
                .tools
                .as_deref()
                .unwrap_or_default()
                .iter()
                .any(|name| name == write),
            "写名 `{write}` MUST NOT 下发（写权对拍集只含模型写两件）"
        );
    }
    let protect = injections
        .protect
        .unwrap_or_else(|| panic!("evaluator 行恒持写权锁（相位政策，与矩阵下发面解耦）"));
    assert_eq!(protect.len(), 2, "锁面恰两条（模型 + 契约）");

    // 挂锁格逐格不变：矩阵下发两写名 ⇔ 写权锁无锁（既有一一对应保持）
    for phase in [
        "proposal",
        "dev-design",
        "implement",
        "test-gen",
        "test-design",
        "archive",
        "initialize",
        "code-analyze",
        "unknown-phase",
    ] {
        for role in ["executor", "evaluator"] {
            let has_write = archi_matrix(phase, role)
                .map(|names| write_names_iter().iter().any(|write| names.contains(write)))
                .unwrap_or(false);
            let unlocked = model_write_lock(&SessionProvenance {
                source: "change".to_owned(),
                source_ref: Some(format!("chg-1/{phase}/{role}/1")),
            })
            .is_none();
            assert_eq!(
                has_write, unlocked,
                "{phase}/{role}：写名下发 = {has_write}，写权锁无锁 = {unlocked}"
            );
        }
    }
}

/// 写名迭代面（与 [`write_names`] 同源，供 `contains` 判定用）。
fn write_names_iter() -> [&'static str; 2] {
    write_names()
}

/// 边界（AC-11）：矩阵外 `(phase, role)` ⇒ `SessionInjections::default()`（零 archi 工具）；
/// `acceptance/evaluator` 为 `detail` + `resolve` 两名；其余七行逐格不变。
#[test]
fn 注入矩阵其余七行与矩阵外形态不变() {
    use super::archi_matrix;

    // 矩阵外：零 archi 名（名字清单 = 七内建 + 两 DB 名，无 archi 工具）
    for source_ref in [
        Some("x/unknown-phase/evaluator/1"),
        Some("x/code-review/executor/1"),
        None,
    ] {
        let injections = injections_of("change", source_ref);
        assert!(
            archi_of(&injections).is_empty(),
            "矩阵外形态零 archi 名（{source_ref:?}）"
        );
        assert_eq!(
            injections.tools,
            Some(change_arm()),
            "矩阵外仍走 change 臂名字清单（七内建 + 两 DB 名，零 archi 名）：{source_ref:?}"
        );
    }

    // acceptance/evaluator 为 detail + resolve 两名
    let acceptance = injections_of("change", Some("x/acceptance/evaluator/1"));
    assert_eq!(
        archi_of(&acceptance),
        vec![
            crate::sdk::mount::ARCHI_DETAIL_TOOL.to_owned(),
            crate::sdk::mount::ARCHI_RESOLVE_TOOL.to_owned(),
        ],
        "acceptance/evaluator 为 detail + resolve 两名"
    );
    assert!(
        resolve_bit(&acceptance),
        "acceptance/evaluator 也持 `archi_resolve`"
    );

    // 其余九行逐格：行集合与各行的 archi 名清单（顺序即 spec）——逐行对拍
    let expected: [(&str, &str, Vec<&str>); 10] = [
        (
            "proposal",
            "executor",
            vec![
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
                crate::sdk::mount::ARCHI_CHECK_TOOL,
                crate::sdk::mount::ARCHI_ELEMENT_TOOL,
                crate::sdk::mount::ARCHI_RELATION_TOOL,
            ],
        ),
        (
            "dev-design",
            "executor",
            vec![
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
                crate::sdk::mount::ARCHI_TRACE_TOOL,
                crate::sdk::mount::ARCHI_CHECK_TOOL,
                crate::sdk::mount::ARCHI_CONTRACT_TOOL,
                crate::sdk::mount::ARCHI_ELEMENT_TOOL,
                crate::sdk::mount::ARCHI_RELATION_TOOL,
            ],
        ),
        (
            "dev-design",
            "evaluator",
            vec![
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
        (
            "code-analyze",
            "executor",
            vec![
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
                crate::sdk::mount::ARCHI_TRACE_TOOL,
                crate::sdk::mount::ARCHI_CHECK_TOOL,
                crate::sdk::mount::ARCHI_CONTRACT_TOOL,
                crate::sdk::mount::ARCHI_ELEMENT_TOOL,
                crate::sdk::mount::ARCHI_RELATION_TOOL,
            ],
        ),
        (
            "code-analyze",
            "evaluator",
            vec![
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
        (
            "test-design",
            "executor",
            vec![
                crate::sdk::mount::ARCHI_SEARCH_TOOL,
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
        (
            "implement",
            "executor",
            vec![
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
                crate::sdk::mount::ARCHI_CHECK_TOOL,
            ],
        ),
        (
            "code-review",
            "evaluator",
            vec![
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
        (
            "acceptance",
            "evaluator",
            vec![
                crate::sdk::mount::ARCHI_DETAIL_TOOL,
                crate::sdk::mount::ARCHI_RESOLVE_TOOL,
            ],
        ),
        ("test-gen", "executor", Vec::new()),
    ];
    let mut matched = 0;
    for (phase, role, names) in expected {
        let matrix = archi_matrix(phase, role);
        if names.is_empty() {
            assert!(matrix.is_none(), "{phase}/{role} 不在矩阵内（零下发）");
            continue;
        }
        matched += 1;
        assert_eq!(
            matrix.as_deref(),
            Some(names.as_slice()),
            "{phase}/{role} 行逐格不变"
        );
    }
    assert_eq!(matched, 9, "矩阵恰九行命中（test-gen/executor 不在表内）");
}

// ===========================================================================
// 三处「索引是生成物」陈述随动（C13 / AC-7）：`compose.rs` 一面
// ===========================================================================

/// 正常（源码锚）：`model_write_lock` 的锁面 doc 只述「协议文件（`.i.rs` / `.i.ts`）」，
/// `INDEX.toml` 在整个 `compose.rs` 零命中；两条 glob 与 fail-closed 判定逐字不变。
#[test]
fn 锁面陈述只述协议文件且零索引字面() {
    let source = include_str!("compose.rs");
    assert!(
        !source.contains("INDEX"),
        "索引生成物整批退役：`compose.rs` 全文零 `INDEX` 字面"
    );
    let doc_start = source
        .find("/// `(phase, role) = (proposal")
        .expect("锁面 doc 段在场");
    let doc = source[doc_start..]
        .split("\nfn model_write_lock(")
        .next()
        .expect("锁面 doc 段收口");
    assert!(
        doc.contains("协议文件（`.i.rs` / `.i.ts`）"),
        "协议文件陈述换面为两类：{doc}"
    );
    assert!(
        doc.contains("锁面恰两条"),
        "锁面两条 glob 的口径句逐字保留：{doc}"
    );
    assert!(
        !doc.contains("索引") && !doc.contains("生成物三类"),
        "旧「索引 `INDEX.toml` / `.i.rs` / `.i.ts`」陈述零命中：{doc}"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`archi_matrix` 的登记字段 doc 注释补 `types`（零行为）
// ---------------------------------------------------------------------------

// ===========================================================================
// 本变更：会话工具面的只读现算投影（`tool_surface`，DD2 / AC-1 – AC-5）
// ===========================================================================

/// evaluator 清单 prompt 夹具：真实 `## Check List` 表格文本（三列表头 + 两行），
/// 沿 `sdk/loop_test.rs` 的 `finish_prompt()` 同型——`finish::parameters` 与
/// `checklist_entries` 走真实实现，非替身。
const SURFACE_CHECKLIST_PROMPT: &str =
    "## Check List\n\n| ID | 检查项 | 判断依据 |\n|---|---|---|\n\
     | C1 | 变更代码中无安全漏洞 | 检查注入面 |\n\
     | C2 | 变更代码有对应测试 | 检查测试文件 |\n";

/// 只有表头、零清单行的 prompt（空清单形态：`items[].id` 同样无 `enum`）。
const SURFACE_HEADER_ONLY_PROMPT: &str =
    "## Check List\n\n| ID | 检查项 | 判断依据 |\n|---|---|---|\n";

/// provenance 矩阵：四臂（explore / archi / config / 兜底）+ change 各 role
/// （proposal / dev-design / code-analyze / test-design / implement / code-review /
/// acceptance × executor / evaluator，含 `implement/decision`）。
const SURFACE_MATRIX: &[(&str, Option<&str>)] = &[
    ("explore", None),
    ("archi", None),
    ("config", None),
    ("debug", None),
    ("change", Some("chg/proposal/executor/1")),
    ("change", Some("chg/proposal/evaluator/1")),
    ("change", Some("chg/dev-design/executor/1")),
    ("change", Some("chg/dev-design/evaluator/1")),
    ("change", Some("chg/code-analyze/executor/1")),
    ("change", Some("chg/code-analyze/evaluator/1")),
    ("change", Some("chg/test-design/executor/1")),
    ("change", Some("chg/test-design/evaluator/1")),
    ("change", Some("chg/implement/executor/1")),
    ("change", Some("chg/implement/evaluator/1")),
    ("change", Some("chg/implement/decision/1")),
    ("change", Some("chg/code-review/executor/1")),
    ("change", Some("chg/code-review/evaluator/1")),
    ("change", Some("chg/acceptance/executor/1")),
    ("change", Some("chg/acceptance/evaluator/1")),
    ("change", Some("0199a2f0-chat-0001-000000000001")),
];

/// `tool_surface` 入参形态底座。
fn surface_provenance(source: &str, source_ref: Option<&str>) -> SessionProvenance {
    SessionProvenance {
        source: source.to_owned(),
        source_ref: source_ref.map(str::to_owned),
    }
}

/// 字面名清单转 owned 序列（与 `surface_names` 同类型，便于逐名断言）。
fn owned_names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// 投影的名字序列（项数 / 项序观测面）。
fn surface_names(tools: &[agent::SessionToolInfo]) -> Vec<String> {
    tools.iter().map(|tool| tool.name.clone()).collect()
}

/// 同一 `(provenance, prompt)` 的 `mount::definitions` 名字序列（同源对拍面）。
fn mount_names(provenance: &SessionProvenance, prompt: &str) -> Vec<String> {
    let injections = injections_of(&provenance.source, provenance.source_ref.as_deref());
    crate::sdk::mount::definitions(&injections, prompt)
        .expect("挂载清单装配应成功")
        .into_iter()
        .map(|mount| mount.definition.name)
        .collect()
}

/// 投影逐项与 `mount::definitions` 的三字段逐字节对拍（项数 / 项序 / 两动态位）。
fn assert_same_as_mounts(provenance: &SessionProvenance, prompt: &str) {
    let tools = crate::tool_surface(provenance, prompt).expect("投影应成功");
    let injections = injections_of(&provenance.source, provenance.source_ref.as_deref());
    let mounts = crate::sdk::mount::definitions(&injections, prompt).expect("挂载清单装配应成功");
    assert_eq!(
        tools.len(),
        mounts.len(),
        "项数一致（provenance={provenance:?}，prompt={prompt:?}）"
    );
    for (tool, mount) in tools.iter().zip(mounts.iter()) {
        assert_eq!(tool.name, mount.definition.name, "name 逐字节一致");
        assert_eq!(
            tool.description, mount.definition.description,
            "description 原文逐字节一致（{}）",
            tool.name
        );
        assert_eq!(
            tool.parameters, mount.definition.parameters,
            "parameters 全文深等一致（{}）",
            tool.name
        );
    }
}

/// `compose.rs` 的 `fn tool_surface` 函数体切片（自函数头起至下一个 `\nfn `
/// 收口，剔除注释行）——单源结构断言的观测面。
fn tool_surface_body() -> String {
    let source = include_str!("compose.rs");
    let start = source
        .find("fn tool_surface(")
        .expect("fn tool_surface 定义在场");
    let rest = &source[start..];
    let body = rest.split("\nfn ").next().expect("函数体到下一个 fn 为止");
    body.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 正向：explore 臂投影十项、每项恰三键、逐项三字段与挂载定义逐字节相等。
#[test]
fn tool_surface_explore单源正路径十项三字段与挂载定义逐字节相等() {
    let provenance = surface_provenance("explore", None);
    let tools = crate::tool_surface(&provenance, "").expect("explore 臂投影应成功");

    assert_eq!(tools.len(), 10, "explore 臂恰十项");
    assert_eq!(
        surface_names(&tools),
        owned_names(&[
            "read",
            "grep",
            "glob",
            "ls",
            "edit",
            "bash",
            EXPLORE_NOTE_TOOL,
            DB_TABLES_TOOL,
            DB_QUERY_TOOL,
            "ask_user_question",
        ]),
        "十项按 registry 序（write 移除）+ ask 位尾追加"
    );
    for tool in &tools {
        let value = serde_json::to_value(tool).expect("投影项应可序列化");
        let object = value.as_object().expect("投影项为对象");
        assert_eq!(object.len(), 3, "每项恰三键（{}）", tool.name);
        assert!(object.contains_key("name"), "name 键在场");
        assert!(object.contains_key("description"), "description 键在场");
        assert!(object.contains_key("parameters"), "parameters 键在场");
    }
    assert_same_as_mounts(&provenance, "");
}

/// 正向（参数化 provenance 矩阵）：四臂 + 兜底 + change 各 role 的投影名字序列
/// 与 `mount::definitions` 逐名一致，项序取 registry 序而非注入清单书写序。
#[test]
fn tool_surface_四臂与兜底同源_名字序等于registry过滤序() {
    for (source, source_ref) in SURFACE_MATRIX {
        let provenance = surface_provenance(source, *source_ref);
        let tools = crate::tool_surface(&provenance, "").expect("四臂 + 兜底均应成功");
        assert_eq!(
            surface_names(&tools),
            mount_names(&provenance, ""),
            "投影名字序列 == mount::definitions 名字序列（{source} / {source_ref:?}）"
        );
        assert_same_as_mounts(&provenance, "");
    }

    // 项序 = registry 序而非注入清单书写序：`dev-design/executor` 的
    // `archi_matrix` 书写序（… check / contract / element / relation）≠ 输出序
    let provenance = surface_provenance("change", Some("chg/dev-design/executor/1"));
    let names = surface_names(&crate::tool_surface(&provenance, "").expect("投影应成功"));
    let element = names
        .iter()
        .position(|name| name == crate::sdk::mount::ARCHI_ELEMENT_TOOL)
        .expect("archi_element 在场");
    let relation = names
        .iter()
        .position(|name| name == crate::sdk::mount::ARCHI_RELATION_TOOL)
        .expect("archi_relation 在场");
    let contract = names
        .iter()
        .position(|name| name == crate::sdk::mount::ARCHI_CONTRACT_TOOL)
        .expect("archi_contract 在场");
    assert!(
        element < relation && relation < contract,
        "项序为 registry 序（element → relation → contract），实际: {names:?}"
    );
    let written = super::archi_matrix("dev-design", "executor").expect("矩阵命中");
    let written_contract = written
        .iter()
        .position(|name| *name == crate::sdk::mount::ARCHI_CONTRACT_TOOL)
        .expect("书写序含 archi_contract");
    let written_relation = written
        .iter()
        .position(|name| *name == crate::sdk::mount::ARCHI_RELATION_TOOL)
        .expect("书写序含 archi_relation");
    assert!(
        written_contract < written_relation,
        "注入清单书写序与本投影序不同（对照臂：contract 在 relation 之前）"
    );
}

/// 异常（参数化 5 形态）：change 臂畸形 `source_ref` → fail-closed 兜底（七内建 +
/// 两 DB + ask），零 archi 工具、零 `finish_step`，不 panic 不 Err。
#[test]
fn tool_surface_change畸形source_ref五形态兜底零archi零finish() {
    for source_ref in [
        None,
        Some(""),
        Some("c/x/y"),
        Some("c/dev-design/executor/abc"),
        Some("c//executor/1"),
    ] {
        let provenance = surface_provenance("change", source_ref);
        let tools =
            crate::tool_surface(&provenance, "").expect("畸形 source_ref fail-closed 不 Err");
        let names = surface_names(&tools);

        let mut expected = seven();
        expected.push(DB_TABLES_TOOL.to_owned());
        expected.push(DB_QUERY_TOOL.to_owned());
        expected.push("ask_user_question".to_owned());
        assert_eq!(
            names, expected,
            "七内建 + 两 DB + ask（source_ref={source_ref:?}）"
        );
        assert!(
            names.iter().all(|name| !name.starts_with("archi_")),
            "零 archi 工具（source_ref={source_ref:?}）"
        );
        assert!(
            !names.iter().any(|name| name == "finish_step"),
            "零 finish_step（source_ref={source_ref:?}）"
        );
    }
}

/// 异常：装配层 `Err` 原样直透——两调均以 `?` 透传（零 `unwrap_or*` / `.ok()` /
/// `vec![]` 回退），挂载清单外名字的既有 `Err` 契约原样可传导，不静默回退为空面。
#[test]
fn tool_surface_装配err直透不静默回退空面() {
    // 挂载清单外名字的既有 Err 契约（`mount::definitions` 侧，投影的 `Err` 源）
    let injections = crate::sdk::mount::injected(&["read", "tool_surface_unknown"]);
    let error =
        crate::sdk::mount::definitions(&injections, "").expect_err("挂载清单外名字必须 Err");
    assert!(
        error.starts_with("注入面非法工具名: tool_surface_unknown（挂载清单外）"),
        "既有 Err 文案原样可传导，实际: {error}"
    );

    // 投影函数体两调均以 `?` 透传
    let body = tool_surface_body();
    assert_eq!(
        body.matches("assemble_injections(provenance)?").count(),
        1,
        "装配错以 `?` 直透"
    );
    assert_eq!(
        body.matches("mount::definitions(&injections, prompt)?")
            .count(),
        1,
        "挂载装配错以 `?` 直透"
    );
    for swallow in ["unwrap_or", ".ok()", ".unwrap(", ".expect(", "vec![]"] {
        assert!(!body.contains(swallow), "投影不静默回退、不吞错：{swallow}");
    }
}

/// 边界（源码自证）：`tool_surface` 实现体单源两调——零第二份名字清单 / 追加分支 /
/// 档位 / 落库 / 文件读取。
#[test]
fn tool_surface_实现体单源两调零第二份清单() {
    let source = include_str!("compose.rs");
    assert_eq!(
        source.matches("fn tool_surface(").count(),
        1,
        "`fn tool_surface` 定义恰一处"
    );

    let body = tool_surface_body();
    assert_eq!(
        body.matches("assemble_injections(").count(),
        1,
        "`assemble_injections` 恰一次调用"
    );
    assert_eq!(
        body.matches("mount::definitions(").count(),
        1,
        "`mount::definitions` 恰一次调用"
    );
    assert_eq!(
        body.matches("SessionToolInfo {").count(),
        1,
        "三字段映射恰一次"
    );
    for forbidden in [
        "\"read\"",
        "\"write\"",
        "\"bash\"",
        "TOOL_NAMES",
        "ARCHI_",
        "DB_TABLES_TOOL",
        "DB_QUERY_TOOL",
        "ask_user_question",
        "finish_step",
        "policy::allows",
        "ToolTier",
        "ToolExec",
        "Store",
        "WorkspaceStores",
        "std::fs",
        "read_to_string",
        "stamp_",
    ] {
        assert!(
            !body.contains(forbidden),
            "投影实现体零第二份实现 / 零落库 / 零文件读取：{forbidden}"
        );
    }
    for field in ["name:", "description:", "parameters:"] {
        assert!(body.contains(field), "三字段映射逐项在场：{field}");
    }
}

/// 边界（参数化 2 形态 · AC-4）：evaluator provenance 下 `finish_step` 在场且不含
/// `items[].id.enum`（合法 JSON Schema）；带清单 prompt 时唯一差异是该 `enum`。
#[test]
fn tool_surface_prompt空串边界_evaluator清单id无enum且带prompt只多enum() {
    let provenance = surface_provenance("change", Some("chg/dev-design/evaluator/1"));

    let bare = crate::tool_surface(&provenance, "").expect("空串 prompt 投影应成功");
    let finish = bare
        .iter()
        .find(|tool| tool.name == "finish_step")
        .expect("evaluator 投影的 finish_step 在场");
    let id_schema = &finish.parameters["properties"]["items"]["items"]["properties"]["id"];
    assert!(
        id_schema.is_object(),
        "items[].id 为对象（合法 JSON Schema 形态）"
    );
    assert_eq!(
        id_schema["type"],
        serde_json::json!("string"),
        "id 形态 type 为 string"
    );
    assert!(
        id_schema["description"].is_string(),
        "id 形态 description 在场"
    );
    assert!(
        id_schema.get("enum").is_none(),
        "空串 prompt：零 enum 键（空数组是非法 JSON Schema 形态）"
    );

    let with_prompt = crate::tool_surface(&provenance, SURFACE_CHECKLIST_PROMPT)
        .expect("带清单 prompt 投影应成功");
    let finish_with = with_prompt
        .iter()
        .find(|tool| tool.name == "finish_step")
        .expect("finish_step 在场");
    assert_eq!(
        finish_with.parameters["properties"]["items"]["items"]["properties"]["id"]["enum"],
        serde_json::json!(["C1", "C2"]),
        "enum 由 prompt 清单 ID 派生"
    );

    // 唯一差异：id 下多出 enum（其余字段 / 其余项逐字节相同）
    let mut patched = bare.clone();
    let patched_finish = patched
        .iter_mut()
        .find(|tool| tool.name == "finish_step")
        .expect("finish_step 在场");
    patched_finish.parameters["properties"]["items"]["items"]["properties"]["id"]["enum"] =
        serde_json::json!(["C1", "C2"]);
    assert_eq!(
        patched, with_prompt,
        "两形态的唯一差异是 id 下多出 enum（其余项与其余字段零差异）"
    );
    assert_eq!(
        surface_names(&bare),
        surface_names(&with_prompt),
        "项数与项序不受 prompt 影响"
    );
}

/// 边界：`FinishSpec::Decision` 完全不吃 prompt——空串与带清单 prompt 两次结果
/// 逐字节相同，`finish_step` 在场且无 `items[].id.enum` 差异。
#[test]
fn tool_surface_decision不吃prompt() {
    let provenance = surface_provenance("change", Some("chg/implement/decision/1"));
    let bare = crate::tool_surface(&provenance, "").expect("空串 prompt 投影应成功");
    let with_prompt = crate::tool_surface(&provenance, SURFACE_CHECKLIST_PROMPT)
        .expect("带清单 prompt 投影应成功");

    assert_eq!(
        serde_json::to_string(&bare).expect("序列化成功"),
        serde_json::to_string(&with_prompt).expect("序列化成功"),
        "decision 档位不吃 prompt（两次 Result 逐字节相同）"
    );
    let finish = bare
        .iter()
        .find(|tool| tool.name == "finish_step")
        .expect("decision 形态的 finish_step 在场");
    assert!(
        finish.parameters["properties"]["items"].is_null(),
        "decision 形态无 items 数组（因而无 items[].id.enum 差异）"
    );
    assert_eq!(
        finish.parameters["properties"]["action"]["enum"],
        serde_json::json!(["backtrack", "stop"]),
        "两动作封闭集原样搬运"
    );
}

/// 边界（AC-5）：`write` / `bash` 在 `Default` 语义下照常在场；每项键集恰三字段
/// （零 tier / 可执行性字段）；`web_search` 名零在场；无 MCP 第二来源；零
/// `policy::allows`。
#[test]
fn tool_surface_保真度边界_write与bash在场且零web_search零tier() {
    for (source, source_ref) in [
        ("debug", None),
        ("archi", None),
        ("change", Some("chg/implement/executor/1")),
    ] {
        let provenance = surface_provenance(source, source_ref);
        let names = surface_names(&crate::tool_surface(&provenance, "").expect("投影应成功"));
        assert!(
            names.iter().any(|name| name == "write"),
            "{source} 臂 write 照常在场"
        );
        assert!(
            names.iter().any(|name| name == "bash"),
            "{source} 臂 bash 照常在场"
        );
    }

    for (source, source_ref) in SURFACE_MATRIX {
        let provenance = surface_provenance(source, *source_ref);
        let tools = crate::tool_surface(&provenance, "").expect("投影应成功");
        for tool in &tools {
            assert_ne!(
                tool.name, "web_search",
                "服务端工具不进客户端工具面（{source} / {source_ref:?}）"
            );
            let value = serde_json::to_value(tool).expect("投影项应可序列化");
            let object = value.as_object().expect("投影项为对象");
            let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                vec!["description", "name", "parameters"],
                "每项键集恰三字段（零 tier / 可执行性字段）：{}",
                tool.name
            );
            assert!(
                !object.contains_key("mcp"),
                "sdk 无 MCP 第二来源字段：{}",
                tool.name
            );
        }
        let text = serde_json::to_string(&tools).expect("序列化成功");
        assert!(
            !text.contains("web_search") && !text.contains("\"mcp"),
            "{source} 臂投影零 web_search / 零 mcp 来源"
        );
    }

    assert!(
        !tool_surface_body().contains("policy::allows"),
        "投影内零 policy::allows（不判准入，tier 不入出线面）"
    );
}

/// 边界（参数化）：空串来源兜底、`source_ref` 两形态等形、prompt 四形态（空串 /
/// 超长 / 含 `\n\0` / 含 emoji）不渗入非 evaluator 项，evaluator 臂空清单 prompt
/// 同样无 enum；五形态零 panic。
#[test]
fn tool_surface_空值与怪值边界_prompt四形态与source空串零panic() {
    let blank_source = surface_provenance("", None);
    let tools = crate::tool_surface(&blank_source, "").expect("空串来源兜底不 Err");
    let mut expected = seven();
    expected.push("ask_user_question".to_owned());
    assert_eq!(
        surface_names(&tools),
        expected,
        "空串来源 = 兜底臂（七内建 + ask）"
    );
    assert_eq!(
        surface_names(
            &crate::tool_surface(&surface_provenance("debug", Some("")), "")
                .expect("Some(\"\") 同兜底")
        ),
        surface_names(
            &crate::tool_surface(&surface_provenance("debug", None), "").expect("None 同兜底")
        ),
        "source_ref = Some(\"\") 与 None 同形"
    );

    let long_prompt = "中".repeat(1200);
    let prompts = [
        "",
        long_prompt.as_str(),
        "带\n\0空字节的 prompt",
        "带 emoji 🎉 的 prompt",
    ];

    let non_evaluator = surface_provenance("change", Some("chg/dev-design/executor/1"));
    let baseline =
        serde_json::to_string(&crate::tool_surface(&non_evaluator, "").expect("基线投影"))
            .expect("序列化成功");
    for prompt in prompts {
        let tools =
            crate::tool_surface(&non_evaluator, prompt).expect("非 evaluator 臂任何 prompt 均成功");
        assert_eq!(
            serde_json::to_string(&tools).expect("序列化成功"),
            baseline,
            "prompt 不渗入其它项（{prompt:?}）"
        );
    }

    let evaluator = surface_provenance("change", Some("chg/dev-design/evaluator/1"));
    let bare = crate::tool_surface(&evaluator, "").expect("空串 prompt 投影应成功");
    let header_only =
        crate::tool_surface(&evaluator, SURFACE_HEADER_ONLY_PROMPT).expect("空清单 prompt 应成功");
    assert_eq!(
        serde_json::to_string(&bare).expect("序列化成功"),
        serde_json::to_string(&header_only).expect("序列化成功"),
        "空清单 prompt 与空串同形（同样无 enum）"
    );
    for prompt in prompts {
        assert!(
            crate::tool_surface(&evaluator, prompt).is_ok(),
            "evaluator 臂 prompt 四形态零 panic（{prompt:?}）"
        );
    }
}

/// 边界（参数化 5 provenance）：纯函数 / 幂等——同一 `(provenance, prompt)` 连续
/// 两次调用结果逐字段相等（零缓存 / 零时钟 / 零 IO）。
#[test]
fn tool_surface_纯函数幂等_五provenance各两次逐字段相等() {
    for (source, source_ref) in [
        ("explore", None),
        ("archi", None),
        ("config", None),
        ("change", Some("chg/dev-design/executor/1")),
        ("debug", None),
    ] {
        let provenance = surface_provenance(source, source_ref);
        let first = crate::tool_surface(&provenance, "").expect("首次投影应成功");
        let second = crate::tool_surface(&provenance, "").expect("再次投影应成功");
        assert_eq!(
            first, second,
            "同一 (provenance, prompt) 两次调用逐字段相等（{source} / {source_ref:?}）"
        );
    }
}

/// 正向：项序与三字段搬运算术——投影名字序 = registry 过滤序（ask 尾追加、
/// executor 无 `finish_step`），`parameters` 深层 JSON 原样搬运。
#[test]
fn tool_surface_项序与三字段搬运算术() {
    let provenance = surface_provenance("change", Some("chg/dev-design/executor/1"));
    let tools = crate::tool_surface(&provenance, "").expect("投影应成功");
    let names = surface_names(&tools);

    let injections = injections_of("change", Some("chg/dev-design/executor/1"));
    let selected = injections.tools.clone().expect("change 臂名字清单在场");
    let mut expected: Vec<String> = crate::sdk::mount::registry()
        .iter()
        .filter(|mount| selected.iter().any(|name| name == &mount.definition.name))
        .map(|mount| mount.definition.name.clone())
        .collect();
    expected.push("ask_user_question".to_owned());
    assert_eq!(
        names, expected,
        "投影项序 == registry 过滤序 + ask 位尾追加"
    );
    assert_eq!(
        names.last().map(String::as_str),
        Some("ask_user_question"),
        "ask 位在末尾（ask 先 / finish 后追加规则）"
    );
    assert!(
        !names.iter().any(|name| name == "finish_step"),
        "executor 位无 finish_step"
    );

    let mounts = crate::sdk::mount::definitions(&injections, "").expect("挂载清单装配应成功");
    for (tool, mount) in tools.iter().zip(mounts.iter()) {
        assert_eq!(
            serde_json::to_value(&tool.parameters).expect("序列化成功"),
            serde_json::to_value(&mount.definition.parameters).expect("序列化成功"),
            "parameters 深层 JSON 逐键相等（{}）",
            tool.name
        );
        assert_eq!(
            tool.description, mount.definition.description,
            "description 原文（含中文）逐字搬运（{}）",
            tool.name
        );
    }

    // 深层结构在场：`properties` / `required` / 中文描述 / 数组 / null 型
    let bash = tools
        .iter()
        .find(|tool| tool.name == "bash")
        .expect("bash 项在场");
    assert!(
        bash.parameters["properties"]["command"].is_object(),
        "properties 深层在场"
    );
    assert!(bash.parameters["required"].is_array(), "required 数组在场");

    // archi 臂关系写工具的深层形态（`["string", "null"]` / `enum` 数组 / maxLength）
    let archi =
        crate::tool_surface(&surface_provenance("archi", None), "").expect("archi 投影应成功");
    let relation = archi
        .iter()
        .find(|tool| tool.name == crate::sdk::mount::ARCHI_RELATION_TOOL)
        .expect("archi_relation 项在场");
    assert_eq!(
        relation.parameters["properties"]["desc"]["type"],
        serde_json::json!(["string", "null"]),
        "可空型数组原样搬运"
    );
    assert!(
        relation.parameters["properties"]["action"]["enum"].is_array(),
        "enum 数组原样搬运"
    );
}

/// 正向：返回值类型即 core 契约类型 `agent::SessionToolInfo`（编译锚 + 形态保持）。
#[test]
fn tool_surface_返回值类型即core契约类型() {
    fn takes(tools: Vec<agent::SessionToolInfo>) -> Vec<agent::SessionToolInfo> {
        tools
    }
    let provenance = surface_provenance("explore", None);
    let tools = takes(crate::tool_surface(&provenance, "").expect("投影应成功"));

    assert_eq!(tools.len(), 10, "返回元素类型 = agent::SessionToolInfo");
    let first = &tools[0];
    assert_eq!(first.name, "read", "三字段与 ToolMount.definition 同源映射");
    assert!(!first.description.is_empty(), "description 为原文（非空）");
    assert!(first.parameters.is_object(), "parameters 为不透明 JSON");
}

/// 回归锚：`fn tool_surface` 定义位于 `fn assemble_injections` 之后（不插队既有
/// 函数）；矩阵九行命中数与既有装配面不变。
#[test]
fn tool_surface_定义位置锚_在assemble_injections之后且既有装配面不变() {
    let source = include_str!("compose.rs");
    let assemble_at = source
        .find("fn assemble_injections(")
        .expect("assemble_injections 在场");
    let surface_at = source.find("fn tool_surface(").expect("tool_surface 在场");
    let injected_at = source.find("fn injected(").expect("injected 在场");
    assert!(
        assemble_at < surface_at,
        "fn tool_surface 位于 fn assemble_injections 之后"
    );
    assert!(
        surface_at < injected_at,
        "tool_surface 不插队既有函数（injected 仍在其后）"
    );

    let mut matched = 0;
    for phase in [
        "proposal",
        "dev-design",
        "code-analyze",
        "test-design",
        "implement",
        "code-review",
        "acceptance",
    ] {
        for role in ["executor", "evaluator", "decision"] {
            if super::archi_matrix(phase, role).is_some() {
                matched += 1;
            }
        }
    }
    assert_eq!(matched, 9, "矩阵恰九行命中（既有回归锚）");
}

// ===========================================================================
// change 通用会话：全套 archi 工具 + 知识 preamble + 写权不挂锁
// ===========================================================================

/// 正向：change 通用会话（`source = "change"` 且单段非空 `source_ref`）装配为
/// 七内建 + 八 archi 名 + 两 DB 名、`preamble = knowledge()`、`ask = Flow`、
/// `finish = None`、`protect = None`、`before_done = None`。
#[test]
fn change通用会话臂下发全套archi且不挂锁() {
    let injections = injections_of("change", Some("0199a2f0-chat-0001-000000000001"));
    let mut expected = seven();
    expected.extend(archi_names().iter().map(|name| (*name).to_owned()));
    expected.push(DB_TABLES_TOOL.to_owned());
    expected.push(DB_QUERY_TOOL.to_owned());
    assert_eq!(
        injections.tools,
        Some(expected),
        "change 通用会话名字清单 = 七内建 + 八 archi 名 + 两 DB 名"
    );
    assert_eq!(
        injections.preamble,
        crate::archi_knowledge::knowledge(),
        "preamble 与 archi 臂同一份架构会话知识"
    );
    assert_eq!(injections.ask, Some(agent::AskMode::Flow), "ask 恒 Flow");
    assert_eq!(injections.finish, None, "通用会话无收口档位");
    assert!(injections.protect.is_none(), "change 通用会话不挂相位锁");
    assert_eq!(injections.before_done, None, "通用会话不装配收口前自检");
}

/// 异常：单段判据带边界——空串 / 首尾空白 / 多段（两段或四段畸形）仍 fail-closed：
/// 零 archi 工具且挂锁；两段非空（无 attempt 数字段）不误判为通用会话。
#[test]
fn change通用会话判据边界() {
    for source_ref in [
        None,
        Some(""),
        Some("   "),
        Some(" chg"),
        Some("chg "),
        Some("a/b"),
    ] {
        let injections = injections_of("change", source_ref);
        assert_eq!(
            injections.tools,
            Some(change_arm()),
            "source_ref {source_ref:?} 仍零 archi 工具"
        );
        assert!(
            injections.preamble.is_none(),
            "source_ref {source_ref:?} 无知识 preamble"
        );
        assert!(
            injections.protect.is_some(),
            "source_ref {source_ref:?} 仍挂锁"
        );
    }
}

/// 边界：change 通用会话在保护闸面放行——`write` / `edit` 与其 `archi_element` /
/// `archi_relation` 写臂都不被相位锁拦截（落点由会话 cwd = worktree 约束）。
#[test]
fn change通用会话写模型与契约不被相位锁拒() {
    let injections = injections_of("change", Some("0199a2f0-chat-0001-000000000001"));
    let rules =
        crate::sdk::protect::ProtectRules::load(None).with_session(injections.protect.clone());
    let root = std::path::Path::new("/repo");
    for relative in [
        format!(
            "{}/01-core.toml",
            foundation::layout::archi_graph_model_rel_dir()
        ),
        format!(
            "{}/App/Auth.schema.json",
            foundation::layout::archi_models_rel_dir()
        ),
    ] {
        let path = format!("/repo/{relative}");
        assert!(
            rules
                .evaluate("write", &serde_json::json!({ "path": path }), root)
                .is_none(),
            "change 通用会话写 {relative} 应放行（不挂相位锁）"
        );
        assert!(
            rules
                .evaluate_target(
                    crate::sdk::mount::ARCHI_ELEMENT_TOOL,
                    std::path::Path::new(&path)
                )
                .is_none(),
            "change 通用会话 archi_element 落 {relative} 应放行"
        );
    }
}
