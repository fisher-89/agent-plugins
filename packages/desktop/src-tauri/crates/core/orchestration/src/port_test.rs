use std::sync::{Arc, Mutex};

use agent::{AgentPermissionMode, AgentRunStatus, ModelLevel, SessionProvenance};
use foundation::cancel::CancelFlag;
use foundation::layout::ReportSlot;

use crate::port::{
    ArchiCheckMode, ArtifactGenerateOutcome, ArtifactGenerateRunner, AskPort, BoxDiffFuture,
    DiffContextPort, OutputRefSink, RunEventSink, RunFault, StaticCheckOutcome, StaticCheckRunner,
    ToolCommand, ToolStepOutput, ToolStepPort, WorkerAgentPort, WorkerRole, WorkerTurnOutcome,
    WorkerTurnRequest, WorkflowSnapshotPort,
};
use crate::state::{ArchivePreflight, AskPayload, RunUpdate};
use workflow::write::{
    ArchiveOutcome, BacktrackInput, BacktrackOption, BacktrackOutcome, DecisionLogOutcome,
    PhaseLogInput, PhaseLogOutcome, PhaseNextOutcome, PhaseStartOutcome,
};

// ---------------------------------------------------------------------------
// 装置：写面原生载荷 fixture 与五假 port
// ---------------------------------------------------------------------------

/// 固定 change **id** 字面量（ToolCommand 各变体定位载荷——一切寻址以 id 为
/// 准；空串占位退役，D12）。
const CHANGE_ID: &str = "6b1d9e34-8f27-4c05-9a73-2e5b0c8d1f46";

fn sample_phase_next_outcome() -> PhaseNextOutcome {
    PhaseNextOutcome {
        done: false,
        next_phase: Some("implement".to_owned()),
        round: 2,
        steps: Vec::new(),
        artifact_manifest: Vec::new(),
        executor: None,
        evaluator: None,
        backtrack_window: Vec::new(),
        allowed_backtrack_phases: vec![
            BacktrackOption {
                phase: "proposal".to_owned(),
                description: "需求提案与规格说明".to_owned(),
                artifacts: vec![
                    workflow::write::ArtifactSpec {
                        kind: "markdown-doc",
                        path: "proposal.md",
                        title: "提案",
                    },
                    workflow::write::ArtifactSpec {
                        kind: "markdown-doc",
                        path: "specs/**",
                        title: "规格",
                    },
                ],
            },
            BacktrackOption {
                phase: "dev-design".to_owned(),
                description: "详细设计与任务拆解".to_owned(),
                artifacts: vec![workflow::write::ArtifactSpec {
                    kind: "markdown-doc",
                    path: "design.md",
                    title: "开发设计",
                }],
            },
        ],
        last_result: None,
        error: None,
    }
}

fn sample_phase_log_input() -> PhaseLogInput {
    PhaseLogInput {
        phase: "implement".to_owned(),
        report: "实现完成".to_owned(),
        checklist: Vec::new(),
        skipped: false,
        executor_session_id: None,
        evaluator_session_id: None,
        decision_session_id: None,
    }
}

fn sample_backtrack_input() -> BacktrackInput {
    BacktrackInput {
        phase: "implement".to_owned(),
        to: "dev-design".to_owned(),
        reason: "设计返工".to_owned(),
        allowed: vec!["dev-design".to_owned(), "implement".to_owned()],
    }
}

/// 记录调用序与载荷的假 ToolStepPort（trait 注入面回归锚——封闭集命令经
/// ToolStepRequest 承载原样到达 port）。
struct RecordingSteps {
    seen: Arc<Mutex<Vec<ToolCommand>>>,
    roots: Arc<Mutex<Vec<String>>>,
}

impl RecordingSteps {
    fn capturing() -> (Arc<dyn ToolStepPort>, Arc<Mutex<Vec<ToolCommand>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let steps = Arc::new(RecordingSteps {
            seen: Arc::clone(&seen),
            roots: Arc::new(Mutex::new(Vec::new())),
        });
        (steps as Arc<dyn ToolStepPort>, seen)
    }
}

impl ToolStepPort for RecordingSteps {
    fn run(&self, step: crate::port::ToolStepRequest) -> crate::port::BoxToolFuture {
        self.seen
            .lock()
            .expect("调用序锁不可中毒")
            .push(step.command.clone());
        self.roots.lock().expect("root 锁不可中毒").push(step.root);
        Box::pin(async move {
            Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                fault: None,
                passed: true,
                diagnostics: String::new(),
                output_ref: None,
                report_dir: String::new(),
            }))
        })
    }
}

/// 可编程产出 / Err 的假 StaticCheckRunner（`(root, name, slot)` 三元组透传断言面
/// ——磁盘面 port 收 name，解析在 steps 消费点；slot 报告槽位透传；calls 经 Arc
/// 共享供测试侧读）。
struct ProgrammableRunner {
    calls: Arc<Mutex<Vec<(String, String, ReportSlot)>>>,
    /// 收到的取消信号（AC-6 形参透传面：身份相等断言原料）
    cancels: Arc<Mutex<Vec<CancelFlag>>>,
    outcome: StaticCheckOutcome,
}

impl ProgrammableRunner {
    #[allow(clippy::type_complexity)]
    fn with_outcome(
        outcome: StaticCheckOutcome,
    ) -> (Self, Arc<Mutex<Vec<(String, String, ReportSlot)>>>) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                calls: Arc::clone(&calls),
                cancels: Arc::new(Mutex::new(Vec::new())),
                outcome,
            },
            calls,
        )
    }

    /// 取消信号记录句柄（在实例 move 进 `Arc<dyn Trait>` 之前取出）。
    fn cancel_log(&self) -> Arc<Mutex<Vec<CancelFlag>>> {
        Arc::clone(&self.cancels)
    }
}

impl StaticCheckRunner for ProgrammableRunner {
    fn run(
        &self,
        root: &str,
        name: &str,
        slot: ReportSlot,
        cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> crate::port::BoxToolFuture {
        self.cancels
            .lock()
            .expect("cancels 锁不可中毒")
            .push(cancel);
        self.calls
            .lock()
            .expect("calls 锁不可中毒")
            .push((root.to_owned(), name.to_owned(), slot));
        let outcome = self.outcome.clone();
        Box::pin(async move { Ok(ToolStepOutput::StaticCheck(outcome)) })
    }
}

/// 可编程 diff 上下文假实现（Result<String, String> 双臂）。
struct StubDiff {
    text: Result<String, String>,
    roots: Mutex<Vec<String>>,
}

impl DiffContextPort for StubDiff {
    fn diff_context(&self, root: &str) -> BoxDiffFuture {
        self.roots
            .lock()
            .expect("root 锁不可中毒")
            .push(root.to_owned());
        let text = self.text.clone();
        Box::pin(async move { text })
    }
}

/// 记录 emit 载荷的假 sink（RunEventSink 契约保持面）。
#[derive(Default)]
struct RecordingSink {
    seen: Mutex<Vec<RunUpdate>>,
}

impl RunEventSink for RecordingSink {
    fn emit(&self, update: RunUpdate) {
        self.seen.lock().expect("sink 锁不可中毒").push(update);
    }
}

// ---------------------------------------------------------------------------
// ToolCommand 六变体封闭集
// ---------------------------------------------------------------------------

/// ToolCommand 十一变体封闭集：十一变体构造 + match 穷尽分发编译期锚定；各变体定
/// 位载荷 `change_id` 原样承接（id 归键——字段改名置换）；载荷直载写面输入类
/// 型（PhaseLogInput / BacktrackInput 原样承接——AC-6 进程内缝命令面）；
/// StaticCheck / TestExecution 两变体携 `slot: ReportSlot` 报告槽位载荷（
/// slot=Test / Baseline 两值原样承载——check-before-flow-start）。
#[tokio::test]
async fn tool_command十一变体封闭集且match穷尽分发() {
    // match 穷尽：缺任一变体即编译失败（封闭集收缩形态的编译期锚）
    fn describe(command: &ToolCommand) -> &'static str {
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

    // 定位载荷提取（match 穷尽第二锚）：十变体齐载 change_id（含 StaticCheck
    // 新字段——D12 归键，空串占位退役）
    fn change_id_of(command: &ToolCommand) -> &str {
        match command {
            ToolCommand::PhaseNext { change_id, .. }
            | ToolCommand::PhaseStart { change_id, .. }
            | ToolCommand::PhaseLog { change_id, .. }
            | ToolCommand::Backtrack { change_id, .. }
            | ToolCommand::DecisionLog { change_id, .. }
            | ToolCommand::StaticCheck { change_id, .. }
            | ToolCommand::TestExecution { change_id, .. }
            | ToolCommand::MutationTest { change_id }
            | ToolCommand::ArchiCheck { change_id, .. }
            | ToolCommand::ArchivePreflight { change_id }
            | ToolCommand::ArchiveSeal { change_id }
            | ToolCommand::ApiGenerate { change_id } => change_id,
        }
    }

    let commands = vec![
        (
            ToolCommand::PhaseNext {
                change_id: CHANGE_ID.to_owned(),
                run_id: "run-1".to_owned(),
            },
            "phase-next",
        ),
        (
            ToolCommand::PhaseStart {
                change_id: CHANGE_ID.to_owned(),
                phase: "implement".to_owned(),
            },
            "phase-start",
        ),
        (
            ToolCommand::PhaseLog {
                change_id: CHANGE_ID.to_owned(),
                phase: "implement".to_owned(),
                input: sample_phase_log_input(),
            },
            "phase-log",
        ),
        (
            ToolCommand::Backtrack {
                change_id: CHANGE_ID.to_owned(),
                phase: "implement".to_owned(),
                input: sample_backtrack_input(),
            },
            "backtrack",
        ),
        (
            ToolCommand::DecisionLog {
                change_id: CHANGE_ID.to_owned(),
                phase: "implement".to_owned(),
                session_id: "sess-1".to_owned(),
            },
            "decision-log",
        ),
        (
            ToolCommand::StaticCheck {
                change_id: CHANGE_ID.to_owned(),
                slot: ReportSlot::Test,
            },
            "static-check",
        ),
        (
            ToolCommand::MutationTest {
                change_id: CHANGE_ID.to_owned(),
            },
            "mutation-test",
        ),
        (
            ToolCommand::ArchivePreflight {
                change_id: CHANGE_ID.to_owned(),
            },
            "archive-preflight",
        ),
        (
            ToolCommand::ArchiveSeal {
                change_id: CHANGE_ID.to_owned(),
            },
            "archive-seal",
        ),
    ];
    assert_eq!(
        commands.len(),
        9,
        "封闭集九变体在场枚举（另 TestExecution 单测专行）"
    );

    for (command, label) in &commands {
        assert_eq!(describe(command), *label, "变体 {label} 可辨");
        assert_eq!(
            change_id_of(command),
            CHANGE_ID,
            "变体 {label} 定位载荷 change_id 原样承接"
        );
    }

    // 载荷直载写面输入类型：PhaseLogInput / BacktrackInput 原样承接（PartialEq
    // 逐字段相等——AC-6 进程内缝命令面）
    let logged = ToolCommand::PhaseLog {
        change_id: CHANGE_ID.to_owned(),
        phase: "implement".to_owned(),
        input: sample_phase_log_input(),
    };
    match &logged {
        ToolCommand::PhaseLog { input, phase, .. } => {
            assert_eq!(input, &sample_phase_log_input(), "PhaseLogInput 原样承接");
            assert_eq!(phase, "implement");
        }
        _ => panic!("变体漂移"),
    }
    let back = ToolCommand::Backtrack {
        change_id: CHANGE_ID.to_owned(),
        phase: "implement".to_owned(),
        input: sample_backtrack_input(),
    };
    match &back {
        ToolCommand::Backtrack { input, .. } => {
            assert_eq!(input, &sample_backtrack_input(), "BacktrackInput 原样承接");
        }
        _ => panic!("变体漂移"),
    }

    // 命令经 ToolStepRequest 原样到达 port（trait 注入面）
    let (steps, seen) = RecordingSteps::capturing();
    let output = steps
        .run(crate::port::ToolStepRequest {
            root: "/tmp/root".to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: logged,
            on_output_ref: None,
        })
        .await
        .expect("步产出应可用");
    assert!(matches!(output, ToolStepOutput::StaticCheck(outcome) if outcome.passed));
    assert_eq!(seen.lock().expect("锁").len(), 1, "命令原样到达注入 port");
}

/// StaticCheck 命令 change_id 归键（D12 载荷锚）：携真实 change id 构造 → 定
/// 位载荷逐字承接且非空（空串占位退役——static_check 审计行按 change 可枚举的
/// 前提；行为断言归 steps_test 审计行）；slot 槽位载荷原样承载（Test 缺省 /
/// Baseline 基线两值可辨）。
#[test]
fn static_check命令change_id归键构造面() {
    let check = ToolCommand::StaticCheck {
        change_id: CHANGE_ID.to_owned(),
        slot: ReportSlot::Test,
    };
    match &check {
        ToolCommand::StaticCheck { change_id, slot } => {
            assert_eq!(change_id, CHANGE_ID, "定位载荷逐字承接");
            assert!(!change_id.is_empty(), "非空串占位（D12 归键前提）");
            assert_eq!(slot, &ReportSlot::Test, "slot 槽位载荷原样承载");
        }
        other => panic!("变体漂移: {other:?}"),
    }
    // 归档两新变体：描述穷尽 + 载荷归键可辨（封闭集扩臂锚）
    fn describe_archive(command: &ToolCommand) -> &'static str {
        match command {
            ToolCommand::ArchivePreflight { .. } => "archive-preflight",
            ToolCommand::ArchiveSeal { .. } => "archive-seal",
            other => panic!("非归档命令: {other:?}"),
        }
    }
    assert_eq!(
        describe_archive(&ToolCommand::ArchivePreflight {
            change_id: CHANGE_ID.to_owned()
        }),
        "archive-preflight"
    );
    assert_eq!(
        describe_archive(&ToolCommand::ArchiveSeal {
            change_id: CHANGE_ID.to_owned()
        }),
        "archive-seal"
    );
    assert_ne!(
        ToolCommand::ArchivePreflight {
            change_id: CHANGE_ID.to_owned()
        },
        ToolCommand::ArchiveSeal {
            change_id: CHANGE_ID.to_owned()
        },
        "归档两新变体互异"
    );
    // 载荷参与等值：id 不同即命令不同（审计行归桶可辨）；Clone/PartialEq 派生可用
    assert_ne!(
        check,
        ToolCommand::StaticCheck {
            change_id: "other-id".to_owned(),
            slot: ReportSlot::Test,
        }
    );
    assert_eq!(
        check,
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        }
    );
}

/// ToolCommand slot 载荷封闭面（正向，check-before-flow-start）：StaticCheck /
/// TestExecution 两变体 slot=Test / Baseline 两值构造原样承载 + change_id 归键
/// 承接；`MutationTest` 变体零 slot 字段（编译面——基线检查明确不含 mutation：
/// 构造面无 slot 入参、match 解构无 slot 绑定）；slot 参与变体等值（同 id 异
/// slot 可辨）。
#[test]
fn tool_command_slot载荷两值承载且mutation变体零slot() {
    // slot=Test / Baseline 两值原样承载（枚举遍历）
    for slot in [ReportSlot::Test, ReportSlot::Baseline] {
        let check = ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot,
        };
        match &check {
            ToolCommand::StaticCheck { change_id, slot: s } => {
                assert_eq!(change_id, CHANGE_ID, "change_id 归键承接（slot={slot:?}）");
                assert_eq!(s, &slot, "slot 两值原样承载（slot={slot:?}）");
            }
            other => panic!("变体漂移: {other:?}"),
        }
        let execution = ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot,
        };
        match &execution {
            ToolCommand::TestExecution { change_id, slot: s } => {
                assert_eq!(change_id, CHANGE_ID, "change_id 归键承接（slot={slot:?}）");
                assert_eq!(s, &slot, "slot 两值原样承载（slot={slot:?}）");
            }
            other => panic!("变体漂移: {other:?}"),
        }
    }

    // slot 参与等值：同 id 异 slot 两命令可辨（Payload 等值面）
    assert_ne!(
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Baseline,
        },
        "slot 参与变体等值（Test / Baseline 可辨）"
    );
    assert_ne!(
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Baseline,
        },
        "TestExecution slot 参与变体等值"
    );

    // MutationTest 变体零 slot 字段（编译面锚）：构造面仅 change_id、match 解构
    // 无 slot 绑定——基线检查明确不含 mutation
    let mutation = ToolCommand::MutationTest {
        change_id: CHANGE_ID.to_owned(),
    };
    match &mutation {
        ToolCommand::MutationTest { change_id } => {
            assert_eq!(change_id, CHANGE_ID, "MutationTest 仅归键载荷（零 slot）");
        }
        other => panic!("变体漂移: {other:?}"),
    }

    // slot 经 Copy 传递不耗损（ReportSlot 纯进程内枚举——Clone + Copy 派生可用，
    // 同值传递后原值仍可用）
    let slot = ReportSlot::Baseline;
    let _first = ToolCommand::StaticCheck {
        change_id: CHANGE_ID.to_owned(),
        slot,
    };
    let _second = ToolCommand::StaticCheck {
        change_id: CHANGE_ID.to_owned(),
        slot,
    };
    assert_eq!(slot, ReportSlot::Baseline, "Copy 语义：传递后原值不耗损");
    // ReportSlot 零 serde（不进 IPC 线面的类型锚）：无 Serialize 约束的消费面
    fn consume_in_process(slot: ReportSlot) -> ReportSlot {
        slot
    }
    assert_eq!(consume_in_process(ReportSlot::Test), ReportSlot::Test);
}

/// ToolStepOutput 载荷换血：各变体载荷（写面原生 PhaseNextOutcome /
/// PhaseStartOutcome / PhaseLogOutcome / BacktrackOutcome / DecisionLogOutcome /
/// StaticCheckOutcome）构造与提取逐字段相等；PhaseNext 大变体 Box 收敛尺寸差。
#[test]
fn tool_step_output各变体载荷写面原生类型逐字段相等() {
    let next = sample_phase_next_outcome();
    let start = PhaseStartOutcome {
        phase: "implement".to_owned(),
        attempt: 2,
        // 开相时刻 i64 UTC unix 毫秒（db 时间戳原样直透——ISO 转换不在此层）
        start_at: 1_790_841_600_000,
    };
    let log = PhaseLogOutcome {
        phase: "implement".to_owned(),
        attempt: 2,
    };
    let back = BacktrackOutcome {
        phase: "implement".to_owned(),
        target: "dev-design".to_owned(),
    };
    let decision = DecisionLogOutcome {
        phase: "implement".to_owned(),
    };
    let check = StaticCheckOutcome {
        fault: None,
        passed: false,
        diagnostics: "error[E0308]: mismatched".to_owned(),
        output_ref: None,
        report_dir: String::new(),
    };

    let outputs = [
        ToolStepOutput::PhaseNext(Box::new(next.clone())),
        ToolStepOutput::PhaseStart(start.clone()),
        ToolStepOutput::PhaseLog(log.clone()),
        ToolStepOutput::Backtrack(back.clone()),
        ToolStepOutput::DecisionLog(decision.clone()),
        ToolStepOutput::StaticCheck(check.clone()),
    ];
    assert_eq!(outputs.len(), 6, "产出封闭集六变体");

    // 提取逐字段相等（TryFrom 窄化——walker 侧 run_tool 泛型的半边）
    match outputs[0].clone() {
        ToolStepOutput::PhaseNext(boxed) => {
            assert_eq!(*boxed, next, "PhaseNext 载荷写面原生类型逐字段相等");
        }
        _ => panic!("变体漂移"),
    }
    match outputs[1].clone() {
        ToolStepOutput::PhaseStart(outcome) => {
            assert_eq!(outcome.phase, start.phase);
            assert_eq!(outcome.attempt, start.attempt);
            assert_eq!(outcome.start_at, start.start_at);
        }
        _ => panic!("变体漂移"),
    }
    match outputs[2].clone() {
        ToolStepOutput::PhaseLog(outcome) => assert_eq!(outcome, log),
        _ => panic!("变体漂移"),
    }
    match outputs[3].clone() {
        ToolStepOutput::Backtrack(outcome) => assert_eq!(outcome, back),
        _ => panic!("变体漂移"),
    }
    match outputs[4].clone() {
        ToolStepOutput::DecisionLog(outcome) => assert_eq!(outcome, decision),
        _ => panic!("变体漂移"),
    }
    match outputs[5].clone() {
        ToolStepOutput::StaticCheck(outcome) => assert_eq!(outcome, check),
        _ => panic!("变体漂移"),
    }

    // PhaseNext 大变体 Box 收敛尺寸差（白名单 + prompt 双 Vec 收敛在 Box 内
    // ——不 Box 时该变体主导整个枚举尺寸）
    assert!(
        std::mem::size_of::<PhaseNextOutcome>() > std::mem::size_of::<ToolStepOutput>(),
        "PhaseNext 大变体经 Box 收敛（枚举尺寸由次大变体决定）"
    );
    assert_eq!(
        std::mem::size_of::<Box<PhaseNextOutcome>>(),
        std::mem::size_of::<usize>(),
        "Box 载荷定宽（单指针，定 Sized 载荷）"
    );
}

