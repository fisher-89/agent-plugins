//! `commands::changes` 的单元测试（test-design「commands/changes/mod.rs ->
//! mod_test.rs」节）：本组五命令——三读（`list_changes` / `get_change_detail`
//! / `read_artifact`）为持 State 的读薄包装（参数 → blank root 早退 →
//! `for_root` 取 workspace 库实例 → core 查询 → DTO，零直接 fs 访问）；
//! 二记录面（`create_change` / `archive_change`）三件事纪律（参数校验 →
//! 调写面 → 错误映射，name / goal 校验权威在写面）。
//!
//! 装置沿 workspaces 组先例：`tauri::test::mock_app()` + 真实
//! `WorkspaceStores`（tempdir 数据根）托管进 app，命令以 `app.state::<…>()`
//! 取 State 直调（State 可 clone）；种子经 store change 域操作面（`for_root`
//! 实例建档 / 开相 / 落账 / 归档翻转），fs 与 db 双真实组合（无 mock）。
//!
//! blank root 双口径并存不互换（既有口径持衡）：读命令空/空白 root 早退空
//! 结果语义（空列表 / `None`）；`create_change` / `archive_change` 显式
//! `Err`（写无空结果语义，不进入写面链路）。
//!
//! `archive_change` 以 [`archive_change_with`] 泛型测试缝直测（MockRuntime
//! 句柄，沿 `change_flow_start_with` 先例，无真实 Wry）。
//!
//! **寻址面 id 化**（desktop-change-db-identity）：三读一写的定位参数均为
//! change id（未建档 → 读命令空结果语义 / 写命令显式 `Err`，零磁盘目录解析
//! 回退）；name 仅作展示属性与磁盘面供给值（list 归档条目恒裸名、磁盘目录名
//! 日期前缀不参与出线）。

// 整测串行锁跨 await 持有为刻意语义（PATH 全局替换窗口须整测互斥；tokio
// 默认单线程 runtime 无跨线程死锁面），clippy 按多线程假设误报。
#![allow(clippy::await_holding_lock)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ::agent::AskRegistry;

use foundation::layout::{resolve, Layout};
use serde_json::json;
use store::{Store, WorkspaceStores};
use tauri::{App, Manager, State};
use workflow::model::{ChecklistItem, Verdict};
use workflow::queries as core_queries;
use workflow::state::{ChangeStateRecord, ChangeStatus, PhaseLogCommand};

use tauri::ipc::{Channel, InvokeResponseBody};

use super::{archive_change_with, create_change, create_change_with, delete_change_with};

/// 丢弃型进度 Channel（发送即弃）。
fn progress_channel() -> Channel<crate::commands::CreateProgressEvent> {
    Channel::new(|_: InvokeResponseBody| Ok(()))
}

/// 命令 wrapper 的同步测试缝：async 化后语义由 `*_inner` 承载（首 poll 判据另测）。
fn list_changes(stores: State<'_, WorkspaceStores>, root: String) -> super::ChangeList {
    super::list_changes_inner(stores.inner(), &root)
}

/// [`list_changes`] 同款测试缝（详情命令）。
fn get_change_detail(
    stores: State<'_, WorkspaceStores>,
    control: State<'_, Arc<orchestration::control::ChangeFlowControl>>,
    root: String,
    id: String,
) -> Result<Option<super::ChangeDetailUnified>, String> {
    super::get_change_detail_inner(stores.inner(), control.inner().as_ref(), &root, &id)
}

/// 产物读取测试缝（async 化后语义由 inner 承载）。
fn read_artifact(
    stores: State<'_, WorkspaceStores>,
    root: String,
    id: String,
    kind: String,
    source: String,
) -> Option<workflow::artifacts::ArtifactEnvelope> {
    super::read_artifact_inner(stores.inner(), &root, &id, &kind, &source)
}

/// exec 输出路径测试缝。
fn exec_output_path(
    stores: State<'_, WorkspaceStores>,
    root: String,
    change_name: String,
    exec_id: String,
) -> Option<String> {
    super::exec_output_path_inner(stores.inner(), &root, &change_name, &exec_id)
}

/// exec 命令读取测试缝。
fn read_exec_command(
    stores: State<'_, WorkspaceStores>,
    root: String,
    change_name: String,
    exec_id: String,
) -> Option<String> {
    super::read_exec_command_inner(stores.inner(), &root, &change_name, &exec_id)
}

/// exec 输出增量读取测试缝。
fn read_exec_output_delta(
    stores: State<'_, WorkspaceStores>,
    root: String,
    change_name: String,
    exec_id: String,
    from_offset: u64,
) -> Option<super::ExecOutputChunk> {
    super::read_exec_output_delta_inner(stores.inner(), &root, &change_name, &exec_id, from_offset)
}

/// 测试报告读取测试缝。
fn get_change_test_report(
    stores: State<'_, WorkspaceStores>,
    root: String,
    id: String,
) -> Result<Option<checks_runtime::report_view::ChangeTestReport>, String> {
    super::get_change_test_report_inner(stores.inner(), &root, &id)
}

/// 确定性时间戳（UTC unix 毫秒；2024-09-22 / 2026-02-02）。
const CREATED_AT: i64 = 1727000000000;
const ARCHIVED_AT: i64 = 1769990400000;
const START_AT: i64 = 1727000100000;
const LOGGED_AT: i64 = 1727000200000;

// ---------------------------------------------------------------------------
// 装置：tempdir 双根 + mock app 托管 WorkspaceStores + store 种子
// ---------------------------------------------------------------------------

/// 数据根 + workspace 根临时环境（tempfile RAII，测试结束自动清理）。
struct Env {
    data_dir: tempfile::TempDir,
    ws_root: tempfile::TempDir,
}

impl Env {
    fn new(tag: &str) -> Self {
        let data_dir = tempfile::Builder::new()
            .prefix(&format!("changes-cmd-test-{tag}-data-"))
            .tempdir()
            .expect("创建数据根临时目录失败");
        let ws_root = tempfile::Builder::new()
            .prefix(&format!("changes-cmd-test-{tag}-root-"))
            .tempdir()
            .expect("创建 workspace 根临时目录失败");
        Self { data_dir, ws_root }
    }

    fn root(&self) -> String {
        self.ws_root.path().to_string_lossy().into_owned()
    }

    fn layout(&self) -> Layout {
        resolve(self.ws_root.path())
    }

    /// active change 目录树根（`openspec/changes/`）。
    fn changes_dir(&self) -> PathBuf {
        self.layout().changes_root
    }

    /// archive change 目录树根（`openspec/changes/archive/`）。
    fn archive_dir(&self) -> PathBuf {
        self.layout().archive_root
    }

    /// 在 active 树下预置一个 change 目录（含一个产物文件）。
    fn change_dir(&self, name: &str) -> PathBuf {
        let dir = self.changes_dir().join(name);
        fs::create_dir_all(&dir).expect("创建 change 目录失败");
        dir
    }

    /// 主仓初始化为含一个提交的 git 仓（create 建域命令面的真实 git worktree
    /// 依赖；测试环境 PATH 可达 git 与产品硬依赖同口径）。
    fn as_git_repo(&self) {
        fs::write(self.ws_root.path().join("README.md"), "# 主仓夹具\n")
            .expect("写主仓初始文件失败");
        for args in [
            vec!["init"],
            vec!["config", "user.email", "test@example.com"],
            vec!["config", "user.name", "desktop-test"],
            vec!["add", "README.md"],
            vec!["commit", "-m", "init"],
        ] {
            let output = std::process::Command::new("git")
                .arg("-C")
                .arg(self.ws_root.path())
                .args(&args)
                .output()
                .expect("git 拉起失败");
            assert!(
                output.status.success(),
                "git {} 失败: {}",
                args.join(" "),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        // worktree 新落位在 workspace git 根同级（tempdir 之外），随夹具回收
        let _ = fs::remove_dir_all(worktree_anchor(self));
    }
}

/// 新落位父锚（git 根同级 `_worktrees/<仓库目录名>`）：夹具中 git 根即
/// ws_root，纯路径派生——非 git 场景同样可断言「零落位」。
fn worktree_anchor(env: &Env) -> PathBuf {
    let ws_root = env.ws_root.path();
    ws_root
        .parent()
        .expect("ws_root 应有父目录")
        .join(vcs_runtime::WORKTREES_DIR_NAME)
        .join(ws_root.file_name().expect("ws_root 应有目录名"))
}

/// 以 MockRuntime 建测用 app，并 manage 真实 WorkspaceStores（打开 env 数据
/// 根的全局库；workspace 库经 for_root 惰性开）。
fn app_with(env: &Env) -> App<tauri::test::MockRuntime> {
    let app = tauri::test::mock_app();
    let stores = WorkspaceStores::open(env.data_dir.path()).expect("打开测试全局库失败");
    app.manage(stores);
    // run 控制注册表（get_change_detail 统一视图活面投影读取——main.rs 同构托管）；
    // ask 注册表与之同源（应答通道唯一）
    let ask_registry = Arc::new(AskRegistry::default());
    app.manage(Arc::clone(&ask_registry));
    app.manage(Arc::new(orchestration::control::ChangeFlowControl::new(
        ask_registry,
    )));
    app
}

/// 命令同源的 workspace 库实例（`for_root` 缓存缝——命令与种子命中同一实例）。
fn store_of(app: &App<tauri::test::MockRuntime>, root: &str) -> Arc<Store> {
    app.state::<WorkspaceStores>()
        .for_root(root)
        .expect("for_root 应成功")
}

/// 冷开命令首 poll 为 `Pending`：命令体落阻塞池，不在 IPC 线程内联
/// （`desktop-app-shell` 命令执行线程纪律；执行体 = `*_with` 缝）。
#[test]
fn 冷开命令首次poll为pending() {
    let env = Env::new("offload-first-poll");
    let app = app_with(&env);
    let root = env.root();
    crate::commands::assert_offloaded(super::list_changes_with(app.handle().clone(), root.clone()));
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();
    crate::commands::assert_offloaded(super::get_change_detail_with(
        app.handle().clone(),
        control,
        root.clone(),
        "seeded-active".to_owned(),
    ));
    crate::commands::assert_offloaded(super::read_artifact_with(
        app.handle().clone(),
        root.clone(),
        "seeded-active".to_owned(),
        "tasks-progress".to_owned(),
        "tasks.md".to_owned(),
    ));
    crate::commands::assert_offloaded(super::exec_output_path_with(
        app.handle().clone(),
        root.clone(),
        "seeded-active".to_owned(),
        "exec-1".to_owned(),
    ));
    crate::commands::assert_offloaded(super::read_exec_command_with(
        app.handle().clone(),
        root.clone(),
        "seeded-active".to_owned(),
        "exec-1".to_owned(),
    ));
    crate::commands::assert_offloaded(super::read_exec_output_delta_with(
        app.handle().clone(),
        root.clone(),
        "seeded-active".to_owned(),
        "exec-1".to_owned(),
        0,
    ));
    crate::commands::assert_offloaded(super::archive_change_offloaded(
        app.handle().clone(),
        root,
        "seeded-active".to_owned(),
    ));
    crate::commands::assert_offloaded(super::get_change_test_report_with(
        app.handle().clone(),
        env.root(),
        "seeded-active".to_owned(),
    ));
}

/// db 建档 active 记录（status=active 起步）。
fn seed_active(store: &Store, name: &str) {
    store
        .create_change_record(ChangeStateRecord {
            id: name.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: CREATED_AT,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: None,
            exec_root: None,
            base_commit: None,
        })
        .expect("建档 fixture 应成功");
}

/// db 建档 archived 记录（归档翻转后的形态：status + archived_at 在位）。
fn seed_archived(store: &Store, name: &str) {
    store
        .create_change_record(ChangeStateRecord {
            id: name.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: CREATED_AT,
            status: ChangeStatus::Archived,
            archived_at: Some(ARCHIVED_AT),
            active_phase: None,
            worktree: None,
            exec_root: None,
            base_commit: None,
        })
        .expect("建档 fixture 应成功");
}

/// db 建档 + 开相 + 落账一条 proposal 评估（含 checklist 一项；落账后
/// active_phase 清位——列表状态面 activePhase=null 的种子形态）。
fn seed_with_phase(store: &Store, name: &str) {
    seed_active(store, name);
    store
        .start_change_phase(name, "proposal", START_AT)
        .expect("开相 fixture 应成功");
    store
        .log_change_phase(&PhaseLogCommand {
            change_id: name.to_owned(),
            phase: "proposal".to_owned(),
            verdict: Verdict::Pass,
            report: "OK".to_owned(),
            skipped: false,
            checklist: vec![ChecklistItem {
                item: "问题清晰".to_owned(),
                pass: true,
                evidence: "L1-10".to_owned(),
            }],
            executor_session_id: None,
            evaluator_session_id: Some("eval-ses".to_owned()),
            decision_session_id: None,
            start_at: Some(START_AT),
            timestamp: LOGGED_AT,
        })
        .expect("落账 fixture 应成功");
}

// ---------------------------------------------------------------------------
// 读命令 id 透传（AC-2 :262 段 / AC-5 接线半边）：薄包装不加工，夹具 = db 种子
// + 真实目录树
// ---------------------------------------------------------------------------

/// 读命令定位参数 id 透传：list / detail / read_artifact 三命令与 core 直调
/// serde 等值；归档条目 name 恒裸名（磁盘目录名日期前缀零出线）且 id 恒在案；
/// 月分组 `2026-02` 自 `archived_at` 驱动。
#[test]
fn 读命令id透传_列表详情产物与core查询serde等值且归档条目恒裸名携id() {
    let env = Env::new("passthrough");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();

    // 种子两形态：db 建档 active（含相位落账）/ db archived（archive 树日期
    // 前缀目录在场——磁盘目录名与记录裸名相异，出线归属对拍）
    {
        let store = store_of(&app, &root);
        seed_with_phase(&store, "seeded-active");
        seed_archived(&store, "seeded-archived");
    }
    fs::write(
        env.change_dir("seeded-active").join("tasks.md"),
        "- [x] 已完成\n- [ ] 待办\n",
    )
    .expect("写 tasks.md 失败");
    fs::create_dir_all(env.archive_dir().join("2026-02-02-seeded-archived"))
        .expect("创建 archive 目录失败");

    let layout = env.layout();
    let store = store_of(&app, &root);

    // list：命令面与 core 直调 serde 等值（同库同状态，零加工）
    let via_command = list_changes(state.clone(), root.clone());
    let via_core = core_queries::list_changes(store.as_ref());
    assert_eq!(
        serde_json::to_value(&via_command).expect("命令结果序列化失败"),
        serde_json::to_value(&via_core).expect("core 结果序列化失败"),
        "薄包装不加工"
    );

    // 内容抽查：active = db 全量，主键自然序；条目携身份锚 id
    let value = serde_json::to_value(&via_command).expect("序列化失败");
    let active_names: Vec<&str> = value["active"]
        .as_array()
        .expect("active 为数组")
        .iter()
        .map(|entry| entry["name"].as_str().expect("条目含 name"))
        .collect();
    assert_eq!(active_names, vec!["seeded-active"], "db 单源全量出线");
    let seeded = &value["active"][0];
    assert_eq!(seeded["id"], json!("seeded-active"), "条目携身份锚 id");
    assert_eq!(seeded["status"], json!("active"), "db 条目携状态面");
    assert_eq!(seeded["activePhase"], json!(null), "落账清位 → null");
    assert_eq!(seeded["created"], json!("2024-09-22"), "建档日期出线");

    // archive 月分组：db archived_at 驱动（2026-02 组可达）；条目 name 恒裸名
    // （磁盘目录名 `2026-02-02-` 前缀零出线）且 id 恒在案
    let groups = value["archiveGroups"].as_array().expect("月分组数组");
    assert_eq!(groups.len(), 1, "恰一个月组");
    assert_eq!(
        groups[0]["month"],
        json!("2026-02"),
        "月分组自 archived_at（磁盘目录名日期前缀不参与）"
    );
    assert_eq!(
        groups[0]["changes"][0]["name"],
        json!("seeded-archived"),
        "归档条目 name 恒裸名（磁盘目录名日期前缀零出线）"
    );
    assert_eq!(
        groups[0]["changes"][0]["id"],
        json!("seeded-archived"),
        "归档条目 id 恒在案"
    );
    assert_eq!(groups[0]["changes"][0]["status"], json!("archived"));

    // read_artifact：命令面与 core 直调 serde 等值（id → 记录 → name 目录定位）
    let record = store
        .find_change_record("seeded-active")
        .expect("查档应成功")
        .expect("建档在案");
    let location =
        core_queries::locate_change(&layout, record.worktree.as_deref(), record.name.as_str())
            .expect("记录供给定位应命中");
    let via_artifact = read_artifact(
        state.clone(),
        root.clone(),
        "seeded-active".to_owned(),
        "tasks-progress".to_owned(),
        "tasks.md".to_owned(),
    )
    .expect("产物读取应 Some");
    let via_core_artifact =
        workflow::artifacts::read_artifact(&location.dir, "tasks-progress", "tasks.md")
            .expect("core 产物读取应 Some");
    assert_eq!(
        serde_json::to_value(&via_artifact).expect("命令结果序列化失败"),
        serde_json::to_value(&via_core_artifact).expect("core 结果序列化失败"),
        "薄包装不加工（read_artifact 命令面）"
    );

    // detail：命令面与 core 直调 serde 等值；建档 change 全状态面
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();
    let via_detail = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "seeded-active".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    let via_core_detail = core_queries::change_detail(&layout, store.as_ref(), "seeded-active")
        .expect("直调应 Ok")
        .expect("直调应 Some");
    assert_eq!(
        serde_json::to_value(&via_detail.detail).expect("命令结果序列化失败"),
        serde_json::to_value(&via_core_detail).expect("core 结果序列化失败"),
        "薄包装不加工"
    );
    assert!(
        via_detail.active_run.is_none(),
        "零运行 run → activeRun null"
    );
    let via_detail = &via_detail.detail;
    assert_eq!(via_detail.id, "seeded-active", "详情携身份锚 id");
    assert_eq!(via_detail.name, "seeded-active", "详情 name 自记录直读");
    assert_eq!(via_detail.status, Some(ChangeStatus::Active));
    assert_eq!(
        via_detail.pipeline.len(),
        10,
        "固定 10 站全量输出（initialize 表头 + 末列 archive）"
    );
    let proposal = via_detail
        .pipeline
        .iter()
        .find(|station| station.phase == "proposal")
        .expect("proposal 站在场");
    assert_eq!(proposal.attempts.len(), 1, "落账 attempt 重组入站");
    assert_eq!(
        proposal.attempts[0].checklist.len(),
        1,
        "checklist 子行内联"
    );
    assert!(
        !via_detail.artifacts.is_empty(),
        "产物清单非空（tasks.md 特化 kind）"
    );
    assert!(via_detail.active_phase.is_none(), "落账清位 → null");
}

/// 目录树字节快照（相对路径 → 内容；空内容行记目录名）：命令链路零写证据。
fn tree_snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("遍历目录失败").flatten() {
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .expect("相对路径")
                .to_string_lossy()
                .into_owned();
            if path.is_dir() {
                files.push((relative, Vec::new()));
                stack.push(path);
            } else {
                files.push((relative, fs::read(&path).expect("读文件失败")));
            }
        }
    }
    files.sort();
    files
}

// ---------------------------------------------------------------------------
// 磁盘-only 零呈现（AC-3 命令面半边）：db 单源——无记录的存量 CLI 目录零入列
// ---------------------------------------------------------------------------

/// 主仓磁盘-only 目录（存量 CLI change，db 零记录）在位：list 命令零呈现该
/// 条目、detail / read_artifact 命令按该 id 均为 None（不可达）、目录字节零
/// 变化、零 db 建档。
#[test]
fn 磁盘only零呈现_命令面零入列不可达且目录字节零变化() {
    let env = Env::new("disk-only");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();

    // 磁盘-only 形态：主仓 change 目录 + 产物文件在场，db 零记录
    let docs_only = env.change_dir("docs-only");
    fs::write(docs_only.join("proposal.md"), "# 存量 CLI change\n").expect("写产物失败");
    let before = tree_snapshot(&env.changes_dir());

    // list 命令零呈现：空清单（不入列、不报错）
    let list = list_changes(state.clone(), root.clone());
    assert!(list.active.is_empty(), "磁盘-only 零入列（db 单源命令面）");
    assert!(list.archive_groups.is_empty(), "零月分组");
    // detail / read_artifact 命令按该 id → None（未建档；零磁盘目录解析回退）
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();
    assert!(
        matches!(
            get_change_detail(
                state.clone(),
                control.clone(),
                root.clone(),
                "docs-only".to_owned()
            ),
            Ok(None)
        ),
        "磁盘-only 详情 Ok(None)（未建档——真未找到语义，MUST NOT Err）"
    );
    // name 冒充 id：磁盘与 db 均无的 name 形态串 → 同 Ok(None)（不虚构活面）
    assert!(
        matches!(
            get_change_detail(
                state.clone(),
                control,
                root.clone(),
                "never-seeded-name".to_owned()
            ),
            Ok(None)
        ),
        "name 冒充 id → Ok(None)（零磁盘回退、不虚构活面）"
    );
    assert!(
        read_artifact(
            state,
            root,
            "docs-only".to_owned(),
            "markdown-doc".to_owned(),
            "proposal.md".to_owned()
        )
        .is_none(),
        "磁盘-only 产物读取 None（未建档）"
    );

    // 目录字节零变化 + 零 db 建档（读取链路零写零建档）
    assert_eq!(
        tree_snapshot(&env.changes_dir()),
        before,
        "磁盘目录字节零变化"
    );
    assert!(
        store_of(&app, &env.root())
            .list_change_records()
            .expect("查清单应成功")
            .is_empty(),
        "零 db 建档"
    );
}

#[test]
fn read_artifact信封出线持衡_五字段往返与负路径越权source拒绝() {
    let env = Env::new("read-artifact");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();

    // 种子：db 建档 + 磁盘 tasks.md（产物文件真实组合）
    {
        let store = store_of(&app, &root);
        seed_active(&store, "with-tasks");
    }
    fs::write(
        env.change_dir("with-tasks").join("tasks.md"),
        "- [x] 已完成\n- [ ] 待办\n",
    )
    .expect("写 tasks.md 失败");
    // 越权目标：change 目录树外的秘密文件（workspace 根）
    fs::write(env.ws_root.path().join("secret.md"), "# 不应被越权读取").expect("写根 secret 失败");

    // 正向：五字段信封往返（信封出线持衡）
    let envelope = read_artifact(
        state.clone(),
        root.clone(),
        "with-tasks".into(),
        "tasks-progress".into(),
        "tasks.md".into(),
    )
    .expect("有效读取应返回 Some");
    assert_eq!(envelope.kind, "tasks-progress");
    assert_eq!(envelope.version, 1);
    assert_eq!(envelope.payload["total"], 2);
    assert_eq!(envelope.payload["done"], 1);
    assert!(envelope.fallback_text.is_some(), "保底文本在场");

    // 负路径：未注册 kind / 不存在 source → None
    assert!(
        read_artifact(
            state.clone(),
            root.clone(),
            "with-tasks".into(),
            "file-log".into(),
            "tasks.md".into()
        )
        .is_none(),
        "未注册 kind → None"
    );
    assert!(
        read_artifact(
            state.clone(),
            root.clone(),
            "with-tasks".into(),
            "markdown-doc".into(),
            "没有这个.md".into()
        )
        .is_none(),
        "不存在 source → None"
    );

    // 越权 source 在命令边界被拒绝（core 守卫经命令链可达，不逃逸 change 目录）
    for hostile in [
        "../secret.md",
        "with-tasks/../../secret.md",
        "..\\..\\secret.md",
        "C:\\evil\\secret.md",
        "/secret.md",
        "..",
        "",
    ] {
        assert!(
            read_artifact(
                state.clone(),
                root.clone(),
                "with-tasks".into(),
                "markdown-doc".into(),
                hostile.to_string()
            )
            .is_none(),
            "命令边界必须拒绝敌意 source {hostile:?}"
        );
    }
    assert!(
        read_artifact(
            state.clone(),
            root,
            "with-tasks".into(),
            "markdown-doc".into(),
            "tasks.md".into()
        )
        .is_some(),
        "合法 source 不应被误伤"
    );
}

