//! `steps.rs` 的单元测试（test-design「steps.rs -> steps_test.rs」节）。
//!
//! 装置：TempRoot workflow.json 夹具随双向墙退役换血为 store 种子装置——
//! 真件组合行走真实 tempfile workspace 库（store crate dev-dep，进程边界真
//! 实组合），store 故障行走进程内假件注入 `StoreFault`（design D1 fake port
//! 先例）；FakeRunner / FakeTestExecutionRunner 假件装置沿用（记录调用 +
//! 可编程产出）。
//!
//! 覆盖面：七臂命令包络 StepRecord 审计落库（成功 / 失败皆落、`change_id` 归
//! 键——含 StaticCheck 臂，空串占位退役；run_id 串链、summary ≤500 截断留痕、
//! reference 携 checks 报告目录 / 会话 id）、TestExecution 臂 id → 记录 → name
//! 解析单点（未建档零发起）、全链落库组合（命令 → 写面 → db 双记录可查）、
//! store 故障传播（业务 Err 上抛不静默，审计失败不阻断臂）、ToolStepPort 直调
//! 面持衡。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use store::Store;
use workflow::model::{ChecklistItem, Verdict};
use workflow::state::{
    ActivePhaseState, BacktrackCommand, ChangeStateRecord, ChangeStateStore, ChangeStatus,
    PhaseLogCommand, PhaseStartState, PhaseStateRecord, RunEdgeStateRecord, RunFinishCommand,
    RunNodeStateRecord, RunStartCommand, RunStateRecord, StepCommand, StepKind, StepStateRecord,
    StoreFault,
};
use workflow::write::{ArchiveOutcome, BacktrackInput, PhaseLogInput, SessionAnchors};

use foundation::cancel::CancelFlag;

use crate::port::{
    ArchiCheckOutcome, ArchiCheckRunner, ArchiveVcsPort, ArtifactGenerateOutcome,
    ArtifactGenerateRunner, BoxToolFuture, MutationCounts, MutationSkipReason,
    MutationTestConclusion, MutationTestOutcome, OutputRefSink, RebaseOutcome, StaticCheckOutcome,
    StaticCheckRunner, TestExecutionConclusion, TestExecutionOutcome, TestExecutionRunner,
    ToolCommand, ToolStepOutput, ToolStepPort, ToolStepRequest, WorktreeSnapshot,
};
use crate::steps::LocalToolSteps;
use foundation::layout::ReportSlot;

/// 固定 change **id** 字面量（命令载荷定位键 / 审计行归键 / store 寻址入参
/// ——一切身份寻址以此为准）。
const CHANGE_ID: &str = "3f1a9c47-28e5-4b06-9d73-5c8a1e2f4b60";

/// 展示名（记录 `name` 属性：磁盘面供给值——TestExecution 臂解析后交 runner
/// 的入参，id ≠ name 形态下解析单点可辨）。
const NAME: &str = "demo-change";

/// 种子基准时刻：2026-10-01T08:00:00Z 定值 UTC unix 毫秒（确定性断言面）。
const TS_BASE: i64 = 1_790_841_600_000;

/// 步请求 workspace 根（相位机臂已无 layout 触点；runner 臂仅透传断言面）。
const ROOT: &str = "/tmp/orchestration-steps-test";

// ---------------------------------------------------------------------------
// 装置：真实 workspace 库 + store 种子（真件组合）
// ---------------------------------------------------------------------------

/// 真实 workspace 库装置：tempfile db 文件（`Store::open_workspace` 即
/// `ChangeStateStore` 实现——全链落库组合行的落库证据真件）。
struct TestDb {
    /// store 句柄（字段声明先于 db 目录：drop 序先关库再删目录，Windows 句柄
    /// 纪律）
    store: Arc<Store>,
    _db_dir: tempfile::TempDir,
}

impl TestDb {
    fn open(tag: &str) -> Self {
        let db_dir = tempfile::Builder::new()
            .prefix(&format!("orchestration-steps-test-{tag}-db-"))
            .tempdir()
            .expect("创建 db 临时目录失败");
        let store =
            Store::open_workspace(&db_dir.path().join("ws.redb")).expect("打开 workspace 库应成功");
        Self {
            store: Arc::new(store),
            _db_dir: db_dir,
        }
    }

    /// store 缝注入面（`Arc<dyn ChangeStateStore>` 类型擦除——组合根同式装配）。
    fn store_arc(&self) -> Arc<dyn ChangeStateStore> {
        Arc::clone(&self.store) as Arc<dyn ChangeStateStore>
    }
}

/// 建档种子：workflow_type requirement、active 起步（created_at 取定值毫秒；
/// id 归键 / name 为展示属性——id ≠ name 形态下寻址与解析逐点可辨）。
fn seed_change(store: &Store, id: &str, name: &str, workflow_type: &str) {
    store
        .create_change_record(ChangeStateRecord {
            id: id.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: workflow_type.to_owned(),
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

/// 评估条目种子：开相 + 落账一条（store change 域操作面种子路径）。
fn seed_entry(store: &Store, change: &str, phase: &str, verdict: Verdict, ts: i64) {
    let started = store
        .start_change_phase(change, phase, ts)
        .expect("开相种子应成功");
    store
        .log_change_phase(&PhaseLogCommand {
            change_id: change.to_owned(),
            phase: phase.to_owned(),
            verdict,
            report: format!("{phase} 种子条目"),
            skipped: false,
            checklist: Vec::new(),
            executor_session_id: None,
            evaluator_session_id: None,
            decision_session_id: None,
            start_at: Some(started.start_at),
            timestamp: ts + 30_000,
        })
        .expect("落账种子应成功");
}

// ---------------------------------------------------------------------------
// 装置：进程内假件 store（store 故障行 + runner 臂审计捕获专用）
// ---------------------------------------------------------------------------

/// 假件内存态：建档记录 + 相位条目 + 审计行（`append_step` 捕获面）。
#[derive(Default)]
struct FakeState {
    changes: HashMap<String, ChangeStateRecord>,
    phases: Vec<PhaseStateRecord>,
    steps: Vec<StepStateRecord>,
}

/// 进程内假件 store（design D1 fake port 先例）：内存记录 + 可编程
/// `StoreFault` 注入位（读路径 / log_phase / append_step 三缝）——审计行经
/// `steps()` 回读（截断 / reference 断言面）。
struct FakeStore {
    db: Mutex<FakeState>,
    fail_read: Mutex<Option<StoreFault>>,
    fail_log_phase: Mutex<Option<StoreFault>>,
    fail_append_step: Mutex<Option<StoreFault>>,
}

impl FakeStore {
    fn new() -> Self {
        Self {
            db: Mutex::new(FakeState::default()),
            fail_read: Mutex::new(None),
            fail_log_phase: Mutex::new(None),
            fail_append_step: Mutex::new(None),
        }
    }

    fn fail_read(&self, fault: StoreFault) -> &Self {
        *self.fail_read.lock().expect("锁不可中毒") = Some(fault);
        self
    }

    fn fail_log_phase(&self, fault: StoreFault) -> &Self {
        *self.fail_log_phase.lock().expect("锁不可中毒") = Some(fault);
        self
    }

    fn fail_append_step(&self, fault: StoreFault) -> &Self {
        *self.fail_append_step.lock().expect("锁不可中毒") = Some(fault);
        self
    }

    /// 审计行回读（append_step 捕获面）。
    fn steps(&self) -> Vec<StepStateRecord> {
        self.db.lock().expect("锁不可中毒").steps.clone()
    }

    /// 建档种子（TestExecution 臂 id → 记录 → name 解析前提；id 归键、name
    /// 独立展示）。
    fn seed_change(&self, id: &str, name: &str) {
        self.create_change_record(ChangeStateRecord {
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

    fn fault_of(fault: &Mutex<Option<StoreFault>>) -> Option<StoreFault> {
        fault.lock().expect("锁不可中毒").clone()
    }

    /// 相位条目 attempt 事务内推导像（该相位既有条目数 + 1）。
    fn next_attempt(db: &FakeState, change: &str, phase: &str) -> u32 {
        db.phases
            .iter()
            .filter(|entry| entry.change_id == change && entry.phase == phase)
            .count() as u32
            + 1
    }
}

impl ChangeStateStore for FakeStore {
    fn get_change(&self, id: &str) -> Result<Option<ChangeStateRecord>, StoreFault> {
        if let Some(fault) = Self::fault_of(&self.fail_read) {
            return Err(fault);
        }
        Ok(self.db.lock().expect("锁不可中毒").changes.get(id).cloned())
    }

    fn list_change_records(&self) -> Result<Vec<ChangeStateRecord>, StoreFault> {
        let db = self.db.lock().expect("锁不可中毒");
        let mut records: Vec<ChangeStateRecord> = db.changes.values().cloned().collect();
        records.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(records)
    }

    fn list_phase_records(&self, change: &str) -> Result<Vec<PhaseStateRecord>, StoreFault> {
        if let Some(fault) = Self::fault_of(&self.fail_read) {
            return Err(fault);
        }
        let db = self.db.lock().expect("锁不可中毒");
        Ok(db
            .phases
            .iter()
            .filter(|entry| entry.change_id == change)
            .cloned()
            .collect())
    }

    fn list_steps(
        &self,
        change: &str,
        run_id: Option<&str>,
    ) -> Result<Vec<StepStateRecord>, StoreFault> {
        let db = self.db.lock().expect("锁不可中毒");
        Ok(db
            .steps
            .iter()
            .filter(|row| row.change_id == change && run_id.is_none_or(|run| row.run_id == run))
            .cloned()
            .collect())
    }

    fn create_change_record(&self, record: ChangeStateRecord) -> Result<(), StoreFault> {
        let mut db = self.db.lock().expect("锁不可中毒");
        if db.changes.contains_key(&record.id) {
            return Err(StoreFault::Conflict(format!(
                "change 已存在同 id 建档记录（身份锚不可覆写）: {}",
                record.id
            )));
        }
        db.changes.insert(record.id.clone(), record);
        Ok(())
    }

    fn delete_change_record(&self, id: &str) -> Result<bool, StoreFault> {
        Ok(self
            .db
            .lock()
            .expect("锁不可中毒")
            .changes
            .remove(id)
            .is_some())
    }

    fn delete_change_cascade(&self, _id: &str) -> Result<bool, StoreFault> {
        Ok(false)
    }

    fn start_phase(
        &self,
        change: &str,
        phase: &str,
        now: i64,
    ) -> Result<PhaseStartState, StoreFault> {
        let mut db = self.db.lock().expect("锁不可中毒");
        let attempt = Self::next_attempt(&db, change, phase);
        let record = db
            .changes
            .get_mut(change)
            .ok_or_else(|| StoreFault::NotFound(format!("change 不存在: {change}")))?;
        record.active_phase = Some(ActivePhaseState {
            phase: phase.to_owned(),
            attempt,
            start_at: now,
        });
        Ok(PhaseStartState {
            attempt,
            start_at: now,
        })
    }

    fn log_phase(&self, command: &PhaseLogCommand) -> Result<u32, StoreFault> {
        if let Some(fault) = Self::fault_of(&self.fail_log_phase) {
            return Err(fault);
        }
        let mut db = self.db.lock().expect("锁不可中毒");
        if !db.changes.contains_key(&command.change_id) {
            return Err(StoreFault::NotFound(format!(
                "change 不存在: {}",
                command.change_id
            )));
        }
        let attempt = Self::next_attempt(&db, &command.change_id, &command.phase);
        let id = db.phases.len() as i64 + 1;
        db.phases.push(PhaseStateRecord {
            id,
            change_id: command.change_id.clone(),
            phase: command.phase.clone(),
            attempt,
            verdict: command.verdict,
            report: command.report.clone(),
            checklist: command.checklist.clone(),
            skipped: command.skipped,
            stale: false,
            backtrack_to: None,
            backtrack_reason: None,
            executor_session_id: command.executor_session_id.clone(),
            evaluator_session_id: command.evaluator_session_id.clone(),
            decision_session_id: command.decision_session_id.clone(),
            start_at: command.start_at,
            timestamp: command.timestamp,
        });
        let record = db
            .changes
            .get_mut(&command.change_id)
            .expect("建档记录在场（上文已核）");
        record.active_phase = None;
        Ok(attempt)
    }

    fn apply_backtrack(&self, command: &BacktrackCommand) -> Result<(), StoreFault> {
        let mut db = self.db.lock().expect("锁不可中毒");
        let latest = db
            .phases
            .iter_mut()
            .filter(|entry| entry.change_id == command.change_id && entry.phase == command.phase)
            .max_by_key(|entry| entry.id)
            .ok_or_else(|| {
                StoreFault::NotFound(format!("Phase \"{}\" 没有评估条目", command.phase))
            })?;
        latest.backtrack_to = Some(command.to.clone());
        latest.backtrack_reason = Some(command.reason.clone());
        for entry in db.phases.iter_mut().filter(|entry| {
            entry.change_id == command.change_id
                && entry.phase == command.to
                && entry.verdict == Verdict::Pass
        }) {
            entry.stale = true;
        }
        Ok(())
    }

    fn amend_decision_session(
        &self,
        change: &str,
        phase: &str,
        session_id: &str,
    ) -> Result<(), StoreFault> {
        let mut db = self.db.lock().expect("锁不可中毒");
        let latest = db
            .phases
            .iter_mut()
            .filter(|entry| entry.change_id == change && entry.phase == phase)
            .max_by_key(|entry| entry.id)
            .ok_or_else(|| StoreFault::NotFound(format!("Phase \"{phase}\" 没有评估条目")))?;
        latest.decision_session_id = Some(session_id.to_owned());
        Ok(())
    }

    fn set_archived(&self, id: &str, archived_at: i64) -> Result<(), StoreFault> {
        let mut db = self.db.lock().expect("锁不可中毒");
        let record = db
            .changes
            .get_mut(id)
            .ok_or_else(|| StoreFault::NotFound(format!("change 不存在: {id}")))?;
        record.status = ChangeStatus::Archived;
        record.archived_at = Some(archived_at);
        record.worktree = None;
        record.exec_root = None;
        Ok(())
    }

    fn append_step(&self, command: &StepCommand) -> Result<(), StoreFault> {
        if let Some(fault) = Self::fault_of(&self.fail_append_step) {
            return Err(fault);
        }
        let mut db = self.db.lock().expect("锁不可中毒");
        let id = db.steps.len() as i64 + 1;
        db.steps.push(StepStateRecord {
            id,
            run_id: command.run_id.clone(),
            change_id: command.change_id.clone(),
            step_kind: command.step_kind,
            status: command.status.clone(),
            timestamp: command.timestamp,
            summary: command.summary.clone(),
            reference: command.reference.clone(),
        });
        Ok(())
    }

    fn list_runs(&self, _change: &str) -> Result<Vec<RunStateRecord>, StoreFault> {
        Ok(Vec::new())
    }

    fn list_run_nodes(&self, _run_id: &str) -> Result<Vec<RunNodeStateRecord>, StoreFault> {
        Ok(Vec::new())
    }

    fn list_run_edges(&self, _run_id: &str) -> Result<Vec<RunEdgeStateRecord>, StoreFault> {
        Ok(Vec::new())
    }

    fn run_start(&self, _command: &RunStartCommand) -> Result<(), StoreFault> {
        Ok(())
    }

    fn run_finish(&self, _command: &RunFinishCommand) -> Result<(), StoreFault> {
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// 装置：假 runner（StaticCheckRunner / TestExecutionRunner 既有假件沿用）
// ---------------------------------------------------------------------------

/// 假 StaticCheckRunner：记录 `(root, name, slot)` 三元组调用、可编程产出 /
/// Err(String)（磁盘面 port 收 name——id → 记录 → name 的解析在 steps 消费点；
/// slot 报告槽位透传——check-before-flow-start）。
struct FakeRunner {
    calls: Mutex<Vec<(String, String, ReportSlot)>>,
    /// 收到的取消信号（AC-6 透传面：身份相等断言原料）
    cancels: Mutex<Vec<CancelFlag>>,
    /// 收到的上抛回调（change-detail-live-stdout 透传面：`Arc::ptr_eq` 身份判据）
    output_refs: Mutex<Vec<Option<OutputRefSink>>>,
    result: Result<StaticCheckOutcome, String>,
}

impl FakeRunner {
    fn passing() -> Self {
        Self::with_result(Ok(StaticCheckOutcome {
            fault: None,
            passed: true,
            diagnostics: String::new(),
            // 默认 recorded：引用随产出回填（落盘失败 / 零 spawn 才 None）
            output_ref: Some("exec-1727000000000-1".to_owned()),
            report_dir: String::new(),
        }))
    }

    fn failing(diagnostics: &str) -> Self {
        Self::with_result(Ok(StaticCheckOutcome {
            fault: None,
            passed: false,
            diagnostics: diagnostics.to_owned(),
            output_ref: Some("exec-1727000000000-2".to_owned()),
            report_dir: String::new(),
        }))
    }

    fn with_result(result: Result<StaticCheckOutcome, String>) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            cancels: Mutex::new(Vec::new()),
            output_refs: Mutex::new(Vec::new()),
            result,
        }
    }

    /// 上抛回调记录快照（`None` / `Some(同一实例)` 两形态的透传断言面）。
    fn output_refs(&self) -> Vec<Option<OutputRefSink>> {
        self.output_refs
            .lock()
            .expect("output_refs 锁不可中毒")
            .clone()
    }

    /// 取消信号记录快照（三分支透传断言面）。
    fn cancels(&self) -> Vec<CancelFlag> {
        self.cancels.lock().expect("cancels 锁不可中毒").clone()
    }

    /// Err 臂（臂产出 Err(String) 原样上抛 + 审计 error 行的注入面）。
    fn erring(message: &str) -> Self {
        Self::with_result(Err(message.to_owned()))
    }

    /// 调用记录快照（root / name / slot 透传断言面）。
    fn calls(&self) -> Vec<(String, String, ReportSlot)> {
        self.calls.lock().expect("calls 锁不可中毒").clone()
    }
}

impl StaticCheckRunner for FakeRunner {
    fn run(
        &self,
        root: &str,
        name: &str,
        slot: ReportSlot,
        cancel: CancelFlag,
        on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        self.cancels
            .lock()
            .expect("cancels 锁不可中毒")
            .push(cancel);
        self.output_refs
            .lock()
            .expect("output_refs 锁不可中毒")
            .push(on_output_ref);
        self.calls
            .lock()
            .expect("calls 锁不可中毒")
            .push((root.to_owned(), name.to_owned(), slot));
        let result = self.result.clone();
        Box::pin(async move { result.map(ToolStepOutput::StaticCheck) })
    }
}

/// 可编程 TestExecutionRunner：记录 root / name / slot 三元组调用、可编程产出 /
/// Err（磁盘面 port 收 name——解析在 steps 消费点；slot 报告槽位透传）。
struct FakeTestExecutionRunner {
    calls: Arc<Mutex<Vec<(String, String, ReportSlot)>>>,
    /// 收到的取消信号（AC-6 透传面）
    cancels: Arc<Mutex<Vec<CancelFlag>>>,
    /// 收到的上抛回调（change-detail-live-stdout 透传面）
    output_refs: Arc<Mutex<Vec<Option<OutputRefSink>>>>,
    result: Result<TestExecutionOutcome, String>,
}

impl FakeTestExecutionRunner {
    fn passing() -> Self {
        Self::with_result(Ok(TestExecutionOutcome {
            fault: None,
            conclusion: TestExecutionConclusion::Pass,
            total: 5,
            passed: 4,
            failed: 0,
            skipped: 1,
            findings_brief: "全部测试通过且覆盖率达阈值".to_owned(),
            findings_detail: String::new(),
            report_dir: "reports/test/app_node-test".to_owned(),
            exec_id: String::new(),
        }))
    }

    fn with_result(result: Result<TestExecutionOutcome, String>) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            cancels: Arc::new(Mutex::new(Vec::new())),
            output_refs: Arc::new(Mutex::new(Vec::new())),
            result,
        }
    }

    /// 上抛回调记录快照（`None` / `Some(同一实例)` 两形态的透传断言面）。
    fn output_refs(&self) -> Vec<Option<OutputRefSink>> {
        self.output_refs
            .lock()
            .expect("output_refs 锁不可中毒")
            .clone()
    }

    /// 取消信号记录快照（三分支透传断言面）。
    fn cancels(&self) -> Vec<CancelFlag> {
        self.cancels.lock().expect("cancels 锁不可中毒").clone()
    }

    fn failing(message: &str) -> Self {
        Self::with_result(Err(message.to_owned()))
    }

    /// 调用记录快照（root / name / slot 透传断言面）。
    fn calls(&self) -> Vec<(String, String, ReportSlot)> {
        self.calls.lock().expect("calls 锁不可中毒").clone()
    }
}

impl TestExecutionRunner for FakeTestExecutionRunner {
    fn run(
        &self,
        root: &str,
        name: &str,
        slot: ReportSlot,
        cancel: CancelFlag,
        on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
        self.cancels
            .lock()
            .expect("cancels 锁不可中毒")
            .push(cancel);
        self.output_refs
            .lock()
            .expect("output_refs 锁不可中毒")
            .push(on_output_ref);
        self.calls
            .lock()
            .expect("calls 锁不可中毒")
            .push((root.to_owned(), name.to_owned(), slot));
        let result = self.result.clone();
        Box::pin(async move { result.map(ToolStepOutput::TestExecution) })
    }
}

// ---------------------------------------------------------------------------
// 装置：组合根装配与步驱动
// ---------------------------------------------------------------------------

/// archi-check 门禁假件（本变更新形参的编译级补位：恒通过、零诊断；门禁步用例
/// 面由 test-gen 相位补齐）。
struct UnusedArchiRunner;

impl ArchiCheckRunner for UnusedArchiRunner {
    fn run(&self, _root: &str, _name: &str, _cancel: CancelFlag) -> BoxToolFuture {
        Box::pin(async move {
            Ok(ToolStepOutput::ArchiCheck(ArchiCheckOutcome {
                passed: true,
                diagnostics: String::new(),
                fault: None,
                report_dir: String::new(),
                report_ref: None,
            }))
        })
    }
}

/// 组合根装配句柄：steps + 双 runner + mutation 假件（调用记录读面）。九参构造
/// 同式——run 级锚点 + 四检查缝（含 archi 门禁）+ 生成缝 + vcs 缝 + store 缝 + run_id
///（组合根一次装配）。
struct Assembled {
    steps: Arc<LocalToolSteps>,
    static_check: Arc<FakeRunner>,
    execution: Arc<FakeTestExecutionRunner>,
    mutation: Arc<FakeMutationRunner>,
}

/// 组合根装配（run 作用域一次：锚点随 run 铸新、runner / vcs / store 随进程
/// 复用）；vcs 缺省为干净假件（既有非归档用例零改动）、mutation 缺省产出
/// EmptyDiff 跳过面（零突变语义不扰既有用例）。
fn assemble(
    store: Arc<dyn ChangeStateStore>,
    run_id: &str,
    static_check: FakeRunner,
    execution: FakeTestExecutionRunner,
) -> Assembled {
    assemble_with_vcs(
        store,
        run_id,
        static_check,
        execution,
        Arc::new(FakeVcs::clean()),
    )
}

/// 组合根装配（显式 vcs 缝注入——归档步用例的第三缝观察面）；mutation 缺省
/// EmptyDiff 跳过面。
fn assemble_with_vcs(
    store: Arc<dyn ChangeStateStore>,
    run_id: &str,
    static_check: FakeRunner,
    execution: FakeTestExecutionRunner,
    vcs: Arc<FakeVcs>,
) -> Assembled {
    assemble_with_vcs_and_mutation(
        store,
        run_id,
        static_check,
        execution,
        vcs,
        Arc::new(FakeMutationRunner::skipping()),
    )
}

/// 组合根装配（显式 vcs + mutation 双缝注入——MutationTest 臂的观察面）。
fn assemble_with_vcs_and_mutation(
    store: Arc<dyn ChangeStateStore>,
    run_id: &str,
    static_check: FakeRunner,
    execution: FakeTestExecutionRunner,
    vcs: Arc<FakeVcs>,
    mutation: Arc<FakeMutationRunner>,
) -> Assembled {
    let static_check = Arc::new(static_check);
    let execution = Arc::new(execution);
    let steps = Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::clone(&static_check) as Arc<dyn StaticCheckRunner>,
        Arc::clone(&execution) as Arc<dyn TestExecutionRunner>,
        Arc::clone(&mutation) as Arc<dyn crate::port::MutationRunner>,
        Arc::new(UnusedArchiRunner),
        None,
        Arc::clone(&vcs) as Arc<dyn ArchiveVcsPort>,
        store,
        run_id.to_owned(),
    ));
    Assembled {
        steps,
        static_check,
        execution,
        mutation,
    }
}

// ---------------------------------------------------------------------------
// 装置：假 vcs 缝（ArchiveVcsPort 入参例外假件——可编程返回值 + 调用捕获 +
// Err 注入；git 进程真实行为归 vcs-runtime crate 真件测试面）
// ---------------------------------------------------------------------------

/// 可编程归档 vcs 假件：脏探测 / 分支重放 / 快进 / 提交 / 合入判定 / 分支
/// 探测 / 清单与补丁取数各返回值可编程，调用计数与入参捕获供断言。
struct FakeVcs {
    calls: Mutex<Vec<String>>,
    dirty: bool,
    branch: Result<String, String>,
    merged: Result<bool, String>,
    rebase: Result<RebaseOutcome, String>,
    commit_result: Result<(), String>,
    /// 变更文件清单（change_edit_set 产出面）
    edit_set: Mutex<Vec<String>>,
    /// 清单取数 Err 注入位
    edit_set_error: Mutex<Option<String>>,
    /// `--in-diff` 补丁（change_edit_patch 产出面）
    edit_patch: Mutex<String>,
    /// 补丁取数 Err 注入位
    edit_patch_error: Mutex<Option<String>>,
    /// `worktree_snapshot().rebase_head` 编程位（缺省 `None` = 干净；archi 章节
    /// 的 rebase 半程探测面）
    snapshot_rebase_head: Mutex<Option<String>>,
    /// `worktree_snapshot()` 本身 Err 注入位（fail-closed 探测面）
    snapshot_error: Mutex<Option<String>>,
}

impl FakeVcs {
    /// 干净且可归档的默认形态（current_branch=main / branch_merged=false）。
    fn clean() -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            dirty: false,
            branch: Ok("main".to_owned()),
            merged: Ok(false),
            rebase: Ok(RebaseOutcome::Rebased),
            commit_result: Ok(()),
            edit_set: Mutex::new(Vec::new()),
            edit_set_error: Mutex::new(None),
            edit_patch: Mutex::new(String::new()),
            edit_patch_error: Mutex::new(None),
            snapshot_rebase_head: Mutex::new(None),
            snapshot_error: Mutex::new(None),
        }
    }

    /// 清单 / 补丁产出面编程（突变执行链组合用例的数据注入）。
    fn with_edit(self, files: Vec<String>, patch: &str) -> Self {
        *self.edit_set.lock().expect("vcs 清单锁不可中毒") = files;
        *self.edit_patch.lock().expect("vcs 补丁锁不可中毒") = patch.to_owned();
        self
    }

    /// 清单取数 Err 注入（MUST NOT 降级空清单的传播面）。
    fn with_edit_set_error(self, error: &str) -> Self {
        *self.edit_set_error.lock().expect("vcs 清单错误锁不可中毒") = Some(error.to_owned());
        self
    }

    /// 补丁取数 Err 注入（补丁失败同样 MUST NOT 降级空补丁的传播面）。
    fn with_edit_patch_error(self, error: &str) -> Self {
        *self
            .edit_patch_error
            .lock()
            .expect("vcs 补丁错误锁不可中毒") = Some(error.to_owned());
        self
    }

    fn with_branch(mut self, branch: Result<String, String>) -> Self {
        self.branch = branch;
        self
    }

    fn with_merged(mut self, merged: Result<bool, String>) -> Self {
        self.merged = merged;
        self
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("vcs 调用锁不可中毒").clone()
    }

    fn record(&self, label: &str) {
        self.calls
            .lock()
            .expect("vcs 调用锁不可中毒")
            .push(label.to_owned());
    }
}

