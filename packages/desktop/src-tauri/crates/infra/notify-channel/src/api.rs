//! 渠道业务层：设备码授权（发起 + 轮询）、应用 token、发送文本消息。
//!
//! 全部函数对 `T: HttpTransport` 泛型传递（不装箱）；凭证与 token 不进日志 /
//! 错误串 / 请求摘要。设备码流的用户 token 用完即弃、不落库；应用 token 由
//! worker 在进程内缓存（本文件只提供取 token 的低层函数）。

use std::time::Duration;

use tokio::time::Instant;

use crate::credentials::Credentials;
use crate::protocol::{
    classify_device_poll, classify_messages_response, encode_form, messages_create_body,
    optional_i64, optional_str, parse_app_token, parse_json_object, required_str, ChannelError,
    DevicePollOutcome, CLIENT_CREDENTIALS_GRANT_TYPE, DEVICE_AUTHORIZE_URL, DEVICE_GRANT_TYPE,
    DEVICE_SCOPE, MESSAGES_CREATE_URL, TEST_MESSAGE_TEXT, TOKEN_URL, USERS_CURRENT_URL,
};
use crate::transport::{HttpRequest, HttpTransport, TransportError};

/// 瞬态失败最大重试次数（初次 + 3 次重试 = 共 4 次尝试）。
pub(crate) const MAX_TRANSIENT_RETRIES: usize = 3;
/// 指数退避基数（1s → 2s → 4s）。
pub(crate) const BACKOFF_BASE: Duration = Duration::from_secs(1);
/// 应用 token 过期余量（提前 60s 视为过期，避免临界失效）。
pub(crate) const TOKEN_EXPIRY_MARGIN: Duration = Duration::from_secs(60);
/// 设备码轮询默认间隔（秒；`interval` 缺省 / 非正时采用）。
pub(crate) const DEVICE_POLL_DEFAULT_INTERVAL_SECS: i64 = 5;
/// `slow_down` 时的轮询间隔增量（秒）。
pub(crate) const DEVICE_SLOW_DOWN_STEP_SECS: i64 = 5;
/// 应用 token 缺省有效期（秒）。
pub(crate) const DEFAULT_TOKEN_EXPIRES_IN: i64 = 7200;
/// 设备码授权缺省窗口（秒）。
pub(crate) const DEFAULT_DEVICE_EXPIRES_IN: i64 = 600;
/// 轮询间隔上限（秒）：防止 `slow_down` 无限增长与超长 sleep。
const MAX_POLL_INTERVAL_SECS: i64 = 300;
/// 授权窗口上限（秒）：防止异常 `expires_in` 把 `Instant` 加法推溢出。
const MAX_DEVICE_WINDOW_SECS: i64 = 86_400;

/// 设备码授权首跳产物（不 derive `Debug`：不暴露 `device_code`）。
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

/// 授权取回的接收人信息：`receiver_id` 为当前授权用户 open_id，`receiver_name` 为
/// 姓名回显（可空）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiverInfo {
    /// 接收人 open_id。
    pub receiver_id: String,
    /// 接收人姓名（可空）。
    pub receiver_name: Option<String>,
}

/// 网络层错误 → 渠道失败面（错误串不含凭证与请求体）。
fn transport_error(error: TransportError) -> ChannelError {
    ChannelError::Transport(error.message)
}

fn form_request(url: &str, body: Vec<u8>) -> HttpRequest {
    HttpRequest {
        method: "POST".to_owned(),
        url: url.to_owned(),
        headers: vec![(
            "Content-Type".to_owned(),
            "application/x-www-form-urlencoded".to_owned(),
        )],
        body,
    }
}

/// 应用 token（`client_credentials`）：返回 `(access_token, expires_in)`。
pub(crate) async fn client_credentials<T: HttpTransport>(
    transport: &T,
    credentials: &Credentials,
) -> Result<(String, i64), ChannelError> {
    let body = encode_form(&[
        ("grant_type", CLIENT_CREDENTIALS_GRANT_TYPE),
        ("client_id", &credentials.client_id),
        ("client_secret", &credentials.client_secret),
    ])?;
    let response = transport
        .send(form_request(TOKEN_URL, body))
        .await
        .map_err(transport_error)?;
    parse_app_token(response.status, &response.body, DEFAULT_TOKEN_EXPIRES_IN)
}

/// 设备码授权首跳（`POST /oauth2/device/authorize`）：表单 `client_id` + `scope`。
pub(crate) async fn device_authorize<T: HttpTransport>(
    transport: &T,
    credentials: &Credentials,
) -> Result<DeviceCode, ChannelError> {
    let body = encode_form(&[
        ("client_id", &credentials.client_id),
        ("scope", DEVICE_SCOPE),
    ])?;
    let response = transport
        .send(form_request(DEVICE_AUTHORIZE_URL, body))
        .await
        .map_err(transport_error)?;
    parse_device_code(response.status, &response.body)
}

/// 设备码授权响应解析：六字段逐值取；`interval` 缺省 5、`expires_in` 缺省 600，
/// `verification_uri_complete` 缺失时回落 `verification_uri`。
fn parse_device_code(status: u16, body: &[u8]) -> Result<DeviceCode, ChannelError> {
    if !(200..300).contains(&status) {
        return Err(crate::protocol::classify_http_failure(status, body));
    }
    let value = parse_json_object(body)?;
    let device_code = required_str(&value, "device_code")?;
    let user_code = required_str(&value, "user_code")?;
    let verification_uri = optional_str(&value, "verification_uri").unwrap_or_default();
    let verification_uri_complete = optional_str(&value, "verification_uri_complete")
        .unwrap_or_else(|| verification_uri.clone());
    let interval = optional_i64(&value, "interval", DEVICE_POLL_DEFAULT_INTERVAL_SECS);
    let expires_in = optional_i64(&value, "expires_in", DEFAULT_DEVICE_EXPIRES_IN);
    Ok(DeviceCode {
        device_code,
        user_code,
        verification_uri,
        verification_uri_complete,
        interval,
        expires_in,
    })
}

