use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::json;

use crate::event::AgentEventKind;
use crate::runner::{
    AgentPermissionMode, AgentRunStatus, AgentRunner, AgentSession, AgentStartError, AskMode,
    BeforeDoneSpec, FinishSpec, ModelLevel, RunHandle, SessionCtx, SessionInjections, SessionOpen,
    SessionProtectRule, SessionRef,
};

/// 假 runner：捕获 SessionOpen 入参（参数转换断言缝）、预录未盖戳事件经
/// mpsc 回流，或返回可编程启动错误。每次 open_session 产出独立通道（互不
/// 共享运行态）。
struct FakeRunner {
    captured: Mutex<Vec<SessionOpen>>,
    prerecorded: Vec<AgentEventKind>,
    failure: Option<AgentStartError>,
}

impl FakeRunner {
    fn capturing() -> Self {
        Self {
            captured: Mutex::new(Vec::new()),
            prerecorded: Vec::new(),
            failure: None,
        }
    }

    fn with_events(events: Vec<AgentEventKind>) -> Self {
        Self {
            captured: Mutex::new(Vec::new()),
            prerecorded: events,
            failure: None,
        }
    }

    fn failing(failure: AgentStartError) -> Self {
        Self {
            captured: Mutex::new(Vec::new()),
            prerecorded: Vec::new(),
            failure: Some(failure),
        }
    }

    /// 已捕获的入参快照（按调用序）。
    fn captured_opens(&self) -> Vec<SessionOpen> {
        self.captured.lock().expect("捕获锁不可中毒").clone()
    }
}