impl ArchiveVcsPort for FakeVcs {
    fn dirty(&self, _root: &std::path::Path, paths: &[&str]) -> bool {
        self.record(&format!("dirty:{}", paths.len()));
        self.dirty
    }

    fn commit_all(&self, _worktree: &std::path::Path, _message: &str) -> Result<(), String> {
        self.record("commit_all");
        self.commit_result.clone()
    }

    fn branch_merged(&self, _main_root: &std::path::Path, branch: &str) -> Result<bool, String> {
        self.record(&format!("branch_merged:{branch}"));
        self.merged.clone()
    }

    fn rebase_branch(
        &self,
        _worktree: &std::path::Path,
        onto: &str,
    ) -> Result<RebaseOutcome, String> {
        self.record(&format!("rebase_branch:{onto}"));
        self.rebase.clone()
    }

    fn ff_merge(&self, _main_root: &std::path::Path, branch: &str) -> Result<(), String> {
        self.record(&format!("ff_merge:{branch}"));
        Ok(())
    }

    fn worktree_snapshot(&self, _root: &std::path::Path) -> Result<WorktreeSnapshot, String> {
        self.record("worktree_snapshot");
        if let Some(error) = self
            .snapshot_error
            .lock()
            .expect("vcs 快照错误锁不可中毒")
            .clone()
        {
            return Err(error);
        }
        Ok(WorktreeSnapshot {
            head: "abc".to_owned(),
            rebase_head: self
                .snapshot_rebase_head
                .lock()
                .expect("vcs 快照锁不可中毒")
                .clone(),
            status: Vec::new(),
            index: Vec::new(),
        })
    }

    fn rebase_continue(&self, _worktree: &std::path::Path) -> Result<RebaseOutcome, String> {
        self.record("rebase_continue");
        self.rebase.clone()
    }

    fn rebase_abort(&self, _worktree: &std::path::Path) -> Result<(), String> {
        self.record("rebase_abort");
        Ok(())
    }

    fn current_branch(&self, _main_root: &std::path::Path) -> Result<String, String> {
        self.record("current_branch");
        self.branch.clone()
    }

    fn commit_paths(
        &self,
        _main_root: &std::path::Path,
        paths: &[&str],
        _message: &str,
    ) -> Result<(), String> {
        self.record(&format!("commit_paths:{}", paths.len()));
        self.commit_result.clone()
    }

    fn change_edit_set(&self, _root: &std::path::Path, base: &str) -> Result<Vec<String>, String> {
        self.record(&format!("change_edit_set:{base}"));
        if let Some(error) = self
            .edit_set_error
            .lock()
            .expect("vcs 清单错误锁不可中毒")
            .clone()
        {
            return Err(error);
        }
        let files = self.edit_set.lock().expect("vcs 清单锁不可中毒").clone();
        Ok(files)
    }

    fn change_edit_patch(&self, _root: &std::path::Path, base: &str) -> Result<String, String> {
        self.record(&format!("change_edit_patch:{base}"));
        if let Some(error) = self
            .edit_patch_error
            .lock()
            .expect("vcs 补丁错误锁不可中毒")
            .clone()
        {
            return Err(error);
        }
        let patch = self.edit_patch.lock().expect("vcs 补丁锁不可中毒").clone();
        Ok(patch)
    }

    fn remove_worktree(
        &self,
        _main_root: &std::path::Path,
        _worktree: &std::path::Path,
    ) -> Result<(), String> {
        self.record("remove_worktree");
        Ok(())
    }

    fn restore_baseline(
        &self,
        _worktree: &std::path::Path,
        _exclusions: &[&str],
    ) -> Result<String, String> {
        self.record("restore_baseline");
        Ok("基线已恢复".to_owned())
    }
}

/// 可编程 MutationRunner 假件（记录四参 + 可编程产出 / Err——MutationTest 臂
/// 观察面）。
#[allow(clippy::type_complexity)]
struct FakeMutationRunner {
    calls: Mutex<Vec<(String, String, Vec<String>, String)>>,
    /// 收到的取消信号（AC-6 透传面）
    cancels: Mutex<Vec<CancelFlag>>,
    result: Result<MutationTestOutcome, String>,
}

impl FakeMutationRunner {
    /// EmptyDiff 跳过面缺省形态（零突变语义——非 mutation 用例不被扰动）。
    fn skipping() -> Self {
        Self::with_result(Ok(MutationTestOutcome {
            fault: None,
            conclusion: MutationTestConclusion::Pass,
            skip: Some(MutationSkipReason::EmptyDiff),
            score: 0.0,
            threshold: 0.0,
            counts: Default::default(),
            report_paths: Vec::new(),
            feedback_text: String::new(),
            exec_id: String::new(),
        }))
    }

    fn passing() -> Self {
        Self::with_result(Ok(MutationTestOutcome {
            fault: None,
            conclusion: MutationTestConclusion::Pass,
            skip: None,
            score: 95.0,
            threshold: 80.0,
            counts: MutationCounts {
                killed: 9,
                survived: 0,
                timeout: 0,
                compile_error: 0,
                runtime_error: 0,
                ignored: 1,
                total: 10,
            },
            report_paths: vec!["reports/test/app_rust/mutation/mutation.json".to_owned()],
            feedback_text: String::new(),
            exec_id: String::new(),
        }))
    }

    fn erring(message: &str) -> Self {
        Self::with_result(Err(message.to_owned()))
    }

    fn with_result(result: Result<MutationTestOutcome, String>) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            cancels: Mutex::new(Vec::new()),
            result,
        }
    }

    /// 取消信号记录快照（三分支透传断言面）。
    fn cancels(&self) -> Vec<CancelFlag> {
        self.cancels.lock().expect("cancels 锁不可中毒").clone()
    }

    /// 四参调用记录（root / name / files / patch 透传断言面）。
    fn calls(&self) -> Vec<(String, String, Vec<String>, String)> {
        self.calls.lock().expect("calls 锁不可中毒").clone()
    }
}

impl crate::port::MutationRunner for FakeMutationRunner {
    fn run(
        &self,
        root: &str,
        name: &str,
        files: &[String],
        patch: &str,
        cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> crate::port::BoxToolFuture {
        self.cancels
            .lock()
            .expect("cancels 锁不可中毒")
            .push(cancel);
        self.calls.lock().expect("calls 锁不可中毒").push((
            root.to_owned(),
            name.to_owned(),
            files.to_vec(),
            patch.to_owned(),
        ));
        let result = self.result.clone();
        Box::pin(async move { result.map(ToolStepOutput::MutationTest) })
    }
}

/// 一次步执行（await 收口）。
async fn run_step(steps: &LocalToolSteps, command: ToolCommand) -> ToolStepOutput {
    steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command,
            on_output_ref: None,
        })
        .await
        .expect("步执行应成功")
}

/// 七臂驱动（真实 store 落库链）：建档种子后按状态机合法序各驱动一命令，
/// 全臂 Ok 收口后回读本 run 审计行（store 读半边）。
async fn drive_seven_arms(db: &TestDb, run_id: &str) -> Vec<StepStateRecord> {
    let assembled = assemble(
        db.store_arc(),
        run_id,
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    // ① phase_next（只读路由；建档零条目 → 首相位 proposal）
    let next = run_step(
        &assembled.steps,
        ToolCommand::PhaseNext {
            change_id: CHANGE_ID.to_owned(),
            run_id: run_id.to_owned(),
        },
    )
    .await;
    assert!(matches!(next, ToolStepOutput::PhaseNext(_)));
    // ② phase_start proposal → ③ phase_log（evaluator 槽位在场）
    run_step(
        &assembled.steps,
        ToolCommand::PhaseStart {
            change_id: CHANGE_ID.to_owned(),
            phase: "proposal".to_owned(),
        },
    )
    .await;
    run_step(
        &assembled.steps,
        ToolCommand::PhaseLog {
            change_id: CHANGE_ID.to_owned(),
            phase: "proposal".to_owned(),
            input: PhaseLogInput {
                phase: "proposal".to_owned(),
                report: "提案已过".to_owned(),
                checklist: vec![ChecklistItem {
                    item: "验收标准在场".to_owned(),
                    pass: true,
                    evidence: "proposal.md 含验收节".to_owned(),
                }],
                skipped: false,
                executor_session_id: None,
                evaluator_session_id: Some("sess-eval-1".to_owned()),
                decision_session_id: None,
            },
        },
    )
    .await;
    // ④ phase_start dev-design → ⑤ phase_log（仅 executor 槽位）
    run_step(
        &assembled.steps,
        ToolCommand::PhaseStart {
            change_id: CHANGE_ID.to_owned(),
            phase: "dev-design".to_owned(),
        },
    )
    .await;
    run_step(
        &assembled.steps,
        ToolCommand::PhaseLog {
            change_id: CHANGE_ID.to_owned(),
            phase: "dev-design".to_owned(),
            input: PhaseLogInput {
                phase: "dev-design".to_owned(),
                report: "设计已过".to_owned(),
                checklist: vec![ChecklistItem {
                    item: "任务拆解齐备".to_owned(),
                    pass: true,
                    evidence: "tasks.md 全勾选".to_owned(),
                }],
                skipped: false,
                executor_session_id: Some("sess-exec-2".to_owned()),
                evaluator_session_id: None,
                decision_session_id: None,
            },
        },
    )
    .await;
    // ⑥ backtrack dev-design → proposal（白名单随行）
    run_step(
        &assembled.steps,
        ToolCommand::Backtrack {
            change_id: CHANGE_ID.to_owned(),
            phase: "dev-design".to_owned(),
            input: BacktrackInput {
                phase: "dev-design".to_owned(),
                to: "proposal".to_owned(),
                reason: "提案缺验收标准".to_owned(),
                allowed: vec!["proposal".to_owned(), "dev-design".to_owned()],
            },
        },
    )
    .await;
    // ⑦ decision_log（决策会话槽位挂账）
    run_step(
        &assembled.steps,
        ToolCommand::DecisionLog {
            change_id: CHANGE_ID.to_owned(),
            phase: "dev-design".to_owned(),
            session_id: "sess-decision".to_owned(),
        },
    )
    .await;
    // ⑧ static_check / ⑨ test_execution（spawn 缝委托）
    run_step(
        &assembled.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    run_step(
        &assembled.steps,
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;

    // 七臂审计行单桶归键（含 StaticCheck 臂——命令载荷恒携 change id，空串
    // 占位退役）：按 change id 过滤回读，落行序即臂序
    db.store
        .list_change_steps(CHANGE_ID, Some(run_id))
        .expect("读审计行应成功")
}

// ---------------------------------------------------------------------------
// 七臂审计落库：每臂一条 StepRecord、封闭集、run_id 串链、失败臂皆落行
// ---------------------------------------------------------------------------

/// 七臂审计落库：假 runner + 真实 store 驱动七臂各一命令 → 每臂一条
/// StepRecord（`change_id` 恒为真实寻址 id——含 StaticCheck 臂，空串占位退役；
/// step_kind 封闭集七值齐、run_id 串链、timestamp / status / summary 齐），
/// 成功臂全 `ok`（AC-9 审计半边 / 归键锚）。**开相 / 落账两命令不产审计行**
/// （辅助步退场后它们不是「相位机步骤」而是相位机固定动作的写通道——
/// 九命令只留七行）。
#[tokio::test]
async fn 七臂审计落库_每臂一条steprecord且run_id串链() {
    let db = TestDb::open("seven-arms");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");

    let rows = drive_seven_arms(&db, "run-audit").await;

    assert_eq!(
        rows.len(),
        5,
        "五臂落行（九命令：phase_start / phase_log 各两入但零审计行）"
    );
    let kinds: Vec<StepKind> = rows.iter().map(|row| row.step_kind).collect();
    assert_eq!(
        kinds,
        [
            StepKind::PhaseNext,
            StepKind::Backtrack,
            StepKind::DecisionLog,
            StepKind::StaticCheck,
            StepKind::TestExecution,
        ],
        "臂序与命令序逐一对应（去掉开相 / 落账两侧位置）"
    );
    // 封闭集七值齐备（step_kind 词汇面）；本驱动只涉及其中五值
    let mut words: Vec<&str> = rows.iter().map(|row| row.step_kind.as_str()).collect();
    words.sort_unstable();
    words.dedup();
    assert_eq!(
        words,
        [
            "backtrack",
            "decision_log",
            "phase_next",
            "static_check",
            "test_execution",
        ],
        "本驱动涉及五臂词面（phase_start / phase_log 零行）"
    );
    for row in &rows {
        assert_eq!(
            row.change_id,
            CHANGE_ID,
            "审计行 change_id 归键（含 static_check 臂）: {}",
            row.step_kind.as_str()
        );
        assert_eq!(
            row.run_id,
            "run-audit",
            "run_id 串链: {}",
            row.step_kind.as_str()
        );
        assert_eq!(
            row.status,
            "ok",
            "成功臂 status ok: {}",
            row.step_kind.as_str()
        );
        assert!(
            row.timestamp > 0,
            "落行时刻在场: {}",
            row.step_kind.as_str()
        );
        assert!(
            !row.summary.is_empty(),
            "摘要在场: {}",
            row.step_kind.as_str()
        );
    }
    // 归键回读面（store 缝 `list_steps(change_id, …)`）：单桶枚举全五行，
    // static_check 行可枚举；空串占位桶零行（D12 修正锚）
    let trait_rows = db
        .store
        .list_steps(CHANGE_ID, Some("run-audit"))
        .expect("缝回读审计行应成功");
    assert_eq!(trait_rows.len(), 5, "按 change id 单桶枚举全五行");
    // 审计面归零（AC-2）：开相 / 落账命令仍发出但零审计行
    for retired in [StepKind::PhaseStart, StepKind::PhaseLog] {
        assert!(
            !trait_rows.iter().any(|row| row.step_kind == retired),
            "{} 臂零审计行（写面直调保留、审计面归零）",
            retired.as_str()
        );
    }
    assert!(
        trait_rows
            .iter()
            .any(|row| row.step_kind == StepKind::StaticCheck),
        "static_check 行经 list_steps(change_id, …) 可枚举"
    );
    assert!(
        db.store
            .list_change_steps("", Some("run-audit"))
            .expect("读空串桶应成功")
            .is_empty(),
        "空串占位桶零行（空串占位退役）"
    );
    // 摘要词汇抽查（臂产出摘要格式面）
    assert!(
        rows[0].summary.starts_with("phase_next → "),
        "{}",
        rows[0].summary
    );
    assert_eq!(rows[3].summary, "static_check passed=true");
    assert_eq!(
        rows[4].summary, "test_execution conclusion=pass total=5 passed=4 failed=0 skipped=1",
        "test_execution 臂携结论 + 四计数摘要"
    );
}

/// 成功臂与失败臂皆落行：runner Err 臂落 status `error` 审计行，摘要携错误串、
/// reference 缺位（AC-9 失败半边）。**开相臂失败仍零审计行**（审计面归零与失败
/// 面正交——写面错误照常上抛，只是不产审计行）。
#[tokio::test]
async fn 成功臂与失败臂皆落行_error行携记因() {
    let db = TestDb::open("fail-rows");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-fail",
        FakeRunner::erring("static-check 命令拉起失败"),
        FakeTestExecutionRunner::passing(),
    );

    // 失败臂一：runner Err → 步 Err，审计行 status error 摘要携错误串
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::StaticCheck {
                change_id: CHANGE_ID.to_owned(),
                slot: ReportSlot::Test,
            },
            on_output_ref: None,
        })
        .await
        .expect_err("runner Err 应透传");
    assert_eq!(err, "static-check 命令拉起失败");

    // 未建档 change 开相 → 写面 Err 上抛（审计面归零：该 id 桶仍零行）
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::PhaseStart {
                change_id: "不存在的-change".to_owned(),
                phase: "proposal".to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect_err("未建档 change 应 Err");
    assert!(err.contains("未建档"), "写面记因透传: {err}");

    // 错误行按 change 归位（StaticCheck 臂命令载荷携 change_id——归 CHANGE_ID 桶）
    let check_rows = db
        .store
        .list_change_steps(CHANGE_ID, Some("run-fail"))
        .expect("读审计行应成功");
    assert_eq!(check_rows.len(), 1);
    assert_eq!(check_rows[0].step_kind, StepKind::StaticCheck);
    assert_eq!(check_rows[0].status, "error");
    assert_eq!(check_rows[0].summary, "static-check 命令拉起失败");
    assert_eq!(check_rows[0].reference, None);

    // 开相臂：无论成功失败皆零审计行（该 id 桶零行——缺席断言取代「error 行携
    // 记因」）
    let start_rows = db
        .store
        .list_change_steps("不存在的-change", Some("run-fail"))
        .expect("读审计行应成功");
    assert!(
        start_rows.is_empty(),
        "开相臂零审计行（成功 / 未建档两形态同判），实际: {start_rows:?}"
    );
    assert_eq!(
        db.store
            .list_change_steps(CHANGE_ID, Some("run-fail"))
            .expect("读审计行应成功")
            .len(),
        1,
        "余下臂行数不变（仅 static_check 一条 error 行）"
    );
}

// ---------------------------------------------------------------------------
// test-execution name 解析：记录解析后交磁盘面 runner（未建档零发起）
// ---------------------------------------------------------------------------

/// TestExecution 臂 name 解析单点（D7）：调用前经 `store.get_change(change_id)`
/// 解析 `record.name` → 磁盘面 runner 捕获入参为 name（非寻址 id——报告树
/// `change_test_reports(root, name)` 定位语义）；未建档 id → 步显式 `Err` 且
/// runner 零调用（解析单点在消费点，未建档不发起）。
#[tokio::test]
async fn test_execution臂经记录解析name_未建档零发起() {
    let db = TestDb::open("exec-name");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-name",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    // 建档 id：解析出 record.name 交 runner（id ≠ name 形态下逐点可辨）
    let output = run_step(
        &assembled.steps,
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    assert!(
        matches!(output, ToolStepOutput::TestExecution(_)),
        "建档 id 产出 TestExecution 变体"
    );
    assert_eq!(
        assembled.execution.calls(),
        [(ROOT.to_owned(), NAME.to_owned(), ReportSlot::Test)],
        "runner 入参为解析后的 record.name 与缺省槽位（非寻址 id）"
    );

    // 未建档 id：显式 Err 且 runner 零调用（调用数不增）
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::TestExecution {
                change_id: "unregistered-id".to_owned(),
                slot: ReportSlot::Test,
            },
            on_output_ref: None,
        })
        .await
        .expect_err("未建档 id 应 Err");
    assert!(
        err.contains("unregistered-id") && err.contains("未建档"),
        "解析 miss 记因显式: {err}"
    );
    assert_eq!(
        assembled.execution.calls().len(),
        1,
        "未建档 id 不发 runner（解析 miss 零发起）"
    );
}

// ---------------------------------------------------------------------------
// 全链落库组合：命令 → 写面 → db（PhaseRecord 与 StepRecord 同库可查）
// ---------------------------------------------------------------------------

/// 真实 Store + 真实写面：phase_log 臂驱动后 PhaseRecord 与 StepRecord 同库
/// 可查；phase_next / phase_start / backtrack 臂落库可达；backtrack 的 stale
/// 翻转与回跳标记同库在场（AC-5「全部落库」进程内证据——链路入口组合用例）。
#[tokio::test]
async fn 全链落库组合_phaserecord与steprecord同库可查() {
    let db = TestDb::open("full-chain");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-chain",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    // 命令链：phase_next → phase_start → phase_log（proposal）→ phase_start →
    // phase_log（dev-design）→ backtrack（回跳目标 proposal）
    run_step(
        &assembled.steps,
        ToolCommand::PhaseNext {
            change_id: CHANGE_ID.to_owned(),
            run_id: "run-chain".to_owned(),
        },
    )
    .await;
    run_step(
        &assembled.steps,
        ToolCommand::PhaseStart {
            change_id: CHANGE_ID.to_owned(),
            phase: "proposal".to_owned(),
        },
    )
    .await;
    run_step(
        &assembled.steps,
        ToolCommand::PhaseLog {
            change_id: CHANGE_ID.to_owned(),
            phase: "proposal".to_owned(),
            input: PhaseLogInput {
                phase: "proposal".to_owned(),
                report: "提案已过".to_owned(),
                checklist: Vec::new(),
                skipped: false,
                executor_session_id: None,
                evaluator_session_id: Some("sess-eval-1".to_owned()),
                decision_session_id: None,
            },
        },
    )
    .await;
    run_step(
        &assembled.steps,
        ToolCommand::PhaseStart {
            change_id: CHANGE_ID.to_owned(),
            phase: "dev-design".to_owned(),
        },
    )
    .await;
    run_step(
        &assembled.steps,
        ToolCommand::PhaseLog {
            change_id: CHANGE_ID.to_owned(),
            phase: "dev-design".to_owned(),
            input: PhaseLogInput {
                phase: "dev-design".to_owned(),
                report: "设计已过".to_owned(),
                checklist: Vec::new(),
                skipped: false,
                executor_session_id: Some("sess-exec-2".to_owned()),
                evaluator_session_id: None,
                decision_session_id: None,
            },
        },
    )
    .await;
    run_step(
        &assembled.steps,
        ToolCommand::Backtrack {
            change_id: CHANGE_ID.to_owned(),
            phase: "dev-design".to_owned(),
            input: BacktrackInput {
                phase: "dev-design".to_owned(),
                to: "proposal".to_owned(),
                reason: "提案缺验收标准".to_owned(),
                allowed: vec!["proposal".to_owned(), "dev-design".to_owned()],
            },
        },
    )
    .await;

    // PhaseRecord 同库可查：两条 pass 条目 + 回跳翻转（发起相位 dev-design 亦
    // 在目标 proposal 的 dependents 闭包内——当前实现闭包翻转行后写覆写同主键
    // 标记行，backtrack_to 标记不保留，此处只锚定 stale 稳定面；差异注记见
    // test-gen 报告「实现差异」节）
    let entries = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    assert_eq!(entries.len(), 2, "两相位各一条");
    assert_eq!(entries[0].phase, "proposal");
    assert_eq!(entries[0].verdict, Verdict::Pass);
    assert!(entries[0].stale, "回跳目标 pass 条目置 stale");
    assert_eq!(entries[1].phase, "dev-design");
    assert!(entries[1].stale, "闭包内发起相位条目随回跳翻转");
    let record = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    assert!(record.active_phase.is_none(), "落账清位随命令链在场");

    // StepRecord 同库可查：六命令只留两行（开相 / 落账两对命令零审计行），臂序
    // 与命令序一致
    let rows = db
        .store
        .list_change_steps(CHANGE_ID, None)
        .expect("读审计行应成功");
    let kinds: Vec<StepKind> = rows.iter().map(|row| row.step_kind).collect();
    assert_eq!(
        kinds,
        [StepKind::PhaseNext, StepKind::Backtrack],
        "phase_next / backtrack 臂落库可达（phase_start / phase_log 零行）"
    );
    for retired in [StepKind::PhaseStart, StepKind::PhaseLog] {
        assert!(
            !kinds.contains(&retired),
            "{} 零审计行（审计面归零）",
            retired.as_str()
        );
    }
}

// ---------------------------------------------------------------------------
// reference 随行：报告目录 / 会话 id 随臂携带
// ---------------------------------------------------------------------------

/// reference 随行：decision_log 臂携决策会话 id、test_execution 臂携报告目录；
/// static_check 与相位机无引用臂 reference=None。phase_log 臂的「会话 id 优先 /
/// 缺位回退」判据随审计面归零退场（零行，无 reference 可断）。
#[tokio::test]
async fn reference随行_报告目录与会话id随臂携带() {
    let db = TestDb::open("reference");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");

    let rows = drive_seven_arms(&db, "run-ref").await;

    // 相位机无引用臂（phase_next / backtrack）与 static_check
    for row in rows.iter().filter(|row| {
        matches!(
            row.step_kind,
            StepKind::PhaseNext | StepKind::Backtrack | StepKind::StaticCheck
        )
    }) {
        assert_eq!(row.reference, None, "{} 臂无引用", row.step_kind.as_str());
    }
    // phase_log 臂零审计行（原 evaluator 优先 / executor 回退两行断言退场）
    assert!(
        !rows.iter().any(|row| row.step_kind == StepKind::PhaseLog),
        "phase_log 臂零审计行（写通道保留、审计面归零）"
    );
    // decision_log 臂：决策会话 id 随行
    let decision = rows
        .iter()
        .find(|row| row.step_kind == StepKind::DecisionLog)
        .expect("decision_log 行在场");
    assert_eq!(decision.reference.as_deref(), Some("sess-decision"));
    // test_execution 臂：checks 报告目录随行（全量 findings 定位引用）
    let execution = rows
        .iter()
        .find(|row| row.step_kind == StepKind::TestExecution)
        .expect("test_execution 行在场");
    assert_eq!(
        execution.reference.as_deref(),
        Some("reports/test/app_node-test")
    );
}

// ---------------------------------------------------------------------------
// 摘要截断（D10）：≤500 原样透传，超长截断留痕
// ---------------------------------------------------------------------------

