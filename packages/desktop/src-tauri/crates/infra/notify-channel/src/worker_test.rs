//! 渠道 worker（`worker.rs`）：`run_worker()` 的未就绪静默 / FIFO 发送 / 文本截断 /
//! 配置逐条读 / 5xx 与网络层退避重试 / 4xx 永久失败 / 401 重取 token 重试一次 /
//! token 缓存与过期余量 / 退出随 `rx` 关闭不 flush / 日志无凭证。
//!
//! 进程边界：HTTP 传输用脚本化 fake（FIFO 应答 + 请求记录，可造网络层错误）；本地库
//! 用真实 `tempfile::TempDir` + `Store::open_global`（不替身 `Store`）；时钟用 tokio
//! 虚拟时间（`start_paused = true`），不真实 sleep。

use std::collections::VecDeque;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ::notification::{Notification, NotificationKind, NotificationLevel, Sink};
use store::{NotificationChannelRecord, Store};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::protocol::{MESSAGES_CREATE_URL, TOKEN_URL};
use crate::{
    channel_sink, run_worker, ChannelSink, Credentials, HttpRequest, HttpResponse, HttpTransport,
    TransportError,
};

// ---------------------------------------------------------------------------
// 装置：脚本化假传输（可追加应答，记录请求与虚拟时刻）
// ---------------------------------------------------------------------------

enum Reply {
    Response { status: u16, body: String },
    Network { message: String },
}

fn ok(body: &str) -> Reply {
    Reply::Response {
        status: 200,
        body: body.to_owned(),
    }
}

fn status(status: u16, body: &str) -> Reply {
    Reply::Response {
        status,
        body: body.to_owned(),
    }
}

fn network(message: &str) -> Reply {
    Reply::Network {
        message: message.to_owned(),
    }
}

#[derive(Clone)]
struct FakeTransport {
    replies: Arc<Mutex<VecDeque<Reply>>>,
    records: Arc<Mutex<Vec<(Instant, HttpRequest)>>>,
}

impl FakeTransport {
    fn new() -> FakeTransport {
        FakeTransport {
            replies: Arc::new(Mutex::new(VecDeque::new())),
            records: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn push(&self, reply: Reply) {
        self.replies
            .lock()
            .expect("应答队列锁不可中毒")
            .push_back(reply);
    }

    fn records(&self) -> Vec<(Instant, HttpRequest)> {
        self.records.lock().expect("请求记录锁不可中毒").clone()
    }

    fn requests(&self) -> Vec<HttpRequest> {
        self.records()
            .into_iter()
            .map(|(_, request)| request)
            .collect()
    }

    fn request_count(&self) -> usize {
        self.records.lock().expect("请求记录锁不可中毒").len()
    }

    fn count_url(&self, url: &str) -> usize {
        self.requests()
            .iter()
            .filter(|request| request.url == url)
            .count()
    }
}

impl HttpTransport for FakeTransport {
    fn send(
        &self,
        request: HttpRequest,
    ) -> impl Future<Output = Result<HttpResponse, TransportError>> + Send {
        self.records
            .lock()
            .expect("请求记录锁不可中毒")
            .push((Instant::now(), request));
        let reply = self
            .replies
            .lock()
            .expect("应答队列锁不可中毒")
            .pop_front()
            .unwrap_or(Reply::Network {
                message: "fake 传输应答已耗尽".to_owned(),
            });
        async move {
            match reply {
                Reply::Response { status, body } => Ok(HttpResponse {
                    status,
                    body: body.into_bytes(),
                }),
                Reply::Network { message } => Err(TransportError { message }),
            }
        }
    }
}

fn app_token_body() -> &'static str {
    r#"{"access_token":"app-token","expires_in":7200}"#
}

fn credentials() -> Credentials {
    Credentials::new("fake-id", "fake-secret")
}

fn body_text(request: &HttpRequest) -> String {
    String::from_utf8(request.body.clone()).expect("请求体应为 UTF-8")
}

fn message_content(request: &HttpRequest) -> String {
    let payload: serde_json::Value =
        serde_json::from_slice(&request.body).expect("消息请求体应为 JSON");
    payload["content"]["text"]["content"]
        .as_str()
        .expect("content.text.content 应为字符串")
        .to_owned()
}

// ---------------------------------------------------------------------------
// 装置：真实全局库 + 渠道队列 + 已启动的 worker
// ---------------------------------------------------------------------------

struct Channel {
    store: Arc<Store>,
    sink: Option<ChannelSink>,
    fake: FakeTransport,
    handle: Option<JoinHandle<()>>,
    _dir: tempfile::TempDir,
}

impl Channel {
    fn new(tag: &str, credentials: Option<Credentials>) -> Channel {
        let dir = tempfile::Builder::new()
            .prefix(&format!("notify-channel-worker-{tag}-"))
            .tempdir()
            .expect("创建临时数据根失败");
        let store = Arc::new(
            Store::open_global(&dir.path().join("desktop-global.redb"))
                .expect("open_global 应成功"),
        );
        let (sink, rx) = channel_sink();
        let fake = FakeTransport::new();
        let handle = tokio::spawn(run_worker(
            rx,
            Arc::clone(&store),
            fake.clone(),
            credentials,
        ));
        Channel {
            store,
            sink: Some(sink),
            fake,
            handle: Some(handle),
            _dir: dir,
        }
    }

