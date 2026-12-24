//! `write::archive` 的单元测试（test-design「archive.rs ->
//! archive_test.rs」节）：归档双写（D6）按 change **id** 寻址——db 建档校验
//! 先于一切变更 → 目录改名（active → archive 树 `YYYY-MM-DD-<name>`，目标已
//! 存在先查拒绝）→ db 翻转（status=archived + archived_at）；磁盘面目录名 /
//! 定位判定恒由 `record.name` 供给（id → 记录 → name 分辨率单点），记录
//! `id` / `name` 双不变；续半边重试仅补 db 翻转不重复改名（含已翻转幂等）；
//! 未建档 id 显式拒绝（零 fs 零 db 变更）；翻转失败呈现半完成态（目录已改名
//! 事实由读侧呈现，重试路径可达）；双树同名 active 精确名优先。
//!
//! Mock策略（test-design 本节 Mock 表）：db 半边以进程内假件实现
//! [`ChangeStateStore`]（可编程 `set_archived` Err / 调用计数与 id 捕获；真实
//! tempfile Store 组合行收 tests/corpus_golden_test.rs 集成面——workflow 自环
//! dev-dep 在 lib-test 与普通 lib 双工件下类型不统一，见变更报告）；文件系统
//! 真实 tempdir Layout（active / archive 树真实改名，不经 mock）。id 与 name
//! 字面量各异：一切寻址断言以 id 为键，磁盘 / branch 面断言以 name 为值。

use std::fs;
use std::path::Path;
use std::sync::Mutex;

use foundation::layout::{resolve, Layout};

use super::archive::{archive, stage_change_dir, ArchiveOutcome};
use crate::state::{
    BacktrackCommand, ChangeStateRecord, ChangeStateStore, ChangeStatus, PhaseLogCommand,
    PhaseStateRecord, RunEdgeStateRecord, RunFinishCommand, RunNodeStateRecord, RunStartCommand,
    RunStateRecord, StepCommand, StepStateRecord, StoreFault,
};

/// 身份锚字面量（归档入参——一切寻址以 id 为准）。
const CHANGE_ID: &str = "0198f7a0-0000-7000-8000-0000000000d1";
/// change 名（磁盘目录名 / branch 名供给值——裸名，非身份键）。
const CHANGE_NAME: &str = "seed-change";
/// 库内不存在的 id（未建档拒绝面）。
const UNKNOWN_ID: &str = "0198f7a0-0000-7000-8000-0000000000ff";

/// 确定性时间戳基（UTC unix millis）。
const T0: i64 = 1_727_000_000_000;

// ---------------------------------------------------------------------------
// 装置：真实 tempdir workspace 树 + 进程内假件 store
// ---------------------------------------------------------------------------

struct Env {
    root: std::path::PathBuf,
    store: ArchiveStore,
    layout: Layout,
}

impl Env {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "workflow-archive-test-{}-{}",
            std::process::id(),
            tag
        ));
        let _ = fs::remove_dir_all(&root);
        let layout = resolve(&root);
        // archive 树在场（fs::rename 不建目标父目录；真实 workspace 归档树常在）
        fs::create_dir_all(&layout.archive_root).expect("预置 archive 树失败");
        Self {
            root,
            store: ArchiveStore::active(),
            layout,
        }
    }

    fn make_active_dir(&self, name: &str) {
        let dir = self.layout.changes_root.join(name);
        fs::create_dir_all(&dir).expect("预置 active 目录失败");
        fs::write(dir.join("proposal.md"), "# 提案").expect("预置产物失败");
    }

    fn make_archive_dir(&self, dir_name: &str) {
        let dir = self.layout.archive_root.join(dir_name);
        fs::create_dir_all(&dir).expect("预置 archive 目录失败");
        fs::write(dir.join("proposal.md"), "# 归档").expect("预置产物失败");
    }

    fn archive(&self, id: &str) -> Result<ArchiveOutcome, String> {
        archive(&self.layout, &self.store, id)
    }

    /// archive 树中后缀恰为 `<name>` 的目录名集合（目标改名断言的观察面）。
    fn archive_dirs_suffixed(&self, name: &str) -> Vec<String> {
        dir_names(&self.layout.archive_root)
            .into_iter()
            .filter(|dir_name| dir_name.ends_with(&format!("-{name}")))
            .collect()
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn dir_names(root: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

/// 当前 UTC 日历日期 `YYYY-MM-DD`（目标改名前缀的「当日」界用）。
fn utc_date_today() -> String {
    let now = time::OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}",
        now.year(),
        u8::from(now.month()),
        now.day()
    )
}

// ---------------------------------------------------------------------------
// 假件 store：get_change / set_archived（可编程故障 + 调用计数，成功路径
// 镜像真件翻转语义）。
// ---------------------------------------------------------------------------

