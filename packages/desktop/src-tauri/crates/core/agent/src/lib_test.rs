use std::sync::Arc;

use crate::ask::AskRegistry;
use crate::event::{AgentBlock, AgentDelta, AgentEvent, AgentEventKind, AgentMessageRole};
// 新块词汇的 crate 根再导出面（`AgentBlock::WebSearch` / `Text.citations` 的
// 类型依赖；`crate::AgentCitation` / `crate::WebSearchSource` 任一漏导出即编译
// 失败——机械补位，不新增断言语义）
use crate::kernel::{KernelOutput, RunningTurn, SessionKernel, StopRegistry, TurnRequest};
use crate::port::{SessionQuery, SessionSink, TurnOutcome};
use crate::runner::{
    AgentPermissionMode, AgentRunStatus, AgentRunner, AgentSession, AgentStartError, AskMode,
    FinishSpec, ModelLevel, RunHandle, SessionCtx, SessionInjections, SessionOpen, SessionRef,
    TurnQuestion,
};
use crate::session::{
    new_session_id, NewSessionRow, SessionPage, SessionPreambleInfo, SessionProvenance, SessionRow,
    SessionStats, SessionSummary, SessionToolInfo, TurnSummary,
};
use crate::state::{AgentRunState, RunStateMachine};
use crate::steer::SteerRegistry;
use crate::stream::{
    SessionStreamItem, SessionStreamRecvError, SessionStreamRegistry, SessionStreamSubscription,
};
use crate::{AgentCitation, WebSearchSource};

/// crate 根 use 可达性锚定：上列导入任一破坏即编译失败。构造形态断言确保
/// 导入非仅「被 use」而确可用。
#[test]
fn crate根导出面锚定_引用与搜索来源类型可达且可构造() {
    let citation = AgentCitation {
        url: Some("https://a/1".to_owned()),
        title: Some("标题".to_owned()),
        cited_text: Some("片段".to_owned()),
        raw: serde_json::json!({ "url": "https://a/1" }),
    };
    assert_eq!(citation.url.as_deref(), Some("https://a/1"));

    let source = WebSearchSource {
        url: "https://a/1".to_owned(),
        title: None,
        page_age: None,
    };
    assert_eq!(source.url, "https://a/1");

    // 两类型经块变体可用（`Text.citations` / `WebSearch.results` 的真实承载位）
    let block = AgentBlock::Text {
        text: "正文".to_owned(),
        citations: Some(vec![citation]),
    };
    assert!(matches!(
        block,
        AgentBlock::Text {
            citations: Some(_),
            ..
        }
    ));
    let block = AgentBlock::WebSearch {
        id: "srvtoolu_1".to_owned(),
        query: "q".to_owned(),
        results: vec![source],
        error: None,
        raw_use: None,
        raw_result: None,
    };
    assert!(matches!(block, AgentBlock::WebSearch { .. }));
}
#[test]
fn crate根导出面锚定_session_port_kernel新模块类型可达() {
    // session 域契约类型构造形态
    let provenance = SessionProvenance {
        source: "debug".to_owned(),
        source_ref: None,
    };
    let row = SessionRow {
        id: new_session_id(),
        remote_session_id: None,
        config_snapshot: serde_json::json!({}),
        provenance: provenance.clone(),
        created_at: 0,
        updated_at: 0,
    };
    let summary = SessionSummary {
        row: row.clone(),
        stats: SessionStats {
            turn_count: 0,
            total_duration_ms: None,
            input_tokens: None,
            output_tokens: None,
            cached_input_tokens: None,
            cache_creation_input_tokens: None,
        },
        turns: vec![TurnSummary {
            turn_id: 1,
            session_id: row.id.clone(),
            status: AgentRunStatus::Running,
            started_at: 0,
            finished_at: None,
            num_turns: None,
            cost_usd: None,
            duration_ms: None,
            error: None,
        }],
        preamble: None,
    };
    assert_eq!(summary.row.id, row.id);

    // port / kernel 类型构造形态
    let registry = StopRegistry::new();
    let _kernel = SessionKernel::new(
        Arc::new(NoopSink),
        Arc::new(StopRegistry::new()),
        Arc::new(SessionStreamRegistry::new()),
        Arc::new(AskRegistry::default()),
        Arc::new(SteerRegistry::default()),
    );
    let request = TurnRequest {
        session: SessionRef::New,
        question: String::new(),
        injections: SessionInjections::default(),
        ctx: SessionCtx {
            workspace_root: std::path::PathBuf::from("."),
            permission_mode: AgentPermissionMode::Default,
            model_level: ModelLevel::High,
        },
        provenance,
        config_snapshot: serde_json::json!({}),
        prior_handle: None,
    };
    let _ = format!("{request:?}");

    // 事件词汇与状态机形态
    let event = AgentEvent::stamp(
        None,
        0,
        AgentEventKind::MessageDelta {
            parent_tool_use_id: None,
            delta: AgentDelta::Text {
                text: String::new(),
            },
        },
    );
    let mut machine = RunStateMachine::new();
    assert_eq!(machine.apply(&event), AgentRunState::Running);
    assert!(event.kind.is_delta());
    assert!(
        AgentBlock::Text {
            text: String::new(),
            citations: None,
        } != AgentBlock::Thinking {
            thinking: String::new(),
            signature: None,
            redacted: None,
        }
    );

    // 治理面 / 协议面形态
    registry.register("ses-anchor", RunHandle::default());
    let _outcome_shape: Option<TurnOutcome> = None;
    let _kernel_output_shape: Option<KernelOutput> = None;
    let _running_turn_shape: Option<RunningTurn> = None;
    let _session_shape: Option<AgentSession> = None;
    let _open_shape: Option<SessionOpen> = None;
    let _question_shape: Option<TurnQuestion> = None;
    let _new_row_shape: Option<NewSessionRow> = None;
    let _error_shape: Option<AgentStartError> = None;
}

