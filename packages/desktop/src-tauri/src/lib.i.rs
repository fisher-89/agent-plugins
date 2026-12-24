// 生成于 archi-api 0.1.0 · common.json@sha256:ca3d163bab05 —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub(crate) use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

use serde::{Deserialize, Serialize};

/// 变更创建进度事件（新建变更与 explore 启动变更共用）：每个子任务开始前发一拍，前端进度层按序呈现。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateProgressEvent {
    /// 当前子任务名（进度层按序呈现的标签）。
    pub step: String,
}

/// provider 可空调参组（IPC 入参形态，不是记录形态）：contextLength / maxTokens / webSearch / efforts 四项同属「门面旁路载荷」——连接配置字段之外的引擎可空参与开关，MUST NOT 进 EngineConfig。收成一个参数是因为 IPC 命令面的参数位有硬上限（State 计入其一）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AgentProviderTuning {
    /// provider 上下文窗长（token 数；留空 = 未配置，不得 0 / 缺省字面）。
    pub context_length: Option<i64>,
    /// provider 输出上限（token 数；留空 = 按上下文窗长分档，非空须 >= 4096）。
    pub max_tokens: Option<i64>,
    /// 云端 web_search 开关（恒携；openai 协议下原样入库、生效门在解析期）。
    pub web_search: bool,
    pub efforts: serde_json::Value,
}

/// 架构产物写盘端口（`archi::ArtifactWriter`）的唯一实现：薄委托 `archi_runtime::api_artifacts::write_artifacts` 写盘单点（零自有写盘逻辑、零 fs::write）。agent 工具 `archi_generate` 与 `archi_api_generate` 命令共经此端口——同一写盘单点的第二驱动面，不是第二份实现。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ArchiArtifactWriter;

/// 统一视图活面投影：在飞 run 的当前状态 + 计划图节点 / 边一次出线（前端零双命令拼接）；终态即除名。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ActiveRunView {
    /// 在飞 run 的 id。
    pub run_id: String,
    pub status: serde_json::Value,
    /// 当前相位 id；无则 null。
    pub phase: Option<String>,
    /// 当前相位 attempt 序号；无则 null。
    pub attempt: Option<i64>,
    pub ask: serde_json::Value,
    pub archive: serde_json::Value,
    /// run 发起时刻（ISO 8601）。
    pub started_at: String,
    /// 计划图节点行。
    pub nodes: Vec<serde_json::Value>,
    /// 计划图边行。
    pub edges: Vec<serde_json::Value>,
}

/// 统一视图信封：库读史 ∪ 在飞 run 活面一次返回（前端零双命令拼接；`activeRun` 终态即除名 → null 语义不变）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChangeDetailUnified {
    pub detail: serde_json::Value,
    pub active_run: Option<ActiveRunView>,
}

/// 运行中增量读的出线载荷（`exec::ExecOutputDelta` 的 1:1 映射）：落位壳层——`crates/infra/exec` 的依赖面不得因出线需要而扩 serde / specta。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ExecOutputChunk {
    /// 自 `fromOffset` 起的新增文本（UTF-8 字符边界收口）。
    pub text: String,
    /// 下次调用应传的游标（唯一产出方在后端）。
    pub next_offset: i64,
}

/// 工作区配置报告（命令线面信封）：`config` 永远合法（违例字段以默认值填充），`diagnostics` 逐条记录文件态 / 违例 / 吃默认项；配置文件缺失以 `fileMissing` 诊断在案（空态标记，非错误）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceConfigReport {
    pub config: serde_json::Value,
    /// 逐条诊断。
    pub diagnostics: Vec<serde_json::Value>,
}

/// 应用环境线面：`{ mode, dataRoot, source }`（camelCase，与 specta 生成物字段同形）；字段值只搬运，无第二处加工。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AppEnvironment {
    /// 构建模式线值：`dev` | `prod`（`env::mode()`）。
    pub mode: String,
    /// 数据根绝对路径（自检摘要 `data_root=` 同源）。
    pub data_root: String,
    /// 数据根来源线值：`prod` | `dev-default` | `env`（`RootSource::wire()`）。
    pub source: String,
}

/// 文件 stat：与内容同一次取数一起出线（调用方无需二次往返）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileStat {
    /// 全文件字节数。
    pub size: i64,
    /// 修改时间（Unix 毫秒；平台不支持时为 null）。
    pub modified_ms: Option<i64>,
    pub is_file: bool,
    pub is_dir: bool,
}

