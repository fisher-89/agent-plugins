//! 渠道 sink：通知投递缝（`notification::Sink`）的外部 IM 渠道实现。
//!
//! 旁路不变量：`deliver` 同步、非阻塞、无返回值；队列满即丢弃并留一行痕（含
//! 通知 id、不含正文）；接收端关闭静默；不上抛、不重试、不为自身失败再发通知。

use ::notification::{Notification, Sink};
use tokio::sync::mpsc::{self, error::TrySendError, Receiver};

use crate::protocol::is_terminal_event;

/// 有界队列容量（容量单点：只在本文件的 [`channel_sink`] 使用，不导出常量）。
const QUEUE_CAPACITY: usize = 64;

/// 外部 IM 渠道 sink：仅 `kind = Event` 且 `level ∈ {Success, Error}` 入队。
pub struct ChannelSink {
    sender: mpsc::Sender<Notification>,
}

impl Sink for ChannelSink {
    fn deliver(&self, notification: &Notification) {
        if !is_terminal_event(notification) {
            return;
        }
        match self.sender.try_send(notification.clone()) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                // 旁路降级：队列满即丢弃，留一行痕（只带通知 id，不打印正文）
                eprintln!(
                    "[notify-channel] 渠道队列已满，丢弃通知（{}）",
                    notification.id
                );
            }
            Err(TrySendError::Closed(_)) => {
                // 接收端已关闭（worker 未起 / 已退出）：静默
            }
        }
    }
}

/// 建容量 64 的有界通道 + 渠道 sink（容量单点在本 crate）：返回 `(sink, rx)`，
/// `rx` 交 [`crate::run_worker`]，由壳侧异步运行时 spawn 启动（crate 本体零 Tauri）。
pub fn channel_sink() -> (ChannelSink, Receiver<Notification>) {
    let (sender, receiver) = mpsc::channel(QUEUE_CAPACITY);
    (ChannelSink { sender }, receiver)
}
