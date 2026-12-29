//! 入口同级测试：公共面再导出 16 声明 / 协议一致性 / `HttpTransport` 泛型不装箱 /
//! 契约资产读盘核对。
//!
//! 观测口径：入口 `lib.rs` 是模块入口（模块声明 + 逐名再导出 + crate doc 三不变量），
//! 协议 `lib.i.rs` 是公共面唯一表达（6 op + 10 类型）；两者都是源码自证 + 编译锚，
//! 零 IO、零替身。

use std::collections::VecDeque;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::{
    builtin_credentials, channel_sink, poll_device_authorization, request_device_code, run_worker,
    send_test_message, ChannelError, ChannelSink, Credentials, DeviceCode, HttpRequest,
    HttpResponse, HttpTransport, ReceiverInfo, ReqwestTransport, TransportError,
};

/// 协议 6 op + 10 具名类型（再导出面逐名清单）。
const REEXPORTS: [&str; 16] = [
    "builtin_credentials",
    "channel_sink",
    "poll_device_authorization",
    "request_device_code",
    "run_worker",
    "send_test_message",
    "ChannelError",
    "ChannelSink",
    "Credentials",
    "DeviceCode",
    "HttpRequest",
    "HttpResponse",
    "HttpTransport",
    "ReceiverInfo",
    "ReqwestTransport",
    "TransportError",
];

/// 正向：`lib.rs` 逐名再导出 16 声明（不用 glob）且 crate doc 携三不变量与零边界。
#[test]
fn 公共面再导出_16声明逐名一致且crate_doc含三不变量() {
    let source = include_str!("lib.rs");
    for name in REEXPORTS {
        assert!(
            source.contains(name),
            "入口 `lib.rs` 应再导出 `{name}`（逐名再导出，不用 glob）"
        );
    }
    assert_eq!(
        source.matches("pub use ").count(),
        7,
        "再导出语句恰七条（api / credentials / protocol / reqwest_transport / sink / transport / worker）"
    );
    assert!(
        !source.contains("pub use api::*"),
        "禁止 glob 再导出（公共面逐名可数）"
    );

    for phrase in ["三条不变量", "旁路", "不递归", "只投一次"] {
        assert!(
            source.contains(phrase),
            "crate doc 应含不变量措辞 `{phrase}`"
        );
    }
    for boundary in ["零 Tauri", "零子进程", "零配置"] {
        assert!(
            source.contains(boundary),
            "crate doc 应含边界措辞 `{boundary}`"
        );
    }
}

/// 正向：协议 `lib.i.rs` 的 6 op + 10 类型与入口再导出逐名一致。
#[test]
fn 协议一致性_六op与十类型逐名在盘() {
    let protocol = include_str!("lib.i.rs");
    for op in [
        "fn builtin_credentials",
        "fn channel_sink",
        "fn run_worker",
        "fn request_device_code",
        "fn poll_device_authorization",
        "fn send_test_message",
    ] {
        assert!(protocol.contains(op), "协议 `trait Ops` 应声明 `{op}`");
    }
    for ty in [
        "pub struct Credentials",
        "pub struct HttpRequest",
        "pub struct HttpResponse",
        "pub struct TransportError",
        "pub struct HttpTransport",
        "pub struct ReqwestTransport",
        "pub struct ChannelSink",
        "pub struct DeviceCode",
        "pub struct ReceiverInfo",
        "pub enum ChannelError",
    ] {
        assert!(protocol.contains(ty), "协议应声明类型 `{ty}`");
    }
    assert!(
        protocol.contains("impl Ops for () {}"),
        "协议见证标记（S2）应在场"
    );
    assert!(
        protocol.contains("trait Ops"),
        "协议公共面以 `trait Ops` 表达"
    );
}

/// 假传输：FIFO 应答 + 请求记录（证明业务函数对 `T: HttpTransport` 泛型传递不装箱）。
struct FakeTransport {
    replies: Mutex<VecDeque<HttpResponse>>,
    requests: Mutex<Vec<HttpRequest>>,
}

impl FakeTransport {
    fn new(replies: Vec<HttpResponse>) -> FakeTransport {
        FakeTransport {
            replies: Mutex::new(replies.into()),
            requests: Mutex::new(Vec::new()),
        }
    }

    fn requests(&self) -> Vec<HttpRequest> {
        self.requests.lock().expect("请求记录锁不可中毒").clone()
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
            .unwrap_or(HttpResponse {
                status: 500,
                body: "fake transport 应答耗尽".as_bytes().to_vec(),
            });
        async move { Ok(reply) }
    }
}

