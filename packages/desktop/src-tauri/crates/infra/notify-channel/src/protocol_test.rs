//! 协议层纯函数与协议类型：URL 常量 / 表单与 JSON 编解码 / 响应解析 / 错误分类 /
//! `ChannelError` 11 变体与 Display / 消息文本合成与 1024 截断 / 终态过滤判据 /
//! `DeviceCode` · `ReceiverInfo` · `HttpRequest` · `HttpResponse` · `TransportError`。
//!
//! 零 IO、零替身：全部为纯函数与内存记录构造。

use ::notification::{Notification, NotificationKind, NotificationLevel};

use crate::protocol::{
    classify_device_poll, classify_http_failure, classify_known_failure,
    classify_messages_response, compose_message_text, encode_form, error_signals,
    is_terminal_event, is_transient, messages_create_body, optional_i64, optional_str,
    parse_app_token, parse_json_object, required_str, truncate_message, ChannelError,
    DevicePollOutcome, DEVICE_AUTHORIZE_URL, MAX_MESSAGE_CHARS, MESSAGES_CREATE_URL,
    TEST_MESSAGE_TEXT, TOKEN_URL, USERS_CURRENT_URL,
};
use crate::{DeviceCode, HttpRequest, HttpResponse, ReceiverInfo, TransportError};

/// 终态通知 fixture（`Event + Success` 为唯一终态正例之一）。
fn event(id: &str, level: NotificationLevel) -> Notification {
    Notification {
        id: id.to_owned(),
        kind: NotificationKind::Event,
        level,
        message: "变更「add-feature」已完成全部相位".to_owned(),
        body: Some("设计相位产出。".to_owned()),
        root: Some("/ws/alpha".to_owned()),
        source_ref: Some("add-feature".to_owned()),
        created_at: 1_727_000_000_000,
    }
}

/// 反馈通知 fixture（`Feedback` 永不入渠道队列）。
fn feedback(id: &str, level: NotificationLevel) -> Notification {
    Notification {
        id: id.to_owned(),
        kind: NotificationKind::Feedback,
        level,
        message: "保存 agent 配置失败".to_owned(),
        body: None,
        root: None,
        source_ref: None,
        created_at: 1_727_000_000_000,
    }
}

// ---------------------------------------------------------------------------
// URL 常量与无 env 注入
// ---------------------------------------------------------------------------

/// 正向：四 URL 常量逐字为生产常量（`https://openapi.wps.cn`），源码零 env 注入。
#[test]
fn 协议层纯函数_URL常量逐字且零env注入() {
    assert_eq!(TOKEN_URL, "https://openapi.wps.cn/oauth2/token");
    assert_eq!(
        DEVICE_AUTHORIZE_URL,
        "https://openapi.wps.cn/oauth2/device/authorize"
    );
    assert_eq!(USERS_CURRENT_URL, "https://openapi.wps.cn/v7/users/current");
    assert_eq!(
        MESSAGES_CREATE_URL,
        "https://openapi.wps.cn/v7/messages/create"
    );
    assert_eq!(
        TEST_MESSAGE_TEXT,
        "【Dev Team】WPS 协作通知渠道测试消息：收到即表示配置成功。"
    );

    let source = include_str!("protocol.rs");
    assert!(
        !source.contains("std::env")
            && !source.contains("env::var")
            && !source.contains("option_env"),
        "protocol.rs 零 env 读取（URL 为生产常量，不经 env 注入 base URL）"
    );
    assert!(
        !source.contains("format!(\"https://"),
        "URL 常量不拼接环境变量（逐字常量）"
    );
}

// ---------------------------------------------------------------------------
// 表单编码与 JSON 请求体
// ---------------------------------------------------------------------------