struct ArchiveStore {
    record: Mutex<Option<ChangeStateRecord>>,
    set_calls: Mutex<Vec<(String, i64)>>,
    set_fault: Mutex<Option<StoreFault>>,
}

impl ArchiveStore {
    fn active() -> Self {
        Self {
            record: Mutex::new(Some(Self::active_record())),
            set_calls: Mutex::new(Vec::new()),
            set_fault: Mutex::new(None),
        }
    }

    fn archived() -> Self {
        let mut record = Self::active_record();
        record.status = ChangeStatus::Archived;
        record.archived_at = Some(T0);
        Self {
            record: Mutex::new(Some(record)),
            set_calls: Mutex::new(Vec::new()),
            set_fault: Mutex::new(None),
        }
    }

    fn active_record() -> ChangeStateRecord {
        ChangeStateRecord {
            id: CHANGE_ID.to_owned(),
            name: CHANGE_NAME.to_owned(),
            title: CHANGE_NAME.to_owned(),
            workflow_type: "requirement".to_owned(),
            created_at: T0,
            status: ChangeStatus::Active,
            archived_at: None,
            active_phase: None,
            worktree: None,
            exec_root: None,
            base_commit: None,
        }
    }

    /// 带 worktree 执行锚的建档形态（worktree change 的 merge 前 / 后各用例
    /// 共用；base_commit 随行占位——映射面断言归 store 域测试）。
    fn active_with_worktree(worktree: &Path) -> Self {
        let mut record = Self::active_record();
        record.worktree = Some(worktree.to_string_lossy().into_owned());
        record.base_commit = Some("0000000000000000000000000000000000000001".to_owned());
        Self {
            record: Mutex::new(Some(record)),
            set_calls: Mutex::new(Vec::new()),
            set_fault: Mutex::new(None),
        }
    }

    /// 带 worktree + 执行根双列的建档形态（子目录 workspace：执行根为 host
    /// 内的一段子目录；`None` = 与 worktree 同值）。
    fn active_with_roots(worktree: &Path, exec_root: Option<&Path>) -> Self {
        let store = Self::active_with_worktree(worktree);
        store
            .record
            .lock()
            .expect("记录锁不可中毒")
            .as_mut()
            .expect("建档记录应在场")
            .exec_root = exec_root.map(|path| path.to_string_lossy().into_owned());
        store
    }

    /// 无建档形态（get_change → None）。
    fn missing() -> Self {
        Self {
            record: Mutex::new(None),
            set_calls: Mutex::new(Vec::new()),
            set_fault: Mutex::new(None),
        }
    }

    /// 注入 set_archived 故障（翻转失败行）。
    fn inject_set_fault(&self, fault: StoreFault) {
        *self.set_fault.lock().expect("故障锁不可中毒") = Some(fault);
    }

    fn set_call_count(&self) -> usize {
        self.set_calls.lock().expect("调用锁不可中毒").len()
    }

    /// 翻转调用捕获的 id 序列（翻转按 id 下发断言面）。
    fn set_ids(&self) -> Vec<String> {
        self.set_calls
            .lock()
            .expect("调用锁不可中毒")
            .iter()
            .map(|(id, _)| id.clone())
            .collect()
    }

    fn record(&self) -> ChangeStateRecord {
        self.record
            .lock()
            .expect("记录锁不可中毒")
            .clone()
            .expect("建档记录应在场")
    }
}

impl ChangeStateStore for ArchiveStore {
    fn get_change(&self, id: &str) -> Result<Option<ChangeStateRecord>, StoreFault> {
        Ok(self
            .record
            .lock()
            .expect("记录锁不可中毒")
            .clone()
            .filter(|record| record.id == id))
    }

    fn list_change_records(&self) -> Result<Vec<ChangeStateRecord>, StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn list_phase_records(&self, _change: &str) -> Result<Vec<PhaseStateRecord>, StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn list_steps(
        &self,
        _change_id: &str,
        _run_id: Option<&str>,
    ) -> Result<Vec<StepStateRecord>, StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn create_change_record(&self, _record: ChangeStateRecord) -> Result<(), StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn delete_change_record(&self, _id: &str) -> Result<bool, StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn delete_change_cascade(&self, _id: &str) -> Result<bool, StoreFault> {
        Ok(false)
    }