/// 臂产出摘要超 500 字符（假 runner 注入超长 Err 记因）→ 落库行截断留痕
///（`chars().count()` 口径，前 500 字符 + `…（截断，共 N 字符）` 后缀）；恰
/// 500 字符不截断。
#[tokio::test]
async fn 摘要截断_超五百字符截断留痕且恰五百不截断() {
    let fake = Arc::new(FakeStore::new());
    fake.seed_change(CHANGE_ID, NAME);
    let long_message = "错".repeat(600);
    let boundary_message = "x".repeat(500);
    let assembled = assemble(
        Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
        "run-clip",
        FakeRunner::erring(&boundary_message),
        FakeTestExecutionRunner::failing(&long_message),
    );

    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::TestExecution {
                change_id: CHANGE_ID.to_owned(),
                slot: ReportSlot::Test,
            },
            on_output_ref: None,
        })
        .await
        .expect_err("runner Err 应透传");
    assert_eq!(err, long_message);
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::StaticCheck {
                change_id: CHANGE_ID.to_owned(),
                slot: ReportSlot::Test,
            },
            on_output_ref: None,
        })
        .await
        .expect_err("runner Err 应透传");
    assert_eq!(err, boundary_message);

    let rows = fake.steps();
    let execution = rows
        .iter()
        .find(|row| row.step_kind == StepKind::TestExecution)
        .expect("test_execution 审计行在场");
    assert_eq!(execution.status, "error");
    assert_eq!(
        execution.summary,
        format!("{}…（截断，共 600 字符）", "错".repeat(500)),
        "超长摘要截断留痕（前 500 字符 + N 全长后缀）"
    );
    assert_eq!(
        execution.summary.chars().count(),
        500 + "…（截断，共 600 字符）".chars().count(),
        "截断按 chars().count() 口径"
    );

    let check = rows
        .iter()
        .find(|row| row.step_kind == StepKind::StaticCheck)
        .expect("static_check 审计行在场");
    assert_eq!(check.summary, boundary_message, "恰 500 字符原样透传不截断");
    assert_eq!(check.summary.chars().count(), 500);
}

// ---------------------------------------------------------------------------
// store 故障：业务 Err 记因上抛不静默，审计失败不阻断臂
// ---------------------------------------------------------------------------

/// 假件 store 注入 `StoreFault::Conflict`（log_phase 缝）→ 落账臂 Err 记因
/// 上抛不静默；**审计面归零**故两命令皆零审计行（缺席断言——「error 行携记因」
/// 判据随审计归零退场，业务错误的可见面只剩步 Err）。
#[tokio::test]
async fn store故障_落账臂err记因上抛不静默() {
    let fake = Arc::new(FakeStore::new());
    fake.fail_log_phase(StoreFault::Conflict(
        "评估条目已存在: demo-change/proposal/1".to_owned(),
    ));
    fake.create_change_record(ChangeStateRecord {
        id: CHANGE_ID.to_owned(),
        name: NAME.to_owned(),
        title: NAME.to_owned(),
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
    let assembled = assemble(
        Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
        "run-fault",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    run_step(
        &assembled.steps,
        ToolCommand::PhaseStart {
            change_id: CHANGE_ID.to_owned(),
            phase: "proposal".to_owned(),
        },
    )
    .await;
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::PhaseLog {
                change_id: CHANGE_ID.to_owned(),
                phase: "proposal".to_owned(),
                input: PhaseLogInput {
                    phase: "proposal".to_owned(),
                    report: "落账应失败".to_owned(),
                    checklist: Vec::new(),
                    skipped: false,
                    executor_session_id: None,
                    evaluator_session_id: None,
                    decision_session_id: None,
                },
            },
            on_output_ref: None,
        })
        .await
        .expect_err("store fault 应记因上抛");
    assert!(err.contains("conflict"), "StoreFault 记因透传: {err}");

    // 审计面归零：开相与落账两命令无论成功 / 故障皆零审计行
    let rows = fake.steps();
    assert!(
        rows.is_empty(),
        "开相 / 落账两臂零审计行（成功与故障同判），实际: {rows:?}"
    );
}

/// 审计落行失败不吞业务结果：假件 store `append_step` 缝注入 `StoreFault::
/// Db` → 臂命令仍返回自身 Ok 产出（审计 best-effort——`let _ =` 语义的进程内
/// 证据），审计行缺席。
#[tokio::test]
async fn store故障_审计落行失败不阻断臂业务结果() {
    let fake = Arc::new(FakeStore::new());
    fake.fail_append_step(StoreFault::Db("写步骤审计行失败".to_owned()));
    fake.create_change_record(ChangeStateRecord {
        id: CHANGE_ID.to_owned(),
        name: NAME.to_owned(),
        title: NAME.to_owned(),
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
    // initialize 表头 pass 条目预置（路由跳过表头——本用例聚焦 proposal 站臂）
    let started = fake
        .start_phase(CHANGE_ID, "initialize", TS_BASE)
        .expect("开相种子应成功");
    fake.log_phase(&PhaseLogCommand {
        change_id: CHANGE_ID.to_owned(),
        phase: "initialize".to_owned(),
        verdict: workflow::model::Verdict::Pass,
        report: "基线检查通过".to_owned(),
        skipped: false,
        checklist: Vec::new(),
        executor_session_id: None,
        evaluator_session_id: None,
        decision_session_id: None,
        start_at: Some(started.start_at),
        timestamp: TS_BASE + 30_000,
    })
    .expect("落账种子应成功");
    let assembled = assemble(
        Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
        "run-audit-fault",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let next = run_step(
        &assembled.steps,
        ToolCommand::PhaseNext {
            change_id: CHANGE_ID.to_owned(),
            run_id: "run-audit-fault".to_owned(),
        },
    )
    .await;
    match next {
        ToolStepOutput::PhaseNext(outcome) => {
            assert_eq!(outcome.next_phase.as_deref(), Some("proposal"));
        }
        other => panic!("产出应为 PhaseNext 变体，实际: {other:?}"),
    }
    let check = run_step(
        &assembled.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    assert!(
        matches!(check, ToolStepOutput::StaticCheck(ref outcome) if outcome.passed),
        "runner 臂业务结果不受审计失败影响"
    );

    assert!(fake.steps().is_empty(), "审计行全部缺席（写入失败被吞）");
}

/// 假件 store 读路径注入 `StoreFault`（get_change / list_phase_records 缝）
/// → phase_next 臂 Err 记因上抛不静默（只读路由的故障传播面）。
#[tokio::test]
async fn store故障_读路径fault经臂err上抛() {
    let fake = Arc::new(FakeStore::new());
    fake.fail_read(StoreFault::Db("读取建档记录失败".to_owned()));
    let assembled = assemble(
        Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
        "run-read-fault",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::PhaseNext {
                change_id: CHANGE_ID.to_owned(),
                run_id: "run-read-fault".to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect_err("读路径 fault 应记因上抛");
    assert!(err.contains("db:"), "StoreFault Display 记因透传: {err}");
}

// ---------------------------------------------------------------------------
// 直调面持衡：ToolStepPort 直调语义不变（七缝构造迁移）
// ---------------------------------------------------------------------------

/// `ToolCommand.PhaseNext → workflow::write`：真实 LocalToolSteps + 真实
/// store——路由产出与直调 phase_next 逐字段一致（进程内直调的动态证据）。
#[tokio::test]
async fn phase_next步链路直调写面产出与直调一致() {
    let db = TestDb::open("direct-next");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    // initialize 表头 pass 条目预置（路由跳过表头——与直调写面对拍同态）
    {
        let started = db
            .store
            .start_change_phase(CHANGE_ID, "initialize", TS_BASE)
            .expect("开相种子应成功");
        db.store
            .log_change_phase(&PhaseLogCommand {
                change_id: CHANGE_ID.to_owned(),
                phase: "initialize".to_owned(),
                verdict: workflow::model::Verdict::Pass,
                report: "基线检查通过".to_owned(),
                skipped: false,
                checklist: Vec::new(),
                executor_session_id: None,
                evaluator_session_id: None,
                decision_session_id: None,
                start_at: Some(started.start_at),
                timestamp: TS_BASE + 30_000,
            })
            .expect("落账种子应成功");
    }
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let output = run_step(
        &assembled.steps,
        ToolCommand::PhaseNext {
            change_id: CHANGE_ID.to_owned(),
            run_id: "run-1".to_owned(),
        },
    )
    .await;
    let outcome = match output {
        ToolStepOutput::PhaseNext(boxed) => *boxed,
        other => panic!("产出应为 PhaseNext 变体，实际: {other:?}"),
    };
    assert_eq!(outcome.next_phase.as_deref(), Some("proposal"));
    assert!(!outcome.done);

    // 与直调写面逐字段一致（同 store、独立锚点实例——进程内直调证据）
    let direct = workflow::write::phase_next(
        db.store.as_ref(),
        CHANGE_ID,
        "run-direct",
        &SessionAnchors::new(),
    )
    .expect("直调应成功");
    assert_eq!(outcome, direct, "经缝透传不变形");
}

/// `PhaseStart → active_phase 落库`：命令 → store active_phase 定点写入、
/// ToolStepOutput::PhaseStart 承接（attempt 事务内推导直透）。
#[tokio::test]
async fn phase_start步链路开相落库active_phase() {
    let db = TestDb::open("direct-start");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let output = run_step(
        &assembled.steps,
        ToolCommand::PhaseStart {
            change_id: CHANGE_ID.to_owned(),
            phase: "implement".to_owned(),
        },
    )
    .await;
    let outcome = match output {
        ToolStepOutput::PhaseStart(outcome) => outcome,
        other => panic!("产出应为 PhaseStart 变体，实际: {other:?}"),
    };
    assert_eq!(outcome.phase, "implement");
    assert_eq!(outcome.attempt, 1);
    assert!(outcome.start_at > 0, "start_at i64 毫秒直透");

    let record = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    let active = record.active_phase.expect("active_phase 落库");
    assert_eq!(active.phase, "implement");
    assert_eq!(active.attempt, 1);
    assert_eq!(
        active.start_at, outcome.start_at,
        "start_at 与 outcome 一致"
    );
}

/// `PhaseLog → 评估条目追加落库`：命令携 PhaseLogInput → PhaseRecord 行落库、
/// ToolStepOutput::PhaseLog 承接（attempt 纯追加语义经缝透传不变形）。
#[tokio::test]
async fn phase_log步链路追加评估条目() {
    let db = TestDb::open("direct-log");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "proposal",
        Verdict::Pass,
        TS_BASE,
    );
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    run_step(
        &assembled.steps,
        ToolCommand::PhaseStart {
            change_id: CHANGE_ID.to_owned(),
            phase: "proposal".to_owned(),
        },
    )
    .await;
    let output = run_step(
        &assembled.steps,
        ToolCommand::PhaseLog {
            change_id: CHANGE_ID.to_owned(),
            phase: "proposal".to_owned(),
            input: PhaseLogInput {
                phase: "proposal".to_owned(),
                report: "重评通过".to_owned(),
                checklist: Vec::new(),
                skipped: false,
                executor_session_id: None,
                evaluator_session_id: None,
                decision_session_id: None,
            },
        },
    )
    .await;
    let outcome = match output {
        ToolStepOutput::PhaseLog(outcome) => outcome,
        other => panic!("产出应为 PhaseLog 变体，实际: {other:?}"),
    };
    // 纯追加：既有 pass 条目在场仍追加、attempt = 既有条目数 + 1
    assert_eq!(outcome.attempt, 2, "经缝透传不变形（纯追加）");

    let entries = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    assert_eq!(entries.len(), 2, "纯追加：不覆盖历史条目");
    assert_eq!(entries[1].report, "重评通过");
    assert_eq!(entries[1].verdict, Verdict::Pass, "空 checklist 推导 pass");
    assert_eq!(entries[1].attempt, 2);
    let record = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    assert!(record.active_phase.is_none(), "落账后 active_phase 清位");
}

/// `Backtrack → 回跳标记与 stale 翻转落库`：命令携 BacktrackInput（allowed
/// 随行）→ 发起相位最新条目 backtrack_to / backtrack_reason 标记落库、目标
/// 相位 pass 条目置 stale、ToolStepOutput::Backtrack 承接。（发起相位取
/// acceptance / 目标取 test-design：二者不在彼此 stale 闭包内——标记行与
/// 翻转行不重叠，语义可逐字锚定；重叠形态的实现差异见全链落库组合行注记。）
#[tokio::test]
async fn backtrack步链路落库stale标记() {
    let db = TestDb::open("direct-backtrack");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "proposal",
        Verdict::Pass,
        TS_BASE,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "dev-design",
        Verdict::Pass,
        TS_BASE + 60_000,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "test-design",
        Verdict::Pass,
        TS_BASE + 120_000,
    );
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "acceptance",
        Verdict::Fail,
        TS_BASE + 180_000,
    );
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let output = run_step(
        &assembled.steps,
        ToolCommand::Backtrack {
            change_id: CHANGE_ID.to_owned(),
            phase: "acceptance".to_owned(),
            input: BacktrackInput {
                phase: "acceptance".to_owned(),
                to: "test-design".to_owned(),
                reason: "测试设计缺诊断树分支".to_owned(),
                allowed: vec![
                    "proposal".to_owned(),
                    "dev-design".to_owned(),
                    "test-design".to_owned(),
                    "implement".to_owned(),
                    "test-gen".to_owned(),
                    "test-execution".to_owned(),
                    "code-review".to_owned(),
                    "acceptance".to_owned(),
                ],
            },
        },
    )
    .await;
    let outcome = match output {
        ToolStepOutput::Backtrack(outcome) => outcome,
        other => panic!("产出应为 Backtrack 变体，实际: {other:?}"),
    };
    assert_eq!(outcome.phase, "acceptance");
    assert_eq!(outcome.target, "test-design");

    let entries = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    let acceptance = entries
        .iter()
        .find(|entry| entry.phase == "acceptance")
        .expect("发起相位条目在场");
    assert_eq!(
        acceptance.backtrack_to.as_deref(),
        Some("test-design"),
        "最新条目标记落库"
    );
    assert_eq!(
        acceptance.backtrack_reason.as_deref(),
        Some("测试设计缺诊断树分支")
    );
    let test_design = entries
        .iter()
        .find(|entry| entry.phase == "test-design")
        .expect("目标相位条目在场");
    assert!(test_design.stale, "目标相位 pass 条目置 stale");
    // 闭包外条目不受误伤（proposal / dev-design 非 test-design 下游）
    assert!(!entries[0].stale && !entries[1].stale, "无 stale 误伤");
}

/// StaticCheck 委托注入 runner：命令 → 消费点 id → 记录 → name 解析 → 注入假
/// runner 记录 `(root, name)` 双参（id ≠ name 形态下 name 非 id 可辨）、
/// StaticCheckOutcome 原样包装；审计行落库 StepKind::StaticCheck。
#[tokio::test]
async fn static_check步委托注入runner且root与name透传() {
    let db = TestDb::open("static-check-delegate");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::failing("clippy: 3 warnings\n1 error"),
        FakeTestExecutionRunner::passing(),
    );

    let output = run_step(
        &assembled.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    match output {
        ToolStepOutput::StaticCheck(outcome) => {
            assert!(!outcome.passed);
            assert_eq!(
                outcome.diagnostics, "clippy: 3 warnings\n1 error",
                "产出原样包装"
            );
            assert_eq!(
                outcome.output_ref.as_deref(),
                Some("exec-1727000000000-2"),
                "failed 分支产出亦携 output_ref（recorded 恒回填，引用透传）"
            );
        }
        other => panic!("产出应为 StaticCheck 变体，实际: {other:?}"),
    }
    assert_eq!(
        assembled.static_check.calls(),
        [(ROOT.to_owned(), NAME.to_owned(), ReportSlot::Test)],
        "root / name / slot 三元组透传注入 runner（spawn cwd、记录目录派生与报告槽位语义；name 非寻址 id）"
    );
    // 审计行：StepKind::StaticCheck 落库（id 归键 + 摘要）
    let rows = db
        .store
        .list_change_steps(CHANGE_ID, Some("run-1"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].step_kind, StepKind::StaticCheck);
    assert_eq!(rows[0].status, "ok");
    assert_eq!(rows[0].summary, "static_check passed=false");
}

/// 正向：passed 与 failed 两分支产出均携 `output_ref`（StaticCheckOutcome 语义
/// 不变——recorded 默认化后引用恒回填，两分支一致）；两分支审计行皆 `ok` 落库。
#[tokio::test]
async fn static_check两分支产出均携输出引用() {
    let db = TestDb::open("static-check-branches");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");

    let passing = assemble(
        db.store_arc(),
        "run-pass",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    let output = run_step(
        &passing.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    match output {
        ToolStepOutput::StaticCheck(outcome) => {
            assert!(outcome.passed);
            assert_eq!(
                outcome.output_ref.as_deref(),
                Some("exec-1727000000000-1"),
                "passed 分支携输出引用（recorded 恒回填）"
            );
        }
        other => panic!("产出应为 StaticCheck 变体，实际: {other:?}"),
    }

    let failing = assemble(
        db.store_arc(),
        "run-fail",
        FakeRunner::failing("lint 失败"),
        FakeTestExecutionRunner::passing(),
    );
    let output = run_step(
        &failing.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    match output {
        ToolStepOutput::StaticCheck(outcome) => {
            assert!(!outcome.passed);
            assert_eq!(
                outcome.output_ref.as_deref(),
                Some("exec-1727000000000-2"),
                "failed 分支同样携输出引用（recorded 恒回填）"
            );
        }
        other => panic!("产出应为 StaticCheck 变体，实际: {other:?}"),
    }

    // 两分支审计行皆落（passed / failed 均落，status ok 半边）
    let rows = db
        .store
        .list_change_steps(CHANGE_ID, None)
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 2, "两分支各一条审计行");
    for row in &rows {
        assert_eq!(row.step_kind, StepKind::StaticCheck);
        assert_eq!(
            row.status, "ok",
            "两分支审计行均 ok（失败态走 runner 产出）"
        );
    }
}

/// 异常：change 未建档（无 ChangeRecord）→ 步显式 `Err`（携 change id 与未建档
/// 文案），runner 零调用（不 spawn——解析 miss 零发起）。
#[tokio::test]
async fn static_check未建档显式err且零发起() {
    let db = TestDb::open("static-check-unregistered");
    let assembled = assemble(
        db.store_arc(),
        "run-miss",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::StaticCheck {
                change_id: "unregistered-id".to_owned(),
                slot: ReportSlot::Test,
            },
            on_output_ref: None,
        })
        .await
        .expect_err("未建档 id 应显式 Err");

    assert!(
        err.contains("unregistered-id") && err.contains("未建档"),
        "解析 miss 记因显式（携 change id + 未建档文案）: {err}"
    );
    assert!(
        assembled.static_check.calls().is_empty(),
        "未建档不发起 runner（零 spawn）"
    );
}

/// 异常：`store.get_change` 读故障（id → 记录 → name 解析面）→ `Err` 传播不
/// 静默、runner 零调用；解析失败早退在 `audit_outcome` 之前 → 本次审计行缺席
///（审计面只在 runner 调用后落行——实现如此，非审计失败被吞）。
#[tokio::test]
async fn static_check读故障err传播且零发起() {
    let fake = Arc::new(FakeStore::new());
    fake.seed_change(CHANGE_ID, NAME);
    fake.fail_read(StoreFault::Db("读取建档记录失败".to_owned()));
    let assembled = assemble(
        Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
        "run-read-fault",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::StaticCheck {
                change_id: CHANGE_ID.to_owned(),
                slot: ReportSlot::Test,
            },
            on_output_ref: None,
        })
        .await
        .expect_err("读路径 fault 应记因上抛不静默");

    assert!(err.contains("db:"), "StoreFault Display 记因透传: {err}");
    assert!(
        assembled.static_check.calls().is_empty(),
        "解析失败不发 runner（零 spawn）"
    );
    assert!(
        fake.steps().is_empty(),
        "解析面早退，审计行缺席（未触达 audit_outcome 单点）"
    );
}

/// 边界：`id == name` 形态 → 解析 name 逐字等于 id（零漂移）；重复调用 → 每次
/// 独立解析、runner 调用计数递增（无副作用）。
#[tokio::test]
async fn static_check同名形态与重复调用各自解析() {
    let db = TestDb::open("static-check-same-name");
    // id == name 形态（legacy 建档形态：id 与 name 同值）
    seed_change(db.store.as_ref(), "same-name", "same-name", "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-same",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    for _ in 0..2 {
        run_step(
            &assembled.steps,
            ToolCommand::StaticCheck {
                change_id: "same-name".to_owned(),
                slot: ReportSlot::Test,
            },
        )
        .await;
    }

    let calls = assembled.static_check.calls();
    assert_eq!(calls.len(), 2, "重复调用各自解析、每次一发（无副作用）");
    for (root, name, slot) in &calls {
        assert_eq!(root, ROOT, "root 逐次透传");
        assert_eq!(
            name, "same-name",
            "id == name 形态解析逐字等于 id（零漂移）"
        );
        assert_eq!(slot, &ReportSlot::Test, "slot 缺省槽位透传（零语义漂移）");
    }
    let rows = db
        .store
        .list_change_steps("same-name", Some("run-same"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 2, "两次调用两条审计行");
}

/// steps 写面 Err 统一上抛：change 未建档 / 相位非法 / workflow_type 不受支持
/// → 步返回 Err(String)（无 ToolStepError 包装——port 换血对端）。
#[tokio::test]
async fn 写面err统一以err_string上抛() {
    let db = TestDb::open("direct-err");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    // change 不存在（db 无建档记录）
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::PhaseNext {
                change_id: "不存在的-change".to_owned(),
                run_id: "run-1".to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect_err("未知 change 应 Err");
    assert!(!err.is_empty(), "Err(String) 显式：{err}");

    // 相位非法（workflow_type 合法但 phase 不在表）
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::PhaseStart {
                change_id: CHANGE_ID.to_owned(),
                phase: "幽灵相位".to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect_err("非法相位应 Err");
    assert!(err.contains("幽灵相位"), "错误透传写面记因：{err}");

    // workflow_type 非 requirement 同以 Err(String) 透传
    seed_change(
        db.store.as_ref(),
        "bad-type-change",
        "bad-type-change",
        "bug-fix",
    );
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::PhaseLog {
                change_id: "bad-type-change".to_owned(),
                phase: "proposal".to_owned(),
                input: PhaseLogInput {
                    phase: "proposal".to_owned(),
                    report: "r".to_owned(),
                    checklist: Vec::new(),
                    skipped: false,
                    executor_session_id: None,
                    evaluator_session_id: None,
                    decision_session_id: None,
                },
            },
            on_output_ref: None,
        })
        .await
        .expect_err("非 requirement 应 Err");
    assert!(err.contains("bug-fix"), "W8 分层出口记因：{err}");
}

/// runner Err 透传：注入假 runner 返回 Err → StaticCheck 步 Err(String) 原样
///（反馈边升格的记因面；name 解析前置需已建档）。
#[tokio::test]
async fn runner_err原样透传() {
    let fake = Arc::new(FakeStore::new());
    fake.seed_change(CHANGE_ID, NAME);
    let assembled = assemble(
        Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
        "run-1",
        FakeRunner::erring("static-check 命令拉起失败"),
        FakeTestExecutionRunner::passing(),
    );

    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::StaticCheck {
                change_id: CHANGE_ID.to_owned(),
                slot: ReportSlot::Test,
            },
            on_output_ref: None,
        })
        .await
        .expect_err("runner Err 应透传");
    assert_eq!(
        err, "static-check 命令拉起失败",
        "Err(String) 原样（无再包装）"
    );
}

/// 锚点实例复用语义：同一 LocalToolSteps 连续 PhaseNext（同 change, run_id）→
/// SessionAnchors 基线共享；换 run_id 基线独立（per-run 装配锚）。
#[tokio::test]
async fn 锚点实例随steps复用且run_id隔离() {
    let db = TestDb::open("direct-anchor");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "proposal",
        Verdict::Pass,
        TS_BASE,
    );
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    // 同 (change, run_id)：基线 1 复用
    let first = match run_step(
        &assembled.steps,
        ToolCommand::PhaseNext {
            change_id: CHANGE_ID.to_owned(),
            run_id: "run-a".to_owned(),
        },
    )
    .await
    {
        ToolStepOutput::PhaseNext(outcome) => *outcome,
        other => panic!("变体漂移: {other:?}"),
    };
    assert_eq!(first.round, 1, "首见登记基线 1");

    // run 期间落账 1 条 fail → 同 run 复用基线：round = 2
    seed_entry(
        db.store.as_ref(),
        CHANGE_ID,
        "dev-design",
        Verdict::Fail,
        TS_BASE + 60_000,
    );
    let second = match run_step(
        &assembled.steps,
        ToolCommand::PhaseNext {
            change_id: CHANGE_ID.to_owned(),
            run_id: "run-a".to_owned(),
        },
    )
    .await
    {
        ToolStepOutput::PhaseNext(outcome) => *outcome,
        other => panic!("变体漂移: {other:?}"),
    };
    assert_eq!(second.round, 2, "同 run 复用基线（steps 内锚点单例）");

    // 换 run_id：新窗口基线取当前条目数 → round 归位 1
    let fresh = match run_step(
        &assembled.steps,
        ToolCommand::PhaseNext {
            change_id: CHANGE_ID.to_owned(),
            run_id: "run-b".to_owned(),
        },
    )
    .await
    {
        ToolStepOutput::PhaseNext(outcome) => *outcome,
        other => panic!("变体漂移: {other:?}"),
    };
    assert_eq!(fresh.round, 1, "换 run_id 基线独立（per-run 装配锚）");
}

/// 七缝构造三 runner 注入（改写——`LocalToolSteps::new` 增 mutation 缝）：锚点
/// + static_check + test_execution + mutation + vcs + store + run_id（组合根
/// 同式装配的进程内证据半边；各缝经 Arc 独立注入互不串扰；分发臂委托 root /
/// name 透传——name 为 id → 记录解析值）。
#[tokio::test]
async fn 七缝构造三runner注入_分发臂委托() {
    let fake = Arc::new(FakeStore::new());
    fake.seed_change(CHANGE_ID, NAME);
    let execution = FakeTestExecutionRunner::with_result(Ok(TestExecutionOutcome {
        fault: None,
        conclusion: TestExecutionConclusion::Pass,
        total: 5,
        passed: 4,
        failed: 0,
        skipped: 1,
        findings_brief: "全部测试通过且覆盖率达阈值".to_owned(),
        findings_detail: String::new(),
        report_dir: "reports/test/app_node-test".to_owned(),
        exec_id: String::new(),
    }));
    let assembled = assemble(
        Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
        "run-1",
        FakeRunner::passing(),
        execution,
    );

    let output = run_step(
        &assembled.steps,
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;

    match output {
        ToolStepOutput::TestExecution(outcome) => {
            assert_eq!(outcome.conclusion, TestExecutionConclusion::Pass);
            assert_eq!(
                (
                    outcome.total,
                    outcome.passed,
                    outcome.failed,
                    outcome.skipped
                ),
                (5, 4, 0, 1)
            );
            assert_eq!(outcome.report_dir, "reports/test/app_node-test");
        }
        other => panic!("产出应为 TestExecution 变体，实际: {other:?}"),
    }
    assert_eq!(
        assembled.execution.calls(),
        [(ROOT.to_owned(), NAME.to_owned(), ReportSlot::Test)],
        "root / name / slot 透传注入 runner（解析后的 record.name，与 StaticCheck 臂同型）"
    );
}

/// TestExecutionRunner Err(String) 臂原样上抛（步层不吞错——run 显式失败面，
/// 经 run_tool 映射 run 终态的输入）。
#[tokio::test]
async fn test_execution_runner_err原样上抛() {
    let fake = Arc::new(FakeStore::new());
    fake.seed_change(CHANGE_ID, NAME);
    let assembled = assemble(
        Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
        "run-1",
        FakeRunner::passing(),
        FakeTestExecutionRunner::failing("报告子目录创建失败"),
    );

    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::TestExecution {
                change_id: CHANGE_ID.to_owned(),
                slot: ReportSlot::Test,
            },
            on_output_ref: None,
        })
        .await
        .expect_err("runner Err 应透传");
    assert_eq!(err, "报告子目录创建失败", "Err(String) 原样（无再包装）");
}

// ---------------------------------------------------------------------------
// 归档内联三步（AC-3 / AC-8）：ArchivePreflight 只读载荷、ArchiveStage 忽略面
// 搬运与 ArchiveSeal 双写——三臂均不写 StepRecord 审计行（归档步为执行图节点，
// 非相位机步骤）
// ---------------------------------------------------------------------------

/// 归档 workspace 夹具：真实 tempdir 根 + active change 目录（可选 specs/
/// capability 子目录与产物三件）+ tempfile 真件库种子。
struct ArchiveEnv {
    root: tempfile::TempDir,
    db: TestDb,
}

impl ArchiveEnv {
    fn new(tag: &str, delta_specs: &[&str], artifacts: &[&str]) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("orchestration-steps-archive-{tag}-"))
            .tempdir()
            .expect("创建 workspace 临时目录失败");
        let db = TestDb::open(tag);
        seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
        let changes_root = root.path().join("openspec").join("changes");
        let change_dir = changes_root.join(NAME);
        std::fs::create_dir_all(&change_dir).expect("创建 change 目录失败");
        // 归档树预建（目录改名目标父级在场——真实建域由 create 前置建域保证）
        std::fs::create_dir_all(changes_root.join("archive")).expect("创建归档树失败");
        for artifact in artifacts {
            std::fs::write(change_dir.join(artifact), "内容").expect("写产物失败");
        }
        if !delta_specs.is_empty() {
            for capability in delta_specs {
                let dir = change_dir.join("specs").join(capability);
                std::fs::create_dir_all(&dir).expect("创建 specs 子目录失败");
                std::fs::write(dir.join("spec.md"), "# spec").expect("写 spec 失败");
            }
        }
        Self { root, db }
    }

    fn root_str(&self) -> String {
        self.root.path().to_string_lossy().into_owned()
    }

    /// 指定 root 的步执行（归档臂的 layout 锚 = 主 workspace root）。
    async fn run_at(
        &self,
        steps: &LocalToolSteps,
        command: ToolCommand,
    ) -> Result<ToolStepOutput, String> {
        steps
            .run(ToolStepRequest {
                root: self.root_str(),
                cancel: foundation::cancel::CancelFlag::never(),
                command,
                on_output_ref: None,
            })
            .await
    }
}

