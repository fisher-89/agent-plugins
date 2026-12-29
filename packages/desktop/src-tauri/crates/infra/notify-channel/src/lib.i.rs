// >>> archi-protocol-header
// 协议（手写真相，签名只写一次）：Backend.Infra.NotifyChannel 的公共面。公共面判据：`trait Ops` 的方法 = op、
// `pub struct` / `enum` / `type` = type、非 `pub` = 内部。
// 签名写进 `trait Ops` 方法默认体（体内转发 `super::` 同名实现，参数/返回不符由编译器 E0061 / E0308 报）；
// 头部加 `#[allow(dead_code, async_fn_in_trait)]`，async 直接写 `async fn`。
// 见证：`impl Ops for () {}`（空，仅作 S2 见证标记）。
// 接线：在 ./packages/desktop/src-tauri/crates/infra/notify-channel/src/lib.rs 写 `#[path = "lib.i.rs"] pub mod _api;`（不新增接线时忽略本行）。
// 跨元素：只用 `use crate::<链>::_api::X;` 引用别的元素的协议，并在 relation 的 apis ∪ types 列名。
// 红线：MUST NOT `use` 实现文件；本块由 `archi_api_format` 幂等替换，MUST NOT 手改块内文本。
// <<<

/// 构建期内置的 WPS 应用凭证载体：不落库、不进设置页、不进日志 / 错误串 / `Debug` 输出（不 derive `Debug`，手写遮蔽）；本 crate 是两枚构建期凭证环境变量的唯一读取点。构造经 [`builtin_credentials`]（构建期读取）或 `Credentials::new`（测试 / 假凭证）。
pub struct Credentials;

/// 一次 HTTP 请求的哑管道载荷：只收发字节（不解析 JSON、不判状态码）；URL 为生产常量（不经 env 注入 base URL）。
pub struct HttpRequest {
    /// HTTP 方法（`GET` / `POST`）。
    pub method: String,
    /// 完整请求 URL（生产常量）。
    pub url: String,
    /// 请求头 `(name, value)` 对（`Authorization` 头只在请求构造期拼装、不进日志）。
    pub headers: Vec<(String, String)>,
    /// 请求体原始字节（表单 / JSON 均在协议层编码成字节）。
    pub body: Vec<u8>,
}

/// HTTP 响应回执：状态码 + 原始字节；解析与分类归协议层。
pub struct HttpResponse {
    /// HTTP 状态码。
    pub status: u16,
    /// 响应体原始字节。
    pub body: Vec<u8>,
}

/// 网络层错误（连接失败 / 超时等瞬态）：与「HTTP 非 2xx」是两类；不含凭证与请求体。
pub struct TransportError {
    /// 网络层错误描述（不含凭证、不含请求体）。
    pub message: String,
}

/// 传输缝（哑管道抽象）：只收发字节；业务函数对 `T: HttpTransport` 泛型传递、不装箱。测试只注入脚本化假实现；真实实现只有 [`ReqwestTransport`] 一处。
pub struct HttpTransport;

/// 唯一真实传输实现：reqwest 薄适配（全 crate 唯一出现 reqwest 类型的地方；测试代码 MUST NOT 构造）。
pub struct ReqwestTransport;

/// 外部 IM 渠道 sink（实现 `notification::Sink`）：仅 `kind = Event` 且 `level ∈ {Success, Error}` 入队；内部有界队列容量 64（由 [`channel_sink`] 单点创建）；`deliver` 同步、非阻塞、无返回值，满则丢弃并留一行 `eprintln!`，关闭则静默。
pub struct ChannelSink;

/// 设备码授权首跳产物：`device_code` 只在本进程内流转（不落库、不进日志）；`verification_uri_complete` / `user_code` / `expires_in` 供授权事件下发。不 derive `Debug`。
pub struct DeviceCode {
    /// 设备码（轮询 token 的凭据，用完即弃、不落库）。
    pub device_code: String,
    /// 用户码（形如 `XXXX-XXXX`，供页面展示）。
    pub user_code: String,
    /// 验证页基址（`verification_uri_complete` 缺失时的兜底）。
    pub verification_uri: String,
    /// 完整验证链接（页面展示并交系统浏览器打开）。
    pub verification_uri_complete: String,
    /// 轮询间隔（秒；缺省 5）。
    pub interval: i64,
    /// 授权窗口时长（秒；约 600，到点即截止）。
    pub expires_in: i64,
}

/// 授权取回的接收人信息：`receiver_id` 为当前授权用户 open_id，`receiver_name` 为姓名回显（可空）。
pub struct ReceiverInfo {
    /// 接收人 open_id。
    pub receiver_id: String,
    /// 接收人姓名（可空）。
    pub receiver_name: Option<String>,
}

