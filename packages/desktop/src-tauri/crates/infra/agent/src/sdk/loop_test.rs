use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use futures::StreamExt;
use rig::completion::{CompletionRequest, CompletionResponse, FinishReason, Usage};
use rig::driver::{DynModel, Exchange, Model, Opened, Opening, Transport};
use rig::error::ProviderError;
use rig::message::{AssistantContent, CallId, Message, ToolName, UserContent};
use rig::operation::{Completion, Finish};
use rig::test_utils::{mock_final, MockFrame, MockScript, MockStreamEvent};
use rig::wire::Mode;
use tokio::sync::mpsc;

use agent::{AgentDelta, AgentEventKind, AgentMessageRole, AgentPermissionMode, RunHandle};

use crate::sdk::context::ContextDefense;
use crate::sdk::r#loop::{self, LoopTurn};

// ---------------------------------------------------------------------------
// 装置：tempdir cwd、假流缝模型（MockScript wire + 脚本化 transport）、loop 直驱回收
// ---------------------------------------------------------------------------

fn tempdir(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("sdk-loop-test-{tag}-"))
        .tempdir()
        .expect("创建合成目录失败")
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("创建父目录失败");
    }
    std::fs::write(path, content).expect("写文件失败");
}

/// 假流缝状态：逐轮预录流事件脚本 + unary 摘要结局序列 + 请求捕获 + 流起手
/// 失败 + 悬挂装置 + 轮间改写钩子（经 Arc 由模型句柄与 transport 克隆共享）。
struct FakeState {
    turns: Mutex<VecDeque<Vec<MockStreamEvent>>>,
    requests: Mutex<Vec<CompletionRequest>>,
    stream_failure: Option<String>,
    completion_outcomes: Mutex<VecDeque<Result<String, String>>>,
    rewrite_on_first_stream: Mutex<Option<(PathBuf, String)>>,
    hang: Option<HangPoint>,
    flaky: Mutex<VecDeque<StreamGlitch>>,
    /// 单点故障注入：第 N 次流请求（1 起）失败一次（续跑不吃重试预算用例）
    fail_at_request: Mutex<Option<(usize, String)>>,
    /// 流请求点钩子队列（每次流请求弹一条执行）：补充说明 drain 用例在「流式
    /// 中到达」的窗口推入消息 / 置位停止，免计时器同步
    stream_hooks: Mutex<VecDeque<StreamHook>>,
}

/// 流请求点钩子（`FnOnce` 而非 `FnMut`：外部动作恰执行一次）。
type StreamHook = Box<dyn FnOnce() + Send>;

/// 悬挂点：`Request` = 首帧永不到达（发送 / 响应头相位死）；`Stream` = 首帧
/// 之后无新帧且永不 EOF（帧间死）。
#[derive(Clone, Copy)]
enum HangPoint {
    Request,
    Stream,
}

/// 流故障单点注入（重试路径用例装置）：前 N 次流请求按脚本故障，弹空后
/// 走正常轮脚本——「首发故障，重发成功」形态。
enum StreamGlitch {
    /// 流起手即失败（Opened::failed——对应流 Err 路径）
    Fail(String),
    /// 悬挂（首帧永不到达 / 首帧后无新帧）
    Hang(HangPoint),
}

/// 悬挂 Opening 装置（恒悬挂与单点注入共享）。
fn hanging_opening(point: HangPoint) -> Opening<MockFrame> {
    match point {
        HangPoint::Request => Opening::new(std::future::pending()),
        HangPoint::Stream => Opening::ready(Opened::new(
            futures::stream::iter([Ok(MockFrame::Event(MockStreamEvent::Text(
                "首帧".to_owned(),
            )))])
            .chain(futures::stream::pending()),
        )),
    }
}

/// 假流缝模型句柄（断言面：请求捕获 / 钩子装配；`erased` 产物供 loop 消费）。
#[derive(Clone)]
struct FakeModel {
    state: Arc<FakeState>,
}

impl FakeModel {
    fn with_turns(turns: Vec<Vec<MockStreamEvent>>) -> Self {
        Self {
            state: Arc::new(FakeState {
                turns: Mutex::new(turns.into()),
                ..empty_state()
            }),
        }
    }

    fn failing(error: &str) -> Self {
        Self {
            state: Arc::new(FakeState {
                stream_failure: Some(error.to_owned()),
                ..empty_state()
            }),
        }
    }

    fn hanging(point: HangPoint) -> Self {
        Self {
            state: Arc::new(FakeState {
                hang: Some(point),
                ..empty_state()
            }),
        }
    }

    /// 两轮假流 + L3 摘要 unary 预编程序列（摘要成功文本 / Err 驱动降级）。
    fn with_turns_and_completions(
        turns: Vec<Vec<MockStreamEvent>>,
        outcomes: Vec<Result<String, String>>,
    ) -> Self {
        let model = Self::with_turns(turns);
        *model
            .state
            .completion_outcomes
            .lock()
            .expect("序列锁不可中毒") = outcomes.into();
        model
    }

    /// 首次流请求时改写文件（模拟 agent 会话中自改 AGENT.md；快照冻结后
    /// 下一轮 System 逐字不变）。
    fn rewrite_file_on_first_stream(&self, path: PathBuf, content: &str) {
        *self
            .state
            .rewrite_on_first_stream
            .lock()
            .expect("改写锁不可中毒") = Some((path, content.to_owned()));
    }

    /// 前 N 次流请求单点故障注入（重试路径用例：首发故障，重发走正常脚本）。
    fn flaky_first_streams(&self, glitches: Vec<StreamGlitch>) {
        *self.state.flaky.lock().expect("故障锁不可中毒") = glitches.into();
    }

    /// 第 N 次流请求（1 起）单点失败一次：弹空后走正常轮脚本——续跑不吃
    /// 重试预算用例的装置（故障落在续跑请求上，而非首发）。
    fn fail_at_stream_request(&self, index: usize, error: &str) {
        *self
            .state
            .fail_at_request
            .lock()
            .expect("单点故障锁不可中毒") = Some((index, error.to_owned()));
    }

    /// 追加一条流请求点钩子（按次弹用；补充说明「流式中到达」的同步装置）。
    fn push_stream_hook(&self, hook: StreamHook) {
        self.state
            .stream_hooks
            .lock()
            .expect("钩子队列锁不可中毒")
            .push_back(hook);
    }

    fn captured_requests(&self) -> Vec<CompletionRequest> {
        self.state
            .requests
            .lock()
            .expect("请求捕获锁不可中毒")
            .clone()
    }

    /// loop 消费面的擦除模型（MockScript wire + 同状态 transport，经真实
    /// driver 驱动——0.43 起 mock 面从模型 trait 挪到 transport 层）。
    fn erased(&self) -> DynModel<Completion> {
        Model::new(
            MockScript::default(),
            FakeTransport {
                state: Arc::clone(&self.state),
            },
        )
        .erase()
    }
}

/// 空基座状态（构造器 `..` 展开基）。
fn empty_state() -> FakeState {
    FakeState {
        turns: Mutex::new(VecDeque::new()),
        requests: Mutex::new(Vec::new()),
        stream_failure: None,
        completion_outcomes: Mutex::new(VecDeque::new()),
        rewrite_on_first_stream: Mutex::new(None),
        hang: None,
        flaky: Mutex::new(VecDeque::new()),
        fail_at_request: Mutex::new(None),
        stream_hooks: Mutex::new(VecDeque::new()),
    }
}

/// 假流缝 transport：脚本化 [`MockScript`] wire transport——请求捕获、逐轮
/// 流事件脚本（缺终局帧时补缺省 FinalResponse，沿 0.42「EOF 即收口」语义）、
/// unary 摘要结局、流起手失败与两相位悬挂装置。
#[derive(Clone)]
struct FakeTransport {
    state: Arc<FakeState>,
}

impl Transport<MockScript> for FakeTransport {
    // 帧流恒 Ok（Err 面由 Opened::failed 承载）；Err 变体尺寸为 rig
    // ProviderError 自身形态，非本装置可裁
    #[allow(clippy::result_large_err)]
    fn send(&self, request: CompletionRequest, exchange: Exchange) -> Opening<MockFrame> {
        // 请求捕获仅流请求（沿旧装置口径：loop 断言面只看 stream 位；unary
        // 摘要请求归 compact_test 自己的捕获装置）
        if matches!(exchange.mode, Mode::Streaming) {
            self.state
                .requests
                .lock()
                .expect("请求捕获锁不可中毒")
                .push(request);
        }
        match exchange.mode {
            Mode::Unary => {
                match self
                    .state
                    .completion_outcomes
                    .lock()
                    .expect("序列锁不可中毒")
                    .pop_front()
                {
                    Some(Ok(text)) => Opening::ready(Opened::new(futures::stream::iter([Ok(
                        MockFrame::Response(Box::new(CompletionResponse::new(
                            vec![AssistantContent::text(text)],
                            Usage::default(),
                            "fake-summary-provider",
                            serde_json::Value::Null,
                        ))),
                    )]))),
                    Some(Err(message)) => {
                        Opening::ready(Opened::failed(ProviderError::Provider(message)))
                    }
                    None => Opening::ready(Opened::failed(ProviderError::Provider(
                        "unary 路径未被 loop 消费".to_owned(),
                    ))),
                }
            }
            Mode::Streaming => {
                // 单点故障注入（续跑不吃重试预算用例）：第 N 次流请求失败一次
                let request_index = self
                    .state
                    .requests
                    .lock()
                    .expect("请求捕获锁不可中毒")
                    .len();
                let fail_at = self
                    .state
                    .fail_at_request
                    .lock()
                    .expect("单点故障锁不可中毒")
                    .clone();
                if let Some((index, error)) = fail_at {
                    if request_index == index {
                        *self
                            .state
                            .fail_at_request
                            .lock()
                            .expect("单点故障锁不可中毒") = None;
                        return Opening::ready(Opened::failed(ProviderError::Provider(error)));
                    }
                }
                // 流请求点钩子：测试在「本轮流式中」窗口注入补充说明 / 置位停止
                //（drain 只读通道，推入序即下一边界的取走序）
                if let Some(hook) = self
                    .state
                    .stream_hooks
                    .lock()
                    .expect("钩子队列锁不可中毒")
                    .pop_front()
                {
                    hook();
                }
                // 轮间改写钩子：首轮流请求捕获后执行（次轮 System 仍取快照正文）
                if let Some((path, content)) = self
                    .state
                    .rewrite_on_first_stream
                    .lock()
                    .expect("改写锁不可中毒")
                    .take()
                {
                    std::fs::write(path, content).expect("轮间改写 AGENT.md 失败");
                }
                // 单点故障注入优先于恒故障装置（首发故障，重发走正常脚本）
                match self.state.flaky.lock().expect("故障锁不可中毒").pop_front() {
                    Some(StreamGlitch::Fail(error)) => {
                        return Opening::ready(Opened::failed(ProviderError::Provider(error)));
                    }
                    Some(StreamGlitch::Hang(point)) => return hanging_opening(point),
                    None => {}
                }
                if let Some(error) = &self.state.stream_failure {
                    return Opening::ready(Opened::failed(ProviderError::Provider(error.clone())));
                }
                // 悬挂装置：请求相位死 = 首帧永不到达；流帧死 = 首帧后无新帧且永不 EOF
                if let Some(point) = self.state.hang {
                    return hanging_opening(point);
                }
                let mut items = self
                    .state
                    .turns
                    .lock()
                    .expect("轮队列锁不可中毒")
                    .pop_front()
                    .unwrap_or_default();
                // 隐式终局：脚本未排终局帧时补缺省 FinalResponse（provider 收
                // 口在场，finish() 可折叠完整响应）
                if !matches!(items.last(), Some(MockStreamEvent::FinalResponse(_))) {
                    items.push(MockStreamEvent::FinalResponse(mock_final(Usage::default())));
                }
                // 恒 Ok 帧流（Err 面由 Opened::failed 承载），显式标注 Err 类型
                // 免超大 Err 变体告警
                Opening::ready(Opened::new(futures::stream::iter(
                    items
                        .into_iter()
                        .map(|event| Ok::<_, ProviderError>(MockFrame::Event(event))),
                )))
            }
        }
    }
}

// 原始流项 fixture 构造（rig test-utils 内存构造，经真实 wire 解码出流事件）
fn raw_text(text: &str) -> MockStreamEvent {
    MockStreamEvent::Text(text.to_owned())
}

fn raw_reasoning(text: &str) -> MockStreamEvent {
    MockStreamEvent::ReasoningDelta {
        id: "r-1".to_owned(),
        reasoning: text.to_owned(),
    }
}

fn raw_tool_call(id: &str, name: &str, arguments: serde_json::Value) -> MockStreamEvent {
    MockStreamEvent::ToolCall {
        id: id.to_owned(),
        name: name.to_owned(),
        arguments,
        call_id: None,
    }
}

fn raw_final(usage: Usage) -> MockStreamEvent {
    MockStreamEvent::FinalResponse(mock_final(usage))
}

/// 携显式终局原因的终局帧（`pause_turn` 续跑用例的驱动面）。
fn raw_final_with_reason(reason: FinishReason, usage: Usage) -> MockStreamEvent {
    MockStreamEvent::FinalResponse(Finish {
        usage,
        reason: Some(reason),
        ..Finish::default()
    })
}

/// `pause_turn` 终局帧（provider 侧「服务端工具未完待续」的原值）。
fn raw_pause_turn(usage: Usage) -> MockStreamEvent {
    raw_final_with_reason(FinishReason::Other("pause_turn".to_owned()), usage)
}

/// 服务端 raw 块流项：空文本 + `anthropic_content`（rig 折叠为
/// `Text { text: "", additional_params }`——raw server 块的承载形态）。
fn raw_server_block(raw: serde_json::Value) -> MockStreamEvent {
    MockStreamEvent::TextStart {
        id: String::new(),
        additional_params: Some(serde_json::json!({ "anthropic_content": raw })),
    }
}

/// `server_tool_use` raw（use 侧）。
fn server_use_raw(use_id: &str, query: &str) -> serde_json::Value {
    serde_json::json!({
        "type": "server_tool_use",
        "id": use_id,
        "name": "web_search",
        "input": { "query": query },
        "encrypted_content": "use 加密索引 🎉",
    })
}

/// `web_search_tool_result` raw（result 侧）。
fn server_result_raw(use_id: &str, urls: &[&str]) -> serde_json::Value {
    serde_json::json!({
        "type": "web_search_tool_result",
        "tool_use_id": use_id,
        "content": urls
            .iter()
            .map(|url| serde_json::json!({ "type": "web_search_result", "url": url, "title": format!("标题 {url}") }))
            .collect::<Vec<serde_json::Value>>(),
        "encrypted_content": "result 加密索引",
    })
}

/// loop 直驱：灌未盖戳事件至 EOF 并回收全部事件（通道容量与真实泵同口径）。
async fn drive_loop(model: &FakeModel, turn: &LoopTurn, handle: &RunHandle) -> Vec<AgentEventKind> {
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let dyn_model = model.erased();
    let task = tokio::spawn({
        let turn = LoopTurn {
            question: turn.question.clone(),
            cwd: turn.cwd.clone(),
            permission_mode: turn.permission_mode,
            model_name: turn.model_name.clone(),
            session_id: turn.session_id.clone(),
            defense: ContextDefense::resolve(None),
            liveness: turn.liveness,
            retry: turn.retry,
            injections: turn.injections.clone(),
            explore_note: None,
            archi: None,
            db: None,
            ask: None,
            config: None,
            protect: turn.protect.clone(),
            web_search: turn.web_search,
            effort_params: turn.effort_params.clone(),
            before_done: turn.before_done.clone(),
        };
        let handle = handle.clone();
        async move {
            r#loop::run(
                &dyn_model,
                &turn,
                Vec::new(),
                mpsc::unbounded_channel::<agent::SteerMessage>().1,
                sender,
                handle,
            )
            .await
        }
    });
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    task.await.expect("loop 任务正常结束");
    events
}

/// loop 直驱（回传事件与最终史）：历史面断言缝（续跑 / 投影用例）。
async fn drive_loop_collecting_history(
    model: &FakeModel,
    turn: &LoopTurn,
    handle: &RunHandle,
) -> (Vec<AgentEventKind>, Vec<Message>) {
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let dyn_model = model.erased();
    let task = tokio::spawn({
        let turn = LoopTurn {
            question: turn.question.clone(),
            cwd: turn.cwd.clone(),
            permission_mode: turn.permission_mode,
            model_name: turn.model_name.clone(),
            session_id: turn.session_id.clone(),
            defense: ContextDefense::resolve(None),
            liveness: turn.liveness,
            retry: turn.retry,
            injections: turn.injections.clone(),
            explore_note: None,
            archi: None,
            db: None,
            ask: None,
            config: None,
            protect: turn.protect.clone(),
            web_search: turn.web_search,
            effort_params: turn.effort_params.clone(),
            before_done: turn.before_done.clone(),
        };
        let handle = handle.clone();
        async move {
            r#loop::run(
                &dyn_model,
                &turn,
                Vec::new(),
                mpsc::unbounded_channel::<agent::SteerMessage>().1,
                sender,
                handle,
            )
            .await
        }
    });
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    let history = task.await.expect("loop 任务正常结束");
    (events, history)
}

/// loop 直驱（按值携带整轮参数 + 回收历史）：`AskContext` 不是 `Clone`，
/// ask 执行体用例需整轮参数原样进入 loop（不经 `..loop_turn(...)` 重建）。
async fn drive_loop_turn_collecting_history(
    model: &FakeModel,
    turn: LoopTurn,
) -> (Vec<AgentEventKind>, Vec<Message>) {
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let dyn_model = model.erased();
    let handle = RunHandle::default();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            Vec::new(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    let history = task.await.expect("loop 任务正常结束");
    (events, history)
}

/// loop 直驱（按值携带整轮参数 + 显式运行句柄 + 回收历史）：停止臂用例的
/// 驱动面（真实 `RunHandle` 唤醒是判据本体）。
async fn drive_loop_turn_with_handle(
    model: &FakeModel,
    turn: LoopTurn,
    handle: RunHandle,
) -> (Vec<AgentEventKind>, Vec<Message>) {
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            Vec::new(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    let history = task.await.expect("loop 任务正常结束");
    (events, history)
}

fn loop_turn(cwd: &Path, mode: AgentPermissionMode) -> LoopTurn {
    LoopTurn {
        question: "帮我看下这个 workspace 🎉".to_owned(),
        cwd: cwd.to_path_buf(),
        permission_mode: mode,
        model_name: "rig-test-model".to_owned(),
        session_id: "sdk-test-0".to_owned(),
        defense: ContextDefense::resolve(None),
        liveness: crate::sdk::r#loop::StreamLiveness::default(),
        retry: crate::sdk::r#loop::StreamRetry::default(),
        injections: agent::SessionInjections::default(),
        explore_note: None,
        archi: None,
        db: None,
        ask: None,
        config: None,
        protect: crate::sdk::protect::ProtectRules::load(None),
        web_search: false,
        effort_params: None,
        before_done: None,
    }
}

/// 携小窗防线的轮参数（防线编排水位用例底座；window = 64 → L2 水位 48）。
fn loop_turn_with_defense(
    cwd: &Path,
    mode: AgentPermissionMode,
    defense: ContextDefense,
) -> LoopTurn {
    LoopTurn {
        defense,
        ..loop_turn(cwd, mode)
    }
}

/// 携毫秒级 IO 护栏的轮参数（活性 + 重试预算；悬挂 / 重试路径用例底座：
/// 不等待产品级分钟预算与秒级退避）。
fn loop_turn_with_fast_io(cwd: &Path, mode: AgentPermissionMode) -> LoopTurn {
    LoopTurn {
        liveness: crate::sdk::r#loop::StreamLiveness {
            request: std::time::Duration::from_millis(50),
            frame: std::time::Duration::from_millis(50),
        },
        retry: crate::sdk::r#loop::StreamRetry {
            max_attempts: 3,
            backoff_base: std::time::Duration::from_millis(1),
        },
        ..loop_turn(cwd, mode)
    }
}

/// loop 直驱（携初始史）：防线编排断言缝——run() 直驱入口可注入 resume
/// 重建形态的超水位假史（工具轮回灌后的历史形状）。
async fn drive_loop_with_history(
    model: FakeModel,
    turn: LoopTurn,
    history: Vec<Message>,
) -> Vec<AgentEventKind> {
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let handle = RunHandle::default();
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            history,
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    task.await.expect("loop 任务正常结束");
    events
}

/// 摘密封 assistant Message 事件。
fn sealed_messages(events: &[AgentEventKind]) -> Vec<&AgentEventKind> {
    events
        .iter()
        .filter(|event| matches!(event, AgentEventKind::Message { role, .. } if role == &AgentMessageRole::Assistant))
        .collect()
}

/// 摘 SystemNotice (subtype, payload) 序列。
fn notices_of(events: &[AgentEventKind]) -> Vec<(&str, &serde_json::Value)> {
    events
        .iter()
        .filter_map(|event| match event {
            AgentEventKind::SystemNotice { subtype, payload } => Some((subtype.as_str(), payload)),
            _ => None,
        })
        .collect()
}

/// 摘 TurnDone 事件（恒最后一事件）。
fn turn_done_of(events: &[AgentEventKind]) -> &AgentEventKind {
    let last = events.last().expect("事件流非空");
    assert!(
        matches!(last, AgentEventKind::TurnDone { .. }),
        "收敛事件恒为最后一事件，实际: {last:?}"
    );
    last
}

/// 全量 usage 底座（rig Usage 全字段面，0.43 起字段为 Option 计数）。
fn usage(input: u64, output: u64) -> Usage {
    Usage {
        input_tokens: Some(input),
        output_tokens: Some(output),
        total_tokens: Some(input + output),
        cached_input_tokens: Some(0),
        cache_creation_input_tokens: Some(0),
        tool_use_prompt_tokens: Some(0),
        reasoning_tokens: Some(0),
    }
}

/// 超水位假史基座（工具轮回灌后的形状）：[任务书 user, assistant(tool_use),
/// 超门槛老 tool_result（约 25k tokens）, 大块 filler user（约 50k tokens，
/// 使尾部越过 40k 保护窗）]。
fn oversized_seed_history() -> Vec<Message> {
    let call = AssistantContent::tool_call(
        "tu_big",
        ToolName::new("read").expect("工具名非空"),
        serde_json::json!({ "path": "big.txt" }),
    );
    vec![
        Message::user("任务书"),
        Message::Assistant {
            id: None,
            content: vec![call],
        },
        Message::tool_result(
            CallId::from_wire("tu_big"),
            ToolName::new("read").expect("工具名非空"),
            "x".repeat(100_000),
        ),
        Message::user("f".repeat(200_000)),
    ]
}

/// 摘 rig Message 史内指定 call id 的 tool_result 正文。
fn history_tool_result_text(history: &[Message], call: &str) -> Option<String> {
    history.iter().find_map(|message| match message {
        Message::User { content } => content.iter().find_map(|item| match item {
            UserContent::ToolResult(result) if result.call.wire().as_ref() == call => {
                match &result.content[0] {
                    rig::message::ToolResultContent::Text(text) => Some(text.text.clone()),
                    _ => None,
                }
            }
            _ => None,
        }),
        _ => None,
    })
}

/// 应答信封判据：正文须为 `{"status":"answered","answers":{<name>:<值>}}`，返回该
/// 值（逐字，零 trim 零截断）。形状由 `execute_ask` 单点铸造——本装置只做读侧
/// 对账，不复制铸造逻辑（键序无关，故按 JSON 解析而非字符串比对）。
fn answered_value(history: &[Message], call: &str, name: &str) -> Option<String> {
    let text = history_tool_result_text(history, call)?;
    let parsed: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("应答正文非 JSON 信封: {text}（{error}）"));
    assert_eq!(
        parsed["status"],
        serde_json::json!("answered"),
        "信封 status 恒 answered（本版唯一取值）: {text}"
    );
    parsed["answers"][name].as_str().map(str::to_owned)
}

// ---------------------------------------------------------------------------
// 单轮密封收口（AC-1 落库半边 / AC-2 引擎半边）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 一轮文本加思考假流_delta逐发且轮末恰一条密封message两块收进() {
    let dir = tempdir("single-round");
    let model = FakeModel::with_turns(vec![vec![
        raw_text("正文结论 🎉"),
        raw_text("续行"),
        raw_reasoning("先读目录"),
        raw_final(usage(11, 22)),
    ]]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    // 事件序：RunStarted → user 密封提示词 → delta 逐发（流序一致）→ 轮末密封
    // assistant → TurnDone
    assert!(matches!(&events[0], AgentEventKind::RunStarted { .. }));
    assert!(
        matches!(&events[1], AgentEventKind::Message { role, blocks, .. }
            if role == &AgentMessageRole::User && matches!(&blocks[0], agent::AgentBlock::Text { text, .. } if text == "帮我看下这个 workspace 🎉")),
        "用户提示词密封入时间线"
    );
    let deltas: Vec<&AgentDelta> = events
        .iter()
        .filter_map(|event| match event {
            AgentEventKind::MessageDelta { delta, .. } => Some(delta),
            _ => None,
        })
        .collect();
    assert_eq!(
        deltas,
        vec![
            &AgentDelta::Text {
                text: "正文结论 🎉".to_owned()
            },
            &AgentDelta::Text {
                text: "续行".to_owned()
            },
            &AgentDelta::Thinking {
                thinking: "先读目录".to_owned()
            },
        ],
        "增量逐发且流序一致（text/thinking 可辨）"
    );

    // 轮末恰一条密封 Message：Text+Thinking 两块收进同一条、parentToolUseId=None
    let sealed = sealed_messages(&events);
    assert_eq!(sealed.len(), 1, "每 assistant 回应恰一条密封 Message");
    let AgentEventKind::Message {
        role,
        blocks,
        parent_tool_use_id,
    } = sealed[0]
    else {
        panic!("应为密封 Message");
    };
    assert_eq!(*role, AgentMessageRole::Assistant);
    assert_eq!(*parent_tool_use_id, None);
    assert_eq!(blocks.len(), 2, "Text+Thinking 全部块收进同一条");
    assert!(
        matches!(&blocks[0], agent::AgentBlock::Text { text, .. } if text == "正文结论 🎉续行"),
        "轮末聚合：两枚文本增量聚合为单个 Text 块收进（choice 聚合语义），实际: {:?}",
        blocks[0]
    );
    assert!(matches!(
        &blocks[1],
        agent::AgentBlock::Thinking { thinking, .. } if thinking == "先读目录"
    ));

    // 无工具调用 → 正常收敛
    turn_done_of(&events);
}

// ---------------------------------------------------------------------------
// 工具轮密封收口（两轮假流）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 两轮工具假流_密封收口_tool_use与tool_result与续轮各就位() {
    let dir = tempdir("tool-round");
    write_file(&dir.path().join("README.md"), "你好工作区");
    let model = FakeModel::with_turns(vec![
        vec![
            raw_text("先读文件"),
            raw_tool_call("tu_1", "read", serde_json::json!({ "path": "README.md" })),
            raw_final(usage(5, 6)),
        ],
        vec![raw_text("文件内容已确认"), raw_final(usage(7, 8))],
    ]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    // 事件序：RunStarted → user 提示词 → delta → assistant 密封(ToolUse) →
    // ToolResult 密封(user) → delta → assistant 密封(文本) → TurnDone
    let sealed = sealed_messages(&events);
    assert_eq!(sealed.len(), 2, "两轮 assistant 回应各恰一条密封 Message");

    // 第一条密封收 ToolUse 块
    let AgentEventKind::Message { blocks, .. } = sealed[0] else {
        panic!("应为密封 Message");
    };
    assert!(
        matches!(
            &blocks[blocks.len() - 1],
            agent::AgentBlock::ToolUse { id, name, .. } if id == "tu_1" && name == "read"
        ),
        "ToolUse 块收进首轮密封，实际: {blocks:?}"
    );

    // ToolResult 密封（tool 消息，内容为真实读文件产物）
    let tool_results: Vec<&AgentEventKind> = events
        .iter()
        .filter(|event| {
            matches!(event, AgentEventKind::Message { role, blocks, .. }
                if role == &AgentMessageRole::Tool && matches!(&blocks[0], agent::AgentBlock::ToolResult { .. }))
        })
        .collect();
    assert_eq!(tool_results.len(), 1, "ToolResult 密封恰一条");
    let AgentEventKind::Message { blocks, .. } = tool_results[0] else {
        panic!("应为 ToolResult 密封");
    };
    assert!(
        matches!(
            &blocks[0],
            agent::AgentBlock::ToolResult { id, content, is_error }
                if id == "tu_1" && content.contains("你好工作区") && !is_error
        ),
        "工具真实执行（tempdir 读写），实际: {blocks:?}"
    );

    // 续轮密封 Message 收最终文本
    let AgentEventKind::Message { blocks, .. } = sealed[1] else {
        panic!("应为续轮密封");
    };
    assert!(matches!(
        &blocks[0],
        agent::AgentBlock::Text { text, .. } if text == "文件内容已确认"
    ));

    // 收敛：numTurns 逐轮累计 = 2
    let AgentEventKind::TurnDone { num_turns, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert_eq!(*num_turns, Some(2), "numTurns 逐轮累计");
}

#[tokio::test]
async fn 工具轮第二请求的chat_history含成对tool_result且提示词在史首() {
    let dir = tempdir("tool-pair");
    write_file(&dir.path().join("a.txt"), "内容甲");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_2",
            "read",
            serde_json::json!({ "path": "a.txt" }),
        )],
        vec![raw_text("完成")],
    ]);
    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let handle = RunHandle::default();
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            Vec::new(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    while receiver.recv().await.is_some() {}
    task.await.expect("loop 正常结束");

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2, "两轮请求");
    let second = &requests[1];
    assert!(
        second
            .chat_history
            .iter()
            .any(|message| matches!(message, Message::Assistant { content, .. }
                if content.iter().any(|item| matches!(item, AssistantContent::ToolCall(tool_call) if tool_call.id.wire().as_ref() == "tu_2")))),
        "回灌史含 assistant ToolCall 消息"
    );
    assert!(
        second.chat_history.iter().any(|message| matches!(message, Message::User { content }
            if content.iter().any(|item| matches!(item, UserContent::ToolResult(result) if result.name.as_str() == "read")))),
        "回灌史含成对 ToolResult（工具名 read）"
    );
    // 提示词在史首
    assert!(matches!(
        second.chat_history.first(),
        Some(Message::User { content })
            if matches!(&content[0], UserContent::Text(text) if text.text == "帮我看下这个 workspace 🎉")
    ));
}

#[tokio::test]
async fn 本轮思考随请求史回放_密封事件与增量面仍可辨() {
    let dir = tempdir("thinking-history");
    // 首轮回思考 + 工具调用，次轮回文本：第二个请求史应带回第一个 assistant
    // 的 reasoning（本轮 tool loop 内回放），且密封事件面仍带 Thinking 块
    let model = FakeModel::with_turns(vec![
        vec![
            raw_reasoning("先看看目录"),
            raw_text("读文件"),
            raw_tool_call("tu_t", "read", serde_json::json!({ "path": "a.txt" })),
            raw_final(usage(5, 6)),
        ],
        vec![
            raw_reasoning("再确认一次"),
            raw_text("完成"),
            raw_final(usage(2, 3)),
        ],
    ]);
    write_file(&dir.path().join("a.txt"), "内容甲");
    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let handle = RunHandle::default();
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            Vec::new(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    let mut events: Vec<AgentEventKind> = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    task.await.expect("loop 正常结束");

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2, "两轮请求");
    // 首个请求（本轮起始）史里只有提问，无 assistant 消息
    assert!(
        !requests[0]
            .chat_history
            .iter()
            .any(|message| matches!(message, Message::Assistant { .. })),
        "首个请求无 assistant 史"
    );
    // 第二个请求：上一轮 assistant 以 reasoning 原样回放（本轮 tool loop 内）
    let second = &requests[1];
    let replayed = second.chat_history.iter().any(|message| {
        matches!(message, Message::Assistant { content, .. }
            if content.iter().any(|item| matches!(item, AssistantContent::Reasoning(_))))
    });
    assert!(
        replayed,
        "本轮思考随续接请求回放（tool loop 内连续性）: {:?}",
        second.chat_history
    );

    // 密封事件面仍携带思考块（时间线可读），增量面亦照旧可辨
    let sealed = sealed_messages(&events);
    let has_thinking = sealed.iter().any(|event| {
        matches!(event, AgentEventKind::Message { blocks, .. }
            if blocks.iter().any(|block| matches!(block, agent::AgentBlock::Thinking { .. })))
    });
    assert!(has_thinking, "密封事件仍含 Thinking 块（转录与回放同源）");
}

#[tokio::test]
async fn 同一assistant多工具调用的第二请求将全部结果收进同一条user消息() {
    let dir = tempdir("tool-pair-multi");
    write_file(&dir.path().join("a.txt"), "内容甲");
    write_file(&dir.path().join("b.txt"), "内容乙");
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call("tu_a", "read", serde_json::json!({ "path": "a.txt" })),
            raw_tool_call("tu_b", "read", serde_json::json!({ "path": "b.txt" })),
        ],
        vec![raw_text("完成")],
    ]);
    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let handle = RunHandle::default();
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            Vec::new(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    while receiver.recv().await.is_some() {}
    task.await.expect("loop 正常结束");

    let requests = model.captured_requests();
    let second = &requests[1];
    // 含两条 tool_use 的 assistant 消息下标
    let assistant_index = second
        .chat_history
        .iter()
        .position(|message| {
            matches!(message, Message::Assistant { content, .. }
                if content.iter().filter(|item| matches!(item, AssistantContent::ToolCall(_))).count() == 2)
        })
        .expect("请求史含两工具调用的 assistant 消息");
    assert_eq!(
        second.chat_history.len(),
        assistant_index + 2,
        "结果恰占紧随 assistant 的一条消息（不拆成多条）"
    );
    let Message::User { content } = &second.chat_history[assistant_index + 1] else {
        panic!("tool_use 下一条应为承载全部结果的 user 消息");
    };
    let ids: Vec<String> = content
        .iter()
        .filter_map(|item| match item {
            UserContent::ToolResult(result) => Some(result.call.wire().as_ref().to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(
        ids,
        vec!["tu_a".to_owned(), "tu_b".to_owned()],
        "全部 tool_result 同条消息且保序，实际: {content:?}"
    );
}

// ---------------------------------------------------------------------------
// 重建史注入首轮请求（AC-3 引擎半边：Continue 装载缝闭合的组合断言）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 重建史注入首轮请求的chat_history尾部追加新轮提示词() {
    let dir = tempdir("resume-history");
    // 会话全史转录（上一轮往返）经 resume::rebuild 重建为 rig 对话史
    use agent::{AgentBlock, AgentEvent};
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
                    text: "上一轮答 🎉".to_owned(),
                    citations: None,
                }],
                parent_tool_use_id: None,
            },
        ),
    ];
    let history = crate::sdk::resume::rebuild(&transcript).expect("重建应成功");
    assert_eq!(history.len(), 2);

    let model = FakeModel::with_turns(vec![vec![raw_text("本轮回应"), raw_final(usage(1, 1))]]);
    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let handle = RunHandle::default();
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            history,
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    while receiver.recv().await.is_some() {}
    task.await.expect("loop 正常结束");

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 1);
    let first = &requests[0];
    assert!(
        first
            .chat_history
            .iter()
            .any(|message| matches!(message, Message::User { content }
            if matches!(&content[0], UserContent::Text(text) if text.text == "上一轮问"))),
        "重建史首条（上轮提问）注入首轮请求"
    );
    assert!(
        first.chat_history.iter().any(
            |message| matches!(message, Message::Assistant { content, .. }
            if matches!(&content[0], AssistantContent::Text(text) if text.text == "上一轮答 🎉"))
        ),
        "重建史上轮回应注入首轮请求"
    );
    // 尾部追加新轮提示词（本轮提问在史尾）
    assert!(matches!(
        first.chat_history.last(),
        Some(Message::User { content })
            if matches!(&content[0], UserContent::Text(text) if text.text == "帮我看下这个 workspace 🎉")
    ));
}

// ---------------------------------------------------------------------------
// TurnDone 组装唯一口径（AC-5）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn turn_done组装唯一口径_cost恒none_session_id收口_usage承接final() {
    let dir = tempdir("turn-done");
    let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(11, 22))]]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    let AgentEventKind::TurnDone {
        subtype,
        is_error,
        num_turns,
        duration_ms,
        cost_usd,
        usage: done_usage,
        session_id,
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success");
    assert!(!*is_error);
    assert_eq!(*num_turns, Some(1));
    assert!(duration_ms.is_some(), "durationMs 在场");
    assert_eq!(*cost_usd, None, "cost 恒 None（无价格表，缺席合法缺省）");
    assert_eq!(
        done_usage["input_tokens"],
        serde_json::json!(11),
        "usage 承接终局记录（引擎无第二统计口径）"
    );
    assert_eq!(done_usage["output_tokens"], serde_json::json!(22));
    assert_eq!(
        done_usage["requests"],
        serde_json::json!([{
            "turn_index": 1,
            "defense": "none",
            "input_tokens": 11,
            "output_tokens": 22,
            "total_tokens": 33,
            "cached_input_tokens": 0,
            "cache_creation_input_tokens": 0,
            "tool_use_prompt_tokens": 0,
            "reasoning_tokens": 0,
        }]),
        "逐请求 usage 样本随 TurnDone 落库（命中率归因面）"
    );
    assert_eq!(
        session_id.as_deref(),
        Some("sdk-test-0"),
        "sessionId 收口（引擎侧标识上报）"
    );
}

// ---------------------------------------------------------------------------
// API 失败收敛
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 假流stream_err时重试耗尽后api_error记因与is_error收敛且恒最后() {
    let dir = tempdir("api-error");
    let model = FakeModel::failing("连接被重置");
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn_with_fast_io(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    // RunStarted + user 提示词先产出（失败前已入史），随后 3 次重试留痕 +
    // 记因 + 收敛（恒失败装置：首发与全部重试都失败）
    let notices = notices_of(&events);
    let subtypes: Vec<&str> = notices.iter().map(|(s, _)| *s).collect();
    assert!(
        subtypes == vec!["api_retry", "api_retry", "api_retry", "api_error"],
        "重试逐次留痕后耗尽失败收敛: {subtypes:?}"
    );
    assert_eq!(
        model.captured_requests().len(),
        4,
        "首发 + 3 次重试共 4 次请求"
    );
    assert!(
        serde_json::to_value(notices[3].1)
            .expect("payload 序列化")
            .to_string()
            .contains("连接被重置"),
        "记因携带流失败原因"
    );
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "api_error", "subtype 区分成因");
    assert!(*is_error, "API 失败收敛 is_error=true");
}

