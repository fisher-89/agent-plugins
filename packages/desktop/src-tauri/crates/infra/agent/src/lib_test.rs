use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::sdk::config::Protocol;
use crate::sdk::runner::SdkRunner;
use crate::{
    compose_turn, session_query, ComposedTurn, EngineConfig, EngineFacade, EngineKind,
    ResumeTranscript,
};
use agent::AgentRunner;
use store::{WorkspaceStores, CLI_TENANT_RETIRED};

/// 内存三形态闭包替身 + 调用计数（装载缝注入依赖的测试侧替身）。
fn counting_loader(
    result: Result<Option<Vec<agent::AgentEvent>>, String>,
) -> (ResumeTranscript, Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let loader: ResumeTranscript = Arc::new(move |_session_id: &str| {
        counter.fetch_add(1, Ordering::Relaxed);
        match &result {
            Ok(events) => Ok(events.clone()),
            Err(error) => Err(error.clone()),
        }
    });
    (loader, calls)
}

// ---------------------------------------------------------------------------
// crate 根导出面锚定（任一 re-export 破坏即编译失败）
// ---------------------------------------------------------------------------

#[test]
#[allow(clippy::type_complexity)]
fn crate根导出面锚定_组合根与查询面与既有门面re_export可达() {
    // compose_turn / ComposedTurn 以签名锚定（零调用；store 半边 = 命令层
    // 预解析注入的 workspace root 库实例，design D8 拆参）
    let compose_signature: fn(
        &WorkspaceStores,
        Arc<agent::StopRegistry>,
        Arc<agent::SessionStreamRegistry>,
        Arc<agent::AskRegistry>,
        Arc<agent::SteerRegistry>,
        Arc<store::Store>,
        Option<i64>,
        &std::path::Path,
        Option<Arc<dyn orchestration::port::AskPort>>,
        Option<Arc<dyn archi::ArtifactWriter>>,
        &str,
    ) -> Result<ComposedTurn, String> = compose_turn;
    let _ = compose_signature;

    // session_query（store_port 模块经 crate 根可达）：签名锚定
    let query_signature: fn(Arc<store::Store>) -> Arc<dyn agent::SessionQuery> = session_query;
    let _ = query_signature;

    // EngineConfig 三字段零改动承诺回归（构造形态与 empty 占位）
    let config = EngineConfig {
        protocol: Protocol::Openai,
        api_key: "k".to_owned(),
        base_url: "http://127.0.0.1:9/v1".to_owned(),
        model_high: "mh".to_owned(),
        model_low: "ml".to_owned(),
    };
    assert!(!config.api_key.is_empty());
    let empty = EngineConfig::empty();
    assert!(
        empty.api_key.is_empty()
            && empty.base_url.is_empty()
            && empty.model_high.is_empty()
            && empty.model_low.is_empty()
    );

    // with_context_window 经门面可达（builder 缝锚定；不新增顶层 re-export 面
    // ——方法挂在 EngineFacade 上，无 crate 根 re-export）
    let windowed = EngineFacade::new().with_context_window(Some(200_000));
    let _ = windowed;
}

#[test]
fn engine_kind线格式值域逐字为cli与sdk且非法值拒绝() {
    for (kind, expected) in [(EngineKind::Cli, "cli"), (EngineKind::Sdk, "sdk")] {
        let serialized = serde_json::to_string(&kind).expect("序列化成功");
        assert_eq!(
            serialized,
            format!("\"{expected}\""),
            "线格式逐字 {expected}"
        );
        let roundtrip: EngineKind = serde_json::from_str(&serialized).expect("反序列化成功");
        assert_eq!(roundtrip, kind);
    }
    assert!(
        serde_json::from_str::<EngineKind>("\"api\"").is_err(),
        "清单外引擎值拒绝"
    );
}

// ---------------------------------------------------------------------------
// ResumeTranscript 缝语义平移（类型形状不变）
// ---------------------------------------------------------------------------

#[test]
fn resume_transcript缝类型形状入参str返回result_option_vec且闭包替身可注入() {
    // 形状锚定：Arc<dyn Fn(&str) -> Result<Option<Vec<AgentEvent>>, String> + Send + Sync>
    let (loader, calls) = counting_loader(Ok(Some(Vec::new())));

    // 直接调用形状回归：入参 &str、返回 Result<Option<Vec<AgentEvent>>, String>
    // （Ok(None) / Ok(Some(vec)) / Err 三形态均闭包可编程、原样透传）
    let direct = loader("ses-1").expect("Ok 形态返回 Ok");
    assert_eq!(direct, Some(Vec::new()), "Ok(Some(空史)) 形态原样透传");
    let (err_loader, err_calls) = counting_loader(Err("读取失败".to_owned()));
    assert!(err_loader("ses-2").is_err(), "Err 形态原样返回 Err(String)");
    let (none_loader, none_calls) = counting_loader(Ok(None));
    assert_eq!(
        none_loader("ses-3").expect("None 形态返回 Ok"),
        None,
        "Ok(None) 形态原样透传"
    );
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    assert_eq!(err_calls.load(Ordering::Relaxed), 1);
    assert_eq!(none_calls.load(Ordering::Relaxed), 1);
}

// ---------------------------------------------------------------------------
// 门面分发回归
// ---------------------------------------------------------------------------

#[test]
fn sdk臂空配置open以config_missing显式失败() {
    let runner = EngineFacade::new()
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("Sdk 臂构造成功");
    let error = runner
        .open_session(agent::SessionOpen {
            injections: agent::SessionInjections::default(),
            ctx: agent::SessionCtx {
                workspace_root: Path::new("C:\\ws").to_path_buf(),
                permission_mode: agent::AgentPermissionMode::BypassPermissions,
                model_level: agent::ModelLevel::High,
            },
            session: agent::SessionRef::New,
            session_id: "core-session-1".to_owned(),
            prior_handle: None,
        })
        .expect_err("Sdk 臂空配置必须显式失败");
    assert!(
        matches!(error, agent::AgentStartError::ConfigMissing(ref message)
            if message.contains("api_key") && message.contains("base_url") && message.contains("model")),
        "Sdk 臂空配置 ConfigMissing 区分三成因，实际: {error:?}"
    );
}

// ---------------------------------------------------------------------------
// with_context_window builder 缝（AC-9 门面半边）
// ---------------------------------------------------------------------------

/// 直调 open_session 的 Continue 形态底座。
fn open_continue(session_id: &str) -> agent::SessionOpen {
    agent::SessionOpen {
        injections: agent::SessionInjections::default(),
        ctx: agent::SessionCtx {
            workspace_root: Path::new("C:\\ws").to_path_buf(),
            permission_mode: agent::AgentPermissionMode::BypassPermissions,
            model_level: agent::ModelLevel::High,
        },
        session: agent::SessionRef::Continue {
            id: session_id.to_owned(),
        },
        session_id: "core-session-1".to_owned(),
        prior_handle: Some(session_id.to_owned()),
    }
}

#[test]
fn with_context_window_builder链式构造且分发行为与直构一致() {
    // 链式构造：new() → with_context_window(Some)（builder 缝，链式语义）
    let via_facade = EngineFacade::new()
        .with_context_window(Some(200_000))
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("Sdk 臂构造成功");
    let via_direct = SdkRunner::new(EngineConfig::empty(), None, Some(200_000), None);

    // 门面分发行为与直构一致（open 校验错误面等价断言，沿既有门面分发一致性口径）
    let facade_error = via_facade
        .open_session(open_continue("ses-window"))
        .expect_err("空配置必须 Err");
    let direct_error = via_direct
        .open_session(open_continue("ses-window"))
        .expect_err("直构同口径 Err");
    assert_eq!(
        facade_error, direct_error,
        "with_context_window 门面分发与直构 SdkRunner::new 三参一致"
    );

    // with_context_window(None) 同为合法载荷（透传 None = 缺省防线）
    let none_facade = EngineFacade::new()
        .with_context_window(None)
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("Sdk 臂构造成功");
    let none_direct = SdkRunner::new(EngineConfig::empty(), None, None, None);
    assert_eq!(
        none_facade
            .open_session(open_continue("ses-window-none"))
            .expect_err("")
            .to_string(),
        none_direct
            .open_session(open_continue("ses-window-none"))
            .expect_err("")
            .to_string(),
        "None 载荷分发行为一致"
    );
}

#[test]
fn 既有构造路径缺省none不变_续会话校验行为与现状一致() {
    // with_resume_transcript 产物（不携窗长）→ runner_for(Sdk)：Continue 校验
    // 行为与直构 SdkRunner::new(cfg, loader, None) 一致（缺省防线装配不改校验面）
    let (loader, _calls) = counting_loader(Ok(None));
    let via_facade = EngineFacade::with_resume_transcript(loader)
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Sdk 臂构造成功");
    let (direct_loader, _direct_calls) = counting_loader(Ok(None));
    let via_direct = SdkRunner::new(complete_cfg(), Some(direct_loader), None, None);

    let facade_error = via_facade
        .open_session(open_continue("ses-facade-default"))
        .expect_err("会话不存在必须 Err");
    let direct_error = via_direct
        .open_session(open_continue("ses-facade-default"))
        .expect_err("直构同口径 Err");
    assert_eq!(
        facade_error, direct_error,
        "不携窗长（缺省 None）行为与现状一致，既有断言零漂移"
    );
    let _ = _calls;
    let _ = _direct_calls;
}

/// 完整配置底座（与 runner_test 同款拒连端点）。
fn complete_cfg() -> EngineConfig {
    EngineConfig {
        protocol: Protocol::Openai,
        api_key: "sk-test".to_owned(),
        base_url: "http://127.0.0.1:9/v1".to_owned(),
        model_high: "rig-test-model".to_owned(),
        model_low: "rig-test-model".to_owned(),
    }
}

// ---------------------------------------------------------------------------
// 门面 Cli 臂显式 Err 防御兜底（DD1 / AC-2 / AC-4 文案面）
// ---------------------------------------------------------------------------