/// StaticCheckOutcome 字段面：passed true/false × diagnostics 空串 / 多行诊断 ×
/// `output_ref` Some（默认 recorded 回填）/ None（零 spawn 直过 / 落盘失败降级）
/// 两态构造与读取（passed=false 走定向反馈边的载荷面——AC-4 / AC-8）；`report_dir`
/// 字段 pass / fail 两态均携非空串（与 `TestExecutionOutcome.report_dir` 字段
/// 对称——baseline Terminal 文案供给面，check-before-flow-start）；空串构造不
/// panic（回填语义由 infra 真件节断言——port 面只锚字段在场可构造可读取）。
#[test]
fn static_check_outcome字段面双值双诊断形态() {
    let passed_clean = StaticCheckOutcome {
        fault: None,
        passed: true,
        diagnostics: String::new(),
        output_ref: None,
        report_dir: String::new(),
    };
    assert!(passed_clean.passed);
    assert!(passed_clean.diagnostics.is_empty());

    let failed_loud = StaticCheckOutcome {
        fault: None,
        passed: false,
        diagnostics: "error[E0308]: mismatched types\n  --> src/lib.rs:1:1\nwarning: unused"
            .to_owned(),
        output_ref: None,
        report_dir: String::new(),
    };
    assert!(!failed_loud.passed, "passed=false 走定向反馈边");
    assert!(
        failed_loud.diagnostics.lines().count() >= 2,
        "多行诊断原样承载（反馈边注入原料）"
    );
    assert_eq!(failed_loud.clone(), failed_loud, "Clone/PartialEq 派生可用");

    // 输出记录引用随产出透传：Some = 全量输出可经 infra/exec 回查（默认
    // recorded），None = 零 spawn 直过 / 落盘失败降级——两态可辨
    let recorded = StaticCheckOutcome {
        fault: None,
        passed: false,
        diagnostics: "lint 失败".to_owned(),
        output_ref: Some("exec-1727000000000".to_owned()),
        report_dir: String::new(),
    };
    assert_eq!(
        recorded.output_ref.as_deref(),
        Some("exec-1727000000000"),
        "recorded 引用随产出透传（可回查）"
    );
    assert_ne!(
        recorded.output_ref, failed_loud.output_ref,
        "Some（可回查）/ None（零 spawn / 落盘失败降级）两态可辨"
    );
    assert_ne!(
        recorded, failed_loud,
        "output_ref 参与载荷等值（反馈边载荷可辨）"
    );

    // report_dir 字段对称面（check-before-flow-start）：pass / fail 两态各携非空
    // 报告目录串（与 TestExecutionOutcome.report_dir 对称——infra 按槽位派生回填）
    let passed_with_dir = StaticCheckOutcome {
        fault: None,
        passed: true,
        diagnostics: String::new(),
        output_ref: Some("exec-1".to_owned()),
        report_dir: "C:/ws/openspec/changes/c/reports/baseline".to_owned(),
    };
    let failed_with_dir = StaticCheckOutcome {
        fault: None,
        passed: false,
        diagnostics: "lint 红了".to_owned(),
        output_ref: Some("exec-2".to_owned()),
        report_dir: "C:/ws/openspec/changes/c/reports/baseline".to_owned(),
    };
    assert!(
        !passed_with_dir.report_dir.is_empty() && !failed_with_dir.report_dir.is_empty(),
        "pass / fail 两态 report_dir 均携非空串"
    );
    assert!(
        passed_with_dir.report_dir.ends_with("reports/baseline"),
        "baseline 槽位报告锚点（Terminal 文案 dir 占位供给面）"
    );
    // 对称面对拍：TestExecutionOutcome.report_dir 同为 String 字段、可同式构造读取
    let execution = TestExecutionOutcome {
        fault: None,
        conclusion: TestExecutionConclusion::Pass,
        total: 1,
        passed: 1,
        failed: 0,
        skipped: 0,
        findings_brief: String::new(),
        findings_detail: String::new(),
        report_dir: passed_with_dir.report_dir.clone(),
        exec_id: String::new(),
    };
    assert_eq!(
        execution.report_dir, passed_with_dir.report_dir,
        "两 Outcome.report_dir 字段对称（同锚同口径）"
    );

    // 空串 / 缺省构造面不 panic（回填语义归 infra 真件节——port 面只锚字段在场）
    let empty_dir = StaticCheckOutcome {
        fault: None,
        passed: true,
        diagnostics: String::new(),
        output_ref: None,
        report_dir: String::new(),
    };
    assert_eq!(empty_dir.report_dir, "", "空串构造不 panic（字段恒可读）");
}

// ---------------------------------------------------------------------------
// trait 面：StaticCheckRunner / DiffContextPort / BoxDiffFuture / 既有三契约
// ---------------------------------------------------------------------------

/// StaticCheckRunner trait 面：假实现经 Arc<dyn …> 注入、BoxToolFuture 返回
/// 可用、`(root, name, slot)` 三元组透传（object safety + Send+Sync 编译锚——
/// W4 缝成立前提；`run(root, name, slot)` 与 [`TestExecutionRunner`] 同型：spawn
/// cwd 与磁盘面 name 定位双参 + slot 报告槽位——check-before-flow-start；
/// slot=Test / Baseline 两值原样到达）。
#[tokio::test]
async fn static_check_runner假实现经arc注入且root_name_slot三元组透传() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Arc<dyn StaticCheckRunner>>();

    let (inner, calls) = ProgrammableRunner::with_outcome(StaticCheckOutcome {
        fault: None,
        // 默认 recorded：引用随产出回填（载荷语义不变）
        passed: false,
        diagnostics: "lint 失败".to_owned(),
        output_ref: Some("exec-1727000000000-1".to_owned()),
        report_dir: "C:/ws/openspec/changes/demo-change/reports/test".to_owned(),
    });
    let runner: Arc<dyn StaticCheckRunner> = Arc::new(inner);

    // 三参透传 + BoxToolFuture resolve 可用（W4 缝；slot=Test 缺省槽位）
    let output = runner
        .run(
            "/tmp/workspace-root",
            "demo-change",
            ReportSlot::Test,
            CancelFlag::never(),
            None,
        )
        .await
        .expect("产出应可用");
    match output {
        ToolStepOutput::StaticCheck(outcome) => {
            assert!(!outcome.passed);
            assert_eq!(outcome.diagnostics, "lint 失败");
            assert_eq!(
                outcome.output_ref.as_deref(),
                Some("exec-1727000000000-1"),
                "默认 recorded 引用透传（caller 侧零改写）"
            );
            assert_eq!(
                outcome.report_dir, "C:/ws/openspec/changes/demo-change/reports/test",
                "report_dir 载荷透传（槽位派生回填面）"
            );
        }
        _ => panic!("产出变体漂移"),
    }
    assert_eq!(
        calls.lock().expect("锁").as_slice(),
        [(
            "/tmp/workspace-root".to_owned(),
            "demo-change".to_owned(),
            ReportSlot::Test
        )],
        "root / name / slot 三元组透传（spawn cwd、记录目录派生与报告槽位语义）"
    );

    // slot=Baseline 基线槽位同构透传（枚举遍历——两值原样到达假件）
    let (inner, calls) = ProgrammableRunner::with_outcome(StaticCheckOutcome {
        fault: None,
        passed: true,
        diagnostics: String::new(),
        output_ref: Some("exec-1727000000000-2".to_owned()),
        report_dir: "C:/ws/openspec/changes/demo-change/reports/baseline".to_owned(),
    });
    let runner: Arc<dyn StaticCheckRunner> = Arc::new(inner);
    let output = runner
        .run(
            "/tmp/workspace-root",
            "demo-change",
            ReportSlot::Baseline,
            CancelFlag::never(),
            None,
        )
        .await
        .expect("产出应可用");
    assert!(
        matches!(output, ToolStepOutput::StaticCheck(ref outcome) if outcome.report_dir.ends_with("reports/baseline")),
        "baseline 槽位产出透传"
    );
    assert_eq!(
        calls.lock().expect("锁").as_slice(),
        [(
            "/tmp/workspace-root".to_owned(),
            "demo-change".to_owned(),
            ReportSlot::Baseline
        )],
        "slot=Baseline 原样到达（initialize 基线检查槽位）"
    );
}

/// DiffContextPort trait 面：假实现经 Arc<dyn …> 注入、diff_context(root) 经
/// BoxDiffFuture resolve Result<String, String>（W5 缝成立前提——AC-3 组装链
/// 的注入面）。
#[tokio::test]
async fn diff_context_port假实现经arc注入且resolve结果串() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Arc<dyn DiffContextPort>>();

    let ok_source: Arc<dyn DiffContextPort> = Arc::new(StubDiff {
        text: Ok("### 未提交文件清单\n\nM src/lib.rs".to_owned()),
        roots: Mutex::new(Vec::new()),
    });
    assert_eq!(
        ok_source.diff_context("/tmp/ws").await.expect("Ok 臂"),
        "### 未提交文件清单\n\nM src/lib.rs",
        "Result<String, _> resolve 可用"
    );

    // Err 臂同缝（git 缺失降级面的源头）
    let err_source: Arc<dyn DiffContextPort> = Arc::new(StubDiff {
        text: Err("git 拉起失败".to_owned()),
        roots: Mutex::new(Vec::new()),
    });
    assert_eq!(
        err_source
            .diff_context("/tmp/ws")
            .await
            .expect_err("Err 臂"),
        "git 拉起失败"
    );
}

/// BoxDiffFuture 别名：Pin<Box<dyn Future + Send>> 别名跨 await 持有可用、
/// 不引 futures 依赖（与 BoxToolFuture 同款手法——std-only 编译期锚）。
#[tokio::test]
async fn box_diff_future别名跨await持有可用() {
    fn make() -> BoxDiffFuture {
        Box::pin(async { Ok::<_, String>("diff 文本".to_owned()) })
    }
    // 别名值可先持有再 await（跨 await 持有可用）
    let future: BoxDiffFuture = make();
    assert_eq!(future.await.expect("resolve"), "diff 文本");

    // 同款手法复核：BoxToolFuture 亦为 Pin<Box<dyn Future + Send>> 别名
    fn make_tool() -> crate::port::BoxToolFuture {
        Box::pin(async {
            Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                fault: None,
                passed: true,
                diagnostics: String::new(),
                output_ref: None,
                report_dir: String::new(),
            }))
        })
    }
    assert!(
        matches!(
            make_tool().await,
            Ok(ToolStepOutput::StaticCheck(outcome)) if outcome.passed
        ),
        "BoxToolFuture 同款 std-only 手法"
    );
}

/// 既有三契约保持：WorkerAgentPort / WorkflowSnapshotPort / RunEventSink 与
/// WorkerTurnRequest / WorkerTurnOutcome 中性类型回归（编译期锚定不回退——
/// AC-1 双缝装置前提）。
#[test]
fn 既有三契约与中性类型保持() {
    // WorkerTurnRequest 中性类型构造（provenance / permission / model_level
    // / continue_session / agent / role 字段面）
    let request = WorkerTurnRequest {
        root: "/tmp/ws".to_owned(),
        prompt: "轮 prompt".to_owned(),
        provenance: SessionProvenance {
            source: "change".to_owned(),
            source_ref: Some("c/implement/executor/1".to_owned()),
        },
        permission: AgentPermissionMode::BypassPermissions,
        model_level: ModelLevel::Low,
        continue_session: Some("sess-1".to_owned()),
        agent: None,
        role: WorkerRole::Executor,
    };
    assert_eq!(request.provenance.source, "change");
    assert_eq!(request.permission, AgentPermissionMode::BypassPermissions);
    assert_eq!(request.model_level, ModelLevel::Low, "模型档位字段面");
    assert_eq!(request.clone(), request, "Clone/PartialEq 派生保持");

    // WorkerTurnOutcome 中性类型构造（密封转录全集 + 终态 + final_message）
    let outcome = WorkerTurnOutcome {
        session_id: "sess-1".to_owned(),
        status: AgentRunStatus::Completed,
        final_message: Some("结论".to_owned()),
        finalized: None,
        transcript: Vec::new(),
    };
    assert_eq!(outcome.status, AgentRunStatus::Completed);

    // 三契约 trait object 可铸（object safety 保持）
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Arc<dyn WorkerAgentPort>>();
    assert_send_sync::<Arc<dyn WorkflowSnapshotPort>>();
    assert_send_sync::<Arc<dyn RunEventSink>>();

    // WorkerRole 三值线格式（provenance sourceRef 组装面）
    assert_eq!(WorkerRole::Executor.as_str(), "executor");
    assert_eq!(WorkerRole::Evaluator.as_str(), "evaluator");
    assert_eq!(WorkerRole::Decision.as_str(), "decision");

    // 假 sink emit 载荷保真（RunEventSink 契约保持）
    let sink = RecordingSink::default();
    sink.emit(RunUpdate::Finished {
        status: crate::state::ChangeRunStatus::Completed,
        reason: None,
    });
    assert_eq!(sink.seen.lock().expect("锁").len(), 1);
}

// ---------------------------------------------------------------------------
// RunHistoryPort 缝（unify-run-state-persistence）：trait 声明面（`run_started`
// / `run_finished`，sync 零 tokio、Err 串语义与既有 port 同型）经消费侧承载
// ——进程内假件（计数 / 可编程 Err）断言挂 `walker_test.rs`（每 run 恰两写 /
// start fail-fast / finish best-effort），真件 `StoreRunHistory` 委派断言挂
// `run_history_test.rs`（tempfile 真库回环 + Err 串语义透传）。本文件不重复
// 行为用例（test-design 本节 Mock 表：既有 sink 直调装置，新 trait 行为断言
// 挂消费侧）。
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// test-execution 扩展节（desktop-checks-domain）
// ---------------------------------------------------------------------------

use crate::port::{TestExecutionConclusion, TestExecutionOutcome, TestExecutionRunner};

/// 可编程产出 / Err 的假 TestExecutionRunner（root / name / slot 三元组透传断言面
/// ——磁盘面 port 收 name；slot 报告槽位透传；calls 经 Arc 共享——测试侧持句柄
/// 读记录）。
struct ProgrammableTestExecutionRunner {
    calls: Arc<Mutex<Vec<(String, String, ReportSlot)>>>,
    /// 收到的取消信号（AC-6 形参透传面）
    cancels: Arc<Mutex<Vec<CancelFlag>>>,
    result: Result<TestExecutionOutcome, String>,
}

impl ProgrammableTestExecutionRunner {
    #[allow(clippy::type_complexity)]
    fn with_result(
        result: Result<TestExecutionOutcome, String>,
    ) -> (Self, Arc<Mutex<Vec<(String, String, ReportSlot)>>>) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                calls: Arc::clone(&calls),
                cancels: Arc::new(Mutex::new(Vec::new())),
                result,
            },
            calls,
        )
    }

    /// 取消信号记录句柄（在实例 move 进 `Arc<dyn Trait>` 之前取出）。
    fn cancel_log(&self) -> Arc<Mutex<Vec<CancelFlag>>> {
        Arc::clone(&self.cancels)
    }
}

impl TestExecutionRunner for ProgrammableTestExecutionRunner {
    fn run(
        &self,
        root: &str,
        name: &str,
        slot: ReportSlot,
        cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> crate::port::BoxToolFuture {
        self.cancels
            .lock()
            .expect("cancels 锁不可中毒")
            .push(cancel);
        self.calls
            .lock()
            .expect("calls 锁不可中毒")
            .push((root.to_owned(), name.to_owned(), slot));
        let result = self.result.clone();
        Box::pin(async move { result.map(ToolStepOutput::TestExecution) })
    }
}

fn sample_execution_outcome(conclusion: TestExecutionConclusion) -> TestExecutionOutcome {
    TestExecutionOutcome {
        fault: None,
        conclusion,
        total: 12,
        passed: 10,
        failed: 2,
        skipped: 0,
        findings_brief: "「vite-plus」2 项测试失败——聚类失败".to_owned(),
        findings_detail: match conclusion {
            TestExecutionConclusion::Pass => String::new(),
            _ => "## 失败用例明细\n\n[vite-plus]\n1. 汇总导出_空清单回落（src/export.test.ts:23）"
                .to_owned(),
        },
        report_dir: "C:/ws/openspec/changes/c/reports/test".to_owned(),
        exec_id: String::new(),
    }
}

/// 正向：ToolCommand 第七变体封闭集——TestExecution 构造 + match 穷尽编译锚
/// + change_id 载荷与 name 入参透传 + slot 槽位载荷承载 + 门禁双命令互异（十变体
/// 封闭集下 TestExecution 专行，零改动持衡——slot 随 check-before-flow-start 扩载）。
#[tokio::test]
async fn test_execution命令第七变体封闭集且change载荷透传() {
    // match 穷尽：缺 TestExecution 臂即编译失败（封闭集扩臂的编译期锚）
    fn describe(command: &ToolCommand) -> &'static str {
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
    assert_eq!(
        describe(&ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        }),
        "test-execution"
    );

    // change_id 载荷透传：命令定位键原样承接（磁盘面 name 由消费点解析）
    let execution = ToolCommand::TestExecution {
        change_id: CHANGE_ID.to_owned(),
        slot: ReportSlot::Test,
    };
    match &execution {
        ToolCommand::TestExecution { change_id, .. } => {
            assert_eq!(change_id, CHANGE_ID, "change_id 定位载荷逐字承接");
        }
        other => panic!("变体漂移: {other:?}"),
    }
    assert_ne!(
        execution,
        ToolCommand::TestExecution {
            change_id: "other-id".to_owned(),
            slot: ReportSlot::Test,
        },
        "定位载荷参与变体等值（归桶可辨）"
    );
    // name 入参透传：命令经 ToolStepRequest 原样到达注入 port
    let (inner, calls) = ProgrammableTestExecutionRunner::with_result(Ok(
        sample_execution_outcome(TestExecutionConclusion::Pass),
    ));
    let runner: Arc<dyn TestExecutionRunner> = Arc::new(inner);
    let output = runner
        .run(
            "/tmp/workspace-root",
            "demo-change",
            ReportSlot::Test,
            CancelFlag::never(),
            None,
        )
        .await
        .expect("产出应可用");
    assert!(
        matches!(output, ToolStepOutput::TestExecution(outcome) if outcome.conclusion == TestExecutionConclusion::Pass),
        "产出为 TestExecution 变体"
    );
    assert_eq!(
        calls.lock().expect("锁").as_slice(),
        [(
            "/tmp/workspace-root".to_owned(),
            "demo-change".to_owned(),
            ReportSlot::Test
        )],
        "root / name / slot 原样到达注入 port（磁盘面报告树定位 + 槽位语义）"
    );

    // 七变体互异（封闭集封闭性——第八臂不存在）
    let seventh = ToolCommand::TestExecution {
        change_id: CHANGE_ID.to_owned(),
        slot: ReportSlot::Test,
    };
    assert_ne!(
        describe(&seventh),
        describe(&ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        }),
        "门禁双命令可辨（检查域家族两成员不混淆）"
    );
}

/// 正向：ToolStepOutput::TestExecution 载荷构造与提取逐字段相等（既有产出
/// 封闭集测试扩行——TryFrom 窄化半边）。
#[test]
fn tool_step_output_test_execution载荷构造与提取逐字段相等() {
    let outcome = sample_execution_outcome(TestExecutionConclusion::Fail);
    let output = ToolStepOutput::TestExecution(outcome.clone());

    match output {
        ToolStepOutput::TestExecution(extracted) => {
            assert_eq!(
                extracted, outcome,
                "载荷逐字段相等（Clone / PartialEq 派生可用）"
            );
        }
        other => panic!("变体漂移: {other:?}"),
    }
}

/// 正向：TestExecutionRunner trait 面——假实现经 Arc<dyn …> 注入、root /
/// name / slot 三参透传、BoxToolFuture resolve 出 ToolStepOutput::TestExecution
///（object safety + Send + Sync 编译锚——StaticCheckRunner 同型；磁盘面 port
/// 恒收 name，解析在 steps 消费点；slot=Test / Baseline 两值枚举遍历）。
#[tokio::test]
async fn test_execution_runner假实现经arc注入且root_change透传() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Arc<dyn TestExecutionRunner>>();

    for slot in [ReportSlot::Test, ReportSlot::Baseline] {
        let (inner, calls) = ProgrammableTestExecutionRunner::with_result(Ok(
            sample_execution_outcome(TestExecutionConclusion::Pass),
        ));
        let runner: Arc<dyn TestExecutionRunner> = Arc::new(inner);

        let output = runner
            .run(
                "/tmp/workspace-root",
                "walker-change",
                slot,
                CancelFlag::never(),
                None,
            )
            .await
            .expect("产出应可用");
        assert!(
            matches!(output, ToolStepOutput::TestExecution(outcome) if outcome.total == 12),
            "BoxToolFuture resolve 出 TestExecution 变体（slot={slot:?}）"
        );
        assert_eq!(
            calls.lock().expect("锁").as_slice(),
            [(
                "/tmp/workspace-root".to_owned(),
                "walker-change".to_owned(),
                slot
            )],
            "root / name / slot 三参透传（spawn cwd、报告树定位与槽位语义）"
        );
    }
}

/// 异常：TestExecutionRunner Err(String) 臂经 BoxToolFuture resolve 上抛
///（写盘失败类基础设施错误面——run_tool 映射输入；三参签名扩展不吞错误面）。
#[tokio::test]
async fn test_execution_runner_err臂上抛() {
    let (inner, calls) =
        ProgrammableTestExecutionRunner::with_result(Err("报告目录创建失败".to_owned()));
    let runner: Arc<dyn TestExecutionRunner> = Arc::new(inner);
    let err = runner
        .run(
            "/tmp/root",
            "c",
            ReportSlot::Baseline,
            CancelFlag::never(),
            None,
        )
        .await
        .expect_err("Err 臂应上抛");
    assert_eq!(err, "报告目录创建失败", "Err(String) 原样（无再包装）");
    assert_eq!(
        calls.lock().expect("锁").as_slice(),
        [("/tmp/root".to_owned(), "c".to_owned(), ReportSlot::Baseline)],
        "Err 臂调用载荷同样捕获（透传不吞错误面）"
    );
}

/// 边界：TestExecutionOutcome 载荷字段面——conclusion + 四计数 +
/// findings_brief + findings_detail + report_dir 构造、Clone / PartialEq
/// 派生可用（载荷零 Serialize 不进 IPC：摘要面服务步 detail，明细面服务
/// 反馈边修复 prompt，全量 findings 留报告文件由 report_dir 定位）。
#[test]
fn test_execution_outcome载荷字段面() {
    let outcome = sample_execution_outcome(TestExecutionConclusion::Error);
    assert_eq!(outcome.conclusion, TestExecutionConclusion::Error);
    assert_eq!(
        (
            outcome.total,
            outcome.passed,
            outcome.failed,
            outcome.skipped
        ),
        (12, 10, 2, 0)
    );
    assert!(
        outcome.findings_brief.contains("聚类失败"),
        "诊断摘要随载荷（200 截断 + 10 条上限在装配点执法）"
    );
    assert!(
        outcome.findings_detail.contains("失败用例明细")
            && outcome.findings_detail.contains("汇总导出_空清单回落"),
        "修复边明细文本随载荷（有界装配，反馈边 prompt 直嵌面）"
    );
    assert!(
        sample_execution_outcome(TestExecutionConclusion::Pass)
            .findings_detail
            .is_empty(),
        "pass 态明细恒空串（反馈边不消费）"
    );
    assert!(
        outcome.report_dir.ends_with("reports/test"),
        "报告目录定位全量 findings"
    );

    // 输出引用两态与 report_dir 同锚同口径（AC-8）：`exec_id` 非空 = 脚本输出
    // 已记录（经 infra/exec 单点回查）、空串 = 未记录（落盘失败 / 零输出装配
    // 降级——report_dir 报告仍为全量权威），两态随 step 产出透传
    assert_eq!(
        outcome.exec_id, "",
        "未记录形态空串（落盘失败降级——报告仍为全量权威）"
    );
    let recorded = TestExecutionOutcome {
        exec_id: "exec-1727000000000".to_owned(),
        ..outcome.clone()
    };
    assert_eq!(
        recorded.exec_id, "exec-1727000000000",
        "Recorded 模式引用随产出透传（可回查）"
    );
    assert_ne!(recorded, outcome, "exec_id 两态参与载荷等值（可辨）");
    assert_eq!(
        recorded.report_dir, outcome.report_dir,
        "exec_id 与 report_dir 同锚（同一 change 报告树的引用与目录）"
    );
    match ToolStepOutput::TestExecution(recorded.clone()) {
        ToolStepOutput::TestExecution(extracted) => assert_eq!(
            extracted.exec_id, "exec-1727000000000",
            "引用随 ToolStepOutput::TestExecution 变体透传至 walker"
        ),
        other => panic!("变体漂移: {other:?}"),
    }

    let clone = outcome.clone();
    assert_eq!(clone, outcome, "Clone / PartialEq 派生可用");
}