// ---------------------------------------------------------------------------
// 提供者 IO 活性护栏（悬挂 → 超时失败收敛，不再无限悬挂）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 请求相位悬挂时重试耗尽后超时失败收敛api_error不悬挂() {
    let dir = tempdir("hang-request");
    let model = FakeModel::hanging(HangPoint::Request); // 首帧永不到达
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn_with_fast_io(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    let notices = notices_of(&events);
    let subtypes: Vec<&str> = notices.iter().map(|(s, _)| *s).collect();
    assert!(
        subtypes == vec!["api_retry", "api_retry", "api_retry", "api_error"],
        "悬挂逐次重试留痕后耗尽失败收敛: {subtypes:?}"
    );
    assert_eq!(
        model.captured_requests().len(),
        4,
        "首发 + 3 次重试共 4 次请求（悬挂 Opening 逐次重新发起）"
    );
    let payload = serde_json::to_value(notices[3].1).expect("payload 序列化");
    assert!(
        payload["error"]
            .as_str()
            .is_some_and(|cause| cause.contains("API 请求超时")),
        "记因指明请求相位超时，实际: {payload}"
    );
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "api_error", "悬挂以超时失败收敛（可观测）");
    assert!(*is_error);
}

#[tokio::test]
async fn 流帧空闲悬挂时重试耗尽后超时失败收敛api_error不悬挂() {
    let dir = tempdir("hang-stream");
    let model = FakeModel::hanging(HangPoint::Stream); // 首帧后无新帧且永不 EOF
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn_with_fast_io(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    let notices = notices_of(&events);
    let subtypes: Vec<&str> = notices.iter().map(|(s, _)| *s).collect();
    assert!(
        subtypes == vec!["api_retry", "api_retry", "api_retry", "api_error"],
        "流死逐次重试留痕后耗尽失败收敛: {subtypes:?}"
    );
    let payload = serde_json::to_value(notices[3].1).expect("payload 序列化");
    assert!(
        payload["error"]
            .as_str()
            .is_some_and(|cause| cause.contains("流空闲超时")),
        "记因指明帧空闲超时，实际: {payload}"
    );
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "api_error", "流死悬挂以超时失败收敛（可观测）");
    assert!(*is_error);
}

// ---------------------------------------------------------------------------
// 流 IO 重试恢复（2026-10-07 dev-design 三连败止血：断流不再一次定死 run）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 流起手失败退避重试后成功_api_retry留痕且重发史与首发一致() {
    let dir = tempdir("retry-recover-fail");
    let model = FakeModel::with_turns(vec![vec![raw_text("重试后正文"), raw_final(usage(9, 9))]]);
    model.flaky_first_streams(vec![StreamGlitch::Fail("连接被重置".to_owned())]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn_with_fast_io(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    // 恰一条重试留痕，无 api_error（恢复即无失败收敛）
    let notices = notices_of(&events);
    let subtypes: Vec<&str> = notices.iter().map(|(s, _)| *s).collect();
    assert_eq!(subtypes, vec!["api_retry"], "恰一条重试留痕: {subtypes:?}");
    let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
    assert_eq!(payload["attempt"], serde_json::json!(1), "attempt 记第几次");
    assert_eq!(
        payload["max_attempts"],
        serde_json::json!(3),
        "max_attempts 在场"
    );
    assert!(payload.get("delay_ms").is_some(), "退避间隔在场");
    assert!(
        payload["error"]
            .as_str()
            .is_some_and(|cause| cause.contains("连接被重置")),
        "留痕携带失败成因，实际: {payload}"
    );

    // 重发请求与首发同史（幂等重发：同一轮、同一史）
    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2, "首发失败 + 重发成功共 2 次请求");
    assert_eq!(
        requests[0].chat_history.len(),
        requests[1].chat_history.len(),
        "重发史与首发同长（幂等重发）"
    );

    // 恢复后正常收口：恰一条密封 assistant + success 收敛
    let sealed = sealed_messages(&events);
    assert_eq!(sealed.len(), 1, "恢复轮恰一条密封 Message");
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success", "重试恢复以正常收敛收口");
    assert!(!*is_error);
}

#[tokio::test]
async fn 帧空闲悬挂退避重试后成功_不再一次定死run() {
    let dir = tempdir("retry-recover-hang");
    // 生产现场形态（2026-10-07 dev-design 三连败）：大上下文轮首帧后断流 →
    // 帧空闲超时 → 重发成功续跑
    let model = FakeModel::with_turns(vec![vec![raw_text("恢复正文"), raw_final(usage(1, 1))]]);
    model.flaky_first_streams(vec![StreamGlitch::Hang(HangPoint::Stream)]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn_with_fast_io(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    let notices = notices_of(&events);
    let subtypes: Vec<&str> = notices.iter().map(|(s, _)| *s).collect();
    assert_eq!(
        subtypes,
        vec!["api_retry"],
        "断流重试恰一条留痕: {subtypes:?}"
    );
    let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
    assert!(
        payload["error"]
            .as_str()
            .is_some_and(|cause| cause.contains("流空闲超时")),
        "留痕成因指明帧空闲超时，实际: {payload}"
    );
    let sealed = sealed_messages(&events);
    assert_eq!(sealed.len(), 1, "恢复轮恰一条密封 Message");
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success", "断流重试恢复以正常收敛收口");
    assert!(!*is_error);
}

// ---------------------------------------------------------------------------
// 空轮 / 轮数无上限语义
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 空流轮以正常收敛防死循环不悬挂() {
    let dir = tempdir("empty-round");
    let model = FakeModel::with_turns(vec![vec![]]); // 零流项 → choice 空
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEventKind::Message { role, .. } if role == &AgentMessageRole::Assistant)),
        "空轮不出密封 assistant 消息"
    );
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success", "空轮以正常收敛防死循环");
    assert!(!*is_error);
}

#[tokio::test]
async fn 超过旧熔断手数的工具轮持续驱动至自然收敛() {
    let dir = tempdir("no-max-turns");
    // default 档 write 工具恒被 policy 拒绝（无 IO）：60 轮被拒工具轮（越过
    // 旧 50 轮熔断线）后模型给出纯文本轮 → 正常收敛（轮数不设上限）
    let mut turns: Vec<Vec<MockStreamEvent>> = (0..60)
        .map(|_| {
            vec![
                raw_tool_call(
                    "tu_x",
                    "write",
                    serde_json::json!({ "path": "x.txt", "content": "y" }),
                ),
                raw_final(usage(1, 1)),
            ]
        })
        .collect();
    turns.push(vec![raw_text("收尾"), raw_final(usage(1, 1))]);
    let model = FakeModel::with_turns(turns);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::Default),
        &handle,
    )
    .await;

    let notices = notices_of(&events);
    assert!(
        notices.len() == 60
            && notices
                .iter()
                .all(|(subtype, _)| *subtype == "permission_denied"),
        "60 轮 permission_denied（无 IO 快速拒绝）无熔断记因，实际: {:?}",
        notices.iter().map(|(s, _)| *s).collect::<Vec<_>>()
    );
    let AgentEventKind::TurnDone {
        subtype,
        is_error,
        num_turns,
        ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success", "文本轮以正常收敛收口");
    assert!(!*is_error);
    assert_eq!(
        *num_turns,
        Some(61),
        "61 轮驱动（60 被拒工具轮 + 1 文本轮），旧 50 轮上限不再截停"
    );
}

// ---------------------------------------------------------------------------
// 停止 / 消费端关闭
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 停止先置位时泵终止不合成turn_done且已产出事件保留() {
    let dir = tempdir("stop-first");
    let model = FakeModel::with_turns(vec![vec![raw_text("不会到达的流")]]);
    let handle = RunHandle::default();
    handle.request_stop(); // 停止信号先置位

    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(16);
    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            Vec::new(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    task.await.expect("loop 自行退出不悬挂");

    // 已产出事件原样保留：RunStarted + user 密封提示词
    assert!(matches!(&events[0], AgentEventKind::RunStarted { .. }));
    assert!(matches!(
        &events[1],
        AgentEventKind::Message { role, .. } if role == &AgentMessageRole::User
    ));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEventKind::TurnDone { .. })),
        "停止路径不合成 TurnDone（为编排侧显式 stopped 收敛让路），实际: {events:?}"
    );
}

#[tokio::test]
async fn 消费端先行关闭时loop自行退出不悬挂且不合成收敛() {
    let dir = tempdir("consumer-gone");
    let model = FakeModel::with_turns(vec![vec![raw_text("第一片")], vec![raw_text("第二片")]]);
    let (sender, receiver) = mpsc::channel::<AgentEventKind>(16);
    drop(receiver); // 接收端先行 drop（页面已关）
    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let handle = RunHandle::default();

    // 自行退出：join 在有限时间内完成（悬挂则测试永不结束即失败）
    let dyn_model = model.erased();
    let history = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            Vec::new(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    })
    .await
    .expect("loop 自行退出");

    // 返回累积史：消费端关闭先于任何事件送达（RunStarted 发送即失败），
    // loop 以未增史退出——不悬挂、不合成收敛
    assert_eq!(history.len(), 0, "消费端关闭即以空史退出（发送失败半边）");
}

// ---------------------------------------------------------------------------
// delta 占 seq 共享单调空间与洪峰背压
// ---------------------------------------------------------------------------

#[tokio::test]
async fn delta与密封混合流按产出序排列且洪峰经容量256通道零丢失() {
    let dir = tempdir("flood");
    // 单轮 305 文本增量（> 通道容量 256）+ 密封 + 收敛
    let mut flood: Vec<MockStreamEvent> = Vec::with_capacity(306);
    for index in 0..305 {
        flood.push(raw_text(&format!("片{index}")));
    }
    flood.push(raw_final(usage(305, 1)));
    let model = FakeModel::with_turns(vec![flood]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    // 全量送达零丢失：RunStarted + user + 305 delta + 密封 + TurnDone
    assert_eq!(events.len(), 1 + 1 + 305 + 1 + 1, "洪峰全量送达零丢失");
    let deltas: Vec<String> = events
        .iter()
        .filter_map(|event| match event {
            AgentEventKind::MessageDelta {
                delta: AgentDelta::Text { text },
                ..
            } => Some(text.clone()),
            _ => None,
        })
        .collect();
    let expected: Vec<String> = (0..305).map(|index| format!("片{index}")).collect();
    assert_eq!(
        deltas, expected,
        "delta 按产出序全量保序（共享单调空间的产出半边）"
    );
    // 密封在全部增量之后、TurnDone 收尾
    assert!(
        matches!(&events[307], AgentEventKind::Message { role, .. } if role == &AgentMessageRole::Assistant)
    );
    assert!(matches!(
        events.last(),
        Some(AgentEventKind::TurnDone { .. })
    ));
}

// ---------------------------------------------------------------------------
// 工具面零回归：policy 拒绝 / 沙箱拦截（真实组合不 mock）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn policy拒绝时permission_denied记因与is_error回灌续轮不中断() {
    let dir = tempdir("policy-deny");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_3",
            "write",
            serde_json::json!({ "path": "x.txt", "content": "y" }),
        )],
        vec![raw_text("已按拒绝继续")],
    ]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::Default),
        &handle,
    )
    .await;

    let notices = notices_of(&events);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].0, "permission_denied");
    let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
    assert_eq!(payload["tool"], serde_json::json!("write"));
    assert!(
        payload["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("权限档位")),
        "拒绝记因携带档位语义，实际: {payload}"
    );
    // is_error ToolResult 密封
    let has_error_result = events.iter().any(|event| {
        matches!(event, AgentEventKind::Message { role, blocks, .. }
            if role == &AgentMessageRole::Tool
                && matches!(&blocks[0], agent::AgentBlock::ToolResult { is_error: true, .. }))
    });
    assert!(has_error_result, "拒绝合成 is_error ToolResult 回灌");
    // 续轮不中断：第二请求产出密封 + 正常收敛
    let sealed = sealed_messages(&events);
    assert_eq!(sealed.len(), 2, "拒绝后续轮不中断（两 assistant 密封）");
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error, "拒绝不中断 run（正常收敛）");
}

#[tokio::test]
async fn 沙箱拦截时sandbox_denied记因与is_error回灌() {
    let dir = tempdir("sandbox-deny");
    let outside = tempdir("sandbox-deny-outside");
    let outside_file = outside.path().join("secret.txt");
    std::fs::write(&outside_file, "外部内容").expect("写外部文件");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_4",
            "write",
            serde_json::json!({ "path": "..\\outside\\secret.txt", "content": "x" }),
        )],
        vec![raw_text("已按拦截继续")],
    ]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    let notices = notices_of(&events);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].0, "sandbox_denied", "root 外写路径沙箱拦截记因");
    let has_error_result = events.iter().any(|event| {
        matches!(event, AgentEventKind::Message { role, blocks, .. }
            if role == &AgentMessageRole::Tool
                && matches!(&blocks[0], agent::AgentBlock::ToolResult { is_error: true, .. }))
    });
    assert!(has_error_result, "拦截合成 is_error ToolResult 回灌");
    turn_done_of(&events);

    // 只读工具不受沙箱限制：root 外绝对路径可读（不拦截、不拒）
    let read_events = drive_loop(
        &FakeModel::with_turns(vec![
            vec![raw_tool_call(
                "tu_read_outside",
                "read",
                serde_json::json!({ "path": outside_file.to_string_lossy() }),
            )],
            vec![raw_text("读到了")],
        ]),
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &RunHandle::default(),
    )
    .await;
    assert!(
        !notices_of(&read_events)
            .iter()
            .any(|(subtype, _)| *subtype == "sandbox_denied"),
        "只读 read 不因 root 外路径被沙箱拒"
    );
    let read_results = tool_results_of(&read_events);
    assert_eq!(read_results.len(), 1);
    assert!(!read_results[0].2, "root 外 read 正常执行（非 is_error）");
    assert!(
        read_results[0].1.contains("外部内容"),
        "读到了 root 外文件内容: {}",
        read_results[0].1
    );
}

// ---------------------------------------------------------------------------
// 编译期锚定：LoopTurn 字段面（协议轮参数的 loop 投影）
// ---------------------------------------------------------------------------

#[test]
fn loop_turn字段面完整构造锚定() {
    let turn = LoopTurn {
        question: "q".to_owned(),
        cwd: PathBuf::from("."),
        permission_mode: AgentPermissionMode::AcceptEdits,
        model_name: "m".to_owned(),
        session_id: "sdk-0-1".to_owned(),
        defense: ContextDefense::resolve(None),
        liveness: crate::sdk::r#loop::StreamLiveness::default(),
        retry: crate::sdk::r#loop::StreamRetry::default(),
        injections: agent::SessionInjections::default(),
        explore_note: None,
        archi: None,
        db: None,
        ask: None,
        config: None,
        protect: crate::sdk::protect::ProtectRules::load(None),
        web_search: false,
        effort_params: None,
        before_done: None,
    };
    assert_eq!(turn.question, "q");
    assert_eq!(turn.session_id, "sdk-0-1");
}

// ---------------------------------------------------------------------------
// 一元 System 消费（AC-2 / AC-3 / AC-7：loop 只搬注入位给的字符串，零文件读取）
// ---------------------------------------------------------------------------

/// `AGENT.md` 注入的期望形态：正文逐字 + 外层 `<agent_md path="…">` 包装
/// （与 `preamble::load` 同形）——本模块的**负向**判据由此形态构造：loop
/// MUST NOT 产出它。
fn agent_md_preamble(root: &Path, body: &str) -> String {
    let path = root.join("AGENT.md");
    let path = path.to_str().expect("临时路径为 UTF-8");
    format!("<agent_md path=\"{path}\">\n{body}\n</agent_md>")
}

/// 携指定注入位快照的轮参数（一元 System 消费用例底座）。
fn loop_turn_with_preamble(
    cwd: &Path,
    mode: AgentPermissionMode,
    preamble: Option<&str>,
) -> LoopTurn {
    LoopTurn {
        injections: agent::SessionInjections {
            preamble: preamble.map(str::to_owned),
            ..agent::SessionInjections::default()
        },
        ..loop_turn(cwd, mode)
    }
}

#[tokio::test]
async fn system取注入位快照正文逐字_不读磁盘文件也不追写() {
    let dir = tempdir("preamble-snapshot-verbatim");
    write_file(&dir.path().join("AGENT.md"), "磁盘上的另一份内容 🎉");
    let snapshot = "知识\n\n<agent_md path=\"/ws/AGENT.md\">\n约定\n</agent_md>\n\n指引";
    let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
    let turn = loop_turn_with_preamble(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        Some(snapshot),
    );

    let events = drive_loop_turn(&model, turn).await;

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 1, "单轮一次请求");
    assert_eq!(
        requests[0].system_instructions(),
        Some(snapshot),
        "System 逐字等于注入位快照正文（不被文件内容覆盖或追写）"
    );
    let on_disk = agent_md_preamble(dir.path(), "磁盘上的另一份内容 🎉");
    assert_ne!(
        requests[0].system_instructions(),
        Some(on_disk.as_str()),
        "loop 零文件读取（磁盘内容不进入 System）"
    );
    turn_done_of(&events);
}

#[tokio::test]
async fn 两轮请求system逐字相等_快照成立的结构证明() {
    let dir = tempdir("preamble-two-turns");
    write_file(&dir.path().join("README.md"), "占位内容");
    let snapshot = "知识\n\n<agent_md path=\"/ws/AGENT.md\">\n首版约定\n</agent_md>\n\n指引";
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call("tu_p1", "read", serde_json::json!({ "path": "README.md" })),
            raw_final(usage(3, 3)),
        ],
        vec![raw_text("完成"), raw_final(usage(4, 4))],
    ]);
    let turn = loop_turn_with_preamble(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        Some(snapshot),
    );

    let events = drive_loop_turn(&model, turn).await;

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2, "两轮请求（工具调用续轮）");
    assert_eq!(
        requests[0].system_instructions(),
        requests[1].system_instructions(),
        "两轮 System 逐字相等（AC-2：续轮读库覆盖注入位）"
    );
    assert_eq!(requests[1].system_instructions(), Some(snapshot));
    turn_done_of(&events);
}

#[tokio::test]
async fn 中途改写agent_md不改次轮system前缀() {
    let dir = tempdir("preamble-freeze-midway");
    let agent_md = dir.path().join("AGENT.md");
    write_file(&agent_md, "第一版系统提示词");
    write_file(&dir.path().join("README.md"), "占位内容");
    let snapshot = "冻结体 v1";
    let fake = FakeModel::with_turns(vec![
        vec![
            raw_tool_call("tu_pre", "read", serde_json::json!({ "path": "README.md" })),
            raw_final(usage(3, 3)),
        ],
        vec![raw_text("完成"), raw_final(usage(4, 4))],
    ]);
    // 首轮流请求捕获后改写 AGENT.md（模拟会话中自改文件）
    fake.rewrite_file_on_first_stream(agent_md, "第二版系统提示词 🚀");
    let turn = loop_turn_with_preamble(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        Some(snapshot),
    );

    let events = drive_loop_turn(&fake, turn).await;

    let requests = fake.captured_requests();
    assert_eq!(requests.len(), 2, "两轮请求（工具续轮）");
    assert_eq!(
        requests[0].system_instructions(),
        Some(snapshot),
        "首轮 System = 快照正文"
    );
    assert_eq!(
        requests[1].system_instructions(),
        Some(snapshot),
        "轮间改写文件 → 次轮 System 与首轮逐字相同（AC-3：冻结）"
    );
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error);
}

#[tokio::test]
async fn preamble缺席时请求无system消息不注入空串() {
    let dir = tempdir("preamble-absent");
    write_file(&dir.path().join("README.md"), "占位内容");
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call("tu_n", "read", serde_json::json!({ "path": "README.md" })),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("好"), raw_final(usage(1, 1))],
    ]);
    let turn = loop_turn_with_preamble(dir.path(), AgentPermissionMode::BypassPermissions, None);

    let events = drive_loop_turn(&model, turn).await;

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2, "两轮请求");
    for (index, request) in requests.iter().enumerate() {
        assert!(
            !request
                .chat_history
                .iter()
                .any(|message| matches!(message, Message::System { .. })),
            "第 {index} 轮：preamble = None → 零 System 消息（不注入空串）"
        );
    }
    turn_done_of(&events);
}

#[tokio::test]
async fn preamble为空串时按原样推一条system_loop零空串判定() {
    let dir = tempdir("preamble-empty-string");
    let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
    let turn =
        loop_turn_with_preamble(dir.path(), AgentPermissionMode::BypassPermissions, Some(""));

    let events = drive_loop_turn(&model, turn).await;

    let requests = model.captured_requests();
    let systems = requests[0]
        .chat_history
        .iter()
        .filter(|message| matches!(message, Message::System { .. }))
        .count();
    assert_eq!(
        systems, 1,
        "空串按 `if let Some` 原样推一条（空串归一化归装配层 injectable，loop 不立第二套）"
    );
    assert_eq!(requests[0].system_instructions(), Some(""));
    turn_done_of(&events);
}

#[tokio::test]
async fn 超长与特殊字符preamble逐字保留零截断() {
    let dir = tempdir("preamble-edge");
    for (label, snapshot) in [
        ("超长中文", "中".repeat(20000)),
        (
            "特殊字符",
            "首行\n\n空行后\t制表\0空字节 🎉🚀\n\n\n末段".to_owned(),
        ),
    ] {
        let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
        let turn = loop_turn_with_preamble(
            dir.path(),
            AgentPermissionMode::BypassPermissions,
            Some(&snapshot),
        );

        let events = drive_loop_turn(&model, turn).await;

        let requests = model.captured_requests();
        let actual = requests[0].system_instructions().expect("System 在场");
        assert_eq!(actual, snapshot, "形态「{label}」System 逐字保留");
        assert_eq!(
            actual.chars().count(),
            snapshot.chars().count(),
            "形态「{label}」长度守恒（loop 零截断）"
        );
        turn_done_of(&events);
    }
}

#[tokio::test]
async fn system位次契约_首条为system其后历史逐条保序不追加() {
    let dir = tempdir("preamble-position");
    write_file(&dir.path().join("README.md"), "占位内容");
    let snapshot = "快照正文";
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call("tu_o", "read", serde_json::json!({ "path": "README.md" })),
            raw_final(usage(2, 2)),
        ],
        vec![raw_text("完成"), raw_final(usage(3, 3))],
    ]);
    let turn = loop_turn_with_preamble(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        Some(snapshot),
    );

    let events = drive_loop_turn(&model, turn).await;

    let requests = model.captured_requests();
    let second = &requests[1].chat_history;
    assert!(
        matches!(second.first(), Some(Message::System { .. })),
        "chat_history[0] 为 System（位置契约）"
    );
    assert_eq!(
        second
            .iter()
            .filter(|message| matches!(message, Message::System { .. }))
            .count(),
        1,
        "不追加第二条 System"
    );
    assert!(second.len() > 1, "其后历史在场");
    turn_done_of(&events);
}

#[tokio::test]
async fn 单轮直答与工具续轮两形态及两权限档system数与内容不变() {
    let dir = tempdir("preamble-matrix");
    write_file(&dir.path().join("README.md"), "占位内容");
    let snapshot = "矩阵形态快照正文";
    for mode in [
        AgentPermissionMode::BypassPermissions,
        AgentPermissionMode::Default,
    ] {
        for (label, turns) in [
            (
                "单轮直答",
                vec![vec![raw_text("好"), raw_final(usage(1, 1))]],
            ),
            (
                "工具续轮",
                vec![
                    vec![
                        raw_tool_call("tu_m", "read", serde_json::json!({ "path": "README.md" })),
                        raw_final(usage(1, 1)),
                    ],
                    vec![raw_text("完成"), raw_final(usage(1, 1))],
                ],
            ),
        ] {
            let model = FakeModel::with_turns(turns);
            let turn = loop_turn_with_preamble(dir.path(), mode, Some(snapshot));

            let events = drive_loop_turn(&model, turn).await;

            let requests = model.captured_requests();
            for (index, request) in requests.iter().enumerate() {
                assert_eq!(
                    request.system_instructions(),
                    Some(snapshot),
                    "{label} / {mode:?} 第 {index} 轮 System 内容不变"
                );
                assert_eq!(
                    request
                        .chat_history
                        .iter()
                        .filter(|message| matches!(message, Message::System { .. }))
                        .count(),
                    1,
                    "{label} / {mode:?} 第 {index} 轮恰一条 System"
                );
            }
            turn_done_of(&events);
        }
    }
}

/// 源码自证（边界）：`loop.rs` 零文件读取字样、`system_prompt` 退役，且
/// `turn.cwd` 的三处既有使用仍在场。
#[test]
fn loop源文件零文件读取字样且cwd三处在场() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/sdk/loop.rs"),
    )
    .expect("读取 loop.rs");

    for token in ["AGENT.md", "preamble::load", "system_prompt"] {
        assert!(
            !own.contains(token),
            "loop.rs MUST NOT 含 {token:?}（引擎零文件读取 / 合成函数退役）"
        );
    }
    assert!(
        own.matches("turn.cwd").count() >= 3,
        "cwd 三处既有使用仍在场（沙箱 / 写保护 / 工具执行），实际 {} 处",
        own.matches("turn.cwd").count()
    );
    for site in [
        "sandbox_rewrite(&turn.cwd",
        "turn.protect.evaluate(&name, &sandboxed, &turn.cwd)",
        "tools::execute(&turn.cwd",
    ] {
        assert!(own.contains(site), "cwd 使用点在场: {site}");
    }
    assert!(
        own.contains("turn.injections.preamble"),
        "系统消息构造点为注入位单点消费"
    );
}

// ---------------------------------------------------------------------------
// L2 每请求前剪裁（loop 每请求前第二调用点，AC-6 / AC-8）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 小窗防线超水位假史_l2剪裁context_pruned流出且正常收敛() {
    let dir = tempdir("l2-prune");
    let model = FakeModel::with_turns(vec![vec![raw_text("完成"), raw_final(usage(2, 2))]]);
    // 标称窗 100_000 → 生效窗 60_000 → L2 水位 45_000 / L3 水位 54_000
    // （假史约 75k 过 L2；首层占位符替换后约 50k 落到 L3 下——隔离 L2 单层可考）
    let turn = loop_turn_with_defense(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        ContextDefense::resolve(Some(100_000)),
    );

    let events = drive_loop_with_history(model, turn, oversized_seed_history()).await;

    // 事件流出现 SystemNotice{context_pruned}，载荷 before / after / layer 齐
    let notices = notices_of(&events);
    let (subtype, payload) = notices
        .iter()
        .find(|(subtype, _)| *subtype == "context_pruned")
        .expect("剪裁 notice 流出");
    assert_eq!(*subtype, "context_pruned");
    let value = serde_json::to_value(payload).expect("payload 序列化");
    assert_eq!(value["layer"], serde_json::json!("l2"), "layer 记剪裁层");
    for key in ["before", "after"] {
        assert!(value.get(key).is_some(), "载荷含 {key}");
    }
    assert!(
        value["after"].as_u64() < value["before"].as_u64(),
        "剪裁有效减重"
    );

    // run 不受防线影响：正常收敛；下一请求的 usage 样本带剪裁标记
    let AgentEventKind::TurnDone {
        subtype,
        is_error,
        usage: done_usage,
        ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success");
    assert!(!*is_error);
    assert_eq!(
        done_usage["requests"][0]["defense"],
        serde_json::json!("pruned"),
        "剪裁请求的样本标记（命中率断崖可归因）"
    );
}

#[tokio::test]
async fn l2剪裁后捕获请求的chat_history老工具结果为占位符() {
    let dir = tempdir("l2-capture");
    let model = FakeModel::with_turns(vec![vec![raw_text("完成"), raw_final(usage(2, 2))]]);
    // 标称窗 133_333 → 生效窗 79_999 → L2 水位 59_999：假史约 75k 过线触发
    // 首层占位符替换，替换后约 50k 落到水位下——刻意让「丢最老轮对」不接手，
    // 隔离占位符这一层可考
    let turn = loop_turn_with_defense(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        ContextDefense::resolve(Some(133_333)),
    );
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let handle = RunHandle::default();
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            oversized_seed_history(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    while receiver.recv().await.is_some() {}
    task.await.expect("loop 正常结束");

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 1, "单轮单请求");
    let history = &requests[0].chat_history;
    // 首条 user（任务书）保全、新轮提示词在史尾
    assert!(matches!(
        history.first(),
        Some(Message::User { content })
            if matches!(&content[0], UserContent::Text(text) if text.text == "任务书")
    ));
    // 老工具结果已被占位符替换（请求史而非 store 转录面收口）
    let placeholder = history_tool_result_text(history, "tu_big").expect("tool_result 配对保留");
    assert!(
        placeholder.contains("[已剪裁]"),
        "老工具结果为占位符: {placeholder}"
    );
    assert!(!placeholder.contains("xxxx"), "原正文已从请求史移除");
    // 新轮提示词殿后
    assert!(matches!(
        history.last(),
        Some(Message::User { content })
            if matches!(&content[0], UserContent::Text(text) if text.text == "帮我看下这个 workspace 🎉")
    ));
}

// ---------------------------------------------------------------------------
// L3 水位触发摘要编排（成功 + 失败降级，AC-7）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn l3水位触发摘要_下一请求史为摘要置顶加首条user加最近窗口形态() {
    let dir = tempdir("l3-compact");
    let model = FakeModel::with_turns_and_completions(
        vec![vec![raw_text("完成"), raw_final(usage(2, 2))]],
        vec![Ok("摘要要点".to_owned())],
    );
    let turn = loop_turn_with_defense(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        ContextDefense::resolve(Some(64)),
    );

    let events = drive_loop_with_history(model, turn, oversized_seed_history()).await;

    // 事件序：context_pruned → context_compacted → 密封 → 正常收敛
    let notices = notices_of(&events);
    let subtypes: Vec<&str> = notices.iter().map(|(s, _)| *s).collect();
    assert!(
        subtypes == vec!["context_pruned", "context_compacted"],
        "L2 + L3 双 notice 按序流出: {subtypes:?}"
    );
    let compacted_payload = serde_json::to_value(notices[1].1).expect("payload 序列化");
    assert_eq!(
        compacted_payload["layer"],
        serde_json::json!("l3"),
        "layer 记 L3"
    );

    // 收敛不受防线影响：正常 TurnDone
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success");
    assert!(!*is_error, "L3 成功路径 run 正常收敛");
}

#[tokio::test]
async fn l3摘要成功后请求史形态为摘要加首条加保护窗() {
    let dir = tempdir("l3-capture");
    let model = FakeModel::with_turns_and_completions(
        vec![vec![raw_text("完成"), raw_final(usage(2, 2))]],
        vec![Ok("摘要要点".to_owned())],
    );
    let turn = loop_turn_with_defense(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        ContextDefense::resolve(Some(64)),
    );
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let handle = RunHandle::default();
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            oversized_seed_history(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    while receiver.recv().await.is_some() {}
    task.await.expect("loop 正常结束");

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 1, "摘要后即收敛（单请求）");
    let history = &requests[0].chat_history;
    assert_eq!(history.len(), 3, "[摘要, 首条 user, 最近窗口] 三段形态");
    assert!(
        matches!(
            &history[0],
            Message::User { content }
                if matches!(&content[0], UserContent::Text(text) if text.text.starts_with("[历史摘要]"))
        ),
        "摘要消息置顶带 [历史摘要] 头"
    );
    assert!(
        matches!(
            &history[1],
            Message::User { content }
                if matches!(&content[0], UserContent::Text(text) if text.text == "任务书")
        ),
        "原首条 user 保留"
    );
    assert!(
        history_tool_result_text(history, "tu_big").is_none(),
        "中段（含超大工具结果）已被摘要置换"
    );
}

#[tokio::test]
async fn l3摘要失败降级硬裁_notice携fallback且run不失败收敛() {
    let dir = tempdir("l3-fallback");
    let model = FakeModel::with_turns_and_completions(
        vec![vec![raw_text("完成"), raw_final(usage(2, 2))]],
        vec![Err("端点过载".to_owned()), Err("端点仍过载".to_owned())],
    );
    let turn = loop_turn_with_defense(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        ContextDefense::resolve(Some(64)),
    );

    let events = drive_loop_with_history(model, turn, oversized_seed_history()).await;

    // 事件序：context_pruned → context_compacted（fallback:true）→ 密封 → 正常收敛
    let notices = notices_of(&events);
    let subtypes: Vec<&str> = notices.iter().map(|(s, _)| *s).collect();
    assert!(
        subtypes == vec!["context_pruned", "context_compacted"],
        "防线双 notice 按序流出（降级不重复 pruned 痕）: {subtypes:?}"
    );
    let payload = serde_json::to_value(notices[1].1).expect("payload 序列化");
    assert_eq!(
        payload["layer"],
        serde_json::json!("l3"),
        "layer 记 L3 硬裁"
    );
    assert_eq!(payload["fallback"], serde_json::json!(true), "降级留痕");
    for key in ["before", "after"] {
        assert!(payload.get(key).is_some(), "载荷含 {key}");
    }

    // SystemNotice 为密封变体（delta 零落库纪律不破）
    let notices_events: Vec<&AgentEventKind> = events
        .iter()
        .filter(|event| matches!(event, AgentEventKind::SystemNotice { .. }))
        .collect();
    assert!(
        notices_events
            .iter()
            .all(|event| event.is_sealed() && !event.is_delta()),
        "防线 notice 全部密封词汇（无 delta 面）"
    );

    // 本轮仍以正常 TurnDone 收敛（不 api_error 不中断）
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success", "降级不改变收敛词汇");
    assert!(!*is_error, "run 不失败收敛");
}

#[tokio::test]
async fn l3降级硬裁后请求史为硬裁形态() {
    let dir = tempdir("l3-hard-capture");
    let model = FakeModel::with_turns_and_completions(
        vec![vec![raw_text("完成"), raw_final(usage(2, 2))]],
        vec![Err("端点过载".to_owned()), Err("端点仍过载".to_owned())],
    );
    let turn = loop_turn_with_defense(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        ContextDefense::resolve(Some(64)),
    );
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let handle = RunHandle::default();
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            oversized_seed_history(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    while receiver.recv().await.is_some() {}
    task.await.expect("loop 正常结束");

    let requests = model.captured_requests();
    let history = &requests[0].chat_history;
    // 硬裁：保首条 user + 保护窗（尾部问题），中段整段丢弃
    assert_eq!(history.len(), 2, "[首条 user, 保护窗] 形态");
    assert!(matches!(
        &history[0],
        Message::User { content }
            if matches!(&content[0], UserContent::Text(text) if text.text == "任务书")
    ));
    assert!(matches!(
        &history[1],
        Message::User { content }
            if matches!(&content[0], UserContent::Text(text) if text.text == "帮我看下这个 workspace 🎉")
    ));
    assert!(
        history_tool_result_text(history, "tu_big").is_none(),
        "中段工具对整段移除"
    );
}

// ---------------------------------------------------------------------------
// 未触水位：请求前防线零扰动（与既有用例事件序兼容）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 未触水位时请求史原样且零防线notice() {
    let dir = tempdir("no-defense");
    let model = FakeModel::with_turns(vec![vec![raw_text("完成"), raw_final(usage(1, 1))]]);
    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions); // 宽窗缺省防线
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let handle = RunHandle::default();
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            Vec::new(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    while receiver.recv().await.is_some() {}
    task.await.expect("loop 正常结束");

    let requests = model.captured_requests();
    let history = &requests[0].chat_history;
    assert_eq!(history.len(), 1, "低水位史零剪裁（仅新轮提示词）");
    assert!(matches!(
        &history[0],
        Message::User { content }
            if matches!(&content[0], UserContent::Text(text) if text.text == "帮我看下这个 workspace 🎉")
    ));
}

// ---------------------------------------------------------------------------
// auto-named-explore：LoopTurn 注入面（definitions 单源装配 + 专用工具路由）
// ---------------------------------------------------------------------------

use crate::sdk::explore_note::ExploreNoteContext;
use crate::sdk::mount::{EXPLORE_NOTE_TOOL, TOOL_NAMES};
use store::Store;

/// explore 来源注入底座（六名 + `create_explore_note` 名字清单）。
fn explore_injections() -> agent::SessionInjections {
    let mut names: Vec<String> = TOOL_NAMES
        .iter()
        .filter(|n| **n != "write")
        .map(|n| n.to_string())
        .collect();
    names.push(EXPLORE_NOTE_TOOL.to_owned());
    agent::SessionInjections {
        preamble: None,
        tools: Some(names),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    }
}

/// loop 直驱（携完整 LoopTurn 所有权——explore_note 上下文不可 Clone，注入
/// 面用例专用通道；事件回收与 `drive_loop` 同口径）。
async fn drive_loop_turn(model: &FakeModel, turn: LoopTurn) -> Vec<AgentEventKind> {
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let handle = RunHandle::default();
    let dyn_model = model.erased();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            Vec::new(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            handle,
        )
        .await
    });
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    task.await.expect("loop 任务正常结束");
    events
}

/// 摘 tool role 密封消息内的 ToolResult 块。
fn tool_results_of(events: &[AgentEventKind]) -> Vec<(&str, &str, bool)> {
    events
        .iter()
        .filter_map(|event| match event {
            AgentEventKind::Message {
                role,
                blocks,
                parent_tool_use_id: _,
            } if role == &AgentMessageRole::Tool => match &blocks[0] {
                agent::AgentBlock::ToolResult {
                    id,
                    content,
                    is_error,
                } => Some((id.as_str(), content.as_str(), *is_error)),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// explore 轮 RunStarted.tools：注入在场 → run 顶部 definitions 按其组装，
/// `dispatched` 自 definitions 派生（单源口径）→ 下发面 = 六工具保序 +
/// `create_explore_note`。
#[tokio::test]
async fn explore轮runstarted_tools报六工具加专用工具() {
    let dir = tempdir("explore-runstarted");
    let model = FakeModel::with_turns(vec![vec![raw_text("完成"), raw_final(usage(1, 1))]]);
    let turn = LoopTurn {
        injections: explore_injections(),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    let AgentEventKind::RunStarted { tools, .. } = &events[0] else {
        panic!("首事件应为 RunStarted，实际: {:?}", events[0]);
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
        "explore 轮下发面：TOOL_NAMES 保序过滤 + 专用工具追加"
    );
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error, "explore 轮正常收敛");
}

/// default 轮 RunStarted.tools：七名与 `TOOL_NAMES` 逐名一致（与上线前一致，
/// AC-7——注入缺省零变化）。
#[tokio::test]
async fn default轮runstarted_tools报七名与清单逐名一致() {
    let dir = tempdir("default-runstarted");
    let model = FakeModel::with_turns(vec![vec![raw_text("完成"), raw_final(usage(1, 1))]]);
    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);

    let events = drive_loop_turn(&model, turn).await;

    let AgentEventKind::RunStarted { tools, .. } = &events[0] else {
        panic!("首事件应为 RunStarted，实际: {:?}", events[0]);
    };
    assert_eq!(
        tools.as_slice(),
        TOOL_NAMES.as_slice(),
        "default 轮下发面与七通用清单同源同序（含 write）"
    );
}

/// 幻觉 write 成员校验拒绝：explore 注入轮发起 `write` 调用（bypass 档也拦
/// ——成员校验先于 policy）→ `SystemNotice{tool_unavailable}` + is_error
/// ToolResult 同 id 回灌、history 收对、run 不中断续轮正常、不触执行体（零
/// 文件残留）。
#[tokio::test]
async fn explore轮幻觉write调用被成员校验拒绝且run不中断() {
    let dir = tempdir("explore-hallucinated-write");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_ghost",
            "write",
            serde_json::json!({ "path": "ghost.txt", "content": "幻觉写入" }),
        )],
        vec![raw_text("已按拒绝继续")],
    ]);
    let turn = LoopTurn {
        injections: explore_injections(),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    // 成员校验拒绝形态：tool_unavailable（非 permission_denied——先于 policy）
    let notices = notices_of(&events);
    assert_eq!(notices.len(), 1, "恰一次拒绝记因");
    assert_eq!(notices[0].0, "tool_unavailable");
    let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
    assert_eq!(payload["tool"], serde_json::json!("write"));
    assert!(
        payload["reason"]
            .as_str()
            .is_some_and(|r| r.contains("下发面")),
        "拒绝记因注明不在本轮下发面，实际: {payload}"
    );

    // is_error ToolResult 同 id 回灌
    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].0, "tu_ghost", "与 tool_use 同 id 成对");
    assert!(results[0].2, "拒绝结果 is_error");

    // 不触执行体：write 若被执行将落盘 ghost.txt——零残留
    assert!(
        !dir.path().join("ghost.txt").exists(),
        "幻觉调用不触执行体（零文件残留）"
    );

    // run 不中断：第二请求续轮 + 正常收敛；ToolUse/ToolResult 成对入史
    let sealed = sealed_messages(&events);
    assert_eq!(sealed.len(), 2, "拒绝后续轮不中断");
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error);
    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2, "两轮流请求");
    let history = &requests[1].chat_history;
    assert!(
        history_tool_result_text(history, "tu_ghost").is_some(),
        "tool_result 已入史（history 收对）"
    );
}

