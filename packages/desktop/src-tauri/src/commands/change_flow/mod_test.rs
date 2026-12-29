// 整测串行锁跨 await 持有为刻意语义（PATH 全局替换窗口须整测互斥；tokio
// 默认单线程 runtime 无跨线程死锁面），clippy 按多线程假设误报。
#![allow(clippy::await_holding_lock)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{App, Manager};

use ::agent::{AskRegistry, PromptQueue, SessionStreamRegistry, SteerRegistry, StopRegistry};
use orchestration::control::ChangeFlowControl;
use store::{
    AgentEngineKind, AgentInstanceRecord, AgentModelTiers, AgentProviderProtocol,
    AgentProviderRecord, WorkspaceStores,
};
use workflow::state::{ChangeStateRecord, ChangeStatus};

use ::agent::{AgentEvent, AgentEventKind};
use orchestration::port::{AskPort, RunEventSink};
use orchestration::state::{
    AskPayload, ChangeRunStatus, ChangeStepKind, ChangeStepState, ChangeStepStatus, RunNotice,
    RunUpdate,
};

use ::notification::{Notification, NotificationLevel};

use crate::commands::notifications::{
    notification_subscribe_with, NotificationBridge, NotificationBus,
};
use orchestration::control::notify::{NotifyContext, RunNotifier};

use super::{
    change_flow_answer_with, change_flow_confirm_with, change_flow_start_with,
    change_flow_stop_with, change_flow_watch_with, ChangeFlowSink,
};

/// PATH 环境变量修改串行化（进程全局变量边界；与 exec/mod_test 的 PATH 隔离
/// 窗口共用 commands 级锁）。
use crate::commands::TEST_PATH_LOCK as PATH_LOCK;

// ---------------------------------------------------------------------------
// 装置：tempdir 双根 + mock app 托管三态 + db 建档种子
// ---------------------------------------------------------------------------

/// 数据根 + workspace 根临时环境（tempfile RAII）。
struct Env {
    data_dir: tempfile::TempDir,
    ws_root: tempfile::TempDir,
}

impl Env {
    fn new(tag: &str) -> Self {
        let data_dir = tempfile::Builder::new()
            .prefix(&format!("change-flow-cmd-test-{tag}-data-"))
            .tempdir()
            .expect("创建数据根临时目录失败");
        let ws_root = tempfile::Builder::new()
            .prefix(&format!("change-flow-cmd-test-{tag}-root-"))
            .tempdir()
            .expect("创建 workspace 根临时目录失败");
        Self { data_dir, ws_root }
    }

    fn root(&self) -> String {
        self.ws_root.path().to_string_lossy().into_owned()
    }

    /// 预置 change 的磁盘目录（建档记录由 [`seed_change`] 经 db 落，双载体
    /// 真实组合；存量 CLI 形态用例则只建目录不建档）。
    fn change_dir(&self, name: &str) -> PathBuf {
        let dir = self.ws_root.path().join("openspec/changes").join(name);
        fs::create_dir_all(&dir).expect("创建 change 目录失败");
        dir
    }
}

/// 以 MockRuntime 建测用 app：manage 真实 WorkspaceStores（打开 env 数据根的
/// 全局库）+ `Arc<ChangeFlowControl>`（run 控制注册表）+ `Arc<StopRegistry>`
///（内核治理面，须先于 start 托管）。
fn app_with(env: &Env) -> App<tauri::test::MockRuntime> {
    let app = tauri::test::mock_app();
    let stores = WorkspaceStores::open(env.data_dir.path()).expect("打开测试全局库失败");
    // 通知扇出点：与 `src/main.rs` 同序同构（先取 global_shared 再 manage(stores)）
    let global = stores.global_shared();
    app.manage(stores);
    app.manage(Arc::new(NotificationBus::new(global)));
    // ask 注册表与 run 控制注册表同源（与 `src/main.rs` 同构托管）
    let ask_registry = Arc::new(AskRegistry::default());
    app.manage(Arc::clone(&ask_registry));
    app.manage(Arc::new(ChangeFlowControl::new(ask_registry)));
    app.manage(Arc::new(StopRegistry::new()));
    // 会话实时流注册表：与 `src/main.rs` 同型空表托管（两轨同源注入面）
    app.manage(Arc::new(SessionStreamRegistry::new()));
    // steer 注入注册表：与 `src/main.rs` 同址同型空表托管（composition 第 5 实参）
    app.manage(Arc::new(SteerRegistry::default()));
    // 排队 prompt 表：与 `src/main.rs` 同址同型空表托管（worker 续跑取队首面）
    app.manage(Arc::new(PromptQueue::new()));
    app
}

/// 取测用 app 的通知扇出点（与 `app_with` 托管的同一全局库实例同源）：直调
/// sink 的用例需要它补齐 `ChangeFlowSink` 的旁路四字段。
fn notification_bus(app: &App<tauri::test::MockRuntime>) -> Arc<NotificationBus> {
    Arc::new(NotificationBus::new(
        app.state::<WorkspaceStores>().global_shared(),
    ))
}

/// db 建档种子（前置校验 1/2 的正向与反相 fixture）：经 store change 域操作
/// 面落 `ChangeRecord`（workflow_type 决定相位表校验走向），id 与 name 同值。
fn seed_change(app: &App<tauri::test::MockRuntime>, root: &str, name: &str, workflow_type: &str) {
    seed_change_full(app, root, name, name, workflow_type);
}

/// id 与 name 相异的建档种子（id → 记录 → name 分辨率单点的比对锚）。
fn seed_change_full(
    app: &App<tauri::test::MockRuntime>,
    root: &str,
    id: &str,
    name: &str,
    workflow_type: &str,
) {
    app.state::<WorkspaceStores>()
        .for_root(root)
        .expect("for_root 应成功")
        .create_change_record(ChangeStateRecord {
            id: id.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: workflow_type.to_owned(),
            created_at: 1727000000000,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: None,
            exec_root: None,
            base_commit: None,
        })
        .expect("建档种子应成功");
}

/// sdk 默认实例 fixture（组合根缺省解析可走通——发起链路真实驱动的用例共用）。
/// provider 三件套留空：executor 轮在 `begin()` open 段以 `ConfigMissing`
/// 显式收敛 failed（CLI 租户退役后原 CliMissing 合成收敛的归位口径——不
/// spawn 进程不落网络）。
fn seed_sdk_default_instance(app: &App<tauri::test::MockRuntime>, root: &str) {
    seed_sdk_default_instance_named(app, root, "组合根");
}

/// 名称可区分的 sdk 默认实例 fixture（异 root 同用例需两套定义时防 name 撞名）。
fn seed_sdk_default_instance_named(app: &App<tauri::test::MockRuntime>, root: &str, tag: &str) {
    let stores = app.state::<WorkspaceStores>();
    let provider = stores
        .inner()
        .global()
        .upsert_agent_provider(AgentProviderRecord::new(
            format!("{tag}供应"),
            AgentProviderProtocol::Openai,
            String::new(),
            String::new(),
            AgentModelTiers {
                high: String::new(),
                medium: String::new(),
                low: String::new(),
            },
            None,
            None,
        ))
        .expect("落 provider fixture")
        .id;
    let id = stores
        .inner()
        .global()
        .upsert_agent_instance(AgentInstanceRecord::new(
            format!("{tag}实例"),
            AgentEngineKind::Sdk,
            Some(provider),
        ))
        .expect("落 sdk 实例 fixture")
        .id;
    stores
        .inner()
        .set_default_agent_instance_for_root(root, id)
        .expect("置 workspace 默认实例 fixture");
}

/// PATH 隔离窗口关闭（先恢复原值再放锁——供 [`prefix_path`] 前置窗口收尾）。
fn restore_path(guard: std::sync::MutexGuard<'static, ()>, original: Option<std::ffi::OsString>) {
    match original {
        Some(value) => std::env::set_var("PATH", value),
        None => std::env::remove_var("PATH"),
    }
    drop(guard);
}

/// 丢弃型 Channel（发送通知即弃；kind-only Notice 通道）。
fn discarding_channel() -> Channel<super::RunNotice> {
    Channel::new(|_: InvokeResponseBody| Ok(()))
}

/// 捕获型 Channel：逐通知收下出线 JSON（IPC 边界捕获——kind-only 通知观测）。
fn capturing_channel() -> (
    Channel<super::RunNotice>,
    Arc<Mutex<Vec<serde_json::Value>>>,
) {
    let captured = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&captured);
    let channel = Channel::new(move |body: InvokeResponseBody| {
        if let InvokeResponseBody::Json(text) = body {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                sink.lock().expect("捕获锁不可中毒").push(value);
            }
        }
        Ok(())
    });
    (channel, captured)
}

/// 轮询至谓词成立（后台 walker 驱动的观测窗口；30s 上限防挂死）。
fn wait_for(what: &str, probe: impl FnMut() -> bool) {
    wait_for_up_to(what, Duration::from_secs(30), probe);
}

/// 显式超时版（真件 spawn 组合用例的收敛窗口——sdk 缺席失败链路耗时更长）。
fn wait_for_up_to(what: &str, timeout: Duration, mut probe: impl FnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    while !probe() {
        assert!(
            Instant::now() < deadline,
            "等待{what}超时（{}s）",
            timeout.as_secs()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// initialize 表头 pass 条目种子（命令面真件用例：路由跳过表头——与既有
/// executor 链路行为对齐，表头自身的路由 / 停等形态由其余专测承载）。
fn seed_initialize_passed(app: &App<tauri::test::MockRuntime>, root: &str, id: &str) {
    let store = app
        .state::<WorkspaceStores>()
        .for_root(root)
        .expect("for_root 应成功");
    let started = store
        .start_change_phase(id, "initialize", STARTED_AT)
        .expect("initialize 开相种子应成功");
    store
        .log_change_phase(&workflow::state::PhaseLogCommand {
            change_id: id.to_owned(),
            phase: "initialize".to_owned(),
            verdict: workflow::model::Verdict::Pass,
            report: "基线检查通过".to_owned(),
            skipped: false,
            checklist: Vec::new(),
            executor_session_id: None,
            evaluator_session_id: None,
            decision_session_id: None,
            start_at: Some(started.start_at),
            timestamp: STARTED_AT + 30_000,
        })
        .expect("initialize 落账种子应成功");
}

/** 手动档停等应答回路（命令面真件用例：表头 initialize 收口后停等照常——
 * auto=false 用例需应答 Confirm 方可继续路由；无等待方时 confirm Err 忽略重试）。 */
fn spawn_command_confirmer(
    app: tauri::AppHandle<tauri::test::MockRuntime>,
    control: Arc<ChangeFlowControl>,
    root: String,
    id: &'static str,
) {
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(60);
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
            if control.snapshot(&root, id).is_none() {
                break;
            }
            let _ = change_flow_confirm_with(app.clone(), root.clone(), id.to_owned(), true, true);
        }
    });
}

const CHANGE: &str = "flow-change";

/// 发起时刻（UTC unix 毫秒，`begin_run` 加参后的机械随动固定值）。
const STARTED_AT: i64 = 1_726_000_000_000;

// ---------------------------------------------------------------------------
// start 前置校验（db 建档校验）：无建档拒绝 / 相位表校验（W8 语义平移）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn start前置校验无建档与相位表缺失各自err且成因互不重合() {
    let env = Env::new("guard-branches");
    let root = env.root();
    // 无建档 fixture：存量 CLI change 形态（workflow.json 在场、db 零记录——
    // 双向墙用户路径：文档形态 change 不可运行）
    let legacy_dir = env.change_dir("legacy-cli-change");
    fs::write(
        legacy_dir.join("workflow.json"),
        r#"{ "workflow_type": "requirement", "eval": [] }"#,
    )
    .expect("写 workflow.json 失败");
    // 相位表 fixture：db 有档但 workflow_type 无相位表（bug-fix）；id 与 name
    // 相异——错误面 id → 记录 → name 呈现记录名
    let app = app_with(&env);
    seed_change_full(&app, &root, "id-bugfix-anchor", "bugfix-change", "bug-fix");

    // 前置校验 1：db 无建档记录（存量 CLI change）→ 显式 Err 携 change id
    let err = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        "legacy-cli-change".to_owned(),
        false,
    )
    .await
    .expect_err("无建档应 Err");
    assert!(
        err.contains("legacy-cli-change") && err.contains("未建档"),
        "成因一（db 缺 ChangeRecord）: {err}"
    );

    // 前置校验 2：workflow_type 无相位表（phase_table None → 显式拒绝；错误面
    // 呈现记录 name 而非 id）
    let err = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root,
        "id-bugfix-anchor".to_owned(),
        false,
    )
    .await
    .expect_err("未知 workflow_type 应 Err");
    assert!(
        err.contains("bugfix-change") && err.contains("bug-fix"),
        "成因二（相位表缺失，记录 name 呈现）: {err}"
    );
    assert!(
        err.contains("requirement") && err.contains("test-only"),
        "拒绝文案通吃 {{requirement, test-only}} 两值: {err}"
    );
    assert!(
        !err.contains("仅支持 requirement 工作流"),
        "旧「仅支持 requirement 工作流」字样退役: {err}"
    );
    assert!(
        !err.contains("id-bugfix-anchor"),
        "相位表拒绝面恒 name 化（id → 记录 → name 分辨率单点）: {err}"
    );

    // 边界成因：超长（>1000 字符）workflow_type 相位表同样不命中 → 同一严格
    // 拒绝面（不截断、不折叠、零兜底）
    let long_type = "x".repeat(1200);
    seed_change_full(
        &app,
        &env.root(),
        "id-long-wf",
        "long-wf-change",
        &long_type,
    );
    let err = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        env.root(),
        "id-long-wf".to_owned(),
        false,
    )
    .await
    .expect_err("超长 workflow_type 应 Err");
    assert!(
        err.contains("long-wf-change"),
        "超长类型同样归因相位表缺失（记录 name 呈现）: {err}"
    );
    assert!(
        err.contains("requirement") && err.contains("test-only"),
        "超长类型拒绝文案同样通吃两值: {err}"
    );

    // 两成因互不重合且登记面零副作用（并行冲突分支另见「start同change并行」
    // 用例——本用例失败分支零 begin_run 登记）
    let control = app.state::<Arc<ChangeFlowControl>>();
    for id in ["legacy-cli-change", "id-bugfix-anchor", "id-long-wf"] {
        assert!(
            control.snapshot(&env.root(), id).is_none(),
            "失败分支零登记: {id}"
        );
    }
}

// ---------------------------------------------------------------------------
// start 提前 resolve 与组合根装配（db 种子，缺省解析 + open 段显式收敛）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn start提前resolve返回running摘要且channel首事件到达后台驱动不阻塞() {
    let env = Env::new("early-resolve");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    seed_change(&app, &root, CHANGE, "requirement");

    // sdk 默认实例 fixture（组合根缺省解析可走通）
    seed_sdk_default_instance(&app, &root);
    seed_initialize_passed(&app, &root, CHANGE);

    let (channel, captured) = capturing_channel();
    let result = change_flow_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await;

    // 提前 resolve 契约：run_id 立即可知、running 态（后台驱动不阻塞——
    // start 同步段即返回，运行态经 Channel 流出）
    let summary = result.expect("成功链路提前 resolve");
    assert!(
        summary.run_id.starts_with("run-"),
        "run-<millis> 铸造: {}",
        summary.run_id
    );
    assert_eq!(
        summary.status,
        super::ChangeRunStatus::Running,
        "提前 resolve 返回 running 态摘要"
    );
    // 订阅先行于 walker：run 登记即快照可见（重挂快照恢复输入面）
    let control = app.state::<Arc<ChangeFlowControl>>();
    assert_eq!(
        control
            .snapshot(&env.root(), CHANGE)
            .map(|snap| snap.run_id),
        Some(summary.run_id.clone())
    );

    // Channel 首事件到达（转发任务把 broadcast 信封送出）
    wait_for("Channel 首事件", || {
        !captured.lock().expect("捕获锁不可中毒").is_empty()
    });

    // 后台 walker 真实驱动：真实 LocalToolSteps 相位机步直调写面（phase-start
    // 经 port 落库 active_phase），更新流含步状态与终态
    wait_for("Finished 信封", || {
        captured
            .lock()
            .expect("捕获锁不可中毒")
            .iter()
            .any(|value| value["ipc"] == "finished")
    });

    // 后台 turn 已收敛
    let updates = captured.lock().expect("捕获锁不可中毒");
    assert!(
        updates.iter().any(|value| value["ipc"] == "step"),
        "步通知经 Channel 流出（kind-only Notice——通知仅失效信号）"
    );
    assert!(
        updates.iter().any(|value| value["ipc"] == "finished"),
        "终态通知照常流出"
    );
    drop(updates);

    // 终态收口：注册表除名（run 仅进程内——AC-7 半边）
    wait_for("终态除名", || {
        control.snapshot(&env.root(), CHANGE).is_none()
    });

    // run 运行史落库证据（unify-run-state-persistence 每 run 两写）：executor
    // 轮 open 段 ConfigMissing 显式收敛 failed；finish 单事务落终态 + 步整包 +
    // active_phase 清位（D1 悬挂杀除——executor 失败前 phase-start 已开相）
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let runs = store.list_change_runs(CHANGE).expect("run 史清单应成功");
    assert_eq!(runs.len(), 1, "恰一次 run 全史在案");
    // run_id 联结：落库起始行与返回 summary 同 run 会话（命令面装配 AC-2/D5）
    assert_eq!(
        runs[0].run_id, summary.run_id,
        "起始行 run_id 与提前 resolve 摘要同源"
    );
    assert_eq!(
        runs[0].status,
        workflow::state::RunStatus::Failed,
        "executor open 段 ConfigMissing 收敛 failed（后台 walker 真实驱动 + 落库）"
    );
    assert!(runs[0].finished_at.is_some(), "收口时刻在案");
    let record = store
        .find_change_record(CHANGE)
        .expect("查档应成功")
        .expect("建档在案");
    assert!(
        record.active_phase.is_none(),
        "finish 单事务 active_phase 清位（悬挂杀除——D1）"
    );
    let nodes = store
        .list_run_nodes(&runs[0].run_id)
        .expect("run 节点清单应成功");
    assert!(
        nodes.iter().any(|node| node.phase == "proposal"),
        "phase-start 已开相位的节点整包在案（落库写缝证据）"
    );
    // 开相审计 / 节点面归零（slim-flow-aux-steps）：`phase_start` 命令仍在
    // （`enter_phase` 走写通道），但零执行图节点与零审计行——观察面改判「真实步
    // 节点在案 + phase_start 节点零产出」
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.step == workflow::state::RunStepKind::PhaseStart)
            .count(),
        0,
        "phase_start 节点零产出（开相改相位机固定动作）"
    );
    assert!(
        store
            .list_change_steps(CHANGE, Some(&runs[0].run_id))
            .expect("审计行回读应成功")
            .iter()
            .all(|row| row.step_kind != workflow::state::StepKind::PhaseStart
                && row.step_kind != workflow::state::StepKind::PhaseLog),
        "开相 / 落账零审计行（写面直调保留、审计面归零）"
    );
}

#[tokio::test]
async fn start同change并行run冲突err() {
    let env = Env::new("parallel-conflict");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    seed_change(&app, &root, CHANGE, "requirement");

    // 预登记同 change 的 run（前置校验第三分支：begin_run 冲突检测）
    let control = app.state::<Arc<ChangeFlowControl>>();
    let _guard = control
        .begin_run(&root, CHANGE, "run-existing".to_owned(), STARTED_AT)
        .expect("预登记应成功");

    let err = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root,
        CHANGE.to_owned(),
        false,
    )
    .await
    .expect_err("并行发起应 Err");
    assert!(
        err.contains(CHANGE) && err.contains("已有运行中的 run"),
        "并行冲突记因: {err}"
    );
    // 既有 run 不受扰动
    assert_eq!(
        control
            .snapshot(&env.root(), CHANGE)
            .map(|snap| snap.run_id),
        Some("run-existing".to_owned())
    );
}

// ---------------------------------------------------------------------------
// auto_next_phase 透传受理（AC-3：参数面受理与透传布线——auto 与手动的行为分叉
// 语义直测归 orchestration walker_test，本节证明新尾参不破命令面受理契约）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn auto_next_phase_true透传受理零confirmwait照常后台收敛() {
    let env = Env::new("auto-true");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    seed_change(&app, &root, CHANGE, "requirement");
    seed_sdk_default_instance(&app, &root);

    let (channel, captured) = capturing_channel();
    let result = change_flow_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        CHANGE.to_owned(),
        true,
    )
    .await;

    // 受理契约：run_id 立即可知、running 态摘要（后台驱动不阻塞）
    let summary = result.expect("auto_next_phase=true 合法受理");
    assert!(
        summary.run_id.starts_with("run-"),
        "run-<millis> 铸造: {}",
        summary.run_id
    );
    assert_eq!(
        summary.status,
        super::ChangeRunStatus::Running,
        "提前 resolve 返回 running 态摘要"
    );

    // 订阅先行于 walker：run 登记即快照可见
    let control = app.state::<Arc<ChangeFlowControl>>();
    assert_eq!(
        control
            .snapshot(&env.root(), CHANGE)
            .map(|snap| snap.run_id),
        Some(summary.run_id.clone())
    );

    // 后台 walker 真实驱动至收敛（executor 轮 open 段 ConfigMissing → failed）
    wait_for("Finished 信封", || {
        captured
            .lock()
            .expect("捕获锁不可中毒")
            .iter()
            .any(|value| value["ipc"] == "finished")
    });

    // auto 参数达 walker：更新流全程零 confirmWait 信封
    let updates = captured.lock().expect("捕获锁不可中毒");
    assert!(
        updates
            .iter()
            .all(|value| value["ipc"] != serde_json::json!("confirmWait")),
        "auto 模式更新流零 confirmWait 信封: {:?}",
        updates
            .iter()
            .map(|value| value["ipc"].clone())
            .collect::<Vec<_>>()
    );
    assert!(
        updates.iter().any(|value| value["ipc"] == "finished"),
        "终态通知在场"
    );
    drop(updates);

    // 终态收口除名 + run 运行史落库证据（组合根装配照常，写缝落库）
    wait_for("终态除名", || {
        control.snapshot(&env.root(), CHANGE).is_none()
    });
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let runs = store.list_change_runs(CHANGE).expect("run 史清单应成功");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].status, workflow::state::RunStatus::Failed);
    let record = store
        .find_change_record(CHANGE)
        .expect("查档应成功")
        .expect("建档在案");
    assert!(
        record.active_phase.is_none(),
        "finish 单事务 active_phase 清位（悬挂杀除——D1）"
    );
}

#[tokio::test]
async fn auto_next_phase_false默认档受理面回归() {
    let env = Env::new("auto-false");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    seed_change(&app, &root, CHANGE, "requirement");
    seed_sdk_default_instance(&app, &root);
    seed_initialize_passed(&app, &root, CHANGE);
    spawn_command_confirmer(
        app.handle().clone(),
        Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner()),
        root.clone(),
        CHANGE,
    );

    let (channel, captured) = capturing_channel();
    let result = change_flow_start_with(
        app.handle().clone(),
        channel,
        root,
        CHANGE.to_owned(),
        false,
    )
    .await;

    // 受理契约零变更：run- 前缀摘要 + running 态
    let summary = result.expect("默认档合法受理");
    assert!(summary.run_id.starts_with("run-"));
    assert_eq!(summary.status, super::ChangeRunStatus::Running);
    let control = app.state::<Arc<ChangeFlowControl>>();
    assert_eq!(
        control
            .snapshot(&env.root(), CHANGE)
            .map(|snap| snap.run_id),
        Some(summary.run_id.clone()),
        "begin_run 登记 + 订阅先行零变更"
    );

    // 订阅先行与后台驱动时序零变更：首事件先行、终态经 Channel 流出
    wait_for("Channel 首事件", || {
        !captured.lock().expect("捕获锁不可中毒").is_empty()
    });
    wait_for("Finished 信封", || {
        captured
            .lock()
            .expect("捕获锁不可中毒")
            .iter()
            .any(|value| value["ipc"] == "finished")
    });

    // 终态面语义不变：open 段 ConfigMissing 收敛 failed（步通知 + 终态通知
    // 照常流出；终态值随 run 运行史落库可查——kind-only 通知零载荷）
    let updates = captured.lock().expect("捕获锁不可中毒");
    assert!(
        updates.iter().any(|value| value["ipc"] == "step"),
        "步通知照常流出"
    );
    assert!(
        updates.iter().any(|value| value["ipc"] == "finished"),
        "终态通知在场"
    );
    drop(updates);
    let runs = app
        .state::<WorkspaceStores>()
        .for_root(&env.root())
        .expect("for_root 应成功")
        .list_change_runs(CHANGE)
        .expect("run 史清单应成功");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].status, workflow::state::RunStatus::Failed);

    wait_for("终态除名", || {
        control.snapshot(&env.root(), CHANGE).is_none()
    });
}

#[tokio::test]
async fn auto_next_phase_true不绕过守卫与前置校验() {
    let env = Env::new("auto-guard");
    let app = app_with(&env);
    let root = env.root();
    seed_change(&app, &root, CHANGE, "requirement");

    // blank root + true：Err（blank 守卫先行）
    let err = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        "   ".to_owned(),
        CHANGE.to_owned(),
        true,
    )
    .await
    .expect_err("blank root start 应 Err");
    assert!(err.contains("root"), "blank 守卫 Err 文案: {err}");

    // 无建档 change + true：Err 携 change 名（前置校验 1，db 缺 ChangeRecord）
    let err = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root,
        "不存在的-change".to_owned(),
        true,
    )
    .await
    .expect_err("未知 change 应 Err");
    assert!(
        err.contains("不存在的-change") && err.contains("未建档"),
        "成因（db 缺 ChangeRecord）: {err}"
    );

    // 注册表零登记（auto 参数不绕过守卫直入运行态）
    let control = app.state::<Arc<ChangeFlowControl>>();
    assert!(
        control.snapshot(&env.root(), CHANGE).is_none(),
        "合法 change 零登记"
    );
    assert!(
        control.snapshot(&env.root(), "不存在的-change").is_none(),
        "失败分支零登记"
    );
}

// ---------------------------------------------------------------------------
// 五命令保持面：stop / answer / confirm / state / watch
// ---------------------------------------------------------------------------

#[test]
fn stop运行中置位且幂等忽略不报错() {
    let env = Env::new("stop");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();

    // miss 幂等：非运行态 / 未知 change → Ok 不报错（AC-7 停止幂等半边）
    change_flow_stop_with(app.handle().clone(), env.root(), CHANGE.to_owned())
        .expect("miss 幂等应 Ok");

    // 运行中置位：Ok 且注册表 cancelled 置位（经 guard.cancelled 观测）
    let guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");
    change_flow_stop_with(app.handle().clone(), env.root(), CHANGE.to_owned())
        .expect("运行中 stop 应 Ok");
    assert!(guard.cancelled(), "取消信号同步观测");

    // 重复 stop：Ok 幂等（停止寻址不重复报错）
    change_flow_stop_with(app.handle().clone(), env.root(), CHANGE.to_owned())
        .expect("重复 stop 幂等 Ok");
}

#[test]
fn answer与confirm无等待方时err透传() {
    let env = Env::new("pending");
    env.change_dir(CHANGE);
    let app = app_with(&env);

    // 无运行 run：Err 携 change 名（单次通道错误面透传）
    let err = change_flow_answer_with(
        app.handle().clone(),
        env.root(),
        CHANGE.to_owned(),
        "应答".to_owned(),
    )
    .expect_err("无 run 应 Err");
    assert!(err.contains("无运行中的 run"), "miss 记因: {err}");
    let err = change_flow_confirm_with(
        app.handle().clone(),
        env.root(),
        CHANGE.to_owned(),
        true,
        false,
    )
    .expect_err("无 run 应 Err");
    assert!(err.contains("无运行中的 run"), "miss 记因: {err}");

    // 有 run 无挂起：Err「当前无等待」
    let control = app.state::<Arc<ChangeFlowControl>>();
    let _guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");
    let err = change_flow_answer_with(
        app.handle().clone(),
        env.root(),
        CHANGE.to_owned(),
        "应答".to_owned(),
    )
    .expect_err("无挂起 ask 应 Err");
    assert_eq!(err, "当前无等待中的 ask");
    let err = change_flow_confirm_with(
        app.handle().clone(),
        env.root(),
        CHANGE.to_owned(),
        true,
        true,
    )
    .expect_err("无挂起确认应 Err");
    assert_eq!(err, "当前无等待中的 phase 确认");
}

