use std::path::{Path, PathBuf};
use std::sync::Arc;

use agent::{
    AgentBlock, AgentEventKind, AgentMessageRole, AgentPermissionMode, AgentRunner,
    AgentStartError, ModelLevel, SessionCtx, SessionInjections, SessionOpen, SessionRef,
};

use crate::sdk::config::{EngineConfig, Protocol};
use crate::sdk::model_spec::{parse_model_spec, BETA_CONTEXT_1M, MILLION_CONTEXT_WINDOW};
use crate::sdk::mount::ARCHI_MODULE_TOOL;
use crate::sdk::runner::{
    anthropic_provider, build_model, derive_output_tokens, mint_archi_context, mint_before_done,
    openai_provider, resolve_output_tokens, with_prompt_cache, SdkRunner, MIN_OUTPUT_TOKENS,
};
use crate::{EngineFacade, EngineKind, ResumeTranscript};
use rig::driver::DynModel;
use rig::operation::Completion;
use rig::providers::anthropic::AnthropicConfig;

// ---------------------------------------------------------------------------
// 装置：配置底座、open 入参底座、转录装载缝
// ---------------------------------------------------------------------------

/// 端点指向本机 discard 端口（恒拒连，无网络触达真实 provider）。
fn complete_config() -> EngineConfig {
    EngineConfig {
        protocol: Protocol::Openai,
        api_key: "sk-test".to_owned(),
        base_url: "http://127.0.0.1:9/v1".to_owned(),
        model_high: "rig-test-model-high".to_owned(),
        model_low: "rig-test-model-low".to_owned(),
    }
}

fn open_new() -> SessionOpen {
    SessionOpen {
        injections: SessionInjections::default(),
        ctx: SessionCtx {
            workspace_root: PathBuf::from("D:\\工作区"),
            permission_mode: AgentPermissionMode::BypassPermissions,
            model_level: ModelLevel::High,
        },
        session: SessionRef::New,
        session_id: "core-session-1".to_owned(),
        prior_handle: None,
    }
}

/// 指定模型档位的 open 入参（Low 档选型断言缝；其余面同 [`open_new`]）。
fn open_new_at_level(level: ModelLevel) -> SessionOpen {
    SessionOpen {
        ctx: SessionCtx {
            model_level: level,
            ..open_new().ctx
        },
        ..open_new()
    }
}

fn open_continue(session_id: &str) -> SessionOpen {
    SessionOpen {
        session: SessionRef::Continue {
            id: session_id.to_owned(),
        },
        prior_handle: Some(session_id.to_owned()),
        ..open_new()
    }
}

/// 全史转录装载缝替身（内存三形态：Ok(Some 全史) / Ok(None) / Err）。
fn loader(
    result: Result<Option<Vec<agent::AgentEvent>>, String>,
) -> (ResumeTranscript, Arc<std::sync::atomic::AtomicUsize>) {
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let resume: ResumeTranscript = Arc::new(move |session_id: &str| {
        counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        assert!(!session_id.is_empty(), "装载缝以会话 id 寻址");
        match &result {
            Ok(events) => Ok(events.clone()),
            Err(error) => Err(error.clone()),
        }
    });
    (resume, calls)
}

/// 两枚密封往返的最小全史转录（重建非空的前提）。
fn minimal_transcript() -> Vec<agent::AgentEvent> {
    use agent::{AgentEvent, AgentEventKind};
    vec![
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
    ]
}

/// 超水位全史转录：工具轮回灌形态（assistant tool_use + 超门槛老 tool_result
/// 约 25k tokens）+ 大块 filler user（约 50k tokens，越过保护窗）——重建史
/// 触发第一调用点 L2 先行剪裁的底座。
fn oversized_transcript() -> Vec<agent::AgentEvent> {
    use agent::{AgentEvent, AgentEventKind};
    vec![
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
                blocks: vec![AgentBlock::ToolUse {
                    id: "tu_big".to_owned(),
                    name: "read".to_owned(),
                    input: serde_json::json!({ "path": "big.txt" }),
                }],
                parent_tool_use_id: None,
            },
        ),
        AgentEvent::stamp(
            None,
            2,
            AgentEventKind::Message {
                role: AgentMessageRole::Tool,
                blocks: vec![AgentBlock::ToolResult {
                    id: "tu_big".to_owned(),
                    content: "x".repeat(100_000),
                    is_error: false,
                }],
                parent_tool_use_id: None,
            },
        ),
        AgentEvent::stamp(
            None,
            3,
            AgentEventKind::Message {
                role: AgentMessageRole::User,
                blocks: vec![AgentBlock::Text {
                    text: "f".repeat(200_000),
                    citations: None,
                }],
                parent_tool_use_id: None,
            },
        ),
    ]
}

// ---------------------------------------------------------------------------
// open 段：配置三件套校验（启动失败不产生记录）
// ---------------------------------------------------------------------------

#[test]
fn 空缺省配置open返回config_missing且三成因逐字可辨() {
    let runner = SdkRunner::new(EngineConfig::empty(), None, None, None);

    let error = runner.open_session(open_new()).expect_err("空配置必须 Err");
    let AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    assert!(
        message.contains("api_key") && message.contains("base_url") && message.contains("model"),
        "三成因逐字在列，实际: {message}"
    );
}

#[test]
fn 单字段缺失open消息区分api_key_base_url双档model成因() {
    let cases = [
        (
            "api_key",
            EngineConfig {
                protocol: Protocol::Openai,
                api_key: String::new(),
                base_url: "http://127.0.0.1:9/v1".to_owned(),
                model_high: "m-h".to_owned(),
                model_low: "m-l".to_owned(),
            },
            ModelLevel::High,
        ),
        (
            "base_url",
            EngineConfig {
                protocol: Protocol::Openai,
                api_key: "k".to_owned(),
                base_url: String::new(),
                model_high: "m-h".to_owned(),
                model_low: "m-l".to_owned(),
            },
            ModelLevel::High,
        ),
        (
            "model_high",
            EngineConfig {
                protocol: Protocol::Openai,
                api_key: "k".to_owned(),
                base_url: "http://127.0.0.1:9/v1".to_owned(),
                model_high: String::new(),
                model_low: "m-l".to_owned(),
            },
            ModelLevel::High,
        ),
        (
            "model_low",
            EngineConfig {
                protocol: Protocol::Openai,
                api_key: "k".to_owned(),
                base_url: "http://127.0.0.1:9/v1".to_owned(),
                model_high: "m-h".to_owned(),
                model_low: String::new(),
            },
            ModelLevel::Low,
        ),
    ];
    for (field, config, level) in cases {
        let runner = SdkRunner::new(config, None, None, None);
        let error = runner
            .open_session(open_new_at_level(level))
            .expect_err("缺项必须 Err");
        let AgentStartError::ConfigMissing(message) = &error else {
            panic!("应为 ConfigMissing，实际: {error:?}");
        };
        assert!(message.contains(field), "{field} 成因可辨，实际: {message}");
        // 其余成因不在消息中（只列缺失项——双档互不误列）
        for other in ["api_key", "base_url", "model_high", "model_low"] {
            if other != field {
                assert!(
                    !message.contains(other),
                    "{field} 缺失时不列 {other}，实际: {message}"
                );
            }
        }
    }
}

/// 低档缺配的半配 provider：仅 Low 档轮显式失败，High 档轮 open 照常
///（逐档解耦——选型后缺档才计缺失）。
#[tokio::test]
async fn 低档缺配仅低档轮失败_高档轮open照常() {
    let half = || EngineConfig {
        protocol: Protocol::Openai,
        model_low: String::new(),
        ..complete_config()
    };
    let error = SdkRunner::new(half(), None, None, None)
        .open_session(open_new_at_level(ModelLevel::Low))
        .expect_err("低档轮缺 model_low 必须 Err");
    let AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    assert!(
        message.contains("model_low") && !message.contains("model_high"),
        "缺档文案点名低档不误列高档，实际: {message}"
    );
    let _session = SdkRunner::new(half(), None, None, None)
        .open_session(open_new_at_level(ModelLevel::High))
        .expect("High 档轮照常 open（半配 provider 高档可用）");
}

// ---------------------------------------------------------------------------
// open 段：Continue 装载缝三形态
// ---------------------------------------------------------------------------

#[test]
fn continue装载缝none形态报会话不存在且成因可区分() {
    let (resume, calls) = loader(Ok(None));
    let runner = SdkRunner::new(complete_config(), Some(resume), None, None);

    let error = runner
        .open_session(open_continue("ses-404"))
        .expect_err("loader None 必须 Err");
    let AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    assert!(
        message.contains("会话不存在") && message.contains("ses-404"),
        "None 成因（会话缺失）携 id 记因，实际: {message}"
    );
    assert_eq!(
        calls.load(std::sync::atomic::Ordering::Relaxed),
        1,
        "装载缝恰被调用一次"
    );
}

#[test]
fn continue装载缝err形态报转录读取失败并记因() {
    let (resume, _calls) = loader(Err("库读取失败".to_owned()));
    let runner = SdkRunner::new(complete_config(), Some(resume), None, None);

    let error = runner
        .open_session(open_continue("ses-err"))
        .expect_err("loader Err 必须 Err");
    let AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    assert!(
        message.contains("转录读取失败") && message.contains("库读取失败"),
        "Err 成因携原错误记因，实际: {message}"
    );
}

/// 空转录（会话存在但从未开轮——explore 建档预建空会话）按空史首轮开跑，
/// 不再视同会话缺失；会话缺失 / 装载失败两成因仍显式失败且互不重合。
#[tokio::test]
async fn continue空转录按空史首轮开跑_缺失与装载失败仍显式失败() {
    let (resume, _calls) = loader(Ok(Some(Vec::new())));
    let runner = SdkRunner::new(complete_config(), Some(resume), None, None);

    let session = runner
        .open_session(open_continue("ses-empty"))
        .expect("空转录会话首轮应开跑（空史开跑，非会话缺失）");
    drop(session);

    // 两形态成因互不重合（可区分）
    let (none_loader, _) = loader(Ok(None));
    let none_message = SdkRunner::new(complete_config(), Some(none_loader), None, None)
        .open_session(open_continue("ses-a"))
        .expect_err("会话不存在必须 Err")
        .to_string();
    let (err_loader, _) = loader(Err("读取失败".to_owned()));
    let err_message = SdkRunner::new(complete_config(), Some(err_loader), None, None)
        .open_session(open_continue("ses-b"))
        .expect_err("装载失败必须 Err")
        .to_string();
    assert!(
        none_message.contains("会话不存在"),
        "会话缺失成因，实际: {none_message}"
    );
    assert!(
        err_message.contains("转录读取失败"),
        "装载失败成因，实际: {err_message}"
    );
    assert_ne!(none_message, err_message);
}

#[test]
fn continue装载器未注入时显式失败不静默空史() {
    // resume 缝未注入（直构 runner 无 loader）的 Continue：显式 ConfigMissing
    let runner = SdkRunner::new(complete_config(), None, None, None);
    let error = runner
        .open_session(open_continue("ses-noloader"))
        .expect_err("装载器未注入必须 Err");
    let AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    assert!(
        message.contains("装载器未注入"),
        "显式失败（不静默按空史续跑），实际: {message}"
    );
}

#[tokio::test]
async fn continue全史装载重建后open成功且new会话零装载调用() {
    let (resume, calls) = loader(Ok(Some(minimal_transcript())));
    let runner = SdkRunner::new(complete_config(), Some(resume), None, None);

    // Continue：全史转录重建非空 → open 成功（全史装载半边；重建史注入首轮
    // 请求由 loop_test 捕获缝承载）
    let session = runner
        .open_session(open_continue("ses-hist"))
        .expect("Continue 全史装载应成功");
    drop(session);

    // New：全新运行空史，装载缝零调用
    let (new_resume, new_calls) = loader(Ok(Some(minimal_transcript())));
    let new_runner = SdkRunner::new(complete_config(), Some(new_resume), None, None);
    new_runner.open_session(open_new()).expect("New 会话应成功");
    assert_eq!(
        new_calls.load(std::sync::atomic::Ordering::Relaxed),
        0,
        "New 不触装载缝"
    );
    assert!(
        calls.load(std::sync::atomic::Ordering::Relaxed) >= 1,
        "Continue 触发装载缝"
    );
}

// ---------------------------------------------------------------------------
// 上下文窗防线装配（AC-6 resume 重建后第一调用点 + AC-9 窗长承接半边）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn continue携超门槛工具结果的小窗runner_防线notice先于runstarted() {
    let (resume, _calls) = loader(Ok(Some(oversized_transcript())));
    // 显式小窗：window = 64 → L2 水位 48 tokens，重建史必然越线
    let runner = SdkRunner::new(complete_config(), Some(resume), Some(64), None);

    let mut session = runner
        .open_session(open_continue("ses-defense"))
        .expect("超水位重建史防线剪裁后 open 仍成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "续会话一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    // 事件序：SystemNotice{context_pruned}（重建史防线留痕，泵内先行转发）先于
    // RunStarted（同任务同通道 FIFO 保序）
    let notice = session.observations.recv().await.expect("防线 notice");
    let AgentEventKind::SystemNotice {
        subtype, payload, ..
    } = &notice
    else {
        panic!("首事件应为防线 notice，实际: {notice:?}");
    };
    assert_eq!(subtype.as_str(), "context_pruned", "重建史 L2 剪裁留痕");
    let payload = serde_json::to_value(payload).expect("payload 序列化");
    assert_eq!(payload["layer"], serde_json::json!("l2"), "layer 记剪裁层");
    assert!(
        payload["after"].as_u64() < payload["before"].as_u64(),
        "重建史剪裁有效减重: {payload}"
    );

    let started = session.observations.recv().await.expect("RunStarted");
    assert!(
        matches!(&started, AgentEventKind::RunStarted { .. }),
        "防线 notice 先于 RunStarted，实际: {started:?}"
    );
    drop(session);
}

#[tokio::test]
async fn 防线continue时全史事件仍全量进入重建_装载缝无写通道零反写() {
    let transcript = oversized_transcript();
    let (resume, calls) = loader(Ok(Some(transcript.clone())));
    let runner = SdkRunner::new(complete_config(), Some(resume), Some(64), None);

    let mut session = runner
        .open_session(open_continue("ses-full"))
        .expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "全量重建一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    // notice 载荷 before == 全史重建史的估算 tokens：防线只作用请求史，
    // 装载缝返回的全量事件完整进入重建（未因防线缩水）
    let notice = session.observations.recv().await.expect("防线 notice");
    let AgentEventKind::SystemNotice { payload, .. } = &notice else {
        panic!("应为防线 notice，实际: {notice:?}");
    };
    let payload = serde_json::to_value(payload).expect("payload 序列化");
    let rebuilt = crate::sdk::resume::rebuild(&transcript).expect("重建应成功");
    assert_eq!(
        payload["before"],
        serde_json::json!(crate::sdk::context::estimate_history(&rebuilt)),
        "before == 全史重建估算（全量事件进入防线）"
    );
    // 装载缝无写通道：调用计数恰一（读侧单点，无反写）
    assert_eq!(
        calls.load(std::sync::atomic::Ordering::Relaxed),
        1,
        "装载缝恰调用一次（无写通道零反写）"
    );
    drop(session);
}

// ---------------------------------------------------------------------------
// ask 泵：未盖戳观察词汇与流失败收敛（真实泵 + 拒连端点）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn runstarted_tools恰七工具清单() {
    use crate::sdk::mount::TOOL_NAMES;

    let runner = SdkRunner::new(complete_config(), None, None, None);
    let mut session = runner.open_session(open_new()).expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "工具清单一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    let started = session.observations.recv().await.expect("RunStarted");
    let AgentEventKind::RunStarted {
        tools, mcp_servers, ..
    } = &started
    else {
        panic!("首事件应为 RunStarted，实际: {started:?}");
    };
    assert_eq!(
        tools.as_slice(),
        TOOL_NAMES.as_slice(),
        "RunStarted.tools 与 TOOL_NAMES 同源（恰七工具，bash 在册）"
    );
    assert_eq!(tools.len(), 7, "恰七工具");
    assert!(tools.contains(&"bash".to_owned()), "bash 在工具清单内");
    assert!(mcp_servers.is_empty(), "MCP 恒空（本期无 MCP 面）");
    drop(session);
}

#[tokio::test(start_paused = true)]
async fn ask泵观察回流未盖戳词汇_变体序以收敛收尾且remote_id_sdk前缀上报() {
    let runner = SdkRunner::new(complete_config(), None, None, None);
    let mut session = runner.open_session(open_new()).expect("open 应成功");

    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "帮我跑一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    // 未盖戳观察词汇：泵产出 agent::AgentEventKind（盖戳收内核）。有界读取：
    // 泵一轮一命，拒连端点恒失败——重试护栏逐次留痕（退避经 paused 时钟快
    // 进）后耗尽失败收敛，本轮恒产 7 事件后泵任务返回（观测通道随之关闭）
    let mut events = Vec::new();
    for _ in 0..7 {
        events.push(session.observations.recv().await.expect("本轮事件"));
    }

    // 变体序：RunStarted 先导 → user 密封提示词 → api_retry × 3 逐次留痕 →
    // api_error 记因 → TurnDone 收敛（拒连端点：重试耗尽即收敛，delta 面由
    // loop_test 假流承载）
    assert!(
        matches!(&events[0], AgentEventKind::RunStarted { .. }),
        "RunStarted 先导，实际: {:?}",
        events.first()
    );
    assert!(matches!(
        &events[1],
        AgentEventKind::Message { role, .. } if role == &AgentMessageRole::User
    ));
    for (index, event) in events[2..5].iter().enumerate() {
        assert!(
            matches!(event, AgentEventKind::SystemNotice { subtype, .. } if subtype == "api_retry"),
            "第 {} 次重试留痕应为 api_retry，实际: {event:?}",
            index + 1
        );
    }
    assert!(matches!(
        &events[5],
        AgentEventKind::SystemNotice { subtype, .. } if subtype == "api_error"
    ));
    let AgentEventKind::TurnDone {
        is_error, subtype, ..
    } = events.last().expect("非空")
    else {
        panic!("事件流恒以 TurnDone 收敛，实际: {:?}", events.last());
    };
    assert!(*is_error, "拒连端点失败收敛");
    assert_eq!(subtype, "api_error");

    // remote id 铸造上报（双 id 映射的来源半边）
    for event in &events {
        match event {
            AgentEventKind::RunStarted { session_id, .. }
            | AgentEventKind::TurnDone { session_id, .. } => {
                let remote = session_id.as_deref().expect("remote id 在场");
                assert!(
                    remote.starts_with("sdk-"),
                    "sdk- 前缀 remote id 每轮铸造，实际: {remote}"
                );
            }
            _ => {}
        }
    }

    // 一轮一命收口：单问服务完毕即泵任务返回 → observations 发送端全 drop
    // → 观测通道关闭（内核 EOF 收口缝：recv 返回 None）
    assert!(
        session.observations.recv().await.is_none(),
        "单轮收敛后观测通道必须关闭（EOF 收口缝）"
    );
    // 第二问送达被拒：泵已终止，questions 接收端随之 drop
    assert!(
        session
            .questions
            .send(agent::TurnQuestion {
                prompt: "第二问".to_owned(),
            })
            .await
            .is_err(),
        "一轮一命：泵终止后第二问送达必须被拒（接收端已 drop）"
    );
}

#[tokio::test]
async fn 停止先置位时泵select停止臂命中_future_drop不合成收敛() {
    let runner = SdkRunner::new(complete_config(), None, None, None);
    let mut session = runner.open_session(open_new()).expect("open 应成功");
    session.handle.request_stop(); // 停止先置位

    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "不会执行的一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    // 停止先置位：loop 轮间快速路径在先导事件后终止（select 停止臂 / 快速路径
    // 两机制任一命中即不进入流消费）。有界读取：泵一轮一命，本轮恒产
    // RunStarted + user 密封提示词两枚先导事件后泵任务返回
    let mut events = Vec::new();
    for _ in 0..2 {
        events.push(session.observations.recv().await.expect("先导事件"));
    }
    assert!(matches!(&events[0], AgentEventKind::RunStarted { .. }));
    assert!(matches!(
        &events[1],
        AgentEventKind::Message { role, .. } if role == &AgentMessageRole::User
    ));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEventKind::TurnDone { .. })),
        "停止先置位：不合成 TurnDone，实际: {events:?}"
    );
    // 一轮一命收口：停止截停后泵任务返回 → observations 发送端全 drop →
    // 观测通道关闭（先导两枚之后无后续产出）
    assert!(
        session.observations.recv().await.is_none(),
        "停止截停后泵终止，观测通道必须关闭"
    );
}

#[tokio::test(start_paused = true)]
async fn 停止晚于eof时泵已收敛无二次收敛事件() {
    let runner = SdkRunner::new(complete_config(), None, None, None);
    let mut session = runner.open_session(open_new()).expect("open 应成功");

    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "跑一轮".to_owned(),
        })
        .await
        .expect("问题送达");
    // 本轮事件有界读取至收敛事件（泵一轮一命，收敛即泵返回；拒连端点恒失
    // 败：重试护栏 3 次留痕 + 记因 + 收敛共 7 事件，退避经 paused 时钟快进）
    let mut events = Vec::new();
    for _ in 0..7 {
        events.push(session.observations.recv().await.expect("本轮事件"));
    }
    assert!(matches!(
        events.last(),
        Some(AgentEventKind::TurnDone { .. })
    ));
    // 一轮一命收口：单轮收敛后泵任务已返回，观测通道关闭
    assert!(
        session.observations.recv().await.is_none(),
        "单轮收敛后观测通道必须关闭"
    );

    // EOF（本轮收敛）后停止：无二次收敛事件（下一轮不再被驱动——泵已随单轮
    // 服务终止，问题通道随接收端 drop 已关闭）
    session.handle.request_stop();
    drop(session);
}

// ---------------------------------------------------------------------------
// 门面分发一致性
// ---------------------------------------------------------------------------

#[test]
fn 门面sdk分发的启动校验行为与直构runner一致() {
    // 空配置：门面产物与直构 runner 同样以 ConfigMissing 拒绝且消息一致
    let via_facade = EngineFacade::new()
        .runner_for(EngineKind::Sdk, EngineConfig::empty())
        .expect("Sdk 臂构造成功");
    let via_direct = SdkRunner::new(EngineConfig::empty(), None, None, None);

    let facade_error = via_facade
        .open_session(open_new())
        .expect_err("门面产物空配置必须 Err");
    let direct_error = via_direct
        .open_session(open_new())
        .expect_err("直构 runner 空配置必须 Err");
    assert_eq!(
        facade_error, direct_error,
        "门面分发一致性：校验行为与直构一致"
    );

    // 携装载缝的门面：Continue 校验同样一致
    let (resume, _) = loader(Ok(None));
    let with_resume = EngineFacade::with_resume_transcript(resume)
        .runner_for(EngineKind::Sdk, complete_config())
        .expect("Sdk 臂构造成功");
    let error = with_resume
        .open_session(open_continue("ses-facade"))
        .expect_err("门面 Continue 校验必须 Err");
    assert!(matches!(error, AgentStartError::ConfigMissing(_)));
}

// ---------------------------------------------------------------------------
// auto-named-explore：第四参 store 句柄构造 + explore 注入经 open_session
// 端到端（泵铸造 → loop 下发面）
// ---------------------------------------------------------------------------

use store::Store;

