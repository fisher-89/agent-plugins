//! 协议层纯函数：URL 常量、表单与 JSON 编解码、响应解析、错误分类、消息文本
//! 合成与截断、终态过滤判据。
//!
//! 本文件零 IO（不触网、不读盘、不读环境变量）：URL 为生产常量，不经 env 注入
//! base URL。失败语义在 [`ChannelError`] 单点收口，`Display` 即面向用户的指引串
//! （inline 呈现，前端不解析错误码），错误串 MUST NOT 拼接凭证。

use std::fmt;

use ::notification::{Notification, NotificationKind, NotificationLevel};

/// 设备码授权端点（`POST`，表单 `client_id` + `scope`）。
pub(crate) const DEVICE_AUTHORIZE_URL: &str = "https://openapi.wps.cn/oauth2/device/authorize";
/// token 端点（`POST`：`client_credentials` 应用 token / 设备码轮询用户 token）。
pub(crate) const TOKEN_URL: &str = "https://openapi.wps.cn/oauth2/token";
/// 当前授权用户端点（`GET`，Bearer 用户 token）。
pub(crate) const USERS_CURRENT_URL: &str = "https://openapi.wps.cn/v7/users/current";
/// 发送文本消息端点（`POST`，Bearer 应用 token）。
pub(crate) const MESSAGES_CREATE_URL: &str = "https://openapi.wps.cn/v7/messages/create";

/// 设备码流请求的权限范围（取当前用户 open_id 与姓名）。
pub(crate) const DEVICE_SCOPE: &str = "kso.user_base.read";
/// 设备码流 token 交换的 `grant_type`（RFC 8628）。
pub(crate) const DEVICE_GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// 应用 token 的 `grant_type`。
pub(crate) const CLIENT_CREDENTIALS_GRANT_TYPE: &str = "client_credentials";
/// 消息接收人类型：用户 open_id。
pub(crate) const RECEIVER_TYPE_USER: &str = "user";
/// 消息正文最大字符数（Unicode 字符计数）。
pub(crate) const MAX_MESSAGE_CHARS: usize = 1024;
/// 测试发送的固定文本（成功即表示配置可用）。
pub(crate) const TEST_MESSAGE_TEXT: &str =
    "【Dev Team】WPS 协作通知渠道测试消息：收到即表示配置成功。";

/// 渠道失败面（封闭词表，11 变体）：已知失败语义在协议层单点分类；`Display` 输出
/// 面向用户的中文指引串，MUST NOT 拼接凭证。
#[derive(Debug, Clone, PartialEq, Eq)]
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

impl fmt::Display for ChannelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CredentialsAbsent => {
                write!(f, "未内置 WPS 应用凭证：请设 env 后重新构建，或安装正式版")
            }
            Self::InvalidClient => write!(f, "WPS 应用凭证无效或已重置：请更新到最新版本后重试"),
            Self::InvalidScope => write!(
                f,
                "WPS 应用权限未开通或版本未审批：请在开放平台申请权限并等待版本发布审批"
            ),
            Self::Privileges => write!(
                f,
                "企业套餐权益不足：请确认 WPS 365 企业套餐权益包含协作消息能力"
            ),
            Self::NoValidReceiver => write!(
                f,
                "接收人不在应用可用范围内：请在开放平台把当前用户加入可用范围"
            ),
            Self::AccessDenied => write!(f, "用户已拒绝授权：请重新发起授权并在浏览器中确认"),
            Self::DeviceCodeExpired => write!(f, "设备码已过期或授权窗口已到：请重新发起授权"),
            Self::Transport(message) => write!(f, "网络请求失败：{message}"),
            Self::Http { status, detail } => {
                write!(f, "WPS 服务返回失败（HTTP {status}）：{detail}")
            }
            Self::Protocol(message) => write!(f, "WPS 服务响应无法解析：{message}"),
            Self::InvalidInput(message) => write!(f, "入参非法：{message}"),
        }
    }
}

impl std::error::Error for ChannelError {}

/// 设备码轮询单次结果：继续轮询（`authorization_pending` / `slow_down`）或拿到用户 token。
pub(crate) enum DevicePollOutcome {
    /// `authorization_pending`：继续按原间隔轮询。
    Pending,
    /// `slow_down`：继续轮询，间隔递增。
    SlowDown,
    /// 拿到用户 token（用完即弃，不落库）。
    Token(String),
}

