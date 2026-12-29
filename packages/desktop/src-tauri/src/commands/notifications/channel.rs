//! 通知渠道命令面（WPS 协作外部 IM 渠道）：读 / 保存 / 测试发送 / 设备码授权
//! 四命令 + 出线 DTO（desktop-notification-hub「通知渠道配置与命令面」）。
//!
//! 薄包装三件事：参数转换 → 调用 → 错误映射（`StoreError` / `ChannelError` 以
//! `.to_string()` 转 `Err(String)`，本类型不进命令签名）。渠道配置是 user 维度
//! 全局库记录，命令面恒经 `WorkspaceStores::global()` 路由、不携带 workspace root。
//!
//! 两条网络 IO 命令（[`notification_channel_test`] / [`notification_channel_authorize`]）
//! 为 `pub async fn`（留 tokio 运行时、不落阻塞池）；均无凭证入参（取构建期内置
//! 常量，未内置显式 `Err`）。授权命令本身不写库——落库仍走 [`notification_channel_save`]。

use notify_channel::{
    builtin_credentials, poll_device_authorization, request_device_code, send_test_message,
    ChannelError, Credentials, HttpTransport, ReqwestTransport,
};
use store::{NotificationChannelRecord, Store, WorkspaceStores};
use tauri::ipc::Channel;
use tauri::State;

/// 渠道接收人回填（设备码授权成功产物）：`receiverId` 为当前授权用户 open_id、
/// `receiverName` 为姓名回显（可空）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ChannelReceiver {
    /// 接收人 open_id。
    pub receiver_id: String,
    /// 接收人姓名（可空）。
    pub receiver_name: Option<String>,
}

/// 设备码授权事件（`onEvent` 通道载荷）：发起授权成功后先下发一次。
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DeviceAuthEvent {
    /// 完整验证链接（页面展示并经系统浏览器打开）。
    pub verification_uri_complete: String,
    /// 用户码（形如 `XXXX-XXXX`）。
    pub user_code: String,
    /// 授权窗口时长（秒）。
    pub expires_in: i64,
}

/// 通知渠道配置读面视图：渠道配置记录 + 内置凭证状态（不含凭证值）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NotificationChannelView {
    /// 渠道配置记录（未配置时是 `default_wps()`）。
    pub channel: NotificationChannelRecord,
    /// 构建是否内置 WPS 应用凭证（已内置 / 未内置）。
    pub credentials_builtin: bool,
}

/// 通知渠道配置读面（user 维度全局库，不携带 workspace root）：未配置返回默认
///（`enabled = false`、接收人空白）；凭证状态行数据源 = `builtin_credentials().is_some()`。
#[tauri::command]
#[specta::specta]
pub fn notification_channel_get(
    stores: State<'_, WorkspaceStores>,
) -> Result<NotificationChannelView, String> {
    notification_channel_get_with(stores.global())
}

/// [`notification_channel_get`] 的测试缝（接全局库实例）。
pub(crate) fn notification_channel_get_with(
    store: &Store,
) -> Result<NotificationChannelView, String> {
    let channel = store
        .get_notification_channel()
        .map_err(|error| error.to_string())?
        .unwrap_or_else(NotificationChannelRecord::default_wps);
    Ok(NotificationChannelView {
        channel,
        credentials_builtin: builtin_credentials().is_some(),
    })
}

/// 通知渠道配置保存（upsert 单行，无凭证入参）：trim 后启用须有接收人（否则显式
/// `Err`）；`receiver_name` trim 后空归一为 `None`；`updated_at` 由服务端补。
#[tauri::command]
#[specta::specta]
pub fn notification_channel_save(
    stores: State<'_, WorkspaceStores>,
    enabled: bool,
    receiver_id: &str,
    receiver_name: Option<&str>,
) -> Result<NotificationChannelRecord, String> {
    notification_channel_save_with(stores.global(), enabled, receiver_id, receiver_name)
}

