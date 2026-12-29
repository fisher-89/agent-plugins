//! 渠道 sink（`sink.rs`）：`channel_sink()` 容量 64 单点、`ChannelSink` 实现
//! `notification::Sink`、`deliver()` 终态过滤 / 满丢弃留痕 / 接收端关闭静默。
//!
//! 进程边界：`eprintln!` 不捕获（判据取「不 panic / 不阻塞 / 队列状态不变」）；
//! 队列经 `tokio::sync::mpsc` 真实有界通道观测（`try_recv` 逐条取）。

use std::sync::Arc;

use ::notification::{Hub, Notification, NotificationKind, NotificationLevel, Sink};

use crate::channel_sink;

/// 终态事件 fixture（`Event + Success`）。
fn terminal(id: &str) -> Notification {
    Notification {
        id: id.to_owned(),
        kind: NotificationKind::Event,
        level: NotificationLevel::Success,
        message: "变更「add-feature」已完成全部相位".to_owned(),
        body: Some("设计相位产出。".to_owned()),
        root: Some("/ws/alpha".to_owned()),
        source_ref: Some("add-feature".to_owned()),
        created_at: 1_727_000_000_000,
    }
}

/// 定向通知 fixture（kind / level 自由组合）。
fn notification(id: &str, kind: NotificationKind, level: NotificationLevel) -> Notification {
    Notification {
        id: id.to_owned(),
        kind,
        level,
        message: "文案".to_owned(),
        body: None,
        root: None,
        source_ref: None,
        created_at: 1_727_000_000_000,
    }
}

// ---------------------------------------------------------------------------
// channel_sink：容量 64 单点
// ---------------------------------------------------------------------------

/// 正向：连续投递 64 条终态 Event 全部入队且 FIFO；容量常量不导出（crate 内单点）。
#[test]
fn channel_sink_容量六十四单点() {
    let (sink, mut rx) = channel_sink();
    for index in 0..64 {
        sink.deliver(&terminal(&format!("n{index}")));
    }
    for index in 0..64 {
        let received = rx.try_recv().expect("64 条应全部入队");
        assert_eq!(received.id, format!("n{index}"), "FIFO 逐条可得");
    }
    assert!(rx.try_recv().is_err(), "64 条后队列已空（容量恰 64）");

    let source = include_str!("sink.rs");
    assert!(
        source.contains("const QUEUE_CAPACITY: usize = 64;"),
        "容量单点在 sink.rs"
    );
    assert!(
        !source.contains("pub const QUEUE_CAPACITY"),
        "容量常量不导出（crate 内单点）"
    );
    assert!(
        source.contains("pub fn channel_sink()"),
        "sink 经 channel_sink() 构造"
    );
}

/// 边界：队列投递 0 条 / 1 条 / 64 条 / 65 条四态。
#[test]
fn channel_sink_容量边界四态() {
    // 0 条：空队列
    let (sink, mut rx) = channel_sink();
    assert!(rx.try_recv().is_err(), "0 条空队列");
    drop(sink);

    // 1 条：单条可得
    let (sink, mut rx) = channel_sink();
    sink.deliver(&terminal("only"));
    assert_eq!(rx.try_recv().expect("单条应入队").id, "only");
    assert!(rx.try_recv().is_err(), "取走后队列空");
    drop(sink);

    // 64 条：满（不再有容量）；第 65 条被丢弃且不阻塞
    let (sink, mut rx) = channel_sink();
    for index in 0..64 {
        sink.deliver(&terminal(&format!("n{index}")));
    }
    sink.deliver(&terminal("n64"));
    for index in 0..64 {
        let received = rx.try_recv().expect("前 64 条 FIFO 保留");
        assert_eq!(received.id, format!("n{index}"), "第 65 条被丢弃");
    }
    assert!(rx.try_recv().is_err(), "队列仍 64 条（不扩容）");
}

// ---------------------------------------------------------------------------
// ChannelSink 实现 notification::Sink
// ---------------------------------------------------------------------------