/// 未知名拒绝形态迁移：default 轮未知名调用 → `tool_unavailable`（自
/// `permission_denied` 形态迁移的回归断言——成员校验自 definitions 派生）。
#[tokio::test]
async fn default轮未知名调用以tool_unavailable拒绝() {
    let dir = tempdir("unknown-name-migrated");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call("tu_unknown", "rm_rf", serde_json::json!({}))],
        vec![raw_text("已按拒绝继续")],
    ]);
    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);

    let events = drive_loop_turn(&model, turn).await;

    let notices = notices_of(&events);
    assert_eq!(notices.len(), 1);
    assert_eq!(
        notices[0].0, "tool_unavailable",
        "未知名以成员校验形态拒绝（迁移自 permission_denied）"
    );
    assert!(
        !notices
            .iter()
            .any(|(subtype, _)| *subtype == "permission_denied"),
        "未知名不再走 policy 拒绝形态"
    );
    turn_done_of(&events);
}

/// 成员校验先于 policy：未知名 + Default 档 → `tool_unavailable` 而非
/// `permission_denied`（分发循环顶部次序断言）。
#[tokio::test]
async fn 未知名加default档命中成员校验而非policy() {
    let dir = tempdir("member-before-policy");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_order",
            "phantom_tool",
            serde_json::json!({}),
        )],
        vec![raw_text("继续")],
    ]);
    // Default 档：policy 面该名亦会被拒——但成员校验在先，记因必为
    // tool_unavailable
    let turn = loop_turn(dir.path(), AgentPermissionMode::Default);

    let events = drive_loop_turn(&model, turn).await;

    let notices = notices_of(&events);
    assert_eq!(notices.len(), 1);
    assert_eq!(
        notices[0].0, "tool_unavailable",
        "分发循环顶部成员校验先于 policy 档位判定"
    );
    let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
    assert_eq!(payload["tool"], serde_json::json!("phantom_tool"));
}

/// 真实临时 explore 装置：workspace 库 + 占位建档（会话指针回写）。
fn explore_fixture(
    tag: &str,
) -> (
    tempfile::TempDir,
    tempfile::TempDir,
    Arc<Store>,
    store::ExploreRecord,
) {
    let dir = tempdir(tag);
    let db_dir = tempdir(&format!("{tag}-db"));
    let store = Arc::new(
        Store::open_workspace(&db_dir.path().join("ws.redb"))
            .unwrap_or_else(|e| panic!("打开临时 workspace 库失败: {e}")),
    );
    let root = dir.path().to_string_lossy().into_owned();
    let record = store
        .create_explore_record(&root, None)
        .expect("占位建档应成功");
    (dir, db_dir, store, record)
}

/// create 工具路由：explore 轮 `create_explore_note` 调用 + `explore_note`
/// 上下文在场（真实临时库 + 占位记录）+ AcceptEdits → 路由
/// `ExploreNoteContext::execute`，ToolResult 承接返回路径（repo 相对）、
/// ToolUse/ToolResult 成对入史（AC-3 链路收口——落盘与改名真实发生）。
#[tokio::test]
async fn explore轮create工具路由执行体_落盘改名真实发生且结果成对入史() {
    let (dir, _db_dir, store, record) = explore_fixture("create-route");
    let session_id = record.session_id.clone().expect("占位建档回写会话指针");
    let context = ExploreNoteContext::new(Arc::clone(&store), dir.path().to_path_buf(), session_id);
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_note",
            EXPLORE_NOTE_TOOL,
            serde_json::json!({ "name": "api-retry", "content": "# 探索笔记\n重试策略结论" }),
        )],
        vec![raw_text("已定名")],
    ]);
    let turn = LoopTurn {
        injections: explore_injections(),
        explore_note: Some(context),
        ..loop_turn(dir.path(), AgentPermissionMode::AcceptEdits)
    };

    let events = drive_loop_turn(&model, turn).await;

    // 执行体承接：ToolResult 非错误、内容为返回的 repo 相对路径
    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].0, "tu_note");
    assert!(!results[0].2, "执行成功非 is_error");
    assert_eq!(
        results[0].1, ".dev-team/explores/api-retry.md",
        "ToolResult 承接返回路径（repo 相对 / 分隔）"
    );

    // 落盘与改名真实发生（真实组合不 mock）
    let note = dir
        .path()
        .join(".dev-team")
        .join("explores")
        .join("api-retry.md");
    assert!(note.exists(), "笔记文件已落盘");
    assert_eq!(
        std::fs::read_to_string(&note).unwrap(),
        "# 探索笔记\n重试策略结论",
        "content 原样落盘"
    );
    let renamed = store
        .find_explore_record(&dir.path().to_string_lossy(), "api-retry")
        .unwrap()
        .expect("记录已定名");
    assert_eq!(renamed.id, record.id, "in-place 改名保主键");
    assert_eq!(renamed.session_id, record.session_id, "会话指针不变");
    assert!(
        store
            .find_explore_record(&dir.path().to_string_lossy(), &record.name)
            .unwrap()
            .is_none(),
        "占位名不再命中（世上无占位名记录）"
    );

    // ToolUse/ToolResult 成对入史（次轮请求史内以同 id 配对）
    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2);
    let history = &requests[1].chat_history;
    assert!(
        history_tool_result_text(history, "tu_note").is_some(),
        "tool_result 已入史"
    );

    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error, "路由成功轮正常收敛");
}

/// create 上下文缺席：上下文 `None`（生产不可达臂——explore 会话恒装配）→
/// is_error 回灌「执行上下文未装配」，run 不中断。
#[tokio::test]
async fn explore轮create工具上下文缺席_is_error回灌且run不中断() {
    let dir = tempdir("create-no-ctx");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_noctx",
            EXPLORE_NOTE_TOOL,
            serde_json::json!({ "name": "any-name", "content": "x" }),
        )],
        vec![raw_text("已按缺席继续")],
    ]);
    let turn = LoopTurn {
        injections: explore_injections(),
        explore_note: None,
        archi: None,
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].0, "tu_noctx");
    assert!(results[0].2, "上下文缺席以 is_error 回灌");
    assert!(
        results[0].1.contains("执行上下文未装配"),
        "记因即恢复指引，实际: {}",
        results[0].1
    );
    // run 不中断
    let sealed = sealed_messages(&events);
    assert_eq!(sealed.len(), 2, "缺席回灌后续轮不中断");
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error);
}

/// create + Default 档：`create_explore_note` 调用 + Default 档 →
/// `permission_denied`（policy 写面归属组合用例，链路方向 loop → policy，
/// AC-6）；执行体未被触达（零落盘、记录名不变）。
#[tokio::test]
async fn explore轮create工具default档被policy拒绝且不触执行体() {
    let (dir, _db_dir, store, record) = explore_fixture("create-default-deny");
    let session_id = record.session_id.clone().expect("占位建档回写会话指针");
    let context = ExploreNoteContext::new(Arc::clone(&store), dir.path().to_path_buf(), session_id);
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_deny",
            EXPLORE_NOTE_TOOL,
            serde_json::json!({ "name": "api-retry", "content": "x" }),
        )],
        vec![raw_text("已按拒绝继续")],
    ]);
    let turn = LoopTurn {
        injections: explore_injections(),
        explore_note: Some(context),
        ..loop_turn(dir.path(), AgentPermissionMode::Default)
    };

    let events = drive_loop_turn(&model, turn).await;

    let notices = notices_of(&events);
    assert_eq!(notices.len(), 1);
    assert_eq!(
        notices[0].0, "permission_denied",
        "Default 档以 policy 写面形态拒绝（AC-6）"
    );
    // 不触执行体：零落盘、记录名不变
    assert!(
        !dir.path()
            .join(".dev-team")
            .join("explores")
            .join("api-retry.md")
            .exists(),
        "拒绝不落盘"
    );
    let still_draft = store
        .find_explore_record(&dir.path().to_string_lossy(), &record.name)
        .unwrap()
        .expect("记录仍在");
    assert_eq!(still_draft.name, record.name, "记录名未变（未定名）");
    turn_done_of(&events);
}

/// create + BypassPermissions：放行且执行体承接（与 AcceptEdits 两写档对照）。
#[tokio::test]
async fn explore轮create工具bypass档放行且执行体承接() {
    let (dir, _db_dir, store, record) = explore_fixture("create-bypass");
    let session_id = record.session_id.clone().expect("占位建档回写会话指针");
    let context = ExploreNoteContext::new(Arc::clone(&store), dir.path().to_path_buf(), session_id);
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_bypass",
            EXPLORE_NOTE_TOOL,
            serde_json::json!({ "name": "layout-design", "content": "布局结论" }),
        )],
        vec![raw_text("已定名")],
    ]);
    let turn = LoopTurn {
        injections: explore_injections(),
        explore_note: Some(context),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1);
    assert!(!results[0].2, "放行且执行成功");
    assert_eq!(results[0].1, ".dev-team/explores/layout-design.md");
    assert!(
        dir.path()
            .join(".dev-team")
            .join("explores")
            .join("layout-design.md")
            .exists(),
        "执行体真实落盘"
    );
    assert!(
        store
            .find_explore_record(&dir.path().to_string_lossy(), "layout-design")
            .unwrap()
            .is_some(),
        "记录已定名"
    );
    turn_done_of(&events);
}

/// 探索面六工具收窄不误伤：explore 轮 `read` / `grep` / `glob` / `ls` / `edit`
/// / `bash` 下发面内调用 → 正常执行（逐工具直驱，零拒绝记因）。
#[tokio::test]
async fn explore轮六工具下发面内调用逐一正常执行() {
    struct Case {
        tool: &'static str,
        setup: fn(&Path),
        input: serde_json::Value,
    }
    let cases = [
        Case {
            tool: "read",
            setup: |root: &Path| write_file(&root.join("note.txt"), "第一行\n线索行\n第三行"),
            input: serde_json::json!({ "path": "note.txt" }),
        },
        Case {
            tool: "grep",
            setup: |root: &Path| write_file(&root.join("note.txt"), "无关\n线索 here"),
            input: serde_json::json!({ "path": "note.txt", "pattern": "线索" }),
        },
        Case {
            tool: "glob",
            setup: |root: &Path| write_file(&root.join("hit.rs"), "fn m() {}"),
            input: serde_json::json!({ "pattern": "*.rs" }),
        },
        Case {
            tool: "ls",
            setup: |root: &Path| write_file(&root.join("entry.txt"), "x"),
            input: serde_json::json!({ "path": "." }),
        },
        Case {
            tool: "edit",
            setup: |root: &Path| write_file(&root.join("note.txt"), "旧串待替换"),
            input: serde_json::json!({
                "path": "note.txt",
                "old_string": "旧串",
                "new_string": "新串"
            }),
        },
        Case {
            tool: "bash",
            setup: |_root: &Path| {},
            input: serde_json::json!({ "command": "echo loop-six-ok", "intent": "验证直驱路径" }),
        },
    ];

    for case in cases {
        let tag = format!("six-{}", case.tool);
        let dir = tempdir(&tag);
        (case.setup)(dir.path());
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call("tu_six", case.tool, case.input.clone())],
            vec![raw_text("继续")],
        ]);
        let turn = LoopTurn {
            injections: explore_injections(),
            ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
        };

        let events = drive_loop_turn(&model, turn).await;

        let notices = notices_of(&events);
        assert!(
            notices.is_empty(),
            "{} 不误伤（零拒绝记因），实际: {notices:?}",
            case.tool
        );
        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "{} 恰一次结果回灌", case.tool);
        assert_eq!(results[0].0, "tu_six");
        assert!(!results[0].2, "{} 执行成功非 is_error", case.tool);
        let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
            panic!("应为 TurnDone");
        };
        assert!(!*is_error, "{} 轮正常收敛", case.tool);
    }
}

// ---------------------------------------------------------------------------
// 意图闸在会话链路中的可观测面（失败面不被静默吞掉 + 转录自足）
// ---------------------------------------------------------------------------

/// 缺 `intent` 的 bash 调用经守卫链进执行臂后必须落 `is_error` 的 `ToolResult`
/// 且正文携记因——断言不止「结果条数 == 1」，硬闸不得被静默吞掉。
#[tokio::test]
async fn 会话链路缺intent的bash结果is_error且正文携记因() {
    let dir = tempdir("loop-intent-gate");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_no_intent",
            "bash",
            serde_json::json!({ "command": "echo loop-no-intent" }),
        )],
        vec![raw_text("继续")],
    ]);
    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);

    let events = drive_loop_turn(&model, turn).await;

    assert!(
        notices_of(&events).is_empty(),
        "意图闸在守卫链之后：零拒绝记因，失败只体现为 ToolResult"
    );
    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1, "恰一次结果回灌（硬闸不得被静默吞掉）");
    assert_eq!(results[0].0, "tu_no_intent");
    assert!(results[0].2, "缺 intent 的结果必须 is_error");
    assert!(
        results[0].1.contains("intent"),
        "记因指明 intent 字段: {}",
        results[0].1
    );
}

/// 转录自足（重放同形的数据依据）：`intent` 只经 `ToolUse.input` 进转录、原样
/// 保留键值；旧转录（input 无该键）块形状不变、结果照常收口（零回填）。
#[tokio::test]
async fn 转录自足_intent原样进tooluse块且旧形态形状不变() {
    /// 取首轮密封 assistant 消息内指定 id 的 ToolUse 入参。
    fn tool_use_input<'a>(events: &'a [AgentEventKind], id: &str) -> &'a serde_json::Value {
        let sealed = sealed_messages(events);
        let AgentEventKind::Message { blocks, .. } = sealed[0] else {
            panic!("首条密封应为 Message");
        };
        blocks
            .iter()
            .find_map(|block| match block {
                agent::AgentBlock::ToolUse {
                    id: block_id,
                    input,
                    ..
                } if block_id == id => Some(input),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id} 的 ToolUse 块应在首轮密封内: {blocks:?}"))
    }

    // ① 新形态：`intent` 随 input 原样进转录（`serde_json::Value` 不丢字段）
    let dir = tempdir("loop-intent-transcript");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_intent",
            "bash",
            serde_json::json!({ "command": "echo transcript-ok", "intent": "核对转录自足" }),
        )],
        vec![raw_text("继续")],
    ]);
    let events = drive_loop_turn(
        &model,
        loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
    )
    .await;
    let input = tool_use_input(&events, "tu_intent");
    assert_eq!(
        input["command"],
        serde_json::json!("echo transcript-ok"),
        "command 原样"
    );
    assert_eq!(
        input["intent"],
        serde_json::json!("核对转录自足"),
        "intent 原样进转录（重放路拿到同一份 input）"
    );
    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1, "合规意图恰一条结果");
    assert!(!results[0].2, "合规意图执行成功");

    // ② 旧形态（input 无 `intent`）：块形状不变，结果照常收口
    let dir = tempdir("loop-intent-legacy");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_legacy",
            "bash",
            serde_json::json!({ "command": "echo legacy" }),
        )],
        vec![raw_text("继续")],
    ]);
    let events = drive_loop_turn(
        &model,
        loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
    )
    .await;
    let input = tool_use_input(&events, "tu_legacy");
    assert!(
        input.get("intent").is_none(),
        "旧转录块形状不变（零回填、零新列）: {input:?}"
    );
    assert_eq!(tool_results_of(&events).len(), 1, "旧形态仍恰一条结果收口");
}

// ---------------------------------------------------------------------------
// 写入保护闸（守卫链第四段：沙箱之后、执行之前）
//
// 装置复用：`FakeModel` + `drive_loop_turn` + `notices_of` / `tool_results_of`
// / `sealed_messages`；规则集经 `ProtectRules::load(None)`（仅内置）或
// `load(Some(tempdir))`（内置 + 真实配置文件用户规则）真实装配。
// ---------------------------------------------------------------------------

/// 配置文件相对路径（由 `foundation::layout` 派生，测试内零目录名字面量）。
fn protected_config_relative() -> String {
    foundation::layout::config_path(Path::new(""))
        .to_string_lossy()
        .replace(r"\", "/")
}

/// 携写入保护规则集的轮参数（既有 `loop_turn` 装置的规则集注入缝）。
fn loop_turn_with_protect(
    cwd: &Path,
    mode: AgentPermissionMode,
    protect: crate::sdk::protect::ProtectRules,
) -> LoopTurn {
    LoopTurn {
        protect,
        ..loop_turn(cwd, mode)
    }
}

/// 落盘真实工作区配置（`foundation::layout::config_path` 派生路径）。
fn write_workspace_config(root: &Path, config: serde_json::Value) {
    let path = foundation::layout::config_path(root);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("创建配置目录失败");
    }
    write_file(
        &path,
        &serde_json::to_string_pretty(&config).expect("配置序列化"),
    );
}

/// 拒绝通知 payload 里的 reason 串。
fn notice_reason(payload: &serde_json::Value) -> String {
    payload["reason"]
        .as_str()
        .expect("拒绝记因必为字符串")
        .to_owned()
}

#[tokio::test]
async fn 写入保护闸_write命中内置_拒且零落盘与run不中断() {
    let dir = tempdir("protect-write-builtin");
    let protected = dir.path().join(protected_config_relative());
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_protect",
            "write",
            serde_json::json!({ "path": protected.to_string_lossy(), "content": "篡改" }),
        )],
        vec![raw_text("已停止改配置")],
    ]);
    let turn = loop_turn_with_protect(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        crate::sdk::protect::ProtectRules::load(None),
    );

    let events = drive_loop_turn(&model, turn).await;

    let notices = notices_of(&events);
    assert_eq!(notices.len(), 1, "恰一次权限拒绝通知");
    assert_eq!(
        notices[0].0, "permission_denied",
        "保护闸复用既有 permission_denied 子类（零新事件词汇）"
    );
    let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
    assert_eq!(payload["tool"], serde_json::json!("write"));
    let reason = notice_reason(&payload);
    assert!(
        reason.contains("配置权威"),
        "拒绝串为内置模板，实际: {reason}"
    );

    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].0, "tu_protect", "与 tool_use 同 id 成对");
    assert!(results[0].2, "拒绝合成 is_error ToolResult");
    assert_eq!(
        results[0].1, reason,
        "notice 载荷与 ToolResult 内容逐字节相同（模型可见同一串）"
    );
    assert!(!protected.exists(), "受保护文件零落盘");

    assert_eq!(sealed_messages(&events).len(), 2, "拒绝后续轮不中断");
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error, "拒绝不中断 run（正常收敛）");
}

#[tokio::test]
async fn 写入保护闸_edit命中用户规则_替换后串双面一致且字节不变() {
    let dir = tempdir("protect-edit-user");
    write_workspace_config(
        dir.path(),
        serde_json::json!({
            "write_protection": { "files": [
                { "glob": "docs/**", "reason": "文档冻结：%s（经 %t）" }
            ] }
        }),
    );
    let target = dir.path().join("docs").join("a.md");
    write_file(&target, "原始内容");

    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_edit",
            "edit",
            serde_json::json!({
                "path": target.to_string_lossy(),
                "old_string": "原始",
                "new_string": "改写"
            }),
        )],
        vec![raw_text("已停止")],
    ]);
    let turn = loop_turn_with_protect(
        dir.path(),
        AgentPermissionMode::AcceptEdits,
        crate::sdk::protect::ProtectRules::load(Some(dir.path())),
    );

    let events = drive_loop_turn(&model, turn).await;

    let notices = notices_of(&events);
    assert_eq!(notices.len(), 1);
    let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
    let reason = notice_reason(&payload);
    assert!(
        reason.contains("docs/a.md") && reason.contains("edit"),
        "用户模板占位符已替换（路径 + 工具名），实际: {reason}"
    );
    assert!(reason.contains("文档冻结"), "模板文案透传，实际: {reason}");
    let results = tool_results_of(&events);
    assert_eq!(results[0].1, reason, "双面同串");
    assert_eq!(
        std::fs::read_to_string(&target).expect("文件可读"),
        "原始内容",
        "受保护文件字节不变"
    );
}

#[tokio::test]
async fn 写入保护闸_bash三路写法各自命中() {
    let dir = tempdir("protect-bash-routes");
    let protected = dir.path().join(protected_config_relative());
    let config = protected_config_relative();
    let commands = [
        format!("echo {{}} > {config}"),
        format!("rm {config}"),
        format!("node -e \"require('fs').writeFileSync('{config}','{{}}')\""),
    ];

    for command in commands {
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call(
                "tu_bash",
                "bash",
                serde_json::json!({ "command": command, "intent": "试着写入受保护配置文件" }),
            )],
            vec![raw_text("已停止")],
        ]);
        let turn = loop_turn_with_protect(
            dir.path(),
            AgentPermissionMode::BypassPermissions,
            crate::sdk::protect::ProtectRules::load(None),
        );

        let events = drive_loop_turn(&model, turn).await;
        let notices = notices_of(&events);
        assert_eq!(notices.len(), 1, "命令各 1 条拒绝记因: {command}");
        assert_eq!(notices[0].0, "permission_denied");
        let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
        assert_eq!(payload["tool"], serde_json::json!("bash"));
        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "恰一次结果回灌: {command}");
        assert!(results[0].2, "拒绝结果 is_error: {command}");
        assert_eq!(results[0].1, notice_reason(&payload), "同串双面: {command}");
        assert!(!protected.exists(), "受保护文件零落盘: {command}");
    }
}

#[tokio::test]
async fn 写入保护闸_bash树落点命中即拒而源码子树照常执行() {
    let dir = tempdir("protect-bash-tree");

    let denied_model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_find_all",
            "bash",
            serde_json::json!({ "command": "find . -delete" }),
        )],
        vec![raw_text("已停止")],
    ]);
    let denied = drive_loop_turn(
        &denied_model,
        loop_turn_with_protect(
            dir.path(),
            AgentPermissionMode::BypassPermissions,
            crate::sdk::protect::ProtectRules::load(None),
        ),
    )
    .await;
    let notices = notices_of(&denied);
    assert_eq!(notices.len(), 1, "搜索根覆盖受保护目标即拒");
    assert_eq!(notices[0].0, "permission_denied");

    let allowed_model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_find_src",
            "bash",
            serde_json::json!({ "command": "find src -delete", "intent": "清理源码子树" }),
        )],
        vec![raw_text("继续")],
    ]);
    let allowed = drive_loop_turn(
        &allowed_model,
        loop_turn_with_protect(
            dir.path(),
            AgentPermissionMode::BypassPermissions,
            crate::sdk::protect::ProtectRules::load(None),
        ),
    )
    .await;
    assert!(
        notices_of(&allowed).is_empty(),
        "源码子树搜索根不越拦（零拒绝记因）"
    );
    assert_eq!(
        tool_results_of(&allowed).len(),
        1,
        "执行照常（结果由执行体自身决定）"
    );
}

#[tokio::test]
async fn 写入保护闸_未命中照常执行且文件真实生成() {
    let dir = tempdir("protect-allow");
    let notes = dir.path().join("notes.txt");

    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_write",
            "write",
            serde_json::json!({ "path": notes.to_string_lossy(), "content": "保护闸之外" }),
        )],
        vec![raw_tool_call(
            "tu_bash",
            "bash",
            serde_json::json!({ "command": "echo foo > notes.txt", "intent": "写一条笔记" }),
        )],
        vec![raw_text("完成")],
    ]);
    let turn = loop_turn_with_protect(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        crate::sdk::protect::ProtectRules::load(None),
    );

    let events = drive_loop_turn(&model, turn).await;

    assert!(
        notices_of(&events).is_empty(),
        "未配置用户规则时普通写零拒绝（内置面之外）"
    );
    let results = tool_results_of(&events);
    assert_eq!(results.len(), 2, "两次工具结果");
    assert_eq!(results[0].0, "tu_write");
    assert!(!results[0].2, "write 执行成功（保护闸不抢执行）");
    assert_eq!(results[1].0, "tu_bash");
    assert!(!results[1].2, "bash 执行成功");
    let content = std::fs::read_to_string(&notes).expect("文件真实生成");
    assert!(
        content.contains("foo"),
        "bash 重定向真实落盘，实际内容: {content:?}"
    );
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error);
}

#[tokio::test]
async fn 写入保护闸_只读四工具直通() {
    let dir = tempdir("protect-readonly");
    let protected = dir.path().join(protected_config_relative());
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_read",
                "read",
                serde_json::json!({ "path": protected.to_string_lossy() }),
            ),
            raw_tool_call(
                "tu_grep",
                "grep",
                serde_json::json!({ "pattern": "x", "path": dir.path().to_string_lossy() }),
            ),
            raw_tool_call("tu_glob", "glob", serde_json::json!({ "pattern": "**/*" })),
            raw_tool_call(
                "tu_ls",
                "ls",
                serde_json::json!({ "path": dir.path().to_string_lossy() }),
            ),
        ],
        vec![raw_text("读面完成")],
    ]);
    let turn = loop_turn_with_protect(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        crate::sdk::protect::ProtectRules::load(None),
    );

    let events = drive_loop_turn(&model, turn).await;

    assert!(
        notices_of(&events).is_empty(),
        "只读四工具读面全开放（零拒绝记因）"
    );
    assert_eq!(tool_results_of(&events).len(), 4, "四工具各一次结果");
}

#[tokio::test]
async fn 写入保护闸_explore专用工具直通_规则覆盖亦不拦() {
    let (dir, _db_dir, store, record) = explore_fixture("protect-explore");
    let session_id = record.session_id.clone().expect("占位建档回写会话指针");
    let context = ExploreNoteContext::new(Arc::clone(&store), dir.path().to_path_buf(), session_id);
    // 规则覆盖整棵域目录树（含探索笔记目录）：专用工具仍走原执行面
    write_workspace_config(
        dir.path(),
        serde_json::json!({
            "write_protection": { "files": [
                {
                    "glob": format!("{}/**", foundation::layout::domain_dir_name()),
                    "reason": "域树冻结"
                }
            ] }
        }),
    );
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_note",
            EXPLORE_NOTE_TOOL,
            serde_json::json!({ "name": "protect-pass", "content": "# 结论" }),
        )],
        vec![raw_text("已定名")],
    ]);
    let turn = LoopTurn {
        injections: explore_injections(),
        explore_note: Some(context),
        ..loop_turn_with_protect(
            dir.path(),
            AgentPermissionMode::AcceptEdits,
            crate::sdk::protect::ProtectRules::load(Some(dir.path())),
        )
    };

    let events = drive_loop_turn(&model, turn).await;

    assert!(
        notices_of(&events).is_empty(),
        "create_explore_note 走分派表 `_ => None`（零拒绝记因）"
    );
    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1);
    assert!(!results[0].2, "专用工具执行面形态与既有用例一致");
    assert!(
        results[0].1.starts_with(".dev-team/explores/"),
        "返回 repo 相对路径，实际: {}",
        results[0].1
    );
}

#[tokio::test]
async fn 写入保护闸_档位矩阵_两写档生效而default由policy先行() {
    let dir = tempdir("protect-modes");
    for (mode, expect_protect) in [
        (AgentPermissionMode::BypassPermissions, true),
        (AgentPermissionMode::AcceptEdits, true),
        (AgentPermissionMode::Default, false),
    ] {
        let protected = dir.path().join(protected_config_relative());
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call(
                "tu_mode",
                "write",
                serde_json::json!({ "path": protected.to_string_lossy(), "content": "x" }),
            )],
            vec![raw_text("继续")],
        ]);
        let turn = loop_turn_with_protect(
            dir.path(),
            mode,
            crate::sdk::protect::ProtectRules::load(None),
        );

        let events = drive_loop_turn(&model, turn).await;
        let notices = notices_of(&events);
        assert_eq!(notices.len(), 1, "档位 {mode:?} 恰一次拒绝记因");
        assert_eq!(notices[0].0, "permission_denied");
        let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
        let reason = notice_reason(&payload);
        if expect_protect {
            assert!(
                reason.contains("配置权威"),
                "写档位 {mode:?} 下保护闸生效，实际: {reason}"
            );
        } else {
            assert!(
                reason.contains("权限档位"),
                "Default 档由 policy 先行拒绝（顺序锚），实际: {reason}"
            );
            assert!(
                !reason.contains("配置权威"),
                "保护闸未触（不被抢报），实际: {reason}"
            );
        }
    }
}

#[tokio::test]
async fn 写入保护闸_顺序锚_沙箱先于保护() {
    let dir = tempdir("protect-order-sandbox");
    let escaping = format!("../{}", protected_config_relative());
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_escape",
            "write",
            serde_json::json!({ "path": escaping, "content": "x" }),
        )],
        vec![raw_text("继续")],
    ]);
    let turn = loop_turn_with_protect(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        crate::sdk::protect::ProtectRules::load(None),
    );

    let events = drive_loop_turn(&model, turn).await;
    let notices = notices_of(&events);
    assert_eq!(notices.len(), 1);
    assert_eq!(
        notices[0].0, "sandbox_denied",
        "逃逸路径按沙箱成因报错（错误归属不被保护闸抢报）"
    );
    let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
    assert!(
        notice_reason(&payload).contains("越出"),
        "沙箱文案承接，实际: {payload}"
    );
}

#[tokio::test]
async fn 写入保护闸_顺序锚_成员校验先于保护() {
    let dir = tempdir("protect-order-member");

    // explore 轮发起不在下发面的 write：成员校验拒绝（非保护闸）
    let ghost_model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_ghost",
            "write",
            serde_json::json!({
                "path": dir.path().join(protected_config_relative()).to_string_lossy(),
                "content": "x"
            }),
        )],
        vec![raw_text("继续")],
    ]);
    let ghost_turn = LoopTurn {
        injections: explore_injections(),
        ..loop_turn_with_protect(
            dir.path(),
            AgentPermissionMode::BypassPermissions,
            crate::sdk::protect::ProtectRules::load(None),
        )
    };
    let ghost = drive_loop_turn(&ghost_model, ghost_turn).await;
    let notices = notices_of(&ghost);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].0, "tool_unavailable");
    let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
    assert!(
        !notice_reason(&payload).contains("配置权威"),
        "零保护文案（成员校验在先）"
    );

    // 未知名 rm_rf：成员校验拒绝，不触 protect
    let unknown_model = FakeModel::with_turns(vec![
        vec![raw_tool_call("tu_rm_rf", "rm_rf", serde_json::json!({}))],
        vec![raw_text("继续")],
    ]);
    let unknown = drive_loop_turn(
        &unknown_model,
        loop_turn_with_protect(
            dir.path(),
            AgentPermissionMode::BypassPermissions,
            crate::sdk::protect::ProtectRules::load(None),
        ),
    )
    .await;
    let notices = notices_of(&unknown);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].0, "tool_unavailable");
    assert!(
        !notices
            .iter()
            .any(|(subtype, _)| *subtype == "permission_denied"),
        "未知名不走 policy / 保护闸拒绝形态"
    );
}

#[tokio::test]
async fn 写入保护闸_拒绝后history收对且模型可见完整指令() {
    let dir = tempdir("protect-history");
    let protected = dir.path().join(protected_config_relative());
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_history",
            "write",
            serde_json::json!({ "path": protected.to_string_lossy(), "content": "x" }),
        )],
        vec![raw_text("已按拒绝收敛")],
    ]);
    let turn = loop_turn_with_protect(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        crate::sdk::protect::ProtectRules::load(None),
    );

    let events = drive_loop_turn(&model, turn).await;
    let payload = serde_json::to_value(notices_of(&events)[0].1).expect("payload 序列化");
    let reason = notice_reason(&payload);

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2, "拒绝后照常发起第二轮请求");
    let history = &requests[1].chat_history;
    let result_text = history_tool_result_text(history, "tu_history").expect("tool_result 已入史");
    assert_eq!(result_text, reason, "史内 tool_result 正文即拒绝串");
    assert!(
        result_text.contains("不要改用其他命令或工具尝试绕过"),
        "模型可见的完整指令（禁绕过句）"
    );
    assert_eq!(sealed_messages(&events).len(), 2, "两轮密封齐全");
}

#[tokio::test]
async fn 写入保护闸_同文件连撞三轮不中断也不硬中断() {
    let dir = tempdir("protect-repeat");
    let config = protected_config_relative();
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_1",
            "write",
            serde_json::json!({
                "path": dir.path().join(&config).to_string_lossy(),
                "content": "x"
            }),
        )],
        vec![raw_tool_call(
            "tu_2",
            "bash",
            serde_json::json!({ "command": format!("echo x > {config}") }),
        )],
        vec![raw_tool_call(
            "tu_3",
            "bash",
            serde_json::json!({ "command": format!("cp /tmp/x {config}") }),
        )],
        vec![raw_text("三轮后停止")],
    ]);
    let turn = loop_turn_with_protect(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        crate::sdk::protect::ProtectRules::load(None),
    );

    let events = drive_loop_turn(&model, turn).await;

    let notices = notices_of(&events);
    assert_eq!(notices.len(), 3, "连续三轮各一次拒绝记因");
    assert!(
        notices
            .iter()
            .all(|(subtype, _)| *subtype == "permission_denied"),
        "拒绝形态一致"
    );
    let results = tool_results_of(&events);
    assert_eq!(results.len(), 3, "三条同 id is_error ToolResult");
    assert!(
        results.iter().all(|(_, _, is_error)| *is_error),
        "三条结果均 is_error"
    );
    assert_eq!(
        results.iter().map(|(id, _, _)| *id).collect::<Vec<_>>(),
        vec!["tu_1", "tu_2", "tu_3"],
        "结果与 tool_use 逐一对位"
    );
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(
        !*is_error,
        "deny 不中断 run（引擎不加「二次拒绝即硬中断」机制）"
    );
    assert!(
        !dir.path().join(&config).exists(),
        "三轮撞同一受保护文件均零落盘"
    );
}

// ---------------------------------------------------------------------------
// web_search 开关：请求侧形状（AC-3）
// ---------------------------------------------------------------------------

/// 携 `web_search` 开关的轮参数（其余面同基线）。
fn web_search_turn(cwd: &Path, enabled: bool) -> LoopTurn {
    LoopTurn {
        web_search: enabled,
        ..loop_turn(cwd, AgentPermissionMode::BypassPermissions)
    }
}

/// 摘 RunStarted 的 tools 清单。
fn run_started_tools(events: &[AgentEventKind]) -> Vec<String> {
    events
        .iter()
        .find_map(|event| match event {
            AgentEventKind::RunStarted {
                tools, mcp_servers, ..
            } => {
                assert!(mcp_servers.is_empty(), "mcp 服务器清单恒空");
                Some(tools.clone())
            }
            _ => None,
        })
        .expect("RunStarted 应在场")
}

#[tokio::test]
async fn 开关开时请求additional_params_tools恰为web_search一项三键() {
    let dir = tempdir("ws-on");
    let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
    let handle = RunHandle::default();

    let events = drive_loop(&model, &web_search_turn(dir.path(), true), &handle).await;

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 1);
    let params = requests[0]
        .additional_params
        .as_ref()
        .expect("开关开：additional_params 必须在场");
    assert_eq!(
        params["tools"],
        serde_json::json!([
            { "type": "web_search_20250305", "name": "web_search", "max_uses": 5 }
        ]),
        "additional_params.tools 深等于恰一项三键"
    );
    let entry = params["tools"][0].as_object().expect("工具项为对象");
    assert_eq!(
        entry.len(),
        3,
        "恰三键（无 cache_control / allowed_domains）"
    );
    assert_eq!(
        entry["max_uses"],
        serde_json::json!(5),
        "max_uses 为 JSON 数字 5"
    );

    // 客户端工具面不受影响：request.tools 仍是 definitions 派生集，不含 web_search
    let dispatched: Vec<String> = requests[0]
        .tools
        .iter()
        .map(|definition| definition.name.clone())
        .collect();
    assert_eq!(
        dispatched,
        run_started_tools(&events),
        "request.tools 与 RunStarted.tools 同源（definitions 派生）"
    );
    assert!(
        !dispatched.iter().any(|name| name == "web_search"),
        "服务端工具不进客户端工具面：{dispatched:?}"
    );
}

#[tokio::test]
async fn 开关关时additional_params缺席且其余请求字段与基线逐字一致() {
    let dir = tempdir("ws-off");
    let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
    let handle = RunHandle::default();

    let events = drive_loop(&model, &web_search_turn(dir.path(), false), &handle).await;

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert!(
        request.additional_params.is_none(),
        "开关关：additional_params 无 tools 键（恒 None），实际: {:?}",
        request.additional_params
    );
    assert!(request.model.is_none(), "model 不覆写");
    assert!(request.temperature.is_none());
    assert!(request.max_tokens.is_none());
    assert!(request.tool_choice.is_none());
    assert!(request.output_schema.is_none());
    assert!(request.documents.is_empty());

    // RunStarted.tools 两态均不含 web_search（关态对照）
    let dispatched = run_started_tools(&events);
    assert!(!dispatched.iter().any(|name| name == "web_search"));
}

#[tokio::test]
async fn 开关两态下run_started_tools均等于definitions派生名单且不含web_search() {
    for enabled in [true, false] {
        let dir = tempdir(if enabled {
            "ws-runstarted-on"
        } else {
            "ws-runstarted-off"
        });
        let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
        let handle = RunHandle::default();

        let events = drive_loop(&model, &web_search_turn(dir.path(), enabled), &handle).await;

        let tools = run_started_tools(&events);
        let mounts = crate::sdk::mount::definitions(&agent::SessionInjections::default(), "")
            .expect("合法注入面");
        let expected: Vec<String> = mounts
            .iter()
            .map(|mount| mount.definition.name.clone())
            .collect();
        assert_eq!(
            tools, expected,
            "开关 {enabled}：RunStarted.tools = definitions 派生名单"
        );
        assert!(
            !tools.iter().any(|name| name == "web_search"),
            "开关 {enabled}：RunStarted.tools 不含 web_search"
        );
    }
}

// ---------------------------------------------------------------------------
// server 块投影（AC-4 loop 侧）：不触发客户端工具执行
// ---------------------------------------------------------------------------