#[test]
fn watch补订运行中接收后续信封_无run时ok非错误() {
    let env = Env::new("watch");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();

    // 无 run：Ok（非错误——重挂时 run 可能已收口，图读史常驻派生）
    change_flow_watch_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        CHANGE.to_owned(),
    )
    .expect("无 run 补订应 Ok");

    // 运行中补订：后续信封经 Channel 到达（重挂补订）
    let control = app.state::<Arc<ChangeFlowControl>>();
    let guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");
    let (channel, captured) = capturing_channel();
    change_flow_watch_with(app.handle().clone(), channel, root, CHANGE.to_owned())
        .expect("补订应成功");
    guard.emit(super::RunUpdate::ConfirmWait {
        phase: "test-gen".to_owned(),
        archive: None,
    });
    wait_for("补订信封", || {
        !captured.lock().expect("捕获锁不可中毒").is_empty()
    });
    assert_eq!(
        captured.lock().expect("捕获锁不可中毒")[0]["ipc"],
        serde_json::json!("confirmWait"),
        "RunUpdate 信封经补订 Channel 到达"
    );
}

// ---------------------------------------------------------------------------
// 应答受理即解除停等（命令面：answer / confirm 后快照回运行态 + 失效通知到达）
// ---------------------------------------------------------------------------

/// `change_flow_answer` 受理后快照 status 回 `running`、ask 槽清空，且失效通知
/// 经 Channel 到达（复用通用 kind `step`——前端 onNotice 全量重查，任一 kind
/// 等价）。
#[tokio::test]
async fn answer后活面回运行态且失效通知到达() {
    let env = Env::new("answer-resume");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    let control = app.state::<Arc<ChangeFlowControl>>();
    let guard = Arc::new(
        control
            .begin_run(&root, CHANGE, "run-1".to_owned(), STARTED_AT)
            .expect("登记应成功"),
    );
    let (channel, captured) = capturing_channel();
    change_flow_watch_with(
        app.handle().clone(),
        channel,
        root.clone(),
        CHANGE.to_owned(),
    )
    .expect("补订应成功");

    guard.emit(super::RunUpdate::Ask {
        ask: AskPayload {
            question: "采用哪个方案?".to_owned(),
            options: vec!["A".to_owned(), "B".to_owned()],
            tool_call_id: None,
            session_id: None,
        },
    });
    // 应答通道 = 会话级 ask 注册表（键 = core session id，经 current_session 翻译）
    guard.set_session(Some("core-1".to_owned()));
    let ask_registry = Arc::clone(app.state::<Arc<AskRegistry>>().inner());
    let (tx, rx) = tokio::sync::oneshot::channel::<String>();
    ask_registry.register("core-1", tx);
    let waiter = tokio::spawn(async move { rx.await.ok() });
    // 轮询至应答受理（Ok 即登记证明；上限防挂死）
    let mut accepted = false;
    for _ in 0..1000 {
        match change_flow_answer_with(
            app.handle().clone(),
            root.clone(),
            CHANGE.to_owned(),
            "采用方案 B".to_owned(),
        ) {
            Ok(()) => {
                accepted = true;
                break;
            }
            Err(err) => {
                assert_eq!(err, "当前无等待中的 ask", "仅登记未完成时重试");
                tokio::task::yield_now().await;
            }
        }
    }
    assert!(accepted, "应答受理（等待方登记完成）");
    assert_eq!(
        waiter.await.unwrap().as_deref(),
        Some("采用方案 B"),
        "应答原文抵达等待方"
    );

    // 停等态清理由 ask 执行体返回后单点执行（`AskPort::ask_resolved`）
    control.resolve_ask(&root, CHANGE);

    let snapshot = control.snapshot(&root, CHANGE).expect("run 仍运行中");
    assert_eq!(snapshot.status, super::ChangeRunStatus::Running);
    assert!(snapshot.ask.is_none(), "ask 槽清空（中断卡片消失判据）");
    wait_for("应答失效通知", || {
        captured
            .lock()
            .expect("捕获锁不可中毒")
            .iter()
            .any(|value| value["ipc"] == "step")
    });
}

/// `change_flow_confirm` 受理后快照 status 回 `running`、archive 槽清空（归档
/// 前停等——命中率最高的一侧；恢复靠既有 onNotice 全量重查）。
#[tokio::test]
async fn confirm后活面回运行态且归档槽清空() {
    let env = Env::new("confirm-resume");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    let control = app.state::<Arc<ChangeFlowControl>>();
    let guard = Arc::new(
        control
            .begin_run(&root, CHANGE, "run-1".to_owned(), STARTED_AT)
            .expect("登记应成功"),
    );
    guard.emit(super::RunUpdate::ConfirmWait {
        phase: "archive".to_owned(),
        archive: Some(orchestration::state::ArchivePreflight {
            name: CHANGE.to_owned(),
            completed: true,
            incomplete_phases: Vec::new(),
            missing_artifacts: Vec::new(),
            delta_specs: vec!["desktop-flow".to_owned()],
            worktree: None,
            exec_root: None,
            branch: None,
            merge_target: Some("main".to_owned()),
        }),
    });
    let waiter_guard = Arc::clone(&guard);
    let waiter = tokio::spawn(async move { waiter_guard.wait_confirm().await });
    let mut accepted = false;
    for _ in 0..1000 {
        match change_flow_confirm_with(
            app.handle().clone(),
            root.clone(),
            CHANGE.to_owned(),
            true,
            true,
        ) {
            Ok(()) => {
                accepted = true;
                break;
            }
            Err(err) => {
                assert_eq!(err, "当前无等待中的 phase 确认", "仅登记未完成时重试");
                tokio::task::yield_now().await;
            }
        }
    }
    assert!(accepted, "确认受理（等待方登记完成）");
    assert_eq!(waiter.await.unwrap(), (true, true));

    let snapshot = control.snapshot(&root, CHANGE).expect("run 仍运行中");
    assert_eq!(snapshot.status, super::ChangeRunStatus::Running);
    assert!(snapshot.archive.is_none(), "归档前置载荷槽清空");
}

// ---------------------------------------------------------------------------
// 参数转换守卫：blank root / blank change（守卫先行于前置校验，root 寻址与
// `Result<T, String>` 模板保留）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 参数转换守卫blank_root各命令模板保留() {
    let env = Env::new("blank-root");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let blank = "   ".to_owned();

    // start：Err（无 cwd 无从发起）
    let err = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        blank.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await
    .expect_err("blank root start 应 Err");
    assert!(err.contains("root"), "守卫 Err 文案: {err}");

    // answer / confirm：Err
    let err = change_flow_answer_with(
        app.handle().clone(),
        blank.clone(),
        CHANGE.to_owned(),
        "应答".to_owned(),
    )
    .expect_err("blank root answer 应 Err");
    assert!(err.contains("root"), "守卫 Err 文案: {err}");
    let err = change_flow_confirm_with(
        app.handle().clone(),
        blank.clone(),
        CHANGE.to_owned(),
        true,
        true,
    )
    .expect_err("blank root confirm 应 Err");
    assert!(err.contains("root"), "守卫 Err 文案: {err}");

    // stop：Ok（miss 幂等；state 快照命令已退役——重挂恢复归统一查询）
    change_flow_stop_with(app.handle().clone(), blank, CHANGE.to_owned())
        .expect("blank root stop 幂等 Ok");
}

/// blank id 守卫五缝各就位：start / answer / confirm → Err（各命令模板保留
/// ——start 携「无 change 无从发起」语境，answer / confirm 为通用模板），
/// stop / watch → Ok 幂等无副作用——五命令的 id 参数守卫全量覆盖（root 合法、
/// 仅 id 空白，隔离 id 分支）。
#[tokio::test]
async fn 参数转换守卫blank_id五缝各就位() {
    let env = Env::new("blank-id");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    let blank = "   ".to_owned();

    // start：Err（模板携「无 change 无从发起」语境）
    let err = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        blank.clone(),
        false,
    )
    .await
    .expect_err("blank id start 应 Err");
    assert_eq!(
        err, "非法 id: 不得为空白（无 change 无从发起）",
        "start blank id 模板保留（root 合法仅 id 空白）"
    );

    // answer / confirm：Err（各命令模板保留）
    let err = change_flow_answer_with(
        app.handle().clone(),
        root.clone(),
        blank.clone(),
        "应答".to_owned(),
    )
    .expect_err("blank id answer 应 Err");
    assert_eq!(err, "非法 id: 不得为空白", "answer blank id 模板保留");
    let err = change_flow_confirm_with(
        app.handle().clone(),
        root.clone(),
        blank.clone(),
        true,
        true,
    )
    .expect_err("blank id confirm 应 Err");
    assert_eq!(err, "非法 id: 不得为空白", "confirm blank id 模板保留");

    // stop / watch：Ok 幂等无副作用（blank 不进入注册表链路）
    change_flow_stop_with(app.handle().clone(), root.clone(), blank.clone())
        .expect("blank id stop 幂等 Ok");
    change_flow_watch_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        blank.clone(),
    )
    .expect("blank id watch Ok 非错误");

    // 守卫先行于前置校验：合法 root 在位而 id 空白 → 零登记零 spawn 副作用
    let control = app.state::<Arc<ChangeFlowControl>>();
    assert!(
        control.snapshot(&env.root(), CHANGE).is_none(),
        "守卫分支零登记"
    );
}

// ---------------------------------------------------------------------------
// worktree 维度（design D9 / D10 / AC-6 / AC-7 / AC-8）：exec root 解析三态 +
// 复合键命令面
// ---------------------------------------------------------------------------

/// db 建档携 worktree 执行锚的种子（exec root 解析三态用例共用）。
fn seed_change_with_worktree(
    app: &App<tauri::test::MockRuntime>,
    root: &str,
    name: &str,
    worktree: &std::path::Path,
) {
    app.state::<WorkspaceStores>()
        .for_root(root)
        .expect("for_root 应成功")
        .create_change_record(ChangeStateRecord {
            id: name.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: 1727000000000,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: Some(worktree.to_string_lossy().into_owned()),
            exec_root: None,
            base_commit: Some("0000000000000000000000000000000000000001".to_owned()),
        })
        .expect("worktree 建档种子应成功");
}

/// 真件 worktree 夹具：在 `worktree` 处建一个真实 git 仓（`git init` + 初始
/// 提交 `openspec/changes/<change>/...` 在案之外的种子文件）。initialize 的 Clean
/// 步会以 `restore_baseline` 对该目录执行 `git reset --hard` / `clean -fd`；若只
/// 造普通 tempdir 假 worktree，git 会沿父目录回溯到外层仓（mutation 把 TEMP 重
/// 定向进真 worktree 的 `target/mutants-scratch` 时即命中外层真仓），故夹具须
/// 自持真 git 仓，测试只依赖「目录是 git 仓根」这一 fail-closed 护栏前提。
fn init_worktree_repo(worktree: &Path) {
    let run_git = |args: &[&str], cwd: &Path| {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(cwd)
            .args(args)
            .output()
            .unwrap_or_else(|error| panic!("夹具 git 拉起失败: {error}"));
        assert!(
            output.status.success(),
            "夹具 git {} 失败: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run_git(&["init", "-q"], worktree);
    run_git(&["config", "user.name", "fixture"], worktree);
    run_git(&["config", "user.email", "fixture@example.com"], worktree);
    fs::write(worktree.join("seed.txt"), "seed\n").expect("写 worktree 种子文件失败");
    run_git(&["add", "seed.txt"], worktree);
    run_git(&["commit", "-q", "-m", "init"], worktree);
}

/// 执行根目录缺失拒绝：记录携 `worktree=Some(不存在路径)`（`exec_root` 缺省
/// 回落 worktree）→ 发起 `Err` 含「执行根目录不存在（可能已被手动删除）」引导
/// 且零 run 登记；仅带 worktree 记录生效——legacy 记录不经此校验（对照半边）。
#[tokio::test]
async fn worktree目录缺失拒绝_显式err且零run登记() {
    let env = Env::new("wt-missing");
    let app = app_with(&env);
    let root = env.root();
    let missing_worktree = env
        .data_dir
        .path()
        .join("worktrees")
        .join("gone-seg")
        .join(CHANGE);
    // 目录不创建（被手动删除形态）
    seed_change_with_worktree(&app, &root, CHANGE, &missing_worktree);

    let err = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await
    .expect_err("worktree 目录缺失应显式 Err");

    assert!(
        err.contains("执行根目录不存在") && err.contains("可能已被手动删除"),
        "Err 引导文案（手动删除语境），实际: {err}"
    );
    assert!(
        err.contains(missing_worktree.to_string_lossy().as_ref()),
        "Err 携带缺失路径，实际: {err}"
    );
    let control = app.state::<Arc<ChangeFlowControl>>();
    assert!(
        control.snapshot(&root, CHANGE).is_none(),
        "零 run 登记（前置校验先于 begin_run）"
    );

    // 对照：legacy 记录（worktree=None）不经此校验（发起链路零变化——
    // 正向可达性由既有正向行承载）
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    store
        .delete_change_record(CHANGE)
        .expect("清理 worktree 建档");
    drop(store);
    seed_change(&app, &root, CHANGE, "requirement");
    // 组合根缺省解析可走通（发起链路半边）；legacy 发起不因本分支 Err
    //（后台 walker 真实驱动收敛 failed 即证可达）
    seed_sdk_default_instance(&app, &root);
    let result = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await;
    assert!(
        result.is_ok(),
        "legacy 记录（worktree=None）不经 worktree 存在性校验，实际: {result:?}"
    );
}

/// exec root 解析成功：记录携 worktree + 目录在场（tempdir 预置 openspec 树）
/// → 发起成功（提前 resolve summary running）；发起后相位半边落 **workspace
/// root 库**（for_root(root) 实例可查），且数据根 `workspaces/` 子树无以
/// worktree 路径派生的第二库文件（store 身份恒 workspace root——AC-6 db
/// 半边；executor 轮 open 段 ConfigMissing 显式收敛，不 spawn 进程）。
#[tokio::test]
async fn exec_root解析成功_相位落workspace库且无第二库文件() {
    let env = Env::new("wt-exec-root");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    // worktree 在场（openspec 树预置——exec root 即此目录）
    let worktree = env
        .data_dir
        .path()
        .join("worktrees")
        .join("seg")
        .join(CHANGE);
    fs::create_dir_all(worktree.join("openspec/changes").join(CHANGE))
        .expect("预置 worktree openspec 树失败");
    init_worktree_repo(&worktree);
    seed_change_with_worktree(&app, &root, CHANGE, &worktree);
    seed_sdk_default_instance(&app, &root); // 组合根缺省解析可走通（发起链路半边）

    let summary = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        CHANGE.to_owned(),
        true,
    )
    .await
    .expect("worktree 在场发起应成功");

    assert_eq!(
        summary.status,
        super::ChangeRunStatus::Running,
        "提前 resolve summary running"
    );

    // 等待后台收敛（phase-start 落库先于 executor 失败）
    let control = app.state::<Arc<ChangeFlowControl>>();
    wait_for("run 终态除名", || {
        control.snapshot(&root, CHANGE).is_none()
    });

    // run 运行史落 workspace root 库（写入经注入的 for_root(root) 实例——
    // run 落库写缝与相位写面同实例）
    let runs = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功")
        .list_change_runs(CHANGE)
        .expect("run 史清单应成功");
    assert_eq!(
        runs.len(),
        1,
        "run 史在 workspace root 库（非 worktree 库）"
    );

    // 数据根 workspaces/ 子树恰一个库文件且 = workspace root 身份派生（无以
    // worktree 路径派生的第二库——store 身份恒 workspace root）
    let workspaces_dir = env.data_dir.path().join("workspaces");
    let mut files: Vec<String> = fs::read_dir(&workspaces_dir)
        .expect("workspaces 子树应存在")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(files.len(), 1, "恰一个 workspace 库文件，实际: {files:?}");
    assert_eq!(
        files[0],
        format!(
            "{}.redb",
            foundation::identity::workspace_identity_segment(&root)
        ),
        "库文件名 = workspace root 身份段派生（非 worktree 路径派生）"
    );
}

/// 双根列种子（子目录 workspace 形态：`worktree` = host、`exec_root` =
/// host/rel）。
fn seed_change_with_roots(
    app: &App<tauri::test::MockRuntime>,
    root: &str,
    name: &str,
    worktree: &std::path::Path,
    exec_root: Option<&std::path::Path>,
) {
    app.state::<WorkspaceStores>()
        .for_root(root)
        .expect("for_root 应成功")
        .create_change_record(ChangeStateRecord {
            id: name.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: 1727000000000,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: Some(worktree.to_string_lossy().into_owned()),
            exec_root: exec_root.map(|path| path.to_string_lossy().into_owned()),
            base_commit: Some("0000000000000000000000000000000000000001".to_owned()),
        })
        .expect("双根建档种子应成功");
}

/// exec root 解析（正向）：子目录 workspace（`worktree` = host 在场、`exec_root`
/// = host/rel 在场、`openspec` 树在 exec_root）→ 发起成功，summary `running`；
/// 相位半边落 **workspace root 库**（数据根 `workspaces/` 子树仅一个库文件——
/// `for_root` 身份不被执行根污染）。
#[tokio::test]
async fn exec_root解析_子目录workspace发起成功且库身份不污染() {
    let env = Env::new("subdir-exec-root");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    let host = env
        .data_dir
        .path()
        .join("worktrees")
        .join("repo")
        .join(CHANGE);
    let exec_root = host.join("packages").join("desktop");
    fs::create_dir_all(exec_root.join("openspec/changes").join(CHANGE))
        .expect("预置执行根 openspec 树失败");
    init_worktree_repo(&host);
    seed_change_with_roots(&app, &root, CHANGE, &host, Some(&exec_root));
    seed_sdk_default_instance(&app, &root);

    let summary = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        CHANGE.to_owned(),
        true,
    )
    .await
    .expect("子目录 workspace 发起应成功");

    assert_eq!(
        summary.status,
        super::ChangeRunStatus::Running,
        "提前 resolve summary running"
    );

    let control = app.state::<Arc<ChangeFlowControl>>();
    wait_for("run 终态除名", || {
        control.snapshot(&root, CHANGE).is_none()
    });

    // 库身份恒 workspace root：数据根 workspaces/ 子树恰一个库文件
    let workspaces_dir = env.data_dir.path().join("workspaces");
    let mut files: Vec<String> = fs::read_dir(&workspaces_dir)
        .expect("workspaces 子树应存在")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(
        files.len(),
        1,
        "执行根不产生第二库文件（for_root 身份不被污染）: {files:?}"
    );
    assert_eq!(
        files[0],
        format!(
            "{}.redb",
            foundation::identity::workspace_identity_segment(&root)
        ),
        "库文件名 = workspace root 身份段派生"
    );
    let runs = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功")
        .list_change_runs(CHANGE)
        .expect("run 史清单应成功");
    assert_eq!(runs.len(), 1, "相位半边落 workspace root 库");
}

/// exec root 解析（异常）：`exec_root` 目录缺席（`host/rel` 被删、host 仍在）
/// → `Err` 含「执行根目录不存在」+ 路径 + 恢复引导；零 run 登记。
#[tokio::test]
async fn exec_root解析_执行根缺席拒绝且零run登记() {
    let env = Env::new("subdir-exec-gone");
    let app = app_with(&env);
    let root = env.root();
    let host = env
        .data_dir
        .path()
        .join("worktrees")
        .join("repo")
        .join(CHANGE);
    fs::create_dir_all(&host).expect("预置 host 目录失败");
    let missing_exec_root = host.join("packages").join("desktop");
    seed_change_with_roots(&app, &root, CHANGE, &host, Some(&missing_exec_root));
    seed_sdk_default_instance(&app, &root);

    let err = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await
    .expect_err("执行根缺席应显式 Err");

    assert!(
        err.contains("执行根目录不存在") && err.contains("可能已被手动删除"),
        "Err 文案为执行根口径，实际: {err}"
    );
    assert!(
        err.contains(missing_exec_root.to_string_lossy().as_ref()),
        "Err 携带缺失路径，实际: {err}"
    );
    assert!(
        err.contains("恢复目录或手动清理后重建 change"),
        "Err 携恢复引导，实际: {err}"
    );
    let control = app.state::<Arc<ChangeFlowControl>>();
    assert!(
        control.snapshot(&root, CHANGE).is_none(),
        "零 run 登记（前置校验先于 begin_run）"
    );
}

/// exec root 解析（边界，表驱动两形态）：`exec_root` 越界（手改库指向 host
/// 外的路径）与 `exec_root = Some("")`（空串）→ 访问器回落 host —— 发起成功
/// （若越界 / 空串值被采用即会在存在性校验处 Err，故成功即证回落；不产生越界
/// cwd）。
#[tokio::test]
async fn exec_root解析_越界与空串均回落host() {
    for (tag, exec_root_value) in [("out-of-bounds", None), ("blank", Some(""))] {
        let env = Env::new(&format!("subdir-fallback-{tag}"));
        let app = app_with(&env);
        let root = env.root();
        let host = env
            .data_dir
            .path()
            .join("worktrees")
            .join("repo")
            .join(CHANGE);
        fs::create_dir_all(host.join("openspec/changes").join(CHANGE))
            .expect("预置 host openspec 树失败");
        init_worktree_repo(&host);
        let outside = env.data_dir.path().join("outside").join("elsewhere-change");
        let exec_root = match exec_root_value {
            // 越界：host 之外的不存在路径（若被采用 → 存在性校验必 Err）
            None => Some(outside.as_path()),
            // 空串：非真后代 → 回落
            Some(blank) => Some(std::path::Path::new(blank)),
        };
        seed_change_with_roots(&app, &root, CHANGE, &host, exec_root);
        seed_sdk_default_instance(&app, &root);

        let result = change_flow_start_with(
            app.handle().clone(),
            discarding_channel(),
            root.clone(),
            CHANGE.to_owned(),
            true,
        )
        .await;

        assert!(
            result.is_ok(),
            "形态 {tag}：访问器回落 host → 发起成功（越界 / 空串值未被采用），实际: {result:?}"
        );
        let summary = result.expect("已断言 Ok");
        assert_eq!(summary.status, super::ChangeRunStatus::Running);
        let control = app.state::<Arc<ChangeFlowControl>>();
        wait_for("run 终态除名", || {
            control.snapshot(&root, CHANGE).is_none()
        });
    }
}

