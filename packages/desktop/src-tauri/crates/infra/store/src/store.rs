use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use ::notification::{Notification, NotificationKind, NotificationPage};
use agent::{
    sum_usage_tokens, AgentEvent, AgentEventKind, AgentPermissionMode, SessionPage,
    SessionPreambleInfo, SessionProvenance, SessionRow, SessionStats, SessionSummary, TurnSummary,
};
use foundation::identity::workspace_identity_segment;
use native_db::{Builder, Database, Models};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::canonical;
use crate::describe::{self, ModelDoc, TableDoc};
use crate::envelope::{self, ModelInfo, RecordsPage};
use crate::model::{
    now_millis, pack_session_event_key, AgentEngineKind, AgentInstanceRecord,
    AgentInstanceRecordV1, AgentProviderRecord, AgentRunRecord, ChangeActivePhase, ChangeRecord,
    ChecklistItemRecord, ExploreRecord, NotificationChannelRecord, NotificationRecord, PhaseRecord,
    RunEdgeRecord, RunNodeRecord, RunRecord, SessionConfigSnapshot, SessionEventRecord,
    SessionEventRecordKey, SessionPreambleRecord, SessionRecord, StepRecord, StoreMetaRecord,
    WorkspaceDefaultAgentRecord, WorkspaceRecord, CLI_TENANT_RETIRED, NOTIFICATION_CHANNEL_WPS_ID,
    WORKSPACE_DEFAULT_AGENT_KEY, WORKSPACE_STORE_FORMAT_KEY, WORKSPACE_STORE_FORMAT_VERSION,
};
use crate::query::{self, QueryError, QueryPage, QuerySpec};
use workflow::model::{ChecklistItem, Verdict};
use workflow::state::{
    BacktrackCommand, ChangeStateRecord, ChangeStatus, PhaseLogCommand, PhaseStartState,
    PhaseStateRecord, RunEdgeStateRecord, RunFinishCommand, RunNodeStateRecord, RunStartCommand,
    RunStateRecord, RunStatus, StepCommand, StepStateRecord,
};

/// store 内部错误面：四变体对应四类故障模式；`Display` 恒带 `db:` /
/// `canonicalize:` / `conflict:` / `not_found:` 前缀，直接服务「清单丢失」
/// 的可排查性。迁移失败经 [`StoreError::Db`]（`迁移:` 语境前缀）呈现。
/// `Conflict` / `NotFound` 为 change 域操作面新增（唯一性查重与 miss 非幂
/// 等写的类型化呈现，port 适配器据此映射 [`workflow::state::StoreFault`]）。
///
/// 命令层以 `.to_string()` 转换为 `Err(String)`，本类型不进入命令签名。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// db 打开 / 事务 / 读写失败
    Db(String),
    /// 路径 canonicalize 失败
    Canonicalize(String),
    /// 唯一性冲突（同 id 建档 / 重复落账 / run 重复）
    Conflict(String),
    /// 目标记录不存在（miss 非幂等写面）
    NotFound(String),
    /// 库已关闭（进程退出关库后，任何后续操作的可辨识拒绝面）
    Closed,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Db(msg) => write!(f, "db: {msg}"),
            Self::Canonicalize(msg) => write!(f, "canonicalize: {msg}"),
            Self::Conflict(msg) => write!(f, "conflict: {msg}"),
            Self::NotFound(msg) => write!(f, "not_found: {msg}"),
            Self::Closed => write!(f, "closed: store 已关闭"),
        }
    }
}

impl std::error::Error for StoreError {}

/// 引擎错误（native_db `db_type::Error` 等 `Display` 错误）统一收敛为
/// [`StoreError::Db`]，错误串携带操作语境。
pub(crate) fn db_err<E: fmt::Display>(context: &str) -> impl Fn(E) -> StoreError + '_ {
    move |e| StoreError::Db(format!("{context}: {e}"))
}

/// 空文件视同不存在的探测单点（redb 语义：空文件初始化为新库；中断首启的
/// 残照）：文件缺失或长度为零 → 真。`open_with` 建/开分支与 workspace 打开
/// 路径的格式版本探测共用本判定。
fn is_blank_db_file(path: &Path) -> bool {
    !path.exists()
        || std::fs::metadata(path)
            .map(|metadata| metadata.len() == 0)
            .unwrap_or(false)
}

/// 记录 ↔ 中性类型映射单点：run 边行 → port 流量像（`list_run_edges` /
/// `list_run_edges_from` 两读路共用）。
fn edge_state_record(record: RunEdgeRecord) -> RunEdgeStateRecord {
    RunEdgeStateRecord {
        run_id: record.run_id,
        change_id: record.change_id,
        from_node_key: record.from_node_key,
        to_node_key: record.to_node_key,
        edge_kind: record.edge_kind,
        timestamp: record.timestamp,
    }
}

/// 建档记录 → 中性快照（记录 ↔ 中性类型映射单点，design D2）。
fn change_state(record: &ChangeRecord) -> ChangeStateRecord {
    ChangeStateRecord {
        id: record.id.clone(),
        name: record.name.clone(),
        title: record.title.clone(),
        workflow_type: record.workflow_type.clone(),
        created_at: record.created_at,
        status: record.status,
        archived_at: record.archived_at,
        active_phase: record.active_phase.as_ref().map(|active| {
            workflow::state::ActivePhaseState {
                phase: active.phase.clone(),
                attempt: active.attempt,
                start_at: active.start_at,
            }
        }),
        worktree: record.worktree.clone(),
        base_commit: record.base_commit.clone(),
        exec_root: record.exec_root.clone(),
    }
}

/// 运行中 phase 中性快照 → 建档记录嵌套结构（映射单点）。
fn change_active_phase_stored(active: workflow::state::ActivePhaseState) -> ChangeActivePhase {
    ChangeActivePhase {
        phase: active.phase,
        attempt: active.attempt,
        start_at: active.start_at,
    }
}

/// store 记录 → core 会话契约行（快照出线为 JSON 形态，core 不解释）。
fn session_row(record: &SessionRecord) -> Result<SessionRow, String> {
    Ok(SessionRow {
        id: record.id.clone(),
        remote_session_id: record.engine_session_id.clone(),
        config_snapshot: serde_json::to_value(&record.config_snapshot)
            .map_err(|e| format!("会话快照出线失败: {e}"))?,
        provenance: SessionProvenance {
            source: record.source.clone(),
            source_ref: record.source_ref.clone(),
        },
        created_at: record.created_at,
        updated_at: record.updated_at,
    })
}

/// 轮统计行 → core 轮行 DTO（IPC 面；孤儿行 `session_id` 为 None 落空串，
/// 孤儿行不出任何会话清单）。
fn turn_summary(record: &AgentRunRecord) -> TurnSummary {
    TurnSummary {
        turn_id: record.id,
        session_id: record.session_id.clone().unwrap_or_default(),
        status: record.status,
        started_at: record.started_at,
        finished_at: record.finished_at,
        num_turns: record.num_turns,
        cost_usd: record.cost_usd,
        duration_ms: record.duration_ms,
        error: record.error.clone(),
    }
}

/// 聚合统计现算
fn aggregate_stats(
    turn_count: usize,
    turns: &[TurnSummary],
    events: &[AgentEvent],
) -> SessionStats {
    SessionStats {
        turn_count: turn_count as u64,
        total_duration_ms: sum_present(turns.iter().map(|turn| turn.duration_ms)),
        input_tokens: sum_usage_tokens(events, "input_tokens"),
        output_tokens: sum_usage_tokens(events, "output_tokens"),
        cached_input_tokens: sum_usage_tokens(events, "cached_input_tokens"),
        cache_creation_input_tokens: sum_usage_tokens(events, "cache_creation_input_tokens"),
    }
}

/// 聚合组装（清单面与单查共用）：轮行发起顺序排序 + 统计现算 + DTO 映射。
/// 两面共用本函数，`find_session_detail` 与 `list_sessions` 对应条目逐字段全等
/// ——例外是快照面：由调用方决定（单查填、清单恒 `None`）。
fn assemble_summary(
    session: &SessionRecord,
    mut turns: Vec<TurnSummary>,
    events: Vec<AgentEvent>,
    preamble: Option<SessionPreambleInfo>,
) -> Result<SessionSummary, String> {
    // 发起顺序：`started_at` 升序，并列按轮 id 升序（确定可复现）
    turns.sort_by(|a, b| {
        a.started_at
            .cmp(&b.started_at)
            .then(a.turn_id.cmp(&b.turn_id))
    });
    let stats = aggregate_stats(turns.len(), &turns, &events);
    Ok(SessionSummary {
        row: session_row(session)?,
        stats,
        turns,
        preamble,
    })
}

/// 可缺省数值求和：全缺席 → None（缺席合法缺省），部分在场合计在场的值。
fn sum_present(values: impl Iterator<Item = Option<u64>>) -> Option<u64> {
    values.fold(None, |acc, value| match (acc, value) {
        (None, None) => None,
        (acc, value) => Some(acc.unwrap_or(0).saturating_add(value.unwrap_or(0))),
    })
}

/// 会话清单分页上限（IPC 滥用兜底，与 db 检视 `MAX_SCAN_LIMIT` 同层同理；
/// 前端恒传页宽 20，超上限截断）。
const MAX_SESSION_PAGE_LIMIT: u32 = 500;

/// 收件箱分页上限（同一层级的 IPC 滥用兜底；前端恒传页宽 50，超上限截断）。
const MAX_NOTIFICATION_PAGE_LIMIT: u32 = 200;

/// explore 名称长度上限（与写面 `create` 同宽）。
const MAX_EXPLORE_NAME_LENGTH: usize = 128;

/// explore 名称 kebab-case 判定：等价正则 `^[a-z][a-z0-9]*(-[a-z0-9]+)*$`
/// 语义（不引 regex 依赖；与写面 `write::create` 同口径，store 自持校验
/// MUST NOT 依赖 workflow）。首段以小写字母开头、仅小写字母 / 数字；后续段
/// 以 `-` 起头且各至少一个字符（可数字开头）——即禁前导数字、连号连字符、
/// 尾连字符与空段。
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

/// explore 名称校验（kebab-case + 长度 ≤128）：口径与写面 `create` 对齐
///（promote 免转换冲突的隐藏前提），非法时给出可据此改名的显式文案。
fn check_explore_name(name: &str) -> Result<(), StoreError> {
    if !is_kebab_case(name) {
        return Err(StoreError::Db(format!(
            "非法记录名: {name:?}（须为 kebab-case（小写字母/数字，可用 `-` 连接））"
        )));
    }
    if name.len() > MAX_EXPLORE_NAME_LENGTH {
        return Err(StoreError::Db(format!(
            "非法记录名: {name:?}（长度超过 {MAX_EXPLORE_NAME_LENGTH} 字符限制）"
        )));
    }
    Ok(())
}

/// explore 来源受控字符串：与前端 `EXPLORE_SOURCE` 口径一致（两处同字面量，
/// 改动需同步）。`delete_explore_record` 据此圈定级联删除的归属会话。
const EXPLORE_RUN_SOURCE: &str = "explore";

/// 占位名前缀「未定名」判别口径单点：store 生成侧（`create_explore_record`
/// 的 `None` 分支）、promote 门禁（命令层）、引擎执行体占位判别（agent-runtime
/// 私有复制消费本导出）、前端 stance 分形（前端侧字面量双源互链——不引后端
/// 常量，改动需同步）。
pub const EXPLORE_PLACEHOLDER_PREFIX: &str = "draft-";

/// epoch 毫秒 → `yyyy-MM-dd HH:mm:ss`（UTC 口径——与 store 时间戳纪律同源，
/// 本地化归展示层；占位临时标题纯装饰字段）。格式化 / 时间域任一步失败退化
/// 为毫秒串，不 panic。
fn format_utc_seconds(millis: i64) -> String {
    let Ok(format) = time::format_description::parse_borrowed::<2>(
        "[year]-[month]-[day] [hour]:[minute]:[second]",
    ) else {
        return millis.to_string();
    };
    let Ok(timestamp) = time::OffsetDateTime::from_unix_timestamp_nanos(millis as i128 * 1_000_000)
    else {
        return millis.to_string();
    };
    timestamp
        .format(&format)
        .unwrap_or_else(|_| millis.to_string())
}

/// explore 预建空会话
fn empty_explore_session(record: &ExploreRecord) -> SessionRecord {
    let now = now_millis();
    SessionRecord {
        id: agent::new_session_id(),
        engine_session_id: None,
        config_snapshot: SessionConfigSnapshot {
            // 占位值：未开轮会话不做引擎匹配（见 `compose::begin` 未开轮分支）
            engine: AgentEngineKind::Sdk,
            agent_instance_id: None,
            model: None,
            permission_mode: AgentPermissionMode::BypassPermissions,
        },
        source: EXPLORE_RUN_SOURCE.to_owned(),
        source_ref: Some(record.id.to_string()),
        created_at: now,
        updated_at: now,
    }
}

/// workflow_type 合法值集（store 自持校验：trim + case-insensitive 命中
/// `{requirement, test-only}`；合法值唯一权威仍是写面 `phase_table`，store
/// MUST NOT 依赖 workflow——与 kebab-case 自持校验同纪律）。
fn is_valid_workflow_type(value: &str) -> bool {
    let value = value.trim();
    value.eq_ignore_ascii_case("requirement") || value.eq_ignore_ascii_case("test-only")
}

/// 数据维度（信封维度标签 + db 查看命令 scope 入参双职）：`User` 全局库 /
/// `Workspace` workspace 库。serde 线值为 `"user"` / `"workspace"`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum DbDimension {
    /// user 维度（全局库：`WorkspaceRecord` 与 agent 管理两模型、通知收件箱、
    /// 通知渠道配置——user 维度已落地代表，desktop-data-dimensions 留痕）
    User,
    /// workspace 维度（per-workspace 库，轮统计行 / 会话 / 转录 / explore /
    /// 会话系统提示词快照 / change 流程状态 / run 运行史 / 默认 agent 选择
    /// 十三模型）
    Workspace,
}

/// 全局库模型组
pub(crate) fn global_models() -> &'static Models {
    static MODELS: OnceLock<Models> = OnceLock::new();
    MODELS.get_or_init(|| {
        let mut models = Models::new();
        models
            .define::<WorkspaceRecord>()
            .expect("定义 WorkspaceRecord 失败");
        models
            .define::<AgentProviderRecord>()
            .expect("定义 AgentProviderRecord 失败");
        // v1 旧形态仅作迁移源注册（低版本由 native_db 自动标 legacy；打开全局
        // 库时 `migrate_agent_instances` 将其行迁入 v2 表）
        models
            .define::<AgentInstanceRecordV1>()
            .expect("定义 AgentInstanceRecordV1 失败");
        models
            .define::<AgentInstanceRecord>()
            .expect("定义 AgentInstanceRecord 失败");
        models
            .define::<NotificationRecord>()
            .expect("定义 NotificationRecord 失败");
        models
            .define::<NotificationChannelRecord>()
            .expect("定义 NotificationChannelRecord 失败");
        models
    })
}