/// 正向：`ChannelSink` 作为 `Arc<dyn Sink + Send + Sync>` 装配进 `Hub`，`publish`
/// 恰投递一次、失败不外抛；`ChannelSink` 无独立公共构造入口。
#[test]
fn ChannelSink实现Sink并装配进Hub恰投递一次() {
    let (sink, mut rx) = channel_sink();
    let sink: Arc<dyn Sink + Send + Sync> = Arc::new(sink);
    let hub = Hub::new(vec![sink]);

    hub.publish(&terminal("hub-1"));
    let received = rx.try_recv().expect("Hub::publish 恰投递一次");
    assert_eq!(received.id, "hub-1");
    assert!(rx.try_recv().is_err(), "恰投递一次（不重投）");

    hub.publish(&terminal("hub-2"));
    assert_eq!(rx.try_recv().expect("再次 publish 再投一次").id, "hub-2");

    let source = include_str!("sink.rs");
    assert!(
        !source.contains("impl ChannelSink"),
        "ChannelSink 经 channel_sink() 构造（无独立公共构造入口）"
    );
}

// ---------------------------------------------------------------------------
// deliver：终态过滤 / 满丢弃 / 关闭静默
// ---------------------------------------------------------------------------

/// 正向 / 边界：八种 kind × level 组合中仅 `Event` 且 level ∈ {Success, Error} 入队
/// （其余 6 条零入队，队列 len 恰 2）。
#[test]
fn deliver_终态过滤仅event的成功与错误入队() {
    let (sink, mut rx) = channel_sink();
    let cases = [
        (
            "e-success",
            NotificationKind::Event,
            NotificationLevel::Success,
        ),
        ("e-error", NotificationKind::Event, NotificationLevel::Error),
        (
            "e-warning",
            NotificationKind::Event,
            NotificationLevel::Warning,
        ),
        ("e-info", NotificationKind::Event, NotificationLevel::Info),
        (
            "f-success",
            NotificationKind::Feedback,
            NotificationLevel::Success,
        ),
        (
            "f-error",
            NotificationKind::Feedback,
            NotificationLevel::Error,
        ),
        (
            "f-warning",
            NotificationKind::Feedback,
            NotificationLevel::Warning,
        ),
        (
            "f-info",
            NotificationKind::Feedback,
            NotificationLevel::Info,
        ),
    ];
    for (id, kind, level) in cases {
        sink.deliver(&notification(id, kind, level));
    }

    let mut enqueued: Vec<String> = Vec::new();
    while let Ok(received) = rx.try_recv() {
        enqueued.push(received.id);
    }
    assert_eq!(
        enqueued,
        vec!["e-success".to_owned(), "e-error".to_owned()],
        "仅 Event + Success/Error 两条入队（其余六条零入队）"
    );
}

/// 边界 / 异常：队列已满 64 后再投递第 65 条终态通知——同步返回、不阻塞、不 panic、
/// 不重试；队列仍 64 条（前 64 条 FIFO 保留）。
#[test]
fn deliver_队列满丢弃留痕且前六十四条保留() {
    let (sink, mut rx) = channel_sink();
    for index in 0..64 {
        sink.deliver(&terminal(&format!("n{index}")));
    }

    // 第 65 条：满丢弃（内部一行 eprintln!，不捕获；判据取不 panic + 队列不变）
    sink.deliver(&terminal("overflow"));

    let mut drained: Vec<String> = Vec::new();
    while let Ok(received) = rx.try_recv() {
        drained.push(received.id);
    }
    assert_eq!(drained.len(), 64, "队列仍 64 条");
    assert_eq!(drained[0], "n0", "前 64 条 FIFO 保留");
    assert_eq!(drained[63], "n63");
    assert!(
        !drained.iter().any(|id| id == "overflow"),
        "第 65 条被丢弃（不入队、不重试）"
    );
}

/// 异常：drop receiver 后投递终态通知——静默（不 panic、零错误外抛）。
#[test]
fn deliver_接收端关闭后静默() {
    let (sink, rx) = channel_sink();
    drop(rx);

    sink.deliver(&terminal("closed-1"));
    sink.deliver(&notification(
        "closed-2",
        NotificationKind::Feedback,
        NotificationLevel::Info,
    ));
}
