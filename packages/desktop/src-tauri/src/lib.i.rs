// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Shell 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod _api;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::_api::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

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

/// 渠道接收人回填（设备码授权成功产物）：`receiverId` 为当前授权用户 open_id、`receiverName` 为姓名回显（可空）；落库仍走 `notification_channel_save`（授权命令本身不写库）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChannelReceiver {
    /// 接收人 open_id。
    pub receiver_id: String,
    /// 接收人姓名（可空）。
    pub receiver_name: Option<String>,
}

/// 设备码授权事件（`notification_channel_authorize` 的 `onEvent` 通道载荷）：发起授权成功后先下发一次，含验证链接、用户码与授权窗口秒数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DeviceAuthEvent {
    /// 完整验证链接（页面展示并经系统浏览器打开）。
    pub verification_uri_complete: String,
    /// 用户码（形如 `XXXX-XXXX`）。
    pub user_code: String,
    /// 授权窗口时长（秒）。
    pub expires_in: i64,
}

/// 通知渠道配置读面视图：渠道配置记录（实型 `store::NotificationChannelRecord`；跨 crate 类型在协议无落点，占位为 JSON 值）+ 内置凭证状态（页面状态行显示用，不含凭证值）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationChannelView {
    /// 渠道配置记录（`store::NotificationChannelRecord`）。
    pub channel: serde_json::Value,
    /// 构建是否内置 WPS 应用凭证（已内置 / 未内置）。
    pub credentials_builtin: bool,
}

/// 本元素的公共操作面（只声明不实现）。
#[allow(dead_code, async_fn_in_trait)]
pub trait Ops {
    /// 幂等导出两份产物到 `packages/desktop/src/types/generated/`：`bindings.ts`（唯一类型源）与 `bindings.zod.ts`（纯 zod schema，运行期校验用）。同一个 builder 连做两次 export（类型产物在前、schema 产物在后），输出确定性（无时间戳 / 无机器路径嵌入），同输入连续两次导出零 diff。失败面：目录创建 / 导出失败 → `Err(String)`。
    fn export_bindings() -> Result<(), String>;

    /// provider 清单（主键 id 升序）；全局库读面（user 维度）。
    fn list_agent_providers(stores: serde_json::Value) -> Result<Vec<serde_json::Value>, String>;

    /// 保存 provider（新建 / 更新合一：`id` 缺省新建、有值整行更新）。保存期校验单点（避免「保存成功但跑不起来」）：三档模型名经引擎侧同一 `parse_model_spec`（首档非法即拒）、`maxTokens` 非空须 >= 4096；`apiKey` 留空回填原值。`webSearch` / `efforts` 不因协议拒收或清零（生效门在运行发起解析期）；`efforts` 只 trim。错误串只含档位名 / 模型名原文 / 下限——结构上不含 api_key。
    fn save_agent_provider(stores: serde_json::Value, id: Option<i64>, name: &str, protocol: serde_json::Value, base_url: &str, api_key: &str, models: serde_json::Value, tuning: AgentProviderTuning) -> Result<serde_json::Value, String>;

    /// 删除 provider：被 agent 引用 reject（含引用方提示，不级联）。
    fn delete_agent_provider(stores: serde_json::Value, id: i64) -> Result<bool, String>;

    /// 模型目录（静态建议表）：零参数、零 IO、零状态薄包装（`Result` 仅为与同轨模板一致，恒 `Ok`）。目录不参与保存期校验、不参与运行期解析——只为「这家协议有哪些常用模型 / 可填哪些 effort 建议值」提供参考面。
    fn list_model_catalog() -> Result<serde_json::Value, String>;

    /// agent 实例清单（主键 id 升序）。
    fn list_agent_instances(stores: serde_json::Value) -> Result<Vec<serde_json::Value>, String>;

    /// 保存 agent 实例（新建 / 更新合一：`id` 缺省新建、有值更新）。sdk 缺 provider / 悬空引用的校验在 store 单点；携 `engine: Cli` 拒绝（存量行可读可删不可改）——拒面经 store 校验 `Err(String)` 透传，命令体零校验逻辑。
    fn save_agent_instance(stores: serde_json::Value, id: Option<i64>, name: &str, engine: serde_json::Value, provider_id: Option<i64>) -> Result<serde_json::Value, String>;

    /// 删除 agent 实例：先清所有 workspace 库中指向该实例的默认选择，再删全局记录（两维编排在 `WorkspaceStores` 单点）；miss 幂等 `false`。
    fn delete_agent_instance(stores: serde_json::Value, id: i64) -> Result<bool, String>;

    /// 读当前 workspace 的默认 agent id：blank root / 未设置 / 库文件尚未创建均 `Ok(null)`（不建库文件）。
    fn get_default_agent_instance(stores: serde_json::Value, root: &str) -> Result<Option<i64>, String>;

    /// 设置当前 workspace 的默认 agent（标记即切换，单行覆盖）：全局实例存在且非 Cli 校验先行，再写 workspace 库；blank root 为写语义非法入参 → `Err`。
    fn set_default_agent_instance(stores: serde_json::Value, root: &str, id: i64) -> Result<(), String>;

    /// 画布数据（模型停摆 / 正常两态）。空白 / 不可读 root 一律 `Err`（静默空图会与「模型为空」的冷启动合法态不可辨）。成本随仓库规模增长，落阻塞池。
    fn archi_graph(root: &str) -> Result<serde_json::Value, String>;