/// 渠道失败面（封闭词表）：已知失败语义在协议层单点分类；`Display` 输出面向用户的中文指引串（inline 呈现，前端不解析错误码），错误串 MUST NOT 拼接凭证。
pub enum ChannelError {
    /// 构建未内置凭证（本地构建常态）。
    CredentialsAbsent,
    /// `invalid_client`：凭证无效或已在开放平台重置。
    InvalidClient,
    /// `invalid_scope` / `400000003`：权限未开通或版本未审批。
    InvalidScope,
    /// `403000001` / `ErrPrivileges`：企业套餐权益不足。
    Privileges,
    /// `no valid receiver`：应用可用范围不含接收人。
    NoValidReceiver,
    /// `access_denied`：用户拒绝授权。
    AccessDenied,
    /// 设备码过期 / 授权窗口到期。
    DeviceCodeExpired,
    /// 网络层瞬态错误（连接失败 / 超时）。
    Transport(String),
    /// 未归类的 HTTP 失败（状态码 + 响应摘要；不含凭证）。
    Http { status: u16, detail: String },
    /// 响应无法解析或必需字段缺失。
    Protocol(String),
    /// 入参非法（如接收人空白）。
    InvalidInput(String),
}

/// 本元素的公共操作面（只声明不实现）。
#[allow(dead_code, async_fn_in_trait)]
trait Ops {
    /// 读构建期内置凭证：两枚构建期环境常量任一缺失或空白 ⇒ `None`（未内置）；本 crate 是这两枚环境变量的唯一读取点。
    fn builtin_credentials() -> Option<Credentials> {
        super::builtin_credentials()
    }

    /// 创建渠道 sink 与配套接收端：内部建容量 64 的有界通道（容量单点在本 crate）；返回 `(sink, rx)`，`rx` 实型 `tokio::sync::mpsc::Receiver<notification::Notification>`，交 [`run_worker`] 由壳侧 `tauri::async_runtime::spawn` 启动。
    fn channel_sink() -> (ChannelSink, serde_json::Value) {
        super::channel_sink()
    }

    /// 渠道 worker：单协程 FIFO 消费 `rx`；凭证缺失 ⇒ 排空静默丢弃；逐条读全局库渠道配置（未启用 / 接收人缺失 ⇒ 静默丢弃）→ 组消息（正文 ≤1024 字符截断）→ 应用 token 缓存（`client_credentials`，进程内、不落库）→ `POST /v7/messages/create`；5xx / 网络瞬态重试 3 次指数退避、4xx 永久仅留痕、401 重取 token 重试一次；`rx` 实型 `tokio::sync::mpsc::Receiver<notification::Notification>`、`store` 实型 `std::sync::Arc<store::Store>`（全局库实例）；退出随通道关闭（不 flush 队列与在飞请求，不加关停握手）。
    async fn run_worker<T: HttpTransport>(
        rx: serde_json::Value,
        store: serde_json::Value,
        transport: T,
        credentials: Option<Credentials>,
    ) {
        super::run_worker(rx, store, transport, credentials).await
    }

    /// 发起设备码授权（`POST /oauth2/device/authorize`）：返回 `device_code` / `user_code` / 验证链接 / 轮询间隔 / 授权窗口；失败分类见 [`ChannelError`]。
    async fn request_device_code<T: HttpTransport>(
        transport: &T,
        credentials: &Credentials,
    ) -> Result<DeviceCode, ChannelError> {
        super::request_device_code(transport, credentials).await
    }

    /// 轮询设备码授权并取当前用户信息：按 `interval` 轮询 `POST /oauth2/token`（`authorization_pending` 继续、`slow_down` 递增间隔），按 `expires_in` 自行截止；成功后以用户 token 调 `GET /v7/users/current` 取 open_id 与姓名，用户 token 用完即弃（不落库）。
    async fn poll_device_authorization<T: HttpTransport>(
        transport: &T,
        credentials: &Credentials,
        code: &DeviceCode,
    ) -> Result<ReceiverInfo, ChannelError> {
        super::poll_device_authorization(transport, credentials, code).await
    }

    /// 测试发送：以应用身份（`client_credentials` 取 token）向指定接收人发一条固定文本测试消息；失败分类见 [`ChannelError`]（`Display` 即指引串）。
    async fn send_test_message<T: HttpTransport>(
        transport: &T,
        credentials: &Credentials,
        receiver_id: &str,
    ) -> Result<(), ChannelError> {
        super::send_test_message(transport, credentials, receiver_id).await
    }
}

impl Ops for () {}