/// workspace 库模型组（十四模型：轮统计行 / 会话 / 转录 / explore / 会话系统
/// 提示词快照五既有模型，change 流程状态四模型，run 执行图三模型（run 主行 +
/// 节点 + 边），库级格式版本标记与 workspace 默认 agent 选择两治理模型——
/// 注册面 additive；run 执行图模型重设计经格式版本 bump 整体重建）
pub(crate) fn workspace_models() -> &'static Models {
    static MODELS: OnceLock<Models> = OnceLock::new();
    MODELS.get_or_init(|| {
        let mut models = Models::new();
        models
            .define::<AgentRunRecord>()
            .expect("定义 AgentRunRecord 失败");
        models
            .define::<SessionRecord>()
            .expect("定义 SessionRecord 失败");
        models
            .define::<SessionEventRecord>()
            .expect("定义 SessionEventRecord 失败");
        models
            .define::<ExploreRecord>()
            .expect("定义 ExploreRecord 失败");
        models
            .define::<ChangeRecord>()
            .expect("定义 ChangeRecord 失败");
        models
            .define::<PhaseRecord>()
            .expect("定义 PhaseRecord 失败");
        models
            .define::<ChecklistItemRecord>()
            .expect("定义 ChecklistItemRecord 失败");
        models.define::<StepRecord>().expect("定义 StepRecord 失败");
        models.define::<RunRecord>().expect("定义 RunRecord 失败");
        models
            .define::<RunNodeRecord>()
            .expect("定义 RunNodeRecord 失败");
        models
            .define::<RunEdgeRecord>()
            .expect("定义 RunEdgeRecord 失败");
        models
            .define::<SessionPreambleRecord>()
            .expect("定义 SessionPreambleRecord 失败");
        models
            .define::<WorkspaceDefaultAgentRecord>()
            .expect("定义 WorkspaceDefaultAgentRecord 失败");
        models
            .define::<StoreMetaRecord>()
            .expect("定义 StoreMetaRecord 失败");
        models
    })
}

/// 全局库文件名（全局数据目录根直下；与旧单库 `desktop-store.redb` 换名使
/// 新旧布局文件面彻底无歧义，免格式探测——旧文件惰性废弃零迁移）。
///
/// 公开面供 desktop 壳的 `--self-check` 摘要与 IPC 经 crate 根重导出消费：
/// 壳层 MUST NOT 复写库文件名（名字单点）。
pub const GLOBAL_DB_FILE_NAME: &str = "desktop-global.redb";

/// workspace 库子树目录名（全局数据目录根直下，每 workspace 恰一个 db 文件）。
///
/// 公开面同 [`GLOBAL_DB_FILE_NAME`]：壳层 MUST NOT 复写 `workspaces` 子树名。
pub const WORKSPACES_DIR_NAME: &str = "workspaces";

/// workspace 库文件名派生
pub(crate) fn workspace_db_file_name(canonical_root: &str) -> String {
    format!("{}.redb", workspace_identity_segment(canonical_root))
}

/// workspace 库文件路径派生（收口单点）：`workspaces/` 子树 + 文件名单点。
pub(crate) fn workspace_db_path(workspaces_dir: &Path, canonical_root: &str) -> PathBuf {
    workspaces_dir.join(workspace_db_file_name(canonical_root))
}

/// native_db 本地库句柄：单文件句柄语义（注入式路径打开，模型组在打开点
/// 锁定），私有持有 [`Database`] 与实例维度，可安全挂 Tauri State，同步调用
/// 无需 async。全局库经 [`Store::open_global`]（workspace 注册表 + agent
/// 管理两模型）、workspace 库经 [`Store::open_workspace`]（轮统计行 / 会话 /
/// 转录 / explore / 会话系统提示词快照 / change 流程状态 / run 运行史 /
/// 默认 agent 选择十三模型）。
///
/// 单进程约束：双开（如 dev 与正式版指向同一 db 文件）不保证安全，见 crate 文档。
pub struct Store {
    /// 可关句柄：`close` 取走 `Some` 即触发 redb 的 Drop（写 allocator state、
    /// 清恢复标记）；在途调用经已 clone 的 `Arc` 安全收尾，不阻塞关库。
    db: RwLock<Option<Arc<Database<'static>>>>,
    /// 实例维度（打开点锁定；信封 API 过滤依据）
    dimension: DbDimension,
}