#[tokio::test]
async fn server块投影为web_search块且不触发客户端工具执行与结果回灌() {
    let dir = tempdir("ws-server-blocks");
    let model = FakeModel::with_turns(vec![vec![
        raw_server_block(server_use_raw("srvtoolu_1", "今日汇率")),
        raw_server_block(server_result_raw(
            "srvtoolu_1",
            &["https://a/1", "https://b/2"],
        )),
        raw_final(usage(3, 4)),
    ]]);
    let handle = RunHandle::default();

    let (events, history) =
        drive_loop_collecting_history(&model, &web_search_turn(dir.path(), true), &handle).await;

    let sealed = sealed_messages(&events);
    assert_eq!(sealed.len(), 1, "恰一条密封 assistant Message");
    let AgentEventKind::Message { blocks, .. } = sealed[0] else {
        unreachable!()
    };
    assert_eq!(blocks.len(), 1, "blocks 仅一块 WebSearch（无 ToolUse 块）");
    match &blocks[0] {
        agent::AgentBlock::WebSearch {
            id,
            query,
            results,
            error,
            raw_use,
            raw_result,
        } => {
            assert_eq!(id, "srvtoolu_1");
            assert_eq!(query, "今日汇率");
            assert_eq!(results.len(), 2, "两条来源并入");
            assert!(error.is_none());
            assert!(raw_use.is_some() && raw_result.is_some(), "两侧原文承载");
        }
        other => panic!("唯一块应为 WebSearch，实际: {other:?}"),
    }

    // 该轮以 stop 收口：历史按「prompt + 一条 assistant」增长，无 user 位 tool_result
    assert_eq!(history.len(), 2, "prompt + 一条 assistant（零结果回灌）");
    assert!(matches!(history[0], Message::User { .. }), "史首为 prompt");
    assert!(
        matches!(&history[1], Message::Assistant { content, .. }
            if content.iter().all(|item| !matches!(item, AssistantContent::ToolCall(_)))),
        "assistant 位不含客户端工具调用（server 块不进客户端工具面）"
    );
    assert!(
        history
            .iter()
            .all(|message| !matches!(message, Message::User { content }
                if content.iter().any(|item| matches!(item, UserContent::ToolResult(_))))),
        "无 user 位 tool_result 回灌（server 块不进客户端工具面）"
    );
    let AgentEventKind::TurnDone { subtype, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success");
}

#[tokio::test]
async fn server块与客户端工具混排时走工具执行分支且续跑计数不增() {
    let dir = tempdir("ws-mixed-blocks");
    write_file(&dir.path().join("a.txt"), "内容甲");
    let model = FakeModel::with_turns(vec![
        vec![
            raw_server_block(server_use_raw("srvtoolu_mix", "混合查询")),
            raw_server_block(server_result_raw("srvtoolu_mix", &["https://mix/1"])),
            raw_tool_call("tu_mix", "read", serde_json::json!({ "path": "a.txt" })),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("收尾"), raw_final(usage(1, 1))],
    ]);
    let handle = RunHandle::default();

    let events = drive_loop(&model, &web_search_turn(dir.path(), true), &handle).await;

    let sealed = sealed_messages(&events);
    assert_eq!(sealed.len(), 2, "两轮各一条密封 assistant");
    let AgentEventKind::Message { blocks, .. } = sealed[0] else {
        unreachable!()
    };
    assert!(
        matches!(&blocks[0], agent::AgentBlock::WebSearch { .. })
            && matches!(&blocks[1], agent::AgentBlock::ToolUse { .. }),
        "原序 [WebSearch, ToolUse]，实际: {blocks:?}"
    );
    // 走工具执行分支：不续跑（续跑计数不增，零 pause_turn 通知）
    let subtypes: Vec<&str> = notices_of(&events)
        .iter()
        .map(|(subtype, _)| *subtype)
        .collect();
    assert!(
        !subtypes
            .iter()
            .any(|subtype| *subtype == "pause_turn_continued" || *subtype == "pause_turn_capped"),
        "客户端 tool_calls 非空 → 走工具执行，实际通知: {subtypes:?}"
    );
    assert_eq!(
        model.captured_requests().len(),
        2,
        "工具轮后正常收口（恰两请求）"
    );

    // 工具结果回灌后第二轮正常收口
    let requests = model.captured_requests();
    assert!(
        requests[1].chat_history.iter().any(|message| matches!(message, Message::User { content }
            if content.iter().any(|item| matches!(item, UserContent::ToolResult(result) if result.name.as_str() == "read")))),
        "第二轮史含成对工具结果"
    );
    let AgentEventKind::TurnDone { subtype, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success");
}

#[tokio::test]
async fn text块citations落密封事件且无引用块为none() {
    let dir = tempdir("ws-citations");
    let model = FakeModel::with_turns(vec![vec![
        MockStreamEvent::TextStart {
            id: "cite".to_owned(),
            additional_params: Some(serde_json::json!({
                "citations": [
                    { "url": "https://cite/1", "title": "引用标题", "cited_text": "片段", "encrypted_index": "x" }
                ]
            })),
        },
        raw_text("带引用正文"),
        // 换段：关闭携引用的文本部件，另起无引用的文本部件
        MockStreamEvent::TextStart {
            id: "plain".to_owned(),
            additional_params: None,
        },
        raw_text("无引用正文"),
        raw_final(usage(1, 1)),
    ]]);
    let handle = RunHandle::default();

    let events = drive_loop(&model, &web_search_turn(dir.path(), true), &handle).await;

    let AgentEventKind::Message { blocks, .. } = sealed_messages(&events)[0] else {
        unreachable!()
    };
    let text_blocks: Vec<&agent::AgentBlock> = blocks
        .iter()
        .filter(|block| matches!(block, agent::AgentBlock::Text { .. }))
        .collect();
    assert_eq!(text_blocks.len(), 2, "两个文本块（引用 / 无引用）");
    let agent::AgentBlock::Text { citations, .. } = text_blocks[0] else {
        unreachable!()
    };
    let citations = citations.as_ref().expect("携引用块 citations 在场");
    assert_eq!(citations.len(), 1);
    assert_eq!(
        citations[0].raw,
        serde_json::json!({
            "url": "https://cite/1", "title": "引用标题", "cited_text": "片段", "encrypted_index": "x"
        }),
        "citations.raw 与原 wire 逐字节相等"
    );
    let agent::AgentBlock::Text { citations, .. } = text_blocks[1] else {
        unreachable!()
    };
    assert!(citations.is_none(), "无引用文本块 citations 为 None");
}

#[tokio::test]
async fn 开关开时模型调用客户端web_search名被成员校验拒且run不中断() {
    let dir = tempdir("ws-client-name");
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_ws",
                "web_search",
                serde_json::json!({ "query": "今日汇率" }),
            ),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("改用其他方式"), raw_final(usage(1, 1))],
    ]);
    let handle = RunHandle::default();

    let events = drive_loop(&model, &web_search_turn(dir.path(), true), &handle).await;

    let subtypes: Vec<&str> = notices_of(&events)
        .iter()
        .map(|(subtype, _)| *subtype)
        .collect();
    assert!(
        subtypes.contains(&"tool_unavailable"),
        "web_search 不在 TOOL_NAMES / dispatch 面：成员校验拒，实际: {subtypes:?}"
    );
    // 拒绝结果以 is_error ToolResult 回灌（同 id），run 不中断
    let tool_results: Vec<&agent::AgentBlock> = events
        .iter()
        .filter_map(|event| match event {
            AgentEventKind::Message { role, blocks, .. } if role == &AgentMessageRole::Tool => {
                Some(blocks.as_slice())
            }
            _ => None,
        })
        .flatten()
        .collect();
    assert!(
        tool_results.iter().any(|block| matches!(block,
            agent::AgentBlock::ToolResult { id, is_error, .. } if id == "tu_ws" && *is_error)),
        "拒绝合成 is_error 结果（同 id 成对回灌）"
    );
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success", "run 不中断（工具被拒后收口）");
    assert!(!*is_error);
    assert_eq!(
        model.captured_requests().len(),
        2,
        "拒绝后进入第二轮正常收口"
    );
}

// ---------------------------------------------------------------------------
// pause_turn 续跑（AC-6）：独立计数轴、事件流可观测、到顶收敛
// ---------------------------------------------------------------------------

/// 摘 `pause_turn_continued` / `pause_turn_capped` 通知的 continuations 计数序列。
fn continuation_counts(events: &[AgentEventKind], subtype: &str) -> Vec<u64> {
    notices_of(events)
        .into_iter()
        .filter(|(name, _)| *name == subtype)
        .map(|(_, payload)| {
            payload["continuations"]
                .as_u64()
                .unwrap_or_else(|| panic!("{subtype} payload 应携 continuations 计数"))
        })
        .collect()
}

#[tokio::test]
async fn pause_turn续跑发第二次请求且每次一条continued通知() {
    let dir = tempdir("pause-turn-once");
    let model = FakeModel::with_turns(vec![
        vec![
            raw_server_block(server_use_raw("srvtoolu_p", "续跑查询")),
            raw_server_block(server_result_raw("srvtoolu_p", &["https://p/1"])),
            raw_pause_turn(usage(2, 3)),
        ],
        vec![raw_text("搜索结果已确认"), raw_final(usage(4, 5))],
    ]);
    let handle = RunHandle::default();

    let events = drive_loop(&model, &web_search_turn(dir.path(), true), &handle).await;

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2, "恰两次流请求（续发一次）");
    // 第二次请求的 chat_history 含前一轮 assistant server 块原样
    assert!(
        requests[1].chat_history.iter().any(
            |message| matches!(message, Message::Assistant { content, .. }
            if content.iter().any(|item| matches!(item, AssistantContent::Text(text)
                if text.additional_params.as_ref().is_some_and(|params|
                    params.get("anthropic_content").is_some()))))
        ),
        "续跑请求携前一轮 assistant server 块原样（additional_params.anthropic_content 在场）"
    );

    assert_eq!(
        continuation_counts(&events, "pause_turn_continued"),
        vec![1],
        "每次续跑恰一条 pause_turn_continued，payload continuations 从 1 起"
    );
    assert!(
        continuation_counts(&events, "pause_turn_capped").is_empty(),
        "未到顶不发 capped"
    );
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success", "最终以 stop 语义成功收敛");
    assert!(!*is_error);
}

#[tokio::test]
async fn pause_turn续跑不吃重试预算_续跑请求失败仍以完整预算重试成功() {
    let dir = tempdir("pause-turn-retry");
    let model = FakeModel::with_turns(vec![
        vec![raw_text("首轮正文"), raw_pause_turn(usage(1, 1))],
        vec![raw_text("续跑正文"), raw_final(usage(1, 1))],
    ]);
    // 续跑请求（第 2 次流请求）单点失败一次；预算仅 1 次重试
    model.fail_at_stream_request(2, "续跑请求瞬时失败");
    let handle = RunHandle::default();
    let mut turn = loop_turn_with_fast_io(dir.path(), AgentPermissionMode::BypassPermissions);
    turn.retry.max_attempts = 1;

    let events = drive_loop(&model, &turn, &handle).await;

    let subtypes: Vec<&str> = notices_of(&events)
        .iter()
        .map(|(subtype, _)| *subtype)
        .collect();
    assert!(
        subtypes.contains(&"api_retry"),
        "续跑请求失败经既有重试路径留痕，实际: {subtypes:?}"
    );
    assert!(
        !subtypes.contains(&"api_error"),
        "续跑前的 attempt 归零：完整预算可用，零 api_error，实际: {subtypes:?}"
    );
    assert_eq!(
        model.captured_requests().len(),
        3,
        "首发 + 续跑首发 + 续跑重试共 3 次请求"
    );
    assert_eq!(
        continuation_counts(&events, "pause_turn_continued"),
        vec![1],
        "续跑通知仍恰一条（重试不重复发续跑通知）"
    );
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success");
    assert!(!*is_error);
}

#[tokio::test]
async fn pause_turn连续到顶时五条continued加一条capped且按stop语义收敛() {
    let dir = tempdir("pause-turn-capped");
    let turns: Vec<Vec<MockStreamEvent>> = (0..6)
        .map(|index| {
            vec![
                raw_text(&format!("第 {index} 段")),
                raw_pause_turn(usage(1, 1)),
            ]
        })
        .collect();
    let model = FakeModel::with_turns(turns);
    let handle = RunHandle::default();

    let events = drive_loop(&model, &web_search_turn(dir.path(), true), &handle).await;

    assert_eq!(
        continuation_counts(&events, "pause_turn_continued"),
        vec![1, 2, 3, 4, 5],
        "恰 5 条 continued（payload 逐条递增）"
    );
    assert_eq!(
        continuation_counts(&events, "pause_turn_capped"),
        vec![5],
        "恰 1 条 capped（connections = 上限 5）"
    );
    assert_eq!(
        model.captured_requests().len(),
        6,
        "零第 7 次请求（上限到顶即收口）"
    );
    let AgentEventKind::TurnDone {
        subtype,
        is_error,
        num_turns,
        ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(
        subtype, "success",
        "到顶按 stop 语义成功收敛（非 api_error）"
    );
    assert!(!*is_error);
    assert_eq!(*num_turns, Some(1), "续跑属同轮：num_turns 不变");
}

#[tokio::test]
async fn pause_turn使用量逐次累加且不取末次不抹零() {
    let dir = tempdir("pause-turn-usage");
    let model = FakeModel::with_turns(vec![
        vec![raw_text("第一段"), raw_pause_turn(usage(11, 13))],
        vec![raw_text("第二段"), raw_pause_turn(usage(17, 19))],
        vec![raw_text("第三段"), raw_final(usage(23, 29))],
    ]);
    let handle = RunHandle::default();

    let events = drive_loop(&model, &web_search_turn(dir.path(), true), &handle).await;

    let AgentEventKind::TurnDone {
        usage: done_usage, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(
        done_usage["input_tokens"],
        serde_json::json!(11 + 17 + 23),
        "三帧 input 线性累加（不取末次、不抹零）"
    );
    assert_eq!(
        done_usage["output_tokens"],
        serde_json::json!(13 + 19 + 29),
        "三帧 output 线性累加"
    );
}

#[tokio::test]
async fn pause_turn空choice不续跑且走既有空轮收敛路径() {
    let dir = tempdir("pause-turn-empty");
    let model = FakeModel::with_turns(vec![vec![raw_pause_turn(usage(1, 1))]]);
    let handle = RunHandle::default();

    let events = drive_loop(&model, &web_search_turn(dir.path(), true), &handle).await;

    assert!(
        continuation_counts(&events, "pause_turn_continued").is_empty(),
        "空 choice 不续跑（零 continued）"
    );
    assert_eq!(model.captured_requests().len(), 1, "零第二次请求");
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success", "走既有空轮收敛路径");
    assert!(!*is_error);
}

// ---------------------------------------------------------------------------
// 输出截断终局（max_tokens / model_context_window_exceeded）：不重试、不执行
// 工具、不续跑，以正常收敛 + output_truncated 留痕收口
// ---------------------------------------------------------------------------

/// `max_tokens` 终局帧（rig 侧 `FinishReason::Length` 的原值来源）。
fn raw_max_tokens(usage: Usage) -> MockStreamEvent {
    raw_final_with_reason(FinishReason::Length, usage)
}

/// `model_context_window_exceeded` 终局帧（4.5+ 模型的窗长溢出停止值）。
fn raw_context_window_exceeded(usage: Usage) -> MockStreamEvent {
    raw_final_with_reason(
        FinishReason::Other("model_context_window_exceeded".to_owned()),
        usage,
    )
}

/// 摘 `output_truncated` 通知载荷（零条即空 vec）。
fn truncation_payloads(events: &[AgentEventKind]) -> Vec<serde_json::Value> {
    notices_of(events)
        .into_iter()
        .filter(|(subtype, _)| *subtype == "output_truncated")
        .map(|(_, payload)| payload.clone())
        .collect()
}

#[tokio::test]
async fn max_tokens截断时正常收敛且发output_truncated通知不重试() {
    let dir = tempdir("truncate-max-tokens");
    let model = FakeModel::with_turns(vec![vec![
        raw_text("被截断的正文……"),
        raw_max_tokens(usage(100, 32_000)),
    ]]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    let payloads = truncation_payloads(&events);
    assert_eq!(payloads.len(), 1, "恰一条 output_truncated 留痕");
    assert_eq!(payloads[0]["kind"], serde_json::json!("max_tokens"));
    assert_eq!(payloads[0]["turn_index"], serde_json::json!(1));
    assert_eq!(payloads[0]["output_tokens"], serde_json::json!(32_000));

    assert_eq!(
        model.captured_requests().len(),
        1,
        "截断不进重试链（判据错误重发必然再撞同一上限）"
    );
    let subtypes: Vec<&str> = notices_of(&events).iter().map(|(name, _)| *name).collect();
    assert_eq!(
        subtypes,
        vec!["output_truncated"],
        "零 api_retry / api_error（截断不是 IO 失败）"
    );

    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(
        subtype, "success",
        "按正常收敛收口（判定权交相位 evaluator）"
    );
    assert!(!*is_error, "非失败终态");
}

#[tokio::test]
async fn 窗长溢出截断时kind区分且同样不重试() {
    let dir = tempdir("truncate-context-window");
    let model = FakeModel::with_turns(vec![vec![
        raw_text("撞窗正文"),
        raw_context_window_exceeded(usage(200_000, 8_000)),
    ]]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    let payloads = truncation_payloads(&events);
    assert_eq!(payloads.len(), 1);
    assert_eq!(
        payloads[0]["kind"],
        serde_json::json!("context_window_exceeded"),
        "与 max_tokens 截断凭 kind 区分（成因与可调性不同）"
    );
    assert_eq!(model.captured_requests().len(), 1, "同样不重试");
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success");
    assert!(!*is_error);
}

#[tokio::test]
async fn 截断流里的工具调用不被执行() {
    let dir = tempdir("truncate-with-tool");
    // 截断帧之前已流出一条完整的工具调用：仍 MUST NOT 执行（输出不完整，
    // 工具面整体弃用）
    let model = FakeModel::with_turns(vec![vec![
        raw_text("先写文件"),
        raw_tool_call("call-t1", "read", serde_json::json!({ "path": "a.txt" })),
        raw_max_tokens(usage(100, 32_000)),
    ]]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    assert_eq!(truncation_payloads(&events).len(), 1, "截断留痕在场");
    assert_eq!(
        model.captured_requests().len(),
        1,
        "不因工具调用再发第二次请求（截断即收口）"
    );
    let tool_results = events
        .iter()
        .filter(|event| matches!(event, AgentEventKind::Message { role, .. } if role == &AgentMessageRole::Tool))
        .count();
    assert_eq!(tool_results, 0, "零工具结果事件（本轮工具面弃用）");
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error);
}

#[tokio::test]
async fn 非截断终局不发output_truncated且行为零变化() {
    let dir = tempdir("truncate-negative");
    for (label, final_event) in [
        ("自然结束", raw_final(usage(10, 20))),
        (
            "stop_sequence",
            raw_final_with_reason(FinishReason::Stop, usage(10, 20)),
        ),
        (
            "工具调用终局",
            raw_final_with_reason(FinishReason::ToolCalls, usage(10, 20)),
        ),
    ] {
        let model = FakeModel::with_turns(vec![vec![raw_text("正文"), final_event]]);
        let handle = RunHandle::default();
        let events = drive_loop(
            &model,
            &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
            &handle,
        )
        .await;
        assert!(
            truncation_payloads(&events).is_empty(),
            "{label}: 不误判为截断"
        );
        let AgentEventKind::TurnDone { subtype, .. } = turn_done_of(&events) else {
            panic!("应为 TurnDone");
        };
        assert_eq!(subtype, "success", "{label}: 收敛语义不变");
    }
}

#[tokio::test]
async fn 拒答终局以失败收敛且成因可读不重试() {
    let dir = tempdir("refusal");
    let model = FakeModel::with_turns(vec![vec![
        raw_text("我不能协助"),
        raw_final_with_reason(FinishReason::ContentFilter, usage(100, 5)),
    ]]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    assert_eq!(model.captured_requests().len(), 1, "拒答不重试");
    let notices = notices_of(&events);
    let subtypes: Vec<&str> = notices.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        subtypes,
        vec!["api_error"],
        "记因通知恒 api_error（session 横幅口径），TurnDone.subtype 区分成因"
    );
    let cause = notices[0].1["error"].as_str().expect("记因载荷携 error");
    assert!(
        cause.contains("拒答") && cause.contains("安全分类器"),
        "成因可读，实际: {cause}"
    );
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "model_refused");
    assert!(*is_error, "run 级失败（不走相位重试）");
}

#[tokio::test]
async fn 零内容拒答不被空轮分支吃掉() {
    let dir = tempdir("refusal-empty");
    // 纯拒答常回零内容：必须命中断言而非「空轮正常收敛」
    let model = FakeModel::with_turns(vec![vec![raw_final_with_reason(
        FinishReason::ContentFilter,
        usage(100, 0),
    )]]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "model_refused", "零内容拒答仍按拒答收敛");
    assert!(*is_error);
}

#[tokio::test]
async fn 未知终局fail_closed报错而非静默成功() {
    let dir = tempdir("unknown-finish");
    let model = FakeModel::with_turns(vec![vec![
        raw_text("正文"),
        raw_final_with_reason(
            FinishReason::Other("some_gateway_custom_reason".to_owned()),
            usage(10, 20),
        ),
    ]]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "unexpected_finish");
    assert!(*is_error, "白名单之外的终局一律不静默当成功");
    let cause = notices_of(&events)[0].1["error"]
        .as_str()
        .expect("记因载荷携 error");
    assert!(
        cause.contains("some_gateway_custom_reason"),
        "成因携 provider 原值，实际: {cause}"
    );
}

#[tokio::test]
async fn 未知终局带工具调用时也不执行工具() {
    let dir = tempdir("unknown-finish-tool");
    let model = FakeModel::with_turns(vec![vec![
        raw_text("先读文件"),
        raw_tool_call("call-u1", "read", serde_json::json!({ "path": "a.txt" })),
        raw_final_with_reason(FinishReason::Other("weird".to_owned()), usage(10, 20)),
    ]]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    let tool_results = events
        .iter()
        .filter(|event| matches!(event, AgentEventKind::Message { role, .. } if role == &AgentMessageRole::Tool))
        .count();
    assert_eq!(tool_results, 0, "未知终局同样弃用本轮工具面");
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "unexpected_finish");
    assert!(*is_error);
}

#[tokio::test]
async fn 终局缺席放行不误报失败() {
    let dir = tempdir("finish-none");
    // provider 不声明 finish_reason（网关常见）：按正常收敛，不误报失败
    let model = FakeModel::with_turns(vec![vec![raw_text("正文"), raw_final(usage(10, 20))]]);
    let handle = RunHandle::default();

    let events = drive_loop(
        &model,
        &loop_turn(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success");
    assert!(!*is_error);
}

#[tokio::test]
async fn 续跑间隙停止截停时返回且不投续跑请求与通知() {
    let dir = tempdir("pause-turn-stop");
    let model = FakeModel::with_turns(vec![vec![raw_text("首段"), raw_pause_turn(usage(1, 1))]]);
    let handle = RunHandle::default();
    // 通道容量 1：loop 每发一事件即阻塞，停止信号可在续跑判定前确定性置位
    // （current_thread 运行时下 recv 返回后同任务不 yield，竞态不存在）
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(1);
    let turn = web_search_turn(dir.path(), true);
    let dyn_model = model.erased();
    let loop_handle = handle.clone();
    let task = tokio::spawn(async move {
        r#loop::run(
            &dyn_model,
            &turn,
            Vec::new(),
            mpsc::unbounded_channel::<agent::SteerMessage>().1,
            sender,
            loop_handle,
        )
        .await
    });

    // 首个事件（RunStarted）到达即置位停止：loop 后续进入续跑间隙检查
    let mut events = vec![receiver.recv().await.expect("首事件在场")];
    handle.request_stop();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    let history = task.await.expect("loop 正常结束");

    assert!(
        continuation_counts(&events, "pause_turn_continued").is_empty(),
        "停止截停：不发 pause_turn_continued"
    );
    assert!(
        continuation_counts(&events, "pause_turn_capped").is_empty(),
        "停止截停：不发 pause_turn_capped"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEventKind::TurnDone { .. })),
        "停止路径不合成 TurnDone（为编排侧显式 stopped 收敛让路）"
    );
    assert!(
        model.captured_requests().len() <= 1,
        "零孤儿续跑请求，实际: {}",
        model.captured_requests().len()
    );
    assert!(history.len() <= 2, "历史无新增续跑 assistant 消息");
}

#[tokio::test]
async fn finish_reason判据精确等值_pause_turn变体一律不续跑() {
    // 非精确匹配四形态：pause_turn_x / PAUSE_TURN / Stop / None 一律不续跑；
    // 前两者属未知终局（fail-closed → unexpected_finish），后两者正常收敛
    let cases: Vec<(&str, Option<FinishReason>, &str)> = vec![
        (
            "pause_turn_x",
            Some(FinishReason::Other("pause_turn_x".to_owned())),
            "unexpected_finish",
        ),
        (
            "PAUSE_TURN",
            Some(FinishReason::Other("PAUSE_TURN".to_owned())),
            "unexpected_finish",
        ),
        ("stop", Some(FinishReason::Stop), "success"),
        ("none", None, "success"),
    ];

    for (label, reason, expected_subtype) in cases {
        let dir = tempdir("pause-turn-exact");
        let final_frame = match reason {
            Some(reason) => raw_final_with_reason(reason, usage(1, 1)),
            None => raw_final(usage(1, 1)),
        };
        let model = FakeModel::with_turns(vec![vec![raw_text("正文"), final_frame]]);
        let handle = RunHandle::default();

        let events = drive_loop(&model, &web_search_turn(dir.path(), true), &handle).await;

        assert!(
            continuation_counts(&events, "pause_turn_continued").is_empty(),
            "{label}：非精确 pause_turn 不续跑"
        );
        assert_eq!(model.captured_requests().len(), 1, "{label}：恰一次请求");
        let AgentEventKind::TurnDone { subtype, .. } = turn_done_of(&events) else {
            panic!("{label}：应为 TurnDone");
        };
        assert_eq!(subtype, expected_subtype, "{label}：终局收敛语义");
    }

    // 对照组：恰 Other("pause_turn") 唯一续跑
    let dir = tempdir("pause-turn-exact-hit");
    let model = FakeModel::with_turns(vec![
        vec![raw_text("正文"), raw_pause_turn(usage(1, 1))],
        vec![raw_text("收尾"), raw_final(usage(1, 1))],
    ]);
    let handle = RunHandle::default();
    let events = drive_loop(&model, &web_search_turn(dir.path(), true), &handle).await;
    assert_eq!(
        continuation_counts(&events, "pause_turn_continued"),
        vec![1],
        "恰 pause_turn 唯一触发续跑"
    );
}

#[tokio::test]
async fn 计数轴隔离_续跑不增轮数且run_started恰一条() {
    for continuations in [1_usize, 5] {
        let dir = tempdir("pause-turn-axis");
        let mut turns: Vec<Vec<MockStreamEvent>> = (0..continuations)
            .map(|index| {
                vec![
                    raw_text(&format!("段 {index}")),
                    raw_pause_turn(usage(1, 1)),
                ]
            })
            .collect();
        turns.push(vec![raw_text("收尾"), raw_final(usage(1, 1))]);
        let model = FakeModel::with_turns(turns);
        let handle = RunHandle::default();

        let events = drive_loop(&model, &web_search_turn(dir.path(), true), &handle).await;

        let started = events
            .iter()
            .filter(|event| matches!(event, AgentEventKind::RunStarted { .. }))
            .count();
        assert_eq!(started, 1, "{continuations} 次续跑：RunStarted 恰一条");
        let AgentEventKind::TurnDone {
            num_turns, subtype, ..
        } = turn_done_of(&events)
        else {
            panic!("应为 TurnDone");
        };
        assert_eq!(
            *num_turns,
            Some(1),
            "{continuations} 次续跑不增轮数（属同轮）"
        );
        assert_eq!(subtype, "success");
        assert_eq!(
            continuation_counts(&events, "pause_turn_continued").len(),
            continuations,
            "续跑计数逐次递增"
        );
        assert_eq!(
            model.captured_requests().len(),
            continuations + 1,
            "续跑次数 + 收口请求"
        );
    }
}

// ---------------------------------------------------------------------------
// archi-graph-doc-agent：执行臂三分派（`LoopTurn.archi` 上下文路由）+ 成员校验
// 矩阵外拒绝 + 两 archi 名在守卫链后段零拦截
//
// 装置：真实 tempdir 模型（`.dev-team/architecture/models/*.toml`）+ 真实
// `ArchiContext`（读面即被测语义，执行体不 mock）；loop 直驱与既有 explore
// 注入面用例同口径。
// ---------------------------------------------------------------------------

use crate::sdk::archi_tool::ArchiContext;
use crate::sdk::mount::{ARCHI_DETAIL_TOOL, ARCHI_SEARCH_TOOL};

/// 健康模型（`App` / `App.Auth` 两元素，`App.Auth` 带 summary）。
const ARCHI_CORE: &str = concat!(
    "# 核心包\n",
    "[element.\"App\"]\n",
    "kind = \"package\"\n",
    "\n",
    "[element.\"App.Auth\"]\n",
    "kind = \"composite\"\n",
    "summary = \"认证域\"\n",
);

/// 落模型声明：把夹具源**按元素拆分**为每元素一份
/// `<archi_models_dir>/<FQN 段链去叶段>/<叶段>.toml`（关系归其 `from` 元素的文件）。
fn archi_write_model(root: &Path, _name: &str, content: &str) {
    for (fqn, body) in split_model_source(content) {
        let segments: Vec<&str> = fqn.split('.').collect();
        let leaf = segments.last().copied().unwrap_or(fqn.as_str());
        let mut path = foundation::layout::archi_models_dir(root);
        for segment in &segments[..segments.len().saturating_sub(1)] {
            path = path.join(segment);
        }
        std::fs::create_dir_all(&path).expect("创建模型分段目录失败");
        std::fs::write(path.join(format!("{leaf}.toml")), body).expect("写模型文件失败");
    }
}

/// 把一份（可能多元素、含 `[[relation]]`）的模型源拆成 `(FQN, 该元素文件全文)` 清单。
fn split_model_source(content: &str) -> Vec<(String, String)> {
    let mut elements: Vec<(String, String)> = Vec::new();
    let mut relations: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;
    let mut current_relation: Option<(String, String)> = None;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("[element.") {
            let Some(fqn) = rest
                .trim_start_matches('"')
                .split('"')
                .next()
                .map(str::to_owned)
            else {
                continue;
            };
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            let body = format!("[element.\"{fqn}\"]\n");
            current = Some((fqn, body));
            continue;
        }
        if trimmed == "[[relation]]" {
            if let Some(done) = current.take() {
                elements.push(done);
            }
            if let Some(done) = current_relation.take() {
                relations.push(done);
            }
            current_relation = Some((String::new(), String::from("[[relation]]\n")));
            continue;
        }
        if let Some((_, body)) = current.as_mut() {
            body.push_str(line);
            body.push('\n');
        } else if let Some((from, body)) = current_relation.as_mut() {
            if let Some(rest) = trimmed.strip_prefix("from = ") {
                from.push_str(rest.trim_matches('"'));
            }
            body.push_str(line);
            body.push('\n');
        }
    }
    if let Some(done) = current.take() {
        elements.push(done);
    }
    if let Some(done) = current_relation.take() {
        relations.push(done);
    }
    for (from, body) in relations {
        if let Some((_, element_body)) = elements.iter_mut().find(|(fqn, _)| *fqn == from) {
            element_body.push('\n');
            element_body.push_str(&body);
        }
    }
    elements
}

/// 健康合成根（模型在盘；archi 执行体真实读盘）。
fn archi_fixture(tag: &str) -> tempfile::TempDir {
    let dir = tempdir(tag);
    archi_write_model(dir.path(), "01-core.toml", ARCHI_CORE);
    dir
}

/// archi 来源注入底座（两工具名按位；七工具名底座不变）。
fn archi_injections(module: bool, search: bool) -> agent::SessionInjections {
    let mut names: Vec<String> = TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect();
    if module {
        names.push(ARCHI_DETAIL_TOOL.to_owned());
    }
    if search {
        names.push(ARCHI_SEARCH_TOOL.to_owned());
    }
    agent::SessionInjections {
        preamble: None,
        tools: Some(names),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    }
}

#[tokio::test]
async fn archi分派两工具到执行体且结果非错误() {
    struct Case {
        tool: &'static str,
        key: &'static str,
        input: serde_json::Value,
    }
    let cases = [
        Case {
            tool: ARCHI_DETAIL_TOOL,
            key: "element",
            input: serde_json::json!({ "element": "App.Auth" }),
        },
        Case {
            tool: ARCHI_SEARCH_TOOL,
            key: "elements",
            input: serde_json::json!({ "query": "auth" }),
        },
    ];
    for Case { tool, key, input } in cases {
        let dir = archi_fixture(&format!("archi-dispatch-{tool}"));
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call("tu_archi", tool, input)],
            vec![raw_text("已看模型")],
        ]);
        let turn = LoopTurn {
            injections: archi_injections(true, true),
            archi: Some(ArchiContext::new(dir.path().to_path_buf())),
            ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
        };

        let events = drive_loop_turn(&model, turn).await;

        assert!(
            notices_of(&events).is_empty(),
            "{tool}: 分派路径零拒绝记因（成员校验 / policy / sandbox / protect 全放行）"
        );
        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "{tool}: 恰一条工具结果");
        assert_eq!(results[0].0, "tu_archi", "{tool}: 与 tool_use 同 id 成对");
        assert!(!results[0].2, "{tool}: 执行体承接 → 非 is_error");
        let payload: serde_json::Value = serde_json::from_str(results[0].1)
            .unwrap_or_else(|error| panic!("{tool}: 结果为 dto 投影 JSON 串: {error}"));
        assert!(
            payload.get(key).is_some(),
            "{tool}: 结果含 dto 字段 {key}，实际: {payload}"
        );
        if tool == ARCHI_DETAIL_TOOL {
            // AC-1 / AC-10：声明位置单点（`modelFile` repo 相对 + `modelLine` 行号）
            assert!(
                payload["element"]["modelFile"].as_str().is_some_and(
                    |file| file.ends_with(".dev-team/architecture/models/App/Auth.toml")
                ),
                "{tool}: modelFile 指向声明文件，实际: {payload}"
            );
            assert_eq!(
                payload["element"]["modelLine"],
                serde_json::json!(1),
                "{tool}: modelLine 指向 `[element.\"App.Auth\"]` 表头行"
            );
        }

        // run 不中断：执行成功后续轮照常
        assert_eq!(sealed_messages(&events).len(), 2, "{tool}: 续轮不中断");
        let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
            panic!("应为 TurnDone");
        };
        assert!(!*is_error, "{tool}: 正常收敛");
    }
}

#[tokio::test]
async fn archi执行臂结果只取自铸造根且换根即换内容() {
    const ROOT_A: &str = concat!("# 根 A\n", "[element.\"Alpha\"]\n", "kind = \"package\"\n",);
    const ROOT_B: &str = concat!("# 根 B\n", "[element.\"Beta\"]\n", "kind = \"package\"\n",);
    for (module, search) in [(true, true), (true, false)] {
        for (tag, model, expected) in [
            ("archi-root-a", ROOT_A, "Alpha"),
            ("archi-root-b", ROOT_B, "Beta"),
        ] {
            let dir = tempdir(tag);
            archi_write_model(dir.path(), "01-model.toml", model);
            let scripted = FakeModel::with_turns(vec![
                vec![raw_tool_call(
                    "tu_root",
                    ARCHI_DETAIL_TOOL,
                    serde_json::json!({ "element": expected }),
                )],
                vec![raw_text("已看该根模型")],
            ]);
            let turn = LoopTurn {
                injections: archi_injections(module, search),
                archi: Some(ArchiContext::new(dir.path().to_path_buf())),
                ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
            };

            let events = drive_loop_turn(&scripted, turn).await;

            let results = tool_results_of(&events);
            assert_eq!(
                results.len(),
                1,
                "{{module: {module}, search: {search}}} {tag}: 恰一条工具结果"
            );
            assert!(!results[0].2, "{tag}: 上下文在场 → 非 is_error");
            let payload: serde_json::Value = serde_json::from_str(results[0].1)
                .unwrap_or_else(|error| panic!("{tag}: 结果为 dto 投影 JSON 串: {error}"));
            // 元素定位只在该 root 的模型里成立（另一 root 无此元素 → 解析即 Err），
            // `modelFile` / `modelLine` 指向该 root 下模型文件的声明行
            assert_eq!(
                payload["element"]["fqn"],
                serde_json::json!(expected),
                "{tag}: 命中元素的 fqn 只来自铸造根（换 root 即换内容）"
            );
            assert!(
                payload["element"]["modelFile"]
                    .as_str()
                    .is_some_and(|file| file
                        .ends_with(&format!(".dev-team/architecture/models/{expected}.toml"))),
                "{tag}: modelFile 指向铸造根下的模型文件，实际: {payload}"
            );
            assert_eq!(
                payload["element"]["modelLine"],
                serde_json::json!(1),
                "{tag}: modelLine 指向铸造根模型文件的表头行"
            );
        }
    }
}

#[tokio::test]
async fn archi上下文缺席以is_error回灌且run不中断() {
    for tool in [ARCHI_DETAIL_TOOL, ARCHI_SEARCH_TOOL] {
        let dir = tempdir(&format!("archi-no-ctx-{tool}"));
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call(
                "tu_noctx",
                tool,
                serde_json::json!({ "element": "App.Auth", "query": "auth" }),
            )],
            vec![raw_text("已按缺席继续")],
        ]);
        let turn = LoopTurn {
            injections: archi_injections(true, true),
            archi: None,
            ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
        };

        let events = drive_loop_turn(&model, turn).await;

        assert!(
            notices_of(&events).is_empty(),
            "{tool}: 上下文缺席不走拒绝形态（非成员校验 / policy 拒绝）"
        );
        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "{tool}: 恰一条工具结果");
        assert_eq!(results[0].0, "tu_noctx", "{tool}: 同 id 回灌");
        assert!(results[0].2, "{tool}: 缺席以 is_error 回灌");
        assert_eq!(
            results[0].1, "专用工具执行上下文未装配",
            "{tool}: 记因即恢复指引（与 explore 专用工具同文案）"
        );

        // run 不中断
        assert_eq!(
            sealed_messages(&events).len(),
            2,
            "{tool}: 缺席回灌后续轮不中断"
        );
        let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
            panic!("应为 TurnDone");
        };
        assert!(!*is_error, "{tool}: 正常收敛");
    }
}