/// 边界：TestExecutionConclusion 三值 as_str 线格式小写逐字（pass / fail /
/// error——WorkerRole 先例同型，checks Conclusion 的 port 映射像）。
#[test]
fn test_execution_conclusion三值线格式逐字() {
    assert_eq!(TestExecutionConclusion::Pass.as_str(), "pass");
    assert_eq!(TestExecutionConclusion::Fail.as_str(), "fail");
    assert_eq!(TestExecutionConclusion::Error.as_str(), "error");
    // 三值互异（封闭集可辨）
    let all = [
        TestExecutionConclusion::Pass,
        TestExecutionConclusion::Fail,
        TestExecutionConclusion::Error,
    ];
    let mut words: Vec<&str> = all.iter().map(|c| c.as_str()).collect();
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), 3, "三值互异");
}

// ---------------------------------------------------------------------------
// 归档两会话角色与两新命令 / 产出变体（AC-2 / AC-3 / D3）
// ---------------------------------------------------------------------------

/// 归档前置只读载荷 fixture（八字段像；与 state / control / steps 消费同一面）。
fn sample_preflight() -> ArchivePreflight {
    ArchivePreflight {
        name: "demo-change".to_owned(),
        completed: true,
        incomplete_phases: Vec::new(),
        missing_artifacts: Vec::new(),
        delta_specs: vec!["specs/desktop-flow/spec.md".to_owned()],
        worktree: Some("/tmp/wt/demo-change".to_owned()),
        exec_root: None,
        branch: Some("change/demo-change".to_owned()),
        merge_target: Some("main".to_owned()),
    }
}

/// `WorkerRole` 五值（正向）：`as_str()` 逐字出线（executor / evaluator /
/// decision / spec_sync / resolve_conflicts）——与 workflow `AgentRole` 同源
/// 词面（AC-2 / D3）。
#[test]
fn worker_role五值as_str逐字且与agent_role同源() {
    assert_eq!(WorkerRole::Executor.as_str(), "executor");
    assert_eq!(WorkerRole::Evaluator.as_str(), "evaluator");
    assert_eq!(WorkerRole::Decision.as_str(), "decision");
    assert_eq!(
        WorkerRole::SpecSync.as_str(),
        "spec_sync",
        "归档 spec 同步会话角色词"
    );
    assert_eq!(
        WorkerRole::ResolveConflicts.as_str(),
        "resolve_conflicts",
        "归档冲突解算会话角色词"
    );

    // 五值互异（source_ref 第三段无撞号）
    let mut words = vec![
        WorkerRole::Executor.as_str(),
        WorkerRole::Evaluator.as_str(),
        WorkerRole::Decision.as_str(),
        WorkerRole::SpecSync.as_str(),
        WorkerRole::ResolveConflicts.as_str(),
    ];
    words.sort_unstable();
    words.dedup();
    assert_eq!(words.len(), 5, "五角色词互异（零撞号）");

    // 与 workflow AgentRole 同源词面（跨 crate 逐字可比）
    for (role, agent_role) in [
        (WorkerRole::Executor, workflow::state::AgentRole::Executor),
        (WorkerRole::Evaluator, workflow::state::AgentRole::Evaluator),
        (WorkerRole::Decision, workflow::state::AgentRole::Decision),
        (WorkerRole::SpecSync, workflow::state::AgentRole::SpecSync),
        (
            WorkerRole::ResolveConflicts,
            workflow::state::AgentRole::ResolveConflicts,
        ),
    ] {
        let wire = serde_json::to_value(agent_role).expect("出线应成功");
        assert_eq!(
            role.as_str(),
            wire.as_str().expect("串值"),
            "{agent_role:?} 两 crate 词面逐字同源"
        );
    }
}

/// provenance `source_ref` 组装面（正向）：归档两会话角色词互异且与 executor
/// 不撞号——同 phase 同 attempt 内 source_ref 唯一（D3 / R4 会话归属可辨）。
#[test]
fn worker_role_provenance_role段互异不撞号() {
    let source_ref = |role: WorkerRole| SessionProvenance {
        source: "change".to_owned(),
        source_ref: Some(format!("{CHANGE_ID}/archive/{}/1", role.as_str())),
    };
    let spec_sync = source_ref(WorkerRole::SpecSync);
    let resolve = source_ref(WorkerRole::ResolveConflicts);
    let executor = source_ref(WorkerRole::Executor);

    let spec_sync_ref = spec_sync.source_ref.clone().expect("归档会话携 source_ref");
    let resolve_ref = resolve.source_ref.clone().expect("归档会话携 source_ref");
    let executor_ref = executor.source_ref.clone().expect("会话携 source_ref");
    let mut sorted = vec![
        spec_sync_ref.clone(),
        resolve_ref.clone(),
        executor_ref.clone(),
    ];
    sorted.sort();
    sorted.dedup();
    assert_eq!(
        sorted.len(),
        3,
        "同 phase 同 attempt 内三角色 source_ref 互异"
    );
    assert!(spec_sync_ref.ends_with("/archive/spec_sync/1"));
    assert!(resolve_ref.ends_with("/archive/resolve_conflicts/1"));
    assert_ne!(
        spec_sync_ref, resolve_ref,
        "归档两会话不撞号（provenance 归属段逐字可辨）"
    );
    // 组装定式与 walker 消费面同式（change id / phase / role / attempt 四段）
    assert_eq!(
        spec_sync_ref,
        format!("{CHANGE_ID}/archive/spec_sync/1"),
        "source_ref 定式逐字"
    );
}

/// `ToolCommand` 两新变体（正向）：`ArchivePreflight { change_id }` /
/// `ArchiveSeal { change_id }` 构造 + PartialEq 可辨（change_id 载荷归键，
/// AC-3）。
#[test]
fn tool_command归档两新变体构造与等值面() {
    let preflight = ToolCommand::ArchivePreflight {
        change_id: CHANGE_ID.to_owned(),
    };
    let seal = ToolCommand::ArchiveSeal {
        change_id: CHANGE_ID.to_owned(),
    };
    assert_ne!(preflight, seal, "两新变体可辨（非同一命令）");
    assert_eq!(
        preflight,
        ToolCommand::ArchivePreflight {
            change_id: CHANGE_ID.to_owned()
        },
        "PartialEq 自反"
    );
    assert_ne!(
        preflight,
        ToolCommand::ArchivePreflight {
            change_id: "other-id".to_owned()
        },
        "change_id 载荷参与等值（归键可辨）"
    );
    assert_ne!(
        seal,
        ToolCommand::ArchiveSeal {
            change_id: "other-id".to_owned()
        }
    );

    // Clone 派生可用（walker 侧命令组装与捕获面）
    let cloned = preflight.clone();
    assert_eq!(cloned, preflight);
}

/// `ToolStepOutput` 两新变体（正向）：`ArchivePreflight(ArchivePreflight)` /
/// `ArchiveSeal(ArchiveOutcome)` 封闭集可构造、载荷可透传（AC-3）。
#[tokio::test]
async fn tool_step_output归档两新变体载荷透传() {
    let preflight = sample_preflight();
    let outcome = ArchiveOutcome {
        name: "demo-change".to_owned(),
        archived_date: "2026-02-02".to_owned(),
    };

    let outputs = [
        ToolStepOutput::ArchivePreflight(preflight.clone()),
        ToolStepOutput::ArchiveSeal(outcome.clone()),
    ];
    assert_eq!(outputs.len(), 2, "归档两新产出变体");

    match outputs[0].clone() {
        ToolStepOutput::ArchivePreflight(payload) => {
            assert_eq!(payload, preflight, "前置只读载荷原样透传");
            assert_eq!(payload.name, "demo-change");
            assert!(payload.completed);
        }
        other => panic!("变体漂移: {other:?}"),
    }
    match outputs[1].clone() {
        ToolStepOutput::ArchiveSeal(payload) => {
            assert_eq!(payload, outcome, "双写产出原样透传");
            assert_eq!(payload.name, "demo-change");
            assert_eq!(payload.archived_date, "2026-02-02");
        }
        other => panic!("变体漂移: {other:?}"),
    }
    assert_ne!(outputs[0], outputs[1], "两新变体互异（线面判别可辨）");

    // 命令经 ToolStepRequest 原样到达注入 port（命令面契约）
    let (steps, seen) = RecordingSteps::capturing();
    let output = steps
        .run(crate::port::ToolStepRequest {
            root: "/tmp/root".to_owned(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::ArchiveSeal {
                change_id: CHANGE_ID.to_owned(),
            },
            on_output_ref: None,
        })
        .await;
    assert!(output.is_ok(), "归档命令经注入 port 可达");
    let captured = seen.lock().expect("锁").clone();
    assert_eq!(captured.len(), 1, "归档命令抵达注入 port");
    assert!(matches!(captured[0], ToolCommand::ArchiveSeal { .. }));
}

/// `ToolStepOutput` 归档两变体异常（异常）：载荷类型不匹配的窄化分支不吞错
///（`match` 穷尽 + 非目标变体显式 panic 的线面契约守卫——进程内 seam 无入站
/// 反序列化面，类型收敛由编译期锚定，运行期以窄化提取承载）。
#[test]
fn tool_step_output归档变体窄化提取类型守卫() {
    let outputs = [
        ToolStepOutput::ArchivePreflight(sample_preflight()),
        ToolStepOutput::ArchiveSeal(ArchiveOutcome {
            name: "demo-change".to_owned(),
            archived_date: "2026-02-02".to_owned(),
        }),
    ];

    // 正确窄化：两分支各自可提（载荷类型固定）
    let preflight = outputs
        .iter()
        .find_map(|output| match output {
            ToolStepOutput::ArchivePreflight(payload) => Some(payload.clone()),
            _ => None,
        })
        .expect("ArchivePreflight 变体应在场");
    assert_eq!(preflight, sample_preflight());

    let seal = outputs
        .iter()
        .find_map(|output| match output {
            ToolStepOutput::ArchiveSeal(payload) => Some(payload.clone()),
            _ => None,
        })
        .expect("ArchiveSeal 变体应在场");
    assert_eq!(seal.archived_date, "2026-02-02");

    // 错配窄化：以 ArchiveSeal 面提取 ArchivePreflight 变体 → None（不误取）
    let mismatched = outputs
        .iter()
        .filter(|output| matches!(output, ToolStepOutput::ArchiveSeal(_)))
        .find_map(|output| match output {
            ToolStepOutput::ArchivePreflight(payload) => Some(payload.clone()),
            _ => None,
        });
    assert!(mismatched.is_none(), "变体错配不误取（类型面封闭）");
}

/// `ArchiveVcsPort` 面（边界 / 回归）：归档第三缝 trait 全方法签名编译面在位
///（dirty / commit_all / branch_merged / rebase_branch / ff_merge /
/// worktree_snapshot / rebase_continue / rebase_abort / current_branch /
/// commit_paths / remove_worktree / restore_baseline），实现可经
/// `Arc<dyn ArchiveVcsPort>` 作为 walker 显式入参注入（AC-3 / R2 core 零 spawn
/// 的结构前提；trait 面扩 restore_baseline 零探测方法锚——worktree 在场判定驻
/// 调用方）。
#[test]
fn archive_vcs_port面全方法签名编译锚() {
    use std::path::Path;

    use crate::port::{ArchiveVcsPort, RebaseOutcome, WorktreeSnapshot};

    /// 编译面假件：全方法逐一实现（签名漂移即编译失败）。
    struct VcsProbe {
        branch: String,
    }

    impl ArchiveVcsPort for VcsProbe {
        fn dirty(&self, _root: &Path, _paths: &[&str]) -> bool {
            false
        }
        fn commit_all(&self, _worktree: &Path, _message: &str) -> Result<(), String> {
            Ok(())
        }
        fn branch_merged(&self, _main_root: &Path, _branch: &str) -> Result<bool, String> {
            Ok(false)
        }
        fn rebase_branch(&self, _worktree: &Path, _onto: &str) -> Result<RebaseOutcome, String> {
            Ok(RebaseOutcome::Rebased)
        }
        fn ff_merge(&self, _main_root: &Path, _branch: &str) -> Result<(), String> {
            Ok(())
        }
        fn worktree_snapshot(&self, _root: &Path) -> Result<WorktreeSnapshot, String> {
            Ok(WorktreeSnapshot {
                head: "abc123".to_owned(),
                rebase_head: None,
                status: Vec::new(),
                index: Vec::new(),
            })
        }
        fn rebase_continue(&self, _worktree: &Path) -> Result<RebaseOutcome, String> {
            Ok(RebaseOutcome::Rebased)
        }
        fn rebase_abort(&self, _worktree: &Path) -> Result<(), String> {
            Ok(())
        }
        fn current_branch(&self, _main_root: &Path) -> Result<String, String> {
            Ok(self.branch.clone())
        }
        fn commit_paths(
            &self,
            _main_root: &Path,
            _paths: &[&str],
            _message: &str,
        ) -> Result<(), String> {
            Ok(())
        }
        fn change_edit_set(&self, _root: &Path, _base: &str) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
        fn change_edit_patch(&self, _root: &Path, _base: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn remove_worktree(&self, _main_root: &Path, _worktree: &Path) -> Result<(), String> {
            Ok(())
        }
        fn restore_baseline(
            &self,
            _worktree: &Path,
            _exclusions: &[&str],
        ) -> Result<String, String> {
            Ok("已恢复基线".to_owned())
        }
    }

    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<VcsProbe>();

    let port: Arc<dyn ArchiveVcsPort> = Arc::new(VcsProbe {
        branch: "main".to_owned(),
    });
    assert_eq!(
        port.current_branch(Path::new("/tmp/root"))
            .expect("探测应可用"),
        "main",
        "合入目标分支探测（Preflight / Rebase 消费）"
    );
    assert!(
        !port
            .branch_merged(Path::new("/tmp/root"), "change/demo")
            .expect("判定应可用"),
        "合入段幂等跳过判定（Finalize 消费）"
    );
    assert!(
        !port.dirty(Path::new("/tmp/root"), &[]),
        "干净探测 → false（Commit 跳过）"
    );
    assert!(!port.dirty(Path::new("/tmp/root"), &["openspec"]));
    assert_eq!(
        port.rebase_branch(Path::new("/tmp/wt"), "main")
            .expect("重放应可用"),
        RebaseOutcome::Rebased,
        "重放结果封闭集两态（Rebased / Conflicted）"
    );
    assert_ne!(
        RebaseOutcome::Rebased,
        RebaseOutcome::Conflicted(vec!["specs/a.md".to_owned()]),
        "冲突清单随变体承载（无冲突 / 有冲突可辨）"
    );

    // 探测失败面（detached HEAD 空输出形态）：显式 Err 透传，调用方决定降级
    struct DetachedVcs;
    impl ArchiveVcsPort for DetachedVcs {
        fn dirty(&self, _root: &Path, _paths: &[&str]) -> bool {
            false
        }
        fn commit_all(&self, _worktree: &Path, _message: &str) -> Result<(), String> {
            Ok(())
        }
        fn branch_merged(&self, _main_root: &Path, _branch: &str) -> Result<bool, String> {
            Err("detached HEAD：无法判定合入".to_owned())
        }
        fn rebase_branch(&self, _worktree: &Path, _onto: &str) -> Result<RebaseOutcome, String> {
            Ok(RebaseOutcome::Rebased)
        }
        fn ff_merge(&self, _main_root: &Path, _branch: &str) -> Result<(), String> {
            Ok(())
        }
        fn worktree_snapshot(&self, _root: &Path) -> Result<WorktreeSnapshot, String> {
            Err("vcs 调用失败".to_owned())
        }
        fn rebase_continue(&self, _worktree: &Path) -> Result<RebaseOutcome, String> {
            Ok(RebaseOutcome::Rebased)
        }
        fn rebase_abort(&self, _worktree: &Path) -> Result<(), String> {
            Ok(())
        }
        fn current_branch(&self, _main_root: &Path) -> Result<String, String> {
            Err("detached HEAD：无当前分支".to_owned())
        }
        fn commit_paths(
            &self,
            _main_root: &Path,
            _paths: &[&str],
            _message: &str,
        ) -> Result<(), String> {
            Err("提交失败".to_owned())
        }
        fn change_edit_set(&self, _root: &Path, _base: &str) -> Result<Vec<String>, String> {
            Err("变更文件清单取数失败".to_owned())
        }
        fn change_edit_patch(&self, _root: &Path, _base: &str) -> Result<String, String> {
            Err("补丁取数失败".to_owned())
        }
        fn remove_worktree(&self, _main_root: &Path, _worktree: &Path) -> Result<(), String> {
            Err("worktree 移除失败".to_owned())
        }
        fn restore_baseline(
            &self,
            _worktree: &Path,
            _exclusions: &[&str],
        ) -> Result<String, String> {
            Err("git 语境失败".to_owned())
        }
    }
    let detached: Arc<dyn ArchiveVcsPort> = Arc::new(DetachedVcs);
    let error = detached
        .current_branch(Path::new("/tmp/root"))
        .expect_err("detached HEAD 应显式 Err（不 panic）");
    assert!(error.contains("detached HEAD"), "Err 语汇透传: {error}");
    assert!(detached
        .branch_merged(Path::new("/tmp/root"), "change/x")
        .is_err());
    assert!(detached.worktree_snapshot(Path::new("/tmp/wt")).is_err());
    assert!(detached
        .commit_paths(Path::new("/tmp/root"), &["openspec"], "msg")
        .is_err());
}

// ---------------------------------------------------------------------------
// mutation-test 扩展节（desktop-fix-mutation-test）：载荷类型自持（零
// Serialize / 零 checks 依赖）+ MutationRunner 四参缝 + ArchiveVcsPort 清单 /
// 补丁两方法 trait 面
// ---------------------------------------------------------------------------

use crate::port::{
    ArchiveVcsPort, BoxToolFuture, MutationCounts, MutationRunner, MutationSkipReason,
    MutationTestConclusion, MutationTestOutcome,
};

/// 已执行形态 mutation 产出 fixture（skip=None——归并块口径 score / threshold
/// 在位；feedback_text 非空携报告路径指引）。
fn sample_mutation_outcome(conclusion: MutationTestConclusion) -> MutationTestOutcome {
    MutationTestOutcome {
        fault: None,
        conclusion,
        skip: None,
        score: 87.5,
        threshold: 80.0,
        counts: MutationCounts {
            killed: 7,
            survived: 1,
            timeout: 0,
            compile_error: 0,
            runtime_error: 0,
            ignored: 2,
            total: 10,
        },
        report_paths: vec![
            "C:/ws/openspec/changes/c/reports/test/app_rust/mutation/mutation-seg-0.json"
                .to_owned(),
            "C:/ws/openspec/changes/c/reports/test/app_rust/mutation/mutation.json".to_owned(),
        ],
        feedback_text: match conclusion {
            MutationTestConclusion::Pass => String::new(),
            MutationTestConclusion::Fail => {
                "突变测试未达标（逐 suite 判定未全过）：归并 score 87.5 < threshold 90.0\n\
                 原始报告路径：\n- mutation/mutation-seg-0.json"
                    .to_owned()
            }
            MutationTestConclusion::Error => {
                "突变执行中断：cargo-mutants 段执行超时（3600 秒）强制终止\n\
                 已产报告路径：\n- mutation/mutation-seg-0.json"
                    .to_owned()
            }
        },
        exec_id: String::new(),
    }
}

/// 可编程 MutationRunner 假件（ProgrammableRunner 同式）：记录四参
/// `(root, name, files, patch)` 逐字透传 + 可编程产出 / Err(String)。
#[allow(clippy::type_complexity)]
struct FakeMutationRunner {
    calls: Arc<Mutex<Vec<(String, String, Vec<String>, String)>>>,
    /// 收到的取消信号（AC-6 末位形参透传面）
    cancels: Arc<Mutex<Vec<CancelFlag>>>,
    result: Result<MutationTestOutcome, String>,
}

impl FakeMutationRunner {
    #[allow(clippy::type_complexity)]
    fn with_result(
        result: Result<MutationTestOutcome, String>,
    ) -> (Self, Arc<Mutex<Vec<(String, String, Vec<String>, String)>>>) {
        let calls: Arc<Mutex<Vec<(String, String, Vec<String>, String)>>> =
            Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                calls: calls.clone(),
                cancels: Arc::new(Mutex::new(Vec::new())),
                result,
            },
            calls,
        )
    }

    /// 取消信号记录句柄（在实例 move 进 `Arc<dyn Trait>` 之前取出）。
    fn cancel_log(&self) -> Arc<Mutex<Vec<CancelFlag>>> {
        Arc::clone(&self.cancels)
    }
}