#[test]
fn cli臂直入runner_for以逐字退役文案显式拒绝且不panic() {
    // 旁路构造防御形态：生产路径不可达（组合根 resolve 先行拒 Cli），该臂为
    // 结构保留 + 防御兜底——弃 `unreachable!`，显式 Err 不 panic
    let error = match EngineFacade::new().runner_for(EngineKind::Cli, EngineConfig::empty()) {
        Err(error) => error,
        Ok(_) => panic!("Cli 臂必须显式 Err，不得返回 Ok 产物"),
    };
    assert_eq!(
        error, CLI_TENANT_RETIRED,
        "错误串逐字 CLI_TENANT_RETIRED（四拒点同文案，DD3），实际: {error}"
    );
    assert!(
        error.contains("CLI 租户已下线") && error.contains("/agents"),
        "文案含退役事实与管理页引导，实际: {error}"
    );
}

#[test]
fn cli臂零ok变体混入_双值穷举恰一分支() {
    // `EngineKind` 双值 match 穷举：Sdk 构造 Ok 产物（真实 SdkRunner）、Cli 恒
    // Err——唯一 match 点结构不塌（AC-2），Err 面无已删类型产物（编译锚）
    for kind in [EngineKind::Sdk, EngineKind::Cli] {
        let result = EngineFacade::new().runner_for(kind, complete_cfg());
        match kind {
            EngineKind::Sdk => {
                let runner = result.expect("Sdk 臂构造 Ok");
                // 产物经 trait 面可驱动（空续会话装载缝 → 显式失败不 panic）
                assert!(
                    runner
                        .open_session(open_continue("ses-double-arms"))
                        .is_err(),
                    "Sdk 臂产物为可驱动的 AgentRunner"
                );
            }
            EngineKind::Cli => {
                let error = match result {
                    Err(error) => error,
                    Ok(_) => panic!("Cli 臂恒 Err（不可达死臂不产 runner）"),
                };
                assert_eq!(error, CLI_TENANT_RETIRED);
            }
        }
    }
}

#[test]
fn cli臂拒收面不触装载缝_调用计数恒零() {
    let (loader, calls) = counting_loader(Ok(Some(Vec::new())));
    let error = match EngineFacade::with_resume_transcript(loader)
        .runner_for(EngineKind::Cli, EngineConfig::empty())
    {
        Err(error) => error,
        Ok(_) => panic!("Cli 臂必须显式 Err"),
    };
    assert_eq!(error, CLI_TENANT_RETIRED, "拒收文案不因装载缝注入而漂移");
    assert_eq!(
        calls.load(Ordering::Relaxed),
        0,
        "Cli 臂拒收于构造面，装载缝零消费"
    );
}

// ---------------------------------------------------------------------------
// runner_for Sdk 臂构造接线边界（context_window / 字段 str 面）
// ---------------------------------------------------------------------------

#[test]
fn sdk臂窗长边界零与u64max均ok且行为与直构一致() {
    // `context_window: Option<u64>` 边界：Some(0) / Some(u64::MAX) 均 Ok 透传
    // （不 panic 不落缺省字面），分发行为与直构 SdkRunner 一致
    for window in [Some(0), Some(u64::MAX)] {
        let via_facade = EngineFacade::new()
            .with_context_window(window)
            .runner_for(EngineKind::Sdk, complete_cfg())
            .expect("Sdk 臂构造成功");
        let via_direct = SdkRunner::new(complete_cfg(), None, window, None);
        assert_eq!(
            via_facade
                .open_session(open_continue("ses-window-boundary"))
                .expect_err("无装载缝续会话必须显式失败")
                .to_string(),
            via_direct
                .open_session(open_continue("ses-window-boundary"))
                .expect_err("直构同口径失败")
                .to_string(),
            "窗长 {window:?} 载荷门面分发与直构一致"
        );
    }
}

#[tokio::test]
async fn sdk臂字段str边界怪值原样构造且空串仍逐字段判缺() {
    // 空串：仍判缺（不 trim 不回填——空即缺，字段面原样参与校验）
    let runner = EngineFacade::new()
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("空配置亦 Ok 构造（参数校验归 runner open 段，门面不抢做）");
    let blank_error = runner
        .open_session(open_continue("ses-blank-cfg"))
        .expect_err("空配置 open 必须显式失败");
    assert!(
        matches!(&blank_error, agent::AgentStartError::ConfigMissing(msg)
            if msg.contains("api_key") && msg.contains("base_url") && msg.contains("model")),
        "空串判缺成因可辨，实际: {blank_error:?}"
    );

    // 超长（>1000 字符）/ 特殊字符（`\n` `\0` emoji）/ 纯空白：非空即在场，
    // 构造面原样携带不加工（不 panic、不拒绝、不规范化为缺省）
    let weird = EngineConfig {
        protocol: Protocol::Openai,
        api_key: format!("sk-{}\n\u{0}🎯", "x".repeat(1024)),
        base_url: "   ".to_owned(),
        model_high: format!("m-high-{}", "超".repeat(1200)),
        model_low: String::new(),
    };
    let runner = EngineFacade::new()
        .runner_for(EngineKind::Sdk, weird)
        .expect("怪值配置构造成功");
    // Low 档：空串 model_low 原样参与判缺（怪值不吞掉空串成因）
    let low_error = runner
        .open_session(agent::SessionOpen {
            injections: agent::SessionInjections::default(),
            ctx: agent::SessionCtx {
                workspace_root: Path::new("C:\\ws").to_path_buf(),
                permission_mode: agent::AgentPermissionMode::BypassPermissions,
                model_level: agent::ModelLevel::Low,
            },
            session: agent::SessionRef::New,
            session_id: "core-session-1".to_owned(),
            prior_handle: None,
        })
        .expect_err("model_low 空串低档必须显式失败");
    assert!(
        matches!(&low_error, agent::AgentStartError::ConfigMissing(msg) if msg.contains("model_low")),
        "空串字段原样参与判缺，实际: {low_error:?}"
    );
    // High 档：怪值字段非缺即在场——open 成功（原样携带不加工不拒绝）
    let _session = runner
        .open_session(agent::SessionOpen {
            injections: agent::SessionInjections::default(),
            ctx: agent::SessionCtx {
                workspace_root: Path::new("C:\\ws").to_path_buf(),
                permission_mode: agent::AgentPermissionMode::BypassPermissions,
                model_level: agent::ModelLevel::High,
            },
            session: agent::SessionRef::New,
            session_id: "core-session-1".to_owned(),
            prior_handle: None,
        })
        .expect("超长 / 特殊字符 / 纯空白怪值 open 应成功（原样携带）");
}

// ---------------------------------------------------------------------------
// auto-named-explore：with_explore_note_store builder 缝（组合根 store 句柄
// 注入 builder）
// ---------------------------------------------------------------------------

/// 真实临时 workspace 库句柄装置（store_port_test 同款：tempdir + open_workspace）。
fn temp_store(tag: &str) -> (tempfile::TempDir, Arc<store::Store>) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("facade-explore-store-{tag}-"))
        .tempdir()
        .expect("创建临时目录失败");
    let db_path = dir.path().join("ws.redb");
    let store = Arc::new(
        store::Store::open_workspace(&db_path)
            .unwrap_or_else(|e| panic!("打开临时 workspace 库失败: {e}")),
    );
    (dir, store)
}

/// builder 链式：`with_explore_note_store(store)` 返回 `Self`，与
/// `with_context_window` 双向续链（两序均编译可达且构造成功——builder 缝
/// 与 `with_resume_transcript` / `with_context_window` 同型）。
#[test]
fn with_explore_note_store链式构造且与with_context_window双向续链() {
    let (_dir, store) = temp_store("chain");

    // store → window 序
    let chained = EngineFacade::new()
        .with_explore_note_store(Arc::clone(&store))
        .with_context_window(Some(200_000))
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("续链后 Sdk 臂构造成功");
    let _ = chained;

    // window → store 序（builder 全序可换）
    let chained_other_order = EngineFacade::new()
        .with_context_window(None)
        .with_explore_note_store(Arc::clone(&store))
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("换序续链后 Sdk 臂构造成功");
    let _ = chained_other_order;
}

/// 句柄注入后引擎选择回归：带 store 句柄的 facade `runner_for(Sdk)` 仍产出
/// Sdk 引擎（builder 不破坏既有选择面——open_session 失败面与直构四参
/// SdkRunner 同口径）。
#[test]
fn 携store句柄facade的runner_for_sdk仍产出sdk引擎() {
    let (_dir, store) = temp_store("engine-choice");
    let via_facade = EngineFacade::new()
        .with_explore_note_store(Arc::clone(&store))
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("Sdk 臂构造成功（仍选 Sdk 臂）");
    let via_direct = SdkRunner::new(EngineConfig::empty(), None, None, Some(Arc::clone(&store)));

    let facade_error = via_facade
        .open_session(open_continue("ses-with-store"))
        .expect_err("空配置必须 Err");
    let direct_error = via_direct
        .open_session(open_continue("ses-with-store"))
        .expect_err("直构同口径 Err");
    assert_eq!(
        facade_error, direct_error,
        "携句柄门面与直构四参 SdkRunner 失败面一致（引擎选择零漂移）"
    );
}