/// 真实临时 workspace 库句柄装置（tempfile + open_workspace，不 mock）。
fn temp_store(tag: &str) -> (tempfile::TempDir, Arc<Store>) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("sdk-runner-explore-{tag}-"))
        .tempdir()
        .expect("创建临时目录失败");
    let db_path = dir.path().join("ws.redb");
    let store = Arc::new(
        Store::open_workspace(&db_path)
            .unwrap_or_else(|e| panic!("打开临时 workspace 库失败: {e}")),
    );
    (dir, store)
}

/// explore 来源注入底座（六名 + `create_explore_note` 名字清单）。
fn explore_injections() -> SessionInjections {
    SessionInjections {
        preamble: None,
        tools: Some(vec![
            "read".to_owned(),
            "grep".to_owned(),
            "glob".to_owned(),
            "ls".to_owned(),
            "edit".to_owned(),
            "bash".to_owned(),
            crate::sdk::mount::EXPLORE_NOTE_TOOL.to_owned(),
        ]),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    }
}

/// 第四参构造（`Option<Arc<Store>>`）：`Some(句柄)` 构造成功且既有三参调用面
/// 以 `None` 兼容（构造 + 引擎选择面编译期锚定——本文件既有用例即三参 None
/// 形态的编译锚）。
#[test]
fn sdk_runner第四参构造_some句柄与none缺省均编译可达() {
    let (_dir, store) = temp_store("ctor");
    // Some(句柄)：构造成功
    let with_store = SdkRunner::new(complete_config(), None, None, Some(Arc::clone(&store)));
    let _ = with_store;
    // None 缺省：既有三参语义面（构造 + open 失败面同旧口径）
    let without_store = SdkRunner::new(complete_config(), None, None, None);
    let error = without_store
        .open_session(open_continue("ses-ctor-none"))
        .expect_err("无装载缝 Continue 必须显式失败");
    assert!(
        matches!(error, AgentStartError::ConfigMissing(_)),
        "None 句柄不改变既有失败面，实际: {error:?}"
    );
}

/// explore 注入经 open_session 端到端（链路：open_session → 泵铸造 → loop 下
/// 发面）：Continue 预建空会话 + `injections.toolset = Explore` + 句柄在场 →
/// `RunStarted.tools` 报六工具 + `create_explore_note`（泵内 LoopTurn 铸造贯
/// 通的行为面证明；模型 IO 走 discard 端点，RunStarted 先于 IO 可观察）。
#[tokio::test]
async fn explore注入open_session端到端_runstarted报六工具加专用工具() {
    use crate::sdk::mount::EXPLORE_NOTE_TOOL;

    let (dir, store) = temp_store("e2e");
    let (resume, _calls) = loader(Ok(Some(Vec::new()))); // 预建空会话：空史开跑
    let runner = SdkRunner::new(
        complete_config(),
        Some(resume),
        None,
        Some(Arc::clone(&store)),
    );

    let mut open = open_continue("ses-explore-e2e");
    open.injections = explore_injections();
    let mut session = runner.open_session(open).expect("explore 注入 open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "探索首轮".to_owned(),
        })
        .await
        .expect("问题送达");

    let started = session.observations.recv().await.expect("RunStarted");
    let AgentEventKind::RunStarted {
        tools, mcp_servers, ..
    } = &started
    else {
        panic!("首事件应为 RunStarted，实际: {started:?}");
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
        ],
        "explore 轮实际下发面：六工具保序 + 末位 create_explore_note"
    );
    assert!(
        !tools.contains(&"write".to_owned()),
        "explore 工具面不含 write（AC-5 硬约束的接线半边）"
    );
    assert!(mcp_servers.is_empty(), "MCP 恒空");
    drop(session);
    drop(dir);
    drop(store);
}

/// default 注入零专用上下文：`toolset = None`（debug 来源装配缺省）→ 轮内不
/// 铸专用上下文、`RunStarted.tools` 报七名（非 explore 会话零变化，AC-7 接线
/// 半边）。
#[tokio::test]
async fn default注入零专用上下文_runstarted报七名() {
    let (_dir, store) = temp_store("default");
    let runner = SdkRunner::new(complete_config(), None, None, Some(Arc::clone(&store)));

    let mut session = runner.open_session(open_new()).expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "debug 一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    let started = session.observations.recv().await.expect("RunStarted");
    let AgentEventKind::RunStarted { tools, .. } = &started else {
        panic!("首事件应为 RunStarted，实际: {started:?}");
    };
    assert_eq!(
        tools.as_slice(),
        crate::sdk::mount::TOOL_NAMES.as_slice(),
        "default 轮工具面与七通用清单同源同序（含 write，AC-7）"
    );
    assert!(
        !tools.contains(&"create_explore_note".to_owned()),
        "default 轮不追加专用工具"
    );
    drop(session);
}

/// 空配置失败面回归：`EngineConfig::empty()` + 句柄在场 → `open_session` 仍
/// `Err(ConfigMissing)`（配置三件套校验先于泵铸造，新字段不破坏既有失败面）。
#[test]
fn 空配置加句柄open仍config_missing_校验先于泵铸造() {
    let (_dir, store) = temp_store("empty-cfg");
    let runner = SdkRunner::new(EngineConfig::empty(), None, None, Some(Arc::clone(&store)));
    let error = runner
        .open_session(explore_continue_open("ses-empty-cfg"))
        .expect_err("空配置必须 Err");
    let AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    assert!(
        message.contains("api_key") && message.contains("base_url") && message.contains("model"),
        "配置三件套校验照旧先行，实际: {message}"
    );
}

/// explore 注入形态的 Continue open 底座（空会话 id 装载缝 + explore 注入）。
fn explore_continue_open(session_id: &str) -> SessionOpen {
    SessionOpen {
        injections: explore_injections(),
        ..open_continue(session_id)
    }
}

/// 转录装载失败回归（参数化）：句柄在场 + resume loader `Err`（库读取失败）/
/// `None`（会话不存在）→ `ConfigMissing`，失败语义不随新字段漂移
///（counting_loader 替身驱动）。
#[test]
fn 转录装载失败回归_句柄在场loader两形态仍config_missing() {
    let (_dir, store) = temp_store("loader-fail");

    // Err 形态：库读取失败
    let (err_loader, err_calls) = loader(Err("库读取失败".to_owned()));
    let err_runner = SdkRunner::new(
        complete_config(),
        Some(err_loader),
        None,
        Some(Arc::clone(&store)),
    );
    let err_error = err_runner
        .open_session(explore_continue_open("ses-loader-err"))
        .expect_err("loader Err 必须 Err");
    let AgentStartError::ConfigMissing(err_message) = &err_error else {
        panic!("应为 ConfigMissing，实际: {err_error:?}");
    };
    assert!(
        err_message.contains("转录读取失败") && err_message.contains("库读取失败"),
        "Err 成因携原错误记因，实际: {err_message}"
    );

    // None 形态：会话不存在
    let (none_loader, none_calls) = loader(Ok(None));
    let none_runner = SdkRunner::new(
        complete_config(),
        Some(none_loader),
        None,
        Some(Arc::clone(&store)),
    );
    let none_error = none_runner
        .open_session(explore_continue_open("ses-loader-none"))
        .expect_err("loader None 必须 Err");
    let AgentStartError::ConfigMissing(none_message) = &none_error else {
        panic!("应为 ConfigMissing，实际: {none_error:?}");
    };
    assert!(
        none_message.contains("会话不存在"),
        "None 成因（会话缺失）记因，实际: {none_message}"
    );

    assert_eq!(
        err_calls.load(std::sync::atomic::Ordering::Relaxed),
        1,
        "Err 形态装载缝恰调用一次"
    );
    assert_eq!(
        none_calls.load(std::sync::atomic::Ordering::Relaxed),
        1,
        "None 形态装载缝恰调用一次"
    );
}

/// Explore 会话 Continue id 缺席（New 会话形态，生产不可达）：上下文铸
/// `None`、run 照常开跑不 panic（loop 侧「执行上下文未装配」臂的前置半边
/// ——下发面不受影响：definitions 仍按 injections 组装六工具 + 专用工具）。
#[tokio::test]
async fn explore注入new会话continue缺席_上下文none_run照常开跑() {
    let (_dir, store) = temp_store("new-explore");
    let runner = SdkRunner::new(complete_config(), None, None, Some(Arc::clone(&store)));

    // New 会话 + explore 注入 + 句柄在场：生产不可达形态（explore 恒 Continue），
    // 泵 zip(Continue id 缺席) → explore_note = None，run 不 panic
    let mut open = open_new();
    open.injections = explore_injections();
    let mut session = runner
        .open_session(open)
        .expect("New 会话 + explore 注入 open 应成功（不 panic）");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "不可达形态的一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    // 下发面照常：RunStarted.tools 仍为六工具 + create_explore_note（definitions
    // 自 injections 组装，与 explore_note 上下文有无无关）
    let started = session.observations.recv().await.expect("RunStarted");
    let AgentEventKind::RunStarted { tools, .. } = &started else {
        panic!("首事件应为 RunStarted，实际: {started:?}");
    };
    assert!(
        tools.contains(&"create_explore_note".to_owned()) && !tools.contains(&"write".to_owned()),
        "下发面按注入组装（与上下文铸造解耦），实际: {tools:?}"
    );
    // user 密封提示词照常产出（泵链路未因上下文 None 中断）
    let user = session.observations.recv().await.expect("user 密封");
    assert!(
        matches!(&user, AgentEventKind::Message { role, .. } if role == &AgentMessageRole::User),
        "run 照常开跑，实际: {user:?}"
    );
    drop(session);
}

// ---------------------------------------------------------------------------
// 协议 / 上限载荷接线（AC-5 / AC-8 / AC-9 / AC-7）：组装面直断（build_model +
// 两臂 provider 接缝），端点指向本机 discard 端口（恒拒连、不打网络）
// ---------------------------------------------------------------------------

/// anthropic 协议配置底座（端点 discard，模型名按用例覆写）。
fn anthropic_config(high: &str, low: &str) -> EngineConfig {
    EngineConfig {
        protocol: Protocol::Anthropic,
        api_key: "sk-ant-test".to_owned(),
        base_url: "http://127.0.0.1:9/v1".to_owned(),
        model_high: high.to_owned(),
        model_low: low.to_owned(),
    }
}

/// 指定档位的 Continue open 底座（按档窗长 / 按档解析用例的轮级入口）。
fn open_continue_at_level(session_id: &str, level: ModelLevel) -> SessionOpen {
    SessionOpen {
        ctx: SessionCtx {
            model_level: level,
            ..open_continue(session_id).ctx
        },
        ..open_continue(session_id)
    }
}

#[tokio::test]
#[allow(clippy::type_complexity)]
async fn with_max_tokens构造可达且不改变非相关行为() {
    // builder 缝：四参 new（既有调用点零改）+ 旁路上限载荷
    let with_payload =
        SdkRunner::new(complete_config(), None, None, None).with_max_tokens(Some(8192));
    let without_payload = SdkRunner::new(complete_config(), None, None, None);

    // 载荷不改变非相关行为：两条 runner 的启动校验面逐字一致
    let with_error = with_payload
        .open_session(open_continue("ses-payload"))
        .expect_err("无装载缝续会话必须显式失败");
    let without_error = without_payload
        .open_session(open_continue("ses-payload"))
        .expect_err("同口径失败");
    assert_eq!(with_error, without_error, "上限载荷不改变启动校验面");

    // 完整配置 New 会话 open 照常成功（载荷不改变开面）
    drop(
        with_payload
            .open_session(open_new())
            .expect("完整配置 New 会话 open 应成功"),
    );
    // SdkRunner::new 四参调用形态编译可达（36 处零改的编译面锚）
    let _four_args: fn(
        EngineConfig,
        Option<ResumeTranscript>,
        Option<u64>,
        Option<Arc<Store>>,
    ) -> SdkRunner = SdkRunner::new;
}

#[test]
fn min_output_tokens常量逐字为4096且经crate根可达() {
    assert_eq!(MIN_OUTPUT_TOKENS, 4_096, "保存期下限单点逐字 4_096");
    assert_eq!(
        crate::MIN_OUTPUT_TOKENS,
        MIN_OUTPUT_TOKENS,
        "经 crate 根再导出同一常量（保存期与引擎同一门槛，无第二套字面量）"
    );
}

#[test]
fn 双臂组装_openai臂描述面与现状逐字等价() {
    let cfg = complete_config();
    let spec = parse_model_spec(&cfg.model_high).expect("无后缀解析成功");
    let (model, _) = build_model(&cfg, &spec, None, None);

    assert_eq!(model.name(), "openai", "openai 臂 provider 描述名逐字");
    assert_eq!(
        model.id(),
        Some("rig-test-model-high"),
        "openai 臂 id = 模型名原文（无后缀零改写）"
    );

    // 带 `[1m]` 后缀的 openai 档：裸名下发（本地窗长仍取 1M，但不发 beta）
    let suffixed = parse_model_spec("gpt-4o[1m]").expect("后缀解析成功");
    let (model, _) = build_model(&cfg, &suffixed, Some(8192), None);
    assert_eq!(model.name(), "openai");
    assert_eq!(model.id(), Some("gpt-4o"), "openai 臂下发裸名");
}

#[test]
fn 双臂组装_anthropic臂描述名为anthropic且id为裸名() {
    let cfg = anthropic_config("claude-sonnet-4-5[1m]", "claude-haiku-4-5");
    let spec = parse_model_spec(&cfg.model_high).expect("后缀解析成功");
    let (model, _) = build_model(&cfg, &spec, None, None);

    assert_eq!(
        model.name(),
        "anthropic",
        "anthropic 臂 provider 描述名逐字"
    );
    assert_eq!(
        model.id(),
        Some("claude-sonnet-4-5"),
        "anthropic 臂 id = 裸名（后缀已剥离，反映实际发送）"
    );

    // 两臂同型：同一变量位接受两臂产物（编译期锚，loop 零改动可消费）
    let openai_spec = parse_model_spec("gpt-4o").expect("无后缀解析成功");
    let arms: [DynModel<Completion>; 2] = [
        build_model(&complete_config(), &openai_spec, None, None).0,
        build_model(&cfg, &spec, None, None).0,
    ];
    assert_eq!(arms[0].name(), "openai");
    assert_eq!(arms[1].name(), "anthropic");
}

#[test]
fn anthropic臂显式开启自动前缀缓存_openai臂不追加任何缓存参数() {
    // anthropic 臂：wire 装配期即开 `automatic_caching`——请求体据此带
    // top-level `cache_control`，缓存命中不再依赖网关自发行为
    let cfg = anthropic_config("claude-sonnet-4-5", "claude-haiku-4-5");
    let spec = parse_model_spec(&cfg.model_high).expect("无后缀解析成功");
    let provider = anthropic_provider(&cfg, &spec);
    let wire = provider.client().completion(&spec.name);
    assert!(
        !wire.wire.automatic_caching,
        "前置自检：rig 缺省未开自动缓存（本改动的前提）"
    );
    let wired = with_prompt_cache(wire);
    assert!(
        wired.wire.automatic_caching,
        "anthropic 臂经 with_prompt_cache 开启 top-level cache_control"
    );
    assert!(
        !wired.wire.prompt_caching,
        "手动断点形态不启用（只开自动档，避免两套断点策略并存）"
    );

    // openai 臂无缓存装配概念（协议面无此字段，此处只锚组装不被污染）
    let openai_spec = parse_model_spec("gpt-4o").expect("无后缀解析成功");
    let (model, _) = build_model(&complete_config(), &openai_spec, None, None);
    assert_eq!(model.name(), "openai", "openai 臂组装路径零改动");
}

#[test]
fn base_url归一化_anthropic三形态不产生重复版本段() {
    // 三形态（裸域 / 带 /v1 / 带 /v1/messages）归一化后均无版本段后缀
    for raw in [
        "https://api.anthropic.com",
        "https://api.anthropic.com/v1",
        "https://api.anthropic.com/v1/messages",
    ] {
        let cfg = EngineConfig {
            protocol: Protocol::Anthropic,
            base_url: raw.to_owned(),
            ..anthropic_config("claude-x", "claude-y")
        };
        let provider = anthropic_provider(&cfg, &parse_model_spec("claude-x").expect("解析成功"));
        assert_eq!(
            provider.base_url, "https://api.anthropic.com",
            "{raw} 归一化后不产生重复版本段（rig 拼 /v1/messages）"
        );
        assert!(
            !provider.base_url.ends_with("/v1"),
            "{raw} 归一化后不带版本段，实际: {}",
            provider.base_url
        );
    }
}

#[test]
fn base_url归一化_openai臂保持原样拼接() {
    // openai 契约要求含版本段：引擎不改写（逐字等价现状）
    for raw in [
        "http://127.0.0.1:9/v1",
        "https://api.example.com/v1",
        "https://gateway.example.com/openai/v1",
    ] {
        let cfg = EngineConfig {
            base_url: raw.to_owned(),
            ..complete_config()
        };
        assert_eq!(
            openai_provider(&cfg).base_url,
            raw,
            "{raw} openai 臂 base_url 原样承接"
        );
    }
    // 尾部斜杠同样原样（引擎不加不减）
    let cfg = EngineConfig {
        base_url: "https://api.example.com/v1/".to_owned(),
        ..complete_config()
    };
    assert_eq!(
        openai_provider(&cfg).base_url,
        "https://api.example.com/v1/"
    );
}

#[tokio::test]
async fn 裸名上报_runstarted报裸名而非配置原文() {
    let cfg = anthropic_config("claude-x[1m]", "claude-y");
    let runner = SdkRunner::new(cfg.clone(), None, None, None);
    let mut session = runner.open_session(open_new()).expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "裸名上报一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    let started = session.observations.recv().await.expect("RunStarted");
    let AgentEventKind::RunStarted { model, .. } = &started else {
        panic!("首事件应为 RunStarted，实际: {started:?}");
    };
    assert_eq!(
        model.as_deref(),
        Some("claude-x"),
        "RunStarted.model 报裸名（反映实际发送，后缀不随请求下发）"
    );
    assert_ne!(
        model.as_deref(),
        Some(cfg.model_high.as_str()),
        "上报值不是配置原文"
    );
    drop(session);
}

#[test]
fn 输出上限取值链_显式优先_名单内保留官方值_名单外按窗长分档推导() {
    // rig 名单内模型的官方默认值（claude-opus-4* / claude-sonnet-4* /
    // claude-haiku-4-5 走 64_000）
    let rig_default_of = |model: &str| {
        let provider = AnthropicConfig::new("k").with_base_url("http://127.0.0.1:9/v1");
        provider.client().completion(model).wire.default_max_tokens
    };

    // ① provider 显式值优先（不被 rig 官方值覆盖，也不被窗长推导覆盖）
    let in_list = rig_default_of("claude-opus-4-1");
    assert_eq!(in_list, Some(64_000), "名单内模型有 rig 官方默认值");
    for window in [None, Some(1_000_000)] {
        assert_eq!(
            resolve_output_tokens(Some(8192), in_list, window),
            8192,
            "显式值优先（MUST NOT 被官方默认值或窗长推导覆盖），window={window:?}"
        );
    }

    // ② None + 名单内：保留 rig 官方值（不降级，窗长不参与）
    for (model, expected) in [
        ("claude-opus-4-1", 64_000),
        ("claude-sonnet-4-5", 64_000),
        ("claude-haiku-4-5", 64_000),
        ("claude-sonnet-4-6", 128_000),
    ] {
        for window in [None, Some(1_000_000)] {
            assert_eq!(
                resolve_output_tokens(None, rig_default_of(model), window),
                expected,
                "{model} 名单内保留官方默认值（窗长 {window:?} 不参与）"
            );
        }
    }

    // ③ None + 名单外（老代 / 第三方网关名）：按标称窗长分档推导
    for out_of_list in ["claude-3-5-sonnet-20241022", "my-gateway-model-v2"] {
        let rig_default = rig_default_of(out_of_list);
        assert_eq!(rig_default, None, "{out_of_list} 不在 rig 名单内");
        assert_eq!(
            resolve_output_tokens(None, rig_default, None),
            32_000,
            "{out_of_list} 未配置窗长 → 128K 缺省档 32_000（不再触发编码期 max_tokens must be set）"
        );
        assert_eq!(
            resolve_output_tokens(None, rig_default, Some(1_000_000)),
            64_000,
            "{out_of_list} 1M 窗长 → 封顶档 64_000"
        );
    }

    // 门面零下限校验：极小值原样作为 wire 默认值（拒面在命令层）
    assert_eq!(
        resolve_output_tokens(Some(0), None, None),
        0,
        "Some(0) 原样透传"
    );
    assert_eq!(
        resolve_output_tokens(Some(u64::MAX), None, None),
        u64::MAX,
        "u64::MAX 原样透传（引擎不做上限校验）"
    );

    // anthropic 臂构造不 panic（上限写入 wire 的接线面）
    let cfg = anthropic_config("claude-x", "claude-y");
    let spec = parse_model_spec("claude-x").expect("解析成功");
    for max_tokens in [None, Some(0), Some(4096), Some(u64::MAX)] {
        assert_eq!(
            build_model(&cfg, &spec, max_tokens, None).0.name(),
            "anthropic",
            "上限载荷 {max_tokens:?} 下臂构造可达"
        );
    }
}

/// 分档推导边界逐值（左闭右开；128K 档与既往 `32_000` 兜底逐字相同）。
#[test]
fn 输出上限分档推导_边界逐值锚定() {
    for (window, expected) in [
        (1u64, 4_096),
        (32_767, 4_096),
        (32_768, 16_384),
        (131_071, 16_384),
        (131_072, 32_000),
        (262_143, 32_000),
        (262_144, 48_000),
        (524_287, 48_000),
        (524_288, 64_000),
        (u64::MAX, 64_000),
    ] {
        assert_eq!(
            derive_output_tokens(Some(window)),
            expected,
            "窗长 {window} 应落 {expected} 档"
        );
    }
    // 未配置（None）与 0 同落 128K 缺省档——与 `ContextDefense::resolve` 的
    // 缺省口径同源（0 非合法窗长，两处一致视作未配置）
    assert_eq!(derive_output_tokens(None), 32_000, "None → 128K 缺省档");
    assert_eq!(derive_output_tokens(Some(0)), 32_000, "0 视同未配置");
}

/// 全域不变式：非递减 + 恒不低于保存期下限（`0` 是「未配置」哨兵而非窗长，
/// 不参与单调区间的起点）。
#[test]
fn 输出上限分档推导_单调非减且恒不低于下限() {
    let mut previous = 0;
    for window in (1..2_000_000u64).step_by(997) {
        let derived = derive_output_tokens(Some(window));
        assert!(
            derived >= previous,
            "窗长 {window} 推导值 {derived} 低于前一档 {previous}"
        );
        assert!(
            derived >= MIN_OUTPUT_TOKENS,
            "窗长 {window} 推导值 {derived} 低于下限 {MIN_OUTPUT_TOKENS}"
        );
        previous = derived;
    }
}