/// crate 根 re-export 的 sink trait 可实现性锚定（外部实现方形态）。
struct NoopSink;

impl SessionSink for NoopSink {
    fn create_session(&self, _session: &NewSessionRow) -> Result<(), String> {
        Ok(())
    }

    fn begin_turn(&self, _session_id: &str, _started_at: i64) -> Result<i64, String> {
        Ok(1)
    }

    fn next_seq(&self, _session_id: &str) -> Result<u64, String> {
        Ok(0)
    }

    fn append_sealed(&self, _session_id: &str, _event: &AgentEvent) -> Result<(), String> {
        Ok(())
    }

    fn finish_turn(&self, _turn_id: i64, _outcome: &TurnOutcome) -> Result<(), String> {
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

/// query trait 同样可达可实现（返回形态 Vec<SessionSummary> / Vec<AgentEvent> /
/// SessionStats 以签名锚定）。
struct NoopQuery;

impl SessionQuery for NoopQuery {
    fn list_sessions(
        &self,
        _source: Option<&str>,
        _source_ref: Option<&str>,
        _offset: u32,
        _limit: u32,
    ) -> Result<SessionPage, String> {
        Ok(SessionPage {
            sessions: Vec::new(),
            total: 0,
        })
    }

    fn find_session_detail(&self, _session_id: &str) -> Result<SessionSummary, String> {
        Err("NoopQuery 不响应单查".to_owned())
    }

    fn transcript(&self, _session_id: &str) -> Result<Vec<AgentEvent>, String> {
        Ok(Vec::new())
    }

    fn reconcile_stats(&self, _session_id: &str) -> Result<SessionStats, String> {
        Ok(SessionStats {
            turn_count: 0,
            total_duration_ms: None,
            input_tokens: None,
            output_tokens: None,
            cached_input_tokens: None,
            cache_creation_input_tokens: None,
        })
    }
}

/// AgentRunner trait 经 crate 根可达可实现（退役的 start 入口随协议退役，
/// trait 面仅 open_session——旧协议类型标识在本文件不可出现）。
struct NoopRunner;

impl AgentRunner for NoopRunner {
    fn open_session(&self, _open: SessionOpen) -> Result<AgentSession, AgentStartError> {
        Err(AgentStartError::ConfigMissing("noop".to_owned()))
    }
}

#[test]
fn crate根trait导出可实现且退役协议类型不再出现在根面() {
    fn assert_runner<R: AgentRunner>(_: &R) {}
    assert_runner(&NoopRunner);
    fn assert_query<Q: SessionQuery>(_: &Q) {}
    assert_query(&NoopQuery);
    fn assert_sink<S: SessionSink>(_: &S) {}
    assert_sink(&NoopSink);
}

// ---------------------------------------------------------------------------
// desktop-step-running-snapshot（D3 / AC-10）：`pub use usage::sum_usage_tokens`
// 根面锚——唯一实现的根路径可达（AC-10 唯一实现锚的根面半边；语义全量归
// usage_test.rs 节）
// ---------------------------------------------------------------------------

/// 经根路径 `crate::sum_usage_tokens` 持有并调用 → 编译可达即锚；函数项签名
/// 形态 = `fn(&[AgentEvent], &str) -> Option<u64>`（D3 声明）。
#[test]
fn crate根路径sum_usage_tokens可达与签名锚定() {
    // 根路径 re-export 持有（签名形态断言——持有根路径函数项）
    let root_fn: fn(&[AgentEvent], &str) -> Option<u64> = crate::sum_usage_tokens;
    // 与 usage 模块路径同一实现（同一 fn item——函数项指针等值）
    let module_fn: fn(&[AgentEvent], &str) -> Option<u64> = crate::usage::sum_usage_tokens;
    assert_eq!(
        root_fn as usize, module_fn as usize,
        "根路径与 usage 模块路径为同一实现（re-export 零包装）"
    );

    // 行为面轻量锚：空转录 → None
    assert_eq!(root_fn(&[], "input_tokens"), None);

    // 单值转录：根路径调用语义与 usage_test 全量面同源
    let events = vec![AgentEvent::stamp(
        None,
        0,
        AgentEventKind::TurnDone {
            subtype: String::new(),
            is_error: false,
            num_turns: None,
            duration_ms: None,
            cost_usd: None,
            usage: serde_json::json!({ "input_tokens": 7 }),
            session_id: None,
        },
    )];
    assert_eq!(root_fn(&events, "input_tokens"), Some(7));
}

/// 缺席 key（`""` / 未知键）经根路径调用 → None；同一转录重复调用两次结果
/// 一致（re-export 零状态零副作用——防御锚）。
#[test]
fn crate根路径sum_usage_tokens缺席key与重复调用稳定() {
    let root_fn: fn(&[AgentEvent], &str) -> Option<u64> = crate::sum_usage_tokens;
    let events = vec![AgentEvent::stamp(
        None,
        0,
        AgentEventKind::TurnDone {
            subtype: String::new(),
            is_error: false,
            num_turns: None,
            duration_ms: None,
            cost_usd: None,
            usage: serde_json::json!({ "input_tokens": 7 }),
            session_id: None,
        },
    )];
    assert_eq!(root_fn(&events, ""), None, "空串 key 缺席 → None");
    assert_eq!(root_fn(&events, "total_tokens"), None, "未知键缺席 → None");
    assert_eq!(
        root_fn(&events, "input_tokens"),
        root_fn(&events, "input_tokens"),
        "重复调用结果一致（零状态零副作用）"
    );
}

// ---------------------------------------------------------------------------
// auto-named-explore：FinishSpec 再导出与 SessionInjections 出口回归
// ---------------------------------------------------------------------------

#[test]
#[allow(clippy::type_complexity)]
fn 既有再导出面快照逐名可达_增补不挤掉既有词汇() {
    // runner 域（含增补的 FinishSpec 与既有词汇；trait 面以指针形态锚定）
    let _runner_word_shapes: Option<(
        AgentPermissionMode,
        AgentRunStatus,
        Box<dyn AgentRunner>,
        AgentSession,
        AgentStartError,
        ModelLevel,
        RunHandle,
        SessionCtx,
        SessionInjections,
        SessionOpen,
        SessionRef,
        FinishSpec,
        TurnQuestion,
    )> = None;
    let _ = FinishSpec::EvaluatorChecklist;
    // session / port / kernel / state / event / usage 域既有快照（与文件顶部
    // use 清单一一对应，任一名丢失即编译失败）
    let _session_word_shapes: Option<(
        NewSessionRow,
        SessionPage,
        SessionPreambleInfo,
        SessionProvenance,
        SessionRow,
        SessionStats,
        SessionSummary,
        SessionToolInfo,
        TurnSummary,
    )> = None;
    let _port_word_shapes: Option<(Box<dyn SessionQuery>, Box<dyn SessionSink>, TurnOutcome)> =
        None;
    let _kernel_word_shapes: Option<(
        KernelOutput,
        RunningTurn,
        SessionKernel,
        StopRegistry,
        TurnRequest,
    )> = None;
    let _state_word_shapes: Option<(AgentRunState, RunStateMachine)> = None;
    let _event_word_shapes: Option<(
        AgentBlock,
        AgentDelta,
        AgentEvent,
        AgentEventKind,
        AgentMessageRole,
    )> = None;
    let _usage_fn: fn(&[AgentEvent], &str) -> Option<u64> = crate::sum_usage_tokens;

    // 构造形态断言（防「仅被 use」假锚）：增补词汇真实可用
    let default_injections = SessionInjections::default();
    assert_eq!(default_injections.finish, None, "收口档位缺省 None");
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`AskRegistry` / `AskMode` 的 crate 根出口面锚定
//（`mod ask;` + `pub use ask::AskRegistry`；`AskMode` 随 runner 出口）
// ---------------------------------------------------------------------------

/// `agent::AskRegistry` 根路径可达且三方法签名锚定：`register` → `bool`、
/// `answer` → `Result<(), String>`、`remove` → `()`。签名以函数指针类型注解
/// 锚定（形态漂移即编译失败），行为面全量归 `ask_test.rs` 章节。
#[test]
fn crate根路径ask_registry可达与三方法签名锚定() {
    // 两构造面经根路径可达（`new` 是 `Default` 的薄包装）
    let via_new = crate::AskRegistry::new();
    let via_default = crate::AskRegistry::default();

    let register: fn(&crate::AskRegistry, &str, tokio::sync::oneshot::Sender<String>) -> bool =
        crate::AskRegistry::register;
    let answer: fn(&crate::AskRegistry, &str, String) -> Result<(), String> =
        crate::AskRegistry::answer;
    let remove: fn(&crate::AskRegistry, &str) = crate::AskRegistry::remove;

    // 根路径与 ask 模块路径同一实现（fn 指针等值——re-export 零包装）
    let module_register: fn(
        &crate::ask::AskRegistry,
        &str,
        tokio::sync::oneshot::Sender<String>,
    ) -> bool = crate::ask::AskRegistry::register;
    let module_answer: fn(&crate::ask::AskRegistry, &str, String) -> Result<(), String> =
        crate::ask::AskRegistry::answer;
    let module_remove: fn(&crate::ask::AskRegistry, &str) = crate::ask::AskRegistry::remove;
    assert_eq!(
        register as usize, module_register as usize,
        "register 根路径与模块路径同源"
    );
    assert_eq!(
        answer as usize, module_answer as usize,
        "answer 根路径与模块路径同源"
    );
    assert_eq!(
        remove as usize, module_remove as usize,
        "remove 根路径与模块路径同源"
    );

    // 轻量行为锚：根路径两实例互不共享；未登记应答 Err；remove miss 幂等
    let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
    assert!(register(&via_new, "core-1", tx), "首登返回 true");
    assert!(
        answer(&via_default, "core-1", "x".to_owned()).is_err(),
        "另一实例零条目（表不共享）"
    );
    assert!(answer(&via_new, "core-1", "根路径应答".to_owned()).is_ok());
    assert_eq!(rx.try_recv().expect("收到"), "根路径应答");
    remove(&via_new, "core-1");
    remove(&via_new, "core-1");
}

/// `agent::AskMode` 随 runner 出口可达：两变体可构造并赋给
/// `SessionInjections.ask`（经 crate 根导入路径完成四字段构造）。
#[test]
fn crate根路径ask_mode可达且可赋给注入面ask位() {
    let generic = crate::AskMode::Generic;
    let flow = crate::AskMode::Flow;
    assert_ne!(generic, flow, "两档位可辨");
    assert!(matches!(generic, AskMode::Generic), "变体经根路径可 match");

    let injections = SessionInjections {
        preamble: None,
        tools: None,
        finish: None,
        ask: Some(flow),
        protect: None,
        before_done: None,
    };
    assert_eq!(injections.ask, Some(AskMode::Flow), "ask 位承接档位");

    let disabled = SessionInjections {
        ask: None,
        ..injections.clone()
    };
    assert_ne!(disabled, injections, "ask 位参与 Eq 语义");
    assert_eq!(
        SessionInjections::default().ask,
        None,
        "fail-closed：default 的 ask 位为显式禁用"
    );
}

#[test]
fn finish非法线值经出口反序列化err() {
    let result: Result<SessionInjections, _> = serde_json::from_str(r#"{"finish":"unknown"}"#);
    assert!(
        result.is_err(),
        "出口侧非法 finish 线值应 serde Err，实际: {result:?}"
    );
}

/// `FinishSpec` 经 crate 根再导出后线值不漂（AC-3 出口面）：`to_value` 线值逐字为
/// `"evaluatorChecklist"` / `"decision"`（`rename_all = "camelCase"`），且 `from_value`
/// 回转逐值相等——根导出的词汇面与 `runner.rs` 定义面同一实现。
#[test]
fn finish_spec经根再导出线值为camelcase且双向回转() {
    let cases = [
        (FinishSpec::EvaluatorChecklist, "evaluatorChecklist"),
        (FinishSpec::Decision, "decision"),
    ];
    for (spec, wire) in cases {
        let value = serde_json::to_value(spec).expect("序列化");
        assert_eq!(
            value,
            serde_json::json!(wire),
            "根导出 FinishSpec 的线值逐字为 {wire}"
        );
        let back: FinishSpec = serde_json::from_value(value).expect("反序列化");
        assert_eq!(back, spec, "线值 round-trip 逐值相等（{wire}）");
    }
}

#[test]
fn crate根路径session_injections_default全none() {
    let default_injections = SessionInjections::default();
    assert_eq!(default_injections.preamble, None, "preamble None");
    assert_eq!(default_injections.tools, None, "tools None");
    assert_eq!(
        default_injections.finish, None,
        "finish None（收口档位缺省）"
    );
    assert_eq!(
        default_injections.ask, None,
        "ask None（显式禁用——装配层 MUST 逐臂显式置位）"
    );
    assert_eq!(
        default_injections.before_done, None,
        "before_done None（收口前钩子不装配）"
    );
}

// ---------------------------------------------------------------------------
// 会话实时流注册表 re-export（`mod stream` 私有，crate 根为唯一可达路径）：
// 类型出口与行为面同一（出口不引入分支，语义仍由 stream 模块单点决定）
// ---------------------------------------------------------------------------

fn stream_outcome() -> TurnOutcome {
    TurnOutcome {
        turn_id: 1,
        status: AgentRunStatus::Completed,
        started_at: 1_727_000_000_000,
        finished_at: 1_727_000_005_000,
        num_turns: None,
        duration_ms: None,
        cost_usd: None,
        usage: serde_json::Value::Null,
        error: None,
        remote_session_id: None,
        soft_stopped: false,
    }
}

#[tokio::test]
async fn crate根路径会话流注册表全链路可用() {
    let registry: SessionStreamRegistry = crate::SessionStreamRegistry::new();
    registry.begin("ses-root");
    let mut subscription: SessionStreamSubscription = registry
        .subscribe("ses-root", 0)
        .expect("根路径注册后应可订阅");

    registry.publish(
        "ses-root",
        AgentEvent::stamp(
            None,
            1,
            AgentEventKind::MessageDelta {
                parent_tool_use_id: None,
                delta: AgentDelta::Text {
                    text: "根路径增量".to_owned(),
                },
            },
        ),
    );
    let first: SessionStreamItem = subscription.recv().await.expect("增量可得");
    assert!(
        matches!(first, SessionStreamItem::Event(ref event) if event.seq == 1),
        "根路径出口的行为面与 stream 模块同一实现"
    );

    registry.finish("ses-root", stream_outcome());
    let terminal = subscription.recv().await.expect("终态可得");
    assert!(
        matches!(terminal, SessionStreamItem::Finished(ref outcome) if outcome.turn_id == 1),
        "终态变体经根路径 match"
    );
    assert!(
        registry.subscribe("ses-root", 0).is_none(),
        "投终态即除名（根路径语义不另立分支）"
    );
}

#[tokio::test]
async fn crate根路径会话流条目与收尾错误变体可match与比较() {
    let registry = SessionStreamRegistry::new();
    registry.begin("ses-variants");
    let mut subscription = registry.subscribe("ses-variants", 0).expect("可订阅");
    registry.finish("ses-variants", stream_outcome());

    match subscription.recv().await {
        Ok(SessionStreamItem::Finished(outcome)) => {
            assert_eq!(outcome.status, AgentRunStatus::Completed)
        }
        other => panic!("应为 Finished，实际: {other:?}"),
    }
    let closed: SessionStreamRecvError = subscription.recv().await.expect_err("排空后 Closed");
    assert_eq!(closed, crate::SessionStreamRecvError::Closed);
    assert_ne!(closed, crate::SessionStreamRecvError::Lagged(1));
}

#[test]
fn crate根路径default与new等价空表且两实例互不共享() {
    let first = crate::SessionStreamRegistry::default();
    let second = crate::SessionStreamRegistry::new();

    first.begin("ses-shared");
    assert!(first.subscribe("ses-shared", 0).is_some(), "登记处可订阅");
    assert!(
        second.subscribe("ses-shared", 0).is_none(),
        "另一实例零条目（空表互不共享）"
    );
    assert!(second.subscribe("", 0).is_none(), "空表对空白键同样 None");
}

#[test]
fn crate根路径未登记id订阅为none() {
    let registry = crate::SessionStreamRegistry::new();
    assert!(registry.subscribe("ses-404", 0).is_none());
    assert!(registry.subscribe("", 0).is_none());
}

// ---------------------------------------------------------------------------
// session-preamble-snapshot：`SessionPreambleInfo` 的 crate 根出口面锚定
//（`pub use session::{…, SessionPreambleInfo, …}`；store / 壳 / specta 皆经
//  根路径取该类型）
// ---------------------------------------------------------------------------

/// 根路径可构造且字段可读（非「仅被 use」的假锚，正向）。
#[test]
fn crate根路径session_preamble_info可构造且字段可读() {
    let info = crate::SessionPreambleInfo {
        saved_at: 1,
        content: "x".to_owned(),
    };
    assert_eq!(info.saved_at, 1, "拍存时刻字段可读");
    assert_eq!(info.content, "x", "快照正文字段可读");
}

/// 类型同一性（异常）：根路径值可传给形参为 `crate::session::SessionPreambleInfo`
/// 的函数——根导出是 re-export 而非另立的包装类型。
#[test]
fn crate根路径session_preamble_info与模块路径同一类型() {
    fn takes_module_type(info: crate::session::SessionPreambleInfo) -> i64 {
        info.saved_at
    }
    let via_root = crate::SessionPreambleInfo {
        saved_at: 42,
        content: "同一实现".to_owned(),
    };
    assert_eq!(
        takes_module_type(via_root),
        42,
        "根路径与 session 模块路径是同一类型（无包装层）"
    );

    // native_model 无关面的身份不受导出影响：serde 线名同源
    let value = serde_json::to_value(crate::SessionPreambleInfo {
        saved_at: 7,
        content: "线名".to_owned(),
    })
    .expect("序列化成功");
    assert_eq!(
        value,
        serde_json::json!({ "savedAt": 7, "content": "线名" }),
        "根路径取值与模块路径同形态（派生链一致）"
    );
}

/// 边界：`SessionSummary` 经根路径组装时可携带根路径取来的快照值（字段面
/// 同一性在容器侧同样成立）。
#[test]
fn crate根路径session_summary携带快照字段可组装() {
    let summary = crate::SessionSummary {
        row: crate::SessionRow {
            id: "ses-root-preamble".to_owned(),
            remote_session_id: None,
            config_snapshot: serde_json::json!({}),
            provenance: crate::SessionProvenance {
                source: "debug".to_owned(),
                source_ref: None,
            },
            created_at: 1,
            updated_at: 1,
        },
        stats: crate::SessionStats {
            turn_count: 0,
            total_duration_ms: None,
            input_tokens: None,
            output_tokens: None,
            cached_input_tokens: None,
            cache_creation_input_tokens: None,
        },
        turns: Vec::new(),
        preamble: Some(crate::SessionPreambleInfo {
            saved_at: 9,
            content: String::new(),
        }),
    };
    let value = serde_json::to_value(&summary).expect("序列化成功");
    assert_eq!(value["preamble"]["savedAt"], serde_json::json!(9));
    assert_eq!(value["preamble"]["content"], serde_json::json!(""));
}

// ---------------------------------------------------------------------------
// 本变更：`SessionToolInfo` 的 crate 根再导出（`design.md` 修改文件表 `lib.rs`：
// `pub use session::{…}` 名单在 `SessionSummary` 与 `TurnSummary` 之间插入）
// ---------------------------------------------------------------------------

/// 正向：`crate::SessionToolInfo` 可构造且与 `crate::session::SessionToolInfo` 同一
/// 类型；根路径值序列化线名与模块路径同形态；`lib.rs` 再导出名单名次恰在
/// `SessionSummary` 之后、`TurnSummary` 之前（源码自证恰一处）。
#[test]
fn session_tool_info经crate根再导出_构造与同一性与名次() {
    let via_root = SessionToolInfo {
        name: "read".to_owned(),
        description: "读取文件内容".to_owned(),
        parameters: serde_json::json!({ "type": "object" }),
    };
    assert_eq!(via_root.name, "read", "三字段可读");

    // 类型同一性：根路径值可传给形参为 `crate::session::SessionToolInfo` 的函数
    fn take_module_path(tool: crate::session::SessionToolInfo) -> String {
        tool.description
    }
    fn take_root_path(tool: SessionToolInfo) -> String {
        tool.description
    }
    assert_eq!(
        take_module_path(via_root.clone()),
        take_root_path(via_root.clone()),
        "根路径与模块路径为同一类型"
    );

    // 线名同形态（驼峰线面逐字）
    let value = serde_json::to_value(&via_root).expect("序列化成功");
    assert_eq!(value["name"], serde_json::json!("read"), "name 线名逐字");
    assert_eq!(
        value["parameters"],
        serde_json::json!({ "type": "object" }),
        "parameters 为不透明 JSON"
    );

    // 源码自证：再导出名单名次（`SessionSummary` 与 `TurnSummary` 之间恰一行）
    let source = include_str!("lib.rs");
    let start = source
        .find("pub use session::{")
        .expect("`pub use session::{` 再导出块在场");
    let rest = &source[start..];
    let block = &rest[..rest.find("};").expect("再导出块收口")];
    assert_eq!(
        block.matches("SessionToolInfo").count(),
        1,
        "SessionToolInfo 在再导出名单恰一处，实际块:\n{block}"
    );
    let summary_at = block.find("SessionSummary").expect("SessionSummary 在册");
    let tool_at = block.find("SessionToolInfo").expect("SessionToolInfo 在册");
    let turn_at = block.find("TurnSummary").expect("TurnSummary 在册");
    assert!(
        summary_at < tool_at && tool_at < turn_at,
        "名次在 SessionSummary 与 TurnSummary 之间，实际块:\n{block}"
    );
}
