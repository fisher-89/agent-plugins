// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Infra.AgentRuntime 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/infra/agent/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod api_gen;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::api_gen::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

use serde::{Deserialize, Serialize};

/// 组合根装配产物：内核 + 解析好的 runner + store 查询面（续会话校验）+ 快照定型双面。命令层经 `begin` 发起一轮（会话系统提示词快照的拍存 / 读回 / 补拍也在其中）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ComposedTurn;

/// 模型目录的单模型条目：完整模型原文 + 能力元数据（预填用）+ 模型级 effort 覆盖。目录只是建议面——不参与保存期校验、不参与运行期解析。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogModel {
    /// 完整模型原文（可含 `[1m]` 后缀，MUST NOT 另造「后缀位」或第二份裸名）。
    pub value: String,
    /// 标称上下文窗长（token，建议预填值；null = 该输入框不预填）。含 `[1m]` 后缀的条目恒为 1_000_000。
    pub context_length: Option<u64>,
    /// 标称最大输出（token，建议预填值；null = 不预填）。
    pub max_tokens: Option<u64>,
    /// 是否支持思考强度（false ⇒ 该条目 effort 建议为空）。
    pub supports_thinking: bool,
    /// 模型级 effort 覆盖：非 null（含空数组 = 显式「无建议」）优先于协议级，null = 继承协议级。
    pub efforts: Option<Vec<String>>,
}

/// 模型目录的单协议段：协议级 effort **建议**值域 + 该协议的常用模型条目。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogProtocol {
    /// 协议（复用 store 线值枚举——「协议」不造第二份真源）。
    pub protocol: serde_json::Value,
    /// 协议级 effort 建议值域（非校验值域：保存期不查成员，自定义值必须能存）。
    pub efforts: Vec<String>,
    /// 该协议的常用模型条目（非空）。
    pub models: Vec<CatalogModel>,
}

/// 两级模型目录根（`protocols` 非空、每条协议 `models` 非空）：provider 管理页的建议面。形状（两级目录 + 不变量）才是契约，名单本身是编译期手写的知情代价。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelCatalog {
    /// 按协议分组的条目段。
    pub protocols: Vec<CatalogProtocol>,
}

/// 引擎门面连接配置字段面（协议 + 凭据 + 端点 + 双档模型，连接必需项）。可空调参 `context_length` / `max_tokens` MUST NOT 进本类型——它们经门面旁路 builder 抵达引擎；凭据不入日志。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub struct EngineConfig {
    /// 模型协议（决定 `base_url` 语义与 wire）。
    pub protocol: serde_json::Value,
    /// 认证凭据（bearer token / `x-api-key`，由 rig 按协议内建）。
    pub api_key: String,
    /// 协议对应端点 base_url（openai 含版本段；anthropic 的 `/v1` / `/messages` 后缀由 rig 归一化）。
    pub base_url: String,
    /// 高能力档模型标识（可带 `[1m]` 后缀，解析归引擎侧单点）。
    pub model_high: String,
    /// 轻量档模型标识（同上）。
    pub model_low: String,
}

/// 模型名解析产物：裸名（实际发给 provider 的 `model`）+ 窗长候选（后缀在场是 1M beta 判定的唯一可考表示）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelSpec {
    /// 裸模型名（后缀已剥离、两端空白已裁剪）。
    pub name: String,
    /// 窗长候选：非 null = 该档窗长由模型名后缀定档（覆盖 `context_length`）；null = 走 provider `context_length` / 128K 缺省启发式。
    pub length: Option<u64>,
}

/// 模型名后缀非法（保存期与启动期共用）：只承载模型名原文与原因——结构上不可能含凭据（错误串的机密边界由类型保证）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelSpecError {
    /// 原始模型名（用户填写的原文形态）。
    pub raw: String,
    /// 非法原因（中文短语，供拼错误串）。
    pub reason: String,
}

/// 引擎二值（`agent_start` 的 `engine` 参数值域，serde camelCase）：`cli` 为退役态·协议预留（多租户机制保留，CLI 租户实现已退役、无生产构造路径）；`sdk` 为唯一活档。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum EngineKind {
    /// 本机 claude CLI 租户（退役态·协议预留）
    Cli,
    /// 进程内 sdk 租户（唯一活档）
    Sdk,
}

/// worker 会话执行器：绑定组合 turn + run 事件出口，实现编排域 `WorkerAgentPort`（一轮会话执行全流程）。组合根以 run 作用域一次 compose 后注入。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct KernelWorkerPort;

/// 引擎门面：`runner_for` 是引擎构造唯一 match 点（编排层零引擎分支）。`resume` 装载缝、sdk 引擎四项旁路载荷（窗长 / 输出上限 / `web_search` / `efforts`）与 explore 专用工具、DB 只读工具、ask 注册表、生成物写盘端口等句柄随门面持有，按引擎分发。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct EngineFacade;