impl Store {
    /// 短锁取句柄：锁只在 clone 期间持有，不与任何嵌套 store 调用互等。
    fn db(&self) -> Result<Arc<Database<'static>>, StoreError> {
        self.db
            .read()
            .map_err(|_| StoreError::Db("store 锁中毒".to_owned()))?
            .as_ref()
            .cloned()
            .ok_or(StoreError::Closed)
    }

    /// 退出关库：取走底层句柄；最后一个 `Arc` 释放时 redb Drop 执行
    /// quick-repair commit（写 allocator state + 置 two-phase）并清恢复标记，
    /// 下次打开走快路径。幂等；关闭后所有操作返回 [`StoreError::Closed`]。
    ///
    /// 不等待在途调用——它们持已 clone 的 `Arc` 安全收尾，最后一个释放时完成
    /// 关库；进程退出路径以有界等待兜底（见 desktop-app-shell 退出钩子）。
    pub fn close(&self) {
        let taken = self.db.write().expect("store 锁不可中毒").take();
        drop(taken);
    }

    /// 打开全局库（user 维度模型组：workspace 注册表 + agent 管理两模型）。
    /// 打开后执行 agent 实例 v1 → v2 一次性迁移（幂等；无旧行直接通过）。
    pub fn open_global(path: &Path) -> Result<Self, StoreError> {
        let store = Self::open_with(path, global_models(), DbDimension::User)?;
        store.migrate_agent_instances()?;
        Ok(store)
    }

    /// agent 实例 v1 表 → v2 表迁移（默认标记列退役；其余字段原样）。
    /// native_db `migrate` 自扫描同 id 旧版本表，无旧表/空表即 Ok；事务内完成。
    fn migrate_agent_instances(&self) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db
            .rw_transaction()
            .map_err(db_err("开启 agent 实例迁移事务"))?;
        rw.migrate::<AgentInstanceRecord>()
            .map_err(db_err("迁移 agent 实例记录"))?;
        rw.commit().map_err(db_err("提交 agent 实例迁移事务"))?;
        Ok(())
    }

    /// 打开 workspace 库；打开点并列两族启动标定：change run（含
    /// `active_phase` 悬挂）与 agent 轮 `running` 残留。
    pub fn open_workspace(path: &Path) -> Result<Self, StoreError> {
        let store = Self::open_workspace_probed(path)?;
        let now = now_millis();
        let _ = store.calibrate_interrupted_runs(now);
        let _ = store.calibrate_interrupted_agent_turns(now);
        Ok(store)
    }

    /// 打开路径的格式版本探测与旧库作废重建
    fn open_workspace_probed(path: &Path) -> Result<Self, StoreError> {
        if is_blank_db_file(path) {
            // ① 全新库（文件缺失 / 空文件）：create + 写标记得就绪直进
            let store = Self::open_with(path, workspace_models(), DbDimension::Workspace)?;
            store.write_workspace_format()?;
            return Ok(store);
        }
        let store = Self::open_with(path, workspace_models(), DbDimension::Workspace)?;
        match store.workspace_format_version()? {
            // ② 标记一致（或更高）：照常就绪（幂等路径，零作废）
            Some(version) if version >= WORKSPACE_STORE_FORMAT_VERSION => Ok(store),
            // 标记缺失（旧 name 主键形态库）/ 低于当前：旧库整体作废并重建
            _ => {
                drop(store); // 释放 redb 文件句柄后方可删除
                std::fs::remove_file(path).map_err(|e| {
                    StoreError::Db(format!(
                        "作废旧 workspace 库 {} 失败（文件删除失败）: {e}",
                        path.display()
                    ))
                })?;
                let rebuilt = Self::open_with(path, workspace_models(), DbDimension::Workspace)?;
                rebuilt.write_workspace_format()?;
                Ok(rebuilt)
            }
        }
    }

    /// 读库级格式版本标记（[`StoreMetaRecord`] 固定单键 `"format"`）；标记
    /// 缺失（旧形态库 / 全新库）→ `None`。
    fn workspace_format_version(&self) -> Result<Option<u32>, StoreError> {
        let db = self.db()?;
        let r = db.r_transaction().map_err(db_err("开启读事务"))?;
        let hit: Option<StoreMetaRecord> = r
            .get()
            .primary(WORKSPACE_STORE_FORMAT_KEY)
            .map_err(db_err("读取格式版本标记"))?;
        Ok(hit.map(|record| record.format_version))
    }

    /// 写库级格式版本标记（固定单键 `"format"`，幂等覆写）。
    fn write_workspace_format(&self) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        rw.upsert(StoreMetaRecord {
            key: WORKSPACE_STORE_FORMAT_KEY.to_owned(),
            format_version: WORKSPACE_STORE_FORMAT_VERSION,
        })
        .map_err(db_err("写入格式版本标记"))?;
        rw.commit().map_err(db_err("提交格式版本标记事务"))?;
        Ok(())
    }

    /// 打开（不存在则创建）db 收口：`create_dir_all` 父目录 → 不存在（或空
    /// 文件）则 native_db create → 存在则以 native_db open。打不开即 Err
    /// （dev-team 据此 fail fast）。「空文件视同不存在」语义保留——全新文件组
    /// 冷启动零迁移；本函数只做建 / 开分支，workspace 库的格式版本探测与作废
    /// 重建驻 [`Store::open_workspace_probed`]（全局库零探测）。
    fn open_with(
        path: &Path,
        models: &'static Models,
        dimension: DbDimension,
    ) -> Result<Self, StoreError> {
        // native_db 建文件不建父目录，首启必须补齐；裸文件名（无父目录）跳过
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    StoreError::Db(format!("创建 db 父目录 {} 失败: {e}", parent.display()))
                })?;
            }
        }
        // 空文件视同不存在（redb 语义：空文件初始化为新库；中断首启的残照）
        if is_blank_db_file(path) {
            let db = Builder::new()
                .create(models, path)
                .map_err(|e| StoreError::Db(format!("创建 {} 失败: {e}", path.display())))?;
            return Ok(Self {
                db: RwLock::new(Some(Arc::new(db))),
                dimension,
            });
        }
        let db = Builder::new().open(models, path).map_err(|e| {
            StoreError::Db(format!(
                "打开 {} 失败: {e}（无法识别的 db 格式）",
                path.display()
            ))
        })?;
        Ok(Self {
            db: RwLock::new(Some(Arc::new(db))),
            dimension,
        })
    }

    /// canonicalize + upsert：已存在 → 原记录原样返回（保留 `added_at`，
    /// 不刷新任何时间戳）；新建 → `added_at` 取 now。返回落库后的记录
    /// （canonical root，前端以此为当前根，展示与库内 key 同源）。
    pub fn add_workspace(&self, root: &Path) -> Result<WorkspaceRecord, StoreError> {
        let key = canonical::canonical_key(root)
            .map_err(StoreError::Canonicalize)?
            .to_string_lossy()
            .into_owned();
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let stored: Option<WorkspaceRecord> = rw
            .get()
            .primary(key.as_str())
            .map_err(db_err("读取已有记录"))?;
        let record = match stored {
            // 等价路径已入库：原记录原样返回（无时间戳可刷新）
            Some(record) => record,
            None => {
                let record = WorkspaceRecord::from_root(&key, now_millis());
                rw.insert(record.clone()).map_err(db_err("写入记录"))?;
                record
            }
        };
        rw.commit().map_err(db_err("提交 add_workspace 事务"))?;
        Ok(record)
    }

    /// 清单：主键（canonical root）自然序（native_db 主键迭代序，字典序升序）。
    /// 顺序与打开/添加时间无关，稳定可复现——sidebar 清单不因使用而重排。
    pub fn list_workspaces(&self) -> Result<Vec<WorkspaceRecord>, StoreError> {
        Ok(self
            .read_all::<WorkspaceRecord>("遍历清单")?
            .into_iter()
            .collect())
    }

    /// 按 canonical key 删除（含消失目录的回退匹配）；miss 幂等 `Ok(false)`。
    pub fn remove_workspace(&self, root: &Path) -> Result<bool, StoreError> {
        let Some(key) = self.resolve_key(root)? else {
            return Ok(false);
        };
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let stored: Option<WorkspaceRecord> =
            rw.get().primary(key.as_str()).map_err(db_err("读取记录"))?;
        let Some(record) = stored else {
            return Ok(false); // 解析与删除之间被移除：miss 幂等
        };
        rw.remove(record).map_err(db_err("删除记录"))?;
        rw.commit().map_err(db_err("提交 remove_workspace 事务"))?;
        Ok(true)
    }

    // --- agent 会话域（会话一等公民：write-through 原子操作 + 查询/聚合现算
    // + 对账重导显式入口）-----------------------------------------------

    /// 会话行落库（id 来自 core 铸造，字符串主键直用）。
    pub fn create_session(&self, session: &SessionRecord) -> Result<SessionRecord, StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        rw.insert(session.clone()).map_err(db_err("写入会话记录"))?;
        rw.commit().map_err(db_err("提交 create_session 事务"))?;
        Ok(session.clone())
    }

    /// 主键直查会话（Continue 校验与装配消费）。
    pub fn find_session(&self, session_id: &str) -> Result<Option<SessionRecord>, StoreError> {
        let db = self.db()?;
        let r = db.r_transaction().map_err(db_err("开启读事务"))?;
        let hit: Option<SessionRecord> = r
            .get()
            .primary(session_id)
            .map_err(db_err("读取会话记录"))?;
        Ok(hit)
    }

    /// 会话轮行（按 session 圈定）：单查装配的轮行来源。孤儿轮行
    /// （`session_id` 为 None）不出任何会话清单——谓词逐字同清单面。
    /// 发起顺序排序收口在 [`assemble_summary`]，此处不排序。
    fn list_agent_turns(&self, session_id: &str) -> Result<Vec<TurnSummary>, String> {
        Ok(self
            .read_all::<AgentRunRecord>("遍历轮统计行")
            .map_err(|e| e.to_string())?
            .iter()
            .filter(|run| run.session_id.as_deref() == Some(session_id))
            .map(turn_summary)
            .collect())
    }

    /// 会话单查装配：主键直查行 + 本会话轮行 + 本会话事件 + 快照行 → 聚合组装。
    /// 查无此 id 返回 `Ok(None)`，由 port 层映射为显式 Err（单查语义分层）；无快照
    /// 行 → `preamble = None`（不现算、不伪造）。
    pub fn find_session_summary(&self, session_id: &str) -> Result<Option<SessionSummary>, String> {
        let Some(session) = self.find_session(session_id).map_err(|e| e.to_string())? else {
            return Ok(None);
        };
        let turns = self.list_agent_turns(session_id)?;
        let events = self.list_session_events(session_id)?;
        let preamble = self
            .find_session_preamble(session_id)
            .map_err(|e| e.to_string())?
            .map(|record| SessionPreambleInfo {
                saved_at: record.saved_at,
                content: record.content,
            });
        assemble_summary(&session, turns, events, preamble).map(Some)
    }

    /// 轮统计行 begin：写事务内 `max(id)+1` 分配（与插入原子，首行 id=1），
    /// `session_id` 挂 core 会话、`running` 初值，返回含 id 的记录。
    pub fn begin_agent_turn(
        &self,
        session_id: &str,
        started_at: i64,
    ) -> Result<AgentRunRecord, StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        // 主键自然序表尾即最大 id（双向迭代 next_back，与旧 last()+1 同口径）
        let next_id = match rw
            .scan()
            .primary::<AgentRunRecord>()
            .map_err(db_err("读取最大 id"))?
            .all()
            .map_err(db_err("读取最大 id"))?
            .next_back()
        {
            Some(Ok(record)) => record.id + 1,
            Some(Err(e)) => return Err(StoreError::Db(format!("读取最大 id: {e}"))),
            None => 1,
        };
        let record = AgentRunRecord {
            id: next_id,
            session_id: Some(session_id.to_owned()),
            status: agent::AgentRunStatus::Running,
            started_at,
            finished_at: None,
            num_turns: None,
            cost_usd: None,
            duration_ms: None,
            error: None,
        };
        rw.insert(record.clone()).map_err(db_err("写入轮记录"))?;
        rw.commit().map_err(db_err("提交 begin_agent_turn 事务"))?;
        Ok(record)
    }

    /// 密封转录追加：单事务写入；`event_key` 由 `hash64(session_id) + seq`
    /// 打包（seq 取自事件本体，不存在「缺 seq」错误路径）。增量防御性忽略
    /// 不产生记录（内核泵只送密封事件，此处为纵深防御——store 中不存在任何
    /// delta 行）。
    pub fn append_session_events(
        &self,
        session_id: &str,
        events: &[AgentEvent],
    ) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        for event in events {
            if event.kind.is_delta() {
                continue; // 增量永不见（碎事件根因的落库半边修复）
            }
            let record = SessionEventRecord::new(session_id, event.clone());
            rw.insert(record).map_err(db_err("写入转录事件"))?;
        }
        rw.commit().map_err(db_err("提交转录追加事务"))?;
        Ok(())
    }

    /// 会话转录续排基点：主键打包键 range 定位该会话最大 event_key（高
    /// 64 位 = `hash64(session_id)`，双向迭代取表尾），返回其 seq + 1；
    /// 无行回 0。同会话多轮共享单调 seq 空间的读半边——轮级归零会与既有
    /// 行撞（会话, seq）主键（续注同会话的反馈修复边曾因此必死）。
    pub fn next_session_seq(&self, session_id: &str) -> Result<u64, StoreError> {
        let db = self.db()?;
        let r = db.r_transaction().map_err(db_err("开启读事务"))?;
        let scan = r.scan();
        let primary = scan
            .primary::<SessionEventRecord>()
            .map_err(db_err("扫描会话转录"))?;
        let mut records = primary
            .range(
                pack_session_event_key(session_id, 0)
                    ..=pack_session_event_key(session_id, u64::MAX),
            )
            .map_err(db_err("扫描会话转录"))?;
        match records.next_back() {
            Some(Ok(record)) => Ok(record.seq().saturating_add(1)),
            Some(Err(e)) => Err(StoreError::Db(format!("读取会话最大 seq: {e}"))),
            None => Ok(0),
        }
    }

    /// 轮行终态收口：按 turn id 取行，status / finished_at / 统计 / error
    /// 整组替换（`session_id` / `started_at` 沿用存量行——终态装配侧不携带）。
    pub fn finish_agent_turn(
        &self,
        turn_id: i64,
        record: &AgentRunRecord,
    ) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let mut stored: AgentRunRecord =
            rw.get()
                .primary(turn_id)
                .map_err(db_err("读取轮记录"))?
                .ok_or_else(|| StoreError::Db(format!("轮记录不存在: id={turn_id}")))?;
        stored.status = record.status;
        stored.finished_at = record.finished_at;
        stored.num_turns = record.num_turns;
        stored.cost_usd = record.cost_usd;
        stored.duration_ms = record.duration_ms;
        stored.error = record.error.clone();
        rw.upsert(stored).map_err(db_err("写入轮记录终态"))?;
        rw.commit().map_err(db_err("提交 finish_agent_turn 事务"))?;
        Ok(())
    }

    /// 双 id 映射落库半边 + `updated_at` 刷新（引擎侧标识上报时调用；remote
    /// 为 None 仅刷新时间戳）。会话不存在 `Err`。
    pub fn bind_session_remote(
        &self,
        session_id: &str,
        remote: Option<&str>,
        updated_at: i64,
    ) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let mut stored: SessionRecord = rw
            .get()
            .primary(session_id)
            .map_err(db_err("读取会话记录"))?
            .ok_or_else(|| StoreError::Db(format!("会话不存在: id={session_id}")))?;
        if let Some(remote) = remote {
            stored.engine_session_id = Some(remote.to_owned());
        }
        stored.updated_at = updated_at;
        rw.upsert(stored).map_err(db_err("写入会话记录"))?;
        rw.commit()
            .map_err(db_err("提交 bind_session_remote 事务"))?;
        Ok(())
    }

    /// 会话清单查询核心（全量 / 分页共用）：来源过滤（`source` / `source_ref`
    /// 各自可选）→ `updated_at` 降序稳定序在**行层**排定（并列按 id 降序；排
    /// 序键纯行字段，与装配后排序同序）→ 记 `total`（过滤集全量，分页前计
    /// 数，非本页长度）→ 可选切片 → 只对返回条目现算聚合（轮数 / 累计墙钟自
    /// 轮统计行、累计 token 自转录 TurnDone usage 鸭子类型求和，缺席合法缺省
    /// ——MVP 不维护累计列）。聚合成本随页宽而非会话总量。
    /// 全表读 + 内存过滤——调试页数据量小，与清单读面同哲学。
    fn query_sessions(
        &self,
        source: Option<&str>,
        source_ref: Option<&str>,
        page: Option<(u32, u32)>,
    ) -> Result<(Vec<SessionSummary>, u64), String> {
        let mut sessions: Vec<SessionRecord> = self
            .read_all::<SessionRecord>("遍历会话清单")
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|record| source.is_none_or(|src| record.source == src))
            .filter(|record| {
                source_ref.is_none_or(|reference| record.source_ref.as_deref() == Some(reference))
            })
            .collect();
        sessions.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| b.id.cmp(&a.id))
        });
        let total = sessions.len() as u64;
        let window: &[SessionRecord] = match page {
            None => &sessions,
            Some((offset, limit)) => {
                let start = offset as usize;
                if start >= sessions.len() {
                    &[] // 越界 offset：合法空页，`total` 恒为过滤集全量
                } else {
                    let end = start.saturating_add(limit.min(MAX_SESSION_PAGE_LIMIT) as usize);
                    &sessions[start..end.min(sessions.len())]
                }
            }
        };
        let runs = self
            .read_all::<AgentRunRecord>("遍历轮统计行")
            .map_err(|e| e.to_string())?;
        let mut summaries = Vec::with_capacity(window.len());
        for session in window {
            // 预读 runs 向量内存过滤（勿改成逐会话 `list_agent_turns`——那会把
            // 轮行全表读从一遍变 S 遍）；发起顺序排序收口在 [`assemble_summary`]
            let turns: Vec<TurnSummary> = runs
                .iter()
                .filter(|run| run.session_id.as_deref() == Some(session.id.as_str()))
                .map(turn_summary)
                .collect();
            let events = self.list_session_events(&session.id)?;
            // 清单路径不读快照表：`preamble` 恒 `None`（不是「读了不给」）
            summaries.push(assemble_summary(session, turns, events, None)?);
        }
        Ok((summaries, total))
    }

    /// 会话清单（全量）：与 [`Self::list_sessions_page`] 同一核心、不过滤页
    /// 窗（全量读面——测试对账与既有清单读面消费）。聚合统计现算 + 轮行随行
    /// 返回（发起顺序收口在 [`assemble_summary`]）。
    pub fn list_sessions(
        &self,
        source: Option<&str>,
        source_ref: Option<&str>,
    ) -> Result<Vec<SessionSummary>, String> {
        self.query_sessions(source, source_ref, None)
            .map(|(summaries, _)| summaries)
    }

    /// 会话清单（分页）：`offset` / `limit` 圈定本页，随页返回 [`SessionPage`]
    /// 信封（`total` 为过滤集全量计数）。`limit` 超 [`MAX_SESSION_PAGE_LIMIT`]
    /// 截断、`limit = 0` 返回空页、越界 `offset` 返回空页而 `total` 恒为过滤集
    /// 全量。
    pub fn list_sessions_page(
        &self,
        source: Option<&str>,
        source_ref: Option<&str>,
        offset: u32,
        limit: u32,
    ) -> Result<SessionPage, String> {
        let (sessions, total) = self.query_sessions(source, source_ref, Some((offset, limit)))?;
        Ok(SessionPage { sessions, total })
    }

    /// 转录重放
    pub fn list_session_events(&self, session_id: &str) -> Result<Vec<AgentEvent>, String> {
        let db = self.db().map_err(|e| e.to_string())?;
        let r = db
            .r_transaction()
            .map_err(|e| db_err("开启读事务")(e).to_string())?;
        let scan = r
            .scan()
            .secondary::<SessionEventRecord>(SessionEventRecordKey::session_id)
            .map_err(|e| db_err("按会话索引读取转录")(e).to_string())?;
        let records = scan
            .range(session_id.to_owned()..=session_id.to_owned())
            .map_err(|e| db_err("按会话索引范围读取转录")(e).to_string())?;
        let mut events = Vec::new();
        for record in records {
            let record = record.map_err(|e| db_err("读取会话转录")(e).to_string())?;
            let event = record
                .event()
                .map_err(|e| db_err("解码会话转录事件")(e).to_string())?;
            events.push(event);
        }
        events.sort_by_key(|event| event.seq);
        Ok(events)
    }

    /// 对账纠偏重导显式入口
    pub fn reconcile_session_stats(&self, session_id: &str) -> Result<SessionStats, String> {
        let events = self.list_session_events(session_id)?;
        let mut turn_count: u64 = 0;
        let mut durations: Vec<Option<u64>> = Vec::new();
        for event in &events {
            if let AgentEventKind::TurnDone { duration_ms, .. } = &event.kind {
                turn_count += 1;
                durations.push(*duration_ms);
            }
        }
        let total_duration_ms = sum_present(durations.into_iter());
        Ok(SessionStats {
            turn_count,
            total_duration_ms,
            input_tokens: sum_usage_tokens(&events, "input_tokens"),
            output_tokens: sum_usage_tokens(&events, "output_tokens"),
            cached_input_tokens: sum_usage_tokens(&events, "cached_input_tokens"),
            cache_creation_input_tokens: sum_usage_tokens(&events, "cache_creation_input_tokens"),
        })
    }

    /// explore 清单
    pub fn list_explore_records(&self, root: &str) -> Result<Vec<ExploreRecord>, StoreError> {
        let mut records: Vec<ExploreRecord> = self
            .read_all::<ExploreRecord>("遍历探索清单")?
            .into_iter()
            .filter(|record| record.root == root)
            .collect();
        records.sort_by_key(|record| std::cmp::Reverse(record.id));
        Ok(records)
    }

    /// 按归属与名称寻址单条 explore 记录（详情页按展示名寻址）。
    pub fn find_explore_record(
        &self,
        root: &str,
        name: &str,
    ) -> Result<Option<ExploreRecord>, StoreError> {
        Ok(self
            .list_explore_records(root)?
            .into_iter()
            .find(|record| record.name == name))
    }

    /// 新建 explore 记录：`Some(name)` = 既有显式名建档（导入绑定路径——校验
    /// / 查重 / `title = name` 建档逐行为零变化）；`None` = 占位建档——写事务
    /// 内铸造占位名 `draft-<epoch-millis>`（kebab 合法：首段字母、次段数字；
    /// 基值 `now_millis()` 一次调用，撞名以事务内同 root 同名扫描判重、命中
    /// 单调 +1 重试——不依赖事务外时钟推进）与临时标题
    /// `<yyyy-MM-dd HH:mm:ss>-分析中`（UTC，同一基值派生，纯展示装饰，后续经
    /// `set_explore_title` 回填覆盖）。占位名从未落盘——store 层零磁盘操作
    /// 不变。两种建档同事务预建**空会话**（无轮、无引擎句柄）并把其 id 回写
    /// 进 `session_id`——记录建档即有会话归属，详情页打开即可重放/续发，首条
    /// 提问以 `Continue` 开启该会话的首轮（见 `compose::begin` 未开轮分支）。
    /// 两行同事务：失败不留半边（记录与会话要么都在、要么都不在）。
    pub fn create_explore_record(
        &self,
        root: &str,
        name: Option<&str>,
    ) -> Result<ExploreRecord, StoreError> {
        if let Some(name) = name {
            check_explore_name(name)?;
            if self.find_explore_record(root, name)?.is_some() {
                return Err(StoreError::Db(format!(
                    "记录已存在: root={root:?} name={name:?}"
                )));
            }
        }
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let next_id = match rw
            .scan()
            .primary::<ExploreRecord>()
            .map_err(db_err("读取最大 id"))?
            .all()
            .map_err(db_err("读取最大 id"))?
            .next_back()
        {
            Some(Ok(record)) => record.id + 1,
            Some(Err(e)) => return Err(StoreError::Db(format!("读取最大 id: {e}"))),
            None => 1,
        };
        let now = now_millis();
        let mut record = match name {
            Some(name) => ExploreRecord::new(root, name, now),
            None => {
                // 占位建档：写事务内铸造占位名（同 root 同名扫描判重 + 单调
                // +1 兜底）+ 临时标题（同基值派生，覆盖 `ExploreRecord::new`
                // 的 `title = name` 缺省）
                let taken: HashSet<String> = rw
                    .scan()
                    .primary::<ExploreRecord>()
                    .map_err(db_err("扫描探索记录"))?
                    .all()
                    .map_err(db_err("扫描探索记录"))?
                    .collect::<native_db::db_type::Result<Vec<_>>>()
                    .map_err(db_err("扫描探索记录"))?
                    .into_iter()
                    .filter(|record| record.root == root)
                    .map(|record| record.name)
                    .collect();
                let mut candidate = now;
                let placeholder = loop {
                    let name = format!("{EXPLORE_PLACEHOLDER_PREFIX}{candidate}");
                    if !taken.contains(&name) {
                        break name;
                    }
                    candidate += 1;
                };
                let mut record = ExploreRecord::new(root, &placeholder, now);
                record.title = format!("{}-分析中", format_utc_seconds(now));
                record
            }
        };
        record.id = next_id;
        let session = empty_explore_session(&record);
        record.session_id = Some(session.id.clone());
        rw.insert(record.clone()).map_err(db_err("写入探索记录"))?;
        rw.insert(session).map_err(db_err("写入探索空会话"))?;
        rw.commit()
            .map_err(db_err("提交 create_explore_record 事务"))?;
        Ok(record)
    }

    /// in-place 改名（保主键 → 保 `session_id` 指针与会话链绑定），刷新 `updated_at`；
    /// 目标名已存在 → `Err`。目标名校验为 kebab-case + 长度 ≤128（与建档同
    /// 口径）。删 + 重建会分配新主键导致链断，改名必须 in-place。
    pub fn rename_explore_record(
        &self,
        root: &str,
        name: &str,
        new_name: &str,
    ) -> Result<ExploreRecord, StoreError> {
        check_explore_name(new_name)?;
        if new_name != name && self.find_explore_record(root, new_name)?.is_some() {
            return Err(StoreError::Db(format!(
                "目标名已存在: root={root:?} name={new_name:?}"
            )));
        }
        let stored = self
            .find_explore_record(root, name)?
            .ok_or_else(|| StoreError::Db(format!("记录不存在: root={root:?} name={name:?}")))?;
        let mut updated = stored;
        updated.name = new_name.to_owned();
        updated.updated_at = now_millis();
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        rw.upsert(updated.clone()).map_err(db_err("写入探索记录"))?;
        rw.commit()
            .map_err(db_err("提交 rename_explore_record 事务"))?;
        Ok(updated)
    }

    /// 删除 explore 记录
    pub fn delete_explore_record(&self, root: &str, name: &str) -> Result<bool, StoreError> {
        let Some(record) = self.find_explore_record(root, name)? else {
            return Ok(false);
        };
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let pointer = record.session_id.as_deref();
        let source_ref = record.id.to_string();
        let bound_sessions: Vec<SessionRecord> = rw
            .scan()
            .primary::<SessionRecord>()
            .map_err(db_err("扫描会话清单"))?
            .all()
            .map_err(db_err("扫描会话清单"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描会话清单"))?
            .into_iter()
            .filter(|session| {
                pointer == Some(session.id.as_str())
                    || (session.source == EXPLORE_RUN_SOURCE
                        && session.source_ref.as_deref() == Some(&source_ref))
            })
            .collect();
        for session in &bound_sessions {
            let events: Vec<SessionEventRecord> = rw
                .scan()
                .primary::<SessionEventRecord>()
                .map_err(db_err("扫描会话转录"))?
                .all()
                .map_err(db_err("扫描会话转录"))?
                .collect::<native_db::db_type::Result<Vec<_>>>()
                .map_err(db_err("扫描会话转录"))?
                .into_iter()
                .filter(|event_record| event_record.session_id() == session.id)
                .collect();
            for event_record in events {
                rw.remove(event_record).map_err(db_err("删除转录事件"))?;
            }
            let turns: Vec<AgentRunRecord> = rw
                .scan()
                .primary::<AgentRunRecord>()
                .map_err(db_err("扫描轮统计行"))?
                .all()
                .map_err(db_err("扫描轮统计行"))?
                .collect::<native_db::db_type::Result<Vec<_>>>()
                .map_err(db_err("扫描轮统计行"))?
                .into_iter()
                .filter(|run| run.session_id.as_deref() == Some(session.id.as_str()))
                .collect();
            for turn in turns {
                rw.remove(turn).map_err(db_err("删除轮统计行"))?;
            }
            rw.remove(session.clone()).map_err(db_err("删除会话记录"))?;
        }
        rw.remove(record).map_err(db_err("删除探索记录"))?;
        rw.commit()
            .map_err(db_err("提交 delete_explore_record 事务"))?;
        Ok(true)
    }

    /// 回填标题（title 回填唯一写口，读路径 `read_explore` MUST NOT 写入）：
    /// 按 `(root, name)` 找到记录后 in-place 写 `title` + 刷新 `updated_at`
    /// （保主键 → 保会话链绑定；幂等覆写）。`title` 空白 → `Err`（title 恒
    /// 非空不变量）；记录 miss → `Err`。
    pub fn set_explore_title(
        &self,
        root: &str,
        name: &str,
        title: &str,
    ) -> Result<ExploreRecord, StoreError> {
        if title.trim().is_empty() {
            return Err(StoreError::Db(
                "title 不得为空白（title 恒非空）".to_owned(),
            ));
        }
        let mut updated = self
            .find_explore_record(root, name)?
            .ok_or_else(|| StoreError::Db(format!("记录不存在: root={root:?} name={name:?}")))?;
        updated.title = title.to_owned();
        updated.updated_at = now_millis();
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        rw.upsert(updated.clone()).map_err(db_err("写入探索记录"))?;
        rw.commit().map_err(db_err("提交 set_explore_title 事务"))?;
        Ok(updated)
    }

    /// 回填工作流类型（workflow_type 回填唯一写口，读路径 `read_explore` MUST
    /// NOT 写入）：按 `(root, name)` 找到记录后 in-place 写 `workflow_type`
    /// （落 canonical 小写值）+ 刷新 `updated_at`（保主键 → 保会话链绑定；幂等
    /// 覆写）。非法值（非 `{requirement, test-only}`）→ `Err`；记录 miss →
    /// `Err`。
    pub fn set_explore_workflow_type(
        &self,
        root: &str,
        name: &str,
        workflow_type: &str,
    ) -> Result<ExploreRecord, StoreError> {
        if !is_valid_workflow_type(workflow_type) {
            return Err(StoreError::Db(format!(
                "非法 workflow_type: {workflow_type:?}（合法值: requirement | test-only）"
            )));
        }
        let mut updated = self
            .find_explore_record(root, name)?
            .ok_or_else(|| StoreError::Db(format!("记录不存在: root={root:?} name={name:?}")))?;
        updated.workflow_type = workflow_type.trim().to_ascii_lowercase();
        updated.updated_at = now_millis();
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        rw.upsert(updated.clone()).map_err(db_err("写入探索记录"))?;
        rw.commit()
            .map_err(db_err("提交 set_explore_workflow_type 事务"))?;
        Ok(updated)
    }

    /// promote 打标：in-place 写 `promoted_to = Some(change_id)` + 刷新
    /// `updated_at`（保主键 → 保会话链；记录 MUST NOT 删——promote 是 move
    /// 而非登记，名下会话链随记录存续）。已 promoted 再次打标 → `Err`；记录
    /// miss → `Err`。
    pub fn mark_explore_promoted(
        &self,
        root: &str,
        name: &str,
        change_id: &str,
    ) -> Result<ExploreRecord, StoreError> {
        let mut updated = self
            .find_explore_record(root, name)?
            .ok_or_else(|| StoreError::Db(format!("记录不存在: root={root:?} name={name:?}")))?;
        if updated.promoted_to.is_some() {
            return Err(StoreError::Db(format!(
                "探索记录已转变更: root={root:?} name={name:?} promoted_to={:?}",
                updated.promoted_to
            )));
        }
        updated.promoted_to = Some(change_id.to_owned());
        updated.updated_at = now_millis();
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        rw.upsert(updated.clone()).map_err(db_err("写入探索记录"))?;
        rw.commit()
            .map_err(db_err("提交 mark_explore_promoted 事务"))?;
        Ok(updated)
    }

    /// explore 会话归位
    pub fn ensure_explore_session(
        &self,
        root: &str,
        name: &str,
    ) -> Result<ExploreRecord, StoreError> {
        let mut record = self
            .find_explore_record(root, name)?
            .ok_or_else(|| StoreError::Db(format!("记录不存在: root={root:?} name={name:?}")))?;
        // ① 既有指针仍在
        if let Some(session_id) = record.session_id.as_deref() {
            if self.find_session(session_id)?.is_some() {
                return Ok(record);
            }
        }
        // ② 名下归属会话兜底（含 v3 升级行 / 老前端发起的会话）
        let source_ref = record.id.to_string();
        let bound = self
            .read_all::<SessionRecord>("遍历会话清单")?
            .into_iter()
            .filter(|session| {
                session.source == EXPLORE_RUN_SOURCE
                    && session.source_ref.as_deref() == Some(&source_ref)
            })
            .max_by_key(|session| session.updated_at)
            .map(|session| session.id);
        // ③ 无归属会话 → 预建空会话
        let session_id = match bound {
            Some(id) => id,
            None => {
                let session = empty_explore_session(&record);
                let id = session.id.clone();
                let db = self.db()?;
                let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
                rw.insert(session).map_err(db_err("写入探索空会话"))?;
                rw.commit()
                    .map_err(db_err("提交 ensure_explore_session 建会话事务"))?;
                id
            }
        };
        record.session_id = Some(session_id);
        record.updated_at = now_millis();
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        rw.upsert(record.clone()).map_err(db_err("写入探索记录"))?;
        rw.commit()
            .map_err(db_err("提交 ensure_explore_session 事务"))?;
        Ok(record)
    }

    /// 会话是否**未开轮**：无引擎句柄、无轮行、无转录三者同时成立——即 explore
    /// 建档预建的空会话形态。首轮放行与快照定型凭此判定（与「开过轮但句柄未
    /// 上报」的会话区分开：后者仍走续会话治理，不放宽跨引擎守卫）。
    pub fn is_unstarted_session(&self, session_id: &str) -> Result<bool, StoreError> {
        let record = self
            .find_session(session_id)?
            .ok_or_else(|| StoreError::Db(format!("会话不存在: id={session_id}")))?;
        if record.engine_session_id.is_some() {
            return Ok(false);
        }
        let turns = self.list_agent_turns(session_id).map_err(StoreError::Db)?;
        if !turns.is_empty() {
            return Ok(false);
        }
        let events = self
            .list_session_events(session_id)
            .map_err(StoreError::Db)?;
        Ok(events.is_empty())
    }

    /// 未开轮会话配置定型：首次开轮时把建档占位快照替换为真实装配快照
    /// （engine / model / permission 三面，续会话引擎路由凭此比对）。仅对
    /// [`Self::is_unstarted_session`] 的会话生效，其余（已开轮 / 已定型）
    /// 原样不动（保续话路由稳定）；会话不存在 → `Err`。
    pub fn restamp_session_config(
        &self,
        session_id: &str,
        config: &SessionConfigSnapshot,
    ) -> Result<(), StoreError> {
        if !self.is_unstarted_session(session_id)? {
            return Ok(());
        }
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let mut stored: SessionRecord = rw
            .get()
            .primary(session_id)
            .map_err(db_err("读取会话记录"))?
            .ok_or_else(|| StoreError::Db(format!("会话不存在: id={session_id}")))?;
        stored.config_snapshot = config.clone();
        rw.upsert(stored).map_err(db_err("写入会话快照"))?;
        rw.commit()
            .map_err(db_err("提交 restamp_session_config 事务"))?;
        Ok(())
    }

    /// 会话系统提示词快照拍存（**写一次**语义）：单写事务内先查主键——行已存在
    /// 即返回 `Ok(false)` 且不改写（快照不可变），未命中才写入并返回 `Ok(true)`。
    /// `saved_at` 由本侧时钟取（时间戳归落库侧口径）。MUST NOT 提供更新 / 覆盖 /
    /// 重置 / 删除语义的快照写函数。
    pub fn stamp_session_preamble(
        &self,
        session_id: &str,
        content: &str,
    ) -> Result<bool, StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let stored: Option<SessionPreambleRecord> = rw
            .get()
            .primary(session_id)
            .map_err(db_err("读取会话系统提示词快照"))?;
        if stored.is_some() {
            return Ok(false); // 未提交的写事务随 drop 回滚：写一次即不可变
        }
        rw.insert(SessionPreambleRecord {
            session_id: session_id.to_owned(),
            content: content.to_owned(),
            saved_at: now_millis(),
        })
        .map_err(db_err("写入会话系统提示词快照"))?;
        rw.commit()
            .map_err(db_err("提交 stamp_session_preamble 事务"))?;
        Ok(true)
    }

    /// 主键直查会话系统提示词快照（续轮读回与单查装配消费）；miss → `Ok(None)`
    /// （不伪造空行）。会话清单读面 MUST NOT 调用本方法。
    pub fn find_session_preamble(
        &self,
        session_id: &str,
    ) -> Result<Option<SessionPreambleRecord>, StoreError> {
        let db = self.db()?;
        let r = db.r_transaction().map_err(db_err("开启读事务"))?;
        let hit: Option<SessionPreambleRecord> = r
            .get()
            .primary(session_id)
            .map_err(db_err("读取会话系统提示词快照"))?;
        Ok(hit)
    }

    /// provider 清单：主键 id 升序自然序（稳定可复现）。
    pub fn list_agent_providers(&self) -> Result<Vec<AgentProviderRecord>, StoreError> {
        self.read_all::<AgentProviderRecord>("遍历 provider 清单")
    }

    /// 主键直查 provider（运行发起解析与 save 回填原值消费）。
    pub fn find_agent_provider(&self, id: i64) -> Result<Option<AgentProviderRecord>, StoreError> {
        let db = self.db()?;
        let r = db.r_transaction().map_err(db_err("开启读事务"))?;
        let hit: Option<AgentProviderRecord> =
            r.get().primary(id).map_err(db_err("读取 provider 记录"))?;
        Ok(hit)
    }

    /// provider upsert：id=0 新建（单写事务内 name 查重 + max+1 分配）/
    /// id>0 整行替换（查重排除自身，行须存在）。name 空白 `Err`；重名 `Err`。
    /// 返回落库记录。
    pub fn upsert_agent_provider(
        &self,
        provider: AgentProviderRecord,
    ) -> Result<AgentProviderRecord, StoreError> {
        if provider.name.trim().is_empty() {
            return Err(StoreError::Db("provider 名不得为空白".to_owned()));
        }
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let all: Vec<AgentProviderRecord> = rw
            .scan()
            .primary::<AgentProviderRecord>()
            .map_err(db_err("扫描 provider 清单"))?
            .all()
            .map_err(db_err("扫描 provider 清单"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描 provider 清单"))?;
        if let Some(hit) = all
            .iter()
            .find(|record| record.name == provider.name && record.id != provider.id)
        {
            return Err(StoreError::Db(format!("provider 名已存在: {}", hit.name)));
        }
        let mut record = provider;
        if record.id == 0 {
            // 新建臂：主键自然序表尾 max+1（与插入原子）
            record.id = all.last().map_or(1, |last| last.id + 1);
        } else if !all.iter().any(|stored| stored.id == record.id) {
            // 更新臂：整行替换要求行存在（不隐式插入任意 id）
            return Err(StoreError::Db(format!("provider 不存在: id={}", record.id)));
        }
        rw.upsert(record.clone())
            .map_err(db_err("写入 provider 记录"))?;
        rw.commit()
            .map_err(db_err("提交 upsert_agent_provider 事务"))?;
        Ok(record)
    }

    /// 删除 provider：被任一 agent `provider_id` 引用 → `Err`（含引用方 name
    /// 提示，不级联不删除——引用完整性）；miss 幂等 `Ok(false)`。
    pub fn remove_agent_provider(&self, id: i64) -> Result<bool, StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let stored: Option<AgentProviderRecord> =
            rw.get().primary(id).map_err(db_err("读取 provider 记录"))?;
        let Some(record) = stored else {
            return Ok(false); // miss 幂等
        };
        let referencing: Vec<String> = rw
            .scan()
            .primary::<AgentInstanceRecord>()
            .map_err(db_err("扫描 agent 实例"))?
            .all()
            .map_err(db_err("扫描 agent 实例"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描 agent 实例"))?
            .into_iter()
            .filter(|agent| agent.provider_id == Some(id))
            .map(|agent| agent.name)
            .collect();
        if !referencing.is_empty() {
            return Err(StoreError::Db(format!(
                "provider 被 agent 引用，禁止删除: id={id} 被 [{}] 引用",
                referencing.join("、")
            )));
        }
        rw.remove(record).map_err(db_err("删除 provider 记录"))?;
        rw.commit()
            .map_err(db_err("提交 remove_agent_provider 事务"))?;
        Ok(true)
    }

    /// agent 实例清单：主键 id 升序自然序。
    pub fn list_agent_instances(&self) -> Result<Vec<AgentInstanceRecord>, StoreError> {
        self.read_all::<AgentInstanceRecord>("遍历 agent 实例清单")
    }

    /// 主键直查 agent 实例（显式路径解析消费）。
    pub fn find_agent_instance(&self, id: i64) -> Result<Option<AgentInstanceRecord>, StoreError> {
        let db = self.db()?;
        let r = db.r_transaction().map_err(db_err("开启读事务"))?;
        let hit: Option<AgentInstanceRecord> =
            r.get().primary(id).map_err(db_err("读取 agent 记录"))?;
        Ok(hit)
    }

    /// 默认 agent 候选校验（workspace 默认写入口前置）：实例存在且 engine
    /// 非 Cli（默认仅可落 sdk 实例，防造出必失败的缺省发起路径）。
    pub fn validate_default_agent_instance(&self, id: i64) -> Result<(), StoreError> {
        let instance = self
            .find_agent_instance(id)?
            .ok_or_else(|| StoreError::Db(format!("agent 不存在: id={id}")))?;
        if instance.engine == AgentEngineKind::Cli {
            return Err(StoreError::Db(CLI_TENANT_RETIRED.to_owned()));
        }
        Ok(())
    }

    /// 当前 workspace 默认 agent id（workspace 库单行记录；无行 = 未设置）。
    pub fn default_agent_instance_id(&self) -> Result<Option<i64>, StoreError> {
        let db = self.db()?;
        let r = db.r_transaction().map_err(db_err("开启读事务"))?;
        let hit: Option<WorkspaceDefaultAgentRecord> = r
            .get()
            .primary(WORKSPACE_DEFAULT_AGENT_KEY)
            .map_err(db_err("读取 workspace 默认 agent"))?;
        Ok(hit.map(|record| record.agent_instance_id))
    }

    /// 写入 / 切换当前 workspace 默认 agent（固定单键 upsert，原子覆盖；
    /// 候选存在性与 sdk 校验归命令层前置的
    /// [`Store::validate_default_agent_instance`]）。
    pub fn set_default_agent_instance_id(&self, agent_instance_id: i64) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        rw.upsert(WorkspaceDefaultAgentRecord {
            key: WORKSPACE_DEFAULT_AGENT_KEY.to_owned(),
            agent_instance_id,
        })
        .map_err(db_err("写入 workspace 默认 agent"))?;
        rw.commit()
            .map_err(db_err("提交 workspace 默认 agent 事务"))?;
        Ok(())
    }

    /// 若当前 workspace 默认指向 `agent_instance_id` 则清除该行（删除 agent
    /// 的跨库清理入口；幂等，返回是否实际清除）。
    pub fn clear_default_agent_instance(&self, agent_instance_id: i64) -> Result<bool, StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let hit: Option<WorkspaceDefaultAgentRecord> = rw
            .get()
            .primary(WORKSPACE_DEFAULT_AGENT_KEY)
            .map_err(db_err("读取 workspace 默认 agent"))?;
        let Some(record) = hit else {
            return Ok(false); // 未设置：幂等
        };
        if record.agent_instance_id != agent_instance_id {
            return Ok(false); // 指向他人：不动
        }
        rw.remove(record)
            .map_err(db_err("清除 workspace 默认 agent"))?;
        rw.commit()
            .map_err(db_err("提交 workspace 默认 agent 事务"))?;
        Ok(true)
    }

    /// agent 实例 upsert：id=0 新建（单写事务内 name 查重 + max+1 分配）/
    /// id>0 整行替换（查重排除自身）。
    /// 拒 Cli 双口（design DD5）：① 入参 `engine == Cli` 新建与更新均拒
    /// （[`CLI_TENANT_RETIRED`] 文案）；② 存量行 `engine == Cli` 整行拒
    /// （可读可删不可改，含「改 engine 为 sdk 的整行更新」）。
    /// `engine == Sdk` 时 `provider_id` 必填且引用 provider 须存在（缺失 /
    /// 悬空均 `Err`——`sdk` 唯一活档，存量 `cli` 行 provider 可空只读保留）。
    /// 返回落库记录。
    pub fn upsert_agent_instance(
        &self,
        agent: AgentInstanceRecord,
    ) -> Result<AgentInstanceRecord, StoreError> {
        if agent.name.trim().is_empty() {
            return Err(StoreError::Db("agent 名不得为空白".to_owned()));
        }
        if agent.engine == AgentEngineKind::Cli {
            return Err(StoreError::Db(CLI_TENANT_RETIRED.to_owned()));
        }
        if agent.engine == AgentEngineKind::Sdk && agent.provider_id.is_none() {
            return Err(StoreError::Db(format!(
                "sdk agent 须选择 provider: {}",
                agent.name
            )));
        }
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        if let Some(provider_id) = agent.provider_id {
            let referenced: Option<AgentProviderRecord> = rw
                .get()
                .primary(provider_id)
                .map_err(db_err("读取 provider 记录"))?;
            if referenced.is_none() {
                return Err(StoreError::Db(format!(
                    "agent 引用的 provider 不存在: id={provider_id}"
                )));
            }
        }
        let all: Vec<AgentInstanceRecord> = rw
            .scan()
            .primary::<AgentInstanceRecord>()
            .map_err(db_err("扫描 agent 实例"))?
            .all()
            .map_err(db_err("扫描 agent 实例"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描 agent 实例"))?;
        if let Some(hit) = all
            .iter()
            .find(|record| record.name == agent.name && record.id != agent.id)
        {
            return Err(StoreError::Db(format!("agent 名已存在: {}", hit.name)));
        }
        let mut record = agent;
        match record.id {
            0 => {
                // 新建臂：表尾 max+1 分配
                record.id = all.last().map_or(1, |last| last.id + 1);
            }
            id => {
                // 更新臂：整行替换；存量行 engine == Cli 拒（整行不可改，含
                // 「改 engine 为 sdk 的整行更新」——入口已拒入参 Cli，此处兜
                // 存量行口）
                let stored = all
                    .iter()
                    .find(|record| record.id == id)
                    .ok_or_else(|| StoreError::Db(format!("agent 不存在: id={id}")))?;
                if stored.engine == AgentEngineKind::Cli {
                    return Err(StoreError::Db(CLI_TENANT_RETIRED.to_owned()));
                }
            }
        }
        rw.upsert(record.clone())
            .map_err(db_err("写入 agent 记录"))?;
        rw.commit()
            .map_err(db_err("提交 upsert_agent_instance 事务"))?;
        Ok(record)
    }

    /// 删除 agent 实例（全局库单行）：miss 幂等 `Ok(false)`。跨 workspace 的
    /// 默认选择清理由 [`WorkspaceStores::remove_agent_instance`] 编排（先清
    /// 引用再删本行），本方法只管本库。
    pub fn remove_agent_instance(&self, id: i64) -> Result<bool, StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let stored: Option<AgentInstanceRecord> =
            rw.get().primary(id).map_err(db_err("读取 agent 记录"))?;
        let Some(record) = stored else {
            return Ok(false); // miss 幂等
        };
        rw.remove(record).map_err(db_err("删除 agent 记录"))?;
        rw.commit()
            .map_err(db_err("提交 remove_agent_instance 事务"))?;
        Ok(true)
    }

    // --- change 流程状态域（desktop-change-state-store：建档 / 相位落账 /
    // 回跳 / 步骤审计 / status 翻转；记录 ↔ `workflow::state` 中性类型映射收
    // 本文件单点，design D2）---------------------------------------------

    /// 建档：同 id 记录已存在 → [`StoreError::Conflict`]（**同 id 防御拒绝**，
    /// MUST NOT 静默覆写；id 为写面铸出的身份锚，同 id 再现即铸出点故障）——
    /// 零同名检查：同名 active 拒绝归写面 create 前置扫描（D11，name 无唯一
    /// 约束，归档同名共存合法）。返回落库记录。
    pub fn create_change_record(
        &self,
        record: ChangeStateRecord,
    ) -> Result<ChangeStateRecord, StoreError> {
        if let Some(existing) = self.find_change_record(&record.id)? {
            return Err(StoreError::Conflict(format!(
                "change 已存在同 id 建档记录（身份锚不可覆写）: {}",
                existing.id
            )));
        }
        let stored = ChangeRecord {
            id: record.id.clone(),
            name: record.name.clone(),
            title: record.title.clone(),
            workflow_type: record.workflow_type,
            created_at: record.created_at,
            status: record.status,
            archived_at: record.archived_at,
            active_phase: record.active_phase.map(change_active_phase_stored),
            worktree: record.worktree,
            base_commit: record.base_commit,
            exec_root: record.exec_root,
        };
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        rw.insert(stored.clone()).map_err(db_err("写入建档记录"))?;
        rw.commit()
            .map_err(db_err("提交 create_change_record 事务"))?;
        Ok(change_state(&stored))
    }

    /// 补偿删除（create 双写 fs 半边失败回滚面，design D5）：按 id 删除本次
    /// 自插行；miss 幂等 `Ok(false)`。
    pub fn delete_change_record(&self, id: &str) -> Result<bool, StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let stored: Option<ChangeRecord> = rw.get().primary(id).map_err(db_err("读取建档记录"))?;
        let Some(record) = stored else {
            return Ok(false); // miss 幂等
        };
        rw.remove(record).map_err(db_err("删除建档记录"))?;
        rw.commit()
            .map_err(db_err("提交 delete_change_record 事务"))?;
        Ok(true)
    }

    /// 级联删除（用户删除面，desktop-change-delete）：单写事务内按 change id
    /// 清空该 change 的全部流程状态行——`ChangeRecord` 主行 + 相位评估条目
    /// （`PhaseRecord`）及其 checklist 子行 + 步骤审计（`StepRecord`）+ run
    /// 运行史三表（`RunRecord` / `RunNodeRecord` / `RunEdgeRecord`）。miss 幂
    /// 等 `Ok(false)`（不开写）。
    ///
    /// **会话留痕不删**：`SessionRecord` / `SessionEventRecord` /
    /// `AgentRunRecord` 是审计面（`source_ref` 携 change id），删除 change 后
    /// 按 `sessionId` 直查仍可达；与 `delete_explore_record` 的会话级联口径
    /// 刻意不同（explore 记录是会话的归属主体，change 不是）。
    ///
    /// 与补偿删除 `delete_change_record` 职责分立：本函数不参与 create 回滚
    /// 链（补偿面只该删本次自插的单行，零级联）。
    pub fn delete_change_cascade(&self, id: &str) -> Result<bool, StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let stored: Option<ChangeRecord> = rw.get().primary(id).map_err(db_err("读取建档记录"))?;
        let Some(record) = stored else {
            return Ok(false); // miss 幂等
        };
        // 相位条目先读（主键自然序），checklist 子行按 phase_id 命中删除
        let phases: Vec<PhaseRecord> = rw
            .scan()
            .primary::<PhaseRecord>()
            .map_err(db_err("扫描评估条目"))?
            .all()
            .map_err(db_err("扫描评估条目"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描评估条目"))?
            .into_iter()
            .filter(|phase| phase.change_id == id)
            .collect();
        let phase_ids: HashSet<i64> = phases.iter().map(|phase| phase.id).collect();
        let mut checklist: Vec<ChecklistItemRecord> = rw
            .scan()
            .primary::<ChecklistItemRecord>()
            .map_err(db_err("扫描检查项子行"))?
            .all()
            .map_err(db_err("扫描检查项子行"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描检查项子行"))?;
        checklist.retain(|item| phase_ids.contains(&item.phase_id));
        let steps: Vec<StepRecord> = rw
            .scan()
            .primary::<StepRecord>()
            .map_err(db_err("扫描步骤审计行"))?
            .all()
            .map_err(db_err("扫描步骤审计行"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描步骤审计行"))?
            .into_iter()
            .filter(|step| step.change_id == id)
            .collect();
        let runs: Vec<RunRecord> = rw
            .scan()
            .primary::<RunRecord>()
            .map_err(db_err("扫描 run 运行史"))?
            .all()
            .map_err(db_err("扫描 run 运行史"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描 run 运行史"))?
            .into_iter()
            .filter(|run| run.change_id == id)
            .collect();
        let nodes: Vec<RunNodeRecord> = rw
            .scan()
            .primary::<RunNodeRecord>()
            .map_err(db_err("扫描 run 节点行"))?
            .all()
            .map_err(db_err("扫描 run 节点行"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描 run 节点行"))?
            .into_iter()
            .filter(|node| node.change_id == id)
            .collect();
        let edges: Vec<RunEdgeRecord> = rw
            .scan()
            .primary::<RunEdgeRecord>()
            .map_err(db_err("扫描 run 边行"))?
            .all()
            .map_err(db_err("扫描 run 边行"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描 run 边行"))?
            .into_iter()
            .filter(|edge| edge.change_id == id)
            .collect();
        for item in checklist {
            rw.remove(item).map_err(db_err("删除检查项子行"))?;
        }
        for phase in phases {
            rw.remove(phase).map_err(db_err("删除评估条目"))?;
        }
        for step in steps {
            rw.remove(step).map_err(db_err("删除步骤审计行"))?;
        }
        for node in nodes {
            rw.remove(node).map_err(db_err("删除 run 节点行"))?;
        }
        for edge in edges {
            rw.remove(edge).map_err(db_err("删除 run 边行"))?;
        }
        for run in runs {
            rw.remove(run).map_err(db_err("删除 run 运行史"))?;
        }
        rw.remove(record).map_err(db_err("删除建档记录"))?;
        rw.commit()
            .map_err(db_err("提交 delete_change_cascade 事务"))?;
        Ok(true)
    }

    /// 主键 id 直查建档记录（`None` = 未建档——不再有文档形态语义）。
    pub fn find_change_record(&self, id: &str) -> Result<Option<ChangeStateRecord>, StoreError> {
        let db = self.db()?;
        let r = db.r_transaction().map_err(db_err("开启读事务"))?;
        let hit: Option<ChangeRecord> = r.get().primary(id).map_err(db_err("读取建档记录"))?;
        Ok(hit.as_ref().map(change_state))
    }

    /// 建档全量：主键 id 自然序（uuid v7 时间序 ≈ 建档序）。
    pub fn list_change_records(&self) -> Result<Vec<ChangeStateRecord>, StoreError> {
        Ok(self
            .read_all::<ChangeRecord>("遍历建档清单")?
            .iter()
            .map(change_state)
            .collect())
    }

    /// 开相：单写事务内 attempt 推导（该相位既有条目数 + 1）+ active_phase
    /// 写入；change miss → [`StoreError::NotFound`]。active_phase 无条件覆写
    ///（与既往 phase_start 定点写语义一致）。
    pub fn start_change_phase(
        &self,
        change_id: &str,
        phase: &str,
        now: i64,
    ) -> Result<PhaseStartState, StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let mut stored: ChangeRecord = rw
            .get()
            .primary(change_id)
            .map_err(db_err("读取建档记录"))?
            .ok_or_else(|| StoreError::NotFound(format!("change 不存在: {change_id}")))?;
        let attempt = rw
            .scan()
            .primary::<PhaseRecord>()
            .map_err(db_err("扫描评估条目"))?
            .all()
            .map_err(db_err("扫描评估条目"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描评估条目"))?
            .into_iter()
            .filter(|record| record.change_id == change_id && record.phase == phase)
            .count() as u32
            + 1;
        stored.active_phase = Some(ChangeActivePhase {
            phase: phase.to_owned(),
            attempt,
            start_at: now,
        });
        rw.upsert(stored).map_err(db_err("写入开相状态"))?;
        rw.commit()
            .map_err(db_err("提交 start_change_phase 事务"))?;
        Ok(PhaseStartState {
            attempt,
            start_at: now,
        })
    }

    /// 相位落账单事务原子（design AC-2）：PhaseRecord 落行（id 写事务内
    /// max+1）+ checklist 子行落行 + active_phase 清位 + `(change_id, phase,
    /// attempt)` 写事务内查重；change miss / active_phase 不匹配 →
    /// [`StoreError::NotFound`]，重复落账 → [`StoreError::Conflict`]。任一环
    /// 节失败整体回滚零残留。
    pub fn log_change_phase(&self, command: &PhaseLogCommand) -> Result<u32, StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let mut change_row: ChangeRecord = rw
            .get()
            .primary(command.change_id.as_str())
            .map_err(db_err("读取建档记录"))?
            .ok_or_else(|| StoreError::NotFound(format!("change 不存在: {}", command.change_id)))?;
        // active_phase 匹配复核（事务内权威；start_at 随行兜底）
        let active_start_at = change_row
            .active_phase
            .as_ref()
            .filter(|active| active.phase == command.phase)
            .map(|active| active.start_at)
            .ok_or_else(|| {
                StoreError::NotFound(format!(
                    "phase \"{}\" 未开启（active_phase 不匹配），不可落账",
                    command.phase
                ))
            })?;
        let all: Vec<PhaseRecord> = rw
            .scan()
            .primary::<PhaseRecord>()
            .map_err(db_err("扫描评估条目"))?
            .all()
            .map_err(db_err("扫描评估条目"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描评估条目"))?;
        // attempt 事务内推导（该相位既有条目数 + 1）+ 查重（沿 store 唯一性惯例）
        let attempt = all
            .iter()
            .filter(|record| record.change_id == command.change_id && record.phase == command.phase)
            .count() as u32
            + 1;
        if all.iter().any(|record| {
            record.change_id == command.change_id
                && record.phase == command.phase
                && record.attempt == attempt
        }) {
            return Err(StoreError::Conflict(format!(
                "评估条目已存在: change_id={} phase={} attempt={attempt}",
                command.change_id, command.phase
            )));
        }
        // 主键自然序表尾即最大 id（max+1 分配，与插入原子）
        let next_id = all.last().map_or(1, |last| last.id + 1);
        let record = PhaseRecord {
            id: next_id,
            change_id: command.change_id.clone(),
            phase: command.phase.clone(),
            attempt,
            verdict: command.verdict,
            report: command.report.clone(),
            skipped: command.skipped,
            stale: false,
            backtrack_to: None,
            backtrack_reason: None,
            executor_session_id: command.executor_session_id.clone(),
            evaluator_session_id: command.evaluator_session_id.clone(),
            decision_session_id: command.decision_session_id.clone(),
            start_at: command.start_at.or(Some(active_start_at)),
            timestamp: command.timestamp,
        };
        rw.insert(record).map_err(db_err("写入评估条目"))?;
        for (index, item) in command.checklist.iter().enumerate() {
            rw.insert(ChecklistItemRecord::new(
                next_id,
                index as u32,
                item.clone(),
            ))
            .map_err(db_err("写入检查项子行"))?;
        }
        // 落账即收相位（开相才可落账）
        change_row.active_phase = None;
        rw.upsert(change_row).map_err(db_err("清位 active_phase"))?;
        rw.commit().map_err(db_err("提交 log_change_phase 事务"))?;
        Ok(attempt)
    }

    /// 回跳单事务：发起相位最新条目落 backtrack 标记 + 目标相位最新 pass 置
    /// stale（无 pass 条目 no-op 且不传播，沿既往 `mark_phase_stale` 语义）+
    /// `stale_dependents` 闭包全条目置 stale；发起相位无条目 →
    /// [`StoreError::NotFound`]。
    ///
    /// 多处标记落同一行时按主键组装逐位叠加（回跳发起相位常在目标下游闭包
    /// 内——标记行的 `backtrack_to` / `backtrack_reason` 与闭包 stale 翻转同
    /// 行并存，与既往 JSON 载体上标记 + 传播两次读改写的合成终态一致），禁止
    /// 快照克隆整行后推覆写先写标记。
    pub fn apply_change_backtrack(&self, command: &BacktrackCommand) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let rows: Vec<PhaseRecord> = rw
            .scan()
            .primary::<PhaseRecord>()
            .map_err(db_err("扫描评估条目"))?
            .all()
            .map_err(db_err("扫描评估条目"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描评估条目"))?
            .into_iter()
            .filter(|record| record.change_id == command.change_id)
            .collect();
        // 待写集按主键 id 组装：同 id 多处标记在同一克隆行上叠加，后写不再
        // 整行覆写先写；id 序写出（确定性，审计可读）
        let mut updates: BTreeMap<i64, PhaseRecord> = BTreeMap::new();
        // 回跳标记：发起相位最新条目（timestamp 降序取首，并列取落行序后者）
        let latest = rows
            .iter()
            .filter(|record| record.phase == command.phase)
            .max_by_key(|record| (record.timestamp, record.id))
            .ok_or_else(|| {
                StoreError::NotFound(format!(
                    "Phase \"{}\" 没有评估条目，无法设置回溯",
                    command.phase
                ))
            })?;
        let marked = updates.entry(latest.id).or_insert_with(|| latest.clone());
        marked.backtrack_to = Some(command.to.clone());
        marked.backtrack_reason = Some(command.reason.clone());
        // 目标相位最新 pass 置 stale；无 pass 条目 no-op 且不传播
        let target_pass = rows
            .iter()
            .filter(|record| record.phase == command.to && record.verdict == Verdict::Pass)
            .max_by_key(|record| (record.timestamp, record.id));
        if let Some(target) = target_pass {
            updates
                .entry(target.id)
                .or_insert_with(|| target.clone())
                .stale = true;
            for dependent in &command.stale_dependents {
                for row in rows.iter().filter(|record| &record.phase == dependent) {
                    updates.entry(row.id).or_insert_with(|| row.clone()).stale = true;
                }
            }
        }
        for update in updates.into_values() {
            rw.upsert(update).map_err(db_err("写入回跳标记"))?;
        }
        rw.commit()
            .map_err(db_err("提交 apply_change_backtrack 事务"))?;
        Ok(())
    }

    /// decision 槽位幂等挂账：该相位最新条目定点改写；无条目 →
    /// [`StoreError::NotFound`]。
    pub fn amend_change_decision_session(
        &self,
        change_id: &str,
        phase: &str,
        session_id: &str,
    ) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let latest = rw
            .scan()
            .primary::<PhaseRecord>()
            .map_err(db_err("扫描评估条目"))?
            .all()
            .map_err(db_err("扫描评估条目"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描评估条目"))?
            .into_iter()
            .filter(|record| record.change_id == change_id && record.phase == phase)
            .max_by_key(|record| (record.timestamp, record.id))
            .ok_or_else(|| {
                StoreError::NotFound(format!("Phase \"{phase}\" 没有评估条目，无法挂账决策会话"))
            })?;
        let mut marked = latest;
        marked.decision_session_id = Some(session_id.to_owned());
        rw.upsert(marked).map_err(db_err("写入决策槽位"))?;
        rw.commit()
            .map_err(db_err("提交 amend_change_decision_session 事务"))?;
        Ok(())
    }

    /// status 翻转（归档 db 半边）：status=archived + archived_at，并清空
    /// worktree / exec_root 两列（归档即执行锚终结——worktree 已由 archive 相位
    /// Cleanup 移除，残留路径只会在读面上指向不存在的目录）；主键 id 与 name
    /// 均不变；miss → [`StoreError::NotFound`]。
    pub fn set_change_archived(&self, id: &str, archived_at: i64) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let mut stored: ChangeRecord = rw
            .get()
            .primary(id)
            .map_err(db_err("读取建档记录"))?
            .ok_or_else(|| StoreError::NotFound(format!("change 不存在: {id}")))?;
        stored.status = ChangeStatus::Archived;
        stored.archived_at = Some(archived_at);
        stored.worktree = None;
        stored.exec_root = None;
        rw.upsert(stored).map_err(db_err("写入归档状态"))?;
        rw.commit()
            .map_err(db_err("提交 set_change_archived 事务"))?;
        Ok(())
    }

    /// 步骤审计行追加（行 id 写事务内 max+1）。
    pub fn append_change_step(&self, command: &StepCommand) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        // 主键自然序表尾即最大 id（max+1 分配，与插入原子）
        let next_id = match rw
            .scan()
            .primary::<StepRecord>()
            .map_err(db_err("读取最大 id"))?
            .all()
            .map_err(db_err("读取最大 id"))?
            .next_back()
        {
            Some(Ok(record)) => record.id + 1,
            Some(Err(e)) => return Err(StoreError::Db(format!("读取最大 id: {e}"))),
            None => 1,
        };
        let mut record = StepRecord::new(command);
        record.id = next_id;
        rw.insert(record).map_err(db_err("写入步骤审计行"))?;
        rw.commit()
            .map_err(db_err("提交 append_change_step 事务"))?;
        Ok(())
    }

    /// 相位评估史：按 change id 过滤，落行序（id 升序）返回；checklist 子行按
    /// 打包键自然序（= item_index 升序 = evaluator 输出序）内联重组。
    pub fn list_phase_records(&self, change_id: &str) -> Result<Vec<PhaseStateRecord>, StoreError> {
        let mut items: HashMap<i64, Vec<ChecklistItem>> = HashMap::new();
        // 主键自然序读出：同相位子行自然序即打包键序，重组保序直插
        for record in self.read_all::<ChecklistItemRecord>("遍历检查项子行")? {
            items
                .entry(record.phase_id)
                .or_default()
                .push(ChecklistItem {
                    item: record.item,
                    pass: record.pass,
                    evidence: record.evidence,
                });
        }
        Ok(self
            .read_all::<PhaseRecord>("遍历评估条目")?
            .into_iter()
            .filter(|record| record.change_id == change_id)
            .map(|record| PhaseStateRecord {
                checklist: items.remove(&record.id).unwrap_or_default(),
                change_id: record.change_id,
                phase: record.phase,
                attempt: record.attempt,
                verdict: record.verdict,
                report: record.report,
                skipped: record.skipped,
                stale: record.stale,
                backtrack_to: record.backtrack_to,
                backtrack_reason: record.backtrack_reason,
                executor_session_id: record.executor_session_id,
                evaluator_session_id: record.evaluator_session_id,
                decision_session_id: record.decision_session_id,
                start_at: record.start_at,
                timestamp: record.timestamp,
                id: record.id,
            })
            .collect())
    }

    /// 步骤审计枚举：按 change id（可选 run 圈定）过滤，落行序（id 升序）返回。
    pub fn list_change_steps(
        &self,
        change_id: &str,
        run_id: Option<&str>,
    ) -> Result<Vec<StepStateRecord>, StoreError> {
        Ok(self
            .read_all::<StepRecord>("遍历步骤审计行")?
            .into_iter()
            .filter(|record| record.change_id == change_id)
            .filter(|record| run_id.is_none_or(|run| record.run_id == run))
            .map(|record| StepStateRecord {
                id: record.id,
                run_id: record.run_id,
                change_id: record.change_id,
                step_kind: record.step_kind,
                status: record.status,
                timestamp: record.timestamp,
                summary: record.summary,
                reference: record.reference,
            })
            .collect())
    }

    // --- run 运行史域（unify-run-state-persistence：每 run 两写 / 步整包单
    // 事务 / 启动标定；记录 ↔ `workflow::state` 中性类型映射收本文件单点）--

    /// run 发起落行：同 run_id 冲突 → [`StoreError::Conflict`]；插 running
    /// 行（status=running 起步、无 reason、无收口时刻）。
    pub fn start_change_run(&self, command: &RunStartCommand) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let existing: Option<RunRecord> = rw
            .get()
            .primary(command.run_id.as_str())
            .map_err(db_err("读取 run 记录"))?;
        if existing.is_some() {
            return Err(StoreError::Conflict(format!(
                "run 已存在同 id 记录: {}",
                command.run_id
            )));
        }
        rw.insert(RunRecord::new(command))
            .map_err(db_err("写入 run 记录"))?;
        rw.commit().map_err(db_err("提交 start_change_run 事务"))?;
        Ok(())
    }

    /// run 收口单事务（design D1 / D7）：run 行在案且 running（miss →
    /// [`StoreError::NotFound`]、非 running → [`StoreError::Conflict`]）→
    /// 终态 + reason + finished_at 更新 + `RunNodeRecord` / `RunEdgeRecord` 整包
    /// 插入（整包下标即 emit 序，保序）+ 该 change `active_phase` 清位（悬挂杀
    /// 除）；命令 status 非终态三值（running / interrupted——后者仅标定产生）→
    /// [`StoreError::Conflict`]。任一环节失败整体回滚零残留（无半包节点 / 半包
    /// 边，`active_phase` 原值保留）。
    pub fn finish_change_run(&self, command: &RunFinishCommand) -> Result<(), StoreError> {
        if !matches!(
            command.status,
            RunStatus::Completed | RunStatus::Stopped | RunStatus::Failed
        ) {
            return Err(StoreError::Conflict(format!(
                "run 终态非法: \"{}\"（运行期写路径仅产生 completed / stopped / failed）",
                command.status.as_str()
            )));
        }
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let mut run_row: RunRecord = rw
            .get()
            .primary(command.run_id.as_str())
            .map_err(db_err("读取 run 记录"))?
            .ok_or_else(|| StoreError::NotFound(format!("run 不存在: {}", command.run_id)))?;
        if run_row.status != RunStatus::Running {
            return Err(StoreError::Conflict(format!(
                "run 非运行态不可收口: {}（status={})",
                command.run_id,
                run_row.status.as_str()
            )));
        }
        run_row.status = command.status;
        run_row.reason = command.reason.clone();
        run_row.finished_at = Some(command.finished_at);
        rw.upsert(run_row).map_err(db_err("写入 run 终态"))?;
        let node_records: Vec<RunNodeRecord> = command
            .nodes
            .iter()
            .enumerate()
            .map(|(node_seq, entry)| {
                RunNodeRecord::new(
                    &command.run_id,
                    &command.change_id,
                    node_seq as u64,
                    entry,
                    command.finished_at,
                )
            })
            .collect();
        // 整包不变量（AC-3 / AC-5）：节点身份键在本 run 内稳定唯一、边端点必须落
        // 在本包节点集内——破例即整体拒绝（无半包节点 / 半包边落库）
        let mut node_ids: HashSet<String> = HashSet::with_capacity(node_records.len());
        for record in &node_records {
            if !node_ids.insert(record.node_id()) {
                return Err(StoreError::Conflict(format!(
                    "run 节点身份键重复: {}（phase / attempt / step / instance_no 须唯一）",
                    record.node_id()
                )));
            }
        }
        for entry in &command.edges {
            if !node_ids.contains(&entry.from_node_key) {
                return Err(StoreError::Conflict(format!(
                    "run 边端点悬空: 源节点 \"{}\" 不在本 run 节点集内",
                    entry.from_node_key
                )));
            }
            if !node_ids.contains(&entry.to_node_key) {
                return Err(StoreError::Conflict(format!(
                    "run 边端点悬空: 目标节点 \"{}\" 不在本 run 节点集内",
                    entry.to_node_key
                )));
            }
        }
        for record in node_records {
            rw.insert(record).map_err(db_err("写入 run 节点整包"))?;
        }
        for (edge_seq, entry) in command.edges.iter().enumerate() {
            rw.insert(RunEdgeRecord::new(
                &command.run_id,
                &command.change_id,
                edge_seq as u64,
                entry,
                command.finished_at,
            ))
            .map_err(db_err("写入 run 边整包"))?;
        }
        // active_phase 清位同事务（悬挂杀除；run 死亡后库 MUST NOT 呈运行中）
        let mut change_row: ChangeRecord = rw
            .get()
            .primary(command.change_id.as_str())
            .map_err(db_err("读取建档记录"))?
            .ok_or_else(|| StoreError::NotFound(format!("change 不存在: {}", command.change_id)))?;
        change_row.active_phase = None;
        rw.upsert(change_row).map_err(db_err("清位 active_phase"))?;
        rw.commit().map_err(db_err("提交 finish_change_run 事务"))?;
        Ok(())
    }

    /// 启动标定（幂等）：读扫——存在 running 残留行或任一
    /// `active_phase=Some` 才开写事务（零残留零写事务）；标定 = 全部 running
    /// 行 → interrupted（`finished_at` = now、记因按「重启标定」定式，附该
    /// change 残留 active_phase 中断语境）+ 全量 `active_phase` 清位；清位与
    /// 记因均按 `change_id` 定位记录（归键换锚不改处置语义）。返回被标定
    /// run_id 清单（corpus / 测试构造中断样本直调，`pub`）。
    pub fn calibrate_interrupted_runs(&self, now: i64) -> Result<Vec<String>, StoreError> {
        // 先读扫（r 事务），后写（rw 事务）——零残留零写事务
        let running: Vec<RunRecord> = self
            .read_all::<RunRecord>("遍历 run 运行史")?
            .into_iter()
            .filter(|record| record.status == RunStatus::Running)
            .collect();
        let hanging: Vec<ChangeRecord> = self
            .read_all::<ChangeRecord>("遍历建档清单")?
            .into_iter()
            .filter(|record| record.active_phase.is_some())
            .collect();
        if running.is_empty() && hanging.is_empty() {
            return Ok(Vec::new());
        }
        // 残留 active_phase 语境（标定记因附「中断于 phase X attempt N」；
        // 语境键 = change id——run 行归属列同锚）
        let hanging_phase: HashMap<&str, &ChangeActivePhase> = hanging
            .iter()
            .filter_map(|record| {
                record
                    .active_phase
                    .as_ref()
                    .map(|active| (record.id.as_str(), active))
            })
            .collect();
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let mut calibrated = Vec::with_capacity(running.len());
        for mut run_row in running {
            run_row.status = RunStatus::Interrupted;
            run_row.finished_at = Some(now);
            run_row.reason = Some(match hanging_phase.get(run_row.change_id.as_str()) {
                Some(active) => format!(
                    "重启标定：桌面进程中断，run 客观已终止（中断于 phase {} attempt {}）",
                    active.phase, active.attempt
                ),
                None => "重启标定：桌面进程中断，run 客观已终止".to_owned(),
            });
            calibrated.push(run_row.run_id.clone());
            rw.upsert(run_row).map_err(db_err("标定 run 中断"))?;
        }
        for mut change_row in hanging {
            change_row.active_phase = None;
            rw.upsert(change_row)
                .map_err(db_err("标定清位 active_phase"))?;
        }
        rw.commit()
            .map_err(db_err("提交 calibrate_interrupted_runs 事务"))?;
        Ok(calibrated)
    }

    /// agent 轮启动标定（幂等）：判据——启动瞬间三张内存注册表（会话 /
    /// 停等 / 引擎实例）必空 ⇒ 残留 `running` 轮在数学上全部可证已死，MUST NOT
    /// 依赖「卡在哪个工具」。扫描面只 `AgentRunRecord.status == Running`——
    /// 不碰 `RunRecord`、不碰 `SessionRecord` 与 sealed 转录。写入 = 状态
    /// `interrupted` + `finished_at` = now + 记因定式；统计三字段不虚构（原样）。
    /// 幂等——零残留零写事务、二次调用零变化、已 `interrupted` 不被二次改写。
    /// 该值是 `AgentRunStatus::Interrupted` 的唯一写入点（运行期写路径 MUST NOT
    /// 产生）。返回被标定轮 id 清单（corpus / 测试构造中断样本直调，`pub`）。
    pub fn calibrate_interrupted_agent_turns(&self, now: i64) -> Result<Vec<i64>, StoreError> {
        // 先读扫（r 事务），后写（rw 事务）——零残留零写事务
        let running: Vec<AgentRunRecord> = self
            .read_all::<AgentRunRecord>("遍历轮统计行")?
            .into_iter()
            .filter(|record| record.status == agent::AgentRunStatus::Running)
            .collect();
        if running.is_empty() {
            return Ok(Vec::new());
        }
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let mut calibrated = Vec::with_capacity(running.len());
        for mut turn_row in running {
            turn_row.status = agent::AgentRunStatus::Interrupted;
            turn_row.finished_at = Some(now);
            turn_row.error = Some("重启标定：桌面进程中断，会话轮客观已终止".to_owned());
            // session_id / started_at / 统计三字段原样带过（不虚构、不重写轮起点）
            calibrated.push(turn_row.id);
            rw.upsert(turn_row).map_err(db_err("标定轮中断"))?;
        }
        rw.commit()
            .map_err(db_err("提交 calibrate_interrupted_agent_turns 事务"))?;
        Ok(calibrated)
    }

    /// run 运行史清单：按 change id 过滤，`started_at` 升序（并列 run_id 稳定
    /// 序，确定可复现）。
    pub fn list_change_runs(&self, change_id: &str) -> Result<Vec<RunStateRecord>, StoreError> {
        let mut runs: Vec<RunStateRecord> = self
            .read_all::<RunRecord>("遍历 run 运行史")?
            .into_iter()
            .filter(|record| record.change_id == change_id)
            .map(|record| RunStateRecord {
                run_id: record.run_id,
                change_id: record.change_id,
                status: record.status,
                reason: record.reason,
                started_at: record.started_at,
                finished_at: record.finished_at,
            })
            .collect();
        runs.sort_by(|a, b| {
            a.started_at
                .cmp(&b.started_at)
                .then(a.run_id.cmp(&b.run_id))
        });
        Ok(runs)
    }

    /// run 执行图节点行：按 run 圈定（`run_id` 二级索引语义），`node_seq` 升序
    /// （= emit 序——同 run 打包键高 64 位恒一致，主键自然序即 node_seq 序）。
    /// 二十一值全词汇零过滤（读面与写面同一份封闭集）。
    pub fn list_run_nodes(&self, run_id: &str) -> Result<Vec<RunNodeStateRecord>, StoreError> {
        let mut records: Vec<RunNodeRecord> = self
            .read_all::<RunNodeRecord>("遍历 run 节点整包")?
            .into_iter()
            .filter(|record| record.run_id == run_id)
            .collect();
        records.sort_by_key(|record| record.node_seq());
        Ok(records
            .into_iter()
            .map(|record| RunNodeStateRecord {
                run_id: record.run_id,
                change_id: record.change_id,
                phase: record.phase,
                attempt: record.attempt,
                step: record.step,
                instance_no: record.instance_no,
                status: record.status,
                session_id: record.session_id,
                detail: record.detail,
                output_ref: record.output_ref,
                started_at: record.started_at,
                ended_at: record.ended_at,
                token_input: record.token_input,
                token_output: record.token_output,
                timestamp: record.timestamp,
            })
            .collect())
    }

    /// run 执行图边行：按 run 全量读（`run_id` 二级索引语义），`edge_seq` 升序
    ///（= emit 序）。
    pub fn list_run_edges(&self, run_id: &str) -> Result<Vec<RunEdgeStateRecord>, StoreError> {
        let mut records: Vec<RunEdgeRecord> = self
            .read_all::<RunEdgeRecord>("遍历 run 边整包")?
            .into_iter()
            .filter(|record| record.run_id == run_id)
            .collect();
        records.sort_by_key(|record| record.edge_seq());
        Ok(records.into_iter().map(edge_state_record).collect())
    }

    /// run 执行图边行后继查询：按源节点身份串读该节点全部出边（`from_node_key`
    /// 二级索引语义，与 [`Store::list_run_edges`] 同口径结果一致）；`edge_seq` 升
    /// 序稳定。
    pub fn list_run_edges_from(
        &self,
        from_node_key: &str,
    ) -> Result<Vec<RunEdgeStateRecord>, StoreError> {
        let mut records: Vec<RunEdgeRecord> = self
            .read_all::<RunEdgeRecord>("遍历 run 边整包")?
            .into_iter()
            .filter(|record| record.from_node_key == from_node_key)
            .collect();
        records.sort_by_key(|record| record.edge_seq());
        Ok(records.into_iter().map(edge_state_record).collect())
    }

    // --- 通知收件箱域（desktop-notification-hub：user 维度全局库；落库 sink 与
    // 命令面共读本组方法；记录 ↔ 载荷映射住 `crate::notification`，本文件零
    // 手抄字段）-----------------------------------------------------------

    /// 通知落库（主键 upsert）：命中同主键 → **只**覆盖 `message` / `body` /
    /// `level`，`read_at` 与 `created_at` 原样保留（重投不复活已读、首次事件
    /// 时刻稳定）；未命中 → 全量插入（`read_at = None`）。
    pub fn publish_notification(&self, notification: &Notification) -> Result<(), StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let stored: Option<NotificationRecord> = rw
            .get()
            .primary(notification.id.as_str())
            .map_err(db_err("读取通知记录"))?;
        let record = match stored {
            Some(existing) => NotificationRecord {
                message: notification.message.clone(),
                body: notification.body.clone(),
                level: notification.level,
                ..existing
            },
            None => NotificationRecord::from_notification(notification),
        };
        rw.upsert(record).map_err(db_err("写入通知记录"))?;
        rw.commit()
            .map_err(db_err("提交 publish_notification 事务"))
    }

    /// 收件箱分页读：只 `kind = Event`（`Feedback` 不进列表），按
    /// `(created_at desc, id asc)` 稳定排序（同毫秒落库的两条靠次级键定序，
    /// 页界不重叠），`total` = Event 全量计数、`limit` 超
    /// [`MAX_NOTIFICATION_PAGE_LIMIT`] 截断、越界 `offset` 返回空页。
    pub fn list_notifications(
        &self,
        offset: u32,
        limit: u32,
    ) -> Result<NotificationPage, StoreError> {
        let mut events: Vec<NotificationRecord> = self
            .read_all::<NotificationRecord>("遍历通知整包")?
            .into_iter()
            .filter(|record| record.kind == NotificationKind::Event)
            .collect();
        events.sort_by(|left, right| {
            right
                .created_at
                .cmp(&left.created_at)
                .then_with(|| left.id.cmp(&right.id))
        });
        let total = events.len() as u32;
        let start = offset as usize;
        let window: &[NotificationRecord] = if start >= events.len() {
            &[]
        } else {
            let end = start.saturating_add(limit.min(MAX_NOTIFICATION_PAGE_LIMIT) as usize);
            &events[start..end.min(events.len())]
        };
        Ok(NotificationPage {
            items: window
                .iter()
                .map(NotificationRecord::to_notification)
                .collect(),
            total,
        })
    }

    /// 未读计数：只数 `kind = Event` 且 `read_at` 为空（与列表口径同源）。
    pub fn unread_notification_count(&self) -> Result<u32, StoreError> {
        let unread = self
            .read_all::<NotificationRecord>("遍历通知整包")?
            .into_iter()
            .filter(|record| record.kind == NotificationKind::Event && record.read_at.is_none())
            .count();
        Ok(unread as u32)
    }

    /// 逐条置已读：只翻 `kind = Event` 且未读的行到 `Some(now)`，未知 id 与
    /// `Feedback` 行忽略（幂等）；返回**提交后**的剩余未读数。
    pub fn mark_notifications_read(&self, ids: &[String]) -> Result<u32, StoreError> {
        let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let now = now_millis();
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let all: Vec<NotificationRecord> = rw
            .scan()
            .primary::<NotificationRecord>()
            .map_err(db_err("扫描通知清单"))?
            .all()
            .map_err(db_err("扫描通知清单"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描通知清单"))?;
        for mut record in all {
            if record.kind != NotificationKind::Event
                || record.read_at.is_some()
                || !wanted.contains(record.id.as_str())
            {
                continue;
            }
            record.read_at = Some(now);
            rw.upsert(record).map_err(db_err("置通知已读"))?;
        }
        rw.commit()
            .map_err(db_err("提交 mark_notifications_read 事务"))?;
        self.unread_notification_count()
    }

    /// 全量置已读（含未加载页）：把全部未读 `kind = Event` 行翻到
    /// `Some(now)`；返回**提交后**的剩余未读数（恒 0）。
    pub fn mark_all_notifications_read(&self) -> Result<u32, StoreError> {
        let now = now_millis();
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let all: Vec<NotificationRecord> = rw
            .scan()
            .primary::<NotificationRecord>()
            .map_err(db_err("扫描通知清单"))?
            .all()
            .map_err(db_err("扫描通知清单"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描通知清单"))?;
        for mut record in all {
            if record.kind != NotificationKind::Event || record.read_at.is_some() {
                continue;
            }
            record.read_at = Some(now);
            rw.upsert(record).map_err(db_err("置通知已读"))?;
        }
        rw.commit()
            .map_err(db_err("提交 mark_all_notifications_read 事务"))?;
        self.unread_notification_count()
    }

    /// 死未读清理（`Finished` 后调用）：同一 run 的 `confirm:*` / `ask:*` 未读
    /// `Event` 行一并置已读——用户在停等点上按停止键时，那条「等你确认」永远
    /// 等不到人。按主键前缀圈定（与「主键即幂等串」同源，零二级索引）；
    /// miss 即零写入（幂等），其他 run 与 `Feedback` 行不受影响。
    pub fn retire_run_notifications(&self, run_id: &str) -> Result<(), StoreError> {
        let confirm_prefix = format!("run:{run_id}:confirm:");
        let ask_prefix = format!("run:{run_id}:ask:");
        let now = now_millis();
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        let all: Vec<NotificationRecord> = rw
            .scan()
            .primary::<NotificationRecord>()
            .map_err(db_err("扫描通知清单"))?
            .all()
            .map_err(db_err("扫描通知清单"))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err("扫描通知清单"))?;
        for mut record in all {
            if record.kind != NotificationKind::Event
                || record.read_at.is_some()
                || !(record.id.starts_with(&confirm_prefix) || record.id.starts_with(&ask_prefix))
            {
                continue;
            }
            record.read_at = Some(now);
            rw.upsert(record).map_err(db_err("置通知已读"))?;
        }
        rw.commit()
            .map_err(db_err("提交 retire_run_notifications 事务"))
    }

    // --- 通知渠道配置域（desktop-notification-hub：user 维度全局库；单行单键，
    // 无凭证字段）-----------------------------------------------------------

    /// 通知渠道配置读面：主键直查（`id` 恒 `wpsCollaboration`）；未配置返回
    /// `Ok(None)`；workspace 库实例因模型组未注册该模型返回 `StoreError::Db`。
    pub fn get_notification_channel(
        &self,
    ) -> Result<Option<NotificationChannelRecord>, StoreError> {
        let db = self.db()?;
        let r = db.r_transaction().map_err(db_err("开启读事务"))?;
        r.get()
            .primary::<NotificationChannelRecord>(NOTIFICATION_CHANNEL_WPS_ID)
            .map_err(db_err("读取通知渠道配置"))
    }

    /// 通知渠道配置保存（主键 upsert，单行覆盖）：不做业务校验（校验在命令层）；
    /// 返回落库记录。
    pub fn save_notification_channel(
        &self,
        record: NotificationChannelRecord,
    ) -> Result<NotificationChannelRecord, StoreError> {
        let db = self.db()?;
        let rw = db.rw_transaction().map_err(db_err("开启写事务"))?;
        rw.upsert(record.clone())
            .map_err(db_err("写入通知渠道配置"))?;
        rw.commit()
            .map_err(db_err("提交 save_notification_channel 事务"))?;
        Ok(record)
    }

    /// 本库已注册模型清单与记录计数
    pub fn list_models(&self) -> Result<Vec<ModelInfo>, StoreError> {
        let db = self.db()?;
        envelope::list_models(db.as_ref(), self.dimension)
    }

    /// 按模型主键自然序分页扫描（`skip(offset).take(limit)`；`limit` 上限
    /// 500 超出截断；未知模型名 Err——含跨维度模型名，维度由实例锁定）。
    /// 返回分页信封（records + total 同一读事务快照）；key/value 均为
    /// JSON 值，native_db 类型不越信封。
    pub fn scan(&self, model: &str, offset: u32, limit: u32) -> Result<RecordsPage, StoreError> {
        let db = self.db()?;
        envelope::scan(db.as_ref(), self.dimension, model, offset, limit)
    }

    /// 本库维度表清单（表名 / 维度 / 计数 / 表介绍）：说明来自 `///` doc 经
    /// `specta` 类型图派生，字段不展开（清单便宜、全量字段白烧上下文）。
    pub fn describe(&self) -> Result<Vec<ModelDoc>, QueryError> {
        let db = self.db().map_err(describe::store_err)?;
        describe::tables(db.as_ref(), self.dimension)
    }

    /// 单表全字段说明（线名 / 渲染类型 / doc）；未知表 `Err` 携本维度候选表名。
    pub fn describe_table(&self, table: &str) -> Result<TableDoc, QueryError> {
        describe::table(self.dimension, table)
    }

    /// 条件取数（过滤 → 排序 → 投影 → 分页）。独立读路径：`limit` 上限
    /// [`query::MAX_QUERY_LIMIT`] 管 agent 表达力，MUST NOT 复用查看页单页上限
    /// `MAX_SCAN_LIMIT`（后者管 IPC 载重）。只读：零写事务，`total` / `matched`
    /// / `records` 同一读事务快照。
    pub fn query(&self, spec: &QuerySpec) -> Result<QueryPage, QueryError> {
        let db = self.db().map_err(describe::store_err)?;
        query::run(db.as_ref(), self.dimension, spec)
    }

    /// 主键自然序全表读出（workspace / run 清单共用）。坏行解码失败显式
    /// `Err`（`collect::<Result<Vec<_>>>()` 首错即止）——读面 MUST NOT 静默
    /// 跳过坏行；调用方按各读面哲学处置（详情聚合侧见 `detail.rs` 的
    /// run 史读面 `?` 透传 / 相位记录降级留痕）。
    fn read_all<T: native_db::ToInput + serde::de::DeserializeOwned>(
        &self,
        context: &'static str,
    ) -> Result<Vec<T>, StoreError> {
        let db = self.db()?;
        let r = db.r_transaction().map_err(db_err("开启读事务"))?;
        r.scan()
            .primary::<T>()
            .map_err(db_err(context))?
            .all()
            .map_err(db_err(context))?
            .collect::<native_db::db_type::Result<Vec<_>>>()
            .map_err(db_err(context))
    }

    /// 解析输入路径为库中已有 key（D1）：canonicalize 主口径；目录已消失
    /// （canonicalize 失败）时回退词法归一化匹配存量 key。未命中返回 None。
    fn resolve_key(&self, root: &Path) -> Result<Option<String>, StoreError> {
        match canonical::canonical_key(root) {
            Ok(canonical) => {
                let key = canonical.to_string_lossy().into_owned();
                Ok(self.contains_key(&key)?.then_some(key))
            }
            Err(_) => Ok(self
                .list_workspaces()?
                .into_iter()
                .map(|record| record.root)
                .find(|stored_key| canonical::matches_lexically(stored_key, root))),
        }
    }

    /// canonical key 是否已入库（命中判定，不取值）。
    fn contains_key(&self, key: &str) -> Result<bool, StoreError> {
        let db = self.db()?;
        let r = db.r_transaction().map_err(db_err("开启读事务"))?;
        let hit: Option<WorkspaceRecord> = r.get().primary(key).map_err(db_err("读取记录"))?;
        Ok(hit.is_some())
    }
}

/// 两级库注册表（挂 Tauri State）：[`WorkspaceStores::global`] → 全局库（user
/// 维度注册表操作面），[`WorkspaceStores::for_root`] → workspace 库（per-root
/// 实例缓存复用）。缓存策略为**进程生命周期常开**（不引入 LRU）：workspace
/// 数量本机个位数，常开使重加同 root 即读即得，并免去驱逐后二次打开的锁竞争
/// 面；`remove_workspace` 不驱逐缓存实例（db 文件保留语义的进程内对应面）。
pub struct WorkspaceStores {
    /// 全局库实例（`data_root/GLOBAL_DB_FILE_NAME`，打开点 fail fast）；`Arc`
    /// 形态使全局库可交会话共享——redb 单进程单句柄，MUST NOT 二次 open
    global: Arc<Store>,
    /// `workspaces/` 子树根（workspace 库文件派生基准，由数据目录根注入）
    workspaces_dir: PathBuf,
    /// per-root 打开实例缓存（canonical root → 实例；缓存锁跨开库持有——
    /// 并发 `for_root` 串行化，同一 db 文件进程内单开硬保证）
    cache: Mutex<HashMap<String, Arc<Store>>>,
    /// 关库闸（退出路径置位）：置位后 `for_root` 不再开新库，避免关库与
    /// 并发开库竞态留下未关句柄。
    closed: AtomicBool,
}

impl WorkspaceStores {
    /// 打开全局库并记录 `workspaces/` 子树根：数据目录根由 desktop-app 注入
    /// （本类型零环境解析）；全局库打开失败 `Err`（setup fail fast 口径同
    /// 既有 `Store::open`）。
    pub fn open(data_root: &Path) -> Result<Self, StoreError> {
        let global = Arc::new(Store::open_global(&data_root.join(GLOBAL_DB_FILE_NAME))?);
        Ok(Self {
            global,
            workspaces_dir: data_root.join(WORKSPACES_DIR_NAME),
            cache: Mutex::new(HashMap::new()),
            closed: AtomicBool::new(false),
        })
    }

    /// 全局库实例（user 维度注册表操作面：workspace 三命令等全局轨）。
    pub fn global(&self) -> &Store {
        self.global.as_ref()
    }

    /// 全局库 `Arc` 出口（交会话共享的唯一形态：与 [`WorkspaceStores::global`]
    /// 同一实例，MUST NOT 二次 `open`）。
    pub fn global_shared(&self) -> Arc<Store> {
        Arc::clone(&self.global)
    }

    /// 按 canonical root 解析 workspace 库实例：root 先经 canonical 口径归一
    /// （dunce，大小写 / 尾分隔符等价路径收敛同键，同根跨重开恒同名），路径
    /// 派生收口单点后开库并缓存复用——同 root 恒返回同一实例（不触发 redb
    /// 文件锁冲突），异根各自独立实例。不校验全局注册表归属：root 恒来自前端
    /// 清单（canonical root），与 cwd 同一信任级别（blank root 在命令层已拦）。
    pub fn for_root(&self, root: &str) -> Result<Arc<Store>, StoreError> {
        let key = canonical::canonical_key(Path::new(root))
            .map_err(StoreError::Canonicalize)?
            .to_string_lossy()
            .into_owned();
        self.open_cached_workspace(&key)
    }

    /// 缓存命中即复用；否则按 canonical key 开 workspace 库并落缓存。
    /// 双检：`close_all` 先置闸再抢同一把 cache 锁——持锁后复核保证关库后
    /// 不会再有新实例落缓存（否则关库会漏掉并发开出来的库）。
    fn open_cached_workspace(&self, key: &str) -> Result<Arc<Store>, StoreError> {
        if self.closed.load(Ordering::Acquire) {
            return Err(StoreError::Closed);
        }
        let mut cache = self.cache.lock().expect("workspace 库缓存锁不可中毒");
        if self.closed.load(Ordering::Acquire) {
            return Err(StoreError::Closed);
        }
        if let Some(store) = cache.get(key) {
            return Ok(store.clone());
        }
        let store = Arc::new(Store::open_workspace(&workspace_db_path(
            &self.workspaces_dir,
            key,
        ))?);
        cache.insert(key.to_owned(), store.clone());
        Ok(store)
    }

    /// 读取 root 对应 workspace 的默认 agent（读语义：库文件缺席即 `None`，
    /// **不新建库文件**）。
    pub fn default_agent_instance_for_root(&self, root: &str) -> Result<Option<i64>, StoreError> {
        if self.closed.load(Ordering::Acquire) {
            return Err(StoreError::Closed);
        }
        let key = canonical::canonical_key(Path::new(root))
            .map_err(StoreError::Canonicalize)?
            .to_string_lossy()
            .into_owned();
        let cached = {
            let cache = self.cache.lock().expect("workspace 库缓存锁不可中毒");
            cache.get(&key).cloned()
        };
        if let Some(store) = cached {
            return store.default_agent_instance_id();
        }
        if !workspace_db_path(&self.workspaces_dir, &key).exists() {
            return Ok(None);
        }
        self.open_cached_workspace(&key)?
            .default_agent_instance_id()
    }

    /// 设置 root 对应 workspace 的默认 agent（写语义：可创建库文件）。
    pub fn set_default_agent_instance_for_root(
        &self,
        root: &str,
        agent_instance_id: i64,
    ) -> Result<(), StoreError> {
        self.for_root(root)?
            .set_default_agent_instance_id(agent_instance_id)
    }

    /// 删除全局 agent：miss 幂等 `Ok(false)`；命中则先清所有可访问 workspace
    /// 库中的默认引用（已注册 + 已缓存；只开已存在库文件、不新建），再删全局
    /// 行——防 agent id 复用后旧默认静默错挂。清理失败中止删除（幂等可重试）。
    pub fn remove_agent_instance(&self, id: i64) -> Result<bool, StoreError> {
        if self.global.find_agent_instance(id)?.is_none() {
            return Ok(false);
        }
        self.clear_default_agent_refs(id)?;
        self.global.remove_agent_instance(id)
    }

    /// 清默认引用：先扫已缓存实例（含已从注册表移除但仍在缓存的工作区），
    /// 再补扫已注册但未打开且库文件存在的工作区；清理面不建库文件。
    fn clear_default_agent_refs(&self, id: i64) -> Result<(), StoreError> {
        let cached: Vec<(String, Arc<Store>)> = {
            let cache = self.cache.lock().expect("workspace 库缓存锁不可中毒");
            cache
                .iter()
                .map(|(key, store)| (key.clone(), Arc::clone(store)))
                .collect()
        };
        for (key, store) in &cached {
            store.clear_default_agent_instance(id).map_err(|error| {
                StoreError::Db(format!(
                    "清理 workspace 默认 agent 引用失败（{key}）: {error}"
                ))
            })?;
        }
        let cached_keys: HashSet<&str> = cached.iter().map(|(key, _)| key.as_str()).collect();
        for record in self.global.list_workspaces()? {
            let key = record.root;
            if cached_keys.contains(key.as_str()) {
                continue;
            }
            if !workspace_db_path(&self.workspaces_dir, &key).exists() {
                continue;
            }
            self.open_cached_workspace(&key)?
                .clear_default_agent_instance(id)
                .map_err(|error| {
                    StoreError::Db(format!(
                        "清理 workspace 默认 agent 引用失败（{key}）: {error}"
                    ))
                })?;
        }
        Ok(())
    }

    /// 退出关库：置闸阻断新开 → 关全部已缓存 workspace 库 → 关全局库。
    /// 幂等；不等待在途调用（各库 `Store::close` 的语义见其文档）。
    pub fn close_all(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        let stores: Vec<Arc<Store>> = {
            let mut cache = self.cache.lock().expect("workspace 库缓存锁不可中毒");
            cache.drain().map(|(_, store)| store).collect()
        };
        for store in stores {
            store.close();
        }
        self.global.close();
    }
}

/// `Database<'static>` 与 [`WorkspaceStores`] 必须均 `Send + Sync` 才能挂
/// Tauri State（进程内 MVCC、单写多读 + per-root 缓存跨线程复用）；编译期硬
/// 校验，回归即编译失败。
const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Database<'static>>();
    assert_send_sync::<WorkspaceStores>();
};