/// 设备码轮询换用户 token（`POST /oauth2/token`）：`authorization_pending` / `slow_down`
/// 为继续信号，拿到 token 即返回。
pub(crate) async fn poll_device_token<T: HttpTransport>(
    transport: &T,
    credentials: &Credentials,
    device_code: &str,
) -> Result<DevicePollOutcome, ChannelError> {
    let body = encode_form(&[
        ("grant_type", DEVICE_GRANT_TYPE),
        ("device_code", device_code),
        ("client_id", &credentials.client_id),
        ("client_secret", &credentials.client_secret),
    ])?;
    let response = transport
        .send(form_request(TOKEN_URL, body))
        .await
        .map_err(transport_error)?;
    classify_device_poll(response.status, &response.body)
}

/// 取当前授权用户（`GET /v7/users/current`，Bearer 用户 token）：`data.id` 必填，
/// `data.user_name` 可空。
pub(crate) async fn users_current<T: HttpTransport>(
    transport: &T,
    user_token: &str,
) -> Result<ReceiverInfo, ChannelError> {
    let request = HttpRequest {
        method: "GET".to_owned(),
        url: USERS_CURRENT_URL.to_owned(),
        headers: vec![("Authorization".to_owned(), format!("Bearer {user_token}"))],
        body: Vec::new(),
    };
    let response = transport.send(request).await.map_err(transport_error)?;
    if !(200..300).contains(&response.status) {
        return Err(crate::protocol::classify_http_failure(
            response.status,
            &response.body,
        ));
    }
    let value = parse_json_object(&response.body)?;
    let data = value
        .get("data")
        .filter(|data| data.is_object())
        .ok_or_else(|| ChannelError::Protocol("响应缺少必需字段：data".to_owned()))?;
    let receiver_id = required_str(data, "id")?;
    let receiver_name = optional_str(data, "user_name");
    Ok(ReceiverInfo {
        receiver_id,
        receiver_name,
    })
}

/// 发文本消息（`POST /v7/messages/create`，Bearer 应用 token）：成功即 `Ok(())`。
pub(crate) async fn messages_create<T: HttpTransport>(
    transport: &T,
    app_token: &str,
    receiver_id: &str,
    content: &str,
) -> Result<(), ChannelError> {
    let body = messages_create_body(receiver_id, content)?;
    let request = HttpRequest {
        method: "POST".to_owned(),
        url: MESSAGES_CREATE_URL.to_owned(),
        headers: vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Authorization".to_owned(), format!("Bearer {app_token}")),
        ],
        body,
    };
    let response = transport.send(request).await.map_err(transport_error)?;
    classify_messages_response(response.status, &response.body)
}

/// 发起设备码授权（`POST /oauth2/device/authorize`）：返回 `device_code` / `user_code` /
/// 验证链接 / 轮询间隔 / 授权窗口；失败分类见 [`ChannelError`]。
pub async fn request_device_code<T: HttpTransport>(
    transport: &T,
    credentials: &Credentials,
) -> Result<DeviceCode, ChannelError> {
    device_authorize(transport, credentials).await
}

/// 轮询设备码授权并取当前用户信息：按 `interval` 轮询 `POST /oauth2/token`
///（`authorization_pending` 继续、`slow_down` 间隔 +5s），整段以 `expires_in` 为
/// 截止；成功后以用户 token 调 `GET /v7/users/current` 取 open_id 与姓名，用户
/// token 用完即弃（不落库）。
pub async fn poll_device_authorization<T: HttpTransport>(
    transport: &T,
    credentials: &Credentials,
    code: &DeviceCode,
) -> Result<ReceiverInfo, ChannelError> {
    let window_secs = code.expires_in.clamp(1, MAX_DEVICE_WINDOW_SECS) as u64;
    let deadline = Instant::now() + Duration::from_secs(window_secs);
    let mut interval_secs = if code.interval > 0 {
        code.interval.min(MAX_POLL_INTERVAL_SECS)
    } else {
        DEVICE_POLL_DEFAULT_INTERVAL_SECS
    };
    loop {
        tokio::time::sleep(Duration::from_secs(interval_secs as u64)).await;
        if Instant::now() >= deadline {
            return Err(ChannelError::DeviceCodeExpired);
        }
        match poll_device_token(transport, credentials, &code.device_code).await? {
            DevicePollOutcome::Pending => {}
            DevicePollOutcome::SlowDown => {
                interval_secs =
                    (interval_secs + DEVICE_SLOW_DOWN_STEP_SECS).min(MAX_POLL_INTERVAL_SECS);
            }
            DevicePollOutcome::Token(token) => {
                // 用户 token 只用于取当前用户信息，用完即弃（不缓存、不落库）
                return users_current(transport, &token).await;
            }
        }
    }
}

/// 测试发送：以应用身份（`client_credentials` 取 token）向指定接收人发一条固定
/// 文本测试消息；失败分类见 [`ChannelError`]（`Display` 即指引串）。
pub async fn send_test_message<T: HttpTransport>(
    transport: &T,
    credentials: &Credentials,
    receiver_id: &str,
) -> Result<(), ChannelError> {
    if receiver_id.trim().is_empty() {
        return Err(ChannelError::InvalidInput("接收人不得为空白".to_owned()));
    }
    let (token, _expires_in) = client_credentials(transport, credentials).await?;
    messages_create(transport, &token, receiver_id, TEST_MESSAGE_TEXT).await
}