// ---------------------------------------------------------------------------
// create 接线（AC-1 命令半边）：写面三合一 + 返回 DTO 增 id + 立即可见可发起
// ---------------------------------------------------------------------------

#[tokio::test]
async fn create接线_建域落位_返回dto增id且按id立即可见可发起() {
    // 真实 git 仓夹具 + ProcessWorktree spawn 均依赖 PATH 可达 git——与
    // PATH 隔离用例（change_flow / exec）经共享锁串行化（命令级先例）
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("create-wire");
    env.as_git_repo();
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let goal = "修复登录重试的竞态问题";

    let outcome = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "fix-bug".to_owned(),
        goal.to_owned(),
        "fix-bug".to_owned(),
        "requirement".to_owned(),
    )
    .await
    .expect("合法输入经命令层应 Ok");

    // 返回 DTO 恰六键：id（铸出的身份锚）/ name / created / worktree（刻意
    // 出线的落位锚）/ execRoot（执行根原始列）/ warnings
    let value = serde_json::to_value(&outcome).expect("序列化失败");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("序列化为对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec!["created", "execRoot", "id", "name", "warnings", "worktree"],
        "恰六键面（id 为身份锚、worktree 与 execRoot 为刻意出线的两根）"
    );
    assert!(!outcome.id.is_empty(), "铸出 id 非空（身份锚）");
    assert_ne!(
        outcome.id, outcome.name,
        "铸出 id 与 name 相异（主键非 name）"
    );
    assert_eq!(outcome.name, "fix-bug");
    assert_eq!(
        outcome.created.len(),
        10,
        "created 为 UTC YYYY-MM-DD（取 db 建档 created_at）"
    );
    let worktree = vcs_runtime::placement(env.ws_root.path())
        .expect("worktree 落位派生")
        .root
        .join("fix-bug");
    assert_eq!(
        outcome.worktree,
        worktree.to_string_lossy(),
        "worktree 落位 = git 根同级 _worktrees/<仓库目录名>/<name>（vcs 单点派生）"
    );

    // 建域磁盘半边：worktree 内目录 + explore.md（goal 原文）；主仓 active 树
    // 零目录（编辑落点囚于 worktree）；零 workflow.json 产出
    let dir = resolve(&worktree).changes_root.join("fix-bug");
    assert!(dir.is_dir(), "worktree 内目录建树落位");
    assert_eq!(
        fs::read_to_string(dir.join("explore.md")).expect("读 explore.md 失败"),
        goal,
        "explore.md 落最初 goal 原文"
    );
    assert!(
        !env.changes_dir().join("fix-bug").exists(),
        "主仓 active 树不含该目录"
    );
    assert!(
        !dir.join("workflow.json").exists(),
        "零 workflow.json 产出（双向墙写半边）"
    );

    // 三合一 db 半边：建档记录在案（按铸出 id 寻址；id 与库内逐字一致）
    let record = store_of(&app, &root)
        .find_change_record(&outcome.id)
        .expect("查档应成功")
        .expect("建档记录在案");
    assert_eq!(record.id, outcome.id, "CreateOutcome.id 与库内逐字一致");
    assert_eq!(record.name, "fix-bug", "name 为可展示属性");
    assert_eq!(record.status, ChangeStatus::Active);
    assert_eq!(record.workflow_type, "requirement");
    assert!(record.active_phase.is_none(), "建档起步零开相");
    assert_eq!(
        record.worktree.as_deref(),
        Some(worktree.to_string_lossy().as_ref()),
        "建档记录携 worktree 执行锚"
    );
    assert!(record.base_commit.is_some(), "建档记录携 base_commit 基线");

    // 成功立即可见可发起：list / detail 按 id 即刻呈现
    let list = list_changes(state.clone(), root.clone());
    let entry = list
        .active
        .iter()
        .find(|entry| entry.id == outcome.id)
        .expect("清单即刻可见（按 id 寻址）");
    assert_eq!(entry.name, "fix-bug", "条目 name 为展示属性");
    assert_eq!(entry.status, Some(ChangeStatus::Active));
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();
    let unified = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        outcome.id.clone(),
    )
    .expect("详情命令应 Ok")
    .expect("详情即刻可见（按 id 寻址）");
    assert_eq!(unified.detail.id, outcome.id, "详情身份锚与铸出同源");
    assert_eq!(unified.detail.status, Some(ChangeStatus::Active));
    assert_eq!(
        unified.detail.pipeline.len(),
        10,
        "空流水线 10 站全量（initialize 表头 + 发起面就绪，末列 archive）"
    );
    assert!(unified.active_run.is_none());
    // name 非寻址键：按 name 查询不可达（一切寻址以 id 为准）——Ok(None) 空
    // 结果语义（非 Err，读命令零错误出线）
    assert!(
        matches!(
            get_change_detail(state, control, root, "fix-bug".to_owned()),
            Ok(None)
        ),
        "name 非寻址键（未建档 id → Ok(None)）"
    );
}

// ---------------------------------------------------------------------------
// create title 透传（explore-name-file-binding AC-2 / AC-8 手动新建默认）：
// create_change IPC 保持三参、内部 title = name；create_change_with 增 title
// 参数并透传 write::create；库内建档记录 title 与清单出线逐字一致。
// ---------------------------------------------------------------------------

/// create title 透传：`create_change_with` 显式 title → 库内建档记录 title
/// 逐字一致（name 裸名零污染）；`create_change` IPC 三参内部口径（title =
/// name）形态亦逐字落库；清单条目 title 随 ChangeSummary 投影出线。
#[tokio::test]
async fn create_title透传_显式值落库且默认name形态() {
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("create-title");
    env.as_git_repo();
    let app = app_with(&env);
    let root = env.root();

    // 显式 title：透传 write::create 并落库
    let explicit = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "fix-title".to_owned(),
        "goal".to_owned(),
        "人类可读标题".to_owned(),
        "requirement".to_owned(),
    )
    .await
    .expect("显式 title 应 Ok");
    let record = store_of(&app, &root)
        .find_change_record(&explicit.id)
        .expect("查档应成功")
        .expect("建档在案");
    assert_eq!(record.title, "人类可读标题", "建档记录 title 逐字透传");
    assert_ne!(record.title, record.name, "title 与 name 双字段可辨");
    assert_eq!(record.name, "fix-title", "name 恒裸名零污染");

    // 默认形态（create_change IPC 内部 title = name 的口径）
    let defaulted = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "fix-default".to_owned(),
        "goal".to_owned(),
        "fix-default".to_owned(),
        "requirement".to_owned(),
    )
    .await
    .expect("默认 title 应 Ok");
    let defaulted_record = store_of(&app, &root)
        .find_change_record(&defaulted.id)
        .expect("查档应成功")
        .expect("建档在案");
    assert_eq!(
        defaulted_record.title, defaulted_record.name,
        "create_change 内部 title = name（手动新建默认）"
    );

    // 清单 title 出线（ChangeSummary 投影）
    let list = list_changes(app.state::<WorkspaceStores>(), root.clone());
    let entry = list
        .active
        .iter()
        .find(|entry| entry.id == explicit.id)
        .expect("清单即刻可见");
    assert_eq!(entry.title, "人类可读标题", "清单条目 title 出线");
    assert_eq!(entry.name, "fix-title", "条目 name 恒裸名");
}

/// create_change IPC 四参签面（边界 / 改写）：title 不扩 IPC 入参面，
/// workflow_type 扩为第四业务入参——`create_change` 恰 (app, root, name, goal,
/// workflow_type) 五形参、`create_change_with` 六形参（title 为泛型测试缝追加）。
/// 编译面锚（不实际调用，不起运行时）。
#[test]
fn create_change四参签面_workflow_type扩ipc入参() {
    fn assert_six<F, Fut>(_f: F)
    where
        F: Fn(
            tauri::AppHandle,
            Channel<crate::commands::CreateProgressEvent>,
            String,
            String,
            String,
            String,
        ) -> Fut,
    {
    }
    fn assert_seven<F, Fut>(_f: F)
    where
        F: Fn(
            tauri::AppHandle<tauri::test::MockRuntime>,
            Channel<crate::commands::CreateProgressEvent>,
            String,
            String,
            String,
            String,
            String,
        ) -> Fut,
    {
    }
    assert_six(create_change);
    assert_seven(create_change_with::<tauri::test::MockRuntime>);
}

// ---------------------------------------------------------------------------
// archive 接线（AC-7 命令半边）：双写成功 + ArchiveOutcome + 月分组可达
// ---------------------------------------------------------------------------

#[test]
fn archive接线_双写成功返回outcome且随后list按月分组可达() {
    let env = Env::new("archive-wire");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let name = "to-archive";

    // 种子：db 建档 + 磁盘目录（双载体真实组合；archive 树预建——真实
    // workspace 内 OpenSpec CLI 归档树恒在场，rename 目标父目录须存在）
    {
        let store = store_of(&app, &root);
        seed_active(&store, name);
    }
    fs::create_dir_all(env.archive_dir()).expect("创建 archive 树失败");
    fs::write(
        env.change_dir(name).join("proposal.md"),
        "# 提案\n\n- [x] 完成\n",
    )
    .expect("写 proposal 失败");

    let outcome = archive_change_with(app.handle().clone(), root.clone(), name.to_owned())
        .expect("归档应成功");

    // 返回 ArchiveOutcome：name + UTC 日期
    assert_eq!(outcome.name, name, "主键 name 不变");
    assert_eq!(
        outcome.archived_date.len(),
        10,
        "archived_date 为 UTC YYYY-MM-DD"
    );

    // db 半边：status 翻转 + archived_at 落库，id / name 均不随目录改名变
    let record = store_of(&app, &root)
        .find_change_record(name)
        .expect("查档应成功")
        .expect("建档记录在案");
    assert_eq!(record.status, ChangeStatus::Archived, "db status 翻转");
    assert!(record.archived_at.is_some(), "archived_at 落库");
    assert_eq!(record.id, name, "主键 id 不随目录改名变");
    assert_eq!(record.name, name, "name 不随目录改名变");

    // fs 半边：active 树目录改名入 archive 树（日期前缀）
    assert!(
        !env.changes_dir().join(name).exists(),
        "active 树目录已挪走"
    );
    let archived_dir = env
        .archive_dir()
        .join(format!("{}-{name}", outcome.archived_date));
    assert!(archived_dir.is_dir(), "archive 树日期前缀目录落位");

    // 随后 list 命令按月分组可达：月组自 archived_at、条目 name 恒裸名
    // （磁盘目录名日期前缀零出线）且 id 恒在案
    let list = list_changes(state.clone(), root);
    assert!(
        list.active.iter().all(|entry| entry.name != name),
        "active 清单不再含已归档条目"
    );
    assert_eq!(list.archive_groups.len(), 1, "恰一个月组（分组可达）");
    let group = &list.archive_groups[0];
    assert_eq!(
        group.month.as_deref(),
        Some(&outcome.archived_date[..7]),
        "db archived_at 驱动月分组"
    );
    assert_eq!(group.changes[0].name, name, "归档条目 name 恒裸名");
    assert_eq!(group.changes[0].id, name, "归档条目 id 恒在案");
    assert_eq!(group.changes[0].status, Some(ChangeStatus::Archived));
}

// ---------------------------------------------------------------------------
// archive 错误映射（三件事薄包装不吞错不加工）：无建档 / 目标冲突 / blank 参数
// ---------------------------------------------------------------------------

#[test]
fn archive错误映射_无建档与目标冲突与blank参数各自显式err() {
    let env = Env::new("archive-err");
    let app = app_with(&env);
    let root = env.root();

    // 无建档：active 树目录在场、db 零记录 → 显式 Err（拒绝先于一切变更）
    fs::create_dir_all(env.change_dir("legacy-only")).expect("创建 legacy 目录失败");
    let err = archive_change_with(app.handle().clone(), root.clone(), "legacy-only".to_owned())
        .expect_err("无建档应 Err");
    assert!(
        err.contains("legacy-only") && err.contains("未建档"),
        "无建档记因: {err}"
    );
    assert!(
        env.changes_dir().join("legacy-only").is_dir(),
        "零 fs 变更（目录未挪动）"
    );
    assert!(
        store_of(&app, &root)
            .list_change_records()
            .expect("查清单应成功")
            .is_empty(),
        "零 db 变更"
    );

    // 目标冲突：预置 archive 树 `YYYY-MM-DD-<name>`（日期取自一次先行归档的
    // 返回值——同 UTC 日内确定性）→ 先查拒绝，db 零变更
    {
        let store = store_of(&app, &root);
        seed_active(&store, "conflict-first");
        seed_active(&store, "conflict-second");
    }
    fs::create_dir_all(env.archive_dir()).expect("创建 archive 树失败");
    env.change_dir("conflict-first");
    env.change_dir("conflict-second");
    let today = archive_change_with(
        app.handle().clone(),
        root.clone(),
        "conflict-first".to_owned(),
    )
    .expect("先行归档应成功")
    .archived_date;
    fs::create_dir_all(env.archive_dir().join(format!("{today}-conflict-second")))
        .expect("预置冲突目标失败");
    let err = archive_change_with(
        app.handle().clone(),
        root.clone(),
        "conflict-second".to_owned(),
    )
    .expect_err("目标冲突应 Err");
    assert!(err.contains("归档目标已存在"), "目标冲突记因: {err}");
    assert!(
        env.changes_dir().join("conflict-second").is_dir(),
        "active 树目录未被挪动"
    );
    assert_eq!(
        store_of(&app, &root)
            .find_change_record("conflict-second")
            .expect("查档应成功")
            .expect("建档在案")
            .status,
        ChangeStatus::Active,
        "db 零变更（status 未翻转）"
    );

    // blank 参数：命令层显式文案（写无空结果语义；id 语境）
    let err = archive_change_with(app.handle().clone(), String::new(), "任意".to_owned())
        .expect_err("blank root 应 Err");
    assert_eq!(err, "非法 root: 不得为空白");
    let err = archive_change_with(app.handle().clone(), root.clone(), "   ".to_owned())
        .expect_err("blank id 应 Err");
    assert_eq!(err, "非法 id: 不得为空白");
}

// ---------------------------------------------------------------------------
// create 错误映射：同名 active 冲突 → Err 且零目录零建档（D5 前置检查可达）
// ---------------------------------------------------------------------------

#[tokio::test]
async fn create错误映射_同名active冲突err且零目录零建档() {
    let env = Env::new("create-conflict");
    let app = app_with(&env);
    let root = env.root();

    // 种子：db 同名 active 在场（零磁盘目录——纯 db 冲突形态）
    {
        let store = store_of(&app, &root);
        seed_active(&store, "fix-bug");
    }

    let err = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "fix-bug".to_owned(),
        "goal".to_owned(),
        "fix-bug".to_owned(),
        "requirement".to_owned(),
    )
    .await
    .expect_err("同名 active 冲突应 Err");
    assert!(
        err.contains("fix-bug") && err.contains("已存在同名建档记录"),
        "冲突记因（db 半边先于 IO）: {err}"
    );

    // 零目录创建 + db 零新建档
    assert!(!env.changes_dir().join("fix-bug").exists(), "零目录创建");
    let records = store_of(&app, &root)
        .list_change_records()
        .expect("查清单应成功");
    assert_eq!(records.len(), 1, "零新建档（仅种子一行）");
    assert_eq!(records[0].name, "fix-bug");
}

// ---------------------------------------------------------------------------
// blank root 双口径（既有口径持衡）：读命令早退空结果 / create 显式 Err
// ---------------------------------------------------------------------------

#[tokio::test]
async fn blank_root双口径_读命令早退空结果_create显式err() {
    let env = Env::new("blank-root");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();

    for root in [String::new(), "   ".to_owned(), "\t".to_owned()] {
        // 读命令：空结果语义（不报错、不进入查询链路）——Ok(None)（MUST NOT Err）
        let list = list_changes(state.clone(), root.clone());
        assert!(list.active.is_empty(), "空 root 清单为空");
        assert!(list.archive_groups.is_empty(), "空 root 月分组为空");
        assert!(
            matches!(
                get_change_detail(
                    state.clone(),
                    control.clone(),
                    root.clone(),
                    "任意".to_owned()
                ),
                Ok(None)
            ),
            "空 root 详情 Ok(None)（空结果语义维持，MUST NOT Err 出线）"
        );
        assert!(
            read_artifact(
                state.clone(),
                root.clone(),
                "任意".into(),
                "markdown-doc".into(),
                "x.md".into()
            )
            .is_none(),
            "空 root 产物读取为 None"
        );

        // 写命令：显式 Err（不进入写面链路）
        let err = create_change_with(
            app.handle().clone(),
            progress_channel(),
            root.clone(),
            "fix-bug".to_owned(),
            "goal".to_owned(),
            "fix-bug".to_owned(),
            "requirement".to_owned(),
        )
        .await
        .expect_err("blank root create 应 Err");
        assert_eq!(
            err, "非法 root: 不得为空白",
            "命令层拦截文案（不进入写面链路）"
        );
    }

    assert!(
        !env.layout().changes_root.exists(),
        "零产生（拒绝面无目录无文件）"
    );
}

/// root 不可寻址（磁盘上不存在的路径——canonicalize 失败 → `for_root` Err）→
/// `Ok(None)`（开库失败空结果语义维持，D4——MUST NOT Err 出线）。
#[test]
fn 不可寻址root开库失败_ok_none空结果语义维持() {
    let env = Env::new("unreachable-root");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();
    // 数据根内幽灵子目录（不存在 → canonicalize 失败 → for_root Err）
    let ghost_root = env.ws_root.path().join("幽灵子目录/不存在");
    assert!(
        !ghost_root.exists(),
        "夹具前置：不可寻址 root 路径确实不在磁盘"
    );

    assert!(
        matches!(
            get_change_detail(
                state,
                control,
                ghost_root.to_string_lossy().into_owned(),
                "seeded-active".to_owned()
            ),
            Ok(None)
        ),
        "不可寻址 root → Ok(None)（开库失败空结果语义维持，非 Err）"
    );
}

// ---------------------------------------------------------------------------
// worktree 维度（design D2/D12/D13）：create 拒绝映射 / detail 与 read_artifact
// worktree 感知 / list 归组随动 / 归档引导命令面
// ---------------------------------------------------------------------------

/// db 建档携 worktree 执行锚的 active 记录 + worktree 内产物树（merge 前主仓
/// 两树未命中的读命令夹具；落位取存量数据根形态，与新派生解耦——记录路径
/// 即执行锚）。`id` 与 `name` 刻意相异：磁盘目录名恒由记录 `name` 供给
///（id → 记录 → name 分辨率单点的比对锚）。
fn seed_worktree_change(
    env: &Env,
    app: &App<tauri::test::MockRuntime>,
    id: &str,
    name: &str,
) -> PathBuf {
    let worktree = env
        .data_dir
        .path()
        .join("worktrees")
        .join("fixture-segment")
        .join(name);
    let change_dir = resolve(&worktree).changes_root.join(name);
    fs::create_dir_all(&change_dir).expect("预置 worktree change 目录失败");
    fs::write(change_dir.join("proposal.md"), "# worktree 内提案").expect("预置产物失败");
    store_of(app, &env.root())
        .create_change_record(ChangeStateRecord {
            id: id.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: CREATED_AT,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: Some(worktree.to_string_lossy().into_owned()),
            exec_root: None,
            base_commit: Some("0000000000000000000000000000000000000001".to_owned()),
        })
        .expect("worktree 建档 fixture 应成功");
    worktree
}

/// create 命令拒绝映射：非 git 仓 root → 写面 Err 透传前端（引导文案面——
/// 不静默回退主 root 创建）；零目录零建档。
#[tokio::test]
async fn create拒绝映射_非git仓err透传且零产生() {
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("create-not-git");
    // 普通目录形态（不调 as_git_repo——非 git 仓）
    let app = app_with(&env);

    let err = create_change_with(
        app.handle().clone(),
        progress_channel(),
        env.root(),
        "fix-bug".to_owned(),
        "goal".to_owned(),
        "fix-bug".to_owned(),
        "requirement".to_owned(),
    )
    .await
    .expect_err("非 git 仓应 Err");

    assert!(
        err.contains("非 git 仓"),
        "写面 Err 透传前端（引导文案面），实际: {err}"
    );
    let records = store_of(&app, &env.root())
        .list_change_records()
        .expect("查清单应成功");
    assert!(records.is_empty(), "零建档");
    assert!(!env.changes_dir().exists(), "零目录（主仓 active 树未建）");
    assert!(
        !worktree_anchor(&env).exists(),
        "零 worktree 落位（非 git 仓在落位派生处即拒绝）"
    );
}

/// detail worktree 感知：记录携 worktree + 主仓两树未命中 + worktree 内产物
/// 树 → `get_change_detail` 按 **id** Some 且 `worktree` 出线、artifacts 命中
/// worktree 内文件（record 先读后定位的命令面证据；目录名由记录 name 供给）。
#[tokio::test]
async fn detail_worktree感知_出线且产物命中worktree内文件() {
    let env = Env::new("detail-worktree");
    let app = app_with(&env);
    let worktree = seed_worktree_change(&env, &app, "id-wt-detail", "wt-detail-change");

    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();
    let detail = get_change_detail(
        app.state::<WorkspaceStores>(),
        control,
        env.root(),
        "id-wt-detail".to_owned(),
    )
    .expect("worktree 详情命令应 Ok")
    .expect("worktree 记录详情应 Some")
    .detail;

    assert_eq!(detail.id, "id-wt-detail", "身份锚 id 出线");
    assert_eq!(
        detail.name, "wt-detail-change",
        "name 自记录直读（id → 记录 → name 分辨率单点）"
    );
    assert_eq!(
        detail.worktree.as_deref(),
        Some(worktree.to_string_lossy().as_ref()),
        "worktree 出线（与库内记录同源）"
    );
    assert!(
        detail
            .artifacts
            .iter()
            .any(|artifact| artifact.kind == "markdown-doc" && artifact.source == "proposal.md"),
        "artifacts 命中 worktree 内文件（主仓两树未命中），实际: {:?}",
        detail.artifacts
    );
    assert_eq!(detail.status, Some(ChangeStatus::Active), "状态面在");
}

/// read_artifact worktree 命中：同上夹具 → `read_artifact` 经 id → 记录 →
/// worktree / name 回退读取产物信封成功（主仓 miss 不致落空）；legacy 记录 →
/// 主仓两树既有解析持衡（miss → None）。
#[tokio::test]
async fn read_artifact_worktree命中_主仓miss不落空且legacy持衡() {
    let env = Env::new("artifact-worktree");
    let app = app_with(&env);
    seed_worktree_change(&env, &app, "id-wt-artifact", "wt-artifact-change");

    // worktree 回退命中：markdown-doc 信封读取成功（按 id 寻址，目录名自记录）
    let envelope = read_artifact(
        app.state::<WorkspaceStores>(),
        env.root(),
        "id-wt-artifact".to_owned(),
        "markdown-doc".to_owned(),
        "proposal.md".to_owned(),
    )
    .expect("worktree 回退应命中");
    let payload = serde_json::to_value(&envelope).expect("信封序列化应成功");
    assert!(
        payload.to_string().contains("# worktree 内提案"),
        "信封载荷命中 worktree 内文件内容，实际: {payload}"
    );

    // legacy 半边：无 worktree 记录 + 主仓两树未命中 → None（既有解析持衡）
    let store = store_of(&app, &env.root());
    seed_active(&store, "legacy-miss");
    assert!(
        read_artifact(
            app.state::<WorkspaceStores>(),
            env.root(),
            "legacy-miss".to_owned(),
            "markdown-doc".to_owned(),
            "proposal.md".to_owned(),
        )
        .is_none(),
        "legacy 记录无 worktree 回退（主仓 miss → None 持衡）"
    );
}