/// 正向：业务函数对 `T: HttpTransport` 泛型传递（编译锚 + 行为），无 `dyn HttpTransport` 装箱。
#[tokio::test]
async fn HttpTransport_泛型不装箱且请求与应答FIFO对应() {
    let fake = FakeTransport::new(vec![
        HttpResponse {
            status: 200,
            body: br#"{"access_token":"app-token","expires_in":7200}"#.to_vec(),
        },
        HttpResponse {
            status: 200,
            body: br#"{"code":0}"#.to_vec(),
        },
    ]);

    send_test_message(&fake, &Credentials::new("fake-id", "fake-secret"), "open-1")
        .await
        .expect("测试发送应成功");

    let requests = fake.requests();
    assert_eq!(requests.len(), 2, "token + messages 两条请求逐条对应");
    assert_eq!(requests[0].url, "https://openapi.wps.cn/oauth2/token");
    assert_eq!(requests[1].url, "https://openapi.wps.cn/v7/messages/create");

    // 编译锚：6 个公共函数与 10 个类型经入口路径可命名（逐名再导出可编译）
    let _ = builtin_credentials;
    let _ = channel_sink;
    let _ = run_worker::<FakeTransport>;
    let _ = request_device_code::<FakeTransport>;
    let _ = poll_device_authorization::<FakeTransport>;
    let _ = send_test_message::<FakeTransport>;
    let _ = std::mem::size_of::<ChannelError>();
    let _ = std::mem::size_of::<ChannelSink>();
    let _ = std::mem::size_of::<Credentials>();
    let _ = std::mem::size_of::<DeviceCode>();
    let _ = std::mem::size_of::<HttpRequest>();
    let _ = std::mem::size_of::<HttpResponse>();
    let _ = std::mem::size_of::<ReceiverInfo>();
    let _ = std::mem::size_of::<ReqwestTransport>();

    // 源码自证：业务层不装箱（零 `dyn HttpTransport`）
    for (name, source) in [
        ("api.rs", include_str!("api.rs")),
        ("worker.rs", include_str!("worker.rs")),
        ("lib.rs", include_str!("lib.rs")),
    ] {
        assert!(
            !source.contains("dyn HttpTransport"),
            "{name} 应泛型传递 `T: HttpTransport`、不装箱"
        );
    }
}

