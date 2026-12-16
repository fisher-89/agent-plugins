// 生成于 archi-api 0.1.0 · common.json@sha256:1f8f0ec14abb —— 勿手改
// 实现文件用 `#[path = "<入口主干>.i.rs"] mod api_gen; pub use api_gen::{...};` 引入类型
// class 手写 `impl <C>Protocol for <C>`，function 手写 `pub fn <f>`（成员与签名由编译器检查）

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

// 函数类型别名：消费方需要函数的类型面时 import 本别名（值仍手写 `pub fn`）
pub type Catalog = fn() -> ModelCatalog;
pub type ParseModelSpec = fn(&str) -> Result<ModelSpec, String>;
pub type ComposeTurn = fn(serde_json::Value, serde_json::Value, serde_json::Value, serde_json::Value, serde_json::Value, serde_json::Value, Option<i64>, &str, serde_json::Value, serde_json::Value) -> Result<ComposedTurn, String>;
pub type ToolSurface = fn(serde_json::Value, &str) -> Result<Vec<serde_json::Value>, String>;
pub type WriteAtomic = fn(&str, &str) -> Result<serde_json::Value, String>;
pub type InitEngineLog = fn(&str) -> ();
pub type AppendEngineLog = fn(&str) -> ();
pub type InstallEnginePanicHook = fn() -> ();
pub type SessionQuery = fn(serde_json::Value) -> serde_json::Value;

// 签名见证：契约与实现的编译期绑定（参数数或类型不符即 E0308）
const _: Catalog = super::catalog;
const _: ParseModelSpec = super::parse_model_spec;
const _: ComposeTurn = super::compose_turn;
const _: ToolSurface = super::tool_surface;
const _: WriteAtomic = super::write_atomic;
const _: InitEngineLog = super::init_engine_log;
const _: AppendEngineLog = super::append_engine_log;
const _: InstallEnginePanicHook = super::install_engine_panic_hook;
const _: SessionQuery = super::session_query;