    fn start_phase(
        &self,
        _change_id: &str,
        _phase: &str,
        _now: i64,
    ) -> Result<crate::state::PhaseStartState, StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn log_phase(&self, _command: &PhaseLogCommand) -> Result<u32, StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn apply_backtrack(&self, _command: &BacktrackCommand) -> Result<(), StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn amend_decision_session(
        &self,
        _change_id: &str,
        _phase: &str,
        _session_id: &str,
    ) -> Result<(), StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn set_archived(&self, id: &str, archived_at: i64) -> Result<(), StoreFault> {
        self.set_calls
            .lock()
            .expect("调用锁不可中毒")
            .push((id.to_owned(), archived_at));
        if let Some(fault) = self.set_fault.lock().expect("故障锁不可中毒").clone() {
            return Err(fault);
        }
        let mut record = self.record.lock().expect("记录锁不可中毒");
        let record = record.as_mut().expect("建档记录应在场");
        record.status = ChangeStatus::Archived;
        record.archived_at = Some(archived_at);
        record.worktree = None;
        record.exec_root = None;
        Ok(())
    }

    fn append_step(&self, _command: &StepCommand) -> Result<(), StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn list_runs(&self, _change: &str) -> Result<Vec<RunStateRecord>, StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn list_run_nodes(&self, _run_id: &str) -> Result<Vec<RunNodeStateRecord>, StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn list_run_edges(&self, _run_id: &str) -> Result<Vec<RunEdgeStateRecord>, StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn run_start(&self, _command: &RunStartCommand) -> Result<(), StoreFault> {
        unimplemented!("本用例不可达")
    }

    fn run_finish(&self, _command: &RunFinishCommand) -> Result<(), StoreFault> {
        unimplemented!("本用例不可达")
    }
}

// ---------------------------------------------------------------------------
// 正向：双写成功 / 续半边重试（D6）
// ---------------------------------------------------------------------------

/// 建档（携 id）+ 磁盘目录在场 → `archive(layout, store, id)`：目录改名入
/// archive 树（日期前缀）+ db status=archived / archived_at 落库；记录 id /
/// name 双不变（磁盘面名字自记录供给）；ArchiveOutcome.archived_date 为 UTC
/// 当日。
#[test]
fn 双写成功按id_目录改名入archive树且db翻转() {
    let env = Env::new("dual-write");
    env.make_active_dir(CHANGE_NAME);
    let before = utc_date_today();

    let outcome = env.archive(CHANGE_ID).expect("归档应成功");

    let after = utc_date_today();
    assert_eq!(outcome.name, CHANGE_NAME, "出线 name 自记录供给（裸名）");
    assert!(
        outcome.archived_date == before || outcome.archived_date == after,
        "archived_date 为 UTC 当日，实际: {}",
        outcome.archived_date
    );

    // fs 半边：active 目录消失、archive 树出现 `YYYY-MM-DD-<name>` 目录
    assert!(
        !env.layout.changes_root.join(CHANGE_NAME).exists(),
        "active 树源目录已被改名挪走"
    );
    let archived_dirs = env.archive_dirs_suffixed(CHANGE_NAME);
    assert_eq!(archived_dirs.len(), 1, "archive 树恰一个后缀命中目录");
    assert!(
        archived_dirs[0] == format!("{before}-{CHANGE_NAME}")
            || archived_dirs[0] == format!("{after}-{CHANGE_NAME}"),
        "目标目录名带当日日期前缀（name 供给），实际: {}",
        archived_dirs[0]
    );

    // db 半边：status 翻转 + archived_at 在场 + id / name 双不变
    let record = env.store.record();
    assert_eq!(record.status, ChangeStatus::Archived);
    assert!(record.archived_at.is_some(), "archived_at 落库");
    assert_eq!(record.id, CHANGE_ID, "记录 id 不随目录改名变");
    assert_eq!(record.name, CHANGE_NAME, "记录 name 不随目录改名变");
    assert_eq!(
        env.store.set_ids(),
        vec![CHANGE_ID.to_owned()],
        "翻转按 id 下发（寻址恒以 id 为键）"
    );
    assert_eq!(env.store.set_call_count(), 1, "翻转恰一次");
}

/// 续半边重试（D6）：预置半完成态（目录已在 archive 树 + db 仍 active）→
/// 重试仅补 db 翻转，不重复改名（archive 树源目录不被二次挪动）；判定点
/// （前缀后缀匹配）施于记录供给的 name。
#[test]
fn 续半边重试_仅补db翻转不重复改名() {
    let env = Env::new("resume-half");
    let archived_name = "2026-10-06-seed-change";
    env.make_archive_dir(archived_name);

    let outcome = env.archive(CHANGE_ID).expect("续半边归档应成功");

    assert_eq!(outcome.name, CHANGE_NAME);
    assert_eq!(
        outcome.archived_date, "2026-10-06",
        "续半边命中带前缀目录时取前缀日期"
    );
    // archive 树源目录原位不动（不重复改名）
    assert!(
        env.layout.archive_root.join(archived_name).is_dir(),
        "archive 树源目录不被二次挪动"
    );
    assert_eq!(env.archive_dirs_suffixed(CHANGE_NAME).len(), 1);
    // db 半边补齐翻转（按 id 下发）
    let record = env.store.record();
    assert_eq!(record.status, ChangeStatus::Archived);
    assert!(record.archived_at.is_some());
    assert_eq!(record.id, CHANGE_ID, "记录 id 不变");
    assert_eq!(env.store.set_ids(), vec![CHANGE_ID.to_owned()]);
}