    /// 单元素关系图页：`detail`（与 agent 工具 `archi_detail` 同一投影）+ `slice` + `rollup`。
    fn archi_module(root: &str, element: &str) -> Result<serde_json::Value, String>;

    /// 归档确认面的模型结构 diff 摘要（`null` = 无改动 / 无可比基线）。记录解析需冷开 workspace 库（可能含修复扫描），整段落阻塞池。
    fn archi_change_summary(app: serde_json::Value, root: &str, change_id: &str) -> Result<Option<serde_json::Value>, String>;

    /// 架构漂移检查（命令层零判定、零 vcs 取数）：恒全仓、幂等快照。模型结构错不 `Err`（进报告 `structuralErrors` 并令 `status = errors`）；配置非法 / 扫描硬失败 → `Err`。
    fn archi_drift(root: &str) -> Result<serde_json::Value, String>;

    /// 左栏文件树数据（仓库源文件与模块根的扁平条目投影）。只读、零写盘；结构诊断非空 → `Err`、空模型 → `Ok`。
    fn archi_file_tree(root: &str) -> Result<serde_json::Value, String>;

    /// 协议格式与孤儿的检查（零写盘；两列差异 — unformatted / orphaned — 见出参）。结构错 / 协议非法 → `Err`。
    fn archi_api_check(root: &str) -> Result<serde_json::Value, String>;

    /// 协议格式整理（只增只改、从不删；孤儿只报告不删）。结构错即零写盘；写盘非原子——单份失败即 `Err` 且已写部分不回滚。
    fn archi_api_format(root: &str) -> Result<serde_json::Value, String>;

    /// 发起 change 流程 run（按 change id 寻址）：前置校验四步——change 已建档、workflow_type 命中相位表（requirement / test-only）、exec root 存在、同 workspace 同 change 无并行 run；任一不过显式 `Err`。订阅先行于 walker 启动，`onEvent` 流出 kind-only 通知（失效信号，查询结果权威）；返回 run_id + Running 摘要。
    fn change_flow_start(app: serde_json::Value, on_event: serde_json::Value, root: &str, id: &str, auto_next_phase: bool) -> Result<serde_json::Value, String>;

    /// 请求停止在跑 run（按 `(root, id)` 寻址）：置停标记并向当前 WorkerAgent 会话经 `StopRegistry` 请求终止；blank root / id 无副作用直接成功（miss 幂等）。
    fn change_flow_stop(app: serde_json::Value, root: &str, id: &str) -> Result<(), String>;

    /// 应答流程 ask 停等：把回答投给该 run 的会话 ask 槽（`(root, id)` → 会话 id 翻译在 `ChangeFlowControl`）；blank root / id 显式 `Err`，无 ask 条目由注册表显式拒绝。
    fn change_flow_answer(app: serde_json::Value, root: &str, id: &str, answer: &str) -> Result<(), String>;

    /// 确认流程停等（`proceed` 决定继续 / 中止；`syncSpecs` 是归档前停等点「是否执行 delta specs 同步」的选择回流，相位间停等点不参与）；blank root / id 显式 `Err`。
    fn change_flow_confirm(app: serde_json::Value, root: &str, id: &str, proceed: bool, sync_specs: bool) -> Result<(), String>;

    /// 补订在跑 run 的实时通知（`onEvent` 通道；运行中视图重挂 = 统一查询 `get_change_detail` 先行 + 本命令补订）；无运行 run 不算错误（`Ok` 零事件，重挂时 run 可能已收口）。
    fn change_flow_watch(app: serde_json::Value, on_event: serde_json::Value, root: &str, id: &str) -> Result<(), String>;

    /// change 列表（db 单源全量；active + archive 按月分组）。读命令空结果语义：blank root 与开库失败均给空列表（不 panic）；无错误面；零磁盘扫描触点。
    fn list_changes(app: serde_json::Value, root: &str) -> serde_json::Value;

    /// 单 change 详情聚合（统一视图，按 change id 寻址）：一次返回库读史 `detail` ∪ 在飞 run 活面 `activeRun`（前端零双命令拼接）。`Ok(null)` = 未知 id / blank root / 开库失败；`Err` = 读失败。
    fn get_change_detail(app: serde_json::Value, control: serde_json::Value, root: &str, id: &str) -> Result<Option<ChangeDetailUnified>, String>;

    /// 按信封读取单个产物（按 change id 寻址）：kind 未注册、source 非法、未建档或解析失败返回 `null`（blank root / 开库失败同样 `null`）。
    fn read_artifact(app: serde_json::Value, root: &str, id: &str, kind: &str, source: &str) -> Option<serde_json::Value>;

    /// 布局派生的 `.log` 绝对路径（供前端 watch 寻址；目录名知识不下沉前端）：blank root / 开库失败 / 非法或未知 `execId` → `null`。
    fn exec_output_path(app: serde_json::Value, root: &str, change_name: &str, exec_id: &str) -> Option<String>;

    /// 读回某 exec 的执行命令（sidecar `<execId>.cmd`）；老记录无 sidecar ⇒ `null`（面板降级「命令未记录」，非错误）。
    fn read_exec_command(app: serde_json::Value, root: &str, change_name: &str, exec_id: &str) -> Option<String>;