/// 默认构造零句柄回归：`new()` / `with_resume_transcript` 路径行为不随新
/// 字段变化（缺省 `explore_note_store == None` 的行为面等价于既有三参直构）。
#[test]
fn 默认构造零句柄行为不随新字段变化() {
    // new() 路径：与三参 None 直构行为一致
    let via_new = EngineFacade::new()
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("Sdk 臂构造成功");
    let direct_none = SdkRunner::new(EngineConfig::empty(), None, None, None);
    assert_eq!(
        via_new
            .open_session(open_continue("ses-default-no-handle"))
            .expect_err("必须 Err")
            .to_string(),
        direct_none
            .open_session(open_continue("ses-default-no-handle"))
            .expect_err("直构必须 Err")
            .to_string(),
        "new() 门面（零句柄）与 None 直构失败面一致"
    );

    // with_resume_transcript 路径：不携句柄，行为照旧
    let (loader, calls) = counting_loader(Ok(None));
    let via_loader = EngineFacade::with_resume_transcript(loader)
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Sdk 臂构造成功");
    assert!(
        via_loader
            .open_session(open_continue("ses-loader-no-handle"))
            .is_err(),
        "无句柄续会话照旧显式失败（会话不存在臂）"
    );
    // 句柄缺席不改变装载缝消费时点：失败前 loader 被消费一次（既有时点回归）
    assert_eq!(
        calls.load(Ordering::Relaxed),
        1,
        "装载缝照常消费（新字段不改变既有路径）"
    );
}

/// 空配置启动失败面回归：携 store 句柄的 facade + `EngineConfig::empty()` →
/// `open_session` 仍以 `ConfigMissing`（配置三件套逐项在册）显式失败——新
/// 字段与 builder 不吞改既有失败语义。
#[test]
fn 携store句柄的空配置open仍config_missing显式失败() {
    let (_dir, store) = temp_store("empty-cfg");
    let runner = EngineFacade::new()
        .with_explore_note_store(Arc::clone(&store))
        .with_context_window(None)
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("Sdk 臂构造成功");

    let error = runner
        .open_session(open_continue("ses-empty-cfg-with-store"))
        .expect_err("空配置必须显式失败");
    assert!(
        matches!(error, agent::AgentStartError::ConfigMissing(ref message)
            if message.contains("api_key") && message.contains("base_url") && message.contains("model")),
        "配置三件套校验先于句柄消费，实际: {error:?}"
    );
}

// ---------------------------------------------------------------------------
// with_max_tokens builder 缝（DD14 / AC-8 门面接线半边）：与
// with_context_window 同型并列，`max_tokens` MUST NOT 进 EngineConfig
// ---------------------------------------------------------------------------

#[tokio::test]
async fn with_max_tokens分发等价_与直构runner加同载荷行为一致() {
    // 门面链：new() → with_max_tokens(Some(8192)) → runner_for(Sdk)
    let via_facade = EngineFacade::new()
        .with_max_tokens(Some(8192))
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Sdk 臂构造成功");
    // 直构链：SdkRunner::new(四参签名不动) + with_max_tokens
    let via_direct = SdkRunner::new(complete_cfg(), None, None, None).with_max_tokens(Some(8192));

    // 同一 SessionOpen 下错误面 / 行为面一致（无装载缝续会话的启动校验面）
    assert_eq!(
        via_facade
            .open_session(open_continue("ses-max-tokens"))
            .expect_err("无装载缝续会话必须显式失败")
            .to_string(),
        via_direct
            .open_session(open_continue("ses-max-tokens"))
            .expect_err("直构同口径失败")
            .to_string(),
        "with_max_tokens 门面分发与直构一致（既有「与直构一致」对拍模式延伸）"
    );
    // 载荷不改变非相关行为：New 会话 open 照常成功（拒连端点，组装不触网）
    let session = via_facade
        .open_session(agent::SessionOpen {
            injections: agent::SessionInjections::default(),
            ctx: agent::SessionCtx {
                workspace_root: Path::new(r"C:\ws").to_path_buf(),
                permission_mode: agent::AgentPermissionMode::BypassPermissions,
                model_level: agent::ModelLevel::High,
            },
            session: agent::SessionRef::New,
            session_id: "core-session-1".to_owned(),
            prior_handle: None,
        })
        .expect("完整配置 New 会话 open 应成功");
    drop(session);
}

#[test]
fn max_tokens与context_window两载荷互不覆盖_两序链同构() {
    // 顺序 A：先窗长后上限
    let forward = EngineFacade::new()
        .with_context_window(Some(200_000))
        .with_max_tokens(Some(8192));
    // 顺序 B：先上限后窗长
    let backward = EngineFacade::new()
        .with_max_tokens(Some(8192))
        .with_context_window(Some(200_000));

    for facade in [&forward, &backward] {
        assert_eq!(
            facade.context_window,
            Some(200_000),
            "窗长载荷不被上限 builder 覆盖"
        );
        assert_eq!(
            facade.max_tokens,
            Some(8192),
            "上限载荷不被窗长 builder 覆盖"
        );
    }

    // 两链分发行为一致（带后缀 / 无后缀两组配置分别对拍）
    for (high, low) in [
        ("claude-x[1m]".to_owned(), "claude-y".to_owned()),
        ("gpt-4o".to_owned(), "gpt-4o-mini".to_owned()),
    ] {
        let cfg = EngineConfig {
            model_high: high,
            model_low: low,
            ..complete_cfg()
        };
        let forward_runner = forward
            .runner_for(EngineKind::Sdk, cfg.clone())
            .expect("Sdk 臂构造成功");
        let backward_runner = backward
            .runner_for(EngineKind::Sdk, cfg)
            .expect("Sdk 臂构造成功");
        assert_eq!(
            forward_runner
                .open_session(open_continue("ses-two-payloads"))
                .expect_err("无装载缝续会话必须显式失败")
                .to_string(),
            backward_runner
                .open_session(open_continue("ses-two-payloads"))
                .expect_err("同口径失败")
                .to_string(),
            "两 builder 顺序不改变分发行为"
        );
    }
}

#[test]
fn 既有三条构造路径max_tokens缺省none不落缺省字面() {
    // 三条既有构造路径均不调 with_max_tokens → 载荷恒 None（初始化漏补即刻失败）
    assert_eq!(EngineFacade::new().max_tokens, None, "new() 缺省 None");
    let (loader, _calls) = counting_loader(Ok(None));
    assert_eq!(
        EngineFacade::with_resume_transcript(loader).max_tokens,
        None,
        "with_resume_transcript 缺省 None"
    );
    let (_dir, store) = temp_store("max-tokens-default");
    assert_eq!(
        EngineFacade::new()
            .with_explore_note_store(Arc::clone(&store))
            .max_tokens,
        None,
        "with_explore_note_store 缺省 None"
    );
    // 缺省档分发行为与现状一致（直构三参 None 同口径）
    let facade_runner = EngineFacade::new()
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Sdk 臂构造成功");
    let direct_runner = SdkRunner::new(complete_cfg(), None, None, None);
    assert_eq!(
        facade_runner
            .open_session(open_continue("ses-default-none"))
            .expect_err("无装载缝续会话必须显式失败")
            .to_string(),
        direct_runner
            .open_session(open_continue("ses-default-none"))
            .expect_err("直构同口径失败")
            .to_string(),
        "缺省 None 行为与现状一致"
    );
}

#[test]
fn with_max_tokens载荷三态原样透传且重复调用后者覆盖() {
    // 门面不做下限 / 上限校验（下限单点在命令层，DD6）：三态构造均可达
    for payload in [Some(0), Some(1), Some(u64::MAX), None] {
        let facade = EngineFacade::new().with_max_tokens(payload);
        assert_eq!(
            facade.max_tokens, payload,
            "载荷 {payload:?} 原样透传（门面零校验零夹取）"
        );
        // 可分发（构造可达）
        assert!(
            facade.runner_for(EngineKind::Sdk, complete_cfg()).is_ok(),
            "载荷 {payload:?} 下 Sdk 臂构造成功"
        );
    }

    // 重复调用 builder：后者覆盖前者（顺序语义）
    let overridden = EngineFacade::new()
        .with_max_tokens(Some(4096))
        .with_max_tokens(Some(32768));
    assert_eq!(overridden.max_tokens, Some(32768), "重复调用后者覆盖前者");
}

#[test]
fn runner_for_sdk臂启动校验成因集不因max_tokens载荷变化() {
    // 空配置（protocol 缺省 openai）→ ConfigMissing 三成因逐字，载荷不新增变体
    let runner = EngineFacade::new()
        .with_max_tokens(Some(8192))
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("Sdk 臂构造成功");
    let error = runner
        .open_session(open_continue("ses-max-tokens-validation"))
        .expect_err("空配置必须显式失败");
    let agent::AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    for field in ["api_key", "base_url", "model"] {
        assert!(
            message.contains(field),
            "成因集逐字为既有三档（缺 {field}），实际: {message}"
        );
    }
    assert!(
        !message.contains("max_tokens"),
        "上限载荷不进启动校验成因集，实际: {message}"
    );
}

#[test]
#[allow(clippy::type_complexity)]
fn runner_for结构化返回面锚定_引擎具体类型不出门面() {
    // 返回值仍为 `Result<Box<dyn AgentRunner>, String>`（引擎具体类型不出门面）
    let signature: fn(
        &EngineFacade,
        EngineKind,
        EngineConfig,
    ) -> Result<Box<dyn AgentRunner>, String> = EngineFacade::runner_for;
    let runner =
        signature(&EngineFacade::new(), EngineKind::Sdk, complete_cfg()).expect("Sdk 臂构造成功");
    assert!(
        runner.open_session(open_continue("ses-boxed")).is_err(),
        "Box<dyn AgentRunner> 经 trait 面可驱动"
    );
}

#[test]
fn crate根导出面锚定_后缀解析与下限常量经根可达() {
    // 命令层同一函数 / 同一常量消费的前提：crate 根再导出可达（破坏即编译失败）
    let parse: fn(&str) -> Result<crate::ModelSpec, crate::ModelSpecError> =
        crate::parse_model_spec;
    let spec = parse("claude-sonnet-4-5[1m]").expect("后缀解析经 crate 根可达");
    assert_eq!(spec.name, "claude-sonnet-4-5");
    assert_eq!(spec.length, Some(1_000_000));
    assert!(
        matches!(
            parse("x[2m]"),
            Err(crate::ModelSpecError { ref reason, .. }) if !reason.is_empty()
        ),
        "ModelSpecError 经 crate 根可达且拒收面一致"
    );
    assert_eq!(
        crate::MIN_OUTPUT_TOKENS,
        4_096,
        "保存期下限常量经 crate 根可达（与引擎同一门槛，无第二套字面量）"
    );
}