/// 续半边幂等：db 已 archived + archive 树命中 → Ok 且不再 set_archived
///（假件调用计数断言）。
#[test]
fn 已归档续半边幂等_不再翻转() {
    let env = Env::new("resume-idempotent");
    env.make_archive_dir("2026-10-06-seed-change");
    // 假件换为已翻转记录
    let store = ArchiveStore::archived();

    let outcome = archive(&env.layout, &store, CHANGE_ID).expect("幂等续半边应 Ok");

    assert_eq!(outcome.name, CHANGE_NAME);
    assert_eq!(outcome.archived_date, "2026-10-06");
    assert_eq!(store.set_call_count(), 0, "已翻转不再二次 set_archived");
}

// ---------------------------------------------------------------------------
// 异常：未建档 id 拒绝 / 目标冲突 / 翻转失败半完成态
// ---------------------------------------------------------------------------

/// 未知 id（库内无该 id 记录）→ 显式 `Err` 且零 fs 零 db 变更（拒绝先于一切
/// 变更——id 寻址 miss 面，不做任何磁盘目录解析回退）；错误文案呈现 id 语境。
#[test]
fn 未建档id拒绝_零fs零db变更且文案携id() {
    let env = Env::new("unknown-id");
    env.make_active_dir(CHANGE_NAME);

    let error = env.archive(UNKNOWN_ID).expect_err("未建档 id 应显式 Err");

    assert!(
        error.contains("未建档") && error.contains(UNKNOWN_ID),
        "Err 显式记因建档缺失（携 id 语境），实际: {error}"
    );
    assert!(
        !error.contains(CHANGE_NAME),
        "未建档拒绝面不落磁盘名感知（name 未解析），实际: {error}"
    );
    assert!(
        env.layout.changes_root.join(CHANGE_NAME).is_dir(),
        "零 fs 变更"
    );
    assert!(
        env.archive_dirs_suffixed(CHANGE_NAME).is_empty(),
        "archive 树零新增"
    );
    assert_eq!(env.store.set_call_count(), 0, "db 零变更（零翻转调用）");
    assert_eq!(
        env.store.record().status,
        ChangeStatus::Active,
        "记录零翻转"
    );
}

/// active / archive 两树目录均在场但 db 无记录（假件 missing）→ 显式 `Err`
/// 且零 fs 零 db 变更（存量 CLI 目录不可经桌面归档的显式面）。
#[test]
fn 无建档拒绝_零fs零db变更() {
    let env = Env::new("no-record");
    env.make_active_dir(CHANGE_NAME);
    // 假件换为无建档
    let store = ArchiveStore::missing();

    let error = archive(&env.layout, &store, CHANGE_ID).expect_err("无建档应 Err");

    assert!(
        error.contains("未建档") && error.contains(CHANGE_ID),
        "Err 显式记因建档缺失并携 id，实际: {error}"
    );
    assert!(
        env.layout.changes_root.join(CHANGE_NAME).is_dir(),
        "零 fs 变更"
    );
    assert!(
        env.archive_dirs_suffixed(CHANGE_NAME).is_empty(),
        "archive 树零新增"
    );
    assert_eq!(store.set_call_count(), 0, "db 零变更（零翻转调用）");
}

/// archive 树已存在 `YYYY-MM-DD-<name>` → 先查拒绝，db 零变更。
#[test]
fn 目标冲突先查拒绝_db零变更() {
    let env = Env::new("target-conflict");
    env.make_active_dir(CHANGE_NAME);
    let today = utc_date_today();
    env.make_archive_dir(&format!("{today}-{CHANGE_NAME}"));

    let error = env.archive(CHANGE_ID).expect_err("归档目标已存在应 Err");

    assert!(error.contains("已存在"), "先查拒绝记因，实际: {error}");
    assert_eq!(env.store.record().status, ChangeStatus::Active, "db 零变更");
    assert_eq!(env.store.set_call_count(), 0, "翻转调用零下发");
    assert!(
        env.layout.changes_root.join(CHANGE_NAME).is_dir(),
        "active 树源目录零触碰"
    );
}