    /// 增量读输出记录：`fromOffset = 0` 即全量；游标唯一产出方在后端（前端零字节计数）。运行中零字节 → `Some { text: "", nextOffset: 0 }`（与 miss 的 `null` 可分辨：「运行中，等待输出…」vs「（无输出记录）」）。
    fn read_exec_output_delta(app: serde_json::Value, root: &str, change_name: &str, exec_id: &str, from_offset: i64) -> Option<ExecOutputChunk>;

    /// change 最近一次 test-execution 报告（覆盖 + 突变）的读面（按 change id 寻址）：无报告 → `null`（「还没跑过」是正常空态）；`summary.json` 非法 / 读失败 → `Err`；单 suite 子报告损坏由载荷内 `error` 字段行内承载，不拖垮其余 suite。
    fn get_change_test_report(app: serde_json::Value, root: &str, id: &str) -> Result<Option<serde_json::Value>, String>;

    /// 新建 change（`onEvent` 通道流式呈现创建进度 `CreateProgressEvent`）：`name` / `goal` / `workflowType` 的校验与建档归 core；blank root 等写语义非法入参显式 `Err`。
    fn create_change(app: serde_json::Value, on_event: serde_json::Value, root: &str, name: &str, goal: &str, workflow_type: &str) -> Result<serde_json::Value, String>;

    /// 归档 change（双写：目录改名 + db status 翻转，归档单点在 workflow 写面；按 change id 寻址）；blank root / id 显式 `Err`。
    fn archive_change(app: serde_json::Value, root: &str, id: &str) -> Result<serde_json::Value, String>;

    /// 用户删除 change（按 id 寻址）：`cleanWorktree` 可选清空 worktree（目录 + 分支）→ 删主仓产物目录 → 级联删库记录。运行中拒绝（`ChangeFlowControl` 注册表是「此刻是否有 run 在跑」的唯一权威，有条目即拒且零副作用——删除面 MUST NOT 自行停止 run）；blank root / id 显式 `Err`。
    fn delete_change(app: serde_json::Value, root: &str, id: &str, clean_worktree: bool) -> Result<serde_json::Value, String>;

    /// 读取并校验工作区配置：root 有效性检查 → config crate 单次读取解析 → 报告信封（`config` 恒合法 + 逐条 `diagnostics`）。缺失 / 不可读 / 非目录 root → `Err`；配置文件缺失不是错误（`fileMissing` 诊断在案）。
    fn workspace_config(root: &str) -> Result<WorkspaceConfigReport, String>;

    /// 配置写回（唯一写命令）：root 检查 → `config::plan_apply_config`（纯函数）→ 命令层原子写 → 重读报告。入参是 file face `serde_json::Value`（不收 typed 配置——两面不同名）；apply 侧 MUST NOT 信任调用方（propose 侧的校验可能过时 / 来自历史会话重放）。
    fn workspace_config_apply(root: &str, candidate: serde_json::Value) -> Result<WorkspaceConfigReport, String>;

    /// 模型清单与记录计数（只读；计数 0 也列出；`scope` 寻址两库——全局库仅 user 维度模型、workspace 库仅 workspace 维度模型，互不混列；`User` 忽略 root，`Workspace` blank root → 空结果不触发库解析）。
    fn db_models(app: serde_json::Value, scope: serde_json::Value, root: &str) -> Result<Vec<serde_json::Value>, String>;

    /// 按模型主键自然序分页扫描记录信封（只读；`scope` 寻址两库，分页语义不变；未知模型名 reject——含跨维度模型名，维度由实例锁定；`User` 忽略 root，`Workspace` blank root → 空信封不触发库解析）。
    fn db_records(app: serde_json::Value, scope: serde_json::Value, root: &str, model: &str, offset: i64, limit: i64) -> Result<serde_json::Value, String>;

    /// 发起 agent 轮（一次 turn）：`root` 为主仓根，`cwd` 非空白即会话执行根（目录缺失显式 `Err`，store 半边恒 workspace root）；`onEvent` 通道流出 `AgentRunMessage`（实时事件 + 终态轮行）。`sessionId` 缺省新会话、有值续轮；`source` / `sourceRef` 为会话归属词。
    fn agent_start(app: serde_json::Value, on_event: serde_json::Value, root: &str, prompt: &str, permission_mode: serde_json::Value, session_id: Option<&str>, source: Option<&str>, source_ref: Option<&str>, agent: Option<i64>, cwd: Option<&str>) -> Result<serde_json::Value, String>;

    /// 停止会话的在跑轮（按 `(root, sessionId)` 寻址 `StopRegistry`）；miss 幂等。
    fn agent_stop(registry: serde_json::Value, root: &str, session_id: &str) -> Result<(), String>;

    /// ask 应答（薄包装：寻址参数校验 → AskRegistry 投递 → 错误原样透出）。`text` 原样透传（后端不替用户裁量应答内容）；miss 显式 `Err` 而非幂等 `Ok`（重复 / 迟到应答是用户可感知的「卡已不在」事实）。
    fn agent_answer(registry: serde_json::Value, root: &str, session_id: &str, text: &str) -> Result<(), String>;

    /// 补充说明注入（ask 槽判据 → SteerRegistry 投递 → ack 等待）：`text` 必须非空白（会落成用户消息进史）；三条不可送达文案各自独立（成因可辨）。
    fn agent_steer(steer: serde_json::Value, ask: serde_json::Value, root: &str, session_id: &str, text: &str) -> Result<(), String>;