// ---------------------------------------------------------------------------
// 主仓 root 注入缝（EngineFacade::with_workspace_root）
//
// 门面只做透传：`runner_for` 的 sdk 臂以 `with_workspace_root` 交给
// `SdkRunner`，零额外语义；root 载荷在门面内不可读回，故断言面收敛为构造链
// / 分发等价 / 缺省零变 / Cli 臂零变（主仓口径的行为面由 `protect` 双根判定
// 用例承接）。
// ---------------------------------------------------------------------------

/// 主仓 root 临时目录装置。
fn facade_root(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("facade-write-protection-{tag}-"))
        .tempdir()
        .expect("创建临时目录失败")
}

#[test]
fn with_workspace_root链式构造五序均可达() {
    let dir = facade_root("chain");
    let root = dir.path().to_path_buf();

    // 与既有四 builder 双向续链（builder 全序可换）
    let sequences: Vec<EngineFacade> = vec![
        EngineFacade::new().with_workspace_root(root.clone()),
        EngineFacade::new()
            .with_workspace_root(root.clone())
            .with_context_window(Some(200_000)),
        EngineFacade::new()
            .with_context_window(Some(200_000))
            .with_workspace_root(root.clone()),
        EngineFacade::new()
            .with_workspace_root(root.clone())
            .with_max_tokens(Some(8_192))
            .with_context_window(None),
        EngineFacade::with_resume_transcript(counting_loader(Ok(None)).0)
            .with_workspace_root(root.clone()),
    ];
    for facade in sequences {
        let runner = facade
            .runner_for(EngineKind::Sdk, complete_cfg())
            .expect("注入 root 后 Sdk 臂构造成功");
        // 产物经 trait 面可驱动（无装载缝续会话 → 显式失败不 panic）
        assert!(
            runner
                .open_session(open_continue("ses-root-chain"))
                .is_err(),
            "Sdk 臂产物为可驱动的 AgentRunner"
        );
    }

    let (_store_dir, store) = temp_store("root-chain");
    let with_store = EngineFacade::new()
        .with_explore_note_store(Arc::clone(&store))
        .with_workspace_root(root)
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("store 与 root 两载荷续链后构造成功");
    drop(with_store);
}

#[test]
fn with_workspace_root分发等价_与直构runner同载荷行为一致() {
    let dir = facade_root("equivalent");
    let root = dir.path().to_path_buf();
    let via_facade = EngineFacade::new()
        .with_workspace_root(root.clone())
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Sdk 臂构造成功");
    let via_direct = SdkRunner::new(complete_cfg(), None, None, None).with_workspace_root(root);

    assert_eq!(
        via_facade
            .open_session(open_continue("ses-root-equivalent"))
            .expect_err("无装载缝续会话必须显式失败")
            .to_string(),
        via_direct
            .open_session(open_continue("ses-root-equivalent"))
            .expect_err("直构同口径失败")
            .to_string(),
        "门面只做透传（失败面逐字一致）"
    );
}

#[test]
fn with_workspace_root缺省零变_五构造点均不产出保护关闭语义() {
    let (_loader, _calls) = counting_loader(Ok(None));
    let (_store_dir, store) = temp_store("root-default");

    assert_eq!(EngineFacade::new().workspace_root, None, "new() 缺省 None");
    assert_eq!(
        EngineFacade::with_resume_transcript(counting_loader(Ok(None)).0).workspace_root,
        None,
        "with_resume_transcript 缺省 None"
    );
    assert_eq!(
        EngineFacade::new()
            .with_context_window(Some(1_000))
            .workspace_root,
        None,
        "with_context_window 不引入 root 载荷"
    );
    assert_eq!(
        EngineFacade::new()
            .with_max_tokens(Some(8_192))
            .workspace_root,
        None,
        "with_max_tokens 不引入 root 载荷"
    );
    assert_eq!(
        EngineFacade::new()
            .with_explore_note_store(Arc::clone(&store))
            .workspace_root,
        None,
        "with_explore_note_store 不引入 root 载荷"
    );

    // 缺省档分发行为与直构四参 None 同口径（None = 仅内置规则，非「保护关闭」）
    let facade_runner = EngineFacade::new()
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Sdk 臂构造成功");
    assert!(
        facade_runner
            .open_session(open_continue("ses-root-default"))
            .is_err(),
        "缺省 root 不改变既有失败面"
    );
}

#[test]
fn with_workspace_root边界形态门面不校验() {
    let long_root = std::path::PathBuf::from(format!("{}/中文🚀", "长".repeat(600)));
    for root in [
        std::path::PathBuf::new(),
        std::path::PathBuf::from("D:/__not_exists__/facade-root"),
        long_root,
    ] {
        let runner = EngineFacade::new()
            .with_workspace_root(root.clone())
            .runner_for(EngineKind::Sdk, complete_cfg())
            .unwrap_or_else(|error| panic!("root 形态 {root:?} 不校验（仍 Ok）: {error}"));
        drop(runner);
    }

    let dir = facade_root("emoji");
    let runner = EngineFacade::new()
        .with_workspace_root(dir.path().to_path_buf())
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("含中文与 emoji 路径不校验（仍 Ok）");
    drop(runner);
}

#[test]
fn with_workspace_root不改变cli臂退役拒收面且装载缝零消费() {
    let dir = facade_root("cli-arm");
    let (loader, calls) = counting_loader(Ok(Some(Vec::new())));
    let error = match EngineFacade::with_resume_transcript(loader)
        .with_workspace_root(dir.path().to_path_buf())
        .runner_for(EngineKind::Cli, complete_cfg())
    {
        Err(error) => error,
        Ok(_) => panic!("Cli 臂必须显式 Err"),
    };
    assert_eq!(
        error, CLI_TENANT_RETIRED,
        "root 载荷不进退役臂，拒收文案逐字不变"
    );
    assert_eq!(
        calls.load(Ordering::Relaxed),
        0,
        "Cli 臂拒收于构造面，装载缝零消费"
    );
}

// ---------------------------------------------------------------------------
// web_search 门面载荷（AC-8）：builder 缝、五处构造点缺省 false、三载荷正交
// ---------------------------------------------------------------------------

#[tokio::test]
async fn with_web_search分发等价_与直构runner加同载荷行为一致() {
    for payload in [true, false] {
        // 门面链：new() → with_web_search(payload) → runner_for(Sdk)
        let via_facade = EngineFacade::new()
            .with_web_search(payload)
            .runner_for(EngineKind::Sdk, complete_cfg())
            .expect("Sdk 臂构造成功");
        // 直构链：SdkRunner::new(四参签名不动) + with_web_search
        let via_direct = SdkRunner::new(complete_cfg(), None, None, None).with_web_search(payload);

        assert_eq!(
            via_facade
                .open_session(open_continue("ses-web-search"))
                .expect_err("无装载缝续会话必须显式失败")
                .to_string(),
            via_direct
                .open_session(open_continue("ses-web-search"))
                .expect_err("直构同口径失败")
                .to_string(),
            "web_search={payload} 门面分发与直构一致"
        );

        // 载荷不改变非相关行为：New 会话 open 照常成功（拒连端点，组装不触网）
        drop(
            via_facade
                .open_session(agent::SessionOpen {
                    injections: agent::SessionInjections::default(),
                    ctx: agent::SessionCtx {
                        workspace_root: Path::new(r"C:\ws").to_path_buf(),
                        permission_mode: agent::AgentPermissionMode::BypassPermissions,
                        model_level: agent::ModelLevel::High,
                    },
                    session: agent::SessionRef::New,
                    session_id: "core-session-1".to_owned(),
                    prior_handle: None,
                })
                .expect("完整配置 New 会话 open 应成功"),
        );
    }
}

#[test]
fn 五处构造点缺省false_未装配即显式关() {
    // 五条既有构造路径产出的门面均为「未装配 = 关」（Self{} 补齐的机械判据）
    assert!(!EngineFacade::new().web_search, "new() 缺省 false");

    let (loader, _calls) = counting_loader(Ok(None));
    assert!(
        !EngineFacade::with_resume_transcript(loader).web_search,
        "with_resume_transcript 缺省 false"
    );
    assert!(
        !EngineFacade::new()
            .with_context_window(Some(200_000))
            .web_search,
        "with_context_window 缺省 false"
    );
    assert!(
        !EngineFacade::new().with_max_tokens(Some(8192)).web_search,
        "with_max_tokens 缺省 false"
    );
    let (_dir, store) = temp_store("web-search-default");
    assert!(
        !EngineFacade::new()
            .with_explore_note_store(Arc::clone(&store))
            .web_search,
        "with_explore_note_store 缺省 false"
    );

    // 缺省档分发行为与现状一致（直构四参无开关同口径）
    let facade_runner = EngineFacade::new()
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Sdk 臂构造成功");
    let direct_runner = SdkRunner::new(complete_cfg(), None, None, None);
    assert_eq!(
        facade_runner
            .open_session(open_continue("ses-web-search-default"))
            .expect_err("无装载缝续会话必须显式失败")
            .to_string(),
        direct_runner
            .open_session(open_continue("ses-web-search-default"))
            .expect_err("直构同口径失败")
            .to_string(),
        "缺省关行为与现状一致"
    );
}