/// 翻转失败半完成态：假件 store `set_archived` 注入 `Err` → `Err` 呈现半
/// 完成态（携记录 name 语境与重试引导）；目录已改名事实由读侧呈现（重试路径
/// 可达）。
#[test]
fn 翻转失败呈现半完成态且目录已改名() {
    let env = Env::new("flip-fail");
    env.make_active_dir(CHANGE_NAME);
    env.store
        .inject_set_fault(StoreFault::Db("注入的翻转故障".to_owned()));

    let error = env.archive(CHANGE_ID).expect_err("翻转失败应 Err");

    assert!(
        error.contains("翻转失败") && error.contains("注入的翻转故障"),
        "Err 呈现半完成态与故障记因，实际: {error}"
    );
    assert!(
        error.contains(CHANGE_NAME),
        "半完成态文案呈记录 name 语境，实际: {error}"
    );
    assert_eq!(env.store.set_call_count(), 1, "翻转恰调用一次");
    assert_eq!(
        env.store.set_ids(),
        vec![CHANGE_ID.to_owned()],
        "翻转按 id 下发"
    );
    // 目录已改名事实（fs 半边先行）：active 消失、archive 树带当日前缀目录在场
    assert!(
        !env.layout.changes_root.join(CHANGE_NAME).exists(),
        "active 树源目录已被改名挪走（重试路径可达的续半边前提）"
    );
    let today = utc_date_today();
    assert!(
        env.layout
            .archive_root
            .join(format!("{today}-{CHANGE_NAME}"))
            .is_dir(),
        "archive 树目标目录在场"
    );
}

// ---------------------------------------------------------------------------
// 边界：定位与边界（双树同名 / 无前缀同名 / 两树均未命中）
// ---------------------------------------------------------------------------

/// 同名目录同时存在于 active 与 archive 树 → active 精确名优先（archive 树
/// 既有目录不被触碰）。
#[test]
fn 双树同名_active精确名优先() {
    let env = Env::new("dual-tree");
    env.make_active_dir(CHANGE_NAME);
    env.make_archive_dir("2026-01-01-seed-change");
    let before = utc_date_today();

    let outcome = env.archive(CHANGE_ID).expect("归档应成功");

    let after = utc_date_today();
    assert!(
        outcome.archived_date == before || outcome.archived_date == after,
        "active 精确名优先走常规路径（当日日期），实际: {}",
        outcome.archived_date
    );
    assert!(
        !env.layout.changes_root.join(CHANGE_NAME).exists(),
        "active 树源目录被改名（active 精确名优先）"
    );
    assert!(
        env.layout
            .archive_root
            .join("2026-01-01-seed-change")
            .is_dir(),
        "archive 树既有目录不被触碰"
    );
    assert_eq!(
        env.archive_dirs_suffixed(CHANGE_NAME).len(),
        2,
        "仅新增当日目录"
    );
}

/// archive 树无日期前缀的同名目录（外部手工挪入）：定位命中（精确名）→
/// 续半边分支仅补 db 翻转。
/// 注记：test-design 本行（判定点语义零改动 + name 自记录供给）与实现一致
///（`locate_archived_dir` 精确名命中在先、无前缀亦命中，`prefix_date=None`
/// 时 Outcome.archived_date 取当日）；源文件模块注释「无前缀的同名目录不识别
/// 为续半边对象，走未命中 Err」为过期注释（discrepancy 见变更报告）。
#[test]
fn archive树无前缀同名目录_续半边命中补翻转() {
    let env = Env::new("no-prefix-archive");
    env.make_archive_dir(CHANGE_NAME);
    let today = utc_date_today();

    let outcome = env.archive(CHANGE_ID).expect("无前缀同名目录应命中续半边");

    assert_eq!(outcome.name, CHANGE_NAME);
    assert!(
        outcome.archived_date == today,
        "无前缀命中取当日，实际: {}",
        outcome.archived_date
    );
    assert!(
        env.layout.archive_root.join(CHANGE_NAME).is_dir(),
        "无前缀目录原位不动（不重复改名）"
    );
    assert_eq!(
        env.store.record().status,
        ChangeStatus::Archived,
        "db 补翻转"
    );
    assert_eq!(env.store.set_ids(), vec![CHANGE_ID.to_owned()]);
}

/// 两树均未命中（db 有档、目录不存在）→ `Err`（不虚构归档）。
#[test]
fn 两树均未命中_err() {
    let env = Env::new("no-dirs");

    let error = env.archive(CHANGE_ID).expect_err("目录缺失应 Err");

    assert!(
        error.contains("未找到") && error.contains(CHANGE_NAME),
        "Err 记因两树未命中（呈现记录 name 语境），实际: {error}"
    );
    assert_eq!(env.store.record().status, ChangeStatus::Active, "db 零变更");
    assert_eq!(env.store.set_call_count(), 0, "翻转调用零下发");
}

// ---------------------------------------------------------------------------
// worktree merge-first 引导（design D13）：未 merge 显式拒绝引导；merge 后
// 零特判；归档不触碰 worktree / branch
// ---------------------------------------------------------------------------

