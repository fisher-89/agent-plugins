use std::path::{Path, PathBuf};

#[cfg(test)]
mod mod_test;

use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use crate::commands::store_task;
use crate::commands::CreateProgressEvent;
use foundation::layout::resolve;
use store::{ExploreRecord, WorkspaceStores, EXPLORE_PLACEHOLDER_PREFIX};
use vcs_runtime::ProcessWorktree;
use workflow::queries::{self, ExploreScanEntry};
use workflow::write::{self, phase_table, PromoteOutcome};

/// root 显式格式检查：空/空白串不进入查询链路（同 `commands::changes` 口径）。
fn is_blank_root(root: &str) -> bool {
    root.trim().is_empty()
}

/// 记录名单分量校验（非空、非 `.` / `..`、不含 `/` `\` `:`）：口径同
/// workflow 查询层 `is_single_component_name`（其为本 crate 内单点，壳层
/// 复制口径防穿越）。
fn is_single_component_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains(':')
}

/// explore 名称 kebab-case 判定（等价 `^[a-z][a-z0-9]*(-[a-z0-9]+)*$`，不引
/// regex）：与 store 建档校验同口径（promote 免转换冲突的前提——change 名
/// 恒等于 explore 名）。
fn is_kebab_case(name: &str) -> bool {
    let segment_ok = |first: bool, segment: &str| {
        let mut chars = segment.chars();
        match chars.next() {
            // 首段必须字母开头；后续段可数字开头
            Some(c) if c.is_ascii_lowercase() || (!first && c.is_ascii_digit()) => {}
            _ => return false,
        }
        chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    };
    let mut segments = name.split('-');
    match segments.next() {
        Some(first) => {
            if !segment_ok(true, first) {
                return false;
            }
        }
        // split 至少返回一段，防御式拒绝
        None => return false,
    }
    segments.all(|segment| segment_ok(false, segment))
}

/// 导入扫描：列出笔记目录顶层 `*.md` 中**未被绑定且 stem 为 kebab-case** 的
/// stem（绑定过滤与 kebab 过滤均在命令层：前者以 store 清单求差，后者对齐
/// store 建档口径，避免「点击后报错」）；blank root → 空结果。
#[tauri::command]
#[specta::specta]
pub async fn scan_explores(app: AppHandle, root: String) -> Result<Vec<ExploreScanEntry>, String> {
    scan_explores_with(app, root).await
}

/// [`scan_explores`] 的泛型测试缝（冷开 + 磁盘扫描落阻塞池）。
pub(crate) async fn scan_explores_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
) -> Result<Vec<ExploreScanEntry>, String> {
    store_task::run_store_task("探索扫描任务失败", app, move |stores| {
        scan_explores_inner(stores, &root)
    })
    .await
}

fn scan_explores_inner(
    stores: &WorkspaceStores,
    root: &str,
) -> Result<Vec<ExploreScanEntry>, String> {
    if is_blank_root(root) {
        return Ok(Vec::new());
    }
    let layout = resolve(Path::new(root));
    let store = stores.for_root(root).map_err(|e| e.to_string())?;
    let bound: Vec<String> = store
        .list_explore_records(root)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|record| record.name)
        .collect();
    Ok(queries::scan_explores(&layout)
        .into_iter()
        .filter(|entry| !bound.iter().any(|name| name == &entry.name))
        .filter(|entry| is_kebab_case(&entry.name))
        .collect())
}

/// 布局派生当前笔记的完整磁盘路径（无 IO；stem 校验同读取口径）：供前端
/// watch 订阅取路径，目录名知识不下沉前端。
#[tauri::command]
#[specta::specta]
pub fn explore_doc_path(root: String, name: String) -> Option<String> {
    if is_blank_root(&root) || !is_single_component_name(&name) {
        return None;
    }
    let layout = resolve(Path::new(&root));
    Some(
        layout
            .explores_root
            .join(format!("{name}.md"))
            .to_string_lossy()
            .into_owned(),
    )
}

/// explore 记录清单
#[tauri::command]
#[specta::specta]
pub async fn list_explore_records(
    app: AppHandle,
    root: String,
) -> Result<Vec<ExploreRecord>, String> {
    list_explore_records_with(app, root).await
}