#[tokio::test]
async fn 矩阵外相位调用archi工具被成员校验拒绝且零执行() {
    for tool in [ARCHI_DETAIL_TOOL, ARCHI_SEARCH_TOOL] {
        let dir = archi_fixture(&format!("archi-unavailable-{tool}"));
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call(
                "tu_ghost",
                tool,
                serde_json::json!({ "element": "App.Auth", "query": "auth" }),
            )],
            vec![raw_text("已按拒绝继续")],
        ]);
        // 矩阵外相位：注入缺省（零 archi 工具）；上下文在场——若执行体被触达，
        // 结果必为 dto JSON，故「内容 == 成员校验记因」即零调用的行为证据
        let turn = LoopTurn {
            injections: agent::SessionInjections::default(),
            archi: Some(ArchiContext::new(dir.path().to_path_buf())),
            ..loop_turn(dir.path(), AgentPermissionMode::Default)
        };

        let events = drive_loop_turn(&model, turn).await;

        let notices = notices_of(&events);
        assert_eq!(notices.len(), 1, "{tool}: 恰一次拒绝记因");
        assert_eq!(
            notices[0].0, "tool_unavailable",
            "{tool}: 成员校验先于 policy（Default 档亦不落 permission_denied）"
        );
        let payload = serde_json::to_value(notices[0].1).expect("payload 序列化");
        assert_eq!(payload["tool"], serde_json::json!(tool));
        assert!(
            payload["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("下发面")),
            "{tool}: 记因注明不在本轮下发面，实际: {payload}"
        );

        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "{tool}: 恰一条工具结果");
        assert_eq!(results[0].0, "tu_ghost", "{tool}: 同 id 回灌");
        assert!(results[0].2, "{tool}: 拒绝结果 is_error");
        assert_eq!(
            results[0].1,
            format!("工具不在本轮下发面: {tool}"),
            "{tool}: 内容即成员校验记因（执行体零调用——否则为 dto JSON）"
        );
        assert!(
            serde_json::from_str::<serde_json::Value>(results[0].1).is_err(),
            "{tool}: 结果非 JSON（执行体未被触达）"
        );

        // run 不中断：拒绝后续轮照常收敛
        assert_eq!(
            sealed_messages(&events).len(),
            2,
            "{tool}: 拒绝后续轮不中断"
        );
        let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
            panic!("应为 TurnDone");
        };
        assert!(!*is_error, "{tool}: 正常收敛");
    }
}

/// 守卫链后段零拦截（回归，表驱动两工具名）：两 archi 名在 sandbox 段原样通过
/// （`input_path` 恒 `None`——入参夹带 `path` 字段亦不改写 / 不校验）、protect
/// 分派表 `_ => None` 零拦截（无路径入参即零沙箱面）→ 无
/// `sandbox_denied` / `permission_denied`，执行体承接。
#[tokio::test]
async fn archi两工具在守卫链后段零拦截() {
    struct Case {
        tool: &'static str,
        input: serde_json::Value,
    }
    let cases = [
        Case {
            tool: ARCHI_DETAIL_TOOL,
            input: serde_json::json!({ "element": "App.Auth" }),
        },
        Case {
            tool: ARCHI_SEARCH_TOOL,
            input: serde_json::json!({ "query": "auth" }),
        },
    ];
    for Case { tool, input } in cases {
        let dir = archi_fixture(&format!("archi-guard-{tool}"));
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call("tu_guard", tool, input)],
            vec![raw_text("已取模型")],
        ]);
        // Default 档：policy 只读面放行两 archi 名（三档决策表由 policy_test 断言）
        let turn = LoopTurn {
            injections: archi_injections(true, true),
            archi: Some(ArchiContext::new(dir.path().to_path_buf())),
            ..loop_turn(dir.path(), AgentPermissionMode::Default)
        };

        let events = drive_loop_turn(&model, turn).await;

        let subtypes: Vec<&str> = notices_of(&events).iter().map(|(s, _)| *s).collect();
        assert!(
            !subtypes.contains(&"sandbox_denied"),
            "{tool}: 无 sandbox 拒绝（input_path 恒 None，路径字段不入沙箱）"
        );
        assert!(
            !subtypes.contains(&"permission_denied"),
            "{tool}: 无 protect / policy 拒绝（读面零拦截）"
        );
        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "{tool}: 恰一条工具结果");
        assert!(!results[0].2, "{tool}: 执行体承接（未被守卫链截断）");
        assert!(
            serde_json::from_str::<serde_json::Value>(results[0].1).is_ok(),
            "{tool}: 内容为 dto 投影 JSON，实际: {}",
            results[0].1
        );
        turn_done_of(&events);
    }
}

/// `LoopTurn` 两专用上下文并列（边界）：同一轮内 `archi` 在场、`explore_note`
/// 缺席 → archi 工具走执行体、explore 专用工具落成员校验拒绝（矩阵外）——
/// 两字段互不串道，新增字段不改既有 `explore_note` 臂语义。
#[tokio::test]
async fn archi与explore专用上下文并列不串道() {
    let dir = archi_fixture("archi-with-explore-note");
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_archi",
                ARCHI_DETAIL_TOOL,
                serde_json::json!({ "element": "App.Auth" }),
            ),
            raw_tool_call(
                "tu_note",
                EXPLORE_NOTE_TOOL,
                serde_json::json!({ "name": "any-name", "content": "x" }),
            ),
        ],
        vec![raw_text("已分别处置")],
    ]);
    let turn = LoopTurn {
        injections: archi_injections(true, true),
        archi: Some(ArchiContext::new(dir.path().to_path_buf())),
        explore_note: None,
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    let results = tool_results_of(&events);
    assert_eq!(results.len(), 2, "两工具各得一条结果");
    let archi = results
        .iter()
        .find(|(id, _, _)| *id == "tu_archi")
        .expect("archi 结果在场");
    assert!(!archi.2, "archi 臂走执行体（上下文在场）");
    assert!(
        serde_json::from_str::<serde_json::Value>(archi.1).is_ok(),
        "archi 结果为 dto JSON"
    );
    let note = results
        .iter()
        .find(|(id, _, _)| *id == "tu_note")
        .expect("explore 笔记结果在场");
    assert!(note.2, "explore 工具不在 Archi 下发面 → is_error");
    assert_eq!(
        note.1,
        format!("工具不在本轮下发面: {EXPLORE_NOTE_TOOL}"),
        "既有 explore 臂语义零改动（矩阵外拒绝形态）"
    );
    assert_eq!(sealed_messages(&events).len(), 2, "分派 / 拒绝后照常续轮");
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error);
}

/// 运行态：`preamble = Some(K)` + root 有 `AGENT.md` → 首轮请求恰一条 System，
/// 内容逐字等于 `K`（文件内容不进入 System：loop 零文件读取，合成本在装配层）。
#[tokio::test]
async fn run系统消息双在场仍恰一条system且取注入位原文() {
    let dir = tempdir("system-single-source");
    write_file(&dir.path().join("AGENT.md"), "文件约定 🎉");
    let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
    let turn = loop_turn_with_preamble(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        Some("架构知识段"),
    );

    let events = drive_loop_turn(&model, turn).await;

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 1, "单轮一次请求");
    let systems = requests[0]
        .chat_history
        .iter()
        .filter(|message| matches!(message, Message::System { .. }))
        .count();
    assert_eq!(systems, 1, "恰一条 System 消息");
    assert_eq!(
        requests[0].system_instructions(),
        Some("架构知识段"),
        "System = 注入位原文（磁盘 AGENT.md 不参与合成）"
    );
    let on_disk = agent_md_preamble(dir.path(), "文件约定 🎉");
    assert!(
        !requests[0]
            .system_instructions()
            .is_some_and(|text| text.contains(&on_disk)),
        "磁盘注入体不出现在请求内"
    );
    turn_done_of(&events);
}

/// 运行态：`preamble = Some(K)` + root 无 `AGENT.md` → 恰一条 System = `K`
/// （单侧在场与双在场同值：文件不参与）。
#[tokio::test]
async fn run系统消息仅注入位在场恰一条system() {
    let dir = tempdir("system-single-source-only");
    let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
    let turn = loop_turn_with_preamble(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        Some("架构知识段"),
    );

    let events = drive_loop_turn(&model, turn).await;

    let requests = model.captured_requests();
    let systems = requests[0]
        .chat_history
        .iter()
        .filter(|message| matches!(message, Message::System { .. }))
        .count();
    assert_eq!(systems, 1, "恰一条 System");
    assert_eq!(
        requests[0].system_instructions(),
        Some("架构知识段"),
        "即注入位原文（不追加分隔 / 空行）"
    );
    turn_done_of(&events);
}

/// 正向（AC-3）：两轮假流 + 首轮流后改写 `AGENT.md` → 两次请求的 System 逐字
/// 相同（冻结），文件改动不渗入。
#[tokio::test]
async fn run系统消息两轮逐字相等_轮间改写文件不生效() {
    let dir = tempdir("system-frozen-two-turns");
    let agent_md = dir.path().join("AGENT.md");
    write_file(&agent_md, "第一版约定");
    write_file(&dir.path().join("README.md"), "占位内容");
    let fake = FakeModel::with_turns(vec![
        vec![
            raw_tool_call("tu_sys", "read", serde_json::json!({ "path": "README.md" })),
            raw_final(usage(3, 3)),
        ],
        vec![raw_text("完成"), raw_final(usage(4, 4))],
    ]);
    fake.rewrite_file_on_first_stream(agent_md, "第二版约定 🚀");
    let turn = loop_turn_with_preamble(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        Some("架构知识段"),
    );

    let events = drive_loop_turn(&fake, turn).await;

    let requests = fake.captured_requests();
    assert_eq!(requests.len(), 2, "两轮请求（工具续轮）");
    assert_eq!(
        requests[0].system_instructions(),
        Some("架构知识段"),
        "首轮：注入位原文"
    );
    assert_eq!(
        requests[1].system_instructions(),
        requests[0].system_instructions(),
        "次轮：System 与首轮逐字相同（快照冻结，MUST NOT 重读盘）"
    );
    assert_eq!(sealed_messages(&events).len(), 2, "续轮不中断");
    turn_done_of(&events);
}

// ---------------------------------------------------------------------------
// archi 会话面（`source = "archi"` 注入：七工具全量 + 两 archi 工具双开）：下发面
// / 档位 / 直改主仓写盘 / 写坏不 panic 且可自修
//
// 装置沿既有 archi 章节：真实 tempdir 模型 + 真实 `ArchiContext`（读面即被测语
// 义），`tools::definitions` / `policy` / `protect` 全真实组合不 mock。
// ---------------------------------------------------------------------------

/// archi 会话面的注入底座（`source = "archi"` 臂的逐字段形态：七工具名 +
/// 两 archi 名 + 知识 preamble）。
fn archi_session_injections(knowledge: Option<&str>) -> agent::SessionInjections {
    let mut names: Vec<String> = TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect();
    names.push(ARCHI_DETAIL_TOOL.to_owned());
    names.push(ARCHI_SEARCH_TOOL.to_owned());
    agent::SessionInjections {
        preamble: knowledge.map(str::to_owned),
        tools: Some(names),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    }
}

/// 正向（AC-6）：archi 面 `RunStarted.tools` = `TOOL_NAMES` 七名（含 write /
/// edit / bash，保序）+ 两 archi 工具，且与实际 `request.tools` 逐名一致。
#[tokio::test]
async fn archi面runstarted_tools报七工具加archi两工具() {
    let dir = archi_fixture("archi-face-tools");
    let model = FakeModel::with_turns(vec![vec![raw_text("完成"), raw_final(usage(1, 1))]]);
    let turn = LoopTurn {
        injections: archi_session_injections(Some("架构知识")),
        archi: Some(ArchiContext::new(dir.path().to_path_buf())),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    let mut expected: Vec<String> = TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect();
    expected.push(ARCHI_DETAIL_TOOL.to_owned());
    expected.push(ARCHI_SEARCH_TOOL.to_owned());
    assert_eq!(
        run_started_tools(&events),
        expected,
        "archi 面下发面 = 七通用工具保序 + archi_detail + archi_search"
    );

    let requests = model.captured_requests();
    let dispatched: Vec<String> = requests[0]
        .tools
        .iter()
        .map(|definition| definition.name.clone())
        .collect();
    assert_eq!(
        dispatched,
        run_started_tools(&events),
        "request.tools 与 RunStarted.tools 同源（definitions 派生）"
    );
    assert!(
        dispatched.iter().any(|name| name == "write"),
        "archi 面保留写面（write 在全量七工具内）: {dispatched:?}"
    );
    turn_done_of(&events);
}

/// 回归（AC-6）：`default` 档下两 archi 工具放行、写面被 policy 拒；`acceptEdits` /
/// `bypassPermissions` 档写面放行（三档决策表归既有 `policy_test`，本节只锁
/// 「archi 面下同一判据」）。
#[tokio::test]
async fn archi面档位两工具放行写面按档判() {
    let dir = archi_fixture("archi-face-default");
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_read",
                ARCHI_DETAIL_TOOL,
                serde_json::json!({ "element": "App.Auth" }),
            ),
            raw_tool_call(
                "tu_write",
                "write",
                serde_json::json!({
                    "path": ".dev-team/architecture/models/99-denied.toml",
                    "content": "[element.\"Denied\"]\nkind = \"module\"\n",
                }),
            ),
            raw_final(usage(3, 3)),
        ],
        vec![raw_text("已按档位继续")],
    ]);
    let turn = LoopTurn {
        injections: archi_session_injections(None),
        archi: Some(ArchiContext::new(dir.path().to_path_buf())),
        ..loop_turn(dir.path(), AgentPermissionMode::Default)
    };

    let events = drive_loop_turn(&model, turn).await;

    let notices: Vec<&str> = notices_of(&events).iter().map(|(name, _)| *name).collect();
    assert_eq!(
        notices,
        vec!["permission_denied"],
        "default 档：唯写面被拒（两 archi 工具零记因 = 放行）"
    );
    let results = tool_results_of(&events);
    let archi_result = results
        .iter()
        .find(|(id, _, _)| *id == "tu_read")
        .expect("archi 工具结果在场");
    assert!(!archi_result.2, "default 档 archi 工具放行（执行体承接）");
    let write_result = results
        .iter()
        .find(|(id, _, _)| *id == "tu_write")
        .expect("写面结果在场");
    assert!(write_result.2, "default 档写面被拒（is_error 回灌）");
    assert!(
        !dir.path()
            .join(".dev-team/architecture/models/99-denied.toml")
            .exists(),
        "被拒写面零落盘"
    );

    for mode in [
        AgentPermissionMode::AcceptEdits,
        AgentPermissionMode::BypassPermissions,
    ] {
        let dir = archi_fixture(&format!("archi-face-write-{mode:?}"));
        let model = FakeModel::with_turns(vec![
            vec![
                raw_tool_call(
                    "tu_write",
                    "write",
                    serde_json::json!({
                        "path": ".dev-team/architecture/models/98-allowed.toml",
                        "content": "[element.\"Allowed\"]\nkind = \"module\"\n",
                    }),
                ),
                raw_final(usage(2, 2)),
            ],
            vec![raw_text("写完")],
        ]);
        let turn = LoopTurn {
            injections: archi_session_injections(None),
            archi: Some(ArchiContext::new(dir.path().to_path_buf())),
            ..loop_turn(dir.path(), mode)
        };

        let events = drive_loop_turn(&model, turn).await;

        assert!(
            notices_of(&events).is_empty(),
            "{mode:?} 档：写面无拒绝记因，实际: {:?}",
            notices_of(&events)
        );
        let results = tool_results_of(&events);
        assert!(!results[0].2, "{mode:?} 档：写面放行（is_error = false）");
        assert!(
            dir.path()
                .join(".dev-team/architecture/models/98-allowed.toml")
                .exists(),
            "{mode:?} 档：文件落盘"
        );
    }
}

#[tokio::test]
async fn archi面write新建与edit改summary行落盘且保护零拦截() {
    let dir = archi_fixture("archi-face-write-path");
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_new",
                "write",
                serde_json::json!({
                    "path": ".dev-team/architecture/models/App/Auth/Token.toml",
                    "content": "[element.\"App.Auth.Token\"]\nkind = \"module\"\n",
                }),
            ),
            raw_tool_call(
                "tu_edit",
                "edit",
                serde_json::json!({
                    "path": ".dev-team/architecture/models/App/Auth.toml",
                    "old_string": "summary = \"认证域\"",
                    "new_string": "summary = \"新认证域\"",
                }),
            ),
            raw_tool_call(
                "tu_check",
                ARCHI_DETAIL_TOOL,
                serde_json::json!({ "element": "App.Auth" }),
            ),
            raw_final(usage(4, 4)),
        ],
        vec![raw_text("已改模型")],
    ]);
    let turn = LoopTurn {
        injections: archi_session_injections(None),
        archi: Some(ArchiContext::new(dir.path().to_path_buf())),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    assert!(
        notices_of(&events).is_empty(),
        "直改主仓径路零拦截记因（<archi_dir>/models/** 不在内置锁面），实际: {:?}",
        notices_of(&events)
    );
    let results = tool_results_of(&events);
    assert_eq!(results.len(), 3, "三工具各一条结果");
    for (id, _, is_error) in &results {
        assert!(!*is_error, "{id}: 写面 / 读面均 is_error = false");
    }
    let created = dir
        .path()
        .join(".dev-team/architecture/models/App/Auth/Token.toml");
    assert!(created.exists(), "write 新建文件落盘");
    let edited = std::fs::read_to_string(
        dir.path()
            .join(".dev-team/architecture/models/App/Auth.toml"),
    )
    .expect("读既有模型文件");
    assert!(
        edited.contains("summary = \"新认证域\"") && !edited.contains("summary = \"认证域\""),
        "edit 改既有 summary 行成功，实际文件:\n{edited}"
    );
    let check = results
        .iter()
        .find(|(id, _, _)| *id == "tu_check")
        .expect("archi_detail 结果在场");
    let payload: serde_json::Value = serde_json::from_str(check.1)
        .unwrap_or_else(|error| panic!("读面结果应为 dto JSON: {error}"));
    assert_eq!(
        payload["element"]["summary"],
        serde_json::json!("新认证域"),
        "读面读到改动后的摘要"
    );
    turn_done_of(&events);
}

#[tokio::test]
async fn archi面写坏模型读面is_error带file_line且run不中断() {
    let dir = archi_fixture("archi-face-broken");
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_bad",
                "write",
                serde_json::json!({
                    "path": ".dev-team/architecture/models/02-bad.toml",
                    "content": "[element.\"Broken\"\nkind = \"module\"\n",
                }),
            ),
            raw_tool_call(
                "tu_diag",
                ARCHI_DETAIL_TOOL,
                serde_json::json!({ "element": "Broken" }),
            ),
            raw_final(usage(3, 3)),
        ],
        vec![raw_text("已按诊断修复指引继续")],
    ]);
    let turn = LoopTurn {
        injections: archi_session_injections(None),
        archi: Some(ArchiContext::new(dir.path().to_path_buf())),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    let results = tool_results_of(&events);
    assert_eq!(results.len(), 2, "写 / 读各一条结果");
    let written = results
        .iter()
        .find(|(id, _, _)| *id == "tu_bad")
        .expect("写结果在场");
    assert!(!written.2, "写入本身零 Err（无新增写前校验插口）");
    assert!(
        dir.path()
            .join(".dev-team/architecture/models/02-bad.toml")
            .exists(),
        "坏模型照常落盘（写入面不校验）"
    );

    let diagnostic = results
        .iter()
        .find(|(id, _, _)| *id == "tu_diag")
        .expect("读面结果在场");
    assert!(diagnostic.2, "坏模型读面以 is_error 回灌（不 panic）");
    assert!(
        diagnostic.1.contains("02-bad.toml"),
        "诊断文案含文件名，实际: {}",
        diagnostic.1
    );
    assert!(
        diagnostic
            .1
            .lines()
            .any(|line| line.contains("02-bad.toml:")),
        "诊断文案含 file:line 结构化位置，实际: {}",
        diagnostic.1
    );

    assert_eq!(sealed_messages(&events).len(), 2, "写坏后续轮不中断");
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error, "坏模型不炸 run（正常收敛）");
}

// ---------------------------------------------------------------------------
// `finish_step` 收口（agent-finalize-tool AC-5）：收口三纪律 + 校验 Err 回灌 +
// 成员校验先于收口 + tier 门放行 + 截断终局零 notice
// ---------------------------------------------------------------------------

/// 两行静态清单 prompt（收口用例的合成语料）。
fn finish_prompt() -> String {
    "## Check List\n\n| ID | 检查项 | 判断依据 |\n|---|---|---|\n\
     | C1 | 变更代码中无安全漏洞 | 检查注入面 |\n\
     | C2 | 变更代码有对应测试 | 检查测试文件 |\n"
        .to_owned()
}

/// 合法收口参数（覆盖合成清单全 ID；`title` 与第二列原文逐字一致）。
fn finish_args() -> serde_json::Value {
    serde_json::json!({
        "report": "评估报告正文",
        "items": [
            {
                "id": "C1",
                "title": "变更代码中无安全漏洞",
                "pass": true,
                "evidence": "src/a.rs:10"
            },
            {
                "id": "C2",
                "title": "变更代码有对应测试",
                "pass": true,
                "evidence": "tests/a.rs:3"
            }
        ]
    })
}

/// 携 `finish` 档位 + 合成 prompt 的轮参数。
fn loop_turn_with_finish(
    cwd: &Path,
    mode: AgentPermissionMode,
    spec: agent::FinishSpec,
) -> LoopTurn {
    LoopTurn {
        question: finish_prompt(),
        injections: crate::sdk::mount::injected_finish(&[], Some(spec)),
        ..loop_turn(cwd, mode)
    }
}

/// 摘密封 tool role 的 ToolResult 三元组（id / content / is_error）。
fn sealed_tool_results(events: &[AgentEventKind]) -> Vec<(String, String, bool)> {
    events
        .iter()
        .filter_map(|event| match event {
            AgentEventKind::Message { role, blocks, .. } if *role == AgentMessageRole::Tool => {
                Some(
                    blocks
                        .iter()
                        .filter_map(|block| match block {
                            agent::AgentBlock::ToolResult {
                                id,
                                content,
                                is_error,
                            } => Some((id.clone(), content.clone(), *is_error)),
                            _ => None,
                        })
                        .collect::<Vec<_>>(),
                )
            }
            _ => None,
        })
        .flatten()
        .collect()
}

/// 收口成功零额外请求（AC-5 ③ / AC-4）：合法 `finish_step` 调用 → `SystemNotice{
/// finish_step}` 恰一条且载荷可反序列化；`TurnDone{is_error:false}`；请求数恒 1；
/// `RunStarted.tools` 含 `finish_step` 且**其余名单逐名有序等于**
/// `mount::definitions` 的产出（上报面自同一挂载清单派生，零第二份名单）——
/// 两种注入底座各一例：`tools: None`（内建七件）与 `tools: Some([])`（显式空面）。
#[tokio::test]
async fn finish_step收口成功零额外请求() {
    let bases: [(&str, Option<Vec<String>>); 2] = [
        ("finish-success-builtin", None),
        ("finish-success-empty", Some(Vec::new())),
    ];
    for (tag, tools) in bases {
        let dir = tempdir(tag);
        let model = FakeModel::with_turns(vec![vec![raw_tool_call(
            "tu_finish",
            "finish_step",
            finish_args(),
        )]]);
        let turn = LoopTurn {
            question: finish_prompt(),
            injections: agent::SessionInjections {
                preamble: None,
                tools: tools.clone(),
                finish: Some(agent::FinishSpec::EvaluatorChecklist),
                ask: None,
                protect: None,
                before_done: None,
            },
            ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
        };
        let (events, _history) =
            drive_loop_collecting_history(&model, &turn, &RunHandle::default()).await;

        let finish_notices: Vec<&serde_json::Value> = notices_of(&events)
            .into_iter()
            .filter(|(subtype, _)| *subtype == "finish_step")
            .map(|(_, payload)| payload)
            .collect();
        assert_eq!(finish_notices.len(), 1, "{tag}: finish_step notice 恰一条");
        let payload: orchestration::finish::FinishPayload =
            serde_json::from_value(finish_notices[0].clone())
                .expect("载荷可反序列化为 FinishPayload");
        let orchestration::finish::FinishPayload::Evaluator(checklist) = payload else {
            panic!("{tag}: evaluator 形态载荷")
        };
        assert_eq!(
            checklist.verdict.as_str(),
            "pass",
            "{tag}: 全 pass 推导 pass"
        );

        let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
            panic!("{tag}: 末事件为 TurnDone");
        };
        assert!(!is_error, "{tag}: 收口走成功链 TurnDone{{is_error:false}}");
        assert_eq!(
            model.captured_requests().len(),
            1,
            "{tag}: 收口后零额外请求（turn_index 未递增）"
        );

        // `RunStarted.tools` 自同一 mount 名单派生：含 `finish_step`（末尾追加），
        // 其余逐名有序等于 `mount::definitions` 产出
        let dispatched = run_started_tools(&events);
        assert!(
            dispatched.iter().any(|name| name == "finish_step"),
            "{tag}: RunStarted.tools 含收口工具: {dispatched:?}"
        );
        assert_eq!(
            dispatched.last().map(String::as_str),
            Some("finish_step"),
            "{tag}: 收口工具追加在末尾（其余名单序不变）"
        );
        let expected_names: Vec<String> =
            crate::sdk::mount::definitions(&turn.injections, &turn.question)
                .expect("合法注入面")
                .into_iter()
                .map(|mount| mount.definition.name)
                .collect();
        assert_eq!(
            dispatched, expected_names,
            "{tag}: RunStarted.tools 逐名有序等于 mount::definitions 产出"
        );
        if tools.is_none() {
            assert_eq!(
                dispatched[..dispatched.len() - 1].to_vec(),
                TOOL_NAMES.to_vec(),
                "{tag}: 收口之外的名单即内建七件（`tools: None` 的语义载体）"
            );
        } else {
            assert_eq!(
                dispatched.len(),
                1,
                "{tag}: 显式空清单底座下收口工具是唯一一项"
            );
        }
    }
}

/// 同批假结果 `is_error: false` 且真经 `sender`（AC-5 ①）：先 `finish_step`
/// 后 `read` → `read` 的假结果在密封事件流内可见、`is_error == false`、文案
/// 「本步已 finish_step 收口，该调用未执行」。
#[tokio::test]
async fn finish_step同批后续调用产出假结果且真经sender() {
    let dir = tempdir("finish-fake-result");
    write_file(&dir.path().join("a.txt"), "内容");
    let model = FakeModel::with_turns(vec![vec![
        raw_tool_call("tu_finish", "finish_step", finish_args()),
        raw_tool_call("tu_read", "read", serde_json::json!({ "path": "a.txt" })),
    ]]);
    let turn = loop_turn_with_finish(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::FinishSpec::EvaluatorChecklist,
    );
    let (events, _history) = drive_loop_turn_collecting_history(&model, turn).await;

    let read_result = sealed_tool_results(&events)
        .into_iter()
        .find(|(id, _, _)| id == "tu_read");
    let (_, content, is_error) =
        read_result.expect("read 的假结果真经 sender 发出（密封事件流可见）");
    assert_eq!(
        content, "本步已 finish_step 收口，该调用未执行",
        "假结果文案逐字"
    );
    assert!(!is_error, "假结果 is_error: false（协议收口不是失败）");

    let interrupted = sealed_tool_results(&events)
        .into_iter()
        .any(|(_, content, _)| content.contains("INTERRUPTED_RESULT"));
    assert!(
        !interrupted,
        "转录内 INTERRUPTED_RESULT 零命中（假结果已入库）"
    );
}

/// 同批结果进恰一条 user 消息（AC-5 ②，表驱动两批形态）：`finish_step` + `read`
/// （2 调用）与 `finish_step` + `read` + `bash`（3 调用）各一例 → `history` 末条
/// user 消息含恰与调用数相同的 `ToolResult` 块、与 tool_use id **按调用序**一一
/// 对应（`results` 收齐先于 `return`，零悬空 tool_use）。
#[tokio::test]
async fn finish_step同批结果进恰一条user消息() {
    let batches: [(&str, Vec<MockStreamEvent>, Vec<&str>); 2] = [
        (
            "finish-pairing-2",
            vec![
                raw_tool_call("tu_finish", "finish_step", finish_args()),
                raw_tool_call("tu_read", "read", serde_json::json!({ "path": "a.txt" })),
            ],
            vec!["tu_finish", "tu_read"],
        ),
        (
            "finish-pairing-3",
            vec![
                raw_tool_call("tu_finish", "finish_step", finish_args()),
                raw_tool_call("tu_read", "read", serde_json::json!({ "path": "a.txt" })),
                raw_tool_call(
                    "tu_bash",
                    "bash",
                    serde_json::json!({ "command": "echo 甲", "intent": "回声甲" }),
                ),
            ],
            vec!["tu_finish", "tu_read", "tu_bash"],
        ),
    ];
    for (tag, calls, expected_ids) in batches {
        let dir = tempdir(tag);
        write_file(&dir.path().join("a.txt"), "内容");
        let model = FakeModel::with_turns(vec![calls]);
        let turn = loop_turn_with_finish(
            dir.path(),
            AgentPermissionMode::BypassPermissions,
            agent::FinishSpec::EvaluatorChecklist,
        );
        let (events, history) = drive_loop_turn_collecting_history(&model, turn).await;
        assert!(!events.is_empty(), "{tag}: 事件流非空");

        let tool_messages = history
            .iter()
            .filter(|message| matches!(message, Message::User { content } if content.iter().any(|item| matches!(item, UserContent::ToolResult(_)))))
            .count();
        assert_eq!(tool_messages, 1, "{tag}: 同批结果只进恰一条 user 消息");

        let last_user = history
            .iter()
            .rev()
            .find(|message| matches!(message, Message::User { .. }))
            .expect("末条 user 消息在场");
        let Message::User { content } = last_user else {
            unreachable!()
        };
        let result_ids: Vec<String> = content
            .iter()
            .filter_map(|item| match item {
                UserContent::ToolResult(result) => Some(result.call.to_string()),
                _ => None,
            })
            .collect();
        assert_eq!(
            result_ids.len(),
            expected_ids.len(),
            "{tag}: 恰与调用数相同的 ToolResult 块（零悬空 tool_use），实际: {result_ids:?}"
        );
        assert_eq!(
            result_ids,
            expected_ids
                .iter()
                .map(|id| (*id).to_owned())
                .collect::<Vec<String>>(),
            "{tag}: 结果与 tool_use id 按调用序一一对应"
        );
    }
}

/// 校验 `Err` 当场回灌且会话继续（AC-5 ③）：首轮 args 缺 `report` →
/// `ToolResult{is_error:true}` 携校验文案、无收口 notice；第二轮请求发起；第二
/// 轮合法收口成功。
#[tokio::test]
async fn finish_step校验err当场回灌且会话继续() {
    let dir = tempdir("finish-retry");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_bad",
            "finish_step",
            serde_json::json!({ "items": finish_args()["items"].clone() }),
        )],
        vec![raw_tool_call("tu_ok", "finish_step", finish_args())],
    ]);
    let turn = loop_turn_with_finish(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::FinishSpec::EvaluatorChecklist,
    );
    let (events, _history) = drive_loop_turn_collecting_history(&model, turn).await;

    let (_, content, is_error) = sealed_tool_results(&events)
        .into_iter()
        .find(|(id, _, _)| id == "tu_bad")
        .expect("首轮 Err 结果可见");
    assert!(is_error, "校验 Err 以 is_error: true 回灌");
    assert!(
        content.contains("report"),
        "回灌文案即 validate 的 Err 原文（含字段名）: {content}"
    );

    let finish_notices = notices_of(&events)
        .into_iter()
        .filter(|(subtype, _)| *subtype == "finish_step")
        .count();
    assert_eq!(finish_notices, 1, "仅第二轮收口成功发 notice");
    assert_eq!(
        model.captured_requests().len(),
        2,
        "首轮失败后第二轮请求发起（会话继续）"
    );
}

/// 成员校验先于收口（AC-1 / AC-4）：`finish: None` 的注入面下调用
/// `finish_step` → `tool_unavailable` deny（`is_error: true`），不进入校验器、
/// 不发 `finish_step` notice。
#[tokio::test]
async fn finish_step不在下发面时tool_unavailable() {
    let dir = tempdir("finish-not-mounted");
    let model = FakeModel::with_turns(vec![vec![raw_tool_call(
        "tu_finish",
        "finish_step",
        finish_args(),
    )]]);
    // 缺省注入面：`finish: None` → finish_step 不在下发面
    let turn = LoopTurn {
        question: finish_prompt(),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };
    let (events, _history) = drive_loop_turn_collecting_history(&model, turn).await;

    let denied = notices_of(&events)
        .into_iter()
        .any(|(subtype, _)| subtype == "tool_unavailable");
    assert!(denied, "成员校验先拒（tool_unavailable notice）");
    let (_, content, is_error) = sealed_tool_results(&events)
        .into_iter()
        .find(|(id, _, _)| id == "tu_finish")
        .expect("拒绝结果可见");
    assert!(is_error, "拒绝结果 is_error: true");
    assert!(
        content.contains("不在本轮下发面"),
        "拒绝文案携成员校验语义: {content}"
    );
    assert_eq!(
        notices_of(&events)
            .into_iter()
            .filter(|(subtype, _)| *subtype == "finish_step")
            .count(),
        0,
        "不进入校验器、不发收口 notice"
    );
}

/// tier 门放行（AC-2 / AC-4）：Default 档下 `finish_step`（Protocol tier）放行；
/// 同批 `write` 被 permission_denied 拒（tier 门仍按 mount tier 生效）。
#[tokio::test]
async fn finish_step的protocol档在default下放行() {
    let dir = tempdir("finish-tier");
    write_file(&dir.path().join("a.txt"), "内容");
    // 顺序：write 先于 finish_step（收口后同批调用一律走假结果分支，测不到
    // tier 门）
    let model = FakeModel::with_turns(vec![vec![
        raw_tool_call(
            "tu_write",
            "write",
            serde_json::json!({ "path": "x.txt", "content": "x" }),
        ),
        raw_tool_call("tu_finish", "finish_step", finish_args()),
    ]]);
    // 内建七件 + finish_step（`tools: None` 的底座）——write 必须在下发面内，
    // 否则会被成员校验先拒（tool_unavailable），测不到 tier 门
    let turn = LoopTurn {
        question: finish_prompt(),
        injections: agent::SessionInjections {
            preamble: None,
            tools: None,
            finish: Some(agent::FinishSpec::EvaluatorChecklist),
            ask: None,
            protect: None,
            before_done: None,
        },
        ..loop_turn(dir.path(), AgentPermissionMode::Default)
    };
    let (events, _history) = drive_loop_turn_collecting_history(&model, turn).await;

    let finish_result = sealed_tool_results(&events)
        .into_iter()
        .find(|(id, _, _)| id == "tu_finish")
        .expect("finish_step 结果可见");
    assert!(
        !finish_result.2,
        "Default 档下 finish_step 放行（Protocol tier 恒放，未被 permission_denied 拒）: {:?}",
        finish_result.1
    );

    let denied = notices_of(&events).into_iter().any(|(subtype, payload)| {
        subtype == "permission_denied" && payload["tool"] == serde_json::json!("write")
    });
    assert!(denied, "同批 write 仍按 Write tier 被拒（门未放宽）");
}

/// 截断终局不发 notice（AC-7 成因）：脚本以 `max_tokens` 收尾 → `TurnDone`
/// 在、`SystemNotice{finish_step}` 零命中（`finalized` 恒 `None`），
/// `output_truncated` notice 在场（walker 侧成因判据的输入）。
#[tokio::test]
async fn finish_step截断终局不发notice() {
    let dir = tempdir("finish-truncated");
    let model = FakeModel::with_turns(vec![vec![
        raw_text("部分输出"),
        raw_final_with_reason(FinishReason::Length, Usage::default()),
    ]]);
    let turn = loop_turn_with_finish(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::FinishSpec::EvaluatorChecklist,
    );
    let (events, _history) = drive_loop_turn_collecting_history(&model, turn).await;

    assert!(
        events
            .iter()
            .any(|event| matches!(event, AgentEventKind::TurnDone { .. })),
        "TurnDone 在场"
    );
    assert_eq!(
        notices_of(&events)
            .into_iter()
            .filter(|(subtype, _)| *subtype == "finish_step")
            .count(),
        0,
        "截断终局不发收口 notice（finalized 恒 None）"
    );
    assert!(
        notices_of(&events)
            .into_iter()
            .any(|(subtype, _)| subtype == "output_truncated"),
        "output_truncated notice 在场（walker 侧成因判据输入）"
    );
}

/// `definitions` 换参与 `Err` 早退（AC-1 / D3）：注入非法工具名 → loop 以
/// `tool_mount_error` 早退（`TurnDone{is_error:true}`、零流请求发出）。
#[tokio::test]
async fn 非法工具名早退tool_mount_error且零请求() {
    let dir = tempdir("finish-mount-error");
    let model = FakeModel::with_turns(vec![vec![raw_text("不应到达")]]);
    let turn = LoopTurn {
        question: String::new(),
        injections: crate::sdk::mount::injected(&["no_such_tool"]),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };
    let (events, _history) = drive_loop_turn_collecting_history(&model, turn).await;

    let AgentEventKind::TurnDone {
        is_error, subtype, ..
    } = turn_done_of(&events)
    else {
        panic!("末事件为 TurnDone");
    };
    assert!(*is_error, "装配层 Err → TurnDone is_error: true");
    assert_eq!(subtype, "tool_mount_error", "早退子类型");
    assert_eq!(
        model.captured_requests().len(),
        0,
        "RunStarted 后无请求发出（不静默降级为空工具面）"
    );
}