/// 未 merge 引导拒绝：记录携 `worktree=Some` 且主仓 active / archive 两树均
/// 未命中 → `Err` 引导「先 merge worktree 分支 change/{name} 回主仓再归档」
///（含 change 名与 branch 名文案锚——name 自记录供给；**非**泛化「目录未找到」
/// ——负断言不含该旧文案）；db 与磁盘零变化。
#[test]
fn 未merge引导拒绝_显式引导merge且非泛化未找到() {
    let env = Env::new("worktree-unmerged");
    let worktree = std::env::temp_dir().join(format!(
        "workflow-archive-wt-{}-unmerged",
        std::process::id()
    ));
    let store = ArchiveStore::active_with_worktree(&worktree);

    let error = archive(&env.layout, &store, CHANGE_ID).expect_err("未 merge 应显式拒绝");

    assert!(
        error.contains("merge") && error.contains(&format!("change/{CHANGE_NAME}")),
        "Err 引导先 merge worktree 分支 change/{CHANGE_NAME}（含 branch 名锚），实际: {error}"
    );
    assert!(
        error.contains(CHANGE_NAME),
        "引导文案含记录 name（磁盘 / branch 面供给值），实际: {error}"
    );
    assert!(
        !error.contains("未找到"),
        "非泛化「目录未找到」（merge-first 引导优先于旧文案），实际: {error}"
    );
    // db 与磁盘零变化（拒绝先于一切变更）
    assert_eq!(store.record().status, ChangeStatus::Active, "db 零变更");
    assert_eq!(store.set_call_count(), 0, "翻转调用零下发");
    assert!(
        env.archive_dirs_suffixed(CHANGE_NAME).is_empty(),
        "archive 树零新增"
    );
}

/// merge 后零特判：记录携 worktree + 主仓 active 目录在场（模拟 merge 后）→
/// 既有双写成功（status 翻转 + 日期前缀改名），路径无 worktree 特判行为（与
/// 无 worktree 记录的成功行输出等形）。
#[test]
fn merge后零特判_既有双写成功输出等形() {
    let env = Env::new("worktree-merged");
    env.make_active_dir(CHANGE_NAME);
    let worktree =
        std::env::temp_dir().join(format!("workflow-archive-wt-{}-merged", std::process::id()));
    let store = ArchiveStore::active_with_worktree(&worktree);
    let before = utc_date_today();

    let outcome = archive(&env.layout, &store, CHANGE_ID).expect("merge 后归档应成功");

    let after = utc_date_today();
    // 与无 worktree 记录的成功行输出等形（双写成功行断言同构复用）
    assert_eq!(outcome.name, CHANGE_NAME, "出线 name 自记录供给");
    assert!(
        outcome.archived_date == before || outcome.archived_date == after,
        "archived_date 为 UTC 当日，实际: {}",
        outcome.archived_date
    );
    assert!(
        !env.layout.changes_root.join(CHANGE_NAME).exists(),
        "active 树源目录改名挪走（常规双写路径）"
    );
    let archived_dirs = env.archive_dirs_suffixed(CHANGE_NAME);
    assert_eq!(archived_dirs.len(), 1, "archive 树恰一个日期前缀目录");
    assert_eq!(store.record().status, ChangeStatus::Archived, "db 翻转");
    assert_eq!(store.record().id, CHANGE_ID, "记录 id 不变");
    assert_eq!(store.set_call_count(), 1, "翻转恰一次");
}

/// archive 树命中续半边：记录携 worktree + archive 树前缀目录在场（merge 后
/// 已被外部挪入 archive 树的半完成形态）→ 续半边仅补 db 翻转（既有语义对
/// worktree 记录同样成立）。
#[test]
fn worktree记录archive树命中续半边_仅补翻转() {
    let env = Env::new("worktree-resume");
    let archived_name = "2026-10-06-seed-change";
    env.make_archive_dir(archived_name);
    let worktree =
        std::env::temp_dir().join(format!("workflow-archive-wt-{}-resume", std::process::id()));
    let store = ArchiveStore::active_with_worktree(&worktree);

    let outcome = archive(&env.layout, &store, CHANGE_ID).expect("续半边应成功");

    assert_eq!(outcome.archived_date, "2026-10-06", "前缀日期沿用");
    assert!(
        env.layout.archive_root.join(archived_name).is_dir(),
        "archive 树源目录不被二次挪动（仅补翻转）"
    );
    assert_eq!(store.record().status, ChangeStatus::Archived, "db 补翻转");
    assert_eq!(store.set_ids(), vec![CHANGE_ID.to_owned()]);
}