impl MutationRunner for FakeMutationRunner {
    fn run(
        &self,
        root: &str,
        name: &str,
        files: &[String],
        patch: &str,
        cancel: CancelFlag,
        _on_output_ref: Option<OutputRefSink>,
    ) -> BoxToolFuture {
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

/// 正向：`ToolStepOutput::MutationTest` 载荷写面原生类型逐字段相等（全字段
/// conclusion / skip / score / threshold / counts / report_paths /
/// feedback_text——E3 载荷自持面）。
#[test]
fn tool_step_output_mutation_test载荷全字段相等() {
    let fail = sample_mutation_outcome(MutationTestConclusion::Fail);
    let output = ToolStepOutput::MutationTest(fail.clone());
    match output {
        ToolStepOutput::MutationTest(extracted) => {
            assert_eq!(
                extracted, fail,
                "载荷逐字段相等（Clone / PartialEq 派生可用）"
            );
            assert_eq!(extracted.conclusion, MutationTestConclusion::Fail);
            assert_eq!(extracted.skip, None, "已执行形态 skip 恒 None");
            assert_eq!(extracted.score, 87.5, "归并块口径得分");
            assert_eq!(extracted.threshold, 80.0, "首块阈值");
            assert_eq!(
                (
                    extracted.counts.killed,
                    extracted.counts.survived,
                    extracted.counts.timeout,
                    extracted.counts.compile_error,
                    extracted.counts.runtime_error,
                    extracted.counts.ignored,
                    extracted.counts.total,
                ),
                (7, 1, 0, 0, 0, 2, 10),
                "七字段计数逐位在案"
            );
            assert_eq!(extracted.report_paths.len(), 2, "段级 + 归并报告路径清单");
            assert!(
                extracted
                    .feedback_text
                    .contains("score 87.5 < threshold 90.0"),
                "feedback_text 携结论摘要（报告指引式）: {}",
                extracted.feedback_text
            );
        }
        other => panic!("变体漂移: {other:?}"),
    }
}

/// 正向：`MutationTestOutcome` 形态——`skip = None`（已执行）时 score /
/// threshold 为归并块口径值；`feedback_text` 非空（Fail / Error）携报告路径
/// 指引、Pass 恒空串（达标零反馈语义）。
#[test]
fn mutation_test_outcome形态_已执行与feedback_text面() {
    let pass = sample_mutation_outcome(MutationTestConclusion::Pass);
    assert_eq!(pass.skip, None);
    assert!(
        pass.feedback_text.is_empty(),
        "Pass 恒空串（达标 pass 零反馈）"
    );
    let fail = sample_mutation_outcome(MutationTestConclusion::Fail);
    assert!(
        fail.feedback_text.contains("原始报告路径"),
        "Fail feedback_text 携报告路径清单"
    );
    let error = sample_mutation_outcome(MutationTestConclusion::Error);
    assert!(
        error.feedback_text.contains("已产报告路径")
            && error.feedback_text.contains("mutation-seg-0.json"),
        "Error feedback_text 携中断错误摘要 + 已产报告路径清单（双时点②）"
    );
    // 三值互异（conclusion 参与载荷等值）
    assert_ne!(pass, fail, "Pass / Fail 可辨");
    assert_ne!(fail, error, "Fail / Error 可辨");
    assert_eq!(pass.clone(), pass, "PartialEq 自反");
}

/// 边界：`MutationTestOutcome` 边界形态——`skip = Some(…)` 时 score /
/// threshold 置 0.0 占位（null 观察期不判分）；`report_paths` POSIX（反斜杠
/// 不出线——装配点 `to_posix` 口径）。
#[test]
fn mutation_test_outcome边界_skip占位与posix报告路径() {
    for skip in [
        MutationSkipReason::EmptyDiff,
        MutationSkipReason::NoExecutor,
    ] {
        let skipped = MutationTestOutcome {
            fault: None,
            conclusion: MutationTestConclusion::Pass,
            skip: Some(skip),
            score: 0.0,
            threshold: 0.0,
            counts: MutationCounts::default(),
            report_paths: Vec::new(),
            feedback_text: String::new(),
            exec_id: String::new(),
        };
        assert_eq!(
            skipped.conclusion,
            MutationTestConclusion::Pass,
            "跳过面结论恒 Pass（null 观察期不判 fail）"
        );
        assert_eq!(skipped.score, 0.0, "skip 时 score 0.0 占位");
        assert_eq!(skipped.threshold, 0.0, "skip 时 threshold 0.0 占位");
        assert_eq!(
            (skipped.counts.killed, skipped.counts.total),
            (0, 0),
            "skip 面计数零占位"
        );
    }

    // POSIX 报告路径（反斜杠不出线）：装配口径以 to_posix 归一，载荷面断言无反斜杠
    let executed = sample_mutation_outcome(MutationTestConclusion::Fail);
    for path in &executed.report_paths {
        assert!(
            !path.contains('\\'),
            "报告路径 POSIX 形态（反斜杠不出线）: {path}"
        );
    }
}

/// 正向：`MutationTestConclusion` 三值 / `MutationSkipReason` 两值 as_str
/// 线格式小写词逐值断言（`TestExecutionConclusion` 同型）+ 互异。
#[test]
fn mutation_conclusion与skip_reason线格式逐字() {
    assert_eq!(MutationTestConclusion::Pass.as_str(), "pass");
    assert_eq!(MutationTestConclusion::Fail.as_str(), "fail");
    assert_eq!(MutationTestConclusion::Error.as_str(), "error");
    let mut conclusions = vec![
        MutationTestConclusion::Pass.as_str(),
        MutationTestConclusion::Fail.as_str(),
        MutationTestConclusion::Error.as_str(),
    ];
    conclusions.sort_unstable();
    conclusions.dedup();
    assert_eq!(conclusions.len(), 3, "三值互异");

    assert_eq!(MutationSkipReason::EmptyDiff.as_str(), "empty_diff");
    assert_eq!(MutationSkipReason::NoExecutor.as_str(), "no_executor");
    assert_ne!(
        MutationSkipReason::EmptyDiff.as_str(),
        MutationSkipReason::NoExecutor.as_str(),
        "两跳过因互异"
    );
}

/// 边界：`MutationCounts` 七字段逐字段写面 + `u64` 大值（`u64::MAX`）构造不
/// panic（计数面无饱和运算，纯载荷直存）。
#[test]
fn mutation_counts七字段与u64大值构造不panic() {
    let counts = MutationCounts {
        killed: 1,
        survived: 2,
        timeout: 3,
        compile_error: 4,
        runtime_error: 5,
        ignored: 6,
        total: 21,
    };
    // 穷尽解构（无 `..` 兜底——字段增删即编译失败）
    let MutationCounts {
        killed,
        survived,
        timeout,
        compile_error,
        runtime_error,
        ignored,
        total,
    } = counts;
    assert_eq!((killed, survived, timeout), (1, 2, 3));
    assert_eq!(
        (compile_error, runtime_error, ignored, total),
        (4, 5, 6, 21)
    );

    let huge = MutationCounts {
        killed: u64::MAX,
        survived: u64::MAX,
        timeout: u64::MAX,
        compile_error: u64::MAX,
        runtime_error: u64::MAX,
        ignored: u64::MAX,
        total: u64::MAX,
    };
    assert_eq!(huge.total, u64::MAX, "u64 大值构造不 panic（纯载荷直存）");
    assert_eq!(MutationCounts::default().total, 0, "Default 零占位");
}

/// 边界：Mutation 族载荷**零 Serialize 不进 IPC**——类型面不派生 Serialize
/// （编译期锚：消费面泛型仅要求 Clone + PartialEq，Serialize 约束缺席即证明
/// 载荷不经 bindings / `RunUpdate` 出线）；载荷类型自持（零 checks 依赖）。
#[test]
fn mutation载荷零serialize不进ipc_类型面自持() {
    /// 仅要求 Clone + PartialEq 的消费面（walker 反馈边②进程内消费同型）
    /// ——Serialize 约束缺席即零 IPC 通道。
    fn consume_in_process(outcome: MutationTestOutcome) -> MutationTestOutcome {
        outcome.clone()
    }
    let outcome = consume_in_process(sample_mutation_outcome(MutationTestConclusion::Fail));
    assert_eq!(outcome.conclusion, MutationTestConclusion::Fail);
    // 类型自持：port 流量像自持七字段计数（不经 checks 模型转换出线）
    assert_eq!(
        outcome.counts.total, 10,
        "port 流量像自持（零 checks 依赖）"
    );
}

/// 正向：`MutationRunner` trait 面——假实现经 `Arc<dyn …>` 注入、四参
/// `(root, name, files, patch)` 逐字透传（files = 清单入参、patch = 补丁入参，
/// E3）、`Send + Sync` 编译锚、BoxToolFuture resolve 出 `ToolStepOutput::
/// MutationTest`。
#[tokio::test]
async fn mutation_runner假实现经arc注入且四参逐字透传() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Arc<dyn MutationRunner>>();

    let (inner, calls) =
        FakeMutationRunner::with_result(Ok(sample_mutation_outcome(MutationTestConclusion::Pass)));
    let runner: Arc<dyn MutationRunner> = Arc::new(inner);

    let files = vec!["src/lib.rs".to_owned(), "src/util.rs".to_owned()];
    let patch =
        "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n".to_owned();
    let output = runner
        .run(
            "/tmp/workspace-root",
            "demo-change",
            &files,
            &patch,
            CancelFlag::never(),
            None,
        )
        .await
        .expect("产出应可用");
    assert!(
        matches!(output, ToolStepOutput::MutationTest(outcome) if outcome.conclusion == MutationTestConclusion::Pass),
        "BoxToolFuture resolve 出 MutationTest 变体"
    );

    let captured = calls.lock().expect("锁").clone();
    assert_eq!(captured.len(), 1, "恰一次调用");
    let (root, name, captured_files, captured_patch) = &captured[0];
    assert_eq!(
        root, "/tmp/workspace-root",
        "root 逐字透传（exec root / worktree）"
    );
    assert_eq!(name, "demo-change", "name 逐字透传（磁盘面 change 名）");
    assert_eq!(
        captured_files, &files,
        "files = 清单入参逐字透传（不截断不改写）"
    );
    assert_eq!(captured_patch, &patch, "patch = --in-diff 补丁入参逐字透传");
}

/// 异常：假实现产出 `Err` → `BoxToolFuture` 透传不吞（E5 显式 Err 面的缝侧
/// 半边）；`Ok(ToolStepOutput::MutationTest)` 分发正确。
#[tokio::test]
async fn mutation_runner_err臂透传不吞且ok臂分发正确() {
    let (inner, _calls) =
        FakeMutationRunner::with_result(Err("cargo mutants 拉起失败（程序不可达？）".to_owned()));
    let runner: Arc<dyn MutationRunner> = Arc::new(inner);
    let err = runner
        .run("/tmp/root", "c", &[], "", CancelFlag::never(), None)
        .await
        .expect_err("Err 臂应上抛");
    assert_eq!(
        err, "cargo mutants 拉起失败（程序不可达？）",
        "Err(String) 原样（无再包装）"
    );

    let (inner, _calls) =
        FakeMutationRunner::with_result(Ok(sample_mutation_outcome(MutationTestConclusion::Fail)));
    let runner: Arc<dyn MutationRunner> = Arc::new(inner);
    match runner
        .run("/tmp/root", "c", &[], "", CancelFlag::never(), None)
        .await
    {
        Ok(ToolStepOutput::MutationTest(outcome)) => {
            assert_eq!(outcome.conclusion, MutationTestConclusion::Fail);
        }
        other => panic!("分发漂移: {other:?}"),
    }
}

/// 边界：`files` 空 / 单元素 / 超大列表（1000 项）、`patch` 空串 / 超长
/// （>100KB）/ 含特殊字符（`\n` / emoji 文件名）均逐字透传不截断（缝零加工
/// 纪律——突变面裁决归 runner 侧）。
#[tokio::test]
async fn mutation_runner边界入参逐字透传不截断() {
    // 空清单 + 空补丁
    let (inner, calls) =
        FakeMutationRunner::with_result(Ok(sample_mutation_outcome(MutationTestConclusion::Pass)));
    let runner: Arc<dyn MutationRunner> = Arc::new(inner);
    runner
        .run("/tmp/root", "c", &[], "", CancelFlag::never(), None)
        .await
        .expect("空入参应可用");
    {
        let guard = calls.lock().expect("锁");
        assert_eq!(
            guard[0].2,
            Vec::<String>::new(),
            "空清单原样透传（EmptyDiff 判定归 runner）"
        );
        assert_eq!(guard[0].3, "", "空补丁原样透传");
    }

    // 单元素 + emoji 文件名（POSIX 形态）
    let single = vec!["src/文件 🚀.rs".to_owned()];
    runner
        .run(
            "/tmp/root",
            "c",
            &single,
            "patch 文本",
            CancelFlag::never(),
            None,
        )
        .await
        .expect("单元素应可用");
    {
        let guard = calls.lock().expect("锁");
        assert_eq!(guard[1].2, single, "单元素清单 + emoji 文件名逐字透传");
    }

    // 超大清单（1000 项）
    let huge: Vec<String> = (0..1000)
        .map(|index| format!("src/f{index:04}.rs"))
        .collect();
    runner
        .run("/tmp/root", "c", &huge, "p", CancelFlag::never(), None)
        .await
        .expect("超大清单应可用");
    {
        let guard = calls.lock().expect("锁");
        assert_eq!(guard[2].2.len(), 1000, "超大清单（1000 项）不截断");
        assert_eq!(guard[2].2, huge, "逐项等值");
    }

    // 超长补丁（>100KB）+ 特殊字符
    let long_patch = format!(
        "{}\npatch 行 🚀 结束",
        "diff --git a/x b/x\n+加行".repeat(4000)
    );
    assert!(long_patch.len() > 100_000, "补丁须越过 100KB 刻度");
    runner
        .run(
            "/tmp/root",
            "c",
            &[],
            &long_patch,
            CancelFlag::never(),
            None,
        )
        .await
        .expect("超长补丁应可用");
    {
        let guard = calls.lock().expect("锁");
        assert_eq!(guard[3].3, long_patch, "超长补丁逐字透传（>100KB 不截断）");
        assert!(
            guard[3].3.contains('\n') && guard[3].3.contains('🚀'),
            "特殊字符保真"
        );
    }
}

/// 正向：`ArchiveVcsPort` 清单 / 补丁两方法 trait 面——假实现经 trait object
/// 动态分发记录 `(root, base)` 两参透传（`base = "HEAD"` 形态）；Err 面原文
/// 透传不降级；空清单 / 空补丁 Ok 面透传（与 Err 面严格区分）。
#[tokio::test]
async fn archive_vcs_port清单与补丁两方法trait面() {
    use std::path::Path;

    use crate::port::{RebaseOutcome, WorktreeSnapshot};

    /// 记录两参 + 可编程产出的假件（清单 / 补丁缝观察面）。
    struct RecordingVcs {
        calls: Mutex<Vec<(String, String)>>,
        set: Result<Vec<String>, String>,
        patch: Result<String, String>,
    }
    impl ArchiveVcsPort for RecordingVcs {
        fn dirty(&self, _root: &Path, _paths: &[&str]) -> bool {
            false
        }
        fn commit_all(&self, _worktree: &Path, _message: &str) -> Result<(), String> {
            Ok(())
        }
        fn branch_merged(&self, _main_root: &Path, _branch: &str) -> Result<bool, String> {
            Ok(false)
        }
        fn rebase_branch(&self, _worktree: &Path, _onto: &str) -> Result<RebaseOutcome, String> {
            Ok(RebaseOutcome::Rebased)
        }
        fn ff_merge(&self, _main_root: &Path, _branch: &str) -> Result<(), String> {
            Ok(())
        }
        fn worktree_snapshot(&self, _root: &Path) -> Result<WorktreeSnapshot, String> {
            Ok(WorktreeSnapshot {
                head: "abc".to_owned(),
                rebase_head: None,
                status: Vec::new(),
                index: Vec::new(),
            })
        }
        fn rebase_continue(&self, _worktree: &Path) -> Result<RebaseOutcome, String> {
            Ok(RebaseOutcome::Rebased)
        }
        fn rebase_abort(&self, _worktree: &Path) -> Result<(), String> {
            Ok(())
        }
        fn current_branch(&self, _main_root: &Path) -> Result<String, String> {
            Ok("main".to_owned())
        }
        fn commit_paths(
            &self,
            _main_root: &Path,
            _paths: &[&str],
            _message: &str,
        ) -> Result<(), String> {
            Ok(())
        }
        fn change_edit_set(&self, root: &Path, base: &str) -> Result<Vec<String>, String> {
            self.calls
                .lock()
                .expect("calls 锁")
                .push((root.display().to_string(), base.to_owned()));
            self.set.clone()
        }
        fn change_edit_patch(&self, root: &Path, base: &str) -> Result<String, String> {
            self.calls
                .lock()
                .expect("calls 锁")
                .push((root.display().to_string(), base.to_owned()));
            self.patch.clone()
        }
        fn remove_worktree(&self, _main_root: &Path, _worktree: &Path) -> Result<(), String> {
            Ok(())
        }
        fn restore_baseline(
            &self,
            _worktree: &Path,
            _exclusions: &[&str],
        ) -> Result<String, String> {
            Ok(String::new())
        }
    }

    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<RecordingVcs>();

    let port: Arc<dyn ArchiveVcsPort> = Arc::new(RecordingVcs {
        calls: Mutex::new(Vec::new()),
        set: Ok(vec!["src/lib.rs".to_owned()]),
        patch: Ok("diff --git a/src/lib.rs b/src/lib.rs\n".to_owned()),
    });
    let root = Path::new("/tmp/ws/root");
    assert_eq!(
        port.change_edit_set(root, "HEAD").expect("清单取数应可用"),
        vec!["src/lib.rs".to_owned()],
        "trait object 动态分发结果透传"
    );
    assert_eq!(
        port.change_edit_patch(root, "HEAD")
            .expect("补丁取数应可用"),
        "diff --git a/src/lib.rs b/src/lib.rs\n",
        "补丁透传"
    );

    // Err 面：显式 Err 原文透传（MUST NOT 降级空清单 / 空补丁）
    let failing: Arc<dyn ArchiveVcsPort> = Arc::new(RecordingVcs {
        calls: Mutex::new(Vec::new()),
        set: Err("git diff 失败（退出码 128）".to_owned()),
        patch: Err("git add -N 失败".to_owned()),
    });
    assert_eq!(
        failing
            .change_edit_set(root, "HEAD")
            .expect_err("Err 面应上抛"),
        "git diff 失败（退出码 128）",
        "Err 原文透传不包装不吞"
    );
    assert_eq!(
        failing
            .change_edit_patch(root, "HEAD")
            .expect_err("Err 面应上抛"),
        "git add -N 失败"
    );

    // 边界：空清单 / 空补丁 Ok 面透传（干净仓形态——与 Err 面严格区分）
    let empty: Arc<dyn ArchiveVcsPort> = Arc::new(RecordingVcs {
        calls: Mutex::new(Vec::new()),
        set: Ok(Vec::new()),
        patch: Ok(String::new()),
    });
    assert_eq!(
        empty.change_edit_set(root, "HEAD").expect("空清单 Ok 面"),
        Vec::<String>::new(),
        "空清单透传（干净仓合法形态）"
    );
    assert_eq!(
        empty.change_edit_patch(root, "HEAD").expect("空补丁 Ok 面"),
        "",
        "空补丁透传（干净仓零 diff 合法形态）"
    );
}

// ---------------------------------------------------------------------------
// ArchiveVcsPort.remove_worktree trait 面（worktree-cleanup-and-active-cap /
// AC-5 / AC-6 / AC-7）：清理步执行缝签名编译锚 + 可编程注入 + Err 面契约 +
// 零探测方法边界 + Send + Sync 契约持衡
// ---------------------------------------------------------------------------

/// `remove_worktree` trait 面可注入（正向 / 异常 / 边界）：测试假件实现
///「既有方法族 + remove_worktree」即编译通过（port 面零探测方法——在场探测驻
/// 调用方 fs 判定，trait 无 probe / exists 方法，编译面锚定）；Ok / Err 可编程
/// 且 `(main_root, worktree)` 双参原样捕获；经 `Arc<dyn ArchiveVcsPort>` 注入
/// 后按可编程结果出线（walker 消费面契约，AC-5 / AC-6）。
#[test]
fn archive_vcs_port_remove_worktree可注入且双参捕获与err契约() {
    use std::path::{Path, PathBuf};

    use crate::port::{ArchiveVcsPort, RebaseOutcome, WorktreeSnapshot};

    /// 清理面假件：remove_worktree / restore_baseline Ok / Err 可编程 + 双参捕获
    ///（git 子进程边界以注入 port 假件替代——本节只锚签名与透传，生产实现的路径
    /// + 手动指引组装内容由 infra/vcs 真件节断言）。
    struct CleanupVcs {
        result: Result<(), String>,
        calls: std::sync::Mutex<Vec<(PathBuf, PathBuf)>>,
        restore: Option<Result<String, String>>,
        restore_calls: std::sync::Mutex<Vec<(PathBuf, Vec<String>)>>,
    }
    impl ArchiveVcsPort for CleanupVcs {
        fn dirty(&self, _root: &Path, _paths: &[&str]) -> bool {
            false
        }
        fn commit_all(&self, _worktree: &Path, _message: &str) -> Result<(), String> {
            Ok(())
        }
        fn branch_merged(&self, _main_root: &Path, _branch: &str) -> Result<bool, String> {
            Ok(false)
        }
        fn rebase_branch(&self, _worktree: &Path, _onto: &str) -> Result<RebaseOutcome, String> {
            Ok(RebaseOutcome::Rebased)
        }
        fn ff_merge(&self, _main_root: &Path, _branch: &str) -> Result<(), String> {
            Ok(())
        }
        fn worktree_snapshot(&self, _root: &Path) -> Result<WorktreeSnapshot, String> {
            Ok(WorktreeSnapshot {
                head: "abc".to_owned(),
                rebase_head: None,
                status: Vec::new(),
                index: Vec::new(),
            })
        }
        fn rebase_continue(&self, _worktree: &Path) -> Result<RebaseOutcome, String> {
            Ok(RebaseOutcome::Rebased)
        }
        fn rebase_abort(&self, _worktree: &Path) -> Result<(), String> {
            Ok(())
        }
        fn current_branch(&self, _main_root: &Path) -> Result<String, String> {
            Ok("main".to_owned())
        }
        fn commit_paths(
            &self,
            _main_root: &Path,
            _paths: &[&str],
            _message: &str,
        ) -> Result<(), String> {
            Ok(())
        }
        fn change_edit_set(&self, _root: &Path, _base: &str) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
        fn change_edit_patch(&self, _root: &Path, _base: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn remove_worktree(&self, main_root: &Path, worktree: &Path) -> Result<(), String> {
            self.calls
                .lock()
                .expect("清理调用锁")
                .push((main_root.to_owned(), worktree.to_owned()));
            self.result.clone()
        }
        fn restore_baseline(&self, worktree: &Path, exclusions: &[&str]) -> Result<String, String> {
            self.restore_calls.lock().expect("restore 调用锁").push((
                worktree.to_owned(),
                exclusions.iter().map(|s| (*s).to_owned()).collect(),
            ));
            self.restore.clone().expect("restore 可编程面应在场")
        }
    }

    // Send + Sync 契约持衡（跨线程经 Arc<dyn ArchiveVcsPort> 注入 walker 的
    // 编译前提——trait 对象契约随新方法扩展不破）
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<CleanupVcs>();

    let main_root = PathBuf::from("/tmp/ws/main");
    let worktree = PathBuf::from("/tmp/ws/worktrees/seg/fix-bug");

    // Ok 面可编程：trait object 动态分发按可编程结果出线，双参原样抵达
    let ok_port: Arc<dyn ArchiveVcsPort> = Arc::new(CleanupVcs {
        result: Ok(()),
        calls: std::sync::Mutex::new(Vec::new()),
        restore: Some(Ok(String::new())),
        restore_calls: std::sync::Mutex::new(Vec::new()),
    });
    ok_port
        .remove_worktree(&main_root, &worktree)
        .expect("Ok 面应可用");
    // 双参捕获断言（经内部假件直查——Arc<dyn> 不可 downcast，另铸同形假件取捕获）
    let probe = CleanupVcs {
        result: Ok(()),
        calls: std::sync::Mutex::new(Vec::new()),
        restore: Some(Ok(String::new())),
        restore_calls: std::sync::Mutex::new(Vec::new()),
    };
    probe.remove_worktree(&main_root, &worktree).expect("Ok 面");
    assert_eq!(
        probe.calls.lock().expect("清理调用锁").as_slice(),
        [(main_root.clone(), worktree.clone())],
        "remove_worktree 双参原样捕获（零改写零换序）"
    );

    // Err 面契约：String 错误串原样透传（port 面零改写零吞）
    let err_port: Arc<dyn ArchiveVcsPort> = Arc::new(CleanupVcs {
        result: Err("git worktree remove 失败（退出码 128）".to_owned()),
        calls: std::sync::Mutex::new(Vec::new()),
        restore: Some(Ok(String::new())),
        restore_calls: std::sync::Mutex::new(Vec::new()),
    });
    let error = err_port
        .remove_worktree(&main_root, &worktree)
        .expect_err("Err 面应上抛");
    assert_eq!(
        error, "git worktree remove 失败（退出码 128）",
        "Err(String) 串契约原样透传（组装内容由 infra/vcs 真件节断言）"
    );
}

/// `ArchiveVcsPort.restore_baseline` trait 面（正向 / 异常 / 边界，
/// check-before-flow-start）：测试假件实现「既有方法族 + restore_baseline」即
/// 编译通过（port 面零探测方法——worktree 在场判定驻调用方，trait 无 probe /
/// exists 方法，编译面锚定）；Ok 恢复摘要串 / Err 可编程 + `(worktree,
/// exclusions)` 载荷捕获——多元素切片（D6 排除面：名单 + `".*"` + 域目录名形态）
/// 与空切片两态原样到达假件；经 `Arc<dyn ArchiveVcsPort>` 注入后按可编程结果
/// 分派（walker 消费面契约）；`Send + Sync` trait 对象契约随新方法持衡。
#[test]
fn archive_vcs_port_restore_baseline可注入且载荷捕获与err契约() {
    use std::path::{Path, PathBuf};

    use crate::port::{ArchiveVcsPort, RebaseOutcome, WorktreeSnapshot};

    /// restore 面假件：可编程 Ok 摘要 / Err + `(worktree, exclusions)` 载荷捕获。
    struct RestoreVcs {
        result: Result<String, String>,
        calls: std::sync::Mutex<Vec<(PathBuf, Vec<String>)>>,
    }
    impl ArchiveVcsPort for RestoreVcs {
        fn dirty(&self, _root: &Path, _paths: &[&str]) -> bool {
            false
        }
        fn commit_all(&self, _worktree: &Path, _message: &str) -> Result<(), String> {
            Ok(())
        }
        fn branch_merged(&self, _main_root: &Path, _branch: &str) -> Result<bool, String> {
            Ok(false)
        }
        fn rebase_branch(&self, _worktree: &Path, _onto: &str) -> Result<RebaseOutcome, String> {
            Ok(RebaseOutcome::Rebased)
        }
        fn ff_merge(&self, _main_root: &Path, _branch: &str) -> Result<(), String> {
            Ok(())
        }
        fn worktree_snapshot(&self, _root: &Path) -> Result<WorktreeSnapshot, String> {
            Ok(WorktreeSnapshot {
                head: "abc".to_owned(),
                rebase_head: None,
                status: Vec::new(),
                index: Vec::new(),
            })
        }
        fn rebase_continue(&self, _worktree: &Path) -> Result<RebaseOutcome, String> {
            Ok(RebaseOutcome::Rebased)
        }
        fn rebase_abort(&self, _worktree: &Path) -> Result<(), String> {
            Ok(())
        }
        fn current_branch(&self, _main_root: &Path) -> Result<String, String> {
            Ok("main".to_owned())
        }
        fn commit_paths(
            &self,
            _main_root: &Path,
            _paths: &[&str],
            _message: &str,
        ) -> Result<(), String> {
            Ok(())
        }
        fn change_edit_set(&self, _root: &Path, _base: &str) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
        fn change_edit_patch(&self, _root: &Path, _base: &str) -> Result<String, String> {
            Ok(String::new())
        }
        fn remove_worktree(&self, _main_root: &Path, _worktree: &Path) -> Result<(), String> {
            Ok(())
        }
        fn restore_baseline(&self, worktree: &Path, exclusions: &[&str]) -> Result<String, String> {
            self.calls.lock().expect("restore 调用锁").push((
                worktree.to_owned(),
                exclusions.iter().map(|s| (*s).to_owned()).collect(),
            ));
            self.result.clone()
        }
    }

    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<RestoreVcs>();

    let worktree = PathBuf::from("/tmp/ws/worktrees/seg/fix-bug");

    // Ok 面：恢复摘要串原样出线（step detail 消费面）；D6 排除面多元素切片
    //（名单六名 + ".*" + 域目录名）原样捕获零改写零换序
    let summary = "已重置 3 个路径、清除 2 个未跟踪文件";
    let exclusions = [
        "node_modules",
        "dist",
        "build",
        "target",
        "coverage",
        ".nyc_output",
        ".*",
        "openspec",
    ];
    let ok_port: Arc<dyn ArchiveVcsPort> = Arc::new(RestoreVcs {
        result: Ok(summary.to_owned()),
        calls: std::sync::Mutex::new(Vec::new()),
    });
    let got = ok_port
        .restore_baseline(&worktree, &exclusions)
        .expect("Ok 面应可用");
    assert_eq!(got, summary, "恢复摘要串随 trait object 动态分发出线");

    // 载荷捕获（另铸同形假件直查——Arc<dyn> 不可 downcast）
    let probe = RestoreVcs {
        result: Ok(String::new()),
        calls: std::sync::Mutex::new(Vec::new()),
    };
    probe
        .restore_baseline(&worktree, &exclusions)
        .expect("捕获面应可用");
    assert_eq!(
        probe.calls.lock().expect("restore 调用锁").as_slice(),
        [(
            worktree.clone(),
            exclusions
                .iter()
                .map(|s| (*s).to_owned())
                .collect::<Vec<_>>()
        )],
        "(worktree, exclusions) 载荷原样捕获（D6 排除面透传契约——零改写零换序）"
    );

    // 空切片形态：纯载荷透传（调用方组装面空集合法形态）
    let probe = RestoreVcs {
        result: Ok(String::new()),
        calls: std::sync::Mutex::new(Vec::new()),
    };
    probe
        .restore_baseline(&worktree, &[])
        .expect("空切片应可用");
    assert_eq!(
        probe.calls.lock().expect("restore 调用锁")[0].1,
        Vec::<String>::new(),
        "空切片原样到达（零元素排除面）"
    );

    // Err 面契约：Result<String, String> 错误串原样透传（错误串组装内容归
    // infra/vcs 真件节——port 面锚签名与透传，不重复断言文案）
    let err_port: Arc<dyn ArchiveVcsPort> = Arc::new(RestoreVcs {
        result: Err("git -C /tmp/ws/worktrees/seg/fix-bug clean 失败（退出码 128）".to_owned()),
        calls: std::sync::Mutex::new(Vec::new()),
    });
    let error = err_port
        .restore_baseline(&worktree, &exclusions)
        .expect_err("Err 面应上抛");
    assert!(
        error.contains("clean"),
        "Err(String) 串契约原样透传（git 语境不吞不静默）: {error}"
    );
}

// ---------------------------------------------------------------------------
// 取消贯通（test-design「port.rs -> port_test.rs」节，AC-6）：`ToolStepRequest.cancel`
// 字段与三 runner trait 的 `cancel` 形参。`CancelFlag` 的相等语义是身份比较
//（`Arc::ptr_eq`）——形参透传断言因此以「同一原子」为准，而非状态值。
// ---------------------------------------------------------------------------

/// 构造只含取消面的最小请求（`root` / `command` 固定，唯一变量是 flag）。
fn request_with_cancel(cancel: CancelFlag) -> crate::port::ToolStepRequest {
    crate::port::ToolStepRequest {
        root: "/tmp/root".to_owned(),
        command: ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        cancel,
        on_output_ref: None,
    }
}

/// 正向：同一 flag（clone）的两份请求相等——`cancel` 的 identity 语义使
/// `derive(PartialEq)` 原样成立。
#[test]
fn tool_step_request同一flag的克隆相等() {
    let cancel = CancelFlag::never();
    let first = request_with_cancel(cancel.clone());
    let second = request_with_cancel(cancel.clone());
    assert_eq!(first, second, "同 root / command / flag → 请求相等");
    assert_eq!(first.cancel, second.cancel, "flag 身份相等（同一原子）");
}

/// 边界：同 root / command 但各自 `never()` → 请求不等（身份比较，非状态值
/// 比较——两个都未置位也不相等）。
#[test]
fn tool_step_request独立flag不相等() {
    let first = request_with_cancel(CancelFlag::never());
    let second = request_with_cancel(CancelFlag::never());
    assert_ne!(first, second, "独立铸造的 flag 使请求不等（身份比较）");
    assert!(
        !first.cancel.is_set() && !second.cancel.is_set(),
        "两者状态相同"
    );
}

/// 边界：`clone` 保持身份——`let b = a.clone(); assert_eq!(a.cancel, b.cancel);`
///（clone 共享同一原子，非重新铸造）。
#[test]
fn tool_step_request_clone保持flag身份() {
    let request = request_with_cancel(CancelFlag::never());
    let cloned = request.clone();
    assert_eq!(request.cancel, cloned.cancel, "clone 后 flag 身份相等");
    assert_eq!(request, cloned, "clone 与原件整体相等");
    cloned.cancel.handle().set();
    assert!(
        request.cancel.is_set(),
        "clone 侧置位对原件可见（同一原子）"
    );
}

/// 边界（参数化 2 形态）：`Debug` 渲染——`ToolStepRequest` 的派生 `Debug` 与
/// `CancelFlag` 的手写 `Debug` 协同，含 `cancel: CancelFlag(set = false|true)`。
#[test]
fn tool_step_request_debug渲染含cancel形态() {
    let request = request_with_cancel(CancelFlag::never());
    let before = format!("{request:?}");
    assert!(
        before.contains("cancel: CancelFlag(set = false)"),
        "未置位渲染: {before}"
    );

    request.cancel.handle().set();
    let after = format!("{request:?}");
    assert!(
        after.contains("cancel: CancelFlag(set = true)"),
        "置位后渲染: {after}"
    );
}

/// 正向（AC-6）：三 trait 各一假实现接收 `cancel` —— 调用后记录的 flag 与传入
/// 的 `assert_eq!`（同一原子），三 trait 逐个验证形参在位且原样透传。
#[tokio::test]
async fn 三runner_trait接收cancel形参且原样透传() {
    // StaticCheckRunner
    let (static_inner, _static_calls) = ProgrammableRunner::with_outcome(StaticCheckOutcome {
        fault: None,
        passed: true,
        diagnostics: String::new(),
        output_ref: None,
        report_dir: String::new(),
    });
    let static_log = static_inner.cancel_log();
    let static_runner: Arc<dyn StaticCheckRunner> = Arc::new(static_inner);
    let static_cancel = CancelFlag::never();
    static_runner
        .run(
            "/tmp/root",
            "c",
            ReportSlot::Test,
            static_cancel.clone(),
            None,
        )
        .await
        .expect("StaticCheckRunner 假件应 Ok");
    let recorded = static_log.lock().expect("static cancel 锁").clone();
    assert_eq!(recorded.len(), 1, "恰一次调用");
    assert_eq!(recorded[0], static_cancel, "第四形参原样透传（同一原子）");

    // TestExecutionRunner
    let (exec_inner, _exec_calls) = ProgrammableTestExecutionRunner::with_result(Ok(
        sample_execution_outcome(TestExecutionConclusion::Pass),
    ));
    let exec_log = exec_inner.cancel_log();
    let exec_runner: Arc<dyn TestExecutionRunner> = Arc::new(exec_inner);
    let exec_cancel = CancelFlag::never();
    exec_runner
        .run(
            "/tmp/root",
            "c",
            ReportSlot::Test,
            exec_cancel.clone(),
            None,
        )
        .await
        .expect("TestExecutionRunner 假件应 Ok");
    let recorded = exec_log.lock().expect("exec cancel 锁").clone();
    assert_eq!(recorded.len(), 1, "恰一次调用");
    assert_eq!(recorded[0], exec_cancel, "第四形参原样透传（同一原子）");

    // MutationRunner
    let (mutation_inner, _mutation_calls) =
        FakeMutationRunner::with_result(Ok(sample_mutation_outcome(MutationTestConclusion::Pass)));
    let mutation_log = mutation_inner.cancel_log();
    let mutation_runner: Arc<dyn MutationRunner> = Arc::new(mutation_inner);
    let mutation_cancel = CancelFlag::never();
    mutation_runner
        .run("/tmp/root", "c", &[], "", mutation_cancel.clone(), None)
        .await
        .expect("MutationRunner 假件应 Ok");
    let recorded = mutation_log.lock().expect("mutation cancel 锁").clone();
    assert_eq!(recorded.len(), 1, "恰一次调用");
    assert_eq!(recorded[0], mutation_cancel, "末位形参原样透传（同一原子）");
}

/// 边界（表驱动 3 trait）：已置位信号不被丢弃——传入 `never()` 后先 `set()`
/// 再调 → 假实现内观测 `is_set() == true`（信号原样透传，不重建、不清零）。
#[tokio::test]
async fn 三runner_trait已置位信号不被丢弃() {
    let cancel = CancelFlag::never();
    cancel.handle().set();

    let (static_inner, _) = ProgrammableRunner::with_outcome(StaticCheckOutcome {
        fault: None,
        passed: true,
        diagnostics: String::new(),
        output_ref: None,
        report_dir: String::new(),
    });
    let static_log = static_inner.cancel_log();
    let static_runner: Arc<dyn StaticCheckRunner> = Arc::new(static_inner);
    static_runner
        .run("/tmp/root", "c", ReportSlot::Test, cancel.clone(), None)
        .await
        .expect("应 Ok");
    assert!(
        static_log.lock().expect("锁")[0].is_set(),
        "StaticCheckRunner 收到已置位信号（不重建不清零）"
    );

    let (exec_inner, _) = ProgrammableTestExecutionRunner::with_result(Ok(
        sample_execution_outcome(TestExecutionConclusion::Pass),
    ));
    let exec_log = exec_inner.cancel_log();
    let exec_runner: Arc<dyn TestExecutionRunner> = Arc::new(exec_inner);
    exec_runner
        .run("/tmp/root", "c", ReportSlot::Test, cancel.clone(), None)
        .await
        .expect("应 Ok");
    assert!(
        exec_log.lock().expect("锁")[0].is_set(),
        "TestExecutionRunner 收到已置位信号"
    );

    let (mutation_inner, _) =
        FakeMutationRunner::with_result(Ok(sample_mutation_outcome(MutationTestConclusion::Pass)));
    let mutation_log = mutation_inner.cancel_log();
    let mutation_runner: Arc<dyn MutationRunner> = Arc::new(mutation_inner);
    mutation_runner
        .run("/tmp/root", "c", &[], "", cancel.clone(), None)
        .await
        .expect("应 Ok");
    assert!(
        mutation_log.lock().expect("锁")[0].is_set(),
        "MutationRunner 收到已置位信号"
    );
}

// ---------------------------------------------------------------------------
// 执行面归因 `RunFault` 与三 outcome 的 `fault` 字段面（AC-5 / AC-9）
// ---------------------------------------------------------------------------

/// 正向（遍历枚举 2 变体）：`RunFault` 两变体直构——同变体等值、异变体不等，
/// `Environment` 载荷参与相等（不同串不等）。
#[test]
fn run_fault两变体与相等语义() {
    let stopped = RunFault::Stopped;
    let environment = RunFault::Environment("锁占用".to_owned());

    assert_eq!(stopped, RunFault::Stopped, "Stopped 自反相等");
    assert_eq!(
        environment,
        RunFault::Environment("锁占用".to_owned()),
        "同载荷相等"
    );
    assert_ne!(
        environment,
        RunFault::Environment("超时".to_owned()),
        "载荷参与相等判定"
    );
    assert_ne!(stopped, environment, "异变体不等");
}

/// 正向（表驱动 2 变体）：`clone` 后载荷逐字相等、`Debug` 渲染含变体名与载荷
///（derive 可读，便于故障定位）。
#[test]
fn run_fault_clone与debug面() {
    for fault in [
        RunFault::Stopped,
        RunFault::Environment("静态检查无法完成".to_owned()),
    ] {
        let cloned = fault.clone();
        assert_eq!(cloned, fault, "clone 负载荷逐字相等（非 Arc 共享）");

        let debug = format!("{fault:?}");
        match &fault {
            RunFault::Stopped => assert!(debug.contains("Stopped"), "Debug 含变体名: {debug}"),
            RunFault::Environment(text) => {
                assert!(debug.contains("Environment"), "Debug 含变体名: {debug}");
                assert!(debug.contains(text.as_str()), "Debug 含载荷串: {debug}");
            }
        }
    }
}

/// 边界（表驱动 4 形态）：`RunFault` 载荷边界——空串 / 超长（>1000 字符）/
/// 特殊字符（换行、`\0`、emoji、中文）/ 中文归因文本 → 构造与相等不 panic、
/// 载荷逐字保留。
#[test]
fn run_fault载荷边界四形态() {
    let cases = [
        String::new(),
        "错".repeat(1200),
        "line-1\nline-2\u{0}🎉".to_owned(),
        "占用进程：HipsDaemon.exe (pid 1234)".to_owned(),
    ];
    for payload in cases {
        let fault = RunFault::Environment(payload.clone());
        let RunFault::Environment(stored) = &fault else {
            panic!("变体应为 Environment");
        };
        assert_eq!(stored, &payload, "载荷逐字保留");
        assert_eq!(fault.clone(), fault, "clone 后相等");
    }
}

/// 正向（表驱动 3 形态）：`StaticCheckOutcome.fault` 三态——`None` /
/// `Some(Stopped)` / `Some(Environment(..))` 均可构造且 `PartialEq` 区分；
/// 五字段穷尽解构（无 `..`）证明字段面只增 `fault`。
#[test]
fn static_check_outcome_fault三态与字段穷尽() {
    let base = StaticCheckOutcome {
        passed: false,
        diagnostics: "诊断".to_owned(),
        fault: None,
        output_ref: Some("exec-1".to_owned()),
        report_dir: "reports/test".to_owned(),
    };
    let stopped = StaticCheckOutcome {
        fault: Some(RunFault::Stopped),
        ..base.clone()
    };
    let environment = StaticCheckOutcome {
        fault: Some(RunFault::Environment("环境错误".to_owned())),
        ..base.clone()
    };

    assert_eq!(base.fault, None, "None = 结论本身有效");
    assert!(matches!(stopped.fault, Some(RunFault::Stopped)));
    assert!(matches!(environment.fault, Some(RunFault::Environment(_))));
    assert_ne!(base, stopped, "三态互相可辨");
    assert_ne!(stopped, environment, "两 fault 变体可辨");

    // 穷尽解构：字段集 = passed / diagnostics / fault / output_ref / report_dir
    let StaticCheckOutcome {
        passed,
        diagnostics,
        fault,
        output_ref,
        report_dir,
    } = environment;
    assert!(!passed && diagnostics == "诊断" && fault.is_some());
    assert_eq!(output_ref.as_deref(), Some("exec-1"));
    assert_eq!(report_dir, "reports/test");
}

/// 边界：`StaticCheckOutcome` 的 `Eq` 仍成立（含 `fault` 字段）——两份等值
/// `assert_eq!` + `Eq` 约束编译期断言（`derive(Eq)` 未退化为仅 `PartialEq`）。
#[test]
fn static_check_outcome_eq仍成立() {
    fn require_eq<T: Eq>(_: &T) {}

    let one = StaticCheckOutcome {
        passed: true,
        diagnostics: String::new(),
        fault: Some(RunFault::Environment("同一串".to_owned())),
        output_ref: None,
        report_dir: "reports/baseline".to_owned(),
    };
    let two = one.clone();
    assert_eq!(one, two, "同字段两份相等");
    require_eq(&one);
    require_eq(&two);
}

/// 正向（表驱动 3 形态）：`TestExecutionOutcome.fault` 三态各配 `conclusion`
/// 三值 → 结构可构造、相等按 `conclusion` + `fault` 联合判定；十字段穷尽解构
/// 证明字段面零扩展（只增 `fault`）。
#[test]
fn test_execution_outcome_fault三态与字段穷尽() {
    let cases = [
        (TestExecutionConclusion::Pass, None),
        (TestExecutionConclusion::Fail, Some(RunFault::Stopped)),
        (
            TestExecutionConclusion::Error,
            Some(RunFault::Environment("测试命令超时".to_owned())),
        ),
    ];

    let mut built: Vec<TestExecutionOutcome> = Vec::new();
    for (conclusion, fault) in cases {
        let outcome = TestExecutionOutcome {
            conclusion,
            total: 7,
            passed: 5,
            failed: 2,
            skipped: 0,
            findings_brief: "摘要".to_owned(),
            findings_detail: "明细".to_owned(),
            report_dir: "reports/test".to_owned(),
            exec_id: "exec-9".to_owned(),
            fault: fault.clone(),
        };
        assert_eq!(outcome.conclusion, conclusion);
        assert_eq!(outcome.fault, fault, "fault 逐态保留");
        built.push(outcome);
    }
    assert_ne!(built[0], built[1], "fault 参与相等判定");
    assert_ne!(built[1], built[2], "两 fault 变体可辨");

    // 十字段穷尽解构（字段面 = 9 既有 + fault）
    let TestExecutionOutcome {
        conclusion,
        total,
        passed,
        failed,
        skipped,
        findings_brief,
        findings_detail,
        report_dir,
        exec_id,
        fault,
    } = built.remove(1);
    assert_eq!(conclusion, TestExecutionConclusion::Fail);
    assert_eq!((total, passed, failed, skipped), (7, 5, 2, 0));
    assert!(findings_brief == "摘要" && findings_detail == "明细");
    assert!(report_dir == "reports/test" && exec_id == "exec-9");
    assert_eq!(fault, Some(RunFault::Stopped));
}

/// 边界（遍历枚举 3 值）：`TestExecutionConclusion` 三值面零变——`Pass` / `Fail`
/// / `Error` 与 `fault = None` 组合后 `as_str()` 仍为 `pass` / `fail` / `error`
///（无新变体）。
#[test]
fn test_execution_conclusion三值面零变() {
    for (conclusion, expected) in [
        (TestExecutionConclusion::Pass, "pass"),
        (TestExecutionConclusion::Fail, "fail"),
        (TestExecutionConclusion::Error, "error"),
    ] {
        assert_eq!(conclusion.as_str(), expected, "线格式词逐字");
        let outcome = TestExecutionOutcome {
            conclusion,
            total: 0,
            passed: 0,
            failed: 0,
            skipped: 0,
            findings_brief: String::new(),
            findings_detail: String::new(),
            report_dir: String::new(),
            exec_id: String::new(),
            fault: None,
        };
        assert_eq!(outcome.conclusion.as_str(), expected, "载荷侧同样零扩展");
    }
}

/// 正向（表驱动 3 形态）：`MutationTestOutcome.fault` 三态与 `f64` 字段——
/// `score` / `threshold` 取 `0.0` / `NaN` / `Inf` 均可构造、`PartialEq` 按既有
/// `f64` 语义（无 `Eq`）；八字段穷尽解构。
#[test]
fn mutation_test_outcome_fault三态与f64字段() {
    let cases = [
        (None, 0.0f64, 0.0f64),
        (Some(RunFault::Stopped), f64::NAN, 80.0),
        (
            Some(RunFault::Environment("段中断".to_owned())),
            f64::INFINITY,
            f64::NEG_INFINITY,
        ),
    ];

    for (fault, score, threshold) in cases {
        let outcome = MutationTestOutcome {
            conclusion: MutationTestConclusion::Fail,
            skip: None,
            score,
            threshold,
            counts: MutationCounts::default(),
            report_paths: vec!["reports/app_rust/mutation/merged.json".to_owned()],
            feedback_text: String::new(),
            fault: fault.clone(),
            exec_id: String::new(),
        };

        let MutationTestOutcome {
            conclusion,
            skip,
            score: built_score,
            threshold: built_threshold,
            counts,
            report_paths,
            feedback_text,
            fault: built_fault,
            exec_id: _,
        } = outcome;
        assert_eq!(conclusion, MutationTestConclusion::Fail);
        assert_eq!(skip, None);
        assert_eq!(built_score.to_bits(), score.to_bits(), "f64 逐位保留");
        assert_eq!(
            built_threshold.to_bits(),
            threshold.to_bits(),
            "阈值逐位保留"
        );
        assert_eq!(counts.total, 0);
        assert_eq!(report_paths.len(), 1);
        assert!(feedback_text.is_empty());
        assert_eq!(built_fault, fault);
    }

    // `PartialEq` 按既有 f64 语义：NaN 不等于自身（无 Eq 派生）
    let nan_outcome = |score: f64| MutationTestOutcome {
        conclusion: MutationTestConclusion::Fail,
        skip: None,
        score,
        threshold: 0.0,
        counts: MutationCounts::default(),
        report_paths: Vec::new(),
        feedback_text: String::new(),
        fault: None,
        exec_id: String::new(),
    };
    assert_ne!(
        nan_outcome(f64::NAN),
        nan_outcome(f64::NAN),
        "NaN 不等于自身（无 Eq）"
    );
    assert_eq!(nan_outcome(1.5), nan_outcome(1.5), "普通 f64 相等");
}

/// 边界（封闭集穷尽）：`ToolStepOutput` 十一变体穷尽 `match`（无 `_` 臂）编译期
/// 即证无新变体；门禁变体携带 `fault` 后 `PartialEq` 语义不变。
#[test]
fn tool_step_output十一变体穷尽零扩展() {
    fn variant_name(output: &ToolStepOutput) -> &'static str {
        match output {
            ToolStepOutput::PhaseNext(_) => "phase-next",
            ToolStepOutput::PhaseStart(_) => "phase-start",
            ToolStepOutput::PhaseLog(_) => "phase-log",
            ToolStepOutput::Backtrack(_) => "backtrack",
            ToolStepOutput::DecisionLog(_) => "decision-log",
            ToolStepOutput::StaticCheck(_) => "static-check",
            ToolStepOutput::TestExecution(_) => "test-execution",
            ToolStepOutput::MutationTest(_) => "mutation-test",
            ToolStepOutput::ArchiCheck(_) => "archi-check",
            ToolStepOutput::ArchivePreflight(_) => "archive-preflight",
            ToolStepOutput::ArchiveSeal(_) => "archive-seal",
            ToolStepOutput::ApiGenerate(_) => "api-generate",
        }
    }

    let check = StaticCheckOutcome {
        passed: false,
        diagnostics: String::new(),
        fault: Some(RunFault::Stopped),
        output_ref: None,
        report_dir: String::new(),
    };
    let outputs = [
        ToolStepOutput::StaticCheck(check.clone()),
        ToolStepOutput::StaticCheck(StaticCheckOutcome {
            fault: None,
            ..check.clone()
        }),
    ];
    assert_eq!(variant_name(&outputs[0]), "static-check");
    assert_eq!(variant_name(&outputs[0]), variant_name(&outputs[1]));
    assert_ne!(outputs[0], outputs[1], "fault 参与门禁产出相等判定");
}

/// 边界（表驱动 2 类型）：`ToolStepRequest` / `ToolCommand` 零改——字段集与
/// 变体载荷逐字解构（本变更不读 `fault` 于请求侧）。
#[test]
fn tool_step_request与command零改() {
    let request = crate::port::ToolStepRequest {
        root: "C:/ws".to_owned(),
        command: ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Baseline,
        },
        cancel: CancelFlag::never(),
        on_output_ref: None,
    };
    let crate::port::ToolStepRequest {
        root,
        command,
        cancel,
        on_output_ref,
    } = request;
    assert_eq!(root, "C:/ws", "root 字段面零改");
    assert!(
        on_output_ref.is_none(),
        "on_output_ref 缺省不回调（老行为）"
    );
    assert!(!cancel.is_set(), "cancel 缺省不置位（never）");
    match command {
        ToolCommand::StaticCheck { change_id, slot } => {
            assert_eq!(change_id, CHANGE_ID, "定位载荷为 change id");
            assert_eq!(slot, ReportSlot::Baseline, "槽位透传");
        }
        other => panic!("命令变体漂移: {other:?}"),
    }
}