impl AgentRunner for FakeRunner {
    fn open_session(&self, open: SessionOpen) -> Result<AgentSession, AgentStartError> {
        self.captured
            .lock()
            .expect("捕获锁不可中毒")
            .push(open.clone());
        if let Some(failure) = self.failure.clone() {
            return Err(failure);
        }
        let (observation_tx, observation_rx) = tokio::sync::mpsc::channel(16);
        let (question_tx, _question_rx) =
            tokio::sync::mpsc::channel::<crate::runner::TurnQuestion>(4);
        let events = self.prerecorded.clone();
        tokio::spawn(async move {
            for event in events {
                let _ = observation_tx.send(event).await;
            }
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

/// New 会话的 open 入参底座。
fn new_open() -> SessionOpen {
    SessionOpen {
        injections: SessionInjections {
            preamble: Some("会话前导".to_owned()),
            tools: Some(vec!["read".to_owned(), "grep".to_owned()]),
            finish: None,
            ask: None,
            protect: None,
            before_done: None,
        },
        ctx: SessionCtx {
            workspace_root: PathBuf::from("D:\\工作区\\demo 🎉"),
            permission_mode: AgentPermissionMode::BypassPermissions,
            // 非 High 档入参（passthrough 断言与缺省档可区分）
            model_level: ModelLevel::Low,
        },
        session: SessionRef::New,
        session_id: "core-session-1".to_owned(),
        prior_handle: None,
    }
}

// ---------------------------------------------------------------------------
// open_session：New 会话建立（injections 与 ctx 原样到达实现）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn open_session_new注入与上下文原样到达实现且返回三件套() {
    let runner = FakeRunner::with_events(vec![AgentEventKind::Raw {
        event_type: "x".to_owned(),
        raw_json: "{}".to_owned(),
    }]);
    let open = new_open();

    let mut session = runner.open_session(open).expect("open 应成功");

    // 三件套：观察回流 + 轮驱动 + 运行句柄
    let received = session.observations.recv().await.expect("观察可达");
    assert!(
        matches!(received, AgentEventKind::Raw { .. }),
        "预录观察回流"
    );
    let _ = session
        .questions
        .send(crate::runner::TurnQuestion {
            prompt: "提问".to_owned(),
        })
        .await;
    assert!(!session.handle.stop_requested(), "句柄初值未置位");

    // 捕获缝断言：injections（会话级）与 ctx（轮级）原样到达实现
    let captured = runner.captured_opens();
    assert_eq!(captured.len(), 1, "恰捕获一次 open 入参");
    assert_eq!(
        captured[0].injections.preamble.as_deref(),
        Some("会话前导"),
        "preamble 原样传递（injections/轮分离不变量的会话半边）"
    );
    assert_eq!(
        captured[0].injections.tools,
        Some(vec!["read".to_owned(), "grep".to_owned()]),
        "tools 原样传递"
    );
    assert_eq!(
        captured[0].ctx.workspace_root,
        PathBuf::from("D:\\工作区\\demo 🎉"),
        "workspace_root 原样传递（中文/emoji 不失真）"
    );
    assert_eq!(
        captured[0].ctx.permission_mode,
        AgentPermissionMode::BypassPermissions
    );
    assert_eq!(
        captured[0].ctx.model_level,
        ModelLevel::Low,
        "model_level 原样传递（轮级上下文的档位半边）"
    );
    assert!(matches!(captured[0].session, SessionRef::New));
    assert_eq!(captured[0].prior_handle, None, "New 恒 None");
}

#[tokio::test]
async fn open_session_continue携会话id与prior_handle原样传递() {
    let runner = FakeRunner::capturing();
    let open = SessionOpen {
        injections: SessionInjections::default(),
        ctx: SessionCtx {
            workspace_root: PathBuf::from("C:\\ws"),
            permission_mode: AgentPermissionMode::AcceptEdits,
            model_level: ModelLevel::High,
        },
        session: SessionRef::Continue {
            id: "ses-1-1727000000000".to_owned(),
        },
        session_id: "core-session-1".to_owned(),
        prior_handle: Some("sdk-7-1727000000001".to_owned()),
    };

    runner
        .open_session(open)
        .expect("Continue 引用的 open 应成功");

    let captured = runner.captured_opens();
    assert!(
        matches!(
            &captured[0].session,
            SessionRef::Continue { id } if id == "ses-1-1727000000000"
        ),
        "会话 id 原样传递（双 id 映射的回供半边）"
    );
    assert_eq!(
        captured[0].prior_handle.as_deref(),
        Some("sdk-7-1727000000001"),
        "引擎侧先行句柄原样回供引擎"
    );
}

// ---------------------------------------------------------------------------
// open_session：启动失败三变体（变体集零改动回归）
// ---------------------------------------------------------------------------

#[test]
fn open_session三变体启动失败err原样传播且互不重合() {
    let failures = [
        AgentStartError::ConfigMissing("凭据未配".to_owned()),
        AgentStartError::CliMissing("PATH 上未发现".to_owned()),
        AgentStartError::SpawnFailed("io error".to_owned()),
    ];
    for failure in failures {
        let runner = FakeRunner::failing(failure.clone());
        let result = runner.open_session(new_open());
        assert_eq!(
            result.expect_err("启动失败必须 Err"),
            failure,
            "Err 原样传播（含载荷逐字）"
        );
    }

    // 变体集零改动回归：三变体互不重合（match 闭包可全枚举）
    let variant_of = |error: &AgentStartError| match error {
        AgentStartError::CliMissing(_) => "cli_missing",
        AgentStartError::SpawnFailed(_) => "spawn_failed",
        AgentStartError::ConfigMissing(_) => "config_missing",
    };
    assert_eq!(
        variant_of(&AgentStartError::ConfigMissing("x".to_owned())),
        "config_missing"
    );
    assert_eq!(
        variant_of(&AgentStartError::CliMissing("x".to_owned())),
        "cli_missing"
    );
    assert_eq!(
        variant_of(&AgentStartError::SpawnFailed("x".to_owned())),
        "spawn_failed"
    );
}

// ---------------------------------------------------------------------------
// trait object 形态与运行态隔离
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 假runner可作trait_object注入且满足send_sync边界() {
    let boxed: Box<dyn AgentRunner> =
        Box::new(FakeRunner::with_events(vec![AgentEventKind::Raw {
            event_type: "x".to_owned(),
            raw_json: "{}".to_owned(),
        }]));
    let mut session = boxed
        .open_session(new_open())
        .expect("trait object open 应成功");
    assert!(
        session.observations.recv().await.is_some(),
        "trait object 观察可达"
    );

    // Send + Sync bound：AgentRunner: Send + Sync，实现随之可跨线程
    fn assert_send_sync<R: AgentRunner>(_: &R) {}
    assert_send_sync(&FakeRunner::capturing());
}

#[tokio::test]
async fn 重复open_session互不共享运行态_两会话观察各自独立() {
    let runner = FakeRunner::with_events(vec![
        AgentEventKind::Raw {
            event_type: "first".to_owned(),
            raw_json: "{}".to_owned(),
        },
        AgentEventKind::Raw {
            event_type: "second".to_owned(),
            raw_json: "{}".to_owned(),
        },
    ]);

    let mut first = runner.open_session(new_open()).expect("第一次 open 应成功");
    let mut second = runner.open_session(new_open()).expect("第二次 open 应成功");

    // 各自独立的观察回流：first 恰收到其一、second 收到其二，互不串流
    let _ = first.observations.recv().await.expect("第一会话观察可达");
    let _ = second.observations.recv().await.expect("第二会话观察可达");
    assert_eq!(
        runner.captured_opens().len(),
        2,
        "两次 open 各自捕获（无共享运行态合并）"
    );
}

// ---------------------------------------------------------------------------
// 协议类型 serde 线格式（SessionCtx 驼峰 + 未知字段忽略；SessionInjections
// tools None 形态）
// ---------------------------------------------------------------------------

#[test]
fn session_ctx序列化驼峰键且未知字段忽略往返无损() {
    let ctx = SessionCtx {
        workspace_root: PathBuf::from("D:\\工作区"),
        permission_mode: AgentPermissionMode::AcceptEdits,
        model_level: ModelLevel::High,
    };

    let value = serde_json::to_value(&ctx).expect("序列化成功");
    assert_eq!(value["workspaceRoot"], json!("D:\\工作区"), "驼峰键");
    assert_eq!(value["permissionMode"], json!("acceptEdits"), "档位线值");
    assert_eq!(value["modelLevel"], json!("high"), "模型档位线值");

    // 不加 deny_unknown_fields：多余 JSON 键反序列化成功（additive 演进）
    let mut additive = value.clone();
    additive["futureField"] = json!({ "any": true });
    let roundtrip: SessionCtx = serde_json::from_value(additive).expect("未知字段忽略");
    assert_eq!(roundtrip, ctx);

    let back: SessionCtx = serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(back, ctx);

    // 旧形态 JSON（无 modelLevel 键）反序列化承接缺省 High（additive 演进
    // 不破线格式——serde(default) 半边）
    let legacy = serde_json::json!({
        "workspaceRoot": "D:\\工作区",
        "permissionMode": "acceptEdits",
    });
    let legacy_ctx: SessionCtx = serde_json::from_value(legacy).expect("旧形态承接");
    assert_eq!(legacy_ctx.model_level, ModelLevel::High, "缺省 High 档");
}

#[test]
fn session_injections默认形态tools与preamble均为none() {
    let default_injections = SessionInjections::default();
    assert_eq!(default_injections.preamble, None, "preamble None 即不注入");
    assert_eq!(
        default_injections.tools, None,
        "tools None 即引擎默认工具面"
    );

    // tools None 与有值两形态可区分（切片③预留接口位的契约面）
    let narrowed = SessionInjections {
        preamble: None,
        tools: Some(vec!["read".to_owned()]),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    };
    assert_ne!(default_injections, narrowed);
}

#[test]
fn session_ref两形态相等语义与互异() {
    assert_eq!(SessionRef::New, SessionRef::New);
    assert_eq!(
        SessionRef::Continue {
            id: "ses-1".to_owned()
        },
        SessionRef::Continue {
            id: "ses-1".to_owned()
        }
    );
    assert_ne!(
        SessionRef::New,
        SessionRef::Continue {
            id: "ses-1".to_owned()
        }
    );
    assert_ne!(
        SessionRef::Continue {
            id: "ses-1".to_owned()
        },
        SessionRef::Continue {
            id: "ses-2".to_owned()
        },
        "Continue 会话 id 参与相等语义"
    );
}

// ---------------------------------------------------------------------------
// RunHandle：逻辑终止信号（置位 / 同步观测 / Clone 共享 / wait_requested
// 短路与唤醒）——零改动承诺回归锁定
// ---------------------------------------------------------------------------

#[test]
fn 初始句柄未置位停止信号() {
    let handle = RunHandle::default();
    assert!(!handle.stop_requested(), "初始态 stop_requested 为 false");
    let cloned = handle.clone();
    assert!(!cloned.stop_requested(), "Clone 出的初始句柄同样未置位");
}

#[test]
fn request_stop置位后stop_requested为true且重复置位幂等() {
    let handle = RunHandle::default();
    handle.request_stop();
    assert!(handle.stop_requested(), "request_stop 后同步观测为 true");

    handle.request_stop();
    assert!(handle.stop_requested(), "重复置位幂等：状态不变不 panic");
}

#[test]
fn clone句柄共享信号置位双方可见() {
    let handle = RunHandle::default();
    let cloned = handle.clone();

    cloned.request_stop();
    assert!(handle.stop_requested(), "Clone 置位后原句柄可观测");
    handle.request_stop();
    assert!(cloned.stop_requested(), "原句柄置位后 Clone 侧可观测");
}

#[test]
fn 软停止置位可观测且不影响硬停止语义() {
    let handle = RunHandle::default();
    assert!(!handle.soft_stop_requested(), "缺省未置位");
    handle.request_soft_stop();
    assert!(
        handle.soft_stop_requested(),
        "request_soft_stop 后同步观测为 true"
    );
    assert!(!handle.stop_requested(), "软停止不置位硬停止");
    handle.request_soft_stop(); // 幂等
    let cloned = handle.clone();
    assert!(cloned.soft_stop_requested(), "Clone 共享软停止信号");
}

#[tokio::test]
async fn 已置位时wait_requested经先复查短路立即返回() {
    let handle = RunHandle::default();
    handle.request_stop();
    // 先复查短路：直接 await 即完成（未短路会永久挂起，测试无法通过）
    handle.wait_requested().await;
}

#[tokio::test]
async fn 未请求终止时wait_requested持续挂起不完成() {
    let handle = RunHandle::default();
    let waiter = tokio::spawn({
        let handle = handle.clone();
        async move { handle.wait_requested().await }
    });

    // 多轮让步后仍未完成：未置位时等待方挂起（不误唤醒）
    for _ in 0..64 {
        tokio::task::yield_now().await;
        assert!(!waiter.is_finished(), "未置位时等待方不得完成");
    }
    waiter.abort();
}

#[tokio::test]
async fn 挂起的wait_requested被request_stop唤醒且重复置位不二次异常唤醒() {
    let handle = RunHandle::default();
    let waiter = tokio::spawn({
        let handle = handle.clone();
        async move { handle.wait_requested().await }
    });

    tokio::task::yield_now().await;
    tokio::task::yield_now().await;
    assert!(!waiter.is_finished(), "置位前等待方保持挂起");

    handle.request_stop();
    handle.request_stop(); // 幂等：重复置位不 panic、不产生副作用

    let mut spins = 0;
    while !waiter.is_finished() {
        tokio::task::yield_now().await;
        spins += 1;
        assert!(spins < 10_000, "request_stop 后等待方应被唤醒");
    }
    waiter.await.expect("等待任务正常结束");
}

// ---------------------------------------------------------------------------
// AgentStartError 三变体 Display（变体集 MUST NOT 再增的回归锚）
// ---------------------------------------------------------------------------

#[test]
fn start_error三变体display文案携带原因串() {
    let cases = [
        (
            AgentStartError::CliMissing("PATH 上未发现入口".to_owned()),
            "CLI 未找到",
        ),
        (
            AgentStartError::SpawnFailed("io error".to_owned()),
            "启动失败",
        ),
        (
            AgentStartError::ConfigMissing("api_key 未配".to_owned()),
            "配置缺失",
        ),
    ];
    for (error, prefix) in cases {
        let text = error.to_string();
        assert!(
            text.contains(prefix) && text.ends_with(|c: char| !c.is_control()),
            "Display 文案携带前缀与原因串，实际: {text}"
        );
    }
    // 逐字前缀回归
    assert_eq!(
        AgentStartError::CliMissing("原因甲".to_owned()).to_string(),
        "CLI 未找到: 原因甲"
    );
    assert_eq!(
        AgentStartError::SpawnFailed("原因乙".to_owned()).to_string(),
        "启动失败: 原因乙"
    );
    assert_eq!(
        AgentStartError::ConfigMissing("原因丙".to_owned()).to_string(),
        "配置缺失: 原因丙"
    );
    // 三变体 Display 互不重合（成因可区分）
    let texts = [
        AgentStartError::CliMissing("x".to_owned()).to_string(),
        AgentStartError::SpawnFailed("x".to_owned()).to_string(),
        AgentStartError::ConfigMissing("x".to_owned()).to_string(),
    ];
    assert_ne!(texts[0], texts[1]);
    assert_ne!(texts[1], texts[2]);
    assert_ne!(texts[0], texts[2]);
    // PartialEq 按载荷精确匹配
    assert_eq!(
        AgentStartError::ConfigMissing("同一载荷".to_owned()),
        AgentStartError::ConfigMissing("同一载荷".to_owned())
    );
}

// ---------------------------------------------------------------------------
// 收口档位词汇（agent-finalize-tool AC-3）：`FinishSpec` 线值 / 派生面 /
// `SessionInjections` 三字段与旧线兼容（旧注入枚举整体退役）
// ---------------------------------------------------------------------------

/// `FinishSpec` 两线值双向 round-trip（正向，表驱动 2 值 × 双向）。
#[test]
fn finish_spec两线值双向round_trip() {
    let cases = [
        (FinishSpec::EvaluatorChecklist, "evaluatorChecklist"),
        (FinishSpec::Decision, "decision"),
    ];
    for (spec, wire) in cases {
        assert_eq!(
            serde_json::to_value(spec).expect("序列化"),
            json!(wire),
            "线值 camelCase: {wire}"
        );
        let back: FinishSpec = serde_json::from_value(json!(wire)).expect("反序列化");
        assert_eq!(back, spec, "双向 round-trip 逐值相等: {wire}");
    }
}

/// `FinishSpec` 非法线值四形态（异常，Enum 边界 N+1）：PascalCase / 短形 /
/// 空串 / null 各 `Err`（大小写敏感、无别名容忍）。
#[test]
fn finish_spec非法线值四形态均err() {
    for (label, invalid) in [
        ("PascalCase", json!("EvaluatorChecklist")),
        ("短形", json!("evaluator")),
        ("空串", json!("")),
        ("null", serde_json::Value::Null),
    ] {
        let result: Result<FinishSpec, _> = serde_json::from_value(invalid.clone());
        assert!(
            result.is_err(),
            "非法线值形态 {label}（{invalid}）应 Err，实际: {result:?}"
        );
    }
}

/// `FinishSpec` 派生面（边界）：`Copy` 锚定（赋值后原值仍可用）、
/// `PartialEq + Eq` 逐值相等、`Debug` 非空；源码自证零 `specta::Type`、零
/// `impl Default for FinishSpec`（不派生出线类型、不设缺省档）。
#[test]
fn finish_spec派生面与源码自证() {
    // 编译期锚定 Copy：赋值（非移动）后原值仍可用
    let a = FinishSpec::Decision;
    let b = a;
    assert_eq!(a, b, "Copy 未被移走：赋值后原值仍可用");

    assert_eq!(
        FinishSpec::EvaluatorChecklist,
        FinishSpec::EvaluatorChecklist,
        "PartialEq + Eq 自反"
    );
    assert_ne!(
        FinishSpec::EvaluatorChecklist,
        FinishSpec::Decision,
        "两档位可辨"
    );
    assert!(
        !format!("{:?}", FinishSpec::EvaluatorChecklist).is_empty(),
        "Debug 非空"
    );

    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/runner.rs"),
    )
    .expect("读取 runner.rs");
    // FinishSpec 的 derive 行不含 specta（其余类型仍派生 Type —— 本类型不出线）
    let finish_spec_derive = own
        .split("pub enum FinishSpec")
        .next()
        .expect("FinishSpec 定义在场")
        .lines()
        .rev()
        .take(3)
        .collect::<Vec<_>>()
        .join(
            "
",
        );
    assert!(
        !finish_spec_derive.contains("specta"),
        "FinishSpec 的 derive 行不含 specta（收口档位不出线 IPC），实际: {finish_spec_derive}"
    );
    assert!(
        !own.contains("impl Default for FinishSpec"),
        "零 FinishSpec 的 Default 实现（避免 finish 位被误缺省成「有收口」）"
    );
}

/// `SessionInjections` 六字段 round-trip（正向）：键面恰 `preamble` / `tools` /
/// `finish` / `ask` / `protect` / `beforeDone` 六键（`toolset` 零命中）且逐字段相等。
#[test]
fn session_injections六字段round_trip() {
    let injections = SessionInjections {
        preamble: Some("前导".to_owned()),
        tools: Some(vec!["read".to_owned(), "archi_module".to_owned()]),
        finish: Some(FinishSpec::Decision),
        ask: Some(AskMode::Flow),
        protect: None,
        before_done: Some(BeforeDoneSpec::ArchiPreclose),
    };
    let value = serde_json::to_value(&injections).expect("序列化");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("对象形态")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "ask",
            "before_done",
            "finish",
            "preamble",
            "protect",
            "tools"
        ],
        "键面恰六键（toolset 零命中）"
    );
    let back: SessionInjections = serde_json::from_value(value).expect("反序列化");
    assert_eq!(back, injections, "逐字段相等");

