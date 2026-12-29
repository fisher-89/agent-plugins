//! 渠道 worker：单协程 FIFO 消费通知队列。
//!
//! 逐条读全局库渠道配置（不缓存配置，改配置即时生效）→ 未启用 / 接收人空白 /
//! 凭证未内置即静默丢弃 → 组消息（正文 ≤1024 字符）→ 应用 token（进程内缓存、
//! 不落库）→ `POST /v7/messages/create`。
//!
//! 失败分类：5xx 与网络层瞬态错误初次 + 3 次重试（1s / 2s / 4s 指数退避）；其余
//! 4xx 永久失败仅留痕；401 作废缓存重取 token 重试一次（再 401 即留痕丢弃）。
//! 日志与错误串不含 token / 密钥 / 请求体 / `Authorization` 头。退出随 `rx` 关闭
//!（不 flush 队列与在飞请求，不加关停握手）。

use std::sync::Arc;
use std::time::Duration;

use ::notification::Notification;
use store::Store;
use tokio::sync::mpsc::Receiver;
use tokio::time::Instant;

use crate::api::{
    client_credentials, messages_create, BACKOFF_BASE, MAX_TRANSIENT_RETRIES, TOKEN_EXPIRY_MARGIN,
};
use crate::credentials::Credentials;
use crate::protocol::{compose_message_text, is_transient, ChannelError};
use crate::transport::HttpTransport;

/// 应用 token 进程内缓存（不落库；过期余量提前 [`TOKEN_EXPIRY_MARGIN`]）。
struct TokenCache {
    token: Option<String>,
    expires_at: Option<Instant>,
}

impl TokenCache {
    fn new() -> TokenCache {
        TokenCache {
            token: None,
            expires_at: None,
        }
    }

    /// 有效期内返回缓存的 token（过期即 `None`）。
    fn cached(&self) -> Option<&str> {
        let token = self.token.as_deref()?;
        let expires_at = self.expires_at?;
        if Instant::now() < expires_at {
            Some(token)
        } else {
            None
        }
    }

    /// 写入 token 与过期时刻（`expires_in` 扣除余量；余量大于有效期即立即过期）。
    fn store(&mut self, token: String, expires_in: i64) {
        let lifetime = Duration::from_secs(expires_in.max(0) as u64);
        let ttl = lifetime.saturating_sub(TOKEN_EXPIRY_MARGIN);
        self.token = Some(token);
        self.expires_at = Some(Instant::now() + ttl);
    }

    fn invalidate(&mut self) {
        self.token = None;
        self.expires_at = None;
    }
}

/// 渠道 worker：单协程 FIFO 消费 `rx`；凭证未内置时排空队列静默丢弃（零请求、
/// 零日志）；`rx` 关闭即退出（不 flush 剩余队列）。
pub async fn run_worker<T: HttpTransport>(
    mut rx: Receiver<Notification>,
    store: Arc<Store>,
    transport: T,
    credentials: Option<Credentials>,
) {
    let Some(credentials) = credentials else {
        // 本地构建常态：未内置凭证 ⇒ 排空队列静默丢弃
        while rx.recv().await.is_some() {}
        return;
    };
    let mut cache = TokenCache::new();
    loop {
        if rx.is_closed() {
            break;
        }
        match rx.recv().await {
            Some(notification) => {
                deliver(&notification, &store, &transport, &credentials, &mut cache).await;
            }
            None => break,
        }
    }
}

/// 单条通知的投递：读配置 → 组消息 → 发送（失败只留痕，不外抛）。
async fn deliver<T: HttpTransport>(
    notification: &Notification,
    store: &Store,
    transport: &T,
    credentials: &Credentials,
    cache: &mut TokenCache,
) {
    let record = match store.get_notification_channel() {
        Ok(Some(record)) => record,
        Ok(None) => return,
        Err(error) => {
            eprintln!(
                "[notify-channel] 读取渠道配置失败（{}）：{error}",
                notification.id
            );
            return;
        }
    };
    if !record.enabled || record.receiver_id.trim().is_empty() {
        return;
    }
    let content = compose_message_text(&notification.message, notification.body.as_deref());
    if let Err(error) =
        send_with_retry(transport, credentials, cache, &record.receiver_id, &content).await
    {
        // 永久失败 / 重试耗尽：一行留痕即止（不重发通知、不外抛）
        eprintln!(
            "[notify-channel] 通知发送失败（{}）：{error}",
            notification.id
        );
    }
}

/// 应用 token 取用：命中缓存直接用，否则 `client_credentials` 取新并写入缓存。
async fn app_token<T: HttpTransport>(
    transport: &T,
    credentials: &Credentials,
    cache: &mut TokenCache,
) -> Result<String, ChannelError> {
    if let Some(token) = cache.cached() {
        return Ok(token.to_owned());
    }
    let (token, expires_in) = client_credentials(transport, credentials).await?;
    cache.store(token.clone(), expires_in);
    Ok(token)
}

/// 发送一次（带 5xx / 网络层瞬态重试与 401 重取 token 重试一次）。
async fn send_with_retry<T: HttpTransport>(
    transport: &T,
    credentials: &Credentials,
    cache: &mut TokenCache,
    receiver_id: &str,
    content: &str,
) -> Result<(), ChannelError> {
    let mut attempts: usize = 0;
    loop {
        let token = app_token(transport, credentials, cache).await?;
        match messages_create(transport, &token, receiver_id, content).await {
            Ok(()) => return Ok(()),
            Err(ChannelError::Http { status: 401, .. }) => {
                // token 过期：作废缓存 → 重取 token → 重试发送一次
                cache.invalidate();
                let token = app_token(transport, credentials, cache).await?;
                return messages_create(transport, &token, receiver_id, content).await;
            }
            Err(error) if is_transient(&error) && attempts < MAX_TRANSIENT_RETRIES => {
                let backoff = BACKOFF_BASE * 2u32.pow(attempts as u32);
                attempts += 1;
                tokio::time::sleep(backoff).await;
            }
            Err(error) => return Err(error),
        }
    }
}