// ---------------------------------------------------------------------------
// 执行根维度（`record.exec_root()` 访问器供给读面）：read_artifact 与四条
// exec 读命令的候选探测锚执行根
// ---------------------------------------------------------------------------

/// 子目录 workspace 读面夹具：主仓 changes 树零目录、host 无 openspec 树、
/// 产物与 exec 落盘均在 `host/rel`（执行根）内。返回执行根路径。
fn seed_exec_root_change(
    env: &Env,
    app: &App<tauri::test::MockRuntime>,
    id: &str,
    name: &str,
    rel: &str,
) -> PathBuf {
    let host = env
        .data_dir
        .path()
        .join("worktrees")
        .join("repo")
        .join(name);
    let exec_root = host.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
    let change_dir = resolve(&exec_root).changes_root.join(name);
    fs::create_dir_all(&change_dir).expect("预置执行根 change 目录失败");
    fs::write(change_dir.join("proposal.md"), "# 执行根内提案").expect("预置执行根产物失败");
    store_of(app, &env.root())
        .create_change_record(ChangeStateRecord {
            id: id.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: CREATED_AT,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: Some(host.to_string_lossy().into_owned()),
            exec_root: Some(exec_root.to_string_lossy().into_owned()),
            base_commit: None,
        })
        .expect("双根建档 fixture 应成功");
    exec_root
}

/// `read_artifact()`（正向）：子目录 workspace（产物在 `exec_root` 的 change
/// 目录）→ 信封非 `None` 且内容逐字。
#[tokio::test]
async fn read_artifact_执行根命中且内容逐字() {
    let env = Env::new("artifact-exec-root");
    let app = app_with(&env);
    let exec_root = seed_exec_root_change(
        &env,
        &app,
        "id-exec-artifact",
        "exec-change",
        "packages/desktop",
    );

    let envelope = read_artifact(
        app.state::<WorkspaceStores>(),
        env.root(),
        "id-exec-artifact".to_owned(),
        "markdown-doc".to_owned(),
        "proposal.md".to_owned(),
    )
    .expect("执行根回退应命中");

    let rendered = serde_json::to_string(&envelope).expect("信封序列化应成功");
    assert!(
        rendered.contains("执行根内提案"),
        "产物内容逐字回读（定位锚 = 执行根），实际: {rendered}"
    );
    assert!(
        !resolve(env.ws_root.path())
            .changes_root
            .join("exec-change")
            .exists(),
        "主仓 changes 树零目录（命中面唯一为执行根）"
    );
    assert!(
        !resolve(exec_root.parent().expect("执行根应有父目录"))
            .changes_root
            .join("exec-change")
            .exists(),
        "host 根下无 change 目录（不误读落位根）"
    );
}

/// `change_dirs()`（正向）：active 记录（`exec_root` 在场）→ 四条 exec 读命令
/// 命中 `exec_root` 内文件（候选首项为执行根）。
#[test]
fn exec_output_path_执行根记录经name定位命中() {
    let env = Env::new("exec-exec-root");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let exec_root =
        seed_exec_root_change(&env, &app, "id-exec-output", "exec-output", "client/app");

    let exec_id = exec::record_exec_output(
        &exec_root,
        "exec-output",
        foundation::layout::ReportSlot::Test,
        b"exec root stdout\n".as_slice(),
    )
    .expect("执行根落盘应成功");

    let path = exec_output_path(state, root, "exec-output".to_owned(), exec_id.clone())
        .expect("执行根内记录经 name 定位应命中路径");
    assert_eq!(
        String::from_utf8_lossy(&fs::read(&path).expect("`.log` 应可读")),
        "exec root stdout\n",
        "路径指向执行根落盘字节"
    );
    assert!(
        std::path::Path::new(&path).starts_with(&exec_root),
        "命中路径在执行根内，实际: {path}"
    );
}

/// `change_dirs()`（边界）：同名 active + archived 记录并存——两条记录的 `name`
/// 与查询参数逐字相同（都是 `dupe`，只有 `id` / `status` / 根列不同）→ 候选序：
/// 非 archived 的 `exec_root` 优先 → archived 的陈旧 `worktree`（`exec_root = None`
/// 经访问器回落）→ `None`（主仓）；去重语义不变（两 change 各自 exec_id 均可回读）。
#[test]
fn exec_output_path_同名共存候选序_active执行根先于archived陈旧根() {
    let env = Env::new("exec-two-roots");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();

    // active：host 整树 + 其下逐段 join 的真后代执行根（产物与 exec 落执行根）
    let active_host = env
        .data_dir
        .path()
        .join("worktrees")
        .join("repo")
        .join("dupe-host");
    let active_exec_root = active_host.join("packages").join("desktop");
    let active_dir = resolve(&active_exec_root).changes_root.join("dupe");
    fs::create_dir_all(&active_dir).expect("预置 active 执行根目录失败");
    let store = store_of(&app, &root);
    store
        .create_change_record(ChangeStateRecord {
            id: "active-id".to_owned(),
            name: "dupe".to_owned(),
            title: "dupe".to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: CREATED_AT,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: Some(active_host.to_string_lossy().into_owned()),
            exec_root: Some(active_exec_root.to_string_lossy().into_owned()),
            base_commit: None,
        })
        .expect("active 建档 fixture 应成功");
    let active_exec_id = exec::record_exec_output(
        &active_exec_root,
        "dupe",
        foundation::layout::ReportSlot::Test,
        b"active stdout\n".as_slice(),
    )
    .expect("active 落盘应成功");

    // archived：旧归档记录（清零前的存量形态，worktree 列仍携路径）
    let stale = env.data_dir.path().join("worktrees").join("stale-dupe");
    let stale_dir = resolve(&stale).changes_root.join("dupe");
    fs::create_dir_all(&stale_dir).expect("预置 archived 陈旧目录失败");
    let archived_exec_id = exec::record_exec_output(
        &stale,
        "dupe",
        foundation::layout::ReportSlot::Test,
        b"archived stdout\n".as_slice(),
    )
    .expect("archived 落盘应成功");
    store
        .create_change_record(ChangeStateRecord {
            id: "archived-id".to_owned(),
            name: "dupe".to_owned(),
            title: "dupe".to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: CREATED_AT,
            status: ChangeStatus::Archived,
            archived_at: Some(ARCHIVED_AT),
            active_phase: None,
            worktree: Some(stale.to_string_lossy().into_owned()),
            exec_root: None,
            base_commit: None,
        })
        .expect("archived 建档 fixture 应成功");

    let active_path = exec_output_path(
        state.clone(),
        root.clone(),
        "dupe".to_owned(),
        active_exec_id,
    )
    .expect("active 的执行根候选命中");
    assert!(
        std::path::Path::new(&active_path).starts_with(&active_exec_root),
        "非 archived 的执行根先探（不被 stale 抢定位），实际: {active_path}"
    );
    let archived_path = exec_output_path(state, root, "dupe".to_owned(), archived_exec_id)
        .expect("archived 的陈旧根候选命中");
    assert!(
        std::path::Path::new(&archived_path).starts_with(&stale),
        "archived 记录的陈旧执行根次之，实际: {archived_path}"
    );
}

/// `change_dirs()`（异常）：`exec_root` 越界（手改库指向 host 外的存在目录）→
/// 访问器回落 host，候选不含域外路径（域外 exec 盘永不可回读）。
#[test]
fn exec_output_path_执行根越界_候选不含域外路径() {
    let env = Env::new("exec-out-of-bounds");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let host = env
        .data_dir
        .path()
        .join("worktrees")
        .join("repo")
        .join("oob");
    let outside = env.data_dir.path().join("outside").join("oob");
    let outside_dir = resolve(&outside).changes_root.join("oob");
    fs::create_dir_all(&outside_dir).expect("预置域外 change 目录失败");
    fs::create_dir_all(&host).expect("预置 host 目录失败");
    store_of(&app, &root)
        .create_change_record(ChangeStateRecord {
            id: "oob".to_owned(),
            name: "oob".to_owned(),
            title: "oob".to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: CREATED_AT,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: Some(host.to_string_lossy().into_owned()),
            exec_root: Some(outside.to_string_lossy().into_owned()),
            base_commit: None,
        })
        .expect("越界建档 fixture 应成功");
    let outside_exec_id = exec::record_exec_output(
        &outside,
        "oob",
        foundation::layout::ReportSlot::Test,
        b"outside stdout\n".as_slice(),
    )
    .expect("域外落盘应成功");

    assert!(
        exec_output_path(state, root, "oob".to_owned(), outside_exec_id).is_none(),
        "候选不含域外路径（访问器回落 host）"
    );
}

/// list 归组随动：worktree 条目（active + 两树未命中）经 `list_changes` 命令
/// 入 active 组且状态面完整（读命令透传持衡——与 core list 行对拍；条目 id 与
/// 磁盘目录名（name）相异）。
#[tokio::test]
async fn list归组随动_worktree条目入active组状态面完整() {
    let env = Env::new("list-worktree");
    let app = app_with(&env);
    let store = store_of(&app, &env.root());
    seed_worktree_change(&env, &app, "id-wt-list", "wt-list-change");
    seed_active(&store, "regular-change"); // 对照组（同 active 组）

    let list = list_changes(app.state::<WorkspaceStores>(), env.root());

    let names: Vec<&str> = list
        .active
        .iter()
        .map(|entry| entry.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["regular-change", "wt-list-change"],
        "worktree 条目入 active 组（按名排序）"
    );
    let entry = list
        .active
        .iter()
        .find(|entry| entry.name == "wt-list-change")
        .expect("worktree 条目应在场");
    assert_eq!(entry.id, "id-wt-list", "条目携身份锚 id（非目录名）");
    assert_eq!(entry.status, Some(ChangeStatus::Active), "状态面 status 在");
    assert!(!entry.created.is_empty(), "状态面 created 在");
}

/// 归档引导命令面：记录携 worktree + 两树未命中 → `archive_change_with` Err
/// 引导 merge 文案透传（AC-10 命令半边；与 core archive_test 文案同锚）。
/// id 与 name 相异：引导文案恒 name 化（id → 记录 → name 分辨率单点）。
#[tokio::test]
async fn 归档引导命令面_unmerged_err透传merge文案() {
    let env = Env::new("archive-guide");
    let app = app_with(&env);
    seed_worktree_change(&env, &app, "id-9f3a2c", "wt-unmerged");

    let err = archive_change_with(app.handle().clone(), env.root(), "id-9f3a2c".to_owned())
        .expect_err("未 merge 归档应显式拒绝");

    assert!(
        err.contains("merge") && err.contains("change/wt-unmerged"),
        "merge 引导文案透传（name 自记录供给），实际: {err}"
    );
    assert!(
        !err.contains("id-9f3a2c"),
        "引导文案不含 id（磁盘 / git 面恒 name 化），实际: {err}"
    );
    let record = store_of(&app, &env.root())
        .find_change_record("id-9f3a2c")
        .expect("查档应成功")
        .expect("建档在案");
    assert_eq!(record.status, ChangeStatus::Active, "db 零变更");
}

// ---------------------------------------------------------------------------
// 统一查询装配（unify-run-state-persistence D11）：单命令一次返回「库读史 ∪
// 在飞 run 活面」——前端零双命令拼接（AC-7）
// ---------------------------------------------------------------------------

/// 统一视图全形态对拍：无运行 run → detail.runs 全史 + activeRun=null（单命
/// 令一次返回）；运行中 run → activeRun 六值状态 + steps 全词汇 emit 序 + ask
/// 载荷 + phase / attempt；终态收口后 → activeRun 退 null、runs 尾行可达
///（D9 收口后状态面）；startedAt 毫秒 → ISO 串（转换单点在本命令层）。
#[test]
fn 统一查询装配_runs全史与active_run活面与终态退场() {
    let env = Env::new("unified-view");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();

    {
        let store = store_of(&app, &root);
        seed_active(&store, "unified-change");
        // 库读史：run-1 全史（completed + 记因 + 起止）+ run-2 起始行（running）
        use workflow::state::{
            RunEdgeEntry, RunEdgeKind, RunFinishCommand, RunNodeEntry, RunStartCommand, RunStatus,
            RunStepKind, RunStepStatus,
        };
        store
            .start_change_run(&RunStartCommand {
                run_id: "run-1".to_owned(),
                change_id: "unified-change".to_owned(),
                started_at: 1_727_000_000_000,
            })
            .expect("run-1 发起应成功");
        store
            .finish_change_run(&RunFinishCommand {
                run_id: "run-1".to_owned(),
                change_id: "unified-change".to_owned(),
                status: RunStatus::Completed,
                reason: Some("收口记因".to_owned()),
                finished_at: 1_727_000_060_000,
                nodes: vec![
                    RunNodeEntry {
                        phase: "proposal".to_owned(),
                        attempt: 1,
                        step: RunStepKind::PhaseStart,
                        instance_no: 0,
                        status: RunStepStatus::Passed,
                        session_id: None,
                        detail: None,
                        output_ref: None,
                        started_at: 1_727_000_000_000,
                        ended_at: Some(1_727_000_060_000),
                        token_input: None,
                        token_output: None,
                    },
                    RunNodeEntry {
                        phase: "proposal".to_owned(),
                        attempt: 1,
                        step: RunStepKind::Executor,
                        instance_no: 0,
                        status: RunStepStatus::Passed,
                        session_id: Some("ses-1".to_owned()),
                        detail: None,
                        output_ref: None,
                        started_at: 1_727_000_000_000,
                        ended_at: Some(1_727_000_060_000),
                        token_input: None,
                        token_output: None,
                    },
                ],
                edges: vec![RunEdgeEntry {
                    from_node_key: "proposal:1:phase_start:0".to_owned(),
                    to_node_key: "proposal:1:executor:0".to_owned(),
                    edge_kind: RunEdgeKind::Forward,
                }],
            })
            .expect("run-1 收口应成功");
        store
            .start_change_run(&RunStartCommand {
                run_id: "run-2".to_owned(),
                change_id: "unified-change".to_owned(),
                started_at: 1_727_000_100_000,
            })
            .expect("run-2 发起应成功");
    }

    // 无运行 run（注册表空）→ activeRun=null，detail.runs 两条全史
    let idle = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "unified-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    assert!(idle.active_run.is_none(), "零注册表条目 → activeRun null");
    assert_eq!(
        idle.detail.runs.len(),
        2,
        "库读史全史（run-1 + run-2 起始行）"
    );
    assert_eq!(idle.detail.runs[0].run_id, "run-1");
    assert_eq!(
        idle.detail.runs[0].status,
        workflow::state::RunStatus::Completed
    );
    assert_eq!(
        idle.detail.runs[1].status,
        workflow::state::RunStatus::Running
    );

    // 运行中 run：起点第一写（walker 落库缝——store running 行）+ begin_run
    // 注册表登记 + publish 多步（全词汇 emit 序）+ ask 载荷
    let started_at = 1_727_000_200_000_i64;
    {
        let store = store_of(&app, &root);
        use workflow::state::RunStartCommand as SeedStart;
        store
            .start_change_run(&SeedStart {
                run_id: "run-3".to_owned(),
                change_id: "unified-change".to_owned(),
                started_at,
            })
            .expect("run-3 起始行应成功");
    }
    let guard = control
        .begin_run(&root, "unified-change", "run-3".to_owned(), started_at)
        .expect("登记 run 应成功");
    use orchestration::state::{
        AskPayload, ChangeStepKind, ChangeStepState, ChangeStepStatus, RunUpdate,
    };
    for (phase, attempt, kind, status) in [
        (
            "implement",
            1u32,
            ChangeStepKind::Executor,
            ChangeStepStatus::Running,
        ),
        (
            "implement",
            1,
            ChangeStepKind::Executor,
            ChangeStepStatus::Passed,
        ),
        (
            "implement",
            1,
            ChangeStepKind::StaticCheck,
            ChangeStepStatus::Failed,
        ),
        (
            "implement",
            1,
            ChangeStepKind::VerdictGate,
            ChangeStepStatus::Passed,
        ),
    ] {
        guard.emit(RunUpdate::Step {
            step: ChangeStepState {
                phase: phase.to_owned(),
                attempt,
                step: kind,
                instance_no: 0,
                status,
                session_id: None,
                detail: None,
                output_ref: None,
                started_at: 1_727_000_000_000,
                ended_at: None,
                token_input: None,
                token_output: None,
            },
        });
    }
    guard.emit(RunUpdate::Ask {
        ask: AskPayload {
            question: "是否回溯?".to_owned(),
            options: vec!["dev-design".to_owned()],
            tool_call_id: None,
            session_id: None,
        },
    });

    let live = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "unified-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    let active = live.active_run.as_ref().expect("运行中 activeRun 在场");
    assert_eq!(active.run_id, "run-3");
    assert_eq!(
        active.status,
        orchestration::state::ChangeRunStatus::WaitingAsk,
        "六值状态机（waitingAsk 停等面）"
    );
    assert_eq!(active.phase.as_deref(), Some("implement"));
    assert_eq!(active.attempt, Some(1));
    let ask = active.ask.as_ref().expect("ask 载荷透传");
    assert_eq!(ask.question, "是否回溯?");
    // 同稳定身份键 emit 就地合并（executor running → passed 并为一行终态）
    assert_eq!(
        active.nodes.len(),
        3,
        "nodes 按稳定身份键合并（executor / static_check / verdict_gate）"
    );
    assert_eq!(active.nodes[0].step, ChangeStepKind::Executor);
    assert_eq!(
        active.nodes[0].status,
        ChangeStepStatus::Passed,
        "起手 running 被收口 passed 就地合并"
    );
    assert_eq!(active.nodes[1].step, ChangeStepKind::StaticCheck);
    assert_eq!(active.nodes[2].step, ChangeStepKind::VerdictGate);
    assert!(
        active.edges.is_empty(),
        "零边 run 活面 edges 空数组（无空边通知风暴）"
    );
    // startedAt 毫秒 → ISO 串（与 detail.runs 时间口径同式）
    let started_iso = active.started_at.clone();
    assert!(
        started_iso.ends_with('Z') && started_iso.contains('T'),
        "startedAt ISO 串（命令层转换单点）: {started_iso}"
    );
    assert!(
        live.detail
            .runs
            .iter()
            .all(|run| run.started_at.as_deref().map(|s| s.ends_with('Z')) == Some(true)),
        "库读史时间口径同式"
    );

    // 终态收口后：注册表除名 → activeRun 退 null、runs 尾行（run-3 起始行）可达
    guard.finish(orchestration::state::ChangeRunStatus::Completed, None);
    let closed = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "unified-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    assert!(closed.active_run.is_none(), "终态除名 → activeRun 退 null");
    assert_eq!(
        closed.detail.runs.len(),
        3,
        "run-3 起始行已在库（runs 尾行）"
    );
    let tail = closed.detail.runs.last().expect("尾行在场");
    assert_eq!(tail.run_id, "run-3");
    assert_eq!(tail.status, workflow::state::RunStatus::Running);
}

/// 统一查询装配_运行中run多边活面（AC-6 / AC-9 通知桥消费面）：运行中 run 已
/// emit 多节点 + 四 kind 多边 → `activeRun.nodes` 全词汇 emit 序出线、
/// `activeRun.edges` 活面四 kind 逐条在场（端点身份串与节点身份键同式、包闭），
/// 与库读史起始行一次返回（查询结果权威，通知仅为触发信号）；终态收口后活面
/// 随注册表除名退场。
#[test]
fn 统一查询装配_运行中run多边活面() {
    let env = Env::new("unified-edges");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();

    let started_at = 1_727_000_400_000_i64;
    {
        let store = store_of(&app, &root);
        seed_active(&store, "edge-change");
        use workflow::state::RunStartCommand;
        store
            .start_change_run(&RunStartCommand {
                run_id: "run-5".to_owned(),
                change_id: "edge-change".to_owned(),
                started_at,
            })
            .expect("run-5 起始行应成功");
    }

    let guard = control
        .begin_run(&root, "edge-change", "run-5".to_owned(), started_at)
        .expect("登记 run 应成功");
    use orchestration::state::{
        ChangeStepEdge, ChangeStepKind, ChangeStepState, ChangeStepStatus, EdgeKind, RunUpdate,
    };
    // 节点累积：计划序 + 反馈重跑新实例 + 三门 + agent 步（emit 序断言面）
    for (phase, attempt, instance_no, kind, status) in [
        (
            "implement",
            1u32,
            0u32,
            ChangeStepKind::PhaseStart,
            ChangeStepStatus::Passed,
        ),
        (
            "implement",
            1,
            0,
            ChangeStepKind::Executor,
            ChangeStepStatus::Passed,
        ),
        (
            "implement",
            1,
            0,
            ChangeStepKind::StaticCheck,
            ChangeStepStatus::Failed,
        ),
        (
            "implement",
            1,
            1,
            ChangeStepKind::Executor,
            ChangeStepStatus::Passed,
        ),
        (
            "implement",
            1,
            0,
            ChangeStepKind::Evaluator,
            ChangeStepStatus::Failed,
        ),
        (
            "implement",
            1,
            0,
            ChangeStepKind::VerdictGate,
            ChangeStepStatus::Passed,
        ),
        (
            "implement",
            1,
            0,
            ChangeStepKind::Decision,
            ChangeStepStatus::Passed,
        ),
        (
            "implement",
            1,
            0,
            ChangeStepKind::WhitelistGate,
            ChangeStepStatus::Passed,
        ),
        (
            "implement",
            1,
            0,
            ChangeStepKind::RetryGate,
            ChangeStepStatus::Passed,
        ),
        (
            "implement",
            1,
            0,
            ChangeStepKind::PhaseLog,
            ChangeStepStatus::Failed,
        ),
        (
            "implement",
            2,
            0,
            ChangeStepKind::PhaseStart,
            ChangeStepStatus::Passed,
        ),
        (
            "dev-design",
            2,
            0,
            ChangeStepKind::PhaseStart,
            ChangeStepStatus::Passed,
        ),
    ] {
        guard.emit(RunUpdate::Step {
            step: ChangeStepState {
                phase: phase.to_owned(),
                attempt,
                step: kind,
                instance_no,
                status,
                session_id: None,
                detail: None,
                output_ref: None,
                started_at: 1_727_000_100_000,
                ended_at: None,
                token_input: None,
                token_output: None,
            },
        });
    }
    // 边累积：四 kind emit 序（forward / feedback / retry / backtrack）
    let key = |phase: &str, attempt: u32, kind: ChangeStepKind, instance_no: u32| {
        (phase.to_owned(), attempt, kind, instance_no)
    };
    for (from, to, kind) in [
        (
            key("implement", 1, ChangeStepKind::PhaseStart, 0),
            key("implement", 1, ChangeStepKind::Executor, 0),
            EdgeKind::Forward,
        ),
        (
            key("implement", 1, ChangeStepKind::StaticCheck, 0),
            key("implement", 1, ChangeStepKind::Executor, 1),
            EdgeKind::Feedback,
        ),
        (
            key("implement", 1, ChangeStepKind::PhaseLog, 0),
            key("implement", 2, ChangeStepKind::PhaseStart, 0),
            EdgeKind::Retry,
        ),
        (
            key("implement", 1, ChangeStepKind::RetryGate, 0),
            key("dev-design", 2, ChangeStepKind::PhaseStart, 0),
            EdgeKind::Backtrack,
        ),
    ] {
        guard.emit(RunUpdate::Edge {
            edge: ChangeStepEdge { from, to, kind },
        });
    }

    let unified = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "edge-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    let active = unified.active_run.as_ref().expect("运行中 activeRun 在场");
    assert_eq!(active.run_id, "run-5");

    // 节点面：全词汇 emit 序出线（feedback 重跑新实例独立成行，零串扰）
    let words: Vec<&str> = active.nodes.iter().map(|node| node.step.as_str()).collect();
    assert_eq!(
        words,
        vec![
            "phase_start",
            "executor",
            "static_check",
            "executor",
            "evaluator",
            "verdict_gate",
            "decision",
            "whitelist_gate",
            "retry_gate",
            "phase_log",
            "phase_start",
            "phase_start",
        ],
        "全词汇 emit 序出线（活面节点表非空且序稳定）"
    );
    let executors: Vec<u32> = active
        .nodes
        .iter()
        .filter(|node| node.step == ChangeStepKind::Executor)
        .map(|node| node.instance_no)
        .collect();
    assert_eq!(
        executors,
        vec![0, 1],
        "同 (phase, attempt, step) 多实例 instanceNo 递增可辨"
    );

    // 边面：四 kind emit 序逐条在场（活面边表非空——通知桥消费面）
    assert_eq!(active.edges.len(), 4, "活面边表 emit 序全量");
    let kinds: Vec<&str> = active
        .edges
        .iter()
        .map(|edge| edge.edge_kind.as_str())
        .collect();
    assert_eq!(
        kinds,
        vec!["forward", "feedback", "retry", "backtrack"],
        "四 kind 边活面出线（emit 序）"
    );
    assert_eq!(active.edges[1].from_node_key, "implement:1:static_check:0");
    assert_eq!(active.edges[1].to_node_key, "implement:1:executor:1");
    assert_eq!(active.edges[3].from_node_key, "implement:1:retry_gate:0");
    assert_eq!(active.edges[3].to_node_key, "dev-design:2:phase_start:0");
    // 端点身份串恒落本 run 节点身份键集内（活面边表包闭）
    let node_keys: Vec<String> = active
        .nodes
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
    for edge in &active.edges {
        assert!(
            node_keys.contains(&edge.from_node_key) && node_keys.contains(&edge.to_node_key),
            "活面边端点恒指本 run 节点身份键: {edge:?}"
        );
    }
    // 线面 camelCase 逐字（前端直读挂钩 fromNodeKey / toNodeKey / edgeKind）
    let wire = serde_json::to_value(&active.edges).expect("活面边表序列化失败");
    assert_eq!(
        wire[0]["fromNodeKey"],
        json!("implement:1:phase_start:0"),
        "活面边端点线面直出"
    );
    assert_eq!(
        wire[0]["edgeKind"],
        json!("forward"),
        "活面边 kind 线词直出"
    );

    // 库读史面：run-5 起始行同时在案（库面 ∪ 活面一次返回）
    assert!(
        unified
            .detail
            .runs
            .iter()
            .any(|run| run.run_id == "run-5" && run.status == workflow::state::RunStatus::Running),
        "库读史起始行在案（单命令一次返回）"
    );

    // 终态收口：注册表除名 → activeRun 退 null（活面边表随快照退场）
    guard.finish(orchestration::state::ChangeRunStatus::Completed, None);
    let closed = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "edge-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    assert!(closed.active_run.is_none(), "终态除名 → activeRun 退 null");
}