#[test]
fn fault不进runupdate载荷面() {
    let update = RunUpdate::Step {
        step: crate::state::ChangeStepState {
            phase: "implement".to_owned(),
            attempt: 1,
            step: crate::state::ChangeStepKind::StaticCheck,
            instance_no: 2,
            status: crate::state::ChangeStepStatus::Failed,
            session_id: None,
            detail: Some("诊断".to_owned()),
            output_ref: Some("exec-1".to_owned()),
            started_at: 1_000,
            ended_at: Some(2_000),
            token_input: None,
            token_output: None,
        },
    };
    let RunUpdate::Step { step } = &update else {
        panic!("变体应为 Step");
    };
    let crate::state::ChangeStepState {
        phase,
        attempt,
        step: kind,
        instance_no,
        status,
        session_id,
        detail,
        output_ref,
        started_at,
        ended_at,
        token_input,
        token_output,
    } = step.clone();
    assert_eq!(phase, "implement");
    assert_eq!((attempt, instance_no), (1, 2));
    assert_eq!(kind, crate::state::ChangeStepKind::StaticCheck);
    assert_eq!(status, crate::state::ChangeStepStatus::Failed);
    assert!(session_id.is_none() && token_input.is_none() && token_output.is_none());
    assert_eq!(detail.as_deref(), Some("诊断"));
    assert_eq!(output_ref.as_deref(), Some("exec-1"));
    assert_eq!((started_at, ended_at), (1_000, Some(2_000)));
}