/// legacy 未命中持衡：`worktree=None` + 两树未命中 → 既有泛化「目录未找到」
/// Err 原样（legacy 语义零变化——与 worktree 引导行文案互斥的对拍锚）。
#[test]
fn legacy未命中持衡_泛化目录未找到原样() {
    let env = Env::new("legacy-miss");
    // 对照组：同形态但记录携 worktree → merge-first 引导（文案互斥对拍）
    let worktree =
        std::env::temp_dir().join(format!("workflow-archive-wt-{}-legacy", std::process::id()));

    // legacy 半边（既有行为）：泛化未找到文案
    let legacy_error = env.archive(CHANGE_ID).expect_err("两树未命中应 Err");
    assert!(
        legacy_error.contains("未找到") && !legacy_error.contains("merge"),
        "legacy 记录 → 既有泛化「目录未找到」Err 原样（零 worktree 语境），实际: {legacy_error}"
    );

    // worktree 半边（新行为）：merge-first 引导文案——两文案互斥
    let store = ArchiveStore::active_with_worktree(&worktree);
    let worktree_error = archive(&env.layout, &store, CHANGE_ID).expect_err("应 Err");
    assert!(
        worktree_error.contains("merge") && !worktree_error.contains("未找到"),
        "worktree 记录 → merge-first 引导（与 legacy 文案互斥），实际: {worktree_error}"
    );
}

/// 归档翻转清零执行锚列：归档成功行中 worktree 目录与 branch 原样未动
///（`archive` 签名零 vcs 参为编译期锚——归档面无任何 git 触点；清理走 archive
/// 相位 Cleanup 步），而 db 记录两列（worktree / exec_root）清零。
#[test]
fn 归档成功行_worktree目录原样未动且记录两列清零() {
    let env = Env::new("worktree-untouched");
    env.make_active_dir(CHANGE_NAME);
    // worktree 目录实体在场（真实 tempdir + 探针文件——归档前后逐字节对照）
    let worktree = tempfile::Builder::new()
        .prefix(&format!(
            "workflow-archive-wt-{}-untouched-",
            std::process::id()
        ))
        .tempdir()
        .expect("创建 worktree 临时目录失败");
    let probe = worktree.path().join("openspec/changes").join(CHANGE_NAME);
    fs::create_dir_all(&probe).expect("预置 worktree 树失败");
    fs::write(probe.join("explore.md"), "# worktree 侧产物").expect("预置探针失败");

    let store = ArchiveStore::active_with_worktree(worktree.path());
    archive(&env.layout, &store, CHANGE_ID).expect("归档应成功");

    // worktree 目录原样未动（归档不触碰 worktree / branch——清理走 Cleanup 步）
    assert!(probe.join("explore.md").is_file(), "worktree 目录原样未动");
    assert_eq!(
        fs::read_to_string(probe.join("explore.md")).expect("读探针失败"),
        "# worktree 侧产物",
        "worktree 内容零变化"
    );
    assert_eq!(
        store.record().worktree,
        None,
        "归档翻转清零 worktree 列（执行锚终结）"
    );
    assert_eq!(
        store.record().exec_root,
        None,
        "归档翻转清零 exec_root 列（执行锚终结）"
    );
}

// ---------------------------------------------------------------------------
// 忽略面搬运（stage_change_dir）：`openspec/changes/*` 被 gitignore 排除时
// change 树不随合入进入主仓——自执行根整树复制进主仓 active 树，复制面无需
// 提交（SpecSync 的 delta 读取与 Seal 的目录改名消费该副本）
// ---------------------------------------------------------------------------

/// 忽略面搬运（正向）：主仓 active / archive 两树均未命中、执行根 change 目录
/// 在场 → 整树复制进主仓 active 树（产物与嵌套 specs 一并复制），源目录原样
/// 保留；worktree / exec_root 双列各司其职（执行根 = host 内子目录）。
#[test]
fn 忽略面搬运_主仓缺席时自执行根整树复制() {
    let env = Env::new("stage-copy");
    let host = env.root.join("_worktrees").join("repo").join(CHANGE_NAME);
    let exec_root = host.join("packages").join("desktop");
    let source = resolve(&exec_root).changes_root.join(CHANGE_NAME);
    fs::create_dir_all(source.join("specs").join("cap-a")).expect("预置执行根 specs 失败");
    fs::write(source.join("proposal.md"), "# 提案").expect("预置产物失败");
    fs::write(
        source.join("specs").join("cap-a").join("spec.md"),
        "# delta",
    )
    .expect("预置 delta 失败");
    let store = ArchiveStore::active_with_roots(&host, Some(&exec_root));
    // 归档树父级缺席形态（忽略面工作区从未落过 archive 目录）
    fs::remove_dir_all(&env.layout.archive_root).expect("移除预置归档树失败");

    let outcome = stage_change_dir(&env.layout, &store, CHANGE_ID).expect("搬运应成功");

    assert!(outcome.copied, "主仓缺席 → 实际复制: {}", outcome.detail);
    assert!(
        env.layout.archive_root.is_dir(),
        "归档树父级随搬运建出（Seal 改名目标父级）"
    );
    let target = env.layout.changes_root.join(CHANGE_NAME);
    assert_eq!(
        fs::read_to_string(target.join("proposal.md")).expect("读主仓产物失败"),
        "# 提案",
        "产物整树复制"
    );
    assert_eq!(
        fs::read_to_string(target.join("specs").join("cap-a").join("spec.md"))
            .expect("读主仓 delta 失败"),
        "# delta",
        "嵌套 delta specs 一并复制（SpecSync 主仓读面）"
    );
    assert!(source.is_dir(), "执行根源目录原样保留");
}