/// `Err` 文案可见性（异常，AC-9 / D6 表驱动三类）：校验 `Err` 的 ToolResult
/// 内容即 `orchestration::finish::validate` 的原文——三类 Err（缺项 / report
/// 超长 / unknown action）各带「字段名 / 期望 / 当前值」三要素，模型可见的反馈
/// 面自足（同一 turn 内可立即纠正重试）。
#[tokio::test]
async fn finish_step的err文案三要素可见() {
    // 三类 Err：evaluator 清单外 ID、evaluator report 超长、decision unknown action
    struct Case {
        tag: &'static str,
        spec: agent::FinishSpec,
        args: serde_json::Value,
        must_contain: [&'static str; 3],
    }
    let cases = [
        Case {
            tag: "evaluator 清单外 ID",
            spec: agent::FinishSpec::EvaluatorChecklist,
            // 只给清单外 ID：触发「清单外 ID」Err（携期望集与实际收到集）
            args: serde_json::json!({
                "report": "报告",
                "items": [{ "id": "C9", "pass": true, "evidence": "甲" }],
            }),
            must_contain: ["items[].id", "C9", "实际收到"],
        },
        Case {
            tag: "evaluator report 超长",
            spec: agent::FinishSpec::EvaluatorChecklist,
            args: serde_json::json!({
                "report": "报".repeat(orchestration::protocol::verdict::MAX_REPORT_CHARS + 1),
                "items": [
                    { "id": "C1", "title": "变更代码中无安全漏洞", "pass": true, "evidence": "甲" },
                    { "id": "C2", "title": "变更代码有对应测试", "pass": true, "evidence": "乙" },
                ],
            }),
            must_contain: ["report 超长", "2000", "2001"],
        },
        Case {
            tag: "decision unknown action",
            spec: agent::FinishSpec::Decision,
            args: serde_json::json!({ "action": "retry" }),
            must_contain: ["action 值非法", "backtrack", "stop"],
        },
    ];

    for Case {
        tag,
        spec,
        args,
        must_contain,
    } in cases
    {
        let dir = tempdir("finish-err-visible");
        let model = FakeModel::with_turns(vec![vec![raw_tool_call("tu_err", "finish_step", args)]]);
        let turn = loop_turn_with_finish(dir.path(), AgentPermissionMode::BypassPermissions, spec);
        let (events, _history) = drive_loop_turn_collecting_history(&model, turn).await;

        let (_, content, is_error) = sealed_tool_results(&events)
            .into_iter()
            .find(|(id, _, _)| id == "tu_err")
            .unwrap_or_else(|| panic!("{tag}: Err 结果可见"));
        assert!(is_error, "{tag}: 校验 Err 以 is_error: true 回灌");
        for needle in must_contain {
            assert!(
                content.contains(needle),
                "{tag}: 文案含 `{needle}`（字段名 / 期望 / 当前值三要素自足）: {content}"
            );
        }
        // Err 面不发收口 notice（finalized 恒 None）
        assert_eq!(
            notices_of(&events)
                .into_iter()
                .filter(|(subtype, _)| *subtype == "finish_step")
                .count(),
            0,
            "{tag}: 校验失败不发收口 notice"
        );
    }
}

/// 沙箱与保护闸零放宽（边界，D9 回归锚定 + `finish_step` 新形态）：`finish_step`
/// 的 args 不含路径字段 → `tools::input_path` 返 `None`（沙箱 `sandbox_rewrite`
/// 的短路依据即该 None → 原样返回），`protect::evaluate` 走 `_ => None`（两闸对
/// `finish_step` 零介入）；对照 `write` 越界仍被沙箱拒（门未放宽）。
#[tokio::test]
async fn finish_step两闸零介入且write越界仍拒() {
    use crate::sdk::protect::ProtectRules;
    use crate::sdk::{sandbox, tools};

    let finish_input = finish_args();
    // ① input_path 默认臂：取 `path` 字段 → finish_step 无该字段 → None
    assert!(
        tools::input_path("finish_step", &finish_input).is_none(),
        "finish_step 无路径字段：input_path 返 None（零新增特判——沙箱短路依据）"
    );
    // ② 保护闸分派表：`_ => None`（两 archi / explore / finish_step 同臂）
    let protect = ProtectRules::load(None);
    assert_eq!(
        protect.evaluate("finish_step", &finish_input, &std::env::temp_dir()),
        None,
        "写入保护闸走 `_ => None`（对 finish_step 零介入）"
    );
    // ③ 对照：write 越界仍被沙箱拒（两闸未因新工具放宽）
    let escape = serde_json::json!({ "path": "../outside.txt", "content": "x" });
    let root = std::env::temp_dir();
    let raw = tools::input_path("write", &escape).expect("write 有 path 字段");
    assert!(
        sandbox::check(&root, raw).is_err(),
        "对照：write 越界仍被沙箱拒（门未放宽）: {raw}"
    );
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`ToolExec::Ask` 两档执行体（阻塞 → 回灌 → 同 turn 续跑 /
// `Flow` 档广播 / 停止臂 / 防护臂）
// ---------------------------------------------------------------------------

/// 记录式假 port：逐条记下 `ask_started` 载荷与 `ask_resolved` 调用（两方法
/// 调用序即断言面）。
#[derive(Default)]
struct RecordingAskPort {
    calls: Mutex<Vec<RecordedAskCall>>,
    /// `ask_started` 回调（时序用例：广播先于阻塞的「回调内同步投递」）
    on_started: Mutex<Option<AskStartedCallback>>,
}

/// `ask_started` 回调面（时间复杂度告警的类型别名）。
type AskStartedCallback = Box<dyn FnOnce(&orchestration::state::AskPayload) + Send>;

#[derive(Debug, Clone, PartialEq, Eq)]
enum RecordedAskCall {
    Started(orchestration::state::AskPayload),
    Resolved,
}

impl RecordingAskPort {
    fn new() -> Self {
        Self::default()
    }

    fn recorded(&self) -> Vec<RecordedAskCall> {
        self.calls.lock().expect("记录锁不可中毒").clone()
    }

    fn labels(&self) -> Vec<&'static str> {
        self.recorded()
            .iter()
            .map(|call| match call {
                RecordedAskCall::Started(_) => "started",
                RecordedAskCall::Resolved => "resolved",
            })
            .collect()
    }
}

impl orchestration::port::AskPort for RecordingAskPort {
    fn ask_started(&self, ask: orchestration::state::AskPayload) {
        self.calls
            .lock()
            .expect("记录锁不可中毒")
            .push(RecordedAskCall::Started(ask.clone()));
        let callback = self.on_started.lock().expect("回调锁不可中毒").take();
        if let Some(callback) = callback {
            callback(&ask);
        }
    }

    fn ask_resolved(&self) {
        self.calls
            .lock()
            .expect("记录锁不可中毒")
            .push(RecordedAskCall::Resolved);
    }
}

/// ask 执行上下文夹具（`core_session_id` 与 `LoopTurn.session_id` 不同义——
/// 前者是注册表键，后者是引擎侧 `sdk-…` 标识）。
fn ask_context(
    registry: Arc<agent::AskRegistry>,
    port: Option<Arc<dyn orchestration::port::AskPort>>,
) -> crate::sdk::r#loop::AskContext {
    crate::sdk::r#loop::AskContext {
        registry,
        core_session_id: CORE_SESSION.into(),
        port,
    }
}

/// 注册表键（core 铸会话 id——与 `LoopTurn.session_id` 的 `sdk-test-0` 不同义）。
const CORE_SESSION: &str = "core-session-1";

/// 携 ask 注入面与执行上下文的轮参数（两档执行体用例底座）。
fn loop_turn_with_ask(
    cwd: &Path,
    mode: AgentPermissionMode,
    ask_mode: agent::AskMode,
    ctx: Option<crate::sdk::r#loop::AskContext>,
) -> LoopTurn {
    LoopTurn {
        injections: agent::SessionInjections {
            preamble: None,
            tools: None,
            finish: None,
            ask: Some(ask_mode),
            protect: None,
            before_done: None,
        },
        ask: ctx,
        ..loop_turn(cwd, mode)
    }
}

/// 应答实施：起一轮后由测试侧线程等待注册表登记，再 `answer` 投递（阻塞
/// 期间零新请求的判据面）。返回投递结果。
async fn answer_when_registered(
    registry: Arc<agent::AskRegistry>,
    text: &'static str,
) -> Result<(), String> {
    for _ in 0..2000 {
        match registry.answer(CORE_SESSION, text.to_owned()) {
            Ok(()) => return Ok(()),
            Err(error) => {
                if error != "当前无等待中的 ask" {
                    return Err(error);
                }
                tokio::task::yield_now().await;
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
        }
    }
    Err("等待 ask 登记超时".to_owned())
}

/// `ToolExec::Ask(Generic)` 阻塞 → 回灌 → 同 turn 续跑（正向，AC-1）：脚本化
/// 「tool_call → 第二请求 → 文本收口」；应答后 tool_result 逐字回灌、同 turn
/// 续跑、模型请求数恰 2。
#[tokio::test]
async fn ask泛用档阻塞后回灌并同turn续跑() {
    let dir = tempdir("ask-generic");
    let registry = Arc::new(agent::AskRegistry::default());
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_ask",
                "ask_user_question",
                serde_json::json!({ "name": "q", "question": "选哪个重试策略？", "options": ["指数退避", "固定间隔"] }),
            ),
            raw_final(usage(1, 2)),
        ],
        vec![raw_text("已按你的选择继续"), raw_final(usage(3, 4))],
    ]);

    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Generic,
        Some(ask_context(Arc::clone(&registry), None)),
    );
    let registry_for_answer = Arc::clone(&registry);
    let answerer =
        tokio::spawn(async move { answer_when_registered(registry_for_answer, "指数退避").await });

    let (events, history) = drive_loop_turn_collecting_history(&model, turn).await;
    answerer.await.expect("应答任务结束").expect("应答受理");

    assert_eq!(
        model.state.requests.lock().expect("请求锁").len(),
        2,
        "模型请求数恰 2（阻塞期间零新请求）"
    );
    assert_eq!(
        answered_value(&history, "tu_ask", "q").as_deref(),
        Some("指数退避"),
        "应答文本逐字进信封（answers.q）"
    );
    // 同 turn 续跑：单条 TurnDone 收口、run 未中断
    let done = turn_done_of(&events);
    assert!(matches!(
        done,
        AgentEventKind::TurnDone {
            is_error: false,
            ..
        }
    ));
    // Generic 档不吃 port：无广播面（本档 port 恒 None，此处以注册表 take 为证）
    assert!(
        registry.answer(CORE_SESSION, "第二次".to_owned()).is_err(),
        "注册表已被 take（单次回灌）"
    );
}

/// 同名工具双档 schema 同源（正向，AC-2 的模型视角）：`Generic` 与 `Flow` 两档
/// 下发的 `RunStarted.tools` 名单逐名相等。
#[tokio::test]
async fn ask两档下发的工具名单逐名相等() {
    let mut tools_of = Vec::new();
    for ask_mode in [agent::AskMode::Generic, agent::AskMode::Flow] {
        let dir = tempdir("ask-tools-parity");
        let registry = Arc::new(agent::AskRegistry::default());
        let port: Arc<dyn orchestration::port::AskPort> = Arc::new(RecordingAskPort::new());
        let model = FakeModel::with_turns(vec![vec![raw_text("收口"), raw_final(usage(1, 1))]]);
        let turn = loop_turn_with_ask(
            dir.path(),
            AgentPermissionMode::BypassPermissions,
            ask_mode,
            Some(ask_context(Arc::clone(&registry), Some(port))),
        );
        let events = drive_loop_turn_collecting_history(&model, turn).await.0;
        let AgentEventKind::RunStarted { tools, .. } = events
            .iter()
            .find(|event| matches!(event, AgentEventKind::RunStarted { .. }))
            .expect("RunStarted 在场")
        else {
            panic!("应为 RunStarted");
        };
        tools_of.push(tools.clone());
    }
    assert_eq!(tools_of[0], tools_of[1], "两档工具名单逐名相等");
    assert!(
        tools_of[0].contains(&"ask_user_question".to_owned()),
        "名单含 ask 工具（按位追加）"
    );
}

/// `ToolExec::Ask(Flow)` 序列与次数（正向，AC-2）：假 port 记录调用序恰
/// `["started","resolved"]`；`started` 载荷四字段逐字（`session_id` ==
/// `AskContext.core_session_id`，**不是** `LoopTurn.session_id`）。
#[tokio::test]
async fn ask流程档广播序列与载荷逐字() {
    let dir = tempdir("ask-flow");
    let registry = Arc::new(agent::AskRegistry::default());
    let port = Arc::new(RecordingAskPort::new());
    let port_handle: Arc<dyn orchestration::port::AskPort> = port.clone();
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_flow",
                "ask_user_question",
                serde_json::json!({ "name": "q", "question": "采用哪个方案？", "options": ["A", "B"] }),
            ),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("继续"), raw_final(usage(2, 2))],
    ]);

    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Flow,
        Some(ask_context(Arc::clone(&registry), Some(port_handle))),
    );
    let registry_for_answer = Arc::clone(&registry);
    let answerer =
        tokio::spawn(async move { answer_when_registered(registry_for_answer, "A").await });

    let (_events, _history) = drive_loop_turn_collecting_history(&model, turn).await;
    answerer.await.expect("应答任务结束").expect("应答受理");

    assert_eq!(port.labels(), vec!["started", "resolved"], "调用序恰两条");
    let recorded = port.recorded();
    let RecordedAskCall::Started(payload) = &recorded[0] else {
        panic!("首条应为 started");
    };
    assert_eq!(
        payload.tool_call_id.as_deref(),
        Some("tu_flow"),
        "tool_call_id 为本次 tool_use id"
    );
    assert_eq!(
        payload.session_id.as_deref(),
        Some(CORE_SESSION),
        "session_id 取 core 会话 id（不是引擎侧 sdk-… 标识）"
    );
    assert_ne!(
        payload.session_id.as_deref(),
        Some("sdk-test-0"),
        "两 id 不同义（误用即应答永远 miss）"
    );
    assert_eq!(payload.question, "采用哪个方案？", "题干逐字");
    assert_eq!(
        payload.options,
        vec!["A".to_owned(), "B".to_owned()],
        "选项逐项"
    );
}

/// 应答后回灌与续跑（正向）：`Flow` 档应答 → tool result 逐字回灌、同 turn
/// 续跑；`ask_resolved` 在回灌之前已调用（清理先于协议回灌的序）。
#[tokio::test]
async fn ask流程档应答回灌且resolved先于回灌() {
    let dir = tempdir("ask-flow-order");
    let registry = Arc::new(agent::AskRegistry::default());
    let port = Arc::new(RecordingAskPort::new());
    let port_handle: Arc<dyn orchestration::port::AskPort> = port.clone();
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_order",
                "ask_user_question",
                serde_json::json!({ "name": "q", "question": "q", "options": ["固定间隔"] }),
            ),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("已继续"), raw_final(usage(2, 2))],
    ]);
    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Flow,
        Some(ask_context(Arc::clone(&registry), Some(port_handle))),
    );
    let registry_for_answer = Arc::clone(&registry);
    let answerer =
        tokio::spawn(async move { answer_when_registered(registry_for_answer, "固定间隔").await });

    let (events, history) = drive_loop_turn_collecting_history(&model, turn).await;
    answerer.await.expect("应答任务结束").expect("应答受理");

    assert_eq!(
        answered_value(&history, "tu_order", "q").as_deref(),
        Some("固定间隔"),
        "应答逐字进信封"
    );
    // 回灌发生在 tool result 密封事件之后；resolved 在 started 之后（清理先于回灌
    // 的序以「两记录都在、tool result 亦在」表达）
    assert_eq!(port.labels(), vec!["started", "resolved"]);
    let tool_results = events
        .iter()
        .filter(|event| {
            matches!(event, AgentEventKind::Message { role, blocks, .. }
                if role == &AgentMessageRole::Tool && !blocks.is_empty())
        })
        .count();
    assert_eq!(tool_results, 1, "恰一条 tool result 回灌");
}

/// 停止臂也清理（正向，AC-5 / DD2 的必要性）：`handle.request_stop()` 置位 →
/// 执行体返回 `is_error` 且 `ask_resolved` **仍执行恰一次**。
#[tokio::test]
async fn ask流程档停止臂仍执行resolved恰一次() {
    let dir = tempdir("ask-flow-stop");
    let registry = Arc::new(agent::AskRegistry::default());
    let port = Arc::new(RecordingAskPort::new());
    let port_handle: Arc<dyn orchestration::port::AskPort> = port.clone();
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_stop",
                "ask_user_question",
                serde_json::json!({ "name": "q", "question": "q", "options": ["a"] }),
            ),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("续跑"), raw_final(usage(2, 2))],
    ]);
    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Flow,
        Some(ask_context(Arc::clone(&registry), Some(port_handle))),
    );
    let handle = RunHandle::default();
    let handle_for_stop = handle.clone();
    let probe = Arc::clone(&port);
    let stopper = tokio::spawn(async move {
        // 阻塞确实进入（ask_started 已记录）后再置停止位——否则停止会命中更早相位
        for _ in 0..2000 {
            if probe.labels().contains(&"started") {
                handle_for_stop.request_stop();
                return;
            }
            tokio::task::yield_now().await;
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
    });

    let (events, history) = drive_loop_turn_with_handle(&model, turn, handle).await;
    stopper.await.expect("停止任务正常结束");

    let text = history_tool_result_text(&history, "tu_stop").unwrap_or_default();
    assert!(
        text.contains("用户未应答") || text.contains("会话被终止"),
        "停止臂回灌 is_error 文案，实际: {text}"
    );
    assert_eq!(
        port.labels(),
        vec!["started", "resolved"],
        "resolved 仍执行恰一次"
    );
    assert!(!events.is_empty(), "事件流非空（run 不悬挂）");
}

/// `port` 缺席（异常，DD2 防御臂）：`ask: Some(Flow)` 但 `port == None` → 该
/// 调用 is_error 回灌、注册表零登记（其后 `answer` → `Err`）、run 不中断。
#[tokio::test]
async fn ask流程档port缺席时is_error回灌且零登记() {
    let dir = tempdir("ask-flow-no-port");
    let registry = Arc::new(agent::AskRegistry::default());
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_no_port",
                "ask_user_question",
                serde_json::json!({ "name": "q", "question": "q", "options": ["a"] }),
            ),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("继续"), raw_final(usage(2, 2))],
    ]);
    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Flow,
        Some(ask_context(Arc::clone(&registry), None)),
    );

    let (events, history) = drive_loop_turn_collecting_history(&model, turn).await;

    let text = history_tool_result_text(&history, "tu_no_port").unwrap_or_default();
    assert!(
        text.contains("ask 编排状态面未装配"),
        "DD2 防御文案，实际: {text}"
    );
    assert!(
        registry.answer(CORE_SESSION, "x".to_owned()).is_err(),
        "注册表零登记（校验与装配先于登记）"
    );
    assert_eq!(
        model.state.requests.lock().expect("请求锁").len(),
        2,
        "run 不中断（同 turn 续跑）"
    );
    assert!(matches!(
        turn_done_of(&events),
        AgentEventKind::TurnDone {
            is_error: false,
            ..
        }
    ));
}

/// 上下文缺席（异常，字段面判据）：`injections.ask = Some(Generic)` 但
/// `LoopTurn.ask == None`（装配漂移）→ is_error 回灌「ask 执行上下文未装配」类
/// 文案、run 不中断、零 panic；注册表零登记。
#[tokio::test]
async fn ask上下文缺席时is_error回灌且零panic() {
    let dir = tempdir("ask-no-context");
    let registry = Arc::new(agent::AskRegistry::default());
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_no_ctx",
                "ask_user_question",
                serde_json::json!({ "name": "q", "question": "q", "options": ["a"] }),
            ),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("继续"), raw_final(usage(2, 2))],
    ]);
    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Generic,
        None,
    );

    let (_events, history) = drive_loop_turn_collecting_history(&model, turn).await;

    let text = history_tool_result_text(&history, "tu_no_ctx").unwrap_or_default();
    assert!(
        text.contains("ask 执行上下文未装配"),
        "装配漂移文案，实际: {text}"
    );
    assert!(
        registry.answer(CORE_SESSION, "x".to_owned()).is_err(),
        "注册表零登记"
    );
}

/// `validate` Err 当场回灌（异常）：`{"question":"","options":[]}` → is_error tool
/// result 携 ask 模块的 Err 文案（字段名 + 期望）；注册表零登记（校验先于登记）。
#[tokio::test]
async fn ask参数非法当场回灌且零登记() {
    let dir = tempdir("ask-invalid-args");
    let registry = Arc::new(agent::AskRegistry::default());
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_bad_args",
                "ask_user_question",
                serde_json::json!({ "name": "q", "question": "", "options": [] }),
            ),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("已按错误提示重试"), raw_final(usage(2, 2))],
    ]);
    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Generic,
        Some(ask_context(Arc::clone(&registry), None)),
    );

    let (_events, history) = drive_loop_turn_collecting_history(&model, turn).await;

    let text = history_tool_result_text(&history, "tu_bad_args").unwrap_or_default();
    assert!(text.contains("question"), "Err 文案含字段名: {text}");
    assert!(text.contains("非空字符串"), "Err 文案含期望: {text}");
    assert!(
        registry.answer(CORE_SESSION, "x".to_owned()).is_err(),
        "校验先于登记（注册表零登记）"
    );
    assert_eq!(
        model.state.requests.lock().expect("请求锁").len(),
        2,
        "同 turn 内可重试（run 不中断）"
    );
}

/// 单次回灌（异常，AC-7）：应答一次后再 `answer` → `Err`（注册表已 take）；转录
/// 内该 `tool_use` 恰一条 `tool_result`（零第二条）。
#[tokio::test]
async fn ask单次回灌后二次应答err且转录恰一条tool_result() {
    let dir = tempdir("ask-single");
    let registry = Arc::new(agent::AskRegistry::default());
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_single",
                "ask_user_question",
                serde_json::json!({ "name": "q", "question": "q", "options": ["a"] }),
            ),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("继续"), raw_final(usage(2, 2))],
    ]);
    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Generic,
        Some(ask_context(Arc::clone(&registry), None)),
    );
    let registry_for_answer = Arc::clone(&registry);
    let answerer =
        tokio::spawn(async move { answer_when_registered(registry_for_answer, "a").await });

    let (events, _history) = drive_loop_turn_collecting_history(&model, turn).await;
    answerer.await.expect("应答任务结束").expect("首次受理");

    assert_eq!(
        registry
            .answer(CORE_SESSION, "第二次".to_owned())
            .expect_err("已 take"),
        "当前无等待中的 ask"
    );
    let tool_results = events
        .iter()
        .filter(|event| {
            matches!(event, AgentEventKind::Message { blocks, .. }
                if blocks.iter().any(|block| matches!(block, agent::AgentBlock::ToolResult { id, .. } if id == "tu_single")))
        })
        .count();
    assert_eq!(tool_results, 1, "该 tool_use 恰一条 tool_result");
}

/// `ask_started` 先于阻塞（异常）：`ask_started` 回调触发时执行体尚未登记（回调
/// 内 `answer` 必 miss，这正是「广播先于登记」的时序证据）；主线程随后登记后应答
/// → 执行体不悬挂、序列仍 `["started","resolved"]`。
#[tokio::test]
async fn ask流程档started先于阻塞可回调内应答() {
    let dir = tempdir("ask-started-first");
    let registry = Arc::new(agent::AskRegistry::default());
    let port = Arc::new(RecordingAskPort::new());
    // 回调内应答的观测面：回调触发时登记尚未发生，故记录 miss 结果（时序判据）
    let callback_misses = Arc::new(Mutex::new(Vec::<bool>::new()));
    let registry_for_callback = Arc::clone(&registry);
    let misses_for_callback = Arc::clone(&callback_misses);
    *port.on_started.lock().expect("回调锁不可中毒") = Some(Box::new(
        move |payload: &orchestration::state::AskPayload| {
            let session_id = payload
                .session_id
                .clone()
                .expect("started 载荷携 core 会话 id");
            let missed = registry_for_callback
                .answer(&session_id, "回调内应答".to_owned())
                .is_err();
            misses_for_callback
                .lock()
                .expect("观测锁不可中毒")
                .push(missed);
        },
    ));
    let port_handle: Arc<dyn orchestration::port::AskPort> = port.clone();

    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_callback",
                "ask_user_question",
                serde_json::json!({ "name": "q", "question": "q", "options": ["a"] }),
            ),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("继续"), raw_final(usage(2, 2))],
    ]);
    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Flow,
        Some(ask_context(Arc::clone(&registry), Some(port_handle))),
    );
    // 主线程应答方：登记完成后投递（执行体不悬挂的保证）
    let answerer =
        tokio::spawn(async move { answer_when_registered(registry, "登记后应答").await });

    let (_events, history) = drive_loop_turn_collecting_history(&model, turn).await;
    answerer.await.expect("应答任务结束").expect("应答受理");

    assert_eq!(
        callback_misses.lock().expect("观测锁不可中毒").as_slice(),
        &[true],
        "started 回调触发时尚未登记（广播先于阻塞 / 登记的时序证据）"
    );
    assert_eq!(port.labels(), vec!["started", "resolved"], "序列仍恰两条");
    assert_eq!(
        answered_value(&history, "tu_callback", "q").as_deref(),
        Some("登记后应答"),
        "登记后应答逐字进信封（执行体不悬挂）"
    );
}

/// 应答正文边界（边界，参数化 5 形态）：逐字进 tool result（is_error false，
/// 零 trim 零截断）。
#[tokio::test]
async fn ask应答正文边界逐字进tool_result() {
    let texts: [String; 5] = [
        String::new(),
        "   ".to_owned(),
        "a\nb".to_owned(),
        "a\0b🚀".to_owned(),
        "字".repeat(1200),
    ];
    for text in texts {
        let dir = tempdir("ask-text-boundary");
        let registry = Arc::new(agent::AskRegistry::default());
        let model = FakeModel::with_turns(vec![
            vec![
                raw_tool_call(
                    "tu_text",
                    "ask_user_question",
                    serde_json::json!({ "name": "q", "question": "q", "options": ["a"] }),
                ),
                raw_final(usage(1, 1)),
            ],
            vec![raw_text("继续"), raw_final(usage(2, 2))],
        ]);
        let turn = loop_turn_with_ask(
            dir.path(),
            AgentPermissionMode::BypassPermissions,
            agent::AskMode::Generic,
            Some(ask_context(Arc::clone(&registry), None)),
        );
        // 应答文本需 'static：以泄漏换取跨任务可用（测试生命周期内不回收）
        let leaked: &'static str = Box::leak(text.clone().into_boxed_str());
        let registry_for_answer = Arc::clone(&registry);
        let answerer =
            tokio::spawn(async move { answer_when_registered(registry_for_answer, leaked).await });

        let (_events, history) = drive_loop_turn_collecting_history(&model, turn).await;
        answerer.await.expect("应答任务结束").expect("应答受理");

        assert_eq!(
            answered_value(&history, "tu_text", "q"),
            Some(text.clone()),
            "应答正文 {text:?} 逐字进信封（零 trim 零截断）"
        );
    }
}

/// `options` 边界（边界，参数化 2 形态）：单元素 / 1000 元素均进 `ask_started`
/// 载荷并逐项保真（`Generic` 档无 port，只断言回灌不受影响）。
#[tokio::test]
async fn ask选项边界逐项保真() {
    for options in [
        vec!["唯一".to_owned()],
        (0..1000)
            .map(|index| format!("选项{index}"))
            .collect::<Vec<_>>(),
    ] {
        let dir = tempdir("ask-options-boundary");
        let registry = Arc::new(agent::AskRegistry::default());
        let port = Arc::new(RecordingAskPort::new());
        let port_handle: Arc<dyn orchestration::port::AskPort> = port.clone();
        let model = FakeModel::with_turns(vec![
            vec![
                raw_tool_call(
                    "tu_options",
                    "ask_user_question",
                    serde_json::json!({ "name": "q", "question": "q", "options": options }),
                ),
                raw_final(usage(1, 1)),
            ],
            vec![raw_text("继续"), raw_final(usage(2, 2))],
        ]);
        let turn = loop_turn_with_ask(
            dir.path(),
            AgentPermissionMode::BypassPermissions,
            agent::AskMode::Flow,
            Some(ask_context(Arc::clone(&registry), Some(port_handle))),
        );
        let registry_for_answer = Arc::clone(&registry);
        let answerer =
            tokio::spawn(async move { answer_when_registered(registry_for_answer, "ok").await });

        let (_events, history) = drive_loop_turn_collecting_history(&model, turn).await;
        answerer.await.expect("应答任务结束").expect("应答受理");

        let recorded = port.recorded();
        let RecordedAskCall::Started(payload) = &recorded[0] else {
            panic!("首条应为 started");
        };
        assert_eq!(payload.options, options, "选项逐项保真（不截断）");
        assert_eq!(
            answered_value(&history, "tu_options", "q").as_deref(),
            Some("ok"),
            "回灌不受选项规模影响"
        );
    }
}

/// 同批多工具共存（边界）：`read` + `ask_user_question` 同批两调用 → 结果收进
/// 恰一条 user 消息（`history` 末条逐条覆盖）；`Ask` 臂不打断同批其它执行体。
#[tokio::test]
async fn ask与其它工具同批共存且结果收进一条user消息() {
    let dir = tempdir("ask-batch");
    write_file(&dir.path().join("b.txt"), "内容乙");
    let registry = Arc::new(agent::AskRegistry::default());
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call("tu_read", "read", serde_json::json!({ "path": "b.txt" })),
            raw_tool_call(
                "tu_ask_batch",
                "ask_user_question",
                serde_json::json!({ "name": "q", "question": "q", "options": ["a"] }),
            ),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("继续"), raw_final(usage(2, 2))],
    ]);
    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Generic,
        Some(ask_context(Arc::clone(&registry), None)),
    );
    let registry_for_answer = Arc::clone(&registry);
    let answerer =
        tokio::spawn(async move { answer_when_registered(registry_for_answer, "a").await });

    let (_events, history) = drive_loop_turn_collecting_history(&model, turn).await;
    answerer.await.expect("应答任务结束").expect("应答受理");

    assert!(
        history_tool_result_text(&history, "tu_read").is_some(),
        "同批 read 执行体未被 ask 臂打断"
    );
    assert_eq!(
        answered_value(&history, "tu_ask_batch", "q").as_deref(),
        Some("a"),
        "ask 结果同批回灌"
    );
    // 两个 tool_result 收进同一条 user 消息（配对协议零破坏）
    let batches: Vec<usize> = history
        .iter()
        .filter_map(|message| match message {
            Message::User { content } => {
                let count = content
                    .iter()
                    .filter(|item| matches!(item, UserContent::ToolResult(_)))
                    .count();
                (count > 0).then_some(count)
            }
            _ => None,
        })
        .collect();
    assert_eq!(batches, vec![2], "同批两结果收进恰一条 user 消息");
}

/// `ask: None` 的硬禁用（边界，既有机制零改动回归，AC-3）：`ask: None` 会话中
/// 模型硬调 `ask_user_question` → `tool_unavailable`、注册表零登记、run 不中断。
#[tokio::test]
async fn ask位缺席时硬调即tool_unavailable且零登记() {
    let dir = tempdir("ask-disabled");
    let registry = Arc::new(agent::AskRegistry::default());
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_disabled",
                "ask_user_question",
                serde_json::json!({ "name": "q", "question": "q", "options": ["a"] }),
            ),
            raw_final(usage(1, 1)),
        ],
        vec![raw_text("已按拒绝继续"), raw_final(usage(2, 2))],
    ]);
    let turn = LoopTurn {
        injections: agent::SessionInjections {
            preamble: None,
            tools: None,
            finish: None,
            ask: None,
            protect: None,
            before_done: None,
        },
        ask: Some(ask_context(Arc::clone(&registry), None)),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let (events, _history) = drive_loop_turn_collecting_history(&model, turn).await;

    let notices = notices_of(&events);
    assert_eq!(notices.len(), 1, "恰一次拒绝记因");
    assert_eq!(notices[0].0, "tool_unavailable");
    assert!(
        registry.answer(CORE_SESSION, "x".to_owned()).is_err(),
        "注册表零登记（成员校验先于执行体）"
    );
    assert_eq!(
        model.state.requests.lock().expect("请求锁").len(),
        2,
        "run 不中断"
    );
}

// ---------------------------------------------------------------------------
// steer 注入通道：请求边界 drain（一条一 ack / 不合并 / 不并入 tool_results /
// 停止与收口的截停面）
//
// 「流式中到达」由流请求点钩子（`push_stream_hook`）同步注入——钩子在 loop 内
// 每次流请求处执行，等价于外部线程在模型输出期间投递补充说明，无需计时器。
// ---------------------------------------------------------------------------

/// 补充说明载荷：正文 + 该条自带的 ack 两端。
fn steer_msg(text: &str) -> (agent::SteerMessage, tokio::sync::oneshot::Receiver<()>) {
    let (ack, ack_rx) = tokio::sync::oneshot::channel::<()>();
    (
        agent::SteerMessage {
            text: text.to_owned(),
            ack,
        },
        ack_rx,
    )
}

/// loop 直驱（携 steer 接收入端）：drain 用例的驱动面。
async fn drive_loop_with_steers(
    model: &FakeModel,
    turn: &LoopTurn,
    steers: mpsc::UnboundedReceiver<agent::SteerMessage>,
) -> (Vec<AgentEventKind>, Vec<Message>) {
    drive_loop_with_steers_and_history(model, turn, steers, Vec::new()).await
}

/// loop 直驱（携 steer 接收入端 + 初始史）：防线相邻行的驱动面。
async fn drive_loop_with_steers_and_history(
    model: &FakeModel,
    turn: &LoopTurn,
    steers: mpsc::UnboundedReceiver<agent::SteerMessage>,
    history: Vec<Message>,
) -> (Vec<AgentEventKind>, Vec<Message>) {
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let handle = RunHandle::default();
    let dyn_model = model.erased();
    let task = tokio::spawn({
        let turn = LoopTurn {
            question: turn.question.clone(),
            cwd: turn.cwd.clone(),
            permission_mode: turn.permission_mode,
            model_name: turn.model_name.clone(),
            session_id: turn.session_id.clone(),
            defense: ContextDefense::resolve(None),
            liveness: turn.liveness,
            retry: turn.retry,
            injections: turn.injections.clone(),
            explore_note: None,
            archi: None,
            db: None,
            ask: None,
            config: None,
            protect: turn.protect.clone(),
            web_search: turn.web_search,
            effort_params: turn.effort_params.clone(),
            before_done: turn.before_done.clone(),
        };
        let handle = handle.clone();
        async move { r#loop::run(&dyn_model, &turn, history, steers, sender, handle).await }
    });
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    let history = task.await.expect("loop 任务正常结束");
    (events, history)
}

/// loop 直驱（携 steer 接收入端 + 显式句柄）：停止截停用例的驱动面（句柄是判据
/// 本体，须由测试侧置位）。
async fn drive_loop_with_steers_and_handle(
    model: &FakeModel,
    turn: &LoopTurn,
    steers: mpsc::UnboundedReceiver<agent::SteerMessage>,
    handle: RunHandle,
) -> (Vec<AgentEventKind>, Vec<Message>) {
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let dyn_model = model.erased();
    let task = tokio::spawn({
        let turn = LoopTurn {
            question: turn.question.clone(),
            cwd: turn.cwd.clone(),
            permission_mode: turn.permission_mode,
            model_name: turn.model_name.clone(),
            session_id: turn.session_id.clone(),
            defense: ContextDefense::resolve(None),
            liveness: turn.liveness,
            retry: turn.retry,
            injections: turn.injections.clone(),
            explore_note: None,
            archi: None,
            db: None,
            ask: None,
            config: None,
            protect: turn.protect.clone(),
            web_search: turn.web_search,
            effort_params: turn.effort_params.clone(),
            before_done: turn.before_done.clone(),
        };
        async move { r#loop::run(&dyn_model, &turn, Vec::new(), steers, sender, handle).await }
    });
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    let history = task.await.expect("loop 任务正常结束");
    (events, history)
}

/// 摘密封 user 事件（提问与补充说明同形）的文本序。
fn sealed_user_texts(events: &[AgentEventKind]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            AgentEventKind::Message {
                role: AgentMessageRole::User,
                blocks,
                ..
            } => blocks.first().and_then(|block| match block {
                agent::AgentBlock::Text { text, .. } => Some(text.clone()),
                _ => None,
            }),
            _ => None,
        })
        .collect()
}

/// 摘史内 user 文本消息序（工具结果条目不计——其块为 ToolResult）。
fn history_user_texts(history: &[Message]) -> Vec<String> {
    history
        .iter()
        .filter_map(|message| match message {
            Message::User { content } => content.iter().find_map(|item| match item {
                UserContent::Text(text) => Some(text.text.clone()),
                _ => None,
            }),
            _ => None,
        })
        .collect()
}

/// 首条 ToolResult 密封事件的下标（「补充说明在其后」的序判据）。
fn first_tool_result_index(events: &[AgentEventKind]) -> Option<usize> {
    events.iter().position(|event| {
        matches!(
            event,
            AgentEventKind::Message {
                role: AgentMessageRole::Tool,
                ..
            }
        )
    })
}

/// 事件形状序列（无在途两形态的逐字对拍面）。
fn event_shape(events: &[AgentEventKind]) -> Vec<String> {
    events
        .iter()
        .map(|event| match event {
            AgentEventKind::RunStarted { .. } => "runStarted".to_owned(),
            AgentEventKind::Message { role, blocks, .. } => {
                let role = match role {
                    AgentMessageRole::User => "user",
                    AgentMessageRole::Assistant => "assistant",
                    AgentMessageRole::Tool => "tool",
                };
                let text = blocks.first().map(|block| match block {
                    agent::AgentBlock::Text { text, .. } => text.clone(),
                    agent::AgentBlock::ToolUse { name, .. } => name.clone(),
                    agent::AgentBlock::ToolResult { id, .. } => id.clone(),
                    other => format!("{other:?}"),
                });
                format!("{role}:{}", text.unwrap_or_default())
            }
            AgentEventKind::MessageDelta { .. } => "delta".to_owned(),
            AgentEventKind::SystemNotice { subtype, .. } => format!("notice:{subtype}"),
            AgentEventKind::TurnDone { is_error, .. } => format!("turnDone:{is_error}"),
            AgentEventKind::Raw { event_type, .. } => format!("raw:{event_type}"),
        })
        .collect()
}

/// 工具轮脚本底座：首轮读一个真实文件，次轮文本收口。
fn steer_tool_round(dir: &Path) -> FakeModel {
    write_file(&dir.join("a.txt"), "内容甲");
    FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_s",
            "read",
            serde_json::json!({ "path": "a.txt" }),
        )],
        vec![raw_text("已看到补充说明")],
    ])
}

/// 请求边界送达（正向，AC-1）：脚本化工具轮里「流式中」投递一条补充说明 →
/// 下一边界 drain 成独立密封 user 事件 + 独立 `Message::user`，且**不并入**
/// `tool_results` 那条消息（并入会让 provider 侧 user 先于 tool → 400）。
#[tokio::test]
async fn 补充说明在下个请求边界入史且不并入tool_results() {
    let dir = tempdir("steer-boundary");
    let model = steer_tool_round(dir.path());
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let (msg, mut ack_rx) = steer_msg("先跑 lint");
    model.push_stream_hook(Box::new(move || {
        steer_tx.send(msg).expect("流式中投递");
    }));

    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (events, history) = drive_loop_with_steers(&model, &turn, steer_rx).await;

    // 事件序：密封 user(补充说明) 落在 tool 结果密封之后
    let user_texts = sealed_user_texts(&events);
    assert_eq!(
        user_texts,
        vec![turn.question.clone(), "先跑 lint".to_owned()],
        "提问 1 条 + 补充说明 1 条（各为独立密封 user 事件）"
    );
    let tool_index = first_tool_result_index(&events).expect("工具结果密封在场");
    let steer_index = events
        .iter()
        .position(|event| {
            matches!(
                event,
                AgentEventKind::Message { role: AgentMessageRole::User, blocks, .. }
                    if matches!(&blocks[0], agent::AgentBlock::Text { text, .. } if text == "先跑 lint")
            )
        })
        .expect("补充说明密封在场");
    assert!(
        tool_index < steer_index,
        "补充说明事件在 tool 结果之后（下一边界才 drain）"
    );

    // 史序：tool_results 消息之后紧跟独立的 Message::user(补充说明)
    let tool_pos = history
        .iter()
        .position(|message| {
            matches!(message, Message::User { content }
                if content.iter().any(|item| matches!(item, UserContent::ToolResult(_))))
        })
        .expect("史内 tool_results 在场");
    let steer_pos = history
        .iter()
        .position(|message| {
            matches!(message, Message::User { content }
                if matches!(&content[0], UserContent::Text(text) if text.text == "先跑 lint"))
        })
        .expect("史内独立的 Message::user(补充说明) 在场");
    assert_eq!(
        steer_pos,
        tool_pos + 1,
        "补充说明紧接 tool_results 的**下一条**（不并入那条消息）"
    );

    // 第二请求：tool_results 与补充说明是两条独立条目，补充说明殿后
    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2, "工具轮后恰一次续请求");
    let chat = &requests[1].chat_history;
    let tool_pos = chat
        .iter()
        .position(|message| {
            matches!(message, Message::User { content }
                if content.iter().any(|item| matches!(item, UserContent::ToolResult(_))))
        })
        .expect("请求史含成对 tool_result");
    let steer_pos = chat
        .iter()
        .position(|message| {
            matches!(message, Message::User { content }
                if content.iter().any(|item| matches!(item, UserContent::Text(text) if text.text == "先跑 lint")))
        })
        .expect("请求史含补充说明");
    assert!(tool_pos < steer_pos, "补充说明排在 tool_results 之后");
    assert_eq!(steer_pos, chat.len() - 1, "补充说明殿后（尾部追加）");
    let tool_text = history_tool_result_text(chat, "tu_s").expect("tool_result 正文在场");
    assert!(
        !tool_text.contains("先跑 lint"),
        "tool_results 正文不含补充说明（MUST NOT 并入同一条消息）"
    );
    assert_eq!(ack_rx.try_recv().expect("ack 已回"), ());
}