/// [`list_explore_records`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn list_explore_records_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
) -> Result<Vec<ExploreRecord>, String> {
    store_task::run_store_task("探索清单读取任务失败", app, move |stores| {
        list_explore_records_inner(stores, &root)
    })
    .await
}

fn list_explore_records_inner(
    stores: &WorkspaceStores,
    root: &str,
) -> Result<Vec<ExploreRecord>, String> {
    if is_blank_root(root) {
        return Ok(Vec::new());
    }
    stores
        .for_root(root)
        .map_err(|e| e.to_string())?
        .list_explore_records(root)
        .map_err(|e| e.to_string())
}

/// 新建 explore 记录：`None` = 占位建档（新话题需求直入——后端同事务生成
/// `draft-*` 占位名与临时标题，见 store `create_explore_record`）；`Some` =
/// 导入绑定显式名（建档行为零变化）。只写 DB，不触磁盘文件；blank root →
/// `Err`（写无空结果语义）。
#[tauri::command]
#[specta::specta]
pub async fn create_explore_record(
    app: AppHandle,
    root: String,
    name: Option<String>,
) -> Result<ExploreRecord, String> {
    create_explore_record_with(app, root, name).await
}

/// [`create_explore_record`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn create_explore_record_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    name: Option<String>,
) -> Result<ExploreRecord, String> {
    store_task::run_store_task("探索建档任务失败", app, move |stores| {
        create_explore_record_inner(stores, &root, name.as_deref())
    })
    .await
}

fn create_explore_record_inner(
    stores: &WorkspaceStores,
    root: &str,
    name: Option<&str>,
) -> Result<ExploreRecord, String> {
    if is_blank_root(root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    stores
        .for_root(root)
        .map_err(|e| e.to_string())?
        .create_explore_record(root, name)
        .map_err(|e| e.to_string())
}

/// in-place 改名（保主键 → 保会话链绑定）：文件改名后的记录重关联入口；
/// blank root → `Err`。
#[tauri::command]
#[specta::specta]
pub async fn rename_explore_record(
    app: AppHandle,
    root: String,
    name: String,
    new_name: String,
) -> Result<ExploreRecord, String> {
    rename_explore_record_with(app, root, name, new_name).await
}

/// [`rename_explore_record`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn rename_explore_record_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    name: String,
    new_name: String,
) -> Result<ExploreRecord, String> {
    store_task::run_store_task("探索改名任务失败", app, move |stores| {
        rename_explore_record_inner(stores, &root, &name, &new_name)
    })
    .await
}

fn rename_explore_record_inner(
    stores: &WorkspaceStores,
    root: &str,
    name: &str,
    new_name: &str,
) -> Result<ExploreRecord, String> {
    if is_blank_root(root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    stores
        .for_root(root)
        .map_err(|e| e.to_string())?
        .rename_explore_record(root, name, new_name)
        .map_err(|e| e.to_string())
}

/// 删除 explore 记录（不动磁盘文件；名下会话 runs+events 随记录同事务级联
/// 删除，级联语义见 store `delete_explore_record`）；miss 幂等返回 `false`；
/// blank root → `Err`。
#[tauri::command]
#[specta::specta]
pub async fn delete_explore_record(
    app: AppHandle,
    root: String,
    name: String,
) -> Result<bool, String> {
    delete_explore_record_with(app, root, name).await
}

/// [`delete_explore_record`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn delete_explore_record_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    name: String,
) -> Result<bool, String> {
    store_task::run_store_task("探索删除任务失败", app, move |stores| {
        delete_explore_record_inner(stores, &root, &name)
    })
    .await
}