/// 装配面：`build_model` 返回的生效输出上限随窗长分档（与写进 wire 的值同源）。
#[test]
fn 装配面_生效输出上限随窗长分档() {
    let cfg = anthropic_config("claude-x", "claude-y");
    let spec = parse_model_spec("claude-x").expect("解析成功");
    let wired = |window: Option<u64>| {
        let (model, output_tokens) = build_model(&cfg, &spec, None, window);
        assert_eq!(model.name(), "anthropic", "anthropic 臂选臂");
        output_tokens
    };
    assert_eq!(
        wired(None),
        Some(32_000),
        "未配置窗长 → 128K 缺省档（逐字回归锚）"
    );
    assert_eq!(wired(Some(1_000_000)), Some(64_000), "1M 窗长 → 封顶档");
    assert_eq!(wired(Some(400_000)), Some(48_000), "[262144, 524288) 档");

    // provider 显式值优先，窗长不干扰
    assert_eq!(
        build_model(&cfg, &spec, Some(8192), Some(1_000_000)).1,
        Some(8192),
        "显式值最高优先"
    );

    // openai 臂：任何窗长都不写 max_tokens（协议自决，第二元恒 None）
    let openai_cfg = complete_config();
    let openai_spec = parse_model_spec(&openai_cfg.model_high).expect("解析成功");
    for window in [None, Some(32_768), Some(1_000_000)] {
        let (model, output_tokens) = build_model(&openai_cfg, &openai_spec, None, window);
        assert_eq!(model.name(), "openai");
        assert_eq!(
            output_tokens, None,
            "openai 臂不写 max_tokens，window={window:?}"
        );
    }
}

/// 名单内 + 大窗长：推导不得覆盖 rig 官方值（权威元数据优先）。
#[test]
fn 装配面_名单内模型大窗长仍取rig官方值() {
    let cfg = anthropic_config("claude-opus-4-1", "claude-haiku-4-5");
    let spec = parse_model_spec(&cfg.model_high).expect("解析成功");
    assert_eq!(
        build_model(&cfg, &spec, None, Some(1_000_000)).1,
        Some(64_000),
        "名单内 opus-4 官方 64_000（不因 1M 窗长推导漂移）"
    );
    assert_eq!(
        build_model(&cfg, &spec, Some(8192), Some(1_000_000)).1,
        Some(8192),
        "显式值仍最高优先"
    );
}

#[test]
fn beta条件发_仅anthropic协议且后缀在场时携1m头() {
    let betas_of = |protocol: Protocol, raw: &str| {
        let cfg = EngineConfig {
            protocol,
            ..anthropic_config(raw, raw)
        };
        let spec = parse_model_spec(raw).expect("解析成功");
        anthropic_provider(&cfg, &spec).betas
    };

    // anthropic + `[1m]` → 发 1M beta
    assert_eq!(
        betas_of(Protocol::Anthropic, "claude-x[1m]"),
        vec![BETA_CONTEXT_1M.to_owned()],
        "anthropic + 后缀 → anthropic-beta 携 1M 标记"
    );
    assert_eq!(BETA_CONTEXT_1M, "context-1m-2025-08-07", "beta 头值逐字");

    // anthropic + 无后缀 → 不发
    assert!(
        betas_of(Protocol::Anthropic, "claude-x").is_empty(),
        "anthropic 无后缀不发 beta"
    );

    // openai + `[1m]` → 不发（本地窗长仍 1M，但不发 beta，R4）
    let openai_suffixed = parse_model_spec("claude-x[1m]").expect("解析成功");
    assert_eq!(
        openai_suffixed.length,
        Some(MILLION_CONTEXT_WINDOW),
        "窗长候选仍在（openai 侧本地防线仍按 1M）"
    );
    assert_eq!(
        build_model(&complete_config(), &openai_suffixed, None, None)
            .0
            .name(),
        "openai",
        "openai 臂选臂不产生 anthropic provider（结构上无 beta 写入点，故不发 beta）"
    );
    // openai + 无后缀 → 不发（同一结构面）
    let openai_plain = parse_model_spec("claude-x").expect("解析成功");
    assert_eq!(
        build_model(&complete_config(), &openai_plain, None, None)
            .0
            .name(),
        "openai"
    );

    // 后缀大小写形态同样命中（判定只认可考表示 spec.length）
    assert_eq!(
        betas_of(Protocol::Anthropic, "claude-x[1M]"),
        vec![BETA_CONTEXT_1M.to_owned()],
        "后缀大小写形态同判"
    );
    // 非 1M 后缀在解析面即拒收，不进 beta 判定
    assert!(
        parse_model_spec("claude-x[2m]").is_err(),
        "非 1M 后缀不产生窗长候选，结构上无法触达 beta 分支"
    );
}

#[test]
fn 模型名边界形态组装不panic且裸名保真() {
    let cfg = anthropic_config("claude-x", "claude-y");
    // 超长（>1000 字符，带 / 不带后缀）/ emoji / \0 / 换行模型名
    let long = format!("{}-模型", "m".repeat(1_500));
    for raw in [
        long.clone(),
        format!("{long}[1m]"),
        "claude-🎉[1m]".to_owned(),
        "claude-🎉".to_owned(),
        "claude-\u{0}-x".to_owned(),
        "claude\nx".to_owned(),
    ] {
        let spec = parse_model_spec(&raw).expect("形态应解析成功");
        let (model, _) = build_model(&cfg, &spec, None, None);
        assert_eq!(model.name(), "anthropic", "模型名 {raw:?} 下臂构造可达");
        assert_eq!(model.id(), Some(spec.name.as_str()), "下发裸名保真");
    }
}

#[tokio::test]
async fn 按档窗长_后缀胜出且两档独立解析() {
    // 同一 runner：high 档带 `[1m]`（1M 窗压过 context_length = 64）→ 无 L2
    // notice；low 档无后缀（回落 64 窗）→ 有 L2 notice
    let (resume, _calls) = loader(Ok(Some(oversized_transcript())));
    let cfg = anthropic_config("claude-x[1m]", "claude-y");
    let runner = SdkRunner::new(cfg, Some(Arc::clone(&resume)), Some(64), None);

    let mut high = runner
        .open_session(open_continue_at_level("ses-tier-high", ModelLevel::High))
        .expect("high 档 open 应成功");
    high.questions
        .send(agent::TurnQuestion {
            prompt: "高档轮".to_owned(),
        })
        .await
        .expect("问题送达");
    let first_high = high.observations.recv().await.expect("首事件");
    assert!(
        matches!(&first_high, AgentEventKind::RunStarted { .. }),
        "1M 窗压过 context_length → 重建史未越 L2，首事件即 RunStarted，实际: {first_high:?}"
    );
    drop(high);

    let mut low = runner
        .open_session(open_continue_at_level("ses-tier-low", ModelLevel::Low))
        .expect("low 档 open 应成功");
    low.questions
        .send(agent::TurnQuestion {
            prompt: "低档轮".to_owned(),
        })
        .await
        .expect("问题送达");
    let first_low = low.observations.recv().await.expect("首事件");
    let AgentEventKind::SystemNotice { subtype, .. } = &first_low else {
        panic!("无后缀档回落 64 窗应触 L2 notice，实际: {first_low:?}");
    };
    assert_eq!(subtype.as_str(), "context_pruned", "低档 L2 剪裁留痕");
    let started = low.observations.recv().await.expect("RunStarted");
    assert!(
        matches!(&started, AgentEventKind::RunStarted { model, .. } if model.as_deref() == Some("claude-y")),
        "低档裸名上报，实际: {started:?}"
    );
    drop(low);
}

#[tokio::test]
async fn 按档窗长_context_length与128k缺省各按档生效() {
    // 无后缀 + context_window = 64：重建史越 L2 → 有 notice
    let (resume, _calls) = loader(Ok(Some(oversized_transcript())));
    let small = SdkRunner::new(complete_config(), Some(resume), Some(64), None);
    let mut session = small
        .open_session(open_continue("ses-window-64"))
        .expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "小窗轮".to_owned(),
        })
        .await
        .expect("问题送达");
    assert!(
        matches!(
            session.observations.recv().await.expect("首事件"),
            AgentEventKind::SystemNotice { .. }
        ),
        "context_length = 64 档防线生效（L2 先行剪裁）"
    );
    drop(session);

    // 无后缀 + context_window 缺席 / Some(0)：128K 缺省标称窗 → 生效 78_643
    // → L2 水位 58_982，重建史（约 75k）越线剪裁
    for window in [None, Some(0)] {
        let (resume, _calls) = loader(Ok(Some(oversized_transcript())));
        let default_window = SdkRunner::new(complete_config(), Some(resume), window, None);
        let mut session = default_window
            .open_session(open_continue("ses-window-default"))
            .expect("open 应成功");
        session
            .questions
            .send(agent::TurnQuestion {
                prompt: "缺省窗轮".to_owned(),
            })
            .await
            .expect("问题送达");
        let first = session.observations.recv().await.expect("首事件");
        assert!(
            matches!(&first, AgentEventKind::SystemNotice { .. }),
            "窗长 {window:?} 走 128K 缺省（生效窗 60% → L2 越线），实际: {first:?}"
        );
        drop(session);
    }

    // high / low 各带后缀形态：两档窗长各自独立（两档 1M 值互不串档）
    let (resume, _calls) = loader(Ok(Some(oversized_transcript())));
    let both_suffixed = EngineConfig {
        model_high: "claude-x[1m]".to_owned(),
        model_low: "claude-y[1M]".to_owned(),
        ..complete_config()
    };
    let runner = SdkRunner::new(both_suffixed, Some(resume), Some(64), None);
    for level in [ModelLevel::High, ModelLevel::Low] {
        let mut session = runner
            .open_session(open_continue_at_level("ses-both-suffixed", level))
            .expect("open 应成功");
        session
            .questions
            .send(agent::TurnQuestion {
                prompt: "双后缀轮".to_owned(),
            })
            .await
            .expect("问题送达");
        let first = session.observations.recv().await.expect("首事件");
        assert!(
            matches!(&first, AgentEventKind::RunStarted { .. }),
            "{level:?} 档 1M 后缀覆盖 context_length（无 L2 notice），实际: {first:?}"
        );
        drop(session);
    }
}

#[tokio::test]
async fn 非法后缀启动失败_逐档解析且不panic() {
    // high 档非法：Err 携档位名与 ModelSpecError 原文，不产事件
    let cfg = EngineConfig {
        model_high: "x[2m]".to_owned(),
        ..complete_config()
    };
    let error = SdkRunner::new(cfg, None, None, None)
        .open_session(open_new())
        .expect_err("非法后缀必须显式失败");
    let AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    assert!(
        message.contains("model_high") && message.contains("x[2m]"),
        "文案含档位名与模型名原文，实际: {message}"
    );
    assert!(
        message.contains("模型名后缀非法"),
        "文案含 ModelSpecError 原文，实际: {message}"
    );

    // low 档非法：低档轮显式失败，高档轮照常
    let cfg = EngineConfig {
        model_low: "x[1m]y".to_owned(),
        ..complete_config()
    };
    let runner = SdkRunner::new(cfg, None, None, None);
    let error = runner
        .open_session(open_new_at_level(ModelLevel::Low))
        .expect_err("低档非法后缀必须显式失败");
    let AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    assert!(
        message.contains("model_low") && message.contains("x[1m]y"),
        "低档成因逐字，实际: {message}"
    );
    drop(
        runner
            .open_session(open_new_at_level(ModelLevel::High))
            .expect("高档无非法后缀，照常 open"),
    );
}

#[test]
fn 空模型名既有路径_配置校验先于后缀解析() {
    // 空名不进入 parse 分支：仍是既有三件套缺失文案（不含后缀错误）
    let cfg = EngineConfig {
        model_high: String::new(),
        ..complete_config()
    };
    for window in [None, Some(200_000)] {
        let error = SdkRunner::new(cfg.clone(), None, window, None)
            .open_session(open_new_at_level(ModelLevel::High))
            .expect_err("空模型名必须 Err");
        let AgentStartError::ConfigMissing(message) = &error else {
            panic!("应为 ConfigMissing，实际: {error:?}");
        };
        assert!(
            message.contains("model_high"),
            "空名走既有配置缺失成因，实际: {message}"
        );
        assert!(
            !message.contains("后缀"),
            "空名不产生后缀错误（校验先于 parse），实际: {message}"
        );
    }
}

#[tokio::test]
async fn 引擎三模块链路_裸名与窗长与上限一次装配不打架() {
    // 入口 = open_session：model_spec（解析）+ context（按档防线）+ 双臂
    // build_model（上限载荷）三面同源、单次装配
    let (resume, _calls) = loader(Ok(Some(oversized_transcript())));
    let cfg = anthropic_config("claude-x[1m]", "claude-y");
    let runner =
        SdkRunner::new(cfg.clone(), Some(resume), Some(64), None).with_max_tokens(Some(8192));
    let mut session = runner
        .open_session(open_continue("ses-combined"))
        .expect("三模块链路 open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "三模块链路一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    // 裸名上报 + 1M 窗压过 context_length（无 L2 notice）同一装配产物
    let first = session.observations.recv().await.expect("首事件");
    let AgentEventKind::RunStarted { model, .. } = &first else {
        panic!("三面同源装配下首事件应为 RunStarted，实际: {first:?}");
    };
    assert_eq!(model.as_deref(), Some("claude-x"), "裸名上报（后缀剥离）");
    // 上限载荷经同一 runner 携带（组装面直断的旁路半边）
    let spec = parse_model_spec(&cfg.model_high).expect("解析成功");
    assert_eq!(
        build_model(&cfg, &spec, Some(8192), None).0.name(),
        "anthropic",
        "同一配置上限载荷下臂构造可达"
    );
    drop(session);
}

// ---------------------------------------------------------------------------
// 主仓 root 注入缝（with_workspace_root：写入保护规则装配的根）
//
// 观测边界：`session_pump` / `PumpPayload` 为私有面，且本装置 provider 指向
// discard 端点（无真实模型脚本注入缝），故本节只断言 runner 侧可观测面——
// 构造 / 链式 / 失败面 / 事件序零变；判定行为由 `protect` 模块与 `loop_test`
// 的闸门用例承接。
// ---------------------------------------------------------------------------

/// 主仓 root 临时目录装置（可含真实配置文件）。
fn workspace_root(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("sdk-runner-root-{tag}-"))
        .tempdir()
        .expect("创建临时目录失败")
}

/// 打开 New 会话并取首事件（RunStarted 先于模型 IO，可观察）。
async fn first_event_of(runner: &SdkRunner) -> AgentEventKind {
    let mut session = runner
        .open_session(open_new())
        .expect("注入 root 后 open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "root 注入一轮".to_owned(),
        })
        .await
        .expect("问题送达");
    let started = session.observations.recv().await.expect("RunStarted");
    drop(session);
    started
}

#[tokio::test]
async fn with_workspace_root链式构造两序均可达且open成功() {
    let dir = workspace_root("chain");
    // 序 A：上限 → root
    let forward = SdkRunner::new(complete_config(), None, None, None)
        .with_max_tokens(Some(4_096))
        .with_workspace_root(dir.path().to_path_buf());
    drop(forward.open_session(open_new()).expect("序 A open 应成功"));

    // 序 B：root → 上限（builder 全序可换）
    let backward = SdkRunner::new(complete_config(), None, None, None)
        .with_workspace_root(dir.path().to_path_buf())
        .with_max_tokens(Some(4_096));
    drop(backward.open_session(open_new()).expect("序 B open 应成功"));
}

#[tokio::test]
async fn with_workspace_root未注入零变化_runstarted与清单同序且失败面不变() {
    use crate::sdk::mount::TOOL_NAMES;

    let runner = SdkRunner::new(complete_config(), None, None, None);
    let started = first_event_of(&runner).await;
    let AgentEventKind::RunStarted { tools, .. } = &started else {
        panic!("首事件应为 RunStarted，实际: {started:?}");
    };
    assert_eq!(
        tools.as_slice(),
        TOOL_NAMES.as_slice(),
        "未注入 root 时下发面与既有口径同源同序"
    );

    // 无装载缝的 Continue 失败面逐字不变
    let error = runner
        .open_session(open_continue("ses-protect-uninjected"))
        .expect_err("无装载缝续会话必须显式失败");
    assert!(
        matches!(error, AgentStartError::ConfigMissing(_)),
        "缺省 root 不改变既有失败面，实际: {error:?}"
    );
}

#[tokio::test]
async fn with_workspace_root边界形态不panic且首事件照常() {
    let long_root = PathBuf::from(format!("{}/中文🚀", "长".repeat(600)));
    let cases = [
        PathBuf::new(),
        PathBuf::from("D:/__not_exists__/sdk-protect-root"),
        long_root,
    ];
    for root in cases {
        let runner =
            SdkRunner::new(complete_config(), None, None, None).with_workspace_root(root.clone());
        let started = first_event_of(&runner).await;
        assert!(
            matches!(&started, AgentEventKind::RunStarted { .. }),
            "root 形态 {:?} 下首事件仍为 RunStarted",
            root
        );
    }
    // 含中文与 emoji 的真实目录（存在形态）
    let dir = workspace_root("emoji");
    let runner = SdkRunner::new(complete_config(), None, None, None)
        .with_workspace_root(dir.path().to_path_buf());
    assert!(matches!(
        first_event_of(&runner).await,
        AgentEventKind::RunStarted { .. }
    ));
}

#[tokio::test]
async fn with_workspace_root与session_ctx双根并存不panic() {
    let main_root = workspace_root("dual-main");
    let worktree = workspace_root("dual-worktree");
    let runner = SdkRunner::new(complete_config(), None, None, None)
        .with_workspace_root(main_root.path().to_path_buf());

    let mut open = open_new();
    open.ctx.workspace_root = worktree.path().to_path_buf();
    let mut session = runner.open_session(open).expect("双根并存 open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "双根一轮".to_owned(),
        })
        .await
        .expect("问题送达");
    let started = session.observations.recv().await.expect("RunStarted");
    drop(session);

    let single = first_event_of(&SdkRunner::new(complete_config(), None, None, None)).await;
    let (
        AgentEventKind::RunStarted {
            tools: dual_tools, ..
        },
        AgentEventKind::RunStarted {
            tools: single_tools,
            ..
        },
    ) = (&started, &single)
    else {
        panic!("两形态首事件均应为 RunStarted");
    };
    assert_eq!(
        dual_tools, single_tools,
        "两根并存不改动 RunStarted 事件面（载荷在不可见面）"
    );
}

#[test]
fn with_workspace_root空配置失败面不漂移() {
    let dir = workspace_root("empty-config");
    let runner = SdkRunner::new(EngineConfig::empty(), None, None, None)
        .with_workspace_root(dir.path().to_path_buf());
    let error = match runner.open_session(open_new()) {
        Err(error) => error,
        Ok(_) => panic!("空配置必须显式失败"),
    };
    let AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    for field in ["api_key", "base_url", "model"] {
        assert!(
            message.contains(field),
            "失败面文案含缺失字段名 {field}，实际: {message}"
        );
    }
}

#[tokio::test]
async fn with_workspace_root与未注入的事件面逐字段相等() {
    let dir = workspace_root("equivalent");
    let injected = SdkRunner::new(complete_config(), None, None, None)
        .with_workspace_root(dir.path().to_path_buf());
    let plain = SdkRunner::new(complete_config(), None, None, None);

    let injected_event = first_event_of(&injected).await;
    let plain_event = first_event_of(&plain).await;
    let (
        AgentEventKind::RunStarted {
            model: injected_model,
            tools: injected_tools,
            mcp_servers: injected_mcp,
            ..
        },
        AgentEventKind::RunStarted {
            model: plain_model,
            tools: plain_tools,
            mcp_servers: plain_mcp,
            ..
        },
    ) = (&injected_event, &plain_event)
    else {
        panic!("两形态首事件均应为 RunStarted");
    };
    assert_eq!(injected_model, plain_model, "档位来源字段相等");
    assert_eq!(injected_tools, plain_tools, "工具下发面相等");
    assert_eq!(injected_mcp, plain_mcp, "MCP 面相等");
}

#[tokio::test]
async fn with_workspace_root每run装配_两次open事件面一致() {
    let dir = workspace_root("per-run");
    let runner = SdkRunner::new(complete_config(), None, None, None)
        .with_workspace_root(dir.path().to_path_buf());
    let first = first_event_of(&runner).await;
    let second = first_event_of(&runner).await;
    let (
        AgentEventKind::RunStarted {
            tools: first_tools, ..
        },
        AgentEventKind::RunStarted {
            tools: second_tools,
            ..
        },
    ) = (&first, &second)
    else {
        panic!("两 run 首事件均应为 RunStarted");
    };
    assert_eq!(
        first_tools, second_tools,
        "装配在起播时发生且每 run 一份（事件面一致）"
    );
}

// ---------------------------------------------------------------------------
// web_search 开关旁路载荷（AC-8 后半）：builder 缝、new 缺省关、泵启动日志可考
//
// 请求级形状（`additional_params.tools`）在 `loop_test.rs` 断言（AC-3 唯一观测
// 面）；门面载荷透传在 `crate::lib_test` 断言（门面私有字段可考）。runner 层以
// **泵启动日志**的 `web_search=…` 列为传递可考点（与 `protocol=` / `window=` /
// `raw=` 同列），不为测试提升 `session_pump` / 私有字段的可见性。
// ---------------------------------------------------------------------------

/// 起一轮泵并取回该轮的泵启动日志行。
///
/// 锚定方式：`RunStarted.session_id` 与泵启动日志的 `session=` 同源同值，故可在
/// 同进程并行用例写入的众多「泵启动」行中精确取回本用例那一行。
async fn pump_start_line(runner: &SdkRunner) -> String {
    pump_line_with(runner, open_new()).await
}

/// 起一轮泵（open 入参可指定档位）并取回该轮的泵启动日志行：档位分发用例
/// （`effort=` 按 `High` / `Low` 取档）经 `open_new_at_level` 驱动。
async fn pump_line_with(runner: &SdkRunner, open: SessionOpen) -> String {
    // 先取共享日志目录（取值即 init）：泵的启动行写在 RunStarted 之先，未 init
    // 时写入静默丢弃——故 init 必须前置于 open_session
    crate::sdk::log_test::engine_log_dir();
    let mut session = runner.open_session(open).expect("New 会话 open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "泵启动日志一轮".to_owned(),
        })
        .await
        .expect("问题送达");
    let started = session.observations.recv().await.expect("首事件");
    let AgentEventKind::RunStarted { session_id, .. } = &started else {
        panic!("首事件应为 RunStarted，实际: {started:?}");
    };
    let session_id = session_id.clone().expect("RunStarted 应上报引擎侧会话 id");
    drop(session);

    // 泵启动日志写于 RunStarted 之前（同任务同序）；轮询只兜文件可见性
    let needle = format!("泵启动 session={session_id} ");
    // 命中判据要求**整行已落盘**（末列 ` raw=` 在场）：写侧多段 syscall，半行
    // 读回会让下游列面取值缺列——轮询到整行可见再取
    let content = crate::sdk::log_test::read_engine_log_until(|content| {
        content
            .lines()
            .any(|line| line.contains(&needle) && line.contains(" raw="))
    });
    let line = content
        .lines()
        .find(|line| line.contains(&needle) && line.contains(" raw="))
        .unwrap_or_else(|| panic!("泵启动日志行应在场，实际日志: {content}"));
    // 只取本行自有片段：写侧 `writeln!` 分片 syscall，并发用例的碎片可能拼在本行
    // 首尾；`泵启动 session=…` 之后直到行尾是本行连续写入（`raw=` 之后仍可能夹带
    // 尾随碎片，故下游判据只取前四列）。
    let start = line.find(&needle).expect("命中判据已保证 needle 在场");
    line[start..].to_owned()
}

