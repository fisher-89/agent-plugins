use std::path::{Path, PathBuf};
use std::sync::Arc;

use exec::{exec_output_log_path_in, read_exec_command_in, read_exec_output_delta_in};
use orchestration::control::ChangeFlowControl;
use orchestration::port::ArchiveVcsPort;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::commands::store_task;
use crate::commands::CreateProgressEvent;
use foundation::layout::resolve;
use store::WorkspaceStores;
use vcs_runtime::ProcessWorktree;
use workflow::artifacts::{read_artifact as core_read_artifact, ArtifactEnvelope};
use workflow::queries::{
    self, iso_from_millis, locate_change, ChangeDetail, ChangeList, ChangeRunEdgeRecord,
};
use workflow::state::ChangeStatus;
use workflow::write::{self, ArchiveOutcome, CreateOutcome, DeleteOutcome};

/// 统一视图活面投影
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ActiveRunView {
    pub run_id: String,
    pub status: orchestration::state::ChangeRunStatus,
    pub phase: Option<String>,
    pub attempt: Option<u32>,
    pub ask: Option<orchestration::state::AskPayload>,
    /// 归档前停等点的前置只读载荷（非该停等点恒 null；停等面数据面）
    pub archive: Option<orchestration::state::ArchivePreflight>,
    pub started_at: String,
    pub nodes: Vec<orchestration::state::ChangeStepState>,
    pub edges: Vec<ChangeRunEdgeRecord>,
}

/// 统一视图信封：库读史 ∪ 在飞 run 活面一次返回（前端零双命令拼接；
/// `active_run` 终态即除名 → null 语义不变）。
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeDetailUnified {
    pub detail: ChangeDetail,
    pub active_run: Option<ActiveRunView>,
}

#[cfg(test)]
mod mod_test;

/// root 显式格式检查：空/空白串不进入查询链路，直接给出空结果语义。
fn is_blank_root(root: &str) -> bool {
    root.trim().is_empty()
}

/// 空列表（读命令空结果语义的唯一形状）。
fn empty_change_list() -> ChangeList {
    ChangeList {
        active: Vec::new(),
        archive_groups: Vec::new(),
    }
}

/// change 列表（db 单源全量；active + archive 按月分组）。IPC 签名不变
/// （Result 面不引入）：blank root 与开库失败均给出空列表（读命令空结果
/// 语义，不 panic）；零磁盘扫描触点（无 db 记录的存量 CLI change 零发现）。
#[tauri::command]
#[specta::specta]
pub async fn list_changes(app: AppHandle, root: String) -> ChangeList {
    list_changes_with(app, root).await
}

/// [`list_changes`] 的泛型测试缝（首 poll 判据用 MockRuntime 句柄）。
/// 冷开 workspace 库可能包含 redb 修复扫描（GB 级库秒级），命令体落阻塞池：
/// 窗口不随首次开库冻结（`desktop-app-shell` 命令执行线程纪律）。
pub(crate) async fn list_changes_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
) -> ChangeList {
    if is_blank_root(&root) {
        return empty_change_list();
    }
    store_task::run_store_task("变更清单读取任务失败", app, move |stores| {
        Ok(list_changes_inner(stores, &root))
    })
    .await
    // JoinError（阻塞任务 panic）同样收敛为读命令空结果语义
    .unwrap_or_else(|_| empty_change_list())
}

/// [`list_changes`] 的领域组装纯函数（测试缝）：空白 / 开库失败 → 空列表。
pub(crate) fn list_changes_inner(stores: &WorkspaceStores, root: &str) -> ChangeList {
    if is_blank_root(root) {
        return empty_change_list();
    }
    let Ok(store) = stores.for_root(root) else {
        return empty_change_list(); // 开库失败：读命令空结果语义，不进入查询链路
    };
    queries::list_changes(store.as_ref())
}

/// 单 change 详情聚合（统一视图，unify-run-state-persistence D11；按 change
/// **id** 寻址）：一次返回「库读史（`detail.runs[].nodes` / `runs[].edges`）∪
/// 在飞 run 活面（activeRun.nodes / activeRun.edges）」——前端零双命令拼接。
/// IPC Result 面：`Ok(None)` = 真「未找到」（未知 id——零磁盘目录解析回退、
/// 零文档形态空面）与 blank root / 开库失败（空结果语义维持）；`Err` = 读失
/// 败（store 错误串经 reject 通道出线——TS 类型面零漂移）。worktree / name
/// 感知在 core `change_detail` 内（record 先读后定位，磁盘面恒自记录供给）。
#[tauri::command]
#[specta::specta]
pub async fn get_change_detail(
    app: AppHandle,
    control: State<'_, Arc<ChangeFlowControl>>,
    root: String,
    id: String,
) -> Result<Option<ChangeDetailUnified>, String> {
    get_change_detail_with(app, control, root, id).await
}

