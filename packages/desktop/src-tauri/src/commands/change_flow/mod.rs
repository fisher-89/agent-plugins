use std::path::Path;
use std::sync::Arc;

#[cfg(test)]
mod mod_test;

use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use ::agent::{AskRegistry, PromptQueue, SessionStreamRegistry, SteerRegistry, StopRegistry};
use agent_runtime::{compose_turn, ComposedTurn, KernelWorkerPort};
use archi_runtime::{LocalArchiCheck, LocalArtifactGenerate};
use checks_runtime::{ProcessMutation, ProcessStaticCheck, ProcessTestExecution};
use orchestration::control::notify::{self, NotifyContext, RunNotifier};
use orchestration::control::ChangeFlowControl;
use orchestration::port::{
    ArchiveVcsPort, ArtifactGenerateRunner, AskPort, RunEventSink, RunHistoryPort, ToolStepPort,
    WorkerAgentPort, WorkflowSnapshotPort,
};
use orchestration::run::run_history::StoreRunHistory;
use orchestration::run::snapshot::StoreSnapshot;
use orchestration::run::walker::{new_run_id, walk_run};
use orchestration::state::{
    AskPayload, ChangeRunStatus, ChangeRunSummary, RunNotice, RunRequest, RunUpdate,
};
use orchestration::steps::LocalToolSteps;
use store::WorkspaceStores;
use vcs_runtime::ProcessArchiveVcs;
use workflow::state::ChangeStateStore;
use workflow::write::{phase_table, SessionAnchors};

use crate::commands::archi::ArchiArtifactWriter;
use crate::commands::notifications::{NotificationBridge, NotificationBus};

/// 归档停止点相位名（归档为独立手动执行门：run 走完全部前序路由相位（requirement
/// 9 个 = initialize + 8、test-only 6 个 = initialize + 5）后必停等确认一次才进
/// 入本相位——「按指定 phase 停止」的固定停止点）。
const STOP_BEFORE_ARCHIVE: &str = "archive";

/// 当前 UTC unix 毫秒（run 发起时刻铸造点；时钟早于 epoch 取 0，不 panic——
/// `begin_run` / `RunRequest.started_at` 同值，corpus 确定性由测试注入承载）。
fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// 参数显式格式检查：空/空白串不进入库解析 / 注册表链路（与 exec 轨道同
/// 口径，本模块内聚一份避免跨命令组暴露私有件）。
fn is_blank(value: &str) -> bool {
    value.trim().is_empty()
}

/// run 事件出口的注册表桥：WorkerAgent 会话事件（早于 turn 收口）据此先行
/// 同步 run 会话槽（停止寻址）与广播总线（Channel 由订阅转发任务回流）。
/// 复合键（workspace root, change id）随行（D10）。
///
/// 只承载 **Ask 面与会话槽**：`Ask` 不经 `RunEventSink`（它由引擎门面走
/// [`AskPort::ask_started`]），而 `ConfirmWait` / `Finished` 由编排侧
/// `RunGuard::emit` 直落旁路出口——本结构不碰事件轨，只把同一出口
/// （`notifier`）透给 ask 面。
struct ChangeFlowSink {
    root: String,
    change_id: String,
    control: Arc<ChangeFlowControl>,
    /// 事件轨出口（run 级一次构造：与 `walk_run` 收到的是同一个 `Arc`）。
    notifier: Arc<dyn RunNotifier>,
}

impl RunEventSink for ChangeFlowSink {
    fn emit(&self, update: RunUpdate) {
        if let RunUpdate::SessionEvent { session_id, .. } = &update {
            self.control
                .set_session(&self.root, &self.change_id, Some(session_id.clone()));
        }
        self.control.publish(&self.root, &self.change_id, update);
    }
}