fn delete_explore_record_inner(
    stores: &WorkspaceStores,
    root: &str,
    name: &str,
) -> Result<bool, String> {
    if is_blank_root(root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    stores
        .for_root(root)
        .map_err(|e| e.to_string())?
        .delete_explore_record(root, name)
        .map_err(|e| e.to_string())
}

/// 回填 explore 标题（title 回填唯一写入口——读路径 `read_explore` 纯读零
/// 写入）：blank root / 空白 title 显式 `Err`；经 `for_root` 路由所属
/// workspace 库并调 store `set_explore_title`（in-place 写 + 刷新 `updated_at`），
/// 返回更新后的记录。
#[tauri::command]
#[specta::specta]
pub async fn update_explore_title(
    app: AppHandle,
    root: String,
    name: String,
    title: String,
) -> Result<ExploreRecord, String> {
    update_explore_title_with(app, root, name, title).await
}

/// [`update_explore_title`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn update_explore_title_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    name: String,
    title: String,
) -> Result<ExploreRecord, String> {
    store_task::run_store_task("探索标题回填任务失败", app, move |stores| {
        update_explore_title_inner(stores, &root, &name, &title)
    })
    .await
}

fn update_explore_title_inner(
    stores: &WorkspaceStores,
    root: &str,
    name: &str,
    title: &str,
) -> Result<ExploreRecord, String> {
    if is_blank_root(root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    if title.trim().is_empty() {
        return Err("非法 title: 不得为空白".to_owned());
    }
    stores
        .for_root(root)
        .map_err(|e| e.to_string())?
        .set_explore_title(root, name, title)
        .map_err(|e| e.to_string())
}

/// 回填 explore 工作流类型（workflow_type 回填唯一写入口——读路径
/// `read_explore` 纯读零写入）：blank root / 非法 workflow_type（`phase_table`
/// 不命中）显式 `Err`；经 `for_root` 路由所属 workspace 库并调 store
/// `set_explore_workflow_type`（in-place 写 + 刷新 `updated_at`），返回更新后
/// 的记录。
#[tauri::command]
#[specta::specta]
pub async fn update_explore_workflow_type(
    app: AppHandle,
    root: String,
    name: String,
    workflow_type: String,
) -> Result<ExploreRecord, String> {
    update_explore_workflow_type_with(app, root, name, workflow_type).await
}

/// [`update_explore_workflow_type`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn update_explore_workflow_type_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    name: String,
    workflow_type: String,
) -> Result<ExploreRecord, String> {
    store_task::run_store_task(
        "探索工作流类型回填任务失败",
        app,
        move |stores| update_explore_workflow_type_inner(stores, &root, &name, &workflow_type),
    )
    .await
}

fn update_explore_workflow_type_inner(
    stores: &WorkspaceStores,
    root: &str,
    name: &str,
    workflow_type: &str,
) -> Result<ExploreRecord, String> {
    if is_blank_root(root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    if phase_table(workflow_type).is_none() {
        return Err(format!(
            "workflow_type \"{workflow_type}\" 不受支持（支持 requirement / test-only）"
        ));
    }
    stores
        .for_root(root)
        .map_err(|e| e.to_string())?
        .set_explore_workflow_type(root, name, workflow_type)
        .map_err(|e| e.to_string())
}

/// explore 会话归位（幂等）：保证记录 `session_id` 指向一条名下会话并返回
/// 更新后的记录。详情页打开时 invoke 一次——存量记录（v3 升级行 `session_id`
/// 空缺）由此补齐归属会话，前端再以 `sessionId` 直查重放。blank root / 记录
/// 不存在 → 显式 `Err`。
#[tauri::command]
#[specta::specta]
pub async fn ensure_explore_session(
    app: AppHandle,
    root: String,
    name: String,
) -> Result<ExploreRecord, String> {
    ensure_explore_session_with(app, root, name).await
}

/// [`ensure_explore_session`] 的泛型测试缝（冷开落阻塞池）。
pub(crate) async fn ensure_explore_session_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    root: String,
    name: String,
) -> Result<ExploreRecord, String> {
    store_task::run_store_task("探索会话归位任务失败", app, move |stores| {
        ensure_explore_session_inner(stores, &root, &name)
    })
    .await
}