/// 内容切片：字节窗口（不是行窗口）——`read_exec_output_delta` 的游标就是 UTF-8 字节偏移，行分页无法表达无稳定行界的流式文本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileSlice {
    /// UTF-8 文本切片；`encoding == "binary"` 时为空串。
    pub content: String,
    pub stat: FileStat,
    /// 实际起点（已前向对齐到字符边界）。
    pub offset: i64,
    /// 下次调用应传的游标；唯一产出方在后端。
    pub next_offset: i64,
    /// 后面还有未读字节（不变量：置真时 nextOffset > offset）。
    pub truncated: bool,
    /// `utf8` | `binary`（开放词表：后续可加 `base64` 而不破契约）。
    pub encoding: String,
}

/// 通知扇出点（Tauri State 托管的 `Arc<NotificationBus>`）：全局库 + `Hub` + 广播端收成一个装配对象——订阅要 `Sender::subscribe()`，两个状态对象就引出两条「谁在广播」的路径；`store()` 返回的就是全局库实例，命令面因此只能碰全局库（收件箱是 user 维度，维度隔离是结构性的）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationBus;

/// 事件轨出口适配器：编排侧 `RunGuard` 只认 `orchestration::control::notify::RunNotifier`（core 不认渠道），壳在此提供实现——一条通知的落库与广播都经 `NotificationBus` 扇出，`retire` 转发死未读清理。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationBridge;

/// 工作区代码统计报告（三面聚合根）：同一次 `Languages::get_statistics` 解析的三种投影——汇总合计 / 逐语言行 / 目录树（目录节点 + 文件叶混合条目），三面数字互洽。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CodeStatsReport {
    pub totals: CodeTotals,
    /// 逐语言统计（按代码行降序，tie 语言名字典序）。
    pub languages: Vec<LanguageStats>,
    /// 树（≤ depth 级目录节点 + 深度内文件叶；根层直属文件为顶层文件叶）。
    pub tree: Vec<TreeEntry>,
}

/// 汇总面四项总量；`lines` 不设字段（派生值 code + comments + blanks 前端可算）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CodeTotals {
    /// 被识别文件数。
    pub files: i64,
    /// 代码行合计。
    pub code: i64,
    /// 注释行合计。
    pub comments: i64,
    /// 空行合计。
    pub blanks: i64,
}

/// 单语言统计行：`name` 取 tokei `LanguageType::name()`；`share` 为代码行份额（该语言 code / Σ全部语言 code，百分点 0–100；Σcode 为 0 时 0.0）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LanguageStats {
    /// 语言名（tokei 识别名，如 "Rust" / "Markdown"）。
    pub name: String,
    /// 该语言被识别文件数。
    pub files: i64,
    /// 代码行。
    pub code: i64,
    /// 注释行。
    pub comments: i64,
    /// 空行。
    pub blanks: i64,
    /// 代码行份额（百分点 0–100，与排序键同轴）。
    pub share: f64,
}

/// 目录树节点：统计为该目录子树内全部被解析文件合计（祖先链逐级累计，含更深文件）；`path` 为相对 root 的 POSIX 路径（`/` 分隔）；`children` 为直接子目录 + 直接文件叶（目录先于文件，各自按 `name` 字典序）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DirNode {
    /// 末段目录名。
    pub name: String,
    /// 相对 root 的 POSIX 路径（`/` 分隔）。
    pub path: String,
    /// 子树内被识别文件数。
    pub files: i64,
    /// 子树内代码行合计。
    pub code: i64,
    /// 子树内注释行合计。
    pub comments: i64,
    /// 子树内空行合计。
    pub blanks: i64,
    /// 直接子目录与直接文件叶（≤ depth 截断；目录在前、文件在后，各按 name 字典序）。
    pub children: Vec<TreeEntry>,
}

/// 文件叶节点：单个被解析文件的行统计；父目录在深度内时挂其 `children`（目录级数 0 = 根层直属文件挂树顶层），深度外的文件不出叶（仅并入祖先聚合）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileNode {
    /// 文件名（含扩展名）。
    pub name: String,
    /// 相对 root 的 POSIX 路径（`/` 分隔）。
    pub path: String,
    /// 代码行。
    pub code: i64,
    /// 注释行。
    pub comments: i64,
    /// 空行。
    pub blanks: i64,
}