/// [`get_change_detail`] 的泛型测试缝（首 poll 判据用 MockRuntime 句柄）。
/// 冷开 workspace 库可能包含 redb 修复扫描，命令体落阻塞池（同 list_changes）。
pub(crate) async fn get_change_detail_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    control: State<'_, Arc<ChangeFlowControl>>,
    root: String,
    id: String,
) -> Result<Option<ChangeDetailUnified>, String> {
    if is_blank_root(&root) {
        return Ok(None);
    }
    let control = Arc::clone(control.inner());
    store_task::run_store_task("变更详情读取任务失败", app, move |stores| {
        get_change_detail_inner(stores, control.as_ref(), &root, &id)
    })
    .await
}

/// [`get_change_detail`] 的领域组装纯函数（测试缝）：空白 / 开库失败 →
/// `Ok(None)`；读失败 → `Err`。
pub(crate) fn get_change_detail_inner(
    stores: &WorkspaceStores,
    control: &ChangeFlowControl,
    root: &str,
    id: &str,
) -> Result<Option<ChangeDetailUnified>, String> {
    if is_blank_root(root) {
        return Ok(None);
    }
    let Ok(store) = stores.for_root(root) else {
        return Ok(None); // 开库失败：空结果语义维持，不进入查询链路
    };
    let layout = resolve(Path::new(root));
    // StoreFault → 错误串映射收命令层单点（D4：kind 前缀已在 Display 单点）；
    // None（未知 id，真「未找到」）→ 空结果语义
    let Some(detail) =
        queries::change_detail(&layout, store.as_ref(), id).map_err(|fault| fault.to_string())?
    else {
        return Ok(None);
    };
    // 活面投影：注册表快照（终态即除名 → None 语义不变；键 id 化同式）；
    // startedAt ISO 化收命令层单点（快照毫秒 → 线面 ISO 串）
    let active_run = control.snapshot(root, id).map(|snapshot| ActiveRunView {
        run_id: snapshot.run_id,
        status: snapshot.status,
        phase: snapshot.phase,
        attempt: snapshot.attempt,
        ask: snapshot.ask,
        archive: snapshot.archive,
        started_at: iso_from_millis(snapshot.started_at),
        nodes: snapshot.nodes,
        // 活面边投影：端点身份串与 kind 自快照边表直取（身份串组装单点驻
        // orchestration::state::node_id，与库读史边表同式）
        edges: snapshot
            .edges
            .iter()
            .map(|edge| ChangeRunEdgeRecord {
                from_node_key: edge.from_node_key(),
                to_node_key: edge.to_node_key(),
                edge_kind: edge.kind,
            })
            .collect(),
    });
    Ok(Some(ChangeDetailUnified { detail, active_run }))
}

/// 按信封读取单个产物（按 change **id** 寻址）；kind 未注册、source 非法、
/// 未建档或解析失败返回 `None`。IPC 签名不变：blank root 与开库失败均
/// `None`。执行根 / name 感知：`find_change_record(id)` 供给记录，
/// `record.exec_root()`（访问器：`exec_root` 缺省回落 `worktree`）直传
/// `locate_change` 回退参（产物写在执行根内）、`name` 作目录定位键（id → 记录
/// → name 分辨率单点）。
#[tauri::command]
#[specta::specta]
pub async fn read_artifact(
    app: AppHandle,
    root: String,
    id: String,
    kind: String,
    source: String,
) -> Option<ArtifactEnvelope> {
    read_artifact_with(app, root, id, kind, source).await
}

/// [`read_artifact`] 的泛型测试缝（冷开落阻塞池；首 poll 判据用）。
pub(crate) async fn read_artifact_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    id: String,
    kind: String,
    source: String,
) -> Option<ArtifactEnvelope> {
    if is_blank_root(&root) {
        return None;
    }
    store_task::run_store_task("产物读取任务失败", app, move |stores| {
        Ok(read_artifact_inner(stores, &root, &id, &kind, &source))
    })
    .await
    .unwrap_or(None)
}