/// 表单编码（`application/x-www-form-urlencoded`）：经 `serde_urlencoded`，不手拼
///（避免 base64 密钥里的 `&` `=` `%` `+` 等字符漏转义）。
pub(crate) fn encode_form(pairs: &[(&str, &str)]) -> Result<Vec<u8>, ChannelError> {
    serde_urlencoded::to_string(pairs)
        .map(String::into_bytes)
        .map_err(|error| ChannelError::Protocol(format!("表单编码失败：{error}")))
}

/// `messages/create` 的 JSON 请求体：`type: "text"` /
/// `receiver: { type, receiver_id }` / `content: { text: { type: "plain", content } }`
/// （以真机实测成功体为准：`receiver_id` 为服务端校验的 `min` 必填字段）。
pub(crate) fn messages_create_body(
    receiver_id: &str,
    content: &str,
) -> Result<Vec<u8>, ChannelError> {
    let payload = serde_json::json!({
        "type": "text",
        "receiver": { "type": RECEIVER_TYPE_USER, "receiver_id": receiver_id },
        "content": { "text": { "type": "plain", "content": content } },
    });
    serde_json::to_vec(&payload)
        .map_err(|error| ChannelError::Protocol(format!("请求体编码失败：{error}")))
}

/// 响应体解析为 JSON 对象：非 JSON 或非对象 ⇒ [`ChannelError::Protocol`]。
pub(crate) fn parse_json_object(body: &[u8]) -> Result<serde_json::Value, ChannelError> {
    let value: serde_json::Value = serde_json::from_slice(body)
        .map_err(|_| ChannelError::Protocol("响应体不是合法 JSON".to_owned()))?;
    if !value.is_object() {
        return Err(ChannelError::Protocol("响应体不是 JSON 对象".to_owned()));
    }
    Ok(value)
}

/// 取必需字符串字段（缺失 / 非字符串 / 空串 ⇒ [`ChannelError::Protocol`]）。
pub(crate) fn required_str(value: &serde_json::Value, field: &str) -> Result<String, ChannelError> {
    value
        .get(field)
        .and_then(|field| field.as_str())
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| ChannelError::Protocol(format!("响应缺少必需字段：{field}")))
}

/// 取可选字符串字段（缺失 / 非字符串 / 空串 ⇒ `None`）。
pub(crate) fn optional_str(value: &serde_json::Value, field: &str) -> Option<String> {
    value
        .get(field)
        .and_then(|field| field.as_str())
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// 取可缺省整数（缺失 / 非整数 ⇒ `fallback`）。
pub(crate) fn optional_i64(value: &serde_json::Value, field: &str, fallback: i64) -> i64 {
    value
        .get(field)
        .and_then(|field| field.as_i64())
        .unwrap_or(fallback)
}

/// 从响应 JSON 里抽错误信号文本（`error` / `code` / `message` / `msg` 拼接），
/// 供已知失败分类（数值型 `code` 亦参与）。
pub(crate) fn error_signals(value: &serde_json::Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    for key in ["error", "code", "message", "msg"] {
        match value.get(key) {
            Some(serde_json::Value::String(text)) => parts.push(text.clone()),
            Some(serde_json::Value::Number(number)) => parts.push(number.to_string()),
            _ => {}
        }
    }
    parts.join(" ")
}

/// 已知失败词表分类：命中即映射对应变体；未知返回 `None`。
pub(crate) fn classify_known_failure(signals: &str) -> Option<ChannelError> {
    if signals.contains("invalid_client") {
        return Some(ChannelError::InvalidClient);
    }
    if signals.contains("invalid_scope") || signals.contains("400000003") {
        return Some(ChannelError::InvalidScope);
    }
    if signals.contains("403000001") || signals.contains("ErrPrivileges") {
        return Some(ChannelError::Privileges);
    }
    if signals.contains("no valid receiver") {
        return Some(ChannelError::NoValidReceiver);
    }
    if signals.contains("access_denied") {
        return Some(ChannelError::AccessDenied);
    }
    if signals.contains("expired_token") {
        return Some(ChannelError::DeviceCodeExpired);
    }
    None
}

/// 响应体摘要（留痕 / `Http.detail` 用）：截断到 200 字符。
fn body_summary(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    let trimmed = text.trim();
    let mut summary: String = trimmed.chars().take(200).collect();
    if trimmed.chars().count() > 200 {
        summary.push('…');
    }
    summary
}

/// HTTP 非 2xx 失败分类：401 单列为 token 过期面（`Http { status: 401 }`，由 worker
/// 重取 token 重试一次）；其余先看已知失败词表，未命中归 `Http`（状态码 + 摘要）。
pub(crate) fn classify_http_failure(status: u16, body: &[u8]) -> ChannelError {
    if status == 401 {
        return ChannelError::Http {
            status,
            detail: body_summary(body),
        };
    }
    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) {
        if let Some(error) = classify_known_failure(&error_signals(&value)) {
            return error;
        }
    }
    ChannelError::Http {
        status,
        detail: body_summary(body),
    }
}