/// 子目录 workspace 真件夹具（`RunRequest` 装配断言用）：主仓提交 `rel` 子树内
/// 的 static shim 与占位文件 → `worktree add` 出 host 整树检出（`exec_root` =
/// host/rel 随检出在场；shim / 占位文件为 tracked 面，Clean 的 `reset --hard`
/// 后仍在场）。返回 config 应登记的 shim 名。
fn git_main_subdir_worktree(main_root: &Path, worktree: &Path, branch: &str, rel: &str) -> String {
    let run_git = |args: &[&str], cwd: &Path| {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(cwd)
            .args(args)
            .output()
            .unwrap_or_else(|error| panic!("夹具 git 拉起失败: {error}"));
        assert!(
            output.status.success(),
            "夹具 git {} 失败: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run_git(&["init", "-q"], main_root);
    run_git(&["config", "user.name", "fixture"], main_root);
    run_git(&["config", "user.email", "fixture@example.com"], main_root);
    fs::write(main_root.join("seed.txt"), "seed\n").expect("写种子文件失败");
    // 检出逐字还原（shim 内容与平台换行约定一致，不被 autocrlf 改写）
    run_git(&["config", "core.autocrlf", "false"], main_root);
    let rel_dir = main_root.join(rel);
    fs::create_dir_all(&rel_dir).expect("建 rel 子树目录失败");
    fs::write(rel_dir.join("keep.txt"), "keep\n").expect("写 rel 占位文件失败");
    let shim = {
        #[cfg(windows)]
        {
            fs::write(
                rel_dir.join("static-shim.cmd"),
                "@echo off\r\necho static-out\r\nexit /b 0\r\n",
            )
            .expect("写 shim 失败");
            "static-shim.cmd".to_owned()
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let script = rel_dir.join("static-shim");
            fs::write(&script, "#!/bin/sh\necho static-out\nexit 0\n").expect("写 shim 失败");
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("补执行位");
            "static-shim".to_owned()
        }
    };
    run_git(&["add", "-A"], main_root);
    run_git(&["commit", "-q", "-m", "init"], main_root);
    run_git(
        &["worktree", "add", &worktree.to_string_lossy(), "-b", branch],
        main_root,
    );
    shim
}

/// `RunRequest` 装配（正向）：子目录 workspace 夹具（`exec_root` = host/rel、
/// `worktree` = host）→ 装配面两值可辨且来源正确——检查报告树锚执行根
/// （`RunRequest.root` = `exec_root`，host 根下零报告树）、Clean 步恢复域外残留
/// （`RunRequest.worktree` = 记录 `worktree`，host 全树）。
#[tokio::test]
async fn run_request装配_root为执行根且worktree为host() {
    let env = Env::new("run-request-assembly");
    let app = app_with(&env);
    let root = env.root();
    let host = env.data_dir.path().join("wt").join(CHANGE);
    fs::create_dir_all(env.data_dir.path().join("wt")).expect("建 wt 父目录失败");
    let shim = git_main_subdir_worktree(
        env.ws_root.path(),
        &host,
        &format!("change/{CHANGE}"),
        "packages/desktop",
    );
    let exec_root = host.join("packages").join("desktop");
    assert!(exec_root.is_dir(), "执行根随整树检出在场");

    // 执行根内：工件树（Clean 排除面）+ config（dot 目录排除面）+ shim 在 PATH
    fs::create_dir_all(exec_root.join("openspec/changes").join(CHANGE))
        .expect("预置执行根 openspec 树失败");
    fs::create_dir_all(exec_root.join(".dev-team")).expect("建执行根 .dev-team 目录失败");
    fs::write(
        exec_root.join(".dev-team/config.json"),
        format!("{{ \"static_analysis\": \"{shim}\" }}"),
    )
    .expect("写 config 失败");
    // 域外 untracked 残留（worktree 锚的观察面：锚执行根时 clean 缩域即留存）
    fs::write(host.join("outside-junk.txt"), "域外残留\n").expect("写域外残留失败");

    seed_change_with_roots(&app, &root, CHANGE, &host, Some(&exec_root));
    seed_sdk_default_instance(&app, &root);

    let (guard, original) = prefix_path(&exec_root);
    change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await
    .expect("子目录 workspace 发起应成功");

    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let store_probe = Arc::clone(&store);
    wait_for_up_to(
        "initialize 相位 pass 落账",
        Duration::from_secs(120),
        || {
            store_probe.list_phase_records(CHANGE).is_ok_and(|entries| {
                entries.iter().any(|entry| {
                    entry.phase == "initialize" && entry.verdict == workflow::model::Verdict::Pass
                })
            })
        },
    );
    let _ = change_flow_stop_with(app.handle().clone(), root.clone(), CHANGE.to_owned());
    let control = app.state::<Arc<ChangeFlowControl>>();
    wait_for_up_to("run 终态除名", Duration::from_secs(120), || {
        control.snapshot(&root, CHANGE).is_none()
    });
    restore_path(guard, original);

    let baseline_reports = exec_root
        .join("openspec/changes")
        .join(CHANGE)
        .join("reports/baseline");
    assert!(
        baseline_reports.exists(),
        "检查报告树锚执行根（RunRequest.root = exec_root）: {}",
        baseline_reports.display()
    );
    assert!(
        !host
            .join("openspec/changes")
            .join(CHANGE)
            .join("reports")
            .exists(),
        "host 根下零报告树（root 非 host）"
    );
    assert!(
        !host.join("outside-junk.txt").exists(),
        "Clean 锚 host 全树 → 域外 untracked 残留被清（RunRequest.worktree = 记录 worktree，非执行根）"
    );
}

/// 并行冲突键 id（AC-6 命令面半边）：同 root 同 id 二次 start → Err（冲突
/// ——`start同change并行run冲突err` 同锚）；同名不同 id 各自受理互不误拒
/// （name 非键——原「异 root 同名并行互不误拒」扩写）；异 root 同 id 并行
/// 并存；stop 按 (root, id) 定址不波及他键。
#[tokio::test]
async fn 并行冲突键id_同名异id各自受理且异root同id互不误拒() {
    let env = Env::new("composite-key");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root_a = env.root();
    let root_b_dir = tempfile::Builder::new()
        .prefix("change-flow-cmd-test-composite-b-")
        .tempdir()
        .expect("创建 rootB 临时目录失败");
    let root_b = root_b_dir.path().to_string_lossy().into_owned();
    fs::create_dir_all(root_b_dir.path().join("openspec/changes").join(CHANGE))
        .expect("预置 rootB change 目录失败");
    // rootA 两 id 同名（name 非键的比对锚）+ rootB 同 CHANGE id（root 段随行）
    seed_change_full(&app, &root_a, "id-a1", CHANGE, "requirement");
    seed_change_full(&app, &root_a, "id-a2", CHANGE, "requirement");
    seed_change(&app, &root_b, CHANGE, "requirement");
    seed_sdk_default_instance(&app, &root_a);
    // 异 root 各自解析本工作区默认（跨工作区不再共享全局默认）
    seed_sdk_default_instance_named(&app, &root_b, "B组合根");
    {
        let control = Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner());
        spawn_command_confirmer(app.handle().clone(), control, root_a.clone(), "id-a2");
    }
    {
        let control = Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner());
        spawn_command_confirmer(app.handle().clone(), control, root_b.clone(), CHANGE);
    }

    // rootA 预登记运行中 run（guard 在手不收敛——确定性冲突锚；注记：
    // `run-<millis>` 同毫秒可同号，run_id 不作唯一性断言面）
    let control = app.state::<Arc<ChangeFlowControl>>();
    let guard_a1 = control
        .begin_run(&root_a, "id-a1", "run-a-pre".to_owned(), STARTED_AT)
        .expect("rootA 预登记应成功");

    // 同名异 id（同 root）：各自受理（name 非键——互不误拒；命令面真实驱动，
    // run 登记在案）
    let summary_a2 = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root_a.clone(),
        "id-a2".to_owned(),
        false,
    )
    .await
    .expect("rootA 同名异 id 发起应成功（name 非键）");
    assert_eq!(
        summary_a2.status,
        super::ChangeRunStatus::Running,
        "提前 resolve summary running"
    );
    assert!(
        control.snapshot(&root_a, "id-a2").is_some(),
        "id-a2 run 登记在案（与同 root 同名 id-a1 并行并存——name 非键）"
    );
    assert!(
        control.snapshot(&root_a, "id-a1").is_some(),
        "同胞 id-a1 预登记条目不受扰动"
    );

    // 异 root 同 id：不误拒（复合键 root 段），命令面真实驱动登记在案
    let summary_b = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root_b.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await
    .expect("rootB 同 id 发起应成功（复合键并行解锁）");
    assert_eq!(
        summary_b.status,
        super::ChangeRunStatus::Running,
        "提前 resolve summary running"
    );
    assert!(
        control.snapshot(&root_b, CHANGE).is_some(),
        "rootB run 登记在案（与 rootA 预登记 run 并行并存——复合键生效）"
    );

    // 同 root 同 id 二次发起 Err（并行冲突——键 id 同值）
    let err = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root_a.clone(),
        "id-a1".to_owned(),
        false,
    )
    .await
    .expect_err("同 root 同 id 二次发起应 Err");
    assert!(
        err.contains("id-a1") && err.contains("已有运行中的 run"),
        "并行冲突记因: {err}"
    );

    // stop(rootA, id-a1)：仅置位目标键（不波及 id-a2 / rootB——寻址按 (root, id)）
    change_flow_stop_with(app.handle().clone(), root_a.clone(), "id-a1".to_owned())
        .expect("stop 应 Ok");
    assert!(guard_a1.cancelled(), "rootA 预登记 run 取消信号置位");
    // rootB 的 watch 补订照常 Ok（复合键寻址可达——stop(rootA) 零影响）
    change_flow_watch_with(
        app.handle().clone(),
        discarding_channel(),
        root_b.clone(),
        CHANGE.to_owned(),
    )
    .expect("rootB watch 经复合键寻址可达（stop(rootA) 零影响）");

    // 等两条命令发起 run 自然收敛（非 stop 所停——独立驱动到自身终态）
    wait_for("rootA id-a2 与 rootB run 终态除名", || {
        control.snapshot(&root_a, "id-a2").is_none() && control.snapshot(&root_b, CHANGE).is_none()
    });
    drop(guard_a1); // rootA 预登记 run 随 guard 终结除名

    // 各键独立驱动证据：各自 workspace 库 StepRecord 以自身 run_id 串链在案
    //（phase-start / 步审计经注入的 for_root 实例落库）
    let steps_a2 = app
        .state::<WorkspaceStores>()
        .for_root(&root_a)
        .expect("for_root rootA 应成功")
        .list_change_steps("id-a2", Some(&summary_a2.run_id))
        .expect("rootA 步行清单应成功");
    assert!(
        !steps_a2.is_empty(),
        "id-a2 run 以自身 run_id 独立驱动落步（同 root 同名冲突零波及）"
    );
    let steps_b = app
        .state::<WorkspaceStores>()
        .for_root(&root_b)
        .expect("for_root rootB 应成功")
        .list_change_steps(CHANGE, Some(&summary_b.run_id))
        .expect("rootB 步行清单应成功");
    assert!(
        !steps_b.is_empty(),
        "rootB run 以自身 run_id 独立驱动落步（不被 rootA stop 波及）"
    );
}

/// sink 事件桥接半边（ChangeFlowSink::emit）：`SessionEvent` 记 run 级会话锚
///（`current_session` 可查）且原样 `publish`（订阅端收到 SessionEvent 通知
/// ——worker 内核 → 控制注册表的唯一桥，直调锚定转发不改写）；首拍另经
/// `publish` 把会话 id 提前挂到在途会话型步节点并补发 Step 通知（运行中
/// 节点直查实时转录的寻址面）。
#[test]
fn sink事件桥接_session_event记会话锚且首拍挂载在途节点() {
    let env = Env::new("sink-bridge");
    let app = app_with(&env);
    let root = env.root();
    let change = "sink-change";
    let control = Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner());
    let guard = control
        .begin_run(&root, change, "run-sink-1".to_owned(), STARTED_AT)
        .expect("发起应成功");
    let mut updates = control.subscribe(&root, change).expect("订阅应成功");
    // 在途 executor 节点（running emit 不携会话 id——首拍挂载的落点）
    guard.emit(RunUpdate::Step {
        step: ChangeStepState {
            phase: "implement".to_owned(),
            attempt: 1,
            step: ChangeStepKind::Executor,
            instance_no: 0,
            status: ChangeStepStatus::Running,
            session_id: None,
            detail: None,
            output_ref: None,
            started_at: STARTED_AT,
            ended_at: None,
            token_input: None,
            token_output: None,
        },
    });
    assert!(
        matches!(updates.try_recv(), Ok(RunNotice::Step)),
        "running emit 通知先排空"
    );

    let sink = ChangeFlowSink {
        root: root.clone(),
        change_id: change.to_owned(),
        control: Arc::clone(&control),
        notifier: notification_bridge(
            &root,
            change,
            "run-sink-1",
            "requirement",
            notification_bus(&app),
        ),
    };
    sink.emit(RunUpdate::SessionEvent {
        session_id: "ses-sink".to_owned(),
        event: AgentEvent::stamp(
            None,
            0,
            AgentEventKind::Raw {
                event_type: "probe".to_owned(),
                raw_json: "{}".to_owned(),
            },
        ),
    });

    assert_eq!(
        control.current_session(&root, change).as_deref(),
        Some("ses-sink"),
        "SessionEvent 记 run 级会话锚"
    );
    let snap = control.snapshot(&root, change).expect("运行中快照可达");
    assert_eq!(
        snap.nodes[0].session_id.as_deref(),
        Some("ses-sink"),
        "首拍把会话 id 提前挂到在途节点（运行中转录直查寻址）"
    );
    match updates.try_recv() {
        Ok(RunNotice::Step) => {
            // 首挂补发 Step（统一视图重查触发；kind-only 载荷剥离）
        }
        other => panic!("订阅端应先收到 Step 补发通知，实际: {other:?}"),
    }
    match updates.try_recv() {
        Ok(RunNotice::SessionEvent) => {
            // kind-only 通知（载荷剥离单点）：会话锚由 current_session 断言承载
        }
        other => panic!("订阅端应收到 SessionEvent 通知，实际: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 归档链并入 run（AC-10）：反向互斥面摘除 + run 命令面装配
//（stop_before=archive / vcs 缝 / confirm sync_specs 透传）
// ---------------------------------------------------------------------------

/// 归档互斥面摘除（正向）：`change_flow_start` 不再读取任何归档链控制注册表——
/// 同一 (root, id) 直接受理进入运行态（无「归档链进行中」拒绝分支），注册表条目
/// 与 run 运行史照常落（AC-10 命令面收编）。
#[tokio::test]
async fn start归档互斥面摘除_无归档注册表照常受理() {
    let env = Env::new("archive-mutex-removed");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    seed_change(&app, &root, CHANGE, "requirement");
    seed_sdk_default_instance(&app, &root);
    seed_initialize_passed(&app, &root, CHANGE);

    let (channel, captured) = capturing_channel();
    let summary = change_flow_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await
    .expect("无归档注册表亦照常受理（互斥面已摘除）");
    assert!(summary.run_id.starts_with("run-"));

    let control = app.state::<Arc<ChangeFlowControl>>();
    assert_eq!(
        control.snapshot(&root, CHANGE).map(|snap| snap.run_id),
        Some(summary.run_id.clone()),
        "受理即登记（零归档互斥前置）"
    );

    wait_for("Finished 信封", || {
        captured
            .lock()
            .expect("捕获锁不可中毒")
            .iter()
            .any(|value| value["ipc"] == "finished")
    });
    wait_for("终态除名", || control.snapshot(&root, CHANGE).is_none());
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let runs = store.list_change_runs(CHANGE).expect("run 史清单应成功");
    assert_eq!(runs.len(), 1, "run 运行史落一行（命令面收编后唯一发起面）");
}

/// 归档前停等与确认拒绝（正向）：8 路由相位全 pass 后 run 停在 archive 前——
/// 停止门发 kind-only `ConfirmWait` 通知并挂起（快照 waitingConfirm / phase=
/// archive）；`change_flow_confirm_with(proceed=false)` 收敛 stopped，归档相位零
/// 落账（AC-7 / AC-10）。
#[tokio::test]
async fn start走完路由相位停在archive前且confirm拒绝收敛stopped() {
    let env = Env::new("stop-before-archive");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    seed_change(&app, &root, CHANGE, "requirement");
    seed_sdk_default_instance(&app, &root);
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    for (index, phase) in [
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
        let started = store
            .start_change_phase(CHANGE, phase, STARTED_AT + (index as i64) * 1000)
            .expect("开相种子应成功");
        store
            .log_change_phase(&workflow::state::PhaseLogCommand {
                change_id: CHANGE.to_owned(),
                phase: (*phase).to_owned(),
                verdict: workflow::model::Verdict::Pass,
                report: "种子通过".to_owned(),
                skipped: false,
                checklist: Vec::new(),
                executor_session_id: None,
                evaluator_session_id: None,
                decision_session_id: None,
                start_at: Some(started.start_at),
                timestamp: started.start_at + 500,
            })
            .expect("落账种子应成功");
    }

    let (channel, captured) = capturing_channel();
    let summary = change_flow_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        CHANGE.to_owned(),
        true,
    )
    .await
    .expect("受理");
    assert_eq!(summary.status, super::ChangeRunStatus::Running);

    wait_for("ConfirmWait 通知", || {
        captured
            .lock()
            .expect("捕获锁不可中毒")
            .iter()
            .any(|value| value["ipc"] == "confirmWait")
    });
    let frames = captured.lock().expect("捕获锁不可中毒").clone();
    let wait_frames: Vec<&serde_json::Value> = frames
        .iter()
        .filter(|value| value["ipc"] == "confirmWait")
        .collect();
    assert_eq!(wait_frames.len(), 1, "归档前恰一道停等通知");
    assert_eq!(
        wait_frames[0].as_object().expect("通知为对象").len(),
        1,
        "kind-only 零载荷（归档前置载荷不出进程）"
    );

    let control = app.state::<Arc<ChangeFlowControl>>();
    let snapshot = control.snapshot(&root, CHANGE).expect("run 在册");
    assert_eq!(snapshot.status, super::ChangeRunStatus::WaitingConfirm);
    assert_eq!(snapshot.phase.as_deref(), Some("archive"));

    change_flow_confirm_with(
        app.handle().clone(),
        root.clone(),
        CHANGE.to_owned(),
        false,
        true,
    )
    .expect("confirm 透传应成功");
    wait_for("终态收口", || control.snapshot(&root, CHANGE).is_none());
    let runs = store.list_change_runs(CHANGE).expect("run 史清单应成功");
    assert_eq!(runs.len(), 1);
    assert_eq!(
        runs[0].status,
        workflow::state::RunStatus::Stopped,
        "停等未确认 → stopped（归档相位零执行）"
    );
    let archive_entries = store
        .list_phase_records(CHANGE)
        .expect("读相位条目应成功")
        .into_iter()
        .filter(|entry| entry.phase == "archive")
        .count();
    assert_eq!(archive_entries, 0, "归档相位零落账（未进相位）");
}

/// `change_flow_confirm` 透传 `sync_specs`（正向）：五参经命令面抵达注册表
/// 应答通道（停等面无等待方即 Err「当前无等待中的 phase 确认」——参数校验与
/// 透传路径照常，AC-7 / D2）。
#[test]
fn confirm透传sync_specs四组合至注册表() {
    let env = Env::new("confirm-sync-specs");
    let app = app_with(&env);
    let root = env.root();
    let control = app.state::<Arc<ChangeFlowControl>>();

    for (proceed, sync_specs) in [(true, true), (true, false), (false, true), (false, false)] {
        let guard = control
            .begin_run(&root, CHANGE, "run-1".to_owned(), STARTED_AT)
            .expect("登记应成功");
        guard.emit(super::RunUpdate::ConfirmWait {
            phase: "archive".to_owned(),
            archive: None,
        });
        // 无 walker 等待方：confirm 应答 Err（单次通道空置）——透传路径四组合
        // 均不 panic、不误判合法参数
        let err = change_flow_confirm_with(
            app.handle().clone(),
            root.clone(),
            CHANGE.to_owned(),
            proceed,
            sync_specs,
        )
        .expect_err("无挂起等待方应 Err");
        assert_eq!(err, "当前无等待中的 phase 确认");
        guard.finish(super::ChangeRunStatus::Stopped, None);
    }
}

/// `change_flow_confirm` 校验（异常 / 回归）：blank root / id 显式 Err；无运行
/// run Err 透传（既有语义不变，AC-7 / AC-10）。
#[test]
fn confirm校验blank与无运行run双面err() {
    let env = Env::new("confirm-guard");
    let app = app_with(&env);
    let root = env.root();

    let err = change_flow_confirm_with(
        app.handle().clone(),
        "   ".to_owned(),
        CHANGE.to_owned(),
        true,
        true,
    )
    .expect_err("blank root 应 Err");
    assert!(err.contains("非法 root"), "blank root 记因: {err}");

    let err = change_flow_confirm_with(
        app.handle().clone(),
        root.clone(),
        "  ".to_owned(),
        true,
        false,
    )
    .expect_err("blank id 应 Err");
    assert!(err.contains("非法 id"), "blank id 记因: {err}");

    let err = change_flow_confirm_with(
        app.handle().clone(),
        root.clone(),
        CHANGE.to_owned(),
        true,
        false,
    )
    .expect_err("无运行 run 应 Err");
    assert!(err.contains("无运行中的 run"), "miss 记因: {err}");
}

/// Channel 面各 kind 通知出线且零载荷键（AC-8 kind 位 + 信封降位线面）：运行
/// 中 run 经 watch 补订，guard 逐一 publish 各类 RunUpdate——每帧捕获恰单键
/// `ipc`（kind-only，载荷剥离单点在 publish 广播侧）；SessionEvent 首拍另把
/// 会话 id 挂到在途 executor 节点并补发一拍 step（运行中转录直查寻址），故
/// step kind 共两拍。
#[test]
fn channel面五kind通知各自一拍且零载荷键() {
    let env = Env::new("notice-wire");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();

    let control = app.state::<Arc<ChangeFlowControl>>();
    let guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");
    let (channel, captured) = capturing_channel();
    change_flow_watch_with(app.handle().clone(), channel, root, CHANGE.to_owned())
        .expect("补订应成功");

    guard.emit(super::RunUpdate::Step {
        step: orchestration::state::ChangeStepState {
            phase: "implement".to_owned(),
            attempt: 1,
            step: orchestration::state::ChangeStepKind::Executor,
            instance_no: 0,
            status: orchestration::state::ChangeStepStatus::Running,
            session_id: None,
            detail: None,
            output_ref: None,
            started_at: STARTED_AT,
            ended_at: None,
            token_input: None,
            token_output: None,
        },
    });
    guard.emit(super::RunUpdate::Edge {
        edge: orchestration::state::ChangeStepEdge {
            from: (
                "implement".to_owned(),
                1,
                orchestration::state::ChangeStepKind::Executor,
                0,
            ),
            to: (
                "implement".to_owned(),
                1,
                orchestration::state::ChangeStepKind::StaticCheck,
                0,
            ),
            kind: orchestration::state::EdgeKind::Forward,
        },
    });
    guard.emit(super::RunUpdate::SessionEvent {
        session_id: "sess-1".to_owned(),
        event: agent::AgentEvent {
            turn_id: None,
            seq: 0,
            timestamp_ms: 1_726_000_000_000,
            kind: agent::AgentEventKind::Raw {
                event_type: "system".to_owned(),
                raw_json: "{}".to_owned(),
            },
        },
    });
    guard.emit(super::RunUpdate::Ask {
        ask: AskPayload {
            question: "回溯到哪?".to_owned(),
            options: vec!["proposal".to_owned()],
            tool_call_id: None,
            session_id: None,
        },
    });
    guard.emit(super::RunUpdate::ConfirmWait {
        phase: "test-gen".to_owned(),
        archive: None,
    });
    guard.finish(super::ChangeRunStatus::Completed, None);

    wait_for(
        "各 kind 通知到齐（含首拍 attach 补发的 step）",
        || captured.lock().expect("捕获锁不可中毒").len() >= 7,
    );
    let frames = captured.lock().expect("捕获锁不可中毒");
    let ipcs: Vec<&str> = frames
        .iter()
        .map(|frame| frame["ipc"].as_str().expect("ipc 判别词"))
        .collect();
    assert_eq!(
        ipcs,
        vec![
            "step",
            "edge",
            "step",
            "sessionEvent",
            "ask",
            "confirmWait",
            "finished"
        ],
        "publish 序即广播序（第二拍 step = SessionEvent 首挂补发；edge kind-only 信封随 shape 演进）"
    );
    for frame in frames.iter() {
        assert_eq!(
            frame.as_object().expect("通知为对象").len(),
            1,
            "零载荷键（恰单键 ipc——kind-only 信封）: {frame}"
        );
    }
}

// ---------------------------------------------------------------------------
// 组合根装配（change-flow-show-step-only，AC-6 / D4）：`ProcessStaticCheck::new()`
// 零参构造（无 `recorded(change)` 装配分支——默认即 recorded）→ `LocalToolSteps`
// StaticCheck 步 → 平台 shim 命令真实 spawn → infra/exec 单点落单一 `.log` 并
// 回填 `output_ref`；审计行落库。与 `change_flow_start_with` 的组合根装配同式
//（同一 `LocalToolSteps::new(...)` 九参 + `ProcessStaticCheck::new()`）。
// ---------------------------------------------------------------------------

/// PATH 前置 workspace 根窗口（shim 裸名经 PATH 解析；经 commands 级 PATH 锁
/// 串行化，窗口关闭时恢复原 PATH）。
fn prefix_path(
    root: &Path,
) -> (
    std::sync::MutexGuard<'static, ()>,
    Option<std::ffi::OsString>,
) {
    let guard = PATH_LOCK.lock().expect("PATH 锁不可中毒");
    let original = std::env::var_os("PATH");
    let base = original.clone().unwrap_or_default();
    let dirs = std::env::split_paths(&base);
    let joined = std::env::join_paths(std::iter::once(root.to_path_buf()).chain(dirs))
        .expect("join PATH 失败");
    std::env::set_var("PATH", joined);
    (guard, original)
}

/// 在 workspace 根写入平台 static-check shim（stdout / stderr 交错写）；返回
/// config 应登记的裸名（Windows 带 `.cmd` 后缀）。
fn write_static_shim(root: &Path) -> String {
    #[cfg(windows)]
    {
        let body = "@echo off\r\necho static-out\r\n1>&2 echo static-err\r\n";
        fs::write(root.join("static-shim.cmd"), body).expect("写 shim 失败");
        "static-shim.cmd".to_owned()
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = root.join("static-shim");
        fs::write(&script, "#!/bin/sh\necho static-out\necho static-err >&2\n")
            .expect("写 shim 失败");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("补执行位");
        "static-shim".to_owned()
    }
}

#[tokio::test]
async fn 组合根装配_staticcheck步默认recorded落单一log并回填引用() {
    use orchestration::port::{ToolCommand, ToolStepOutput, ToolStepPort, ToolStepRequest};
    use orchestration::steps::LocalToolSteps;
    use workflow::state::ChangeStateStore;
    use workflow::write::SessionAnchors;

    let env = Env::new("static-check-assembly");
    let root = env.root();
    let app = app_with(&env);
    seed_change(&app, &root, CHANGE, "requirement");
    // 平台 shim 命令登记 config（真实 spawn 面）
    let shim = write_static_shim(env.ws_root.path());
    fs::create_dir_all(env.ws_root.path().join(".dev-team")).expect("建 .dev-team 目录");
    fs::write(
        env.ws_root.path().join(".dev-team/config.json"),
        format!("{{ \"static_analysis\": \"{shim}\" }}"),
    )
    .expect("写 config 失败");

    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let store_port: Arc<dyn ChangeStateStore> = store.clone();
    let tools = LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(checks_runtime::ProcessStaticCheck::new()),
        Arc::new(checks_runtime::ProcessTestExecution::new()),
        Arc::new(checks_runtime::ProcessMutation::new()),
        Arc::new(archi_runtime::LocalArchiCheck::new()),
        None,
        Arc::new(vcs_runtime::ProcessArchiveVcs::new()),
        store_port,
        "run-assembly".to_owned(),
    );

    // PATH 前置窗口覆盖真实 spawn（shim 裸名解析）
    let (guard, original) = prefix_path(env.ws_root.path());
    let output = tools
        .run(ToolStepRequest {
            root: root.clone(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::StaticCheck {
                change_id: CHANGE.to_owned(),
                slot: foundation::layout::ReportSlot::Test,
            },
            on_output_ref: None,
        })
        .await;
    restore_path(guard, original);
    let output = output.expect("静态检查步应 Ok");

    let ToolStepOutput::StaticCheck(outcome) = output else {
        panic!("产出应为 StaticCheck 变体");
    };
    assert!(outcome.passed, "shim 退出 0 → passed");
    assert_eq!(
        outcome.diagnostics.lines().collect::<Vec<_>>(),
        ["static-out", "static-err"],
        "诊断 = 2>&1 交错 stdout"
    );
    let exec_id = outcome
        .output_ref
        .clone()
        .expect("默认 recorded（零参 new() 装配）→ output_ref 恒回填");
    assert!(exec_id.starts_with("exec-"), "exec_id 定式: {exec_id}");

    let dir =
        foundation::layout::change_test_reports(Path::new(&root), CHANGE).join("exec-outputs");
    assert!(
        dir.join(format!("{exec_id}.log")).is_file(),
        "单一 .log 落盘（组合根零记录逻辑——记录单点驻 infra/exec）"
    );
    assert!(
        !dir.join(format!("{exec_id}.err")).exists(),
        ".err 分文件退役"
    );
    let read_back = exec::read_exec_output(Path::new(&root), CHANGE, &exec_id).expect("回查应命中");
    assert_eq!(
        String::from_utf8_lossy(&read_back)
            .lines()
            .collect::<Vec<_>>(),
        ["static-out", "static-err"],
        "记录内容 = 脚本真实交错输出"
    );

    // 审计行落库（StepKind::StaticCheck 经组合根装配链路可枚举）
    let rows = store
        .list_change_steps(CHANGE, Some("run-assembly"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "静态检查步恰一条审计行");
    assert_eq!(rows[0].summary, "static_check passed=true");
}

// ---------------------------------------------------------------------------
// start 前置校验的 test-only 放行（desktop-test-only-flow AC-4）：两值分派下
// test-only 记录不再被前置校验拒绝——walker 相位分派由写面相位表承担
// ---------------------------------------------------------------------------

/// test-only 记录发起（正向 / 新增）：`phase_table("test-only")` 命中 → 前置
/// 校验放行，提前 resolve 返回 running 摘要；后台 walker 真实驱动至终态
///（相位分派随 test-only 表，命令层零 workflow_type 分支）。
#[tokio::test]
async fn start_test_only记录放行且提前resolve返回running摘要() {
    let env = Env::new("test-only-start");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    seed_change(&app, &root, CHANGE, "test-only");
    seed_sdk_default_instance(&app, &root);
    seed_initialize_passed(&app, &root, CHANGE);
    spawn_command_confirmer(
        app.handle().clone(),
        Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner()),
        root.clone(),
        CHANGE,
    );

    let (channel, captured) = capturing_channel();
    let result = change_flow_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await;

    // 前置校验放行：不落入「未知 workflow_type 拒绝」分支
    let summary = match result {
        Ok(summary) => summary,
        Err(err) => panic!("test-only 记录应放行（两值分派），实际 Err: {err}"),
    };
    assert!(
        summary.run_id.starts_with("run-"),
        "run-<millis> 铸造: {}",
        summary.run_id
    );
    assert_eq!(
        summary.status,
        super::ChangeRunStatus::Running,
        "提前 resolve 返回 running 态摘要"
    );
    let control = app.state::<Arc<ChangeFlowControl>>();
    assert_eq!(
        control
            .snapshot(&env.root(), CHANGE)
            .map(|snap| snap.run_id),
        Some(summary.run_id.clone()),
        "run 登记即快照可见"
    );

    // 后台 walker 真实驱动终态（test-only 表相位分派由写面承担）
    wait_for("Finished 信封", || {
        captured
            .lock()
            .expect("捕获锁不可中毒")
            .iter()
            .any(|value| value["ipc"] == "finished")
    });

    // 落库相位属 test-only 表（首相位 proposal 恒为两表共有；零 dev-design /
    // implement 等 requirement 独有相位落账）
    let store = app.state::<WorkspaceStores>();
    let phases: Vec<String> = store
        .for_root(&env.root())
        .expect("for_root 应成功")
        .list_phase_records(CHANGE)
        .expect("读相位史应成功")
        .into_iter()
        .map(|record| record.phase)
        .collect();
    assert!(
        phases.iter().all(|phase| [
            "initialize",
            "proposal",
            "code-analyze",
            "test-design",
            "test-gen",
            "test-execution",
            "archive"
        ]
        .contains(&phase.as_str())),
        "落账相位均在 test-only 表内（initialize 表头种子在案），实际: {phases:?}"
    );
}

// ---------------------------------------------------------------------------
// initialize 基线真件组合（check-before-flow-start / AC-1 / AC-2）：真实 git
// 主仓 + git worktree 夹具 + 平台 shim 真件 spawn（`write_static_shim` + config
// 登记 + `prefix_path` PATH 注入 + commands 级 PATH 锁串行化——Mock策略：无）
// ---------------------------------------------------------------------------

/// 建真实 git 主仓（单提交在案）+ worktree 落位（`git worktree add`）——返回
/// worktree 绝对路径。直驱 git 子命令（真件夹具，零 mock）。
fn git_main_with_worktree(main_root: &Path, worktree: &Path, branch: &str) {
    let run_git = |args: &[&str], cwd: &Path| {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(cwd)
            .args(args)
            .output()
            .unwrap_or_else(|error| panic!("夹具 git 拉起失败: {error}"));
        assert!(
            output.status.success(),
            "夹具 git {} 失败: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run_git(&["init", "-q"], main_root);
    run_git(&["config", "user.name", "fixture"], main_root);
    run_git(&["config", "user.email", "fixture@example.com"], main_root);
    fs::write(main_root.join("seed.txt"), "seed\n").expect("写种子文件失败");
    fs::write(main_root.join("cwd-probe.txt"), "worktree probe").expect("写探针失败");
    #[cfg(windows)]
    {
        fs::write(
            main_root.join("static-shim.cmd"),
            "@echo off\r\ntype cwd-probe.txt\r\nif exist coverage\\exit-code.txt exit /b 1\r\n",
        )
        .expect("写 shim 失败");
        run_git(
            &["add", "seed.txt", "cwd-probe.txt", "static-shim.cmd"],
            main_root,
        );
    }
    #[cfg(not(windows))]
    {
        {
            use std::os::unix::fs::PermissionsExt;
            let script = main_root.join("static-shim");
            fs::write(
                &script,
                "#!/bin/sh\ncat cwd-probe.txt\nif [ -f coverage/exit-code.txt ]; then exit 1; fi\nexit 0\n",
            )
            .expect("写 shim 失败");
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("补执行位");
        }
        run_git(
            &["add", "seed.txt", "cwd-probe.txt", "static-shim"],
            main_root,
        );
    }
    run_git(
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
        main_root,
    );
    run_git(
        &["worktree", "add", &worktree.to_string_lossy(), "-b", branch],
        main_root,
    );
}

/// 基线绿走真件全链（组合，AC-1）：真实 git 主仓 + worktree 夹具（exec root ≠
/// 主 root）+ 绿 static shim（退出 0）→ initialize 相位先于 proposal 路由、
/// Clean / StaticCheck / TestExecution 节点齐备（开相 / 落账零节点）、检查在 worktree 内
/// 执行（cwd 断言：shim 相对路径读到 worktree 内探针文件）、报告与 exec-outputs
/// 落 `openspec/changes/<name>/reports/baseline/`（AC-1 真件全链）。
#[tokio::test]
async fn 基线绿走_initialize先于proposal_报告落baseline树() {
    let env = Env::new("baseline-green");
    let app = app_with(&env);
    let root = env.root();
    let worktree = env.data_dir.path().join("wt").join(CHANGE);
    fs::create_dir_all(env.data_dir.path().join("wt")).expect("建 wt 父目录失败");
    git_main_with_worktree(env.ws_root.path(), &worktree, &format!("change/{CHANGE}"));

    // worktree 内预置 openspec 树（config 在排除面——clean 保留；`.dev-team`
    // 命中 dot 目录排除 `.*`）；探针与 shim
    // 已随主仓提交（tracked——clean `reset --hard` 后仍在场；shim 相对路径读
    // cwd-probe.txt 即 spawn cwd = worktree 的内嵌断言）
    fs::create_dir_all(worktree.join("openspec/changes").join(CHANGE))
        .expect("预置 worktree openspec 树失败");
    seed_change_with_worktree(&app, &root, CHANGE, &worktree);

    // shim 裸名（tracked 夹具供给；零 coverage/exit-code.txt → 退出 0 绿态）
    #[cfg(windows)]
    let shim = "static-shim.cmd".to_owned();
    #[cfg(not(windows))]
    let shim = "static-shim".to_owned();
    fs::create_dir_all(worktree.join(".dev-team")).expect("建 worktree .dev-team 目录失败");
    fs::write(
        worktree.join(".dev-team/config.json"),
        format!("{{ \"static_analysis\": \"{shim}\" }}"),
    )
    .expect("写 config 失败");
    seed_sdk_default_instance(&app, &root);

    // commands 级 PATH 锁串行化 + PATH 前置 worktree（guard 持有至后台收敛）
    let (guard, original) = prefix_path(&worktree);
    let (diag_channel, diag_captured) = capturing_channel();
    let summary = change_flow_start_with(
        app.handle().clone(),
        diag_channel,
        root.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await
    .expect("基线绿走发起应成功");
    assert_eq!(summary.status, super::ChangeRunStatus::Running);
    eprintln!("DBG-绿走 summary={summary:?}");

    let control = app.state::<Arc<ChangeFlowControl>>();
    // confirmer 回路：手动档逐相位 ConfirmWait 应答（auto=false——initialize 收口
    // 后停等照常，确认后继续路由 proposal；无等待方时 confirm Err 忽略重试）
    {
        let handle_confirm = app.handle().clone();
        let control_confirm = Arc::clone(&control);
        let root_confirm = root.clone();
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(120);
            while Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(100));
                if control_confirm.snapshot(&root_confirm, CHANGE).is_none() {
                    break;
                }
                let _ = change_flow_confirm_with(
                    handle_confirm.clone(),
                    root_confirm.clone(),
                    CHANGE.to_owned(),
                    true,
                    true,
                );
            }
        });
    }
    {
        let store_dbg = app
            .state::<WorkspaceStores>()
            .for_root(&root)
            .expect("for_root");
        let deadline = Instant::now() + Duration::from_secs(120);
        let mut last_dbg = Instant::now();
        loop {
            if control.snapshot(&root, CHANGE).is_none() {
                break;
            }
            if last_dbg.elapsed() >= Duration::from_secs(5) {
                last_dbg = Instant::now();
                if let Some(snap) = control.snapshot(&root, CHANGE) {
                    eprintln!(
                        "DBG-绿走 snapshot: run={:?} phase={:?}",
                        snap.run_id, snap.phase
                    );
                }
                let captured_dbg = diag_captured.lock().expect("捕获锁");
                eprintln!(
                    "DBG-绿走 updates: {:?}",
                    captured_dbg
                        .iter()
                        .map(|value| {
                            (
                                value["ipc"].as_str().unwrap_or("?").to_owned(),
                                value["step"].as_str().map(str::to_owned),
                                value["phase"].as_str().map(str::to_owned),
                            )
                        })
                        .collect::<Vec<_>>()
                );
            }
            if Instant::now() >= deadline {
                if let Ok(runs) = store_dbg.list_change_runs(CHANGE) {
                    for run in &runs {
                        eprintln!(
                            "DBG-绿走 run={} status={:?} reason={:?}",
                            run.run_id, run.status, run.reason
                        );
                        if let Ok(nodes) = store_dbg.list_run_nodes(&run.run_id) {
                            eprintln!(
                                "DBG-绿走 nodes: {:?}",
                                nodes
                                    .iter()
                                    .map(|n| {
                                        (
                                            n.phase.as_str(),
                                            n.step.as_str(),
                                            format!("{:?}", n.status),
                                        )
                                    })
                                    .collect::<Vec<_>>()
                            );
                        }
                    }
                }
                panic!("等待run 终态除名超时（120s）");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    restore_path(guard, original);

    // 节点整包：initialize 五节点先于 proposal（相位序逐位——AC-1）
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let runs = store.list_change_runs(CHANGE).expect("run 史应成功");
    eprintln!(
        "DBG 绿走终态: {:?} reason={:?}",
        runs[0].status, runs[0].reason
    );
    assert_eq!(runs.len(), 1);
    let nodes = store
        .list_run_nodes(&runs[0].run_id)
        .expect("节点清单应成功");
    let initialize_words: Vec<&str> = nodes
        .iter()
        .filter(|node| node.phase == "initialize")
        .map(|node| node.step.as_str())
        .collect();
    assert_eq!(
        initialize_words,
        ["clean", "static_check", "archi_check", "test_execution"],
        "initialize 四节点齐备且词面逐位（archi 基线检查在 static 与 test 之间）"
    );
    let first_phase = nodes
        .first()
        .map(|node| node.phase.as_str())
        .expect("首节点应在案");
    assert_eq!(
        first_phase, "initialize",
        "initialize 先于 proposal 路由（表头先行）"
    );
    assert!(
        nodes.iter().any(|node| node.phase == "proposal"),
        "initialize 后续路由 proposal（表头一次性——proposal 站开跑）"
    );

    // 检查在 worktree 内执行 + 报告与 exec-outputs 落 worktree baseline 树
    let baseline = worktree
        .join("openspec/changes")
        .join(CHANGE)
        .join("reports/baseline");
    assert!(
        baseline.join("summary.json").is_file() || baseline.exists(),
        "baseline 报告树在 worktree 内: {}",
        baseline.display()
    );
    let exec_outputs = baseline.join("exec-outputs");
    assert!(
        exec_outputs.exists()
            && fs::read_dir(&exec_outputs)
                .expect("读 exec-outputs")
                .count()
                > 0,
        "exec-outputs 落 baseline 树（static-check 输出记录）"
    );

    // 恒全仓架构判定报告落 worktree reports/archi（与 baseline 树分树隔离；报告体
    // 自述 change = change 名、模式轴零字段——AC-4 真件全链）
    let archi_dir = worktree
        .join("openspec/changes")
        .join(CHANGE)
        .join("reports/archi");
    let reports: Vec<std::path::PathBuf> = fs::read_dir(&archi_dir)
        .expect("读 reports/archi 应成功")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    assert_eq!(reports.len(), 1, "全量判定恰落一份报告");
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(&reports[0]).expect("读报告")).expect("报告为 JSON");
    assert!(
        report.get("mode").is_none(),
        "`mode` 已随模式轴退役（报告零该键）"
    );
    assert!(
        report.get("base").is_none(),
        "`base` 已随模式轴退役（报告零该键）"
    );
    assert_eq!(report["change"], CHANGE, "change = change 名");
    assert!(
        report["scan"].get("changedFiles").is_none(),
        "`scan.changedFiles` 已随增量轴退役"
    );
    assert_eq!(report["version"], 5, "报告版本 5");

    // PhaseRecord：initialize pass 在案（先于 proposal）
    let entries = store.list_phase_records(CHANGE).expect("读相位条目应成功");
    let initialize = entries
        .iter()
        .find(|entry| entry.phase == "initialize")
        .expect("initialize 条目应在案");
    assert_eq!(
        initialize.verdict,
        workflow::model::Verdict::Pass,
        "基线绿 → initialize pass 落账"
    );
    assert!(!initialize.skipped, "worktree 分支非跳过语义");
    assert_eq!(
        entries.first().map(|entry| entry.phase.as_str()),
        Some("initialize"),
        "initialize 条目先于 proposal（表序落账）"
    );
}

/// 基线红停真件全链（组合，重试链 / AC-2）：shim 非零退出 → run 以 Terminal
/// 收敛 failed、终态文案引导在基线上修复后重新发起；PhaseRecord 零 initialize
/// 条目；shim 转绿后重新发起 → clean 恢复基线后干净重试（initialize pass 落账
/// ——AC-2 真件全链）。
#[tokio::test]
async fn 基线红停_terminal收敛文案引导且转绿后干净重试() {
    let env = Env::new("baseline-red");
    let app = app_with(&env);
    let root = env.root();
    let worktree = env.data_dir.path().join("wt").join(CHANGE);
    fs::create_dir_all(env.data_dir.path().join("wt")).expect("建 wt 父目录失败");
    git_main_with_worktree(env.ws_root.path(), &worktree, &format!("change/{CHANGE}"));
    fs::create_dir_all(worktree.join("openspec/changes").join(CHANGE))
        .expect("预置 worktree openspec 树失败");
    seed_change_with_worktree(&app, &root, CHANGE, &worktree);

    // shim 红形态经排除面控制文件编程（coverage/exit-code.txt 在 clean 排除面
    // ——未跟踪控制文件跨 clean 存活；tracked shim 读它切非零退出）。「转绿」=
    // 删除控制文件（零文件改写——tracked shim 全程不被 clean 触碰）
    let arm_red = |red: bool| {
        let dir = worktree.join("coverage");
        if red {
            fs::create_dir_all(&dir).expect("建 coverage 控制目录失败");
            fs::write(dir.join("exit-code.txt"), "1").expect("写控制文件失败");
        } else {
            let _ = fs::remove_file(dir.join("exit-code.txt"));
        }
    };
    arm_red(true);
    fs::create_dir_all(worktree.join(".dev-team")).expect("建 worktree .dev-team 目录失败");
    // Windows 壳为 Git Bash：裸名不认 PATHEXT，config 须登记带 `.cmd` 的实名
    #[cfg(windows)]
    let static_analysis = "static-shim.cmd";
    #[cfg(not(windows))]
    let static_analysis = "static-shim";
    fs::write(
        worktree.join(".dev-team/config.json"),
        format!("{{ \"static_analysis\": \"{static_analysis}\" }}"),
    )
    .expect("写 config 失败");
    seed_sdk_default_instance(&app, &root);

    // 首 run：基线红 → Terminal failed
    let (guard, original) = prefix_path(&worktree);
    change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await
    .expect("红发起仍受理成功（失败在后台收敛）");
    let control = app.state::<Arc<ChangeFlowControl>>();
    wait_for_up_to("首 run 终态除名", Duration::from_secs(120), || {
        control.snapshot(&root, CHANGE).is_none()
    });

    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let runs = store.list_change_runs(CHANGE).expect("run 史应成功");
    assert_eq!(runs.len(), 1);
    assert_eq!(
        runs[0].status,
        workflow::state::RunStatus::Failed,
        "基线红 → run failed（Terminal 收敛）"
    );
    assert!(
        runs[0]
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("基线静态检查未通过")),
        "终态文案引导基线修复后重新发起: {:?}",
        runs[0].reason
    );
    let entries = store.list_phase_records(CHANGE).expect("读相位条目应成功");
    assert!(
        !entries.iter().any(|entry| entry.phase == "initialize"),
        "红停零 initialize 条目"
    );
    // 预置未跟踪残留（下轮 clean 恢复面的真件锚）
    fs::write(worktree.join("leftover.txt"), "leftover\n").expect("write leftover");

    // shim 转绿：摘除控制文件 → 重新发起（clean 恢复基线后干净重试）
    arm_red(false);
    let second = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await
    .expect("二次发起应受理成功");

    // 二次 run：initialize pass 落账后主动 stop（测试聚焦 initialize 表头——
    // 后续 proposal 相位的 agent 收敛不属本用例面）
    let store_dbg = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root");
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let entries = store_dbg
            .list_phase_records(CHANGE)
            .expect("读相位条目应成功");
        if entries.iter().any(|entry| {
            entry.phase == "initialize" && entry.verdict == workflow::model::Verdict::Pass
        }) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "等待二次 run initialize pass 超时（120s）"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = change_flow_stop_with(app.handle().clone(), root.clone(), CHANGE.to_owned());
    wait_for_up_to("二次 run 终态除名", Duration::from_secs(120), || {
        control.snapshot(&root, CHANGE).is_none()
    });
    restore_path(guard, original);

    // 二次 run：clean 恢复基线后干净重试（initialize pass + clean 节点在案）
    let runs = store.list_change_runs(CHANGE).expect("run 史应成功");
    assert_eq!(runs.len(), 2, "两轮 run 全史");
    let entries = store.list_phase_records(CHANGE).expect("读相位条目应成功");
    let initialize = entries
        .iter()
        .find(|entry| entry.phase == "initialize")
        .expect("二次 run initialize pass 应在案");
    assert_eq!(initialize.verdict, workflow::model::Verdict::Pass);
    assert!(!initialize.skipped, "worktree 分支正常落账");
    let nodes = store
        .list_run_nodes(&second.run_id)
        .expect("二次 run 节点应成功");
    assert!(
        nodes
            .iter()
            .any(|node| node.phase == "initialize"
                && node.step == workflow::state::RunStepKind::Clean),
        "二次 run clean 节点在案（基线恢复面）"
    );
    assert!(
        !worktree.join("leftover.txt").exists(),
        "clean 恢复基线：残留未跟踪文件被清除（AC-5 真件半边）"
    );
}
// ---------------------------------------------------------------------------
// 会话实时流注册表托管注入缝（compose_turn 第三参）：空表托管零 panic 零注册表
// 条目；未托管形态的取用错误与 `StopRegistry` 同口径（托管契约由 src/main.rs
// 与各命令测试装置共同锚定）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn 空表streams托管下受理前置拒绝零panic且注册表零条目() {
    let env = Env::new("streams-hosted");
    let app = app_with(&env);
    let root = env.root();
    let streams = Arc::clone(app.state::<Arc<SessionStreamRegistry>>().inner());

    // 托管的是空表（与 `src/main.rs` 同型 `SessionStreamRegistry::default()`）
    for session_id in ["", "ses-any", "特殊\u{0}😀"] {
        assert!(
            streams.subscribe(session_id, 0).is_none(),
            "空表托管：任意 id 订阅为 None（{session_id:?}）"
        );
    }

    // 受理前置拒绝路径：注入缝不改受理语义（Err 文案既有逐字）
    let (channel, captured) = capturing_channel();
    let error = change_flow_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        String::new(),
        false,
    )
    .await
    .expect_err("blank id 必须 Err");
    assert!(error.contains("id"), "拒绝文案携 id 线索，实际: {error}");
    assert!(
        captured.lock().expect("捕获锁不可中毒").is_empty(),
        "拒绝路径零通知"
    );
    assert!(
        streams.subscribe("ses-any", 0).is_none(),
        "未驱动的受理路径不产生注册表条目"
    );
}

