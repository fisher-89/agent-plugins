use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agent::{KernelOutput, PromptQueue, SessionCtx, SessionRef, TurnOutcome};
use orchestration::port::{
    BoxTurnFuture, RunEventSink, WorkerAgentPort, WorkerTurnOutcome, WorkerTurnRequest,
};
use orchestration::state::RunUpdate;
use orchestration::transcript::final_assistant_text;

use crate::compose::ComposedTurn;

/// WorkerAgent 会话执行器：绑定组合 turn + run 事件出口 + 运行中排队 prompt 表。
/// 轮收口为软停止（排队打断）且队首在场时，同一 worker 以 Continue 续跑下一轮，
/// walker 只看到最终一轮的收口结果（step 节点全程 running）。
pub struct KernelWorkerPort {
    composed: Arc<ComposedTurn>,
    sink: Arc<dyn RunEventSink>,
    queue: Arc<PromptQueue>,
}

impl KernelWorkerPort {
    /// 组合根装配（命令层以 run 作用域一次 compose_turn 后注入）；未注入共享
    /// 排队表时为私有空表（无排队续跑，行为等同旧形态）。
    pub fn new(composed: ComposedTurn, sink: Arc<dyn RunEventSink>) -> Self {
        Self {
            composed: Arc::new(composed),
            sink,
            queue: Arc::new(PromptQueue::new()),
        }
    }

    /// 注入进程级排队表（与 `agent_queue_prompt` 命令共用同一张表）：轮间续跑
    /// 从该表取队首。
    pub fn with_prompt_queue(mut self, queue: Arc<PromptQueue>) -> Self {
        self.queue = queue;
        self
    }
}

impl WorkerAgentPort for KernelWorkerPort {
    fn run(&self, turn: WorkerTurnRequest) -> BoxTurnFuture {
        let composed = Arc::clone(&self.composed);
        let sink = Arc::clone(&self.sink);
        let queue = Arc::clone(&self.queue);
        Box::pin(async move { execute(composed, sink, queue, turn).await })
    }
}

/// 一轮会话执行全流程（含排队续跑循环）：首次以 `continue_session` 定会话引用，
/// 后续续跑恒同一会话（Continue）；仅当上一轮以**软停止**收口且排队表有队首时
/// 续跑，否则关闭排队表并返回本轮结果。
async fn execute(
    composed: Arc<ComposedTurn>,
    sink: Arc<dyn RunEventSink>,
    queue: Arc<PromptQueue>,
    turn: WorkerTurnRequest,
) -> Result<WorkerTurnOutcome, String> {
    let ctx = SessionCtx {
        workspace_root: PathBuf::from(&turn.root),
        permission_mode: turn.permission,
        model_level: turn.model_level,
    };
    let transcript: Arc<Mutex<Vec<agent::AgentEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let mut session = match turn.continue_session {
        None => SessionRef::New,
        Some(id) => SessionRef::Continue { id },
    };
    let mut prompt = turn.prompt;
    loop {
        let running = composed.begin(session, prompt, ctx.clone(), turn.provenance.clone())?;
        let session_id = running.session_id.clone();
        // 会话开跑即激活排队表（空队列在收口时除名；运行期间的入队只有已激活
        // 会话能成功）
        queue.activate(&session_id);
        let collected = Arc::clone(&transcript);
        let event_sink = Arc::clone(&sink);
        let emit_session = session_id.clone();
        let outcome: TurnOutcome = running
            .drive(move |output| match output {
                KernelOutput::Observation(event) => {
                    // 增量（token 级 delta）只走会话订阅面，不进 run 变更通知：通知是
                    // 失效信号，前端收一条即重查整个统一视图（含全部产物），逐 token
                    // 广播会把重查放大到事件粒度
                    if !event.kind.is_sealed() {
                        return;
                    }
                    // 密封事件累积（提取器输入全集，跨续跑轮累计）
                    collected
                        .lock()
                        .expect("转录累积锁不可中毒")
                        .push(event.clone());
                    event_sink.emit(RunUpdate::SessionEvent {
                        session_id: emit_session.clone(),
                        event,
                    });
                }
                KernelOutput::TurnFinished(_) => {}
            })
            .await;
        // 续跑判据：软停止（排队消息打断）或以 Completed 自然收口且队列有队首
        // （软停止在步边界竞态中未被观测到）——两者都视为「运行中发来新消息」，
        // 开下一轮；Failed / 硬 Stopped 不续跑，直接关闭排队表。
        let continue_ok =
            outcome.soft_stopped || outcome.status == agent::AgentRunStatus::Completed;
        if continue_ok {
            if let Some(next_prompt) = queue.next_or_close(&session_id) {
                session = SessionRef::Continue { id: session_id };
                prompt = next_prompt;
                continue;
            }
        }
        queue.close(&session_id);
        let transcript = transcript.lock().expect("转录累积锁不可中毒").clone();
        let finalized = orchestration::transcript::finish_payload(&transcript);
        return Ok(WorkerTurnOutcome {
            session_id,
            status: outcome.status,
            final_message: final_assistant_text(&transcript),
            transcript,
            finalized,
        });
    }
}

#[cfg(test)]
#[path = "worker_test.rs"]
mod worker_test;