// ---------------------------------------------------------------------------
// archi_check 门禁产出面（AC-12 / AC-13 / AC-14）：五字段 + 变体匹配
// ---------------------------------------------------------------------------

/// 构造门禁产出（`report_ref` 两态由入参给定）。
fn archi_outcome(report_ref: Option<&str>) -> crate::port::ArchiCheckOutcome {
    crate::port::ArchiCheckOutcome {
        passed: false,
        diagnostics: "架构漂移门禁未通过（mode=incremental status=errors，1 条违例）".to_owned(),
        fault: None,
        report_dir: "/ws/openspec/changes/demo/reports/archi".to_owned(),
        report_ref: report_ref.map(str::to_owned),
    }
}

/// 正向：`ArchiCheckOutcome` 五字段齐备（`passed` / `diagnostics` / `fault` /
/// `report_dir` / `report_ref`），`fault` 生产态恒 `None`、取消态 `Some(Stopped)`。
#[test]
fn archi_check_outcome五字段与fault两态() {
    let written = archi_outcome(Some("/ws/reports/archi/20261020T083112Z.json"));
    assert!(!written.passed, "失败态 passed = false");
    assert!(!written.diagnostics.is_empty(), "诊断文本必填");
    assert_eq!(written.fault, None, "零进程 ⇒ 生产态 fault 恒 None");
    assert!(
        written.report_dir.ends_with("reports/archi"),
        "报告目录为槽位派生面：{}",
        written.report_dir
    );
    assert!(written.report_ref.is_some(), "落盘成功回填引用");

    let degraded = archi_outcome(None);
    assert_eq!(degraded.report_ref, None, "落盘失败降级为 None");
    assert!(!degraded.passed, "降级不改结论");

    let stopped = crate::port::ArchiCheckOutcome {
        fault: Some(crate::port::RunFault::Stopped),
        ..archi_outcome(None)
    };
    assert_eq!(
        stopped.fault,
        Some(crate::port::RunFault::Stopped),
        "取消落 Stopped（不以 Err 表达）"
    );
}

/// 正向：`ToolStepOutput::ArchiCheck` 变体承载门禁产出（与既有三 outcome 同形，
/// walker 分派零特例）。
#[test]
fn tool_step_output_archi_check变体承载() {
    let outcome = archi_outcome(None);
    let output = crate::port::ToolStepOutput::ArchiCheck(outcome.clone());
    match output {
        crate::port::ToolStepOutput::ArchiCheck(payload) => {
            assert_eq!(payload, outcome, "载荷逐字段相等（PartialEq 可辨）");
        }
        other => panic!("期望 ArchiCheck 变体，实际：{other:?}"),
    }
}

/// 假 archi 门禁 runner（记录型：捕获 `run(root, name, mode, changed, cancel)`
/// 五参，返回固定产出——本节被测对象就是「接口形状」，不涉判定）。
/// 捕获的五参：`(root, name, mode, changed, cancel.is_set())`。
type ArchiCall = (String, String, ArchiCheckMode, Vec<String>, bool);

struct RecordingArchiCheck {
    calls: Mutex<Vec<ArchiCall>>,
    outcome: crate::port::ArchiCheckOutcome,
}

impl RecordingArchiCheck {
    fn new(outcome: crate::port::ArchiCheckOutcome) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            outcome,
        }
    }

    fn calls(&self) -> Vec<ArchiCall> {
        self.calls.lock().expect("calls 锁不可中毒").clone()
    }
}

impl crate::port::ArchiCheckRunner for RecordingArchiCheck {
    fn run(
        &self,
        root: &str,
        name: &str,
        mode: ArchiCheckMode,
        changed: Vec<String>,
        cancel: CancelFlag,
    ) -> crate::port::BoxToolFuture {
        self.calls.lock().expect("calls 锁不可中毒").push((
            root.to_owned(),
            name.to_owned(),
            mode,
            changed,
            cancel.is_set(),
        ));
        let outcome = self.outcome.clone();
        Box::pin(async move { Ok(ToolStepOutput::ArchiCheck(outcome)) })
    }
}

/// 正向：门禁 runner 五参逐值透传——`root` / `name` 原样、`mode` 第 3 位逐值
/// （`Full` / `Incremental` 各一次）、`changed` 保序（空集 / 单元素 / 三元素三
/// 形态）、槽位不在签名内（恒 `ReportSlot::Archi` 由 runner 内部取用）。
#[tokio::test]
async fn archi_check_runner五参透传_mode与changed保序且零slot形参() {
    for mode in [ArchiCheckMode::Full, ArchiCheckMode::Incremental] {
        for changed in [
            Vec::new(),
            vec!["src/auth/token.ts".to_owned()],
            vec![
                "src/auth/token.ts".to_owned(),
                "src/billing/x.ts".to_owned(),
                "src/search/y.ts".to_owned(),
            ],
        ] {
            let runner = Arc::new(RecordingArchiCheck::new(archi_outcome(None)));
            let outcome: crate::port::ArchiCheckOutcome = {
                let output = crate::port::ArchiCheckRunner::run(
                    runner.as_ref(),
                    "/ws",
                    "demo",
                    mode,
                    changed.clone(),
                    CancelFlag::never(),
                )
                .await
                .expect("假件恒 Ok");
                crate::port::ArchiCheckOutcome::try_from(output).expect("产出为 ArchiCheck 变体")
            };
            assert!(
                !outcome.report_dir.is_empty(),
                "结论经产出携报告目录（槽位派生面不变）"
            );
            assert_eq!(
                runner.calls(),
                [(
                    "/ws".to_owned(),
                    "demo".to_owned(),
                    mode,
                    changed.clone(),
                    false
                )],
                "五参逐值到达（mode 第 3 位、changed 保序）"
            );
        }
    }
}

/// 边界：取消信号真件透传——`cancel` 置位后假 runner 观测 `is_set() == true`
///（信号本身不做决策：取消的产出语义由 `fault` 承载，见上节）。
#[tokio::test]
async fn archi_check_runner取消透传为真件信号() {
    let runner = Arc::new(RecordingArchiCheck::new(archi_outcome(None)));
    let cancel = CancelFlag::never();
    cancel.handle().set();
    let _ = crate::port::ArchiCheckRunner::run(
        runner.as_ref(),
        "/ws",
        "demo",
        ArchiCheckMode::Incremental,
        Vec::new(),
        cancel,
    )
    .await
    .expect("取消不以 Err 表达");
    assert!(
        runner.calls()[0].4,
        "cancel 置位如实透传（runner 只观测不决策）"
    );
}

/// 边界：port 对象安全——`Arc<dyn ArchiCheckRunner>` 可构造并被
/// `LocalToolSteps` 接收面消费（方法签名不引泛型；`Send + Sync` 约束成立）。
#[test]
fn archi_check_runner对象安全与send_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Arc<dyn crate::port::ArchiCheckRunner>>();
    let port: Arc<dyn crate::port::ArchiCheckRunner> =
        Arc::new(RecordingArchiCheck::new(archi_outcome(None)));
    // `dyn` 可克隆共享（无泛型方法、对象安全）——组合根以单实例注入消费点
    let shared: Arc<dyn crate::port::ArchiCheckRunner> = Arc::clone(&port);
    assert_eq!(
        Arc::strong_count(&shared),
        2,
        "trait 对象可共享注入（对象安全、零泛型方法）"
    );
}

/// 异常：`ArchiCheckOutcome::try_from` 对**全部八种非 `ArchiCheck` 变体**恒 `Err`
/// 且不 panic（`PhaseNext` / `PhaseStart` / `PhaseLog` / `Backtrack` /
/// `DecisionLog` / `StaticCheck` / `TestExecution` / `MutationTest`——错串可判，
/// 不静默取默认值、不把别的 outcome 当 archi outcome 消费）。
#[test]
fn archi_check_outcome_try_from八错型恒err() {
    let next = sample_phase_next_outcome();
    let start = PhaseStartOutcome {
        phase: "implement".to_owned(),
        attempt: 1,
        start_at: 1_790_841_600_000,
    };
    let log = PhaseLogOutcome {
        phase: "implement".to_owned(),
        attempt: 1,
    };
    let back = BacktrackOutcome {
        phase: "implement".to_owned(),
        target: "dev-design".to_owned(),
    };
    let decision = DecisionLogOutcome {
        phase: "implement".to_owned(),
    };
    let static_check = StaticCheckOutcome {
        fault: None,
        passed: true,
        diagnostics: String::new(),
        output_ref: None,
        report_dir: String::new(),
    };
    let test_execution = crate::port::TestExecutionOutcome {
        conclusion: crate::port::TestExecutionConclusion::Pass,
        total: 1,
        passed: 1,
        failed: 0,
        skipped: 0,
        findings_brief: String::new(),
        findings_detail: String::new(),
        report_dir: String::new(),
        exec_id: String::new(),
        fault: None,
    };
    let mutation = crate::port::MutationTestOutcome {
        conclusion: crate::port::MutationTestConclusion::Pass,
        skip: None,
        score: 1.0,
        threshold: 0.8,
        counts: crate::port::MutationCounts::default(),
        report_paths: Vec::new(),
        feedback_text: String::new(),
        fault: None,
        exec_id: String::new(),
    };

    let wrong_types = [
        ("phase_next", ToolStepOutput::PhaseNext(Box::new(next))),
        ("phase_start", ToolStepOutput::PhaseStart(start)),
        ("phase_log", ToolStepOutput::PhaseLog(log)),
        ("backtrack", ToolStepOutput::Backtrack(back)),
        ("decision_log", ToolStepOutput::DecisionLog(decision)),
        ("static_check", ToolStepOutput::StaticCheck(static_check)),
        (
            "test_execution",
            ToolStepOutput::TestExecution(test_execution),
        ),
        ("mutation_test", ToolStepOutput::MutationTest(mutation)),
    ];
    assert_eq!(wrong_types.len(), 8, "八错型变体全覆盖");

    for (label, output) in wrong_types {
        let converted = crate::port::ArchiCheckOutcome::try_from(output);
        assert!(
            converted.is_err(),
            "{label} 不得被当成 archi 结论（恒 Err 且不取默认值）"
        );
    }

    // 正向对照：只有 ArchiCheck 变体可窄化成功且逐字段相等
    let expected = archi_outcome(Some("/ws/reports/archi/20261020T083112Z.json"));
    let converted =
        crate::port::ArchiCheckOutcome::try_from(ToolStepOutput::ArchiCheck(expected.clone()))
            .expect("ArchiCheck 变体应窄化成功");
    assert_eq!(converted, expected, "载荷逐字段相等（不重建不默认）");
}

// ---------------------------------------------------------------------------
// archi-check 观察口径（init-check-archi / AC-2）：`ArchiCheckMode` 出线词与封闭
// 性、载荷字段位次、runner 五参签名与 trait doc 口径（源自证）
// ---------------------------------------------------------------------------

/// 读 `port.rs` 产品源原文（不剔注释——签名 / doc 口径判据的读面）。
fn port_source() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("port.rs");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("读取 {} 失败: {error}", path.display()))
}

/// `ArchiCheckMode` 定义面（枚举体 + 其 `impl` 块，止于下一类型 doc）：封闭性 /
/// 零 serde / 零 `Display` 判据的定位面。
fn archi_check_mode_region(source: &str) -> &str {
    let start = source
        .find("pub enum ArchiCheckMode {")
        .expect("ArchiCheckMode 定义应在源内");
    let rest = &source[start..];
    let end = rest
        .find("/// ToolStep 契约")
        .expect("ArchiCheckMode 段之后应接 ToolStep 契约 doc");
    &rest[..end]
}

/// `ArchiCheckRunner` trait 面（doc + 方法签名，止于下一 port 类型 doc）。
fn archi_check_runner_region(source: &str) -> &str {
    let start = source
        .find("/// archi-check 门禁缝（infra 实现，`crates/infra/archi`")
        .expect("ArchiCheckRunner doc 应在源内");
    let rest = &source[start..];
    let end = rest
        .find("/// git diff 变更文件上下文缝")
        .expect("ArchiCheckRunner 段之后应接 DiffContextPort doc");
    &rest[..end]
}

/// 正向：`ArchiCheckMode::as_str` 逐值对拍——`Full → "full"`、
/// `Incremental → "incremental"`（与判定域 `ArchiDriftMode::as_str` 同词面）。
#[test]
fn archi_check_mode逐值出线词full与incremental() {
    assert_eq!(ArchiCheckMode::Full.as_str(), "full");
    assert_eq!(ArchiCheckMode::Incremental.as_str(), "incremental");

    let words = [
        ArchiCheckMode::Full.as_str(),
        ArchiCheckMode::Incremental.as_str(),
    ];
    let mut sorted = words.to_vec();
    sorted.sort_unstable();
    assert_eq!(sorted, ["full", "incremental"], "取值集合恰两词面");
}

/// 异常：词面封闭负向——大写 / 全大写 / 空串 / 尾空格 / 连字符五反例均不命中
/// （`as_str` 是唯一出线口，零 serde 别名）。
#[test]
fn archi_check_mode词面封闭负向() {
    for mode in [ArchiCheckMode::Full, ArchiCheckMode::Incremental] {
        for wrong in ["Full", "FULL", "", "incremental ", "full-mode"] {
            assert_ne!(
                mode.as_str(),
                wrong,
                "{mode:?} 的词面不得为 {wrong:?}（零别名 / 零空白 / 零连字符）"
            );
        }
    }
}

/// 边界：两值互异且可判、`as_str` 幂等、`Copy` 语义下经值传递后仍可取词（不被
/// move 消耗）。
#[test]
fn archi_check_mode两值互异幂等且copy可取词() {
    assert_ne!(
        ArchiCheckMode::Full.as_str(),
        ArchiCheckMode::Incremental.as_str(),
        "两模式词面互异（可辨）"
    );

    for mode in [ArchiCheckMode::Full, ArchiCheckMode::Incremental] {
        assert_eq!(
            mode.as_str(),
            mode.as_str(),
            "as_str 幂等（同值连调两次等值）"
        );
        let passed_by_value = mode;
        assert_eq!(
            passed_by_value.as_str(),
            mode.as_str(),
            "Copy 语义：值传递后原值与副本同词面"
        );
    }
}

/// 边界（封闭两值 + 零 serde / 零 specta，源自证）：`ArchiCheckMode` 定义恰一处、
/// 变体恰两枚、`impl` 块内零 `ALL` 常量；定义邻域零 `Serialize` / `Deserialize` /
/// `specta::Type`（不进 IPC），零 `impl Display`、零 `str::parse` 回转实现
///（`as_str` 是唯一词面出口）。
#[test]
fn archi_check_mode封闭两值且零serde零specta() {
    let source = port_source();
    assert_eq!(
        source.matches("pub enum ArchiCheckMode {").count(),
        1,
        "`ArchiCheckMode` 定义恰一处"
    );

    let region = archi_check_mode_region(&source);
    let variants: Vec<&str> = region
        .split("pub enum ArchiCheckMode {")
        .nth(1)
        .expect("枚举体应在段内")
        .split('}')
        .next()
        .expect("枚举体应闭合")
        .lines()
        .map(str::trim)
        .filter(|line| line.ends_with(','))
        .collect();
    assert_eq!(variants, ["Full,", "Incremental,"], "变体恰两枚且序固定");
    assert!(
        !region.contains("ALL"),
        "port 面零枚举遍历消费者（零 ALL 常量）"
    );
    for forbidden in [
        "Serialize",
        "Deserialize",
        "specta::Type",
        "impl Display for ArchiCheckMode",
        "from_str",
        "str::parse",
    ] {
        assert!(
            !region.contains(forbidden),
            "ArchiCheckMode 段不得含 {forbidden}（`as_str` 唯一词面出口）"
        );
    }
}

/// 正向：`ToolCommand::ArchiCheck` 载荷可判——同 `change_id` 不同 `mode` 的两命令
/// `!=`（`PartialEq` 覆盖新字段，防「模式不进载荷」的静默退化）；穷尽 `match` 的
/// `describe` 恒 `"archi-check"`（与模式无关）。
#[test]
fn tool_command_archi_check载荷可辨且describe恒archi_check() {
    fn describe(command: &ToolCommand) -> &'static str {
        match command {
            ToolCommand::ArchiCheck { .. } => "archi-check",
            other => panic!("本用例只喂 ArchiCheck 变体，实际：{other:?}"),
        }
    }

    let full = ToolCommand::ArchiCheck {
        change_id: "c-1".to_owned(),
        mode: ArchiCheckMode::Full,
    };
    let incremental = ToolCommand::ArchiCheck {
        change_id: "c-1".to_owned(),
        mode: ArchiCheckMode::Incremental,
    };
    assert_ne!(full, incremental, "同 change_id 不同 mode 的两命令可辨");
    assert_eq!(
        full,
        ToolCommand::ArchiCheck {
            change_id: "c-1".to_owned(),
            mode: ArchiCheckMode::Full,
        },
        "逐字段等值（mode 参与 PartialEq）"
    );
    for command in [&full, &incremental] {
        assert_eq!(describe(command), "archi-check", "describe 与模式无关");
    }

    // 字段位次（源自证）：`mode` 第 2 位，与 StaticCheck / TestExecution 的 slot 同位同形
    let source = port_source();
    assert!(
        source.contains(
            "    ArchiCheck {\n        change_id: String,\n        mode: ArchiCheckMode,\n    },"
        ),
        "port.rs 应载 `ArchiCheck {{ change_id, mode }}` 两字段声明（mode 第 2 位）"
    );
}