/// 仓库根（仓库根资产读取用）：自 `CARGO_MANIFEST_DIR` 向上逐级找同时含
/// `.dev-team` 与 `openspec` 的祖先目录；cargo-mutants 副本只复制 workspace 根
/// ⇒ `None`，调用方跳过仓库根资产断言块（MUST NOT `include_str!` 跨出 workspace 根）。
fn repo_root() -> Option<PathBuf> {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        if dir.join(".dev-team").is_dir() && dir.join("openspec").is_dir() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// 运行期读仓库根资产：文件不存在（副本）返回 `None`，不 panic。
fn repo_file(root: &Path, relative: &str) -> Option<String> {
    std::fs::read_to_string(root.join(relative)).ok()
}

/// 正向：3 份协议均以 workspace 根内 `include_str!` 直读（副本内仍在，不跳过）
/// ——16 声明 / 4 op + 3 类型 / `NotificationChannelRecord` 逐条在场。
#[test]
fn 契约资产读盘核对_协议三份包内直读() {
    let protocol = include_str!("lib.i.rs");
    for name in REEXPORTS {
        assert!(protocol.contains(name), "notify-channel 协议应含 `{name}`");
    }
    let shell_protocol = include_str!("../../../../src/lib.i.rs");
    for name in [
        "notification_channel_get",
        "notification_channel_save",
        "notification_channel_test",
        "notification_channel_authorize",
        "pub struct ChannelReceiver",
        "pub struct DeviceAuthEvent",
        "pub struct NotificationChannelView",
    ] {
        assert!(
            shell_protocol.contains(name),
            "壳协议应含 `{name}`（4 op + 3 类型）"
        );
    }
    let store_protocol = include_str!("../../store/src/lib.i.rs");
    assert!(
        store_protocol.contains("pub struct NotificationChannelRecord"),
        "store 协议应含 `NotificationChannelRecord`"
    );
}

/// 回归：5 份模块文档与 4 份模型声明 toml 为仓库根资产——运行期经 `repo_root()`
/// 读；`repo_root()` 为 `None`（cargo-mutants 副本）或文件缺失即跳过本用例，
/// 与协议断言拆成独立用例（跳过不连带吞掉包内断言）。
#[test]
fn 契约资产读盘核对_模块文档与模型声明仓库根运行期读() {
    let Some(root) = repo_root() else {
        return;
    };

    // 5 份模块文档
    let Some(notify_channel_doc) = repo_file(
        &root,
        ".dev-team/architecture/models/Backend/Infra/NotifyChannel.md",
    ) else {
        return;
    };
    for phrase in [
        "队列容量 64",
        "只转终态",
        "凭证是构建期内置常量",
        "测试不碰 WPS",
    ] {
        assert!(
            notify_channel_doc.contains(phrase),
            "NotifyChannel.md 应含 `{phrase}`"
        );
    }
    let Some(settings_doc) = repo_file(
        &root,
        ".dev-team/architecture/models/Desktop/Views/Settings.md",
    ) else {
        return;
    };
    for phrase in [
        "凭证只显示状态不输入",
        "失败 inline 不用 toast",
        "授权进行中禁用按钮",
        "接收人只读展示",
    ] {
        assert!(settings_doc.contains(phrase), "Settings.md 应含 `{phrase}`");
    }
    let Some(shell_doc) = repo_file(&root, ".dev-team/architecture/models/Backend/Shell.md") else {
        return;
    };
    assert!(
        shell_doc.contains("79 条 Tauri 命令"),
        "Shell.md 应记 79 条命令"
    );
    let Some(store_doc) = repo_file(
        &root,
        ".dev-team/architecture/models/Backend/Infra/Store.md",
    ) else {
        return;
    };
    assert!(
        store_doc.contains("通知渠道配置"),
        "Store.md 应记通知渠道配置归 user 维度"
    );
    let Some(desktop_shell_doc) =
        repo_file(&root, ".dev-team/architecture/models/Desktop/Shell.md")
    else {
        return;
    };
    for phrase in ["/settings", "nav-settings", "系统设置"] {
        assert!(
            desktop_shell_doc.contains(phrase),
            "Desktop/Shell.md 应含 `{phrase}`"
        );
    }

    // 4 份模型声明 toml
    let Some(notify_channel_toml) = repo_file(
        &root,
        ".dev-team/architecture/models/Backend/Infra/NotifyChannel.toml",
    ) else {
        return;
    };
    assert!(
        notify_channel_toml.contains("kind = \"package\"")
            && notify_channel_toml.contains("crates/infra/notify-channel/src/lib.rs"),
        "NotifyChannel.toml 应声明 package 元素与入口"
    );
    assert!(
        notify_channel_toml.contains("to = \"Backend.Core.Notification\"")
            && notify_channel_toml.contains("to = \"Backend.Infra.Store\""),
        "NotifyChannel 两条关系边在场（Notification / Store）"
    );
    assert!(
        notify_channel_toml.contains("apis = [") && notify_channel_toml.contains("types = ["),
        "NotifyChannel 关系边带 relation.apis / relation.types"
    );

    let Some(settings_toml) = repo_file(
        &root,
        ".dev-team/architecture/models/Desktop/Views/Settings.toml",
    ) else {
        return;
    };
    assert!(
        settings_toml.contains("api = \"none\"")
            && settings_toml.contains("views/settings/index.ts"),
        "Settings.toml 应声明 api = none 与入口"
    );
    assert!(
        settings_toml.contains("to = \"Desktop.GeneratedBindings\"")
            && settings_toml.contains("to = \"Desktop.Components.Ui\""),
        "Settings 两条关系边在场（GeneratedBindings / Components.Ui）"
    );

    let Some(shell_toml) = repo_file(&root, ".dev-team/architecture/models/Backend/Shell.toml")
    else {
        return;
    };
    let notify_relation_start = shell_toml
        .find("to = \"Backend.Infra.NotifyChannel\"")
        .expect("Shell.toml 应有 Backend.Shell → Backend.Infra.NotifyChannel 边");
    let notify_relation = &shell_toml[notify_relation_start..];
    assert!(
        notify_relation.contains("apis = [") && notify_relation.contains("types = ["),
        "Shell → NotifyChannel 边应带 relation.apis / relation.types"
    );
    assert!(
        shell_toml.contains("NotificationChannelRecord"),
        "Shell → Store 边应列 NotificationChannelRecord"
    );

    let Some(desktop_shell_toml) =
        repo_file(&root, ".dev-team/architecture/models/Desktop/Shell.toml")
    else {
        return;
    };
    assert!(
        desktop_shell_toml.contains("to = \"Desktop.Views.Settings\""),
        "Desktop.Shell → Desktop.Views.Settings 边在场（D-18 修订）"
    );
}