#[tokio::test]
#[allow(clippy::type_complexity)]
async fn with_web_search开关经泵启动日志两态可考() {
    for (payload, expected) in [(true, "web_search=true"), (false, "web_search=false")] {
        // builder 缝：四参 new（既有调用点零改）+ 旁路开关
        let runner = SdkRunner::new(complete_config(), None, None, None).with_web_search(payload);
        let line = pump_start_line(&runner).await;
        assert!(
            line.contains(expected),
            "web_search={payload} 应原样进泵启动日志，实际: {line}"
        );
        // 与既有诊断列同列（同一行内并列）
        for column in ["protocol=", "window=", "max_tokens=", "raw="] {
            assert!(line.contains(column), "应与 {column} 同列，实际: {line}");
        }
        assert!(
            line.contains("model=rig-test-model-high"),
            "该档裸名同列，实际: {line}"
        );
    }

    // 四参 new 调用形态编译可达（既有调用点零改的编译面锚）
    let _four_args: fn(
        EngineConfig,
        Option<ResumeTranscript>,
        Option<u64>,
        Option<Arc<Store>>,
    ) -> SdkRunner = SdkRunner::new;
}

#[tokio::test]
async fn 未装配web_search缺省关且与显式关等价() {
    // 未装配（裸四参 new）与显式 `.with_web_search(false)`：同一日志与事件面
    let unset = pump_start_line(&SdkRunner::new(complete_config(), None, None, None)).await;
    let explicit_off = pump_start_line(
        &SdkRunner::new(complete_config(), None, None, None).with_web_search(false),
    )
    .await;
    for (label, line) in [("未装配", &unset), ("显式关", &explicit_off)] {
        assert!(
            line.contains("web_search=false"),
            "{label}：缺省即关（bool 非 Option，无三态歧义），实际: {line}"
        );
    }
    // 除会话 id 外逐字同形（同一装配口径的两态）
    let columns = |line: &str| -> Vec<String> {
        let mut cursor = 0usize;
        ["protocol=", "model=", "window=", "web_search="]
            .into_iter()
            .map(|key| {
                let offset = line[cursor..]
                    .find(key)
                    .unwrap_or_else(|| panic!("泵启动日志应含 {key}，实际: {line}"));
                let start = cursor + offset;
                let end = line[start..]
                    .find(char::is_whitespace)
                    .map_or(line.len(), |index| start + index);
                cursor = end;
                line[start..end].to_owned()
            })
            .collect()
    };
    assert_eq!(
        columns(&unset),
        columns(&explicit_off),
        "两态日志前四列（protocol / model / window / web_search）逐列同形"
    );

    // 启动校验面同样等价（开关不参与 `is_complete` 判定）
    assert_eq!(
        SdkRunner::new(complete_config(), None, None, None)
            .open_session(open_continue("ses-web-search-default"))
            .expect_err("无装载缝续会话必须显式失败")
            .to_string(),
        SdkRunner::new(complete_config(), None, None, None)
            .with_web_search(false)
            .open_session(open_continue("ses-web-search-default"))
            .expect_err("同口径失败")
            .to_string(),
        "未装配 = 显式关（行为与错误面一致）"
    );
}

#[tokio::test]
async fn 泵启动日志max_tokens列随生效窗长分档且openai臂记短横() {
    // anthropic + 未配置窗长 → 128K 缺省档 32000
    let default_anthropic = pump_start_line(&SdkRunner::new(
        anthropic_config("claude-x", "claude-y"),
        None,
        None,
        None,
    ))
    .await;
    assert!(
        default_anthropic.contains("max_tokens=32000"),
        "未配置窗长 → 32000，实际: {default_anthropic}"
    );

    // anthropic + 1M 窗长（后缀定档）→ 封顶档 64000
    let million = pump_start_line(&SdkRunner::new(
        anthropic_config("claude-x[1m]", "claude-y"),
        None,
        None,
        None,
    ))
    .await;
    assert!(
        million.contains("max_tokens=64000"),
        "1M 窗长 → 64000，实际: {million}"
    );
    assert!(
        million.contains("window=409600"),
        "同源窗长列仍报防线生效值（40 万 token 封顶），实际: {million}"
    );

    // openai 协议不写该字段 → 记 `-`（列仍在，供对列排障）
    let openai_line = pump_start_line(&SdkRunner::new(
        complete_config(),
        None,
        Some(1_000_000),
        None,
    ))
    .await;
    assert!(
        openai_line.contains("max_tokens=-"),
        "openai 臂不写 max_tokens，实际: {openai_line}"
    );
}

#[tokio::test]
async fn 重复装配后者覆盖且三旁路载荷任意序链不打架() {
    // 同字段重复调用：后者覆盖、无累积
    let on_then_off = pump_start_line(
        &SdkRunner::new(complete_config(), None, None, None)
            .with_web_search(true)
            .with_web_search(false),
    )
    .await;
    assert!(
        on_then_off.contains("web_search=false"),
        "后者覆盖（true → false），实际: {on_then_off}"
    );
    let off_then_on = pump_start_line(
        &SdkRunner::new(complete_config(), None, None, None)
            .with_web_search(false)
            .with_web_search(true),
    )
    .await;
    assert!(
        off_then_on.contains("web_search=true"),
        "反向链同理（false → true），实际: {off_then_on}"
    );

    // 三载荷序链：`with_context_window`（new 参）/ `with_max_tokens` /
    // `with_web_search` 任意顺序 → 各自保真、互不覆盖
    let forward = SdkRunner::new(complete_config(), None, Some(200_000), None)
        .with_max_tokens(Some(8192))
        .with_web_search(true);
    let backward = SdkRunner::new(complete_config(), None, Some(200_000), None)
        .with_web_search(true)
        .with_max_tokens(Some(8192));
    for (label, line) in [
        ("先上限后开关", pump_start_line(&forward).await),
        ("先开关后上限", pump_start_line(&backward).await),
    ] {
        assert!(
            line.contains("web_search=true"),
            "{label}：开关被他载荷覆盖，实际: {line}"
        );
        assert!(
            line.contains("window=120000"),
            "{label}：窗长载荷保真（200000 标称窗按 60% 折算为 120000），实际: {line}"
        );
    }
}

#[tokio::test]
async fn 启动失败面不被web_search开关改写() {
    // 空配置（缺 api_key / base_url / 模型档）+ 开关开 → 仍为 config_missing
    let with_switch = SdkRunner::new(EngineConfig::empty(), None, None, None).with_web_search(true);
    let without_switch = SdkRunner::new(EngineConfig::empty(), None, None, None);

    let error = with_switch
        .open_session(open_continue("ses-web-search-missing"))
        .expect_err("空配置必须显式失败");
    let AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    for field in ["api_key", "base_url", "model"] {
        assert!(
            message.contains(field),
            "成因集逐字为既有三档（缺 {field}），实际: {message}"
        );
    }
    assert_eq!(
        error.to_string(),
        without_switch
            .open_session(open_continue("ses-web-search-missing"))
            .expect_err("同口径失败")
            .to_string(),
        "错误文案与未装配时逐字一致（开关不参与 is_complete 判定、不吞启动错误）"
    );
}

// ---------------------------------------------------------------------------
// archi 注入面（名字清单含两 archi 名）：下发面组装 + 与 `mount::definitions` 单源
//
// 观测口径：per-turn 铸造已单点化为 `runner::mint_archi_context(names, root)`
// （`session_pump` 唯一调用处，入参即 `open.injections.tools` +
// `open.ctx.workspace_root`）⇒ 铸造条件（含任一 archi 名 → `Some(ctx)`，否则
// `None`）与 root 传递（工具结果只取自该 root 下模型，换 root 即换内容）在本
// 文件直断；`session_pump` 仍为私有面、`ArchiContext.root` 仍为私有字段，不为
// 测试提升可见性。loop 侧路由 / 整轮执行由 `sdk/loop_test.rs` 承接，
// `RunStarted.tools` 按名字清单组装、与 `mount::definitions` 逐名同源、两专用
// 上下文（explore / archi）互不串道亦在本节断言。
// ---------------------------------------------------------------------------

/// archi 注入底座（两工具名按位；七工具名底座不变）。
fn archi_injections(module: bool, search: bool) -> SessionInjections {
    let mut names: Vec<String> = crate::sdk::mount::TOOL_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    if module {
        names.push(crate::sdk::mount::ARCHI_MODULE_TOOL.to_owned());
    }
    if search {
        names.push(crate::sdk::mount::ARCHI_SEARCH_TOOL.to_owned());
    }
    SessionInjections {
        tools: Some(names),
        ..SessionInjections::default()
    }
}

/// 携注入面与会话根的 open 入参（root 即 archi 上下文 per-turn 铸造的原料）。
fn open_with_injections(injections: SessionInjections, root: PathBuf) -> SessionOpen {
    SessionOpen {
        injections,
        ctx: SessionCtx {
            workspace_root: root,
            ..open_new().ctx
        },
        ..open_new()
    }
}

/// 起一轮泵并取 `RunStarted.tools`（RunStarted 先于模型 IO，可观察）。
async fn run_started_tools(runner: &SdkRunner, open: SessionOpen) -> Vec<String> {
    let mut session = runner.open_session(open).expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "工具面一轮".to_owned(),
        })
        .await
        .expect("问题送达");
    let started = session.observations.recv().await.expect("RunStarted");
    let AgentEventKind::RunStarted { tools, .. } = &started else {
        panic!("首事件应为 RunStarted，实际: {started:?}");
    };
    let tools = tools.clone();
    drop(session);
    tools
}

/// per-turn 铸造（正向，表驱动布尔位组合）：`injections.toolset = Some(Archi
/// { module, search })` → 起播后下发面 = 七通用工具（`TOOL_NAMES` 序）+ 按位
/// 追加的 archi 工具（尾追加）——注入面经泵进入 `definitions` 单源。
#[tokio::test]
async fn archi注入起播runstarted按位追加专用工具() {
    use crate::sdk::mount::{ARCHI_MODULE_TOOL, ARCHI_SEARCH_TOOL, TOOL_NAMES};

    struct Case {
        module: bool,
        search: bool,
        appended: Vec<&'static str>,
    }
    let cases = [
        Case {
            module: true,
            search: true,
            appended: vec![ARCHI_MODULE_TOOL, ARCHI_SEARCH_TOOL],
        },
        Case {
            module: true,
            search: false,
            appended: vec![ARCHI_MODULE_TOOL],
        },
        Case {
            module: false,
            search: true,
            appended: vec![ARCHI_SEARCH_TOOL],
        },
    ];
    for Case {
        module,
        search,
        appended,
    } in cases
    {
        let dir = workspace_root("archi-tools");
        let runner = SdkRunner::new(complete_config(), None, None, None);
        let tools = run_started_tools(
            &runner,
            open_with_injections(archi_injections(module, search), dir.path().to_path_buf()),
        )
        .await;

        let mut expected: Vec<String> = TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect();
        expected.extend(appended.into_iter().map(str::to_owned));
        assert_eq!(
            tools, expected,
            "{{module: {module}, search: {search}}}: 七通用工具保序 + 按位专用工具尾追加"
        );
    }
}

/// `RunStarted.tools` 一致性（正向）：archi 会话的下发面与
/// `tools::definitions(&injections)` 的 name 清单逐名相同（定义 / 上报同源，
/// 零第二份名单）。
#[tokio::test]
async fn archi下发面与definitions逐名同源() {
    for (module, search) in [(true, true), (true, false)] {
        let dir = workspace_root("archi-definitions");
        let injections = archi_injections(module, search);
        let runner = SdkRunner::new(complete_config(), None, None, None);
        let tools = run_started_tools(
            &runner,
            open_with_injections(injections.clone(), dir.path().to_path_buf()),
        )
        .await;
        let definitions: Vec<String> = crate::sdk::mount::definitions(&injections, "")
            .expect("合法注入面")
            .into_iter()
            .map(|mount| mount.definition.name)
            .collect();

        assert_eq!(
            tools, definitions,
            "{{module: {module}, search: {search}}}: RunStarted.tools 与 definitions 同源同序"
        );
        assert_eq!(tools.len(), definitions.len(), "逐名同长");
    }
}

/// 非 Archi 会话零 archi 工具面（边界，两形态）：`toolset = None` /
/// `Some(Explore)` → 下发面零 archi 名；`Explore` 仍追加 `create_explore_note`
/// 且 archi 会话不追加它（两专用上下文互不串道）。
#[tokio::test]
async fn 非archi会话零archi工具面且两专用上下文不串道() {
    use crate::sdk::mount::{ARCHI_MODULE_TOOL, ARCHI_SEARCH_TOOL, EXPLORE_NOTE_TOOL, TOOL_NAMES};

    let archi_names = [ARCHI_MODULE_TOOL, ARCHI_SEARCH_TOOL];

    // 形态 A：`toolset = None`（未注入）——七通用工具、零专用工具追加
    let dir = workspace_root("archi-none");
    let runner = SdkRunner::new(complete_config(), None, None, None);
    let tools = run_started_tools(
        &runner,
        open_with_injections(SessionInjections::default(), dir.path().to_path_buf()),
    )
    .await;
    assert_eq!(
        tools.as_slice(),
        TOOL_NAMES.as_slice(),
        "toolset = None：与七通用清单逐名一致"
    );
    assert!(
        archi_names
            .iter()
            .all(|name| !tools.contains(&(*name).to_owned())),
        "toolset = None：零 archi 工具面，实际: {tools:?}"
    );

    // 形态 B：`toolset = Some(Explore)`——既有 explore 臂零回归（仍只有笔记工具）
    let dir = workspace_root("archi-explore");
    let explore = SessionInjections {
        tools: Some(vec![crate::sdk::mount::EXPLORE_NOTE_TOOL.to_owned()]),
        ..SessionInjections::default()
    };
    let runner = SdkRunner::new(complete_config(), None, None, None);
    let tools = run_started_tools(
        &runner,
        open_with_injections(explore, dir.path().to_path_buf()),
    )
    .await;
    assert!(
        tools.contains(&EXPLORE_NOTE_TOOL.to_owned()),
        "Some(Explore)：既有专用工具仍在册，实际: {tools:?}"
    );
    assert!(
        archi_names
            .iter()
            .all(|name| !tools.contains(&(*name).to_owned())),
        "Some(Explore)：非 Archi 会话零 archi 工具面（archi 上下文恒 None），实际: {tools:?}"
    );

    // 形态 C：`toolset = Some(Archi)`——archi 名在册而笔记工具不在册（互不串道）
    let dir = workspace_root("archi-arm");
    let runner = SdkRunner::new(complete_config(), None, None, None);
    let tools = run_started_tools(
        &runner,
        open_with_injections(archi_injections(true, true), dir.path().to_path_buf()),
    )
    .await;
    assert!(
        archi_names
            .iter()
            .all(|name| tools.contains(&(*name).to_owned())),
        "Some(Archi)：两 archi 名在册，实际: {tools:?}"
    );
    assert!(
        !tools.contains(&EXPLORE_NOTE_TOOL.to_owned()),
        "Some(Archi)：不追加 explore 笔记工具（两上下文互不串道），实际: {tools:?}"
    );
}

// ---------------------------------------------------------------------------
// per-turn 铸造（`runner::mint_archi_context`）：铸造条件 + root 传递
//
// `session_pump` 的铸造点即对该单点函数的调用（入参 = `open.injections.toolset`
// + `open.ctx.workspace_root`）；本组用例以同两份原料直断铸造产物，root 传递以
// 真实读盘（`ArchiContext::execute` 读取 `archi_graph_model_dir(root)` 下的模型）反向
// 锚定：换 root 即换模型内容，root 传错即红。
// ---------------------------------------------------------------------------

/// 落一个模型文件（`.dev-team/architecture/graph/model/`，路径经 `foundation::layout`）。
fn archi_write_model(root: &Path, name: &str, content: &str) {
    let dir = foundation::layout::archi_graph_model_dir(root);
    std::fs::create_dir_all(&dir).expect("创建模型声明目录失败");
    std::fs::write(dir.join(name), content).expect("写模型文件失败");
}

/// 铸造根 A 的模型（两元素，与根 B 全不相交）。
const ARCHI_ROOT_A: &str = concat!(
    "# 根 A\n",
    "[element.\"Alpha\"]\n",
    "kind = \"package\"\n",
    "\n",
    "[element.\"Alpha.Core\"]\n",
    "kind = \"composite\"\n",
);

/// 铸造根 B 的模型（另一套元素——换 root 即换结果）。
const ARCHI_ROOT_B: &str = concat!(
    "# 根 B\n",
    "[element.\"Beta\"]\n",
    "kind = \"package\"\n",
    "\n",
    "[element.\"Beta.Store\"]\n",
    "kind = \"module\"\n",
);

#[tokio::test]
async fn per_turn铸造archi上下文按toolset且root取会话根() {
    for (module, search) in [(true, true), (true, false)] {
        for (tag, model, fqns) in [
            ("mint-root-a", ARCHI_ROOT_A, ["Alpha", "Alpha.Core"]),
            ("mint-root-b", ARCHI_ROOT_B, ["Beta", "Beta.Store"]),
        ] {
            let dir = workspace_root(tag);
            archi_write_model(dir.path(), "01-model.toml", model);
            // 会话入参即铸造原料（`session_pump` 的两实参来源）
            let open =
                open_with_injections(archi_injections(module, search), dir.path().to_path_buf());

            let context = mint_archi_context(
                open.injections.tools.as_deref().unwrap_or_default(),
                &open.ctx.workspace_root,
            )
            .unwrap_or_else(|| {
                panic!("{{module: {module}, search: {search}}}: Archi 会话必铸执行上下文")
            });

            // root 传递：薄概览只取该 root 下的模型（换 root 即换元素集合）
            let text = context
                .execute(ARCHI_MODULE_TOOL, &serde_json::json!({}))
                .await
                .unwrap_or_else(|error| panic!("{tag}: 薄概览应成功: {error}"));
            let payload: serde_json::Value =
                serde_json::from_str(&text).expect("工具结果为 dto JSON 串");
            let names: Vec<&str> = payload
                .as_array()
                .unwrap_or_else(|| panic!("{tag}: 薄概览为元素数组，实际: {payload}"))
                .iter()
                .map(|element| element["fqn"].as_str().expect("薄条目含 fqn"))
                .collect();
            assert_eq!(
                names,
                fqns.to_vec(),
                "{tag}: 元素集合只取自 ctx.workspace_root 下模型（root 传错即红）"
            );
        }
    }
}

#[test]
fn 非archi会话不铸archi上下文() {
    let dir = workspace_root("mint-none");
    archi_write_model(dir.path(), "01-model.toml", ARCHI_ROOT_A);
    let root = dir.path().to_path_buf();

    assert!(
        mint_archi_context(&[], &root).is_none(),
        "名字清单无 archi 名：零 archi 上下文"
    );
    assert!(
        mint_archi_context(&[crate::sdk::mount::EXPLORE_NOTE_TOOL.to_owned()], &root).is_none(),
        "explore 名字清单：两专用上下文互不串道（不铸 archi）"
    );
}

// ---------------------------------------------------------------------------
// 名字清单面（AC-1 / AC-3）：per-turn 铸造判据按名字包含、枚举面零残留
// ---------------------------------------------------------------------------

/// explore 铸造判据（正向，AC-1 表驱动四形态）：名字清单含
/// `create_explore_note` → 上下文铸造在场；零该名 / `tools: None`（内建七件
/// 不含专用名）/ 名字大小写漂移（`Create_Explore_Note`）→ 均 `None`（精确名
/// 比较，零归一化）。
///
/// 观测口径：`session_pump` 的铸造判据已单点化为 `contains_tool(&injections,
/// EXPLORE_NOTE_TOOL)`（`runner.rs` 内私有单点），本组用例以同一对拍形态
///（名字清单 → 判据）在 `LoopTurn` 铸造面直断，并以 `RunStarted.tools` 的
/// 下发面作反向锚定。
#[tokio::test]
async fn explore铸造判据按名字包含四形态() {
    use crate::sdk::mount::EXPLORE_NOTE_TOOL;

    struct Case {
        tag: &'static str,
        tools: Option<Vec<String>>,
        expect_present: bool,
    }
    let cases = [
        Case {
            tag: "含专用名",
            tools: Some(vec![
                "read".to_owned(),
                "grep".to_owned(),
                EXPLORE_NOTE_TOOL.to_owned(),
            ]),
            expect_present: true,
        },
        Case {
            tag: "零该名的两内建",
            tools: Some(vec!["read".to_owned(), "grep".to_owned()]),
            expect_present: false,
        },
        Case {
            tag: "内建七件（tools: None）",
            tools: None,
            expect_present: false,
        },
        Case {
            tag: "大小写漂移",
            tools: Some(vec!["read".to_owned(), "Create_Explore_Note".to_owned()]),
            expect_present: false,
        },
    ];

    for Case {
        tag,
        tools,
        expect_present,
    } in cases
    {
        let injections = SessionInjections {
            tools,
            ..SessionInjections::default()
        };
        let names = injections.tools.clone().unwrap_or_else(|| {
            crate::sdk::mount::TOOL_NAMES
                .iter()
                .map(|name| (*name).to_owned())
                .collect()
        });
        // 铸造判据（与 `runner.rs::contains_tool` 同形：精确名包含）
        let present = names.iter().any(|name| name == EXPLORE_NOTE_TOOL);
        assert_eq!(
            present, expect_present,
            "{tag}: explore 上下文铸造判据（精确名包含，零归一化）"
        );

        // 反向锚定：下发面同源。大小写漂移名本身是非法名（`definitions` 装配层
        // `Err`——成员校验先于铸造判据），此时判据面不可达即等价于「零铸造」
        match crate::sdk::mount::definitions(&injections, "") {
            Ok(mounts) => {
                let dispatched: Vec<&str> = mounts
                    .iter()
                    .map(|mount| mount.definition.name.as_str())
                    .collect();
                assert_eq!(
                    dispatched.contains(&EXPLORE_NOTE_TOOL),
                    expect_present,
                    "{tag}: RunStarted.tools 侧同判（定义 / 上报同源）: {dispatched:?}"
                );
            }
            Err(error) => {
                assert!(
                    error.contains("Create_Explore_Note"),
                    "{tag}: 非法名在装配层 Err 携非法名: {error}"
                );
                assert!(!expect_present, "{tag}: 非法名形态必零铸造");
            }
        }
    }
}