/// ask 编排状态面：同一 sink 的两 trait 视图（`RunEventSink` 给 worker、
/// `AskPort` 给引擎门面）——ask 的状态广播与 run 的状态广播同源。
impl AskPort for ChangeFlowSink {
    fn ask_started(&self, ask: AskPayload) {
        // `Ask` 不经 `emit`：投影与终态清理的判定只在 `notify::deliver`（白名单
        // 只在投影里，壳层零按变体过滤、零文案）；旁路先于广播
        let update = RunUpdate::Ask { ask };
        notify::deliver(&update, self.notifier.as_ref(), now_millis());
        self.control.publish(&self.root, &self.change_id, update);
    }

    fn ask_resolved(&self) {
        self.control.resolve_ask(&self.root, &self.change_id);
    }
}

#[tauri::command]
#[specta::specta]
pub async fn change_flow_start(
    app: AppHandle,
    on_event: Channel<RunNotice>,
    root: String,
    id: String,
    auto_next_phase: bool,
) -> Result<ChangeRunSummary, String> {
    change_flow_start_with(app, on_event, root, id, auto_next_phase).await
}

/// [`change_flow_start`] 的泛型测试缝（生产注入 Wry 句柄、测试注入
/// MockRuntime 句柄，沿 `agent_start_with` 先例）。
pub(crate) async fn change_flow_start_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    on_event: Channel<RunNotice>,
    root: String,
    id: String,
    auto_next_phase: bool,
) -> Result<ChangeRunSummary, String> {
    if is_blank(&root) {
        return Err("非法 root: 不得为空白（无 cwd 无从发起）".to_owned());
    }
    if is_blank(&id) {
        return Err("非法 id: 不得为空白（无 change 无从发起）".to_owned());
    }
    // 前置校验 1：目标 change 已建档（db `ChangeRecord` 在案，按 id 读记录；
    // 未建档不可发起，显式拒绝）
    let stores = app.state::<WorkspaceStores>();
    let store = stores.for_root(&root).map_err(|e| e.to_string())?;
    let record = store
        .find_change_record(&id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("change \"{id}\" 未建档（无 ChangeRecord），无从编排"))?;
    // 前置校验 2：workflow_type 命中相位表（`requirement` / `test-only` 出线
    // 放行；写面相位表 None → 显式拒绝——未知类型拒绝优于相位机半途报错，
    // MUST NOT 静默按 requirement 跑）
    if phase_table(&record.workflow_type).is_none() {
        return Err(format!(
            "仅支持 requirement / test-only 工作流（change \"{}\" 的 workflow_type 为 \"{}\"）",
            record.name, record.workflow_type
        ));
    }
    // 前置校验 3：exec root 解析（design D9 双 root 拆分）——`record.exec_root()`
    // 单点（`exec_root` 列缺省回落 `worktree`）给出 change 工作面根（会话 cwd /
    // 工件根 / 检查器执行目录），is_dir 存在性校验（目录被手动删除后发起点一行
    // 显式 Err 优于深埋在引擎 cwd 的失败）；worktree 缺席（legacy）→ 主 workspace
    // root。store 半边恒 workspace root（双 root 不变量——worktree 路径不进
    // `for_root`）
    let exec_root = match record.exec_root().map(str::to_owned) {
        Some(exec_root) if Path::new(&exec_root).is_dir() => exec_root,
        Some(exec_root) => {
            return Err(format!(
                "执行根目录不存在（可能已被手动删除）: {exec_root}；\
                 请恢复目录或手动清理后重建 change"
            ));
        }
        None => root.clone(),
    };
    // 前置校验 4：无并行 run（begin_run 复合键冲突检测——同 workspace 同
    // change 二次发起 Err，异 workspace 同名不误拒）。归档已是本 run 的末相位
    //（archive，stop-before-archive 手动门），无独立归档链互斥面
    let control = Arc::clone(app.state::<Arc<ChangeFlowControl>>().inner());
    let run_id = new_run_id();
    // 发起时刻铸造（run 运行史 started_at / 注册表条目同值——corpus 确定性
    // 由命令携带时间戳保证，design D5）
    let started_at = now_millis();
    let guard = control.begin_run(&root, &id, run_id.clone(), started_at)?;

    // 组合根装配（run 作用域一次）：组合 turn + 三 port + 快照源 + 事件桥
    // + run 级会话锚点（每 run 一个实例，W7）+ store 缝（写面落库 / 快照
    // db 读源共用 `for_root` 实例；compose 注入 workspace root 实例——cwd
    // 半边经 turn 通道携带 exec root）+ run 落库缝（每 run 两写：
    // walk_run 起点第一写 running 行 / 终态出口第二写整包，D5）
    let registry = Arc::clone(app.state::<Arc<StopRegistry>>().inner());
    let streams = Arc::clone(app.state::<Arc<SessionStreamRegistry>>().inner());
    let ask_registry = Arc::clone(app.state::<Arc<AskRegistry>>().inner());
    // steer 注入注册表同址取出（与 ask 成组进组合根；流程会话同走该通道）
    let steer_registry = Arc::clone(app.state::<Arc<SteerRegistry>>().inner());
    // 通知扇出点（全局库实例，进程级单对象）：五值随 bridge 携带，投影零额外
    // store 查询（root / change id / 变更名 / run id / 工作流类型全是本函数的
    // 既有局部量）
    let bus = Arc::clone(app.state::<Arc<NotificationBus>>().inner());
    let notifier: Arc<dyn RunNotifier> = Arc::new(NotificationBridge::new(
        NotifyContext {
            root: root.clone(),
            change_id: id.clone(),
            change_name: record.name.clone(),
            run_id: run_id.clone(),
            workflow_type: record.workflow_type.clone(),
        },
        bus,
    ));
    // sink 同一实例两 trait 视图：`RunEventSink` 给 worker、`AskPort` 给引擎门面
    // ——ask 的状态广播与 run 的状态广播同源（故构造先于组合根）
    let sink_impl = Arc::new(ChangeFlowSink {
        root: root.clone(),
        change_id: id.clone(),
        control: Arc::clone(&control),
        notifier: Arc::clone(&notifier),
    });
    let sink: Arc<dyn RunEventSink> = Arc::clone(&sink_impl) as Arc<dyn RunEventSink>;
    let ask_port: Arc<dyn AskPort> = sink_impl;
    // 当前运行版本（`tauri.conf.json` 经 `../package.json` 跟随，即真实运行版本）：
    // 随快照正文的运行版本段进会话系统提示词
    let app_version = app.package_info().version.to_string();
    let composed: ComposedTurn = compose_turn(
        stores.inner(),
        Arc::clone(&registry),
        streams,
        ask_registry,
        steer_registry,
        Arc::clone(&store),
        None,
        // 写入保护规则装配根 = **主仓 root**（工作区配置权威所在）；
        // MUST NOT 传 `exec_root` / worktree 路径
        Path::new(&root),
        Some(Arc::clone(&ask_port)),
        // 协议写盘端口：写盘单点的唯一实现，本处是 change 流程相位会话的注入点
        Some(Arc::new(ArchiArtifactWriter) as Arc<dyn archi::ArtifactWriter>),
        &app_version,
    )?;
    // 排队 prompt 表（进程级单表，与 agent_queue_prompt 命令共用）：worker 软停止
    // 收口后从这里取队首续跑，walker 只看到最终一轮结果
    let queue = Arc::clone(app.state::<Arc<PromptQueue>>().inner());
    let worker: Arc<dyn WorkerAgentPort> =
        Arc::new(KernelWorkerPort::new(composed, sink).with_prompt_queue(queue));
    let anchors = Arc::new(SessionAnchors::new());
    let store_port: Arc<dyn ChangeStateStore> = store; // Arc<Store> → port 缝对象
    let history: Arc<dyn RunHistoryPort> = Arc::new(StoreRunHistory::new(Arc::clone(&store_port)));
    // vcs 执行缝装配（walker 第三缝）：归档 git 步（commit / rebase / merge /
    // finalize）与前置探测（current_branch / branch_merged）经 `ArchiveVcsPort`
    // 进程 spawn 执行，spawn 驻 infra/vcs（core 零 spawn 红线）；同一实例注入
    // LocalToolSteps（Preflight 探测）与 walk_run（git 步直调）。Node 版本锚 =
    // change 执行根：worktree 全域提交在 git 落位根执行，子目录 workspace 的
    // `.node-version` 在其下 workspace 子目录（git 根向上回溯命不中），提交
    // 进程须经执行根锚定才能让 git hooks 用上 workspace 指定的 node/pnpm
    let vcs: Arc<dyn ArchiveVcsPort> =
        Arc::new(ProcessArchiveVcs::new().with_node_root(&exec_root));
    // checks 执行器装配：static-check 默认即 `ExecOutput::Recorded`（change name
    // 由 steps 消费点解析后传入，单一交错 `.log` 经 infra/exec 单点落盘并回填
    // output_ref）；test-execution 报告全量落 change 报告目录树并携 exec_id 回
    // 查引用（同锚同口径）——输出记录单点驻 infra/exec，本组合根零记录逻辑
    let tools: Arc<dyn ToolStepPort> = Arc::new(LocalToolSteps::new(
        Arc::clone(&anchors),
        Arc::new(ProcessStaticCheck::new()),
        Arc::new(ProcessTestExecution::new()),
        Arc::new(ProcessMutation::new()),
        // 架构漂移门禁：判定全在 archi，本层只落盘 + 派生 outcome
        Arc::new(LocalArchiCheck::new()),
        // 协议格式整理：dev-design 相位的确定性步；规则管道与写盘都委托 infra 既有单点
        Some(Arc::new(LocalArtifactGenerate::new()) as Arc<dyn ArtifactGenerateRunner>),
        Arc::clone(&vcs),
        Arc::clone(&store_port),
        run_id.clone(),
    ));
    let snapshot: Arc<dyn WorkflowSnapshotPort> = Arc::new(StoreSnapshot::new(
        exec_root.clone(),
        Arc::clone(&store_port),
    ));
    let request = RunRequest {
        root: exec_root,
        // 主仓锚（双 root 拆分）：归档相位 git 步 / layout 解析恒主 workspace
        // root（worktree 为 exec root 时亦然）
        main_root: root.clone(),
        // git 步与回收的唯一锚（host）：MUST NOT 从 `root`（执行根）反推——
        // 子目录 workspace 下两者恒不等
        worktree: record.worktree.clone(),
        change_id: id.clone(),
        run_id: run_id.clone(),
        auto_next_phase,
        stop_before: Some(STOP_BEFORE_ARCHIVE.to_owned()),
        started_at,
    };

    // 提前 resolve：run_id 立即可知，变更通知经 Channel 流出（订阅先行于
    // walker 启动；kind-only Notice——通知仅失效信号，查询结果权威）
    let updates = control
        .subscribe(&root, &id)
        .ok_or_else(|| "run 订阅失败（注册表条目缺失）".to_owned())?;
    spawn_channel_forward(on_event, updates);
    tauri::async_runtime::spawn(async move {
        let _ = walk_run(
            worker,
            tools,
            vcs,
            snapshot,
            history,
            control,
            guard,
            request,
            Some(notifier),
        )
        .await;
    });
    Ok(ChangeRunSummary {
        run_id,
        status: ChangeRunStatus::Running,
    })
}