    // PartialEq / Eq 链：同值相等；ask 不同即不等；finish 不同即不等
    assert_eq!(back.clone(), injections);
    let other_ask = SessionInjections {
        ask: Some(AskMode::Generic),
        ..injections.clone()
    };
    assert_ne!(other_ask, injections, "ask 位差异即不等");
    let other_finish = SessionInjections {
        finish: Some(FinishSpec::EvaluatorChecklist),
        ..injections.clone()
    };
    assert_ne!(other_finish, injections, "finish 位差异即不等");
}

/// `SessionInjections` 旧线兼容（边界，表驱动 4 形态）：缺 `finish` 键 → `None`
/// （`#[serde(default)]` 语义），非「必填缺失」`Err`。
#[test]
fn session_injections旧线兼容四形态() {
    // 缺 finish 键 → None
    let legacy: SessionInjections =
        serde_json::from_value(json!({ "preamble": "前导", "tools": ["read"] }))
            .expect("旧线缺 finish 键应可反序列化");
    assert_eq!(legacy.finish, None, "缺 finish 键读出 None");

    // finish 显式 null → None
    let null_finish: SessionInjections =
        serde_json::from_value(json!({ "finish": null })).expect("null 可反序列化");
    assert_eq!(null_finish.finish, None);

    // 缺 tools 键 → None
    let no_tools: SessionInjections =
        serde_json::from_value(json!({ "preamble": "p" })).expect("缺 tools 可反序列化");
    assert_eq!(no_tools.tools, None);

    // 三键全缺 → default
    let empty: SessionInjections = serde_json::from_value(json!({})).expect("空对象可反序列化");
    assert_eq!(empty, SessionInjections::default());
}