    fn deliver(&self, notification: &Notification) {
        self.sink
            .as_ref()
            .expect("sink 应在场")
            .deliver(notification);
    }

    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    async fn join(mut self) {
        drop(self.sink.take());
        let handle = self.handle.take().expect("worker 句柄应在场");
        tokio::time::timeout(Duration::from_secs(5), handle)
            .await
            .expect("worker 应随 rx 关闭退出")
            .expect("worker 任务不应 panic");
    }
}

/// 轮询至谓词成立（虚拟时间下每轮 1ms，上限 100s 虚拟时间）。
async fn wait_until(what: &str, mut probe: impl FnMut() -> bool) {
    for _ in 0..100_000 {
        if probe() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    panic!("等待{what}超时");
}

fn seed_config(store: &Store, enabled: bool, receiver_id: &str) {
    let record = NotificationChannelRecord {
        enabled,
        receiver_id: receiver_id.to_owned(),
        updated_at: 1_727_000_000_000,
        ..NotificationChannelRecord::default_wps()
    };
    store
        .save_notification_channel(record)
        .expect("保存渠道配置应成功");
}

fn terminal_event(id: &str, message: &str) -> Notification {
    Notification {
        id: id.to_owned(),
        kind: NotificationKind::Event,
        level: NotificationLevel::Success,
        message: message.to_owned(),
        body: None,
        root: Some("/ws/alpha".to_owned()),
        source_ref: Some("add-feature".to_owned()),
        created_at: 1_727_000_000_000,
    }
}

fn terminal_event_with_body(id: &str, message: &str, body: Option<&str>) -> Notification {
    let mut notification = terminal_event(id, message);
    notification.body = body.map(str::to_owned);
    notification
}

// ---------------------------------------------------------------------------
// 未就绪静默：凭证缺失 / 未启用 / 接收人缺失
// ---------------------------------------------------------------------------

/// 异常：凭证缺失（`None`）——worker 排空 `rx` 并静默丢弃，fake 零请求、零报错、零落库。
#[tokio::test(start_paused = true)]
async fn run_worker_凭证缺失排空静默() {
    let channel = Channel::new("no-credentials", None);
    seed_config(&channel.store, true, "open-1");
    for index in 0..3 {
        channel.deliver(&terminal_event(
            &format!("run:r{index}:finished"),
            "变更「add-feature」已完成全部相位",
        ));
    }

    channel.settle().await;

    assert_eq!(channel.fake.request_count(), 0, "凭证缺失 ⇒ fake 零请求");
    assert_eq!(
        channel
            .store
            .scan("notification_channel", 0, 10)
            .expect("scan 应成功")
            .total,
        1,
        "零落库（库中只有预置配置行）"
    );
    channel.join().await;
}

/// 边界：`enabled = false`（接收人有值）——静默丢弃，fake 零请求。
#[tokio::test(start_paused = true)]
async fn run_worker_未启用静默() {
    let channel = Channel::new("disabled", Some(credentials()));
    seed_config(&channel.store, false, "open-1");
    channel.deliver(&terminal_event("run:r1:finished", "终态事件"));

    channel.settle().await;

    assert_eq!(channel.fake.request_count(), 0, "未启用 ⇒ 零请求");
    channel.join().await;
}

/// 边界：`enabled = true` 且 `receiver_id = ""` ——静默丢弃，fake 零请求。
#[tokio::test(start_paused = true)]
async fn run_worker_接收人缺失空串静默() {
    let channel = Channel::new("receiver-empty", Some(credentials()));
    seed_config(&channel.store, true, "");
    channel.deliver(&terminal_event("run:r1:finished", "终态事件"));

    channel.settle().await;

    assert_eq!(channel.fake.request_count(), 0, "接收人空串 ⇒ 零请求");
    channel.join().await;
}

/// 边界：`enabled = true` 且 `receiver_id = "   "`（空白串）——静默丢弃，fake 零请求。
#[tokio::test(start_paused = true)]
async fn run_worker_接收人缺失空白串静默() {
    let channel = Channel::new("receiver-blank", Some(credentials()));
    seed_config(&channel.store, true, "   ");
    channel.deliver(&terminal_event("run:r1:finished", "终态事件"));

    channel.settle().await;

    assert_eq!(channel.fake.request_count(), 0, "接收人空白串 ⇒ 零请求");
    channel.join().await;
}

// ---------------------------------------------------------------------------
// 正常链路 / 截断 / 配置逐条读
// ---------------------------------------------------------------------------

/// 正向：FIFO 发送两条（一条 body 非空 / 一条 body None）+ 请求形状（token 表单 /
/// JSON 三键面 / `message + "\n" + body` 合成 / token 只取一次）。
#[tokio::test(start_paused = true)]
async fn run_worker_正常发送链路FIFO与请求形状() {
    let channel = Channel::new("happy", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel.fake.push(ok(app_token_body()));
    channel.fake.push(ok(r#"{"code":0}"#));
    channel.fake.push(ok(r#"{"code":0}"#));

    channel.deliver(&terminal_event_with_body(
        "run:r1:finished",
        "主文案一",
        Some("副文案一"),
    ));
    channel.deliver(&terminal_event_with_body(
        "run:r2:finished",
        "主文案二",
        None,
    ));

    wait_until("两条消息发出", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 2
    })
    .await;

    let requests = channel.fake.requests();
    assert_eq!(requests.len(), 3, "token 1 + messages 2");

    let token = &requests[0];
    assert_eq!(token.method, "POST");
    assert_eq!(token.url, TOKEN_URL);
    let token_body = body_text(token);
    assert!(
        token_body.contains("grant_type=client_credentials")
            && token_body.contains("client_id=fake-id")
            && token_body.contains("client_secret=fake-secret"),
        "应用身份 token 表单: {token_body}"
    );

    let first = &requests[1];
    assert_eq!(first.method, "POST");
    assert_eq!(first.url, MESSAGES_CREATE_URL);
    assert_eq!(
        first.headers,
        vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Authorization".to_owned(), "Bearer app-token".to_owned()),
        ],
        "Bearer 应用 token + JSON 头"
    );
    let payload: serde_json::Value = serde_json::from_slice(&first.body).expect("请求体应为 JSON");
    assert_eq!(payload["type"], serde_json::json!("text"));
    assert_eq!(payload["receiver"]["type"], serde_json::json!("user"));
    assert_eq!(
        payload["receiver"]["receiver_id"],
        serde_json::json!("open-1")
    );
    assert_eq!(
        payload["content"]["text"]["type"],
        serde_json::json!("plain")
    );
    assert_eq!(
        payload["content"]["text"]["content"],
        serde_json::json!("主文案一\n副文案一"),
        "有 body 时 `message + \\n + body`"
    );

    let second = &requests[2];
    let payload: serde_json::Value = serde_json::from_slice(&second.body).expect("请求体应为 JSON");
    assert_eq!(
        payload["content"]["text"]["content"],
        serde_json::json!("主文案二"),
        "无 body 时不拼换行（FIFO 顺序保持）"
    );

    assert_eq!(
        channel.fake.count_url(TOKEN_URL),
        1,
        "token 只取一次（进程内缓存）"
    );
    channel.join().await;
}

/// 边界：正文 ≤1024 Unicode 字符——1024 不截断、1025 取前 1023 + `…`、1023 + emoji
/// 拼 body 后按字符截断（不劈裂 UTF-8）。
#[tokio::test(start_paused = true)]
async fn run_worker_消息文本1024字符截断() {
    let channel = Channel::new("truncate", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel.fake.push(ok(app_token_body()));
    for _ in 0..3 {
        channel.fake.push(ok(r#"{"code":0}"#));
    }

    let exact = "字".repeat(1024);
    let over = "字".repeat(1025);
    let emoji = format!("{}😀", "a".repeat(1023));

    channel.deliver(&terminal_event("run:r1:finished", &exact));
    channel.deliver(&terminal_event("run:r2:finished", &over));
    channel.deliver(&terminal_event_with_body(
        "run:r3:finished",
        &emoji,
        Some("x"),
    ));

    wait_until("三条消息发出", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 3
    })
    .await;

    let messages: Vec<HttpRequest> = channel
        .fake
        .requests()
        .into_iter()
        .filter(|request| request.url == MESSAGES_CREATE_URL)
        .collect();
    assert_eq!(messages.len(), 3);

    let first = message_content(&messages[0]);
    assert_eq!(first.chars().count(), 1024, "1024 字符不截断");
    assert_eq!(first, exact);

    let second = message_content(&messages[1]);
    assert_eq!(second.chars().count(), 1024, "超长截断到 1024 字符");
    assert!(second.ends_with('…'), "超长以省略号收尾");
    assert_eq!(
        second.chars().take(1023).collect::<String>(),
        "字".repeat(1023),
        "取前 1023 字符 + `…`"
    );

    let third = message_content(&messages[2]);
    assert_eq!(third.chars().count(), 1024, "合计 1026 字符截断到 1024");
    assert!(third.ends_with('…'));
    assert_eq!(
        third.chars().take(1023).collect::<String>(),
        "a".repeat(1023),
        "按 Unicode 字符截断（不劈裂 emoji）"
    );
    assert!(std::str::from_utf8(third.as_bytes()).is_ok());
    channel.join().await;
}

/// 边界：配置逐条读取（不缓存）——第 1 条发出后改 `enabled = false`，第 2 条按最新
/// 配置判定（零请求）。
#[tokio::test(start_paused = true)]
async fn run_worker_配置逐条读取改enabled后立即生效() {
    let channel = Channel::new("config-enabled", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel.fake.push(ok(app_token_body()));
    channel.fake.push(ok(r#"{"code":0}"#));

    channel.deliver(&terminal_event("run:r1:finished", "第一条"));
    wait_until("第一条发出", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 1
    })
    .await;

    seed_config(&channel.store, false, "open-1");
    channel.deliver(&terminal_event("run:r2:finished", "第二条"));
    channel.settle().await;

    assert_eq!(
        channel.fake.count_url(MESSAGES_CREATE_URL),
        1,
        "第 2 条按最新配置（未启用）判定 ⇒ 零请求"
    );
    channel.join().await;
}

/// 边界：配置逐条读取（不缓存）——第 1 条发出后更换 `receiver_id`，第 2 条请求
/// `receiver.id` 为新值。
#[tokio::test(start_paused = true)]
async fn run_worker_配置逐条读取更换接收人后立即生效() {
    let channel = Channel::new("config-receiver", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel.fake.push(ok(app_token_body()));
    channel.fake.push(ok(r#"{"code":0}"#));

    channel.deliver(&terminal_event("run:r1:finished", "第一条"));
    wait_until("第一条发出", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 1
    })
    .await;

    seed_config(&channel.store, true, "open-2");
    channel.fake.push(ok(r#"{"code":0}"#));
    channel.deliver(&terminal_event("run:r2:finished", "第二条"));
    wait_until("第二条发出", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 2
    })
    .await;

    let messages: Vec<HttpRequest> = channel
        .fake
        .requests()
        .into_iter()
        .filter(|request| request.url == MESSAGES_CREATE_URL)
        .collect();
    let second: serde_json::Value =
        serde_json::from_slice(&messages[1].body).expect("请求体应为 JSON");
    assert_eq!(
        second["receiver"]["receiver_id"],
        serde_json::json!("open-2"),
        "第 2 条按最新 receiver_id 发送"
    );
    channel.join().await;
}

// ---------------------------------------------------------------------------
// 5xx / 网络层瞬态重试（虚拟时间退避 1s → 2s → 4s）
// ---------------------------------------------------------------------------

/// 异常：`messages/create` 连续 4 次 500——共 4 次尝试（初次 + 3 次重试），退避
/// 1s → 2s → 4s（虚拟时间），4 次后放弃、留痕一行、不外抛、不重发通知。
#[tokio::test(start_paused = true)]
async fn run_worker_5xx指数退避重试三次后放弃() {
    let channel = Channel::new("retry-5xx", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel.fake.push(ok(app_token_body()));
    for _ in 0..4 {
        channel.fake.push(status(500, "服务不可用"));
    }

    channel.deliver(&terminal_event("run:r1:finished", "终态事件"));
    wait_until("四次尝试", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 4
    })
    .await;
    channel.settle().await;

    let attempts: Vec<(Instant, HttpRequest)> = channel
        .fake
        .records()
        .into_iter()
        .filter(|(_, request)| request.url == MESSAGES_CREATE_URL)
        .collect();
    assert_eq!(attempts.len(), 4, "初次 + 3 次重试 = 共 4 次尝试");
    assert_eq!(
        attempts[1].0 - attempts[0].0,
        Duration::from_secs(1),
        "首次退避 1s（虚拟时间）"
    );
    assert_eq!(
        attempts[2].0 - attempts[1].0,
        Duration::from_secs(2),
        "第二次退避 2s（虚拟时间）"
    );
    assert_eq!(
        attempts[3].0 - attempts[2].0,
        Duration::from_secs(4),
        "第三次退避 4s（虚拟时间）"
    );
    assert_eq!(channel.fake.count_url(TOKEN_URL), 1, "token 不重取");
    assert_eq!(
        channel.fake.request_count(),
        5,
        "4 次后放弃（不重发通知、不外抛）"
    );
    channel.join().await;
}

/// 异常：网络层 `TransportError` 连续 4 次同退避口径（1s / 2s / 4s），4 次后放弃留痕。
#[tokio::test(start_paused = true)]
async fn run_worker_网络层瞬态错误连续四次同退避() {
    let channel = Channel::new("retry-network", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel.fake.push(ok(app_token_body()));
    for _ in 0..4 {
        channel.fake.push(network("连接超时"));
    }

    channel.deliver(&terminal_event("run:r1:finished", "终态事件"));
    wait_until("四次尝试", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 4
    })
    .await;
    channel.settle().await;

    let attempts: Vec<(Instant, HttpRequest)> = channel
        .fake
        .records()
        .into_iter()
        .filter(|(_, request)| request.url == MESSAGES_CREATE_URL)
        .collect();
    assert_eq!(attempts.len(), 4, "初次 + 3 次重试");
    assert_eq!(attempts[1].0 - attempts[0].0, Duration::from_secs(1));
    assert_eq!(attempts[2].0 - attempts[1].0, Duration::from_secs(2));
    assert_eq!(attempts[3].0 - attempts[2].0, Duration::from_secs(4));
    assert_eq!(channel.fake.request_count(), 5, "4 次后放弃");
    channel.join().await;
}

/// 异常：网络层瞬态错误第 2 次成功——成功即停止重试并继续消费下一条。
#[tokio::test(start_paused = true)]
async fn run_worker_网络层瞬态错误第二次成功后继续消费() {
    let channel = Channel::new("retry-network-recover", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel.fake.push(ok(app_token_body()));
    channel.fake.push(network("连接重置"));
    channel.fake.push(ok(r#"{"code":0}"#));

    channel.deliver(&terminal_event("run:r1:finished", "第一条"));
    wait_until("第二条尝试成功", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 2
    })
    .await;
    assert_eq!(
        channel.fake.request_count(),
        3,
        "token + 失败一次 + 成功一次"
    );

    channel.fake.push(ok(r#"{"code":0}"#));
    channel.deliver(&terminal_event("run:r2:finished", "第二条"));
    wait_until("继续消费下一条", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 3
    })
    .await;

    assert_eq!(
        channel.fake.count_url(MESSAGES_CREATE_URL),
        3,
        "第 2 条按 FIFO 继续发送（token 复用）"
    );
    assert_eq!(channel.fake.count_url(TOKEN_URL), 1);
    channel.join().await;
}

// ---------------------------------------------------------------------------
// 4xx 永久失败
// ---------------------------------------------------------------------------

/// 异常：`no valid receiver` 永久失败——恰 1 次尝试、留痕一行、继续消费下一条。
#[tokio::test(start_paused = true)]
async fn run_worker_4xx永久失败no_valid_receiver不重试且不阻塞队列() {
    let channel = Channel::new("permanent-receiver", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel.fake.push(ok(app_token_body()));
    channel
        .fake
        .push(status(400, r#"{"error":"no valid receiver"}"#));

    channel.deliver(&terminal_event("run:r1:finished", "第一条"));
    wait_until("第一次尝试", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 1
    })
    .await;
    channel.settle().await;

    assert_eq!(
        channel.fake.count_url(MESSAGES_CREATE_URL),
        1,
        "4xx 永久失败不重试（恰 1 次尝试）"
    );

    channel.fake.push(ok(r#"{"code":0}"#));
    channel.deliver(&terminal_event("run:r2:finished", "第二条"));
    wait_until("继续消费下一条", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 2
    })
    .await;
    channel.join().await;
}

/// 异常：`ErrPrivileges` 永久失败——恰 1 次尝试、留痕一行、继续消费下一条。
#[tokio::test(start_paused = true)]
async fn run_worker_4xx永久失败ErrPrivileges不重试且不阻塞队列() {
    let channel = Channel::new("permanent-privileges", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel.fake.push(ok(app_token_body()));
    channel
        .fake
        .push(status(403, r#"{"error":"ErrPrivileges"}"#));

    channel.deliver(&terminal_event("run:r1:finished", "第一条"));
    wait_until("第一次尝试", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 1
    })
    .await;
    channel.settle().await;

    assert_eq!(
        channel.fake.count_url(MESSAGES_CREATE_URL),
        1,
        "4xx 永久失败不重试（恰 1 次尝试）"
    );

    channel.fake.push(ok(r#"{"code":0}"#));
    channel.deliver(&terminal_event("run:r2:finished", "第二条"));
    wait_until("继续消费下一条", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 2
    })
    .await;
    channel.join().await;
}

// ---------------------------------------------------------------------------
// 401 重取 token 重试一次
// ---------------------------------------------------------------------------

/// 异常：首次 `messages/create` 401 → 作废 token 缓存、重取 token、重试发送恰一次；
/// token 端点 2 次、messages 端点 2 次，成功收尾。
#[tokio::test(start_paused = true)]
async fn run_worker_401重取token重试一次成功() {
    let channel = Channel::new("401-retry", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel
        .fake
        .push(ok(r#"{"access_token":"app-token-1","expires_in":7200}"#));
    channel.fake.push(status(401, "unauthorized"));
    channel
        .fake
        .push(ok(r#"{"access_token":"app-token-2","expires_in":7200}"#));
    channel.fake.push(ok(r#"{"code":0}"#));

    channel.deliver(&terminal_event("run:r1:finished", "终态事件"));
    wait_until("重试成功", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 2
    })
    .await;
    channel.settle().await;

    assert_eq!(channel.fake.count_url(TOKEN_URL), 2, "token 端点恰 2 次");
    assert_eq!(
        channel.fake.count_url(MESSAGES_CREATE_URL),
        2,
        "messages 端点恰 2 次"
    );
    let messages: Vec<HttpRequest> = channel
        .fake
        .requests()
        .into_iter()
        .filter(|request| request.url == MESSAGES_CREATE_URL)
        .collect();
    assert_eq!(
        messages[0].headers[1],
        ("Authorization".to_owned(), "Bearer app-token-1".to_owned()),
        "首次用旧 token"
    );
    assert_eq!(
        messages[1].headers[1],
        ("Authorization".to_owned(), "Bearer app-token-2".to_owned()),
        "重取后新 token"
    );
    channel.join().await;
}

/// 异常：`messages/create` 两次均 401——重取 token 重试一次后仍 401 ⇒ 留痕一行并
/// 丢弃该条（不再第三次尝试、不外抛）。
#[tokio::test(start_paused = true)]
async fn run_worker_401再失败留痕丢弃() {
    let channel = Channel::new("401-twice", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel
        .fake
        .push(ok(r#"{"access_token":"app-token-1","expires_in":7200}"#));
    channel.fake.push(status(401, "unauthorized"));
    channel
        .fake
        .push(ok(r#"{"access_token":"app-token-2","expires_in":7200}"#));
    channel.fake.push(status(401, "unauthorized"));

    channel.deliver(&terminal_event("run:r1:finished", "终态事件"));
    wait_until("两次尝试均完成", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 2
    })
    .await;
    channel.settle().await;

    assert_eq!(channel.fake.count_url(TOKEN_URL), 2, "token 端点恰 2 次");
    assert_eq!(
        channel.fake.count_url(MESSAGES_CREATE_URL),
        2,
        "不再第三次尝试（丢弃该条）"
    );
    assert_eq!(channel.fake.request_count(), 4, "不外抛、不重发通知");
    channel.join().await;
}

// ---------------------------------------------------------------------------
// token 缓存与过期余量
// ---------------------------------------------------------------------------

/// 边界：有效期内复用同一 token（token 端点恰 1 次）；虚拟时间推进越过
/// `expires_in - 60s` 后重新取 token（token 端点 +1）；token 不落库。
#[tokio::test(start_paused = true)]
async fn run_worker_token缓存复用与过期余量后重取() {
    let channel = Channel::new("token-cache", Some(credentials()));
    seed_config(&channel.store, true, "open-1");
    channel.fake.push(ok(app_token_body()));
    for _ in 0..3 {
        channel.fake.push(ok(r#"{"code":0}"#));
    }

    for index in 0..3 {
        channel.deliver(&terminal_event(
            &format!("run:r{index}:finished"),
            "终态事件",
        ));
    }
    wait_until("三条发出", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 3
    })
    .await;
    assert_eq!(
        channel.fake.count_url(TOKEN_URL),
        1,
        "有效期内复用同一 token（token 端点恰 1 次）"
    );

    // 越过过期余量（7200 - 60 = 7140s）
    tokio::time::advance(Duration::from_secs(7141)).await;

    channel
        .fake
        .push(ok(r#"{"access_token":"app-token-2","expires_in":7200}"#));
    channel.fake.push(ok(r#"{"code":0}"#));
    channel.deliver(&terminal_event("run:r3:finished", "终态事件"));
    wait_until("第四条发出", || {
        channel.fake.count_url(MESSAGES_CREATE_URL) == 4
    })
    .await;

    assert_eq!(
        channel.fake.count_url(TOKEN_URL),
        2,
        "过期余量之后重新取 token（token 端点 +1）"
    );

    let page = channel
        .store
        .scan("notification_channel", 0, 10)
        .expect("scan 应成功");
    assert_eq!(page.total, 1, "库中只有配置行（token 不落库）");
    let row = page.records[0].value.as_object().expect("配置行应为对象");
    assert!(
        !row.keys().any(|key| key.to_lowercase().contains("token")),
        "配置行零 token 字段: {:?}",
        row.keys().collect::<Vec<_>>()
    );
    let serialized = serde_json::to_string(&page).expect("序列化应成功");
    assert!(
        !serialized.contains("app-token"),
        "token 值不落库: {serialized}"
    );
    channel.join().await;
}

// ---------------------------------------------------------------------------
// 退出语义 / 日志无凭证
// ---------------------------------------------------------------------------

/// 边界：退出随 `rx` 关闭（不 flush）——sender 已 drop 且队列仍有 3 条时，worker
/// 立即退出、不消费剩余队列、不 panic、无关停握手。
#[tokio::test(start_paused = true)]
async fn run_worker_退出随rx关闭不flush剩余队列() {
    let dir = tempfile::Builder::new()
        .prefix("notify-channel-worker-exit-")
        .tempdir()
        .expect("创建临时数据根失败");
    let store = Arc::new(
        Store::open_global(&dir.path().join("desktop-global.redb")).expect("open_global 应成功"),
    );
    seed_config(&store, true, "open-1");

    let (sink, rx) = channel_sink();
    for index in 0..3 {
        sink.deliver(&terminal_event(
            &format!("run:r{index}:finished"),
            "终态事件",
        ));
    }
    drop(sink);

    let fake = FakeTransport::new();
    tokio::time::timeout(
        Duration::from_secs(1),
        run_worker(rx, store, fake.clone(), Some(credentials())),
    )
    .await
    .expect("worker 应随 rx 关闭立即退出（不挂起）");

    assert_eq!(fake.request_count(), 0, "不 flush 剩余队列（零请求）");
}

/// 异常（源码自证）：日志 / 错误构造不拼接 token、secret、请求体与 `Authorization` 头；
/// `ChannelError::Display` 不含凭证；留痕行单点（worker 2 处 / sink 1 处）。
#[test]
fn run_worker_日志与错误不含凭证与请求体() {
    let worker = include_str!("worker.rs");
    let protocol = include_str!("protocol.rs");
    let sink = include_str!("sink.rs");

    for (name, source) in [
        ("worker.rs", worker),
        ("protocol.rs", protocol),
        ("sink.rs", sink),
        ("api.rs", include_str!("api.rs")),
    ] {
        for line in source.lines().filter(|line| line.contains("eprintln!")) {
            for forbidden in [
                "client_secret",
                "client_id",
                "Authorization",
                "access_token",
            ] {
                assert!(
                    !line.contains(forbidden),
                    "{name} 日志行不得含 `{forbidden}`：{line}"
                );
            }
        }
    }

    assert_eq!(
        worker.matches("eprintln!").count(),
        2,
        "worker 留痕行恰两处"
    );
    assert_eq!(sink.matches("eprintln!").count(), 1, "sink 满丢弃留痕一行");

    let display_start = protocol
        .find("impl fmt::Display for ChannelError")
        .expect("protocol.rs 应含 ChannelError 的 Display 实现");
    let display_rest = &protocol[display_start..];
    let display_end = display_rest.find("\n}\n").expect("Display impl 应有闭合行");
    let display_block = &display_rest[..display_end];
    for forbidden in [
        "client_secret",
        "client_id",
        "access_token",
        "Authorization",
    ] {
        assert!(
            !display_block.contains(forbidden),
            "ChannelError::Display 不得拼接 `{forbidden}`"
        );
    }
}
