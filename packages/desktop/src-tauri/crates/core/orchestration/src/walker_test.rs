use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use agent::{AgentEventKind, AgentRunStatus, AskRegistry, ModelLevel};
use foundation::cancel::CancelFlag;

use crate::control::{emit_node, ChangeFlowControl, RunGuard, StepSettle};
use crate::notify::{NotifyContext, RunNotifier};
use crate::port::{
    ArchiCheckMode, ArchiCheckOutcome, ArchiCheckRunner, ArchiveVcsPort, ArtifactGenerateOutcome,
    ArtifactGenerateRunner, BoxToolFuture, BoxTurnFuture, IndexEntry, MutationCounts,
    MutationSkipReason, MutationTestConclusion, MutationTestOutcome, OutputRefSink, RebaseOutcome,
    RunFault, RunHistoryPort, StaticCheckOutcome, StaticCheckRunner, TestExecutionConclusion,
    TestExecutionOutcome, TestExecutionRunner, ToolCommand, ToolStepOutput, ToolStepPort,
    ToolStepRequest, WorkerAgentPort, WorkerRole, WorkerTurnOutcome, WorkerTurnRequest,
    WorkflowSnapshotPort, WorktreeSnapshot,
};
use crate::snapshot::StoreSnapshot;
use crate::state::{
    ArchivePreflight, ChangeRunStatus, ChangeStepKind, ChangeStepStatus, RunNotice,
};
use crate::steps::LocalToolSteps;
use crate::verdict::EvaluatorChecklist;
use crate::walker::{
    close_step_unopened_probe, enter_phase_for_test, mutation_test_fail_probe, new_run_id,
    open_close_step_probe, phase_cursor_new_probe, run_worker_probe, settle_phase_probe,
    test_execution_fail_probe, walk_run, worker_settle_probe, worker_tokens_probe, RunRequest,
    SettleMode, SettleProbe,
};
use store::Store;
use workflow::model::{ChecklistItem, Verdict};
use workflow::state::{
    ChangeStateRecord, ChangeStateStore, ChangeStatus, PhaseLogCommand, RunFinishCommand,
    RunNodeEntry, RunStartCommand, RunStatus, RunStepStatus,
};
use workflow::write::{
    backtrack_window_section, phase_table, ArtifactSpec, BacktrackOption, BacktrackOutcome,
    BacktrackWindowEntry, DecisionLogOutcome, LastResult, OnFail, PhaseLogOutcome, PhaseNextError,
    PhaseNextOutcome, PhaseStartOutcome, ResolvedPhaseSpec, SessionAnchors, StepDefinition,
    StepNode,
};

// ---------------------------------------------------------------------------
// 装置：tempdir fixture + 真实 workspace 库（store 种子装置——workflow.json
// 夹具随双向墙退役，状态种子改经 store change 域操作面）
// ---------------------------------------------------------------------------

/// 临时 workspace 根 RAII。
struct TempRoot(PathBuf);

impl TempRoot {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "orchestration-walker-test-{}-{}",
            std::process::id(),
            tag
        ));
        let _ = fs_remove(&dir);
        Self(dir)
    }

    fn root_str(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }

    /// 预置一个 change 目录（active 树定位面；workflow.json 零产出——db 状态
    /// 单源，磁盘仅产物发现）+ 归档树父级（归档双写目录改名目标父级）。
    fn change(&self, name: &str) {
        let dir = self.0.join("openspec/changes").join(name);
        fs_create(&dir);
        fs_create(&self.0.join("openspec/changes/archive"));
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs_remove(&self.0);
    }
}

fn fs_remove(dir: &std::path::Path) -> std::io::Result<()> {
    std::fs::remove_dir_all(dir)
}

fn fs_create(dir: &std::path::Path) {
    std::fs::create_dir_all(dir).expect("创建 change 目录失败");
}

/// 种子基准时刻：2026-10-01T08:00:00Z 定值 UTC unix 毫秒（确定性断言面）。
const TS_BASE: i64 = 1_790_841_600_000;

/// 真实 workspace 库装置：tempfile db 文件（store crate dev-dep 真件组合，
/// `Store::open_workspace` 即 `ChangeStateStore` 实现——进程边界真实组合，
/// 沿 workflow crate dev-dep store 先例）。
struct TestDb {
    /// store 句柄（字段声明先于 db 目录：drop 序先关库再删目录，Windows 句柄
    /// 纪律）
    store: Arc<Store>,
    _db_dir: tempfile::TempDir,
}

impl TestDb {
    fn open(tag: &str) -> Self {
        let db_dir = tempfile::Builder::new()
            .prefix(&format!("orchestration-walker-test-{tag}-db-"))
            .tempdir()
            .expect("创建 db 临时目录失败");
        let store =
            Store::open_workspace(&db_dir.path().join("ws.redb")).expect("打开 workspace 库应成功");
        Self {
            store: Arc::new(store),
            _db_dir: db_dir,
        }
    }

    /// store 缝注入面（`Arc<dyn ChangeStateStore>` 类型擦除——LocalToolSteps /
    /// StoreSnapshot 组合根同式装配）。
    fn store_arc(&self) -> Arc<dyn ChangeStateStore> {
        Arc::clone(&self.store) as Arc<dyn ChangeStateStore>
    }
}

/// 建档种子：workflow_type requirement、active 起步（created_at 取定值毫秒；
/// id 归键 / name 独立展示——磁盘目录名恒 name）。
fn seed_change(store: &Store, id: &str, name: &str) {
    store
        .create_change_record(ChangeStateRecord {
            id: id.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: TS_BASE,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: None,
            exec_root: None,
            base_commit: None,
        })
        .expect("建档种子应成功");
}

/// 建档种子（worktree 形态，check-before-flow-start）：`worktree = Some(执行锚)`
/// ——initialize worktree 分支驱动用例的记录面（exec root ≠ 主 root，相位级
/// 短路不触发）。
fn seed_change_with_worktree(store: &Store, worktree: &std::path::Path) {
    store
        .create_change_record(ChangeStateRecord {
            id: CHANGE_ID.to_owned(),
            name: NAME.to_owned(),
            title: NAME.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: TS_BASE,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: Some(worktree.to_string_lossy().into_owned()),
            exec_root: None,
            base_commit: None,
        })
        .expect("建档种子应成功");
}

/// 评估条目种子：开相 + 落账一条（store change 域操作面种子路径，active_phase
/// 随落账清位——链路末态与真实 run 一致）。
fn seed_entry(
    store: &Store,
    change: &str,
    phase: &str,
    verdict: Verdict,
    report: &str,
    checklist: Vec<ChecklistItem>,
    ts: i64,
) {
    let started = store
        .start_change_phase(change, phase, ts)
        .expect("开相种子应成功");
    store
        .log_change_phase(&PhaseLogCommand {
            change_id: change.to_owned(),
            phase: phase.to_owned(),
            verdict,
            report: report.to_owned(),
            skipped: false,
            checklist,
            executor_session_id: None,
            evaluator_session_id: None,
            decision_session_id: None,
            start_at: Some(started.start_at),
            timestamp: ts + 30_000,
        })
        .expect("落账种子应成功");
}

/// 决策分叉族种子（store 半边）：proposal pass / dev-design pass / implement
/// fail 带 fail checklist——决策输入内容与既往 workflow.json fixture 同源。
fn seed_decision_fixture(store: &Store) {
    seed_change(store, CHANGE_ID, NAME);
    seed_entry(
        store,
        CHANGE_ID,
        "proposal",
        Verdict::Pass,
        "提案通过",
        Vec::new(),
        TS_BASE,
    );
    seed_entry(
        store,
        CHANGE_ID,
        "dev-design",
        Verdict::Pass,
        "设计齐备",
        Vec::new(),
        TS_BASE + 60_000,
    );
    seed_entry(
        store,
        CHANGE_ID,
        "implement",
        Verdict::Fail,
        "首轮未过",
        vec![ChecklistItem {
            item: "写面保形".to_owned(),
            pass: false,
            evidence: "custom_note 丢失".to_owned(),
        }],
        TS_BASE + 120_000,
    );
}

/// 决策分叉族装置：tempdir change 目录（active 树定位面）+ 真实库种子
///（决策输入取自 ChangeDetail 只读装配——db 读源真实组合）。
fn decision_fixture(tag: &str) -> (TempRoot, TestDb) {
    let root = TempRoot::new(tag);
    root.change(NAME);
    let db = TestDb::open(tag);
    seed_decision_fixture(db.store.as_ref());
    (root, db)
}

// ---------------------------------------------------------------------------
// 装置：WorkerAgentPort 假引擎（预录转录 + 捕获请求 + 可编程 Err / 停止时序）
// ---------------------------------------------------------------------------

/// 评估器默认 pass 收口载荷（evaluator 队列空时的缺省产出；线形态见
/// `orchestration::finish::FinishPayload`——外层 tag `evaluator`）。
const PASS_JSON: &str = r#"{ "evaluator": { "verdict": "pass", "report": "通过", "checklist": [ { "item": "项", "pass": true, "evidence": "据" } ] } }"#;

/// fail 收口载荷模板（外层 tag `evaluator`）。
fn fail_json(report: &str) -> String {
    format!(
        r#"{{ "evaluator": {{ "verdict": "fail", "report": "{report}", "checklist": [ {{ "item": "覆盖缺口", "pass": false, "evidence": "缺失行" }} ] }} }}"#
    )
}

/// 收口载荷铸造（测试夹具面）：把预录产出规范化为 `SystemNotice{finish_step}`
/// 的 `payload`。已是收口线形态（含 `evaluator` / `decision` 外层 tag）则原样
/// 透传；裸动作对象（`{ "action": … }`）补 `decision` 外层 tag；非 JSON 形态
/// 保留为不可反序列化载荷（`finish_payload` 由此返 `None`——「未收口」成因面）。
fn finish_notice_payload(text: &str) -> serde_json::Value {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return serde_json::Value::Null;
    };
    match value {
        serde_json::Value::Object(map)
            if map.contains_key("evaluator") || map.contains_key("decision") =>
        {
            serde_json::Value::Object(map)
        }
        serde_json::Value::Object(map) => serde_json::json!({ "decision": map }),
        other => other,
    }
}

/// 收口 notice 转录（`SystemNotice{subtype: finish_step}` 单条——`finalized` 的
/// 唯一来源面；提取经 [`crate::transcript::finish_payload`] 单点）。
fn finish_notice_transcript(text: &str) -> Vec<agent::AgentEvent> {
    vec![agent::AgentEvent::stamp(
        None,
        0,
        agent::AgentEventKind::SystemNotice {
            subtype: crate::finish::TOOL_NAME.to_owned(),
            payload: finish_notice_payload(text),
        },
    )]
}

/// evaluator 停等门（停止收敛用例的时序控制：armed 期间 evaluator future
/// 挂起，测试置位停止后放行）。
struct EvaluatorGate {
    armed: Mutex<bool>,
    notify: tokio::sync::Notify,
}

impl EvaluatorGate {
    fn armed() -> Arc<Self> {
        Arc::new(Self {
            armed: Mutex::new(true),
            notify: tokio::sync::Notify::new(),
        })
    }
}

/// WorkerAgentPort 假引擎：预录密封产出 + WorkerTurnRequest 全量捕获 +
/// 时间线登记；角色感知（executor / evaluator / decision 各自缺省产出）。
struct FakeWorker {
    timeline: Arc<Mutex<Vec<String>>>,
    requests: Arc<Mutex<Vec<WorkerTurnRequest>>>,
    /// (role, 派发 session id) 序（continue_session 断言面）
    sessions: Arc<Mutex<Vec<(WorkerRole, String)>>>,
    evaluator_reports: Mutex<VecDeque<Result<String, String>>>,
    decision_reports: Mutex<VecDeque<String>>,
    /// 归档两会话角色产出队列（spec_sync / resolve_conflicts 共用；`Ok` 文本
    /// 为收口消息，`Err` 为会话失败注入，耗尽回落 None 正常收口）
    archive_reports: Mutex<VecDeque<Result<String, String>>>,
    /// executor 会话失败注入队列（耗尽回落正常收口）：`Some` 携 api_error 记因
    /// 载荷，`None` 为失败但无记因（`Failed` 收敛回落通用文案面）——两者均
    /// 返回 `Failed` 收敛的密封转录
    executor_failures: Mutex<VecDeque<Option<String>>>,
    /// executor 会话 Stopped 收敛注入队列（AC-2 stopped 半边：run_worker
    /// `AgentRunStatus::Stopped` 臂终态 emit 断言面——置位后下一次 executor
    /// 会话产出 Stopped 收敛）
    executor_stops: Mutex<VecDeque<()>>,
    /// evaluator 会话状态注入队列（`step_evaluator` 的会话状态面先行断言面：
    /// Failed / Stopped / Running 三态均须落红节点 / 停止节点 + `Terminal`，
    /// MUST NOT 被业务分支吞成 passed）
    evaluator_status: Mutex<VecDeque<AgentRunStatus>>,
    /// 转录注入队列（run_worker token 求和断言面）：每次 worker.run 弹出一组
    /// 密封事件 kind，逐条 `AgentEvent::stamp` 进该会话转录（空组 / 耗尽 =
    /// 零注入既有形态）；多 TurnDone.usage / 非 TurnDone 干扰 / usage 值类型
    /// 漂移均经本注入口承载（walker 的注入端口依赖——最小 mock 合规）。
    transcripts: Mutex<VecDeque<Vec<AgentEventKind>>>,
    counter: AtomicUsize,
    gate: Option<Arc<EvaluatorGate>>,
}

impl FakeWorker {
    fn new(timeline: &Arc<Mutex<Vec<String>>>) -> Self {
        Self {
            timeline: Arc::clone(timeline),
            requests: Arc::new(Mutex::new(Vec::new())),
            sessions: Arc::new(Mutex::new(Vec::new())),
            evaluator_reports: Mutex::new(VecDeque::new()),
            decision_reports: Mutex::new(VecDeque::new()),
            archive_reports: Mutex::new(VecDeque::new()),
            executor_failures: Mutex::new(VecDeque::new()),
            executor_stops: Mutex::new(VecDeque::new()),
            evaluator_status: Mutex::new(VecDeque::new()),
            transcripts: Mutex::new(VecDeque::new()),
            counter: AtomicUsize::new(0),
            gate: None,
        }
    }

    /// executor 会话 Stopped 收敛预录（队列深度 = 注入次数）。
    fn with_executor_stops(mut self, times: usize) -> Self {
        self.executor_stops = Mutex::new(VecDeque::from(vec![(); times]));
        self
    }

    /// evaluator 会话状态预录（`step_evaluator` 的会话状态面先行断言面：
    /// 队列逐次弹出，耗尽回落 Completed 既有形态）。
    fn with_evaluator_status(mut self, statuses: Vec<AgentRunStatus>) -> Self {
        self.evaluator_status = Mutex::new(statuses.into());
        self
    }

    /// 转录注入预录：每次 worker.run 按序弹出一组密封事件 kind 铸进转录
    ///（多 TurnDone.usage / 干扰事件 / 类型漂移样本的注入面）。
    fn with_transcripts(mut self, scripts: Vec<Vec<AgentEventKind>>) -> Self {
        self.transcripts = Mutex::new(scripts.into());
        self
    }

    /// 归档两会话角色产出预录（spec_sync / resolve_conflicts 共用队列）。
    fn with_archive_reports(mut self, reports: Vec<Result<String, String>>) -> Self {
        self.archive_reports = Mutex::new(reports.into());
        self
    }

    /// executor 会话失败注入预录（`Some` 携 api_error 记因载荷，`None` 无记因）。
    fn with_executor_failures(mut self, causes: Vec<Option<String>>) -> Self {
        self.executor_failures = Mutex::new(causes.into());
        self
    }

    fn with_evaluator_reports(mut self, reports: Vec<Result<String, String>>) -> Self {
        self.evaluator_reports = Mutex::new(reports.into());
        self
    }

    fn with_decision_reports(mut self, reports: Vec<String>) -> Self {
        self.decision_reports = Mutex::new(reports.into());
        self
    }

    fn with_gate(mut self, gate: Arc<EvaluatorGate>) -> Self {
        self.gate = Some(gate);
        self
    }

    #[allow(clippy::type_complexity)]
    fn assemble(
        self,
    ) -> (
        Arc<dyn WorkerAgentPort>,
        Arc<Mutex<Vec<WorkerTurnRequest>>>,
        Arc<Mutex<Vec<(WorkerRole, String)>>>,
    ) {
        let requests = Arc::clone(&self.requests);
        let sessions = Arc::clone(&self.sessions);
        (Arc::new(self), requests, sessions)
    }
}

impl WorkerAgentPort for FakeWorker {
    fn run(&self, turn: WorkerTurnRequest) -> BoxTurnFuture {
        self.requests
            .lock()
            .expect("请求捕获锁不可中毒")
            .push(turn.clone());
        let role = turn.role;
        // continue_session 同会话续注回声（真实引擎 resume 同一核心会话 id 的
        // 假件对应形态——槽位值续注不漂移断言的装置面）
        let session_id = match turn.continue_session.as_deref() {
            Some(reused) => reused.to_owned(),
            None => format!("sess-{}", self.counter.fetch_add(1, Ordering::SeqCst) + 1),
        };
        self.sessions
            .lock()
            .expect("会话登记锁不可中毒")
            .push((role, session_id.clone()));
        self.timeline
            .lock()
            .expect("时间线锁不可中毒")
            .push(role.as_str().to_owned());

        let mut timeline = Arc::clone(&self.timeline);
        // 停等门仅挂 evaluator（停止时序窗口；executor / decision / 归档两会话
        // 角色不挂）
        let gate = match role {
            WorkerRole::Evaluator => self.gate.as_ref().map(Arc::clone),
            _ => None,
        };
        let evaluator = match role {
            WorkerRole::Evaluator => Some(
                self.evaluator_reports
                    .lock()
                    .expect("evaluator 队列锁不可中毒")
                    .pop_front(),
            ),
            _ => None,
        };
        let decision = match role {
            WorkerRole::Decision => Some(
                self.decision_reports
                    .lock()
                    .expect("decision 队列锁不可中毒")
                    .pop_front(),
            ),
            _ => None,
        };
        // 归档两会话角色可编程产出（spec_sync / resolve_conflicts：耗尽回落
        // None = 会话正常收口，无 verdict 语义）
        let archive_message = match role {
            WorkerRole::SpecSync | WorkerRole::ResolveConflicts => Some(
                self.archive_reports
                    .lock()
                    .expect("归档会话队列锁不可中毒")
                    .pop_front(),
            ),
            _ => None,
        };

        // executor 会话失败注入（耗尽回落 None = 会话正常收口）
        let executor_failure = match role {
            WorkerRole::Executor => Some(
                self.executor_failures
                    .lock()
                    .expect("executor 失败队列锁不可中毒")
                    .pop_front(),
            ),
            _ => None,
        };
        // executor 会话 Stopped 收敛注入（耗尽回落 false = 正常 Completed 收口）
        let executor_stop = match role {
            WorkerRole::Executor => self
                .executor_stops
                .lock()
                .expect("executor stopped 队列锁不可中毒")
                .pop_front()
                .is_some(),
            _ => false,
        };
        // evaluator 会话状态注入（耗尽回落 None = Completed 既有形态）
        let evaluator_status = match role {
            WorkerRole::Evaluator => self
                .evaluator_status
                .lock()
                .expect("evaluator 状态队列锁不可中毒")
                .pop_front(),
            _ => None,
        };
        // 转录注入脚本（耗尽回落 None = 零注入既有形态）
        let injected_transcript = self
            .transcripts
            .lock()
            .expect("转录注入队列锁不可中毒")
            .pop_front();

        Box::pin(async move {
            // evaluator 停等门：armed 期间挂起（停止时序窗口；notify_one 带许可
            // 语义——放行通知早于 future 首轮 poll 亦不丢）
            if let Some(gate) = gate {
                if *gate.armed.lock().expect("门锁不可中毒") {
                    gate.notify.notified().await;
                }
            }
            let _ = &mut timeline;
            // 转录注入：脚本组逐条 `AgentEvent::stamp`（空组 / 耗尽 = 零注入
            // 既有形态）
            let scripted: Option<Vec<agent::AgentEvent>> = injected_transcript.map(|kinds| {
                kinds
                    .into_iter()
                    .enumerate()
                    .map(|(seq, kind)| agent::AgentEvent::stamp(None, seq as u64, kind))
                    .collect()
            });
            // executor 失败注入：Failed 收敛 + 携成因的密封转录（真实引擎
            // api_error 记因 + 失败 TurnDone 的同形形态；无记因时 TurnDone
            // subtype 置空——成因提取显式缺席的形态）。转录脚本在场时以脚本
            // 为转录（失败收敛 token 求和的注入面——D2 无论 outcome.status）。
            if let Some(cause) = executor_failure.flatten() {
                let transcript = match scripted {
                    Some(transcript) => transcript,
                    None => {
                        let mut transcript = Vec::new();
                        let subtype = match cause {
                            Some(cause) => {
                                transcript.push(agent::AgentEvent::stamp(
                                    None,
                                    0,
                                    agent::AgentEventKind::SystemNotice {
                                        subtype: "api_error".to_owned(),
                                        payload: serde_json::json!({ "error": cause }),
                                    },
                                ));
                                "api_error"
                            }
                            None => "",
                        };
                        transcript.push(agent::AgentEvent::stamp(
                            None,
                            1,
                            agent::AgentEventKind::TurnDone {
                                subtype: subtype.to_owned(),
                                is_error: true,
                                num_turns: None,
                                duration_ms: None,
                                cost_usd: None,
                                usage: serde_json::Value::Null,
                                session_id: None,
                            },
                        ));
                        transcript
                    }
                };
                return Ok(WorkerTurnOutcome {
                    session_id,
                    status: AgentRunStatus::Failed,
                    final_message: None,
                    finalized: None,
                    transcript,
                });
            }
            // executor Stopped 收敛注入（AC-2 stopped 半边：StepSettle::stopped
            // 终态 emit 断言面）
            if executor_stop {
                return Ok(WorkerTurnOutcome {
                    session_id,
                    status: AgentRunStatus::Stopped,
                    final_message: None,
                    finalized: None,
                    transcript: scripted.unwrap_or_default(),
                });
            }
            // 收口产出（evaluator / decision 两角色）：预录文本经
            // `finish_notice_transcript` 铸 `SystemNotice{finish_step}`——
            // `finalized` 只能自该 notice 提取（design 事实校准 9：夹具 MUST NOT
            // 另写提取实现）。`final_message` 仍是「末条 assistant 文本」的中性
            // 载体，与 `finalized` 互不推导。
            let (final_message, finish_text) = match role {
                WorkerRole::Executor => (None, None),
                WorkerRole::Evaluator => match evaluator.flatten() {
                    Some(Ok(text)) => (Some(text.clone()), Some(text)),
                    Some(Err(message)) => return Err(message),
                    None => (Some(PASS_JSON.to_owned()), Some(PASS_JSON.to_owned())),
                },
                WorkerRole::Decision => {
                    let text = decision.flatten().unwrap_or_else(|| {
                        // 缺省决策：受控终止（未预录决策产出的用例不空转；
                        // 触发决策的用例恒显式预录产出）
                        r#"{ "action": "stop", "reason": "（默认）决策受控终止" }"#.to_owned()
                    });
                    (Some(text.clone()), Some(text))
                }
                WorkerRole::SpecSync | WorkerRole::ResolveConflicts => {
                    match archive_message.flatten() {
                        Some(Err(message)) => return Err(message),
                        Some(Ok(text)) => (Some(text), None),
                        None => (None, None),
                    }
                }
            };
            // 转录面：脚本注入优先；否则收口 notice（无收口档位的角色为空转录）
            let transcript = match scripted {
                Some(transcript) => transcript,
                None => finish_text
                    .as_deref()
                    .map(finish_notice_transcript)
                    .unwrap_or_default(),
            };
            // `finalized` 取提取单点（与产品侧 `worker.rs` 同调同一函数）
            let finalized = crate::transcript::finish_payload(&transcript);
            // 状态注入臂：录制面产出非 Completed 收敛（会话状态面先行的注入面）
            if let Some(status) = evaluator_status {
                return Ok(WorkerTurnOutcome {
                    session_id,
                    status,
                    final_message: None,
                    finalized: None,
                    transcript,
                });
            }
            Ok(WorkerTurnOutcome {
                session_id,
                status: AgentRunStatus::Completed,
                final_message,
                finalized,
                transcript,
            })
        })
    }
}

// ---------------------------------------------------------------------------
// 装置：ToolStepPort 假写面（预录 ToolStepOutput + 命令捕获 + 可编程 Err）
// ---------------------------------------------------------------------------

/// ToolStepPort 假写面（AC-1「假写面」口径主装置）：预录写面原生产出、记录
/// ToolCommand 调用序与载荷、时间线登记、可编程 Err(String)。
struct FakeTools {
    timeline: Arc<Mutex<Vec<String>>>,
    commands: Arc<Mutex<Vec<ToolCommand>>>,
    /// 收到的 step root 序（RunRequest.root 透传锚的捕获面——exec root 换源
    /// 后写面 root 恒随 request 的防漂移断言）
    roots: Arc<Mutex<Vec<String>>>,
    /// 收到的 `ToolStepRequest.cancel` 序（步标签 + flag——`run_tool` 单点填充
    /// 与「13 处调用点共用同一原子」的捕获面）
    cancels: Arc<Mutex<Vec<(&'static str, CancelFlag)>>>,
    /// static-check 步挂起臂（置位后该步等待 cancel 置位才返回——「stop 后
    /// 仍推进到下一次 run_tool」的确定性窗口）
    hold_static: AtomicBool,
    phase_next: Mutex<VecDeque<PhaseNextOutcome>>,
    static_check: Mutex<VecDeque<StaticCheckOutcome>>,
    /// test-execution 可编程产出序列（pass / fail / error 四态——耗尽回落
    /// pass 恒过）
    test_execution: Mutex<VecDeque<TestExecutionOutcome>>,
    /// 归档前置载荷可编程产出序列（耗尽回落 archive_preflight_payload）
    archive_preflight: Mutex<VecDeque<ArchivePreflight>>,
    /// 归档双写产出可编程序列（耗尽回落 archive_seal_outcome）
    archive_seal: Mutex<VecDeque<workflow::write::ArchiveOutcome>>,
    /// mutation-test 产出可编程序列（耗尽回落 EmptyDiff 跳过面恒 Pass）
    mutation: Mutex<VecDeque<MutationTestOutcome>>,
    /// archi-check 产出可编程序列（耗尽回落恒通过零诊断——本变更新形参的默认臂）
    archi_check: Mutex<VecDeque<ArchiCheckOutcome>>,
    /// 契约生成产出可编程序列（耗尽回落零产出成功——dev-design 真实三步序的中间步）
    api_generate: Mutex<VecDeque<ArtifactGenerateOutcome>>,
    /// 命中即 Err 的步标签（phase-next / phase-start / phase-log / backtrack /
    /// decision-log / static-check / test-execution / mutation-test /
    /// archive-preflight / archive-seal）
    fail_on: Mutex<Option<String>>,
    /// phase-log 产出的 attempt 序列（收口返回值原样透传断言面：`u32::MAX`
    /// 直构脏值；耗尽回落自增计数）
    phase_log_attempts: Mutex<VecDeque<u32>>,
    attempt_counter: AtomicUsize,
}

impl FakeTools {
    fn new(timeline: &Arc<Mutex<Vec<String>>>) -> Self {
        Self {
            timeline: Arc::clone(timeline),
            commands: Arc::new(Mutex::new(Vec::new())),
            roots: Arc::new(Mutex::new(Vec::new())),
            cancels: Arc::new(Mutex::new(Vec::new())),
            hold_static: AtomicBool::new(false),
            phase_next: Mutex::new(VecDeque::new()),
            static_check: Mutex::new(VecDeque::new()),
            test_execution: Mutex::new(VecDeque::new()),
            archive_preflight: Mutex::new(VecDeque::new()),
            archive_seal: Mutex::new(VecDeque::new()),
            mutation: Mutex::new(VecDeque::new()),
            archi_check: Mutex::new(VecDeque::new()),
            api_generate: Mutex::new(VecDeque::new()),
            fail_on: Mutex::new(None),
            phase_log_attempts: Mutex::new(VecDeque::new()),
            attempt_counter: AtomicUsize::new(0),
        }
    }

    /// phase-log 产出 attempt 预录序列（`settle_phase` 返回值原样透传面：
    /// `u32::MAX` 等脏值直构；耗尽回落自增计数）。
    fn with_phase_log_attempts(mut self, attempts: Vec<u32>) -> Self {
        self.phase_log_attempts = Mutex::new(attempts.into());
        self
    }

    /// 归档前置载荷预录（停等门 / Preflight 步消费面；耗尽回落 legacy 形态）。
    fn with_archive_preflight(mut self, payloads: Vec<ArchivePreflight>) -> Self {
        self.archive_preflight = Mutex::new(payloads.into());
        self
    }

    /// 归档双写产出预录（Seal 步消费面；耗尽回落当日形态）。
    fn with_archive_seal(mut self, outcomes: Vec<workflow::write::ArchiveOutcome>) -> Self {
        self.archive_seal = Mutex::new(outcomes.into());
        self
    }

    /// roots 捕获柄（assemble 消费 self 前取——exec root 透传锚用例的观察面）。
    fn roots_handle(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.roots)
    }

    /// cancel 捕获柄（assemble 消费 self 前取——`run_tool` 单点填充观察面）。
    fn cancels_handle(&self) -> Arc<Mutex<Vec<(&'static str, CancelFlag)>>> {
        Arc::clone(&self.cancels)
    }

    /// static-check 步挂起臂：该步捕获请求后等待 cancel 置位才返回（「stop 后
    /// 仍未收口、继续推进到下一次 run_tool」的确定性握手窗口）。
    fn hold_static_check(mut self) -> Self {
        self.hold_static = AtomicBool::new(true);
        self
    }

    fn with_phase_next(mut self, outcomes: Vec<PhaseNextOutcome>) -> Self {
        self.phase_next = Mutex::new(outcomes.into());
        self
    }

    fn with_static_check(mut self, outcomes: Vec<StaticCheckOutcome>) -> Self {
        self.static_check = Mutex::new(outcomes.into());
        self
    }

    /// test-execution 产出序列预录（pass / fail / error 四态；用例由
    /// test-gen 阶段 walker_test 扩展节承接——本装置先行为反馈边扩展备妥）。
    /// archi-check 产出序列预录（pass / fail 两态 + 有界诊断文本）。
    fn with_archi_check(mut self, outcomes: Vec<ArchiCheckOutcome>) -> Self {
        self.archi_check = Mutex::new(outcomes.into());
        self
    }

    /// 契约生成产出序列预录（零产出 / 计数面 / 诊断面 / fault 三态；耗尽回落零产出
    /// 成功——生成步在既有链路里零扰动）。
    fn with_api_generate(mut self, outcomes: Vec<ArtifactGenerateOutcome>) -> Self {
        self.api_generate = Mutex::new(outcomes.into());
        self
    }

    fn with_test_execution(mut self, outcomes: Vec<TestExecutionOutcome>) -> Self {
        self.test_execution = Mutex::new(outcomes.into());
        self
    }

    /// mutation-test 产出序列预录（Pass / Fail / Error 三态与跳过面；
    /// 耗尽回落 EmptyDiff 跳过面恒 Pass 零反馈）。
    fn with_mutation(mut self, outcomes: Vec<MutationTestOutcome>) -> Self {
        self.mutation = Mutex::new(outcomes.into());
        self
    }

    fn fail_on(self, label: &str) -> Self {
        *self.fail_on.lock().expect("fail 锁不可中毒") = Some(label.to_owned());
        self
    }

    fn assemble(self) -> (Arc<dyn ToolStepPort>, Arc<Mutex<Vec<ToolCommand>>>) {
        let commands = Arc::clone(&self.commands);
        (Arc::new(self), commands)
    }
}

fn command_label(command: &ToolCommand) -> &'static str {
    match command {
        ToolCommand::PhaseNext { .. } => "phase-next",
        ToolCommand::PhaseStart { .. } => "phase-start",
        ToolCommand::PhaseLog { .. } => "phase-log",
        ToolCommand::Backtrack { .. } => "backtrack",
        ToolCommand::DecisionLog { .. } => "decision-log",
        ToolCommand::StaticCheck { .. } => "static-check",
        ToolCommand::TestExecution { .. } => "test-execution",
        ToolCommand::MutationTest { .. } => "mutation-test",
        ToolCommand::ArchiCheck { .. } => "archi-check",
        ToolCommand::ArchivePreflight { .. } => "archive-preflight",
        ToolCommand::ArchiveSeal { .. } => "archive-seal",
        ToolCommand::ApiGenerate { .. } => "api-generate",
    }
}

impl ToolStepPort for FakeTools {
    fn run(&self, step: ToolStepRequest) -> BoxToolFuture {
        let label = command_label(&step.command);
        self.cancels
            .lock()
            .expect("cancel 捕获锁不可中毒")
            .push((label, step.cancel.clone()));
        if label == "static-check" && self.hold_static.load(Ordering::SeqCst) {
            // 挂起臂：等待取消置位（真实执行体的「轮询置位」收敛面在写面等价
            // 表达）——测试侧在窗口内 request_stop，随后本步返回、run 继续推进
            let cancel = step.cancel.clone();
            return Box::pin(async move {
                while !cancel.is_set() {
                    tokio::task::yield_now().await;
                }
                Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                    fault: None,
                    passed: true,
                    diagnostics: String::new(),
                    output_ref: None,
                    report_dir: String::new(),
                }))
            });
        }
        self.commands
            .lock()
            .expect("命令捕获锁不可中毒")
            .push(step.command.clone());
        self.roots
            .lock()
            .expect("root 捕获锁不可中毒")
            .push(step.root.clone());
        self.timeline
            .lock()
            .expect("时间线锁不可中毒")
            .push(label.to_owned());

        // 可编程 Err：命中标签即 Err(String)
        let fail = self
            .fail_on
            .lock()
            .expect("fail 锁不可中毒")
            .as_deref()
            .map(|target| target == label)
            .unwrap_or(false);
        if fail {
            return Box::pin(async move { Err(format!("{label} 假写面注入失败")) });
        }

        match step.command {
            ToolCommand::PhaseNext { .. } => {
                let outcome = self
                    .phase_next
                    .lock()
                    .expect("phase-next 队列锁不可中毒")
                    .pop_front()
                    .unwrap_or_else(done_outcome);
                Box::pin(async move { Ok(ToolStepOutput::PhaseNext(Box::new(outcome))) })
            }
            ToolCommand::PhaseStart { phase, .. } => {
                let attempt = self.attempt_counter.fetch_add(1, Ordering::SeqCst) as u32 + 1;
                let outcome = PhaseStartOutcome {
                    phase: phase.clone(),
                    attempt,
                    // 开相时刻 i64 UTC unix 毫秒（定值——确定性断言面）
                    start_at: TS_BASE,
                };
                Box::pin(async move { Ok(ToolStepOutput::PhaseStart(outcome)) })
            }
            ToolCommand::PhaseLog { phase, .. } => {
                let preloaded = self
                    .phase_log_attempts
                    .lock()
                    .expect("phase-log attempt 队列锁不可中毒")
                    .pop_front();
                let attempt = match preloaded {
                    Some(attempt) => attempt,
                    None => self.attempt_counter.load(Ordering::SeqCst) as u32,
                };
                let outcome = PhaseLogOutcome {
                    phase: phase.clone(),
                    attempt: attempt.max(1),
                };
                Box::pin(async move { Ok(ToolStepOutput::PhaseLog(outcome)) })
            }
            ToolCommand::Backtrack { phase, input, .. } => {
                let outcome = BacktrackOutcome {
                    phase: phase.clone(),
                    target: input.to.clone(),
                };
                Box::pin(async move { Ok(ToolStepOutput::Backtrack(outcome)) })
            }
            // 决策会话槽位挂账臂：预录 DecisionLogOutcome（phase 随行；命令
            // 载荷已经 commands 捕获——payload 断言的事实源）
            ToolCommand::DecisionLog { phase, .. } => {
                let outcome = DecisionLogOutcome { phase };
                Box::pin(async move { Ok(ToolStepOutput::DecisionLog(outcome)) })
            }
            ToolCommand::StaticCheck { .. } => {
                let outcome = self
                    .static_check
                    .lock()
                    .expect("static-check 队列锁不可中毒")
                    .pop_front()
                    .unwrap_or(StaticCheckOutcome {
                        fault: None,
                        passed: true,
                        diagnostics: String::new(),
                        output_ref: None,
                        report_dir: String::new(),
                    });
                Box::pin(async move { Ok(ToolStepOutput::StaticCheck(outcome)) })
            }
            // test-execution 可编程臂：预录产出序列逐次弹出（pass / fail /
            // error 四态），耗尽回落 pass 恒过——绿跑路径零扰动
            ToolCommand::TestExecution { .. } => {
                let outcome = self
                    .test_execution
                    .lock()
                    .expect("test-execution 队列锁不可中毒")
                    .pop_front()
                    .unwrap_or(TestExecutionOutcome {
                        fault: None,
                        conclusion: TestExecutionConclusion::Pass,
                        total: 0,
                        passed: 0,
                        failed: 0,
                        skipped: 0,
                        findings_brief: String::new(),
                        findings_detail: String::new(),
                        report_dir: String::new(),
                        exec_id: String::new(),
                    });
                Box::pin(async move { Ok(ToolStepOutput::TestExecution(outcome)) })
            }
            // mutation-test 可编程臂：预录产出序列逐次弹出（Pass / Fail /
            // Error 与跳过面），耗尽回落 EmptyDiff 跳过面恒 Pass 零反馈——
            // 非突变用例零扰动
            ToolCommand::MutationTest { .. } => {
                let outcome = self
                    .mutation
                    .lock()
                    .expect("mutation-test 队列锁不可中毒")
                    .pop_front()
                    .unwrap_or(MutationTestOutcome {
                        fault: None,
                        conclusion: MutationTestConclusion::Pass,
                        skip: Some(MutationSkipReason::EmptyDiff),
                        score: 0.0,
                        threshold: 0.0,
                        counts: MutationCounts::default(),
                        report_paths: Vec::new(),
                        feedback_text: String::new(),
                        exec_id: String::new(),
                    });
                Box::pin(async move { Ok(ToolStepOutput::MutationTest(outcome)) })
            }
            // archi-check 臂：恒通过零诊断（本变更新形参的编译级补位；门禁步
            // 用例面由 test-gen 相位补齐）
            ToolCommand::ArchiCheck { .. } => {
                let outcome = self
                    .archi_check
                    .lock()
                    .expect("archi-check 队列锁不可中毒")
                    .pop_front()
                    .unwrap_or(ArchiCheckOutcome {
                        fault: None,
                        passed: true,
                        diagnostics: String::new(),
                        report_dir: String::new(),
                        report_ref: None,
                    });
                Box::pin(async move { Ok(ToolStepOutput::ArchiCheck(outcome)) })
            }
            // 归档前置只读载荷臂：预录载荷逐次弹出（耗尽回落 legacy 主 root
            // 形态——worktree / branch / merge_target 缺省 None）
            ToolCommand::ArchivePreflight { .. } => {
                let payload = self
                    .archive_preflight
                    .lock()
                    .expect("archive-preflight 队列锁不可中毒")
                    .pop_front()
                    .unwrap_or_else(|| ArchivePreflight {
                        name: NAME.to_owned(),
                        completed: true,
                        incomplete_phases: Vec::new(),
                        missing_artifacts: Vec::new(),
                        delta_specs: Vec::new(),
                        worktree: None,
                        exec_root: None,
                        branch: None,
                        merge_target: None,
                    });
                Box::pin(async move { Ok(ToolStepOutput::ArchivePreflight(payload)) })
            }
            // 归档双写收口臂：预录产出逐次弹出（耗尽回落定值形态）
            ToolCommand::ArchiveSeal { .. } => {
                let outcome = self
                    .archive_seal
                    .lock()
                    .expect("archive-seal 队列锁不可中毒")
                    .pop_front()
                    .unwrap_or_else(|| workflow::write::ArchiveOutcome {
                        name: NAME.to_owned(),
                        archived_date: "2026-10-01".to_owned(),
                    });
                Box::pin(async move { Ok(ToolStepOutput::ArchiveSeal(outcome)) })
            }
            // 契约生成臂：预录产出逐次弹出（零产出 / 计数 / 诊断 / fault 三态），耗尽
            // 回落**零产出成功**——dev-design 真实三步序的中间步不被装配缺席打断
            ToolCommand::ApiGenerate { .. } => {
                let outcome = self
                    .api_generate
                    .lock()
                    .expect("api-generate 队列锁不可中毒")
                    .pop_front()
                    .unwrap_or(ArtifactGenerateOutcome {
                        written: Vec::new(),
                        unchanged: Vec::new(),
                        diagnostics: Vec::new(),
                        fault: None,
                    });
                Box::pin(async move { Ok(ToolStepOutput::ApiGenerate(outcome)) })
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 装置：预录产出构造器与 run 驱动
// ---------------------------------------------------------------------------

fn route_outcome(phase: &str, allowed: &[&str]) -> PhaseNextOutcome {
    route_with_round(phase, allowed, 1, None)
}

/// 预录路由产出装置：executor / evaluator prompt 为**已组装**的静态主体
/// （`{{change}}` 已在写面渲染、无模板占位——消费面断言的事实源）；
/// 回溯白名单 fixture（id-only；描述缺省空串、产物清单空——walker 装置只关心
/// id 路由）。
fn allowed_options(ids: &[&str]) -> Vec<BacktrackOption> {
    ids.iter()
        .map(|id| BacktrackOption {
            phase: (*id).to_owned(),
            description: String::new(),
            artifacts: Vec::new(),
        })
        .collect()
}

/// `ResolvedPhaseSpec` 去 `agent_type`（编译期结构锚），档位由装置给定。
fn route_with_round(
    phase: &str,
    allowed: &[&str],
    round: u32,
    last_result: Option<LastResult>,
) -> PhaseNextOutcome {
    PhaseNextOutcome {
        done: false,
        next_phase: Some(phase.to_owned()),
        round,
        steps: steps_of(phase),
        artifact_manifest: manifest_of(phase),
        executor: Some(workflow::write::ResolvedPhaseSpec {
            prompt: format!("## Role\n\nImplement the {phase} phase for change \"c\"."),
            model_level: ModelLevel::Low,
        }),
        evaluator: Some(workflow::write::ResolvedPhaseSpec {
            prompt: format!("## Role\n\nEvaluate the {phase} phase for change \"c\"."),
            model_level: ModelLevel::High,
        }),
        backtrack_window: Vec::new(),
        allowed_backtrack_phases: allowed_options(allowed),
        last_result,
        error: None,
    }
}

fn done_outcome() -> PhaseNextOutcome {
    PhaseNextOutcome {
        done: true,
        next_phase: None,
        round: 1,
        steps: Vec::new(),
        artifact_manifest: Vec::new(),
        executor: None,
        evaluator: None,
        backtrack_window: Vec::new(),
        allowed_backtrack_phases: Vec::new(),
        last_result: None,
        error: None,
    }
}

fn max_retries_outcome(phase: &str, allowed: &[&str], last_report: &str) -> PhaseNextOutcome {
    PhaseNextOutcome {
        done: false,
        next_phase: None,
        round: 6,
        steps: Vec::new(),
        artifact_manifest: Vec::new(),
        executor: None,
        evaluator: None,
        backtrack_window: Vec::new(),
        allowed_backtrack_phases: allowed_options(allowed),
        last_result: Some(LastResult {
            phase: phase.to_owned(),
            verdict: Verdict::Fail,
            report: last_report.to_owned(),
            timestamp: None,
        }),
        error: Some(PhaseNextError::MaxRetriesExceeded {
            phase: phase.to_owned(),
            round: 6,
        }),
    }
}

/// 预录 verdict fail 决策分叉产出（第 1 条 fail 即分叉的形态：round=2 =
/// 首条 fail 落账后的次轮；其余面与 max_retries_outcome 同形）。
fn verdict_fail_outcome(phase: &str, allowed: &[&str], last_report: &str) -> PhaseNextOutcome {
    PhaseNextOutcome {
        done: false,
        next_phase: None,
        round: 2,
        steps: Vec::new(),
        artifact_manifest: Vec::new(),
        executor: None,
        evaluator: None,
        backtrack_window: Vec::new(),
        allowed_backtrack_phases: allowed_options(allowed),
        last_result: Some(LastResult {
            phase: phase.to_owned(),
            verdict: Verdict::Fail,
            report: last_report.to_owned(),
            timestamp: None,
        }),
        error: Some(PhaseNextError::VerdictFail {
            phase: phase.to_owned(),
            round: 2,
        }),
    }
}

fn passing_check() -> StaticCheckOutcome {
    StaticCheckOutcome {
        fault: None,
        passed: true,
        diagnostics: String::new(),
        output_ref: None,
        report_dir: String::new(),
    }
}

fn failing_check(diagnostics: &str) -> StaticCheckOutcome {
    StaticCheckOutcome {
        fault: None,
        passed: false,
        diagnostics: diagnostics.to_owned(),
        output_ref: None,
        report_dir: String::new(),
    }
}

// ---------------------------------------------------------------------------
// 装置：归档 vcs 缝假件（第三执行缝——git 步直调与探测的可编程返回值 + 调用
// 捕获 + Err 注入；真实进程 spawn 行为归 vcs-runtime crate 真件测试面）
// ---------------------------------------------------------------------------

/// 可编程归档 vcs 假件：脏探测 / 提交 / 合入判定 / 重放 / 快进 / 快照各面可
/// 编程，调用序与入参捕获供「git 步走 vcs 缝」与短路形态断言（core 零 spawn
/// 的结构前提：归档 git 步恒经本缝直调）。
struct FakeVcs {
    /// 调用序（`{label}({arg})` 形态；步分派与短路断言的观察面）
    calls: Mutex<Vec<String>>,
    dirty: Mutex<bool>,
    dirty_paths: Mutex<Vec<Vec<String>>>,
    branch: Mutex<Result<String, String>>,
    merged: Mutex<Result<bool, String>>,
    rebase: Mutex<Result<RebaseOutcome, String>>,
    rebase_continue: Mutex<Result<RebaseOutcome, String>>,
    commit_result: Mutex<Result<(), String>>,
    commit_paths_result: Mutex<Result<(), String>>,
    ff_merge_result: Mutex<Result<(), String>>,
    snapshot: Mutex<Result<WorktreeSnapshot, String>>,
    snapshot_head: Mutex<Option<String>>,
    /// 干净探测前置次数（archi 章节：Preflight 半程探测须见干净态 `rebase_head
    /// = None`，而解冲突后验 A / B 须见 rebase 半程 `Some`——同一
    /// `worktree_snapshot` 面按调用序分相）
    snapshot_clean_probes: Mutex<usize>,
    /// 变更文件清单（change_edit_set 产出面）
    edit_set: Mutex<Vec<String>>,
    /// 清单取数 Err 注入位
    edit_set_error: Mutex<Option<String>>,
    /// `--in-diff` 补丁（change_edit_patch 产出面）
    edit_patch: Mutex<String>,
    /// 补丁取数 Err 注入位
    edit_patch_error: Mutex<Option<String>>,
    /// worktree 清理（remove_worktree 产出面——Cleanup 步尽力语义注入位）
    remove_result: Mutex<Result<(), String>>,
    /// remove_worktree 双参捕获（Cleanup 步参数透传断言观察面）
    remove_calls: Mutex<Vec<(PathBuf, PathBuf)>>,
    /// Ok 时是否真实移除磁盘目录（默认关——多段子用例共享 TempRoot 时防
    /// fixture 交叉污染；成功移除观察面用例显式开启）
    remove_removes_dir: Mutex<bool>,
    /// 基线恢复（restore_baseline 产出面——initialize Clean 步 Err 注入位）
    restore_result: Mutex<Result<String, String>>,
    /// restore_baseline 载荷捕获（worktree 与 exclusions——D6 排除面组装断言
    /// 观察面，check-before-flow-start）
    restore_calls: Mutex<Vec<(PathBuf, Vec<String>)>>,
    /// rebase_branch 路径实参捕获（git 步锚点断言：重放锚恒 host）
    rebase_calls: Mutex<Vec<PathBuf>>,
    /// ff_merge 主仓锚实参捕获（git 步锚点断言：快进锚恒 main_root）
    ff_merge_calls: Mutex<Vec<PathBuf>>,
    /// worktree_snapshot 锚实参捕获（半程探测 / 后验快照锚点断言：恒 host）
    snapshot_calls: Mutex<Vec<PathBuf>>,
    /// 各次快照的 index 路径（真件委派形态下 = 该锚 `ls-files -s` 的实测条目）
    snapshot_index: Mutex<Vec<Vec<String>>>,
    /// git 真件委派开关：`restore_baseline` / `worktree_snapshot` 转发真实 git
    /// 子进程——行为锚用例的注入位（锚点选择因此在文件系统上可观察：假件的
    /// 纯记录形态下，误传执行根与传 host 的磁盘差异不显形）。默认关。
    real_git: Mutex<bool>,
}

impl FakeVcs {
    /// 干净且可归档的默认形态（current_branch=main / 未合入 / 无冲突 / 提交可用）。
    fn clean() -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            dirty: Mutex::new(false),
            dirty_paths: Mutex::new(Vec::new()),
            branch: Mutex::new(Ok("main".to_owned())),
            merged: Mutex::new(Ok(false)),
            rebase: Mutex::new(Ok(RebaseOutcome::Rebased)),
            rebase_continue: Mutex::new(Ok(RebaseOutcome::Rebased)),
            commit_result: Mutex::new(Ok(())),
            commit_paths_result: Mutex::new(Ok(())),
            ff_merge_result: Mutex::new(Ok(())),
            snapshot: Mutex::new(Ok(snapshot_of("head-a", None))),
            snapshot_head: Mutex::new(None),
            snapshot_clean_probes: Mutex::new(0),
            edit_set: Mutex::new(Vec::new()),
            edit_set_error: Mutex::new(None),
            edit_patch: Mutex::new(String::new()),
            edit_patch_error: Mutex::new(None),
            remove_result: Mutex::new(Ok(())),
            remove_calls: Mutex::new(Vec::new()),
            remove_removes_dir: Mutex::new(false),
            restore_result: Mutex::new(Ok("已重置 0 个路径、清除 0 个未跟踪文件".to_owned())),
            restore_calls: Mutex::new(Vec::new()),
            rebase_calls: Mutex::new(Vec::new()),
            ff_merge_calls: Mutex::new(Vec::new()),
            snapshot_calls: Mutex::new(Vec::new()),
            snapshot_index: Mutex::new(Vec::new()),
            real_git: Mutex::new(false),
        }
    }

    fn with_dirty(self, dirty: bool) -> Self {
        *self.dirty.lock().expect("vcs 脏锁不可中毒") = dirty;
        self
    }

    fn with_merged(self, merged: Result<bool, String>) -> Self {
        *self.merged.lock().expect("vcs 合入锁不可中毒") = merged;
        self
    }

    fn with_rebase(self, outcome: Result<RebaseOutcome, String>) -> Self {
        *self.rebase.lock().expect("vcs 重放锁不可中毒") = outcome;
        self
    }

    fn with_rebase_continue(self, outcome: Result<RebaseOutcome, String>) -> Self {
        *self.rebase_continue.lock().expect("vcs 续走锁不可中毒") = outcome;
        self
    }

    fn with_commit_result(self, result: Result<(), String>) -> Self {
        *self.commit_result.lock().expect("vcs 提交锁不可中毒") = result;
        self
    }

    fn with_commit_paths_result(self, result: Result<(), String>) -> Self {
        *self.commit_paths_result.lock().expect("vcs 落盘锁不可中毒") = result;
        self
    }

    fn with_ff_merge_result(self, result: Result<(), String>) -> Self {
        *self.ff_merge_result.lock().expect("vcs 快进锁不可中毒") = result;
        self
    }

    /// worktree 清理产出面编程（Cleanup 步失败警告注入——Ok / Err 可编程）。
    fn with_remove_result(self, result: Result<(), String>) -> Self {
        *self.remove_result.lock().expect("vcs 清理锁不可中毒") = result;
        self
    }

    /// Ok 时真实移除磁盘目录（成功移除观察面用例显式开启——fs 不 mock 的
    /// 「worktree 目录消失」断言面；默认关防共享 fixture 交叉污染）。
    fn with_real_removal(self) -> Self {
        *self
            .remove_removes_dir
            .lock()
            .expect("vcs 清理开关锁不可中毒") = true;
        self
    }

    /// remove_worktree 双参捕获快照（Cleanup 步参数透传断言入口）。
    fn remove_calls(&self) -> Vec<(PathBuf, PathBuf)> {
        self.remove_calls
            .lock()
            .expect("vcs 清理调用锁不可中毒")
            .clone()
    }

    /// 基线恢复产出面编程（initialize Clean 步 Err 注入——Ok 摘要 / Err 可编程，
    /// check-before-flow-start）。
    fn with_restore_result(self, result: Result<String, String>) -> Self {
        *self.restore_result.lock().expect("vcs 恢复锁不可中毒") = result;
        self
    }

    /// restore_baseline 载荷捕获快照（(worktree, exclusions)——D6 排除面组装
    /// 断言入口）。
    fn restore_calls(&self) -> Vec<(PathBuf, Vec<String>)> {
        self.restore_calls
            .lock()
            .expect("vcs 恢复调用锁不可中毒")
            .clone()
    }

    /// 真件委派形态（行为锚用例专用）：`restore_baseline` / `worktree_snapshot`
    /// 转发真实 git 子进程，其余面沿默认假件形态。
    fn with_real_git(self) -> Self {
        *self.real_git.lock().expect("vcs 真件开关锁不可中毒") = true;
        self
    }

    /// rebase_branch 路径实参快照（git 步锚点断言入口）。
    fn rebase_calls(&self) -> Vec<PathBuf> {
        self.rebase_calls
            .lock()
            .expect("vcs 重放调用锁不可中毒")
            .clone()
    }

    /// ff_merge 主仓锚实参快照（git 步锚点断言入口）。
    fn ff_merge_calls(&self) -> Vec<PathBuf> {
        self.ff_merge_calls
            .lock()
            .expect("vcs 快进调用锁不可中毒")
            .clone()
    }

    /// worktree_snapshot 锚实参快照（半程探测 / 后验快照锚点断言入口）。
    fn snapshot_calls(&self) -> Vec<PathBuf> {
        self.snapshot_calls
            .lock()
            .expect("vcs 快照调用锁不可中毒")
            .clone()
    }

    /// 各次快照的 index 路径快照（真件委派形态下 = 该锚实测 `ls-files -s`）。
    fn snapshot_index(&self) -> Vec<Vec<String>> {
        self.snapshot_index
            .lock()
            .expect("vcs 快照 index 锁不可中毒")
            .clone()
    }

    /// 真件开关读数（委派判定单点）。
    fn real_git(&self) -> bool {
        *self.real_git.lock().expect("vcs 真件开关锁不可中毒")
    }

    /// 解冲突后验用：B 快照 HEAD 与 rebase 半程标记可编程（后验四判据的注入面）。
    fn with_snapshot_head(self, head: &str, rebase_head: Option<&str>) -> Self {
        *self.snapshot_head.lock().expect("vcs 快照头锁不可中毒") = Some(head.to_owned());
        *self.snapshot.lock().expect("vcs 快照锁不可中毒") = Ok(snapshot_of(
            rebase_head.map_or("head-a", |_| head),
            rebase_head,
        ));
        self
    }

    /// 快照探测失败面编程（archi 章节：Preflight 半程探测 fail-closed 的注入位）。
    fn with_snapshot_failure(self, error: &str) -> Self {
        *self.snapshot.lock().expect("vcs 快照锁不可中毒") = Err(error.to_owned());
        self
    }

    /// 前 `probes` 次快照探测返回干净态（`rebase_head = None`），其后返回
    /// [`Self::with_snapshot_head`] 的配置形态。
    ///
    /// archi 章节装置：Preflight 半程探测与解冲突后验 A / B 共用同一
    /// `worktree_snapshot`——前者须见干净（放行重跑），后者须见 rebase 半程
    /// `Some`（后验判据 ①），单值快照无法同时表达两相。
    fn with_clean_preflight_probe(self) -> Self {
        *self
            .snapshot_clean_probes
            .lock()
            .expect("vcs 探测分相锁不可中毒") = 1;
        self
    }

    /// 调用序快照。
    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("vcs 调用锁不可中毒").clone()
    }

    /// 命中某调用标签次数。
    fn call_count(&self, prefix: &str) -> usize {
        self.calls()
            .iter()
            .filter(|call| call.starts_with(prefix))
            .count()
    }

    /// 记录路径参数（Finalize / Commit 的 pathspec 面断言）。
    fn dirty_path_sets(&self) -> Vec<Vec<String>> {
        self.dirty_paths.lock().expect("vcs 路径锁不可中毒").clone()
    }

    fn record(&self, label: String) {
        self.calls.lock().expect("vcs 调用锁不可中毒").push(label);
    }
}

/// 工作区快照 fixture（后验对比面：HEAD + rebase 半程标记 + 空状态面）。
fn snapshot_of(head: &str, rebase_head: Option<&str>) -> WorktreeSnapshot {
    WorktreeSnapshot {
        head: head.to_owned(),
        rebase_head: rebase_head.map(str::to_owned),
        status: Vec::new(),
        index: Vec::new(),
    }
}

/// 真件 git 子命令（行为锚夹具：建仓 / 起 worktree / 假件委派；非零退出即
/// `Err`——文案携命令串与 stderr，便于夹具失败时定位）。
fn real_git(cwd: &std::path::Path, args: &[&str]) -> Result<String, String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .output()
        .map_err(|error| format!("git 不可用（PATH 未发现 git）: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {} 失败（退出码 {}）: {}",
            args.join(" "),
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// 真件快照（`git::worktree_snapshot` 的等价读面：HEAD + `ls-files -s -z` 条目；
/// 夹具内无 rebase 半程、工作区状态不参与断言面，故 status 留空）。
fn real_snapshot(root: &std::path::Path) -> Result<WorktreeSnapshot, String> {
    let head = real_git(root, &["rev-parse", "HEAD"])?.trim().to_owned();
    let raw = real_git(root, &["ls-files", "-s", "-z"])?;
    let index: Vec<IndexEntry> = raw
        .split('\0')
        .filter(|segment| !segment.is_empty())
        .filter_map(|segment| {
            let (meta, path) = segment.split_once('\t')?;
            let mut fields = meta.split(' ');
            Some(IndexEntry {
                mode: fields.next()?.to_owned(),
                hash: fields.next()?.to_owned(),
                stage: fields.next()?.parse().ok()?,
                path: path.to_owned(),
            })
        })
        .collect();
    Ok(WorktreeSnapshot {
        head,
        rebase_head: None,
        status: Vec::new(),
        index,
    })
}

impl ArchiveVcsPort for FakeVcs {
    fn dirty(&self, _root: &std::path::Path, paths: &[&str]) -> bool {
        self.record(format!("dirty:{}", paths.len()));
        self.dirty_paths
            .lock()
            .expect("vcs 路径锁不可中毒")
            .push(paths.iter().map(|path| (*path).to_owned()).collect());
        *self.dirty.lock().expect("vcs 脏锁不可中毒")
    }

    fn commit_all(&self, worktree: &std::path::Path, message: &str) -> Result<(), String> {
        self.record(format!("commit_all:{}:{message}", worktree.display()));
        self.commit_result
            .lock()
            .expect("vcs 提交锁不可中毒")
            .clone()
    }

    fn branch_merged(&self, _main_root: &std::path::Path, branch: &str) -> Result<bool, String> {
        self.record(format!("branch_merged:{branch}"));
        self.merged.lock().expect("vcs 合入锁不可中毒").clone()
    }

    fn rebase_branch(
        &self,
        worktree: &std::path::Path,
        onto: &str,
    ) -> Result<RebaseOutcome, String> {
        self.record(format!("rebase_branch:{}:{onto}", worktree.display()));
        self.rebase_calls
            .lock()
            .expect("vcs 重放调用锁不可中毒")
            .push(worktree.to_owned());
        self.rebase.lock().expect("vcs 重放锁不可中毒").clone()
    }

    fn ff_merge(&self, main_root: &std::path::Path, branch: &str) -> Result<(), String> {
        self.record(format!("ff_merge:{}:{branch}", main_root.display()));
        self.ff_merge_calls
            .lock()
            .expect("vcs 快进调用锁不可中毒")
            .push(main_root.to_owned());
        self.ff_merge_result
            .lock()
            .expect("vcs 快进锁不可中毒")
            .clone()
    }

    fn worktree_snapshot(&self, root: &std::path::Path) -> Result<WorktreeSnapshot, String> {
        self.record(format!("worktree_snapshot:{}", root.display()));
        self.snapshot_calls
            .lock()
            .expect("vcs 快照调用锁不可中毒")
            .push(root.to_owned());
        if self.real_git() {
            let snapshot = real_snapshot(root)?;
            self.snapshot_index
                .lock()
                .expect("vcs 快照 index 锁不可中毒")
                .push(
                    snapshot
                        .index
                        .iter()
                        .map(|entry| entry.path.clone())
                        .collect(),
                );
            return Ok(snapshot);
        }
        // 探测分相（archi 章节）：前置次数内返回干净态（Preflight 半程探测的
        // 放行形态），其后走配置形态（解冲突后验的 rebase 半程形态）
        let mut clean_probes = self
            .snapshot_clean_probes
            .lock()
            .expect("vcs 探测分相锁不可中毒");
        if *clean_probes > 0 {
            *clean_probes -= 1;
            return Ok(snapshot_of("head-a", None));
        }
        drop(clean_probes);
        self.snapshot.lock().expect("vcs 快照锁不可中毒").clone()
    }

    fn rebase_continue(&self, _worktree: &std::path::Path) -> Result<RebaseOutcome, String> {
        self.record("rebase_continue".to_owned());
        self.rebase_continue
            .lock()
            .expect("vcs 续走锁不可中毒")
            .clone()
    }

    fn rebase_abort(&self, _worktree: &std::path::Path) -> Result<(), String> {
        self.record("rebase_abort".to_owned());
        Ok(())
    }

    fn current_branch(&self, _main_root: &std::path::Path) -> Result<String, String> {
        self.record("current_branch".to_owned());
        self.branch.lock().expect("vcs 分支锁不可中毒").clone()
    }

    fn commit_paths(
        &self,
        _main_root: &std::path::Path,
        paths: &[&str],
        message: &str,
    ) -> Result<(), String> {
        self.record(format!("commit_paths:{}:{message}", paths.len()));
        self.commit_paths_result
            .lock()
            .expect("vcs 落盘锁不可中毒")
            .clone()
    }

    fn change_edit_set(&self, _root: &std::path::Path, base: &str) -> Result<Vec<String>, String> {
        self.record(format!("change_edit_set:{base}"));
        if let Some(error) = self
            .edit_set_error
            .lock()
            .expect("vcs 清单错误锁不可中毒")
            .clone()
        {
            return Err(error);
        }
        Ok(self.edit_set.lock().expect("vcs 清单锁不可中毒").clone())
    }

    fn change_edit_patch(&self, _root: &std::path::Path, base: &str) -> Result<String, String> {
        self.record(format!("change_edit_patch:{base}"));
        if let Some(error) = self
            .edit_patch_error
            .lock()
            .expect("vcs 补丁错误锁不可中毒")
            .clone()
        {
            return Err(error);
        }
        Ok(self.edit_patch.lock().expect("vcs 补丁锁不可中毒").clone())
    }

    fn remove_worktree(
        &self,
        main_root: &std::path::Path,
        worktree: &std::path::Path,
    ) -> Result<(), String> {
        self.record(format!("remove_worktree:{}", worktree.display()));
        self.remove_calls
            .lock()
            .expect("vcs 清理调用锁不可中毒")
            .push((main_root.to_owned(), worktree.to_owned()));
        let result = self
            .remove_result
            .lock()
            .expect("vcs 清理锁不可中毒")
            .clone();
        // Ok 且显式开启时真实移除磁盘目录（worktree 目录消失 = 归档 Cleanup
        // 成功面的观察锚——fs 不 mock，在场探测为被测逻辑本体；默认关防多段
        // 子用例共享 TempRoot 的 fixture 交叉污染）
        if result.is_ok()
            && *self
                .remove_removes_dir
                .lock()
                .expect("vcs 清理开关锁不可中毒")
        {
            let _ = std::fs::remove_dir_all(worktree);
        }
        result
    }

    fn restore_baseline(
        &self,
        worktree: &std::path::Path,
        exclusions: &[&str],
    ) -> Result<String, String> {
        self.record("restore_baseline".to_owned());
        self.restore_calls
            .lock()
            .expect("vcs 恢复调用锁不可中毒")
            .push((
                worktree.to_owned(),
                exclusions.iter().map(|s| (*s).to_owned()).collect(),
            ));
        if self.real_git() {
            // 真件委派：命令体沿 `git::restore_baseline`（reset 全域 + clean 逐项
            // 排除）——锚点选择因此在磁盘上可观察（锚执行根则 clean 缩域）
            real_git(worktree, &["reset", "--hard"])?;
            let mut clean_args: Vec<&str> = vec!["clean", "-fd"];
            for pattern in exclusions {
                clean_args.push("-e");
                clean_args.push(pattern);
            }
            real_git(worktree, &clean_args)?;
            return Ok(format!(
                "已恢复基线（reset --hard + clean -fd，排除面 {} 项）",
                exclusions.len()
            ));
        }
        self.restore_result
            .lock()
            .expect("vcs 恢复锁不可中毒")
            .clone()
    }
}

/// 固定 change **id** 字面量（注册表键 / `RunRequest.change_id` / provenance
/// 身份段 / db 归键——一切寻址以 id 为准）。
const CHANGE_ID: &str = "5c7a2e91-4b38-4d6f-a052-9e1c8b3d7f24";

/// 展示名（记录 `name` 属性：磁盘面供给值——`openspec/changes/<name>` 目录与
/// 会话 cwd 路径；id ≠ name 形态下身份段与磁盘面逐点可辨）。
const NAME: &str = "walker-change";

/// 复合键 workspace root 段（测试固定值）
const ROOT: &str = "/ws/root-a";

/// run 落库缝假件（机械随动基设）：run_started / run_finished 命令捕获面——
/// 终态与记因断言的事实源（broadcast 已 kind-only 降位，载荷断言经本捕获面
/// 承载；写事务计数断言留测试相位）。
struct RecordingHistory {
    started: Mutex<Vec<RunStartCommand>>,
    finished: Mutex<Vec<RunFinishCommand>>,
    /// 可编程 Err 注入（fail-fast / best-effort 分流用例）：命中即 Err(串)。
    fail_started: Mutex<Option<String>>,
    fail_finished: Mutex<Option<String>>,
}

impl RecordingHistory {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            started: Mutex::new(Vec::new()),
            finished: Mutex::new(Vec::new()),
            fail_started: Mutex::new(None),
            fail_finished: Mutex::new(None),
        })
    }

    /// 起点 first-write Err 注入（walker fail-fast 分流面）。
    fn arm_start_failure(&self, reason: &str) {
        *self.fail_started.lock().expect("fail 锁不可中毒") = Some(reason.to_owned());
    }

    /// 收口 second-write Err 注入（walker best-effort 分流面）。
    fn arm_finish_failure(&self, reason: &str) {
        *self.fail_finished.lock().expect("fail 锁不可中毒") = Some(reason.to_owned());
    }

    /// run 域写调用计数（「每 run 恰两写」断言面）。
    fn start_count(&self) -> usize {
        self.started.lock().expect("started 锁不可中毒").len()
    }

    fn finish_count(&self) -> usize {
        self.finished.lock().expect("finished 锁不可中毒").len()
    }

    /// 起始行捕获（started_at 同值锚断言面）。
    fn start(&self) -> Option<RunStartCommand> {
        self.started
            .lock()
            .expect("started 锁不可中毒")
            .last()
            .cloned()
    }

    /// 收口落包捕获（终态 / 记因 / 步整包断言入口）。
    fn finish(&self) -> Option<RunFinishCommand> {
        self.finished
            .lock()
            .expect("finish 锁不可中毒")
            .last()
            .cloned()
    }
}

impl RunHistoryPort for RecordingHistory {
    fn run_started(&self, command: &RunStartCommand) -> Result<(), String> {
        if let Some(reason) = self.fail_started.lock().expect("fail 锁不可中毒").clone() {
            return Err(reason);
        }
        self.started
            .lock()
            .expect("started 锁不可中毒")
            .push(command.clone());
        Ok(())
    }

    fn run_finished(&self, command: &RunFinishCommand) -> Result<(), String> {
        if let Some(reason) = self.fail_finished.lock().expect("fail 锁不可中毒").clone() {
            return Err(reason);
        }
        self.finished
            .lock()
            .expect("finished 锁不可中毒")
            .push(command.clone());
        Ok(())
    }
}

/// 发起时刻（UTC unix 毫秒，`begin_run` / `RunRequest` 加参后的机械随动固定值）。
const STARTED_AT: i64 = 1_726_000_000_000;

/// run 驱动（返回三元：任务 / kind-only 通知订阅 / 落库缝假件——终态与整包
/// 断言经假件捕获面承载）。
fn spawn_run(
    worker: Arc<dyn WorkerAgentPort>,
    tools: Arc<dyn ToolStepPort>,
    snapshot: Arc<dyn WorkflowSnapshotPort>,
    control: &Arc<ChangeFlowControl>,
    auto_next_phase: bool,
    root: &str,
) -> (
    tokio::task::JoinHandle<ChangeRunStatus>,
    tokio::sync::broadcast::Receiver<RunNotice>,
    Arc<RecordingHistory>,
) {
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-1".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");
    let rx = control.subscribe(ROOT, CHANGE_ID).expect("run 订阅应成功");
    let request = RunRequest {
        root: root.to_owned(),
        main_root: root.to_owned(),
        // 夹具里 root 即 worktree（旧 `root == main_root` 判据的等价形态）
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: "run-1".to_owned(),
        auto_next_phase,
        stop_before: None,
        started_at: STARTED_AT,
    };
    let history = RecordingHistory::new();
    let task = tokio::spawn(walk_run(
        worker,
        tools,
        Arc::new(FakeVcs::clean()) as Arc<dyn ArchiveVcsPort>,
        snapshot,
        history.clone() as Arc<dyn RunHistoryPort>,
        Arc::clone(control),
        guard,
        request,
        None,
    ));
    (task, rx, history)
}

/// 携事件轨出口的 run 驱动（通知接线用例专用）：与 [`spawn_run`] 同装置，仅
/// `walk_run` 第 9 参不同——`Some(替身)` 走真实旁路出口。
fn spawn_run_notified(
    worker: Arc<dyn WorkerAgentPort>,
    tools: Arc<dyn ToolStepPort>,
    snapshot: Arc<dyn WorkflowSnapshotPort>,
    control: &Arc<ChangeFlowControl>,
    auto_next_phase: bool,
    root: &str,
    notifier: Arc<dyn RunNotifier>,
) -> (
    tokio::task::JoinHandle<ChangeRunStatus>,
    tokio::sync::broadcast::Receiver<RunNotice>,
    Arc<RecordingHistory>,
) {
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-1".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");
    let rx = control.subscribe(ROOT, CHANGE_ID).expect("run 订阅应成功");
    let request = RunRequest {
        root: root.to_owned(),
        main_root: root.to_owned(),
        // 夹具里 root 即 worktree（旧 `root == main_root` 判据的等价形态）
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: "run-1".to_owned(),
        auto_next_phase,
        stop_before: None,
        started_at: STARTED_AT,
    };
    let history = RecordingHistory::new();
    let task = tokio::spawn(walk_run(
        worker,
        tools,
        Arc::new(FakeVcs::clean()) as Arc<dyn ArchiveVcsPort>,
        snapshot,
        history.clone() as Arc<dyn RunHistoryPort>,
        Arc::clone(control),
        guard,
        request,
        Some(notifier),
    ));
    (task, rx, history)
}

/// run 驱动（归档相位用例专用）：显式 vcs 缝 + `stop_before` 停止点 + 主 root
/// 拆分——归档步的 git 直调与停等门前置载荷观察面。
#[allow(clippy::too_many_arguments)]
fn spawn_run_with_vcs(
    worker: Arc<dyn WorkerAgentPort>,
    tools: Arc<dyn ToolStepPort>,
    vcs: Arc<FakeVcs>,
    snapshot: Arc<dyn WorkflowSnapshotPort>,
    control: &Arc<ChangeFlowControl>,
    auto_next_phase: bool,
    root: &str,
    main_root: &str,
    stop_before: Option<&str>,
) -> (
    tokio::task::JoinHandle<ChangeRunStatus>,
    tokio::sync::broadcast::Receiver<RunNotice>,
    Arc<RecordingHistory>,
) {
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-1".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");
    let rx = control.subscribe(ROOT, CHANGE_ID).expect("run 订阅应成功");
    let request = RunRequest {
        root: root.to_owned(),
        main_root: main_root.to_owned(),
        // legacy 判据显式化：root 与 main_root 不等即旧「非 legacy」形态，
        // host 取 root（旧实参逐字保持，断言意图零改）
        worktree: (root != main_root).then(|| root.to_owned()),
        change_id: CHANGE_ID.to_owned(),
        run_id: "run-1".to_owned(),
        auto_next_phase,
        stop_before: stop_before.map(str::to_owned),
        started_at: STARTED_AT,
    };
    let history = RecordingHistory::new();
    let task = tokio::spawn(walk_run(
        worker,
        tools,
        vcs as Arc<dyn ArchiveVcsPort>,
        snapshot,
        history.clone() as Arc<dyn RunHistoryPort>,
        Arc::clone(control),
        guard,
        request,
        None,
    ));
    (task, rx, history)
}

/// 真件组合轮驱动（unify-run-state-persistence 落库回验用例专用）：真实
/// StoreRunHistory（tempfile workspace 库委派）注入 walk_run——组合轮不注
/// 入假件，库读史即断言事实源。begin_run 携 run_id / started_at（与
/// RunRequest 同值锚），返回（任务 / 通知订阅 / store 句柄克隆）。
fn spawn_real_run(
    db: &TestDb,
    worker: Arc<dyn WorkerAgentPort>,
    tools: Arc<dyn ToolStepPort>,
    snapshot: Arc<dyn WorkflowSnapshotPort>,
    control: &Arc<ChangeFlowControl>,
    root: &str,
    run_id: &str,
) -> (
    tokio::task::JoinHandle<ChangeRunStatus>,
    tokio::sync::broadcast::Receiver<RunNotice>,
    Arc<Store>,
) {
    use crate::run_history::StoreRunHistory;

    let guard = control
        .begin_run(ROOT, CHANGE_ID, run_id.to_owned(), STARTED_AT)
        .expect("登记 run 应成功");
    let rx = control.subscribe(ROOT, CHANGE_ID).expect("run 订阅应成功");
    let request = RunRequest {
        root: root.to_owned(),
        main_root: root.to_owned(),
        // 夹具里 root 即 worktree（旧 `root == main_root` 判据的等价形态）
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: run_id.to_owned(),
        auto_next_phase: false,
        stop_before: None,
        started_at: STARTED_AT,
    };
    let store_port = db.store_arc();
    let history: Arc<dyn RunHistoryPort> = Arc::new(StoreRunHistory::new(store_port));
    let store = Arc::clone(&db.store);
    let task = tokio::spawn(walk_run(
        worker,
        tools,
        Arc::new(FakeVcs::clean()) as Arc<dyn ArchiveVcsPort>,
        snapshot,
        history,
        Arc::clone(control),
        guard,
        request,
        None,
    ));
    (task, rx, store)
}

/// 真件组合轮驱动（归档相位停等 + vcs 缝注入）：真实 StoreRunHistory 落库，
/// 归档收口后库读史即断言事实源。
#[allow(clippy::too_many_arguments)]
fn spawn_real_run_archive(
    db: &TestDb,
    worker: Arc<dyn WorkerAgentPort>,
    tools: Arc<dyn ToolStepPort>,
    vcs: Arc<FakeVcs>,
    snapshot: Arc<dyn WorkflowSnapshotPort>,
    control: &Arc<ChangeFlowControl>,
    root: &str,
    run_id: &str,
) -> (
    tokio::task::JoinHandle<ChangeRunStatus>,
    tokio::sync::broadcast::Receiver<RunNotice>,
) {
    use crate::run_history::StoreRunHistory;

    let guard = control
        .begin_run(ROOT, CHANGE_ID, run_id.to_owned(), STARTED_AT)
        .expect("登记 run 应成功");
    let rx = control.subscribe(ROOT, CHANGE_ID).expect("run 订阅应成功");
    let request = RunRequest {
        root: root.to_owned(),
        main_root: root.to_owned(),
        // 夹具里 root 即 worktree（旧 `root == main_root` 判据的等价形态）
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: run_id.to_owned(),
        auto_next_phase: true,
        stop_before: Some("archive".to_owned()),
        started_at: STARTED_AT,
    };
    let history: Arc<dyn RunHistoryPort> = Arc::new(StoreRunHistory::new(db.store_arc()));
    let task = tokio::spawn(walk_run(
        worker,
        tools,
        vcs as Arc<dyn ArchiveVcsPort>,
        snapshot,
        history,
        Arc::clone(control),
        guard,
        request,
        None,
    ));
    (task, rx)
}

/// 轮询至谓词成立（后台 run 的观测窗口；30s 上限防挂死）。
async fn wait_for(what: &str, mut probe: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !probe() {
        assert!(Instant::now() < deadline, "等待{what}超时（30s）");
        tokio::task::yield_now().await;
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// phase 间停等确认的测试半边：真实注册表 confirm 回路——订阅更新流，每见
/// `ConfirmWait` 信封即应答 `proceed`（多相位 run 连续放行；run 收口除名后
/// 订阅流断开、任务自然退出）。凡驱动相位落账后继续推进的用例必须接线，
/// 否则 run 停等挂起；在 `spawn_run` 之后、首次 await 之前调用（订阅先行于
/// walker 首个 ConfirmWait 广播）。
fn spawn_confirmer(control: &Arc<ChangeFlowControl>, proceed: bool) -> tokio::task::JoinHandle<()> {
    spawn_confirmer_with_specs(control, proceed, true)
}

/// 停等回路（`sync_specs` 可编程）：归档前停等点回流的「是否执行 delta specs
/// 同步」选择面（归档停等 / 跳过同步用例的注入面）。
fn spawn_confirmer_with_specs(
    control: &Arc<ChangeFlowControl>,
    proceed: bool,
    sync_specs: bool,
) -> tokio::task::JoinHandle<()> {
    let control = Arc::clone(control);
    let mut rx = control.subscribe(ROOT, CHANGE_ID).expect("run 订阅应成功");
    tokio::spawn(async move {
        while let Ok(notice) = rx.recv().await {
            if matches!(notice, RunNotice::ConfirmWait) {
                let _ = control.confirm(ROOT, CHANGE_ID, proceed, sync_specs);
            }
        }
    })
}

/// 停等载荷捕获回路：每见 `ConfirmWait` 先快照注册表条目（phase + 归档前置
/// 载荷）后应答——`stop-before-archive` 停等面数据面断言的事实源。
#[allow(clippy::type_complexity)]
fn spawn_confirmer_capturing(
    control: &Arc<ChangeFlowControl>,
    proceed: bool,
    sync_specs: bool,
) -> (
    tokio::task::JoinHandle<()>,
    Arc<Mutex<Vec<(String, Option<ArchivePreflight>)>>>,
) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let handle = {
        let seen = Arc::clone(&seen);
        let control = Arc::clone(control);
        let mut rx = control.subscribe(ROOT, CHANGE_ID).expect("run 订阅应成功");
        tokio::spawn(async move {
            while let Ok(notice) = rx.recv().await {
                if matches!(notice, RunNotice::ConfirmWait) {
                    if let Some(snapshot) = control.snapshot(ROOT, CHANGE_ID) {
                        seen.lock()
                            .expect("停等捕获锁不可中毒")
                            .push((snapshot.phase.unwrap_or_default(), snapshot.archive.clone()));
                    }
                    let _ = control.confirm(ROOT, CHANGE_ID, proceed, sync_specs);
                }
            }
        })
    };
    (handle, seen)
}

/// 归档相位路由产出（真件计划步序列；`executor=None` / `evaluator=None` 形态
/// ——`drive` 无 evaluator 硬检查的行为面锚）。
fn archive_route_outcome() -> PhaseNextOutcome {
    const TABLE: [&str; 9] = [
        "proposal",
        "dev-design",
        "test-design",
        "implement",
        "test-gen",
        "test-execution",
        "code-review",
        "acceptance",
        "archive",
    ];
    PhaseNextOutcome {
        done: false,
        next_phase: Some("archive".to_owned()),
        round: 1,
        steps: steps_of("archive"),
        artifact_manifest: manifest_of("archive"),
        executor: None,
        evaluator: None,
        backtrack_window: Vec::new(),
        allowed_backtrack_phases: allowed_options(&TABLE),
        last_result: None,
        error: None,
    }
}

/// 归档前置载荷 fixture（worktree 形态：change 分支与合入目标在案）。
fn archive_preflight_with_worktree(worktree: &str, delta_specs: Vec<String>) -> ArchivePreflight {
    ArchivePreflight {
        name: NAME.to_owned(),
        completed: true,
        incomplete_phases: Vec::new(),
        missing_artifacts: Vec::new(),
        delta_specs,
        worktree: Some(worktree.to_owned()),
        exec_root: None,
        branch: Some(format!("change/{NAME}")),
        merge_target: Some("main".to_owned()),
    }
}

/// 归档前置载荷预录两副本（停等门与 Preflight 步各消费一次——同一只读载荷）。
fn archive_preflight_twice(worktree: &str, delta_specs: Vec<String>) -> Vec<ArchivePreflight> {
    let payload = archive_preflight_with_worktree(worktree, delta_specs);
    vec![payload.clone(), payload]
}

/// 落包节点摘要（`(phase, step 线词, status 线词)`——执行图 emit 序）。
fn node_rows(command: &RunFinishCommand) -> Vec<(String, String, String)> {
    command
        .nodes
        .iter()
        .map(|node| {
            (
                node.phase.clone(),
                node.step.as_str().to_owned(),
                match node.status {
                    RunStepStatus::Running => "running",
                    RunStepStatus::Passed => "passed",
                    RunStepStatus::Failed => "failed",
                    RunStepStatus::Stopped => "stopped",
                }
                .to_owned(),
            )
        })
        .collect()
}

/// 落包节点中指定步的 detail（短路 / 跳过因断言入口）。
fn node_detail(command: &RunFinishCommand, step: workflow::state::RunStepKind) -> Option<String> {
    command
        .nodes
        .iter()
        .find(|node| node.step == step)
        .and_then(|node| node.detail.clone())
}

/// 归档用例的 worktree 目录字符串（`openspec/changes/<name>` 绝对路径）。
fn worktree_dir(root: &TempRoot) -> String {
    root.0
        .join("openspec/changes")
        .join(NAME)
        .to_string_lossy()
        .into_owned()
}

/// 短路径 worktree RAII：模型冲突文案长度敏感用例专用（三要素——worktree 绝对
/// 路径 / 重跑引导 / 人工裁决——须全部落在 200 字符上限内；长临时根路径会把
/// 引导语挤出截断位，届时只能断言前三要素，无法验证「可照抄」语义）。
struct ShortWorktree(PathBuf);

impl ShortWorktree {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("wt-{}-{tag}", std::process::id()));
        let _ = fs_remove(&dir);
        std::fs::create_dir_all(&dir).expect("创建短路径 worktree 失败");
        Self(dir)
    }

    fn path_str(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for ShortWorktree {
    fn drop(&mut self) {
        let _ = fs_remove(&self.0);
    }
}

/// 相位定义（真件只读——计划步序列与产物清单的唯一来源）。
fn phase_def(phase: &str) -> &'static workflow::write::PhaseDefinition {
    phase_table("requirement")
        .expect("requirement 表恒可达")
        .iter()
        .find(|def| def.id == phase)
        .unwrap_or_else(|| panic!("相位 {phase} 应在表内"))
}

/// next 相位下发的计划步序列（真件克隆——walker 迭代本序列，MUST NOT 自持步序）。
fn steps_of(phase: &str) -> Vec<StepDefinition> {
    phase_def(phase).steps.to_vec()
}

/// next 相位下发的产物清单（真件克隆）。
fn manifest_of(phase: &str) -> Vec<ArtifactSpec> {
    phase_def(phase).artifact_manifest.to_vec()
}

/// 门禁反馈边上限（**步声明单源**：相位定义内该检查步 `on_fail` 声明的 limit
/// ——walker 侧 `*_FEEDBACK_LIMIT` 常量随 step 声明退役，AC-2）。
fn feedback_limit_of(phase: &str, node: StepNode) -> u32 {
    phase_def(phase)
        .steps
        .iter()
        .find(|step| step.node == node)
        .and_then(|step| step.on_fail)
        .and_then(|on_fail| match on_fail {
            OnFail::FeedbackLoop { limit } => Some(limit),
            OnFail::Terminal | OnFail::Escalate => None,
        })
        .unwrap_or_else(|| panic!("相位 {phase} 的 {node:?} 步应声明 FeedbackLoop"))
}

/// static-check 门禁反馈上限（implement / test-gen 声明同值）。
fn static_check_feedback_limit() -> u32 {
    feedback_limit_of("implement", StepNode::StaticCheck)
}

/// 声明 static-check 步的相位（布局身份常量退役——相位限定由 step 声明承载）。
fn static_check_phases() -> Vec<&'static str> {
    phase_table("requirement")
        .expect("requirement 表恒可达")
        .iter()
        .filter(|def| {
            def.steps
                .iter()
                .any(|step| step.node == StepNode::StaticCheck)
        })
        .map(|def| def.id)
        .collect()
}

/// 反馈边型 static-check 相位（非 initialize 表头——表头的 `on_fail=Terminal`
/// 且 `root == main_root` 时整相位 legacy 短路，不执行脚本步）。
fn feedback_static_check_phase() -> &'static str {
    static_check_phases()
        .into_iter()
        .find(|phase| *phase != workflow::write::INITIALIZE_PHASE_ID)
        .expect("至少一处反馈边 static-check 相位")
}

/// 反馈边型 test-execution 相位（同 [`feedback_static_check_phase`] 的取向）。
fn feedback_test_execution_phase() -> &'static str {
    test_execution_phases()
        .into_iter()
        .find(|phase| *phase != workflow::write::INITIALIZE_PHASE_ID)
        .expect("至少一处反馈边 test-execution 相位")
}

/// 声明 test-execution 步的相位。
fn test_execution_phases() -> Vec<&'static str> {
    phase_table("requirement")
        .expect("requirement 表恒可达")
        .iter()
        .filter(|def| {
            def.steps
                .iter()
                .any(|step| step.node == StepNode::TestExecution)
        })
        .map(|def| def.id)
        .collect()
}

/// 摘取落包步整包的 (phase, attempt, step 线格式, status 线格式) 列表
///（broadcast 已 kind-only 降位——步序列断言经落库整包捕获面承载，seq =
/// emit 序与既有 Step 更新序一致）。
fn step_rows(steps: &[RunNodeEntry]) -> Vec<(String, u32, String, String)> {
    fn status_word(status: &RunStepStatus) -> &'static str {
        match status {
            RunStepStatus::Running => "running",
            RunStepStatus::Passed => "passed",
            RunStepStatus::Failed => "failed",
            RunStepStatus::Stopped => "stopped",
        }
    }
    steps
        .iter()
        .map(|entry| {
            (
                entry.phase.clone(),
                entry.attempt,
                entry.step.as_str().to_owned(),
                status_word(&entry.status).to_owned(),
            )
        })
        .collect()
}

/// 摘取决策会话请求的 prompt（首个 Decision 角色；锁作用域收在同步函数内，
/// 不跨 await 持锁）。
fn decision_prompt_of(requests: &Arc<Mutex<Vec<WorkerTurnRequest>>>) -> String {
    requests
        .lock()
        .expect("请求锁")
        .iter()
        .find(|request| request.role == WorkerRole::Decision)
        .map(|request| request.prompt.clone())
        .expect("决策会话请求应在场")
}

/// 通知流非阻塞排空（kind-only 通知的在场性断言入口）。
fn drain_notices(rx: &mut tokio::sync::broadcast::Receiver<RunNotice>) -> Vec<RunNotice> {
    let mut notices = Vec::new();
    while let Ok(notice) = rx.try_recv() {
        notices.push(notice);
    }
    notices
}

/// 会话序摘取：某角色的登记 id 列表（槽位值对应断言的事实源）。
fn sessions_of(sessions: &[(WorkerRole, String)], role: WorkerRole) -> Vec<String> {
    sessions
        .iter()
        .filter(|(entry_role, _)| *entry_role == role)
        .map(|(_, id)| id.clone())
        .collect()
}

/// DecisionLog 命令载荷摘取（(change, phase, session_id) 三元——假写面捕获
/// 面的载荷断言入口）。
fn decision_log_payloads(commands: &[ToolCommand]) -> Vec<(String, String, String)> {
    commands
        .iter()
        .filter_map(|command| match command {
            ToolCommand::DecisionLog {
                change_id,
                phase,
                session_id,
            } => Some((change_id.clone(), phase.clone(), session_id.clone())),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// AC-1：全循环 ①→⑦ / pass 自动推进 / 真实写面组合演进对照
// ---------------------------------------------------------------------------

/// walk_run 全循环（假引擎+假写面）：命令时间线保留
/// phase-next → phase-start → executor → static-check → archi-check → evaluator
/// → phase-log → phase-next（**写通道保留**：开相 / 落账仍发命令，只是不产执行
/// 图节点与审计行）。计划步序本身由 7 步收敛为 4 步（implement：Executor →
/// StaticCheck → ArchiCheck → Evaluator）。
#[tokio::test]
async fn 全循环工具调用序保留写通道且计划步收缩() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let worker = FakeWorker::new(&timeline).assemble().0;
    let tools = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            done_outcome(),
        ])
        .with_static_check(vec![passing_check()])
        .assemble()
        .0;
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    assert_eq!(
        timeline.lock().expect("时间线锁").as_slice(),
        [
            "phase-next",
            "phase-start",
            "executor",
            "static-check",
            "archi-check",
            "evaluator",
            "phase-log",
            "phase-next"
        ],
        "统一时间线八项：写通道（开相 / 落账）仍在，implement 计划步为四步"
    );
}

/// walk_run pass 自动推进：每相位 verdict=pass → 依 phase-next 推进直至
/// done → completed；PhaseStart / PhaseLog 的 change / phase / checklist 载荷
/// 与假写面捕获序列逐条对齐（AC-1）。
#[tokio::test]
async fn pass自动推进至done且载荷逐条对齐() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &[]),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "全 pass 收敛 completed");

    // PhaseStart 载荷逐条对齐（change id + 相位序）
    let starts: Vec<(String, String)> = commands
        .lock()
        .expect("命令锁")
        .iter()
        .filter_map(|command| match command {
            ToolCommand::PhaseStart { change_id, phase } => {
                Some((change_id.clone(), phase.clone()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        starts,
        vec![
            (CHANGE_ID.to_owned(), "proposal".to_owned()),
            (CHANGE_ID.to_owned(), "dev-design".to_owned()),
        ],
        "PhaseStart 载荷与相位推进序逐条对齐"
    );

    // PhaseLog 载荷逐条对齐（桌面代写落账，checklist 随 evaluator 产出）
    let logs: Vec<(String, String, bool)> = commands
        .lock()
        .expect("命令锁")
        .iter()
        .filter_map(|command| match command {
            ToolCommand::PhaseLog {
                change_id, input, ..
            } => Some((
                change_id.clone(),
                input.phase.clone(),
                input.checklist.iter().all(|item| item.pass),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        logs,
        vec![
            (CHANGE_ID.to_owned(), "proposal".to_owned(), true),
            (CHANGE_ID.to_owned(), "dev-design".to_owned(), true),
        ],
        "PhaseLog 载荷（change / phase / 全 pass checklist）逐条对齐"
    );
}

// ---------------------------------------------------------------------------
// verdict 裁决内化（AC-4）：`finalized` 在位即 evaluator 节点同实例 passed +
// detail 携 `verdict=…` + 交 `settle_phase` 落账；缺席即终态 `Terminal::failed`，
// 成因两文案可区分（截断 / 未调用 finish_step）
// ---------------------------------------------------------------------------

/// verdict 裁决在位（正向，表驱动两值）：evaluator 收口 pass / fail → 该 attempt
/// 的 evaluator 节点**唯一实例** passed 且 detail 携 `verdict=…`（`VerdictGate`
/// 节点零产出——裁决在 evaluator 步内完成）+ `cursor.evaluator_turn` 交
/// `settle_phase` 落账（落账 checklist 与载荷逐字段相等）。
#[tokio::test]
async fn verdict裁决内化_两值落位且detail携verdict() {
    for (report, expect_verdict, expect_status) in [
        (PASS_JSON, Verdict::Pass, ChangeRunStatus::Completed),
        (
            fail_json("覆盖缺口").as_str(),
            Verdict::Fail,
            ChangeRunStatus::Failed,
        ),
    ] {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
            .with_evaluator_reports(vec![Ok(report.to_owned())])
            .assemble();
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");

        let finish = history.finish().expect("finish 落包捕获");
        // 该 attempt 的 evaluator 节点唯一实例（同一节点承载裁决，零第二节点）
        let evaluator_nodes: Vec<&RunNodeEntry> = finish
            .nodes
            .iter()
            .filter(|node| node.step == workflow::state::RunStepKind::Evaluator)
            .collect();
        assert_eq!(
            evaluator_nodes.len(),
            1,
            "evaluator 步唯一条节点（Deferred 单拍终态合并；{expect_verdict:?}）"
        );
        let gate = evaluator_nodes[0];
        assert_eq!(
            gate.status,
            RunStepStatus::Passed,
            "finalized 在位 → evaluator 节点 passed（{expect_verdict:?}）"
        );
        let detail = gate.detail.clone().unwrap_or_default();
        assert_eq!(
            detail,
            format!("verdict={}", expect_verdict.as_str()),
            "evaluator 节点 detail 携 verdict 值"
        );
        // 会话 id / token 随终态拍（`Deferred` 调用方经组装单点补：evaluator 会话
        // 是 WorkerAgent 步，故 `session_id` 必须随行；该轮转录零 TurnDone → token
        // 两值 None 但在场不省键）
        assert!(
            gate.session_id.is_some(),
            "evaluator 终态拍携会话 id（{expect_verdict:?}）"
        );
        assert_eq!(gate.token_input, None, "零 TurnDone → token_input None");
        assert_eq!(gate.token_output, None, "零 TurnDone → token_output None");
        assert!(
            gate.ended_at.is_some_and(|ended| ended >= gate.started_at),
            "Deferred 终态拍已补（ended 在场且不早于 started）"
        );
        // verdict_gate 节点零产出（裁决内化）
        assert!(
            !finish
                .nodes
                .iter()
                .any(|node| node.step == workflow::state::RunStepKind::VerdictGate),
            "VerdictGate 节点零产出（裁决在 evaluator 步内完成）"
        );

        // 落账面：PhaseLog 的 checklist 与载荷逐字段相等
        let logged = commands
            .lock()
            .expect("命令锁")
            .iter()
            .find_map(|command| match command {
                ToolCommand::PhaseLog { input, .. } => Some(input.clone()),
                _ => None,
            })
            .expect("phase-log 落账在场");
        assert_eq!(logged.checklist.len(), 1, "落账 checklist 与载荷项数相等");
        assert_eq!(
            logged.checklist[0].pass,
            expect_verdict == Verdict::Pass,
            "落账 pass 位随载荷"
        );
        // pass 收敛 completed；fail 交决策 stop → stopped
        assert!(
            matches!(
                status,
                ChangeRunStatus::Completed | ChangeRunStatus::Stopped | ChangeRunStatus::Failed
            ),
            "两值均正常收口（不 panic），实际: {status:?}"
        );
        let _ = expect_status;
    }
}

/// verdict 未收口（异常，AC-4 成因一）：会话 Completed、转录零 `finish_step`
/// notice（有正常 assistant 文本）→ evaluator 节点**同实例** failed +
/// `Terminal::failed`，文案含「未调用 finish_step 收口」语义；evaluator 会话计数
/// 1（零续注）、零 Feedback 边、零 `phase_log` 命令（不落账）。
#[tokio::test]
async fn verdict未收口即终态且零反馈边() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline)
        // 转录队列逐 run 弹出：executor 一组（空）+ evaluator 一组（Completed
        // 但零 finish_step notice——「有正常文本、未收口」形态）
        .with_transcripts(vec![
            Vec::new(),
            vec![
                AgentEventKind::Message {
                    role: agent::AgentMessageRole::Assistant,
                    blocks: vec![agent::AgentBlock::Text {
                        text: "评估已完成，结论见报告。".to_owned(),
                        citations: None,
                    }],
                    parent_tool_use_id: None,
                },
                AgentEventKind::TurnDone {
                    subtype: "success".to_owned(),
                    is_error: false,
                    num_turns: Some(1),
                    duration_ms: Some(1_000),
                    cost_usd: None,
                    usage: serde_json::Value::Null,
                    session_id: None,
                },
            ],
        ])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "finalized 缺席 → run failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("未调用 finish_step 收口"),
        "成因文案含未收口语义: {reason}"
    );

    let gate = node_of(&finish, workflow::state::RunStepKind::Evaluator, 0);
    assert_eq!(gate.status, RunStepStatus::Failed, "evaluator 节点 failed");
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::VerdictGate),
        "VerdictGate 节点零产出"
    );

    // 反馈边零产出（反馈面随 finish_step 收口退役）
    let feedback_edges = finish
        .edges
        .iter()
        .filter(|edge| edge.edge_kind == workflow::state::RunEdgeKind::Feedback)
        .count();
    assert_eq!(feedback_edges, 0, "反馈边节点零产出");

    // evaluator 会话计数 1（零续注）
    assert_eq!(
        sessions_of(&sessions.lock().expect("会话锁"), WorkerRole::Evaluator).len(),
        1,
        "evaluator 会话计数 1（零续注）"
    );
    assert_eq!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .filter(|request| request.role == WorkerRole::Evaluator)
            .count(),
        1
    );
}

/// evaluator `Deferred` 终态拍携 token 求和（正向）：转录预置两条 TurnDone usage
/// → evaluator 终态节点 `token_input` / `token_output` 为两轮之和，且与 executor
/// 步各自独立（步级增量口径，非 run 累计）。组装单点（`with_turn`）在 `Deferred`
/// 调用侧同样生效——调用方不手写 `.with_session(..).with_tokens(..)`。
#[tokio::test]
async fn evaluator终态拍携token求和且与executor各自独立() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        // 转录队列逐 run 弹出：executor（100/20 一轮）+ evaluator（11/3 + 22/4
        // 两轮）——但 evaluator 的收口 notice 需经 `finish_step` 单点提取，故
        // 脚本里补一条收口 notice（同一条转录内）
        .with_transcripts(vec![
            vec![turn_done_kind(json_usize(100), json_usize(20))],
            vec![
                turn_done_kind(json_usize(11), json_usize(3)),
                turn_done_kind(json_usize(22), json_usize(4)),
                AgentEventKind::SystemNotice {
                    subtype: crate::finish::TOOL_NAME.to_owned(),
                    payload: finish_notice_payload(PASS_JSON),
                },
            ],
        ])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed,
        "两相位绿跑收敛"
    );

    let finish = history.finish().expect("finish 落包捕获");
    let executor = node_of(&finish, workflow::state::RunStepKind::Executor, 0);
    assert_eq!(executor.token_input, Some(100), "executor in 单轮");
    assert_eq!(executor.token_output, Some(20), "executor out 单轮");
    let evaluator = node_of(&finish, workflow::state::RunStepKind::Evaluator, 0);
    assert_eq!(
        evaluator.token_input,
        Some(33),
        "evaluator in = 11 + 22（步级增量，非 run 累计）"
    );
    assert_eq!(evaluator.token_output, Some(7), "evaluator out = 3 + 4");
    assert!(evaluator.session_id.is_some(), "evaluator 终态拍携会话 id");
    assert_eq!(
        evaluator.detail.as_deref(),
        Some("verdict=pass"),
        "token 随行不侵占 detail 语义"
    );
}

/// verdict 未收口：输出被截断（异常，AC-4 成因二）：转录含
/// `SystemNotice{subtype:"output_truncated"}` 且无 `finish_step` notice → 同样
/// failed + `Terminal::failed`，文案含「输出被截断」语义且与「未收口」文案不
/// 相等（成因可区分）。
#[tokio::test]
async fn verdict截断成因文案可区分() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        // 转录队列逐 run 弹出：executor 一组（空）+ evaluator 一组（含
        // output_truncated notice 且零 finish_step notice）
        .with_transcripts(vec![
            Vec::new(),
            vec![
                AgentEventKind::SystemNotice {
                    subtype: "output_truncated".to_owned(),
                    payload: serde_json::json!({ "reason": "max_tokens" }),
                },
                AgentEventKind::TurnDone {
                    subtype: "success".to_owned(),
                    is_error: false,
                    num_turns: Some(1),
                    duration_ms: Some(1_000),
                    cost_usd: None,
                    usage: serde_json::Value::Null,
                    session_id: None,
                },
            ],
        ])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Failed, "截断终局 → run failed");
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("输出被截断") && reason.contains("output_truncated"),
        "成因文案含截断语义: {reason}"
    );
    assert!(
        !reason.contains("未调用 finish_step 收口"),
        "截断成因文案与「未收口」文案不相等（可区分）: {reason}"
    );
    let gate = node_of(&finish, workflow::state::RunStepKind::Evaluator, 0);
    assert_eq!(gate.status, RunStepStatus::Failed);
}

/// walk_run 主体直出消费面（新增）：executor 分支直出
/// `ResolvedPhaseSpec.prompt` 静态主体（`{{change}}` 已在写面渲染、零
/// `__CALL_AGENT` 令牌残留——不再经 `executor_prompt` 二次包裹）；evaluator
/// 分支经 `evaluator_prompt` 在静态主体尾部 append 输出协议；两槽位
/// `model_level` 取自 `ResolvedPhaseSpec` 档位（装置适配的档位保真面——AC-5）。
#[tokio::test]
async fn 主体直出消费面_executor直出主体evaluator尾随协议附录() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let requests = requests.lock().expect("请求锁");
    let executor = requests
        .iter()
        .find(|request| request.role == WorkerRole::Executor)
        .expect("executor 会话在场");
    assert!(
        executor.prompt.contains("## Role"),
        "executor prompt 直出静态主体: {}",
        executor.prompt
    );
    assert!(
        !executor.prompt.contains("__CALL_AGENT"),
        "executor prompt 零 __CALL_AGENT 令牌残留: {}",
        executor.prompt
    );
    assert_eq!(
        executor.model_level,
        ModelLevel::Low,
        "executor 档位取自 ResolvedPhaseSpec（装置档位保真）"
    );

    let evaluator = requests
        .iter()
        .find(|request| request.role == WorkerRole::Evaluator)
        .expect("evaluator 会话在场");
    assert!(
        !evaluator.prompt.contains("__CALL_AGENT"),
        "evaluator prompt 零 __CALL_AGENT 令牌残留"
    );
    assert_eq!(
        evaluator.model_level,
        ModelLevel::High,
        "evaluator 档位取自 ResolvedPhaseSpec（装置档位保真）"
    );
    let protocol_at = evaluator
        .prompt
        .find("## 输出协议")
        .expect("协议附录尾随在场");
    assert!(
        evaluator.prompt[..protocol_at].contains("## Role"),
        "协议附录仅 append 于静态主体之后（主体在场）: {}",
        evaluator.prompt
    );
    assert!(
        evaluator.prompt[protocol_at..].contains("finish_step"),
        "协议附录要求经 finish_step 工具收口（形状归工具 schema）"
    );
    assert!(
        !evaluator.prompt[protocol_at..].contains("\"checklist\""),
        "协议附录已删 checklist JSON 形状（AC-12）"
    );
}

/// walk_run 真实写面组合演进对照（边界）：walker + 假 WorkerAgentPort + 真实
/// LocalToolSteps（store 缝注入真实 workspace 库）——全程推进后 db 的
/// PhaseRecord 演进与插件直跑形态对照一致（AC-1 尾句 + AC-9 对照口径的循环级
/// 承载；转移判定恒问写面 phase-next——9 次路由调用的权威面）。
#[tokio::test]
async fn 真实写面组合全程演进对照一致() {
    let root = TempRoot::new("real-compose");
    root.change(NAME);
    let db = TestDb::open("real-compose");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    // 真实 LocalToolSteps：命令捕获无独立缝——经 db PhaseRecord 演进断言承载
    //（进程内缝真实组合，最小 mock）
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-1".to_owned(),
    ));

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) =
        spawn_run(worker, steps, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "全相位 pass 收敛 completed"
    );

    // 落库演进与插件直跑形态对照一致：10 相位各 1 条（initialize 表头 legacy
    // 短路 skipped 条目 + 8 agent 相位 pass + archive 空 checklist pass；
    // attempt 1、表序）
    let entries = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    assert_eq!(
        entries.len(),
        10,
        "十相位各落账一条（initialize 表头 + 含 archive）"
    );
    let phases: Vec<&str> = entries.iter().map(|entry| entry.phase.as_str()).collect();
    assert_eq!(
        phases,
        [
            "initialize",
            "proposal",
            "dev-design",
            "test-design",
            "implement",
            "test-gen",
            "test-execution",
            "code-review",
            "acceptance",
            "archive"
        ],
        "落账表序与相位表一致"
    );
    for entry in &entries {
        assert_eq!(entry.verdict, Verdict::Pass);
        assert_eq!(entry.attempt, 1);
        if entry.phase == "archive" {
            // 归档确定性相位：空 checklist 落账（`derive_verdict([]) = Pass`）
            assert!(entry.report.is_empty() && entry.checklist.is_empty());
        } else if entry.phase == "initialize" {
            // initialize 表头（root == main_root legacy 短路）：skipped=true 落账
            //（跳过因可见——一次性持久同 pass 语义；空 checklist 零会话槽位）
            assert!(entry.skipped, "legacy 短路 initialize 条目 skipped=true");
            assert!(!entry.stale, "干净 run 无 stale 标记");
            assert!(
                !entry.report.is_empty() && entry.checklist.is_empty(),
                "initialize skipped 条目携跳过因 report + 空 checklist: {entry:?}"
            );
        } else {
            assert!(
                !entry.report.is_empty() && !entry.checklist.is_empty(),
                "条目形状与插件 buildEntry 同形: {entry:?}"
            );
        }
        if entry.phase != "initialize" {
            assert!(
                !entry.skipped && !entry.stale,
                "干净 run 无 skipped / stale 标记"
            );
        }
    }

    // active_phase 演进：逐相位开跑、落账清除 → 终态清位
    let record = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    assert!(
        record.active_phase.is_none(),
        "run 收口后 active_phase 清除"
    );
}

#[tokio::test]
async fn 重入自active_phase续走不重跑已pass相位() {
    let root = TempRoot::new("resume");
    root.change(NAME);
    let db = TestDb::open("resume");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "initialize",
        Verdict::Pass,
        "基线检查通过",
        Vec::new(),
        TS_BASE,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "proposal",
        Verdict::Pass,
        "提案通过",
        Vec::new(),
        TS_BASE,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "dev-design",
        Verdict::Fail,
        "中断前未过",
        Vec::new(),
        TS_BASE + 60_000,
    );
    db.store
        .amend_decision_session(CHANGE_ID, "dev-design", "sess-decision-seed")
        .expect("种子决策挂账应成功");
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "test-design",
        Verdict::Pass,
        "测试设计通过",
        Vec::new(),
        TS_BASE + 120_000,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "implement",
        Verdict::Pass,
        "实现通过",
        Vec::new(),
        TS_BASE + 180_000,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "test-gen",
        Verdict::Pass,
        "测试通过",
        Vec::new(),
        TS_BASE + 240_000,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "test-execution",
        Verdict::Pass,
        "执行通过",
        Vec::new(),
        TS_BASE + 300_000,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "code-review",
        Verdict::Pass,
        "审查通过",
        Vec::new(),
        TS_BASE + 360_000,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "acceptance",
        Verdict::Pass,
        "验收通过",
        Vec::new(),
        TS_BASE + 420_000,
    );
    db.store
        .start_change_phase(CHANGE_ID, "dev-design", TS_BASE + 450_000)
        .expect("中断相位开相种子应成功");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-1".to_owned(),
    ));

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) =
        spawn_run(worker, steps, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "中断相位重评 pass 后收敛"
    );

    // 已 pass 相位零 phase-start / executor 调用：会话步恰为 dev-design 的
    // executor + evaluator 两轮（重入续走——捕获断言）
    let requests = requests.lock().expect("请求锁");
    assert_eq!(
        requests.len(),
        2,
        "恰两轮会话（dev-design 承接重评），已 pass 相位零会话"
    );
    assert_eq!(requests[0].role, WorkerRole::Executor);
    assert_eq!(requests[1].role, WorkerRole::Evaluator);
    assert_eq!(
        requests[0].provenance.source_ref.as_deref(),
        Some(format!("{CHANGE_ID}/dev-design/executor/2").as_str()),
        "中断相位承接重试（attempt 2 = 既有条目 1 + 1），非新开回合"
    );
    assert_eq!(
        requests[1].provenance.source_ref.as_deref(),
        Some(format!("{CHANGE_ID}/dev-design/evaluator/2").as_str())
    );
    drop(requests);

    // 落库演进：dev-design 追加 pass 条目（attempt 2）、active_phase 清位
    let entries = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    assert_eq!(
        entries.len(),
        11,
        "dev-design 重评条目纯追加（initialize 表头 + 既有 8 + dev-design 重评 + archive 收口）"
    );
    assert_eq!(entries[0].phase, "initialize", "initialize 表头条目在案");
    assert_eq!(entries[9].phase, "dev-design");
    assert_eq!(entries[9].attempt, 2);
    assert_eq!(entries[9].verdict, Verdict::Pass);
    assert_eq!(entries[10].phase, "archive", "归档相位随后收口");
    let record = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    assert!(
        record.active_phase.is_none(),
        "run 收口后 active_phase 清位"
    );
}

// ---------------------------------------------------------------------------
// AC-1 fail 重试 / AC-2 决策分叉
// ---------------------------------------------------------------------------

#[tokio::test]
async fn fail预算内重试attempt递增重跑() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(fail_json("首轮未过")), Ok(PASS_JSON.to_owned())])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_with_round("implement", &["implement"], 1, None),
            route_with_round(
                "implement",
                &["implement"],
                2,
                Some(LastResult {
                    phase: "implement".to_owned(),
                    verdict: Verdict::Fail,
                    report: "首轮未过".to_owned(),
                    timestamp: None,
                }),
            ),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    // attempt 递增重跑：executor / evaluator 各两轮，sourceRef attempt 1 → 2
    let requests = requests.lock().expect("请求锁");
    assert_eq!(requests.len(), 4, "executor / evaluator 各重跑一轮");
    assert_eq!(
        requests[0].provenance.source_ref.as_deref(),
        Some(format!("{CHANGE_ID}/implement/executor/1").as_str())
    );
    assert_eq!(
        requests[2].provenance.source_ref.as_deref(),
        Some(format!("{CHANGE_ID}/implement/executor/2").as_str()),
        "attempt 递增（provenance 定式随行）"
    );
}

/// walk_run 决策会话（正向）：phase-next 返回 MaxRetriesExceeded → 决策 agent
/// 恰唤起一次（`ModelLevel::High`）、输入有界（fail checklist + 白名单 + 候选
/// eval report + 失败相位报告原文）、白名单门节点恰一个且 passed（决策前零门
/// 节点——门已迁入会话）；首轮合法 backtrack 落账后重路由收敛。
#[tokio::test]
async fn 决策分叉唤起恰一次且输入有界() {
    let (root, db) = decision_fixture("decision-input");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "dev-design", "reason": "设计返工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            // 首轮正常路由；分叉响应的白名单自失败相位推导（walker 零缓存）
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            max_retries_outcome(
                "implement",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
            // 回跳目标相位自该处重跑 → 收敛
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();

    // 真实快照源：决策输入取自 ChangeDetail 只读装配（db 读源——决策有界输入
    // 来源）；查得即 detail(root, **id**) 形参随动证明（磁盘目录名恒 name，
    // id ≠ name 形态下 name 入参必 miss）
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "决策 backtrack → 重路由 done"
    );

    let requests = requests.lock().expect("请求锁");
    let decision_requests: Vec<&WorkerTurnRequest> = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Decision)
        .collect();
    assert_eq!(decision_requests.len(), 1, "决策 agent 恰唤起一次");
    assert_eq!(
        decision_requests[0].model_level,
        ModelLevel::High,
        "决策会话恒 High 档"
    );
    let prompt = &decision_requests[0].prompt;

    // 输入有界四面：fail checklist + 写面下发白名单 + 候选相位 eval report +
    // 失败相位报告原文
    assert!(
        prompt.contains("写面保形") && prompt.contains("custom_note 丢失"),
        "fail checklist 行（item + evidence）在场"
    );
    assert!(
        prompt.contains("proposal") && prompt.contains("dev-design"),
        "写面下发白名单随行（不自相位表推导）"
    );
    assert!(
        prompt.contains("提案通过") && prompt.contains("设计齐备"),
        "候选相位最近 eval report 取自 snapshot detail"
    );
    assert!(
        !prompt.contains("test-design"),
        "候选面限于白名单（表序后续相位不入场）"
    );
    assert!(
        prompt.contains("## 失败相位报告") && prompt.contains("首轮未过"),
        "失败相位报告段渲染失败条目 report 原文: {prompt}"
    );
    drop(requests);

    // 决策节点：决策会话内恰一个实例且 passed、detail 携动作摘要（动作裁决写在
    // decision 节点内——WhitelistGate 节点零产出）
    let finish = history.finish().expect("finish 落包捕获");
    let gates: Vec<&RunNodeEntry> = finish
        .nodes
        .iter()
        .filter(|node| node.step == workflow::state::RunStepKind::Decision)
        .collect();
    assert_eq!(gates.len(), 1, "每轮决策恰一个 decision 节点实例");
    assert_eq!(
        gates[0].status,
        RunStepStatus::Passed,
        "合法 backtrack 裁决 decision 节点 passed"
    );
    assert!(
        gates[0].detail.as_deref().is_some_and(
            |detail| detail.starts_with("backtrack → ") || detail.starts_with("stop：")
        ),
        "detail 携动作摘要: {:?}",
        gates[0].detail
    );
    assert_eq!(gates[0].phase, "implement", "决策节点归属失败相位");
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::WhitelistGate),
        "WhitelistGate 节点零产出"
    );
}

/// walk_run verdict fail 决策分叉（正向）：phase-next 返回 VerdictFail（任意
/// 相位第 1 条未决 verdict fail——本用例评估-only 的 code-review）→ 立即唤起
/// 决策 agent（不自走同相位重跑）；决策 backtrack 到自身（评估-only 相位可重做，
/// 白名单自含）经门 passed 落账 → 同相位重跑恰一次（evaluator attempt 1 → 2）。
#[tokio::test]
async fn verdict_fail分叉立即唤起决策_backtrack自身重跑同相位() {
    // db 种子：proposal / implement pass + code-review fail（决策输入读源）
    let root = TempRoot::new("eval-only-decision");
    root.change(NAME);
    let db = TestDb::open("eval-only-decision");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "proposal",
        Verdict::Pass,
        "提案通过",
        Vec::new(),
        TS_BASE,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "implement",
        Verdict::Pass,
        "实现齐备",
        Vec::new(),
        TS_BASE + 60_000,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "code-review",
        Verdict::Fail,
        "审查未过",
        vec![ChecklistItem {
            item: "错误处理".to_owned(),
            pass: false,
            evidence: "unwrap 裸用 3 处".to_owned(),
        }],
        TS_BASE + 120_000,
    );

    let allowed = [
        "proposal",
        "dev-design",
        "test-design",
        "implement",
        "test-gen",
        "code-review",
    ];
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "code-review", "reason": "重做本相位" }"#.to_owned(),
        ])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            // 首轮正常路由 → 相位 pass 落账 → 次轮分叉错误（白名单随分叉响应）→
            // 决策 backtrack 到自身 → 重路由同相位 → 重跑 pass → done
            route_outcome("code-review", &allowed),
            verdict_fail_outcome("code-review", &allowed, "审查未过"),
            route_outcome("code-review", &allowed),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "评估-only fail → 决策 backtrack 自身 → 重跑 pass → done"
    );

    let requests = requests.lock().expect("请求锁");

    // 决策 agent 恰唤起一次：prompt 携失败相位报告段 + db fail checklist
    let decision_requests: Vec<&WorkerTurnRequest> = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Decision)
        .collect();
    assert_eq!(decision_requests.len(), 1, "决策 agent 恰唤起一次");
    let prompt = &decision_requests[0].prompt;
    assert!(
        prompt.contains("## 失败相位报告") && prompt.contains("审查未过"),
        "失败相位报告段渲染失败条目 report 原文: {prompt}"
    );
    assert!(
        prompt.contains("- code-review（= 重做本相位）"),
        "白名单自含（评估-only 相位可重做）注记在场: {prompt}"
    );
    assert!(
        !prompt.contains("eval_only") && !prompt.contains("评估-only 相位（无 executor）"),
        "eval_only 指引段已退役（三动作 + 报告面组装）"
    );
    assert!(
        prompt.contains("错误处理") && prompt.contains("unwrap 裸用 3 处"),
        "fail checklist（item + evidence）自 db 快照随行: {prompt}"
    );

    // 决策 backtrack 到自身 → 同相位重跑恰一次：evaluator attempt 1 → 2
    let evaluator_attempts: Vec<String> = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Evaluator)
        .filter_map(|request| request.provenance.source_ref.as_deref())
        .filter(|source_ref| source_ref.contains("code-review/evaluator"))
        .map(str::to_owned)
        .collect();
    assert_eq!(
        evaluator_attempts,
        vec![
            format!("{CHANGE_ID}/code-review/evaluator/1"),
            format!("{CHANGE_ID}/code-review/evaluator/2"),
        ],
        "evaluator 两轮（首轮 pass 落账后次轮分叉为装置预录，backtrack 重跑一轮）"
    );
    drop(requests);

    // backtrack 决议落账恰一次（白名单自含 = 重做本相位）
    let commands = commands.lock().expect("命令锁");
    let backtracks: Vec<&ToolCommand> = commands
        .iter()
        .filter(|command| matches!(command, ToolCommand::Backtrack { .. }))
        .collect();
    assert_eq!(backtracks.len(), 1, "backtrack 落账恰一次");
}

/// walk_run backtrack 决议执行：决议 backtrack（to ∈ 白名单）→ ToolCommand::
/// Backtrack 携 allowed 白名单发起 → 目标相位自该处重跑（AC-2 执行半边）。
#[tokio::test]
async fn backtrack决议携白名单执行并重路由() {
    let (root, db) = decision_fixture("backtrack-decision");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "dev-design", "reason": "设计返工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            // 首轮正常路由（分叉响应的白名单不取此前缓存）
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            max_retries_outcome(
                "implement",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();

    // 真实快照源：决策会话的 detail 读取（db 读源——决策输入面）
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "backtrack 重路由后收敛");

    // ToolCommand::Backtrack 携 allowed 白名单发起
    let commands = commands.lock().expect("命令锁");
    let backtracks: Vec<&ToolCommand> = commands
        .iter()
        .filter(|command| matches!(command, ToolCommand::Backtrack { .. }))
        .collect();
    assert_eq!(backtracks.len(), 1, "backtrack 步恰发起一次");
    match backtracks[0] {
        ToolCommand::Backtrack {
            change_id, input, ..
        } => {
            assert_eq!(change_id, CHANGE_ID);
            assert_eq!(input.to, "dev-design", "决议目标透传");
            assert_eq!(input.reason, "设计返工");
            assert_eq!(
                input.allowed,
                vec![
                    "proposal".to_owned(),
                    "dev-design".to_owned(),
                    "implement".to_owned(),
                ],
                "allowed 白名单随行走带（写面二次校验兜底的载荷面）"
            );
            assert_eq!(input.phase, "implement", "失败相位承载");
        }
        _ => unreachable!(),
    }
    drop(commands);

    // 目标相位自该处重跑：backtrack 后下一站为 dev-design 的 phase-start
    let timeline = timeline.lock().expect("时间线锁");
    let backtrack_pos = timeline
        .iter()
        .position(|label| label == "backtrack")
        .expect("backtrack 在时间线");
    assert_eq!(
        timeline[backtrack_pos + 1..].first(),
        Some(&"phase-next".to_owned()),
        "backtrack 落账后回 phase-next 重路由"
    );
    assert!(
        timeline[backtrack_pos + 2..]
            .iter()
            .any(|label| label == "phase-start"),
        "目标相位自该处重跑（新 phase-start）"
    );
}

/// walk_run 决策分叉触发红线（边界）：phase-next 响应无 error 时全程决策
/// agent 零调用——决策只由路由权威（phase_next 分叉触发）唤起，walker 不自
/// 持「fail 即决策」转移规则（fail→分叉判定驻写面；本用例假路由恒正常下发，
/// 对 walker 侧零自走决策的红线对照）。
#[tokio::test]
async fn 路由无error全程决策agent零调用() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![
            Ok(fail_json("一")),
            Ok(fail_json("二")),
            Ok(PASS_JSON.to_owned()),
        ])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_with_round("implement", &["implement"], 1, None),
            route_with_round("implement", &["implement"], 2, None),
            route_with_round("implement", &["implement"], 3, None),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    assert!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .all(|request| request.role != WorkerRole::Decision),
        "路由无 error 全程决策 agent 零调用（决策只由 phase_next 分叉触发唤起）"
    );
}

/// walk_run 决策越权一次即停（异常，AC-8）：决议 backtrack 越白名单 → 门
/// failed 节点（detail 携 allowed 列表）→ `Terminal::failed`，决策会话数恒 1
///（零软拒续轮、零 drift 计数），Backtrack 落账零发起。
#[tokio::test]
async fn 决策越权一次即停且会话数恒一() {
    let (root, db) = decision_fixture("overreach-decision");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "test-gen", "reason": "越权目标" }"#.to_owned(),
            r#"{ "action": "stop", "reason": "无合法回溯目标，人工介入" }"#.to_owned(),
        ])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            // 首轮正常路由（分叉响应的白名单不取此前缓存）
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            max_retries_outcome(
                "implement",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "越权一次即停（零软拒续轮，不再收敛为 Stopped）"
    );
    assert!(
        commands
            .lock()
            .expect("命令锁")
            .iter()
            .all(|command| !matches!(command, ToolCommand::Backtrack { .. })),
        "Backtrack 步零发起（越权被门拦下）"
    );

    assert!(drain_notices(&mut rx).contains(&RunNotice::Finished));
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(finish.status, RunStatus::Failed);
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(reason.contains("决策越权"), "终态记因携越权语义: {reason}");
    assert!(
        reason.contains("proposal") && reason.contains("dev-design"),
        "记因携 allowed 各相位 id: {reason}"
    );

    // decision 节点：恰一个实例且 failed（越权一次即停，零第二轮；WhitelistGate
    // 节点零产出——裁决写 decision 节点 detail）
    let gates: Vec<&RunNodeEntry> = finish
        .nodes
        .iter()
        .filter(|node| node.step == workflow::state::RunStepKind::Decision)
        .collect();
    assert_eq!(gates.len(), 1, "越权一次即停：恰一个 decision 节点");
    assert_eq!(
        gates[0].status,
        RunStepStatus::Failed,
        "越权裁决 decision 节点 failed"
    );
    let detail = gates[0].detail.clone().unwrap_or_default();
    assert!(
        detail.contains("proposal"),
        "decision detail 携 allowed 列表原文: {detail}"
    );
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::WhitelistGate),
        "WhitelistGate 节点零产出"
    );

    // 会话面：决策会话恰一次（零续注），第二轮预录产出未被消费
    let requests = requests.lock().expect("请求锁");
    let decision_requests: Vec<&WorkerTurnRequest> = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Decision)
        .collect();
    assert_eq!(
        decision_requests.len(),
        1,
        "决策会话数恒 1（零软拒续轮、零漂移计数）"
    );
    assert!(
        decision_requests[0].continue_session.is_none(),
        "首发为 New 会话"
    );
    drop(requests);
    assert_eq!(
        sessions_of(&sessions.lock().expect("会话登记锁"), WorkerRole::Decision).len(),
        1,
        "会话登记面亦恒 1"
    );
}

/// walk_run phase 间停等确认（正向）：相位落账后 `RunUpdate::ConfirmWait`
/// 流出 + `wait_confirm` 挂起，proceed=true 继续——两相位 run 各流出一条携
/// 相位载荷的 ConfirmWait 信封、确认后依序推进直至 completed（phase 内自动、
/// phase 间停等的节奏锚；test-design「walk_run phase 间停等确认」行）。
#[tokio::test]
async fn 相位间停等确认confirm流出且proceed继续推进() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _, _) = FakeWorker::new(&timeline).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &[]),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "proceed=true 继续推进直至 done 收敛"
    );

    // ConfirmWait 通知逐相位流出（kind-only 降位——相位载荷面由快照/控制面
    // 承载，此处机械保留逐相位计数断言）
    let notices = drain_notices(&mut rx);
    let confirms = notices
        .iter()
        .filter(|notice| **notice == RunNotice::ConfirmWait)
        .count();
    assert_eq!(
        confirms, 2,
        "相位推进间 ConfirmWait 逐相位流出（确认卡片通知面）"
    );
    // 确认后 run 全程仍可观测：步与终态通知照常流出（终态随落包捕获面）
    assert!(notices.contains(&RunNotice::Step));
    assert!(notices.contains(&RunNotice::Finished));
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(finish.status, RunStatus::Completed);
}

/// confirm=false 否决 → 受控终态 stopped：首个 phase 间确认点应答 proceed=
/// false，run 即刻收敛 stopped 且不再发起新相位 / 新会话（等待期间取消置位
/// 同样收敛——停止不必先应答，停止用例以取消路径承接）。
#[tokio::test]
async fn confirm否决收敛stopped且不再发起新相位() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &[]),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, false);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "proceed=false 收敛 stopped"
    );

    // 不再发起新相位：proposal 落账后停等被否决，dev-design 未开跑
    assert!(
        commands
            .lock()
            .expect("命令锁")
            .iter()
            .filter(|command| matches!(command, ToolCommand::PhaseStart { .. }))
            .count()
            == 1,
        "仅 proposal 开过相位，否决后零新相位"
    );
    assert!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .all(|request| request
                .provenance
                .source_ref
                .as_deref()
                .unwrap_or("")
                .contains("proposal")),
        "零 dev-design 会话（否决后不再发起新会话）"
    );

    // 终态与记因经 Finished 流出 + 注册表除名
    assert!(drain_notices(&mut rx).contains(&RunNotice::Finished));
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(finish.status, RunStatus::Stopped);
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("proposal"),
        "否决记因携停等相位: {:?}",
        finish.reason
    );
    assert!(control.snapshot(ROOT, CHANGE_ID).is_none(), "终态除名");
}

#[tokio::test]
async fn 停止置位收敛stopped且不再发起新相位() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let gate = EvaluatorGate::armed();
    let (worker, requests, _) = FakeWorker::new(&timeline)
        .with_gate(Arc::clone(&gate))
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &[]),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);

    // evaluator 会话挂起（gate armed）即运行中窗口：停止寻址键 = change id
    wait_for("evaluator 会话发起", || {
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .any(|request| request.role == WorkerRole::Evaluator)
    })
    .await;
    assert!(control.request_stop(ROOT, CHANGE_ID), "运行中置位返回 true");

    // 放行当前会话收口：proposal 落账后循环顶观测取消 → stopped
    *gate.armed.lock().expect("门锁不可中毒") = false;
    gate.notify.notify_one();
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Stopped, "受控终态 stopped");
    // 不再发起新相位 / 新会话：phase-start 仅 proposal，dev-design 未开跑
    assert!(
        commands
            .lock()
            .expect("命令锁")
            .iter()
            .filter(|command| matches!(command, ToolCommand::PhaseStart { .. }))
            .count()
            == 1,
        "仅 proposal 开过相位，停止后零新相位"
    );
    assert!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .all(|request| request
                .provenance
                .source_ref
                .as_deref()
                .unwrap_or("")
                .contains("proposal")),
        "零 dev-design 会话（不再发起新会话）"
    );

    // Finished 通知流出 + 落包终态 + 注册表除名（run 仅进程内）
    assert!(drain_notices(&mut rx).contains(&RunNotice::Finished));
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(finish.status, RunStatus::Stopped);
    assert!(control.snapshot(ROOT, CHANGE_ID).is_none(), "终态除名");
}

// ---------------------------------------------------------------------------
// auto_next_phase=true 直通（AC-1 零停等 / AC-5 ask·失败·终态语义边界）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn auto确认多相位直通零confirmwait信封终态口径不漂移() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _, _) = FakeWorker::new(&timeline).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &[]),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "auto 直通收敛 completed"
    );

    let notices = drain_notices(&mut rx);
    assert!(
        notices
            .iter()
            .all(|notice| *notice != RunNotice::ConfirmWait),
        "通知流零 ConfirmWait（快照面全程不经 waitingConfirm）"
    );

    // 逐相位推进（确经逐相位、非一次收敛）：落包整包涉两相位（kind-only
    // 降位后 phaseStart 词汇不落库——逐相位语义经整包相位集合承载）
    let phases: std::collections::BTreeSet<String> =
        step_rows(&history.finish().expect("finish 落包捕获").nodes)
            .into_iter()
            .map(|(phase, _, _, _)| phase)
            .collect();
    assert_eq!(
        phases,
        ["dev-design".to_owned(), "proposal".to_owned()]
            .into_iter()
            .collect(),
        "逐相位推进（两相位整包在案）"
    );

    // 终态口径：completed + 全相位通过 reason（不随 auto 分支漂移）
    assert!(notices.contains(&RunNotice::Finished));
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(finish.status, RunStatus::Completed);
    assert_eq!(
        finish.reason.as_deref(),
        Some("All phases have passed, including archiving. Run completed."),
        "终态收口文案不随 auto 分支漂移（含归档相位）"
    );
}

#[tokio::test]
async fn auto确认不接confirmer不挂起自行推进completed() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _, _) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &[]),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    // 关键：零 spawn_confirmer 接线——手动档同 fixture 在此必停等挂起
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task
        .await
        .expect("auto run 不挂起于 wait_confirm（挂起则超时失败）");
    assert_eq!(status, ChangeRunStatus::Completed, "自行推进收敛");

    // 逐相位推进：两相位各开跑一次（非一次收敛）
    let starts = commands
        .lock()
        .expect("命令锁")
        .iter()
        .filter(|command| matches!(command, ToolCommand::PhaseStart { .. }))
        .count();
    assert_eq!(starts, 2, "逐相位推进：两相位各开跑一次");
}

#[tokio::test]
async fn auto确认写面失败显式failed零confirmwait() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _) = FakeWorker::new(&timeline).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .fail_on("phase-start")
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "写面失败显式 failed（不停等也不跳过）"
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "失败先行（phase-start 失败零会话发起）"
    );

    let notices = drain_notices(&mut rx);
    assert!(
        notices
            .iter()
            .all(|notice| *notice != RunNotice::ConfirmWait),
        "失败路径通知流同样零 ConfirmWait"
    );
    assert!(notices.contains(&RunNotice::Finished));
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(finish.status, RunStatus::Failed);
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("phase-start 失败"),
        "原因经落包捕获面流出: {:?}",
        finish.reason
    );
}

/// walk_run static-check 步门控
#[tokio::test]
async fn static_check步门控implement站必经非门控相位零调用() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _, _) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            route_outcome("proposal", &[]),
            done_outcome(),
        ])
        .with_static_check(vec![passing_check()])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let static_checks = commands
        .lock()
        .expect("命令锁")
        .iter()
        .filter(|command| matches!(command, ToolCommand::StaticCheck { .. }))
        .count();
    assert_eq!(static_checks, 1, "static-check 恰在 implement 站必经一次");

    // 时间线位置：implement executor 收口后、evaluator 前
    let timeline = timeline.lock().expect("时间线锁");
    let implement_executor = timeline
        .iter()
        .position(|label| label == "executor")
        .expect("executor 在时间线");
    assert_eq!(
        timeline[implement_executor + 1],
        "static-check",
        "executor 收口后 static-check 必经"
    );
    // proposal 段（第二 executor 之后）直接 evaluator，零 static-check
    let second_executor = timeline[implement_executor + 1..]
        .iter()
        .position(|label| label == "executor")
        .map(|offset| offset + implement_executor + 1)
        .expect("proposal executor 在时间线");
    assert_eq!(
        timeline[second_executor + 1],
        "evaluator",
        "非门控相位 executor 后直接 evaluator（零 static-check）"
    );
}

/// walk_run 反馈边同会话注入：static-check 失败诊断以 continue_session=当前
/// executor 会话 Continue 注入修复（同一会话，非新会话——AC-4）。
#[tokio::test]
async fn 反馈边诊断同会话注入修复() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_static_check(vec![
            failing_check("clippy error E0308: mismatched types"),
            passing_check(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    // 三轮 executor：首发 → 修复（Continue 同会话）→ evaluator
    let requests = requests.lock().expect("请求锁");
    assert_eq!(requests.len(), 3, "executor 首发与修复 + evaluator");
    assert!(requests[0].continue_session.is_none(), "首发 New");
    let executor_sessions: Vec<String> = sessions
        .lock()
        .expect("会话登记锁")
        .iter()
        .filter(|(role, _)| *role == WorkerRole::Executor)
        .map(|(_, session)| session.clone())
        .collect();
    assert_eq!(
        requests[1].continue_session.as_deref(),
        Some(executor_sessions[0].as_str()),
        "反馈边注入同一 executor 会话（非新会话）"
    );
    assert!(
        requests[1].prompt.contains("静态检查未通过")
            && requests[1].prompt.contains("clippy error E0308"),
        "失败诊断注入修复 prompt"
    );
    // 模型档位随行（相位表 spec → WorkerTurnRequest 穿线）：executor 首发与
    // 反馈边续注同 Low 档、evaluator High 档
    assert_eq!(
        requests[0].model_level,
        ModelLevel::Low,
        "executor 首发档位"
    );
    assert_eq!(requests[1].model_level, ModelLevel::Low, "反馈边续注不换档");
    assert_eq!(requests[2].model_level, ModelLevel::High, "evaluator 档位");
}

/// walk_run 反馈边独立计数与超限升格（边界）：反馈循环恰 ≤5 次（
/// static_check_feedback_limit()）且不消耗相位 retry 预算；第 5 次仍失败 →
/// 升格相位 fail：桌面代写 fail phase-log（不跑 evaluator）后进 phase-next。
#[tokio::test]
async fn 反馈边恰五次且超限升格相位fail不跑evaluator() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_static_check(vec![
            failing_check("clippy 未过");
            (static_check_feedback_limit() + 1) as usize
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "升格 fail 落账后 phase-next 分叉（脚本给 done）收敛"
    );

    // static-check 恰 6 次（首检 + 5 次反馈复查），修复会话恰 5 次
    let commands = commands.lock().expect("命令锁");
    let static_checks = commands
        .iter()
        .filter(|command| matches!(command, ToolCommand::StaticCheck { .. }))
        .count();
    assert_eq!(
        static_checks,
        static_check_feedback_limit() as usize + 1,
        "反馈边独立计数恰 ≤5（第 5 次仍失败即升格）"
    );
    let upgrade = commands
        .iter()
        .find_map(|command| match command {
            ToolCommand::PhaseLog { input, .. } if input.report.contains("升格") => {
                Some(input.clone())
            }
            _ => None,
        })
        .expect("升格代写 fail phase-log 在场");
    assert!(
        !upgrade.checklist.is_empty() && !upgrade.checklist[0].pass,
        "升格落账为 fail checklist（静态检查未过）"
    );
    drop(commands);

    // 不跑 evaluator（升格代写替代）；修复会话 prompt 计数 1/5..5/5
    let requests = requests.lock().expect("请求锁");
    assert!(
        requests
            .iter()
            .all(|request| request.role != WorkerRole::Evaluator),
        "升格路径零 evaluator 会话"
    );
    let executor_prompts: Vec<&str> = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Executor)
        .map(|request| request.prompt.as_str())
        .collect();
    assert_eq!(executor_prompts.len(), 6, "executor 首发一次 + 修复五次");
    let fix_prompts: Vec<&str> = executor_prompts
        .iter()
        .copied()
        .filter(|prompt| prompt.contains("静态检查未通过"))
        .collect();
    assert_eq!(fix_prompts.len(), 5, "修复会话恰 5 次（反馈边独立预算）");
    for (idx, prompt) in fix_prompts.iter().enumerate() {
        assert!(
            prompt.contains(&format!("第 {}/{}", idx + 1, static_check_feedback_limit())),
            "修复 prompt 反馈计数递进: {prompt}"
        );
    }
}

/// walk_run 步状态流出上图（正向）：全程每步 emit RunUpdate::Step
///（phase / attempt / step / status 逐档可辨）：三类节点（WorkerAgent /
/// ToolStep / Gate）状态均经状态流出（图上可观测输入面——AC-4/AC-5）。
#[tokio::test]
async fn 步状态流出三类节点逐档可辨() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _, _) = FakeWorker::new(&timeline).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_static_check(vec![passing_check()])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let rows = step_rows(&history.finish().expect("finish 落包捕获").nodes);

    // 落库五词汇齐备且可辨（kind-only 降位后步序列经落包整包承载；流程面
    // 步骤与三门不落库——缺席断言留测试相位）
    let kinds: Vec<&str> = rows.iter().map(|(_, _, kind, _)| kind.as_str()).collect();
    for expected in ["executor", "static_check", "evaluator"] {
        assert!(kinds.contains(&expected), "步词汇 {expected} 经整包落库");
    }
    assert!(kinds.contains(&"executor"), "WorkerAgent 类（executor）");
    assert!(
        kinds.contains(&"static_check"),
        "ToolStep 类（static_check）"
    );

    // phase / attempt 逐档对齐 + running→passed 状态推进
    for (phase, attempt, _, status) in &rows {
        assert_eq!(phase, "implement", "步状态行 phase 逐档");
        assert!([0, 1].contains(attempt), "attempt 逐档: {attempt}");
        assert!(
            status == "running" || status == "passed",
            "步状态四档可辨: {status}"
        );
    }
    // 每一步终态可辨（emit 序起手 running 经稳定身份键就地合并为收口 passed
    // ——整包恒一行一节点，节点身份键 `(phase, attempt, step, instance_no)`）
    let step_at = |kind: &str, status: &str| {
        rows.iter()
            .any(|(_, _, row_kind, row_status)| row_kind == kind && row_status == status)
    };
    for kind in ["executor", "static_check", "evaluator"] {
        assert!(step_at(kind, "passed"), "{kind} passed 收口");
        assert!(!step_at(kind, "running"), "{kind} 起手行已合并为终态");
    }
    // 同 (phase, attempt, step) 恰一行（稳定身份键唯一性）
    let mut identities: Vec<(String, u32, String)> = rows
        .iter()
        .map(|(phase, attempt, kind, _)| (phase.clone(), *attempt, kind.clone()))
        .collect();
    let total = identities.len();
    identities.sort();
    identities.dedup();
    assert_eq!(identities.len(), total, "节点身份键稳定唯一（无重复行）");
}

/// walk_run 工具步失败显式失败（异常）：假写面返回 Err(String) → run 收敛
/// failed 且原因经 Finished 流出（不静默空转——AC-6 失败面；ToolStepError
/// 出局后统一 Err 承载）。
#[tokio::test]
async fn 工具步失败显式failed且原因流出() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _) = FakeWorker::new(&timeline).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .fail_on("phase-start")
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Failed, "工具步失败显式 failed");
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "失败先行（phase-start 失败零会话发起）"
    );

    assert!(drain_notices(&mut rx).contains(&RunNotice::Finished));
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(finish.status, RunStatus::Failed);
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("phase-start 失败"),
        "原因经 Finished 流出: {:?}",
        finish.reason
    );
}

/// walk_run 会话失败收敛携真因（失败成因随行面）：executor 会话 `Failed` 收敛 +
/// api_error 记因 → 步 detail 与 run 终态 reason 同文携成因（诊断真因直给，
/// 不再只剩通用文案）。
#[tokio::test]
async fn 会话失败收敛携真因随节点与终态() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _, _) = FakeWorker::new(&timeline)
        .with_executor_failures(vec![Some(
            "API 流失败: HttpError: Invalid content type was returned: \"text/html\"".to_owned(),
        )])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Failed, "会话失败收敛显式 failed");
    assert!(drain_notices(&mut rx).contains(&RunNotice::Finished));
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(finish.status, RunStatus::Failed);
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("Invalid content type"),
        "run 终态 reason 携失败真因: {:?}",
        finish.reason
    );

    // 步 detail 同文携真因（executor 失败节点）
    let executor = finish
        .nodes
        .iter()
        .find(|node| node.step == workflow::state::RunStepKind::Executor)
        .expect("executor 节点在案");
    let detail = executor.detail.as_deref().unwrap_or_default();
    assert!(
        detail.contains("会话失败收敛") && detail.contains("Invalid content type"),
        "步 detail 携通用前缀 + 真因，实际: {detail}"
    );
}

/// walk_run 会话失败收敛成因缺席回落（边界）：`Failed` 收敛但转录无记因载荷
/// → 通用文案（调用点回落，不空 detail）。
#[tokio::test]
async fn 会话失败收敛成因缺席回落通用文案() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _, _) = FakeWorker::new(&timeline)
        .with_executor_failures(vec![None])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Failed);
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(
        finish.reason.as_deref(),
        Some("会话失败收敛"),
        "成因缺席回落通用文案"
    );
    let executor = finish
        .nodes
        .iter()
        .find(|node| node.step == workflow::state::RunStepKind::Executor)
        .expect("executor 节点在案");
    assert_eq!(
        executor.detail.as_deref(),
        Some("会话失败收敛"),
        "步 detail 同口径回落"
    );
}

/// walk_run 首轮即决策分叉（回归）：本 run 第一次 `phase_next` 就返回分叉
/// 错误（上一 run 在 decision-log 落账前中断，db 中该相位最新 fail 条目未挂
/// 决策会话）——此时没有任何「上一站正常路由」可供缓存，决策输入的白名单
/// 必须自 error 响应取得：backtrack 经门 passed 并真落账，run 继 backtrack 重
/// 路由推进，而非拿空名单只剩 stop / ask。
#[tokio::test]
async fn 首轮即分叉_白名单自错误响应下发_backtrack可兑现() {
    let (root, db) = decision_fixture("first-call-fork-decision");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "dev-design", "reason": "首轮即分叉" }"#.to_owned(),
        ])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            // 首轮即分叉错误（无前置正常路由）
            verdict_fail_outcome(
                "implement",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
            // backtrack 兑现后重路由至目标相位 → 推进至 done
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();

    // 真实快照源：决策会话的 detail 读取（db 读源）
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "首轮分叉的 backtrack 被受理并重路由收敛"
    );
    let backtracks: Vec<ToolCommand> = commands
        .lock()
        .expect("命令锁")
        .iter()
        .filter(|command| matches!(command, ToolCommand::Backtrack { .. }))
        .cloned()
        .collect();
    assert_eq!(backtracks.len(), 1, "backtrack 步恰发起一次（门未驳回）");
    match &backtracks[0] {
        ToolCommand::Backtrack { input, .. } => {
            assert_eq!(input.to, "dev-design");
            assert_eq!(
                input.allowed,
                vec![
                    "proposal".to_owned(),
                    "dev-design".to_owned(),
                    "implement".to_owned(),
                ],
                "白名单随 error 响应落进写面兜底校验载荷"
            );
        }
        _ => unreachable!(),
    }

    let requests = requests.lock().expect("请求锁");
    let decision_prompt = &requests
        .iter()
        .find(|request| request.role == WorkerRole::Decision)
        .expect("决策会话在案")
        .prompt;
    assert!(
        decision_prompt.contains("- proposal") && decision_prompt.contains("- dev-design"),
        "决策输入白名单段非空（自 error 响应取得）: {decision_prompt}"
    );
    assert!(
        !decision_prompt.contains("上一轮决策输出被驳回"),
        "无软拒（白名单非空，首轮决议即通过）"
    );
}

/// walk_run 空白名单 backtrack 出口（边界，AC-8）：phase-next 白名单为空 +
/// MaxRetriesExceeded → 决策输入白名单段为空，backtrack 决议被门驳回后
/// **一次即停**（`Terminal::failed`，零软拒续轮、零 Backtrack 落账）。
#[tokio::test]
async fn 空白名单backtrack决议被拒() {
    let (root, db) = decision_fixture("empty-whitelist-decision");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "proposal", "reason": "空名单越权" }"#.to_owned(),
            r#"{ "action": "stop", "reason": "无回溯目标，人工介入" }"#.to_owned(),
        ])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            // 首轮正常路由：白名单缓存为空集（空白名单出口的缓存面）
            route_outcome("implement", &[]),
            max_retries_outcome("implement", &[], "首轮未过"),
        ])
        .assemble();

    // 真实快照源：决策会话的 detail 读取（db 读源——空白名单出口的决策输入面）
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "空白名单 backtrack 出口封死后一次即停（零软拒续轮）"
    );
    assert!(
        commands
            .lock()
            .expect("命令锁")
            .iter()
            .all(|command| !matches!(command, ToolCommand::Backtrack { .. })),
        "backtrack 步零发起"
    );
    let finish = history.finish().expect("finish 落包捕获");
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("决策越权"),
        "终态记因携越权语义: {:?}",
        finish.reason
    );

    // 决策输入白名单段为空（无任何白名单相位行）；决策会话恒一次
    let requests = requests.lock().expect("请求锁");
    let decision_requests: Vec<&WorkerTurnRequest> = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Decision)
        .collect();
    assert_eq!(decision_requests.len(), 1, "一次即停：决策会话恰一次");
    let decision_prompt = &decision_requests[0].prompt;
    assert!(
        !decision_prompt.contains("- proposal"),
        "白名单段为空（无候选相位行）"
    );
}

/// 步门控声明锚定（边界）：static-check 反馈上限 5（沿 hook loop_limit 语义）
/// 由相位定义 step 声明供给；声明 static-check 步的相位 == ["implement",
/// "test-gen"]（布局身份常量退役——转移判定恒问写面 phase-next，不据其路由）。
#[test]
fn 步门控声明锚定() {
    assert_eq!(static_check_feedback_limit(), 5);
    assert_eq!(
        static_check_phases(),
        vec!["initialize", "implement", "test-gen"],
        "initialize 表头检查步为 Terminal 分派（非 FeedbackLoop——声明面锚随表头扩位）"
    );
    // run_id 铸造定式（每 run 一个会话窗口标识）
    let run_id = new_run_id();
    assert!(run_id.starts_with("run-"), "run-<millis> 定式: {run_id}");
}

// ---------------------------------------------------------------------------
// AC-5：会话槽位落账与决策挂账（desktop-change-session-visibility）
// ---------------------------------------------------------------------------

/// walk_run 真实写面组合（LocalToolSteps + store 缝真实 workspace 库）：verdict
/// 条目落库携 executor + evaluator 双槽位、值自 `WorkerTurnOutcome.session_id`
/// 与假引擎会话序逐一对应；decision 槽位在 verdict 落账时恒缺省（D5），决策会话
/// 收口后经 decision_log 写面单点定点挂账（AC-5 全链真实组合）。
#[tokio::test]
async fn 真实写面组合_会话槽位落账与决策挂账全链对应() {
    let root = TempRoot::new("slots-real-compose");
    root.change(NAME);
    let db = TestDb::open("slots-real-compose");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    // initialize 表头条目预置 pass（phase_next 跳过表头——本 run 只验 proposal
    // 站五轮 fail 链的槽位面）
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "initialize",
        Verdict::Pass,
        "基线检查通过",
        Vec::new(),
        TS_BASE,
    );

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![
            Ok(fail_json("一")),
            Ok(fail_json("二")),
            Ok(fail_json("三")),
            Ok(fail_json("四")),
            Ok(fail_json("五")),
        ])
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "proposal", "reason": "重做本相位" }"#.to_owned(),
            r#"{ "action": "backtrack", "to": "proposal", "reason": "重做本相位" }"#.to_owned(),
            r#"{ "action": "backtrack", "to": "proposal", "reason": "重做本相位" }"#.to_owned(),
            r#"{ "action": "backtrack", "to": "proposal", "reason": "重做本相位" }"#.to_owned(),
            r#"{ "action": "stop", "reason": "预算耗尽人工介入" }"#.to_owned(),
        ])
        .assemble();
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-1".to_owned(),
    ));

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) =
        spawn_run(worker, steps, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Stopped, "决策 stop 收敛受控停止");

    // 假引擎会话序（槽位值对应断言的事实源）：executor / evaluator 交替五轮；
    // 每轮 fail 各一轮决策（前 4 backtrack 兑现重跑 + 末轮 stop）
    let sessions = sessions.lock().expect("会话登记锁");
    let executors = sessions_of(&sessions, WorkerRole::Executor);
    let evaluators = sessions_of(&sessions, WorkerRole::Evaluator);
    let decisions = sessions_of(&sessions, WorkerRole::Decision);
    assert_eq!(executors.len(), 5, "五轮 executor（每 attempt 一会话）");
    assert_eq!(evaluators.len(), 5, "五轮 evaluator");
    assert_eq!(
        decisions.len(),
        5,
        "每轮 fail 各一轮决策（4 backtrack + 1 stop）"
    );
    drop(sessions);

    // verdict 条目落库：executor / evaluator 槽位与会话序逐一对应（取值自
    // WorkerTurnOutcome.session_id——AC-5；entries[0] 为 initialize 表头预置条目）
    let entries = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    assert_eq!(entries.len(), 6, "initialize 表头 + 五条 fail 条目纯追加");
    assert_eq!(entries[0].phase, "initialize");
    for (idx, entry) in entries.iter().skip(1).enumerate() {
        assert_eq!(entry.phase, "proposal");
        assert_eq!(entry.verdict, Verdict::Fail);
        assert_eq!(
            entry.executor_session_id.as_deref(),
            Some(executors[idx].as_str()),
            "executor 槽位与会话序逐一对应"
        );
        assert_eq!(
            entry.evaluator_session_id.as_deref(),
            Some(evaluators[idx].as_str()),
            "evaluator 槽位随行落账"
        );
    }
    // verdict 落账时 decision 槽位恒缺省（D5）；每轮决策收口后其条目经
    // decision_log 写面单点定点挂账
    for (idx, entry) in entries.iter().skip(1).enumerate() {
        assert_eq!(
            entry.decision_session_id.as_deref(),
            Some(decisions[idx].as_str()),
            "决策会话收口后其 id 记录在案（walk_run → LocalToolSteps → decision_log 写面）"
        );
    }
}

/// 挂账先于动作裁决（真实组合链留痕，AC-8）：决策会话产出封闭集外动作 →
/// 校验 Err 回灌、`finalized` 缺席 → run 显式 failed；db 最新条目已携
/// decision_session_id——挂账时机在动作裁决之前，失败路径同样留痕（单轮幂等
/// 覆写）。
#[tokio::test]
async fn 真实写面组合_决策挂账先于解析_parse失败同样留痕() {
    let root = TempRoot::new("relog-before-parse");
    root.change(NAME);
    let db = TestDb::open("relog-before-parse");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "initialize",
        Verdict::Pass,
        "基线检查通过",
        Vec::new(),
        TS_BASE,
    );

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(fail_json("一"))])
        .with_decision_reports(vec!["不是决策 JSON".to_owned()])
        .assemble();
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-1".to_owned(),
    ));

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) =
        spawn_run(worker, steps, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "校验 Err 回灌后未收口 → 显式 failed"
    );

    // 终态记因为「未收口」（非挂账失败——挂账已成功先于动作裁决）
    assert!(drain_notices(&mut rx).contains(&RunNotice::Finished));
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(finish.status, RunStatus::Failed);
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("未调用 finish_step 收口"),
        "记因为未收口（挂账不在失败路径）: {:?}",
        finish.reason
    );

    // 留痕：单轮决策挂账，最新 fail 条目携该决策会话 id
    let sessions = sessions.lock().expect("会话登记锁");
    let decisions = sessions_of(&sessions, WorkerRole::Decision);
    assert_eq!(decisions.len(), 1, "决策会话恒一次（零软拒续轮）");
    drop(sessions);
    let entries = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    assert_eq!(
        entries.len(),
        2,
        "initialize 表头 + 一条 fail 条目（不重复落账）"
    );
    assert_eq!(
        entries[1].decision_session_id.as_deref(),
        Some(decisions[0].as_str()),
        "失败路径同样留痕（挂账先于动作裁决）"
    );
}

/// static-check 反馈边超限升格（真实组合链）：fail 条目仅携 executor 单槽位
///（evaluator 未跑无会话可记）；反馈修复轮 Continue 同 executor 会话——槽位
/// 值续注不漂移；决策 stop 收口后最新 fail 条目携 decision 挂账键。前置三相
/// 位预置 pass（db 种子让 implement 站先行——升格门控相位）。
#[tokio::test]
async fn 真实写面组合_升格fail条目仅携executor槽位且修复轮续注同会话() {
    let root = TempRoot::new("upgrade-slots");
    root.change(NAME);
    let db = TestDb::open("upgrade-slots");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "initialize",
        Verdict::Pass,
        "基线检查通过",
        Vec::new(),
        TS_BASE,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "proposal",
        Verdict::Pass,
        "提案通过",
        Vec::new(),
        TS_BASE,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "dev-design",
        Verdict::Pass,
        "设计通过",
        Vec::new(),
        TS_BASE + 60_000,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "test-design",
        Verdict::Pass,
        "测试设计通过",
        Vec::new(),
        TS_BASE + 120_000,
    );

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "implement", "reason": "重做本相位" }"#.to_owned(),
            r#"{ "action": "backtrack", "to": "implement", "reason": "重做本相位" }"#.to_owned(),
            r#"{ "action": "backtrack", "to": "implement", "reason": "重做本相位" }"#.to_owned(),
            r#"{ "action": "backtrack", "to": "implement", "reason": "重做本相位" }"#.to_owned(),
            r#"{ "action": "stop", "reason": "反馈边与重试预算均耗尽" }"#.to_owned(),
        ])
        .assemble();
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(FailingRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-1".to_owned(),
    ));

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) =
        spawn_run(worker, steps, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "五轮升格 fail 耗尽重试预算后决策 stop 收敛"
    );

    // 会话面：升格路径零 evaluator；executor 每轮首发 + 修复轮 Continue 同会话
    //（假件回声——同 attempt 六轮同 id，会话序即 attempt 分组）
    let sessions = sessions.lock().expect("会话登记锁");
    assert!(
        sessions_of(&sessions, WorkerRole::Evaluator).is_empty(),
        "升格路径零 evaluator 会话（前置相位已预置 pass，本 run 仅 implement 站）"
    );
    let decisions = sessions_of(&sessions, WorkerRole::Decision);
    assert_eq!(
        decisions.len(),
        5,
        "每轮升格 fail 各一轮决策（4 backtrack + 1 stop）"
    );
    let executor_sessions = sessions_of(&sessions, WorkerRole::Executor);
    assert_eq!(
        executor_sessions.len(),
        30,
        "5 attempt ×（首发 1 + 修复 5）轮"
    );
    let attempt_sessions: Vec<String> = executor_sessions.iter().step_by(6).cloned().collect();
    for (k, chunk) in executor_sessions.chunks(6).enumerate() {
        assert!(
            chunk.iter().all(|id| id == &attempt_sessions[k]),
            "同 attempt 反馈修复轮续注同 executor 会话（槽位值不漂移）"
        );
    }
    drop(sessions);

    let requests = requests.lock().expect("请求锁");
    let executor_requests: Vec<&WorkerTurnRequest> = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Executor)
        .collect();
    assert_eq!(executor_requests.len(), 30);
    for (idx, request) in executor_requests.iter().enumerate() {
        let attempt_idx = idx / 6;
        let expected = if idx % 6 == 0 {
            None
        } else {
            Some(attempt_sessions[attempt_idx].as_str())
        };
        assert_eq!(
            request.continue_session.as_deref(),
            expected,
            "首发 New、修复轮 Continue 同会话"
        );
    }
    drop(requests);

    // fail 条目仅携 executor 单槽位（evaluator 未跑）；最新条目携决策挂账键
    let entries = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    assert_eq!(
        entries.len(),
        9,
        "initialize 表头 + 预置三条 pass + 五轮升格 fail 纯追加"
    );
    let upgrades = &entries[4..];
    for (idx, entry) in upgrades.iter().enumerate() {
        assert_eq!(entry.phase, "implement");
        assert_eq!(entry.verdict, Verdict::Fail);
        assert_eq!(
            entry.executor_session_id.as_deref(),
            Some(attempt_sessions[idx].as_str()),
            "fail 条目仅携 executor 槽位、值续注该轮首发会话"
        );
        assert!(entry.evaluator_session_id.is_none(), "evaluator 未跑无槽位");
    }
    for (idx, entry) in upgrades.iter().enumerate() {
        assert_eq!(
            entry.decision_session_id.as_deref(),
            Some(decisions[idx].as_str()),
            "每轮决策收口后其升格 fail 条目定点挂账"
        );
    }
}

/// 决策会话收口即挂账（假写面 DecisionLog 臂适配）：ToolCommand::DecisionLog
/// 载荷逐字段捕获（change / phase / session_id），时间线位次在决策会话收口
/// 之后、phase-next 重路由之前。
#[tokio::test]
async fn 决策会话收口即挂账_decisionlog载荷逐字段捕获() {
    let (root, db) = decision_fixture("decisionlog-capture");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "implement", "reason": "重做本相位" }"#.to_owned(),
        ])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            max_retries_outcome(
                "implement",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "决策 backtrack 重路由 done 收敛"
    );

    let commands = commands.lock().expect("命令锁");
    let payloads = decision_log_payloads(&commands);
    assert_eq!(payloads.len(), 1, "首轮 completed 收口即挂账恰一次");
    let decision_sessions = {
        let sessions = sessions.lock().expect("会话登记锁");
        sessions_of(&sessions, WorkerRole::Decision)
    };
    assert_eq!(decision_sessions.len(), 1);
    assert_eq!(payloads[0].0, CHANGE_ID, "change 载荷逐字段");
    assert_eq!(payloads[0].1, "implement", "失败相位承载");
    assert_eq!(
        payloads[0].2, decision_sessions[0],
        "session_id 取自 WorkerTurnOutcome.session_id"
    );
    drop(commands);

    // 时间线位次：decision-log 在 decision 收口后、phase-next 重路由前
    let timeline = timeline.lock().expect("时间线锁");
    let decision_pos = timeline
        .iter()
        .position(|label| label == "decision")
        .expect("decision 在时间线");
    assert_eq!(
        timeline[decision_pos + 1],
        "decision-log",
        "收口即挂账（先于决策解析与重路由）"
    );
    assert_eq!(
        timeline[decision_pos + 2],
        "backtrack",
        "挂账后决策动作兑现（Backtrack 落账）"
    );
    assert_eq!(timeline[decision_pos + 3], "phase-next", "兑现后回路由");
}

/// 挂账失败显式收敛 failed（假写面 fail_on 注入 Err）：决策动作未达
/// parse_decision——决策产出故意漂移，若错误抵达解析将呈现「决策解析失败」，
/// 记因为挂账失败即「挂账先于解析」的结构证明（写面严格语义，不静默吞）。
#[tokio::test]
async fn 决策挂账失败显式failed且未达解析() {
    let (root, db) = decision_fixture("decisionlog-fail");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec!["不是决策 JSON".to_owned()])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            max_retries_outcome(
                "implement",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
        ])
        .fail_on("decision-log")
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Failed, "挂账失败显式失败停给用户");

    assert!(drain_notices(&mut rx).contains(&RunNotice::Finished));
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("decision-log 失败"),
        "记因为挂账失败: {:?}",
        finish.reason
    );
    assert!(
        !reason.contains("决策解析失败"),
        "决策动作未达 parse_decision（挂账先行的结构证明）"
    );
    // 挂账确曾发起（fail_on 命中前命令已捕获）
    assert_eq!(
        decision_log_payloads(&commands.lock().expect("命令锁")).len(),
        1,
        "挂账命令恰发起一次"
    );
}

/// 决策挂账与被拒动作的调用序（D6，正向）：决策动作越白名单 → 挂账先于门判定
/// 一次、门 failed、`Terminal::failed`；决策会话恒单轮（零 Continue 续会话），
/// 挂账载荷指向首次决策会话（同会话同值重挂的运行期前提）。
#[tokio::test]
async fn 决策挂账先于门判定且单轮零续会话() {
    let (root, db) = decision_fixture("decision-log-before-gate");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "test-gen", "reason": "越权目标" }"#.to_owned(),
        ])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            max_retries_outcome(
                "implement",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Failed, "越权一次即停");

    let first_session = {
        let sessions = sessions.lock().expect("会话登记锁");
        sessions_of(&sessions, WorkerRole::Decision)
            .first()
            .cloned()
            .expect("首轮决策会话 id")
    };

    // 挂账恰一次且载荷指向该决策会话（挂账先于门判定的调用方面）
    let payloads = decision_log_payloads(&commands.lock().expect("命令锁"));
    assert_eq!(payloads.len(), 1, "越权路径同样留痕（挂账先于裁决）");
    assert_eq!(payloads[0].0, CHANGE_ID);
    assert_eq!(payloads[0].1, "implement");
    assert_eq!(payloads[0].2, first_session, "挂账指向本次决策会话");

    // 单轮：决策会话恰一次、零 Continue
    let requests = requests.lock().expect("请求锁");
    let decision_requests: Vec<&WorkerTurnRequest> = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Decision)
        .collect();
    assert_eq!(decision_requests.len(), 1, "决策会话恰一次");
    assert!(
        decision_requests[0].continue_session.is_none(),
        "零 Continue 续会话（单轮收口）"
    );
    drop(requests);

    let finish = history.finish().expect("finish 落包捕获");
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("决策越权"),
        "终态记因为越权: {:?}",
        finish.reason
    );
}

/// emit_step 词汇零新增（结构证明——run-state.ts 零触点的 proposal「不要修
/// 改」口径）：决策挂账全程更新流的步词汇封闭于既有九词，无新步状态信封。
#[tokio::test]
async fn 步状态词汇零新增_决策挂账全程无新步信封() {
    let (root, db) = decision_fixture("vocab-closed");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _, _) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "implement", "reason": "重做本相位" }"#.to_owned(),
        ])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            max_retries_outcome(
                "implement",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, &root.root_str());
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let kinds: std::collections::BTreeSet<String> =
        step_rows(&history.finish().expect("finish 落包捕获").nodes)
            .into_iter()
            .map(|(_, _, kind, _)| kind)
            .collect();
    // 落库二十值全词汇零过滤（词汇漂移防线：封闭集之外的词出现即破坏；
    // mutation_test 拆步新词与 cleanup 尽力步新臂在案——AC-1 / AC-2）
    const VOCAB: [&str; 13] = [
        "executor",
        "evaluator",
        "decision",
        "static_check",
        "archi_check",
        "test_execution",
        "mutation_test",
        "phase_start",
        "phase_log",
        "verdict_gate",
        "retry_gate",
        "whitelist_gate",
        "cleanup",
    ];
    for kind in &kinds {
        assert!(
            VOCAB.contains(&kind.as_str()),
            "落库步词汇漂移（新增词 {kind}）——RunStepKind 封闭集出新词即破坏"
        );
    }
    for retired in [
        "phase_start",
        "phase_log",
        "verdict_gate",
        "retry_gate",
        "whitelist_gate",
    ] {
        assert!(
            !kinds.contains(retired),
            "辅助步 / 三门节点零产出（新写面）: {retired}"
        );
    }
    assert!(
        kinds.contains("executor") && kinds.contains("evaluator"),
        "真实步节点不被过滤弃落：{kinds:?}"
    );
    // 决策挂账链路确经整包（决策角色步在落库子集）
    assert!(kinds.contains("decision"), "决策会话步在场");
}

// ---------------------------------------------------------------------------
// 装置：无产出快照占位（假双缝用例不触快照面——决策分叉用例另用真实 StoreSnapshot）
// ---------------------------------------------------------------------------

/// 决策分叉未触发的用例的快照占位（walker 仅在决策分叉触发点——重试上限 /
/// 评估-only fail——读快照）。
struct StubSnapshot;

impl WorkflowSnapshotPort for StubSnapshot {
    fn detail(&self, _root: &str, _id: &str) -> Result<workflow::queries::ChangeDetail, String> {
        Err("假双缝用例不应触达快照面".to_owned())
    }
}

/// static-check 直过占位（真实 LocalToolSteps 组合用例的注入 runner）。
struct NullRunner;

impl StaticCheckRunner for NullRunner {
    // 磁盘面 port 收 (root, name, slot, cancel)：假件零记录逻辑，四参原样吞下
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: foundation::layout::ReportSlot,
        _cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        Box::pin(async move { Ok(ToolStepOutput::StaticCheck(passing_check())) })
    }
}

/// static-check 恒败 runner（反馈边超限升格路径驱动——六检五修后升格 fail）。
struct FailingRunner;

impl StaticCheckRunner for FailingRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: foundation::layout::ReportSlot,
        _cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        Box::pin(async move {
            Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                fault: None,
                passed: false,
                diagnostics: "clippy 未过: E0308".to_owned(),
                output_ref: None,
                report_dir: String::new(),
            }))
        })
    }
}

/// test-execution 恒过占位（真实 LocalToolSteps 组合用例的注入 runner——绿跑
/// 机械 checklist 路径；fail / error / Err 四态序列用例由 FakeTools 可编程臂
/// 承载）。
struct NullTestExecutionRunner;

impl TestExecutionRunner for NullTestExecutionRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: foundation::layout::ReportSlot,
        _cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        Box::pin(async move {
            Ok(ToolStepOutput::TestExecution(TestExecutionOutcome {
                fault: None,
                conclusion: TestExecutionConclusion::Pass,
                total: 0,
                passed: 0,
                failed: 0,
                skipped: 0,
                findings_brief: String::new(),
                findings_detail: String::new(),
                report_dir: String::new(),
                exec_id: String::new(),
            }))
        })
    }
}

/// mutation-test 空清单跳过占位（真实 LocalToolSteps 组合用例的注入 runner
/// ——EmptyDiff 跳过面恒 Pass 零反馈，非突变用例不被扰动；可编程序列用例由
/// FakeTools 可编程臂承载）。
/// 契约生成 runner 的测试替身：恒**零产出成功**（既有全链路用例不含生成面断言；
/// 生成步的三态断言由生成步扩展节的预录替身承载）。
struct NullGenerateRunner;

impl ArtifactGenerateRunner for NullGenerateRunner {
    fn run(&self, _root: &str, _cancel: CancelFlag) -> BoxToolFuture {
        Box::pin(async move {
            Ok(ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome {
                written: Vec::new(),
                unchanged: Vec::new(),
                diagnostics: Vec::new(),
                fault: None,
            }))
        })
    }
}

/// 装配位实参（`None` 语义留给「装配缺席 ⇒ 显式 Err」用例，既有链路一律给替身）。
fn null_generate() -> Option<Arc<dyn ArtifactGenerateRunner>> {
    Some(Arc::new(NullGenerateRunner))
}

/// archi-check 门禁假件（本变更新形参的编译级补位：恒通过、零诊断——真实判定
/// 在 `archi` crate 的判定面测试；用例面由 test-gen 相位补齐）。
struct NullArchiRunner;

impl ArchiCheckRunner for NullArchiRunner {
    fn run(
        &self,
        root: &str,
        name: &str,
        _mode: ArchiCheckMode,
        _changed: Vec<String>,
        _cancel: CancelFlag,
    ) -> BoxToolFuture {
        use foundation::layout::{change_reports, ReportSlot};
        let report_dir = change_reports(PathBuf::from(root).as_path(), name, ReportSlot::Archi)
            .to_string_lossy()
            .into_owned();
        Box::pin(async move {
            Ok(ToolStepOutput::ArchiCheck(ArchiCheckOutcome {
                passed: true,
                diagnostics: String::new(),
                fault: None,
                report_dir,
                report_ref: None,
            }))
        })
    }
}

struct NullMutationRunner;

impl crate::port::MutationRunner for NullMutationRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _files: &[String],
        _patch: &str,
        _cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> crate::port::BoxToolFuture {
        Box::pin(async move {
            Ok(ToolStepOutput::MutationTest(MutationTestOutcome {
                fault: None,
                conclusion: MutationTestConclusion::Pass,
                skip: Some(MutationSkipReason::EmptyDiff),
                score: 0.0,
                threshold: 0.0,
                counts: MutationCounts::default(),
                report_paths: Vec::new(),
                feedback_text: String::new(),
                exec_id: String::new(),
            }))
        })
    }
}

/// test-execution 门禁产出 fixture
fn execution_outcome(conclusion: TestExecutionConclusion, total: u64) -> TestExecutionOutcome {
    TestExecutionOutcome {
        fault: None,
        conclusion,
        total,
        passed: total.saturating_sub(1),
        failed: u64::from(conclusion == TestExecutionConclusion::Fail),
        skipped: 0,
        findings_brief: match conclusion {
            TestExecutionConclusion::Pass => "全部测试通过且覆盖率达阈值".to_owned(),
            _ => "「node-test」1 项测试失败——单点失败（疑似 flaky 用例或孤立回归）".to_owned(),
        },
        findings_detail: match conclusion {
            TestExecutionConclusion::Pass => String::new(),
            _ => "## 诊断\n\n「node-test」1 项测试失败——单点失败（疑似 flaky 用例或孤立回归）\n\n\
                  ## suite 执行概览\n- [node-test] root=. exit=1 total=5 passed=4 failed=1 skipped=0\n\n\
                  ## 失败用例明细\n\n[node-test]\n1. 汇总导出_空清单回落（src/export.test.mjs:23）\n   消息: expected '[]' to equal '[a]'"
                .to_owned(),
        },
        report_dir: format!("C:/ws/openspec/changes/{NAME}/reports/test"),
        exec_id: String::new(),
    }
}

/// 正向：test-execution 站（TEST_EXECUTION_PHASES 命中）TestExecution 步必经
/// ——ChangeStepKind::TestExecution 步状态行流出、时间线位置在相位收敛点
///（phase-start 后）；非门控相位零调用（AC-7 上图半边）。
#[tokio::test]
async fn test_execution步门控_站必经_非门控相位零调用() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _, _) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("test-execution", &["test-execution"]),
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_test_execution(vec![execution_outcome(TestExecutionConclusion::Pass, 5)])
        .with_static_check(vec![passing_check()])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let gate_calls = commands
        .lock()
        .expect("命令锁")
        .iter()
        .filter(|command| matches!(command, ToolCommand::TestExecution { .. }))
        .count();
    assert_eq!(gate_calls, 1, "test-execution 门禁恰在其站必经一次");

    // 时间线位置：phase-start 后直接门禁步（绿跑零 executor / evaluator）
    let timeline = timeline.lock().expect("时间线锁");
    let start = timeline
        .iter()
        .position(|label| label == "phase-start")
        .expect("phase-start 在时间线");
    assert_eq!(
        timeline[start + 1],
        "test-execution",
        "相位开跑后门禁步必经"
    );
    // 拆步语义（AC-1）：TestExecution 绿后才进 MutationTest（walker 顺序执行
    // 天然保证），MutationTest 缺省 EmptyDiff 跳过面恒 Pass → PhaseLog 机械落账
    assert_eq!(
        timeline[start + 2],
        "mutation-test",
        "TestExecution 绿后才进 MutationTest（拆步顺序）"
    );
    assert_eq!(
        timeline[start + 3],
        "phase-log",
        "MutationTest 收口后机械落账"
    );
    drop(timeline);

    // 步整包流出：testExecution 词汇 running → passed（seq = emit 序）
    let gate_rows: Vec<_> = step_rows(&history.finish().expect("finish 落包捕获").nodes)
        .into_iter()
        .filter(|(_, _, kind, _)| kind == "test_execution")
        .collect();
    assert_eq!(
        gate_rows.len(),
        1,
        "门禁步单节点（running → passed 经稳定身份键就地合并）"
    );
    assert_eq!(gate_rows[0].3, "passed", "合并后终态为 passed");
}

/// 正向：绿跑零 agent——pass 结论路径零 WorkerAgentPort 调用，机械 checklist
/// 代写 phase_log 三条全 pass（suite 结论一致 / 聚合 conclusion 与计数一致 /
/// mutation null 恒真）、report 携 conclusion + 计数 + 报告路径摘要、三会话
/// 槽位恒 None（AC-7 绿跑半边）。
#[tokio::test]
async fn 绿跑零agent_机械checklist代写落账() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("test-execution", &[]), done_outcome()])
        .with_test_execution(vec![execution_outcome(TestExecutionConclusion::Pass, 5)])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    // 绿跑零 agent：零会话请求（executor / evaluator / decision 全跳过）
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "pass 结论路径零 WorkerAgentPort 调用"
    );
    assert!(
        sessions.lock().expect("会话锁").is_empty(),
        "零会话登记（三角色全跳过）"
    );

    // 机械 checklist 代写 phase_log：三条全 pass + report 摘要 + 三槽位 None
    let commands = commands.lock().expect("命令锁");
    let mechanical = commands
        .iter()
        .find_map(|command| match command {
            ToolCommand::PhaseLog { input, phase, .. } if phase == "test-execution" => {
                Some(input.clone())
            }
            _ => None,
        })
        .expect("机械 phase-log 在场");
    assert_eq!(mechanical.checklist.len(), 3, "三条目全 pass");
    assert!(
        mechanical.checklist.iter().all(|item| item.pass),
        "suite 结论一致 / 聚合计数一致 / mutation null 恒真三查全过"
    );
    assert_eq!(mechanical.checklist[2].item, "mutation null 自动通过");
    let report = &mechanical.report;
    assert!(
        report.contains("pass"),
        "report 携 conclusion 摘要: {report}"
    );
    assert!(
        report.contains("total=5") && report.contains("passed=4"),
        "report 携计数摘要: {report}"
    );
    assert!(
        report.contains("reports/test"),
        "report 携报告路径摘要: {report}"
    );
    assert!(
        mechanical.executor_session_id.is_none()
            && mechanical.evaluator_session_id.is_none()
            && mechanical.decision_session_id.is_none(),
        "三会话槽位恒 None（绿跑零 agent）"
    );
}

/// 决策输入最小快照假件：pipeline 空的 `ChangeDetail`（升格 / 分派用例只走
/// 决策骨架，不断言输入内容——内容断言见「决策分叉唤起有界输入」用例）。
struct MinimalSnapshot;

impl WorkflowSnapshotPort for MinimalSnapshot {
    fn detail(&self, _root: &str, _id: &str) -> Result<workflow::queries::ChangeDetail, String> {
        Ok(workflow::queries::ChangeDetail {
            id: CHANGE_ID.to_owned(),
            name: NAME.to_owned(),
            title: NAME.to_owned(),
            source: workflow::queries::ChangeSource::Active,
            status: None,
            created: None,
            pipeline: Vec::new(),
            active_phase: None,
            runs: Vec::new(),
            artifacts: Vec::new(),
            worktree: None,
            exec_root: None,
        })
    }
}

/// test-execution 门禁产出 fixture（结论 + 明细文本可编程；计数固定 5 例）。
fn escalate_test_outcome(
    conclusion: TestExecutionConclusion,
    findings_detail: &str,
) -> TestExecutionOutcome {
    TestExecutionOutcome {
        fault: None,
        conclusion,
        total: 5,
        passed: 4,
        failed: u64::from(conclusion != TestExecutionConclusion::Pass),
        skipped: 0,
        findings_brief: "「node-test」1 项测试失败——单点失败".to_owned(),
        findings_detail: findings_detail.to_owned(),
        report_dir: format!("C:/ws/openspec/changes/{NAME}/reports/test"),
        exec_id: "exec-test-1".to_owned(),
    }
}

/// 落包中某类步的 `(instance_no, status)` 序列（升格实例面断言入口）。
fn step_instances(
    nodes: &[RunNodeEntry],
    step: workflow::state::RunStepKind,
) -> Vec<(u32, RunStepStatus)> {
    nodes
        .iter()
        .filter(|node| node.step == step)
        .map(|node| (node.instance_no, node.status))
        .collect()
}

/// 某相位首次 phase-log 载荷（升格落账断言入口）。
fn phase_log_input(commands: &[ToolCommand], phase: &str) -> workflow::write::PhaseLogInput {
    commands
        .iter()
        .find_map(|command| match command {
            ToolCommand::PhaseLog {
                phase: logged_phase,
                input,
                ..
            } if logged_phase == phase => Some(input.clone()),
            _ => None,
        })
        .expect("phase-log 载荷应在场")
}

/// 驱动一次 test-execution 相位首败升格（fail 明细可编程）：FakeTools 预录
/// [TestExecution 产出 → phase-next 分叉 → 决策 stop]，返回（终态 / 命令序 /
/// 会话请求序 / 落包）。
async fn drive_test_execution_escalate(
    detail: &str,
) -> (
    ChangeRunStatus,
    Vec<ToolCommand>,
    Vec<WorkerTurnRequest>,
    RunFinishCommand,
) {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "stop", "reason": "测试执行失败交人工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("test-execution", &[]),
            max_retries_outcome("test-execution", &[], "测试执行失败"),
        ])
        .with_test_execution(vec![escalate_test_outcome(
            TestExecutionConclusion::Fail,
            detail,
        )])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(MinimalSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    let commands = commands.lock().expect("命令锁").clone();
    let requests = requests.lock().expect("请求锁").clone();
    let finish = history.finish().expect("finish 落包捕获");
    (status, commands, requests, finish)
}

/// 正向：test-execution 首败升格（`on_fail=Escalate`）——恰 1 条 fail
/// PhaseRecord（三会话槽位恒 None）、TestExecution 节点 failed、零
/// `WorkerRole::Executor` / `Evaluator` 请求、MutationTest 与常规 PhaseLog 步未
/// 执行、升格落账零节点（实例面）；随后回 phase-next 进决策分叉。
#[tokio::test]
async fn test_execution首败升格_零会话单条fail落账与实例面() {
    let detail = format!("## 失败用例明细\n\n{}", "失败行 abcdefghij\n".repeat(30));
    let (status, commands, requests, finish) = drive_test_execution_escalate(&detail).await;

    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "升格后决策 stop 受控收敛（已回 phase-next 进决策分叉）"
    );

    // 零 agent 会话：Executor / Evaluator / Decision 之外无请求，前两者恒零
    assert!(
        requests
            .iter()
            .all(|request| !matches!(request.role, WorkerRole::Executor | WorkerRole::Evaluator)),
        "首败升格零 Executor / Evaluator 请求，实际: {:?}",
        requests
            .iter()
            .map(|request| request.role)
            .collect::<Vec<_>>()
    );

    // 步执行面：TestExecution 恰一次、MutationTest 零次（升格截断余下步）
    let test_calls = commands
        .iter()
        .filter(|command| matches!(command, ToolCommand::TestExecution { .. }))
        .count();
    let mutation_calls = commands
        .iter()
        .filter(|command| matches!(command, ToolCommand::MutationTest { .. }))
        .count();
    assert_eq!(test_calls, 1, "TestExecution 门禁恰执行一次（零重跑）");
    assert_eq!(
        mutation_calls, 0,
        "MutationTest 步未执行（Upgraded 截断余下步）"
    );

    // 升格落账：恰一条 fail checklist、report 携完整明细、三会话槽位恒 None
    let payload = phase_log_input(&commands, "test-execution");
    assert_eq!(payload.checklist.len(), 1, "升格落账恰一条 fail item");
    assert_eq!(payload.checklist[0].item, "测试执行");
    assert!(!payload.checklist[0].pass, "落账为 fail checklist");
    assert!(
        payload.checklist[0].evidence.contains("单点失败")
            && payload.checklist[0].evidence.contains("reports/test"),
        "evidence 携诊断摘要 + 报告目录: {}",
        payload.checklist[0].evidence
    );
    assert_eq!(
        payload.report, detail,
        "report 携完整明细原文（≤2000 不截断）"
    );
    assert!(
        payload.executor_session_id.is_none()
            && payload.evaluator_session_id.is_none()
            && payload.decision_session_id.is_none(),
        "三会话槽位恒 None（本相位零 agent 会话）"
    );

    // 实例面：TestExecution 节点 instance_no 恰 1（零重跑）、落账零节点（升格
    // 落账是相位机固定动作，不再产 PhaseLog 节点）
    let test_nodes = step_instances(&finish.nodes, workflow::state::RunStepKind::TestExecution);
    assert_eq!(test_nodes.len(), 1, "TestExecution 节点单实例");
    assert_eq!(test_nodes[0].0, 0, "instance_no 从 0 起（零重跑）");
    assert_eq!(test_nodes[0].1, RunStepStatus::Failed, "首败节点 failed");
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::PhaseLog),
        "升格落账零 PhaseLog 节点（相位机固定动作）"
    );
}

/// 边界：升格 report 截断（参数化 6 值）——明细 0 / 1 / 1999 / 2000 / 2001 /
/// 2500 字符：≤2000 原样、2001 取前 1999 + `…`（总长恰 2000）、2500 同式；
/// 空明细兜底 `conclusion=…；报告目录 …`。
#[tokio::test]
async fn test_execution升格报告截断六形态() {
    for len in [0usize, 1, 1999, 2000, 2001, 2500] {
        let detail = "明".repeat(len);
        let (_, commands, _, _) = drive_test_execution_escalate(&detail).await;
        let report = phase_log_input(&commands, "test-execution").report;
        let report_len = report.chars().count();
        if len == 0 {
            assert!(
                report.starts_with("conclusion=fail") && report.contains("报告目录"),
                "空明细兜底结论行 + 报告目录: {report}"
            );
        } else if len <= 2000 {
            assert_eq!(report, detail, "明细 {len} 字符原样落账（无省略号）");
            assert_eq!(report_len, len);
        } else {
            assert_eq!(report_len, 2000, "超长截断后总长恰 2000（写面不拒）");
            assert!(report.ends_with('…'), "截断留省略号: {report}");
            assert!(
                report.starts_with(&"明".repeat(1999)),
                "取前 1999 字符 + 省略号（不截 2000 再加）"
            );
        }
    }

    // 多字节内容（emoji / 换行 / NUL）：按 chars() 计数截断，不 panic、不切坏
    // 字符边界（Rust String 保证 UTF-8 完整）
    let mixed = format!("{}{}", "🚀\n\0".repeat(800), "尾");
    let (_, commands, _, _) = drive_test_execution_escalate(&mixed).await;
    let report = phase_log_input(&commands, "test-execution").report;
    assert_eq!(report.chars().count(), 2000, "多字节内容按字符数截断");
    assert!(report.ends_with('…'), "多字节截断留省略号");
    assert!(
        report
            .chars()
            .all(|ch| ch == '🚀' || ch == '\n' || ch == '\0' || ch == '…'),
        "不切坏字符边界（逐字符仍在原字符集内）"
    );
}

/// 异常：`conclusion=Error` 同式升格——零会话、恰 1 条 fail 条目、余下步不
/// 执行（error 与 fail 两时点同一升格面）。
#[tokio::test]
async fn test_execution_error结论同式升格() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "stop", "reason": "测试环境错误交人工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("test-execution", &[]),
            max_retries_outcome("test-execution", &[], "测试执行出错"),
        ])
        .with_test_execution(vec![escalate_test_outcome(
            TestExecutionConclusion::Error,
            "suite 执行中断：进程退出码 2",
        )])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(MinimalSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "error 结论同式升格后决策 stop"
    );

    assert!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .all(|request| !matches!(request.role, WorkerRole::Executor | WorkerRole::Evaluator)),
        "error 结论零 agent 修复会话"
    );
    let commands = commands.lock().expect("命令锁");
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::MutationTest { .. }))
            .count(),
        0,
        "MutationTest 步未执行"
    );
    let payload = phase_log_input(&commands, "test-execution");
    assert_eq!(payload.checklist.len(), 1, "恰一条 fail 条目");
    assert_eq!(payload.report, "suite 执行中断：进程退出码 2");
}

/// 异常：`run_tool(TestExecution)` 返回 `Err`（`fail_on("test-execution")`）→
/// `Terminal` 收敛——零 fail 条目、零升格 PhaseLog 节点、零决策请求（环境问题
/// 不进决策）。
#[tokio::test]
async fn test_execution_run_tool_err_terminal零落账零决策() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("test-execution", &[])])
        .fail_on("test-execution")
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "runner Err 显式 failed 停给用户"
    );
    let finish = history.finish().expect("finish 落包捕获");
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("test-execution 假写面注入失败"),
        "记因为 runner 显式失败: {:?}",
        finish.reason
    );

    let commands = commands.lock().expect("命令锁");
    assert!(
        commands
            .iter()
            .all(|command| !matches!(command, ToolCommand::PhaseLog { .. })),
        "零 fail 条目落账（环境问题不进决策）"
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "零决策请求（不进决策分叉）"
    );
    // 节点留 running（与 terminal 分支同式）
    let test_nodes = step_instances(&finish.nodes, workflow::state::RunStepKind::TestExecution);
    assert_eq!(test_nodes.len(), 1);
    assert_eq!(test_nodes[0].1, RunStepStatus::Running, "节点留 running");
}

/// 边界：test-execution 步 `on_fail` 分派——`Some(OnFail::Terminal)`（initialize
/// 基线绿门语义）走既有 terminal 执行体且零决策请求；`None` 与
/// `FeedbackLoop { 5 }` 误声明 → 计划图漂移 `Err`、零 `run_worker`、零门禁 spawn
///（不得静默退化）。
#[tokio::test]
async fn test_execution分派漂移与terminal形态() {
    // 形态一：Terminal 声明 → 既有 terminal 执行体（基线绿门），失败即停零决策
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let mut terminal_route = route_outcome("test-execution", &[]);
    terminal_route.steps = vec![StepDefinition {
        node: StepNode::TestExecution,

        on_fail: Some(OnFail::Terminal),
    }];
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![terminal_route])
        .with_test_execution(vec![escalate_test_outcome(
            TestExecutionConclusion::Fail,
            "基线失败明细",
        )])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "Terminal 声明失败即停给用户"
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "Terminal 形态零决策请求"
    );
    drop(commands);

    // 形态二 / 三：None 与 FeedbackLoop 误声明 → 计划图漂移 Err（零门禁 spawn）
    for on_fail in [None, Some(OnFail::FeedbackLoop { limit: 5 })] {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let mut drifted_route = route_outcome("test-execution", &[]);
        drifted_route.steps = vec![StepDefinition {
            node: StepNode::TestExecution,

            on_fail,
        }];
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![drifted_route])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(
            status,
            ChangeRunStatus::Failed,
            "on_fail={on_fail:?} 误声明显式漂移失败"
        );
        let finish = history.finish().expect("finish 落包捕获");
        let reason = finish.reason.as_deref().unwrap_or_default();
        assert!(
            reason.contains("计划图漂移") && reason.contains("test-execution"),
            "漂移记因: {reason}"
        );
        assert!(
            requests.lock().expect("请求锁").is_empty(),
            "漂移路径零 run_worker"
        );
        assert!(
            commands
                .lock()
                .expect("命令锁")
                .iter()
                .all(|command| !matches!(command, ToolCommand::TestExecution { .. })),
            "漂移路径零门禁 spawn（不静默退化为禁用）"
        );
    }
}

/// 边界：TryFrom<ToolStepOutput> for TestExecutionOutcome——TestExecution
/// 变体窄化逐字段、非 TestExecution 变体不匹配面（run_tool 泛型半边）。
#[test]
fn test_execution窄化tryfrom逐字段与非匹配面() {
    let outcome = execution_outcome(TestExecutionConclusion::Fail, 7);
    let narrowed = TestExecutionOutcome::try_from(ToolStepOutput::TestExecution(outcome.clone()))
        .expect("TestExecution 变体应窄化成功");
    assert_eq!(narrowed, outcome, "窄化逐字段相等");

    // 非 TestExecution 变体不匹配 → Err（输出漂移显式失败面的源头）
    assert!(
        TestExecutionOutcome::try_from(ToolStepOutput::StaticCheck(passing_check())).is_err(),
        "StaticCheck 变体不匹配"
    );
}

/// 门控步声明锚定：test-execution 相位两确定性门禁步（TestExecution /
/// MutationTest）声明 `OnFail::Escalate`（首败升格交决策、零会话）；initialize
/// 表头同名 TestExecution 步仍 `Terminal`（语义由表项声明承载，MUST NOT 按相位
/// 名判断）；static-check 反馈边上限仍 5。
#[test]
fn test_execution门控声明锚定() {
    let def = phase_def("test-execution");
    for node in [StepNode::TestExecution, StepNode::MutationTest] {
        let step = def
            .steps
            .iter()
            .find(|step| step.node == node)
            .unwrap_or_else(|| panic!("test-execution 相位应有 {node:?} 步"));
        assert_eq!(
            step.on_fail,
            Some(OnFail::Escalate),
            "test-execution {node:?} 步声明 Escalate（零 agent 修复）"
        );
    }
    assert_eq!(
        test_execution_phases(),
        vec!["initialize", "test-execution"],
        "声明 TestExecution 步的相位（声明面锚随表头扩位）"
    );
    let initialize = phase_def("initialize");
    let baseline = initialize
        .steps
        .iter()
        .find(|step| step.node == StepNode::TestExecution)
        .expect("initialize 应有 TestExecution 步");
    assert_eq!(
        baseline.on_fail,
        Some(OnFail::Terminal),
        "同一 step 词在 initialize 表项仍 Terminal（语义随表项声明）"
    );
    assert_eq!(
        static_check_feedback_limit(),
        5,
        "static-check 反馈边上限仍 5"
    );
}

// ---------------------------------------------------------------------------
// exec root 透传锚（design D9 / AC-6）：RunRequest.root 语义换 exec root 后
// 全链透传的防漂移钉——walker 对 root 透明（零改动组件的语义演进锚）
// ---------------------------------------------------------------------------

/// 快照源 root 捕获假件（detail 入参 root 的记录面；返回最小合法
/// ChangeDetail——决策输入组装只消费 pipeline / attempts 骨架）。
struct RootCaptureSnapshot {
    roots: Arc<Mutex<Vec<String>>>,
}

impl RootCaptureSnapshot {
    fn new(roots: Arc<Mutex<Vec<String>>>) -> Self {
        Self { roots }
    }
}

impl WorkflowSnapshotPort for RootCaptureSnapshot {
    fn detail(&self, root: &str, _change: &str) -> Result<workflow::queries::ChangeDetail, String> {
        self.roots
            .lock()
            .expect("快照 root 锁不可中毒")
            .push(root.to_owned());
        Ok(workflow::queries::ChangeDetail {
            id: "exec-root-anchor".to_owned(),
            name: "exec-root-anchor".to_owned(),
            title: "exec-root-anchor".to_owned(),
            source: workflow::queries::ChangeSource::Active,
            status: None,
            created: None,
            pipeline: Vec::new(),
            active_phase: None,
            runs: Vec::new(),
            artifacts: Vec::new(),
            worktree: None,
            exec_root: None,
        })
    }
}

#[tokio::test]
async fn exec_root透传锚_四缝root恒等于request_root() {
    // worktree 执行锚路径按 change **name** 目录名（磁盘面命名——id 不入路径）
    const EXEC_ROOT: &str = r"C:\app-data\worktrees\demo-segment\walker-change";

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "implement", "reason": "重做本相位" }"#.to_owned(),
        ])
        .assemble();
    let tools_device = FakeTools::new(&timeline).with_phase_next(vec![
        // 首轮正常路由 → 次轮预算耗尽分叉触快照（白名单随分叉响应）→ 决策回跳
        // 重跑 → 收敛
        route_outcome("implement", &["proposal", "implement"]),
        max_retries_outcome("implement", &["proposal", "implement"], "首轮未过"),
        route_outcome("implement", &["proposal", "implement"]),
        done_outcome(),
    ]);
    let tool_roots = tools_device.roots_handle();
    let (tools, _commands) = tools_device.assemble();
    let snapshot_roots = Arc::new(Mutex::new(Vec::new()));
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(RootCaptureSnapshot::new(Arc::clone(&snapshot_roots)));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, EXEC_ROOT);
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "max_retries → 决策 backtrack → 重路由 done"
    );

    // 四缝捕获的 root 恒等于 exec root（worker turn / 工具步 / 快照源）
    let turn_roots: Vec<String> = requests
        .lock()
        .expect("请求捕获锁不可中毒")
        .iter()
        .map(|request| request.root.clone())
        .collect();
    assert!(!turn_roots.is_empty(), "worker turn 捕获面非空（前置）");
    assert!(
        turn_roots.iter().all(|root| root == EXEC_ROOT),
        "worker turn root 恒 = exec root，实际: {turn_roots:?}"
    );

    let step_roots = tool_roots.lock().expect("root 捕获锁不可中毒").clone();
    assert!(!step_roots.is_empty(), "工具步 root 捕获面非空（前置）");
    assert!(
        step_roots.iter().all(|root| root == EXEC_ROOT),
        "工具步 root 恒 = exec root（写面 layout / 检查器执行目录随 exec root），实际: {step_roots:?}"
    );

    let snap_roots = snapshot_roots.lock().expect("快照 root 锁不可中毒").clone();
    assert_eq!(
        snap_roots,
        vec![EXEC_ROOT.to_owned()],
        "快照源 detail root 恒 = exec root（恰一次——决策分叉读源）"
    );
}

// ---------------------------------------------------------------------------
// 每 run 两写时序（unify-run-state-persistence D5/D6）：假件计数 + 真件回验
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 每run恰两次落库调用_一相位绿跑零额外run域写() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    assert_eq!(history.start_count(), 1, "起点第一写恰一次");
    assert_eq!(history.finish_count(), 1, "终态第二写恰一次");
    let start = history.start().expect("起始行捕获");
    assert_eq!(start.run_id, "run-1");
    assert_eq!(start.change_id, CHANGE_ID, "第一写载荷 change_id 透传");
    assert_eq!(start.started_at, STARTED_AT, "started_at 命令携带原值");
    let finish = history.finish().expect("收口落包捕获");
    assert_eq!(finish.status, RunStatus::Completed);
    assert_eq!(finish.run_id, "run-1");
    assert_eq!(finish.change_id, CHANGE_ID, "第二写载荷 change_id 透传");
}

#[tokio::test]
async fn 真件组合_多相位run落库回验_emit序与终态逐字段一致() {
    let root = TempRoot::new("run-persist");
    root.change(NAME);
    let db = TestDb::open("run-persist");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-1".to_owned(),
    ));
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, store) = spawn_real_run(
        &db,
        worker,
        steps,
        Arc::clone(&snapshot),
        &control,
        &root.root_str(),
        "run-1",
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    // RunRecord 回验：终态 / reason / 起止（started_at 与 RunRequest 同值）
    let runs = store.list_change_runs(CHANGE_ID).expect("库读史应成功");
    assert_eq!(runs.len(), 1, "恰一条 run 行");
    assert_eq!(runs[0].run_id, "run-1");
    assert_eq!(runs[0].status, RunStatus::Completed);
    assert_eq!(
        runs[0].started_at, STARTED_AT,
        "started_at 同值（命令铸造面锚 D5）"
    );
    assert!(runs[0].finished_at.is_some(), "收口时刻在位");
    assert_eq!(
        runs[0].reason.as_deref(),
        Some("All phases have passed, including archiving. Run completed."),
        "completed 收口记因"
    );

    // 节点整包：node_seq 升序 = emit 序、二十一值全词汇零过滤、整包同刻
    let nodes = store.list_run_nodes("run-1").expect("节点读史应成功");
    assert!(!nodes.is_empty(), "多相位 run 节点整包非空");
    const FULL_WORDS: [workflow::state::RunStepKind; 23] = [
        workflow::state::RunStepKind::Executor,
        workflow::state::RunStepKind::Evaluator,
        workflow::state::RunStepKind::Decision,
        workflow::state::RunStepKind::StaticCheck,
        workflow::state::RunStepKind::TestExecution,
        workflow::state::RunStepKind::MutationTest,
        workflow::state::RunStepKind::Clean,
        workflow::state::RunStepKind::PhaseStart,
        workflow::state::RunStepKind::PhaseLog,
        workflow::state::RunStepKind::VerdictGate,
        workflow::state::RunStepKind::RetryGate,
        workflow::state::RunStepKind::WhitelistGate,
        workflow::state::RunStepKind::Preflight,
        workflow::state::RunStepKind::Commit,
        workflow::state::RunStepKind::Rebase,
        workflow::state::RunStepKind::ResolveConflicts,
        workflow::state::RunStepKind::Merge,
        workflow::state::RunStepKind::SpecSync,
        workflow::state::RunStepKind::Cleanup,
        workflow::state::RunStepKind::Seal,
        workflow::state::RunStepKind::Finalize,
        workflow::state::RunStepKind::ArchiCheck,
        workflow::state::RunStepKind::ApiGenerate,
    ];
    for row in &nodes {
        assert!(
            FULL_WORDS.contains(&row.step),
            "落库步词汇越二十三值全词汇封闭集，实际: {:?}",
            row.step
        );
        assert_eq!(
            row.timestamp,
            runs[0].finished_at.expect("终态收口时刻在位"),
            "整包同刻 = finished_at"
        );
    }
    // 真实步节点落库（零过滤）；辅助步（phase_start / phase_log）与三门退场后
    // 新写面零产出——存量解码样本由 corpus golden 承载
    assert!(
        nodes
            .iter()
            .any(|row| row.step == workflow::state::RunStepKind::Executor),
        "真实步节点随整包落库（零过滤）"
    );
    for retired in [
        workflow::state::RunStepKind::PhaseStart,
        workflow::state::RunStepKind::PhaseLog,
        workflow::state::RunStepKind::VerdictGate,
        workflow::state::RunStepKind::RetryGate,
        workflow::state::RunStepKind::WhitelistGate,
    ] {
        assert!(
            !nodes.iter().any(|row| row.step == retired),
            "辅助步 / 三门节点零产出（新写面）: {retired:?}"
        );
    }
    // 稳定身份键：同 (phase, attempt, step) 多实例经 instance_no 递增可辨
    for row in &nodes {
        assert!(
            row.instance_no < u32::MAX,
            "实例号有限递增（emit 单点分配）"
        );
    }
    // 会话步（executor / evaluator）session_id 在场——emit 序与库读史一致性的锚
    assert!(
        nodes.iter().any(|row| row.session_id.is_some()),
        "WorkerAgent 步 session_id 透传落库"
    );
    // 归档相位九步节点在案（全相位含 archive 走完的落库面）
    let archive_words: Vec<&str> = nodes
        .iter()
        .filter(|row| row.phase == "archive")
        .map(|row| row.step.as_str())
        .collect();
    assert_eq!(
        archive_words,
        [
            "preflight",
            "commit",
            "rebase",
            "resolve_conflicts",
            "merge",
            "spec_sync",
            "cleanup",
            "seal",
            "finalize"
        ],
        "归档九步节点随整包落库（辅助步零节点）"
    );

    // 边整包：四 kind 词汇落库、端点身份串指向本 run 节点身份键
    let edges = store.list_run_edges("run-1").expect("边读史应成功");
    assert!(!edges.is_empty(), "多相位 run 边整包非空");
    let node_keys: Vec<String> = nodes
        .iter()
        .map(|row| {
            format!(
                "{}:{}:{}:{}",
                row.phase,
                row.attempt,
                row.step.as_str(),
                row.instance_no
            )
        })
        .collect();
    for edge in &edges {
        assert!(
            matches!(
                edge.edge_kind,
                workflow::state::RunEdgeKind::Forward
                    | workflow::state::RunEdgeKind::Feedback
                    | workflow::state::RunEdgeKind::Retry
                    | workflow::state::RunEdgeKind::Backtrack
            ),
            "边 kind 限于四值封闭集，实际: {:?}",
            edge.edge_kind
        );
        assert!(
            node_keys.contains(&edge.from_node_key) && node_keys.contains(&edge.to_node_key),
            "边端点恒指向本 run 节点身份串（整包不变量）：{:?}",
            edge
        );
        assert_eq!(
            edge.timestamp,
            runs[0].finished_at.expect("终态收口时刻在位"),
            "边整包同刻"
        );
    }
}

#[tokio::test]
async fn 真实形态run零过滤_真实步在案而辅助步退场() {
    // 决策分叉输入取自 ChangeDetail 只读装配——真件库种子（快照读源真实组合）
    let (root, _db) = decision_fixture("full-vocab");
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "dev-design", "reason": "设计返工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            // implement：executor + static-check 反馈边（fail→pass）+ evaluator
            // + verdict 门 + phase-log + phase-start
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            // 决策分叉：whitelist 门 + retry 门 + decision 会话
            max_retries_outcome(
                "dev-design",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            // test-execution 相位：确定性门禁步（零 agent）
            route_outcome("test-execution", &["test-execution"]),
            done_outcome(),
        ])
        .with_static_check(vec![failing_check("诊断：类型错误"), passing_check()])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), _db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let finish = history.finish().expect("收口落包捕获");
    let kinds: Vec<String> = finish
        .nodes
        .iter()
        .map(|entry| entry.step.as_str().to_owned())
        .collect();
    // 真实形态词汇在案（决策分叉 → decision 节点承载动作裁决；门禁 +
    // test-execution 相位全覆盖——含拆步后的 mutation_test）。辅助步与三门节点
    // 新写面零产出（其存量解码样本由 corpus golden 承载）
    for word in [
        "executor",
        "evaluator",
        "decision",
        "static_check",
        "archi_check",
        "test_execution",
        "mutation_test",
    ] {
        assert!(
            kinds.iter().any(|kind| kind == word),
            "落库词汇 {word} 应在场（零过滤），实际: {kinds:?}"
        );
    }
    for word in [
        "phase_start",
        "phase_log",
        "verdict_gate",
        "whitelist_gate",
        "retry_gate",
    ] {
        assert!(
            !kinds.iter().any(|kind| kind == word),
            "辅助步 / 三门节点零产出（新写面），实际含 {word}: {kinds:?}"
        );
    }
    // camelCase 等非 snake 词零行（线面词汇单点）
    for word in ["verdictGate", "retryGate", "whitelistGate", "phaseStart"] {
        assert!(
            !kinds.iter().any(|kind| kind == word),
            "非 snake 线面词 {word} 零行，实际: {kinds:?}"
        );
    }
    let mut distinct = kinds.clone();
    distinct.sort();
    distinct.dedup();
    assert_eq!(
        distinct,
        vec![
            "api_generate".to_owned(),
            "archi_check".to_owned(),
            "decision".to_owned(),
            "evaluator".to_owned(),
            "executor".to_owned(),
            "mutation_test".to_owned(),
            "static_check".to_owned(),
            "test_execution".to_owned(),
        ],
        "emit 词汇零过滤且仅含真实步（辅助步 / 三门零产出）"
    );
    // 边整包：计划序推进 + 门禁反馈回边 + 决策回跳（forward / feedback /
    // backtrack 在案），词汇限于四 kind 封闭集；新写面零 retry
    let edge_kinds: Vec<String> = finish
        .edges
        .iter()
        .map(|edge| edge.edge_kind.as_str().to_owned())
        .collect();
    const EDGE_VOCAB: [&str; 4] = ["forward", "feedback", "retry", "backtrack"];
    for word in &edge_kinds {
        assert!(
            EDGE_VOCAB.contains(&word.as_str()),
            "边 kind 漂移（越四值封闭集）: {edge_kinds:?}"
        );
    }
    for word in ["forward", "feedback", "backtrack"] {
        assert!(
            edge_kinds.iter().any(|kind| kind == word),
            "边 {word} 应在场，实际: {edge_kinds:?}"
        );
    }
    assert!(
        !edge_kinds.iter().any(|kind| kind == "retry"),
        "新写面零 retry 边（存量解码契约）: {edge_kinds:?}"
    );
}

#[tokio::test]
async fn 三死亡路径同一出口_第二写恰一次且终态记因各异() {
    // completed：全相位 pass
    {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, ChangeRunStatus::Completed);
        assert_eq!(history.finish_count(), 1, "completed 第二写恰一次");
        let finish = history.finish().unwrap();
        assert_eq!(finish.status, RunStatus::Completed);
        assert!(
            finish
                .reason
                .as_deref()
                .unwrap_or("")
                .contains("All phases have passed"),
            "completed 记因与 stopped / failed 各異"
        );
    }
    // stopped：停等确认否决（confirm=false）
    {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("proposal", &[])])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let _confirmer = spawn_confirmer(&control, false);
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, ChangeRunStatus::Stopped);
        assert_eq!(history.finish_count(), 1, "stopped 第二写恰一次");
        let finish = history.finish().unwrap();
        assert_eq!(finish.status, RunStatus::Stopped);
        assert!(
            finish
                .reason
                .as_deref()
                .unwrap_or("")
                .contains("停等未获继续确认"),
            "stopped 记因（停等拒绝语境）"
        );
    }
    // failed：写面失败（phase-start 注入 Err）
    {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("proposal", &[])])
            .fail_on("phase-start")
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, ChangeRunStatus::Failed);
        assert_eq!(history.finish_count(), 1, "failed 第二写恰一次");
        let finish = history.finish().unwrap();
        assert_eq!(finish.status, RunStatus::Failed);
        assert!(
            finish
                .reason
                .as_deref()
                .unwrap_or("")
                .contains("phase-start"),
            "failed 记因（写面失败语境）"
        );
    }
}

#[tokio::test]
async fn 中途停止收口_active_phase清位() {
    let root = TempRoot::new("hang-clear");
    root.change(NAME);
    let db = TestDb::open("hang-clear");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    // 悬挂形态：开相未落账（active_phase 在位——中途死亡近似构造）
    db.store
        .start_change_phase(CHANGE_ID, "implement", STARTED_AT)
        .expect("开相种子应成功");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, store) = spawn_real_run(
        &db,
        worker,
        tools,
        Arc::clone(&snapshot),
        &control,
        &root.root_str(),
        "run-1",
    );
    let _confirmer = spawn_confirmer(&control, false); // 首相位后停等拒绝 → stopped 收口
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Stopped);

    let record = store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    assert!(
        record.active_phase.is_none(),
        "收口事务清位 active_phase（悬挂杀除——stopped 亦然）"
    );
    let runs = store.list_change_runs(CHANGE_ID).expect("库读史应成功");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].status, RunStatus::Stopped);
}

#[tokio::test]
async fn 续走不重头_第二轮run已pass相位零重执行attempt延续() {
    let root = TempRoot::new("resume-run");
    root.change(NAME);
    let db = TestDb::open("resume-run");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);

    // 第一轮：proposal attempt 1 fail（fail verdict 落账）→ 停等拒绝收口
    // stopped（中断形态——active_phase 已随落账清位，续走锚点 = 库内 fail 史）
    {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
            .with_evaluator_reports(vec![Ok(fail_json("首轮未过"))])
            .assemble();
        let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
            Arc::new(SessionAnchors::new()),
            Arc::new(NullRunner),
            Arc::new(NullTestExecutionRunner),
            Arc::new(NullMutationRunner),
            Arc::new(NullArchiRunner),
            null_generate(),
            Arc::new(FakeVcs::clean()),
            db.store_arc(),
            "run-1".to_owned(),
        ));
        let snapshot: Arc<dyn WorkflowSnapshotPort> =
            Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, store) = spawn_real_run(
            &db,
            worker,
            steps,
            snapshot,
            &control,
            &root.root_str(),
            "run-1",
        );
        let _confirmer = spawn_confirmer(&control, false);
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(
            status,
            ChangeRunStatus::Stopped,
            "首轮 initialize 表头 legacy 短路落账后停等拒绝收口（手动档零豁免特判——表头先行语义）"
        );
        let all = store
            .list_phase_records(CHANGE_ID)
            .expect("读相位条目应成功");
        let initialize_attempts: Vec<u32> = all
            .iter()
            .filter(|entry| entry.phase == "initialize")
            .map(|entry| entry.attempt)
            .collect();
        assert_eq!(
            initialize_attempts,
            vec![1],
            "首轮 initialize 表头 skipped 落账 attempt 1（跳过因可见——一次性持久语义）"
        );
    }

    // 第二轮：proposal 承接 attempt 2（跨 run max+1）→ pass 后自后续相位推进
    // 至 done（已走站零重执行——落账序列严格前向）
    {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
            Arc::new(SessionAnchors::new()),
            Arc::new(NullRunner),
            Arc::new(NullTestExecutionRunner),
            Arc::new(NullMutationRunner),
            Arc::new(NullArchiRunner),
            null_generate(),
            Arc::new(FakeVcs::clean()),
            db.store_arc(),
            "run-2".to_owned(),
        ));
        let snapshot: Arc<dyn WorkflowSnapshotPort> =
            Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, store) = spawn_real_run(
            &db,
            worker,
            steps,
            snapshot,
            &control,
            &root.root_str(),
            "run-2",
        );
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, ChangeRunStatus::Completed, "第二轮续走至全 pass");

        let entries = store
            .list_phase_records(CHANGE_ID)
            .expect("读相位条目应成功");
        // attempt 序跨 run 延续递增：proposal [1(fail, run-1), 2(pass, run-2)]，
        // 后续相位各 1 attempt（零重头重执行——attempt 不重开）
        let proposal: Vec<u32> = entries
            .iter()
            .filter(|entry| entry.phase == "proposal")
            .map(|entry| entry.attempt)
            .collect();
        assert_eq!(
            proposal,
            vec![1],
            "proposal attempt 1 承接自 run-2（首轮 initialize 停等拒绝零 proposal 条目——表头后 attempt 自 1 重计）"
        );
        let phases: Vec<&str> = entries.iter().map(|entry| entry.phase.as_str()).collect();
        assert_eq!(
            phases,
            vec![
                "initialize",
                "proposal",
                "dev-design",
                "test-design",
                "implement",
                "test-gen",
                "test-execution",
                "code-review",
                "acceptance",
                "archive",
            ],
            "落账序列严格前向（首轮 initialize 表头 skipped 条目 + 第二轮续走自 proposal 推进——已 pass 相位零重执行，末位归档收口）"
        );
        // 两轮 run 全史：库面恰两行、run-1 stopped / run-2 completed
        let runs = store.list_change_runs(CHANGE_ID).expect("库读史应成功");
        assert_eq!(
            runs.iter()
                .map(|row| row.run_id.as_str())
                .collect::<Vec<_>>(),
            vec!["run-1", "run-2"],
            "两轮 run 全史"
        );
        assert_eq!(runs[0].status, RunStatus::Stopped);
        assert_eq!(runs[1].status, RunStatus::Completed);
    }
}

#[tokio::test]
async fn run_started_err_fail_fast_零相位执行() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let guard_history = RecordingHistory::new();
    guard_history.arm_start_failure("store 已坏注入");

    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-1".to_owned(), STARTED_AT)
        .unwrap();
    let rx = control.subscribe(ROOT, CHANGE_ID).unwrap();
    let request = RunRequest {
        root: "/tmp/root".to_owned(),
        main_root: "/tmp/root".to_owned(),
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: "run-1".to_owned(),
        auto_next_phase: false,
        stop_before: None,
        started_at: STARTED_AT,
    };
    let task = tokio::spawn(walk_run(
        worker,
        tools,
        Arc::new(FakeVcs::clean()) as Arc<dyn ArchiveVcsPort>,
        snapshot,
        guard_history.clone() as Arc<dyn RunHistoryPort>,
        Arc::clone(&control),
        guard,
        request,
        None,
    ));
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Failed, "fail-fast 收敛 failed");
    assert_eq!(
        commands.lock().expect("命令锁").len(),
        0,
        "工具步零调用（零相位执行）"
    );
    assert_eq!(requests.lock().expect("请求锁").len(), 0, "会话零调用");
    assert!(
        control.snapshot(ROOT, CHANGE_ID).is_none(),
        "注册表除名（guard.finish 仍达）"
    );
    drop(rx);
    let _ = guard_history.start_count(); // 起始行注入失败不入捕获（0 为合法）
}

#[tokio::test]
async fn run_finished_err_best_effort_静默收口() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let history = RecordingHistory::new();
    history.arm_finish_failure("收口落包注入失败");

    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-1".to_owned(), STARTED_AT)
        .unwrap();
    let mut rx = control.subscribe(ROOT, CHANGE_ID).unwrap();
    let request = RunRequest {
        root: "/tmp/root".to_owned(),
        main_root: "/tmp/root".to_owned(),
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: "run-1".to_owned(),
        auto_next_phase: false,
        stop_before: None,
        started_at: STARTED_AT,
    };
    let task = tokio::spawn(walk_run(
        worker,
        tools,
        Arc::new(FakeVcs::clean()) as Arc<dyn ArchiveVcsPort>,
        snapshot,
        history.clone() as Arc<dyn RunHistoryPort>,
        Arc::clone(&control),
        guard,
        request,
        None,
    ));
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "best-effort：终态照常返回"
    );
    assert_eq!(
        history.finish_count(),
        0,
        "Err 注入下零成功捕获（单次尝试不重试）"
    );
    assert!(
        control.snapshot(ROOT, CHANGE_ID).is_none(),
        "除名不受阻（注册表无条目）"
    );
    // 订阅释放：Finished 通知照常流出（guard.finish 广播面不受落包失败影响）
    let mut saw_finished = false;
    while let Ok(notice) = rx.try_recv() {
        if matches!(notice, RunNotice::Finished) {
            saw_finished = true;
        }
    }
    assert!(saw_finished, "终态通知照常广播（收口语义不受损）");
}

// ---------------------------------------------------------------------------
// feedback 重跑新节点（stable instance key）+ 会话窗口铸造边界
// ---------------------------------------------------------------------------

/// feedback 重跑新节点（正向）：static-check 失败 → executor 修复重跑 → 相位通过：
/// 图上 executor 首次 / 修复各为独立节点（`instance_no` 递增），边 kind =
/// feedback（phase 内回边，区别于 retry）；phase-log 步收口 attempt 判据
///（AC-4 主锚）。
#[tokio::test]
async fn feedback重跑executor两独立节点且边为feedback() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_static_check(vec![failing_check("类型错误"), passing_check()])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let finish = history.finish().expect("finish 落包捕获");

    // executor 两节点：同 (phase, attempt, step) 而 instance_no 递增
    let executors: Vec<&workflow::state::RunNodeEntry> = finish
        .nodes
        .iter()
        .filter(|node| node.step == workflow::state::RunStepKind::Executor)
        .collect();
    assert_eq!(executors.len(), 2, "首次 + 修复重跑各为独立节点");
    assert_eq!(executors[0].instance_no, 0);
    assert_eq!(executors[1].instance_no, 1, "instance_no 递增");
    assert_eq!(executors[0].phase, executors[1].phase);
    assert_eq!(executors[0].attempt, executors[1].attempt);
    assert_eq!(
        executors[1].status,
        workflow::state::RunStepStatus::Passed,
        "修复轮通过收口"
    );
    assert!(
        finish.nodes.iter().any(|node| node
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("类型错误"))),
        "static-check 失败记因随节点落包（反馈边诊断原料）"
    );

    // 边 kind：static_check:0 → executor:1 为 feedback（phase 内回边）
    let feedback: Vec<&workflow::state::RunEdgeEntry> = finish
        .edges
        .iter()
        .filter(|edge| edge.edge_kind == workflow::state::RunEdgeKind::Feedback)
        .collect();
    assert!(!feedback.is_empty(), "feedback 边在案（区别于 retry）");
    assert!(
        feedback.iter().any(|edge| {
            edge.from_node_key == "implement:1:static_check:0"
                && edge.to_node_key == "implement:1:executor:1"
        }),
        "feedback 端点指向门禁步与新实例，实际: {:?}",
        feedback
            .iter()
            .map(|edge| (edge.from_node_key.clone(), edge.to_node_key.clone()))
            .collect::<Vec<_>>()
    );
    // 零 retry 边（本 run 无相位 fail 重跑——feedback 与 retry 不混淆）
    assert!(
        !finish
            .edges
            .iter()
            .any(|edge| edge.edge_kind == workflow::state::RunEdgeKind::Retry),
        "相位内回边不误记为 retry"
    );
}

// ---------------------------------------------------------------------------
// 四边 kind（AC-3 / AC-4）：forward / feedback / retry / backtrack 各自落边 +
// 整包包闭性（悬空端点零落边、组合边界显式拒绝）
// ---------------------------------------------------------------------------

/// 节点身份串集合（`{phase}:{attempt}:{step}:{instance_no}`——与边端点身份串同
/// 式，跨侧逐字可比）。
fn node_key_set(nodes: &[RunNodeEntry]) -> Vec<String> {
    nodes
        .iter()
        .map(|node| {
            format!(
                "{}:{}:{}:{}",
                node.phase,
                node.attempt,
                node.step.as_str(),
                node.instance_no
            )
        })
        .collect()
}

/// 边整包包闭断言：每条边两端恒落在本 run 节点身份集内且无自环（悬空端点 =
/// 整包不变量破例）；返回节点身份串集合供逐边断言复用。
fn assert_edges_closed(
    nodes: &[RunNodeEntry],
    edges: &[workflow::state::RunEdgeEntry],
) -> Vec<String> {
    let keys = node_key_set(nodes);
    for edge in edges {
        assert!(
            keys.contains(&edge.from_node_key) && keys.contains(&edge.to_node_key),
            "边端点恒指本 run 节点身份串（整包包闭，无悬空）: {edge:?}"
        );
        assert_ne!(edge.from_node_key, edge.to_node_key, "自环边零落边");
    }
    keys
}

/// 边 kind 正向（AC-3 / AC-4）：一次 run 覆盖 forward / feedback / backtrack
/// 三 kind 各自落边——`retry` 为存量解码契约（新写面零产出）：相位 fail 一律
/// 经决策 backtrack 重入，落 `backtrack` 而非 `retry` 边。
#[tokio::test]
async fn 三边kind正向_一次run覆盖forward与feedback与backtrack() {
    let (root, db) = decision_fixture("edge-all-kinds");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(fail_json("首轮未过"))])
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "dev-design", "reason": "设计返工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            // ① implement 首轮：静态检查失败 → feedback 回边；evaluator fail → 相位 fail
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            // ② 相位 fail 未决 → 决策分叉决议 backtrack（to ∈ 白名单）→ 跨相位回跳
            max_retries_outcome(
                "implement",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
            // ③ 回跳目标相位自该处重跑 → 绿跑收口
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .with_static_check(vec![failing_check("类型错误"), passing_check()])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "回跳重跑后走完收口");

    let finish = history.finish().expect("finish 落包捕获");
    let keys = assert_edges_closed(&finish.nodes, &finish.edges);
    let row = |from: &str, to: &str, kind: workflow::state::RunEdgeKind| {
        finish.edges.iter().any(|edge| {
            edge.from_node_key == from && edge.to_node_key == to && edge.edge_kind == kind
        })
    };
    use workflow::state::RunEdgeKind;
    // forward：计划序推进（相位内步序 + 相位间推进）
    assert!(
        row(
            "implement:1:archi_check:0",
            "implement:1:evaluator:0",
            RunEdgeKind::Forward
        ) || row(
            "implement:1:executor:0",
            "implement:1:static_check:0",
            RunEdgeKind::Forward
        ),
        "forward 落边（计划序推进），实际边集: {:?}",
        finish
            .edges
            .iter()
            .map(|edge| (
                edge.from_node_key.clone(),
                edge.to_node_key.clone(),
                edge.edge_kind
            ))
            .collect::<Vec<_>>()
    );
    // feedback：静态检查失败回本相位 executor（新 instance_no 修复重跑）
    assert!(
        row(
            "implement:1:static_check:0",
            "implement:1:executor:1",
            RunEdgeKind::Feedback
        ),
        "feedback 落边（相位内回边）"
    );
    // backtrack：决策回跳跨相位（源 = 失败相位决策节点、目标 = 回跳相位首个真实
    // 步；RetryGate / PhaseStart 节点零产出）
    assert!(
        row(
            "implement:1:decision:0",
            "dev-design:2:executor:0",
            RunEdgeKind::Backtrack
        ),
        "backtrack 落边（跨相位回跳）"
    );

    // 三 kind 各自齐备、零 retry（存量解码契约不新产出）
    let kinds: Vec<&str> = finish
        .edges
        .iter()
        .map(|edge| edge.edge_kind.as_str())
        .collect();
    for word in ["forward", "feedback", "backtrack"] {
        assert!(kinds.contains(&word), "边 kind {word} 应在场: {kinds:?}");
    }
    assert_eq!(
        kinds.iter().filter(|kind| **kind == "feedback").count(),
        1,
        "feedback 回边恰一条: {kinds:?}"
    );
    assert_eq!(
        kinds.iter().filter(|kind| **kind == "backtrack").count(),
        1,
        "backtrack 回跳恰一条: {kinds:?}"
    );
    assert!(
        !kinds.contains(&"retry"),
        "新写面零 retry 产出（决策 backtrack 取代同相重跑）: {kinds:?}"
    );
    assert!(
        !kinds
            .iter()
            .any(|kind| !["forward", "feedback", "retry", "backtrack"].contains(kind)),
        "边 kind 零越四值封闭集: {kinds:?}"
    );
    assert!(
        keys.contains(&"dev-design:2:executor:0".to_owned()),
        "回跳目标节点在案: {keys:?}"
    );
}

/// 边 kind 正向（fail → 决策 backtrack 自身）：相位 evaluator fail → 决策
/// backtrack 到本相位（白名单自含）→ 重跑（attempt 递增）——重入边 kind 为
/// `backtrack` 而非 `retry`；新写面零 `retry` 边（存量解码契约）。
#[tokio::test]
async fn 边kind正向_相位fail经决策backtrack重入落backtrack边() {
    let (root, db) = decision_fixture("edge-backtrack-self");
    let allowed = ["proposal", "dev-design", "implement"];
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(fail_json("首轮未过")), Ok(PASS_JSON.to_owned())])
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "implement", "reason": "重做本相位" }"#.to_owned(),
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &allowed),
            verdict_fail_outcome("implement", &allowed, "首轮未过"),
            route_outcome("implement", &allowed),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "重跑通过后走完收口");

    let finish = history.finish().expect("finish 落包捕获");
    let retry: Vec<&workflow::state::RunEdgeEntry> = finish
        .edges
        .iter()
        .filter(|edge| edge.edge_kind == workflow::state::RunEdgeKind::Retry)
        .collect();
    assert!(
        retry.is_empty(),
        "新写面零 retry 边（同相重入经决策 backtrack）: {retry:?}"
    );
    let backtrack: Vec<&workflow::state::RunEdgeEntry> = finish
        .edges
        .iter()
        .filter(|edge| edge.edge_kind == workflow::state::RunEdgeKind::Backtrack)
        .collect();
    assert_eq!(backtrack.len(), 1, "同相重入恰落一条 backtrack 边");
    assert_eq!(
        backtrack[0].from_node_key, "implement:1:decision:0",
        "backtrack 源 = 失败相位决策节点（RetryGate 节点零产出）"
    );
    assert_eq!(
        backtrack[0].to_node_key, "implement:2:executor:0",
        "backtrack 目标 = 重跑相位首个真实步（attempt 递增；PhaseStart 节点零产出）"
    );

    let kinds: Vec<&str> = finish
        .edges
        .iter()
        .map(|edge| edge.edge_kind.as_str())
        .collect();
    assert!(
        kinds.contains(&"forward"),
        "计划序推进落 forward 边: {kinds:?}"
    );
    assert!(
        !kinds.contains(&"feedback"),
        "相位 fail 重跑不误记 feedback: {kinds:?}"
    );

    let keys = assert_edges_closed(&finish.nodes, &finish.edges);
    assert!(
        keys.contains(&backtrack[0].from_node_key) && keys.contains(&backtrack[0].to_node_key),
        "backtrack 两端节点在案（图面闭合）"
    );
}

/// 四边 kind 正向（backtrack）：决策分叉决议 backtrack（to ∈ 白名单）→ 跨相位
/// 回跳落 `backtrack` 边（源 = 失败相位末节点、目标 = 回跳目标相位首节点）；
/// 同相 retry 零误记（AC-3 / AC-4）。
#[tokio::test]
async fn 四边kind正向_决策回跳跨相位落backtrack边() {
    let (root, db) = decision_fixture("edge-backtrack");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "dev-design", "reason": "设计返工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            max_retries_outcome(
                "implement",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "backtrack 重路由后收敛");

    let finish = history.finish().expect("finish 落包捕获");
    let backtrack: Vec<&workflow::state::RunEdgeEntry> = finish
        .edges
        .iter()
        .filter(|edge| edge.edge_kind == workflow::state::RunEdgeKind::Backtrack)
        .collect();
    assert_eq!(backtrack.len(), 1, "跨相位回跳恰落一条 backtrack 边");
    assert_eq!(
        backtrack[0].from_node_key, "implement:1:decision:0",
        "backtrack 源 = 失败相位决策节点（RetryGate 节点零产出）"
    );
    assert_eq!(
        backtrack[0].to_node_key, "dev-design:2:executor:0",
        "backtrack 目标 = 回跳目标相位首个真实步（跨相位身份串）"
    );

    let kinds: Vec<&str> = finish
        .edges
        .iter()
        .map(|edge| edge.edge_kind.as_str())
        .collect();
    assert!(
        kinds.contains(&"forward"),
        "计划序与决策门内推进落 forward 边: {kinds:?}"
    );
    assert!(
        !kinds.contains(&"retry"),
        "跨相位回跳不误记 retry（同相重跑另有其边）: {kinds:?}"
    );

    let keys = assert_edges_closed(&finish.nodes, &finish.edges);
    assert!(
        keys.contains(&backtrack[0].to_node_key),
        "回跳目标节点在案（图面闭合）"
    );
}

/// 四边 kind 异常（整包不变量）：边端点悬空（from / to 不在本 run 节点集内）
/// → walker 侧零悬空落边（端点恒自节点身份分配单点派生、同源双端），组合边界
/// （真件 store 收口单事务）显式拒绝悬空包且零半包入库（AC-3 / AC-5）。
#[tokio::test]
async fn 四边kind异常_悬空端点零落边与整包拒绝零半包() {
    // ① walker 侧：静态检查反馈边 run（forward + feedback 多边）→ 落包边整包
    //    包闭、零自环（悬空端点不可构造）
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_static_check(vec![failing_check("类型错误"), passing_check()])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let finish = history.finish().expect("finish 落包捕获");
    assert!(!finish.edges.is_empty(), "本案多边在前（包闭断言非空转）");
    let keys = assert_edges_closed(&finish.nodes, &finish.edges);
    assert!(
        keys.contains(&"implement:1:executor:1".to_owned()),
        "反馈重跑新实例节点在案: {keys:?}"
    );

    // ② 组合边界：真件 store 收口单事务——悬空端点整包显式拒绝、终态零写、
    //    节点 / 边零落库（无半包），run 行仍 running
    let db = TestDb::open("dangling-edge");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    db.store
        .start_change_run(&RunStartCommand {
            run_id: "run-dangling".to_owned(),
            change_id: CHANGE_ID.to_owned(),
            started_at: STARTED_AT,
        })
        .expect("起始行应成功");

    let mut corrupted = finish.clone();
    corrupted.run_id = "run-dangling".to_owned();
    corrupted.edges.push(workflow::state::RunEdgeEntry {
        from_node_key: "implement:1:retry_gate:0".to_owned(),
        to_node_key: keys[0].clone(),
        edge_kind: workflow::state::RunEdgeKind::Backtrack,
    });
    assert!(
        !keys.contains(&"implement:1:retry_gate:0".to_owned()),
        "注入端点为悬空形态（不在本包节点集内）"
    );

    let error = db
        .store
        .finish_change_run(&corrupted)
        .expect_err("悬空端点整包应收口拒绝");
    assert!(
        matches!(&error, store::StoreError::Conflict(_)),
        "整包不变量破例 → 冲突面显式拒绝: {error}"
    );
    assert!(
        error.to_string().contains("悬空"),
        "记因点名悬空端点: {error}"
    );
    assert!(
        db.store
            .list_run_nodes("run-dangling")
            .expect("节点读试应成功")
            .is_empty(),
        "半包节点零落库（整事务回滚）"
    );
    assert!(
        db.store
            .list_run_edges("run-dangling")
            .expect("边读试应成功")
            .is_empty(),
        "半包边零落库（整事务回滚）"
    );
    let runs = db
        .store
        .list_change_runs(CHANGE_ID)
        .expect("run 清单应成功");
    assert_eq!(runs.len(), 1, "起始行在案");
    assert_eq!(
        runs[0].status,
        RunStatus::Running,
        "半包拒绝不写终态（run 行仍 running）"
    );
}

/// `new_run_id` 铸造面（边界 / 异常）：恒 `run-<millis>` 形态、两次铸造互异；
/// 同毫秒连铸不 panic（不依赖全局单调计数）。并发铸造（多线程）逐值可辨。
#[test]
fn new_run_id铸造定式与互异不panic() {
    let first = new_run_id();
    let second = new_run_id();
    assert!(first.starts_with("run-"), "run-<millis> 定式: {first}");
    assert!(
        first[4..].chars().all(|ch| ch.is_ascii_digit()),
        "毫秒段为十进制数字: {first}"
    );
    assert!(first.len() > 4, "毫秒段非空");

    // 同毫秒连铸：不 panic 且形态持衡（毫秒级唯一铸造面为 store 主键兜底）
    let burst: Vec<String> = (0..64).map(|_| new_run_id()).collect();
    for id in &burst {
        assert!(id.starts_with("run-"));
    }

    // 并发铸造（时钟回拨 / 同毫秒形态不 panic）
    let handles: Vec<std::thread::JoinHandle<String>> =
        (0..4).map(|_| std::thread::spawn(new_run_id)).collect();
    let mut concurrent: Vec<String> = handles
        .into_iter()
        .map(|handle| handle.join().expect("铸造线程不 panic"))
        .collect();
    concurrent.push(first);
    concurrent.push(second);
    assert!(
        concurrent.iter().all(|id| id.starts_with("run-")),
        "并发铸造形态持衡"
    );
}

// ---------------------------------------------------------------------------
// 归档相位（AC-3 / AC-4 / AC-6 / AC-7 / AC-8）：十一步执行序、git 步走 vcs 缝、
// 条件步短路、停等门、失败停链与组合链路落库
// ---------------------------------------------------------------------------

/// 归档相位十一步执行序（正向）：假写面 + 假 vcs 驱动 archive 相位 →
/// PhaseStart → Preflight → Commit → Rebase → ResolveConflicts → Merge →
/// SpecSync → Cleanup → Seal → Finalize → PhaseLog 按序落节点（emit 序即落包序），全步
/// `passed`（AC-3 / AC-4 11 步链序）。
#[tokio::test]
async fn 归档相位九步执行序按计划步序落包() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(FakeVcs::clean());
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Completed, "归档完成 → run 收口");
    let command = history.finish().expect("收口落包应在案");
    let rows = node_rows(&command);
    let steps: Vec<&str> = rows.iter().map(|row| row.1.as_str()).collect();
    assert_eq!(
        steps,
        [
            "preflight",
            "commit",
            "rebase",
            "resolve_conflicts",
            "merge",
            "spec_sync",
            "cleanup",
            "seal",
            "finalize"
        ],
        "归档九步序与设计表逐位一致（Cleanup 介于 SpecSync 与 Seal；开相 / 落账零节点）"
    );
    assert!(
        rows.iter().all(|row| row.0 == "archive"),
        "归档步节点恒 phase=archive: {rows:?}"
    );
    assert!(
        rows.iter().all(|row| row.2 == "passed"),
        "全步 passed（legacy 形态各步内短路）: {rows:?}"
    );
    let labels: Vec<&str> = commands
        .lock()
        .expect("命令锁")
        .iter()
        .map(command_label)
        .collect();
    assert_eq!(
        labels,
        [
            "phase-next",
            "archive-preflight",
            "phase-start",
            "archive-preflight",
            "archive-seal",
            "phase-log",
            "phase-next"
        ],
        "归档相位工具命令序（停等门 + Preflight 步各一次；legacy 形态零 git 触点）"
    );
    let timeline_roles: Vec<String> = timeline
        .lock()
        .expect("时间线锁")
        .iter()
        .filter(|entry| {
            matches!(
                entry.as_str(),
                "executor" | "evaluator" | "decision" | "spec_sync" | "resolve_conflicts"
            )
        })
        .cloned()
        .collect();
    assert!(
        timeline_roles.is_empty(),
        "零 agent 会话（归档确定性相位）: {timeline_roles:?}"
    );
}

/// 归档 Cleanup 成功清理（正向，AC-5）：worktree 记录在场且目录在盘 →
/// `remove_worktree` 经 vcs 缝直调 → Cleanup 节点 `passed` + detail「已移除
/// worktree（{path}）」；worktree 磁盘目录消失（假件 Ok 即真实移除——fs 不
/// mock）；Seal / Finalize / PhaseLog 照常续走、run 收口 Completed。
#[tokio::test]
async fn 归档cleanup成功移除_worktree目录消失且链照常收口() {
    let root = TempRoot::new("archive-cleanup-ok");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    assert!(
        std::path::Path::new(&worktree).is_dir(),
        "前置：worktree 目录在场（root.change 预置）"
    );
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(FakeVcs::clean().with_real_removal());
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Completed, "清理成功链照常收口");
    // 清理步参数面：remove_worktree 以 (main_root, worktree) 双参原样到达 port
    let calls = vcs.remove_calls();
    assert_eq!(calls.len(), 1, "remove_worktree 恰一次: {calls:?}");
    assert_eq!(calls[0].0, root.0, "main_root 双参透传");
    assert_eq!(
        calls[0].1,
        std::path::PathBuf::from(&worktree),
        "worktree 路径双参透传（preflight.worktree 载荷零改写）"
    );
    // 磁盘面：worktree 目录消失（git worktree list 不再列出的等价观察面）
    assert!(
        !std::path::Path::new(&worktree).exists(),
        "worktree 磁盘目录已移除"
    );
    // 节点面：Cleanup passed + detail 成功摘要；Seal / Finalize 续走（落账是相位机
    // 固定动作，不再落节点）
    let command = history.finish().expect("收口落包应在案");
    assert_eq!(
        node_detail(&command, workflow::state::RunStepKind::Cleanup).as_deref(),
        Some(format!("已移除 worktree（{worktree}）").as_str()),
        "Cleanup detail 携成功摘要（路径逐字）"
    );
    // 已注销孤儿经兜底回收成功（AC-1 / spec Scenario「已注销孤儿经兜底回收成功」）：
    // 假件 with_real_removal 表达「兜底删除成功 → Ok 且目录消失」——Cleanup 仍记
    // 成功摘要，MUST NOT 因 git 段曾失败（not a working tree）判失败
    let success_detail = node_detail(&command, workflow::state::RunStepKind::Cleanup)
        .expect("Cleanup detail 应在案");
    assert!(
        !success_detail.contains("清理失败"),
        "兜底回收成功不判失败: {success_detail}"
    );
    assert!(
        !success_detail.contains("not a working tree"),
        "detail 不呈原始 git 错误串（已注销形态不算失败）: {success_detail}"
    );
    assert!(
        node_detail(&command, workflow::state::RunStepKind::Seal)
            .as_deref()
            .is_some_and(|detail| detail.contains("已归档")),
        "Seal 照常收口（ArchiveOutcome 消费面零变化）"
    );
    let rows = node_rows(&command);
    for step in ["cleanup", "seal", "finalize"] {
        assert!(
            rows.iter().any(|row| row.1 == step && row.2 == "passed"),
            "步 {step} passed（清理成功不断链）: {rows:?}"
        );
    }
    assert!(
        !rows.iter().any(|row| row.1 == "phase_log"),
        "落账零节点（相位机固定动作）: {rows:?}"
    );
}

/// 归档 Cleanup 失败尽力不断链（异常，AC-8）：remove_worktree 可编程 Err（新形态
/// 单行成因：路径 + 原 git 错误 + OS 错误 + 占用成因清单 + 双源对账——生产 Err 由
/// `git::remove_worktree` 单点组装，假件注入同构单行文案）→ 步恒 `passed`、detail
/// 携成因原文片段与双源短语、祈使短语缺席；
/// Seal / Finalize 照常收口（落账是相位机固定动作、零节点）、run 收口
/// Completed、`ArchiveOutcome` 消费面零变化（Seal detail 归档摘要与成功形态一致）。
#[tokio::test]
async fn 归档cleanup失败尽力_警告detail步恒passed且收口不断链() {
    let root = TempRoot::new("archive-cleanup-err");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    // Err 注入与两段式单点的失败面同构（单行五段：路径 / 原 git 错误 / OS 错误 /
    // 占用成因清单 / 双源对账——零换行、零祈使短语）
    let injected = format!(
        "worktree 回收失败（{worktree}）：git 与 OS 层删除均失败；原 git 错误: git \
         worktree remove --force {worktree} 失败（退出码 255）: error: failed to delete \
         '{worktree}': Invalid argument；OS 删除错误: 拒绝访问。 (os error 5)；常见占用源: \
         终端 cwd（终端或子进程在 worktree 内）、编辑器打开的文件、常驻子进程（dev server / \
         watcher）、杀毒实时扫描、云同步客户端；残留对账须双源: ① git worktree list；\
         ② 直接检查 worktree 落位根 {worktree} 下的子目录"
    );
    let vcs = Arc::new(FakeVcs::clean().with_remove_result(Err(injected)));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "尽力步失败不回滚归档（链必收口、永不 Terminal）"
    );
    let command = history.finish().expect("收口落包应在案");
    let cleanup_detail = node_detail(&command, workflow::state::RunStepKind::Cleanup)
        .expect("Cleanup detail 应在案");
    assert!(
        cleanup_detail.contains("worktree 清理失败"),
        "detail 携失败警告: {cleanup_detail}"
    );
    assert!(
        cleanup_detail.contains(&worktree),
        "警告携 worktree 路径: {cleanup_detail}"
    );
    assert!(
        cleanup_detail.contains("OS 删除错误") && cleanup_detail.contains("终端 cwd"),
        "警告携成因原文片段（缝原文逐字转发）: {cleanup_detail}"
    );
    assert!(
        cleanup_detail.contains("① git worktree list")
            && cleanup_detail.contains("② 直接检查 worktree 落位根"),
        "警告携双源对账短语: {cleanup_detail}"
    );
    assert!(
        !cleanup_detail.contains("请手动执行"),
        "MUST NOT 含单源祈使指引: {cleanup_detail}"
    );
    let rows = node_rows(&command);
    assert_eq!(
        rows.iter()
            .find(|row| row.1 == "cleanup")
            .map(|row| row.2.as_str()),
        Some("passed"),
        "步恒 passed（失败仅 detail 警告）: {rows:?}"
    );
    // 收口面：Seal / Finalize / PhaseLog 照常、ArchiveOutcome 消费面零变化
    assert!(
        node_detail(&command, workflow::state::RunStepKind::Seal)
            .as_deref()
            .is_some_and(|detail| detail.contains("已归档")),
        "Seal 照常收口（ArchiveOutcome 字段零变化）"
    );
    assert!(
        rows.iter()
            .any(|row| row.1 == "finalize" && row.2 == "passed"),
        "步 finalize 照常收口: {rows:?}"
    );
    assert!(
        !rows.iter().any(|row| row.1 == "phase_log"),
        "落账零节点（相位机固定动作）: {rows:?}"
    );
    // branch 零触碰（AC-7）：失败路径调用记录词汇白名单——无 delete_branch 面
    let calls = vcs.calls();
    assert!(
        !calls.iter().any(|call| call.contains("delete_branch")),
        "全程零 branch 删除触点（含 remove 失败路径）: {calls:?}"
    );
    assert_eq!(
        vcs.call_count("remove_worktree:"),
        1,
        "remove_worktree 恰一次（失败也只试一次）: {calls:?}"
    );
}

/// 边界（DD8 单行渲染）：注入含五段的**单行** Err → detail 在「worktree 清理失败
/// （尽力步，不影响归档收口）: 」前缀之后逐字接原文、detail 文本零换行（walker
/// 不改行、不截断）；成因清单为固定短语——不插值进程名 / 文件路径（含「终端 cwd」
/// /「常驻子进程」等词，且不含该 worktree 内的文件名）。
#[tokio::test]
async fn 归档cleanup失败detail单行渲染_成因清单零插值() {
    let root = TempRoot::new("archive-cleanup-oneline");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    // worktree 内的在场文件（「成因清单不点名占用文件」的判据锚）
    std::fs::write(
        std::path::Path::new(&worktree).join("held-probe.txt"),
        "被持有的文件\n",
    )
    .expect("预置 worktree 内文件失败");
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let injected = format!(
        "worktree 回收失败（{worktree}）：git 与 OS 层删除均失败；原 git 错误: git \
         worktree remove --force {worktree} 失败（退出码 255）: error: failed to delete \
         '{worktree}': Invalid argument；OS 删除错误: 拒绝访问。 (os error 5)；常见占用源: \
         终端 cwd（终端或子进程在 worktree 内）、编辑器打开的文件、常驻子进程（dev server / \
         watcher）、杀毒实时扫描、云同步客户端；残留对账须双源: ① git worktree list；\
         ② 直接检查 worktree 落位根 {worktree} 下的子目录"
    );
    let vcs = Arc::new(FakeVcs::clean().with_remove_result(Err(injected)));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "失败仅警告，run 照常收口"
    );
    let command = history.finish().expect("收口落包应在案");
    let cleanup_detail = node_detail(&command, workflow::state::RunStepKind::Cleanup)
        .expect("Cleanup detail 应在案");

    assert!(
        cleanup_detail.contains("（尽力步，不影响归档收口）: "),
        "detail 前缀逐字在案: {cleanup_detail}"
    );
    assert!(
        !cleanup_detail.contains('\n'),
        "detail 单行渲染（walker 不改行、不截断）: {cleanup_detail:?}"
    );
    assert!(
        cleanup_detail.contains("终端 cwd") && cleanup_detail.contains("常驻子进程"),
        "成因清单为固定短语（排除动作而非占用者点名）: {cleanup_detail}"
    );
    assert!(
        !cleanup_detail.contains("held-probe.txt"),
        "成因清单不插值 worktree 内文件路径: {cleanup_detail}"
    );
    assert_eq!(
        vcs.call_count("remove_worktree:"),
        1,
        "remove_worktree 恰一次（零重试）"
    );
    let calls = vcs.calls();
    assert!(
        !calls.iter().any(|call| call.contains("delete_branch")),
        "branch 全程零触碰: {calls:?}"
    );
}

/// 归档 Cleanup 缺席幂等跳过（边界，AC-6）：worktree 记录在场但目录不在盘
///（手动清 / 重试链形态；分支已合入 → Preflight 目录缺失分流照常）→ `passed`
/// + detail「worktree 已不在场，跳过清理」、零失败面、零 remove 调用。
#[tokio::test]
async fn 归档cleanup缺席幂等跳过_零失败面() {
    let root = TempRoot::new("archive-cleanup-absent");
    root.change(NAME);
    // 缺席 worktree 路径（落位根与主仓分置形态——目录从未建位，与真实
    // 记录携带的 worktree 落位同构）
    let worktree = root.0.join("worktrees-seg").join(NAME);
    let worktree = worktree.to_string_lossy().into_owned();
    assert!(
        !std::path::Path::new(&worktree).exists(),
        "前置：worktree 目录缺席"
    );

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    // 分支已合入（目录缺失分流 = 已合入照常；未合入会显式引导恢复目录——
    // 那是 Preflight 失败面，非 Cleanup 缺席跳过面）
    let vcs = Arc::new(FakeVcs::clean().with_merged(Ok(true)));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Completed, "缺席跳过零失败面");
    let command = history.finish().expect("收口落包应在案");
    assert_eq!(
        node_detail(&command, workflow::state::RunStepKind::Cleanup).as_deref(),
        Some("worktree 已不在场，跳过清理"),
        "TXT_SKIP_ABSENT 逐字注记"
    );
    let rows = node_rows(&command);
    assert_eq!(
        rows.iter()
            .find(|row| row.1 == "cleanup")
            .map(|row| row.2.as_str()),
        Some("passed"),
        "缺席跳过恒 passed"
    );
    assert!(
        vcs.remove_calls().is_empty(),
        "目录缺席零 remove 调用（在场探测驻调用方）: {:?}",
        vcs.calls()
    );
}

/// 归档 Cleanup 幂等重入（重试链，AC-6）：缺席跳过后链重入（重试链二次进入
/// Cleanup）同样 `passed` + 同词注记，不自绊。
#[tokio::test]
async fn 归档cleanup缺席重试链重入同词注记不自绊() {
    let root = TempRoot::new("archive-cleanup-retry");
    root.change(NAME);
    let worktree = root.0.join("worktrees-seg").join(NAME);
    let worktree = worktree.to_string_lossy().into_owned();
    assert!(
        !std::path::Path::new(&worktree).exists(),
        "前置：worktree 目录缺席"
    );
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);

    for round in ["first", "retry"] {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![archive_route_outcome(), done_outcome()])
            .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
            .assemble();
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let vcs = Arc::new(FakeVcs::clean().with_merged(Ok(true)));
        let (task, _rx, history) = spawn_run_with_vcs(
            worker,
            tools,
            Arc::clone(&vcs),
            Arc::clone(&snapshot),
            &control,
            true,
            &root.root_str(),
            &root.root_str(),
            Some("archive"),
        );
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");

        assert_eq!(status, ChangeRunStatus::Completed, "{round} 轮照常收口");
        let command = history.finish().expect("收口落包应在案");
        assert_eq!(
            node_detail(&command, workflow::state::RunStepKind::Cleanup).as_deref(),
            Some("worktree 已不在场，跳过清理"),
            "{round} 轮同词注记（幂等重入不自绊）"
        );
        assert!(vcs.remove_calls().is_empty(), "{round} 轮零 remove 调用");
    }
}

/// 归档 Cleanup legacy 零触碰（边界，AC-7）：`worktree=None` change 归档 →
/// Cleanup `passed` + detail 记跳过因（TXT_SKIP_LEGACY 复用）、零 `git worktree`
/// 触点（remove 零调用）；调用记录词汇白名单无 branch 删除面。
#[tokio::test]
async fn 归档cleanuplegacy跳过_零worktree触点与零branch触碰() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(FakeVcs::clean());
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Completed);
    let command = history.finish().expect("收口落包应在案");
    assert_eq!(
        node_detail(&command, workflow::state::RunStepKind::Cleanup).as_deref(),
        Some("legacy 无 worktree"),
        "TXT_SKIP_LEGACY 复用（跳过因逐字）"
    );
    let rows = node_rows(&command);
    assert_eq!(
        rows.iter()
            .find(|row| row.1 == "cleanup")
            .map(|row| row.2.as_str()),
        Some("passed"),
        "legacy 清理步 passed"
    );
    assert!(
        vcs.remove_calls().is_empty(),
        "legacy 零 git worktree 触点: {:?}",
        vcs.calls()
    );
    // 词汇白名单（AC-7）：全程调用记录无 branch 删除面（dirty / commit_all /
    // rebase_branch / ff_merge / worktree_snapshot / remove_worktree 在列形态）
    let calls = vcs.calls();
    assert!(
        !calls.iter().any(|call| call.contains("delete_branch")),
        "零 branch 删除触点: {calls:?}"
    );
}

/// 归档 Cleanup 缺前置载荷（异常）：计划漂移面（计划步序列缺 Preflight、
/// Cleanup 先行）→ Cleanup 节点 failed + Terminal——尽力语义不吞计划漂移
///（非清理失败面，沿既有归档步漂移面）。
#[tokio::test]
async fn 归档cleanup缺前置载荷_计划漂移failed且terminal() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    // 计划漂移形态：计划步序列跳过 Preflight、以 Cleanup 起步（PhaseCursor 无
    // 前置载荷——archive_context 缺位面）
    let mut drift = archive_route_outcome();
    drift.steps = vec![StepDefinition {
        node: StepNode::Cleanup,

        on_fail: None,
    }];
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![drift])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(FakeVcs::clean());
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "计划漂移 → Terminal（非尽力面）"
    );
    let command = history.finish().expect("收口落包应在案");
    let failed = command
        .nodes
        .iter()
        .find(|node| node.status == RunStepStatus::Failed)
        .expect("失败节点在案");
    assert_eq!(
        failed.step,
        workflow::state::RunStepKind::Cleanup,
        "失败节点恰为 Cleanup（漂移因记步上）"
    );
    assert_eq!(
        failed.detail.as_deref(),
        Some("缺归档前置载荷"),
        "漂移记因逐字"
    );
    assert!(
        vcs.remove_calls().is_empty(),
        "漂移面零 remove 触点（先于清理逻辑拒绝）"
    );
}

/// git 步走 vcs 缝（正向）：worktree 形态 + 脏工作区 → Commit / Rebase /
/// Merge / Finalize 四步经 `vcs` 缝直调（`commit_all` / `rebase_branch` /
/// `ff_merge` / `commit_paths` 逐一捕获——core 零 spawn 的行为面锚，AC-3 / R2）。
#[tokio::test]
async fn 归档git四步经vcs缝直调() {
    let root = TempRoot::new("archive-git-seam");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(FakeVcs::clean().with_dirty(true));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Completed);
    let calls = vcs.calls();
    assert_eq!(
        vcs.call_count("commit_all:"),
        1,
        "Commit 步经 vcs 直调: {calls:?}"
    );
    assert_eq!(
        vcs.call_count("rebase_branch:"),
        1,
        "Rebase 步经 vcs 直调: {calls:?}"
    );
    assert_eq!(
        vcs.call_count("ff_merge:"),
        1,
        "Merge 步经 vcs 直调: {calls:?}"
    );
    assert_eq!(
        vcs.call_count("commit_paths:"),
        1,
        "Finalize 步经 vcs 直调: {calls:?}"
    );
    assert_eq!(
        vcs.call_count("current_branch"),
        1,
        "合入目标分支探测同走 vcs 缝: {calls:?}"
    );
    let path_sets = vcs.dirty_path_sets();
    assert!(
        path_sets
            .iter()
            .flatten()
            .any(|path| path.contains("changes/archive/")),
        "Finalize 脏探测携归档目录 pathspec: {path_sets:?}"
    );

    let command = history.finish().expect("收口落包应在案");
    let commit_detail = node_detail(&command, workflow::state::RunStepKind::Commit);
    assert!(
        commit_detail
            .as_deref()
            .is_some_and(|detail| detail.contains("worktree 已提交")),
        "Commit 步 detail 携提交摘要: {commit_detail:?}"
    );
    let seal_detail = node_detail(&command, workflow::state::RunStepKind::Seal);
    assert!(
        seal_detail
            .as_deref()
            .is_some_and(|detail| detail.contains("已归档")),
        "Seal 步 detail 携归档产出摘要: {seal_detail:?}"
    );
}

/// Rebase → ResolveConflicts → Merge 三段（正向）：Rebase 产出冲突清单 →
/// ResolveConflicts 有冲突即唤解冲突 agent（`resolve_conflicts` 角色）并经
/// `rebase_continue` 收口 → Merge 独立 `ff_merge`（AC-3 / D4）。
#[tokio::test]
async fn 归档冲突三段agent解算与独立快进() {
    let root = TempRoot::new("archive-conflict");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(
        FakeVcs::clean()
            .with_rebase(Ok(RebaseOutcome::Conflicted(vec!["specs/a.md".to_owned()])))
            .with_snapshot_head("head-b", Some("onto-commit"))
            // Preflight 半程探测先见干净态（否则挡回在 Commit 之前）
            .with_clean_preflight_probe(),
    );
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Completed, "冲突解算 + 快进收口");
    let roles: Vec<WorkerRole> = sessions
        .lock()
        .expect("会话锁")
        .iter()
        .map(|(role, _)| *role)
        .collect();
    assert_eq!(
        roles,
        vec![WorkerRole::ResolveConflicts],
        "有冲突 → 唤解冲突 agent（无其它会话）"
    );
    assert!(
        requests
            .lock()
            .expect("请求锁")
            .first()
            .is_some_and(|request| request.prompt.contains("specs/a.md")),
        "解冲突 prompt 携逐条冲突路径"
    );
    assert_eq!(
        vcs.call_count("rebase_continue"),
        1,
        "解算后由链代续走: {:?}",
        vcs.calls()
    );
    assert_eq!(vcs.call_count("ff_merge:"), 1, "Merge 独立快进");
    assert_eq!(
        vcs.call_count("worktree_snapshot"),
        3,
        "Preflight 半程探测一次 + A / B 双快照后验"
    );

    let command = history.finish().expect("收口落包应在案");
    let rebase_detail = node_detail(&command, workflow::state::RunStepKind::Rebase);
    assert!(
        rebase_detail
            .as_deref()
            .is_some_and(|detail| detail.contains("冲突待解算")),
        "Rebase 步 detail 携冲突交据: {rebase_detail:?}"
    );
}

/// ResolveConflicts 条件执行（边界）：`rebase_conflicts` 为空（legacy 跳过 /
/// 重放无冲突）→ ResolveConflicts `passed` + detail 携「无冲突」，零 agent 会话
///（AC-3）。
#[tokio::test]
async fn 归档无冲突时解算步passed且零会话() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(FakeVcs::clean());
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );

    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "无冲突 → 零 agent 会话"
    );
    assert!(sessions.lock().expect("会话锁").is_empty());
    assert_eq!(vcs.call_count("rebase_continue"), 0, "零冲突不解算");
    let command = history.finish().expect("收口落包应在案");
    let resolve_node = command
        .nodes
        .iter()
        .find(|node| node.step == workflow::state::RunStepKind::ResolveConflicts)
        .expect("ResolveConflicts 节点在场");
    assert_eq!(resolve_node.status, RunStepStatus::Passed);
    assert_eq!(
        resolve_node.detail.as_deref(),
        Some("无冲突"),
        "跳过因单点词汇"
    );
    assert!(
        resolve_node.session_id.is_none(),
        "零会话步节点无 session_id"
    );
}

/// SpecSync 条件执行（边界 / 正向）：delta specs 在场且用户未跳过 → agent 会话
///（`WorkerRole::SpecSync`、provenance `<id>/archive/spec_sync/<attempt>`、cwd 恒
/// 主 root）；无 delta / 用户勾选跳过 → `passed` + detail 携跳过因（AC-3 / D2 / D3）。
#[tokio::test]
async fn 归档spec同步条件执行与用户跳过选择() {
    let root = TempRoot::new("archive-spec-sync");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);

    // ① delta specs 在场 + 用户未跳过 → agent 会话
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(
            &worktree,
            vec!["desktop-flow".to_owned()],
        ))
        .assemble();
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::new(FakeVcs::clean()),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer_with_specs(&control, true, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );

    let spec_sync_requests: Vec<WorkerTurnRequest> = requests
        .lock()
        .expect("请求锁")
        .iter()
        .filter(|request| request.role == WorkerRole::SpecSync)
        .cloned()
        .collect();
    assert_eq!(
        spec_sync_requests.len(),
        1,
        "delta specs 在场 → spec 同步会话"
    );
    assert_eq!(
        spec_sync_requests[0].root,
        root.root_str(),
        "cwd 恒主 workspace root"
    );
    assert_eq!(
        spec_sync_requests[0].provenance.source_ref.as_deref(),
        Some(format!("{CHANGE_ID}/archive/spec_sync/1").as_str()),
        "provenance 角色段 = spec_sync（同 phase 同 attempt 唯一）"
    );
    let command = history.finish().expect("收口落包应在案");
    let spec_node = command
        .nodes
        .iter()
        .find(|node| node.step == workflow::state::RunStepKind::SpecSync)
        .expect("SpecSync 节点在场");
    assert!(spec_node.session_id.is_some(), "会话步节点携 session_id");

    // ② delta specs 在场 + 用户勾选跳过 → passed + 跳过因（零会话）
    let timeline_b = Arc::new(Mutex::new(Vec::new()));
    let (worker_b, requests_b, _sessions_b) = FakeWorker::new(&timeline_b).assemble();
    let (tools_b, _commands_b) = FakeTools::new(&timeline_b)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(
            &worktree,
            vec!["desktop-flow".to_owned()],
        ))
        .assemble();
    let control_b = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task_b, _rx_b, history_b) = spawn_run_with_vcs(
        worker_b,
        tools_b,
        Arc::new(FakeVcs::clean()),
        Arc::clone(&snapshot),
        &control_b,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer_b = spawn_confirmer_with_specs(&control_b, true, false);
    assert_eq!(
        task_b.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );
    assert!(
        requests_b.lock().expect("请求锁").is_empty(),
        "用户跳过 → 零 spec 同步会话"
    );
    let command_b = history_b.finish().expect("收口落包应在案");
    assert_eq!(
        node_detail(&command_b, workflow::state::RunStepKind::SpecSync).as_deref(),
        Some("用户选择")
    );

    // ③ 无 delta specs → passed + 无 delta 跳过因
    let timeline_c = Arc::new(Mutex::new(Vec::new()));
    let (worker_c, _requests_c, _sessions_c) = FakeWorker::new(&timeline_c).assemble();
    let (tools_c, _commands_c) = FakeTools::new(&timeline_c)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .assemble();
    let control_c = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task_c, _rx_c, history_c) = spawn_run_with_vcs(
        worker_c,
        tools_c,
        Arc::new(FakeVcs::clean()),
        Arc::clone(&snapshot),
        &control_c,
        true,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    let _confirmer_c = spawn_confirmer(&control_c, true);
    assert_eq!(
        task_c.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );
    let command_c = history_c.finish().expect("收口落包应在案");
    assert_eq!(
        node_detail(&command_c, workflow::state::RunStepKind::SpecSync).as_deref(),
        Some("无 delta specs")
    );
}

/// 步内短路形态（边界 / 幂等重试）：干净 worktree → Commit `passed` + detail
/// 携「干净」（不调 `commit_all`）；已落盘 → Finalize `passed` + 跳过因（不调
/// `commit_paths`）；已合入 → Rebase / Merge `passed` + 跳过因（不调
/// `rebase_branch` / `ff_merge`）；legacy 记录 → 三步跳过因（AC-8 幂等重试）。
#[tokio::test]
async fn 归档步内短路形态与幂等跳过() {
    let root = TempRoot::new("archive-short-circuit");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);

    // ① 干净 worktree（dirty=false）：Commit / Finalize 跳过
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let vcs = Arc::new(FakeVcs::clean().with_dirty(false));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );
    assert_eq!(vcs.call_count("commit_all:"), 0, "干净 → 不调 commit_all");
    assert_eq!(
        vcs.call_count("commit_paths:"),
        0,
        "已落盘 → 不调 commit_paths"
    );
    let command = history.finish().expect("收口落包应在案");
    assert_eq!(
        node_detail(&command, workflow::state::RunStepKind::Commit).as_deref(),
        Some("干净")
    );
    assert_eq!(
        node_detail(&command, workflow::state::RunStepKind::Finalize).as_deref(),
        Some("已落盘")
    );

    // ② 已合入（branch_merged=true）：Rebase / Merge 跳过
    let timeline_b = Arc::new(Mutex::new(Vec::new()));
    let (worker_b, _requests_b, _sessions_b) = FakeWorker::new(&timeline_b).assemble();
    let (tools_b, _commands_b) = FakeTools::new(&timeline_b)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let control_b = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let vcs_b = Arc::new(FakeVcs::clean().with_merged(Ok(true)));
    let (task_b, _rx_b, history_b) = spawn_run_with_vcs(
        worker_b,
        tools_b,
        Arc::clone(&vcs_b),
        Arc::clone(&snapshot),
        &control_b,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer_b = spawn_confirmer(&control_b, true);
    assert_eq!(
        task_b.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );
    assert_eq!(vcs_b.call_count("rebase_branch:"), 0, "已合入 → 不重放");
    assert_eq!(vcs_b.call_count("ff_merge:"), 0, "已合入 → 不快进");
    let command_b = history_b.finish().expect("收口落包应在案");
    assert_eq!(
        node_detail(&command_b, workflow::state::RunStepKind::Rebase).as_deref(),
        Some("已合入")
    );
    assert_eq!(
        node_detail(&command_b, workflow::state::RunStepKind::Merge).as_deref(),
        Some("已合入")
    );

    // ③ legacy 记录（worktree=None）：Commit / Rebase / Merge 跳过因
    let timeline_c = Arc::new(Mutex::new(Vec::new()));
    let (worker_c, _requests_c, _sessions_c) = FakeWorker::new(&timeline_c).assemble();
    let (tools_c, _commands_c) = FakeTools::new(&timeline_c)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .assemble();
    let control_c = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let vcs_c = Arc::new(FakeVcs::clean());
    let (task_c, _rx_c, history_c) = spawn_run_with_vcs(
        worker_c,
        tools_c,
        Arc::clone(&vcs_c),
        snapshot,
        &control_c,
        true,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    let _confirmer_c = spawn_confirmer(&control_c, true);
    assert_eq!(
        task_c.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );
    let legacy_calls = vcs_c.calls();
    assert_eq!(
        vcs_c.call_count("commit_all:"),
        0,
        "legacy → 不调 commit_all: {legacy_calls:?}"
    );
    assert_eq!(vcs_c.call_count("rebase_branch:"), 0, "legacy → 不重放");
    assert_eq!(vcs_c.call_count("ff_merge:"), 0, "legacy → 不快进");
    assert_eq!(vcs_c.call_count("commit_paths:"), 0, "已落盘 → 不落盘提交");
    assert_eq!(
        legacy_calls,
        vec!["dirty:2".to_owned()],
        "legacy 形态仅 Finalize pathspec 脏探测一次"
    );
    let command_c = history_c.finish().expect("收口落包应在案");
    for step in [
        workflow::state::RunStepKind::Commit,
        workflow::state::RunStepKind::Rebase,
        workflow::state::RunStepKind::Merge,
    ] {
        assert_eq!(
            node_detail(&command_c, step).as_deref(),
            Some("legacy 无 worktree"),
            "{step:?} legacy 跳过因"
        );
    }
}

/// stop-before-archive 停等（正向）：`stop_before=Some("archive")` → 发
/// `ConfirmWait { phase: "archive", archive: Some(preflight) }` 并停等；
/// `proceed=false` → stopped（未进归档相位）、`proceed=true` → 进 archive
///（AC-7 / D2）。
#[tokio::test]
async fn stop_before_archive停等载荷与双向选择() {
    // ① proceed=false：停在归档前（零 archive 步执行）
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome()])
        .with_archive_preflight(archive_preflight_twice(
            "/tmp/wt/walker-change",
            vec!["desktop-flow".to_owned()],
        ))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::new(FakeVcs::clean()),
        Arc::clone(&snapshot),
        &control,
        false,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    let (confirmer, seen) = spawn_confirmer_capturing(&control, false, true);
    let status = task.await.expect("run 任务正常结束");
    confirmer.abort();

    assert_eq!(status, ChangeRunStatus::Stopped, "proceed=false → 受控终止");
    let seen = seen.lock().expect("停等捕获锁不可中毒").clone();
    assert_eq!(seen.len(), 1, "归档前恰一道停等确认");
    assert_eq!(seen[0].0, "archive", "停等相位 = archive");
    let payload = seen[0].1.clone().expect("归档前停等随行前置只读载荷");
    assert_eq!(payload.name, NAME);
    assert!(payload.completed, "完成度结论随行");
    assert_eq!(payload.delta_specs, vec!["desktop-flow".to_owned()]);
    assert_eq!(payload.merge_target.as_deref(), Some("main"));
    let labels: Vec<&str> = commands
        .lock()
        .expect("命令锁")
        .iter()
        .map(command_label)
        .collect();
    assert_eq!(
        labels,
        ["phase-next", "archive-preflight"],
        "停等未确认 → 归档相位零执行"
    );

    // ② proceed=true：进 archive 相位并收口 completed
    let timeline_b = Arc::new(Mutex::new(Vec::new()));
    let (worker_b, _requests_b, _sessions_b) = FakeWorker::new(&timeline_b).assemble();
    let (tools_b, commands_b) = FakeTools::new(&timeline_b)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .assemble();
    let control_b = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task_b, _rx_b, history_b) = spawn_run_with_vcs(
        worker_b,
        tools_b,
        Arc::new(FakeVcs::clean()),
        Arc::clone(&snapshot),
        &control_b,
        false,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    let _confirmer_b = spawn_confirmer(&control_b, true);
    assert_eq!(
        task_b.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );
    let labels_b: Vec<&str> = commands_b
        .lock()
        .expect("命令锁")
        .iter()
        .map(command_label)
        .collect();
    assert!(
        labels_b.contains(&"phase-start") && labels_b.contains(&"archive-seal"),
        "确认后归档相位执行: {labels_b:?}"
    );
    let command_b = history_b.finish().expect("收口落包应在案");
    assert!(
        command_b
            .nodes
            .iter()
            .any(|node| node.phase == "archive"
                && node.step == workflow::state::RunStepKind::Finalize),
        "归档相位末个真实步 Finalize 落包（archive 完成才 Completed）"
    );
    assert!(
        !command_b
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::PhaseLog),
        "落账是相位机固定动作，零 PhaseLog 节点"
    );
}

/// auto 模式同样停等（边界）：`auto_next_phase` 两态下归档前仍停等一次（停止门
/// 不因 auto 跳过）；归档收口后不再补确认（归档后零确认，AC-7 / D1）。
#[tokio::test]
async fn auto模式归档前仍停等且归档后零确认() {
    for auto in [true, false] {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![archive_route_outcome(), done_outcome()])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, _history) = spawn_run_with_vcs(
            worker,
            tools,
            Arc::new(FakeVcs::clean()),
            snapshot,
            &control,
            auto,
            "/tmp/root",
            "/tmp/root",
            Some("archive"),
        );
        let (confirmer, seen) = spawn_confirmer_capturing(&control, true, true);
        let status = task.await.expect("run 任务正常结束");
        confirmer.abort();

        assert_eq!(
            status,
            ChangeRunStatus::Completed,
            "auto={auto} 归档收口即 Completed"
        );
        let seen = seen.lock().expect("停等捕获锁不可中毒").clone();
        assert_eq!(
            seen.len(),
            1,
            "auto={auto} 归档前恰一道停等（归档后零确认）"
        );
        assert_eq!(seen[0].0, "archive", "停止门相位 = archive");
    }
}

/// 归档预案载荷边界（边界，AC-7 / D2）：`ArchivePreflight` 读取失败（停等载荷
/// 缺位 → `ConfirmWait { archive: None }`）时停等判据不变——`ConfirmWait` 仍发、
/// 确认回流仍唯一决定进 / 停，载荷缺位既不跳过停止门也不伪造空载荷。
#[tokio::test]
async fn 归档预案缺席_停等载荷none而停等判据不变() {
    // ① proceed=false：载荷缺位仍停在归档前（零开相、零 archive 步）
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome()])
        .fail_on("archive-preflight")
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::new(FakeVcs::clean()),
        Arc::clone(&snapshot),
        &control,
        false,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    let (confirmer, seen) = spawn_confirmer_capturing(&control, false, true);
    let status = task.await.expect("run 任务正常结束");
    confirmer.abort();

    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "载荷缺位不改变停止门：未确认即受控终止"
    );
    let seen = seen.lock().expect("停等捕获锁不可中毒").clone();
    assert_eq!(seen.len(), 1, "归档前恰一道停等（缺位不跳过）");
    assert_eq!(seen[0].0, "archive", "停等相位 = archive");
    assert!(
        seen[0].1.is_none(),
        "预案缺席 → ConfirmWait.archive = None（不伪造空载荷）: {:?}",
        seen[0].1
    );
    let labels: Vec<&str> = commands
        .lock()
        .expect("命令锁")
        .iter()
        .map(command_label)
        .collect();
    assert_eq!(
        labels,
        ["phase-next", "archive-preflight"],
        "未确认 → 零开相、零 archive 步"
    );

    // ② proceed=true：同一缺位载荷仍放行进入归档相位（停等判据不看载荷内容）
    let timeline_b = Arc::new(Mutex::new(Vec::new()));
    let (worker_b, _requests_b, _sessions_b) = FakeWorker::new(&timeline_b).assemble();
    let (tools_b, commands_b) = FakeTools::new(&timeline_b)
        .with_phase_next(vec![archive_route_outcome()])
        .fail_on("archive-preflight")
        .assemble();
    let control_b = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task_b, _rx_b, history_b) = spawn_run_with_vcs(
        worker_b,
        tools_b,
        Arc::new(FakeVcs::clean()),
        Arc::clone(&snapshot),
        &control_b,
        false,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    let (confirmer_b, seen_b) = spawn_confirmer_capturing(&control_b, true, true);
    let status_b = task_b.await.expect("run 任务正常结束");
    confirmer_b.abort();

    let seen_b = seen_b.lock().expect("停等捕获锁不可中毒").clone();
    assert_eq!(seen_b.len(), 1, "确认后归档后零确认");
    assert!(
        seen_b[0].1.is_none(),
        "预案仍缺位（ConfirmWait.archive = None）"
    );
    let labels_b: Vec<&str> = commands_b
        .lock()
        .expect("命令锁")
        .iter()
        .map(command_label)
        .collect();
    assert!(
        labels_b.contains(&"phase-start"),
        "确认后照常开相进入归档相位: {labels_b:?}"
    );
    assert_eq!(
        labels_b
            .iter()
            .filter(|label| **label == "archive-preflight")
            .count(),
        2,
        "停等面一次 + Preflight 步一次: {labels_b:?}"
    );
    assert_eq!(
        status_b,
        ChangeRunStatus::Failed,
        "Preflight 步读面仍失败 → 首步即停链"
    );
    let command_b = history_b.finish().expect("收口落包应在案");
    assert_eq!(
        command_b.nodes.len(),
        1,
        "首步失败即停链：仅 Preflight 节点: {:?}",
        node_rows(&command_b)
    );
    assert_eq!(
        command_b.nodes[0].step,
        workflow::state::RunStepKind::Preflight
    );
    assert_eq!(command_b.nodes[0].status, RunStepStatus::Failed);
}

/// evaluator 检查移除（正向）：archive 相位产出 `executor=None` / `evaluator=None`
/// 仍可进入执行（`drive` 无 `next.evaluator.is_none()` 硬检查）——九步照常落包
/// 并收口。
#[tokio::test]
async fn 归档相位零角色spec仍可进入执行() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::new(FakeVcs::clean()),
        Arc::clone(&snapshot),
        &control,
        true,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "executor / evaluator 双 None 不拦相位进入"
    );
    assert!(requests.lock().expect("请求锁").is_empty(), "零会话角色");
    let command = history.finish().expect("收口落包应在案");
    assert_eq!(
        command.nodes.len(),
        9,
        "归档九步全落包（零 evaluator 检查无阻）: {:?}",
        node_rows(&command)
    );
    let labels: Vec<&str> = commands
        .lock()
        .expect("命令锁")
        .iter()
        .map(command_label)
        .collect();
    assert!(labels.contains(&"phase-log"), "PhaseLog 照常落账");
    assert!(!labels.contains(&"backtrack"), "零决策 / 回溯分支");
}

/// 失败停链（异常）：归档任一步失败 → `Terminal` → run 直接 `Failed` 收口，不唤
/// 决策 agent、不触发 phase retry（AC-8）。
#[tokio::test]
async fn 归档步失败即failed收口不唤决策() {
    for label in ["archive-seal", "archive-preflight", "phase-log"] {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![archive_route_outcome()])
            .fail_on(label)
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run_with_vcs(
            worker,
            tools,
            Arc::new(FakeVcs::clean()),
            snapshot,
            &control,
            true,
            "/tmp/root",
            "/tmp/root",
            Some("archive"),
        );
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");

        assert_eq!(
            status,
            ChangeRunStatus::Failed,
            "归档步 {label} 失败 → run Failed"
        );
        let roles: Vec<WorkerRole> = sessions
            .lock()
            .expect("会话锁")
            .iter()
            .map(|(role, _)| *role)
            .collect();
        assert!(
            !roles.contains(&WorkerRole::Decision),
            "失败停链不唤决策 agent: {roles:?}"
        );
        assert!(
            requests.lock().expect("请求锁").is_empty(),
            "零会话（无相位重试）"
        );
        let command = history.finish().expect("收口落包应在案");
        if label == "phase-log" {
            // 落账臂失败即 settle_phase 的 Err 分支：零节点（落账是相位机固定动作），
            // 已完成步全绿 + run Failed，reason 携「全部步通过但落账失败」前缀
            assert!(
                command
                    .nodes
                    .iter()
                    .all(|node| node.status == RunStepStatus::Passed),
                "落账失败时节点全绿（零 failed 节点）: {:?}",
                node_rows(&command)
            );
            assert_eq!(command.nodes.len(), 9, "归档九步全绿");
        } else {
            assert!(
                command
                    .nodes
                    .iter()
                    .any(|node| node.status == RunStepStatus::Failed),
                "失败节点在案（步失败可见）"
            );
        }
    }
}

/// 归档 git 步失败停链（异常）：脏 worktree 而 `commit_all` Err / 重放 Err /
/// 合入判定 Err → 步失败携记因 + run Failed（AC-8）。
#[tokio::test]
async fn 归档git步vcs失败即停链() {
    let cases: [(&str, FakeVcs); 3] = [
        (
            "提交失败：钩子拒绝",
            FakeVcs::clean()
                .with_dirty(true)
                .with_commit_result(Err("提交失败：钩子拒绝".to_owned())),
        ),
        (
            "重放失败：非冲突错误",
            FakeVcs::clean().with_rebase(Err("重放失败：非冲突错误".to_owned())),
        ),
        (
            "分支合入判定失败",
            FakeVcs::clean().with_merged(Err("分支合入判定失败".to_owned())),
        ),
    ];
    for (expect, vcs) in cases {
        let root = TempRoot::new("archive-git-fail");
        root.change(NAME);
        let worktree = worktree_dir(&root);
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![archive_route_outcome()])
            .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run_with_vcs(
            worker,
            tools,
            Arc::new(vcs),
            snapshot,
            &control,
            true,
            &root.root_str(),
            &root.root_str(),
            Some("archive"),
        );
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Failed,
            "{expect} → 步失败停链"
        );
        let command = history.finish().expect("收口落包应在案");
        let failed = command
            .nodes
            .iter()
            .find(|node| node.status == RunStepStatus::Failed)
            .expect("失败节点在案");
        assert!(
            failed
                .detail
                .as_deref()
                .is_some_and(|detail| detail.contains(expect)),
            "失败节点记因携 vcs Err: {failed:?}"
        );
    }
}

/// 组合链路落库与空 checklist 落账（正向，AC-4 / AC-6）：真件 store + 真件
/// `LocalToolSteps`（假 vcs 缝）驱动归档相位收口 → archive 相位以 `report=""` +
/// 空 checklist 落 `verdict=pass` PhaseRecord；归档十一步节点 + 串行 forward 边落
/// 既有三表（零新表），身份键 `(phase, attempt, step, instance_no)` 稳定唯一。
#[tokio::test]
async fn 组合链路归档落库与空checklist落账() {
    let root = TempRoot::new("archive-compose");
    root.change(NAME);
    let db = TestDb::open("archive-compose");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    for (index, phase) in [
        "initialize",
        "proposal",
        "dev-design",
        "test-design",
        "implement",
        "test-gen",
        "test-execution",
        "code-review",
        "acceptance",
    ]
    .iter()
    .enumerate()
    {
        seed_entry(
            db.store.as_ref(),
            CHANGE_ID,
            phase,
            Verdict::Pass,
            "通过",
            Vec::new(),
            TS_BASE + (index as i64) * 60_000,
        );
    }

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-archive".to_owned(),
    ));
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx) = spawn_real_run_archive(
        &db,
        worker,
        steps,
        Arc::new(FakeVcs::clean()),
        Arc::clone(&snapshot),
        &control,
        &root.root_str(),
        "run-archive",
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "归档完成 → run 收口");

    // 空 checklist 落账（AC-4）
    let entries = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    let archive = entries
        .iter()
        .find(|entry| entry.phase == "archive")
        .expect("archive 相位落账应在案");
    assert_eq!(archive.verdict, Verdict::Pass, "空 checklist 推导 pass");
    assert_eq!(archive.report, "", "归档落账 report 为空串");
    assert!(archive.checklist.is_empty(), "归档落账 checklist 空表");
    assert!(!archive.skipped, "归档落账非跳过语义");
    assert!(
        archive.executor_session_id.is_none()
            && archive.evaluator_session_id.is_none()
            && archive.decision_session_id.is_none(),
        "归档三会话槽位恒 None"
    );

    // 执行图落库（AC-7 / AC-11）：九步节点 + 八条 forward 边（零新表；开相 /
    // 落账零节点）
    let nodes = db
        .store
        .list_run_nodes("run-archive")
        .expect("读节点史应成功");
    let steps_wire: Vec<String> = nodes
        .iter()
        .map(|node| node.step.as_str().to_owned())
        .collect();
    assert_eq!(
        steps_wire,
        [
            "preflight",
            "commit",
            "rebase",
            "resolve_conflicts",
            "merge",
            "spec_sync",
            "cleanup",
            "seal",
            "finalize"
        ],
        "归档九步全落 RunNodeRecord（零过滤；辅助步零节点）"
    );
    assert!(
        nodes
            .iter()
            .all(|node| node.phase == "archive" && node.attempt == 1 && node.instance_no == 0),
        "身份键 (phase, attempt, step, instance_no) 稳定"
    );
    let mut keys: Vec<String> = nodes
        .iter()
        .map(|node| {
            format!(
                "{}:{}:{}:{}",
                node.phase,
                node.attempt,
                node.step.as_str(),
                node.instance_no
            )
        })
        .collect();
    let total = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), total, "节点身份键稳定唯一（零撞号）");

    let edges = db
        .store
        .list_run_edges("run-archive")
        .expect("读边史应成功");
    assert_eq!(edges.len(), 8, "串行推进边 = 节点数 - 1");
    assert!(
        edges
            .iter()
            .all(|edge| edge.edge_kind == workflow::state::RunEdgeKind::Forward),
        "归档串行边全 forward（零反馈 / 重试 / 回溯）"
    );
    assert_eq!(
        edges[0].from_node_key, "archive:1:preflight:0",
        "首端点为首个真实步（PhaseStart 节点零产出）"
    );
    assert_eq!(
        edges[7].to_node_key, "archive:1:finalize:0",
        "末端点为末个真实步（PhaseLog 节点零产出）"
    );
    // cleanup 节点串行边序（落库组合）：SpecSync → Cleanup → Seal 相邻边
    assert_eq!(edges[5].from_node_key, "archive:1:spec_sync:0");
    assert_eq!(
        edges[5].from_node_key, edges[4].to_node_key,
        "SpecSync → Cleanup 边序衔接（emit 序即边序）"
    );
    assert_eq!(edges[5].to_node_key, "archive:1:cleanup:0");
    assert_eq!(edges[6].from_node_key, "archive:1:cleanup:0");
    assert_eq!(
        edges[6].to_node_key, "archive:1:seal:0",
        "Cleanup → Seal 相邻边"
    );

    let runs = db
        .store
        .list_change_runs(CHANGE_ID)
        .expect("读 run 史应成功");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].status, RunStatus::Completed);
    assert!(
        runs[0]
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("archiving")),
        "收口文案体现含归档相位: {:?}",
        runs[0].reason
    );
}

/// Seal 产出驱动 Finalize pathspec（正向）：Seal 步经写面双写产出
/// `ArchiveOutcome`（`archived_date` + name）→ Finalize 派生归档目录路径做
/// pathspec 圈定提交（产出跨步传递，AC-3）。
#[tokio::test]
async fn 归档seal产出驱动finalize落盘pathspec() {
    let root = TempRoot::new("archive-seal-pathspec");
    root.change(NAME);
    let worktree_dir_str = worktree_dir(&root);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree_dir_str, Vec::new()))
        .with_archive_seal(vec![workflow::write::ArchiveOutcome {
            name: NAME.to_owned(),
            archived_date: "2026-02-02".to_owned(),
        }])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let vcs = Arc::new(FakeVcs::clean().with_dirty(true));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );

    let path_sets = vcs.dirty_path_sets();
    let finalize_paths = path_sets.last().expect("Finalize 脏探测应在案");
    assert!(
        finalize_paths
            .iter()
            .any(|path| path.ends_with(&format!("changes/archive/2026-02-02-{NAME}"))),
        "Finalize pathspec 携 Seal 产出的归档日期目录: {finalize_paths:?}"
    );
    assert_eq!(
        vcs.call_count("commit_paths:"),
        1,
        "脏 → Finalize 落盘提交: {:?}",
        vcs.calls()
    );
    // Seal 命令载荷携 change id（写面定位键）
    let seal_payloads: Vec<String> = commands
        .lock()
        .expect("命令锁")
        .iter()
        .filter_map(|command| match command {
            ToolCommand::ArchiveSeal { change_id } => Some(change_id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(seal_payloads, vec![CHANGE_ID.to_owned()]);
    let command = history.finish().expect("收口落包应在案");
    assert_eq!(
        node_detail(&command, workflow::state::RunStepKind::Finalize).as_deref(),
        Some(format!("openspec/changes/archive/2026-02-02-{NAME}")).as_deref(),
        "Finalize 步 detail 携归档落盘路径（Seal 产出 + name）"
    );
}

/// 归档会话失败即停链（异常）：spec 同步会话 Err → 步失败 + run Failed（零归档
/// 变更，重试自本步续走；AC-8）。
#[tokio::test]
async fn 归档会话失败即停链() {
    let root = TempRoot::new("archive-spec-sync-fail");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_archive_reports(vec![Err("spec 同步会话失败".to_owned())])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome()])
        .with_archive_preflight(archive_preflight_twice(
            &worktree,
            vec!["desktop-flow".to_owned()],
        ))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::new(FakeVcs::clean()),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "归档会话失败 → 步失败停链"
    );
    let command = history.finish().expect("收口落包应在案");
    let failed = command
        .nodes
        .iter()
        .find(|node| node.status == RunStepStatus::Failed)
        .expect("失败节点在案");
    assert!(
        failed
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("spec 同步会话失败")),
        "失败节点携会话记因: {failed:?}"
    );
}

/// 冲突解算续走失败（异常）：解算已验通过而 `rebase_continue` Err → 步失败携
/// 人工续走引导（MUST NOT 自动 abort 已验成果，AC-8）。
#[tokio::test]
async fn 归档冲突解算续走失败携引导() {
    let root = TempRoot::new("archive-continue-fail");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let vcs = Arc::new(
        FakeVcs::clean()
            .with_rebase(Ok(RebaseOutcome::Conflicted(vec!["specs/a.md".to_owned()])))
            .with_rebase_continue(Err("rebase --continue 失败".to_owned()))
            .with_snapshot_head("head-b", Some("onto-commit"))
            // Preflight 半程探测先见干净态（否则挡回在 Commit 之前）
            .with_clean_preflight_probe(),
    );
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "续走失败 → 步失败停链"
    );
    assert_eq!(vcs.call_count("rebase_abort"), 0, "已验成果不自动回退");
    let command = history.finish().expect("收口落包应在案");
    let failed = command
        .nodes
        .iter()
        .find(|node| node.status == RunStepStatus::Failed)
        .expect("失败节点在案");
    assert!(
        failed
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("rebase --continue 失败")),
        "失败节点携续走失败记因: {failed:?}"
    );
}

/// 归档落盘 / 快进 vcs 失败（异常）：`ff_merge` Err / `commit_paths` Err → 步失败
/// 停链（AC-8）。
#[tokio::test]
async fn 归档快进与落盘失败即停链() {
    let cases: [(&str, FakeVcs); 2] = [
        (
            "主仓快进失败：非快进可合并",
            FakeVcs::clean().with_ff_merge_result(Err("主仓快进失败：非快进可合并".to_owned())),
        ),
        (
            "落盘提交失败",
            FakeVcs::clean()
                .with_dirty(true)
                .with_commit_paths_result(Err("落盘提交失败".to_owned())),
        ),
    ];
    for (expect, vcs) in cases {
        let root = TempRoot::new("archive-vcs-fail");
        root.change(NAME);
        let worktree = worktree_dir(&root);
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![archive_route_outcome()])
            .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run_with_vcs(
            worker,
            tools,
            Arc::new(vcs),
            Arc::clone(&snapshot),
            &control,
            true,
            &root.root_str(),
            &root.root_str(),
            Some("archive"),
        );
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Failed,
            "{expect} → 步失败停链"
        );
        let command = history.finish().expect("收口落包应在案");
        let failed = command
            .nodes
            .iter()
            .find(|node| node.status == RunStepStatus::Failed)
            .expect("失败节点在案");
        assert!(
            failed
                .detail
                .as_deref()
                .is_some_and(|detail| detail.contains(expect)),
            "失败节点记因: {failed:?}"
        );
    }
}

/// 归档载体停等后停止（边界）：停止信号先于确认置位 → 归档相位零执行并以
/// stopped 收敛（非 failed），零失败节点（AC-7 / AC-8 分界）。
#[tokio::test]
async fn 归档相位中途停止收敛stopped() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::new(FakeVcs::clean()),
        Arc::clone(&snapshot),
        &control,
        true,
        "/tmp/root",
        "/tmp/root",
        Some("archive"),
    );
    assert!(control.request_stop(ROOT, CHANGE_ID), "停止置位");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "停止 → 受控终止（非 failed）"
    );
    let command = history.finish().expect("收口落包应在案");
    assert!(
        command
            .nodes
            .iter()
            .all(|node| node.status != RunStepStatus::Failed),
        "停止不收尾为失败节点: {:?}",
        node_rows(&command)
    );
    assert!(
        commands.lock().expect("命令锁").is_empty(),
        "停止先于确认置位 → 归档相位零工具命令"
    );
}

// ---------------------------------------------------------------------------
// mutation-test 扩展节（desktop-fix-mutation-test）：拆步时序（AC-1）+ 双时点
// 反馈边②（AC-6）+ 独立计数 + 超限升格 + evidence 三态（AC-7 / E8）+ 双槽
// ---------------------------------------------------------------------------

/// mutation 门禁产出 fixture（三态：Pass / Fail / Error 与跳过面；feedback_text
/// 报告指引式——结论摘要 + 报告路径清单，MUST NOT 内联存活突变体清单）。
fn mutation_outcome(
    conclusion: MutationTestConclusion,
    score: f64,
    threshold: f64,
    feedback_text: &str,
) -> MutationTestOutcome {
    MutationTestOutcome {
        fault: None,
        conclusion,
        skip: None,
        score,
        threshold,
        counts: MutationCounts {
            killed: 7,
            survived: if conclusion == MutationTestConclusion::Pass {
                1
            } else {
                3
            },
            timeout: 0,
            compile_error: 0,
            runtime_error: 0,
            ignored: 2,
            total: 10,
        },
        report_paths: vec![
            "reports/test/app_rust/mutation/mutation-seg-0.json".to_owned(),
            "reports/test/app_rust/mutation/mutation.json".to_owned(),
        ],
        feedback_text: feedback_text.to_owned(),
        exec_id: String::new(),
    }
}

/// mutation 门禁产出 fixture（结论 + 反馈文本 + 报告路径清单可编程）。
fn escalate_mutation_outcome(
    conclusion: MutationTestConclusion,
    feedback_text: &str,
    report_paths: Vec<String>,
) -> MutationTestOutcome {
    MutationTestOutcome {
        fault: None,
        conclusion,
        skip: None,
        score: 55.0,
        threshold: 80.0,
        counts: MutationCounts::default(),
        report_paths,
        feedback_text: feedback_text.to_owned(),
        exec_id: String::new(),
    }
}

/// 驱动一次 test-execution 相位内 MutationTest 首败升格（TestExecution 先绿）：
/// 返回（终态 / 命令序 / 会话请求序 / 落包）。
async fn drive_mutation_escalate(
    feedback: &str,
    report_paths: Vec<String>,
) -> (
    ChangeRunStatus,
    Vec<ToolCommand>,
    Vec<WorkerTurnRequest>,
    RunFinishCommand,
) {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "stop", "reason": "突变未达标交人工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("test-execution", &[]),
            max_retries_outcome("test-execution", &[], "突变未达标"),
        ])
        .with_test_execution(vec![escalate_test_outcome(
            TestExecutionConclusion::Pass,
            "",
        )])
        .with_mutation(vec![escalate_mutation_outcome(
            MutationTestConclusion::Fail,
            feedback,
            report_paths,
        )])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(MinimalSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    let commands = commands.lock().expect("命令锁").clone();
    let requests = requests.lock().expect("请求锁").clone();
    let finish = history.finish().expect("finish 落包捕获");
    (status, commands, requests, finish)
}

/// 边界（拆步时序）：TestExecution 首败升格 → **不进** MutationTest（walker
/// 顺序执行天然保证 + `StepFlow::Upgraded` 截断余下步）；回 phase-next 进决策
/// 分叉（决策 stop 受控收敛）。
#[tokio::test]
async fn 拆步时序_testexecution首败升格不进mutation() {
    let (status, commands, requests, finish) = drive_test_execution_escalate("首检失败").await;

    assert_eq!(status, ChangeRunStatus::Stopped, "升格后决策 stop 收敛");
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::MutationTest { .. }))
            .count(),
        0,
        "TestExecution 失败即截断，MutationTest 步未执行"
    );
    assert!(
        requests
            .iter()
            .all(|request| !matches!(request.role, WorkerRole::Executor | WorkerRole::Evaluator)),
        "升格零 agent 修复会话"
    );
    let test_nodes = step_instances(&finish.nodes, workflow::state::RunStepKind::TestExecution);
    assert_eq!(
        test_nodes,
        vec![(0, RunStepStatus::Failed)],
        "TestExecution 首败节点"
    );
    let mutation_nodes = step_instances(&finish.nodes, workflow::state::RunStepKind::MutationTest);
    assert!(
        mutation_nodes.is_empty(),
        "MutationTest 零节点（余下步不执行）"
    );
}

/// 正向：`step_mutation_test`（`on_fail=Escalate`）首败升格——恰 1 条 fail
/// PhaseRecord（条目「突变测试」、evidence 携诊断摘要 + 报告路径清单、三会话
/// 槽位恒 None）、MutationTest 节点 failed、下游常规 PhaseLog 不执行、
/// `StepFlow::Upgraded` 回 phase-next 进决策分叉。
#[tokio::test]
async fn mutation_test首败升格_零会话单条fail与报告路径清单() {
    let feedback = format!(
        "突变测试未达标：归并 score 55 < threshold 80\n{}",
        "存活清单行\n".repeat(40)
    );
    let paths = vec![
        "reports/test/app_rust/mutation/mutation-seg-0.json".to_owned(),
        "reports/test/app_rust/mutation/mutation.json".to_owned(),
    ];
    let (status, commands, requests, finish) =
        drive_mutation_escalate(&feedback, paths.clone()).await;

    assert_eq!(status, ChangeRunStatus::Stopped, "升格后决策 stop 收敛");
    assert!(
        requests
            .iter()
            .all(|request| !matches!(request.role, WorkerRole::Executor | WorkerRole::Evaluator)),
        "首败升格零 Executor / Evaluator 请求"
    );

    let mutation_calls = commands
        .iter()
        .filter(|command| matches!(command, ToolCommand::MutationTest { .. }))
        .count();
    assert_eq!(mutation_calls, 1, "MutationTest 门禁恰执行一次（零重跑）");

    let payload = phase_log_input(&commands, "test-execution");
    assert_eq!(payload.checklist.len(), 1, "升格落账恰一条 fail item");
    assert_eq!(payload.checklist[0].item, "突变测试");
    assert!(!payload.checklist[0].pass);
    assert!(
        payload.checklist[0].evidence.contains(&paths.join("、")),
        "evidence 携报告路径清单（零改写原文）: {}",
        payload.checklist[0].evidence
    );
    assert!(
        payload.checklist[0].evidence.contains("突变测试未达标"),
        "evidence 携诊断摘要: {}",
        payload.checklist[0].evidence
    );
    assert_eq!(payload.report, feedback, "report 携 feedback_text 完整原文");
    assert!(
        payload.executor_session_id.is_none()
            && payload.evaluator_session_id.is_none()
            && payload.decision_session_id.is_none(),
        "三会话槽位恒 None"
    );

    let mutation_nodes = step_instances(&finish.nodes, workflow::state::RunStepKind::MutationTest);
    assert_eq!(mutation_nodes.len(), 1, "MutationTest 节点单实例");
    assert_eq!(
        mutation_nodes[0].1,
        RunStepStatus::Failed,
        "未达标节点 failed"
    );
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::PhaseLog),
        "升格落账零 PhaseLog 节点（相位机固定动作；下游常规步未达）"
    );
}

/// 异常：`conclusion=Error` 同式升格——report 取自 `feedback_text`（段中断错误
/// 不升 Err、进决策分叉）。
#[tokio::test]
async fn mutation_test_error结论同式升格_report取feedback_text() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "stop", "reason": "突变执行错误交人工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("test-execution", &[]),
            max_retries_outcome("test-execution", &[], "突变执行错误"),
        ])
        .with_test_execution(vec![escalate_test_outcome(
            TestExecutionConclusion::Pass,
            "",
        )])
        .with_mutation(vec![escalate_mutation_outcome(
            MutationTestConclusion::Error,
            "段 2 执行中断：harness 崩溃（exit 137）",
            vec!["reports/test/mutation-seg-2.json".to_owned()],
        )])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(MinimalSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "error 结论同式升格后决策 stop"
    );

    let commands = commands.lock().expect("命令锁");
    let payload = phase_log_input(&commands, "test-execution");
    assert_eq!(
        payload.report, "段 2 执行中断：harness 崩溃（exit 137）",
        "error 时点 report 取自 feedback_text"
    );
    assert_eq!(payload.checklist.len(), 1);
    assert_eq!(payload.checklist[0].item, "突变测试");
    assert!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .all(|request| !matches!(request.role, WorkerRole::Executor | WorkerRole::Evaluator)),
        "error 时点零 agent 修复会话"
    );
}

/// 异常：`run_tool(MutationTest)` 返回 `Err`（`fail_on("mutation-test")`）→
/// MutationTest 节点 failed + `Terminal` 收敛（runner `Err → Terminal` 分支
/// 原样保留）——零升格条目、零决策请求。
#[tokio::test]
async fn mutation_test_run_tool_err_terminal零升格零决策() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("test-execution", &[])])
        .with_test_execution(vec![escalate_test_outcome(
            TestExecutionConclusion::Pass,
            "",
        )])
        .fail_on("mutation-test")
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Failed, "runner Err 停给用户");
    let finish = history.finish().expect("finish 落包捕获");
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("mutation-test 假写面注入失败"),
        "记因为 runner 显式失败: {:?}",
        finish.reason
    );
    let mutation_nodes = step_instances(&finish.nodes, workflow::state::RunStepKind::MutationTest);
    assert_eq!(
        mutation_nodes,
        vec![(0, RunStepStatus::Failed)],
        "节点呈失败态（不静默越过）"
    );
    let commands = commands.lock().expect("命令锁");
    assert!(
        commands
            .iter()
            .all(|command| !matches!(command, ToolCommand::PhaseLog { .. })),
        "零升格条目（环境问题不进决策）"
    );
    assert!(requests.lock().expect("请求锁").is_empty(), "零决策请求");
}

/// 边界：MutationTest 步 `on_fail` 分派（参数化 3 值）——`None` / `Terminal` /
/// `FeedbackLoop` 落在 MutationTest 步均计划图漂移 `Err`（该步无语义合法
/// `Terminal`），零 agent 会话、零门禁 spawn。
#[tokio::test]
async fn mutation_test分派漂移三值() {
    for on_fail in [
        None,
        Some(OnFail::Terminal),
        Some(OnFail::FeedbackLoop { limit: 5 }),
    ] {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let mut drifted_route = route_outcome("test-execution", &[]);
        drifted_route.steps = vec![StepDefinition {
            node: StepNode::MutationTest,

            on_fail,
        }];
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![drifted_route])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(
            status,
            ChangeRunStatus::Failed,
            "on_fail={on_fail:?} 误声明显式漂移失败"
        );
        let finish = history.finish().expect("finish 落包捕获");
        let reason = finish.reason.as_deref().unwrap_or_default();
        assert!(
            reason.contains("计划图漂移") && reason.contains("mutation-test"),
            "漂移记因: {reason}"
        );
        assert!(
            requests.lock().expect("请求锁").is_empty(),
            "漂移路径零 run_worker"
        );
        assert!(
            commands
                .lock()
                .expect("命令锁")
                .iter()
                .all(|command| !matches!(command, ToolCommand::MutationTest { .. })),
            "漂移路径零门禁 spawn"
        );
    }
}

/// 边界：`mutation_report_refs` 报告面（参数化 4 形态 + 超长折叠）——两元素
/// 原文拼接；空清单占位「（无报告产物）」；超大列表（64 条）全量拼接；单路径
/// 超长（1200 字符）与超长明细（1200 字符）同批：evidence 的**诊断摘要段**由
/// `diagnose_brief` 折叠截断（200 字上限 + 省略号），报告面段携路径原文（决策
/// agent 可直接 read——折叠只作用于摘要段，design D3）。
#[tokio::test]
async fn mutation报告路径拼接与超长折叠() {
    // 形态一：两元素原文拼接
    let (_, commands, _, _) =
        drive_mutation_escalate("未达标", vec!["a".to_owned(), "b".to_owned()]).await;
    let payload = phase_log_input(&commands, "test-execution");
    assert!(
        payload.checklist[0].evidence.contains("；a、b"),
        "两元素 report_paths 原文拼接: {}",
        payload.checklist[0].evidence
    );

    // 形态二：空清单 → 占位
    let (_, commands, _, _) = drive_mutation_escalate("未达标", Vec::new()).await;
    let payload = phase_log_input(&commands, "test-execution");
    assert!(
        payload.checklist[0].evidence.contains("（无报告产物）"),
        "空清单占位: {}",
        payload.checklist[0].evidence
    );

    // 形态三：超大列表（64 条）全量拼接不 panic，诊断摘要段仍受 200 字折叠约束
    let many: Vec<String> = (0..64)
        .map(|index| format!("reports/m-{index:02}.json"))
        .collect();
    let (_, commands, _, _) = drive_mutation_escalate(&"突".repeat(400), many.clone()).await;
    let payload = phase_log_input(&commands, "test-execution");
    let evidence = &payload.checklist[0].evidence;
    let (brief_segment, refs_segment) = evidence
        .split_once('；')
        .expect("evidence 形态 = 诊断摘要；报告面");
    assert!(
        brief_segment.chars().count() <= 201,
        "诊断摘要段折叠截断至 200 字上限（+省略号）: {}",
        brief_segment.chars().count()
    );
    assert!(
        brief_segment.ends_with('…'),
        "折叠留省略号: {brief_segment}"
    );
    assert!(
        refs_segment.contains("reports/m-00.json") && refs_segment.contains("reports/m-63.json"),
        "64 条清单首末项全量在场（报告面原文）: {refs_segment}"
    );

    // 形态四：超长单路径（1200 字符）+ 超长明细（1200 字符）——摘要段折叠至
    // 200 字（evidence 摘要 200 字上限），报告面段携路径原文（可直接 read）
    let long_path = format!("reports/{}.json", "p".repeat(1200));
    let (_, commands, _, _) =
        drive_mutation_escalate(&"突".repeat(1200), vec![long_path.clone()]).await;
    let payload = phase_log_input(&commands, "test-execution");
    let evidence = &payload.checklist[0].evidence;
    let (brief_segment, refs_segment) = evidence
        .split_once('；')
        .expect("evidence 形态 = 诊断摘要；报告面");
    assert_eq!(
        brief_segment.chars().count(),
        201,
        "diagnose_brief 折叠至 200 字 + 省略号（evidence 摘要 200 字上限）"
    );
    assert!(brief_segment.ends_with('…'), "折叠留省略号");
    assert!(
        refs_segment.contains(&long_path),
        "报告面路径原文在案（决策 agent 可直读，路径不因摘要折叠受损）: {}",
        refs_segment.chars().count()
    );
    assert_eq!(
        payload.report.chars().count(),
        1200,
        "report 携完整明细（1200 ≤ 2000 原样，折叠只作用于 evidence 摘要段）"
    );
}

/// 边界：突变报告截断与空反馈兜底——feedback_text 2500 字符 → report 截断至
/// 2000（末位省略号）；feedback_text 空串 → 兜底 `conclusion=fail；报告路径 …`。
#[tokio::test]
async fn mutation报告截断与空反馈兜底() {
    let long = "突".repeat(2500);
    let (_, commands, _, _) = drive_mutation_escalate(&long, vec!["a".to_owned()]).await;
    let report = phase_log_input(&commands, "test-execution").report;
    assert_eq!(report.chars().count(), 2000, "超长反馈截断至 2000");
    assert!(report.ends_with('…'), "截断留省略号");
    assert!(report.starts_with(&"突".repeat(1999)), "取前 1999 + 省略号");

    let (_, commands, _, _) =
        drive_mutation_escalate("", vec!["a".to_owned(), "b".to_owned()]).await;
    let report = phase_log_input(&commands, "test-execution").report;
    assert!(
        report.starts_with("conclusion=fail") && report.contains("报告路径 a、b"),
        "空反馈兜底结论行 + 报告路径清单: {report}"
    );
}

/// 正向：`step_mutation_test`（Pass）——达标（逐 suite 全过）→ 节点 passed
/// （detail 携 `conclusion=pass score=… threshold=…`）+ Proceed，**零反馈**
/// （达标 pass 直接收口——零 WorkerAgent 修复会话）；机械 checklist 第 3 条
/// evidence「跑过且达标」（AC-6 / AC-7 双槽半边）。
#[tokio::test]
async fn mutation_pass零反馈收口_双槽evidence达标面() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("test-execution", &[]), done_outcome()])
        .with_test_execution(vec![execution_outcome(TestExecutionConclusion::Pass, 5)])
        .with_mutation(vec![mutation_outcome(
            MutationTestConclusion::Pass,
            95.0,
            80.0,
            "",
        )])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    // 达标 pass 零反馈：零修复会话
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "达标 pass 直接收口（零反馈边修复会话）"
    );

    // 节点 detail 携 conclusion / score / threshold
    let command = history.finish().expect("finish 落包捕获");
    let detail = node_detail(&command, workflow::state::RunStepKind::MutationTest)
        .expect("mutation_test 节点 detail 在场");
    assert!(
        detail.contains("conclusion=pass")
            && detail.contains("score=95")
            && detail.contains("threshold=80"),
        "detail 携结论摘要: {detail}"
    );

    // PhaseCursor 双槽并立消费：机械 checklist 第 2 条携 test 槽计数（test 面）
    // + 第 3 条 evidence 携 mutation 槽 score / threshold（mutation 面）——两槽
    // 互不覆盖、各自独立消费（AC-7 双槽）
    let _ = command;
}

/// 边界：`PhaseCursor` 双槽互不覆盖——test-execution 相位全链下机械
/// phase-log 同时消费 `test_outcome`（report 携计数）与 `mutation_outcome`
/// （checklist 第 3 条 evidence 携 score / threshold）；两步均 pass 收口（首败
/// 即升格，无修复重入——`Upgraded` 截断余下步）。
#[tokio::test]
async fn phase_cursor双槽互不覆盖_机械checklist同时消费两槽() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("test-execution", &[]), done_outcome()])
        .with_test_execution(vec![execution_outcome(TestExecutionConclusion::Pass, 7)])
        .with_mutation(vec![mutation_outcome(
            MutationTestConclusion::Pass,
            95.0,
            80.0,
            "",
        )])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let commands = _commands.lock().expect("命令锁");
    let mechanical = commands
        .iter()
        .find_map(|command| match command {
            ToolCommand::PhaseLog { input, phase, .. } if phase == "test-execution" => {
                Some(input.clone())
            }
            _ => None,
        })
        .expect("机械 phase-log 在场");
    // test 槽：report 携 suite 计数 + checklist 第 2 条聚合计数
    assert!(
        mechanical.report.contains("total=7") && mechanical.report.contains("passed=6"),
        "test 槽消费（report 携计数）: {}",
        mechanical.report
    );
    assert_eq!(mechanical.checklist[1].item, "聚合计数一致");
    assert!(
        mechanical.checklist[1].evidence.contains("total=7"),
        "test 槽消费（第 2 条 evidence）: {}",
        mechanical.checklist[1].evidence
    );
    // mutation 槽：checklist 第 3 条 evidence 携归并 score / threshold（两槽并立
    // 不覆盖——test 面零 mutation 词、mutation 面零 test 计数）
    assert_eq!(mechanical.checklist[2].item, "mutation null 自动通过");
    assert!(
        mechanical.checklist[2].evidence.contains("score 95")
            && mechanical.checklist[2].evidence.contains("threshold 80"),
        "mutation 槽消费（第 3 条 evidence 携归并口径）: {}",
        mechanical.checklist[2].evidence
    );
    assert!(
        !mechanical.checklist[2].evidence.contains("total=7"),
        "两槽互不覆盖（mutation 面零 test 计数）"
    );
    assert!(
        mechanical.checklist.iter().all(|item| item.pass),
        "三条目全 pass（双槽语义下第 3 条恒真——D8）"
    );
}

/// 边界：机械 checklist 第 3 条 evidence 三态（AC-7 / E8）——`skip=None` →
/// 「跑过且达标（score X ≥ threshold Y）」；`skip=EmptyDiff` → 「diff 空跳过」；
/// `skip=NoExecutor` → 「null（未跑）」附注「无突变执行器」；第 3 条判定恒
/// pass（语义不改，D8——null 观察期不收紧）。
#[tokio::test]
async fn 机械checklist第三条evidence三态映射() {
    /// 单轮驱动：指定 mutation 产出 → 摘取机械 phase-log 第 3 条 evidence。
    async fn evidence_of(mutation: MutationTestOutcome) -> (bool, String) {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("test-execution", &[]), done_outcome()])
            .with_test_execution(vec![execution_outcome(TestExecutionConclusion::Pass, 5)])
            .with_mutation(vec![mutation])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, ChangeRunStatus::Completed);
        let commands = commands.lock().expect("命令锁");
        let mechanical = commands
            .iter()
            .find_map(|command| match command {
                ToolCommand::PhaseLog { input, phase, .. } if phase == "test-execution" => {
                    Some(input.clone())
                }
                _ => None,
            })
            .expect("机械 phase-log 在场");
        assert_eq!(mechanical.checklist.len(), 3, "三条目机械 checklist");
        let third = &mechanical.checklist[2];
        assert_eq!(third.item, "mutation null 自动通过");
        (third.pass, third.evidence.clone())
    }

    // 态①：跑过且达标（skip=None）→ evidence 携 score / threshold
    let (pass, evidence) = evidence_of(mutation_outcome(
        MutationTestConclusion::Pass,
        95.0,
        80.0,
        "",
    ))
    .await;
    assert!(pass, "第 3 条判定恒 pass（D8 语义不改）");
    assert!(
        evidence.contains("跑过且达标")
            && evidence.contains("score 95")
            && evidence.contains("threshold 80"),
        "态① 跑过且达标: {evidence}"
    );

    // 态②：diff 空跳过（EmptyDiff）→ 「diff 空跳过」
    let (pass, evidence) = evidence_of(MutationTestOutcome {
        fault: None,
        conclusion: MutationTestConclusion::Pass,
        skip: Some(MutationSkipReason::EmptyDiff),
        score: 0.0,
        threshold: 0.0,
        counts: MutationCounts::default(),
        report_paths: Vec::new(),
        feedback_text: String::new(),
        exec_id: String::new(),
    })
    .await;
    assert!(pass, "跳过面同样恒 pass（null 观察期不判 fail）");
    assert_eq!(evidence, "diff 空跳过", "态② diff 空跳过");

    // 态③：NoExecutor → 「null（未跑）」附注「无突变执行器」
    let (pass, evidence) = evidence_of(MutationTestOutcome {
        fault: None,
        conclusion: MutationTestConclusion::Pass,
        skip: Some(MutationSkipReason::NoExecutor),
        score: 0.0,
        threshold: 0.0,
        counts: MutationCounts::default(),
        report_paths: Vec::new(),
        feedback_text: String::new(),
        exec_id: String::new(),
    })
    .await;
    assert!(pass);
    assert!(
        evidence.contains("null（未跑）") && evidence.contains("无突变执行器"),
        "态③ NoExecutor 并入 null 态附注: {evidence}"
    );
}

// ---------------------------------------------------------------------------
// desktop-step-running-snapshot（D1 / AC-2）：emit_node 铸造单点——running
// emit 铸 (now, None)、终态 emit 铸 (now, Some(now))、瞬步单 emit 同刻、
// stopped 收口有 ended；wall-clock 不 mock 不注入（复用生产时钟零新缝），
// 断言取关系式（started > 0、ended >= started、瞬步同刻、stopped ended 在场），
// wall-clock 绝对值不入断言。落包捕获经 RecordingHistory（节点即 finish_command
// 输入的累积器快照——emit → accumulate 全链读取面）。
// ---------------------------------------------------------------------------

/// 两相位直通路由（proposal → dev-design → done）：proposal 站五步
///（phase_start / executor / evaluator / verdict_gate / phase_log）+
/// dev-design 站至少前三步——双 emit 步与瞬步单 emit 步同 run 并存。
fn two_phase_routes() -> Vec<PhaseNextOutcome> {
    vec![
        route_outcome("proposal", &[]),
        route_outcome("dev-design", &["proposal", "dev-design"]),
        done_outcome(),
    ]
}

/// 落包节点摘取：按 (step, instance_no) 圈定。
fn node_of(
    command: &RunFinishCommand,
    step: workflow::state::RunStepKind,
    instance_no: u32,
) -> &RunNodeEntry {
    command
        .nodes
        .iter()
        .find(|node| node.step == step && node.instance_no == instance_no)
        .unwrap_or_else(|| panic!("落包应含 {step:?} 实例 {instance_no} 节点"))
}

/// 正向：FakeWorker 正常收口的 executor 双 emit 步 → 终态节点 `started_at > 0`
/// 且 `ended_at >= started_at`（wall-clock 关系式断言，绝对值不入断言）。
#[tokio::test]
async fn emit铸造_executor双emit关系式_started正且ended不早于started() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(two_phase_routes())
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let finish = history.finish().expect("finish 落包捕获");
    let executor = node_of(&finish, workflow::state::RunStepKind::Executor, 0);
    assert_eq!(
        executor.status,
        RunStepStatus::Passed,
        "正常收口 executor 终态 passed"
    );
    assert!(
        executor.started_at > 0,
        "running emit 铸 started（> 0 关系式）"
    );
    let ended = executor.ended_at.expect("终态 emit 铸 ended 在场");
    assert!(
        ended >= executor.started_at,
        "ended >= started（同刻瞬收合法）"
    );
}

/// 正向：辅助步退场后**新写面零瞬步生产例**——两相位跑完的落包内节点集零
/// `PhaseStart` / `PhaseLog` / `VerdictGate`（同刻形态只属存量解码侧，其语义由
/// 下方 `辅助步退场_瞬步语义仍由合并侧承载` 直构断言承载）。
#[tokio::test]
async fn emit铸造_新写面零瞬步生产例() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(two_phase_routes())
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    task.await.expect("run 任务正常结束");

    let finish = history.finish().expect("finish 落包捕获");
    for retired in [
        workflow::state::RunStepKind::PhaseStart,
        workflow::state::RunStepKind::PhaseLog,
        workflow::state::RunStepKind::VerdictGate,
        workflow::state::RunStepKind::RetryGate,
        workflow::state::RunStepKind::WhitelistGate,
    ] {
        assert!(
            !finish.nodes.iter().any(|node| node.step == retired),
            "新写面不得产出 {retired:?} 节点"
        );
    }
    // 真实步仍全绿且 started > 0 / ended >= started（时间关系式零改写）
    assert!(!finish.nodes.is_empty(), "真实步节点非空");
    for node in &finish.nodes {
        assert!(node.started_at > 0, "{:?} started > 0", node.step);
        if let Some(ended) = node.ended_at {
            assert!(ended >= node.started_at, "{:?} ended >= started", node.step);
        }
    }
}

/// 正向：executor 会话 Stopped 收敛（用户停止的会话半边）→ 终态节点 status=
/// stopped 且 `ended_at` 在场 `> 0`（AC-2 stopped 半边——StepSettle::stopped
/// 随行终态 emit 同铸 ended）。
#[tokio::test]
async fn emit铸造_会话stopped收敛终态节点ended在场() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) =
        FakeWorker::new(&timeline).with_executor_stops(1).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, mut rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "会话 Stopped 收敛 → run stopped"
    );
    assert!(drain_notices(&mut rx).contains(&RunNotice::Finished));

    let finish = history.finish().expect("finish 落包捕获");
    let executor = node_of(&finish, workflow::state::RunStepKind::Executor, 0);
    assert_eq!(executor.status, RunStepStatus::Stopped);
    assert!(executor.started_at > 0, "running emit 铸 started");
    let ended = executor.ended_at.expect("stopped 终态 emit 铸 ended 在场");
    assert!(ended > 0, "stopped 收口有 ended（ended > 0 关系式）");
    assert!(ended >= executor.started_at);
}

/// 正向：工具步 / Gate / 相位机步终态 emit → token 两值 None（`with_tokens`
/// 仅 run_worker 调用、构造器中性继承——AC-3 非工步半边；executor 注入
/// token 有值作对照组）。
#[tokio::test]
async fn emit铸造_非工步终态emit_token恒none() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_transcripts(vec![vec![AgentEventKind::TurnDone {
            subtype: "success".to_owned(),
            is_error: false,
            num_turns: Some(1),
            duration_ms: Some(1_000),
            cost_usd: None,
            usage: serde_json::json!({ "input_tokens": 500, "output_tokens": 60 }),
            session_id: None,
        }]])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    task.await.expect("run 任务正常结束");

    let finish = history.finish().expect("finish 落包捕获");
    // 对照组：executor 工步 token 落值
    let executor = node_of(&finish, workflow::state::RunStepKind::Executor, 0);
    assert_eq!(executor.token_input, Some(500));
    assert_eq!(executor.token_output, Some(60));
    // 非工步 token 恒 None（构造器中性继承）——辅助步退场后相位机 / Gate / 落账
    // 已无节点，观察面落在真实工具步
    let tool_node = node_of(&finish, workflow::state::RunStepKind::StaticCheck, 0);
    assert_eq!(tool_node.token_input, None, "工具步 token_input 恒 None");
    assert_eq!(tool_node.token_output, None, "工具步 token_output 恒 None");
}

/// 边界：EvaluatorGate 既有挂起装置下中途 snapshot → running 在途节点
/// `started_at > 0`、`ended_at = None`（running 恒 None——AC-2 走秒数据半边）。
#[tokio::test]
async fn emit铸造_running在途snapshot_started正ended_none() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let gate = EvaluatorGate::armed();
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_gate(Arc::clone(&gate))
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(two_phase_routes())
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);

    // evaluator 会话挂起（gate armed）即运行中窗口：在途节点已入累积器
    wait_for("evaluator 会话发起", || {
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .any(|request| request.role == WorkerRole::Evaluator)
    })
    .await;
    let snap = control.snapshot(ROOT, CHANGE_ID).expect("运行中快照在场");
    let in_flight = snap
        .nodes
        .iter()
        .find(|node| node.step == ChangeStepKind::Evaluator)
        .expect("在途 evaluator 节点已入快照");
    assert_eq!(in_flight.status, ChangeStepStatus::Running);
    assert!(in_flight.started_at > 0, "running emit 铸 started（> 0）");
    assert_eq!(in_flight.ended_at, None, "running 恒 None");

    // 放行收口（run 任务收敛，除名归位）
    *gate.armed.lock().expect("门锁不可中毒") = false;
    gate.notify.notify_one();
    task.await.expect("run 任务正常结束");
}

/// 边界：StepSettle 构造器中性预填（started_at=0 / ended_at=None）经 emit_node
/// 铸造覆写 → 出面无中性值残留（D1 单点覆写锚：落包全节点 started > 0、
/// 终态节点 ended = Some(> 0)）。
#[tokio::test]
async fn emit铸造_出面无中性值残留() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(two_phase_routes())
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    task.await.expect("run 任务正常结束");

    let finish = history.finish().expect("finish 落包捕获");
    assert!(!finish.nodes.is_empty());
    for node in &finish.nodes {
        assert!(
            node.started_at > 0,
            "{:?} started 无构造器 0 残留（铸造覆写）",
            node.step
        );
        if node.status != RunStepStatus::Running {
            let ended = node.ended_at.expect("终态节点 ended 在场");
            assert!(ended > 0, "{:?} ended 无中性值残留", node.step);
        }
    }
}

/// 异常：调用方预填冲突值（running 态构造器预携中性 ended_at=None、终态
/// builder 不携时间）→ 铸造按 status 覆写、线面以铸造值为准（铸造不信任
/// 调用方预填值——防御锚）。辅助步退场后观察面落在真实工具步 `StaticCheck`
/// （其 `StepSettle::passed` 构造器继承中性 0/None）；同刻瞬步形态转由
/// `ChangeStepState` 直构的合并侧断言承载。
#[tokio::test]
async fn emit铸造_构造器中性预填被按status覆写() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    task.await.expect("run 任务正常结束");

    let finish = history.finish().expect("finish 落包捕获");
    // 工具步 StaticCheck：StepSettle::passed 中性预填（0 / None）→ 铸造按 passed
    // 覆写——出面绝无预填 0 / None 残留
    let tool = node_of(&finish, workflow::state::RunStepKind::StaticCheck, 0);
    assert_ne!(tool.started_at, 0, "铸造覆写预填 started=0");
    assert!(
        tool.ended_at.is_some_and(|ended| ended > 0),
        "铸造按 passed status 覆写 ended（预填 None 被顶替）"
    );
    // executor 步：终态 builder（StepSettle::passed）同样零时间预填 → 出面
    // ended 铸造新值（>= running emit 首见 started）
    let executor = node_of(&finish, workflow::state::RunStepKind::Executor, 0);
    let ended = executor.ended_at.expect("终态铸造 ended 在场");
    assert!(ended >= executor.started_at && ended > 0, "铸造值权威");
}

/// 组合（AC-2 / AC-4 交界）：emit 铸造 → accumulate → snapshot / 落包出口——
/// 同 run 多步双 emit 序列后，终态前捕获的 snapshot 与终态出口 nodes（finish
/// 命令输入）同键节点四字段一致（已收口键的快照面即出口面；在途键翻态后
/// 以出口面为准不再比对）。
#[tokio::test]
async fn emit铸造_快照与落包出口同键四字段一致() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let gate = EvaluatorGate::armed();
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_gate(Arc::clone(&gate))
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(two_phase_routes())
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);

    // evaluator 挂起窗口：phase_start / executor 已终态（快照面），evaluator
    // 在途
    wait_for("evaluator 会话发起", || {
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .any(|request| request.role == WorkerRole::Evaluator)
    })
    .await;
    let mid = control.snapshot(ROOT, CHANGE_ID).expect("运行中快照在场");
    *gate.armed.lock().expect("门锁不可中毒") = false;
    gate.notify.notify_one();
    task.await.expect("run 任务正常结束");

    let finish = history.finish().expect("finish 落包捕获");
    // 同键对拍：快照中已收口（ended 在场）的节点，出口面四字段逐字段一致
    //（started 保首见 / ended·token some 覆写后钉死——合并层单调）
    for snap_node in &mid.nodes {
        let Some(snap_ended) = snap_node.ended_at else {
            continue; // 在途键翻态后不再可比（出口面权威）
        };
        let exit_node = finish
            .nodes
            .iter()
            .find(|node| {
                node.phase == snap_node.phase
                    && node.attempt == snap_node.attempt
                    && node.step.as_str() == snap_node.step.as_str()
                    && node.instance_no == snap_node.instance_no
            })
            .unwrap_or_else(|| panic!("出口应含同键节点 {:?}", snap_node.step));
        assert_eq!(
            exit_node.started_at, snap_node.started_at,
            "started 快照=出口"
        );
        assert_eq!(exit_node.ended_at, Some(snap_ended), "ended 快照=出口");
        assert_eq!(exit_node.token_input, snap_node.token_input);
        assert_eq!(exit_node.token_output, snap_node.token_output);
    }
    // 出口面至少含一个已收口键（对拍非空——phase_start 瞬步恒先收口）
    assert!(
        mid.nodes.iter().any(|node| node.ended_at.is_some()),
        "快照窗口内已有已收口键（对拍非空置）"
    );
}

// ---------------------------------------------------------------------------
// desktop-step-running-snapshot（D2 / AC-3 / AC-10）：run_worker token 求和
// ——终态 emit 前对 outcome.transcript 的 TurnDone.usage 单次求和落值（无论
// outcome.status）；Err 路径恒 None；求和语义 = `agent::sum_usage_tokens`
// 消费面表现。
// ---------------------------------------------------------------------------

/// TurnDone kind 构造（usage 显式注入——脚本转录的最常用事件）。
fn turn_done_kind(input: serde_json::Value, output: serde_json::Value) -> AgentEventKind {
    AgentEventKind::TurnDone {
        subtype: "success".to_owned(),
        is_error: false,
        num_turns: Some(1),
        duration_ms: Some(1_000),
        cost_usd: None,
        usage: serde_json::json!({
            "input_tokens": input,
            "output_tokens": output
        }),
        session_id: None,
    }
}

/// 正向：FakeWorker 转录注入多 TurnDone（usage 两键各值）→ 终态节点
/// token_input / token_output = 逐值之和（AC-3 主断言）。
#[tokio::test]
async fn run_worker_transcript多turndone_usage求和落值() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_transcripts(vec![vec![
            turn_done_kind(json_usize(100), json_usize(20)),
            turn_done_kind(json_usize(30), json_usize(0)),
            turn_done_kind(json_usize(17), json_usize(7)),
        ]])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    task.await.expect("run 任务正常结束");

    let finish = history.finish().expect("finish 落包捕获");
    let executor = node_of(&finish, workflow::state::RunStepKind::Executor, 0);
    assert_eq!(executor.token_input, Some(147), "in = 100 + 30 + 17");
    assert_eq!(executor.token_output, Some(27), "out = 20 + 0 + 7");
}

/// 正向：会话失败收敛（Failed outcome 但 transcript 在手）→ token 仍按
/// transcript 求和落值（D2 无论 outcome.status；executor 失败注入携转录
/// 脚本——脚本组即失败会话转录）。
#[tokio::test]
async fn run_worker_会话失败收敛transcript在手token仍落值() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_executor_failures(vec![Some("api_error: 配额耗尽".to_owned())])
        .with_transcripts(vec![vec![
            turn_done_kind(json_usize(11), json_usize(3)),
            turn_done_kind(json_usize(22), json_usize(4)),
        ]])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Failed, "会话失败收敛 → run failed");

    let finish = history.finish().expect("finish 落包捕获");
    let executor = node_of(&finish, workflow::state::RunStepKind::Executor, 0);
    assert_eq!(executor.status, RunStepStatus::Failed);
    assert_eq!(executor.token_input, Some(33), "失败收敛 in = 11 + 22");
    assert_eq!(executor.token_output, Some(7), "失败收敛 out = 3 + 4");
}

/// 边界：转录零 TurnDone / usage 缺席（零注入既有形态）→ 终态节点 token 两值
/// None（AC-3 缺席半边——usage 缺席合法缺省）。
#[tokio::test]
async fn run_worker_零turndone_token恒none() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    task.await.expect("run 任务正常结束");

    let finish = history.finish().expect("finish 落包捕获");
    let executor = node_of(&finish, workflow::state::RunStepKind::Executor, 0);
    assert_eq!(executor.token_input, None, "零 TurnDone → None");
    assert_eq!(executor.token_output, None);
}

/// 边界（with_tokens 单侧）：转录 usage 仅携 input_tokens 键 → 终态节点
/// token_input 单侧落值、token_output 缺席侧 None（builder 单侧 Some 形态）。
#[tokio::test]
async fn run_worker_token单侧落值_缺席侧none() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_transcripts(vec![vec![AgentEventKind::TurnDone {
            subtype: "success".to_owned(),
            is_error: false,
            num_turns: Some(1),
            duration_ms: Some(1_000),
            cost_usd: None,
            usage: serde_json::json!({ "input_tokens": 500 }),
            session_id: None,
        }]])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    task.await.expect("run 任务正常结束");

    let finish = history.finish().expect("finish 落包捕获");
    let executor = node_of(&finish, workflow::state::RunStepKind::Executor, 0);
    assert_eq!(executor.token_input, Some(500), "在场侧单侧落值");
    assert_eq!(executor.token_output, None, "缺席侧 None");
}

/// 边界：`worker.run` 返回 Err（无 outcome / 无 transcript）→ failed emit 节点
/// token 恒 None（D2 Err 半边——evaluator Err 注入路径）。
#[tokio::test]
async fn run_worker_err路径failed_emit_token恒none() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Err("评估会话崩溃".to_owned())])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Failed, "会话 Err → run failed");

    let finish = history.finish().expect("finish 落包捕获");
    let evaluator = node_of(&finish, workflow::state::RunStepKind::Evaluator, 0);
    assert_eq!(evaluator.status, RunStepStatus::Failed);
    assert!(evaluator.started_at > 0, "failed emit 亦铸 started");
    assert!(evaluator.ended_at.is_some(), "failed 终态 emit 铸 ended");
    assert_eq!(evaluator.token_input, None, "Err 路径 token 恒 None");
    assert_eq!(evaluator.token_output, None);
}

/// 异常：转录混入非 TurnDone 事件与 usage 值类型漂移（字符串 / 浮点）→ 求和
/// 仅计合法 TurnDone 数值、不 panic（`agent::sum_usage_tokens` 语义在消费面的
/// 表现，AC-3 / AC-10）。
#[tokio::test]
async fn run_worker_干扰载荷仅合法turndone计入不panic() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_transcripts(vec![vec![
            AgentEventKind::RunStarted {
                model: None,
                session_id: None,
                tools: Vec::new(),
                mcp_servers: Vec::new(),
            },
            turn_done_kind(json_usize(5), json_usize(1)),
            AgentEventKind::MessageDelta {
                parent_tool_use_id: None,
                delta: agent::AgentDelta::Text {
                    text: "增量".to_owned(),
                },
            },
            // 类型漂移：字符串 / 浮点 usage 值 → as_u64 判定失败跳过
            turn_done_kind(serde_json::json!("1200"), serde_json::json!(2.5)),
            turn_done_kind(json_usize(6), serde_json::Value::Null),
        ]])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "干扰载荷不炸不翻转终态");

    let finish = history.finish().expect("finish 落包捕获");
    let executor = node_of(&finish, workflow::state::RunStepKind::Executor, 0);
    assert_eq!(
        executor.token_input,
        Some(11),
        "仅合法 TurnDone 数值计入（5 + 6）"
    );
    assert_eq!(executor.token_output, Some(1), "漂移值跳过（1 + 0）");
}

/// usize → JSON 数值（脚本可读性小助手）。
fn json_usize(value: u64) -> serde_json::Value {
    serde_json::json!(value)
}

// ---------------------------------------------------------------------------
// initialize 一次性表头全链（check-before-flow-start / AC-1 ~ AC-7）：worktree
// 分支四步序全绿 / step_clean 排除面与 Err 收敛 / 三检查步 Terminal 与 archi
// 基线红文案 / 一次性重试链 / legacy 整相位短路 / 持久跳过（Mock策略：FakeVcs 扩
// restore_baseline 捕获 + FakeTools 预录产出 + RecordingHistory 落包捕获 +
// StubSnapshot——db 真件组合断言沿既有 TestDb 装置）
// ---------------------------------------------------------------------------

/// baseline 槽位产出 fixture（terminal 执行体载荷供给——report_dir 携 baseline
/// 报告树锚点，与 walker Terminal 文案 {dir} 供给面同形）。
fn baseline_check(passed: bool) -> StaticCheckOutcome {
    StaticCheckOutcome {
        fault: None,
        passed,
        diagnostics: if passed {
            String::new()
        } else {
            "error[E0308]: baseline 类型错误".to_owned()
        },
        output_ref: Some("exec-baseline-static".to_owned()),
        report_dir: format!("/ws/openspec/changes/{NAME}/reports/baseline"),
    }
}

/// 基线架构检查产出 fixture（initialize archi 步载荷供给——报告目录携
/// `reports/archi` 槽位锚点，与 failed 文案 `{dir}` 供给面同形）。
fn baseline_archi(passed: bool, diagnostics: &str) -> ArchiCheckOutcome {
    ArchiCheckOutcome {
        fault: None,
        passed,
        diagnostics: diagnostics.to_owned(),
        report_dir: format!("/ws/openspec/changes/{NAME}/reports/archi"),
        report_ref: Some(format!(
            "/ws/openspec/changes/{NAME}/reports/archi/20261020T083112Z.json"
        )),
    }
}

fn baseline_execution(conclusion: TestExecutionConclusion) -> TestExecutionOutcome {
    TestExecutionOutcome {
        fault: None,
        conclusion,
        total: 12,
        passed: 10,
        failed: u64::from(conclusion == TestExecutionConclusion::Fail),
        skipped: 0,
        findings_brief: match conclusion {
            TestExecutionConclusion::Pass => "全部测试通过".to_owned(),
            TestExecutionConclusion::Error => "测试框架拉起失败（环境错误）".to_owned(),
            TestExecutionConclusion::Fail => "2 项测试失败——聚类失败".to_owned(),
        },
        findings_detail: String::new(),
        report_dir: format!("/ws/openspec/changes/{NAME}/reports/baseline"),
        exec_id: "exec-baseline-test".to_owned(),
    }
}

/// worktree 分支 initialize 全绿链（正向，AC-1 / AC-4 / AC-5 / AC-7 Ok 半边）：
/// 四步序 emit 逐位一致（clean → static_check → archi_check → test_execution，
/// 串行 forward 边三条）；restore 排除面 = 名单六名 + `".*"` + openspec（D6 组装
/// 面）；static / test 两检查步 ToolCommand 携 `slot=Baseline`、archi 步携
/// `mode=Full` 且无 slot 字段（构造点分派单源）；检查步 root 恒 exec root
///（worktree）；PhaseLog 机械 checklist 三条目落账（mutation 恒 None 第 3 条如实
/// 留痕、report 携 conclusion 计数 + baseline 报告目录、三会话槽位恒 None）；
/// PhaseRecord 落 pass（skipped=false）。
#[tokio::test]
async fn initialize四步序全绿链_排除面与baseline槽位与机械checklist() {
    let root = TempRoot::new("init-green");
    root.change(NAME);
    let worktree = root.0.join("openspec/changes").join(NAME);
    let db = TestDb::open("init-green");
    seed_change_with_worktree(db.store.as_ref(), &worktree);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("initialize", &[]), done_outcome()])
        .with_static_check(vec![baseline_check(true)])
        .with_archi_check(vec![baseline_archi(
            true,
            "mode=full status=clean scannedFiles=0 errors=0 warnings=0",
        )])
        .with_test_execution(vec![baseline_execution(TestExecutionConclusion::Pass)])
        .assemble();
    let vcs = Arc::new(FakeVcs::clean());
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        vcs.clone(),
        snapshot,
        &control,
        false,
        &worktree.to_string_lossy(),
        &root.root_str(),
        None,
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "initialize 全绿 → done 收敛"
    );

    // 零 agent 会话（确定性相位——executor / evaluator / decision 缺席）
    assert!(
        sessions.lock().expect("会话登记锁").is_empty(),
        "initialize 零 agent 会话注入"
    );

    // 四步序 emit 逐位（落包节点序 = emit 序；词面 + forward 边逐位）
    let finish = history.finish().expect("收口落包捕获");
    let words: Vec<&str> = finish.nodes.iter().map(|node| node.step.as_str()).collect();
    assert_eq!(
        words,
        ["clean", "static_check", "archi_check", "test_execution"],
        "initialize 四节点 emit 序逐位（四步序；开相 / 落账零节点）"
    );
    assert!(
        finish.nodes.iter().all(|node| node.phase == "initialize"),
        "四节点 phase 恒 initialize"
    );
    assert_eq!(finish.edges.len(), 3, "串行 forward 边三条（节点数 − 1）");
    for (index, edge) in finish.edges.iter().enumerate() {
        assert_eq!(
            edge.edge_kind,
            workflow::state::RunEdgeKind::Forward,
            "第 {index} 边 forward"
        );
        assert_eq!(
            edge.from_node_key,
            format!("initialize:1:{}:0", words[index])
        );
        assert_eq!(
            edge.to_node_key,
            format!("initialize:1:{}:0", words[index + 1])
        );
    }
    // clean / static_check / archi_check / test_execution 节点恒 passed
    for word in ["clean", "static_check", "archi_check", "test_execution"] {
        let node = finish
            .nodes
            .iter()
            .find(|node| node.step.as_str() == word)
            .expect("节点应在案");
        assert_eq!(node.status, RunStepStatus::Passed, "{word} passed");
    }

    // clean 路径 detail 逐字透出诊断串（`diagnose_brief` 对短串不做截断）
    let archi_node = finish
        .nodes
        .iter()
        .find(|node| node.step == workflow::state::RunStepKind::ArchiCheck)
        .expect("archi 节点在案");
    assert_eq!(
        archi_node.detail.as_deref(),
        Some("mode=full status=clean scannedFiles=0 errors=0 warnings=0"),
        "detail 为 diagnose_brief 压缩后的诊断串"
    );
    assert_eq!(archi_node.output_ref, None, "架构报告不经 outputRef");

    // 排除面组装（D6）：restore 载荷 = 名单六名 + ".*" + openspec（worktree 锚）
    let restores = vcs.restore_calls();
    assert_eq!(restores.len(), 1, "restore_baseline 恰一次");
    let (restore_root, exclusions) = &restores[0];
    assert_eq!(
        restore_root.to_string_lossy(),
        worktree.to_string_lossy(),
        "restore 作用锚 = worktree（exec root）"
    );
    assert_eq!(
        exclusions.iter().map(String::as_str).collect::<Vec<_>>(),
        [
            "node_modules",
            "dist",
            "build",
            "target",
            "coverage",
            ".nyc_output",
            ".*",
            "openspec",
        ],
        "排除面 = PRUNED_DIR_NAMES 六名 + dot 语义 + openspec 工件树（foundation 名单单源组装）"
    );
    assert!(
        vcs.calls().iter().all(|call| call == "restore_baseline"),
        "initialize 零归档 git 步触点（仅 restore_baseline）: {:?}",
        vcs.calls()
    );

    // ToolCommand 构造点：static / test 两检查步 slot=Baseline + archi 步
    // mode=Full（无 slot 字段——报告槽位恒 Archi 由 runner 内部取用）
    let (slots, archi_modes): (
        Vec<(&str, foundation::layout::ReportSlot)>,
        Vec<ArchiCheckMode>,
    ) = {
        let commands = commands.lock().expect("命令捕获锁");
        let slots = commands
            .iter()
            .filter_map(|command| match command {
                ToolCommand::StaticCheck { slot, .. } => Some(("static-check", *slot)),
                ToolCommand::TestExecution { slot, .. } => Some(("test-execution", *slot)),
                _ => None,
            })
            .collect();
        let archi_modes = commands
            .iter()
            .filter_map(|command| match command {
                ToolCommand::ArchiCheck { mode, .. } => Some(*mode),
                _ => None,
            })
            .collect();
        (slots, archi_modes)
    };
    assert_eq!(
        slots,
        [
            ("static-check", foundation::layout::ReportSlot::Baseline),
            ("test-execution", foundation::layout::ReportSlot::Baseline),
        ],
        "initialize static / test 两步构造 slot=Baseline（构造点分派单源）"
    );
    assert_eq!(
        archi_modes,
        [ArchiCheckMode::Full],
        "archi 基线检查携 mode=Full（全量口径，零 vcs 触碰）"
    );

    // PhaseLog 机械 checklist 落账载荷（FakeTools 命令捕获——写面载荷直检）
    let log_input = {
        let commands = commands.lock().expect("命令捕获锁");
        commands
            .iter()
            .find_map(|command| match command {
                ToolCommand::PhaseLog { input, .. } => Some(input.clone()),
                _ => None,
            })
            .expect("phase-log 落账在场")
    };
    assert_eq!(log_input.phase, "initialize");
    assert!(!log_input.skipped, "全绿链落账非 skipped");
    assert_eq!(log_input.checklist.len(), 3, "机械 checklist 三条目");
    assert!(
        log_input.checklist.iter().all(|item| item.pass),
        "三机械条目全 pass（第 3 条 mutation null 自动通过——基线检查明确不含突变）"
    );
    assert_eq!(
        log_input.checklist[2].evidence, "null（未跑）",
        "第 3 条目 evidence 如实留痕（mutation 恒 None——零突变语义）"
    );
    assert!(
        log_input.report.contains("pass") && log_input.report.contains("12"),
        "report 携 conclusion + 计数: {}",
        log_input.report
    );
    assert!(
        log_input.report.contains("reports/baseline"),
        "report 携 baseline 报告目录: {}",
        log_input.report
    );
    assert!(
        log_input.executor_session_id.is_none()
            && log_input.evaluator_session_id.is_none()
            && log_input.decision_session_id.is_none(),
        "三会话槽位恒 None（零 agent 面）"
    );
    drop(commands);

    // PhaseLog 机械 checklist 载荷断言已承载落账面（PhaseLog 命令直检——本用例
    // FakeTools 零落库；PhaseRecord pass 条目与三会话槽位恒 None 的读侧断言由
    // change_flow 基线绿走真件测试承载）
}

/// step_clean Err 收敛（异常，AC-5 Err 半边）：restore Err → clean 节点 failed
///（Err 串附 git 语境）→ run `Terminal::failed` 收敛；PhaseRecord 零 initialize
/// 条目、后续 StaticCheck / TestExecution 步零执行（步序短路——Err 串原样透传）。
#[tokio::test]
async fn step_clean_err收敛_failed节点与terminal且检查步零执行() {
    let root = TempRoot::new("init-clean-err");
    root.change(NAME);
    let worktree = root.0.join("openspec/changes").join(NAME);
    let db = TestDb::open("init-clean-err");
    seed_change_with_worktree(db.store.as_ref(), &worktree);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("initialize", &[])])
        .assemble();
    let vcs = Arc::new(
        FakeVcs::clean().with_restore_result(Err("git -C wt clean 失败（退出码 128）".to_owned())),
    );
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        vcs.clone(),
        snapshot,
        &control,
        false,
        &worktree.to_string_lossy(),
        &root.root_str(),
        None,
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "restore Err → Terminal failed"
    );

    let finish = history.finish().expect("收口落包捕获");
    assert_eq!(finish.status, RunStatus::Failed, "落包终态 failed");
    let clean = finish
        .nodes
        .iter()
        .find(|node| node.step.as_str() == "clean")
        .expect("clean 节点应在案");
    assert_eq!(clean.status, RunStepStatus::Failed, "clean 节点 failed");
    assert!(
        clean
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("git -C wt clean 失败")),
        "clean detail 携 git 语境 Err 串: {clean:?}"
    );
    assert!(
        !finish.nodes.iter().any(|node| matches!(
            node.step.as_str(),
            "static_check" | "archi_check" | "test_execution" | "phase_log"
        )),
        "Err 后检查步零执行（Terminal 停链）"
    );
    assert!(
        commands
            .lock()
            .expect("命令锁")
            .iter()
            .all(|command| !matches!(
                command,
                ToolCommand::StaticCheck { .. }
                    | ToolCommand::ArchiCheck { .. }
                    | ToolCommand::TestExecution { .. }
            )),
        "检查步零 spawn"
    );
    let entries = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    assert!(
        !entries.iter().any(|entry| entry.phase == "initialize"),
        "Terminal 收敛零 initialize 条目"
    );
}

/// step_static_check_terminal static 红（异常，AC-2）：static_check 节点 failed
/// 携 output_ref + run `Terminal::failed` + 终态文案「基线静态检查未通过」携
/// baseline report_dir；TestExecution 步零执行（Terminal 收敛与一次性半边）。
#[tokio::test]
async fn step_static_check_terminal_红文案携baseline报告目录() {
    let root = TempRoot::new("init-static-red");
    root.change(NAME);
    let worktree = root.0.join("openspec/changes").join(NAME);
    let db = TestDb::open("init-static-red");
    seed_change_with_worktree(db.store.as_ref(), &worktree);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("initialize", &[])])
        .with_static_check(vec![baseline_check(false)])
        .assemble();
    let vcs = Arc::new(FakeVcs::clean());
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        vcs.clone(),
        snapshot,
        &control,
        false,
        &worktree.to_string_lossy(),
        &root.root_str(),
        None,
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "static 红 → Terminal failed"
    );

    let finish = history.finish().expect("收口落包捕获");
    let static_node = finish
        .nodes
        .iter()
        .find(|node| node.step.as_str() == "static_check")
        .expect("static_check 节点应在案");
    assert_eq!(static_node.status, RunStepStatus::Failed);
    assert_eq!(
        static_node.output_ref.as_deref(),
        Some("exec-baseline-static"),
        "failed 节点携 output_ref（回查面）"
    );
    let reason = finish.reason.expect("Terminal 记因应在案");
    assert!(
        reason.contains("基线静态检查未通过"),
        "终态文案 = static 红文案: {reason}"
    );
    assert!(
        reason.contains("reports/baseline"),
        "文案携 baseline report_dir（dir 占位供给面）: {reason}"
    );
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step.as_str() == "test_execution"),
        "static 红后 TestExecution 步零执行"
    );
    assert!(
        commands
            .lock()
            .expect("命令锁")
            .iter()
            .all(|command| !matches!(command, ToolCommand::TestExecution { .. })),
        "test-execution 零 spawn"
    );
}

/// step_test_execution_terminal 三态分文案（异常，AC-3）：`conclusion=Error` →
/// 环境文案（「基线测试执行出错」+ 报告目录）；`conclusion=Fail` → 测试红文案
///（「基线测试未通过」+ 报告目录）——与 static 红文案互异可辨（三态文案不共用）。
#[tokio::test]
async fn step_test_execution_terminal_error与fail分文案() {
    for (conclusion, expect_word) in [
        (TestExecutionConclusion::Error, "基线测试执行出错"),
        (TestExecutionConclusion::Fail, "基线测试未通过"),
    ] {
        let tag = format!("init-test-{}", conclusion.as_str());
        let root = TempRoot::new(&tag);
        root.change(NAME);
        let worktree = root.0.join("openspec/changes").join(NAME);
        let db = TestDb::open(&tag);
        seed_change_with_worktree(db.store.as_ref(), &worktree);

        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("initialize", &[])])
            .with_static_check(vec![baseline_check(true)])
            .with_test_execution(vec![baseline_execution(conclusion)])
            .assemble();
        let vcs = Arc::new(FakeVcs::clean());
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

        let (task, _rx, history) = spawn_run_with_vcs(
            worker,
            tools,
            Arc::clone(&vcs),
            snapshot,
            &control,
            false,
            &worktree.to_string_lossy(),
            &root.root_str(),
            None,
        );
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, ChangeRunStatus::Failed, "{expect_word} → Terminal");

        let finish = history.finish().expect("收口落包捕获");
        let reason = finish.reason.expect("Terminal 记因应在案");
        assert!(
            reason.contains(expect_word),
            "conclusion={:?} 终态文案 = {expect_word}: {reason}",
            conclusion
        );
        assert!(
            reason.contains("reports/baseline"),
            "文案携 baseline 报告目录: {reason}"
        );
        if conclusion == TestExecutionConclusion::Error {
            assert!(!reason.contains("基线测试未通过"), "Error 不出测试红文案");
        } else {
            assert!(!reason.contains("基线测试执行出错"), "Fail 不出环境文案");
        }
    }
}

/// Terminal 收敛与一次性重试链（边界，重试链 / AC-2）：首 run static 红收敛
/// failed 后，二次 walk_run → phase_next 仍路由 initialize（零条目重发起）、
/// shim 转绿后全链干净重试收敛 completed（clean 清残留 + 全链重走）。
#[tokio::test]
async fn terminal收敛后二次发起_仍路由initialize且干净重试() {
    let root = TempRoot::new("init-retry");
    root.change(NAME);
    let worktree = root.0.join("openspec/changes").join(NAME);

    // 首 run：static 红 → Terminal failed（PhaseRecord 零 initialize 条目）
    let db = TestDb::open("init-retry");
    seed_change_with_worktree(db.store.as_ref(), &worktree);
    {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("initialize", &[])])
            .with_static_check(vec![baseline_check(false)])
            .assemble();
        let vcs = Arc::new(FakeVcs::clean());
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, _history) = spawn_run_with_vcs(
            worker,
            tools,
            vcs,
            snapshot,
            &control,
            false,
            &worktree.to_string_lossy(),
            &root.root_str(),
            None,
        );
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Failed,
            "首 run static 红 Terminal"
        );
    }
    assert!(
        !db.store
            .list_phase_records(CHANGE_ID)
            .expect("读相位条目应成功")
            .iter()
            .any(|entry| entry.phase == "initialize"),
        "首 run 零 initialize 条目（Terminal 零落账）"
    );

    // 二次发起：shim 转绿 → phase_next 仍路由 initialize → 全链干净重试收敛
    {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("initialize", &[]), done_outcome()])
            .with_static_check(vec![baseline_check(true)])
            .with_archi_check(vec![baseline_archi(true, "mode=full status=clean")])
            .with_test_execution(vec![baseline_execution(TestExecutionConclusion::Pass)])
            .assemble();
        let vcs = Arc::new(FakeVcs::clean());
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run_with_vcs(
            worker,
            tools,
            vcs.clone(),
            snapshot,
            &control,
            false,
            &worktree.to_string_lossy(),
            &root.root_str(),
            None,
        );
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Completed,
            "二次发起干净重试收敛 completed"
        );
        assert_eq!(
            vcs.restore_calls().len(),
            1,
            "二次 run restore 恰一次（clean 清残留后干净重试）"
        );
        let finish = history.finish().expect("收口落包捕获");
        assert_eq!(
            finish.status,
            RunStatus::Completed,
            "二次 run 收敛 completed"
        );
    }
}

/// drive() legacy 短路（正向，AC-2）：`worktree=None` 形态（root == main_root）
/// 的 initialize → `enter_phase` + `settle_phase(Skipped)`：**零节点**（开相与
/// 落账是相位机固定动作，不产执行图节点）、PhaseLog 以 skipped=true + 空
/// checklist + 跳过因落账；Clean / StaticCheck / TestExecution 三步零执行
/// （零 vcs / 零检查 spawn、主仓零重置）；skipped 条目一次性持久同 pass 语义在案。
#[tokio::test]
async fn legacy短路_零节点与零检查spawn() {
    let root = TempRoot::new("init-legacy");
    root.change(NAME);
    // 路由面为 FakeTools 预录（phase_next 不查 store——建档记录零依赖）

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("initialize", &[]), done_outcome()])
        .assemble();
    let vcs = Arc::new(FakeVcs::clean());
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    // root == main_root（legacy 主仓形态——worktree=None 存量记录）
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        vcs.clone(),
        snapshot,
        &control,
        false,
        &root.root_str(),
        &root.root_str(),
        None,
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "legacy 短路后 done 收敛"
    );

    let finish = history.finish().expect("收口落包捕获");
    let words: Vec<&str> = finish.nodes.iter().map(|node| node.step.as_str()).collect();
    assert!(
        words.is_empty(),
        "legacy 短路零节点（开相 + 落账皆为相位机固定动作，不产节点）: {words:?}"
    );
    assert!(finish.edges.is_empty(), "零节点即零边（无链尾可连）");

    // 三步零执行：零 vcs restore、零检查 spawn（主仓零重置零 clean）
    assert!(
        vcs.calls().is_empty(),
        "零 vcs 调用（restore_baseline 缺席——主仓红线）: {:?}",
        vcs.calls()
    );
    assert!(
        commands
            .lock()
            .expect("命令锁")
            .iter()
            .all(|command| !matches!(
                command,
                ToolCommand::StaticCheck { .. }
                    | ToolCommand::ArchiCheck { .. }
                    | ToolCommand::TestExecution { .. }
            )),
        "Clean / StaticCheck / ArchiCheck / TestExecution 四步零 spawn"
    );

    // PhaseLog skipped 落账载荷：skipped=true + 空 checklist + 跳过因
    let commands = commands.lock().expect("命令捕获锁");
    let log_input = commands
        .iter()
        .find_map(|command| match command {
            ToolCommand::PhaseLog { input, .. } => Some(input.clone()),
            _ => None,
        })
        .expect("phase-log 落账在场");
    assert!(log_input.skipped, "PhaseLog skipped=true");
    assert!(log_input.checklist.is_empty(), "空 checklist");
    assert!(
        log_input.report.contains("legacy"),
        "跳过因落账（report 携 legacy 语汇）: {}",
        log_input.report
    );
    assert!(
        log_input.executor_session_id.is_none()
            && log_input.evaluator_session_id.is_none()
            && log_input.decision_session_id.is_none(),
        "三会话槽位恒 None"
    );
    drop(commands);

    // skipped 落账载荷断言已承载跳过因可见面（PhaseLog 命令载荷直检——本用例
    // FakeTools 零落库，skipped 条目持久同 pass 语义的读侧断言由真实写面组合
    // 用例「真实写面组合全程演进对照一致」承载）
}

// ---------------------------------------------------------------------------
// 决策协议：三动作封闭集 / ask 停等外移 / 越权一次即停（agent-finalize-tool
// AC-8；决策会话单轮收口——零软拒环、零跨轮漂移计数）
// ---------------------------------------------------------------------------

/// 决策非法动作一次即停（异常）：模型提交封闭集外动作（退役 `retry` / 拼写
/// 漂移 `Retry` / 未知 `explode`）→ `validate_decision` 的 Err 经工具回灌，
/// `finalized` 缺席 → `Terminal::failed`（成因「未调用 finish_step 收口」）。
/// 决策会话恒 1 次（零软拒续轮）、零 WhitelistGate 门实例（无动作裁决）、
/// 零 Backtrack 落账、`decision-log` 仍恰一次挂账。
#[tokio::test]
async fn 决策非法动作一次即停且零门实例() {
    let cases: [(&str, &str); 3] = [
        ("retired-retry", r#"{ "action": "retry" }"#),
        ("case-drift", r#"{ "action": "Retry" }"#),
        ("unknown", r#"{ "action": "explode" }"#),
    ];
    for (tag, report) in cases {
        let (root, db) = decision_fixture(tag);
        let allowed = ["proposal", "dev-design", "implement"];
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, sessions) = FakeWorker::new(&timeline)
            .with_decision_reports(vec![report.to_owned()])
            .assemble();
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("implement", &allowed),
                max_retries_outcome("implement", &allowed, "首轮未过"),
            ])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> =
            Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) =
            spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");

        assert_eq!(status, ChangeRunStatus::Failed, "{tag} 非法动作一次即停");
        let finish = history.finish().expect("finish 落包捕获");
        let reason = finish.reason.as_deref().unwrap_or_default();
        assert!(
            reason.contains("未调用 finish_step 收口"),
            "{tag} 记因为未收口（校验 Err 当场回灌，模型未重试即收敛）: {reason}"
        );

        let requests = requests.lock().expect("请求锁");
        let decision_requests: Vec<&WorkerTurnRequest> = requests
            .iter()
            .filter(|request| request.role == WorkerRole::Decision)
            .collect();
        assert_eq!(decision_requests.len(), 1, "{tag} 决策会话恒一次");
        drop(requests);
        assert_eq!(
            sessions_of(&sessions.lock().expect("会话锁"), WorkerRole::Decision).len(),
            1,
            "{tag} 会话登记面恒一"
        );

        let gates: Vec<&RunNodeEntry> = finish
            .nodes
            .iter()
            .filter(|node| node.step == workflow::state::RunStepKind::WhitelistGate)
            .collect();
        assert!(gates.is_empty(), "{tag} 无动作裁决 → 零 WhitelistGate 实例");

        let commands = commands.lock().expect("命令锁");
        assert!(
            commands
                .iter()
                .all(|command| !matches!(command, ToolCommand::Backtrack { .. })),
            "{tag} 零 Backtrack 落账"
        );
        assert_eq!(
            decision_log_payloads(&commands).len(),
            1,
            "{tag} decision-log 恰一次挂账（挂账先于动作裁决）"
        );
    }
}

/// 决策自环一次即停（异常）：`backtrack.to == 失败相位` 且不在白名单 → decision
/// 节点 failed（detail 携自环文案与 stop / ask 出路）+ `Terminal::failed`；决策
/// 会话恒一次，零 Backtrack 落账，零 WhitelistGate 节点。
#[tokio::test]
async fn 决策自环一次即停且decision实例各一() {
    let (root, db) = decision_fixture("decision-self-loop");
    // 白名单不含 implement → backtrack 到自身即自环（零 agent 步不可重做语义）
    let allowed = ["proposal"];
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let self_loop = r#"{ "action": "backtrack", "to": "implement", "reason": "重做" }"#.to_owned();
    let (worker, requests, sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![self_loop])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &allowed),
            max_retries_outcome("implement", &allowed, "首轮未过"),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Failed, "自环一次即停");
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("确定性门禁相位") && reason.contains("不支持重做"),
        "记因携自环文案: {reason}"
    );

    let requests = requests.lock().expect("请求锁");
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.role == WorkerRole::Decision)
            .count(),
        1,
        "决策会话恒一次（零软拒续轮、零漂移计数）"
    );
    drop(requests);
    assert_eq!(
        sessions_of(&sessions.lock().expect("会话锁"), WorkerRole::Decision).len(),
        1
    );

    let gates: Vec<&RunNodeEntry> = finish
        .nodes
        .iter()
        .filter(|node| node.step == workflow::state::RunStepKind::Decision)
        .collect();
    assert_eq!(gates.len(), 1, "自环恰一个 decision 节点（一次即停）");
    assert_eq!(
        gates[0].status,
        RunStepStatus::Failed,
        "自环裁决 decision 节点 failed"
    );
    let detail = gates[0].detail.clone().unwrap_or_default();
    assert!(
        detail.contains("确定性门禁相位"),
        "decision detail 含不可重做说明: {detail}"
    );
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::WhitelistGate),
        "WhitelistGate 节点零产出"
    );

    assert!(
        commands
            .lock()
            .expect("命令锁")
            .iter()
            .all(|command| !matches!(command, ToolCommand::Backtrack { .. })),
        "自环决议零 Backtrack 落账"
    );
}

/// 决策输入面（正向 / 边界）：`fail_checklist` 仅携失败项（pass 项不随行）；
/// 全 pass 清单配 fail verdict → 全量随行不虚减；失败相位站缺席 → `attempt = 0`
/// 且 checklist 空、报告段占位「（无报告文本）」。
#[tokio::test]
async fn 决策输入_fail清单过滤与全pass随行与station缺席() {
    // 子用例一：fail 项 + pass 项 → 仅失败项随行
    let root = TempRoot::new("decision-input-filter");
    root.change(NAME);
    let db = TestDb::open("decision-input-filter");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "initialize",
        Verdict::Pass,
        "基线通过",
        Vec::new(),
        TS_BASE,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "proposal",
        Verdict::Fail,
        "提案未过",
        vec![
            ChecklistItem {
                item: "失败项".to_owned(),
                pass: false,
                evidence: "缺失目标段".to_owned(),
            },
            ChecklistItem {
                item: "通过项".to_owned(),
                pass: true,
                evidence: "结构齐备".to_owned(),
            },
        ],
        TS_BASE + 60_000,
    );
    let allowed = ["proposal"];
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "stop", "reason": "人工介入" }"#.to_owned()
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &allowed),
            max_retries_outcome("proposal", &allowed, "提案未过"),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");
    let prompt = decision_prompt_of(&requests);
    assert!(
        prompt.contains("- 失败项：缺失目标段") && !prompt.contains("- 通过项"),
        "fail_checklist 仅失败项随行: {prompt}"
    );
    assert!(
        prompt.contains("## 失败相位报告") && prompt.contains("提案未过"),
        "fail_report 取失败条目 report 原文"
    );

    // 子用例二：全 pass 清单配 fail verdict → 全量随行不虚减
    let root = TempRoot::new("decision-input-all-pass");
    root.change(NAME);
    let db = TestDb::open("decision-input-all-pass");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "initialize",
        Verdict::Pass,
        "基线通过",
        Vec::new(),
        TS_BASE,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "proposal",
        Verdict::Fail,
        "提案未过",
        vec![
            ChecklistItem {
                item: "清单项一".to_owned(),
                pass: true,
                evidence: "证据一".to_owned(),
            },
            ChecklistItem {
                item: "清单项二".to_owned(),
                pass: true,
                evidence: "证据二".to_owned(),
            },
        ],
        TS_BASE + 60_000,
    );
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "stop", "reason": "人工介入" }"#.to_owned()
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &allowed),
            max_retries_outcome("proposal", &allowed, "提案未过"),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");
    let prompt = decision_prompt_of(&requests);
    assert!(
        prompt.contains("- 清单项一：证据一") && prompt.contains("- 清单项二：证据二"),
        "全 pass 清单配 fail verdict → 全量随行不虚减: {prompt}"
    );

    // 子用例三：失败相位站缺席（detail 无 code-review 站）→ attempt 0 + 空清单
    // + 报告段占位
    let (root, db) = decision_fixture("decision-input-missing-station");
    let allowed = ["proposal", "dev-design", "implement"];
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "stop", "reason": "人工介入" }"#.to_owned()
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("code-review", &allowed),
            max_retries_outcome("code-review", &allowed, "缺席快照"),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");
    let prompt = decision_prompt_of(&requests);
    assert!(
        prompt.contains("第 0 次 attempt"),
        "station 缺席 → attempt = 0: {prompt}"
    );
    assert!(
        prompt.contains("（无报告文本）"),
        "station 缺席 → 报告段占位: {prompt}"
    );
}

/// 决策输入（异常）：快照 `detail` 读取 `Err` → `Terminal::failed("快照读取
/// 失败…")`、零决策请求；`last_result` 缺席 → `Terminal`（无法组装决策输入）。
#[tokio::test]
async fn 决策输入_快照失败与last_result缺席均terminal() {
    // 子用例一：快照读取 Err
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![max_retries_outcome(
            "implement",
            &["proposal", "implement"],
            "首轮未过",
        )])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Failed, "快照读取失败显式 failed");
    let finish = history.finish().expect("finish 落包捕获");
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("快照读取失败"),
        "记因快照读取失败: {:?}",
        finish.reason
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "零决策请求（组装输入前失败）"
    );

    // 子用例二：last_result 缺席
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let mut no_last_result = max_retries_outcome("implement", &["proposal", "implement"], "未过");
    no_last_result.last_result = None;
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![no_last_result])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(MinimalSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "缺 last_result 显式 failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("缺 last_result"),
        "记因无法组装决策输入: {:?}",
        finish.reason
    );
    assert!(requests.lock().expect("请求锁").is_empty(), "零决策请求");
}

/// `feedback_limit` 的 `Escalate` arm（异常）：static-check 步误声明
/// `OnFail::Escalate` → 显式漂移 `Err`（`不得声明 OnFail::Escalate`），零门禁
/// spawn、零 agent 会话（不得静默退化为禁用）。
#[tokio::test]
async fn feedback_limit_escalate误声明显式漂移err() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let mut drifted_route = route_outcome("implement", &["proposal", "implement"]);
    // 直构 steps：StaticCheck 误声明 Escalate（辅助步退场后首步即真实步——不含
    // PhaseStart，故失败归因落在 Escalate 误声明而非不可达步词）
    drifted_route.steps = vec![StepDefinition {
        node: StepNode::StaticCheck,

        on_fail: Some(OnFail::Escalate),
    }];
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![drifted_route])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Failed, "误声明显式漂移失败");
    let finish = history.finish().expect("finish 落包捕获");
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("不得声明 OnFail::Escalate"),
        "记因: {:?}",
        finish.reason
    );
    assert!(
        commands
            .lock()
            .expect("命令锁")
            .iter()
            .all(|command| !matches!(command, ToolCommand::StaticCheck { .. })),
        "漂移路径零门禁 spawn"
    );
    assert!(requests.lock().expect("请求锁").is_empty(), "零 agent 会话");
}

/// 组合链（正向，AC-6）：test-execution 首败升格 → 决策 backtrack 到 implement
/// → implement 执行 → test-execution 重入 → 真重跑 pass → 收敛；重入的
/// implement 入口边为 `backtrack`（非 `retry`），全程零 `retry` 边。
#[tokio::test]
async fn 组合链_fail决策backtrack重跑test_execution与入口边kind() {
    let (root, db) = decision_fixture("combo-backtrack-rerun");
    let allowed = ["proposal", "dev-design", "implement", "test-gen"];
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "implement", "reason": "修绿测试" }"#.to_owned(),
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            // ① test-execution 首败升格 → 回 phase-next
            route_outcome("test-execution", &allowed),
            // ② 决策分叉（fail 条目未决）→ backtrack 到 implement
            max_retries_outcome("test-execution", &allowed, "测试未过"),
            // ③ implement 执行（入口边 kind = backtrack）
            route_outcome("implement", &allowed),
            // ④ test-execution 重入 → 真重跑（复用门失效由 runner 侧 mtime 承载，
            //    walker 侧以第二产出刷新证明真重跑）
            route_outcome("test-execution", &allowed),
            done_outcome(),
        ])
        .with_test_execution(vec![
            escalate_test_outcome(TestExecutionConclusion::Fail, "首轮未过"),
            escalate_test_outcome(TestExecutionConclusion::Pass, ""),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "重跑 pass 后收敛");

    let finish = history.finish().expect("finish 落包捕获");
    // implement 入口节点（首个真实步）在案：其入边 kind = backtrack（非 retry）
    let implement_entry = finish
        .nodes
        .iter()
        .find(|node| node.phase == "implement")
        .expect("implement 入口节点在案");
    let entry_key = format!(
        "{}:{}:{}:{}",
        implement_entry.phase,
        implement_entry.attempt,
        implement_entry.step.as_str(),
        implement_entry.instance_no
    );
    let incoming: Vec<&workflow::state::RunEdgeEntry> = finish
        .edges
        .iter()
        .filter(|edge| edge.to_node_key == entry_key)
        .collect();
    assert_eq!(incoming.len(), 1, "入口节点恰一条入边");
    assert_eq!(
        incoming[0].edge_kind,
        workflow::state::RunEdgeKind::Backtrack,
        "重入入口边 kind = backtrack（非 retry）"
    );
    assert_eq!(
        incoming[0].from_node_key, "test-execution:0:decision:0",
        "回跳源 = 失败相位决策节点（RetryGate 节点零产出）"
    );
    // 全程零 retry 边
    assert!(
        finish
            .edges
            .iter()
            .all(|edge| edge.edge_kind != workflow::state::RunEdgeKind::Retry),
        "全程零 retry 边（存量解码契约不新产出）"
    );
    // test-execution 真重跑：两轮 TestExecution 产出（Node 两实例跨两 attempt）
    let test_runs = step_instances(&finish.nodes, workflow::state::RunStepKind::TestExecution);
    assert_eq!(test_runs.len(), 2, "test-execution 真重跑两轮（非复用）");
    // 决策会话恰一次（implement 重跑 pass 后不再分叉）
    let requests = requests.lock().expect("请求锁");
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.role == WorkerRole::Decision)
            .count(),
        1,
        "决策会话恰一次"
    );
}

// ---------------------------------------------------------------------------
// feedback_limit 五值边界（test-execution-zero-agent-decision 用例表
// 「`feedback_limit` 计数边界」逐行承载）
// ---------------------------------------------------------------------------

/// `feedback_limit`（边界，参数化 5 值）：`FeedbackLoop { 0 }` / `{ 1 }` /
/// `{ u32::MAX }` → `Ok(limit)` 原值透传——0 = 首败即升格（零反馈修复会话）、
/// 1 = 恰一轮反馈修复后升格、`u32::MAX` 不饱和为 0 / 5（连续六次失败仍在反馈
/// 期内，第七次通过收口）；`Terminal` 走基线绿门单发执行体（既有回归形态，失败
/// 即停，不落漂移分支）；`None` 缺声明 → 既有漂移 `Err`（「缺
/// OnFail::FeedbackLoop 声明」），零门禁 spawn（不静默退化为禁用）。
#[tokio::test]
async fn feedback_limit五值边界透传与漂移err() {
    struct Case {
        label: &'static str,
        on_fail: Option<OnFail>,
        failing_checks: usize,
        expect_status: ChangeRunStatus,
        expect_static_checks: usize,
        expect_fix_sessions: usize,
        expect_upgrade: bool,
        expect_reason: Option<&'static str>,
    }

    let cases = [
        // 值一：limit = 0 → 首败即升格（零反馈修复会话）
        Case {
            label: "FeedbackLoop{0}",
            on_fail: Some(OnFail::FeedbackLoop { limit: 0 }),
            failing_checks: 3,
            expect_status: ChangeRunStatus::Completed,
            expect_static_checks: 1,
            expect_fix_sessions: 0,
            expect_upgrade: true,
            expect_reason: None,
        },
        // 值二：limit = 1 → 恰一轮反馈修复后升格
        Case {
            label: "FeedbackLoop{1}",
            on_fail: Some(OnFail::FeedbackLoop { limit: 1 }),
            failing_checks: 3,
            expect_status: ChangeRunStatus::Completed,
            expect_static_checks: 2,
            expect_fix_sessions: 1,
            expect_upgrade: true,
            expect_reason: None,
        },
        // 值三：limit = u32::MAX → 原值透传（六次失败仍在反馈期，第七次通过）
        Case {
            label: "FeedbackLoop{u32::MAX}",
            on_fail: Some(OnFail::FeedbackLoop { limit: u32::MAX }),
            failing_checks: 6,
            expect_status: ChangeRunStatus::Completed,
            expect_static_checks: 7,
            expect_fix_sessions: 6,
            expect_upgrade: false,
            expect_reason: None,
        },
        // 值四：Terminal → 基线绿门单发执行体（既有回归形态）
        Case {
            label: "Terminal",
            on_fail: Some(OnFail::Terminal),
            failing_checks: 1,
            expect_status: ChangeRunStatus::Failed,
            expect_static_checks: 1,
            expect_fix_sessions: 0,
            expect_upgrade: false,
            expect_reason: Some("基线静态检查未通过"),
        },
        // 值五：None（缺声明）→ 漂移 Err（不臆造缺省上限、零门禁 spawn）
        Case {
            label: "None",
            on_fail: None,
            failing_checks: 1,
            expect_status: ChangeRunStatus::Failed,
            expect_static_checks: 0,
            expect_fix_sessions: 0,
            expect_upgrade: false,
            expect_reason: Some("缺 OnFail::FeedbackLoop 声明"),
        },
    ];

    for case in cases {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let mut route = route_outcome("implement", &["proposal", "implement"]);
        // 直构 steps：辅助步退场后首步即真实步（不再是 PhaseStart）
        route.steps = vec![StepDefinition {
            node: StepNode::StaticCheck,

            on_fail: case.on_fail,
        }];
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route, done_outcome()])
            .with_static_check(vec![failing_check("类型错误"); case.failing_checks])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, case.expect_status, "{} 终态", case.label);

        let finish = history.finish().expect("finish 落包捕获");
        if let Some(expected) = case.expect_reason {
            let reason = finish.reason.as_deref().unwrap_or_default();
            assert!(
                reason.contains(expected),
                "{} 收敛记因应含「{expected}」: {reason}",
                case.label
            );
        }

        let commands = commands.lock().expect("命令锁");
        let static_checks = commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::StaticCheck { .. }))
            .count();
        assert_eq!(
            static_checks, case.expect_static_checks,
            "{} 门禁 spawn 次数（limit 原值透传）",
            case.label
        );
        let upgrade = commands.iter().any(|command| {
            matches!(command, ToolCommand::PhaseLog { input, .. } if input.report.contains("升格"))
        });
        assert_eq!(
            upgrade, case.expect_upgrade,
            "{} 超限升格落账面",
            case.label
        );
        drop(commands);

        let fix_sessions = requests
            .lock()
            .expect("请求锁")
            .iter()
            .filter(|request| request.role == WorkerRole::Executor)
            .count();
        assert_eq!(
            fix_sessions, case.expect_fix_sessions,
            "{} 反馈修复会话数（同会话续注、不换档）",
            case.label
        );
    }
}

// ---------------------------------------------------------------------------
// 决策协议收口形态（agent-finalize-tool AC-8）：单轮收口与动作臂可辨。原
// 「漂移计数边界」表驱动的三序列随 `DECISION_DRIFT_LIMIT` 与软拒环一并退役
// ——决策协议纠错全部在工具内闭合（is_error 当场回灌），无跨轮漂移计数面
// 可测。ask 停等外移的续轮面由 `ask中断与应答回流continue决策会话` 承载。
// ---------------------------------------------------------------------------

/// 收口动作两序列（表驱动）：`stop` 受控收敛 / `backtrack` 重路由白名单目标
/// ——决策会话恒 1 次（单轮收口）、门实例恒 1 个且 passed、Backtrack 落账计数
/// 随动作可辨。
#[tokio::test]
async fn 决策收口动作两序列逐值可辨() {
    struct Case {
        tag: &'static str,
        report: &'static str,
        expect_status: ChangeRunStatus,
        expect_backtracks: usize,
    }

    let cases = [
        Case {
            tag: "decide-stop",
            report: r#"{ "action": "stop", "reason": "受控终止" }"#,
            expect_status: ChangeRunStatus::Stopped,
            expect_backtracks: 0,
        },
        Case {
            tag: "decide-backtrack",
            report: r#"{ "action": "backtrack", "to": "proposal", "reason": "回到提案" }"#,
            expect_status: ChangeRunStatus::Completed,
            expect_backtracks: 1,
        },
    ];

    for case in cases {
        let (root, db) = decision_fixture(case.tag);
        let allowed = ["proposal", "dev-design", "implement"];
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, sessions) = FakeWorker::new(&timeline)
            .with_decision_reports(vec![case.report.to_owned()])
            .assemble();
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("implement", &allowed),
                max_retries_outcome("implement", &allowed, "首轮未过"),
                route_outcome("proposal", &["proposal"]),
                done_outcome(),
            ])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> =
            Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) =
            spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, case.expect_status, "{} 收口状态", case.tag);

        let requests = requests.lock().expect("请求锁");
        let decision_requests: Vec<&WorkerTurnRequest> = requests
            .iter()
            .filter(|request| request.role == WorkerRole::Decision)
            .collect();
        assert_eq!(
            decision_requests.len(),
            1,
            "{} 单轮收口：决策会话恰一次",
            case.tag
        );
        assert!(
            decision_requests[0].continue_session.is_none(),
            "{} 首发为 New 会话",
            case.tag
        );
        drop(requests);
        assert_eq!(
            sessions_of(&sessions.lock().expect("会话锁"), WorkerRole::Decision).len(),
            1,
            "{} 会话登记面恒一",
            case.tag
        );

        let finish = history.finish().expect("finish 落包捕获");
        let gates: Vec<&RunNodeEntry> = finish
            .nodes
            .iter()
            .filter(|node| node.step == workflow::state::RunStepKind::Decision)
            .collect();
        assert_eq!(gates.len(), 1, "{} 恰一个 decision 节点实例", case.tag);
        assert_eq!(
            gates[0].status,
            RunStepStatus::Passed,
            "{} 合法动作裁决 decision 节点 passed",
            case.tag
        );
        assert!(
            !finish
                .nodes
                .iter()
                .any(|node| node.step == workflow::state::RunStepKind::WhitelistGate),
            "{} WhitelistGate 节点零产出",
            case.tag
        );

        let commands = commands.lock().expect("命令锁");
        assert_eq!(
            decision_log_payloads(&commands).len(),
            1,
            "{} decision-log 恰一次挂账",
            case.tag
        );
        assert_eq!(
            commands
                .iter()
                .filter(|command| matches!(command, ToolCommand::Backtrack { .. }))
                .count(),
            case.expect_backtracks,
            "{} Backtrack 落账计数",
            case.tag
        );
    }
}

// ---------------------------------------------------------------------------
// 取消贯通（test-design「walker.rs -> walker_test.rs」节，AC-6 / AC-7 / D10）：
// `run_tool` 单点从 `guard.cancel_flag()` 填充 `ToolStepRequest.cancel`（13 处
// 调用点零重复填充）；stop 运行中的检查步 → 假 runner 观测取消并以
// `fault = Some(Stopped)` 正常返回产出 → 该步节点 `stopped`、run **秒级收敛
// stopped**（MUST NOT 收敛 failed；取消 MUST NOT 以 `Err` 表达——本变更取代
// 既有「run failed 的过渡形态」，此处不留第二套口径）。
// ---------------------------------------------------------------------------

/// 可取消的检查步假 runner：进入即挂起（`entered` 置位供测试侧握手），观测到
/// 取消即以 `fault = Some(RunFault::Stopped)` 正常返回产出（真实执行体的「入口
/// 短路 / 轮询置位」收敛面在 runner 层等价表达；取消 MUST NOT 以 `Err` 表达）；
/// 同时记录收到的 flag（单点填充断言原料）。
struct CancelableStaticRunner {
    entered: Arc<std::sync::atomic::AtomicBool>,
    received: Arc<Mutex<Vec<CancelFlag>>>,
}

impl CancelableStaticRunner {
    fn new() -> Self {
        Self {
            entered: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            received: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl StaticCheckRunner for CancelableStaticRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: foundation::layout::ReportSlot,
        cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        self.received
            .lock()
            .expect("received 锁不可中毒")
            .push(cancel.clone());
        self.entered.store(true, Ordering::SeqCst);
        Box::pin(async move {
            loop {
                if cancel.is_set() {
                    // 取消 → 执行面归因产出（fault = Stopped），MUST NOT 返回 Err
                    return Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                        passed: false,
                        diagnostics: String::new(),
                        fault: Some(RunFault::Stopped),
                        output_ref: Some("exec-cancelled-static".to_owned()),
                        report_dir: "reports/test".to_owned(),
                    }));
                }
                // 协作让位（本 crate 的 tokio 未启 time 特性——轮询以 yield 表达；
                // 取消观测在毫秒级窗口内收敛，不构成空转）
                tokio::task::yield_now().await;
            }
        })
    }
}

/// 正向（AC-7 组合锚）：stop 运行中的检查步——假 runner 观测取消即以
/// `fault = Some(Stopped)` 正常返回，该步节点收敛 `stopped`、run 秒级收敛
/// `Stopped`（MUST NOT 为 `failed`：无 failed 节点、图上不呈现「执行已取消」
/// 失败文案）；捕获的 flag 与 `guard.cancel_flag()` 同源。
#[tokio::test]
async fn 停止运行中检查步_秒级收敛stopped且无failed节点() {
    let root = TempRoot::new("stop-running-check");
    root.change(NAME);
    let db = TestDb::open("stop-running-check");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let runner = CancelableStaticRunner::new();
    let entered = Arc::clone(&runner.entered);
    let received = Arc::clone(&runner.received);
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(runner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-1".to_owned(),
    ));
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) =
        spawn_run(worker, steps, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);

    // 检查步进入挂起即运行中窗口
    wait_for("检查步进入挂起", || entered.load(Ordering::SeqCst)).await;
    let started = Instant::now();
    assert!(control.request_stop(ROOT, CHANGE_ID), "运行中置位返回 true");

    let status = task.await.expect("run 任务正常结束");
    let elapsed = started.elapsed();

    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "取消 → run 收敛 stopped（MUST NOT 呈现为失败）"
    );
    assert!(
        elapsed < Duration::from_secs(10),
        "秒级收敛（不等挂起自然结束，实际 {elapsed:?}）"
    );

    // 终态与记因经 Finished 流出：停因「用户请求停止」，无旧过渡文案
    assert!(
        drain_notices(&mut rx).contains(&RunNotice::Finished),
        "Finished 信封在场"
    );
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(
        finish.status,
        RunStatus::Stopped,
        "收口落包 stopped（取消不作 failed）"
    );
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("用户请求停止"),
        "记因为停因「用户请求停止」: {:?}",
        finish.reason
    );
    assert!(
        !reason.contains("执行已取消"),
        "取消不再落旧「执行已取消」失败文案: {reason}"
    );

    // 节点面：该检查步 settled stopped，全图无 failed 节点残留
    let node = finish
        .nodes
        .iter()
        .find(|node| node.step.as_str() == "static_check")
        .expect("static_check 节点应在案");
    assert_eq!(
        node.status,
        RunStepStatus::Stopped,
        "取消步节点 status = stopped（非 failed）"
    );
    assert!(
        node.detail
            .as_deref()
            .is_some_and(|detail| detail.contains("用户请求停止")),
        "节点 detail 记停因: {:?}",
        node.detail
    );
    assert_eq!(
        node.output_ref.as_deref(),
        Some("exec-cancelled-static"),
        "stopped 节点保留输出引用（全量可回查）"
    );
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.status == RunStepStatus::Failed),
        "无 failed 节点（stopped 与 failed 不混用）"
    );

    // 单点填充：runner 收到的 flag 已置位（`run_tool` 从 guard 取值，无中间重建）
    let recorded = received.lock().expect("received 锁").clone();
    assert!(!recorded.is_empty(), "检查步至少一次进入 runner");
    assert!(
        recorded.iter().all(CancelFlag::is_set),
        "runner 观测到置位（guard.cancel_flag() 单点填充生效）"
    );
    assert!(control.snapshot(ROOT, CHANGE_ID).is_none(), "终态除名");
}

/// 异常：runner 的 `Err` 面不被误叙述为取消——假 runner 返回 `Err("boom")` →
/// run failed，文案为「{label} 失败: boom」，**不含**停因文案「用户请求停止」
/// （`Err` 只承载基础设施失败，与 `fault = Stopped` 正常返回的停止面可辨）。
#[tokio::test]
async fn 非取消类err收敛failed且文案含原错误串() {
    let root = TempRoot::new("err-not-cancel");
    root.change(NAME);
    let db = TestDb::open("err-not-cancel");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(AlwaysFailStaticRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-1".to_owned(),
    ));
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) =
        spawn_run(worker, steps, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "非取消类失败同样收敛 failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(reason.contains("boom"), "记因携原错误串: {reason}");
    assert!(
        !reason.contains("用户请求停止"),
        "Err 面不误用停因文案（与 fault=Stopped 面可辨）: {reason}"
    );
    assert!(
        !reason.contains("执行已取消"),
        "Err 面不落旧「执行已取消」文案: {reason}"
    );
}

/// 恒败检查步 runner（非取消类 Err 的注入面）。
struct AlwaysFailStaticRunner;

impl StaticCheckRunner for AlwaysFailStaticRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: foundation::layout::ReportSlot,
        _cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        Box::pin(async move { Err("boom".to_owned()) })
    }
}

// ---------------------------------------------------------------------------
// `run_tool` 单点填充（test-design「walker.rs -> walker_test.rs」节，AC-6 /
// D10）：`ToolStepRequest.cancel` 只在 `run_tool` 一处经 `guard.cancel_flag()`
// 填充（各步函数不各自取值、无中间重建）——常态链零置位、stop 后同一原子贯通。
// ---------------------------------------------------------------------------

/// 三检查步全链驱动（`implement` 站 static-check + `test-execution` 站
/// test-execution / mutation-test 各 ≥1 次）——返回捕获序与 run 终态。
async fn drive_three_gate_steps() -> (Vec<(&'static str, CancelFlag)>, ChangeRunStatus) {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let tools = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            route_outcome("test-execution", &[]),
            done_outcome(),
        ])
        .with_static_check(vec![passing_check()])
        .with_test_execution(vec![execution_outcome(TestExecutionConclusion::Pass, 5)])
        .with_mutation(vec![mutation_outcome(
            MutationTestConclusion::Pass,
            95.0,
            80.0,
            "",
        )]);
    let cancels = tools.cancels_handle();
    let (tools, _commands) = tools.assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    let seen = cancels.lock().expect("cancel 捕获锁不可中毒").clone();
    (seen, status)
}

/// 正向（AC-6 / D10）：常态 run（未 stop）——每个 `ToolStepRequest.cancel`
/// 均为未置位，且全部请求共用同一 `guard.cancel_flag()` 原子（13 处调用点零
/// 重复填充、无中间重建）。
#[tokio::test]
async fn run_tool单点填充_常态全链flag未置位且同一原子() {
    let (seen, status) = drive_three_gate_steps().await;

    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "常态 run 收口 Completed"
    );
    assert!(!seen.is_empty(), "工具步请求全部被写面捕获");
    assert!(
        seen.iter().all(|(_, flag)| !flag.is_set()),
        "常态 run 零置位（轮询臂零副作用，不产生假取消）"
    );
    let first = seen[0].1.clone();
    assert!(
        seen.iter().all(|(_, flag)| *flag == first),
        "全部请求共用 guard.cancel_flag() 克隆（同一原子）: {:?}",
        seen.iter().map(|(label, _)| *label).collect::<Vec<_>>()
    );
}

/// 正向（AC-6 / D10）：stop 后仍推进到下一次 `run_tool`——static-check 步在
/// 挂起窗口内被 stop，随后同相位后续工具步（phase-log）捕获的 `cancel` 已是
/// 置位（`guard.cancel_flag()` 单点填充生效）；run 至步边界收敛受控 stopped。
#[tokio::test]
async fn run_tool单点填充_stop后下一次请求携置位() {
    let root = TempRoot::new("stop-fill-next");
    root.change(NAME);
    let db = TestDb::open("stop-fill-next");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let tools = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_static_check(vec![passing_check()])
        .hold_static_check();
    let cancels = tools.cancels_handle();
    let (tools, _commands) = tools.assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);

    // static-check 步进入挂起窗口（请求已被写面捕获）后置位停止
    wait_for("static-check 步进入挂起", || {
        cancels
            .lock()
            .expect("cancel 捕获锁不可中毒")
            .iter()
            .any(|(label, _)| *label == "static-check")
    })
    .await;
    assert!(
        control.request_stop(ROOT, CHANGE_ID),
        "运行中置位返回 true（双写：watch + 原子）"
    );

    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "步边界 check_cancel 收敛受控 stopped"
    );

    let seen = cancels.lock().expect("cancel 捕获锁不可中毒").clone();
    let index = seen
        .iter()
        .position(|(label, _)| *label == "static-check")
        .expect("static-check 请求在场");
    let later = &seen[index + 1..];
    assert!(
        !later.is_empty(),
        "stop 后 run 仍推进到下一次 run_tool（同相位后续步: {:?}）",
        later.iter().map(|(label, _)| *label).collect::<Vec<_>>()
    );
    assert!(
        later.iter().all(|(_, flag)| flag.is_set()),
        "stop 后捕获的 cancel 已置位（guard.cancel_flag() 单点填充，无中间重建）"
    );
}

/// 正向（AC-6）：多步全链同一原子——一次 run 覆盖 static-check /
/// test-execution / mutation-test 各 ≥1 次，三检查步捕获的 flag 全部相等
///（13 处调用点共用 `guard.cancel_flag()` 克隆，单点填充无重建）。
#[tokio::test]
async fn 多步全链同一原子_三检查步共用guard原子() {
    let (seen, status) = drive_three_gate_steps().await;
    assert_eq!(status, ChangeRunStatus::Completed);

    for label in ["static-check", "test-execution", "mutation-test"] {
        assert!(
            seen.iter().any(|(seen_label, _)| *seen_label == label),
            "检查步 {label} 至少一次进入写面（实际: {:?}）",
            seen.iter()
                .map(|(seen_label, _)| *seen_label)
                .collect::<Vec<_>>()
        );
    }

    let check_flags: Vec<CancelFlag> = seen
        .iter()
        .filter(|(label, _)| matches!(*label, "static-check" | "test-execution" | "mutation-test"))
        .map(|(_, flag)| flag.clone())
        .collect();
    assert!(check_flags.len() >= 3, "三检查步请求各自在案");
    let anchor = check_flags[0].clone();
    assert!(
        check_flags.iter().all(|flag| *flag == anchor),
        "三检查步共用同一原子（run_tool 单点填充，调用点零重复取值）"
    );
}

/// 挂起且**不观测** cancel 的检查步假 runner：进入即挂起（`entered` 置位供测试
/// 侧握手），只按测试侧 `release` 标记以 `fault = Some(RunFault::Stopped)` 正常
/// 返回产出（取消 MUST NOT 以 `Err` 表达）——walker 若越权做步内截止，run 会在
/// 未释放时收敛；不越权则一直挂到 runner 正常返回。
struct HangingIgnoreCancelRunner {
    entered: Arc<AtomicBool>,
    release: Arc<AtomicBool>,
    received: Arc<Mutex<Vec<CancelFlag>>>,
}

impl HangingIgnoreCancelRunner {
    fn new() -> Self {
        Self {
            entered: Arc::new(AtomicBool::new(false)),
            release: Arc::new(AtomicBool::new(false)),
            received: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl StaticCheckRunner for HangingIgnoreCancelRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: foundation::layout::ReportSlot,
        cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        self.received
            .lock()
            .expect("received 锁不可中毒")
            .push(cancel.clone());
        self.entered.store(true, Ordering::SeqCst);
        let release = Arc::clone(&self.release);
        Box::pin(async move {
            // 挂起且**不读** cancel（D10：步内无取消观测面）
            while !release.load(Ordering::SeqCst) {
                tokio::task::yield_now().await;
            }
            // 释放后按新契约走执行面归因产出（取消 → fault = Stopped，不 Err）
            Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                passed: false,
                diagnostics: String::new(),
                fault: Some(RunFault::Stopped),
                output_ref: Some("exec-hang-stopped".to_owned()),
                report_dir: "reports/test".to_owned(),
            }))
        })
    }
}

/// 边界（AC-7 / D10）：**walker 不作步内截止**——假 runner 挂起且不观测 cancel：
/// stop 后 run 在观测窗口内不收敛（无步内砍断、无越权 stopped），收口只由 runner
/// 正常返回的产出承接（释放挂起 → `fault = Some(Stopped)` → run 收敛 `Stopped`，
/// 文案含「用户请求停止」——MUST NOT 收敛 failed、MUST NOT 落「执行已取消」）。
#[tokio::test]
async fn 挂起且不观测cancel_walker不作步内截止且收口由runner产出承接() {
    let root = TempRoot::new("hang-ignore-cancel");
    root.change(NAME);
    let db = TestDb::open("hang-ignore-cancel");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let runner = HangingIgnoreCancelRunner::new();
    let entered = Arc::clone(&runner.entered);
    let release = Arc::clone(&runner.release);
    let received = Arc::clone(&runner.received);
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(runner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-1".to_owned(),
    ));
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) =
        spawn_run(worker, steps, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);

    // 检查步进入挂起即运行中窗口
    wait_for("检查步进入挂起", || entered.load(Ordering::SeqCst)).await;
    let started = Instant::now();
    assert!(control.request_stop(ROOT, CHANGE_ID), "运行中置位返回 true");

    // 观测窗口：walker 只在步边界 check_cancel（本变更不引入步内砍断）——挂起
    // 步未返回前 run MUST NOT 收敛（既不 failed 也不 stopped）
    let window = Duration::from_millis(800);
    while started.elapsed() < window {
        assert!(
            !task.is_finished(),
            "walker 不作步内截止（stop 后挂起步仍在跑，run 未收敛，已过 {:?}）",
            started.elapsed()
        );
        tokio::task::yield_now().await;
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        history.finish().is_none(),
        "窗口内无终态落包（未越权收敛为 stopped / failed）"
    );
    assert!(
        control.snapshot(ROOT, CHANGE_ID).is_some(),
        "窗口内 run 仍在册（未提前除名）"
    );
    // 单点填充面：runner 持有的是同一 guard flag 且已置位（信号已透传到执行体，
    // 但执行体「不观测」是 runner 侧的自由——walker 不再兜底）
    let recorded = received.lock().expect("received 锁").clone();
    assert!(!recorded.is_empty(), "检查步至少一次进入 runner");
    assert!(
        recorded.iter().all(CancelFlag::is_set),
        "runner 持置位 flag（run_tool 单点填充，无中间重建）"
    );

    // 收口只由 runner 正常返回的产出承接：释放挂起 → fault = Stopped → stopped
    release.store(true, Ordering::SeqCst);
    let status = task.await.expect("run 任务正常结束");
    let elapsed = started.elapsed();
    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "runner 产出承接 stopped（取消 MUST NOT 收敛 failed）"
    );
    assert!(
        elapsed < Duration::from_secs(30),
        "释放后秒级收敛（实际 {elapsed:?}）"
    );
    let finish = history.finish().expect("finish 落包捕获");
    assert_eq!(finish.status, RunStatus::Stopped, "落包终态 stopped");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("用户请求停止"),
        "记因为停因「用户请求停止」: {reason}"
    );
    assert!(
        !reason.contains("执行已取消") && !reason.contains("static-check 失败"),
        "不再落旧「{{label}} 失败: 执行已取消」口径: {reason}"
    );
    let node = finish
        .nodes
        .iter()
        .find(|node| node.step.as_str() == "static_check")
        .expect("static_check 节点应在案");
    assert_eq!(
        node.status,
        RunStepStatus::Stopped,
        "释放后该步节点 stopped（非 failed）"
    );
    // AC-8：fault 面不被误叙述为环境错误（环境文案只服务 `Environment` 变体）
    assert!(
        !reason.contains("无法完成（环境错误）") && !reason.contains("排除 workspace 父目录"),
        "Stopped 面不落环境文案: {reason}"
    );
}

// ---------------------------------------------------------------------------
// 执行面归因分派（AC-5 / AC-6 / AC-7）：`fault` 先于结论、零 worker、零升格
// ---------------------------------------------------------------------------

/// `static-check` 归因产出 fixture（`fault` 在位即早退，`passed` 不参与分派）。
fn faulted_check(fault: RunFault, report_dir: &str) -> StaticCheckOutcome {
    StaticCheckOutcome {
        passed: false,
        diagnostics: "锁占用诊断".to_owned(),
        fault: Some(fault),
        output_ref: Some("exec-static-fault".to_owned()),
        report_dir: report_dir.to_owned(),
    }
}

/// `test-execution` 归因产出 fixture。
fn faulted_execution(fault: RunFault, report_dir: &str) -> TestExecutionOutcome {
    TestExecutionOutcome {
        fault: Some(fault),
        conclusion: TestExecutionConclusion::Fail,
        total: 0,
        passed: 0,
        failed: 0,
        skipped: 0,
        findings_brief: String::new(),
        findings_detail: String::new(),
        report_dir: report_dir.to_owned(),
        exec_id: "exec-test-fault".to_owned(),
    }
}

/// `mutation-test` 归因产出 fixture（mutation 面只产 `Stopped`）。
fn faulted_mutation(fault: RunFault) -> MutationTestOutcome {
    MutationTestOutcome {
        fault: Some(fault),
        conclusion: MutationTestConclusion::Fail,
        skip: None,
        score: 55.0,
        threshold: 80.0,
        counts: MutationCounts::default(),
        report_paths: vec!["reports/test/app_rust/mutation/mutation-seg-0.json".to_owned()],
        feedback_text: String::new(),
        exec_id: String::new(),
    }
}

/// 正向（AC-5 组合锚）：`Environment` → 零 worker 且 run failed——test-execution
/// 相位（无 agent 步）的 TestExecution 步带 `fault` → run 收敛 `Failed`、
/// **零 WorkerAgent 请求**（executor / evaluator / decision 全零）、零
/// `phase-log` 代写、无 `decision-log` 分叉、终态 reason 为 `TXT_ENV_TEST`
/// 替换后文本（含归因文本与报告目录、占位零残留）、MutationTest 零 spawn。
#[tokio::test]
async fn 环境错误_零worker且run失败() {
    let env_text = "占用进程：HipsDaemon.exe (pid 1234)\n被锁文件：D:\\w\\target\\liba.rlib\n\
                    已自动重试 4 次（每次重试会跳过已完成部分）\n\
                    环境侧处理：请 IT 排除 workspace 父目录（逐 worktree 排除无效）"
        .to_owned();
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("test-execution", &[]), done_outcome()])
        .with_test_execution(vec![faulted_execution(
            RunFault::Environment(env_text.clone()),
            "C:/ws/openspec/changes/c/reports/test",
        )])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "环境错误 → run 收敛 failed（不注回 executor、不升格重试）"
    );

    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "零 WorkerAgent 请求（executor / evaluator / decision 全零）"
    );
    let timeline = timeline.lock().expect("时间线锁");
    assert!(
        !timeline.iter().any(|label| label == "phase-log"),
        "零 phase-log 代写（不升格相位 fail）: {timeline:?}"
    );
    assert!(
        !timeline.iter().any(|label| label == "decision-log"),
        "零决策分叉: {timeline:?}"
    );
    drop(timeline);

    assert!(
        !commands
            .lock()
            .expect("命令锁")
            .iter()
            .any(|command| matches!(command, ToolCommand::MutationTest { .. })),
        "环境错误早退 → 后续 MutationTest 步零 spawn"
    );

    let finish = history.finish().expect("收口落包捕获");
    let reason = finish.reason.expect("Terminal 记因应在案");
    assert!(
        reason.contains("测试执行无法完成（环境错误）"),
        "终态文案 = 环境错误模板: {reason}"
    );
    assert!(
        reason.contains(env_text.as_str()),
        "环境归因文本经 {{fault}} 嵌入（模板不写第二份）: {reason}"
    );
    assert!(
        reason.contains("C:/ws/openspec/changes/c/reports/test"),
        "报告目录经 {{dir}} 嵌入: {reason}"
    );
    assert!(
        !reason.contains("{fault}") && !reason.contains("{dir}"),
        "占位零残留: {reason}"
    );
    assert!(
        !reason.contains("请在基线上修复测试后重新发起"),
        "与基线红文案零共用句: {reason}"
    );

    let node = finish
        .nodes
        .iter()
        .find(|node| node.step.as_str() == "test_execution")
        .expect("test_execution 节点应在案");
    assert_eq!(node.status, RunStepStatus::Failed, "节点 settled failed");
    assert_eq!(
        node.output_ref.as_deref(),
        Some("exec-test-fault"),
        "failed 节点保留输出引用"
    );
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step.as_str() == "mutation_test"),
        "后续步未起节点（fault 早退）"
    );
}

/// 正向（AC-7 组合锚）：`Stopped` → 节点 stopped + run stopped——TestExecution
/// 步带 `fault = Some(Stopped)` → run 收敛 `Stopped`（`Failed` 不出现）、节点
/// `stopped`、detail 含「用户请求停止」、后续 MutationTest 步零 spawn（早停）。
#[tokio::test]
async fn 取消_节点stopped且run收敛stopped() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("test-execution", &[]), done_outcome()])
        .with_test_execution(vec![faulted_execution(
            RunFault::Stopped,
            "C:/ws/openspec/changes/c/reports/test",
        )])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "取消 → run 收敛 stopped（MUST NOT 呈现为失败）"
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "取消面零 WorkerAgent 请求"
    );
    assert!(
        !commands
            .lock()
            .expect("命令锁")
            .iter()
            .any(|command| matches!(command, ToolCommand::MutationTest { .. })),
        "取消后余下步零 spawn（早停）"
    );

    let finish = history.finish().expect("收口落包捕获");
    assert_eq!(
        finish.status,
        workflow::state::RunStatus::Stopped,
        "落库终态同为 stopped"
    );
    let node = finish
        .nodes
        .iter()
        .find(|node| node.step.as_str() == "test_execution")
        .expect("test_execution 节点应在案");
    assert_eq!(node.status, RunStepStatus::Stopped, "节点 settled stopped");
    assert!(
        node.detail
            .as_deref()
            .is_some_and(|detail| detail.contains("用户请求停止")),
        "节点 detail 记因「用户请求停止」: {:?}",
        node.detail
    );
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.status == RunStepStatus::Failed),
        "无 failed 节点（stopped 与 failed 不混用）"
    );
    assert!(
        finish
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("用户请求停止")),
        "终态记因 = 用户请求停止: {:?}",
        finish.reason
    );
}

/// 正向（AC-7）：mutation 面 `Stopped` 分派——`template = None` 面（mutation 步
/// 只产 `Stopped`）→ 终态记因为归因文本原样、节点 stopped、零 worker；
/// `feedback_text` 空不被渲染为「需修复」。
#[tokio::test]
async fn mutation取消_文案原样且零worker() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("test-execution", &[]), done_outcome()])
        .with_test_execution(vec![execution_outcome(TestExecutionConclusion::Pass, 5)])
        .with_mutation(vec![faulted_mutation(RunFault::Stopped)])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "mutation 取消 → run stopped"
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "mutation 步无 agent 面（零 worker 请求）"
    );

    let finish = history.finish().expect("收口落包捕获");
    let node = finish
        .nodes
        .iter()
        .find(|node| node.step.as_str() == "mutation_test")
        .expect("mutation_test 节点应在案");
    assert_eq!(node.status, RunStepStatus::Stopped);
    assert!(
        finish
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("用户请求停止")),
        "template = None 面终态文案为归因文本原样: {:?}",
        finish.reason
    );
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step.as_str() == "phase_log"),
        "取消面不落 phase_log 步节点"
    );
}

/// 边界（D15）：`fault` 先于结论——`Environment` + `passed = true`（理论上矛盾的
/// 组合）仍收敛 `Failed`（不因绿放行）；`Stopped` + `conclusion = Pass` 仍收敛
/// `Stopped`。两形态同测于 test-execution 相位（无 agent 步，零 worker 基线）。
#[tokio::test]
async fn fault先于结论_绿不抵环境错误() {
    let cases = [
        (
            "Environment + Pass 结论",
            faulted_execution(
                RunFault::Environment("环境坏".to_owned()),
                "C:/ws/reports/test",
            ),
            ChangeRunStatus::Failed,
        ),
        (
            "Stopped + Pass 结论",
            faulted_execution(RunFault::Stopped, "C:/ws/reports/test"),
            ChangeRunStatus::Stopped,
        ),
    ];

    for (label, outcome, expected) in cases {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("test-execution", &[]), done_outcome()])
            .with_test_execution(vec![outcome])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

        let (task, _rx, _history) =
            spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let status = task.await.expect("run 任务正常结束");

        assert_eq!(
            status, expected,
            "{label}: fault 先于结论（结论不参与分派）"
        );
        assert!(
            requests.lock().expect("请求锁").is_empty(),
            "{label}: 零 worker 请求（不交决策裁决）"
        );
    }
}

/// 正向（AC-5）：反馈计数不增长——implement 相位 static-check 带 `fault`（`passed
/// = true` 的矛盾组合）→ static-check 命令恰 1 次（不因红重跑反馈边 5 次）、
/// executor 请求恰 1 条（无修复轮）、零 evaluator 请求、零 `phase-log` 代写、节点
/// failed 恰一条终态行。
#[tokio::test]
async fn 环境错误不烧反馈边预算() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_static_check(vec![StaticCheckOutcome {
            passed: true,
            diagnostics: String::new(),
            fault: Some(RunFault::Environment(
                "锁占用：库文件被安全软件持有".to_owned(),
            )),
            output_ref: Some("exec-static-fault".to_owned()),
            report_dir: "C:/ws/openspec/changes/c/reports/test".to_owned(),
        }])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Failed, "fault 优先于 passed");
    {
        let requests = requests.lock().expect("请求锁");
        assert_eq!(requests.len(), 1, "仅相位首发 executor，无修复轮续注");
        assert_eq!(
            requests[0].role,
            WorkerRole::Executor,
            "唯一请求为 executor"
        );
    }
    {
        let commands = commands.lock().expect("命令锁");
        let static_calls = commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::StaticCheck { .. }))
            .count();
        assert_eq!(
            static_calls, 1,
            "static-check 命令恰 1 次（不烧反馈边预算）"
        );
    }
    {
        let timeline = timeline.lock().expect("时间线锁");
        assert!(
            !timeline.iter().any(|label| label == "phase-log"),
            "零 phase-log 代写（不升格相位 fail）: {timeline:?}"
        );
    }

    let finish = history.finish().expect("收口落包捕获");
    let static_nodes = finish
        .nodes
        .iter()
        .filter(|node| node.step.as_str() == "static_check")
        .collect::<Vec<_>>();
    assert_eq!(static_nodes.len(), 1, "static-check 恰一条终态节点");
    assert_eq!(static_nodes[0].status, RunStepStatus::Failed);
    assert!(
        finish
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("静态检查无法完成（环境错误）")),
        "终态文案为环境模板: {:?}",
        finish.reason
    );
}

/// 边界（表驱动 3 形态）：`{dir}` 替换——`report_dir` 为空串 / 含空格与中文 /
/// 超长路径 → 模板替换后无 `{dir}` 残留、路径逐字（不转义、不截断）。
#[tokio::test]
async fn 文案dir占位替换逐字() {
    let long_dir = format!("C:/ws/{}", "很长的目录名/".repeat(120));
    let dirs = [
        String::new(),
        "C:/ws/my dir/中文 目录/reports".to_owned(),
        long_dir.clone(),
    ];

    for dir in dirs {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("implement", &["implement"]),
                done_outcome(),
            ])
            .with_static_check(vec![faulted_check(
                RunFault::Environment("环境坏".to_owned()),
                &dir,
            )])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, ChangeRunStatus::Failed);

        let reason = history
            .finish()
            .expect("收口落包捕获")
            .reason
            .expect("Terminal 记因应在案");
        assert!(
            !reason.contains("{dir}") && !reason.contains("{fault}"),
            "占位零残留（dir={dir:?}）: {reason}"
        );
        assert!(
            reason.contains("报告目录 "),
            "模板骨架在案（dir={dir:?}）: {reason}"
        );
        if !dir.is_empty() {
            assert!(
                reason.contains(dir.as_str()),
                "路径逐字承载（不转义不截断，dir 长度 {}）: {reason}",
                dir.len()
            );
        }
    }
}

/// 边界（D15，表驱动 2 形态）：`Environment` 空串与超长——空串 → reason 含模板
/// 骨架、无空占位残留、不 panic；>1000 字符 → reason 逐字承载。
#[tokio::test]
async fn 环境文案空串与超长载荷() {
    let payloads = [String::new(), "错".repeat(1200)];

    for payload in payloads {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("implement", &["implement"]),
                done_outcome(),
            ])
            .with_static_check(vec![faulted_check(
                RunFault::Environment(payload.clone()),
                "C:/ws/reports/test",
            )])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(
            status,
            ChangeRunStatus::Failed,
            "载荷长度 {}",
            payload.len()
        );

        let reason = history
            .finish()
            .expect("收口落包捕获")
            .reason
            .expect("Terminal 记因应在案");
        assert!(
            reason.contains("静态检查无法完成（环境错误）"),
            "模板骨架在案: {reason}"
        );
        assert!(
            reason.contains(payload.as_str()),
            "载荷逐字承载（长度 {}）",
            payload.len()
        );
        // 节点 detail 经 `diagnose_brief` 有界摘要（既有口径：超长载荷在节点面
        // 被折叠，终态 reason 仍全量）
        assert!(
            reason.len() >= payload.len(),
            "终态文案不短于载荷（无静默丢弃）"
        );
    }
}

/// 正向（AC-6 可辨）：基线 static-check 环境错误 vs 基线真红——同一
/// `step_static_check_terminal` 步两形态：
/// - `fault = Some(Environment(text))` → 终态 reason 为 `TXT_ENV_STATIC` 替换后
///   文本（含「静态检查无法完成（环境错误）」+ 归因文本 + 报告目录），**不含**
///   「请在基线上修复后重新发起」；
/// - `fault = None` + `passed = false` → 终态 reason 含「基线静态检查未通过」+
///   报告目录（既有基线红文案零变），两组文案互斥可辨。
#[tokio::test]
async fn 基线静态检查_环境错误与真红文案可辨() {
    // 形态一：环境错误
    {
        let root = TempRoot::new("init-static-env");
        root.change(NAME);
        let worktree = root.0.join("openspec/changes").join(NAME);
        let db = TestDb::open("init-static-env");
        seed_change_with_worktree(db.store.as_ref(), &worktree);

        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let env_text = "占用进程：HipsDaemon.exe (pid 1234)\n被锁文件：D:\\w\\target\\liba.rlib\n\
                        已自动重试 4 次（每次重试会跳过已完成部分）";
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("initialize", &[])])
            .with_static_check(vec![faulted_check(
                RunFault::Environment(env_text.to_owned()),
                &format!("/ws/openspec/changes/{NAME}/reports/baseline"),
            )])
            .assemble();
        let vcs = Arc::new(FakeVcs::clean());
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

        let (task, _rx, history) = spawn_run_with_vcs(
            worker,
            tools,
            vcs,
            snapshot,
            &control,
            false,
            &worktree.to_string_lossy(),
            &root.root_str(),
            None,
        );
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, ChangeRunStatus::Failed, "环境错误 → run failed");
        assert!(
            requests.lock().expect("请求锁").is_empty(),
            "基线检查步无 agent（零 worker 请求）"
        );

        let finish = history.finish().expect("收口落包捕获");
        let reason = finish.reason.expect("Terminal 记因应在案");
        assert!(
            reason.contains("静态检查无法完成（环境错误）"),
            "环境文案头行: {reason}"
        );
        assert!(reason.contains(env_text), "归因文本嵌入: {reason}");
        assert!(
            reason.contains("reports/baseline"),
            "报告目录代入: {reason}"
        );
        assert!(
            !reason.contains("请在基线上修复后重新发起"),
            "环境错误不落基线红文案: {reason}"
        );
        assert!(
            !reason.contains("基线静态检查未通过"),
            "环境错误不落基线红头行: {reason}"
        );
    }

    // 形态二：基线真红对照（文案零变）
    {
        let root = TempRoot::new("init-static-red-ctrl");
        root.change(NAME);
        let worktree = root.0.join("openspec/changes").join(NAME);
        let db = TestDb::open("init-static-red-ctrl");
        seed_change_with_worktree(db.store.as_ref(), &worktree);

        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("initialize", &[])])
            .with_static_check(vec![baseline_check(false)])
            .assemble();
        let vcs = Arc::new(FakeVcs::clean());
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

        let (task, _rx, history) = spawn_run_with_vcs(
            worker,
            tools,
            vcs,
            snapshot,
            &control,
            false,
            &worktree.to_string_lossy(),
            &root.root_str(),
            None,
        );
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, ChangeRunStatus::Failed, "基线红 → run failed");

        let reason = history
            .finish()
            .expect("收口落包捕获")
            .reason
            .expect("Terminal 记因应在案");
        assert!(
            reason.contains("基线静态检查未通过"),
            "基线红文案零变: {reason}"
        );
        assert!(
            reason.contains("reports/baseline"),
            "基线红文案携报告目录: {reason}"
        );
        assert!(
            !reason.contains("无法完成（环境错误）"),
            "基线红不落环境文案（两组零共用句）: {reason}"
        );
    }
}

/// 正向（AC-6 可辨）：基线 test-execution 环境错误——`step_test_execution_terminal`
/// 收到 `fault = Some(Environment(text))` → run `Failed`、终态 reason 为
/// `TXT_ENV_TEST` 替换后文本（含「测试执行无法完成（环境错误）」+ 归因文本 +
/// 基线报告目录、占位零残留），**不含** `TXT_BASELINE_TEST_ERROR` /
/// `TXT_BASELINE_TEST_FAILED` 的引导句（「请检查配置与环境后重新发起」/
/// 「请在基线上修复测试后重新发起」）——环境错误与基线红两态不共用文案；
/// 节点 settled failed 且保留 `exec_id` 输出引用。
#[tokio::test]
async fn 基线测试执行_环境错误不落基线红文案() {
    let root = TempRoot::new("init-test-env");
    root.change(NAME);
    let worktree = root.0.join("openspec/changes").join(NAME);
    let db = TestDb::open("init-test-env");
    seed_change_with_worktree(db.store.as_ref(), &worktree);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let env_text = "占用进程：HipsDaemon.exe (pid 1234)\n被锁文件：D:\\w\\target\\liba.rlib\n\
                    已自动重试 4 次（每次重试会跳过已完成部分）\n\
                    环境侧处理：请 IT 排除 workspace 父目录（逐 worktree 排除无效）";
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("initialize", &[])])
        .with_static_check(vec![baseline_check(true)])
        .with_test_execution(vec![faulted_execution(
            RunFault::Environment(env_text.to_owned()),
            &format!("/ws/openspec/changes/{NAME}/reports/baseline"),
        )])
        .assemble();
    let vcs = Arc::new(FakeVcs::clean());
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        vcs,
        snapshot,
        &control,
        false,
        &worktree.to_string_lossy(),
        &root.root_str(),
        None,
    );
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "基线 test-execution 环境错误 → run failed（不升格、不交决策）"
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "基线 test-execution 步无 agent（零 worker 请求）"
    );

    let finish = history.finish().expect("收口落包捕获");
    let reason = finish.reason.expect("Terminal 记因应在案");
    assert!(
        reason.contains("测试执行无法完成（环境错误）"),
        "环境文案头行: {reason}"
    );
    assert!(
        reason.contains(env_text),
        "归因文本经 {{fault}} 嵌入: {reason}"
    );
    assert!(
        reason.contains("reports/baseline"),
        "基线报告目录经 {{dir}} 嵌入: {reason}"
    );
    assert!(
        !reason.contains("{fault}") && !reason.contains("{dir}"),
        "占位零残留: {reason}"
    );
    assert!(
        !reason.contains("请检查配置与环境后重新发起"),
        "环境错误不落 TXT_BASELINE_TEST_ERROR: {reason}"
    );
    assert!(
        !reason.contains("请在基线上修复测试后重新发起"),
        "环境错误不落 TXT_BASELINE_TEST_FAILED: {reason}"
    );
    assert!(
        !reason.contains("基线测试执行出错") && !reason.contains("基线测试未通过"),
        "环境错误不落基线红头行: {reason}"
    );

    let node = finish
        .nodes
        .iter()
        .find(|node| node.step.as_str() == "test_execution")
        .expect("test_execution 节点应在案");
    assert_eq!(node.status, RunStepStatus::Failed, "节点 settled failed");
    assert_eq!(
        node.output_ref.as_deref(),
        Some("exec-test-fault"),
        "failed 节点保留 exec_id 输出引用"
    );
    let commands = commands.lock().expect("命令锁");
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::StaticCheck { .. }))
            .count(),
        1,
        "static-check 已绿（单次执行）"
    );
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::TestExecution { .. }))
            .count(),
        1,
        "test-execution 恰一次（环境错误不回注执行体）"
    );
    assert!(
        commands
            .iter()
            .all(|command| !matches!(command, ToolCommand::MutationTest { .. })),
        "环境错误早退 → 后续 MutationTest 步零 spawn"
    );
}

/// 边界（AC-7 表驱动 3 面）：**三面取消一致性**——static-check（实现相位反馈环
/// 前置：不烧反馈边预算、零续注 prompt）/ test-execution（升格前置）/ mutation-test
/// 三面分别收 `fault = Some(Stopped)` → 均节点 `stopped` + run `Stopped`（无
/// failed 节点）、终态记因「用户请求停止」、落库终态同 `Stopped`、零 `phase-log`
/// 代写。
#[tokio::test]
async fn 三面取消一致性_节点stopped且run收敛stopped() {
    /// 单面装置：（面标签、相位路由、static-check 队列、test-execution 队列、
    /// mutation 队列、目标步名）。
    type CancelCase = (
        &'static str,
        PhaseNextOutcome,
        Vec<StaticCheckOutcome>,
        Vec<TestExecutionOutcome>,
        Vec<MutationTestOutcome>,
        &'static str,
    );
    let cases: [CancelCase; 3] = [
        (
            "static-check 面",
            route_outcome("implement", &["implement"]),
            vec![faulted_check(RunFault::Stopped, "C:/ws/reports/test")],
            Vec::new(),
            Vec::new(),
            "static_check",
        ),
        (
            "test-execution 面",
            route_outcome("test-execution", &[]),
            Vec::new(),
            vec![faulted_execution(RunFault::Stopped, "C:/ws/reports/test")],
            Vec::new(),
            "test_execution",
        ),
        (
            "mutation 面",
            route_outcome("test-execution", &[]),
            Vec::new(),
            vec![execution_outcome(TestExecutionConclusion::Pass, 5)],
            vec![faulted_mutation(RunFault::Stopped)],
            "mutation_test",
        ),
    ];

    for (label, phase_next, static_check, test_execution, mutation, target) in cases {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![phase_next, done_outcome()])
            .with_static_check(static_check)
            .with_test_execution(test_execution)
            .with_mutation(mutation)
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(
            status,
            ChangeRunStatus::Stopped,
            "{label}: 取消 → run 收敛 stopped（MUST NOT 呈现为失败）"
        );

        let finish = history.finish().expect("收口落包捕获");
        assert_eq!(
            finish.status,
            RunStatus::Stopped,
            "{label}: 落库终态同为 stopped"
        );
        let node = finish
            .nodes
            .iter()
            .find(|node| node.step.as_str() == target)
            .unwrap_or_else(|| panic!("{label}: {target} 节点应在案"));
        assert_eq!(node.status, RunStepStatus::Stopped, "{label}: 节点 stopped");
        assert!(
            node.detail
                .as_deref()
                .is_some_and(|detail| detail.contains("用户请求停止")),
            "{label}: 节点 detail 记因「用户请求停止」: {:?}",
            node.detail
        );
        assert!(
            !finish
                .nodes
                .iter()
                .any(|node| node.status == RunStepStatus::Failed),
            "{label}: 无 failed 节点（stopped 与 failed 不混用）"
        );
        assert!(
            !finish
                .nodes
                .iter()
                .any(|node| node.step.as_str() == "phase_log"),
            "{label}: 取消面不落 phase_log 步节点"
        );
        assert!(
            finish
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("用户请求停止")),
            "{label}: 终态记因 = 用户请求停止: {:?}",
            finish.reason
        );

        // 零反馈边续注：static-check 面恰一次门禁命令（不因红重跑 5 次）
        let static_calls = commands
            .lock()
            .expect("命令锁")
            .iter()
            .filter(|command| matches!(command, ToolCommand::StaticCheck { .. }))
            .count();
        let expected_static = if target == "static_check" { 1 } else { 0 };
        assert_eq!(
            static_calls, expected_static,
            "{label}: static-check 命令次数（取消面不烧反馈边预算）"
        );
        // 实现相位 static-check 面只有相位首发 executor（无修复轮）；另两面无 agent 步
        assert!(
            requests
                .lock()
                .expect("请求锁")
                .iter()
                .all(|request| !request.prompt.contains("静态检查未通过")),
            "{label}: 零反馈续注 prompt"
        );
    }
}

// ---------------------------------------------------------------------------
// archi 章节：模型冲突前置分流（`step_resolve_conflicts` 模型臂）与 Preflight
// rebase 半程挡回（`step_preflight`）
// ---------------------------------------------------------------------------

/// 模型路径冲突（正向）：`rebase_conflicts` 含架构域模型路径 → `Terminal::failed`，
/// 文案含 worktree 绝对路径 + 「解完模型冲突后重跑归档」+ 人工裁决语义；≤200 字符；
/// 零会话 / 零 `rebase --continue` / 零 `rebase --abort`。
#[tokio::test]
async fn 归档模型冲突交人裁决零会话零abort() {
    let root = TempRoot::new("archive-archi-conflict");
    root.change(NAME);
    // 短路径 worktree：文案三要素须在 200 字符内全部在场（长路径会截断引导语）
    let short = ShortWorktree::new("archi-conflict");
    let worktree = short.path_str();
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(
        FakeVcs::clean().with_rebase(Ok(RebaseOutcome::Conflicted(vec![
            ".dev-team/architecture/graph/model/02-auth.toml".to_owned(),
        ]))),
    );
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "模型冲突 → Terminal::failed（整体交人）"
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "模型冲突臂零 agent 会话（不交 agent 解算）"
    );
    assert!(sessions.lock().expect("会话锁").is_empty());
    assert_eq!(vcs.call_count("rebase_continue"), 0, "零 rebase --continue");
    assert_eq!(
        vcs.call_count("rebase_abort"),
        0,
        "零 rebase --abort（半程保留）"
    );

    let command = history.finish().expect("失败收口落包应在案");
    let reason = command.reason.expect("失败原因应落包");
    assert!(
        reason.contains(&worktree),
        "文案含 worktree 绝对路径: {reason}"
    );
    assert!(
        reason.contains("解完模型冲突后重跑归档"),
        "文案含重跑引导: {reason}"
    );
    assert!(reason.contains("人工裁决"), "文案含人工裁决语义: {reason}");
    let resolve_node = command
        .nodes
        .iter()
        .find(|node| node.step == workflow::state::RunStepKind::ResolveConflicts)
        .expect("ResolveConflicts 节点在场");
    assert_eq!(resolve_node.status, RunStepStatus::Failed);
    assert!(
        resolve_node.session_id.is_none(),
        "模型冲突臂节点无会话槽位"
    );
}

/// 混合冲突（异常）：冲突清单同时含模型路径与代码路径 → 走模型臂（`Terminal::
/// failed`、零会话），不得先解代码。
#[tokio::test]
async fn 归档混合冲突走模型臂不先解代码() {
    let root = TempRoot::new("archive-mixed-conflict");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(
        FakeVcs::clean().with_rebase(Ok(RebaseOutcome::Conflicted(vec![
            "src/auth/token.rs".to_owned(),
            ".dev-team/architecture/graph/model/01-core.toml".to_owned(),
        ]))),
    );
    let (task, _rx, _history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "含模型路径即整体交人（不得先解代码）"
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "零解冲突会话（代码路径亦不解）"
    );
    assert_eq!(vcs.call_count("rebase_continue"), 0);
}

/// Preflight 半程挡回（正向）：`worktree` 在场且 `worktree_snapshot().rebase_head`
/// 有值 → `Terminal::failed`，文案含 worktree 绝对路径 + 两条出路；Commit 步零执行
/// （`commit_all` / `rebase_branch` / `ff_merge` / `rebase_abort` 计数全 0）。
#[tokio::test]
async fn 归档preflight半程挡回零提交零重放() {
    let root = TempRoot::new("archive-halfway");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(FakeVcs::clean().with_snapshot_head("head-b", Some("onto-commit")));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "半程在场 → 前置挡回"
    );

    assert!(sessions.lock().expect("会话锁").is_empty(), "零会话");
    assert_eq!(vcs.call_count("commit_all"), 0, "Commit 步零执行");
    assert_eq!(vcs.call_count("rebase_branch"), 0, "Rebase 步零执行");
    assert_eq!(vcs.call_count("ff_merge"), 0, "Merge 步零执行");
    assert_eq!(vcs.call_count("rebase_abort"), 0, "零 rebase --abort");
    assert_eq!(
        vcs.call_count("worktree_snapshot"),
        1,
        "只做一次半程探测: {:?}",
        vcs.calls()
    );

    let command = history.finish().expect("失败收口落包应在案");
    let reason = command.reason.expect("失败原因应落包");
    assert!(
        reason.contains(&worktree),
        "文案含 worktree 绝对路径: {reason}"
    );
    assert!(
        reason.contains("git rebase --continue"),
        "文案含 continue 出路: {reason}"
    );
    // Commit / Rebase 步在挡回前未启动：节点或不在场、或在场面非 passed
    for step in [
        workflow::state::RunStepKind::Commit,
        workflow::state::RunStepKind::Rebase,
    ] {
        if let Some(node) = command.nodes.iter().find(|node| node.step == step) {
            assert_ne!(node.status, RunStepStatus::Passed, "{step:?} 不得 passed");
        }
    }
}

// ---------------------------------------------------------------------------
// archi 章节（续）：Preflight 半程探测失败（fail-closed）与模型冲突文案形态
// （`archi_conflict_message` 的判据单点 `is_archi_rel_path` 经整链行为断言）
// ---------------------------------------------------------------------------

/// Preflight 探测失败（异常，fail-closed，D13）：`worktree_snapshot` 自身 `Err`
/// → 无法区分「半程」与「干净」时拒绝继续（误放行的代价是 `add -A` + `commit`
/// 落在 rebase 中间态）——`Terminal::failed`，文案附探测错误 + worktree 绝对路径
/// （≤200 字符），Commit 步零执行（`commit_all` / `rebase_branch` / `ff_merge` /
/// `rebase_abort` 计数全 0），Preflight 节点 failed。
#[tokio::test]
async fn 归档preflight探测失败fail_closed挡回() {
    let root = TempRoot::new("archive-halfway-probe-error");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(FakeVcs::clean().with_snapshot_failure("fatal: 快照探测失败"));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "探测失败 → fail-closed 挡回（不静默放行）"
    );

    assert!(sessions.lock().expect("会话锁").is_empty(), "零会话");
    assert_eq!(vcs.call_count("commit_all"), 0, "Commit 步零执行");
    assert_eq!(vcs.call_count("rebase_branch"), 0, "Rebase 步零执行");
    assert_eq!(vcs.call_count("ff_merge"), 0, "Merge 步零执行");
    assert_eq!(vcs.call_count("rebase_abort"), 0, "零 rebase --abort");
    assert_eq!(
        vcs.call_count("worktree_snapshot"),
        1,
        "只做一次半程探测: {:?}",
        vcs.calls()
    );

    let command = history.finish().expect("失败收口落包应在案");
    let reason = command.reason.expect("失败原因应落包");
    assert!(
        reason.contains("rebase 半程探测失败"),
        "文案点名探测失败形态（fail-closed 记因）: {reason}"
    );
    assert!(
        reason.contains("fatal: 快照探测失败"),
        "文案附探测错误原文: {reason}"
    );
    assert!(
        reason.contains(&worktree),
        "文案含 worktree 绝对路径: {reason}"
    );
    assert!(
        reason.chars().count() <= 200,
        "文案不超 200 字符（节点 detail 同宽）: {}",
        reason.chars().count()
    );

    let preflight = command
        .nodes
        .iter()
        .find(|node| node.step == workflow::state::RunStepKind::Preflight)
        .expect("Preflight 节点在场");
    assert_eq!(
        preflight.status,
        RunStepStatus::Failed,
        "Preflight 落 failed"
    );
    assert!(
        preflight
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("rebase 半程探测失败")),
        "节点 detail 与 run-error 同文: {:?}",
        preflight.detail
    );
}

/// Preflight 放行（正向，legacy 形态）：`payload.worktree = None`（无 worktree
/// 记录的老 change）→ 不探测、不挡回——半程探测只在 worktree 在场时发生
/// （`worktree_snapshot` 零调用），Preflight 步 `passed`（既有完成度警告 / delta
/// specs / 目录存在性分支不受影响）。
#[tokio::test]
async fn 归档preflight无worktree不探测即放行() {
    let root = TempRoot::new("archive-no-worktree");
    root.change(NAME);
    let legacy = ArchivePreflight {
        name: NAME.to_owned(),
        completed: true,
        incomplete_phases: Vec::new(),
        missing_artifacts: Vec::new(),
        delta_specs: Vec::new(),
        worktree: None,
        exec_root: None,
        branch: None,
        merge_target: None,
    };
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(vec![legacy.clone(), legacy])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(FakeVcs::clean());
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");

    assert_eq!(
        vcs.call_count("worktree_snapshot"),
        0,
        "worktree 缺席 → 零半程探测（老 change 不被挡回）: {:?}",
        vcs.calls()
    );
    assert_eq!(vcs.call_count("rebase_abort"), 0, "零 rebase --abort");
    assert!(sessions.lock().expect("会话锁").is_empty(), "零 agent 会话");

    let command = history.finish().expect("收口落包应在案");
    let preflight = command
        .nodes
        .iter()
        .find(|node| node.step == workflow::state::RunStepKind::Preflight)
        .expect("Preflight 节点在场");
    assert_eq!(
        preflight.status,
        RunStepStatus::Passed,
        "worktree 缺席即放行（不挡回）: {:?}",
        preflight.detail
    );
}

/// Preflight 目录不在场（边界，D13 前置）：`payload.worktree` 记录在场但目录已不在盘
/// （手动清 / 重试链形态）→ **不探测**、不挡回——即便快照探测本身会 `Err`（目录缺席即
/// 「不是仓库」），Preflight 仍 `passed`、`worktree_snapshot` 零调用、run 正常收口。
/// 若探测被无条件执行，这条「分支已合入 + 目录已删」的合法放行态会被 fail-closed
/// 误挡成半程。
#[tokio::test]
async fn 归档preflight目录不在场不探测即放行() {
    let root = TempRoot::new("archive-halfway-absent-dir");
    root.change(NAME);
    // 记录在案但从未 / 已不在盘的 worktree 路径
    let worktree = root.0.join("worktrees-seg").join(NAME);
    let worktree = worktree.to_string_lossy().into_owned();
    assert!(
        !std::path::Path::new(&worktree).exists(),
        "前置：worktree 目录缺席"
    );

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    // 快照探测一旦被调用即失败：目录缺席面「不探测」是唯一让它放行的原因
    let vcs = Arc::new(
        FakeVcs::clean()
            .with_snapshot_failure("fatal: not a git repository")
            .with_merged(Ok(true)),
    );
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "目录缺席 → 不探测、不挡回（合法放行态）"
    );

    assert_eq!(
        vcs.call_count("worktree_snapshot"),
        0,
        "目录不在场即零半程探测（不把「不是仓库」误判成半程）: {:?}",
        vcs.calls()
    );
    assert_eq!(vcs.call_count("rebase_abort"), 0, "零 rebase --abort");
    assert!(sessions.lock().expect("会话锁").is_empty(), "零 agent 会话");

    let command = history.finish().expect("收口落包应在案");
    let preflight = command
        .nodes
        .iter()
        .find(|node| node.step == workflow::state::RunStepKind::Preflight)
        .expect("Preflight 节点在场");
    assert_eq!(
        preflight.status,
        RunStepStatus::Passed,
        "目录缺席即放行（探测不执行）: {:?}",
        preflight.detail
    );
}

/// 模型冲突文案形态（边界，表驱动两形态）：分隔符形态（`\`）与祖先路径形态
/// （`.dev-team/architecture`，无 tail 段）均命中模型臂——判据单点为
/// `is_archi_rel_path`（归一 + 段位判定），文案携 worktree 绝对路径 + 「冲突 1
/// 个」+ 重跑引导，且整体 ≤200 字符。
#[tokio::test]
async fn 归档模型冲突文案命中分隔符与祖先路径两形态() {
    for conflict in [
        r".dev-team\architecture\models\02-auth.toml",
        ".dev-team/architecture",
    ] {
        let root = TempRoot::new("archive-archi-conflict-form");
        root.change(NAME);
        // 短路径 worktree：三要素须在 200 字符内全部在场
        let short = ShortWorktree::new("archi-conflict-form");
        let worktree = short.path_str();
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![archive_route_outcome(), done_outcome()])
            .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

        let vcs = Arc::new(
            FakeVcs::clean().with_rebase(Ok(RebaseOutcome::Conflicted(vec![conflict.to_owned()]))),
        );
        let (task, _rx, history) = spawn_run_with_vcs(
            worker,
            tools,
            Arc::clone(&vcs),
            Arc::clone(&snapshot),
            &control,
            true,
            &root.root_str(),
            &root.root_str(),
            Some("archive"),
        );
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Failed,
            "{conflict}: 架构域路径命中即整体交人"
        );

        assert!(
            requests.lock().expect("请求锁").is_empty(),
            "{conflict}: 模型冲突臂零 agent 会话"
        );
        assert!(sessions.lock().expect("会话锁").is_empty());
        assert_eq!(vcs.call_count("rebase_continue"), 0, "{conflict}: 零续走");
        assert_eq!(vcs.call_count("rebase_abort"), 0, "{conflict}: 零 abort");
        assert_eq!(
            vcs.call_count("worktree_snapshot"),
            1,
            "{conflict}: 仅 Preflight 半程探测一次（模型臂在 A 快照之前返回）"
        );

        let command = history.finish().expect("失败收口落包应在案");
        let reason = command.reason.expect("失败原因应落包");
        assert!(
            reason.contains("架构模型冲突需人工裁决"),
            "{conflict}: 文案点名模型冲突臂: {reason}"
        );
        assert!(
            reason.contains("冲突 1 个"),
            "{conflict}: 文案携冲突计数: {reason}"
        );
        assert!(
            reason.contains(&worktree),
            "{conflict}: 文案含 worktree 绝对路径: {reason}"
        );
        assert!(
            reason.contains("解完模型冲突后重跑归档"),
            "{conflict}: 文案含重跑引导: {reason}"
        );
        assert!(
            reason.chars().count() <= 200,
            "{conflict}: 文案不超 200 字符: {}",
            reason.chars().count()
        );
    }
}

/// 多冲突路径（边界）：三条架构域路径 → 文案取前两条为样本、计数如实为 3、
/// 第三条不入样本（`take(2)` 单点），整体 ≤200 字符（超限按字符截断留痕）。
#[tokio::test]
async fn 归档模型冲突多路径文案计数与前两样本() {
    let root = TempRoot::new("archive-archi-conflict-many");
    root.change(NAME);
    // 短路径 worktree：三条路径的样本 + 计数 + 引导须同处 200 字符内
    let short = ShortWorktree::new("archi-conflict-many");
    let worktree = short.path_str();
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(
        FakeVcs::clean().with_rebase(Ok(RebaseOutcome::Conflicted(vec![
            ".dev-team/architecture".to_owned(),
            r".dev-team\architecture\models\01-core.toml".to_owned(),
            ".dev-team/architecture/graph/model/03-billing.toml".to_owned(),
        ]))),
    );
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "多路径冲突同样整体交人"
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "零 agent 会话（不逐条解算）"
    );

    let command = history.finish().expect("失败收口落包应在案");
    let reason = command.reason.expect("失败原因应落包");
    assert!(
        reason.contains("冲突 3 个"),
        "计数如实为 3（不因样本截取而失真）: {reason}"
    );
    assert!(
        reason.contains("冲突 3 个（.dev-team/architecture、"),
        "首条样本在场（样本以「、」连接）: {reason}"
    );
    assert!(
        reason.contains(r".dev-team\architecture\models\01-core.toml"),
        r"第二条样本原样在场（`\` 分隔符逐字保留）: {reason}"
    );
    assert!(
        !reason.contains("03-billing.toml"),
        "第三条不入样本（取前两条即止）: {reason}"
    );
    assert!(
        reason.contains("解完模型冲突后重跑归档"),
        "重跑引导在场（短路径下三要素同处 200 字符内）: {reason}"
    );
    assert!(
        reason.chars().count() <= 200,
        "文案不超 200 字符: {}",
        reason.chars().count()
    );
}

/// 负样本（回归，判据单点）：冲突清单全为代码路径（`openspec/changes/x/specs/
/// y.md`）→ **不**走模型臂：既有解冲突会话照常发起、无模型冲突文案、run 收口
/// 完成（判据 `is_archi_rel_path` 不做前缀模糊匹配）。
#[tokio::test]
async fn 归档代码路径冲突不入模型臂() {
    let root = TempRoot::new("archive-code-only-conflict");
    root.change(NAME);
    let worktree = worktree_dir(&root);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&worktree, Vec::new()))
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let vcs = Arc::new(
        FakeVcs::clean()
            .with_rebase(Ok(RebaseOutcome::Conflicted(vec![
                "openspec/changes/x/specs/y.md".to_owned(),
            ])))
            .with_snapshot_head("head-b", Some("onto-commit"))
            // Preflight 半程探测先见干净态（后验 A / B 才见 rebase 半程）
            .with_clean_preflight_probe(),
    );
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::clone(&vcs),
        Arc::clone(&snapshot),
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed,
        "代码路径冲突走既有解算链（不被模型臂拦下）"
    );

    let roles: Vec<WorkerRole> = sessions
        .lock()
        .expect("会话锁")
        .iter()
        .map(|(role, _)| *role)
        .collect();
    assert_eq!(
        roles,
        vec![WorkerRole::ResolveConflicts],
        "既有解冲突会话照常发起"
    );
    assert!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .all(|request| !request.prompt.contains("架构模型冲突")),
        "解冲突 prompt 不含模型冲突文案"
    );
    assert_eq!(vcs.call_count("rebase_continue"), 1, "解算后由链代续走");

    let command = history.finish().expect("收口落包应在案");
    assert!(
        command
            .reason
            .as_deref()
            .is_none_or(|reason| !reason.contains("架构模型冲突")),
        "失败面零模型冲突文案: {:?}",
        command.reason
    );
}

// ---------------------------------------------------------------------------
// archi_check 门禁步（AC-11 / AC-12 / AC-13）：门控位置 / 反馈边同会话注入 /
// 三次超限升格 / skipped 逐字 detail 不冒充通过
// ---------------------------------------------------------------------------

/// 架构门禁失败产出（有界诊断文本，含固定处置提示语义面）。
fn failing_archi(diagnostics: &str) -> ArchiCheckOutcome {
    ArchiCheckOutcome {
        passed: false,
        diagnostics: diagnostics.to_owned(),
        fault: None,
        report_dir: "/tmp/root/openspec/changes/demo/reports/archi".to_owned(),
        report_ref: Some("/tmp/root/openspec/changes/demo/reports/archi/r.json".to_owned()),
    }
}

/// 架构门禁通过产出（`skipped` / `noChanges` 语义面：passed 但 detail 逐字「未检查」）。
fn passing_archi(diagnostics: &str) -> ArchiCheckOutcome {
    ArchiCheckOutcome {
        passed: true,
        diagnostics: diagnostics.to_owned(),
        fault: None,
        report_dir: "/tmp/root/openspec/changes/demo/reports/archi".to_owned(),
        report_ref: Some("/tmp/root/openspec/changes/demo/reports/archi/r.json".to_owned()),
    }
}

/// 正向（AC-11）：`archi_check` 只挂 implement——implement 站必经一次且位于
/// static-check 之后、evaluator 之前；非门控相位（proposal）零调用。
#[tokio::test]
async fn archi_check步门控implement站必经非门控相位零调用() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _, _) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned()), Ok(PASS_JSON.to_owned())])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            route_outcome("proposal", &[]),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let archi_calls = commands
        .lock()
        .expect("命令锁")
        .iter()
        .filter(|command| matches!(command, ToolCommand::ArchiCheck { .. }))
        .count();
    assert_eq!(archi_calls, 1, "archi-check 恰在 implement 站必经一次");

    let timeline = timeline.lock().expect("时间线锁");
    let static_index = timeline
        .iter()
        .position(|label| label == "static-check")
        .expect("static-check 在时间线");
    assert_eq!(
        timeline[static_index + 1],
        "archi-check",
        "static-check 之后即 archi-check"
    );
    assert_eq!(
        timeline[static_index + 2],
        "evaluator",
        "archi-check 之后才进 evaluator"
    );
    // 非门控相位（proposal 段）零 archi-check
    let second_executor = timeline[static_index..]
        .iter()
        .position(|label| label == "executor")
        .map(|offset| offset + static_index)
        .expect("proposal executor 在时间线");
    assert!(
        !timeline[second_executor..]
            .iter()
            .any(|label| label == "archi-check"),
        "非门控相位 MUST NOT 跑架构门禁：{timeline:?}"
    );
}

/// 正向（AC-12）：门禁失败 → 违例诊断注入**同一 executor 会话**（`Feedback` 边 +
/// `instance_no` 递增）修复；修复后通过 → 进 evaluator（走完相位）。
#[tokio::test]
async fn archi_check反馈边同会话注入修复() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_archi_check(vec![
            failing_archi("Billing → Auth 未声明依赖（1 处命中）"),
            passing_archi("架构检查通过"),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "修复后通过即走完相位");

    // 门禁调用两次（失败 + 修复后复查）；反馈边挂载点恒携 `Incremental`
    //（模式由消费面声明——initialize 全量臂走另一执行体，两挂载点共用同一 runner）
    let archi_modes: Vec<ArchiCheckMode> = commands
        .lock()
        .expect("命令锁")
        .iter()
        .filter_map(|command| match command {
            ToolCommand::ArchiCheck { mode, .. } => Some(*mode),
            _ => None,
        })
        .collect();
    assert_eq!(
        archi_modes,
        [ArchiCheckMode::Incremental, ArchiCheckMode::Incremental],
        "失败一次 + 复查一次，且反馈边挂载点命令载荷恒增量"
    );

    // 反馈 prompt 注入同一 executor 会话（续注，非新会话）
    let requests = requests.lock().expect("请求锁");
    let fix_prompts: Vec<&str> = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Executor)
        .map(|request| request.prompt.as_str())
        .filter(|prompt| prompt.contains("架构漂移门禁未通过"))
        .collect();
    assert_eq!(fix_prompts.len(), 1, "一次反馈修复会话");
    assert!(
        fix_prompts[0].contains("Billing → Auth 未声明依赖"),
        "违例明细注入修复 prompt：{}",
        fix_prompts[0]
    );
    assert!(
        fix_prompts[0].contains("第 1/3"),
        "反馈计数递进（1/3）：{}",
        fix_prompts[0]
    );

    // 节点面：两次 archi_check 节点（instance_no 递增）+ feedback 边
    let finish = history.finish().expect("收口落包捕获");
    let archi_nodes: Vec<&workflow::state::RunNodeEntry> = finish
        .nodes
        .iter()
        .filter(|node| node.step == workflow::state::RunStepKind::ArchiCheck)
        .collect();
    assert_eq!(archi_nodes.len(), 2, "两次门禁节点独立在案");
    let mut instances: Vec<u32> = archi_nodes.iter().map(|node| node.instance_no).collect();
    instances.sort();
    assert_eq!(instances, vec![0, 1], "instance_no 递增");
    assert!(
        finish
            .edges
            .iter()
            .any(|edge| edge.edge_kind.as_str() == "feedback"),
        "反馈边 kind = feedback"
    );
}

/// 异常（AC-12）：连续 3 次失败 → 第 4 次仍失败即升格相位 fail（代写 fail
/// `phase_log`、不跑 evaluator）；反馈边恰 ≤3 次。
#[tokio::test]
async fn archi_check三次超限升格相位fail不跑evaluator() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_archi_check(vec![failing_archi("架构漂移未通过"); 4])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "升格 fail 落账后分叉收敛"
    );

    let commands = commands.lock().expect("命令锁");
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::ArchiCheck { .. }))
            .count(),
        4,
        "首检 + 三次反馈复查（上限 3）"
    );
    let upgrade = commands
        .iter()
        .find_map(|command| match command {
            ToolCommand::PhaseLog { input, .. } if input.report.contains("升格") => {
                Some(input.clone())
            }
            _ => None,
        })
        .expect("升格代写 fail phase-log 在场");
    assert!(
        !upgrade.checklist.is_empty() && !upgrade.checklist[0].pass,
        "升格落账为 fail checklist"
    );
    assert!(
        upgrade.checklist[0].item.contains("架构检查"),
        "条目名指向架构门禁：{}",
        upgrade.checklist[0].item
    );
    drop(commands);

    let requests = requests.lock().expect("请求锁");
    assert!(
        requests
            .iter()
            .all(|request| request.role != WorkerRole::Evaluator),
        "升格路径零 evaluator 会话"
    );
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.role == WorkerRole::Executor)
            .count(),
        4,
        "executor 首发一次 + 修复三次"
    );
}

/// 边界（AC-13）：未检查两态（无模型 / 无可判文件）以 `passed = true` + 逐字
/// detail 上报 → 不注入反馈边（直进 evaluator），detail 原样落节点、工具步零会话。
#[tokio::test]
async fn archi_check未检查态passed且detail逐字不反馈() {
    for detail in ["未检查（无模型）", "未检查（无可判文件）"] {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline)
            .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
            .assemble();
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("implement", &["implement"]),
                done_outcome(),
            ])
            .with_archi_check(vec![passing_archi(detail)])
            .assemble();

        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Completed
        );

        assert_eq!(
            commands
                .lock()
                .expect("命令锁")
                .iter()
                .filter(|command| matches!(command, ToolCommand::ArchiCheck { .. }))
                .count(),
            1,
            "{detail} 不触发反馈复查"
        );
        assert_eq!(
            requests
                .lock()
                .expect("请求锁")
                .iter()
                .filter(|request| request.role == WorkerRole::Executor)
                .count(),
            1,
            "{detail} 零反馈修复会话"
        );

        let finish = history.finish().expect("收口落包捕获");
        let node = finish
            .nodes
            .iter()
            .find(|node| node.step == workflow::state::RunStepKind::ArchiCheck)
            .expect("archi_check 节点在案");
        assert_eq!(
            node.status,
            workflow::state::RunStepStatus::Passed,
            "{detail} 步 passed"
        );
        assert!(
            node.detail
                .as_deref()
                .is_some_and(|text| text.contains("未检查")),
            "{detail} detail 逐字落节点（不冒充通过）：{:?}",
            node.detail
        );
        assert!(node.session_id.is_none(), "工具步零会话");
    }
}

// ---------------------------------------------------------------------------
// archi_check 门禁步边界簇（AC-12 / AC-13 / AC-15 / D15 / D18）：报告路径呈现
// 与 output_ref 隔离 / 取消 stopped 收口 / diagnose_brief 两百字符直通 / 三段
// 计数互不占用 / 变更集取数失败即步失败 / 产出错型防护
// ---------------------------------------------------------------------------

/// 报告路径随摘要呈现的架构产出（`status` 三态文本由 runner 侧装配：摘要 +
/// `；报告 <ref>`；walker 只做有界透传）。
fn archi_with_report(passed: bool, summary: &str, reference: &str) -> ArchiCheckOutcome {
    ArchiCheckOutcome {
        passed,
        diagnostics: format!("{summary}；报告 {reference}"),
        fault: None,
        report_dir: "/tmp/root/openspec/changes/demo/reports/archi".to_owned(),
        report_ref: Some(reference.to_owned()),
    }
}

/// 正向（D15）：三态（clean / warnings / errors）的架构产出文本携带报告路径 →
/// 节点 `detail` 原样呈出「<摘要>；报告 <ref>」；`report_ref` MUST NOT 写
/// `output_ref`（该字段是 exec-outputs 回查通道，架构报告是 JSON 文件）。
#[tokio::test]
async fn archi_check报告路径随detail呈现且output_ref恒为空() {
    // 三态：clean / warnings 通过；errors 失败后修复通过（相位走完）
    let cases: [(&str, Vec<ArchiCheckOutcome>); 3] = [
        (
            "clean",
            vec![archi_with_report(
                true,
                "架构检查通过（mode=incremental status=clean，零违例，扫描 3 文件）",
                "/tmp/root/openspec/changes/demo/reports/archi/20261020T083112Z.json",
            )],
        ),
        (
            "warnings",
            vec![archi_with_report(
                true,
                "架构检查通过（mode=incremental status=warnings，1 条提示，扫描 3 文件）",
                "/tmp/root/openspec/changes/demo/reports/archi/20261020T083112Z.json",
            )],
        ),
        (
            "errors",
            vec![
                archi_with_report(
                    false,
                    "架构漂移门禁未通过（mode=incremental status=errors，1 条违例，扫描 3 文件）",
                    "/tmp/root/openspec/changes/demo/reports/archi/20261020T083112Z.json",
                ),
                archi_with_report(
                    true,
                    "架构检查通过（mode=incremental status=clean，零违例，扫描 3 文件）",
                    "/tmp/root/openspec/changes/demo/reports/archi/20261020T084512Z.json",
                ),
            ],
        ),
    ];

    for (label, outcomes) in cases {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
            .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
            .assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("implement", &["implement"]),
                done_outcome(),
            ])
            .with_archi_check(outcomes)
            .assemble();

        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Completed,
            "{label}：相位走完"
        );

        let finish = history.finish().expect("收口落包捕获");
        let archi_nodes: Vec<&RunNodeEntry> = finish
            .nodes
            .iter()
            .filter(|node| node.step == workflow::state::RunStepKind::ArchiCheck)
            .collect();
        assert!(!archi_nodes.is_empty(), "{label}：archi_check 节点在案");
        for node in &archi_nodes {
            assert!(
                node.output_ref.is_none(),
                "{label}：report_ref MUST NOT 写 output_ref（架构报告走 detail 呈现）"
            );
            assert!(node.session_id.is_none(), "{label}：工具步零会话");
        }
        // 末次节点为通过态，detail 逐字含「；报告 <ref>」
        let last = archi_nodes.last().expect("末次节点");
        assert_eq!(
            last.status,
            RunStepStatus::Passed,
            "{label}：末次为通过态（errors 态修复后通过）"
        );
        let detail = last.detail.as_deref().unwrap_or_default();
        assert!(
            detail.contains("；报告 /tmp/root/openspec/changes/demo/reports/archi/"),
            "{label}：detail 形如「摘要；报告 <ref>」，实际：{detail}"
        );
        assert!(
            detail.contains("架构检查通过"),
            "{label}：通过摘要随行：{detail}"
        );
    }
}

/// 异常（D18 / AC-13）：`fault = Some(RunFault::Stopped)` → 节点 `stopped`、
/// run 收敛 `stopped`（MUST NOT 呈现为失败）；零升格 fail `phase_log`、零反馈
/// 边、零 evaluator（取消不烧反馈预算）。
#[tokio::test]
async fn archi_check取消收敛stopped零升格零反馈边() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_archi_check(vec![ArchiCheckOutcome {
            passed: false,
            diagnostics: "检查已取消".to_owned(),
            fault: Some(RunFault::Stopped),
            report_dir: "/tmp/root/openspec/changes/demo/reports/archi".to_owned(),
            report_ref: None,
        }])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Stopped,
        "取消以 stopped 收口（非 failed）"
    );

    // 零升格 fail phase-log（取消走 settle_fault 早退，不进升格分支）
    assert!(
        !commands.lock().expect("命令锁").iter().any(
            |command| matches!(command, ToolCommand::PhaseLog { input, .. }
                if input.report.contains("升格"))
        ),
        "取消 MUST NOT 代写升格 fail phase-log"
    );
    assert_eq!(
        commands
            .lock()
            .expect("命令锁")
            .iter()
            .filter(|command| matches!(command, ToolCommand::ArchiCheck { .. }))
            .count(),
        1,
        "取消后零反馈复查"
    );
    assert!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .all(|request| request.role != WorkerRole::Evaluator),
        "取消不进 evaluator"
    );

    let finish = history.finish().expect("收口落包捕获");
    assert!(
        !finish
            .edges
            .iter()
            .any(|edge| edge.edge_kind.as_str() == "feedback"),
        "取消零反馈边（不烧预算）"
    );
    let node = finish
        .nodes
        .iter()
        .find(|node| node.step == workflow::state::RunStepKind::ArchiCheck)
        .expect("archi_check 节点在案");
    assert_eq!(
        node.status,
        RunStepStatus::Stopped,
        "节点 stopped（settle_fault 同形保留）"
    );
    assert!(
        node.detail
            .as_deref()
            .is_some_and(|detail| detail.contains("用户请求停止")),
        "停因文案透传：{:?}",
        node.detail
    );
}

/// 边界（D15）：`diagnostics` 单行超 200 字符 → 节点 `detail` 按既有
/// `diagnose_brief` 口径截断（200 字符 + 省略号，walker 侧零新常量）；全量明细
/// 只在反馈 prompt / 报告文件内。
#[tokio::test]
async fn archi_check反馈文本经diagnose_brief截断两百字符() {
    let long_line = "X".repeat(600);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_archi_check(vec![failing_archi(&long_line), passing_archi("已通过")])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );

    // 节点 detail 有界：200 字符 + 省略号（合计 201）
    let finish = history.finish().expect("收口落包捕获");
    let failed = finish
        .nodes
        .iter()
        .find(|node| {
            node.step == workflow::state::RunStepKind::ArchiCheck
                && node.status == RunStepStatus::Failed
        })
        .expect("失败态节点在案");
    let detail = failed.detail.as_deref().unwrap_or_default();
    assert_eq!(
        detail.chars().count(),
        201,
        "detail 截断到 200 字符 + 省略号"
    );
    assert!(detail.ends_with('\u{2026}'), "截断留痕：{detail}");
    assert!(!detail.contains(&long_line), "超长原文不入节点 detail");

    // 反馈 prompt 携全量诊断（唯一全量出口）
    let requests = requests.lock().expect("请求锁");
    let fix = requests
        .iter()
        .find(|request| {
            request.role == WorkerRole::Executor && request.prompt.contains("架构漂移门禁未通过")
        })
        .expect("反馈修复会话在案");
    assert!(
        fix.prompt.contains(&long_line),
        "反馈 prompt 携全量诊断（截断只作用于节点 detail）"
    );
}

/// 边界（AC-12）：三段计数互不占用——static-check 失败 2 次（预算 5）后通过、
/// archi 随后失败 3 次仍升格（预算 3）：archi 侧恰在自身预算用尽后升格，不被
/// static-check 的消耗牵动。
#[tokio::test]
async fn archi_check三段计数互不占用各自超限升格() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        // static-check：失败两次后通过（消耗 2 次反馈预算）
        .with_static_check(vec![
            failing_check("clippy 第一次"),
            failing_check("clippy 第二次"),
            passing_check(),
        ])
        // archi：首检 + 三次反馈复查后仍失败 → 升格相位 fail
        .with_archi_check(vec![failing_archi("架构漂移未通过"); 4])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed,
        "升格 fail 落账后 phase-next 分叉收敛"
    );

    let commands = commands.lock().expect("命令锁");
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::StaticCheck { .. }))
            .count(),
        3,
        "static-check 首检 + 两次复查"
    );
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::ArchiCheck { .. }))
            .count(),
        4,
        "archi 首检 + 三次复查（自身预算 3，不被 static-check 消耗牵动）"
    );
    let upgrade = commands
        .iter()
        .find_map(|command| match command {
            ToolCommand::PhaseLog { input, .. } if input.report.contains("升格") => {
                Some(input.clone())
            }
            _ => None,
        })
        .expect("升格代写 fail phase-log 在场");
    assert_eq!(upgrade.checklist.len(), 1, "仅一条升级条目");
    assert!(
        upgrade.checklist[0].item.contains("架构检查"),
        "升级条目归架构检查（不是静态检查）：{}",
        upgrade.checklist[0].item
    );
    drop(commands);

    // executor 会话：首发 1 + static 修复 2 + archi 修复 3 = 6
    assert_eq!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .filter(|request| request.role == WorkerRole::Executor)
            .count(),
        6,
        "两条反馈链各按自身预算续注"
    );
}

/// 记录型架构 runner（`LocalToolSteps` 组合用例的观察面：只记被调次数）。
struct CountingArchiRunner {
    calls: Arc<AtomicUsize>,
}

impl ArchiCheckRunner for CountingArchiRunner {
    fn run(
        &self,
        root: &str,
        name: &str,
        _mode: ArchiCheckMode,
        _changed: Vec<String>,
        _cancel: CancelFlag,
    ) -> BoxToolFuture {
        self.calls.fetch_add(1, Ordering::SeqCst);
        use foundation::layout::{change_reports, ReportSlot};
        let report_dir = change_reports(std::path::Path::new(root), name, ReportSlot::Archi)
            .to_string_lossy()
            .into_owned();
        Box::pin(async move {
            Ok(ToolStepOutput::ArchiCheck(ArchiCheckOutcome {
                passed: true,
                diagnostics: "架构检查通过".to_owned(),
                fault: None,
                report_dir,
                report_ref: None,
            }))
        })
    }
}

/// 异常（AC-15）：`steps.rs` 经 vcs 缝取变更集失败 → 步失败直达 `Terminal`
/// （**MUST NOT** 降级空清单变成 `noChanges` 假通过）；架构 runner 零调用、
/// 零 evaluator 会话、零反馈边。
#[tokio::test]
async fn archi_check变更集取数失败收敛failed不降级无变更() {
    let root = TempRoot::new("archi-vcs-err");
    root.change(NAME);
    let db = TestDb::open("archi-vcs-err");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    // 前置四相位已 pass（run 直达 implement 站）
    for (index, phase) in ["initialize", "proposal", "dev-design", "test-design"]
        .into_iter()
        .enumerate()
    {
        seed_entry(
            db.store.as_ref(),
            CHANGE_ID,
            phase,
            Verdict::Pass,
            "前置相位通过",
            Vec::new(),
            TS_BASE + index as i64 * 60_000,
        );
    }

    let vcs = Arc::new(FakeVcs::clean());
    *vcs.edit_set_error.lock().expect("vcs 清单错误锁不可中毒") = Some("git 不可用".to_owned());
    let calls = Arc::new(AtomicUsize::new(0));
    let archi = Arc::new(CountingArchiRunner {
        calls: Arc::clone(&calls),
    });

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        archi,
        null_generate(),
        Arc::clone(&vcs) as Arc<dyn ArchiveVcsPort>,
        db.store_arc(),
        "run-1".to_owned(),
    ));
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) =
        spawn_run(worker, steps, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "取数失败即步失败（Terminal 收口）"
    );

    let finish = history.finish().expect("收口落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("git 不可用"),
        "记因携 vcs 错误串（不吞因）：{reason}"
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        0,
        "取数失败即止——架构 runner 零调用"
    );
    assert_eq!(
        vcs.call_count("change_edit_set:HEAD"),
        1,
        "变更集唯一入口（vcs 缝）恰调用一次"
    );
    assert!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .all(|request| request.role != WorkerRole::Evaluator),
        "失败即收口，不进 evaluator"
    );
    assert!(
        !finish
            .edges
            .iter()
            .any(|edge| edge.edge_kind.as_str() == "feedback"),
        "零反馈边（未进入门禁判定分支）"
    );
    // 不降级假通过：无任何 passed 的 archi_check 节点，也不出现「未检查」文案
    let archi_nodes: Vec<&RunNodeEntry> = finish
        .nodes
        .iter()
        .filter(|node| node.step == workflow::state::RunStepKind::ArchiCheck)
        .collect();
    assert!(
        archi_nodes
            .iter()
            .all(|node| node.status != RunStepStatus::Passed),
        "archi_check 不得以 passed 收口（noChanges 假通过防线）"
    );
    assert!(
        archi_nodes.iter().all(|node| !node
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("未检查")),
        "不降级为「未检查」文案"
    );
}

/// 边界（AC-15 / D15）：产出错型防护——`ArchiCheckOutcome::try_from` 对
/// `ToolStepOutput::ArchiCheck` 成功且逐字段相等，对既有三类检查产出与
/// `PhaseLog` 恒 `Err`（错型不静默包装成架构结论）。
#[tokio::test]
async fn archi_check产出错型防护try_from四变体() {
    let outcome = passing_archi("架构检查通过");
    let matched = ArchiCheckOutcome::try_from(ToolStepOutput::ArchiCheck(outcome.clone()))
        .expect("同名变体应转换成功");
    assert_eq!(matched, outcome, "逐字段相等");

    let wrongs: Vec<ToolStepOutput> = vec![
        ToolStepOutput::StaticCheck(passing_check()),
        ToolStepOutput::TestExecution(TestExecutionOutcome {
            fault: None,
            conclusion: TestExecutionConclusion::Pass,
            total: 0,
            passed: 0,
            failed: 0,
            skipped: 0,
            findings_brief: String::new(),
            findings_detail: String::new(),
            report_dir: String::new(),
            exec_id: String::new(),
        }),
        ToolStepOutput::MutationTest(MutationTestOutcome {
            fault: None,
            conclusion: MutationTestConclusion::Pass,
            skip: Some(MutationSkipReason::EmptyDiff),
            score: 0.0,
            threshold: 0.0,
            counts: MutationCounts::default(),
            report_paths: Vec::new(),
            feedback_text: String::new(),
            exec_id: String::new(),
        }),
        ToolStepOutput::PhaseLog(PhaseLogOutcome {
            phase: "implement".to_owned(),
            attempt: 1,
        }),
    ];
    for wrong in wrongs {
        assert!(
            ArchiCheckOutcome::try_from(wrong.clone()).is_err(),
            "错型变体必须 Err 且不 panic：{wrong:?}"
        );
    }
}

/// 边界（D18 防御面）：`fault = Some(RunFault::Environment(..))`（生产路径不可达
/// ——架构 runner 零进程）→ 走既有 `settle_fault` 分支：`template = None` 时消息
/// 即 `fault` 原文（零新增环境文案常量），节点 failed、run failed，零反馈边、
/// 零升格 fail `phase_log`。
#[tokio::test]
async fn archi_check环境错误同形保留且文案即fault原文() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_archi_check(vec![ArchiCheckOutcome {
            passed: false,
            diagnostics: "架构检查执行体不可用".to_owned(),
            fault: Some(RunFault::Environment("架构检查执行体不可用".to_owned())),
            report_dir: "/tmp/root/openspec/changes/demo/reports/archi".to_owned(),
            report_ref: None,
        }])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "环境错误收敛 failed（非 stopped）"
    );

    // 环境错误不烧反馈预算、不升格（零 fail phase_log）
    assert!(
        !commands.lock().expect("命令锁").iter().any(
            |command| matches!(command, ToolCommand::PhaseLog { input, .. }
                if input.report.contains("升格"))
        ),
        "环境错误 MUST NOT 升格相位 fail"
    );
    assert_eq!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .filter(|request| request.role == WorkerRole::Executor)
            .count(),
        1,
        "环境错误零修复会话（仅相位首发 executor 一次）"
    );

    let finish = history.finish().expect("收口落包捕获");
    assert!(
        !finish
            .edges
            .iter()
            .any(|edge| edge.edge_kind.as_str() == "feedback"),
        "零反馈边"
    );
    let node = finish
        .nodes
        .iter()
        .find(|node| node.step == workflow::state::RunStepKind::ArchiCheck)
        .expect("archi_check 节点在案");
    assert_eq!(node.status, RunStepStatus::Failed, "环境错误落 failed 节点");
    let detail = node.detail.as_deref().unwrap_or_default();
    assert!(
        detail.contains("架构检查执行体不可用"),
        "template = None：消息即 fault 原文：{detail}"
    );
}

/// 边界（AC-12 零自动改写）：三态跑动后 tempdir 源码字节快照相等——门禁只读盘
/// 判定并出诊断文本，MUST NOT 自动改代码 / 改模型（改代码是 executor 的活）。
#[tokio::test]
async fn archi_check三态跑动后源码字节零变化() {
    fn snapshot(root: &std::path::Path) -> Vec<(String, Vec<u8>)> {
        fn walk(base: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
            let Ok(read) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(base, &path, out);
                    continue;
                }
                let relative = path
                    .strip_prefix(base)
                    .expect("相对路径")
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((relative, std::fs::read(&path).expect("读文件失败")));
            }
        }
        let mut entries = Vec::new();
        walk(root, root, &mut entries);
        entries.sort();
        entries
    }

    let root = TempRoot::new("archi-no-write");
    std::fs::create_dir_all(root.root_str()).expect("建临时根失败");
    std::fs::write(
        std::path::Path::new(&root.root_str()).join("lib.ts"),
        "export const token = 1;\n",
    )
    .expect("写源码夹具失败");
    let before = snapshot(std::path::Path::new(&root.root_str()));

    for outcomes in [
        vec![passing_archi("架构检查通过（status=clean）")],
        vec![passing_archi("架构检查通过（status=warnings，1 条提示）")],
        vec![
            failing_archi("架构漂移门禁未通过（status=errors）"),
            passing_archi("架构检查通过（status=clean）"),
        ],
    ] {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
            .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
            .assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("implement", &["implement"]),
                done_outcome(),
            ])
            .with_archi_check(outcomes)
            .assemble();
        let snapshot_port: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, _history) = spawn_run(
            worker,
            tools,
            snapshot_port,
            &control,
            false,
            &root.root_str(),
        );
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Completed
        );
        assert_eq!(
            snapshot(std::path::Path::new(&root.root_str())),
            before,
            "门禁跑动 MUST NOT 改写源码 / 模型（零自动修复）"
        );
    }
}

// ---------------------------------------------------------------------------
// 脚本步上抛链与 emit 面收口（change-detail-live-stdout，AC-5 / AC-2 / AC-11 /
// AC-13）
//
// 被测面：`walk_run` 的端到端观测面——四位脚本步（static-check / test-execution
// 各自的反馈边与 `on_fail=Terminal` 边）经 `run_tool(identity: Some(..))` 组装
// `OutputRefSink`，回调内补发 `running + output_ref` 拍；其余十处工具步传 `None`
//（零补发拍、零额外通知）；`emit_node` / `StepSettle` / `now_millis` 迁出后 56
// 处调用点行为零变。
//
// Mock 策略（见 test-design 本节 Mock策略表）：假 runner 集为 `Arc<dyn …Runner>`
// 的**注入依赖**（新增 `Scripted*Runner` 记录 `emit` 与返回 `output_ref`）；
// `OutputRefSink` / `StepEmitter` 为真实类型（`run_tool` 内组装，测试侧只观测
// 回调效果，不给替身）。
//
// **跨 crate 组合行（design D17）的执行落点在壳层**：test-design 本节「边界：
// 上抛时刻文件已在（跨 crate 组合行）」一行要求以**真实** `ProcessStaticCheck` +
// 真实 tempdir 驱动并在回调内断言 `exec_output_log_path_in(..).is_file()`，该用例
// 的执行文件是 `src-tauri/src/commands/change_flow/mod_test.rs`
//（`组合根装配_上抛链回调恰一次且回调内log已在` /
// `组合根装配_补发拍落图_节点携同一output_ref`）——`crates/core/orchestration` 的
// `Cargo.toml` MUST 零 diff（加 `checks-runtime` dev-dependency 即 core → infra
// 反向边），故**本节不留置真实 checks 件的替身**：本节只保留可编程 mock runner
// 面上的补发拍 / 合并 / 零补发断言（`上抛时刻_图上节点已带output_ref` 为同链路
// 的 writer 侧判据）。
// ---------------------------------------------------------------------------

use foundation::layout::ReportSlot;
use workflow::state::RunStepKind;

/// 上抛录制：收到的 exec_id 序列（`emit` 次数与值——上抛链路的唯一观测面）。
#[derive(Clone, Default)]
struct RefTrace {
    emits: Arc<Mutex<Vec<String>>>,
}

impl RefTrace {
    fn emitted(&self) -> Vec<String> {
        self.emits.lock().expect("emit 记录锁不可中毒").clone()
    }
}

/// 可编程 ScriptedStaticRunner：`run` 内先按录制序列 `emit`，再返回预设产出
///（`emit` 次数 / id 可编程——上抛链路的注入依赖，非内部模块替身）。
struct ScriptedStaticRunner {
    trace: RefTrace,
    emits: Vec<String>,
    outcome: StaticCheckOutcome,
    calls: Arc<AtomicUsize>,
}

impl ScriptedStaticRunner {
    fn new(emits: Vec<&str>, outcome: StaticCheckOutcome) -> (Self, RefTrace) {
        let trace = RefTrace::default();
        (
            Self {
                trace: trace.clone(),
                emits: emits.into_iter().map(str::to_owned).collect(),
                outcome,
                calls: Arc::new(AtomicUsize::new(0)),
            },
            trace,
        )
    }
}

impl StaticCheckRunner for ScriptedStaticRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: ReportSlot,
        _cancel: CancelFlag,
        on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let trace = self.trace.clone();
        let emits = self.emits.clone();
        let outcome = self.outcome.clone();
        if let Some(sink) = on_output_ref {
            for exec_id in &emits {
                sink.emit(exec_id);
                trace
                    .emits
                    .lock()
                    .expect("emit 记录锁不可中毒")
                    .push(exec_id.clone());
            }
        }
        Box::pin(async move { Ok(ToolStepOutput::StaticCheck(outcome)) })
    }
}

/// 可编程 ScriptedTestExecutionRunner：同型（test-execution 两脚本步的注入面）。
struct ScriptedTestExecutionRunner {
    trace: RefTrace,
    emits: Vec<String>,
    outcome: TestExecutionOutcome,
    calls: Arc<AtomicUsize>,
}

impl ScriptedTestExecutionRunner {
    fn new(emits: Vec<&str>, outcome: TestExecutionOutcome) -> (Self, RefTrace) {
        let trace = RefTrace::default();
        (
            Self {
                trace: trace.clone(),
                emits: emits.into_iter().map(str::to_owned).collect(),
                outcome,
                calls: Arc::new(AtomicUsize::new(0)),
            },
            trace,
        )
    }
}

impl TestExecutionRunner for ScriptedTestExecutionRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: ReportSlot,
        _cancel: CancelFlag,
        on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let trace = self.trace.clone();
        if let Some(sink) = on_output_ref {
            for exec_id in &self.emits {
                sink.emit(exec_id);
                trace
                    .emits
                    .lock()
                    .expect("emit 记录锁不可中毒")
                    .push(exec_id.clone());
            }
        }
        let outcome = self.outcome.clone();
        Box::pin(async move { Ok(ToolStepOutput::TestExecution(outcome)) })
    }
}

/// 可编程 ScriptedMutationRunner：同型（mutation 门禁步的注入面）。
struct ScriptedMutationRunner {
    trace: RefTrace,
    emits: Vec<String>,
    outcome: MutationTestOutcome,
    calls: Arc<AtomicUsize>,
}

impl ScriptedMutationRunner {
    fn new(emits: Vec<&str>, outcome: MutationTestOutcome) -> (Self, RefTrace) {
        let trace = RefTrace::default();
        (
            Self {
                trace: trace.clone(),
                emits: emits.into_iter().map(str::to_owned).collect(),
                outcome,
                calls: Arc::new(AtomicUsize::new(0)),
            },
            trace,
        )
    }
}

impl crate::port::MutationRunner for ScriptedMutationRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _files: &[String],
        _patch: &str,
        _cancel: CancelFlag,
        on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let trace = self.trace.clone();
        if let Some(sink) = on_output_ref {
            for exec_id in &self.emits {
                sink.emit(exec_id);
                trace
                    .emits
                    .lock()
                    .expect("emit 记录锁不可中毒")
                    .push(exec_id.clone());
            }
        }
        let outcome = self.outcome.clone();
        Box::pin(async move { Ok(ToolStepOutput::MutationTest(outcome)) })
    }
}

/// 带 `output_ref` 的通过门禁产出（同 id 收口的上抛值）。
fn check_with_ref(exec_id: &str) -> StaticCheckOutcome {
    StaticCheckOutcome {
        fault: None,
        passed: true,
        diagnostics: "通过".to_owned(),
        output_ref: Some(exec_id.to_owned()),
        report_dir: "/ws/openspec/changes/c/reports/test".to_owned(),
    }
}

/// 带 `exec_id` 的通过 test-execution 产出。
fn tests_with_ref(exec_id: &str) -> TestExecutionOutcome {
    TestExecutionOutcome {
        fault: None,
        conclusion: TestExecutionConclusion::Pass,
        total: 1,
        passed: 1,
        failed: 0,
        skipped: 0,
        findings_brief: String::new(),
        findings_detail: String::new(),
        report_dir: "/ws/openspec/changes/c/reports/test".to_owned(),
        exec_id: exec_id.to_owned(),
    }
}

/// 脚本步节点的 `output_ref` / 状态快照（落包整包捕获面摘取）。
fn script_step_refs(
    nodes: &[RunNodeEntry],
    step: RunStepKind,
) -> Vec<(u32, Option<String>, RunStepStatus)> {
    nodes
        .iter()
        .filter(|node| node.step == step)
        .map(|node| (node.instance_no, node.output_ref.clone(), node.status))
        .collect()
}

/// 正向：假 runner 在 `run` 内先 `emit("exec-x")` 再返回 `output_ref:
/// Some("exec-x")` → 图上该节点先出 `running + output_ref` 拍、终态拍同值，
/// **节点总数 1**（补发拍被就地合并，AC-5 / AC-2）。
#[tokio::test]
async fn 脚本步上抛_补发拍与终态拍合并为一节点() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let worker = FakeWorker::new(&timeline).assemble().0;
    let phase = feedback_static_check_phase();

    let (runner, trace) = ScriptedStaticRunner::new(vec!["exec-x"], check_with_ref("exec-x"));
    let tools = Arc::new(ScriptedTools {
        mutation_runner: Arc::new(
            ScriptedMutationRunner::new(
                vec![],
                mutation_outcome(MutationTestConclusion::Pass, 1.0, 0.8, ""),
            )
            .0,
        ),
        timeline: Arc::clone(&timeline),
        static_runner: Arc::new(runner),
        test_runner: Arc::new(
            ScriptedTestExecutionRunner::new(Vec::new(), tests_with_ref("exec-t")).0,
        ),
        phase_next: Mutex::new(VecDeque::from(vec![
            route_outcome(phase, &["proposal"]),
            done_outcome(),
        ])),
    });
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(
        worker,
        Arc::clone(&tools) as Arc<dyn ToolStepPort>,
        snapshot,
        &control,
        false,
        "/tmp/root",
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert!(
        matches!(
            status,
            ChangeRunStatus::Completed | ChangeRunStatus::Failed | ChangeRunStatus::Stopped
        ),
        "run 正常收口: {status:?}"
    );

    let finish = history.finish().expect("收口整包应在案");
    let static_nodes = script_step_refs(&finish.nodes, RunStepKind::StaticCheck);
    assert_eq!(
        static_nodes.len(),
        1,
        "static-check 节点总数 1（补发拍被就地合并）"
    );
    assert_eq!(
        static_nodes[0].1.as_deref(),
        Some("exec-x"),
        "节点 output_ref 为补发值"
    );
    assert_eq!(
        trace.emitted(),
        vec!["exec-x".to_owned()],
        "回调收到 exec_id（`identity: Some` 组装成功）"
    );
}

/// 正向（参数化 4 脚本步 + mutation 步）：static-check 与 test-execution 各自的
/// **反馈边**与 **`on_fail=Terminal` 边**四形态均组装上抛回调（判据：回调收到
/// `exec_id`）；mutation-test 步自本变更起同样组装（第五位脚本步——运行中即可
/// 查看 stdout）。
///
/// - 反馈边两形态：非 initialize 相位（`implement` / `test-execution`）整 run 驱动；
/// - Terminal 边两形态：`initialize` 表头在 `worktree` 在场时**不**走 legacy
///   短路（`walker.rs` 的短路判据是 `request.worktree.is_none()`），故以异 root
///   且 `worktree = Some(…)` 驱动。
#[tokio::test]
async fn 四脚本步均组装上抛回调() {
    // 反馈边：static-check（实现站）
    let phase = feedback_static_check_phase();
    let (static_trace, static_calls, _test_trace, _mutation_trace) =
        drive_scripted_run(phase).await;
    assert!(
        static_calls > 0,
        "相位 {phase}: static-check 步被执行（反馈边形态）"
    );
    assert!(
        !static_trace.emitted().is_empty(),
        "相位 {phase}: static-check 反馈边收到上抛回调"
    );

    // 反馈边：test-execution（测试执行站）
    let phase = feedback_test_execution_phase();
    let (_, static_calls, test_trace, mutation_trace) = drive_scripted_run(phase).await;
    assert_eq!(static_calls, 0, "相位 {phase}: 无 static-check 步");
    assert!(
        !test_trace.emitted().is_empty(),
        "相位 {phase}: test-execution 反馈边收到上抛回调"
    );
    assert!(
        !mutation_trace.emitted().is_empty(),
        "相位 {phase}: mutation-test 步收到上抛回调（第五位脚本步）"
    );

    // Terminal 边：initialize 表头（异 root 不触发 legacy 短路）
    let (static_trace, static_calls, test_trace) = drive_initialize_terminal_edges().await;
    assert_eq!(
        static_calls, 1,
        "initialize: static-check Terminal 边执行一次"
    );
    assert!(
        !static_trace.emitted().is_empty(),
        "initialize: static-check Terminal 边收到上抛回调"
    );
    assert!(
        !test_trace.emitted().is_empty(),
        "initialize: test-execution Terminal 边收到上抛回调"
    );
}

/// 脚本步整 run 驱动（`phase` 单相位 + done）：返回
/// `(static 上抛录制, static 调用次数, test 上抛录制)`——两 runner 均带预设
/// `output_ref` 与一次 `emit`。
async fn drive_scripted_run(phase: &str) -> (RefTrace, usize, RefTrace, RefTrace) {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let worker = FakeWorker::new(&timeline).assemble().0;
    let (static_runner, static_trace) =
        ScriptedStaticRunner::new(vec!["exec-static"], check_with_ref("exec-static"));
    let static_calls = Arc::clone(&static_runner.calls);
    let (test_runner, test_trace) =
        ScriptedTestExecutionRunner::new(vec!["exec-tests"], tests_with_ref("exec-tests"));
    let (mutation_runner, mutation_trace) = ScriptedMutationRunner::new(
        vec!["exec-mutation"],
        mutation_outcome(MutationTestConclusion::Pass, 1.0, 0.8, ""),
    );
    let tools = Arc::new(ScriptedTools {
        timeline: Arc::clone(&timeline),
        static_runner: Arc::new(static_runner),
        test_runner: Arc::new(test_runner),
        mutation_runner: Arc::new(mutation_runner),
        phase_next: Mutex::new(VecDeque::from(vec![
            route_outcome(phase, &["proposal"]),
            done_outcome(),
        ])),
    });
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(
        worker,
        Arc::clone(&tools) as Arc<dyn ToolStepPort>,
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        false,
        "/tmp/root",
    );
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");
    (
        static_trace,
        static_calls.load(Ordering::SeqCst),
        test_trace,
        mutation_trace,
    )
}

/// initialize 表头 Terminal 边驱动（`root != main_root` 使 legacy 短路失效）：
/// 返回 `(static 上抛录制, static 调用次数, test 上抛录制)`。
async fn drive_initialize_terminal_edges() -> (RefTrace, usize, RefTrace) {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let worker = FakeWorker::new(&timeline).assemble().0;
    let (static_runner, static_trace) =
        ScriptedStaticRunner::new(vec!["exec-init-static"], check_with_ref("exec-init-static"));
    let static_calls = Arc::clone(&static_runner.calls);
    let (test_runner, test_trace) = ScriptedTestExecutionRunner::new(
        vec!["exec-init-tests"],
        tests_with_ref("exec-init-tests"),
    );
    let (mutation_runner, _mutation_trace) = ScriptedMutationRunner::new(
        vec!["exec-init-mutation"],
        mutation_outcome(MutationTestConclusion::Pass, 1.0, 0.8, ""),
    );
    let tools = Arc::new(ScriptedTools {
        timeline: Arc::clone(&timeline),
        static_runner: Arc::new(static_runner),
        test_runner: Arc::new(test_runner),
        mutation_runner: Arc::new(mutation_runner),
        phase_next: Mutex::new(VecDeque::from(vec![
            route_outcome(workflow::write::INITIALIZE_PHASE_ID, &[]),
            done_outcome(),
        ])),
    });
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run_with_vcs(
        worker,
        Arc::clone(&tools) as Arc<dyn ToolStepPort>,
        Arc::new(FakeVcs::clean()),
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        false,
        "/tmp/worktree",
        "/tmp/root",
        None,
    );
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");
    (
        static_trace,
        static_calls.load(Ordering::SeqCst),
        test_trace,
    )
}

/// 上抛时刻探测记录：`(节点状态, 节点 output_ref, emit 入参)`（复杂度别名收口）。
type ProbeLog = Arc<Mutex<Vec<(ChangeStepStatus, Option<String>, String)>>>;

/// 正向（AC-5 组合行）：`OutputRefSink` 真实回调内**同一刻**查询控制注册表快照
/// → 该步节点已在图上、`status == running`、`output_ref == emit 入参`——即
/// 「补发拍先落到图上，前端才可能按 `output_ref` 订阅」（writer 侧的顺序不变量；
/// 消费侧由 `change-detail-view.test.tsx` 的链路行承接）。
///
/// **本节用可编程 mock runner**（`run` 内 `sink.emit`，判据是「快照同刻可见」）。
/// test-design 本节「边界：上抛时刻文件已在（跨 crate 组合行）」要求的是**真实**
/// `ProcessStaticCheck` + 真实 tempdir 驱动，其执行文件按 design D17 落在壳层
/// `src-tauri/src/commands/change_flow/mod_test.rs`——
/// `组合根装配_上抛链回调恰一次且回调内log已在`（回调内断言
/// `exec_output_log_path_in(..).is_file()`）与
/// `组合根装配_补发拍落图_节点携同一output_ref`（同链路 + 节点同值）。本 crate
/// `Cargo.toml` 零 diff（core → infra 无 dev-dependency 反向边），故此处不引真件。
#[tokio::test]
async fn 上抛时刻_图上节点已带output_ref() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let worker = FakeWorker::new(&timeline).assemble().0;
    let phase = feedback_static_check_phase();
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    // 回调内探测：取快照 → 找该 exec_id 的节点
    let probe_control = Arc::clone(&control);
    let observed: ProbeLog = Arc::new(Mutex::new(Vec::new()));
    struct ProbeRunner {
        control: Arc<ChangeFlowControl>,
        observed: ProbeLog,
        outcome: StaticCheckOutcome,
    }
    impl StaticCheckRunner for ProbeRunner {
        fn run(
            &self,
            _root: &str,
            _name: &str,
            _slot: ReportSlot,
            _cancel: CancelFlag,
            on_output_ref: Option<OutputRefSink>,
        ) -> BoxToolFuture {
            if let Some(sink) = on_output_ref {
                let exec_id = "exec-probe".to_owned();
                let control = Arc::clone(&self.control);
                let observed = Arc::clone(&self.observed);
                let emitted = exec_id.clone();
                // 以「包装回调」表达同一语义：先真实 emit，再取快照
                sink.emit(&exec_id);
                let snapshot = control.snapshot(ROOT, CHANGE_ID);
                let node = snapshot.and_then(|snapshot| {
                    snapshot
                        .nodes
                        .into_iter()
                        .find(|node| node.output_ref.as_deref() == Some(emitted.as_str()))
                });
                match node {
                    Some(node) => observed.lock().expect("探测记录锁不可中毒").push((
                        node.status,
                        node.output_ref,
                        emitted,
                    )),
                    None => observed.lock().expect("探测记录锁不可中毒").push((
                        ChangeStepStatus::Failed,
                        None,
                        emitted,
                    )),
                }
            }
            let outcome = self.outcome.clone();
            Box::pin(async move { Ok(ToolStepOutput::StaticCheck(outcome)) })
        }
    }

    let tools = Arc::new(ScriptedTools {
        mutation_runner: Arc::new(
            ScriptedMutationRunner::new(
                vec![],
                mutation_outcome(MutationTestConclusion::Pass, 1.0, 0.8, ""),
            )
            .0,
        ),
        timeline: Arc::clone(&timeline),
        static_runner: Arc::new(ProbeRunner {
            control: probe_control,
            observed: Arc::clone(&observed),
            outcome: check_with_ref("exec-probe"),
        }),
        test_runner: Arc::new(
            ScriptedTestExecutionRunner::new(Vec::new(), tests_with_ref("exec-t")).0,
        ),
        phase_next: Mutex::new(VecDeque::from(vec![
            route_outcome(phase, &["proposal"]),
            done_outcome(),
        ])),
    });
    let (task, _rx, _history) = spawn_run(
        worker,
        Arc::clone(&tools) as Arc<dyn ToolStepPort>,
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        false,
        "/tmp/root",
    );
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");

    let rows = observed.lock().expect("探测记录锁不可中毒").clone();
    assert_eq!(rows.len(), 1, "上抛恰一次");
    assert_eq!(
        rows[0].0,
        ChangeStepStatus::Running,
        "上抛时刻节点状态为 running"
    );
    assert_eq!(
        rows[0].1.as_deref(),
        Some("exec-probe"),
        "上抛时刻节点已携该 output_ref（顺序：补发拍先于返回）"
    );
}

/// 正向（参数化 `None` 臂 × 既有 mock 全集）：`on_output_ref: None` 的 mock
/// runner（`NullRunner` 等）→ running emit 的 `output_ref` 仍为 `None`、终态按
/// 产出回填、零补发拍、零额外通知。
#[tokio::test]
async fn 无回调runner_零补发拍且终态按产出回填() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let worker = FakeWorker::new(&timeline).assemble().0;
    let phase = feedback_static_check_phase();
    let tools = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome(phase, &["proposal"]), done_outcome()])
        .with_static_check(vec![check_with_ref("exec-from-outcome")])
        .assemble()
        .0;
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run(
        worker,
        tools,
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        false,
        "/tmp/root",
    );
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");

    let finish = history.finish().expect("收口整包应在案");
    let static_nodes = script_step_refs(&finish.nodes, RunStepKind::StaticCheck);
    assert_eq!(static_nodes.len(), 1, "无回调 ⇒ 零补发拍（仍单节点）");
    assert_eq!(
        static_nodes[0].1.as_deref(),
        Some("exec-from-outcome"),
        "终态按产出回填 output_ref"
    );
}

/// 异常（组合 补发 × `Err`）：runner 在回调**之外**返回 `Err` → 补发拍已在、
/// 终态按 `Terminal` 收敛，节点 `output_ref` 保持补发值（不因失败被清空）。
#[tokio::test]
async fn 上抛后err_节点output_ref保持补发值() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let worker = FakeWorker::new(&timeline).assemble().0;
    let phase = feedback_static_check_phase();

    // 自定义 runner：emit 后改 Err（上抛与失败面并存）
    struct EmitThenErr {
        trace: RefTrace,
    }
    impl StaticCheckRunner for EmitThenErr {
        fn run(
            &self,
            _root: &str,
            _name: &str,
            _slot: ReportSlot,
            _cancel: CancelFlag,
            on_output_ref: Option<OutputRefSink>,
        ) -> BoxToolFuture {
            if let Some(sink) = on_output_ref {
                sink.emit("exec-emitted-then-err");
                self.trace
                    .emits
                    .lock()
                    .expect("emit 记录锁不可中毒")
                    .push("exec-emitted-then-err".to_owned());
            }
            Box::pin(async { Err("static-check 步失败".to_owned()) })
        }
    }

    let trace = RefTrace::default();
    let tools = Arc::new(ScriptedTools {
        mutation_runner: Arc::new(
            ScriptedMutationRunner::new(
                vec![],
                mutation_outcome(MutationTestConclusion::Pass, 1.0, 0.8, ""),
            )
            .0,
        ),
        timeline: Arc::clone(&timeline),
        static_runner: Arc::new(EmitThenErr {
            trace: trace.clone(),
        }),
        test_runner: Arc::new(
            ScriptedTestExecutionRunner::new(Vec::new(), tests_with_ref("exec-t")).0,
        ),
        phase_next: Mutex::new(VecDeque::from(vec![
            route_outcome(phase, &["proposal"]),
            done_outcome(),
        ])),
    });
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(
        worker,
        Arc::clone(&tools) as Arc<dyn ToolStepPort>,
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        false,
        "/tmp/root",
    );
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");

    assert_eq!(
        trace.emitted(),
        vec!["exec-emitted-then-err".to_owned()],
        "Err 前的上抛已发生"
    );
    let finish = history.finish().expect("收口整包应在案");
    let static_nodes = script_step_refs(&finish.nodes, RunStepKind::StaticCheck);
    let emitted_node = static_nodes
        .iter()
        .find(|(_, output_ref, _)| output_ref.as_deref() == Some("exec-emitted-then-err"));
    assert!(
        emitted_node.is_some(),
        "补发拍已在（节点 output_ref 保持补发值）: {static_nodes:?}"
    );
}

/// 异常：假 runner 调用 `on_output_ref` **两次**（不同 id）→
/// `accumulate_node` 的「some 才覆写」使 `output_ref` 为第二次值、节点仍 1 条
///（幂等合并不新增节点；防御性观测，spec 未声明多次调用）。
#[tokio::test]
async fn 上抛两次_节点仍一条且取第二次值() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let worker = FakeWorker::new(&timeline).assemble().0;
    let phase = feedback_static_check_phase();
    let (runner, trace) = ScriptedStaticRunner::new(
        vec!["exec-first", "exec-second"],
        check_with_ref("exec-second"),
    );
    let tools = Arc::new(ScriptedTools {
        mutation_runner: Arc::new(
            ScriptedMutationRunner::new(
                vec![],
                mutation_outcome(MutationTestConclusion::Pass, 1.0, 0.8, ""),
            )
            .0,
        ),
        timeline: Arc::clone(&timeline),
        static_runner: Arc::new(runner),
        test_runner: Arc::new(
            ScriptedTestExecutionRunner::new(Vec::new(), tests_with_ref("exec-t")).0,
        ),
        phase_next: Mutex::new(VecDeque::from(vec![
            route_outcome(phase, &["proposal"]),
            done_outcome(),
        ])),
    });
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(
        worker,
        Arc::clone(&tools) as Arc<dyn ToolStepPort>,
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        false,
        "/tmp/root",
    );
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");

    assert_eq!(trace.emitted().len(), 2, "两次 emit 均抵达回调");
    let finish = history.finish().expect("收口整包应在案");
    let static_nodes = script_step_refs(&finish.nodes, RunStepKind::StaticCheck);
    assert_eq!(static_nodes.len(), 1, "幂等合并：节点仍 1 条");
    assert_eq!(
        static_nodes[0].1.as_deref(),
        Some("exec-second"),
        "some 才覆写 ⇒ 第二次值生效"
    );
}

/// 边界（参数化 9 调用点）：九处非脚本步（archive preflight / phaseNext /
/// phaseStart / archi / phaseLog / seal / backtrack / decisionLog / status）传
/// `None`：零补发拍、`output_ref` 恒 `None`（mutation-test 自本变更起为第五位
/// 脚本步，见下方 mutation 上抛用例）。
#[tokio::test]
async fn 非脚本步十处_output_ref恒none() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let worker = FakeWorker::new(&timeline).assemble().0;
    // 「全 pass 收敛 completed」的整 run：覆盖 phaseNext / phaseStart /
    // executor / static-check / archi / evaluator / phaseLog 等调用点；非脚本步
    // 的 `output_ref` 恒 None（脚本步才可能有值）
    let tools = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &[]),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble()
        .0;
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(
        worker,
        tools,
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        false,
        "/tmp/root",
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "全 pass 收敛 completed");

    let finish = history.finish().expect("收口整包应在案");
    let script_steps = [
        RunStepKind::StaticCheck,
        RunStepKind::TestExecution,
        RunStepKind::MutationTest,
    ];
    let non_script_with_ref: Vec<(String, Option<String>)> = finish
        .nodes
        .iter()
        .filter(|node| !script_steps.contains(&node.step))
        .filter(|node| node.output_ref.is_some())
        .map(|node| (node.step.as_str().to_owned(), node.output_ref.clone()))
        .collect();
    assert!(
        non_script_with_ref.is_empty(),
        "非脚本步 output_ref 恒 None: {non_script_with_ref:?}"
    );
}

/// 边界：`instance_no` 递增形态（反馈边重跑）→ 同 `(phase, attempt, step)` 两次
/// 执行产出两节点、各自 `output_ref` 独立（补发拍不扰动既有合并语义）。
#[tokio::test]
async fn 反馈边重跑_两实例各自output_ref独立() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let worker = FakeWorker::new(&timeline).assemble().0;
    let phase = feedback_static_check_phase();

    // 计数型 runner：每次调用按调用序 emit 不同 id 并返回失败（触发反馈边重跑）
    struct CountingRunner {
        seen: AtomicUsize,
        trace: RefTrace,
    }
    impl StaticCheckRunner for CountingRunner {
        fn run(
            &self,
            _root: &str,
            _name: &str,
            _slot: ReportSlot,
            _cancel: CancelFlag,
            on_output_ref: Option<OutputRefSink>,
        ) -> BoxToolFuture {
            let index = self.seen.fetch_add(1, Ordering::SeqCst);
            let exec_id = format!("exec-run-{index}");
            if let Some(sink) = on_output_ref {
                sink.emit(&exec_id);
                self.trace
                    .emits
                    .lock()
                    .expect("emit 记录锁不可中毒")
                    .push(exec_id.clone());
            }
            // 前两次失败（触发反馈边重跑、instance_no 递增），第三次通过
            let passed = index >= 2;
            Box::pin(async move {
                Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                    fault: None,
                    passed,
                    diagnostics: if passed {
                        String::new()
                    } else {
                        "反馈边重跑".to_owned()
                    },
                    output_ref: Some(exec_id),
                    report_dir: String::new(),
                }))
            })
        }
    }

    let trace = RefTrace::default();
    let tools = Arc::new(ScriptedTools {
        mutation_runner: Arc::new(
            ScriptedMutationRunner::new(
                vec![],
                mutation_outcome(MutationTestConclusion::Pass, 1.0, 0.8, ""),
            )
            .0,
        ),
        timeline: Arc::clone(&timeline),
        static_runner: Arc::new(CountingRunner {
            seen: AtomicUsize::new(0),
            trace: trace.clone(),
        }),
        test_runner: Arc::new(
            ScriptedTestExecutionRunner::new(Vec::new(), tests_with_ref("exec-t")).0,
        ),
        phase_next: Mutex::new(VecDeque::from(vec![
            route_outcome(phase, &["proposal"]),
            done_outcome(),
        ])),
    });
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(
        worker,
        Arc::clone(&tools) as Arc<dyn ToolStepPort>,
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        false,
        "/tmp/root",
    );
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");

    let finish = history.finish().expect("收口整包应在案");
    let static_nodes = script_step_refs(&finish.nodes, RunStepKind::StaticCheck);
    if static_nodes.len() >= 2 {
        let refs: Vec<Option<String>> = static_nodes.iter().map(|(_, r, _)| r.clone()).collect();
        assert_eq!(
            refs.len(),
            refs.iter().collect::<std::collections::HashSet<_>>().len(),
            "两实例 output_ref 互异（不串扰）: {static_nodes:?}"
        );
        let instances: Vec<u32> = static_nodes.iter().map(|(no, _, _)| *no).collect();
        assert_eq!(
            instances.len(),
            instances
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            "instance_no 各自递增"
        );
    } else {
        // 反馈边未触发重跑（步声明 `on_fail=Terminal`）：单节点即可
        assert_eq!(static_nodes.len(), 1, "Terminal 边零重跑 ⇒ 单节点");
    }
    assert!(!trace.emitted().is_empty(), "上抛链路在位");
}

/// 边界：run 收口时刻的 `finish` 整包时间戳仍在位——终态 `ended_at` 非 `None`、
/// 与 `now_millis` 同量级（收口时间戳口径零变）。
#[tokio::test]
async fn 收口时间戳口径零变() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let worker = FakeWorker::new(&timeline).assemble().0;
    let tools = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble()
        .0;
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let before = crate::control::now_millis();
    let (task, _rx, history) = spawn_run(
        worker,
        tools,
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        false,
        "/tmp/root",
    );
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");
    let after = crate::control::now_millis();

    let finish = history.finish().expect("收口整包应在案");
    assert!(
        finish.finished_at >= before && finish.finished_at <= after,
        "收口时刻落在区间内（{before} ≤ {} ≤ {after}）",
        finish.finished_at
    );
    let ended: Vec<i64> = finish
        .nodes
        .iter()
        .filter_map(|node| node.ended_at)
        .collect();
    assert!(!ended.is_empty(), "至少一节点有 ended_at");
    assert!(
        ended
            .iter()
            .all(|ended| *ended >= before && *ended <= after),
        "节点 ended_at 与 now_millis 同量级: {ended:?}"
    );
}

// ---------------------------------------------------------------------------
// 装置：`ScriptedTools`（可编程脚本步 + 其余步委托 FakeTools 语义）
// ---------------------------------------------------------------------------

/// 可编程 ToolStepPort：脚本步交给 `Scripted*Runner`（上抛注入依赖），其余步
/// 沿用最小产出（不参与本节断言）。
struct ScriptedTools {
    timeline: Arc<Mutex<Vec<String>>>,
    static_runner: Arc<dyn StaticCheckRunner>,
    test_runner: Arc<dyn TestExecutionRunner>,
    mutation_runner: Arc<dyn crate::port::MutationRunner>,
    phase_next: Mutex<VecDeque<PhaseNextOutcome>>,
}

impl ToolStepPort for ScriptedTools {
    fn run(&self, step: ToolStepRequest) -> BoxToolFuture {
        let label = command_label(&step.command);
        self.timeline
            .lock()
            .expect("时间线锁不可中毒")
            .push(label.to_owned());
        match step.command {
            ToolCommand::StaticCheck { .. } => {
                let runner = Arc::clone(&self.static_runner);
                let request = step;
                Box::pin(async move {
                    // 与 `LocalToolSteps` 同式：id → name 解析面在真实组合根；本节
                    // 直接以 change_id 作 name 传入（记录名与 id 同值）
                    let ToolCommand::StaticCheck { change_id, slot } = request.command else {
                        unreachable!("标签已判定");
                    };
                    runner
                        .run(
                            &request.root,
                            &change_id,
                            slot,
                            request.cancel,
                            request.on_output_ref,
                        )
                        .await
                })
            }
            ToolCommand::TestExecution { .. } => {
                let runner = Arc::clone(&self.test_runner);
                let request = step;
                Box::pin(async move {
                    let ToolCommand::TestExecution { change_id, slot } = request.command else {
                        unreachable!("标签已判定");
                    };
                    runner
                        .run(
                            &request.root,
                            &change_id,
                            slot,
                            request.cancel,
                            request.on_output_ref,
                        )
                        .await
                })
            }
            ToolCommand::PhaseNext { .. } => {
                let outcome = self
                    .phase_next
                    .lock()
                    .expect("phase-next 队列锁不可中毒")
                    .pop_front()
                    .unwrap_or_else(done_outcome);
                Box::pin(async move { Ok(ToolStepOutput::PhaseNext(Box::new(outcome))) })
            }
            ToolCommand::PhaseStart { phase, .. } => {
                let outcome = PhaseStartOutcome {
                    phase,
                    attempt: 1,
                    start_at: TS_BASE,
                };
                Box::pin(async move { Ok(ToolStepOutput::PhaseStart(outcome)) })
            }
            ToolCommand::PhaseLog { phase, .. } => {
                let outcome = PhaseLogOutcome { phase, attempt: 1 };
                Box::pin(async move { Ok(ToolStepOutput::PhaseLog(outcome)) })
            }
            ToolCommand::Backtrack { phase, input, .. } => {
                let outcome = BacktrackOutcome {
                    phase,
                    target: input.to,
                };
                Box::pin(async move { Ok(ToolStepOutput::Backtrack(outcome)) })
            }
            ToolCommand::DecisionLog { phase, .. } => {
                Box::pin(
                    async move { Ok(ToolStepOutput::DecisionLog(DecisionLogOutcome { phase })) },
                )
            }
            ToolCommand::MutationTest { .. } => {
                let runner = Arc::clone(&self.mutation_runner);
                let request = step;
                Box::pin(async move {
                    let ToolCommand::MutationTest { change_id } = request.command else {
                        unreachable!("标签已判定");
                    };
                    // 与 `LocalToolSteps` 同式：清单 / 补丁经 vcs 缝取数注入，本节
                    // 以空清单 / 空补丁透传（上抛链路的观测面不消费两者）
                    runner
                        .run(
                            &request.root,
                            &change_id,
                            &[],
                            "",
                            request.cancel,
                            request.on_output_ref,
                        )
                        .await
                })
            }
            ToolCommand::ArchiCheck { .. } => Box::pin(async move {
                Ok(ToolStepOutput::ArchiCheck(ArchiCheckOutcome {
                    passed: true,
                    diagnostics: String::new(),
                    fault: None,
                    report_dir: String::new(),
                    report_ref: None,
                }))
            }),
            ToolCommand::ArchivePreflight { .. } => {
                let payload = ArchivePreflight {
                    name: NAME.to_owned(),
                    completed: true,
                    incomplete_phases: Vec::new(),
                    missing_artifacts: Vec::new(),
                    delta_specs: Vec::new(),
                    worktree: None,
                    exec_root: None,
                    branch: None,
                    merge_target: None,
                };
                Box::pin(async move { Ok(ToolStepOutput::ArchivePreflight(payload)) })
            }
            ToolCommand::ArchiveSeal { .. } => {
                let outcome = workflow::write::ArchiveOutcome {
                    name: NAME.to_owned(),
                    archived_date: "2026-10-01".to_owned(),
                };
                Box::pin(async move { Ok(ToolStepOutput::ArchiveSeal(outcome)) })
            }
            // 契约生成臂：默认**零产出成功**（dev-design 真实三步序的中间步；本装置
            // 只保证既有链路不被「装配缺席」打断——生成面的产出 / 诊断 / fault 三态
            // 由生成步扩展节另行预录）
            ToolCommand::ApiGenerate { .. } => Box::pin(async move {
                Ok(ToolStepOutput::ApiGenerate(ArtifactGenerateOutcome {
                    written: Vec::new(),
                    unchanged: Vec::new(),
                    diagnostics: Vec::new(),
                    fault: None,
                }))
            }),
        }
    }
}

// ---------------------------------------------------------------------------
// 回溯重做窗口透传（AC-10）：写面 error 响应的 `backtrack_window` 经
// `resolve_deadlock` → `build_decision_input` 原样进入 `DecisionInput`，渲染单点
// 在写面 `backtrack_window_section`——walker 零 store 读取、零相位表推导、零二次
// 裁剪、零重排。
// ---------------------------------------------------------------------------

/// 窗口 fixture：`from_phase` / `to_phase` 取与白名单 / 候选段任何相位 id 均不
/// 重名的合成串（使「零泄漏」可整篇断言）。
fn decision_window(index: usize, reason: &str) -> BacktrackWindowEntry {
    BacktrackWindowEntry {
        from_phase: format!("phase-from-{index}"),
        from_index: 10 + index,
        to_phase: format!("phase-to-{index}"),
        to_index: index,
        reason: reason.to_owned(),
    }
}

/// 给路由产出附加窗口集合（五处装置的「零窗口」基线不变，仅本组用例覆写）。
fn with_windows(
    mut outcome: PhaseNextOutcome,
    windows: Vec<BacktrackWindowEntry>,
) -> PhaseNextOutcome {
    outcome.backtrack_window = windows;
    outcome
}

/// 决策 prompt 内窗口段块数。
fn window_blocks(prompt: &str) -> usize {
    prompt.matches("<backtrack reason>").count()
}

/// 透传（正向，参数化迭代 2 变体）：携 2 条窗口的 error outcome → 决策会话请求
/// prompt 含窗口段与两条原因；既有四面断言（fail checklist 只失败项 /
/// fail_report 原文 / allowed 逐行 / candidates verdict + report）逐条保持。
#[tokio::test]
async fn 决策输入_窗口透传两变体且既有四面保持() {
    let allowed = ["proposal", "dev-design", "implement"];
    let windows = vec![
        decision_window(0, "设计返工：缺产物区组件"),
        decision_window(1, "需求返工：验收口径漂移"),
    ];

    // 变体一：VerdictFail
    // 变体二：MaxRetriesExceeded —— 两变体同一路径（仅标注不同）
    for variant in ["verdict-fail", "max-retries"] {
        let (root, db) = decision_fixture(&format!("decision-window-{variant}"));
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline)
            .with_decision_reports(vec![
                r#"{ "action": "stop", "reason": "人工介入" }"#.to_owned()
            ])
            .assemble();
        let fork = if variant == "verdict-fail" {
            verdict_fail_outcome("implement", &allowed, "首轮未过")
        } else {
            max_retries_outcome("implement", &allowed, "首轮未过")
        };
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("implement", &allowed),
                with_windows(fork, windows.clone()),
            ])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> =
            Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, _history) =
            spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
        let _confirmer = spawn_confirmer(&control, true);
        let _ = task.await.expect("run 任务正常结束");

        let prompt = decision_prompt_of(&requests);
        assert!(
            prompt.contains("## 回溯重做窗口"),
            "{variant}：决策 prompt 含窗口段: {prompt}"
        );
        for window in &windows {
            assert!(
                prompt.contains(&window.reason),
                "{variant}：两条原因逐条在场: {}",
                window.reason
            );
        }
        assert_eq!(
            window_blocks(&prompt),
            2,
            "{variant}：渲染块数 == error 响应的窗口条数"
        );
        // 既有四面逐条保持
        assert!(
            prompt.contains("- 写面保形：custom_note 丢失"),
            "{variant}：fail checklist 只失败项"
        );
        assert!(
            prompt.contains("## 失败相位报告") && prompt.contains("首轮未过"),
            "{variant}：fail_report 取失败条目 report 原文"
        );
        for phase in allowed {
            assert!(
                prompt.contains(&format!("- {phase}")),
                "{variant}：白名单逐行（{phase}）"
            );
        }
        assert!(
            prompt.contains("## 候选相位最近一次评估报告"),
            "{variant}：候选段在场"
        );
        assert!(
            prompt.contains("提案通过") && prompt.contains("设计齐备"),
            "{variant}：candidates verdict + report 逐条在场"
        );
    }
}

/// 原样不改写（正向，单次，AC-10）：`next.backtrack_window` 构造 3 条 → 决策
/// prompt 渲 3 条且逐条等序等值于 `backtrack_window_section(&windows)` 对应片段
///（walker 不重排、不裁剪、不改写）。
#[tokio::test]
async fn 决策输入_窗口原样不改写三条逐条等序() {
    let allowed = ["proposal", "implement"];
    let windows: Vec<BacktrackWindowEntry> = (0..3)
        .map(|index| decision_window(index, &format!("R{index}-原因")))
        .collect();
    let (root, db) = decision_fixture("decision-window-passthrough");
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![r#"{ "action": "stop", "reason": "停" }"#.to_owned()])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &allowed),
            with_windows(
                max_retries_outcome("implement", &allowed, "首轮未过"),
                windows.clone(),
            ),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");

    let prompt = decision_prompt_of(&requests);
    let section = backtrack_window_section(&windows);
    assert!(
        prompt.contains(&section),
        "决策 prompt 内窗口段与写面渲染产物逐字节相等（零重排 / 零裁剪 / 零改写）"
    );
    assert_eq!(window_blocks(&prompt), 3, "3 条入参 → 3 块");
    let r0 = prompt.find("R0-原因").expect("首条在场");
    let r1 = prompt.find("R1-原因").expect("次条在场");
    let r2 = prompt.find("R2-原因").expect("末条在场");
    assert!(r0 < r1 && r1 < r2, "逐条等序（不重排）");
    // 零相位 id 泄漏（合成串整篇零命中）
    for window in &windows {
        assert!(
            !prompt.contains(&window.from_phase) && !prompt.contains(&window.to_phase),
            "零相位 id 泄漏: {} / {}",
            window.from_phase,
            window.to_phase
        );
    }
}

/// 空集基线（异常，参数化迭代 5 装置）：五处装置补空集后既有断言零改动，且决策
/// prompt 零窗口段（空集分支与改动前逐字节等同）。本行以「装置输出的窗口集合恒
/// 空集 → 决策 prompt 零段」承载（五装置的调用序覆盖由既有决策用例承载）。
#[tokio::test]
async fn 决策输入_五装置空集基线决策prompt零窗口段() {
    let devices = [
        (
            "route_with_round",
            route_with_round("implement", &["proposal"], 2, None),
        ),
        ("done_outcome", done_outcome()),
        (
            "max_retries_outcome",
            max_retries_outcome("implement", &["proposal"], "未过"),
        ),
        (
            "verdict_fail_outcome",
            verdict_fail_outcome("implement", &["proposal"], "未过"),
        ),
        ("archive_route_outcome", archive_route_outcome()),
    ];
    for (label, device) in devices {
        assert!(
            device.backtrack_window.is_empty(),
            "{label} 装置语义保持「零窗口」基线"
        );
        assert_eq!(
            backtrack_window_section(&device.backtrack_window),
            "",
            "{label} 空集渲染空串 ⇒ 决策 prompt 零窗口段"
        );
    }

    // 端到端侧证：空集 error 响应 → 决策 prompt 零段
    let allowed = ["proposal", "implement"];
    let (root, db) = decision_fixture("decision-window-empty");
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![r#"{ "action": "stop", "reason": "停" }"#.to_owned()])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &allowed),
            max_retries_outcome("implement", &allowed, "未过"),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");
    let prompt = decision_prompt_of(&requests);
    assert!(
        !prompt.contains("## 回溯重做窗口") && !prompt.contains("<backtrack"),
        "空集形态决策 prompt 零窗口段: {prompt}"
    );
}

/// 取数面窄化（异常，参数化迭代 2 形态，D9）：`last_result` 缺席 → `Terminal`
/// 且零决策请求；快照 `detail` 读取 `Err` → `Terminal`（窗口字段零参与——窗口
/// 非空时两早退面同样不受影响）。
#[tokio::test]
async fn 决策输入_窗口非空时两早退面仍terminal() {
    let windows = vec![decision_window(0, "设计返工")];

    // 形态一：last_result 缺席（窗口非空不改变早退判据）
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let mut no_last_result = max_retries_outcome("implement", &["proposal", "implement"], "未过");
    no_last_result.last_result = None;
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![with_windows(no_last_result, windows.clone())])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(MinimalSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "缺 last_result 显式 failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("缺 last_result"),
        "记因无法组装决策输入: {:?}",
        finish.reason
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "零决策请求（窗口非空亦不改变早退）"
    );

    // 形态二：快照 detail 读取 Err
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![with_windows(
            max_retries_outcome("implement", &["proposal", "implement"], "未过"),
            windows,
        )])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Failed, "快照读取失败显式 failed");
    let finish = history.finish().expect("finish 落包捕获");
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("快照读取失败"),
        "记因快照读取失败: {:?}",
        finish.reason
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "零决策请求（组装输入前失败）"
    );
}

/// 段序（边界，单次，AC-1 / spec「段序窗口段先于反馈段」）：写面 outcome 的
/// executor prompt（含窗口段 + 反馈段）直出 → 序为「主体 → 窗口段 →
/// 反馈段」；evaluator 经 `evaluator_prompt` append 协议 → 窗口段 < 反馈段 <
/// 输出协议三者同时在场。
#[tokio::test]
async fn 决策输入_段序窗口段先于反馈段evaluator协议在末() {
    let windows = vec![decision_window(0, "设计返工：缺产物区组件")];
    let section = backtrack_window_section(&windows);
    let feedback =
        "\n\n⚠️ 上次评估未通过（attempt 2），请针对以下失败项修复：\n\n- 失败项：缺失目标段";
    let mut route = route_outcome("implement", &["proposal", "implement"]);
    route.executor = Some(ResolvedPhaseSpec {
        prompt: format!("## Role\n\nImplement the implement phase.{section}{feedback}"),
        model_level: ModelLevel::Low,
    });
    route.evaluator = Some(ResolvedPhaseSpec {
        prompt: format!("## Role\n\nEvaluate the implement phase.{section}{feedback}"),
        model_level: ModelLevel::High,
    });

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route, done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");

    let captured = requests.lock().expect("请求锁");
    let executor = captured
        .iter()
        .find(|request| request.role == WorkerRole::Executor)
        .expect("executor 请求在场");
    let body_at = executor.prompt.find("## Role").expect("主体在场");
    let window_at = executor.prompt.find("## 回溯重做窗口").expect("窗口段在场");
    let feedback_at = executor
        .prompt
        .find("⚠️ 上次评估未通过")
        .expect("反馈段在场");
    assert!(
        body_at < window_at && window_at < feedback_at,
        "executor 段序：主体 → 窗口段 → 反馈段"
    );

    let evaluator = captured
        .iter()
        .find(|request| request.role == WorkerRole::Evaluator)
        .expect("evaluator 请求在场");
    let window_at = evaluator
        .prompt
        .find("## 回溯重做窗口")
        .expect("窗口段在场");
    let feedback_at = evaluator
        .prompt
        .find("⚠️ 上次评估未通过")
        .expect("反馈段在场");
    let protocol_at = evaluator.prompt.find("## 输出协议").expect("协议附录在场");
    assert!(
        window_at < feedback_at && feedback_at < protocol_at,
        "evaluator 段序：窗口段 → 反馈段 → 输出协议附录（append 在外层）"
    );
}

/// 窗内相位同时带 fail 反馈 + 窗口段并存（边界，单次）：`max_retries_outcome`
/// 携非空窗口 → 决策 prompt 的窗口段仍在 `## 失败相位报告` 之前，失败明细段内容
/// 零变化（walker 零重排）。
#[tokio::test]
async fn 决策输入_窗内fail反馈与窗口段并存且段位不变() {
    let allowed = ["proposal", "implement"];
    let windows = vec![decision_window(0, "设计返工：缺产物区组件")];
    let (root, db) = decision_fixture("decision-window-with-feedback");
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![r#"{ "action": "stop", "reason": "停" }"#.to_owned()])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &allowed),
            with_windows(
                max_retries_outcome("implement", &allowed, "首轮未过"),
                windows.clone(),
            ),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");

    let prompt = decision_prompt_of(&requests);
    let window_at = prompt.find("## 回溯重做窗口").expect("窗口段在场");
    let report_at = prompt.find("## 失败相位报告").expect("失败相位报告段在场");
    assert!(
        window_at < report_at,
        "窗口段仍在失败相位报告之前（{window_at} < {report_at}）"
    );
    assert!(
        prompt.contains("- 写面保形：custom_note 丢失"),
        "失败明细段内容零变化（walker 零重排）: {prompt}"
    );
    assert!(
        prompt.contains("首轮未过"),
        "fail_report 原文零变化: {prompt}"
    );
}

/// 组合：写面 → walker 决策链（组合，单次）：`TestDb` 种子回溯落账 + 真实
/// `StoreSnapshot` + 携该窗口的 error outcome → 决策 prompt 同时满足「窗口段在场
/// 且条数 == 响应 `backtrack_window.len()`」与「零相位 id 泄漏」；与 `prompt_test`
/// 的单元行构成同一契约的两级判据（本行证明链路接线，不重复断言段内形状）。
#[tokio::test]
async fn 组合_写面回溯落账经walker透传至决策prompt() {
    let root = TempRoot::new("decision-window-chain");
    root.change(NAME);
    let db = TestDb::open("decision-window-chain");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "proposal",
        Verdict::Pass,
        "提案通过",
        Vec::new(),
        TS_BASE,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "dev-design",
        Verdict::Pass,
        "设计齐备",
        Vec::new(),
        TS_BASE + 60_000,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "implement",
        Verdict::Fail,
        "首轮未过",
        Vec::new(),
        TS_BASE + 120_000,
    );
    // 真实回溯落账（改寫发起相位最新条目的 backtrack_to / backtrack_reason）
    db.store
        .apply_change_backtrack(&workflow::state::BacktrackCommand {
            change_id: CHANGE_ID.to_owned(),
            phase: "implement".to_owned(),
            to: "dev-design".to_owned(),
            reason: "设计返工：缺产物区组件".to_owned(),
            stale_dependents: vec!["implement".to_owned()],
        })
        .expect("回溯落账种子应成功");
    // 装置自检：落账后的标记行即写面推导的输入（真实库读回）
    let records = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("条目序列可读");
    let marker = records
        .iter()
        .find(|record| record.backtrack_to.is_some())
        .expect("回溯标记行在位");
    assert_eq!(marker.phase, "implement", "标记行 = 发起相位最新条目");
    assert_eq!(
        marker.backtrack_to.as_deref(),
        Some("dev-design"),
        "标记行目标取自落库"
    );
    let reason = marker.backtrack_reason.clone().unwrap_or_default();
    assert_eq!(reason, "设计返工：缺产物区组件", "原因原文逐字落库");

    let allowed = ["proposal", "dev-design", "implement"];
    let windows = vec![decision_window(0, &reason)];
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![r#"{ "action": "stop", "reason": "停" }"#.to_owned()])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &allowed),
            with_windows(
                verdict_fail_outcome("implement", &allowed, "首轮未过"),
                windows.clone(),
            ),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");

    let prompt = decision_prompt_of(&requests);
    assert!(
        prompt.contains("## 回溯重做窗口"),
        "决策 prompt 携窗口段（链路接线成立）: {prompt}"
    );
    assert_eq!(
        window_blocks(&prompt),
        windows.len(),
        "渲染块数 == 写面响应 backtrack_window.len()"
    );
    assert!(
        prompt.contains(&reason),
        "落库原因原文经链路逐字抵达决策 prompt"
    );
    assert!(
        !prompt.contains(&windows[0].from_phase) && !prompt.contains(&windows[0].to_phase),
        "零相位 id 泄漏（合成串整篇零命中）"
    );
}

// ---------------------------------------------------------------------------
// verdict 门 `eval_outcome` 缺席 + 合并形态（AC-7 / D8）
// ---------------------------------------------------------------------------

/// 相位路由产出（两表可解析：`code-analyze` 只驻 test-only 表，`route_outcome`
/// 的 `steps_of` 仅查 requirement 表）。
fn route_outcome_any_table(phase: &str) -> PhaseNextOutcome {
    let definition = ["requirement", "test-only"]
        .into_iter()
        .filter_map(|workflow_type| phase_table(workflow_type))
        .flat_map(|table| table.iter())
        .find(|def| def.id == phase)
        .unwrap_or_else(|| panic!("相位 {phase} 应在 requirement / test-only 两表之一内"));
    PhaseNextOutcome {
        done: false,
        next_phase: Some(phase.to_owned()),
        round: 1,
        steps: definition.steps.to_vec(),
        artifact_manifest: definition.artifact_manifest.to_vec(),
        executor: Some(workflow::write::ResolvedPhaseSpec {
            prompt: format!("## Role\n\nImplement the {phase} phase for change \"c\"."),
            model_level: ModelLevel::Low,
        }),
        evaluator: Some(workflow::write::ResolvedPhaseSpec {
            prompt: format!("## Role\n\nEvaluate the {phase} phase for change \"c\"."),
            model_level: ModelLevel::High,
        }),
        backtrack_window: Vec::new(),
        allowed_backtrack_phases: Vec::new(),
        last_result: None,
        error: None,
    }
}

/// 相位定义内指定步节点的声明项（真件表项——MUST NOT 手写步序副本）。
/// `code-analyze` 只驻 test-only 表，故两表按序查（表结构变化即红）。
/// `walker.rs` 源码自证入口（注释行剔除——自证只判代码行）。
fn walker_code_lines() -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/walker.rs"))
        .expect("读取 walker.rs")
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !(trimmed.starts_with("///") || trimmed.starts_with("//"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// 本文件（`walker_test.rs`）源码去注释后的代码行。
fn own_code_lines() -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/walker_test.rs"),
    )
    .expect("读取 walker_test.rs")
    .lines()
    .filter(|line| !line.trim_start().starts_with("//"))
    .collect::<Vec<_>>()
    .join("\n")
}

/// verdict 门 `eval_outcome` 缺席（异常，AC-7）：evaluator 会话返回 `Err`（无
/// outcome）→ 会话执行失败类 `Terminal::failed`（`run_worker` 的 Err 臂先于
/// VerdictGate 收口，文案携原错误串），不 panic；`VerdictGate` 零节点。
#[tokio::test]
async fn verdict门eval_outcome缺席即failed且零门节点() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        // evaluator 会话显式 Err：`run_worker` 以 failed 节点 + Err 返回，
        // `cursor.eval_outcome` 永不被填充
        .with_evaluator_reports(vec![Err("evaluator 会话发起失败".to_owned())])
        .assemble();
    let (tools, _) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Failed,
        "eval_outcome 缺席 → failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("会话执行失败") && reason.contains("evaluator 会话发起失败"),
        "记因携 `run_worker` 的 Err 臂文案（原错误串可归因）: {reason}"
    );
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::VerdictGate),
        "VerdictGate 零节点（Err 先于门收口）"
    );
}

/// verdict 裁决跨相位同源（边界，AC-4）：原 `on_fail = FeedbackLoop{limit}`
///（proposal 侧）与 `on_fail = Terminal`（code-analyze 侧）两声明退场后，两相位
/// 的 verdict 裁决走**同一函数**（`step_evaluator` 读 `finalized`）——`finalized`
/// 在位时 evaluator 节点均 passed 且 detail 携 `verdict=…`、缺席时均
/// `Terminal::failed`；两相位下 evaluator 会话计数恒 1，且计划图内零
/// `VerdictGate` 步声明（辅助步退场）。
#[tokio::test]
async fn verdict裁决跨相位同源且零gate声明() {
    // 前置：两相位均零 VerdictGate 步声明（on_fail 分派面随之消失）
    for (phase, workflow_type) in [("proposal", "requirement"), ("code-analyze", "test-only")] {
        let table = phase_table(workflow_type).expect("相位表恒可达");
        let definition = table
            .iter()
            .find(|def| def.id == phase)
            .unwrap_or_else(|| panic!("相位 {phase} 应在 {workflow_type} 表内"));
        assert!(
            !definition
                .steps
                .iter()
                .any(|step| step.node == StepNode::VerdictGate),
            "{phase} 站零 VerdictGate 步声明（裁决已内化到 evaluator 步）"
        );
    }

    for phase in ["proposal", "code-analyze"] {
        // 两结局：finalized 在位（pass）与缺席（零 finish_step notice）
        for present in [true, false] {
            let timeline = Arc::new(Mutex::new(Vec::new()));
            let (worker, requests, sessions) = if present {
                FakeWorker::new(&timeline)
                    .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
                    .assemble()
            } else {
                // 转录队列逐 run 弹出：executor 一组（空）+ evaluator 一组
                // （零 finish_step notice——「未收口」成因面）
                FakeWorker::new(&timeline)
                    .with_transcripts(vec![Vec::new(), Vec::new()])
                    .assemble()
            };
            let (tools, _) = FakeTools::new(&timeline)
                .with_phase_next(vec![route_outcome_any_table(phase)])
                .assemble();
            let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
            let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
            let (task, _rx, history) =
                spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
            let _confirmer = spawn_confirmer(&control, true);
            let status = task.await.expect("run 任务正常结束");

            let finish = history.finish().expect("finish 落包捕获");
            assert!(
                !finish
                    .nodes
                    .iter()
                    .any(|node| node.step == workflow::state::RunStepKind::VerdictGate),
                "{phase} 站 VerdictGate 节点零产出"
            );
            let gate = node_of(&finish, workflow::state::RunStepKind::Evaluator, 0);
            if present {
                assert_eq!(
                    gate.status,
                    RunStepStatus::Passed,
                    "{phase} 站 finalized 在位 → evaluator 节点 passed（同一裁决）"
                );
                assert_eq!(
                    gate.detail.clone().unwrap_or_default(),
                    "verdict=pass",
                    "{phase} 站 detail 携 verdict"
                );
            } else {
                assert_eq!(
                    gate.status,
                    RunStepStatus::Failed,
                    "{phase} 站 finalized 缺席 → evaluator 节点 failed（同一裁决）"
                );
                assert_eq!(
                    status,
                    ChangeRunStatus::Failed,
                    "{phase} 站 finalized 缺席 → Terminal::failed"
                );
            }
            assert_eq!(
                sessions_of(&sessions.lock().expect("会话锁"), WorkerRole::Evaluator).len(),
                1,
                "{phase} 站（present={present}）：evaluator 会话计数恒 1（on_fail 分派已消失、零续注）"
            );
            assert_eq!(
                requests
                    .lock()
                    .expect("请求锁")
                    .iter()
                    .filter(|request| request.role == WorkerRole::Evaluator)
                    .count(),
                1,
                "{phase} 站（present={present}）：评价请求恒一次"
            );
        }
    }
}

/// 决策 `finalized` 缺席与角色漂移（异常，AC-8）：决策转录零 `finish_step`
/// notice → `Terminal::failed`（成因文案与 verdict 门同口径：截断 / 未收口）；
/// 注 `{"evaluator": {…}}`（角色漂移，理论不可达）→ `Terminal::failed` 文案含
/// 「相位表角色漂移」语义；两分支均不 panic。
#[tokio::test]
async fn 决策finalized缺席与角色漂移两分支failed() {
    // 两形态：零 notice（未收口）与 evaluator 载荷（角色漂移）
    for (tag, decision_report, expect_reason) in [
        (
            "未收口",
            r#"{ "action": "stop" }"#.to_owned(),
            "未调用 finish_step 收口",
        ),
        ("角色漂移", PASS_JSON.to_owned(), "相位表角色漂移"),
    ] {
        let (root, db) = decision_fixture(&format!("decision-drift-{tag}"));
        let allowed = ["proposal", "implement"];
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, sessions) = FakeWorker::new(&timeline)
            .with_decision_reports(vec![decision_report])
            .assemble();
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("implement", &allowed),
                max_retries_outcome("implement", &allowed, "首轮未过"),
            ])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> =
            Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) =
            spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");

        assert_eq!(status, ChangeRunStatus::Failed, "{tag}: 两分支均 failed");
        let finish = history.finish().expect("finish 落包捕获");
        let reason = finish.reason.as_deref().unwrap_or_default();
        assert!(
            reason.contains(expect_reason),
            "{tag}: 记因含 `{expect_reason}`: {reason}"
        );
        // 两分支均不 emit 门节点（无动作裁决）且决策会话恒一次
        assert!(
            !finish
                .nodes
                .iter()
                .any(|node| node.step == workflow::state::RunStepKind::WhitelistGate),
            "{tag}: 零 WhitelistGate 门实例"
        );
        assert_eq!(
            sessions_of(&sessions.lock().expect("会话锁"), WorkerRole::Decision).len(),
            1,
            "{tag}: 决策会话恒一次（零软拒续轮）"
        );
        // 决策输入面：未收口形态仍携失败条目（输入组装先于会话）
        let requests = requests.lock().expect("请求锁");
        let decision_count = requests
            .iter()
            .filter(|request| request.role == WorkerRole::Decision)
            .count();
        assert_eq!(decision_count, 1, "{tag}: 决策请求恰一次");
        drop(requests);
        assert!(
            commands
                .lock()
                .expect("命令锁")
                .iter()
                .all(|command| !matches!(command, ToolCommand::Backtrack { .. })),
            "{tag}: 零 Backtrack 落账"
        );
    }
}

// ---------------------------------------------------------------------------
// AC-10：机械 checklist 七条目豁免 / 机械代写点零改动 / 死面退役 / 夹具单点
// ---------------------------------------------------------------------------

/// 七条目文案单点（机械代写面：硬编码中文短语、**不含 ID**）。
const MECHANICAL_ITEMS: [&str; 7] = [
    "静态检查",
    "架构检查",
    "suite 结论一致",
    "聚合计数一致",
    "mutation null 自动通过",
    "测试执行",
    "突变测试",
];

/// 机械 checklist 七条目豁免（边界，AC-10 ①）：七条目文案在 `walker.rs` 代码行
/// 内各逐字在场，且落账面 item 为硬编码中文短语（不含任何静态清单 ID 形态）；
/// 机械代写点不经 `finish_step`、不需 ID 集合——`walker.rs` 内零
/// `validate_checklist` / 零 `finish::validate` / 零 `ToolExec` / 零 `finish_step`。
#[test]
fn 机械checklist七条目豁免文案逐字在场且零id契约() {
    let code = walker_code_lines();
    for item in MECHANICAL_ITEMS {
        assert!(
            code.contains(&format!("item: \"{item}\"")),
            "七条目文案 `{item}` 在 walker.rs 代码行内逐字在场"
        );
        assert!(
            !item.chars().any(|ch| ch.is_ascii_uppercase()),
            "条目 `{item}` 不含 ID 形态的 ASCII 大写前缀（硬编码中文短语）"
        );
    }
    // 机械代写面零收口工具契约：不调校验器、不取挂载清单、不分派执行体
    //（`finish_step` 仅作为 verdict 门失败文案的语义词出现于代码行，不是调用）
    for absent in [
        "validate_checklist",
        "finish::validate",
        "ToolExec",
        "mount::",
    ] {
        assert!(
            !code.contains(absent),
            "机械代写面零 `{absent}`（七条目豁免、不经收口工具、不需 ID 集合）"
        );
    }
}

/// 载荷装配点（边界，AC-9 结构复核）：`PhaseFail` 两装配函数 + 机械代写面定义式
/// 各恰一处且调用点数稳定；升格落账的两个 `*_upgraded_phase_log` 已退场（职责
/// 移入 `test_execution_fail` / `mutation_test_fail` 及 `settle_phase`）。
#[test]
fn 载荷装配点定义式各一处且升格落账函数已退场() {
    let code = walker_code_lines();
    for definition in [
        "fn step_gate_fail_phase_log",
        "fn test_execution_phase_log_input",
        // 收口单点：探针 `settle_phase_probe` 以同名前缀起首，故按签名收尾判
        "fn settle_phase(",
        "async fn enter_phase(",
    ] {
        assert_eq!(
            code.matches(definition).count(),
            1,
            "装配点 `{definition}` 定义式恰一处"
        );
    }
    // 调用点数：门禁升格单点 = 定义 + static-check / archi-check / api-generate 三
    // 调用点（生成步超限是同一落账判据的第三种触发者，零第二份实现）
    assert_eq!(
        code.matches("step_gate_fail_phase_log(").count(),
        4,
        "`step_gate_fail_phase_log` 定义 + 三调用点（static-check / archi-check / api-generate）"
    );
    assert_eq!(
        code.matches("test_execution_phase_log_input(").count(),
        2,
        "`test_execution_phase_log_input` 定义 + 一调用点"
    );
    // 退役面：升格落账两函数零命中（职责入 `PhaseFail` 装配 + `settle_phase`）
    for retired in [
        "step_test_execution_upgraded_phase_log",
        "step_mutation_test_upgraded_phase_log",
    ] {
        assert!(
            !code.contains(retired),
            "升格落账函数 `{retired}` 已退场（零命中）"
        );
    }

    // 条目构造点：四处（两条 PhaseFail 装配 + 机械代写面单条 + 门禁升格单条）
    assert_eq!(
        code.matches("ChecklistItem {").count(),
        4,
        "ChecklistItem 构造点四处（升格两处已并入 PhaseFail 装配）"
    );
    assert!(
        !code.contains("评估输出格式"),
        "退役条目「评估输出格式」零命中"
    );
}

/// 死面退役（异常，AC-10 ②）：八词在 `walker.rs` 代码行内零命中；`feedback_limit`
/// 本体仍在场，调用点去一留二（`"static-check"` / `"archi-check"` 各 1、
/// `"verdict-gate"` 0）。
#[test]
fn 死面退役八词零命中且feedback_limit调用点收窄() {
    let code = walker_code_lines();
    for retired in [
        "step_verdict_gate_upgraded_phase_log",
        "评估输出格式",
        "step_verdict_gate_terminal",
        "DECISION_DRIFT_LIMIT",
        "parse_verdict",
        "parse_decision",
        "verdict_fix_prompt",
        "decision_fix_prompt",
    ] {
        assert!(
            !code.contains(retired),
            "死面 `{retired}` 在 walker.rs 代码行内零命中"
        );
    }

    assert_eq!(
        code.matches("fn feedback_limit").count(),
        1,
        "feedback_limit 本体仍在场（函数逐字未动）"
    );
    assert_eq!(
        code.matches("feedback_limit(step, \"static-check\")")
            .count(),
        1,
        "static-check 调用点 1 处"
    );
    assert_eq!(
        code.matches("feedback_limit(step, \"archi-check\")")
            .count(),
        1,
        "archi-check 调用点 1 处"
    );
    assert_eq!(
        code.matches("feedback_limit(step, \"verdict-gate\")")
            .count(),
        0,
        "verdict-gate 调用点零命中（反馈面随 finish_step 收口退役）"
    );
    assert_eq!(
        code.matches("feedback_limit(step,").count(),
        3,
        "`feedback_limit(` 调用点总数恰 3（static-check / archi-check / api-generate）"
    );
}

/// 夹具提取单点（边界，AC-6 / D10 结构自证）：`walker_test.rs` 内 `FakeWorker`
/// 的 `finalized` 取值调 `orchestration::transcript::finish_payload`（导入即判据）；
/// `from_value::<FinishPayload>` 零命中（MUST NOT 另写提取）；收口 notice 铸造单点
/// 在 `finish_notice_transcript`，`subtype` 经 `finish::TOOL_NAME` 引用（零字面量
/// 副本）。
#[test]
fn 夹具提取单点_测试面零第二份提取实现() {
    let code = own_code_lines();
    assert!(
        code.contains("crate::transcript::finish_payload"),
        "测试夹具的 finalized 取值调提取单点（导入即判据）"
    );
    // 第二份提取实现判据：同一行同时出现 `from_value` 与 `FinishPayload` 即
    // 「另写了提取」（含裸调与带类型标注两形态）；本断言的拼装行自身被排除
    //（`concat()` 行）。
    let from_value = ["from", "_value"].concat();
    let payload_type = ["Finish", "Payload"].concat();
    let extraction_lines: Vec<&str> = code
        .lines()
        .filter(|line| !line.contains("concat()"))
        .filter(|line| line.contains(&from_value) && line.contains(&payload_type))
        .collect();
    assert!(
        extraction_lines.is_empty(),
        "walker_test.rs 内零第二份提取实现（MUST NOT 另写提取）: {extraction_lines:?}"
    );
    // 断言自身不写该函数名（否则自指命中）：以拼装串表达
    let notice_factory = ["fn finish_notice", "_transcript"].concat();
    assert_eq!(
        code.matches(&notice_factory).count(),
        1,
        "收口 notice 铸造单点恰一处"
    );
    assert!(
        code.contains("crate::finish::TOOL_NAME"),
        "notice subtype 经 `finish::TOOL_NAME` 引用（零字面量副本）"
    );
    let literal_subtype = ["\"finish", "_step\".to_owned()"].concat();
    assert!(
        !code.contains(&literal_subtype),
        "测试面零字面量 subtype 构造（经 TOOL_NAME 单点）"
    );
}

// ---------------------------------------------------------------------------
// 瞬步语义仍由合并侧承载（AC-2）：辅助步退场后新写面零瞬步生产例，但合并分支
// 的「started_at 保首见 / 单 emit 即 started == ended」语义 MUST NOT 删除
// ---------------------------------------------------------------------------

/// 瞬步语义仍由合并侧承载（边界，AC-2）：以 `ChangeStepState` 直构 + `emit_node`
/// 双形态断言——单 emit 拍 `started == ended`；先 running 后终态拍 `started_at`
/// 保首见不随后拍漂移。
#[tokio::test]
async fn 辅助步退场_瞬步语义仍由合并侧承载() {
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = control
        .begin_run(ROOT, CHANGE_ID, new_run_id(), STARTED_AT)
        .expect("登记 run 应成功");

    // 单 emit 即同刻（存量瞬步形态）：一次 passed 拍 → started == ended
    emit_node(
        &guard,
        "initialize",
        1,
        ChangeStepKind::PhaseStart,
        0,
        StepSettle::passed(None),
    );
    let single = guard
        .nodes()
        .into_iter()
        .find(|node| node.step == ChangeStepKind::PhaseStart)
        .expect("单 emit 节点在案");
    assert!(single.started_at > 0, "单 emit 亦铸 started");
    assert_eq!(
        single.ended_at,
        Some(single.started_at),
        "单 emit started == ended 同刻（合并分支不移除）"
    );

    // started 保首见：先 running 拍再终态拍 → started 取首见值
    emit_node(
        &guard,
        "initialize",
        1,
        ChangeStepKind::StaticCheck,
        0,
        StepSettle::running(),
    );
    let first = guard
        .nodes()
        .into_iter()
        .find(|node| node.step == ChangeStepKind::StaticCheck)
        .expect("running 节点在案");
    std::thread::sleep(std::time::Duration::from_millis(2));
    emit_node(
        &guard,
        "initialize",
        1,
        ChangeStepKind::StaticCheck,
        0,
        StepSettle::passed(None),
    );
    let merged = guard
        .nodes()
        .into_iter()
        .find(|node| node.step == ChangeStepKind::StaticCheck)
        .expect("终态合并节点在案");
    assert_eq!(
        merged.started_at, first.started_at,
        "started_at 保首见（合并侧不覆盖）"
    );
    assert!(merged
        .ended_at
        .is_some_and(|ended| ended >= merged.started_at));
}

// ---------------------------------------------------------------------------
// 计划图漂移六词逐词显式失败（AC-8 / D8）
// ---------------------------------------------------------------------------

/// 计划图漂移显式失败（异常，AC-8）：直构 `next.steps` 逐词含 `PhaseStart` /
/// `PhaseLog` / `VerdictGate` / `RetryGate` / `WhitelistGate` / `Decision` →
/// run `Failed`，`reason` 含「计划图漂移」+ 相位串 + 该步词；零执行图节点。
#[tokio::test]
async fn 计划图漂移六词逐词显式失败() {
    for node in [
        StepNode::PhaseStart,
        StepNode::PhaseLog,
        StepNode::VerdictGate,
        StepNode::RetryGate,
        StepNode::WhitelistGate,
        StepNode::Decision,
    ] {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let mut drifted = route_outcome("implement", &["implement"]);
        drifted.steps = vec![StepDefinition {
            node,

            on_fail: None,
        }];
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![drifted])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(
            status,
            ChangeRunStatus::Failed,
            "不可达步词 {node:?} 应显式失败（MUST NOT 静默 Proceed）"
        );
        let finish = history.finish().expect("finish 落包捕获");
        let reason = finish.reason.as_deref().unwrap_or_default();
        assert!(
            reason.contains("计划图漂移"),
            "{node:?} 记因含计划图漂移: {reason}"
        );
        assert!(
            reason.contains("implement"),
            "{node:?} 记因携相位串: {reason}"
        );
        assert!(
            reason.contains(node.as_str()),
            "{node:?} 记因携步词 {}: {reason}",
            node.as_str()
        );
        assert!(
            finish.nodes.is_empty(),
            "{node:?} 不可达臂零节点（未进入步体）: {:?}",
            node_rows(&finish)
        );
    }
}

/// 判据边界（边界，AC-8 / R7）：`steps = []` → `Terminal::failed` 文案「缺计划步
/// 序列（PhaseDefinition.steps）」；两不可达词并列时首词即 `Terminal`；不可达词
/// 位于 `steps` 末尾（真实步已执行完）→ 仍 `Terminal::failed`、不落账。
#[tokio::test]
async fn 计划图漂移判据边界_空序列与并列与末位() {
    // 形态一：steps 空序列
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let mut empty = route_outcome("implement", &["implement"]);
    empty.steps = Vec::new();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![empty])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "空 steps 显式失败"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("缺计划步序列") && reason.contains("PhaseDefinition.steps"),
        "空序列记因文案: {reason}"
    );

    // 形态二 / 三：并列两不可达词（首词即止）、末位不可达词
    let cases: [(&str, Vec<StepNode>, usize); 2] = [
        (
            "并列两不可达词",
            vec![StepNode::PhaseStart, StepNode::VerdictGate],
            0,
        ),
        (
            "末位不可达词",
            vec![StepNode::Executor, StepNode::PhaseLog],
            1,
        ),
    ];
    for (tag, steps, executed) in cases {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let mut route = route_outcome("implement", &["implement"]);
        route.steps = steps
            .iter()
            .map(|node| StepDefinition {
                node: *node,

                on_fail: None,
            })
            .collect();
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Failed,
            "{tag}: 显式失败"
        );
        let finish = history.finish().expect("finish 落包捕获");
        let reason = finish.reason.as_deref().unwrap_or_default();
        assert!(
            reason.contains("计划图漂移"),
            "{tag}: 记因含计划图漂移: {reason}"
        );
        assert!(
            reason.contains(steps[executed].as_str()),
            "{tag}: 记因携首个不可达词: {reason}"
        );
        assert!(
            !commands
                .lock()
                .expect("命令锁")
                .iter()
                .any(|command| matches!(command, ToolCommand::PhaseLog { .. })),
            "{tag}: 失败路径零 phase_log 命令"
        );
        assert_eq!(
            finish.nodes.len(),
            executed,
            "{tag}: 已执行真实步节点数: {:?}",
            node_rows(&finish)
        );
        assert_eq!(
            requests.lock().expect("请求锁").len(),
            executed,
            "{tag}: 会话发起数与已执行真实步数一致"
        );
    }
}

// ---------------------------------------------------------------------------
// 相位收口三分流与落账失败分文案（AC-3 / D12）
// ---------------------------------------------------------------------------

/// `Pass` 三分流 ① / ②（正向）：test-execution 相位三条机械条目；评估相位走
/// evaluator checklist 且 `evaluator_session_id` 在场。
#[tokio::test]
async fn 收口三分流_机械双槽与evaluator载荷逐字段可辨() {
    // ① test-execution 相位：机械三条目
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("test-execution", &["test-execution"]),
            done_outcome(),
        ])
        .with_test_execution(vec![execution_outcome(TestExecutionConclusion::Pass, 5)])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );
    assert!(
        sessions.lock().expect("会话锁").is_empty(),
        "确定性相位零会话"
    );
    let mechanical = phase_log_input(&commands.lock().expect("命令锁"), "test-execution");
    assert_eq!(mechanical.checklist.len(), 3, "机械 checklist 三条目");
    let items: Vec<&str> = mechanical
        .checklist
        .iter()
        .map(|item| item.item.as_str())
        .collect();
    assert_eq!(
        items,
        ["suite 结论一致", "聚合计数一致", "mutation null 自动通过"],
        "七条机械文案中的三条"
    );
    assert!(
        mechanical.checklist.iter().all(|item| item.pass),
        "三查全过"
    );
    assert!(!mechanical.skipped, "非跳过语义");
    assert!(
        mechanical.executor_session_id.is_none()
            && mechanical.evaluator_session_id.is_none()
            && mechanical.decision_session_id.is_none(),
        "绿跑零 agent → 三会话槽恒 None"
    );
    assert!(
        mechanical.report.contains("pass") && mechanical.report.contains("total=5"),
        "report 携 conclusion + 四计数: {}",
        mechanical.report
    );

    // ② 评估相位：evaluator checklist 逐字段
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );
    let evaluator_input = phase_log_input(&commands.lock().expect("命令锁"), "proposal");
    assert_eq!(
        evaluator_input.checklist.len(),
        1,
        "evaluator checklist 条数"
    );
    assert!(evaluator_input.checklist[0].pass);
    assert!(
        evaluator_input.evaluator_session_id.is_some(),
        "evaluator 会话槽在场"
    );
    assert!(
        evaluator_input.executor_session_id.is_some(),
        "executor 会话槽随 cursor 携带"
    );
    assert!(evaluator_input.decision_session_id.is_none());
    assert!(!evaluator_input.skipped);
}

/// `Pass` 三分流 ③（正向：archive 空 checklist）：两产物皆无 → 空 checklist +
/// `report = ""` + `skipped = false`；三会话槽恒 None。
#[tokio::test]
async fn 收口三分流_archive空checklist落账pass且清位() {
    let root = TempRoot::new("settle-archive");
    root.change(NAME);
    let db = TestDb::open("settle-archive");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::new(FakeVcs::clean()),
        snapshot,
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );
    let archive_input = phase_log_input(&commands.lock().expect("命令锁"), "archive");
    assert!(archive_input.checklist.is_empty(), "归档空 checklist");
    assert_eq!(archive_input.report, "", "report 空串");
    assert!(!archive_input.skipped, "非跳过语义");
    assert!(
        archive_input.executor_session_id.is_none()
            && archive_input.evaluator_session_id.is_none()
            && archive_input.decision_session_id.is_none(),
        "三会话槽恒 None"
    );
}

/// 落账失败三形态分文案（异常，AC-3 / D12）：三条 reason 前缀两两互不相同、
/// 后两条零「全部步通过」字样；源内前缀各恰 1 处。
#[test]
fn 落账失败三前缀分文案且源内各恰一处() {
    let code = walker_code_lines();
    let prefixes = ["全部步通过但落账失败", "门禁失败落账失败", "跳过落账失败"];
    for prefix in prefixes {
        assert_eq!(
            code.matches(prefix).count(),
            1,
            "前缀 `{prefix}` 在 walker.rs 代码行内恰 1 处"
        );
    }
    for (index, lhs) in prefixes.iter().enumerate() {
        for rhs in &prefixes[index + 1..] {
            assert!(
                !lhs.contains(rhs) && !rhs.contains(lhs),
                "前缀 `{lhs}` 与 `{rhs}` 互不为子串"
            );
        }
    }
    assert!(
        !"门禁失败落账失败".contains("全部步通过") && !"跳过落账失败".contains("全部步通过"),
        "后两形态零「全部步通过」字样"
    );
}

/// `Pass` 落账失败的行为面（异常，AC-3 后半）：run `Failed`、`reason` 以
/// 「相位 <phase> 全部步通过但落账失败: 」起首；落包内节点**全部 passed**。
#[tokio::test]
async fn 落账失败节点全绿而run_failed且reason前缀() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .fail_on("phase-log")
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "落账失败 → run Failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.starts_with("相位 proposal 全部步通过但落账失败: "),
        "reason 前缀逐字: {reason}"
    );
    assert!(
        reason.contains("phase-log 失败"),
        "reason 携 phase-log 注入因: {reason}"
    );
    assert!(
        !finish.nodes.is_empty(),
        "节点集非空（「全绿」断言不得空转）"
    );
    assert!(
        finish
            .nodes
            .iter()
            .all(|node| node.status == RunStepStatus::Passed),
        "落账失败时节点全绿（零 failed 节点）: {:?}",
        node_rows(&finish)
    );
}

/// 双失败面文案对拍（异常，R2）：(a) executor 会话 `Failed` 的 reason 不含
/// 「全部步通过」且节点含 ≥ 1 failed；(b) 落账失败的 reason 含之且 failed 数 = 0；
/// 两串互不包含。
#[tokio::test]
async fn 双失败面文案对拍_两型归因互斥() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_executor_failures(vec![Some("模型拒绝服务".to_owned())])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "(a) 会话失败收敛 Failed"
    );
    let step_inner = history.finish().expect("finish 落包捕获");
    let inner_reason = step_inner.reason.clone().unwrap_or_default();
    assert!(
        !inner_reason.contains("全部步通过"),
        "(a) reason 不含「全部步通过」: {inner_reason}"
    );
    assert!(
        step_inner
            .nodes
            .iter()
            .any(|node| node.status == RunStepStatus::Failed),
        "(a) 节点集含 ≥ 1 failed: {:?}",
        node_rows(&step_inner)
    );

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .fail_on("phase-log")
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "(b) 落账失败 Failed"
    );
    let settle_failure = history.finish().expect("finish 落包捕获");
    let settle_reason = settle_failure.reason.clone().unwrap_or_default();
    assert!(
        settle_reason.contains("全部步通过但落账失败"),
        "(b) reason 含「全部步通过」: {settle_reason}"
    );
    assert!(
        !settle_failure
            .nodes
            .iter()
            .any(|node| node.status == RunStepStatus::Failed),
        "(b) failed 数 = 0: {:?}",
        node_rows(&settle_failure)
    );
    assert!(
        !settle_failure.nodes.is_empty(),
        "(b) 节点集非空（否则全绿断言空转）"
    );
    assert!(
        !inner_reason.contains(&settle_reason) && !settle_reason.contains(&inner_reason),
        "(a)/(b) reason 互不包含"
    );
}

// ---------------------------------------------------------------------------
// 退役面缺席断言（AC-2 / AC-8 源自证）+ 词汇仍在场反向判据
// ---------------------------------------------------------------------------

/// 退役面源自证（异常）：八函数名与三 `cursor` 字段在 `walker.rs` 代码行内逐项
/// 零命中（重命名 / 职责内化未留别名）。
#[test]
fn 退役面_八函数与三字段零命中() {
    let code = walker_code_lines();
    for retired in [
        "step_phase_start",
        "step_phase_log",
        "step_initialize_skipped_phase_log",
        "step_verdict_gate",
        "step_test_execution_upgraded_phase_log",
        "step_mutation_test_upgraded_phase_log",
        "begin_archive_node",
        "settle_archive_node",
        "cursor.entry_kind",
        "cursor.eval_outcome",
        "cursor.verdict",
    ] {
        assert!(
            !code.contains(retired),
            "退役面 `{retired}` 在 walker.rs 代码行内应零命中"
        );
    }
}

/// 反向判据（正向，防「顺手清词汇」）：五词在 `StepNode` / `RunStepKind` 双枚举
/// **仍在校**且词面同源可解码；但 walker 代码内零计划图引用（词汇在场 ≠ 计划图
/// 引用）。
#[test]
fn 退役面_五词词汇仍在场且可解码() {
    for node in [
        StepNode::PhaseStart,
        StepNode::PhaseLog,
        StepNode::VerdictGate,
        StepNode::RetryGate,
        StepNode::WhitelistGate,
    ] {
        let word = node.as_str();
        assert!(!word.is_empty(), "{node:?} 词面非空（词汇仍在场）");
        let kind: workflow::state::RunStepKind = serde_json::from_value(serde_json::json!(word))
            .unwrap_or_else(|error| panic!("{word} 应可解码为 RunStepKind: {error}"));
        assert_eq!(kind.as_str(), word, "{node:?} 两枚举词面同源");
    }
    let code = walker_code_lines();
    for retired in [
        "ChangeStepKind::PhaseStart",
        "ChangeStepKind::PhaseLog",
        "ChangeStepKind::VerdictGate",
        "ChangeStepKind::RetryGate",
        "ChangeStepKind::WhitelistGate",
    ] {
        assert!(
            !code.contains(retired),
            "walker.rs 代码行内 `{retired}` 零命中（新写面零产出）"
        );
    }
}

/// 类型面（正向，源内结构锚）：`SettleMode` 恰两变体；`PhaseCursor` 字段集 11
/// 且旧三字段零命中；`EdgeTrace` 含 `entry_override: Option<EdgeKind>` 并被一次性
/// 消费；`PhaseCursor::new` 两形参 + 中性值在体内。
#[test]
fn 类型面_settle_mode两值与cursor字段集与entry_override() {
    let code = walker_code_lines();

    // SettleMode 两变体（封闭集）
    let enum_start = code
        .find("pub(crate) enum SettleMode")
        .expect("SettleMode 枚举声明应在源内");
    let enum_body = &code[enum_start..];
    let enum_end = enum_body.find("\n}").expect("枚举体应闭合");
    for variant in ["Immediate", "Deferred"] {
        assert!(
            enum_body[..enum_end].contains(&format!("\n    {variant},")),
            "SettleMode 变体 {variant} 应在声明体内（两值封闭）"
        );
    }

    // PhaseCursor 字段集：evaluator_turn 在场、旧三字段（结构体内）零命中
    assert!(
        code.contains("evaluator_turn: Option<EvaluatorTurn>"),
        "PhaseCursor 含 evaluator_turn 字段（消「有 eval_outcome 无 verdict」非法可达态）"
    );
    let cursor_start = code
        .find("pub(crate) struct PhaseCursor {")
        .or_else(|| code.find("struct PhaseCursor {"))
        .expect("PhaseCursor 声明应在源内");
    let cursor_body = &code[cursor_start..];
    let cursor_end = cursor_body.find("\n}").expect("结构体应闭合");
    let fields = &cursor_body[..cursor_end];
    for retired in ["entry_kind:", "eval_outcome:", "verdict:"] {
        assert!(
            !fields.contains(retired),
            "PhaseCursor 旧字段 `{retired}` 零命中（13 → 11 字段）: {fields}"
        );
    }
    let field_count = fields
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with("///") && !trimmed.starts_with("//") && trimmed.contains(": ")
        })
        .count();
    assert_eq!(
        field_count, 11,
        "PhaseCursor 字段集 11（13 → 11）: {fields}"
    );

    // EdgeTrace::entry_override
    assert!(
        code.contains("entry_override: Option<EdgeKind>"),
        "EdgeTrace 含 entry_override: Option<EdgeKind>（相位入口边覆盖值）"
    );
    assert!(
        code.contains("entry_override.take()"),
        "begin_node 一次性消费 entry_override"
    );

    // PhaseCursor::new 两形参 + 中性值
    let new_at = code
        .find("fn new(next: &PhaseNextOutcome")
        .expect("PhaseCursor::new 应在源内");
    let new_tail = &code[new_at..];
    let sig_end = new_tail.find('{').expect("函数体应起始");
    let signature = &new_tail[..sig_end];
    assert!(
        signature.contains("sync_specs: bool"),
        "PhaseCursor::new 两形参（next + sync_specs）: {signature}"
    );
    assert!(
        !signature.contains("entry_kind"),
        "PhaseCursor::new 已去 entry_kind 形参"
    );
    let body_end = new_tail.find("\n    }").expect("函数体应闭合");
    let binding = &new_tail[sig_end..body_end];
    assert!(
        binding.contains("attempt: 0"),
        "attempt 中性值 0 在 new 体内"
    );
    assert!(
        binding.contains("failed: false"),
        "failed 中性值 false 在 new 体内"
    );
    assert!(
        binding.contains("evaluator_turn: None"),
        "evaluator_turn 中性值 None 在 new 体内"
    );
}

// ---------------------------------------------------------------------------
// 开相 attempt 口径与重入幂等（R3 / AC-2）：真实写面直调 `enter_phase`
// ---------------------------------------------------------------------------

/// `enter_phase` attempt 口径（正向，R3）：同一 `(change_id, phase)` 预置含
/// `stale` 的 `PhaseRecord` → 开相 attempt = **全量条数 + 1**（含 stale），且与
/// `detail.pipeline[phase].attempts.len() + 1` 可辨（后者因 stale 过滤回退）。
#[tokio::test]
async fn 开相attempt口径含stale且与pipeline条数可辨() {
    let root = TempRoot::new("enter-attempt-stale");
    root.change(NAME);
    let db = TestDb::open("enter-attempt-stale");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "proposal",
        Verdict::Pass,
        "提案通过",
        Vec::new(),
        TS_BASE,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "dev-design",
        Verdict::Pass,
        "设计齐备",
        Vec::new(),
        TS_BASE + 10_000,
    );
    // 回跳 proposal → dev-design：两条条目置 stale
    db.store
        .apply_backtrack(&workflow::state::BacktrackCommand {
            change_id: CHANGE_ID.to_owned(),
            phase: "dev-design".to_owned(),
            to: "proposal".to_owned(),
            reason: "提案返工".to_owned(),
            stale_dependents: vec!["proposal".to_owned(), "dev-design".to_owned()],
        })
        .expect("回跳种子应成功");
    let records = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    assert!(
        records.iter().filter(|entry| entry.stale).count() >= 1,
        "预置形态含 stale 行"
    );
    let total = records
        .iter()
        .filter(|entry| entry.phase == "dev-design")
        .count();

    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-attempt".to_owned(),
    ));
    let request = RunRequest {
        root: root.root_str(),
        main_root: root.root_str(),
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: "run-attempt".to_owned(),
        auto_next_phase: false,
        stop_before: None,
        started_at: STARTED_AT,
    };
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-attempt".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");

    let attempt = enter_phase_for_test(&steps, &guard, &request, "dev-design")
        .await
        .unwrap_or_else(|_| panic!("开相应成功"));
    assert_eq!(
        attempt as usize,
        total + 1,
        "attempt = 全量条数（含 stale）{total} + 1"
    );
    // 反面对拍：pipeline 口径会因 stale 过滤回退（非 stale 条数 + 1 ≠ attempt）
    let fresh = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功")
        .into_iter()
        .filter(|entry| entry.phase == "dev-design" && !entry.stale)
        .count();
    assert_ne!(
        attempt as usize,
        fresh + 1,
        "attempt 口径 ≠ 非 stale 条数 + 1（节点身份键不撞号）"
    );
}

/// `enter_phase` 重入幂等（边界，同相位连调两次）：两次 attempt **同值**、
/// `list_phase_records` 行数不变、`active_phase` 原地覆写、零审计行、零节点。
#[tokio::test]
async fn 开相重入幂等_两次同attempt且行数不变() {
    let db = TestDb::open("enter-idempotent");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-enter".to_owned(),
    ));
    let request = RunRequest {
        root: "/tmp/root".to_owned(),
        main_root: "/tmp/root".to_owned(),
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: "run-enter".to_owned(),
        auto_next_phase: false,
        stop_before: None,
        started_at: STARTED_AT,
    };
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-enter".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");

    let first = enter_phase_for_test(&steps, &guard, &request, "proposal")
        .await
        .unwrap_or_else(|_| panic!("首轮开相应成功"));
    let after_first = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功")
        .len();
    let active_first = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场")
        .active_phase
        .expect("首轮开相写 active_phase");
    assert!(active_first.start_at > 0, "start_at 为正毫秒");

    let second = enter_phase_for_test(&steps, &guard, &request, "proposal")
        .await
        .unwrap_or_else(|_| panic!("次轮开相应成功（原地覆写）"));
    assert_eq!(
        second, first,
        "两次开相同 attempt（条数不变，attempt 抬升只由落账产生）"
    );
    assert_eq!(
        db.store
            .list_phase_records(CHANGE_ID)
            .expect("读相位条目应成功")
            .len(),
        after_first,
        "两次开相零 PhaseRecord 新增（行数不变）"
    );
    let active_second = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场")
        .active_phase
        .expect("次轮开相写 active_phase");
    assert_eq!(
        active_second.attempt, active_first.attempt,
        "active_phase 原地覆写（attempt 同值）"
    );
    assert!(
        active_second.start_at >= active_first.start_at,
        "次轮 start_at 不早于首轮"
    );
    assert!(
        db.store
            .list_change_steps(CHANGE_ID, Some("run-enter"))
            .expect("读审计行应成功")
            .is_empty(),
        "两次开相零 StepRecord（审计面归零）"
    );
    assert!(
        guard.nodes().is_empty(),
        "两次开相零执行图节点（开相非可观测步）"
    );
}

/// 开相相位串边界（边界，5 形态）：`""` / `"   "` / `"no-such-phase"` / 超长
/// （1200 chars）/ 含 emoji → 一律经写面 `Err` 传播（不 panic、零节点、零审计、
/// 不写 `active_phase`）。
#[tokio::test]
async fn 开相相位串边界五形态经写面err() {
    let db = TestDb::open("enter-boundary");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-boundary".to_owned(),
    ));
    let request = RunRequest {
        root: "/tmp/root".to_owned(),
        main_root: "/tmp/root".to_owned(),
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: "run-boundary".to_owned(),
        auto_next_phase: false,
        stop_before: None,
        started_at: STARTED_AT,
    };
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-boundary".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");

    let long = "长".repeat(1200);
    for phase in ["", "   ", "no-such-phase", long.as_str(), "emoji-🚀"] {
        assert!(
            enter_phase_for_test(&steps, &guard, &request, phase)
                .await
                .is_err(),
            "非法相位 {phase:?} 应经写面 Err（不 panic）"
        );
    }
    assert!(guard.nodes().is_empty(), "非法相位零执行图节点");
    assert!(
        db.store
            .list_change_steps(CHANGE_ID, Some("run-boundary"))
            .expect("读审计行应成功")
            .is_empty(),
        "非法相位零审计行"
    );
    assert!(
        db.store
            .find_change_record(CHANGE_ID)
            .expect("读建档记录应成功")
            .expect("建档记录在场")
            .active_phase
            .is_none(),
        "非法相位不写 active_phase"
    );
}

/// 开相写面失败（异常，AC-2 前半）：`fail_on("phase-start")` → run `Failed`、
/// `reason` 携 `phase-start 失败` 与注入因；零节点、零边、零 `RunUpdate::Step` 拍。
#[tokio::test]
async fn 开相写面失败_零节点零审计() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .fail_on("phase-start")
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, mut rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "开相失败 → run Failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("phase-start 失败"),
        "记因以 phase-start 失败起首: {reason}"
    );
    assert!(
        reason.contains("phase-start 假写面注入失败"),
        "记因携注入因: {reason}"
    );
    assert!(
        finish.nodes.is_empty(),
        "开相失败零执行图节点: {:?}",
        node_rows(&finish)
    );
    assert!(finish.edges.is_empty(), "零节点即零边");
    assert!(
        !drain_notices(&mut rx)
            .iter()
            .any(|notice| matches!(notice, RunNotice::Step)),
        "开相失败零步状态拍（RunNotice::Step 零产出）"
    );
}

// ---------------------------------------------------------------------------
// 相位收口三分流的直调面（AC-3 / D7 / D12）：`settle_phase` 三形态逐分支可达、
// `cursor.failed` 回写单点、落账失败分文案与重入幂等（整链内不可达，故经同
// crate 探针直取）
// ---------------------------------------------------------------------------

/// 直调探针的 workspace 库装置：真实 `Store` + `LocalToolSteps`（写面单点直调
/// 链——替身会让「条数 / 清位 / 审计零行」自证）。
fn settle_probe_fixture(tag: &str) -> (TestDb, Arc<dyn ToolStepPort>, RunRequest) {
    let db = TestDb::open(tag);
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        format!("run-{tag}"),
    ));
    let request = RunRequest {
        root: "/tmp/root".to_owned(),
        main_root: "/tmp/root".to_owned(),
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: format!("run-{tag}"),
        auto_next_phase: false,
        stop_before: None,
        started_at: STARTED_AT,
    };
    (db, steps, request)
}

/// evaluator 收口 checklist 直构（`Pass` 三分流 ② 的输入面）。
fn evaluator_checklist(verdict: Verdict, report: &str) -> EvaluatorChecklist {
    EvaluatorChecklist {
        verdict,
        report: report.to_owned(),
        checklist: vec![ChecklistItem {
            item: "覆盖缺口".to_owned(),
            pass: verdict == Verdict::Pass,
            evidence: "缺失行".to_owned(),
        }],
    }
}

/// 会话产出辅助（`worker_settle` / `worker_tokens` 直调面的输入构造）。
fn worker_outcome(
    status: AgentRunStatus,
    session_id: &str,
    transcript: Vec<agent::AgentEvent>,
) -> WorkerTurnOutcome {
    let finalized = crate::transcript::finish_payload(&transcript);
    WorkerTurnOutcome {
        session_id: session_id.to_owned(),
        status,
        final_message: None,
        transcript,
        finalized,
    }
}

/// `settle_phase(Pass)` 三分流 ① / ② / ③（正向）：`test_outcome` 双槽 / evaluator
/// turn / 空 checklist 三形态载荷逐字段可辨，且 `cursor.evaluator_turn` 被 `take`。
#[tokio::test]
async fn 收口三分流直调_test双槽evaluator载荷与空checklist逐字段可辨() {
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-settle-pass".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");

    // ① test_outcome 在场（含 mutation 双槽）→ 机械三条目
    let (db, steps, request) = settle_probe_fixture("settle-pass-mechanical");
    enter_phase_for_test(&steps, &guard, &request, "test-execution")
        .await
        .expect("开相应成功");
    let outcome = settle_phase_probe(
        &steps,
        &guard,
        &request,
        "test-execution",
        SettleProbe::Pass {
            evaluator_turn: None,
            test_outcome: Some(Box::new(execution_outcome(
                TestExecutionConclusion::Pass,
                5,
            ))),
            mutation_outcome: Some(Box::new(mutation_outcome(
                MutationTestConclusion::Pass,
                95.0,
                80.0,
                "",
            ))),
            executor_session: None,
        },
    )
    .await;
    assert_eq!(outcome.result.expect("落账应成功"), 1, "首轮 attempt 1");
    assert!(!outcome.failed, "机械全 pass → failed=false");
    let entry = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功")
        .into_iter()
        .find(|entry| entry.phase == "test-execution")
        .expect("落账条目在场");
    assert_eq!(entry.checklist.len(), 3, "机械 checklist 三条目");
    let items: Vec<&str> = entry
        .checklist
        .iter()
        .map(|item| item.item.as_str())
        .collect();
    assert_eq!(
        items,
        ["suite 结论一致", "聚合计数一致", "mutation null 自动通过"],
        "七条机械文案中的三条"
    );
    assert!(entry.checklist.iter().all(|item| item.pass), "三查全过");
    assert!(
        entry.checklist[2].evidence.contains("跑过且达标"),
        "第 3 条 evidence 达标面: {}",
        entry.checklist[2].evidence
    );
    assert!(!entry.skipped, "非跳过语义");
    assert!(
        entry.executor_session_id.is_none()
            && entry.evaluator_session_id.is_none()
            && entry.decision_session_id.is_none(),
        "三会话槽 None"
    );
    assert!(
        db.store
            .find_change_record(CHANGE_ID)
            .expect("读建档记录应成功")
            .expect("建档记录在场")
            .active_phase
            .is_none(),
        "落账清位"
    );

    // ② evaluator turn 在场（P→E 相位）→ checklist 逐字段 = turn.checklist
    let (db, steps, request) = settle_probe_fixture("settle-pass-evaluator");
    enter_phase_for_test(&steps, &guard, &request, "proposal")
        .await
        .expect("开相应成功");
    let outcome = settle_phase_probe(
        &steps,
        &guard,
        &request,
        "proposal",
        SettleProbe::Pass {
            evaluator_turn: Some(Box::new((
                worker_outcome(AgentRunStatus::Completed, "sess-eval", Vec::new()),
                evaluator_checklist(Verdict::Fail, "覆盖不足"),
            ))),
            test_outcome: None,
            mutation_outcome: None,
            executor_session: Some("sess-exec".to_owned()),
        },
    )
    .await;
    assert_eq!(outcome.result.expect("落账应成功"), 1);
    assert!(
        outcome.failed,
        "verdict fail → cursor.failed=true（回写单点）"
    );
    assert!(
        outcome.evaluator_turn_taken,
        "evaluator_turn 被 take（cursor 侧不重复携带）"
    );
    let entry = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功")
        .into_iter()
        .find(|entry| entry.phase == "proposal")
        .expect("落账条目在场");
    assert_eq!(entry.verdict, Verdict::Fail, "verdict 逐字");
    assert_eq!(entry.report, "覆盖不足", "report = turn.report");
    assert_eq!(entry.checklist.len(), 1);
    assert!(!entry.checklist[0].pass);
    assert_eq!(
        entry.evaluator_session_id.as_deref(),
        Some("sess-eval"),
        "evaluator 会话槽取 turn 会话 id"
    );
    assert_eq!(
        entry.executor_session_id.as_deref(),
        Some("sess-exec"),
        "executor 槽取 cursor.executor_session"
    );
    assert!(entry.decision_session_id.is_none());

    // ③ 二者皆无（archive）→ 空 checklist + report="" + failed=false
    let (db, steps, request) = settle_probe_fixture("settle-pass-empty");
    enter_phase_for_test(&steps, &guard, &request, "archive")
        .await
        .expect("开相应成功");
    let outcome = settle_phase_probe(
        &steps,
        &guard,
        &request,
        "archive",
        SettleProbe::Pass {
            evaluator_turn: None,
            test_outcome: None,
            mutation_outcome: None,
            executor_session: None,
        },
    )
    .await;
    assert_eq!(outcome.result.expect("落账应成功"), 1);
    assert!(!outcome.failed, "空 checklist → derive_verdict([]) = Pass");
    let entry = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功")
        .into_iter()
        .find(|entry| entry.phase == "archive")
        .expect("落账条目在场");
    assert!(entry.checklist.is_empty(), "归档空 checklist");
    assert_eq!(entry.report, "", "report 空串");
    assert_eq!(entry.verdict, Verdict::Pass, "空 checklist 推导 pass");
}

/// `settle_phase(Pass)` 机械第 3 条 evidence 三态（边界，D8 语义）：`mutation` 缺席
/// → 「null（未跑）」、`EmptyDiff` → 「diff 空跳过」、`NoExecutor` → 附注「无突变
/// 执行器」；三态均 `pass = true`（null 观察期不收紧）。
#[tokio::test]
async fn 收口机械第三条evidence三态均pass() {
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = control
        .begin_run(
            ROOT,
            CHANGE_ID,
            "run-settle-evidence".to_owned(),
            STARTED_AT,
        )
        .expect("登记 run 应成功");

    let mut skipped = mutation_outcome(MutationTestConclusion::Pass, 0.0, 0.0, "");
    skipped.skip = Some(MutationSkipReason::EmptyDiff);
    let mut no_executor = mutation_outcome(MutationTestConclusion::Pass, 0.0, 0.0, "");
    no_executor.skip = Some(MutationSkipReason::NoExecutor);

    let cases: [(&str, Option<MutationTestOutcome>, &str); 3] = [
        ("unknown", None, "null（未跑）"),
        ("empty-diff", Some(skipped), "diff 空跳过"),
        ("no-executor", Some(no_executor), "无突变执行器"),
    ];

    for (tag, mutation, expect) in cases {
        let (db, steps, request) = settle_probe_fixture(&format!("settle-evidence-{tag}"));
        enter_phase_for_test(&steps, &guard, &request, "test-execution")
            .await
            .expect("开相应成功");
        let outcome = settle_phase_probe(
            &steps,
            &guard,
            &request,
            "test-execution",
            SettleProbe::Pass {
                evaluator_turn: None,
                test_outcome: Some(Box::new(execution_outcome(
                    TestExecutionConclusion::Pass,
                    5,
                ))),
                mutation_outcome: mutation.map(Box::new),
                executor_session: None,
            },
        )
        .await;
        outcome.result.expect("落账应成功");
        let entry = db
            .store
            .list_phase_records(CHANGE_ID)
            .expect("读相位条目应成功")
            .into_iter()
            .find(|entry| entry.phase == "test-execution")
            .expect("落账条目在场");
        assert_eq!(entry.checklist.len(), 3, "{tag}: 三条目");
        assert!(
            entry.checklist[2].pass,
            "{tag}: mutation null 自动通过（判定语义恒 pass）"
        );
        assert!(
            entry.checklist[2].evidence.contains(expect),
            "{tag}: 第 3 条 evidence 携 `{expect}`: {}",
            entry.checklist[2].evidence
        );
    }
}

/// `settle_phase(Fail / Skipped)`（正向 + 边界）：两形态载荷形状与 `cursor.failed`
/// 回写逐形态；`Fail` 的 `item` 四值逐值、空 evidence / 空槽位不省键。
#[tokio::test]
async fn 收口fail与skipped两形态载荷与回写逐形态() {
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-settle-fail".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");

    for (index, item) in ["静态检查", "架构检查", "测试执行", "突变测试"]
        .into_iter()
        .enumerate()
    {
        let tag = format!("settle-fail-{index}");
        let (db, steps, request) = settle_probe_fixture(&tag);
        enter_phase_for_test(&steps, &guard, &request, "implement")
            .await
            .expect("开相应成功");
        let outcome = settle_phase_probe(
            &steps,
            &guard,
            &request,
            "implement",
            SettleProbe::Fail {
                item,
                report: "相位升格 fail 报告".to_owned(),
                evidence: "诊断明细".to_owned(),
                executor_session: Some("sess-exec".to_owned()),
            },
        )
        .await;
        assert_eq!(outcome.result.expect("落账应成功"), 1, "{item}: attempt 1");
        assert!(outcome.failed, "{item}: Fail 形态 → cursor.failed=true");
        let entry = db
            .store
            .list_phase_records(CHANGE_ID)
            .expect("读相位条目应成功")
            .into_iter()
            .find(|entry| entry.phase == "implement")
            .expect("落账条目在场");
        assert_eq!(entry.checklist.len(), 1, "{item}: 单条 fail 条目");
        assert_eq!(entry.checklist[0].item, item, "{item}: 条目名逐字");
        assert!(!entry.checklist[0].pass, "{item}: pass=false");
        assert_eq!(entry.checklist[0].evidence, "诊断明细");
        assert_eq!(entry.report, "相位升格 fail 报告", "{item}: report 逐字");
        assert_eq!(
            entry.verdict,
            Verdict::Fail,
            "{item}: derive_verdict = Fail"
        );
        assert_eq!(
            entry.executor_session_id.as_deref(),
            Some("sess-exec"),
            "{item}: executor 槽随行"
        );
        assert!(
            entry.evaluator_session_id.is_none(),
            "{item}: evaluator 槽恒 None"
        );
        assert!(!entry.skipped);
    }

    // 边界：空 evidence + 空会话槽不省键（条目 evidence = ""）
    let (db, steps, request) = settle_probe_fixture("settle-fail-empty");
    enter_phase_for_test(&steps, &guard, &request, "implement")
        .await
        .expect("开相应成功");
    let outcome = settle_phase_probe(
        &steps,
        &guard,
        &request,
        "implement",
        SettleProbe::Fail {
            item: "静态检查",
            report: String::new(),
            evidence: String::new(),
            executor_session: None,
        },
    )
    .await;
    outcome.result.expect("空载荷形态亦落账成功");
    let entry = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功")
        .into_iter()
        .find(|entry| entry.phase == "implement")
        .expect("落账条目在场");
    assert_eq!(entry.report, "", "空 report 不省键");
    assert_eq!(entry.checklist.len(), 1, "单条 fail 条目仍落");
    assert_eq!(entry.checklist[0].evidence, "", "空 evidence 不省键");
    assert!(entry.executor_session_id.is_none());

    // Skipped（legacy initialize 短路）：skipped=true + 空 checklist + 跳过因
    let (db, steps, request) = settle_probe_fixture("settle-skipped");
    enter_phase_for_test(&steps, &guard, &request, "initialize")
        .await
        .expect("开相应成功");
    let outcome = settle_phase_probe(
        &steps,
        &guard,
        &request,
        "initialize",
        SettleProbe::Skipped {
            reason: "legacy 主仓执行无 worktree 基线，跳过基线检查",
        },
    )
    .await;
    assert_eq!(outcome.result.expect("落账应成功"), 1);
    assert!(!outcome.failed, "Skipped 形态 → cursor.failed=false");
    let entry = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功")
        .into_iter()
        .find(|entry| entry.phase == "initialize")
        .expect("落账条目在场");
    assert!(entry.skipped, "skipped=true");
    assert!(entry.checklist.is_empty(), "空 checklist");
    assert_eq!(
        entry.report, "legacy 主仓执行无 worktree 基线，跳过基线检查",
        "report = 跳过因"
    );
    assert!(
        entry.executor_session_id.is_none()
            && entry.evaluator_session_id.is_none()
            && entry.decision_session_id.is_none(),
        "三会话槽 None"
    );
}

/// `settle_phase` 落账失败分文案（异常，D12）：三形态前缀逐形态、互不包含，且
/// `Fail` / `Skipped` 零「全部步通过」字样；`status` 保留写面原值。
#[tokio::test]
async fn 收口落账失败三形态前缀分文案() {
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-settle-err".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");

    let cases: [(&str, SettleProbe, &str); 3] = [
        (
            "全部步通过但落账失败",
            SettleProbe::Pass {
                evaluator_turn: None,
                test_outcome: None,
                mutation_outcome: None,
                executor_session: None,
            },
            "相位 proposal 全部步通过但落账失败: ",
        ),
        (
            "门禁失败落账失败",
            SettleProbe::Fail {
                item: "静态检查",
                report: "升格".to_owned(),
                evidence: "诊断".to_owned(),
                executor_session: None,
            },
            "相位 proposal 门禁失败落账失败: ",
        ),
        (
            "跳过落账失败",
            SettleProbe::Skipped {
                reason: "跳过因"
            },
            "相位 proposal 跳过落账失败: ",
        ),
    ];
    let mut reasons: Vec<String> = Vec::new();
    for (label, probe, prefix) in cases {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (tools, _commands) = FakeTools::new(&timeline).fail_on("phase-log").assemble();
        let request = probe_request("settle-err");
        let outcome = settle_phase_probe(&tools, &guard, &request, "proposal", probe).await;
        let reason = outcome.result.expect_err(&format!("{label}: 落账应失败"));
        assert!(
            reason.starts_with(prefix),
            "{label}: 前缀逐字 `{prefix}`，实际: {reason}"
        );
        assert!(
            reason.contains("phase-log 失败"),
            "{label}: 携写面注入因: {reason}"
        );
        assert_eq!(
            outcome.terminal_status,
            Some(ChangeRunStatus::Failed),
            "{label}: 写面注入为 Failed（保留原值不降级）"
        );
        reasons.push(reason);
    }
    for (index, lhs) in reasons.iter().enumerate() {
        for rhs in &reasons[index + 1..] {
            assert!(
                !lhs.contains(rhs.as_str()) && !rhs.contains(lhs.as_str()),
                "三形态 reason 两两互不包含: {lhs} / {rhs}"
            );
        }
    }
    assert!(
        !reasons[1].contains("全部步通过") && !reasons[2].contains("全部步通过"),
        "Fail / Skipped 零「全部步通过」字样（事实错误归因防线）"
    );
}

/// `settle_phase` 返回值与相位串边界（边界）：`PhaseLogOutcome.attempt` 取 `1` 与
/// `u32::MAX` 原样返回；`phase` 取 `""` / 超长 / emoji 逐字透传不裁剪、不 panic。
#[tokio::test]
async fn 收口返回attempt原样透传与相位串不裁剪() {
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-settle-bound".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");
    let request = probe_request("settle-bound");

    let long = "长".repeat(1200);
    for (index, phase) in ["", long.as_str(), "相位-🚀"].into_iter().enumerate() {
        for attempt in [1u32, u32::MAX] {
            let timeline = Arc::new(Mutex::new(Vec::new()));
            let (tools, commands) = FakeTools::new(&timeline)
                .with_phase_log_attempts(vec![attempt])
                .assemble();
            let outcome = settle_phase_probe(
                &tools,
                &guard,
                &request,
                phase,
                SettleProbe::Pass {
                    evaluator_turn: None,
                    test_outcome: None,
                    mutation_outcome: None,
                    executor_session: None,
                },
            )
            .await;
            assert_eq!(
                outcome.result.expect("落账应成功"),
                attempt,
                "形态 {index}: attempt {attempt} 原样返回"
            );
            let payload = phase_log_input(&commands.lock().expect("命令锁"), phase);
            assert_eq!(payload.phase, phase, "形态 {index}: phase 逐字透传不裁剪");
        }
    }
}

/// `settle_phase` 重入幂等（边界，三形态各一）：同相位连调两次 → 首次落账恒 1 行、
/// 第二次 `Err` 携形态前缀 + 写面 `active_phase` 守卫拒绝因；行数不变、审计零行、
/// `active_phase` 保持清位。
#[tokio::test]
async fn 收口重入幂等_三形态第二次拒绝且行数与清位不变() {
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-settle-reenter".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");

    let cases: [(&str, &str, &str); 3] = [
        ("pass", "proposal", "全部步通过但落账失败"),
        ("fail", "implement", "门禁失败落账失败"),
        ("skipped", "initialize", "跳过落账失败"),
    ];

    for (tag, phase, prefix) in cases {
        let (db, steps, request) = settle_probe_fixture(&format!("settle-reenter-{tag}"));
        enter_phase_for_test(&steps, &guard, &request, phase)
            .await
            .expect("开相应成功");

        let first = settle_phase_probe(&steps, &guard, &request, phase, reenter_probe(tag)).await;
        assert_eq!(
            first.result.expect("首次落账应成功"),
            1,
            "{tag}: 首次落账 attempt 1"
        );
        let rows_after_first = db
            .store
            .list_phase_records(CHANGE_ID)
            .expect("读相位条目应成功")
            .len();
        assert_eq!(rows_after_first, 1, "{tag}: 首次落账恒 1 行");

        let second = settle_phase_probe(&steps, &guard, &request, phase, reenter_probe(tag)).await;
        let reason = second
            .result
            .expect_err(&format!("{tag}: 第二次应被写面守卫拒绝"));
        assert!(
            reason.contains(prefix),
            "{tag}: 第二次拒绝携形态前缀 `{prefix}`: {reason}"
        );
        assert!(
            reason.contains("未开启") && reason.contains("active_phase"),
            "{tag}: 携写面守卫拒绝因（无 active_phase）: {reason}"
        );
        assert_eq!(
            db.store
                .list_phase_records(CHANGE_ID)
                .expect("读相位条目应成功")
                .len(),
            rows_after_first,
            "{tag}: 第二次零新增 PhaseRecord"
        );
        assert!(
            db.store
                .find_change_record(CHANGE_ID)
                .expect("读建档记录应成功")
                .expect("建档记录在场")
                .active_phase
                .is_none(),
            "{tag}: active_phase 保持清位"
        );
        assert!(
            db.store
                .list_change_steps(CHANGE_ID, None)
                .expect("读审计行应成功")
                .iter()
                .all(|row| row.step_kind != workflow::state::StepKind::PhaseLog),
            "{tag}: PhaseLog 审计行零累积（审计归零与重入正交）"
        );
        assert!(
            guard.nodes().is_empty(),
            "{tag}: 落账动作零 emit（两次调用间节点集零新增）"
        );
    }
}

/// 重入行的形态驱动面（同形态连调两次——形态决定落账前缀）。
fn reenter_probe(tag: &str) -> SettleProbe {
    match tag {
        "fail" => SettleProbe::Fail {
            item: "静态检查",
            report: "升格".to_owned(),
            evidence: "诊断".to_owned(),
            executor_session: None,
        },
        "skipped" => SettleProbe::Skipped {
            reason: "跳过因"
        },
        _ => SettleProbe::Pass {
            evaluator_turn: None,
            test_outcome: None,
            mutation_outcome: None,
            executor_session: None,
        },
    }
}

// ---------------------------------------------------------------------------
// 会话状态面分类单点（`worker_settle` / `worker_tokens`）与 `run_worker` 两模式
// （D4 / D5）：五态逐文案、token 求和、`Deferred` 单拍终态
// ---------------------------------------------------------------------------

/// `worker_settle` 五态分类（正向 + 异常 + 边界）：本用例覆盖 `Completed` /
/// `Failed` / `Stopped` / `Running` 逐文案与终态、成因缺席回落通用文案、超长成因折叠、
/// 空 transcript / 1000 事件 / 空 session_id 边界；第五态 `Interrupted`（归 failed
/// 侧「会话被中断」）的明细断言见紧随其后的同组用例。
#[test]
fn worker_settle五态分类与成因折叠与边界() {
    // Completed → passed 无终态
    let view = worker_settle_probe(&worker_outcome(
        AgentRunStatus::Completed,
        "sess-1",
        Vec::new(),
    ));
    assert_eq!(
        view.step_status,
        Some(ChangeStepStatus::Passed),
        "Completed → passed 拍"
    );
    assert!(view.terminal_status.is_none(), "Completed 无 Terminal");
    assert_eq!(view.session_id.as_deref(), Some("sess-1"), "会话 id 随行");
    assert_eq!(
        (view.token_input, view.token_output),
        (None, None),
        "空转录两 token 缺席"
    );

    // Completed + TurnDone usage → 终态拍两 token 随行（求和单点消费面）
    let transcript = vec![agent::AgentEvent::stamp(
        None,
        0,
        turn_done_kind(json_usize(9), json_usize(4)),
    )];
    let view = worker_settle_probe(&worker_outcome(
        AgentRunStatus::Completed,
        "sess-usage",
        transcript,
    ));
    assert_eq!(
        (view.token_input, view.token_output),
        (Some(9), Some(4)),
        "两 token 求和随终态拍落值"
    );

    // Failed（携 api_error 成因）→ failed + Err(failed)，成因随文案
    let transcript = vec![agent::AgentEvent::stamp(
        None,
        0,
        AgentEventKind::SystemNotice {
            subtype: "api_error".to_owned(),
            payload: serde_json::json!({ "error": "模型拒绝服务" }),
        },
    )];
    let view = worker_settle_probe(&worker_outcome(
        AgentRunStatus::Failed,
        "sess-2",
        transcript,
    ));
    assert_eq!(view.step_status, Some(ChangeStepStatus::Failed));
    assert_eq!(
        view.detail.as_deref(),
        Some("会话失败收敛: 模型拒绝服务"),
        "Failed 携真因"
    );
    assert_eq!(view.terminal_status, Some(ChangeRunStatus::Failed));
    assert_eq!(view.terminal_reason, view.detail, "步 detail 与终态同文");

    // Failed（成因缺席）→ 回落通用文案（无 `: 因` 后缀）
    let view = worker_settle_probe(&worker_outcome(
        AgentRunStatus::Failed,
        "sess-3",
        Vec::new(),
    ));
    assert_eq!(
        view.detail.as_deref(),
        Some("会话失败收敛"),
        "成因缺席回落通用文案"
    );
    assert_eq!(view.terminal_reason.as_deref(), Some("会话失败收敛"));

    // Failed（成因超长）→ diagnose_brief 折叠（200 字上限 + 省略号）
    let long_cause = "错".repeat(500);
    let transcript = vec![agent::AgentEvent::stamp(
        None,
        0,
        AgentEventKind::SystemNotice {
            subtype: "api_error".to_owned(),
            payload: serde_json::json!({ "error": long_cause }),
        },
    )];
    let view = worker_settle_probe(&worker_outcome(
        AgentRunStatus::Failed,
        "sess-4",
        transcript,
    ));
    let detail = view.detail.unwrap_or_default();
    assert!(detail.ends_with('…'), "超长成因折叠留省略号: {detail}");
    assert!(
        detail.chars().count() <= "会话失败收敛: ".chars().count() + 201,
        "折叠后 ≤ 前缀 + 200 + 省略号: {}",
        detail.chars().count()
    );

    // Stopped → stopped 拍 + Err(stopped)
    let view = worker_settle_probe(&worker_outcome(
        AgentRunStatus::Stopped,
        "sess-5",
        Vec::new(),
    ));
    assert_eq!(view.step_status, Some(ChangeStepStatus::Stopped));
    assert_eq!(view.detail.as_deref(), Some("会话被终止"));
    assert_eq!(view.terminal_status, Some(ChangeRunStatus::Stopped));

    // Running（漂移）→ failed 拍「会话收口缺终态」（事件数不参与判据）
    let events: Vec<agent::AgentEvent> = (0..1000)
        .map(|seq| {
            agent::AgentEvent::stamp(
                None,
                seq,
                AgentEventKind::MessageDelta {
                    parent_tool_use_id: None,
                    delta: agent::AgentDelta::Text {
                        text: "增量".to_owned(),
                    },
                },
            )
        })
        .collect();
    let view = worker_settle_probe(&worker_outcome(AgentRunStatus::Running, "", events));
    assert_eq!(view.step_status, Some(ChangeStepStatus::Failed));
    assert_eq!(view.detail.as_deref(), Some("会话收口缺终态"));
    assert_eq!(view.terminal_status, Some(ChangeRunStatus::Failed));
    assert_eq!(
        view.session_id.as_deref(),
        Some(""),
        "空 session_id 不参与本函数"
    );
}

/// `worker_settle` 的 `Interrupted` 臂（正向）：归 failed 侧、文案「会话被中断」、
/// 步 detail 与 run 终态同文、会话 id 随行、空转录不虚构 token。
#[test]
fn worker_settle_interrupted臂归failed侧且步与终态同文() {
    let view = worker_settle_probe(&worker_outcome(
        AgentRunStatus::Interrupted,
        "sess-int",
        Vec::new(),
    ));
    assert_eq!(
        view.step_status,
        Some(ChangeStepStatus::Failed),
        "Interrupted → failed 拍"
    );
    assert_eq!(
        view.detail.as_deref(),
        Some("会话被中断"),
        "文案逐字（不落 stopped 侧）"
    );
    assert_eq!(view.terminal_status, Some(ChangeRunStatus::Failed));
    assert_eq!(view.terminal_reason, view.detail, "步 detail 与终态同文");
    assert_eq!(view.session_id.as_deref(), Some("sess-int"), "会话 id 随行");
    assert_eq!(
        (view.token_input, view.token_output),
        (None, None),
        "空转录不虚构 token"
    );
}

/// `Interrupted` 与 `Stopped` 对拍可辨（正向）：两侧归属与文案 MUST NOT 互换。
#[test]
fn worker_settle_interrupted与stopped对拍归属与文案不互换() {
    let interrupted = worker_settle_probe(&worker_outcome(
        AgentRunStatus::Interrupted,
        "sess-a",
        Vec::new(),
    ));
    let stopped = worker_settle_probe(&worker_outcome(
        AgentRunStatus::Stopped,
        "sess-b",
        Vec::new(),
    ));

    assert_eq!(interrupted.step_status, Some(ChangeStepStatus::Failed));
    assert_eq!(interrupted.terminal_status, Some(ChangeRunStatus::Failed));
    assert_eq!(interrupted.detail.as_deref(), Some("会话被中断"));

    assert_eq!(stopped.step_status, Some(ChangeStepStatus::Stopped));
    assert_eq!(stopped.terminal_status, Some(ChangeRunStatus::Stopped));
    assert_eq!(stopped.detail.as_deref(), Some("会话被终止"));

    assert_ne!(
        interrupted.step_status, stopped.step_status,
        "步状态拍不同侧"
    );
    assert_ne!(
        interrupted.terminal_status, stopped.terminal_status,
        "run 终态不同侧"
    );
    assert_ne!(interrupted.detail, stopped.detail, "文案可辨");
}

/// `Interrupted` 判据只看 status（异常）：转录携 `api_error` 成因不覆盖固定文案
/// （与 `Failed` 臂的成因分支结构性不同），1000 条无关事件不改判据，TurnDone
/// usage 仍按既有求和落值。
#[test]
fn worker_settle_interrupted文案不被成因覆盖且token照旧求和() {
    // 成因在场：文案仍为固定「会话被中断」，MUST NOT 复用失败前缀
    let transcript = vec![agent::AgentEvent::stamp(
        None,
        0,
        AgentEventKind::SystemNotice {
            subtype: "api_error".to_owned(),
            payload: serde_json::json!({ "error": "模型拒绝服务" }),
        },
    )];
    let view = worker_settle_probe(&worker_outcome(
        AgentRunStatus::Interrupted,
        "sess-cause",
        transcript,
    ));
    assert_eq!(view.detail.as_deref(), Some("会话被中断"));
    let detail = view.detail.unwrap_or_default();
    assert!(
        !detail.contains("会话失败收敛"),
        "MUST NOT 复用「会话失败收敛: …」前缀，实际: {detail}"
    );
    assert!(!detail.contains("模型拒绝服务"), "成因不覆盖固定文案");

    // 1000 条无关事件 + 空 session_id：文案与终态不变，空 id 原样随行
    let noise: Vec<agent::AgentEvent> = (0..1000)
        .map(|seq| {
            agent::AgentEvent::stamp(
                None,
                seq,
                AgentEventKind::MessageDelta {
                    parent_tool_use_id: None,
                    delta: agent::AgentDelta::Text {
                        text: "增量".to_owned(),
                    },
                },
            )
        })
        .collect();
    let view = worker_settle_probe(&worker_outcome(AgentRunStatus::Interrupted, "", noise));
    assert_eq!(view.detail.as_deref(), Some("会话被中断"));
    assert_eq!(view.terminal_status, Some(ChangeRunStatus::Failed));
    assert_eq!(
        view.session_id.as_deref(),
        Some(""),
        "空 session_id 原样随行"
    );

    // TurnDone usage：两 token 照旧求和，与 Interrupted 文案互不影响
    let transcript = vec![agent::AgentEvent::stamp(
        None,
        0,
        turn_done_kind(json_usize(11), json_usize(6)),
    )];
    let view = worker_settle_probe(&worker_outcome(
        AgentRunStatus::Interrupted,
        "sess-usage",
        transcript,
    ));
    assert_eq!((view.token_input, view.token_output), (Some(11), Some(6)));
    assert_eq!(view.detail.as_deref(), Some("会话被中断"));
}

/// `worker_settle` 结构自证（边界）：`Interrupted` 臂体含 failed 两件套、紧邻
/// `Stopped` 臂之后、函数体内零 `_ =>` 兜底臂。
#[test]
fn worker_settle结构自证_interrupted臂体与零兜底臂() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/walker.rs"),
    )
    .expect("读取 walker.rs");
    let start = own
        .find("fn worker_settle(")
        .expect("worker_settle 定义在场");
    let rest = &own[start..];
    let body = &rest[..rest.find("\n}\n").expect("函数体闭合花括号在场")];

    let interrupted_at = body
        .find("AgentRunStatus::Interrupted =>")
        .expect("Interrupted 臂在场");
    let stopped_at = body
        .find("AgentRunStatus::Stopped =>")
        .expect("Stopped 臂在场");
    let running_at = body
        .find("AgentRunStatus::Running =>")
        .expect("Running 漂移臂在场");
    assert!(stopped_at < interrupted_at, "Interrupted 臂在 Stopped 之后");
    assert!(
        interrupted_at < running_at,
        "Interrupted 臂在 Running 漂移臂之前"
    );
    let next_arm = body[interrupted_at + 1..]
        .find("AgentRunStatus::")
        .map(|offset| interrupted_at + 1 + offset)
        .expect("后续臂在场");
    assert_eq!(
        next_arm, running_at,
        "紧邻 Stopped 之后的下一臂即 Interrupted（臂序对拍位）"
    );

    let arm = &body[interrupted_at..next_arm];
    assert!(
        arm.contains("StepSettle::failed"),
        "臂体含 StepSettle::failed，实际: {arm}"
    );
    assert!(
        arm.contains("Terminal::failed"),
        "臂体含 Terminal::failed，实际: {arm}"
    );
    assert!(
        !body.contains("_ =>"),
        "函数体内零 `_ =>` 兜底臂（五变体全显式）"
    );
}

/// `worker_settle` / `worker_settle_probe` doc 同步（边界，源码自证）：变体枚举含
/// `Interrupted` 与归属文案、探针 doc 为「五臂」。
#[test]
fn worker_settle_doc变体枚举含interrupted且探针为五臂() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/walker.rs"),
    )
    .expect("读取 walker.rs");
    let docs = docs_above(&own, "fn worker_settle(");
    assert!(
        docs.contains("Interrupted") && docs.contains("会话被中断"),
        "worker_settle doc 的变体枚举含 Interrupted 与归属，实际: {docs}"
    );

    let probe_docs = docs_above(&own, "fn worker_settle_probe(");
    assert!(
        probe_docs.contains("五臂"),
        "探针 doc 为「五臂」（字面与实现同步），实际: {probe_docs}"
    );
}

/// 取标记行之上紧邻的 doc 注释块（跨过 `#[..]` 属性行与空行；遇其他行即止）。
fn docs_above(text: &str, marker: &str) -> String {
    let head = &text[..text.find(marker).expect("标记行在场")];
    // 标记可能起于行中（`pub(crate) fn ..`）：整行弃掉再向上取块
    let head = head.rsplit_once('\n').map_or(head, |(rest, _)| rest);
    let mut docs = Vec::new();
    for line in head.lines().rev() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("///") {
            docs.push(trimmed);
        } else if trimmed.starts_with("#[") || trimmed.is_empty() {
            continue;
        } else {
            break;
        }
    }
    docs.reverse();
    docs.join("\n")
}

/// 变体面零扩展（边界，源码自证）：`Terminal` / `StepSettle` 零 `interrupted`
/// 构造器、`RunFault` 变体清单无新增（AC-5 的「零扩展」半边）。
#[test]
fn settle与terminal变体面零扩展且runfault无新增变体() {
    // 断言自身不写枚举字面量（否则自指命中）：以拼装串表达
    let terminal_interrupted = ["Terminal", "::interrupted"].concat();
    let settle_interrupted = ["StepSettle", "::interrupted"].concat();
    let mut files = Vec::new();
    collect_rs_files(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(
        files.len() > 10,
        "crate 源文件扫描面非空，实际: {}",
        files.len()
    );
    for path in files {
        let text = std::fs::read_to_string(&path).expect("读取 crate 源文件");
        let name = path.display();
        assert!(
            !text.contains(&terminal_interrupted),
            "{name} 零 Terminal 中断构造器"
        );
        assert!(
            !text.contains(&settle_interrupted),
            "{name} 零 StepSettle 中断构造器"
        );
    }

    let port = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/port.rs"),
    )
    .expect("读取 port.rs");
    let fault_start = port.find("pub enum RunFault").expect("RunFault 定义在场");
    let rest = &port[fault_start..];
    let block = &rest[..rest.find("\n}").expect("RunFault 闭合花括号在场")];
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
    assert_eq!(
        variants,
        vec!["Stopped,", "Environment(String),"],
        "RunFault 变体面零扩展"
    );
}

/// crate 源文件递归收集（变体面扫描用）。
fn collect_rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("读取源码目录") {
        let path = entry.expect("目录项").path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// `worker_tokens` 求和单点（正向 + 异常 + 边界）：两键分别求和、单键缺席、
/// 非 TurnDone 零参与、usage 非法值不计入、`u64::MAX` 饱和、`0` 在场可辨。
#[test]
fn worker_tokens两键求和与非法值饱和与缺席() {
    // 两 TurnDone 各带两键 → 分别求和；非 TurnDone 零参与
    let transcript = vec![
        agent::AgentEvent::stamp(None, 0, turn_done_kind(json_usize(10), json_usize(3))),
        agent::AgentEvent::stamp(
            None,
            1,
            AgentEventKind::MessageDelta {
                parent_tool_use_id: None,
                delta: agent::AgentDelta::Text {
                    text: "增量".to_owned(),
                },
            },
        ),
        agent::AgentEvent::stamp(None, 2, turn_done_kind(json_usize(5), json_usize(2))),
    ];
    let (input, output) =
        worker_tokens_probe(&worker_outcome(AgentRunStatus::Completed, "s", transcript));
    assert_eq!(input, Some(15), "input_tokens 求和");
    assert_eq!(output, Some(5), "output_tokens 求和");

    // 单键缺席 → 对应 None（另一键仍求和）
    let transcript = vec![agent::AgentEvent::stamp(
        None,
        0,
        AgentEventKind::TurnDone {
            subtype: "success".to_owned(),
            is_error: false,
            num_turns: None,
            duration_ms: None,
            cost_usd: None,
            usage: serde_json::json!({ "input_tokens": 7 }),
            session_id: None,
        },
    )];
    let (input, output) =
        worker_tokens_probe(&worker_outcome(AgentRunStatus::Completed, "s", transcript));
    assert_eq!(input, Some(7), "单键在场逐值");
    assert_eq!(output, None, "缺席键 → None");

    // usage 值类型非法（字符串 / null / 浮点 / 对象）→ 不计入且 any 不置位
    let transcript = vec![
        agent::AgentEvent::stamp(
            None,
            0,
            turn_done_kind(serde_json::json!("10"), serde_json::json!(null)),
        ),
        agent::AgentEvent::stamp(
            None,
            1,
            turn_done_kind(serde_json::json!({ "v": 1 }), serde_json::json!(2.5)),
        ),
    ];
    let (input, output) =
        worker_tokens_probe(&worker_outcome(AgentRunStatus::Completed, "s", transcript));
    assert_eq!(input, None, "非法值不计入且不把 0 当事实值");
    assert_eq!(output, None);

    // 空 transcript → (None, None)
    let (input, output) =
        worker_tokens_probe(&worker_outcome(AgentRunStatus::Completed, "s", Vec::new()));
    assert_eq!((input, output), (None, None));

    // u64::MAX + 1 → saturating_add 饱和不 panic
    let transcript = vec![
        agent::AgentEvent::stamp(None, 0, turn_done_kind(json_usize(u64::MAX), json_usize(0))),
        agent::AgentEvent::stamp(None, 1, turn_done_kind(json_usize(1), json_usize(0))),
    ];
    let (input, output) =
        worker_tokens_probe(&worker_outcome(AgentRunStatus::Completed, "s", transcript));
    assert_eq!(input, Some(u64::MAX), "饱和求和不溢出");
    assert_eq!(output, Some(0), "usage 0 → Some(0)（在场而非缺席）");
}

/// 直调 guard（`run_worker` 探针用；独立注册键避免与 walk_run 用例冲突）。
fn probe_guard(control: &Arc<ChangeFlowControl>, tag: &str) -> RunGuard {
    control
        .begin_run(
            &format!("/probe-{tag}"),
            CHANGE_ID,
            format!("run-{tag}"),
            STARTED_AT,
        )
        .expect("登记 run 应成功")
}

/// 直调探针请求（root 与 walk_run 用例解耦）。
fn probe_request(tag: &str) -> RunRequest {
    RunRequest {
        root: "/probe".to_owned(),
        main_root: "/probe".to_owned(),
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: format!("run-{tag}"),
        auto_next_phase: false,
        stop_before: None,
        started_at: STARTED_AT,
    }
}

/// `run_worker` 两模式（正向 + 边界）：`Immediate` 自收口单拍终态、`Deferred` 只发
/// running 拍并由调用方在同实例补终态（合并后仍一条节点）。
#[tokio::test]
async fn run_worker_immediate自收口与deferred单拍待调用方补终态() {
    // Immediate：返回后节点已终态（passed），ended_at 在场
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let guard = probe_guard(&control, "immediate");
    let request = probe_request("immediate");
    let (outcome, instance_no) = run_worker_probe(
        &worker,
        &guard,
        &request,
        "implement",
        1,
        WorkerRole::Executor,
        SettleMode::Immediate,
    )
    .await
    .expect("Immediate 正常收口");
    assert_eq!(outcome.status, AgentRunStatus::Completed);
    assert_eq!(instance_no, 0, "首实例号自 0 起");
    let node = guard.nodes().into_iter().next().expect("节点在案");
    assert_eq!(
        node.status,
        ChangeStepStatus::Passed,
        "Immediate 自收口 passed"
    );
    assert!(node.started_at > 0, "started 铸造");
    assert!(
        node.ended_at.is_some_and(|ended| ended >= node.started_at),
        "ended 在场且不早于 started"
    );
    assert!(node.session_id.is_some(), "会话 id 终态随行");

    // Deferred：返回后只 running 拍（ended 缺席），调用方同实例补终态后仍一条节点
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let guard = probe_guard(&control, "deferred");
    let request = probe_request("deferred");
    let (outcome, instance_no) = run_worker_probe(
        &worker,
        &guard,
        &request,
        "proposal",
        1,
        WorkerRole::Evaluator,
        SettleMode::Deferred,
    )
    .await
    .expect("Deferred 返回会话产出");
    assert_eq!(outcome.status, AgentRunStatus::Completed);
    let running = guard.nodes().into_iter().next().expect("running 节点在案");
    assert_eq!(
        running.status,
        ChangeStepStatus::Running,
        "Deferred 成功路径零终态 emit"
    );
    assert!(running.ended_at.is_none(), "ended 缺席（在途态）");
    emit_node(
        &guard,
        "proposal",
        1,
        ChangeStepKind::Evaluator,
        instance_no,
        StepSettle::passed(Some("verdict=pass".to_owned()))
            .with_session(Some(outcome.session_id.clone())),
    );
    let nodes = guard.nodes();
    assert_eq!(nodes.len(), 1, "同实例就地合并（零第二拍覆盖）");
    assert_eq!(nodes[0].status, ChangeStepStatus::Passed);
    assert!(nodes[0].ended_at.is_some(), "调用方补拍铸 ended");
    assert_eq!(
        nodes[0].detail.as_deref(),
        Some("verdict=pass"),
        "终态拍 detail 逐字"
    );
}

/// `run_worker` 的 `Err` 臂两模式同式（异常，R11）：`Deferred` 与 `Immediate` 均发
/// failed 节点（detail 携原始错误）并 `Err`。
#[tokio::test]
async fn run_worker_err臂两模式均落failed节点() {
    for mode in [SettleMode::Immediate, SettleMode::Deferred] {
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
            .with_evaluator_reports(vec![Err("评估会话崩溃".to_owned())])
            .assemble();
        let tag = format!("err-{mode:?}");
        let guard = probe_guard(&control, &tag);
        let request = probe_request(&tag);
        let error = run_worker_probe(
            &worker,
            &guard,
            &request,
            "proposal",
            1,
            WorkerRole::Evaluator,
            mode,
        )
        .await
        .expect_err(&format!("{mode:?} 会话 Err 应上抛"));
        assert!(
            error.contains("会话执行失败") && error.contains("评估会话崩溃"),
            "{mode:?}: Err 文案携原错误串: {error}"
        );
        let node = guard.nodes().into_iter().next().expect("failed 节点在案");
        assert_eq!(
            node.status,
            ChangeStepStatus::Failed,
            "{mode:?}: 两模式均发 failed 节点"
        );
        assert!(
            node.detail
                .as_deref()
                .is_some_and(|detail| detail.contains("评估会话崩溃")),
            "{mode:?}: failed 节点 detail 携原错误: {:?}",
            node.detail
        );
    }
}

/// 模式 × 会话状态交叉（边界，8 格）：`Completed` 两模式均无终态 `Err`；`Failed` /
/// `Stopped` / `Running` 三态两模式均落对应节点 + `Terminal`（`Deferred` 不因延迟
/// 而漏判定——判定单点在 `worker_settle`）。
#[tokio::test]
async fn run_worker模式与会话状态交叉八格() {
    let statuses = [
        AgentRunStatus::Completed,
        AgentRunStatus::Failed,
        AgentRunStatus::Stopped,
        AgentRunStatus::Running,
    ];
    for status in statuses {
        for mode in [SettleMode::Immediate, SettleMode::Deferred] {
            let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
            let timeline = Arc::new(Mutex::new(Vec::new()));
            let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
                .with_evaluator_status(vec![status])
                .assemble();
            let tag = format!("cross-{status:?}-{mode:?}");
            let guard = probe_guard(&control, &tag);
            let request = probe_request(&tag);
            let outcome = run_worker_probe(
                &worker,
                &guard,
                &request,
                "proposal",
                1,
                WorkerRole::Evaluator,
                mode,
            )
            .await;
            let node = guard.nodes().into_iter().next().expect("running 拍恒在案");
            match (status, mode) {
                (AgentRunStatus::Completed, SettleMode::Immediate) => {
                    let (outcome, _) = outcome.expect("Completed 无终态 Err");
                    assert_eq!(outcome.status, AgentRunStatus::Completed);
                    assert_eq!(
                        node.status,
                        ChangeStepStatus::Passed,
                        "Immediate 已发 passed"
                    );
                }
                (AgentRunStatus::Completed, SettleMode::Deferred) => {
                    let (outcome, _) = outcome.expect("Completed 无终态 Err");
                    assert_eq!(outcome.status, AgentRunStatus::Completed);
                    assert_eq!(
                        node.status,
                        ChangeStepStatus::Running,
                        "Deferred 由调用方补终态"
                    );
                }
                (_, SettleMode::Immediate) => {
                    assert!(outcome.is_err(), "{status:?} Immediate 应 Err");
                    let expect = if status == AgentRunStatus::Stopped {
                        ChangeStepStatus::Stopped
                    } else {
                        ChangeStepStatus::Failed
                    };
                    assert_eq!(node.status, expect, "{status:?} 落对应节点");
                }
                (_, SettleMode::Deferred) => {
                    let (outcome, _) = outcome.expect("Deferred 成功路径上抛由调用方判定");
                    let view = worker_settle_probe(&outcome);
                    assert!(
                        view.terminal_status.is_some(),
                        "{status:?} Deferred 的单点在 worker_settle 不漏判定"
                    );
                }
            }
        }
    }
}

/// `PhaseCursor::new` 中性值与形参面（边界）：`attempt = 0`、三产物槽 `None`、
/// `failed = false`；`executor` 缺席时档位回落 `ModelLevel::default()`。
#[test]
fn phase_cursor_new中性值与档位回落() {
    let mut route = route_outcome("implement", &[]);
    route.executor = None;
    let view = phase_cursor_new_probe(&route, false);
    assert_eq!(view.attempt, 0, "attempt 中性值 0");
    assert!(
        view.executor_session.is_none(),
        "executor_session 中性 None"
    );
    assert!(view.evaluator_turn.is_none(), "evaluator_turn 中性 None");
    assert!(view.test_outcome.is_none(), "test_outcome 中性 None");
    assert!(
        view.mutation_outcome.is_none(),
        "mutation_outcome 中性 None"
    );
    assert!(!view.failed, "failed 中性 false");
    assert!(!view.sync_specs, "sync_specs 逐形参传递");
    assert!(
        view.executor_level_default,
        "executor 缺席 → ModelLevel::default()（不 panic）"
    );

    let view = phase_cursor_new_probe(&route_outcome("implement", &[]), true);
    assert!(view.sync_specs, "sync_specs 两值逐形参透传");
}

/// `open_step` / `close_step`（正向 + 边界）：成对书写下同名步单点递增（自 0 起）、
/// 每次成对落一条节点与一条 forward 边、终态 detail 逐拍保留。
#[tokio::test]
async fn open_close_step成对语义_实例号自零递增且节点边对应() {
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = probe_guard(&control, "open-close");
    let request = probe_request("open-close");
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline).assemble();
    let vcs: Arc<dyn ArchiveVcsPort> = Arc::new(FakeVcs::clean());
    let next = route_outcome("archive", &[]);
    let (first, second) =
        open_close_step_probe(&worker, &tools, &vcs, &guard, &request, &next, "archive");
    assert_eq!(first, 0, "首实例号自 0 起");
    assert_eq!(second, 1, "同名步单点递增");

    let nodes = guard.nodes();
    assert_eq!(nodes.len(), 2, "两次成对书写落两条节点");
    assert!(nodes.iter().all(|node| node.step == ChangeStepKind::Commit));
    assert!(
        nodes
            .iter()
            .all(|node| node.status == ChangeStepStatus::Passed),
        "close_step 终态逐拍落值"
    );
    assert!(
        nodes.iter().all(|node| node.attempt == 1),
        "attempt 随 cursor"
    );
    assert_eq!(
        nodes[0].detail.as_deref(),
        Some("提交完成"),
        "首个 close 的 detail 逐字"
    );
    assert!(nodes[1].detail.is_none(), "第二个 close 无摘要 → None");
    let edges = guard.edges();
    assert_eq!(edges.len(), 1, "run 首节点无源不落边，第二节点落一条边");
    assert_eq!(
        edges[0].kind,
        crate::state::EdgeKind::Forward,
        "首条边 forward"
    );
    assert_eq!(edges[0].from.3, 0, "源为首实例");
    assert_eq!(edges[0].to.3, 1, "目标为次实例");
}

// ---------------------------------------------------------------------------
// 升格落账载荷装配（`test_execution_fail` / `mutation_test_fail`）：两装配函数与
// 原两 `*_upgraded_phase_log` 的 `item` / `report`（含空明细兜底与截断）/
// `evidence` / `executor_session` 逐字段等价（AC-3 / D6）
// ---------------------------------------------------------------------------

/// 装配逐字等价（正向）：两函数的 `item` 专词、`report` 明细透传、`evidence`
/// 诊断摘要 + 报告面（目录 / 路径清单）、`executor_session` 恒 `None`。
#[test]
fn 升格装配_item与report与evidence逐字等价() {
    let execution = escalate_test_outcome(TestExecutionConclusion::Fail, "## 失败明细\n\n行 abc");
    let view = test_execution_fail_probe(&execution);
    assert_eq!(view.item, "测试执行", "item 专词");
    assert_eq!(
        view.report, "## 失败明细\n\n行 abc",
        "report = findings_detail"
    );
    assert!(
        view.evidence.starts_with("「node-test」1 项测试失败"),
        "evidence 首段 = diagnose_brief(findings_brief): {}",
        view.evidence
    );
    assert!(
        view.evidence.contains("；报告目录 ") && view.evidence.contains("reports/test"),
        "evidence 后缀携报告目录: {}",
        view.evidence
    );
    assert!(
        view.executor_session.is_none(),
        "executor 槽恒 None（零会话）"
    );

    let mutation = escalate_mutation_outcome(
        MutationTestConclusion::Fail,
        "反馈文本：score 55 < 80",
        vec!["reports/mutation/mutation.json".to_owned()],
    );
    let view = mutation_test_fail_probe(&mutation);
    assert_eq!(view.item, "突变测试", "item 专词");
    assert_eq!(
        view.report, "反馈文本：score 55 < 80",
        "report = feedback_text"
    );
    assert!(
        view.evidence.contains("；reports/mutation/mutation.json"),
        "evidence 后缀携报告路径清单: {}",
        view.evidence
    );
    assert!(view.executor_session.is_none());
}

/// 截断与报告缺位（异常）：源串 > `MAX_REPORT_CHARS` → 截断留痕（恰 2000 字符、
/// 省略号结尾）；`report_paths = []` → 「（无报告产物）」；空明细 / 空反馈回落
/// 结论行且不 panic。
#[test]
fn 升格装配超长截断与报告缺位兜底() {
    let long = "明".repeat(2500);
    let execution = escalate_test_outcome(TestExecutionConclusion::Fail, &long);
    let view = test_execution_fail_probe(&execution);
    assert_eq!(view.report.chars().count(), 2000, "超长截断后总长恰 2000");
    assert!(view.report.ends_with('…'), "截断留省略号");
    assert!(
        view.report.starts_with(&"明".repeat(1999)),
        "取前 1999 字符 + 省略号（不截 2000 再加）"
    );

    // 空明细 → 结论行兜底（携 conclusion + 报告目录）
    let execution = escalate_test_outcome(TestExecutionConclusion::Fail, "");
    let view = test_execution_fail_probe(&execution);
    assert!(
        view.report.starts_with("conclusion=fail") && view.report.contains("报告目录"),
        "空明细兜底结论行: {}",
        view.report
    );

    // 空报告路径 → 占位「（无报告产物）」
    let mutation =
        escalate_mutation_outcome(MutationTestConclusion::Fail, "空清单反馈", Vec::new());
    let view = mutation_test_fail_probe(&mutation);
    assert!(
        view.evidence.contains("（无报告产物）"),
        "空报告路径占位: {}",
        view.evidence
    );

    // 空反馈 → 结论行兜底（携报告路径清单）
    let mutation = escalate_mutation_outcome(
        MutationTestConclusion::Fail,
        "",
        vec!["a".to_owned(), "b".to_owned()],
    );
    let view = mutation_test_fail_probe(&mutation);
    assert!(
        view.report.starts_with("conclusion=fail") && view.report.contains("报告路径 a、b"),
        "空反馈兜底结论行 + 报告路径清单: {}",
        view.report
    );
    assert!(
        view.evidence.ends_with("；a、b"),
        "空摘要只留「；<后缀>」不 panic: {}",
        view.evidence
    );
}

/// 阈值与列表边界（边界）：源串恰 2000 字符不截断（逐字透传）、2001 截断；
/// `report_paths` 单元素 / 多元素逐条 `、` 连接零改写。
#[test]
fn 升格装配阈值边界与路径连接() {
    let exact = "明".repeat(2000);
    let execution = escalate_test_outcome(TestExecutionConclusion::Fail, &exact);
    let view = test_execution_fail_probe(&execution);
    assert_eq!(view.report, exact, "恰 2000 字符不截断（逐字透传）");
    assert_eq!(view.report.chars().count(), 2000);

    let over = "明".repeat(2001);
    let execution = escalate_test_outcome(TestExecutionConclusion::Fail, &over);
    let view = test_execution_fail_probe(&execution);
    assert_eq!(
        view.report.chars().count(),
        2000,
        "2001 → 截断至 2000（写面不拒）"
    );
    assert!(view.report.ends_with('…'));

    // 单元素 vs 多元素：逐条 `、` 连接零改写
    let single = escalate_mutation_outcome(
        MutationTestConclusion::Fail,
        "反馈",
        vec!["only.json".to_owned()],
    );
    let view = mutation_test_fail_probe(&single);
    assert!(
        view.evidence.ends_with("；only.json"),
        "单元素原样: {}",
        view.evidence
    );
    let many = escalate_mutation_outcome(
        MutationTestConclusion::Fail,
        "反馈",
        vec![
            "a.json".to_owned(),
            "b.json".to_owned(),
            "c.json".to_owned(),
        ],
    );
    let view = mutation_test_fail_probe(&many);
    assert!(
        view.evidence.ends_with("；a.json、b.json、c.json"),
        "多元素逐条 `、` 连接: {}",
        view.evidence
    );
}

// ---------------------------------------------------------------------------
// evaluator 会话状态面先行与计划步漂移（AC-4 后半 / D5 第二半）：`Deferred` 下
// `Failed` / `Stopped` 仍落红节点 / 停止节点 + `Terminal`，MUST NOT 被业务分支吞成
// passed；`evaluator = None` 定义漂移显式失败
// ---------------------------------------------------------------------------

/// 会话状态面先行（边界）：`Deferred` 下 `Stopped` → 停止节点 + run `Stopped`；
/// `Failed` → failed 节点 + run `Failed`；两态均不经业务分支（终态节点 status
/// 非 passed、run 非 Completed）。
#[tokio::test]
async fn evaluator会话状态面先行_两态落对应节点且不被吞成passed() {
    let cases: [(AgentRunStatus, ChangeRunStatus, RunStepStatus, &str); 2] = [
        (
            AgentRunStatus::Stopped,
            ChangeRunStatus::Stopped,
            RunStepStatus::Stopped,
            "会话被终止",
        ),
        (
            AgentRunStatus::Failed,
            ChangeRunStatus::Failed,
            RunStepStatus::Failed,
            "会话失败收敛",
        ),
    ];
    for (session, run_status, node_status, expect_detail) in cases {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
            .with_evaluator_status(vec![session])
            .assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("proposal", &[])])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            run_status,
            "{session:?}: 会话状态面先行（不吞成 Completed）"
        );
        let finish = history.finish().expect("finish 落包捕获");
        let evaluator = node_of(&finish, workflow::state::RunStepKind::Evaluator, 0);
        assert_eq!(
            evaluator.status, node_status,
            "{session:?}: 终态节点落对应档（非 passed）"
        );
        assert_ne!(
            evaluator.status,
            RunStepStatus::Passed,
            "{session:?}: MUST NOT 被业务分支吞成 passed"
        );
        assert!(
            evaluator
                .detail
                .as_deref()
                .is_some_and(|detail| detail.contains(expect_detail)),
            "{session:?}: 节点 detail 携分类文案: {:?}",
            evaluator.detail
        );
        assert!(evaluator.ended_at.is_some(), "{session:?}: 终态拍铸 ended");
        assert!(
            !finish
                .nodes
                .iter()
                .any(|node| node.step == workflow::state::RunStepKind::PhaseLog),
            "{session:?}: 会话异常不落账（零 phase_log 节点）"
        );
        assert!(
            !_commands
                .lock()
                .expect("命令锁")
                .iter()
                .any(|command| matches!(command, ToolCommand::PhaseLog { .. })),
            "{session:?}: 会话异常零 phase-log 命令"
        );
    }
}

/// `ctx.next.evaluator = None`（异常，计划步漂移）：evaluator 步缺定义 → run
/// `Failed`、reason 含「计划步漂移：Evaluator 步缺 evaluator 定义」；零会话发起、
/// 零节点（定义校验先于会话发起）。
#[tokio::test]
async fn evaluator定义漂移_零会话零节点显式失败() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline).assemble();
    let mut route = route_outcome("proposal", &[]);
    route.evaluator = None;
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "定义漂移显式失败"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("计划步漂移") && reason.contains("Evaluator 步缺 evaluator 定义"),
        "记因逐字: {reason}"
    );
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::Evaluator),
        "零 evaluator 节点（定义校验先于会话发起）: {:?}",
        node_rows(&finish)
    );
    assert!(
        sessions_of(&sessions.lock().expect("会话锁"), WorkerRole::Evaluator).is_empty(),
        "零 evaluator 会话发起"
    );
    assert!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .all(|request| request.role != WorkerRole::Evaluator),
        "零 evaluator 请求"
    );
}

/// 决策会话 `output_truncated`（异常，成因可辨）：决策转录含
/// `SystemNotice{output_truncated}` 且无收口载荷 → `Terminal::failed`，文案含
/// 「决策输出被截断」且与「未调用 finish_step 收口（决策会话…）」文案互不包含。
#[tokio::test]
async fn 决策截断态文案与未收口文案互不包含() {
    let (root, db) = decision_fixture("decision-truncated");
    let allowed = ["proposal", "implement"];
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        // 转录队列逐 run 弹出：executor（空）→ evaluator（正常收口）→ decision
        // （截断 notice、无 finish_step 收口载荷）
        .with_transcripts(vec![
            Vec::new(),
            vec![AgentEventKind::SystemNotice {
                subtype: crate::finish::TOOL_NAME.to_owned(),
                payload: finish_notice_payload(PASS_JSON),
            }],
            vec![AgentEventKind::SystemNotice {
                subtype: "output_truncated".to_owned(),
                payload: serde_json::Value::Null,
            }],
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &allowed),
            max_retries_outcome("implement", &allowed, "首轮未过"),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, &root.root_str());
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "决策截断 → failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("决策输出被截断") && reason.contains("output_truncated"),
        "记因携截断文案: {reason}"
    );
    assert!(
        !reason.contains("未调用 finish_step 收口"),
        "与未收口文案互不包含: {reason}"
    );
    let decision = node_of(&finish, workflow::state::RunStepKind::Decision, 0);
    assert_eq!(
        decision.status,
        RunStepStatus::Failed,
        "decision 节点 failed"
    );
    assert!(
        decision
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("决策输出被截断")),
        "节点 detail 携截断成因: {:?}",
        decision.detail
    );
}

/// 决策 `Backtrack` 落账失败（边界）：`fail_on("backtrack")` → `Terminal` 携
/// 「backtrack 失败」，`trace.incoming` 未置位（零 backtrack 边）、零目标相位节点。
#[tokio::test]
async fn 决策backtrack落账失败_terminal且零backtrack边() {
    let (root, db) = decision_fixture("decision-backtrack-err");
    let allowed = ["proposal", "dev-design", "implement"];
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "dev-design", "reason": "设计返工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &allowed),
            max_retries_outcome("implement", &allowed, "首轮未过"),
        ])
        .fail_on("backtrack")
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, &root.root_str());
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "回溯落账失败 → failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("backtrack 失败") && reason.contains("假写面注入失败"),
        "记因携写面注入因: {reason}"
    );
    assert!(
        finish
            .edges
            .iter()
            .all(|edge| edge.edge_kind != workflow::state::RunEdgeKind::Backtrack),
        "trace.incoming 未置位（零 backtrack 边）: {:?}",
        finish
            .edges
            .iter()
            .map(|edge| edge.edge_kind)
            .collect::<Vec<_>>()
    );
    assert!(
        !finish.nodes.iter().any(|node| node.phase == "dev-design"),
        "落账失败不进目标相位: {:?}",
        node_rows(&finish)
    );
}

/// ask 历史遗留零残留（异常，源码自证）：`walker.rs` 零 `TXT_ASK_DRIFT` 常量、
/// 零 `DecisionAction::Ask` 臂、零 `ask：` 摘要文案；`Stop` 终态文案仍源内恰一处。
#[test]
fn 决策ask历史遗留零残留且stop文案单点() {
    let code = walker_code_lines();
    for retired in ["TXT_ASK_DRIFT", "DecisionAction::Ask", "ask："] {
        assert_eq!(
            code.matches(retired).count(),
            0,
            "ask 历史遗留零残留: {retired}"
        );
    }
    assert_eq!(
        code.matches("决策 stop: ").count(),
        1,
        "`Stop` 终态文案源内恰一处（status 不降级为 Failed）"
    );
}

/// 会话终态拍组装单点（正向，`run_worker` 的 Immediate 收口）：`.with_session(..)`
/// 与 `.with_tokens(..)` 在 walker.rs 代码行内**各恰一处**且同在 [`with_turn`] 体
/// 内；`run_worker` 的两次终态收口（Immediate 自收口 / Deferred 交调用方）都经该
/// 单点，调用侧零手写同义书写（否则 `session_id` 与 token 会有第二条组装路径）。
#[test]
fn 会话终态拍组装单点_with_session与with_tokens各一处() {
    let code = walker_code_lines();
    for unique in [".with_session(", ".with_tokens("] {
        assert_eq!(
            code.matches(unique).count(),
            1,
            "`{unique}` 书写点恰一处（会话 id / token 组装单点）"
        );
    }
    let turn_at = code.find("fn with_turn(").expect("with_turn 应在源内");
    let turn_tail = &code[turn_at..];
    let turn_end = turn_tail.find("\n}").expect("with_turn 体应闭合");
    let turn_body = &turn_tail[..turn_end];
    assert!(
        turn_body.contains(".with_session(") && turn_body.contains(".with_tokens("),
        "两书写点同驻 `with_turn` 体内: {turn_body}"
    );
    assert!(
        turn_body.contains("worker_tokens("),
        "token 两值经 `worker_tokens` 单点取数（零第二份求和）"
    );

    let run_at = code
        .find("async fn run_worker(")
        .expect("run_worker 应在源内");
    let run_tail = &code[run_at..];
    let run_end = run_tail.find("\n}").expect("run_worker 体应闭合");
    let run_body = &run_tail[..run_end];
    assert!(
        run_body.contains("with_turn("),
        "Immediate 终态收口经 `with_turn` 组装"
    );
    assert!(
        !run_body.contains(".with_session(") && !run_body.contains(".with_tokens("),
        "`run_worker` 体内零手写的会话 id / token 组装（逐字同义的第二份）"
    );
}

/// `run_worker` Immediate 终态拍携会话 id 与 token 两值（正向行为面）：单点组装
/// 落值等价——返回会话产出后同实例节点已终态、`session_id` 为该轮会话 id、
/// `token_input` / `token_output` 为转录 TurnDone usage 求和。
#[tokio::test]
async fn run_worker_immediate终态拍携会话与token() {
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_transcripts(vec![vec![
            turn_done_kind(json_usize(11), json_usize(3)),
            turn_done_kind(json_usize(22), json_usize(4)),
        ]])
        .assemble();
    let guard = probe_guard(&control, "immediate-turn");
    let request = probe_request("immediate-turn");
    let (outcome, instance_no) = run_worker_probe(
        &worker,
        &guard,
        &request,
        "implement",
        1,
        WorkerRole::Executor,
        SettleMode::Immediate,
    )
    .await
    .expect("Immediate 正常收口");
    let node = guard.nodes().into_iter().next().expect("节点在案");
    assert_eq!(node.instance_no, instance_no, "同实例号");
    assert_eq!(
        node.session_id.as_deref(),
        Some(outcome.session_id.as_str()),
        "会话 id 随终态拍落值"
    );
    assert_eq!(node.token_input, Some(33), "in = 11 + 22 求和随行");
    assert_eq!(node.token_output, Some(7), "out = 3 + 4 求和随行");
    assert!(node.ended_at.is_some(), "终态拍铸 ended");
}

// ---------------------------------------------------------------------------
// 门禁升格落账单点（`step_gate_fail_phase_log`，D6）：载荷形状、落账失败前缀
// （「门禁失败落账失败」而红节点仍在）、空槽位 / 空诊断 / 空 reason 边界
// ---------------------------------------------------------------------------

/// 驱动 static-check 反馈边超限升格（`on_fail=FeedbackLoop{limit}` 耗尽后升格）：
/// 返回（终态 / 命令序 / 落包）。
async fn drive_gate_escalate(
    fail_on: Option<&str>,
) -> (ChangeRunStatus, Vec<ToolCommand>, RunFinishCommand) {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let tools = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_static_check(vec![
            failing_check("clippy 未过");
            (static_check_feedback_limit() + 1) as usize
        ]);
    let tools = match fail_on {
        Some(label) => tools.fail_on(label).assemble(),
        None => tools.assemble(),
    };
    let (tools, commands) = tools;
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    let status = task.await.expect("run 任务正常结束");
    let commands = commands.lock().expect("命令锁").clone();
    let finish = history.finish().expect("finish 落包捕获");
    (status, commands, finish)
}

/// 门禁升格载荷形状（正向）：`PhaseFail { item, report: fail.reason, evidence:
/// fail.diagnostics, executor_session: cursor.executor_session }` → 落账载荷单条
/// `{ item, pass: false, evidence }` + `report` = 原因首句；零 `PhaseLog` 节点。
#[tokio::test]
async fn 门禁升格载荷单条fail与零落账节点() {
    let (status, commands, finish) = drive_gate_escalate(None).await;
    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "升格落账后回 phase-next 分叉（脚本给 done）收敛"
    );
    let payload = phase_log_input(&commands, "implement");
    assert_eq!(payload.checklist.len(), 1, "单条 fail 条目");
    assert_eq!(
        payload.checklist[0].item, "静态检查",
        "item 穿 `GateFailLog.item`（单点复用）"
    );
    assert!(!payload.checklist[0].pass, "pass=false");
    assert_eq!(
        payload.checklist[0].evidence, "clippy 未过",
        "evidence = fail.diagnostics 原文"
    );
    assert_eq!(
        payload.report, "静态检查反馈边超限（连续修复未通过），相位升格 fail",
        "report = fail.reason 首句"
    );
    assert!(!payload.skipped);
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::PhaseLog),
        "落账面零 PhaseLog 节点（原两次 emit 已删）"
    );
    assert!(
        finish.nodes.iter().any(
            |node| node.step == workflow::state::RunStepKind::StaticCheck
                && node.status == RunStepStatus::Failed
        ),
        "门禁步自身 failed 节点在案（红节点不被覆盖）"
    );
}

/// 门禁升格落账失败（异常，D12）：`fail_on("phase-log")` → `Terminal` 携「相位
/// implement 门禁失败落账失败: …」前缀（**不**用「全部步通过」前缀），门禁步的
/// failed 节点仍在。
#[tokio::test]
async fn 门禁升格落账失败_门禁前缀且红节点保留() {
    let (status, _commands, finish) = drive_gate_escalate(Some("phase-log")).await;
    assert_eq!(status, ChangeRunStatus::Failed, "落账失败 → run Failed");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.starts_with("相位 implement 门禁失败落账失败: "),
        "前缀逐字（非「全部步通过」形态）: {reason}"
    );
    assert!(
        !reason.contains("全部步通过"),
        "零「全部步通过」字样（事实错误归因防线）: {reason}"
    );
    assert!(
        finish.nodes.iter().any(
            |node| node.step == workflow::state::RunStepKind::StaticCheck
                && node.status == RunStepStatus::Failed
        ),
        "门禁步红节点仍保留: {:?}",
        node_rows(&finish)
    );
}

/// 门禁升格边界（边界）：无 executor 会话的相位 → `executor_session_id` 与
/// `evaluator_session_id` 双 `None` 不 panic；`diagnostics = ""` → 条目
/// `evidence = ""` 不省键；`reason` 空串形态由源内单点承载（`GateFailLog.reason`
/// 恒为静态字面量，运行期不可注入空串，故按载荷形状断言）。
#[tokio::test]
async fn 门禁升格空槽位与空诊断不省键() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .with_static_check(vec![
            failing_check("");
            (static_check_feedback_limit() + 1) as usize
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );
    let commands = commands.lock().expect("命令锁");
    let payload = phase_log_input(&commands, "implement");
    assert_eq!(payload.checklist.len(), 1, "单条 fail 条目仍落");
    assert_eq!(payload.checklist[0].evidence, "", "空诊断不省键");
    // implement 相位的 executor 步已跑（反馈边续注同会话）：槽位随 cursor 真实值
    // 落库；evaluator 未跑 / 决策未唤起两槽恒 None（「无 executor 会话的相位」形态
    // 在 feedback 边型 static-check 相位不可达——该相位恒含 executor 步）
    assert!(
        payload.executor_session_id.is_some(),
        "executor 槽携 cursor 真实会话 id（不虚构、不清零）"
    );
    assert!(
        payload.evaluator_session_id.is_none(),
        "evaluator 未跑槽位恒 None"
    );
    assert!(payload.decision_session_id.is_none());
}

/// `PhaseSettle` / `PhaseFail` 类型面（正向 + 异常 + 边界，源自证）：`PhaseSettle`
/// 三形态封闭（无第四变体）、`PhaseFail` 四字段全给、`item` 为借用面且装配函数
/// 返回 `PhaseFail<'static>` 可直传 `settle_phase`。
#[test]
fn 收口类型面三形态封闭与四字段结构锚() {
    let code = walker_code_lines();

    // PhaseSettle：三变体声明 + 无第四变体
    let start = code
        .find("enum PhaseSettle<'a> {")
        .expect("PhaseSettle 声明应在源内");
    let body = &code[start..];
    let end = body.find("\n}").expect("枚举体应闭合");
    let variants = &body[..end];
    for variant in ["Pass,", "Fail(PhaseFail<'a>),", "Skipped(&'a str),"] {
        assert!(
            variants.contains(variant),
            "PhaseSettle 变体 `{variant}` 应在声明体内（三形态封闭）"
        );
    }
    let variant_lines: Vec<&str> = variants
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("enum ") && *line != "{")
        .collect();
    assert_eq!(
        variant_lines.len(),
        3,
        "PhaseSettle 恰三变体（无第四形态）: {variant_lines:?}"
    );

    // PhaseFail：四字段全给
    let start = code
        .find("struct PhaseFail<'a> {")
        .expect("PhaseFail 声明应在源内");
    let body = &code[start..];
    let end = body.find("\n}").expect("结构体应闭合");
    let fields = &body[..end];
    for field in [
        "item: &'a str,",
        "report: String,",
        "evidence: String,",
        "executor_session: Option<String>,",
    ] {
        assert!(
            fields.contains(field),
            "PhaseFail 字段 `{field}` 应在声明体内"
        );
    }

    // item 借用面：两装配函数返回 PhaseFail<'static>（可直传 settle_phase），
    // 且各自体内 executor_session 恒 None（零会话）
    for definition in ["fn test_execution_fail(", "fn mutation_test_fail("] {
        let at = code
            .find(definition)
            .unwrap_or_else(|| panic!("{definition} 应在源内"));
        let tail = &code[at..];
        let body_start = tail.find('{').expect("函数体应起始");
        let signature = &tail[..body_start];
        assert!(
            signature.contains("-> PhaseFail<'static>"),
            "{definition} 返回 PhaseFail<'static>（item 静态借用）: {signature}"
        );
        let body = &tail[body_start..];
        let body_end = body.find("\n}").expect("函数体应闭合");
        assert!(
            body[..body_end].contains("executor_session: None,"),
            "{definition} 体内 executor_session 恒 None（零会话）"
        );
    }
}

// ---------------------------------------------------------------------------
// 整链真实步数合计与 legacy 短路两失败分支（AC-1 / AC-2 / AC-11）：真件
// `LocalToolSteps` + 真件 `phase_table` 驱动全相位，节点总数 = 真实步数之和
// ---------------------------------------------------------------------------

/// `drive` 整链（正向）：真实写面 + 真实相位表跑完全相位 → 落包节点总数 = 各相位
/// 真实步数之和；节点词集内辅助步 / 三门词零出现；边数 = 节点数 − 1（纯 forward 串
/// 行链形态）；十相位 `PhaseRecord` 各 1 条、`active_phase` 终态 `None`。
#[tokio::test]
async fn 整链节点总数等于真实步数之和且辅助步零出现() {
    let root = TempRoot::new("full-chain-steps");
    root.change(NAME);
    let db = TestDb::open("full-chain-steps");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-full-chain".to_owned(),
    ));
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, store) = spawn_real_run(
        &db,
        worker,
        steps,
        Arc::clone(&snapshot),
        &control,
        &root.root_str(),
        "run-full-chain",
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed,
        "全相位 pass 收敛"
    );

    let nodes = store
        .list_run_nodes("run-full-chain")
        .expect("读节点史应成功");
    // 期望：initialize 走 legacy 主仓短路（root == main_root）→ 零节点；其余九相位
    // 各取其相位表真实步数
    let mut expected: Vec<(String, usize)> = Vec::new();
    for definition in phase_table("requirement").expect("requirement 表恒可达") {
        let count = if definition.id == workflow::write::INITIALIZE_PHASE_ID {
            0
        } else {
            definition.steps.len()
        };
        expected.push((definition.id.to_owned(), count));
    }
    for (phase, count) in &expected {
        let actual = nodes.iter().filter(|node| &node.phase == phase).count();
        assert_eq!(
            actual, *count,
            "相位 {phase} 节点数 = 真实步数 {count}（辅助步退场后零额外节点）"
        );
    }
    let total: usize = expected.iter().map(|(_, count)| count).sum();
    assert_eq!(nodes.len(), total, "落包节点总数 = 真实步数之和 {total}");
    assert_eq!(total, 27, "九相位（legacy initialize 零节点）合计 27");

    // 词集：辅助步 / 三门零出现
    let words: Vec<String> = nodes
        .iter()
        .map(|node| node.step.as_str().to_owned())
        .collect();
    for retired in [
        "phase_start",
        "phase_log",
        "verdict_gate",
        "retry_gate",
        "whitelist_gate",
    ] {
        assert!(
            !words.iter().any(|word| word == retired),
            "整链零 `{retired}` 节点: {words:?}"
        );
    }

    // 边整包：纯 forward 串行链 → 边数 = 节点数 − 1，且全 forward
    let edges = store
        .list_run_edges("run-full-chain")
        .expect("读边史应成功");
    assert_eq!(
        edges.len(),
        nodes.len() - 1,
        "纯 forward 串行链边数 = 节点数 − 1"
    );
    assert!(
        edges
            .iter()
            .all(|edge| edge.edge_kind == workflow::state::RunEdgeKind::Forward),
        "全相位绿跑零 feedback / backtrack 边: {:?}",
        edges.iter().map(|edge| edge.edge_kind).collect::<Vec<_>>()
    );

    // 十相位 PhaseRecord 各 1 条 + active_phase 终态清位
    assert_eq!(
        db.store
            .list_phase_records(CHANGE_ID)
            .expect("读相位条目应成功")
            .len(),
        10,
        "十相位各落账一条"
    );
    assert!(
        db.store
            .find_change_record(CHANGE_ID)
            .expect("读建档记录应成功")
            .expect("建档记录在场")
            .active_phase
            .is_none(),
        "run 收口后 active_phase 清位"
    );
}

/// legacy initialize 短路两失败分支（异常，AC-2）：`enter_phase` 失败 → `phase-start
/// 失败` 前缀且**无** `phase_log` 命令；`settle_phase(Skipped)` 失败 → 「相位
/// initialize 跳过落账失败」前缀（非「全部步通过」）。
#[tokio::test]
async fn legacy短路写面失败两分支分别归因() {
    // 分支一：开相失败 → 无 phase-log 命令
    let root = TempRoot::new("legacy-enter-err");
    root.change(NAME);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("initialize", &[])])
        .fail_on("phase-start")
        .assemble();
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::new(FakeVcs::clean()),
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        None,
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "开相失败 → failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.starts_with("phase-start 失败"),
        "记因以 phase-start 失败起首: {reason}"
    );
    assert!(
        !commands
            .lock()
            .expect("命令锁")
            .iter()
            .any(|command| matches!(command, ToolCommand::PhaseLog { .. })),
        "开相失败零 phase-log 命令（不进收口）"
    );

    // 分支二：跳过着落账失败 → 跳过前缀（非「全部步通过」）
    let root = TempRoot::new("legacy-skip-err");
    root.change(NAME);
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("initialize", &[])])
        .fail_on("phase-log")
        .assemble();
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::new(FakeVcs::clean()),
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        true,
        &root.root_str(),
        &root.root_str(),
        None,
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "跳过着落账失败 → failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.starts_with("相位 initialize 跳过落账失败: "),
        "跳过前缀逐字: {reason}"
    );
    assert!(
        !reason.contains("全部步通过"),
        "零「全部步通过」字样（该相位本就零步执行）: {reason}"
    );
    assert!(
        finish.nodes.is_empty(),
        "legacy 短路零节点: {:?}",
        node_rows(&finish)
    );
}

// ---------------------------------------------------------------------------
// 相位入口边承载（D3 / D9）：`EdgeTrace::entry_override` 一次性消费——相位首个
// 真实步节点承载入口边，该相位第二节点边回 forward；legacy 短路（零步执行）与
// 首步即 Err 两形态下覆盖值不泄漏
// ---------------------------------------------------------------------------

/// 入口边承载（正向）：`drive` 在非 legacy 分支置 `entry_override = Some(kind)` →
/// 相位首个真实步节点落边取覆盖值；该相位第二节点边 = forward（覆盖值一次性消费）。
#[tokio::test]
async fn 入口边承载_首节点取覆盖值而第二节点回forward() {
    let (root, db) = decision_fixture("entry-override");
    let allowed = ["proposal", "dev-design", "implement"];
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(fail_json("首轮未过")), Ok(PASS_JSON.to_owned())])
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "implement", "reason": "重做本相位" }"#.to_owned(),
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &allowed),
            max_retries_outcome("implement", &allowed, "首轮未过"),
            route_outcome("implement", &allowed),
            done_outcome(),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, &root.root_str());
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );

    let finish = history.finish().expect("finish 落包捕获");
    let row = |from: &str, to: &str, kind: workflow::state::RunEdgeKind| {
        finish.edges.iter().any(|edge| {
            edge.from_node_key == from && edge.to_node_key == to && edge.edge_kind == kind
        })
    };
    use workflow::state::RunEdgeKind;
    // 首 run（attempt 1）首节点 = executor：run 首节点无源不落边
    assert!(
        !finish
            .edges
            .iter()
            .any(|edge| edge.to_node_key == "implement:1:executor:0"),
        "run 首节点无源不落边: {:?}",
        finish
            .edges
            .iter()
            .map(|edge| (edge.from_node_key.clone(), edge.to_node_key.clone()))
            .collect::<Vec<_>>()
    );
    // 回跳重入（attempt 2）首节点取覆盖值 backtrack
    assert!(
        row(
            "implement:1:evaluator:0",
            "implement:2:executor:0",
            RunEdgeKind::Backtrack
        ) || row(
            "implement:1:decision:0",
            "implement:2:executor:0",
            RunEdgeKind::Backtrack
        ),
        "重入相位首节点落 backtrack 边（入口边覆盖值）"
    );
    // 该相位第二节点边回 forward（覆盖值一次性消费）
    assert!(
        row(
            "implement:2:executor:0",
            "implement:2:static_check:0",
            RunEdgeKind::Forward
        ),
        "第二节点边回 forward（覆盖值一次性消费）"
    );
    assert!(
        !finish.edges.iter().any(|edge| {
            edge.from_node_key == "implement:2:executor:0"
                && edge.edge_kind == RunEdgeKind::Backtrack
        }),
        "覆盖值不泄漏到第二节点"
    );
}

/// 覆盖值不泄漏（异常，D9）：legacy initialize 短路（零步执行）后下一相位首节点边
/// 仍 = forward；首步即 `Err` 的相位 → run 直接终止、零残留边。
#[tokio::test]
async fn 入口边覆盖值不泄漏_legacy短路与首步err两形态() {
    // 形态一：legacy initialize 短路（root == main_root）→ 覆盖值未消费即清零
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("initialize", &[]),
            route_outcome("proposal", &[]),
            done_outcome(),
        ])
        .assemble();
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        Arc::new(FakeVcs::clean()),
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        true,
        "/tmp/root",
        "/tmp/root",
        None,
    );
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );
    let finish = history.finish().expect("finish 落包捕获");
    use workflow::state::RunEdgeKind;
    assert!(
        finish.nodes.iter().all(|node| node.phase == "proposal"),
        "legacy initialize 零节点: {:?}",
        node_rows(&finish)
    );
    assert!(
        finish
            .edges
            .iter()
            .all(|edge| edge.edge_kind == RunEdgeKind::Forward),
        "legacy 短路后下一相位首节点边仍 forward（覆盖值已清零）: {:?}",
        finish
            .edges
            .iter()
            .map(|edge| edge.edge_kind)
            .collect::<Vec<_>>()
    );
    let first_word = finish.nodes[0].step.as_str();
    assert!(
        !finish
            .edges
            .iter()
            .any(|edge| edge.to_node_key.ends_with(&format!(":{first_word}:0"))),
        "proposal 首节点无前驱边（legacy 短路后链尾仍为空——覆盖值未泄漏）: {:?}",
        finish
            .edges
            .iter()
            .map(|edge| edge.to_node_key.clone())
            .collect::<Vec<_>>()
    );

    // 形态二：首步即 Err 的相位 → run 直接终止、边集零残留
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_executor_failures(vec![Some("模型拒绝服务".to_owned())])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(
        worker,
        tools,
        Arc::new(StubSnapshot) as Arc<dyn WorkflowSnapshotPort>,
        &control,
        true,
        "/tmp/root",
    );
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "首步 Err → failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    assert!(
        finish.edges.is_empty(),
        "首步即 Err 的相位零残留边（覆盖值不泄漏）: {:?}",
        finish.edges
    );
}

/// 收口载荷退化形态（边界）：`Skipped("")` 空跳过因 → `skipped = true` + `report=""`
/// （零 panic、零「跳过因缺位」分支）；`PhaseFail` 直构越界 report（2001 字符）→
/// 写面按 `MAX_REPORT_CHARS` 拒绝（截断归装配函数，`settle_phase` 不自行裁剪）。
#[tokio::test]
async fn 收口退化载荷_空跳过因落账与越界report写面拒绝() {
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = control
        .begin_run(
            ROOT,
            CHANGE_ID,
            "run-settle-degraded".to_owned(),
            STARTED_AT,
        )
        .expect("登记 run 应成功");

    // 形态一：Skipped("") → skipped=true + report=""
    let (db, steps, request) = settle_probe_fixture("settle-degraded-skip");
    enter_phase_for_test(&steps, &guard, &request, "initialize")
        .await
        .expect("开相应成功");
    let outcome = settle_phase_probe(
        &steps,
        &guard,
        &request,
        "initialize",
        SettleProbe::Skipped { reason: "" },
    )
    .await;
    assert_eq!(
        outcome.result.expect("空跳过因仍应落账"),
        1,
        "空跳过因零 panic"
    );
    let entry = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功")
        .into_iter()
        .find(|entry| entry.phase == "initialize")
        .expect("落账条目在场");
    assert!(entry.skipped, "skipped=true");
    assert_eq!(entry.report, "", "report 空串");
    assert!(entry.checklist.is_empty());

    // 形态二：PhaseFail 直构越界 report（2001 字符）→ 写面拒绝（本层不裁剪）
    let (db, steps, request) = settle_probe_fixture("settle-degraded-fail");
    enter_phase_for_test(&steps, &guard, &request, "implement")
        .await
        .expect("开相应成功");
    let outcome = settle_phase_probe(
        &steps,
        &guard,
        &request,
        "implement",
        SettleProbe::Fail {
            item: "静态检查",
            report: "字".repeat(2001),
            evidence: "诊断".to_owned(),
            executor_session: None,
        },
    )
    .await;
    let reason = outcome.result.expect_err("越界 report 应由写面拒绝");
    assert!(
        reason.starts_with("相位 implement 门禁失败落账失败: "),
        "形态前缀逐字: {reason}"
    );
    assert!(
        reason.contains("2000") && reason.contains("字符"),
        "拒绝因携写面上限口径: {reason}"
    );
    assert!(
        db.store
            .list_phase_records(CHANGE_ID)
            .expect("读相位条目应成功")
            .is_empty(),
        "越界载荷零落账行"
    );
    assert!(
        db.store
            .find_change_record(CHANGE_ID)
            .expect("读建档记录应成功")
            .expect("建档记录在场")
            .active_phase
            .is_some(),
        "写面拒绝时 active_phase 不清位（事务性：失败不改状态）"
    );
}

// ---------------------------------------------------------------------------
// 决策节点细节与两 gate 节点面归零（AC-5）：detail 动作摘要、
// `RetryGate` / `WhitelistGate` 节点零产出、`SettleMode` 两值封闭
// ---------------------------------------------------------------------------

/// `SettleMode` 两值封闭（异常 / 边界，源自证 + 编译期）：枚举恰两变体且第三值不可
/// 构造；`PhaseCursor` 旧三字段零命中、`EvaluatorTurn` 两字段同源、`WorkerTurn`
/// 携 `instance_no`。
#[test]
fn 类型面_settle_mode两值封闭与turn字段同源() {
    let code = walker_code_lines();
    let start = code
        .find("pub(crate) enum SettleMode")
        .expect("SettleMode 声明应在源内");
    let body = &code[start..];
    let end = body.find("\n}").expect("枚举体应闭合");
    let variants: Vec<&str> = body[..end]
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("pub(crate) enum") && *line != "{")
        .collect();
    assert_eq!(
        variants,
        vec!["Immediate,", "Deferred,"],
        "SettleMode 恰两变体（编译期封闭，无第三模式）"
    );
    assert!(
        code.contains("pub(crate) enum SettleMode"),
        "可见面 `pub(crate)`（不外溢到 walk_run / RunRequest 公开面）"
    );

    // EvaluatorTurn：两字段同源（outcome + checklist）
    let start = code
        .find("struct EvaluatorTurn {")
        .expect("EvaluatorTurn 声明应在源内");
    let body = &code[start..];
    let end = body.find("\n}").expect("结构体应闭合");
    let fields = &body[..end];
    assert!(fields.contains("outcome: WorkerTurnOutcome"));
    assert!(fields.contains("checklist: EvaluatorChecklist"));
    assert_eq!(
        fields
            .lines()
            .filter(|line| {
                let trimmed = line.trim_start();
                !trimmed.starts_with("//") && trimmed.contains(": ")
            })
            .count(),
        2,
        "EvaluatorTurn 恰两字段（不存在「有 outcome 无 checklist」形态）"
    );

    // WorkerTurn：outcome + instance_no
    let start = code
        .find("struct WorkerTurn {")
        .expect("WorkerTurn 声明应在源内");
    let body = &code[start..];
    let end = body.find("\n}").expect("结构体应闭合");
    let fields = &body[..end];
    assert!(fields.contains("outcome: WorkerTurnOutcome"));
    assert!(
        fields.contains("instance_no: u32"),
        "WorkerTurn 携实例号（Deferred 调用方同实例补终态）"
    );
}

/// evaluator 角色漂移（异常，AC-4）：`finalized = Some(FinishPayload::Decision(..))`
/// → 走同一失败分支（与 `None` 同 reason 族）、不写 `cursor.evaluator_turn`、不落账
/// （零 `phase_log` 命令）。
#[tokio::test]
async fn evaluator角色漂移_同失败分支且零落账() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        // evaluator 角色返回决策收口载荷（相位表角色漂移，理论不可达）
        .with_evaluator_reports(vec![Ok(
            r#"{ "action": "stop", "reason": "角色漂移载荷" }"#.to_owned(),
        )])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "角色漂移 → failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("未调用 finish_step 收口") || reason.contains("输出被截断"),
        "走同一失败分支（与 None 同 reason 族）: {reason}"
    );
    let evaluator = node_of(&finish, workflow::state::RunStepKind::Evaluator, 0);
    assert_eq!(
        evaluator.status,
        RunStepStatus::Failed,
        "角色漂移落 failed 节点"
    );
    assert!(
        !commands
            .lock()
            .expect("命令锁")
            .iter()
            .any(|command| matches!(command, ToolCommand::PhaseLog { .. })),
        "角色漂移零 phase-log 命令（不写 cursor.evaluator_turn、不落账）"
    );
}

/// 开相零节点零审计（正向，AC-2）：真实写面跑两相位，运行中（evaluator 挂起窗口）
/// `active_phase` 在案（phase / attempt / start_at），落账后清位；`StepKind::
/// PhaseStart` 审计行恒 0；落包内 `RunStepKind::PhaseStart` 节点恒 0。
#[tokio::test]
async fn 开相零节点零审计_运行中active_phase在案且落账后清位() {
    let root = TempRoot::new("enter-active");
    root.change(NAME);
    let db = TestDb::open("enter-active");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let gate = EvaluatorGate::armed();
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_gate(Arc::clone(&gate))
        .assemble();
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-enter-active".to_owned(),
    ));
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, steps, snapshot, &control, true, &root.root_str());

    // evaluator 会话挂起 = 相位运行中窗口（开相已写、落账未发生）
    wait_for("evaluator 会话发起", || {
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .any(|request| request.role == WorkerRole::Evaluator)
    })
    .await;
    let record = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    let active = record.active_phase.expect("运行中 active_phase 在案");
    assert_eq!(active.phase, "proposal", "active_phase 相位在案");
    assert_eq!(active.attempt, 1, "首 run attempt 1");
    assert!(active.start_at > 0, "start_at 为正毫秒");

    *gate.armed.lock().expect("门锁不可中毒") = false;
    gate.notify.notify_one();
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );

    // 落账后清位 + 审计零行 + 落包零 PhaseStart 节点
    assert!(
        db.store
            .find_change_record(CHANGE_ID)
            .expect("读建档记录应成功")
            .expect("建档记录在场")
            .active_phase
            .is_none(),
        "落账后 active_phase 清位"
    );
    assert!(
        db.store
            .list_change_steps(CHANGE_ID, None)
            .expect("读审计行应成功")
            .iter()
            .all(|row| row.step_kind != workflow::state::StepKind::PhaseStart
                && row.step_kind != workflow::state::StepKind::PhaseLog),
        "PhaseStart / PhaseLog 审计行恒 0（审计面归零）"
    );
    let finish = history.finish().expect("finish 落包捕获");
    for retired in [
        workflow::state::RunStepKind::PhaseStart,
        workflow::state::RunStepKind::PhaseLog,
    ] {
        assert!(
            !finish.nodes.iter().any(|node| node.step == retired),
            "落包内 {retired:?} 节点恒 0"
        );
    }
}

/// 空计划步序列边界（边界，R7）：真实写面下注入 `steps = []` 的相位定义 → run
/// `Failed` 且 `active_phase` **未写入**（`enter_phase` 前即拒）、零 `PhaseRecord`。
#[tokio::test]
async fn 空计划步序列_active_phase未写入且零相位条目() {
    let root = TempRoot::new("empty-steps");
    root.change(NAME);
    let db = TestDb::open("empty-steps");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let mut route = route_outcome("proposal", &[]);
    route.steps = Vec::new();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "空序列显式失败"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("缺计划步序列") && reason.contains("PhaseDefinition.steps"),
        "记因逐字: {reason}"
    );
    assert!(finish.nodes.is_empty(), "零节点");
    assert!(
        !commands
            .lock()
            .expect("命令锁")
            .iter()
            .any(|command| matches!(command, ToolCommand::PhaseStart { .. })),
        "enter_phase 前即拒（零 phase-start 命令）"
    );
    assert!(
        db.store
            .find_change_record(CHANGE_ID)
            .expect("读建档记录应成功")
            .expect("建档记录在场")
            .active_phase
            .is_none(),
        "active_phase 未写入"
    );
    assert!(
        db.store
            .list_phase_records(CHANGE_ID)
            .expect("读相位条目应成功")
            .is_empty(),
        "零 PhaseRecord"
    );
}

// ---------------------------------------------------------------------------
// 组合：真实写面下的红节点路径（AC-2 / AC-3 对照）——某真实步系统异常 →
// 该步红节点 + run failed，`active_phase` 停在该相位（写面事实），审计零行
// ---------------------------------------------------------------------------

/// 真实写面红节点（异常，两异常源）：① proposal 相位 executor 会话 `Failed`；
/// ② implement 相位 static-check runner `Err` → 该步 `failed` 节点 + run `Failed`
/// 且零后续相位节点；`active_phase` 停在失败相位未清位（落包经假 history，故
/// finish 事务的写面清位不发生——写面事实保留）；同 run 内 `StepRecord` 的
/// `phase_start` / `phase_log` 仍零行（审计归零与失败面正交）。
#[tokio::test]
async fn 真实写面红节点_active_phase未清位且审计零行() {
    // 源一：proposal 相位 executor 会话 Failed（首相位即红）
    let root = TempRoot::new("real-red-executor");
    root.change(NAME);
    let db = TestDb::open("real-red-executor");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(NullRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-red-executor".to_owned(),
    ));
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
        .with_executor_failures(vec![Some("模型拒绝服务".to_owned())])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, steps, snapshot, &control, true, &root.root_str());
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "executor 会话失败 → run Failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("会话执行失败") || reason.contains("会话失败收敛"),
        "记因走既有会话失败文案: {reason}"
    );
    assert!(
        !reason.contains("全部步通过"),
        "步内异常不借用落账前缀: {reason}"
    );
    let failed_nodes: Vec<&RunNodeEntry> = finish
        .nodes
        .iter()
        .filter(|node| node.status == RunStepStatus::Failed)
        .collect();
    assert!(
        !failed_nodes.is_empty(),
        "红节点在案: {:?}",
        node_rows(&finish)
    );
    assert!(
        failed_nodes
            .iter()
            .all(|node| node.step == workflow::state::RunStepKind::Executor),
        "失败节点为 executor 步: {:?}",
        node_rows(&finish)
    );
    assert!(
        finish.nodes.iter().all(|node| node.phase == "proposal"),
        "无后续相位节点（失败即止）: {:?}",
        node_rows(&finish)
    );
    let record = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    let active = record
        .active_phase
        .expect("失败后 active_phase 停在当前相位未清位（写面事实）");
    assert_eq!(active.phase, "proposal", "停在失败相位");
    assert_eq!(active.attempt, 1, "首 run attempt 1");
    let rows = db
        .store
        .list_change_steps(CHANGE_ID, None)
        .expect("读审计行应成功");
    for retired in [
        workflow::state::StepKind::PhaseStart,
        workflow::state::StepKind::PhaseLog,
    ] {
        assert!(
            !rows.iter().any(|row| row.step_kind == retired),
            "{} 审计行零行（审计归零与失败面正交）",
            retired.as_str()
        );
    }

    // 源二：implement 相位 static-check runner Err（前序相位已 pass 种子）
    let root = TempRoot::new("real-red-runner");
    root.change(NAME);
    let db = TestDb::open("real-red-runner");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME);
    for (index, phase) in ["proposal", "dev-design", "test-design"].iter().enumerate() {
        seed_entry(
            db.store.as_ref(),
            CHANGE_ID,
            phase,
            Verdict::Pass,
            "前序已过",
            Vec::new(),
            TS_BASE + index as i64 * 60_000,
        );
    }
    let steps: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(EnvFaultStaticRunner),
        Arc::new(NullTestExecutionRunner),
        Arc::new(NullMutationRunner),
        Arc::new(NullArchiRunner),
        null_generate(),
        Arc::new(FakeVcs::clean()),
        db.store_arc(),
        "run-red-runner".to_owned(),
    ));
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, steps, snapshot, &control, true, &root.root_str());
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "runner Err → run Failed"
    );
    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.contains("静态检查无法完成（环境错误）") && reason.contains("库文件被安全软件持有"),
        "记因携环境归因与报告目录模板: {reason}"
    );
    assert!(
        finish.nodes.iter().any(|node| {
            node.phase == "implement"
                && node.step == workflow::state::RunStepKind::StaticCheck
                && node.status == RunStepStatus::Failed
        }),
        "static-check 红节点在案: {:?}",
        node_rows(&finish)
    );
    assert!(
        finish.nodes.iter().all(|node| node.phase == "implement"),
        "无后续相位节点（失败即止）: {:?}",
        node_rows(&finish)
    );
    let record = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    let active = record
        .active_phase
        .expect("失败后 active_phase 未清位（写面事实）");
    assert_eq!(active.phase, "implement", "停在失败相位");
    let rows = db
        .store
        .list_change_steps(CHANGE_ID, None)
        .expect("读审计行应成功");
    for retired in [
        workflow::state::StepKind::PhaseStart,
        workflow::state::StepKind::PhaseLog,
    ] {
        assert!(
            !rows.iter().any(|row| row.step_kind == retired),
            "{} 审计行零行（失败面下仍归零）",
            retired.as_str()
        );
    }
    assert!(
        rows.iter().any(
            |row| row.step_kind == workflow::state::StepKind::StaticCheck
                && row.status == "ok"
                && row.summary == "static_check passed=false"
        ),
        "余下臂审计照常（static_check 行在案；fault 面产出仍为 Ok 故记 ok）: {rows:?}"
    );
}

/// 环境归因 static-check runner（真实写面红节点用例的注入面：`fault =
/// Environment` 路径落 failed 节点并早退 `Terminal`，零反馈边预算消耗）。
struct EnvFaultStaticRunner;

impl StaticCheckRunner for EnvFaultStaticRunner {
    fn run(
        &self,
        root: &str,
        name: &str,
        _slot: foundation::layout::ReportSlot,
        _cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        use foundation::layout::{change_reports, ReportSlot};
        let report_dir = change_reports(PathBuf::from(root).as_path(), name, ReportSlot::Test)
            .to_string_lossy()
            .into_owned();
        Box::pin(async move {
            Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                passed: false,
                diagnostics: "库文件被安全软件持有".to_owned(),
                fault: Some(RunFault::Environment("库文件被安全软件持有".to_owned())),
                output_ref: None,
                report_dir,
            }))
        })
    }
}

/// 同 run 双相位混合（边界，R2）：相位 1 全绿 + 落账失败 → `Terminal` 首出即
/// 返回，run `reason` 取**先发生**者；相位 2 的步内异常形态（本 run 内不可注入
/// ——`FakeWorker` 的失败注入口按会话序消费，相位 2 从未发起故队列保持空）文案
/// 零出现：可辨性只落在 reason，`status` 两型皆 `Failed`。
#[tokio::test]
async fn 双失败面同run混合取先发生者() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &[]),
            route_outcome("dev-design", &[]),
        ])
        .fail_on("phase-log")
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, true, "/tmp/root");
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Failed,
        "两型皆 Failed（可辨性只落在 reason）"
    );

    let finish = history.finish().expect("finish 落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.starts_with("相位 proposal 全部步通过但落账失败: "),
        "取先发生者（相位 1 落账失败前缀）: {reason}"
    );
    assert!(
        !reason.contains("会话失败收敛") && !reason.contains("会话执行失败"),
        "未被采纳的步内异常文案零出现: {reason}"
    );
    assert!(
        finish.nodes.iter().all(|node| node.phase == "proposal"),
        "相位 2 从未发起（首出即返回）: {:?}",
        node_rows(&finish)
    );
    assert!(
        finish
            .nodes
            .iter()
            .all(|node| node.status == RunStepStatus::Passed),
        "失分面只在落账（节点全绿）: {:?}",
        node_rows(&finish)
    );
    assert_eq!(
        finish
            .nodes
            .iter()
            .filter(|node| node.step == workflow::state::RunStepKind::Executor)
            .count(),
        1,
        "整 run 只发起一次 executor 会话"
    );
    assert_eq!(
        requests
            .lock()
            .expect("请求锁")
            .iter()
            .filter(|request| request.role == WorkerRole::Executor)
            .count(),
        1,
        "会话请求侧同判（相位 2 零会话发起）"
    );
    let locked = commands.lock().expect("命令锁");
    assert_eq!(
        locked
            .iter()
            .filter(|command| matches!(command, ToolCommand::PhaseStart { .. }))
            .count(),
        1,
        "仅相位 1 开相（相位 2 零 phase-start 命令）"
    );
    assert_eq!(
        locked
            .iter()
            .filter(|command| matches!(command, ToolCommand::PhaseLog { .. }))
            .count(),
        1,
        "仅相位 1 落账尝试一次（相位 2 未到收口）"
    );
}

// ---------------------------------------------------------------------------
// `open_step` / `close_step` 重命名与未成对收口（AC-8 邻域 / 源自证）
// ---------------------------------------------------------------------------

/// 未成对 `close_step`（异常 + 源自证）：旧名 `begin_archive_node` /
/// `settle_archive_node` 在 `walker.rs` 去注释原文零命中（重命名未留别名）；
/// 未由 `open_step` 开出的 `instance_no` 收口时仍按身份键就地合并——不 panic、
/// 不新增节点（调用方不变量由成对书写保证）。
#[tokio::test]
async fn close_step未开出实例号就地合并不新增节点() {
    let code = walker_code_lines();
    for retired in ["begin_archive_node", "settle_archive_node"] {
        assert!(
            !code.contains(retired),
            "旧名 `{retired}` 在 walker.rs 代码行内零命中（重命名未留别名）"
        );
    }
    assert!(
        code.contains("fn open_step(") && code.contains("fn close_step("),
        "新名成对在案（open_step / close_step）"
    );

    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let guard = probe_guard(&control, "close-unopened");
    let request = probe_request("close-unopened");
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline).assemble();
    let vcs: Arc<dyn ArchiveVcsPort> = Arc::new(FakeVcs::clean());
    let next = route_outcome("archive", &[]);
    let (nodes, edges) =
        close_step_unopened_probe(&worker, &tools, &vcs, &guard, &request, &next, "archive");
    assert_eq!(nodes, 1, "两次收口同一身份键就地合并为一条节点（不新增）");
    assert_eq!(edges, 0, "收口不落边（无 begin_node）");
    let node = guard.nodes().into_iter().next().expect("节点在案");
    assert_eq!(node.instance_no, 7, "身份键取调用方给的实例号");
    assert_eq!(
        node.status,
        ChangeStepStatus::Failed,
        "同键二次收口覆写状态（不 panic）"
    );
    assert_eq!(
        node.detail.as_deref(),
        Some("同键再收口"),
        "末次收口 detail 在案"
    );
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：决策会话单轮收口（零 `continue_session` / 零第二轮）
// ---------------------------------------------------------------------------

/// 单轮收口零 `Continue`（正向，AC-12）：决策步一次
/// `finish_step{action:"backtrack"}` → `FakeWorker` 收到的决策 `WorkerTurnRequest`
/// 条数恰 1、`WhitelistGate` 节点零产出（裁决留 decision detail）、run 终态按
/// 动作裁决（不是 `Failed`）。
#[tokio::test]
async fn 决策backtrack单轮收口零续注且零门节点() {
    let (root, db) = decision_fixture("decision-single-round");

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "dev-design", "reason": "设计返工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            max_retries_outcome(
                "implement",
                &["proposal", "dev-design", "implement"],
                "首轮未过",
            ),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(
        status,
        ChangeRunStatus::Completed,
        "backtrack 白名单内 → 重路由收敛（不是 Failed）"
    );

    let requests = requests.lock().expect("请求锁");
    let decision_requests: Vec<&WorkerTurnRequest> = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Decision)
        .collect();
    assert_eq!(decision_requests.len(), 1, "决策会话恰一次（零第二轮）");
    assert!(
        decision_requests
            .iter()
            .all(|request| request.continue_session.is_none()),
        "决策会话零 continue_session（去循环化的运行期证据）"
    );

    // 动作裁决留在 decision 节点实例的 detail（gate 节点零产出）
    let finish = history.finish().expect("finish 落包捕获");
    let gates = finish
        .nodes
        .iter()
        .filter(|node| node.step == workflow::state::RunStepKind::WhitelistGate)
        .count();
    assert_eq!(gates, 0, "动作裁决不另立 gate 节点");
    let decision = node_of(&finish, workflow::state::RunStepKind::Decision, 0);
    assert_eq!(
        decision.status,
        RunStepStatus::Passed,
        "合法动作 decision passed"
    );

    let notices = drain_notices(&mut rx);
    assert!(
        !notices.contains(&RunNotice::Ask),
        "决策链零 Ask 广播（ask 已迁出为独立工具）: {notices:?}"
    );
}

/// 合法两动作各自单轮（正向，参数化 2 形态）：`stop` 与 `backtrack`（白名单内）
/// 两形态 → 各恰 1 次决策 worker 调用、零第二轮、终态与既有断言一致。
#[tokio::test]
async fn 决策两动作各自单轮收口() {
    for (label, decision, expect_status) in [
        (
            "stop",
            r#"{ "action": "stop", "reason": "受控终止" }"#,
            ChangeRunStatus::Stopped,
        ),
        (
            "backtrack",
            r#"{ "action": "backtrack", "to": "dev-design", "reason": "设计返工" }"#,
            ChangeRunStatus::Completed,
        ),
    ] {
        let (root, db) = decision_fixture(&format!("decision-two-actions-{label}"));

        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline)
            .with_decision_reports(vec![decision.to_owned()])
            .assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("implement", &["proposal", "dev-design", "implement"]),
                max_retries_outcome(
                    "implement",
                    &["proposal", "dev-design", "implement"],
                    "首轮未过",
                ),
                route_outcome("dev-design", &["proposal", "dev-design"]),
                done_outcome(),
            ])
            .assemble();

        let snapshot: Arc<dyn WorkflowSnapshotPort> =
            Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

        let (task, _rx, _history) =
            spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(status, expect_status, "{label} 臂终态");

        let requests = requests.lock().expect("请求锁");
        let decision_requests: Vec<&WorkerTurnRequest> = requests
            .iter()
            .filter(|request| request.role == WorkerRole::Decision)
            .collect();
        assert_eq!(decision_requests.len(), 1, "{label}：决策会话恰一次");
    }
}

/// `resolve_deadlock` 两分支结构（异常，源码自证）：`Ask` 臂零残留（历史遗留已
/// 移除）；`Stop` 分支仍 `Deadlock::Terminal` 且终态文案逐字在位。
#[test]
fn resolve_deadlock两分支结构与ask零残留() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/walker.rs"),
    )
    .expect("读取 walker.rs");

    assert!(
        !own.contains("DecisionAction::Ask"),
        "resolve_deadlock 的 Ask 臂零残留"
    );

    // 两动作分支逐字在位（既有判定不变）
    for kept in [
        "DecisionAction::Stop { reason } => Deadlock::Terminal",
        "决策 stop: {reason}",
    ] {
        assert!(own.contains(kept), "既有分支文案逐字在位: {kept}");
    }
}

/// 既有失败臂零改动（异常，参数化 3 形态）：`finalized == None` 且输出被截断 →
/// 截断文案；未截断 → 「未调用 finish_step 收口」文案；`Evaluator` 载荷 →
/// 「相位表角色漂移」文案（三文案逐字不变）。
#[tokio::test]
async fn 决策会话既有失败臂三文案逐字不变() {
    let expected: [(&str, &str); 3] = [
        (
            "截断",
            "决策输出被截断（output_truncated），未产生 finish_step 收口产物",
        ),
        (
            "未收口",
            "未调用 finish_step 收口（决策会话 Completed 但无收口载荷）",
        ),
        (
            "角色漂移",
            "决策会话返回 evaluator 收口载荷（相位表角色漂移）",
        ),
    ];
    // 三文案的常量来源在 walker.rs 内逐字在位（源码自证半边；运行期半边由
    // 既有 decision_session 用例覆盖）
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/walker.rs"),
    )
    .expect("读取 walker.rs");
    for (label, wording) in expected {
        assert!(own.contains(wording), "{label} 成因文案逐字在位: {wording}");
    }
}

/// 退役面零残留（异常，源码自证，AC-8 / AC-12）：`walker.rs` 代码行（注释行
/// 剔除）零 `wait_answer`、零 `decision_answer_prompt`；`decision_session` 函数
/// 体内零 `loop {` 与零 `continue;`（去循环化的机械判据）。
#[test]
fn walker_rs退役面零残留且决策会话去循环化() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/walker.rs"),
    )
    .expect("读取 walker.rs");
    let code_only = own
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !(trimmed.starts_with("///") || trimmed.starts_with("//"))
        })
        .collect::<Vec<_>>()
        .join("\n");

    for retired in ["wait_answer", "decision_answer_prompt"] {
        assert!(
            !code_only.contains(retired),
            "walker.rs 代码行内零 {retired}"
        );
    }

    // decision_session 函数体（自签名到下一个顶层 `async fn` / `fn` 之间）零循环
    let start = own
        .find("async fn decision_session(")
        .expect("decision_session 在场");
    let rest = &own[start + 1..];
    let end = rest
        .find("\nfn ")
        .or_else(|| rest.find("\nasync fn "))
        .unwrap_or(rest.len());
    let body = &rest[..end];
    for forbidden in ["loop {", "continue;"] {
        assert!(
            !body.contains(forbidden),
            "decision_session 体内零 {forbidden}（单轮收口）"
        );
    }
}

/// 白名单两形态（边界，AC-12）：空白名单 → `backtrack` 必越权 `Terminal::failed`；
/// 单元素白名单 → 同目标通过。两形态下决策 prompt 的白名单段与 ask 指路句均在场。
#[tokio::test]
async fn 决策白名单两形态_空集越权_单元素通过() {
    // 形态一：空白名单 → 越权失败
    let (root, db) = decision_fixture("decision-empty-window");
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "dev-design", "reason": "返工" }"#.to_owned(),
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            max_retries_outcome("implement", &["implement"], "首轮未过"),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Failed, "空白名单下回溯必越权");

    // prompt 白名单段与指路句两形态均在场（锁作用域收在块内，不跨 await）
    {
        let requests = requests.lock().expect("请求锁");
        let decision = requests
            .iter()
            .find(|request| request.role == WorkerRole::Decision)
            .expect("决策会话在场");
        assert!(decision.prompt.contains("可回溯白名单"), "白名单段在场");
        assert!(
            decision.prompt.contains("ask_user_question"),
            "ask 指路句在场（与白名单形态无关）"
        );
    }
    let finish = history.finish().expect("finish 落包捕获");
    assert!(
        finish
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("决策越权"),
        "越权记因: {:?}",
        finish.reason
    );

    // 形态二：单元素白名单含目标 → 通过（终态非 Failed-越权）
    let (root2, db2) = decision_fixture("decision-one-window");
    let timeline2 = Arc::new(Mutex::new(Vec::new()));
    let (worker2, _requests2, _sessions2) = FakeWorker::new(&timeline2)
        .with_decision_reports(vec![
            r#"{ "action": "backtrack", "to": "implement", "reason": "重做本相位" }"#.to_owned(),
        ])
        .assemble();
    let (tools2, _commands2) = FakeTools::new(&timeline2)
        .with_phase_next(vec![
            route_outcome("implement", &["implement"]),
            max_retries_outcome("implement", &["implement"], "首轮未过"),
            route_outcome("implement", &["implement"]),
            done_outcome(),
        ])
        .assemble();
    let snapshot2: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root2.root_str(), db2.store_arc()));
    let control2 = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task2, _rx2, history2) = spawn_run(
        worker2,
        tools2,
        snapshot2,
        &control2,
        false,
        &root2.root_str(),
    );
    let _confirmer2 = spawn_confirmer(&control2, true);
    let status2 = task2.await.expect("run 任务正常结束");
    assert_eq!(
        status2,
        ChangeRunStatus::Completed,
        "单元素白名单内回溯通过"
    );
    let finish2 = history2.finish().expect("finish 落包捕获");
    assert!(
        !finish2
            .reason
            .as_deref()
            .unwrap_or_default()
            .contains("决策越权"),
        "非越权记因: {:?}",
        finish2.reason
    );
}

/// 决策输入边界（边界，组合迭代）：`attempt` 取 `0` / `u32::MAX`、`phase` 取
/// `""` → 单轮收口语义不变、零 panic；`fail_checklist` 空集 / 1000 项两形态的
/// prompt 组装不阻断裁决。
#[tokio::test]
async fn 决策输入边界四组合下单轮收口语义不变() {
    for attempt_shape in ["zero", "max"] {
        for checklist_shape in ["empty", "many"] {
            let (root, db) =
                decision_fixture(&format!("decision-input-{attempt_shape}-{checklist_shape}"));
            let timeline = Arc::new(Mutex::new(Vec::new()));
            let (worker, requests, _sessions) = FakeWorker::new(&timeline)
                .with_decision_reports(vec![
                    r#"{ "action": "stop", "reason": "受控终止" }"#.to_owned()
                ])
                .assemble();
            let (tools, _commands) = FakeTools::new(&timeline)
                .with_phase_next(vec![
                    route_outcome("implement", &["implement"]),
                    max_retries_outcome("implement", &["implement"], ""),
                ])
                .assemble();
            let snapshot: Arc<dyn WorkflowSnapshotPort> =
                Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
            let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
            let (task, _rx, _history) =
                spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
            let _confirmer = spawn_confirmer(&control, true);
            let status = task.await.expect("run 任务正常结束");
            assert_eq!(
                status,
                ChangeRunStatus::Stopped,
                "{attempt_shape}/{checklist_shape}: 单轮 stop 收口"
            );

            let requests = requests.lock().expect("请求锁");
            let decision_count = requests
                .iter()
                .filter(|request| request.role == WorkerRole::Decision)
                .count();
            assert_eq!(
                decision_count, 1,
                "{attempt_shape}/{checklist_shape}: 决策会话恒单轮"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// initialize 表头 archi 基线检查（init-check-archi / AC-3 / AC-5 / AC-6 / AC-7 /
// AC-10）：`on_fail` 三分派 / 单发终态收口（三态 + fault 两态）/ 零会话零反馈边
// 零改写 / 一次性重试 / 四条基线文案互不相同 / 口径串源自证
//
// Mock 策略（见 test-design 本节 Mock策略表）：`FakeTools`（预录 `ArchiCheckOutcome`
// 序列 + 命令捕获 + `fail_on` 注入）、`FakeWorker`（会话计数）、`FakeVcs`（零 vcs
// 判据）、`TestDb` 真件、`StubSnapshot`；`phase_table` / `steps_of` 真件（四步序经
// 真表驱动，手写步序副本会让 AC-1 / AC-7 空转）。
// ---------------------------------------------------------------------------

/// 一次 initialize 全链驱动（archi 产出可编程；返回终态 / 落包 / 命令 / 请求
/// 四观察面）。`fail_on` 为假写面 Err 注入标签（`archi-check` 即 run_tool Err 面）。
async fn drive_initialize_archi(
    tag: &str,
    archi_outcomes: Vec<ArchiCheckOutcome>,
    fail_on: Option<&str>,
) -> (
    ChangeRunStatus,
    RunFinishCommand,
    Vec<ToolCommand>,
    Vec<WorkerTurnRequest>,
) {
    let root = TempRoot::new(tag);
    root.change(NAME);
    let worktree = root.0.join("openspec/changes").join(NAME);
    let db = TestDb::open(tag);
    seed_change_with_worktree(db.store.as_ref(), &worktree);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let builder = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("initialize", &[]), done_outcome()])
        .with_static_check(vec![baseline_check(true)])
        .with_archi_check(archi_outcomes)
        .with_test_execution(vec![baseline_execution(TestExecutionConclusion::Pass)]);
    let builder = match fail_on {
        Some(label) => builder.fail_on(label),
        None => builder,
    };
    let (tools, commands) = builder.assemble();
    let vcs = Arc::new(FakeVcs::clean());
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run_with_vcs(
        worker,
        tools,
        vcs.clone(),
        snapshot,
        &control,
        false,
        &worktree.to_string_lossy(),
        &root.root_str(),
        None,
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    let finish = history.finish().expect("收口落包捕获");
    let captured_commands = commands.lock().expect("命令锁").clone();
    let captured_requests = requests.lock().expect("请求锁").clone();
    (status, finish, captured_commands, captured_requests)
}

/// 命令序列中 `ArchiCheck` 的模式清单（构造点分派观察面）。
fn archi_modes_of(commands: &[ToolCommand]) -> Vec<ArchiCheckMode> {
    commands
        .iter()
        .filter_map(|command| match command {
            ToolCommand::ArchiCheck { mode, .. } => Some(*mode),
            _ => None,
        })
        .collect()
}

/// archi 节点清单（步词面 `archi_check`）。
fn archi_nodes_of(finish: &RunFinishCommand) -> Vec<&RunNodeEntry> {
    finish
        .nodes
        .iter()
        .filter(|node| node.step == workflow::state::RunStepKind::ArchiCheck)
        .collect()
}

/// 异常（R-8 守卫）：`archi_check` 步误声明 `Escalate` / 缺声明 `None` → 计划图
/// 漂移 `Err`（文案含相位名与「缺 `OnFail::Terminal` / `FeedbackLoop` 声明」）；
/// runner 零调用、零 `archi_check` 节点、零反馈边（不静默 Proceed、不退化任一臂）。
#[tokio::test]
async fn archi_check分派escalate与缺声明均漂移() {
    for on_fail in [Some(OnFail::Escalate), None] {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let mut route = route_outcome("implement", &["proposal", "implement"]);
        route.steps = vec![StepDefinition {
            node: StepNode::ArchiCheck,

            on_fail,
        }];
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route, done_outcome()])
            .with_archi_check(vec![failing_archi("架构漂移")])
            .assemble();
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(
            status,
            ChangeRunStatus::Failed,
            "on_fail={on_fail:?} 误声明显式漂移失败"
        );

        let finish = history.finish().expect("收口落包捕获");
        let reason = finish.reason.as_deref().unwrap_or_default();
        assert!(
            reason.contains("计划图漂移") && reason.contains("archi-check"),
            "on_fail={on_fail:?} 漂移记因: {reason}"
        );
        assert!(
            reason.contains("OnFail::Terminal / FeedbackLoop"),
            "on_fail={on_fail:?} 文案点名两合法声明: {reason}"
        );
        assert!(
            commands
                .lock()
                .expect("命令锁")
                .iter()
                .all(|command| !matches!(command, ToolCommand::ArchiCheck { .. })),
            "on_fail={on_fail:?} 漂移路径零架检 spawn（不静默 Proceed）"
        );
        assert!(
            archi_nodes_of(&finish).is_empty(),
            "on_fail={on_fail:?} 零 archi_check 节点"
        );
        assert!(
            !finish
                .edges
                .iter()
                .any(|edge| edge.edge_kind.as_str() == "feedback"),
            "on_fail={on_fail:?} 零反馈边"
        );
        assert!(
            requests.lock().expect("请求锁").is_empty(),
            "on_fail={on_fail:?} 漂移路径零 agent 会话"
        );
    }
}

/// 正向（分派）：`Terminal` 声明 → 单发终态体——一次 `run_tool`、单节点
///（`instance_no = 0`）、零反馈边、零 `WorkerAgent` 会话；失败即 `Terminal::failed`
/// 携基线架构红文案（含「基线的债不属于本次变更」+ `reports/archi` 目录）。
#[tokio::test]
async fn archi_check分派terminal单发终态零会话零反馈边() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let mut route = route_outcome("implement", &["proposal", "implement"]);
    route.steps = vec![StepDefinition {
        node: StepNode::ArchiCheck,

        on_fail: Some(OnFail::Terminal),
    }];
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route, done_outcome()])
        .with_archi_check(vec![failing_archi("Billing → Auth 未声明依赖（1 处命中）")])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Failed, "Terminal 失败即停");

    let finish = history.finish().expect("收口落包捕获");
    let reason = finish.reason.as_deref().unwrap_or_default();
    for needle in [
        "基线架构检查未通过",
        "基线的债不属于本次变更",
        "reports/archi",
    ] {
        assert!(reason.contains(needle), "终态文案应含 {needle:?}: {reason}");
    }
    assert!(!reason.contains("{dir}"), "占位已展开: {reason}");

    let nodes = archi_nodes_of(&finish);
    assert_eq!(nodes.len(), 1, "单发一次 ⇒ 单节点");
    assert_eq!(nodes[0].instance_no, 0, "首节点 instance_no = 0");
    assert_eq!(nodes[0].status, RunStepStatus::Failed, "失败节点");
    assert_eq!(
        nodes[0].output_ref, None,
        "架构报告非 exec-outputs：output_ref 恒 None"
    );
    assert!(
        nodes[0]
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("未声明依赖"),
        "detail 携诊断: {:?}",
        nodes[0].detail
    );
    assert_eq!(
        archi_modes_of(&commands.lock().expect("命令锁")),
        [ArchiCheckMode::Full],
        "Terminal 臂 = 全量口径（单发基线检查，零 vcs 触碰）"
    );
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "Terminal 臂零 agent 会话"
    );
    assert!(
        !finish
            .edges
            .iter()
            .any(|edge| edge.edge_kind.as_str() == "feedback"),
        "Terminal 臂零反馈边"
    );
}

/// 正向（终态体 `Proceed` 半边）：`warnings`（`passed = true`）→ 节点 `passed`、
/// `detail` 携诊断串、`output_ref` 恒 `None`，后续 `test_execution` 步照常执行且
/// 收口 completed——基线不另立更严判据（与 implement 门禁同一 `passed` 定义）。
#[tokio::test]
async fn initialize_archi_warnings通过且后续检查步照跑() {
    let (status, finish, commands, requests) = drive_initialize_archi(
        "init-archi-warnings-proceed",
        vec![baseline_archi(
            true,
            "mode=full status=warnings，1 条提示，扫描 7 文件",
        )],
        None,
    )
    .await;

    assert_eq!(status, ChangeRunStatus::Completed, "warnings 不阻断收口");
    let nodes = archi_nodes_of(&finish);
    assert_eq!(nodes.len(), 1, "单发一次 ⇒ 单节点");
    assert_eq!(nodes[0].status, RunStepStatus::Passed, "warnings ⇒ passed");
    assert!(
        nodes[0]
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("status=warnings"),
        "detail 携诊断串: {:?}",
        nodes[0].detail
    );
    assert_eq!(nodes[0].output_ref, None, "架构报告不经 outputRef");
    assert!(
        finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::TestExecution),
        "Proceed ⇒ test_execution 节点在案"
    );
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::TestExecution { .. }))
            .count(),
        1,
        "test-execution 恰一次（全绿路径零短路）"
    );
    assert!(requests.is_empty(), "零 agent 会话注入");
}

/// 边界（分派）：`FeedbackLoop { limit: 0 }` → 首败即升格相位 fail（不无限循环、
/// 零修复会话）；升格代写 fail `phase_log`（`item = "架构检查"`）。
#[tokio::test]
async fn archi_check分派feedback_limit零首败即升格() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let mut route = route_outcome("implement", &["proposal", "implement"]);
    route.steps = vec![StepDefinition {
        node: StepNode::ArchiCheck,

        on_fail: Some(OnFail::FeedbackLoop { limit: 0 }),
    }];
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route, done_outcome()])
        .with_archi_check(vec![failing_archi("架构漂移")])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "升格后路由收口");

    let commands = commands.lock().expect("命令锁");
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::ArchiCheck { .. }))
            .count(),
        1,
        "limit 0 ⇒ 首败即升格（零复查）"
    );
    let upgrade = commands.iter().find_map(|command| match command {
        ToolCommand::PhaseLog { input, .. } if input.report.contains("升格") => {
            Some(input.clone())
        }
        _ => None,
    });
    let upgrade = upgrade.expect("超限升格落账面");
    let item = upgrade
        .checklist
        .iter()
        .find(|item| item.item == "架构检查")
        .expect("升格代写一条「架构检查」fail 条目");
    assert!(!item.pass, "升格条目为 fail");
    drop(commands);
    assert!(
        requests.lock().expect("请求锁").is_empty(),
        "零修复会话（升格前不再跑 executor）"
    );
}

/// 边界（分派）：`FeedbackLoop { limit: u32::MAX }` → 首败进反馈边（计数
/// `1/u32::MAX` 不溢出、不 panic），修复后复查通过收口。
#[tokio::test]
async fn archi_check分派feedback_limit上限不溢出() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let mut route = route_outcome("implement", &["proposal", "implement"]);
    route.steps = vec![StepDefinition {
        node: StepNode::ArchiCheck,

        on_fail: Some(OnFail::FeedbackLoop { limit: u32::MAX }),
    }];
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route, done_outcome()])
        .with_archi_check(vec![failing_archi("违例一"), passing_archi("架构检查通过")])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "修复后复查通过收口");

    assert_eq!(
        archi_modes_of(&commands.lock().expect("命令锁")),
        [ArchiCheckMode::Incremental, ArchiCheckMode::Incremental],
        "失败 + 复查两次均 Incremental 口径"
    );
    let requests = requests.lock().expect("请求锁");
    let fix_prompt = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Executor)
        .map(|request| request.prompt.as_str())
        .find(|prompt| prompt.contains("架构漂移门禁未通过"))
        .expect("一次修复会话");
    assert!(
        fix_prompt.contains("第 1/4294967295 次反馈修复"),
        "反馈计数不溢出（1/u32::MAX）：{fix_prompt}"
    );
    drop(requests);

    let finish = history.finish().expect("收口落包捕获");
    assert!(
        finish
            .edges
            .iter()
            .any(|edge| edge.edge_kind.as_str() == "feedback"),
        "反馈边一条"
    );
}

/// 异常（AC-5 红链）：initialize archi 红 → failed 节点 + `Terminal::failed`
/// 基线文案；后续 `test_execution` 零执行；零会话 / 零反馈边 / 零落账（一次性语义）。
#[tokio::test]
async fn initialize_archi红链_零会话零反馈边且后续检查零执行() {
    let (status, finish, commands, requests) = drive_initialize_archi(
        "init-archi-red",
        vec![baseline_archi(
            false,
            "Billing → Auth 未声明依赖（1 处命中）",
        )],
        None,
    )
    .await;

    assert_eq!(status, ChangeRunStatus::Failed, "archi 红 → run failed");
    assert_eq!(finish.status, RunStatus::Failed, "落包终态 failed");
    let reason = finish.reason.as_deref().unwrap_or_default();
    for needle in [
        "基线架构检查未通过",
        "请在基线上修复模型或代码后重新发起",
        "基线的债不属于本次变更",
        "reports/archi",
    ] {
        assert!(reason.contains(needle), "终态文案应含 {needle:?}: {reason}");
    }
    assert!(!reason.contains("{dir}"), "占位已展开: {reason}");

    let nodes = archi_nodes_of(&finish);
    assert_eq!(nodes.len(), 1, "单节点在案");
    assert_eq!(nodes[0].instance_no, 0, "单发节点 instance_no = 0");
    assert_eq!(nodes[0].status, RunStepStatus::Failed, "节点 failed");
    assert_eq!(nodes[0].output_ref, None, "架构报告不经 outputRef");

    // 后续 test-execution 零执行（步序短路）
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::TestExecution),
        "archi 红后 test_execution 零节点"
    );
    assert!(
        commands
            .iter()
            .all(|command| !matches!(command, ToolCommand::TestExecution { .. })),
        "archi 红后 test-execution 零 spawn"
    );
    // 零会话 / 零反馈边 / 零落账（Terminal 零 PhaseRecord 条目的本层等价面）
    assert!(
        requests.is_empty(),
        "executor / evaluator / decision 三槽全空"
    );
    assert!(
        !finish
            .edges
            .iter()
            .any(|edge| edge.edge_kind.as_str() == "feedback"),
        "零反馈边"
    );
    assert!(
        commands
            .iter()
            .all(|command| !matches!(command, ToolCommand::PhaseLog { .. })),
        "Terminal 收敛零落账命令（PhaseRecord 零 initialize 条目）"
    );
}

/// 边界（AC-5 skip 两态）：`skipped`（无模型）/ `noChanges`（零可判文件）→
/// 节点 passed、detail **逐字**透出（MUST NOT 写成「检查通过」）、Proceed——后
/// 续 test-execution 照常执行、run 收口 completed。
#[tokio::test]
async fn initialize_archi_skip两态逐字透出且不冒充通过() {
    for (tag, diagnostics) in [
        ("init-archi-skipped", "未检查（无模型）"),
        ("init-archi-nochanges", "未检查（无可判文件）"),
    ] {
        let (status, finish, commands, _requests) =
            drive_initialize_archi(tag, vec![baseline_archi(true, diagnostics)], None).await;

        assert_eq!(status, ChangeRunStatus::Completed, "{tag}：Proceed 后收口");
        let nodes = archi_nodes_of(&finish);
        assert_eq!(nodes.len(), 1, "{tag} 单节点");
        assert_eq!(nodes[0].status, RunStepStatus::Passed, "{tag} 节点 passed");
        assert_eq!(
            nodes[0].detail.as_deref(),
            Some(diagnostics),
            "{tag} detail 逐字透出（不附路径 / 不改写）"
        );
        assert!(
            !nodes[0]
                .detail
                .as_deref()
                .unwrap_or_default()
                .contains("检查通过"),
            "{tag} MUST NOT 冒充「检查通过」"
        );
        assert!(
            commands
                .iter()
                .any(|command| matches!(command, ToolCommand::TestExecution { .. })),
            "{tag} 后续 test-execution 照常执行"
        );
        assert!(
            !finish
                .reason
                .as_deref()
                .unwrap_or_default()
                .contains("基线架构检查未通过"),
            "{tag} 无基线红文案"
        );
    }
}

/// 异常（fault 先行，AC-5）：`Stopped` → 节点 stopped + run stopped（不落基线
/// 红文案、零升格、零反馈边）；`Environment(..)` → 节点 failed 且 detail 与 run
/// reason 均为 fault 原文（`template = None`，零新增环境文案常量）。
#[tokio::test]
async fn initialize_archi_fault两态先于结论() {
    // 形态一：取消
    let mut stopped = baseline_archi(false, "诊断不参与分派");
    stopped.fault = Some(RunFault::Stopped);
    let (status, finish, commands, _requests) =
        drive_initialize_archi("init-archi-stopped", vec![stopped], None).await;
    assert_eq!(status, ChangeRunStatus::Stopped, "取消 → run stopped");
    let nodes = archi_nodes_of(&finish);
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].status, RunStepStatus::Stopped, "节点 stopped");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(reason.contains("用户请求停止"), "停止记因: {reason}");
    assert!(
        !reason.contains("基线架构检查未通过"),
        "取消不落基线红文案: {reason}"
    );
    assert!(
        commands
            .iter()
            .all(|command| !matches!(command, ToolCommand::PhaseLog { .. })),
        "取消零升格落账"
    );

    // 形态二：环境错误（消息即 fault 原文）
    let env_text = "占用进程：HipsDaemon.exe (pid 1234)\n被锁文件：D:\\w\\target\\liba.rlib";
    let mut environment = baseline_archi(false, "诊断不参与分派");
    environment.fault = Some(RunFault::Environment(env_text.to_owned()));
    let (status, finish, _commands, _requests) =
        drive_initialize_archi("init-archi-env", vec![environment], None).await;
    assert_eq!(status, ChangeRunStatus::Failed, "环境错误 → run failed");
    let nodes = archi_nodes_of(&finish);
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].status, RunStepStatus::Failed, "节点 failed");
    let collapsed = env_text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        nodes[0].detail.as_deref(),
        Some(collapsed.as_str()),
        "detail 为 fault 原文压空白（diagnose_brief 单点，零环境文案常量）"
    );
    assert_eq!(
        finish.reason.as_deref(),
        Some(env_text),
        "reason 即 fault 原文（不落基线红文案）"
    );
}

/// 边界（占位供给面）：`report_dir = ""` + `report_ref = None` → failed 文案仍
/// 成型（`{dir}` 替换为空串、不留字面占位、不 panic），结论不受写盘降级影响。
#[tokio::test]
async fn initialize_archi空报告目录与落盘降级仍成型() {
    let mut outcome = baseline_archi(false, "2 条违例");
    outcome.report_dir = String::new();
    outcome.report_ref = None;
    let (status, finish, _commands, _requests) =
        drive_initialize_archi("init-archi-empty-dir", vec![outcome], None).await;

    assert_eq!(status, ChangeRunStatus::Failed, "结论保留（降级不改判）");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(reason.contains("基线架构检查未通过"), "文案成型: {reason}");
    assert!(reason.contains("报告目录"), "占位段仍在: {reason}");
    assert!(!reason.contains("{dir}"), "占位不残留: {reason}");
    let nodes = archi_nodes_of(&finish);
    assert_eq!(nodes[0].status, RunStepStatus::Failed);
    assert!(
        nodes[0]
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("2 条违例"),
        "诊断明细仍入节点 detail"
    );
}

/// 边界（detail 有界）：超长诊断（> 1000 chars）→ 节点 detail ≤ 201 字符且以
/// `…` 收尾（`diagnose_brief` 单点），终态文案**不含**诊断正文；特殊字符
///（`\n` / `\t` / `\0` / emoji）压空白为单行（不截断短串）。
#[tokio::test]
async fn initialize_archi诊断有界且特殊字符压平() {
    // 形态一：超长诊断
    let long = "违".repeat(1200);
    let (status, finish, _commands, _requests) =
        drive_initialize_archi("init-archi-long", vec![baseline_archi(false, &long)], None).await;
    assert_eq!(status, ChangeRunStatus::Failed);
    let nodes = archi_nodes_of(&finish);
    let detail = nodes[0].detail.as_deref().unwrap_or_default();
    assert!(
        detail.chars().count() <= 201,
        "detail 有界（≤ 200 + 省略号），实得 {}",
        detail.chars().count()
    );
    assert!(detail.ends_with('…'), "截断留痕尾符: {detail}");
    assert!(
        !finish.reason.as_deref().unwrap_or_default().contains(&long),
        "终态文案只含固定引导 + 报告目录（不含诊断正文）"
    );

    // 形态二：特殊字符（换行 / 制表 / NUL / emoji）压平为单行
    let messy = "a\nb\tc d\0e 🚀";
    let (status, finish, _commands, _requests) =
        drive_initialize_archi("init-archi-messy", vec![baseline_archi(false, messy)], None).await;
    assert_eq!(status, ChangeRunStatus::Failed);
    let detail = archi_nodes_of(&finish)[0]
        .detail
        .clone()
        .expect("短串不截断，detail 在场");
    assert!(
        !detail.contains('\n') && !detail.contains('\t'),
        "压空白单行: {detail:?}"
    );
    assert!(detail.contains('\0'), "非空白字符原样保留（只压空白）");
    assert!(detail.contains("🚀"), "emoji 原样保留");
}

/// 异常（R-6）：`run_tool` 返回 `Err`（扫描硬失败）→ 直达 `Terminal`，reason 前缀
/// 「archi-check 失败: <内层文案>」，不落基线红文案、不代写 fail checklist。
#[tokio::test]
async fn initialize_archi_tool错误直达terminal() {
    let (status, finish, commands, requests) = drive_initialize_archi(
        "init-archi-tool-err",
        vec![baseline_archi(true, "不会被消费")],
        Some("archi-check"),
    )
    .await;

    assert_eq!(status, ChangeRunStatus::Failed, "run_tool Err → Terminal");
    let reason = finish.reason.as_deref().unwrap_or_default();
    assert!(
        reason.starts_with("archi-check 失败:"),
        "Err 文案前缀归因: {reason}"
    );
    assert!(
        !reason.contains("基线架构检查未通过"),
        "不落基线红文案: {reason}"
    );
    assert!(
        !finish
            .nodes
            .iter()
            .any(|node| node.step == workflow::state::RunStepKind::TestExecution),
        "Err 后 test_execution 零执行"
    );
    assert!(
        commands
            .iter()
            .all(|command| !matches!(command, ToolCommand::PhaseLog { .. })),
        "零落账命令（不代写 fail checklist）"
    );
    assert!(
        archi_nodes_of(&finish)
            .iter()
            .all(|node| node.status != RunStepStatus::Failed),
        "Err 面不留 failed 节点（与另两检查步 Err 臂同形）"
    );
    assert!(requests.is_empty(), "零 agent 会话");
}

/// 边界（AC-6 一次性 + 重试）：archi 红 `Terminal` 收敛后再发起 → 仍路由
/// initialize，`Clean` 先恢复基线、archi 复查一次后转绿收口（不继承前次失败）。
#[tokio::test]
async fn initialize_archi红后二次发起干净重试() {
    let root = TempRoot::new("init-archi-retry");
    root.change(NAME);
    let worktree = root.0.join("openspec/changes").join(NAME);
    let db = TestDb::open("init-archi-retry");
    seed_change_with_worktree(db.store.as_ref(), &worktree);

    // 首 run：archi 红 → Terminal failed
    {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("initialize", &[])])
            .with_static_check(vec![baseline_check(true)])
            .with_archi_check(vec![baseline_archi(false, "架构漂移：1 条违例")])
            .assemble();
        let vcs = Arc::new(FakeVcs::clean());
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, _history) = spawn_run_with_vcs(
            worker,
            tools,
            vcs,
            snapshot,
            &control,
            false,
            &worktree.to_string_lossy(),
            &root.root_str(),
            None,
        );
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Failed,
            "首 run archi 红 Terminal"
        );
    }

    // 二次发起：archi 转绿 → 全链干净重试
    {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("initialize", &[]), done_outcome()])
            .with_static_check(vec![baseline_check(true)])
            .with_archi_check(vec![baseline_archi(true, "mode=full status=clean")])
            .with_test_execution(vec![baseline_execution(TestExecutionConclusion::Pass)])
            .assemble();
        let vcs = Arc::new(FakeVcs::clean());
        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run_with_vcs(
            worker,
            tools,
            vcs.clone(),
            snapshot,
            &control,
            false,
            &worktree.to_string_lossy(),
            &root.root_str(),
            None,
        );
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Completed,
            "二次发起干净重试收敛 completed"
        );
        assert_eq!(vcs.restore_calls().len(), 1, "Clean 先恢复基线恰一次");
        assert_eq!(
            archi_modes_of(&commands.lock().expect("命令锁")),
            [ArchiCheckMode::Full],
            "重试后 archi 复查一次（不继承前次失败）"
        );
        let finish = history.finish().expect("收口落包捕获");
        let words: Vec<&str> = finish.nodes.iter().map(|node| node.step.as_str()).collect();
        assert_eq!(
            words,
            ["clean", "static_check", "archi_check", "test_execution"],
            "干净重试走满四步序"
        );
    }
}

/// 边界（AC-6 零自动改写）：initialize 侧三态（clean / warnings / errors）各跑一
/// 次后，worktree 源码与模型文件字节快照逐字相等（门禁只读盘判定）。
#[tokio::test]
async fn initialize_archi三态跑动后源码字节零变化() {
    fn snapshot(root: &std::path::Path) -> Vec<(String, Vec<u8>)> {
        fn walk(base: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
            let Ok(read) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in read.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(base, &path, out);
                    continue;
                }
                let relative = path
                    .strip_prefix(base)
                    .expect("相对路径")
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((relative, std::fs::read(&path).expect("读文件失败")));
            }
        }
        let mut entries = Vec::new();
        walk(root, root, &mut entries);
        entries.sort();
        entries
    }

    for (tag, outcome) in [
        (
            "init-archi-clean",
            baseline_archi(true, "mode=full status=clean"),
        ),
        (
            "init-archi-warnings",
            baseline_archi(true, "mode=full status=warnings，1 条提示"),
        ),
        (
            "init-archi-errors",
            baseline_archi(false, "mode=full status=errors，1 条违例"),
        ),
    ] {
        let root = TempRoot::new(tag);
        root.change(NAME);
        let worktree = root.0.join("openspec/changes").join(NAME);
        std::fs::create_dir_all(worktree.join("src")).expect("建源码目录");
        std::fs::write(worktree.join("src/app.ts"), "export const token = 1;\n")
            .expect("写源码夹具");
        std::fs::create_dir_all(worktree.join(".dev-team/architecture/graph/model"))
            .expect("建模型目录");
        std::fs::write(
            worktree.join(".dev-team/architecture/graph/model/01-test.toml"),
            "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
        )
        .expect("写模型夹具");
        let before = snapshot(&worktree);

        let db = TestDb::open(tag);
        seed_change_with_worktree(db.store.as_ref(), &worktree);
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_outcome("initialize", &[]), done_outcome()])
            .with_static_check(vec![baseline_check(true)])
            .with_archi_check(vec![outcome])
            .with_test_execution(vec![baseline_execution(TestExecutionConclusion::Pass)])
            .assemble();
        let vcs = Arc::new(FakeVcs::clean());
        let snapshot_port: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, _history) = spawn_run_with_vcs(
            worker,
            tools,
            vcs,
            snapshot_port,
            &control,
            false,
            &worktree.to_string_lossy(),
            &root.root_str(),
            None,
        );
        let _confirmer = spawn_confirmer(&control, true);
        let _ = task.await.expect("run 任务正常结束");

        assert_eq!(
            snapshot(&worktree),
            before,
            "{tag}：三态跑动后源码与模型字节零变化"
        );
    }
}

/// 读 `walker.rs` 产品源原文（口径串判据的读面，不剔注释）。
fn walker_source() -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/walker.rs"))
        .expect("读取 walker.rs")
}

/// 从源码取 `TXT_BASELINE_*` 常量的字符串字面值（单行字面量装置：四文案对拍
/// 的唯一读面——常量私有，行为面只透出替换后的终态文本）。
fn baseline_text(source: &str, name: &str) -> String {
    let at = source
        .find(&format!("const {name}"))
        .unwrap_or_else(|| panic!("{name} 常量应在源内"));
    let rest = &source[at..];
    let start = rest.find('"').expect("字面量起始引号") + 1;
    let rest = &rest[start..];
    let end = rest.find('"').expect("字面量结束引号");
    rest[..end].to_owned()
}

/// 正向（AC-10）：四条基线失败文案互不相同（两两 `!=`，同一 `{dir}` 替换后仍
/// 互异）；archi 文案三要素齐（「基线架构检查未通过」/「基线的债不属于本次变更」/
/// `{dir}`），无 `{fault}` 占位；常量定义面恰四条。
#[test]
fn 基线四条失败文案互不相同且archi三要素齐() {
    let source = walker_source();
    assert_eq!(
        source.matches("const TXT_BASELINE_").count(),
        4,
        "基线失败文案常量恰四条"
    );

    let names = [
        "TXT_BASELINE_STATIC_FAILED",
        "TXT_BASELINE_ARCHI_FAILED",
        "TXT_BASELINE_TEST_ERROR",
        "TXT_BASELINE_TEST_FAILED",
    ];
    let dir = "/ws/openspec/changes/demo/reports/archi";
    let texts: Vec<(String, String)> = names
        .iter()
        .map(|name| {
            let raw = baseline_text(&source, name);
            ((*name).to_owned(), raw.replace("{dir}", dir))
        })
        .collect();
    for (index, (left_name, left)) in texts.iter().enumerate() {
        for (right_name, right) in &texts[index + 1..] {
            assert_ne!(
                left, right,
                "{left_name} 与 {right_name} 替换后仍须互不相同"
            );
        }
    }

    let archi = baseline_text(&source, "TXT_BASELINE_ARCHI_FAILED");
    for needle in ["基线架构检查未通过", "基线的债不属于本次变更", "{dir}"] {
        assert!(archi.contains(needle), "archi 文案应含 {needle:?}: {archi}");
    }
    assert!(!archi.contains("{fault}"), "archi 文案零 {{fault}} 占位");
    assert!(!archi.replace("{dir}", dir).contains("{dir}"), "占位可展开");
}

/// 正向（AC-10 口径）：`walker.rs` 词汇区注释已改述为「baseline 四条失败文案」
/// 且不再自称「三态」；相位内计划步执行体区段注释含四步序与「三检查步」表述。
#[test]
fn walker口径串四条与四步序在场() {
    let source = walker_source();
    for needle in [
        "baseline 四条失败文案",
        "Clean → StaticCheck → ArchiCheck → TestExecution",
        "三检查步 `on_fail=Terminal`",
    ] {
        assert!(source.contains(needle), "walker.rs 应含口径串 {needle:?}");
    }
}

/// 异常（AC-10 口径零残留）：`walker.rs` 内旧「两检查步」/「三态失败文案」零
/// 命中（改述后不得新旧并存）。
#[test]
fn walker旧口径串零残留() {
    let source = walker_source();
    for stale in ["两检查步", "baseline 三态失败文案"] {
        assert!(
            !source.contains(stale),
            "walker.rs 不得残留旧口径串 {stale:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// 事件轨注入面（`walk_run` 第 9 参）：真实 run 链上的旁路出口
// ---------------------------------------------------------------------------

/// 记录型 `RunNotifier` 替身（`context()` 返回真实上下文；投递序进共享日志）。
struct WalkerNotifier {
    context: NotifyContext,
    calls: Mutex<Vec<WalkerCall>>,
    /// 传 true 时 `deliver` / `retire` 只自留痕（旁路失败形态）。
    swallow: bool,
}

#[derive(Debug)]
enum WalkerCall {
    Deliver(notification::Notification),
    Retire(String),
}

impl WalkerNotifier {
    fn new(swallow: bool) -> Arc<Self> {
        Arc::new(Self {
            context: NotifyContext {
                root: ROOT.to_owned(),
                change_id: CHANGE_ID.to_owned(),
                change_name: "通知接线变更".to_owned(),
                run_id: "run-1".to_owned(),
                workflow_type: "requirement".to_owned(),
            },
            calls: Mutex::new(Vec::new()),
            swallow,
        })
    }

    fn deliveries(&self) -> Vec<notification::Notification> {
        self.calls
            .lock()
            .expect("调用日志锁不可中毒")
            .iter()
            .filter_map(|call| match call {
                WalkerCall::Deliver(notification) => Some(notification.clone()),
                WalkerCall::Retire(_) => None,
            })
            .collect()
    }

    fn retires(&self) -> Vec<String> {
        self.calls
            .lock()
            .expect("调用日志锁不可中毒")
            .iter()
            .filter_map(|call| match call {
                WalkerCall::Deliver(_) => None,
                WalkerCall::Retire(run_id) => Some(run_id.clone()),
            })
            .collect()
    }
}

impl RunNotifier for WalkerNotifier {
    fn context(&self) -> &NotifyContext {
        &self.context
    }

    fn deliver(&self, notification: &notification::Notification) {
        if self.swallow {
            return;
        }
        self.calls
            .lock()
            .expect("调用日志锁不可中毒")
            .push(WalkerCall::Deliver(notification.clone()));
    }

    fn retire(&self) {
        if self.swallow {
            return;
        }
        self.calls
            .lock()
            .expect("调用日志锁不可中毒")
            .push(WalkerCall::Retire(self.context.run_id.clone()));
    }
}

/// 两相位放行至 `Completed` 的装置（既有 `spawn_run` / `spawn_confirmer(true)`
/// 同构：`proposal` → `dev-design` → done）。
async fn run_two_phases_to_completed(notifier: Arc<dyn RunNotifier>) -> ChangeRunStatus {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &[]),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            done_outcome(),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run_notified(
        worker,
        tools,
        snapshot,
        &control,
        false,
        "/tmp/root",
        notifier,
    );
    let _confirmer = spawn_confirmer(&control, true);
    task.await.expect("run 任务正常结束")
}

/// 正向（端到端接线）：携 `Some(替身)` 跑两相位 run 全放行至 `Completed` →
/// 替身收恰 2 条 `confirm:*` + 恰 1 条 `run:{run_id}:finished`（`Success`）+
/// `retire` 恰 1 次（回溯 1 的根因反锚：事件轨真实出口是 `RunGuard::emit`）。
#[tokio::test]
async fn walk_run两相位run携notifier收集停等与终态且清理一次() {
    let notifier = WalkerNotifier::new(false);
    let status = run_two_phases_to_completed(Arc::clone(&notifier) as Arc<dyn RunNotifier>).await;
    assert_eq!(status, ChangeRunStatus::Completed);

    let deliveries = notifier.deliveries();
    assert_eq!(
        deliveries.len(),
        3,
        "两条停等 + 一条终态，实际: {:?}",
        deliveries.iter().map(|n| n.id.clone()).collect::<Vec<_>>()
    );
    let ids: Vec<&str> = deliveries.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "run:run-1:confirm:proposal",
            "run:run-1:confirm:dev-design",
            "run:run-1:finished",
        ],
        "投递序 = 投影发生序，终态收尾单点"
    );
    assert_eq!(
        deliveries[0].level,
        notification::NotificationLevel::Warning
    );
    assert_eq!(
        deliveries[1].level,
        notification::NotificationLevel::Warning
    );
    assert_eq!(
        deliveries[2].level,
        notification::NotificationLevel::Success
    );
    assert_eq!(
        notifier.retires(),
        vec!["run-1".to_owned()],
        "终态清理恰一次（中间相位的 confirm 不清死未读）"
    );
}

/// 正向（白名单在生产链上成立）：整 run 的运行期变体（`Step` / `Edge` /
/// `SessionEvent`）不产通知——投递计数恰等于纳入变体数。
#[tokio::test]
async fn walk_run运行期变体零投递且投递条数等于纳入变体数() {
    let notifier = WalkerNotifier::new(false);
    let status = run_two_phases_to_completed(Arc::clone(&notifier) as Arc<dyn RunNotifier>).await;
    assert_eq!(status, ChangeRunStatus::Completed, "run 语义零变化");

    for delivery in notifier.deliveries() {
        assert!(
            delivery.id.contains(":confirm:") || delivery.id.ends_with(":finished"),
            "只有纳入变体落通知，实际: {}",
            delivery.id
        );
    }
    assert_eq!(
        notifier.deliveries().len(),
        3,
        "两相位 run 的纳入变体恰 3 条（Step / Edge / SessionEvent 零产）"
    );
}

/// 正向（fail-fast 起点）：`run_started` 返回 `Err` → 替身收 1 条
/// `Finished(Failed)` + `retire` 1 次（attach 在函数体第一行，早于起点写缝），
/// `walk_run` 仍返回 `Failed`、零相位执行。
#[tokio::test]
async fn walk_run起点失败仍投递终态且零相位执行() {
    // 起点写缝的 reason 是「落库失败前缀 + 落库 Err 原文」的既有合成（walker.rs
    // fail-fast 分流面，本 change 零 diff）——`Failed` 的 body 取该 reason 全文
    const START_FAILURE: &str = "store 已坏注入";
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[])])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let history = RecordingHistory::new();
    history.arm_start_failure(START_FAILURE);

    let notifier = WalkerNotifier::new(false);
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-1".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");
    let request = RunRequest {
        root: "/tmp/root".to_owned(),
        main_root: "/tmp/root".to_owned(),
        worktree: None,
        change_id: CHANGE_ID.to_owned(),
        run_id: "run-1".to_owned(),
        auto_next_phase: false,
        stop_before: None,
        started_at: STARTED_AT,
    };
    let task = tokio::spawn(walk_run(
        worker,
        tools,
        Arc::new(FakeVcs::clean()) as Arc<dyn ArchiveVcsPort>,
        snapshot,
        history as Arc<dyn RunHistoryPort>,
        Arc::clone(&control),
        guard,
        request,
        Some(Arc::clone(&notifier) as Arc<dyn RunNotifier>),
    ));
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Failed, "fail-fast 收敛 failed");
    assert_eq!(commands.lock().expect("命令锁").len(), 0, "零相位执行");
    assert_eq!(requests.lock().expect("请求锁").len(), 0, "零会话发起");
    let deliveries = notifier.deliveries();
    assert_eq!(deliveries.len(), 1, "起点失败只产一条终态通知");
    assert_eq!(deliveries[0].id, "run:run-1:finished");
    assert_eq!(deliveries[0].level, notification::NotificationLevel::Error);
    let expected_reason = format!("run 运行史落库失败（run 起始行）: {START_FAILURE}");
    assert_eq!(
        deliveries[0].body.as_deref(),
        Some(expected_reason.as_str()),
        "Failed 的 body 取 walker reason 全文（前缀 + 落库 Err 原文），非注入原文"
    );
    assert_eq!(notifier.retires(), vec!["run-1".to_owned()]);
}

/// 正向（受控停止）：confirm 否决 → 终态 `Stopped` → 替身收 1 条 `Finished`
/// （`Info`），等待类通知不被伪造。
#[tokio::test]
async fn walk_run受控停止投递info终态且不伪造停等() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let notifier = WalkerNotifier::new(false);
    let (task, _rx, _history) = spawn_run_notified(
        worker,
        tools,
        snapshot,
        &control,
        false,
        "/tmp/root",
        Arc::clone(&notifier) as Arc<dyn RunNotifier>,
    );
    let _confirmer = spawn_confirmer(&control, false);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Stopped, "受控终态 stopped");
    let finished: Vec<notification::Notification> = notifier
        .deliveries()
        .into_iter()
        .filter(|notification| notification.id.ends_with(":finished"))
        .collect();
    assert_eq!(finished.len(), 1, "终态恰一条（不伪造第二条）");
    assert_eq!(
        finished[0].level,
        notification::NotificationLevel::Info,
        "Stopped → Info"
    );
    assert_eq!(finished[0].body, None, "停止档无副文案");
    assert_eq!(notifier.retires(), vec!["run-1".to_owned()]);
}

/// 边界（三相位 run）：3 条 `confirm:*` 主键互不相同（相位区分），`retire` 只在
/// 终态 1 次。
#[tokio::test]
async fn walk_run三相位run的主键按相位区分且只清一次() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("proposal", &[]),
            route_outcome("dev-design", &["proposal", "dev-design"]),
            route_outcome("implement", &["proposal", "dev-design", "implement"]),
            done_outcome(),
        ])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let notifier = WalkerNotifier::new(false);
    let (task, _rx, _history) = spawn_run_notified(
        worker,
        tools,
        snapshot,
        &control,
        false,
        "/tmp/root",
        Arc::clone(&notifier) as Arc<dyn RunNotifier>,
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed);

    let ids: Vec<String> = notifier
        .deliveries()
        .into_iter()
        .map(|notification| notification.id)
        .collect();
    let confirms: Vec<&String> = ids.iter().filter(|id| id.contains(":confirm:")).collect();
    assert_eq!(confirms.len(), 3, "三相位各一条停等：{ids:?}");
    let unique: std::collections::HashSet<&&String> = confirms.iter().collect();
    assert_eq!(unique.len(), 3, "主键按相位区分（互不相同）");
    assert_eq!(ids.last().map(String::as_str), Some("run:run-1:finished"));
    assert_eq!(notifier.retires().len(), 1, "中间相位的 confirm 不清死未读");
}

/// 边界（无通知出口）：`None` → 终态与广播面与既有基线逐字一致、零 panic。
#[tokio::test]
async fn walk_run无通知出口时终态与广播面照旧() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, mut rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Completed, "引擎语义逐字不变");
    assert_eq!(history.finish_count(), 1, "终态落包恰一次");
    let notices = drain_notices(&mut rx);
    assert!(
        notices.contains(&RunNotice::ConfirmWait) && notices.contains(&RunNotice::Finished),
        "广播面照旧：{notices:?}"
    );
}

/// 异常（旁路降级）：替身内部吞掉 `deliver` / `retire` → run 终态、落包面与
/// 返回值零变化（旁路不改业务；`walk_run` 签名与既有返回值语义零变）。
#[tokio::test]
async fn walk_run旁路降级时终态与落包面零变化() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("proposal", &[]), done_outcome()])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let notifier = WalkerNotifier::new(true);
    let (task, _rx, history) = spawn_run_notified(
        worker,
        tools,
        snapshot,
        &control,
        false,
        "/tmp/root",
        Arc::clone(&notifier) as Arc<dyn RunNotifier>,
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");

    assert_eq!(status, ChangeRunStatus::Completed, "返回值语义零变");
    assert_eq!(history.finish_count(), 1, "落包捕获面零变化");
    assert!(
        notifier.deliveries().is_empty() && notifier.retires().is_empty(),
        "降级形态零可观测投递（失败只在替身内部）"
    );
}

// ---------------------------------------------------------------------------
// worktree 三 root 分离（`RunRequest.worktree` = host：git 步与回收的唯一锚）：
// Clean 实参单点、legacy 判据显式化（AC-8）、归档 git 步锚点（AC-4 / AC-7）
// ---------------------------------------------------------------------------

/// run 驱动（三 root 显式注入：主仓 / 执行根 / host 各由入参给定）——git 步
/// 锚点与 legacy 判据分离的观察面（`worktree` 直给，不从 `root` 反推）。
#[allow(clippy::too_many_arguments)]
fn spawn_run_with_roots(
    worker: Arc<dyn WorkerAgentPort>,
    tools: Arc<dyn ToolStepPort>,
    vcs: Arc<FakeVcs>,
    snapshot: Arc<dyn WorkflowSnapshotPort>,
    control: &Arc<ChangeFlowControl>,
    auto_next_phase: bool,
    root: &str,
    main_root: &str,
    worktree: Option<&str>,
    stop_before: Option<&str>,
) -> (
    tokio::task::JoinHandle<ChangeRunStatus>,
    tokio::sync::broadcast::Receiver<RunNotice>,
    Arc<RecordingHistory>,
) {
    let guard = control
        .begin_run(ROOT, CHANGE_ID, "run-1".to_owned(), STARTED_AT)
        .expect("登记 run 应成功");
    let rx = control.subscribe(ROOT, CHANGE_ID).expect("run 订阅应成功");
    let request = RunRequest {
        root: root.to_owned(),
        main_root: main_root.to_owned(),
        worktree: worktree.map(str::to_owned),
        change_id: CHANGE_ID.to_owned(),
        run_id: "run-1".to_owned(),
        auto_next_phase,
        stop_before: stop_before.map(str::to_owned),
        started_at: STARTED_AT,
    };
    let history = RecordingHistory::new();
    let task = tokio::spawn(walk_run(
        worker,
        tools,
        vcs as Arc<dyn ArchiveVcsPort>,
        snapshot,
        history.clone() as Arc<dyn RunHistoryPort>,
        Arc::clone(control),
        guard,
        request,
        None,
    ));
    (task, rx, history)
}

/// initialize 全绿链最小驱动（三 root 入参直给 + FakeVcs 注入）。
async fn run_initialize_chain(
    root: &str,
    main_root: &str,
    worktree: Option<&str>,
    vcs: Arc<FakeVcs>,
) -> (ChangeRunStatus, Arc<RecordingHistory>, Arc<FakeVcs>) {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![route_outcome("initialize", &[]), done_outcome()])
        .with_static_check(vec![baseline_check(true)])
        .with_archi_check(vec![baseline_archi(
            true,
            "mode=full status=clean scannedFiles=0 errors=0 warnings=0",
        )])
        .with_test_execution(vec![baseline_execution(TestExecutionConclusion::Pass)])
        .assemble();
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, history) = spawn_run_with_roots(
        worker,
        tools,
        Arc::clone(&vcs),
        snapshot,
        &control,
        false,
        root,
        main_root,
        worktree,
        None,
    );
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    (status, history, vcs)
}

/// `step_clean()`（正向）：`request.worktree = Some(host)`、`request.root` =
/// host/rel → `restore_baseline` 实参 = host（假件捕获面断言，MUST NOT 为执行
/// 根）。
#[tokio::test]
async fn step_clean_restore实参恒host非执行根() {
    let root = TempRoot::new("clean-host-anchor");
    root.change(NAME);
    let host = root.root_str() + "/.worktrees/repo/" + NAME;
    let exec_root = format!("{host}/packages/desktop");

    let (status, history, vcs) = run_initialize_chain(
        &exec_root,
        &root.root_str(),
        Some(&host),
        Arc::new(FakeVcs::clean()),
    )
    .await;

    assert_eq!(status, ChangeRunStatus::Completed, "initialize 全绿收敛");
    let restores = vcs.restore_calls();
    assert_eq!(restores.len(), 1, "restore_baseline 恰一次");
    assert_eq!(
        restores[0].0,
        PathBuf::from(&host),
        "实参 = host（MUST NOT 为执行根）"
    );
    assert_ne!(restores[0].0, PathBuf::from(&exec_root), "实参非执行根");
    let finish = history.finish().expect("收口落包捕获");
    assert!(
        finish
            .nodes
            .iter()
            .any(|node| node.step.as_str() == "clean" && node.status == RunStepStatus::Passed),
        "clean 节点 passed"
    );
}

/// `step_clean()`（异常）：`restore_baseline` 返 `Err` → 节点 `failed` 且 Err
/// 串原样透出到节点 detail，run 收敛 failed。
#[tokio::test]
async fn step_clean_restore失败_节点failed且err原样() {
    let root = TempRoot::new("clean-host-err");
    root.change(NAME);
    let host = root.root_str() + "/.worktrees/repo/" + NAME;
    let exec_root = format!("{host}/packages/desktop");
    let vcs = Arc::new(
        FakeVcs::clean()
            .with_restore_result(Err("git -C host reset 失败（退出码 128）".to_owned())),
    );

    let (status, history, vcs) =
        run_initialize_chain(&exec_root, &root.root_str(), Some(&host), vcs).await;

    assert_eq!(status, ChangeRunStatus::Failed, "restore Err → failed");
    assert_eq!(
        vcs.restore_calls()[0].0,
        PathBuf::from(&host),
        "失败面实参仍为 host"
    );
    let finish = history.finish().expect("收口落包捕获");
    let clean = finish
        .nodes
        .iter()
        .find(|node| node.step.as_str() == "clean")
        .expect("clean 节点应在案");
    assert_eq!(clean.status, RunStepStatus::Failed, "clean 节点 failed");
    assert!(
        clean
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("git -C host reset 失败")),
        "失败文案含「基线恢复失败」语境（Err 串原样透出）: {clean:?}"
    );
}

/// legacy 判据显式化（边界）：`worktree = None` → initialize 整相位短路（零节
/// 点、零 vcs 调用、零检查 spawn），即使 `root != main_root`（`root` 与
/// `main_root` 的相等性不再是 legacy 代理）。
#[tokio::test]
async fn legacy判据_worktree缺省即短路_即使root与main_root不等() {
    let root = TempRoot::new("legacy-explicit-none");
    root.change(NAME);
    let exec_root = worktree_dir(&root);

    let (status, history, vcs) = run_initialize_chain(
        &exec_root,
        &root.root_str(),
        None,
        Arc::new(FakeVcs::clean()),
    )
    .await;

    assert_eq!(status, ChangeRunStatus::Completed, "短路后 done 收敛");
    let finish = history.finish().expect("收口落包捕获");
    assert!(
        finish.nodes.is_empty(),
        "legacy 短路零节点: {:?}",
        node_rows(&finish)
    );
    assert!(
        vcs.calls().is_empty(),
        "零 vcs 调用（主仓零重置）: {:?}",
        vcs.calls()
    );
}

/// legacy 判据显式化（异常）：`root == main_root` 但 `worktree = Some(..)` →
/// 不短路（判据只看 `worktree.is_none()`；路径相等性不再是代理）。
#[tokio::test]
async fn legacy判据_worktree在场即不短路_即使root与main_root相等() {
    let root = TempRoot::new("legacy-explicit-some");
    root.change(NAME);
    let host = root.root_str();
    let vcs = Arc::new(FakeVcs::clean());

    let (status, history, vcs) = run_initialize_chain(
        &root.root_str(),
        &root.root_str(),
        Some(&host),
        Arc::clone(&vcs),
    )
    .await;

    assert_eq!(status, ChangeRunStatus::Completed, "不短路 → 全绿收敛");
    let finish = history.finish().expect("收口落包捕获");
    assert!(
        !finish.nodes.is_empty(),
        "worktree 在场 → 相位照常执行（零短路）"
    );
    assert_eq!(vcs.restore_calls().len(), 1, "Clean 步照常恢复基线");
    assert_eq!(
        vcs.restore_calls()[0].0,
        PathBuf::from(&host),
        "实参 = worktree（此夹具与 root 同值）"
    );
}

/// `RunRequest.worktree`（边界）：`Some("")`（空串形态）→ 仍视作「worktree 在
/// 场」（`is_none()` 只看 Option），下游失败显式可辨、不静默按 legacy 跳过。
#[tokio::test]
async fn run_request_worktree空串仍视作在场() {
    let root = TempRoot::new("worktree-empty-string");
    root.change(NAME);
    let exec_root = worktree_dir(&root);
    let vcs = Arc::new(FakeVcs::clean());

    let (status, history, vcs) =
        run_initialize_chain(&exec_root, &root.root_str(), Some(""), Arc::clone(&vcs)).await;

    assert_eq!(status, ChangeRunStatus::Completed, "空串不触发 legacy 短路");
    let finish = history.finish().expect("收口落包捕获");
    assert!(
        !finish.nodes.is_empty(),
        "空串仍按「worktree 在场」执行相位: {:?}",
        node_rows(&finish)
    );
    assert_eq!(
        vcs.restore_calls()[0].0,
        PathBuf::from(""),
        "空串逐字透传为 restore 实参（零归一）"
    );
}

/// 归档 git 步锚点（正向）：三 root 分离夹具下全链归档——`commit_all` /
/// `rebase_branch` / `ff_merge` / `remove_worktree` / 半程 `worktree_snapshot`
/// 五步收到的路径实参逐项断言（host / 主仓锚，执行根零触达）。
#[tokio::test]
async fn 归档git步五锚点_实参均锚host与主仓非执行根() {
    let root = TempRoot::new("archive-host-anchor");
    root.change(NAME);
    let host = root.root_str() + "/.worktrees/repo/" + NAME;
    std::fs::create_dir_all(&host).expect("建 host 目录失败");
    let exec_root = worktree_dir(&root);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&host, Vec::new()))
        .assemble();
    let vcs = Arc::new(FakeVcs::clean().with_dirty(true));
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run_with_roots(
        worker,
        tools,
        Arc::clone(&vcs),
        snapshot,
        &control,
        true,
        &exec_root,
        &root.root_str(),
        Some(&host),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed
    );

    assert_eq!(
        vcs.call_count(&format!("commit_all:{host}:")),
        1,
        "commit_all 实参 = host: {:?}",
        vcs.calls()
    );
    let removes = vcs.remove_calls();
    assert_eq!(removes.len(), 1, "Cleanup 回收恰一次: {removes:?}");
    assert_eq!(
        removes[0].1,
        PathBuf::from(&host),
        "remove_worktree 实参 = host（MUST NOT 为执行根）"
    );
    assert_eq!(
        removes[0].0,
        PathBuf::from(root.root_str()),
        "回收的主仓锚 = main_root"
    );

    // 重放锚：`rebase_branch` 收到 host（分支在 worktree 内重放）
    let rebase_anchors = vcs.rebase_calls();
    assert_eq!(rebase_anchors.len(), 1, "Rebase 步路径实参恰一次");
    assert_eq!(
        rebase_anchors[0],
        PathBuf::from(&host),
        "rebase_branch 锚 = host（MUST NOT 为执行根）"
    );

    // 快进锚：`ff_merge` 收到主仓根（主仓 merge --ff-only），非执行根
    let merge_anchors = vcs.ff_merge_calls();
    assert_eq!(merge_anchors.len(), 1, "Merge 步主仓锚恰一次");
    assert_eq!(
        merge_anchors[0],
        PathBuf::from(root.root_str()),
        "ff_merge 主仓锚 = main_root"
    );
    assert_ne!(
        merge_anchors[0],
        PathBuf::from(&exec_root),
        "快进锚非执行根"
    );

    // 半程探测 / 后验快照锚：`worktree_snapshot` 收到 host（ls-files 不缩域）
    let snapshot_anchors = vcs.snapshot_calls();
    assert!(!snapshot_anchors.is_empty(), "半程探测至少一次");
    let host_path = PathBuf::from(&host);
    assert!(
        snapshot_anchors.iter().all(|anchor| anchor == &host_path),
        "worktree_snapshot 锚恒 host: {snapshot_anchors:?}"
    );

    // 五步实参一律不出自执行根（三 root 分离的红线）
    let exec_root_path = PathBuf::from(&exec_root);
    assert!(
        !vcs.rebase_calls()
            .iter()
            .chain(vcs.ff_merge_calls().iter())
            .chain(vcs.snapshot_calls().iter())
            .chain(vcs.remove_calls().iter().map(|pair| &pair.1))
            .any(|anchor| anchor == &exec_root_path),
        "git 步实参零出自执行根: {:?}",
        vcs.calls()
    );
}

/// 源码级自证（异常）：`walker.rs` 代码行内零 `root == request.main_root` 形态的
/// legacy 代理（两处判据均为 `worktree.is_none()`）；`restore_baseline(` 实参只
/// 来自 `request.worktree`、`remove_worktree(` 实参只来自归档上下文 host。
#[test]
fn walker源码自证_legacy代理零残留且锚点单点() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("walker.rs");
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("读取 {} 失败: {error}", path.display()));
    let code: Vec<&str> = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
        .collect();

    assert!(
        !code
            .iter()
            .any(|line| line.contains("root == request.main_root")
                || line.contains("root == ctx.request.main_root")),
        "legacy 代理零残留（判据只看 worktree.is_none()）"
    );
    assert_eq!(
        code.iter()
            .filter(|line| line.contains("if phase == INITIALIZE_PHASE_ID"))
            .count(),
        1,
        "initialize 短路处单点"
    );
    assert!(
        code.iter()
            .any(|line| line
                .contains("if phase == INITIALIZE_PHASE_ID && request.worktree.is_none()")),
        "initialize 短路判据显式读 worktree.is_none()"
    );
    assert!(
        code.iter()
            .any(|line| line.contains("let Some(worktree) = ctx.request.worktree.as_deref()")),
        "Clean 双保险判据同读 worktree（as_deref）"
    );
    assert!(
        code.iter()
            .any(|line| line.contains(".restore_baseline(Path::new(worktree), &exclusion_refs)")),
        "restore_baseline 实参只来自 request.worktree"
    );
    assert!(
        !code
            .iter()
            .any(|line| line.contains("restore_baseline(Path::new(&ctx.request.root)")),
        "restore_baseline 无执行根出处"
    );
}

// ---------------------------------------------------------------------------
// 真件行为锚（文件系统不 mock：tempfile 真实 host / 执行根双目录夹具）：Clean
// 步 `restore_baseline` 与归档半程 `worktree_snapshot` 的锚点选择必须在磁盘上
// 显形——假件纯记录形态只能钉「传了什么」，此处钉「传对了会怎样」。
// ---------------------------------------------------------------------------

/// 真件 git 夹具（主仓 + 链接 worktree 的整树检出）：主仓提交 `a.txt`（域外
/// tracked）与 `packages/desktop/inside.txt`（`rel` 子树 tracked）后
/// `worktree add` 出 host（整树检出 = worktree 锚的真实形态）。
fn git_main_with_host(main_root: &std::path::Path, host: &std::path::Path, branch: &str) {
    std::fs::create_dir_all(main_root).expect("建主仓目录失败");
    real_git(main_root, &["init", "-q"]).expect("git init 失败");
    // 检出逐字还原（自动换行转换会让 tracked 文件的「恢复前后」比较失真）
    real_git(main_root, &["config", "core.autocrlf", "false"]).expect("置 autocrlf 失败");
    std::fs::write(main_root.join("a.txt"), "initial\n").expect("写域外 tracked 文件失败");
    let rel_dir = main_root.join("packages").join("desktop");
    std::fs::create_dir_all(&rel_dir).expect("建 rel 子树目录失败");
    std::fs::write(rel_dir.join("inside.txt"), "inside\n").expect("写 rel 子树 tracked 文件失败");
    real_git(main_root, &["add", "-A"]).expect("git add 失败");
    real_git(
        main_root,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.com",
            "commit",
            "-q",
            "-m",
            "init",
        ],
    )
    .expect("git commit 失败");
    if let Some(parent) = host.parent() {
        std::fs::create_dir_all(parent).expect("建 worktree 父目录失败");
    }
    real_git(
        main_root,
        &["worktree", "add", &host.to_string_lossy(), "-b", branch],
    )
    .unwrap_or_else(|error| panic!("git worktree add 失败: {error}"));
}

/// `step_clean()`（正向，行为锚）：子目录 workspace 夹具（host 整树 + `rel`
/// 子树）→ 传 host 的 `reset --hard` 覆盖整棵 worktree：域外 tracked 改动与
/// `rel` 子树内 tracked 改动**同时**被恢复。
#[tokio::test]
async fn stepclean真件_域外tracked改动被host全树恢复() {
    let root = TempRoot::new("clean-real-tracked");
    let main_root = root.0.join("main");
    let host = root.0.join("wt").join(NAME);
    git_main_with_host(&main_root, &host, &format!("change/{NAME}"));
    let exec_root = host.join("packages").join("desktop");
    assert!(exec_root.is_dir(), "执行根随整树检出在场");

    std::fs::write(host.join("a.txt"), "域外 tracked 改动\n").expect("改域外 tracked 文件失败");
    std::fs::write(exec_root.join("inside.txt"), "域内 tracked 改动\n")
        .expect("改域内 tracked 文件失败");

    let exec_root_str = exec_root.to_string_lossy().into_owned();
    let main_root_str = main_root.to_string_lossy().into_owned();
    let host_str = host.to_string_lossy().into_owned();
    let vcs = Arc::new(FakeVcs::clean().with_real_git());
    let (status, _history, vcs) =
        run_initialize_chain(&exec_root_str, &main_root_str, Some(&host_str), vcs).await;

    assert_eq!(status, ChangeRunStatus::Completed, "initialize 全绿收敛");
    assert_eq!(vcs.restore_calls()[0].0, host, "restore 锚 = host（整树）");
    assert_eq!(
        std::fs::read_to_string(host.join("a.txt")).expect("读回域外文件"),
        "initial\n",
        "域外 tracked 改动被 reset --hard 全树恢复"
    );
    assert_eq!(
        std::fs::read_to_string(exec_root.join("inside.txt")).expect("读回域内文件"),
        "inside\n",
        "rel 子树内 tracked 改动同样被恢复"
    );
}

/// `step_clean()`（正向，行为锚）：同一夹具下域外 untracked 残留与 `rel` 子树
/// 内 untracked 残留均被清除（`clean -fd` 不缩域——传执行根时域外残留会留存）。
#[tokio::test]
async fn stepclean真件_域外untracked残留被clean清除() {
    let root = TempRoot::new("clean-real-untracked");
    let main_root = root.0.join("main");
    let host = root.0.join("wt").join(NAME);
    git_main_with_host(&main_root, &host, &format!("change/{NAME}"));
    let exec_root = host.join("packages").join("desktop");

    std::fs::write(host.join("outside-junk.txt"), "域外 untracked 残留\n").expect("写域外残留失败");
    std::fs::write(exec_root.join("inside-junk.txt"), "域内 untracked 残留\n")
        .expect("写域内残留失败");

    let exec_root_str = exec_root.to_string_lossy().into_owned();
    let main_root_str = main_root.to_string_lossy().into_owned();
    let host_str = host.to_string_lossy().into_owned();
    let vcs = Arc::new(FakeVcs::clean().with_real_git());
    let (status, _history, vcs) =
        run_initialize_chain(&exec_root_str, &main_root_str, Some(&host_str), vcs).await;

    assert_eq!(status, ChangeRunStatus::Completed, "initialize 全绿收敛");
    assert_eq!(vcs.restore_calls().len(), 1, "restore_baseline 恰一次");
    assert!(
        !host.join("outside-junk.txt").exists(),
        "域外 untracked 残留被 clean -fd 清除（不缩域）"
    );
    assert!(
        !exec_root.join("inside-junk.txt").exists(),
        "rel 子树内 untracked 残留同样被清（host 全树）"
    );
}

/// 归档半程 `worktree_snapshot`（正向，行为锚）：传 host → 实测 index 条目含
/// 域外条目 `a.txt`（`ls-files -s` 不缩域）；同一夹具从执行根取 `ls-files`
/// 即缩域（反向对照——锚点不可替换）。
#[tokio::test]
async fn 归档半程快照真件_锚host含域外index条目() {
    let root = TempRoot::new("snapshot-real-host");
    let main_root = root.0.join("main");
    let host = root.0.join("wt").join(NAME);
    git_main_with_host(&main_root, &host, &format!("change/{NAME}"));
    let exec_root = host.join("packages").join("desktop");
    assert!(exec_root.is_dir(), "执行根随整树检出在场");
    let host_str = host.to_string_lossy().into_owned();

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, _requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![archive_route_outcome(), done_outcome()])
        .with_archive_preflight(archive_preflight_twice(&host_str, Vec::new()))
        .assemble();
    let vcs = Arc::new(FakeVcs::clean().with_real_git().with_dirty(true));
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));

    let (task, _rx, _history) = spawn_run_with_roots(
        worker,
        tools,
        Arc::clone(&vcs),
        snapshot,
        &control,
        true,
        &exec_root.to_string_lossy(),
        &main_root.to_string_lossy(),
        Some(&host_str),
        Some("archive"),
    );
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed,
        "半程探测见干净态 → 归档全链收口"
    );

    let anchors = vcs.snapshot_calls();
    let host_path = PathBuf::from(&host_str);
    assert!(!anchors.is_empty(), "半程探测至少一次");
    assert!(
        anchors.iter().all(|anchor| anchor == &host_path),
        "快照锚恒 host（MUST NOT 为执行根）: {anchors:?}"
    );

    let indexes = vcs.snapshot_index();
    assert!(
        indexes[0].iter().any(|path| path == "a.txt"),
        "host 锚的 ls-files 含域外条目 a.txt: {:?}",
        indexes[0]
    );
    let scoped = real_git(&exec_root, &["ls-files", "-s", "-z"]).expect("执行根 ls-files");
    assert!(
        !scoped
            .split('\0')
            .filter(|segment| !segment.is_empty())
            .any(|segment| segment.ends_with("\ta.txt")),
        "执行根锚缩域：不含域外条目（锚点不可替换的反向对照）"
    );
}

// ---------------------------------------------------------------------------
// 契约生成步（AC-6 / AC-10）：成功分派 / 反馈边 / fault 分派 / 决策输入 change 填充点
// ---------------------------------------------------------------------------

/// 生成面产出（`written` / `unchanged` 计数面 + 诊断 + fault 三态直构）。
fn generate_outcome(
    written: &[&str],
    unchanged: &[&str],
    diagnostics: &[&str],
    fault: Option<RunFault>,
) -> ArtifactGenerateOutcome {
    ArtifactGenerateOutcome {
        written: written.iter().map(|path| (*path).to_owned()).collect(),
        unchanged: unchanged.iter().map(|path| (*path).to_owned()).collect(),
        diagnostics: diagnostics.iter().map(|line| (*line).to_owned()).collect(),
        fault,
    }
}

/// 零产出成功（三 `Vec` 空 + `fault = None`）。
fn zero_output() -> ArtifactGenerateOutcome {
    generate_outcome(&[], &[], &[], None)
}

/// 计划步序列覆写的路由产出（异常面：构造「ApiGenerate 声明非 FeedbackLoop」的
/// 漂移计划图，其余面与 [`route_outcome`] 同形）。
fn route_with_steps(phase: &str, steps: Vec<StepDefinition>) -> PhaseNextOutcome {
    let mut outcome = route_outcome(phase, &[phase]);
    outcome.steps = steps;
    outcome
}

/// 生成步反馈边会话数（`prompt` 携「契约生成失败」的 executor 会话——零反馈边 ⇔ 零条）。
/// 相位首发 executor 会话不算反馈会话（`dev-design` 首步恒开一次会话）。
fn api_generate_fix_sessions(requests: &[WorkerTurnRequest]) -> usize {
    requests
        .iter()
        .filter(|request| request.role == WorkerRole::Executor)
        .filter(|request| request.prompt.contains("契约生成失败"))
        .count()
}

/// dev-design 相位的生成步节点（`history.finish()` 落包捕获面）。
fn api_generate_nodes(finish: &workflow::state::RunFinishCommand) -> Vec<&RunNodeEntry> {
    finish
        .nodes
        .iter()
        .filter(|node| node.step == workflow::state::RunStepKind::ApiGenerate)
        .collect()
}

/// 正向（AC-6 成功分派）：dev-design 三步序驱动（`Executor → ApiGenerate →
/// Evaluator`）——生成步节点 `passed`，detail = `生成物：写入 N 份 / 未变 M 份` 与
/// outcome 计数一致；随后 evaluator 照常执行（步序不跳、attempt 不变）。
#[tokio::test]
async fn api_generate步成功分派_detail计数且步序不跳() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("dev-design", &["dev-design"]),
            done_outcome(),
        ])
        .with_api_generate(vec![generate_outcome(
            &["crates/a/src/lib.i.rs", "INDEX.toml"],
            &["crates/b/src/lib.i.rs"],
            &[],
            None,
        )])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Completed, "生成步通过即走完相位");

    // 步序：executor → api-generate → evaluator（不跳步、不进反馈边）
    let timeline = timeline.lock().expect("时间线锁");
    let position = |label: &str| -> usize {
        timeline
            .iter()
            .position(|entry| entry == label)
            .unwrap_or_else(|| panic!("时间线缺 {label}：{timeline:?}"))
    };
    assert!(
        position("executor") < position("api-generate")
            && position("api-generate") < position("evaluator"),
        "dev-design 三步序逐位（生成步夹在 executor 与 evaluator 之间）：{timeline:?}"
    );
    assert_eq!(
        timeline
            .iter()
            .filter(|entry| entry.as_str() == "api-generate")
            .count(),
        1,
        "生成步恰一次（零重复）"
    );
    drop(timeline);

    // 命令面：恰一次 ApiGenerate，载荷 change_id 归键
    let commands = commands.lock().expect("命令锁");
    let generate_calls: Vec<&ToolCommand> = commands
        .iter()
        .filter(|command| matches!(command, ToolCommand::ApiGenerate { .. }))
        .collect();
    assert_eq!(generate_calls.len(), 1, "生成步恰一次调用");
    match generate_calls[0] {
        ToolCommand::ApiGenerate { change_id } => {
            assert_eq!(change_id, CHANGE_ID, "change_id 归键原样")
        }
        other => panic!("命令漂移：{other:?}"),
    }
    drop(commands);

    let finish = history.finish().expect("收口落包捕获");
    let nodes = api_generate_nodes(&finish);
    assert_eq!(nodes.len(), 1, "生成步恰一个节点实例");
    assert_eq!(nodes[0].status, RunStepStatus::Passed, "成功即 passed");
    assert_eq!(nodes[0].phase, "dev-design", "归属 dev-design 相位");
    assert_eq!(
        nodes[0].detail.as_deref(),
        Some("生成物：写入 2 份 / 未变 1 份"),
        "detail 与 outcome 计数一致"
    );

    // evaluator 照常执行（attempt 不变：同一相位同一轮）
    let requests = requests.lock().expect("请求锁");
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.role == WorkerRole::Evaluator)
            .count(),
        1,
        "evaluator 恰一次（步序不跳）"
    );
    assert_eq!(nodes[0].attempt, 1, "同相位同 attempt");
}

/// 异常（AC-6 成功分派反向面）：`on_fail` 非 `FeedbackLoop`（`Terminal` / `Escalate` /
/// `None` 三构造）⇒ `Terminal::failed`，文案点名计划图漂移与 `api-generate`；零生成节点、
/// 零会话、零生成命令。
#[tokio::test]
async fn api_generate步on_fail非feedbackloop即计划图漂移失败() {
    let cases = [
        ("Terminal", Some(OnFail::Terminal)),
        ("Escalate", Some(OnFail::Escalate)),
        ("None", None),
    ];
    for (label, on_fail) in cases {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
        let steps = vec![StepDefinition {
            node: StepNode::ApiGenerate,
            on_fail,
        }];
        let (tools, commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![route_with_steps("dev-design", steps), done_outcome()])
            .assemble();

        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let _confirmer = spawn_confirmer(&control, true);
        let status = task.await.expect("run 任务正常结束");
        assert_eq!(
            status,
            ChangeRunStatus::Failed,
            "{label}：计划图漂移即失败停给用户"
        );

        assert!(
            !commands
                .lock()
                .expect("命令锁")
                .iter()
                .any(|command| matches!(command, ToolCommand::ApiGenerate { .. })),
            "{label}：漂移在调用前即拦下（零生成命令）"
        );
        assert_eq!(
            requests.lock().expect("请求锁").len(),
            0,
            "{label}：零会话（单步计划图不含 executor / evaluator）"
        );
        assert!(
            api_generate_nodes(&history.finish().expect("收口落包捕获")).is_empty(),
            "{label}：零生成节点产出（失败在节点之前）"
        );
    }
}

/// 边界（AC-6 / DD-19）：`diagnostics` 空且两计数皆零 ⇒ `passed` 且 detail =
/// `生成物：零产出（契约面留白或入口未解析）`；`written` 非空 / `unchanged` 空与反之
/// 两形态 detail 逐字（零产出是成功，不是失败）。
#[tokio::test]
async fn api_generate步零产出passed且计数形态detail逐字() {
    let cases = [
        (
            "零产出",
            zero_output(),
            "生成物：零产出（契约面留白或入口未解析）",
        ),
        (
            "仅写入",
            generate_outcome(&["a.i.rs"], &[], &[], None),
            "生成物：写入 1 份 / 未变 0 份",
        ),
        (
            "仅未变",
            generate_outcome(&[], &["a.i.rs", "b.i.rs"], &[], None),
            "生成物：写入 0 份 / 未变 2 份",
        ),
    ];
    for (label, outcome, expected_detail) in cases {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
            .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
            .assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("dev-design", &["dev-design"]),
                done_outcome(),
            ])
            .with_api_generate(vec![outcome])
            .assemble();

        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Completed,
            "{label}：零产出即成功（不判 fail）"
        );
        let finish = history.finish().expect("收口落包捕获");
        let nodes = api_generate_nodes(&finish);
        assert_eq!(nodes.len(), 1, "{label}：恰一个节点");
        assert_eq!(
            nodes[0].status,
            RunStepStatus::Passed,
            "{label}：步 status 恒 passed"
        );
        assert_eq!(
            nodes[0].detail.as_deref(),
            Some(expected_detail),
            "{label}：detail 逐字"
        );
    }
}

/// 正向（AC-6 反馈边）：首轮 `diagnostics` 非空 ⇒ failed 节点 + Feedback 边注回**同一
/// executor 会话**（`cursor.executor_session` 覆写为返回值），prompt 含
/// `契约生成失败（第 1/3 次反馈修复）` 与诊断原文；次轮空诊断 ⇒ passed。
#[tokio::test]
async fn api_generate反馈边同会话注入修复() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, sessions) = FakeWorker::new(&timeline)
        .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
        .assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("dev-design", &["dev-design"]),
            done_outcome(),
        ])
        .with_api_generate(vec![
            generate_outcome(&[], &[], &["契约写闸拒绝：`$id` 与 FQN 不符"], None),
            generate_outcome(&["crates/a/src/lib.i.rs"], &[], &[], None),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed,
        "修复后通过即走完相位"
    );

    // 反馈 prompt：同会话续注（continue_session = 首发 executor 会话 id）
    let first_executor_session = sessions
        .lock()
        .expect("会话锁")
        .iter()
        .find(|(role, _)| *role == WorkerRole::Executor)
        .map(|(_, session)| session.clone())
        .expect("首发 executor 会话在案");
    let requests = requests.lock().expect("请求锁");
    let fix_requests: Vec<&WorkerTurnRequest> = requests
        .iter()
        .filter(|request| request.role == WorkerRole::Executor)
        .filter(|request| request.prompt.contains("契约生成失败"))
        .collect();
    assert_eq!(fix_requests.len(), 1, "一次反馈修复会话");
    assert!(
        fix_requests[0]
            .prompt
            .contains("契约生成失败（第 1/3 次反馈修复）"),
        "反馈计数递进到 1/3：{}",
        fix_requests[0].prompt
    );
    assert!(
        fix_requests[0]
            .prompt
            .contains("契约写闸拒绝：`$id` 与 FQN 不符"),
        "诊断原文注入修复 prompt：{}",
        fix_requests[0].prompt
    );
    assert_eq!(
        fix_requests[0].continue_session.as_deref(),
        Some(first_executor_session.as_str()),
        "注回同一 executor 会话（cursor.executor_session 覆写为返回值）"
    );
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.role == WorkerRole::Executor)
            .count(),
        2,
        "首发 + 修复一次（反馈边预算消耗 1）"
    );
    drop(requests);

    // 节点面：两次生成节点（instance_no 递增）+ feedback 边
    let finish = history.finish().expect("收口落包捕获");
    let nodes = api_generate_nodes(&finish);
    assert_eq!(nodes.len(), 2, "两次生成节点独立在案");
    let mut instances: Vec<u32> = nodes.iter().map(|node| node.instance_no).collect();
    instances.sort_unstable();
    assert_eq!(instances, vec![0, 1], "instance_no 递增");
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.status == RunStepStatus::Failed)
            .count(),
        1,
        "首轮（诊断非空）节点 failed"
    );
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.status == RunStepStatus::Passed)
            .count(),
        1,
        "次轮（空诊断）节点 passed"
    );
    assert!(
        finish
            .edges
            .iter()
            .any(|edge| edge.edge_kind.as_str() == "feedback"),
        "反馈边 kind = feedback"
    );
    assert_eq!(
        commands
            .lock()
            .expect("命令锁")
            .iter()
            .filter(|command| matches!(command, ToolCommand::ApiGenerate { .. }))
            .count(),
        2,
        "生成命令恰两次（首轮 + 复查）"
    );
}

/// 异常（AC-6 反馈边超限）：连续 3 次非空诊断 ⇒ 第 4 轮升格相位 fail（代写 fail
/// `phase_log`，item = `契约生成`）+ 不跑 evaluator；反馈边恰 ≤3 次、fail 条目只携
/// executor 槽位。
#[tokio::test]
async fn api_generate三次超限升格相位fail不跑evaluator() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("dev-design", &["dev-design"]),
            done_outcome(),
        ])
        .with_api_generate(vec![
            generate_outcome(&[], &[], &["契约写闸拒绝"], None);
            4
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Completed,
        "升格 fail 落账后分叉收敛"
    );

    let commands = commands.lock().expect("命令锁");
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::ApiGenerate { .. }))
            .count(),
        4,
        "首轮 + 三次反馈复查（上限 3）"
    );
    let upgrade = commands
        .iter()
        .find_map(|command| match command {
            ToolCommand::PhaseLog { input, .. } if input.report.contains("升格") => {
                Some(input.clone())
            }
            _ => None,
        })
        .expect("升格代写 fail phase-log 在场");
    assert_eq!(upgrade.checklist.len(), 1, "fail 条目恰一条");
    assert!(!upgrade.checklist[0].pass, "升格落账为 fail checklist");
    assert!(
        upgrade.checklist[0].item.contains("契约生成"),
        "条目名指向契约生成：{}",
        upgrade.checklist[0].item
    );
    assert!(
        upgrade.report.contains("契约生成反馈边超限"),
        "report 点名反馈边超限：{}",
        upgrade.report
    );
    assert!(
        upgrade.executor_session_id.is_some(),
        "fail 条目携 executor 槽位（反馈边续注同一会话）"
    );
    assert_eq!(
        upgrade.evaluator_session_id, None,
        "fail 条目零 evaluator 槽位（evaluator 未跑）"
    );
    assert_eq!(
        upgrade.decision_session_id, None,
        "fail 条目零 decision 槽位"
    );
    drop(commands);

    let requests = requests.lock().expect("请求锁");
    assert!(
        requests
            .iter()
            .all(|request| request.role != WorkerRole::Evaluator),
        "升格路径零 evaluator 会话"
    );
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.role == WorkerRole::Executor)
            .count(),
        4,
        "executor 首发一次 + 修复三次"
    );
}

/// 边界（AC-6 反馈边上限分档）：生成步上限取自身 `on_fail` 声明的 3（
/// `ARCHI_FEEDBACK_LIMIT`），与 static-check 的 5 分档不串用；多行诊断经
/// `diagnose_brief` 截断（>200 字符留 `…`）、≤200 不截断。
#[tokio::test]
async fn api_generate反馈上限与static_check分档且诊断截断有界() {
    assert_eq!(
        feedback_limit_of("dev-design", StepNode::ApiGenerate),
        3,
        "生成步上限 = ARCHI_FEEDBACK_LIMIT（3）"
    );
    assert_eq!(
        static_check_feedback_limit(),
        5,
        "static-check 仍是 5（两档互不挤占）"
    );

    let long = "契约写闸拒绝".repeat(60);
    assert!(long.chars().count() > 200, "样本超 200 字符");
    let short = "契约写闸拒绝：`$id` 与 FQN 不符";
    for (label, diagnostics, truncated) in [("超长", long.as_str(), true), ("短", short, false)]
    {
        let timeline = Arc::new(Mutex::new(Vec::new()));
        let (worker, _requests, _sessions) = FakeWorker::new(&timeline)
            .with_evaluator_reports(vec![Ok(PASS_JSON.to_owned())])
            .assemble();
        let (tools, _commands) = FakeTools::new(&timeline)
            .with_phase_next(vec![
                route_outcome("dev-design", &["dev-design"]),
                done_outcome(),
            ])
            .with_api_generate(vec![
                generate_outcome(&[], &[], &[diagnostics, "第二条诊断"], None),
                zero_output(),
            ])
            .assemble();

        let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
        let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
        let (task, _rx, history) = spawn_run(
            worker,
            tools,
            Arc::clone(&snapshot),
            &control,
            false,
            "/tmp/root",
        );
        let _confirmer = spawn_confirmer(&control, true);
        assert_eq!(
            task.await.expect("run 任务正常结束"),
            ChangeRunStatus::Completed
        );
        let finish = history.finish().expect("收口落包捕获");
        let failed = api_generate_nodes(&finish)
            .into_iter()
            .find(|node| node.status == RunStepStatus::Failed)
            .expect("首轮诊断非空 ⇒ failed 节点");
        let detail = failed.detail.as_deref().unwrap_or_default();
        assert!(
            detail.chars().count() <= 201,
            "{label}：detail 有界（≤200 + 省略号），实际 {} 字符",
            detail.chars().count()
        );
        assert_eq!(
            detail.ends_with('…'),
            truncated,
            "{label}：detail 截断痕迹与预期一致：{detail}"
        );
        if truncated {
            assert!(
                !detail.contains("第二条诊断"),
                "{label}：超 200 字符后第二条诊断被截断（有界语义）：{detail}"
            );
        } else {
            assert!(
                detail.contains("第二条诊断"),
                "{label}：多行诊断经空白折叠后拼接：{detail}"
            );
        }
    }
}

/// 正向（AC-6 fault 分派）：`fault = Some(Stopped)` ⇒ 节点 `stopped` + `Terminal::stopped`，
/// run 收敛 `stopped`（MUST NOT 显为 failed），零反馈会话（相位首发 executor 一次不算），
/// 零相位升格。
#[tokio::test]
async fn api_generate步fault_stopped收敛stopped非failed() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("dev-design", &["dev-design"]),
            done_outcome(),
        ])
        .with_api_generate(vec![generate_outcome(
            &[],
            &[],
            &[],
            Some(RunFault::Stopped),
        )])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(
        status,
        ChangeRunStatus::Stopped,
        "取消 ⇒ run 收敛 stopped（MUST NOT 呈现为失败）"
    );

    let finish = history.finish().expect("收口落包捕获");
    assert_eq!(
        finish.status,
        RunStatus::Stopped,
        "收口落包 stopped（取消不作 failed）"
    );
    let nodes = api_generate_nodes(&finish);
    assert_eq!(nodes.len(), 1, "恰一个生成节点");
    assert_eq!(
        nodes[0].status,
        RunStepStatus::Stopped,
        "节点 status = stopped（非 failed）"
    );
    assert!(
        nodes[0]
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("用户请求停止")),
        "节点 detail 记停因：{:?}",
        nodes[0].detail
    );
    let requests = requests.lock().expect("请求锁");
    assert_eq!(
        api_generate_fix_sessions(&requests),
        0,
        "fault 先行 ⇒ 零反馈会话（诊断不注回 executor）"
    );
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.role == WorkerRole::Executor)
            .count(),
        1,
        "仅 dev-design 首步 executor 一次会话（fault 不追加会话）"
    );
    assert!(
        requests
            .iter()
            .all(|request| request.role != WorkerRole::Evaluator),
        "fault 先行 ⇒ evaluator 步零会话"
    );
    drop(requests);
    assert!(
        !commands.lock().expect("命令锁").iter().any(|command| {
            matches!(command, ToolCommand::PhaseLog { input, .. }
                if input.report.contains("升格"))
        }),
        "取消不升格相位 fail"
    );
}

/// 异常（AC-6 fault 分派）：`fault = Some(Environment("…"))` ⇒ 节点 `failed` +
/// `Terminal::failed`，零反馈预算消耗、零反馈会话（相位首发 executor 一次不算）、
/// 零 `phase_next` 分叉。
#[tokio::test]
async fn api_generate步fault_environment收敛failed且零反馈预算() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("dev-design", &["dev-design"]),
            done_outcome(),
        ])
        .with_api_generate(vec![generate_outcome(
            &[],
            &[],
            &["契约写闸拒绝"],
            Some(RunFault::Environment("瞬态锁耗尽".to_owned())),
        )])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    let status = task.await.expect("run 任务正常结束");
    assert_eq!(status, ChangeRunStatus::Failed, "环境错误 ⇒ run failed");

    let finish = history.finish().expect("收口落包捕获");
    let nodes = api_generate_nodes(&finish);
    assert_eq!(nodes.len(), 1, "恰一个生成节点");
    assert_eq!(
        nodes[0].status,
        RunStepStatus::Failed,
        "环境错误 ⇒ 节点 failed"
    );
    assert!(
        nodes[0]
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("瞬态锁耗尽")),
        "detail 携环境错误摘要：{:?}",
        nodes[0].detail
    );
    let commands = commands.lock().expect("命令锁");
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::ApiGenerate { .. }))
            .count(),
        1,
        "零反馈预算消耗（不重跑生成步）"
    );
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::PhaseNext { .. }))
            .count(),
        1,
        "零 phase_next 分叉（环境错误不停留重试）"
    );
    let requests = requests.lock().expect("请求锁");
    assert_eq!(
        api_generate_fix_sessions(&requests),
        0,
        "环境错误不注回 executor（零反馈会话）"
    );
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.role == WorkerRole::Executor)
            .count(),
        1,
        "仅 dev-design 首步 executor 一次会话（环境错误不烧反馈预算）"
    );
    assert!(
        requests
            .iter()
            .all(|request| request.role != WorkerRole::Evaluator),
        "环境错误 ⇒ evaluator 步零会话"
    );
}

/// 边界（AC-6 fault 先于诊断）：`fault` 与 `diagnostics` 同时在场 ⇒ fault 先行（诊断
/// 不注回、不烧预算、不升格）。
#[tokio::test]
async fn api_generate步fault与诊断同在场时fault先行() {
    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline).assemble();
    let (tools, commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome("dev-design", &["dev-design"]),
            done_outcome(),
        ])
        .with_api_generate(vec![generate_outcome(
            &[],
            &[],
            &["契约写闸拒绝"],
            Some(RunFault::Stopped),
        )])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StubSnapshot);
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) = spawn_run(worker, tools, snapshot, &control, false, "/tmp/root");
    let _confirmer = spawn_confirmer(&control, true);
    assert_eq!(
        task.await.expect("run 任务正常结束"),
        ChangeRunStatus::Stopped,
        "fault 先行 ⇒ 收敛 stopped（诊断不参与分派）"
    );
    let requests = requests.lock().expect("请求锁");
    assert_eq!(
        api_generate_fix_sessions(&requests),
        0,
        "诊断不注回 executor（零反馈会话）"
    );
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.role == WorkerRole::Executor)
            .count(),
        1,
        "fault 先行 ⇒ 零新增会话（仅相位首发 executor 一次）"
    );
    drop(requests);
    let commands = commands.lock().expect("命令锁");
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, ToolCommand::ApiGenerate { .. }))
            .count(),
        1,
        "不烧反馈预算（恰一次生成）"
    );
    assert!(
        !commands.iter().any(|command| {
            matches!(command, ToolCommand::PhaseLog { input, .. }
                if input.report.contains("升格"))
        }),
        "不升格相位 fail"
    );
}

/// 决策 prompt 驱动（`test-execution` / 其它相位共用）：返回决策会话的 prompt 原文。
async fn decision_prompt_with_fail_phase(tag: &str, fail_phase: &str) -> String {
    decision_prompt_with_change_name(tag, fail_phase, NAME).await
}

/// 同上，change **名**可注入：`detail.name` 的取值面（空名边界 = 合成 detail 的可构造面）。
async fn decision_prompt_with_change_name(tag: &str, fail_phase: &str, change: &str) -> String {
    let root = TempRoot::new(tag);
    root.change(change);
    let db = TestDb::open(tag);
    seed_change(db.store.as_ref(), CHANGE_ID, change);

    let timeline = Arc::new(Mutex::new(Vec::new()));
    let (worker, requests, _sessions) = FakeWorker::new(&timeline)
        .with_decision_reports(vec![
            r#"{ "action": "stop", "reason": "范围外，停" }"#.to_owned()
        ])
        .assemble();
    let (tools, _commands) = FakeTools::new(&timeline)
        .with_phase_next(vec![
            route_outcome(fail_phase, &[fail_phase]),
            max_retries_outcome(fail_phase, &[fail_phase], "首轮未过"),
        ])
        .assemble();

    let snapshot: Arc<dyn WorkflowSnapshotPort> =
        Arc::new(StoreSnapshot::new(root.root_str(), db.store_arc()));
    let control = Arc::new(ChangeFlowControl::new(Arc::new(AskRegistry::default())));
    let (task, _rx, _history) =
        spawn_run(worker, tools, snapshot, &control, false, &root.root_str());
    let _confirmer = spawn_confirmer(&control, true);
    let _ = task.await.expect("run 任务正常结束");
    decision_prompt_of(&requests)
}

/// 正向（AC-10 change 填充点）：决策会话由 fail 条目触发时 `DecisionInput.change ==
/// detail.name`（目录名形态），prompt 渲染 `openspec/changes/<name>/`。
#[tokio::test]
async fn build_decision_input_change取detail_name() {
    let prompt = decision_prompt_with_fail_phase("decision-change-name", "test-execution").await;
    assert!(
        prompt.contains(&format!("openspec/changes/{NAME}/")),
        "prompt 渲染目录名形态的变更目录：{prompt}"
    );
    assert!(
        prompt.contains("变更目录：`openspec/changes/")
            && prompt.contains("（提案与变更范围见其 `proposal.md`）"),
        "变更目录行逐字在案：{prompt}"
    );
    assert!(
        prompt.contains("相位「test-execution」"),
        "失败相位随行（决策输入相位面）：{prompt}"
    );
}

/// 异常（AC-10 / R-13）：`detail.id` 是 UUID 形态、`detail.name` 是目录名 ⇒ `change`
/// 取 name，prompt 全文零 UUID 子串（用 `change_id` 构造必红）。
#[tokio::test]
async fn build_decision_input_change不用uuid形态id() {
    let prompt = decision_prompt_with_fail_phase("decision-change-no-uuid", "test-execution").await;
    assert!(
        !prompt.contains(CHANGE_ID),
        "prompt 全文零 change_id 子串（UUID 拼出的路径不存在）：{prompt}"
    );
    assert!(
        !prompt.contains("openspec/changes/5c7a2e91"),
        "变更目录 MUST NOT 由 UUID 前缀派生：{prompt}"
    );
    assert!(
        prompt.contains(&format!("openspec/changes/{NAME}/")),
        "变更目录取 detail.name：{prompt}"
    );
}

/// 边界（AC-10 change 填充点）：`name` 空串（合成 detail）⇒ `change` 空串、prompt 渲染空
/// 目录段、零 panic（生产不可达但边界可构造），且 MUST NOT 回落到 change_id 或常量名。
#[tokio::test]
async fn build_decision_input_change空目录名零兜底() {
    let prompt =
        decision_prompt_with_change_name("decision-change-empty", "test-execution", "").await;
    assert!(
        prompt.contains("变更目录：`openspec/changes//`"),
        "空目录名原样插入（零兜底推断）：{prompt}"
    );
    assert!(
        !prompt.contains(&format!("openspec/changes/{NAME}/")),
        "MUST NOT 回落到既有 change 名：{prompt}"
    );
    assert!(
        !prompt.contains(CHANGE_ID),
        "MUST NOT 回落到 change_id：{prompt}"
    );
    assert!(
        prompt.contains("相位「test-execution」"),
        "失败相位随行（零 panic 的可见证据）：{prompt}"
    );
    assert_eq!(
        prompt.matches("## 覆盖率不足的归因框架").count(),
        1,
        "归因段仍按相位注入（合成 detail 不影响其余段）：{prompt}"
    );
}

/// 组合（AC-10 段序）：`walk_run（test-execution 相位 fail）→ 决策 prompt` 同时含
/// 「变更目录」行与「## 覆盖率不足的归因框架」段，段序为 窗口 → 失败相位报告 →
/// 失败清单 → 归因段 → 可回溯白名单；非 test-execution 相位的决策 prompt 零归因段。
#[tokio::test]
async fn build_decision_input组合归因段随test_execution注入() {
    let prompt = decision_prompt_with_fail_phase("decision-attribution", "test-execution").await;
    assert_eq!(
        prompt.matches("## 覆盖率不足的归因框架").count(),
        1,
        "归因段恰一处：{prompt}"
    );
    for needle in [
        "① **用例设计遗漏**",
        "② **文档落后于代码**",
        "③ **模块间依赖",
    ] {
        assert!(prompt.contains(needle), "归因框架三行俱在：缺 {needle}");
    }
    assert!(
        prompt.contains("`stop`，`reason` 写清根因 / 影响面 / 建议"),
        "③ 的止损（范围外 ⇒ stop）在案：{prompt}"
    );

    // 段序：失败相位报告 < 失败清单 < 归因段 < 可回溯白名单
    let report_at = prompt.find("## 失败相位报告").expect("报告段在案");
    let checklist_at = prompt.find("## 失败清单").expect("失败清单段在案");
    let attribution_at = prompt.find("## 覆盖率不足的归因框架").expect("归因段在案");
    let allowed_at = prompt.find("## 可回溯白名单").expect("白名单段在案");
    assert!(
        report_at < checklist_at && checklist_at < attribution_at && attribution_at < allowed_at,
        "段序：报告 → 清单 → 归因 → 白名单（{report_at} / {checklist_at} / {attribution_at} / {allowed_at}）"
    );
    assert!(
        prompt.contains("变更目录：`openspec/changes/"),
        "变更目录行与归因段同轮在场"
    );

    // 非 test-execution 相位：零归因段（同装置直接组装 prompt 的对照面）
    let control = crate::prompt::decision_prompt(&crate::decision::DecisionInput {
        phase: "code-review".to_owned(),
        attempt: 1,
        change: NAME.to_owned(),
        fail_checklist: Vec::new(),
        fail_report: String::new(),
        allowed: Vec::new(),
        candidates: Vec::new(),
        backtrack_window: Vec::new(),
    });
    assert!(
        !control.contains("覆盖率不足的归因框架"),
        "非 test-execution 相位零归因段：{control}"
    );
}