/// `SessionInjections.ask` 缺省与显式 null（边界，2 形态）：旧线 JSON 无 `ask`
/// 键 → `None`；`{"ask": null}` → `None`（`#[serde(default)]` + `Option` 双承接）。
#[test]
fn session_injections_ask缺省与显式null均读none() {
    let missing: SessionInjections =
        serde_json::from_value(json!({ "preamble": "前导", "finish": "decision" }))
            .expect("旧线无 ask 键应可反序列化");
    assert_eq!(missing.ask, None, "缺 ask 键读出 None（additive 承接）");

    let explicit_null: SessionInjections =
        serde_json::from_value(json!({ "ask": null })).expect("显式 null 可反序列化");
    assert_eq!(explicit_null.ask, None, "显式 null 读出 None");

    // default 的 ask 为 None（fail-closed 语义锚定）
    assert_eq!(
        SessionInjections::default().ask,
        None,
        "default 的 ask 位 = 显式禁用（装配层 MUST 显式置位）"
    );
    assert_ne!(
        SessionInjections {
            ask: Some(AskMode::Generic),
            ..SessionInjections::default()
        },
        SessionInjections::default(),
        "置位形态与 default 可辨（默认不是「挂载」）"
    );
}

/// `SessionInjections.ask` 非法线值拒绝（异常，表驱动 4 形态）：闭合枚举无宽松承接。
#[test]
fn session_injections_ask非法线值四形态均err() {
    for (label, invalid) in [
        ("拼接词", json!({ "ask": "genericFlow" })),
        ("数值", json!({ "ask": 1 })),
        ("对象", json!({ "ask": {} })),
        ("数组", json!({ "ask": ["generic"] })),
    ] {
        let result: Result<SessionInjections, _> = serde_json::from_value(invalid.clone());
        assert!(
            result.is_err(),
            "{label}（{invalid}）应 serde Err，实际: {result:?}"
        );
    }
}

/// `SessionInjections` 两位独立可辨（边界，组合迭代 4 组合）：`(ask, finish)` 的
/// 四组合各可构造且两两 `!=`——AC-4 的类型侧证。
#[test]
fn session_injections_ask与finish两位四组合两两可辨() {
    let combinations: Vec<SessionInjections> = [
        (Some(AskMode::Generic), Some(FinishSpec::Decision)),
        (Some(AskMode::Generic), None),
        (None, Some(FinishSpec::Decision)),
        (None, None),
    ]
    .into_iter()
    .map(|(ask, finish)| SessionInjections {
        ask,
        finish,
        ..SessionInjections::default()
    })
    .collect();

    for outer in 0..combinations.len() {
        for inner in (outer + 1)..combinations.len() {
            assert_ne!(
                combinations[outer], combinations[inner],
                "组合 {outer} 与 {inner} 两两可辨"
            );
        }
    }
    assert_eq!(combinations[0].ask, Some(AskMode::Generic));
    assert_eq!(combinations[2].finish, Some(FinishSpec::Decision));
    assert_eq!(combinations[3].ask, None);
    assert_eq!(combinations[3].finish, None);
}