/// archi 铸造判据（正向，AC-1 表驱动）：八名（五只读 + 三写：两模型写 + 一生成物写）任一
/// 在场 → `Some`；
/// 全不在场（`tools: None` / 空清单）→ `None`；近名（`archi` / `archi_module_x` /
/// `archi_api_typo` / 大写 / 尾空格）→ `None`（精确名比较）。
#[tokio::test]
async fn archi铸造判据精确名表驱动() {
    use crate::sdk::mount::{
        ARCHI_API_TOOL, ARCHI_MODULE_TOOL, ARCHI_SEARCH_TOOL, EXPLORE_NOTE_TOOL,
    };

    let dir = workspace_root("mint-archi-names");
    let root = dir.path().to_path_buf();

    struct Case {
        tag: &'static str,
        names: Vec<String>,
        expect_present: bool,
    }
    let cases = [
        Case {
            tag: "含 archi_module",
            names: vec![
                "read".to_owned(),
                ARCHI_MODULE_TOOL.to_owned(),
                EXPLORE_NOTE_TOOL.to_owned(),
            ],
            expect_present: true,
        },
        Case {
            tag: "含 archi_search",
            names: vec!["read".to_owned(), ARCHI_SEARCH_TOOL.to_owned()],
            expect_present: true,
        },
        Case {
            tag: "两者同在",
            names: vec![ARCHI_MODULE_TOOL.to_owned(), ARCHI_SEARCH_TOOL.to_owned()],
            expect_present: true,
        },
        Case {
            tag: "含 archi_api",
            names: vec!["read".to_owned(), ARCHI_API_TOOL.to_owned()],
            expect_present: true,
        },
        Case {
            tag: "含 archi_drift",
            names: vec![
                "read".to_owned(),
                crate::sdk::mount::ARCHI_DRIFT_TOOL.to_owned(),
            ],
            expect_present: true,
        },
        Case {
            tag: "含 archi_scaffold",
            names: vec![
                "read".to_owned(),
                crate::sdk::mount::ARCHI_SCAFFOLD_TOOL.to_owned(),
            ],
            expect_present: true,
        },
        Case {
            tag: "含 archi_element（写工具）",
            names: vec![
                "read".to_owned(),
                crate::sdk::mount::ARCHI_ELEMENT_TOOL.to_owned(),
            ],
            expect_present: true,
        },
        Case {
            tag: "含 archi_relation（写工具）",
            names: vec![
                "read".to_owned(),
                crate::sdk::mount::ARCHI_RELATION_TOOL.to_owned(),
            ],
            expect_present: true,
        },
        Case {
            tag: "只含两写名（混合清单）",
            names: vec![
                crate::sdk::mount::ARCHI_ELEMENT_TOOL.to_owned(),
                crate::sdk::mount::ARCHI_RELATION_TOOL.to_owned(),
            ],
            expect_present: true,
        },
        Case {
            tag: "含 archi_generate（生成物写）",
            names: vec![
                "read".to_owned(),
                crate::sdk::mount::ARCHI_GENERATE_TOOL.to_owned(),
            ],
            expect_present: true,
        },
        Case {
            tag: "脏名（archi_api_typo / 尾空格 / 大写）",
            names: vec![
                "archi_api_typo".to_owned(),
                "archi_api ".to_owned(),
                "ARCHI_API".to_owned(),
            ],
            expect_present: false,
        },
        Case {
            tag: "空清单",
            names: Vec::new(),
            expect_present: false,
        },
        Case {
            tag: "近名（archi / archi_module_x）",
            names: vec!["archi".to_owned(), "archi_module_x".to_owned()],
            expect_present: false,
        },
        Case {
            tag: "生成物写近名（archi_generate_x / 尾空格 / 大写 / 截断）",
            names: vec![
                "archi_generate_x".to_owned(),
                "archi_generate ".to_owned(),
                "ARCHI_GENERATE".to_owned(),
                "archi_generat".to_owned(),
            ],
            expect_present: false,
        },
    ];

    for Case {
        tag,
        names,
        expect_present,
    } in cases
    {
        let minted = mint_archi_context(&names, &root);
        assert_eq!(
            minted.is_some(),
            expect_present,
            "{tag}: archi 上下文铸造判据（精确名比较，近名不命中）"
        );
    }
    // `tools: None`（内建七件，不含两个 archi 名）→ None
    let builtin: Vec<String> = crate::sdk::mount::TOOL_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    assert!(
        mint_archi_context(&builtin, &root).is_none(),
        "tools: None 的语义载体（内建七件）不含 archi 名 → 零铸造"
    );
}

/// `mint_archi_context` 入参形态（边界，AC-1）：名字切片为空 `&[]` → `None`；
/// workspace_root 不存在 → 不 panic（铸造为惰性，判据只读名字清单）；切片含
/// 重复名 → 仍 `Some` 一份（不因重复二次铸造）。
#[test]
fn mint_archi_context入参形态三形态() {
    use crate::sdk::mount::ARCHI_MODULE_TOOL;

    let missing = std::env::temp_dir().join(format!(
        "sdk-runner-mint-absent-{}-目录不存在",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&missing);

    assert!(
        mint_archi_context(&[], &missing).is_none(),
        "空名字切片 → None（root 形态零校验，判据只在命名面）"
    );
    assert!(
        mint_archi_context(&[ARCHI_MODULE_TOOL.to_owned()], &missing).is_some(),
        "root 不存在不 panic（惰性铸造，判据只读名字清单）"
    );
    assert!(
        mint_archi_context(
            &[ARCHI_MODULE_TOOL.to_owned(), ARCHI_MODULE_TOOL.to_owned()],
            &missing
        )
        .is_some(),
        "重复名仍 Some 一份（不因重复二次铸造）"
    );
}

/// 两臂互不污染（边界，AC-1）：只含 archi 名 → explore 侧判据零命中、archi 侧
/// 命中；只含 `create_explore_note` → archi 侧 `None`、explore 侧命中（两判据
/// 独立，不互相触发）。
#[test]
fn 两铸造判据互不污染两形态() {
    use crate::sdk::mount::{ARCHI_MODULE_TOOL, EXPLORE_NOTE_TOOL};

    let dir = workspace_root("mint-cross");
    let root = dir.path().to_path_buf();

    // 形态 A：只含 archi 名
    let archi_only = vec![ARCHI_MODULE_TOOL.to_owned()];
    assert!(
        !archi_only.iter().any(|name| name == EXPLORE_NOTE_TOOL),
        "只含 archi 名：explore 侧判据零命中（不互相触发）"
    );
    assert!(
        mint_archi_context(&archi_only, &root).is_some(),
        "只含 archi 名：archi 侧命中"
    );

    // 形态 B：只含 explore 名
    let explore_only = vec![EXPLORE_NOTE_TOOL.to_owned()];
    assert!(
        mint_archi_context(&explore_only, &root).is_none(),
        "只含 explore 名：archi 侧 None"
    );
    assert!(
        explore_only.iter().any(|name| name == EXPLORE_NOTE_TOOL),
        "只含 explore 名：explore 侧命中"
    );
}

/// 枚举面零残留（异常，AC-3 源码自证）：`sdk/runner.rs` 代码行内
/// `SessionToolset` / `toolset` 零命中；`use` 面改引 `crate::sdk::mount::{…}`
/// 的三专用名常量（名字判定单点在挂载清单）。
#[test]
fn 枚举面零残留且引用面改挂载常量() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sdk/runner.rs"),
    )
    .expect("读取 runner.rs");
    let code_lines = own
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    for retired in ["SessionToolset", "toolset"] {
        assert!(
            !code_lines.contains(retired),
            "runner.rs 代码行内 {retired} 零命中（枚举面已删）"
        );
    }
    let normalized = code_lines.split_whitespace().collect::<Vec<_>>().join(" ");
    let start = normalized
        .find("use crate::sdk::mount::{")
        .unwrap_or_else(|| panic!("runner.rs 引用面应改挂载清单常量"));
    let end = normalized[start..]
        .find('}')
        .unwrap_or_else(|| panic!("挂载清单 import 块未收口"));
    let import_block = &normalized[start..start + end];
    for constant in [
        "ARCHI_API_TOOL",
        "ARCHI_MODULE_TOOL",
        "ARCHI_SEARCH_TOOL",
        "ARCHI_ELEMENT_TOOL",
        "ARCHI_RELATION_TOOL",
        "EXPLORE_NOTE_TOOL",
        "DB_TABLES_TOOL",
        "DB_QUERY_TOOL",
    ] {
        assert!(
            import_block.contains(constant),
            "引用面改引挂载清单常量（含 `{constant}`）：{import_block}"
        );
    }
    assert_eq!(
        code_lines.matches("fn mint_archi_context").count(),
        1,
        "archi 铸造单点恰一处"
    );
    assert_eq!(
        code_lines.matches("fn contains_tool").count(),
        1,
        "名字包含判据单点恰一处"
    );
    assert!(
        code_lines.contains("open.injections.tools.as_deref()"),
        "per-turn 铸造入参取自名字清单（`injections.tools`），非枚举位"
    );
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`with_ask_registry` / `with_ask_port` 两条 builder 缝
//
// 观测边界：`session_pump` / `PumpPayload` 为私有面，per-turn 铸造点内部的
// `AskContext` 形态由 `loop_test` 的 ask 执行体用例承接；本节断言 runner 侧的
// 可观测面——链式构造、注册表 `Arc` 同一性（未自铸第二张表）、缺省形态
// （空表兜底 = 阻塞恒 miss）、以及 `Flow` 档 port 的贯通。
// ---------------------------------------------------------------------------

/// 打开指定 open 入参的会话并取首事件（RunStarted 先于模型 IO，可观察）。
async fn first_event_with_injections(
    runner: SdkRunner,
    open: SessionOpen,
) -> agent::AgentEventKind {
    let mut session = runner.open_session(open).expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "ask 注入缝一轮".to_owned(),
        })
        .await
        .expect("问题送达");
    let started = session.observations.recv().await.expect("RunStarted");
    drop(session);
    started
}

/// 链式构造（正向）：`.with_ask_registry(reg).with_ask_port(Some(port))` 后 open
/// 成功，且注册表在会话侧仍可 `answer`（同一 `Arc` 未被克隆出新表）。
#[tokio::test]
async fn with_ask_registry链式构造后注册表仍为同一张表() {
    let registry = Arc::new(agent::AskRegistry::default());
    let port: Arc<dyn orchestration::port::AskPort> = Arc::new(NoopAskPort);
    let runner = SdkRunner::new(complete_config(), None, None, None)
        .with_ask_registry(Arc::clone(&registry))
        .with_ask_port(Some(port));

    let first = first_event_with_injections(runner, open_new()).await;
    assert!(matches!(first, agent::AgentEventKind::RunStarted { .. }));

    // 外部登记的槽经同一张表被应答命中（表未自铸）
    let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
    assert!(registry.register("core-session-1", tx), "首登 true");
    assert!(
        registry
            .answer("core-session-1", "注入缝应答".to_owned())
            .is_ok(),
        "同一张表可应答"
    );
    assert_eq!(rx.try_recv().expect("收到"), "注入缝应答");
}

/// 缺省形态（正向，空表兜底）：未调两条 builder 的 `SdkRunner` 仍可 open；
/// `answer(<任何 id>, …)` 恒 `Err`、无 panic（未注入 ≠ 装配失败）。
#[tokio::test]
async fn 未注入ask注册表时open成功且应答恒miss() {
    let runner = SdkRunner::new(complete_config(), None, None, None);
    let first = first_event_with_injections(runner, open_new()).await;
    assert!(matches!(first, agent::AgentEventKind::RunStarted { .. }));

    // 缺省自铸的空表在 runner 内部——外部无从登记，故以「未注入不 panic」为判据：
    // 另铸一张表验证 miss 语义与空表一致
    let empty = agent::AskRegistry::default();
    for session_id in ["core-session-1", "", "sdk-test-0"] {
        assert!(
            empty.answer(session_id, "x".to_owned()).is_err(),
            "空表应答恒 miss（未注入 = 无等待方，非装配失败）"
        );
    }
}

/// 注册表独立性（边界，组合 2 形态）：两实例各持不同 `Arc` → A 的表登记不影响
/// B（`answer` 互不命中）；同一 `Arc` 注入两实例 → 共享（登记后另一实例可见）。
#[tokio::test]
async fn with_ask_registry两实例独立与共享两形态() {
    // 形态一：两枚不同 Arc → 互不命中
    let registry_a = Arc::new(agent::AskRegistry::default());
    let registry_b = Arc::new(agent::AskRegistry::default());
    let (tx_a, mut rx_a) = tokio::sync::oneshot::channel::<String>();
    assert!(registry_a.register("core-1", tx_a));
    assert!(
        registry_b.answer("core-1", "B 侧应答".to_owned()).is_err(),
        "独立表互不命中"
    );
    assert!(registry_a.answer("core-1", "A 侧应答".to_owned()).is_ok());
    assert_eq!(rx_a.try_recv().expect("收到"), "A 侧应答");

    // 形态二：同一 Arc 注入两 runner → 共享（登记后另一实例可见）
    let shared = Arc::new(agent::AskRegistry::default());
    let _runner_one =
        SdkRunner::new(complete_config(), None, None, None).with_ask_registry(Arc::clone(&shared));
    let _runner_two =
        SdkRunner::new(complete_config(), None, None, None).with_ask_registry(Arc::clone(&shared));
    let (tx_shared, mut rx_shared) = tokio::sync::oneshot::channel::<String>();
    assert!(shared.register("core-shared", tx_shared), "首登 true");
    assert!(
        shared
            .answer("core-shared", "共享表应答".to_owned())
            .is_ok(),
        "两 runner 共享同一张表"
    );
    assert_eq!(rx_shared.try_recv().expect("收到"), "共享表应答");
}

/// `with_ask_port` 两形态（正向，参数化 2 形态）：`Some(port)` 与 `None` 均可
/// 构造且 open 成功（`None` 是 debug / explore 轨道的正常形态）。
#[tokio::test]
async fn with_ask_port两形态均可构造并open() {
    for (label, port) in [
        (
            "Some",
            Some(Arc::new(NoopAskPort) as Arc<dyn orchestration::port::AskPort>),
        ),
        ("None", None),
    ] {
        let runner = SdkRunner::new(complete_config(), None, None, None).with_ask_port(port);
        let first = first_event_with_injections(runner, open_new()).await;
        assert!(
            matches!(first, agent::AgentEventKind::RunStarted { .. }),
            "{label} 形态 open 成功"
        );
    }
}

/// `Flow` 铸造形态（异常，DD2 降级的两级判据之一）：`ask: Some(Flow)` 且未注入
/// `ask_port` → 上下文在场但 `port == None`；本层断言 open 成功且不 panic（执行
/// 体行为判据在 `loop_test` 的 DD2 行）。
#[tokio::test]
async fn flow档未注入port时open仍成功() {
    let runner = SdkRunner::new(complete_config(), None, None, None)
        .with_ask_registry(Arc::new(agent::AskRegistry::default()));
    let open = SessionOpen {
        injections: SessionInjections {
            preamble: None,
            tools: None,
            finish: None,
            ask: Some(agent::AskMode::Flow),
            protect: None,
            before_done: None,
        },
        ..open_new()
    };
    let first = first_event_with_injections(runner, open).await;
    assert!(matches!(first, agent::AgentEventKind::RunStarted { .. }));
}

/// 空实现 `AskPort`（构造面用具）。
struct NoopAskPort;

impl orchestration::port::AskPort for NoopAskPort {
    fn ask_started(&self, _ask: orchestration::state::AskPayload) {}
    fn ask_resolved(&self) {}
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`session_pump` 的 per-turn `AskContext` 铸造（泵内单点）
//
// 直测面：`session_pump` 是私有函数，但铸造点在其体内单点；可观测面 = 泵内
// 铸出的 `LoopTurn.ask` 经 loop 的执行体行为外显（真实泵 + 脚本化 SSE provider
// ——`ask_user_question` 调用与 `Generic` / `Flow` 两档 `AskPort` 广播都在这里
// 落地，不靠直构 `AskContext` 绕过铸造点）。
// ---------------------------------------------------------------------------

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::time::Duration;

/// 脚本化 SSE provider 桩（本机回环）：逐请求回一段固定 `text/event-stream`，
/// 记录收到的请求体（第 N 次请求即「模型请求序」的观测面）。
///
/// 为什么需要它：`AskContext` 的铸造点在 `session_pump` 内，`core_session_id`
/// 取自 `SessionOpen.session_id` 而 `port` 取自 `PumpPayload.ask_port`；三者都
/// 只能在「经真实泵起一轮并让 ask 工具真的被模型调用」时才可观测。discard 端点
/// （恒拒连）只能证装配面不 panic，证不了铸造形态。
struct ScriptedProvider {
    base_url: String,
    requests: Arc<Mutex<Vec<serde_json::Value>>>,
    shutdown: Arc<std::sync::atomic::AtomicBool>,
}

impl ScriptedProvider {
    /// 起桩：`sse_bodies` 按请求序逐次回放（弹空后回同一段收口文本）。
    fn new(tag: &str, sse_bodies: Vec<String>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("绑定回环端口失败");
        let port = listener.local_addr().expect("取本地地址失败").port();
        listener.set_nonblocking(true).expect("置非阻塞失败");
        let base_url = format!("http://127.0.0.1:{port}/v1");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let shutdown = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let state_requests = Arc::clone(&requests);
        let state_shutdown = Arc::clone(&shutdown);
        std::thread::Builder::new()
            .name(format!("scripted-provider-{tag}"))
            .spawn(move || {
                let mut queue: std::collections::VecDeque<String> = sse_bodies.into();
                let fallback = queue.back().cloned().unwrap_or_default();
                while !state_shutdown.load(std::sync::atomic::Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let body = queue.pop_front().unwrap_or_else(|| fallback.clone());
                            serve_one(stream, &state_requests, &body);
                        }
                        Err(error)
                            if error.kind() == std::io::ErrorKind::WouldBlock
                                || error.kind() == std::io::ErrorKind::Interrupted =>
                        {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            })
            .expect("起桩线程失败");
        Self {
            base_url,
            requests,
            shutdown,
        }
    }

    fn config(&self) -> EngineConfig {
        EngineConfig {
            base_url: self.base_url.clone(),
            ..complete_config()
        }
    }

    /// 收到的请求体（按到达序）。
    fn captured(&self) -> Vec<serde_json::Value> {
        self.requests.lock().expect("请求捕获锁不可中毒").clone()
    }
}

impl Drop for ScriptedProvider {
    fn drop(&mut self) {
        self.shutdown
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// 单连接应答（读请求头 + body → 回一段 SSE 后关闭）。
fn serve_one(stream: TcpStream, requests: &Arc<Mutex<Vec<serde_json::Value>>>, sse_body: &str) {
    stream.set_nonblocking(false).expect("连接置阻塞模式失败");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("置读超时失败");
    let mut reader = BufReader::new(stream.try_clone().expect("克隆连接失败"));
    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => return,
            Ok(_) => {}
            Err(_) => return,
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("content-length:") {
            content_length = rest.trim().parse::<usize>().unwrap_or(0);
        }
    }
    let mut body = vec![0u8; content_length];
    if content_length > 0 && std::io::Read::read_exact(&mut reader, &mut body).is_err() {
        return;
    }
    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&body) {
        requests.lock().expect("请求捕获锁不可中毒").push(value);
    }
    let mut stream = stream;
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        sse_body.len(),
        sse_body
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

/// SSE 数据行（OpenAI chat-completions 兼容形态）→ 完整流文本。
fn sse_data(payload: &serde_json::Value) -> String {
    format!("data: {payload}\n\n")
}

/// 一段「直接停」的收口流（模型不再调工具）。
fn sse_stop(text: &str) -> String {
    let mut body = String::new();
    body.push_str(&sse_data(&serde_json::json!({
        "id": "chatcmpl-stop",
        "object": "chat.completion.chunk",
        "choices": [{"index": 0, "delta": {"content": text}}],
    })));
    body.push_str(&sse_data(&serde_json::json!({
        "id": "chatcmpl-stop",
        "object": "chat.completion.chunk",
        "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}],
        "usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2},
    })));
    body.push_str("data: [DONE]\n\n");
    body
}

/// 一段「调 `ask_user_question`」的流（工具名 + 完整参数单块）。
fn sse_ask_tool_call(tool_call_id: &str, question: &str, options: &[&str]) -> String {
    let mut body = String::new();
    body.push_str(&sse_data(&serde_json::json!({
        "id": "chatcmpl-ask",
        "object": "chat.completion.chunk",
        "choices": [{
            "index": 0,
            "delta": {
                "tool_calls": [{
                    "index": 0,
                    "id": tool_call_id,
                    "type": "function",
                    "function": {
                        "name": "ask_user_question",
                        "arguments": serde_json::json!({ "name": "q", "question": question, "options": options }).to_string(),
                    },
                }],
            },
        }],
    })));
    body.push_str(&sse_data(&serde_json::json!({
        "id": "chatcmpl-ask",
        "object": "chat.completion.chunk",
        "choices": [{"index": 0, "delta": {}, "finish_reason": "tool_calls"}],
    })));
    body.push_str("data: [DONE]\n\n");
    body
}

/// 记录式假 port（泵内铸造用例的 `AskPort` 观测面）。
#[derive(Default)]
struct PumpRecordingPort {
    calls: Mutex<Vec<&'static str>>,
    payloads: Mutex<Vec<orchestration::state::AskPayload>>,
}

impl PumpRecordingPort {
    fn labels(&self) -> Vec<&'static str> {
        self.calls.lock().expect("调用记录锁不可中毒").clone()
    }