    /// 软停止（排队消息打断）：当前步（一次模型响应 + 其工具调用）收口后以 `stopped` 收敛，不打断在途请求、不开启下一步；miss 幂等。
    fn agent_interrupt(registry: serde_json::Value, root: &str, session_id: &str) -> Result<(), String>;

    /// 排队 prompt 入队 + 软停止当前步（运行中发送）：入队一次登记 + 置位软停止。blank root / blank session_id / blank text 显式 Err（文案携字段名）；会话未在运行（排队表无该会话）→ Err「会话未在运行，无法排队」。
    fn agent_queue_prompt(queue: serde_json::Value, registry: serde_json::Value, root: &str, session_id: &str, text: &str) -> Result<(), String>;

    /// 会话级实时流订阅：按轮收流，轮终态以 `Record` 收尾后命令返回（订阅流按轮划分，不长连接跨轮）；blank root / 无运行轮（会话未运行 / 已终态 / 未知 id）幂等立即 `Ok(())`；广播溢出与条目除名均以断流收尾，MUST NOT 投递伪终态。
    fn agent_session_watch(app: serde_json::Value, on_event: serde_json::Value, root: &str, session_id: &str, since_seq: i64) -> Result<(), String>;

    /// 会话清单分页 + 聚合统计（`source` / `sourceRef` 过滤，分页 offset / limit）。
    fn agent_sessions(app: serde_json::Value, root: &str, source: Option<&str>, source_ref: Option<&str>, offset: i64, limit: i64) -> Result<serde_json::Value, String>;

    /// 会话全史转录重放（密封事件按 seq 序，不要求运行进程存活）；blank root → 空结果。
    fn agent_session_transcript(app: serde_json::Value, root: &str, session_id: &str) -> Result<Vec<serde_json::Value>, String>;

    /// 按 id 单查会话（行 + 聚合统计 + 轮行）：root 寻址所属 workspace 库直查 DTO；blank root → `null`；查无此 id 显式 `Err`（单查语义与清单空态区分）。
    fn session_detail(app: serde_json::Value, root: &str, session_id: &str) -> Result<Option<serde_json::Value>, String>;

    /// 某会话的现算工具面（只读单查面）：按其 provenance 现算 tool surface（prompt 恒空串）；只读无副作用、同一入参重复调用逐字节相同、跨 root 隔离；blank root → 空结果；查无该 session id 显式 `Err`。
    fn session_tool_surface(app: serde_json::Value, root: &str, session_id: &str) -> Result<Vec<serde_json::Value>, String>;

    /// 某 change 的 chat 会话清单（`source` 词常量收在本层，`sourceRef` 即 change id 原样——URL id 即身份键）；blank root → 空页信封。
    fn list_change_chat_sessions(app: serde_json::Value, root: &str, id: &str, offset: i64, limit: i64) -> Result<serde_json::Value, String>;

    /// 架构页通用会话清单（`source` 词常量收在本层，`sourceRef` 不过滤——一个 workspace 一份历史）；blank root → 空页信封。
    fn list_archi_chat_sessions(app: serde_json::Value, root: &str, offset: i64, limit: i64) -> Result<serde_json::Value, String>;

    /// 配置页常驻会话清单（同 archi 会话口径：`sourceRef` 不过滤，一个 workspace 一份历史）；blank root → 空页信封（不触库）。
    fn list_config_chat_sessions(app: serde_json::Value, root: &str, offset: i64, limit: i64) -> Result<serde_json::Value, String>;

    /// 导入扫描：列出笔记目录顶层 `*.md` 中未被绑定且 stem 为 kebab-case 的 stem（绑定过滤以 store 清单求差，kebab 过滤对齐 store 建档口径）；blank root → 空结果。
    fn scan_explores(app: serde_json::Value, root: &str) -> Result<Vec<serde_json::Value>, String>;

    /// 布局派生当前笔记的完整磁盘路径（无 IO；stem 校验同读取口径）：供前端 watch 订阅取路径，目录名知识不下沉前端。
    fn explore_doc_path(root: &str, name: &str) -> Option<String>;

    /// explore 记录清单。
    fn list_explore_records(app: serde_json::Value, root: &str) -> Result<Vec<serde_json::Value>, String>;

    /// 新建 explore 记录：`name` 缺省 = 占位建档（新话题需求直入——后端同事务生成 `draft-*` 占位名与临时标题）；`Some` = 导入绑定显式名（建档行为零变化）。只写 DB、不触磁盘文件；blank root → `Err`（写无空结果语义）。
    fn create_explore_record(app: serde_json::Value, root: &str, name: Option<&str>) -> Result<serde_json::Value, String>;

    /// in-place 改名（保主键 → 保会话链绑定）：文件改名后的记录重关联入口；blank root → `Err`。
    fn rename_explore_record(app: serde_json::Value, root: &str, name: &str, new_name: &str) -> Result<serde_json::Value, String>;

    /// 删除 explore 记录（不动磁盘文件；名下会话 runs + events 随记录同事务级联删）；miss 幂等 `false`；blank root → `Err`。
    fn delete_explore_record(app: serde_json::Value, root: &str, name: &str) -> Result<bool, String>;

    /// 回填 explore 标题（title 回填唯一写入口——读路径纯读零写入）：blank root / 空白 title 显式 `Err`；in-place 写并刷新 updated_at，返回更新后的记录。
    fn update_explore_title(app: serde_json::Value, root: &str, name: &str, title: &str) -> Result<serde_json::Value, String>;