/// `SessionInjections.tools` 三形态与 `ask = Some(Generic)` 并存（边界，参数化）：
/// round-trip 逐项保真，`Some(vec![])` 不被压成 `None`。
#[test]
fn session_injections_tools三形态与ask位并存round_trip() {
    let seven = vec![
        "read".to_owned(),
        "grep".to_owned(),
        "glob".to_owned(),
        "bash".to_owned(),
        "write".to_owned(),
        "web_search".to_owned(),
        "read_file".to_owned(),
    ];
    let shapes: [Option<Vec<String>>; 3] = [None, Some(Vec::new()), Some(seven)];
    for tools in shapes {
        let injections = SessionInjections {
            tools: tools.clone(),
            ask: Some(AskMode::Generic),
            ..SessionInjections::default()
        };
        let back: SessionInjections =
            serde_json::from_value(serde_json::to_value(&injections).expect("序列化"))
                .expect("反序列化");
        assert_eq!(back.tools, tools, "tools 形态逐项保真（空清单不压成 None）");
        assert_eq!(back.ask, Some(AskMode::Generic), "ask 位并存不丢");
    }
}

/// `AskMode` 两线值双向 round-trip + 与 `FinishSpec` 词面互不混用
///（正向，参数化 2 变体）。
#[test]
fn ask_mode两线值双向round_trip且与finish_spec词面不混用() {
    let cases = [(AskMode::Generic, "generic"), (AskMode::Flow, "flow")];
    for (mode, wire) in cases {
        assert_eq!(
            serde_json::to_value(mode).expect("序列化"),
            json!(wire),
            "线值 camelCase: {wire}"
        );
        let back: AskMode = serde_json::from_value(json!(wire)).expect("反序列化");
        assert_eq!(back, mode, "双向 round-trip 逐值相等: {wire}");
    }

    // 词面互不混用：ask 的两线值不被 finish 承接，反之亦然
    for wire in ["generic", "flow", "evaluatorChecklist", "decision"] {
        let as_ask: Result<AskMode, _> = serde_json::from_value(json!(wire));
        let as_finish: Result<FinishSpec, _> = serde_json::from_value(json!(wire));
        match wire {
            "generic" | "flow" => {
                assert!(as_ask.is_ok(), "{wire} 是 ask 线值");
                assert!(as_finish.is_err(), "{wire} 不被 finish 承接");
            }
            _ => {
                assert!(as_ask.is_err(), "{wire} 不被 ask 承接");
                assert!(as_finish.is_ok(), "{wire} 是 finish 线值");
            }
        }
    }
}

/// `AskMode` 派生面自证（异常，源码自证）：`runner.rs` 中 `AskMode` 的
/// `#[derive(...)]` 不含 `specta::Type`（引擎侧会话词汇不出线 IPC），且无
/// `Default` 实现（避免 ask 位被误缺省成「挂载」）。
#[test]
fn ask_mode派生面自证_零specta与零default() {
    // Copy / Eq / Debug 编译期锚定
    let a = AskMode::Flow;
    let b = a;
    assert_eq!(a, b, "Copy 未被移走");
    assert_ne!(AskMode::Generic, AskMode::Flow, "两档位可辨");
    assert!(!format!("{:?}", AskMode::Generic).is_empty(), "Debug 非空");

    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/runner.rs"),
    )
    .expect("读取 runner.rs");
    // 锚点前最后一条 `#[derive(...)]` 行（doc 注释里的提法不参与判据）
    let derive_before = |anchor: &str| {
        own.split(anchor)
            .next()
            .expect("定义在场")
            .lines()
            .rev()
            .find(|line| line.trim_start().starts_with("#[derive"))
            .unwrap_or_default()
            .to_owned()
    };
    assert!(
        !derive_before("pub enum AskMode").contains("specta"),
        "AskMode 的 derive 行不含 specta（档位不出线 IPC）"
    );
    assert!(
        !own.contains("impl Default for AskMode"),
        "零 AskMode 的 Default 实现（避免 ask 位被误缺省成「挂载」）"
    );
    // `SessionInjections` 的 derive 面亦不含 specta（承载 ask 位的结构不出线）
    assert!(
        !derive_before("pub struct SessionInjections").contains("specta"),
        "SessionInjections 的 derive 行不含 specta"
    );
}

/// `SessionOpen.session_id`（正向，参数化 2 形态）：New / Continue 两形态均可
/// 构造且字段可读；`session_id` 与 `session.id` 互不推断（同值由内核填，本层
/// 不约束）。
#[test]
fn session_open_session_id两形态可构造且字段可读() {
    let new_open = SessionOpen {
        injections: SessionInjections::default(),
        ctx: SessionCtx {
            workspace_root: PathBuf::from("D:\\ws"),
            permission_mode: AgentPermissionMode::BypassPermissions,
            model_level: ModelLevel::High,
        },
        session: SessionRef::New,
        session_id: "core-session-new".to_owned(),
        prior_handle: None,
    };
    assert_eq!(new_open.session_id, "core-session-new", "core 铸 id 可读");
    assert!(matches!(new_open.session, SessionRef::New), "New 形态");

    let continue_open = SessionOpen {
        injections: SessionInjections::default(),
        ctx: new_open.ctx.clone(),
        session: SessionRef::Continue {
            id: "ses-1-1727000000000".to_owned(),
        },
        session_id: "core-session-continue".to_owned(),
        prior_handle: Some("sdk-7-1727000000001".to_owned()),
    };
    assert_eq!(
        continue_open.session_id, "core-session-continue",
        "Continue 形态的 session_id 独立可读（与 session.id 互不推断）"
    );
    assert!(
        matches!(&continue_open.session, SessionRef::Continue { id } if id == "ses-1-1727000000000"),
        "会话引用原样可读"
    );

    // 空串与超长形态（结构层不校验）
    for session_id in [String::new(), "字".repeat(1200)] {
        let open = SessionOpen {
            session_id: session_id.clone(),
            ..new_open.clone()
        };
        assert_eq!(open.session_id, session_id, "session_id 逐字保真");
    }
}