/// 统一查询装配_waitingconfirm停等形态（AC-7 活面六值状态机第二停等档）：步累
/// 积后 emit `ConfirmWait` 一拍 → activeRun.status=waitingConfirm、phase 为停
/// 等相位、attempt 承上一拍步行、ask=null（两停等形态互斥）、steps 累积器随
/// 行；同一 run 的库读史起始行同时在案（库面 ∪ 活面一面出）。
#[test]
fn 统一查询装配_waitingconfirm停等形态() {
    let env = Env::new("unified-confirm");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();

    let started_at = 1_727_000_300_000_i64;
    {
        let store = store_of(&app, &root);
        seed_active(&store, "confirm-change");
        use workflow::state::RunStartCommand;
        store
            .start_change_run(&RunStartCommand {
                run_id: "run-4".to_owned(),
                change_id: "confirm-change".to_owned(),
                started_at,
            })
            .expect("run-4 起始行应成功");
    }

    let guard = control
        .begin_run(&root, "confirm-change", "run-4".to_owned(), started_at)
        .expect("登记 run 应成功");
    use orchestration::state::{ChangeStepKind, ChangeStepState, ChangeStepStatus, RunUpdate};
    guard.emit(RunUpdate::Step {
        step: ChangeStepState {
            phase: "dev-design".to_owned(),
            attempt: 2,
            step: ChangeStepKind::Evaluator,
            instance_no: 0,
            status: ChangeStepStatus::Passed,
            session_id: Some("ses-eval".to_owned()),
            detail: None,
            output_ref: None,
            started_at,
            ended_at: Some(started_at + 5_000),
            token_input: None,
            token_output: None,
        },
    });
    guard.emit(RunUpdate::ConfirmWait {
        phase: "test-design".to_owned(),
        archive: None,
    });

    let unified = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "confirm-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    let active = unified.active_run.as_ref().expect("停等中 activeRun 在场");
    assert_eq!(
        active.status,
        orchestration::state::ChangeRunStatus::WaitingConfirm,
        "六值状态机（waitingConfirm 停等面）"
    );
    assert_eq!(
        active.phase.as_deref(),
        Some("test-design"),
        "停等相位面在场（ConfirmWait 载荷投影）"
    );
    assert_eq!(active.attempt, Some(2), "attempt 承上一拍步行");
    assert!(active.ask.is_none(), "停等形态无 ask 载荷（两停等互斥）");
    assert_eq!(active.nodes.len(), 1, "节点累积器随行（停等不丢节点表）");
    assert!(
        active.started_at.ends_with('Z') && active.started_at.contains('T'),
        "startedAt ISO 串口径同式: {}",
        active.started_at
    );
    // 库读史与活面一面出：同一 run 的起始行在案（running 起始行，nodes / edges
    // 恒空数组）
    let same_run = unified
        .detail
        .runs
        .iter()
        .find(|run| run.run_id == "run-4")
        .expect("同一 run 库读史起始行在案");
    assert_eq!(same_run.status, workflow::state::RunStatus::Running);
    assert!(same_run.nodes.is_empty(), "在飞 run 起始行 nodes 恒空");
    assert!(same_run.edges.is_empty(), "在飞 run 起始行 edges 恒空");
}

/// `ActiveRunView.archive` 出线（正向）：归档前停等快照（`archive: Some`）经
/// `get_change_detail` 活面投影直出（`ChangeRunSnapshot.archive` → `ActiveRunView.
/// archive` 同值），普通停等 / 运行中恒 null（AC-7 / AC-10）。
#[test]
fn 统一查询装配_active_run_archive面两态出线() {
    let env = Env::new("unified-archive");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();

    let started_at = 1_727_000_400_000_i64;
    {
        let store = store_of(&app, &root);
        seed_active(&store, "archive-change");
        use workflow::state::RunStartCommand;
        store
            .start_change_run(&RunStartCommand {
                run_id: "run-5".to_owned(),
                change_id: "archive-change".to_owned(),
                started_at,
            })
            .expect("run-5 起始行应成功");
    }

    let guard = control
        .begin_run(&root, "archive-change", "run-5".to_owned(), started_at)
        .expect("登记 run 应成功");

    // ① 运行中：archive 槽恒 null（非停等点）
    let running = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "archive-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    let active = running.active_run.as_ref().expect("运行中 activeRun 在场");
    assert!(
        active.archive.is_none(),
        "运行中 archive 槽恒 null（非归档前停等点）"
    );

    // ② 归档前停等：前置只读载荷随行出线（完成度 / delta specs / 合入目标）
    let payload = orchestration::state::ArchivePreflight {
        name: "archive-change".to_owned(),
        completed: false,
        incomplete_phases: vec!["implement".to_owned()],
        missing_artifacts: vec!["design.md".to_owned()],
        delta_specs: vec!["desktop-flow".to_owned()],
        worktree: Some("/tmp/wt/archive-change".to_owned()),
        exec_root: None,
        branch: Some("change/archive-change".to_owned()),
        merge_target: Some("main".to_owned()),
    };
    guard.emit(orchestration::state::RunUpdate::ConfirmWait {
        phase: "archive".to_owned(),
        archive: Some(payload.clone()),
    });

    let unified = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "archive-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    let active = unified.active_run.as_ref().expect("停等中 activeRun 在场");
    assert_eq!(
        active.status,
        orchestration::state::ChangeRunStatus::WaitingConfirm
    );
    assert_eq!(active.phase.as_deref(), Some("archive"));
    assert_eq!(
        active.archive.as_ref(),
        Some(&payload),
        "归档前置载荷自快照直出（逐字段同值）"
    );

    // 线面：camelCase 键 + null 留位（IPC 信封形状）
    let value = serde_json::to_value(&unified).expect("出线应成功");
    assert_eq!(value["activeRun"]["archive"]["name"], "archive-change");
    assert_eq!(value["activeRun"]["archive"]["completed"], false);
    assert_eq!(
        value["activeRun"]["archive"]["incompletePhases"],
        serde_json::json!(["implement"])
    );
    assert_eq!(
        value["activeRun"]["archive"]["deltaSpecs"],
        serde_json::json!(["desktop-flow"])
    );
    assert_eq!(value["activeRun"]["archive"]["mergeTarget"], "main");

    // 普通相位停等（archive=None）→ 槽清空；终态除名后 active_run 缺席
    guard.emit(orchestration::state::RunUpdate::ConfirmWait {
        phase: "acceptance".to_owned(),
        archive: None,
    });
    let unified = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "archive-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    let active = unified.active_run.as_ref().expect("停等中 activeRun 在场");
    assert!(
        active.archive.is_none(),
        "非归档停等点 archive 槽 null（不残留上一次载荷）"
    );
    guard.finish(orchestration::state::ChangeRunStatus::Completed, None);
    let closed = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "archive-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    assert!(
        closed.active_run.is_none(),
        "终态除名 → activeRun 退 null（archive 槽随之缺席）"
    );
}

/// 统一视图既有字段回归（回归）：`ActiveRunView` 既有字段（run_id / status /
/// phase / attempt / ask / started_at / nodes / edges）投影不变（AC-10 零改动锚）。
#[test]
fn 统一查询装配_active_run既有字段回归() {
    let env = Env::new("unified-legacy-fields");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();

    let started_at = 1_727_000_500_000_i64;
    {
        let store = store_of(&app, &root);
        seed_active(&store, "legacy-change");
        use workflow::state::RunStartCommand;
        store
            .start_change_run(&RunStartCommand {
                run_id: "run-6".to_owned(),
                change_id: "legacy-change".to_owned(),
                started_at,
            })
            .expect("run-6 起始行应成功");
    }
    let guard = control
        .begin_run(&root, "legacy-change", "run-6".to_owned(), started_at)
        .expect("登记 run 应成功");
    guard.emit(orchestration::state::RunUpdate::Ask {
        ask: orchestration::state::AskPayload {
            question: "越权回溯是否放行?".to_owned(),
            options: vec!["拒绝".to_owned(), "放行".to_owned()],
            tool_call_id: None,
            session_id: None,
        },
    });

    let unified = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        "legacy-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    let active = unified
        .active_run
        .as_ref()
        .expect("ask 停等中 activeRun 在场");
    assert_eq!(active.run_id, "run-6");
    assert_eq!(
        active.status,
        orchestration::state::ChangeRunStatus::WaitingAsk
    );
    assert_eq!(
        active.ask.as_ref().map(|ask| ask.question.as_str()),
        Some("越权回溯是否放行?"),
        "ask 载荷投影不变"
    );
    assert!(
        active.archive.is_none(),
        "ask 停等 archive 槽恒 null（新增字段零污染既有面）"
    );
    assert!(
        active.started_at.ends_with('Z') && active.started_at.contains('T'),
        "startedAt ISO 串口径不变: {}",
        active.started_at
    );
    assert!(active.nodes.is_empty() && active.edges.is_empty());
    assert!(active.phase.is_none() && active.attempt.is_none());
}

/// 应答受理后统一视图活面回运行态（B1 / B2 修后行为）：`answer` 清 status 与
/// ask 槽后，`get_change_detail` 的 activeRun.status 回 `running`、`ask` 退 null
/// ——前端徽章（读 status）与中断卡片（读 ask 槽）两处判据同刻复位。
#[tokio::test]
async fn answer后统一视图活面回运行态() {
    let env = Env::new("unified-answer-resume");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();

    let started_at = 1_727_000_600_000_i64;
    {
        let store = store_of(&app, &root);
        seed_active(&store, "resume-change");
        use workflow::state::RunStartCommand;
        store
            .start_change_run(&RunStartCommand {
                run_id: "run-7".to_owned(),
                change_id: "resume-change".to_owned(),
                started_at,
            })
            .expect("run-7 起始行应成功");
    }
    let guard = Arc::new(
        control
            .begin_run(&root, "resume-change", "run-7".to_owned(), started_at)
            .expect("登记 run 应成功"),
    );
    guard.emit(orchestration::state::RunUpdate::Ask {
        ask: orchestration::state::AskPayload {
            question: "采用哪个方案?".to_owned(),
            options: vec!["A".to_owned(), "B".to_owned()],
            tool_call_id: None,
            session_id: None,
        },
    });
    guard.set_session(Some("core-1".to_owned()));
    let ask_registry = Arc::clone(app.state::<Arc<AskRegistry>>().inner());
    let (tx, rx) = tokio::sync::oneshot::channel::<String>();
    ask_registry.register("core-1", tx);
    let waiter = tokio::spawn(async move { rx.await.ok() });
    // 轮询至应答受理：Ok 即受理证明（上限防挂死）
    let mut accepted = false;
    for _ in 0..1000 {
        match control.answer(&root, "resume-change", "采用方案 B".to_owned()) {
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
    // 停等态清理单点在 ask 执行体返回后（应答命令内零清理）
    control.resolve_ask(&root, "resume-change");

    let unified = get_change_detail(
        state.clone(),
        control.clone(),
        root,
        "resume-change".to_owned(),
    )
    .expect("命令应 Ok")
    .expect("应 Some");
    let active = unified.active_run.as_ref().expect("应答后 run 仍运行中");
    assert_eq!(
        active.status,
        orchestration::state::ChangeRunStatus::Running,
        "状态回运行态（不再常挂 waitingAsk）"
    );
    assert!(active.ask.is_none(), "ask 槽清空（中断卡片消失判据）");
}

/// `archive_change` 裸双写逃生口回归（回归）：薄命令直调写面 `archive` 双写
/// （Seal 步之外的既有逃生口），随后列表归档组可达（AC-10 零改动锚）。
#[test]
fn archive_change裸双写逃生口回归() {
    let env = Env::new("archive-escape-hatch");
    let app = app_with(&env);
    let root = env.root();
    let store = store_of(&app, &root);
    seed_active(&store, "seed-change");
    fs::create_dir_all(env.archive_dir()).expect("创建 archive 树失败");
    fs::create_dir_all(env.change_dir("seed-change")).expect("创建 change 目录失败");

    let outcome = archive_change_with(app.handle().clone(), root.clone(), "seed-change".to_owned())
        .expect("裸双写应成功");
    assert_eq!(outcome.name, "seed-change");
    assert_eq!(outcome.archived_date.len(), 10, "归档日期 YYYY-MM-DD");

    let record = store
        .find_change_record("seed-change")
        .expect("查档应成功")
        .expect("建档在案");
    assert_eq!(record.status, workflow::state::ChangeStatus::Archived);
    assert!(record.archived_at.is_some(), "archived_at 落值");

    // 列表归档组可达（裸名 + 月分组不变）
    let list = list_changes(app.state::<WorkspaceStores>(), root.clone());
    let names: Vec<&str> = list
        .archive_groups
        .iter()
        .flat_map(|group| group.changes.iter().map(|entry| entry.name.as_str()))
        .collect();
    assert!(
        names.contains(&"seed-change"),
        "归档条目入归档组: {names:?}"
    );
}

/// `archive_change` 写面异常（异常）：两树未命中 → `Err(String)` 透传不 panic，
/// 其余详情面不受阻断（AC-10 / D7 逃生口守卫）。
#[test]
fn archive_change写面异常err透传零阻断() {
    let env = Env::new("archive-escape-err");
    let app = app_with(&env);
    let root = env.root();
    let store = store_of(&app, &root);
    seed_active(&store, "pending-change");

    // 无磁盘目录（两树未命中）→ 显式 Err
    let err = archive_change_with(
        app.handle().clone(),
        root.clone(),
        "pending-change".to_owned(),
    )
    .expect_err("两树未命中应显式 Err");
    assert!(
        err.contains("目录未找到"),
        "写面记因透传（不 panic）: {err}"
    );

    // 其余详情面不受阻断：详情仍可查、状态未翻转
    let unified = get_change_detail(
        app.state::<WorkspaceStores>(),
        app.state::<Arc<orchestration::control::ChangeFlowControl>>(),
        root.clone(),
        "pending-change".to_owned(),
    )
    .expect("详情命令应 Ok")
    .expect("详情仍应可查");
    assert_eq!(
        unified.detail.status,
        Some(workflow::state::ChangeStatus::Active),
        "写面失败零 db 翻转"
    );
}

/// 统一视图早退与未知 id 未找到（既有早退口径保留）：blank root → `Ok(None)`；
/// 磁盘目录在场而 db 缺记录的 id → `Ok(None)`（未找到降级——MUST NOT 回退磁盘
/// 目录解析、MUST NOT 虚构活面）；未知 id（record 与定位双缺）→ `Ok(None)`。
#[test]
fn 统一查询装配_早退与未知id未找到() {
    let env = Env::new("unified-edge");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();

    // blank root → Ok(None)（既有早退语义，零改写——MUST NOT Err）
    assert!(
        matches!(
            get_change_detail(
                state.clone(),
                control.clone(),
                "   ".to_owned(),
                "any".to_owned()
            ),
            Ok(None)
        ),
        "blank root → Ok(None)"
    );

    // 未建档 id：磁盘目录在场（存量 CLI change 形态）→ Ok(None)（未找到降级——
    // 注册表即使有条目也按 id 寻址落空，不虚构活面）
    env.change_dir("legacy-docs");
    assert!(
        matches!(
            get_change_detail(
                state.clone(),
                control.clone(),
                root.clone(),
                "legacy-docs".to_owned(),
            ),
            Ok(None)
        ),
        "磁盘目录在场而 db 缺记录 → Ok(None)（零磁盘目录解析回退）"
    );

    // 未知 id（record 与定位双缺）→ Ok(None)（既有语义不变）
    assert!(
        matches!(
            get_change_detail(state, control, root, "不存在".to_owned()),
            Ok(None)
        ),
        "未知 id → Ok(None)"
    );
}

// ---------------------------------------------------------------------------
// exec 输出**路径 / 命令 / 增量**回查——磁盘面按 change **name** 定位（与
// `record_exec_output` 同口径）；miss（未知 / 非法 exec_id / blank root）恒
// None，非错误。worktree / 归档感知：record 以 exec root 落盘，worktree-backed
// change 的记录在 worktree 内、归档 change 的记录在 archive 树（日期前缀），
// 均 name → 记录 → locate_change 三态定位后回查。
//
// 整读面（原 `read_exec_output`）已退役：前端改「`exec_output_path` 取路径 +
// `read_file` 读字节」，故本组只留路径 / 命令 / 增量三面。
// ---------------------------------------------------------------------------

/// 落一条输出记录（真实 infra/exec 落盘——命令面取数直调 State 直测）。
fn record(root: &str, change_name: &str, bytes: &[u8]) -> String {
    exec::record_exec_output(
        Path::new(root),
        change_name,
        foundation::layout::ReportSlot::Test,
        bytes,
    )
    .expect("落盘应成功")
}

#[test]
fn exec_output_path命中_落盘log在案() {
    let env = Env::new("exec-hit");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let exec_id = record(&root, "add-feature", b"suite stdout\nsuite stderr\n");

    let path = exec_output_path(
        state,
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
    )
    .expect("已知 exec_id 应命中路径");
    // 落盘面：单一 .log（.err 退役）；路径指向该文件
    let dir = foundation::layout::change_test_reports(Path::new(&root), "add-feature")
        .join("exec-outputs");
    assert!(dir.join(format!("{exec_id}.log")).is_file());
    assert!(!dir.join(format!("{exec_id}.err")).exists());
    assert_eq!(Path::new(&path), dir.join(format!("{exec_id}.log")));
}

/// db 建档带 worktree 执行锚的 active 记录（worktree-backed change 形态——
/// record 落盘以 exec root 即此锚）。
fn seed_active_with_worktree(store: &Store, name: &str, worktree: &Path) {
    store
        .create_change_record(ChangeStateRecord {
            id: name.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: CREATED_AT,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: Some(worktree.to_string_lossy().into_owned()),
            exec_root: None,
            base_commit: None,
        })
        .expect("建档 fixture 应成功");
}

/// worktree 感知（回归锚：record 以 exec root 落盘——worktree-backed change
/// 的 `.log` 只在 worktree 内，主仓按 name 直读恒 miss 的原缺陷面）：name →
/// 记录供给 worktree → locate_change 定位 worktree 目录 → 回读命中。
#[test]
fn exec_output_path_worktree记录经name定位命中() {
    let env = Env::new("exec-worktree");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    // worktree 锚（存量落位形态：数据根下 `worktrees/…/<name>`——记录携带
    // 路径，与新派生解耦）
    let worktree = env.data_dir.path().join("worktrees").join("add-feature");
    seed_active_with_worktree(&store_of(&app, &root), "add-feature", &worktree);
    // 落盘以 worktree 为锚（record_exec_output 同式——exec root 口径）
    let exec_id = exec::record_exec_output(
        &worktree,
        "add-feature",
        foundation::layout::ReportSlot::Test,
        b"worktree stdout\n",
    )
    .expect("worktree 落盘应成功");
    // 主仓 active 树无该 change 目录（worktree-backed change 主仓零目录）
    assert!(!env.changes_dir().join("add-feature").exists());

    let path = exec_output_path(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
    )
    .expect("worktree 内记录经 name 定位应命中路径");
    assert_eq!(
        String::from_utf8_lossy(&fs::read(&path).expect("worktree 内 `.log` 应可读")),
        "worktree stdout\n",
        "路径指向 worktree 落盘字节"
    );
    // 未知 exec_id 仍 miss（定位命中 ≠ 记录命中）
    assert!(exec_output_path(
        state,
        root,
        "add-feature".to_owned(),
        "exec-unknown".to_owned()
    )
    .is_none());
}

/// 归档树感知：change 目录归档改名（`archive/<date>-<name>`）后，裸 name 定位
/// 仍命中（locate_change 日期前缀后缀匹配覆盖）；记录归档形态（worktree 清位
/// 感知——stale worktree 目录缺席走 archive 态）。
#[test]
fn exec_output_path_归档日期前缀目录命中() {
    let env = Env::new("exec-archive");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let exec_id = record(&root, "add-feature", b"archived stdout\n");
    seed_archived(&store_of(&app, &root), "add-feature");
    // 归档形态：active 目录改名进 archive 树（日期前缀目录名）
    fs::create_dir_all(env.archive_dir()).expect("创建 archive 根失败");
    fs::rename(
        env.changes_dir().join("add-feature"),
        env.archive_dir().join("2026-10-13-add-feature"),
    )
    .expect("归档改名失败");

    let path = exec_output_path(state, root, "add-feature".to_owned(), exec_id)
        .expect("归档树日期前缀目录应命中路径");
    assert_eq!(
        String::from_utf8_lossy(&fs::read(&path).expect("归档树内 `.log` 应可读")),
        "archived stdout\n",
        "内容随 change 目录迁移仍可回读"
    );
}

/// 同名共存（D11：归档同名合法）候选探测序：非 archived 记录的 worktree 先探
///（stale 不抢定位），miss 后逐候选下探——两同名 change 各自的 exec_id 均可
/// 回读（exec_id 全局唯一，探测永不取回他 change 的记录）。
#[test]
fn exec_output_path_同名共存候选探测两change各自可回读() {
    let env = Env::new("exec-dup-name");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let store = store_of(&app, &root);
    // archived 同名记录 + 仍在盘的 stale worktree（旧归档记录形态：worktree 列仍携路径）
    let stale = env.data_dir.path().join("worktrees").join("stale");
    let archived = ChangeStateRecord {
        id: "archived-id".to_owned(),
        name: "add-feature".to_owned(),
        title: "add-feature".to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at: CREATED_AT,
        status: ChangeStatus::Archived,
        archived_at: Some(ARCHIVED_AT),
        active_phase: None,
        worktree: Some(stale.to_string_lossy().into_owned()),
        exec_root: None,
        base_commit: None,
    };
    store
        .create_change_record(archived)
        .expect("archived 建档 fixture 应成功");
    // active 同名记录（id 相异、worktree 在场）
    let live = env.data_dir.path().join("worktrees").join("live");
    seed_active_with_worktree(&store, "add-feature", &live);
    let stale_exec = exec::record_exec_output(
        &stale,
        "add-feature",
        foundation::layout::ReportSlot::Test,
        b"stale\n",
    )
    .expect("stale 落盘应成功");
    let live_exec = exec::record_exec_output(
        &live,
        "add-feature",
        foundation::layout::ReportSlot::Test,
        b"live\n",
    )
    .expect("live 落盘应成功");

    // active 记录 worktree 先探命中
    let path = exec_output_path(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        live_exec,
    )
    .expect("active 记录 worktree 定位应命中路径");
    assert_eq!(
        String::from_utf8_lossy(&fs::read(&path).expect("live 锚 `.log` 应可读")),
        "live\n",
        "非 archived 记录 worktree 先探（stale 不抢定位）"
    );
    // live 锚 miss 后下探 stale 锚 → archived change 的记录同样可回查
    let path = exec_output_path(state, root, "add-feature".to_owned(), stale_exec)
        .expect("探测序下探 stale worktree 应命中路径");
    assert_eq!(
        String::from_utf8_lossy(&fs::read(&path).expect("stale 锚 `.log` 应可读")),
        "stale\n",
        "archived 记录的 stale worktree 次探可回读"
    );
}

// ---------------------------------------------------------------------------
// workflow_type 四参透传（desktop-test-only-flow AC-7）：create_change /
// create_change_with 的 workflow_type 入参落库 + 详情列序出线 + 非法值拒绝
// ---------------------------------------------------------------------------

/// create_change_with 透传 test-only 类型（正向 / 新增）：落库
/// `record.workflow_type == "test-only"`，返回 DTO 仍恰六键
///（created / execRoot / id / name / warnings / worktree）。
#[tokio::test]
async fn create_workflow_type透传test_only且dto六键不变() {
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("create-wf-test-only");
    env.as_git_repo();
    let app = app_with(&env);
    let root = env.root();

    let outcome = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "only-tests".to_owned(),
        "给既有模块补测试用例".to_owned(),
        "only-tests".to_owned(),
        "test-only".to_owned(),
    )
    .await
    .expect("合法 test-only 应 Ok");

    let record = store_of(&app, &root)
        .find_change_record(&outcome.id)
        .expect("查档应成功")
        .expect("建档在案");
    assert_eq!(
        record.workflow_type, "test-only",
        "workflow_type 透传写面并落库"
    );
    assert_eq!(record.name, "only-tests", "name 为可展示属性");

    // DTO 恰六键（类型入参不扩出线面）
    let value = serde_json::to_value(&outcome).expect("序列化失败");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("序列化为对象")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec!["created", "execRoot", "id", "name", "warnings", "worktree"],
        "CreateOutcome 恰六键"
    );
}