/// [`read_artifact`] 的领域组装纯函数（测试缝）。
fn read_artifact_inner(
    stores: &WorkspaceStores,
    root: &str,
    id: &str,
    kind: &str,
    source: &str,
) -> Option<ArtifactEnvelope> {
    if is_blank_root(root) {
        return None;
    }
    let Ok(store) = stores.for_root(root) else {
        return None;
    };
    let layout = resolve(Path::new(root));
    let record = store.find_change_record(id).ok().flatten()?;
    let location = locate_change(&layout, record.exec_root(), record.name.as_str())?;
    core_read_artifact(&location.dir, kind, source)
}

/// 运行中增量读的出线载荷（`exec::ExecOutputDelta` 的 1:1 映射）。
///
/// `u64` 经 workspace 既有 bigint 配置（`dangerously_cast_bigints_to_number`）
/// 出线为 TS `number`，与 `tokenInput` / `tokenOutput` 同口径——不引入 `BigInt`
/// 面。落位壳层（MUST NOT 定义在 `crates/infra/exec`：exec 的依赖面不得因出线
/// 需要而扩 serde / specta）。
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExecOutputChunk {
    /// 自 `from_offset` 起的新增文本（UTF-8 字符边界收口）
    pub text: String,
    /// 下次调用应传的游标（唯一产出方在后端）
    pub next_offset: u64,
}

/// name → 记录 → 执行根候选供给序（四条 exec 读命令共享的定位单点）。
///
/// 序：非 archived 同名记录优先（归档同名共存合法 D11——active 的执行根先
/// 探），archived 记录的陈旧执行根次之，终回 `None`（主仓 active / archive 两
/// 态）；按 `locate_change` 过滤为实际在场目录。
fn change_dirs(stores: &WorkspaceStores, root: &str, change_name: &str) -> Vec<std::path::PathBuf> {
    let Ok(store) = stores.for_root(root) else {
        return Vec::new();
    };
    let Ok(records) = store.list_change_records() else {
        return Vec::new();
    };
    let mut candidates: Vec<Option<String>> = Vec::new();
    for record in records
        .iter()
        .filter(|record| record.name == change_name && record.status != ChangeStatus::Archived)
    {
        push_worktree_candidate(&mut candidates, record.exec_root().map(str::to_owned));
    }
    for record in records.iter().filter(|record| record.name == change_name) {
        push_worktree_candidate(&mut candidates, record.exec_root().map(str::to_owned));
    }
    push_worktree_candidate(&mut candidates, None);
    let layout = resolve(Path::new(root));
    candidates
        .into_iter()
        .filter_map(|worktree| locate_change(&layout, worktree.as_deref(), change_name))
        .map(|location| location.dir)
        .collect()
}

/// 布局派生的 `.log` 绝对路径（供前端 watch 寻址；目录名知识 MUST NOT 下沉
/// 前端）。照 `explore_doc_path` 同构：blank root / 开库失败 / 非法或未知
/// `exec_id` → `None`。
#[tauri::command]
#[specta::specta]
pub async fn exec_output_path(
    app: AppHandle,
    root: String,
    change_name: String,
    exec_id: String,
) -> Option<String> {
    exec_output_path_with(app, root, change_name, exec_id).await
}

/// [`exec_output_path`] 的泛型测试缝（冷开落阻塞池；首 poll 判据用）。
pub(crate) async fn exec_output_path_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    change_name: String,
    exec_id: String,
) -> Option<String> {
    if is_blank_root(&root) {
        return None;
    }
    store_task::run_store_task("exec 输出路径解析任务失败", app, move |stores| {
        Ok(exec_output_path_inner(
            stores,
            &root,
            &change_name,
            &exec_id,
        ))
    })
    .await
    .unwrap_or(None)
}

/// [`exec_output_path`] 的领域组装纯函数（测试缝）。
fn exec_output_path_inner(
    stores: &WorkspaceStores,
    root: &str,
    change_name: &str,
    exec_id: &str,
) -> Option<String> {
    if is_blank_root(root) {
        return None;
    }
    change_dirs(stores, root, change_name)
        .into_iter()
        .find_map(|dir| exec_output_log_path_in(&dir, exec_id))
        .map(|path| path.to_string_lossy().into_owned())
}

/// 读回某 exec 的执行命令（sidecar `<exec_id>.cmd`）；老记录无 sidecar ⇒ `None`
/// （面板优雅降级「命令未记录」，非错误）。
#[tauri::command]
#[specta::specta]
pub async fn read_exec_command(
    app: AppHandle,
    root: String,
    change_name: String,
    exec_id: String,
) -> Option<String> {
    read_exec_command_with(app, root, change_name, exec_id).await
}