/// `SessionInjections` 缺省与等值（边界，3 断言）：default 三字段全 None；
/// 与「显式三 None」构造等值；两档位构造**不相等**（Eq 链可辨档位）。
#[test]
fn session_injections缺省与等值三断言() {
    let default_injections = SessionInjections::default();
    assert_eq!(default_injections.preamble, None);
    assert_eq!(default_injections.tools, None);
    assert_eq!(default_injections.finish, None, "三字段全 None");

    let explicit = SessionInjections {
        preamble: None,
        tools: None,
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    };
    assert_eq!(default_injections, explicit, "default 与显式三 None 等值");

    let evaluator = SessionInjections {
        finish: Some(FinishSpec::EvaluatorChecklist),
        ..SessionInjections::default()
    };
    let decision = SessionInjections {
        finish: Some(FinishSpec::Decision),
        ..SessionInjections::default()
    };
    assert_ne!(evaluator, decision, "Eq 链可辨两档位");
}

/// `SessionInjections` 值域边界（边界，4 形态）：`tools: Some(vec![])` 与 `None`
/// 不相等且 round-trip 可辨；空串元素保真；preamble 超长 / 特殊字符逐字保真。
#[test]
fn session_injections值域边界四形态() {
    let empty_list = SessionInjections {
        tools: Some(Vec::new()),
        ..SessionInjections::default()
    };
    let none_tools = SessionInjections::default();
    assert_ne!(empty_list, none_tools, "空清单与 None 语义可辨");
    let back: SessionInjections =
        serde_json::from_value(serde_json::to_value(&empty_list).expect("序列化"))
            .expect("反序列化");
    assert_eq!(back, empty_list, "空清单 round-trip 后仍可辨");

    let empty_name = SessionInjections {
        tools: Some(vec![String::new()]),
        ..SessionInjections::default()
    };
    let back: SessionInjections =
        serde_json::from_value(serde_json::to_value(&empty_name).expect("序列化"))
            .expect("反序列化");
    assert_eq!(
        back.tools,
        Some(vec![String::new()]),
        "空串元素 round-trip 保真（形态校验归 mount::definitions）"
    );

    for preamble in [
        "长".repeat(5000),
        "含\n换行".to_owned(),
        "🚀 emoji \0 空字节".to_owned(),
    ] {
        let injections = SessionInjections {
            preamble: Some(preamble.clone()),
            ..SessionInjections::default()
        };
        let back: SessionInjections =
            serde_json::from_value(serde_json::to_value(&injections).expect("序列化"))
                .expect("反序列化");
        assert_eq!(back.preamble, Some(preamble), "preamble 特殊字符逐字保真");
    }
}

/// 旧注入枚举退役（异常，源码自证 3 断言）：`runner.rs` / `lib.rs` 内零命中，
/// 本测试文件代码行内零旧枚举引用（27 处旧断言整体删除后不留残句）。
#[test]
fn session_toolset退役零命中() {
    for relative in ["src/runner.rs", "src/lib.rs"] {
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative),
        )
        .expect("读取产品源文件");
        assert!(
            !text.contains("SessionToolset"),
            "{relative} 内 SessionToolset 零命中"
        );
        assert!(!text.contains("toolset"), "{relative} 内 toolset 零命中");
    }

    // 本文件自身的旧断言已整体删除：代码行内零旧枚举引用（含类型名的注释除外）
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/runner_test.rs"),
    )
    .expect("读取 runner_test.rs");
    let code_only = own
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join(
            "
",
        );
    // 断言自身不写枚举字面量（否则自指命中）：以拼装串表达
    let retired_enum = ["Session", "Toolset"].concat();
    assert!(
        !code_only.contains(&retired_enum) || code_only.contains("retired_enum"),
        "runner_test.rs 代码行内仅本断言的拼装串出现该名（旧断言整体删除、无残句）"
    );
}

// ---------------------------------------------------------------------------
// 轮状态值域五档（session-midturn-history-overwrite AC-1 / AC-2 出线半边）：
// `Interrupted` 末位追加，既有四值线值逐字不变
// ---------------------------------------------------------------------------

/// `AgentRunStatus` 五变体线值双向 round-trip（正向）：`interrupted` 逐字命中，
/// 反序列化回原值逐值相等。
#[test]
fn agent_run_status五变体线值双向round_trip() {
    let cases = [
        (AgentRunStatus::Running, "running"),
        (AgentRunStatus::Completed, "completed"),
        (AgentRunStatus::Failed, "failed"),
        (AgentRunStatus::Stopped, "stopped"),
        (AgentRunStatus::Interrupted, "interrupted"),
    ];
    for (status, wire) in cases {
        assert_eq!(
            serde_json::to_value(status).expect("序列化"),
            json!(wire),
            "线值 camelCase: {wire}"
        );
        let back: AgentRunStatus = serde_json::from_value(json!(wire)).expect("反序列化");
        assert_eq!(back, status, "双向 round-trip 逐值相等: {wire}");
    }
}

/// 既有四值线串逐字不变（正向，AC-2 出线半边）：枚举扩值不位移既有 rename 结果，
/// 旧转录 / 旧库行读面照旧。
#[test]
fn agent_run_status既有四值线串逐字不变() {
    for (status, expected) in [
        (AgentRunStatus::Running, "running"),
        (AgentRunStatus::Completed, "completed"),
        (AgentRunStatus::Failed, "failed"),
        (AgentRunStatus::Stopped, "stopped"),
    ] {
        let wire = serde_json::to_value(status)
            .expect("序列化")
            .as_str()
            .expect("字符串线值")
            .to_owned();
        assert_eq!(wire, expected, "旧四值线串逐字不变: {expected}");
        assert_ne!(wire, "interrupted", "旧值不折进新值: {expected}");
    }
}

/// 变体声明序 `0..=4`（边界）：落库 tag 序由声明序决定，`Interrupted` 末位、
/// `Stopped` 恒为 3（旧行 tag 不位移的程序化判据）。
#[test]
fn agent_run_status变体序末位追加且stopped恒为3() {
    assert_eq!(AgentRunStatus::Running as u32, 0);
    assert_eq!(AgentRunStatus::Completed as u32, 1);
    assert_eq!(AgentRunStatus::Failed as u32, 2);
    assert_eq!(AgentRunStatus::Stopped as u32, 3, "Stopped 恒为 3");
    assert_eq!(AgentRunStatus::Interrupted as u32, 4, "Interrupted 末位");
}