    /// 回填 explore 工作流类型（唯一写入口）：blank root / 非法 workflowType（`phase_table` 不命中）显式 `Err`；in-place 写并刷新 updated_at，返回更新后的记录。
    fn update_explore_workflow_type(app: serde_json::Value, root: &str, name: &str, workflow_type: &str) -> Result<serde_json::Value, String>;

    /// explore 会话归位（幂等）：保证记录 `sessionId` 指向一条名下会话并返回更新后的记录（存量记录由此补齐归属会话）；blank root / 记录不存在 → 显式 `Err`。
    fn ensure_explore_session(app: serde_json::Value, root: &str, name: &str) -> Result<serde_json::Value, String>;

    /// 启动变更（promote，move 语义）：blank root / 非 kebab name / 非法 workflowType 显式 `Err`；`onEvent` 通道流式推送创建进度；命令层 MUST NOT 直接磁盘删除。
    fn promote_explore(app: serde_json::Value, on_event: serde_json::Value, root: &str, name: &str, workflow_type: &str) -> Result<serde_json::Value, String>;

    /// 通用文件读取（唯一内容出口）：字节分页 + 同批 stat。`Ok(null)` 只表示路径不存在；目录与二进制返回带 `stat` 的空内容切片（空态与缺失可分辨）；其余 I/O 故障（权限、设备错误）显式 `Err`。
    fn read_file(path: &str, offset: Option<i64>, limit: Option<i64>) -> Result<Option<FileSlice>, String>;

    /// 订阅后端事件通知（`Channel<Notification>`，只承载 `kind = Event` 的实时增量；反馈永不进 Hub）：返回当前未读数作为前端徽标初值。四步顺序是不动点（先取 receiver → 再读未读计数 → 起转发任务 → 返回计数）；失败即整体 `Err`，MUST NOT 返回半成品订阅。
    fn notification_subscribe(app: serde_json::Value, on_event: serde_json::Value) -> Result<i64, String>;

    /// 收件箱分页读（倒序 + 页界信封；只 `kind = Event`）——前端抽屉打开时的权威补拉面。
    fn notification_list(app: serde_json::Value, offset: i64, limit: i64) -> Result<serde_json::Value, String>;

    /// 逐条置已读；返回剩余未读数（前端据此回写徽标，MUST NOT 自行推算）。
    fn notification_mark_read(app: serde_json::Value, ids: &[String]) -> Result<i64, String>;

    /// 全部已读（含未加载页）；返回剩余未读数（恒 0）。
    fn notification_mark_all_read(app: serde_json::Value) -> Result<i64, String>;

    /// 前端动作反馈落库：`kind = Feedback` 由服务端补、不广播（本窗口的交互反馈不是跨窗口事件）。
    fn notification_record(app: serde_json::Value, record: serde_json::Value) -> Result<(), String>;

    /// 工作区代码统计：root 有效性检查 → tokei 单次解析 → 汇总 / 语言 / 树三面组装。缺失 / 不可读 / 非目录 root → `Err`；目录存在但无被识别文件返回空 report（空态由前端呈现）；`depth` 是树面聚合截断参数（不影响汇总面与语言面）。
    fn code_stats(root: &str, depth: i64) -> Result<CodeStatsReport, String>;

    /// 检查更新：构建带关库钩子的 updater → 拉取远端版本。无更新返回 `null`；有新版本则把会话留在托管态供 download / install 使用。
    fn update_check(app: serde_json::Value, session: serde_json::Value) -> Result<Option<UpdateInfo>, String>;

    /// 下载更新：进度经 `onEvent` 通道逐块出线（`UpdateDownloadEvent`）；`finished` 只在 download 成功返回（= 验签通过）后发送——插件自身的 on_finish 早于验签，不能据此进安装态。
    fn update_download(session: serde_json::Value, on_event: serde_json::Value) -> Result<(), String>;

    /// 安装更新：落阻塞池（验签是 CPU 工作；Windows 上进程就在本任务内退出）。install 失败若发生在关库钩子之后，补一句「库已关闭需重启」的显式提示。
    fn update_install(session: serde_json::Value) -> Result<(), String>;

    /// 订阅单个文件：建 infra 订阅 + 桥接线程（信号 → `onEvent` 通道），返回 subscriptionId。同一路径重复订阅幂等（命中既有订阅原样返回 id，不新建、不产生重复信号）；目标缺失不报错（信号流就绪，目标出现后生效）。
    fn watch_subscribe(registry: serde_json::Value, on_event: serde_json::Value, path: &str) -> Result<i64, String>;

    /// 解除订阅：移除并 drop `Watcher`（停流 + 桥接线程随通道关闭退出）；miss 幂等返回 `false`。
    fn watch_unsubscribe(registry: serde_json::Value, subscription_id: i64) -> Result<bool, String>;

    /// workspace 清单（表主键 canonical root 自然序，顺序与使用时间无关）。
    fn list_workspaces(stores: serde_json::Value) -> Result<Vec<serde_json::Value>, String>;

    /// 文件夹选择器选定后入库：canonicalize + upsert，返回 canonical 记录；注册成功后预开对应 workspace 库（坏文件注册时 `Err`，注册记录保留——重加同 root 时 upsert 幂等并再次校验）。
    fn add_workspace(app: serde_json::Value, root: &str) -> Result<serde_json::Value, String>;