/// [`read_exec_command`] 的泛型测试缝（冷开落阻塞池；首 poll 判据用）。
pub(crate) async fn read_exec_command_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    change_name: String,
    exec_id: String,
) -> Option<String> {
    if is_blank_root(&root) {
        return None;
    }
    store_task::run_store_task("exec 命令读取任务失败", app, move |stores| {
        Ok(read_exec_command_inner(
            stores,
            &root,
            &change_name,
            &exec_id,
        ))
    })
    .await
    .unwrap_or(None)
}

/// [`read_exec_command`] 的领域组装纯函数（测试缝）。
fn read_exec_command_inner(
    stores: &WorkspaceStores,
    root: &str,
    change_name: &str,
    exec_id: &str,
) -> Option<String> {
    if is_blank_root(root) {
        return None;
    }
    change_dirs(stores, root, change_name)
        .into_iter()
        .find_map(|dir| read_exec_command_in(&dir, exec_id))
}

/// 增量读输出记录：`from_offset = 0` 即全量；游标唯一产出方在后端（前端零字节
/// 计数）。运行中零字节 → `Some { text: "", nextOffset: 0 }`（与 miss 的 `None`
/// 可分辨：「运行中，等待输出…」vs「（无输出记录）」）。
#[tauri::command]
#[specta::specta]
pub async fn read_exec_output_delta(
    app: AppHandle,
    root: String,
    change_name: String,
    exec_id: String,
    from_offset: u64,
) -> Option<ExecOutputChunk> {
    read_exec_output_delta_with(app, root, change_name, exec_id, from_offset).await
}

/// [`read_exec_output_delta`] 的泛型测试缝（冷开落阻塞池；首 poll 判据用）。
pub(crate) async fn read_exec_output_delta_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    change_name: String,
    exec_id: String,
    from_offset: u64,
) -> Option<ExecOutputChunk> {
    if is_blank_root(&root) {
        return None;
    }
    store_task::run_store_task("exec 输出增量读取任务失败", app, move |stores| {
        Ok(read_exec_output_delta_inner(
            stores,
            &root,
            &change_name,
            &exec_id,
            from_offset,
        ))
    })
    .await
    .unwrap_or(None)
}

/// [`read_exec_output_delta`] 的领域组装纯函数（测试缝）。
fn read_exec_output_delta_inner(
    stores: &WorkspaceStores,
    root: &str,
    change_name: &str,
    exec_id: &str,
    from_offset: u64,
) -> Option<ExecOutputChunk> {
    if is_blank_root(root) {
        return None;
    }
    change_dirs(stores, root, change_name)
        .into_iter()
        .find_map(|dir| read_exec_output_delta_in(&dir, exec_id, from_offset))
        .map(|delta| ExecOutputChunk {
            text: delta.text,
            next_offset: delta.next_offset,
        })
}

/// worktree 候选去重入列（探测序保持——首个入列位次即探测优先级）。
fn push_worktree_candidate(candidates: &mut Vec<Option<String>>, worktree: Option<String>) {
    if !candidates.contains(&worktree) {
        candidates.push(worktree);
    }
}

/// change 最近一次 test-execution 报告（覆盖 + 突变）的读面：按 change **id**
/// 寻址，定位到记录执行根内的 change 目录后读 `reports/test`。无报告 → `None`
/// （「还没跑过」是正常空态）；`summary.json` 非法 / 读失败 → `Err`。单个 suite
/// 的子报告损坏由载荷的 `error` 字段行内承载，不拖垮其余 suite。
#[tauri::command]
#[specta::specta]
pub async fn get_change_test_report(
    app: AppHandle,
    root: String,
    id: String,
) -> Result<Option<checks_runtime::report_view::ChangeTestReport>, String> {
    get_change_test_report_with(app, root, id).await
}

/// [`get_change_test_report`] 的泛型测试缝（冷开落阻塞池；首 poll 判据用）。
pub(crate) async fn get_change_test_report_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    id: String,
) -> Result<Option<checks_runtime::report_view::ChangeTestReport>, String> {
    if is_blank_root(&root) {
        return Ok(None);
    }
    store_task::run_store_task("测试报告读取任务失败", app, move |stores| {
        get_change_test_report_inner(stores, &root, &id)
    })
    .await
}