/// 本元素的公共操作面（只声明不实现）。
pub trait Ops {
    /// 模型目录读数：纯静态表、零 IO、零参数、零凭据；每次返回新构造的对象（不引共享缓存单例）。只作建议面，运行期取值链与保存期校验都不查目录成员。
    fn catalog() -> ModelCatalog;

    /// 模型名解析纯函数单点（保存期与启动期共用）：末尾 `[1m]`（ASCII 大小写不敏感、两端空白裁剪）→ 裸名 + 1M 窗长候选；其余方括号形态（非末尾 / 非 1m / 内空白）一律显式失败；无后缀 → 裸名 + null。空串 / 全空白是合法空模型名（齐备性由启动期兜底），但 `[1m]` 后缀缺裸名显式失败。
    fn parse_model_spec(raw: &str) -> Result<ModelSpec, ModelSpecError>;

    /// 运行发起解析 + 装配（解析单点）：按 workspace 默认 / 显式实例 / sdk provider 解析引擎与参数，组装会话内核、runner 与 store 查询面，产出可发起一轮的 `ComposedTurn`。解析缺省或 provider 缺件显式失败（引导管理页）；`Cli` 实例拒收。
    fn compose_turn(stores: serde_json::Value, registry: serde_json::Value, streams: serde_json::Value, ask_registry: serde_json::Value, steer_registry: serde_json::Value, store: serde_json::Value, agent: Option<i64>, workspace_root: &str, ask_port: serde_json::Value, artifact_writer: serde_json::Value, app_version: &str) -> Result<ComposedTurn, String>;

    /// 会话可用工具清单（只读投影）：按 provenance 装配注入面后投影成挂载定义的名字 / 描述 / 参数原文三项（序 = 挂载清单序）。不读写库与文件；装配失败原样直透。
    fn tool_surface(provenance: serde_json::Value, prompt: &str) -> Result<Vec<serde_json::Value>, String>;

    /// 原子写回单点（全仓唯一落盘实现）：同目录临时文件 + rename 覆盖，失败清临时文件。父目录缺失即失败且不代建目录——写面只在既有目录内替换文件。
    fn write_atomic(path: &str, content: &str) -> Result<(), String>;

    /// 初始化引擎日志目录（进程一次，重复调用幂等保留首值；目录不预建，首次写入时随文件创建失败而静默）。
    fn init_engine_log(dir: &str);

    /// 追加一行引擎日志（未初始化或 IO 失败静默；unix 毫秒前缀）。
    fn append_engine_log(line: &str);

    /// panic 钩子：panic 信息追加进引擎日志后链式调用既有默认 hook（GUI 进程无控制台，日志补观测半边）。
    fn install_engine_panic_hook();

    /// 会话域查询面构造（core 查询契约的 store 实现单点）：查询命令直查与内核组合根装配共用底座。
    fn session_query(store: serde_json::Value) -> serde_json::Value;
}

impl Ops for () {
    fn catalog() -> ModelCatalog {
        super::catalog()
    }

    fn parse_model_spec(raw: &str) -> Result<ModelSpec, ModelSpecError> {
        super::parse_model_spec(raw)
    }

    fn compose_turn(stores: serde_json::Value, registry: serde_json::Value, streams: serde_json::Value, ask_registry: serde_json::Value, steer_registry: serde_json::Value, store: serde_json::Value, agent: Option<i64>, workspace_root: &str, ask_port: serde_json::Value, artifact_writer: serde_json::Value, app_version: &str) -> Result<ComposedTurn, String> {
        super::compose_turn(stores, registry, streams, ask_registry, steer_registry, store, agent, workspace_root, ask_port, artifact_writer, app_version)
    }

    fn tool_surface(provenance: serde_json::Value, prompt: &str) -> Result<Vec<serde_json::Value>, String> {
        super::tool_surface(provenance, prompt)
    }

    fn write_atomic(path: &str, content: &str) -> Result<(), String> {
        super::write_atomic(path, content)
    }

    fn init_engine_log(dir: &str) {
        super::init_engine_log(dir)
    }

    fn append_engine_log(line: &str) {
        super::append_engine_log(line)
    }

    fn install_engine_panic_hook() {
        super::install_engine_panic_hook()
    }

    fn session_query(store: serde_json::Value) -> serde_json::Value {
        super::session_query(store)
    }
}

/// 续会话转录装载缝（引擎中立数据）：session_id → 事件转录。`None` = 会话不存在或非 sdk 产出；`Err` = 库读取失败。
pub type ResumeTranscript =
    std::sync::Arc<dyn Fn(&str) -> Result<Option<Vec<agent::AgentEvent>>, String> + Send + Sync>;