    /// 移除清单项；返回是否命中（miss 幂等，不算错误）。仅删注册记录——workspace db 文件与缓存实例保留（移除注册 ≠ 销毁历史，重加同 root 历史完整恢复）。
    fn remove_workspace(stores: serde_json::Value, root: &str) -> Result<bool, String>;

    /// 通知渠道配置读面（user 维度全局库，不携带 workspace root）：返回渠道配置记录与内置凭证状态；未配置时返回默认（`enabled = false`、接收人空白）。
    fn notification_channel_get(stores: serde_json::Value) -> Result<NotificationChannelView, String>;

    /// 通知渠道配置保存（upsert 单行，无凭证入参）：空白 / 非法入参显式 `Err`（启用须有接收人）；返回落库记录。
    fn notification_channel_save(stores: serde_json::Value, enabled: bool, receiver_id: &str, receiver_name: Option<&str>) -> Result<serde_json::Value, String>;

    /// 渠道测试发送（async 网络 IO，留 tokio 运行时、不落阻塞池）：以应用身份向已配置接收人发一条测试文本消息；失败 `Err` 为后端映射的指引串（不含凭证）；未内置凭证 / 未配置接收人显式 `Err`。
    async fn notification_channel_test(stores: serde_json::Value) -> Result<(), String>;

    /// 设备码授权（async 网络 IO，留 tokio 运行时、不落阻塞池）：发起授权 → 经 `onEvent`（`Channel<DeviceAuthEvent>`）下发验证链接 / 用户码 / 有效期 → 轮询 token → 取当前用户 open_id 与姓名返回；用户 token 用完即弃、不落库；未内置凭证显式 `Err`。
    async fn notification_channel_authorize(on_event: serde_json::Value) -> Result<ChannelReceiver, String>;
}

impl Ops for () {
    fn export_bindings() -> Result<(), String> {
        super::export_bindings()
    }

    fn list_agent_providers(stores: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
        super::list_agent_providers(stores)
    }

    fn save_agent_provider(stores: serde_json::Value, id: Option<i64>, name: &str, protocol: serde_json::Value, base_url: &str, api_key: &str, models: serde_json::Value, tuning: AgentProviderTuning) -> Result<serde_json::Value, String> {
        super::save_agent_provider(stores, id, name, protocol, base_url, api_key, models, tuning)
    }

    fn delete_agent_provider(stores: serde_json::Value, id: i64) -> Result<bool, String> {
        super::delete_agent_provider(stores, id)
    }

    fn list_model_catalog() -> Result<serde_json::Value, String> {
        super::list_model_catalog()
    }

    fn list_agent_instances(stores: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
        super::list_agent_instances(stores)
    }

    fn save_agent_instance(stores: serde_json::Value, id: Option<i64>, name: &str, engine: serde_json::Value, provider_id: Option<i64>) -> Result<serde_json::Value, String> {
        super::save_agent_instance(stores, id, name, engine, provider_id)
    }

    fn delete_agent_instance(stores: serde_json::Value, id: i64) -> Result<bool, String> {
        super::delete_agent_instance(stores, id)
    }

    fn get_default_agent_instance(stores: serde_json::Value, root: &str) -> Result<Option<i64>, String> {
        super::get_default_agent_instance(stores, root)
    }

    fn set_default_agent_instance(stores: serde_json::Value, root: &str, id: i64) -> Result<(), String> {
        super::set_default_agent_instance(stores, root, id)
    }

    fn archi_graph(root: &str) -> Result<serde_json::Value, String> {
        super::archi_graph(root)
    }

    fn archi_module(root: &str, element: &str) -> Result<serde_json::Value, String> {
        super::archi_module(root, element)
    }

    fn archi_change_summary(app: serde_json::Value, root: &str, change_id: &str) -> Result<Option<serde_json::Value>, String> {
        super::archi_change_summary(app, root, change_id)
    }

    fn archi_drift(root: &str) -> Result<serde_json::Value, String> {
        super::archi_drift(root)
    }

    fn archi_file_tree(root: &str) -> Result<serde_json::Value, String> {
        super::archi_file_tree(root)
    }

    fn archi_api_check(root: &str) -> Result<serde_json::Value, String> {
        super::archi_api_check(root)
    }

    fn archi_api_format(root: &str) -> Result<serde_json::Value, String> {
        super::archi_api_format(root)
    }

    fn change_flow_start(app: serde_json::Value, on_event: serde_json::Value, root: &str, id: &str, auto_next_phase: bool) -> Result<serde_json::Value, String> {
        super::change_flow_start(app, on_event, root, id, auto_next_phase)
    }

    fn change_flow_stop(app: serde_json::Value, root: &str, id: &str) -> Result<(), String> {
        super::change_flow_stop(app, root, id)
    }

    fn change_flow_answer(app: serde_json::Value, root: &str, id: &str, answer: &str) -> Result<(), String> {
        super::change_flow_answer(app, root, id, answer)
    }

    fn change_flow_confirm(app: serde_json::Value, root: &str, id: &str, proceed: bool, sync_specs: bool) -> Result<(), String> {
        super::change_flow_confirm(app, root, id, proceed, sync_specs)
    }