/// [`get_change_test_report`] 的领域组装纯函数（测试缝）。
fn get_change_test_report_inner(
    stores: &WorkspaceStores,
    root: &str,
    id: &str,
) -> Result<Option<checks_runtime::report_view::ChangeTestReport>, String> {
    if is_blank_root(root) {
        return Ok(None);
    }
    let Ok(store) = stores.for_root(root) else {
        return Ok(None); // 开库失败：读命令空结果语义，不进入查询链路
    };
    let layout = resolve(Path::new(root));
    let record = store.find_change_record(id).map_err(|e| e.to_string())?;
    let Some(record) = record else {
        return Ok(None);
    };
    let Some(location) = locate_change(&layout, record.exec_root(), record.name.as_str()) else {
        return Ok(None);
    };
    let exec_root = record.exec_root().map(Path::new);
    let archived = record.status == ChangeStatus::Archived
        || location.source == queries::ChangeSource::Archive;
    let Some(mut report) =
        checks_runtime::report_view::read_change_test_report(&location.dir, exec_root)?
    else {
        return Ok(None);
    };
    annotate_report(&mut report, root, exec_root, archived);
    Ok(Some(report))
}

/// 变更集与模块归属回填（命令层唯一装配面）。
///
/// 变更集经 `ArchiveVcsPort::change_edit_set`（与突变门禁同一入口，`HEAD` 为基）；
/// 归档 change 不取编辑集——归档目录此刻与主仓 diff 无关，且取数会写主仓
/// `.git/info/exclude`（读路径零 git 写副作用），故 `changed` 整列留空。取数失败
/// 同样降级为「未标注」而非报错——报告本身仍是有效事实。归属经架构模型装载后的
/// [`archi::scan::owner::OwnerIndex`]；模型不可读时模块列整列缺席。归属按**执行根**
/// 读取（归档回落主仓根），与报告路径同一坐标系。
fn annotate_report(
    report: &mut checks_runtime::report_view::ChangeTestReport,
    root: &str,
    exec_root: Option<&Path>,
    archived: bool,
) {
    let anchor = exec_root.unwrap_or_else(|| Path::new(root));
    let changed = if archived {
        None
    } else {
        vcs_runtime::ProcessArchiveVcs::new()
            .change_edit_set(anchor, "HEAD")
            .ok()
    };
    let elements = archi::dto::graph_view(anchor)
        .ok()
        .filter(|graph| graph.diagnostics.is_empty())
        .map(|graph| graph.elements)
        .unwrap_or_default();
    let owners = archi::scan::owner::OwnerIndex::build(&elements);
    report.annotate(changed.as_deref(), |file| match owners.owner_of(file) {
        archi::scan::owner::Owner::Element { fqn } => Some(fqn),
        archi::scan::owner::Owner::None => None,
    });
}

#[tauri::command]
#[specta::specta]
pub async fn create_change(
    app: AppHandle,
    on_event: Channel<CreateProgressEvent>,
    root: String,
    name: String,
    goal: String,
    workflow_type: String,
) -> Result<CreateOutcome, String> {
    let title = name.clone();
    create_change_with(app, on_event, root, name, goal, title, workflow_type).await
}

/// [`create_change`] 的泛型测试缝（生产注入 Wry 句柄、测试注入 MockRuntime
/// 句柄，沿 `archive_change_with` 先例）：装配 vcs 落位派生（git 根同级
/// `_worktrees/<仓库目录名>/`）与 `ProcessWorktree`，经 `spawn_blocking` 调写面。
/// `title` 显式传入（空白回退 `name` 单点在写面）——promote 路径据此继承
/// `explore.title`；`workflow_type` 原样透传写面（合法值校验亦在写面）。
pub(crate) async fn create_change_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    on_event: Channel<CreateProgressEvent>,
    root: String,
    name: String,
    goal: String,
    title: String,
    workflow_type: String,
) -> Result<CreateOutcome, String> {
    if root.trim().is_empty() {
        return Err("非法 root: 不得为空白".to_owned());
    }
    let stores = app.state::<WorkspaceStores>();
    let store = stores.for_root(&root).map_err(|e| e.to_string())?;
    let main_root = PathBuf::from(root);
    let vcs = ProcessWorktree::new();
    tauri::async_runtime::spawn_blocking(move || {
        // 项目锚点（root + depends_on + install）经 config crate 读取（主 workspace root
        // 当前配置；未配置 / 空列表 → legacy worktree 根扫描由写面分派）；
        // language 在安装路径不消费。
        let projects: Vec<write::BootstrapProject> = config::load(&main_root)
            .config
            .projects
            .into_iter()
            .map(|project| write::BootstrapProject {
                root: project.root,
                depends_on: project.depends_on.unwrap_or_default(),
                install: project.install,
            })
            .collect();
        // worktree 落位父锚由写面经 vcs port 单点派生（git 根同级
        // `_worktrees/<仓库目录名>/`），派生时序与前置校验对齐。
        write::create(
            &main_root,
            store.as_ref(),
            &vcs,
            &projects,
            &name,
            &goal,
            &title,
            &workflow_type,
            &|step| {
                let _ = on_event.send(CreateProgressEvent {
                    step: step.to_owned(),
                });
            },
        )
    })
    .await
    .map_err(|e| format!("create 任务失败: {e}"))?
}