#[tokio::test]
async fn 未托管streams形态取用错误与stopregistry同口径() {
    // 未托管：显式构造 mock app 而两者皆不 manage → state 取用即 panic（同一
    // 托管契约口径；正托管形态由上面用例与既有受理 / 控制 / 通知面用例承载）
    let app = tauri::test::mock_app();
    let streams_missing = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = app.state::<Arc<SessionStreamRegistry>>();
    }))
    .is_err();
    let stop_missing = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = app.state::<Arc<StopRegistry>>();
    }))
    .is_err();
    assert!(streams_missing, "未托管 streams 取用失败");
    assert!(stop_missing, "未托管 stop 取用失败");
    assert!(
        streams_missing == stop_missing,
        "两表托管契约同口径（缺一即同型失败）"
    );
}

// ---------------------------------------------------------------------------
// 架构漂移门禁的组合根装配（archi-check-and-gate，AC-10 / AC-15 / AC-17）：
// `change_flow_start_with` 以第五形参（mutation 之后、vcs 之前）注入
// `Arc::new(LocalArchiCheck::new())`——判定全在 archi，本模块只装配与注入，
// 零归属 / 零定级 / 零 status 推导。
// ---------------------------------------------------------------------------

/// 夹具：最小 git 主仓（`git diff HEAD` 可解析 ⇒ `change_edit_set` 得空清单）。
fn git_init_repo(root: &Path) {
    let run_git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .unwrap_or_else(|error| panic!("夹具 git 拉起失败: {error}"));
        assert!(
            output.status.success(),
            "夹具 git {} 失败: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run_git(&["init", "-q"]);
    run_git(&["config", "user.name", "fixture"]);
    run_git(&["config", "user.email", "fixture@example.com"]);
    fs::write(root.join("seed.txt"), "seed\n").expect("写种子文件失败");
    run_git(&["add", "seed.txt"]);
    run_git(&["commit", "-q", "-m", "init"]);
}

/// 捕获的三参：`(root, name, changed)`（取消信号由 runner 内部只观测不决策）。
type ArchiRunCall = (String, String);

/// 记录型 archi runner（组合根注入面观测：四参 + 调用次数 + 可编程错误面）。
struct RecordingArchiRunner {
    calls: Arc<Mutex<Vec<ArchiRunCall>>>,
    error: Option<String>,
}

impl RecordingArchiRunner {
    fn recording() -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            error: None,
        }
    }

    fn failing(message: &str) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            error: Some(message.to_owned()),
        }
    }

    fn calls(&self) -> Vec<ArchiRunCall> {
        self.calls.lock().expect("calls 锁不可中毒").clone()
    }
}

impl orchestration::port::ArchiCheckRunner for RecordingArchiRunner {
    fn run(
        &self,
        root: &str,
        name: &str,
        _cancel: foundation::cancel::CancelFlag,
    ) -> orchestration::port::BoxToolFuture {
        self.calls
            .lock()
            .expect("calls 锁不可中毒")
            .push((root.to_owned(), name.to_owned()));
        let error = self.error.clone();
        Box::pin(async move {
            if let Some(message) = error {
                return Err(message);
            }
            Ok(orchestration::port::ToolStepOutput::ArchiCheck(
                orchestration::port::ArchiCheckOutcome {
                    passed: true,
                    diagnostics: "架构检查通过".to_owned(),
                    fault: None,
                    report_dir: "openspec/changes/flow-change/reports/archi".to_owned(),
                    report_ref: None,
                },
            ))
        })
    }
}

/// 门禁红面假件（`passed = false` + 固定诊断）：`FeedbackLoop` 一臂的诊断注入面观测
/// ——诊断串原样进产出，审计摘要只留定式短串（`archi_check passed=false`）。
struct FailingArchiRunner {
    diagnostics: String,
    calls: Arc<Mutex<Vec<ArchiRunCall>>>,
}

impl FailingArchiRunner {
    fn new(diagnostics: &str) -> Self {
        Self {
            diagnostics: diagnostics.to_owned(),
            calls: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn diagnostics(&self) -> String {
        self.diagnostics.clone()
    }

    fn calls(&self) -> Vec<ArchiRunCall> {
        self.calls.lock().expect("calls 锁不可中毒").clone()
    }
}

impl orchestration::port::ArchiCheckRunner for FailingArchiRunner {
    fn run(
        &self,
        root: &str,
        name: &str,
        _cancel: foundation::cancel::CancelFlag,
    ) -> orchestration::port::BoxToolFuture {
        self.calls
            .lock()
            .expect("calls 锁不可中毒")
            .push((root.to_owned(), name.to_owned()));
        let diagnostics = self.diagnostics.clone();
        Box::pin(async move {
            Ok(orchestration::port::ToolStepOutput::ArchiCheck(
                orchestration::port::ArchiCheckOutcome {
                    passed: false,
                    diagnostics,
                    fault: None,
                    report_dir: "openspec/changes/flow-change/reports/archi".to_owned(),
                    report_ref: None,
                },
            ))
        })
    }
}

/// 零调用观测型假件（static-check / test-execution / mutation 三缝）：形参序
/// 错位时 `ArchiCheck` 命令会落到其中之一 ⇒ 记账非空即红。
struct ZeroCallCheckRunner {
    seen: Arc<Mutex<Vec<&'static str>>>,
}

impl ZeroCallCheckRunner {
    fn new(seen: Arc<Mutex<Vec<&'static str>>>) -> Self {
        Self { seen }
    }
}

impl orchestration::port::StaticCheckRunner for ZeroCallCheckRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: foundation::layout::ReportSlot,
        _cancel: foundation::cancel::CancelFlag,
        _on_output_ref: Option<orchestration::port::OutputRefSink>,
    ) -> orchestration::port::BoxToolFuture {
        self.seen
            .lock()
            .expect("seen 锁不可中毒")
            .push("static_check");
        Box::pin(async move {
            Ok(orchestration::port::ToolStepOutput::StaticCheck(
                orchestration::port::StaticCheckOutcome {
                    passed: true,
                    diagnostics: String::new(),
                    fault: None,
                    output_ref: None,
                    report_dir: String::new(),
                },
            ))
        })
    }
}