    fn change_flow_watch(app: serde_json::Value, on_event: serde_json::Value, root: &str, id: &str) -> Result<(), String> {
        super::change_flow_watch(app, on_event, root, id)
    }

    fn list_changes(app: serde_json::Value, root: &str) -> serde_json::Value {
        super::list_changes(app, root)
    }

    fn get_change_detail(app: serde_json::Value, control: serde_json::Value, root: &str, id: &str) -> Result<Option<ChangeDetailUnified>, String> {
        super::get_change_detail(app, control, root, id)
    }

    fn read_artifact(app: serde_json::Value, root: &str, id: &str, kind: &str, source: &str) -> Option<serde_json::Value> {
        super::read_artifact(app, root, id, kind, source)
    }

    fn exec_output_path(app: serde_json::Value, root: &str, change_name: &str, exec_id: &str) -> Option<String> {
        super::exec_output_path(app, root, change_name, exec_id)
    }

    fn read_exec_command(app: serde_json::Value, root: &str, change_name: &str, exec_id: &str) -> Option<String> {
        super::read_exec_command(app, root, change_name, exec_id)
    }

    fn read_exec_output_delta(app: serde_json::Value, root: &str, change_name: &str, exec_id: &str, from_offset: i64) -> Option<ExecOutputChunk> {
        super::read_exec_output_delta(app, root, change_name, exec_id, from_offset)
    }

    fn get_change_test_report(app: serde_json::Value, root: &str, id: &str) -> Result<Option<serde_json::Value>, String> {
        super::get_change_test_report(app, root, id)
    }

    fn create_change(app: serde_json::Value, on_event: serde_json::Value, root: &str, name: &str, goal: &str, workflow_type: &str) -> Result<serde_json::Value, String> {
        super::create_change(app, on_event, root, name, goal, workflow_type)
    }

    fn archive_change(app: serde_json::Value, root: &str, id: &str) -> Result<serde_json::Value, String> {
        super::archive_change(app, root, id)
    }

    fn delete_change(app: serde_json::Value, root: &str, id: &str, clean_worktree: bool) -> Result<serde_json::Value, String> {
        super::delete_change(app, root, id, clean_worktree)
    }

    fn workspace_config(root: &str) -> Result<WorkspaceConfigReport, String> {
        super::workspace_config(root)
    }

    fn workspace_config_apply(root: &str, candidate: serde_json::Value) -> Result<WorkspaceConfigReport, String> {
        super::workspace_config_apply(root, candidate)
    }

    fn db_models(app: serde_json::Value, scope: serde_json::Value, root: &str) -> Result<Vec<serde_json::Value>, String> {
        super::db_models(app, scope, root)
    }

    fn db_records(app: serde_json::Value, scope: serde_json::Value, root: &str, model: &str, offset: i64, limit: i64) -> Result<serde_json::Value, String> {
        super::db_records(app, scope, root, model, offset, limit)
    }

    fn agent_start(app: serde_json::Value, on_event: serde_json::Value, root: &str, prompt: &str, permission_mode: serde_json::Value, session_id: Option<&str>, source: Option<&str>, source_ref: Option<&str>, agent: Option<i64>, cwd: Option<&str>) -> Result<serde_json::Value, String> {
        super::agent_start(app, on_event, root, prompt, permission_mode, session_id, source, source_ref, agent, cwd)
    }

    fn agent_stop(registry: serde_json::Value, root: &str, session_id: &str) -> Result<(), String> {
        super::agent_stop(registry, root, session_id)
    }

    fn agent_answer(registry: serde_json::Value, root: &str, session_id: &str, text: &str) -> Result<(), String> {
        super::agent_answer(registry, root, session_id, text)
    }

    fn agent_steer(steer: serde_json::Value, ask: serde_json::Value, root: &str, session_id: &str, text: &str) -> Result<(), String> {
        super::agent_steer(steer, ask, root, session_id, text)
    }

    fn agent_interrupt(registry: serde_json::Value, root: &str, session_id: &str) -> Result<(), String> {
        super::agent_interrupt(registry, root, session_id)
    }

    fn agent_queue_prompt(queue: serde_json::Value, registry: serde_json::Value, root: &str, session_id: &str, text: &str) -> Result<(), String> {
        super::agent_queue_prompt(queue, registry, root, session_id, text)
    }

    fn agent_session_watch(app: serde_json::Value, on_event: serde_json::Value, root: &str, session_id: &str, since_seq: i64) -> Result<(), String> {
        super::agent_session_watch(app, on_event, root, session_id, since_seq)
    }

    fn agent_sessions(app: serde_json::Value, root: &str, source: Option<&str>, source_ref: Option<&str>, offset: i64, limit: i64) -> Result<serde_json::Value, String> {
        super::agent_sessions(app, root, source, source_ref, offset, limit)
    }

    fn agent_session_transcript(app: serde_json::Value, root: &str, session_id: &str) -> Result<Vec<serde_json::Value>, String> {
        super::agent_session_transcript(app, root, session_id)
    }

    fn session_detail(app: serde_json::Value, root: &str, session_id: &str) -> Result<Option<serde_json::Value>, String> {
        super::session_detail(app, root, session_id)
    }

    fn session_tool_surface(app: serde_json::Value, root: &str, session_id: &str) -> Result<Vec<serde_json::Value>, String> {
        super::session_tool_surface(app, root, session_id)
    }