/// 正向 / 边界：特殊字符（`&` `=` `%` `+` 空格）经 `serde_urlencoded` 正确转义，不手拼。
#[test]
fn 协议层纯函数_表单编码特殊字符正确转义() {
    let body = encode_form(&[("client_id", "id&x=1%+ 2"), ("scope", "kso.user_base.read")])
        .expect("表单编码应成功");
    let text = String::from_utf8(body).expect("表单编码输出应为 UTF-8");

    assert!(
        text.contains("client_id=") && text.contains("&scope=kso.user_base.read"),
        "键序稳定、两对键值在场，实际: {text}"
    );
    assert_eq!(
        text.matches('&').count(),
        1,
        "值里的 `&` 必须被转义（分隔符恰一处），实际: {text}"
    );
    assert!(
        !text.contains("id&x") && !text.contains("x=1"),
        "原始 `&` / `=` 不得漏进表单，实际: {text}"
    );
    for escaped in ["%26", "%3D", "%25", "%2B"] {
        assert!(
            text.contains(escaped),
            "特殊字符应转义为 `{escaped}`，实际: {text}"
        );
    }
}

/// 正向 / 边界：JSON 请求体键面 `type` / `receiver` / `content` 与实测成功体一致；含 `\n` emoji 保真。
#[test]
fn 协议层纯函数_JSON请求体键面与特殊字符保真() {
    let content = "第一行\n第二行 😀\0";
    let body = messages_create_body("open-1", content).expect("请求体编码应成功");
    let value: serde_json::Value = serde_json::from_slice(&body).expect("请求体应为 JSON");

    assert_eq!(value["type"], serde_json::json!("text"));
    assert_eq!(value["receiver"]["type"], serde_json::json!("user"));
    assert_eq!(
        value["receiver"]["receiver_id"],
        serde_json::json!("open-1")
    );
    assert_eq!(value["content"]["text"]["type"], serde_json::json!("plain"));
    assert_eq!(
        value["content"]["text"]["content"],
        serde_json::json!(content)
    );
    assert_eq!(
        value.as_object().expect("请求体应为对象").len(),
        3,
        "键面恰 type / receiver / content"
    );
}

// ---------------------------------------------------------------------------
// 响应解析辅助
// ---------------------------------------------------------------------------