/// create_change 四参 IPC 的 title=name 口径（正向 / 新增）：IPC 命令以
/// `title = name` 调用泛型缝——以 `create_change_with` 同口径显式传
/// `title = name` 复现该链路，落库 title 与 name 逐字相等且 workflow_type
/// 不丢参（`create_change` 本体为 Wry 句柄命令，MockRuntime 不可直调，签面由
/// `create_change四参签面_workflow_type扩ipc入参` 编译期锚定）。
#[tokio::test]
async fn create_change四参title口径透传workflow_type() {
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("create-wf-ipc");
    env.as_git_repo();
    let app = app_with(&env);
    let root = env.root();

    let outcome = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "ipc-only-tests".to_owned(),
        "四参链路 goal".to_owned(),
        "ipc-only-tests".to_owned(),
        "test-only".to_owned(),
    )
    .await
    .expect("四参链路应 Ok");

    let record = store_of(&app, &root)
        .find_change_record(&outcome.id)
        .expect("查档应成功")
        .expect("建档在案");
    assert_eq!(record.workflow_type, "test-only", "workflow_type 不丢参");
    assert_eq!(
        record.title, record.name,
        "create_change 内部 title = name（手动新建默认）"
    );
    assert_eq!(record.title, "ipc-only-tests");
}

/// 大小写 / 空白 canonical（边界 / 新增）：`"Test-Only "` → 落库 `"test-only"`。
#[tokio::test]
async fn create_workflow_type大小写空白canonical落库() {
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("create-wf-canonical");
    env.as_git_repo();
    let app = app_with(&env);
    let root = env.root();

    let outcome = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "canonical-wf".to_owned(),
        "canonical goal".to_owned(),
        "canonical-wf".to_owned(),
        "Test-Only ".to_owned(),
    )
    .await
    .expect("规范化后命中应 Ok");

    let record = store_of(&app, &root)
        .find_change_record(&outcome.id)
        .expect("查档应成功")
        .expect("建档在案");
    assert_eq!(record.workflow_type, "test-only", "落 canonical 小写值");
}

/// 非法 workflow_type 拒绝（异常 / 新增）：显式 `Err`（文案通吃两值）、零建档
/// 零建域（无目录、无 worktree 落位）。
#[tokio::test]
async fn create非法workflow_type拒绝_零建档零建域() {
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("create-wf-invalid");
    env.as_git_repo();
    let app = app_with(&env);
    let root = env.root();

    for (idx, workflow_type) in ["bug-fix", "", " ", "\t", "refactor"].iter().enumerate() {
        let name = format!("bad-wf-{idx}");
        let err = create_change_with(
            app.handle().clone(),
            progress_channel(),
            root.clone(),
            name.clone(),
            "非法类型 goal".to_owned(),
            name.clone(),
            (*workflow_type).to_owned(),
        )
        .await
        .expect_err("非法 workflow_type 应 Err");

        assert!(
            err.contains("workflow_type")
                && err.contains("requirement")
                && err.contains("test-only"),
            "写面校验 Err 透传（列出合法值集），实际: {err}"
        );
        assert!(
            !env.changes_dir().join(&name).exists(),
            "零目录创建（校验全 IO 前置）"
        );
        assert!(
            !worktree_anchor(&env).join(&name).exists(),
            "零 worktree 落位"
        );
    }
    // 边界：超长（>1000 字符）与特殊字符（NUL / 内嵌换行 / emoji）类型值同拒
    //（写面字符集与长度零兜底，不截断、不折叠，校验全 IO 前置）
    let long_unknown = "x".repeat(1200);
    let edge_cases = [
        long_unknown,
        "requirement\u{0}".to_owned(),
        "require\nment".to_owned(),
        "test-only🚀".to_owned(),
    ];
    for (idx, workflow_type) in edge_cases.iter().enumerate() {
        let name = format!("bad-wf-edge-{idx}");
        let err = create_change_with(
            app.handle().clone(),
            progress_channel(),
            root.clone(),
            name.clone(),
            "非法类型 goal".to_owned(),
            name.clone(),
            workflow_type.clone(),
        )
        .await
        .expect_err("超长 / 特殊字符 workflow_type 应 Err");

        assert!(
            err.contains("workflow_type"),
            "Err 记因携字段名，实际: {err}"
        );
        assert!(
            !env.changes_dir().join(&name).exists(),
            "零目录创建（校验全 IO 前置）"
        );
    }
    assert!(
        store_of(&app, &root)
            .list_change_records()
            .expect("查清单应成功")
            .is_empty(),
        "拒绝面 db 零建档"
    );
}

/// 跨模块组合（详情出线 / 正向）：`get_change_detail` 对 test-only 记录 →
/// `pipeline` 6 列（code-analyze 第 2 列、archive 第 6 列）；对 requirement
/// 记录 → 9 列（末列 archive、无 code-analyze）。
#[tokio::test]
async fn get_change_detail列序随workflow_type出线() {
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("detail-wf-columns");
    env.as_git_repo();
    let app = app_with(&env);
    let root = env.root();
    let state = app.state::<WorkspaceStores>();
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();

    let test_only = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "only-tests".to_owned(),
        "补测试 goal".to_owned(),
        "only-tests".to_owned(),
        "test-only".to_owned(),
    )
    .await
    .expect("test-only 建档应 Ok");
    let requirement = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "full-flow".to_owned(),
        "常规需求 goal".to_owned(),
        "full-flow".to_owned(),
        "requirement".to_owned(),
    )
    .await
    .expect("requirement 建档应 Ok");

    let only = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        test_only.id.clone(),
    )
    .expect("详情命令应 Ok")
    .expect("test-only 详情应可达");
    let phases: Vec<&str> = only
        .detail
        .pipeline
        .iter()
        .map(|station| station.phase.as_str())
        .collect();
    assert_eq!(
        phases,
        vec![
            "initialize",
            "proposal",
            "code-analyze",
            "test-design",
            "test-gen",
            "test-execution",
            "archive"
        ],
        "test-only 七列出线（initialize 表头第 1 列 / code-analyze 第 3 列 / archive 第 7 列）"
    );

    let full = get_change_detail(
        state.clone(),
        control.clone(),
        root.clone(),
        requirement.id.clone(),
    )
    .expect("详情命令应 Ok")
    .expect("requirement 详情应可达");
    let phases: Vec<&str> = full
        .detail
        .pipeline
        .iter()
        .map(|station| station.phase.as_str())
        .collect();
    assert_eq!(
        phases.len(),
        10,
        "requirement 十列出线（initialize 表头扩位）"
    );
    assert_eq!(phases[0], "initialize", "initialize 为表头第 1 列");
    assert_eq!(phases[9], "archive", "archive 为末列");
    assert!(
        !phases.contains(&"code-analyze"),
        "requirement 列序零 code-analyze 占位"
    );
}

/// 跨模块组合（详情出线 / 异常）：`workflow_type="bug-fix"` 记录 →
/// `get_change_detail` 返回 `Ok(None)`（读面不 fallback requirement；Ok 分支
/// 非 Err——真「详情不可达」与读失败分流不混同）。
#[test]
fn get_change_detail未知workflow_type恒none() {
    let env = Env::new("detail-wf-unknown");
    let app = app_with(&env);
    let root = env.root();
    let state = app.state::<WorkspaceStores>();
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();

    // 种子：db 直插未知类型记录（写面已拒——存量 / 异常形态单点可达）
    store_of(&app, &root)
        .create_change_record(ChangeStateRecord {
            id: "legacy-unknown".to_owned(),
            name: "legacy-unknown".to_owned(),
            title: "legacy-unknown".to_owned(),
            workflow_type: "bug-fix".to_owned(),
            created_at: CREATED_AT,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: None,
            exec_root: None,
            base_commit: None,
        })
        .expect("建档 fixture 应成功");

    assert!(
        matches!(
            get_change_detail(
                state.clone(),
                control.clone(),
                root.clone(),
                "legacy-unknown".to_owned()
            ),
            Ok(None)
        ),
        "未知 workflow_type → 详情 Ok(None)（不 fallback requirement）"
    );
    // 对照：未知 id 同语义（既有持衡面）
    assert!(
        matches!(
            get_change_detail(state, control, root, "ghost-id".to_owned()),
            Ok(None)
        ),
        "未建档 id → Ok(None)"
    );
}

// ---------------------------------------------------------------------------
// create → write::create 组合透传回归（worktree-cleanup-and-active-cap / AC-1）：
// 链路方向命令面 → 写面前置⑧ active 上限——Err 串经既有 `Result<T, String>`
// 面逐字透传（零包装零改写，三件事纪律不变）
// ---------------------------------------------------------------------------

/// 组合正向：真实 tempdir Store 预置 4 条 active + 真实 git 仓夹具 → 第 5 个经
/// `create_change_with` 创建成功（上限道放行面——命令面参数校验 / 调写面 /
/// 错误映射纪律不变）。
#[tokio::test]
async fn create_change组合_4条active第5个创建成功() {
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("create-cap-under");
    env.as_git_repo();
    let app = app_with(&env);
    let root = env.root();
    {
        let store = store_of(&app, &root);
        for index in 0..4 {
            seed_active(&store, &format!("cap-filled-{index}"));
        }
    }

    let outcome = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "cap-fifth".to_owned(),
        "第 5 个 change goal".to_owned(),
        "cap-fifth".to_owned(),
        "requirement".to_owned(),
    )
    .await
    .expect("4 条 active 时第 5 个应创建成功");

    let store = store_of(&app, &root);
    let record = store
        .find_change_record(&outcome.id)
        .expect("查档应成功")
        .expect("建档在案");
    assert_eq!(record.status, ChangeStatus::Active, "新建档 active 在案");
    assert_eq!(record.name, "cap-fifth", "建档裸名");
    let actives = store
        .list_change_records()
        .expect("清单应成功")
        .iter()
        .filter(|record| record.status == ChangeStatus::Active)
        .count();
    assert_eq!(actives, 5, "active 恰 5 条（4 种子 + 1 新建档）");
    assert!(
        worktree_anchor(&env).exists(),
        "worktree 落位根建域（真实 git worktree add 在案）"
    );
    assert!(
        !env.changes_dir().join("cap-fifth").exists(),
        "主仓 active 树零目录（编辑落点囚于 worktree——建域不变量）"
    );
}

/// 组合异常：db 预置 5 条 active → 第 6 个请求 → 上限 `Err` 串逐字透传（文案
/// 含计数 5 与「归档或手动清理」引导）；零建档零 worktree 落位（拒绝面零
/// 副作用经命令面原样呈现）。
#[tokio::test]
async fn create_change组合_第6个请求上限err逐字透传() {
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("create-cap-reject");
    env.as_git_repo();
    let app = app_with(&env);
    let root = env.root();
    {
        let store = store_of(&app, &root);
        for index in 0..5 {
            seed_active(&store, &format!("cap-filled-{index}"));
        }
    }

    let err = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "cap-sixth".to_owned(),
        "第 6 个 change goal".to_owned(),
        "cap-sixth".to_owned(),
        "requirement".to_owned(),
    )
    .await
    .expect_err("5 条 active 已达上限应 Err");

    assert!(
        err.contains("active change 数已达上限")
            && err.contains("当前 5")
            && err.contains("上限 5")
            && err.contains("归档或手动清理"),
        "写面上限 Err 串逐字透传（零包装零改写），实际: {err}"
    );
    let store = store_of(&app, &root);
    assert_eq!(
        store
            .list_change_records()
            .expect("清单应成功")
            .iter()
            .filter(|record| record.name == "cap-sixth")
            .count(),
        0,
        "零建档（拒绝面零副作用）"
    );
    assert!(
        !worktree_anchor(&env).join("cap-sixth").exists(),
        "零 worktree 落位"
    );
}

// ---------------------------------------------------------------------------
// 三条 exec 记录读命令（change-detail-live-stdout，AC-1 / AC-3 / AC-4）
//
// 被测面：`exec_output_path` / `read_exec_command` / `read_exec_output_delta`
// 三条命令的同构面——blank root / 开库失败 / 未建档 / 未定位 / 非法 id / 未知
// id 六条 `None` 语义逐条一致；增量读的 `fromOffset` 原样下传且 `nextOffset`
// 由后端产出（前端零字节计数）；worktree / 归档三态定位感知沿既有 `change_dirs`
// 单点。（原第四条 `read_exec_output` 已退役，整读改走 `read_file`。）
//
// Mock 策略（见 test-design 本节 Mock策略表）：零替身——真实 `Env`（tempdir 双
// 根）+ 真实 `WorkspaceStores` + 真实 store 种子 + 真实 `exec::LiveExec` 落盘；
// 命令以 `app.state::<…>()` 直调（沿既有直调先例）。
// ---------------------------------------------------------------------------

use super::ExecOutputChunk;

/// 落一条带命令 sidecar 的记录（真实 `LiveExec` 两写面）。
fn record_with_command(root: &str, change_name: &str, bytes: &[u8], command: &str) -> String {
    let live = exec::LiveExec::begin(
        Path::new(root),
        change_name,
        foundation::layout::ReportSlot::Test,
    )
    .expect("建 live 记录");
    live.write_command(command).expect("写 sidecar");
    live.commit(bytes).expect("收口记录");
    live.exec_id().to_owned()
}

/// 正向：`exec_output_path` 命中 → `.log` 绝对路径（与 `exec::LiveExec::log_path`
/// 同值、`is_file()`）；`read_exec_command` 命中 → sidecar 逐字命令串。
#[test]
fn exec_output_path与read_exec_command命中() {
    let env = Env::new("exec-path-hit");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");
    let exec_id = record_with_command(
        &root,
        "add-feature",
        b"suite output\n",
        "pnpm run check 2>&1",
    );

    let path = exec_output_path(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
    )
    .expect("已知 exec_id 应命中路径");
    let expected = foundation::layout::change_test_reports(Path::new(&root), "add-feature")
        .join("exec-outputs")
        .join(format!("{exec_id}.log"));
    assert_eq!(path, expected.to_string_lossy(), "与布局派生同值");
    assert!(Path::new(&path).is_file(), "命中即文件在场");

    let command = read_exec_command(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
    )
    .expect("sidecar 应命中");
    assert_eq!(command, "pnpm run check 2>&1", "逐字命令串（零尾随换行）");
}

/// 正向：`read_exec_output_delta` 的 `fromOffset = 0` → 全量文本且 `nextOffset`
/// == 文本字节长度；连读两次（第二次传首次的 `nextOffset`）→ 第二次空串且游标
/// 不变（前端零字节计数）。
#[test]
fn read_exec_output_delta增量与游标() {
    let env = Env::new("exec-delta");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");
    let text = "line-1\n行二 🚀\n";
    let exec_id = record(&root, "add-feature", text.as_bytes());

    let first = read_exec_output_delta(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
        0,
    )
    .expect("应命中");
    assert_eq!(first.text, text, "全量与整读逐字相等");
    assert_eq!(first.next_offset, text.len() as u64, "游标 == 字节长度");

    let second = read_exec_output_delta(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
        first.next_offset,
    )
    .expect("应命中");
    assert_eq!(second.text, "", "无新增 → 空串");
    assert_eq!(second.next_offset, first.next_offset, "游标不变");
}

/// 异常（参数化 4 形态）：`fromOffset` 取长度 / 长度+1 / `u64::MAX-1` /
/// `u64::MAX` → 夹 0 重读且零 panic（后端夹 0 单点，前端零特判）。
#[test]
fn read_exec_output_delta_游标越界夹零() {
    let env = Env::new("exec-delta-clamp");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");
    let exec_id = record(&root, "add-feature", b"ab");
    let len = 2u64;

    for from_offset in [len, len + 1, u64::MAX - 1, u64::MAX] {
        let chunk = read_exec_output_delta(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            exec_id.clone(),
            from_offset,
        )
        .unwrap_or_else(|| panic!("fromOffset={from_offset} 应命中"));
        if from_offset > len {
            assert_eq!(chunk.text, "ab", "from={from_offset} 夹 0 重读全文");
        } else {
            assert_eq!(chunk.text, "", "from=len 无新增");
        }
        assert_eq!(chunk.next_offset, len, "游标 == 长度");
    }
}

/// 异常（参数化 3 命令 × 7 非法 id）：三条命令对非法 `exec_id` 一律 `None`
///（路径逃逸零命中）。
#[test]
fn 三命令_非法exec_id全部none() {
    let env = Env::new("exec-hostile");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");
    let exec_id = record_with_command(&root, "add-feature", b"payload\n", "cmd");
    // 真实记录在场，证明 None 出自 id 校验而非文件缺失
    assert!(exec_output_path(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
    )
    .is_some());

    for hostile in ["", "..", "../secret", "a/b", r"a\b", "C:evil", "exec-1.log"] {
        assert!(
            exec_output_path(
                state.clone(),
                root.clone(),
                "add-feature".to_owned(),
                hostile.to_owned()
            )
            .is_none(),
            "exec_output_path 拒绝 {hostile:?}"
        );
        assert!(
            read_exec_command(
                state.clone(),
                root.clone(),
                "add-feature".to_owned(),
                hostile.to_owned()
            )
            .is_none(),
            "read_exec_command 拒绝 {hostile:?}"
        );
        assert!(
            read_exec_output_delta(
                state.clone(),
                root.clone(),
                "add-feature".to_owned(),
                hostile.to_owned(),
                0
            )
            .is_none(),
            "read_exec_output_delta 拒绝 {hostile:?}"
        );
    }
}

/// 异常（参数化 3 命令 × 2 blank 形态）：blank root（空串 / 全空白）→ 三命令
/// 一律 `None`（早退，零 store / 零 fs 触点）。
#[test]
fn 三命令_blank_root早退none() {
    let env = Env::new("exec-blank-root");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    for blank in ["", "   ", "\t\n"] {
        assert!(exec_output_path(
            state.clone(),
            blank.to_owned(),
            "add-feature".to_owned(),
            "exec-1-0".to_owned(),
        )
        .is_none());
        assert!(read_exec_command(
            state.clone(),
            blank.to_owned(),
            "add-feature".to_owned(),
            "exec-1-0".to_owned(),
        )
        .is_none());
        assert!(read_exec_output_delta(
            state.clone(),
            blank.to_owned(),
            "add-feature".to_owned(),
            "exec-1-0".to_owned(),
            0,
        )
        .is_none());
    }
    let _ = env.root();
}

/// 异常（参数化 3 命令）：未知 change 名（未建档 / 未定位）→ 三命令一律 `None`
///（miss 非错误）；已知 change 名 + 未知 exec_id → 同样 `None`。
#[test]
fn 三命令_未定位与未知id均none() {
    let env = Env::new("exec-unlocated");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");
    let exec_id = record(&root, "add-feature", b"payload\n");

    // 未建档的 change 名（`change_dirs` 零候选）
    assert!(
        exec_output_path(
            state.clone(),
            root.clone(),
            "ghost-change".to_owned(),
            exec_id.clone()
        )
        .is_none(),
        "未建档 change 名 → None（路径）"
    );
    assert!(
        read_exec_command(
            state.clone(),
            root.clone(),
            "ghost-change".to_owned(),
            exec_id.clone()
        )
        .is_none(),
        "未建档 change 名 → None（命令）"
    );
    assert!(
        read_exec_output_delta(
            state.clone(),
            root.clone(),
            "ghost-change".to_owned(),
            exec_id.clone(),
            0
        )
        .is_none(),
        "未建档 change 名 → None（增量）"
    );

    // 已知 change 名 + 未知 exec_id
    assert!(
        exec_output_path(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            "exec-404-0".to_owned()
        )
        .is_none(),
        "未知 exec_id → None（路径）"
    );
    assert!(
        read_exec_command(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            "exec-404-0".to_owned()
        )
        .is_none(),
        "未知 exec_id → None（命令）"
    );
    assert!(
        read_exec_output_delta(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            "exec-404-0".to_owned(),
            0
        )
        .is_none(),
        "未知 exec_id → None（增量）"
    );
}