    fn list_change_chat_sessions(app: serde_json::Value, root: &str, id: &str, offset: i64, limit: i64) -> Result<serde_json::Value, String> {
        super::list_change_chat_sessions(app, root, id, offset, limit)
    }

    fn list_archi_chat_sessions(app: serde_json::Value, root: &str, offset: i64, limit: i64) -> Result<serde_json::Value, String> {
        super::list_archi_chat_sessions(app, root, offset, limit)
    }

    fn list_config_chat_sessions(app: serde_json::Value, root: &str, offset: i64, limit: i64) -> Result<serde_json::Value, String> {
        super::list_config_chat_sessions(app, root, offset, limit)
    }

    fn scan_explores(app: serde_json::Value, root: &str) -> Result<Vec<serde_json::Value>, String> {
        super::scan_explores(app, root)
    }

    fn explore_doc_path(root: &str, name: &str) -> Option<String> {
        super::explore_doc_path(root, name)
    }

    fn list_explore_records(app: serde_json::Value, root: &str) -> Result<Vec<serde_json::Value>, String> {
        super::list_explore_records(app, root)
    }

    fn create_explore_record(app: serde_json::Value, root: &str, name: Option<&str>) -> Result<serde_json::Value, String> {
        super::create_explore_record(app, root, name)
    }

    fn rename_explore_record(app: serde_json::Value, root: &str, name: &str, new_name: &str) -> Result<serde_json::Value, String> {
        super::rename_explore_record(app, root, name, new_name)
    }

    fn delete_explore_record(app: serde_json::Value, root: &str, name: &str) -> Result<bool, String> {
        super::delete_explore_record(app, root, name)
    }

    fn update_explore_title(app: serde_json::Value, root: &str, name: &str, title: &str) -> Result<serde_json::Value, String> {
        super::update_explore_title(app, root, name, title)
    }

    fn update_explore_workflow_type(app: serde_json::Value, root: &str, name: &str, workflow_type: &str) -> Result<serde_json::Value, String> {
        super::update_explore_workflow_type(app, root, name, workflow_type)
    }

    fn ensure_explore_session(app: serde_json::Value, root: &str, name: &str) -> Result<serde_json::Value, String> {
        super::ensure_explore_session(app, root, name)
    }

    fn promote_explore(app: serde_json::Value, on_event: serde_json::Value, root: &str, name: &str, workflow_type: &str) -> Result<serde_json::Value, String> {
        super::promote_explore(app, on_event, root, name, workflow_type)
    }

    fn read_file(path: &str, offset: Option<i64>, limit: Option<i64>) -> Result<Option<FileSlice>, String> {
        super::read_file(path, offset, limit)
    }

    fn notification_subscribe(app: serde_json::Value, on_event: serde_json::Value) -> Result<i64, String> {
        super::notification_subscribe(app, on_event)
    }

    fn notification_list(app: serde_json::Value, offset: i64, limit: i64) -> Result<serde_json::Value, String> {
        super::notification_list(app, offset, limit)
    }

    fn notification_mark_read(app: serde_json::Value, ids: &[String]) -> Result<i64, String> {
        super::notification_mark_read(app, ids)
    }

    fn notification_mark_all_read(app: serde_json::Value) -> Result<i64, String> {
        super::notification_mark_all_read(app)
    }

    fn notification_record(app: serde_json::Value, record: serde_json::Value) -> Result<(), String> {
        super::notification_record(app, record)
    }

    fn code_stats(root: &str, depth: i64) -> Result<CodeStatsReport, String> {
        super::code_stats(root, depth)
    }

    fn update_check(app: serde_json::Value, session: serde_json::Value) -> Result<Option<UpdateInfo>, String> {
        super::update_check(app, session)
    }

    fn update_download(session: serde_json::Value, on_event: serde_json::Value) -> Result<(), String> {
        super::update_download(session, on_event)
    }

    fn update_install(session: serde_json::Value) -> Result<(), String> {
        super::update_install(session)
    }

    fn watch_subscribe(registry: serde_json::Value, on_event: serde_json::Value, path: &str) -> Result<i64, String> {
        super::watch_subscribe(registry, on_event, path)
    }

    fn watch_unsubscribe(registry: serde_json::Value, subscription_id: i64) -> Result<bool, String> {
        super::watch_unsubscribe(registry, subscription_id)
    }

    fn list_workspaces(stores: serde_json::Value) -> Result<Vec<serde_json::Value>, String> {
        super::list_workspaces(stores)
    }

    fn add_workspace(app: serde_json::Value, root: &str) -> Result<serde_json::Value, String> {
        super::add_workspace(app, root)
    }

    fn remove_workspace(stores: serde_json::Value, root: &str) -> Result<bool, String> {
        super::remove_workspace(stores, root)
    }

    fn notification_channel_get(stores: serde_json::Value) -> Result<NotificationChannelView, String> {
        super::notification_channel_get(stores)
    }

    fn notification_channel_save(stores: serde_json::Value, enabled: bool, receiver_id: &str, receiver_name: Option<&str>) -> Result<serde_json::Value, String> {
        super::notification_channel_save(stores, enabled, receiver_id, receiver_name)
    }

    async fn notification_channel_test(stores: serde_json::Value) -> Result<(), String> {
        super::notification_channel_test(stores).await
    }

    async fn notification_channel_authorize(on_event: serde_json::Value) -> Result<ChannelReceiver, String> {
        super::notification_channel_authorize(on_event).await
    }
}