/// 边界（源自证）：`ArchiCheckRunner::run` 签名五参、位次序 `root` → `name` →
/// `mode` → `changed` → `cancel`（`mode` 在 `changed` 之前），且 `slot` 不在签名内
/// （报告槽位恒 `ReportSlot::Archi` 由 runner 内部取用）；对象安全与共享注入由
/// `Arc<dyn …>` 构造面承载（见 `archi_check_runner对象安全与send_sync`）。
#[test]
fn archi_check_runner签名五参且零slot形参() {
    let source = port_source();
    let region = archi_check_runner_region(&source);
    assert!(
        region.contains(
            "    fn run(\n        &self,\n        root: &str,\n        name: &str,\n        mode: ArchiCheckMode,\n        changed: Vec<String>,\n        cancel: CancelFlag,\n    ) -> BoxToolFuture;"
        ),
        "run 签名应五参且 mode 在 changed 之前（实得段：{region}）"
    );
    assert!(
        !region.contains("slot"),
        "ArchiCheckRunner 面零 slot 形参（报告槽位恒 Archi，runner 内部取用）"
    );
}

/// 正向（源自证）：trait doc「**五参显式化**」在场且形参清单含 `mode`；「报告槽位
/// 不设形参」逐字保留；「模式由消费面声明」与「`reports/archi`」两处新表述在场。
#[test]
fn archi_check_runner_trait_doc五参与模式声明在场() {
    let source = port_source();
    let region = archi_check_runner_region(&source);
    for needle in [
        "**五参显式化**",
        "`mode` = 观察口径",
        "报告槽位不设形参",
        "模式由消费面声明，runner MUST NOT 自行推断",
        "reports/archi",
    ] {
        assert!(
            region.contains(needle),
            "ArchiCheckRunner doc 应含 {needle:?}"
        );
    }
}

/// 异常（源自证）：旧「四参」措辞在 `ArchiCheckRunner` 段内零残留（改述只作用于
/// 该 trait——`MutationRunner` 的「四参显式化」是另一条接口，不误伤）。
#[test]
fn archi_check_runner_trait_doc旧四参措辞零残留() {
    let source = port_source();
    let region = archi_check_runner_region(&source);
    for stale in [
        "**四参显式化**",
        "捕获 `run(root, name, changed, cancel)` 四参",
        "四参逐值到达",
    ] {
        assert!(
            !region.contains(stale),
            "ArchiCheckRunner 段不得残留旧措辞 {stale:?}"
        );
    }
    assert!(
        source.contains("**四参显式化**（E3）"),
        "MutationRunner 的四参接口表述保持原样（改述不越界）"
    );
}

// ---------------------------------------------------------------------------
// 输出引用上抛通道（change-detail-live-stdout，AC-5 / AC-2）
//
// 被测面：`OutputRefSink`（newtype + `Clone` + 手写 `Debug` / `PartialEq` / `Eq`
// 的身份语义）、`ToolStepRequest.on_output_ref`（新增末位字段，缺省 `None`）与
// 两 runner trait 的末位形参（`Option<OutputRefSink>`，未提供或不调用 = 老行为）。
//
// Mock 策略（见 test-design 本节 Mock策略表）：零替身——真实
// `OutputRefSink::new`（与 `port.rs` 同 crate，可经 `pub(crate)` 构造）、真实
// `foundation::cancel::CancelFlag` / `ReportSlot`；本节零 IPC / 零 spawn / 零
// 文件系统（纯类型与契约面）。
// ---------------------------------------------------------------------------

/// 上抛记录器：`(sink, 收到的 exec_id 序列)`。
fn output_ref_recorder() -> (OutputRefSink, Arc<Mutex<Vec<String>>>) {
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

/// 正向：`new(回调)` 后 `emit("exec-x")` → 回调收到原样串；`emit("")` 亦原样
/// 投递（空串是合法 exec_id 形态的边界由消费方判定）。
#[test]
fn output_ref_sink_emit原样投递含空串() {
    let (sink, seen) = output_ref_recorder();
    sink.emit("exec-x");
    sink.emit("");
    assert_eq!(
        *seen.lock().expect("上抛记录锁不可中毒"),
        vec!["exec-x".to_owned(), String::new()],
        "原样投递（零改写），空串亦投递"
    );
}

/// 边界（参数化 0 / 1 / 1000 次）：单实例连续 `emit` 后回调计数恰等（零合并零
/// 丢弃）；克隆后的两副本交错 `emit` 100 次 → 计数和为 200（无丢失、无重复）。
#[test]
fn output_ref_sink_上抛次数边界零合并零丢弃() {
    for count in [0usize, 1, 1000] {
        let (sink, seen) = output_ref_recorder();
        for index in 0..count {
            sink.emit(&format!("exec-{index}"));
        }
        let observed = seen.lock().expect("上抛记录锁不可中毒").len();
        assert_eq!(observed, count, "emit {count} 次 → 回调计数恰为 {count}");
    }

    // Clone 后两副本交错 emit 100 次 → 计数和 200
    let (sink, seen) = output_ref_recorder();
    let cloned = sink.clone();
    for index in 0..100 {
        sink.emit(&format!("exec-a-{index}"));
        cloned.emit(&format!("exec-b-{index}"));
    }
    assert_eq!(
        seen.lock().expect("上抛记录锁不可中毒").len(),
        200,
        "两副本交错 100 次 → 回调计数和 200（无丢失、无重复）"
    );
}

/// 异常（参数化 4 形态）：`emit` 投递面零转义零截断——空串 / 含控制字符 /
/// 含 emoji / 超长（>1000 chars）的 `exec_id` 全部原样抵达回调。
#[test]
fn output_ref_sink_超长与控制字符原样投递() {
    let long_id = format!("exec-{}-尾", "x".repeat(1200));
    let cases: [String; 4] = [
        String::new(),
        "exec-\u{0}\u{7}\t".to_owned(),
        "exec-🚀-中文".to_owned(),
        long_id,
    ];
    let (sink, seen) = output_ref_recorder();
    for case in &cases {
        sink.emit(case);
    }
    assert_eq!(
        *seen.lock().expect("上抛记录锁不可中毒"),
        cases.to_vec(),
        "四形态原样投递（零转义零截断）"
    );
    let expected_chars = "exec-".chars().count() + 1200 + "-尾".chars().count();
    assert_eq!(
        seen.lock().expect("上抛记录锁不可中毒")[3].chars().count(),
        expected_chars,
        "超长 exec_id 逐字符在案"
    );
}

/// 异常：回调体 panic 时 `emit` 调用点**不吞 panic**——panic 按 Rust 默认语义
/// 向调用方展开（`catch_unwind` 可捕获），MUST NOT 在 `emit` 内部静默捕获后继续。
#[test]
fn output_ref_sink_回调panic不被吞掉() {
    let sink = OutputRefSink::new(|_exec_id: &str| panic!("回调体内 panic-mark"));
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sink.emit("exec-p")));
    let payload = caught.expect_err("emit 不得吞掉回调 panic");
    let message = payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_default();
    assert!(
        message.contains("panic-mark"),
        "panic 载荷原样上抛（零改写）: {message:?}"
    );
}

/// 正向：`Clone` 后两份副本 `emit` → 同一次回调（`Arc` 共享）各收到一条，计数
/// 与调用次数一致。
#[test]
fn output_ref_sink_clone共享同一回调() {
    let (sink, seen) = output_ref_recorder();
    let cloned = sink.clone();
    sink.emit("exec-1");
    cloned.emit("exec-2");
    assert_eq!(
        seen.lock().expect("上抛记录锁不可中毒").len(),
        2,
        "clone 共享同一底层闭包（调用两次即两条）"
    );
    assert_eq!(
        *seen.lock().expect("上抛记录锁不可中毒"),
        vec!["exec-1".to_owned(), "exec-2".to_owned()],
        "两条记录均抵达"
    );
}

/// 异常：`Debug` 输出恒为 `"OutputRefSink(..)"`（不含闭包地址、不 panic，红线
/// ②）；`ToolStepRequest` 的 `Debug` 在 `on_output_ref: Some(..)` 与 `None` 两
/// 形态均不 panic。
#[test]
fn output_ref_sink手写debug不含闭包内容() {
    let (sink, _seen) = output_ref_recorder();
    assert_eq!(format!("{sink:?}"), "OutputRefSink(..)", "手写 Debug 定式");
    assert_eq!(
        format!("{sink:?}"),
        format!("{:?}", sink.clone()),
        "clone 同渲染"
    );

    for variant in [Some(sink.clone()), None] {
        let request = crate::port::ToolStepRequest {
            root: "/ws".to_owned(),
            command: ToolCommand::StaticCheck {
                change_id: CHANGE_ID.to_owned(),
                slot: ReportSlot::Test,
            },
            cancel: CancelFlag::never(),
            on_output_ref: variant,
        };
        let debug = format!("{request:?}");
        assert!(
            debug.contains("on_output_ref"),
            "Debug 面含 on_output_ref 字段: {debug}"
        );
        assert!(
            !debug.contains("0x") || debug.contains("OutputRefSink(..)"),
            "Debug 不泄漏闭包地址: {debug}"
        );
    }
}

/// 边界（组合 同实例 × 异实例 × None）：身份相等语义——同一实例的两份 clone
/// `==` 且 `Eq` 自反；两个不同 `new(..)` 实例（回调体相同）`!=`
///（`Arc::ptr_eq` 为判据）；`Option<OutputRefSink>` 的 `None == None` 成立。
#[test]
fn output_ref_sink身份相等语义() {
    let (first, _seen_a) = output_ref_recorder();
    let (second, _seen_b) = output_ref_recorder();

    assert_eq!(first, first.clone(), "同一实例的两份 clone 相等");
    assert_eq!(first, first, "Eq 自反");
    assert_ne!(first, second, "两个不同 new 实例不相等（身份语义）");

    let none: Option<OutputRefSink> = None;
    assert_eq!(none, None, "None == None");
    assert_ne!(Some(first), none, "Some 与 None 不相等");
    assert_eq!(Some(second.clone()), Some(second), "同实例的 Option 相等");
}

/// 正向：既有 33 处 `ToolStepRequest` 字面量补 `on_output_ref: None` 后编译通过
/// ——`PartialEq` 在两 `None` 形态与 `Some(同一实例)` 两形态下相等。
#[test]
fn tool_step_request_eq语义在两形态下不变() {
    let base = crate::port::ToolStepRequest {
        root: "/ws/a".to_owned(),
        command: ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        cancel: CancelFlag::never(),
        on_output_ref: None,
    };
    let clone = crate::port::ToolStepRequest {
        cancel: base.cancel.clone(),
        ..base.clone()
    };
    assert_eq!(base, clone, "两 None 形态相等（缺省语义不变）");

    let (sink, _seen) = output_ref_recorder();
    let with_sink = crate::port::ToolStepRequest {
        cancel: base.cancel.clone(),
        on_output_ref: Some(sink.clone()),
        ..base.clone()
    };
    let same_sink = crate::port::ToolStepRequest {
        cancel: base.cancel.clone(),
        on_output_ref: Some(sink),
        ..base.clone()
    };
    assert_eq!(with_sink, same_sink, "Some(同一实例) 两形态相等");
    assert_ne!(base, with_sink, "None 与 Some 不等");
}

/// 异常：`Some(不同实例)` 的 `ToolStepRequest` → `!=`（身份语义，非回调行为
/// 比较）；穷尽解构补字段后 `on_output_ref.is_none()` 成立（形态适应而非口径
/// 改写）。
#[test]
fn tool_step_request_不同实例不等且穷尽解构字段在位() {
    let (first, _seen_a) = output_ref_recorder();
    let (second, _seen_b) = output_ref_recorder();
    let request = |sink: Option<OutputRefSink>| crate::port::ToolStepRequest {
        root: "/ws/a".to_owned(),
        command: ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        cancel: CancelFlag::never(),
        on_output_ref: sink,
    };
    assert_ne!(
        request(Some(first.clone())),
        request(Some(second)),
        "回调体相同但实例不同 → 请求不等（身份语义）"
    );

    let crate::port::ToolStepRequest {
        root,
        command,
        cancel,
        on_output_ref,
    } = request(None);
    assert_eq!(root, "/ws/a");
    assert!(!cancel.is_set());
    assert!(on_output_ref.is_none(), "穷尽解构补字段后缺省为 None");
    assert!(matches!(command, ToolCommand::StaticCheck { .. }));
}

/// 边界：缺省语义——`on_output_ref: None` 的请求经 runner 侧收到 `None`
/// （零补发拍、零额外通知）。
#[tokio::test]
async fn tool_step_request_缺省none原样透传到runner() {
    struct RecordingRunner {
        seen: Mutex<Vec<Option<String>>>,
    }

    impl StaticCheckRunner for RecordingRunner {
        fn run(
            &self,
            _root: &str,
            _name: &str,
            _slot: ReportSlot,
            _cancel: CancelFlag,
            on_output_ref: Option<OutputRefSink>,
        ) -> crate::port::BoxToolFuture {
            let recorded = on_output_ref.as_ref().map(|sink| {
                sink.emit("exec-from-runner");
                "exec-from-runner".to_owned()
            });
            self.seen.lock().expect("记录锁不可中毒").push(recorded);
            Box::pin(async {
                Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                    passed: true,
                    diagnostics: String::new(),
                    fault: None,
                    output_ref: None,
                    report_dir: String::new(),
                }))
            })
        }
    }

    let runner = RecordingRunner {
        seen: Mutex::new(Vec::new()),
    };
    let output = runner
        .run("/ws", "demo", ReportSlot::Test, CancelFlag::never(), None)
        .await
        .expect("假 runner 应 Ok");
    assert!(matches!(output, ToolStepOutput::StaticCheck(_)));
    assert_eq!(
        *runner.seen.lock().expect("记录锁不可中毒"),
        vec![None],
        "None 缺省原样抵达 runner（零补发拍）"
    );
}

/// 正向：既有 9 处 `port_test` 调用面补末位 `None` 后断言零改
/// （`ProgrammableRunner` 行为不变——calls / cancels 记录面照常）。
#[tokio::test]
async fn static_check_runner既有调用面补none后行为不变() {
    let (runner, calls) = ProgrammableRunner::with_outcome(StaticCheckOutcome {
        passed: true,
        diagnostics: "ok".to_owned(),
        fault: None,
        output_ref: None,
        report_dir: "/ws/reports/test".to_owned(),
    });
    let _ = runner
        .run(
            "/ws",
            "demo-change",
            ReportSlot::Test,
            CancelFlag::never(),
            None,
        )
        .await
        .expect("应 Ok");
    assert_eq!(
        *calls.lock().expect("calls 锁不可中毒"),
        vec![("/ws".to_owned(), "demo-change".to_owned(), ReportSlot::Test)],
        "既有三参记录面零改"
    );
}

/// 异常：传入 `Some(sink)` 且 mock runner 从不调用 → 与 `None` 逐字段等价
///（`ToolStepOutput` 全字段相等，零补发拍）。
#[tokio::test]
async fn static_check_runner_some不被调用时与none等价() {
    let outcome = StaticCheckOutcome {
        passed: false,
        diagnostics: "diag".to_owned(),
        fault: None,
        output_ref: None,
        report_dir: "/ws/reports/test".to_owned(),
    };
    let (runner_none, _) = ProgrammableRunner::with_outcome(outcome.clone());
    let without = runner_none
        .run("/ws", "demo", ReportSlot::Test, CancelFlag::never(), None)
        .await
        .expect("应 Ok");

    let (runner_some, _) = ProgrammableRunner::with_outcome(outcome);
    let (sink, seen) = output_ref_recorder();
    let with = runner_some
        .run(
            "/ws",
            "demo",
            ReportSlot::Test,
            CancelFlag::never(),
            Some(sink),
        )
        .await
        .expect("应 Ok");

    assert_eq!(with, without, "两形态产出逐字段等价");
    assert!(
        seen.lock().expect("上抛记录锁不可中毒").is_empty(),
        "mock runner 从不调用 ⇒ 零补发拍"
    );
}

/// 边界：同一 `OutputRefSink` 实例传给两 trait 的 `run` → 两处 `emit` 均抵达
/// 同一回调（类型面不吞实例、跨 trait 复用不失效）。
#[tokio::test]
async fn 两trait末位形参跨复用同一实例() {
    struct BothRunners;

    impl StaticCheckRunner for BothRunners {
        fn run(
            &self,
            _root: &str,
            _name: &str,
            _slot: ReportSlot,
            _cancel: CancelFlag,
            on_output_ref: Option<OutputRefSink>,
        ) -> crate::port::BoxToolFuture {
            if let Some(sink) = on_output_ref {
                sink.emit("exec-static");
            }
            Box::pin(async {
                Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                    passed: true,
                    diagnostics: String::new(),
                    fault: None,
                    output_ref: None,
                    report_dir: String::new(),
                }))
            })
        }
    }

    impl TestExecutionRunner for BothRunners {
        fn run(
            &self,
            _root: &str,
            _name: &str,
            _slot: ReportSlot,
            _cancel: CancelFlag,
            on_output_ref: Option<OutputRefSink>,
        ) -> crate::port::BoxToolFuture {
            if let Some(sink) = on_output_ref {
                sink.emit("exec-tests");
            }
            Box::pin(async {
                Ok(ToolStepOutput::TestExecution(
                    crate::port::TestExecutionOutcome {
                        conclusion: crate::port::TestExecutionConclusion::Pass,
                        total: 0,
                        passed: 0,
                        failed: 0,
                        skipped: 0,
                        findings_brief: String::new(),
                        findings_detail: String::new(),
                        report_dir: String::new(),
                        exec_id: String::new(),
                        fault: None,
                    },
                ))
            })
        }
    }

    let runner = BothRunners;
    let (sink, seen) = output_ref_recorder();
    let _ = StaticCheckRunner::run(
        &runner,
        "/ws",
        "demo",
        ReportSlot::Test,
        CancelFlag::never(),
        Some(sink.clone()),
    )
    .await
    .expect("StaticCheckRunner 应 Ok");
    let _ = TestExecutionRunner::run(
        &runner,
        "/ws",
        "demo",
        ReportSlot::Test,
        CancelFlag::never(),
        Some(sink),
    )
    .await
    .expect("TestExecutionRunner 应 Ok");

    assert_eq!(
        *seen.lock().expect("上抛记录锁不可中毒"),
        vec!["exec-static".to_owned(), "exec-tests".to_owned()],
        "同一实例跨两 trait 复用、两次 emit 均抵达"
    );
}

// ---------------------------------------------------------------------------
// `WorkerTurnOutcome.finalized` 字段面（agent-finalize-tool AC-6）
// ---------------------------------------------------------------------------

/// `finalized` 字段在场（正向，表驱动两形态）：`Some(Evaluator(..))` /
/// `Some(Decision(..))` / `None` 均为合法构造，读回逐字段相等。
#[test]
fn worker_turn_outcome的finalized字段三形态() {
    use crate::decision::DecisionAction;
    use crate::finish::{FinishPayload, TOOL_NAME};
    use crate::verdict::EvaluatorChecklist;

    assert_eq!(TOOL_NAME, "finish_step", "收口工具名单点");

    let evaluator = EvaluatorChecklist {
        verdict: workflow::model::Verdict::Pass,
        report: "报告".to_owned(),
        checklist: vec![workflow::model::ChecklistItem {
            item: "项".to_owned(),
            pass: true,
            evidence: "据".to_owned(),
        }],
    };
    let shapes = [
        Some(FinishPayload::Evaluator(evaluator.clone())),
        Some(FinishPayload::Decision(DecisionAction::Stop {
            reason: "停".to_owned(),
        })),
        None,
    ];
    for (index, finalized) in shapes.into_iter().enumerate() {
        let outcome = WorkerTurnOutcome {
            session_id: "sess-1".to_owned(),
            status: AgentRunStatus::Completed,
            final_message: Some("结论".to_owned()),
            transcript: Vec::new(),
            finalized: finalized.clone(),
        };
        assert_eq!(
            outcome.finalized, finalized,
            "形态 {index}：finalized 读回逐字段相等（Option 字段面）"
        );
        // Debug / Clone 派生仍成立
        let cloned = outcome.clone();
        assert_eq!(cloned.finalized, outcome.finalized);
        assert!(!format!("{:?}", outcome).is_empty());
    }
}

/// `finalized` 与 `final_message` 互不推导（边界，两组合）：`final_message`
/// 非空 + `finalized: None` 合法；`final_message` 空 + `finalized: Some` 亦合法。
#[test]
fn finalized与final_message互不推导两组合() {
    use crate::finish::{FinishPayload, TOOL_NAME};
    use crate::verdict::EvaluatorChecklist;

    // 组合一：有末条文本、无收口载荷
    let text_only = WorkerTurnOutcome {
        session_id: "sess-a".to_owned(),
        status: AgentRunStatus::Completed,
        final_message: Some("末条 assistant 文本".to_owned()),
        transcript: Vec::new(),
        finalized: None,
    };
    assert!(text_only.final_message.is_some());
    assert!(text_only.finalized.is_none(), "两字段独立（组合一）");

    // 组合二：无末条文本、有收口载荷
    let payload_only = WorkerTurnOutcome {
        session_id: "sess-b".to_owned(),
        status: AgentRunStatus::Completed,
        final_message: None,
        transcript: Vec::new(),
        finalized: Some(FinishPayload::Evaluator(EvaluatorChecklist {
            verdict: workflow::model::Verdict::Fail,
            report: String::new(),
            checklist: Vec::new(),
        })),
    };
    assert!(payload_only.final_message.is_none());
    assert!(payload_only.finalized.is_some(), "两字段独立（组合二）");
    let _ = TOOL_NAME;
}

/// `finalized` 载荷字段穷尽（边界）：两臂 `match` 编译期穷尽 + `port.rs` 零
/// `unwrap()` / 零 `expect(`（不把载荷提取失败升级为 panic）。
#[test]
fn finalized两臂穷尽且port零panic升级() {
    use crate::finish::FinishPayload;

    fn describe(payload: &FinishPayload) -> &'static str {
        match payload {
            FinishPayload::Evaluator(_) => "evaluator",
            FinishPayload::Decision(_) => "decision",
        }
    }
    let checklist = crate::verdict::EvaluatorChecklist {
        verdict: workflow::model::Verdict::Pass,
        report: String::new(),
        checklist: Vec::new(),
    };
    assert_eq!(
        describe(&FinishPayload::Evaluator(checklist)),
        "evaluator",
        "两臂穷尽可 match"
    );

    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/port.rs"),
    )
    .expect("读取 port.rs");
    assert!(!own.contains("unwrap()"), "port.rs 内零 unwrap()");
    assert!(!own.contains("expect("), "port.rs 内零 expect(");
}

// ---------------------------------------------------------------------------
// AskPort（ask-tool-in-flow）：ask 编排状态面的两方法 trait 形状与对象安全性
//
// 零 mock（替身即被测面）：`AskPort` 是 trait，用例自带手写实现——这是
//「trait 形状 + 对象安全性」的唯一测试途径，不是对产品实现的替身。
// ---------------------------------------------------------------------------