#[test]
fn 三载荷互不覆盖_任意顺序链式各载荷保真且同字段后者覆盖() {
    // 六种调用序同构：三载荷各自保真、互不覆盖
    let orders: Vec<EngineFacade> = vec![
        EngineFacade::new()
            .with_context_window(Some(200_000))
            .with_max_tokens(Some(8192))
            .with_web_search(true),
        EngineFacade::new()
            .with_context_window(Some(200_000))
            .with_web_search(true)
            .with_max_tokens(Some(8192)),
        EngineFacade::new()
            .with_max_tokens(Some(8192))
            .with_context_window(Some(200_000))
            .with_web_search(true),
        EngineFacade::new()
            .with_max_tokens(Some(8192))
            .with_web_search(true)
            .with_context_window(Some(200_000)),
        EngineFacade::new()
            .with_web_search(true)
            .with_context_window(Some(200_000))
            .with_max_tokens(Some(8192)),
        EngineFacade::new()
            .with_web_search(true)
            .with_max_tokens(Some(8192))
            .with_context_window(Some(200_000)),
    ];
    for facade in &orders {
        assert_eq!(facade.context_window, Some(200_000), "窗长载荷保真");
        assert_eq!(facade.max_tokens, Some(8192), "上限载荷保真");
        assert!(facade.web_search, "开关载荷保真（不被其他 builder 覆盖）");
    }

    // 同字段重复调用：后者覆盖，无累积
    let toggled = EngineFacade::new()
        .with_web_search(true)
        .with_web_search(false);
    assert!(!toggled.web_search, "后者覆盖前者（true → false）");
    let toggled_back = EngineFacade::new()
        .with_web_search(false)
        .with_web_search(true);
    assert!(toggled_back.web_search, "反向链（false → true）");
}