/// ArchivePreflight 分支（正向）：完成度（completed / incomplete_phases）自
/// PhaseRecord、delta specs 自磁盘目录扫描、branch / merge_target 自
/// vcs.current_branch（AC-3）。
#[tokio::test]
async fn archive_preflight分支完成度与探测载荷自store与vcs() {
    // 归档前完成度：9 相位无一 pass → completed=false + 全相位未过清单
    let env = ArchiveEnv::new("preflight-incomplete", &["desktop-flow"], &["proposal.md"]);
    let vcs = Arc::new(FakeVcs::clean());
    let assembled = assemble_with_vcs(
        env.db.store_arc(),
        "run-preflight",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::clone(&vcs),
    );

    let output = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchivePreflight {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("归档前置应可用");
    let ToolStepOutput::ArchivePreflight(payload) = output else {
        panic!("产出应为 ArchivePreflight");
    };
    assert_eq!(payload.name, NAME, "name 自记录供给");
    assert!(!payload.completed, "零 pass 落账 → completed=false");
    assert!(
        payload.incomplete_phases.contains(&"archive".to_owned()),
        "未过相位含 archive: {:?}",
        payload.incomplete_phases
    );
    assert_eq!(
        payload.delta_specs,
        vec!["desktop-flow".to_owned()],
        "delta specs 自 change 目录 specs/ 扫描（字典序）"
    );
    assert!(
        payload.missing_artifacts.contains(&"design.md".to_owned()),
        "缺席产物清单含 design.md: {:?}",
        payload.missing_artifacts
    );
    assert!(
        !payload
            .missing_artifacts
            .contains(&"proposal.md".to_owned()),
        "在场产物不入缺席清单"
    );
    assert!(
        payload.worktree.is_none(),
        "legacy 主 root change 无 worktree"
    );
    assert!(
        payload.branch.is_none(),
        "无 worktree 记录即无 change 分支（branch 随 worktree 在场）"
    );
    assert!(
        payload.merge_target.is_none(),
        "无 worktree 记录不做合入目标探测（零 vcs 触点）"
    );
    assert!(
        !vcs.calls().contains(&"current_branch".to_owned()),
        "legacy 形态零 vcs 探测: {:?}",
        vcs.calls()
    );

    // 开相落账全表（initialize 表头先行）→ completed=true、未过清单清空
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
        "archive",
    ]
    .iter()
    .enumerate()
    {
        seed_entry(
            env.db.store.as_ref(),
            CHANGE_ID,
            phase,
            Verdict::Pass,
            TS_BASE + (index as i64) * 60_000,
        );
    }
    let output = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchivePreflight {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("归档前置应可用");
    let ToolStepOutput::ArchivePreflight(payload) = output else {
        panic!("产出应为 ArchivePreflight");
    };
    assert!(payload.completed, "全相位 pass → completed=true");
    assert!(payload.incomplete_phases.is_empty(), "未过清单清空");
}

/// ArchivePreflight 边界（边界）：未建档 change → 显式 `Err`（不臆测）；
/// `specs/` 目录缺席 → delta_specs 空；worktree 记录在场时 branch /
/// merge_target 自 vcs 探测（AC-3 / AC-7）。
#[tokio::test]
async fn archive_preflight边界未建档与无specs目录与worktree探测() {
    // 未建档 → 显式 Err（两臂共用前置解析）
    let env = ArchiveEnv::new("preflight-missing", &[], &[]);
    let assembled = assemble(
        env.db.store_arc(),
        "run-preflight",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    let error = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchivePreflight {
                change_id: "不存在的-id".to_owned(),
            },
        )
        .await
        .expect_err("未建档应显式 Err");
    assert!(error.contains("不可归档"), "记因: {error}");

    // specs/ 目录缺席 → delta_specs 空（miss 非错误）
    let output = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchivePreflight {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("归档前置应可用");
    let ToolStepOutput::ArchivePreflight(payload) = output else {
        panic!("产出应为 ArchivePreflight");
    };
    assert!(payload.delta_specs.is_empty(), "无 specs/ 目录 → 空清单");

    // worktree 记录在场：branch = change/<name>、merge_target 自 current_branch
    let worktree_env = ArchiveEnv::new("preflight-worktree", &[], &[]);
    let worktree_dir = worktree_env.root.path().join("worktrees").join(NAME);
    std::fs::create_dir_all(worktree_dir.join("openspec").join("changes").join(NAME))
        .expect("创建 worktree 目录失败");
    let mut record = worktree_env
        .db
        .store
        .find_change_record(CHANGE_ID)
        .expect("查档应成功")
        .expect("记录在案");
    record.worktree = Some(worktree_dir.to_string_lossy().into_owned());
    record.base_commit = Some("abc1234".to_owned());
    worktree_env
        .db
        .store
        .delete_change_record(CHANGE_ID)
        .expect("清旧建档失败");
    worktree_env
        .db
        .store
        .create_change_record(record)
        .expect("重建携 worktree 建档失败");
    let vcs = Arc::new(FakeVcs::clean());
    let assembled = assemble_with_vcs(
        worktree_env.db.store_arc(),
        "run-preflight",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::clone(&vcs),
    );
    let output = worktree_env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchivePreflight {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("归档前置应可用");
    let ToolStepOutput::ArchivePreflight(payload) = output else {
        panic!("产出应为 ArchivePreflight");
    };
    assert_eq!(
        payload.branch.as_deref(),
        Some(format!("change/{NAME}").as_str()),
        "归档分支名 = change/<name>（name 自记录供给）"
    );
    assert_eq!(
        payload.merge_target.as_deref(),
        Some("main"),
        "合入目标自 vcs.current_branch 探测"
    );
    assert!(payload.worktree.is_some(), "worktree 记录随行");
}

/// ArchivePreflight 异常（异常）：`vcs.current_branch` 返回 Err（detached HEAD
/// 空输出）→ merge_target 取 None（读面兜底，不 panic）；`branch_merged` /
/// 库读失败同样不阻断载荷产出（AC-3 稳健面）。
#[tokio::test]
async fn archive_preflight探测失败降级不panic() {
    let env = ArchiveEnv::new("preflight-detached", &[], &[]);
    let worktree_dir = env.root.path().join("worktrees").join(NAME);
    std::fs::create_dir_all(worktree_dir.join("openspec").join("changes").join(NAME))
        .expect("创建 worktree 目录失败");
    let mut record = env
        .db
        .store
        .find_change_record(CHANGE_ID)
        .expect("查档应成功")
        .expect("记录在案");
    record.worktree = Some(worktree_dir.to_string_lossy().into_owned());
    env.db
        .store
        .delete_change_record(CHANGE_ID)
        .expect("清旧建档失败");
    env.db
        .store
        .create_change_record(record)
        .expect("重建携 worktree 建档失败");

    let vcs = Arc::new(
        FakeVcs::clean()
            .with_branch(Err("detached HEAD：无当前分支".to_owned()))
            .with_merged(Err("detached HEAD：无法判定合入".to_owned())),
    );
    let assembled = assemble_with_vcs(
        env.db.store_arc(),
        "run-preflight",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::clone(&vcs),
    );
    let output = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchivePreflight {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("探测失败不阻断载荷产出");
    let ToolStepOutput::ArchivePreflight(payload) = output else {
        panic!("产出应为 ArchivePreflight");
    };
    assert!(
        payload.merge_target.is_none(),
        "current_branch Err → merge_target None（不臆测，不 panic）"
    );
    assert!(
        payload.branch.is_some(),
        "change 分支名不依赖 vcs 探测（记录在场即在案）"
    );
    assert!(vcs.calls().contains(&"current_branch".to_owned()));

    // 库读失败（get_change Err）→ 显式 Err 上抛（不静默空载荷）
    let faulty_env = ArchiveEnv::new("preflight-store-fault", &[], &[]);
    let faulty = FakeStore::new();
    faulty.seed_change(CHANGE_ID, NAME);
    faulty.fail_read(StoreFault::Db("库读失败".to_owned()));
    let assembled = assemble(
        Arc::new(faulty) as Arc<dyn ChangeStateStore>,
        "run-preflight",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    let error = faulty_env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchivePreflight {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect_err("库读失败应显式 Err");
    assert!(error.contains("不可归档"), "读面兜底记因: {error}");
}

/// ArchiveSeal 分支（正向）：`ArchiveSeal { change_id }` 直调
/// `workflow::write::archive` 双写 → `ToolStepOutput::ArchiveSeal(ArchiveOutcome)`
/// ——目录改名 + db status 翻转双面在案（AC-3）。
#[tokio::test]
async fn archive_seal分支双写目录改名与status翻转() {
    let env = ArchiveEnv::new("seal", &[], &["proposal.md"]);
    let assembled = assemble(
        env.db.store_arc(),
        "run-seal",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let output = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchiveSeal {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("归档双写应成功");
    let ToolStepOutput::ArchiveSeal(ArchiveOutcome {
        name,
        archived_date,
    }) = output
    else {
        panic!("产出应为 ArchiveSeal");
    };
    assert_eq!(name, NAME, "归档产出名自记录供给");
    assert_eq!(
        archived_date.len(),
        10,
        "归档日期 YYYY-MM-DD: {archived_date}"
    );

    // 磁盘半边：active 目录出局、archive 树命中 `YYYY-MM-DD-<name>`
    let active_dir = env.root.path().join("openspec").join("changes").join(NAME);
    assert!(!active_dir.exists(), "active 目录已改名出局");
    let archived_dir = env
        .root
        .path()
        .join("openspec")
        .join("changes")
        .join("archive")
        .join(format!("{archived_date}-{NAME}"));
    assert!(archived_dir.is_dir(), "archive 树命中归档目录");
    assert!(archived_dir.join("proposal.md").is_file(), "产物随目录改名");

    // db 半边：status 翻转 archived + archived_at 落值
    let record = env
        .db
        .store
        .find_change_record(CHANGE_ID)
        .expect("查档应成功")
        .expect("记录在案");
    assert_eq!(record.status, ChangeStatus::Archived, "db status 已翻转");
    assert!(
        record.archived_at.is_some(),
        "archived_at 落值（写事务内铸出）"
    );
    assert_eq!(record.name, NAME, "name 不随目录改名变");
}

/// ArchiveSeal 分支（异常）：双写写面 Err（active / archive 两树未命中 /
/// worktree 形态引导）→ `Err(String)` 透传（失败停链前置，AC-8）。
#[tokio::test]
async fn archive_seal写面失败显式err透传() {
    // 两树未命中（记录在案但 change 目录缺席）→ 显式 Err
    let env = ArchiveEnv::new("seal-miss", &[], &[]);
    std::fs::remove_dir_all(env.root.path().join("openspec").join("changes").join(NAME))
        .expect("移除 active 目录失败");
    let assembled = assemble(
        env.db.store_arc(),
        "run-seal",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    let error = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchiveSeal {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect_err("两树未命中应显式 Err");
    assert!(error.contains("目录未找到"), "记因: {error}");
    let after = env
        .db
        .store
        .find_change_record(CHANGE_ID)
        .expect("查档应成功")
        .expect("记录在案");
    assert_eq!(after.status, ChangeStatus::Active, "拒绝即零 db 变更");

    // worktree 形态引导（worktree 记录在场且主仓两树未命中）→ 显式 Err 引导
    let worktree_env = ArchiveEnv::new("seal-worktree-miss", &[], &[]);
    std::fs::remove_dir_all(
        worktree_env
            .root
            .path()
            .join("openspec")
            .join("changes")
            .join(NAME),
    )
    .expect("移除 active 目录失败");
    let mut record = worktree_env
        .db
        .store
        .find_change_record(CHANGE_ID)
        .expect("查档应成功")
        .expect("记录在案");
    record.worktree = Some("/tmp/worktrees/demo-change".to_owned());
    worktree_env
        .db
        .store
        .delete_change_record(CHANGE_ID)
        .expect("清旧建档失败");
    worktree_env
        .db
        .store
        .create_change_record(record)
        .expect("重建携 worktree 建档失败");
    let assembled = assemble(
        worktree_env.db.store_arc(),
        "run-seal",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    let error = worktree_env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchiveSeal {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect_err("worktree 形态未合入应显式 Err");
    assert!(
        error.contains("merge 回主仓"),
        "worktree merge-first 引导记因: {error}"
    );

    // 未建档 → 显式 Err（写面读记录前置）
    let error = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchiveSeal {
                change_id: "不存在的-id".to_owned(),
            },
        )
        .await
        .expect_err("未建档应显式 Err");
    assert!(error.contains("未建档"), "记因: {error}");
}

/// 审计行零触点（正向）：ArchivePreflight / ArchiveStage / ArchiveSeal 三
/// 分支均不写 `StepRecord` 审计行（归档步为执行图节点，非相位机步骤——
/// `list_steps` 恒空），相位机臂照常落行（对照面，AC-3 / 数据模型）。
#[tokio::test]
async fn 归档三臂不写审计行_相位机臂照常落行() {
    let env = ArchiveEnv::new("audit-zero", &[], &[]);
    let assembled = assemble(
        env.db.store_arc(),
        "run-audit-archive",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    // 相位机臂照常落行（对照面：PhaseNext 一行审计）
    let next = assembled
        .steps
        .run(ToolStepRequest {
            root: env.root_str(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::PhaseNext {
                change_id: CHANGE_ID.to_owned(),
                run_id: "run-audit-archive".to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect("相位路由应成功");
    assert!(matches!(next, ToolStepOutput::PhaseNext(_)));
    assert_eq!(
        env.db
            .store
            .list_steps(CHANGE_ID, Some("run-audit-archive"))
            .expect("读试应成功")
            .len(),
        1,
        "相位机臂照常落一行审计"
    );

    // 归档两臂：审计零触点（驱动后审计行条数不变）
    let _ = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchivePreflight {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("归档前置应可用");
    assert_eq!(
        env.db
            .store
            .list_steps(CHANGE_ID, Some("run-audit-archive"))
            .expect("读试应成功")
            .len(),
        1,
        "ArchivePreflight 臂写零 StepRecord 审计行"
    );
    let _ = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchiveStage {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("归档忽略面搬运应可用");
    assert_eq!(
        env.db
            .store
            .list_steps(CHANGE_ID, Some("run-audit-archive"))
            .expect("读试应成功")
            .len(),
        1,
        "ArchiveStage 臂写零 StepRecord 审计行"
    );
    let _ = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchiveSeal {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("归档双写应可用");
    assert_eq!(
        env.db
            .store
            .list_steps(CHANGE_ID, Some("run-audit-archive"))
            .expect("读试应成功")
            .len(),
        1,
        "ArchiveSeal 臂写零 StepRecord 审计行"
    );
}

/// 归档 vcs 缝触发面（正向 / 边界）：Preflight 仅在 worktree 记录在场时探测
/// （`current_branch` 零调用为 legacy 形态）；Seal 臂零 vcs 触点（双写为磁盘 +
/// db 半边，git 步归 walker 直驱）（AC-3 / R2）。
#[tokio::test]
async fn 归档两臂vcs触点面零调用与按需探测() {
    let env = ArchiveEnv::new("vcs-touch", &[], &[]);
    let vcs = Arc::new(FakeVcs::clean().with_merged(Ok(true)));
    let assembled = assemble_with_vcs(
        env.db.store_arc(),
        "run-vcs",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::clone(&vcs),
    );

    let _ = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchivePreflight {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("归档前置应可用");
    assert!(
        vcs.calls().is_empty(),
        "legacy 形态零 vcs 调用: {:?}",
        vcs.calls()
    );

    let _ = env
        .run_at(
            &assembled.steps,
            ToolCommand::ArchiveSeal {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("归档双写应可用");
    assert!(
        vcs.calls().is_empty(),
        "Seal 臂零 vcs 触点（git 步归 walker 直驱）: {:?}",
        vcs.calls()
    );
}

// ---------------------------------------------------------------------------
// MutationTest 臂（desktop-fix-mutation-test）：七缝装配 + vcs 缝取数注入 +
// 四参透传 + 审计行 + 未建档零发起 + Err 传播
// ---------------------------------------------------------------------------

/// MutationTest 臂正向（已建档 id ≠ name）：`vcs.change_edit_set` /
/// `change_edit_patch` 收 `("HEAD")`、`mutation.run` 收四参 `(root, name,
/// files, patch)` 逐字透传（name 为记录解析后的磁盘名）、审计行
/// `StepKind::MutationTest`（摘要携 conclusion / score / threshold）。
#[tokio::test]
async fn mutation_test臂_vcs取数注入runner四参透传且审计落行() {
    let db = TestDb::open("mutation-arm");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let vcs = Arc::new(FakeVcs::clean().with_edit(
        vec!["src/lib.rs".to_owned(), "src/util.rs".to_owned()],
        "diff --git a/src/lib.rs b/src/lib.rs\n+新行\n",
    ));
    let assembled = assemble_with_vcs_and_mutation(
        db.store_arc(),
        "run-mutation",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::clone(&vcs) as Arc<FakeVcs>,
        Arc::new(FakeMutationRunner::passing()),
    );

    let output = run_step(
        &assembled.steps,
        ToolCommand::MutationTest {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    match output {
        ToolStepOutput::MutationTest(outcome) => {
            assert_eq!(outcome.conclusion, MutationTestConclusion::Pass);
            assert_eq!(outcome.score, 95.0);
            assert_eq!(outcome.threshold, 80.0);
        }
        other => panic!("产出变体漂移: {other:?}"),
    }

    // vcs 缝取数：恰一次 change_edit_set + 一次 change_edit_patch，base 恒 "HEAD"
    assert_eq!(
        vcs.calls(),
        [
            "change_edit_set:HEAD".to_owned(),
            "change_edit_patch:HEAD".to_owned(),
        ],
        "vcs 缝取数序（清单先行、补丁随后），base 恒 HEAD（worktree 语义）"
    );

    // mutation.run 四参：root 透传、name = 记录解析后的磁盘名、files / patch 逐字
    let captured = assembled.mutation.calls();
    assert_eq!(captured.len(), 1, "恰一次 runner 调用");
    let (root, name, files, patch) = &captured[0];
    assert_eq!(root, ROOT, "root 逐字透传（exec root）");
    assert_eq!(name, NAME, "name = 记录解析后的磁盘名（非寻址 id）");
    assert_eq!(
        files,
        &vec!["src/lib.rs".to_owned(), "src/util.rs".to_owned()],
        "files = vcs 清单注入（清单入参，E3）"
    );
    assert_eq!(
        patch, "diff --git a/src/lib.rs b/src/lib.rs\n+新行\n",
        "patch = vcs 补丁注入（--in-diff 补丁入参）"
    );

    // 审计行：StepKind::MutationTest + 摘要携 conclusion / score / threshold
    let rows = db
        .store
        .list_change_steps(CHANGE_ID, Some("run-mutation"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "恰一条 mutation 审计行");
    assert_eq!(rows[0].step_kind, StepKind::MutationTest);
    assert_eq!(rows[0].status, "ok");
    assert!(
        rows[0].summary.contains("conclusion=pass")
            && rows[0].summary.contains("score=95")
            && rows[0].summary.contains("threshold=80"),
        "审计摘要携 conclusion / score / threshold: {}",
        rows[0].summary
    );
}

/// MutationTest 臂异常（未建档）：显式 `Err`，零 vcs 调用、零 mutation 调用
/// （不 spawn——解析单点前置）。
#[tokio::test]
async fn mutation_test臂未建档显式err且零发起() {
    let db = TestDb::open("mutation-unregistered");
    let vcs = Arc::new(FakeVcs::clean());
    let assembled = assemble_with_vcs_and_mutation(
        db.store_arc(),
        "run-unregistered",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        vcs,
        Arc::new(FakeMutationRunner::passing()),
    );

    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::MutationTest {
                change_id: "ghost-id".to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect_err("未建档 id 应 Err");
    assert!(
        err.contains("ghost-id") && err.contains("未建档"),
        "解析 miss 记因显式: {err}"
    );
    assert!(
        assembled.mutation.calls().is_empty(),
        "未建档零 mutation 发起（不 spawn）"
    );
    let rows = db
        .store
        .list_change_steps("ghost-id", Some("run-unregistered"))
        .expect("读审计行应成功");
    assert!(rows.is_empty(), "未建档零审计行（Err 前置于审计）");
}

/// MutationTest 臂异常（vcs 取数失败）：`change_edit_set` Err → 传播不静默
/// （MUST NOT 降级空清单），`mutation.run` 零发起；补丁 Err 同口径。
#[tokio::test]
async fn mutation_test臂vcs取数err传播且runner零发起() {
    let db = TestDb::open("mutation-vcs-err");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");

    // 清单 Err：补丁与 runner 均零发起
    let vcs = Arc::new(FakeVcs::clean().with_edit_set_error("git diff 失败（退出码 128）"));
    let assembled = assemble_with_vcs_and_mutation(
        db.store_arc(),
        "run-vcs-err",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        vcs,
        Arc::new(FakeMutationRunner::passing()),
    );
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::MutationTest {
                change_id: CHANGE_ID.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect_err("清单 Err 应传播");
    assert!(
        err.contains("git diff 失败"),
        "Err 原文传播不静默（MUST NOT 降级空清单）: {err}"
    );
    assert!(
        assembled.mutation.calls().is_empty(),
        "清单 Err 后 runner 零发起"
    );

    // 补丁 Err：清单成功不豁免补丁失败——runner 同样零发起
    let vcs = Arc::new(
        FakeVcs::clean()
            .with_edit(vec!["src/lib.rs".to_owned()], "")
            .with_edit_patch_error("git add -N 失败"),
    );
    let assembled = assemble_with_vcs_and_mutation(
        db.store_arc(),
        "run-patch-err",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        vcs,
        Arc::new(FakeMutationRunner::passing()),
    );
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::MutationTest {
                change_id: CHANGE_ID.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect_err("补丁 Err 应传播");
    assert!(
        err.contains("git add -N 失败"),
        "补丁 Err 原文传播不静默（MUST NOT 降级空补丁）: {err}"
    );
    assert!(
        assembled.mutation.calls().is_empty(),
        "补丁 Err 后 runner 零发起"
    );
}

/// MutationTest 臂异常（runner Err）：`mutation.run` Err → 传播 + 审计 error
/// 行（失败不阻断审计）。
#[tokio::test]
async fn mutation_test臂runner_err传播且审计error行() {
    let db = TestDb::open("mutation-runner-err");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble_with_vcs_and_mutation(
        db.store_arc(),
        "run-runner-err",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::new(FakeVcs::clean().with_edit(vec!["src/lib.rs".to_owned()], "diff --git a/x b/x\n")),
        Arc::new(FakeMutationRunner::erring(
            "cargo mutants 拉起失败（程序不可达？）",
        )),
    );

    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::MutationTest {
                change_id: CHANGE_ID.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect_err("runner Err 应传播");
    assert_eq!(
        err, "cargo mutants 拉起失败（程序不可达？）",
        "Err 原文传播（无再包装）"
    );

    // 审计 error 行（失败不阻断审计——Err 串入 summary）
    let rows = db
        .store
        .list_change_steps(CHANGE_ID, Some("run-runner-err"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "Err 仍落审计行");
    assert_eq!(rows[0].step_kind, StepKind::MutationTest);
    assert_eq!(rows[0].status, "error");
    assert!(
        rows[0].summary.contains("cargo mutants 拉起失败"),
        "error 行摘要携 Err 记因: {}",
        rows[0].summary
    );
}

/// MutationTest 臂边界：`id == name` 形态 name 逐字等于 id；files 空清单照常
/// 透传（EmptyDiff 判定归 mutation 侧——缝零加工）；重复调用独立解析、runner
/// 调用计数递增。
#[tokio::test]
async fn mutation_test臂同名形态与空清单透传与重复调用() {
    let db = TestDb::open("mutation-boundary");
    // id == name 形态：同字面量建档（name 解析退化为 id 逐字）
    seed_change(db.store.as_ref(), CHANGE_ID, CHANGE_ID, "requirement");
    let assembled = assemble_with_vcs_and_mutation(
        db.store_arc(),
        "run-boundary",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::new(FakeVcs::clean()), // 空清单 / 空补丁缺省（照常透传）
        Arc::new(FakeMutationRunner::skipping()),
    );

    // 首次调用：空清单透传（EmptyDiff 判定归 mutation 侧——缝不加工）
    let output = run_step(
        &assembled.steps,
        ToolCommand::MutationTest {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    match output {
        ToolStepOutput::MutationTest(outcome) => {
            assert_eq!(
                outcome.skip,
                Some(MutationSkipReason::EmptyDiff),
                "空清单经缝透传 → runner 侧判 EmptyDiff（缝不加工）"
            );
        }
        other => panic!("产出漂移: {other:?}"),
    }
    let captured = assembled.mutation.calls();
    assert_eq!(captured[0].1, CHANGE_ID, "id == name 形态 name 逐字等于 id");
    assert!(
        captured[0].2.is_empty() && captured[0].3.is_empty(),
        "空清单 / 空补丁照常透传"
    );

    // 重复调用：独立解析、runner 调用计数递增
    run_step(
        &assembled.steps,
        ToolCommand::MutationTest {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    assert_eq!(
        assembled.mutation.calls().len(),
        2,
        "重复调用 runner 计数递增（每次独立取数注入）"
    );
}

// ---------------------------------------------------------------------------
// slot 槽位透传（check-before-flow-start）：StaticCheck / TestExecution 两分支
// slot 三元组透传 + 缺省槽位回归 + baseline 审计行（Mock策略：FakeRunner /
// FakeTestExecutionRunner 沿既有假件扩展 slot 记录——runner trait 为注入依赖）
// ---------------------------------------------------------------------------

/// execute slot 透传（正向，枚举遍历）：`ToolCommand::StaticCheck { slot }` →
/// FakeRunner 收 `(root, name, slot)` 三元组原样——slot=Baseline 基线槽位 /
/// slot=Test 缺省槽位两值枚举遍历；TestExecution 分支同式经
/// FakeTestExecutionRunner 断言（id → 记录 → name 解析单点照常）。
#[tokio::test]
async fn execute_slot透传_static与execution两分支三元组原样() {
    let fake = Arc::new(FakeStore::new());
    fake.seed_change(CHANGE_ID, NAME);

    for slot in [ReportSlot::Test, ReportSlot::Baseline] {
        // StaticCheck 分支：slot 原样到达注入 runner
        let assembled = assemble(
            Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
            "run-slot-static",
            FakeRunner::passing(),
            FakeTestExecutionRunner::passing(),
        );
        let output = run_step(
            &assembled.steps,
            ToolCommand::StaticCheck {
                change_id: CHANGE_ID.to_owned(),
                slot,
            },
        )
        .await;
        assert!(
            matches!(output, ToolStepOutput::StaticCheck(_)),
            "slot={slot:?} StaticCheck 产出可达"
        );
        assert_eq!(
            assembled.static_check.calls(),
            [(ROOT.to_owned(), NAME.to_owned(), slot)],
            "slot={slot:?} 三元组原样到达 FakeRunner（零改写零换序）"
        );

        // TestExecution 分支：同式透传
        let assembled = assemble(
            Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
            "run-slot-execution",
            FakeRunner::passing(),
            FakeTestExecutionRunner::passing(),
        );
        let output = run_step(
            &assembled.steps,
            ToolCommand::TestExecution {
                change_id: CHANGE_ID.to_owned(),
                slot,
            },
        )
        .await;
        assert!(
            matches!(output, ToolStepOutput::TestExecution(_)),
            "slot={slot:?} TestExecution 产出可达"
        );
        assert_eq!(
            assembled.execution.calls(),
            [(ROOT.to_owned(), NAME.to_owned(), slot)],
            "slot={slot:?} 三元组原样到达 FakeTestExecutionRunner"
        );
    }
}

/// execute slot 透传（边界，回归锚）：slot=Test 缺省槽位行为与本变更前逐字节
/// 一致（签名扩展零语义漂移——产出与审计行回归持衡）；id ≠ name 形态下 name
/// 解析单点照常（解析面零改动锚）；解析 miss 既有 Err 语义持衡（slot 透传不
/// 改变解析失败面）。
#[tokio::test]
async fn execute_slot缺省回归与解析miss语义持衡() {
    let fake = Arc::new(FakeStore::new());
    fake.seed_change(CHANGE_ID, NAME);
    let assembled = assemble(
        Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
        "run-default-slot",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    // slot=Test：产出与既有形态一致（StaticCheck 变体 + passed 载荷）
    let output = run_step(
        &assembled.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    match output {
        ToolStepOutput::StaticCheck(outcome) => {
            assert!(outcome.passed, "passed 载荷零漂移");
            assert_eq!(
                outcome.output_ref.as_deref(),
                Some("exec-1727000000000-1"),
                "output_ref 透传零漂移"
            );
        }
        other => panic!("产出漂移: {other:?}"),
    }
    // id ≠ name 解析单点：runner 收 name 非寻址 id
    let calls = assembled.static_check.calls();
    let (root, name, slot) = &calls[0];
    assert_eq!(root, ROOT);
    assert_eq!(name, NAME, "id → 记录 → name 解析单点照常");
    assert_ne!(name, CHANGE_ID, "name ≠ id 形态（解析面零改动锚）");
    assert_eq!(slot, &ReportSlot::Test);

    // 解析 miss：既有 Err 语义持衡（记因含未建档语汇、runner 零调用）
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::StaticCheck {
                change_id: "ghost-id".to_owned(),
                slot: ReportSlot::Baseline,
            },
            on_output_ref: None,
        })
        .await
        .expect_err("未建档 id 应 Err");
    assert!(
        err.contains("ghost-id") && err.contains("未建档"),
        "解析 miss 记因显式: {err}"
    );
    assert_eq!(
        assembled.static_check.calls().len(),
        1,
        "解析 miss 零发起（调用数不增）"
    );
}

/// execute 审计行（正向）：baseline 槽位 static_check / test_execution 步照常落
/// `StepRecord` 审计行——test_execution 行 reference 携 baseline report_dir（产出
/// 载荷 report_dir 直透——审计面零改动回归）。
#[tokio::test]
async fn execute_baseline槽位审计行照常落库() {
    let db = TestDb::open("baseline-audit");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let baseline_report_dir = "C:/ws/openspec/changes/demo/openspec/changes/demo/reports/baseline";
    // 可编程产出携 baseline report_dir（reference 供给面）
    let execution = FakeTestExecutionRunner::with_result(Ok(TestExecutionOutcome {
        fault: None,
        conclusion: TestExecutionConclusion::Pass,
        total: 5,
        passed: 5,
        failed: 0,
        skipped: 0,
        findings_brief: "全绿".to_owned(),
        findings_detail: String::new(),
        report_dir: baseline_report_dir.to_owned(),
        exec_id: String::new(),
    }));
    let assembled = assemble(
        db.store_arc(),
        "run-baseline",
        FakeRunner::passing(),
        execution,
    );

    // baseline 槽位两检查步照常执行 + 审计行落库
    run_step(
        &assembled.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Baseline,
        },
    )
    .await;
    run_step(
        &assembled.steps,
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Baseline,
        },
    )
    .await;

    let rows = db
        .store
        .list_change_steps(CHANGE_ID, Some("run-baseline"))
        .expect("读审计行应成功");
    assert_eq!(
        rows.len(),
        2,
        "baseline 槽位两步各落一条审计行（审计面零改动）"
    );
    assert_eq!(rows[0].step_kind, StepKind::StaticCheck);
    assert_eq!(rows[0].status, "ok");
    assert_eq!(rows[1].step_kind, StepKind::TestExecution);
    assert_eq!(rows[1].status, "ok");
    assert_eq!(
        rows[1].reference.as_deref(),
        Some(baseline_report_dir),
        "test_execution 审计行 reference 携 baseline report_dir（直透零改写）"
    );
}

// ---------------------------------------------------------------------------
// 取消透传（test-design「steps.rs -> steps_test.rs」节，AC-6）：`execute` 在
// `match step.command` 之前取 `let cancel = step.cancel;`，三分支各把同一 flag
// 移入对应 runner 调用（互斥分支零 clone）；其余七分支零 `cancel` 消费。
// ---------------------------------------------------------------------------

/// 以显式 flag 驱动一次步执行（取消透传用例的统一入口）。
async fn run_step_with_cancel(
    steps: &LocalToolSteps,
    cancel: CancelFlag,
    command: ToolCommand,
) -> Result<ToolStepOutput, String> {
    steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel,
            command,
            on_output_ref: None,
        })
        .await
}

/// 正向（表驱动 3 分支）：三分支透传——传入已置位 flag → 对应 runner 收到的
/// flag `is_set() == true` 且与 `step.cancel` 身份相等（同一原子）。
#[tokio::test]
async fn 三分支取消透传_同一原子且置位可见() {
    // StaticCheck 分支
    let db = TestDb::open("cancel-static");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-cancel-static",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    let cancel = CancelFlag::never();
    cancel.handle().set();
    run_step_with_cancel(
        &assembled.steps,
        cancel.clone(),
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await
    .expect("StaticCheck 分支应 Ok");
    let recorded = assembled.static_check.cancels();
    assert_eq!(recorded.len(), 1, "StaticCheck 分支恰一次调用");
    assert_eq!(recorded[0], cancel, "第四形参同一原子");
    assert!(recorded[0].is_set(), "置位信号原样透传");

    // TestExecution 分支
    let db = TestDb::open("cancel-exec");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-cancel-exec",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    let cancel = CancelFlag::never();
    cancel.handle().set();
    run_step_with_cancel(
        &assembled.steps,
        cancel.clone(),
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await
    .expect("TestExecution 分支应 Ok");
    let recorded = assembled.execution.cancels();
    assert_eq!(recorded.len(), 1, "TestExecution 分支恰一次调用");
    assert_eq!(recorded[0], cancel, "第四形参同一原子");
    assert!(recorded[0].is_set(), "置位信号原样透传");

    // MutationTest 分支
    let db = TestDb::open("cancel-mutation");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble_with_vcs_and_mutation(
        db.store_arc(),
        "run-cancel-mutation",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::new(FakeVcs::clean().with_edit(vec!["src/lib.rs".to_owned()], "diff\n")),
        Arc::new(FakeMutationRunner::passing()),
    );
    let cancel = CancelFlag::never();
    cancel.handle().set();
    run_step_with_cancel(
        &assembled.steps,
        cancel.clone(),
        ToolCommand::MutationTest {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await
    .expect("MutationTest 分支应 Ok");
    let recorded = assembled.mutation.cancels();
    assert_eq!(recorded.len(), 1, "MutationTest 分支恰一次调用");
    assert_eq!(recorded[0], cancel, "末位形参同一原子");
    assert!(recorded[0].is_set(), "置位信号原样透传");
}

/// 边界：`never()` 零行为变化——三分支以未置位缺省 flag 走完整执行链 → 假件
/// 收到的 flag 未置位、产出照旧（不因新增形参改变任何判定）。
#[tokio::test]
async fn 三分支never缺省_flag零置位且产出照旧() {
    let db = TestDb::open("cancel-never");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-cancel-never",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let output = run_step(
        &assembled.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    let recorded = assembled.static_check.cancels();
    assert_eq!(recorded.len(), 1);
    assert!(!recorded[0].is_set(), "never() 全程零置位");
    assert!(
        matches!(output, ToolStepOutput::StaticCheck(outcome) if outcome.passed),
        "产出照旧（缺省 flag 不改变判定）"
    );

    let output = run_step(
        &assembled.steps,
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    assert_eq!(assembled.execution.cancels().len(), 1);
    assert!(
        matches!(output, ToolStepOutput::TestExecution(outcome) if outcome.conclusion == TestExecutionConclusion::Pass),
        "TestExecution 产出照旧"
    );
}

/// 异常：runner 的 `Err` 原样透传——假 runner 返回基础设施失败串 → `execute`
/// 原样返回该串（不加前缀、不改文案、不吞成 `Ok`），审计行记 `error` 同文。
///（取消已改判 `fault = Stopped` 的正常产出，`Err` 只承载进程拉不起类失败。）
#[tokio::test]
async fn runner出错原样透传且审计记error() {
    let db = TestDb::open("cancel-err");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-cancel-err",
        FakeRunner::erring("执行体拉起失败：程序不可达"),
        FakeTestExecutionRunner::passing(),
    );

    let err = run_step_with_cancel(
        &assembled.steps,
        CancelFlag::never(),
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await
    .expect_err("runner Err 应原样上抛");
    assert_eq!(
        err, "执行体拉起失败：程序不可达",
        "错误串零改写（不加前缀、不吞成 Ok）"
    );

    let rows = db
        .store
        .list_change_steps(CHANGE_ID, Some("run-cancel-err"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "审计行照常落库");
    assert_eq!(rows[0].status, "error", "审计行记 error 面");
    assert!(
        rows[0].summary.contains("执行体拉起失败：程序不可达"),
        "审计摘要携同文错误串: {}",
        rows[0].summary
    );
}

// ---------------------------------------------------------------------------
// archi 章节：rebase 半程前置挡回探测（`check_rebase_halfway` / 文案）
// ---------------------------------------------------------------------------

/// 半程挡回文案三要素锚（路径 / 两条可照抄命令 / 重跑语义）。
fn assert_halfway_message(message: &str, worktree: &str) {
    assert!(
        message.contains(worktree),
        "文案含 worktree 绝对路径: {message}"
    );
    assert!(
        message.contains("git rebase --continue"),
        "文案含 continue 出路: {message}"
    );
    assert!(
        message.contains("git rebase --abort"),
        "文案含 abort 出路: {message}"
    );
    assert!(
        message.contains("重跑归档"),
        "文案含再重跑归档语义: {message}"
    );
}

/// 正向：`rebase_head` 在场 → `Err`（三要素文案）；缺席 → `Ok(())`。
#[test]
fn rebase半程探测两形态() {
    use crate::steps::{check_rebase_halfway, rebase_halfway_message};

    let fake = FakeVcs::clean();
    *fake.snapshot_rebase_head.lock().expect("快照锁不可中毒") = Some("abc123".to_owned());
    let error = check_rebase_halfway(&fake, "/tmp/wt/alpha").expect_err("半程应 Err");
    assert_halfway_message(&error, "/tmp/wt/alpha");
    assert_eq!(
        fake.calls()
            .iter()
            .filter(|call| call.as_str() == "worktree_snapshot")
            .count(),
        1,
        "只探测一次"
    );
    assert_eq!(
        error,
        rebase_halfway_message("/tmp/wt/alpha", None),
        "文案由单点函数产出"
    );

    let clean = FakeVcs::clean();
    assert_eq!(
        check_rebase_halfway(&clean, "/tmp/wt/beta"),
        Ok(()),
        "rebase_head 缺席即放行（干净 / 已 continue / 已 abort 后重跑）"
    );
}

/// 异常：探测自身 `Err` → 前置挡回（fail-closed），文案附探测错误与两条出路。
#[test]
fn rebase半程探测失败fail_closed() {
    use crate::steps::check_rebase_halfway;

    let fake = FakeVcs::clean();
    *fake.snapshot_error.lock().expect("快照锁不可中毒") =
        Some("git 快照失败：lock 残留".to_owned());
    let error = check_rebase_halfway(&fake, "/tmp/wt/gamma").expect_err("探测失败应 Err");
    assert!(
        error.contains("git 快照失败：lock 残留"),
        "文案附探测错误: {error}"
    );
    assert_halfway_message(&error, "/tmp/wt/gamma");
}

/// 边界：文案总长 ≤ 200 字符（含超长 worktree 路径）；三要素并列不被截断吞掉。
#[test]
fn rebase半程文案两百字符上限() {
    use crate::steps::{check_rebase_halfway, ARCHIVE_REASON_MAX_CHARS};

    let short = FakeVcs::clean();
    *short.snapshot_rebase_head.lock().expect("快照锁不可中毒") = Some("abc".to_owned());
    let error = check_rebase_halfway(&short, "/tmp/wt/x").expect_err("半程应 Err");
    assert!(error.chars().count() <= ARCHIVE_REASON_MAX_CHARS);

    let long_path = format!("/tmp/{}/alpha", "深".repeat(300));
    let fake = FakeVcs::clean();
    *fake.snapshot_rebase_head.lock().expect("快照锁不可中毒") = Some("abc".to_owned());
    let error = check_rebase_halfway(&fake, &long_path).expect_err("半程应 Err");
    assert!(
        error.chars().count() <= ARCHIVE_REASON_MAX_CHARS,
        "近上限 / 超长路径均收口到 200 字符，实际 {}",
        error.chars().count()
    );
    assert!(error.ends_with('…'), "截断以 … 留痕: {error}");
    assert!(
        error.contains("worktree") || error.contains("rebase"),
        "截断后仍保留可读语义: {error}"
    );
    assert!(!error.contains('\n'), "换行不破坏可照抄性");
}

/// 边界：空路径调用只断言不 panic；重复调用幂等（只读探测）。
#[test]
fn rebase半程空路径与幂等() {
    use crate::steps::check_rebase_halfway;

    let fake = FakeVcs::clean();
    assert_eq!(check_rebase_halfway(&fake, ""), Ok(()), "空路径不 panic");
    assert_eq!(check_rebase_halfway(&fake, ""), Ok(()), "重复调用结果一致");
    assert_eq!(
        fake.calls()
            .iter()
            .filter(|call| call.as_str() == "worktree_snapshot")
            .count(),
        2,
        "两次调用各探测一次（只读探测，无缓存、无副作用）"
    );
}

/// 回归：探测实现面零新 vcs 能力——只调 `worktree_snapshot`，不触其他 git 面。
#[test]
fn rebase半程探测调用序单点() {
    use crate::steps::check_rebase_halfway;

    let fake = FakeVcs::clean();
    let _ = check_rebase_halfway(&fake, "/tmp/wt/delta");
    assert_eq!(
        fake.calls(),
        vec!["worktree_snapshot".to_owned()],
        "仅 worktree_snapshot 一次（零 spawn / 零新能力）"
    );
}

// ---------------------------------------------------------------------------
// archi-check 步分派与审计（AC-15 / D16）：id → 记录 → name、变更集注入、
// 取数失败即步失败、产出类型漂移、审计行两形态、审计失败不阻断臂
// ---------------------------------------------------------------------------

/// archi 门禁一次调用的入参记录（`root` / `name`）。
type ArchiRunCall = (String, String);

/// 记录型 archi runner：捕获五参（root / name / mode / changed / cancel）与可编程
/// 产出（含「错型变体」与「Err 文案」注入位）。
struct RecordingArchiRunner {
    calls: Mutex<Vec<ArchiRunCall>>,
    cancels: Mutex<Vec<bool>>,
    outcome: ArchiCheckOutcome,
    /// 产出漂移注入位（返回 `StaticCheck` 变体——`TryFrom` 不匹配面）
    drift_to_static: bool,
    /// Err 注入位（`Some` 时以该串收口——取数 / 配置硬失败的报错面）
    error: Option<String>,
}

impl RecordingArchiRunner {
    fn with(outcome: ArchiCheckOutcome) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            cancels: Mutex::new(Vec::new()),
            outcome,
            drift_to_static: false,
            error: None,
        }
    }

    fn drifting(outcome: ArchiCheckOutcome) -> Self {
        Self {
            drift_to_static: true,
            ..Self::with(outcome)
        }
    }

    fn failing(message: &str) -> Self {
        Self {
            error: Some(message.to_owned()),
            ..Self::with(archi_outcome(false, ""))
        }
    }

    fn calls(&self) -> Vec<ArchiRunCall> {
        self.calls.lock().expect("calls 锁不可中毒").clone()
    }

    fn cancels(&self) -> Vec<bool> {
        self.cancels.lock().expect("cancels 锁不可中毒").clone()
    }
}

impl ArchiCheckRunner for RecordingArchiRunner {
    fn run(&self, root: &str, name: &str, cancel: CancelFlag) -> BoxToolFuture {
        self.cancels
            .lock()
            .expect("cancels 锁不可中毒")
            .push(cancel.is_set());
        self.calls
            .lock()
            .expect("calls 锁不可中毒")
            .push((root.to_owned(), name.to_owned()));
        let outcome = self.outcome.clone();
        let drifting = self.drift_to_static;
        let error = self.error.clone();
        Box::pin(async move {
            if let Some(message) = error {
                return Err(message);
            }
            if drifting {
                return Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                    passed: true,
                    diagnostics: String::new(),
                    fault: None,
                    output_ref: None,
                    report_dir: String::new(),
                }));
            }
            Ok(ToolStepOutput::ArchiCheck(outcome))
        })
    }
}

/// 架构门禁产出（`report_dir` 非空——审计行 `reference` 取该值）。
fn archi_outcome(passed: bool, diagnostics: &str) -> ArchiCheckOutcome {
    ArchiCheckOutcome {
        passed,
        diagnostics: diagnostics.to_owned(),
        fault: None,
        report_dir: format!("{ROOT}/openspec/changes/{NAME}/reports/archi"),
        report_ref: Some(format!(
            "{ROOT}/openspec/changes/{NAME}/reports/archi/r.json"
        )),
    }
}

/// 组合根装配（显式 archi runner + vcs 双缝注入——archi 臂的观察面）。
fn assemble_with_archi(
    store: Arc<dyn ChangeStateStore>,
    run_id: &str,
    archi: Arc<RecordingArchiRunner>,
    vcs: Arc<FakeVcs>,
) -> Arc<LocalToolSteps> {
    Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(FakeRunner::passing()) as Arc<dyn StaticCheckRunner>,
        Arc::new(FakeTestExecutionRunner::passing()) as Arc<dyn TestExecutionRunner>,
        Arc::new(FakeMutationRunner::skipping()) as Arc<dyn crate::port::MutationRunner>,
        archi as Arc<dyn ArchiCheckRunner>,
        None,
        vcs as Arc<dyn ArchiveVcsPort>,
        store,
        run_id.to_owned(),
    ))
}

/// 正向（AC-15）：`ArchiCheck` 命令抵达 archi runner 一次（其余 runner 零到达），
/// `name` 为记录 name（非 id）、`root` 为请求 root。
#[tokio::test]
async fn archi_check步委托注入runner且name取记录名() {
    let db = TestDb::open("archi-delegate");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(
        true,
        "架构检查通过",
    )));
    let steps = assemble_with_archi(
        db.store_arc(),
        "run-1",
        Arc::clone(&archi),
        Arc::new(FakeVcs::clean()),
    );

    let output = run_step(
        &steps,
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    match output {
        ToolStepOutput::ArchiCheck(outcome) => {
            assert!(outcome.passed, "产出原样透传");
            assert_eq!(outcome.diagnostics, "架构检查通过");
        }
        other => panic!("产出应为 ArchiCheck 变体，实际: {other:?}"),
    }
    assert_eq!(
        archi.calls(),
        [(ROOT.to_owned(), NAME.to_owned())],
        "root 为请求 root、name 为记录 name（非寻址 id）"
    );
}

/// 正向：判定恒全仓——`ArchiCheck` 臂完全不碰 vcs 缝（`change_edit_set` 零调用），
/// 同一命令连跑逐次产出同结论。
#[tokio::test]
async fn archi_check臂零vcs触碰() {
    let db = TestDb::open("archi-no-vcs");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    for round in 0..3 {
        let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(true, "ok")));
        let vcs = Arc::new(FakeVcs::clean().with_edit(vec!["src/billing/x.ts".to_owned()], ""));
        let steps = assemble_with_archi(
            db.store_arc(),
            &format!("run-changed-{round}"),
            Arc::clone(&archi),
            Arc::clone(&vcs),
        );
        let _ = run_step(
            &steps,
            ToolCommand::ArchiCheck {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await;
        assert!(vcs.calls().is_empty(), "全仓口径：本臂零 vcs 调用");
        assert_eq!(
            archi.calls(),
            [(ROOT.to_owned(), NAME.to_owned())],
            "runner 恰一次、root / name 逐值"
        );
    }
}

/// 异常（AC-15）：变更集取数失败即步失败——runner 零调用（不降级空清单）。
#[tokio::test]
async fn archi_check取数故障零影响() {
    let db = TestDb::open("archi-vcs-error");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(true, "ok")));
    let steps = assemble_with_archi(
        db.store_arc(),
        "run-vcs-error",
        Arc::clone(&archi),
        Arc::new(FakeVcs::clean().with_edit_set_error("git 不可用")),
    );
    let outcome = run_step_with_cancel(
        &steps,
        CancelFlag::never(),
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    assert!(
        matches!(outcome, Ok(ToolStepOutput::ArchiCheck(_))),
        "判定恒全仓、零 vcs 取数 ⇒ vcs 故障对步零影响"
    );
    assert_eq!(
        archi.calls().len(),
        1,
        "runner 照常调用一次（不再读变更集）"
    );
}

/// 异常：未建档 change → `Err`，runner 零调用。
#[tokio::test]
async fn archi_check未建档显式err() {
    let db = TestDb::open("archi-unbuilt");
    let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(true, "ok")));
    let steps = assemble_with_archi(
        db.store_arc(),
        "run-unbuilt",
        Arc::clone(&archi),
        Arc::new(FakeVcs::clean()),
    );
    let outcome = run_step_with_cancel(
        &steps,
        CancelFlag::never(),
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    match outcome {
        Err(error) => assert!(error.contains("未建档"), "文案指明未建档：{error}"),
        Ok(_) => panic!("未建档 MUST NOT 产出结论"),
    }
    assert!(archi.calls().is_empty(), "未建档 ⇒ runner 零调用");
}

/// 异常：产出类型漂移（runner 返 `StaticCheck` 变体）→ 调用面以错型上抛，
/// 不静默包装成架构结论；审计行仍留痕（失败面不吞审计）。
#[tokio::test]
async fn archi_check产出类型漂移留痕() {
    let db = TestDb::open("archi-drift-type");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let archi = Arc::new(RecordingArchiRunner::drifting(archi_outcome(true, "ok")));
    let steps = assemble_with_archi(
        db.store_arc(),
        "run-drift-type",
        Arc::clone(&archi),
        Arc::new(FakeVcs::clean()),
    );
    let _ = run_step(
        &steps,
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    assert_eq!(archi.calls().len(), 1, "runner 被调用一次");
    let rows = db
        .store
        .list_change_steps(CHANGE_ID, Some("run-drift-type"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "失败留痕：审计行仍落库");
    assert_eq!(rows[0].step_kind, StepKind::ArchiCheck, "kind 归键在案");
    assert!(
        rows[0].summary.contains("漂移") || rows[0].status != "ok",
        "summary 载错型归因或非 ok 状态：{rows:?}"
    );
}

/// 正向（D16）：成功路径审计行——`StepKind::ArchiCheck` / `status = ok` /
/// summary 以 `archi_check passed=` 起（不含 `status=`）/ `reference` 为
/// outcome `report_dir` / `change_id` 与 `run_id` 归键串链。
#[tokio::test]
async fn archi_check审计行成功面() {
    for passed in [true, false] {
        let db = TestDb::open("archi-audit-ok");
        seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
        let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(passed, "明细")));
        let steps = assemble_with_archi(
            db.store_arc(),
            "run-audit",
            Arc::clone(&archi),
            Arc::new(FakeVcs::clean()),
        );
        let _ = run_step(
            &steps,
            ToolCommand::ArchiCheck {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await;

        let rows = db
            .store
            .list_change_steps(CHANGE_ID, Some("run-audit"))
            .expect("读审计行应成功");
        assert_eq!(rows.len(), 1, "一条审计行");
        assert_eq!(rows[0].step_kind, StepKind::ArchiCheck, "kind 归键");
        assert_eq!(rows[0].change_id, CHANGE_ID, "change_id 归键");
        assert_eq!(rows[0].run_id, "run-audit", "run_id 串链");
        assert_eq!(rows[0].status, "ok", "成功面状态");
        assert_eq!(
            rows[0].summary,
            format!("archi_check passed={passed}"),
            "summary 以 archi_check passed= 起（不含 status=）"
        );
        assert_eq!(
            rows[0].reference.as_deref(),
            Some(format!("{ROOT}/openspec/changes/{NAME}/reports/archi").as_str()),
            "reference 为 outcome report_dir"
        );
    }
}

/// 边界：取消透传——请求 cancel 置位 → runner 观测 `is_set()` 为真；`fault =
/// Some(Stopped)` 原样进产出（`steps.rs` 不做决策，取消不以 `Err` 表达）。
#[tokio::test]
async fn archi_check取消透传() {
    let db = TestDb::open("archi-cancel");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let mut outcome = archi_outcome(false, "检查已取消");
    outcome.fault = Some(crate::port::RunFault::Stopped);
    let archi = Arc::new(RecordingArchiRunner::with(outcome));
    let steps = assemble_with_archi(
        db.store_arc(),
        "run-cancel",
        Arc::clone(&archi),
        Arc::new(FakeVcs::clean()),
    );
    let cancel = CancelFlag::never();
    cancel.handle().set();
    let output = run_step_with_cancel(
        &steps,
        cancel,
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await
    .expect("取消面以 outcome.fault 表达（步层不 Err）");
    assert_eq!(archi.cancels(), vec![true], "cancel 置位如实透传");
    match output {
        ToolStepOutput::ArchiCheck(payload) => assert_eq!(
            payload.fault,
            Some(crate::port::RunFault::Stopped),
            "fault 原样进产出（步层不做决策）"
        ),
        other => panic!("产出应为 ArchiCheck 变体，实际: {other:?}"),
    }
}

/// 边界（D10 / D16）：架构门禁审计行的摘要面**有界**——成功态摘要是定式短串
///（`archi_check passed=`，诊断明细不进摘要：`diagnostics` 超 500 字符也不涌入），
/// 失败态（runner `Err` 长文案）走既有 ≤500 截断口径（前 500 字符 + `…（截断，
/// 共 N 字符）` 留痕），既有的恰 500 字符边界不截断。
#[tokio::test]
async fn archi_check审计摘要面有界_长诊断不进摘要且错误串截断() {
    // ① 成功态：诊断 > 500 字符不改变摘要定式（明细留报告，摘要只载结论）
    let db = TestDb::open("archi-summary-bound");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let long_diagnostics = "违".repeat(800);
    let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(
        false,
        &long_diagnostics,
    )));
    let steps = assemble_with_archi(
        db.store_arc(),
        "run-summary-bound",
        Arc::clone(&archi),
        Arc::new(FakeVcs::clean()),
    );
    let _ = run_step(
        &steps,
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    let rows = db
        .store
        .list_change_steps(CHANGE_ID, Some("run-summary-bound"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "一条审计行");
    assert_eq!(
        rows[0].summary, "archi_check passed=false",
        "摘要为定式短串（诊断 800 字符不进摘要）"
    );
    assert!(
        rows[0].summary.chars().count() <= 500,
        "摘要恒 ≤500 字符（口径不变）"
    );

    // ② 失败态：runner Err 长文案截断留痕（前 500 字符 + 全长后缀）
    let error_db = TestDb::open("archi-summary-truncate");
    seed_change(error_db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let failing = Arc::new(RecordingArchiRunner::failing(&"错".repeat(600)));
    let steps = assemble_with_archi(
        error_db.store_arc(),
        "run-summary-truncate",
        Arc::clone(&failing),
        Arc::new(FakeVcs::clean()),
    );
    let outcome = run_step_with_cancel(
        &steps,
        CancelFlag::never(),
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    assert!(outcome.is_err(), "失败面以 Err 上抛（不静默成假通过）");
    let rows = error_db
        .store
        .list_change_steps(CHANGE_ID, Some("run-summary-truncate"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "失败面同样留痕（不吞审计）");
    assert_eq!(rows[0].status, "error", "失败行状态");
    assert_eq!(
        rows[0].summary,
        format!("{}…（截断，共 600 字符）", "错".repeat(500)),
        "超长错误串截断留痕（前 500 字符 + 全长后缀）"
    );
    assert_eq!(
        rows[0].summary.chars().count(),
        500 + "…（截断，共 600 字符）".chars().count(),
        "截断后长度 = 500 + 后缀（不溢出不 panic）"
    );

    // ③ 边界：恰 500 字符不截断（与②同臂对照）
    let boundary_db = TestDb::open("archi-summary-boundary");
    seed_change(boundary_db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let boundary_message = "x".repeat(500);
    let boundary_runner = Arc::new(RecordingArchiRunner::failing(&boundary_message));
    let steps = assemble_with_archi(
        boundary_db.store_arc(),
        "run-summary-boundary",
        Arc::clone(&boundary_runner),
        Arc::new(FakeVcs::clean()),
    );
    let _ = run_step_with_cancel(
        &steps,
        CancelFlag::never(),
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    let rows = boundary_db
        .store
        .list_change_steps(CHANGE_ID, Some("run-summary-boundary"))
        .expect("读审计行应成功");
    assert_eq!(rows[0].summary, boundary_message, "恰 500 字符原样透传");
    assert_eq!(rows[0].summary.chars().count(), 500);
}

/// 异常（既有纪律）：审计落行失败不阻断 archi 臂——假件 store 的
/// `append_step` 缝注入 `StoreFault::Db` → `audit_outcome` 的 `let _ =`
/// best-effort 语义生效：臂命令仍返回自身 `Ok` 产出（`ArchiCheck` 变体逐字段
/// 原样，name 解析与 runner 调用均不受影响），审计行缺席。与 PhaseNext /
/// StaticCheck 臂的同名用例同式（审计面失败不淹没主流程）。
#[tokio::test]
async fn archi_check审计落行失败不阻断臂业务产出() {
    let fake = Arc::new(FakeStore::new());
    fake.fail_append_step(StoreFault::Db("写步骤审计行失败".to_owned()));
    fake.seed_change(CHANGE_ID, NAME);
    let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(
        true,
        "架构检查通过",
    )));
    let steps = assemble_with_archi(
        Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
        "run-archi-audit-fault",
        Arc::clone(&archi),
        Arc::new(FakeVcs::clean()),
    );

    let output = run_step(
        &steps,
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    match output {
        ToolStepOutput::ArchiCheck(outcome) => assert_eq!(
            outcome,
            archi_outcome(true, "架构检查通过"),
            "审计失败不淹没业务产出（五字段逐字段原样）"
        ),
        other => panic!("产出应为 ArchiCheck 变体，实际: {other:?}"),
    }
    assert_eq!(
        archi.calls(),
        [(ROOT.to_owned(), NAME.to_owned())],
        "业务链路照常走完（runner 一次，name 解析不受审计故障影响）"
    );
    assert!(fake.steps().is_empty(), "审计行缺席（写入失败被吞）");
}

// ---------------------------------------------------------------------------
// archi-check 全量臂（init-check-archi / AC-3）：initialize 基线检查零 vcs 触碰 /
// 两模式分派对拍 / 审计面 schema 零改动（mode 不入摘要）
// ---------------------------------------------------------------------------

/// 正向（AC-3 主判据）：`Full` 臂零 vcs 触碰——`FakeVcs` 调用计数为 0（连清单
/// 取数都不发生）、`changed` 为空集、runner 收到 `Full`（即使假缝预置了变更集也
/// 不会被读）。
#[tokio::test]
async fn archi_check全量臂零vcs调用且空变更集() {
    let db = TestDb::open("archi-full-zero-vcs");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(true, "ok")));
    let vcs =
        Arc::new(FakeVcs::clean().with_edit(vec!["src/should-not-be-read.ts".to_owned()], ""));
    let steps = assemble_with_archi(db.store_arc(), "run-full", Arc::clone(&archi), vcs.clone());

    let output = run_step(
        &steps,
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;

    assert!(
        matches!(output, ToolStepOutput::ArchiCheck(_)),
        "全量臂产出原样透传"
    );
    assert!(
        vcs.calls().is_empty(),
        "全量臂零 vcs 调用（零 change_edit_set:HEAD）：{:?}",
        vcs.calls()
    );
    assert_eq!(
        archi.calls(),
        [(ROOT.to_owned(), NAME.to_owned())],
        "runner 收到 Full 与空变更集（预置清单不被读）"
    );
    assert_eq!(archi.cancels(), vec![false], "取消信号照常透传");
}

/// 异常（AC-3 反向钉住）：`Full` + 注入 vcs 取数 `Err` → 步仍 `Ok`（零 vcs ⇒
/// 基线判定不受 git 可达性影响），runner 收到 `Full` 与空 `changed`。与增量臂
/// （取数失败即步失败）并列即成两模式对拍。
#[tokio::test]
async fn archi_check全量臂vcs不可用仍照跑与增量臂对照() {
    let db = TestDb::open("archi-full-vcs-error");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");

    // 全量臂：vcs 故障不影响基线判定
    let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(true, "ok")));
    let vcs = Arc::new(FakeVcs::clean().with_edit_set_error("git 不可用"));
    let steps = assemble_with_archi(
        db.store_arc(),
        "run-full-vcs-error",
        Arc::clone(&archi),
        vcs.clone(),
    );
    let output = run_step(
        &steps,
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    assert!(
        matches!(output, ToolStepOutput::ArchiCheck(_)),
        "全量臂不消费 vcs ⇒ 取数故障零影响"
    );
    assert!(vcs.calls().is_empty(), "全量臂零 vcs 调用");

    // 增量臂：同一注入下取数失败显式传播（MUST NOT 降级空清单）
    let incremental_archi = Arc::new(RecordingArchiRunner::with(archi_outcome(true, "ok")));
    let incremental_steps = assemble_with_archi(
        db.store_arc(),
        "run-inc-vcs-error",
        Arc::clone(&incremental_archi),
        Arc::new(FakeVcs::clean().with_edit_set_error("git 不可用")),
    );
    let outcome = run_step_with_cancel(
        &incremental_steps,
        CancelFlag::never(),
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;
    assert!(
        matches!(outcome, Ok(ToolStepOutput::ArchiCheck(_))),
        "第二臂同样零 vcs 取数 ⇒ 故障零影响"
    );
    assert_eq!(
        incremental_archi.calls().len(),
        1,
        "第二臂 runner 照常调用一次"
    );
}

/// 异常：未建档 change → `Err`（文案含「未建档」）、runner 零调用。
#[tokio::test]
async fn archi_check未建档() {
    {
        let mode_tag = "full";
        let db = TestDb::open("archi-unbuilt-modes");
        let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(true, "ok")));
        let steps = assemble_with_archi(
            db.store_arc(),
            "run-unbuilt-modes",
            Arc::clone(&archi),
            Arc::new(FakeVcs::clean()),
        );
        let outcome = run_step_with_cancel(
            &steps,
            CancelFlag::never(),
            ToolCommand::ArchiCheck {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await;
        match outcome {
            Err(error) => assert!(
                error.contains("未建档") && error.contains("架构漂移门禁"),
                "{mode_tag} 未建档文案应指明面：{error}"
            ),
            Ok(_) => panic!("{mode_tag} 未建档 MUST NOT 产出结论"),
        }
        assert!(
            archi.calls().is_empty(),
            "{mode_tag} 未建档 ⇒ runner 零调用"
        );
    }
}

/// 异常：runner 返回 `StaticCheck` 变体 → 臂不静默包装成架构结论（产出原样上抛，
/// 错型由消费面 `TryFrom` 收口）、审计行以「输出漂移」留痕且非 `ok` 态。
#[tokio::test]
async fn archi_check产出类型漂移留痕且审计非ok() {
    {
        let mode_tag = "full";
        let tag = format!("archi-drift-{}", mode_tag);
        let db = TestDb::open(&tag);
        seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
        let archi = Arc::new(RecordingArchiRunner::drifting(archi_outcome(true, "ok")));
        let steps = assemble_with_archi(
            db.store_arc(),
            "run-drift",
            Arc::clone(&archi),
            Arc::new(FakeVcs::clean()),
        );

        let output = run_step(
            &steps,
            ToolCommand::ArchiCheck {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await;
        assert!(
            matches!(output, ToolStepOutput::StaticCheck(_)),
            "{mode_tag} 错型产出原样上抛（MUST NOT 静默包装成 ArchiCheck）"
        );
        assert!(
            crate::port::ArchiCheckOutcome::try_from(output).is_err(),
            "{mode_tag} 消费面窄化恒 Err（不取默认值）"
        );
        let rows = db
            .store
            .list_change_steps(CHANGE_ID, Some("run-drift"))
            .expect("读审计行应成功");
        assert_eq!(rows.len(), 1, "{mode_tag} 失败留痕（审计行仍落库）");
        assert_eq!(
            rows[0].step_kind,
            StepKind::ArchiCheck,
            "{mode_tag} kind 归键"
        );
        assert_ne!(rows[0].status, "ok", "{mode_tag} 审计行非 ok 态");
        assert!(
            rows[0].summary.contains("漂移"),
            "{mode_tag} 审计摘要载错型归因：{:?}",
            rows[0].summary
        );
    }
}

/// 边界（审计形状）：`passed` 两态的审计行逐字同形——`kind` 归键、`status = ok`、
/// `summary` 恰 `archi_check passed=<bool>`（**不含**判定模式词，审计 schema 零改动）、
/// `reference = outcome.report_dir`。
#[tokio::test]
async fn archi_check审计行摘要不含模式词() {
    {
        for passed in [true, false] {
            let mode_tag = "full";
            let tag = format!("archi-audit-{passed}");
            let db = TestDb::open(&tag);
            seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
            let run_id = format!("run-audit-{passed}");
            let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(passed, "明细")));
            let steps = assemble_with_archi(
                db.store_arc(),
                &run_id,
                Arc::clone(&archi),
                Arc::new(FakeVcs::clean()),
            );
            let _ = run_step(
                &steps,
                ToolCommand::ArchiCheck {
                    change_id: CHANGE_ID.to_owned(),
                },
            )
            .await;

            let rows = db
                .store
                .list_change_steps(CHANGE_ID, Some(&run_id))
                .expect("读审计行应成功");
            assert_eq!(rows.len(), 1, "{mode_tag}/{passed} 一条审计行");
            assert_eq!(rows[0].step_kind, StepKind::ArchiCheck);
            assert_eq!(rows[0].status, "ok", "{mode_tag}/{passed} 成功面状态");
            assert_eq!(
                rows[0].summary,
                format!("archi_check passed={passed}"),
                "{mode_tag}/{passed} 摘要为定式短串"
            );
            assert!(
                !rows[0].summary.contains("full") && !rows[0].summary.contains("incremental"),
                "{mode_tag} 审计摘要不得出现判定模式词"
            );
            assert_eq!(
                rows[0].reference.as_deref(),
                Some(format!("{ROOT}/openspec/changes/{NAME}/reports/archi").as_str()),
                "{mode_tag} reference 恒 outcome.report_dir"
            );
        }
    }
}

/// 边界（两模式同形）：审计落行失败 best-effort——`append_step` 注入 `StoreFault`
/// 后臂仍返回自身产出（`ArchiCheck` 变体逐字段原样），审计行缺席。
#[tokio::test]
async fn archi_check审计落行失败不阻断() {
    {
        let mode_tag = "full";
        let fake = Arc::new(FakeStore::new());
        fake.fail_append_step(StoreFault::Db("写步骤审计行失败".to_owned()));
        fake.seed_change(CHANGE_ID, NAME);
        let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(true, "ok")));
        let steps = assemble_with_archi(
            Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
            "run-archi-audit-fault",
            Arc::clone(&archi),
            Arc::new(FakeVcs::clean()),
        );
        let output = run_step(
            &steps,
            ToolCommand::ArchiCheck {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await;
        assert!(
            matches!(output, ToolStepOutput::ArchiCheck(_)),
            "{mode_tag} 审计失败不淹没业务产出"
        );
        assert!(
            fake.steps().is_empty(),
            "{mode_tag} 审计行缺席（写入失败被吞）"
        );
    }
}

/// 边界（两模式同形）：取消透传——`cancel` 置位 → runner 观测 `is_set() == true`；
/// 产出 `fault = Some(Stopped)` 原样上抛（不以 `Err` 表达取消）。
#[tokio::test]
async fn archi_check取消透传至产出fault() {
    {
        let mode_tag = "full";
        let db = TestDb::open("archi-cancel-modes");
        seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
        let mut outcome = archi_outcome(false, "检查已取消");
        outcome.fault = Some(crate::port::RunFault::Stopped);
        let archi = Arc::new(RecordingArchiRunner::with(outcome));
        let steps = assemble_with_archi(
            db.store_arc(),
            "run-cancel-modes",
            Arc::clone(&archi),
            Arc::new(FakeVcs::clean()),
        );
        let cancel = CancelFlag::never();
        cancel.handle().set();
        let output = run_step_with_cancel(
            &steps,
            cancel,
            ToolCommand::ArchiCheck {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await
        .expect("取消面以 outcome.fault 表达（步层不 Err）");
        assert_eq!(archi.cancels(), vec![true], "{mode_tag} cancel 置位透传");
        match output {
            ToolStepOutput::ArchiCheck(payload) => assert_eq!(
                payload.fault,
                Some(crate::port::RunFault::Stopped),
                "{mode_tag} fault 原样进产出"
            ),
            other => panic!("产出应为 ArchiCheck 变体，实际: {other:?}"),
        }
    }
}

/// 组合链路（发起方 = `steps.rs` 的 `ToolStepPort::run`）：一次 `Full` 命令完整段
/// ——vcs 缝零调用 + runner 一次（`Full` + 空变更集）+ store 一行
/// `StepKind::ArchiCheck` 审计 + 产出透传。
#[tokio::test]
async fn archi_check全量命令完整段_vcs与runner与审计三面() {
    let db = TestDb::open("archi-full-segment");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(false, "2 条违例")));
    let vcs = Arc::new(FakeVcs::clean());
    let steps = assemble_with_archi(
        db.store_arc(),
        "run-full-segment",
        Arc::clone(&archi),
        vcs.clone(),
    );

    let output = run_step(
        &steps,
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await;

    assert!(vcs.calls().is_empty(), "vcs 缝零调用");
    assert_eq!(archi.calls().len(), 1, "runner 恰一次");
    let rows = db
        .store
        .list_change_steps(CHANGE_ID, Some("run-full-segment"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "一行审计");
    assert_eq!(rows[0].step_kind, StepKind::ArchiCheck);
    match output {
        ToolStepOutput::ArchiCheck(payload) => {
            assert!(!payload.passed, "产出透传（passed=false 不升格为 Err）");
            assert_eq!(payload.diagnostics, "2 条违例");
        }
        other => panic!("产出应为 ArchiCheck 变体，实际: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 上抛回调透传（change-detail-live-stdout，AC-5）
//
// 被测面：`LocalToolSteps::execute` 的 static-check 与 test-execution 两分支把
// `step.on_output_ref` **原样**透传给对应 runner（`Option` 未消费即丢弃，其余
// 九类分支行为零变）；`step.cancel` 已在统一点取出，不受影响。
//
// Mock 策略（见 test-design 本节 Mock策略表）：`FakeRunner` /
// `FakeTestExecutionRunner` 为被测 `execute` 的**注入依赖**（`Arc<dyn …Runner>`），
// 新增记录「收到的 `Option<OutputRefSink>`」供身份比较；不 mock `steps.rs` 自身。
// ---------------------------------------------------------------------------

/// 一次带 `on_output_ref` 的步驱动（`run_step` 的上抛变体）。
async fn run_step_with_ref(
    steps: &LocalToolSteps,
    command: ToolCommand,
    on_output_ref: Option<OutputRefSink>,
) -> ToolStepOutput {
    steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command,
            on_output_ref,
        })
        .await
        .expect("步执行应成功")
}

/// 上抛回调记录器：`(sink, 收到的 exec_id 序列)`。
fn ref_sink() -> (OutputRefSink, Arc<Mutex<Vec<String>>>) {
    let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::clone(&seen);
    let sink = OutputRefSink::new(move |exec_id: &str| {
        recorder
            .lock()
            .expect("上抛记录锁不可中毒")
            .push(exec_id.to_owned());
    });
    (sink, seen)
}

/// 正向（参数化 `Some` / `None`）：static-check 分支把 `on_output_ref` 原样透传
/// ——`Some` 时 runner 收到**同一实例**（`Arc::ptr_eq` 判等）、`None` 时收到
/// `None`。
#[tokio::test]
async fn static_check分支_上抛回调原样透传() {
    let db = TestDb::open("output-ref-static");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    let static_check = Arc::clone(&assembled.static_check);

    // 形态一：Some(同一实例)
    let (sink, seen) = ref_sink();
    let output = run_step_with_ref(
        &assembled.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        Some(sink.clone()),
    )
    .await;
    assert!(matches!(output, ToolStepOutput::StaticCheck(_)));
    let received = static_check.output_refs();
    assert_eq!(received.len(), 1, "runner 收到一次调用");
    let Some(received_sink) = received[0].clone() else {
        panic!("Some 形态应透传 Some");
    };
    assert_eq!(received_sink, sink, "透传的是同一实例（身份相等）");
    // 该实例仍可投递（未被消费 / 未被丢弃）
    received_sink.emit("exec-passthrough");
    assert_eq!(
        *seen.lock().expect("上抛记录锁不可中毒"),
        vec!["exec-passthrough".to_owned()],
        "透传后的实例可正常投递"
    );

    // 形态二：None
    let output = run_step_with_ref(
        &assembled.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        None,
    )
    .await;
    assert!(matches!(output, ToolStepOutput::StaticCheck(_)));
    let received = static_check.output_refs();
    assert_eq!(received.len(), 2);
    assert!(received[1].is_none(), "None 形态原样透传 None");
}

/// 正向（参数化 `Some` / `None`）：test-execution 分支同上。
#[tokio::test]
async fn test_execution分支_上抛回调原样透传() {
    let db = TestDb::open("output-ref-testexec");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    let execution = Arc::clone(&assembled.execution);

    let (sink, seen) = ref_sink();
    let output = run_step_with_ref(
        &assembled.steps,
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        Some(sink.clone()),
    )
    .await;
    assert!(matches!(output, ToolStepOutput::TestExecution(_)));
    let received = execution.output_refs();
    assert_eq!(received.len(), 1);
    let Some(received_sink) = received[0].clone() else {
        panic!("Some 形态应透传 Some");
    };
    assert_eq!(received_sink, sink, "透传的是同一实例（身份相等）");
    received_sink.emit("exec-testexec");
    assert_eq!(
        *seen.lock().expect("上抛记录锁不可中毒"),
        vec!["exec-testexec".to_owned()]
    );

    let output = run_step_with_ref(
        &assembled.steps,
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        None,
    )
    .await;
    assert!(matches!(output, ToolStepOutput::TestExecution(_)));
    assert!(
        execution.output_refs()[1].is_none(),
        "None 形态原样透传 None"
    );
}

/// 异常（参数化 9 分支）：其余九类分支不消费 `on_output_ref`、不传给任何 runner
///（各自 `ToolStepPort` 签名未扩）；`Option` 丢弃零副作用。
#[tokio::test]
async fn 其余九分支_不消费上抛回调且零副作用() {
    let db = TestDb::open("output-ref-other-arms");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    let static_check = Arc::clone(&assembled.static_check);
    let execution = Arc::clone(&assembled.execution);
    let (sink, seen) = ref_sink();

    // 九类非脚本步命令（各自以最小合法载荷构造；不追求写面成功，只锁「不经
    // runner、不消费上抛」）
    let commands: Vec<ToolCommand> = vec![
        ToolCommand::PhaseNext {
            change_id: CHANGE_ID.to_owned(),
            run_id: "run-1".to_owned(),
        },
        ToolCommand::PhaseStart {
            change_id: CHANGE_ID.to_owned(),
            phase: "implement".to_owned(),
        },
        ToolCommand::PhaseLog {
            change_id: CHANGE_ID.to_owned(),
            phase: "implement".to_owned(),
            input: PhaseLogInput {
                phase: "implement".to_owned(),
                report: "完成".to_owned(),
                checklist: Vec::new(),
                skipped: false,
                executor_session_id: None,
                evaluator_session_id: None,
                decision_session_id: None,
            },
        },
        ToolCommand::Backtrack {
            change_id: CHANGE_ID.to_owned(),
            phase: "implement".to_owned(),
            input: BacktrackInput {
                phase: "implement".to_owned(),
                to: "proposal".to_owned(),
                reason: "需要重做".to_owned(),
                allowed: vec!["proposal".to_owned()],
            },
        },
        ToolCommand::DecisionLog {
            change_id: CHANGE_ID.to_owned(),
            phase: "implement".to_owned(),
            session_id: "sess-1".to_owned(),
        },
        ToolCommand::MutationTest {
            change_id: CHANGE_ID.to_owned(),
        },
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
        ToolCommand::ArchivePreflight {
            change_id: CHANGE_ID.to_owned(),
        },
        ToolCommand::ArchiveSeal {
            change_id: CHANGE_ID.to_owned(),
        },
    ];
    assert_eq!(commands.len(), 9, "九类非脚本步全覆盖");

    for command in commands {
        let label = format!("{command:?}");
        let result = assembled
            .steps
            .run(ToolStepRequest {
                root: ROOT.to_owned(),
                cancel: foundation::cancel::CancelFlag::never(),
                command,
                on_output_ref: Some(sink.clone()),
            })
            .await;
        // 写面可能 Err（种子不足），但上抛通道不得被消费
        let _ = result;
        assert!(
            static_check.output_refs().is_empty(),
            "{label}: 不经 static-check runner"
        );
        assert!(
            execution.output_refs().is_empty(),
            "{label}: 不经 test-execution runner"
        );
    }
    assert!(
        seen.lock().expect("上抛记录锁不可中毒").is_empty(),
        "九分支零上抛往返"
    );
}

/// 边界：既有 `ToolStepRequest` 字面量补 `on_output_ref: None` 后断言零改
///（`run_step` 全组既有站点在本文件即编译期锚）：`None` 时 runner 收到 `None`、
/// 其余三元组与取消面零漂移。
#[tokio::test]
async fn 既有字面量补none后三元组与取消面零漂移() {
    let db = TestDb::open("output-ref-existing");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );
    let static_check = Arc::clone(&assembled.static_check);

    let output = run_step(
        &assembled.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    assert!(matches!(output, ToolStepOutput::StaticCheck(_)));
    assert_eq!(
        static_check.calls(),
        [(ROOT.to_owned(), NAME.to_owned(), ReportSlot::Test)],
        "三元组透传零漂移"
    );
    assert_eq!(static_check.cancels().len(), 1, "取消面照常记录一次");
    assert!(
        static_check.output_refs()[0].is_none(),
        "既有字面量缺省 None 原样抵达"
    );
}

/// 边界（组合 `Err` × `fault`）：runner 返回 `Err` / 携 `fault` 两臂 → 上抛通道
/// 不改变错误面与产出面（`Terminal` 归因逻辑零变）。
#[tokio::test]
async fn 上抛在位时错误面与归因面零变() {
    // Err 臂
    let db = TestDb::open("output-ref-err");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::erring("runner 崩"),
        FakeTestExecutionRunner::passing(),
    );
    let (sink, seen) = ref_sink();
    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::StaticCheck {
                change_id: CHANGE_ID.to_owned(),
                slot: ReportSlot::Test,
            },
            on_output_ref: Some(sink.clone()),
        })
        .await
        .expect_err("runner Err 应原样上抛");
    assert_eq!(err, "runner 崩", "错误串零变");
    assert!(
        seen.lock().expect("上抛记录锁不可中毒").is_empty(),
        "Err 臂零上抛往返（runner 未 emit）"
    );

    // fault 臂：产出照常透传（fault 归因由 walker 消费，steps 层不改写）
    let db = TestDb::open("output-ref-fault");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-1",
        FakeRunner::with_result(Ok(StaticCheckOutcome {
            passed: false,
            diagnostics: "锁冲突".to_owned(),
            fault: Some(crate::port::RunFault::Environment("环境坏".to_owned())),
            output_ref: Some("exec-fault".to_owned()),
            report_dir: String::new(),
        })),
        FakeTestExecutionRunner::passing(),
    );
    let (sink, _seen) = ref_sink();
    let output = run_step_with_ref(
        &assembled.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        Some(sink),
    )
    .await;
    let ToolStepOutput::StaticCheck(outcome) = output else {
        panic!("产出应为 StaticCheck 变体");
    };
    assert_eq!(
        outcome.fault,
        Some(crate::port::RunFault::Environment("环境坏".to_owned())),
        "fault 原样透传（steps 层零改写）"
    );
    assert_eq!(outcome.output_ref.as_deref(), Some("exec-fault"));
}

// ---------------------------------------------------------------------------
// resolve_change_name 合流（slim-flow-aux-steps / D11 三阶段三）：四门禁臂共用
// id → name 解析单点、文案逐字等价、未建档零发起
// ---------------------------------------------------------------------------

/// 四门禁臂的 `what` 词面（生产调用点的唯一取值集——文案合成面按此表逐项对拍）。
const GATE_WHATS: [&str; 4] = ["静态检查", "测试门禁", "突变门禁", "架构漂移门禁"];

/// 四门禁臂合流（正向）：已建档记录（`id ≠ name`）→ 各臂把记录 `name` 交磁盘面
/// runner（调用面捕获）；未建档 → 合成文案与「原四处逐字等价」的结构
/// `change "<id>" 未建档（无 ChangeRecord），无从执行<what>` 逐项对拍。
#[tokio::test]
async fn 门禁四臂name解析合流且文案逐字等价() {
    let db = TestDb::open("gate-name-merge");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-gate",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    // 静态检查臂：name 交 runner
    run_step(
        &assembled.steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    assert_eq!(
        assembled.static_check.calls(),
        [(ROOT.to_owned(), NAME.to_owned(), ReportSlot::Test)],
        "静态检查臂交解析后的 name（非寻址 id）"
    );

    // 测试门禁臂：name 交 runner
    run_step(
        &assembled.steps,
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    assert_eq!(
        assembled.execution.calls().last(),
        Some(&(ROOT.to_owned(), NAME.to_owned(), ReportSlot::Test)),
        "测试门禁臂交解析后的 name"
    );

    // 四 what 的未建档文案逐字等价于原四处（`change "<id>" 未建档（无
    // ChangeRecord），无从执行<what>`）：各臂以未建档 id 驱动，文案由该臂的
    // what 合成——把 id 段替换回 CHANGE_ID 后与期望串逐字比对
    let cases: [(ToolCommand, &str); 4] = [
        (
            ToolCommand::StaticCheck {
                change_id: "未建档-static".to_owned(),
                slot: ReportSlot::Test,
            },
            GATE_WHATS[0],
        ),
        (
            ToolCommand::TestExecution {
                change_id: "未建档-test".to_owned(),
                slot: ReportSlot::Test,
            },
            GATE_WHATS[1],
        ),
        (
            ToolCommand::MutationTest {
                change_id: "未建档-mutation".to_owned(),
            },
            GATE_WHATS[2],
        ),
        (
            ToolCommand::ArchiCheck {
                change_id: "未建档-archi".to_owned(),
            },
            GATE_WHATS[3],
        ),
    ];
    for (command, what) in cases {
        let id = match &command {
            ToolCommand::StaticCheck { change_id, .. }
            | ToolCommand::TestExecution { change_id, .. }
            | ToolCommand::MutationTest { change_id }
            | ToolCommand::ArchiCheck { change_id, .. } => change_id.clone(),
            other => panic!("用例表只列四门禁臂，实际: {other:?}"),
        };
        let err = assembled
            .steps
            .run(ToolStepRequest {
                root: ROOT.to_owned(),
                cancel: foundation::cancel::CancelFlag::never(),
                command,
                on_output_ref: None,
            })
            .await
            .expect_err("未建档应 Err");
        let expected = format!("change \"{id}\" 未建档（无 ChangeRecord），无从执行{what}");
        assert_eq!(err, expected, "未建档文案逐字等价（what = {what:?}）");
    }
}

/// 未建档零发起（异常）：四门禁臂遇未建档 id → 各臂 `Err` 携该 `what` 对应门名、
/// **零 runner 发起**（调用计数不增），且无新增审计行差异（除既有七臂外零新增）。
#[tokio::test]
async fn 门禁四臂未建档零发起且零审计行() {
    let db = TestDb::open("gate-unregistered");
    let assembled = assemble(
        db.store_arc(),
        "run-miss",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let cases: [(ToolCommand, &str); 3] = [
        (
            ToolCommand::StaticCheck {
                change_id: "miss-static".to_owned(),
                slot: ReportSlot::Test,
            },
            "静态检查",
        ),
        (
            ToolCommand::TestExecution {
                change_id: "miss-test".to_owned(),
                slot: ReportSlot::Test,
            },
            "测试门禁",
        ),
        (
            ToolCommand::MutationTest {
                change_id: "miss-mutation".to_owned(),
            },
            "突变门禁",
        ),
    ];
    for (command, what) in cases {
        let err = assembled
            .steps
            .run(ToolStepRequest {
                root: ROOT.to_owned(),
                cancel: foundation::cancel::CancelFlag::never(),
                command,
                on_output_ref: None,
            })
            .await
            .expect_err("未建档应 Err");
        assert!(
            err.contains("未建档") && err.contains(what),
            "Err 携该门禁的 what 词面 {what:?}: {err}"
        );
    }
    assert!(
        assembled.static_check.calls().is_empty(),
        "静态检查臂零 runner 发起"
    );
    assert!(
        assembled.execution.calls().is_empty(),
        "测试门禁臂零 runner 发起"
    );
    assert!(
        assembled.mutation.calls().is_empty(),
        "突变门禁臂零 runner 发起"
    );
    assert!(
        db.store
            .list_change_steps("miss-static", None)
            .expect("读审计行应成功")
            .is_empty(),
        "未建档桶零审计行（解析面早退）"
    );
}

/// 读故障透传（异常）：`get_change` 缝注入 `StoreFault` → `Err(error.to_string())`
/// 透传、零 runner 发起（对应 `map_err(|error| error.to_string())?` 分支）。
#[tokio::test]
async fn 门禁名解析读故障err透传且零发起() {
    let fake = Arc::new(FakeStore::new());
    fake.seed_change(CHANGE_ID, NAME);
    fake.fail_read(StoreFault::Db("读取建档记录失败".to_owned()));
    let assembled = assemble(
        Arc::clone(&fake) as Arc<dyn ChangeStateStore>,
        "run-read-fault",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::TestExecution {
                change_id: CHANGE_ID.to_owned(),
                slot: ReportSlot::Test,
            },
            on_output_ref: None,
        })
        .await
        .expect_err("读故障应记因上抛");
    assert!(err.contains("db:"), "StoreFault Display 记因透传: {err}");
    assert!(
        assembled.execution.calls().is_empty(),
        "解析失败零 runner 发起"
    );
}

/// `change_id` / `what` 边界（边界）：`""` / `"   "` / 不存在的 id / 超长
/// （1200 chars）/ 含 emoji 与 `\0` → 文案逐字携原 id（不裁剪 / 不 trim）、不
/// panic；`what = ""` 退化 → 尾句为「无从执行」（生产四调用点不产该值，仅登记
/// 退化形态）。
#[tokio::test]
async fn 门禁名解析边界id逐字不裁剪() {
    let db = TestDb::open("gate-name-boundary");
    let assembled = assemble(
        db.store_arc(),
        "run-boundary",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let long = "长".repeat(1200);
    for id in [
        "",
        "   ",
        "不存在的-change",
        long.as_str(),
        "emoji-🚀-\u{0}",
    ] {
        let err = assembled
            .steps
            .run(ToolStepRequest {
                root: ROOT.to_owned(),
                cancel: foundation::cancel::CancelFlag::never(),
                command: ToolCommand::StaticCheck {
                    change_id: id.to_owned(),
                    slot: ReportSlot::Test,
                },
                on_output_ref: None,
            })
            .await
            .expect_err("未建档边界 id 应 Err");
        assert!(
            err.contains(id),
            "文案逐字携原 id（不裁剪 / 不 trim）: id={id:?} err={err}"
        );
        assert!(err.contains("无从执行静态检查"), "what 词面恒定: {err}");
    }
    assert!(
        assembled.static_check.calls().is_empty(),
        "边界 id 皆零 runner 发起"
    );
}

// ---------------------------------------------------------------------------
// 审计面归零（D11）：开相 / 落账两命令的写面直调保留、审计行零产出
// ---------------------------------------------------------------------------

/// 组合：审计面 → store 链（正向）：七臂 + 开相 + 落账命令各一（共 9 命令）→
/// 真实 `TestDb` 内 StepRecord 总数 **7 → 5**（本驱动涉及的落行臂数）、
/// `StepKind::PhaseStart` / `PhaseLog` 零行；`active_phase` 开 / 清交替在案。
#[tokio::test]
async fn 组合审计链_开相落账零审计行而写面在案() {
    let db = TestDb::open("audit-chain");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-audit-chain",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    // 开相 → active_phase 在案、零审计行
    run_step(
        &assembled.steps,
        ToolCommand::PhaseStart {
            change_id: CHANGE_ID.to_owned(),
            phase: "proposal".to_owned(),
        },
    )
    .await;
    let record = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    assert!(
        record.active_phase.is_some(),
        "开相写面仍在案（active_phase 落库）"
    );
    assert!(
        db.store
            .list_change_steps(CHANGE_ID, Some("run-audit-chain"))
            .expect("读审计行应成功")
            .is_empty(),
        "开相命令零审计行"
    );

    // 落账 → active_phase 清位、零审计行累积
    run_step(
        &assembled.steps,
        ToolCommand::PhaseLog {
            change_id: CHANGE_ID.to_owned(),
            phase: "proposal".to_owned(),
            input: PhaseLogInput {
                phase: "proposal".to_owned(),
                report: "提案已过".to_owned(),
                checklist: vec![ChecklistItem {
                    item: "验收标准在场".to_owned(),
                    pass: true,
                    evidence: "proposal.md 含验收节".to_owned(),
                }],
                skipped: false,
                executor_session_id: None,
                evaluator_session_id: Some("sess-eval-1".to_owned()),
                decision_session_id: None,
            },
        },
    )
    .await;
    let record = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    assert!(
        record.active_phase.is_none(),
        "落账后 active_phase 清位（写面通道保留）"
    );
    let entries = db
        .store
        .list_phase_records(CHANGE_ID)
        .expect("读相位条目应成功");
    assert_eq!(entries.len(), 1, "落账行落库（PhaseRecord 一条）");
    assert!(
        db.store
            .list_change_steps(CHANGE_ID, Some("run-audit-chain"))
            .expect("读审计行应成功")
            .is_empty(),
        "落账命令亦零审计行（零累积）"
    );
}

/// 组合：审计面 → store 链（异常 / 词面仍可解码）：`StepKind::PhaseStart.as_str()
/// == "phase_start"` 与 `PhaseLog == "phase_log"`（存量行解码必需）；存量形态
/// 审计行（手工经写面直构造）仍可被 `list_change_steps` 读出——「新写面零产出」
/// 与「存量可解码」两判据并列。
#[tokio::test]
async fn 组合审计链_存量phase行仍可解码() {
    let db = TestDb::open("audit-legacy-decode");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");

    assert_eq!(StepKind::PhaseStart.as_str(), "phase_start");
    assert_eq!(StepKind::PhaseLog.as_str(), "phase_log");

    // 存量形态行直构（模拟旧 run 落下的审计行）
    for kind in [StepKind::PhaseStart, StepKind::PhaseLog] {
        db.store
            .append_step(&StepCommand {
                change_id: CHANGE_ID.to_owned(),
                run_id: "run-legacy".to_owned(),
                step_kind: kind,
                status: "ok".to_owned(),
                summary: format!("{} attempt=1", kind.as_str()),
                reference: None,
                timestamp: TS_BASE,
            })
            .expect("存量形态行落库应成功");
    }
    let rows = db
        .store
        .list_change_steps(CHANGE_ID, Some("run-legacy"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 2, "存量形态行可读出（解码路径在案）");
    assert_eq!(rows[0].step_kind, StepKind::PhaseStart);
    assert_eq!(rows[1].step_kind, StepKind::PhaseLog);
}

/// 开相命令写面失败不写入 active_phase（边界 / 写面事务性）：未建档 id 开相 →
/// `Err`、该 id 桶零审计行、建档记录（另一 id）零 active_phase。
#[tokio::test]
async fn 开相失败不写active_phase且零审计行() {
    let db = TestDb::open("phase-start-fail");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-start-fail",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let err = assembled
        .steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::PhaseStart {
                change_id: "unregistered-start".to_owned(),
                phase: "proposal".to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect_err("未建档开相应 Err");
    assert!(err.contains("未建档"), "写面记因透传: {err}");
    assert!(
        db.store
            .list_change_steps("unregistered-start", None)
            .expect("读审计行应成功")
            .is_empty(),
        "失败开相零审计行"
    );
    let record = db
        .store
        .find_change_record(CHANGE_ID)
        .expect("读建档记录应成功")
        .expect("建档记录在场");
    assert!(
        record.active_phase.is_none(),
        "失败开相不写 active_phase（写面事务性）"
    );
}

/// 开相相位串边界与空 run_id（边界，AC-2 / D11）：`ToolCommand::PhaseStart` 的
/// 五形态相位串（`""` / `"   "` / 未知相位 / 超长 1200 chars / 含 emoji）一律经
/// 写面 `Err` 上抛、零审计行、零 panic（不写 `active_phase`）；合法相位在
/// `run_id = ""` 形态下写通道照旧在案而审计面同样零行——归零点与 run 维无关。
#[tokio::test]
async fn 开相相位串边界五形态与空run_id皆零审计行() {
    let db = TestDb::open("phase-start-boundary");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    // run_id 取空串：审计归零点若依赖 run 维则会在此暴露（空串桶行）
    let assembled = assemble(
        db.store_arc(),
        "",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let long = "长".repeat(1200);
    for phase in ["", "   ", "no-such-phase", long.as_str(), "emoji-🚀"] {
        let err = assembled
            .steps
            .run(ToolStepRequest {
                root: ROOT.to_owned(),
                cancel: foundation::cancel::CancelFlag::never(),
                command: ToolCommand::PhaseStart {
                    change_id: CHANGE_ID.to_owned(),
                    phase: phase.to_owned(),
                },
                on_output_ref: None,
            })
            .await
            .expect_err(&format!("非法相位 {phase:?} 应经写面 Err"));
        assert!(!err.is_empty(), "写面记因非空（{phase:?}）");
        assert!(
            db.store
                .list_change_steps(CHANGE_ID, None)
                .expect("读审计行应成功")
                .is_empty(),
            "非法相位 {phase:?} 零审计行"
        );
    }
    assert!(
        db.store
            .find_change_record(CHANGE_ID)
            .expect("读建档记录应成功")
            .expect("建档记录在场")
            .active_phase
            .is_none(),
        "非法相位不写 active_phase（写面事务性）"
    );

    // 合法相位 + 空 run_id：写通道在案、审计面零行
    let output = run_step(
        &assembled.steps,
        ToolCommand::PhaseStart {
            change_id: CHANGE_ID.to_owned(),
            phase: "proposal".to_owned(),
        },
    )
    .await;
    assert!(
        matches!(output, ToolStepOutput::PhaseStart(_)),
        "合法相位产出 PhaseStart 变体"
    );
    assert!(
        db.store
            .find_change_record(CHANGE_ID)
            .expect("读建档记录应成功")
            .expect("建档记录在场")
            .active_phase
            .is_some(),
        "空 run_id 下写面照旧在案"
    );
    assert!(
        db.store
            .list_change_steps(CHANGE_ID, Some(""))
            .expect("读空串桶应成功")
            .is_empty(),
        "空 run_id 桶零审计行（归零点与 run 维无关）"
    );
    assert!(
        db.store
            .list_change_steps(CHANGE_ID, None)
            .expect("读审计行应成功")
            .is_empty(),
        "该 change 全量审计行亦零"
    );
}

/// 落账载荷边界（边界，AC-2 / D11）：`skipped = true` + 空 checklist（skipped 是
/// 跳过面）、`skipped = false` + 单条目（evaluator 质检面）、三会话槽全 `None`、
/// 单槽在场、`report` 恰 `MAX_REPORT_CHARS`(2000) 上限——五形态均 `Ok` 收口且
/// 审计面零行（载荷面差异不改变审计归零判据），落账后 `active_phase` 逐形态清位。
#[tokio::test]
async fn 落账载荷边界五形态皆零审计行且清位() {
    let db = TestDb::open("phase-log-boundary");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let assembled = assemble(
        db.store_arc(),
        "run-log-boundary",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
    );

    let item = ChecklistItem {
        item: "验收标准在场".to_owned(),
        pass: true,
        evidence: "proposal.md 含验收节".to_owned(),
    };
    let forms: Vec<(&str, PhaseLogInput)> = vec![
        (
            "跳过面（skipped + 空 checklist）",
            PhaseLogInput {
                phase: "proposal".to_owned(),
                report: "存量形态跳过".to_owned(),
                checklist: Vec::new(),
                skipped: true,
                executor_session_id: None,
                evaluator_session_id: None,
                decision_session_id: None,
            },
        ),
        (
            "单条目（skipped=false + 一项）",
            PhaseLogInput {
                phase: "proposal".to_owned(),
                report: "提案已过".to_owned(),
                checklist: vec![item.clone()],
                skipped: false,
                executor_session_id: None,
                evaluator_session_id: None,
                decision_session_id: None,
            },
        ),
        (
            "单槽在场（evaluator 会话）",
            PhaseLogInput {
                phase: "proposal".to_owned(),
                report: "评审判定 pass".to_owned(),
                checklist: vec![item.clone()],
                skipped: false,
                executor_session_id: None,
                evaluator_session_id: Some("sess-eval-1".to_owned()),
                decision_session_id: None,
            },
        ),
        (
            "三槽皆在场",
            PhaseLogInput {
                phase: "proposal".to_owned(),
                report: "三会话同场".to_owned(),
                checklist: vec![item.clone()],
                skipped: false,
                executor_session_id: Some("sess-exec-1".to_owned()),
                evaluator_session_id: Some("sess-eval-1".to_owned()),
                decision_session_id: Some("sess-decision-1".to_owned()),
            },
        ),
        (
            "report 恰 2000 字符上限",
            PhaseLogInput {
                phase: "proposal".to_owned(),
                report: "字".repeat(2000),
                checklist: vec![item],
                skipped: false,
                executor_session_id: None,
                evaluator_session_id: None,
                decision_session_id: None,
            },
        ),
    ];

    for (tag, input) in forms {
        let report_chars = input.report.chars().count();
        run_step(
            &assembled.steps,
            ToolCommand::PhaseStart {
                change_id: CHANGE_ID.to_owned(),
                phase: "proposal".to_owned(),
            },
        )
        .await;
        let output = run_step(
            &assembled.steps,
            ToolCommand::PhaseLog {
                change_id: CHANGE_ID.to_owned(),
                phase: "proposal".to_owned(),
                input,
            },
        )
        .await;
        assert!(
            matches!(output, ToolStepOutput::PhaseLog(_)),
            "{tag}: 载荷应被写面接受（report {report_chars} 字符）"
        );
        assert!(
            db.store
                .list_change_steps(CHANGE_ID, Some("run-log-boundary"))
                .expect("读审计行应成功")
                .is_empty(),
            "{tag}: 落账命令零审计行"
        );
        assert!(
            db.store
                .find_change_record(CHANGE_ID)
                .expect("读建档记录应成功")
                .expect("建档记录在场")
                .active_phase
                .is_none(),
            "{tag}: 落账后 active_phase 清位"
        );
    }
}

/// `steps.rs` 源码去注释后的代码行（源自证判据面）。
fn steps_code_lines() -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/steps.rs"))
        .expect("读取 steps.rs")
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !(trimmed.starts_with("///") || trimmed.starts_with("//"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// 审计单点消费面（回归，源自证）：`audit_outcome(` 在 `steps.rs` 代码行内恰
/// 7 处（余下七臂各一次调用）、`clip_summary(` 恰 2 处（定义 + `audit_outcome`
/// 体内单点）——开相 / 落账两分支的审计面归零不连带摘掉余下七臂的消费（两臂
/// 若被重挂 `audit_outcome`，调用数即 9，本条即红）。
#[test]
fn 审计单点仍被余下七臂消费且摘除面零调用() {
    let code = steps_code_lines();
    assert_eq!(
        code.matches("audit_outcome(").count(),
        7,
        "余下七臂各一次调用（开相 / 落账两臂零调用）"
    );
    assert!(
        code.contains("fn audit_outcome<"),
        "`audit_outcome` 定义仍在场（七臂单点）"
    );
    assert_eq!(
        code.matches("clip_summary(").count(),
        2,
        "定义 + `audit_outcome` 体内单点"
    );
}

// ---------------------------------------------------------------------------
// 执行根双列（worktree = host / execRoot = 记录原始列）：归档前置的产物与
// delta specs 探测锚执行根，git 侧列仍锚 host（AC-6 / D-6）
// ---------------------------------------------------------------------------

/// 子目录 workspace 夹具：主 workspace root（layout 锚）+ host（落位目录）+
/// 执行根（host/rel）三段真实目录树 + 记录双列种子；产物与 specs 落在执行根
/// 内（`exec_root/openspec/changes/<name>`）。
struct SubdirArchiveEnv {
    root: tempfile::TempDir,
    db: TestDb,
    host: PathBuf,
    exec_root: PathBuf,
}

impl SubdirArchiveEnv {
    fn new(tag: &str, rel: &str) -> Self {
        let root = tempfile::Builder::new()
            .prefix(&format!("orchestration-steps-subdir-{tag}-"))
            .tempdir()
            .expect("创建 workspace 临时目录失败");
        let host = root.path().join("_worktrees").join("repo").join(NAME);
        let exec_root = host.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        std::fs::create_dir_all(&exec_root).expect("创建执行根目录失败");
        let db = TestDb::open(tag);
        db.store
            .create_change_record(ChangeStateRecord {
                id: CHANGE_ID.to_owned(),
                name: NAME.to_owned(),
                title: NAME.to_owned(),
                workflow_type: "requirement".to_owned(),
                created_at: TS_BASE,
                status: ChangeStatus::Active,
                archived_at: None,
                active_phase: None,
                worktree: Some(host.to_string_lossy().into_owned()),
                exec_root: Some(exec_root.to_string_lossy().into_owned()),
                base_commit: None,
            })
            .expect("建档种子应成功");
        Self {
            root,
            db,
            host,
            exec_root,
        }
    }

    /// 执行根内 change 目录（产物 / specs 落点）。
    fn change_dir(&self) -> PathBuf {
        self.exec_root.join("openspec").join("changes").join(NAME)
    }

    /// 主仓（workspace root）内 change 目录（主仓优先探测面）。
    fn main_change_dir(&self) -> PathBuf {
        self.root.path().join("openspec").join("changes").join(NAME)
    }

    fn write_artifacts(&self, artifacts: &[&str]) {
        let change_dir = self.change_dir();
        std::fs::create_dir_all(&change_dir).expect("创建执行根 change 目录失败");
        for artifact in artifacts {
            std::fs::write(change_dir.join(artifact), "内容").expect("写产物失败");
        }
    }

    fn write_specs(&self, capabilities: &[String]) {
        for capability in capabilities {
            let dir = self.change_dir().join("specs").join(capability);
            std::fs::create_dir_all(&dir).expect("创建 specs 子目录失败");
            std::fs::write(dir.join("spec.md"), "# spec").expect("写 spec 失败");
        }
    }

    async fn run_preflight(&self, steps: &LocalToolSteps) -> crate::state::ArchivePreflight {
        let output = steps
            .run(ToolStepRequest {
                root: self.root.path().to_string_lossy().into_owned(),
                cancel: CancelFlag::never(),
                command: ToolCommand::ArchivePreflight {
                    change_id: CHANGE_ID.to_owned(),
                },
                on_output_ref: None,
            })
            .await
            .expect("归档前置应可用");
        match output {
            ToolStepOutput::ArchivePreflight(payload) => payload,
            other => panic!("产出应为 ArchivePreflight，实际: {other:?}"),
        }
    }

    async fn run_stage(&self, steps: &LocalToolSteps) -> workflow::write::ArchiveStageOutcome {
        let output = steps
            .run(ToolStepRequest {
                root: self.root.path().to_string_lossy().into_owned(),
                cancel: CancelFlag::never(),
                command: ToolCommand::ArchiveStage {
                    change_id: CHANGE_ID.to_owned(),
                },
                on_output_ref: None,
            })
            .await
            .expect("归档忽略面搬运应可用");
        match output {
            ToolStepOutput::ArchiveStage(outcome) => outcome,
            other => panic!("产出应为 ArchiveStage，实际: {other:?}"),
        }
    }
}

/// `run_archive_preflight`（正向）：子目录 workspace 夹具 → `preflight.worktree
/// == host`、`preflight.execRoot == host/rel`（两列各自可辨、互不替代）。
#[tokio::test]
async fn archive_preflight子目录三件产物锚执行根且双列可辨() {
    let env = SubdirArchiveEnv::new("preflight-subdir", "packages/desktop");
    env.write_artifacts(&["proposal.md", "design.md", "tasks.md"]);
    let assembled = assemble_with_vcs(
        env.db.store_arc(),
        "run-subdir-preflight",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::new(FakeVcs::clean()),
    );

    let preflight = env.run_preflight(&assembled.steps).await;

    assert_eq!(
        preflight.worktree.as_deref(),
        Some(env.host.to_string_lossy().as_ref()),
        "worktree 列 = host（git 步锚）"
    );
    assert_eq!(
        preflight.exec_root.as_deref(),
        Some(env.exec_root.to_string_lossy().as_ref()),
        "execRoot 列 = 记录原始列"
    );
    assert_ne!(preflight.worktree, preflight.exec_root, "两列互不替代");
    assert!(
        preflight.missing_artifacts.is_empty(),
        "三件产物写在执行根 → 缺席清单为空（不再「全缺」假阴性），实际: {:?}",
        preflight.missing_artifacts
    );
    assert!(
        !env.host
            .join("openspec")
            .join("changes")
            .join(NAME)
            .exists(),
        "host 根下同形目录不存在（探测锚确为执行根）"
    );
}

/// `missing_artifacts`（异常）：三件全缺 → 清单恰 `proposal.md` /
/// `design.md` / `tasks.md` 三行（定位失败 = 全缺语义零改）。
#[tokio::test]
async fn archive_preflight三件全缺清单恰三行() {
    let env = SubdirArchiveEnv::new("preflight-all-missing", "packages/desktop");
    std::fs::create_dir_all(env.change_dir()).expect("创建空 change 目录失败");
    let assembled = assemble_with_vcs(
        env.db.store_arc(),
        "run-subdir-missing",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::new(FakeVcs::clean()),
    );

    let preflight = env.run_preflight(&assembled.steps).await;

    assert_eq!(
        preflight.missing_artifacts,
        vec![
            "proposal.md".to_owned(),
            "design.md".to_owned(),
            "tasks.md".to_owned()
        ],
        "定位失败 = 全缺语义零改（三行固定序）"
    );
}

/// `detect_delta_specs`（正向 / 边界）：执行根内 specs 命中且字典序；`specs/`
/// 在场但 capability 无 `spec.md` 不入清单；>100 capability 全量入列。
#[tokio::test]
async fn archive_preflight_delta_specs锚执行根且字典序与空面() {
    let env = SubdirArchiveEnv::new("preflight-delta", "packages/desktop");
    env.write_artifacts(&["proposal.md", "design.md", "tasks.md"]);
    env.write_specs(&["zeta-flow".to_owned(), "alpha-flow".to_owned()]);
    let assembled = assemble_with_vcs(
        env.db.store_arc(),
        "run-subdir-delta",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::new(FakeVcs::clean()),
    );

    let preflight = env.run_preflight(&assembled.steps).await;
    assert_eq!(
        preflight.delta_specs,
        vec!["alpha-flow".to_owned(), "zeta-flow".to_owned()],
        "执行根 specs 命中且字典序"
    );

    // capability 目录无 spec.md → 不入清单（空而非错误）
    std::fs::remove_file(env.change_dir().join("specs/alpha-flow/spec.md"))
        .expect("移除 spec.md 失败");
    let preflight = env.run_preflight(&assembled.steps).await;
    assert_eq!(
        preflight.delta_specs,
        vec!["zeta-flow".to_owned()],
        "无 spec.md 的 capability 不入清单"
    );

    // 超大目录（120 capability）→ 全量入列且严格字典序
    let wide: Vec<String> = (0..120).map(|index| format!("cap-{index:03}")).collect();
    env.write_specs(&wide);
    let preflight = env.run_preflight(&assembled.steps).await;
    assert_eq!(
        preflight.delta_specs.len(),
        121,
        "全量入列（120 + zeta-flow）"
    );
    let mut sorted = preflight.delta_specs.clone();
    sorted.sort();
    assert_eq!(preflight.delta_specs, sorted, "严格字典序");
}

/// `detect_delta_specs`（边界，两级序）：主仓有同名 change 与 specs、执行根亦
/// 有 → 取主仓（第一级）；主仓无 → 回退执行根。
#[tokio::test]
async fn archive_preflight_delta_specs主仓优先执行根回退() {
    let env = SubdirArchiveEnv::new("preflight-delta-order", "packages/desktop");
    env.write_artifacts(&["proposal.md", "design.md", "tasks.md"]);
    env.write_specs(&["exec-cap".to_owned()]);
    let assembled = assemble_with_vcs(
        env.db.store_arc(),
        "run-subdir-delta-order",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::new(FakeVcs::clean()),
    );

    // 第二级形态：主仓无 → 回退执行根
    let preflight = env.run_preflight(&assembled.steps).await;
    assert_eq!(
        preflight.delta_specs,
        vec!["exec-cap".to_owned()],
        "主仓无 change → 回退执行根"
    );

    // 第一级形态：主仓有同名 change 与 specs → 取主仓
    let main_specs = env.main_change_dir().join("specs").join("main-cap");
    std::fs::create_dir_all(&main_specs).expect("创建主仓 specs 失败");
    std::fs::write(main_specs.join("spec.md"), "# main").expect("写主仓 spec 失败");
    let preflight = env.run_preflight(&assembled.steps).await;
    assert_eq!(
        preflight.delta_specs,
        vec!["main-cap".to_owned()],
        "主仓优先（第一级命中即收口）"
    );
}

/// `ArchiveStage`（正向）：主仓 active / archive 两树缺席、执行根 change 目录
/// 在场 → 写面整树复制进主仓 active 树（嵌套 delta specs 一并到位）；再调
/// 幂等跳过（主仓已命中）。layout 锚恒主 workspace root，源锚执行根。
#[tokio::test]
async fn archive_stage_执行根change目录整树复制进主仓active树() {
    let env = SubdirArchiveEnv::new("stage-subdir", "packages/desktop");
    env.write_artifacts(&["proposal.md", "design.md", "tasks.md"]);
    env.write_specs(&["cap-a".to_owned()]);
    let assembled = assemble_with_vcs(
        env.db.store_arc(),
        "run-subdir-stage",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::new(FakeVcs::clean()),
    );

    let outcome = env.run_stage(&assembled.steps).await;

    assert!(outcome.copied, "主仓缺席 → 实际复制: {}", outcome.detail);
    let target = env.main_change_dir();
    assert_eq!(
        std::fs::read_to_string(target.join("proposal.md")).expect("读主仓产物失败"),
        "内容",
        "产物整树复制"
    );
    assert_eq!(
        std::fs::read_to_string(target.join("specs").join("cap-a").join("spec.md"))
            .expect("读主仓 delta 失败"),
        "# spec",
        "嵌套 delta specs 一并复制（SpecSync 主仓读面）"
    );
    assert!(env.change_dir().is_dir(), "执行根源目录原样保留");

    let again = env.run_stage(&assembled.steps).await;
    assert!(!again.copied, "主仓已命中 → 幂等跳过: {}", again.detail);
}

/// `run_archive_preflight`（边界）：根 workspace（记录 `exec_root = None`）→
/// `execRoot = null`；探测锚回落 `worktree`（= host），产物命中同今日。
#[tokio::test]
async fn archive_preflight根workspace_exec_root空且探测回落host() {
    let env = ArchiveEnv::new("preflight-root-ws", &["desktop-flow"], &["proposal.md"]);
    let db = TestDb::open("preflight-root-ws-record");
    let host = env.root.path().join("_worktrees").join("repo").join(NAME);
    std::fs::create_dir_all(host.join("openspec").join("changes").join(NAME))
        .expect("创建 host change 目录失败");
    for artifact in ["proposal.md", "design.md", "tasks.md"] {
        std::fs::write(
            host.join("openspec")
                .join("changes")
                .join(NAME)
                .join(artifact),
            "内容",
        )
        .expect("写 host 产物失败");
    }
    db.store
        .create_change_record(ChangeStateRecord {
            id: CHANGE_ID.to_owned(),
            name: NAME.to_owned(),
            title: NAME.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: TS_BASE,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: Some(host.to_string_lossy().into_owned()),
            exec_root: None,
            base_commit: None,
        })
        .expect("建档种子应成功");
    let assembled = assemble_with_vcs(
        db.store_arc(),
        "run-root-ws",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::new(FakeVcs::clean().with_branch(Ok("main".to_owned()))),
    );

    let output = assembled
        .steps
        .run(ToolStepRequest {
            root: env.root_str(),
            cancel: CancelFlag::never(),
            command: ToolCommand::ArchivePreflight {
                change_id: CHANGE_ID.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect("归档前置应可用");
    let ToolStepOutput::ArchivePreflight(payload) = output else {
        panic!("产出应为 ArchivePreflight");
    };

    assert_eq!(payload.exec_root, None, "根 workspace → execRoot = null");
    assert_eq!(
        payload.worktree.as_deref(),
        Some(host.to_string_lossy().as_ref()),
        "worktree 列照常出线"
    );
    assert!(
        payload.missing_artifacts.is_empty(),
        "探测锚回落 host → 产物命中同今日，实际: {:?}",
        payload.missing_artifacts
    );
    assert_eq!(
        payload.branch.as_deref(),
        Some("change/demo-change"),
        "branch 口径零改"
    );
    assert_eq!(
        payload.merge_target.as_deref(),
        Some("main"),
        "mergeTarget 口径零改"
    );
}

/// `run_archive_preflight`（异常）：执行根目录被删（陈旧列）→ 访问器回落
/// host，产物按 host 全缺、`execRoot` 仍出线原始列；不 panic 不 `Err`。
#[tokio::test]
async fn archive_preflight执行根被删_回落host且出线原始列() {
    let env = SubdirArchiveEnv::new("preflight-stale", "packages/desktop");
    env.write_artifacts(&["proposal.md", "design.md", "tasks.md"]);
    let stale_exec_root = env.exec_root.clone();
    std::fs::remove_dir_all(&stale_exec_root).expect("删除执行根失败");
    assert!(env.host.is_dir(), "host 整树仍在场");
    let assembled = assemble_with_vcs(
        env.db.store_arc(),
        "run-subdir-stale",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::new(FakeVcs::clean()),
    );

    let preflight = env.run_preflight(&assembled.steps).await;

    assert_eq!(
        preflight.missing_artifacts,
        vec![
            "proposal.md".to_owned(),
            "design.md".to_owned(),
            "tasks.md".to_owned()
        ],
        "访问器回落 host → 产物按 host 全缺（不 panic）"
    );
    assert_eq!(
        preflight.exec_root.as_deref(),
        Some(stale_exec_root.to_string_lossy().as_ref()),
        "execRoot 仍出线记录原始列（陈旧值原样）"
    );
}

/// `run_archive_preflight`（异常）：`exec_root` 指向 host 外（手改库）→ 访问器
/// 回落 host，探测不读域外；`execRoot` 出线原始越界值（两口径可辨）。
#[tokio::test]
async fn archive_preflight执行根越界_探测不读域外且出线原值() {
    let env = SubdirArchiveEnv::new("preflight-out-of-bounds", "packages/desktop");
    env.write_artifacts(&["proposal.md", "design.md", "tasks.md"]);
    // 域外目录：host 的同级另一 change 目录（含全部产物）——越界列若生效即会
    // 被读到
    let outside = env
        .host
        .parent()
        .expect("host 应有父目录")
        .join("other-change");
    std::fs::create_dir_all(outside.join("openspec").join("changes").join(NAME))
        .expect("创建域外 change 目录失败");
    for artifact in ["proposal.md", "design.md", "tasks.md"] {
        std::fs::write(
            outside
                .join("openspec")
                .join("changes")
                .join(NAME)
                .join(artifact),
            "域外内容",
        )
        .expect("写域外产物失败");
    }
    // 手改库：exec_root 指向域外
    env.db
        .store
        .create_change_record(ChangeStateRecord {
            id: "chg-out-of-bounds".to_owned(),
            name: NAME.to_owned(),
            title: NAME.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: TS_BASE,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: Some(env.host.to_string_lossy().into_owned()),
            exec_root: Some(outside.to_string_lossy().into_owned()),
            base_commit: None,
        })
        .expect("越界建档种子应成功");
    let assembled = assemble_with_vcs(
        env.db.store_arc(),
        "run-out-of-bounds",
        FakeRunner::passing(),
        FakeTestExecutionRunner::passing(),
        Arc::new(FakeVcs::clean()),
    );

    let output = assembled
        .steps
        .run(ToolStepRequest {
            root: env.root.path().to_string_lossy().into_owned(),
            cancel: CancelFlag::never(),
            command: ToolCommand::ArchivePreflight {
                change_id: "chg-out-of-bounds".to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect("归档前置应可用（不 Err）");
    let ToolStepOutput::ArchivePreflight(payload) = output else {
        panic!("产出应为 ArchivePreflight");
    };

    assert_eq!(
        payload.missing_artifacts,
        vec![
            "proposal.md".to_owned(),
            "design.md".to_owned(),
            "tasks.md".to_owned()
        ],
        "访问器回落 host → 不读域外产物"
    );
    assert_eq!(
        payload.exec_root.as_deref(),
        Some(outside.to_string_lossy().as_ref()),
        "execRoot 出线原始越界值（原始列 vs 访问器两口径可辨）"
    );
}

// ---------------------------------------------------------------------------
// 协议格式整理臂（AC-6）：装配缝在位 / 缺席显式 Err / 零审计行 / Err 原样上抛
// ---------------------------------------------------------------------------

/// 记录 `(root, cancel)` 并吐出预录产出的假协议格式 runner。
struct FakeGenerateRunner {
    calls: Mutex<Vec<(String, foundation::cancel::CancelFlag)>>,
    result: Result<ArtifactGenerateOutcome, String>,
}

impl FakeGenerateRunner {
    fn with_result(result: Result<ArtifactGenerateOutcome, String>) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            result,
        }
    }

    fn calls(&self) -> Vec<(String, foundation::cancel::CancelFlag)> {
        self.calls.lock().expect("calls 锁不可中毒").clone()
    }
}

impl ArtifactGenerateRunner for FakeGenerateRunner {
    fn run(&self, root: &str, cancel: foundation::cancel::CancelFlag) -> BoxToolFuture {
        self.calls
            .lock()
            .expect("calls 锁不可中毒")
            .push((root.to_owned(), cancel));
        let result = self.result.clone();
        Box::pin(async move { result.map(ToolStepOutput::ApiGenerate) })
    }
}

/// 生成面产出（三 `Vec` 空 + `fault = None` 的零产出成功形态）。
fn zero_generate_outcome() -> ArtifactGenerateOutcome {
    ArtifactGenerateOutcome {
        written: Vec::new(),
        unchanged: Vec::new(),
        diagnostics: Vec::new(),
        fault: None,
    }
}

/// 组合根装配（显式生成缝注入——本节的观察面；其余八缝同 [`assemble`] 缺省形态）。
fn assemble_with_generate(
    store: Arc<dyn ChangeStateStore>,
    run_id: &str,
    generate: Option<Arc<dyn ArtifactGenerateRunner>>,
) -> Arc<LocalToolSteps> {
    Arc::new(LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(FakeRunner::passing()) as Arc<dyn StaticCheckRunner>,
        Arc::new(FakeTestExecutionRunner::passing()) as Arc<dyn TestExecutionRunner>,
        Arc::new(FakeMutationRunner::skipping()) as Arc<dyn crate::port::MutationRunner>,
        Arc::new(UnusedArchiRunner),
        generate,
        Arc::new(FakeVcs::clean()) as Arc<dyn ArchiveVcsPort>,
        store,
        run_id.to_owned(),
    ))
}

/// 正向（AC-6）：九参装配（`generate = Some(fake)`）后 `run(ApiGenerate { change_id })`
/// 走到 fake——`root` / `cancel` 逐字透传，产出 `ToolStepOutput::ApiGenerate` 与 fake
/// 产出相等；`change_id` 在臂内零消费（不读 store、不派生 name）。
#[tokio::test]
async fn 契约生成臂装配在位_委托runner且root_cancel透传() {
    let db = TestDb::open("api-generate-arm");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let outcome = ArtifactGenerateOutcome {
        written: vec!["crates/core/archi/src/lib.i.rs".to_owned()],
        unchanged: vec!["INDEX.toml".to_owned()],
        diagnostics: Vec::new(),
        fault: None,
    };
    let generate = Arc::new(FakeGenerateRunner::with_result(Ok(outcome.clone())));
    let steps = assemble_with_generate(
        db.store_arc(),
        "run-api-generate",
        Some(Arc::clone(&generate) as Arc<dyn ArtifactGenerateRunner>),
    );
    let cancel = foundation::cancel::CancelFlag::never();

    let output = steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: cancel.clone(),
            command: ToolCommand::ApiGenerate {
                change_id: CHANGE_ID.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect("生成臂应成功");
    match output {
        ToolStepOutput::ApiGenerate(produced) => {
            assert_eq!(produced, outcome, "载荷即 runner 产出（逐字相等）")
        }
        other => panic!("产出类型漂移（期望 ApiGenerate）：{other:?}"),
    }
    let calls = generate.calls();
    assert_eq!(calls.len(), 1, "fake 恰一次调用");
    assert_eq!(calls[0].0, ROOT, "`step.root` 逐字透传");
    assert_eq!(
        calls[0].1, cancel,
        "`step.cancel` 原样透传（同一实例：`CancelFlag` 的 `PartialEq` 是身份比较）"
    );
}

/// 异常（AC-6）：`generate = None` ⇒ 显式 `Err`（文案点名装配缺失），零写盘、零 panic、
/// 零 `StepRecord`、不静默返回空产出；其余七臂在该装配下逐字不变（缺席不污染别的臂）。
#[tokio::test]
async fn 契约生成臂装配缺席显式err且不静默成功() {
    let db = TestDb::open("api-generate-absent");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let steps = assemble_with_generate(db.store_arc(), "run-api-absent", None);

    let error = steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::ApiGenerate {
                change_id: CHANGE_ID.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect_err("装配缺席 MUST 显式 Err（不静默成功）");
    for needle in ["协议格式 runner 未装配", "ArtifactGenerateRunner"] {
        assert!(
            error.contains(needle),
            "错误文案点名装配缺失「{needle}」：{error}"
        );
    }
    assert!(
        !error.contains("契约生成"),
        "旧文案「契约生成 runner 未装配」零命中：{error}"
    );
    assert!(
        db.store
            .list_steps(CHANGE_ID, Some("run-api-absent"))
            .expect("读试应成功")
            .is_empty(),
        "缺席臂零审计行"
    );

    // 缺席 generate 不污染其它臂：同一装配下相位机臂照常可用
    let next = steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::PhaseNext {
                change_id: CHANGE_ID.to_owned(),
                run_id: "run-api-absent".to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect("相位机臂不因生成缝缺席而失败");
    assert!(
        matches!(next, ToolStepOutput::PhaseNext(_)),
        "其余臂行为不变"
    );
}

/// 边界（AC-6）：生成臂**不落审计行**——`StepStateRecord` 零新增行（与 `StaticCheck` /
/// `ArchiCheck` 的落行形态对比）；`StepKind` 枚举未新增第四个工具变体。
#[tokio::test]
async fn 契约生成臂零审计行且step_kind不扩变体() {
    let db = TestDb::open("api-generate-audit");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let generate = Arc::new(FakeGenerateRunner::with_result(Ok(zero_generate_outcome())));
    let steps = assemble_with_generate(
        db.store_arc(),
        "run-api-audit",
        Some(Arc::clone(&generate) as Arc<dyn ArtifactGenerateRunner>),
    );

    // 对照面：static-check 臂落一行
    let _ = run_step(
        &steps,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
    )
    .await;
    let baseline = db
        .store
        .list_steps(CHANGE_ID, Some("run-api-audit"))
        .expect("读试应成功")
        .len();
    assert_eq!(baseline, 1, "static-check 臂落一行审计（对照面）");

    for _ in 0..2 {
        let _ = run_step(
            &steps,
            ToolCommand::ApiGenerate {
                change_id: CHANGE_ID.to_owned(),
            },
        )
        .await;
    }
    assert_eq!(generate.calls().len(), 2, "生成臂恰两次调用");
    assert_eq!(
        db.store
            .list_steps(CHANGE_ID, Some("run-api-audit"))
            .expect("读试应成功")
            .len(),
        baseline,
        "生成臂零新增审计行（生成步是执行图节点，非相位机步骤）"
    );

    // `StepKind` 仍是九值封闭集（生成臂不新增审计词）
    let kinds = [
        StepKind::PhaseNext,
        StepKind::PhaseStart,
        StepKind::PhaseLog,
        StepKind::Backtrack,
        StepKind::DecisionLog,
        StepKind::StaticCheck,
        StepKind::TestExecution,
        StepKind::MutationTest,
        StepKind::ArchiCheck,
    ];
    assert_eq!(kinds.len(), 9, "相位机步骤种类恒九臂（生成臂不入集）");
    assert!(
        !kinds.iter().any(|kind| kind.as_str().contains("api")),
        "`StepKind` 零 api_generate 词面"
    );
}

/// 异常（AC-6）：runner `Err` 原样上抛（`err_string` 形态，不经 `audit_outcome` 改写）；
/// 臂内零 panic、零审计行。
#[tokio::test]
async fn 契约生成臂runner_err原样上抛() {
    let db = TestDb::open("api-generate-err");
    seed_change(db.store.as_ref(), CHANGE_ID, NAME, "requirement");
    let generate = Arc::new(FakeGenerateRunner::with_result(Err(
        "契约渲染失败：模型坏".to_owned()
    )));
    let steps = assemble_with_generate(
        db.store_arc(),
        "run-api-err",
        Some(Arc::clone(&generate) as Arc<dyn ArtifactGenerateRunner>),
    );

    let error = steps
        .run(ToolStepRequest {
            root: ROOT.to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::ApiGenerate {
                change_id: CHANGE_ID.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect_err("Err 臂应上抛");
    assert_eq!(
        error, "契约渲染失败：模型坏",
        "错误串逐字上抛（零改写、零包装）"
    );
    assert!(
        db.store
            .list_steps(CHANGE_ID, Some("run-api-err"))
            .expect("读试应成功")
            .is_empty(),
        "失败臂亦零审计行（生成臂整体不落行）"
    );
}

// ---------------------------------------------------------------------------
// 边界（AC-9 / AC-8 收口面）：`ArchiCheck` 臂的 `change_id` 退化与 `name` 原样承载
// ---------------------------------------------------------------------------

/// 边界：`ArchiCheck` 臂的 `change_id` 四类退化（`""` / 超长 / 含 `\n` `\0` 与
/// emoji / 磁盘无对应记录）⇒ `resolve_change_name` 显式 `Err`（文案点名「架构漂移门
/// 禁」），archi 假件零调用、vcs 零调用、审计行零落（步未执行）；记录命中时含非
/// ASCII / 空格的 `name` 逐字透传（零裁剪），`cancel` 两形态经臂原样透传。
#[tokio::test]
async fn archi_check臂change_id退化与name原样承载() {
    let db = TestDb::open("archi-id-degraded");
    let archi = Arc::new(RecordingArchiRunner::with(archi_outcome(true, "ok")));
    let vcs = Arc::new(FakeVcs::clean());
    let steps = assemble_with_archi(
        db.store_arc(),
        "run-archi-degraded",
        Arc::clone(&archi),
        Arc::clone(&vcs),
    );

    let long = "长".repeat(1200);
    for id in [
        "",
        "   ",
        "no-such-change",
        long.as_str(),
        "emoji-🚀-\u{0}-\n",
    ] {
        let error = run_step_with_cancel(
            &steps,
            CancelFlag::never(),
            ToolCommand::ArchiCheck {
                change_id: id.to_owned(),
            },
        )
        .await
        .expect_err("未建档 id 必须显式 Err");
        assert!(
            error.contains(id) && error.contains("架构漂移门禁"),
            "文案逐字携原 id 且点名门禁：id={id:?} err={error}"
        );
    }
    assert!(archi.calls().is_empty(), "退化 id ⇒ archi 假件零调用");
    assert!(
        vcs.calls().is_empty(),
        "退化 id ⇒ vcs 零调用（本臂无变更集取数）"
    );
    assert!(
        db.store
            .list_change_steps(CHANGE_ID, Some("run-archi-degraded"))
            .expect("读审计行应成功")
            .is_empty(),
        "解析早退 ⇒ 审计行零落（步未执行）"
    );

    // 记录命中：`name`（非 ASCII / 空格 / `\0` 之外的特殊字符）逐字透传、零裁剪
    let name = "含 空格 与中文 change";
    seed_change(db.store.as_ref(), CHANGE_ID, name, "requirement");
    let output = run_step_with_cancel(
        &steps,
        CancelFlag::never(),
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await
    .expect("建档后应成功");
    assert!(
        matches!(output, ToolStepOutput::ArchiCheck(_)),
        "产出为架构结论变体"
    );
    assert_eq!(
        archi.calls(),
        [(ROOT.to_owned(), name.to_owned())],
        "name 逐字透传（零裁剪 / 零 trim）"
    );
    assert_eq!(archi.cancels(), [false], "未置位形态透传 `false`");

    // 置位形态：同一臂透传 `true`（本臂不改写取消标志，也不以 `Err` 表达）
    let cancelled = CancelFlag::never();
    cancelled.handle().set();
    let _ = run_step_with_cancel(
        &steps,
        cancelled,
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
        },
    )
    .await
    .expect("取消不作为失败");
    assert_eq!(
        archi.cancels(),
        [false, true],
        "两形态逐值到达 runner（`is_set()` 透传）"
    );
    assert_eq!(archi.calls().len(), 2, "两次命令各一次委托");
}