#[tauri::command]
#[specta::specta]
pub fn change_flow_stop(app: AppHandle, root: String, id: String) -> Result<(), String> {
    change_flow_stop_with(app, root, id)
}

/// [`change_flow_stop`] 的泛型测试缝。
pub(crate) fn change_flow_stop_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    id: String,
) -> Result<(), String> {
    if is_blank(&root) || is_blank(&id) {
        // miss 幂等：与 agent_stop 同口径，blank root / id 无副作用直接成功
        return Ok(());
    }
    let control = app.state::<Arc<ChangeFlowControl>>();
    if control.request_stop(&root, &id) {
        // 当前 WorkerAgent 会话经既有 StopRegistry 请求终止（miss 幂等）
        if let Some(session_id) = control.current_session(&root, &id) {
            let registry = app.state::<Arc<StopRegistry>>();
            registry.request_stop(&session_id);
        }
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn change_flow_answer(
    app: AppHandle,
    root: String,
    id: String,
    answer: String,
) -> Result<(), String> {
    change_flow_answer_with(app, root, id, answer)
}

/// [`change_flow_answer`] 的泛型测试缝：应答只投 `AskRegistry`（经
/// `current_session` 把两段寻址翻译成会话 id）；停等态清理由 ask 执行体返回后
/// 单点执行（命令内零清理）。
pub(crate) fn change_flow_answer_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    id: String,
    answer: String,
) -> Result<(), String> {
    if is_blank(&root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    if is_blank(&id) {
        return Err("非法 id: 不得为空白".to_owned());
    }
    app.state::<Arc<ChangeFlowControl>>()
        .answer(&root, &id, answer)
}

#[tauri::command]
#[specta::specta]
pub fn change_flow_confirm(
    app: AppHandle,
    root: String,
    id: String,
    proceed: bool,
    sync_specs: bool,
) -> Result<(), String> {
    change_flow_confirm_with(app, root, id, proceed, sync_specs)
}

/// [`change_flow_confirm`] 的泛型测试缝；`sync_specs` 为归档前停等点的「是否执行
/// delta specs 同步」选择回流（相位间停等点该值不参与）。
pub(crate) fn change_flow_confirm_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    id: String,
    proceed: bool,
    sync_specs: bool,
) -> Result<(), String> {
    if is_blank(&root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    if is_blank(&id) {
        return Err("非法 id: 不得为空白".to_owned());
    }
    app.state::<Arc<ChangeFlowControl>>()
        .confirm(&root, &id, proceed, sync_specs)
}

#[tauri::command]
#[specta::specta]
pub fn change_flow_watch(
    app: AppHandle,
    on_event: Channel<RunNotice>,
    root: String,
    id: String,
) -> Result<(), String> {
    change_flow_watch_with(app, on_event, root, id)
}

/// [`change_flow_watch`] 的泛型测试缝：运行中视图重挂后的 broadcast 补订
///（重挂恢复 = 统一查询 `get_change_detail` activeRun 面先行，本命令补订
/// 实时通知——D4，快照命令已退役）。
pub(crate) fn change_flow_watch_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    on_event: Channel<RunNotice>,
    root: String,
    id: String,
) -> Result<(), String> {
    if is_blank(&root) || is_blank(&id) {
        return Ok(());
    }
    let control = app.state::<Arc<ChangeFlowControl>>();
    match control.subscribe(&root, &id) {
        Some(updates) => {
            spawn_channel_forward(on_event, updates);
            Ok(())
        }
        // 无运行 run：非错误（重挂时 run 可能已收口，图读史常驻派生）
        None => Ok(()),
    }
}

/// broadcast → Channel 转发任务（滞后丢通知即断流：前端重查统一视图兜底；
/// kind-only Notice 零载荷——通知仅失效信号）。
fn spawn_channel_forward(
    on_event: Channel<RunNotice>,
    mut updates: tokio::sync::broadcast::Receiver<RunNotice>,
) {
    tauri::async_runtime::spawn(async move {
        while let Ok(notice) = updates.recv().await {
            if on_event.send(notice).is_err() {
                break;
            }
        }
    });
}