/// 是否瞬态失败（可重试）：网络层错误与 5xx；其余（4xx / 协议 / 已知业务失败）永久。
pub(crate) fn is_transient(error: &ChannelError) -> bool {
    match error {
        ChannelError::Transport(_) => true,
        ChannelError::Http { status, .. } => *status >= 500,
        _ => false,
    }
}

/// 应用 token 响应解析（`client_credentials`）：2xx 取 `access_token` / `expires_in`；
/// 非 2xx 走失败分类。
pub(crate) fn parse_app_token(
    status: u16,
    body: &[u8],
    default_expires_in: i64,
) -> Result<(String, i64), ChannelError> {
    if !(200..300).contains(&status) {
        return Err(classify_http_failure(status, body));
    }
    let value = parse_json_object(body)?;
    if let Some(token) = optional_str(&value, "access_token") {
        let expires_in = optional_i64(&value, "expires_in", default_expires_in);
        return Ok((token, expires_in));
    }
    if let Some(error) = classify_known_failure(&error_signals(&value)) {
        return Err(error);
    }
    Err(ChannelError::Protocol(
        "token 响应缺少 access_token".to_owned(),
    ))
}

/// 设备码轮询响应分类：`authorization_pending` 继续、`slow_down` 递增间隔、
/// `access_token` 即拿到用户 token；其余按失败分类。
pub(crate) fn classify_device_poll(
    status: u16,
    body: &[u8],
) -> Result<DevicePollOutcome, ChannelError> {
    let value = serde_json::from_slice::<serde_json::Value>(body).ok();
    if let Some(value) = value.as_ref() {
        match value.get("error").and_then(|error| error.as_str()) {
            Some("authorization_pending") => return Ok(DevicePollOutcome::Pending),
            Some("slow_down") => return Ok(DevicePollOutcome::SlowDown),
            _ => {}
        }
        if (200..300).contains(&status) {
            if let Some(token) = optional_str(value, "access_token") {
                return Ok(DevicePollOutcome::Token(token));
            }
        }
    }
    if !(200..300).contains(&status) {
        return Err(classify_http_failure(status, body));
    }
    let signals = value.as_ref().map(error_signals).unwrap_or_default();
    if let Some(error) = classify_known_failure(&signals) {
        return Err(error);
    }
    Err(ChannelError::Protocol(
        "token 响应缺少 access_token".to_owned(),
    ))
}

/// 发送消息响应分类：2xx 且业务码为 0（或无数值业务码）即成功；业务码非 0 或
/// 非 2xx 按失败分类。
pub(crate) fn classify_messages_response(status: u16, body: &[u8]) -> Result<(), ChannelError> {
    if !(200..300).contains(&status) {
        return Err(classify_http_failure(status, body));
    }
    let value = parse_json_object(body)?;
    if let Some(code) = value.get("code") {
        let ok = match code {
            serde_json::Value::Number(number) => number.as_i64() == Some(0),
            serde_json::Value::String(text) => text.trim().is_empty() || text.trim() == "0",
            _ => false,
        };
        if !ok {
            let signals = error_signals(&value);
            if let Some(error) = classify_known_failure(&signals) {
                return Err(error);
            }
            return Err(ChannelError::Http {
                status,
                detail: body_summary(body),
            });
        }
    }
    Ok(())
}

/// 消息文本合成：主文案 +（副文案非空时）换行 + 副文案，再按 1024 Unicode 字符截断。
pub(crate) fn compose_message_text(message: &str, body: Option<&str>) -> String {
    let combined = match body {
        Some(body) if !body.is_empty() => format!("{message}\n{body}"),
        _ => message.to_owned(),
    };
    truncate_message(&combined)
}

/// 按 Unicode 字符截断到 1024：超长取前 1023 字符再加省略号（不劈裂 UTF-8）。
pub(crate) fn truncate_message(text: &str) -> String {
    if text.chars().count() <= MAX_MESSAGE_CHARS {
        return text.to_owned();
    }
    let mut truncated: String = text.chars().take(MAX_MESSAGE_CHARS - 1).collect();
    truncated.push('…');
    truncated
}

/// 终态过滤判据：仅 `kind = Event` 且 level ∈ {Success, Error} 入队。
pub(crate) fn is_terminal_event(notification: &Notification) -> bool {
    notification.kind == NotificationKind::Event
        && matches!(
            notification.level,
            NotificationLevel::Success | NotificationLevel::Error
        )
}