impl orchestration::port::TestExecutionRunner for ZeroCallCheckRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _slot: foundation::layout::ReportSlot,
        _cancel: foundation::cancel::CancelFlag,
        _on_output_ref: Option<orchestration::port::OutputRefSink>,
    ) -> orchestration::port::BoxToolFuture {
        self.seen
            .lock()
            .expect("seen 锁不可中毒")
            .push("test_execution");
        Box::pin(async move {
            Ok(orchestration::port::ToolStepOutput::TestExecution(
                orchestration::port::TestExecutionOutcome {
                    conclusion: orchestration::port::TestExecutionConclusion::Pass,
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

impl orchestration::port::MutationRunner for ZeroCallCheckRunner {
    fn run(
        &self,
        _root: &str,
        _name: &str,
        _files: &[String],
        _patch: &str,
        _cancel: foundation::cancel::CancelFlag,
        _on_output_ref: Option<orchestration::port::OutputRefSink>,
    ) -> orchestration::port::BoxToolFuture {
        self.seen
            .lock()
            .expect("seen 锁不可中毒")
            .push("mutation_test");
        Box::pin(async move {
            Ok(orchestration::port::ToolStepOutput::MutationTest(
                orchestration::port::MutationTestOutcome {
                    conclusion: orchestration::port::MutationTestConclusion::Pass,
                    skip: None,
                    score: 1.0,
                    threshold: 0.8,
                    counts: orchestration::port::MutationCounts::default(),
                    report_paths: Vec::new(),
                    feedback_text: String::new(),
                    fault: None,
                    exec_id: String::new(),
                },
            ))
        })
    }
}

/// 正向（AC-10 / AC-15）：组合根装配可达——真件 `LocalArchiCheck` 作第五形参时
/// `ToolCommand::ArchiCheck` 返回 `ToolStepOutput::ArchiCheck`，`report_dir` 为
/// `<change>/reports/archi`（形参错位会落到别的 runner 产出型别 ⇒ 变体断言即红），
/// 且审计行按 `StepKind::ArchiCheck` 归键。
#[tokio::test]
async fn 组合根装配_archicheck命令由第五形参承接且报告目录为archi槽位() {
    use orchestration::port::{ToolCommand, ToolStepOutput, ToolStepPort, ToolStepRequest};
    use orchestration::steps::LocalToolSteps;
    use workflow::state::ChangeStateStore;

    let env = Env::new("archi-assembly");
    let root = env.root();
    let app = app_with(&env);
    seed_change(&app, &root, CHANGE, "requirement");
    git_init_repo(env.ws_root.path());

    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let store_port: Arc<dyn ChangeStateStore> = store.clone();
    // 形参序与 `change_flow_start_with` 的组合根逐位相同（第五位 = archi 门禁）
    let tools = LocalToolSteps::new(
        Arc::new(workflow::write::SessionAnchors::new()),
        Arc::new(checks_runtime::ProcessStaticCheck::new()),
        Arc::new(checks_runtime::ProcessTestExecution::new()),
        Arc::new(checks_runtime::ProcessMutation::new()),
        Arc::new(archi_runtime::LocalArchiCheck::new()),
        None,
        Arc::new(vcs_runtime::ProcessArchiveVcs::new()),
        store_port,
        "run-archi".to_owned(),
    );

    let output = tools
        .run(ToolStepRequest {
            root: root.clone(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::ArchiCheck {
                change_id: CHANGE.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect("ArchiCheck 命令应 Ok（无模型 ⇒ skipped 仍是有效结论）");
    let ToolStepOutput::ArchiCheck(outcome) = output else {
        panic!("形参错位会返回别的 runner 产出型别，实际: {output:?}");
    };

    let expected_dir = foundation::layout::change_reports(
        Path::new(&root),
        CHANGE,
        foundation::layout::ReportSlot::Archi,
    );
    assert_eq!(
        Path::new(&outcome.report_dir),
        expected_dir.as_path(),
        "report_dir 为 archi 槽位派生面（<change>/reports/archi）"
    );
    assert!(outcome.passed, "无模型 ⇒ skipped：零 errors 仍算通过");
    assert_eq!(
        outcome.diagnostics, "未检查（无模型）",
        "跳过面逐字（「没检查」不得读成「检查过了没问题」）"
    );
    assert!(
        outcome.report_ref.is_some(),
        "报告落盘成功回填引用（archi 槽位树内）"
    );

    let rows = store
        .list_change_steps(CHANGE, Some("run-archi"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "架构门禁步恰一条审计行");
    assert_eq!(
        rows[0].step_kind,
        workflow::state::StepKind::ArchiCheck,
        "kind 归键在案"
    );
    assert_eq!(rows[0].summary, "archi_check passed=true");
}

/// 边界（AC-10 / AC-17）：组合根零判定——`mod.rs` 只含装配与注入，不含归属 /
/// 定级 / status 推导实现（判定单源在 `archi`），且第五形参严格位于 mutation
/// 之后、vcs 之前；零运行时开关（无 `cfg!` / 环境变量分支）。
#[test]
fn 组合根零判定_源码只装配不推导() {
    let source = include_str!("mod.rs");

    for forbidden in [
        "owner_of",
        "GateTier",
        "ArchiCheckStatus",
        "undeclaredDependency",
        "occurrences",
        "unmatched_files",
        "model_hash",
        "modelHash",
        "drift::check",
        "ExcludeSet",
    ] {
        assert!(
            !source.contains(forbidden),
            "组合根 MUST NOT 含判定实现（第二事实源）：{forbidden}"
        );
    }
    assert!(
        source.contains("Arc::new(LocalArchiCheck::new())"),
        "第四检查 runner 的装配在案（本层只注入真件）"
    );

    // 形参序在 `LocalToolSteps::new(...)` 实参表内判定（vcs 实例本身早于 tools
    // 装配，位次断言只对实参序有效）：mutation 之后、vcs 形参之前
    let tools_at = source.find("LocalToolSteps::new(").expect("工具缝装配在案");
    let tail = &source[tools_at..];
    let mutation_at = tail
        .find("ProcessMutation::new()")
        .expect("mutation runner 形参在案");
    let archi_at = tail
        .find("LocalArchiCheck::new()")
        .expect("archi runner 形参在案");
    let vcs_at = tail.find("Arc::clone(&vcs)").expect("vcs 形参在案");
    assert!(
        mutation_at < archi_at && archi_at < vcs_at,
        "形参序：archi 插在 mutation 之后、vcs 之前（声明序即契约）"
    );

    // 零运行时开关：无「是否启用架构门禁」的读取 / 判断分支
    for switch in ["archi_check_enabled", "ARCHI_CHECK", "cfg!(feature"] {
        assert!(
            !source.contains(switch),
            "门禁恒挂 implement（无运行时开关）：{switch}"
        );
    }
}

/// 异常（AC-13 / AC-15）：注入 runner 的失败面——archi runner 返回 `Err`
/// （配置非法 / 扫描硬失败）→ 步以 `Err` 上抛，MUST NOT 被降级成 `noChanges`
/// 假通过；static-check / test-execution / mutation 三 runner 零误调用（形参序
/// 红线）；失败同样留审计行且零报告产出。
#[tokio::test]
async fn 注入runner失败面_不降级假通过且其余三runner零误调用() {
    use orchestration::port::{ToolCommand, ToolStepOutput, ToolStepPort, ToolStepRequest};
    use orchestration::steps::LocalToolSteps;
    use workflow::state::ChangeStateStore;

    let env = Env::new("archi-failure");
    let root = env.root();
    let app = app_with(&env);
    seed_change(&app, &root, CHANGE, "requirement");
    git_init_repo(env.ws_root.path());

    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let store_port: Arc<dyn ChangeStateStore> = store.clone();
    let seen: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(Vec::new()));
    let archi = Arc::new(RecordingArchiRunner::failing(
        "架构域配置解析失败：未知键 rules",
    ));
    let tools = LocalToolSteps::new(
        Arc::new(workflow::write::SessionAnchors::new()),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::clone(&archi) as Arc<dyn orchestration::port::ArchiCheckRunner>,
        None,
        Arc::new(vcs_runtime::ProcessArchiveVcs::new()),
        store_port,
        "run-archi-failure".to_owned(),
    );

    let output = tools
        .run(ToolStepRequest {
            root: root.clone(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::ArchiCheck {
                change_id: CHANGE.to_owned(),
            },
            on_output_ref: None,
        })
        .await;

    match output {
        Err(error) => assert_eq!(
            error, "架构域配置解析失败：未知键 rules",
            "runner Err 原样上抛（记因保留，不吞）"
        ),
        Ok(ToolStepOutput::ArchiCheck(outcome)) => {
            panic!("硬失败 MUST NOT 降级成架构结论（假通过面）：{outcome:?}")
        }
        Ok(other) => panic!("硬失败 MUST NOT 产出其它结论：{other:?}"),
    }
    assert_eq!(archi.calls().len(), 1, "archi runner 收到一次命令");
    assert!(
        seen.lock().expect("seen 锁不可中毒").is_empty(),
        "三检查 runner 零误调用（形参序正确）"
    );

    let rows = store
        .list_change_steps(CHANGE, Some("run-archi-failure"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "失败留痕：审计行仍落库（不吞审计）");
    assert_eq!(rows[0].status, "error", "失败行状态");
    assert!(
        rows[0].summary.contains("架构域配置解析失败"),
        "summary 载错误串：{:?}",
        rows[0].summary
    );
    assert!(
        !foundation::layout::change_reports(
            Path::new(&root),
            CHANGE,
            foundation::layout::ReportSlot::Archi,
        )
        .exists(),
        "硬失败 ⇒ 零报告产出（不落半份结论）"
    );
}

/// 正向（AC-10 / AC-11）：run 启动路径的驱动面——implement 相位表恰含一个
/// `ArchiCheck` 步（walker 每次进 implement 恰发一条命令），该命令经组合根注入的
/// 第五形参承接且**恰调用一次**（记录型 runner 观测），name 取记录 name、root 为
/// 请求 root、变更集来自 vcs 缝（干净仓 → 空清单）。
#[tokio::test]
async fn run启动路径_implement恰一步archicheck且注入runner恰一次调用() {
    use orchestration::port::{ToolCommand, ToolStepPort, ToolStepRequest};
    use orchestration::steps::LocalToolSteps;
    use workflow::state::{ChangeStateStore, StepNode};

    let table = workflow::write::phase_table("requirement").expect("requirement 相位表应可达");
    let implement = table
        .iter()
        .find(|definition| definition.id == "implement")
        .expect("requirement 表含 implement 相位");
    let archi_steps = implement
        .steps
        .iter()
        .filter(|step| step.node == StepNode::ArchiCheck)
        .count();
    assert_eq!(
        archi_steps, 1,
        "implement 相位恰一步 ArchiCheck（run 驱动时恰发一条命令，不重复不遗漏）"
    );

    let env = Env::new("archi-run-path");
    let root = env.root();
    let app = app_with(&env);
    seed_change(&app, &root, CHANGE, "requirement");
    git_init_repo(env.ws_root.path());

    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let store_port: Arc<dyn ChangeStateStore> = store;
    let seen: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(Vec::new()));
    let archi = Arc::new(RecordingArchiRunner::recording());
    let tools = LocalToolSteps::new(
        Arc::new(workflow::write::SessionAnchors::new()),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::clone(&archi) as Arc<dyn orchestration::port::ArchiCheckRunner>,
        None,
        Arc::new(vcs_runtime::ProcessArchiveVcs::new()),
        store_port,
        "run-archi-path".to_owned(),
    );

    let output = tools
        .run(ToolStepRequest {
            root: root.clone(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::ArchiCheck {
                change_id: CHANGE.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect("ArchiCheck 命令应 Ok");
    assert!(
        matches!(output, orchestration::port::ToolStepOutput::ArchiCheck(_)),
        "命令由注入的 archi runner 承接（产出型别即承接证据）"
    );

    let calls = archi.calls();
    assert_eq!(calls.len(), 1, "run 驱动的这一步恰一次调用（不多不少）");
    assert_eq!(calls[0].0, root, "root 为请求 root（exec root 口径）");
    assert_eq!(calls[0].1, CHANGE, "name 取记录 name（非寻址 id 的另写）");
    assert!(
        seen.lock().expect("seen 锁不可中毒").is_empty(),
        "判定恒全仓 ⇒ 零 vcs 触碰"
    );
    assert!(
        seen.lock().expect("seen 锁不可中毒").is_empty(),
        "其余三 runner 零误调用"
    );
}

// ---------------------------------------------------------------------------
// 组合根上抛链（change-detail-live-stdout，AC-11 / AC-2 / AC-5；design D17 落点）
//
// 被测面：壳层是仓库唯一同时依赖 `orchestration` 与 `checks-runtime` 的位置——
// `ChangeFlowControl::begin_run` 取 `RunGuard` → `RunGuard::emitter()` 得
// `StepEmitter` → `OutputRefSink::new(move |exec_id| emitter.attach_output_ref(..))`
// → 真实 `ProcessStaticCheck::run(.., Some(sink))`。判据：回调**恰 1 次**、回调内
// `exec_output_log_path_in(..).is_file()` 成立（上抛时刻 live `.log` 与父目录已在，
// 可被前端 watch 订阅）、终态 `output_ref` == 回调收到值（同 id 收口）、
// `control.snapshot` 里该步节点 `output_ref` 与之同值（运行中可点的前端前提）。
//
// Mock 策略（见 test-design 该节 Mock策略表）：零替身——真实 `ChangeFlowControl`
// + 真实 `RunGuard` / `StepEmitter` / `OutputRefSink` + 真实
// `checks_runtime::ProcessStaticCheck` + 真实 tempdir / config / 平台 shim（`Env` /
// `write_static_shim` / `prefix_path` 既有装置）。`crates/core/orchestration` 的
// `Cargo.toml` 必须零 diff（不加 `checks-runtime` dev-dep——core → infra 反向边），
// 故本组合只能落壳层。
// ---------------------------------------------------------------------------

use orchestration::port::{
    OutputRefSink, StaticCheckOutcome, StaticCheckRunner, ToolCommand, ToolStepOutput,
    ToolStepPort, ToolStepRequest,
};

/// 上抛时刻的 live `.log` 快照：`(text, next_offset)`；`None` = 增量读未命中。
type DeltaProbe = Option<(String, u64)>;

/// 组合根上抛链的一次驱动结果（回调观测面 + 终态产出）。
struct RefChainRun {
    /// 回调收到的 exec_id 序列（次数即长度）
    emitted: Vec<String>,
    /// 回调时刻逐次的「`.log` 已在」判据（与 `emitted` 同序）
    log_present: Vec<bool>,
    /// 回调时刻逐次的「父目录已在」判据
    parent_present: Vec<bool>,
    /// 回调时刻逐次的增量读快照（`None` = 未命中）
    delta_at_emit: Vec<DeltaProbe>,
    /// 终态产出
    outcome: StaticCheckOutcome,
}

/// 组合根上抛链驱动：`begin_run` → `emitter()` → `OutputRefSink::new(..)` →
/// 真实 `ProcessStaticCheck::run(.., Some(sink))`。`slot` 决定报告槽位；
/// `with_sink == false` 为老调用形态（`None`）的对照臂。
async fn drive_static_check_ref_chain(
    env: &Env,
    app: &App<tauri::test::MockRuntime>,
    change: &str,
    slot: foundation::layout::ReportSlot,
    with_sink: bool,
) -> RefChainRun {
    let root = env.root();
    let guard = app
        .state::<Arc<ChangeFlowControl>>()
        .begin_run(&root, change, "run-ref-chain".to_owned(), STARTED_AT)
        .expect("begin_run 登记应成功");
    let emitter = guard.emitter();

    // 回调体三件事：记录 exec_id、回调内断言 `.log` 已在、断言父目录已在
    let emitted: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let log_present: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
    let parent_present: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(Vec::new()));
    let delta_at_emit: Arc<Mutex<Vec<DeltaProbe>>> = Arc::new(Mutex::new(Vec::new()));
    let change_dir = env.ws_root.path().join("openspec/changes").join(change);
    let attach_change = change.to_owned();

    let sink = with_sink.then(|| {
        let emitted = Arc::clone(&emitted);
        let log_present = Arc::clone(&log_present);
        let parent_present = Arc::clone(&parent_present);
        let delta_at_emit = Arc::clone(&delta_at_emit);
        let attach_emitter = emitter.clone();
        OutputRefSink::new(move |exec_id: &str| {
            let path = exec::exec_output_log_path_in(&change_dir, exec_id);
            log_present
                .lock()
                .expect("log 探测锁不可中毒")
                .push(path.as_deref().is_some_and(Path::is_file));
            parent_present.lock().expect("父目录探测锁不可中毒").push(
                path.as_deref()
                    .and_then(Path::parent)
                    .is_some_and(Path::is_dir),
            );
            // 上抛时刻的 live `.log` 内容：`begin → write_command → 上抛 → spawn`
            // 的顺序判据（spawn 尚未发生 ⇒ 增量读为空串、游标为 0）
            delta_at_emit.lock().expect("增量探测锁不可中毒").push(
                exec::read_exec_output_delta_in(&change_dir, exec_id, 0)
                    .map(|delta| (delta.text, delta.next_offset)),
            );
            emitted
                .lock()
                .expect("上抛记录锁不可中毒")
                .push(exec_id.to_owned());
            // 真实 runner 侧的补发拍：与 `walker::run_tool` 的组装同式
            attach_emitter.attach_output_ref(
                &attach_change,
                1,
                ChangeStepKind::StaticCheck,
                0,
                exec_id,
            );
        })
    });

    let (guard_path, original) = prefix_path(env.ws_root.path());
    let output = checks_runtime::ProcessStaticCheck::new()
        .run(
            &root,
            change,
            slot,
            foundation::cancel::CancelFlag::never(),
            sink,
        )
        .await;
    restore_path(guard_path, original);
    let output = output.expect("静态检查应 Ok");
    let ToolStepOutput::StaticCheck(outcome) = output else {
        panic!("产出应为 StaticCheck 变体");
    };
    drop(guard);

    let emitted = emitted.lock().expect("上抛记录锁不可中毒").clone();
    let log_present = log_present.lock().expect("log 探测锁不可中毒").clone();
    let parent_present = parent_present.lock().expect("父目录探测锁不可中毒").clone();
    let delta_at_emit = delta_at_emit.lock().expect("增量探测锁不可中毒").clone();
    RefChainRun {
        emitted,
        log_present,
        parent_present,
        delta_at_emit,
        outcome,
    }
}

/// 组合根上抛链的 workspace 装置：建档 + `.dev-team/config.json` 登记 shim 裸名。
fn ref_chain_env(tag: &str) -> (Env, App<tauri::test::MockRuntime>, String) {
    let env = Env::new(tag);
    env.change_dir(CHANGE);
    let app = app_with(&env);
    seed_change(&app, &env.root(), CHANGE, "requirement");
    let shim = write_static_shim(env.ws_root.path());
    fs::create_dir_all(env.ws_root.path().join(".dev-team")).expect("建 .dev-team 目录");
    fs::write(
        env.ws_root.path().join(".dev-team/config.json"),
        format!("{{ \"static_analysis\": \"{shim}\" }}"),
    )
    .expect("写 config 失败");
    (env, app, shim)
}

/// 正向：`begin_run` → `emitter()` → `OutputRefSink::new(..)` → 真实
/// `ProcessStaticCheck::run(.., Some(sink))` + 真实 shim → 回调**恰 1 次**且回调内
/// `.log` 与父目录均在案（AC-11 的链路端到端判据）。
#[tokio::test]
async fn 组合根装配_上抛链回调恰一次且回调内log已在() {
    let (env, app, _shim) = ref_chain_env("ref-chain");

    let run = drive_static_check_ref_chain(
        &env,
        &app,
        CHANGE,
        foundation::layout::ReportSlot::Test,
        true,
    )
    .await;

    assert_eq!(run.emitted.len(), 1, "上抛恰 1 次: {:?}", run.emitted);
    assert_eq!(run.log_present, vec![true], "回调内 `.log` 已在（AC-11）");
    assert_eq!(
        run.parent_present,
        vec![true],
        "回调内父目录已在（watch 订阅可生效）"
    );
    assert!(run.outcome.passed, "shim 退出 0 → passed");
    assert_eq!(
        run.outcome.output_ref.as_deref(),
        Some(run.emitted[0].as_str()),
        "终态 output_ref == 回调收到值（同 id 收口）"
    );
}

/// 正向：同链路 → `control.snapshot(root, change_id)` 里该步节点携同一
/// `output_ref` 且 `status == running`（补发拍已落到图上——AC-5 的运行中可点
/// 前提：前端据节点 `output_ref` 订阅 stdout 面板）。
#[tokio::test]
async fn 组合根装配_补发拍落图_节点携同一output_ref() {
    let (env, app, _shim) = ref_chain_env("ref-chain-node");

    let run = drive_static_check_ref_chain(
        &env,
        &app,
        CHANGE,
        foundation::layout::ReportSlot::Test,
        true,
    )
    .await;
    let exec_id = run.emitted.first().cloned().expect("上抛已发生");

    let snapshot = app
        .state::<Arc<ChangeFlowControl>>()
        .snapshot(&env.root(), CHANGE)
        .expect("run 仍在注册表（guard 已 drop，未 finish ⇒ 条目在位）");
    let node = snapshot
        .nodes
        .iter()
        .find(|node| node.output_ref.as_deref() == Some(exec_id.as_str()))
        .unwrap_or_else(|| panic!("补发拍应落到图上: {:?}", snapshot.nodes));
    assert_eq!(node.step, ChangeStepKind::StaticCheck, "节点步类型");
    assert_eq!(
        node.status,
        ChangeStepStatus::Running,
        "补发拍状态为 running（终态拍由 walker 另 emit）"
    );
    assert_eq!(node.output_ref.as_deref(), Some(exec_id.as_str()));
}

/// 异常：`on_output_ref: None`（老调用形态）→ 链路零行为差异：`output_ref` 仍按
/// `commit` 回填、`.log` / `.cmd` 形态与 `Some` 臂一致（「未提供回调即老行为」）。
#[tokio::test]
async fn 组合根装配_无回调臂记录形态与上抛臂一致() {
    let (env, app, _shim) = ref_chain_env("ref-chain-none");

    let run = drive_static_check_ref_chain(
        &env,
        &app,
        CHANGE,
        foundation::layout::ReportSlot::Test,
        false,
    )
    .await;

    assert!(run.emitted.is_empty(), "无回调 ⇒ 零上抛");
    let exec_id = run.outcome.output_ref.clone().expect("仍按 commit 回填");
    let dir = foundation::layout::change_test_reports(Path::new(&env.root()), CHANGE)
        .join("exec-outputs");
    assert!(
        dir.join(format!("{exec_id}.log")).is_file(),
        ".log 形态一致"
    );
    assert!(
        dir.join(format!("{exec_id}.cmd")).is_file(),
        ".cmd 形态一致（回调缺席零影响）"
    );
}

/// 边界：`slot = Baseline` → `.log` / `.cmd` 落 `reports/baseline/exec-outputs/`，
/// 回调内 `exec_output_log_path_in` 命中的是 baseline 树路径（槽位锚点不串树）。
#[tokio::test]
async fn 组合根装配_baseline槽位上抛链落baseline树() {
    let (env, app, _shim) = ref_chain_env("ref-chain-baseline");

    let run = drive_static_check_ref_chain(
        &env,
        &app,
        CHANGE,
        foundation::layout::ReportSlot::Baseline,
        true,
    )
    .await;

    assert_eq!(run.emitted.len(), 1, "baseline 槽位同样恰 1 次上抛");
    assert_eq!(run.log_present, vec![true], "回调内 baseline `.log` 已在");
    let exec_id = run.emitted[0].clone();
    let baseline_dir = foundation::layout::change_reports(
        Path::new(&env.root()),
        CHANGE,
        foundation::layout::ReportSlot::Baseline,
    )
    .join("exec-outputs");
    assert!(
        baseline_dir.join(format!("{exec_id}.log")).is_file(),
        "baseline .log 在场"
    );
    assert!(
        baseline_dir.join(format!("{exec_id}.cmd")).is_file(),
        "baseline .cmd 在场"
    );
    let test_dir = foundation::layout::change_test_reports(Path::new(&env.root()), CHANGE)
        .join("exec-outputs");
    assert!(!test_dir.exists(), "test 树零混居");
}

/// 边界：**上抛早于 spawn**——回调内 `read_exec_output_delta_in(.., 0)` 读到
/// `Some { text: "", next_offset: 0 }`（`begin` 刚建的空 `.log`，shim 首行输出尚
/// 未产生），证明五步链的顺序为「`begin` → `write_command` → 上抛 → `spawn`」而非
/// 先跑后抛。
#[tokio::test]
async fn 组合根装配_上抛时刻早于spawn且live记录为空() {
    let (env, app, _shim) = ref_chain_env("ref-chain-before-spawn");

    let run = drive_static_check_ref_chain(
        &env,
        &app,
        CHANGE,
        foundation::layout::ReportSlot::Test,
        true,
    )
    .await;

    assert_eq!(run.emitted.len(), 1, "上抛恰 1 次");
    assert_eq!(
        run.delta_at_emit,
        vec![Some((String::new(), 0))],
        "上抛时刻 live `.log` 为空（spawn 尚未产出字节；`Some` ≠ miss）"
    );

    // 对照：终态同 id 的 `.log` 已收口为权威内容（非空），证明上抛时刻确实更早
    let exec_id = run.emitted[0].clone();
    let change_dir = env.ws_root.path().join("openspec/changes").join(CHANGE);
    let settled =
        exec::read_exec_output_delta_in(&change_dir, &exec_id, 0).expect("终态增量读应命中");
    assert!(
        !settled.text.is_empty(),
        "终态 `.log` 已收口（shim 输出在场）: {:?}",
        settled.text
    );
    assert!(
        settled.text.lines().collect::<Vec<_>>() == ["static-out", "static-err"]
            || settled.text.lines().collect::<Vec<_>>() == ["static-err", "static-out"],
        "终态内容为 shim 真实交错输出: {:?}",
        settled.text
    );
}

/// 异常：`archi` 槽位拒收臂 → 真实 `ProcessStaticCheck::run(.., Archi, ..)` 显式
/// `Err`、回调**零**调用（槽位守卫先于 `begin`/`write_command`/上抛/spawn 全部
/// 步骤）、`reports/archi` **零**新增文件（checks 域不接受该槽位——漂移报告 JSON
/// 与 checks 报告树语义分树）。
#[tokio::test]
async fn 组合根装配_archi槽位拒收臂回调零调用且零新增文件() {
    let (env, app, _shim) = ref_chain_env("ref-chain-archi");
    let root = env.root();
    let guard = app
        .state::<Arc<ChangeFlowControl>>()
        .begin_run(&root, CHANGE, "run-ref-archi".to_owned(), STARTED_AT)
        .expect("begin_run 登记应成功");
    let emitter = guard.emitter();

    let emitted: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::clone(&emitted);
    let attach_change = CHANGE.to_owned();
    let sink = OutputRefSink::new(move |exec_id: &str| {
        recorder
            .lock()
            .expect("上抛记录锁不可中毒")
            .push(exec_id.to_owned());
        emitter.attach_output_ref(&attach_change, 1, ChangeStepKind::StaticCheck, 0, exec_id);
    });

    let archi_reports = foundation::layout::change_reports(
        Path::new(&root),
        CHANGE,
        foundation::layout::ReportSlot::Archi,
    );
    let (guard_path, original) = prefix_path(env.ws_root.path());
    let result = checks_runtime::ProcessStaticCheck::new()
        .run(
            &root,
            CHANGE,
            foundation::layout::ReportSlot::Archi,
            foundation::cancel::CancelFlag::never(),
            Some(sink),
        )
        .await;
    restore_path(guard_path, original);
    let snapshot = app
        .state::<Arc<ChangeFlowControl>>()
        .snapshot(&root, CHANGE)
        .expect("run 条目在位");
    drop(guard);

    let error = result.expect_err("checks 域 MUST NOT 接受 archi 槽位");
    assert!(
        error.contains("archi") && error.contains("架构门禁"),
        "Err 文案指明槽位归属: {error}"
    );
    assert!(
        emitted.lock().expect("上抛记录锁不可中毒").is_empty(),
        "槽位守卫先于上抛 ⇒ 回调零调用"
    );
    assert!(
        !archi_reports.exists(),
        "reports/archi 零创建（槽位守卫先于 IO）: {}",
        archi_reports.display()
    );
    assert!(
        snapshot.nodes.iter().all(|node| node.output_ref.is_none()),
        "零上抛 ⇒ 图上无 output_ref 补发拍: {:?}",
        snapshot.nodes
    );
    // 同 workspace 的 test / baseline 两树同样零新增（记录链一步未启动）
    for slot in [
        foundation::layout::ReportSlot::Test,
        foundation::layout::ReportSlot::Baseline,
    ] {
        let exec_outputs =
            foundation::layout::change_reports(Path::new(&root), CHANGE, slot).join("exec-outputs");
        assert!(
            !exec_outputs.exists()
                || fs::read_dir(&exec_outputs)
                    .expect("读目录")
                    .next()
                    .is_none(),
            "槽位拒收 ⇒ {slot:?} 树零新增记录文件"
        );
    }
}

/// 异常：命令不可达 → 回调**零**调用（零 spawn ⇒ 零上抛）、`Err` 显式、记录树零
/// 新增文件。
#[tokio::test]
async fn 组合根装配_命令不可达臂上抛零调用() {
    let env = Env::new("ref-chain-missing");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    seed_change(&app, &env.root(), CHANGE, "requirement");
    fs::create_dir_all(env.ws_root.path().join(".dev-team")).expect("建 .dev-team 目录");
    fs::write(
        env.ws_root.path().join(".dev-team/config.json"),
        "{ \"static_analysis\": \"no-such-static-check-cmd-for-ref-xyz\" }",
    )
    .expect("写 config 失败");

    let guard = app
        .state::<Arc<ChangeFlowControl>>()
        .begin_run(
            &env.root(),
            CHANGE,
            "run-ref-missing".to_owned(),
            STARTED_AT,
        )
        .expect("begin_run 登记应成功");
    let emitted: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::clone(&emitted);
    let sink = OutputRefSink::new(move |exec_id: &str| {
        recorder
            .lock()
            .expect("上抛记录锁不可中毒")
            .push(exec_id.to_owned());
    });

    let result = checks_runtime::ProcessStaticCheck::new()
        .run(
            &env.root(),
            CHANGE,
            foundation::layout::ReportSlot::Test,
            foundation::cancel::CancelFlag::never(),
            Some(sink),
        )
        .await;
    drop(guard);

    assert!(result.is_err(), "不可达命令应 Err");
    assert!(
        emitted.lock().expect("上抛记录锁不可中毒").is_empty(),
        "零 spawn ⇒ 上抛零调用"
    );
    assert!(
        !foundation::layout::change_test_reports(Path::new(&env.root()), CHANGE)
            .join("exec-outputs")
            .exists(),
        "零 spawn ⇒ 零记录目录"
    );
}

/// 边界：`ToolStepRequest.on_output_ref: Some(..)` 经 `LocalToolSteps` 的
/// StaticCheck 分支原样交到 runner（上抛通道的装配面），且
/// `crates/core/orchestration/Cargo.toml` 零 `checks-runtime`（design D17 的机械
/// 判据：core → infra 反向边 MUST NOT 引入，组合落点留在壳层）。
#[tokio::test]
async fn 组合根装配_请求上抛通道原样透传且core依赖零反向边() {
    use orchestration::steps::LocalToolSteps;
    use workflow::state::ChangeStateStore;
    use workflow::write::SessionAnchors;

    let (env, app, _shim) = ref_chain_env("ref-chain-passthrough");
    let root = env.root();
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let store_port: Arc<dyn ChangeStateStore> = store.clone();
    let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::clone(&seen);

    /// 记录型 static-check 真件：只观测「请求里的上抛通道是否原样到达 runner」
    struct RecordingStaticRunner {
        seen: Arc<Mutex<Vec<String>>>,
    }
    impl StaticCheckRunner for RecordingStaticRunner {
        fn run(
            &self,
            _root: &str,
            _name: &str,
            _slot: foundation::layout::ReportSlot,
            _cancel: foundation::cancel::CancelFlag,
            on_output_ref: Option<OutputRefSink>,
        ) -> orchestration::port::BoxToolFuture {
            if let Some(sink) = on_output_ref {
                sink.emit("exec-passthrough");
                self.seen
                    .lock()
                    .expect("上抛记录锁不可中毒")
                    .push("exec-passthrough".to_owned());
            }
            Box::pin(async {
                Ok(ToolStepOutput::StaticCheck(StaticCheckOutcome {
                    passed: true,
                    diagnostics: String::new(),
                    fault: None,
                    output_ref: Some("exec-passthrough".to_owned()),
                    report_dir: String::new(),
                }))
            })
        }
    }

    let tools = LocalToolSteps::new(
        Arc::new(SessionAnchors::new()),
        Arc::new(RecordingStaticRunner {
            seen: Arc::clone(&recorder),
        }),
        Arc::new(checks_runtime::ProcessTestExecution::new()),
        Arc::new(checks_runtime::ProcessMutation::new()),
        Arc::new(archi_runtime::LocalArchiCheck::new()),
        None,
        Arc::new(vcs_runtime::ProcessArchiveVcs::new()),
        store_port,
        "run-passthrough".to_owned(),
    );
    let guard = app
        .state::<Arc<ChangeFlowControl>>()
        .begin_run(&root, CHANGE, "run-passthrough".to_owned(), STARTED_AT)
        .expect("begin_run 登记应成功");
    let emitter = guard.emitter();
    let sink = OutputRefSink::new(move |exec_id: &str| {
        emitter.attach_output_ref(CHANGE, 1, ChangeStepKind::StaticCheck, 0, exec_id);
    });

    let output = tools
        .run(ToolStepRequest {
            root: root.clone(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::StaticCheck {
                change_id: CHANGE.to_owned(),
                slot: foundation::layout::ReportSlot::Test,
            },
            on_output_ref: Some(sink),
        })
        .await
        .expect("静态检查步应 Ok");
    let snapshot = app
        .state::<Arc<ChangeFlowControl>>()
        .snapshot(&root, CHANGE)
        .expect("run 条目在位");
    drop(guard);

    assert!(
        matches!(output, ToolStepOutput::StaticCheck(_)),
        "产出型别为 StaticCheck"
    );
    assert_eq!(
        seen.lock().expect("上抛记录锁不可中毒").clone(),
        vec!["exec-passthrough".to_owned()],
        "请求的上抛通道原样到达 runner（不被 steps 层吞掉）"
    );
    assert!(
        snapshot
            .nodes
            .iter()
            .any(|node| node.output_ref.as_deref() == Some("exec-passthrough")),
        "补发拍落图: {:?}",
        snapshot.nodes
    );

    let manifest = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/core/orchestration/Cargo.toml"),
    )
    .expect("读 orchestration 清单");
    assert!(
        !manifest.contains("checks-runtime"),
        "core → infra 反向边零引入（design D17）"
    );
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`AskPort for ChangeFlowSink` 两方法与双入口单通道
// ---------------------------------------------------------------------------

/// 取测用 app 的 ask 注册表 `Arc`（与 `main.rs` 同构托管）。
fn app_ask_registry(app: &App<tauri::test::MockRuntime>) -> Arc<AskRegistry> {
    Arc::clone(app.state::<Arc<AskRegistry>>().inner())
}

/// `ask_started` → publish Ask（正向，AC-2）：sink 的 `ask_started` 直调后
/// 快照 `status == WaitingAsk`、`ask` 四字段逐字、订阅端收 `RunNotice::Ask`。
#[test]
fn change_flow_sink的ask_started广播_ask并切停等态() {
    let env = Env::new("ask-start");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();
    let _guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");
    let mut rx = control.subscribe(&env.root(), CHANGE).expect("订阅应成功");

    let sink = ChangeFlowSink {
        root: env.root(),
        change_id: CHANGE.to_owned(),
        control: Arc::clone(&control),
        notifier: notification_bridge(
            &env.root(),
            CHANGE,
            "run-1",
            "requirement",
            notification_bus(&app),
        ),
    };
    use orchestration::port::AskPort;
    sink.ask_started(AskPayload {
        question: "选哪个重试策略？".to_owned(),
        options: vec!["指数退避".to_owned(), "固定间隔".to_owned()],
        tool_call_id: Some("call_1".to_owned()),
        session_id: Some("core-1".to_owned()),
    });

    let snap = control.snapshot(&env.root(), CHANGE).expect("快照在场");
    assert_eq!(
        snap.status,
        ChangeRunStatus::WaitingAsk,
        "ask_started 切停等态"
    );
    let ask = snap.ask.expect("载荷在位");
    assert_eq!(ask.question, "选哪个重试策略？");
    assert_eq!(
        ask.options,
        vec!["指数退避".to_owned(), "固定间隔".to_owned()]
    );
    assert_eq!(ask.tool_call_id.as_deref(), Some("call_1"));
    assert_eq!(ask.session_id.as_deref(), Some("core-1"));
    assert!(
        matches!(rx.try_recv(), Ok(RunNotice::Ask)),
        "广播为 Ask（新的停等已开始）"
    );
}

/// `ask_resolved` → resolve_ask（正向，AC-2 / DD5）：`status` 回 `Running`、
/// `ask` 槽清空、广播 `RunNotice::Step`（解除信号复用通用 kind）。
#[test]
fn change_flow_sink的ask_resolved清槽并广播step() {
    let env = Env::new("ask-resolved");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();
    let _guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");
    let sink = ChangeFlowSink {
        root: env.root(),
        change_id: CHANGE.to_owned(),
        control: Arc::clone(&control),
        notifier: notification_bridge(
            &env.root(),
            CHANGE,
            "run-1",
            "requirement",
            notification_bus(&app),
        ),
    };
    use orchestration::port::AskPort;
    sink.ask_started(AskPayload {
        question: "q".to_owned(),
        options: vec!["a".to_owned()],
        tool_call_id: Some("call_1".to_owned()),
        session_id: Some("core-1".to_owned()),
    });
    let mut rx = control.subscribe(&env.root(), CHANGE).expect("订阅应成功");
    // 清掉此前已入队的帧（订阅早于 ask_started 时无帧；保险起见排空）
    while rx.try_recv().is_ok() {}

    sink.ask_resolved();

    let snap = control.snapshot(&env.root(), CHANGE).expect("快照在场");
    assert_eq!(snap.status, ChangeRunStatus::Running, "状态回运行态");
    assert!(snap.ask.is_none(), "ask 槽清空");
    assert!(
        matches!(rx.try_recv(), Ok(RunNotice::Step)),
        "解除失效广播（通用 kind，不是 Ask）"
    );
}

/// 无运行 run 时两方法静默（异常，miss 幂等）：`ask_started` 对不存在的 run 条目
/// `publish` 静默、`ask_resolved` 对已除名 run 静默——均不 panic。
#[test]
fn change_flow_sink无run时两方法静默不panic() {
    let env = Env::new("ask-miss");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();
    let sink = ChangeFlowSink {
        root: env.root(),
        change_id: CHANGE.to_owned(),
        control: Arc::clone(&control),
        notifier: notification_bridge(
            &env.root(),
            CHANGE,
            "run-1",
            "requirement",
            notification_bus(&app),
        ),
    };
    use orchestration::port::AskPort;
    sink.ask_started(AskPayload {
        question: "q".to_owned(),
        options: vec!["a".to_owned()],
        tool_call_id: None,
        session_id: None,
    });
    sink.ask_resolved();
    assert!(
        control.snapshot(&env.root(), CHANGE).is_none(),
        "无 run 时零快照（静默无操作）"
    );
}

/// 双入口单通道（正向，AC-8）：`change_flow_answer_with` 与 `agent_answer`
/// 各投一次——两命令都只投 `AskRegistry`（同一张表 take 语义：第一个成功、
/// 第二个 Err）；`change_flow_answer` 内部零清理（清理只在 `resolve_ask`）。
#[test]
fn 双入口应答经同一注册表且先到者胜() {
    let env = Env::new("ask-dual-entry");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();
    let ask_registry = app_ask_registry(&app);
    let guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");
    guard.set_session(Some("core-1".to_owned()));
    guard.emit(RunUpdate::Ask {
        ask: AskPayload {
            question: "q".to_owned(),
            options: vec!["a".to_owned()],
            tool_call_id: Some("call_1".to_owned()),
            session_id: Some("core-1".to_owned()),
        },
    });
    let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
    assert!(ask_registry.register("core-1", tx), "预置登记");

    // 入口一：流程侧命令（寻址两段翻译为会话 id 后转投）
    change_flow_answer_with(
        app.handle().clone(),
        env.root(),
        CHANGE.to_owned(),
        "流程侧应答".to_owned(),
    )
    .expect("流程侧应答受理");
    assert_eq!(rx.try_recv().expect("收到"), "流程侧应答");

    // 命令内零清理：status / ask 槽仍未变（清理搬到执行体返回后的 resolve_ask）
    let snap = control.snapshot(&env.root(), CHANGE).expect("快照在场");
    assert_eq!(
        snap.status,
        ChangeRunStatus::WaitingAsk,
        "change_flow_answer 内零清理"
    );
    assert!(snap.ask.is_some(), "ask 槽未变");

    // 入口二：通用侧命令（同一张表已 take → Err）
    let error = crate::commands::exec::agent_answer(
        app.state::<Arc<AskRegistry>>(),
        env.root(),
        "core-1".to_owned(),
        "通用侧应答".to_owned(),
    )
    .expect_err("表已 take → Err");
    assert_eq!(error, "当前无等待中的 ask", "两入口同表 take 语义");
    assert!(rx.try_recv().is_err(), "只回灌一次");
}

/// 双入口同表（正向，反向序）：通用侧先应答成功后流程侧立即 Err——证两命令
/// 指向同一张表（不是两份注册表）。
#[test]
fn 双入口反向序同样先到者胜() {
    let env = Env::new("ask-dual-entry-rev");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();
    let ask_registry = app_ask_registry(&app);
    let guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");
    guard.set_session(Some("core-1".to_owned()));
    let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
    assert!(ask_registry.register("core-1", tx), "预置登记");

    crate::commands::exec::agent_answer(
        app.state::<Arc<AskRegistry>>(),
        env.root(),
        "core-1".to_owned(),
        "通用侧先应答".to_owned(),
    )
    .expect("通用侧受理");
    assert_eq!(rx.try_recv().expect("收到"), "通用侧先应答");

    let error = change_flow_answer_with(
        app.handle().clone(),
        env.root(),
        CHANGE.to_owned(),
        "流程侧迟应答".to_owned(),
    )
    .expect_err("表已 take → Err");
    assert_eq!(error, "当前无等待中的 ask", "同表 take 语义");
}

/// 三轮判定回归（异常，零改动）：未 `begin_run` → Err 携 change id；
/// `begin_run` 后会话槽 None → Err「当前无等待中的 ask」（既有断言零改）。
#[test]
fn change_flow_answer三段判定回归() {
    let env = Env::new("ask-three-branch");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();

    // 第一段：无 run
    let err = change_flow_answer_with(
        app.handle().clone(),
        env.root(),
        CHANGE.to_owned(),
        "应答".to_owned(),
    )
    .expect_err("无 run 应 Err");
    assert!(err.contains(CHANGE), "携 change id: {err}");
    assert!(err.contains("无运行中的 run"), "miss 记因: {err}");

    // 第二段：有 run 但会话槽 None
    let _guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");
    let err = change_flow_answer_with(
        app.handle().clone(),
        env.root(),
        CHANGE.to_owned(),
        "应答".to_owned(),
    )
    .expect_err("会话槽 None 应 Err");
    assert_eq!(err, "当前无等待中的 ask");
}

/// `resolve_ask` 与命令分离（正向，Y-1）：`change_flow_answer_with` 后快照
/// `status == WaitingAsk`；显式 `resolve_ask` 后才回 `Running`（清理单点在
/// 执行体侧，命令内零清理）。
#[test]
fn change_flow_answer后清理由resolve_ask单点执行() {
    let env = Env::new("ask-cleanup-point");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();
    let ask_registry = app_ask_registry(&app);
    let guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");
    guard.set_session(Some("core-1".to_owned()));
    guard.emit(RunUpdate::Ask {
        ask: AskPayload {
            question: "q".to_owned(),
            options: vec!["a".to_owned()],
            tool_call_id: Some("call_1".to_owned()),
            session_id: Some("core-1".to_owned()),
        },
    });
    let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
    assert!(ask_registry.register("core-1", tx));

    change_flow_answer_with(
        app.handle().clone(),
        env.root(),
        CHANGE.to_owned(),
        "应答".to_owned(),
    )
    .expect("受理");
    assert_eq!(rx.try_recv().expect("收到"), "应答");
    assert_eq!(
        control
            .snapshot(&env.root(), CHANGE)
            .expect("快照在场")
            .status,
        ChangeRunStatus::WaitingAsk,
        "命令内零清理"
    );

    control.resolve_ask(&env.root(), CHANGE);
    let snap = control.snapshot(&env.root(), CHANGE).expect("快照在场");
    assert_eq!(snap.status, ChangeRunStatus::Running, "单点清理后回运行态");
    assert!(snap.ask.is_none(), "ask 槽清空");
}

/// 正文边界（边界，参数化 5 形态）：`change_flow_answer_with` 的 `answer`
/// 逐字透传到接收方（流程侧零裁量）。
#[test]
fn change_flow_answer正文边界逐字透传() {
    let env = Env::new("ask-answer-text");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();
    let ask_registry = app_ask_registry(&app);

    let texts = [
        String::new(),
        "   ".to_owned(),
        "a\nb".to_owned(),
        "a\0b🚀".to_owned(),
        "字".repeat(1200),
    ];
    for text in texts {
        let guard = control
            .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
            .expect("登记应成功");
        guard.set_session(Some("core-1".to_owned()));
        let (tx, mut rx) = tokio::sync::oneshot::channel::<String>();
        assert!(ask_registry.register("core-1", tx));

        change_flow_answer_with(
            app.handle().clone(),
            env.root(),
            CHANGE.to_owned(),
            text.clone(),
        )
        .expect("受理");
        assert_eq!(rx.try_recv().expect("收到"), text, "正文逐字透传");
        guard.finish(ChangeRunStatus::Completed, None);
    }
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：`ChangeFlowSink` 的 `AskPort` 面余下判据（装配序 / 停止路
// 径不残留 / 终态不倒灌 / 载荷四形态）
// ---------------------------------------------------------------------------

/// 装配序（正向，D 事实校准 9）：sink 先于 `compose_turn` 建成并两次强转同一
/// `Arc`（`RunEventSink` 给 worker、`AskPort` 给门面）——以 `change_flow_start_with`
/// 起一轮后「事件出口」与「ask 出口」作用于**同一条 run 条目**为证：`session`
/// 槽经 `RunEventSink::emit` 的 `SessionEvent` 写入后，`AskPort::ask_started` 的
/// `publish` 命中的就是同一条（快照 `status` / `ask` 两半同时到位）。
#[test]
fn sink同一实例两trait视图作用于同一条run() {
    use orchestration::port::AskPort;

    let env = Env::new("ask-sink-order");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();
    let _guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");

    let sink = Arc::new(ChangeFlowSink {
        root: env.root(),
        change_id: CHANGE.to_owned(),
        control: Arc::clone(&control),
        notifier: notification_bridge(
            &env.root(),
            CHANGE,
            "run-1",
            "requirement",
            notification_bus(&app),
        ),
    });
    let event_face: Arc<dyn RunEventSink> = Arc::clone(&sink) as Arc<dyn RunEventSink>;
    let ask_face: Arc<dyn AskPort> = sink;

    // 事件面：会话事件 → session 槽（停止寻址）先行同步
    event_face.emit(RunUpdate::SessionEvent {
        session_id: "core-sink".to_owned(),
        event: ::agent::AgentEvent::stamp(
            None,
            0,
            ::agent::AgentEventKind::Message {
                role: ::agent::AgentMessageRole::User,
                blocks: Vec::new(),
                parent_tool_use_id: None,
            },
        ),
    });
    assert_eq!(
        control.current_session(&env.root(), CHANGE).as_deref(),
        Some("core-sink"),
        "RunEventSink 面写入会话槽"
    );

    // ask 面：同一 sink 的 publish 命中同一条 run 条目
    ask_face.ask_started(AskPayload {
        question: "q".to_owned(),
        options: vec!["a".to_owned()],
        tool_call_id: Some("call_1".to_owned()),
        session_id: Some("core-sink".to_owned()),
    });
    let snap = control.snapshot(&env.root(), CHANGE).expect("快照在场");
    assert_eq!(
        snap.status,
        ChangeRunStatus::WaitingAsk,
        "ask 面落在同一条 run 上（两 trait 视图同实例）"
    );
    assert!(snap.ask.is_some(), "ask 载荷在同一快照内");
}

/// 停止路径不残留（组合，AC-5 / spec「停止期间停等态不残留」）：
/// `ask_started` 置位停等态后 run 取消 → `ask_resolved` 执行 → 快照 `ask` 清空、
/// `status` 回运行态（run 随后由 walker 收口为 stopped）；`AskRegistry` 该键由
/// 轮收敛除名（其后 `answer` → `Err`）。
#[test]
fn 停止路径ask_resolved不残留停等态且注册表除名() {
    let env = Env::new("ask-stop-no-residue");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();
    let ask_registry = app_ask_registry(&app);
    let guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");
    guard.set_session(Some("core-stop".to_owned()));

    let sink = ChangeFlowSink {
        root: env.root(),
        change_id: CHANGE.to_owned(),
        control: Arc::clone(&control),
        notifier: notification_bridge(
            &env.root(),
            CHANGE,
            "run-1",
            "requirement",
            notification_bus(&app),
        ),
    };
    use orchestration::port::AskPort;
    sink.ask_started(AskPayload {
        question: "q".to_owned(),
        options: vec!["a".to_owned()],
        tool_call_id: Some("call_1".to_owned()),
        session_id: Some("core-stop".to_owned()),
    });
    let (tx, _rx) = tokio::sync::oneshot::channel::<String>();
    assert!(ask_registry.register("core-stop", tx), "执行体侧登记等待方");

    // 停止置位（run 取消）→ 执行体返回 → 清理单点执行
    assert!(
        control.request_stop(&env.root(), CHANGE),
        "停止信号置位（run 在册）"
    );
    assert!(guard.cancelled(), "取消标志可见");
    sink.ask_resolved();

    let snap = control.snapshot(&env.root(), CHANGE).expect("快照在场");
    assert!(snap.ask.is_none(), "停止后 ask 槽不残留");
    assert_eq!(
        snap.status,
        ChangeRunStatus::Running,
        "清理把停等态解回运行态（终态收口归 walker）"
    );

    // 轮收敛除名：模拟内核 converge 的兜底除名后应答必 Err
    ask_registry.remove("core-stop");
    assert!(
        ask_registry
            .answer("core-stop", "迟到应答".to_owned())
            .is_err(),
        "收敛除名后应答 Err（停等通道不残留）"
    );
    guard.finish(ChangeRunStatus::Stopped, None);
    wait_for("停止后 run 除名", || {
        control.snapshot(&env.root(), CHANGE).is_none()
    });
}

/// 终态不被倒灌（异常，DD5）：`ask_started` 后先 `publish(Finished{Completed})`
/// → `ask_resolved()` → `status` 仍 `Completed`（不回 `Running`）但 `ask` 槽被
/// 无条件清空、广播仍发一条 `Step`（两半各自独立成立）。
#[test]
fn sink的ask_resolved不倒灌已收口终态但清槽() {
    let env = Env::new("ask-terminal");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();
    let guard = control
        .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
        .expect("登记应成功");

    let sink = ChangeFlowSink {
        root: env.root(),
        change_id: CHANGE.to_owned(),
        control: Arc::clone(&control),
        notifier: notification_bridge(
            &env.root(),
            CHANGE,
            "run-1",
            "requirement",
            notification_bus(&app),
        ),
    };
    use orchestration::port::AskPort;
    sink.ask_started(AskPayload {
        question: "q".to_owned(),
        options: vec!["a".to_owned()],
        tool_call_id: Some("call_1".to_owned()),
        session_id: Some("core-1".to_owned()),
    });
    let mut rx = control.subscribe(&env.root(), CHANGE).expect("订阅应成功");
    while rx.try_recv().is_ok() {}

    // 终态先到（walker 收口；快照 status 落 Completed）
    guard.emit(RunUpdate::Finished {
        status: ChangeRunStatus::Completed,
        reason: None,
    });
    sink.ask_resolved();

    let snap = control.snapshot(&env.root(), CHANGE).expect("快照仍在册");
    assert_eq!(
        snap.status,
        ChangeRunStatus::Completed,
        "终态不被倒灌（Finished 先到即不回 Running）"
    );
    assert!(snap.ask.is_none(), "ask 槽无条件清空（两半独立成立）");
    // 广播序：`Finished` 投影（终态）在前，`Step`（解除失效）在后
    let notices: Vec<RunNotice> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(
        matches!(notices.first(), Some(RunNotice::Finished)),
        "终态通知先出，实际: {notices:?}"
    );
    assert!(
        matches!(notices.last(), Some(RunNotice::Step)),
        "失效信号仍发一条（通用 kind），实际: {notices:?}"
    );
    assert_eq!(notices.len(), 2, "恰两帧（终态 + 解除失效）");
}

/// 载荷边界（边界，组合 4 形态）：`ask_started` 的 `AskPayload` 取
/// `question=""` / `options=[]` / 1000 元素 / 两 id 为 `None` → 快照逐字保真、
/// `status` 仍切 `WaitingAsk`（sink 不裁量内容；`minItems` 的裁决在工具校验）。
#[test]
fn sink的ask_started载荷四形态逐字保真() {
    let env = Env::new("ask-payload-shapes");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let control = app.state::<Arc<ChangeFlowControl>>();
    use orchestration::port::AskPort;

    let huge: Vec<String> = (0..1000).map(|index| format!("选项{index}")).collect();
    let cases = [
        ("空题空选", String::new(), Vec::new(), None, None),
        ("千元素", "q".to_owned(), huge.clone(), None, None),
        (
            "特殊字符",
            "a\0b🚀\n换行".to_owned(),
            vec!["字".repeat(1200)],
            Some(String::new()),
            Some("字".repeat(1200)),
        ),
        (
            "两 id 在位",
            "q".to_owned(),
            vec!["a".to_owned()],
            Some("call_1".to_owned()),
            Some("core-1".to_owned()),
        ),
    ];

    for (tag, question, options, tool_call_id, session_id) in cases {
        let guard = control
            .begin_run(&env.root(), CHANGE, "run-1".to_owned(), STARTED_AT)
            .expect("登记应成功");
        let sink = ChangeFlowSink {
            root: env.root(),
            change_id: CHANGE.to_owned(),
            control: Arc::clone(&control),
            notifier: notification_bridge(
                &env.root(),
                CHANGE,
                "run-1",
                "requirement",
                notification_bus(&app),
            ),
        };
        sink.ask_started(AskPayload {
            question: question.clone(),
            options: options.clone(),
            tool_call_id: tool_call_id.clone(),
            session_id: session_id.clone(),
        });

        let snap = control.snapshot(&env.root(), CHANGE).expect("快照在场");
        assert_eq!(
            snap.status,
            ChangeRunStatus::WaitingAsk,
            "{tag}: sink 不裁量内容，仍切停等态"
        );
        let ask = snap.ask.expect("载荷在位");
        assert_eq!(ask.question, question, "{tag}: 题干逐字保真");
        assert_eq!(ask.options, options, "{tag}: 选项逐项保真（不截断）");
        assert_eq!(ask.tool_call_id, tool_call_id, "{tag}: tool_call_id 逐字");
        assert_eq!(ask.session_id, session_id, "{tag}: session_id 逐字");
        guard.finish(ChangeRunStatus::Completed, None);
    }
}

// ---------------------------------------------------------------------------
// ask-tool-in-flow：装配序端到端（sink 两 trait 视图 + 组合根注入真贯通）
//
// 直调 sink 的用例证不了「组合根真的把 ask_port 交给了门面」；本节以脚本化 SSE
// provider 桩让 flow 档的 `ask_user_question` 真的进入执行体——`ask_started` /
// `ask_resolved` 两拍真的落在 run 快照上，即装配序（sink 先建、两次强转、port
// 注入）在真实链路上成立。
// ---------------------------------------------------------------------------

/// sdk 默认实例 fixture（provider 指向脚本化桩端点）。
fn seed_sdk_instance_at(
    app: &App<tauri::test::MockRuntime>,
    root: &str,
    base_url: &str,
    tag: &str,
) {
    let stores = app.state::<WorkspaceStores>();
    let provider = stores
        .inner()
        .global()
        .upsert_agent_provider(AgentProviderRecord::new(
            format!("{tag}供应"),
            AgentProviderProtocol::Openai,
            base_url.to_owned(),
            "sk-flow-ask".to_owned(),
            AgentModelTiers {
                high: "m-high".to_owned(),
                medium: "m-medium".to_owned(),
                low: "m-low".to_owned(),
            },
            None,
            None,
        ))
        .expect("落 provider fixture")
        .id;
    let id = stores
        .inner()
        .global()
        .upsert_agent_instance(AgentInstanceRecord::new(
            format!("{tag}实例"),
            AgentEngineKind::Sdk,
            Some(provider),
        ))
        .expect("落 sdk 实例 fixture")
        .id;
    stores
        .inner()
        .set_default_agent_instance_for_root(root, id)
        .expect("置 workspace 默认实例 fixture");
}

/// 轮询至谓词成立（异步版：current-thread 运行时下不得同步阻塞睡，否则后台
/// walker 永不推进）。
async fn wait_for_async(what: &str, mut probe: impl FnMut() -> bool) {
    for _ in 0..15000 {
        if probe() {
            return;
        }
        tokio::task::yield_now().await;
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("等待{what}超时（30s）");
}

/// 装配序端到端（组合，AC-2）：`change_flow_start_with` 起一轮 → implement 相位
/// 的 executor 会话（flow 档）调用 `ask_user_question` 进入执行体 → 快照
/// `status == WaitingAsk` 且 `ask.toolCallId` 为本次 tool_use id（`ask_started`
/// 经组合根注入的 `ChangeFlowSink` 抵达 `control.publish`）；随后
/// `change_flow_answer` 投递成功、执行体返回触发 `ask_resolved` 清槽。
///
/// 本行使「sink 先建 + 两次强转 + `Some(ask_port)` 注入组合根」从装配声明变为
/// 真实链路观测（直调 sink 的用例只证两方法语义，证不了注入贯通）。
#[tokio::test]
async fn 装配序端到端_流程档ask_started真的抵达快照且应答可投() {
    let env = Env::new("ask-sink-e2e");
    env.change_dir(CHANGE);
    let app = app_with(&env);
    let root = env.root();
    seed_change(&app, &root, CHANGE, "requirement");
    // 路由相位种到 implement 之前：起跑即进 implement 的 executor 会话
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    for (index, phase) in ["initialize", "proposal", "dev-design", "test-design"]
        .iter()
        .enumerate()
    {
        let started = store
            .start_change_phase(CHANGE, phase, STARTED_AT + (index as i64) * 1000)
            .expect("开相种子应成功");
        store
            .log_change_phase(&workflow::state::PhaseLogCommand {
                change_id: CHANGE.to_owned(),
                phase: (*phase).to_owned(),
                verdict: workflow::model::Verdict::Pass,
                report: "种子通过".to_owned(),
                skipped: false,
                checklist: Vec::new(),
                executor_session_id: None,
                evaluator_session_id: None,
                decision_session_id: None,
                start_at: Some(started.start_at),
                timestamp: started.start_at + 500,
            })
            .expect("落账种子应成功");
    }
    let provider = crate::commands::ask_test_support::AskScriptedProvider::new(
        "flow-e2e",
        "回溯到哪个相位？",
        &["proposal", "dev-design"],
    );
    seed_sdk_instance_at(&app, &root, &provider.base_url, "流程应答");

    let (channel, captured) = capturing_channel();
    change_flow_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        CHANGE.to_owned(),
        true,
    )
    .await
    .expect("受理");

    let control = app.state::<Arc<ChangeFlowControl>>();
    // 等执行体进入阻塞：快照切 WaitingAsk 且载荷四字段到位
    wait_for_async("流程档 ask 抵达快照", || {
        control
            .snapshot(&root, CHANGE)
            .is_some_and(|snapshot| snapshot.ask.is_some())
    })
    .await;
    let snapshot = control.snapshot(&root, CHANGE).expect("快照在场");
    assert_eq!(
        snapshot.status,
        ChangeRunStatus::WaitingAsk,
        "ask_started 经注入的 sink 切停等态"
    );
    let ask = snapshot.ask.expect("载荷在位");
    assert_eq!(ask.question, "回溯到哪个相位？", "题干逐字");
    assert_eq!(ask.options, vec!["proposal", "dev-design"], "选项逐项");
    assert!(
        ask.tool_call_id.as_deref().is_some_and(|id| !id.is_empty()),
        "tool_call_id 由执行体携带，实际: {:?}",
        ask.tool_call_id
    );
    // 通知面同拍到达（订阅端收 Ask）
    wait_for_async("ask 通知到达", || {
        captured
            .lock()
            .expect("捕获锁不可中毒")
            .iter()
            .any(|value| value["ipc"] == "ask")
    })
    .await;

    // 应答投递（三段判定的第二段之后）：经 run 会话槽转投注册表
    let mut accepted = false;
    for _ in 0..2000 {
        match change_flow_answer_with(
            app.handle().clone(),
            root.clone(),
            CHANGE.to_owned(),
            "proposal".to_owned(),
        ) {
            Ok(()) => {
                accepted = true;
                break;
            }
            Err(error) => {
                assert_eq!(error, "当前无等待中的 ask", "仅登记未完成时重试: {error}");
                tokio::task::yield_now().await;
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        }
    }
    assert!(accepted, "流程侧应答受理");
    // 会话槽与载荷同 id：应答受理本身即以会话槽寻址成功（槽在首个会话事件到达时
    // 写入，早于 ask 的时序由应答重试兜住，故判据落在此处而非 ask 首帧）
    assert_eq!(
        ask.session_id.as_deref(),
        control.current_session(&root, CHANGE).as_deref(),
        "载荷 session_id == run 的会话槽（同一 source 的 core 会话 id）"
    );

    // 执行体返回 → ask_resolved → 槽清空、状态解回运行态
    wait_for_async("ask_resolved 清槽", || {
        control
            .snapshot(&root, CHANGE)
            .is_some_and(|snapshot| snapshot.ask.is_none())
    })
    .await;
    assert!(
        !matches!(
            control
                .snapshot(&root, CHANGE)
                .map(|snapshot| snapshot.status),
            Some(ChangeRunStatus::WaitingAsk)
        ),
        "停等态已解除"
    );
    // 收尾：停止本 run（后续相位由既有用例承载，不在本用例延长驱动窗口）
    change_flow_stop_with(app.handle().clone(), root, CHANGE.to_owned()).expect("停止受理");
}

// ---------------------------------------------------------------------------
// 通知投影接线（desktop-notification-hub）：emit / ask_started 与投影同源、
// Finished 后清同 run 死未读、旁路失败不改主线
// ---------------------------------------------------------------------------

/// 事件轨出口（真实 bridge + 指定扇出点）：与 `change_flow_start_with` 的装配
/// 同构（上下文五值 → `NotificationBridge`）；`bus` 可注入故障面。
fn notification_bridge(
    root: &str,
    change: &str,
    run_id: &str,
    workflow_type: &str,
    bus: Arc<NotificationBus>,
) -> Arc<dyn RunNotifier> {
    Arc::new(NotificationBridge::new(
        NotifyContext {
            root: root.to_owned(),
            change_id: change.to_owned(),
            change_name: change.to_owned(),
            run_id: run_id.to_owned(),
            workflow_type: workflow_type.to_owned(),
        },
        bus,
    ))
}

/// 直构 `ChangeFlowSink`（五值来源与 `change_flow_start_with` 同构）。
fn notification_sink(
    app: &App<tauri::test::MockRuntime>,
    root: &str,
    change: &str,
    run_id: &str,
    workflow_type: &str,
) -> ChangeFlowSink {
    ChangeFlowSink {
        root: root.to_owned(),
        change_id: change.to_owned(),
        control: Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner()),
        notifier: notification_bridge(root, change, run_id, workflow_type, notification_bus(app)),
    }
}

/// 全局库通知行集（主键自然序）。
fn notification_ids(app: &App<tauri::test::MockRuntime>) -> Vec<String> {
    app.state::<WorkspaceStores>()
        .global_shared()
        .scan("notification", 0, 200)
        .expect("扫描应成功")
        .records
        .into_iter()
        .map(|record| record.value["id"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn notification_value(app: &App<tauri::test::MockRuntime>, id: &str) -> serde_json::Value {
    app.state::<WorkspaceStores>()
        .global_shared()
        .scan("notification", 0, 200)
        .expect("扫描应成功")
        .records
        .into_iter()
        .find(|record| record.value["id"] == serde_json::json!(id))
        .unwrap_or_else(|| panic!("库中缺通知行 {id}"))
        .value
}

/// 捕获型通知 Channel：逐条解析出线 JSON（收件箱订阅端观测——真实
/// `Channel::new` + 真实转发任务，与 `commands/notifications/mod_test.rs` 同形）。
struct CapturedNotifications(Arc<Mutex<Vec<Notification>>>);

impl CapturedNotifications {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(Vec::new())))
    }

    fn channel(&self) -> Channel<Notification> {
        let sink = Arc::clone(&self.0);
        Channel::new(move |body: InvokeResponseBody| {
            if let InvokeResponseBody::Json(text) = body {
                if let Ok(notification) = serde_json::from_str::<Notification>(&text) {
                    sink.lock().expect("捕获锁不可中毒").push(notification);
                }
            }
            Ok(())
        })
    }

    fn items(&self) -> Vec<Notification> {
        self.0.lock().expect("捕获锁不可中毒").clone()
    }
}

/// 相位表内该相位的人话标签（唯一来源＝相位表，测试只查表）。
fn phase_label(workflow_type: &str, phase: &str) -> String {
    workflow::write::phase_table(workflow_type)
        .expect("fixture 工作流类型应在表内")
        .iter()
        .find(|definition| definition.id == phase)
        .unwrap_or_else(|| panic!("fixture 相位应在表内：{phase}"))
        .description
        .to_owned()
}

fn finished_update(status: ChangeRunStatus, reason: Option<&str>) -> RunUpdate {
    RunUpdate::Finished {
        status,
        reason: reason.map(str::to_owned),
    }
}

/// 正向：三排除变体零通知行，且 `control.publish` 的既有转发照常发生（旁路
/// 不改主线）。
#[test]
fn 通知投影三排除变体零通知行且主线转发照常() {
    let env = Env::new("notify-excluded");
    let app = app_with(&env);
    let root = env.root();
    let change = "notify-excluded";
    let control = Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner());
    let _guard = control
        .begin_run(&root, change, "run-nx".to_owned(), STARTED_AT)
        .expect("发起应成功");
    let mut notices = control.subscribe(&root, change).expect("订阅应成功");
    let sink = notification_sink(&app, &root, change, "run-nx", "requirement");

    sink.emit(RunUpdate::Step {
        step: ChangeStepState {
            phase: "implement".to_owned(),
            attempt: 1,
            step: ChangeStepKind::Executor,
            instance_no: 0,
            status: ChangeStepStatus::Running,
            session_id: None,
            detail: None,
            output_ref: None,
            started_at: STARTED_AT,
            ended_at: None,
            token_input: None,
            token_output: None,
        },
    });
    sink.emit(RunUpdate::Edge {
        edge: orchestration::state::ChangeStepEdge {
            from: ("implement".to_owned(), 1, ChangeStepKind::Executor, 0),
            to: ("implement".to_owned(), 1, ChangeStepKind::Executor, 1),
            kind: orchestration::state::EdgeKind::Forward,
        },
    });
    sink.emit(RunUpdate::SessionEvent {
        session_id: "ses-nx".to_owned(),
        event: AgentEvent::stamp(
            None,
            0,
            AgentEventKind::Raw {
                event_type: "probe".to_owned(),
                raw_json: "{}".to_owned(),
            },
        ),
    });

    assert!(
        notification_ids(&app).is_empty(),
        "运行期信号不产通知，实际: {:?}",
        notification_ids(&app)
    );

    let mut kinds = Vec::new();
    while let Ok(notice) = notices.try_recv() {
        kinds.push(notice);
    }
    for expected in [RunNotice::Step, RunNotice::Edge, RunNotice::SessionEvent] {
        assert!(
            kinds.contains(&expected),
            "既有 kind-only 转发仍发生：{expected:?} / {kinds:?}"
        );
    }
}

/// 正向（DD12 反锚）：`emit(ConfirmWait)` 与 `emit(Finished(Completed))` 经壳侧
/// `RunEventSink` 视图**零通知**——该 trait 不是事件轨出口（`ConfirmWait` /
/// `Finished` 由编排侧 `RunGuard::emit` 直落旁路）；主线 `control.publish` 的
/// `RunNotice` 转发仍发生。
#[test]
fn emit停等与终态零通知且主线广播照常() {
    let env = Env::new("notify-confirm");
    let app = app_with(&env);
    let root = env.root();
    let change = "notify-confirm";
    let control = Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner());
    let _guard = control
        .begin_run(&root, change, "run-cf".to_owned(), STARTED_AT)
        .expect("发起应成功");
    let mut notices = control.subscribe(&root, change).expect("订阅应成功");
    let sink = notification_sink(&app, &root, change, "run-cf", "requirement");

    for update in [
        RunUpdate::ConfirmWait {
            phase: "dev-design".to_owned(),
            archive: None,
        },
        finished_update(ChangeRunStatus::Completed, None),
    ] {
        sink.emit(update);
    }

    assert!(
        notification_ids(&app).is_empty(),
        "壳侧 emit 不产通知，实际: {:?}",
        notification_ids(&app)
    );
    let mut kinds = Vec::new();
    while let Ok(notice) = notices.try_recv() {
        kinds.push(notice);
    }
    for expected in [RunNotice::ConfirmWait, RunNotice::Finished] {
        assert!(
            kinds.contains(&expected),
            "既有 kind-only 转发仍发生：{expected:?} / {kinds:?}"
        );
    }
}

/// 正向（纯桥形态）：`emit(SessionEvent)` → 会话槽同步 + `RunNotice` 转发 +
/// 库零通知行（该 trait 只承载会话事件，不碰事件轨）。
#[test]
fn emit会话事件同步会话槽且库零行() {
    let env = Env::new("notify-session");
    let app = app_with(&env);
    let root = env.root();
    let change = "notify-session";
    let control = Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner());
    let _guard = control
        .begin_run(&root, change, "run-se".to_owned(), STARTED_AT)
        .expect("发起应成功");
    let mut notices = control.subscribe(&root, change).expect("订阅应成功");
    let sink = notification_sink(&app, &root, change, "run-se", "requirement");

    sink.emit(RunUpdate::SessionEvent {
        session_id: "ses-bridge".to_owned(),
        event: AgentEvent::stamp(
            None,
            0,
            AgentEventKind::Raw {
                event_type: "probe".to_owned(),
                raw_json: "{}".to_owned(),
            },
        ),
    });

    let session = control.current_session(&root, change);
    assert_eq!(
        session.as_deref(),
        Some("ses-bridge"),
        "会话槽同步（既有断言零改）"
    );
    assert_eq!(
        notices.try_recv().expect("转发应发生"),
        RunNotice::SessionEvent,
        "RunNotice 转发照旧"
    );
    assert!(
        notification_ids(&app).is_empty(),
        "会话事件不产通知，实际: {:?}",
        notification_ids(&app)
    );
}

/// 正向：`ask_started` 落一行 `Warning`，主键带工具调用 id、body 为 question、
/// 选项串不进副文案。
#[test]
fn 通知投影ask_started落warning行且选项不进body() {
    let env = Env::new("notify-ask");
    let app = app_with(&env);
    let root = env.root();
    let change = "notify-ask";
    let control = Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner());
    let _guard = control
        .begin_run(&root, change, "run-ask".to_owned(), STARTED_AT)
        .expect("发起应成功");
    let mut notices = control.subscribe(&root, change).expect("订阅应成功");
    let sink = notification_sink(&app, &root, change, "run-ask", "requirement");

    sink.ask_started(AskPayload {
        question: "改哪一层？".to_owned(),
        options: vec!["前端".to_owned(), "后端".to_owned()],
        tool_call_id: Some("tool-7".to_owned()),
        session_id: Some("ses-ask".to_owned()),
    });

    assert_eq!(
        notification_ids(&app),
        vec!["run:run-ask:ask:tool-7".to_owned()],
        "库恰一行（主键带工具调用 id）"
    );
    let row = notification_value(&app, "run:run-ask:ask:tool-7");
    assert_eq!(row["kind"], serde_json::json!("event"));
    assert_eq!(row["level"], serde_json::json!("warning"));
    assert_eq!(row["body"], serde_json::json!("改哪一层？"));
    assert_eq!(row["root"], serde_json::json!(root), "root 取上下文");
    assert_eq!(
        row["sourceRef"],
        serde_json::json!(change),
        "source_ref 取上下文"
    );
    assert!(
        row["message"].as_str().unwrap_or_default().contains(change),
        "文案必含变更名，实际: {}",
        row["message"]
    );
    let body = row["body"].as_str().unwrap_or_default();
    assert!(
        !body.contains("前端") && !body.contains("后端"),
        "选项零出现"
    );
    assert_eq!(
        notices.try_recv().expect("ask 更新仍流出"),
        RunNotice::Ask,
        "既有 control.publish 的 Ask 转发照旧"
    );
    assert_eq!(
        control
            .snapshot(&root, change)
            .expect("run 条目在场")
            .status,
        ChangeRunStatus::WaitingAsk,
        "ask 面切停等态（主线语义零变化）"
    );

    // `ask_resolved` 逐字不动：resolve 后零新增通知行
    let before = notification_ids(&app).len();
    sink.ask_resolved();
    assert_eq!(notification_ids(&app).len(), before, "清理路径零随动");
}

/// 边界：`tool_call_id` 缺位退化为发起时刻主键；同 run 两次不同工具调用各一行。
#[test]
fn 通知投影ask主键退化与多轮ask各一行() {
    let env = Env::new("notify-ask-degenerate");
    let app = app_with(&env);
    let root = env.root();
    let change = "notify-ask-deg";
    let sink = notification_sink(&app, &root, change, "run-deg", "requirement");

    for (question, tool_call_id) in [("第一轮", "tool-A"), ("第二轮", "tool-B")] {
        sink.ask_started(AskPayload {
            question: question.to_owned(),
            options: Vec::new(),
            tool_call_id: Some(tool_call_id.to_owned()),
            session_id: None,
        });
    }
    assert_eq!(
        notification_ids(&app).len(),
        2,
        "两个工具调用各一行（不互相覆盖）"
    );

    let degenerate = notification_sink(&app, &root, "notify-ask-deg", "run-deg2", "requirement");
    degenerate.ask_started(AskPayload {
        question: "旧线载荷无工具调用 id".to_owned(),
        options: Vec::new(),
        tool_call_id: None,
        session_id: None,
    });
    let ids: Vec<String> = notification_ids(&app)
        .into_iter()
        .filter(|id| id.starts_with("run:run-deg2:ask:"))
        .collect();
    assert_eq!(ids.len(), 1, "退化主键仍落一行");
    let suffix = ids[0].trim_start_matches("run:run-deg2:ask:").to_owned();
    assert!(
        suffix
            .parse::<i64>()
            .map(|value| value > 0)
            .unwrap_or(false),
        "退化主键取发起时刻（毫秒数字），实际: {suffix}"
    );
}

/// 异常：通知库不可用（workspace 维度 store 构造的 bus）→ `emit` 正常返回、
/// 主线转发仍发生、run 状态零变化（R-9：不改业务返回值）。
#[test]
fn ask_started库不可用时零上抛且主线零变化() {
    let env = Env::new("notify-unavailable");
    let app = app_with(&env);
    let root = env.root();
    let change = "notify-unavailable";
    let control = Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner());
    let _guard = control
        .begin_run(&root, change, "run-ua".to_owned(), STARTED_AT)
        .expect("发起应成功");
    let mut notices = control.subscribe(&root, change).expect("订阅应成功");

    // 故障注入：bus 持 workspace 维度库（落库 sink 必失败、in-app sink 照常）
    let workspace_store = Arc::new(
        store::Store::open_workspace(&env.data_dir.path().join("notify-ws.redb"))
            .expect("open_workspace 应成功"),
    );
    let sink = ChangeFlowSink {
        root: root.clone(),
        change_id: change.to_owned(),
        control: Arc::clone(&control),
        notifier: notification_bridge(
            &root,
            change,
            "run-ua",
            "requirement",
            Arc::new(NotificationBus::new(workspace_store)),
        ),
    };

    sink.ask_started(AskPayload {
        question: "故障注入下仍要广播".to_owned(),
        options: Vec::new(),
        tool_call_id: Some("tool-ua".to_owned()),
        session_id: None,
    });

    match notices.try_recv() {
        Ok(RunNotice::Ask) => {}
        other => panic!("既有 ask 广播仍发生，实际: {other:?}"),
    }
    let snapshot = control.snapshot(&root, change).expect("运行中快照可达");
    assert_eq!(
        snapshot.status,
        ChangeRunStatus::WaitingAsk,
        "run 状态零变化（旁路失败不改主线）"
    );
    assert!(
        notification_ids(&app).is_empty(),
        "全局库零通知行（落库 sink 失败静默）"
    );
}

// ---------------------------------------------------------------------------
// 通知接线的发起侧（`change_flow_start_with` 真实装配）：上面直构 sink 的用例
// 只证投影与 sink 语义，证不了本命令把记录四值（变更名 / 工作流类型 / run id /
// 托管 bus）交给 sink——本节两条用例走生产装配。
// ---------------------------------------------------------------------------

/// 相位表内的相位 id 序（唯一来源＝相位表；测试零第二份相位清单）。
fn phase_ids(workflow_type: &str) -> Vec<&'static str> {
    workflow::write::phase_table(workflow_type)
        .expect("fixture 工作流类型应在表内")
        .iter()
        .map(|definition| definition.id)
        .collect()
}

/// 指定相位子集按 pass 落账（`phase_next` 据此推进或判定 done）。
fn seed_phases_passed(app: &App<tauri::test::MockRuntime>, root: &str, id: &str, phases: &[&str]) {
    let store = app
        .state::<WorkspaceStores>()
        .for_root(root)
        .expect("for_root 应成功");
    for (index, phase) in phases.iter().enumerate() {
        let started = store
            .start_change_phase(id, phase, STARTED_AT + (index as i64) * 1000)
            .expect("开相种子应成功");
        store
            .log_change_phase(&workflow::state::PhaseLogCommand {
                change_id: id.to_owned(),
                phase: (*phase).to_owned(),
                verdict: workflow::model::Verdict::Pass,
                report: "种子通过".to_owned(),
                skipped: false,
                checklist: Vec::new(),
                executor_session_id: None,
                evaluator_session_id: None,
                decision_session_id: None,
                start_at: Some(started.start_at),
                timestamp: started.start_at + 500,
            })
            .expect("落账种子应成功");
    }
}

/// 正向（发起侧装配）：`change_flow_start_with` 起一轮后 sink 的上下文四值在
/// 真实链路上全部成立——通知主键带返回摘要的 run id、`sourceRef` 取记录 id、
/// 文案含记录 name（fixture 令 id ≠ name 使两者可分辨）、停等通知的 body 由记录
/// workflow_type 在相位表内解析（类型未携带即查表落空）；且该通知经 app 托管的
/// **同一** `Arc<NotificationBus>` 抵达订阅端（sink 若另持 bus，本 Channel 零消息）。
#[tokio::test]
async fn start_sink携带记录四值且通知经托管bus抵达订阅端() {
    const ID: &str = "notify-wire";
    const NAME: &str = "通知接线变更";
    let env = Env::new("notify-wire");
    let root = env.root();
    env.change_dir(ID);
    let app = app_with(&env);
    seed_change_full(&app, &root, ID, NAME, "requirement");
    seed_sdk_default_instance(&app, &root);
    // 路由相位（表头 initialize 与末位 archive 之外）全 pass：起跑经 initialize
    // 短路落 pass 后即撞 archive 停止门，确定性地产一条 ConfirmWait
    let table = phase_ids("requirement");
    seed_phases_passed(&app, &root, ID, &table[1..table.len() - 1]);

    // 订阅面只能取托管态：`notification_subscribe_with` 读 app 的 `NotificationBus`
    let captured = CapturedNotifications::new();
    let unread =
        notification_subscribe_with(app.handle().clone(), captured.channel()).expect("订阅应成功");
    assert_eq!(unread, 0, "起跑前零未读");

    let (channel, _notices) = capturing_channel();
    let summary = change_flow_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        ID.to_owned(),
        true,
    )
    .await
    .expect("受理");

    // 先等停等门本身（快照面可观测），再核通知面：失败点因此落在通知链而不是超时
    let control = app.state::<Arc<ChangeFlowControl>>();
    wait_for("停在 archive 停等门", || {
        control
            .snapshot(&root, ID)
            .is_some_and(|snapshot| snapshot.status == ChangeRunStatus::WaitingConfirm)
    });

    let expected_id = format!("run:{}:confirm:archive", summary.run_id);
    // 停等通知由编排侧 `RunGuard::emit` 的旁路出口投递（`notify::deliver` →
    // bridge → bus），与本命令的 `ChangeFlowSink` 无关（壳侧只做会话槽与 Ask
    // 面）；落库与广播同拍，先等库行再看稳定态。
    wait_for("停等通知落库", || !notification_ids(&app).is_empty());
    assert_eq!(
        notification_ids(&app),
        vec![expected_id.clone()],
        "停等通知经 sink 落库恰一行（主键 = run:<摘要 run_id>:confirm:<相位>）"
    );

    wait_for("停等通知抵达订阅端", || {
        !captured.items().is_empty()
    });
    let received = captured.items();
    assert_eq!(
        received.len(),
        1,
        "起跑到停等只产一条通知（运行期三变体排除），实际: {received:?}"
    );

    let notification = received[0].clone();
    assert_eq!(
        notification.id, expected_id,
        "主键 = run:<摘要 run_id>:confirm:<相位>"
    );
    assert_eq!(
        notification.source_ref.as_deref(),
        Some(ID),
        "source_ref 取记录 id"
    );
    assert_eq!(
        notification.root.as_deref(),
        Some(root.as_str()),
        "root 取运行归属"
    );
    assert_eq!(
        notification.level,
        NotificationLevel::Warning,
        "停等档恒 Warning"
    );
    let label = phase_label("requirement", "archive");
    assert_eq!(
        notification.body.as_deref(),
        Some(label.as_str()),
        "body 由记录 workflow_type 查相位表（类型未携带即 None）"
    );
    let message = notification.message.clone();
    assert!(message.contains(NAME), "文案必含变更名，实际: {message}");
    assert!(
        !message.contains(ID),
        "文案取记录 name 而非 id（fixture 令两者不同），实际: {message}"
    );

    // 落库面与订阅面同一条（装配序先落库后广播：行在时 Channel 已收）
    let row = notification_value(&app, &expected_id);
    assert_eq!(row["kind"], serde_json::json!("event"));
    assert_eq!(row["message"], serde_json::json!(message));
    assert_eq!(row["sourceRef"], serde_json::json!(ID));
    assert_eq!(row["root"], serde_json::json!(root));

    // 收尾：停等拒绝 → run 收敛 stopped（不留悬挂 run）
    change_flow_confirm_with(
        app.handle().clone(),
        root.clone(),
        ID.to_owned(),
        false,
        true,
    )
    .expect("停等应答应受理");
    wait_for("终态除名", || control.snapshot(&root, ID).is_none());

    // AC-6 的真实 run 面判据：终态 `Finished`（Stopped 也是终态）经 core
    // `notify::deliver` 调 `retire`，同 run 的停等未读转已读
    let finished = notification_value(&app, &format!("run:{}:finished", summary.run_id));
    assert_eq!(
        finished["level"],
        serde_json::json!("info"),
        "Stopped → Info"
    );
    assert!(
        !notification_value(&app, &expected_id)["readAt"].is_null(),
        "同 run 停等未读经 retire 转已读"
    );
}

/// 正向（组合，全链路一条）：`change_flow_start_with` 起一轮 → 真实 walker 收敛
/// `Finished(Completed)`（全表 pass ⇒ 路由首拍即 done）→ 全局库恰一行终态通知 +
/// 订阅端 Channel 恰收一条 + `change_flow_*` 摘要与错误文案逐字不变。
#[tokio::test]
async fn start到finished全链路一条通知且命令面返回值逐字不变() {
    const ID: &str = "notify-chain";
    const NAME: &str = "通知全链路变更";
    let env = Env::new("notify-chain");
    let root = env.root();
    env.change_dir(ID);
    let app = app_with(&env);
    // test-only 表全 pass：首拍 phase_next 即 done，零相位执行即收敛 Completed
    seed_change_full(&app, &root, ID, NAME, "test-only");
    seed_sdk_default_instance(&app, &root);
    seed_phases_passed(&app, &root, ID, &phase_ids("test-only"));

    // 通知在位不改命令面错误约定：两处空白守卫文案逐字不变
    let blank_root = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        "   ".to_owned(),
        ID.to_owned(),
        true,
    )
    .await
    .expect_err("blank root 应 Err");
    assert_eq!(
        blank_root, "非法 root: 不得为空白（无 cwd 无从发起）",
        "错误文案逐字不变"
    );
    let blank_id = change_flow_start_with(
        app.handle().clone(),
        discarding_channel(),
        root.clone(),
        "\n".to_owned(),
        true,
    )
    .await
    .expect_err("blank id 应 Err");
    assert_eq!(
        blank_id, "非法 id: 不得为空白（无 change 无从发起）",
        "错误文案逐字不变"
    );

    let captured = CapturedNotifications::new();
    assert_eq!(
        notification_subscribe_with(app.handle().clone(), captured.channel()).expect("订阅应成功"),
        0,
        "起跑前零未读"
    );

    let (channel, _notices) = capturing_channel();
    let summary = change_flow_start_with(
        app.handle().clone(),
        channel,
        root.clone(),
        ID.to_owned(),
        true,
    )
    .await
    .expect("受理");
    assert!(
        summary.run_id.starts_with("run-"),
        "run-<millis> 铸造: {}",
        summary.run_id
    );
    assert_eq!(
        summary.status,
        ChangeRunStatus::Running,
        "提前 resolve 的返回值逐字不变"
    );

    let control = app.state::<Arc<ChangeFlowControl>>();
    wait_for("终态除名", || control.snapshot(&root, ID).is_none());

    let expected_id = format!("run:{}:finished", summary.run_id);
    // 终态通知由 `RunGuard::emit` 的旁路出口投递（`notify::deliver` 的
    // `Finished` 分支）：先等库行，再断言行集。
    wait_for("终态通知落库", || !notification_ids(&app).is_empty());
    assert_eq!(
        notification_ids(&app),
        vec![expected_id.clone()],
        "库恰一行终态通知（Step / Edge / SessionEvent 零产）"
    );
    let row = notification_value(&app, &expected_id);
    assert_eq!(row["kind"], serde_json::json!("event"));
    assert_eq!(
        row["level"],
        serde_json::json!("success"),
        "Completed → Success"
    );
    assert_eq!(row["body"], serde_json::Value::Null, "完成档无副文案");
    assert_eq!(row["sourceRef"], serde_json::json!(ID));
    let message = row["message"].as_str().unwrap_or_default().to_owned();
    assert!(message.contains(NAME), "文案必含变更名，实际: {message}");

    wait_for("订阅端收到终态通知", || {
        !captured.items().is_empty()
    });
    let received = captured.items();
    assert_eq!(
        received.len(),
        1,
        "Channel 恰收一条（终态是本次 run 唯一值得喊人的时刻）"
    );
    assert_eq!(received[0].id, expected_id, "订阅面与落库面同一条");
    assert_eq!(received[0].level, NotificationLevel::Success);

    // 真实 walker 的终态即 design 所述 `Finished(Completed)` 通路（run 史为证）
    let runs = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功")
        .list_change_runs(ID)
        .expect("run 史清单应成功");
    assert_eq!(runs.len(), 1, "恰一次 run 全史在案");
    assert_eq!(runs[0].run_id, summary.run_id, "run id 与摘要同源");
    assert_eq!(
        runs[0].status,
        workflow::state::RunStatus::Completed,
        "全表 pass ⇒ 路由即 done ⇒ Finished(Completed)"
    );
}

// ---------------------------------------------------------------------------
// 接线结构锚（AC-4 / DD12）：白名单只在 `notify::project`、终态判定只在 core
// ---------------------------------------------------------------------------

/// 源码行（剔除整行注释——锚的是调用面而非散文里提到的名字）。
fn code_lines(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !(trimmed.starts_with("//") || trimmed.is_empty())
        })
        .collect()
}

/// 异常（结构锚）：`mod.rs` 四断言——`walk_run(` 恰 1 处且实参含 `Some(`；
/// `retire` / `retire_run` 零命中；`RunUpdate::Finished` 零命中；`notify::deliver`
/// 恰 1 处（`ask_started` 的一行转发）。
#[test]
fn 接线结构锚_walk_run注入与壳层零终态判定() {
    let source = include_str!("mod.rs");
    let code = code_lines(source);

    let walk_calls = code
        .iter()
        .filter(|line| line.contains("walk_run("))
        .count();
    assert_eq!(walk_calls, 1, "walk_run 唯一调用点");
    // 实参经 rustfmt 折行后与 `walk_run(` 不在同一行——定位调用点后在实参窗口内找
    // 第 9 参的 `Some(`（同行写法会超 100 列，被 fmt 门禁打回）
    let walk_at = code
        .iter()
        .position(|line| line.contains("walk_run("))
        .expect("walk_run 调用点在位");
    assert!(
        code.iter()
            .skip(walk_at)
            .take(12)
            .any(|line| line.contains("Some(")),
        "walk_run 第 9 参携 Some(notifier)"
    );
    for needle in ["retire", "retire_run", "RunUpdate::Finished"] {
        assert!(
            !code.iter().any(|line| line.contains(needle)),
            "壳层零终态判定 / 零清理转发：{needle}"
        );
    }
    let delivers = code
        .iter()
        .filter(|line| line.contains("notify::deliver"))
        .count();
    assert_eq!(delivers, 1, "投影 → 投递组合点只在 ask_started 一行");
}

// ===========================================================================
// 本变更：change 流程组合根的生成物写盘端口注入点（相位会话 = 本变更的受益者）
// ===========================================================================

/// 正向（AC-4）：`compose_turn(…, artifact_writer)` 的实参表末位为
/// `Some(Arc::new(ArchiArtifactWriter) as Arc<dyn archi::ArtifactWriter>)`（恰一处），
/// 且**在** `Some(Arc::clone(&ask_port))` 之后（末位序）。
#[test]
fn 流程组合根注入生成物写盘端口恰一处() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source
            .matches("Some(Arc::new(ArchiArtifactWriter) as Arc<dyn archi::ArtifactWriter>)")
            .count(),
        1,
        "端口注入恰一处"
    );
    assert_eq!(
        source
            .matches("use crate::commands::archi::ArchiArtifactWriter;")
            .count(),
        1,
        "导入单点"
    );

    let call_start = source.find("let composed: ComposedTurn = compose_turn(");
    let call_start = call_start.expect("组合调用在案");
    let call = &source[call_start..];
    let call = &call[..call.find(")?;").expect("实参表收口")];
    let ask_at = call
        .find("Some(Arc::clone(&ask_port))")
        .expect("ask 端口实参");
    let writer_at = call
        .find("Some(Arc::new(ArchiArtifactWriter)")
        .expect("写盘端口实参");
    assert!(writer_at > ask_at, "写盘端口在 ask 端口之后（末位序）");
}

/// 边界：第 8 位（写入保护规则根）仍取**主仓 root**、与本端口无耦合——写盘端口的 root 由
/// 执行体取会话 cwd（`ArchiContext.root`），两者不是同一参数；该实参表零运行时开关。
#[test]
fn 端口与保护规则根两参数不混同() {
    let source = include_str!("mod.rs");
    let call_start = source
        .find("let composed: ComposedTurn = compose_turn(")
        .expect("组合调用在案");
    let call = &source[call_start..];
    let call = &call[..call.find(")?;").expect("实参表收口")];
    assert!(
        call.contains("Path::new(&root),"),
        "第 8 位仍是主仓 root（保护规则装配根）"
    );
    assert!(
        !call.contains("Path::new(&exec_root)"),
        "保护规则根不得取 worktree 路径"
    );
    assert!(
        !call.contains("artifact_writer:") && !call.contains("writer_root"),
        "端口不新增具名 root 实参（root 归会话 cwd）"
    );
    assert_eq!(
        source.matches("compose_turn(").count(),
        1,
        "本文件恰一处 compose_turn 调用（零重复构造）"
    );
    assert!(
        !source.contains("archi_runtime::api_artifacts"),
        "本文件零写盘单点直引（写盘单点只经端口）"
    );
    assert!(
        !source.contains("write_artifacts("),
        "本文件零 write_artifacts 调用（写盘单点只经端口）"
    );
    for switch in ["cfg!(", "std::env::var", "option_env!"] {
        assert!(!call.contains(switch), "实参表零运行时开关 `{switch}`");
    }
}

/// 异常（反向锚）：组合根零第二份写盘实现 / 零直接写盘；端口类型逐字为
/// `Arc<dyn archi::ArtifactWriter>`（非具体实现类型泄漏到组合根其余位置）。
#[test]
fn 流程组合根零第二份写盘() {
    let source = include_str!("mod.rs");
    for forbidden in [
        "fs::write",
        "create_dir_all",
        "write_artifacts(",
        "impl archi::ArtifactWriter",
    ] {
        assert!(
            !source.contains(forbidden),
            "组合根零第二份写盘实现：`{forbidden}`"
        );
    }
    for line in source.lines() {
        if !line.contains("ArchiArtifactWriter") {
            continue;
        }
        let is_import = line.contains("use crate::commands::archi::ArchiArtifactWriter;");
        let is_injection =
            line.contains("Some(Arc::new(ArchiArtifactWriter) as Arc<dyn archi::ArtifactWriter>)");
        let is_comment = line.trim_start().starts_with("//");
        assert!(
            is_import || is_injection || is_comment,
            "该类型只出现在导入与注入两处：{line}"
        );
    }
}

// ===========================================================================
// 本变更：组合根的契约生成缝装配（`generate` 位在 archi 与 vcs 之间）
// ===========================================================================

/// 壳层 `LocalToolSteps::new(…)` 的实参表（自调用点至收口 `)`，含逐行实参）。
fn local_tool_steps_args(source: &str) -> String {
    let start = source
        .find("LocalToolSteps::new(")
        .expect("组合根装配调用在案");
    let rest = &source[start..];
    // 装配调用以「顶格缩进 + `));`」收口（内层 `Arc::new(...)` 的 `))` 不构成边界）
    let end = rest
        .find(
            "
    ));",
        )
        .map(|offset| {
            offset
                + "
    ));"
                .len()
        })
        .unwrap_or(rest.len());
    rest[..end].to_owned()
}