/// 异常（参数化 2 命令 × 2 change 名形态）：change 名为空串 / 超长（>200
/// chars）→ 两命令一致 `None`（布局派生的边界不外溢为 panic；空名与超长名都走
/// `locate_change` 的同一 `None` 出口）。
#[test]
fn 两命令_空串与超长change名一致none() {
    let env = Env::new("exec-change-name-bounds");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");
    // 真实记录在场：None 出自 change 名定位失败，而非文件缺失
    let exec_id = record_with_command(&root, "add-feature", b"payload\n", "cmd");
    assert!(
        exec_output_path(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            exec_id.clone()
        )
        .is_some(),
        "基线：已知 change 名命中"
    );

    let long_name = "长".repeat(201);
    for change_name in [String::new(), long_name] {
        let label = if change_name.is_empty() {
            "空串".to_owned()
        } else {
            format!("超长（{} chars）", change_name.chars().count())
        };
        assert!(
            exec_output_path(
                state.clone(),
                root.clone(),
                change_name.clone(),
                exec_id.clone()
            )
            .is_none(),
            "{label} change 名 → exec_output_path None"
        );
        assert!(
            read_exec_command(
                state.clone(),
                root.clone(),
                change_name.clone(),
                exec_id.clone()
            )
            .is_none(),
            "{label} change 名 → read_exec_command None"
        );
        assert!(
            read_exec_output_delta(
                state.clone(),
                root.clone(),
                change_name.clone(),
                exec_id.clone(),
                0
            )
            .is_none(),
            "{label} change 名 → read_exec_output_delta None"
        );
    }
}

/// 异常：老记录（只有 `.log`、无 `.cmd`）→ `read_exec_command` 为 `None`，而
/// `exec_output_path` / 读记录 / 增量读三条仍可达（互不牵连）。
#[test]
fn 老记录无sidecar_三面仍可达() {
    let env = Env::new("exec-old-record");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");
    let exec_id = record(&root, "add-feature", b"old-only-log\n");

    assert!(
        read_exec_command(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            exec_id.clone()
        )
        .is_none(),
        "老记录无 sidecar → None（非错误）"
    );
    assert!(
        exec_output_path(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            exec_id.clone()
        )
        .is_some(),
        ".log 仍可达"
    );
    assert_eq!(
        read_exec_output_delta(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            exec_id.clone(),
            0
        )
        .map(|chunk| chunk.text)
        .as_deref(),
        Some("old-only-log\n")
    );
    let chunk = read_exec_output_delta(state, root, "add-feature".to_owned(), exec_id, 0)
        .expect("增量读仍可达");
    assert_eq!(chunk.text, "old-only-log\n");
}

/// 边界：空记录（0 字节 `.log`）→ `read_exec_output_delta` 返回
/// `Some { text: "", nextOffset: 0 }`（与 miss 可分辨「运行中，等待输出…」vs
/// 「（无输出记录）」）；空 `.cmd` → `read_exec_command` 返回 `Some("")`（在位但
/// 空串，与「无 sidecar」的 `None` 可分辨）。
#[test]
fn 空记录与空sidecar_可分辨() {
    let env = Env::new("exec-empty");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");
    let exec_id = record_with_command(&root, "add-feature", b"", "");

    let chunk = read_exec_output_delta(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
        0,
    )
    .expect("空记录命中（≠ miss）");
    assert_eq!(chunk.text, "");
    assert_eq!(chunk.next_offset, 0);
    assert_eq!(
        read_exec_command(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            exec_id.clone()
        ),
        Some(String::new()),
        "空 sidecar 在位（Some(\"\")），与无 sidecar 的 None 可分辨"
    );
}

/// 边界：worktree / 归档两态定位感知（与 `exec_output_path` 同 `change_dirs`
/// 单点）——worktree 内落盘的三命令记录经主仓 name 定位可达；归档改名后仍可达。
#[test]
fn worktree与归档两态_三命令均可达() {
    // worktree 态
    let env = Env::new("exec-worktree-read");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    let worktree = env.data_dir.path().join("worktrees").join("add-feature");
    seed_active_with_worktree(&store_of(&app, &root), "add-feature", &worktree);
    let exec_id = record_with_command(
        &worktree.to_string_lossy(),
        "add-feature",
        b"worktree output\n",
        "wt-cmd",
    );
    assert!(
        !env.changes_dir().join("add-feature").exists(),
        "worktree-backed change 主仓零目录"
    );
    assert!(
        exec_output_path(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            exec_id.clone()
        )
        .is_some(),
        "worktree 内记录经 name 定位可达（路径）"
    );
    assert_eq!(
        read_exec_command(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            exec_id.clone()
        )
        .as_deref(),
        Some("wt-cmd")
    );
    assert_eq!(
        read_exec_output_delta(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            exec_id,
            0
        )
        .map(|chunk| chunk.text)
        .as_deref(),
        Some("worktree output\n")
    );

    // 归档态
    let archive_env = Env::new("exec-archive-read");
    let archive_app = app_with(&archive_env);
    let archive_state = archive_app.state::<WorkspaceStores>();
    let archive_root = archive_env.root();
    let archived_exec = record_with_command(
        &archive_root,
        "add-feature",
        b"archived output\n",
        "archived-cmd",
    );
    seed_archived(&store_of(&archive_app, &archive_root), "add-feature");
    fs::create_dir_all(archive_env.archive_dir()).expect("建 archive 根");
    fs::rename(
        archive_env.changes_dir().join("add-feature"),
        archive_env.archive_dir().join("2026-10-13-add-feature"),
    )
    .expect("归档改名");
    assert!(
        exec_output_path(
            archive_state.clone(),
            archive_root.clone(),
            "add-feature".to_owned(),
            archived_exec.clone()
        )
        .is_some(),
        "归档树日期前缀目录仍可达（路径）"
    );
    assert_eq!(
        read_exec_command(
            archive_state.clone(),
            archive_root.clone(),
            "add-feature".to_owned(),
            archived_exec.clone()
        )
        .as_deref(),
        Some("archived-cmd")
    );
    assert_eq!(
        read_exec_output_delta(
            archive_state,
            archive_root,
            "add-feature".to_owned(),
            archived_exec,
            0
        )
        .map(|chunk| chunk.text)
        .as_deref(),
        Some("archived output\n")
    );
}

/// 正向（三命令同锚，D8 单点抽取的等价性判据）：同一 change 同时存在 test 与
/// baseline 两槽记录时，`exec_output_path` / `read_exec_command` /
/// `read_exec_output_delta` 三条命令对**同一** `exec_id` 命中同一 change 目录
/// ——`exec_output_path` 的 `.log` 父目录与其余两命令的实读值（与盘上字节逐字
/// 比对）互证同锚。
#[test]
fn 三命令同锚_同一change的父目录前缀逐字相等() {
    let env = Env::new("exec-same-anchor");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");
    let change_dir = env.change_dir("add-feature");

    // 四命令共享的定位单点产物（无 worktree 记录 ⇒ 候选序唯一命中主仓 change 目录）
    let located = core_queries::locate_change(&env.layout(), None, "add-feature")
        .expect("change 目录应可定位")
        .dir;
    assert_eq!(located, change_dir, "定位单点命中 active change 目录");

    // 两槽各落一条记录（同 change 双槽并存）
    let test_live = exec::LiveExec::begin(
        Path::new(&root),
        "add-feature",
        foundation::layout::ReportSlot::Test,
    )
    .expect("建 test 记录");
    test_live
        .write_command("test-cmd 2>&1")
        .expect("写 test sidecar");
    test_live.commit(b"test output").expect("收口 test 记录");
    let baseline_live = exec::LiveExec::begin(
        Path::new(&root),
        "add-feature",
        foundation::layout::ReportSlot::Baseline,
    )
    .expect("建 baseline 记录");
    baseline_live
        .write_command("baseline-cmd 2>&1")
        .expect("写 baseline sidecar");
    baseline_live
        .commit(b"baseline output")
        .expect("收口 baseline 记录");

    /// 四命令对同一 `exec_id` 命中的父目录：`exec_output_path` 给路径，其余三条
    /// 命令的实读值必须等于**该父目录下**同名文件的字节（三面同锚的交叉验证）。
    fn anchor_of(
        state: &tauri::State<'_, WorkspaceStores>,
        root: &str,
        exec_id: &str,
        expected_anchor: &Path,
    ) -> PathBuf {
        let change_name = "add-feature".to_owned();
        let path = exec_output_path(
            state.clone(),
            root.to_owned(),
            change_name.clone(),
            exec_id.to_owned(),
        )
        .expect("路径命令应命中");
        let log_path = Path::new(&path).to_path_buf();
        let anchor = log_path
            .parent()
            .expect("`.log` 路径应有父目录")
            .to_path_buf();
        assert_eq!(&anchor, expected_anchor, "路径命令与布局派生同锚");
        assert_eq!(
            log_path.file_name().and_then(|name| name.to_str()),
            Some(format!("{exec_id}.log").as_str()),
            "路径末段为 <exec_id>.log"
        );

        // 命令面：实读值 == 同锚目录下 sidecar 字节
        let expected_command = fs::read_to_string(anchor.join(format!("{exec_id}.cmd")))
            .expect("同锚目录内 sidecar 应可读");
        assert_eq!(
            read_exec_command(
                state.clone(),
                root.to_owned(),
                change_name.clone(),
                exec_id.to_owned()
            ),
            Some(expected_command),
            "命令面实读值来自同锚目录"
        );

        // 整读面：实读值 == 同锚目录下 `.log` 字节（lossy 口径）
        let expected_bytes =
            fs::read(anchor.join(format!("{exec_id}.log"))).expect("同锚目录内 `.log` 应可读");
        let expected_text = String::from_utf8_lossy(&expected_bytes).into_owned();

        // 增量面：全量读与同锚字节逐字相等 ⇒ 同锚同字节
        let chunk = read_exec_output_delta(
            state.clone(),
            root.to_owned(),
            change_name,
            exec_id.to_owned(),
            0,
        )
        .expect("增量面应命中");
        assert_eq!(chunk.text, expected_text, "增量面实读值来自同锚目录");
        assert_eq!(
            chunk.next_offset,
            expected_bytes.len() as u64,
            "游标 == 同锚文件字节长度"
        );

        anchor
    }

    let test_id = test_live.exec_id().to_owned();
    let baseline_id = baseline_live.exec_id().to_owned();
    let test_anchor = change_dir.join("reports").join("test").join("exec-outputs");
    let baseline_anchor = change_dir
        .join("reports")
        .join("baseline")
        .join("exec-outputs");

    let measured_test = anchor_of(&state, &root, &test_id, &test_anchor);
    let measured_baseline = anchor_of(&state, &root, &baseline_id, &baseline_anchor);

    // 两槽各落自己树（零混居）且回溯三级后同锚同一 change 目录
    //（`<change>/reports/<slot>/exec-outputs`）
    let reports_of = |anchor: &Path| {
        anchor
            .parent()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
    };
    let change_of = |anchor: &Path| {
        anchor
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent)
            .map(Path::to_path_buf)
    };
    assert_ne!(
        measured_test, measured_baseline,
        "两槽 exec-outputs 目录互异（槽位后缀不同）"
    );
    assert_eq!(
        reports_of(&measured_test),
        reports_of(&measured_baseline),
        "两槽共享同一 reports 父级（同 change 报告树根）"
    );
    assert_eq!(
        change_of(&measured_test),
        Some(change_dir.clone()),
        "reports 的父目录即 change 目录（四命令定位的同一目录）"
    );
    assert_eq!(
        change_of(&measured_test),
        change_of(&measured_baseline),
        "两槽的 change 目录前缀逐字相等"
    );
    for (slot_dir, exec_id) in [("test", &test_id), ("baseline", &baseline_id)] {
        let path = exec_output_path(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            exec_id.clone(),
        )
        .expect("槽位记录应命中路径");
        let expected = Path::new("reports")
            .join(slot_dir)
            .join("exec-outputs")
            .join(format!("{exec_id}.log"));
        assert_eq!(
            Path::new(&path)
                .strip_prefix(&change_dir)
                .expect("路径落在 change 目录内"),
            expected.as_path(),
            "{slot_dir} 槽相对路径与布局派生逐字段相等"
        );
    }
    assert!(
        test_anchor.join(format!("{test_id}.log")).is_file(),
        "test 槽 `.log` 落在三命令同锚目录内"
    );
    assert!(
        baseline_anchor.join(format!("{baseline_id}.log")).is_file(),
        "baseline 槽 `.log` 落在三命令同锚目录内"
    );
}

/// 边界（组合 baseline 槽 × 3 命令）：`reports/baseline/exec-outputs/` 的记录经
/// 三条命令均可达（双锚探测覆盖面；槽位名知识不下沉前端）。
#[test]
fn baseline槽位记录_三命令均可达() {
    let env = Env::new("exec-baseline-read");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");
    let live = exec::LiveExec::begin(
        Path::new(&root),
        "add-feature",
        foundation::layout::ReportSlot::Baseline,
    )
    .expect("建 baseline 记录");
    live.write_command("baseline-cmd 2>&1").expect("写 sidecar");
    live.commit(b"baseline output\n").expect("收口");
    let exec_id = live.exec_id().to_owned();

    let path = exec_output_path(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
    )
    .expect("baseline 记录应命中路径");
    assert!(path.contains("baseline"), "路径指向 baseline 树: {path}");
    assert_eq!(
        read_exec_command(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            exec_id.clone()
        )
        .as_deref(),
        Some("baseline-cmd 2>&1")
    );
    assert_eq!(
        read_exec_output_delta(state, root, "add-feature".to_owned(), exec_id, 0)
            .map(|chunk| chunk.text)
            .as_deref(),
        Some("baseline output\n")
    );
}

/// 边界：超长文本与非法 UTF-8 字节——增量读原值透传零截断；同锚路径指向的
/// `.log` 按 lossy 口径可读（替换符在场），两口径并存可辨。
#[test]
fn 超长与非法字节_两口径并存() {
    let env = Env::new("exec-bytes");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");
    let long = "x".repeat(1200);
    let mut body = long.clone().into_bytes();
    body.extend_from_slice(b"\xff\xfe tail\n");
    let exec_id = record(&root, "add-feature", &body);

    // 同锚路径 + 盘上字节 lossy 读（前端 `read_file` 前的同口径形态）
    let path = exec_output_path(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
    )
    .expect("应命中路径");
    let lossy = String::from_utf8_lossy(&fs::read(&path).expect("`.log` 应可读")).into_owned();
    assert!(lossy.starts_with(&long), "超长前缀零截断");
    assert!(lossy.contains('\u{FFFD}'), "非法字节以替换符呈现");

    // 增量读：同样 lossy 口径（后端 `from_utf8_lossy` 单点），游标落字符边界
    let chunk = read_exec_output_delta(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
        0,
    )
    .expect("应命中");
    assert!(chunk.text.starts_with(&long), "增量读超长前缀零截断");
    assert!(chunk.text.contains('\u{FFFD}'), "非法字节以替换符呈现");
    assert!(chunk.next_offset <= body.len() as u64, "游标不越过文件长度");
    let _ = state;
}

/// 正向（参数化 1 段 / 2 段）：`read_exec_command` 逐字返回 sidecar——static-check
/// 形态单条命令、test-exec 形态两段（段间保留 `\n`，零改写零合并）。
#[test]
fn read_exec_command_单段与两段命令逐字() {
    let env = Env::new("exec-cmd-segments");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");

    // 单段（static-check 形态：逐字命令串，无尾随换行）
    let single = record_with_command(&root, "add-feature", b"one\n", "pnpm run check 2>&1");
    assert_eq!(
        read_exec_command(
            state.clone(),
            root.clone(),
            "add-feature".to_owned(),
            single
        )
        .as_deref(),
        Some("pnpm run check 2>&1"),
        "单段逐字（零尾随换行）"
    );

    // 两段（test-exec 形态：段头 + 展开命令 + 换行）
    let segments = "\n=== plan app_node-test · node-test ===\nnode --test --enable-source-maps\n\
                    \n=== plan app2_vp · vite-plus ===\nvp test --reporter=json\n";
    let two = record_with_command(&root, "add-feature", b"two\n", segments);
    let recorded = read_exec_command(state.clone(), root.clone(), "add-feature".to_owned(), two)
        .expect("两段 sidecar 命中");
    assert_eq!(recorded, segments, "两段逐字（段间换行原样保留）");
    assert_eq!(
        recorded.matches("=== plan ").count(),
        2,
        "两段段头: {recorded:?}"
    );

    // 超长（>1000 chars）与含 emoji / 换行：逐字返回不截断
    let long = format!("{} 2>&1", "p".repeat(1200));
    let special =
        format!("npx vitest run \u{1F680}\n=== plan \u{1F680}_node-test · node-test ===\n{long}\n");
    let special_id = record_with_command(&root, "add-feature", b"three\n", &special);
    let back = read_exec_command(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        special_id,
    )
    .expect("特殊字符 sidecar 命中");
    assert_eq!(back, special, "超长 / emoji / 换行逐字原样（零截断零转义）");
    assert!(back.chars().count() > 1000, "确实超过 1000 字符");
}

/// 正向：`ExecOutputChunk` 序列化为 JSON → 键名 `text` / `nextOffset`（camelCase，
/// 零蛇形键），值为字符串与数字（`u64` 按 `dangerously_cast_bigints_to_number` 口径
/// 出线为 number）。
#[test]
fn exec_output_chunk出线json驼峰键名() {
    let chunk = ExecOutputChunk {
        text: "行一\n行二 🚀\n".to_owned(),
        next_offset: 21,
    };
    let value = serde_json::to_value(&chunk).expect("序列化应成功");
    let object = value.as_object().expect("载荷为 JSON 对象");
    let mut keys: Vec<&String> = object.keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        vec!["nextOffset", "text"],
        "出线键为 camelCase（零蛇形 next_offset）: {object:?}"
    );
    assert_eq!(object["text"], "行一\n行二 🚀\n", "text 逐字保真");
    assert_eq!(object["nextOffset"], 21, "nextOffset 为数字");
    assert!(
        object["nextOffset"].is_number(),
        "u64 出线为 number（无 BigInt 面）: {object:?}"
    );
}

/// 边界（参数化 3 形态）：`nextOffset` 取 `0` / `2^53 - 1` / `u64::MAX` → 序列化
/// 均为 JSON number（零点丢失的口径与 `tokenInput` 同源，零 `bigint` 面）；`text`
/// 含替换符与控制字符时逐字保真。
#[test]
fn exec_output_chunk出线数值与文本边界() {
    for next_offset in [0u64, (1u64 << 53) - 1, u64::MAX] {
        let chunk = ExecOutputChunk {
            text: String::new(),
            next_offset,
        };
        let value = serde_json::to_value(&chunk).expect("序列化应成功");
        let number = value["nextOffset"]
            .as_u64()
            .unwrap_or_else(|| panic!("nextOffset={next_offset} 应为 number: {value:?}"));
        assert_eq!(number, next_offset, "零点丢失: {value:?}");
    }

    // 非 UTF-8 来源经 lossy 后的替换符与控制字符：序列化为合法 JSON 字符串
    let chunk = ExecOutputChunk {
        text: "head\u{FFFD}\u{FFFD}\t\u{0}tail".to_owned(),
        next_offset: 9,
    };
    let encoded = serde_json::to_string(&chunk).expect("序列化应成功");
    let decoded: serde_json::Value = serde_json::from_str(&encoded).expect("应为合法 JSON");
    assert_eq!(
        decoded["text"], "head\u{FFFD}\u{FFFD}\t\u{0}tail",
        "逐字保真（零转义丢字节）: {encoded}"
    );
    assert_eq!(
        decoded.as_object().expect("对象").len(),
        2,
        "字段缺失不出现（无 skip_serializing_if）: {encoded}"
    );
}

/// 边界：半字符截断（3 字节字符的前 2 字节在盘上）→ `nextOffset` 停在字符起点
/// （不产出半 UTF-8 字符）；补齐第 3 字节后下一次读取完整返回该字符（AC-4）。
#[test]
fn read_exec_output_delta半字符停字符起点() {
    let env = Env::new("exec-half-char");
    let app = app_with(&env);
    let state = app.state::<WorkspaceStores>();
    let root = env.root();
    seed_active(&store_of(&app, &root), "add-feature");

    // "中" 的 UTF-8 三字节：只落前两字节（块末半字符形态）
    let full = "中".as_bytes();
    let head = b"head\n";
    let mut body = head.to_vec();
    body.extend_from_slice(&full[..2]);
    let exec_id = record(&root, "add-feature", &body);

    let first = read_exec_output_delta(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
        0,
    )
    .expect("应命中");
    assert_eq!(first.text, "head\n", "半字符不进入本次文本");
    assert!(
        !first.text.contains('\u{FFFD}'),
        "不产出替换符碎片: {:?}",
        first.text
    );
    assert_eq!(
        first.next_offset,
        head.len() as u64,
        "游标停在该字符起点（不越过半字符）"
    );

    // 补齐第 3 字节：下一次读取完整返回该字符
    let mut completed = body.clone();
    completed.extend_from_slice(&full[2..]);
    let record_dir = foundation::layout::change_test_reports(Path::new(&root), "add-feature")
        .join("exec-outputs");
    fs::write(record_dir.join(format!("{exec_id}.log")), &completed).expect("补齐半字符");

    let second = read_exec_output_delta(
        state.clone(),
        root.clone(),
        "add-feature".to_owned(),
        exec_id.clone(),
        first.next_offset,
    )
    .expect("补齐后仍命中");
    assert_eq!(second.text, "中", "补齐后完整返回该字符");
    assert_eq!(
        second.next_offset,
        completed.len() as u64,
        "游标推进到文件末尾"
    );
}

// ---------------------------------------------------------------------------
// delete_change（desktop-change-delete）：按 id 删除——运行中拒绝 / 正常删除
// 磁盘与库双清 / clean_worktree 透传 / 归档条目 / blank 参数
// ---------------------------------------------------------------------------

#[tokio::test]
async fn delete_blank参数显式err且零删除() {
    let env = Env::new("delete-blank");
    let app = app_with(&env);
    let root = env.root();
    {
        let store = store_of(&app, &root);
        seed_active(&store, "keep-me");
    }

    let err = delete_change_with(
        app.handle().clone(),
        String::new(),
        "keep-me".to_owned(),
        false,
    )
    .await
    .expect_err("blank root 应 Err");
    assert!(err.contains("非法 root"), "错误文案: {err}");
    let err = delete_change_with(app.handle().clone(), root.clone(), "  ".to_owned(), false)
        .await
        .expect_err("blank id 应 Err");
    assert!(err.contains("非法 id"), "错误文案: {err}");
    assert!(
        store_of(&app, &root)
            .find_change_record("keep-me")
            .unwrap()
            .is_some(),
        "blank 参数零删除"
    );
}

#[tokio::test]
async fn delete运行中拒绝_提示先停止且零副作用() {
    let env = Env::new("delete-running");
    let app = app_with(&env);
    let root = env.root();
    {
        let store = store_of(&app, &root);
        seed_active(&store, "busy-change");
    }
    let change_dir = env.change_dir("busy-change");
    // 占用运行注册表（begin_run 是「有 run 在跑」的活面权威）
    let control = app.state::<Arc<orchestration::control::ChangeFlowControl>>();
    let _guard = control
        .begin_run(
            &root,
            "busy-change",
            "run-delete-1".to_owned(),
            1_727_000_000_000,
        )
        .expect("注册运行应成功");

    let err = delete_change_with(
        app.handle().clone(),
        root.clone(),
        "busy-change".to_owned(),
        true,
    )
    .await
    .expect_err("运行中应拒绝");
    assert!(
        err.contains("正在运行中") && err.contains("请先停止"),
        "错误文案: {err}"
    );
    assert!(change_dir.is_dir(), "零磁盘删除");
    assert!(
        store_of(&app, &root)
            .find_change_record("busy-change")
            .unwrap()
            .is_some(),
        "零库删除"
    );
}