/// 归档 change（双写：目录改名 + db status 翻转，写面 `archive` 单点；按
/// change **id** 寻址）；blank root / id 显式 `Err`。IPC 薄命令（design D11：
/// 本轮无前端入口）。
#[tauri::command]
#[specta::specta]
pub async fn archive_change(
    app: AppHandle,
    root: String,
    id: String,
) -> Result<ArchiveOutcome, String> {
    archive_change_offloaded(app, root, id).await
}

/// [`archive_change`] 的泛型测试缝：归档写面（双写 + 目录改名）落阻塞池，
/// 命令体不在 IPC 线程内联。
pub(crate) async fn archive_change_offloaded<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    id: String,
) -> Result<ArchiveOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || archive_change_with(app, root, id))
        .await
        .map_err(|error| format!("归档任务失败: {error}"))?
}

/// [`archive_change`] 的泛型测试缝（生产注入 Wry 句柄、测试注入 MockRuntime
/// 句柄，沿 `change_flow_start_with` 先例）。
pub(crate) fn archive_change_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    id: String,
) -> Result<ArchiveOutcome, String> {
    if root.trim().is_empty() {
        return Err("非法 root: 不得为空白".to_owned());
    }
    if id.trim().is_empty() {
        return Err("非法 id: 不得为空白".to_owned());
    }
    let layout = resolve(Path::new(&root));
    let store = app
        .state::<WorkspaceStores>()
        .for_root(&root)
        .map_err(|e| e.to_string())?;
    write::archive(&layout, store.as_ref(), &id)
}

/// 用户删除 change（desktop-change-delete）：按 **id** 寻址——可选清空
/// worktree（目录 + 分支 `change/<name>`）→ 删主仓产物目录 → 级联删库记录；
/// blank root / id 显式 `Err`。
///
/// **运行中拒绝**：`ChangeFlowControl` 注册表是「此刻是否有 run 在跑」的唯一
/// 权威（`active_phase` 可能是中断残留），有条目即拒绝且零副作用——删除面
/// MUST NOT 自行停止 run。该判定驻命令层：core/workflow 不得依赖
/// orchestration。
#[tauri::command]
#[specta::specta]
pub async fn delete_change(
    app: AppHandle,
    root: String,
    id: String,
    clean_worktree: bool,
) -> Result<DeleteOutcome, String> {
    delete_change_with(app, root, id, clean_worktree).await
}

/// [`delete_change`] 的泛型测试缝（沿 `archive_change_with` 先例）：运行中
/// 判定 → 装配 `ProcessWorktree` → `spawn_blocking` 调写面。
pub(crate) async fn delete_change_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    id: String,
    clean_worktree: bool,
) -> Result<DeleteOutcome, String> {
    if root.trim().is_empty() {
        return Err("非法 root: 不得为空白".to_owned());
    }
    if id.trim().is_empty() {
        return Err("非法 id: 不得为空白".to_owned());
    }
    if app
        .state::<Arc<ChangeFlowControl>>()
        .snapshot(&root, &id)
        .is_some()
    {
        return Err(format!("change \"{id}\" 正在运行中，请先停止运行后再删除"));
    }
    let stores = app.state::<WorkspaceStores>();
    let store = stores.for_root(&root).map_err(|e| e.to_string())?;
    let main_root = PathBuf::from(&root);
    let vcs = ProcessWorktree::new();
    tauri::async_runtime::spawn_blocking(move || {
        let layout = resolve(&main_root);
        write::delete(
            &main_root,
            &layout,
            store.as_ref(),
            &vcs,
            &id,
            clean_worktree,
        )
    })
    .await
    .map_err(|e| format!("delete 任务失败: {e}"))?
}