/// [`notification_channel_save`] 的测试缝（接全局库实例）：业务校验只在本层
///（store 只做主键 upsert）。
pub(crate) fn notification_channel_save_with(
    store: &Store,
    enabled: bool,
    receiver_id: &str,
    receiver_name: Option<&str>,
) -> Result<NotificationChannelRecord, String> {
    let receiver_id = receiver_id.trim();
    if enabled && receiver_id.is_empty() {
        return Err("启用渠道前请先授权获取接收人".to_owned());
    }
    let receiver_name = receiver_name
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned);
    let record = NotificationChannelRecord {
        enabled,
        receiver_id: receiver_id.to_owned(),
        receiver_name,
        updated_at: super::now_millis(),
        ..NotificationChannelRecord::default_wps()
    };
    store
        .save_notification_channel(record)
        .map_err(|error| error.to_string())
}

/// 渠道测试发送（async 网络 IO，留 tokio 运行时、不落阻塞池）：以应用身份向已
/// 配置接收人发一条测试文本消息；未配置接收人 / 未内置凭证显式 `Err`；失败 `Err`
/// 为后端映射的指引串（不含凭证）。不要求 `enabled = true`（先测后开是自然顺序）。
#[tauri::command]
#[specta::specta]
pub async fn notification_channel_test(stores: State<'_, WorkspaceStores>) -> Result<(), String> {
    let store = stores.global_shared();
    notification_channel_test_with(
        store.as_ref(),
        ReqwestTransport::new(),
        builtin_credentials(),
    )
    .await
}

/// [`notification_channel_test`] 的测试缝（注入假传输与假凭证，不构造
/// [`ReqwestTransport`]）：接收人空白 / 凭证未内置先显式 `Err`，零请求。
pub(crate) async fn notification_channel_test_with<T: HttpTransport>(
    store: &Store,
    transport: T,
    credentials: Option<Credentials>,
) -> Result<(), String> {
    let record = store
        .get_notification_channel()
        .map_err(|error| error.to_string())?
        .unwrap_or_else(NotificationChannelRecord::default_wps);
    if record.receiver_id.trim().is_empty() {
        return Err("尚未配置接收人：请先点击「授权获取」".to_owned());
    }
    let credentials = credentials.ok_or_else(|| ChannelError::CredentialsAbsent.to_string())?;
    send_test_message(&transport, &credentials, &record.receiver_id)
        .await
        .map_err(|error| error.to_string())
}

/// 设备码授权（async 网络 IO，留 tokio 运行时、不落阻塞池）：发起授权 → 经
/// `onEvent` 下发验证链接 / 用户码 / 有效期 → 轮询 token → 取当前用户 open_id 与
/// 姓名返回；用户 token 用完即弃、不落库；未内置凭证显式 `Err`。
#[tauri::command]
#[specta::specta]
pub async fn notification_channel_authorize(
    on_event: Channel<DeviceAuthEvent>,
) -> Result<ChannelReceiver, String> {
    notification_channel_authorize_with(on_event, ReqwestTransport::new(), builtin_credentials())
        .await
}

/// [`notification_channel_authorize`] 的测试缝（注入假传输与假凭证）：授权事件
/// 下发失败（前端通道已关）即中止、不进入轮询。
pub(crate) async fn notification_channel_authorize_with<T: HttpTransport>(
    on_event: Channel<DeviceAuthEvent>,
    transport: T,
    credentials: Option<Credentials>,
) -> Result<ChannelReceiver, String> {
    let credentials = credentials.ok_or_else(|| ChannelError::CredentialsAbsent.to_string())?;
    let code = request_device_code(&transport, &credentials)
        .await
        .map_err(|error| error.to_string())?;
    on_event
        .send(DeviceAuthEvent {
            verification_uri_complete: code.verification_uri_complete.clone(),
            user_code: code.user_code.clone(),
            expires_in: code.expires_in,
        })
        .map_err(|_| "授权已取消：前端通道已关闭".to_owned())?;
    let info = poll_device_authorization(&transport, &credentials, &code)
        .await
        .map_err(|error| error.to_string())?;
    Ok(ChannelReceiver {
        receiver_id: info.receiver_id,
        receiver_name: info.receiver_name,
    })
}