/// 忽略面搬运（幂等）：主仓 active 树已命中 → 跳过复制，既有内容不被覆盖
/// （重跑归档 / 用户手工副本优先）。
#[test]
fn 忽略面搬运_主仓已命中跳过且不覆盖() {
    let env = Env::new("stage-present");
    env.make_active_dir(CHANGE_NAME);
    fs::write(
        env.layout
            .changes_root
            .join(CHANGE_NAME)
            .join("proposal.md"),
        "# 主仓版本",
    )
    .expect("预置主仓产物失败");
    let host = env.root.join("_worktrees").join("repo").join(CHANGE_NAME);
    let source = resolve(&host).changes_root.join(CHANGE_NAME);
    fs::create_dir_all(&source).expect("预置执行根目录失败");
    fs::write(source.join("proposal.md"), "# worktree 版本").expect("预置执行根产物失败");
    let store = ArchiveStore::active_with_roots(&host, None);

    let outcome = stage_change_dir(&env.layout, &store, CHANGE_ID).expect("搬运应可用");

    assert!(!outcome.copied, "主仓已命中 → 跳过: {}", outcome.detail);
    assert_eq!(
        fs::read_to_string(
            env.layout
                .changes_root
                .join(CHANGE_NAME)
                .join("proposal.md")
        )
        .expect("读主仓产物失败"),
        "# 主仓版本",
        "既有主仓内容不被执行根覆盖"
    );
}

/// 忽略面搬运（边界）：legacy（worktree=None）与执行根目录缺席两态均跳过
/// （零复制；detail 记跳过因）。
#[test]
fn 忽略面搬运_legacy与源缺席均跳过() {
    let env = Env::new("stage-skip");
    let legacy = ArchiveStore::active();
    let outcome = stage_change_dir(&env.layout, &legacy, CHANGE_ID).expect("legacy 跳过应成功");
    assert!(
        !outcome.copied && outcome.detail.contains("legacy"),
        "{}",
        outcome.detail
    );

    let host = env.root.join("_worktrees").join("repo").join(CHANGE_NAME);
    let store = ArchiveStore::active_with_roots(&host, None);
    let outcome = stage_change_dir(&env.layout, &store, CHANGE_ID).expect("源缺席跳过应成功");
    assert!(
        !outcome.copied && outcome.detail.contains("执行根无 change 目录"),
        "{}",
        outcome.detail
    );
    assert!(
        !env.layout.changes_root.join(CHANGE_NAME).exists(),
        "跳过面零目录创建"
    );
}

/// 忽略面搬运（边界）：archive 树已命中（Seal 半完成 / 已归档）→ 不复活
/// active 目录（半完成重试走 Seal 续半边）。
#[test]
fn 忽略面搬运_archive树命中不复活active目录() {
    let env = Env::new("stage-archived");
    env.make_archive_dir(&format!("2026-01-01-{CHANGE_NAME}"));
    let host = env.root.join("_worktrees").join("repo").join(CHANGE_NAME);
    let source = resolve(&host).changes_root.join(CHANGE_NAME);
    fs::create_dir_all(&source).expect("预置执行根目录失败");
    let store = ArchiveStore::active_with_roots(&host, None);

    let outcome = stage_change_dir(&env.layout, &store, CHANGE_ID).expect("跳过应成功");

    assert!(
        !outcome.copied,
        "archive 树已命中 → 跳过: {}",
        outcome.detail
    );
    assert!(
        !env.layout.changes_root.join(CHANGE_NAME).exists(),
        "不复活 active 目录"
    );
}

/// 忽略面搬运（异常）：未建档 id 显式拒绝（零 fs 改动）。
#[test]
fn 忽略面搬运_未建档显式拒绝() {
    let env = Env::new("stage-missing");
    let error = stage_change_dir(&env.layout, &ArchiveStore::missing(), UNKNOWN_ID)
        .expect_err("未建档应拒绝");
    assert!(error.contains("未建档"), "记因: {error}");
    assert!(
        !env.layout.changes_root.join(CHANGE_NAME).exists(),
        "零目录创建"
    );
}