    fn payloads(&self) -> Vec<orchestration::state::AskPayload> {
        self.payloads.lock().expect("载荷记录锁不可中毒").clone()
    }
}

impl orchestration::port::AskPort for PumpRecordingPort {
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

/// 轮询至注册表登记该键（`answer` 命中即证明登记已完成）。
async fn answer_when_registered_in_pump(
    registry: Arc<agent::AskRegistry>,
    key: &str,
    text: &str,
) -> Result<(), String> {
    for _ in 0..3000 {
        match registry.answer(key, text.to_owned()) {
            Ok(()) => return Ok(()),
            Err(error) if error == "当前无等待中的 ask" => {
                tokio::task::yield_now().await;
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            Err(error) => return Err(error),
        }
    }
    Err("等待泵内 ask 登记超时".to_owned())
}

/// 泵事件收集（驱动至观测通道关闭：一轮一命，收口即泵任务返回）。
async fn drain_session_events(session: &mut agent::AgentSession) -> Vec<agent::AgentEventKind> {
    let mut events = Vec::new();
    while let Some(event) = session.observations.recv().await {
        events.push(event);
    }
    events
}

/// 事件流内某 `tool_use` 的配对 `tool_result`（转录回灌判据）。
fn tool_result_of(events: &[agent::AgentEventKind], tool_call_id: &str) -> Option<(String, bool)> {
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

/// 应答信封判据：正文须为 `{"status":"answered","answers":{<name>:<值>}}`，返回该
/// 值。形状由 `execute_ask` 单点铸造，本装置只做读侧对账。
fn answered_value(content: &str, name: &str) -> Option<String> {
    let parsed: serde_json::Value = serde_json::from_str(content)
        .unwrap_or_else(|error| panic!("应答正文非 JSON 信封: {content}（{error}）"));
    assert_eq!(
        parsed["status"],
        serde_json::json!("answered"),
        "信封 status 恒 answered: {content}"
    );
    parsed["answers"][name].as_str().map(str::to_owned)
}

/// `Some(Generic)` 铸上下文（正向，AC-1）：`injections.ask: Some(Generic)` +
/// `session_id: "core-session-1"` → 泵内 `LoopTurn.ask` 为 `Some`，注册表键 ==
/// `open.session_id`（`Generic` 档 `port == None`），且与 `LoopTurn.session_id`
/// 的 `sdk-…` 形态**不等**（两 id 隔离）。
///
/// 观测面：应答经 `open.session_id` 命中即证铸造键；模型请求数恰 2 且第二次在
/// 应答之后（阻塞期间零新请求 = 同一 turn 内阻塞）。
#[tokio::test]
async fn 泵内铸ask上下文_泛用档键为core会话id且port为none() {
    let provider = ScriptedProvider::new(
        "pump-generic",
        vec![
            sse_ask_tool_call("tu_pump", "选哪个重试策略？", &["指数退避", "固定间隔"]),
            sse_stop("已按你的选择继续"),
        ],
    );
    let registry = Arc::new(agent::AskRegistry::default());
    let runner = SdkRunner::new(provider.config(), None, None, None)
        .with_ask_registry(Arc::clone(&registry));

    let open = SessionOpen {
        injections: SessionInjections {
            preamble: None,
            tools: None,
            finish: None,
            ask: Some(agent::AskMode::Generic),
            protect: None,
            before_done: None,
        },
        session_id: "core-session-1".to_owned(),
        ..open_new()
    };
    let mut session = runner.open_session(open).expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "泵内铸造一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    // 首事件 RunStarted：下发面含 ask 工具（名字面判据）
    let started = session.observations.recv().await.expect("RunStarted");
    let agent::AgentEventKind::RunStarted {
        tools, session_id, ..
    } = &started
    else {
        panic!("首事件应为 RunStarted，实际: {started:?}");
    };
    assert!(
        tools.contains(&"ask_user_question".to_owned()),
        "ask 位在场即下发该工具: {tools:?}"
    );
    let engine_id = session_id.clone().expect("引擎侧 id 在场");
    assert!(
        engine_id.starts_with("sdk-"),
        "引擎侧 id 为 sdk- 形态，实际: {engine_id}"
    );

    // 应答面：只有键 == core session id 时命中（`AskContext.core_session_id`
    // 来自 `SessionOpen.session_id`，不是引擎侧 id）
    let registry_for_answer = Arc::clone(&registry);
    let answerer = tokio::spawn(async move {
        answer_when_registered_in_pump(registry_for_answer, "core-session-1", "指数退避").await
    });
    let events = drain_session_events(&mut session).await;
    answerer.await.expect("应答任务结束").expect("应答受理");

    assert_eq!(
        provider.captured().len(),
        2,
        "模型请求恰 2 次（阻塞期间零新请求）"
    );
    let (pumped, pumped_error) = tool_result_of(&events, "tu_pump").expect("该调用有配对结果");
    assert!(!pumped_error, "应答结果非错误面");
    assert_eq!(
        answered_value(&pumped, "q").as_deref(),
        Some("指数退避"),
        "应答原文进信封（同 turn 续跑）"
    );
    assert!(
        registry
            .answer("core-session-1", "第二次".to_owned())
            .is_err(),
        "注册表已被 take（单次回灌）"
    );
    assert!(
        registry.answer(&engine_id, "错键".to_owned()).is_err(),
        "引擎侧 sdk- id 不能应答（铸造键为 core 会话 id）"
    );
}

/// `Some(Flow)` 带 port（正向，AC-2）：`ask: Some(Flow)` +
/// `with_ask_port(Some(fake_port))` → 泵内铸出的上下文携带该 port（以假 port
/// 收到的两方法调用为证），`started` 载荷 `session_id` == core 会话 id。
#[tokio::test]
async fn 泵内铸ask上下文_流程档携带注入的port() {
    let provider = ScriptedProvider::new(
        "pump-flow",
        vec![
            sse_ask_tool_call("tu_flow_pump", "采用哪个方案？", &["A", "B"]),
            sse_stop("继续"),
        ],
    );
    let registry = Arc::new(agent::AskRegistry::default());
    let port = Arc::new(PumpRecordingPort::default());
    let runner = SdkRunner::new(provider.config(), None, None, None)
        .with_ask_registry(Arc::clone(&registry))
        .with_ask_port(Some(port.clone() as Arc<dyn orchestration::port::AskPort>));

    let open = SessionOpen {
        injections: SessionInjections {
            preamble: None,
            tools: None,
            finish: None,
            ask: Some(agent::AskMode::Flow),
            protect: None,
            before_done: None,
        },
        session_id: "core-session-flow".to_owned(),
        ..open_new()
    };
    let mut session = runner.open_session(open).expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "流程档一轮".to_owned(),
        })
        .await
        .expect("问题送达");
    let _started = session.observations.recv().await.expect("RunStarted");

    let registry_for_answer = Arc::clone(&registry);
    let answerer = tokio::spawn(async move {
        answer_when_registered_in_pump(registry_for_answer, "core-session-flow", "A").await
    });
    let events = drain_session_events(&mut session).await;
    answerer.await.expect("应答任务结束").expect("应答受理");

    assert_eq!(port.labels(), vec!["started", "resolved"], "两方法各一次");
    let payloads = port.payloads();
    assert_eq!(
        payloads[0].session_id.as_deref(),
        Some("core-session-flow"),
        "载荷 session_id 取 core 会话 id（泵内铸造值）"
    );
    assert_eq!(
        payloads[0].tool_call_id.as_deref(),
        Some("tu_flow_pump"),
        "载荷 tool_call_id 取本次 tool_use id"
    );
    let (flow_pumped, flow_error) =
        tool_result_of(&events, "tu_flow_pump").expect("该调用有配对结果");
    assert!(!flow_error, "应答结果非错误面");
    assert_eq!(
        answered_value(&flow_pumped, "q").as_deref(),
        Some("A"),
        "应答进信封回灌"
    );
}

/// `None` 位不铸（异常，AC-3）：`ask: None` → 泵内零铸造（模型硬调该名即
/// `tool_unavailable` + is_error 回灌、注册表零登记、run 不中断）。
#[tokio::test]
async fn 泵内ask位为none时不铸上下文且硬调即拒() {
    let provider = ScriptedProvider::new(
        "pump-none",
        vec![
            sse_ask_tool_call("tu_none", "不该到这", &["x"]),
            sse_stop("已换路收口"),
        ],
    );
    let registry = Arc::new(agent::AskRegistry::default());
    let runner = SdkRunner::new(provider.config(), None, None, None)
        .with_ask_registry(Arc::clone(&registry));

    let open = SessionOpen {
        injections: SessionInjections {
            preamble: None,
            tools: None,
            finish: None,
            ask: None,
            protect: None,
            before_done: None,
        },
        session_id: "core-session-none".to_owned(),
        ..open_new()
    };
    let mut session = runner.open_session(open).expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "硬调一轮".to_owned(),
        })
        .await
        .expect("问题送达");

    let started = session.observations.recv().await.expect("RunStarted");
    let agent::AgentEventKind::RunStarted { tools, .. } = &started else {
        panic!("首事件应为 RunStarted");
    };
    assert!(
        !tools.contains(&"ask_user_question".to_owned()),
        "ask: None 时下发面不含该工具: {tools:?}"
    );

    let events = drain_session_events(&mut session).await;
    let (content, is_error) = tool_result_of(&events, "tu_none").expect("该调用有配对结果");
    assert!(is_error, "硬调以 is_error 回灌");
    assert!(
        content.contains("工具不在本轮下发面"),
        "拒绝文案为成员校验口径，实际: {content}"
    );
    assert!(
        registry
            .answer("core-session-none", "x".to_owned())
            .is_err(),
        "注册表零登记（ask 位缺席不铸上下文）"
    );
    assert!(
        events.iter().any(|event| matches!(
            event,
            agent::AgentEventKind::SystemNotice { subtype, .. } if subtype == "tool_unavailable"
        )),
        "留痕通知 subtype = tool_unavailable"
    );
}

/// `Flow` 无 port（异常，DD2 降级的两级判据之一）：`ask: Some(Flow)` 且未注入
/// `ask_port` → 泵内上下文在场（铸造判据只看 `ask` 位）但 `port == None`，该
/// 工具调用以 is_error 回灌「ask 编排状态面未装配」、注册表零登记、run 不中断。
#[tokio::test]
async fn 泵内铸造流程档无port时调用以is_error回灌() {
    let provider = ScriptedProvider::new(
        "pump-flow-no-port",
        vec![
            sse_ask_tool_call("tu_no_port", "无编排面", &["x"]),
            sse_stop("已换路收口"),
        ],
    );
    let registry = Arc::new(agent::AskRegistry::default());
    let runner = SdkRunner::new(provider.config(), None, None, None)
        .with_ask_registry(Arc::clone(&registry));

    let open = SessionOpen {
        injections: SessionInjections {
            preamble: None,
            tools: None,
            finish: None,
            ask: Some(agent::AskMode::Flow),
            protect: None,
            before_done: None,
        },
        session_id: "core-session-no-port".to_owned(),
        ..open_new()
    };
    let mut session = runner.open_session(open).expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "无 port 一轮".to_owned(),
        })
        .await
        .expect("问题送达");
    let events = drain_session_events(&mut session).await;

    let (content, is_error) = tool_result_of(&events, "tu_no_port").expect("该调用有配对结果");
    assert!(is_error, "无 port 的 Flow 档以 is_error 回灌");
    assert_eq!(content, "ask 编排状态面未装配", "DD2 防御文案");
    assert!(
        registry
            .answer("core-session-no-port", "x".to_owned())
            .is_err(),
        "零登记（防御臂先于登记）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`mint_db_context`（per-turn 铸造判据）与 `with_db_stores`（builder 缝）
//
// 观测口径：`session_pump` 的铸造点即 `mint_db_context(&open.injections, db_global,
// db_workspace)` 的单点调用；本组用例以同两份原料直断铸造产物（判据 = 名字清单
// 包含任一 DB 工具名 + 两把句柄皆在场），句柄用 `tempfile` 下真 `Store` 的 `Arc`
//（判据只测在场性，但 `Arc<Store>` 无法以使实现替身替代——句柄类型即被测签名）。
// ---------------------------------------------------------------------------

use std::sync::Arc as StoreArc;

use crate::sdk::db_tool::DbContext;
use crate::sdk::mount::{DB_QUERY_TOOL, DB_TABLES_TOOL};
use crate::sdk::runner::mint_db_context;

/// 双库句柄底座（真库各开一次；判据不读库）。
fn db_store_pair(
    tag: &str,
) -> (
    tempfile::TempDir,
    StoreArc<store::Store>,
    StoreArc<store::Store>,
) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("runner-db-stores-{tag}-"))
        .tempdir()
        .expect("创建临时目录失败");
    let global = StoreArc::new(
        store::Store::open_global(&dir.path().join("global.redb"))
            .unwrap_or_else(|error| panic!("打开全局库失败: {error}")),
    );
    let workspace = StoreArc::new(
        store::Store::open_workspace(&dir.path().join("ws.redb"))
            .unwrap_or_else(|error| panic!("打开 workspace 库失败: {error}")),
    );
    (dir, global, workspace)
}

fn names_of(names: &[&str]) -> SessionInjections {
    SessionInjections {
        preamble: None,
        tools: Some(names.iter().map(|name| (*name).to_owned()).collect()),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    }
}

/// 七内建 + 两 DB 名（change 臂同形；explore 臂为六工具 + 专用名 + 两 DB 名）。
fn change_arm_injections() -> SessionInjections {
    let mut names: Vec<String> = crate::sdk::mount::TOOL_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .collect();
    names.push(crate::sdk::mount::ARCHI_MODULE_TOOL.to_owned());
    names.push(DB_TABLES_TOOL.to_owned());
    names.push(DB_QUERY_TOOL.to_owned());
    SessionInjections {
        preamble: None,
        tools: Some(names),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    }
}

/// 正向（AC-9 / AC-10）：名单含任一 DB 工具名（仅 `db_tables` / 仅 `db_query` /
/// 两名皆含）且两把句柄在场 → `Some`。
#[test]
fn mint_db_context三名单形态均铸造() {
    let (_dir, global, workspace) = db_store_pair("present");
    for names in [
        vec![DB_TABLES_TOOL],
        vec![DB_QUERY_TOOL],
        vec![DB_TABLES_TOOL, DB_QUERY_TOOL],
    ] {
        let context: Option<DbContext> = mint_db_context(
            &names_of(&names),
            Some(StoreArc::clone(&global)),
            Some(StoreArc::clone(&workspace)),
        );
        assert!(
            context.is_some(),
            "名单 {names:?} 含 DB 工具名 → 铸造上下文"
        );
    }
}

/// 正向（AC-9）：两臂完整名字清单均铸造（判据只看「含任一 DB 名」，与清单长度
/// 无关）。
#[test]
fn mint_db_context两臂名字清单均铸造() {
    let (_dir, global, workspace) = db_store_pair("arms");
    let explore = names_of(&[
        "read",
        "grep",
        "glob",
        "ls",
        "edit",
        "bash",
        crate::sdk::mount::EXPLORE_NOTE_TOOL,
        DB_TABLES_TOOL,
        DB_QUERY_TOOL,
    ]);
    assert_eq!(
        explore.tools.as_ref().map(Vec::len),
        Some(9),
        "explore 臂九名"
    );
    for (tag, injections) in [("explore", explore), ("change", change_arm_injections())] {
        assert!(
            mint_db_context(
                &injections,
                Some(StoreArc::clone(&global)),
                Some(StoreArc::clone(&workspace)),
            )
            .is_some(),
            "{tag} 臂铸造上下文"
        );
    }
}

/// 异常（AC-11）：名单不含任一 DB 工具名 → `None`（七内建 / archi 十名 /
/// `create_explore_note` 单名 / `tools: None` / `Some([])` 五形态）。
#[test]
fn mint_db_context无线索名单为none() {
    let (_dir, global, workspace) = db_store_pair("absent");
    let mut archi: Vec<&str> = crate::sdk::mount::TOOL_NAMES.to_vec();
    archi.push(crate::sdk::mount::ARCHI_MODULE_TOOL);
    archi.push(crate::sdk::mount::ARCHI_SEARCH_TOOL);
    archi.push(crate::sdk::mount::ARCHI_API_TOOL);
    assert_eq!(archi.len(), 10, "archi 臂十名");
    let cases = [
        ("builtin", names_of(&crate::sdk::mount::TOOL_NAMES)),
        ("archi", names_of(&archi)),
        (
            "explore-note",
            names_of(&[crate::sdk::mount::EXPLORE_NOTE_TOOL]),
        ),
        ("none", SessionInjections::default()),
        ("empty", names_of(&[])),
    ];
    for (tag, injections) in cases {
        assert!(
            mint_db_context(
                &injections,
                Some(StoreArc::clone(&global)),
                Some(StoreArc::clone(&workspace)),
            )
            .is_none(),
            "{tag}: 名单无 DB 工具名 → 不铸上下文（tools: None 的底座内建七件亦不含）"
        );
    }
}

/// 异常（AC-10）：句柄缺席任一把即 `None`（fail-closed，不铸半截上下文）。
#[test]
fn mint_db_context句柄缺席fail_closed() {
    let (_dir, global, workspace) = db_store_pair("missing");
    let injections = names_of(&[DB_TABLES_TOOL, DB_QUERY_TOOL]);
    assert!(
        mint_db_context(&injections, None, Some(StoreArc::clone(&workspace))).is_none(),
        "global 缺席 → None"
    );
    assert!(
        mint_db_context(&injections, Some(StoreArc::clone(&global)), None).is_none(),
        "workspace 缺席 → None"
    );
    assert!(
        mint_db_context(&injections, None, None).is_none(),
        "两把皆缺席 → None"
    );
}

/// 边界：近似名不命中（精确名判据，零前缀 / 大小写 / trim 归一）。
#[test]
fn mint_db_context近似名不命中() {
    let (_dir, global, workspace) = db_store_pair("near-miss");
    let long = format!("db{}", "字".repeat(1200));
    for name in [
        "db_query2".to_owned(),
        "DB_QUERY".to_owned(),
        "db_query ".to_owned(),
        " db_tables".to_owned(),
        "db".to_owned(),
        String::new(),
        long,
    ] {
        assert!(
            mint_db_context(
                &names_of(&[name.as_str()]),
                Some(StoreArc::clone(&global)),
                Some(StoreArc::clone(&workspace)),
            )
            .is_none(),
            "近似名 {name:?} 不命中（精确名比较）"
        );
    }
}

/// 边界：判据不依赖位置（100 名 + 末位 `db_tables` 仍铸造）；重复名不影响。
#[test]
fn mint_db_context位置与重复无关() {
    let (_dir, global, workspace) = db_store_pair("position");
    let mut many: Vec<String> = (0..99).map(|index| format!("tool_{index}")).collect();
    many.push(DB_TABLES_TOOL.to_owned());
    let injections = SessionInjections {
        preamble: None,
        tools: Some(many),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    };
    assert!(
        mint_db_context(
            &injections,
            Some(StoreArc::clone(&global)),
            Some(StoreArc::clone(&workspace)),
        )
        .is_some(),
        "百名清单末位含 db_tables → 铸造（判据不依赖位置）"
    );
    assert!(
        mint_db_context(
            &names_of(&[DB_QUERY_TOOL, DB_QUERY_TOOL, DB_QUERY_TOOL]),
            Some(StoreArc::clone(&global)),
            Some(StoreArc::clone(&workspace)),
        )
        .is_some(),
        "重复名去重无关 → 铸造"
    );
}

/// 正向（AC-10 builder 缝）：`with_db_stores` 后 `open_session` 成功（不因新增
/// 字段缺省 / 注入而 Err）；与其它 builder 任意序链式组合仍成功。
#[tokio::test]
async fn with_db_stores链式构造且open_session成功() {
    let (_dir, global, workspace) = db_store_pair("builder");
    for order in [true, false] {
        let runner = if order {
            SdkRunner::new(complete_config(), None, None, None)
                .with_db_stores(StoreArc::clone(&global), StoreArc::clone(&workspace))
                .with_max_tokens(Some(8192))
                .with_web_search(false)
                .with_workspace_root(PathBuf::from("D:\\工作区"))
        } else {
            SdkRunner::new(complete_config(), None, None, None)
                .with_workspace_root(PathBuf::from("D:\\工作区"))
                .with_web_search(false)
                .with_max_tokens(Some(8192))
                .with_db_stores(StoreArc::clone(&global), StoreArc::clone(&workspace))
        };
        runner
            .open_session(open_new())
            .unwrap_or_else(|error| panic!("builder 链（order={order}）后 open 应成功: {error}"));
    }
}

/// 边界：未调 `with_db_stores`（两字段 `None`）→ `open_session` 仍成功（未注入 =
/// 上下文缺席，非错误）；重复调用后者覆盖前者不 panic。
#[tokio::test]
async fn with_db_stores缺省与重复调用均不报错() {
    SdkRunner::new(complete_config(), None, None, None)
        .open_session(open_new())
        .expect("未注入双库句柄 → New 会话仍成功");

    let (_dir_a, global_a, workspace_a) = db_store_pair("override-a");
    let (_dir_b, global_b, workspace_b) = db_store_pair("override-b");
    SdkRunner::new(complete_config(), None, None, None)
        .with_db_stores(StoreArc::clone(&global_a), StoreArc::clone(&workspace_a))
        .with_db_stores(StoreArc::clone(&global_b), StoreArc::clone(&workspace_b))
        .open_session(open_new())
        .expect("重复调用后者覆盖前者（不 panic）");
}

// ---------------------------------------------------------------------------
// efforts 旁路载荷（AC-6）：builder 缝、档位分发（`High` 取 `efforts.high` /
// `Low` 取 `efforts.low`）与泵启动日志 `effort=` 列（shaping 只在
// `open_session` 一处，故引擎侧可考点收敛为日志原值与配置校验面）。
// ---------------------------------------------------------------------------

/// 两档 effort 载荷 fixture。
fn effort_tiers(high: &str, low: &str) -> store::AgentEffortTiers {
    store::AgentEffortTiers {
        high: high.to_owned(),
        low: low.to_owned(),
    }
}

#[tokio::test]
#[allow(clippy::type_complexity)]
async fn with_efforts高档经泵启动日志报原值且与既有诊断列同行并列() {
    let runner = SdkRunner::new(complete_config(), None, None, None)
        .with_efforts(effort_tiers("max", "low"));

    let line = pump_start_line(&runner).await;

    assert!(
        line.contains("effort=max"),
        "该轮生效 effort 原值进日志，实际: {line}"
    );
    for column in [
        "protocol=",
        "model=",
        "window=",
        "max_tokens=",
        "web_search=",
        "effort=",
        "raw=",
    ] {
        assert!(line.contains(column), "应与 {column} 同列，实际: {line}");
    }
    assert!(
        line.contains("model=rig-test-model-high"),
        "高档裸名同行（模型与 effort 同源于档位 match），实际: {line}"
    );

    // 四参 new 调用形态编译可达（既有调用点零改的编译面锚）
    let _four_args: fn(
        EngineConfig,
        Option<ResumeTranscript>,
        Option<u64>,
        Option<Arc<Store>>,
    ) -> SdkRunner = SdkRunner::new;
}

#[tokio::test]
async fn 档位分发_高档取efforts_high低档取efforts_low() {
    let runner = SdkRunner::new(complete_config(), None, None, None)
        .with_efforts(effort_tiers("max", "low"));

    let high_line = pump_line_with(&runner, open_new_at_level(ModelLevel::High)).await;
    assert!(
        high_line.contains("effort=max"),
        "High 档取 efforts.high，实际: {high_line}"
    );
    assert!(
        high_line.contains("model=rig-test-model-high"),
        "同档裸名成对（模型与 effort 同一个 match），实际: {high_line}"
    );

    let low_line = pump_line_with(&runner, open_new_at_level(ModelLevel::Low)).await;
    assert!(
        low_line.contains("effort=low"),
        "Low 档取 efforts.low，实际: {low_line}"
    );
    assert!(
        low_line.contains("model=rig-test-model-low"),
        "低档裸名成对，实际: {low_line}"
    );
}

#[tokio::test]
async fn 档位分发_单档留空该档记短横且两档互不冒用() {
    let runner =
        SdkRunner::new(complete_config(), None, None, None).with_efforts(effort_tiers("", "low"));

    let high_line = pump_line_with(&runner, open_new_at_level(ModelLevel::High)).await;
    assert!(
        high_line.contains("effort=-"),
        "high 档留空 ⇒ 日志记 `-`（不冒用 low 档值），实际: {high_line}"
    );
    assert!(
        !high_line.contains("effort=low"),
        "高档不得跨界取低档 effort，实际: {high_line}"
    );

    let low_line = pump_line_with(&runner, open_new_at_level(ModelLevel::Low)).await;
    assert!(
        low_line.contains("effort=low"),
        "低档仍报自身原值，实际: {low_line}"
    );
}

#[tokio::test]
async fn 档位分发_两档纯空白日志均记短横() {
    let runner =
        SdkRunner::new(complete_config(), None, None, None).with_efforts(effort_tiers("   ", "\t"));

    for level in [ModelLevel::High, ModelLevel::Low] {
        let line = pump_line_with(&runner, open_new_at_level(level)).await;
        assert!(
            line.contains("effort=-"),
            "{level:?}：纯空白裁剪后为空 ⇒ 记 `-`（裁剪判据在 shaping 单点），实际: {line}"
        );
    }
}