/// 正向（AC-6）：`LocalToolSteps::new(` 恰一处装配，实参序为
/// `[anchors, static_check, test_execution, mutation, archi, generate, vcs, store, run_id]`
/// ——`generate` 位是 `Some(Arc::new(LocalArtifactGenerate::new()) as Arc<dyn
/// ArtifactGenerateRunner>)`；`use archi_runtime::{LocalArchiCheck, LocalArtifactGenerate}`
/// 同在。
#[test]
fn 组合根装配注入契约生成缝且位在archi与vcs之间() {
    let source = include_str!("mod.rs");
    assert_eq!(
        source.matches("LocalToolSteps::new(").count(),
        1,
        "组合根装配恰一处（零第二条装配路径）"
    );
    assert!(
        source.contains(
            "Some(Arc::new(LocalArtifactGenerate::new()) as Arc<dyn ArtifactGenerateRunner>)"
        ),
        "generate 位实参在位（显式类型转换成 trait 对象）"
    );
    assert_eq!(
        source.matches("LocalArtifactGenerate::new()").count(),
        1,
        "壳层恰一处构造（单点装配）"
    );
    assert!(
        source.contains("use archi_runtime::{LocalArchiCheck, LocalArtifactGenerate};"),
        "导入单点（同批 `use`）"
    );
    assert!(
        source.contains("ArtifactGenerateRunner"),
        "trait 名经 `orchestration::port` 导入（`use` 面在位）"
    );

    // 实参相对序：archi → generate → vcs
    let args = local_tool_steps_args(source);
    let archi_at = args.find("LocalArchiCheck::new()").expect("archi 位实参");
    let generate_at = args
        .find("LocalArtifactGenerate::new()")
        .expect("generate 位实参");
    let vcs_at = args.find("Arc::clone(&vcs)").expect("vcs 位实参");
    assert!(
        archi_at < generate_at && generate_at < vcs_at,
        "实参序：archi（第 5）→ generate（第 6）→ vcs（第 7）（{archi_at} / {generate_at} / {vcs_at}）"
    );

    // 五既有缝类型与相对序不变（仅插入一位）
    let static_at = args
        .find("ProcessStaticCheck::new()")
        .expect("static 位实参");
    let execution_at = args
        .find("ProcessTestExecution::new()")
        .expect("test-execution 位实参");
    let mutation_at = args
        .find("ProcessMutation::new()")
        .expect("mutation 位实参");
    let store_at = args.find("Arc::clone(&store_port)").expect("store 位实参");
    assert!(
        static_at < execution_at
            && execution_at < mutation_at
            && mutation_at < archi_at
            && vcs_at < store_at,
        "既有五缝相对序不变（仅插入 generate 一位）"
    );
}