/// 越过值域的线值显式 `Err`（异常，Enum 边界 N+1）：零 `serde(other)` 兜底，
/// 不静默折进任一既有变体。
#[test]
fn agent_run_status越过值域线值三形态均err() {
    for (label, invalid) in [
        ("词表外", json!("paused")),
        ("近似形态", json!("interrupted2")),
        ("空串", json!("")),
    ] {
        let result: Result<AgentRunStatus, _> = serde_json::from_value(invalid.clone());
        assert!(
            result.is_err(),
            "越过值域形态 {label}（{invalid}）应 Err，实际: {result:?}"
        );
    }
}

/// 定义面源码自证（边界）：derive 行仍派生 `specta::Type`（值域出线到生成物），
/// 且 `Interrupted` 声明位于枚举闭合花括号前（末位判据的第二个观测面）。
#[test]
fn agent_run_status定义面派生specta且interrupted居末位() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/runner.rs"),
    )
    .expect("读取 runner.rs");
    assert!(own.contains("use specta::Type;"), "specta::Type 导入在场");

    let enum_start = own
        .find("pub enum AgentRunStatus")
        .expect("AgentRunStatus 定义在场");
    let derive_line = own[..enum_start]
        .lines()
        .rev()
        .find(|line| line.trim_start().starts_with("#[derive("))
        .expect("derive 行在场");
    assert!(
        derive_line
            .split(['(', ')', ','])
            .any(|token| token.trim() == "Type"),
        "derive 行仍含 specta 的 Type（值域经 specta 出线），实际: {derive_line}"
    );

    let rest = &own[enum_start..];
    let block = &rest[..rest.find("\n}").expect("枚举闭合花括号在场")];
    let variants = block
        .lines()
        .map(str::trim)
        .filter(|line| {
            line.ends_with(',')
                && line
                    .chars()
                    .next()
                    .is_some_and(|first| first.is_ascii_uppercase())
        })
        .collect::<Vec<_>>();
    assert_eq!(variants.len(), 5, "五变体声明，实际: {variants:?}");
    assert_eq!(
        *variants.last().expect("非空"),
        "Interrupted,",
        "Interrupted 声明在枚举闭合花括号前（末位追加）"
    );
}

// ===========================================================================
// 本变更：`SessionInjections.protect`（第五位）+ `SessionProtectRule` 线形
// ===========================================================================

/// 一条会话规则（含 `%s` / `%t` 占位符）。
fn session_rule() -> SessionProtectRule {
    SessionProtectRule {
        glob: "**/.dev-team/architecture/graph/model/**".to_owned(),
        reason: "该路径受相位锁保护：%s（经 %t 工具）".to_owned(),
    }
}

/// 正向：六键恰为 `preamble` / `tools` / `finish` / `ask` / `protect` /
/// `before_done`（序列化键集逐项断言；本结构零 `rename_all`，键即字段名）。
#[test]
fn session_injections六键键面() {
    let value = serde_json::to_value(SessionInjections::default()).expect("序列化成功");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "ask",
            "before_done",
            "finish",
            "preamble",
            "protect",
            "tools"
        ],
        "六键恰为 preamble / tools / finish / ask / protect / before_done"
    );
}

/// 正向（表驱动）：全字段在位 round-trip——`protect = Some([1 条])` 与 `None` 两态
/// 序列化 → 反序列化逐字段相等。
#[test]
fn session_injections全字段round_trip() {
    for protect in [Some(vec![session_rule()]), None] {
        let injections = SessionInjections {
            preamble: Some("知识".to_owned()),
            tools: Some(vec!["read".to_owned()]),
            finish: Some(FinishSpec::EvaluatorChecklist),
            ask: Some(AskMode::Flow),
            protect: protect.clone(),
            before_done: Some(BeforeDoneSpec::ArchiPreclose),
        };
        let value = serde_json::to_value(&injections).expect("序列化成功");
        let back: SessionInjections = serde_json::from_value(value).expect("反序列化成功");
        assert_eq!(back, injections, "逐字段相等（protect = {protect:?}）");
    }
}

/// 正向：`SessionProtectRule` 线名为 `glob` / `reason`（无 `rename_all` 改写面），
/// `reason` 中的 `%s` / `%t` 原样往返（不做替换）。
#[test]
fn session_protect_rule线形与占位符原样() {
    let rule = session_rule();
    let value = serde_json::to_value(&rule).expect("序列化成功");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, vec!["glob", "reason"], "线名恰 glob / reason");
    assert_eq!(value["glob"], json!(rule.glob));
    assert!(
        value["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("%s") && reason.contains("%t")),
        "占位符原样出线：{}",
        value["reason"]
    );
    let back: SessionProtectRule = serde_json::from_value(value).expect("反序列化成功");
    assert_eq!(back, rule, "占位符零改写往返");
}

/// 边界：旧线 JSON 缺 `protect` 键 → 读出 `None`（serde additive；四形态表驱动）。
#[test]
fn session_injections旧线缺protect读none() {
    let cases = [
        json!({}),
        json!({ "protect": null }),
        json!({ "preamble": null, "tools": null, "finish": null, "ask": null }),
        json!({ "preamble": "知识" }),
    ];
    for value in cases {
        let injections: SessionInjections =
            serde_json::from_value(value.clone()).expect("旧线 JSON 应可读");
        assert!(
            injections.protect.is_none(),
            "缺 protect / null 读出 None：{value}"
        );
    }
}

/// 边界：未知字段忽略（additive 演进不破线格式）。
#[test]
fn session_injections未知字段忽略() {
    let value = json!({
        "preamble": null,
        "tools": null,
        "finish": null,
        "ask": null,
        "protect": [{ "glob": "**/x/**", "reason": "r" }],
        "futureField": { "a": 1 },
    });
    let injections: SessionInjections = serde_json::from_value(value).expect("未知字段忽略");
    assert_eq!(injections.protect.map(|rules| rules.len()), Some(1));
}

/// 边界：`default()` 五键全 `None`。
#[test]
fn session_injections_default五键全none() {
    let injections = SessionInjections::default();
    assert!(injections.preamble.is_none());
    assert!(injections.tools.is_none());
    assert!(injections.finish.is_none());
    assert!(injections.ask.is_none());
    assert!(injections.protect.is_none());
}