/// 异常 / 边界：非 JSON / 非对象 ⇒ `Protocol`；缺必填字段 ⇒ `Protocol`；可选字段缺省回落。
#[test]
fn 协议层纯函数_响应解析与字段提取() {
    assert!(parse_json_object(br#"{"a":1}"#).is_ok());
    assert!(
        matches!(
            parse_json_object(b"not json"),
            Err(ChannelError::Protocol(_))
        ),
        "非 JSON 响应体 ⇒ Protocol"
    );
    assert!(
        matches!(
            parse_json_object(b"[1,2,3]"),
            Err(ChannelError::Protocol(_))
        ),
        "非对象 JSON ⇒ Protocol"
    );

    let value = serde_json::json!({"id": "open-1", "empty": "", "count": 5, "text": "x"});
    assert_eq!(
        required_str(&value, "id").expect("必需字段应取到"),
        "open-1"
    );
    assert!(
        matches!(
            required_str(&value, "missing"),
            Err(ChannelError::Protocol(_))
        ),
        "缺必填字段 ⇒ Protocol"
    );
    assert!(
        matches!(
            required_str(&value, "empty"),
            Err(ChannelError::Protocol(_))
        ),
        "空串必需字段 ⇒ Protocol"
    );
    assert_eq!(optional_str(&value, "id"), Some("open-1".to_owned()));
    assert_eq!(optional_str(&value, "empty"), None, "空串可选字段 ⇒ None");
    assert_eq!(optional_str(&value, "missing"), None);
    assert_eq!(optional_i64(&value, "count", 9), 5);
    assert_eq!(optional_i64(&value, "missing", 9), 9, "缺省回落 fallback");

    assert_eq!(
        error_signals(
            &serde_json::json!({"error":"invalid_client","code":400000003,"message":"m"})
        ),
        "invalid_client 400000003 m",
        "error / code / message / msg 按序拼接"
    );
}

// ---------------------------------------------------------------------------
// 错误分类
// ---------------------------------------------------------------------------

/// 异常：已知失败词表逐条映射（`invalid_client` / `invalid_scope` / `400000003` /
/// `403000001` / `ErrPrivileges` / `no valid receiver` / `access_denied` / `expired_token`）。
#[test]
fn 协议层纯函数_已知失败分类逐条() {
    let cases: [(&str, ChannelError); 8] = [
        ("invalid_client", ChannelError::InvalidClient),
        ("invalid_scope", ChannelError::InvalidScope),
        ("400000003", ChannelError::InvalidScope),
        ("403000001", ChannelError::Privileges),
        ("ErrPrivileges", ChannelError::Privileges),
        ("no valid receiver", ChannelError::NoValidReceiver),
        ("access_denied", ChannelError::AccessDenied),
        ("expired_token", ChannelError::DeviceCodeExpired),
    ];
    for (signal, expected) in cases {
        assert_eq!(
            classify_known_failure(signal),
            Some(expected),
            "信号 `{signal}` 应映射为已知失败"
        );
    }
}

/// 异常 / 边界：轮询继续信号（`authorization_pending` / `slow_down`）不报错；未知业务码
/// 归 `None`（由上层按 `Http` / `Protocol` 收口），不 panic。
#[test]
fn 协议层纯函数_轮询继续信号与未知业务码() {
    assert_eq!(
        classify_known_failure("authorization_pending"),
        None,
        "authorization_pending 是继续轮询信号（不报错）"
    );
    assert_eq!(
        classify_known_failure("slow_down"),
        None,
        "slow_down 是继续轮询信号（间隔 +5s）"
    );
    assert_eq!(classify_known_failure("unknown_business_code"), None);
    assert_eq!(classify_known_failure(""), None);
}

/// 异常：HTTP 非 2xx 分类（401 单列、已知词表优先、未命中归 `Http` 带 200 字符摘要）。
#[test]
fn 协议层纯函数_HTTP失败分类与摘要截断() {
    assert_eq!(
        classify_http_failure(401, b"unauthorized"),
        ChannelError::Http {
            status: 401,
            detail: "unauthorized".to_owned(),
        },
        "401 单列为 token 过期面"
    );
    assert_eq!(
        classify_http_failure(400, br#"{"error":"invalid_client"}"#),
        ChannelError::InvalidClient
    );
    assert_eq!(
        classify_http_failure(403, br#"{"code":403000001}"#),
        ChannelError::Privileges
    );
    assert_eq!(
        classify_http_failure(500, "服务不可用".as_bytes()),
        ChannelError::Http {
            status: 500,
            detail: "服务不可用".to_owned(),
        }
    );
    assert_eq!(
        classify_http_failure(400, r#"{"message":"未知失败"}"#.as_bytes()),
        ChannelError::Http {
            status: 400,
            detail: r#"{"message":"未知失败"}"#.to_owned(),
        },
        "未命中词表 ⇒ Http（状态码 + 摘要）"
    );

    let long_body = "失".repeat(300);
    match classify_http_failure(500, long_body.as_bytes()) {
        ChannelError::Http { status, detail } => {
            assert_eq!(status, 500);
            assert_eq!(detail.chars().count(), 201, "摘要截断到 200 字符 + 省略号");
            assert!(detail.ends_with('…'));
        }
        other => panic!("应归 Http 变体，实际: {other:?}"),
    }
}

/// 边界：瞬态判据（网络层错误与 5xx 可重试；4xx / 协议 / 已知业务失败永久）。
#[test]
fn 协议层纯函数_瞬态判据() {
    assert!(is_transient(&ChannelError::Transport(
        "连接超时".to_owned()
    )));
    assert!(is_transient(&ChannelError::Http {
        status: 500,
        detail: String::new(),
    }));
    assert!(is_transient(&ChannelError::Http {
        status: 503,
        detail: String::new(),
    }));
    assert!(!is_transient(&ChannelError::Http {
        status: 401,
        detail: String::new(),
    }));
    assert!(!is_transient(&ChannelError::Http {
        status: 404,
        detail: String::new(),
    }));
    assert!(!is_transient(&ChannelError::InvalidClient));
    assert!(!is_transient(&ChannelError::Protocol(
        "响应体不是合法 JSON".to_owned()
    )));
    assert!(!is_transient(&ChannelError::AccessDenied));
}

/// 正向 / 异常：应用 token 响应解析（2xx 取 `access_token` / `expires_in`；缺省回落）。
#[test]
fn 协议层纯函数_应用token解析() {
    assert_eq!(
        parse_app_token(
            200,
            br#"{"access_token":"app-token","expires_in":3600}"#,
            7200
        )
        .expect("token 应解析成功"),
        ("app-token".to_owned(), 3600)
    );
    assert_eq!(
        parse_app_token(200, br#"{"access_token":"app-token"}"#, 7200).expect("缺省回落"),
        ("app-token".to_owned(), 7200),
        "expires_in 缺省回落 default_expires_in"
    );
    assert!(matches!(
        parse_app_token(200, b"{}", 7200),
        Err(ChannelError::Protocol(_))
    ));
    assert_eq!(
        parse_app_token(200, br#"{"error":"invalid_client"}"#, 7200),
        Err(ChannelError::InvalidClient)
    );
    assert_eq!(
        parse_app_token(400, br#"{"error":"invalid_scope"}"#, 7200),
        Err(ChannelError::InvalidScope)
    );
    assert_eq!(
        parse_app_token(500, b"boom", 7200),
        Err(ChannelError::Http {
            status: 500,
            detail: "boom".to_owned(),
        })
    );
}

/// 正向 / 异常：设备码轮询响应分类（`authorization_pending` / `slow_down` / token / 终态）。
#[test]
fn 协议层纯函数_设备码轮询响应分类() {
    assert!(matches!(
        classify_device_poll(200, br#"{"error":"authorization_pending"}"#),
        Ok(DevicePollOutcome::Pending)
    ));
    assert!(matches!(
        classify_device_poll(200, br#"{"error":"slow_down"}"#),
        Ok(DevicePollOutcome::SlowDown)
    ));
    match classify_device_poll(200, br#"{"access_token":"user-token"}"#) {
        Ok(DevicePollOutcome::Token(token)) => assert_eq!(token, "user-token"),
        other => panic!("应拿到用户 token，实际: {:?}", other.err()),
    }
    assert!(matches!(
        classify_device_poll(400, br#"{"error":"access_denied"}"#),
        Err(ChannelError::AccessDenied)
    ));
    assert!(matches!(
        classify_device_poll(400, br#"{"error":"expired_token"}"#),
        Err(ChannelError::DeviceCodeExpired)
    ));
    assert!(matches!(
        classify_device_poll(200, b"{}"),
        Err(ChannelError::Protocol(_))
    ));
    match classify_device_poll(500, b"boom") {
        Err(error) => assert_eq!(
            error,
            ChannelError::Http {
                status: 500,
                detail: "boom".to_owned(),
            }
        ),
        Ok(_) => panic!("5xx 应 Err"),
    }
}

/// 正向 / 异常：发送消息响应分类（业务码 0 或无数值业务码即成功；非 0 按失败分类）。
#[test]
fn 协议层纯函数_发送消息响应分类() {
    assert_eq!(classify_messages_response(200, br#"{"code":0}"#), Ok(()));
    assert_eq!(classify_messages_response(200, b"{}"), Ok(()));
    assert_eq!(
        classify_messages_response(200, br#"{"code":"0"}"#),
        Ok(()),
        "字符串 0 视同成功"
    );
    assert!(matches!(
        classify_messages_response(200, br#"{"code":1}"#),
        Err(ChannelError::Http { status: 200, .. })
    ));
    assert_eq!(
        classify_messages_response(200, br#"{"code":"no valid receiver"}"#),
        Err(ChannelError::NoValidReceiver)
    );
    assert_eq!(
        classify_messages_response(400, br#"{"error":"ErrPrivileges"}"#),
        Err(ChannelError::Privileges)
    );
    assert!(matches!(
        classify_messages_response(200, b"not json"),
        Err(ChannelError::Protocol(_))
    ));
}

// ---------------------------------------------------------------------------
// ChannelError 11 变体与 Display
// ---------------------------------------------------------------------------

/// 正向：11 变体穷举——每变体 `Display` 非空中文指引串、`CredentialsAbsent` 含设 env /
// 正式版引导、全部串不含凭证；词表封闭（零第 12 变体）。
#[test]
fn ChannelError_11变体与Display指引串() {
    let variants = [
        ChannelError::CredentialsAbsent,
        ChannelError::InvalidClient,
        ChannelError::InvalidScope,
        ChannelError::Privileges,
        ChannelError::NoValidReceiver,
        ChannelError::AccessDenied,
        ChannelError::DeviceCodeExpired,
        ChannelError::Transport("连接超时".to_owned()),
        ChannelError::Http {
            status: 500,
            detail: "服务不可用".to_owned(),
        },
        ChannelError::Protocol("响应体不是合法 JSON".to_owned()),
        ChannelError::InvalidInput("接收人不得为空白".to_owned()),
    ];
    assert_eq!(variants.len(), 11, "封闭词表 11 变体");

    for error in &variants {
        let text = error.to_string();
        assert!(!text.is_empty(), "Display 非空");
        assert!(
            text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "Display 应为中文指引串，实际: {text}"
        );
        assert!(
            !text.contains("fake-secret") && !text.contains("fake-id"),
            "错误串不得拼接凭证，实际: {text}"
        );
    }

    let absent = ChannelError::CredentialsAbsent.to_string();
    assert!(
        absent.contains("env") && absent.contains("重新构建") && absent.contains("正式版"),
        "CredentialsAbsent 引导「设 env 再构建或装正式版」，实际: {absent}"
    );
    assert!(ChannelError::InvalidClient.to_string().contains("凭证无效"));
    assert!(ChannelError::InvalidScope.to_string().contains("权限"));
    assert!(ChannelError::Privileges
        .to_string()
        .contains("企业套餐权益"));
    assert!(ChannelError::NoValidReceiver
        .to_string()
        .contains("可用范围"));
    assert!(ChannelError::AccessDenied.to_string().contains("拒绝"));
    assert!(ChannelError::DeviceCodeExpired.to_string().contains("过期"));

    // 词表封闭：枚举声明恰 11 个变体（零第 12 变体）
    let source = include_str!("protocol.rs");
    let start = source
        .find("pub enum ChannelError {")
        .expect("protocol.rs 应含 ChannelError 声明");
    let rest = &source[start..];
    let end = rest.find("\n}").expect("枚举应有闭合行");
    let variant_lines = rest[..end]
        .lines()
        .skip(1)
        .filter(|line| {
            let trimmed = line.trim();
            !trimmed.is_empty()
                && !trimmed.starts_with("///")
                && trimmed
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_uppercase())
        })
        .count();
    assert_eq!(variant_lines, 11, "词表封闭：枚举变体恰 11 个");
}

// ---------------------------------------------------------------------------
// 消息文本合成与 1024 截断
// ---------------------------------------------------------------------------

/// 边界：合成 `message + "\n" + body`（body 空串 / None 不拼换行）；1024 字符边界；
/// 超长取前 1023 + `…`；按 Unicode 字符截断（不劈裂 UTF-8）。
#[test]
fn 协议层纯函数_消息合成与1024截断() {
    assert_eq!(
        compose_message_text("主文案", None),
        "主文案",
        "无 body 不拼换行"
    );
    assert_eq!(
        compose_message_text("主文案", Some("")),
        "主文案",
        "空串 body 不拼换行"
    );
    assert_eq!(
        compose_message_text("主文案", Some("副文案")),
        "主文案\n副文案"
    );

    let exact = "字".repeat(MAX_MESSAGE_CHARS);
    assert_eq!(
        compose_message_text(&exact, None).chars().count(),
        1024,
        "1024 字符不截断"
    );

    let over = "字".repeat(1025);
    let truncated = compose_message_text(&over, None);
    assert_eq!(truncated.chars().count(), 1024, "超长截断到 1024 字符");
    assert!(truncated.ends_with('…'), "超长以省略号收尾");
    assert_eq!(
        truncated.chars().take(1023).collect::<String>(),
        "字".repeat(1023),
        "取前 1023 字符 + `…`"
    );

    // emoji 跨界：1023 个 ASCII + emoji（共 1024 字符）不劈裂；再拼 body 触发截断
    let emoji_boundary = format!("{}😀", "a".repeat(1023));
    assert_eq!(emoji_boundary.chars().count(), 1024);
    assert_eq!(
        compose_message_text(&emoji_boundary, None),
        emoji_boundary,
        "1024 字符（含 4 字节 emoji）逐字保留"
    );
    let with_body = compose_message_text(&emoji_boundary, Some("x"));
    assert_eq!(with_body.chars().count(), 1024, "合计 1026 字符截断到 1024");
    assert!(with_body.ends_with('…'));
    assert_eq!(
        with_body.chars().take(1023).collect::<String>(),
        "a".repeat(1023),
        "截断按 Unicode 字符（不劈裂 emoji）"
    );
    assert!(std::str::from_utf8(with_body.as_bytes()).is_ok());

    assert_eq!(truncate_message("短文案"), "短文案");
}

// ---------------------------------------------------------------------------
// 终态过滤判据
// ---------------------------------------------------------------------------

/// 正向 / 边界：仅 `kind = Event` 且 level ∈ {Success, Error} 为终态。
#[test]
fn 协议层纯函数_终态过滤判据() {
    assert!(is_terminal_event(&event("e1", NotificationLevel::Success)));
    assert!(is_terminal_event(&event("e2", NotificationLevel::Error)));
    assert!(!is_terminal_event(&event("e3", NotificationLevel::Warning)));
    assert!(!is_terminal_event(&event("e4", NotificationLevel::Info)));
    assert!(!is_terminal_event(&feedback(
        "f1",
        NotificationLevel::Success
    )));
    assert!(!is_terminal_event(&feedback(
        "f2",
        NotificationLevel::Error
    )));
    assert!(!is_terminal_event(&feedback(
        "f3",
        NotificationLevel::Warning
    )));
    assert!(!is_terminal_event(&feedback("f4", NotificationLevel::Info)));
}

// ---------------------------------------------------------------------------
// 协议类型字段面与边界
// ---------------------------------------------------------------------------

/// 正向：`DeviceCode` 六字段逐值可读、不 derive `Debug`（不暴露 `device_code`）。
#[test]
fn DeviceCode_字段面与不deriveDebug() {
    let code = DeviceCode {
        device_code: "dc-1".to_owned(),
        user_code: "ABCD-EFGH".to_owned(),
        verification_uri: "https://openapi.wps.cn/verify".to_owned(),
        verification_uri_complete: "https://openapi.wps.cn/verify?code=dc-1".to_owned(),
        interval: 5,
        expires_in: 600,
    };
    assert_eq!(code.device_code, "dc-1");
    assert_eq!(code.user_code, "ABCD-EFGH");
    assert_eq!(code.verification_uri, "https://openapi.wps.cn/verify");
    assert_eq!(
        code.verification_uri_complete,
        "https://openapi.wps.cn/verify?code=dc-1"
    );
    assert_eq!(code.interval, 5);
    assert_eq!(code.expires_in, 600);

    let source = include_str!("api.rs");
    let start = source
        .find("pub struct DeviceCode")
        .expect("api.rs 应含 DeviceCode 声明");
    let preceding: Vec<&str> = source[..start].lines().rev().take(2).collect();
    assert!(
        preceding
            .iter()
            .all(|line| !line.trim_start().starts_with("#[derive")),
        "DeviceCode 不 derive Debug（避免暴露 device_code），实际前两行: {preceding:?}"
    );
    assert!(
        !source.contains("Debug for DeviceCode"),
        "DeviceCode 无 Debug 实现（不暴露 device_code）"
    );
}

/// 边界：`DeviceCode` 字符串字段空串 / 超长（>1000 字符）/ 特殊字符（`\n` `\0` emoji）；
/// 整数字段 {0, -1, i64::MAX}（Rust `i64` 无 NaN / ±Infinity 态）——构造与读取不 panic。
#[test]
fn DeviceCode_字段边界() {
    let long = "d".repeat(1200);
    let special = "x\n\0😀";
    let string_cases: [&str; 3] = ["", long.as_str(), special];

    for text in string_cases {
        let code = DeviceCode {
            device_code: text.to_owned(),
            user_code: text.to_owned(),
            verification_uri: text.to_owned(),
            verification_uri_complete: text.to_owned(),
            interval: 0,
            expires_in: -1,
        };
        assert_eq!(code.device_code, text, "device_code 逐字保真");
        assert_eq!(code.user_code, text);
        assert_eq!(code.verification_uri, text);
        assert_eq!(code.verification_uri_complete, text);
        assert_eq!(code.interval, 0);
        assert_eq!(code.expires_in, -1);
    }

    let code = DeviceCode {
        device_code: "dc".to_owned(),
        user_code: "uc".to_owned(),
        verification_uri: "u".to_owned(),
        verification_uri_complete: "c".to_owned(),
        interval: i64::MAX,
        expires_in: i64::MAX,
    };
    assert_eq!(code.interval, i64::MAX);
    assert_eq!(code.expires_in, i64::MAX);
}

/// 正向：`ReceiverInfo` 字段面（`receiver_name` 有值）逐值相等。
#[test]
fn ReceiverInfo_字段面() {
    let info = ReceiverInfo {
        receiver_id: "open-1".to_owned(),
        receiver_name: Some("张三".to_owned()),
    };
    assert_eq!(info.receiver_id, "open-1");
    assert_eq!(info.receiver_name, Some("张三".to_owned()));
}

/// 边界：`ReceiverInfo.receiver_name: Option<String>` 的 `None` 态合法、不 panic。
#[test]
fn ReceiverInfo_receiver_name的None态() {
    let info = ReceiverInfo {
        receiver_id: "open-1".to_owned(),
        receiver_name: None,
    };
    assert_eq!(info.receiver_id, "open-1");
    assert_eq!(info.receiver_name, None, "None 合法（姓名可空）");
}

/// 边界：`ReceiverInfo` 字段边界（空串 / 超长 / `\n` emoji / None）逐字保真。
#[test]
fn ReceiverInfo_字段边界() {
    let long = "r".repeat(1200);
    let special = "x\ny😀";
    for receiver_id in ["", long.as_str(), special] {
        for receiver_name in [None, Some(String::new()), Some(long.clone())] {
            let info = ReceiverInfo {
                receiver_id: receiver_id.to_owned(),
                receiver_name: receiver_name.clone(),
            };
            assert_eq!(info.receiver_id, receiver_id);
            assert_eq!(info.receiver_name, receiver_name);
        }
    }
}

/// 边界：`HttpRequest` 空容器态（`headers` 空向量、`body` 空向量）。
#[test]
fn HttpRequest_空容器态() {
    let request = HttpRequest {
        method: "GET".to_owned(),
        url: "https://openapi.wps.cn/v7/users/current".to_owned(),
        headers: vec![],
        body: vec![],
    };
    assert_eq!(request.method, "GET");
    assert_eq!(request.url, "https://openapi.wps.cn/v7/users/current");
    assert_eq!(request.headers.len(), 0, "headers 为空向量");
    assert_eq!(request.body.len(), 0, "body 为空向量");
}

/// 边界：`HttpRequest.headers: Vec<(String, String)>` 单元素态。
#[test]
fn HttpRequest_headers单元素态() {
    let request = HttpRequest {
        method: "GET".to_owned(),
        url: "https://openapi.wps.cn/v7/users/current".to_owned(),
        headers: vec![("Authorization".to_owned(), "Bearer t".to_owned())],
        body: vec![],
    };
    assert_eq!(request.headers.len(), 1);
    assert_eq!(request.headers[0].0, "Authorization");
    assert_eq!(request.headers[0].1, "Bearer t");
}

/// 正向：`HttpRequest.headers` 多元素态——对数相等、逐对保真、顺序保持。
#[test]
fn HttpRequest_headers多元素态() {
    let headers = vec![
        ("Content-Type".to_owned(), "application/json".to_owned()),
        ("Authorization".to_owned(), "Bearer t".to_owned()),
        ("X-Custom".to_owned(), "值".to_owned()),
    ];
    let request = HttpRequest {
        method: "POST".to_owned(),
        url: "https://openapi.wps.cn/v7/messages/create".to_owned(),
        headers: headers.clone(),
        body: vec![],
    };
    assert_eq!(request.headers.len(), 3, "长度等于对数");
    assert_eq!(request.headers, headers, "逐对保真、顺序保持");
}

/// 边界：`HttpRequest.headers` 超大列表（>100 对、含超长 value）不 panic、不截断。
#[test]
fn HttpRequest_headers超大列表() {
    let long_value = "v".repeat(1200);
    let headers: Vec<(String, String)> = (0..120)
        .map(|index| {
            (
                format!("X-Header-{index}"),
                if index == 0 {
                    long_value.clone()
                } else {
                    format!("value-{index}")
                },
            )
        })
        .collect();
    let request = HttpRequest {
        method: "POST".to_owned(),
        url: "https://openapi.wps.cn/v7/messages/create".to_owned(),
        headers: headers.clone(),
        body: vec![],
    };
    assert_eq!(request.headers.len(), 120, "Vec<T> 无 None 态、不截断");
    assert_eq!(request.headers, headers, "逐元素保真");
}

/// 边界 / 正向：`HttpRequest.body: Vec<u8>` 单元素、多字节、超大字节体逐字节保真。
#[test]
fn HttpRequest_body三态() {
    let single = HttpRequest {
        method: "POST".to_owned(),
        url: "https://openapi.wps.cn/v7/messages/create".to_owned(),
        headers: vec![],
        body: vec![0u8],
    };
    assert_eq!(single.body.len(), 1);
    assert_eq!(single.body[0], 0u8);

    let multi_bytes = "表单=值&emoji=😀".as_bytes().to_vec();
    let multi = HttpRequest {
        method: "POST".to_owned(),
        url: "https://openapi.wps.cn/v7/messages/create".to_owned(),
        headers: vec![],
        body: multi_bytes.clone(),
    };
    assert_eq!(multi.body.len(), multi_bytes.len(), "多字节逐位保真");
    assert_eq!(multi.body, multi_bytes);

    let huge_bytes = vec![0x5au8; 65 * 1024];
    let huge = HttpRequest {
        method: "POST".to_owned(),
        url: "https://openapi.wps.cn/v7/messages/create".to_owned(),
        headers: vec![],
        body: huge_bytes.clone(),
    };
    assert_eq!(huge.body.len(), 65 * 1024, "超大字节体不截断");
    assert_eq!(huge.body, huge_bytes, "逐字节保真（Vec<T> 无 None 态）");
}

/// 边界 / 正向：`HttpResponse.body: Vec<u8>` 空 / 单元素 / 多元素 / 超大四态。
#[test]
fn HttpResponse_body四态() {
    let empty = HttpResponse {
        status: 200,
        body: vec![],
    };
    assert_eq!(empty.status, 200);
    assert_eq!(empty.body.len(), 0);

    let single = HttpResponse {
        status: 200,
        body: vec![0x7b],
    };
    assert_eq!(single.body.len(), 1);
    assert_eq!(single.body[0], 0x7b);

    let json_bytes = br#"{"code":0,"message":"ok"}"#.to_vec();
    let multi = HttpResponse {
        status: 200,
        body: json_bytes.clone(),
    };
    assert_eq!(multi.body.len(), json_bytes.len(), "完整 JSON 响应字节保真");
    assert_eq!(multi.body, json_bytes);

    let huge_bytes = vec![0x7du8; 65 * 1024];
    let huge = HttpResponse {
        status: 200,
        body: huge_bytes.clone(),
    };
    assert_eq!(huge.body.len(), 65 * 1024, "超大字节体不截断");
    assert_eq!(huge.body, huge_bytes);
}

/// 边界：`HttpResponse.status: u16` 逐值可读（状态码判定归协议层不归传输层）。
#[test]
fn HttpResponse_status边界() {
    for status in [0u16, 200, 204, 301, 400, 401, 403, 500, 65535] {
        let response = HttpResponse {
            status,
            body: vec![],
        };
        assert_eq!(response.status, status, "状态码逐值可读");
    }
}

/// 正向：`TransportError` 字段面（网络层错误描述不含凭证与请求体）。
#[test]
fn TransportError_字段面() {
    let error = TransportError {
        message: "连接超时".to_owned(),
    };
    assert_eq!(error.message, "连接超时");
    assert!(!error.message.contains("fake-secret"));
    assert!(!error.message.contains("Authorization"));
}

/// 边界：`TransportError.message: String` 空串 / 超长 / 特殊字符逐字保真、不 panic。
#[test]
fn TransportError_message边界() {
    let long = "e".repeat(1200);
    for message in ["", long.as_str(), "a\nb\0c😀"] {
        let error = TransportError {
            message: message.to_owned(),
        };
        assert_eq!(error.message, message, "message 逐字保真");
        assert!(!error.message.contains("client_secret"));
        assert!(!error.message.contains("Bearer "));
    }
}
