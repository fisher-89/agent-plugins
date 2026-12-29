//! 渠道业务层（`api.rs`）：`request_device_code()` / `poll_device_authorization()` /
//! `send_test_message()` 的请求形状、状态机、失败分类与入参边界。
//!
//! 进程边界用脚本化 fake `HttpTransport`（FIFO 应答 + 请求记录，可造网络层
//! `TransportError`）；**不构造 `ReqwestTransport`**、不起本地 mock 服务、不引
//! 第三方 HTTP mock 依赖；轮询与重试走 tokio 虚拟时间（`start_paused = true`）。

use std::collections::VecDeque;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::time::Instant;

use crate::protocol::{
    DEVICE_AUTHORIZE_URL, MESSAGES_CREATE_URL, TEST_MESSAGE_TEXT, TOKEN_URL, USERS_CURRENT_URL,
};
use crate::{
    poll_device_authorization, request_device_code, send_test_message, ChannelError, Credentials,
    DeviceCode, HttpRequest, HttpResponse, HttpTransport, ReceiverInfo, TransportError,
};

// ---------------------------------------------------------------------------
// 装置：脚本化假传输（FIFO 应答 + 请求记录，可造网络层错误）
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
    requests: Arc<Mutex<Vec<HttpRequest>>>,
}

impl FakeTransport {
    fn new(replies: Vec<Reply>) -> FakeTransport {
        FakeTransport {
            replies: Arc::new(Mutex::new(replies.into())),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn requests(&self) -> Vec<HttpRequest> {
        self.requests.lock().expect("请求记录锁不可中毒").clone()
    }

    fn request_count(&self) -> usize {
        self.requests.lock().expect("请求记录锁不可中毒").len()
    }
}

impl HttpTransport for FakeTransport {
    fn send(
        &self,
        request: HttpRequest,
    ) -> impl Future<Output = Result<HttpResponse, TransportError>> + Send {
        self.requests
            .lock()
            .expect("请求记录锁不可中毒")
            .push(request);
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

fn credentials() -> Credentials {
    Credentials::new("fake-id", "fake-secret")
}

fn body_text(request: &HttpRequest) -> String {
    String::from_utf8(request.body.clone()).expect("请求体应为 UTF-8")
}

fn device_code_body() -> String {
    serde_json::json!({
        "device_code": "dc-1",
        "user_code": "ABCD-EFGH",
        "verification_uri": "https://openapi.wps.cn/verify",
        "verification_uri_complete": "https://openapi.wps.cn/verify?code=dc-1",
        "interval": 5,
        "expires_in": 600,
    })
    .to_string()
}

fn app_token_body() -> String {
    serde_json::json!({ "access_token": "app-token", "expires_in": 7200 }).to_string()
}

fn user_token_body() -> String {
    serde_json::json!({ "access_token": "user-token", "token_type": "bearer" }).to_string()
}

fn users_current_body() -> String {
    serde_json::json!({ "data": { "id": "open-1", "user_name": "张三" } }).to_string()
}

/// `request_device_code` 的成功面（`DeviceCode` 不 derive `Debug`，故用 match 取 Ok 臂）。
async fn request_device_code_ok(fake: &FakeTransport, credentials: &Credentials) -> DeviceCode {
    match request_device_code(fake, credentials).await {
        Ok(code) => code,
        Err(error) => panic!("request_device_code 应成功，实际: {error}"),
    }
}

/// `request_device_code` 的失败面（取错误分类）。
async fn request_device_code_err(fake: &FakeTransport, credentials: &Credentials) -> ChannelError {
    match request_device_code(fake, credentials).await {
        Err(error) => error,
        Ok(_) => panic!("request_device_code 应 Err，实际成功"),
    }
}

fn device_code(interval: i64, expires_in: i64) -> DeviceCode {
    DeviceCode {
        device_code: "dc-1".to_owned(),
        user_code: "ABCD-EFGH".to_owned(),
        verification_uri: "https://openapi.wps.cn/verify".to_owned(),
        verification_uri_complete: "https://openapi.wps.cn/verify?code=dc-1".to_owned(),
        interval,
        expires_in,
    }
}

// ---------------------------------------------------------------------------
// request_device_code
// ---------------------------------------------------------------------------

/// 正向：请求形状（POST + 表单 `client_id` / `scope`）与 `DeviceCode` 六字段逐值解析。
#[tokio::test]
async fn request_device_code_请求形状与六字段解析() {
    let fake = FakeTransport::new(vec![ok(&device_code_body())]);

    let code = request_device_code_ok(&fake, &credentials()).await;

    assert_eq!(code.device_code, "dc-1");
    assert_eq!(code.user_code, "ABCD-EFGH");
    assert_eq!(code.verification_uri, "https://openapi.wps.cn/verify");
    assert_eq!(
        code.verification_uri_complete,
        "https://openapi.wps.cn/verify?code=dc-1"
    );
    assert_eq!(code.interval, 5);
    assert_eq!(code.expires_in, 600);

    let requests = fake.requests();
    assert_eq!(requests.len(), 1, "首跳恰一条请求");
    let request = &requests[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.url, DEVICE_AUTHORIZE_URL);
    assert_eq!(
        request.headers,
        vec![(
            "Content-Type".to_owned(),
            "application/x-www-form-urlencoded".to_owned()
        )],
        "表单请求头逐字"
    );
    let body = body_text(request);
    assert!(
        body.contains("client_id=fake-id"),
        "表单含 client_id: {body}"
    );
    assert!(
        body.contains("scope=kso.user_base.read"),
        "表单含 scope: {body}"
    );
    assert!(
        !body.contains("client_secret"),
        "设备码首跳不发送应用密钥: {body}"
    );
}

/// 边界：`interval` 缺省 5（非正 / 缺失回落默认间隔）。
#[tokio::test]
async fn request_device_code_interval缺省为五() {
    let body = serde_json::json!({
        "device_code": "dc-2",
        "user_code": "WXYZ-1234",
        "verification_uri": "https://openapi.wps.cn/verify",
    })
    .to_string();
    let fake = FakeTransport::new(vec![ok(&body)]);

    let code = request_device_code_ok(&fake, &credentials()).await;

    assert_eq!(code.interval, 5, "interval 缺省 5");
    assert_eq!(code.expires_in, 600, "expires_in 缺省 600");
    assert_eq!(
        code.verification_uri_complete, code.verification_uri,
        "verification_uri_complete 缺失时回落 verification_uri"
    );
}

/// 异常：失败分类逐条（`invalid_client` / `invalid_scope` / `400000003` / 403 / 500 /
/// 非 JSON / 缺必填字段）——`Display` 为中文指引串且不含凭证。
#[tokio::test]
async fn request_device_code_失败分类逐条() {
    let cases: Vec<(Reply, ChannelError)> = vec![
        (
            status(400, r#"{"error":"invalid_client"}"#),
            ChannelError::InvalidClient,
        ),
        (
            status(400, r#"{"error":"invalid_scope"}"#),
            ChannelError::InvalidScope,
        ),
        (
            status(400, r#"{"code":"400000003"}"#),
            ChannelError::InvalidScope,
        ),
        (
            status(403, "forbidden"),
            ChannelError::Http {
                status: 403,
                detail: "forbidden".to_owned(),
            },
        ),
        (
            status(500, "服务不可用"),
            ChannelError::Http {
                status: 500,
                detail: "服务不可用".to_owned(),
            },
        ),
    ];

    for (reply, expected) in cases {
        let fake = FakeTransport::new(vec![reply]);
        let error = request_device_code_err(&fake, &credentials()).await;
        assert_eq!(error, expected, "失败分类应逐变体命中");
        let text = error.to_string();
        assert!(
            text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "Display 应为中文指引串，实际: {text}"
        );
        assert!(!text.contains("fake-secret") && !text.contains("fake-id"));
    }

    // 非 JSON 响应体 ⇒ Protocol
    let fake = FakeTransport::new(vec![ok("not json")]);
    let error = request_device_code_err(&fake, &credentials()).await;
    assert!(
        matches!(error, ChannelError::Protocol(_)),
        "实际: {error:?}"
    );
    assert!(!error.to_string().contains("fake-secret"));

    // 缺必填字段（缺 device_code）⇒ Protocol
    let fake = FakeTransport::new(vec![ok(r#"{"user_code":"ABCD-EFGH"}"#)]);
    let error = request_device_code_err(&fake, &credentials()).await;
    assert!(
        matches!(error, ChannelError::Protocol(_)),
        "实际: {error:?}"
    );
    assert!(!error.to_string().contains("fake-secret"));
}

/// 边界：入参空凭证 / 超长 client_id / 特殊字符 secret——请求照常发出、无 panic、
/// 表单经 `serde_urlencoded` 转义（不手拼）、密钥不外泄。
#[tokio::test]
async fn request_device_code_入参边界() {
    // 空凭证
    let fake = FakeTransport::new(vec![ok(&device_code_body())]);
    let code = request_device_code_ok(&fake, &Credentials::new("", "")).await;
    assert_eq!(code.device_code, "dc-1");
    let body = body_text(&fake.requests()[0]);
    assert!(
        body.contains("client_id="),
        "空 client_id 仍成表单键: {body}"
    );

    // 超长 client_id（>1000 字符）
    let long_id = "i".repeat(1200);
    let fake = FakeTransport::new(vec![ok(&device_code_body())]);
    let _ = request_device_code_ok(&fake, &Credentials::new(&long_id, "secret")).await;
    let body = body_text(&fake.requests()[0]);
    assert!(
        body.contains(&format!("client_id={long_id}")),
        "超长 client_id 不截断、无 panic"
    );

    // 特殊字符 secret：设备码首跳不带 secret；测试发送的 token 表单须正确转义
    let special_secret = "a&b=c%d+e f";
    let fake = FakeTransport::new(vec![ok(&device_code_body())]);
    let _ = request_device_code_ok(&fake, &Credentials::new("id", special_secret)).await;
    let body = body_text(&fake.requests()[0]);
    assert!(
        !body.contains(special_secret),
        "secret 不进设备码首跳表单: {body}"
    );

    let fake = FakeTransport::new(vec![ok(&app_token_body()), ok(r#"{"code":0}"#)]);
    send_test_message(&fake, &Credentials::new("id", special_secret), "open-1")
        .await
        .expect("测试发送应成功");
    let token_body = body_text(&fake.requests()[0]);
    assert!(
        token_body.contains("client_secret="),
        "token 表单含 client_secret 键: {token_body}"
    );
    assert!(
        !token_body.contains("a&b") && !token_body.contains("=c%d"),
        "特殊字符 secret 必须转义（不手拼）: {token_body}"
    );
    assert_eq!(
        token_body.matches('&').count(),
        2,
        "三对键值恰两处分隔符（secret 内的 `&` 已转义）: {token_body}"
    );
    assert!(token_body.contains("%26"), "`&` 转义为 %26: {token_body}");
}

// ---------------------------------------------------------------------------
// poll_device_authorization
// ---------------------------------------------------------------------------

/// 正向：`authorization_pending` ×3 → `access_token` → `users/current` 取 open_id 与姓名。
#[tokio::test(start_paused = true)]
async fn poll_device_authorization_pending三次后取回接收人() {
    let fake = FakeTransport::new(vec![
        ok(r#"{"error":"authorization_pending"}"#),
        ok(r#"{"error":"authorization_pending"}"#),
        ok(r#"{"error":"authorization_pending"}"#),
        ok(&user_token_body()),
        ok(&users_current_body()),
    ]);

    let info = poll_device_authorization(&fake, &credentials(), &device_code(5, 600))
        .await
        .expect("授权应成功");

    assert_eq!(
        info,
        ReceiverInfo {
            receiver_id: "open-1".to_owned(),
            receiver_name: Some("张三".to_owned()),
        }
    );

    let requests = fake.requests();
    assert_eq!(requests.len(), 5, "四次 token 轮询 + 一次 users/current");
    for request in &requests[..4] {
        assert_eq!(request.method, "POST");
        assert_eq!(request.url, TOKEN_URL);
        let body = body_text(request);
        assert!(
            body.starts_with("grant_type="),
            "表单首键为 grant_type: {body}"
        );
        assert!(
            body.contains("&device_code=dc-1&client_id=fake-id&client_secret=fake-secret"),
            "轮询表单含 device_code / client_id / client_secret: {body}"
        );
    }
    let users = &requests[4];
    assert_eq!(users.method, "GET");
    assert_eq!(users.url, USERS_CURRENT_URL);
    assert_eq!(
        users.headers,
        vec![("Authorization".to_owned(), "Bearer user-token".to_owned())],
        "以用户 token 取当前用户"
    );
    assert!(users.body.is_empty(), "GET 请求无请求体");
}

/// 边界：`slow_down` 递增轮询间隔（原间隔 + 5s），虚拟时间推进量 = 5 + 10 = 15s。
#[tokio::test(start_paused = true)]
async fn poll_device_authorization_slow_down间隔加五秒() {
    let fake = FakeTransport::new(vec![
        ok(r#"{"error":"slow_down"}"#),
        ok(&user_token_body()),
        ok(r#"{"data":{"id":"open-1"}}"#),
    ]);

    let start = Instant::now();
    let info = poll_device_authorization(&fake, &credentials(), &device_code(5, 600))
        .await
        .expect("授权应成功");
    let elapsed = start.elapsed();

    assert_eq!(
        elapsed,
        Duration::from_secs(15),
        "间隔 5s → slow_down 后 10s（虚拟时间推进量 15s）"
    );
    assert_eq!(info.receiver_id, "open-1");
    assert_eq!(info.receiver_name, None, "user_name 缺省 ⇒ None");
}

/// 异常：`access_denied` 终态——停止轮询、零 `users/current` 请求。
#[tokio::test(start_paused = true)]
async fn poll_device_authorization_access_denied为终态() {
    let fake = FakeTransport::new(vec![status(400, r#"{"error":"access_denied"}"#)]);

    let error = poll_device_authorization(&fake, &credentials(), &device_code(5, 600))
        .await
        .expect_err("用户拒绝应 Err");

    assert_eq!(error, ChannelError::AccessDenied);
    assert_eq!(fake.request_count(), 1, "停止轮询、零 users/current 请求");
    assert!(error.to_string().contains("拒绝"));
    assert!(!error.to_string().contains("fake-secret"));
}

/// 异常：`expired_token` 终态——停止轮询、零 `users/current` 请求。
#[tokio::test(start_paused = true)]
async fn poll_device_authorization_expired_token为终态() {
    let fake = FakeTransport::new(vec![status(400, r#"{"error":"expired_token"}"#)]);

    let error = poll_device_authorization(&fake, &credentials(), &device_code(5, 600))
        .await
        .expect_err("设备码过期应 Err");

    assert_eq!(error, ChannelError::DeviceCodeExpired);
    assert_eq!(fake.request_count(), 1, "停止轮询、零 users/current 请求");
    assert!(error.to_string().contains("过期"));
}

/// 边界：`expires_in` 到点截止——短窗 30s 恒 `authorization_pending`，到点返回
/// `DeviceCodeExpired`，轮询次数与间隔一致（5s × 5 次、30s 到点），不留悬挂轮询。
#[tokio::test(start_paused = true)]
async fn poll_device_authorization_expires_in到点截止() {
    let replies: Vec<Reply> = (0..10)
        .map(|_| ok(r#"{"error":"authorization_pending"}"#))
        .collect();
    let fake = FakeTransport::new(replies);

    let start = Instant::now();
    let error = poll_device_authorization(&fake, &credentials(), &device_code(5, 30))
        .await
        .expect_err("窗口到点应 Err");
    let elapsed = start.elapsed();

    assert_eq!(error, ChannelError::DeviceCodeExpired);
    assert_eq!(fake.request_count(), 5, "30s 窗口 / 5s 间隔 ⇒ 5 次轮询");
    assert_eq!(elapsed, Duration::from_secs(30), "到点即止，无悬挂轮询");
}

/// 边界：用户 token 用完即弃——只用于 `users/current`，不落库、不缓存进应用 token；
/// 后续发送仍走应用身份（`client_credentials`）。
#[tokio::test(start_paused = true)]
async fn poll_device_authorization_用户token用完即弃后续发送走应用身份() {
    let fake = FakeTransport::new(vec![
        ok(&user_token_body()),
        ok(&users_current_body()),
        ok(&app_token_body()),
        ok(r#"{"code":0}"#),
    ]);

    let info = poll_device_authorization(&fake, &credentials(), &device_code(5, 600))
        .await
        .expect("授权应成功");
    assert_eq!(info.receiver_id, "open-1");

    send_test_message(&fake, &credentials(), "open-1")
        .await
        .expect("测试发送应成功");

    let requests = fake.requests();
    assert_eq!(requests.len(), 4, "授权两请求 + 测试发送两请求");
    assert_eq!(requests[2].url, TOKEN_URL);
    let token_body = body_text(&requests[2]);
    assert!(
        token_body.contains("grant_type=client_credentials"),
        "后续发送仍走应用身份: {token_body}"
    );
    assert!(
        !token_body.contains("user-token"),
        "用户 token 不参与后续发送: {token_body}"
    );
    assert_eq!(
        requests[3].headers,
        vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Authorization".to_owned(), "Bearer app-token".to_owned()),
        ],
        "消息请求用应用 token（非用户 token）"
    );
}

/// 异常：`users/current` 非 JSON / 缺 `data.id` / 网络层 `TransportError` 逐条分类。
#[tokio::test(start_paused = true)]
async fn poll_device_authorization_用户端点异常分类() {
    // 非 JSON
    let fake = FakeTransport::new(vec![ok(&user_token_body()), ok("not json")]);
    let error = poll_device_authorization(&fake, &credentials(), &device_code(5, 600))
        .await
        .expect_err("非 JSON 应 Err");
    assert!(
        matches!(error, ChannelError::Protocol(_)),
        "实际: {error:?}"
    );
    assert!(!error.to_string().contains("fake-secret"));

    // 缺 data.id
    let fake = FakeTransport::new(vec![
        ok(&user_token_body()),
        ok(r#"{"data":{"user_name":"张三"}}"#),
    ]);
    let error = poll_device_authorization(&fake, &credentials(), &device_code(5, 600))
        .await
        .expect_err("缺 data.id 应 Err");
    assert!(
        matches!(error, ChannelError::Protocol(_)),
        "实际: {error:?}"
    );
    assert!(!error.to_string().contains("fake-secret"));

    // 网络层 TransportError
    let fake = FakeTransport::new(vec![ok(&user_token_body()), network("连接超时")]);
    let error = poll_device_authorization(&fake, &credentials(), &device_code(5, 600))
        .await
        .expect_err("网络错误应 Err");
    assert_eq!(error, ChannelError::Transport("连接超时".to_owned()));
    let text = error.to_string();
    assert!(text.contains("网络请求失败"), "实际: {text}");
    assert!(!text.contains("fake-secret"));
}

// ---------------------------------------------------------------------------
// send_test_message
// ---------------------------------------------------------------------------

/// 正向：固定文本与请求形状（应用身份 token → `messages/create`；JSON 三键面）。
#[tokio::test]
async fn send_test_message_固定文本与请求形状() {
    let fake = FakeTransport::new(vec![ok(&app_token_body()), ok(r#"{"code":0}"#)]);

    send_test_message(&fake, &credentials(), "open-1")
        .await
        .expect("测试发送应成功");

    let requests = fake.requests();
    assert_eq!(requests.len(), 2, "token → messages/create");

    let token = &requests[0];
    assert_eq!(token.method, "POST");
    assert_eq!(token.url, TOKEN_URL);
    let token_body = body_text(token);
    assert!(
        token_body
            .contains("grant_type=client_credentials&client_id=fake-id&client_secret=fake-secret"),
        "应用身份 token 表单: {token_body}"
    );

    let message = &requests[1];
    assert_eq!(message.method, "POST");
    assert_eq!(message.url, MESSAGES_CREATE_URL);
    assert_eq!(
        message.headers,
        vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Authorization".to_owned(), "Bearer app-token".to_owned()),
        ],
        "Bearer 应用 token + JSON 请求头"
    );
    let payload: serde_json::Value =
        serde_json::from_slice(&message.body).expect("请求体应为 JSON");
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
        serde_json::json!(TEST_MESSAGE_TEXT),
        "固定测试文本逐字"
    );
    assert_eq!(
        TEST_MESSAGE_TEXT, "【Dev Team】WPS 协作通知渠道测试消息：收到即表示配置成功。",
        "固定文本逐字"
    );
}

/// 异常：失败分类逐条（`no valid receiver` / `invalid_scope` / `ErrPrivileges` /
/// `403000001` / `invalid_client` / HTTP 500 / 非 JSON）——`Display` 为中文指引串且
/// 不含凭证原文。
#[tokio::test]
async fn send_test_message_失败分类逐条() {
    let cases: Vec<(Reply, ChannelError, &str)> = vec![
        (
            status(400, r#"{"error":"no valid receiver"}"#),
            ChannelError::NoValidReceiver,
            "可用范围",
        ),
        (
            status(400, r#"{"error":"invalid_scope"}"#),
            ChannelError::InvalidScope,
            "权限",
        ),
        (
            status(403, r#"{"error":"ErrPrivileges"}"#),
            ChannelError::Privileges,
            "企业套餐权益",
        ),
        (
            status(403, r#"{"code":403000001}"#),
            ChannelError::Privileges,
            "企业套餐权益",
        ),
        (
            status(400, r#"{"error":"invalid_client"}"#),
            ChannelError::InvalidClient,
            "凭证无效",
        ),
        (
            status(500, "服务不可用"),
            ChannelError::Http {
                status: 500,
                detail: "服务不可用".to_owned(),
            },
            "HTTP 500",
        ),
    ];

    for (reply, expected, hint) in cases {
        let fake = FakeTransport::new(vec![ok(&app_token_body()), reply]);
        let error = send_test_message(&fake, &credentials(), "open-1")
            .await
            .expect_err("应返回失败分类");
        assert_eq!(error, expected, "失败分类应逐变体命中");
        let text = error.to_string();
        assert!(
            text.contains(hint),
            "Display 应含指引 `{hint}`，实际: {text}"
        );
        assert!(
            !text.contains("fake-secret") && !text.contains("fake-id"),
            "错误串不得含凭证原文，实际: {text}"
        );
    }

    // 非 JSON 响应体 ⇒ Protocol
    let fake = FakeTransport::new(vec![ok(&app_token_body()), ok("not json")]);
    let error = send_test_message(&fake, &credentials(), "open-1")
        .await
        .expect_err("非 JSON 应 Err");
    assert!(
        matches!(error, ChannelError::Protocol(_)),
        "实际: {error:?}"
    );
    assert!(!error.to_string().contains("fake-secret"));
}

/// 边界：接收人入参——空串 / 空白串显式 `InvalidInput`（零请求）；超长 / 特殊字符
/// 按传入值编码发送、不 panic；错误串不含凭证。
#[tokio::test]
async fn send_test_message_接收人入参边界() {
    for receiver_id in ["", "   ", "\n"] {
        let fake = FakeTransport::new(vec![ok(&app_token_body()), ok(r#"{"code":0}"#)]);
        let error = send_test_message(&fake, &credentials(), receiver_id)
            .await
            .expect_err("空白接收人应显式 Err");
        assert!(
            matches!(error, ChannelError::InvalidInput(_)),
            "空白接收人 ⇒ InvalidInput，实际: {error:?}"
        );
        assert_eq!(
            fake.request_count(),
            0,
            "空白接收人零请求（token 端点亦不发起）"
        );
        assert!(!error.to_string().contains("fake-secret"));
    }

    // 超长接收人（>1000 字符）
    let long_receiver = "r".repeat(1200);
    let fake = FakeTransport::new(vec![ok(&app_token_body()), ok(r#"{"code":0}"#)]);
    send_test_message(&fake, &credentials(), &long_receiver)
        .await
        .expect("超长接收人按传入值编码发送");
    let payload: serde_json::Value =
        serde_json::from_slice(&fake.requests()[1].body).expect("请求体应为 JSON");
    assert_eq!(
        payload["receiver"]["receiver_id"],
        serde_json::json!(long_receiver),
        "超长 receiver_id 不截断"
    );

    // 特殊字符接收人（`\n` / `\0` / emoji）
    let special_receiver = "open\n\0😀";
    let fake = FakeTransport::new(vec![ok(&app_token_body()), ok(r#"{"code":0}"#)]);
    send_test_message(&fake, &credentials(), special_receiver)
        .await
        .expect("特殊字符接收人编码发送不 panic");
    let payload: serde_json::Value =
        serde_json::from_slice(&fake.requests()[1].body).expect("请求体应为 JSON");
    assert_eq!(
        payload["receiver"]["receiver_id"],
        serde_json::json!(special_receiver),
        "特殊字符 receiver_id 逐字保真"
    );
}