/// 树条目信封（tag `kind` 判别，`AgentRunMessage` 同式）：目录节点与文件叶双变体，前端以 `kind` 收窄行形态（目录可展开、文件叶不可）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum TreeEntry {
    /// 目录节点（子树聚合统计，可展开；载荷 node: DirNode）。
    Dir,
    /// 文件叶（单文件行统计，不可展开；载荷 node: FileNode）。
    File,
}

/// 更新会话（`setup_hook` 中 `Arc` 托管）：check 产出的 `Update`、download 产出的安装包与三命令互斥闸（busy）；`hook_ran` 记录安装器拉起前的关库钩子是否已执行——仅供 install 失败文案判定（库一旦关闭即不可重开）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSession;

/// 版本 brief（前端线面；body 为 release notes 原文）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    /// 远端版本号。
    pub version: String,
    /// release notes 原文；无则 null。
    pub body: Option<String>,
}

/// 下载进度线面（tag `event`；`finished` 在 download 返回并验签通过后才发）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum UpdateDownloadEvent {
    /// 下载开始（载荷 contentLength: Option<u64>，总字节数）。
    Started,
    /// 进度块（载荷 chunkLength: u64，本块字节数）。
    Progress,
    /// 下载完成（验签通过后发；无载荷）。
    Finished,
}

/// 桥接后的前端信号载荷（与 `watch::FileWatchSignal` 同构，camelCase；无内容字节）——信号通道不是数据通道，消费侧防抖后显式取数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FileWatchEvent {
    /// 被修改目标的订阅路径。
    pub path: String,
}

/// watch 订阅注册表（`State` 托管，setup `manage`）：subscriptionId → 订阅（watch 句柄 + canonical 路径幂等键）。桥接线程随通道关闭退出，订阅生命周期即消费页面生命周期。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WatchRegistry;

/// 数据根单值（Tauri 管理态承载）：`main` 单点解析一次后 `manage`，`setup` 钩子与 `--self-check` 共用同一份值。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DataRoot {
    /// 归一后的数据根绝对路径（真身 `PathBuf`，按路径位写 string）。
    pub path: String,
    pub source: RootSource,
}

/// 数据根来源：值域与线值一对一（线值经 `wire()` 单点产出，自检摘要与 IPC `source` 同名同形）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
pub enum RootSource {
    /// prod 构建：`<home>/.dev-team`。
    #[serde(rename = "prod")]
    Prod,
    /// dev 构建未设 env：`<home>/.dev-team/dev`。
    #[serde(rename = "dev-default")]
    DevDefault,
    /// dev 构建经 `DEV_TEAM_DATA_ROOT` 覆盖。
    #[serde(rename = "env")]
    Env,
}

/// 数据根校验失败（每变体自带收到的原值：提示三要素之二由类型携带，渲染侧不二次读取 env）。五变体：空白值 / 相对路径（MUST NOT 按 cwd 解析）/ 等于 prod 根 / prod 根的严格祖先 / 已存在但是普通文件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RootError;

/// 自检探查事实（`exit_code` 入参）：未知字段以 null 表达，首错即停（`error=` 唯一且可定位，不拼装多条原因）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct Probe {
    /// 全局库是否打开成功。
    pub global_db_open: bool,
    /// workspace 清单条目数（清单读取失败为 null）。
    pub workspace_count: Option<i64>,
    /// 全局库已注册模型名清单（读取失败为 null）。
    pub models: Option<Vec<String>>,
    /// `workspaces/` 子树是否存在（只开全局库时通常不存在，属常态）。
    pub workspaces_dir_exists: bool,
    /// 首个失败原因（全通为 null）。
    pub error: Option<String>,
}