#[tokio::test]
async fn delete正常删除_产物目录与库记录双清且清单不再列出() {
    let env = Env::new("delete-wire");
    let app = app_with(&env);
    let root = env.root();
    {
        let store = store_of(&app, &root);
        seed_active(&store, "gone-change");
    }
    let change_dir = env.change_dir("gone-change");

    let outcome = delete_change_with(
        app.handle().clone(),
        root.clone(),
        "gone-change".to_owned(),
        false,
    )
    .await
    .expect("删除应成功");

    assert_eq!(outcome.name, "gone-change");
    assert!(!outcome.removed_worktree, "legacy 记录无 worktree 可移除");
    assert!(!change_dir.exists(), "产物目录已删除");
    assert!(
        store_of(&app, &root)
            .find_change_record("gone-change")
            .unwrap()
            .is_none(),
        "建档记录已级联删除"
    );
    let list = list_changes(app.state::<WorkspaceStores>(), root);
    assert!(
        list.active.iter().all(|entry| entry.name != "gone-change"),
        "清单不再列出已删除条目"
    );
}

#[tokio::test]
async fn delete_clean_worktree真实git_清空worktree与分支且可同名重建() {
    // 真实 git 仓 + ProcessWorktree spawn：与 PATH 隔离用例共享串行锁
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("delete-worktree");
    env.as_git_repo();
    let app = app_with(&env);
    let root = env.root();

    // 经 create 命令真实建域（db 记录 + worktree 目录 + 分支 change/<name>）
    let created = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "drop-me".to_owned(),
        "待弃置的变更".to_owned(),
        "drop-me".to_owned(),
        "requirement".to_owned(),
    )
    .await
    .expect("create 应成功");
    let worktree = PathBuf::from(&created.worktree);
    assert!(worktree.is_dir(), "worktree 建域落位");

    let outcome = delete_change_with(app.handle().clone(), root.clone(), created.id.clone(), true)
        .await
        .expect("勾选清空删除应成功");

    assert!(outcome.removed_worktree, "勾选 → worktree 实际移除");
    assert!(outcome.warnings.is_empty());
    assert!(!worktree.exists(), "worktree 目录消失");
    assert!(
        store_of(&app, &root)
            .find_change_record(&created.id)
            .unwrap()
            .is_none(),
        "建档记录已删除"
    );

    // 同名重建成功（前置⑥ branch 已存在 / 前置⑦ 目录已存在不再撞）
    create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "drop-me".to_owned(),
        "重建".to_owned(),
        "drop-me".to_owned(),
        "requirement".to_owned(),
    )
    .await
    .expect("删除后同名重建应成功（分支与目录均已清）");
}

#[tokio::test]
async fn delete_不勾选清空_worktree保留且返回保留注记() {
    let _path_guard = crate::commands::TEST_PATH_LOCK
        .lock()
        .expect("PATH 锁不可中毒");
    let env = Env::new("delete-keep-worktree");
    env.as_git_repo();
    let app = app_with(&env);
    let root = env.root();

    let created = create_change_with(
        app.handle().clone(),
        progress_channel(),
        root.clone(),
        "keep-wt".to_owned(),
        "保留 worktree".to_owned(),
        "keep-wt".to_owned(),
        "requirement".to_owned(),
    )
    .await
    .expect("create 应成功");
    let worktree = PathBuf::from(&created.worktree);

    let outcome = delete_change_with(
        app.handle().clone(),
        root.clone(),
        created.id.clone(),
        false,
    )
    .await
    .expect("不勾选删除应成功");

    assert!(!outcome.removed_worktree);
    assert_eq!(outcome.warnings.len(), 1, "保留注记恰一条");
    assert!(worktree.is_dir(), "未勾选 → worktree 目录保留");
    assert!(
        store_of(&app, &root)
            .find_change_record(&created.id)
            .unwrap()
            .is_none(),
        "库记录仍删除"
    );
}

#[tokio::test]
async fn delete归档条目_归档前缀目录与库记录双清() {
    let env = Env::new("delete-archive");
    let app = app_with(&env);
    let root = env.root();
    let name = "old-archived";
    {
        let store = store_of(&app, &root);
        seed_archived(&store, name);
    }
    // archived_at 对应目录（seed_archived 的 ARCHIVED_AT → 2026-02-02）
    fs::create_dir_all(env.archive_dir()).expect("创建 archive 树失败");
    let archived_dir = env.archive_dir().join(format!("2026-02-02-{name}"));
    fs::create_dir_all(&archived_dir).expect("创建归档目录失败");

    let outcome = delete_change_with(app.handle().clone(), root.clone(), name.to_owned(), false)
        .await
        .expect("归档删除应成功");

    assert_eq!(outcome.name, name);
    assert!(!archived_dir.exists(), "归档前缀目录已删除");
    assert!(
        store_of(&app, &root)
            .find_change_record(name)
            .unwrap()
            .is_none(),
        "归档建档记录已删除"
    );
    let list = list_changes(app.state::<WorkspaceStores>(), root);
    assert!(
        list.archive_groups
            .iter()
            .flat_map(|group| group.changes.iter())
            .all(|entry| entry.name != name),
        "归档分组不再列出已删除条目"
    );
}

// ---------------------------------------------------------------------------
// get_change_test_report（desktop-test-report-view）：按 id 寻址 → 记录执行根
// 内的 change 目录 → reports/test 读面；无报告 None、未知 id None、blank root
// None、summary 非法 Err。
// ---------------------------------------------------------------------------

/// 在指定执行根的 change 目录里预置最小报告树（summary + 一个 rust suite）。
fn seed_test_report(exec_root: &Path, name: &str) {
    let reports =
        foundation::layout::change_test_reports_in(&resolve(exec_root).changes_root.join(name));
    fs::create_dir_all(reports.join("rust")).expect("建报告目录失败");
    fs::write(
        reports.join("summary.json"),
        r#"{
          "phase": "test-execution",
          "command": "desktop change run: test-execution gate",
          "timestamp": "2026-12-11T07:49:32Z",
          "duration_seconds": 12.0,
          "total": 3, "passed": 3, "failed": 0, "skipped": 0,
          "conclusion": "pass", "problems": [],
          "plans": [{ "id": "rust", "framework": "rust", "root": "src-tauri", "path": "reports/test/rust" }],
          "findings": []
        }"#,
    )
    .expect("写 summary 失败");
    fs::write(
        reports.join("rust/report.json"),
        r#"{
          "framework": "rust", "root": "src-tauri",
          "timestamp": "2026-12-11T07:49:32Z", "exit_code": 0, "duration_ms": 12000.0,
          "summary": { "total": 3, "passed": 3, "failed": 0, "skipped": 0 },
          "error_cases": [], "test_files": [],
          "source_files": [
            { "file": "crates/core/src/x.rs", "coverage": { "lines": 90.0, "branches": null, "functions": 80.0 } }
          ],
          "coverage": { "pass": true,
            "measured": { "lines": 90.0, "branches": null, "functions": 80.0 },
            "thresholds": { "lines": 85.0, "branches": 75.0, "functions": 80.0 } }
        }"#,
    )
    .expect("写 report 失败");
}

#[test]
fn 测试报告_执行根记录按id寻址命中() {
    let env = Env::new("test-report-exec-root");
    let app = app_with(&env);
    let exec_root = seed_exec_root_change(
        &env,
        &app,
        "id-test-report",
        "tr-change",
        "packages/desktop",
    );
    seed_test_report(&exec_root, "tr-change");

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "id-test-report".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");

    assert_eq!(report.conclusion.as_deref(), Some("pass"));
    assert_eq!(report.plans.len(), 1);
    assert_eq!(report.plans[0].id, "rust");
    assert!(report.plans[0].files[0]
        .file
        .contains("crates/core/src/x.rs"));
}

#[test]
fn 测试报告_归档目录按id寻址命中() {
    let env = Env::new("test-report-archive");
    let app = app_with(&env);
    {
        let store = store_of(&app, &env.root());
        seed_archived(store.as_ref(), "arch-report");
    }
    // 归档记录无 worktree → 主仓 archive 树（日期前缀目录）
    let archived_dir = env.archive_dir().join("2026-12-11-arch-report");
    fs::create_dir_all(&archived_dir).expect("建归档目录失败");
    write_summary(&archived_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &archived_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":100.0}},{"file":"src/b.ts","coverage":{"lines":50.0}}"#,
    );
    write_mutation(
        &archived_dir,
        "rust",
        r#"{"outcomes":[{"scenario":{"Mutant":{"file":"src/c.ts"}},"summary":"CaughtMutant"}]}"#,
        r#"{"pass":true,"score":100.0,"threshold":60.0,"measured":{"killed":1,"survived":0,
            "timeout":0,"noCoverage":0,"compileError":0,"runtimeError":0,"ignored":0,
            "total":1,"detected":1,"undetected":0}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "arch-report".to_owned(),
    )
    .expect("读取应成功")
    .expect("归档报告应命中");
    assert_eq!(report.plans.len(), 1);
    let files = &report.plans[0].files;
    let names: Vec<&str> = files.iter().map(|file| file.file.as_str()).collect();
    assert_eq!(
        names,
        vec!["src/a.ts", "src/b.ts", "src/c.ts"],
        "归档 → 全量并集可见（覆盖 ∪ 突变，不按编辑集过滤）"
    );
}

#[test]
fn 测试报告_空态与异常分流() {
    let env = Env::new("test-report-empty");
    let app = app_with(&env);
    let store = store_of(&app, &env.root());
    seed_active(store.as_ref(), "no-report");
    let change_dir = env.change_dir("no-report");
    fs::create_dir_all(&change_dir).expect("建 change 目录失败");

    let state = app.state::<WorkspaceStores>();
    assert!(
        get_change_test_report(state.clone(), env.root(), "no-report".to_owned())
            .expect("无报告不报错")
            .is_none(),
        "无 summary.json → None"
    );
    assert!(
        get_change_test_report(state.clone(), env.root(), "unknown-id".to_owned())
            .expect("未知 id 不报错")
            .is_none(),
        "未知 id → None"
    );
    assert!(
        get_change_test_report(state.clone(), "  ".to_owned(), "no-report".to_owned())
            .expect("blank root 不报错")
            .is_none(),
        "blank root → None"
    );

    let reports = foundation::layout::change_test_reports_in(&change_dir);
    fs::create_dir_all(&reports).expect("建报告目录失败");
    fs::write(reports.join("summary.json"), "{ broken").expect("写坏 summary 失败");
    assert!(
        get_change_test_report(state, env.root(), "no-report".to_owned()).is_err(),
        "summary 非法 → Err（读失败不伪装空态）"
    );
}

/// 回归（私有 `get_change_test_report_inner`）：记录在位但 change 目录缺失
/// （`locate_change` 未命中）→ `Ok(None)`。
#[test]
fn 测试报告_change目录缺失返回None() {
    let env = Env::new("test-report-missing-dir");
    let app = app_with(&env);
    {
        let store = store_of(&app, &env.root());
        seed_active(store.as_ref(), "missing-dir");
    }

    assert!(
        get_change_test_report(
            app.state::<WorkspaceStores>(),
            env.root(),
            "missing-dir".to_owned(),
        )
        .expect("目录缺失不报错")
        .is_none(),
        "change 目录缺失 → Ok(None)"
    );
}

/// 异常（私有 `get_change_test_report_inner`）：开库失败（root 不可寻址）→
/// `Ok(None)`（不 panic、不 Err 出线）。
#[test]
fn 测试报告_开库失败返回None不panic() {
    let env = Env::new("test-report-open-fail");
    let app = app_with(&env);
    let ghost_root = env.ws_root.path().join("幽灵子目录/不存在");
    assert!(
        !ghost_root.exists(),
        "夹具前置：不可寻址 root 路径确实不在磁盘"
    );

    assert!(
        get_change_test_report(
            app.state::<WorkspaceStores>(),
            ghost_root.to_string_lossy().into_owned(),
            "any-id".to_owned(),
        )
        .expect("开库失败不 Err 出线")
        .is_none(),
        "开库失败 → Ok(None)（不 panic）"
    );
}

/// 回归（AC-3 / AC-6）：`get_change_test_report` 返回的 `ChangeTestReport` 出线字段面
/// 逐字不变（`generatedAt` / `conclusion` / `durationSeconds` / `tests` / `plans`），
/// 且 `plans[].files[]` 行零 `changed` 键。
#[test]
fn 测试报告_返回DTO字段面逐字不变() {
    let env = Env::new("test-report-dto-face");
    let app = app_with(&env);
    {
        let store = store_of(&app, &env.root());
        seed_active(store.as_ref(), "dto-face");
    }
    let change_dir = env.change_dir("dto-face");
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &change_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":50.0}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "dto-face".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");
    let value = serde_json::to_value(&report).expect("ChangeTestReport 序列化");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("对象面")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            "conclusion",
            "durationSeconds",
            "generatedAt",
            "plans",
            "tests"
        ],
        "ChangeTestReport 五字段面逐字不变"
    );
    let file = &value["plans"][0]["files"][0];
    assert!(
        file.get("changed").is_none(),
        "files[] 行零 changed 键: {file}"
    );
    assert_eq!(
        file["file"],
        serde_json::json!("src/a.ts"),
        "文件行键逐字出线"
    );
}

/// 模块归属回填：架构模型把 `src/` 归到 `App` → `module = Some("App")`；文件行
/// 为报告全量并集（读路径不取编辑集）。
#[test]
fn 测试报告_模块归属回填() {
    let env = Env::new("test-report-annotate");
    let app = app_with(&env);
    let root = env.ws_root.path().to_path_buf();
    fs::create_dir_all(root.join(".dev-team/architecture/models")).expect("建模型目录");
    fs::write(
        root.join(".dev-team/architecture/models/App.toml"),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\nentry = \"none\"\n",
    )
    .expect("写模型");
    let store = store_of(&app, &env.root());
    seed_active(store.as_ref(), "annotate");
    let change_dir = env.change_dir("annotate");
    let reports = foundation::layout::change_test_reports_in(&change_dir);
    fs::create_dir_all(reports.join("rust")).expect("建报告目录");
    fs::write(
        reports.join("summary.json"),
        r#"{"phase":"test-execution","command":"c","timestamp":"2026-12-11T07:49:32Z",
            "duration_seconds":1.0,"total":2,"passed":2,"failed":0,"skipped":0,
            "conclusion":"pass","problems":[],
            "plans":[{"id":"rust","framework":"rust","root":"src-tauri","path":"reports/test/rust"}],
            "findings":[]}"#,
    )
    .expect("写 summary");
    fs::write(
        reports.join("rust/report.json"),
        r#"{"framework":"rust","root":"src-tauri","timestamp":"2026-12-11T07:49:32Z",
            "exit_code":0,"duration_ms":1.0,
            "summary":{"total":2,"passed":2,"failed":0,"skipped":0},
            "error_cases":[],"test_files":[],
            "source_files":[
              {"file":"src/a.ts","coverage":{"lines":100.0,"branches":null,"functions":null}},
              {"file":"src/other.ts","coverage":{"lines":50.0,"branches":null,"functions":null}}
            ],
            "coverage":{"pass":true,"measured":{"lines":75.0,"branches":null,"functions":null},
            "thresholds":{"lines":85.0,"branches":75.0,"functions":80.0}}}"#,
    )
    .expect("写 report");

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "annotate".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");

    let files = &report.plans[0].files;
    let a = files
        .iter()
        .find(|file| file.file == "src/a.ts")
        .expect("命中 a.ts");
    assert_eq!(a.module.as_deref(), Some("App"), "src/ 归属 App");
    let other = files
        .iter()
        .find(|file| file.file == "src/other.ts")
        .expect("命中 other.ts");
    assert_eq!(other.module.as_deref(), Some("App"));
    let names: Vec<&str> = files.iter().map(|file| file.file.as_str()).collect();
    assert_eq!(
        names,
        vec!["src/a.ts", "src/other.ts"],
        "报告内相对路径按执行根基准原样（相对路径不改写）"
    );
}

// ---------------------------------------------------------------------------
// 报告读路径零编辑集（desktop-test-report-view · AC-1 / AC-2 / AC-3 / AC-4）：所有
// change（active / 归档）读报告 MUST NOT 调 `change_edit_set`（主仓
// `.git/info/exclude` 零写入），文件行恒为全量并集（无「变更范围」概念）。
// 装置仍为零替身：mock_app + 真实 WorkspaceStores + tempdir 报告树 + 真实 git 仓。
// ---------------------------------------------------------------------------

/// 写文件（自动建父目录）。
fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("建父目录失败");
    }
    fs::write(path, content).expect("写文件失败");
}

/// 真实 git 子进程（测试环境 PATH 可达，与产品硬依赖同口径）。
fn git_run(root: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .expect("git 拉起失败");
    assert!(
        output.status.success(),
        "git {} 失败: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Stryker 段报告夹具：单文件 `mutants` 计数面（Killed / Survived / Timeout 序列）。
fn stryker_seg(file: &str, killed: usize, survived: usize, timeout: usize) -> String {
    let mut mutants: Vec<String> = Vec::new();
    for (status, count) in [
        ("Killed", killed),
        ("Survived", survived),
        ("Timeout", timeout),
    ] {
        for _ in 0..count {
            mutants.push(format!(r#"{{"status":"{status}"}}"#));
        }
    }
    format!(
        r#"{{"files":{{"{file}":{{"mutants":[{}]}}}}}}"#,
        mutants.join(",")
    )
}

/// 报告树汇总夹具：`plans` 为 `(id, framework, root)` 三元组。
fn write_summary(change_dir: &Path, plans: &[(&str, &str, &str)]) {
    let plans_json: Vec<String> = plans
        .iter()
        .map(|(id, framework, root)| {
            format!(
                r#"{{"id":"{id}","framework":"{framework}","root":"{root}","path":"reports/test/{id}"}}"#
            )
        })
        .collect();
    let reports = foundation::layout::change_test_reports_in(change_dir);
    fs::create_dir_all(&reports).expect("建报告目录失败");
    fs::write(
        reports.join("summary.json"),
        format!(
            r#"{{"phase":"test-execution","command":"c","timestamp":"2026-12-11T07:49:32Z",
                "duration_seconds":12.0,"total":1,"passed":1,"failed":0,"skipped":0,
                "conclusion":"pass","problems":[],"plans":[{}],"findings":[]}}"#,
            plans_json.join(",")
        ),
    )
    .expect("写 summary 失败");
}

/// 子报告夹具：单 suite 的 `report.json`（`source_files` 由调用方给 JSON 片段）。
fn write_sub_report(change_dir: &Path, plan_id: &str, plan_root: &str, source_files: &str) {
    let reports = foundation::layout::change_test_reports_in(change_dir);
    fs::create_dir_all(reports.join(plan_id)).expect("建 suite 报告目录失败");
    fs::write(
        reports.join(plan_id).join("report.json"),
        format!(
            r#"{{"framework":"vite-plus","root":"{plan_root}",
                "timestamp":"2026-12-11T07:44:12Z","exit_code":0,"duration_ms":1.0,
                "summary":{{"total":1,"passed":1,"failed":0,"skipped":0}},
                "error_cases":[],"test_files":[],
                "source_files":[{source_files}],
                "coverage":{{"pass":false,"measured":{{"lines":22.0}},
                "thresholds":{{"lines":90.0,"branches":80.0,"functions":85.0}}}}}}"#
        ),
    )
    .expect("写 report.json 失败");
}

/// 突变面夹具：`mutation-seg-0.json` 逐文件段 + `mutation.json` 归并块。
fn write_mutation(change_dir: &Path, plan_id: &str, seg: &str, block: &str) {
    let mutation = foundation::layout::change_test_reports_in(change_dir)
        .join(plan_id)
        .join("mutation");
    fs::create_dir_all(&mutation).expect("建 mutation 目录失败");
    fs::write(mutation.join("mutation-seg-0.json"), seg).expect("写 mutation 段失败");
    fs::write(mutation.join("mutation.json"), block).expect("写 mutation 归并块失败");
}

/// 存量归档行夹具（D-1 信号一）：`status = Archived` 但 `worktree` 列仍携路径。
fn seed_archived_with_worktree(store: &Store, id: &str, name: &str, worktree: &Path) {
    store
        .create_change_record(ChangeStateRecord {
            id: id.to_owned(),
            name: name.to_owned(),
            title: name.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: CREATED_AT,
            status: ChangeStatus::Archived,
            archived_at: Some(ARCHIVED_AT),
            active_phase: None,
            worktree: Some(worktree.to_string_lossy().into_owned()),
            exec_root: None,
            base_commit: None,
        })
        .expect("存量归档记录 fixture 应成功");
}

/// 正向（AC-1 / AC-3 / AC-4 组合样本回归）：归档 change 且 suite root 为多级子目录，
/// `source_files` 1579 行，Stryker 段 329 mutants ⇒ 并集 1579 行（同键不重复）、
/// `perfLog.ts` 行覆盖与突变同列并列。
#[test]
fn 测试报告_归档组合样本_并集1579行且突变分可见() {
    let env = Env::new("test-report-archive-sample");
    let app = app_with(&env);
    {
        let store = store_of(&app, &env.root());
        seed_archived(store.as_ref(), "sample-archived");
    }
    // 归档记录无 worktree / exec_root → 主仓 archive 树（日期前缀目录）
    let archived_dir = env.archive_dir().join("2026-12-11-sample-archived");
    fs::create_dir_all(&archived_dir).expect("建归档目录失败");

    let plan_root = "applications/spreadsheet/core/app";
    let gone = "/gone/wt";
    let mut rows: Vec<String> = (0..1578)
        .map(|index| {
            format!(
                r#"{{"file":"{gone}/{plan_root}/f{index:04}.ts","coverage":{{"lines":100.0}}}}"#
            )
        })
        .collect();
    rows.push(format!(
        r#"{{"file":"{gone}/{plan_root}/perfLog.ts","coverage":{{"lines":22.0,"branches":null,"functions":64.0,"total_lines":50,"covered_lines":11,"total_branches":null,"covered_branches":null,"total_functions":25,"covered_functions":16}}}}"#
    ));
    assert_eq!(rows.len(), 1579, "source_files 样本规模 1579 行");

    write_summary(&archived_dir, &[("app_js", "vite-plus", plan_root)]);
    write_sub_report(&archived_dir, "app_js", plan_root, &rows.join(","));
    write_mutation(
        &archived_dir,
        "app_js",
        &stryker_seg(&format!("{plan_root}/perfLog.ts"), 304, 17, 8),
        r#"{"pass":true,"score":94.83,"threshold":60.0,"measured":{"killed":304,
            "survived":17,"timeout":8,"noCoverage":0,"compileError":0,"runtimeError":0,
            "ignored":0,"total":329,"detected":312,"undetected":17}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "sample-archived".to_owned(),
    )
    .expect("读取应成功")
    .expect("归档报告应命中");

    let files = &report.plans[0].files;
    assert_eq!(
        files.len(),
        1579,
        "并集同键不重复计行（不是 1580、不是 2、不是 0）"
    );
    let perf_log = files
        .iter()
        .find(|file| file.file == "applications/spreadsheet/core/app/perfLog.ts")
        .expect("perfLog.ts 行在位（执行根相对形态，未剥成裸文件名）");
    assert_eq!(
        perf_log.coverage.as_ref().and_then(|block| block.lines),
        Some(22.0)
    );
    assert_eq!(perf_log.mutation_score, Some(94.83));
    let counts = perf_log.mutation_counts.as_ref().expect("突变计数在场");
    assert_eq!(
        (counts.killed, counts.survived, counts.timeout, counts.total),
        (304, 17, 8, 329)
    );
}