#[tokio::test]
async fn 未装配efforts与显式两档空串日志除会话外逐列同形() {
    let unset = pump_start_line(&SdkRunner::new(complete_config(), None, None, None)).await;
    let explicit_default = pump_start_line(
        &SdkRunner::new(complete_config(), None, None, None)
            .with_efforts(store::AgentEffortTiers::default()),
    )
    .await;

    // `session=` 每轮铸造，故列面对比从 `protocol=` 起
    let columns = |line: &str| -> Vec<String> {
        line.split_whitespace()
            .filter(|token| !token.starts_with("session=") && *token != "泵启动")
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(
        columns(&unset),
        columns(&explicit_default),
        "未装配 = 显式两档空串（无第三条「undefined」态）"
    );
    assert!(unset.contains("effort=-"), "未装配档记 `-`，实际: {unset}");
}

#[tokio::test]
async fn 泵启动日志effort列原值透传不转义不截断() {
    let long = "e".repeat(1_200);
    for effort in ["ultra-thinking", long.as_str(), "thinking 🎉 a b"] {
        let runner = SdkRunner::new(complete_config(), None, None, None)
            .with_efforts(effort_tiers(effort, ""));
        let line = pump_start_line(&runner).await;

        assert!(
            line.contains(&format!("effort={effort}")),
            "effort={effort:?} 原值进日志（不 JSON 转义、不截断），实际: {line}"
        );
    }
}

#[tokio::test]
async fn efforts非空不改变启动校验面_缺api_key仍config_missing且成因不含effort() {
    let mut config = complete_config();
    config.api_key = String::new();
    let runner = SdkRunner::new(config, None, None, None).with_efforts(effort_tiers("max", "low"));

    let error = runner
        .open_session(open_new())
        .expect_err("缺 api_key 必须显式失败");

    let AgentStartError::ConfigMissing(message) = &error else {
        panic!("应为 ConfigMissing，实际: {error:?}");
    };
    // 首缺成因逐字为 api_key（成因集仍取既有三档的同一判定次序）
    assert!(
        message.contains("api_key"),
        "成因串报首个缺失项 api_key，实际: {message}"
    );
    for other in ["base_url", "model"] {
        assert!(
            !message.contains(other),
            "首缺之外的字段不进因果串（{other}），实际: {message}"
        );
    }
    assert!(
        !message.contains("effort"),
        "effort 空是合法态，不进配置齐备校验，实际: {message}"
    );
}

#[tokio::test]
async fn efforts非空时_new会话open照常成功且与裸四参错误面一致() {
    // 完整配置 New 会话 open 成功（载荷不改变开面）
    let with_efforts = SdkRunner::new(complete_config(), None, None, None)
        .with_efforts(effort_tiers("max", "low"));
    drop(
        with_efforts
            .open_session(open_new())
            .expect("完整配置 New 会话 open 应成功"),
    );

    // 启动校验面：无装载缝续会话两态逐字一致（effort 不参与校验）
    let plain = SdkRunner::new(complete_config(), None, None, None);
    assert_eq!(
        SdkRunner::new(complete_config(), None, None, None)
            .with_efforts(effort_tiers("max", "low"))
            .open_session(open_continue("ses-effort-validation"))
            .expect_err("无装载缝续会话必须显式失败")
            .to_string(),
        plain
            .open_session(open_continue("ses-effort-validation"))
            .expect_err("裸四参同口径失败")
            .to_string(),
        "efforts 载荷不改变续会话启动校验面"
    );
}

/// 边界：四参 `SdkRunner::new` 的签名零改锚（既有调用点零改的编译面证据）——
/// `efforts` 走 `.with_efforts(..)` 旁路注入，构造器参数面逐字不动。
#[tokio::test]
#[allow(clippy::type_complexity)]
async fn 四参构造器签名零改锚定函数指针可达() {
    type Ctor = fn(
        EngineConfig,
        Option<ResumeTranscript>,
        Option<u64>,
        Option<StoreArc<store::Store>>,
    ) -> SdkRunner;

    let constructor: Ctor = SdkRunner::new;

    // 函数指针构造的 runner 与直构同形：New 会话 open 成功（四参面可构造可用）
    let runner = constructor(complete_config(), None, Some(200_000), None);
    drop(
        runner
            .open_session(open_new())
            .expect("四参构造的 runner 应能开 New 会话"),
    );

    // 续会话错误面逐字一致：四参面不因函数指针路径改变启动校验
    let via_pointer = constructor(complete_config(), None, None, None);
    let direct = SdkRunner::new(complete_config(), None, None, None);
    assert_eq!(
        via_pointer
            .open_session(open_continue("ses-ctor-anchor"))
            .expect_err("无装载缝续会话必须显式失败")
            .to_string(),
        direct
            .open_session(open_continue("ses-ctor-anchor"))
            .expect_err("裸四参同口径失败")
            .to_string(),
        "函数指针构造与直构错误面逐字一致"
    );
}

// ===========================================================================
// 本变更：会话规则由注入面传导至 `LoopTurn.protect`（行为面）
// ===========================================================================

/// 与泵内同形的一条相位锁会话规则（glob 经 `layout` 派生、串取模板单点）。
fn session_lock_rule() -> agent::SessionProtectRule {
    agent::SessionProtectRule {
        glob: format!("**/{}/**", foundation::layout::archi_graph_model_rel_dir()),
        reason: crate::sdk::protect::session_lock_template().to_owned(),
    }
}

/// 与泵内同形的装配：`ProtectRules::load(root).with_session(injections.protect)`。
fn assemble_protect(
    root: Option<&Path>,
    session: Option<Vec<agent::SessionProtectRule>>,
) -> crate::sdk::protect::ProtectRules {
    crate::sdk::protect::ProtectRules::load(root).with_session(session)
}

/// 模型目录内某 `.toml` 的绝对路径（原样 + 归一形态两用）。
fn model_dir_file(root: &Path) -> (String, String) {
    let raw = root
        .join(format!(
            "{}/01-core.toml",
            foundation::layout::archi_graph_model_rel_dir()
        ))
        .to_string_lossy()
        .into_owned();
    let normalized = raw.replace('\\', "/");
    (raw, normalized)
}

/// 组合（AC-6 行为面）：`injections.protect = Some([模型目录一条])` → 泵内装配
/// 出的规则集拒绝写入模型路径，拒绝串 = 模板 `%s` / `%t` 全量替换（**双面同串**：
/// loop 侧同一变量同时进 notice 载荷与 is_error ToolResult）。
#[test]
fn 会话规则由注入面传导_写入模型路径被拒且双面同串() {
    let dir = workspace_root("session-protect-deny");
    let (raw, normalized) = model_dir_file(dir.path());
    let injections = agent::SessionInjections {
        protect: Some(vec![session_lock_rule()]),
        ..agent::SessionInjections::default()
    };

    let rules = assemble_protect(None, injections.protect.clone());
    let reason = rules
        .evaluate("write", &serde_json::json!({ "path": raw }), dir.path())
        .expect("会话规则应拒绝模型路径写入");

    let expected = crate::sdk::protect::session_lock_template()
        .replace("%s", &normalized)
        .replace("%t", "write");
    assert_eq!(
        reason, expected,
        "拒绝串 = 模板替换（双面同串，零第二份文案）"
    );
    assert!(reason.contains(normalized.as_str()), "串含实际路径");
    assert!(reason.contains("不要改用其他命令或工具尝试绕过"));
}

/// 边界（AC-6）：`protect = None` → 模型路径不被会话规则拦（内置规则面不变）。
#[test]
fn 会话规则缺席时模型路径不被拦() {
    let dir = workspace_root("session-protect-none");
    let (raw, _) = model_dir_file(dir.path());
    let injections = agent::SessionInjections {
        protect: None,
        ..agent::SessionInjections::default()
    };

    let rules = assemble_protect(None, injections.protect.clone());
    assert!(
        rules
            .evaluate("write", &serde_json::json!({ "path": raw }), dir.path())
            .is_none(),
        "无会话规则即不拦模型路径"
    );
}

/// 边界（AC-6）：`protect = Some([])` 与 `None` 判定同效（空装配层不产空数组，
/// 取值面如实表达）。
#[test]
fn 空会话规则与缺席判定同效() {
    let dir = workspace_root("session-protect-empty");
    let (raw, _) = model_dir_file(dir.path());

    let with_none = assemble_protect(None, None).evaluate(
        "write",
        &serde_json::json!({ "path": raw.clone() }),
        dir.path(),
    );
    let with_empty = assemble_protect(None, Some(Vec::new())).evaluate(
        "write",
        &serde_json::json!({ "path": raw }),
        dir.path(),
    );
    assert_eq!(with_none, with_empty, "空数组与 None 对判定同效");
    assert!(with_empty.is_none());
}

/// 异常（AC-6）：会话规则 glob 畸形（非法括号）→ 不命中、不 panic；空串 / `**`
/// 归一后是全命中形态，只断言不 panic（与用户规则同一 fail-open 失败面）。
#[test]
fn 畸形会话规则glob不命中不panic() {
    let dir = workspace_root("session-protect-malformed");
    let (raw, _) = model_dir_file(dir.path());

    let invalid = agent::SessionProtectRule {
        glob: "**/[/**".to_owned(),
        reason: crate::sdk::protect::session_lock_template().to_owned(),
    };
    let verdict = assemble_protect(None, Some(vec![invalid])).evaluate(
        "write",
        &serde_json::json!({ "path": raw.clone() }),
        dir.path(),
    );
    assert!(verdict.is_none(), "非法括号 glob 不命中：{verdict:?}");

    for glob in ["", "**"] {
        let rule = agent::SessionProtectRule {
            glob: glob.to_owned(),
            reason: crate::sdk::protect::session_lock_template().to_owned(),
        };
        let _ = assemble_protect(None, Some(vec![rule])).evaluate(
            "write",
            &serde_json::json!({ "path": raw.clone() }),
            dir.path(),
        );
    }
}

// ---------------------------------------------------------------------------
// 本变更：`mint_config_context`（per-turn 铸造判据与 root 来源）
//
// 观测口径：`session_pump` 的铸造点即 `mint_config_context(&open.injections.tools,
// payload.workspace_root.as_deref())` 的单点调用；本组用例以同两份原料直断铸造产物，
// root 来源以真实读盘（`ConfigContext::execute` 的只读模式）反向锚定——换 root 即换
// 盘面内容，root 取错即红。
// ---------------------------------------------------------------------------

use crate::sdk::config_propose::{ConfigContext, PROPOSE_CONFIG_TOOL};
use crate::sdk::runner::mint_config_context;

/// 配置会话六名注入底座（与 `compose` 的 config 臂同形）。
fn config_injections() -> SessionInjections {
    SessionInjections {
        preamble: None,
        tools: Some(
            ["read", "grep", "glob", "ls", "bash", PROPOSE_CONFIG_TOOL]
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
        ),
        finish: None,
        ask: Some(agent::AskMode::Generic),
        protect: None,
        before_done: None,
    }
}

/// 落一份盘面配置到根（自动建域目录）。
fn write_config_file(root: &Path, content: &str) {
    let path = foundation::layout::config_path(root);
    std::fs::create_dir_all(path.parent().expect("配置路径应有父目录")).expect("建域目录失败");
    std::fs::write(path, content).expect("写配置文件失败");
}

/// 只读模式读到的 `context` 字段（root 来源的观测面）。
fn context_of(root: &Path) -> serde_json::Value {
    let context = ConfigContext::new(root.to_path_buf());
    let text = context
        .execute(&serde_json::json!({}))
        .unwrap_or_else(|error| panic!("只读模式应成功: {error}"));
    let payload: serde_json::Value = serde_json::from_str(&text).expect("输出为 JSON");
    payload["current"]["context"].clone()
}

/// 正向：名字含 `propose_config` + `workspace_root = Some(A)` → `Some`，读到的盘面来自 A。
#[test]
fn 铸造config上下文按名字包含且读盘来自该root() {
    let dir = workspace_root("mint-config-present");
    write_config_file(dir.path(), r#"{"context": "铸造根"}"#);
    let names: Vec<String> = config_injections().tools.expect("tools 在场");

    let minted = mint_config_context(&names, Some(dir.path())).expect("应铸造上下文");

    assert_eq!(
        context_of(dir.path()),
        serde_json::json!("铸造根"),
        "盘面自该 root 读取"
    );
    let text = minted
        .execute(&serde_json::json!({}))
        .expect("只读模式应成功");
    let payload: serde_json::Value = serde_json::from_str(&text).expect("输出为 JSON");
    assert_eq!(payload["current"]["context"], serde_json::json!("铸造根"));
}

/// 正向（主仓 root 非 exec root）：`mint_config_context(names, Some(A))` 与
/// `open.ctx.workspace_root = B` 同场构造 → 读到的盘面来自 A（配置权威在第 1 参，
/// 不在 exec root）。
#[test]
fn 铸造root取主仓而非会话执行根() {
    let main_repo = workspace_root("mint-config-main");
    write_config_file(main_repo.path(), r#"{"context": "主仓 A"}"#);
    let worktree = workspace_root("mint-config-worktree");
    write_config_file(worktree.path(), r#"{"context": "worktree B"}"#);

    // 会话执行根 = worktree（B）；主仓 root 注入 = A（`payload.workspace_root`）
    let open = open_with_injections(config_injections(), worktree.path().to_path_buf());
    assert_eq!(
        open.ctx.workspace_root,
        worktree.path(),
        "前置：会话执行根指向 B"
    );

    let minted = mint_config_context(
        open.injections.tools.as_deref().unwrap_or_default(),
        Some(main_repo.path()),
    )
    .expect("应铸造上下文");
    let text = minted
        .execute(&serde_json::json!({}))
        .expect("只读模式应成功");
    let payload: serde_json::Value = serde_json::from_str(&text).expect("输出为 JSON");

    assert_eq!(
        payload["current"]["context"],
        serde_json::json!("主仓 A"),
        "root MUST 取 payload.workspace_root（主仓），MUST NOT 取 SessionCtx.workspace_root"
    );
    assert_ne!(
        payload["current"]["context"],
        serde_json::json!("worktree B"),
        "取到 exec root 的盘面即红"
    );
}

/// 边界（矩阵 4 形态）：名字清单不含提案工具 → `None`（空 / 仅七内建 / 仅 archi 名 /
/// 仅 DB 名）。
#[test]
fn 铸造判据按精确名字包含四形态均不铸() {
    let dir = workspace_root("mint-config-none");
    let root = dir.path();
    let seven: Vec<String> = crate::sdk::mount::TOOL_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .collect();

    let cases: Vec<(&str, Vec<String>)> = vec![
        ("空清单", Vec::new()),
        ("仅七内建", seven.clone()),
        (
            "仅 archi 名",
            vec![crate::sdk::mount::ARCHI_MODULE_TOOL.to_owned()],
        ),
        (
            "仅 DB 名",
            vec![crate::sdk::mount::DB_TABLES_TOOL.to_owned()],
        ),
    ];
    for (tag, names) in cases {
        assert!(
            mint_config_context(&names, Some(root)).is_none(),
            "{tag}: 不铸 config 上下文"
        );
    }
}

/// 边界：`workspace_root = None` → `None`（即便名字在场；闸在「主仓 root 在场才铸」）。
#[test]
fn 铸造闸在主仓root在场() {
    let names: Vec<String> = config_injections().tools.expect("tools 在场");
    assert!(
        mint_config_context(&names, None).is_none(),
        "root 缺席 → 不铸（工具调用将以 is_error 回灌）"
    );
}

/// 边界（矩阵 3 形态）：root 形态不做有效性校验（空串 / 不存在 / 超长均铸）。
#[test]
fn 铸造不做root有效性校验三形态均铸() {
    let names: Vec<String> = config_injections().tools.expect("tools 在场");
    let long = "z".repeat(4000);
    for root in [
        PathBuf::new(),
        PathBuf::from("Z:/absent-config-root"),
        PathBuf::from(long),
    ] {
        assert!(
            mint_config_context(&names, Some(&root)).is_some(),
            "root 有效性校验归命令层与读盘分支：{root:?} 仍铸造"
        );
    }
}

/// 异常（矩阵 2 形态）：近似名（尾空白 / 驼峰）→ `None`（精确名判据）。
#[test]
fn 铸造判据精确名不归一() {
    let dir = workspace_root("mint-config-alias");
    for names in [
        vec!["propose_config ".to_owned()],
        vec!["ProposeConfig".to_owned()],
        vec!["propose_configx".to_owned()],
    ] {
        assert!(
            mint_config_context(&names, Some(dir.path())).is_none(),
            "近似名 {names:?} 不铸造（精确相等判据）"
        );
    }
}

/// 正向（per-turn 装配点，组合）：config 六名注入面 + 主仓 root 注入 + 双根构造
/// → 模型调 `propose_config({})` 的结果来自主仓 root 的盘面（装配点取
/// `open.injections.tools` + `payload.workspace_root`，不取 `ctx.workspace_root`）。
#[tokio::test]
async fn 泵内装配config上下文取主仓root的盘面() {
    let provider = ScriptedProvider::new(
        "pump-config",
        vec![
            sse_generic_tool_call("tu_config_pump", PROPOSE_CONFIG_TOOL, serde_json::json!({})),
            sse_stop("已取盘面"),
        ],
    );
    let main_repo = workspace_root("pump-config-main");
    write_config_file(main_repo.path(), r#"{"context": "主仓注入"}"#);
    let worktree = workspace_root("pump-config-worktree");
    write_config_file(worktree.path(), r#"{"context": "执行根"}"#);

    let runner = SdkRunner::new(provider.config(), None, None, None)
        .with_workspace_root(main_repo.path().to_path_buf());
    let open = open_with_injections(config_injections(), worktree.path().to_path_buf());
    let mut session = runner.open_session(open).expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "取一下配置盘面".to_owned(),
        })
        .await
        .expect("问题送达");

    let events = drain_session_events(&mut session).await;
    let (content, is_error) =
        tool_result_of(&events, "tu_config_pump").expect("propose_config 调用有配对结果");
    assert!(!is_error, "上下文装配到位（非「未装配」错误面）");
    let payload: serde_json::Value = serde_json::from_str(&content)
        .unwrap_or_else(|error| panic!("结果应为 JSON: {content}（{error}）"));
    assert_eq!(
        payload["current"]["context"],
        serde_json::json!("主仓注入"),
        "泵内装配点取 payload.workspace_root（主仓），不取 ctx.workspace_root"
    );
}

// ---------------------------------------------------------------------------
// 本变更：收口前钩子 per-turn 铸造（`runner::mint_before_done` 档位映射）
// ---------------------------------------------------------------------------

/// 正向 / 边界（表驱动）：`None` → 不装配；`ArchiPreclose` → 装配（loop 侧可辨
/// 的 `Some` 形态）。判据是注入面显式档位，不看 `preamble` / 工具名。
#[test]
fn mint_before_done档位映射() {
    assert!(mint_before_done(None).is_none(), "None 即不装配（零开销）");
    assert!(
        mint_before_done(Some(agent::BeforeDoneSpec::ArchiPreclose)).is_some(),
        "ArchiPreclose 档位铸造收口前自检钩子"
    );
}

/// 一段「调任意工具」的流（工具名 + 完整参数单块；`propose_config` 等专用工具用）。
fn sse_generic_tool_call(
    tool_call_id: &str,
    tool_name: &str,
    arguments: serde_json::Value,
) -> String {
    let mut body = String::new();
    body.push_str(&sse_data(&serde_json::json!({
        "id": "chatcmpl-tool",
        "object": "chat.completion.chunk",
        "choices": [{
            "index": 0,
            "delta": {
                "tool_calls": [{
                    "index": 0,
                    "id": tool_call_id,
                    "type": "function",
                    "function": {
                        "name": tool_name,
                        "arguments": arguments.to_string(),
                    },
                }],
            },
        }],
    })));
    body.push_str(&sse_data(&serde_json::json!({
        "id": "chatcmpl-tool",
        "object": "chat.completion.chunk",
        "choices": [{"index": 0, "delta": {}, "finish_reason": "tool_calls"}],
    })));
    body.push_str(
        "data: [DONE]

",
    );
    body
}

// ---------------------------------------------------------------------------
// 本变更：写模型工具的保护闸接线（`with_protect` 恰一处）
// ---------------------------------------------------------------------------

/// 保护闸接线用的健康模型（单文件：一个 package + 两 module 兄弟）。
const PROTECT_CHAIN_MODEL_FILE: &str = "01-core.toml";

const PROTECT_CHAIN_MODEL: &str = concat!(
    "# 保护闸模型\n",
    "[element.\"Gamma\"]\n",
    "kind = \"package\"\n",
    "\n",
    "[element.\"Gamma.Auth\"]\n",
    "kind = \"module\"\n",
    "path = [\"./src/auth/\"]\n",
    "\n",
    "[element.\"Gamma.Billing\"]\n",
    "kind = \"module\"\n",
    "path = [\"./src/billing/\"]\n",
);

/// 落一份用户写保护配置（绝对 glob：相对 glob 会按 `**/` 前缀归一，跨平台匹配面
/// 不稳）。
fn write_protect_config(root: &Path, model_glob: &str) {
    let config = serde_json::json!({
        "write_protection": {
            "files": [{ "glob": model_glob, "reason": "架构模型只经写工具" }]
        }
    });
    let config_path = foundation::layout::config_path(root);
    std::fs::create_dir_all(config_path.parent().expect("配置有父目录")).expect("建配置目录失败");
    std::fs::write(
        &config_path,
        serde_json::to_string_pretty(&config).expect("配置序列化"),
    )
    .expect("写配置文件失败");
}

/// 正向（组合：mint 铸造链 → `with_protect` → `execute`）：用户规则命中**解析后的
/// 目标文件** ⇒ 装配出的上下文调写臂得拒串，且与 `ProtectRules::evaluate_target`
/// 直调**逐字相同**（同一规则序、同一拒串族、占位已替换）、零落盘；未命中 ⇒ 同一
/// 装配链写入成功；`with_protect` 链式注入不改 `root`（读臂响应与未注入时逐字相同）。
#[tokio::test]
async fn 装配侧同一规则集接线() {
    use crate::sdk::mount::{ARCHI_ELEMENT_TOOL, ARCHI_MODULE_TOOL};
    use crate::sdk::protect::ProtectRules;

    let dir = workspace_root("runner-protect-chain");
    archi_write_model(dir.path(), PROTECT_CHAIN_MODEL_FILE, PROTECT_CHAIN_MODEL);
    let root = dir.path().to_path_buf();
    let root_text = dir.path().to_string_lossy().replace('\\', "/");
    write_protect_config(
        &root,
        &format!("{root_text}/.dev-team/architecture/graph/model/**"),
    );

    // 期望拒串取自同一规则集的直调入口（后置于落点解析的保护闸判据）
    let target = foundation::layout::archi_graph_model_dir(&root).join(PROTECT_CHAIN_MODEL_FILE);
    let rules = ProtectRules::load(Some(root.as_path()));
    let expected_denial = rules
        .evaluate_target(ARCHI_ELEMENT_TOOL, &target)
        .expect("用户规则覆盖模型目录（规则装配即被测面）");
    assert!(
        !expected_denial.contains("%s") && !expected_denial.contains("%t"),
        "拒串占位已替换为路径与工具名：{expected_denial}"
    );
    let before = std::fs::read(&target).expect("读模型失败");

    // 装配链：铸造（写名在场即铸）→ 同一规则集注入 → 写臂
    let minted = mint_archi_context(&[ARCHI_ELEMENT_TOOL.to_owned()], &root)
        .expect("写名在场即铸（铸造链起手）");
    let error = minted
        .with_protect(rules)
        .execute(
            ARCHI_ELEMENT_TOOL,
            &serde_json::json!({
                "action": "upsert",
                "element": "Gamma.Auth",
                "summary": "被拒",
            }),
        )
        .await
        .expect_err("命中用户规则必须拒写");
    assert_eq!(
        error, expected_denial,
        "拒串与 `ProtectRules::evaluate_target` 直调逐字相同"
    );
    assert_eq!(
        std::fs::read(&target).expect("读模型失败"),
        before,
        "拒写零落盘（盘上字节逐字不变）"
    );

    // `with_protect` 不改 `root`：读臂响应与未注入规则集时逐字相同
    let plain = mint_archi_context(&[ARCHI_MODULE_TOOL.to_owned()], &root).expect("读名在场即铸");
    let plain_text = plain
        .execute(ARCHI_MODULE_TOOL, &serde_json::json!({}))
        .await
        .expect("读臂应成功");
    let injected = mint_archi_context(&[ARCHI_MODULE_TOOL.to_owned()], &root)
        .expect("读名在场即铸")
        .with_protect(ProtectRules::load(Some(root.as_path())));
    let injected_text = injected
        .execute(ARCHI_MODULE_TOOL, &serde_json::json!({}))
        .await
        .expect("读臂应成功");
    assert_eq!(
        injected_text, plain_text,
        "`with_protect` 链式注入不改 `root`（读臂响应逐字相同）"
    );

    // 未命中：另一根无用户规则 ⇒ 同一装配链写入成功
    let open_dir = workspace_root("runner-protect-chain-pass");
    archi_write_model(
        open_dir.path(),
        PROTECT_CHAIN_MODEL_FILE,
        PROTECT_CHAIN_MODEL,
    );
    let open_root = open_dir.path().to_path_buf();
    let context = mint_archi_context(&[ARCHI_ELEMENT_TOOL.to_owned()], &open_root)
        .expect("写名在场即铸")
        .with_protect(ProtectRules::load(Some(open_root.as_path())));
    let text = context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &serde_json::json!({
                "action": "upsert",
                "element": "Gamma.Auth",
                "summary": "放行",
            }),
        )
        .await
        .expect("未命中规则即写入成功");
    let payload: serde_json::Value = serde_json::from_str(&text).expect("写响应为 JSON 串");
    assert_eq!(
        payload["changed"],
        serde_json::json!(["summary"]),
        "未命中规则 ⇒ 写入生效"
    );
}

/// 正向（组合：mint 铸造链 → `with_protect` → `execute`，两写臂各一条）：铸出的
/// 上下文经同一规则集注入后两写工具均可落盘——铸造链行为面不只看 `Some`，还要看
/// 写臂能走到落盘。
#[tokio::test]
async fn mint铸造链两写工具均可执行() {
    use crate::sdk::mount::{ARCHI_ELEMENT_TOOL, ARCHI_RELATION_TOOL};
    use crate::sdk::protect::ProtectRules;

    let dir = workspace_root("runner-mint-write-chain");
    archi_write_model(dir.path(), PROTECT_CHAIN_MODEL_FILE, PROTECT_CHAIN_MODEL);
    let root = dir.path().to_path_buf();
    let rules = ProtectRules::load(Some(root.as_path()));

    let element_context = mint_archi_context(&[ARCHI_ELEMENT_TOOL.to_owned()], &root)
        .expect("元素写名在场即铸")
        .with_protect(rules.clone());
    let text = element_context
        .execute(
            ARCHI_ELEMENT_TOOL,
            &serde_json::json!({
                "action": "upsert",
                "element": "Gamma.Auth",
                "summary": "认证",
            }),
        )
        .await
        .unwrap_or_else(|error| panic!("装配链上元素写应成功: {error}"));
    let payload: serde_json::Value = serde_json::from_str(&text).expect("写响应为 JSON 串");
    assert_eq!(payload["action"], serde_json::json!("upsert"), "动作回显");

    let relation_context = mint_archi_context(&[ARCHI_RELATION_TOOL.to_owned()], &root)
        .expect("关系写名在场即铸")
        .with_protect(rules);
    let text = relation_context
        .execute(
            ARCHI_RELATION_TOOL,
            &serde_json::json!({
                "action": "upsert",
                "from": "Gamma.Auth",
                "to": "Gamma.Billing",
            }),
        )
        .await
        .unwrap_or_else(|error| panic!("装配链上关系写应成功: {error}"));
    let payload: serde_json::Value = serde_json::from_str(&text).expect("写响应为 JSON 串");
    assert_eq!(payload["from"], serde_json::json!("Gamma.Auth"), "起点回显");
    assert_eq!(
        payload["to"],
        serde_json::json!("Gamma.Billing"),
        "终点回显"
    );
    assert_eq!(
        payload["warnings"],
        serde_json::json!([]),
        "关系写薄形恒空 warnings"
    );
}

/// 异常（源码锚）：`session_pump` 的接线形态——`with_protect(` 在 `runner.rs` 恰一处、
/// 规则集来源仍是唯一装配点（`ProtectRules::load(`）。
#[test]
fn 接线形态源码锚() {
    let source = include_str!("runner.rs");
    assert_eq!(
        source.matches("with_protect(").count(),
        1,
        "写臂保护闸接线恰一处"
    );
    assert_eq!(
        source.matches(".with_protect(protect.clone())").count(),
        1,
        "接线形态：装配后的同一 `ProtectRules` 注入（`with_writer` 链上仍恰一处）"
    );
    assert!(
        source.contains("ProtectRules::load("),
        "规则集来源仍是唯一装配点"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`archi_generate` 的铸造判据位（`generate`）与写盘端口的泵内接线
//
// 观测口径：`ArchiContext.generate` / `.writer` 为私有面，行为面经两条通路取证——
// ① `archi_api` 的 `remedy`（`generate` 位的唯一消费者，三态投影）；
// ② 泵内模型的 `archi_generate` 调用结果（writer 接线的结果面）。
// ---------------------------------------------------------------------------

/// 桩写盘端口：记录每次 `(root, files)` 并回传「全部写入」的构造值（不碰盘、不复制
/// 渲染 / 比对 / 写盘）。
#[derive(Default)]
struct RecordingArtifactWriter {
    calls: std::sync::Mutex<Vec<(PathBuf, Vec<archi::GeneratedFile>)>>,
}

impl RecordingArtifactWriter {
    fn calls(&self) -> Vec<(PathBuf, Vec<archi::GeneratedFile>)> {
        self.calls.lock().expect("桩锁未中毒").clone()
    }
}

impl archi::ArtifactWriter for RecordingArtifactWriter {
    fn write(
        &self,
        root: &Path,
        files: &[archi::GeneratedFile],
    ) -> Result<archi::ArchiApiWriteOutcome, String> {
        self.calls
            .lock()
            .expect("桩锁未中毒")
            .push((root.to_path_buf(), files.to_vec()));
        Ok(archi::ArchiApiWriteOutcome {
            written: files
                .iter()
                .map(|file| archi::display(root, &file.path))
                .collect(),
            unchanged: Vec::new(),
        })
    }
}

/// 生成物面「有差异」的根（`Gamma.Auth` 声明入口 + 在盘源文件 + 一份有类型的接口定义，
/// `.i.ts` 尚未落盘）：`artifact_check` 恒报 `missing` 一条 ⇒ `remedy` 的第二 / 第三态
/// 判据成立。
fn generate_differing_root(tag: &str) -> tempfile::TempDir {
    let dir = workspace_root(tag);
    archi_write_model(
        dir.path(),
        "01-generate.toml",
        concat!(
            "[element.\"Gamma\"]\n",
            "kind = \"package\"\n",
            "\n",
            "[element.\"Gamma.Auth\"]\n",
            "kind = \"module\"\n",
            "entry = \"src/auth/lib.ts\"\n",
            "path = [\"./src/auth/\"]\n",
        ),
    );
    // 入口源文件 + 一份有类型的接口定义：应生成集因此非空（`src/auth/lib.i.ts` 尚未落盘）
    let source = dir.path().join("src").join("auth");
    std::fs::create_dir_all(&source).expect("建源码目录失败");
    std::fs::write(
        source.join("lib.ts"),
        "export interface Token { value: string }\n",
    )
    .expect("写入口源文件失败");
    let schema_dir = foundation::layout::archi_models_dir(dir.path()).join("Gamma");
    std::fs::create_dir_all(&schema_dir).expect("建契约目录失败");
    // 接口定义按 `validate_schema` 的六道闸写：`$id` / `title` 与 FQN 逐字一致，`$defs`
    // 每个名字在 `properties` 里有一条 `$ref` 镜像
    std::fs::write(
        schema_dir.join("Auth.schema.json"),
        concat!(
            "{\"$id\": \"Gamma.Auth.schema.json\", \"title\": \"Gamma.Auth\",",
            " \"$defs\": {\"Token\": {\"type\": \"object\", \"properties\": {}}},",
            " \"properties\": {\"Token\": {\"$ref\": \"#/$defs/Token\"}}}\n",
        ),
    )
    .expect("写接口定义失败");
    dir
}

/// `archi_api(check)` 的 `remedy`（`generate` 位的唯一消费者）。
async fn remedy_of(context: &crate::sdk::archi_tool::ArchiContext) -> serde_json::Value {
    let text = context
        .execute(
            crate::sdk::mount::ARCHI_API_TOOL,
            &serde_json::json!({ "action": "check" }),
        )
        .await
        .expect("check 应成功");
    let payload: serde_json::Value = serde_json::from_str(&text).expect("check 结果为 JSON 串");
    payload
        .get("remedy")
        .cloned()
        .unwrap_or_else(|| panic!("`remedy` 键恒在场：{payload}"))
}

/// 正向：仅 `archi_generate` 在清单内 ⇒ 仍铸上下文（`Some`）且 `generate` 位为真
/// （`remedy` 指向该工具）；仅 `archi_api` 而清单无 `archi_generate` ⇒ 铸上下文但
/// `generate` 位为假（`remedy` 指向架构页会话，`implement/executor` 形态）。
#[tokio::test]
async fn 生成物写判据位按名字清单置位() {
    use crate::sdk::mount::{ARCHI_API_TOOL, ARCHI_GENERATE_TOOL};

    let dir = generate_differing_root("mint-generate-bit");
    let root = dir.path().to_path_buf();

    let with_generate = mint_archi_context(&[ARCHI_GENERATE_TOOL.to_owned()], &root)
        .expect("仅含生成物写名亦铸上下文（否则 remedy 第二态与生成臂同时不可达）");
    let remedy = remedy_of(&with_generate).await;
    let remedy = remedy.as_str().expect("有差异 ⇒ remedy 非 null");
    assert!(
        remedy.contains("调 `archi_generate`"),
        "第二态指向专用写工具：{remedy}"
    );
    assert!(
        remedy.contains("MUST NOT 手改生成物"),
        "第二态仍载手改禁令：{remedy}"
    );

    let without_generate =
        mint_archi_context(&[ARCHI_API_TOOL.to_owned()], &root).expect("只读名在场亦铸上下文");
    let remedy = remedy_of(&without_generate).await;
    let remedy = remedy.as_str().expect("有差异 ⇒ remedy 非 null");
    assert!(
        remedy.contains("架构页会话"),
        "第三态指向架构页会话：{remedy}"
    );
    assert!(
        !remedy.contains("调 `archi_generate`"),
        "第三态不许诺未下发工具：{remedy}"
    );
    assert!(
        remedy.contains("MUST NOT 手改生成物"),
        "第三态仍载手改禁令：{remedy}"
    );
}

/// 边界：八名同时在 ⇒ `generate` 位仍为真（不因名单变长而失真）；零差异根 ⇒ `remedy`
/// 为 `null`（三态第一态，与 `generate` 位无关）。
#[tokio::test]
async fn 生成物写判据位八名同在仍为真() {
    use crate::sdk::mount::{
        ARCHI_API_TOOL, ARCHI_DRIFT_TOOL, ARCHI_ELEMENT_TOOL, ARCHI_GENERATE_TOOL,
        ARCHI_MODULE_TOOL, ARCHI_RELATION_TOOL, ARCHI_SCAFFOLD_TOOL, ARCHI_SEARCH_TOOL,
    };

    let dir = generate_differing_root("mint-generate-all-names");
    let root = dir.path().to_path_buf();
    let names: Vec<String> = [
        ARCHI_MODULE_TOOL,
        ARCHI_SEARCH_TOOL,
        ARCHI_API_TOOL,
        ARCHI_DRIFT_TOOL,
        ARCHI_SCAFFOLD_TOOL,
        ARCHI_ELEMENT_TOOL,
        ARCHI_RELATION_TOOL,
        ARCHI_GENERATE_TOOL,
    ]
    .iter()
    .map(|name| (*name).to_owned())
    .collect();
    let context = mint_archi_context(&names, &root).expect("八名任一在场即铸");
    let remedy = remedy_of(&context).await;
    assert!(
        remedy
            .as_str()
            .is_some_and(|text| text.contains("调 `archi_generate`")),
        "八名同在时 generate 位仍置位：{remedy}"
    );

    // 零元素的根：应生成集为空 ⇒ 有差异面归零（`remedy` 为 null），键恒在场的判据由下面的
    // 存在性断言承担（null 亦出键）
    let sparse = workspace_root("mint-generate-sparse");
    archi_write_model(
        sparse.path(),
        "01-empty.toml",
        concat!("[element.\"Gamma\"]\n", "kind = \"package\"\n"),
    );
    let context =
        mint_archi_context(&[ARCHI_GENERATE_TOOL.to_owned()], sparse.path()).expect("铸上下文");
    let payload_text = context
        .execute(ARCHI_API_TOOL, &serde_json::json!({ "action": "check" }))
        .await
        .expect("check 应成功");
    let payload: serde_json::Value = serde_json::from_str(&payload_text).expect("JSON 串");
    assert!(
        payload.get("remedy").is_some(),
        "`remedy` 键恒在场（null 亦出键）：{payload}"
    );
}

/// 异常（反向，位间解耦）：`generate` 位与 writer 位解耦——仅含生成物写名且**未**注入
/// writer 时上下文仍在（`generate` 仍为真），执行体以装配缺失 `Err` 回灌（MUST NOT 静默
/// 降为 false）。
#[tokio::test]
async fn 生成物写判据位与writer位解耦() {
    use crate::sdk::mount::{ARCHI_API_TOOL, ARCHI_GENERATE_TOOL};

    let dir = generate_differing_root("mint-generate-decoupled");
    let root = dir.path().to_path_buf();
    let context = mint_archi_context(&[ARCHI_GENERATE_TOOL.to_owned()], &root)
        .expect("未注入 writer 亦铸上下文（两判据解耦）");

    let remedy = remedy_of(&context).await;
    assert!(
        remedy
            .as_str()
            .is_some_and(|text| text.contains("调 `archi_generate`")),
        "generate 位不因 writer 缺席静默降为 false：{remedy}"
    );

    let error = context
        .execute(ARCHI_GENERATE_TOOL, &serde_json::json!({}))
        .await
        .expect_err("未注入 writer ⇒ 装配缺失 Err");
    assert!(
        error.contains("写盘端口未装配") && error.contains(ARCHI_GENERATE_TOOL),
        "文案点名装配缺失与工具名：{error}"
    );

    // 对照：同一个上下文里 `archi_api` 仍可用（解耦的正面证据）
    assert!(
        context
            .execute(ARCHI_API_TOOL, &serde_json::json!({ "action": "check" }))
            .await
            .is_ok(),
        "只读臂不受 writer 位影响"
    );
}

/// 注入面：`archi_generate` 名在清单内即可铸（铸造判据八名之一），下发面由
/// `mount::definitions` 按清单序给出该定义。
#[tokio::test]
async fn 生成物写名在清单内即铸上下文() {
    use crate::sdk::mount::{ARCHI_GENERATE_TOOL, TOOL_NAMES};

    let dir = workspace_root("mint-generate-names");
    let mut names: Vec<String> = TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect();
    names.push(ARCHI_GENERATE_TOOL.to_owned());
    let context = mint_archi_context(&names, dir.path()).expect("含生成物写名即铸");
    drop(context);
    assert!(
        mint_archi_context(&names[..TOOL_NAMES.len()], dir.path()).is_none(),
        "七内建名不含 archi 名 ⇒ None（判据不被新名放宽）"
    );
}

/// 正向（泵内接线）：`with_artifact_writer(Some(桩))` → 模型调 `archi_generate` 时端口收到
/// 本会话 cwd 的应生成集（`files` 非空），工具响应三键齐备且 `conflicts` 空。
#[tokio::test]
async fn 泵内铸archi上下文携带注入的写盘端口() {
    use crate::sdk::mount::ARCHI_GENERATE_TOOL;

    let provider = ScriptedProvider::new(
        "pump-generate",
        vec![
            sse_generic_tool_call(
                "tu_generate_pump",
                ARCHI_GENERATE_TOOL,
                serde_json::json!({}),
            ),
            sse_stop("已生成"),
        ],
    );
    let dir = generate_differing_root("pump-generate-root");
    let writer = Arc::new(RecordingArtifactWriter::default());
    let runner = SdkRunner::new(provider.config(), None, None, None)
        .with_artifact_writer(Some(writer.clone() as Arc<dyn archi::ArtifactWriter>));

    let open = open_with_injections(
        SessionInjections {
            preamble: None,
            tools: Some(vec![ARCHI_GENERATE_TOOL.to_owned()]),
            finish: None,
            ask: None,
            protect: None,
            before_done: None,
        },
        dir.path().to_path_buf(),
    );
    let mut session = runner.open_session(open).expect("open 应成功");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "生成一次".to_owned(),
        })
        .await
        .expect("问题送达");
    let events = drain_session_events(&mut session).await;

    let (content, is_error) =
        tool_result_of(&events, "tu_generate_pump").expect("该调用有配对结果");
    assert!(!is_error, "上下文装配到位（非装配缺失错误面）：{content}");
    let payload: serde_json::Value = serde_json::from_str(&content).expect("结果为 JSON 串");
    for key in ["written", "unchanged", "conflicts"] {
        assert!(
            payload.get(key).is_some(),
            "响应三键齐备（含 `{key}`）：{payload}"
        );
    }
    assert_eq!(
        payload["conflicts"],
        serde_json::json!([]),
        "无保护命中 ⇒ 冲突空"
    );

    let calls = writer.calls();
    assert_eq!(calls.len(), 1, "端口恰被调用一次");
    assert_eq!(
        calls[0].0,
        dir.path(),
        "端口收到的 root = 会话 cwd（change 会话即 worktree）"
    );
    assert!(
        !calls[0].1.is_empty(),
        "应生成集非空（`src/auth/lib.i.ts` 尚未落盘）"
    );
}

/// 异常（泵内）：未调 builder ⇒ 上下文 writer 缺席，模型硬调 `archi_generate` 得装配缺失
/// `is_error`（open 不 panic、`None` 不被变成「写盘关闭」的静默成功）。
#[tokio::test]
async fn 未注入写盘端口时泵内执行体装配缺失() {
    use crate::sdk::mount::ARCHI_GENERATE_TOOL;

    let provider = ScriptedProvider::new(
        "pump-generate-absent",
        vec![
            sse_generic_tool_call(
                "tu_generate_absent",
                ARCHI_GENERATE_TOOL,
                serde_json::json!({}),
            ),
            sse_stop("已收口"),
        ],
    );
    let dir = generate_differing_root("pump-generate-absent-root");
    let runner = SdkRunner::new(provider.config(), None, None, None);
    let open = open_with_injections(
        SessionInjections {
            preamble: None,
            tools: Some(vec![ARCHI_GENERATE_TOOL.to_owned()]),
            finish: None,
            ask: None,
            protect: None,
            before_done: None,
        },
        dir.path().to_path_buf(),
    );
    let mut session = runner.open_session(open).expect("缺省缺 writer 不 panic");
    session
        .questions
        .send(agent::TurnQuestion {
            prompt: "未装配也要能跑".to_owned(),
        })
        .await
        .expect("问题送达");
    let events = drain_session_events(&mut session).await;

    let (content, is_error) =
        tool_result_of(&events, "tu_generate_absent").expect("该调用有配对结果");
    assert!(is_error, "装配缺失为错误面：{content}");
    assert!(
        content.contains("写盘端口未装配"),
        "文案点名装配缺失：{content}"
    );
}

/// 边界：`with_artifact_writer` 两形态（`Some` / `None`）均可构造且 `open()` 成功；与
/// `with_ask_port` / `with_max_tokens` 双向续链后两载荷互不覆盖。
#[tokio::test]
async fn with_artifact_writer两形态均可构造并open() {
    let writer = Arc::new(RecordingArtifactWriter::default());
    for (label, payload) in [
        (
            "Some",
            Some(writer.clone() as Arc<dyn archi::ArtifactWriter>),
        ),
        ("None", None),
    ] {
        let runner =
            SdkRunner::new(complete_config(), None, None, None).with_artifact_writer(payload);
        let first = first_event_with_injections(runner, open_new()).await;
        assert!(
            matches!(first, agent::AgentEventKind::RunStarted { .. }),
            "{label} 形态 open 成功"
        );
    }

    // 双向续链：两种顺序都可构造且两载荷不互相覆盖（`max_tokens` 面行为一致）
    for (label, runner) in [
        (
            "writer → max_tokens",
            SdkRunner::new(complete_config(), None, None, None)
                .with_artifact_writer(Some(writer.clone() as Arc<dyn archi::ArtifactWriter>))
                .with_max_tokens(Some(8_192)),
        ),
        (
            "max_tokens → writer",
            SdkRunner::new(complete_config(), None, None, None)
                .with_max_tokens(Some(8_192))
                .with_artifact_writer(Some(writer.clone() as Arc<dyn archi::ArtifactWriter>)),
        ),
    ] {
        let first = first_event_with_injections(runner, open_new()).await;
        assert!(
            matches!(first, agent::AgentEventKind::RunStarted { .. }),
            "{label}：续链后 open 成功"
        );
    }
}

/// 正向（源码锚，注入链第 3/4 跳）：`runner.rs` 内 `PumpPayload` 含 `artifact_writer`
/// 字段、`open_session` 载荷字面量填 `self.artifact_writer.clone()`、`session_pump` 链
/// `.with_writer(…)` 各恰一处。
#[test]
fn 注入链源码锚_三处接线各恰一处() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sdk/runner.rs"),
    )
    .expect("读取 runner.rs");
    assert_eq!(
        source
            .matches("artifact_writer: self.artifact_writer.clone(),")
            .count(),
        1,
        "open_session 载荷字面量恰一处"
    );
    assert_eq!(
        source
            .matches(".with_writer(payload.artifact_writer.clone())")
            .count(),
        1,
        "session_pump 链的 with_writer 恰一处"
    );
    assert_eq!(
        source
            .matches("artifact_writer: Option<Arc<dyn archi::ArtifactWriter>>,")
            .count(),
        2,
        "两处字段（runner 与泵载荷）皆 trait object 形态"
    );
    assert!(
        !source.contains("ArchiArtifactWriter"),
        "具体实现类型在本文件零命中（只持 trait object）"
    );
}

/// 边界（源码锚）：铸造调用的 root 取 `open.ctx.workspace_root`（会话 cwd；change 会话 =
/// worktree），**不取** `PumpPayload.workspace_root`（主仓根）——生成落点与会话 cwd 同源。
#[test]
fn 注入链源码锚_root取会话cwd() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sdk/runner.rs"),
    )
    .expect("读取 runner.rs");
    let call_at = source
        .find("let archi = mint_archi_context(")
        .expect("铸造调用在案");
    let call = source[call_at..]
        .lines()
        .take(5)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        call.contains("&open.ctx.workspace_root"),
        "铸造 root 取会话 cwd：{call}"
    );
    assert!(
        !call.contains("payload.workspace_root"),
        "铸造 root 不取主仓根：{call}"
    );
}

/// 异常（源码锚，反向）：该字段路径零 `unwrap()` / 零 `expect(` / 零 `#[cfg(test)]` 分支
/// （absent 走 `Option` 语义，不 panic）。
#[test]
fn 注入链源码锚_零unwrap且零cfg分支() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sdk/runner.rs"),
    )
    .expect("读取 runner.rs");
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            continue;
        }
        if !trimmed.contains("artifact_writer") {
            continue;
        }
        assert!(
            !trimmed.contains("unwrap()") && !trimmed.contains("expect("),
            "端口字段行零 unwrap / expect：{line}"
        );
        assert!(
            !trimmed.contains("#[cfg(test)]"),
            "端口字段行零测试分支：{line}"
        );
        assert!(
            !trimmed.contains("ArchiArtifactWriter"),
            "具体实现类型不出现在 runner：{line}"
        );
    }
}