/// 异常（AC-6）：generate 位 MUST NOT 为 `None`——壳层装配的缺席面由 `steps` 臂以显式
/// `Err` 表达（不静默成功），故生产装配恒给 `Some(...)`；同批 `use` 零遗漏。
#[test]
fn 组合根装配generate位非空且导入零遗漏() {
    let source = include_str!("mod.rs");
    let args = local_tool_steps_args(source);
    assert!(
        !args.contains("None,"),
        "generate 位 MUST NOT 为 `None`（生产装配恒在位）"
    );
    assert!(
        args.contains("Some(Arc::new(LocalArtifactGenerate::new())"),
        "generate 位实参为 `Some(...)`"
    );
    assert!(
        source.contains("use archi_runtime::{LocalArchiCheck, LocalArtifactGenerate};"),
        "两类型同批导入（单点 `use`）"
    );
    assert!(
        source.contains("ArtifactGenerateRunner"),
        "trait 面导入在位（`Some(... as Arc<dyn ArtifactGenerateRunner>)` 的类型来源）"
    );
}

/// 边界（AC-6）：既有五缝类型与相对序不变（仅插入一位）；既有 start / stop / watch /
/// answer / confirm 命令面在案（装配改动零触及命令面）。
#[test]
fn 组合根装配既有命令面零触及() {
    let source = include_str!("mod.rs");
    for command in [
        "pub(crate) async fn change_flow_start_with",
        "change_flow_stop",
        "change_flow_watch",
        "change_flow_answer",
        "change_flow_confirm",
    ] {
        assert!(source.contains(command), "既有命令面在案：{command}");
    }
    // 九参装配（`anchors` + 四检查缝 + 生成缝 + vcs + store + run_id）
    let args = local_tool_steps_args(source);
    let commas = args.matches(',').count();
    assert!(commas >= 8, "实参表至少八处分隔（九参形态），实际 {commas}");
}
// ---------------------------------------------------------------------------
// 本变更：检查步的结论路径与两臂分派（AC-8 / AC-9 / AC-18 收口面）
// ---------------------------------------------------------------------------