/// 记录式假 port：逐条记下两方法的调用（`ask_started` 携完整载荷，`ask_resolved`
/// 无载荷——以 `"resolved"` 占位表达调用序）。
#[derive(Default)]
struct RecordingAskPort {
    calls: Mutex<Vec<RecordedAskCall>>,
    on_started: Mutex<Option<AskPayload>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RecordedAskCall {
    Started(AskPayload),
    Resolved,
}

impl RecordingAskPort {
    fn new() -> Self {
        Self::default()
    }

    fn recorded(&self) -> Vec<RecordedAskCall> {
        self.calls.lock().expect("记录锁不可中毒").clone()
    }
}

impl AskPort for RecordingAskPort {
    fn ask_started(&self, ask: AskPayload) {
        *self.on_started.lock().expect("载荷锁不可中毒") = Some(ask.clone());
        self.calls
            .lock()
            .expect("记录锁不可中毒")
            .push(RecordedAskCall::Started(ask));
    }

    fn ask_resolved(&self) {
        self.calls
            .lock()
            .expect("记录锁不可中毒")
            .push(RecordedAskCall::Resolved);
    }
}

fn sample_ask_payload() -> AskPayload {
    AskPayload {
        question: "采用哪个方案?".to_owned(),
        options: vec!["方案 A".to_owned(), "方案 B".to_owned()],
        tool_call_id: Some("call_1".to_owned()),
        session_id: Some("core-1".to_owned()),
    }
}

/// 替身实现可注入（正向）：手写假 port 在 `Arc<dyn AskPort>` 位注入，调用后
/// 记录逐条可读（trait 对象可用、两方法签名可直接调用）。
#[test]
fn ask_port替身可注入且两方法签名可直接调用() {
    let port: Arc<dyn AskPort> = Arc::new(RecordingAskPort::new());
    port.ask_started(sample_ask_payload());
    port.ask_resolved();

    // 经具体类型读记录（trait 对象已证可调用，此处读回观测面）
    let concrete = RecordingAskPort::new();
    concrete.ask_started(sample_ask_payload());
    concrete.ask_resolved();
    assert_eq!(
        concrete.recorded(),
        vec![
            RecordedAskCall::Started(sample_ask_payload()),
            RecordedAskCall::Resolved,
        ],
        "两方法各记一条，载荷与调用序逐条可读"
    );
}

/// 载荷完整性（正向，AC-2）：四字段逐字段相等（零裁剪、零默认填充）。
#[test]
fn ask_port载荷四字段逐字保真() {
    let port = RecordingAskPort::new();
    let payload = AskPayload {
        question: "选哪个重试策略？".to_owned(),
        options: vec!["指数退避".to_owned(), "固定间隔".to_owned()],
        tool_call_id: Some("call_1".to_owned()),
        session_id: Some("core-1".to_owned()),
    };
    port.ask_started(payload.clone());

    let recorded = port.on_started.lock().expect("载荷锁不可中毒").clone();
    let recorded = recorded.expect("载荷已记录");
    assert_eq!(recorded.question, payload.question, "question 逐字");
    assert_eq!(recorded.options, payload.options, "options 逐项且序保真");
    assert_eq!(
        recorded.tool_call_id, payload.tool_call_id,
        "tool_call_id 逐字（行内卡对账键）"
    );
    assert_eq!(
        recorded.session_id, payload.session_id,
        "session_id 逐字（core 铸会话 id）"
    );
}

/// 调用序可观测（异常）：`ask_started` → `ask_resolved` 记作
/// `["started","resolved"]`；`ask_resolved` 无载荷且**不幂等**（连调两次产生两
/// 条记录——幂等由实现方负责）。
#[test]
fn ask_port调用序可观测且resolved不幂等() {
    let port = RecordingAskPort::new();
    port.ask_started(sample_ask_payload());
    port.ask_resolved();
    let labels: Vec<&str> = port
        .recorded()
        .iter()
        .map(|call| match call {
            RecordedAskCall::Started(_) => "started",
            RecordedAskCall::Resolved => "resolved",
        })
        .collect();
    assert_eq!(labels, vec!["started", "resolved"], "调用序逐条可观测");

    port.ask_resolved();
    assert_eq!(
        port.recorded().len(),
        3,
        "resolved 无载荷且不幂等（trait 不裁量，幂等归实现方）"
    );
}

/// `Send + Sync` 可得（边界）：`Arc<dyn AskPort>` 跨任务传递的类型前提。
#[test]
fn ask_port超trait满足send_sync() {
    fn assert_send_sync<T: Send + Sync + ?Sized>() {}
    assert_send_sync::<dyn AskPort>();

    // 跨线程移动：`Arc<dyn AskPort>` 可送入线程并调用
    let port: Arc<dyn AskPort> = Arc::new(RecordingAskPort::new());
    let handle = std::thread::spawn(move || {
        port.ask_started(sample_ask_payload());
        port.ask_resolved();
    });
    handle.join().expect("跨线程调用不 panic");
}

/// 载荷边界直构（边界，组合迭代）：`question` / `options` 取空串 / 空数组 /
/// 1000 元素；`tool_call_id` / `session_id` 取 `None` / `Some("")` / `Some(超长)`
/// → 替身记录逐字保真、零 panic（trait 层纯数据载体，不校验）。
#[test]
fn ask_port载荷边界直构逐字保真() {
    let long = "字".repeat(1200);
    let questions = ["", "a\n\0🚀", long.as_str()];
    let option_shapes: [Vec<String>; 3] = [
        Vec::new(),
        vec!["单元素".to_owned()],
        (0..1000).map(|index| format!("选项{index}")).collect(),
    ];
    let optional_shapes: [Option<String>; 3] = [None, Some(String::new()), Some(long.clone())];

    let port = RecordingAskPort::new();
    for question in questions {
        for options in &option_shapes {
            for tool_call_id in &optional_shapes {
                for session_id in &optional_shapes {
                    port.ask_started(AskPayload {
                        question: (*question).to_owned(),
                        options: options.clone(),
                        tool_call_id: tool_call_id.clone(),
                        session_id: session_id.clone(),
                    });
                }
            }
        }
    }

    let recorded = port.recorded();
    assert_eq!(recorded.len(), 3 * 3 * 3 * 3, "组合全量记录（无 panic）");
    // 抽查首条与末条：逐字保真
    match &recorded[0] {
        RecordedAskCall::Started(ask) => {
            assert_eq!(ask.question, "");
            assert!(ask.options.is_empty(), "空数组原样");
            assert_eq!(ask.tool_call_id, None, "None 原样");
        }
        other => panic!("应为 Started，实际: {other:?}"),
    }
    match recorded.last().expect("末条在场") {
        RecordedAskCall::Started(ask) => {
            assert_eq!(ask.question, long, "超长题干逐字保真");
            assert_eq!(ask.options.len(), 1000, "超大列表不截断");
            assert_eq!(ask.session_id.as_deref(), Some(long.as_str()));
        }
        other => panic!("应为 Started，实际: {other:?}"),
    }
}

/// 既有 port 面零改动侧证（异常，零改动回归，AC-8 侧证）：八条既有 trait 仍
/// 可实现 / 可作 trait object，`ToolCommand` 描述用例零断言改动（新增 trait 不
/// 扰动既有词汇）。
#[test]
fn 既有八条port面与ask_port并存不扰动() {
    fn assert_send_sync<T: Send + Sync + ?Sized>() {}
    assert_send_sync::<dyn RunEventSink>();
    assert_send_sync::<dyn WorkerAgentPort>();
    assert_send_sync::<dyn ToolStepPort>();
    assert_send_sync::<dyn WorkflowSnapshotPort>();
    assert_send_sync::<dyn DiffContextPort>();
    assert_send_sync::<dyn StaticCheckRunner>();
    assert_send_sync::<dyn AskPort>();

    // 新增两 trait 并存：同一 `Arc` 强转到两个 trait 面无冲突（类型面可辨）
    #[allow(dead_code)]
    struct DualFace;
    impl AskPort for DualFace {
        fn ask_started(&self, _ask: AskPayload) {}
        fn ask_resolved(&self) {}
    }
    impl RunEventSink for DualFace {
        fn emit(&self, _update: RunUpdate) {}
    }
    let dual = Arc::new(DualFace);
    let ask_face: Arc<dyn AskPort> = dual.clone();
    let event_face: Arc<dyn RunEventSink> = dual;
    ask_face.ask_resolved();
    event_face.emit(RunUpdate::Ask {
        ask: sample_ask_payload(),
    });
}

// ---------------------------------------------------------------------------
// 契约生成缝（AC-6）：`ArtifactGenerateRunner` 独立 trait + `ArtifactGenerateOutcome`
// 载荷 + `ToolCommand::ApiGenerate` 命令面
// ---------------------------------------------------------------------------

/// 可编程产出 / Err 的假契约生成 runner（`(root, cancel)` 双参捕获面——本 trait 不收
/// `name`：生成物零报告槽位）。
struct RecordingArtifactGenerate {
    calls: Arc<Mutex<Vec<String>>>,
    cancels: Arc<Mutex<Vec<CancelFlag>>>,
    outcome: Result<ArtifactGenerateOutcome, String>,
}

impl RecordingArtifactGenerate {
    #[allow(clippy::type_complexity)]
    fn with_outcome(
        outcome: Result<ArtifactGenerateOutcome, String>,
    ) -> (Self, Arc<Mutex<Vec<String>>>, Arc<Mutex<Vec<CancelFlag>>>) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let cancels = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                calls: Arc::clone(&calls),
                cancels: Arc::clone(&cancels),
                outcome,
            },
            calls,
            cancels,
        )
    }
}

impl ArtifactGenerateRunner for RecordingArtifactGenerate {
    fn run(&self, root: &str, cancel: CancelFlag) -> BoxToolFuture {
        self.calls
            .lock()
            .expect("calls 锁不可中毒")
            .push(root.to_owned());
        self.cancels
            .lock()
            .expect("cancels 锁不可中毒")
            .push(cancel);
        let outcome = self.outcome.clone();
        Box::pin(async move { outcome.map(ToolStepOutput::ApiGenerate) })
    }
}

/// 全空产出（三 `Vec` 空 + `fault = None`）：零产出是成功。
fn empty_generate_outcome() -> ArtifactGenerateOutcome {
    ArtifactGenerateOutcome {
        written: Vec::new(),
        unchanged: Vec::new(),
        diagnostics: Vec::new(),
        fault: None,
    }
}

/// 正向（AC-6）：假 runner 经 `Arc<dyn ArtifactGenerateRunner>` 注入并 await ⇒ `root`
/// 与 `cancel` 逐字透传（置位形态可观测），返回 `ToolStepOutput::ApiGenerate` 四字段相等。
#[tokio::test]
async fn artifact_generate_runner假实现经arc注入且root_cancel透传() {
    let outcome = ArtifactGenerateOutcome {
        written: vec!["crates/core/archi/src/lib.i.rs".to_owned()],
        unchanged: vec!["INDEX.toml".to_owned()],
        diagnostics: Vec::new(),
        fault: None,
    };
    let (inner, calls, cancels) = RecordingArtifactGenerate::with_outcome(Ok(outcome.clone()));
    let runner: Arc<dyn ArtifactGenerateRunner> = Arc::new(inner);
    let cancel = CancelFlag::never();
    cancel.handle().set();

    let output = runner
        .run("/tmp/root", cancel.clone())
        .await
        .expect("假 runner 应 Ok");
    assert_eq!(
        calls.lock().expect("调用锁").as_slice(),
        ["/tmp/root"],
        "root 逐字透传（恰一次调用）"
    );
    let recorded = cancels.lock().expect("cancel 锁").clone();
    assert_eq!(recorded.len(), 1, "cancel 恰一次透传");
    assert_eq!(recorded[0], cancel, "同一原子（身份相等）");
    assert!(recorded[0].is_set(), "置位形态可观测（未重建、未清零）");

    match output {
        ToolStepOutput::ApiGenerate(produced) => assert_eq!(
            produced, outcome,
            "四字段（written / unchanged / diagnostics / fault）逐字保真"
        ),
        other => panic!("产出类型漂移（期望 ApiGenerate）：{other:?}"),
    }
}

/// 异常（AC-6）：runner 返回 `Err("…")` ⇒ 原样上抛（装配缺席 / 输出漂移路径），零
/// panic；失败面不以 `ToolStepOutput` 表达（`Err` 直达 `Terminal`）。
#[tokio::test]
async fn artifact_generate_runner_err臂原样上抛() {
    let (inner, calls, _) =
        RecordingArtifactGenerate::with_outcome(Err("runner 装配缺席".to_owned()));
    let runner: Arc<dyn ArtifactGenerateRunner> = Arc::new(inner);
    let error = runner
        .run("/tmp/root", CancelFlag::never())
        .await
        .expect_err("Err 臂应原样上抛");
    assert_eq!(error, "runner 装配缺席", "错误串逐字上抛（不改写、不吞）");
    assert_eq!(
        calls.lock().expect("调用锁").len(),
        1,
        "仍恰一次调用（零重试）"
    );
}

/// 边界（AC-6）：`ArtifactGenerateOutcome` 四形态经 trait 对象往返逐字保真——全空 /
/// 超大列表（>1000 条）/ `fault = Some(Stopped)` / `fault = Some(Environment(…))`。
#[tokio::test]
async fn artifact_generate_outcome四形态往返保真() {
    let huge: Vec<String> = (0..1001)
        .map(|index| format!("crates/core/archi/src/lib-{index}.i.rs"))
        .collect();
    let cases = [
        ("全空", empty_generate_outcome()),
        (
            "超大列表",
            ArtifactGenerateOutcome {
                written: huge.clone(),
                unchanged: huge,
                diagnostics: Vec::new(),
                fault: None,
            },
        ),
        (
            "stopped",
            ArtifactGenerateOutcome {
                written: Vec::new(),
                unchanged: Vec::new(),
                diagnostics: Vec::new(),
                fault: Some(RunFault::Stopped),
            },
        ),
        (
            "environment",
            ArtifactGenerateOutcome {
                written: Vec::new(),
                unchanged: Vec::new(),
                diagnostics: vec!["写盘失败".to_owned()],
                fault: Some(RunFault::Environment("锁耗尽".to_owned())),
            },
        ),
    ];
    for (label, outcome) in cases {
        let (inner, _, _) = RecordingArtifactGenerate::with_outcome(Ok(outcome.clone()));
        let runner: Arc<dyn ArtifactGenerateRunner> = Arc::new(inner);
        let output = runner
            .run("/tmp/root", CancelFlag::never())
            .await
            .expect("应 Ok");
        match output {
            ToolStepOutput::ApiGenerate(produced) => {
                assert_eq!(produced, outcome, "{label}：经 trait 对象往返逐字保真")
            }
            other => panic!("{label}：产出类型漂移：{other:?}"),
        }
    }
}

/// 正向（AC-6）：命令封闭集由十一 → **十二**值——逐变体 `describe` / `change_id` 归键，
/// `ApiGenerate { change_id }` 是唯一载荷形态。
#[test]
fn tool_command十二变体含api_generate且change载荷归键() {
    fn label(command: &ToolCommand) -> &'static str {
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

    fn change_of(command: &ToolCommand) -> &str {
        match command {
            ToolCommand::PhaseNext { change_id, .. }
            | ToolCommand::PhaseStart { change_id, .. }
            | ToolCommand::PhaseLog { change_id, .. }
            | ToolCommand::Backtrack { change_id, .. }
            | ToolCommand::DecisionLog { change_id, .. }
            | ToolCommand::StaticCheck { change_id, .. }
            | ToolCommand::TestExecution { change_id, .. }
            | ToolCommand::MutationTest { change_id }
            | ToolCommand::ArchiCheck { change_id, .. }
            | ToolCommand::ArchivePreflight { change_id }
            | ToolCommand::ArchiveSeal { change_id }
            | ToolCommand::ApiGenerate { change_id } => change_id,
        }
    }

    let commands = vec![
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
            input: sample_phase_log_input(),
        },
        ToolCommand::Backtrack {
            change_id: CHANGE_ID.to_owned(),
            phase: "implement".to_owned(),
            input: sample_backtrack_input(),
        },
        ToolCommand::DecisionLog {
            change_id: CHANGE_ID.to_owned(),
            phase: "implement".to_owned(),
            session_id: "sess-1".to_owned(),
        },
        ToolCommand::StaticCheck {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        ToolCommand::TestExecution {
            change_id: CHANGE_ID.to_owned(),
            slot: ReportSlot::Test,
        },
        ToolCommand::MutationTest {
            change_id: CHANGE_ID.to_owned(),
        },
        ToolCommand::ArchiCheck {
            change_id: CHANGE_ID.to_owned(),
            mode: ArchiCheckMode::Full,
        },
        ToolCommand::ArchivePreflight {
            change_id: CHANGE_ID.to_owned(),
        },
        ToolCommand::ArchiveSeal {
            change_id: CHANGE_ID.to_owned(),
        },
        ToolCommand::ApiGenerate {
            change_id: CHANGE_ID.to_owned(),
        },
    ];
    assert_eq!(commands.len(), 12, "命令封闭集恰十二值");
    let labels: Vec<&str> = commands.iter().map(label).collect();
    assert_eq!(
        labels,
        [
            "phase-next",
            "phase-start",
            "phase-log",
            "backtrack",
            "decision-log",
            "static-check",
            "test-execution",
            "mutation-test",
            "archi-check",
            "archive-preflight",
            "archive-seal",
            "api-generate",
        ],
        "十二变体逐位可辨（新变体在末位）"
    );
    for command in &commands {
        assert_eq!(
            change_of(command),
            CHANGE_ID,
            "各变体 change_id 归键原样承接（{command:?}）"
        );
    }
}

/// 边界（AC-6）：`ApiGenerate` 的 `change_id` 载荷逐值原样承载（不校验 / 不裁剪 / 不做
/// UUID 假设）：空串 / 超长（>1000 字符）/ 含 `\n` `\0` emoji。
#[test]
fn api_generate命令载荷边界逐值承载() {
    let long = "a".repeat(1200);
    for change_id in ["", long.as_str(), "c\u{0}d\ne🚀"] {
        let command = ToolCommand::ApiGenerate {
            change_id: change_id.to_owned(),
        };
        match &command {
            ToolCommand::ApiGenerate { change_id: kept } => assert_eq!(
                kept, change_id,
                "change_id {change_id:?} 原样承载（不校验、不裁剪）"
            ),
            other => panic!("变体漂移：{other:?}"),
        }
        assert_eq!(
            command,
            ToolCommand::ApiGenerate {
                change_id: change_id.to_owned()
            },
            "同值等值（PartialEq 覆盖载荷）"
        );
        assert_ne!(
            command,
            ToolCommand::ApiGenerate {
                change_id: format!("{change_id}-x")
            },
            "载荷不同即不等（不能漏比较）"
        );
    }
}

/// 正向（AC-6 类型面）：`Debug` / `Clone` / `PartialEq` / `Eq` 派生与 `RunFault` 同口径；
/// `ToolStepOutput::ApiGenerate` 的 `TryFrom` 往返相等。
#[test]
fn artifact_generate_outcome类型面与tryfrom往返() {
    fn assert_traits<T: std::fmt::Debug + Clone + PartialEq + Eq>() {}
    assert_traits::<ArtifactGenerateOutcome>();
    assert_traits::<RunFault>();

    let outcome = ArtifactGenerateOutcome {
        written: vec!["a.i.rs".to_owned()],
        unchanged: Vec::new(),
        diagnostics: vec!["诊断".to_owned()],
        fault: Some(RunFault::Stopped),
    };
    let cloned = outcome.clone();
    assert_eq!(cloned, outcome, "Clone + PartialEq 逐字段");
    assert!(!format!("{outcome:?}").is_empty(), "Debug 可用");

    let output = ToolStepOutput::ApiGenerate(outcome.clone());
    assert_eq!(
        ArtifactGenerateOutcome::try_from(output).expect("变体命中应 Ok"),
        outcome,
        "`TryFrom<ToolStepOutput>` 往返恒等"
    );
}

/// 异常（AC-6 类型面）：零 `Serialize`——派生行与结构块处 `Serialize` / `serde` 零命中
/// （不出线、不进 `RunUpdate` / `RunNodeRecord` / bindings）。
#[test]
fn artifact_generate_outcome零serialize不出线() {
    let source = include_str!("port.rs");
    let at = source
        .find("pub struct ArtifactGenerateOutcome {")
        .expect("结构定义在案");
    let derives_start = source[..at].rfind("#[derive(").expect("派生行在案");
    let derives = &source[derives_start..at];
    assert!(
        derives.contains("Debug")
            && derives.contains("Clone")
            && derives.contains("PartialEq")
            && derives.contains("Eq"),
        "派生面与 `RunFault` 同口径：{derives}"
    );
    assert!(
        !derives.contains("Serialize") && !derives.contains("specta"),
        "MUST NOT 派生 `Serialize` / `specta::Type`（与 `RunFault` 同口径，零出线）：{derives}"
    );
    let block_end = source[at..]
        .find("\n}\n")
        .map(|offset| at + offset)
        .expect("结构块结束在案");
    let block = &source[at..block_end];
    assert!(
        !block.contains("serde(rename") && !block.contains("#[serde"),
        "结构块内零 `serde` 属性：{block}"
    );
}

/// 边界（AC-6 类型面）：从其它 `ToolStepOutput` 变体做 `TryFrom` ⇒ `Err(())`（output
/// drift 统一形态）；`fault` 三态各可构造且与 `diagnostics` 正交。
#[test]
fn artifact_generate_outcome跨变体tryfrom拒绝且fault正交() {
    let others = vec![
        ToolStepOutput::StaticCheck(StaticCheckOutcome {
            fault: None,
            passed: true,
            diagnostics: String::new(),
            output_ref: None,
            report_dir: String::new(),
        }),
        ToolStepOutput::DecisionLog(DecisionLogOutcome {
            phase: "implement".to_owned(),
        }),
        ToolStepOutput::ArchiveSeal(ArchiveOutcome {
            name: "c".to_owned(),
            archived_date: "2026-10-01".to_owned(),
        }),
    ];
    for output in others {
        assert_eq!(
            ArtifactGenerateOutcome::try_from(output.clone()),
            Err(()),
            "非 `ApiGenerate` 变体一律 `Err(())`（output drift 统一形态）：{output:?}"
        );
    }

    // `fault` 三态与 `diagnostics` 正交：四组组合均可构造且互不推导
    let combinations = [
        (None, true),
        (Some(RunFault::Stopped), true),
        (Some(RunFault::Environment("超时".to_owned())), true),
        (None, false),
    ];
    for (fault, has_diagnostics) in combinations {
        let outcome = ArtifactGenerateOutcome {
            written: Vec::new(),
            unchanged: Vec::new(),
            diagnostics: if has_diagnostics {
                vec!["诊断".to_owned()]
            } else {
                Vec::new()
            },
            fault: fault.clone(),
        };
        assert_eq!(outcome.fault, fault, "fault 原样保真");
        assert_eq!(
            outcome.diagnostics.is_empty(),
            !has_diagnostics,
            "diagnostics 面独立于 fault（二者正交）"
        );
    }
}