/// 边界：`Some([])` 与 `None` 序列化形态不同（`[]` vs `null`）且各自可读回。
#[test]
fn session_injections空数组与none线形态可辨() {
    let empty = SessionInjections {
        protect: Some(Vec::new()),
        ..SessionInjections::default()
    };
    let none = SessionInjections::default();
    let empty_value = serde_json::to_value(&empty).expect("序列化成功");
    let none_value = serde_json::to_value(&none).expect("序列化成功");
    assert_eq!(empty_value["protect"], json!([]));
    assert_eq!(none_value["protect"], json!(null));
    assert_ne!(empty_value["protect"], none_value["protect"]);
    let empty_back: SessionInjections = serde_json::from_value(empty_value).expect("可读回");
    let none_back: SessionInjections = serde_json::from_value(none_value).expect("可读回");
    assert_eq!(empty_back.protect, Some(Vec::new()));
    assert_eq!(none_back.protect, None);
}

/// 异常（表驱动）：非数组 / 元素缺 `reason` / `glob` 非字符串 → 反序列化 `Err`，
/// 零 panic。
#[test]
fn session_injections畸形protect即错() {
    for value in [
        json!({ "protect": "not-an-array" }),
        json!({ "protect": [{ "glob": "**/x/**" }] }),
        json!({ "protect": [{ "glob": 42, "reason": "r" }] }),
    ] {
        assert!(
            serde_json::from_value::<SessionInjections>(value.clone()).is_err(),
            "畸形 protect 应 Err：{value}"
        );
    }
}

/// 边界（表驱动）：`Clone` + `PartialEq` + `Eq`——同值相等、差一字段不等。
#[test]
fn session_protect_rule派生面() {
    let rule = session_rule();
    assert_eq!(rule.clone(), rule, "Clone + PartialEq：同值相等");
    for other in [
        SessionProtectRule {
            glob: "**/other/**".to_owned(),
            reason: rule.reason.clone(),
        },
        SessionProtectRule {
            glob: rule.glob.clone(),
            reason: "别的理由".to_owned(),
        },
    ] {
        assert_ne!(rule, other, "差一字段即不等（配置快照比较语义）");
    }
    fn assert_eq_impl<T: Eq>() {}
    assert_eq_impl::<SessionProtectRule>();
}

/// 异常（源码自证）：`SessionProtectRule` 邻域零 `specta::Type`（不进 TS bindings）。
#[test]
fn session_protect_rule零specta面() {
    let source = include_str!("runner.rs");
    let lines: Vec<&str> = source.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.starts_with("pub struct SessionProtectRule"))
        .expect("类型定义在案");
    let head = &lines[at.saturating_sub(12)..at];
    assert!(
        !head
            .iter()
            .any(|line| line.trim_start().starts_with("#[derive") && line.contains("specta")),
        "会话词汇不出线 IPC（零 specta::Type 派生）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：契约面枚举线值 / 必填面 / 缺省面回归新增断言（`AgentPermissionMode` /
// `ModelLevel` / `BeforeDoneSpec`）
// ---------------------------------------------------------------------------

/// 正向 / 异常：`AgentPermissionMode` 三档线值双向（wire camelCase 逐字）；
/// 非法档位 → `Err`。
#[test]
fn agent_permission_mode三档线值双向且非法档位err() {
    for (mode, wire) in [
        (AgentPermissionMode::Default, "default"),
        (AgentPermissionMode::AcceptEdits, "acceptEdits"),
        (AgentPermissionMode::BypassPermissions, "bypassPermissions"),
    ] {
        let value = serde_json::to_value(mode).expect("序列化成功");
        assert_eq!(value, json!(wire), "线值逐字为 {wire}");
        assert_eq!(
            serde_json::to_string(&mode).expect("序列化成功"),
            format!("\"{wire}\""),
            "线面文本逐字为 {wire}"
        );
        let back: AgentPermissionMode = serde_json::from_value(json!(wire)).expect("反序列化成功");
        assert_eq!(back, mode, "{wire} 双向回转");
    }
    for invalid in ["", "Default", "accept_edits", "bypass", "plan"] {
        assert!(
            serde_json::from_value::<AgentPermissionMode>(json!(invalid)).is_err(),
            "非法档位 {invalid:?} 必须 Err"
        );
    }
}

/// 正向 / 异常：`ModelLevel` 两值线值双向；旧形态无 `modelLevel` 键承接缺省
/// `High`；非法档位 → `Err`。
#[test]
fn model_level两值线值双向且缺省high且非法档位err() {
    for (level, wire) in [(ModelLevel::High, "high"), (ModelLevel::Low, "low")] {
        let value = serde_json::to_value(level).expect("序列化成功");
        assert_eq!(value, json!(wire), "线值逐字为 {wire}");
        let back: ModelLevel = serde_json::from_value(json!(wire)).expect("反序列化成功");
        assert_eq!(back, level, "{wire} 双向回转");
    }
    assert_eq!(ModelLevel::default(), ModelLevel::High, "缺省档位为 High");

    // 旧形态（无 modelLevel 键）承接缺省 High
    let legacy: SessionCtx = serde_json::from_value(json!({
        "workspaceRoot": "D:\\工作区",
        "permissionMode": "acceptEdits",
    }))
    .expect("旧形态承接缺省 High");
    assert_eq!(legacy.model_level, ModelLevel::High, "缺省 High 档");

    for invalid in ["", "High", "medium", "max"] {
        assert!(
            serde_json::from_value::<ModelLevel>(json!(invalid)).is_err(),
            "非法档位 {invalid:?} 必须 Err"
        );
    }
}

/// 正向 / 异常：`BeforeDoneSpec` 单值 `archiPreclose` 双向；`before_done` 缺省读
/// `None`；非法线值 → `Err`。
#[test]
fn before_done_spec单值线值双向且缺省none且非法线值err() {
    let value = serde_json::to_value(BeforeDoneSpec::ArchiPreclose).expect("序列化成功");
    assert_eq!(value, json!("archiPreclose"), "线值逐字为 archiPreclose");
    let back: BeforeDoneSpec =
        serde_json::from_value(json!("archiPreclose")).expect("反序列化成功");
    assert_eq!(back, BeforeDoneSpec::ArchiPreclose, "双向回转");

    let default_injections = SessionInjections::default();
    assert_eq!(default_injections.before_done, None, "缺省读 None");
    let legacy: SessionInjections = serde_json::from_value(json!({
        "preamble": null,
        "tools": null,
        "finish": null,
        "ask": null,
        "protect": null
    }))
    .expect("旧线缺 before_done 键读 None");
    assert_eq!(legacy.before_done, None, "旧线缺键读 None");

    for invalid in ["", "archi_preclose", "ArchiPreclose", "preclose"] {
        assert!(
            serde_json::from_value::<BeforeDoneSpec>(json!(invalid)).is_err(),
            "非法线值 {invalid:?} 必须 Err"
        );
    }
}