fn ensure_explore_session_inner(
    stores: &WorkspaceStores,
    root: &str,
    name: &str,
) -> Result<ExploreRecord, String> {
    if is_blank_root(root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    stores
        .for_root(root)
        .map_err(|e| e.to_string())?
        .ensure_explore_session(root, name)
        .map_err(|e| e.to_string())
}

/// 启动变更（promote，move 语义）：blank root / 非 kebab name / 非法
/// workflow_type 显式 `Err`。步序见 [`promote_explore_with`]；命令层 MUST NOT
/// 直接磁盘删除。
#[tauri::command]
#[specta::specta]
pub async fn promote_explore(
    app: AppHandle,
    on_event: Channel<CreateProgressEvent>,
    root: String,
    name: String,
    workflow_type: String,
) -> Result<PromoteOutcome, String> {
    promote_explore_with(app, on_event, root, name, workflow_type).await
}

/// [`promote_explore`] 的泛型测试缝
pub(crate) async fn promote_explore_with<R: tauri::Runtime>(
    app: AppHandle<R>,
    on_event: Channel<CreateProgressEvent>,
    root: String,
    name: String,
    workflow_type: String,
) -> Result<PromoteOutcome, String> {
    if is_blank_root(&root) {
        return Err("非法 root: 不得为空白".to_owned());
    }
    if !is_kebab_case(&name) {
        return Err(format!(
            "name 必须为 kebab-case（小写字母/数字，可用 `-` 连接），收到: {name:?}"
        ));
    }
    if phase_table(&workflow_type).is_none() {
        return Err(format!(
            "workflow_type \"{workflow_type}\" 不受支持（支持 requirement / test-only）"
        ));
    }
    // ① 占位前缀门禁：`draft-` 前缀记录从未落盘（占位名仅存在于 store 记录
    // 名）——先于笔记读取拦下并引导先完成会话定名
    if name.starts_with(EXPLORE_PLACEHOLDER_PREFIX) {
        return Err(format!(
            "探索 {name:?} 尚未定名（占位记录）：请先在会话中由 agent 经 create_explore_note \
             完成定名，再启动变更"
        ));
    }
    let stores = app.state::<WorkspaceStores>();
    let store = stores.for_root(&root).map_err(|e| e.to_string())?;

    // ② 主仓笔记全文（命中且非空白）
    let layout = resolve(Path::new(&root));
    let note = queries::read_explore(&layout, &name)
        .filter(|doc| !doc.content.trim().is_empty())
        .ok_or_else(|| {
            format!("探索笔记 {name:?} 尚未落盘或内容为空白：请先在会话中完成探索再启动变更")
        })?;
    // ③ 探索记录（存在且未 promote）
    let record = store
        .find_explore_record(&root, &name)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("探索记录不存在: {name:?}"))?;
    if let Some(change_id) = record.promoted_to.as_deref() {
        return Err(format!(
            "探索 {name:?} 已转变更（change id={change_id}），不可重复启动变更"
        ));
    }

    // ④ 写面：复用 create 建 change（goal = 笔记全文、title = explore.title）
    // 成功后删主仓笔记（move 半边）。worktree 落位父锚由写面经 vcs port 单点
    // 派生（git 根同级 `_worktrees/<仓库目录名>/`）。
    let main_root = PathBuf::from(root.clone());
    let vcs = ProcessWorktree::new();
    let promote_name = name.clone();
    let note_text = note.content;
    let title = record.title;
    let store_for_promote = store.clone();
    let progress_channel = on_event.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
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
        write::promote_explore(
            &main_root,
            store_for_promote.as_ref(),
            &vcs,
            &projects,
            &promote_name,
            &note_text,
            &title,
            &workflow_type,
            &|step| {
                let _ = progress_channel.send(CreateProgressEvent {
                    step: step.to_owned(),
                });
            },
        )
    })
    .await
    .map_err(|e| format!("promote 任务失败: {e}"))??;

    let _ = on_event.send(CreateProgressEvent {
        step: "更新探索记录".to_owned(),
    });
    // ⑤ 打标（记录保留，仅补 promoted_to；失败显式呈现残留对象与恢复指引）
    store
        .mark_explore_promoted(&root, &name, &outcome.change_id)
        .map_err(|e| {
            format!(
                "探索笔记已搬入 change \"{}\"（id={}），但探索记录打标失败: {e}；\
                 请手动核对记录 promoted_to 是否为该 change id",
                outcome.change_name, outcome.change_id
            )
        })?;
    Ok(outcome)
}