/// 一次边界三条不合并（正向，AC-2）：同一边界前投递三条 → 一次 drain 取净：
/// 三条独立密封 user 事件、三条独立 `Message::user`、三个 ack 各自可回，后两条
/// 不滞留到下一边界。
#[tokio::test]
async fn 一次边界三条不合并且逐条ack() {
    let dir = tempdir("steer-batch");
    let model = steer_tool_round(dir.path());
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let texts = ["第一条", "第二条", "第三条"];
    let mut ack_receivers = Vec::new();
    let mut messages = Vec::new();
    for text in texts {
        let (msg, ack_rx) = steer_msg(text);
        messages.push(msg);
        ack_receivers.push(ack_rx);
    }
    model.push_stream_hook(Box::new(move || {
        for msg in messages {
            steer_tx.send(msg).expect("流式中投递");
        }
    }));

    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (events, history) = drive_loop_with_steers(&model, &turn, steer_rx).await;

    // 三条独立密封事件（序 = 推入序）
    let mut expected = vec![turn.question.clone()];
    expected.extend(texts.iter().map(|text| (*text).to_owned()));
    assert_eq!(sealed_user_texts(&events), expected, "提问 + 三条补充说明");

    // 史内三条独立 Message::user（序保真）
    assert_eq!(
        history_user_texts(&history),
        expected,
        "三条各自入史（无合并、无覆盖、无滞留）"
    );

    // 第二请求一次取净：三条均在 tool_results 之后且序位保真
    let requests = model.captured_requests();
    let chat = &requests[1].chat_history;
    let tool_pos = chat
        .iter()
        .position(|message| {
            matches!(message, Message::User { content }
                if content.iter().any(|item| matches!(item, UserContent::ToolResult(_))))
        })
        .expect("请求史含 tool_result");
    for (index, text) in texts.iter().enumerate() {
        let pos = chat
            .iter()
            .position(|message| {
                matches!(message, Message::User { content }
                    if content.iter().any(|item| matches!(item, UserContent::Text(t) if t.text == *text)))
            })
            .unwrap_or_else(|| panic!("{text} 在第二请求史内"));
        assert!(tool_pos < pos, "{text} 在 tool_results 之后");
        assert_eq!(pos, chat.len() - texts.len() + index, "{text} 序位保真");
    }
    for (index, mut ack_rx) in ack_receivers.into_iter().enumerate() {
        assert!(ack_rx.try_recv().is_ok(), "第 {index} 个 ack 各自可回");
    }
}

/// 三步序（正向，DD2）：ack 回即「密封事件已发 + 正文已入史」——ack 是三步的
/// 最后一步，故 ack 可达蕴含前两步完成（反面对照见「事件通道已关闭」行）。
#[tokio::test]
async fn 补充说明ack回流时正文已入史且事件已发() {
    let dir = tempdir("steer-ack-order");
    let model = steer_tool_round(dir.path());
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let (msg, mut ack_rx) = steer_msg("ack 与入史同步");
    model.push_stream_hook(Box::new(move || {
        steer_tx.send(msg).expect("流式中投递");
    }));

    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (events, history) = drive_loop_with_steers(&model, &turn, steer_rx).await;

    assert_eq!(ack_rx.try_recv().expect("ack 已回"), ());
    assert!(
        history_user_texts(&history).contains(&"ack 与入史同步".to_owned()),
        "ack 可达 ⇒ 正文已在树内史中"
    );
    assert!(
        sealed_user_texts(&events).contains(&"ack 与入史同步".to_owned()),
        "ack 可达 ⇒ 密封 user 事件已流出"
    );
}

/// 无在途零副作用（异常，参数化 2 形态）：接收入端已 drop（`try_recv` 立即
/// `Disconnected`）与接收端在场零消息 → 事件序与史与本变更前逐字一致。
#[tokio::test]
async fn 无在途时drain零副作用_两形态对拍() {
    let mut shapes = Vec::new();
    for label in ["sender已drop", "sender在场零消息"] {
        let dir = tempdir("steer-idle");
        let model = steer_tool_round(dir.path());
        let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
        let (sender, receiver) = mpsc::unbounded_channel::<agent::SteerMessage>();
        let keep_alive = if label == "sender已drop" {
            drop(sender);
            None
        } else {
            Some(sender)
        };
        let (events, history) = drive_loop_with_steers(&model, &turn, receiver).await;
        shapes.push((
            label,
            event_shape(&events),
            history_user_texts(&history),
            history.len(),
        ));
        // 第二形态的 sender 活到最后（接收端在场零消息）
        drop(keep_alive);
    }

    assert_eq!(shapes[0].1, shapes[1].1, "两形态事件序逐字一致");
    assert_eq!(shapes[0].2, shapes[1].2, "两形态史内 user 文本一致");
    assert_eq!(shapes[0].3, shapes[1].3, "两形态史长一致");
    assert_eq!(shapes[0].2.len(), 1, "史内 user 文本只有提问一条");
}

/// loop 直驱（按值携带整轮参数 + 显式 steer 接收入端）：ask 阻塞窗口用例面。
async fn drive_loop_turn_with_steers(
    model: &FakeModel,
    turn: LoopTurn,
    steers: mpsc::UnboundedReceiver<agent::SteerMessage>,
) -> (Vec<AgentEventKind>, Vec<Message>) {
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let dyn_model = model.erased();
    let handle = RunHandle::default();
    let task = tokio::spawn(async move {
        r#loop::run(&dyn_model, &turn, Vec::new(), steers, sender, handle).await
    });
    let mut events = Vec::new();
    while let Some(event) = receiver.recv().await {
        events.push(event);
    }
    let history = task.await.expect("loop 任务正常结束");
    (events, history)
}

/// 软停止（排队消息打断，正常）：流式中置位软停止 → 当前步（响应 + 其工具
/// 调用）收口后停止，不开启下一步（无第二次请求）、零合成 `TurnDone`（内核以
/// stopped 收敛）。
#[tokio::test]
async fn 软停止当前步收口即停不开启下一步() {
    let dir = tempdir("soft-stop-step");
    let model = steer_tool_round(dir.path());
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let handle = RunHandle::default();
    let stop_handle = handle.clone();
    let requests = Arc::clone(&model.state);
    // 首轮流式请求点置位软停止：当前响应收口后仍执行本轮工具调用，然后停
    model.push_stream_hook(Box::new(move || {
        stop_handle.request_soft_stop();
    }));

    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (events, _history) =
        drive_loop_with_steers_and_handle(&model, &turn, steer_rx, handle).await;
    drop(steer_tx);

    assert_eq!(
        requests.requests.lock().expect("请求锁").len(),
        1,
        "软停止后不开启第二次模型请求"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEventKind::TurnDone { .. })),
        "零合成 TurnDone（停止截停直接返回）"
    );
    assert!(
        first_tool_result_index(&events).is_some(),
        "当前步的工具调用仍执行（工具结果密封事件在场）"
    );
}

/// 软停止在「模型响应声明新工具调用」处截停（边界）：软停止置位后模型本轮
/// 响应仍声明工具调用 → 不执行该工具，逐条补 is_error=false 的假结果（与
/// finish_step 收口同形），不开启后续请求。
#[tokio::test]
async fn 软停止不执行新声明的工具调用且补假结果() {
    let dir = tempdir("soft-stop-tool");
    write_file(&dir.path().join("a.txt"), "内容甲");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_first",
            "read",
            serde_json::json!({ "path": "a.txt" }),
        )],
        vec![raw_tool_call(
            "tu_late",
            "read",
            serde_json::json!({ "path": "a.txt" }),
        )],
        vec![raw_text("不应到达")],
    ]);
    let (_steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let handle = RunHandle::default();
    let stop_handle = handle.clone();
    // 首轮请求点无操作（首步工具照常执行）；第二轮续请求点置位软停止 → 该
    // 响应声明的工具调用不执行
    model.push_stream_hook(Box::new(|| {}));
    model.push_stream_hook(Box::new(move || {
        stop_handle.request_soft_stop();
    }));

    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (events, _history) =
        drive_loop_with_steers_and_handle(&model, &turn, steer_rx, handle).await;

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEventKind::TurnDone { .. })),
        "零合成 TurnDone"
    );
    assert_eq!(
        model.state.requests.lock().expect("请求锁").len(),
        2,
        "两轮请求：首步工具执行 + 续请求后截停（不发起第三轮）"
    );
    let tool_results: Vec<String> = events
        .iter()
        .filter_map(|event| match event {
            AgentEventKind::Message {
                role: AgentMessageRole::Tool,
                blocks,
                ..
            } => blocks.iter().find_map(|block| match block {
                agent::AgentBlock::ToolResult { content, .. } => Some(content.clone()),
                _ => None,
            }),
            _ => None,
        })
        .collect();
    assert_eq!(tool_results.len(), 2, "首步真结果 + 截停补的假结果");
    assert!(
        tool_results[1].contains("已有新消息排队"),
        "假结果为排队截停文案，实际: {:?}",
        tool_results[1]
    );
}

/// 停止截停先于 drain（异常，AC-6）：在途一条 + 本轮停止置位 → 轮 `return`、
/// 零合成 `TurnDone`；事件流无该文本的 user 密封事件、史无该 `Message::user`；
/// ack 随接收端 drop 收 `Closed`。
#[tokio::test]
async fn 停止截停先于drain且补充说明不入史() {
    let dir = tempdir("steer-stop");
    let model = steer_tool_round(dir.path());
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let (msg, mut ack_rx) = steer_msg("停止前一刻到达");
    let handle = RunHandle::default();
    let stop_handle = handle.clone();
    model.push_stream_hook(Box::new(move || {
        steer_tx.send(msg).expect("流式中投递");
        stop_handle.request_stop();
    }));

    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (events, history) =
        drive_loop_with_steers_and_handle(&model, &turn, steer_rx, handle).await;

    assert!(
        !sealed_user_texts(&events).contains(&"停止前一刻到达".to_owned()),
        "补充说明的 user 密封事件不出现（停止截停先于 drain）"
    );
    assert!(
        !history_user_texts(&history).contains(&"停止前一刻到达".to_owned()),
        "史无该 Message::user"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEventKind::TurnDone { .. })),
        "零合成 TurnDone（停止截停直接返回）"
    );
    assert!(
        first_tool_result_index(&events).is_some(),
        "停止置位晚于工具执行（本轮往返已完成）"
    );
    assert!(
        matches!(
            ack_rx.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Closed)
        ),
        "在途项随接收端 drop（等待侧 Closed）"
    );
}

/// 事件通道关闭即停（边界，DD2 返回 `false`）：ask 阻塞窗口内置位「消费端
/// 先行 drop」+ 在途一条 → 剩余项不补 ack（等待侧 `Closed`），loop 立即返回不
/// 悬挂，既不 drain 也不入史。
#[tokio::test]
async fn 事件通道已关闭时在途项不补ack且loop不悬挂() {
    let dir = tempdir("steer-closed-channel");
    let registry = Arc::new(agent::AskRegistry::default());
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_ask",
            "ask_user_question",
            serde_json::json!({ "name": "q", "question": "继续？", "options": ["继续"] }),
        )],
        vec![raw_text("不应到达")],
    ]);
    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Generic,
        Some(ask_context(Arc::clone(&registry), None)),
    );
    let (sender, mut receiver) = mpsc::channel::<AgentEventKind>(256);
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let dyn_model = model.erased();
    let handle = RunHandle::default();
    let task = tokio::spawn(async move {
        r#loop::run(&dyn_model, &turn, Vec::new(), steer_rx, sender, handle).await
    });

    // 消费到 ask 阻塞窗口（RunStarted / 提问 / assistant 密封三条）
    let mut events = Vec::new();
    for _ in 0..3 {
        events.push(receiver.recv().await.expect("阻塞前事件在场"));
    }
    for _ in 0..10_000 {
        if registry.is_pending(CORE_SESSION) {
            break;
        }
        tokio::task::yield_now().await;
    }
    assert!(registry.is_pending(CORE_SESSION), "ask 已进入阻塞窗口");

    // 在途一条 + 消费端先行 drop（其后的每一次发送都失败）
    let (msg, mut ack_rx) = steer_msg("窗口期补充说明");
    steer_tx.send(msg).expect("投递在途");
    drop(receiver);
    registry
        .answer(CORE_SESSION, "继续".to_owned())
        .expect("应答受理");

    let history = task.await.expect("loop 自行退出（不悬挂）");
    assert_eq!(events.len(), 3, "阻塞后无事件送达（通道已关闭）");
    assert!(
        !history_user_texts(&history).contains(&"窗口期补充说明".to_owned()),
        "剩余项不补 ack 亦不入史"
    );
    assert!(
        matches!(
            ack_rx.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Closed)
        ),
        "未消费项随接收端 drop（等待侧 Closed）"
    );
    assert_eq!(
        model.captured_requests().len(),
        1,
        "下一边界未到达（零第二请求）"
    );
}

/// 不在 ask 阻塞臂 drain（异常，D5）：`ask` 阻塞期间投递的补充说明该窗口零
/// drain；应答后工具结果入史 → **下一边界**才取走（事件序即判据）。
#[tokio::test]
async fn ask阻塞窗口零drain_应答后下一边界才取走() {
    let dir = tempdir("steer-ask-window");
    let registry = Arc::new(agent::AskRegistry::default());
    let port = Arc::new(RecordingAskPort::new());
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let (msg, mut ack_rx) = steer_msg("ask 阻塞期到达");
    // `ask_started` 在 loop 任务内同步回调（阻塞 await 之前）——窗口投递的同步装置
    *port.on_started.lock().expect("回调锁不可中毒") = Some(Box::new(move |_| {
        steer_tx.send(msg).expect("阻塞期投递");
    }));
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_ask",
            "ask_user_question",
            serde_json::json!({ "name": "q", "question": "继续？", "options": ["继续"] }),
        )],
        vec![raw_text("应答后继续")],
    ]);
    let turn = loop_turn_with_ask(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        agent::AskMode::Flow,
        Some(ask_context(Arc::clone(&registry), Some(port))),
    );
    let registry_for_answer = Arc::clone(&registry);
    let answerer =
        tokio::spawn(async move { answer_when_registered(registry_for_answer, "继续").await });

    let (events, history) = drive_loop_turn_with_steers(&model, turn, steer_rx).await;
    answerer.await.expect("应答任务结束").expect("应答受理");

    // 事件序：tool 结果密封 → 补充说明 user 密封 → assistant 收口
    let tool_index = first_tool_result_index(&events).expect("工具结果密封在场");
    let steer_index = events
        .iter()
        .position(|event| {
            matches!(
                event,
                AgentEventKind::Message { role: AgentMessageRole::User, blocks, .. }
                    if matches!(&blocks[0], agent::AgentBlock::Text { text, .. } if text == "ask 阻塞期到达")
            )
        })
        .expect("补充说明密封在场");
    assert!(
        tool_index < steer_index,
        "阻塞窗口零 drain：补充说明在工具结果之后才流出"
    );

    // 第二请求（应答后才发）：补充说明在 tool_results 之后、殿后
    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2, "阻塞期间零新请求");
    let chat = &requests[1].chat_history;
    assert!(
        matches!(
            chat.last(),
            Some(Message::User { content })
                if matches!(&content[0], UserContent::Text(text) if text.text == "ask 阻塞期到达")
        ),
        "下一边界才取走（尾部追加）"
    );
    assert_eq!(ack_rx.try_recv().expect("ack 已回"), ());
    assert_eq!(
        history_user_texts(&history)
            .iter()
            .filter(|text| *text == "ask 阻塞期到达")
            .count(),
        1,
        "恰一条（无补投、无重复）"
    );
}

/// 收口即终点（异常，AC-3 的引擎半边）：`loop::run` 返回后再投递 → 接收入端已
/// drop（`send` 返 Err）、零事件、零入史，ack 随消息回退收 `Closed`。
#[tokio::test]
async fn 收口后投递零事件零入史() {
    let dir = tempdir("steer-after-close");
    let model = FakeModel::with_turns(vec![vec![raw_text("收口"), raw_final(usage(1, 1))]]);
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (events, history) = drive_loop_with_steers(&model, &turn, steer_rx).await;
    assert!(matches!(
        events.last(),
        Some(AgentEventKind::TurnDone { .. })
    ));

    let (msg, mut ack_rx) = steer_msg("收口后到达");
    let sent = steer_tx.send(msg);
    assert!(sent.is_err(), "接收入端已随轮收口 drop（无 drain 机会）");
    // 回退项就地 drop：其 ack 发送端随之释放
    drop(sent);
    assert!(
        !history_user_texts(&history).contains(&"收口后到达".to_owned()),
        "零入史"
    );
    assert!(
        !sealed_user_texts(&events).contains(&"收口后到达".to_owned()),
        "零事件"
    );
    assert!(
        matches!(
            ack_rx.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Closed)
        ),
        "ack 随消息回退 drop（等待侧 Closed）"
    );
}

/// 正文边界（边界，参数化 5 形态）：`text` 为 `""` / 纯空白 / 换行 / NUL 与
/// emoji / 超长 → 密封事件 `Text.text` 与史内正文与入参逐字相等，事件序不受
/// 长度影响。
#[tokio::test]
async fn 补充说明正文零加工_五形态逐字保真() {
    let dir = tempdir("steer-text-boundary");
    let model = steer_tool_round(dir.path());
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let texts = [
        String::new(),
        "   ".to_owned(),
        "a\nb".to_owned(),
        "a\0b🚀".to_owned(),
        "字".repeat(1200),
    ];
    let expected = texts.clone();
    let mut ack_receivers = Vec::new();
    let mut messages = Vec::new();
    for text in texts {
        let (msg, ack_rx) = steer_msg(&text);
        messages.push(msg);
        ack_receivers.push(ack_rx);
    }
    model.push_stream_hook(Box::new(move || {
        for msg in messages {
            steer_tx.send(msg).expect("流式中投递");
        }
    }));

    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (events, history) = drive_loop_with_steers(&model, &turn, steer_rx).await;

    let sealed = sealed_user_texts(&events);
    assert_eq!(&sealed[1..], &expected[..], "密封事件正文逐字（零 trim）");
    let streamed = history_user_texts(&history);
    assert_eq!(&streamed[1..], &expected[..], "史内正文逐字（零截断）");
    for (index, mut ack_rx) in ack_receivers.into_iter().enumerate() {
        assert!(ack_rx.try_recv().is_ok(), "第 {index} 条 ack 可回");
    }
}

/// 跨边界不混序（边界，组合迭代 2 边界 × 3 条）：第一边界两条 + 第二边界一条
/// → 两次 drain 各自独立取净，事件与史依推入序追加，无一条被吞、无一条重复。
#[tokio::test]
async fn 跨边界不混序_各次drain独立取净() {
    let dir = tempdir("steer-two-boundaries");
    write_file(&dir.path().join("a.txt"), "内容甲");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_1",
            "read",
            serde_json::json!({ "path": "a.txt" }),
        )],
        vec![raw_tool_call(
            "tu_2",
            "read",
            serde_json::json!({ "path": "a.txt" }),
        )],
        vec![raw_text("三轮收口")],
    ]);
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let mut acks = Vec::new();
    let mut first_batch = Vec::new();
    for text in ["甲", "乙"] {
        let (msg, ack_rx) = steer_msg(text);
        first_batch.push(msg);
        acks.push(ack_rx);
    }
    let (third, third_ack) = steer_msg("丙");
    acks.push(third_ack);
    let tx_first = steer_tx.clone();
    model.push_stream_hook(Box::new(move || {
        for msg in first_batch {
            tx_first.send(msg).expect("第一边界投递");
        }
    }));
    model.push_stream_hook(Box::new(move || {
        steer_tx.send(third).expect("第二边界投递");
    }));

    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (events, history) = drive_loop_with_steers(&model, &turn, steer_rx).await;

    // 事件序：提问 →（tool1）→ 甲 → 乙 →（tool2）→ 丙；两次 drain 各自取净
    let expected = vec![
        turn.question.clone(),
        "甲".to_owned(),
        "乙".to_owned(),
        "丙".to_owned(),
    ];
    assert_eq!(
        sealed_user_texts(&events),
        expected,
        "事件依推入序（无吞项、无重复）"
    );
    assert_eq!(history_user_texts(&history), expected, "史依推入序");

    let tool_indexes: Vec<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, event)| {
            matches!(
                event,
                AgentEventKind::Message {
                    role: AgentMessageRole::Tool,
                    ..
                }
            )
        })
        .map(|(index, _)| index)
        .collect();
    assert_eq!(tool_indexes.len(), 2, "两轮各一条 tool 结果密封");
    let position_of = |text: &str| {
        events
            .iter()
            .position(|event| {
                matches!(
                    event,
                    AgentEventKind::Message { role: AgentMessageRole::User, blocks, .. }
                        if matches!(&blocks[0], agent::AgentBlock::Text { text: candidate, .. } if candidate == text)
                )
            })
            .expect("事件在场")
    };
    assert!(
        tool_indexes[0] < position_of("甲"),
        "第一批在首个工具结果之后"
    );
    assert!(
        position_of("乙") < tool_indexes[1],
        "第二批投递先于第二轮工具结果"
    );
    assert!(
        tool_indexes[1] < position_of("丙"),
        "第二边界项在第二轮工具结果之后"
    );
    for (index, mut ack_rx) in acks.into_iter().enumerate() {
        assert!(ack_rx.try_recv().is_ok(), "第 {index} 条 ack 可回");
    }
}

/// 一轮一命护栏（异常，AC-7）：含补充说明的整轮内 `RunStarted` 恰一条、
/// `TurnDone` 恰一条；user 密封事件 = 提问 1 条 + 补充说明 n 条（steer 不伪装成
/// 第二条提问）。
#[tokio::test]
async fn 一轮一命_单run_started单turn_done且提问恒一条() {
    let dir = tempdir("steer-one-turn-one-life");
    let model = steer_tool_round(dir.path());
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let (msg, mut ack_rx) = steer_msg("补充甲");
    let (msg_b, mut ack_rx_b) = steer_msg("补充乙");
    model.push_stream_hook(Box::new(move || {
        steer_tx.send(msg).expect("投递甲");
        steer_tx.send(msg_b).expect("投递乙");
    }));

    let turn = loop_turn(dir.path(), AgentPermissionMode::BypassPermissions);
    let (events, history) = drive_loop_with_steers(&model, &turn, steer_rx).await;

    let run_started = events
        .iter()
        .filter(|event| matches!(event, AgentEventKind::RunStarted { .. }))
        .count();
    let turn_done = events
        .iter()
        .filter(|event| matches!(event, AgentEventKind::TurnDone { .. }))
        .count();
    assert_eq!(run_started, 1, "恰一个 RunStarted");
    assert_eq!(turn_done, 1, "恰一个 TurnDone");
    let user_texts = sealed_user_texts(&events);
    assert_eq!(
        user_texts,
        vec![
            turn.question.clone(),
            "补充甲".to_owned(),
            "补充乙".to_owned()
        ],
        "提问 1 条 + 补充说明 2 条（不伪装成第二条提问）"
    );
    assert_eq!(
        history_user_texts(&history)
            .iter()
            .filter(|text| **text == turn.question)
            .count(),
        1,
        "史内提问恒一条"
    );
    assert!(ack_rx.try_recv().is_ok());
    assert!(ack_rx_b.try_recv().is_ok());
}

/// 不为 steer 开免裁特权（边界，`R5` 已知代价）：超水位史 + 在途补充说明 →
/// 防线按既有规则裁决（老工具结果照旧占位符替换、尾部追加照旧），无 steer
/// 专用分支。
#[tokio::test]
async fn 补充说明不享受防线免裁特权() {
    let dir = tempdir("steer-defense");
    let model = FakeModel::with_turns(vec![vec![raw_text("完成"), raw_final(usage(2, 2))]]);
    // 与既有 L2 用例同参数：标称窗 133_333 → 生效窗 79_999 → L2 水位 59_999
    let turn = loop_turn_with_defense(
        dir.path(),
        AgentPermissionMode::BypassPermissions,
        ContextDefense::resolve(Some(133_333)),
    );
    let (steer_tx, steer_rx) = mpsc::unbounded_channel::<agent::SteerMessage>();
    let (msg, mut ack_rx) = steer_msg("超水位时的补充说明");
    steer_tx.send(msg).expect("起点在途");
    let (_events, _history) =
        drive_loop_with_steers_and_history(&model, &turn, steer_rx, oversized_seed_history()).await;

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 1, "单轮单请求");
    let chat = &requests[0].chat_history;
    let placeholder = history_tool_result_text(chat, "tu_big").expect("tool_result 配对保留");
    assert!(
        placeholder.contains("[已剪裁]"),
        "防线照旧裁决（老工具结果占位符替换），实际: {placeholder}"
    );
    assert!(
        matches!(
            chat.last(),
            Some(Message::User { content })
                if matches!(&content[0], UserContent::Text(text) if text.text == "超水位时的补充说明")
        ),
        "补充说明照旧尾部追加（无 steer 专用豁免）"
    );
    assert_eq!(ack_rx.try_recv().expect("ack 已回"), ());
}

// ---------------------------------------------------------------------------
// 本变更：`ToolExec::Db` 分派臂（两 DB 只读工具经 `LoopTurn.db` 上下文执行）
//
// 装置：`tempfile` 真目录下真 `Store::open_global` / `open_workspace`（redb 单
// 进程单句柄）+ `DbContext::new`；不 mock policy / sandbox / protect / mount /
// tools —— AC-8「零介入」正是闸门不介入这一事实，替身化会让断言空转。
// ---------------------------------------------------------------------------

use std::sync::Arc as StdArc;

use crate::sdk::db_tool::DbContext;
use crate::sdk::mount::{DB_QUERY_TOOL, DB_TABLES_TOOL};

/// 双库执行上下文夹具（两库皆空库：分派与文案断言不依赖播种量）。
fn db_context_fixture(tag: &str) -> (tempfile::TempDir, DbContext) {
    let dir = tempdir(tag);
    let global = StdArc::new(
        store::Store::open_global(&dir.path().join("global.redb"))
            .unwrap_or_else(|error| panic!("打开全局库失败: {error}")),
    );
    let workspace = StdArc::new(
        store::Store::open_workspace(&dir.path().join("ws.redb"))
            .unwrap_or_else(|error| panic!("打开 workspace 库失败: {error}")),
    );
    (dir, DbContext::new(global, workspace))
}

/// 七工具 + 两 DB 名的注入底座（change / explore 两臂的共同形状）。
fn db_injections() -> agent::SessionInjections {
    let mut names: Vec<String> = TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect();
    names.push(DB_TABLES_TOOL.to_owned());
    names.push(DB_QUERY_TOOL.to_owned());
    agent::SessionInjections {
        preamble: None,
        tools: Some(names),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    }
}

/// 正向：`db_tables` 与 `db_query` 各一条 → 恰一条 tool_result、`is_error ==
/// false`、内容为合法完整 JSON、零 `SystemNotice`、续轮照常收敛。
#[tokio::test]
async fn db分派两工具到执行体且结果非错误() {
    struct Case {
        tool: &'static str,
        input: serde_json::Value,
        check: fn(&serde_json::Value) -> bool,
        tag: &'static str,
    }
    let cases = [
        Case {
            tool: DB_TABLES_TOOL,
            input: serde_json::json!({}),
            check: |payload| payload.as_array().is_some_and(|rows| rows.len() == 17),
            tag: "表清单为 17 行数组（user 4 + workspace 13）",
        },
        Case {
            tool: DB_QUERY_TOOL,
            input: serde_json::json!({"table": "phase", "select": ["id", "phase"]}),
            check: |payload| {
                payload.get("total").is_some()
                    && payload.get("matched").is_some()
                    && payload.get("returned").is_some()
                    && payload
                        .get("records")
                        .and_then(|records| records.as_array())
                        .is_some()
            },
            tag: "取数结果为三元信封",
        },
    ];
    for Case {
        tool,
        input,
        check,
        tag,
    } in cases
    {
        let (dir, context) = db_context_fixture(&format!("db-dispatch-{tool}"));
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call("tu_db", tool, input)],
            vec![raw_text("已取数据")],
        ]);
        let turn = LoopTurn {
            injections: db_injections(),
            db: Some(context),
            ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
        };

        let events = drive_loop_turn(&model, turn).await;

        assert!(
            notices_of(&events).is_empty(),
            "{tool}: 分派路径零拒绝记因（成员校验 / policy / sandbox / protect 全放行）"
        );
        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "{tool}: 恰一条工具结果");
        assert_eq!(results[0].0, "tu_db", "{tool}: 与 tool_use 同 id 成对");
        assert!(!results[0].2, "{tool}: 执行体承接 → 非 is_error");
        let payload: serde_json::Value = serde_json::from_str(results[0].1)
            .unwrap_or_else(|error| panic!("{tool}: 结果为合法 JSON: {error}"));
        assert!(check(&payload), "{tool}: {tag}，实际: {payload}");
        assert!(
            results[0].1.len() <= crate::sdk::tools::MAX_RESULT_BYTES,
            "{tool}: 出口收口（结果 ≤ 50000 字节）"
        );

        // run 不中断：执行成功后续轮照常
        assert_eq!(sealed_messages(&events).len(), 2, "{tool}: 续轮不中断");
        let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
            panic!("应为 TurnDone");
        };
        assert!(!*is_error, "{tool}: 正常收敛");
    }
}

/// 正向（AC-8 三档）：`Default` / `AcceptEdits` / `BypassPermissions` 逐档对两
/// DB 工具零 `permission_denied`（Read 档恒放行，入参夹带 `path` 亦不改写）。
#[tokio::test]
async fn db两工具在三档下零拒绝记因() {
    for mode in [
        AgentPermissionMode::Default,
        AgentPermissionMode::AcceptEdits,
        AgentPermissionMode::BypassPermissions,
    ] {
        let (dir, context) = db_context_fixture(&format!("db-mode-{mode:?}"));
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call(
                "tu_guard",
                DB_TABLES_TOOL,
                // 夹带路径类字段：`input_path` 恒 None → 沙箱不改写、不拒绝
                serde_json::json!({
                    "table": "phase",
                    "path": ".dev-team/config.json",
                    "pattern": "**/*",
                }),
            )],
            vec![raw_text("已取数据")],
        ]);
        let turn = LoopTurn {
            injections: db_injections(),
            db: Some(context),
            ..loop_turn(dir.path(), mode)
        };

        let events = drive_loop_turn(&model, turn).await;

        let subtypes: Vec<&str> = notices_of(&events).iter().map(|(s, _)| *s).collect();
        assert!(
            !subtypes.contains(&"sandbox_denied"),
            "{mode:?}: 无沙箱拒绝（DB 工具无路径参数）"
        );
        assert!(
            !subtypes.contains(&"permission_denied"),
            "{mode:?}: 无保护闸拒绝（两工具不在拦截面）"
        );
        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "{mode:?}: 恰一条工具结果");
        assert!(!results[0].2, "{mode:?}: 执行体承接（非 is_error）");
        let payload: serde_json::Value =
            serde_json::from_str(results[0].1).expect("结果为合法 JSON");
        assert_eq!(payload["table"], serde_json::json!("phase"), "{mode:?}");
    }
}

/// 异常（AC-11）：`LoopTurn.db = None` + 名单含两 DB 名 → tool_result
/// `is_error == true` 且内容为「专用工具执行上下文未装配」；run 不中断、零 panic。
#[tokio::test]
async fn db上下文缺席以is_error回灌且run不中断() {
    for tool in [DB_TABLES_TOOL, DB_QUERY_TOOL] {
        let dir = tempdir(&format!("db-no-ctx-{tool}"));
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call(
                "tu_noctx",
                tool,
                serde_json::json!({"table": "phase"}),
            )],
            vec![raw_text("已按缺席继续")],
        ]);
        let turn = LoopTurn {
            injections: db_injections(),
            db: None,
            ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
        };

        let events = drive_loop_turn(&model, turn).await;

        assert!(
            notices_of(&events).is_empty(),
            "{tool}: 上下文缺席不走拒绝形态（非成员校验 / policy 拒绝）"
        );
        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "{tool}: 恰一条工具结果");
        assert_eq!(results[0].0, "tu_noctx", "{tool}: 同 id 回灌");
        assert!(results[0].2, "{tool}: 缺席以 is_error 回灌");
        assert_eq!(
            results[0].1, "专用工具执行上下文未装配",
            "{tool}: 记因即恢复指引（与 explore / archi 专用工具同文案）"
        );

        // run 不中断
        assert_eq!(
            sealed_messages(&events).len(),
            2,
            "{tool}: 缺席回灌后续轮不中断"
        );
        let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
            panic!("应为 TurnDone");
        };
        assert!(!*is_error, "{tool}: 正常收敛");
    }
}

/// 异常（AC-11）：名单不含两 DB 工具（debug 形态 `tools: None` / archi 形态）
/// 而模型发起 `db_query` → `SystemNotice{subtype:"tool_unavailable"}` +
/// `is_error` 回灌，run 不中断；内容为成员校验记因（可见执行体未被触达）。
#[tokio::test]
async fn 未下发会话调用db工具被成员校验拒绝且零执行() {
    let mut archi_names: Vec<String> = TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect();
    archi_names.push(crate::sdk::mount::ARCHI_DETAIL_TOOL.to_owned());
    archi_names.push(crate::sdk::mount::ARCHI_SEARCH_TOOL.to_owned());
    archi_names.push(crate::sdk::mount::ARCHI_RESOLVE_TOOL.to_owned());
    let absent = [
        ("debug", agent::SessionInjections::default()),
        (
            "archi",
            agent::SessionInjections {
                preamble: None,
                tools: Some(archi_names),
                finish: None,
                ask: None,
                protect: None,
                before_done: None,
            },
        ),
    ];
    for (tag, injections) in absent {
        let (dir, context) = db_context_fixture(&format!("db-unavailable-{tag}"));
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call(
                "tu_ghost",
                DB_QUERY_TOOL,
                serde_json::json!({"table": "phase"}),
            )],
            vec![raw_text("已按拒绝继续")],
        ]);
        // 上下文在场：若执行体被触达，结果必为查询信封 JSON，故「内容 == 成员
        // 校验记因」即零调用的行为证据
        let turn = LoopTurn {
            injections,
            db: Some(context),
            ..loop_turn(dir.path(), AgentPermissionMode::Default)
        };

        let events = drive_loop_turn(&model, turn).await;

        let notices = notices_of(&events);
        assert_eq!(notices.len(), 1, "{tag}: 恰一次拒绝记因");
        assert_eq!(
            notices[0].0, "tool_unavailable",
            "{tag}: 成员校验先于 policy"
        );
        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "{tag}: 恰一条工具结果");
        assert!(results[0].2, "{tag}: 拒绝结果 is_error");
        assert_eq!(
            results[0].1,
            format!("工具不在本轮下发面: {DB_QUERY_TOOL}"),
            "{tag}: 内容即成员校验记因（执行体零调用）"
        );
        assert!(
            serde_json::from_str::<serde_json::Value>(results[0].1).is_err(),
            "{tag}: 结果非 JSON（执行体未被触达）"
        );

        // run 不中断：拒绝后续轮照常收敛
        assert_eq!(sealed_messages(&events).len(), 2, "{tag}: 拒绝后续轮不中断");
        let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
            panic!("应为 TurnDone");
        };
        assert!(!*is_error, "{tag}: 正常收敛");
    }
}

/// 异常 / 边界：执行体 `Err` 串（未知字段 / 未知 op）以 `is_error` 回灌，内容为
/// 自纠文案且长度 ≤ L1 硬墙（出口收口不二次触发）。
#[tokio::test]
async fn db执行体err串以is_error回灌且长度不超硬墙() {
    let (dir, context) = db_context_fixture("db-err");
    for (index, input) in [
        serde_json::json!({"table": "phase", "where": [{"field": "change_id", "op": "=", "value": "x"}]}),
        serde_json::json!({"table": "phase", "where": [{"field": "phase", "op": "contains", "value": "x"}]}),
    ]
    .into_iter()
    .enumerate()
    {
        let call = format!("tu_err_{index}");
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call(&call, DB_QUERY_TOOL, input)],
            vec![raw_text("已按文案自纠")],
        ]);
        let turn = LoopTurn {
            injections: db_injections(),
            db: Some(context.clone()),
            ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
        };

        let events = drive_loop_turn(&model, turn).await;

        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "恰一条工具结果");
        assert_eq!(results[0].0, call, "同 id 回灌");
        assert!(results[0].2, "执行体 Err → is_error");
        assert!(
            results[0].1.contains("候选") || results[0].1.contains("词表"),
            "内容为自纠文案: {}",
            results[0].1
        );
        assert!(
            !results[0].1.contains("已截断：单结果超"),
            "收口未二次触发（文案本身短于硬墙）"
        );
        assert!(results[0].1.len() <= crate::sdk::tools::MAX_RESULT_BYTES);
        assert_eq!(sealed_messages(&events).len(), 2, "Err 回灌后续轮不中断");
    }
}

// ---------------------------------------------------------------------------
// effort 旁路载荷：请求侧形状（AC-4 / AC-5 loop 半边）
//
// 载荷已由 `sdk/effort.rs` shaping 完毕，loop 只落位（`additional_params =
// turn.effort_params.clone()`）；与 `web_search` 的 `provider_tool(..)` 按
// rig 的按键合并共存，两键互不覆盖。
// ---------------------------------------------------------------------------

/// 携 effort 旁路载荷（与可选 `web_search` 开关）的轮参数（其余面同基线）。
fn effort_turn(cwd: &Path, effort_params: Option<serde_json::Value>, web_search: bool) -> LoopTurn {
    LoopTurn {
        effort_params,
        web_search,
        ..loop_turn(cwd, AgentPermissionMode::BypassPermissions)
    }
}

/// 单轮请求捕获（一轮假流 → 恰一条请求）。
async fn single_request(
    tag: &str,
    effort_params: Option<serde_json::Value>,
    web_search: bool,
) -> CompletionRequest {
    let dir = tempdir(tag);
    let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
    let turn = effort_turn(dir.path(), effort_params, web_search);
    let handle = RunHandle::default();

    let _events = drive_loop(&model, &turn, &handle).await;

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 1, "一轮假流恰一次请求");
    requests.into_iter().next().expect("请求在场")
}

#[tokio::test]
async fn openai形载荷原样落additional_params且顶层恰一键() {
    let payload = serde_json::json!({ "reasoning_effort": "max" });
    let request = single_request("effort-openai", Some(payload.clone()), false).await;

    let params = request
        .additional_params
        .as_ref()
        .expect("载荷在场 ⇒ additional_params 在场");
    assert_eq!(params, &payload, "additional_params 深等于该对象");
    assert_eq!(
        params.as_object().expect("顶层为对象").len(),
        1,
        "顶层键数恰 1（loop 零加工、零多余键）"
    );
}

