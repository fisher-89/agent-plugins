use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use agent::{
    AgentDelta, AgentEvent, AgentEventKind, AgentMessageRole, AgentPermissionMode, AgentRunStatus,
};
use native_db::{Builder, Models};

use crate::model::{
    pack_checklist_item_key, StoreMetaRecord, CLI_TENANT_RETIRED, WORKSPACE_STORE_FORMAT_KEY,
    WORKSPACE_STORE_FORMAT_VERSION,
};
use crate::store::{workspace_db_file_name, GLOBAL_DB_FILE_NAME, WORKSPACES_DIR_NAME};
use crate::{
    AgentEngineKind, AgentInstanceRecord, AgentModelTiers, AgentProviderProtocol,
    AgentProviderRecord, AgentRunRecord, ChangeRecord, ExploreRecord, PhaseRecord,
    SessionConfigSnapshot, SessionRecord, Store, StoreError, WorkspaceRecord, WorkspaceStores,
};
use workflow::model::{ChecklistItem, Verdict};
use workflow::state::{
    ActivePhaseState, BacktrackCommand, ChangeStateRecord, ChangeStatus, PhaseLogCommand,
    PhaseStartState, StepCommand, StepKind,
};

// ---------------------------------------------------------------------------
// 装置：单库直接构造器用 Env（db 文件 + workspace 根）与 WorkspaceStores 用
// StoresEnv（数据根 + workspace 根），tempfile RAII 测试结束自动清理
// ---------------------------------------------------------------------------

/// db 文件 + workspace 根目录临时环境：tempfile RAII，测试结束自动清理。
struct Env {
    db_dir: tempfile::TempDir,
    ws_root: tempfile::TempDir,
}

impl Env {
    fn new(tag: &str) -> Self {
        let db_dir = tempfile::Builder::new()
            .prefix(&format!("store-test-{tag}-db-"))
            .tempdir()
            .expect("创建 db 临时目录失败");
        let ws_root = tempfile::Builder::new()
            .prefix(&format!("store-test-{tag}-ws-"))
            .tempdir()
            .expect("创建 workspace 临时目录失败");
        Self { db_dir, ws_root }
    }

    /// db 文件路径（tag 区分全局库 / workspace 库文件：同一文件不能双维度混开）。
    fn db_path(&self, tag: &str) -> PathBuf {
        self.db_dir.path().join(format!("{tag}.redb"))
    }

    /// 在 workspace 根下创建一个真实目录并返回路径（add 的入参目录）。
    fn ws(&self, name: &str) -> PathBuf {
        let dir = self.ws_root.path().join(name);
        fs::create_dir_all(&dir).expect("创建 workspace 目录失败");
        dir
    }
}

/// 数据根 + workspace 根目录临时环境（`WorkspaceStores` 数据根注入口径）。
struct StoresEnv {
    data_root: tempfile::TempDir,
    ws_root: tempfile::TempDir,
}

impl StoresEnv {
    fn new(tag: &str) -> Self {
        let data_root = tempfile::Builder::new()
            .prefix(&format!("store-test-{tag}-data-"))
            .tempdir()
            .expect("创建数据根临时目录失败");
        let ws_root = tempfile::Builder::new()
            .prefix(&format!("store-test-{tag}-root-"))
            .tempdir()
            .expect("创建 workspace 根临时目录失败");
        Self { data_root, ws_root }
    }

    /// 打开两级库注册表（数据根注入，零环境解析）。
    fn open(&self) -> WorkspaceStores {
        WorkspaceStores::open(self.data_root.path())
            .unwrap_or_else(|e| panic!("WorkspaceStores::open 应成功: {e}"))
    }

    /// `workspaces/` 子树根（workspace 库文件派生基准）。
    fn workspaces_dir(&self) -> PathBuf {
        self.data_root.path().join("workspaces")
    }

    /// 在 workspace 根下创建一个真实目录并返回路径（for_root 入参目录）。
    fn ws(&self, name: &str) -> PathBuf {
        let dir = self.ws_root.path().join(name);
        fs::create_dir_all(&dir).expect("创建 workspace 目录失败");
        dir
    }

    /// 目录路径转 for_root 入参串（canonical 口径由 for_root 前置归一）。
    fn root_of(&self, name: &str) -> String {
        self.ws(name).to_string_lossy().into_owned()
    }

    /// `workspaces/` 子树内的 db 文件名清单（排序稳定；子树未创建 = 空清单）。
    fn workspace_db_files(&self) -> Vec<String> {
        if !self.workspaces_dir().exists() {
            return Vec::new();
        }
        let mut names: Vec<String> = fs::read_dir(self.workspaces_dir())
            .expect("读取 workspaces 子树失败")
            .map(|entry| {
                entry
                    .expect("遍历目录项失败")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

fn open_global_ok(path: &Path) -> Store {
    Store::open_global(path).unwrap_or_else(|e| panic!("open_global 应成功: {e}"))
}

fn open_workspace_ok(path: &Path) -> Store {
    Store::open_workspace(path).unwrap_or_else(|e| panic!("open_workspace 应成功: {e}"))
}

fn add_ok(store: &Store, dir: &Path) -> WorkspaceRecord {
    store
        .add_workspace(dir)
        .unwrap_or_else(|e| panic!("add_workspace 应成功: {e}"))
}

// ---------------------------------------------------------------------------
// AC-1：双库布局——模型注册分组（两组静态注册无交叉）
// ---------------------------------------------------------------------------

#[test]
fn open_global列user维度五模型_open_workspace仅列workspace维度十三行() {
    let env = Env::new("registry-split");

    let global = open_global_ok(&env.db_path("global"));
    let global_models = global.list_models().unwrap();
    assert_eq!(
        global_models
            .iter()
            .map(|model| model.name.as_str())
            .collect::<Vec<_>>(),
        vec![
            "workspace",
            "agent_provider",
            "agent_instance",
            "notification",
            "notification_channel"
        ],
        "user 组静态注册恰 workspace 注册表 + agent 管理两模型 + 通知收件箱 + 通知渠道配置（空库计数 0 也列出）"
    );
    assert!(global_models.iter().all(|model| model.count == 0));
    drop(global);

    let ws = open_workspace_ok(&env.db_path("ws"));
    let ws_models = ws.list_models().unwrap();
    assert_eq!(
        ws_models
            .iter()
            .map(|model| model.name.as_str())
            .collect::<Vec<_>>(),
        vec![
            "agent_run", "session", "session_event", "explore", "change", "phase",
            "checklist_item", "step", "run", "run_node", "run_edge", "session_preamble",
            "workspace_default_agent"
        ],
        "workspace 组静态注册 8→13：轮统计行 / 会话 / 转录 / explore 四既有模型 + change 流程状态四模型 + run 执行图三模型 + 会话系统提示词快照 + workspace 默认 agent 选择（agent_event 退役出注册），两组无交叉"
    );
    assert!(ws_models.iter().all(|model| model.count == 0));
}

#[test]
fn 两级库open后经global操作注册表add与list落全局库() {
    let env = StoresEnv::new("global-registry");
    let stores = env.open();

    let record = add_ok(stores.global(), &env.ws("registered"));

    assert_eq!(
        stores.global().list_workspaces().unwrap(),
        vec![record],
        "add_workspace / list_workspaces 走全局库（user 维度注册表）"
    );
    assert!(
        env.data_root.path().join(GLOBAL_DB_FILE_NAME).exists(),
        "全局库文件落数据根 desktop-global.redb"
    );
    assert!(
        !env.workspaces_dir().exists(),
        "纯注册表操作不创建 workspace 库子树"
    );
}

#[test]
fn 跨维度模型名不可达_workspace库scan_workspace与全局库scan_agent_run均未知模型err() {
    let env = Env::new("cross-dimension");

    let ws = open_workspace_ok(&env.db_path("ws"));
    for name in ["workspace", "agent_provider", "agent_instance"] {
        let err = ws
            .scan(name, 0, 10)
            .expect_err("workspace 库 scan user 维度模型名应 Err（模型分组使混入在打开点不可能）");
        assert!(
            err.to_string().contains("未知模型"),
            "错误串含「未知模型」语境，实际: {err}"
        );
    }
    drop(ws);

    let global = open_global_ok(&env.db_path("global"));
    for name in [
        "agent_run",
        "agent_event",
        "explore",
        "change",
        "phase",
        "checklist_item",
        "step",
    ] {
        let err = global
            .scan(name, 0, 10)
            .expect_err("全局库 scan workspace 维度模型名应 Err");
        assert!(
            err.to_string().contains("未知模型"),
            "错误串含「未知模型」语境，实际: {err}"
        );
    }
}

#[test]
fn open_workspace空文件与父目录缺失建新库写标记_空库可list() {
    let env = Env::new("open-create");

    // open_global：父目录补齐 + 文件创建（全局库零格式探测——D5 全局库持衡）
    let global_path = env.db_dir.path().join("nested/global/test.redb");
    assert!(!global_path.exists());
    let global = open_global_ok(&global_path);
    assert!(global_path.exists(), "open_global 创建 db 文件");
    assert!(global_path.parent().unwrap().is_dir(), "父目录被创建");
    assert!(global.list_workspaces().unwrap().is_empty(), "空库可 list");
    drop(global);

    // open_workspace：父目录缺失 → 建新库 + 写格式标记（探测规则①分支）
    let ws_path = env.db_dir.path().join("nested/ws/test.redb");
    {
        let ws = open_workspace_ok(&ws_path);
        assert!(ws_path.exists(), "open_workspace 创建 db 文件");
        assert!(
            ws.list_sessions(None, None).unwrap().is_empty(),
            "空库可 list"
        );
        assert!(ws.list_explore_records("").unwrap().is_empty());
    } // 文件锁归还后方可裸读标记
    assert_eq!(
        read_workspace_format_marker(&ws_path),
        Some(3),
        "建新库即写标记 format_version == 3 就位"
    );

    // 空文件视同缺失（探测规则①另一形态）→ 建新库 + 写标记
    let blank_path = env.db_dir.path().join("blank.redb");
    fs::write(&blank_path, b"").expect("写空文件失败");
    assert_eq!(
        fs::metadata(&blank_path).expect("读空文件元数据失败").len(),
        0,
        "预置形态确为空文件"
    );
    {
        let blank = open_workspace_ok(&blank_path);
        assert!(
            blank.list_change_records().unwrap().is_empty(),
            "空文件按新库打开，空库可读"
        );
    }
    assert_eq!(
        read_workspace_format_marker(&blank_path),
        Some(3),
        "空文件视同缺失 → 建新库 + 写标记"
    );
}

#[test]
fn 父路径被同名普通文件占据时open_global返回db错误不panic() {
    let env = Env::new("open-blocked");
    let blocker = env.db_dir.path().join("blocker");
    fs::write(&blocker, "普通文件占位").expect("写占位文件失败");

    let result = Store::open_global(&blocker.join("test.redb"));

    let err = match result {
        Err(e) => e,
        Ok(_) => panic!("create_dir_all 无法建目录应失败"),
    };
    assert!(matches!(err, StoreError::Db(_)), "变体为 Db，实际: {err:?}");
    assert!(
        err.to_string().starts_with("db:"),
        "错误串以 db: 前缀，实际: {err}"
    );
}

#[test]
fn workspace库文件损坏时open_workspace返回err不静默降级为空库() {
    let env = Env::new("open-corrupt");
    let corrupt = env.db_path("ws");
    let garbage = "这不是一个合法的 db 数据库文件。".repeat(32);
    fs::write(&corrupt, garbage).expect("写损坏文件失败");

    let result = Store::open_workspace(&corrupt);

    let err = match result {
        Err(e) => e,
        Ok(_) => panic!("非合法 db 文件必须报错，不得静默降级为空库"),
    };
    assert!(
        err.to_string().starts_with("db:"),
        "错误串以 db: 前缀，实际: {err}"
    );
}

// ---------------------------------------------------------------------------
// AC-1/AC-3：workspace 库路径派生单点
// ---------------------------------------------------------------------------

#[test]
fn for_root派生的workspace库文件落workspaces子树且名为可读段加32位小写hex哈希() {
    let env = StoresEnv::new("derived-name");
    let stores = env.open();
    let root = env.root_of("alpha");

    stores.for_root(&root).expect("for_root 应成功");

    let files = env.workspace_db_files();
    assert_eq!(files.len(), 1, "workspaces/ 子树恰一个 db 文件");
    let name = &files[0];
    assert!(
        !name.contains('/') && !name.contains('\\') && !name.contains(':'),
        "派生文件名不含路径分隔符与盘符: {name}"
    );
    let stem = name
        .strip_suffix(".redb")
        .unwrap_or_else(|| panic!("文件名以 .redb 结尾: {name}"));
    let (readable, hash) = stem
        .rsplit_once('-')
        .unwrap_or_else(|| panic!("文件名形如 可读段-哈希: {name}"));
    assert_eq!(readable, "alpha", "可读段取 dir_name 末段");
    assert_eq!(hash.len(), 32, "哈希成分 32 位（SHA-256 前 16 字节 hex）");
    assert!(
        hash.chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
        "哈希为小写 hex: {hash}"
    );

    // 抗碰撞：异根必不同名
    let other = env.root_of("beta");
    stores.for_root(&other).expect("for_root 应成功");
    assert_eq!(env.workspace_db_files().len(), 2, "异根各自独立文件");
    assert_ne!(files[0], env.workspace_db_files()[1]);
}

#[test]
fn 同root跨两级库生命周期派生同一路径_重开后会话与explore完整可读() {
    let env = StoresEnv::new("reopen-same-path");
    let root = env.root_of("persist");

    let (session_id, explore, file_name) = {
        let stores = env.open();
        let store = stores.for_root(&root).expect("for_root 应成功");
        let session_id = seed_session(&store, "ses-persist-1");
        let explore = create_ok(&store, &root, "topic");
        assert_eq!(env.workspace_db_files().len(), 1);
        (session_id, explore, env.workspace_db_files()[0].clone())
    }; // 整个 WorkspaceStores（含缓存实例）随作用域释放，文件锁归还

    let stores = env.open();
    let store = stores.for_root(&root).expect("重开 for_root 应成功");
    assert_eq!(
        env.workspace_db_files(),
        vec![file_name],
        "同 root 跨重开派生同一路径（不产生第二文件）"
    );
    let summaries = store.list_sessions(None, None).unwrap();
    // 播种 1 行 + 建档预建空会话 1 行，两行重开后都在
    assert_eq!(
        summaries.len(),
        2,
        "先写入的会话与建档预建会话重开后完整可读"
    );
    assert!(
        summaries.iter().any(|s| s.row.id == session_id),
        "显式播种会话重开后可读"
    );
    assert_eq!(
        store.list_explore_records(&root).unwrap(),
        vec![explore],
        "先写入的 explore 记录重开后完整可读"
    );
}

/// db 文件名委托 foundation 身份段单点（design D6，行为零变化——同名回归）：
/// `workspace_db_file_name(root)` == `{foundation 身份段}.redb`（委托等值）；
/// 真实 `WorkspaceStores` 打开两 root → `workspaces/` 子树文件名与单点派生
/// 逐字一致、异根互异。清洗算法行为断言整体迁 foundation identity_test
///（行为平移零丢失——本文件原「可读段清洗」用例随单点下沉退役）。
#[test]
fn db文件名同名回归_委托foundation身份段等值() {
    for root in [
        "C:\\ws\\demo-alpha",
        "C:\\ws\\a-very-long-workspace-directory-name",
        "C:\\ws\\c:d*e?f\"g<h>i|j",
        "C:\\ws\\...",
    ] {
        assert_eq!(
            workspace_db_file_name(root),
            format!(
                "{}.redb",
                foundation::identity::workspace_identity_segment(root)
            ),
            "委托等值：db 文件名 = foundation 身份段 + .redb（{root}）"
        );
    }
    // 纯函数确定性：同根恒同名（委托面同式持恒）
    assert_eq!(
        workspace_db_file_name("C:\\ws\\demo-alpha"),
        workspace_db_file_name("C:\\ws\\demo-alpha"),
        "同根派生确定可复现"
    );

    // 文件面：真实 WorkspaceStores 打开两 root → 子树文件名与单点派生逐字
    // 一致、异根互异
    let env = StoresEnv::new("delegate-names");
    let stores = env.open();
    let alpha = env.root_of("alpha");
    let beta = env.root_of("beta");
    stores.for_root(&alpha).expect("for_root alpha 应成功");
    stores.for_root(&beta).expect("for_root beta 应成功");
    let files = env.workspace_db_files();
    assert_eq!(files.len(), 2, "异根各自独立文件");
    let expected_alpha = workspace_db_file_name(&alpha);
    assert!(
        files.contains(&expected_alpha),
        "子树文件名与单点派生逐字一致: {files:?} vs {expected_alpha}"
    );
    assert_ne!(expected_alpha, workspace_db_file_name(&beta), "异根互异");
}

#[test]
fn for_root对同一目录的等价书写派生同一文件并复用同一缓存实例() {
    let env = StoresEnv::new("normalize");
    let stores = env.open();
    let root = env.root_of("NormDir");
    let first = stores.for_root(&root).expect("for_root 应成功");

    // 大小写不同书写（Windows 盘上真实大小写归一）
    let flipped = Path::new(&root)
        .with_file_name("nORMdIR")
        .to_string_lossy()
        .into_owned();
    let second = stores.for_root(&flipped).expect("等价书写 for_root 应成功");
    assert!(
        Arc::ptr_eq(&first, &second),
        "大小写不同书写经前置归一命中同一缓存实例"
    );

    // 尾分隔符书写
    let trailing = format!("{root}\\");
    let third = stores
        .for_root(&trailing)
        .expect("尾分隔符 for_root 应成功");
    assert!(Arc::ptr_eq(&first, &third), "尾分隔符归一同键");

    // 正反斜杠混写
    let forward = root.replace('\\', "/");
    let fourth = stores.for_root(&forward).expect("正斜杠 for_root 应成功");
    assert!(Arc::ptr_eq(&first, &fourth), "正反斜杠混写归一同键");

    assert_eq!(
        env.workspace_db_files().len(),
        1,
        "等价书写不产生第二个 db 文件（派生同一路径）"
    );
}

// ---------------------------------------------------------------------------
// AC-3：进程内单开与复用
// ---------------------------------------------------------------------------

#[test]
fn 同root连续两次for_root返回同一共享实例且可连续读写() {
    let env = StoresEnv::new("cache-reuse");
    let stores = env.open();
    let root = env.root_of("reuse");

    let first = stores.for_root(&root).expect("首次 for_root 应成功");
    let second = stores.for_root(&root).expect("二次 for_root 应成功");

    assert!(
        Arc::ptr_eq(&first, &second),
        "同 root 返回同一共享实例（不二次打开文件、无 redb 锁冲突）"
    );
    // 同一实例可连续读写
    let session_id = seed_session(&first, "ses-reuse");
    let summaries = second.list_sessions(None, None).unwrap();
    assert_eq!(summaries.len(), 1, "经同一实例的写入对二次解析立即可见");
    assert_eq!(summaries[0].row.id, session_id);
}

#[test]
fn 不同root各自独立实例_写入互不可见_文件各自独立() {
    let env = StoresEnv::new("independent");
    let stores = env.open();
    let root_a = env.root_of("alpha");
    let root_b = env.root_of("beta");

    let store_a = stores.for_root(&root_a).expect("A for_root 应成功");
    let store_b = stores.for_root(&root_b).expect("B for_root 应成功");

    assert!(!Arc::ptr_eq(&store_a, &store_b), "不同 root 各自独立实例");
    seed_session(&store_a, "ses-only-a");
    assert!(
        store_b.list_sessions(None, None).unwrap().is_empty(),
        "A 的写入对 B 不可见"
    );
    seed_session(&store_b, "ses-only-b");
    let ids_a: Vec<String> = store_a
        .list_sessions(None, None)
        .unwrap()
        .iter()
        .map(|summary| summary.row.id.clone())
        .collect();
    assert_eq!(ids_a, vec!["ses-only-a"], "A 库清单不含 B 的会话");
    assert_eq!(env.workspace_db_files().len(), 2, "两 root 文件各自独立");
}

#[test]
fn for_root派生路径上文件损坏时返回err不静默降级为空库() {
    let env = StoresEnv::new("for-root-corrupt");
    let root = env.root_of("victim");
    {
        let stores = env.open();
        stores.for_root(&root).expect("首次 for_root 应成功");
    } // 文件锁归还
    let corrupt = env
        .workspaces_dir()
        .join(env.workspace_db_files()[0].as_str());
    fs::write(&corrupt, "损坏的字节序列，不是合法 redb 文件。".repeat(16)).expect("写损坏文件失败");

    let stores = env.open();
    let result = stores.for_root(&root);

    let err = match result {
        Err(e) => e,
        Ok(_) => panic!("坏文件使用时必须暴露，不静默降级为空库"),
    };
    assert!(
        err.to_string().starts_with("db:"),
        "错误串以 db: 前缀，实际: {err}"
    );
}

// ---------------------------------------------------------------------------
// AC-2：注册表 → workspace 库分流写入（组合：WorkspaceStores 为两库入口）
// ---------------------------------------------------------------------------

#[test]
fn 组合链open注册后for_root落库会话与explore且全局库无混入() {
    let env = StoresEnv::new("ac2-split");
    let stores = env.open();

    // 组合链：WorkspaceStores::open → global 注册 → for_root 写入
    let record = add_ok(stores.global(), &env.ws("split"));
    let root = record.root.clone();
    let store = stores.for_root(&root).expect("for_root 应成功");
    let session_id = seed_session(&store, "ses-split-1");
    let explore = create_ok(&store, &root, "split-topic");

    // 全局库 user 维度模型行（注册面），注册表计数与注册记录数一致、两新管理
    // 模型计数 0 也列出
    let global_models = stores.global().list_models().unwrap();
    assert_eq!(
        global_models
            .iter()
            .map(|model| (model.name.as_str(), model.count))
            .collect::<Vec<_>>(),
        vec![
            ("workspace", 1),
            ("agent_provider", 0),
            ("agent_instance", 0),
            ("notification", 0),
            ("notification_channel", 0)
        ],
        "全局库仅 user 维度模型行（五模型组）"
    );
    // workspace 库含会话 / explore 行，注册表记录不混入
    let ws_models = store.list_models().unwrap();
    assert_eq!(
        ws_models
            .iter()
            .map(|model| (model.name.as_str(), model.count))
            .collect::<Vec<_>>(),
        vec![
            ("agent_run", 0),
            ("session", 2),
            ("session_event", 0),
            ("explore", 1),
            ("change", 0),
            ("phase", 0),
            ("checklist_item", 0),
            ("step", 0),
            ("run", 0),
            ("run_node", 0),
            ("run_edge", 0),
            ("session_preamble", 0),
            ("workspace_default_agent", 0)
        ],
        "workspace 库十三模型组：按会话域布局写入 session / explore（建档预建空会话 +1），change 流程状态四模型 / run 执行图三模型 / 会话系统提示词快照 / workspace 默认 agent 选择计数 0 也列出，无注册表混入"
    );
    assert_eq!(
        stores.global().list_workspaces().unwrap(),
        vec![record],
        "全局库清单仅注册记录（会话 / explore 不在注册表）"
    );
    // 组合链写入各自完整可读（播种 1 行 + 建档预建空会话 1 行）
    let summaries = store.list_sessions(None, None).unwrap();
    assert_eq!(
        summaries.len(),
        2,
        "会话落 workspace 库（含建档预建空会话）"
    );
    assert!(
        summaries.iter().any(|summary| summary.row.id == session_id),
        "显式播种会话可读"
    );
    assert_eq!(
        store.list_explore_records(&root).unwrap(),
        vec![explore],
        "explore 落 workspace 库"
    );
}

#[test]
fn 两workspace各自for_root同会话id并行写入互不串库() {
    let env = StoresEnv::new("ac2-parallel");
    let stores = env.open();
    let rec_a = add_ok(stores.global(), &env.ws("para-a"));
    let rec_b = add_ok(stores.global(), &env.ws("para-b"));
    let store_a = stores.for_root(&rec_a.root).expect("A for_root 应成功");
    let store_b = stores.for_root(&rec_b.root).expect("B for_root 应成功");

    // 两库各自独立：同 id 会话并行（库域内隔离，跨 workspace 不假定全局唯一）
    seed_session(&store_a, "ses-parallel");
    seed_session(&store_b, "ses-parallel");
    let explore_a = create_ok(&store_a, &rec_a.root, "same-topic");
    let explore_b = create_ok(&store_b, &rec_b.root, "same-topic");

    // A 库清单与 scan 不含 B 的任何记录（每库 = 显式播种 1 行 + 建档预建空会话 1 行）
    let ids_a: Vec<String> = store_a
        .list_sessions(None, None)
        .unwrap()
        .iter()
        .map(|summary| summary.row.id.clone())
        .collect();
    assert_eq!(ids_a.len(), 2, "A 库会话清单恰两行（播种 + 建档预建）");
    assert!(
        ids_a.contains(&"ses-parallel".to_owned()),
        "A 库含显式播种会话"
    );
    let mut keys_a: Vec<String> = store_a
        .scan("session", 0, 10)
        .unwrap()
        .records
        .iter()
        .map(|envelope| {
            envelope
                .key
                .as_str()
                .expect("session key 为会话 id 字符串")
                .to_owned()
        })
        .collect();
    keys_a.sort();
    let mut ids_sorted = ids_a.clone();
    ids_sorted.sort();
    assert_eq!(keys_a, ids_sorted, "A 库 scan 与清单同集（序不同不作契约）");
    assert_eq!(
        store_a.list_explore_records(&rec_a.root).unwrap(),
        vec![explore_a],
        "A 库 explore 清单不含 B 的记录"
    );
    assert_eq!(
        store_b.list_explore_records(&rec_b.root).unwrap(),
        vec![explore_b],
        "B 库同名记录互不冲突"
    );
    assert_eq!(env.workspace_db_files().len(), 2, "两库文件各自独立");
}

/// 预置旧布局单库文件（`desktop-store.redb`，注册表 + explore 各写一条记录）：
/// 新代码已无单库打开入口，直接以 native_db 裸构造写盘（不经 `Store`），模拟
/// 零迁移语义中的「旧布局残留」。返回写入后的文件字节。
fn preset_old_layout_db(path: &Path, ws_root_key: &str) -> Vec<u8> {
    let mut models = Models::new();
    models
        .define::<WorkspaceRecord>()
        .expect("定义 WorkspaceRecord 失败");
    models
        .define::<ExploreRecord>()
        .expect("定义 ExploreRecord 失败");
    {
        let db = Builder::new()
            .create(&models, path)
            .expect("预置旧布局库失败");
        let rw = db.rw_transaction().expect("开启写事务失败");
        rw.insert(WorkspaceRecord::from_root(ws_root_key, 1000))
            .expect("写入 workspace 记录失败");
        rw.insert(ExploreRecord::new(ws_root_key, "旧档案", 1200))
            .expect("写入 explore 记录失败");
        rw.commit().expect("提交预置事务失败");
    }
    fs::read(path).expect("读取旧布局文件失败")
}

#[test]
fn 预置旧布局单库文件后新布局冷启动照常成功且旧文件保持原样() {
    let env = StoresEnv::new("cold-start");
    let old_path = env.data_root.path().join("desktop-store.redb");
    // 旧库内注册的 workspace root（新布局不得读取该记录）
    let legacy_root = env.root_of("legacy");
    let old_bytes = preset_old_layout_db(&old_path, &legacy_root);

    let stores = env.open();

    // 新布局启动照常成功：全局库从空开始（旧注册记录不读入）
    assert!(
        stores.global().list_workspaces().unwrap().is_empty(),
        "旧布局注册表不读入新全局库"
    );
    // workspace 库从空开始按新布局写入（会话域新库写入照常）
    let store = stores.for_root(&legacy_root).expect("for_root 应成功");
    let session_id = seed_session(&store, "ses-fresh-1");
    assert_eq!(session_id, "ses-fresh-1", "新库写入照常");
    let explore = create_ok(&store, &legacy_root, "fresh");
    assert_eq!(explore.id, 1, "新库 explore id 从 1 起（不接续旧库 id 域）");

    // 旧文件不读、不改名、不删除：文件名与字节保持原样
    assert!(old_path.exists(), "旧布局文件不被删除");
    assert_eq!(
        old_path.file_name().unwrap().to_string_lossy(),
        "desktop-store.redb",
        "不改名"
    );
    assert_eq!(
        fs::read(&old_path).expect("读取旧布局文件失败"),
        old_bytes,
        "旧文件字节保持原样"
    );
    assert_eq!(
        env.workspace_db_files().len(),
        1,
        "workspace 库按新布局落 workspaces/ 子树"
    );
}

#[test]
fn 全局库文件损坏时两级库open返回err不静默降级() {
    let env = StoresEnv::new("global-corrupt");
    let global_path = env.data_root.path().join(GLOBAL_DB_FILE_NAME);
    let garbage = "全局库损坏字节序列。".repeat(64);
    fs::write(&global_path, garbage).expect("写损坏全局库失败");

    let result = WorkspaceStores::open(env.data_root.path());

    let err = match result {
        Err(e) => e,
        Ok(_) => panic!("全局库打不开必须 Err（setup fail fast 口径）"),
    };
    assert!(
        err.to_string().starts_with("db:"),
        "错误串以 db: 前缀，实际: {err}"
    );
    assert!(
        !fs::read(&global_path).expect("读取损坏文件失败").is_empty(),
        "fail fast 不破坏现场文件"
    );
}

// ---------------------------------------------------------------------------
// Store::add_workspace（全局库注册表存量回归）
// ---------------------------------------------------------------------------

#[test]
fn add新目录返回canonical完整路径name为目录名末段() {
    let env = Env::new("add-basic");
    let store = open_global_ok(&env.db_path("global"));
    let dir = env.ws("alpha");

    let record = add_ok(&store, &dir);

    assert_eq!(
        record.root,
        dunce::canonicalize(&dir)
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        "root 为 canonical 完整路径"
    );
    assert_eq!(record.name, "alpha", "name 为目录名最后一段");
    assert_eq!(store.list_workspaces().unwrap(), vec![record]);
}

#[test]
fn add大小写不同的等价路径仅一条且原记录原样返回保留首添added_at() {
    let env = Env::new("case-dedup");
    let store = open_global_ok(&env.db_path("global"));
    let dir = env.ws("DedupMe");
    let first = add_ok(&store, &dir);

    // 同一目录、大小写不同的书写形态（Windows 盘上真实大小写归一）
    let flipped = Path::new(&first.root).with_file_name("dEDUPmE");
    let second = add_ok(&store, &flipped);

    assert_eq!(
        second, first,
        "等价路径去重为同一 canonical key，原记录原样返回"
    );
    let list = store.list_workspaces().unwrap();
    assert_eq!(list.len(), 1, "清单仅一条记录");
    assert_eq!(list[0].added_at, first.added_at, "added_at 保留首添值");
}

#[test]
fn add尾分隔符与正反斜杠混写路径与已存key去重为一条() {
    let env = Env::new("slash-dedup");
    let store = open_global_ok(&env.db_path("global"));
    let dir = env.ws("SlashDir");
    let first = add_ok(&store, &dir);

    let trailing = format!("{}\\", first.root);
    let second = add_ok(&store, Path::new(&trailing));
    assert_eq!(second.root, first.root, "尾分隔符书写差异去重");

    let forward = first.root.replace('\\', "/");
    let third = add_ok(&store, Path::new(&forward));
    assert_eq!(third.root, first.root, "正反斜杠混写去重");

    assert_eq!(store.list_workspaces().unwrap().len(), 1, "清单仅一条记录");
}

#[test]
fn add目录名含空格中文emoji的路径name提取正确且记录往返无损() {
    let env = Env::new("unicode");
    let store = open_global_ok(&env.db_path("global"));
    let dir = env.ws("my 项目 📁");

    let record = add_ok(&store, &dir);

    assert_eq!(record.name, "my 项目 📁", "name 提取正确");
    assert_eq!(
        record.root,
        dunce::canonicalize(&dir)
            .unwrap()
            .to_string_lossy()
            .into_owned()
    );
    // 记录经模型编解码落库：读回与返回记录逐字段相等（往返无损）
    assert_eq!(store.list_workspaces().unwrap(), vec![record]);
}

#[test]
fn add不存在的目录返回canonicalize错误() {
    let env = Env::new("add-missing");
    let store = open_global_ok(&env.db_path("global"));
    let missing = env.ws_root.path().join("no-such-dir");

    let err = store
        .add_workspace(&missing)
        .expect_err("不存在的目录应失败");

    assert!(
        matches!(err, StoreError::Canonicalize(_)),
        "变体为 Canonicalize，实际: {err:?}"
    );
    assert!(
        err.to_string().starts_with("canonicalize:"),
        "错误串以 canonicalize: 前缀，实际: {err}"
    );
}

#[test]
fn add空路径返回canonicalize错误不panic() {
    let env = Env::new("add-empty");
    let store = open_global_ok(&env.db_path("global"));

    let err = store
        .add_workspace(Path::new(""))
        .expect_err("空路径应失败");

    assert!(
        err.to_string().starts_with("canonicalize:"),
        "错误串以 canonicalize: 前缀，实际: {err}"
    );
    assert!(
        store.list_workspaces().unwrap().is_empty(),
        "失败不产生记录"
    );
}

// ---------------------------------------------------------------------------
// Store::list_workspaces
// ---------------------------------------------------------------------------

#[test]
fn list按canonical_root字典序升序与添加顺序无关() {
    let env = Env::new("ordering");
    let store = open_global_ok(&env.db_path("global"));
    // 刻意乱序 add：默认序不随添加（或打开）时间变化
    let rec_gamma = add_ok(&store, &env.ws("gamma"));
    let rec_alpha = add_ok(&store, &env.ws("alpha"));
    let rec_beta = add_ok(&store, &env.ws("beta"));

    let roots: Vec<String> = store
        .list_workspaces()
        .unwrap()
        .into_iter()
        .map(|r| r.root)
        .collect();

    assert_eq!(
        roots,
        vec![rec_alpha.root, rec_beta.root, rec_gamma.root],
        "表主键（canonical root）自然序升序，与添加顺序无关"
    );
}

#[test]
fn list顺序确定可复现不因读写抖动() {
    let env = Env::new("stable-order");
    let store = open_global_ok(&env.db_path("global"));
    let rec_a = add_ok(&store, &env.ws("zzz-last"));
    let rec_b = add_ok(&store, &env.ws("aaa-first"));

    let first = store.list_workspaces().unwrap();
    let second = store.list_workspaces().unwrap();
    assert_eq!(first, second, "两次 list 顺序确定可复现");
    assert_eq!(
        first.iter().map(|r| r.root.clone()).collect::<Vec<_>>(),
        vec![rec_b.root, rec_a.root],
        "主键自然序稳定，先添的 zzz 不因晚读而置顶"
    );
}

#[test]
fn 空库list返回空向量不报错() {
    let env = Env::new("list-empty");
    let store = open_global_ok(&env.db_path("global"));

    assert!(store.list_workspaces().unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// Store::remove_workspace
// ---------------------------------------------------------------------------

#[test]
fn remove已存在key返回true且list不再含该项() {
    let env = Env::new("remove-hit");
    let store = open_global_ok(&env.db_path("global"));
    let record = add_ok(&store, &env.ws("alpha"));

    let hit = store.remove_workspace(Path::new(&record.root)).unwrap();

    assert!(hit);
    assert!(
        store.list_workspaces().unwrap().is_empty(),
        "list 不再含该项"
    );
}

#[test]
fn remove未注册路径返回false且库内容不变() {
    let env = Env::new("remove-miss");
    let store = open_global_ok(&env.db_path("global"));
    let record = add_ok(&store, &env.ws("registered"));
    let ghost = env.ws("ghost");

    let hit = store.remove_workspace(&ghost).unwrap();

    assert!(!hit, "未注册路径 remove 幂等 miss");
    assert_eq!(store.list_workspaces().unwrap(), vec![record], "库内容不变");
}

#[test]
fn remove大小写不同等价路径命中删除同一条无孤儿条目() {
    let env = Env::new("remove-case");
    let store = open_global_ok(&env.db_path("global"));
    let record = add_ok(&store, &env.ws("CaseKey"));

    let flipped = Path::new(&record.root).with_file_name("cASEkEY");
    let hit = store.remove_workspace(&flipped).unwrap();

    assert!(hit, "等价路径命中同一条");
    assert!(store.list_workspaces().unwrap().is_empty(), "无孤儿条目");
}

#[test]
fn remove目录消失后回退匹配命中删除() {
    let env = Env::new("remove-vanish");
    let store = open_global_ok(&env.db_path("global"));
    let dir = env.ws("gone");
    let record = add_ok(&store, &dir);
    fs::remove_dir_all(&dir).expect("删除目录失败");

    let hit = store.remove_workspace(Path::new(&record.root)).unwrap();

    assert!(hit, "残留清单项可被清理（D1 用户救济路径）");
    assert!(store.list_workspaces().unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// StoreError 与全链路
// ---------------------------------------------------------------------------

#[test]
fn store_error两变体display携带db与canonicalize前缀() {
    let db = StoreError::Db("打开失败".to_string());
    let canonicalize = StoreError::Canonicalize("无效路径".to_string());

    assert_eq!(db.to_string(), "db: 打开失败");
    assert_eq!(canonicalize.to_string(), "canonicalize: 无效路径");
}

#[test]
fn 全链路add_list_remove后重开同一db文件清单状态与各操作返回一致() {
    let env = Env::new("full-cycle");
    let global_path = env.db_path("global");
    let (rec_a_root, snapshot) = {
        let store = open_global_ok(&global_path);
        let rec_a = add_ok(&store, &env.ws("alpha"));
        let rec_b = add_ok(&store, &env.ws("beta"));
        let list = store.list_workspaces().unwrap();
        let roots: Vec<String> = list.iter().map(|r| r.root.clone()).collect();
        assert_eq!(
            roots,
            vec![rec_a.root.clone(), rec_b.root],
            "默认序：alpha 字典序在前，与添加顺序无关（此处恰同序）"
        );
        (rec_a.root, list)
    };

    // drop 并重开同一 db 文件：清单状态与操作序列的最终状态一致
    let reopened = open_global_ok(&global_path);
    let after_reopen = reopened.list_workspaces().unwrap();
    assert_eq!(after_reopen, snapshot);

    // 再经一次 remove + 重开：删除同样持久化，仅剩 beta
    assert!(reopened.remove_workspace(Path::new(&rec_a_root)).unwrap());
    drop(reopened);
    let again = open_global_ok(&global_path);
    let remaining = again.list_workspaces().unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].root, snapshot[1].root);
}

// ---------------------------------------------------------------------------
// agent 会话域（workspace 库）：create_session / find_session /
// begin_agent_turn / append_session_events / finish_agent_turn /
// bind_session_remote / list_sessions / list_session_events /
// reconcile_session_stats（write-through + 聚合现算 + 对账重导）。run 域旧
// API（begin_agent_run / list_agent_runs / restore_run_chain 等）随会话一等
// 公民退役，残留引用即编译失败。
// ---------------------------------------------------------------------------

/// 会话行 fixture（id 由调用方给定；时间戳显式注入，与钟面无关）。
fn session_record(id: &str, source: &str, source_ref: Option<&str>) -> SessionRecord {
    SessionRecord {
        id: id.to_owned(),
        engine_session_id: None,
        config_snapshot: SessionConfigSnapshot {
            engine: AgentEngineKind::Sdk,
            agent_instance_id: None,
            model: Some("m-high".to_owned()),
            permission_mode: AgentPermissionMode::BypassPermissions,
        },
        source: source.to_owned(),
        source_ref: source_ref.map(str::to_owned),
        created_at: 1727000000000,
        updated_at: 1727000000000,
    }
}

/// 落一份会话行并返回 id。
fn seed_session(store: &Store, id: &str) -> String {
    store
        .create_session(&session_record(id, "debug", None))
        .unwrap_or_else(|e| panic!("create_session 应成功: {e}"));
    id.to_owned()
}

/// 轮行终态收口入参壳（session_id / started_at 由 store 沿用存量行）。
fn finish_shell(
    turn_id: i64,
    status: AgentRunStatus,
    finished_at: Option<i64>,
    num_turns: Option<u64>,
    duration_ms: Option<u64>,
    cost_usd: Option<f64>,
) -> AgentRunRecord {
    AgentRunRecord {
        id: turn_id,
        session_id: None,
        status,
        started_at: 0,
        finished_at,
        num_turns,
        cost_usd,
        duration_ms,
        error: None,
    }
}

#[test]
fn create_session落库后find_session主键直查逐字段相等且跨workspace库隔离() {
    let env = StoresEnv::new("session-crud");
    let stores = env.open();
    let root_a = env.root_of("alpha");
    let root_b = env.root_of("beta");
    let store_a = stores.for_root(&root_a).expect("A for_root 应成功");
    let store_b = stores.for_root(&root_b).expect("B for_root 应成功");

    let record = session_record("ses-crud-1", "debug", None);
    let created = store_a.create_session(&record).expect("create 应成功");
    assert_eq!(created, record, "create 返回落库记录本体");

    assert_eq!(
        store_a.find_session("ses-crud-1").unwrap(),
        Some(record),
        "主键直查逐字段相等"
    );
    assert!(
        store_b.find_session("ses-crud-1").unwrap().is_none(),
        "跨 workspace 库隔离（for_root 双库各开各库）"
    );
}

#[test]
fn create_session同id重复创建返回err不产半行() {
    let env = Env::new("session-dup");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-dup-1");

    let result = store.create_session(&session_record("ses-dup-1", "debug", None));
    assert!(result.is_err(), "同 id 重复创建必须 Err（写事务原子性）");
    assert_eq!(
        store
            .list_sessions(None, None)
            .unwrap()
            .iter()
            .filter(|summary| summary.row.id == "ses-dup-1")
            .count(),
        1,
        "不产半行（恰一行）"
    );
}

#[test]
fn find_session不存在id返回ok_none() {
    let env = Env::new("session-find-miss");
    let store = open_workspace_ok(&env.db_path("ws"));

    assert_eq!(
        store.find_session("ses-404").unwrap(),
        None,
        "Ok(None)（Continue 校验消费形态）"
    );
}

#[test]
fn begin_agent_turn同session连续三轮max加1递增且running初值挂core会话() {
    let env = Env::new("turn-begin");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-turns");

    let first = store
        .begin_agent_turn("ses-turns", 1727000000000)
        .expect("begin 应成功");
    let second = store
        .begin_agent_turn("ses-turns", 1727000001000)
        .expect("begin 应成功");
    let third = store
        .begin_agent_turn("ses-turns", 1727000002000)
        .expect("begin 应成功");

    // 轮 id max+1 递增、running 初值、session_id 挂 core 会话（AC-2 键位半边）
    for (record, expected_id) in [(&first, 1), (&second, 2), (&third, 3)] {
        assert_eq!(record.id, expected_id, "写事务内 max+1 分配");
        assert_eq!(record.status, AgentRunStatus::Running, "running 初值");
        assert_eq!(
            record.session_id.as_deref(),
            Some("ses-turns"),
            "session_id 挂 core 会话"
        );
        assert_eq!(record.started_at, 1727000000000 + (expected_id - 1) * 1000);
        assert_eq!(record.finished_at, None);
    }
}

#[test]
fn begin_agent_turn跨session轮序独立分配互不串号() {
    let env = Env::new("turn-cross-session");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-x");
    seed_session(&store, "ses-y");

    let x1 = store.begin_agent_turn("ses-x", 100).expect("begin 应成功");
    let y1 = store.begin_agent_turn("ses-y", 200).expect("begin 应成功");
    let x2 = store.begin_agent_turn("ses-x", 300).expect("begin 应成功");

    assert_eq!((x1.id, y1.id, x2.id), (1, 2, 3), "全局轮 id 独立自增");
    // 按 session 圈定互不串号：x 恰 {1, 3}、y 恰 {2}
    let summaries = store.list_sessions(None, None).unwrap();
    let turns_of = |id: &str| {
        summaries
            .iter()
            .find(|summary| summary.row.id == id)
            .expect("会话在场")
            .turns
            .iter()
            .map(|turn| turn.turn_id)
            .collect::<Vec<_>>()
    };
    assert_eq!(turns_of("ses-x"), vec![1, 3], "x 轮序（发起序）");
    assert_eq!(turns_of("ses-y"), vec![2]);
}

#[test]
fn append_session_events批量密封追加后重放seq升序逐字段保真() {
    let env = Env::new("append-session");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-ape");
    let seeded = vec![
        stamped(0, run_started_kind()),
        stamped(1, message_kind(AgentMessageRole::Assistant)),
        stamped(2, system_notice_kind("api_retry")),
        stamped(3, turn_done_kind(false)),
        stamped(4, raw_kind("mystery-tag")),
    ];

    store
        .append_session_events("ses-ape", &seeded)
        .unwrap_or_else(|e| panic!("批量追加应成功: {e}"));

    let replayed = store.list_session_events("ses-ape").unwrap();
    assert_eq!(
        replayed, seeded,
        "类型化批量落库后重放逐字段保真（含 Raw 逃生舱）——AC-2 落库半边 / AC-6"
    );
    let seqs: Vec<u64> = replayed.iter().map(|event| event.seq).collect();
    assert_eq!(seqs, vec![0, 1, 2, 3, 4], "重放 seq 升序");
}

#[test]
fn append_session_events混入delta的批次ok且delta零记录() {
    let env = Env::new("append-delta");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-delta");
    let batch = vec![
        stamped(0, message_kind(AgentMessageRole::Assistant)),
        stamped(1, delta_kind()),
        stamped(2, turn_done_kind(false)),
    ];

    store
        .append_session_events("ses-delta", &batch)
        .expect("混入 delta 批次返回 Ok（防御性忽略）");

    let replayed = store.list_session_events("ses-delta").unwrap();
    assert_eq!(
        replayed.len(),
        2,
        "store 中不存在任何 delta 记录（AC-2 断言半边）"
    );
    assert!(replayed.iter().all(|event| event.kind.is_sealed()));
}

#[test]
fn append_session_events空批次ok无副作用() {
    let env = Env::new("append-empty-batch");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-empty-batch");

    store
        .append_session_events("ses-empty-batch", &[])
        .expect("空批次 Ok");

    assert!(
        store
            .list_session_events("ses-empty-batch")
            .unwrap()
            .is_empty(),
        "空批次无副作用"
    );
}

#[test]
fn next_session_seq续排基点为最大seq加1_无行回0_跨会话隔离() {
    let env = Env::new("next-seq");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-a");
    seed_session(&store, "ses-b");

    // 无行回 0（新会话首轮基点）
    assert_eq!(
        store.next_session_seq("ses-a").expect("空会话基点应成功"),
        0
    );

    // 首轮落 0/2（seq 1 为 delta 占位空洞，store 永不见）；基点 = 最大密封 seq + 1
    store
        .append_session_events(
            "ses-a",
            &[
                stamped(0, message_kind(AgentMessageRole::Assistant)),
                stamped(2, turn_done_kind(false)),
            ],
        )
        .unwrap_or_else(|e| panic!("首轮追加应成功: {e}"));
    assert_eq!(
        store.next_session_seq("ses-a").expect("基点应成功"),
        3,
        "基点 = 库内最大密封 seq + 1（delta 空洞不抬基点——store 只见密封）"
    );

    // 次轮自基点续排：同会话第二批落库不撞（会话, seq）主键
    //（轮级归零复用 0 起_seq 曾报 Duplicate key 致反馈修复边必死）
    store
        .append_session_events(
            "ses-a",
            &[
                stamped(3, message_kind(AgentMessageRole::Assistant)),
                stamped(4, turn_done_kind(false)),
            ],
        )
        .unwrap_or_else(|e| panic!("次轮续排追加应成功: {e}"));

    let seqs: Vec<u64> = store
        .list_session_events("ses-a")
        .unwrap()
        .iter()
        .map(|event| event.seq)
        .collect();
    assert_eq!(seqs, vec![0, 2, 3, 4], "两轮转录 seq 升序零重号");

    // 跨会话隔离：B 无行仍 0
    assert_eq!(
        store.next_session_seq("ses-b").expect("跨会话基点应成功"),
        0
    );
}

#[test]
fn finish_agent_turn终态整行替换且id与started_at不变() {
    let env = Env::new("turn-finish");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-finish");
    let running = store
        .begin_agent_turn("ses-finish", 1727000000000)
        .expect("begin 应成功");

    store
        .finish_agent_turn(
            running.id,
            &finish_shell(
                running.id,
                AgentRunStatus::Completed,
                Some(1727000001000),
                Some(4),
                Some(999),
                Some(0.5),
            ),
        )
        .unwrap_or_else(|e| panic!("finish 应成功: {e}"));

    let summaries = store.list_sessions(None, None).unwrap();
    assert_eq!(summaries.len(), 1);
    let turn = &summaries[0].turns[0];
    assert_eq!(turn.status, AgentRunStatus::Completed, "终态整行替换");
    assert_eq!(turn.finished_at, Some(1727000001000));
    assert_eq!(turn.num_turns, Some(4));
    assert_eq!(turn.cost_usd, Some(0.5));
    assert_eq!(turn.duration_ms, Some(999));
    // id 与 started_at 不变（沿用存量行）
    assert_eq!(turn.turn_id, running.id);
    assert_eq!(turn.started_at, 1727000000000);
    assert_eq!(turn.session_id, "ses-finish");
}

#[test]
fn finish_agent_turn_stopped终态与error_none形态替换无损() {
    let env = Env::new("turn-finish-stopped");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-stopped");
    let running = store
        .begin_agent_turn("ses-stopped", 1727000000000)
        .expect("begin 应成功");

    store
        .finish_agent_turn(
            running.id,
            &finish_shell(
                running.id,
                AgentRunStatus::Stopped,
                Some(1727000002000),
                None,
                None,
                None,
            ),
        )
        .expect("stopped 终态应成功");

    let turn = &store.list_sessions(None, None).unwrap()[0].turns[0];
    assert_eq!(turn.status, AgentRunStatus::Stopped, "stopped 终态");
    assert_eq!(
        turn.error, None,
        "error=None 形态无损（用户主动终止非失败）"
    );
    assert_eq!(turn.num_turns, None);
}

#[test]
fn bind_session_remote刷新engine_session_id与updated_at且none仅刷时间戳() {
    let env = Env::new("bind-remote");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-bind");

    store
        .bind_session_remote("ses-bind", Some("sdk-11"), 1727000009000)
        .expect("bind Some 应成功");
    let bound = store.find_session("ses-bind").unwrap().expect("在场");
    assert_eq!(bound.engine_session_id.as_deref(), Some("sdk-11"));
    assert_eq!(bound.updated_at, 1727000009000, "updated_at 刷新");

    // remote None：仅刷新时间戳（不清空既有标识）
    store
        .bind_session_remote("ses-bind", None, 1727000010000)
        .expect("bind None 应成功");
    let refreshed = store.find_session("ses-bind").unwrap().expect("在场");
    assert_eq!(refreshed.engine_session_id.as_deref(), Some("sdk-11"));
    assert_eq!(refreshed.updated_at, 1727000010000);

    // miss：会话不存在 Err
    assert!(
        store
            .bind_session_remote("ses-404", Some("sdk-x"), 1)
            .is_err(),
        "不存在会话 bind 必须 Err"
    );
}

#[test]
fn list_sessions清单聚合现算与降序稳定及过滤() {
    let env = Env::new("sessions-listing");
    let store = open_workspace_ok(&env.db_path("ws"));
    // 三个会话：ses-hot（updated_at 最大、一轮终态）、ses-mid、ses-explore（过滤目标）
    seed_session(&store, "ses-hot");
    seed_session(&store, "ses-mid");
    store
        .create_session(&session_record("ses-explore", "explore", Some("42")))
        .expect("create 应成功");

    // ses-hot：转录 TurnDone（token 求和口径）+ 一轮终态行
    store
        .append_session_events(
            "ses-hot",
            &[
                stamped(0, turn_done_kind(false)),
                stamped(1, turn_done_kind(false)),
            ],
        )
        .expect("append 应成功");
    let turn = store
        .begin_agent_turn("ses-hot", 1727000000000)
        .expect("begin 应成功");
    store
        .finish_agent_turn(
            turn.id,
            &finish_shell(
                turn.id,
                AgentRunStatus::Completed,
                Some(1727000005000),
                Some(2),
                Some(3000),
                None,
            ),
        )
        .expect("finish 应成功");
    store
        .bind_session_remote("ses-hot", Some("sdk-1"), 1727000009000)
        .expect("bind 应成功");
    // ses-mid：updated_at 居中
    store
        .bind_session_remote("ses-mid", Some("sdk-0"), 1727000001000)
        .expect("bind 应成功");

    let summaries = store.list_sessions(None, None).unwrap();
    let ids: Vec<String> = summaries.iter().map(|s| s.row.id.clone()).collect();
    assert_eq!(
        ids,
        vec!["ses-hot", "ses-mid", "ses-explore"],
        "updated_at 降序稳定（并列按 id 降序）"
    );

    // 聚合现算：轮数 / 累计墙钟 / 累计 token
    let hot = &summaries[0];
    assert_eq!(hot.stats.turn_count, 1, "轮数 = 轮统计行行数");
    assert_eq!(hot.stats.total_duration_ms, Some(3000), "累计墙钟自轮行");
    assert_eq!(
        hot.stats.input_tokens,
        Some(20),
        "累计 token 自转录 TurnDone usage 鸭子类型求和（snake_case 键）"
    );
    assert_eq!(hot.turns.len(), 1, "轮统计行随行返回（发起序）");
    assert_eq!(
        hot.row.remote_session_id.as_deref(),
        Some("sdk-1"),
        "双 id 映射随行（SessionRow 形态）"
    );

    // source / source_ref 过滤生效
    let explores = store.list_sessions(Some("explore"), None).unwrap();
    assert_eq!(
        explores
            .iter()
            .map(|s| s.row.id.as_str())
            .collect::<Vec<_>>(),
        vec!["ses-explore"],
        "source 过滤"
    );
    let ref42 = store.list_sessions(Some("explore"), Some("42")).unwrap();
    assert_eq!(ref42.len(), 1);
    assert!(
        store
            .list_sessions(Some("explore"), Some("99"))
            .unwrap()
            .is_empty(),
        "source_ref 不匹配为空"
    );
}

#[test]
fn list_sessions缺席缺省与空库空清单() {
    let env = Env::new("sessions-defaults");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-bare");

    let summaries = store.list_sessions(None, None).unwrap();
    assert_eq!(summaries.len(), 1);
    let stats = &summaries[0].stats;
    assert_eq!(stats.turn_count, 0, "无轮行会话统计缺省（降级不违约）");
    assert_eq!(stats.total_duration_ms, None);
    assert_eq!(stats.input_tokens, None);
    assert_eq!(stats.output_tokens, None);
    assert!(summaries[0].turns.is_empty());

    let empty = open_workspace_ok(&env.db_path("ws2"));
    assert!(
        empty.list_sessions(None, None).unwrap().is_empty(),
        "空库空清单"
    );
}

/// 落 n 个 updated_at 递增的会话行（列表序 = id 字面降序：id 批号补齐两位）。
fn seed_n_sessions(store: &Store, n: usize, prefix: &str) {
    for i in 0..n {
        let id = format!("{prefix}-{:02}", n - i);
        store
            .create_session(&session_record(&id, "debug", None))
            .expect("create 应成功");
        store
            .bind_session_remote(&id, None, 1727000000000 + (n - i) as i64)
            .expect("bind 应成功");
    }
}

#[test]
fn list_sessions_page分页拼接不重不漏与全量清单逐条全等() {
    let env = Env::new("sessions-page-join");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_n_sessions(&store, 5, "ses-p");

    // 三页拼接：不重不漏（页宽 2 走 2/2/1）
    let mut joined = Vec::new();
    for offset in [0, 2, 4] {
        let page = store.list_sessions_page(None, None, offset, 2).unwrap();
        assert_eq!(page.total, 5, "total 恒为过滤集全量（非本页长度）");
        joined.extend(page.sessions);
    }
    let ids: Vec<String> = joined.iter().map(|s| s.row.id.clone()).collect();
    assert_eq!(
        ids,
        vec!["ses-p-05", "ses-p-04", "ses-p-03", "ses-p-02", "ses-p-01"],
        "拼接不重不漏且维持 updated_at 降序"
    );

    // 与全量清单逐条全等（共享核心：不过滤页窗即全量读面）
    let full = store.list_sessions(None, None).unwrap();
    assert_eq!(joined, full, "分页拼接与全量清单逐字段全等");
}

#[test]
fn list_sessions_page越界offset空页且total恒全量() {
    let env = Env::new("sessions-page-oob");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_n_sessions(&store, 3, "ses-o");

    let page = store.list_sessions_page(None, None, 100, 20).unwrap();
    assert!(page.sessions.is_empty(), "越界 offset 合法空页");
    assert_eq!(page.total, 3, "空页仍携过滤集全量 total");

    // 尾页刚好落界内：末条在场
    let tail = store.list_sessions_page(None, None, 2, 20).unwrap();
    assert_eq!(tail.sessions.len(), 1, "offset 落界内取到末条");
    assert_eq!(tail.total, 3);
}

#[test]
fn list_sessions_pagelimit零空页与超上限截断() {
    let env = Env::new("sessions-page-limit");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_n_sessions(&store, 3, "ses-l");

    // limit = 0：空页，total 全量
    let zero = store.list_sessions_page(None, None, 0, 0).unwrap();
    assert!(zero.sessions.is_empty(), "limit=0 合法空页");
    assert_eq!(zero.total, 3);

    // limit 超上限截断（种子超上限后一页只取 MAX_SESSION_PAGE_LIMIT 条）
    let big = open_workspace_ok(&env.db_path("ws-big"));
    seed_n_sessions(&big, 501, "ses-b");
    let clamped = big.list_sessions_page(None, None, 0, 9000).unwrap();
    assert_eq!(
        clamped.sessions.len(),
        500,
        "limit 超 MAX_SESSION_PAGE_LIMIT 截断"
    );
    assert_eq!(clamped.total, 501, "total 不受 limit 截断影响");
}

#[test]
fn list_sessions_page过滤与分页组合total为过滤集计数() {
    let env = Env::new("sessions-page-filter");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-d-1");
    seed_session(&store, "ses-d-2");
    store
        .create_session(&session_record("ses-x-1", "explore", Some("42")))
        .expect("create 应成功");
    store
        .create_session(&session_record("ses-x-2", "explore", Some("77")))
        .expect("create 应成功");

    // source 过滤：total 是过滤集计数（2），不是库内全量（4）
    let page = store
        .list_sessions_page(Some("explore"), None, 0, 20)
        .unwrap();
    assert_eq!(page.total, 2, "total = 过滤集计数");
    assert_eq!(page.sessions.len(), 2);

    // source + source_ref 双过滤再分页
    let ref42 = store
        .list_sessions_page(Some("explore"), Some("42"), 0, 20)
        .unwrap();
    assert_eq!(ref42.total, 1);
    assert_eq!(ref42.sessions[0].row.id, "ses-x-1");

    // 过滤集内分页：total 仍为过滤集全量
    let paged = store
        .list_sessions_page(Some("explore"), None, 1, 1)
        .unwrap();
    assert_eq!(paged.total, 2, "分页不改 total 语义");
    assert_eq!(paged.sessions.len(), 1);
}

#[test]
fn find_session_summary命中与清单面逐字段全等() {
    let env = Env::new("summary-hit");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-x");
    seed_session(&store, "ses-y");
    // ses-x：转录 TurnDone + 一轮终态行（同 list_sessions 聚合用例口径）
    store
        .append_session_events("ses-x", &[stamped(0, turn_done_kind(false))])
        .expect("append 应成功");
    let turn = store
        .begin_agent_turn("ses-x", 1727000000000)
        .expect("begin 应成功");
    store
        .finish_agent_turn(
            turn.id,
            &finish_shell(
                turn.id,
                AgentRunStatus::Completed,
                Some(1727000004000),
                Some(1),
                Some(4000),
                None,
            ),
        )
        .expect("finish 应成功");

    let found = store
        .find_session_summary("ses-x")
        .expect("单查应成功")
        .expect("在场");
    let listed = store
        .list_sessions(None, None)
        .expect("清单应成功")
        .into_iter()
        .find(|summary| summary.row.id == "ses-x")
        .expect("清单面 ses-x 在场");
    assert_eq!(
        found, listed,
        "单查与清单面对应条目逐字段全等（聚合组装同一段代码）"
    );
    assert_eq!(found.stats.turn_count, 1);
    assert_eq!(found.stats.input_tokens, Some(10));
}

#[test]
fn find_session_summary查无此id与空id返回none不虚构会话() {
    let env = Env::new("summary-miss");
    let store = open_workspace_ok(&env.db_path("ws"));
    // 空库 miss
    assert_eq!(
        store.find_session_summary("ses-404").unwrap(),
        None,
        "空库查无此 id → Ok(None)"
    );
    // 有库 miss：单查只圈定目标 id，不虚构会话
    seed_session(&store, "ses-hit");
    assert_eq!(
        store.find_session_summary("ses-404").unwrap(),
        None,
        "有库查无此 id → Ok(None)"
    );
    // 空 session_id 同样 Ok(None)（不 panic）
    assert_eq!(store.find_session_summary("").unwrap(), None);
}

#[test]
fn find_session_summary无轮行会话统计缺省与清单面全等() {
    let env = Env::new("summary-bare");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-bare");

    let found = store
        .find_session_summary("ses-bare")
        .expect("单查应成功")
        .expect("在场");
    assert_eq!(found.stats.turn_count, 0, "无轮行统计缺省（降级不违约）");
    assert_eq!(found.stats.total_duration_ms, None);
    assert_eq!(found.stats.input_tokens, None);
    assert_eq!(found.stats.output_tokens, None);
    assert!(found.turns.is_empty());

    let listed = store
        .list_sessions(None, None)
        .expect("清单应成功")
        .remove(0);
    assert_eq!(found, listed, "无轮行路径同样与清单面逐字段全等");
}

#[test]
fn find_session_summary轮行发起顺序started_at升序并列turn_id() {
    let env = Env::new("summary-turn-order");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-order");
    // turn1：started_at 后到；turn2：started_at 先到（id 序与时间序交叉）；
    // turn3：与 turn2 同 started_at（并列走 turn_id 升序）
    let turn1 = store
        .begin_agent_turn("ses-order", 1727000000300)
        .expect("begin 1 应成功");
    let turn2 = store
        .begin_agent_turn("ses-order", 1727000000100)
        .expect("begin 2 应成功");
    let turn3 = store
        .begin_agent_turn("ses-order", 1727000000100)
        .expect("begin 3 应成功");

    let found = store
        .find_session_summary("ses-order")
        .expect("单查应成功")
        .expect("在场");
    let order: Vec<i64> = found.turns.iter().map(|turn| turn.turn_id).collect();
    assert_eq!(
        order,
        vec![turn2.id, turn3.id, turn1.id],
        "发起顺序：started_at 升序，并列按 turn_id 升序（.then 分支）"
    );
}

#[test]
fn list_session_events多会话交错落库索引圈定完整升序互不串号() {
    let env = Env::new("replay-interleaved");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-a");
    seed_session(&store, "ses-b");
    // 交错 append（同会话内 seq 独立续排，跨会话互不占位）
    store
        .append_session_events("ses-a", &[stamped(0, raw_kind("a0"))])
        .expect("append a0 应成功");
    store
        .append_session_events("ses-b", &[stamped(0, raw_kind("b0"))])
        .expect("append b0 应成功");
    store
        .append_session_events(
            "ses-a",
            &[stamped(1, raw_kind("a1")), stamped(2, raw_kind("a2"))],
        )
        .expect("append a1/a2 应成功");
    store
        .append_session_events("ses-b", &[stamped(1, raw_kind("b1"))])
        .expect("append b1 应成功");

    let a = store.list_session_events("ses-a").unwrap();
    let b = store.list_session_events("ses-b").unwrap();
    assert_eq!(
        a.iter().map(raw_tag).collect::<Vec<_>>(),
        vec!["a0", "a1", "a2"],
        "ses-a 圈定完整且 seq 升序"
    );
    assert_eq!(
        a.iter().map(|event| event.seq).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    assert_eq!(
        b.iter().map(raw_tag).collect::<Vec<_>>(),
        vec!["b0", "b1"],
        "ses-b 圈定完整且互不串号"
    );
    assert_eq!(
        b.iter().map(|event| event.seq).collect::<Vec<_>>(),
        vec![0, 1]
    );
}

#[test]
fn list_session_events空洞容忍升序不补洞() {
    let env = Env::new("replay-holes");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-holes");
    // 密封占 seq 1/3：库内空洞（delta 曾占 seq 2 的重放投影）升序返回不补洞
    store
        .append_session_events(
            "ses-holes",
            &[
                stamped(1, message_kind(AgentMessageRole::Assistant)),
                stamped(3, turn_done_kind(false)),
            ],
        )
        .expect("append 应成功");

    let replayed = store.list_session_events("ses-holes").unwrap();
    let seqs: Vec<u64> = replayed.iter().map(|event| event.seq).collect();
    assert_eq!(seqs, vec![1, 3], "升序返回不补洞（排序键语义合法）");
}

#[test]
fn list_session_events跨session隔离且不存在会话空vec() {
    let env = Env::new("replay-isolation");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-iso-a");
    seed_session(&store, "ses-iso-b");
    store
        .append_session_events("ses-iso-a", &[stamped(0, raw_kind("A"))])
        .expect("append 应成功");
    store
        .append_session_events("ses-iso-b", &[stamped(0, raw_kind("B"))])
        .expect("append 应成功");

    let replay_a = store.list_session_events("ses-iso-a").unwrap();
    assert_eq!(replay_a.len(), 1);
    assert_eq!(raw_tag(&replay_a[0]), "A", "跨 session 转录互不串");
    assert!(
        store.list_session_events("ses-404").unwrap().is_empty(),
        "不存在会话空 Vec"
    );
}

#[test]
fn reconcile_session_stats从转录重算校正且密封转录逐字节不变() {
    let env = Env::new("reconcile");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-rec");
    // 转录：两轮 TurnDone（token 10 + 20）
    store
        .append_session_events(
            "ses-rec",
            &[
                stamped(0, turn_done_kind(false)),
                stamped(1, turn_done_kind(false)),
            ],
        )
        .expect("append 应成功");
    // 轮统计行落假数据（篡改）
    let turn = store
        .begin_agent_turn("ses-rec", 1727000000000)
        .expect("begin 应成功");
    store
        .finish_agent_turn(
            turn.id,
            &finish_shell(
                turn.id,
                AgentRunStatus::Completed,
                Some(2),
                Some(99),
                Some(99_999),
                Some(9.9),
            ),
        )
        .expect("篡改轮行");

    let stats = store
        .reconcile_session_stats("ses-rec")
        .expect("重导应成功");
    assert_eq!(stats.turn_count, 2, "轮数自转录 TurnDone 重算校正");
    assert_eq!(stats.input_tokens, Some(20), "累计 token 校正");
    assert_eq!(stats.output_tokens, Some(4));

    // 不改转录纪律：密封转录逐字节不变
    let before = store.list_session_events("ses-rec").unwrap();
    store.reconcile_session_stats("ses-rec").expect("重导幂等");
    assert_eq!(
        store.list_session_events("ses-rec").unwrap(),
        before,
        "密封转录逐字节不变"
    );
}

#[test]
fn reconcile_session_stats无turn_done转录缺省统计不报错() {
    let env = Env::new("reconcile-empty");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-rec-empty");
    store
        .append_session_events(
            "ses-rec-empty",
            &[stamped(0, message_kind(AgentMessageRole::Assistant))],
        )
        .expect("append 应成功");

    let stats = store
        .reconcile_session_stats("ses-rec-empty")
        .expect("缺 TurnDone 不报错");
    assert_eq!(stats.turn_count, 0, "缺省统计");
    assert_eq!(stats.total_duration_ms, None);
    assert_eq!(stats.input_tokens, None);
    assert_eq!(stats.output_tokens, None);
}

// ---------------------------------------------------------------------------
// workspace 库 native 格式重开直通（会话与转录）
// ---------------------------------------------------------------------------

#[test]
fn native格式已有库重开直通此前写入的会话与转录完整读回() {
    let env = Env::new("reopen-native");
    let ws_path = env.db_path("ws");

    let (session_id, events) = {
        let store = open_workspace_ok(&ws_path);
        let session_id = seed_session(&store, "ses-reopen");
        let events = vec![
            stamped(0, run_started_kind()),
            stamped(1, raw_kind("native")),
        ];
        store
            .append_session_events("ses-reopen", &events)
            .unwrap_or_else(|e| panic!("append 应成功: {e}"));
        (session_id, events)
    };

    // native 格式已有库：重开直通，全部记录完整读回
    let reopened = open_workspace_ok(&ws_path);
    let summaries = reopened.list_sessions(None, None).unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].row.id, session_id);
    assert_eq!(
        reopened.list_session_events(&session_id).unwrap(),
        events,
        "先写入的转录重开后完整读回"
    );
}

// ---------------------------------------------------------------------------
// 事件 fixture：stamped / 六变体 kind 构造（盖戳事件时间戳取当前钟面，排序
// 断言仅依赖 seq；等值断言为同进程内构造-读回对读）
// ---------------------------------------------------------------------------

/// 以指定 kind 构造盖戳事件（seq 由调用方给定，时间戳取当前钟面）。
fn stamped(seq: u64, kind: AgentEventKind) -> AgentEvent {
    AgentEvent::stamp(None, seq, kind)
}

fn run_started_kind() -> AgentEventKind {
    AgentEventKind::RunStarted {
        model: Some("claude-opus".to_owned()),
        session_id: Some("s-1".to_owned()),
        tools: vec!["Bash".to_owned()],
        mcp_servers: Vec::new(),
    }
}

fn message_kind(role: AgentMessageRole) -> AgentEventKind {
    AgentEventKind::Message {
        role,
        blocks: Vec::new(),
        parent_tool_use_id: None,
    }
}

fn system_notice_kind(subtype: &str) -> AgentEventKind {
    AgentEventKind::SystemNotice {
        subtype: subtype.to_owned(),
        payload: serde_json::json!({ "attempt": 2 }),
    }
}

fn turn_done_kind(is_error: bool) -> AgentEventKind {
    AgentEventKind::TurnDone {
        subtype: if is_error {
            "error_max_turns"
        } else {
            "success"
        }
        .to_owned(),
        is_error,
        num_turns: Some(1),
        duration_ms: Some(1234),
        cost_usd: Some(0.5),
        usage: serde_json::json!({ "input_tokens": 10, "output_tokens": 2 }),
        session_id: Some("s-1".to_owned()),
    }
}

/// delta 变体（store 防御性忽略的落库半边 fixture）。
fn delta_kind() -> AgentEventKind {
    AgentEventKind::MessageDelta {
        parent_tool_use_id: None,
        delta: AgentDelta::Text {
            text: "增量".to_owned(),
        },
    }
}

/// Raw 变体：`tag` 进入原文载荷，供归属/保真断言提取。
fn raw_kind(tag: &str) -> AgentEventKind {
    AgentEventKind::Raw {
        event_type: "mystery".to_owned(),
        raw_json: format!(r#"{{"type":"mystery","tag":"{tag}"}}"#),
    }
}

/// 从 Raw 变体提取 tag（fixture 口径漂移即 panic）。
fn raw_tag(event: &AgentEvent) -> &str {
    match &event.kind {
        AgentEventKind::Raw { raw_json, .. } => raw_json
            .split(r#""tag":""#)
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap_or_else(|| panic!("raw fixture 无 tag: {event:?}")),
        other => panic!("期望 Raw 变体，实际: {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 信封 API（分维度）：list_models 计数一致性 + scan 分页正向往返（分页边界
// 与信封形态矩阵见 envelope_test.rs）
// ---------------------------------------------------------------------------

#[test]
fn list_models分维度计数与各库实有记录数一致() {
    let env = Env::new("models-counts");
    // 全局库：注册表两笔
    let global = open_global_ok(&env.db_path("global"));
    add_ok(&global, &env.ws("alpha"));
    add_ok(&global, &env.ws("beta"));
    let global_models = global.list_models().unwrap();
    assert_eq!(
        global_models
            .iter()
            .map(|model| (model.name.as_str(), model.count))
            .collect::<Vec<_>>(),
        vec![
            ("workspace", 2),
            ("agent_provider", 0),
            ("agent_instance", 0),
            ("notification", 0),
            ("notification_channel", 0)
        ],
        "全局库 workspace 计数与注册记录数一致（agent 管理两模型与通知收件箱 / 渠道配置计数 0 也列出）"
    );
    drop(global);

    // workspace 库：会话 1 + 转录 3，轮统计行与 explore 计数 0 也列出
    let ws = open_workspace_ok(&env.db_path("ws"));
    seed_session(&ws, "ses-counts");
    let events: Vec<AgentEvent> = (0..3u64).map(|seq| stamped(seq, raw_kind("c"))).collect();
    ws.append_session_events("ses-counts", &events).unwrap();

    let models = ws.list_models().unwrap();
    let count_of = |name: &str| {
        models
            .iter()
            .find(|model| model.name == name)
            .unwrap_or_else(|| panic!("模型 {name} 应在清单中"))
            .count
    };
    assert_eq!(count_of("agent_run"), 0, "轮统计行计数 0 也列出");
    assert_eq!(count_of("session"), 1, "session 计数与实有记录数一致");
    assert_eq!(
        count_of("session_event"),
        3,
        "session_event 计数与实有记录数一致"
    );
    assert_eq!(count_of("explore"), 0, "计数 0 也列出");
}

#[test]
fn scan分页按offset_limit返回主键自然序翻页拼接不重不漏() {
    let env = Env::new("scan-paging");
    let store = open_global_ok(&env.db_path("global"));
    let seeded: Vec<WorkspaceRecord> = ["alpha", "beta", "gamma", "delta", "epsilon"]
        .iter()
        .map(|name| add_ok(&store, &env.ws(name)))
        .collect();

    let all_keys = |offset: u32, limit: u32| -> Vec<String> {
        store
            .scan("workspace", offset, limit)
            .unwrap_or_else(|e| panic!("scan 应成功: {e}"))
            .records
            .into_iter()
            .map(|envelope| {
                envelope
                    .key
                    .as_str()
                    .expect("workspace key 为字符串")
                    .to_owned()
            })
            .collect()
    };

    let page1 = all_keys(0, 2);
    let page2 = all_keys(2, 2);
    let page3 = all_keys(4, 2);
    let mut union = page1;
    union.extend(page2);
    union.extend(page3);
    let mut sorted = union.clone();
    sorted.sort();
    assert_eq!(sorted, union, "翻页拼接不重不漏且全局唯一");
    let mut expected: Vec<String> = seeded.iter().map(|record| record.root.clone()).collect();
    expected.sort();
    assert_eq!(union, expected, "拼接结果恰为全部记录的主键自然序");

    // 分页信封随动：各页 total 恒全量计数（非本页条数，同一读事务快照口径）
    for (offset, limit) in [(0u32, 2u32), (2, 2), (4, 2)] {
        let page = store.scan("workspace", offset, limit).unwrap();
        assert_eq!(
            page.total, 5,
            "各页 total 恒全量计数（offset={offset}, limit={limit}）"
        );
    }
}

#[test]
fn scan分页信封返回面_records为区间信封且total为全量计数() {
    let env = Env::new("scan-page-envelope");
    let store = open_global_ok(&env.db_path("global"));
    for index in 0..30 {
        add_ok(&store, &env.ws(&format!("page-ws-{index:02}")));
    }

    let page = store
        .scan("workspace", 10, 10)
        .unwrap_or_else(|e| panic!("scan 应成功: {e}"));
    assert_eq!(
        page.records.len(),
        10,
        "records 恰区间 10 条（offset 10 / limit 10）"
    );
    assert_eq!(page.total, 30, "total = 该模型全量计数（非本页条数）");

    // 信封逐字段与改造前一致：key 为 canonical root 字符串、value 为
    // camelCase 三字段 JSON 对象
    for envelope in &page.records {
        assert!(envelope.key.is_string(), "workspace key 信封为 root 字符串");
        assert!(envelope.value.is_object(), "workspace value 信封为对象");
        assert!(
            envelope.value.get("root").is_some()
                && envelope.value.get("name").is_some()
                && envelope.value.get("addedAt").is_some(),
            "value 字段面与改造前一致（三字段 camelCase）"
        );
    }

    // 逐页 total 同口径一致（records 区间 + total 全量经公共面贯通）
    for (offset, limit) in [(0u32, 10u32), (20, 10), (30, 10)] {
        let next = store.scan("workspace", offset, limit).unwrap();
        assert_eq!(next.total, 30, "任意页 total 恒全量计数（offset={offset}）");
    }
}

#[test]
fn scan未知模型名与模型名str边界返回err不panic且错误串可读() {
    let env = Env::new("scan-unknown");
    let store = open_global_ok(&env.db_path("global"));

    let long_name = "模".repeat(1001);
    for name in ["nope", "", long_name.as_str(), "怪\n名\0🚀"] {
        let result = store.scan(name, 0, 10);
        let err = result.expect_err(&format!("未知模型 {name:?} 应 Err"));
        assert!(matches!(err, StoreError::Db(_)), "变体为 Db，实际: {err:?}");
        assert!(
            err.to_string().contains("未知模型"),
            "错误串含「未知模型」语境便于排查，实际: {err}"
        );
        assert!(
            err.to_string().contains(name),
            "错误串含模型名便于排查，实际: {err}"
        );
    }
    // 失败不产生任何副作用：库仍可正常读写
    assert!(store.list_workspaces().unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// explore 记录 CRUD（workspace 库）：建档 / 清单 / 寻址 / 改名 / 删除
// ---------------------------------------------------------------------------

fn create_ok(store: &Store, root: &str, name: &str) -> ExploreRecord {
    store
        .create_explore_record(root, Some(name))
        .unwrap_or_else(|e| panic!("create_explore_record({name}) 应成功: {e}"))
}

#[test]
fn create_explore_record两次建档id递增且created_at等于updated_at() {
    let env = Env::new("explore-create-incr");
    let store = open_workspace_ok(&env.db_path("ws"));

    let first = create_ok(&store, "C:\\ws\\alpha", "api-retry");
    let second = create_ok(&store, "C:\\ws\\alpha", "layout-design");

    assert_eq!(
        (first.id, second.id),
        (1, 2),
        "写事务内 max+1 分配，空库首行 id=1"
    );
    for record in [&first, &second] {
        assert_eq!(
            record.created_at, record.updated_at,
            "新建语义 created_at = updated_at（入库时刻毫秒值）"
        );
        assert!(record.created_at > 0, "入库时刻为正毫秒值");
    }
}

#[test]
fn 同root同name重复建档返回err() {
    let env = Env::new("explore-create-dup");
    let store = open_workspace_ok(&env.db_path("ws"));
    let first = create_ok(&store, "C:\\ws\\alpha", "api-retry");

    let result = store.create_explore_record("C:\\ws\\alpha", Some("api-retry"));

    let err = result.expect_err("同 (root, name) 重复建档应 Err");
    assert!(
        matches!(err, StoreError::Db(_)),
        "变体为 Db（命令层转 Err(String)），实际: {err:?}"
    );
    assert_eq!(
        store.list_explore_records("C:\\ws\\alpha").unwrap(),
        vec![first],
        "失败不产生第二条记录"
    );
}

#[test]
fn 非法记录名建档返回err() {
    let env = Env::new("explore-create-invalid");
    let store = open_workspace_ok(&env.db_path("ws"));

    for name in ["", ".", "..", "a/b", "a\\b", "a:b", "../x"] {
        let result = store.create_explore_record("C:\\ws\\alpha", Some(name));
        assert!(
            matches!(&result, Err(StoreError::Db(_))),
            "非法名 {name:?} 应 Err（单分量校验），实际: {result:?}"
        );
    }
    assert!(
        store
            .list_explore_records("C:\\ws\\alpha")
            .unwrap()
            .is_empty(),
        "全部拒绝：不产生任何记录"
    );
}

#[test]
fn 同名不同root各建一档互不影响() {
    let env = Env::new("explore-create-roots");
    let store = open_workspace_ok(&env.db_path("ws"));

    let alpha = create_ok(&store, "C:\\ws\\alpha", "api-retry");
    let beta = create_ok(&store, "C:\\ws\\beta", "api-retry");

    assert_ne!(
        alpha.id, beta.id,
        "主键独立分配（root 是归属键，非主键分量）"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "api-retry")
            .unwrap(),
        Some(alpha),
        "各 root 自行寻址互不影响"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\beta", "api-retry")
            .unwrap(),
        Some(beta)
    );
}

/// 建档同事务预建空会话：`session_id` 非空、指向名下空会话（无轮、无引擎
/// 句柄）、归属圈定键为 `source=explore` + `source_ref=记录 id`。
#[test]
fn create_explore_record同事务预建空会话并回写session_id() {
    let env = Env::new("explore-create-session");
    let store = open_workspace_ok(&env.db_path("ws"));

    let record = create_ok(&store, "C:\\ws\\alpha", "api-retry");

    let session_id = record
        .session_id
        .clone()
        .expect("建档即回写 session_id（非 None）");
    let session = store
        .find_session(&session_id)
        .unwrap()
        .expect("预建空会话已落库");
    assert_eq!(session.source, "explore", "来源归属 explore（级联圈定键）");
    assert_eq!(
        session.source_ref.as_deref(),
        Some(record.id.to_string().as_str()),
        "source_ref 指向记录 id 十进制串"
    );
    assert!(
        session.engine_session_id.is_none(),
        "空会话无引擎句柄（未开轮）"
    );
    let summary = store.find_session_summary(&session_id).unwrap().unwrap();
    assert!(summary.turns.is_empty(), "空会话无轮行");
    assert!(
        store.list_session_events(&session_id).unwrap().is_empty(),
        "空会话无转录"
    );
}

/// ensure_explore_session 幂等三臂：既有指针在 → 原样返回；指针空缺但名下
/// 有归属会话（存量 v3 升级行）→ 回写该会话 id；两者皆无 → 预建空会话。
#[test]
fn ensure_explore_session幂等三臂归位session_id() {
    let env = Env::new("explore-ensure-session");
    let ws_path = env.db_path("ws");
    let store = open_workspace_ok(&ws_path);

    // ① 既有指针在（建档已回写）→ 原样返回，不新建
    let record = create_ok(&store, "C:\\ws\\alpha", "api-retry");
    let pinned = record.session_id.clone().expect("建档回写 session_id");
    let again = store
        .ensure_explore_session("C:\\ws\\alpha", "api-retry")
        .expect("ensure 应成功");
    assert_eq!(
        again.session_id.as_deref(),
        Some(pinned.as_str()),
        "① 既有指针在：原样返回、不新建"
    );
    assert_eq!(
        store.list_sessions_page(None, None, 0, 10).unwrap().total,
        1,
        "① 不新增会话行"
    );

    // ② / ③ 需裸注入存量行：先关库（redb 单开），注入后重开
    drop(store);
    let legacy = ExploreRecord {
        id: 99,
        root: "C:\\ws\\beta".to_owned(),
        name: "legacy-topic".to_owned(),
        title: "legacy-topic".to_owned(),
        workflow_type: "requirement".to_owned(),
        promoted_to: None,
        session_id: None,
        created_at: 1_700_000_000_000,
        updated_at: 1_700_000_000_000,
    };
    inject_explore_row(&ws_path, &legacy);
    let bare = ExploreRecord {
        id: 100,
        root: "C:\\ws\\beta".to_owned(),
        name: "bare-topic".to_owned(),
        title: "bare-topic".to_owned(),
        workflow_type: "requirement".to_owned(),
        promoted_to: None,
        session_id: None,
        created_at: 1_700_000_000_000,
        updated_at: 1_700_000_000_000,
    };
    inject_explore_row(&ws_path, &bare);
    let store = open_workspace_ok(&ws_path);

    // ② 指针空缺但名下有归属会话（v3 升级行形态：session_id 恒 None）→
    //    回写名下最新归属会话 id
    let bound = session_record("ses-adopt", "explore", Some("99"));
    store.create_session(&bound).expect("造名下会话");
    let adopted = store
        .ensure_explore_session("C:\\ws\\beta", "legacy-topic")
        .expect("ensure 存量行应成功");
    assert_eq!(
        adopted.session_id.as_deref(),
        Some("ses-adopt"),
        "② 指针空缺但名下有归属会话 → 回写其 id"
    );

    // ③ 两者皆无 → 预建空会话
    let ensured = store
        .ensure_explore_session("C:\\ws\\beta", "bare-topic")
        .expect("ensure 无归属记录应补建会话");
    let minted = ensured.session_id.clone().expect("③ 预建会话 id 回写");
    assert!(
        minted.starts_with("ses-"),
        "③ 预建空会话 id 由 core 铸造，实际: {minted}"
    );
    let session = store.find_session(&minted).unwrap().expect("③ 会话已落库");
    assert_eq!(session.source, "explore");
    assert_eq!(session.source_ref.as_deref(), Some("100"));
}

/// restamp_session_config：未开轮会话覆写快照、已开轮不覆写、miss Err。
#[test]
fn restamp_session_config未开轮覆写已开轮不覆写() {
    let env = Env::new("session-restamp");
    let store = open_workspace_ok(&env.db_path("ws"));
    let record = create_ok(&store, "C:\\ws\\alpha", "api-retry");
    let session_id = record.session_id.clone().expect("建档回写");

    let real = SessionConfigSnapshot {
        engine: AgentEngineKind::Cli,
        agent_instance_id: None,
        model: None,
        permission_mode: AgentPermissionMode::Default,
    };
    store
        .restamp_session_config(&session_id, &real)
        .expect("未开轮应可定型");
    let stamped = store.find_session(&session_id).unwrap().unwrap();
    assert_eq!(
        stamped.config_snapshot, real,
        "未开轮会话快照被覆写为真实装配"
    );

    // 已开轮（引擎句柄在）→ 不覆写
    store
        .bind_session_remote(&session_id, Some("sdk-1"), 1727000000000)
        .expect("绑定引擎句柄");
    let later = SessionConfigSnapshot {
        engine: AgentEngineKind::Sdk,
        agent_instance_id: None,
        model: Some("m".to_owned()),
        permission_mode: AgentPermissionMode::BypassPermissions,
    };
    store
        .restamp_session_config(&session_id, &later)
        .expect("已开轮 restamp 不报错");
    let after = store.find_session(&session_id).unwrap().unwrap();
    assert_eq!(
        after.config_snapshot, real,
        "已开轮会话快照不覆写（保续话路由）"
    );

    // miss → Err
    let missing = store.restamp_session_config("ses-404", &later);
    assert!(missing.is_err(), "会话不存在应 Err");
}

#[test]
fn list_explore_records仅返回入参root的记录且id降序() {
    let env = Env::new("explore-list");
    let store = open_workspace_ok(&env.db_path("ws"));
    let a1 = create_ok(&store, "C:\\ws\\alpha", "a-first");
    let _b1 = create_ok(&store, "C:\\ws\\beta", "b-only");
    let a2 = create_ok(&store, "C:\\ws\\alpha", "a-second");
    let a3 = create_ok(&store, "C:\\ws\\alpha", "a-third");

    let list = store.list_explore_records("C:\\ws\\alpha").unwrap();

    let ids: Vec<i64> = list.iter().map(|record| record.id).collect();
    assert_eq!(
        ids,
        vec![a3.id, a2.id, a1.id],
        "仅入参 root 的记录、主键 id 降序稳定序"
    );
    assert!(
        list.iter().all(|record| record.root == "C:\\ws\\alpha"),
        "无他 root 记录混入"
    );
}

#[test]
fn 空root串清单返回空vec() {
    let env = Env::new("explore-list-blank");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_ok(&store, "C:\\ws\\alpha", "api-retry");

    assert!(
        store.list_explore_records("").unwrap().is_empty(),
        "blank root 不匹配任何归属键，返回空 Vec（blank root 纪律的 store 半）"
    );
}

#[test]
fn find_explore_record命中root与name返回some() {
    let env = Env::new("explore-find-hit");
    let store = open_workspace_ok(&env.db_path("ws"));
    let record = create_ok(&store, "C:\\ws\\alpha", "api-retry");

    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "api-retry")
            .unwrap(),
        Some(record),
        "命中按归属与名称寻址"
    );
}

#[test]
fn find_explore_record未命中name或root返回none() {
    let env = Env::new("explore-find-miss");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_ok(&store, "C:\\ws\\alpha", "api-retry");

    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "no-such")
            .unwrap(),
        None,
        "name 未命中"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\beta", "api-retry")
            .unwrap(),
        None,
        "root 未命中"
    );
}

#[test]
fn rename原地改名主键不变旧名不再命中新名命中() {
    let env = Env::new("explore-rename");
    let store = open_workspace_ok(&env.db_path("ws"));
    let original = create_ok(&store, "C:\\ws\\alpha", "old-name");

    let renamed = store
        .rename_explore_record("C:\\ws\\alpha", "old-name", "new-name")
        .expect("rename 应成功");

    assert_eq!(
        renamed.id, original.id,
        "in-place 改名保主键（保 source_ref 链绑定）"
    );
    assert_eq!(renamed.name, "new-name");
    assert!(
        renamed.updated_at >= original.updated_at,
        "updated_at 刷新（不早于原值）"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "old-name")
            .unwrap(),
        None,
        "原 (root, old_name) 不再命中"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "new-name")
            .unwrap(),
        Some(renamed),
        "(root, new_name) 命中"
    );
}

#[test]
fn rename目标名已存在返回err且原记录不被破坏() {
    let env = Env::new("explore-rename-conflict");
    let store = open_workspace_ok(&env.db_path("ws"));
    let keeper = create_ok(&store, "C:\\ws\\alpha", "keeper");
    create_ok(&store, "C:\\ws\\alpha", "mover");

    let result = store.rename_explore_record("C:\\ws\\alpha", "mover", "keeper");

    assert!(
        matches!(&result, Err(StoreError::Db(_))),
        "目标名已存在应 Err，实际: {result:?}"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "mover")
            .unwrap()
            .map(|r| r.name),
        Some("mover".to_owned()),
        "原记录不被破坏"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "keeper")
            .unwrap(),
        Some(keeper),
        "同名既有记录不受影响"
    );
}

#[test]
fn rename被改记录miss返回err() {
    let env = Env::new("explore-rename-miss");
    let store = open_workspace_ok(&env.db_path("ws"));

    let result = store.rename_explore_record("C:\\ws\\alpha", "ghost", "any");
    assert!(
        matches!(&result, Err(StoreError::Db(_))),
        "被改记录不存在应 Err，实际: {result:?}"
    );
}

#[test]
fn delete后find为none返回true且磁盘同名文件保留() {
    let env = Env::new("explore-delete");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_ok(&store, "C:\\ws\\alpha", "api-retry");
    // 记录对应的磁盘笔记文件（store 不触磁盘：文件由 agent 会话流程创建）
    let note = env.ws("alpha").join("api-retry.md");
    fs::write(&note, "# 探索笔记").expect("写磁盘笔记失败");

    let hit = store
        .delete_explore_record("C:\\ws\\alpha", "api-retry")
        .unwrap();

    assert!(hit, "命中删除返回 true");
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "api-retry")
            .unwrap(),
        None,
        "删除后不再命中"
    );
    assert!(
        note.exists(),
        "孤儿保留：删除记录不动磁盘文件（文件是可丢弃投影）"
    );
    assert_eq!(
        fs::read_to_string(&note).unwrap(),
        "# 探索笔记",
        "文件内容原样"
    );
}

#[test]
fn delete_miss幂等返回false() {
    let env = Env::new("explore-delete-miss");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_ok(&store, "C:\\ws\\alpha", "api-retry");

    assert!(
        !store
            .delete_explore_record("C:\\ws\\alpha", "ghost")
            .unwrap(),
        "miss 返回 false"
    );
    assert!(store
        .delete_explore_record("C:\\ws\\alpha", "api-retry")
        .unwrap());
    assert!(
        !store
            .delete_explore_record("C:\\ws\\alpha", "api-retry")
            .unwrap(),
        "重复删除幂等（二次 miss）"
    );
}

// ---------------------------------------------------------------------------
// auto-named-explore：占位建档 create(None)（draft- 前缀铸造 / 临时标题 /
// 空会话预建回写 / 同毫秒单调兜底）与 rename 同名幂等臂
// ---------------------------------------------------------------------------

/// `EXPLORE_PLACEHOLDER_PREFIX` 常量锚定：值为 `"draft-"`（与前端
/// `DRAFT_NAME_PREFIX` 双源互链——两处任一漂移即由此断言拦截）。
#[test]
fn explore_placeholder_prefix常量值为draft前缀() {
    assert_eq!(crate::EXPLORE_PLACEHOLDER_PREFIX, "draft-");
}

/// 占位名形态校验：`draft-` 前缀 + 纯数字尾段（`^draft-\d+$`），且尾段无前导
/// 零损失地可解析（kebab 天然合法：首段字母、次段数字）。
fn assert_placeholder_shape(name: &str) {
    assert!(
        name.starts_with(crate::EXPLORE_PLACEHOLDER_PREFIX),
        "占位名应以 draft- 前缀起头，实际: {name:?}"
    );
    let tail = &name[crate::EXPLORE_PLACEHOLDER_PREFIX.len()..];
    assert!(!tail.is_empty(), "前缀后应有毫秒数字尾段，实际: {name:?}");
    assert!(
        tail.bytes().all(|b| b.is_ascii_digit()),
        "尾段应为纯数字（draft-<毫秒>），实际: {name:?}"
    );
}

/// 临时标题形态校验：`yyyy-MM-dd HH:mm:ss-分析中`（UTC 秒级派生，`-` 前后
/// 皆定长数字段）。
fn assert_placeholder_title_shape(title: &str) {
    let suffix = "-分析中";
    assert!(
        title.ends_with(suffix),
        "临时标题应以 -分析中 收尾，实际: {title:?}"
    );
    let stamp = &title[..title.len() - suffix.len()];
    let bytes = stamp.as_bytes();
    assert_eq!(bytes.len(), 19, "时间戳段恰 19 字符（yyyy-MM-dd HH:mm:ss）");
    for (index, byte) in bytes.iter().enumerate() {
        let separator: Option<u8> = match index {
            4 | 7 => Some(b'-'),
            10 => Some(b' '),
            13 | 16 => Some(b':'),
            _ => None,
        };
        match separator {
            Some(expected) => assert_eq!(*byte, expected, "分隔位字符不符: {title:?}"),
            None => assert!(byte.is_ascii_digit(), "数字位应为 ASCII 数字: {title:?}"),
        }
    }
}

/// 占位建档（`create_explore_record(root, None)`）：占位名 `draft-<毫秒>` 形态
/// 合法 kebab（免二次校验口径）、`title` 为 UTC 秒级 `-分析中` 临时标题、其余
/// 建档不变量（id 正值、created_at = updated_at、promoted_to None）照常。
#[test]
fn create_none占位建档_draft前缀名与临时标题形态() {
    let env = Env::new("explore-placeholder-shape");
    let store = open_workspace_ok(&env.db_path("ws"));

    let record = store
        .create_explore_record("C:\\ws\\alpha", None)
        .expect("None 占位建档应成功");

    assert_placeholder_shape(&record.name);
    assert_placeholder_title_shape(&record.title);
    assert!(
        record.name.len() <= 128,
        "占位名 kebab 天然合法（长度亦在天花板内），实际: {name}",
        name = record.name
    );
    assert_eq!(
        record.created_at, record.updated_at,
        "新建语义 created_at = updated_at 照常"
    );
    assert!(record.created_at > 0, "入库时刻为正毫秒值");
    assert_eq!(record.promoted_to, None, "草稿态默认 promoted_to = None");
    assert_eq!(
        record.workflow_type, "requirement",
        "默认 workflow_type 照常"
    );
}

/// 占位建档同事务预建空会话并回写 `session_id`（与显式名建档同口径）。
#[test]
fn create_none占位建档_session_id预建回写且会话行同事务在库() {
    let env = Env::new("explore-placeholder-session");
    let store = open_workspace_ok(&env.db_path("ws"));

    let record = store
        .create_explore_record("C:\\ws\\alpha", None)
        .expect("None 占位建档应成功");

    let session_id = record
        .session_id
        .clone()
        .expect("占位建档同样回写 session_id（非 None）");
    let session = store
        .find_session(&session_id)
        .unwrap()
        .expect("预建空会话已落库");
    assert_eq!(session.source, "explore", "来源归属 explore");
    assert_eq!(
        session.source_ref.as_deref(),
        Some(record.id.to_string().as_str()),
        "source_ref 指向占位记录 id"
    );
    assert!(
        session.engine_session_id.is_none(),
        "空会话无引擎句柄（首轮以 Continue 开启）"
    );
    let summary = store.find_session_summary(&session_id).unwrap().unwrap();
    assert!(summary.turns.is_empty(), "空会话无轮行");
}

/// 同毫秒撞名单调兜底：同 root 连续两次 `create(None)` → 两名互异且均为
/// `draft-` 前缀（事务内 +1 重试，不依赖时钟推进）。
#[test]
fn create_none同毫秒撞名经事务内单调兜底获得互异名() {
    let env = Env::new("explore-placeholder-collision");
    let store = open_workspace_ok(&env.db_path("ws"));

    let first = store
        .create_explore_record("C:\\ws\\alpha", None)
        .expect("第一次占位建档应成功");
    let second = store
        .create_explore_record("C:\\ws\\alpha", None)
        .expect("第二次占位建档应成功");

    assert_ne!(first.name, second.name, "撞名经单调兜底获得互异名");
    assert_placeholder_shape(&first.name);
    assert_placeholder_shape(&second.name);
    assert_eq!(
        store.list_explore_records("C:\\ws\\alpha").unwrap().len(),
        2,
        "两条占位记录均已落库"
    );
}

/// 占位建档后记录可寻址：`list_explore_records` 含该记录、`find_explore_record`
/// 按占位名命中。
#[test]
fn create_none占位记录可经list与find寻址() {
    let env = Env::new("explore-placeholder-addressable");
    let store = open_workspace_ok(&env.db_path("ws"));

    let record = store
        .create_explore_record("C:\\ws\\alpha", None)
        .expect("None 占位建档应成功");

    let list = store.list_explore_records("C:\\ws\\alpha").unwrap();
    assert_eq!(list, vec![record.clone()], "清单恰含占位记录");
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", &record.name)
            .unwrap(),
        Some(record),
        "按占位名寻址命中"
    );
}

/// rename 同名幂等臂：`new_name == name` → `Ok` 且记录逐字段不变（不刷
/// updated_at 之外零漂移——幂等重入不破链）。
#[test]
fn rename同名幂等返回ok且记录不变() {
    let env = Env::new("explore-rename-idempotent");
    let store = open_workspace_ok(&env.db_path("ws"));
    let original = create_ok(&store, "C:\\ws\\alpha", "keeper-name");

    let again = store
        .rename_explore_record("C:\\ws\\alpha", "keeper-name", "keeper-name")
        .expect("同名 rename 应幂等成功");

    assert_eq!(again.id, original.id, "主键不变");
    assert_eq!(again.name, original.name, "name 不变");
    assert_eq!(again.title, original.title, "title 不变");
    assert_eq!(again.session_id, original.session_id, "会话指针不变");
    assert_eq!(again.created_at, original.created_at, "created_at 不变");
    assert!(
        again.updated_at >= original.updated_at,
        "updated_at 至少不早于原值"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "keeper-name")
            .unwrap(),
        Some(again),
        "落库可寻址"
    );
}

// ---------------------------------------------------------------------------
// explore-name-file-binding：kebab 名称口径 + title / promoted_to 操作面
//（AC-1 / AC-3 / AC-5 / AC-6；title 默认 = name、promoted_to 默认 None）
// ---------------------------------------------------------------------------

/// 裸 redb 向 explore 物表直写一行
fn inject_explore_row(path: &Path, record: &ExploreRecord) {
    assert_eq!(
        EXPLORE_RECORD_TABLE,
        native_db_table_name(
            <ExploreRecord as native_model::Model>::native_model_id(),
            <ExploreRecord as native_model::Model>::native_model_version(),
            "id"
        ),
        "explore 裸表名与 native_db 内部命名公式一致（模型版本演进时随动改写）"
    );
    let payload = native_model::encode(record).expect("编码 explore 记录失败");
    let db = redb::Database::open(path).expect("裸开 db 注入 explore 行应成功");
    let rw = db.begin_write().expect("开启注入写事务失败");
    {
        let table: redb::TableDefinition<RawNativeDbKey, &[u8]> =
            redb::TableDefinition::new(EXPLORE_RECORD_TABLE);
        let mut rows = rw.open_table(table).expect("打开 explore 物表应成功");
        rows.insert(
            RawNativeDbKey(record.id.to_be_bytes().to_vec()),
            payload.as_slice(),
        )
        .expect("注入 explore 行应成功");
    }
    rw.commit().expect("提交注入事务失败");
}

/// 合法 kebab 建档（重写）：`api-retry` / `a-b2-c` 两类合法形态建档成功 →
/// title == name、promoted_to == None、id 为 max+1 递增。
#[test]
fn create_explore_record合法kebab建档_title默认name且id递增() {
    let env = Env::new("explore-kebab-ok");
    let store = open_workspace_ok(&env.db_path("ws"));

    let first = create_ok(&store, "C:\\ws\\alpha", "api-retry");
    let second = create_ok(&store, "C:\\ws\\alpha", "a-b2-c");

    assert_eq!((first.id, second.id), (1, 2), "写事务内 max+1 分配");
    assert_eq!(first.title, "api-retry", "title 默认 = name（恒非空）");
    assert_eq!(second.title, "a-b2-c", "后续段可数字开头亦合法 kebab");
    assert_eq!(first.promoted_to, None, "草稿态默认 promoted_to = None");
    assert_eq!(second.promoted_to, None);
    assert_eq!(
        first.created_at, first.updated_at,
        "新建语义 created_at = updated_at"
    );
}

/// 非法 kebab 建档拒绝（异常）：大写 / 下划线 / 空格 / 前导数字 / 连号连字符 /
/// 尾连字符 / 空段 / 超 128 字符 → `Err` 且零写入（拒绝面零残留——AC-3）。
#[test]
fn create_explore_record非法kebab拒绝且零写入() {
    let env = Env::new("explore-kebab-bad");
    let store = open_workspace_ok(&env.db_path("ws"));
    let too_long = format!("a-{}", "b".repeat(128));
    // 恰超限一字节的 129 字符合法 kebab 形态（长度上限 128 的边界半边）
    let just_over = format!("a-{}", "b".repeat(127));

    for name in [
        "Api-Retry",  // 大写
        "api_retry",  // 下划线
        "api retry",  // 空格
        "1api",       // 前导数字
        "api--retry", // 连号连字符
        "api-",       // 尾连字符
        "-api",       // 前导连字符 / 空首段
        "api-中",     // 非 ASCII 段
        too_long.as_str(),
        just_over.as_str(),
    ] {
        let result = store.create_explore_record("C:\\ws\\alpha", Some(name));
        assert!(
            matches!(&result, Err(StoreError::Db(_))),
            "非法名 {name:?} 应 Err（kebab + 长度校验），实际: {result:?}"
        );
    }
    assert!(
        store
            .list_explore_records("C:\\ws\\alpha")
            .unwrap()
            .is_empty(),
        "全部拒绝：零写入零残留"
    );
    // 恰 128 字符（上限值）合法 kebab 建档成功——上下界夹逼
    let at_limit = format!("a-{}", "b".repeat(126));
    assert_eq!(at_limit.chars().count(), 128, "边界构造恰为上限 128");
    let at_limit_record = store
        .create_explore_record("C:\\ws\\alpha", Some(at_limit.as_str()))
        .unwrap_or_else(|e| panic!("恰 128 字符合法 kebab 应建档成功: {e}"));
    assert_eq!(at_limit_record.name, at_limit);
}

/// rename 非法 kebab 拒绝（异常）：目标名非 kebab → `Err` 且原记录 name 零改动
/// （in-place 拒绝不破链）。
#[test]
fn rename_explore_record非法kebab拒绝且原记录零改动() {
    let env = Env::new("explore-rename-bad");
    let store = open_workspace_ok(&env.db_path("ws"));
    let original = create_ok(&store, "C:\\ws\\alpha", "old-name");

    for target in ["NewName", "new_name", "new name", "1new"] {
        let result = store.rename_explore_record("C:\\ws\\alpha", "old-name", target);
        assert!(
            matches!(&result, Err(StoreError::Db(_))),
            "目标名 {target:?} 非 kebab 应 Err，实际: {result:?}"
        );
    }
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "old-name")
            .unwrap(),
        Some(original),
        "原记录零改动（name / updated_at 均未变）"
    );
}

/// rename 合法 kebab 正向（重写）：改名 → 主键 id 不变（保会话链）、
/// updated_at 刷新、title 随记录保留。
#[test]
fn rename_explore_record合法kebab保主键保title() {
    let env = Env::new("explore-rename-ok");
    let store = open_workspace_ok(&env.db_path("ws"));
    let original = create_ok(&store, "C:\\ws\\alpha", "old-name");
    let titled = store
        .set_explore_title("C:\\ws\\alpha", "old-name", "旧名标题")
        .expect("回填 title 应成功");

    let renamed = store
        .rename_explore_record("C:\\ws\\alpha", "old-name", "new-name")
        .expect("合法 kebab 改名应成功");

    assert_eq!(renamed.id, original.id, "in-place 改名保主键（保会话链）");
    assert_eq!(renamed.name, "new-name");
    assert_eq!(
        renamed.title, titled.title,
        "title 随记录保留（改名不动 title）"
    );
    assert!(
        renamed.updated_at >= titled.updated_at,
        "updated_at 刷新（不早于原值）"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "old-name")
            .unwrap(),
        None,
        "旧名不再命中"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "new-name")
            .unwrap(),
        Some(renamed),
        "新名命中"
    );
}

/// 存量非 kebab 记录仍可读（边界）：裸字节预置非 kebab 记录 → list / find
/// 照常读出（读面零 name 合法性校验——存量兼容，promote 前置拒绝归命令层）。
#[test]
fn 存量非kebab记录仍可读_list与find零校验() {
    let env = Env::new("explore-legacy-name");
    let ws_path = env.db_path("ws");
    create_ok(&open_workspace_ok(&ws_path), "C:\\ws\\alpha", "bound-topic");
    // 裸 redb 预置一条非 kebab 存量行（写口已拒，仅存量形态可达）
    let legacy = ExploreRecord {
        id: 99,
        root: "C:\\ws\\alpha".to_owned(),
        name: "Legacy_Topic".to_owned(),
        title: "Legacy_Topic".to_owned(),
        workflow_type: "requirement".to_owned(),
        promoted_to: None,
        session_id: None,
        created_at: 1_700_000_000_000,
        updated_at: 1_700_000_000_000,
    };
    inject_explore_row(&ws_path, &legacy);

    let store = open_workspace_ok(&ws_path);
    let list = store.list_explore_records("C:\\ws\\alpha").unwrap();
    assert_eq!(list.len(), 2, "存量非 kebab 记录照常入列");
    assert!(
        list.iter().any(|record| record.name == "Legacy_Topic"),
        "非 kebab 记录可读，实际: {:?}",
        list.iter().map(|r| &r.name).collect::<Vec<_>>()
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "Legacy_Topic")
            .unwrap(),
        Some(legacy),
        "find 零 name 合法性校验（存量寻址照常命中）"
    );
}

/// set_explore_title 正向（AC-5）：写 title + 刷新 updated_at，返回记录 title
/// 更新、id / name / promoted_to 不变。
#[test]
fn set_explore_title正向写title与刷新updated_at() {
    let env = Env::new("explore-set-title");
    let store = open_workspace_ok(&env.db_path("ws"));
    let original = create_ok(&store, "C:\\ws\\alpha", "api-retry");

    let updated = store
        .set_explore_title("C:\\ws\\alpha", "api-retry", "接口重试策略")
        .expect("回填 title 应成功");

    assert_eq!(updated.title, "接口重试策略", "title 更新为入参原文");
    assert_eq!(updated.id, original.id, "主键不变（保会话链）");
    assert_eq!(updated.name, original.name, "name 不变（title 独立字段）");
    assert_eq!(
        updated.promoted_to, original.promoted_to,
        "promoted_to 不变（title 回填不触 promote 打标）"
    );
    assert!(
        updated.updated_at >= original.updated_at,
        "updated_at 刷新（不早于原值）"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "api-retry")
            .unwrap(),
        Some(updated),
        "落库后可寻址读出"
    );
}

/// set_explore_title 空白拒绝（异常）：`title` 空白 → `Err`（title 恒非空单点，
/// store 不回退），记录零改动。
#[test]
fn set_explore_title空白拒绝且记录零改动() {
    let env = Env::new("explore-set-title-blank");
    let store = open_workspace_ok(&env.db_path("ws"));
    let original = create_ok(&store, "C:\\ws\\alpha", "api-retry");

    for title in ["", "   ", "\n\t"] {
        let result = store.set_explore_title("C:\\ws\\alpha", "api-retry", title);
        assert!(
            matches!(&result, Err(StoreError::Db(_))),
            "空白 title {title:?} 应 Err（title 恒非空），实际: {result:?}"
        );
    }
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "api-retry")
            .unwrap(),
        Some(original),
        "拒绝面零改动（title / updated_at 均未变）"
    );
}

/// set_explore_title miss（异常）：记录不存在 → `Err`（NotFound 语义）。
#[test]
fn set_explore_title_miss返回err() {
    let env = Env::new("explore-set-title-miss");
    let store = open_workspace_ok(&env.db_path("ws"));

    let result = store.set_explore_title("C:\\ws\\alpha", "ghost", "任意标题");
    assert!(
        matches!(&result, Err(StoreError::Db(_))),
        "记录不存在应 Err，实际: {result:?}"
    );
}

/// set_explore_workflow_type 正向（AC-9）：合法值 `"test-only"` → in-place 写
/// （主键 / name / title / promoted_to 全不变）+ 刷新 `updated_at`，返回更新记录
/// 且落库可寻址读出。
#[test]
fn set_explore_workflow_type正向写test_only与刷新updated_at() {
    let env = Env::new("explore-set-workflow-type");
    let store = open_workspace_ok(&env.db_path("ws"));
    let original = create_ok(&store, "C:\\ws\\alpha", "api-retry");
    assert_eq!(
        original.workflow_type, "requirement",
        "建档默认 workflow_type = requirement"
    );

    let updated = store
        .set_explore_workflow_type("C:\\ws\\alpha", "api-retry", "test-only")
        .expect("合法 workflow_type 回填应成功");

    assert_eq!(
        updated.workflow_type, "test-only",
        "workflow_type 更新为入参"
    );
    assert_eq!(updated.id, original.id, "主键不变（保会话链）");
    assert_eq!(updated.name, original.name, "name 不变（in-place 改列）");
    assert_eq!(
        updated.title, original.title,
        "title 不变（回填不触 title）"
    );
    assert_eq!(
        updated.promoted_to, original.promoted_to,
        "promoted_to 不变（回填不触 promote 打标）"
    );
    assert_eq!(
        updated.created_at, original.created_at,
        "created_at 不变（建档时刻锚）"
    );
    assert!(
        updated.updated_at >= original.updated_at,
        "updated_at 刷新（不早于原值）"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "api-retry")
            .unwrap(),
        Some(updated.clone()),
        "落库后可寻址读出更新形态"
    );
    assert_eq!(
        store.list_explore_records("C:\\ws\\alpha").unwrap(),
        vec![updated],
        "in-place 写不新增行（列表恒单行）"
    );
}

/// set_explore_workflow_type 大小写 / 空白 canonical（正向 / 边界）：首尾空白 +
/// 大小写混排 → trim + 小写命中合法值集并按 canonical 小写落库；幂等覆写同值 /
/// 反复覆写不报错（updated_at 单调不减）。
#[test]
fn set_explore_workflow_type大小写空白规范化与幂等覆写() {
    let cases = [
        ("Test-Only", "test-only"),
        ("  test-only  ", "test-only"),
        ("REQUIREMENT", "requirement"),
        (" Requirement ", "requirement"),
        ("\ttest-only\n", "test-only"),
    ];
    for (idx, (input, expected)) in cases.iter().enumerate() {
        let env = Env::new(&format!("explore-set-wf-canonical-{idx}"));
        let store = open_workspace_ok(&env.db_path("ws"));
        let name = format!("canonical-{idx}");
        create_ok(&store, "C:\\ws\\alpha", &name);

        let updated = store
            .set_explore_workflow_type("C:\\ws\\alpha", &name, input)
            .expect("规范化后命中应成功");

        assert_eq!(
            updated.workflow_type, *expected,
            "入参 {input:?} 落 canonical 小写值"
        );
    }

    // 幂等覆写：同值 / 反复覆写均不报错，记录恒单行
    let env = Env::new("explore-set-wf-idempotent");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_ok(&store, "C:\\ws\\alpha", "idem-topic");
    let first = store
        .set_explore_workflow_type("C:\\ws\\alpha", "idem-topic", "test-only")
        .expect("首次覆写应成功");
    let again = store
        .set_explore_workflow_type("C:\\ws\\alpha", "idem-topic", "TEST-ONLY")
        .expect("同值覆写应幂等成功");
    let back = store
        .set_explore_workflow_type("C:\\ws\\alpha", "idem-topic", "requirement")
        .expect("再覆写回 requirement 应成功");

    assert_eq!(first.workflow_type, "test-only");
    assert_eq!(again.workflow_type, "test-only", "同值覆写结果稳定");
    assert_eq!(back.workflow_type, "requirement", "可反复覆写（单向无边）");
    assert!(again.updated_at >= first.updated_at, "覆写刷新 updated_at");
    assert_eq!(
        store.list_explore_records("C:\\ws\\alpha").unwrap().len(),
        1,
        "覆写恒 in-place（零新增行）"
    );
}

/// set_explore_workflow_type 非法值拒绝（异常）：空白 / 未知值 → `Err`
///（store 自持合法值集 `{requirement, test-only}`），记录零改动。
#[test]
fn set_explore_workflow_type非法值拒绝且记录零改动() {
    let env = Env::new("explore-set-wf-invalid");
    let store = open_workspace_ok(&env.db_path("ws"));
    let original = create_ok(&store, "C:\\ws\\alpha", "api-retry");

    for workflow_type in [
        "",
        "   ",
        "\t\n",
        "bug-fix",
        "refactor",
        "test_only",
        "requirement2",
    ] {
        let result = store.set_explore_workflow_type("C:\\ws\\alpha", "api-retry", workflow_type);
        assert!(
            matches!(&result, Err(StoreError::Db(_))),
            "非法 workflow_type {workflow_type:?} 应 Err，实际: {result:?}"
        );
    }
    // 边界：超长（>1000 字符）与特殊字符（NUL / 内嵌换行 / emoji）值同拒（长度
    // 与字符集零兜底——不截断、不折叠）
    let long_unknown = "x".repeat(1200);
    let edge_cases = [
        long_unknown.as_str(),
        "requirement\u{0}",
        "test\u{0}-only",
        "require\nment",
        "test-only🚀",
    ];
    for workflow_type in edge_cases {
        let result = store.set_explore_workflow_type("C:\\ws\\alpha", "api-retry", workflow_type);
        assert!(
            matches!(&result, Err(StoreError::Db(_))),
            "超长 / 特殊字符 workflow_type {workflow_type:?} 应 Err，实际: {result:?}"
        );
    }
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "api-retry")
            .unwrap(),
        Some(original),
        "拒绝面零改动（workflow_type / updated_at 均未变）"
    );
}

/// set_explore_workflow_type miss（异常）：记录不存在 → `Err`（store 透传
/// NotFound 语义），且不新增行。
#[test]
fn set_explore_workflow_type_miss返回err() {
    let env = Env::new("explore-set-wf-miss");
    let store = open_workspace_ok(&env.db_path("ws"));

    let result = store.set_explore_workflow_type("C:\\ws\\alpha", "ghost", "test-only");
    assert!(
        matches!(&result, Err(StoreError::Db(_))),
        "记录不存在应 Err，实际: {result:?}"
    );
    assert!(
        store
            .list_explore_records("C:\\ws\\alpha")
            .unwrap()
            .is_empty(),
        "miss 路径零写入"
    );
    // root 归属错位同 miss（归属键寻址单点）
    create_ok(&store, "C:\\ws\\alpha", "api-retry");
    assert!(
        store
            .set_explore_workflow_type("C:\\ws\\beta", "api-retry", "test-only")
            .is_err(),
        "异 root 归属寻址应 miss"
    );
}

/// is_valid_workflow_type 自持合法值集（边界 / AC-9）：store 层校验不依赖
/// workflow crate（零相位表依赖）——`{requirement, test-only}` 单源、trim +
/// case-insensitive；越集 / 空白一律拒绝。
#[test]
fn set_explore_workflow_type自持合法值集不依赖workflow() {
    let env = Env::new("explore-set-wf-value-set");
    let store = open_workspace_ok(&env.db_path("ws"));
    let record = create_ok(&store, "C:\\ws\\alpha", "value-set");

    // 合法值集逐值命中（两值 + 大小写 / 空白变体），每次均落 canonical 小写
    for (value, expected) in [
        ("requirement", "requirement"),
        ("test-only", "test-only"),
        ("REQUIREMENT", "requirement"),
        ("Test-Only", "test-only"),
        (" test-only ", "test-only"),
    ] {
        let updated = store
            .set_explore_workflow_type("C:\\ws\\alpha", "value-set", value)
            .unwrap_or_else(|e| panic!("合法值 {value:?} 应命中: {e}"));
        assert_eq!(
            updated.workflow_type, expected,
            "合法值 {value:?} 落 canonical"
        );
        assert_eq!(updated.id, record.id, "覆写保主键");
    }

    // 越集值（含其它工作流类型名 / 近似值）一律拒绝，记录零改动
    store
        .set_explore_workflow_type("C:\\ws\\alpha", "value-set", "requirement")
        .expect("复位 requirement 应成功");
    for value in [
        "bug-fix",
        "feature",
        "test",
        "test-only-flow",
        "requirement-workflow",
        "",
        " ",
    ] {
        let result = store.set_explore_workflow_type("C:\\ws\\alpha", "value-set", value);
        assert!(
            result.is_err(),
            "越集值 {value:?} 应拒绝（自持合法值集单源）"
        );
    }
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "value-set")
            .unwrap()
            .map(|record| record.workflow_type),
        Some("requirement".to_owned()),
        "全部拒绝面记录 workflow_type 零改动"
    );
    assert_eq!(
        store.list_explore_records("C:\\ws\\alpha").unwrap().len(),
        1,
        "校验全在写前（拒绝面零新增行）"
    );
}

/// mark_explore_promoted 正向（AC-6）：`promoted_to = Some(change_id)` + 刷新
/// updated_at，返回记录 promoted_to 就位；主键 / name / title 不变（记录保留）。
#[test]
fn mark_explore_promoted正向打标且保主键保链() {
    let env = Env::new("explore-mark-promoted");
    let store = open_workspace_ok(&env.db_path("ws"));
    let original = create_ok(&store, "C:\\ws\\alpha", "api-retry");

    let marked = store
        .mark_explore_promoted("C:\\ws\\alpha", "api-retry", "chg-018f3a-0001")
        .expect("打标应成功");

    assert_eq!(
        marked.promoted_to.as_deref(),
        Some("chg-018f3a-0001"),
        "promoted_to 指向 change id 身份锚"
    );
    assert_eq!(marked.id, original.id, "主键不变（记录 MUST NOT 删）");
    assert_eq!(marked.name, original.name);
    assert_eq!(marked.title, original.title);
    assert!(
        marked.updated_at >= original.updated_at,
        "updated_at 刷新（不早于原值）"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "api-retry")
            .unwrap()
            .map(|record| record.promoted_to),
        Some(Some("chg-018f3a-0001".to_owned())),
        "落库后可寻址读出（记录保留）"
    );
}

/// mark_explore_promoted 已 promoted 拒绝（异常）：二次打标 → `Err`（不静默
/// 覆写），原打标值零改动。
#[test]
fn mark_explore_promoted已promoted二次打标拒绝() {
    let env = Env::new("explore-mark-twice");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_ok(&store, "C:\\ws\\alpha", "api-retry");
    let first = store
        .mark_explore_promoted("C:\\ws\\alpha", "api-retry", "chg-1")
        .expect("首次打标应成功");

    let result = store.mark_explore_promoted("C:\\ws\\alpha", "api-retry", "chg-2");
    assert!(
        matches!(&result, Err(StoreError::Db(_))),
        "已 promoted 二次打标应 Err（不静默覆写），实际: {result:?}"
    );
    assert_eq!(
        store
            .find_explore_record("C:\\ws\\alpha", "api-retry")
            .unwrap(),
        Some(first),
        "原打标值零改动"
    );
}

/// mark_explore_promoted miss（异常）：记录不存在 → `Err`。
#[test]
fn mark_explore_promoted_miss返回err() {
    let env = Env::new("explore-mark-miss");
    let store = open_workspace_ok(&env.db_path("ws"));

    let result = store.mark_explore_promoted("C:\\ws\\alpha", "ghost", "chg-1");
    assert!(
        matches!(&result, Err(StoreError::Db(_))),
        "记录不存在应 Err，实际: {result:?}"
    );
}

/// list / find 信封零改动（持衡）：清单 / 寻址 API 签名与返回面零改动，
/// title / promotedTo 随 DTO 出线不新增信封维度。
#[test]
fn list与find信封零改动_title与promoted_to随dto出线() {
    let env = Env::new("explore-envelope");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_ok(&store, "C:\\ws\\alpha", "api-retry");
    store
        .set_explore_title("C:\\ws\\alpha", "api-retry", "接口重试策略")
        .expect("回填应成功");
    store
        .mark_explore_promoted("C:\\ws\\alpha", "api-retry", "chg-9")
        .expect("打标应成功");

    let list = store.list_explore_records("C:\\ws\\alpha").unwrap();
    assert_eq!(list.len(), 1, "清单返回面不变（单条）");
    assert_eq!(list[0].title, "接口重试策略", "title 随 DTO 出线");
    assert_eq!(list[0].promoted_to.as_deref(), Some("chg-9"));
    let found = store
        .find_explore_record("C:\\ws\\alpha", "api-retry")
        .unwrap()
        .expect("寻址命中");
    assert_eq!(found, list[0], "find 与 list 逐字段同源");

    // serde camelCase 线面：ExploreRecord 出线含 title / promotedTo 两键
    let value = serde_json::to_value(&list[0]).expect("serde 出线应成功");
    assert_eq!(value["title"], serde_json::json!("接口重试策略"));
    assert_eq!(value["promotedTo"], serde_json::json!("chg-9"));
    assert_eq!(value["name"], serde_json::json!("api-retry"), "name 恒裸名");
}

// ---------------------------------------------------------------------------
// delete_explore_record：级联圈定自 runs 平移至会话（AC-11 级联半边）
// ---------------------------------------------------------------------------

/// 级联回归：删除记录时其名下归属会话（source=explore 且 source_ref=记录 id）
/// 及其转录与轮统计行随记录同事务删除——id 仍是幸存行上 max+1 的可复用计数，
/// 但悬空 source_ref 已随会话删除，新建记录即使复用被删 id，归属圈定也不再
/// 捞到旧聊天。
#[test]
fn 删除记录级联清掉归属会话与其转录与轮统计行且复用id不错链() {
    let env = Env::new("explore-delete-cascade");
    let store = open_workspace_ok(&env.db_path("ws"));
    let _a = create_ok(&store, "C:\\ws\\alpha", "old-topic");
    let b = create_ok(&store, "C:\\ws\\alpha", "to-be-deleted");
    // 被删记录名下已有一段 agent 聊天（source_ref = b.id 十进制串）及其转录与轮行
    let session_id = "ses-cascade-bound";
    store
        .create_session(&session_record(
            session_id,
            "explore",
            Some(&b.id.to_string()),
        ))
        .expect("落归属会话行");
    store
        .append_session_events(
            session_id,
            &[
                stamped(0, run_started_kind()),
                stamped(1, message_kind(AgentMessageRole::Assistant)),
            ],
        )
        .expect("落转录");
    let turn = store
        .begin_agent_turn(session_id, 1727000000000)
        .expect("开轮行");

    assert!(
        store
            .delete_explore_record("C:\\ws\\alpha", "to-be-deleted")
            .unwrap(),
        "命中删除返回 true"
    );
    // 归属会话 + 其转录 + 轮统计行同事务删
    assert!(
        store.find_session(session_id).unwrap().is_none(),
        "归属会话随记录级联删除"
    );
    assert!(
        store.list_session_events(session_id).unwrap().is_empty(),
        "名下转录随记录级联删除"
    );
    let summaries = store.list_sessions(None, None).unwrap();
    assert!(
        summaries.iter().all(|summary| summary.row.id != session_id),
        "轮统计行随会话级联删除（清单无该会话轮行）"
    );
    assert!(
        summaries
            .iter()
            .all(|summary| summary.turns.iter().all(|row| row.turn_id != turn.id)),
        "轮统计行行级联删除"
    );

    // 复用 id 后：不捞旧聊天——名下只剩新记录预建的空会话，无转录无轮行
    let c = create_ok(&store, "C:\\ws\\alpha", "combine-agent-and-explore-chat");
    assert_eq!(
        c.id, b.id,
        "max+1 在幸存行上计算，id 仍会复用（级联后无害）"
    );
    let rebound = store
        .list_sessions(Some("explore"), Some(&c.id.to_string()))
        .unwrap();
    assert!(
        rebound
            .iter()
            .all(|summary| summary.turns.is_empty() && summary.stats.turn_count == 0),
        "新记录名下仅预建空会话（零转录零轮行）——不捞旧聊天"
    );
    for summary in &rebound {
        assert!(
            store
                .list_session_events(&summary.row.id)
                .unwrap()
                .is_empty(),
            "预建空会话无转录"
        );
    }
}

/// 级联只圈 (source=explore, source_ref=本记录 id)：debug 来源同定位串、
/// 其他 source_ref 的 explore 会话及其转录与轮行不波及。
#[test]
fn 级联删除不波及无关会话与转录与轮行() {
    let env = Env::new("explore-delete-cascade-scope");
    let store = open_workspace_ok(&env.db_path("ws"));
    let doomed = create_ok(&store, "C:\\ws\\alpha", "to-be-deleted");
    let keeper = create_ok(&store, "C:\\ws\\alpha", "keeper-topic");

    // 被删记录名下归属会话
    let bound = "ses-cascade-doomed";
    store
        .create_session(&session_record(
            bound,
            "explore",
            Some(&doomed.id.to_string()),
        ))
        .expect("落归属会话行");
    store
        .append_session_events(bound, &[stamped(0, run_started_kind())])
        .expect("落转录");
    let _bound_turn = store.begin_agent_turn(bound, 100).expect("开轮行");

    // 干扰一：同 source_ref 不同 source（debug 来源同定位串）
    let debug_session = "ses-cascade-debug";
    store
        .create_session(&session_record(
            debug_session,
            "debug",
            Some(&doomed.id.to_string()),
        ))
        .expect("落 debug 会话行");
    store
        .append_session_events(debug_session, &[stamped(0, run_started_kind())])
        .expect("落转录");
    let debug_turn = store.begin_agent_turn(debug_session, 200).expect("开轮行");

    // 干扰二：同 source 不同 source_ref（另一 explore 记录名下）
    let other_session = "ses-cascade-keeper";
    store
        .create_session(&session_record(
            other_session,
            "explore",
            Some(&keeper.id.to_string()),
        ))
        .expect("落隔壁会话行");
    store
        .append_session_events(other_session, &[stamped(0, run_started_kind())])
        .expect("落转录");
    let other_turn = store.begin_agent_turn(other_session, 300).expect("开轮行");

    assert!(store
        .delete_explore_record("C:\\ws\\alpha", "to-be-deleted")
        .unwrap());

    // 被删记录名下会话与转录与轮行清空
    assert!(store.find_session(bound).unwrap().is_none());
    assert!(store.list_session_events(bound).unwrap().is_empty());

    // 无关会话存活（记录 + 转录 + 轮行）
    for (survivor, turn_id) in [
        (debug_session, debug_turn.id),
        (other_session, other_turn.id),
    ] {
        let summary = store
            .list_sessions(None, None)
            .unwrap()
            .into_iter()
            .find(|summary| summary.row.id == survivor)
            .unwrap_or_else(|| panic!("无关会话 {survivor} 存活"));
        assert_eq!(
            store.list_session_events(survivor).unwrap().len(),
            1,
            "无关会话转录存活: {survivor}"
        );
        assert!(
            summary.turns.iter().any(|row| row.turn_id == turn_id),
            "无关会话轮行存活: {survivor}"
        );
    }
    // 隔壁归属圈定不受牵连（预建空会话 + 显式播种会话，两行）
    assert_eq!(
        store
            .list_sessions(Some("explore"), Some(&keeper.id.to_string()))
            .unwrap()
            .len(),
        2,
        "隔壁记录归属会话仍可圈定（建档预建 + 显式播种）"
    );
}

/// 级联固定锚 = 记录 `session_id` **指针**：会话 `source_ref` 缺席（前端发起
/// 会话恒不传 source_ref）仍随指针级联——这是 `source_ref` 圈定漏删的回归锚。
/// 并集半边：`source_ref` 归属本记录但不被指针指向的存量残留一并清理；他人链
/// 会话原样存活。
#[test]
fn 级联按session_id指针圈定_source_ref缺席仍删且他人链保留() {
    let env = Env::new("explore-delete-anchor");
    let ws_path = env.db_path("ws");
    let store = open_workspace_ok(&ws_path);

    // ① 指针指向的会话：source_ref 缺席（模拟前端 agent_start 发起、provenance
    //    不带 source_ref 的形态——旧 source_ref 圈定会漏删它）
    let pointed = "ses-anchor-pointed";
    store
        .create_session(&session_record(pointed, "explore", None))
        .expect("落指针会话行（source_ref 缺席）");
    store
        .append_session_events(pointed, &[stamped(0, run_started_kind())])
        .expect("落转录");
    let pointed_turn = store.begin_agent_turn(pointed, 100).expect("开轮行");

    // ② source_ref 归属本记录、但不被指针指向（旧数据多链残留）→ 一并清理
    let legacy = "ses-anchor-legacy";
    store
        .create_session(&session_record(legacy, "explore", Some("50")))
        .expect("落存量归属会话行");
    store
        .append_session_events(legacy, &[stamped(0, run_started_kind())])
        .expect("落转录");
    store.begin_agent_turn(legacy, 150).expect("开轮行");

    // ③ 他人链（source_ref 指向别的记录 id、也不被指针指向）→ 原样存活
    let stranger = "ses-anchor-stranger";
    store
        .create_session(&session_record(stranger, "explore", Some("99")))
        .expect("落他人链会话行");
    store
        .append_session_events(stranger, &[stamped(0, run_started_kind())])
        .expect("落转录");
    let stranger_turn = store.begin_agent_turn(stranger, 200).expect("开轮行");

    // 记录 session_id 指针 → ①（裸注入需独占 redb：先关库，注入后重开）
    drop(store);
    let record = ExploreRecord {
        id: 50,
        root: "C:\\ws\\alpha".to_owned(),
        name: "anchor-topic".to_owned(),
        title: "anchor-topic".to_owned(),
        workflow_type: "requirement".to_owned(),
        promoted_to: None,
        session_id: Some(pointed.to_owned()),
        created_at: 1_700_000_000_000,
        updated_at: 1_700_000_000_000,
    };
    inject_explore_row(&ws_path, &record);
    let store = open_workspace_ok(&ws_path);

    assert!(
        store
            .delete_explore_record("C:\\ws\\alpha", "anchor-topic")
            .unwrap(),
        "命中删除返回 true"
    );

    // ① 指针会话（source_ref 缺席）随指针级联：会话 + 转录 + 轮行同事务消失
    assert!(
        store.find_session(pointed).unwrap().is_none(),
        "指针指向的会话级联删除（source_ref 缺席不豁免）"
    );
    assert!(
        store.list_session_events(pointed).unwrap().is_empty(),
        "指针会话转录级联删除"
    );
    assert!(
        store
            .list_sessions(None, None)
            .unwrap()
            .iter()
            .all(|summary| summary
                .turns
                .iter()
                .all(|row| row.turn_id != pointed_turn.id)),
        "指针会话轮行级联删除"
    );

    // ② 存量归属残留一并清理（source_ref 半边兜底）
    assert!(
        store.find_session(legacy).unwrap().is_none(),
        "source_ref 归属本记录的存量残留随记录清理"
    );

    // ③ 他人链原样存活（记录 + 转录 + 轮行）
    assert!(
        store.find_session(stranger).unwrap().is_some(),
        "他人链会话保留（非本记录链）"
    );
    assert_eq!(
        store.list_session_events(stranger).unwrap().len(),
        1,
        "他人链会话转录存活"
    );
    assert!(
        store
            .list_sessions(None, None)
            .unwrap()
            .iter()
            .any(|summary| summary
                .turns
                .iter()
                .any(|row| row.turn_id == stranger_turn.id)),
        "他人链会话轮行存活"
    );
}

// ---------------------------------------------------------------------------
// agent 管理操作面（user 维度，全局库）：provider upsert / remove / list /
// find。tempdir 真开全局库（存储层不 mock 惯例），全部断言经公共 API。
// ---------------------------------------------------------------------------

/// 三档模型 fixture（三档可区分值，供逐字段与消费半边断言）。
fn fixture_tiers() -> AgentModelTiers {
    AgentModelTiers {
        high: "m-high".to_owned(),
        medium: "m-medium".to_owned(),
        low: "m-low".to_owned(),
    }
}

fn fixture_provider(name: &str) -> AgentProviderRecord {
    AgentProviderRecord::new(
        name.to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        "sk-live-1234567890".to_owned(),
        fixture_tiers(),
        None,
        None,
    )
}

fn upsert_provider_ok(store: &Store, provider: AgentProviderRecord) -> AgentProviderRecord {
    store
        .upsert_agent_provider(provider)
        .unwrap_or_else(|e| panic!("upsert_agent_provider 应成功: {e}"))
}

fn fixture_agent(
    name: &str,
    engine: AgentEngineKind,
    provider_id: Option<i64>,
) -> AgentInstanceRecord {
    AgentInstanceRecord::new(name.to_owned(), engine, provider_id)
}

fn upsert_agent_ok(store: &Store, agent: AgentInstanceRecord) -> AgentInstanceRecord {
    store
        .upsert_agent_instance(agent)
        .unwrap_or_else(|e| panic!("upsert_agent_instance 应成功: {e}"))
}

#[test]
fn provider_upsert新建_max加1分配id从1起_返回落库记录且清单可读() {
    let env = Env::new("mgmt-provider-new");
    let store = open_global_ok(&env.db_path("global"));

    let saved = upsert_provider_ok(&store, fixture_provider("端点甲"));

    assert_eq!(saved.id, 1, "空库新建 max+1 分配 id=1");
    assert_eq!(saved.name, "端点甲");
    assert_eq!(saved.api_key, "sk-live-1234567890", "返回落库记录含全字段");
    assert_eq!(
        store.list_agent_providers().unwrap(),
        vec![saved.clone()],
        "list_agent_providers 可读同记录"
    );
    // 直查命中同记录（save 回填原值的消费半边）
    assert_eq!(store.find_agent_provider(saved.id).unwrap(), Some(saved));
}

#[test]
fn provider_upsert同名重复新建err_清单不产生第二条() {
    let env = Env::new("mgmt-provider-dup");
    let store = open_global_ok(&env.db_path("global"));
    let first = upsert_provider_ok(&store, fixture_provider("端点甲"));

    let result = store.upsert_agent_provider(fixture_provider("端点甲"));

    let err = match result {
        Err(e) => e,
        Ok(_) => panic!("同 name 重复新建应 Err（单写事务内查重）"),
    };
    assert!(
        err.to_string().contains("端点甲"),
        "错误串含 name 语境，实际: {err}"
    );
    assert_eq!(
        store.list_agent_providers().unwrap(),
        vec![first],
        "失败无副作用：清单不产生第二条"
    );
}

#[test]
fn provider_upsert_name空白err_api_key空串允许落库() {
    let env = Env::new("mgmt-provider-blank");
    let store = open_global_ok(&env.db_path("global"));

    for name in ["", "   ", "\n\t "] {
        let result = store.upsert_agent_provider(fixture_provider(name));
        assert!(
            matches!(&result, Err(StoreError::Db(_))),
            "name 空白 {name:?} 应 Err（空白校验拒绝），实际: {result:?}"
        );
    }
    assert!(
        store.list_agent_providers().unwrap().is_empty(),
        "全部拒绝：不产生任何记录"
    );

    // api_key 空串允许落库（新建语义无原值可保）
    let blank_key = AgentProviderRecord::new(
        "空key端点".to_owned(),
        AgentProviderProtocol::Openai,
        "https://api.example.com/v1".to_owned(),
        String::new(),
        fixture_tiers(),
        None,
        None,
    );
    let saved = upsert_provider_ok(&store, blank_key);
    assert_eq!(saved.api_key, "", "api_key 空串原样落库");
}

#[test]
fn provider_upsert更新整行替换_id不变且查重排除自身() {
    let env = Env::new("mgmt-provider-update");
    let store = open_global_ok(&env.db_path("global"));
    let first = upsert_provider_ok(&store, fixture_provider("端点甲"));

    // 保留原名更新其他字段：查重排除自身，不误报重名
    let mut updated = fixture_provider("端点甲");
    updated.id = first.id;
    updated.base_url = "https://changed.example.com/v1".to_owned();
    updated.api_key = "sk-new-key-999".to_owned();
    updated.models = AgentModelTiers {
        high: "new-high".to_owned(),
        medium: "new-medium".to_owned(),
        low: "new-low".to_owned(),
    };
    let saved = upsert_provider_ok(&store, updated);

    assert_eq!(saved.id, first.id, "更新臂 id 不变");
    assert_eq!(
        saved.base_url, "https://changed.example.com/v1",
        "整行替换生效"
    );
    assert_eq!(saved.api_key, "sk-new-key-999");
    assert_eq!(saved.models.high, "new-high");
    assert_eq!(store.list_agent_providers().unwrap(), vec![saved]);
}

#[test]
fn provider_upsert更新为他人已占name_err_两条记录均原样() {
    let env = Env::new("mgmt-provider-conflict");
    let store = open_global_ok(&env.db_path("global"));
    let alpha = upsert_provider_ok(&store, fixture_provider("甲"));
    let beta = upsert_provider_ok(&store, fixture_provider("乙"));

    // 甲更新为乙的 name：Err 且两条记录均原样（不产生半更新）
    let mut renamed = fixture_provider("乙");
    renamed.id = alpha.id;
    let result = store.upsert_agent_provider(renamed);

    assert!(
        result.is_err(),
        "更新为他人已占 name 应 Err，实际: {result:?}"
    );
    let listed = store.list_agent_providers().unwrap();
    assert_eq!(listed, vec![alpha, beta], "两条记录均原样");
}

#[test]
fn provider_id分配_连续新建严格递增_删除最大id后新建复用槽位() {
    let env = Env::new("mgmt-provider-ids");
    let store = open_global_ok(&env.db_path("global"));
    let first = upsert_provider_ok(&store, fixture_provider("甲"));
    let second = upsert_provider_ok(&store, fixture_provider("乙"));
    let third = upsert_provider_ok(&store, fixture_provider("丙"));
    assert_eq!(
        (first.id, second.id, third.id),
        (1, 2, 3),
        "连续新建 max+1 严格递增"
    );

    // 删除最大 id 记录后新建复用该槽位（max+1 口径、无永久计数器）
    assert!(store.remove_agent_provider(third.id).unwrap());
    let reused = upsert_provider_ok(&store, fixture_provider("丁"));
    assert_eq!(reused.id, third.id, "删除表尾后新建复用 max+1 槽位");
}

#[test]
fn remove_agent_provider被agent引用时err含引用方name_两类记录均原样保留() {
    let env = Env::new("mgmt-provider-refused");
    let store = open_global_ok(&env.db_path("global"));
    let provider = upsert_provider_ok(&store, fixture_provider("被引用端点"));
    let agent = upsert_agent_ok(
        &store,
        fixture_agent("引用方agent", AgentEngineKind::Sdk, Some(provider.id)),
    );

    let result = store.remove_agent_provider(provider.id);

    let err = result.expect_err("被 agent 引用时应 Err（引用完整性）");
    assert!(
        err.to_string().contains("引用方agent"),
        "错误串含引用方 name 提示，实际: {err}"
    );
    // 不级联不静默删除：两类记录均原样保留
    assert_eq!(
        store.list_agent_providers().unwrap(),
        vec![provider],
        "provider 原样保留"
    );
    assert_eq!(
        store.list_agent_instances().unwrap(),
        vec![agent],
        "agent 原样保留"
    );
}

#[test]
fn remove_agent_provider未被引用命中删除ok_true且清单不再含该项() {
    let env = Env::new("mgmt-provider-remove");
    let store = open_global_ok(&env.db_path("global"));
    let provider = upsert_provider_ok(&store, fixture_provider("可删端点"));

    let hit = store.remove_agent_provider(provider.id).unwrap();

    assert!(hit, "命中删除返回 true");
    assert!(
        store.list_agent_providers().unwrap().is_empty(),
        "清单不再含该项"
    );
}

#[test]
fn remove_agent_provider_miss幂等ok_false且库内容不变() {
    let env = Env::new("mgmt-provider-remove-miss");
    let store = open_global_ok(&env.db_path("global"));
    let provider = upsert_provider_ok(&store, fixture_provider("在库端点"));

    let hit = store.remove_agent_provider(999).unwrap();

    assert!(!hit, "miss 幂等返回 false");
    assert_eq!(
        store.list_agent_providers().unwrap(),
        vec![provider],
        "库内容不变"
    );
}

#[test]
fn provider清单主键id升序与添加顺序无关_两次调用序稳定确定() {
    let env = Env::new("mgmt-provider-order");
    let store = open_global_ok(&env.db_path("global"));
    // 刻意乱序添加
    let gamma = upsert_provider_ok(&store, fixture_provider("丙"));
    let alpha = upsert_provider_ok(&store, fixture_provider("甲"));
    let beta = upsert_provider_ok(&store, fixture_provider("乙"));

    let first = store.list_agent_providers().unwrap();
    let second = store.list_agent_providers().unwrap();

    let ids: Vec<i64> = first.iter().map(|record| record.id).collect();
    // 丙先插入（id=1）、甲次之（id=2）、乙最后（id=3）：清单按主键 id 升序，
    // 与添加顺序无关
    assert_eq!(
        ids,
        vec![gamma.id, alpha.id, beta.id],
        "主键 id 升序自然序，与添加顺序无关"
    );
    assert_eq!(first, second, "两次调用序稳定确定");
}

#[test]
fn provider空库list空向量_find对不存在与0与负数与i64max均none() {
    let env = Env::new("mgmt-provider-find-edge");
    let store = open_global_ok(&env.db_path("global"));

    assert!(
        store.list_agent_providers().unwrap().is_empty(),
        "空库 list 返回空向量"
    );
    for id in [404, 0, -1, i64::MAX] {
        assert_eq!(
            store.find_agent_provider(id).unwrap(),
            None,
            "find_agent_provider({id}) 不存在返回 None 不报错"
        );
    }
}

// ---------------------------------------------------------------------------
// agent 实例操作面：engine 约束、name 查重、workspace 默认选择（单行写读切
// 换 / per-root 隔离 / 删除跨库清引用）、默认候选校验
// ---------------------------------------------------------------------------

#[test]
fn agent_upsert_sdk新建与更新照常ok_更新整行替换不改id() {
    let env = Env::new("mgmt-agent-engine");
    let store = open_global_ok(&env.db_path("global"));
    let provider = upsert_provider_ok(&store, fixture_provider("端点"));

    // sdk 引擎选存量 provider 新建保存成功（表尾 max+1 分配）
    let sdk = upsert_agent_ok(
        &store,
        fixture_agent("sdk实例", AgentEngineKind::Sdk, Some(provider.id)),
    );
    assert_eq!(sdk.provider_id, Some(provider.id));
    assert_eq!(sdk.id, 1, "表尾 max+1 分配（id 自 1 起）");

    // 更新臂（id>0）照常整行替换
    let mut renamed = fixture_agent("改名后", AgentEngineKind::Sdk, Some(provider.id));
    renamed.id = sdk.id;
    let updated = upsert_agent_ok(&store, renamed);
    assert_eq!(updated.id, sdk.id, "更新 id 不变");
    assert_eq!(updated.name, "改名后");
    assert_eq!(
        store.list_agent_instances().unwrap(),
        vec![updated],
        "清单读回一致"
    );
}

#[test]
fn agent_upsert_sdk缺provider_err_悬空引用err() {
    let env = Env::new("mgmt-agent-sdk-require");
    let store = open_global_ok(&env.db_path("global"));
    let provider = upsert_provider_ok(&store, fixture_provider("端点"));

    // sdk 引擎 provider_id=None Err
    let missing =
        store.upsert_agent_instance(fixture_agent("sdk缺provider", AgentEngineKind::Sdk, None));
    let err = missing.expect_err("sdk 引擎 provider_id=None 应 Err");
    assert!(
        err.to_string().contains("sdk缺provider"),
        "错误串含 name 语境，实际: {err}"
    );

    // sdk 悬空引用（provider_id 指向不存在的 provider id）Err
    let dangling =
        store.upsert_agent_instance(fixture_agent("sdk悬空", AgentEngineKind::Sdk, Some(999)));
    let err = dangling.expect_err("sdk 悬空引用应 Err");
    assert!(
        err.to_string().contains("999"),
        "错误串含 provider id 语境，实际: {err}"
    );

    assert!(
        store.list_agent_instances().unwrap().is_empty(),
        "失败无副作用：不产生任何 agent 记录"
    );
    assert_eq!(
        store.list_agent_providers().unwrap(),
        vec![provider],
        "悬空引用拒绝不影响 provider 存量"
    );
}

#[test]
fn agent_upsert_name查重_同name重复新建与更新撞名err_name空白err() {
    let env = Env::new("mgmt-agent-dup");
    let store = open_global_ok(&env.db_path("global"));
    let provider = upsert_provider_ok(&store, fixture_provider("端点"));
    let first = upsert_agent_ok(
        &store,
        fixture_agent("同名实例", AgentEngineKind::Sdk, Some(provider.id)),
    );

    // 同 name 重复新建 Err
    let dup_new = store.upsert_agent_instance(fixture_agent(
        "同名实例",
        AgentEngineKind::Sdk,
        Some(provider.id),
    ));
    assert!(dup_new.is_err(), "同 name 重复新建应 Err");

    // 更新撞名 Err
    let second = upsert_agent_ok(
        &store,
        fixture_agent("另一实例", AgentEngineKind::Sdk, Some(provider.id)),
    );
    let mut renamed = fixture_agent("同名实例", AgentEngineKind::Sdk, Some(provider.id));
    renamed.id = second.id;
    let dup_update = store.upsert_agent_instance(renamed);
    assert!(dup_update.is_err(), "更新撞名应 Err");

    // name 空白 Err
    for name in ["", "  "] {
        let blank = store.upsert_agent_instance(fixture_agent(
            name,
            AgentEngineKind::Sdk,
            Some(provider.id),
        ));
        assert!(
            matches!(&blank, Err(StoreError::Db(_))),
            "name 空白应 Err，实际: {blank:?}"
        );
    }

    assert_eq!(
        store.list_agent_instances().unwrap(),
        vec![first, second],
        "失败无副作用：两条记录原样"
    );
}

#[test]
fn remove_agent_instance_miss幂等okfalse_删非默认行不影响清单其余记录() {
    let env = Env::new("mgmt-agent-remove-miss");
    let store = open_global_ok(&env.db_path("global"));
    let provider = upsert_provider_ok(&store, fixture_provider("端点"));
    let kept = upsert_agent_ok(
        &store,
        fixture_agent("保留", AgentEngineKind::Sdk, Some(provider.id)),
    );
    let other = upsert_agent_ok(
        &store,
        fixture_agent("待删", AgentEngineKind::Sdk, Some(provider.id)),
    );

    assert!(
        !store.remove_agent_instance(999).unwrap(),
        "miss 幂等返回 false"
    );
    assert!(store.remove_agent_instance(other.id).unwrap());
    assert_eq!(
        store.list_agent_instances().unwrap(),
        vec![kept],
        "删除仅移除目标行"
    );
}

#[test]
fn workspace默认agent_无行none_写读切换_clear幂等() {
    let env = Env::new("ws-default-roundtrip");
    let ws = open_workspace_ok(&env.db_path("ws"));

    assert_eq!(
        ws.default_agent_instance_id().unwrap(),
        None,
        "无行 = 未设置"
    );
    ws.set_default_agent_instance_id(3).unwrap();
    assert_eq!(ws.default_agent_instance_id().unwrap(), Some(3));
    ws.set_default_agent_instance_id(7).unwrap();
    assert_eq!(
        ws.default_agent_instance_id().unwrap(),
        Some(7),
        "切换即单行覆盖（旧值不留）"
    );

    assert!(
        !ws.clear_default_agent_instance(3).unwrap(),
        "指向他人：不清"
    );
    assert_eq!(ws.default_agent_instance_id().unwrap(), Some(7));
    assert!(ws.clear_default_agent_instance(7).unwrap(), "命中：清除");
    assert_eq!(ws.default_agent_instance_id().unwrap(), None);
    assert!(
        !ws.clear_default_agent_instance(7).unwrap(),
        "无行：幂等 false"
    );
}

#[test]
fn workspace默认agent_per_root隔离_读不建库文件_写可建库() {
    let env = StoresEnv::new("ws-default-isolation");
    let stores = env.open();
    let root_a = env.root_of("a");
    let root_b = env.root_of("b");

    assert_eq!(
        stores.default_agent_instance_for_root(&root_a).unwrap(),
        None,
        "未设置读回 None"
    );
    assert!(
        env.workspace_db_files().is_empty(),
        "读语义不创建 workspace 库文件"
    );

    stores
        .set_default_agent_instance_for_root(&root_a, 5)
        .unwrap();
    assert_eq!(
        stores.default_agent_instance_for_root(&root_a).unwrap(),
        Some(5)
    );
    assert_eq!(
        stores.default_agent_instance_for_root(&root_b).unwrap(),
        None,
        "异 root 默认隔离（A 的设置不影响 B）"
    );
    assert_eq!(
        env.workspace_db_files().len(),
        1,
        "写语义可创建对应 workspace 库文件"
    );
}

#[test]
fn workspacestores删除agent_清已落盘workspace引用且不新建库文件_miss幂等() {
    let env = StoresEnv::new("ws-default-cleanup");
    let stores = env.open();
    let provider = upsert_provider_ok(stores.global(), fixture_provider("端点"));
    let agent = upsert_agent_ok(
        stores.global(),
        fixture_agent("甲默认", AgentEngineKind::Sdk, Some(provider.id)),
    );
    let other = upsert_agent_ok(
        stores.global(),
        fixture_agent("乙默认", AgentEngineKind::Sdk, Some(provider.id)),
    );
    let dir_a = env.ws("a");
    let dir_b = env.ws("b");
    add_ok(stores.global(), &dir_a);
    add_ok(stores.global(), &dir_b);
    let root_a = dir_a.to_string_lossy().into_owned();
    let root_b = dir_b.to_string_lossy().into_owned();
    stores
        .set_default_agent_instance_for_root(&root_a, agent.id)
        .unwrap();
    stores
        .set_default_agent_instance_for_root(&root_b, other.id)
        .unwrap();
    let files_before = env.workspace_db_files();

    assert!(
        !stores.remove_agent_instance(999).unwrap(),
        "global miss 幂等 false"
    );
    assert!(stores.remove_agent_instance(agent.id).unwrap());

    assert_eq!(
        stores.default_agent_instance_for_root(&root_a).unwrap(),
        None,
        "A 的默认引用被清除"
    );
    assert_eq!(
        stores.default_agent_instance_for_root(&root_b).unwrap(),
        Some(other.id),
        "B 的默认不受影响"
    );
    assert_eq!(
        env.workspace_db_files(),
        files_before,
        "清理不新建 workspace 库文件"
    );
}

#[test]
fn 删除全局agent不为已注册未打开的workspace新建库文件() {
    let env = StoresEnv::new("ws-default-no-create");
    let stores = env.open();
    let dir = env.ws("registered-only");
    add_ok(stores.global(), &dir);
    let provider = upsert_provider_ok(stores.global(), fixture_provider("端点"));
    let agent = upsert_agent_ok(
        stores.global(),
        fixture_agent("待删", AgentEngineKind::Sdk, Some(provider.id)),
    );

    assert!(stores.remove_agent_instance(agent.id).unwrap());

    assert!(
        env.workspace_db_files().is_empty(),
        "已注册但未打开的工作区不因删除新建库文件"
    );
}

#[test]
fn validate_default_agent_instance_存在非cli_ok_miss与cli_err() {
    let env = Env::new("mgmt-agent-default-validate");
    let global_path = env.db_path("global");
    preset_cli_row(&global_path, 9, "默认cli");
    let store = open_global_ok(&global_path);
    let provider = upsert_provider_ok(&store, fixture_provider("端点"));
    let sdk = upsert_agent_ok(
        &store,
        fixture_agent("sdk实例", AgentEngineKind::Sdk, Some(provider.id)),
    );

    assert!(
        store.validate_default_agent_instance(sdk.id).is_ok(),
        "sdk 实例通过候选校验"
    );
    let err = store
        .validate_default_agent_instance(9)
        .expect_err("cli 目标应拒");
    assert!(
        matches!(&err, StoreError::Db(message) if message == CLI_TENANT_RETIRED),
        "Cli 拒面载荷逐字 CLI_TENANT_RETIRED，实际: {err:?}"
    );
    for id in [0_i64, -1, i64::MAX] {
        let err = store
            .validate_default_agent_instance(id)
            .expect_err("miss id 应 Err");
        assert!(
            err.to_string().contains(&id.to_string()),
            "Err 携 id 语境，实际: {err}"
        );
    }
}

// ---------------------------------------------------------------------------
// 拒 Cli 写面（DD5 / AC-5）：upsert 双口 + set_default 拒目标 + 零写入
// ---------------------------------------------------------------------------

/// 预置存量 cli 实例行（native_db 裸构造绕过 store 写入口拒面——存量 cli 行
/// 「可读可删不可改」语义的被测前提数据形态；须在 `open_global_ok` 之前落盘）。
fn preset_cli_row(path: &Path, id: i64, name: &str) {
    let mut models = Models::new();
    models
        .define::<AgentInstanceRecord>()
        .expect("定义 AgentInstanceRecord 失败");
    let db = Builder::new()
        .create(&models, path)
        .expect("预置存量全局库失败");
    let rw = db.rw_transaction().expect("开启写事务失败");
    let mut instance = AgentInstanceRecord::new(name.to_owned(), AgentEngineKind::Cli, None);
    instance.id = id;
    rw.insert(instance).expect("写入存量 cli 行失败");
    rw.commit().expect("提交预置事务失败");
}

#[test]
fn upsert拒cli双口_入参cli新建更新均err且存量cli行整行不可改() {
    let env = Env::new("mgmt-reject-cli-upsert");
    let global_path = env.db_path("global");
    preset_cli_row(&global_path, 7, "存量cli");
    let store = open_global_ok(&global_path);
    let provider = upsert_provider_ok(&store, fixture_provider("端点"));

    // 口① 入参 engine == Cli：新建（id=0）与更新（id>0）均拒，文案逐字
    let new_cli = store.upsert_agent_instance(fixture_agent("新cli", AgentEngineKind::Cli, None));
    let err = new_cli.expect_err("入参 Cli 新建应拒");
    assert!(
        matches!(&err, StoreError::Db(message) if message == CLI_TENANT_RETIRED),
        "入参口 Err 载荷逐字 CLI_TENANT_RETIRED，实际: {err:?}"
    );

    let cli_update = store.upsert_agent_instance({
        let mut args = fixture_agent("入参cli更新", AgentEngineKind::Cli, None);
        args.id = 7;
        args
    });
    let err = cli_update.expect_err("入参 Cli 更新存量 id 应拒（先于行存在校验）");
    assert!(
        matches!(&err, StoreError::Db(message) if message == CLI_TENANT_RETIRED),
        "入参口更新臂 Err 载荷逐字，实际: {err:?}"
    );

    // 口② 存量行 engine == Cli：整行不可改——含「改 engine 为 sdk 的整行更新」
    let mut to_sdk = fixture_agent("存量cli改sdk", AgentEngineKind::Sdk, Some(provider.id));
    to_sdk.id = 7;
    let err = store
        .upsert_agent_instance(to_sdk)
        .expect_err("存量 cli 行改 engine 为 sdk 应拒");
    assert!(
        matches!(&err, StoreError::Db(message) if message == CLI_TENANT_RETIRED),
        "存量行口 Err 载荷逐字 CLI_TENANT_RETIRED，实际: {err:?}"
    );

    // 拒后零写入：存量行照旧可读（find）；清单仅该行
    let listed = store.list_agent_instances().unwrap();
    assert_eq!(listed.len(), 1, "拒后零写入（不产生新行）");
    assert_eq!(listed[0].id, 7, "存量行原样在册");
    assert_eq!(listed[0].engine, AgentEngineKind::Cli, "存量行 engine 原样");
    assert_eq!(listed[0].name, "存量cli", "存量行 name 原样（整行不可改）");

    // 存量行可删（可读可删不可改的删半边）：remove 语义零改动
    assert!(store.remove_agent_instance(7).unwrap(), "存量 cli 行可删");
    assert!(store.list_agent_instances().unwrap().is_empty());
}

#[test]
fn upsert边界_name超长与特殊字符照常落库_id负数与i64max_miss记因() {
    let env = Env::new("mgmt-upsert-edge");
    let store = open_global_ok(&env.db_path("global"));
    let provider = upsert_provider_ok(&store, fixture_provider("端点"));

    // name 超长（>1000 字符）与特殊字符（`\n` `\0` emoji）非空白即合法
    // （原样落库不加工不拒绝）
    for name in [
        format!("超长名{}", "名".repeat(1100)),
        "特殊\n名\u{0}😀".to_owned(),
    ] {
        let created = upsert_agent_ok(
            &store,
            fixture_agent(&name, AgentEngineKind::Sdk, Some(provider.id)),
        );
        assert_eq!(created.name, name, "name 原样落库不加工");
    }

    // id 边界 -1 / i64::MAX：miss → 既有「agent 不存在」Err（id=0 为新建语义）
    for id in [-1_i64, i64::MAX] {
        let mut args = fixture_agent("边界更新", AgentEngineKind::Sdk, Some(provider.id));
        args.id = id;
        let err = store
            .upsert_agent_instance(args)
            .expect_err("miss id 应 Err");
        assert!(
            err.to_string().contains(&id.to_string()),
            "Err 携 id 语境，实际: {err}"
        );
    }
}

#[test]
fn bind_session_remote边界_remote空串超长特殊字符原样留痕_重复绑定覆盖写() {
    let env = Env::new("bind-remote-edge");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-bind-edge");

    // remote 参数 str 边界：空串 / 超长 >1000 / 特殊字符 `\n` `\0` emoji——
    // 原样留痕不校验（留痕写面零改动）
    let long = format!("h-{}", "长".repeat(1100));
    let remotes: [&str; 3] = ["", &long, "特殊\n零\u{0}句柄😀"];
    for (index, remote) in remotes.iter().enumerate() {
        store
            .bind_session_remote("ses-bind-edge", Some(*remote), 1727000020000 + index as i64)
            .expect("边界 remote 留痕应成功");
        let row = store.find_session("ses-bind-edge").unwrap().expect("在场");
        assert_eq!(
            row.engine_session_id.as_deref(),
            Some(*remote),
            "remote 原样留痕不校验"
        );
    }

    // 重复绑定覆盖写（last-write 语义零改动）
    store
        .bind_session_remote("ses-bind-edge", Some("second"), 1727000030000)
        .expect("覆盖写应成功");
    let row = store.find_session("ses-bind-edge").unwrap().expect("在场");
    assert_eq!(
        row.engine_session_id.as_deref(),
        Some("second"),
        "last-write 覆盖"
    );
    assert_eq!(row.updated_at, 1727000030000, "覆盖写同步刷 updated_at");
}

// ---------------------------------------------------------------------------
// 存量库 additive 打开（AC-10）：native_db 裸构造仅 WorkspaceRecord 的存量
// 全局库写盘（fixture 构造，非 mock）→ 新代码 open_global 成功读写。
// ---------------------------------------------------------------------------

/// 预置仅注册 WorkspaceRecord 并写入一条记录的存量全局库（native_db 裸
/// 构造，不经 Store）：模拟 agent 管理两模型登记前的存量 desktop-global.redb。
fn preset_global_with_workspace_only(path: &Path, root_key: &str) {
    let mut models = Models::new();
    models
        .define::<WorkspaceRecord>()
        .expect("定义 WorkspaceRecord 失败");
    let db = Builder::new()
        .create(&models, path)
        .expect("预置存量全局库失败");
    let rw = db.rw_transaction().expect("开启写事务失败");
    rw.insert(WorkspaceRecord::from_root(root_key, 1000))
        .expect("写入 workspace 记录失败");
    rw.commit().expect("提交预置事务失败");
}

#[test]
fn 存量库仅workspace注册时新代码additive打开成功_原记录可读_两新模型可写读() {
    let env = Env::new("mgmt-additive-open");
    let global_path = env.db_path("global");
    let legacy_root = "C:\\ws\\legacy-demo";
    preset_global_with_workspace_only(&global_path, legacy_root);

    // 新代码 open_global 成功（additive 追加模型，无任何迁移代码路径）
    let store = open_global_ok(&global_path);

    // 原记录原样可读
    let workspaces = store.list_workspaces().unwrap();
    assert_eq!(workspaces.len(), 1, "存量 workspace 记录原样可读");
    assert_eq!(workspaces[0].root, legacy_root);

    // 两新模型可写入读出
    let provider = upsert_provider_ok(&store, fixture_provider("additive 端点"));
    let agent = upsert_agent_ok(
        &store,
        fixture_agent("additive 实例", AgentEngineKind::Sdk, Some(provider.id)),
    );
    assert_eq!(
        store.list_agent_providers().unwrap(),
        vec![provider.clone()],
        "provider 写入读出"
    );
    assert_eq!(
        store.list_agent_instances().unwrap(),
        vec![agent],
        "agent 写入读出"
    );
    drop(store);

    // 重开同文件：三模型状态一致（additive 打开可复现）
    let reopened = open_global_ok(&global_path);
    assert_eq!(reopened.list_workspaces().unwrap().len(), 1);
    assert_eq!(reopened.list_agent_providers().unwrap().len(), 1);
    assert_eq!(reopened.list_agent_instances().unwrap().len(), 1);
}

#[test]
fn agent_instance_v1存量行_打开全局库一次性迁移到v2_定义保留默认标记丢弃_重开幂等() {
    let env = Env::new("mgmt-agent-v1-migrate");
    let global_path = env.db_path("global");
    {
        let mut models = Models::new();
        models
            .define::<crate::model::AgentInstanceRecordV1>()
            .expect("定义 AgentInstanceRecordV1 失败");
        let db = Builder::new()
            .create(&models, &global_path)
            .expect("预置 v1 全局库失败");
        let rw = db.rw_transaction().expect("开启写事务失败");
        rw.insert(crate::model::AgentInstanceRecordV1 {
            id: 7,
            name: "存量实例".to_owned(),
            engine: AgentEngineKind::Sdk,
            provider_id: None,
            is_default: true,
        })
        .expect("写入 v1 行失败");
        rw.commit().expect("提交预置事务失败");
    }

    // 打开即一次性迁移：v1 行迁入 v2 表（其余字段原样；默认标记列退役丢弃）
    let store = open_global_ok(&global_path);
    let listed = store.list_agent_instances().unwrap();
    assert_eq!(listed.len(), 1, "v1 存量行迁移后在 v2 清单可见");
    assert_eq!(listed[0].id, 7);
    assert_eq!(listed[0].name, "存量实例");
    assert_eq!(listed[0].engine, AgentEngineKind::Sdk);
    assert_eq!(listed[0].provider_id, None);
    drop(store);

    // 重开幂等：不重复迁移、不 panic
    let reopened = open_global_ok(&global_path);
    assert_eq!(
        reopened.list_agent_instances().unwrap().len(),
        1,
        "迁移幂等（重开不产生重复行）"
    );
}

// ---------------------------------------------------------------------------
// 两级库贯通（组合）：全局定义与 workspace 默认选择各归其库，drop 重开状态一致
// ---------------------------------------------------------------------------

#[test]
fn 组合链provider新建_sdkagent新建引用_workspace默认写入解析命中_重开两级库状态一致() {
    let env = StoresEnv::new("mgmt-combined-chain");
    let dir = env.ws("ws");
    let root = dir.to_string_lossy().into_owned();

    let snapshot = {
        let stores = env.open();
        add_ok(stores.global(), &dir);
        // 组合链：provider 新建 → sdk agent 新建（引用）→ workspace 默认写入 →
        // 解析命中
        let provider = upsert_provider_ok(stores.global(), fixture_provider("贯通端点"));
        let agent = upsert_agent_ok(
            stores.global(),
            fixture_agent("贯通实例", AgentEngineKind::Sdk, Some(provider.id)),
        );
        stores
            .set_default_agent_instance_for_root(&root, agent.id)
            .unwrap();
        let resolved = stores
            .default_agent_instance_for_root(&root)
            .unwrap()
            .expect("解析命中");
        assert_eq!(resolved, agent.id);

        // 全局库五模型行共存：定义面计数与实有记录一致（workspace 维度模型不在本库）
        let models = stores.global().list_models().unwrap();
        assert_eq!(
            models
                .iter()
                .map(|model| (model.name.as_str(), model.count))
                .collect::<Vec<_>>(),
            vec![
                ("workspace", 1),
                ("agent_provider", 1),
                ("agent_instance", 1),
                ("notification", 0),
                ("notification_channel", 0)
            ],
            "全局库单库贯通：五模型行共存，计数与实有记录一致"
        );
        (
            provider,
            stores.global().list_agent_instances().unwrap(),
            resolved,
        )
    };

    // drop 重开两级库后全部状态一致
    let reopened = env.open();
    assert_eq!(
        reopened.global().list_agent_providers().unwrap(),
        vec![snapshot.0],
        "provider 状态跨重开一致"
    );
    assert_eq!(
        reopened.global().list_agent_instances().unwrap(),
        snapshot.1,
        "agent 清单跨重开一致"
    );
    assert_eq!(
        reopened.default_agent_instance_for_root(&root).unwrap(),
        Some(snapshot.2),
        "workspace 默认选择跨重开一致"
    );
}

// ---------------------------------------------------------------------------
// change 流程状态域（workspace 库，desktop-change-state-store）：建档 / 相位
// 落账 / 回跳 / decision 挂账 / status 翻转 / 步骤审计 / 相位史重组。种子经
// 真实 store change 域操作面（进程边界真实组合不 mock），时间戳全部显式注入
// 与钟面无关；db 缺行即 id 域从 1 起（写事务内 max+1 口径）。
// ---------------------------------------------------------------------------

/// 建档命令 fixture（active 起步、无 active_phase，workflow_type 恒
/// requirement）：id 主键（身份锚）与 name 普通属性双入参——身份面用例双值可
/// 辨，既有用例可传同串便捷坐实。
fn change_archive(id: &str, name: &str, created_at: i64) -> ChangeStateRecord {
    ChangeStateRecord {
        id: id.to_owned(),
        name: name.to_owned(),
        title: name.to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at,
        status: ChangeStatus::Active,
        archived_at: None,
        active_phase: None,
        worktree: None,
        exec_root: None,
        base_commit: None,
    }
}

/// 建档便捷装置：id 与 name 同串（id 为寻址键，name 仅同值展示）。
fn create_change_ok(store: &Store, id: &str, created_at: i64) -> ChangeStateRecord {
    store
        .create_change_record(change_archive(id, id, created_at))
        .unwrap_or_else(|e| panic!("create_change_record({id}) 应成功: {e}"))
}

fn start_phase_ok(store: &Store, change: &str, phase: &str, now: i64) -> PhaseStartState {
    store
        .start_change_phase(change, phase, now)
        .unwrap_or_else(|e| panic!("start_change_phase({change}, {phase}) 应成功: {e}"))
}

/// checklist 检查项 fixture（三面可区分）。
fn check_item(text: &str, pass: bool) -> ChecklistItem {
    ChecklistItem {
        item: text.to_owned(),
        pass,
        evidence: format!("证据-{text}"),
    }
}

/// 落账命令 fixture（三会话槽位恒 None；start_at 可选注入，None 走兜底）。
#[allow(clippy::too_many_arguments)]
fn log_command(
    change: &str,
    phase: &str,
    verdict: Verdict,
    checklist: Vec<ChecklistItem>,
    start_at: Option<i64>,
    timestamp: i64,
) -> PhaseLogCommand {
    PhaseLogCommand {
        change_id: change.to_owned(),
        phase: phase.to_owned(),
        verdict,
        report: format!("{phase} 评估报告"),
        skipped: false,
        checklist,
        executor_session_id: None,
        evaluator_session_id: None,
        decision_session_id: None,
        start_at,
        timestamp,
    }
}

/// 步骤审计命令 fixture（timestamp 显式注入）。
fn step_command(
    run_id: &str,
    change: &str,
    step_kind: StepKind,
    status: &str,
    summary: &str,
    timestamp: i64,
) -> StepCommand {
    StepCommand {
        run_id: run_id.to_owned(),
        change_id: change.to_owned(),
        step_kind,
        status: status.to_owned(),
        summary: summary.to_owned(),
        reference: None,
        timestamp,
    }
}

/// 种子一个 pass 相位条目（start + pass 落账），时间戳显式注入，返回 attempt。
fn seed_phase_pass(
    store: &Store,
    change: &str,
    phase: &str,
    start_at: i64,
    timestamp: i64,
    checklist: &[ChecklistItem],
) -> u32 {
    start_phase_ok(store, change, phase, start_at);
    store
        .log_change_phase(&log_command(
            change,
            phase,
            Verdict::Pass,
            checklist.to_vec(),
            Some(start_at),
            timestamp,
        ))
        .unwrap_or_else(|e| panic!("落账 {change}/{phase} 应成功: {e}"))
}

#[test]
fn create_change_record建档find逐字段一致_重开db再读仍逐字段一致() {
    let env = Env::new("change-create-reopen");
    let ws_path = env.db_path("ws");

    let seeded = {
        let store = open_workspace_ok(&ws_path);
        let created = store
            .create_change_record(change_archive(
                "chg-018f3a-0001",
                "alpha-change",
                1727000000000,
            ))
            .expect("建档应成功");
        assert_eq!(created.id, "chg-018f3a-0001", "id 主键 = 写面铸出身份锚");
        assert_eq!(created.name, "alpha-change", "name 普通属性（双值可辨）");
        assert_eq!(created.workflow_type, "requirement");
        assert_eq!(created.created_at, 1727000000000);
        assert_eq!(created.status, ChangeStatus::Active, "建档恒 active 起步");
        assert_eq!(created.archived_at, None);
        assert_eq!(created.active_phase, None);
        assert_eq!(
            store.find_change_record("chg-018f3a-0001").unwrap(),
            Some(created.clone()),
            "主键 id 直查逐字段一致"
        );
        created
    };

    // drop 重开同一 db 文件：建档记录逐字段一致（AC-1 回环建档半边）
    let reopened = open_workspace_ok(&ws_path);
    assert_eq!(
        reopened.find_change_record("chg-018f3a-0001").unwrap(),
        Some(seeded),
        "重开 db 后建档记录逐字段一致（标记在场零作废）"
    );
    assert_eq!(
        reopened.find_change_record("ghost-id").unwrap(),
        None,
        "未建档 id Ok(None)（未建档语义——不含文档形态）"
    );
}

/// 建档 fixture（显式 title 形态；id / name / title 三值可辨）。
fn change_with_title(id: &str, name: &str, title: &str, created_at: i64) -> ChangeStateRecord {
    ChangeStateRecord {
        id: id.to_owned(),
        name: name.to_owned(),
        title: title.to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at,
        status: ChangeStatus::Active,
        archived_at: None,
        active_phase: None,
        worktree: None,
        exec_root: None,
        base_commit: None,
    }
}

/// create_change_record title 回环（重写——AC-2）：`ChangeStateRecord { title }`
/// 落库 → `change_state` / find / list 读出 title 逐字一致；title ≠ name 时两
/// 字段独立不混（纯投影零派生改写）。
#[test]
fn create_change_record_title回环建档与读面逐字一致() {
    let env = Env::new("change-create-title");
    let store = open_workspace_ok(&env.db_path("ws"));

    let created = store
        .create_change_record(change_with_title(
            "chg-title-1",
            "alpha-change",
            "显式标题（人类可读）",
            1_727_000_000_000,
        ))
        .expect("建档应成功");

    assert_eq!(
        created.title, "显式标题（人类可读）",
        "建档返回 title 逐字一致"
    );
    assert_ne!(created.title, created.name, "title 与 name 独立可辨");
    assert_eq!(
        store
            .find_change_record("chg-title-1")
            .unwrap()
            .map(|record| record.title),
        Some("显式标题（人类可读）".to_owned()),
        "find 读出 title 逐字一致"
    );
    let listed = store.list_change_records().unwrap();
    assert_eq!(listed.len(), 1, "清单恰一行");
    assert_eq!(
        listed[0].title, "显式标题（人类可读）",
        "list 读出 title 逐字一致"
    );
    assert_eq!(listed[0].name, "alpha-change", "name 恒裸名零污染");
}

/// change_state title 映射（新增）：建档记录 title 投影进中性快照；其余字段面
/// 逐字不变（记录 ↔ 中性类型映射单点新增一处 title 投影）。
#[test]
fn change_state_title映射进中性快照且其余字段面持衡() {
    let env = Env::new("change-state-title");
    let store = open_workspace_ok(&env.db_path("ws"));
    let payload = ChangeStateRecord {
        id: "chg-map-1".to_owned(),
        name: "map-change".to_owned(),
        title: "映射标题".to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at: 1_727_000_000_000,
        status: ChangeStatus::Archived,
        archived_at: Some(1_727_000_900_000),
        active_phase: Some(ActivePhaseState {
            phase: "implement".to_owned(),
            attempt: 2,
            start_at: 1_727_000_100_000,
        }),
        worktree: Some(r"C:\wt\map-change".to_owned()),
        exec_root: None,
        base_commit: Some("0000000000000000000000000000000000000009".to_owned()),
    };
    store
        .create_change_record(payload.clone())
        .expect("建档应成功");

    let snapshot = store
        .find_change_record("chg-map-1")
        .expect("查档应成功")
        .expect("建档在案");
    assert_eq!(
        snapshot, payload,
        "中性快照与建档载荷逐字段相等（含 title）"
    );
    assert_eq!(snapshot.title, "映射标题", "title 投影进中性快照");
    assert_eq!(snapshot.name, "map-change", "name 字段面逐字不变");
    assert_eq!(snapshot.status, ChangeStatus::Archived);
    assert_eq!(snapshot.archived_at, Some(1_727_000_900_000));
    assert_eq!(snapshot.worktree.as_deref(), Some(r"C:\wt\map-change"));
    assert_eq!(snapshot.active_phase.as_ref().map(|a| a.attempt), Some(2));
}

/// change 建档记录 fixture 携双根列（`worktree` = host、`exec_root` = host/rel）。
fn change_with_roots(
    id: &str,
    created_at: i64,
    worktree: Option<&str>,
    exec_root: Option<&str>,
) -> ChangeStateRecord {
    ChangeStateRecord {
        id: id.to_owned(),
        name: "subdir-change".to_owned(),
        title: "子目录 change".to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at,
        status: ChangeStatus::Active,
        archived_at: None,
        active_phase: None,
        worktree: worktree.map(str::to_owned),
        exec_root: exec_root.map(str::to_owned),
        base_commit: None,
    }
}

/// `create_change_record` 携 `exec_root`（正向）：`find` / `list` 与中性快照
/// 三面逐字段一致（写面 → 落库 → 读面单点搬运）。
#[test]
fn create_change_record_exec_root三面一致() {
    let env = Env::new("change-exec-root-map");
    let store = open_workspace_ok(&env.db_path("ws"));
    let payload = change_with_roots(
        "chg-exec-1",
        1_727_000_000_000,
        Some(r"C:\wt\subdir-change"),
        Some(r"C:\wt\subdir-change\packages\desktop"),
    );
    store
        .create_change_record(payload.clone())
        .expect("建档应成功");

    let found = store
        .find_change_record("chg-exec-1")
        .expect("查档应成功")
        .expect("建档在案");
    let listed = store
        .list_change_records()
        .expect("清单应成功")
        .into_iter()
        .find(|record| record.id == "chg-exec-1")
        .expect("清单含该档");

    assert_eq!(found, payload, "find 面逐字段一致（含 exec_root）");
    assert_eq!(listed, payload, "list 面逐字段一致（含 exec_root）");
    assert_eq!(
        found.exec_root.as_deref(),
        Some(r"C:\wt\subdir-change\packages\desktop"),
        "exec_root 列搬运保真（不臆造、不归一）"
    );
}

/// `create_change_record` 携 `exec_root`（正向）：重开库后 `exec_root` 仍一致
/// （落库往返）。
#[test]
fn create_change_record_exec_root跨重开一致() {
    let env = Env::new("change-exec-root-reopen");
    let ws_path = env.db_path("ws");
    let payload = change_with_roots(
        "chg-exec-2",
        1_727_000_000_000,
        Some(r"C:\wt\subdir-change"),
        Some(r"C:\wt\subdir-change\packages\desktop"),
    );
    {
        let store = open_workspace_ok(&ws_path);
        store
            .create_change_record(payload.clone())
            .expect("建档应成功");
    }

    let reopened = open_workspace_ok(&ws_path);
    let found = reopened
        .find_change_record("chg-exec-2")
        .expect("重开库查档应成功")
        .expect("建档跨重开在案");

    assert_eq!(found, payload, "重开库后逐字段一致");
    assert_eq!(found.exec_root, payload.exec_root, "exec_root 落库往返保真");
}

/// `create_change_record`（边界）：`exec_root = None`（根 workspace / legacy）
/// → 两向映射均 `None`，不臆造 `Some(worktree)`。
#[test]
fn create_change_record_exec_root_none两向映射none() {
    let env = Env::new("change-exec-root-none");
    let store = open_workspace_ok(&env.db_path("ws"));
    for (id, worktree) in [
        ("chg-root-ws", Some(r"C:\wt\root-change")),
        ("chg-legacy", None),
    ] {
        store
            .create_change_record(change_with_roots(id, 1000, worktree, None))
            .expect("建档应成功");

        let found = store
            .find_change_record(id)
            .expect("查档应成功")
            .expect("建档在案");
        assert_eq!(found.exec_root, None, "写面 None → 读面 None（{id}）");
        assert_eq!(
            found.worktree.as_deref(),
            worktree,
            "worktree 列原样（{id}）"
        );
    }
}

/// `change_state`（边界）：`worktree` 与 `exec_root` 双列并存且可辨（互不覆
/// 盖、两串各自原样——含尾分隔符与大小写形态零归一）。
#[test]
fn change_state_worktree与exec_root双列并存可辨() {
    let env = Env::new("change-two-roots");
    let store = open_workspace_ok(&env.db_path("ws"));
    store
        .create_change_record(change_with_roots(
            "chg-two-roots",
            1000,
            Some(r"C:\wt\Subdir-Change"),
            Some(r"C:\wt\Subdir-Change\Packages\Desktop\"),
        ))
        .expect("建档应成功");

    let found = store
        .find_change_record("chg-two-roots")
        .expect("查档应成功")
        .expect("建档在案");

    assert_eq!(
        found.worktree.as_deref(),
        Some(r"C:\wt\Subdir-Change"),
        "worktree 列原样（不因 exec_root 在场被覆盖）"
    );
    assert_eq!(
        found.exec_root.as_deref(),
        Some(r"C:\wt\Subdir-Change\Packages\Desktop\"),
        "exec_root 列原样（尾分隔符与大小写零归一）"
    );
    assert_ne!(found.worktree, found.exec_root, "两列可辨");
}

/// 其余 change 写路径（异常面：写面「读记录改一字段 upsert」不得清空
/// `exec_root`）：`start_change_phase` / `log_change_phase` /
/// `apply_change_backtrack` / 启动标定（读记录清 `active_phase` 后 upsert）
/// 四路径各一次 → `exec_root` 全程原地随行；归档翻转例外——`set_change_archived`
/// 按设计清零 `worktree` / `exec_root` 两列（执行锚终结）。
#[test]
fn change写路径_exec_root随行不被清空() {
    let env = Env::new("change-exec-root-preserve");
    let store = open_workspace_ok(&env.db_path("ws"));
    let exec_root = r"C:\wt\subdir-change\packages\desktop";
    store
        .create_change_record(change_with_roots(
            "chg-preserve",
            1000,
            Some(r"C:\wt\subdir-change"),
            Some(exec_root),
        ))
        .expect("建档应成功");

    start_phase_ok(&store, "chg-preserve", "proposal", 2000);
    assert_eq!(
        store
            .find_change_record("chg-preserve")
            .unwrap()
            .unwrap()
            .exec_root
            .as_deref(),
        Some(exec_root),
        "start_change_phase 后 exec_root 随行"
    );

    store
        .log_change_phase(&log_command(
            "chg-preserve",
            "proposal",
            Verdict::Pass,
            vec![check_item("检查", true)],
            Some(2000),
            2500,
        ))
        .expect("落账应成功");
    assert_eq!(
        store
            .find_change_record("chg-preserve")
            .unwrap()
            .unwrap()
            .exec_root
            .as_deref(),
        Some(exec_root),
        "log_change_phase 后 exec_root 随行"
    );

    seed_phase_pass(&store, "chg-preserve", "design", 3000, 3500, &[]);
    store
        .apply_change_backtrack(&BacktrackCommand {
            change_id: "chg-preserve".to_owned(),
            phase: "design".to_owned(),
            to: "proposal".to_owned(),
            reason: "回跳".to_owned(),
            stale_dependents: vec![],
        })
        .expect("回跳应成功");
    assert_eq!(
        store
            .find_change_record("chg-preserve")
            .unwrap()
            .unwrap()
            .exec_root
            .as_deref(),
        Some(exec_root),
        "apply_change_backtrack 后 exec_root 随行"
    );

    store
        .set_change_archived("chg-preserve", 4000)
        .expect("归档翻转应成功");
    let archived = store.find_change_record("chg-preserve").unwrap().unwrap();
    assert_eq!(
        archived.exec_root, None,
        "set_change_archived 清零 exec_root（归档后执行锚终结）"
    );
    assert_eq!(
        archived.worktree, None,
        "set_change_archived 清零 worktree（归档后执行锚终结）"
    );
    assert_eq!(archived.status, ChangeStatus::Archived, "归档翻转语义零改");

    // 第四路径：启动标定（残留 `active_phase` 清位后 upsert——读记录改一字段）
    start_phase_ok(&store, "chg-preserve", "tasks", 4500);
    let hanging = store.find_change_record("chg-preserve").unwrap().unwrap();
    assert!(
        hanging.active_phase.is_some(),
        "清位前置：active_phase 在场"
    );
    store
        .calibrate_interrupted_runs(5000)
        .expect("启动标定应成功");
    let calibrated = store.find_change_record("chg-preserve").unwrap().unwrap();
    assert!(calibrated.active_phase.is_none(), "标定清位 active_phase");
    assert_eq!(
        calibrated.exec_root, hanging.exec_root,
        "启动标定后两列不变（读记录改一字段 upsert 不清列）"
    );
    assert_eq!(
        calibrated.worktree, hanging.worktree,
        "标定不触 worktree 列（双列各自原样）"
    );
    assert_eq!(
        calibrated.status,
        ChangeStatus::Archived,
        "标定零改 status（只清 active_phase）"
    );
}

#[test]
fn create_change_record同id防御拒绝_conflict且零重复行() {
    let env = Env::new("change-create-id-conflict");
    let store = open_workspace_ok(&env.db_path("ws"));
    let first = store
        .create_change_record(change_archive("chg-dup", "甲档", 1000))
        .expect("建档应成功");

    // 同 id 再建档（name 换另一串 → 同串 name 也非查重面）→ Conflict 防御拒绝
    let err = store
        .create_change_record(change_archive("chg-dup", "乙档", 2000))
        .expect_err("同 id 再建档应 Conflict");
    assert!(
        matches!(err, StoreError::Conflict(_)),
        "变体为 Conflict，实际: {err:?}"
    );
    assert!(
        err.to_string().starts_with("conflict:"),
        "错误串以 conflict: 前缀，实际: {err}"
    );
    assert!(
        err.to_string().contains("chg-dup"),
        "记因含身份锚 id，实际: {err}"
    );
    assert_eq!(
        store.list_change_records().unwrap(),
        vec![first],
        "冲突拒绝零重复行"
    );
    assert_eq!(
        store.find_change_record("chg-dup").unwrap().unwrap().name,
        "甲档",
        "原记录零覆写（不静默覆写——新入参 name 不改写存量行）"
    );
}

#[test]
fn 同名不同id并存_active与archived各一行() {
    // D11：name 无唯一约束——同名异 id 两条记录各建档成功各一行（同名 active
    // 拒绝归写面前置扫描，store 侧唯一检查仅同 id 防御）。
    let env = Env::new("change-same-name-coexist");
    let store = open_workspace_ok(&env.db_path("ws"));
    let active = store
        .create_change_record(change_archive("chg-active-1", "同名档", 1000))
        .expect("同名 active 建档应成功");
    let archived = store
        .create_change_record(change_archive("chg-archived-1", "同名档", 2000))
        .expect("同名异 id 建档应成功（零同名检查）");
    assert_eq!(archived.name, "同名档");
    store
        .set_change_archived("chg-archived-1", 3000)
        .expect("归档翻转应成功");

    let rows = store.list_change_records().unwrap();
    assert_eq!(rows.len(), 2, "同名异 id 两行并存");
    assert_eq!(
        rows.iter()
            .map(|record| record.id.as_str())
            .collect::<Vec<_>>(),
        vec!["chg-active-1", "chg-archived-1"],
        "两行主键 id 自然序"
    );
    assert!(
        rows.iter().all(|record| record.name == "同名档"),
        "两行 name 相同（无唯一约束）"
    );
    assert_eq!(rows[0], active);
    assert_eq!(rows[0].status, ChangeStatus::Active);
    assert_eq!(
        rows[1].status,
        ChangeStatus::Archived,
        "同名归档条目合法在案"
    );
    assert_eq!(rows[1].archived_at, Some(3000));
}

#[test]
fn name非寻址键_find按name串返回none() {
    // 旧 name 主键寻址面退役的结构性锚：库查询一律以 id 为键。
    let env = Env::new("change-name-not-key");
    let store = open_workspace_ok(&env.db_path("ws"));
    store
        .create_change_record(change_archive("chg-anchor-1", "lookup-name", 1000))
        .expect("建档应成功");

    assert_eq!(
        store.find_change_record("lookup-name").unwrap(),
        None,
        "name 串按 id 直查 miss（name 非寻址键）"
    );
    assert!(
        store.find_change_record("chg-anchor-1").unwrap().is_some(),
        "id 命中 Some"
    );
}

#[test]
fn list_change_records空库空vec_多建档按主键id自然序与建档顺序无关() {
    let env = Env::new("change-list");
    let store = open_workspace_ok(&env.db_path("ws"));
    assert!(
        store.list_change_records().unwrap().is_empty(),
        "空 db 空 vec"
    );

    // 固定 id 字面量刻意乱序建档（name 与 id 双值可辨）
    store
        .create_change_record(change_archive("chg-c", "zebra", 1000))
        .expect("建档应成功");
    store
        .create_change_record(change_archive("chg-a", "alpha", 2000))
        .expect("建档应成功");
    store
        .create_change_record(change_archive("chg-b", "mid", 3000))
        .expect("建档应成功");

    let listed: Vec<(String, String)> = store
        .list_change_records()
        .unwrap()
        .into_iter()
        .map(|record| (record.id, record.name))
        .collect();
    assert_eq!(
        listed,
        vec![
            ("chg-a".to_owned(), "alpha".to_owned()),
            ("chg-b".to_owned(), "mid".to_owned()),
            ("chg-c".to_owned(), "zebra".to_owned()),
        ],
        "主键 id 自然序（native_db 主键迭代序，与建档顺序无关）"
    );
}

// ---------------------------------------------------------------------------
// workspace 库格式版本段（D3 / D5，AC-8）：旧形态库整体作废重建 / 标记就位幂等 /
// 标记低于当前 / 旧表行对新建档读面零可达——旧形态库与旧表行经裸 redb 直写字节
// 预置（inject_* 先例同式），真实 tempfile 库真实事务，零 mock
// ---------------------------------------------------------------------------

#[test]
fn open_workspace旧形态库作废重建_零报错旧数据零可达标记就位() {
    let env = Env::new("ws-old-shape-rebuild");
    let ws_path = env.db_path("ws");
    {
        // 存量库内的可达行（新形态建档）：作废重建应整体丢弃
        let store = open_workspace_ok(&ws_path);
        create_change_ok(&store, "chg-old-shape", 500);
    }
    // 预置缺标记旧形态库：旧物表 `9_2_name` 持 name 主键行、`15_1_key` 标记行
    // 缺失（name 主键形态时代的存量库形态）
    preset_old_shape_workspace_db(&ws_path, &["旧档甲", "旧档乙"]);

    // 作废重建：打开成功零报错（旧形态库的探测 / 作废路径本身零报错）
    let store = open_workspace_ok(&ws_path);
    assert!(
        store.list_change_records().unwrap().is_empty(),
        "整体作废重建为空库——存量可达行旧数据整体丢弃"
    );
    assert_eq!(
        store.find_change_record("chg-old-shape").unwrap(),
        None,
        "存量行 id 零命中（作废重建整体丢弃，无第三条 decode / migrate 路径）"
    );
    assert_eq!(
        store.find_change_record("旧档甲").unwrap(),
        None,
        "旧 name 主键寻址零命中（旧表行结构性不可见）"
    );
    assert_eq!(
        store.find_change_record("chg-old-1").unwrap(),
        None,
        "旧 id 串零命中"
    );
    drop(store); // 文件锁归还后方可裸读

    assert_eq!(
        read_workspace_format_marker(&ws_path),
        Some(3),
        "重开后标记 format_version == 3 就位（AC-8 主锚）"
    );
    let physical = physical_table_names(&ws_path);
    assert!(
        !physical.iter().any(|name| name == OLD_CHANGE_RECORD_TABLE),
        "旧物表 9_2_name 随作废重建整体消失，实际表名: {physical:?}"
    );
    assert!(
        physical.iter().any(|name| name == CHANGE_RECORD_TABLE),
        "新物表 9_5_id 就位，实际表名: {physical:?}"
    );
}

#[test]
fn 作废重建后照常读写_建档开相落账全链落库可读() {
    let env = Env::new("ws-old-shape-rebuild-rw");
    let ws_path = env.db_path("ws");
    preset_old_shape_workspace_db(&ws_path, &["旧档甲"]);

    // 重建点：空库重建零半残态——建档 / 开相 / 落账全链照常
    let store = open_workspace_ok(&ws_path);
    let created = store
        .create_change_record(change_archive("chg-after-rebuild", "重建后", 1000))
        .expect("重建后建档应成功");
    assert_eq!(
        store.find_change_record("chg-after-rebuild").unwrap(),
        Some(created)
    );
    start_phase_ok(&store, "chg-after-rebuild", "proposal", 2000);
    store
        .log_change_phase(&log_command(
            "chg-after-rebuild",
            "proposal",
            Verdict::Pass,
            vec![check_item("检查项", true)],
            Some(2000),
            3000,
        ))
        .expect("重建后落账应成功");
    let phases = store.list_phase_records("chg-after-rebuild").unwrap();
    assert_eq!(phases.len(), 1, "重建点之后相位史整链可读");
    assert_eq!(
        phases[0].change_id, "chg-after-rebuild",
        "归属列 = 身份锚 id"
    );
    assert_eq!(phases[0].checklist, vec![check_item("检查项", true)]);
    drop(store);

    // 重开零作废：重建后写入的数据保留（标记在场幂等路径）
    let reopened = open_workspace_ok(&ws_path);
    assert_eq!(
        reopened
            .find_change_record("chg-after-rebuild")
            .unwrap()
            .expect("建档在场")
            .name,
        "重建后"
    );
    assert_eq!(
        reopened
            .list_phase_records("chg-after-rebuild")
            .unwrap()
            .len(),
        1,
        "重建后数据跨重开保留"
    );
}

#[test]
fn 标记幂等_全新库标记就位_重开数据保留零作废() {
    let env = Env::new("ws-marker-idempotent");
    let ws_path = env.db_path("ws");

    let seeded = {
        let store = open_workspace_ok(&ws_path);
        let created = store
            .create_change_record(change_archive("chg-keep", "保留档", 1000))
            .expect("建档应成功");
        drop(store);
        created
    };
    assert_eq!(
        read_workspace_format_marker(&ws_path),
        Some(3),
        "全新库 open 即写标记 3"
    );

    // 标记在场重开：数据保留零作废（幂等路径，AC-8 scenario）
    let reopened = open_workspace_ok(&ws_path);
    assert_eq!(
        reopened.find_change_record("chg-keep").unwrap(),
        Some(seeded),
        "标记在场重开数据保留"
    );
    assert_eq!(
        reopened.list_change_records().unwrap().len(),
        1,
        "零作废（无重建抹除）"
    );
    drop(reopened);
    assert_eq!(
        read_workspace_format_marker(&ws_path),
        Some(3),
        "重开不改写标记版本"
    );
}

#[test]
fn 标记低于当前版本_作废重建() {
    let env = Env::new("ws-marker-below");
    let ws_path = env.db_path("ws");
    {
        let store = open_workspace_ok(&ws_path);
        create_change_ok(&store, "chg-old-marker", 1000);
    }
    // 预置形态：标记在场但 format_version = 1（< 当前，语义编号 1 = name 主键
    // 形态时代）——探测规则「缺失或低于当前 → 作废」的 < 分支
    overwrite_workspace_format_marker(&ws_path, 1);
    assert_eq!(read_workspace_format_marker(&ws_path), Some(1));

    let store = open_workspace_ok(&ws_path);
    assert!(
        store.list_change_records().unwrap().is_empty(),
        "标记低于当前 → 作废重建为空库"
    );
    drop(store);
    assert_eq!(
        read_workspace_format_marker(&ws_path),
        Some(3),
        "重建后标记升为当前版本"
    );
}

#[test]
fn 旧表行对新建档读面零可达_标记在场零作废() {
    let env = Env::new("ws-old-table-rows");
    let ws_path = env.db_path("ws");
    {
        let store = open_workspace_ok(&ws_path); // 标记 2 就位
        create_change_ok(&store, "chg-live", 1000);
    }
    // 标记在场 + 旧物表持行（表命名机制第二道防线：标记不触发重建，旧行靠
    // 物表名隔离对新建档读面零呈现）
    inject_old_shape_change_row(&ws_path, "旧档甲");

    let store = open_workspace_ok(&ws_path);
    assert_eq!(
        store
            .list_change_records()
            .unwrap()
            .iter()
            .map(|record| record.id.as_str())
            .collect::<Vec<_>>(),
        vec!["chg-live"],
        "标记在场零作废：既有新形态行原样"
    );
    assert_eq!(
        store.find_change_record("旧档甲").unwrap(),
        None,
        "旧表 name 主键行对新读面零可达"
    );
    drop(store);

    // 零作废的物理证据：旧表与旧行仍在库内（未被重建抹除），标记仍 2
    assert_eq!(read_workspace_format_marker(&ws_path), Some(3));
    let db = redb::Database::open(&ws_path).expect("裸开 db 应成功");
    let r = db.begin_read().expect("开启读事务失败");
    let old_table: redb::TableDefinition<RawNativeDbKey, &[u8]> =
        redb::TableDefinition::new(OLD_CHANGE_RECORD_TABLE);
    let rows = r.open_table(old_table).expect("旧物表应在库内");
    assert!(
        rows.get(RawNativeDbKey("旧档甲".as_bytes().to_vec()))
            .expect("读取旧行失败")
            .is_some(),
        "旧行字节仍在（零作废——第二道防线而非重建）"
    );
}

#[test]
fn 作废重建删除段失败_恢复性故障显式db_err() {
    let env = Env::new("ws-rebuild-remove-fail");
    let ws_path = env.db_path("ws");
    {
        let store = open_workspace_ok(&ws_path);
        create_change_ok(&store, "chg-locked", 1000);
    }
    // 作废触发条件就位（标记缺失）
    remove_workspace_format_marker(&ws_path);

    // 环境性文件锁：Windows 以「不共享删除」句柄占住 db 文件（读 / 写句柄仍可
    // 打开），删除段必失败 → StoreError::Db 显式 Err（恢复性故障语境——旧形态
    // 库探测 / 作废路径本身零报错）
    #[cfg(windows)]
    let lock = {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0x1 | 0x2)
            .open(&ws_path)
            .expect("占位句柄应打开成功")
    };
    #[cfg(not(windows))]
    let lock = {
        // Unix 兜底：父目录去写权限使删除段失败（redb 打不开则 open 段即 Err，
        // 下方断言同样成立）
        let dir = ws_path.parent().expect("父目录在场");
        let mut perms = fs::metadata(dir).expect("读父目录元数据失败").permissions();
        perms.set_readonly(true);
        fs::set_permissions(dir, perms).expect("置父目录只读失败");
        ()
    };

    let err = match Store::open_workspace(&ws_path) {
        Err(err) => err,
        Ok(_) => panic!("作废重建删除段失败必须显式 Err，不得静默就绪"),
    };
    assert!(matches!(err, StoreError::Db(_)), "变体为 Db，实际: {err:?}");
    assert!(
        err.to_string().starts_with("db:"),
        "错误串以 db: 前缀，实际: {err}"
    );
    if cfg!(windows) {
        assert!(
            err.to_string().contains("作废旧 workspace 库"),
            "错误串含删除段失败语境记因，实际: {err}"
        );
    }

    // 恢复性故障：文件本身零损坏——锁撤除后重开照常且作废重建完成
    #[cfg(not(windows))]
    {
        let dir = ws_path.parent().expect("父目录在场");
        let mut perms = fs::metadata(dir).expect("读父目录元数据失败").permissions();
        perms.set_readonly(false);
        fs::set_permissions(dir, perms).expect("恢复父目录权限失败");
    }
    drop(lock);
    let store = open_workspace_ok(&ws_path);
    assert!(
        store.list_change_records().unwrap().is_empty(),
        "锁撤除后作废重建完成（空库）"
    );
}

#[test]
fn start_change_phase开相写active_phase_清位后同相位再start_attempt事务内推导为2() {
    let env = Env::new("change-start");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow", 1000);

    // 首轮开相：attempt=1、start_at=now 逐字段落库，find 读出 active_phase 一致
    let started = start_phase_ok(&store, "flow", "proposal", 2000);
    assert_eq!(
        started,
        PhaseStartState {
            attempt: 1,
            start_at: 2000
        },
        "首轮 attempt=1"
    );
    assert_eq!(
        store
            .find_change_record("flow")
            .unwrap()
            .unwrap()
            .active_phase,
        Some(ActivePhaseState {
            phase: "proposal".to_owned(),
            attempt: 1,
            start_at: 2000
        }),
        "active_phase 快照逐字段一致"
    );

    // 落账清位后同相位再 start：attempt 事务内推导为 2（重开 attempt 递增，
    // 无应用层计数器）
    store
        .log_change_phase(&log_command(
            "flow",
            "proposal",
            Verdict::Pass,
            vec![],
            None,
            3000,
        ))
        .expect("落账应成功");
    assert_eq!(
        store
            .find_change_record("flow")
            .unwrap()
            .unwrap()
            .active_phase,
        None,
        "落账即清位 active_phase"
    );
    let restarted = start_phase_ok(&store, "flow", "proposal", 4000);
    assert_eq!(restarted.attempt, 2, "attempt 自 db 条目数推导");
    assert_eq!(restarted.start_at, 4000);
}

#[test]
fn start_change_phase无建档change返回not_found且不隐式建档() {
    let env = Env::new("change-start-miss");
    let store = open_workspace_ok(&env.db_path("ws"));

    let err = store
        .start_change_phase("ghost", "proposal", 1000)
        .expect_err("无建档 change 开相应 Err（不做隐式建档）");
    assert!(
        matches!(err, StoreError::NotFound(_)),
        "变体为 NotFound，实际: {err:?}"
    );
    assert!(
        err.to_string().starts_with("not_found:"),
        "错误串以 not_found: 前缀，实际: {err}"
    );
    assert!(
        store.list_change_records().unwrap().is_empty(),
        "零副作用：不隐式建档"
    );
}

#[test]
fn log_change_phase单事务原子_相位行与checklist子行同落清位_重开db逐字段一致() {
    let env = Env::new("change-log-atomic");
    let ws_path = env.db_path("ws");
    let checklist = vec![
        check_item("检查项一", true),
        check_item("检查项二", false),
        check_item("检查项三", true),
    ];

    let attempt = {
        let store = open_workspace_ok(&ws_path);
        create_change_ok(&store, "flow", 1000);
        let started = start_phase_ok(&store, "flow", "proposal", 2000);

        // 单次调用同落 PhaseRecord 行 + ChecklistItemRecord 子行 + active_phase
        // 清位，返回事务内推导 attempt（AC-1 / AC-2 原子半边）
        let attempt = store
            .log_change_phase(&log_command(
                "flow",
                "proposal",
                Verdict::Pass,
                checklist.clone(),
                Some(started.start_at),
                3000,
            ))
            .expect("落账应成功");
        assert_eq!(attempt, 1, "首条目 attempt=1");
        assert_eq!(
            store
                .find_change_record("flow")
                .unwrap()
                .unwrap()
                .active_phase,
            None,
            "落账即收相位"
        );
        attempt
    };

    // 重开 db 读出逐字段一致
    let reopened = open_workspace_ok(&ws_path);
    let phases = reopened.list_phase_records("flow").unwrap();
    assert_eq!(phases.len(), 1, "恰一条相位行");
    let row = &phases[0];
    assert_eq!(row.id, 1, "写事务内 max+1 分配，空库首行 id=1");
    assert_eq!(row.change_id, "flow");
    assert_eq!(row.phase, "proposal");
    assert_eq!(row.attempt, attempt);
    assert_eq!(row.verdict, Verdict::Pass);
    assert_eq!(row.report, "proposal 评估报告");
    assert_eq!(row.checklist, checklist, "checklist 子行按打包键序内联重组");
    assert!(!row.skipped);
    assert!(!row.stale, "新落条目 stale 初值 false");
    assert_eq!(row.backtrack_to, None);
    assert_eq!(row.backtrack_reason, None);
    assert_eq!(row.executor_session_id, None);
    assert_eq!(row.evaluator_session_id, None);
    assert_eq!(row.decision_session_id, None);
    assert_eq!(row.start_at, Some(2000), "start_at 落条目");
    assert_eq!(row.timestamp, 3000, "落账时刻");
}

#[test]
fn log_change_phase_checklist空vec零子行_start_at_none兜底active_phase开相时刻() {
    let env = Env::new("change-log-empty");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow", 1000);

    // start_at=None / 三槽位 None 的命令合法落库：start_at 兜底自 active_phase
    start_phase_ok(&store, "flow", "design", 2000);
    store
        .log_change_phase(&log_command(
            "flow",
            "design",
            Verdict::Fail,
            vec![],
            None,
            3000,
        ))
        .expect("空 checklist 落账应成功");
    let phases = store.list_phase_records("flow").unwrap();
    assert_eq!(phases.len(), 1, "相位行落库");
    assert!(
        phases[0].checklist.is_empty(),
        "checklist 空 vec → 子行集为空"
    );
    assert_eq!(phases[0].verdict, Verdict::Fail);
    assert_eq!(
        phases[0].start_at,
        Some(2000),
        "start_at=None 兜底 active_phase.start_at（事务内权威）"
    );
    for slot in [
        &phases[0].executor_session_id,
        &phases[0].evaluator_session_id,
        &phases[0].decision_session_id,
    ] {
        assert_eq!(*slot, None, "三会话槽位 None 合法落库透出 null 面");
    }

    // start_at 显式在位：原值透传不兜底
    start_phase_ok(&store, "flow", "tasks", 4000);
    store
        .log_change_phase(&log_command(
            "flow",
            "tasks",
            Verdict::Pass,
            vec![],
            Some(1234),
            5000,
        ))
        .expect("落账应成功");
    let phases = store.list_phase_records("flow").unwrap();
    assert_eq!(phases[1].start_at, Some(1234), "命令显式 start_at 原值落库");
}

#[test]
fn log_change_phase同相位同轮二次落账返回err且零重复行() {
    // 「同相位同轮二次 log」经公共 API 的可见行为：首轮落账即清位 active_phase，
    // 二次 log 命中 active_phase 匹配前置守卫（NotFound）——(change, phase,
    // attempt) 查重为事务内纵深防御，见下例 preset 缺口行用例。
    let env = Env::new("change-log-repeat");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow", 1000);
    start_phase_ok(&store, "flow", "proposal", 2000);
    store
        .log_change_phase(&log_command(
            "flow",
            "proposal",
            Verdict::Pass,
            vec![check_item("检查项", true)],
            None,
            3000,
        ))
        .expect("首轮落账应成功");

    let err = store
        .log_change_phase(&log_command(
            "flow",
            "proposal",
            Verdict::Pass,
            vec![],
            None,
            4000,
        ))
        .expect_err("同相位同轮二次落账应 Err");
    assert!(
        matches!(err, StoreError::NotFound(_)),
        "active_phase 前置守卫 NotFound，实际: {err:?}"
    );
    assert_eq!(
        store.list_phase_records("flow").unwrap().len(),
        1,
        "零重复相位行"
    );
}

/// 预置带缺口 attempt 序的建档行 + 相位行（attempt 1 与 3，native_db 裸构造
/// 不经 Store，沿 `preset_old_layout_db` 先例）：公共 API 的 attempt 恒「既有
/// 条目数 + 1」连续分配，缺口形态公共 API 不可达，恰使 `(change, phase,
/// attempt)` 事务内查重分支可达。预置库须同写当前格式标记（`15_1_key` 单键
/// `format` 行）——否则重开即按「标记缺失」整体作废重建，预置行零可达。
fn preset_phase_rows_with_attempt_gap(
    path: &Path,
    change_id: &str,
    change_name: &str,
    phase: &str,
) {
    let mut models = Models::new();
    models
        .define::<ChangeRecord>()
        .expect("定义 ChangeRecord 失败");
    models
        .define::<PhaseRecord>()
        .expect("定义 PhaseRecord 失败");
    models
        .define::<StoreMetaRecord>()
        .expect("定义 StoreMetaRecord 失败");
    let db = Builder::new().create(&models, path).expect("预置库失败");
    let rw = db.rw_transaction().expect("开启写事务失败");
    rw.insert(ChangeRecord {
        id: change_id.to_owned(),
        name: change_name.to_owned(),
        title: change_name.to_owned(),
        workflow_type: "requirement".to_owned(),
        created_at: 1000,
        status: ChangeStatus::Active,
        archived_at: None,
        active_phase: None,
        worktree: None,
        base_commit: None,
        exec_root: None,
    })
    .expect("写入建档记录失败");
    for (id, attempt) in [(1i64, 1u32), (3, 3u32)] {
        rw.insert(PhaseRecord {
            id,
            change_id: change_id.to_owned(),
            phase: phase.to_owned(),
            attempt,
            verdict: Verdict::Pass,
            report: String::new(),
            skipped: false,
            stale: false,
            backtrack_to: None,
            backtrack_reason: None,
            executor_session_id: None,
            evaluator_session_id: None,
            decision_session_id: None,
            start_at: None,
            timestamp: 2000,
        })
        .expect("写入相位行失败");
    }
    rw.insert(StoreMetaRecord {
        key: WORKSPACE_STORE_FORMAT_KEY.to_owned(),
        format_version: WORKSPACE_STORE_FORMAT_VERSION,
    })
    .expect("写入格式标记失败");
    rw.commit().expect("提交预置事务失败");
}

#[test]
fn log_change_phase重复attempt查重返回conflict且事务零残留() {
    // AC-2 零残留半边：`(change, phase, attempt)` 查重与全部守卫均在首个
    // rw.insert 之前（前置守卫路径），失败即零写入。native_db 对合法
    // native_model 记录的 insert 无可注入的中途失败面，故原子性以「失败路径
    // 零残留 + 成功路径单事务全落」（上例）双断言承载，不伪造失败。
    let env = Env::new("change-log-attempt-conflict");
    let ws_path = env.db_path("ws");
    preset_phase_rows_with_attempt_gap(&ws_path, "gap-change", "缺口档", "proposal");

    let store = open_workspace_ok(&ws_path);
    let started = start_phase_ok(&store, "gap-change", "proposal", 5000);
    assert_eq!(
        started.attempt, 3,
        "attempt 事务内推导 = 既有条目数 + 1（缺口下为 3）"
    );

    let err = store
        .log_change_phase(&log_command(
            "gap-change",
            "proposal",
            Verdict::Fail,
            vec![check_item("检查项", false)],
            None,
            6000,
        ))
        .expect_err("重复 attempt 落账应 Conflict");
    assert!(
        matches!(err, StoreError::Conflict(_)),
        "变体为 Conflict，实际: {err:?}"
    );
    assert!(
        err.to_string().contains("评估条目已存在"),
        "错误串含查重记因，实际: {err}"
    );

    // 零残留：无新相位行、无孤立 checklist 子行、active_phase 原样在位
    assert_eq!(
        store.list_phase_records("gap-change").unwrap().len(),
        2,
        "无半截相位行"
    );
    assert_eq!(
        store.scan("checklist_item", 0, 10).unwrap().records.len(),
        0,
        "无孤立 checklist 子行"
    );
    assert_eq!(
        store
            .find_change_record("gap-change")
            .unwrap()
            .unwrap()
            .active_phase,
        Some(ActivePhaseState {
            phase: "proposal".to_owned(),
            attempt: 3,
            start_at: 5000
        }),
        "失败不触碰 active_phase"
    );
}

#[test]
fn apply_change_backtrack回跳标记与stale闭包翻转_仅目标最新pass置stale() {
    let env = Env::new("change-backtrack");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow", 1000);
    // 相位链种子：proposal 两轮 pass（历史 + 最新）、design / tasks /
    // implementation 各一轮 pass；回跳发起相位 = design，目标 = proposal
    seed_phase_pass(
        &store,
        "flow",
        "proposal",
        2000,
        2500,
        &[check_item("p1", true)],
    );
    seed_phase_pass(&store, "flow", "design", 3000, 3500, &[]);
    seed_phase_pass(&store, "flow", "tasks", 4000, 4500, &[]);
    seed_phase_pass(&store, "flow", "implementation", 5000, 5500, &[]);
    seed_phase_pass(
        &store,
        "flow",
        "proposal",
        6000,
        6500,
        &[check_item("p2", true)],
    );

    store
        .apply_change_backtrack(&BacktrackCommand {
            change_id: "flow".to_owned(),
            phase: "design".to_owned(),
            to: "proposal".to_owned(),
            reason: "需求理解偏差".to_owned(),
            stale_dependents: vec!["tasks".to_owned(), "implementation".to_owned()],
        })
        .expect("回跳应成功");

    let phases = store.list_phase_records("flow").unwrap();
    let design = phases
        .iter()
        .rev()
        .find(|row| row.phase == "design")
        .expect("design 条目在场");
    assert_eq!(
        design.backtrack_to.as_deref(),
        Some("proposal"),
        "发起相位最新条目落回跳标记"
    );
    assert_eq!(
        design.backtrack_reason.as_deref(),
        Some("需求理解偏差"),
        "回跳因由落库"
    );
    assert!(!design.stale, "发起相位标记行本身不置 stale");

    // 目标最新 pass 置 stale；历史 attempt 不误伤
    let proposal_rows: Vec<_> = phases
        .iter()
        .filter(|row| row.phase == "proposal")
        .collect();
    assert_eq!(proposal_rows.len(), 2);
    assert!(!proposal_rows[0].stale, "历史 pass attempt 不误伤");
    assert!(proposal_rows[1].stale, "目标最新 pass 置 stale");

    // stale 闭包内全部相位条目翻转（多条闭包逐支核对）
    for dependent in ["tasks", "implementation"] {
        assert!(
            phases
                .iter()
                .filter(|row| row.phase == dependent)
                .all(|row| row.stale),
            "{dependent} 闭包内全条目 stale=true"
        );
    }
}

#[test]
fn apply_change_backtrack_stale闭包空vec仅回跳标记与目标stale无误伤() {
    let env = Env::new("change-backtrack-empty-closure");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow", 1000);
    seed_phase_pass(&store, "flow", "proposal", 2000, 2500, &[]);
    seed_phase_pass(&store, "flow", "design", 3000, 3500, &[]);
    seed_phase_pass(&store, "flow", "tasks", 4000, 4500, &[]);

    store
        .apply_change_backtrack(&BacktrackCommand {
            change_id: "flow".to_owned(),
            phase: "design".to_owned(),
            to: "proposal".to_owned(),
            reason: "回跳".to_owned(),
            stale_dependents: vec![],
        })
        .expect("空闭包回跳应成功");

    let phases = store.list_phase_records("flow").unwrap();
    let design = phases.iter().find(|row| row.phase == "design").unwrap();
    assert_eq!(
        design.backtrack_to.as_deref(),
        Some("proposal"),
        "仅回跳标记落库"
    );
    assert!(
        phases
            .iter()
            .find(|row| row.phase == "proposal")
            .expect("目标条目在场")
            .stale,
        "目标最新 pass 置 stale 独立于闭包"
    );
    assert!(
        phases
            .iter()
            .filter(|row| row.phase == "tasks")
            .all(|row| !row.stale),
        "stale_dependents 空 vec：无 stale 误伤"
    );
}

#[test]
fn apply_change_backtrack目标无pass条目不传播stale_发起相位无条目not_found() {
    let env = Env::new("change-backtrack-no-pass");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow", 1000);
    // 目标 proposal 仅有 fail 条目（无 pass）
    start_phase_ok(&store, "flow", "proposal", 2000);
    store
        .log_change_phase(&log_command(
            "flow",
            "proposal",
            Verdict::Fail,
            vec![],
            None,
            2500,
        ))
        .expect("目标 fail 落账");
    seed_phase_pass(&store, "flow", "design", 3000, 3500, &[]);
    seed_phase_pass(&store, "flow", "tasks", 4000, 4500, &[]);

    store
        .apply_change_backtrack(&BacktrackCommand {
            change_id: "flow".to_owned(),
            phase: "design".to_owned(),
            to: "proposal".to_owned(),
            reason: "目标无 pass".to_owned(),
            stale_dependents: vec!["tasks".to_owned()],
        })
        .expect("目标无 pass 条目回跳仍成功（no-op 不传播）");

    let phases = store.list_phase_records("flow").unwrap();
    let design = phases.iter().find(|row| row.phase == "design").unwrap();
    assert_eq!(
        design.backtrack_to.as_deref(),
        Some("proposal"),
        "回跳标记照常落库"
    );
    assert!(
        phases
            .iter()
            .filter(|row| row.phase == "proposal" || row.phase == "tasks")
            .all(|row| !row.stale),
        "目标无 pass 条目：不置 stale 也不向闭包传播（沿既往 mark_phase_stale 语义）"
    );

    // 发起相位无条目 → NotFound
    let err = store
        .apply_change_backtrack(&BacktrackCommand {
            change_id: "flow".to_owned(),
            phase: "ghost-phase".to_owned(),
            to: "proposal".to_owned(),
            reason: "发起相位无条目".to_owned(),
            stale_dependents: vec![],
        })
        .expect_err("发起相位无条目回跳应 Err");
    assert!(
        matches!(err, StoreError::NotFound(_)),
        "变体为 NotFound，实际: {err:?}"
    );
}

/// C3 回归锚定（state.rs 回跳标记契约）：发起相位常在其自身 stale 闭包内
/// （真实管线常态：test-gen 回跳 dev-design，下游闭包含 test-gen 自身）——
/// 回跳标记（backtrack_to / backtrack_reason）与闭包 stale 翻转同行叠加
/// 并存，任一写不得整行覆写另一写；重开 db 再读终态仍并存（与既往 JSON
/// 载体上标记 + 传播两次读改写的合成终态一致，corpus-backtrack-stale
/// golden 的 store 单点对应面）。
#[test]
fn apply_change_backtrack发起相位在自身stale闭包内_标记与stale同行叠加() {
    let env = Env::new("change-backtrack-origin-in-closure");
    let ws_path = env.db_path("ws");
    {
        let store = open_workspace_ok(&ws_path);
        create_change_ok(&store, "flow", 1000);
        // 真实管线相位链：回跳发起相位 = test-gen（下游闭包含自身），目标 =
        // dev-design；stale_dependents 与写面 stale_closure 同闭包口径
        seed_phase_pass(&store, "flow", "proposal", 2000, 2500, &[]);
        seed_phase_pass(&store, "flow", "dev-design", 3000, 3500, &[]);
        seed_phase_pass(&store, "flow", "test-design", 4000, 4500, &[]);
        seed_phase_pass(&store, "flow", "implement", 5000, 5500, &[]);
        seed_phase_pass(&store, "flow", "test-gen", 6000, 6500, &[]);

        store
            .apply_change_backtrack(&BacktrackCommand {
                change_id: "flow".to_owned(),
                phase: "test-gen".to_owned(),
                to: "dev-design".to_owned(),
                reason: "设计返工：缺产物区组件".to_owned(),
                stale_dependents: vec![
                    "test-design".to_owned(),
                    "implement".to_owned(),
                    "test-gen".to_owned(),
                ],
            })
            .expect("发起相位在闭包内的回跳应成功");

        let phases = store.list_phase_records("flow").unwrap();
        assert_eq!(phases.len(), 5, "回跳不增删条目行");

        let origin = phases
            .iter()
            .find(|row| row.phase == "test-gen")
            .expect("发起相位条目在场");
        assert_eq!(
            origin.backtrack_to.as_deref(),
            Some("dev-design"),
            "回跳标记落库"
        );
        assert_eq!(
            origin.backtrack_reason.as_deref(),
            Some("设计返工：缺产物区组件"),
            "回跳因由落库"
        );
        assert!(
            origin.stale,
            "发起相位在自身闭包内：标记与 stale 翻转同行并存（不得互相覆写）"
        );

        let target = phases
            .iter()
            .find(|row| row.phase == "dev-design")
            .expect("目标相位条目在场");
        assert!(target.stale, "目标最新 pass 置 stale");
        assert_eq!(target.backtrack_to, None, "目标行不落回跳标记");
        for dependent in ["test-design", "implement"] {
            assert!(
                phases
                    .iter()
                    .find(|row| row.phase == dependent)
                    .expect("闭包相位条目在场")
                    .stale,
                "{dependent} 闭包内翻转 stale=true"
            );
        }
        assert!(
            !phases
                .iter()
                .find(|row| row.phase == "proposal")
                .expect("上游相位条目在场")
                .stale,
            "上游相位（闭包外）不受影响"
        );
    }

    // drop 重开同一 db 文件：同位叠加终态持久（标记字段与 stale 位仍并存）
    let reopened = open_workspace_ok(&ws_path);
    let origin = reopened
        .list_phase_records("flow")
        .unwrap()
        .into_iter()
        .find(|row| row.phase == "test-gen")
        .expect("重开后发起相位条目在场");
    assert_eq!(origin.backtrack_to.as_deref(), Some("dev-design"));
    assert_eq!(
        origin.backtrack_reason.as_deref(),
        Some("设计返工：缺产物区组件")
    );
    assert!(origin.stale, "重开 db 后标记与 stale 同位叠加终态保持");
}

#[test]
fn amend_change_decision_session最新条目定点改写_重复幂等覆写_无条目not_found() {
    let env = Env::new("change-amend");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow", 1000);
    seed_phase_pass(&store, "flow", "proposal", 2000, 2500, &[]);
    seed_phase_pass(&store, "flow", "proposal", 3000, 3500, &[]);

    store
        .amend_change_decision_session("flow", "proposal", "ses-decision-1")
        .expect("挂账应成功");
    let phases = store.list_phase_records("flow").unwrap();
    assert_eq!(
        phases[0].decision_session_id, None,
        "多 attempt 在场时仅最新条目被改（定点锚定）"
    );
    assert_eq!(
        phases[1].decision_session_id.as_deref(),
        Some("ses-decision-1")
    );

    // 重复挂账幂等覆写（D9）：值替换不重复追加
    store
        .amend_change_decision_session("flow", "proposal", "ses-decision-2")
        .expect("重复挂账应成功");
    let phases = store.list_phase_records("flow").unwrap();
    assert_eq!(
        phases[1].decision_session_id.as_deref(),
        Some("ses-decision-2"),
        "幂等覆写同槽位"
    );

    // 该相位无任何条目 → NotFound
    let err = store
        .amend_change_decision_session("flow", "design", "ses-x")
        .expect_err("无条目相位挂账应 Err");
    assert!(
        matches!(err, StoreError::NotFound(_)),
        "变体为 NotFound（NotFound 面），实际: {err:?}"
    );
}

#[test]
fn set_change_archived按id翻转_status与archived_at落库_执行锚列清零_id与name不变_miss_not_found() {
    let env = Env::new("change-archived");
    let store = open_workspace_ok(&env.db_path("ws"));
    store
        .create_change_record(change_with_roots(
            "chg-arch-1",
            1000,
            Some(r"C:\wt\arch-change"),
            Some(r"C:\wt\arch-change\packages\desktop"),
        ))
        .expect("建档应成功");

    store
        .set_change_archived("chg-arch-1", 9000)
        .expect("归档翻转应成功");
    let record = store
        .find_change_record("chg-arch-1")
        .unwrap()
        .expect("归档后仍可按 id 寻址");
    assert_eq!(record.status, ChangeStatus::Archived, "status 翻转");
    assert_eq!(record.archived_at, Some(9000), "archived_at 落库");
    assert_eq!(record.worktree, None, "归档清零 worktree 列");
    assert_eq!(record.exec_root, None, "归档清零 exec_root 列");
    assert_eq!(record.id, "chg-arch-1", "主键 id 不变");
    assert_eq!(record.name, "subdir-change", "name 属性不变");

    let err = store
        .set_change_archived("ghost-id", 1)
        .expect_err("id miss 应 Err");
    assert!(
        matches!(err, StoreError::NotFound(_)),
        "变体为 NotFound，实际: {err:?}"
    );
    // name 串非寻址键：按 name 翻转同样 miss（旧 name 主键操作面退役）
    let err = store
        .set_change_archived("归档档", 2)
        .expect_err("name 串按 id 翻转应 miss");
    assert!(matches!(err, StoreError::NotFound(_)));
}

#[test]
fn append_change_step连续追加id严格max加1_逐字段回读_超长summary原样透传不截断() {
    let env = Env::new("change-step-append");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow", 1000);

    // 恰 500 字符不截断；超 500 字符原样透传——store 不做截断（StepRecord::new
    // 逐字拷贝；「≤500 字截断留痕」纪律归编排侧 D10，test-design「store 截断」
    // 行为与实现不一致，以实现为准断言原样落库）
    let exact_500 = "字".repeat(500);
    let long_800 = "长".repeat(800);
    assert_eq!(exact_500.chars().count(), 500);

    store
        .append_change_step(&step_command(
            "run-1",
            "flow",
            StepKind::PhaseNext,
            "ok",
            "轮次推进摘要",
            100,
        ))
        .expect("追加应成功");
    store
        .append_change_step(&step_command(
            "run-1",
            "flow",
            StepKind::StaticCheck,
            "ok",
            &exact_500,
            200,
        ))
        .expect("追加应成功");
    store
        .append_change_step(&step_command(
            "run-2",
            "flow",
            StepKind::TestExecution,
            "error",
            &long_800,
            300,
        ))
        .expect("追加应成功");

    let steps = store.list_change_steps("flow", None).unwrap();
    assert_eq!(steps.len(), 3, "三行齐落");
    assert_eq!(
        steps.iter().map(|row| row.id).collect::<Vec<_>>(),
        vec![1, 2, 3],
        "行 id 写事务内 max+1 严格递增"
    );

    // 逐字段回读一致
    assert_eq!(steps[0].run_id, "run-1");
    assert_eq!(steps[0].change_id, "flow");
    assert_eq!(steps[0].step_kind, StepKind::PhaseNext);
    assert_eq!(steps[0].status, "ok");
    assert_eq!(steps[0].timestamp, 100);
    assert_eq!(steps[0].summary, "轮次推进摘要");
    assert_eq!(steps[0].reference, None);
    assert_eq!(steps[1].step_kind, StepKind::StaticCheck);
    assert_eq!(
        steps[1].summary, exact_500,
        "恰 500 字符不截断（chars 口径原样）"
    );
    assert_eq!(steps[1].summary.chars().count(), 500);
    assert_eq!(
        steps[2].summary, long_800,
        "超 500 字符 store 原样透传（截断在编排侧）"
    );
    assert_eq!(steps[2].summary.chars().count(), 800);
    assert_eq!(steps[2].status, "error");
}

#[test]
fn append_change_step_reference随行落库() {
    let env = Env::new("change-step-reference");
    let store = open_workspace_ok(&env.db_path("ws"));
    let mut command = step_command("run-1", "flow", StepKind::StaticCheck, "ok", "摘要", 100);
    command.reference = Some("checks/reports/proposal".to_owned());

    store.append_change_step(&command).expect("追加应成功");

    let steps = store.list_change_steps("flow", None).unwrap();
    assert_eq!(
        steps[0].reference.as_deref(),
        Some("checks/reports/proposal"),
        "全量输出引用（报告目录 / 会话 id）随行落库"
    );
}

#[test]
fn list_change_steps多run全量按id序_run圈定单run_无步骤空vec() {
    let env = Env::new("change-steps-list");
    let store = open_workspace_ok(&env.db_path("ws"));

    // flow 名下三行跨两 run，另一 change 一行干扰项
    for (run, kind, status, ts) in [
        ("run-1", StepKind::PhaseNext, "ok", 100),
        ("run-2", StepKind::StaticCheck, "ok", 200),
        ("run-1", StepKind::TestExecution, "error", 300),
    ] {
        store
            .append_change_step(&step_command(run, "flow", kind, status, "摘要", ts))
            .expect("追加应成功");
    }
    store
        .append_change_step(&step_command(
            "run-9",
            "solo",
            StepKind::PhaseNext,
            "ok",
            "他档",
            400,
        ))
        .expect("追加应成功");

    let all = store.list_change_steps("flow", None).unwrap();
    assert_eq!(
        all.iter().map(|row| row.id).collect::<Vec<_>>(),
        vec![1, 2, 3],
        "按 change 全量枚举，落行序（id 升序）"
    );
    assert!(all.iter().all(|row| row.change_id == "flow"), "无他档混入");

    let run1 = store.list_change_steps("flow", Some("run-1")).unwrap();
    assert_eq!(
        run1.iter().map(|row| row.id).collect::<Vec<_>>(),
        vec![1, 3],
        "run_id 传 Some 圈定单 run 序列"
    );
    assert!(run1.iter().all(|row| row.run_id == "run-1"));

    assert!(
        store.list_change_steps("solo", None).unwrap().len() == 1,
        "他档各自枚举"
    );
    assert_eq!(
        store.list_change_steps("ghost", None).unwrap(),
        vec![],
        "无任何步骤返回空 vec（不 Err）"
    );
}

#[test]
fn list_phase_records多相位多attempt交错落账_按落行序checklist内联打包键序() {
    let env = Env::new("change-phases-list");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow", 1000);

    // 交错落账：proposal attempt1（三检查项）→ design attempt1（一项）→
    // proposal attempt2（两项）
    let proposal_v1 = vec![
        check_item("提案-检查一", true),
        check_item("提案-检查二", false),
        check_item("提案-检查三", true),
    ];
    let design_v1 = vec![check_item("设计-检查一", true)];
    let proposal_v2 = vec![
        check_item("提案二轮-检查一", true),
        check_item("提案二轮-检查二", false),
    ];
    start_phase_ok(&store, "flow", "proposal", 2000);
    store
        .log_change_phase(&log_command(
            "flow",
            "proposal",
            Verdict::Pass,
            proposal_v1.clone(),
            Some(2000),
            2500,
        ))
        .expect("落账应成功");
    start_phase_ok(&store, "flow", "design", 3000);
    store
        .log_change_phase(&log_command(
            "flow",
            "design",
            Verdict::Pass,
            design_v1.clone(),
            Some(3000),
            3500,
        ))
        .expect("落账应成功");
    start_phase_ok(&store, "flow", "proposal", 4000);
    store
        .log_change_phase(&log_command(
            "flow",
            "proposal",
            Verdict::Fail,
            proposal_v2.clone(),
            Some(4000),
            4500,
        ))
        .expect("落账应成功");

    let phases = store.list_phase_records("flow").unwrap();
    assert_eq!(
        phases
            .iter()
            .map(|row| (row.id, row.phase.as_str(), row.attempt))
            .collect::<Vec<_>>(),
        vec![(1, "proposal", 1), (2, "design", 1), (3, "proposal", 2)],
        "相位行序列按落行序（id 升序），多相位多 attempt 交错不重排"
    );
    assert_eq!(phases[0].checklist, proposal_v1, "checklist 内联按打包键序");
    assert_eq!(phases[1].checklist, design_v1);
    assert_eq!(phases[2].checklist, proposal_v2);

    // 与直查 ChecklistItemRecord 序一致：信封主键自然序即打包键序
    // （高 64 位 phase_id → 低 64 位 item_index）
    let keys = store
        .scan("checklist_item", 0, 10)
        .unwrap()
        .records
        .into_iter()
        .map(|envelope| {
            envelope.key["itemKey"]
                .as_str()
                .expect("itemKey 为串")
                .to_owned()
        })
        .collect::<Vec<_>>();
    let expected_keys: Vec<String> = [(1i64, 0u32), (1, 1), (1, 2), (2, 0), (3, 0), (3, 1)]
        .into_iter()
        .map(|(phase_id, index)| format!("{:#034x}", pack_checklist_item_key(phase_id, index)))
        .collect();
    assert_eq!(
        keys, expected_keys,
        "直查子行主键自然序 = 打包键序 = evaluator 输出序"
    );
}

#[test]
fn 信封零改动覆盖四新模型_list_models计数与scan信封可读() {
    let env = Env::new("change-envelope");
    let store = open_workspace_ok(&env.db_path("ws"));

    // 种子：建档 1 + 相位行 1（含两条检查项子行）+ 步骤审计行 1
    store
        .create_change_record(change_archive("chg-envelope", "展示档", 1000))
        .expect("建档应成功");
    start_phase_ok(&store, "chg-envelope", "proposal", 2000);
    store
        .log_change_phase(&log_command(
            "chg-envelope",
            "proposal",
            Verdict::Pass,
            vec![check_item("检查项一", true), check_item("检查项二", false)],
            Some(2000),
            3000,
        ))
        .expect("落账应成功");
    store
        .append_change_step(&step_command(
            "run-1",
            "chg-envelope",
            StepKind::PhaseLog,
            "ok",
            "落账",
            4000,
        ))
        .expect("追加应成功");

    // 既有信封注册面零改动：workspace 组 4→8 后计数与实有记录数一致
    let models = store.list_models().unwrap();
    assert_eq!(
        models
            .iter()
            .map(|model| (model.name.as_str(), model.count))
            .collect::<Vec<_>>(),
        vec![
            ("agent_run", 0),
            ("session", 0),
            ("session_event", 0),
            ("explore", 0),
            ("change", 1),
            ("phase", 1),
            ("checklist_item", 2),
            ("step", 1),
            ("run", 0),
            ("run_node", 0),
            ("run_edge", 0),
            ("session_preamble", 0),
            ("workspace_default_agent", 0)
        ],
        "change 流程状态四模型经既有 list_models 覆盖（run 三模型 / 会话系统提示词快照 / workspace 默认 agent 选择计数 0 也列出）"
    );

    // scan 零改动可读四新模型记录信封（change 信封 key = 记录 id 主键投影）
    let changes = store.scan("change", 0, 10).unwrap().records;
    assert_eq!(changes.len(), 1);
    assert_eq!(
        changes[0].key,
        serde_json::json!("chg-envelope"),
        "change 主键 = 身份锚 id（自 name 面翻转）"
    );
    assert_eq!(
        changes[0].value["name"],
        serde_json::json!("展示档"),
        "value 内 name 仍为普通属性在场"
    );
    assert_eq!(
        changes[0].value["activePhase"],
        serde_json::Value::Null,
        "active_phase 清位后信封出 null"
    );

    let phases = store.scan("phase", 0, 10).unwrap().records;
    assert_eq!(phases.len(), 1);
    assert_eq!(phases[0].key, serde_json::json!(1), "phase 主键 = id");

    // checklist_item 信封 key 为 {phaseId, itemKey} 对象，itemKey 为十六进制串
    let items = store.scan("checklist_item", 0, 10).unwrap().records;
    assert_eq!(items.len(), 2);
    for (envelope, index) in items.iter().zip([0u32, 1]) {
        assert_eq!(
            envelope.key["phaseId"],
            serde_json::json!(1),
            "信封 key 为 {{phaseId, itemKey}} 对象"
        );
        assert_eq!(
            envelope.key["itemKey"],
            serde_json::json!(format!("{:#034x}", pack_checklist_item_key(1, index))),
            "itemKey 为打包键十六进制串原值"
        );
    }

    let steps = store.scan("step", 0, 10).unwrap().records;
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].key, serde_json::json!(1), "step 主键 = id");
    assert_eq!(steps[0].value["runId"], serde_json::json!("run-1"));
}

// ---------------------------------------------------------------------------
// change 建档表坏行语料（fixtures/README 矩阵「坏行」覆盖面）：db 文件直写
// 字节注入 native_model 解码失败行 → 读侧 StoreError 显式记因不静默。坏字节
// 行经公共 API 不可达（native_db 不暴露裸表句柄），经裸 redb 同文件直写注入
// ——注入前后均不触碰 Store 内部状态，调用方须先 drop Store 归还文件锁。
// ---------------------------------------------------------------------------

/// change 建档表 redb 裸表键镜像（仅为坏行直写注入而设）：与 native_db 内部
/// 键类型同 TypeName（`DatabaseInnerKeyValue`，UserDefined 分类）且按原始
/// 字节比较——任一不符 redb open_table 即 TableTypeMismatch 拒开。
#[derive(Debug)]
struct RawNativeDbKey(Vec<u8>);

impl redb::Value for RawNativeDbKey {
    type SelfType<'a> = RawNativeDbKey;
    type AsBytes<'a> = &'a [u8];

    fn fixed_width() -> Option<usize> {
        None
    }

    fn from_bytes<'a>(data: &'a [u8]) -> Self::SelfType<'a>
    where
        Self: 'a,
    {
        Self(data.to_vec())
    }

    fn as_bytes<'a, 'b: 'a>(value: &'a Self::SelfType<'b>) -> Self::AsBytes<'a> {
        &value.0
    }

    fn type_name() -> redb::TypeName {
        redb::TypeName::new("DatabaseInnerKeyValue")
    }
}

impl redb::Key for RawNativeDbKey {
    fn compare(data1: &[u8], data2: &[u8]) -> std::cmp::Ordering {
        data1.cmp(data2)
    }
}

/// change 建档表裸表名（native_db 内部表命名公式：
/// `{native_model_id}_{native_model_version}_{主键字段名小写}`；ChangeRecord
/// id=9 / version=5（新增 exec_root 列——旧 9_4_id / 9_3_id / 9_2_name 表对新读面
/// 结构性不可见）/ 主键 `id`）。
const CHANGE_RECORD_TABLE: &str = "9_5_id";

/// explore 记录表裸表名（ExploreRecord id=4 / version=4（新增 session_id 列——旧
/// 4_3_id 表对新读面结构性不可见）/ 主键 `id`；explore-name-file-binding）。
const EXPLORE_RECORD_TABLE: &str = "4_4_id";

/// 旧形态物表名（身份换锚前：9:v2 主键 `name`；加 title 列前：9:v3 主键 `id`；
/// explore 加新列前：4:v1 / 4:v3 主键 `id`）——表名机制第二道防线断言锚：新读面结构性
/// 不可见。
const OLD_CHANGE_RECORD_TABLE: &str = "9_2_name";
const RETIRED_CHANGE_RECORD_V3_TABLE: &str = "9_3_id";
const RETIRED_EXPLORE_RECORD_V1_TABLE: &str = "4_1_id";
const RETIRED_EXPLORE_RECORD_V3_TABLE: &str = "4_3_id";

/// 相位 / 步骤 / run 记录物表名与归属列二级索引表名（版本段换锚：10:v2 / 12:v2
/// / 13:v2，归属列 `change_id`；run 主键 `run_id`）。
const PHASE_RECORD_TABLE: &str = "10_2_id";
const PHASE_RECORD_CHANGE_ID_INDEX: &str = "10_2_change_id";
const STEP_RECORD_TABLE: &str = "12_2_id";
const STEP_RECORD_CHANGE_ID_INDEX: &str = "12_2_change_id";
const RUN_RECORD_TABLE: &str = "13_2_run_id";
const RUN_RECORD_CHANGE_ID_INDEX: &str = "13_2_change_id";

/// 库级格式版本标记物表名（StoreMetaRecord 15:v1 主键字段 `key`；表内固定单键
/// 行 `format`，值 = `format_version`）。
const STORE_META_TABLE: &str = "15_1_key";

/// 物表名公式单点（native_db 内部命名：`{id}_{version}_{主键字段名小写}`）。
fn native_db_table_name(id: u32, version: u32, key_field: &str) -> String {
    format!("{id}_{version}_{key_field}")
}

/// 裸 redb 读库级格式版本标记（`15_1_key` 表固定单键 `format` 行）：`None` =
/// 标记缺失（作废判定源）。调用方须先 drop Store 归还文件锁。
fn read_workspace_format_marker(path: &Path) -> Option<u32> {
    let db = redb::Database::open(path).expect("裸开 db 读标记应成功");
    let r = db.begin_read().expect("开启读事务失败");
    let table: redb::TableDefinition<RawNativeDbKey, &[u8]> =
        redb::TableDefinition::new(STORE_META_TABLE);
    let rows = r
        .open_table(table)
        .expect("格式标记表应已随建库就位，实际拒开");
    let raw = rows
        .get(RawNativeDbKey(
            WORKSPACE_STORE_FORMAT_KEY.as_bytes().to_vec(),
        ))
        .expect("读取格式标记行失败")?;
    let (record, version) = native_model::decode::<StoreMetaRecord>(raw.value().to_vec())
        .expect("格式标记行按 StoreMetaRecord 解码应成功");
    assert_eq!(version, 1, "标记模型版本段 15:v1");
    assert_eq!(record.key, WORKSPACE_STORE_FORMAT_KEY);
    Some(record.format_version)
}

/// 裸 redb 抹除库级格式版本标记行（预置「缺标记旧形态库」——作废重建触发条件）。
fn remove_workspace_format_marker(path: &Path) {
    let db = redb::Database::open(path).expect("裸开 db 抹标记应成功");
    let rw = db.begin_write().expect("开启写事务失败");
    {
        let table: redb::TableDefinition<RawNativeDbKey, &[u8]> =
            redb::TableDefinition::new(STORE_META_TABLE);
        let mut rows = rw.open_table(table).expect("打开格式标记表应成功");
        let removed = rows
            .remove(RawNativeDbKey(
                WORKSPACE_STORE_FORMAT_KEY.as_bytes().to_vec(),
            ))
            .expect("抹除格式标记行失败");
        assert!(removed.is_some(), "标记行在被抹除");
    }
    rw.commit().expect("提交抹标记事务失败");
}

/// 裸 redb 覆写库级格式版本标记行为指定版本号（预置「标记低于当前」形态）。
fn overwrite_workspace_format_marker(path: &Path, version: u32) {
    let payload = native_model::encode(&StoreMetaRecord {
        key: WORKSPACE_STORE_FORMAT_KEY.to_owned(),
        format_version: version,
    })
    .expect("编码标记行失败");
    let db = redb::Database::open(path).expect("裸开 db 覆写标记应成功");
    let rw = db.begin_write().expect("开启写事务失败");
    {
        let table: redb::TableDefinition<RawNativeDbKey, &[u8]> =
            redb::TableDefinition::new(STORE_META_TABLE);
        let mut rows = rw.open_table(table).expect("打开格式标记表应成功");
        rows.insert(
            RawNativeDbKey(WORKSPACE_STORE_FORMAT_KEY.as_bytes().to_vec()),
            payload.as_slice(),
        )
        .expect("覆写标记行应成功");
    }
    rw.commit().expect("提交覆写标记事务失败");
}

/// 裸 redb 向旧形态物表 `9_2_name` 直写 name 主键行（旧形态库预置——表名机制
/// 第二道防线的数据面：新读面零可达）。旧形态行载荷已无解码方，任意字节即可
/// ——本行断言面是「结构性不可达」，不是载荷可读性。
fn inject_old_shape_change_row(path: &Path, name_key: &str) {
    let db = redb::Database::open(path).expect("裸开 db 注入旧形态行应成功");
    let rw = db.begin_write().expect("开启注入写事务失败");
    {
        let table: redb::TableDefinition<RawNativeDbKey, &[u8]> =
            redb::TableDefinition::new(OLD_CHANGE_RECORD_TABLE);
        let mut rows = rw.open_table(table).expect("打开旧形态物表应成功");
        rows.insert(
            RawNativeDbKey(name_key.as_bytes().to_vec()),
            b"legacy-name-keyed-row".as_slice(),
        )
        .expect("注入旧形态行应成功");
    }
    rw.commit().expect("提交注入事务失败");
}

/// 裸 redb 库内物表名清单（主键表 + 二级索引 multimap 表合并，排序稳定）。
fn physical_table_names(path: &Path) -> Vec<String> {
    let db = redb::Database::open(path).expect("裸开 db 列表名应成功");
    let r = db.begin_read().expect("开启读事务失败");
    let mut names: Vec<String> = r
        .list_tables()
        .expect("列表名失败")
        .map(|table| redb::TableHandle::name(&table).to_owned())
        .chain(
            r.list_multimap_tables()
                .expect("列 multimap 表名失败")
                .map(|table| redb::MultimapTableHandle::name(&table).to_owned()),
        )
        .collect();
    names.sort();
    names
}

/// 预置缺标记旧形态 workspace 库（作废重建触发形态）：真实 open_workspace 建出
/// 合法库 → drop 归还文件锁 → 裸 redb 抹格式标记 + 向旧物表 `9_2_name` 直写
/// name 主键行（模拟身份换锚前的存量库：缺标记、旧表持行、零迁移路径）。
fn preset_old_shape_workspace_db(path: &Path, legacy_names: &[&str]) {
    open_workspace_ok(path);
    remove_workspace_format_marker(path);
    for name in legacy_names {
        inject_old_shape_change_row(path, name);
    }
}

// ---------------------------------------------------------------------------
// 表名版本段映射（AC-8 表名机制）：物表名与 native_db 命名公式同源断言 +
// 真实库物表名清单对照（`9_5_id` / `4_4_id` 反转 9_4_id / 9_3_id / 4_3_id / 4_2_id / 4_1_id）
// ---------------------------------------------------------------------------

#[test]
fn 表名版本段映射_物表名与命名公式同源_旧表名零在场() {
    // 公式锚：`{native_model_id}_{version}_{主键字段名小写}`——与 model_test
    // 版本段断言同源；模型 id / 版本 / 主键字段名任一演进即两处同改
    assert_eq!(
        CHANGE_RECORD_TABLE,
        native_db_table_name(
            <ChangeRecord as native_model::Model>::native_model_id(),
            <ChangeRecord as native_model::Model>::native_model_version(),
            "id"
        ),
        "change 建档物表名与 native_db 内部命名公式一致"
    );
    assert_eq!(
        CHANGE_RECORD_TABLE, "9_5_id",
        "change 建档物表 9_5_id（v5 新增 exec_root 列：9_4_id → 9_5_id）"
    );
    assert_eq!(
        EXPLORE_RECORD_TABLE,
        native_db_table_name(
            <ExploreRecord as native_model::Model>::native_model_id(),
            <ExploreRecord as native_model::Model>::native_model_version(),
            "id"
        ),
        "explore 记录物表名与 native_db 内部命名公式一致"
    );
    assert_eq!(
        EXPLORE_RECORD_TABLE, "4_4_id",
        "explore 物表 4_4_id（v4 新增 session_id 列：4_3_id → 4_4_id）"
    );
    assert_eq!(PHASE_RECORD_TABLE, "10_2_id", "相位物表 10:v2 主键 id");
    assert_eq!(
        PHASE_RECORD_CHANGE_ID_INDEX, "10_2_change_id",
        "相位归属列二级索引表（10:v2 换锚 change → change_id）"
    );
    assert_eq!(STEP_RECORD_TABLE, "12_2_id", "步骤物表 12:v2 主键 id");
    assert_eq!(STEP_RECORD_CHANGE_ID_INDEX, "12_2_change_id");
    assert_eq!(
        RUN_RECORD_TABLE, "13_2_run_id",
        "run 物表 13:v2 主键 run_id"
    );
    assert_eq!(RUN_RECORD_CHANGE_ID_INDEX, "13_2_change_id");
    assert_eq!(
        STORE_META_TABLE, "15_1_key",
        "格式标记物表 15:v1 主键字段 key（固定单键行 `format`；test-design 记 `15_1_format` 指该单键值，物表名按公式取字段名）"
    );

    // 真实库物表名清单对照：native_db 建表点唯一，清单即注册面
    let env = Env::new("table-names");
    let ws_path = env.db_path("ws");
    {
        let _store = open_workspace_ok(&ws_path);
    } // 文件锁归还后方可裸列
    let names = physical_table_names(&ws_path);
    for expected in [
        CHANGE_RECORD_TABLE,
        EXPLORE_RECORD_TABLE,
        PHASE_RECORD_TABLE,
        PHASE_RECORD_CHANGE_ID_INDEX,
        STEP_RECORD_TABLE,
        STEP_RECORD_CHANGE_ID_INDEX,
        RUN_RECORD_TABLE,
        RUN_RECORD_CHANGE_ID_INDEX,
        STORE_META_TABLE,
    ] {
        assert!(
            names.iter().any(|name| name == expected),
            "物表 {expected} 应在库内，实际清单: {names:?}"
        );
    }
    for retired in [
        "9_2_name",
        RETIRED_CHANGE_RECORD_V3_TABLE,
        "4_2_id",
        RETIRED_EXPLORE_RECORD_V1_TABLE,
        RETIRED_EXPLORE_RECORD_V3_TABLE,
        "10_1_change",
        "12_1_change",
        "13_1_change",
    ] {
        assert!(
            !names.iter().any(|name| name == retired),
            "旧物表 {retired} 零在场（加字段 / 身份换锚后结构性不可见），实际清单: {names:?}"
        );
    }
}

/// db 文件直写字节注入：向 change 建档表插入一行 native_model 解码失败行
/// （合法建档行——`new` 携 id 身份锚 + name 属性——的库内字节截去尾部 payload
/// ——头部 8 字节保全使 native_model 信封解析仍可走通，bincode 解码必然失败）。
/// 行键 = 记录 id 字节（native_db 主键即 `to_key()` 原始字节）。调用方必须先
/// drop Store 释放文件锁（redb 单写者文件锁语义）。
fn inject_corrupt_change_row(path: &Path, id: &str, name: &str, created_at: i64) {
    assert_eq!(
        CHANGE_RECORD_TABLE,
        native_db_table_name(
            <ChangeRecord as native_model::Model>::native_model_id(),
            <ChangeRecord as native_model::Model>::native_model_version(),
            "id"
        ),
        "裸表名与 native_db 内部命名公式一致（模型 id / 版本演进时随动改写）"
    );
    let valid = <ChangeRecord as native_model::Model>::native_model_encode(&ChangeRecord::new(
        id,
        name,
        "requirement",
        created_at,
        None,
        None,
        None,
    ))
    .expect("编码合法建档行失败");
    let valid_len = valid.len();
    let mut corrupt = valid;
    corrupt.truncate(9); // 头部 8 字节 + 1 字节 payload：截断形态的坏字节行
    assert!(corrupt.len() < valid_len, "坏行须为合法行的截断形态");

    let db = redb::Database::open(path).expect("裸开 db 注入坏行应成功");
    let table: redb::TableDefinition<RawNativeDbKey, &[u8]> =
        redb::TableDefinition::new(CHANGE_RECORD_TABLE);
    let rw = db.begin_write().expect("开启注入写事务失败");
    {
        let mut rows = rw.open_table(table).expect("打开 change 建档表应成功");
        rows.insert(RawNativeDbKey(id.as_bytes().to_vec()), corrupt.as_slice())
            .expect("注入坏行应成功");
    }
    rw.commit().expect("提交注入事务失败");
}

#[test]
fn 建档表坏行直写注入_读侧store_error显式记因不静默() {
    let env = Env::new("change-corrupt-row");
    let ws_path = env.db_path("ws");

    // 种子：合法建档行经公共 API 落库（坏行与良行同表共存）
    {
        let store = open_workspace_ok(&ws_path);
        store
            .create_change_record(change_archive("chg-good", "良档", 1000))
            .expect("建档应成功");
    } // 文件锁归还

    inject_corrupt_change_row(&ws_path, "chg-corrupt", "坏档", 2000);

    // 单行坏字节 ≠ 整库损坏：重开成功（与整库损坏 open Err 用例相区分）
    let store = open_workspace_ok(&ws_path);

    // 全表读：清单读面 StoreError 显式记因（db: 前缀 + 遍历语境），不静默
    // 跳过坏行仅返回良行
    let err = store
        .list_change_records()
        .expect_err("坏行在场的全表读必须显式 Err，不得静默跳过");
    assert!(matches!(err, StoreError::Db(_)), "变体为 Db，实际: {err:?}");
    assert!(
        err.to_string().starts_with("db:") && err.to_string().contains("遍历建档清单"),
        "错误串带 db: 前缀与读语境记因，实际: {err}"
    );

    // 主键 id 直查坏行：解码失败显式 Err，不静默降级 Ok(None)（未建档误判防线）
    let err = store
        .find_change_record("chg-corrupt")
        .expect_err("坏行主键直查必须显式 Err，不得误判为未建档 None");
    assert!(matches!(err, StoreError::Db(_)), "变体为 Db，实际: {err:?}");
    assert!(
        err.to_string().contains("读取建档记录"),
        "错误串含直查语境记因，实际: {err}"
    );
    // 坏行以 id 为键：name 串直查不触坏行（name 非寻址键）
    assert_eq!(store.find_change_record("坏档").unwrap(), None);

    // 持久性：坏行是库内持久状态，再读仍 Err（非瞬时故障）
    assert!(store.list_change_records().is_err());
}

// ---------------------------------------------------------------------------
// ChangeRecord 双字段映射往返（AC-1：worktree / base_commit 随建档入列）；
// 存量库跨形态 additive 概念退役——旧形态一律作废重建（见「workspace 库格式
// 版本段」段）
// ---------------------------------------------------------------------------

/// 双字段映射往返：`create_change_record`（ChangeStateRecord 携 Some 两字段）→
/// find / list 读出逐字段一致；重开同一 db 文件再读仍一致（真件回环——AC-1
/// 新建档半边）；None 两态同往返。
#[test]
fn change记录双字段映射往返_重开库仍一致() {
    let env = Env::new("change-worktree-roundtrip");
    let ws_path = env.db_path("ws");

    let seeded = {
        let store = open_workspace_ok(&ws_path);
        let mut with_fields = change_archive("wt-change", "wt-change", 1000);
        with_fields.worktree = Some(r"C:\app-data\worktrees\seg\wt-change".to_owned());
        with_fields.base_commit = Some("0000000000000000000000000000000000000001".to_owned());
        store
            .create_change_record(with_fields)
            .expect("建档（携 worktree / base_commit）应成功");
        // legacy 形态（None 两态）同库共存
        create_change_ok(&store, "legacy-change", 2000);
        store
    }; // 文件锁归还

    // 首开读面：find / list 双字段逐字段一致
    let find_hit = seeded
        .find_change_record("wt-change")
        .expect("查档应成功")
        .expect("建档在案");
    assert_eq!(
        find_hit.worktree.as_deref(),
        Some(r"C:\app-data\worktrees\seg\wt-change"),
        "worktree 映射往返一致"
    );
    assert_eq!(
        find_hit.base_commit.as_deref(),
        Some("0000000000000000000000000000000000000001"),
        "base_commit 映射往返一致"
    );
    let records = seeded.list_change_records().expect("清单应成功");
    let listed = records
        .iter()
        .find(|record| record.name == "wt-change")
        .expect("清单应含 wt-change");
    assert_eq!(listed.worktree, find_hit.worktree, "list 半边同往返");
    assert_eq!(listed.base_commit, find_hit.base_commit);
    let legacy = records
        .iter()
        .find(|record| record.name == "legacy-change")
        .expect("清单应含 legacy-change");
    assert_eq!(legacy.worktree, None, "None 两态同往返");
    assert_eq!(legacy.base_commit, None);
    drop(seeded);

    // 重开同一 db 文件再读仍一致（持久化回环——非内存态）
    let reopened = open_workspace_ok(&ws_path);
    let reread = reopened
        .find_change_record("wt-change")
        .expect("重开查档应成功")
        .expect("建档在案");
    assert_eq!(
        reread.worktree.as_deref(),
        Some(r"C:\app-data\worktrees\seg\wt-change"),
        "重开后 worktree 仍一致"
    );
    assert_eq!(
        reread.base_commit.as_deref(),
        Some("0000000000000000000000000000000000000001"),
        "重开后 base_commit 仍一致"
    );
}

// ---------------------------------------------------------------------------
// run 域操作面 + 启动标定（unify-run-state-persistence）：每 run 两写 / 整包
// 原子回滚 / 悬挂杀除 / 幂等标定 / open_workspace 挂点——tempfile 真件库真实
// 事务，「中途死亡」以构造残留（start 后不 finish）承载，零 mock
// ---------------------------------------------------------------------------

use workflow::state::{
    RunEdgeEntry, RunEdgeKind, RunFinishCommand, RunNodeEntry, RunNodeStateRecord, RunStartCommand,
    RunStatus, RunStepKind, RunStepStatus,
};

/// run 发起命令 fixture（确定性时间戳显式注入）。
fn run_start_cmd(run_id: &str, change: &str, started_at: i64) -> RunStartCommand {
    RunStartCommand {
        run_id: run_id.to_owned(),
        change_id: change.to_owned(),
        started_at,
    }
}

/// run 收口节点整包条目 fixture（稳定身份键：实例号显式注入）。
fn run_node_entry(
    phase: &str,
    attempt: u32,
    step: RunStepKind,
    status: RunStepStatus,
    instance_no: u32,
) -> RunNodeEntry {
    RunNodeEntry {
        phase: phase.to_owned(),
        attempt,
        step,
        instance_no,
        status,
        session_id: None,
        detail: None,
        output_ref: None,
        started_at: 1_727_000_000_000,
        ended_at: Some(1_727_000_060_000),
        token_input: None,
        token_output: None,
    }
}

/// run 收口边整包条目 fixture（端点显式注入）。
fn run_edge_entry(from: &str, to: &str, kind: RunEdgeKind) -> RunEdgeEntry {
    RunEdgeEntry {
        from_node_key: from.to_owned(),
        to_node_key: to.to_owned(),
        edge_kind: kind,
    }
}

/// run 收口命令 fixture（节点 + 边整包显式注入）。
fn run_finish_cmd(
    run_id: &str,
    change: &str,
    status: RunStatus,
    reason: Option<&str>,
    finished_at: i64,
    nodes: Vec<RunNodeEntry>,
    edges: Vec<RunEdgeEntry>,
) -> RunFinishCommand {
    RunFinishCommand {
        run_id: run_id.to_owned(),
        change_id: change.to_owned(),
        status,
        reason: reason.map(str::to_owned),
        finished_at,
        nodes,
        edges,
    }
}

/// start_change_run 建 running 行回读一致（AC-1/AC-2 第一写）：status=running、
/// finished_at=None、started_at 命令携带原值（零钟面——corpus 确定性口径）。
#[test]
fn start_change_run建running行回读一致() {
    let env = Env::new("run-start");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);

    store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
        .expect("start_change_run 应成功");

    let runs = store.list_change_runs("flow-run").expect("list 应成功");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].run_id, "run-100");
    assert_eq!(runs[0].change_id, "flow-run");
    assert_eq!(runs[0].status, RunStatus::Running, "running 行起步");
    assert_eq!(runs[0].started_at, 2000, "started_at 原值（命令携带）");
    assert_eq!(runs[0].finished_at, None);
    assert_eq!(runs[0].reason, None);
}

/// 同 run_id 二次 start_change_run → Conflict（AC-1 主键唯一防线）。
#[test]
fn start_change_run同run_id冲突() {
    let env = Env::new("run-start-conflict");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
        .expect("首次发起应成功");

    let err = store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 3000))
        .expect_err("同 run_id 二次发起应 Err");
    assert!(
        matches!(err, StoreError::Conflict(_)),
        "Conflict 变体: {err:?}"
    );
    let runs = store.list_change_runs("flow-run").expect("list 应成功");
    assert_eq!(runs.len(), 1, "冲突零新增行");
    assert_eq!(runs[0].started_at, 2000, "原行不被改写");
}

/// finish_change_run 单事务整包（AC-3/AC-5）：节点十词汇全量 + 四 kind 边一次
/// 落、node_seq / edge_seq 保序、整包 timestamp 全等于 finished_at 同刻、
/// instance_no / output_ref 逐字段透传。
#[test]
fn finish_change_run单事务整包_全词汇与四kind边同刻() {
    let env = Env::new("run-finish");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
        .expect("发起应成功");

    let nodes = vec![
        run_node_entry(
            "implement",
            1,
            RunStepKind::PhaseStart,
            RunStepStatus::Passed,
            0,
        ),
        run_node_entry(
            "implement",
            1,
            RunStepKind::Executor,
            RunStepStatus::Passed,
            0,
        ),
        run_node_entry(
            "implement",
            1,
            RunStepKind::StaticCheck,
            RunStepStatus::Failed,
            0,
        ),
        run_node_entry(
            "implement",
            1,
            RunStepKind::Executor,
            RunStepStatus::Passed,
            1,
        ),
        run_node_entry(
            "implement",
            1,
            RunStepKind::Evaluator,
            RunStepStatus::Passed,
            0,
        ),
        run_node_entry(
            "implement",
            1,
            RunStepKind::VerdictGate,
            RunStepStatus::Passed,
            0,
        ),
        run_node_entry(
            "implement",
            1,
            RunStepKind::PhaseLog,
            RunStepStatus::Passed,
            0,
        ),
        run_node_entry(
            "test-execution",
            1,
            RunStepKind::TestExecution,
            RunStepStatus::Passed,
            0,
        ),
        run_node_entry(
            "code-review",
            1,
            RunStepKind::Decision,
            RunStepStatus::Passed,
            0,
        ),
        run_node_entry(
            "code-review",
            1,
            RunStepKind::RetryGate,
            RunStepStatus::Passed,
            0,
        ),
        run_node_entry(
            "code-review",
            1,
            RunStepKind::WhitelistGate,
            RunStepStatus::Passed,
            0,
        ),
    ];
    let mut with_fields = nodes;
    with_fields[1].session_id = Some("ses-exec-1".to_owned());
    with_fields[1].detail = Some("实现完成".to_owned());
    with_fields[2].output_ref = Some("exec-1727000009000".to_owned());
    with_fields[7].session_id = None;
    let edges = vec![
        run_edge_entry(
            "implement:1:phase_start:0",
            "implement:1:executor:0",
            RunEdgeKind::Forward,
        ),
        run_edge_entry(
            "implement:1:static_check:0",
            "implement:1:executor:1",
            RunEdgeKind::Feedback,
        ),
        run_edge_entry(
            "implement:1:executor:1",
            "implement:1:evaluator:0",
            RunEdgeKind::Retry,
        ),
        run_edge_entry(
            "code-review:1:whitelist_gate:0",
            "test-execution:1:test_execution:0",
            RunEdgeKind::Backtrack,
        ),
    ];
    store
        .finish_change_run(&run_finish_cmd(
            "run-100",
            "flow-run",
            RunStatus::Completed,
            Some("All phases have passed."),
            9000,
            with_fields,
            edges.clone(),
        ))
        .expect("收口应成功");

    let runs = store.list_change_runs("flow-run").expect("list 应成功");
    assert_eq!(runs[0].status, RunStatus::Completed);
    assert_eq!(runs[0].reason.as_deref(), Some("All phases have passed."));
    assert_eq!(runs[0].finished_at, Some(9000));

    let rows: Vec<RunNodeStateRecord> = store.list_run_nodes("run-100").expect("节点读应成功");
    assert_eq!(rows.len(), 11, "节点整包十词汇全量（零过滤）");
    assert_eq!(
        rows.iter().map(|row| row.step).collect::<Vec<_>>(),
        vec![
            RunStepKind::PhaseStart,
            RunStepKind::Executor,
            RunStepKind::StaticCheck,
            RunStepKind::Executor,
            RunStepKind::Evaluator,
            RunStepKind::VerdictGate,
            RunStepKind::PhaseLog,
            RunStepKind::TestExecution,
            RunStepKind::Decision,
            RunStepKind::RetryGate,
            RunStepKind::WhitelistGate,
        ],
        "节点按 node_seq 升序 = emit 序（十值全词汇）"
    );
    // 库读序 = node_seq 升序（映射层不另行暴露包装键；身份键四元组序面按序断言）
    assert_eq!(
        rows.iter().map(|row| row.instance_no).collect::<Vec<_>>(),
        vec![0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0],
        "实例号按库读序（feedback 重跑第二位）"
    );
    for row in &rows {
        assert_eq!(
            row.timestamp, 9000,
            "整包同刻 = finished_at（corpus 确定性）"
        );
        assert_eq!(row.run_id, "run-100", "run_id 二级索引圈定");
        assert_eq!(row.change_id, "flow-run", "归属列随收口");
    }
    assert_eq!(rows[1].session_id.as_deref(), Some("ses-exec-1"));
    assert_eq!(rows[1].detail.as_deref(), Some("实现完成"));
    assert_eq!(
        rows[2].output_ref.as_deref(),
        Some("exec-1727000009000"),
        "output_ref 透传（引用可回查）"
    );
    assert_eq!(rows[3].instance_no, 1, "feedback 重跑实例号落行");
    assert_eq!(rows[7].session_id, None, "两态透传（工具步 None）");

    // 边整包：edge_seq 升序 = emit 序、四 kind 零过滤、端点身份串
    let edge_rows = store.list_run_edges("run-100").expect("边读应成功");
    assert_eq!(edge_rows.len(), 4, "边整包四行");
    assert_eq!(
        edge_rows
            .iter()
            .map(|row| row.edge_kind)
            .collect::<Vec<_>>(),
        vec![
            RunEdgeKind::Forward,
            RunEdgeKind::Feedback,
            RunEdgeKind::Retry,
            RunEdgeKind::Backtrack,
        ]
    );
    assert_eq!(
        edge_rows
            .iter()
            .map(|row| row.from_node_key.as_str())
            .collect::<Vec<_>>(),
        vec![
            "implement:1:phase_start:0",
            "implement:1:static_check:0",
            "implement:1:executor:1",
            "code-review:1:whitelist_gate:0",
        ],
        "边按库读序 = edge_seq 升序（emit 序）"
    );
    assert_eq!(edge_rows[1].from_node_key, "implement:1:static_check:0");
    assert_eq!(edge_rows[1].to_node_key, "implement:1:executor:1");
    for row in &edge_rows {
        assert_eq!(row.timestamp, 9000, "边整包同刻");
        assert_eq!(row.run_id, "run-100");
    }
    // 节点身份串与边端点同口径（phase:attempt:step:instance_no 组装式）
    let node_identity = format!(
        "{}:{}:{}:{}",
        rows[3].phase,
        rows[3].attempt,
        rows[3].step.as_str(),
        rows[3].instance_no
    );
    assert_eq!(node_identity, edge_rows[1].to_node_key);
}

/// run 节点读面 cleanup 词零过滤（worktree-cleanup-and-active-cap / AC-9）：写入
/// 含 cleanup 词节点的 run → 读面原样出线（`cleanup` snake 词、phase=archive、
/// detail / instance_no 透传——doc 注释二十一值与行为一致）；既有 run 读面断言随
/// 二十一值全量持衡（词面扩位不改变行集完整性——归档 9 步词整包落读回环）。
#[test]
fn run节点读面_cleanup词零过滤原样出线() {
    let env = Env::new("run-cleanup-read");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    store
        .start_change_run(&run_start_cmd("run-clean", "flow-run", 2000))
        .expect("发起应成功");

    // 归档 9 步词整包（cleanup 在案）——emit 序即 node_seq 序
    let archive_steps = [
        RunStepKind::PhaseStart,
        RunStepKind::Preflight,
        RunStepKind::Commit,
        RunStepKind::Rebase,
        RunStepKind::ResolveConflicts,
        RunStepKind::Merge,
        RunStepKind::SpecSync,
        RunStepKind::Cleanup,
        RunStepKind::Seal,
        RunStepKind::Finalize,
        RunStepKind::PhaseLog,
    ];
    let nodes: Vec<RunNodeEntry> = archive_steps
        .iter()
        .map(|step| {
            let mut entry = run_node_entry("archive", 1, *step, RunStepStatus::Passed, 0);
            if *step == RunStepKind::Cleanup {
                entry.detail = Some("已移除 worktree（/tmp/wt）".to_owned());
            }
            entry
        })
        .collect();
    store
        .finish_change_run(&run_finish_cmd(
            "run-clean",
            "flow-run",
            RunStatus::Completed,
            Some("All phases have passed."),
            9000,
            nodes,
            Vec::new(),
        ))
        .expect("收口应成功");

    // 读面原样出线：行集完整（11 行 = 归档 11 步）、cleanup 词零过滤、载荷透传
    let rows: Vec<RunNodeStateRecord> = store.list_run_nodes("run-clean").expect("节点读应成功");
    assert_eq!(rows.len(), 11, "归档十一步行集完整（零静默丢弃）");
    assert_eq!(
        rows.iter().map(|row| row.step).collect::<Vec<_>>(),
        archive_steps.to_vec(),
        "读序 = emit 序（cleanup 介于 spec_sync 与 seal）"
    );
    let cleanup = rows
        .iter()
        .find(|row| row.step == RunStepKind::Cleanup)
        .expect("cleanup 节点读回在案");
    assert_eq!(cleanup.step.as_str(), "cleanup", "snake 词面原样");
    assert_eq!(cleanup.phase, "archive", "归档相位随行");
    assert_eq!(
        cleanup.detail.as_deref(),
        Some("已移除 worktree（/tmp/wt）"),
        "detail 载荷透传（读面零改写）"
    );
    assert_eq!(cleanup.instance_no, 0, "身份键实例号透传");
}

/// run 节点读面 clean 词零过滤（check-before-flow-start / AC-1 / AC-8）：写入
/// 含 clean 词节点的 initialize run → 读面原样出线（`clean` snake 词、五节点
/// 行集完整、detail / instance_no 透传——二十一值词汇扩位零过滤的行为回归锚）；
/// 二十一值穷举写入 / 读回往返在案。
#[test]
fn run节点读面_clean词零过滤原样出线() {
    let env = Env::new("run-clean-read");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    store
        .start_change_run(&run_start_cmd("run-init", "flow-run", 2000))
        .expect("发起应成功");

    // initialize 五步序整包——emit 序即 node_seq 序
    let initialize_steps = [
        RunStepKind::PhaseStart,
        RunStepKind::Clean,
        RunStepKind::StaticCheck,
        RunStepKind::TestExecution,
        RunStepKind::PhaseLog,
    ];
    let nodes: Vec<RunNodeEntry> = initialize_steps
        .iter()
        .map(|step| {
            let mut entry = run_node_entry("initialize", 1, *step, RunStepStatus::Passed, 0);
            if *step == RunStepKind::Clean {
                entry.detail = Some("已恢复基线（reset --hard + clean -fd）".to_owned());
            }
            entry
        })
        .collect();
    store
        .finish_change_run(&run_finish_cmd(
            "run-init",
            "flow-run",
            RunStatus::Completed,
            Some("All phases have passed."),
            9000,
            nodes,
            Vec::new(),
        ))
        .expect("收口应成功");

    // 读面原样出线：行集完整（5 行）、clean 词零过滤、载荷透传
    let rows: Vec<RunNodeStateRecord> = store.list_run_nodes("run-init").expect("节点读应成功");
    assert_eq!(rows.len(), 5, "initialize 五节点行集完整（零静默丢弃）");
    assert_eq!(
        rows.iter().map(|row| row.step).collect::<Vec<_>>(),
        initialize_steps.to_vec(),
        "读序 = emit 序（clean 介于 phase_start 与 static_check）"
    );
    let clean = rows
        .iter()
        .find(|row| row.step == RunStepKind::Clean)
        .expect("clean 节点读回在案");
    assert_eq!(clean.step.as_str(), "clean", "snake 词面原样");
    assert_eq!(clean.phase, "initialize", "initialize 相位随行");
    assert_eq!(
        clean.detail.as_deref(),
        Some("已恢复基线（reset --hard + clean -fd）"),
        "detail 载荷透传（读面零改写）"
    );
    assert_eq!(clean.instance_no, 0, "身份键实例号透传");

    // 二十一值穷举写入 / 读回往返（既有断言 20 → 21 扩位——旧库可读零迁移）
    let all = [
        RunStepKind::Executor,
        RunStepKind::Evaluator,
        RunStepKind::Decision,
        RunStepKind::StaticCheck,
        RunStepKind::TestExecution,
        RunStepKind::MutationTest,
        RunStepKind::Clean,
        RunStepKind::PhaseStart,
        RunStepKind::PhaseLog,
        RunStepKind::VerdictGate,
        RunStepKind::RetryGate,
        RunStepKind::WhitelistGate,
        RunStepKind::Preflight,
        RunStepKind::Commit,
        RunStepKind::Rebase,
        RunStepKind::ResolveConflicts,
        RunStepKind::Merge,
        RunStepKind::SpecSync,
        RunStepKind::Cleanup,
        RunStepKind::Seal,
        RunStepKind::Finalize,
    ];
    assert_eq!(all.len(), 21, "二十一值封闭集全枚举（20 → 21 扩位）");
    let nodes: Vec<RunNodeEntry> = all
        .iter()
        .enumerate()
        .map(|(index, step)| {
            run_node_entry("initialize", 1, *step, RunStepStatus::Passed, index as u32)
        })
        .collect();
    store
        .start_change_run(&run_start_cmd("run-21", "flow-run", 10_000))
        .expect("发起应成功");
    store
        .finish_change_run(&run_finish_cmd(
            "run-21",
            "flow-run",
            RunStatus::Completed,
            Some("All phases have passed."),
            11_000,
            nodes,
            Vec::new(),
        ))
        .expect("收口应成功");
    let rows: Vec<RunNodeStateRecord> = store.list_run_nodes("run-21").expect("节点读应成功");
    assert_eq!(rows.len(), 21, "二十一节点行集完整（零过滤零迁移）");
    assert_eq!(
        rows.iter().map(|row| row.step).collect::<Vec<_>>(),
        all.to_vec(),
        "二十一值写入 / 读回往返零漂移"
    );
}

/// finish 同事务 active_phase 清位（D1 悬挂杀除库面，AC-5）：预置
/// active_phase=Some 的 change 收口后读回 None。
#[test]
fn finish_change_run同事务active_phase清位() {
    let env = Env::new("run-finish-phase");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    start_phase_ok(&store, "flow-run", "implement", 1500); // active_phase=Some
    store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
        .expect("发起应成功");

    store
        .finish_change_run(&run_finish_cmd(
            "run-100",
            "flow-run",
            RunStatus::Stopped,
            Some("用户停止"),
            3000,
            Vec::new(),
            Vec::new(),
        ))
        .expect("收口应成功");

    let record = store
        .find_change_record("flow-run")
        .expect("读档应成功")
        .expect("建档在场");
    assert!(
        record.active_phase.is_none(),
        "收口事务清位 active_phase（悬挂杀除）"
    );
}

/// 多 run 全史（AC-9/AC-11 样本语义）：同 change 两 run 先后 start/finish →
/// list_change_runs 两行全史不截；同相位 attempt 跨 run max+1 递增不撞号。
#[test]
fn 多run全史_两行不截且attempt跨run递增() {
    let env = Env::new("run-history-multi");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);

    // run-1：相位 attempt 1 种子（pass 条目——attempt max+1 推导基）+ 发起 + 收口
    seed_phase_pass(&store, "flow-run", "dev-design", 1500, 1600, &[]);
    store
        .start_change_run(&run_start_cmd("run-1", "flow-run", 2000))
        .expect("发起应成功");
    store
        .finish_change_run(&run_finish_cmd(
            "run-1",
            "flow-run",
            RunStatus::Failed,
            Some("首轮未过"),
            3000,
            vec![run_node_entry(
                "dev-design",
                1,
                RunStepKind::Executor,
                RunStepStatus::Passed,
                0,
            )],
            Vec::new(),
        ))
        .expect("收口应成功");
    // 相位 attempt 跨 run 递增：run-2 步携带 attempt 2（phase_start max+1）
    let started = start_phase_ok(&store, "flow-run", "dev-design", 3500);
    assert_eq!(started.attempt, 2, "attempt 跨 run max+1 递增不撞号");
    store
        .start_change_run(&run_start_cmd("run-2", "flow-run", 4000))
        .expect("发起应成功");
    let step2 = run_node_entry(
        "dev-design",
        started.attempt,
        RunStepKind::Evaluator,
        RunStepStatus::Passed,
        0,
    );
    store
        .finish_change_run(&run_finish_cmd(
            "run-2",
            "flow-run",
            RunStatus::Completed,
            None,
            5000,
            vec![step2],
            Vec::new(),
        ))
        .expect("收口应成功");

    let runs = store.list_change_runs("flow-run").expect("list 应成功");
    assert_eq!(runs.len(), 2, "全史不截");
    assert_eq!(
        runs.iter()
            .map(|row| row.run_id.as_str())
            .collect::<Vec<_>>(),
        vec!["run-1", "run-2"],
        "started_at 升序"
    );
    assert_eq!(runs[0].status, RunStatus::Failed);
    assert_eq!(runs[1].status, RunStatus::Completed);
    let nodes = store.list_run_nodes("run-2").expect("节点读应成功");
    assert_eq!(nodes[0].attempt, 2, "run-2 节点携带跨 run 递增 attempt");
    assert!(
        store
            .list_run_edges("run-2")
            .expect("边读应成功")
            .is_empty(),
        "零边 run 边整包空集"
    );
}

/// finish 目标 run 不在案 → NotFound；run 已终态再 finish → Conflict（非
/// running 不可再收口）。
#[test]
fn finish_change_run不在案notfound与已终态conflict() {
    let env = Env::new("run-finish-err");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);

    // 不在案 → NotFound
    let err = store
        .finish_change_run(&run_finish_cmd(
            "run-ghost",
            "flow-run",
            RunStatus::Completed,
            None,
            3000,
            Vec::new(),
            Vec::new(),
        ))
        .expect_err("不在案收口应 Err");
    assert!(
        matches!(err, StoreError::NotFound(_)),
        "NotFound 变体: {err:?}"
    );

    // 已终态再 finish → Conflict
    store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
        .expect("发起应成功");
    store
        .finish_change_run(&run_finish_cmd(
            "run-100",
            "flow-run",
            RunStatus::Completed,
            None,
            3000,
            Vec::new(),
            Vec::new(),
        ))
        .expect("首次收口应成功");
    let err = store
        .finish_change_run(&run_finish_cmd(
            "run-100",
            "flow-run",
            RunStatus::Stopped,
            None,
            4000,
            Vec::new(),
            Vec::new(),
        ))
        .expect_err("已终态再收口应 Err");
    assert!(
        matches!(err, StoreError::Conflict(_)),
        "Conflict 变体: {err:?}"
    );
    // 非终态三值（running / interrupted）→ Conflict
    for (idx, status) in [RunStatus::Running, RunStatus::Interrupted]
        .iter()
        .enumerate()
    {
        let run_id = format!("run-2{idx}");
        store
            .start_change_run(&run_start_cmd(&run_id, "flow-run", 2000))
            .expect("发起应成功");
        let err = store
            .finish_change_run(&run_finish_cmd(
                &run_id,
                "flow-run",
                *status,
                None,
                3000,
                Vec::new(),
                Vec::new(),
            ))
            .expect_err("非终态三值收口应 Err");
        assert!(
            matches!(err, StoreError::Conflict(_)),
            "{status:?} 拒绝: {err:?}"
        );
        store
            .finish_change_run(&run_finish_cmd(
                &run_id,
                "flow-run",
                RunStatus::Failed,
                None,
                3000,
                Vec::new(),
                Vec::new(),
            ))
            .expect("清场收口应成功");
    }
}

/// 节点整包撞键注入（AC-5 整包原子回滚）：finish 命令 nodes 内两条同
/// `(phase, attempt, step, instance_no)`（打包主键冲突）→ 整事务回滚——run 行仍
/// running、RunNodeRecord 零行、active_phase 原值保留。
#[test]
fn finish_change_run撞键整包事务回滚_零残留() {
    let env = Env::new("run-finish-rollback");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    start_phase_ok(&store, "flow-run", "implement", 1500); // active_phase=Some
    store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
        .expect("发起应成功");

    // 两条同 (phase, attempt, step, instance_no) 身份键（打包主键冲突）注入
    let steps = vec![
        run_node_entry(
            "implement",
            1,
            RunStepKind::Executor,
            RunStepStatus::Passed,
            0,
        ),
        run_node_entry(
            "implement",
            1,
            RunStepKind::Executor,
            RunStepStatus::Passed,
            0,
        ),
    ];
    let err = store
        .finish_change_run(&run_finish_cmd(
            "run-100",
            "flow-run",
            RunStatus::Completed,
            None,
            3000,
            steps,
            Vec::new(),
        ))
        .expect_err("撞键整包应 Err");
    match &err {
        StoreError::Conflict(message) => assert!(
            message.contains("implement:1:executor:0"),
            "身份键重复记因携键语境: {message}"
        ),
        other => panic!("同身份键两行应 Conflict（写面前置拒绝）: {other:?}"),
    }

    // 整事务回滚三面
    let runs = store.list_change_runs("flow-run").expect("list 应成功");
    assert_eq!(runs[0].status, RunStatus::Running, "run 行仍 running");
    assert_eq!(runs[0].finished_at, None);
    assert_eq!(runs[0].reason, None);
    assert!(
        store
            .list_run_nodes("run-100")
            .expect("节点读应成功")
            .is_empty(),
        "RunNodeRecord 零行（整包回滚）"
    );
    let record = store
        .find_change_record("flow-run")
        .expect("读档应成功")
        .expect("建档在场");
    assert!(
        record.active_phase.is_some(),
        "active_phase 原值保留（回滚不误清位）"
    );

    // 回滚后可正常收口（状态面未损）
    store
        .finish_change_run(&run_finish_cmd(
            "run-100",
            "flow-run",
            RunStatus::Completed,
            None,
            4000,
            vec![run_node_entry(
                "implement",
                1,
                RunStepKind::Executor,
                RunStepStatus::Passed,
                0,
            )],
            Vec::new(),
        ))
        .expect("回滚后收口应成功");
}

/// 启动标定（AC-4/AC-5）：残留 running 行 + 该 change active_phase=Some →
/// calibrate 后行翻 interrupted（finished_at=标定时刻、reason 含「重启标定」
/// 与「中断于 phase X attempt N」语境）+ active_phase 清位。
#[test]
fn calibrate_interrupted_runs残留翻interrupted_附相位语境() {
    let env = Env::new("run-calibrate");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    start_phase_ok(&store, "flow-run", "implement", 1500); // attempt 1
    store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
        .expect("发起应成功");

    let calibrated = store.calibrate_interrupted_runs(9000).expect("标定应成功");
    assert_eq!(
        calibrated,
        vec!["run-100".to_owned()],
        "返回被标定 run_id 清单"
    );

    let runs = store.list_change_runs("flow-run").expect("list 应成功");
    assert_eq!(runs[0].status, RunStatus::Interrupted, "残留翻 interrupted");
    assert_eq!(runs[0].finished_at, Some(9000), "finished_at = 标定时刻");
    let reason = runs[0].reason.as_deref().expect("标定记因在位");
    assert!(reason.contains("重启标定"), "标定记因定式: {reason}");
    assert!(
        reason.contains("中断于 phase implement attempt 1"),
        "附残留 active_phase 中断语境: {reason}"
    );
    let record = store
        .find_change_record("flow-run")
        .expect("读档应成功")
        .expect("建档在场");
    assert!(record.active_phase.is_none(), "标定清位 active_phase");
}

/// 启动标定两态记因：残留 running 但 active_phase=None → reason 不附相位语
/// 境（标定记因定式两态）。
#[test]
fn calibrate_interrupted_runs无悬挂phase_记因不带相位语境() {
    let env = Env::new("run-calibrate-bare");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
        .expect("发起应成功");

    store.calibrate_interrupted_runs(9000).expect("标定应成功");

    let runs = store.list_change_runs("flow-run").expect("list 应成功");
    let reason = runs[0].reason.as_deref().expect("标定记因在位");
    assert!(reason.contains("重启标定"));
    assert!(
        !reason.contains("中断于 phase"),
        "无悬挂 phase 记因不带相位语境: {reason}"
    );
}

/// 启动标定幂等（AC-4）：连续两次 calibrate 第二次零变化（无 running 残留
/// 可标、active_phase 已清）。
#[test]
fn calibrate_interrupted_runs幂等_第二次零变化() {
    let env = Env::new("run-calibrate-idempotent");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    start_phase_ok(&store, "flow-run", "implement", 1500);
    store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
        .expect("发起应成功");

    let first = store
        .calibrate_interrupted_runs(9000)
        .expect("首次标定应成功");
    assert_eq!(first, vec!["run-100".to_owned()]);
    let second = store
        .calibrate_interrupted_runs(9500)
        .expect("二次标定应成功");
    assert!(second.is_empty(), "二次标定零变化");

    let runs = store.list_change_runs("flow-run").expect("list 应成功");
    assert_eq!(runs[0].finished_at, Some(9000), "首次标定时刻不被改写");
    assert_eq!(runs[0].status, RunStatus::Interrupted);
}

/// 启动标定零残留（零写事务的可观测面）：零残留库 calibrate → 零副作用
///（既有记录全部字段含时间戳原值不变）。
#[test]
fn calibrate_interrupted_runs零残留零副作用() {
    let env = Env::new("run-calibrate-clean");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    start_phase_ok(&store, "flow-run", "implement", 1500);
    store
        .log_change_phase(&log_command(
            "flow-run",
            "implement",
            Verdict::Pass,
            Vec::new(),
            Some(1500),
            1600,
        ))
        .expect("落账种子应成功");
    store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
        .expect("发起应成功");
    store
        .finish_change_run(&run_finish_cmd(
            "run-100",
            "flow-run",
            RunStatus::Completed,
            None,
            3000,
            Vec::new(),
            Vec::new(),
        ))
        .expect("收口种子应成功");

    let calibrated = store.calibrate_interrupted_runs(9000).expect("标定应成功");
    assert!(calibrated.is_empty(), "零残留零标定");

    // 既有记录全字段原值不变（含时间戳）
    let runs = store.list_change_runs("flow-run").expect("list 应成功");
    assert_eq!(runs[0].started_at, 2000);
    assert_eq!(runs[0].finished_at, Some(3000), "终态行零改写");
    assert_eq!(runs[0].status, RunStatus::Completed);
    let phases = store.list_phase_records("flow-run").expect("读应成功");
    assert_eq!(phases[0].timestamp, 1600, "相位条目零改写");
}

/// open_workspace 内嵌标定挂点（AC-4 D12）：首轮打开后种残留（start running
/// + 置 active_phase）→ drop 句柄重开同一 db 文件 → 残留已标定。
#[test]
fn open_workspace内嵌标定_重开即标定残留() {
    let env = Env::new("run-calibrate-hook");
    let db_path = env.db_path("ws");
    {
        let store = open_workspace_ok(&db_path);
        create_change_ok(&store, "flow-run", 1000);
        start_phase_ok(&store, "flow-run", "implement", 1500);
        store
            .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
            .expect("发起应成功");
        // 句柄 drop（内嵌标定在 open 时点——残留跨过本打开存活）
    }
    let reopened = open_workspace_ok(&db_path);
    let runs = reopened.list_change_runs("flow-run").expect("list 应成功");
    assert_eq!(runs[0].status, RunStatus::Interrupted, "重开即标定残留");
    assert!(runs[0].finished_at.is_some(), "标定时刻在位");
    let record = reopened
        .find_change_record("flow-run")
        .expect("读档应成功")
        .expect("建档在场");
    assert!(record.active_phase.is_none(), "重开清位 active_phase");
}

/// 标记在场库重开读写正常（AC-8 幂等路径；workspace 库跨形态 additive 概念已
/// 退役——旧形态一律作废重建，无 additive 打开语义）：标记就位的库重开数据
/// 保留零作废、run 表首轮读写正常。
#[test]
fn 标记在场库重开读写正常_数据保留零作废() {
    let env = Env::new("ws-marker-reopen-rw");
    let db_path = env.db_path("ws");
    {
        // 首轮：建档 + 相位史（零 run 写入）
        let store = open_workspace_ok(&db_path);
        create_change_ok(&store, "legacy-change", 1000);
        start_phase_ok(&store, "legacy-change", "proposal", 1500);
        store
            .log_change_phase(&log_command(
                "legacy-change",
                "proposal",
                Verdict::Pass,
                Vec::new(),
                Some(1500),
                1600,
            ))
            .expect("落账种子应成功");
    }
    assert_eq!(
        read_workspace_format_marker(&db_path),
        Some(3),
        "首开即写标记（重开零作废的前提）"
    );
    {
        // 重开（标记在场幂等）：既有记录可达 + run 表首轮读写正常
        let store = open_workspace_ok(&db_path);
        let record = store
            .find_change_record("legacy-change")
            .expect("读档应成功")
            .expect("建档在场");
        assert_eq!(
            record.name, "legacy-change",
            "标记在场重开：既有记录保留可达"
        );
        assert!(store
            .list_change_runs("legacy-change")
            .expect("list 应成功")
            .is_empty());
        store
            .start_change_run(&run_start_cmd("run-100", "legacy-change", 2000))
            .expect("run 表首写应成功");
        let runs = store
            .list_change_runs("legacy-change")
            .expect("list 应成功");
        assert_eq!(runs.len(), 1, "run 表读回正常");
        assert_eq!(runs[0].status, RunStatus::Running);
    }
}

/// 全局库不受波及（D5 全局库持衡）：全局库注册某 workspace 后，该 workspace
/// 库作废重建发生 → 全局库文件与注册记录零变化（open_global 零探测零触碰）。
#[test]
fn 全局库不受波及_workspace库作废重建全局注册表零变化() {
    let env = StoresEnv::new("global-untouched");
    let root = env.root_of("untouched");
    let registered = {
        let stores = env.open();
        let record = add_ok(stores.global(), &env.ws("untouched"));
        let store = stores.for_root(&root).expect("for_root 应成功");
        store
            .create_change_record(change_archive("chg-vanish", "待作废档", 1000))
            .expect("建档应成功");
        record
    }; // 两级库句柄（含缓存实例）释放，文件锁归还

    let global_path = env.data_root.path().join(GLOBAL_DB_FILE_NAME);
    let global_bytes = fs::read(&global_path).expect("读取全局库字节失败");
    // workspace 库预置缺标记旧形态（作废重建触发条件就位）
    let ws_db = env
        .workspaces_dir()
        .join(workspace_db_file_name(&registered.root));
    remove_workspace_format_marker(&ws_db);
    inject_old_shape_change_row(&ws_db, "旧档甲");

    // 只开 workspace 库（作废重建发生点）——全局库文件全程零句柄零触点，
    // 重建发生后可与快照逐字节对拍
    {
        let store = open_workspace_ok(&ws_db);
        assert!(
            store.list_change_records().unwrap().is_empty(),
            "workspace 库作废重建发生（旧档与首轮建档整体丢弃）"
        );
    }
    assert_eq!(
        fs::read(&global_path).expect("读取全局库字节失败"),
        global_bytes,
        "全局库文件字节零变化（作废重建路径零触碰全局库）"
    );

    // 注册记录仍在：全局库重开可读且与作废重建前逐字段一致
    let stores = env.open();
    assert_eq!(
        stores.global().list_workspaces().unwrap(),
        vec![registered],
        "全局库注册表记录零变化（open_global 零触碰）"
    );
}

/// run 史读面排序（AC-6/AC-10 前置）：list_change_runs 按 started_at 升序
///（含并列 run_id 稳定并列序）；list_run_nodes 按 node_seq 升序（emit 序）。
#[test]
fn run史读面排序_started_at升序与seq空洞序() {
    let env = Env::new("run-read-order");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    create_change_ok(&store, "other-run", 1000);

    // 乱序发起：run-3（3000）→ run-1（1000）→ run-2（2000）→ 并列（2000）
    for (run_id, started_at) in [
        ("run-3", 3000),
        ("run-1", 1000),
        ("run-2", 2000),
        ("run-2b", 2000),
    ] {
        store
            .start_change_run(&run_start_cmd(run_id, "flow-run", started_at))
            .expect("发起应成功");
        store
            .finish_change_run(&run_finish_cmd(
                run_id,
                "flow-run",
                RunStatus::Completed,
                None,
                started_at + 100,
                Vec::new(),
                Vec::new(),
            ))
            .expect("收口应成功");
    }
    store
        .start_change_run(&run_start_cmd("run-x", "other-run", 1000))
        .expect("他 change 发起应成功");

    let runs = store.list_change_runs("flow-run").expect("list 应成功");
    let ordered: Vec<(i64, &str)> = runs
        .iter()
        .map(|row| (row.started_at, row.run_id.as_str()))
        .collect();
    assert_eq!(
        ordered,
        vec![
            (1000, "run-1"),
            (2000, "run-2"),
            (2000, "run-2b"),
            (3000, "run-3")
        ],
        "started_at 升序 + 并列 run_id 稳定并列序；他 change 不串台"
    );

    // 节点读面：库读序 = node_seq 升序（emit 序，实例号逐位可取）
    store
        .start_change_run(&run_start_cmd("run-steps", "flow-run", 5000))
        .expect("发起应成功");
    let steps = vec![
        run_node_entry(
            "implement",
            1,
            RunStepKind::Executor,
            RunStepStatus::Passed,
            0,
        ),
        run_node_entry(
            "implement",
            1,
            RunStepKind::Evaluator,
            RunStepStatus::Passed,
            0,
        ),
        run_node_entry(
            "implement",
            1,
            RunStepKind::Decision,
            RunStepStatus::Passed,
            0,
        ),
    ];
    store
        .finish_change_run(&run_finish_cmd(
            "run-steps",
            "flow-run",
            RunStatus::Completed,
            None,
            6000,
            steps,
            Vec::new(),
        ))
        .expect("收口应成功");
    let rows = store.list_run_nodes("run-steps").expect("节点读应成功");
    assert_eq!(
        rows.iter().map(|row| row.step).collect::<Vec<_>>(),
        vec![
            RunStepKind::Executor,
            RunStepKind::Evaluator,
            RunStepKind::Decision
        ],
        "节点按库读序（emit 序）枚举无缺行"
    );
    assert!(
        store
            .list_run_edges("run-steps")
            .expect("边读应成功")
            .is_empty(),
        "零边 run 空数组"
    );
}

/// run 史读面 miss 非错误（边界）：无 run 的 change → 空数组；未知 / 空串
/// run_id → list_run_nodes / list_run_edges 空数组（读面幂等无副作用）。
#[test]
fn run史读面miss非错误_空数组() {
    let env = Env::new("run-read-miss");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);

    assert!(
        store
            .list_change_runs("flow-run")
            .expect("list 应成功")
            .is_empty(),
        "无 run 的 change → 空数组"
    );
    assert!(
        store
            .list_change_runs("未建档change")
            .expect("list 应成功")
            .is_empty(),
        "未建档 change → 空数组（miss 非错误）"
    );
    for run_id in ["run-ghost", ""] {
        assert!(
            store
                .list_run_nodes(run_id)
                .expect("节点读应成功")
                .is_empty(),
            "未知 / 空串 run_id → 节点空数组（{run_id:?}）"
        );
        assert!(
            store.list_run_edges(run_id).expect("边读应成功").is_empty(),
            "未知 / 空串 run_id → 边空数组（{run_id:?}）"
        );
    }
    // 读面幂等无副作用（重复读同结果）
    assert!(store
        .list_run_nodes("run-ghost")
        .expect("节点读应成功")
        .is_empty());
}

// ---------------------------------------------------------------------------
// run 域读面细面（list_run_nodes 身份键序 / list_run_edges 与 from_node_key
// 后继查询）——run-workflow-by-step 决策③
// ---------------------------------------------------------------------------

/// 读面细面：节点按身份键序稳定（同 `(phase, attempt, step)` 下 `instance_no`
/// 递增）；边按 run 全量读与 `from_node_key` 后继查询同口径（二级索引语义，
/// 同 seq 升序）。
#[test]
fn run域读面_节点身份键序与边后继查询同口径() {
    let env = Env::new("run-read-index");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    store
        .start_change_run(&run_start_cmd("run-idx", "flow-run", 2000))
        .expect("发起应成功");

    // 乱序注入（emit 序由整包下标定）：executor 两实例 + 门禁 + 相位机步
    store
        .finish_change_run(&run_finish_cmd(
            "run-idx",
            "flow-run",
            RunStatus::Completed,
            None,
            3000,
            vec![
                run_node_entry(
                    "implement",
                    1,
                    RunStepKind::Executor,
                    RunStepStatus::Failed,
                    0,
                ),
                run_node_entry(
                    "implement",
                    1,
                    RunStepKind::Executor,
                    RunStepStatus::Passed,
                    1,
                ),
                run_node_entry(
                    "implement",
                    1,
                    RunStepKind::StaticCheck,
                    RunStepStatus::Passed,
                    0,
                ),
                run_node_entry(
                    "implement",
                    1,
                    RunStepKind::PhaseLog,
                    RunStepStatus::Passed,
                    0,
                ),
            ],
            vec![
                run_edge_entry(
                    "implement:1:static_check:0",
                    "implement:1:executor:1",
                    RunEdgeKind::Feedback,
                ),
                run_edge_entry(
                    "implement:1:executor:1",
                    "implement:1:phase_log:0",
                    RunEdgeKind::Forward,
                ),
                run_edge_entry(
                    "implement:1:executor:0",
                    "implement:1:static_check:0",
                    RunEdgeKind::Forward,
                ),
            ],
        ))
        .expect("收口应成功");

    let nodes = store.list_run_nodes("run-idx").expect("节点读应成功");
    assert_eq!(
        nodes
            .iter()
            .map(|row| (row.step, row.instance_no))
            .collect::<Vec<_>>(),
        vec![
            (RunStepKind::Executor, 0),
            (RunStepKind::Executor, 1),
            (RunStepKind::StaticCheck, 0),
            (RunStepKind::PhaseLog, 0),
        ],
        "节点按 node_seq 升序（同 step 下 instance_no 递增）"
    );

    let edges = store.list_run_edges("run-idx").expect("边读应成功");
    assert_eq!(edges.len(), 3);
    let successors = store
        .list_run_edges_from("implement:1:static_check:0")
        .expect("后继查询应成功");
    assert_eq!(successors.len(), 1, "按源节点圈定后继恰一条");
    assert_eq!(successors[0].to_node_key, "implement:1:executor:1");
    assert_eq!(successors[0].edge_kind, RunEdgeKind::Feedback);
    // 与 run 全量读同口径（子集逐字段一致）
    assert_eq!(
        successors[0],
        *edges
            .iter()
            .find(|edge| edge.from_node_key == "implement:1:static_check:0")
            .expect("全量读含同一条边")
    );

    // 同源多出边（分支面）：executor:0 → static_check:0 / phase_log 双后继
    let fan_out = store
        .list_run_edges_from("implement:1:executor:0")
        .expect("后继查询应成功");
    assert_eq!(fan_out.len(), 1);
    // 未知源节点 → 空数组（miss 非错误）
    assert!(store
        .list_run_edges_from("ghost:1:executor:0")
        .expect("后继查询应成功")
        .is_empty());
}

// ---------------------------------------------------------------------------
// desktop-step-running-snapshot（AC-5 / AC-6 / AC-10）：list_run_nodes 四列
// 透传（多行含 None 行 / 多 run 圈定 / 混合旧行 / 读幂等 / 二次收口守卫）+
// 会话统计与 `agent::sum_usage_tokens` 同源锚（AC-10 两消费方一实现）
// ---------------------------------------------------------------------------

/// 正向：finish_change_run 落含四字段多节点整包 → 读回 `RunNodeStateRecord`
/// 四字段逐字段等值（含 token 两值 / ended None 行原样——None 态直透半边）。
#[test]
fn list_run_nodes四字段逐字段透传_含none行原样() {
    let env = Env::new("run-nodes-four-fields");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    store
        .start_change_run(&run_start_cmd("run-4f", "flow-run", 2000))
        .expect("发起应成功");

    let mut worker = run_node_entry(
        "implement",
        1,
        RunStepKind::Executor,
        RunStepStatus::Passed,
        0,
    );
    worker.session_id = Some("ses-exec-1".to_owned());
    worker.started_at = 1_727_000_000_000;
    worker.ended_at = Some(1_727_000_200_000);
    worker.token_input = Some(12_000);
    worker.token_output = Some(3_400);
    let mut tool = run_node_entry(
        "implement",
        1,
        RunStepKind::StaticCheck,
        RunStepStatus::Passed,
        0,
    );
    tool.started_at = 1_727_000_200_000;
    tool.ended_at = None;
    tool.token_input = None;
    tool.token_output = None;
    store
        .finish_change_run(&run_finish_cmd(
            "run-4f",
            "flow-run",
            RunStatus::Completed,
            None,
            1_727_000_300_000,
            vec![worker, tool],
            Vec::new(),
        ))
        .expect("收口应成功");

    let rows = store.list_run_nodes("run-4f").expect("节点读应成功");
    assert_eq!(rows.len(), 2, "多节点整包逐行读回");
    // 行一：四字段全值逐字段等值
    assert_eq!(rows[0].started_at, 1_727_000_000_000);
    assert_eq!(rows[0].ended_at, Some(1_727_000_200_000));
    assert_eq!(rows[0].token_input, Some(12_000));
    assert_eq!(rows[0].token_output, Some(3_400));
    assert_eq!(rows[0].session_id.as_deref(), Some("ses-exec-1"));
    // 行二：token 两值 / ended None → None 原样（零补值零默认）
    assert_eq!(rows[1].started_at, 1_727_000_200_000);
    assert_eq!(rows[1].ended_at, None);
    assert_eq!(rows[1].token_input, None);
    assert_eq!(rows[1].token_output, None);
}

/// 正向：多 run 并存各携节点 → 按 run_id 圈定 + node_seq 升序（emit 序口径
/// 不因新列漂移）。
#[test]
fn list_run_nodes多run并存按run圈定node_seq升序() {
    let env = Env::new("run-nodes-multi-run");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    for run_id in ["run-a", "run-b"] {
        store
            .start_change_run(&run_start_cmd(run_id, "flow-run", 2000))
            .expect("发起应成功");
        let executor = run_node_entry(
            "implement",
            1,
            RunStepKind::Executor,
            RunStepStatus::Passed,
            0,
        );
        let mut evaluator = run_node_entry(
            "implement",
            1,
            RunStepKind::Evaluator,
            RunStepStatus::Passed,
            0,
        );
        evaluator.token_input = Some(7);
        store
            .finish_change_run(&run_finish_cmd(
                run_id,
                "flow-run",
                RunStatus::Completed,
                None,
                3_000,
                vec![executor, evaluator],
                Vec::new(),
            ))
            .expect("收口应成功");
    }

    let rows_a = store.list_run_nodes("run-a").expect("run-a 读应成功");
    let rows_b = store.list_run_nodes("run-b").expect("run-b 读应成功");
    assert_eq!(rows_a.len(), 2);
    assert_eq!(rows_b.len(), 2);
    // 圈定：互不串台
    assert!(rows_a.iter().all(|row| row.run_id == "run-a"));
    assert!(rows_b.iter().all(|row| row.run_id == "run-b"));
    // node_seq 升序 = emit 序（executor 先、evaluator 后）
    for rows in [&rows_a, &rows_b] {
        assert_eq!(
            rows.iter().map(|row| row.step).collect::<Vec<_>>(),
            vec![RunStepKind::Executor, RunStepKind::Evaluator],
            "node_seq 升序（emit 序口径持衡）"
        );
    }
    assert_eq!(rows_a[1].token_input, Some(7), "各 run 字段独立不串台");
    assert_eq!(rows_b[1].token_input, Some(7));
}

/// 异常：旧行（缺省 0 / None 形态裸表直写注入——升级前存量行同形）与新行
/// 混存同 run → 混合解码各自形态（旧行缺省 0 / None、新行原值）零报错。
#[test]
fn list_run_nodes旧行新行混存同run混合解码各自形态零报错() {
    let env = Env::new("run-nodes-mixed-legacy");
    let db_path = env.db_path("ws");
    let store = open_workspace_ok(&db_path);
    create_change_ok(&store, "flow-run", 1000);
    store
        .start_change_run(&run_start_cmd("run-mixed", "flow-run", 2000))
        .expect("发起应成功");
    let fresh = run_node_entry(
        "implement",
        1,
        RunStepKind::Executor,
        RunStepStatus::Passed,
        0,
    );
    store
        .finish_change_run(&run_finish_cmd(
            "run-mixed",
            "flow-run",
            RunStatus::Completed,
            None,
            1_727_000_300_000,
            vec![fresh],
            Vec::new(),
        ))
        .expect("收口应成功");
    drop(store); // 归还文件锁（裸 redb 直写前置）

    // 旧行直写：legacy 形态 = 步级时间 / token 全缺省（升级前存量行值面）——
    // native_model 编码后裸入 16_1_node_key 物表（node_key u128 be 字节键）
    let legacy_key = crate::model::pack_run_seq_key("run-mixed", 9);
    let legacy = crate::model::RunNodeRecord {
        node_key: legacy_key,
        run_id: "run-mixed".to_owned(),
        change_id: "flow-run".to_owned(),
        phase: "implement".to_owned(),
        attempt: 1,
        step: RunStepKind::StaticCheck,
        instance_no: 0,
        status: RunStepStatus::Passed,
        session_id: None,
        detail: None,
        output_ref: None,
        started_at: 0,
        ended_at: None,
        token_input: None,
        token_output: None,
        timestamp: 1_727_000_300_000,
    };
    let payload = native_model::encode(&legacy).expect("编码旧行失败");
    {
        let db = redb::Database::open(&db_path).expect("裸开 db 注入旧行应成功");
        let rw = db.begin_write().expect("开启注入写事务失败");
        {
            let table_name = native_db_table_name(
                <crate::model::RunNodeRecord as native_model::Model>::native_model_id(),
                <crate::model::RunNodeRecord as native_model::Model>::native_model_version(),
                "node_key",
            );
            let table: redb::TableDefinition<RawNativeDbKey, &[u8]> =
                redb::TableDefinition::new(&table_name);
            let mut rows = rw.open_table(table).expect("打开 run 节点物表应成功");
            rows.insert(
                RawNativeDbKey(legacy_key.to_be_bytes().to_vec()),
                payload.as_slice(),
            )
            .expect("注入旧行应成功");
        }
        rw.commit().expect("提交注入事务失败");
    }

    let store = open_workspace_ok(&db_path);
    let rows = store.list_run_nodes("run-mixed").expect("混合读应成功");
    assert_eq!(rows.len(), 2, "新行 + 注入旧行混合解码零报错");
    // 旧行（node_seq 9 → 尾行）：缺省 0 / None 原样出线
    let legacy_row = rows
        .iter()
        .find(|row| row.step == RunStepKind::StaticCheck)
        .expect("旧行在案");
    assert_eq!(legacy_row.started_at, 0, "旧行缺省 0（步级时间缺席语义）");
    assert_eq!(legacy_row.ended_at, None);
    assert_eq!(legacy_row.token_input, None);
    assert_eq!(legacy_row.token_output, None);
    // 新行：原值出线
    let fresh_row = rows
        .iter()
        .find(|row| row.step == RunStepKind::Executor)
        .expect("新行在案");
    assert_eq!(fresh_row.started_at, 1_727_000_000_000);
    assert_eq!(fresh_row.ended_at, Some(1_727_000_060_000));
}

/// 边界（读幂等）：落库后连续两次 `list_run_nodes` → 两次返回逐字段全等
///（读面纯投影、重复调用零漂移零累积）。
#[test]
fn list_run_nodes读幂等_两次读全等() {
    let env = Env::new("run-nodes-read-idempotent");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    store
        .start_change_run(&run_start_cmd("run-idem", "flow-run", 2000))
        .expect("发起应成功");
    let mut worker = run_node_entry(
        "implement",
        1,
        RunStepKind::Executor,
        RunStepStatus::Passed,
        0,
    );
    worker.token_input = Some(1);
    store
        .finish_change_run(&run_finish_cmd(
            "run-idem",
            "flow-run",
            RunStatus::Completed,
            None,
            3_000,
            vec![worker],
            Vec::new(),
        ))
        .expect("收口应成功");

    let first = store.list_run_nodes("run-idem").expect("首次读应成功");
    let second = store.list_run_nodes("run-idem").expect("二次读应成功");
    assert_eq!(first, second, "两次读逐字段全等（零漂移零累积）");
}

/// 异常（写幂等守卫，AC-5 单事务半边）：同一 RunFinishCommand 收口成功后二次
/// `finish_change_run` → `StoreError::Conflict`（run 已终态拒重复收口）、
/// `list_run_nodes` 行集不变（node_key 主键防重——无副作用累积）。
#[test]
fn finish_change_run二次收口conflict且行集不变() {
    let env = Env::new("run-finish-twice");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    store
        .start_change_run(&run_start_cmd("run-twice", "flow-run", 2000))
        .expect("发起应成功");
    let command = run_finish_cmd(
        "run-twice",
        "flow-run",
        RunStatus::Completed,
        None,
        1_727_000_300_000,
        vec![run_node_entry(
            "implement",
            1,
            RunStepKind::Executor,
            RunStepStatus::Passed,
            0,
        )],
        Vec::new(),
    );
    store.finish_change_run(&command).expect("首次收口应成功");
    let rows_after_first = store.list_run_nodes("run-twice").expect("读应成功");

    let err = store
        .finish_change_run(&command)
        .expect_err("二次收口应 Err");
    assert!(
        matches!(err, StoreError::Conflict(_)),
        "run 已终态拒重复收口 → Conflict，实际: {err:?}"
    );
    assert_eq!(
        store.list_run_nodes("run-twice").expect("复读应成功"),
        rows_after_first,
        "二次收口被拒后行集不变（node_key 主键防重、零副作用累积）"
    );
}

/// 组合（AC-10 同源锚）：经 store 既有会话 / 轮 / 事件操作面植入含
/// TurnDone.usage 转录的会话 → 会话清单与单查统计（SessionStats.input /
/// output_tokens）输出与 `agent::sum_usage_tokens` 同源逐字段一致——store 改
/// 引 `agent::sum_usage_tokens` 后聚合行为零变化（两消费方一实现）。
#[test]
fn 会话统计输出与sum_usage_tokens同源_两消费方一实现() {
    let env = Env::new("session-stats-same-source");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-same-source");
    let events = [
        stamped(0, run_started_kind()),
        stamped(1, message_kind(AgentMessageRole::User)),
        // usage 定值：in 100 + 30 = 130、out 20 + 0 = 20（0 为在场值，非缺席）
        stamped(
            2,
            AgentEventKind::TurnDone {
                subtype: "success".to_owned(),
                is_error: false,
                num_turns: Some(1),
                duration_ms: Some(1_000),
                cost_usd: None,
                usage: serde_json::json!({
                    "input_tokens": 100,
                    "output_tokens": 20,
                    "cached_input_tokens": 80,
                    "cache_creation_input_tokens": 10
                }),
                session_id: None,
            },
        ),
        stamped(
            3,
            AgentEventKind::TurnDone {
                subtype: "success".to_owned(),
                is_error: false,
                num_turns: Some(1),
                duration_ms: Some(2_000),
                cost_usd: None,
                usage: serde_json::json!({
                    "input_tokens": 30,
                    "output_tokens": 0,
                    "cached_input_tokens": 0,
                    "cache_creation_input_tokens": 2
                }),
                session_id: None,
            },
        ),
    ];
    store
        .append_session_events("ses-same-source", &events)
        .expect("append 应成功");
    let turn = store
        .begin_agent_turn("ses-same-source", 1727000000000)
        .expect("begin 应成功");
    store
        .finish_agent_turn(
            turn.id,
            &finish_shell(
                turn.id,
                AgentRunStatus::Completed,
                Some(1727000004000),
                Some(2),
                Some(3000),
                None,
            ),
        )
        .expect("finish 应成功");

    // 转录读回（库读面 = 统计现算输入面）
    let transcript = store
        .list_session_events("ses-same-source")
        .expect("读转录应成功");
    let listed = store
        .list_sessions(None, None)
        .expect("清单应成功")
        .into_iter()
        .find(|summary| summary.row.id == "ses-same-source")
        .expect("清单面在场");
    let found = store
        .find_session_summary("ses-same-source")
        .expect("单查应成功")
        .expect("在场");

    for stats in [listed.stats, found.stats] {
        assert_eq!(
            stats.input_tokens,
            agent::sum_usage_tokens(&transcript, "input_tokens"),
            "会话统计 input_tokens 与 sum_usage_tokens 同源"
        );
        assert_eq!(
            stats.output_tokens,
            agent::sum_usage_tokens(&transcript, "output_tokens"),
            "会话统计 output_tokens 与 sum_usage_tokens 同源"
        );
        assert_eq!(
            stats.cached_input_tokens,
            agent::sum_usage_tokens(&transcript, "cached_input_tokens"),
            "会话统计 cached_input_tokens 与 sum_usage_tokens 同源"
        );
        assert_eq!(
            stats.cache_creation_input_tokens,
            agent::sum_usage_tokens(&transcript, "cache_creation_input_tokens"),
            "会话统计 cache_creation_input_tokens 与 sum_usage_tokens 同源"
        );
        // 定值锚：in 130 / out 20 / 缓存读 80 / 缓存写 12（0 计入——as_u64 在场值）
        assert_eq!(stats.input_tokens, Some(130));
        assert_eq!(stats.output_tokens, Some(20));
        assert_eq!(stats.cached_input_tokens, Some(80));
        assert_eq!(stats.cache_creation_input_tokens, Some(12));
    }
}

// ---------------------------------------------------------------------------
// 公开面两常量（desktop-build-mode-split，AC-5 / AC-11 / AC-14）：`GLOBAL_DB_FILE_NAME`
// / `WORKSPACES_DIR_NAME` 由 `pub(crate)` 收敛为 `pub`——壳层自检摘要与 IPC 经
// crate 根重导出消费，零行为改动 ⇒ 用例只钉「值逐字 + 形态守卫 + 既有打开 /
// 寻址回归」，不重复 store 既有语义断言。
// ---------------------------------------------------------------------------

/// 两常量值逐字；crate 根重导出与模块内定义同名同值（无第二份定义）。
#[test]
fn 公开面两常量值逐字且crate根重导出同值() {
    assert_eq!(GLOBAL_DB_FILE_NAME, "desktop-global.redb", "库文件名逐字");
    assert_eq!(WORKSPACES_DIR_NAME, "workspaces", "workspace 子树名逐字");
    assert_eq!(
        crate::GLOBAL_DB_FILE_NAME,
        GLOBAL_DB_FILE_NAME,
        "crate 根重导出与模块内定义同值"
    );
    assert_eq!(
        crate::WORKSPACES_DIR_NAME,
        WORKSPACES_DIR_NAME,
        "crate 根重导出与模块内定义同值"
    );
}

/// 与真实打开落位一致：全局库落 `<数据根>/desktop-global.redb`，workspace 库落
/// `<数据根>/workspaces/<身份段>.redb`（测试侧以常量复算落位，不破坏封装）。
#[test]
fn 公开面两常量与真实打开落位一致() {
    let env = StoresEnv::new("public-consts-layout");
    let stores = env.open();

    let global_path = env.data_root.path().join(GLOBAL_DB_FILE_NAME);
    assert!(global_path.is_file(), "全局库文件落数据根（常量复算）");

    let _ws = stores
        .for_root(&env.root_of("public-consts"))
        .expect("for_root 应成功");
    let workspaces_dir = env.data_root.path().join(WORKSPACES_DIR_NAME);
    assert!(
        workspaces_dir.is_dir(),
        "workspace 子树落数据根（常量复算）"
    );
    let names: Vec<String> = fs::read_dir(&workspaces_dir)
        .expect("读取 workspaces 子树失败")
        .map(|entry| {
            entry
                .expect("遍历目录项失败")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names.len(), 1, "单 workspace 恰一个库文件");
    assert!(
        names[0].ends_with(".redb"),
        "workspace 库文件名以 .redb 收尾：{}",
        names[0]
    );
}

/// 形态守卫：非空 / 无前后空白 / 无路径分隔符 / 无 `..` 段 / 无盘符冒号 / 无中文
/// 与 emoji——防后续误改造成路径逃逸或跨平台文件名非法。
#[test]
fn 公开面两常量形态守卫均无分隔符无中文() {
    for value in [GLOBAL_DB_FILE_NAME, WORKSPACES_DIR_NAME] {
        assert!(!value.is_empty(), "常量不得为空串");
        assert_eq!(value.trim(), value, "常量无前后空白：{value}");
        assert!(
            !value.contains('/') && !value.contains('\\'),
            "常量不含路径分隔符：{value}"
        );
        assert!(
            !value.split(['/', '\\']).any(|segment| segment == ".."),
            "常量不含 `..` 段：{value}"
        );
        assert!(!value.contains(':'), "常量不含盘符冒号：{value}");
        assert!(
            value.is_ascii(),
            "常量不含中文 / emoji（跨平台文件名合法）：{value}"
        );
    }
}

/// 寻址语义零回归：`workspace_db_path` 的文件名派生未受可见性变更影响；同一
/// canonical root 在两数据根下产出**同名文件、不同父目录**（AC-5 隔离语义的
/// store 侧锚——redb 锁与 `workspaces/` 天然分家）。
#[test]
fn 寻址语义零回归_同名文件不同父目录() {
    let env = StoresEnv::new("public-consts-addressing");
    let base = tempfile::Builder::new()
        .prefix("store-test-public-consts-bases-")
        .tempdir()
        .expect("创建数据根基座临时目录失败");
    let prod_data_root = base.path().join("prod-root");
    let dev_data_root = base.path().join("dev-root");

    let canonical_root = env.root_of("identity");
    let prod_path =
        crate::store::workspace_db_path(&prod_data_root.join(WORKSPACES_DIR_NAME), &canonical_root);
    let dev_path =
        crate::store::workspace_db_path(&dev_data_root.join(WORKSPACES_DIR_NAME), &canonical_root);

    assert_eq!(
        prod_path.file_name(),
        dev_path.file_name(),
        "同一 canonical root 恒派生同名库文件"
    );
    assert!(
        prod_path
            .file_name()
            .map(|name| name.to_string_lossy().ends_with(".redb"))
            .unwrap_or(false),
        "文件名以 .redb 收尾：{}",
        prod_path.display()
    );
    assert_ne!(
        prod_path.parent(),
        dev_path.parent(),
        "父目录随数据根分裂（隔离语义的 store 侧锚）"
    );
    assert_eq!(
        prod_path,
        prod_data_root
            .join(WORKSPACES_DIR_NAME)
            .join(prod_path.file_name().expect("库文件名应存在")),
        "路径 = workspaces 子树 + 文件名单点"
    );
}

// ---------------------------------------------------------------------------
// 级联删除（desktop-change-delete）：单写事务清空 change 的六类流程状态行；
// 会话 / 转录行保留为审计留痕；他 change 的行绝不误删
// ---------------------------------------------------------------------------

use workflow::state::{
    RunEdgeEntry as CascadeRunEdgeEntry, RunFinishCommand as CascadeRunFinishCommand,
    RunNodeEntry as CascadeRunNodeEntry, RunStartCommand as CascadeRunStartCommand,
    RunStatus as CascadeRunStatus, RunStepKind as CascadeRunStepKind,
    RunStepStatus as CascadeRunStepStatus,
};

/// 收口一条 run（running 行 + 节点 + 边整包），返回 run_id。
fn seed_finished_run(store: &Store, change: &str, run_id: &str) {
    store
        .start_change_run(&CascadeRunStartCommand {
            run_id: run_id.to_owned(),
            change_id: change.to_owned(),
            started_at: 2_000,
        })
        .expect("run 发起应成功");
    let node = CascadeRunNodeEntry {
        phase: "proposal".to_owned(),
        attempt: 1,
        step: CascadeRunStepKind::PhaseLog,
        instance_no: 0,
        status: CascadeRunStepStatus::Passed,
        session_id: None,
        detail: None,
        output_ref: None,
        started_at: 2_000,
        ended_at: Some(3_000),
        token_input: None,
        token_output: None,
    };
    store
        .finish_change_run(&CascadeRunFinishCommand {
            run_id: run_id.to_owned(),
            change_id: change.to_owned(),
            status: CascadeRunStatus::Completed,
            reason: None,
            finished_at: 3_000,
            nodes: vec![node.clone()],
            edges: vec![CascadeRunEdgeEntry {
                from_node_key: "proposal:1:phase_log:0".to_owned(),
                to_node_key: "proposal:1:phase_log:0".to_owned(),
                edge_kind: RunEdgeKind::Forward,
            }],
        })
        .expect("run 收口应成功");
}

/// 断言某 change 的流程状态行全数消失（六类逐一清零）。
fn assert_change_rows_gone(store: &Store, change: &str) {
    assert_eq!(
        store.find_change_record(change).unwrap(),
        None,
        "建档行应清零"
    );
    assert!(
        store.list_phase_records(change).unwrap().is_empty(),
        "相位条目应清零"
    );
    assert!(
        store.list_change_steps(change, None).unwrap().is_empty(),
        "步骤审计行应清零"
    );
    assert!(
        store.list_change_runs(change).unwrap().is_empty(),
        "run 运行史应清零"
    );
}

#[test]
fn delete_change_cascade级联清空六类行_他change原样() {
    let env = Env::new("change-cascade-delete");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-a", 1_000);
    create_change_ok(&store, "flow-b", 1_000);

    // flow-a：相位条目（含 checklist 子行）+ 步骤审计 + 收口 run（节点 / 边）
    seed_phase_pass(&store, "flow-a", "proposal", 2_000, 2_500, &[]);
    store
        .append_change_step(&step_command(
            "run-a",
            "flow-a",
            StepKind::PhaseLog,
            "ok",
            "落账",
            2_600,
        ))
        .expect("步骤追加应成功");
    seed_finished_run(&store, "flow-a", "run-a");
    // flow-b：同类行各一份（不误删的对照面）
    seed_phase_pass(&store, "flow-b", "proposal", 2_000, 2_500, &[]);
    store
        .append_change_step(&step_command(
            "run-b",
            "flow-b",
            StepKind::PhaseLog,
            "ok",
            "落账",
            2_600,
        ))
        .expect("步骤追加应成功");

    assert!(
        store.delete_change_cascade("flow-a").unwrap(),
        "命中删除返回 true"
    );

    assert_change_rows_gone(&store, "flow-a");
    // 对照面：flow-b 的建档 / 相位 / 步骤原样在场
    assert!(
        store.find_change_record("flow-b").unwrap().is_some(),
        "他 change 建档保留"
    );
    assert_eq!(
        store.list_phase_records("flow-b").unwrap().len(),
        1,
        "他 change 相位条目保留"
    );
    assert_eq!(
        store.list_change_steps("flow-b", None).unwrap().len(),
        1,
        "他 change 步骤审计保留"
    );
}

#[test]
fn delete_change_cascade_miss幂等返回false() {
    let env = Env::new("change-cascade-miss");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-a", 1_000);

    assert!(
        !store.delete_change_cascade("ghost").unwrap(),
        "未建档 miss 返回 false（零副作用）"
    );
    assert!(store.delete_change_cascade("flow-a").unwrap());
    assert!(
        !store.delete_change_cascade("flow-a").unwrap(),
        "重复删除幂等（二次 miss）"
    );
}

#[test]
fn delete_change_cascade不删会话与转录行() {
    let env = Env::new("change-cascade-sessions");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-a", 1_000);

    let session = session_record("ses-cascade-1", "change", Some("flow-a"));
    store.create_session(&session).expect("会话建档应成功");

    assert!(store.delete_change_cascade("flow-a").unwrap());

    // 会话留痕：按变更域查询仍可达
    let rows = store
        .list_sessions_page(Some("change"), Some("flow-a"), 0, 10)
        .expect("会话查询应成功");
    assert_eq!(rows.total, 1, "会话行保留（审计留痕不随 change 级联删除）");
    assert_eq!(rows.sessions[0].row.id, "ses-cascade-1");
}

// ---------------------------------------------------------------------------
// 本变更：`Store::{describe, describe_table, query}` 三薄包装 + `global_shared()`
//
// 观测口径：三包装的价值在于「不复制语义」，故断言是「与直调原语逐字段相等」
// 与「与 `scan` 全量计数对拍」；`global_shared()` 的判据是 `Arc::ptr_eq`（同一
// 实例、无二次 open）与双向可见（`global()` 写入经共享 `Arc` 读回）。
// ---------------------------------------------------------------------------

use crate::query::QuerySpec;
use crate::{QueryError, QueryPage};

fn query_spec(value: serde_json::Value) -> QuerySpec {
    serde_json::from_value(value).unwrap_or_else(|error| panic!("spec 应可解析: {error}"))
}

/// 正向（AC-1）：`Store::describe` 两库行集与 `list_models` 逐名一致（同一注册
/// 表，两读面同源）。
#[test]
fn store_describe两库行集与list_models逐名一致() {
    let env = Env::new("describe-wrappers");
    let global = open_global_ok(&env.db_path("global"));
    let ws = open_workspace_ok(&env.db_path("ws"));

    for (store, tag) in [(&global, "全局库"), (&ws, "workspace 库")] {
        let docs = store
            .describe()
            .unwrap_or_else(|error| panic!("{tag} describe 应成功: {error}"));
        let models = store.list_models().expect("list_models 应成功");
        assert_eq!(
            docs.iter()
                .map(|doc| doc.table.as_str())
                .collect::<Vec<_>>(),
            models
                .iter()
                .map(|model| model.name.as_str())
                .collect::<Vec<_>>(),
            "{tag}: 表清单与 list_models 同源逐名一致"
        );
        assert!(
            docs.iter().all(|doc| !doc.summary.trim().is_empty()),
            "{tag}: 每行 summary 非空"
        );
    }
    assert_eq!(
        ws.describe().expect("workspace describe").len(),
        13,
        "workspace 十三行"
    );
    assert_eq!(
        global.describe().expect("global describe").len(),
        5,
        "user 五行"
    );
}

/// 正向 / 异常（AC-1）：`describe_table` 与 `describe::table` 直调结果相等；未知
/// 表 `QueryError::Invalid` 且文案含候选表名（非 `StoreError`）。
#[test]
fn store_describe_table与直调相等且未知表invalid() {
    let env = Env::new("describe-table");
    let ws = open_workspace_ok(&env.db_path("ws"));
    let direct =
        crate::describe::table(crate::DbDimension::Workspace, "phase").expect("直调下钻应成功");
    assert_eq!(
        ws.describe_table("phase").expect("包装下钻应成功"),
        direct,
        "薄包装零语义复制（与直调逐字段相等）"
    );

    match ws.describe_table("nope") {
        Err(QueryError::Invalid(message)) => {
            assert!(message.contains("nope"), "文案携入参表名: {message}");
            assert!(message.contains("phase"), "文案携候选表名: {message}");
        }
        Err(other) => panic!("未知表应为 Invalid 变体，实际: {other:?}"),
        Ok(_) => panic!("未知表应 Err"),
    }
    // 跨维度表名：全局库查 workspace 表 → Invalid + 本维度候选
    let global = open_global_ok(&env.db_path("global"));
    let error = global
        .describe_table("phase")
        .expect_err("跨维度表名应 Err");
    assert!(
        matches!(error, QueryError::Invalid(_)),
        "跨维度亦走 Invalid 变体"
    );
    assert!(
        error.to_string().contains("agent_provider"),
        "候选为本维度表名: {error}"
    );
}

/// 正向（AC-5）：`Store::query` 全链（where + order + select + offset / limit）
/// 一次跑通，三元与 `scan` 全量计数对拍。
#[test]
fn store_query全链三元与scan计数对拍() {
    let env = Env::new("query-wrapper");
    let ws = open_workspace_ok(&env.db_path("ws"));
    for index in 0..5 {
        seed_session(&ws, &format!("ses-query-{index}"));
    }

    let page: QueryPage = ws
        .query(&query_spec(serde_json::json!({
            "table": "session",
            "where": [{"field": "source", "op": "=", "value": "debug"}],
            "order": {"field": "id"},
            "select": ["id", "source"],
            "offset": 1,
            "limit": 2
        })))
        .expect("全链查询应成功");
    let scanned = ws.scan("session", 0, 10).expect("scan 应成功");
    assert_eq!(page.total, scanned.total, "total 与 scan 全量计数对拍");
    assert_eq!(page.matched, 5, "matched = 过滤后行数");
    assert_eq!(page.records.len(), 2, "returned = 本页行数");
    for record in &page.records {
        let value = record.value.as_object().expect("投影为对象");
        assert!(value.get("source").is_some(), "投影含 source");
        assert!(value.get("configSnapshot").is_none(), "未选字段不出现");
        assert!(value.get("id").is_some(), "投影含 id");
    }
}

/// 边界（AC-5）：`limit = 1000` **不复用**查看页 500 上限——播种 520 行后
/// `returned > 500` 且 `== min(matched, 1000)`（钳到 500 即本行红）。
#[test]
fn store_query_limit一千不复用查看页五百() {
    let env = Env::new("query-limit-1000");
    let ws = open_workspace_ok(&env.db_path("ws"));
    let events: Vec<AgentEvent> = (0..520u64)
        .map(|seq| AgentEvent {
            turn_id: None,
            seq,
            timestamp_ms: 1727000000000 + seq as i64,
            kind: AgentEventKind::Raw {
                event_type: "mystery".to_owned(),
                raw_json: format!(r#"{{"type":"mystery","seq":{seq}}}"#),
            },
        })
        .collect();
    ws.append_session_events("ses-520", &events)
        .expect("批量落转录应成功");

    let page = ws
        .query(&query_spec(serde_json::json!({
            "table": "session_event",
            "limit": 1000
        })))
        .expect("恰上限查询应成功");
    assert_eq!(page.matched, 520, "matched 精确");
    assert_eq!(page.total, 520, "total 精确");
    assert_eq!(page.records.len(), 520, "returned == min(matched, 1000)");
    assert!(
        page.records.len() > 500,
        "未复用查看页 MAX_SCAN_LIMIT（钳到 500 即本行红）"
    );
}

/// 异常（AC-5）：`limit = 1001` → `QueryError::Invalid`（文案含 1000），非
/// `StoreError::Db`；未知表 / 未知字段 → `Invalid` 携候选。
#[test]
fn store_query越界与未知面均invalid() {
    let env = Env::new("query-invalid");
    let ws = open_workspace_ok(&env.db_path("ws"));
    seed_session(&ws, "ses-invalid");

    let error = ws
        .query(&query_spec(serde_json::json!({
            "table": "session",
            "limit": 1001
        })))
        .expect_err("limit 越界应 Err");
    assert!(
        matches!(error, QueryError::Invalid(_)),
        "越界为 Invalid 变体（不进 StoreError 四变体），实际: {error:?}"
    );
    assert!(error.to_string().contains("1000"), "文案含上限: {error}");

    for (spec, needle) in [
        (serde_json::json!({"table": "phases"}), "未知表".to_owned()),
        (
            serde_json::json!({"table": "session_event",
                "where": [{"field": "session_id", "op": "=", "value": "x"}]}),
            "sessionId".to_owned(),
        ),
    ] {
        let error = ws.query(&query_spec(spec.clone())).expect_err("应 Err");
        assert!(
            matches!(error, QueryError::Invalid(_)),
            "{spec}: Invalid 变体"
        );
        assert!(
            error.to_string().contains(&needle),
            "{spec}: 文案含 {needle}: {error}"
        );
    }
}

/// 正向（AC-10）：`global_shared()` 两次调用同一实例（`Arc::ptr_eq`），且
/// `global()` 写入经共享 `Arc` 读回（同一句柄双向可见）；`global()` 语义零改动
///（`&*global_shared()` 与 `global()` 观测同一实例）。
#[test]
fn global_shared单开纪律与双向可见() {
    let env = StoresEnv::new("global-shared");
    let stores = env.open();

    let first = stores.global_shared();
    let second = stores.global_shared();
    assert!(
        Arc::ptr_eq(&first, &second),
        "两次调用同一实例（无二次 open）"
    );
    assert!(
        std::ptr::eq(first.as_ref(), stores.global()),
        "`global()` 与 `global_shared()` 观测同一实例"
    );

    let record = add_ok(stores.global(), &env.ws("shared-ws"));
    assert_eq!(
        first.list_workspaces().expect("共享句柄读面应成功"),
        vec![record.clone()],
        "经 `global()` 写入 → 经共享 `Arc` 读回同一记录"
    );
    assert_eq!(
        second.list_workspaces().expect("共享句柄读面应成功").len(),
        1,
        "同一句柄双向可见"
    );
    drop((first, second));
}

/// 边界（AC-10）：单开纪律——连调三次 + 其间 `for_root` 开 workspace 库 → 无
/// panic / 无锁冲突；`for_root` 同 root 仍返回同一 `Arc`（既有缓存语义零改动）。
#[test]
fn global_shared连调与for_root缓存共存() {
    let env = StoresEnv::new("global-shared-storm");
    let stores = env.open();
    let root = env.root_of("storm");

    for _ in 0..3 {
        let shared = stores.global_shared();
        assert!(
            stores
                .global()
                .list_models()
                .expect("并发句柄读面应成功")
                .iter()
                .all(|model| model.count == 0),
            "空库计数全 0（读面无锁冲突）"
        );
        drop(shared);
    }

    let first = stores.for_root(&root).expect("for_root 应成功");
    let second = stores.for_root(&root).expect("同 root 再取应成功");
    assert!(
        Arc::ptr_eq(&first, &second),
        "同 root 恒返回同一实例（缓存语义零改动）"
    );
    assert!(
        !Arc::ptr_eq(&first, &stores.global_shared()),
        "workspace 库实例与全局库实例不同（两库分立）"
    );
}

/// 边界（只读行为侧证）：`describe` / `describe_table` / `query` 三调用前后
/// `list_models` 计数逐表不变（零写面）。
#[test]
fn 三薄包装全程零写面() {
    let env = Env::new("read-only-wrappers");
    let ws = open_workspace_ok(&env.db_path("ws"));
    seed_session(&ws, "ses-readonly");
    let before = ws.list_models().expect("查询前清单");

    ws.describe().expect("describe 应成功");
    ws.describe_table("phase").expect("describe_table 应成功");
    ws.query(&query_spec(serde_json::json!({"table": "session"})))
        .expect("query 应成功");

    let after = ws.list_models().expect("查询后清单");
    assert_eq!(before, after, "三调用前后逐表计数不变（只读零写面）");
    assert_eq!(
        after
            .iter()
            .find(|model| model.name == "session")
            .expect("session 行")
            .count,
        1,
        "会话行数不变"
    );
}

// ---------------------------------------------------------------------------
// agent 轮启动标定（session-midturn-history-overwrite AC-3 / AC-4）：
// `calibrate_interrupted_agent_turns` 只翻 `AgentRunStatus::Running`（状态 +
// `finished_at` + 记因定式），统计三字段不虚构、幂等、零残留零写事务；
// `open_workspace` 与既有 change run 标定同址并列（共享一次取时）
// ---------------------------------------------------------------------------

/// 标定记因定式（与 store.rs 同文，逐字断言用）。
const AGENT_TURN_CALIBRATION_REASON: &str = "重启标定：桌面进程中断，会话轮客观已终止";

/// 指定会话的轮行快照（清单面：孤儿轮行不出此读面）。
fn turns_in(store: &Store, session_id: &str) -> Vec<agent::TurnSummary> {
    store
        .list_sessions(None, None)
        .unwrap_or_else(|e| panic!("list_sessions 应成功: {e}"))
        .into_iter()
        .find(|summary| summary.row.id == session_id)
        .unwrap_or_else(|| panic!("会话 {session_id} 应在清单在场"))
        .turns
}

/// 标定残留 running 轮（正向）：返回 id 清单、状态翻 `Interrupted`、
/// `finished_at` = 标定时刻、`started_at` / `session_id` 原值、统计三字段不虚构。
#[test]
fn calibrate_interrupted_agent_turns残留翻interrupted且统计三字段不虚构() {
    let env = Env::new("turn-calibrate");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-cal");
    let turn = store
        .begin_agent_turn("ses-cal", 1727000000000)
        .expect("begin 应成功");

    let calibrated = store
        .calibrate_interrupted_agent_turns(9000)
        .expect("标定应成功");
    assert_eq!(calibrated, vec![turn.id], "返回被标定轮 id 清单");

    let turns = turns_in(&store, "ses-cal");
    assert_eq!(turns.len(), 1, "轮行数不变");
    let row = &turns[0];
    assert_eq!(row.turn_id, turn.id);
    assert_eq!(row.session_id, "ses-cal", "session_id 原值带过");
    assert_eq!(
        row.status,
        AgentRunStatus::Interrupted,
        "残留翻 interrupted"
    );
    assert_eq!(row.finished_at, Some(9000), "finished_at = 标定时刻");
    assert_eq!(row.started_at, 1727000000000, "轮起点不重写");
    let reason = row.error.as_deref().expect("标定记因在位");
    assert!(
        reason.contains("重启标定") && reason.contains("会话轮客观已终止"),
        "记因定式: {reason}"
    );
    assert_eq!(
        (row.num_turns, row.cost_usd, row.duration_ms),
        (None, None, None),
        "统计三字段不虚构"
    );
}

/// 多会话多残留（正向）：≥2 条 running 行分属两会话 → 全部标定，返回清单按
/// turn id 升序稳定。
#[test]
fn calibrate_interrupted_agent_turns多会话多残留全部标定且清单升序() {
    let env = Env::new("turn-calibrate-multi");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-a");
    seed_session(&store, "ses-b");
    let a1 = store.begin_agent_turn("ses-a", 1000).expect("begin 应成功");
    let b1 = store.begin_agent_turn("ses-b", 2000).expect("begin 应成功");
    let a2 = store.begin_agent_turn("ses-a", 3000).expect("begin 应成功");

    let calibrated = store
        .calibrate_interrupted_agent_turns(9000)
        .expect("标定应成功");
    assert_eq!(
        calibrated,
        vec![a1.id, b1.id, a2.id],
        "返回清单按 turn id 升序稳定"
    );

    for session_id in ["ses-a", "ses-b"] {
        for row in turns_in(&store, session_id) {
            assert_eq!(
                row.status,
                AgentRunStatus::Interrupted,
                "{session_id} 轮行翻档"
            );
            assert_eq!(row.finished_at, Some(9000));
        }
    }
    assert_eq!(
        turns_in(&store, "ses-a")
            .iter()
            .map(|row| row.turn_id)
            .collect::<Vec<_>>(),
        vec![a1.id, a2.id],
        "两会话各自轮行归属不串"
    );
}

/// 混合库只翻 running（正向）：三终态行逐字段零改写。
#[test]
fn calibrate_interrupted_agent_turns只翻running_三终态行零改写() {
    let env = Env::new("turn-calibrate-mixed");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-mixed");
    for (status, finished_at) in [
        (AgentRunStatus::Completed, 1500),
        (AgentRunStatus::Failed, 1600),
        (AgentRunStatus::Stopped, 1700),
    ] {
        let turn = store
            .begin_agent_turn("ses-mixed", 1000)
            .expect("begin 应成功");
        store
            .finish_agent_turn(
                turn.id,
                &finish_shell(
                    turn.id,
                    status,
                    Some(finished_at),
                    Some(2),
                    Some(500),
                    Some(0.01),
                ),
            )
            .expect("finish 应成功");
    }
    let running = store
        .begin_agent_turn("ses-mixed", 1800)
        .expect("begin 应成功");
    let before = turns_in(&store, "ses-mixed");

    let calibrated = store
        .calibrate_interrupted_agent_turns(9000)
        .expect("标定应成功");
    assert_eq!(calibrated, vec![running.id], "只翻 running 行");

    let after = turns_in(&store, "ses-mixed");
    assert_eq!(after.len(), before.len(), "轮行数不变");
    for (old, new) in before.iter().zip(after.iter()) {
        if new.turn_id == running.id {
            assert_eq!(new.status, AgentRunStatus::Interrupted);
            assert_eq!(new.finished_at, Some(9000));
            continue;
        }
        assert_eq!(new, old, "已终态行逐字段零改写（id={}）", old.turn_id);
    }
}

/// 写面隔离（异常）：同库残留 change run 与密封转录零触碰（R1 的写面隔离）。
#[test]
fn calibrate_interrupted_agent_turns不误伤change_run域与转录() {
    let env = Env::new("turn-calibrate-isolation");
    let store = open_workspace_ok(&env.db_path("ws"));
    create_change_ok(&store, "flow-run", 1000);
    start_phase_ok(&store, "flow-run", "implement", 1500);
    store
        .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
        .expect("发起应成功");

    seed_session(&store, "ses-iso");
    let turn = store
        .begin_agent_turn("ses-iso", 3000)
        .expect("begin 应成功");
    let events = vec![
        AgentEvent::stamp(
            Some(turn.id),
            0,
            AgentEventKind::MessageDelta {
                parent_tool_use_id: None,
                delta: AgentDelta::Text {
                    text: "增量不入库".to_owned(),
                },
            },
        ),
        AgentEvent::stamp(
            Some(turn.id),
            1,
            AgentEventKind::SystemNotice {
                subtype: "api_error".to_owned(),
                payload: serde_json::json!({ "error": "噪声" }),
            },
        ),
    ];
    store
        .append_session_events("ses-iso", &events)
        .expect("密封转录追加应成功");
    let transcript_before = store.list_session_events("ses-iso").expect("读转录应成功");

    store
        .calibrate_interrupted_agent_turns(9000)
        .expect("标定应成功");

    let runs = store.list_change_runs("flow-run").expect("list 应成功");
    assert_eq!(runs[0].status, RunStatus::Running, "change run 仍 running");
    assert_eq!(runs[0].finished_at, None);
    let record = store
        .find_change_record("flow-run")
        .expect("读档应成功")
        .expect("建档在场");
    assert_eq!(
        record
            .active_phase
            .as_ref()
            .map(|phase| phase.phase.as_str()),
        Some("implement"),
        "active_phase 原值不变"
    );
    assert_eq!(
        store.list_session_events("ses-iso").expect("读转录应成功"),
        transcript_before,
        "转录条数与内容逐条相等"
    );
}

/// 零残留（边界）：全终态库 calibrate 返回空 Vec，既有轮行与
/// `SessionRecord.updated_at` 原值不变（零写事务的可观测面）。
#[test]
fn calibrate_interrupted_agent_turns零残留返回空且零改写() {
    let env = Env::new("turn-calibrate-clean");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-clean");
    let turn = store
        .begin_agent_turn("ses-clean", 1000)
        .expect("begin 应成功");
    store
        .finish_agent_turn(
            turn.id,
            &finish_shell(
                turn.id,
                AgentRunStatus::Completed,
                Some(2000),
                Some(3),
                Some(1000),
                Some(0.02),
            ),
        )
        .expect("finish 应成功");
    let turns_before = turns_in(&store, "ses-clean");
    let session_before = store
        .find_session("ses-clean")
        .expect("读会话应成功")
        .expect("会话在场");

    let calibrated = store
        .calibrate_interrupted_agent_turns(9000)
        .expect("标定应成功");
    assert!(calibrated.is_empty(), "零残留零标定");
    assert_eq!(
        turns_in(&store, "ses-clean"),
        turns_before,
        "轮行全字段不变"
    );
    assert_eq!(
        store
            .find_session("ses-clean")
            .expect("读会话应成功")
            .expect("会话在场")
            .updated_at,
        session_before.updated_at,
        "会话行 updated_at 零改写"
    );
}

/// 幂等（边界）：二次标定返回空，`finished_at` / 记因不被二次改写。
#[test]
fn calibrate_interrupted_agent_turns幂等_二次零改写() {
    let env = Env::new("turn-calibrate-idempotent");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-idem");
    store
        .begin_agent_turn("ses-idem", 1000)
        .expect("begin 应成功");

    let first = store
        .calibrate_interrupted_agent_turns(9000)
        .expect("首次标定应成功");
    assert_eq!(first.len(), 1);
    let second = store
        .calibrate_interrupted_agent_turns(9500)
        .expect("二次标定应成功");
    assert!(second.is_empty(), "已 interrupted 行不被二次标定");

    let row = &turns_in(&store, "ses-idem")[0];
    assert_eq!(row.finished_at, Some(9000), "首次标定时刻不被改写");
    assert_eq!(row.status, AgentRunStatus::Interrupted);
    assert_eq!(row.error.as_deref(), Some(AGENT_TURN_CALIBRATION_REASON));
}

/// 打开点内嵌标定（正向）：种残留后 drop 句柄重开同一库 → 该轮已 `interrupted`、
/// `finished_at` 与记因在位（标定挂点与既有 change run 标定同址）。
#[test]
fn open_workspace内嵌轮标定_重开即标定残留() {
    let env = Env::new("turn-calibrate-hook");
    let db_path = env.db_path("ws");
    let turn_id = {
        // 句柄 drop：标定在 open 时点，残留跨过本打开存活
        let store = open_workspace_ok(&db_path);
        seed_session(&store, "ses-hook");
        store
            .begin_agent_turn("ses-hook", 1727000000000)
            .expect("begin 应成功")
            .id
    };

    let reopened = open_workspace_ok(&db_path);
    let turns = turns_in(&reopened, "ses-hook");
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].turn_id, turn_id);
    assert_eq!(
        turns[0].status,
        AgentRunStatus::Interrupted,
        "重开即标定残留"
    );
    assert!(turns[0].finished_at.is_some(), "标定时刻在位");
    assert_eq!(
        turns[0].error.as_deref(),
        Some(AGENT_TURN_CALIBRATION_REASON),
        "记因定式在位"
    );
}

/// 两族共享一次取时（正向）：残留 change run 与残留 agent 轮同库 → 重开后两族
/// `finished_at` 相等（同一 `now_millis()`），change run 亦翻 interrupted。
#[test]
fn open_workspace两族标定共享一次取时() {
    let env = Env::new("turn-calibrate-shared-now");
    let db_path = env.db_path("ws");
    {
        let store = open_workspace_ok(&db_path);
        create_change_ok(&store, "flow-run", 1000);
        start_phase_ok(&store, "flow-run", "implement", 1500);
        store
            .start_change_run(&run_start_cmd("run-100", "flow-run", 2000))
            .expect("发起应成功");
        seed_session(&store, "ses-shared");
        store
            .begin_agent_turn("ses-shared", 3000)
            .expect("begin 应成功");
    }

    let reopened = open_workspace_ok(&db_path);
    let runs = reopened.list_change_runs("flow-run").expect("list 应成功");
    assert_eq!(runs[0].status, RunStatus::Interrupted, "change run 亦翻档");
    let run_now = runs[0].finished_at.expect("run 标定时刻在位");
    let turn_now = turns_in(&reopened, "ses-shared")[0]
        .finished_at
        .expect("轮标定时刻在位");
    assert_eq!(
        run_now, turn_now,
        "两族标定共享一次取时（同一 now_millis()）"
    );
}

/// 无残留库重开（边界）：零标定副作用，重开后正常写面不被阻断、既有轮行逐字段
/// 不变。
#[test]
fn open_workspace无残留重开零副作用且写面正常() {
    let env = Env::new("turn-calibrate-reopen-clean");
    let db_path = env.db_path("ws");
    {
        let store = open_workspace_ok(&db_path);
        seed_session(&store, "ses-reopen");
        let turn = store
            .begin_agent_turn("ses-reopen", 1000)
            .expect("begin 应成功");
        store
            .finish_agent_turn(
                turn.id,
                &finish_shell(
                    turn.id,
                    AgentRunStatus::Completed,
                    Some(2000),
                    Some(1),
                    Some(100),
                    None,
                ),
            )
            .expect("finish 应成功");
    }

    let reopened = open_workspace_ok(&db_path);
    let turns = turns_in(&reopened, "ses-reopen");
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].status, AgentRunStatus::Completed, "终态行零改写");
    assert_eq!(turns[0].finished_at, Some(2000));

    // 标定不阻断正常写面：重开后 begin / finish 照常
    let next = reopened
        .begin_agent_turn("ses-reopen", 3000)
        .expect("重开后 begin 应成功");
    assert_eq!(next.status, AgentRunStatus::Running);
    reopened
        .finish_agent_turn(
            next.id,
            &finish_shell(
                next.id,
                AgentRunStatus::Stopped,
                Some(4000),
                None,
                None,
                None,
            ),
        )
        .expect("重开后 finish 应成功");
    let turns = turns_in(&reopened, "ses-reopen");
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[1].status, AgentRunStatus::Stopped);
}

/// 孤儿轮行（`session_id = None`，边界）：扫描面是 `AgentRunRecord` 表而非会话
/// 归属圈定——孤儿 running 行同样被启动标定，且标定后仍不出任何会话的轮行面
/// （归属谓词不变）。
///
/// 落法：公共写面无法铸出 `session_id = None` 的新行，故经裸 redb 直写注入孤儿行
/// 后重开同一库（打开点标定）；直调面无法覆盖该形态（打开点必先跑一次标定）。
#[test]
fn calibrate_interrupted_agent_turns孤儿轮行同样被标定() {
    let env = Env::new("turn-calibrate-orphan");
    let db_path = env.db_path("ws");
    {
        // 建库（零轮行）后归还文件锁，方可裸注入
        let store = open_workspace_ok(&db_path);
        seed_session(&store, "ses-orphan-owner");
    }
    let orphan = AgentRunRecord {
        id: 500,
        session_id: None,
        status: AgentRunStatus::Running,
        started_at: 1500,
        finished_at: None,
        num_turns: Some(2),
        cost_usd: None,
        duration_ms: None,
        error: None,
    };
    inject_agent_run_row(&db_path, &orphan);

    let reopened = open_workspace_ok(&db_path);
    assert!(
        turns_in(&reopened, "ses-orphan-owner").is_empty(),
        "孤儿行不出会话轮行面（归属谓词不变）"
    );
    drop(reopened);

    let stored = read_agent_run_row(&db_path, orphan.id);
    assert_eq!(
        stored.status,
        AgentRunStatus::Interrupted,
        "孤儿行同样被标定"
    );
    assert!(stored.finished_at.is_some(), "标定时刻在位");
    assert_eq!(stored.session_id, None, "session_id 原样（不重算归属）");
    assert_eq!(stored.started_at, 1500, "轮起点不重写");
    assert_eq!(stored.num_turns, Some(2), "统计三字段不虚构");
    assert_eq!(stored.error.as_deref(), Some(AGENT_TURN_CALIBRATION_REASON));
}

/// `now` 极值三形态（边界）：`0` / `-1` / `i64::MAX` → `finished_at` 逐字等于
/// 入参（显式实参注入，不读系统钟、不钳位）。
#[test]
fn calibrate_interrupted_agent_turns_now极值逐字落值() {
    for (tag, now) in [("zero", 0_i64), ("negative", -1_i64), ("max", i64::MAX)] {
        let env = Env::new(&format!("turn-calibrate-now-{tag}"));
        let store = open_workspace_ok(&env.db_path("ws"));
        seed_session(&store, "ses-now");
        store
            .begin_agent_turn("ses-now", 1000)
            .expect("begin 应成功");
        let calibrated = store
            .calibrate_interrupted_agent_turns(now)
            .expect("标定应成功");
        assert_eq!(calibrated.len(), 1, "单残留单标定（{tag}）");
        let row = &turns_in(&store, "ses-now")[0];
        assert_eq!(row.finished_at, Some(now), "finished_at 逐字等于入参");
    }
}

/// agent 轮表裸表名（native_db 内部命名公式：AgentRunRecord id=2 / version=4 /
/// 主键 `id`）。
const AGENT_RUN_RECORD_TABLE: &str = "2_4_id";

/// 裸 redb 直写注入一条 agent 轮行（孤儿轮行语料；调用方须先 drop Store 归还
/// 文件锁）。
fn inject_agent_run_row(path: &Path, record: &AgentRunRecord) {
    assert_eq!(
        AGENT_RUN_RECORD_TABLE,
        native_db_table_name(
            <AgentRunRecord as native_model::Model>::native_model_id(),
            <AgentRunRecord as native_model::Model>::native_model_version(),
            "id"
        ),
        "agent 轮裸表名与 native_db 内部命名公式一致"
    );
    let payload = native_model::encode(record).expect("编码 agent 轮记录失败");
    let db = redb::Database::open(path).expect("裸开 db 注入 agent 轮行应成功");
    let rw = db.begin_write().expect("开启注入写事务失败");
    {
        let table: redb::TableDefinition<RawNativeDbKey, &[u8]> =
            redb::TableDefinition::new(AGENT_RUN_RECORD_TABLE);
        let mut rows = rw.open_table(table).expect("打开 agent 轮物表应成功");
        rows.insert(
            RawNativeDbKey(record.id.to_be_bytes().to_vec()),
            payload.as_slice(),
        )
        .expect("注入 agent 轮行应成功");
    }
    rw.commit().expect("提交注入事务失败");
}

/// 裸 redb 读一条 agent 轮行（注入 / 标定后的库内行观测；调用方须先 drop Store）。
fn read_agent_run_row(path: &Path, id: i64) -> AgentRunRecord {
    let db = redb::Database::open(path).expect("裸开 db 读 agent 轮行应成功");
    let r = db.begin_read().expect("开启读事务失败");
    let table: redb::TableDefinition<RawNativeDbKey, &[u8]> =
        redb::TableDefinition::new(AGENT_RUN_RECORD_TABLE);
    let rows = r.open_table(table).expect("agent 轮物表应已就位");
    let raw = rows
        .get(RawNativeDbKey(id.to_be_bytes().to_vec()))
        .expect("读取 agent 轮行失败")
        .expect("目标轮行在场");
    let (record, version) = native_model::decode::<AgentRunRecord>(raw.value().to_vec())
        .expect("按 AgentRunRecord 解码");
    assert_eq!(version, 4, "轮行模型版本段 2:v4（零版本递增）");
    record
}

// ---------------------------------------------------------------------------
// 通知收件箱域（desktop-notification-hub）：upsert 幂等 / 过滤口径 / 稳定序 /
// 页界 / 未读与标记 / 死未读清理（user 维度全局库）
// ---------------------------------------------------------------------------

/// 事件轨通知 fixture。
fn notification_event(id: &str, created_at: i64) -> ::notification::Notification {
    ::notification::Notification {
        id: id.to_owned(),
        kind: ::notification::NotificationKind::Event,
        level: ::notification::NotificationLevel::Warning,
        message: format!("变更「add-feature」停在 dev-design 前等你确认（{id}）"),
        body: Some("设计相位产出。".to_owned()),
        root: Some("/ws/alpha".to_owned()),
        source_ref: Some("add-feature".to_owned()),
        created_at,
    }
}

/// 反馈轨通知 fixture（`root` / `source_ref` 恒 None）。
fn notification_feedback(id: &str, created_at: i64) -> ::notification::Notification {
    ::notification::Notification {
        id: id.to_owned(),
        kind: ::notification::NotificationKind::Feedback,
        level: ::notification::NotificationLevel::Error,
        message: "保存 agent 配置失败".to_owned(),
        body: None,
        root: None,
        source_ref: None,
        created_at,
    }
}

/// 库中通知记录（按主键自然序扫描后的全部行）。
fn notification_rows(store: &Store) -> Vec<crate::model::NotificationRecord> {
    store
        .scan("notification", 0, 500)
        .expect("扫描应成功")
        .records
        .into_iter()
        .map(|record| {
            serde_json::from_value::<crate::model::NotificationRecord>(record.value)
                .expect("解码应成功")
        })
        .collect()
}

fn notification_row(store: &Store, id: &str) -> crate::model::NotificationRecord {
    notification_rows(store)
        .into_iter()
        .find(|row| row.id == id)
        .unwrap_or_else(|| panic!("库中缺 {id} 行"))
}

/// 正向：新主键 → 恰一行、九字段相符、`read_at` 为 None。
#[test]
fn publish_notification新主键落一行且读状态为未读() {
    let env = Env::new("notification-publish");
    let store = open_global_ok(&env.db_path("global"));

    let notification = notification_event("run:r1:confirm:dev-design", 1_727_000_000_000);
    store
        .publish_notification(&notification)
        .expect("落库应成功");

    let rows = notification_rows(&store);
    assert_eq!(rows.len(), 1, "恰一行");
    let row = &rows[0];
    assert_eq!(row.id, notification.id);
    assert_eq!(row.kind, notification.kind);
    assert_eq!(row.level, notification.level);
    assert_eq!(row.message, notification.message);
    assert_eq!(row.body, notification.body);
    assert_eq!(row.root, notification.root);
    assert_eq!(row.source_ref, notification.source_ref);
    assert_eq!(row.created_at, notification.created_at);
    assert_eq!(row.read_at, None, "新行未读");
}

/// 正向：同主键二次（`message` / `body` / `level` 均改）→ 仍一行，三字段取后者，
/// `created_at` 保留首次值。
#[test]
fn publish_notification同主键二次只覆盖三字段且保留创建时刻() {
    let env = Env::new("notification-upsert");
    let store = open_global_ok(&env.db_path("global"));
    let id = "run:r1:finished";

    store
        .publish_notification(&notification_event(id, 1_000))
        .expect("首次落库应成功");
    store
        .publish_notification(&::notification::Notification {
            message: "变更「add-feature」运行失败".to_owned(),
            body: Some("写面失败：static-check 未过".to_owned()),
            level: ::notification::NotificationLevel::Error,
            created_at: 9_999,
            ..notification_event(id, 1_000)
        })
        .expect("二次落库应成功");

    let rows = notification_rows(&store);
    assert_eq!(rows.len(), 1, "同主键仍一行");
    let row = &rows[0];
    assert_eq!(row.message, "变更「add-feature」运行失败", "message 取后者");
    assert_eq!(
        row.body.as_deref(),
        Some("写面失败：static-check 未过"),
        "body 取后者"
    );
    assert_eq!(
        row.level,
        ::notification::NotificationLevel::Error,
        "level 取后者"
    );
    assert_eq!(row.created_at, 1_000, "created_at 保留首次值");
}

/// 边界：先置已读再同主键重投 → `read_at` 仍 `Some`（不复活已读，AC-5）。
#[test]
fn publish_notification重投不复活已读() {
    let env = Env::new("notification-read-preserved");
    let store = open_global_ok(&env.db_path("global"));
    let id = "run:r1:confirm:archive".to_owned();

    store
        .publish_notification(&notification_event(&id, 1_000))
        .expect("落库应成功");
    assert_eq!(
        store
            .mark_notifications_read(std::slice::from_ref(&id))
            .expect("置已读应成功"),
        0
    );
    let read_at = notification_row(&store, &id).read_at;
    assert!(read_at.is_some(), "首条置已读后 read_at 在场");

    store
        .publish_notification(&::notification::Notification {
            message: "变更「add-feature」停在 archive 前等你确认".to_owned(),
            ..notification_event(&id, 1_000)
        })
        .expect("重投应成功");

    let row = notification_row(&store, &id);
    assert_eq!(row.read_at, read_at, "重投不复活已读（读状态原样）");
    assert_eq!(
        row.message, "变更「add-feature」停在 archive 前等你确认",
        "文案仍更新"
    );
}

/// 边界：极端字段（三 Option 缺席 / 超长 / 特殊字符 / 空 id / 超长 id）逐字往返。
#[test]
fn publish_notification极端字段逐字往返() {
    let env = Env::new("notification-extreme");
    let store = open_global_ok(&env.db_path("global"));

    let long_message = "长文案".repeat(600);
    let cases = [
        ::notification::Notification {
            body: None,
            root: None,
            source_ref: None,
            ..notification_event("run:r1:finished", 1)
        },
        ::notification::Notification {
            message: long_message.clone(),
            ..notification_event("run:r2:finished", 2)
        },
        ::notification::Notification {
            message: "含换行\n与空字节\0与 emoji 🎉".to_owned(),
            ..notification_event("run:r3:finished", 3)
        },
        ::notification::Notification {
            id: String::new(),
            ..notification_event("ignored", 4)
        },
        ::notification::Notification {
            id: "i".repeat(1200),
            ..notification_event("ignored", 5)
        },
    ];
    for notification in cases {
        store
            .publish_notification(&notification)
            .expect("落库应成功");
        let row = notification_row(&store, &notification.id);
        assert_eq!(row.to_notification(), notification, "极端字段逐字往返");
    }
}

/// 边界：零修剪——连续 500 条 publish 后 `total` 仍 500（零淘汰、零 TTL）。
#[test]
fn publish_notification零修剪() {
    let env = Env::new("notification-no-prune");
    let store = open_global_ok(&env.db_path("global"));

    for index in 0..500 {
        store
            .publish_notification(&notification_event(
                &format!("run:r{index}:finished"),
                index,
            ))
            .expect("落库应成功");
    }

    let page = store.list_notifications(0, 200).expect("列表应成功");
    assert_eq!(page.total, 500, "全量计数零淘汰");
    assert_eq!(page.items.len(), 200, "页宽不随写入量变化");
}

/// 异常：workspace 维度库实例上调用 → `Err`（收件箱只在全局库的结构性判据）。
#[test]
fn 通知六方法在workspace维度库上均err() {
    let env = Env::new("notification-cross-dimension");
    let ws = open_workspace_ok(&env.db_path("ws"));
    let notification = notification_event("run:r1:finished", 1);

    assert!(
        ws.publish_notification(&notification).is_err(),
        "收件箱只在全局库（结构性判据）"
    );
    assert!(ws.list_notifications(0, 10).is_err());
    assert!(ws.unread_notification_count().is_err());
    assert!(ws
        .mark_notifications_read(&["run:r1:finished".to_owned()])
        .is_err());
    assert!(ws.mark_all_notifications_read().is_err());
    assert!(ws.retire_run_notifications("r1").is_err());
}

/// 正向：只 `kind = Event`（`Feedback` 零出现），`total` 只数事件行。
#[test]
fn list_notifications只含event行() {
    let env = Env::new("notification-list-filter");
    let store = open_global_ok(&env.db_path("global"));
    for index in 0..4 {
        store
            .publish_notification(&notification_event(
                &format!("run:r{index}:finished"),
                index,
            ))
            .expect("落库应成功");
    }
    for index in 0..3 {
        store
            .publish_notification(&notification_feedback(&format!("uuid-{index}"), index))
            .expect("落库应成功");
    }

    let page = store.list_notifications(0, 10).expect("列表应成功");
    assert_eq!(page.items.len(), 4, "反馈零出现");
    assert_eq!(page.total, 4, "total 只数事件行");
    assert!(page
        .items
        .iter()
        .all(|item| item.kind == ::notification::NotificationKind::Event));
}

/// 正向：`created_at` 降序、同毫秒按 id 升序补齐；两页无重叠无遗漏。
#[test]
fn list_notifications稳定降序且页界不重叠() {
    let env = Env::new("notification-list-order");
    let store = open_global_ok(&env.db_path("global"));
    for (id, created_at) in [
        ("run:b:finished", 100),
        ("run:a:finished", 100),
        ("run:c:finished", 200),
    ] {
        store
            .publish_notification(&notification_event(id, created_at))
            .expect("落库应成功");
    }

    let page = store.list_notifications(0, 10).expect("列表应成功");
    assert_eq!(
        page.items
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        vec!["run:c:finished", "run:a:finished", "run:b:finished"],
        "created_at 降序 + 同毫秒 id 升序"
    );

    let first = store.list_notifications(0, 1).expect("首页应成功");
    let second = store.list_notifications(1, 1).expect("次页应成功");
    assert_eq!(first.items[0].id, "run:c:finished");
    assert_eq!(second.items[0].id, "run:a:finished");
    assert_ne!(first.items[0].id, second.items[0].id, "页界无重叠");
}

/// 边界：空库、越界 offset、`limit = 0`、`limit > 200` 钳位、`total` 与
/// `items.len()` 脱钩。
#[test]
fn list_notifications页界边界形态() {
    let env = Env::new("notification-list-bounds");
    let store = open_global_ok(&env.db_path("global"));

    let empty = store.list_notifications(0, 10).expect("空库应成功");
    assert!(empty.items.is_empty());
    assert_eq!(empty.total, 0);

    for index in 0..12 {
        store
            .publish_notification(&notification_event(
                &format!("run:r{index:03}:finished"),
                index as i64,
            ))
            .expect("落库应成功");
    }

    let beyond = store.list_notifications(u32::MAX, 10).expect("越界应成功");
    assert!(beyond.items.is_empty(), "越界 offset 空页");
    assert_eq!(beyond.total, 12, "total 不变");

    let zero = store.list_notifications(0, 0).expect("零页宽应成功");
    assert!(zero.items.is_empty(), "limit = 0 → 空条目");
    assert_eq!(zero.total, 12, "total 仍全量");

    let decoupled = store.list_notifications(0, 5).expect("分页应成功");
    assert_eq!(decoupled.items.len(), 5, "items 是页宽");
    assert_eq!(decoupled.total, 12, "total 是全量（与页宽脱钩）");

    for index in 12..205 {
        store
            .publish_notification(&notification_event(
                &format!("run:r{index:03}:finished"),
                index as i64,
            ))
            .expect("落库应成功");
    }
    let clamped = store.list_notifications(0, 500).expect("大页宽应成功");
    assert_eq!(clamped.items.len(), 200, "limit 超 200 钳位");
    assert_eq!(clamped.total, 205);
}

/// 正向 / 边界：未读计数只数未读事件行；空库与全读（反馈仍未读）两形态均为 0。
#[test]
fn unread_notification_count只数未读事件行() {
    let env = Env::new("notification-unread");
    let store = open_global_ok(&env.db_path("global"));

    assert_eq!(store.unread_notification_count().expect("空库应成功"), 0);

    for index in 0..3 {
        store
            .publish_notification(&notification_event(
                &format!("run:r{index}:finished"),
                index,
            ))
            .expect("落库应成功");
    }
    for index in 0..3 {
        store
            .publish_notification(&notification_feedback(&format!("uuid-{index}"), index))
            .expect("落库应成功");
    }
    assert_eq!(
        store.unread_notification_count().expect("混合样本应成功"),
        3,
        "反馈不计未读"
    );

    store
        .mark_notifications_read(&["run:r0:finished".to_owned()])
        .expect("置已读应成功");
    assert_eq!(store.unread_notification_count().expect("计数应成功"), 2);

    store.mark_all_notifications_read().expect("全部已读应成功");
    assert_eq!(
        store.unread_notification_count().expect("全读应成功"),
        0,
        "反馈仍未读但不计未读"
    );
}

/// 正向：3 条未读标 1 条 → 返回 2；该行 `read_at` 为 Some、另两行仍 None。
#[test]
fn mark_notifications_read翻单行且返回剩余未读() {
    let env = Env::new("notification-mark-read");
    let store = open_global_ok(&env.db_path("global"));
    for index in 0..3 {
        store
            .publish_notification(&notification_event(
                &format!("run:r{index}:finished"),
                index,
            ))
            .expect("落库应成功");
    }

    let remaining = store
        .mark_notifications_read(&["run:r1:finished".to_owned()])
        .expect("置已读应成功");
    assert_eq!(remaining, 2);

    assert!(notification_row(&store, "run:r1:finished")
        .read_at
        .is_some());
    assert_eq!(notification_row(&store, "run:r0:finished").read_at, None);
    assert_eq!(notification_row(&store, "run:r2:finished").read_at, None);
}

/// 边界：空 `ids` / 未知 id / 已读 id 二次标记 / 重复 id / 反馈 id 逐形态零变化。
#[test]
fn mark_notifications_read边界形态零变化() {
    let env = Env::new("notification-mark-read-edges");
    let store = open_global_ok(&env.db_path("global"));
    for index in 0..3 {
        store
            .publish_notification(&notification_event(
                &format!("run:r{index}:finished"),
                index,
            ))
            .expect("落库应成功");
    }
    store
        .publish_notification(&notification_feedback("uuid-1", 9))
        .expect("落库应成功");

    assert_eq!(
        store.mark_notifications_read(&[]).expect("空集合应成功"),
        3,
        "空 ids 零变化、返回当前未读"
    );
    assert_eq!(
        store
            .mark_notifications_read(&["run:missing".to_owned()])
            .expect("未知 id 应成功"),
        3,
        "未知 id 忽略"
    );
    assert_eq!(
        store
            .mark_notifications_read(&vec!["run:r0:finished".to_owned(); 3])
            .expect("重复 id 应成功"),
        2,
        "重复 id 只算一次"
    );

    let read_at = notification_row(&store, "run:r0:finished").read_at;
    assert_eq!(
        store
            .mark_notifications_read(&["run:r0:finished".to_owned()])
            .expect("幂等应成功"),
        2,
        "已读 id 二次标记返回值不变"
    );
    assert_eq!(
        notification_row(&store, "run:r0:finished").read_at,
        read_at,
        "已读行 read_at 不被改写"
    );

    assert_eq!(
        store
            .mark_notifications_read(&["uuid-1".to_owned()])
            .expect("反馈 id 应成功"),
        2,
        "反馈行不计未读"
    );
    assert_eq!(
        notification_row(&store, "uuid-1").read_at,
        None,
        "反馈行不置已读"
    );

    let page = store.list_notifications(0, 10).expect("列表应成功");
    assert_eq!(page.total, 3, "标记不改变事件行集");
}

/// 正向：12 条未读（超过一页）全部置已读并返回 0；边界：空库 0、已读行不被改写、
/// 反馈行不受影响。
#[test]
fn mark_all_notifications_read含未加载页且幂等() {
    let env = Env::new("notification-mark-all");
    let store = open_global_ok(&env.db_path("global"));

    assert_eq!(store.mark_all_notifications_read().expect("空库应成功"), 0);

    for index in 0..12 {
        store
            .publish_notification(&notification_event(
                &format!("run:r{index:02}:finished"),
                index,
            ))
            .expect("落库应成功");
    }
    store
        .publish_notification(&notification_feedback("uuid-1", 9))
        .expect("落库应成功");

    assert_eq!(
        store.mark_all_notifications_read().expect("全部已读应成功"),
        0,
        "返回剩余未读（恒 0）"
    );
    let page = store.list_notifications(4, 5).expect("未加载页应成功");
    for item in &page.items {
        assert!(
            notification_row(&store, &item.id).read_at.is_some(),
            "未加载页同样置已读：{}",
            item.id
        );
    }

    let read_at = notification_row(&store, "run:r00:finished").read_at;
    assert_eq!(store.mark_all_notifications_read().expect("幂等应成功"), 0);
    assert_eq!(
        notification_row(&store, "run:r00:finished").read_at,
        read_at,
        "已读行 read_at 不被改写"
    );
    assert_eq!(
        notification_row(&store, "uuid-1").read_at,
        None,
        "反馈行不受影响"
    );
}

/// 正向：按 run 前缀只清等待类未读；他 run / `finished` / 反馈行零变化。
#[test]
fn retire_run_notifications只清同run等待类未读() {
    let env = Env::new("notification-retire");
    let store = open_global_ok(&env.db_path("global"));
    for id in [
        "run:r1:confirm:archive",
        "run:r1:ask:tool-A",
        "run:r1:finished",
        "run:r2:confirm:dev-design",
    ] {
        store
            .publish_notification(&notification_event(id, 1))
            .expect("落库应成功");
    }
    store
        .publish_notification(&notification_feedback("uuid-1", 2))
        .expect("落库应成功");

    store.retire_run_notifications("r1").expect("清理应成功");

    assert!(notification_row(&store, "run:r1:confirm:archive")
        .read_at
        .is_some());
    assert!(notification_row(&store, "run:r1:ask:tool-A")
        .read_at
        .is_some());
    assert_eq!(notification_row(&store, "run:r1:finished").read_at, None);
    assert_eq!(
        notification_row(&store, "run:r2:confirm:dev-design").read_at,
        None
    );
    assert_eq!(notification_row(&store, "uuid-1").read_at, None);
}

/// 边界：miss 即零写入（幂等）、空 `run_id` 零匹配、前缀碰撞 `r1` / `r10` 互不误伤。
#[test]
fn retire_run_notifications边界形态与前缀碰撞() {
    let env = Env::new("notification-retire-edges");
    let store = open_global_ok(&env.db_path("global"));
    for id in ["run:r1:confirm:archive", "run:r10:confirm:archive"] {
        store
            .publish_notification(&notification_event(id, 1))
            .expect("落库应成功");
    }

    store
        .retire_run_notifications("run-missing")
        .expect("miss 应成功");
    assert_eq!(
        store.unread_notification_count().expect("计数应成功"),
        2,
        "miss 即无操作"
    );

    store
        .retire_run_notifications("")
        .expect("空 run_id 应成功");
    assert_eq!(
        store.unread_notification_count().expect("计数应成功"),
        2,
        "空 run_id 不误伤全部行"
    );

    store.retire_run_notifications("r1").expect("清理应成功");
    assert!(
        notification_row(&store, "run:r1:confirm:archive")
            .read_at
            .is_some(),
        "前缀含尾冒号：只命中 r1"
    );
    assert_eq!(
        notification_row(&store, "run:r10:confirm:archive").read_at,
        None,
        "r10 不被误伤"
    );
}

/// 组合：事件轨写入 → 列表与计数同源一致（标记一条后未读跟随）。
#[test]
fn 通知列表与未读计数同源一致() {
    let env = Env::new("notification-consistency");
    let store = open_global_ok(&env.db_path("global"));
    for index in 0..3 {
        store
            .publish_notification(&notification_event(
                &format!("run:r{index}:finished"),
                index,
            ))
            .expect("落库应成功");
    }

    let page = store.list_notifications(0, 10).expect("列表应成功");
    assert_eq!(page.total, 3);
    assert_eq!(store.unread_notification_count().expect("计数应成功"), 3);

    store
        .mark_notifications_read(&["run:r0:finished".to_owned()])
        .expect("置已读应成功");
    assert_eq!(store.unread_notification_count().expect("计数应成功"), 2);
    assert_eq!(
        store.list_notifications(0, 10).expect("列表应成功").total,
        3,
        "标记已读不改列表行集"
    );
}

// ---------------------------------------------------------------------------
// session-preamble-snapshot：会话系统提示词快照的写一次 / 主键直查 / 装配面
// ---------------------------------------------------------------------------

/// 现刻毫秒（落库侧时钟的包夹判据用）。
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("系统时钟早于 UNIX 纪元")
        .as_millis() as i64
}

#[test]
fn stamp_session_preamble首次写入返回true且回读逐字与时刻包夹() {
    let env = Env::new("preamble-stamp");
    let store = open_workspace_ok(&env.db_path("ws"));
    let body = "知识\n\n<agent_md path=\"/ws/AGENT.md\">\n约定\n</agent_md>\n\n指引";
    let before = now_ms();
    assert!(
        store
            .stamp_session_preamble("ses-p", body)
            .expect("首次拍存应成功"),
        "首次写入返回 Ok(true)"
    );
    let after = now_ms();

    let record = store
        .find_session_preamble("ses-p")
        .expect("回读应成功")
        .expect("行在场");
    assert_eq!(record.session_id, "ses-p", "主键逐字段");
    assert_eq!(record.content, body, "正文逐字");
    assert!(
        record.saved_at >= before && record.saved_at <= after,
        "saved_at 由落库侧时钟取（store 侧包夹），实际 {} 不在 [{before}, {after}]",
        record.saved_at
    );
}

#[test]
fn stamp_session_preamble二次写入返回false且内容与时刻均不变() {
    let env = Env::new("preamble-idempotent");
    let store = open_workspace_ok(&env.db_path("ws"));
    let first_body = "首次正文";
    assert!(store.stamp_session_preamble("ses-p", first_body).unwrap());
    let first = store.find_session_preamble("ses-p").unwrap().unwrap();

    for (label, body) in [("同内容", first_body), ("异内容", "改写后的正文")] {
        assert!(
            !store.stamp_session_preamble("ses-p", body).unwrap(),
            "二次拍存（{label}）返回 Ok(false)"
        );
        let after = store.find_session_preamble("ses-p").unwrap().unwrap();
        assert_eq!(after, first, "写一次冻结（{label}）：整行零变化");
    }

    // 无更新 / 重置语义：内容与时刻均锚在首次
    assert_eq!(first.content, first_body);
    assert!(first.saved_at > 0);
}

#[test]
fn stamp_session_preamble维度错配user维度store返回err且不产行() {
    let env = Env::new("preamble-dimension");
    let global = open_global_ok(&env.db_path("global"));
    let result = global.stamp_session_preamble("ses-dim", "正文");
    assert!(
        result.is_err(),
        "user 维度库无该 workspace 模型 ⇒ 显式 Err（不静默成功），实际: {result:?}"
    );
    match result {
        Err(StoreError::Db(message)) => {
            assert!(!message.is_empty(), "错误串携库层语境: {message}")
        }
        other => panic!("应为 StoreError::Db 变体，实际: {other:?}"),
    }

    // 同一库上读面同样 Err（跨维度不可达，双向一致）
    assert!(
        global.find_session_preamble("ses-dim").is_err(),
        "user 维度库读面亦 Err"
    );
}

#[test]
fn stamp_session_preamble空串与超长正文两形态落库均不被截断() {
    let env = Env::new("preamble-boundary");
    let store = open_workspace_ok(&env.db_path("ws"));

    assert!(store.stamp_session_preamble("ses-empty", "").unwrap());
    let empty = store.find_session_preamble("ses-empty").unwrap().unwrap();
    assert_eq!(empty.content, "", "快照成立但无正文（空串）");

    let long = "中".repeat(20000);
    assert!(store.stamp_session_preamble("ses-long", &long).unwrap());
    let stored = store.find_session_preamble("ses-long").unwrap().unwrap();
    assert_eq!(stored.content.chars().count(), 20000, "长度守恒");
    assert_eq!(stored.content, long, "无 32KB 二次截断（截断只在读取侧）");
}

#[test]
fn stamp_session_preamble三次连调仅首次生效且跨库重开行仍在() {
    let env = Env::new("preamble-reopen");
    let path = env.db_path("ws");
    {
        let store = open_workspace_ok(&path);
        assert!(store
            .stamp_session_preamble("ses-reopen", "冻结体")
            .unwrap());
        assert!(!store
            .stamp_session_preamble("ses-reopen", "冻结体")
            .unwrap());
        assert!(!store
            .stamp_session_preamble("ses-reopen", "另一体")
            .unwrap());
        let record = store.find_session_preamble("ses-reopen").unwrap().unwrap();
        assert_eq!(record.content, "冻结体", "首写即定稿");
    }
    // 跨库重开（与会话同落一个 workspace 库文件）：行仍在且逐字
    let reopened = open_workspace_ok(&path);
    let record = reopened
        .find_session_preamble("ses-reopen")
        .expect("重开回读应成功")
        .expect("行仍在");
    assert_eq!(record.content, "冻结体", "跨库重开逐字保真");
    assert!(record.saved_at > 0);
}

#[test]
fn find_session_preamble命中三字段与未命中三形态() {
    let env = Env::new("preamble-find");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-hit");
    store
        .stamp_session_preamble("ses-hit", "命中正文")
        .expect("拍存应成功");

    let record = store
        .find_session_preamble("ses-hit")
        .expect("命中应成功")
        .expect("Some(record)");
    assert_eq!(record.session_id, "ses-hit");
    assert_eq!(record.content, "命中正文");
    assert!(record.saved_at > 0, "saved_at 为正毫秒值");

    // 未 stamp 的 id（会话在场）：行缺席即未快照
    assert_eq!(
        store.find_session_preamble("ses-other").unwrap(),
        None,
        "未 stamp 的 id → Ok(None)"
    );
    // 空串 id：不 panic
    assert_eq!(
        store.find_session_preamble("").unwrap(),
        None,
        "空串 id → Ok(None)"
    );
    // 空库
    let empty_store = open_workspace_ok(&env.db_path("ws-empty"));
    assert_eq!(
        empty_store.find_session_preamble("ses-any").unwrap(),
        None,
        "空库 → Ok(None)"
    );
    // 超长 session_id（1100 char）：主键不校验形态
    let long_id = "长".repeat(1100);
    assert_eq!(
        store.find_session_preamble(&long_id).unwrap(),
        None,
        "超长主键 → Ok(None)（形态零校验）"
    );
    assert!(store.stamp_session_preamble(&long_id, "长键正文").unwrap());
    assert_eq!(
        store
            .find_session_preamble(&long_id)
            .unwrap()
            .unwrap()
            .content,
        "长键正文",
        "超长主键亦可落库回读"
    );
}

#[test]
fn find_session_summary有快照时携preamble且其余聚合面全等() {
    let env = Env::new("summary-preamble");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-p");
    store
        .append_session_events("ses-p", &[stamped(0, turn_done_kind(false))])
        .expect("append 应成功");
    let turn = store
        .begin_agent_turn("ses-p", 1727000000000)
        .expect("begin 应成功");
    store
        .finish_agent_turn(
            turn.id,
            &finish_shell(
                turn.id,
                AgentRunStatus::Completed,
                Some(1727000004000),
                Some(1),
                Some(4000),
                None,
            ),
        )
        .expect("finish 应成功");
    store
        .stamp_session_preamble("ses-p", "装配快照正文")
        .expect("拍存应成功");

    let found = store
        .find_session_summary("ses-p")
        .expect("单查应成功")
        .expect("在场");
    let preamble = found.preamble.clone().expect("单查路径应填快照面");
    assert_eq!(preamble.content, "装配快照正文", "正文逐字");
    assert_eq!(
        preamble.saved_at,
        store
            .find_session_preamble("ses-p")
            .unwrap()
            .unwrap()
            .saved_at,
        "时刻与库行同源"
    );
    assert_eq!(found.stats.turn_count, 1, "快照步骤不改其余面");
    assert_eq!(found.stats.input_tokens, Some(10));
    assert_eq!(found.turns.len(), 1);
    assert_eq!(found.row.id, "ses-p");
}

#[test]
fn find_session_summary无快照行时preamble为none不伪造空正文() {
    let env = Env::new("summary-no-preamble");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-bare");

    let found = store
        .find_session_summary("ses-bare")
        .expect("单查应成功")
        .expect("在场");
    assert_eq!(
        found.preamble, None,
        "存量会话形态（行缺席）→ None，MUST NOT 以空正文伪造"
    );
    assert_eq!(
        store.find_session_summary("").unwrap(),
        None,
        "空 id → Ok(None)（快照读不改变分层语义）"
    );
}

#[test]
fn find_session_summary有快照但会话已移除时返回none不虚构会话() {
    let env = Env::new("summary-orphan");
    let store = open_workspace_ok(&env.db_path("ws"));
    store
        .stamp_session_preamble("ses-orphan", "孤儿快照")
        .expect("拍存应成功");
    assert_eq!(
        store.find_session_summary("ses-orphan").unwrap(),
        None,
        "仅快照行在而会话缺席 → Ok(None)"
    );
}

#[test]
fn 清单路径preamble恒none且快照体量不膨胀清单() {
    let env = Env::new("list-preamble");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-list-a");
    seed_session(&store, "ses-list-b");
    store
        .stamp_session_preamble("ses-list-a", "清单不应携带的正文")
        .expect("拍存应成功");

    let listed = store.list_sessions(None, None).expect("清单应成功");
    assert_eq!(listed.len(), 2);
    assert!(
        listed.iter().all(|summary| summary.preamble.is_none()),
        "四项清单同源（list_sessions）恒 None"
    );
    let paged = store
        .list_sessions_page(None, None, 0, 20)
        .expect("分页清单应成功");
    assert!(
        paged
            .sessions
            .iter()
            .all(|summary| summary.preamble.is_none()),
        "分页清单同源恒 None"
    );

    // 体量放大面：37KB 级正文落库后清单项仍 None
    store
        .stamp_session_preamble("ses-list-b", &"中".repeat(12300))
        .expect("拍存应成功");
    let listed = store.list_sessions(None, None).expect("清单应成功");
    assert!(
        listed.iter().all(|summary| summary.preamble.is_none()),
        "快照体量不进入清单载荷"
    );
    let serialized = serde_json::to_string(&listed).expect("清单可序列化");
    assert_eq!(
        serialized.matches("\"preamble\":null").count(),
        listed.len(),
        "清单 JSON 每项 preamble 均为 null，体积不随快照膨胀（{} 字节）",
        serialized.len()
    );
}

/// 源码自证（边界）：「不读」而非「读了不给」——`fn query_sessions` 函数体内零
/// 快照读调用，且 `assemble_summary` 第四实参为 `None`；对照
/// `fn find_session_summary` 函数体内 `find_session_preamble` 恰一处。
#[test]
fn 清单路径源码自证_query_sessions零快照读而单查恰一处() {
    let own = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/store.rs"),
    )
    .expect("读取 store.rs");

    let body_of = |signature: &str| {
        let start = own
            .find(signature)
            .unwrap_or_else(|| panic!("{signature} 定义在场"));
        let rest = &own[start..];
        let end = rest.find("\n    }\n").expect("函数体收口");
        &rest[..end]
    };

    let query_body = body_of("fn query_sessions(");
    assert!(
        !query_body.contains("find_session_preamble"),
        "清单路径 MUST NOT 调用快照读"
    );
    assert!(
        !query_body.contains("SessionPreambleRecord"),
        "清单路径 MUST NOT 触碰快照模型"
    );
    assert!(
        query_body.contains("assemble_summary(session, turns, events, None)"),
        "装配第四实参为 None（结构判据）"
    );

    let find_body = body_of("pub fn find_session_summary(");
    assert_eq!(
        find_body.matches("find_session_preamble").count(),
        1,
        "单查路径快照读恰一处"
    );
}

#[test]
fn find_session_summary与清单面等值两形态_none全等与some仅快照位不同() {
    let env = Env::new("summary-equality");
    let store = open_workspace_ok(&env.db_path("ws"));
    seed_session(&store, "ses-eq");

    // 形态一：无快照行 → 两面逐字段全等（preamble 双 None）
    let found = store.find_session_summary("ses-eq").unwrap().unwrap();
    let listed = store
        .list_sessions(None, None)
        .unwrap()
        .into_iter()
        .find(|summary| summary.row.id == "ses-eq")
        .expect("清单面在场");
    assert_eq!(found, listed, "无快照行时两面逐字段全等");

    // 形态二：有快照行 → 除 preamble 外全等，单查 Some / 清单 None
    store
        .stamp_session_preamble("ses-eq", "等值判据正文")
        .expect("拍存应成功");
    let found = store.find_session_summary("ses-eq").unwrap().unwrap();
    let listed = store
        .list_sessions(None, None)
        .unwrap()
        .into_iter()
        .find(|summary| summary.row.id == "ses-eq")
        .expect("清单面在场");
    assert!(found.preamble.is_some(), "单查填快照面");
    assert!(listed.preamble.is_none(), "清单恒 None");
    assert_eq!(found.row, listed.row, "会话记录逐字段全等");
    assert_eq!(found.stats, listed.stats, "统计逐字段全等");
    assert_eq!(found.turns, listed.turns, "轮行逐字段全等");
    // 置 None 只作用于副本：同一装配代码下两面除 preamble 外逐字段等价
    let mut trimmed = found.clone();
    trimmed.preamble = None;
    assert_eq!(trimmed, listed, "除 preamble 外两面等价（同一装配代码）");
    assert!(
        found.preamble.is_some(),
        "副本置空不回写 found（单查仍携快照面）"
    );
}

// ---------------------------------------------------------------------------
// 退出显式关库：redb Drop 写 allocator state + 清恢复标记；Closed 面与幂等
// ---------------------------------------------------------------------------

/// redb 文件头 god byte 的两个标志位（第 9 字节）：恢复标记与两阶段提交位。
const RECOVERY_REQUIRED_BIT: u8 = 0x02;
const TWO_PHASE_COMMIT_BIT: u8 = 0x04;

/// 关闭后读 db 文件头（redb 运行期对文件持强制锁——MUST 在 close/drop 之后读）。
fn god_byte(path: &Path) -> u8 {
    let bytes = fs::read(path).expect("读取 db 文件失败");
    assert!(bytes.len() > 9, "db 文件头长度不足");
    bytes[9]
}

/// 关库写入快修标记：恢复标记清除、两阶段提交位置位；外部 Arc 持有不阻止
/// 关库（closed 后操作返回 Closed）；幂等；重开数据完整。
#[test]
fn close_清除恢复标记并写allocator状态_重开数据完整() {
    let env = Env::new("close-header");
    let path = env.db_path("ws");
    let store = Arc::new(open_workspace_ok(&path));
    create_change_ok(store.as_ref(), "close-me", 1000);

    let peek = Arc::clone(&store);
    store.close();
    assert!(
        matches!(peek.list_change_records(), Err(StoreError::Closed)),
        "外部 Arc 持有不阻止关库；关闭后操作返回 Closed"
    );
    store.close(); // 幂等：二次 close 零副作用
    drop(peek);
    drop(store);

    let god = god_byte(&path);
    assert_eq!(
        god & RECOVERY_REQUIRED_BIT,
        0,
        "关闭后 recovery_required 应被清除（下次打开不走修复扫描）"
    );
    assert_eq!(
        god & TWO_PHASE_COMMIT_BIT,
        TWO_PHASE_COMMIT_BIT,
        "关闭应做 quick-repair commit（allocator state 落盘）"
    );

    let reopened = open_workspace_ok(&path);
    assert!(
        reopened
            .find_change_record("close-me")
            .expect("重开读档应成功")
            .is_some(),
        "关库后重开数据完整"
    );
}

/// close_all：两级库全部关闭；closed 闸阻断 for_root 再开新库；幂等。
#[test]
fn close_all_关闭全局与缓存workspace_且不再开新库() {
    let env = StoresEnv::new("close-all");
    let stores = env.open();
    let root = env.root_of("ws-a");
    let workspace = stores.for_root(&root).expect("预开 workspace 库失败");
    let global = stores.global_shared();

    stores.close_all();
    assert!(
        matches!(stores.global().list_workspaces(), Err(StoreError::Closed)),
        "全局库应已关闭"
    );
    assert!(
        matches!(global.list_workspaces(), Err(StoreError::Closed)),
        "全局库外部 Arc 持有不阻止关闭"
    );
    assert!(
        matches!(workspace.list_change_records(), Err(StoreError::Closed)),
        "已缓存 workspace 库应已关闭"
    );
    assert!(
        matches!(stores.for_root(&root), Err(StoreError::Closed)),
        "关库后 for_root 不应再开新库"
    );
    stores.close_all(); // 幂等
}

// ---------------------------------------------------------------------------
// notify-wps-collab：通知渠道配置域（`get_notification_channel` /
// `save_notification_channel`；user 维度全局库、单行单键、零业务校验）
// ---------------------------------------------------------------------------

/// 边界：空全局库 `get_notification_channel()` 返回 `Ok(None)`（不报错）。
#[test]
fn get_notification_channel空全局库返回None() {
    let env = Env::new("channel-empty");
    let global = open_global_ok(&env.db_path("global"));

    assert_eq!(
        global.get_notification_channel().expect("读面应成功"),
        None,
        "未配置 ⇒ Ok(None)（不报错、不补默认行）"
    );
    assert_eq!(
        global
            .scan("notification_channel", 0, 10)
            .expect("scan 应成功")
            .total,
        0,
        "读面不写库（仍零行）"
    );
}

/// 正向：`save_notification_channel()` → `get_notification_channel()` 闭环逐字段相等。
#[test]
fn save_notification_channel与get闭环逐字段相等() {
    let env = Env::new("channel-roundtrip");
    let global = open_global_ok(&env.db_path("global"));
    let record = crate::NotificationChannelRecord {
        enabled: true,
        receiver_id: "open-1".to_owned(),
        receiver_name: Some("张三".to_owned()),
        updated_at: 1_727_000_000_000,
        ..crate::NotificationChannelRecord::default_wps()
    };

    let saved = global
        .save_notification_channel(record.clone())
        .expect("保存应成功");
    assert_eq!(saved, record, "返回落库记录逐字段相等");

    let loaded = global
        .get_notification_channel()
        .expect("读取应成功")
        .expect("已配置应有行");
    assert_eq!(loaded, record, "get 得到同一记录");
}

/// 边界：同 id 连续 save 两次——库中仍 1 行、后值覆盖前值；store 不做业务校验
///（`enabled = true` + `receiver_id = ""` 照常落库）。
#[test]
fn save_notification_channel主键upsert单行覆盖且不做业务校验() {
    let env = Env::new("channel-upsert");
    let global = open_global_ok(&env.db_path("global"));

    let first = crate::NotificationChannelRecord {
        enabled: false,
        receiver_id: "open-1".to_owned(),
        receiver_name: Some("张三".to_owned()),
        updated_at: 100,
        ..crate::NotificationChannelRecord::default_wps()
    };
    global
        .save_notification_channel(first)
        .expect("第一次保存应成功");

    // 业务非法形态（启用但接收人空）由命令层校验，store 只做主键 upsert
    let second = crate::NotificationChannelRecord {
        enabled: true,
        receiver_id: String::new(),
        receiver_name: None,
        updated_at: 200,
        ..crate::NotificationChannelRecord::default_wps()
    };
    let saved = global
        .save_notification_channel(second.clone())
        .expect("第二次保存应成功（store 不做业务校验）");

    assert_eq!(saved, second);
    let page = global
        .scan("notification_channel", 0, 10)
        .expect("scan 应成功");
    assert_eq!(page.total, 1, "同 id 仍单行（主键 upsert）");
    let loaded = global
        .get_notification_channel()
        .expect("读取应成功")
        .expect("已配置应有行");
    assert_eq!(loaded, second, "后值覆盖前值");
}

/// 异常：维度隔离——workspace 库实例上两方法均 `Err(StoreError::Db)`；workspace 库
/// 零 `notification_channel` 行，MUST NOT 静默写入或跨库委派。
#[test]
fn 通知渠道配置维度隔离_workspace库实例两方法均Db错误() {
    let env = Env::new("channel-dimension");
    let workspace = open_workspace_ok(&env.db_path("workspace"));

    let read_error = workspace
        .get_notification_channel()
        .expect_err("workspace 库读应 Err");
    assert!(
        matches!(read_error, StoreError::Db(_)),
        "跨维度读应 StoreError::Db，实际: {read_error:?}"
    );

    let write_error = workspace
        .save_notification_channel(crate::NotificationChannelRecord::default_wps())
        .expect_err("workspace 库写应 Err");
    assert!(
        matches!(write_error, StoreError::Db(_)),
        "跨维度写应 StoreError::Db，实际: {write_error:?}"
    );

    assert!(
        !workspace
            .list_models()
            .expect("list_models 应成功")
            .iter()
            .any(|model| model.name == "notification_channel"),
        "workspace 库模型清单零 notification_channel"
    );
}

/// 边界：store 只做主键 upsert——空 `id` / 非默认主键 `id = "other"` / 空
/// `receiver_type` 照常落库，且非默认主键不影响 `wpsCollaboration` 行读取。
#[test]
fn save_notification_channel空入参与非默认主键照常落库() {
    let env = Env::new("channel-edges");
    let global = open_global_ok(&env.db_path("global"));

    let default_row = crate::NotificationChannelRecord {
        enabled: true,
        receiver_id: "open-1".to_owned(),
        updated_at: 1,
        ..crate::NotificationChannelRecord::default_wps()
    };
    global
        .save_notification_channel(default_row.clone())
        .expect("默认主键保存应成功");

    // 非默认主键：照常落库、不影响 wpsCollaboration 行读取
    let other = crate::NotificationChannelRecord {
        id: "other".to_owned(),
        kind: "wpsCollaboration".to_owned(),
        ..crate::NotificationChannelRecord::default_wps()
    };
    global
        .save_notification_channel(other.clone())
        .expect("非默认主键保存应成功");
    assert_eq!(
        global
            .get_notification_channel()
            .expect("读取应成功")
            .expect("默认主键行仍在"),
        default_row,
        "非默认主键不影响 wpsCollaboration 行读取"
    );
    assert_eq!(
        global
            .scan("notification_channel", 0, 10)
            .expect("scan 应成功")
            .total,
        2,
        "两行共存（主键各自独立）"
    );

    // 空 id：照常落库（不校验业务）
    let empty_id = crate::NotificationChannelRecord {
        id: String::new(),
        ..crate::NotificationChannelRecord::default_wps()
    };
    global
        .save_notification_channel(empty_id.clone())
        .expect("空主键保存应成功");
    let page = global
        .scan("notification_channel", 0, 10)
        .expect("scan 应成功");
    assert!(
        page.records
            .iter()
            .any(|record| record.key == serde_json::json!("")),
        "空 id 行照常落库"
    );

    // 空 receiver_type：照常落库
    let empty_type = crate::NotificationChannelRecord {
        id: "no-type".to_owned(),
        receiver_type: String::new(),
        ..crate::NotificationChannelRecord::default_wps()
    };
    let saved = global
        .save_notification_channel(empty_type.clone())
        .expect("空 receiver_type 保存应成功");
    assert_eq!(saved, empty_type);
}