/// 摘要渲染视图（字段序即渲染键序，字段与 `Probe` 是「视图 ← 事实」投影）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct Summary {
    /// 构建模式线值（`env::mode()`）。
    pub mode: String,
    /// home 目录（`app.path().home_dir()`，解析失败退化为空路径；真身 `PathBuf`，按路径位写 string）。
    pub home: String,
    /// 数据根归一后的绝对路径。
    pub data_root: String,
    /// 数据根来源线值（`RootSource::wire()`）。
    pub source: String,
    /// 全局库文件路径（`<数据根>/<GLOBAL_DB_FILE_NAME>`）。
    pub global_db: String,
    /// 全局库是否打开成功。
    pub global_db_open: bool,
    /// workspace 库子树路径（`<数据根>/<WORKSPACES_DIR_NAME>`）。
    pub workspaces_dir: String,
    /// `workspaces/` 子树是否存在。
    pub workspaces_dir_exists: bool,
    /// workspace 清单条目数（未知渲染空值）。
    pub workspace_count: Option<i64>,
    /// 全局库已注册模型名清单（未知渲染空值）。
    pub models: Option<Vec<String>>,
    /// 首个失败原因（全通时不出线）。
    pub error: Option<String>,
}

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type ExportBindings = fn() -> Result<(), String>;
pub type ListAgentProviders = fn(serde_json::Value) -> Result<Vec<serde_json::Value>, String>;
pub type SaveAgentProvider = fn(serde_json::Value, Option<i64>, &str, serde_json::Value, &str, &str, serde_json::Value, AgentProviderTuning) -> Result<serde_json::Value, String>;
pub type DeleteAgentProvider = fn(serde_json::Value, i64) -> Result<bool, String>;
pub type ListModelCatalog = fn() -> Result<serde_json::Value, String>;
pub type ListAgentInstances = fn(serde_json::Value) -> Result<Vec<serde_json::Value>, String>;
pub type SaveAgentInstance = fn(serde_json::Value, Option<i64>, &str, serde_json::Value, Option<i64>) -> Result<serde_json::Value, String>;
pub type DeleteAgentInstance = fn(serde_json::Value, i64) -> Result<bool, String>;
pub type GetDefaultAgentInstance = fn(serde_json::Value, &str) -> Result<Option<i64>, String>;
pub type SetDefaultAgentInstance = fn(serde_json::Value, &str, i64) -> Result<(), String>;
pub type ArchiGraph = fn(&str) -> Result<serde_json::Value, String>;
pub type ArchiModule = fn(&str, &str) -> Result<serde_json::Value, String>;
pub type ArchiChangeSummary = fn(serde_json::Value, &str, &str) -> Result<Option<serde_json::Value>, String>;
pub type ArchiDrift = fn(&str) -> Result<serde_json::Value, String>;
pub type ArchiFileTree = fn(&str) -> Result<serde_json::Value, String>;
pub type ArchiApiCheck = fn(&str) -> Result<serde_json::Value, String>;
pub type ArchiApiFormat = fn(&str) -> Result<serde_json::Value, String>;
pub type ChangeFlowStart = fn(serde_json::Value, serde_json::Value, &str, &str, bool) -> Result<serde_json::Value, String>;
pub type ChangeFlowStop = fn(serde_json::Value, &str, &str) -> Result<(), String>;
pub type ChangeFlowAnswer = fn(serde_json::Value, &str, &str, &str) -> Result<(), String>;
pub type ChangeFlowConfirm = fn(serde_json::Value, &str, &str, bool, bool) -> Result<(), String>;
pub type ChangeFlowWatch = fn(serde_json::Value, serde_json::Value, &str, &str) -> Result<(), String>;
pub type ListChanges = fn(serde_json::Value, &str) -> serde_json::Value;
pub type GetChangeDetail = fn(serde_json::Value, serde_json::Value, &str, &str) -> Result<Option<ChangeDetailUnified>, String>;
pub type ReadArtifact = fn(serde_json::Value, &str, &str, &str, &str) -> Option<serde_json::Value>;
pub type ExecOutputPath = fn(serde_json::Value, &str, &str, &str) -> Option<String>;
pub type ReadExecCommand = fn(serde_json::Value, &str, &str, &str) -> Option<String>;
pub type ReadExecOutputDelta = fn(serde_json::Value, &str, &str, &str, i64) -> Option<ExecOutputChunk>;
pub type GetChangeTestReport = fn(serde_json::Value, &str, &str) -> Result<Option<serde_json::Value>, String>;
pub type CreateChange = fn(serde_json::Value, serde_json::Value, &str, &str, &str, &str) -> Result<serde_json::Value, String>;
pub type ArchiveChange = fn(serde_json::Value, &str, &str) -> Result<serde_json::Value, String>;
pub type DeleteChange = fn(serde_json::Value, &str, &str, bool) -> Result<serde_json::Value, String>;
pub type WorkspaceConfig = fn(&str) -> Result<WorkspaceConfigReport, String>;
pub type WorkspaceConfigApply = fn(&str, serde_json::Value) -> Result<WorkspaceConfigReport, String>;
pub type DbModels = fn(serde_json::Value, serde_json::Value, &str) -> Result<Vec<serde_json::Value>, String>;
pub type DbRecords = fn(serde_json::Value, serde_json::Value, &str, &str, i64, i64) -> Result<serde_json::Value, String>;
pub type AgentStart = fn(serde_json::Value, serde_json::Value, &str, &str, serde_json::Value, Option<&str>, Option<&str>, Option<&str>, Option<i64>, Option<&str>) -> Result<serde_json::Value, String>;
pub type AgentStop = fn(serde_json::Value, &str, &str) -> Result<(), String>;
pub type AgentAnswer = fn(serde_json::Value, &str, &str, &str) -> Result<(), String>;
pub type AgentSteer = fn(serde_json::Value, serde_json::Value, &str, &str, &str) -> Result<(), String>;
pub type AgentInterrupt = fn(serde_json::Value, &str, &str) -> Result<(), String>;
pub type AgentQueuePrompt = fn(serde_json::Value, serde_json::Value, &str, &str, &str) -> Result<(), String>;
pub type AgentSessionWatch = fn(serde_json::Value, serde_json::Value, &str, &str, i64) -> Result<(), String>;
pub type AgentSessions = fn(serde_json::Value, &str, Option<&str>, Option<&str>, i64, i64) -> Result<serde_json::Value, String>;
pub type AgentSessionTranscript = fn(serde_json::Value, &str, &str) -> Result<Vec<serde_json::Value>, String>;
pub type SessionDetail = fn(serde_json::Value, &str, &str) -> Result<Option<serde_json::Value>, String>;
pub type SessionToolSurface = fn(serde_json::Value, &str, &str) -> Result<Vec<serde_json::Value>, String>;
pub type ListChangeChatSessions = fn(serde_json::Value, &str, &str, i64, i64) -> Result<serde_json::Value, String>;
pub type ListArchiChatSessions = fn(serde_json::Value, &str, i64, i64) -> Result<serde_json::Value, String>;
pub type ListConfigChatSessions = fn(serde_json::Value, &str, i64, i64) -> Result<serde_json::Value, String>;
pub type ScanExplores = fn(serde_json::Value, &str) -> Result<Vec<serde_json::Value>, String>;
pub type ExploreDocPath = fn(&str, &str) -> Option<String>;
pub type ListExploreRecords = fn(serde_json::Value, &str) -> Result<Vec<serde_json::Value>, String>;
pub type CreateExploreRecord = fn(serde_json::Value, &str, Option<&str>) -> Result<serde_json::Value, String>;
pub type RenameExploreRecord = fn(serde_json::Value, &str, &str, &str) -> Result<serde_json::Value, String>;
pub type DeleteExploreRecord = fn(serde_json::Value, &str, &str) -> Result<bool, String>;
pub type UpdateExploreTitle = fn(serde_json::Value, &str, &str, &str) -> Result<serde_json::Value, String>;
pub type UpdateExploreWorkflowType = fn(serde_json::Value, &str, &str, &str) -> Result<serde_json::Value, String>;
pub type EnsureExploreSession = fn(serde_json::Value, &str, &str) -> Result<serde_json::Value, String>;
pub type PromoteExplore = fn(serde_json::Value, serde_json::Value, &str, &str, &str) -> Result<serde_json::Value, String>;
pub type ReadFile = fn(&str, Option<i64>, Option<i64>) -> Result<Option<FileSlice>, String>;
pub type NotificationSubscribe = fn(serde_json::Value, serde_json::Value) -> Result<i64, String>;
pub type NotificationList = fn(serde_json::Value, i64, i64) -> Result<serde_json::Value, String>;
pub type NotificationMarkRead = fn(serde_json::Value, &[String]) -> Result<i64, String>;
pub type NotificationMarkAllRead = fn(serde_json::Value) -> Result<i64, String>;
pub type NotificationRecord = fn(serde_json::Value, serde_json::Value) -> Result<(), String>;
pub type CodeStats = fn(&str, i64) -> Result<CodeStatsReport, String>;
pub type UpdateCheck = fn(serde_json::Value, serde_json::Value) -> Result<Option<UpdateInfo>, String>;
pub type UpdateDownload = fn(serde_json::Value, serde_json::Value) -> Result<(), String>;
pub type UpdateInstall = fn(serde_json::Value) -> Result<(), String>;
pub type WatchSubscribe = fn(serde_json::Value, serde_json::Value, &str) -> Result<i64, String>;
pub type WatchUnsubscribe = fn(serde_json::Value, i64) -> Result<bool, String>;
pub type ListWorkspaces = fn(serde_json::Value) -> Result<Vec<serde_json::Value>, String>;
pub type AddWorkspace = fn(serde_json::Value, &str) -> Result<serde_json::Value, String>;
pub type RemoveWorkspace = fn(serde_json::Value, &str) -> Result<bool, String>;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: ExportBindings = super::export_bindings;
const _: ListAgentProviders = super::list_agent_providers;
const _: SaveAgentProvider = super::save_agent_provider;
const _: DeleteAgentProvider = super::delete_agent_provider;
const _: ListModelCatalog = super::list_model_catalog;
const _: ListAgentInstances = super::list_agent_instances;
const _: SaveAgentInstance = super::save_agent_instance;
const _: DeleteAgentInstance = super::delete_agent_instance;
const _: GetDefaultAgentInstance = super::get_default_agent_instance;
const _: SetDefaultAgentInstance = super::set_default_agent_instance;
const _: ArchiGraph = super::archi_graph;
const _: ArchiModule = super::archi_module;
const _: ArchiChangeSummary = super::archi_change_summary;
const _: ArchiDrift = super::archi_drift;
const _: ArchiFileTree = super::archi_file_tree;
const _: ArchiApiCheck = super::archi_api_check;
const _: ArchiApiFormat = super::archi_api_format;
const _: ChangeFlowStart = super::change_flow_start;
const _: ChangeFlowStop = super::change_flow_stop;
const _: ChangeFlowAnswer = super::change_flow_answer;
const _: ChangeFlowConfirm = super::change_flow_confirm;
const _: ChangeFlowWatch = super::change_flow_watch;
const _: ListChanges = super::list_changes;
const _: GetChangeDetail = super::get_change_detail;
const _: ReadArtifact = super::read_artifact;
const _: ExecOutputPath = super::exec_output_path;
const _: ReadExecCommand = super::read_exec_command;
const _: ReadExecOutputDelta = super::read_exec_output_delta;
const _: GetChangeTestReport = super::get_change_test_report;
const _: CreateChange = super::create_change;
const _: ArchiveChange = super::archive_change;
const _: DeleteChange = super::delete_change;
const _: WorkspaceConfig = super::workspace_config;
const _: WorkspaceConfigApply = super::workspace_config_apply;
const _: DbModels = super::db_models;
const _: DbRecords = super::db_records;
const _: AgentStart = super::agent_start;
const _: AgentStop = super::agent_stop;
const _: AgentAnswer = super::agent_answer;
const _: AgentSteer = super::agent_steer;
const _: AgentInterrupt = super::agent_interrupt;
const _: AgentQueuePrompt = super::agent_queue_prompt;
const _: AgentSessionWatch = super::agent_session_watch;
const _: AgentSessions = super::agent_sessions;
const _: AgentSessionTranscript = super::agent_session_transcript;
const _: SessionDetail = super::session_detail;
const _: SessionToolSurface = super::session_tool_surface;
const _: ListChangeChatSessions = super::list_change_chat_sessions;
const _: ListArchiChatSessions = super::list_archi_chat_sessions;
const _: ListConfigChatSessions = super::list_config_chat_sessions;
const _: ScanExplores = super::scan_explores;
const _: ExploreDocPath = super::explore_doc_path;
const _: ListExploreRecords = super::list_explore_records;
const _: CreateExploreRecord = super::create_explore_record;
const _: RenameExploreRecord = super::rename_explore_record;
const _: DeleteExploreRecord = super::delete_explore_record;
const _: UpdateExploreTitle = super::update_explore_title;
const _: UpdateExploreWorkflowType = super::update_explore_workflow_type;
const _: EnsureExploreSession = super::ensure_explore_session;
const _: PromoteExplore = super::promote_explore;
const _: ReadFile = super::read_file;
const _: NotificationSubscribe = super::notification_subscribe;
const _: NotificationList = super::notification_list;
const _: NotificationMarkRead = super::notification_mark_read;
const _: NotificationMarkAllRead = super::notification_mark_all_read;
const _: NotificationRecord = super::notification_record;
const _: CodeStats = super::code_stats;
const _: UpdateCheck = super::update_check;
const _: UpdateDownload = super::update_download;
const _: UpdateInstall = super::update_install;
const _: WatchSubscribe = super::watch_subscribe;
const _: WatchUnsubscribe = super::watch_unsubscribe;
const _: ListWorkspaces = super::list_workspaces;
const _: AddWorkspace = super::add_workspace;
const _: RemoveWorkspace = super::remove_workspace;