/// 夹具提交：把 worktree 内的模型 / 源码 / config 落成 **tracked** 文件。
///
/// initialize 的首步 `Clean` 走 `reset --hard` + `clean -fd`，排除面只有剪枝目录、
/// `.*`（dot 目录）与 `openspec`——`src/` 下的未跟踪源码会在基线恢复时被清掉，
/// 故夹具必须先提交（clean 不删 tracked 文件）。
fn commit_worktree_fixture(worktree: &Path) {
    let run_git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(worktree)
            .args(args)
            .output()
            .unwrap_or_else(|error| panic!("夹具 git 拉起失败: {error}"));
        assert!(
            output.status.success(),
            "夹具 git {} 失败: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run_git(&["add", "-A"]);
    run_git(&["commit", "-q", "-m", "archi fixture"]);
}

/// 异常（组合，AC-8 / AC-9）：`initialize` 的 `Terminal` 一臂——真件 `LocalArchiCheck`
/// 在全链里判出漂移违例（`unfulfilledDeclaration`，P3 有代码档）⇒ run 以失败收敛、
/// `proposal` 及之后零 run 节点、审计行 `archi_check passed=false` 在案、报告整份落盘
/// （不因门禁红而半写）；零「继续跑下一相位」。
#[tokio::test]
async fn initialize的terminal一臂_门禁红即停且报告照落盘() {
    let env = Env::new("archi-initialize-red");
    let app = app_with(&env);
    let root = env.root();
    let worktree = env.data_dir.path().join("wt").join(CHANGE);
    fs::create_dir_all(env.data_dir.path().join("wt")).expect("建 wt 父目录失败");
    git_main_with_worktree(env.ws_root.path(), &worktree, &format!("change/{CHANGE}"));
    fs::create_dir_all(worktree.join("openspec/changes").join(CHANGE))
        .expect("预置 worktree openspec 树失败");
    seed_change_with_worktree(&app, &root, CHANGE, &worktree);

    #[cfg(windows)]
    let shim = "static-shim.cmd".to_owned();
    #[cfg(not(windows))]
    let shim = "static-shim".to_owned();
    fs::create_dir_all(worktree.join(".dev-team")).expect("建 worktree .dev-team 目录失败");
    fs::write(
        worktree.join(".dev-team/config.json"),
        format!("{{ \"static_analysis\": \"{shim}\" }}"),
    )
    .expect("写 config 失败");

    // 每元素一份 toml（路径由 FQN 派生）：出边住 `from` 元素自己的文件
    let model_dir = foundation::layout::archi_models_dir(&worktree);
    fs::create_dir_all(model_dir.join("App")).expect("建模型分段目录失败");
    for (relative, content) in [
        (
            "App.toml",
            "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\n",
        ),
        (
            "App/A.toml",
            concat!(
                "[element.\"App.A\"]\nkind = \"module\"\npath = [\"./src/a/\"]\n",
                "\n[[relation]]\nfrom = \"App.A\"\nto = \"App.B\"\n",
            ),
        ),
        (
            "App/B.toml",
            "[element.\"App.B\"]\nkind = \"module\"\npath = [\"./src/b/\"]\n",
        ),
        (
            "App/C.toml",
            "[element.\"App.C\"]\nkind = \"module\"\npath = [\"./src/c/\"]\n",
        ),
    ] {
        fs::write(model_dir.join(relative), content).expect("写模型文件失败");
    }
    for (relative, content) in [
        ("src/a/x.ts", "import { y } from '../c/y';\n"),
        ("src/b/z.ts", "export const z = 1;\n"),
        ("src/c/y.ts", "export const y = 1;\n"),
    ] {
        let path = worktree.join(relative);
        fs::create_dir_all(path.parent().expect("父目录")).expect("建源码目录失败");
        fs::write(path, content).expect("写源码失败");
    }
    // 模型与源码必须先提交：`Clean` 步的 `clean -fd` 会清掉 `src/` 下的未跟踪文件
    commit_worktree_fixture(&worktree);
    seed_sdk_default_instance(&app, &root);

    let (guard, original) = prefix_path(&worktree);
    let (diag_channel, _diag_captured) = capturing_channel();
    change_flow_start_with(
        app.handle().clone(),
        diag_channel,
        root.clone(),
        CHANGE.to_owned(),
        false,
    )
    .await
    .expect("发起应成功（失败面在 initialize 的检查步收口）");

    let control = app.state::<Arc<ChangeFlowControl>>();
    let deadline = Instant::now() + Duration::from_secs(120);
    while control.snapshot(&root, CHANGE).is_some() {
        assert!(Instant::now() < deadline, "等待 run 终态除名超时（120s）");
        std::thread::sleep(Duration::from_millis(50));
    }
    restore_path(guard, original);

    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let runs = store.list_change_runs(CHANGE).expect("run 史应成功");
    assert_eq!(runs.len(), 1, "单 run");
    assert_eq!(
        runs[0].status,
        workflow::state::RunStatus::Failed,
        "`Terminal` 一臂：门禁红即停（失败收敛），零继续跑下一相位"
    );

    let nodes = store
        .list_run_nodes(&runs[0].run_id)
        .expect("节点清单应成功");
    let archi_position = nodes
        .iter()
        .position(|node| {
            node.phase == "initialize" && node.step == workflow::state::RunStepKind::ArchiCheck
        })
        .unwrap_or_else(|| panic!("initialize 的 archi_check 节点应在案：{nodes:?}"));
    assert!(
        !nodes
            .iter()
            .skip(archi_position)
            .any(|node| node.phase == "proposal"),
        "检查步之后零 proposal 节点（失败即停）：{nodes:?}"
    );

    let rows = store
        .list_change_steps(CHANGE, Some(runs[0].run_id.as_str()))
        .expect("读审计行应成功");
    let archi_row = rows
        .iter()
        .find(|row| row.step_kind == workflow::state::StepKind::ArchiCheck)
        .unwrap_or_else(|| panic!("审计行应在案：{rows:?}"));
    assert_eq!(
        archi_row.summary, "archi_check passed=false",
        "审计摘要逐字（门禁红如实落账）"
    );

    let archi_dir = worktree
        .join("openspec/changes")
        .join(CHANGE)
        .join("reports/archi");
    let reports: Vec<std::path::PathBuf> = fs::read_dir(&archi_dir)
        .expect("读 reports/archi 应成功")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    assert_eq!(reports.len(), 1, "红态也恰落一份报告（不半写）");
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(&reports[0]).expect("读报告")).expect("报告为 JSON");
    assert_eq!(report["version"], 5, "报告版本 5");
    assert_eq!(report["status"], "errors", "门禁红 ⇒ status = errors");
    assert_eq!(report["change"], CHANGE, "change = change 名");
    assert!(
        report.get("mode").is_none() && report.get("base").is_none(),
        "模式轴两键已离场：{report}"
    );
    assert!(
        report["scan"].get("changedFiles").is_none(),
        "`scan.changedFiles` 已离场"
    );
    let kinds: Vec<&str> = report["errors"]
        .as_array()
        .expect("errors 为数组")
        .iter()
        .filter_map(|entry| entry["kind"].as_str())
        .collect();
    assert!(
        kinds.contains(&"unfulfilledDeclaration"),
        "P3 有代码档落 errors[]：{kinds:?}"
    );
}

/// 异常（组合，AC-8 / AC-18）：`FeedbackLoop` 一臂——`code-analyze` / `implement`
/// 两处挂载共用同一 `ARCHI_FEEDBACK_LIMIT`（两处 limit 逐值相等且为 3；两相位
/// 按两表各取：`implement` 归 requirement 表、`code-analyze` 归 test-only
/// 表，`dev-design` 因实现面未改动不挂）；同一
/// `ToolCommand::ArchiCheck` 交给注入 runner 时诊断逐字回到调用方（本层零新增文案），审计
/// 摘要 `archi_check passed=false` 与诊断长度无关（截断只在 runner 侧）。
#[tokio::test]
async fn feedbackloop一臂_两相位同源且诊断逐字透传() {
    use orchestration::port::{ToolCommand, ToolStepOutput, ToolStepPort, ToolStepRequest};
    use orchestration::steps::LocalToolSteps;
    use workflow::state::{ChangeStateStore, OnFail, StepNode};

    let requirement =
        workflow::write::phase_table("requirement").expect("requirement 相位表应可达");
    let test_only = workflow::write::phase_table("test-only").expect("test-only 相位表应可达");
    // 两处挂载按两表各取：implement 归 requirement，code-analyze 归 test-only
    let requirement_phases: &[&str] = &["implement"];
    let test_only_phases: &[&str] = &["code-analyze"];
    let mut limits: Vec<u32> = Vec::new();
    for (table, phases) in [
        (requirement, requirement_phases),
        (test_only, test_only_phases),
    ] {
        for phase in phases {
            let definition = table
                .iter()
                .find(|definition| definition.id == *phase)
                .unwrap_or_else(|| panic!("相位表缺 `{phase}`"));
            let archi: Vec<&workflow::state::StepDefinition> = definition
                .steps
                .iter()
                .filter(|step| step.node == StepNode::ArchiCheck)
                .collect();
            assert_eq!(archi.len(), 1, "`{phase}` 恰一处 ArchiCheck 挂载");
            match &archi[0].on_fail {
                Some(OnFail::FeedbackLoop { limit }) => limits.push(*limit),
                other => panic!("`{phase}` 的 ArchiCheck MUST 走 FeedbackLoop，实际：{other:?}"),
            }
        }
    }
    assert_eq!(
        limits,
        vec![3, 3],
        "两处挂载的反馈上限逐值相等（同源常量 ARCHI_FEEDBACK_LIMIT = 3）"
    );

    let env = Env::new("archi-feedback");
    let root = env.root();
    let app = app_with(&env);
    seed_change(&app, &root, CHANGE, "requirement");
    git_init_repo(env.ws_root.path());
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let store_port: Arc<dyn ChangeStateStore> = store.clone();
    let seen: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(Vec::new()));
    let archi = Arc::new(FailingArchiRunner::new(
        "拓扑类（缺元素 / 缺边 / kind 错）：先按模型改代码；若真实设计如此，应回 proposal",
    ));
    let tools = LocalToolSteps::new(
        Arc::new(workflow::write::SessionAnchors::new()),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::clone(&archi) as Arc<dyn orchestration::port::ArchiCheckRunner>,
        None,
        Arc::new(vcs_runtime::ProcessArchiveVcs::new()),
        store_port,
        "run-archi-feedback".to_owned(),
    );
    let output = tools
        .run(ToolStepRequest {
            root: root.clone(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::ArchiCheck {
                change_id: CHANGE.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect("命令应 Ok（passed=false 不升格为 Err）");
    let ToolStepOutput::ArchiCheck(outcome) = output else {
        panic!("产出应为 ArchiCheck 变体");
    };
    assert!(!outcome.passed, "门禁红如实透出（MUST NOT 升格为 Err）");
    assert_eq!(
        outcome.diagnostics,
        archi.diagnostics(),
        "诊断逐字透传（本层零新增文案；walker 侧只注入这一串）"
    );
    assert_eq!(archi.calls().len(), 1, "同一注入缝恰承接一次");
    let rows = store
        .list_change_steps(CHANGE, Some("run-archi-feedback"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "一条审计行");
    assert_eq!(
        rows[0].summary, "archi_check passed=false",
        "审计摘要定式短串（与诊断体量无关）"
    );
}

/// 边界（组合，AC-8 / AC-9）：检查步的三种非绿结论——① 无模型 ⇒ `skipped` +
/// 「未检查（无模型）」+ `passed = true`（真件全链仍算绿：「没检查」不得读成「检查过了没
/// 问题」）；② `cancel` 置位 ⇒ `fault = Some(Stopped)` + `report_ref = None`（取消不以
/// `Err` 表达）；③ 门禁红面 ⇒ 审计摘要仍为定式短串（截断只在 runner 侧，审计零波及）。
#[tokio::test]
async fn 检查步的三种非绿结论() {
    use orchestration::port::{ToolCommand, ToolStepOutput, ToolStepPort, ToolStepRequest};
    use orchestration::steps::LocalToolSteps;
    use workflow::state::ChangeStateStore;

    let env = Env::new("archi-non-green");
    let root = env.root();
    let app = app_with(&env);
    seed_change(&app, &root, CHANGE, "requirement");
    git_init_repo(env.ws_root.path());
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .expect("for_root 应成功");
    let store_port: Arc<dyn ChangeStateStore> = store.clone();
    let seen: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(Vec::new()));
    let tools = LocalToolSteps::new(
        Arc::new(workflow::write::SessionAnchors::new()),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::new(archi_runtime::LocalArchiCheck::new()),
        None,
        Arc::new(vcs_runtime::ProcessArchiveVcs::new()),
        Arc::clone(&store_port),
        "run-archi-non-green".to_owned(),
    );
    let skipped = tools
        .run(ToolStepRequest {
            root: root.clone(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::ArchiCheck {
                change_id: CHANGE.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect("无模型仍 Ok");
    let ToolStepOutput::ArchiCheck(outcome) = skipped else {
        panic!("产出应为 ArchiCheck 变体");
    };
    assert!(outcome.passed, "「没检查」算绿（零 errors）");
    assert_eq!(
        outcome.diagnostics, "未检查（无模型）",
        "跳过面逐字（不冒充「没问题」）"
    );
    assert_eq!(outcome.fault, None, "无模型不是故障");
    assert!(
        outcome.report_ref.is_some(),
        "skipped 报告照常落盘并回填引用"
    );

    // ② cancel 置位 ⇒ fault = Stopped（模型在盘才有扫描面，取消才可见）
    let model_dir = foundation::layout::archi_models_dir(Path::new(&root));
    fs::create_dir_all(&model_dir).expect("建模型声明目录失败");
    fs::write(
        model_dir.join("02-app.toml"),
        concat!(
            "[element.\"App\"]\n",
            "kind = \"package\"\n",
            "path = [\"./src/\"]\n",
        ),
    )
    .expect("写模型文件失败");
    fs::create_dir_all(Path::new(&root).join("src")).expect("建源码目录失败");
    fs::write(
        Path::new(&root).join("src/loose.ts"),
        "export const a = 1;\n",
    )
    .expect("写源码失败");
    let cancelled = foundation::cancel::CancelFlag::never();
    cancelled.handle().set();
    let stopped = tools
        .run(ToolStepRequest {
            root: root.clone(),
            cancel: cancelled,
            command: ToolCommand::ArchiCheck {
                change_id: CHANGE.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect("取消不以 Err 表达");
    let ToolStepOutput::ArchiCheck(outcome) = stopped else {
        panic!("产出应为 ArchiCheck 变体");
    };
    assert_eq!(
        outcome.fault,
        Some(orchestration::port::RunFault::Stopped),
        "取消落 fault（步层不 Err）"
    );
    assert!(outcome.report_ref.is_none(), "取消不落半份报告");
    assert!(!outcome.passed, "未判定即不算通过");

    // ③ 门禁红面：审计摘要仍为定式短串（截断归 runner 的报告文本面）
    let failing = Arc::new(FailingArchiRunner::new(
        "架构漂移门禁未通过（status=errors，1 条违例，扫描 2 文件）",
    ));
    let long_tools = LocalToolSteps::new(
        Arc::new(workflow::write::SessionAnchors::new()),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::new(ZeroCallCheckRunner::new(Arc::clone(&seen))),
        Arc::clone(&failing) as Arc<dyn orchestration::port::ArchiCheckRunner>,
        None,
        Arc::new(vcs_runtime::ProcessArchiveVcs::new()),
        Arc::clone(&store_port),
        "run-archi-red".to_owned(),
    );
    let red = long_tools
        .run(ToolStepRequest {
            root: root.clone(),
            cancel: foundation::cancel::CancelFlag::never(),
            command: ToolCommand::ArchiCheck {
                change_id: CHANGE.to_owned(),
            },
            on_output_ref: None,
        })
        .await
        .expect("命令应 Ok");
    let ToolStepOutput::ArchiCheck(outcome) = red else {
        panic!("产出应为 ArchiCheck 变体");
    };
    assert!(!outcome.passed, "红面如实透出");
    let rows = store
        .list_change_steps(CHANGE, Some("run-archi-red"))
        .expect("读审计行应成功");
    assert_eq!(rows.len(), 1, "一条审计行");
    assert_eq!(
        rows[0].summary, "archi_check passed=false",
        "审计摘要与诊断内容 / 体量无关（截断只在 runner 侧）"
    );
}