/// 边界（D-1 信号之一）：记录 `status = Archived` 但 `worktree` 列仍携路径（存量
/// 归档行）且 worktree 树下仍有 change 目录（`locate_change` 返回 `Active`）⇒
/// 读路径照常读报告且零 git 写副作用。
#[test]
fn 测试报告_状态已归档但worktree树仍在时照常读取() {
    let env = Env::new("test-report-legacy-archived");
    env.as_git_repo();
    let app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    let exclude_path = repo.join(".git/info/exclude");
    let baseline = fs::read(&exclude_path).expect("读 git 默认 exclude");
    {
        let store = store_of(&app, &env.root());
        seed_archived_with_worktree(store.as_ref(), "legacy-archived", "legacy-archived", &repo);
    }
    // 存量归档行：worktree 树下仍有 change 目录 → locate_change 返回 Active
    let change_dir = env.change_dir("legacy-archived");
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &change_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":50.0}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "legacy-archived".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");
    assert_eq!(report.plans[0].files.len(), 1, "存量归档行仍能读到报告");
    assert_eq!(
        fs::read(&exclude_path).expect("读 exclude"),
        baseline,
        "读路径零 git 写副作用（不调 change_edit_set）"
    );
}

/// 边界（D-1 信号之二）：记录 `status = Active` 但 active 树无目录、仅归档树日期
/// 前缀目录命中（`locate_change` 返回 `Archive`）⇒ 照常读报告且零 git 写副作用。
#[test]
fn 测试报告_仅归档树定位时照常读取() {
    let env = Env::new("test-report-archive-source-only");
    env.as_git_repo();
    let app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    write_file(&repo.join("src/a.ts"), "export const a = 1;\n");
    git_run(&repo, &["add", "-A"]);
    git_run(&repo, &["commit", "-m", "baseline"]);
    write_file(&repo.join("src/a.ts"), "export const a = 2;\n");
    let exclude_path = repo.join(".git/info/exclude");
    let baseline = fs::read(&exclude_path).expect("读 git 默认 exclude");

    {
        let store = store_of(&app, &env.root());
        seed_active(store.as_ref(), "archive-source");
    }
    let archived_dir = env.archive_dir().join("2026-12-11-archive-source");
    fs::create_dir_all(&archived_dir).expect("建归档目录失败");
    write_summary(&archived_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &archived_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":50.0}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "archive-source".to_owned(),
    )
    .expect("读取应成功")
    .expect("归档树报告应命中");
    assert_eq!(report.plans[0].files.len(), 1, "归档树报告行可见");
    assert_eq!(
        fs::read(&exclude_path).expect("读 exclude"),
        baseline,
        "读路径零 git 写副作用（不调 change_edit_set）"
    );
}

/// 正向（读路径零编辑集反证）：主仓为真实 git 仓且存在与报告文件同名的未提交改动
/// ⇒ 归档读取不取编辑集，主仓 `.git/info/exclude` 字节不变。
#[test]
fn 测试报告_归档读取不取编辑集_主仓未提交改动不入读路径() {
    let env = Env::new("test-report-archive-counterproof");
    env.as_git_repo();
    let app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    write_file(&repo.join("src/a.ts"), "export const a = 1;\n");
    git_run(&repo, &["add", "-A"]);
    git_run(&repo, &["commit", "-m", "baseline"]);
    write_file(&repo.join("src/a.ts"), "export const a = 2;\n");
    let exclude_path = repo.join(".git/info/exclude");
    let baseline = fs::read(&exclude_path).expect("读 git 默认 exclude");

    {
        let store = store_of(&app, &env.root());
        seed_archived(store.as_ref(), "arch-counterproof");
    }
    let archived_dir = env.archive_dir().join("2026-12-11-arch-counterproof");
    fs::create_dir_all(&archived_dir).expect("建归档目录失败");
    write_summary(&archived_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &archived_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":50.0}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "arch-counterproof".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");
    assert_eq!(
        report.plans[0].files.len(),
        1,
        "报告行照常可见（读路径不取编辑集）"
    );
    assert_eq!(
        report.plans[0].files[0].file, "src/a.ts",
        "主仓同名未提交改动不影响报告行键"
    );
    assert_eq!(
        fs::read(&exclude_path).expect("读 exclude"),
        baseline,
        "主仓 src/a.ts 的未提交改动不触发任何 git 写（exclude 字节不变）"
    );
}

/// 边界（AC-2 · delta 场景「所有 change 读路径零 git 写副作用」）：归档与 active
/// 两种 change 读取前后主仓 `.git/info/exclude` 字节逐字相同（不调
/// `change_edit_set`），且两者文件行均为全量并集。
#[test]
fn 测试报告_所有change读路径零git写副作用() {
    let env = Env::new("test-report-zero-git-write");
    env.as_git_repo();
    let app = app_with(&env);
    let exclude_path = env.ws_root.path().join(".git/info/exclude");
    let baseline = fs::read(&exclude_path).expect("读 git 默认 exclude");
    assert!(
        !String::from_utf8_lossy(&baseline).contains("_stryker-tmp/"),
        "夹具起点为 git init 默认内容"
    );

    {
        let store = store_of(&app, &env.root());
        seed_archived(store.as_ref(), "arch-zero-write");
    }
    let archived_dir = env.archive_dir().join("2026-12-11-arch-zero-write");
    fs::create_dir_all(&archived_dir).expect("建归档目录失败");
    write_summary(&archived_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &archived_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":50.0}}"#,
    );
    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "arch-zero-write".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");
    assert_eq!(report.plans[0].files.len(), 1, "归档 → 全量并集可见");
    assert_eq!(
        baseline,
        fs::read(&exclude_path).expect("读 exclude"),
        "归档读取前后 .git/info/exclude 字节逐字相同（零 git 写副作用）"
    );

    // active change 同口径：读路径不取编辑集
    {
        let store = store_of(&app, &env.root());
        seed_active(store.as_ref(), "live-zero-write");
    }
    let live_dir = env.change_dir("live-zero-write");
    write_summary(&live_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &live_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":50.0}}"#,
    );
    let live = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "live-zero-write".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");
    assert_eq!(live.plans[0].files.len(), 1, "active → 全量并集可见");
    assert_eq!(
        baseline,
        fs::read(&exclude_path).expect("读 exclude"),
        "active 读取前后 .git/info/exclude 字节逐字相同（零 git 写副作用）"
    );
}

/// 正向（D-2）：归属回填不被归档影响 —— 归档 change + 主仓 archi 模型把 `src/`
/// 归到 `App` ⇒ `module = Some("App")` 照常（归档回落主仓根）。
#[test]
fn 测试报告_归档读取下归属回填照常() {
    let env = Env::new("test-report-archive-owner");
    let app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    write_file(
        &repo.join(".dev-team/architecture/models/App.toml"),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\nentry = \"none\"\n",
    );
    {
        let store = store_of(&app, &env.root());
        seed_archived(store.as_ref(), "arch-owner");
    }
    let archived_dir = env.archive_dir().join("2026-12-11-arch-owner");
    fs::create_dir_all(&archived_dir).expect("建归档目录失败");
    write_summary(&archived_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &archived_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":50.0}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "arch-owner".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");
    let file = &report.plans[0].files[0];
    assert_eq!(
        file.module.as_deref(),
        Some("App"),
        "归属回填照常（anchor = exec_root.unwrap_or(root) 回落主仓根）"
    );
}

/// 回归（delta 场景「按模块分组」的后端可观察面）：模型含两元素 + 一个无主文件 ⇒
/// 文件行 `module` 各归其 FQN、无主文件 `module = None`。
#[test]
fn 测试报告_按模块分组回填面_两元素各归其FQN且无主文件为None() {
    let env = Env::new("test-report-module-groups");
    let app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    write_file(
        &repo.join(".dev-team/architecture/models/App.toml"),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\nentry = \"none\"\n",
    );
    write_file(
        &repo.join(".dev-team/architecture/models/Web.toml"),
        "[element.\"Web\"]\nkind = \"package\"\npath = [\"./web/\"]\nentry = \"none\"\n",
    );
    {
        let store = store_of(&app, &env.root());
        seed_active(store.as_ref(), "grouped");
    }
    let change_dir = env.change_dir("grouped");
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &change_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":100.0}},{"file":"web/b.tsx","coverage":{"lines":90.0}},{"file":"misc/x.txt","coverage":{"lines":10.0}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "grouped".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");
    let files = &report.plans[0].files;
    let module_of = |name: &str| -> Option<String> {
        files
            .iter()
            .find(|file| file.file == name)
            .unwrap_or_else(|| panic!("{name} 行在位"))
            .module
            .clone()
    };
    assert_eq!(module_of("src/a.ts").as_deref(), Some("App"));
    assert_eq!(module_of("web/b.tsx").as_deref(), Some("Web"));
    assert_eq!(
        module_of("misc/x.txt"),
        None,
        "无主文件落末组（module = None）"
    );
    assert_eq!(files.len(), 3, "无主文件不丢行");
}

/// 正向（AC-4）：active + 子目录执行根 —— 报告覆盖绝对路径
/// `<exec_root>/src/a.ts` 经执行根前缀剥离归一为 `src/a.ts`（执行根相对 POSIX），
/// 文件行全量可见。
#[test]
fn 测试报告_active子目录执行根_报告键为执行根相对() {
    let env = Env::new("test-report-exec-root-active");
    let app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    let exec_root = repo.join("packages").join("desktop");
    write_file(&exec_root.join("src/a.ts"), "export const a = 1;\n");
    write_file(&exec_root.join("src/other.ts"), "export const other = 1;\n");
    // 执行根内模型把 `src/` 归到 `App.Desktop`；主仓根另有一份冲突模型 —— 归属
    // 必须按执行根读（`anchor = exec_root.unwrap_or(root)`）
    write_file(
        &exec_root.join(".dev-team/architecture/models/App.toml"),
        "[element.\"App\"]\nkind = \"package\"\nentry = \"none\"\n",
    );
    write_file(
        &exec_root.join(".dev-team/architecture/models/App/Desktop.toml"),
        "[element.\"App.Desktop\"]\nkind = \"package\"\npath = [\"./src/\"]\nentry = \"none\"\n",
    );
    write_file(
        &repo.join(".dev-team/architecture/models/App.toml"),
        "[element.\"App\"]\nkind = \"package\"\nentry = \"none\"\n",
    );
    write_file(
        &repo.join(".dev-team/architecture/models/App/Root.toml"),
        "[element.\"App.Root\"]\nkind = \"package\"\npath = [\"./src/\"]\nentry = \"none\"\n",
    );

    {
        let store = store_of(&app, &env.root());
        store
            .create_change_record(ChangeStateRecord {
                id: "id-exec-root-active".to_owned(),
                name: "exec-root-active".to_owned(),
                title: "exec-root-active".to_owned(),
                workflow_type: "requirement".to_owned(),
                created_at: CREATED_AT,
                status: ChangeStatus::Active,
                archived_at: None,
                active_phase: None,
                worktree: Some(repo.to_string_lossy().into_owned()),
                exec_root: Some(exec_root.to_string_lossy().into_owned()),
                base_commit: None,
            })
            .expect("双根建档 fixture 应成功");
    }
    let change_dir = resolve(&repo).changes_root.join("exec-root-active");
    fs::create_dir_all(&change_dir).expect("建 change 目录失败");
    let abs = |rel: &str| format!("{}/{}", exec_root.to_string_lossy().replace('\\', "/"), rel);
    write_summary(&change_dir, &[("app_js", "vite-plus", "packages/desktop")]);
    write_sub_report(
        &change_dir,
        "app_js",
        "packages/desktop",
        &format!(
            r#"{{"file":"{}","coverage":{{"lines":100.0}}}},{{"file":"{}","coverage":{{"lines":50.0}}}}"#,
            abs("src/a.ts"),
            abs("src/other.ts"),
        ),
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "id-exec-root-active".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");
    let files = &report.plans[0].files;
    let names: Vec<&str> = files.iter().map(|file| file.file.as_str()).collect();
    assert_eq!(
        names,
        vec!["src/a.ts", "src/other.ts"],
        "报告绝对路径经执行根前缀剥离归一到执行根相对 POSIX 串"
    );
    assert_eq!(files.len(), 2, "全量并集（不按编辑集收窄）");
    assert!(
        files
            .iter()
            .all(|file| file.module.as_deref() == Some("App.Desktop")),
        "归属按 exec_root 读模型（不按 root）：{files:?}"
    );
}

/// 正向（AC-1 / AC-2 · delta 场景「active change 同样全量并集」）：active change
/// （worktree 记录）+ 报告 10 个文件 + 真实 git 仓中本 change 编辑集只触及其中 2 个
/// （`src/f0.ts` / `src/f1.ts` 未提交改动）⇒ 返回 10 行全量并集（不按编辑集过滤），
/// 行键与路径排序不变，读取前后主仓 `.git/info/exclude` 字节不变。
#[test]
fn 测试报告_active全量并集_十行全出() {
    let env = Env::new("test-report-full-union");
    env.as_git_repo();
    let app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    for index in 0..10 {
        write_file(
            &repo.join("src").join(format!("f{index}.ts")),
            "export const v = 1;\n",
        );
    }
    git_run(&repo, &["add", "-A"]);
    git_run(&repo, &["commit", "-m", "baseline"]);
    write_file(&repo.join("src/f0.ts"), "export const v = 2;\n");
    write_file(&repo.join("src/f1.ts"), "export const v = 2;\n");

    {
        let store = store_of(&app, &env.root());
        seed_active(store.as_ref(), "full-union");
    }
    let change_dir = env.change_dir("full-union");
    let rows: Vec<String> = (0..10)
        .map(|index| format!(r#"{{"file":"src/f{index}.ts","coverage":{{"lines":100.0}}}}"#))
        .collect();
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(&change_dir, "rust", "src-tauri", &rows.join(","));

    let exclude_path = repo.join(".git/info/exclude");
    let baseline = fs::read(&exclude_path).expect("读 git 默认 exclude");
    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "full-union".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");
    let files = &report.plans[0].files;
    assert_eq!(files.len(), 10, "全量并集 10 行，零收窄");
    let names: Vec<&str> = files.iter().map(|file| file.file.as_str()).collect();
    let expected: Vec<String> = (0..10).map(|index| format!("src/f{index}.ts")).collect();
    assert_eq!(
        names,
        expected.iter().map(String::as_str).collect::<Vec<&str>>(),
        "并集按路径排序"
    );
    assert_eq!(
        baseline,
        fs::read(&exclude_path).expect("读 exclude"),
        "active 读路径零 git 写副作用（不调 change_edit_set）"
    );
}

/// 正向（AC-2）：主仓非 git 仓也能读报告（读路径不取编辑集，无降级分支）。
#[test]
fn 测试报告_非git仓也能读报告() {
    let env = Env::new("test-report-no-git");
    let app = app_with(&env);
    {
        let store = store_of(&app, &env.root());
        seed_active(store.as_ref(), "no-git");
    }
    // 不调 as_git_repo：主仓为普通目录
    let change_dir = env.change_dir("no-git");
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &change_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":50.0}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "no-git".to_owned(),
    )
    .expect("非 git 仓不报错")
    .expect("报告在位");
    assert_eq!(
        report.plans[0].files.len(),
        1,
        "报告行照常可见（读路径不依赖 vcs）"
    );
}

/// 正向（AC-2）：主仓为 git 仓但无任何提交（无基础提交）也能读报告 —— 读路径不取
/// 编辑集，无「基础提交缺席降级」分支。
#[test]
fn 测试报告_无基础提交也能读报告() {
    let env = Env::new("test-report-no-base-commit");
    let app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    git_run(&repo, &["init"]);
    {
        let store = store_of(&app, &env.root());
        seed_active(store.as_ref(), "no-base-commit");
    }
    let change_dir = env.change_dir("no-base-commit");
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &change_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":50.0}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "no-base-commit".to_owned(),
    )
    .expect("无基础提交不报错")
    .expect("报告在位");
    assert_eq!(
        report.plans[0].files.len(),
        1,
        "全量文件行照常可见（读路径不依赖基础提交）"
    );
}

/// 边界（AC-4 · delta 场景「架构模型不可读不隐藏文件」）：工作区无
/// `.dev-team/architecture/models/` ⇒ `module` 全 `None`，文件行全量保留。
#[test]
fn 测试报告_模型不可读时模块全None且文件行保留() {
    let env = Env::new("test-report-no-model");
    let app = app_with(&env);
    {
        let store = store_of(&app, &env.root());
        seed_active(store.as_ref(), "no-model");
    }
    let change_dir = env.change_dir("no-model");
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &change_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":100.0}},{"file":"src/b.ts","coverage":{"lines":50.0}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "no-model".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");
    let files = &report.plans[0].files;
    assert!(
        files.iter().all(|file| file.module.is_none()),
        "模型不可读 → module 全 None"
    );
    assert_eq!(files.len(), 2, "文件行全量保留（不隐藏文件）");
}

/// 边界（AC-4）：模型含非法 `kind`（`diagnostics` 非空）⇒ 归属停摆，`module` 全
/// `None`，文件行全量保留（不隐藏文件）。
#[test]
fn 测试报告_模型诊断非空时模块全None且文件行保留() {
    let env = Env::new("test-report-broken-model");
    let app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    write_file(
        &repo.join(".dev-team/architecture/models/Broken.toml"),
        "[element.\"App\"]\nkind = \"pakage\"\npath = [\"./src/\"]\nentry = \"none\"\n",
    );
    {
        let store = store_of(&app, &env.root());
        seed_active(store.as_ref(), "broken-model");
    }
    let change_dir = env.change_dir("broken-model");
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &change_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":100.0}},{"file":"src/b.ts","coverage":{"lines":50.0}}"#,
    );

    let report = get_change_test_report(
        app.state::<WorkspaceStores>(),
        env.root(),
        "broken-model".to_owned(),
    )
    .expect("读取应成功")
    .expect("报告在位");
    let files = &report.plans[0].files;
    assert!(
        files.iter().all(|file| file.module.is_none()),
        "模型诊断非空 → module 全 None"
    );
    assert_eq!(files.len(), 2, "文件行全量保留（不隐藏文件）");
}

/// 回归（私有装配面 `annotate_report`）：不调 `change_edit_set`（零 git 写副作用），
/// 归属回填经 `archi::dto::graph_view(anchor)` + `OwnerIndex` 照常。
#[test]
fn annotate_report_零编辑集副作用且归属回填照常() {
    let env = Env::new("test-report-annotate-report");
    env.as_git_repo();
    let _app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    let repo_text = repo.to_string_lossy().into_owned();
    write_file(&repo.join("src/a.ts"), "export const a = 1;\n");
    git_run(&repo, &["add", "-A"]);
    git_run(&repo, &["commit", "-m", "baseline"]);
    write_file(&repo.join("src/a.ts"), "export const a = 2;\n");
    write_file(
        &repo.join(".dev-team/architecture/models/App.toml"),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\nentry = \"none\"\n",
    );

    let change_dir = env.change_dir("annotate-report");
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &change_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":100.0}},{"file":"src/other.ts","coverage":{"lines":50.0}}"#,
    );
    let mut report = checks_runtime::report_view::read_change_test_report(&change_dir, Some(&repo))
        .expect("读取应成功")
        .expect("报告在位");

    let exclude_path = repo.join(".git/info/exclude");
    let before = fs::read(&exclude_path).expect("读 exclude");
    super::annotate_report(&mut report, &repo_text, Some(&repo));
    assert_eq!(
        before,
        fs::read(&exclude_path).expect("读 exclude"),
        "零 git 写副作用（不调 change_edit_set）"
    );
    assert_eq!(
        report.plans[0].files[0].module.as_deref(),
        Some("App"),
        "归属回填不变（graph_view + OwnerIndex）"
    );
    assert_eq!(
        report.plans[0].files.len(),
        2,
        "文件行全量保留（无编辑集过滤）"
    );
}

/// 修改（私有装配面 `annotate_report` 归档态）：`exec_root = None` 回落主仓根锚 ——
/// 零 `change_edit_set` 调用（exclude 字节不变），归属回填照常。
#[test]
fn annotate_report_归档态exec_root缺席回落主仓根锚() {
    let env = Env::new("test-report-annotate-archived");
    env.as_git_repo();
    let _app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    let repo_text = repo.to_string_lossy().into_owned();
    write_file(
        &repo.join(".dev-team/architecture/models/App.toml"),
        "[element.\"App\"]\nkind = \"package\"\npath = [\"./src/\"]\nentry = \"none\"\n",
    );

    let change_dir = env.change_dir("annotate-archived");
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &change_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":100.0}},{"file":"src/other.ts","coverage":{"lines":50.0}}"#,
    );
    let mut report = checks_runtime::report_view::read_change_test_report(&change_dir, None)
        .expect("读取应成功")
        .expect("报告在位");

    let exclude_path = repo.join(".git/info/exclude");
    let before = fs::read(&exclude_path).expect("读 exclude");
    super::annotate_report(&mut report, &repo_text, None);
    assert_eq!(
        before,
        fs::read(&exclude_path).expect("读 exclude"),
        "归档态零 git 写副作用（不调 change_edit_set）"
    );
    assert_eq!(
        report.plans[0].files[0].module.as_deref(),
        Some("App"),
        "exec_root 缺席 → 回落主仓根锚，归属照常"
    );
    assert_eq!(report.plans[0].files.len(), 2, "文件行全量保留");
}

/// 异常（AC-4 · 私有装配面 `annotate_report`）：模型不可读（`graph_view` 无元素）⇒
/// `OwnerIndex` 空 → 全 `module = None`；不 panic、不报错。
#[test]
fn annotate_report_模型不可读时全None且不报错() {
    let env = Env::new("test-report-annotate-no-model");
    let _app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    let repo_text = repo.to_string_lossy().into_owned();
    let change_dir = env.change_dir("annotate-no-model");
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &change_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":100.0}},{"file":"src/other.ts","coverage":{"lines":50.0}}"#,
    );
    let mut report = checks_runtime::report_view::read_change_test_report(&change_dir, None)
        .expect("读取应成功")
        .expect("报告在位");

    super::annotate_report(&mut report, &repo_text, None);
    assert!(
        report.plans[0]
            .files
            .iter()
            .all(|file| file.module.is_none()),
        "模型不可读 → module 全 None"
    );
    assert_eq!(report.plans[0].files.len(), 2, "文件行全量保留");
}

/// 异常（AC-4 · 私有装配面 `annotate_report`）：模型诊断非空（非法 `kind`）⇒
/// `OwnerIndex` 空 → 全 `module = None`；不 panic、不报错。
#[test]
fn annotate_report_模型诊断非空时全None且不报错() {
    let env = Env::new("test-report-annotate-broken-model");
    let _app = app_with(&env);
    let repo = env.ws_root.path().to_path_buf();
    let repo_text = repo.to_string_lossy().into_owned();
    write_file(
        &repo.join(".dev-team/architecture/models/Broken.toml"),
        "[element.\"App\"]\nkind = \"pakage\"\npath = [\"./src/\"]\nentry = \"none\"\n",
    );
    let change_dir = env.change_dir("annotate-broken-model");
    write_summary(&change_dir, &[("rust", "rust", "src-tauri")]);
    write_sub_report(
        &change_dir,
        "rust",
        "src-tauri",
        r#"{"file":"src/a.ts","coverage":{"lines":100.0}},{"file":"src/other.ts","coverage":{"lines":50.0}}"#,
    );
    let mut report = checks_runtime::report_view::read_change_test_report(&change_dir, None)
        .expect("读取应成功")
        .expect("报告在位");

    super::annotate_report(&mut report, &repo_text, None);
    assert!(
        report.plans[0]
            .files
            .iter()
            .all(|file| file.module.is_none()),
        "模型诊断非空 → module 全 None"
    );
    assert_eq!(report.plans[0].files.len(), 2, "文件行全量保留");
}