#[test]
fn 退役cli臂不被开关改写_逐字退役文案且不静默回退sdk臂() {
    // `Box<dyn AgentRunner>` 不实现 Debug（expect_err 不可用）：以 match 摘取
    let error = match EngineFacade::new()
        .with_web_search(true)
        .runner_for(EngineKind::Cli, complete_cfg())
    {
        Err(error) => error,
        Ok(_) => panic!("Cli 臂必须 Err"),
    };

    assert_eq!(
        error, CLI_TENANT_RETIRED,
        "开关不静默回退、不改走 sdk 臂（文案逐字）"
    );
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`EngineFacade` 两条 ask builder 缝（门面 → runner 单一通道）
// ---------------------------------------------------------------------------

/// 空实现 `AskPort`（构造面用具）。
struct NoopAskPort;

impl orchestration::port::AskPort for NoopAskPort {
    fn ask_started(&self, _ask: orchestration::state::AskPayload) {}
    fn ask_resolved(&self) {}
}

/// `with_ask_registry`（正向）：链式构造后 `runner_for` 产出的 `SdkRunner` 持
/// 同一 `Arc`（与直构 `SdkRunner::new(...).with_ask_registry(reg)` 行为等价）。
#[test]
fn with_ask_registry链式构造且分发行为与直构一致() {
    let registry = Arc::new(agent::AskRegistry::default());
    let via_facade = EngineFacade::new()
        .with_ask_registry(Arc::clone(&registry))
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("Sdk 臂构造成功");
    let via_direct = SdkRunner::new(EngineConfig::empty(), None, None, None)
        .with_ask_registry(Arc::clone(&registry));

    // 分发行为与直构一致（open 校验错误面等价——open 校验先于泵铸造）
    assert_eq!(
        via_facade
            .open_session(open_continue("ses-ask-registry"))
            .expect_err("空配置必须 Err"),
        via_direct
            .open_session(open_continue("ses-ask-registry"))
            .expect_err("直构同口径 Err"),
        "with_ask_registry 门面分发与直构一致"
    );

    // 同一张表：门面构造未克隆出新表（外部登记后 answer 命中）
    let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
    assert!(registry.register("core-1", tx), "首登 true");
    assert!(registry.answer("core-1", "门面表应答".to_owned()).is_ok());
    assert_eq!(rx.try_recv().expect("收到"), "门面表应答");
}

/// `with_ask_port` 两形态（正向，参数化 2 形态）：`Some(port)` 与 `None` 均可
/// 构造且 Sdk 臂分发成功。
#[test]
fn with_ask_port两形态均可构造并分发() {
    for (label, port) in [
        (
            "Some",
            Some(Arc::new(NoopAskPort) as Arc<dyn orchestration::port::AskPort>),
        ),
        ("None", None),
    ] {
        let runner = EngineFacade::new()
            .with_ask_port(port)
            .runner_for(EngineKind::Sdk, EngineConfig::empty());
        assert!(runner.is_ok(), "{label} 形态 Sdk 臂分发成功");
    }
}

/// 缺省形态零漂移（异常，回归）：未调两条 builder 的既有 open / 配置校验用例
/// 零改动全绿（字段面扩张不改变既有行为）——本用例只锚「缺省仍可分发」。
#[test]
fn 未调ask两条builder时门面默认形态零漂移() {
    let facade = EngineFacade::new();
    assert!(
        facade
            .runner_for(EngineKind::Sdk, EngineConfig::empty())
            .is_ok(),
        "缺省形态仍可分发（ask 字段扩张不改既有构造）"
    );
}

/// 与既有 builder 并存（边界）：全链后各字段互不覆盖（以行为观测替代字段读取
///——窗口 / 上限 / 注册表 三面各自可辨）。
#[test]
fn ask两条builder与既有六条builder并存互不覆盖() {
    let registry = Arc::new(agent::AskRegistry::default());
    let (loader, calls) = counting_loader(Ok(None));
    let facade = EngineFacade::with_resume_transcript(loader)
        .with_context_window(Some(128_000))
        .with_max_tokens(Some(4_096))
        .with_web_search(true)
        .with_workspace_root(std::path::PathBuf::from("D:/ws"))
        .with_ask_registry(Arc::clone(&registry))
        .with_ask_port(Some(Arc::new(NoopAskPort)));

    let runner = facade
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("全链后 Sdk 臂构造成功");

    // 注册表未被后置 builder 覆盖：外部登记后可应答
    let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
    assert!(registry.register("core-1", tx), "首登 true");
    assert!(registry.answer("core-1", "全链应答".to_owned()).is_ok());
    assert_eq!(rx.try_recv().expect("收到"), "全链应答");

    // 装载缝仍在位（continue 会话经装载缝取史；空配置先 Era 校验失败→零装载）
    let _ = runner
        .open_session(open_continue("ses-ask-chain"))
        .expect_err("空配置必须 Err");
    assert_eq!(
        calls.load(Ordering::Relaxed),
        0,
        "配置校验先于装载（既有顺序不被 ask builder 改变）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`EngineFacade::with_db_stores`（组合根注入缝）
//
// 观测口径：门面字段为 crate 内可见（`lib_test` 是 crate 根子模块），故「字段在
// builder 链里不丢」直断字段位面；`runner_for` 真实构造链（不替身 runner——替身会
// 让该断言失效）；provider 指向不可达端点 `127.0.0.1:9`（不建连、不断言网络结果）。
// ---------------------------------------------------------------------------

/// 双库句柄底座（真库各开一次，`Arc` 共享；`TempDir` 随返回值保活）。
fn db_facade_pair(tag: &str) -> (tempfile::TempDir, Arc<store::Store>, Arc<store::Store>) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("facade-db-stores-{tag}-"))
        .tempdir()
        .expect("创建临时目录失败");
    let global = Arc::new(
        store::Store::open_global(&dir.path().join("global.redb"))
            .unwrap_or_else(|error| panic!("打开全局库失败: {error}")),
    );
    let workspace = Arc::new(
        store::Store::open_workspace(&dir.path().join("ws.redb"))
            .unwrap_or_else(|error| panic!("打开 workspace 库失败: {error}")),
    );
    (dir, global, workspace)
}

/// 正向（AC-10）：`with_db_stores(g, w).runner_for(Sdk, cfg)` → `Ok`；`Cli` 臂仍
/// 以退役文案显式拒绝（既有语义零改动）。
#[test]
fn with_db_stores两引擎臂语义() {
    let (_sdk_dir, global, workspace) = db_facade_pair("arms");
    let facade = EngineFacade::new().with_db_stores(global, workspace);
    facade
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("注入双库后 Sdk 臂构造成功");

    let (_cli_dir, cli_global, cli_workspace) = db_facade_pair("cli");
    match EngineFacade::new()
        .with_db_stores(cli_global, cli_workspace)
        .runner_for(EngineKind::Cli, EngineConfig::empty())
    {
        Err(error) => assert_eq!(error, CLI_TENANT_RETIRED, "Cli 臂退役文案零改动"),
        Ok(_) => panic!("Cli 臂应显式拒绝"),
    }
}

/// 正向（AC-10）：与其它 builder 任意序链式组合 → 每个位面保持设定值
///（`..self` 形态不误清位），`runner_for` 仍 `Ok`。
#[test]
fn with_db_stores与其它builder任意序不丢位() {
    let (_db_dir, global, workspace) = db_facade_pair("chain");
    let (_explore_dir, explore_store) = temp_store("db-chain-explore");
    let forward = EngineFacade::new()
        .with_db_stores(Arc::clone(&global), Arc::clone(&workspace))
        .with_context_window(Some(200_000))
        .with_max_tokens(Some(16_384))
        .with_web_search(true)
        .with_explore_note_store(Arc::clone(&explore_store))
        .with_workspace_root(std::path::PathBuf::from("D:/主仓"));
    let backward = EngineFacade::new()
        .with_workspace_root(std::path::PathBuf::from("D:/主仓"))
        .with_explore_note_store(Arc::clone(&explore_store))
        .with_web_search(true)
        .with_max_tokens(Some(16_384))
        .with_context_window(Some(200_000))
        .with_db_stores(Arc::clone(&global), Arc::clone(&workspace));

    for facade in [&forward, &backward] {
        assert_eq!(facade.context_window, Some(200_000), "窗长位面保持");
        assert_eq!(facade.max_tokens, Some(16_384), "输出上限位面保持");
        assert!(facade.web_search, "web_search 位面保持");
        assert!(
            facade.explore_note_store.is_some(),
            "explore store 位面保持"
        );
        assert_eq!(
            facade.workspace_root.as_deref(),
            Some(std::path::Path::new("D:/主仓")),
            "主仓 root 位面保持"
        );
        let db_global = facade.db_global.as_ref().expect("全局库句柄在场");
        let db_workspace = facade.db_workspace.as_ref().expect("workspace 库句柄在场");
        assert!(
            Arc::ptr_eq(db_global, &global) && Arc::ptr_eq(db_workspace, &workspace),
            "双库句柄即注入实例（零二次 open）"
        );
        facade
            .runner_for(EngineKind::Sdk, complete_cfg())
            .expect("换序链后 Sdk 臂仍构造成功");
    }
}

/// 边界（AC-10）：不调用该 builder（两字段 `None`）→ `runner_for` 仍 `Ok`
///（未注入 = 上下文缺席，非错误）；`Default::default()` 与 `new()` 等价。
#[test]
fn with_db_stores缺省与default等价() {
    let fresh = EngineFacade::new();
    assert!(
        fresh.db_global.is_none() && fresh.db_workspace.is_none(),
        "new() 缺省 None"
    );
    fresh
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("未注入双库 → Sdk 臂仍构造成功");

    let defaulted = EngineFacade::default();
    assert_eq!(
        (
            defaulted.context_window,
            defaulted.max_tokens,
            defaulted.web_search,
        ),
        (fresh.context_window, fresh.max_tokens, fresh.web_search),
        "Default 与 new 等价"
    );
    assert!(
        defaulted.db_global.is_none() && defaulted.db_workspace.is_none(),
        "Default 的双库字段亦 None"
    );
    defaulted
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Default 门面 Sdk 臂构造成功");
}

/// 边界（AC-10）：二次调用后者覆盖前者（不 panic、`runner_for` 成功）。
#[test]
fn with_db_stores重复调用后者覆盖() {
    let (_dir_a, global_a, workspace_a) = db_facade_pair("override-a");
    let (_dir_b, global_b, workspace_b) = db_facade_pair("override-b");
    let facade = EngineFacade::new()
        .with_db_stores(Arc::clone(&global_a), Arc::clone(&workspace_a))
        .with_db_stores(Arc::clone(&global_b), Arc::clone(&workspace_b));
    assert!(
        Arc::ptr_eq(facade.db_global.as_ref().expect("句柄在场"), &global_b),
        "后者覆盖前者（全局库）"
    );
    assert!(
        Arc::ptr_eq(
            facade.db_workspace.as_ref().expect("句柄在场"),
            &workspace_b
        ),
        "后者覆盖前者（workspace 库）"
    );
    facade
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("覆盖后 Sdk 臂构造成功");
}

// ---------------------------------------------------------------------------
// efforts 门面载荷（AC-6 门面半边）：builder 缝、缺省两档空、与三项既有旁路
// 载荷并存互不覆盖、分发等价、Cli 臂退役面零变。
// ---------------------------------------------------------------------------

/// 两档 effort 载荷 fixture。
fn effort_tiers(high: &str, low: &str) -> store::AgentEffortTiers {
    store::AgentEffortTiers {
        high: high.to_owned(),
        low: low.to_owned(),
    }
}

/// New 会话 open 底座（成功面断言用）。
fn open_new() -> agent::SessionOpen {
    agent::SessionOpen {
        injections: agent::SessionInjections::default(),
        ctx: agent::SessionCtx {
            workspace_root: Path::new("C:/ws").to_path_buf(),
            permission_mode: agent::AgentPermissionMode::BypassPermissions,
            model_level: agent::ModelLevel::High,
        },
        session: agent::SessionRef::New,
        session_id: "core-session-1".to_owned(),
        prior_handle: None,
    }
}

#[test]
fn with_efforts载荷两档逐字段透传且分发可构造() {
    let facade = EngineFacade::new().with_efforts(effort_tiers("max", "low"));

    assert_eq!(
        facade.efforts,
        effort_tiers("max", "low"),
        "门面存 provider 原值对（未 shaping）"
    );
    assert!(
        facade.runner_for(EngineKind::Sdk, complete_cfg()).is_ok(),
        "载荷下 Sdk 臂构造成功"
    );
}

#[test]
fn 未装配efforts各构造路径缺省两档空串() {
    assert_eq!(
        EngineFacade::new().efforts,
        store::AgentEffortTiers::default(),
        "new() 缺省两档空串"
    );

    let (loader, _calls) = counting_loader(Ok(None));
    assert_eq!(
        EngineFacade::with_resume_transcript(loader).efforts,
        store::AgentEffortTiers::default(),
        "with_resume_transcript 缺省两档空串"
    );
    assert_eq!(
        EngineFacade::new()
            .with_context_window(Some(200_000))
            .efforts,
        store::AgentEffortTiers::default(),
        "with_context_window 不清写 efforts"
    );
    assert_eq!(
        EngineFacade::new().with_max_tokens(Some(8192)).efforts,
        store::AgentEffortTiers::default(),
        "with_max_tokens 不清写 efforts"
    );
    let (_dir, store) = temp_store("efforts-default");
    assert_eq!(
        EngineFacade::new()
            .with_explore_note_store(Arc::clone(&store))
            .efforts,
        store::AgentEffortTiers::default(),
        "with_explore_note_store 缺省两档空串"
    );
}

#[test]
fn 四载荷两种次序链式互不覆盖() {
    let orders = [
        EngineFacade::new()
            .with_context_window(Some(200_000))
            .with_max_tokens(Some(8192))
            .with_web_search(true)
            .with_efforts(effort_tiers("max", "low")),
        EngineFacade::new()
            .with_efforts(effort_tiers("max", "low"))
            .with_web_search(true)
            .with_max_tokens(Some(8192))
            .with_context_window(Some(200_000)),
    ];

    for facade in &orders {
        assert_eq!(facade.context_window, Some(200_000), "窗长载荷保真");
        assert_eq!(facade.max_tokens, Some(8192), "上限载荷保真");
        assert!(facade.web_search, "开关载荷保真");
        assert_eq!(
            facade.efforts,
            effort_tiers("max", "low"),
            "efforts 载荷不被其他三项覆盖"
        );
    }

    // 同字段重复调用：后者覆盖，无累积
    let overridden = EngineFacade::new()
        .with_efforts(effort_tiers("max", "low"))
        .with_efforts(effort_tiers("", ""));
    assert_eq!(
        overridden.efforts,
        store::AgentEffortTiers::default(),
        "重复调用后者覆盖前者"
    );
}

#[tokio::test]
async fn with_efforts分发等价_与直构runner加同载荷行为一致() {
    let payload = effort_tiers("max", "low");

    // 门面链：new() → with_efforts → runner_for(Sdk)
    let via_facade = EngineFacade::new()
        .with_efforts(payload.clone())
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Sdk 臂构造成功");
    // 直构链：SdkRunner::new(四参签名不动) + with_efforts
    let via_direct = SdkRunner::new(complete_cfg(), None, None, None).with_efforts(payload);

    assert_eq!(
        via_facade
            .open_session(open_continue("ses-effort"))
            .expect_err("无装载缝续会话必须显式失败")
            .to_string(),
        via_direct
            .open_session(open_continue("ses-effort"))
            .expect_err("直构同口径失败")
            .to_string(),
        "门面分发与直构一致（门面零协议分支、零改写）"
    );

    // 载荷不改变开面：New 会话 open 照常成功
    drop(
        via_facade
            .open_session(open_new())
            .expect("完整配置 New 会话 open 应成功"),
    );
}

#[tokio::test]
async fn 两协议乘非空efforts门面分发均成功且零门控() {
    for protocol in [Protocol::Openai, Protocol::Anthropic] {
        let facade = EngineFacade::new().with_efforts(effort_tiers("max", "low"));
        let config = EngineConfig {
            protocol,
            ..complete_cfg()
        };

        let runner = facade
            .runner_for(EngineKind::Sdk, config)
            .unwrap_or_else(|error| panic!("{protocol:?} 臂构造应成功: {error}"));
        drop(
            runner
                .open_session(open_new())
                .expect("完整配置 New 会话 open 应成功"),
        );
    }
}

#[tokio::test]
async fn 两档皆空为合法态_new会话open不触发config_missing() {
    let runner = EngineFacade::new()
        .with_efforts(store::AgentEffortTiers::default())
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Sdk 臂构造成功");

    assert!(
        runner.open_session(open_new()).is_ok(),
        "effort 空是合法态：不参与配置齐备校验、不触发 ConfigMissing"
    );
}

#[test]
fn 退役cli臂不被efforts载荷改写_逐字退役文案且不静默回退sdk臂() {
    let error = EngineFacade::new()
        .with_efforts(effort_tiers("max", "low"))
        .runner_for(EngineKind::Cli, complete_cfg())
        .err()
        .expect("Cli 臂必须显式拒绝");

    assert_eq!(
        error, CLI_TENANT_RETIRED,
        "新载荷不改变退役面（逐字文案），实际: {error}"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`write_atomic` 的 crate 根门面（唯一落盘实现经门面可达）
// ---------------------------------------------------------------------------

/// 正向（签名锚）：`agent_runtime::write_atomic` 经 crate 根可达，签名与壳层委托面
/// 逐字一致（改签名即编译失败）；调用即真实落盘（原子写单点经门面可用）。
#[test]
fn write_atomic经门面可达() {
    let function: fn(&std::path::Path, &str) -> Result<(), String> = crate::write_atomic;
    let dir = tempfile::Builder::new()
        .prefix("lib-facade-atomic-")
        .tempdir()
        .expect("创建临时目录失败");
    let target = dir.path().join("gate.toml");
    function(&target, "content\n").expect("经门面写入应成功");
    assert_eq!(
        std::fs::read_to_string(&target).expect("读目标失败"),
        "content\n",
        "门面调用即真实落盘（同一实现）"
    );
}

/// 异常（源码锚）：`pub mod sdk` 零命中（`sdk` 模块本身仍私有）；门面导出
/// `pub use sdk::atomic::write_atomic;` 恰一处。
#[test]
fn sdk模块保持私有() {
    let source = include_str!("lib.rs");
    assert!(!source.contains("pub mod sdk"), "sdk 模块保持私有");
    assert_eq!(
        source.matches("pub use sdk::atomic::write_atomic;").count(),
        1,
        "门面导出行恰一处"
    );
    assert_eq!(
        source.matches("mod atomic").count(),
        0,
        "crate 根不复述子模块声明（登记单点在 sdk/mod.rs）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：生成物写盘端口的门面 builder 缝（`EngineFacade::with_artifact_writer`，
// 注入链第 2 跳；与 `with_ask_port` 同型）
// ---------------------------------------------------------------------------

/// 桩写盘端口：零字段计数形态（门面只做透传，替身不触盘、不重复任何渲染 / 比对 / 写盘）。
#[derive(Default)]
struct CountingArtifactWriter {
    calls: AtomicUsize,
}

impl archi::ArtifactWriter for CountingArtifactWriter {
    fn write(
        &self,
        root: &Path,
        files: &[archi::GeneratedFile],
    ) -> Result<archi::ArchiApiWriteOutcome, String> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(archi::ArchiApiWriteOutcome {
            written: files
                .iter()
                .map(|file| archi::display(root, &file.path))
                .collect(),
            unchanged: Vec::new(),
        })
    }
}

/// 正向：`.with_artifact_writer(Some(替身))` 后 `runner_for(Sdk, cfg)` 仍产出 SDK 引擎，
/// 且失败面与「直构 `SdkRunner` 加同载荷」一致（沿 `with_ask_port` / `with_max_tokens` 的
/// 等价性先例）。
#[test]
fn with_artifact_writer链式构造且分发行为与直构一致() {
    let writer = Arc::new(CountingArtifactWriter::default());
    let via_facade = EngineFacade::new()
        .with_artifact_writer(Some(writer.clone() as Arc<dyn archi::ArtifactWriter>))
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Sdk 臂构造成功（新载荷不塌 runner_for）");
    let via_direct = SdkRunner::new(complete_cfg(), None, None, None)
        .with_artifact_writer(Some(writer.clone() as Arc<dyn archi::ArtifactWriter>));

    let facade_error = via_facade
        .open_session(open_continue("ses-artifact-writer"))
        .expect_err("无装载缝续会话必须显式失败");
    let direct_error = via_direct
        .open_session(open_continue("ses-artifact-writer"))
        .expect_err("直构同口径失败");
    assert_eq!(
        facade_error, direct_error,
        "携该载荷的门面与直构 SdkRunner 失败面一致（引擎选择零漂移）"
    );
    assert_eq!(
        writer.calls.load(Ordering::Relaxed),
        0,
        "构造与 open 不触发写盘（端口只在 archi_contract 执行臂被调用）"
    );
}

/// 边界：`Some` / `None` 两形态均可构造；与 `with_context_window` / `with_ask_port` /
/// `with_workspace_root` / `with_efforts` 双向续链（两种顺序）均可达且两载荷互不覆盖。
#[test]
fn with_artifact_writer两形态与四项builder双向续链() {
    let writer = Arc::new(CountingArtifactWriter::default());
    let dir = tempfile::Builder::new()
        .prefix("facade-artifact-writer-")
        .tempdir()
        .expect("创建临时目录失败");

    for (label, payload) in [
        (
            "Some",
            Some(writer.clone() as Arc<dyn archi::ArtifactWriter>),
        ),
        ("None", None),
    ] {
        let chain = EngineFacade::new()
            .with_artifact_writer(payload.clone())
            .with_context_window(Some(200_000))
            .with_max_tokens(Some(8_192))
            .with_ask_port(Some(Arc::new(NoopAskPort)))
            .with_workspace_root(dir.path().to_path_buf())
            .with_efforts(store::AgentEffortTiers::default());
        assert!(
            chain.runner_for(EngineKind::Sdk, complete_cfg()).is_ok(),
            "{label}：末位续链后 Sdk 臂构造成功"
        );

        // 换序：同一载荷置首（builder 全序可换，两载荷互不覆盖）
        let reversed = EngineFacade::new()
            .with_context_window(Some(1_000_000))
            .with_ask_port(None)
            .with_workspace_root(dir.path().to_path_buf())
            .with_efforts(store::AgentEffortTiers::default())
            .with_max_tokens(None)
            .with_artifact_writer(payload);
        assert!(
            reversed.runner_for(EngineKind::Sdk, complete_cfg()).is_ok(),
            "{label}：置首续链后 Sdk 臂构造成功"
        );
    }
}

/// 异常：重复调用该 builder ⇒ 后者覆盖（载荷原样透传、零 panic、零合并语义）；空配置 +
/// 该载荷仍以 `config_missing` 显式失败（新字段不得把启动校验变成通过）。
#[test]
fn with_artifact_writer重复调用后者覆盖且不改启动校验() {
    let first = Arc::new(CountingArtifactWriter::default());
    let second = Arc::new(CountingArtifactWriter::default());
    let overridden = EngineFacade::new()
        .with_artifact_writer(Some(first as Arc<dyn archi::ArtifactWriter>))
        .with_artifact_writer(Some(second as Arc<dyn archi::ArtifactWriter>));
    assert!(
        overridden
            .runner_for(EngineKind::Sdk, complete_cfg())
            .is_ok(),
        "重复调用零 panic（后者覆盖）"
    );
    assert!(
        EngineFacade::new()
            .with_artifact_writer(None)
            .with_artifact_writer(None)
            .runner_for(EngineKind::Sdk, complete_cfg())
            .is_ok(),
        "两次 None 亦可达"
    );

    let runner = EngineFacade::new()
        .with_artifact_writer(Some(
            Arc::new(CountingArtifactWriter::default()) as Arc<dyn archi::ArtifactWriter>
        ))
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("Sdk 臂构造成功");
    let error = runner
        .open_session(open_continue("ses-artifact-writer-empty"))
        .expect_err("空配置必须显式失败");
    let agent::AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    for field in ["api_key", "base_url", "model"] {
        assert!(
            message.contains(field),
            "成因集逐字为既有三档（缺 {field}），实际: {message}"
        );
    }
    assert!(
        !message.contains("artifact_writer"),
        "端口载荷不进启动校验成因集，实际: {message}"
    );
}

/// 回归：`EngineFacade::new()` 与 `with_resume_transcript(…)` 的该载荷缺省 `None`，行为与
/// 落地前一致；既有 builder 链全部编译通过且字段原样带出（`self.artifact_writer` 透传）。
#[test]
fn 既有构造路径artifact_writer缺省none() {
    let (loader, _calls) = counting_loader(Ok(None));

    let via_new = EngineFacade::new()
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("Sdk 臂构造成功（缺省载荷不塌分发）");
    let via_loader = EngineFacade::with_resume_transcript(loader)
        .runner_for(EngineKind::Sdk, complete_cfg())
        .expect("Sdk 臂构造成功（缺省载荷不塌分发）");
    drop(via_loader);

    let direct_none = SdkRunner::new(EngineConfig::empty(), None, None, None);
    assert_eq!(
        via_new
            .open_session(open_continue("ses-default-artifact-writer"))
            .expect_err("必须 Err")
            .to_string(),
        direct_none
            .open_session(open_continue("ses-default-artifact-writer"))
            .expect_err("直构必须 Err")
            .to_string(),
        "缺省 None 语义 = 未注入（与直构三参 None 同口径）"
    );

    // 源码锚：十处穷尽 `Self { … }` 字面量皆带该字段（漏补即编译失败），且
    // `runner_for` 的 sdk 臂只经 `.with_artifact_writer` 一处下沉
    let source = include_str!("lib.rs");
    assert_eq!(
        source.matches("artifact_writer: None,").count(),
        2,
        "两处构造路径显式置 None（`new` / `with_resume_transcript`）"
    );
    assert_eq!(
        source
            .matches("artifact_writer: self.artifact_writer,")
            .count(),
        4,
        "四处穷尽 `Self {{ … }}` 字面量原样带出该字段（零合并 / 零重建）"
    );
    assert_eq!(
        source
            .matches(".with_artifact_writer(self.artifact_writer.clone())")
            .count(),
        1,
        "`runner_for` 的 sdk 臂恰一处下沉（第二份构造即违约）"
    );
}

/// 回归异常：`Cli` 臂仍以逐字退役文案显式拒绝，且装载缝调用计数恒零（新字段不改变
/// `runner_for` 的两值穷举与拒收正文）。
#[test]
fn cli臂退役文案不因artifact_writer载荷改写() {
    let writer = Arc::new(CountingArtifactWriter::default());
    let (loader, calls) = counting_loader(Ok(None));
    let facade = EngineFacade::with_resume_transcript(loader)
        .with_artifact_writer(Some(writer.clone() as Arc<dyn archi::ArtifactWriter>));

    let error = facade
        .runner_for(EngineKind::Cli, complete_cfg())
        .err()
        .expect("Cli 臂必须显式拒绝");
    assert_eq!(error, CLI_TENANT_RETIRED, "逐字退役文案不变");
    assert!(
        !error.contains("artifact_writer"),
        "拒收正文不掺新字段：{error}"
    );
    assert_eq!(
        calls.load(Ordering::Relaxed),
        0,
        "Cli 臂不消费装载缝（零半成品构造）"
    );
    assert_eq!(writer.calls.load(Ordering::Relaxed), 0, "Cli 臂零写盘");
}

// ---------------------------------------------------------------------------
// 本变更：`tool_surface` 的 crate 根再导出（`design.md` 公共 API 表 + 修改文件表）
// ---------------------------------------------------------------------------

/// 正向：`crate::tool_surface` 可命名且与 `crate::compose::tool_surface` 为同一
/// 函数（签名锚定 + `pub use` 行恰一处 + 既有根导出零丢失）。
#[test]
#[allow(clippy::type_complexity)]
fn tool_surface经crate根再导出且与compose模块同址() {
    let via_root: fn(
        &agent::SessionProvenance,
        &str,
    ) -> Result<Vec<agent::SessionToolInfo>, String> = crate::tool_surface;
    let via_compose: fn(
        &agent::SessionProvenance,
        &str,
    ) -> Result<Vec<agent::SessionToolInfo>, String> = crate::compose::tool_surface;
    assert!(
        std::ptr::fn_addr_eq(via_root, via_compose),
        "根路径与 compose 模块路径为同一函数（零包装 / 零第二份实现）"
    );

    // 再导出源行（`design.md` 修改文件表 `lib.rs`）：沿 `compose_turn` 同址一行
    let source = include_str!("lib.rs");
    assert_eq!(
        source
            .matches("pub use compose::{compose_turn, tool_surface, ComposedTurn};")
            .count(),
        1,
        "`pub use compose::{{compose_turn, tool_surface, ComposedTurn}};` 恰一行"
    );

    // 既有根导出仍可达（同一行内的 compose_turn / ComposedTurn 与别行的既有门面）
    let compose_signature: fn(
        &store::WorkspaceStores,
        Arc<agent::StopRegistry>,
        Arc<agent::SessionStreamRegistry>,
        Arc<agent::AskRegistry>,
        Arc<agent::SteerRegistry>,
        Arc<store::Store>,
        Option<i64>,
        &std::path::Path,
        Option<Arc<dyn orchestration::port::AskPort>>,
        Option<Arc<dyn archi::ArtifactWriter>>,
        &str,
    ) -> Result<ComposedTurn, String> = compose_turn;
    let query_signature: fn(Arc<store::Store>) -> Arc<dyn agent::SessionQuery> = session_query;
    let _ = compose_signature;
    let _ = query_signature;
    let _ = EngineFacade::new();
}

// ---------------------------------------------------------------------------
// 本变更（AC-6）：crate 根出口面零随动 · `check_problems` 仍 `pub(crate)`
// ---------------------------------------------------------------------------

/// 回归（AC-6）：`check_problems` 仍为 `pub(crate)`（非 crate 根导出）；`lib.rs` 既有
/// 根导出逐项可达；`mount.rs` 的 `archi_check` 工具描述零字段面增补（DD9：不补
/// suppressed 五键描述）。
#[test]
fn check_problems仍crate内且根出口零随动() {
    let lib = include_str!("lib.rs");
    assert!(
        !lib.contains("check_problems"),
        "`check_problems` 不经 crate 根导出（保持 crate 内投影点）"
    );
    let view = include_str!("sdk/archi_drift_view.rs");
    assert_eq!(
        view.matches("pub(crate) fn check_problems(").count(),
        1,
        "`check_problems` 投影单点恰一处且可见性零改动"
    );

    // 既有根导出逐项可达（签名锚定，零调用）
    let _: fn(&str) -> Result<crate::ModelSpec, crate::ModelSpecError> = crate::parse_model_spec;
    let _ = EngineKind::Sdk;
    let facade: EngineFacade = EngineFacade::new();
    let _ = facade;
    let loader: Option<ResumeTranscript> = None;
    let _ = loader;
    let _: Option<ComposedTurn> = None;
    let _ = EngineConfig::empty();

    // `mount.rs` 的 `archi_check` 描述零新增字段面（DD9）
    let mount = include_str!("sdk/mount.rs");
    let start = mount
        .find("fn archi_check_definition() -> ToolDefinition {")
        .expect("archi_check 定义在案");
    let tail = &mount[start..];
    let end = tail.find("parameters:").unwrap_or(tail.len());
    let description = &tail[..end];
    for needle in ["suppressed", "occurrences", "message"] {
        assert!(description.contains(needle), "既有描述措辞仍在：{needle}");
    }
    for banned in ["via", "pathRules", "exemptVia", "archi-ignore-next-line"] {
        assert!(
            !description.contains(banned),
            "`archi_check` 描述零新字段 / 零退役措辞：{banned}"
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更（AC-10）：crate 根导出面零随动 · `tools.rs` 公开面仅增两 `pub(crate)` 常量
// ---------------------------------------------------------------------------

/// 回归（AC-10）：`sdk/tools.rs` 的公开面（`pub fn` / `pub async fn` / `pub struct` /
/// `pub enum`）零新增——本变更只增两处 `pub(crate) const` 扫描闸常量与纯私有辅助；
/// `execute` / `input_path` / `cap_result` 三处既有签名逐字不变；`lib.rs` 的根导出与
/// `mod` 声明零新增；`sdk/mod.rs` 测试挂载面零改动（增测随既有 `tools_test`）。
#[test]
fn 根导出面零随动且tools公开面仅增两扫描闸常量() {
    let tools = include_str!("sdk/tools.rs");

    // 公开面（列 0 顶层项；`impl` 内方法缩进，不在采集面）
    let public_items: Vec<&str> = tools
        .lines()
        .filter(|line| {
            line.starts_with("pub fn ")
                || line.starts_with("pub async fn ")
                || line.starts_with("pub struct ")
                || line.starts_with("pub enum ")
                || line.starts_with("pub trait ")
                || line.starts_with("pub mod ")
                || line.starts_with("pub type ")
        })
        .collect();
    assert_eq!(
        public_items,
        vec![
            "pub fn input_path<'a>(name: &str, input: &'a Value) -> Option<&'a str> {",
            "pub async fn execute(root: &Path, name: &str, input: &Value) -> Result<String, String> {",
        ],
        "tools.rs 公开面逐字不变（零新增导出、签名锚定）：{public_items:?}"
    );

    let crate_items: Vec<&str> = tools
        .lines()
        .filter(|line| {
            line.starts_with("pub(crate) const ")
                || line.starts_with("pub(crate) fn ")
                || line.starts_with("pub(crate) use ")
                || line.starts_with("pub(crate) struct ")
                || line.starts_with("pub(crate) enum ")
        })
        .collect();
    assert_eq!(
        crate_items,
        vec![
            "pub(crate) use crate::sdk::mount::{",
            "pub(crate) const MAX_GREP_SCAN_FILES: usize = 10000;",
            "pub(crate) const MAX_GREP_SCAN_BYTES: u64 = 50 * 1024 * 1024;",
            "pub(crate) const MAX_RESULT_BYTES: usize = 50_000;",
            "pub(crate) fn cap_result(text: String) -> String {",
        ],
        "crate 内面 = 既有三项 + 两扫描闸常量（新增恰两处）：{crate_items:?}"
    );

    // 既有签名可达：`cap_result` 函数指针类型锚、`input_path` 取值面不随动
    let _: fn(String) -> String = crate::sdk::tools::cap_result;
    let probe = serde_json::json!({ "path": "a.txt" });
    assert_eq!(
        crate::sdk::tools::input_path("grep", &probe),
        Some("a.txt"),
        "input_path 取值面不变"
    );

    let lib = include_str!("lib.rs");
    let exports: Vec<&str> = lib
        .lines()
        .filter(|line| {
            line.starts_with("pub use ")
                || line.starts_with("pub enum ")
                || line.starts_with("pub type ")
                || line.starts_with("pub struct ")
                || line.starts_with("pub fn ")
        })
        .collect();
    assert_eq!(
        exports,
        vec![
            "pub use compose::{compose_turn, tool_surface, ComposedTurn};",
            "pub use model_catalog::{catalog, CatalogModel, CatalogProtocol, ModelCatalog};",
            "pub use sdk::atomic::write_atomic;",
            "pub use sdk::config::EngineConfig;",
            "pub use sdk::log::{append_engine_log, init_engine_log, install_engine_panic_hook};",
            "pub use sdk::model_spec::{parse_model_spec, ModelSpec, ModelSpecError};",
            "pub use sdk::runner::MIN_OUTPUT_TOKENS;",
            "pub use store_port::session_query;",
            "pub use worker::KernelWorkerPort;",
            "pub enum EngineKind {",
            "pub type ResumeTranscript =",
            "pub struct EngineFacade {",
        ],
        "crate 根导出面零新增：{exports:?}"
    );

    let modules: Vec<&str> = lib
        .lines()
        .filter(|line| {
            line.starts_with("mod ")
                || line.starts_with("pub mod ")
                || line.starts_with("pub(crate) mod ")
        })
        .collect();
    assert_eq!(
        modules,
        vec![
            "mod archi_knowledge;",
            "mod compose;",
            "mod config_knowledge;",
            "mod model_catalog;",
            "mod sdk;",
            "mod store_port;",
            "mod worker;",
            "mod lib_test;",
            "mod model_catalog_test;",
            "mod archi_knowledge_test;",
            "mod config_knowledge_test;",
            "pub(crate) mod ask_scripted_provider;",
        ],
        "lib.rs 未新增 mod 声明：{modules:?}"
    );

    let sdk_mod = include_str!("sdk/mod.rs");
    let test_mounts: Vec<&str> = sdk_mod
        .lines()
        .filter(|line| line.starts_with("mod ") && line.ends_with("_test;"))
        .collect();
    assert_eq!(
        test_mounts,
        vec![
            "mod archi_drift_view_test;",
            "mod archi_tool_test;",
            "mod atomic_test;",
            "mod bash_test;",
            "mod blocks_test;",
            "mod compact_test;",
            "mod config_propose_test;",
            "mod config_test;",
            "mod context_test;",
            "mod db_tool_test;",
            "mod effort_test;",
            "mod explore_note_test;",
            "mod log_test;",
            "mod loop_test;",
            "mod model_spec_test;",
            "mod mount_test;",
            "mod normalize_test;",
            "mod policy_test;",
            "mod preamble_test;",
            "mod preclose_test;",
            "mod reasoning_test;",
            "mod resume_test;",
            "mod runner_test;",
            "mod sandbox_test;",
            "mod tools_test;",
            "mod web_search_test;",
        ],
        "sdk/mod.rs 测试挂载面零改动（本批增测随既有 tools_test）：{test_mounts:?}"
    );
}
