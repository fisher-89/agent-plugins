#![cfg_attr(test, allow(non_snake_case))]

mod ask;
mod event;
mod kernel;
mod port;
mod queue;
mod runner;
mod session;
mod state;
mod steer;
mod stream;
mod usage;

pub use ask::AskRegistry;
pub use event::{
    AgentBlock, AgentCitation, AgentDelta, AgentEvent, AgentEventKind, AgentMessageRole,
    WebSearchSource,
};
pub use kernel::{KernelOutput, RunningTurn, SessionKernel, StopRegistry, TurnRequest};
pub use port::{SessionQuery, SessionSink, TurnOutcome};
pub use queue::PromptQueue;
pub use runner::{
    AgentPermissionMode, AgentRunStatus, AgentRunner, AgentSession, AgentStartError, AskMode,
    BeforeDoneSpec, FinishSpec, ModelLevel, RunHandle, SessionCtx, SessionInjections, SessionOpen,
    SessionProtectRule, SessionRef, TurnQuestion,
};
pub use session::{
    new_session_id, NewSessionRow, SessionPage, SessionPreambleInfo, SessionProvenance, SessionRow,
    SessionStats, SessionSummary, SessionToolInfo, TurnSummary,
};
pub use state::{AgentRunState, RunStateMachine};
pub use steer::{SteerMessage, SteerRegistry};
pub use stream::{
    SessionStreamItem, SessionStreamRecvError, SessionStreamRegistry, SessionStreamSubscription,
};
pub use usage::sum_usage_tokens;

#[cfg(test)]
mod ask_test;
#[cfg(test)]
mod event_test;
#[cfg(test)]
mod kernel_test;
#[cfg(test)]
mod lib_test;
#[cfg(test)]
mod port_test;
#[cfg(test)]
mod queue_test;
#[cfg(test)]
mod runner_test;
#[cfg(test)]
mod session_test;
#[cfg(test)]
mod state_test;
#[cfg(test)]
mod steer_test;
#[cfg(test)]
mod stream_test;
#[cfg(test)]
mod usage_test;