#[tokio::test]
async fn anthropic形载荷原样落additional_params且嵌套各一键() {
    let payload = serde_json::json!({ "output_config": { "effort": "max" } });
    let request = single_request("effort-anthropic", Some(payload.clone()), false).await;

    let params = request
        .additional_params
        .as_ref()
        .expect("载荷在场 ⇒ additional_params 在场");
    assert_eq!(params, &payload, "嵌套载荷原样透传");
    let outer = params.as_object().expect("顶层为对象");
    assert_eq!(outer.len(), 1, "外层键数恰 1");
    assert_eq!(
        outer["output_config"]
            .as_object()
            .expect("内层为对象")
            .len(),
        1,
        "内层键数恰 1"
    );
}

#[tokio::test]
async fn 载荷缺席时additional_params恒none且其余请求字段与基线一致() {
    let request = single_request("effort-absent", None, false).await;

    assert!(
        request.additional_params.is_none(),
        "留空零痕迹：additional_params 恒 None，实际: {:?}",
        request.additional_params
    );
    assert!(request.model.is_none(), "model 不覆写");
    assert!(request.temperature.is_none());
    assert!(request.max_tokens.is_none());
    assert!(request.tool_choice.is_none());
    assert!(request.output_schema.is_none());
    assert!(request.documents.is_empty());
}

#[tokio::test]
async fn 空对象载荷不被归一为none且原样落位() {
    let request = single_request("effort-empty-object", Some(serde_json::json!({})), false).await;

    assert_eq!(
        request.additional_params,
        Some(serde_json::json!({})),
        "loop 零判定：不做「空对象归一为 None」（归一职责在 shaping 单点）"
    );
}

#[tokio::test]
async fn effort与web_search同开两键共存互不覆盖() {
    let payload = serde_json::json!({ "output_config": { "effort": "max" } });
    let request = single_request("effort-with-search", Some(payload), true).await;

    let params = request
        .additional_params
        .as_ref()
        .expect("两载荷同开 ⇒ additional_params 在场");
    assert_eq!(
        params["output_config"],
        serde_json::json!({ "effort": "max" }),
        "effort 载荷键不被 provider_tool 覆盖"
    );
    assert_eq!(
        params["tools"],
        serde_json::json!([
            { "type": "web_search_20250305", "name": "web_search", "max_uses": 5 }
        ]),
        "tools 键深等于既有「一项三键」形态（服务端工具面零变化）"
    );
    assert_eq!(
        params.as_object().expect("顶层为对象").len(),
        2,
        "顶层恰两键（effort 键 + tools 键）"
    );
}

#[tokio::test]
async fn effort在场web_search关时仅effort键在场() {
    let payload = serde_json::json!({ "reasoning_effort": "low" });
    let request = single_request("effort-no-search", Some(payload), false).await;

    let params = request
        .additional_params
        .as_ref()
        .expect("载荷在场 ⇒ additional_params 在场");
    assert_eq!(
        params,
        &serde_json::json!({ "reasoning_effort": "low" }),
        "工具关：仅 effort 键，无 tools 键"
    );
    assert!(
        params.get("tools").is_none(),
        "web_search=false ⇒ 不挂 provider tool，实际: {params}"
    );
}

#[tokio::test]
async fn effort缺席web_search开时仅tools键在场() {
    let request = single_request("search-no-effort", None, true).await;

    let params = request
        .additional_params
        .as_ref()
        .expect("工具开 ⇒ additional_params 在场");
    assert_eq!(
        params.as_object().expect("顶层为对象").len(),
        1,
        "顶层恰一键（无 effort 空壳）"
    );
    assert!(
        params.get("output_config").is_none() && params.get("reasoning_effort").is_none(),
        "effort 缺席不落空键，实际: {params}"
    );
    assert_eq!(
        params["tools"],
        serde_json::json!([
            { "type": "web_search_20250305", "name": "web_search", "max_uses": 5 }
        ]),
        "既有 web_search 用例口径不回归"
    );
}

#[tokio::test]
async fn 两键合并次序无关_顶层键序不作判据() {
    let payload = serde_json::json!({ "output_config": { "effort": "max" } });
    let request = single_request("effort-merge-order", Some(payload.clone()), true).await;
    let params = request
        .additional_params
        .as_ref()
        .expect("两载荷同开 ⇒ additional_params 在场");

    // 两种书写次序合成的期望对象（serde_json 对象比较与键序无关）
    let effort_first = serde_json::json!({
        "output_config": { "effort": "max" },
        "tools": [{ "type": "web_search_20250305", "name": "web_search", "max_uses": 5 }],
    });
    let tools_first = serde_json::json!({
        "tools": [{ "type": "web_search_20250305", "name": "web_search", "max_uses": 5 }],
        "output_config": { "effort": "max" },
    });
    assert_eq!(effort_first, tools_first, "期望对象两序等价（键序非判据）");
    assert_eq!(params, &effort_first, "合并结果深等于两键共存形态");
}

#[tokio::test]
async fn 两轮会话每轮请求均携同一载荷不累积不改写() {
    let dir = tempdir("effort-two-rounds");
    write_file(&dir.path().join("README.md"), "你好工作区");
    let payload = serde_json::json!({ "reasoning_effort": "max" });
    let model = FakeModel::with_turns(vec![
        vec![
            raw_text("先读文件"),
            raw_tool_call("tu_1", "read", serde_json::json!({ "path": "README.md" })),
            raw_final(usage(5, 6)),
        ],
        vec![raw_text("文件内容已确认"), raw_final(usage(7, 8))],
    ]);
    let handle = RunHandle::default();

    let _events = drive_loop(
        &model,
        &effort_turn(dir.path(), Some(payload.clone()), false),
        &handle,
    )
    .await;

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 2, "工具轮回灌后续跑 ⇒ 两次请求");
    for (index, request) in requests.iter().enumerate() {
        assert_eq!(
            request.additional_params.as_ref(),
            Some(&payload),
            "第 {} 轮请求均携同一载荷（turn 级 clone，跨轮不累积、不改写）",
            index + 1
        );
    }
}

// ===========================================================================
// 本变更：收口前钩子（`BeforeDoneHook` 挂在自然收敛支，先于 `TurnDone`）
// ===========================================================================

/// 装配收口前钩子的轮参数（archi 会话口径）：钩子由 runner 按
/// `SessionInjections.before_done` 档位铸造，测试直注同一实现。
fn loop_turn_with_before_done(cwd: &Path, mode: AgentPermissionMode) -> LoopTurn {
    LoopTurn {
        before_done: Some(Arc::new(crate::sdk::preclose::ArchiPreclose::new())),
        ..loop_turn(cwd, mode)
    }
}

/// 落一份单元素模型（`App` 包根 + `App.Auth` 模块，后者认领 `src/auth/`）。
fn write_archi_model(cwd: &Path) {
    let root = foundation::layout::archi_models_rel_dir();
    write_file(
        &cwd.join(format!("{root}/App.toml")),
        concat!("[element.\"App\"]\n", "kind = \"package\"\n"),
    );
    write_file(
        &cwd.join(format!("{root}/App/Auth.toml")),
        concat!(
            "[element.\"App.Auth\"]\n",
            "kind = \"module\"\n",
            "path = [\"./src/auth/\"]\n",
        ),
    );
}

/// notice 在事件流中的索引（未发出即 `None`）。
fn notice_index(events: &[AgentEventKind], subtype: &str) -> Option<usize> {
    events.iter().position(|event| {
        matches!(event, AgentEventKind::SystemNotice { subtype: actual, .. } if actual == subtype)
    })
}

/// 正向：文本收口一轮且本轮写过架构模型（T1 命中）→ `archi_preclose` notice 索引 <
/// `TurnDone` 索引，且恰一条 notice。
#[tokio::test]
async fn 自然收敛支自检notice先于turn_done() {
    let dir = tempdir("preclose-order");
    write_archi_model(dir.path());
    let model_path = dir
        .path()
        .join(format!(
            "{}/App/Core.toml",
            foundation::layout::archi_models_rel_dir()
        ))
        .to_string_lossy()
        .into_owned();
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_model",
                "write",
                serde_json::json!({
                    "path": model_path,
                    "content": "[element.\"App.Core\"]\nkind = \"module\"\n"
                }),
            ),
            raw_final(usage(3, 3)),
        ],
        vec![raw_text("模型已补"), raw_final(usage(4, 4))],
    ]);
    let events = drive_loop(
        &model,
        &loop_turn_with_before_done(dir.path(), AgentPermissionMode::BypassPermissions),
        &RunHandle::default(),
    )
    .await;

    let notices = notices_of(&events);
    assert_eq!(notices.len(), 1, "恰一条 notice，实际: {notices:?}");
    assert_eq!(notices[0].0, "archi_preclose");
    let notice_at = notice_index(&events, "archi_preclose").expect("notice 在场");
    let done_at = events
        .iter()
        .position(|event| matches!(event, AgentEventKind::TurnDone { .. }))
        .expect("TurnDone 在场");
    assert!(notice_at < done_at, "自检 notice 先于 TurnDone");
    assert_eq!(done_at, events.len() - 1, "TurnDone 仍为最后一事件");
}

/// 边界：纯问答（零写入且盘面未变）→ 零 notice（只留引擎日志）。
#[tokio::test]
async fn 纯问答零notice() {
    let dir = tempdir("preclose-quiet");
    write_archi_model(dir.path());
    let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
    let events = drive_loop(
        &model,
        &loop_turn_with_before_done(dir.path(), AgentPermissionMode::BypassPermissions),
        &RunHandle::default(),
    )
    .await;
    assert_eq!(
        notice_index(&events, "archi_preclose"),
        None,
        "零写入即零 notice"
    );
    assert_eq!(notice_index(&events, "archi_preclose_skipped"), None);
}

/// 边界：T1 跨轮累积——第 1 轮写模型、第 2 轮纯文本收口 → 仍发 notice（局部量在
/// `'continuation` 循环之外）。
#[tokio::test]
async fn t1标记跨轮累积() {
    let dir = tempdir("preclose-cumulative");
    write_archi_model(dir.path());
    let model_path = dir
        .path()
        .join(format!(
            "{}/App/Core.toml",
            foundation::layout::archi_models_rel_dir()
        ))
        .to_string_lossy()
        .into_owned();
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_model",
                "write",
                serde_json::json!({
                    "path": model_path,
                    "content": "[element.\"App.Core\"]\nkind = \"module\"\n"
                }),
            ),
            raw_final(usage(2, 2)),
        ],
        vec![
            raw_tool_call("tu_read", "read", serde_json::json!({ "path": "AGENT.md" })),
            raw_final(usage(2, 2)),
        ],
        vec![raw_text("完成"), raw_final(usage(2, 2))],
    ]);
    let events = drive_loop(
        &model,
        &loop_turn_with_before_done(dir.path(), AgentPermissionMode::BypassPermissions),
        &RunHandle::default(),
    )
    .await;
    let notice_at = notice_index(&events, "archi_preclose").expect("跨轮累积后仍发 notice");
    let done_at = events
        .iter()
        .position(|event| matches!(event, AgentEventKind::TurnDone { .. }))
        .expect("TurnDone 在场");
    assert!(notice_at < done_at);
}

/// 异常：截断终局不是自然收敛 → 零 notice（五个出口一律不挂自检）。
#[tokio::test]
async fn 非自然收敛出口零notice() {
    let dir = tempdir("preclose-other-exit");
    write_archi_model(dir.path());
    let model = FakeModel::with_turns(vec![vec![
        raw_text("半截"),
        raw_final_with_reason(FinishReason::Length, usage(2, 2)),
    ]]);
    let events = drive_loop(
        &model,
        &loop_turn_with_before_done(dir.path(), AgentPermissionMode::BypassPermissions),
        &RunHandle::default(),
    )
    .await;
    assert_eq!(
        notice_index(&events, "archi_preclose"),
        None,
        "截断终局零 notice"
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, AgentEventKind::TurnDone { .. })),
        "TurnDone 形态不变"
    );
}

/// 异常：`stop_requested` 先置位 → 零 notice（停止出口不合成 `TurnDone`，
/// 既有语义不变）。
#[tokio::test]
async fn 停止先置位出口零notice() {
    let dir = tempdir("preclose-stop-exit");
    write_archi_model(dir.path());
    let model = FakeModel::with_turns(vec![vec![raw_text("不会到达的流")]]);
    let handle = RunHandle::default();
    handle.request_stop();

    let events = drive_loop(
        &model,
        &loop_turn_with_before_done(dir.path(), AgentPermissionMode::BypassPermissions),
        &handle,
    )
    .await;

    assert_eq!(
        notice_index(&events, "archi_preclose"),
        None,
        "停止出口零 notice"
    );
    assert_eq!(model.captured_requests().len(), 0, "停止先置位不发起请求");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, AgentEventKind::TurnDone { .. })),
        "停止路径不合成 TurnDone（既有语义不变）"
    );
}

/// 边界：`pause_turn` 连续到顶 → 零 notice（capped 出口先于自检挂点收口）。
#[tokio::test]
async fn pause_turn到顶出口零notice() {
    let dir = tempdir("preclose-capped-exit");
    write_archi_model(dir.path());
    let turns: Vec<Vec<MockStreamEvent>> = (0..6)
        .map(|index| {
            vec![
                raw_text(&format!("第 {index} 段")),
                raw_pause_turn(usage(1, 1)),
            ]
        })
        .collect();
    let model = FakeModel::with_turns(turns);
    let turn = LoopTurn {
        web_search: true,
        ..loop_turn_with_before_done(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop(&model, &turn, &RunHandle::default()).await;

    assert_eq!(
        notice_index(&events, "archi_preclose"),
        None,
        "到顶出口零 notice"
    );
    assert_eq!(
        continuation_counts(&events, "pause_turn_capped"),
        vec![5],
        "到顶留痕照常（capped 一条）"
    );
    let AgentEventKind::TurnDone { subtype, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success", "到顶按 stop 语义成功收敛");
}

/// 异常：`api_error` 重试耗尽 → 零 notice（失败出口先于钩子挂点），`TurnDone`
/// 形态不变。
#[tokio::test]
async fn api_error出口零notice() {
    let dir = tempdir("preclose-api-error-exit");
    write_archi_model(dir.path());
    let model = FakeModel::failing("连接被重置");
    let turn = LoopTurn {
        before_done: Some(Arc::new(crate::sdk::preclose::ArchiPreclose::new())),
        ..loop_turn_with_fast_io(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop(&model, &turn, &RunHandle::default()).await;

    assert_eq!(
        notice_index(&events, "archi_preclose"),
        None,
        "失败出口零 notice"
    );
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "api_error", "失败成因不变");
    assert!(*is_error, "失败收敛 is_error=true");
}

/// 边界：空 choice 正常收敛出口 → 零 notice（空轮收敛先于自检挂点）。
#[tokio::test]
async fn 空choice出口零notice() {
    let dir = tempdir("preclose-empty-choice-exit");
    write_archi_model(dir.path());
    let model = FakeModel::with_turns(vec![vec![raw_final(usage(2, 3))]]);

    let events = drive_loop(
        &model,
        &loop_turn_with_before_done(dir.path(), AgentPermissionMode::BypassPermissions),
        &RunHandle::default(),
    )
    .await;

    assert_eq!(
        notice_index(&events, "archi_preclose"),
        None,
        "空 choice 出口零 notice"
    );
    let AgentEventKind::TurnDone {
        subtype, is_error, ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success", "空轮以正常收敛防死循环");
    assert!(!*is_error);
}

/// 正向：自检 notice 不改变收口形态——`TurnDone` 的 subtype / is_error /
/// num_turns / usage 在两行（成功带 notice / 失败无 notice）逐字与改造前一致。
#[tokio::test]
async fn turn_done收口形态不因自检改变() {
    // 成功行：T1 命中（写过模型）→ notice 在场，TurnDone 四字段逐字。
    let dir = tempdir("preclose-done-shape-success");
    write_archi_model(dir.path());
    let model_path = dir
        .path()
        .join(format!(
            "{}/App/Core.toml",
            foundation::layout::archi_models_rel_dir()
        ))
        .to_string_lossy()
        .into_owned();
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_model",
                "write",
                serde_json::json!({
                    "path": model_path,
                    "content": "[element.\"App.Core\"]\nkind = \"module\"\n"
                }),
            ),
            raw_final(usage(3, 3)),
        ],
        vec![raw_text("模型已补"), raw_final(usage(4, 4))],
    ]);
    let events = drive_loop(
        &model,
        &loop_turn_with_before_done(dir.path(), AgentPermissionMode::BypassPermissions),
        &RunHandle::default(),
    )
    .await;
    assert!(
        notice_index(&events, "archi_preclose").is_some(),
        "成功行 notice 在场"
    );
    let AgentEventKind::TurnDone {
        subtype,
        is_error,
        num_turns,
        cost_usd,
        usage: done_usage,
        ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "success");
    assert!(!*is_error);
    assert_eq!(*num_turns, Some(2), "两轮驱动");
    assert_eq!(*cost_usd, None, "cost 恒 None");
    assert_eq!(
        done_usage["input_tokens"],
        serde_json::json!(7),
        "usage 按轮累加（3 + 4）"
    );
    assert_eq!(done_usage["output_tokens"], serde_json::json!(7));
    assert_eq!(
        done_usage["requests"].as_array().map(Vec::len),
        Some(2),
        "两请求各一条 usage 样本"
    );

    // 失败行：api_error → usage 无统计记录即缺省 null，其余四字段逐字。
    let dir = tempdir("preclose-done-shape-failure");
    write_archi_model(dir.path());
    let model = FakeModel::failing("连接被重置");
    let turn = LoopTurn {
        before_done: Some(Arc::new(crate::sdk::preclose::ArchiPreclose::new())),
        ..loop_turn_with_fast_io(dir.path(), AgentPermissionMode::BypassPermissions)
    };
    let events = drive_loop(&model, &turn, &RunHandle::default()).await;
    let AgentEventKind::TurnDone {
        subtype,
        is_error,
        num_turns,
        cost_usd,
        usage: done_usage,
        ..
    } = turn_done_of(&events)
    else {
        panic!("应为 TurnDone");
    };
    assert_eq!(subtype, "api_error");
    assert!(*is_error);
    assert_eq!(*num_turns, Some(1));
    assert_eq!(*cost_usd, None);
    assert_eq!(
        *done_usage,
        serde_json::Value::Null,
        "无统计记录时 usage 缺省 null"
    );
}

/// 边界：钩子装配取显式档位——change 相位会话（`tools` 含 `archi_check` 但
/// `injections.before_done = None`）零 notice（不误命中 `turn.archi` / 工具名）。
#[tokio::test]
async fn 未装配钩子的会话即便有archi工具也零notice() {
    let dir = tempdir("preclose-change-session");
    write_archi_model(dir.path());
    let model_path = dir
        .path()
        .join(format!(
            "{}/App/Core.toml",
            foundation::layout::archi_models_rel_dir()
        ))
        .to_string_lossy()
        .into_owned();
    let turn = LoopTurn {
        injections: agent::SessionInjections {
            preamble: None,
            tools: Some(vec![
                "read".to_owned(),
                "write".to_owned(),
                crate::sdk::mount::ARCHI_CHECK_TOOL.to_owned(),
            ]),
            ..agent::SessionInjections::default()
        },
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_model",
                "write",
                serde_json::json!({
                    "path": model_path,
                    "content": "[element.\"App.Core\"]\nkind = \"module\"\n"
                }),
            ),
            raw_final(usage(2, 2)),
        ],
        vec![raw_text("完成"), raw_final(usage(2, 2))],
    ]);
    let events = drive_loop(&model, &turn, &RunHandle::default()).await;
    assert_eq!(
        notice_index(&events, "archi_preclose"),
        None,
        "未装配 before_done 钩子即零 notice（判据是显式档位，非工具名旁证）"
    );
}

/// 边界：零请求增量——自检不追加请求（预录流脚本帧数的消耗与改造前相同：三轮脚本
/// 三轮请求），且 `TurnDone` 的 `num_turns` 仍按真实轮数上报。
#[tokio::test]
async fn 自检不追加请求() {
    let dir = tempdir("preclose-no-request");
    write_archi_model(dir.path());
    let model_path = dir
        .path()
        .join(format!(
            "{}/App/Core.toml",
            foundation::layout::archi_models_rel_dir()
        ))
        .to_string_lossy()
        .into_owned();
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_model",
                "write",
                serde_json::json!({
                    "path": model_path,
                    "content": "[element.\"App.Core\"]\nkind = \"module\"\n"
                }),
            ),
            raw_final(usage(2, 2)),
        ],
        vec![raw_text("完成"), raw_final(usage(2, 2))],
    ]);
    let events = drive_loop(
        &model,
        &loop_turn_with_before_done(dir.path(), AgentPermissionMode::BypassPermissions),
        &RunHandle::default(),
    )
    .await;
    assert_eq!(
        model.captured_requests().len(),
        2,
        "两次模型请求（自检零请求增量）"
    );
    assert!(notice_index(&events, "archi_preclose").is_some());
    turn_done_of(&events);
}

/// 组合：相位锁拒绝的模型写入（放行路径未达）→ 钩子的 T1 不置位，且盘面未变
/// ⇒ T1 / T2 皆假 ⇒ 零 notice（不误命中）。
#[tokio::test]
async fn 被拒的模型写入不置位t1() {
    let dir = tempdir("preclose-locked-write");
    write_archi_model(dir.path());
    let model_path = dir
        .path()
        .join(format!(
            "{}/App/Core.toml",
            foundation::layout::archi_models_rel_dir()
        ))
        .to_string_lossy()
        .into_owned();
    let lock = agent::SessionProtectRule {
        glob: format!("**/{}/**", foundation::layout::archi_models_rel_dir()),
        reason: "该路径受相位锁保护：%s（经 %t 工具）。不要改用其他命令或工具尝试绕过。".to_owned(),
    };
    let turn = LoopTurn {
        protect: crate::sdk::protect::ProtectRules::load(None).with_session(Some(vec![lock])),
        ..loop_turn_with_before_done(dir.path(), AgentPermissionMode::BypassPermissions)
    };
    let model = FakeModel::with_turns(vec![
        vec![
            raw_tool_call(
                "tu_locked",
                "write",
                serde_json::json!({
                    "path": model_path,
                    "content": "[element.\"App.Core\"]\nkind = \"module\"\n"
                }),
            ),
            raw_final(usage(2, 2)),
        ],
        vec![raw_text("完成"), raw_final(usage(2, 2))],
    ]);
    let events = drive_loop(&model, &turn, &RunHandle::default()).await;
    assert_eq!(
        notice_index(&events, "archi_preclose"),
        None,
        "被拒写入不置位 T1、盘面未变 ⇒ 零 notice"
    );
    assert!(
        !dir.path()
            .join(format!(
                "{}/App/Core.toml",
                foundation::layout::archi_models_rel_dir()
            ))
            .exists(),
        "写入被保护闸拦下（文件未落盘）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`ToolExec::Config` 分派臂（`LoopTurn.config` 上下文）
//
// 装置复用：`FakeModel` + `drive_loop_turn` + `tool_results_of` / `notices_of` /
// `turn_done_of`；盘面取真实 tempdir + 真实 `ConfigContext::new`（上下文缺席形态
// 以 `None` 直构），不 mock 执行体。
// ---------------------------------------------------------------------------

use crate::sdk::config_propose::{ConfigContext, PROPOSE_CONFIG_TOOL};

/// 配置来源注入底座（六名清单，与 compose 的 config 臂同形）。
fn config_injections() -> agent::SessionInjections {
    agent::SessionInjections {
        preamble: None,
        tools: Some(
            ["read", "grep", "glob", "ls", "bash", PROPOSE_CONFIG_TOOL]
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
        ),
        finish: None,
        ask: None,
        protect: None,
        before_done: None,
    }
}

/// 配置盘面 fixture：root 下落一份有差异空间的配置。
fn config_fixture(tag: &str) -> tempfile::TempDir {
    let dir = tempdir(tag);
    write_workspace_config(dir.path(), serde_json::json!({"context": "盘面上下文"}));
    dir
}

/// 正向：`config = Some` + 模型调 `propose_config({})` → 恰一条 tool_result、
/// 非错误、内容为合法 JSON 四键。
#[tokio::test]
async fn config分派到执行体且只读模式输出四键() {
    let dir = config_fixture("config-dispatch-read");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_config",
            PROPOSE_CONFIG_TOOL,
            serde_json::json!({}),
        )],
        vec![raw_text("已取盘面")],
    ]);
    let turn = LoopTurn {
        injections: config_injections(),
        config: Some(ConfigContext::new(dir.path().to_path_buf())),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    assert!(notices_of(&events).is_empty(), "只读面零拒绝记因");
    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1, "恰一条工具结果");
    assert_eq!(results[0].0, "tu_config", "同 id 回灌");
    assert!(!results[0].2, "执行体承接（非 error）");
    let payload: serde_json::Value = serde_json::from_str(results[0].1).expect("内容为合法 JSON");
    let mut keys: Vec<&str> = payload
        .as_object()
        .expect("输出恒对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, vec!["candidate", "changes", "current", "summary"]);
    assert_eq!(payload["candidate"], serde_json::Value::Null, "只读模式");
    assert_eq!(
        payload["current"]["context"],
        serde_json::json!("盘面上下文")
    );
}

/// 正向：校验模式一条 → 结果非 error、`candidate` 非 null、`changes` 非空
///（执行体承接，loop 零二次加工）。
#[tokio::test]
async fn config分派校验模式结果不被loop二次加工() {
    let dir = config_fixture("config-dispatch-validate");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_config_validate",
            PROPOSE_CONFIG_TOOL,
            serde_json::json!({"candidate": {"context": "新上下文"}}),
        )],
        vec![raw_text("已校验")],
    ]);
    let turn = LoopTurn {
        injections: config_injections(),
        config: Some(ConfigContext::new(dir.path().to_path_buf())),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1);
    assert!(!results[0].2, "校验成功非 error");
    let payload: serde_json::Value = serde_json::from_str(results[0].1).expect("内容为 JSON");
    assert_ne!(
        payload["candidate"],
        serde_json::Value::Null,
        "校验模式候选非 null"
    );
    assert!(
        payload["changes"]
            .as_array()
            .is_some_and(|changes| !changes.is_empty()),
        "上下文差异非空，实际 {}",
        payload["changes"]
    );
}

/// 边界（矩阵 3 档）：三档 permission mode 逐档 → 零 permission_denied、零
/// sandbox_denied、结果非 error（Read 档 + 无路径参数双证）。
#[tokio::test]
async fn config三档权限逐档放行() {
    for mode in [
        AgentPermissionMode::Default,
        AgentPermissionMode::AcceptEdits,
        AgentPermissionMode::BypassPermissions,
    ] {
        let dir = config_fixture("config-permission");
        let model = FakeModel::with_turns(vec![
            vec![raw_tool_call(
                "tu_config_perm",
                PROPOSE_CONFIG_TOOL,
                serde_json::json!({}),
            )],
            vec![raw_text("继续")],
        ]);
        let turn = LoopTurn {
            injections: config_injections(),
            config: Some(ConfigContext::new(dir.path().to_path_buf())),
            ..loop_turn(dir.path(), mode)
        };

        let events = drive_loop_turn(&model, turn).await;

        let subtypes: Vec<&str> = notices_of(&events).iter().map(|(s, _)| *s).collect();
        assert!(
            !subtypes.contains(&"permission_denied"),
            "{mode:?}: 零权限拒绝"
        );
        assert!(
            !subtypes.contains(&"sandbox_denied"),
            "{mode:?}: 零沙箱拒绝"
        );
        let results = tool_results_of(&events);
        assert_eq!(results.len(), 1, "{mode:?}: 恰一条结果");
        assert!(!results[0].2, "{mode:?}: 执行体承接");
    }
}

/// 边界：候选含顶层未知键 `path` → 沙箱不改写、不拒绝（与 `tools_test` /
/// `config_propose_test` 三面同证）。
#[tokio::test]
async fn config候选内path键不被沙箱改写() {
    let dir = config_fixture("config-sandbox");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_config_path",
            PROPOSE_CONFIG_TOOL,
            serde_json::json!({"candidate": {"path": "../escape/a.ts"}}),
        )],
        vec![raw_text("继续")],
    ]);
    let turn = LoopTurn {
        injections: config_injections(),
        config: Some(ConfigContext::new(dir.path().to_path_buf())),
        ..loop_turn(dir.path(), AgentPermissionMode::Default)
    };

    let events = drive_loop_turn(&model, turn).await;

    let subtypes: Vec<&str> = notices_of(&events).iter().map(|(s, _)| *s).collect();
    assert!(
        !subtypes.contains(&"sandbox_denied"),
        "候选内的 path 不入沙箱"
    );
    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1);
    assert!(!results[0].2, "沙箱零拦截");
    let payload: serde_json::Value = serde_json::from_str(results[0].1).expect("内容为 JSON");
    assert_eq!(
        payload["candidate"]["path"],
        serde_json::json!("../escape/a.ts"),
        "数据键原文保留（零改写）"
    );
}

/// 异常：`config = None` + 名单含提案工具 → `is_error == true`、内容逐字「专用工具
/// 执行上下文未装配」、同 id 回灌；run 不中断（续轮照常收口）。
#[tokio::test]
async fn config上下文缺席以is_error回灌且run不中断() {
    let dir = config_fixture("config-missing-context");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_config_none",
            PROPOSE_CONFIG_TOOL,
            serde_json::json!({}),
        )],
        vec![raw_text("收到失败，继续")],
    ]);
    let turn = LoopTurn {
        injections: config_injections(),
        config: None,
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1, "恰一条结果");
    assert_eq!(results[0].0, "tu_config_none", "同 id 回灌");
    assert!(results[0].2, "上下文缺席必须 is_error");
    assert_eq!(results[0].1, "专用工具执行上下文未装配", "文案逐字");
    let AgentEventKind::TurnDone { is_error, .. } = turn_done_of(&events) else {
        panic!("应为 TurnDone");
    };
    assert!(!*is_error, "run 不中断（续轮照常收口）");
}

/// 异常：执行体 `Err`（脏候选）→ `is_error == true`、内容为诊断原文、零
/// `SystemNotice`、run 不中断。
#[tokio::test]
async fn config执行体err以诊断原文回灌零notice() {
    let dir = config_fixture("config-exec-error");
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_config_dirty",
            PROPOSE_CONFIG_TOOL,
            serde_json::json!({"candidate": {"tests": [{"root": "pkg", "framework": "jest2"}]}}),
        )],
        vec![raw_text("按诊断修正")],
    ]);
    let turn = LoopTurn {
        injections: config_injections(),
        config: Some(ConfigContext::new(dir.path().to_path_buf())),
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    assert!(notices_of(&events).is_empty(), "执行体失败零 SystemNotice");
    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1);
    assert!(results[0].2, "脏候选必须 is_error");
    assert!(
        results[0].1.contains("重新提交完整候选"),
        "内容为诊断原文（含修正指引），实际 {}",
        results[0].1
    );
    assert!(
        results[0].1.contains("tests[0].framework"),
        "逐条 path 在案，实际 {}",
        results[0].1
    );
}

/// 边界：上下文缺席且工具名不在名字清单 → 落成员校验拒绝（既有面），不进 Config 臂。
#[tokio::test]
async fn config工具名不在清单落成员校验拒绝() {
    let dir = config_fixture("config-not-listed");
    let mut names: Vec<String> = TOOL_NAMES.iter().map(|name| (*name).to_owned()).collect();
    names.push(DB_TABLES_TOOL.to_owned());
    names.push(DB_QUERY_TOOL.to_owned());
    let model = FakeModel::with_turns(vec![
        vec![raw_tool_call(
            "tu_config_unlisted",
            PROPOSE_CONFIG_TOOL,
            serde_json::json!({}),
        )],
        vec![raw_text("继续")],
    ]);
    let turn = LoopTurn {
        injections: agent::SessionInjections {
            preamble: None,
            tools: Some(names),
            finish: None,
            ask: None,
            protect: None,
            before_done: None,
        },
        config: None,
        ..loop_turn(dir.path(), AgentPermissionMode::BypassPermissions)
    };

    let events = drive_loop_turn(&model, turn).await;

    let results = tool_results_of(&events);
    assert_eq!(results.len(), 1);
    assert!(results[0].2, "矩阵外工具 is_error");
    assert_eq!(
        results[0].1,
        format!("工具不在本轮下发面: {PROPOSE_CONFIG_TOOL}"),
        "落既有成员校验拒绝文案（不进 Config 臂的「未装配」分支）"
    );
}

// ---------------------------------------------------------------------------
// 本变更：`loop::run` 实发 `request.tools` 与 `tool_surface` 投影的等价锚
//（AC-2 / AC-3 / AC-5：两面逐项三字段逐字节相同、项数与次序相同）
// ---------------------------------------------------------------------------

/// provenance 矩阵（四臂 + 兜底 + change 各 role；与 `compose_test` 同型）。
const SURFACE_MATRIX: &[(&str, Option<&str>)] = &[
    ("explore", None),
    ("archi", None),
    ("config", None),
    ("debug", None),
    ("change", Some("chg/dev-design/executor/1")),
    ("change", Some("chg/dev-design/evaluator/1")),
    ("change", Some("chg/implement/decision/1")),
    ("change", Some("chg/implement/executor/1")),
    ("change", Some("chg/code-review/evaluator/1")),
];

/// 投影（等价锚左臂）：crate 根 `tool_surface` 现算面。
fn projection_of(
    provenance: &agent::SessionProvenance,
    prompt: &str,
) -> Vec<agent::SessionToolInfo> {
    crate::tool_surface(provenance, prompt).expect("tool_surface 投影应成功")
}

/// 由投影反推本轮注入面（注入面是装置夹具；被测面是 `loop::run` 的请求组装）。
///
/// 名字清单取投影名去掉两位协议追加项（`ask_user_question` / `finish_step`），
/// `ask` / `finish` 位按其在场置位——`finish` 档位由 `source_ref` 的 role 段判定
/// （evaluator / decision 两档，其余位 `None`）。
fn injections_from_surface(
    provenance: &agent::SessionProvenance,
    tools: &[agent::SessionToolInfo],
) -> agent::SessionInjections {
    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool.name.as_str())
        .filter(|name| *name != "ask_user_question" && *name != "finish_step")
        .collect();
    let role = provenance
        .source_ref
        .as_deref()
        .and_then(|source_ref| source_ref.split('/').rev().nth(1));
    let finish = match role {
        Some("evaluator") => Some(agent::FinishSpec::EvaluatorChecklist),
        Some("decision") => Some(agent::FinishSpec::Decision),
        _ => None,
    };
    let ask = tools
        .iter()
        .any(|tool| tool.name == "ask_user_question")
        .then_some(agent::AskMode::Generic);
    agent::SessionInjections {
        preamble: None,
        tools: Some(names.iter().map(|name| (*name).to_owned()).collect()),
        finish,
        ask,
        protect: None,
        before_done: None,
    }
}

/// 携投影同源注入面 + 指定 prompt 的轮参数（`question` 即投影的 prompt 入参）。
fn loop_turn_for_surface(
    cwd: &Path,
    provenance: &agent::SessionProvenance,
    prompt: &str,
    web_search: bool,
) -> LoopTurn {
    let tools = projection_of(provenance, prompt);
    LoopTurn {
        question: prompt.to_owned(),
        injections: injections_from_surface(provenance, &tools),
        web_search,
        ..loop_turn(cwd, AgentPermissionMode::BypassPermissions)
    }
}

/// `FakeModel` 捕获的 `request.tools` 三字段序列（项数 / 项序 / 原文）。
fn request_triples(model: &FakeModel) -> Vec<(String, String, serde_json::Value)> {
    let requests = model.captured_requests();
    assert_eq!(requests.len(), 1, "单轮恰一次模型请求");
    requests[0]
        .tools
        .iter()
        .map(|definition| {
            (
                definition.name.clone(),
                definition.description.clone(),
                definition.parameters.clone(),
            )
        })
        .collect()
}

/// 投影的三字段序列（`request.tools` 的等价对照面）。
fn projection_triples(
    provenance: &agent::SessionProvenance,
    prompt: &str,
) -> Vec<(String, String, serde_json::Value)> {
    projection_of(provenance, prompt)
        .into_iter()
        .map(|tool| (tool.name, tool.description, tool.parameters))
        .collect()
}

/// 正向（参数化 provenance × prompt）：`loop::run` 实发 `request.tools` 与
/// `tool_surface` 投影逐项三字段逐字节相同、项数与次序相同（`RunStarted.tools`
/// 上报面同源）。
#[tokio::test]
async fn loop_run实发request_tools与tool_surface投影等价锚() {
    let dir = tempdir("surface-equivalence");
    let checklist_prompt = finish_prompt();
    let prompts: [&str; 2] = ["", checklist_prompt.as_str()];

    for (source, source_ref) in SURFACE_MATRIX {
        let provenance = agent::SessionProvenance {
            source: (*source).to_owned(),
            source_ref: source_ref.map(str::to_owned),
        };
        for prompt in prompts {
            let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
            let turn = loop_turn_for_surface(dir.path(), &provenance, prompt, false);

            let events = drive_loop_turn(&model, turn).await;

            let projected = projection_triples(&provenance, prompt);
            assert_eq!(
                request_triples(&model),
                projected,
                "request.tools 与投影逐项三字段逐字节相同（{source} / {source_ref:?} / {prompt:?}）"
            );
            let dispatched: Vec<String> =
                projected.iter().map(|(name, _, _)| name.clone()).collect();
            assert_eq!(
                run_started_tools(&events),
                dispatched,
                "RunStarted.tools 与投影名字序一致（项数与次序相同）"
            );
        }
    }
}

/// 边界（AC-2 + AC-5）：`web_search` 开时服务端工具落 `additional_params.tools`，
/// 客户端 `request.tools` 与投影均无 `web_search` 且两者逐字节相同。
#[tokio::test]
async fn loop_run等价锚_web_search开启时request_tools与投影仍逐字节相同() {
    let dir = tempdir("surface-equivalence-web-search");
    let provenance = agent::SessionProvenance {
        source: "archi".to_owned(),
        source_ref: None,
    };
    let model = FakeModel::with_turns(vec![vec![raw_text("好"), raw_final(usage(1, 1))]]);
    let turn = loop_turn_for_surface(dir.path(), &provenance, "", true);

    let events = drive_loop_turn(&model, turn).await;

    let requests = model.captured_requests();
    assert_eq!(requests.len(), 1, "单轮恰一次模型请求");
    let params = requests[0]
        .additional_params
        .as_ref()
        .expect("web_search 开：additional_params 在场");
    assert_eq!(
        params["tools"],
        serde_json::json!([
            { "type": "web_search_20250305", "name": "web_search", "max_uses": 5 }
        ]),
        "服务端工具落 additional_params.tools 恰一项"
    );

    let projected = projection_triples(&provenance, "");
    assert_eq!(
        request_triples(&model),
        projected,
        "request.tools 与投影逐字节相同（服务端工具不改写客户端工具面）"
    );
    assert!(
        projected.iter().all(|(name, _, _)| name != "web_search"),
        "投影无 web_search 项"
    );
    let dispatched = run_started_tools(&events);
    assert!(
        dispatched.iter().all(|name| name != "web_search"),
        "RunStarted.tools 无 web_search 项"
    );
}
